//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/extensions/NSScreen+VLCAdditions.m`.
//!
//! Upstream file: `modules/gui/macosx/extensions/NSScreen+VLCAdditions.m` (and `.h`)
//! Copyright (C) 2003-2015 VLC authors and VideoLAN.
//! Upstream license: GPL-2.0-or-later / LGPL-2.1-or-later (VLCKit / MediaStrike pure-Rust port).
//!
//! Provides macOS multi-display helper logic for `NSScreen`:
//! - Resolving screens by CoreGraphics display ID (`screenWithDisplayID:`)
//! - Detecting whether a screen carries the menu bar (`hasMenuBar`) or Dock (`hasDock`)
//! - Blacking out secondary displays during fullscreen playback (`blackoutOtherScreens`)
//!   and restoring them (`unblackoutScreens`)
//! - Updating application presentation options (`setFullscreenPresentationOptions`,
//!   `setNonFullscreenPresentationOptions`) for auto-hiding the menu bar and Dock.

use std::collections::BTreeMap;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, Not};

use crate::prelude::*;

/// CoreGraphics display identifier (`CGDirectDisplayID`, `uint32_t`).
pub type DirectDisplayId = u32;

/// Device description dictionary key storing the screen number (`@"NSScreenNumber"`).
pub const NS_SCREEN_NUMBER_KEY: &str = "NSScreenNumber";

/// Standard macOS status/menu bar height in points (`[[NSStatusBar systemStatusBar] thickness]`).
pub const DEFAULT_MENU_BAR_THICKNESS: f64 = 22.0;

/// Floating window level (`NSFloatingWindowLevel` / `kCGFloatingWindowLevel`),
/// allowing blackout windows to disappear when Exposé / Mission Control is triggered.
pub const NS_FLOATING_WINDOW_LEVEL: i32 = 3;

/// Default application presentation options (`NSApplicationPresentationDefault`).
pub const NS_APPLICATION_PRESENTATION_DEFAULT: u64 = 0;

/// Auto-hide Dock presentation flag (`NSApplicationPresentationAutoHideDock`).
pub const NS_APPLICATION_PRESENTATION_AUTO_HIDE_DOCK: u64 = 1 << 0;

/// Auto-hide menu bar presentation flag (`NSApplicationPresentationAutoHideMenuBar`).
pub const NS_APPLICATION_PRESENTATION_AUTO_HIDE_MENU_BAR: u64 = 1 << 2;

/// 2D point in Cocoa screen coordinates (`NSPoint` / `CGPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size in Cocoa screen coordinates (`NSSize` / `CGSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Rectangle in Cocoa screen coordinates (`NSRect` / `CGRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }
}

/// RGBA color value mirroring `NSColor`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Color {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl Color {
    /// Solid black (`[NSColor blackColor]`).
    pub const BLACK: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };
}

/// Window style mask (`NSWindowStyleMask`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowStyleMask(pub u64);

impl WindowStyleMask {
    /// Borderless window (`NSWindowStyleMaskBorderless`).
    pub const BORDERLESS: Self = Self(0);
}

/// Window backing store type (`NSBackingStoreType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum BackingStoreType {
    Retained = 0,
    Nonretained = 1,
    /// Buffered backing store (`NSBackingStoreBuffered`).
    #[default]
    Buffered = 2,
}

/// Application presentation options bitset (`NSApplicationPresentationOptions`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct PresentationOptions(pub u64);

impl PresentationOptions {
    pub const DEFAULT: Self = Self(NS_APPLICATION_PRESENTATION_DEFAULT);
    pub const AUTO_HIDE_DOCK: Self = Self(NS_APPLICATION_PRESENTATION_AUTO_HIDE_DOCK);
    pub const AUTO_HIDE_MENU_BAR: Self = Self(NS_APPLICATION_PRESENTATION_AUTO_HIDE_MENU_BAR);

    pub const fn from_bits(bits: u64) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u64 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }
}

impl BitOr for PresentationOptions {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for PresentationOptions {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for PresentationOptions {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for PresentationOptions {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

impl Not for PresentationOptions {
    type Output = Self;

