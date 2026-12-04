// macOS Accessibility (AXUIElement) focus, caret, browser address bar, and terminal text queries,
// plus Carbon TIS registration helpers for InputMethodKit (`VIMEK-IME.app`).

#import <ApplicationServices/ApplicationServices.h>
#import <Carbon/Carbon.h>
#import <Cocoa/Cocoa.h>
#import <stdlib.h>
#import <string.h>
#import "vimek_bridge.h"

static char *vimek_dup_cfstring(CFTypeRef value) {
    if (!value || CFGetTypeID(value) != CFStringGetTypeID()) {
        return NULL;
    }
    NSString *str = (__bridge NSString *)value;
    const char *utf8 = str.UTF8String;
    if (!utf8) {
        return NULL;
    }
    size_t n = strlen(utf8) + 1;
    char *copy = (char *)malloc(n);
    if (copy) {
        memcpy(copy, utf8, n);
    }
    return copy;
}

static char *vimek_ax_copy_string_attr(AXUIElementRef elem, CFStringRef attr) {
    CFTypeRef val = NULL;
    if (AXUIElementCopyAttributeValue(elem, attr, &val) != kAXErrorSuccess || !val) {
        return NULL;
    }
    char *out = vimek_dup_cfstring(val);
    CFRelease(val);
    return out;
}

static AXUIElementRef vimek_copy_focused_element(void) {
    if (!AXIsProcessTrusted()) {
        return NULL;
    }
    AXUIElementRef sys = AXUIElementCreateSystemWide();
    if (!sys) {
        return NULL;
    }
    // Bound AX IPC so an unresponsive app never stalls a worker thread for the 6s default timeout.
    AXUIElementSetMessagingTimeout(sys, 0.25f);
    CFTypeRef focused = NULL;
    AXError err = AXUIElementCopyAttributeValue(sys, kAXFocusedUIElementAttribute, &focused);
    CFRelease(sys);
    if (err != kAXErrorSuccess || !focused) {
        return NULL;
    }
    if (CFGetTypeID(focused) != AXUIElementGetTypeID()) {
        CFRelease(focused);
        return NULL;
    }
    AXUIElementSetMessagingTimeout((AXUIElementRef)focused, 0.25f);
    return (AXUIElementRef)focused;
}

int32_t vimek_mac_ax_focused_info(VimekAxFocusInfo *out) {
    if (!out) {
        return 0;
    }
    memset(out, 0, sizeof(*out));
    out->sel_location = -1;
    out->sel_length = -1;
    out->text_length = -1;

    @autoreleasepool {
        AXUIElementRef elem = vimek_copy_focused_element();
        if (!elem) {
            return 0;
        }
        out->focus_id = (int64_t)CFHash(elem);
        out->role = vimek_ax_copy_string_attr(elem, kAXRoleAttribute);
        out->subrole = vimek_ax_copy_string_attr(elem, kAXSubroleAttribute);
        out->identifier = vimek_ax_copy_string_attr(elem, CFSTR("AXIdentifier"));
        out->title = vimek_ax_copy_string_attr(elem, kAXTitleAttribute);
        out->description = vimek_ax_copy_string_attr(elem, kAXDescriptionAttribute);

        if (out->subrole && strcmp(out->subrole, "AXSecureTextField") == 0) {
            out->is_password = 1;
        }

        // Character count
        CFTypeRef numCharsVal = NULL;
        if (AXUIElementCopyAttributeValue(elem, kAXNumberOfCharactersAttribute, &numCharsVal) == kAXErrorSuccess && numCharsVal) {
            if (CFGetTypeID(numCharsVal) == CFNumberGetTypeID()) {
                int64_t n = 0;
                if (CFNumberGetValue((CFNumberRef)numCharsVal, kCFNumberSInt64Type, &n)) {
                    out->text_length = n;
                }
            }
            CFRelease(numCharsVal);
        }

        // Selected text range + caret bounds
        CFTypeRef rangeVal = NULL;
        if (AXUIElementCopyAttributeValue(elem, kAXSelectedTextRangeAttribute, &rangeVal) == kAXErrorSuccess && rangeVal) {
            CFRange range = CFRangeMake(0, 0);
            if (CFGetTypeID(rangeVal) == AXValueGetTypeID()
                && AXValueGetType((AXValueRef)rangeVal) == kAXValueCFRangeType
                && AXValueGetValue((AXValueRef)rangeVal, kAXValueCFRangeType, &range)) {
                out->sel_location = (int64_t)range.location;
                out->sel_length = (int64_t)range.length;

                CFRange caretRange = CFRangeMake(range.location, 0);
                AXValueRef caretParam = AXValueCreate(kAXValueCFRangeType, &caretRange);
                CFTypeRef boundsVal = NULL;
                if (caretParam
                    && AXUIElementCopyParameterizedAttributeValue(
                        elem,
                        kAXBoundsForRangeParameterizedAttribute,
                        caretParam,
                        &boundsVal
                    ) == kAXErrorSuccess
                    && boundsVal) {
                    CGRect rect = CGRectZero;
                    if (CFGetTypeID(boundsVal) == AXValueGetTypeID()
                        && AXValueGetType((AXValueRef)boundsVal) == kAXValueCGRectType
                        && AXValueGetValue((AXValueRef)boundsVal, kAXValueCGRectType, &rect)
                        && (rect.size.height > 0.0 || rect.size.width > 0.0)) {
                        out->has_caret = 1;
                        out->caret_l = (int32_t)llround(rect.origin.x);
                        out->caret_t = (int32_t)llround(rect.origin.y);
                        out->caret_r = (int32_t)llround(rect.origin.x + (rect.size.width > 0.0 ? rect.size.width : 1.0));
                        out->caret_b = (int32_t)llround(rect.origin.y + (rect.size.height > 0.0 ? rect.size.height : 18.0));
                    }
                    CFRelease(boundsVal);
                }
                if (caretParam) {
                    CFRelease(caretParam);
                }
            }
            CFRelease(rangeVal);
        }

        CFRelease(elem);
        return 1;
    }
}

