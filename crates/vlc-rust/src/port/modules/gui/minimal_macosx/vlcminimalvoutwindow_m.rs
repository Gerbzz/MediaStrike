//! Pure-Rust port of `videolan/vlc` `modules/gui/minimal_macosx/VLCMinimalVoutWindow.m`.
//!
//! Upstream file: `modules/gui/minimal_macosx/VLCMinimalVoutWindow.m` (and `VLCMinimalVoutWindow.h`)
//! Copyright (C) 2007-2017 VLC authors and VideoLAN
//! Authors: Pierre d'Herbemont, Felix Paul Kühne
//! License: LGPL-2.1-or-later

#[allow(unused_imports)]
use crate::prelude::*;

/// Window style mask corresponding to `NSWindowStyleMaskBorderless`.
pub const NS_WINDOW_STYLE_MASK_BORDERLESS: u32 = 0;

/// Presentation option corresponding to `NSApplicationPresentationDefault`.
pub const NS_APPLICATION_PRESENTATION_DEFAULT: u32 = 0;
/// Presentation option corresponding to `NSApplicationPresentationAutoHideDock`.
pub const NS_APPLICATION_PRESENTATION_AUTO_HIDE_DOCK: u32 = 1 << 0;
/// Presentation option corresponding to `NSApplicationPresentationAutoHideMenuBar`.
pub const NS_APPLICATION_PRESENTATION_AUTO_HIDE_MENU_BAR: u32 = 1 << 2;

/// Cocoa 2D point (`NSPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NSPoint {
    pub x: f64,
    pub y: f64,
}

/// Cocoa 2D size (`NSSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NSSize {
    pub width: f64,
    pub height: f64,
}

/// Cocoa rectangle (`NSRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NSRect {
    pub origin: NSPoint,
    pub size: NSSize,
}

/// Helper matching `NSMakePoint`.
pub const fn ns_make_point(x: f64, y: f64) -> NSPoint {
    NSPoint { x, y }
}

/// Helper matching `NSMakeSize`.
pub const fn ns_make_size(width: f64, height: f64) -> NSSize {
    NSSize { width, height }
}

/// Helper matching `NSMakeRect`.
pub const fn ns_make_rect(x: f64, y: f64, width: f64, height: f64) -> NSRect {
    NSRect {
        origin: NSPoint { x, y },
        size: NSSize { width, height },
    }
}

/// Helper matching `NSMinX`.
pub const fn ns_min_x(rect: NSRect) -> f64 {
    rect.origin.x
}

/// Helper matching `NSMaxX`.
pub fn ns_max_x(rect: NSRect) -> f64 {
    rect.origin.x + rect.size.width
}

/// Helper matching `NSMinY`.
pub const fn ns_min_y(rect: NSRect) -> f64 {
    rect.origin.y
}

/// Helper matching `NSMaxY`.
pub fn ns_max_y(rect: NSRect) -> f64 {
    rect.origin.y + rect.size.height
}

/// Cocoa window backing store mode (`NSBackingStoreType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NSBackingStoreType {
    Retained,
    Nonretained,
    #[default]
    Buffered,
}

/// Minimal `NSColor` representation for window background state.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum NSColor {
    Black,
    Rgba { r: f64, g: f64, b: f64, a: f64 },
}

impl Default for NSColor {
    fn default() -> Self {
        Self::Black
    }
}

impl NSColor {
    /// Returns `[NSColor blackColor]`.
    pub const fn black_color() -> Self {
        Self::Black
    }
}

/// Screen descriptor mirroring `NSScreen` + `NSScreen (VLCAdditions)` from `misc.h`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ScreenInfo {
    pub frame: NSRect,
    pub has_menu_bar: bool,
    pub has_dock: bool,
}

impl Default for ScreenInfo {
    fn default() -> Self {
        Self {
            frame: ns_make_rect(0.0, 0.0, 1920.0, 1080.0),
            has_menu_bar: true,
            has_dock: true,
        }
    }
}

impl ScreenInfo {
    /// Creates a new screen descriptor.
    pub const fn new(frame: NSRect, has_menu_bar: bool, has_dock: bool) -> Self {
        Self {
            frame,
            has_menu_bar,
            has_dock,
        }
    }

