// macOS CGEventTap global keyboard & mouse hook, Accessibility polling, and Quartz synthetic
// keyboard injection (Backspaces, Forward Delete, Unicode string chunks, game keys).

#import <ApplicationServices/ApplicationServices.h>
#import <Carbon/Carbon.h>
#import <Cocoa/Cocoa.h>
#import <os/lock.h>
#import <stdatomic.h>
#import <unistd.h>
#import "vimek_bridge.h"

static const int64_t kVimekInjectedTag = 0x56494D4B;
static const int32_t kVimekEventKeyDown = 1;
static const int32_t kVimekEventKeyUp = 2;
static const int32_t kVimekEventFlagsChanged = 3;

static os_unfair_lock gTapLock = OS_UNFAIR_LOCK_INIT;
static CFMachPortRef gEventTap = NULL;
static CFRunLoopRef gTapRunLoop = NULL;
static atomic_bool gTapStopping = false;

static CGEventRef vimek_event_tap_cb(
    CGEventTapProxy proxy,
    CGEventType type,
    CGEventRef event,
    void *userInfo
) {
    (void)proxy;
    (void)userInfo;

    if (type == kCGEventTapDisabledByTimeout || type == kCGEventTapDisabledByUserInput) {
        os_unfair_lock_lock(&gTapLock);
        CFMachPortRef tap = gEventTap;
        if (tap) {
            CFRetain(tap);
        }
        os_unfair_lock_unlock(&gTapLock);
        if (tap) {
            if (!atomic_load(&gTapStopping)) {
                CGEventTapEnable(tap, true);
            }
            CFRelease(tap);
        }
        return event;
    }

    if (event && CGEventGetIntegerValueField(event, kCGEventSourceUserData) == kVimekInjectedTag) {
        return event;
    }

    switch (type) {
        case kCGEventKeyDown: {
            uint16_t kc = (uint16_t)CGEventGetIntegerValueField(event, kCGKeyboardEventKeycode);
            uint64_t flags = (uint64_t)CGEventGetFlags(event);
            int32_t repeat = CGEventGetIntegerValueField(event, kCGKeyboardEventAutorepeat) != 0 ? 1 : 0;
            if (vimek_rust_on_key_event(kVimekEventKeyDown, kc, flags, repeat) != 0) {
                return NULL;
            }
            return event;
        }
        case kCGEventKeyUp: {
            uint16_t kc = (uint16_t)CGEventGetIntegerValueField(event, kCGKeyboardEventKeycode);
            uint64_t flags = (uint64_t)CGEventGetFlags(event);
            vimek_rust_on_key_event(kVimekEventKeyUp, kc, flags, 0);
            return event;
        }
        case kCGEventFlagsChanged: {
            uint16_t kc = (uint16_t)CGEventGetIntegerValueField(event, kCGKeyboardEventKeycode);
            uint64_t flags = (uint64_t)CGEventGetFlags(event);
            vimek_rust_on_key_event(kVimekEventFlagsChanged, kc, flags, 0);
            return event;
        }
        case kCGEventLeftMouseDown:
            vimek_rust_on_mouse_event(0, 1);
            return event;
        case kCGEventLeftMouseUp:
            vimek_rust_on_mouse_event(0, 0);
            return event;
        case kCGEventRightMouseDown:
            vimek_rust_on_mouse_event(1, 1);
            return event;
        case kCGEventOtherMouseDown:
            vimek_rust_on_mouse_event(2, 1);
            return event;
        default:
            return event;
    }
}

int32_t vimek_mac_accessibility_trusted(int32_t prompt) {
    if (!prompt) {
        return AXIsProcessTrusted() ? 1 : 0;
    }
    @autoreleasepool {
        NSDictionary *opts = @{(__bridge id)kAXTrustedCheckOptionPrompt: @YES};
        return AXIsProcessTrustedWithOptions((__bridge CFDictionaryRef)opts) ? 1 : 0;
    }
}

int32_t vimek_mac_is_secure_input(void) {
    return IsSecureEventInputEnabled() ? 1 : 0;
}

int32_t vimek_mac_key_is_down(uint16_t mac_keycode) {
    return CGEventSourceKeyState(kCGEventSourceStateCombinedSessionState, (CGKeyCode)mac_keycode) ? 1 : 0;
}

int32_t vimek_mac_mouse_location(int32_t *out_x, int32_t *out_y) {
    CGEventRef ev = CGEventCreate(NULL);
    if (!ev) {
        return 0;
    }
    CGPoint pt = CGEventGetLocation(ev);
    CFRelease(ev);
    if (out_x) {
        *out_x = (int32_t)llround(pt.x);
    }
    if (out_y) {
        *out_y = (int32_t)llround(pt.y);
    }
    return 1;
}