void vimek_mac_ax_focus_info_free(VimekAxFocusInfo *info) {
    if (!info) {
        return;
    }
    free(info->role);
    free(info->subrole);
    free(info->identifier);
    free(info->title);
    free(info->description);
    memset(info, 0, sizeof(*info));
}

char *vimek_mac_ax_text_before_caret(uint32_t max_chars) {
    @autoreleasepool {
        AXUIElementRef elem = vimek_copy_focused_element();
        if (!elem) {
            return NULL;
        }
        char *result = NULL;

        CFTypeRef rangeVal = NULL;
        if (AXUIElementCopyAttributeValue(elem, kAXSelectedTextRangeAttribute, &rangeVal) == kAXErrorSuccess && rangeVal) {
            CFRange range = CFRangeMake(0, 0);
            if (CFGetTypeID(rangeVal) == AXValueGetTypeID()
                && AXValueGetType((AXValueRef)rangeVal) == kAXValueCFRangeType
                && AXValueGetValue((AXValueRef)rangeVal, kAXValueCFRangeType, &range)
                && range.location >= 0) {
                CFIndex end = range.location;
                CFIndex start = end > (CFIndex)max_chars ? (end - (CFIndex)max_chars) : 0;
                CFRange before = CFRangeMake(start, end - start);
                AXValueRef param = AXValueCreate(kAXValueCFRangeType, &before);
                if (param) {
                    CFTypeRef textVal = NULL;
                    if (AXUIElementCopyParameterizedAttributeValue(
                            elem,
                            kAXStringForRangeParameterizedAttribute,
                            param,
                            &textVal
                        ) == kAXErrorSuccess && textVal) {
                        result = vimek_dup_cfstring(textVal);
                        CFRelease(textVal);
                    }
                    CFRelease(param);
                }
                if (!result) {
                    // Fallback: slice kAXValueAttribute up to caret location.
                    CFTypeRef fullVal = NULL;
                    if (AXUIElementCopyAttributeValue(elem, kAXValueAttribute, &fullVal) == kAXErrorSuccess && fullVal) {
                        if (CFGetTypeID(fullVal) == CFStringGetTypeID()) {
                            NSString *full = (__bridge NSString *)fullVal;
                            NSUInteger safeEnd = MIN((NSUInteger)end, full.length);
                            NSUInteger safeStart = safeEnd > max_chars ? (safeEnd - max_chars) : 0;
                            NSString *sub = [full substringWithRange:NSMakeRange(safeStart, safeEnd - safeStart)];
                            result = vimek_dup_cfstring((__bridge CFStringRef)sub);
                        }
                        CFRelease(fullVal);
                    }
                }
            }
            CFRelease(rangeVal);
        }

        CFRelease(elem);
        return result;
    }
}