    /// Mirrors `[NSScreen frame]`.
    pub const fn frame(&self) -> NSRect {
        self.frame
    }

    /// Mirrors `[NSScreen hasMenuBar]`.
    pub const fn has_menu_bar(&self) -> bool {
        self.has_menu_bar
    }

    /// Mirrors `[NSScreen hasDock]`.
    pub const fn has_dock(&self) -> bool {
        self.has_dock
    }
}

/// Shared application presentation state mirroring `NSApp` presentation options.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ApplicationState {
    presentation_options: u32,
}

impl ApplicationState {
    /// Creates a new `ApplicationState` with default presentation options.
    pub const fn new() -> Self {
        Self {
            presentation_options: NS_APPLICATION_PRESENTATION_DEFAULT,
        }
    }

    /// Mirrors `[NSApp presentationOptions]`.
    pub const fn presentation_options(&self) -> u32 {
        self.presentation_options
    }

    /// Mirrors `[NSApp setPresentationOptions:]`.
    pub fn set_presentation_options(&mut self, options: u32) {
        self.presentation_options = options;
    }
}

/// Pure-Rust representation of `VLCMinimalVoutWindow : NSWindow`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCMinimalVoutWindow {
    initial_frame: NSRect,
    frame: NSRect,
    style_mask: u32,
    backing: NSBackingStoreType,
    defer: bool,
    background_color: NSColor,
    has_shadow: bool,
    movable_by_window_background: bool,
    is_fullscreen: bool,
    display_needs_update: bool,
    last_animated: bool,
    screen: ScreenInfo,
}

impl VLCMinimalVoutWindow {
    /// Mirrors `-(id)initWithContentRect:(NSRect)contentRect` using the default screen.
    pub fn init_with_content_rect(content_rect: NSRect) -> Self {
        Self::init_with_content_rect_on_screen(content_rect, ScreenInfo::default())
    }

    /// Mirrors `-(id)initWithContentRect:(NSRect)contentRect` on a specified screen.
    pub fn init_with_content_rect_on_screen(content_rect: NSRect, screen: ScreenInfo) -> Self {
        let mut window = Self {
            initial_frame: content_rect,
            frame: content_rect,
            style_mask: NS_WINDOW_STYLE_MASK_BORDERLESS,
            backing: NSBackingStoreType::Buffered,
            defer: false,
            background_color: NSColor::black_color(),
            has_shadow: true,
            movable_by_window_background: true,
            is_fullscreen: false,
            display_needs_update: false,
            last_animated: false,
            screen,
        };

        window.center();

        if content_rect.origin.x != 0.0 || content_rect.origin.y != 0.0 {
            let screen_frame = window.screen.frame();
            let top_left = ns_make_point(
                ns_min_x(screen_frame) + content_rect.origin.x,
                ns_max_y(screen_frame) - content_rect.origin.y,
            );
            window.set_frame_top_left_point(top_left);
        }

        window
    }

    /// Validates that `content_rect` has finite, non-negative dimensions.
    pub fn validate_content_rect(content_rect: NSRect) -> VlcResult<()> {
        if !content_rect.origin.x.is_finite()
            || !content_rect.origin.y.is_finite()
            || !content_rect.size.width.is_finite()
            || !content_rect.size.height.is_finite()
        {
            return Err(VlcError::InvalidArg(
                "content_rect coordinates and dimensions must be finite".to_string(),
            ));
        }
        if content_rect.size.width < 0.0 || content_rect.size.height < 0.0 {
            return Err(VlcError::InvalidArg(
                "content_rect width and height must be non-negative".to_string(),
            ));
        }
        Ok(())
    }

    /// Mirrors `[self center]` on the window's current screen.
    pub fn center(&mut self) {
        let sf = self.screen.frame();
        self.frame.origin.x = sf.origin.x + (sf.size.width - self.frame.size.width) * 0.5;
        self.frame.origin.y = sf.origin.y + (sf.size.height - self.frame.size.height) * 0.5;
    }