void vimek_mac_event_tap_run(void) {
    atomic_store(&gTapStopping, false);

    // Wait cleanly until the user grants Accessibility permission (no restart needed).
    while (!atomic_load(&gTapStopping) && !AXIsProcessTrusted()) {
        usleep(750 * 1000);
    }
    if (atomic_load(&gTapStopping)) {
        return;
    }
    // Notify the resident menu bar that Accessibility is now granted (safe off main thread).
    vimek_rust_on_accessibility_changed(1);

    CGEventMask mask =
        CGEventMaskBit(kCGEventKeyDown) |
        CGEventMaskBit(kCGEventKeyUp) |
        CGEventMaskBit(kCGEventFlagsChanged) |
        CGEventMaskBit(kCGEventLeftMouseDown) |
        CGEventMaskBit(kCGEventLeftMouseUp) |
        CGEventMaskBit(kCGEventRightMouseDown) |
        CGEventMaskBit(kCGEventOtherMouseDown);

    CFMachPortRef tap = CGEventTapCreate(
        kCGHIDEventTap,
        kCGHeadInsertEventTap,
        kCGEventTapOptionDefault,
        mask,
        vimek_event_tap_cb,
        NULL
    );
    if (!tap) {
        return;
    }

    CFRunLoopSourceRef source = CFMachPortCreateRunLoopSource(kCFAllocatorDefault, tap, 0);
    CFRunLoopRef rl = CFRunLoopGetCurrent();
    os_unfair_lock_lock(&gTapLock);
    gEventTap = tap;
    gTapRunLoop = rl;
    os_unfair_lock_unlock(&gTapLock);

    CFRunLoopAddSource(rl, source, kCFRunLoopCommonModes);
    CGEventTapEnable(tap, true);

    if (!atomic_load(&gTapStopping)) {
        CFRunLoopRun();
    }

    os_unfair_lock_lock(&gTapLock);
    gTapRunLoop = NULL;
    gEventTap = NULL;
    os_unfair_lock_unlock(&gTapLock);

    CGEventTapEnable(tap, false);
    CFRunLoopRemoveSource(rl, source, kCFRunLoopCommonModes);
    CFRelease(source);
    CFRelease(tap);
}

void vimek_mac_event_tap_stop(void) {
    atomic_store(&gTapStopping, true);
    os_unfair_lock_lock(&gTapLock);
    CFRunLoopRef rl = gTapRunLoop;
    if (rl) {
        CFRetain(rl);
    }
    os_unfair_lock_unlock(&gTapLock);
    if (rl) {
        CFRunLoopStop(rl);
        CFRelease(rl);
    }
}

static void vimek_post_key_pair(CGEventSourceRef source, CGKeyCode kc, CGEventFlags flags, int32_t down_only) {
    CGEventRef down = CGEventCreateKeyboardEvent(source, kc, true);
    if (down) {
        CGEventSetFlags(down, flags);
        CGEventSetIntegerValueField(down, kCGEventSourceUserData, kVimekInjectedTag);
        CGEventPost(kCGAnnotatedSessionEventTap, down);
        CFRelease(down);
    }
    if (!down_only) {
        CGEventRef up = CGEventCreateKeyboardEvent(source, kc, false);
        if (up) {
            CGEventSetFlags(up, flags);
            CGEventSetIntegerValueField(up, kCGEventSourceUserData, kVimekInjectedTag);
            CGEventPost(kCGAnnotatedSessionEventTap, up);
            CFRelease(up);
        }
    }
}

void vimek_mac_send_delete_selection(void) {
    CGEventSourceRef source = CGEventSourceCreate(kCGEventSourceStatePrivate);
    // Forward Delete (kVK_ForwardDelete = 0x75) with cleared flags so Shift never leaks.
    vimek_post_key_pair(source, (CGKeyCode)0x75, 0, 0);
    if (source) {
        CFRelease(source);
    }
}

void vimek_mac_send_backspaces(uint32_t count) {
    if (count == 0) {
        return;
    }
    CGEventSourceRef source = CGEventSourceCreate(kCGEventSourceStatePrivate);
    for (uint32_t i = 0; i < count; i++) {
        // Backspace (kVK_Delete = 0x33) with cleared flags.
        vimek_post_key_pair(source, (CGKeyCode)0x33, 0, 0);
    }
    if (source) {
        CFRelease(source);
    }
}

void vimek_mac_send_unicode_chunk(const uint16_t *utf16, uint32_t len) {
    if (!utf16 || len == 0) {
        return;
    }
    CGEventSourceRef source = CGEventSourceCreate(kCGEventSourceStatePrivate);
    CGEventRef down = CGEventCreateKeyboardEvent(source, 0, true);
    CGEventRef up = CGEventCreateKeyboardEvent(source, 0, false);
    if (down) {
        CGEventSetFlags(down, 0);
        CGEventSetIntegerValueField(down, kCGEventSourceUserData, kVimekInjectedTag);
        CGEventKeyboardSetUnicodeString(down, (UniCharCount)len, (const UniChar *)utf16);
        CGEventPost(kCGAnnotatedSessionEventTap, down);
        CFRelease(down);
    }
    if (up) {
        CGEventSetFlags(up, 0);
        CGEventSetIntegerValueField(up, kCGEventSourceUserData, kVimekInjectedTag);
        CGEventKeyboardSetUnicodeString(up, (UniCharCount)len, (const UniChar *)utf16);
        CGEventPost(kCGAnnotatedSessionEventTap, up);
        CFRelease(up);
    }
    if (source) {
        CFRelease(source);
    }
}

void vimek_mac_send_key(uint16_t mac_keycode, uint64_t flags, int32_t down_only) {
    CGEventSourceRef source = CGEventSourceCreate(kCGEventSourceStatePrivate);
    vimek_post_key_pair(source, (CGKeyCode)mac_keycode, (CGEventFlags)flags, down_only);
    if (source) {
        CFRelease(source);
    }
}
