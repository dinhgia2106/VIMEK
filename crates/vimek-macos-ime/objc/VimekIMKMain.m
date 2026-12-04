// VIMEK InputMethodKit server (`VIMEK-IME.app`).
// Thin Cocoa/IMK shell forwarding key, focus, and caret events to the resident VIMEK.app
// over a per-user Unix domain socket via `libvimek_macos_ime.a`.

#import <Carbon/Carbon.h>
#import <Cocoa/Cocoa.h>
#import <InputMethodKit/InputMethodKit.h>
#import "vimek_imk_ffi.h"

static NSString *const kVimekConnectionName = @"VIMEK_1_Connection";

typedef struct {
    int32_t valid;
    int32_t left;
    int32_t top;
    int32_t right;
    int32_t bottom;
} VimekCaretBox;

static double vimek_primary_screen_height(void) {
    NSArray<NSScreen *> *screens = [NSScreen screens];
    if (screens.count == 0) {
        return 0.0;
    }
    return screens[0].frame.size.height;
}

static VimekCaretBox vimek_query_caret(id<IMKTextInput> client) {
    VimekCaretBox box = {0, 0, 0, 0, 0};
    if (!client) {
        return box;
    }
    NSRect rect = NSZeroRect;
    @try {
        NSRange actual = NSMakeRange(NSNotFound, 0);
        rect = [client firstRectForCharacterRange:NSMakeRange(NSNotFound, 0) actualRange:&actual];
        if (NSIsEmptyRect(rect)) {
            NSRange sel = [client selectedRange];
            if (sel.location != NSNotFound) {
                rect = [client firstRectForCharacterRange:NSMakeRange(sel.location, 0) actualRange:&actual];
            }
        }
    } @catch (NSException *ignored) {
        (void)ignored;
        return box;
    }

    if (rect.size.height <= 0.0 && rect.size.width <= 0.0) {
        return box;
    }
    double primaryH = vimek_primary_screen_height();
    if (primaryH <= 0.0) {
        return box;
    }
    // Convert AppKit bottom-left origin coordinates to global top-left Quartz coordinates.
    double top = primaryH - (rect.origin.y + rect.size.height);
    double bottom = primaryH - rect.origin.y;
    double left = rect.origin.x;
    double right = rect.origin.x + (rect.size.width > 0.0 ? rect.size.width : 1.0);
    if (bottom <= top) {
        bottom = top + 18.0;
    }
    box.valid = 1;
    box.left = (int32_t)llround(left);
    box.top = (int32_t)llround(top);
    box.right = (int32_t)llround(right);
    box.bottom = (int32_t)llround(bottom);
    return box;
}

static NSString *vimek_client_bundle_id(id client) {
    if (client && [client respondsToSelector:@selector(bundleIdentifier)]) {
        NSString *bid = [client bundleIdentifier];
        if (bid.length > 0) {
            return bid;
        }
    }
    NSRunningApplication *app = [[NSWorkspace sharedWorkspace] frontmostApplication];
    if (app.bundleIdentifier.length > 0) {
        return app.bundleIdentifier;
    }
    if (app.localizedName.length > 0) {
        return app.localizedName;
    }
    return @"";
}

static uint32_t vimek_client_pid(NSString *bundleId) {
    if (bundleId.length > 0) {
        NSArray<NSRunningApplication *> *apps =
            [NSRunningApplication runningApplicationsWithBundleIdentifier:bundleId];
        for (NSRunningApplication *app in apps) {
            if (app.active) {
                return (uint32_t)app.processIdentifier;
            }
        }
        if (apps.count > 0) {
            return (uint32_t)apps[0].processIdentifier;
        }
    }
    NSRunningApplication *front = [[NSWorkspace sharedWorkspace] frontmostApplication];
    return front ? (uint32_t)front.processIdentifier : 0;
}

static uint8_t vimek_modifier_flags(NSEventModifierFlags flags) {
    uint8_t out = 0;
    if (flags & NSEventModifierFlagShift) {
        out |= VIMEK_IME_FLAG_SHIFT;
    }
    if (flags & NSEventModifierFlagCapsLock) {
        out |= VIMEK_IME_FLAG_CAPS;
    }
    if (flags & NSEventModifierFlagControl) {
        out |= VIMEK_IME_FLAG_CTRL;
    }
    if (flags & NSEventModifierFlagOption) {
        out |= VIMEK_IME_FLAG_ALT;
    }
    if (flags & NSEventModifierFlagCommand) {
        out |= VIMEK_IME_FLAG_WIN;
    }
    return out;
}

