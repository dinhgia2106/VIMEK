// macOS AppKit application lifecycle, NSStatusItem menu bar, NSWorkspace active app observer,
// Carbon TIS keyboard layout observer, NSPasteboard clipboard, and appearance detection.

#import <Carbon/Carbon.h>
#import <Cocoa/Cocoa.h>
#import <stdlib.h>
#import <string.h>
#import "vimek_bridge.h"

static char *vimek_strdup_ns(NSString *str) {
    if (!str) {
        return NULL;
    }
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

static void vimek_refresh_tis_input_source_on_main(void) {
    TISInputSourceRef source = TISCopyCurrentKeyboardInputSource();
    if (!source) {
        vimek_rust_on_input_source(1, 0);
        return;
    }
    CFStringRef sourceId = (CFStringRef)TISGetInputSourceProperty(source, kTISPropertyInputSourceID);
    CFArrayRef langs = (CFArrayRef)TISGetInputSourceProperty(source, kTISPropertyInputSourceLanguages);
    CFStringRef sourceType = (CFStringRef)TISGetInputSourceProperty(source, kTISPropertyInputSourceType);

    NSString *sid = sourceId ? (__bridge NSString *)sourceId : @"";
    BOOL isVimek = [sid hasPrefix:@"vn.grazt.vimek.inputmethod"];
    BOOL isEnglish = NO;

    if (isVimek) {
        isEnglish = NO;
    } else if (sourceType && CFEqual(sourceType, kTISTypeKeyboardLayout)) {
        if (langs && CFArrayGetCount(langs) > 0) {
            NSArray *langList = (__bridge NSArray *)langs;
            for (id item in langList) {
                if ([item isKindOfClass:[NSString class]]) {
                    NSString *lang = [(NSString *)item lowercaseString];
                    if ([lang isEqualToString:@"en"] || [lang hasPrefix:@"en-"] || [lang hasPrefix:@"en_"]) {
                        isEnglish = YES;
                        break;
                    }
                }
            }
        }
        // Built-in ABC / US / British layouts are English Latin keyboards.
        if (!isEnglish && ([sid containsString:@"keylayout.ABC"] || [sid containsString:@"keylayout.US"])) {
            isEnglish = YES;
        }
    }

    CFRelease(source);
    vimek_rust_on_input_source(isEnglish ? 1 : 0, isVimek ? 1 : 0);
}

static void vimek_tis_notification_cb(
    CFNotificationCenterRef center,
    void *observer,
    CFNotificationName name,
    const void *object,
    CFDictionaryRef userInfo
) {
    (void)center;
    (void)observer;
    (void)name;
    (void)object;
    (void)userInfo;
    dispatch_async(dispatch_get_main_queue(), ^{
        vimek_refresh_tis_input_source_on_main();
    });
}

@interface VimekMenuItemPayload : NSObject
@property (nonatomic, assign) int32_t actionId;
@property (nonatomic, assign) int32_t arg;
@end

@implementation VimekMenuItemPayload
@end

@interface VimekAppDelegate : NSObject <NSApplicationDelegate>
@property (nonatomic, strong) NSStatusItem *statusItem;
@property (nonatomic, strong) NSTimer *saveTimer;
@end

static VimekAppDelegate *gDelegate = nil;

@implementation VimekAppDelegate

- (void)handleMenuItem:(NSMenuItem *)sender {
    VimekMenuItemPayload *payload = sender.representedObject;
    if ([payload isKindOfClass:[VimekMenuItemPayload class]]) {
        vimek_rust_on_menu_action(payload.actionId, payload.arg);
    }
}

- (void)handleActiveAppNotification:(NSNotification *)note {
    NSRunningApplication *app = note.userInfo[NSWorkspaceApplicationKey];
    if (!app) {
        app = [[NSWorkspace sharedWorkspace] frontmostApplication];
    }
    if (!app) {
        return;
    }
    NSString *bid = app.bundleIdentifier ?: @"";
    NSString *name = app.localizedName ?: @"";
    vimek_rust_on_active_app((uint32_t)app.processIdentifier, bid.UTF8String, name.UTF8String);
}

- (void)handleThemeNotification:(NSNotification *)note {
    (void)note;
    dispatch_async(dispatch_get_main_queue(), ^{
        vimek_rust_on_theme_change(vimek_mac_is_dark(), vimek_mac_menu_bar_is_dark());
    });
}

- (void)handleSaveTimer:(NSTimer *)timer {
    (void)timer;
    self.saveTimer = nil;
    vimek_rust_on_save_timer();
}

- (NSMenuItem *)makeItem:(NSString *)title actionId:(int32_t)actionId arg:(int32_t)arg checked:(BOOL)checked {
    NSMenuItem *item = [[NSMenuItem alloc] initWithTitle:title
                                                  action:@selector(handleMenuItem:)
                                           keyEquivalent:@""];
    item.target = self;
    item.state = checked ? NSControlStateValueOn : NSControlStateValueOff;
    VimekMenuItemPayload *payload = [[VimekMenuItemPayload alloc] init];
    payload.actionId = actionId;
    payload.arg = arg;
    item.representedObject = payload;
    return item;
}

- (NSMenu *)buildMenuFromJson:(NSString *)jsonStr {
    NSMenu *menu = [[NSMenu alloc] initWithTitle:@"VIMEK"];
    if (!jsonStr || jsonStr.length == 0) {
        return menu;
    }
    NSData *data = [jsonStr dataUsingEncoding:NSUTF8StringEncoding];
    NSDictionary *dict = [NSJSONSerialization JSONObjectWithData:data options:0 error:nil];
    if (![dict isKindOfClass:[NSDictionary class]]) {
        return menu;
    }

    BOOL vietnamese = [dict[@"vietnamese"] boolValue];
    BOOL isTelex = [dict[@"is_telex"] boolValue];
    BOOL spellCheck = [dict[@"spell_check"] boolValue];
    BOOL macrosEnabled = [dict[@"macros_enabled"] boolValue];
    BOOL axTrusted = [dict[@"accessibility_trusted"] boolValue];
    NSString *updateVersion = [dict[@"update_version"] isKindOfClass:[NSString class]] ? dict[@"update_version"] : nil;

    if (!axTrusted) {
        NSMenuItem *axItem = [self makeItem:@"Cấp quyền Trợ năng (Accessibility)…" actionId:180 arg:0 checked:NO];
        [menu addItem:axItem];
        [menu addItem:[NSMenuItem separatorItem]];
    }

    [menu addItem:[self makeItem:@"Tiếng Việt" actionId:100 arg:0 checked:vietnamese]];
    [menu addItem:[self makeItem:@"English" actionId:101 arg:0 checked:!vietnamese]];
    [menu addItem:[NSMenuItem separatorItem]];

    // Typing method submenu
    NSArray *typingList = dict[@"typing"];
    if ([typingList isKindOfClass:[NSArray class]]) {
        NSMenu *sub = [[NSMenu alloc] initWithTitle:@"Kiểu gõ"];
        for (id item in typingList) {
            if (![item isKindOfClass:[NSDictionary class]]) {
                continue;
            }
            NSDictionary *entry = (NSDictionary *)item;
            id rawLabel = entry[@"label"];
            NSString *label = [rawLabel isKindOfClass:[NSString class]] ? (NSString *)rawLabel : @"";
            int32_t idx = [entry[@"index"] respondsToSelector:@selector(intValue)] ? [entry[@"index"] intValue] : 0;
            BOOL checked = [entry[@"checked"] respondsToSelector:@selector(boolValue)] ? [entry[@"checked"] boolValue] : NO;
            [sub addItem:[self makeItem:label actionId:110 arg:idx checked:checked]];
        }
        NSMenuItem *parent = [[NSMenuItem alloc] initWithTitle:@"Kiểu gõ" action:nil keyEquivalent:@""];
        parent.submenu = sub;
        [menu addItem:parent];
    }

    // Telex variant submenu when Telex or Telex + AI is selected
    if (isTelex) {
        NSArray *variants = dict[@"telex_variants"];
        if ([variants isKindOfClass:[NSArray class]]) {
            NSMenu *sub = [[NSMenu alloc] initWithTitle:@"Kiểu Telex"];
            for (id item in variants) {
                if (![item isKindOfClass:[NSDictionary class]]) {
                    continue;
                }
                NSDictionary *entry = (NSDictionary *)item;
                id rawLabel = entry[@"label"];
                NSString *label = [rawLabel isKindOfClass:[NSString class]] ? (NSString *)rawLabel : @"";
                int32_t idx = [entry[@"index"] respondsToSelector:@selector(intValue)] ? [entry[@"index"] intValue] : 0;
                BOOL checked = [entry[@"checked"] respondsToSelector:@selector(boolValue)] ? [entry[@"checked"] boolValue] : NO;
                [sub addItem:[self makeItem:label actionId:170 arg:idx checked:checked]];
            }
            NSMenuItem *parent = [[NSMenuItem alloc] initWithTitle:@"Kiểu Telex" action:nil keyEquivalent:@""];
            parent.submenu = sub;
            [menu addItem:parent];
        }
    }

    // Charset submenu
    NSArray *charsets = dict[@"charsets"];
    if ([charsets isKindOfClass:[NSArray class]]) {
        NSMenu *sub = [[NSMenu alloc] initWithTitle:@"Bảng mã"];
        for (id item in charsets) {
            if (![item isKindOfClass:[NSDictionary class]]) {
                continue;
            }
            NSDictionary *entry = (NSDictionary *)item;
            id rawLabel = entry[@"label"];
            NSString *label = [rawLabel isKindOfClass:[NSString class]] ? (NSString *)rawLabel : @"";
            int32_t idx = [entry[@"index"] respondsToSelector:@selector(intValue)] ? [entry[@"index"] intValue] : 0;
            BOOL checked = [entry[@"checked"] respondsToSelector:@selector(boolValue)] ? [entry[@"checked"] boolValue] : NO;
            [sub addItem:[self makeItem:label actionId:120 arg:idx checked:checked]];
        }
        NSMenuItem *parent = [[NSMenuItem alloc] initWithTitle:@"Bảng mã" action:nil keyEquivalent:@""];
        parent.submenu = sub;
        [menu addItem:parent];
    }

    [menu addItem:[NSMenuItem separatorItem]];
    [menu addItem:[self makeItem:@"Kiểm tra chính tả" actionId:130 arg:0 checked:spellCheck]];
    [menu addItem:[self makeItem:@"Gõ tắt" actionId:131 arg:0 checked:macrosEnabled]];
    [menu addItem:[self makeItem:@"Chuyển mã clipboard" actionId:142 arg:0 checked:NO]];
    [menu addItem:[NSMenuItem separatorItem]];

    if (updateVersion.length > 0) {
        NSString *title = [NSString stringWithFormat:@"Có VIMEK %@ — Cập nhật…", updateVersion];
        [menu addItem:[self makeItem:title actionId:160 arg:0 checked:NO]];
    }
    [menu addItem:[self makeItem:@"Bảng điều khiển…" actionId:140 arg:0 checked:NO]];
    [menu addItem:[self makeItem:@"Bảng gõ tắt…" actionId:141 arg:0 checked:NO]];
    [menu addItem:[NSMenuItem separatorItem]];
    [menu addItem:[self makeItem:@"Thoát VIMEK" actionId:150 arg:0 checked:NO]];

    return menu;
}

@end

void vimek_mac_app_init(int32_t is_resident) {
    @autoreleasepool {
        NSApplication *app = [NSApplication sharedApplication];
        [app setActivationPolicy:is_resident ? NSApplicationActivationPolicyAccessory
                                             : NSApplicationActivationPolicyRegular];
        if (!is_resident) {
            if (@available(macOS 14.0, *)) {
                [app activate];
            } else {
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
                [app activateIgnoringOtherApps:YES];
#pragma clang diagnostic pop
            }
            return;
        }
        gDelegate = [[VimekAppDelegate alloc] init];
        app.delegate = gDelegate;
        gDelegate.statusItem = [[NSStatusBar systemStatusBar] statusItemWithLength:NSVariableStatusItemLength];

        [[[NSWorkspace sharedWorkspace] notificationCenter]
            addObserver:gDelegate
               selector:@selector(handleActiveAppNotification:)
                   name:NSWorkspaceDidActivateApplicationNotification
                 object:nil];

        [[NSDistributedNotificationCenter defaultCenter]
            addObserver:gDelegate
               selector:@selector(handleThemeNotification:)
                   name:@"AppleInterfaceThemeChangedNotification"
                 object:nil];

        CFNotificationCenterAddObserver(
            CFNotificationCenterGetDistributedCenter(),
            NULL,
            vimek_tis_notification_cb,
            kTISNotifySelectedKeyboardInputSourceChanged,
            NULL,
            CFNotificationSuspensionBehaviorDeliverImmediately
        );
    }
}

void vimek_mac_app_run(void) {
    @autoreleasepool {
        [[NSApplication sharedApplication] run];
    }
}

void vimek_mac_app_stop(void) {
    dispatch_async(dispatch_get_main_queue(), ^{
        if (gDelegate.statusItem) {
            [[NSStatusBar systemStatusBar] removeStatusItem:gDelegate.statusItem];
            gDelegate.statusItem = nil;
        }
        [[NSApplication sharedApplication] terminate:nil];
    });
}

void vimek_mac_wake_main(void) {
    dispatch_async(dispatch_get_main_queue(), ^{
        vimek_rust_drain_events();
    });
}

void vimek_mac_tray_update(
    int32_t vietnamese,
    const uint8_t *rgba,
    int32_t width,
    int32_t height,
    const char *tooltip_utf8,
    const char *menu_json_utf8
) {
    (void)vietnamese;
    NSData *pixels = (rgba && width > 0 && height > 0)
        ? [NSData dataWithBytes:rgba length:(NSUInteger)width * (NSUInteger)height * 4]
        : nil;
    NSString *tip = tooltip_utf8 ? [NSString stringWithUTF8String:tooltip_utf8] : @"VIMEK";
    NSString *menuJson = menu_json_utf8 ? [NSString stringWithUTF8String:menu_json_utf8] : @"";

    dispatch_async(dispatch_get_main_queue(), ^{
        if (!gDelegate || !gDelegate.statusItem) {
            return;
        }
        NSStatusBarButton *button = gDelegate.statusItem.button;
        if (button && pixels) {
            NSBitmapImageRep *rep = [[NSBitmapImageRep alloc]
                initWithBitmapDataPlanes:NULL
                              pixelsWide:width
                              pixelsHigh:height
                           bitsPerSample:8
                         samplesPerPixel:4
                                hasAlpha:YES
                                isPlanar:NO
                          colorSpaceName:NSCalibratedRGBColorSpace
                            bitmapFormat:NSBitmapFormatAlphaNonpremultiplied
                             bytesPerRow:width * 4
                            bitsPerPixel:32];
            if (rep) {
                memcpy(rep.bitmapData, pixels.bytes, pixels.length);
                NSImage *img = [[NSImage alloc] initWithSize:NSMakeSize(18.0, 18.0)];
                [img addRepresentation:rep];
                img.template = NO;
                button.image = img;
            }
            button.toolTip = tip;
        }
        gDelegate.statusItem.menu = [gDelegate buildMenuFromJson:menuJson];
    });
}

void vimek_mac_notify_update(const char *title_utf8, const char *body_utf8) {
    // Update availability is reflected in the menu bar item; avoid forcing notification prompts.
    (void)title_utf8;
    (void)body_utf8;
}

void vimek_mac_beep(void) {
    dispatch_async(dispatch_get_main_queue(), ^{
        NSBeep();
    });
}

int32_t vimek_mac_is_dark(void) {
    @autoreleasepool {
        NSString *style = [[NSUserDefaults standardUserDefaults] stringForKey:@"AppleInterfaceStyle"];
        return (style && [style caseInsensitiveCompare:@"Dark"] == NSOrderedSame) ? 1 : 0;
    }
}

int32_t vimek_mac_menu_bar_is_dark(void) {
    @autoreleasepool {
        if (gDelegate && gDelegate.statusItem && gDelegate.statusItem.button) {
            NSAppearance *appearance = gDelegate.statusItem.button.effectiveAppearance;
            NSAppearanceName match = [appearance bestMatchFromAppearancesWithNames:@[
                NSAppearanceNameAqua,
                NSAppearanceNameDarkAqua,
            ]];
            if ([match isEqualToString:NSAppearanceNameDarkAqua]) {
                return 1;
            }
            if ([match isEqualToString:NSAppearanceNameAqua]) {
                return 0;
            }
        }
        return vimek_mac_is_dark();
    }
}

char *vimek_mac_clipboard_get(void) {
    @autoreleasepool {
        NSPasteboard *pb = [NSPasteboard generalPasteboard];
        NSString *str = [pb stringForType:NSPasteboardTypeString];
        return vimek_strdup_ns(str);
    }
}

int32_t vimek_mac_clipboard_set(const char *utf8) {
    if (!utf8) {
        return 0;
    }
    @autoreleasepool {
        NSString *str = [NSString stringWithUTF8String:utf8];
        if (!str) {
            return 0;
        }
        NSPasteboard *pb = [NSPasteboard generalPasteboard];
        [pb clearContents];
        return [pb setString:str forType:NSPasteboardTypeString] ? 1 : 0;
    }
}

void vimek_mac_string_free(char *ptr) {
    free(ptr);
}

void vimek_mac_bytes_free(uint8_t *ptr) {
    free(ptr);
}

int32_t vimek_mac_open_url(const char *utf8) {
    if (!utf8) {
        return 0;
    }
    @autoreleasepool {
        NSString *str = [NSString stringWithUTF8String:utf8];
        NSURL *url = str ? [NSURL URLWithString:str] : nil;
        if (!url) {
            return 0;
        }
        return [[NSWorkspace sharedWorkspace] openURL:url] ? 1 : 0;
    }
}

int32_t vimek_mac_open_accessibility_settings(void) {
    return vimek_mac_open_url(
        "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
    );
}

void vimek_mac_refresh_active_app(void) {
    dispatch_async(dispatch_get_main_queue(), ^{
        NSRunningApplication *app = [[NSWorkspace sharedWorkspace] frontmostApplication];
        if (app) {
            NSString *bid = app.bundleIdentifier ?: @"";
            NSString *name = app.localizedName ?: @"";
            vimek_rust_on_active_app((uint32_t)app.processIdentifier, bid.UTF8String, name.UTF8String);
        }
        vimek_refresh_tis_input_source_on_main();
    });
}

void vimek_mac_schedule_save_timer(uint32_t ms) {
    dispatch_async(dispatch_get_main_queue(), ^{
        if (!gDelegate) {
            return;
        }
        if (gDelegate.saveTimer) {
            [gDelegate.saveTimer invalidate];
        }
        gDelegate.saveTimer = [NSTimer scheduledTimerWithTimeInterval:(double)ms / 1000.0
                                                               target:gDelegate
                                                             selector:@selector(handleSaveTimer:)
                                                             userInfo:nil
                                                              repeats:NO];
    });
}

void vimek_mac_activate_settings_window(void) {
    @autoreleasepool {
        NSString *selfId = [[NSBundle mainBundle] bundleIdentifier] ?: @"vn.grazt.vimek";
        NSArray<NSRunningApplication *> *apps =
            [NSRunningApplication runningApplicationsWithBundleIdentifier:selfId];
        for (NSRunningApplication *app in apps) {
            if (app.activationPolicy == NSApplicationActivationPolicyRegular) {
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
                [app activateWithOptions:NSApplicationActivateIgnoringOtherApps];
#pragma clang diagnostic pop
                return;
            }
        }
    }
}

char *vimek_mac_bundle_id_of_app(const char *app_path_utf8) {
    if (!app_path_utf8) {
        return NULL;
    }
    @autoreleasepool {
        NSString *path = [NSString stringWithUTF8String:app_path_utf8];
        if (!path) {
            return NULL;
        }
        NSBundle *bundle = [NSBundle bundleWithPath:path];
        return vimek_strdup_ns(bundle.bundleIdentifier);
    }
}