    fn not(self) -> Self::Output {
        Self(!self.0)
    }
}

/// Pure-Rust representation of a `VLCWindow` created by `-[NSScreen blackoutOtherScreens]`.
#[derive(Debug, Clone, PartialEq)]
pub struct BlackoutWindow {
    content_rect: Rect,
    style_mask: WindowStyleMask,
    backing: BackingStoreType,
    defer: bool,
    screen_display_id: DirectDisplayId,
    background_color: Color,
    level: i32,
    released_when_closed: bool,
    displayed: bool,
    ordered_front: bool,
    animated_order_front: bool,
    closed: bool,
    animated_close: bool,
}

impl BlackoutWindow {
    /// Mirrors `[[VLCWindow alloc] initWithContentRect:styleMask:backing:defer:screen:]`.
    pub fn new(
        content_rect: Rect,
        style_mask: WindowStyleMask,
        backing: BackingStoreType,
        defer: bool,
        screen_display_id: DirectDisplayId,
    ) -> Self {
        Self {
            content_rect,
            style_mask,
            backing,
            defer,
            screen_display_id,
            background_color: Color::BLACK,
            level: 0,
            released_when_closed: true,
            displayed: false,
            ordered_front: false,
            animated_order_front: false,
            closed: false,
            animated_close: false,
        }
    }

    pub fn set_background_color(&mut self, color: Color) {
        self.background_color = color;
    }

    pub fn set_level(&mut self, level: i32) {
        self.level = level;
    }

    pub fn set_released_when_closed(&mut self, released: bool) {
        self.released_when_closed = released;
    }

    pub fn display_if_needed(&mut self) {
        self.displayed = true;
    }

    pub fn order_front(&mut self, animate: bool) {
        self.ordered_front = true;
        self.animated_order_front = animate;
        self.closed = false;
    }

    /// Mirrors `-[NSWindow close]`.
    pub fn close(&mut self) {
        self.closed = true;
        self.ordered_front = false;
        self.animated_close = false;
    }

    /// Mirrors `-[VLCWindow closeAndAnimate:]`.
    pub fn close_and_animate(&mut self, animate: bool) {
        self.closed = true;
        self.ordered_front = false;
        self.animated_close = animate;
    }

    pub fn content_rect(&self) -> Rect {
        self.content_rect
    }

    pub fn style_mask(&self) -> WindowStyleMask {
        self.style_mask
    }

    pub fn backing(&self) -> BackingStoreType {
        self.backing
    }

    pub fn is_deferred(&self) -> bool {
        self.defer
    }

    pub fn screen_display_id(&self) -> DirectDisplayId {
        self.screen_display_id
    }

    pub fn background_color(&self) -> Color {
        self.background_color
    }

    pub fn level(&self) -> i32 {
        self.level
    }

    pub fn is_released_when_closed(&self) -> bool {
        self.released_when_closed
    }

    pub fn is_displayed(&self) -> bool {
        self.displayed
    }

    pub fn is_ordered_front(&self) -> bool {
        self.ordered_front
    }

    pub fn is_animated_order_front(&self) -> bool {
        self.animated_order_front
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    pub fn is_animated_close(&self) -> bool {
        self.animated_close
    }
}

/// Pure-Rust representation of `NSScreen` with `VLCAdditions`.
#[derive(Debug, Clone, PartialEq)]
pub struct Screen {
    frame: Rect,
    visible_frame: Rect,
    device_description: BTreeMap<String, VlcValue>,
}

impl Screen {
    /// Creates a screen with `NSScreenNumber` populated in `device_description`.
    pub fn new(display_id: DirectDisplayId, frame: Rect, visible_frame: Rect) -> Self {
        let mut device_description = BTreeMap::new();
        device_description.insert(
            NS_SCREEN_NUMBER_KEY.to_string(),
            VlcValue::Int(i64::from(display_id)),
        );
        Self {
            frame,
            visible_frame,
            device_description,
        }
    }

    /// Creates a screen from an explicit `deviceDescription` map.
    pub fn with_device_description(
        frame: Rect,
        visible_frame: Rect,
        device_description: BTreeMap<String, VlcValue>,
    ) -> Self {
        Self {
            frame,
            visible_frame,
            device_description,
        }
    }

    pub fn frame(&self) -> Rect {
        self.frame
    }