@interface VimekIMKInputController : IMKInputController {
    VimekImkClient *_bridge;
    NSString *_markedText;
}
@end

@implementation VimekIMKInputController

- (instancetype)initWithServer:(IMKServer *)server delegate:(id)delegate client:(id)inputClient {
    self = [super initWithServer:server delegate:delegate client:inputClient];
    if (self) {
        _bridge = vimek_imk_client_new();
        _markedText = @"";
    }
    return self;
}

- (void)dealloc {
    if (_bridge) {
        vimek_imk_client_free(_bridge);
        _bridge = NULL;
    }
}

- (NSUInteger)recognizedEvents:(id)sender {
    (void)sender;
    return NSEventMaskKeyDown;
}

- (void)activateServer:(id)sender {
    [super activateServer:sender];
    if (!_bridge) {
        return;
    }
    NSString *bid = vimek_client_bundle_id(sender);
    uint32_t pid = vimek_client_pid(bid);
    VimekCaretBox caret = vimek_query_caret(sender);
    int32_t secure = IsSecureEventInputEnabled() ? 1 : 0;
    vimek_imk_focus(
        _bridge,
        pid,
        bid.UTF8String,
        (int64_t)(uintptr_t)sender,
        1,
        1,
        secure,
        caret.valid,
        caret.left,
        caret.top,
        caret.right,
        caret.bottom
    );
}

- (void)deactivateServer:(id)sender {
    if (_markedText.length > 0 && sender) {
        @try {
            [sender insertText:_markedText replacementRange:NSMakeRange(NSNotFound, 0)];
        } @catch (NSException *ignored) {
            (void)ignored;
        }
        _markedText = @"";
    }
    if (_bridge) {
        NSString *bid = vimek_client_bundle_id(sender);
        uint32_t pid = vimek_client_pid(bid);
        vimek_imk_focus(_bridge, pid, bid.UTF8String, (int64_t)(uintptr_t)sender, 0, 0, 0, 0, 0, 0, 0, 0);
    }
    [super deactivateServer:sender];
}

- (void)commitComposition:(id)sender {
    if (_markedText.length > 0 && sender) {
        @try {
            [sender insertText:_markedText replacementRange:NSMakeRange(NSNotFound, 0)];
        } @catch (NSException *ignored) {
            (void)ignored;
        }
        _markedText = @"";
    }
    if (_bridge) {
        vimek_imk_composition_terminated(_bridge);
    }
}