    /// Mirrors `[self setFrameTopLeftPoint:point]` in Cocoa bottom-left coordinate space.
    pub fn set_frame_top_left_point(&mut self, point: NSPoint) {
        self.frame.origin.x = point.x;
        self.frame.origin.y = point.y - self.frame.size.height;
    }

    /// Mirrors `[self setFrame:frame display:display animate:animate]`.
    pub fn set_frame(&mut self, frame: NSRect, display: bool, animate: bool) {
        self.frame = frame;
        self.display_needs_update = display;
        self.last_animated = animate;
    }

    /// Mirrors `-(void)enterFullscreen`.
    pub fn enter_fullscreen(&mut self, app: &mut ApplicationState) {
        let screen_frame = self.screen.frame();
        let has_menu_bar = self.screen.has_menu_bar();
        let has_dock = self.screen.has_dock();

        self.initial_frame = self.frame;
        self.set_frame(screen_frame, true, true);

        let mut presentation_opts = app.presentation_options();
        if has_menu_bar {
            presentation_opts |= NS_APPLICATION_PRESENTATION_AUTO_HIDE_MENU_BAR;
        }
        if has_menu_bar || has_dock {
            presentation_opts |= NS_APPLICATION_PRESENTATION_AUTO_HIDE_DOCK;
        }
        app.set_presentation_options(presentation_opts);
        self.is_fullscreen = true;
    }

    /// Mirrors `-(void)leaveFullscreen`.
    pub fn leave_fullscreen(&mut self, app: &mut ApplicationState) {
        app.set_presentation_options(NS_APPLICATION_PRESENTATION_DEFAULT);
        let restored = self.initial_frame;
        self.set_frame(restored, true, true);
        self.is_fullscreen = false;
    }

    /// Returns the window's current frame (`[self frame]`).
    pub const fn frame(&self) -> NSRect {
        self.frame
    }

    /// Returns the saved `initialFrame` ivar.
    pub const fn initial_frame(&self) -> NSRect {
        self.initial_frame
    }

    /// Returns the window style mask.
    pub const fn style_mask(&self) -> u32 {
        self.style_mask
    }

    /// Returns the backing store type.
    pub const fn backing(&self) -> NSBackingStoreType {
        self.backing
    }

    /// Returns the `defer` flag passed to `NSWindow`.
    pub const fn defer(&self) -> bool {
        self.defer
    }

    /// Returns the window background color.
    pub const fn background_color(&self) -> NSColor {
        self.background_color
    }

    /// Sets the window background color (`[self setBackgroundColor:]`).
    pub fn set_background_color(&mut self, color: NSColor) {
        self.background_color = color;
    }

    /// Returns whether the window has a shadow (`[self hasShadow]`).
    pub const fn has_shadow(&self) -> bool {
        self.has_shadow
    }

    /// Sets whether the window has a shadow (`[self setHasShadow:]`).
    pub fn set_has_shadow(&mut self, has_shadow: bool) {
        self.has_shadow = has_shadow;
    }

    /// Returns whether the window is movable by its background.
    pub const fn is_movable_by_window_background(&self) -> bool {
        self.movable_by_window_background
    }

    /// Sets whether the window is movable by its background.
    pub fn set_movable_by_window_background(&mut self, movable: bool) {
        self.movable_by_window_background = movable;
    }

    /// Returns whether the window is currently in fullscreen mode.
    pub const fn is_fullscreen(&self) -> bool {
        self.is_fullscreen
    }

    /// Returns whether the last `set_frame` requested display refresh.
    pub const fn display_needs_update(&self) -> bool {
        self.display_needs_update
    }

    /// Returns whether the last `set_frame` requested animation.
    pub const fn last_animated(&self) -> bool {
        self.last_animated
    }

    /// Returns the current screen descriptor (`[self screen]`).
    pub const fn screen(&self) -> &ScreenInfo {
        &self.screen
    }