    pub fn visible_frame(&self) -> Rect {
        self.visible_frame
    }

    pub fn device_description(&self) -> &BTreeMap<String, VlcValue> {
        &self.device_description
    }

    /// Mirrors `-[NSScreen(VLCAdditions) displayID]`:
    /// `(CGDirectDisplayID)[[[self deviceDescription] objectForKey:@"NSScreenNumber"] intValue]`.
    pub fn display_id(&self) -> DirectDisplayId {
        match self.device_description.get(NS_SCREEN_NUMBER_KEY) {
            Some(VlcValue::Int(v)) => (*v as i32) as DirectDisplayId,
            Some(VlcValue::Float(v)) => (*v as i32) as DirectDisplayId,
            Some(VlcValue::Bool(v)) => u32::from(*v),
            Some(VlcValue::String(s)) => parse_objc_int_value(s) as DirectDisplayId,
            _ => 0,
        }
    }

    /// Mirrors `-[NSScreen(VLCAdditions) isScreen:]`.
    pub fn is_screen(&self, other: &Screen) -> bool {
        self.display_id() == other.display_id()
    }

    /// Mirrors `-[NSScreen(VLCAdditions) hasMenuBar]`.
    pub fn has_menu_bar(&self, screens: &[Screen], screens_have_separate_spaces: bool) -> bool {
        if screens_have_separate_spaces {
            let primary_id = screens.first().map_or(0, Screen::display_id);
            self.display_id() == primary_id
        } else {
            true
        }
    }

    /// Mirrors `-[NSScreen(VLCAdditions) hasDock]`.
    pub fn has_dock(
        &self,
        screens: &[Screen],
        screens_have_separate_spaces: bool,
        menu_bar_thickness: f64,
    ) -> bool {
        let f_menu_bar_thickness = if self.has_menu_bar(screens, screens_have_separate_spaces) {
            menu_bar_thickness
        } else {
            0.0
        };

        if self.visible_frame.size.width < self.frame.size.width {
            true
        } else {
            self.visible_frame.size.height + f_menu_bar_thickness < self.frame.size.height
        }
    }

    /// Computes updated options for `-[NSScreen(VLCAdditions) setFullscreenPresentationOptions]`.
    pub fn fullscreen_presentation_options(
        &self,
        screens: &[Screen],
        screens_have_separate_spaces: bool,
        menu_bar_thickness: f64,
        mut presentation_opts: PresentationOptions,
    ) -> PresentationOptions {
        let has_menu = self.has_menu_bar(screens, screens_have_separate_spaces);
        let has_dock = self.has_dock(screens, screens_have_separate_spaces, menu_bar_thickness);

        if has_menu {
            presentation_opts |= PresentationOptions::AUTO_HIDE_MENU_BAR;
        }
        if has_menu || has_dock {
            presentation_opts |= PresentationOptions::AUTO_HIDE_DOCK;
        }
        presentation_opts
    }

    /// Computes updated options for `-[NSScreen(VLCAdditions) setNonFullscreenPresentationOptions]`.
    pub fn non_fullscreen_presentation_options(
        &self,
        screens: &[Screen],
        screens_have_separate_spaces: bool,
        menu_bar_thickness: f64,
        mut presentation_opts: PresentationOptions,
    ) -> PresentationOptions {
        let has_menu = self.has_menu_bar(screens, screens_have_separate_spaces);
        let has_dock = self.has_dock(screens, screens_have_separate_spaces, menu_bar_thickness);

        if has_menu {
            presentation_opts &= !PresentationOptions::AUTO_HIDE_MENU_BAR;
        }
        if has_menu || has_dock {
            presentation_opts &= !PresentationOptions::AUTO_HIDE_DOCK;
        }
        presentation_opts
    }
}

/// Stateful controller encapsulating `NSScreen` class state (`screens`,
/// `screensHaveSeparateSpaces`, `blackoutWindows`) and `NSApp` presentation options.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenAdditionsState {
    pub screens: Vec<Screen>,
    pub screens_have_separate_spaces: bool,
    pub menu_bar_thickness: f64,
    pub presentation_options: PresentationOptions,
    pub blackout_windows: Vec<BlackoutWindow>,
}

impl Default for ScreenAdditionsState {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl ScreenAdditionsState {
    /// Initializes state matching `+[NSScreen(VLCAdditions) load]` (`blackoutWindows` initialized
    /// with capacity 1).
    pub fn new(screens: Vec<Screen>) -> Self {
        Self {
            screens,
            screens_have_separate_spaces: true,
            menu_bar_thickness: DEFAULT_MENU_BAR_THICKNESS,
            presentation_options: PresentationOptions::DEFAULT,
            blackout_windows: Vec::with_capacity(1),
        }
    }

