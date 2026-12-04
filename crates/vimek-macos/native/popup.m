// Floating non-activating NSPanel for AI suggestion candidates on macOS.
// Never steals key/main focus, works across Spaces and fullscreen apps, follows system light/dark
// theme, and supports clicking a candidate directly.

#import <Cocoa/Cocoa.h>
#import "vimek_bridge.h"

@interface VimekCandidatePanel : NSPanel
@end

@implementation VimekCandidatePanel
- (BOOL)canBecomeKeyWindow {
    return NO;
}
- (BOOL)canBecomeMainWindow {
    return NO;
}
@end

@interface VimekCandidateView : NSView
@property (nonatomic, strong) NSArray<NSDictionary *> *items;
@property (nonatomic, assign) NSInteger page;
@property (nonatomic, assign) NSInteger totalPages;
@property (nonatomic, assign) BOOL dark;
@property (nonatomic, strong) NSMutableArray<NSValue *> *itemRects;
@end

@implementation VimekCandidateView

- (BOOL)isFlipped {
    return YES;
}

- (NSDictionary *)keyAttrs {
    NSColor *color = self.dark
        ? [NSColor colorWithSRGBRed:110.0/255.0 green:168.0/255.0 blue:254.0/255.0 alpha:1.0]
        : [NSColor colorWithSRGBRed:37.0/255.0 green:99.0/255.0 blue:235.0/255.0 alpha:1.0];
    return @{
        NSFontAttributeName: [NSFont systemFontOfSize:12.5 weight:NSFontWeightSemibold],
        NSForegroundColorAttributeName: color,
    };
}

- (NSDictionary *)textAttrs {
    NSColor *color = self.dark
        ? [NSColor colorWithSRGBRed:236.0/255.0 green:236.0/255.0 blue:240.0/255.0 alpha:1.0]
        : [NSColor colorWithSRGBRed:24.0/255.0 green:24.0/255.0 blue:28.0/255.0 alpha:1.0];
    return @{
        NSFontAttributeName: [NSFont systemFontOfSize:13.5 weight:NSFontWeightRegular],
        NSForegroundColorAttributeName: color,
    };
}

- (NSSize)measureAndLayout {
    const CGFloat padX = 10.0;
    const CGFloat padY = 7.0;
    const CGFloat gapKey = 4.0;
    const CGFloat gapItem = 14.0;

    NSDictionary *kAttrs = [self keyAttrs];
    NSDictionary *tAttrs = [self textAttrs];
    self.itemRects = [NSMutableArray array];

    CGFloat x = padX;
    CGFloat maxH = 18.0;
    NSUInteger count = self.items.count;
    for (NSUInteger i = 0; i < count; i++) {
        NSDictionary *entry = self.items[i];
        NSString *key = [entry[@"key"] isKindOfClass:[NSString class]] ? entry[@"key"] : @"";
        NSString *text = [entry[@"text"] isKindOfClass:[NSString class]] ? entry[@"text"] : @"";
        NSSize ks = [key sizeWithAttributes:kAttrs];
        NSSize ts = [text sizeWithAttributes:tAttrs];
        CGFloat itemW = ks.width + gapKey + ts.width;
        CGFloat itemH = MAX(ks.height, ts.height);
        maxH = MAX(maxH, itemH);
        [self.itemRects addObject:[NSValue valueWithRect:NSMakeRect(x - 3.0, padY - 2.0, itemW + 6.0, itemH + 4.0)]];
        x += itemW;
        if (i + 1 < count || self.totalPages > 1) {
            x += gapItem;
        }
    }
    if (self.totalPages > 1) {
        NSString *badge = [NSString stringWithFormat:@"%ld/%ld PgDn", (long)self.page, (long)self.totalPages];
        NSSize bs = [badge sizeWithAttributes:kAttrs];
        x += bs.width;
        maxH = MAX(maxH, bs.height);
    }
    return NSMakeSize(ceil(x + padX), ceil(maxH + 2.0 * padY));
}