- (BOOL)handleEvent:(NSEvent *)event client:(id)sender {
    if (!_bridge || !event || event.type != NSEventTypeKeyDown) {
        return NO;
    }
    NSString *bid = vimek_client_bundle_id(sender);
    uint32_t pid = vimek_client_pid(bid);
    VimekCaretBox caret = vimek_query_caret(sender);
    uint8_t flags = vimek_modifier_flags(event.modifierFlags);
    int32_t secure = IsSecureEventInputEnabled() ? 1 : 0;

    VimekImkAction action = vimek_imk_handle_key(
        _bridge,
        pid,
        bid.UTF8String,
        (int64_t)(uintptr_t)sender,
        event.keyCode,
        flags,
        event.isARepeat ? 1 : 0,
        1,
        secure,
        caret.valid,
        caret.left,
        caret.top,
        caret.right,
        caret.bottom
    );

    BOOL handled = NO;
    NSString *text = action.text_utf8 ? [NSString stringWithUTF8String:action.text_utf8] : @"";
    if (!text) {
        text = @"";
    }

    @try {
        switch (action.kind) {
            case VIMEK_IMK_ACTION_PASS:
                handled = NO;
                break;

            case VIMEK_IMK_ACTION_SWALLOW:
                handled = YES;
                break;

            case VIMEK_IMK_ACTION_UPDATE_COMPOSITION: {
                _markedText = text;
                id markedObj = text;
                if (action.underline && text.length > 0) {
                    NSDictionary *attrs = @{
                        NSUnderlineStyleAttributeName: @(NSUnderlineStyleSingle),
                    };
                    markedObj = [[NSAttributedString alloc] initWithString:text attributes:attrs];
                }
                NSUInteger cursor = MIN((NSUInteger)action.cursor_utf16, text.length);
                [sender setMarkedText:markedObj
                       selectionRange:NSMakeRange(cursor, 0)
                     replacementRange:NSMakeRange(NSNotFound, 0)];
                // Send updated caret position after marked text layout.
                VimekCaretBox updated = vimek_query_caret(sender);
                if (updated.valid) {
                    vimek_imk_caret(_bridge, pid, bid.UTF8String, 1, updated.left, updated.top, updated.right, updated.bottom);
                }
                handled = YES;
                break;
            }

            case VIMEK_IMK_ACTION_COMMIT:
                _markedText = @"";
                [sender insertText:text replacementRange:NSMakeRange(NSNotFound, 0)];
                handled = YES;
                break;

            case VIMEK_IMK_ACTION_COMMIT_AND_PASS:
                _markedText = @"";
                if (text.length > 0) {
                    [sender insertText:text replacementRange:NSMakeRange(NSNotFound, 0)];
                }
                handled = NO;
                break;

            case VIMEK_IMK_ACTION_REPLACE_AND_COMMIT: {
                _markedText = @"";
                uint32_t del = action.delete_before_utf16;
                NSRange marked = [sender markedRange];
                [sender setMarkedText:@""
                       selectionRange:NSMakeRange(0, 0)
                     replacementRange:NSMakeRange(NSNotFound, 0)];
                BOOL replaced = NO;
                if (del > 0) {
                    NSRange sel = [sender selectedRange];
                    if (sel.location != NSNotFound && sel.location >= del) {
                        NSRange replaceRange = NSMakeRange(sel.location - del, del + sel.length);
                        [sender insertText:text replacementRange:replaceRange];
                        replaced = YES;
                    } else if (marked.location != NSNotFound && marked.location >= del) {
                        NSRange replaceRange = NSMakeRange(marked.location - del, del);
                        [sender insertText:text replacementRange:replaceRange];
                        replaced = YES;
                    }
                }
                if (replaced) {
                    handled = YES;
                } else if (text.length > 0) {
                    [sender insertText:text replacementRange:NSMakeRange(NSNotFound, 0)];
                    handled = YES;
                } else {
                    // Never post synthetic CGEvents from the IMK process; pass back so the
                    // client handles native deletion when no usable range is exposed.
                    handled = NO;
                }
                break;
            }

            case VIMEK_IMK_ACTION_CANCEL_COMPOSITION:
                _markedText = @"";
                [sender setMarkedText:@""
                       selectionRange:NSMakeRange(0, 0)
                     replacementRange:NSMakeRange(NSNotFound, 0)];
                handled = YES;
                break;

            default:
                handled = NO;
                break;
        }
    } @catch (NSException *ignored) {
        (void)ignored;
        handled = NO;
    }

    vimek_imk_action_free(action);
    return handled;
}

- (NSMenu *)menu {
    NSMenu *menu = [[NSMenu alloc] initWithTitle:@"VIMEK"];
    NSMenuItem *item = [[NSMenuItem alloc] initWithTitle:@"Mở Bảng điều khiển VIMEK…"
                                                  action:@selector(openVimekSettings:)
                                           keyEquivalent:@""];
    item.target = self;
    [menu addItem:item];
    return menu;
}

- (void)openVimekSettings:(id)sender {
    (void)sender;
    NSURL *appURL = [[NSWorkspace sharedWorkspace] URLForApplicationWithBundleIdentifier:@"vn.grazt.vimek"];
    if (!appURL) {
        return;
    }
    NSWorkspaceOpenConfiguration *config = [NSWorkspaceOpenConfiguration configuration];
    config.arguments = @[@"--settings"];
    [[NSWorkspace sharedWorkspace] openApplicationAtURL:appURL configuration:config completionHandler:nil];
}

@end

int main(int argc, const char *argv[]) {
    (void)argc;
    (void)argv;
    @autoreleasepool {
        NSString *bundleId = [[NSBundle mainBundle] bundleIdentifier];
        if (!bundleId) {
            bundleId = @"vn.grazt.vimek.inputmethod";
        }
        IMKServer *server = [[IMKServer alloc] initWithName:kVimekConnectionName
                                           bundleIdentifier:bundleId];
        (void)server;
        [[NSApplication sharedApplication] run];
    }
    return 0;
}