    /// Mirrors `+[NSScreen(VLCAdditions) screenWithDisplayID:]`.
    pub fn screen_with_display_id(&self, display_id: DirectDisplayId) -> Option<&Screen> {
        self.screens
            .iter()
            .find(|screen| screen.display_id() == display_id)
    }

    /// Checked variant of [`Self::screen_with_display_id`] returning `VlcError::NotFound`.
    pub fn require_screen_with_display_id(
        &self,
        display_id: DirectDisplayId,
    ) -> VlcResult<&Screen> {
        self.screen_with_display_id(display_id)
            .ok_or_else(|| VlcError::NotFound(format!("display ID {display_id}")))
    }

    /// Mirrors `-[NSScreen(VLCAdditions) hasMenuBar]`.
    pub fn has_menu_bar(&self, screen: &Screen) -> bool {
        screen.has_menu_bar(&self.screens, self.screens_have_separate_spaces)
    }

    /// Mirrors `-[NSScreen(VLCAdditions) hasDock]`.
    pub fn has_dock(&self, screen: &Screen) -> bool {
        screen.has_dock(
            &self.screens,
            self.screens_have_separate_spaces,
            self.menu_bar_thickness,
        )
    }

    /// Mirrors `-[NSScreen(VLCAdditions) blackoutOtherScreens]`.
    pub fn blackout_other_screens(&mut self, active_screen: &Screen) {
        for window in &mut self.blackout_windows {
            window.close();
        }
        self.blackout_windows.clear();

        let screens_snapshot = self.screens.clone();
        for screen in &screens_snapshot {
            if active_screen.is_screen(screen) {
                continue;
            }

            let mut screen_rect = screen.frame();
            screen_rect.origin = Point::ZERO;

            let mut blackout_window = BlackoutWindow::new(
                screen_rect,
                WindowStyleMask::BORDERLESS,
                BackingStoreType::Buffered,
                false,
                screen.display_id(),
            );
            blackout_window.set_background_color(Color::BLACK);
            blackout_window.set_level(NS_FLOATING_WINDOW_LEVEL);
            blackout_window.set_released_when_closed(false);
            blackout_window.display_if_needed();
            blackout_window.order_front(true);

            self.blackout_windows.push(blackout_window);
            self.set_fullscreen_presentation_options(screen);
        }
    }

    /// Convenience wrapper resolving `active_display_id` before calling [`Self::blackout_other_screens`].
    pub fn blackout_other_screens_by_id(
        &mut self,
        active_display_id: DirectDisplayId,
    ) -> VlcResult<()> {
        let active = self.require_screen_with_display_id(active_display_id)?.clone();
        self.blackout_other_screens(&active);
        Ok(())
    }

    /// Mirrors `+[NSScreen(VLCAdditions) unblackoutScreens]`.
    pub fn unblackout_screens(&mut self) {
        let screen_ids: Vec<DirectDisplayId> = self
            .blackout_windows
            .iter()
            .map(BlackoutWindow::screen_display_id)
            .collect();

        for (idx, display_id) in screen_ids.into_iter().enumerate() {
            if let Some(screen) = self.screen_with_display_id(display_id).cloned() {
                self.set_non_fullscreen_presentation_options(&screen);
            }
            if let Some(window) = self.blackout_windows.get_mut(idx) {
                window.close_and_animate(true);
            }
        }
    }

    /// Mirrors `-[NSScreen(VLCAdditions) setFullscreenPresentationOptions]`.
    pub fn set_fullscreen_presentation_options(&mut self, screen: &Screen) {
        self.presentation_options = screen.fullscreen_presentation_options(
            &self.screens,
            self.screens_have_separate_spaces,
            self.menu_bar_thickness,
            self.presentation_options,
        );
    }