- (void)drawRect:(NSRect)dirtyRect {
    (void)dirtyRect;
    NSRect bounds = self.bounds;
    NSBezierPath *path = [NSBezierPath bezierPathWithRoundedRect:NSInsetRect(bounds, 0.5, 0.5) xRadius:8.5 yRadius:8.5];

    NSColor *bg = self.dark
        ? [NSColor colorWithSRGBRed:32.0/255.0 green:34.0/255.0 blue:40.0/255.0 alpha:0.97]
        : [NSColor colorWithSRGBRed:1.0 green:1.0 blue:1.0 alpha:0.98];
    NSColor *border = self.dark
        ? [NSColor colorWithSRGBRed:76.0/255.0 green:82.0/255.0 blue:94.0/255.0 alpha:1.0]
        : [NSColor colorWithSRGBRed:204.0/255.0 green:208.0/255.0 blue:216.0/255.0 alpha:1.0];

    [bg setFill];
    [path fill];
    [border setStroke];
    path.lineWidth = 1.0;
    [path stroke];

    const CGFloat padX = 10.0;
    const CGFloat padY = 7.0;
    const CGFloat gapKey = 4.0;
    const CGFloat gapItem = 14.0;

    NSDictionary *kAttrs = [self keyAttrs];
    NSDictionary *tAttrs = [self textAttrs];

    CGFloat x = padX;
    NSUInteger count = self.items.count;
    for (NSUInteger i = 0; i < count; i++) {
        NSDictionary *entry = self.items[i];
        NSString *key = [entry[@"key"] isKindOfClass:[NSString class]] ? entry[@"key"] : @"";
        NSString *text = [entry[@"text"] isKindOfClass:[NSString class]] ? entry[@"text"] : @"";
        NSSize ks = [key sizeWithAttributes:kAttrs];
        NSSize ts = [text sizeWithAttributes:tAttrs];
        CGFloat keyY = padY + MAX(0.0, (ts.height - ks.height) * 0.5);
        [key drawAtPoint:NSMakePoint(x, keyY) withAttributes:kAttrs];
        x += ks.width + gapKey;
        [text drawAtPoint:NSMakePoint(x, padY) withAttributes:tAttrs];
        x += ts.width;
        if (i + 1 < count || self.totalPages > 1) {
            x += gapItem;
        }
    }
    if (self.totalPages > 1) {
        NSString *badge = [NSString stringWithFormat:@"%ld/%ld PgDn", (long)self.page, (long)self.totalPages];
        [badge drawAtPoint:NSMakePoint(x, padY + 1.0) withAttributes:kAttrs];
    }
}

- (BOOL)acceptsFirstMouse:(NSEvent *)event {
    (void)event;
    return YES;
}

- (void)mouseDown:(NSEvent *)event {
    NSPoint pt = [self convertPoint:event.locationInWindow fromView:nil];
    for (NSUInteger i = 0; i < self.itemRects.count; i++) {
        if (NSPointInRect(pt, [self.itemRects[i] rectValue])) {
            vimek_rust_on_popup_click((int32_t)i);
            return;
        }
    }
}

@end

static VimekCandidatePanel *gPopupPanel = nil;
static VimekCandidateView *gPopupView = nil;

static void vimek_ensure_popup_on_main(void) {
    if (gPopupPanel) {
        return;
    }
    NSRect frame = NSMakeRect(0, 0, 200, 34);
    gPopupPanel = [[VimekCandidatePanel alloc]
        initWithContentRect:frame
                  styleMask:(NSWindowStyleMaskBorderless | NSWindowStyleMaskNonactivatingPanel)
                    backing:NSBackingStoreBuffered
                      defer:NO];
    gPopupPanel.level = NSPopUpMenuWindowLevel;
    gPopupPanel.opaque = NO;
    gPopupPanel.backgroundColor = [NSColor clearColor];
    gPopupPanel.hasShadow = YES;
    gPopupPanel.hidesOnDeactivate = NO;
    gPopupPanel.floatingPanel = YES;
    gPopupPanel.becomesKeyOnlyIfNeeded = YES;
    gPopupPanel.collectionBehavior =
        NSWindowCollectionBehaviorCanJoinAllSpaces |
        NSWindowCollectionBehaviorFullScreenAuxiliary |
        NSWindowCollectionBehaviorTransient |
        NSWindowCollectionBehaviorIgnoresCycle;

    gPopupView = [[VimekCandidateView alloc] initWithFrame:frame];
    gPopupPanel.contentView = gPopupView;
}

