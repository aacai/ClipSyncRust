#import <AppKit/AppKit.h>
#import <QuartzCore/QuartzCore.h>

#if __has_include(<AppKit/NSGlassEffectView.h>)
#import <AppKit/NSGlassEffectView.h>

API_AVAILABLE(macos(26.0))
@interface CSWindowGlassView : NSGlassEffectView
@property (nonatomic, strong) CSWindowGlassView *toolbar;
@property (nonatomic, strong) NSView *backdrop;
@end

@implementation CSWindowGlassView
- (NSView *)hitTest:(NSPoint)point {
    (void)point;
    return nil;
}
@end

API_AVAILABLE(macos(26.0))
static CSWindowGlassView *make_glass(NSRect frame, CGFloat radius, NSGlassEffectViewStyle style) {
    CSWindowGlassView *glass = [[CSWindowGlassView alloc] initWithFrame:frame];
    glass.style = style;
    glass.cornerRadius = radius;
    glass.contentView = [[NSView alloc] initWithFrame:glass.bounds];
    glass.contentView.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    return glass;
}
#endif

int cs_liquid_glass_available(void) {
#if __has_include(<AppKit/NSGlassEffectView.h>)
    if (@available(macOS 26.0, *)) return 1;
#endif
    return 0;
}

void *cs_liquid_glass_install(void *rawView) {
#if __has_include(<AppKit/NSGlassEffectView.h>)
    if (@available(macOS 26.0, *)) {
        NSView *view = (__bridge NSView *)rawView;
        NSView *container = view.superview;
        if (container == nil) return NULL;

        CSWindowGlassView *glass = make_glass(view.frame, 22, NSGlassEffectViewStyleRegular);
        glass.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;

        CSWindowGlassView *toolbar = make_glass(NSZeroRect, 24, NSGlassEffectViewStyleClear);
        toolbar.hidden = YES;
        glass.toolbar = toolbar;

        [container addSubview:glass positioned:NSWindowBelow relativeTo:view];
        [container addSubview:toolbar positioned:NSWindowAbove relativeTo:glass];
        return (__bridge void *)glass;
    }
#endif
    return NULL;
}

void cs_liquid_glass_update(void *rawGlass, int dark) {
#if __has_include(<AppKit/NSGlassEffectView.h>)
    if (@available(macOS 26.0, *)) {
        CSWindowGlassView *glass = (__bridge CSWindowGlassView *)rawGlass;
        glass.appearance = [NSAppearance appearanceNamed:dark ? NSAppearanceNameDarkAqua : NSAppearanceNameAqua];
        glass.tintColor = dark ? [NSColor colorWithWhite:0.08 alpha:0.55] : [NSColor colorWithWhite:1 alpha:0.48];
        glass.toolbar.appearance = glass.appearance;
        glass.toolbar.tintColor = dark ? [NSColor colorWithWhite:0.29 alpha:0.42] : [NSColor colorWithWhite:1 alpha:0.52];
    }
#endif
}

void cs_liquid_glass_toolbar(void *rawGlass, double x, double y, double width, double height) {
#if __has_include(<AppKit/NSGlassEffectView.h>)
    if (@available(macOS 26.0, *)) {
        CSWindowGlassView *glass = (__bridge CSWindowGlassView *)rawGlass;
        CSWindowGlassView *toolbar = glass.toolbar;
        toolbar.hidden = width <= 0 || height <= 0;
        if (toolbar.hidden) return;

        NSRect base = glass.frame;
        CGFloat toolbarHeight = height * NSHeight(base);
        CGFloat toolbarY = NSMinY(base) + y * NSHeight(base);
        if (!glass.superview.isFlipped) {
            toolbarY = NSMaxY(base) - y * NSHeight(base) - toolbarHeight;
        }
        toolbar.frame = NSMakeRect(
            NSMinX(base) + x * NSWidth(base),
            toolbarY,
            width * NSWidth(base),
            toolbarHeight
        );
    }
#endif
}

void *cs_card_glass_install(void *rawView) {
#if __has_include(<AppKit/NSGlassEffectView.h>)
    if (@available(macOS 26.0, *)) {
        NSView *view = (__bridge NSView *)rawView;
        NSView *container = view.superview;
        if (container == nil) return NULL;
        NSView *backdrop = [[NSView alloc] initWithFrame:view.frame];
        backdrop.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
        backdrop.wantsLayer = YES;
        backdrop.layer.masksToBounds = YES;

        CSWindowGlassView *glass = make_glass(NSZeroRect, 20, NSGlassEffectViewStyleRegular);
        glass.backdrop = backdrop;
        [container addSubview:backdrop positioned:NSWindowBelow relativeTo:view];
        [container addSubview:glass positioned:NSWindowAbove relativeTo:backdrop];
        return (__bridge void *)glass;
    }
#endif
    return NULL;
}

void cs_card_glass_background(void *rawGlass, const char *path, unsigned int color, double dim, int dark) {
#if __has_include(<AppKit/NSGlassEffectView.h>)
    if (@available(macOS 26.0, *)) {
        CSWindowGlassView *glass = (__bridge CSWindowGlassView *)rawGlass;
        NSView *backdrop = glass.backdrop;
        NSImage *image = path ? [[NSImage alloc] initWithContentsOfFile:[NSString stringWithUTF8String:path]] : nil;
        CGImageRef pixels = [image CGImageForProposedRect:NULL context:nil hints:nil];
        backdrop.layer.backgroundColor = [NSColor colorWithRed:((color >> 24) & 255) / 255.0
            green:((color >> 16) & 255) / 255.0 blue:((color >> 8) & 255) / 255.0 alpha:1].CGColor;
        backdrop.layer.contents = (__bridge id)pixels;
        backdrop.layer.contentsGravity = kCAGravityResizeAspectFill;
        [backdrop.subviews makeObjectsPerformSelector:@selector(removeFromSuperview)];
        if (pixels && dim > 0) {
            NSView *shade = [[NSView alloc] initWithFrame:backdrop.bounds];
            shade.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
            shade.wantsLayer = YES;
            shade.layer.backgroundColor = [NSColor colorWithWhite:0 alpha:dim].CGColor;
            [backdrop addSubview:shade];
        }
        glass.appearance = [NSAppearance appearanceNamed:dark ? NSAppearanceNameDarkAqua : NSAppearanceNameAqua];
    }
#endif
}

void cs_card_glass_frame(void *rawGlass, double x, double y, double w, double h) {
#if __has_include(<AppKit/NSGlassEffectView.h>)
    if (@available(macOS 26.0, *)) {
        CSWindowGlassView *glass = (__bridge CSWindowGlassView *)rawGlass;
        NSRect base = glass.backdrop.frame;
        CGFloat top = glass.superview.isFlipped ? NSMinY(base) + y : NSMaxY(base) - y - h;
        NSRect frame = NSMakeRect(NSMinX(base) + x, top, w, h);
        if (!NSEqualRects(frame, glass.frame)) glass.frame = frame;
    }
#endif
}