    /// Mirrors `-[NSScreen(VLCAdditions) setNonFullscreenPresentationOptions]`.
    pub fn set_non_fullscreen_presentation_options(&mut self, screen: &Screen) {
        self.presentation_options = screen.non_fullscreen_presentation_options(
            &self.screens,
            self.screens_have_separate_spaces,
            self.menu_bar_thickness,
            self.presentation_options,
        );
    }
}

/// Parses an integer prefix matching Cocoa's `-[NSString intValue]` semantics.
fn parse_objc_int_value(s: &str) -> i32 {
    let trimmed = s.trim_start();
    let (neg, digits_start) = match trimmed.as_bytes().first() {
        Some(b'-') => (true, &trimmed[1..]),
        Some(b'+') => (false, &trimmed[1..]),
        _ => (false, trimmed),
    };

    let digit_len = digits_start
        .bytes()
        .take_while(|b| b.is_ascii_digit())
        .count();
    if digit_len == 0 {
        return 0;
    }

    let mut acc: i64 = 0;
    for b in &digits_start.as_bytes()[..digit_len] {
        acc = acc.saturating_mul(10).saturating_add(i64::from(b - b'0'));
        if neg && -acc <= i64::from(i32::MIN) {
            return i32::MIN;
        }
        if !neg && acc >= i64::from(i32::MAX) {
            return i32::MAX;
        }
    }

    if neg { (-acc) as i32 } else { acc as i32 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn primary_screen_with_bottom_dock() -> Screen {
        // 1920x1080 with 22pt menu bar and 60pt bottom dock -> visible height 998
        Screen::new(
            1,
            Rect::new(0.0, 0.0, 1920.0, 1080.0),
            Rect::new(0.0, 60.0, 1920.0, 998.0),
        )
    }

    fn secondary_screen_no_dock() -> Screen {
        // 2560x1440 at x=1920, no menu bar (separate spaces), no dock
        Screen::new(
            42,
            Rect::new(1920.0, 0.0, 2560.0, 1440.0),
            Rect::new(1920.0, 0.0, 2560.0, 1440.0),
        )
    }

    fn secondary_screen_side_dock() -> Screen {
        // 2560x1440 with 72pt side dock -> visible width 2488
        Screen::new(
            77,
            Rect::new(1920.0, 0.0, 2560.0, 1440.0),
            Rect::new(1992.0, 0.0, 2488.0, 1440.0),
        )
    }

    #[test]
    fn screen_lookup_and_display_id_parsing() {
        let mut desc = BTreeMap::new();
        desc.insert(
            NS_SCREEN_NUMBER_KEY.to_string(),
            VlcValue::String(" 69733248px".to_string()),
        );
        let parsed = Screen::with_device_description(
            Rect::new(0.0, 0.0, 1440.0, 900.0),
            Rect::new(0.0, 0.0, 1440.0, 878.0),
            desc,
        );
        assert_eq!(parsed.display_id(), 69733248);

        let state = ScreenAdditionsState::new(vec![
            primary_screen_with_bottom_dock(),
            secondary_screen_no_dock(),
            parsed.clone(),
        ]);
        assert_eq!(
            state.screen_with_display_id(42).map(Screen::display_id),
            Some(42)
        );
        assert!(state.screen_with_display_id(999).is_none());
        assert!(matches!(
            state.require_screen_with_display_id(999),
            Err(VlcError::NotFound(_))
        ));
        assert!(parsed.is_screen(&state.screens[2]));
    }

    #[test]
    fn menu_bar_and_dock_detection() {
        // Separate spaces enabled: only first screen has menu bar.
        let primary = primary_screen_with_bottom_dock();
        let secondary_clean = secondary_screen_no_dock();
        let secondary_side = secondary_screen_side_dock();
        let primary_no_dock = Screen::new(
            1,
            Rect::new(0.0, 0.0, 1920.0, 1080.0),
            Rect::new(0.0, 0.0, 1920.0, 1058.0), // exactly 1080 - 22 menu bar
        );

        let mut state = ScreenAdditionsState::new(vec![
            primary.clone(),
            secondary_clean.clone(),
            secondary_side.clone(),
        ]);
        state.screens_have_separate_spaces = true;

        assert!(state.has_menu_bar(&primary));
        assert!(!state.has_menu_bar(&secondary_clean));
        assert!(state.has_dock(&primary));
        assert!(!state.has_dock(&secondary_clean));
        assert!(state.has_dock(&secondary_side));
        assert!(!primary_no_dock.has_dock(
            &[primary_no_dock.clone(), secondary_clean.clone()],
            true,
            DEFAULT_MENU_BAR_THICKNESS
        ));

        // Legacy mode (screensHaveSeparateSpaces == NO): all screens report hasMenuBar == YES.
        state.screens_have_separate_spaces = false;
        assert!(state.has_menu_bar(&secondary_clean));
        // Secondary clean has visible height 1440 == frame height 1440, so 1440 + 22 < 1440 is false.
        assert!(!state.has_dock(&secondary_clean));
    }

    #[test]
    fn blackout_and_unblackout_lifecycle() {
        let primary = primary_screen_with_bottom_dock();
        let secondary_clean = secondary_screen_no_dock();
        let secondary_side = secondary_screen_side_dock();

        let mut state = ScreenAdditionsState::new(vec![
            primary.clone(),
            secondary_clean.clone(),
            secondary_side.clone(),
        ]);

        // Black out screens other than primary (display 1).
        state.blackout_other_screens_by_id(1).unwrap();
        assert_eq!(state.blackout_windows.len(), 2);

        let w0 = &state.blackout_windows[0];
        assert_eq!(w0.screen_display_id(), 42);
        assert_eq!(w0.content_rect(), Rect::new(0.0, 0.0, 2560.0, 1440.0));
        assert_eq!(w0.style_mask(), WindowStyleMask::BORDERLESS);
        assert_eq!(w0.backing(), BackingStoreType::Buffered);
        assert!(!w0.is_deferred());
        assert_eq!(w0.background_color(), Color::BLACK);
        assert_eq!(w0.level(), NS_FLOATING_WINDOW_LEVEL);
        assert!(!w0.is_released_when_closed());
        assert!(w0.is_displayed());
        assert!(w0.is_ordered_front());
        assert!(w0.is_animated_order_front());
        assert!(!w0.is_closed());

        // Secondary with side dock caused AUTO_HIDE_DOCK to be enabled (without menu bar).
        assert!(
            state
                .presentation_options
                .contains(PresentationOptions::AUTO_HIDE_DOCK)
        );
        assert!(
            !state
                .presentation_options
                .contains(PresentationOptions::AUTO_HIDE_MENU_BAR)
        );

        // Unblackout closes windows with animation and clears AUTO_HIDE_DOCK for secondary_side.
        state.unblackout_screens();
        assert!(
            state
                .blackout_windows
                .iter()
                .all(|w| w.is_closed() && !w.is_ordered_front() && w.is_animated_close())
        );
        assert_eq!(state.presentation_options, PresentationOptions::DEFAULT);

        // Calling blackout again closes/replaces prior windows cleanly.
        state.blackout_other_screens(&secondary_clean);
        assert_eq!(state.blackout_windows.len(), 2);
        // Primary screen has both menu bar and dock -> both presentation flags set.
        assert!(
            state
                .presentation_options
                .contains(PresentationOptions::AUTO_HIDE_MENU_BAR)
        );
        assert!(
            state
                .presentation_options
                .contains(PresentationOptions::AUTO_HIDE_DOCK)
        );
    }

    #[test]
    fn presentation_options_preserve_unrelated_flags() {
        let primary = primary_screen_with_bottom_dock();
        let mut state = ScreenAdditionsState::new(vec![primary.clone()]);
        let unrelated_flag = PresentationOptions::from_bits(1 << 4);
        state.presentation_options = unrelated_flag;

        state.set_fullscreen_presentation_options(&primary);
        assert!(state.presentation_options.contains(unrelated_flag));
        assert!(
            state
                .presentation_options
                .contains(PresentationOptions::AUTO_HIDE_MENU_BAR)
        );
        assert!(
            state
                .presentation_options
                .contains(PresentationOptions::AUTO_HIDE_DOCK)
        );

        state.set_non_fullscreen_presentation_options(&primary);
        assert_eq!(state.presentation_options, unrelated_flag);
    }
}