static void vimek_position_popup_on_main(
    NSSize size,
    int32_t caret_l,
    int32_t caret_t,
    int32_t caret_r,
    int32_t caret_b
) {
    (void)caret_r;
    NSArray<NSScreen *> *screens = [NSScreen screens];
    if (screens.count == 0) {
        return;
    }
    CGFloat primaryH = screens[0].frame.size.height;
    // Convert global top-left Quartz caret coordinates to AppKit bottom-left screen coordinates.
    CGFloat cocoaX = (CGFloat)caret_l;
    CGFloat cocoaCaretBottom = primaryH - (CGFloat)caret_b;
    CGFloat cocoaCaretTop = primaryH - (CGFloat)caret_t;

    NSScreen *target = screens[0];
    NSPoint probe = NSMakePoint(cocoaX, cocoaCaretBottom);
    for (NSScreen *scr in screens) {
        if (NSPointInRect(probe, scr.frame)) {
            target = scr;
            break;
        }
    }
    NSRect visible = target.visibleFrame;

    CGFloat x = cocoaX;
    CGFloat y = cocoaCaretBottom - size.height - 6.0;
    if (y < visible.origin.y) {
        y = cocoaCaretTop + 6.0;
    }
    if (y + size.height > NSMaxY(visible)) {
        y = NSMaxY(visible) - size.height;
    }
    if (y < visible.origin.y) {
        y = visible.origin.y;
    }
    if (x + size.width > NSMaxX(visible)) {
        x = NSMaxX(visible) - size.width - 4.0;
    }
    if (x < visible.origin.x) {
        x = visible.origin.x + 4.0;
    }

    [gPopupPanel setFrame:NSMakeRect(floor(x), floor(y), size.width, size.height) display:YES];
}

void vimek_mac_popup_show(
    const char *json_utf8,
    int32_t caret_l,
    int32_t caret_t,
    int32_t caret_r,
    int32_t caret_b,
    int32_t dark
) {
    if (!json_utf8) {
        return;
    }
    NSString *jsonStr = [NSString stringWithUTF8String:json_utf8];
    if (!jsonStr) {
        return;
    }
    dispatch_async(dispatch_get_main_queue(), ^{
        vimek_ensure_popup_on_main();
        NSData *data = [jsonStr dataUsingEncoding:NSUTF8StringEncoding];
        NSDictionary *dict = [NSJSONSerialization JSONObjectWithData:data options:0 error:nil];
        if (![dict isKindOfClass:[NSDictionary class]]) {
            [gPopupPanel orderOut:nil];
            return;
        }
        NSArray *items = dict[@"items"];
        if (![items isKindOfClass:[NSArray class]] || items.count == 0) {
            [gPopupPanel orderOut:nil];
            return;
        }
        gPopupView.items = items;
        gPopupView.page = [dict[@"page"] integerValue];
        gPopupView.totalPages = [dict[@"total_pages"] integerValue];
        gPopupView.dark = dark != 0;

        NSSize size = [gPopupView measureAndLayout];
        gPopupView.frame = NSMakeRect(0, 0, size.width, size.height);
        vimek_position_popup_on_main(size, caret_l, caret_t, caret_r, caret_b);
        [gPopupView setNeedsDisplay:YES];
        [gPopupPanel orderFrontRegardless];
    });
}

void vimek_mac_popup_move(int32_t caret_l, int32_t caret_t, int32_t caret_r, int32_t caret_b) {
    dispatch_async(dispatch_get_main_queue(), ^{
        if (!gPopupPanel || !gPopupPanel.visible) {
            return;
        }
        vimek_position_popup_on_main(gPopupPanel.frame.size, caret_l, caret_t, caret_r, caret_b);
    });
}

void vimek_mac_popup_hide(void) {
    dispatch_async(dispatch_get_main_queue(), ^{
        if (gPopupPanel) {
            [gPopupPanel orderOut:nil];
        }
    });
}