// ---------------------------------------------------------------- Carbon TIS (InputMethodKit)

static TISInputSourceRef vimek_find_tis_source(const char *source_id_utf8) {
    if (!source_id_utf8) {
        return NULL;
    }
    NSString *target = [NSString stringWithUTF8String:source_id_utf8];
    if (!target) {
        return NULL;
    }
    NSDictionary *filter = @{(__bridge NSString *)kTISPropertyInputSourceID: target};
    CFArrayRef list = TISCreateInputSourceList((__bridge CFDictionaryRef)filter, true);
    if (!list) {
        return NULL;
    }
    TISInputSourceRef found = NULL;
    if (CFArrayGetCount(list) > 0) {
        found = (TISInputSourceRef)CFArrayGetValueAtIndex(list, 0);
        CFRetain(found);
    }
    CFRelease(list);
    return found;
}

int32_t vimek_mac_tis_register(const char *app_path_utf8) {
    if (!app_path_utf8) {
        return 0;
    }
    @autoreleasepool {
        NSString *path = [NSString stringWithUTF8String:app_path_utf8];
        if (!path) {
            return 0;
        }
        NSURL *url = [NSURL fileURLWithPath:path];
        __block OSStatus status = -1;
        if ([NSThread isMainThread]) {
            status = TISRegisterInputSource((__bridge CFURLRef)url);
        } else {
            dispatch_sync(dispatch_get_main_queue(), ^{
                status = TISRegisterInputSource((__bridge CFURLRef)url);
            });
        }
        return status == noErr ? 1 : 0;
    }
}

int32_t vimek_mac_tis_set_enabled(const char *source_id_utf8, int32_t enabled) {
    @autoreleasepool {
        __block int32_t ok = 0;
        void (^work)(void) = ^{
            TISInputSourceRef src = vimek_find_tis_source(source_id_utf8);
            if (!src) {
                return;
            }
            OSStatus st = enabled ? TISEnableInputSource(src) : TISDisableInputSource(src);
            CFRelease(src);
            ok = (st == noErr) ? 1 : 0;
        };
        if ([NSThread isMainThread]) {
            work();
        } else {
            dispatch_sync(dispatch_get_main_queue(), work);
        }
        return ok;
    }
}

int32_t vimek_mac_tis_select(const char *source_id_utf8) {
    @autoreleasepool {
        __block int32_t ok = 0;
        void (^work)(void) = ^{
            TISInputSourceRef src = vimek_find_tis_source(source_id_utf8);
            if (!src) {
                return;
            }
            OSStatus st = TISSelectInputSource(src);
            CFRelease(src);
            ok = (st == noErr) ? 1 : 0;
        };
        if ([NSThread isMainThread]) {
            work();
        } else {
            dispatch_sync(dispatch_get_main_queue(), work);
        }
        return ok;
    }
}

int32_t vimek_mac_tis_status(const char *source_id_utf8) {
    @autoreleasepool {
        __block int32_t bits = 0;
        void (^work)(void) = ^{
            TISInputSourceRef src = vimek_find_tis_source(source_id_utf8);
            if (!src) {
                return;
            }
            bits |= 1; // registered
            CFBooleanRef isEnabled = (CFBooleanRef)TISGetInputSourceProperty(src, kTISPropertyInputSourceIsEnabled);
            CFBooleanRef isSelected = (CFBooleanRef)TISGetInputSourceProperty(src, kTISPropertyInputSourceIsSelected);
            if (isEnabled && CFBooleanGetValue(isEnabled)) {
                bits |= 2;
            }
            if (isSelected && CFBooleanGetValue(isSelected)) {
                bits |= 4;
            }
            CFRelease(src);
        };
        if ([NSThread isMainThread]) {
            work();
        } else {
            dispatch_sync(dispatch_get_main_queue(), work);
        }
        return bits;
    }
}