    /// Updates the screen descriptor associated with this window.
    pub fn set_screen(&mut self, screen: ScreenInfo) {
        self.screen = screen;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_zero_origin_centers_window_and_sets_defaults() {
        let screen = ScreenInfo::new(ns_make_rect(0.0, 0.0, 1920.0, 1080.0), true, true);
        let content_rect = ns_make_rect(0.0, 0.0, 640.0, 480.0);
        let win = VLCMinimalVoutWindow::init_with_content_rect_on_screen(content_rect, screen);

        assert_eq!(win.style_mask(), NS_WINDOW_STYLE_MASK_BORDERLESS);
        assert_eq!(win.backing(), NSBackingStoreType::Buffered);
        assert!(!win.defer());
        assert_eq!(win.background_color(), NSColor::black_color());
        assert!(win.has_shadow());
        assert!(win.is_movable_by_window_background());
        assert_eq!(win.initial_frame(), content_rect);
        assert_eq!(win.frame(), ns_make_rect(640.0, 300.0, 640.0, 480.0));
    }

    #[test]
    fn init_nonzero_origin_positions_from_screen_top_left() {
        let screen = ScreenInfo::new(ns_make_rect(100.0, 50.0, 1280.0, 720.0), false, true);
        let content_rect = ns_make_rect(40.0, 30.0, 320.0, 200.0);
        let win = VLCMinimalVoutWindow::init_with_content_rect_on_screen(content_rect, screen);

        // NSMaxY(screen) = 50 + 720 = 770; top-left = (100 + 40, 770 - 30) = (140, 740)
        // origin.y = 740 - 200 = 540
        assert_eq!(win.frame(), ns_make_rect(140.0, 540.0, 320.0, 200.0));
    }

    #[test]
    fn enter_and_leave_fullscreen_updates_frame_and_presentation_options() {
        let screen = ScreenInfo::new(ns_make_rect(0.0, 0.0, 1440.0, 900.0), true, true);
        let mut win = VLCMinimalVoutWindow::init_with_content_rect_on_screen(
            ns_make_rect(50.0, 60.0, 800.0, 600.0),
            screen,
        );
        let pre_fullscreen = win.frame();
        let mut app = ApplicationState::new();

        win.enter_fullscreen(&mut app);
        assert!(win.is_fullscreen());
        assert_eq!(win.initial_frame(), pre_fullscreen);
        assert_eq!(win.frame(), screen.frame());
        assert!(win.display_needs_update());
        assert!(win.last_animated());
        assert_eq!(
            app.presentation_options(),
            NS_APPLICATION_PRESENTATION_AUTO_HIDE_MENU_BAR
                | NS_APPLICATION_PRESENTATION_AUTO_HIDE_DOCK
        );

        win.leave_fullscreen(&mut app);
        assert!(!win.is_fullscreen());
        assert_eq!(win.frame(), pre_fullscreen);
        assert_eq!(
            app.presentation_options(),
            NS_APPLICATION_PRESENTATION_DEFAULT
        );
    }

    #[test]
    fn enter_fullscreen_secondary_screen_without_menubar_or_dock() {
        let screen = ScreenInfo::new(ns_make_rect(1920.0, 0.0, 1920.0, 1080.0), false, false);
        let mut win = VLCMinimalVoutWindow::init_with_content_rect_on_screen(
            ns_make_rect(0.0, 0.0, 640.0, 360.0),
            screen,
        );
        let mut app = ApplicationState::new();

        win.enter_fullscreen(&mut app);
        assert_eq!(win.frame(), screen.frame());
        assert_eq!(
            app.presentation_options(),
            NS_APPLICATION_PRESENTATION_DEFAULT
        );
    }

    #[test]
    fn validate_content_rect_rejects_invalid_values() {
        assert!(VLCMinimalVoutWindow::validate_content_rect(ns_make_rect(
            0.0, 0.0, 640.0, 480.0
        ))
        .is_ok());
        assert!(VLCMinimalVoutWindow::validate_content_rect(ns_make_rect(
            0.0, 0.0, -1.0, 480.0
        ))
        .is_err());
        assert!(VLCMinimalVoutWindow::validate_content_rect(ns_make_rect(
            f64::NAN,
            0.0,
            640.0,
            480.0
        ))
        .is_err());
    }
}
