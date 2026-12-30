//! Pure-Rust port of `videolan/vlc` `modules/gui/minimal_macosx/misc.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/minimal_macosx/misc.m` (and `misc.h`)
//! - Copyright (C) 2012 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, David Fuhrmann, Pierre d'Herbemont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements the `NSScreen (VLCAdditions)` screen geometry and display-ID
//! inspection helpers (`hasMenuBar`, `hasDock`, `displayID`) in pure safe Rust.

use std::collections::HashMap;

use crate::prelude::*;

/// CoreGraphics direct display identifier (`CGDirectDisplayID`).
pub type DirectDisplayId = u32;

/// Device description dictionary key used by Cocoa for the screen's display ID.
pub const NS_SCREEN_NUMBER_KEY: &str = "NSScreenNumber";

/// Standard macOS menu bar thickness in points when not explicitly overridden.
pub const DEFAULT_MENU_BAR_THICKNESS: f64 = 22.0;

/// 2D point in screen coordinates (`NSPoint` / `CGPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct ScreenPoint {
    pub x: f64,
    pub y: f64,
}

impl ScreenPoint {
    /// Creates a new [`ScreenPoint`].
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D dimensions in screen coordinates (`NSSize` / `CGSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct ScreenSize {
    pub width: f64,
    pub height: f64,
}

impl ScreenSize {
    /// Creates a new [`ScreenSize`].
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Rectangle in screen coordinates (`NSRect` / `CGRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct ScreenRect {
    pub origin: ScreenPoint,
    pub size: ScreenSize,
}

impl ScreenRect {
    /// Creates a new [`ScreenRect`] from origin coordinates and size.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: ScreenPoint::new(x, y),
            size: ScreenSize::new(width, height),
        }
    }
}

/// Pure-Rust representation of an `NSScreen` descriptor.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Screen {
    /// Full display bounds (`[NSScreen frame]`).
    pub frame: ScreenRect,
    /// Usable display bounds excluding Dock and menu bar (`[NSScreen visibleFrame]`).
    pub visible_frame: ScreenRect,
    /// Screen device description map (`[NSScreen deviceDescription]`).
    pub device_description: HashMap<String, VlcValue>,
}

impl Screen {
    /// Constructs a [`Screen`] with an explicit display ID, full frame, and visible frame.
    pub fn new(display_id: DirectDisplayId, frame: ScreenRect, visible_frame: ScreenRect) -> Self {
        let mut device_description = HashMap::new();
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

    /// Inserts or updates a key in `device_description`.
    pub fn with_device_property(mut self, key: impl Into<String>, value: VlcValue) -> Self {
        self.device_description.insert(key.into(), value);
        self
    }

    /// Returns the `CGDirectDisplayID` associated with this screen.
    ///
    /// Mirrors `-[NSScreen(VLCAdditions) displayID]`:
    /// `(CGDirectDisplayID)[[[self deviceDescription] objectForKey:@"NSScreenNumber"] intValue]`.
    pub fn display_id(&self) -> DirectDisplayId {
        match self.device_description.get(NS_SCREEN_NUMBER_KEY) {
            Some(VlcValue::Int(v)) => (*v as i32) as DirectDisplayId,
            Some(VlcValue::Float(v)) => (*v as i32) as DirectDisplayId,
            Some(VlcValue::Bool(v)) => DirectDisplayId::from(*v),
            Some(VlcValue::String(s)) => parse_ns_int_value(s) as DirectDisplayId,
            Some(VlcValue::Coords { .. }) | Some(VlcValue::Void) | None => 0,
        }
    }

    /// Returns `true` if this screen hosts the primary menu bar.
    ///
    /// Mirrors `-[NSScreen(VLCAdditions) hasMenuBar]`:
    /// compares `self.display_id()` against the first screen in `screens`
    /// (`[[NSScreen screens] objectAtIndex:0]`). Returns `false` if `screens` is empty.
    pub fn has_menu_bar(&self, screens: &[Screen]) -> bool {
        screens
            .first()
            .is_some_and(|primary| self.display_id() == primary.display_id())
    }

    /// Checked variant of [`Screen::has_menu_bar`] that returns an error if `screens` is empty.
    pub fn try_has_menu_bar(&self, screens: &[Screen]) -> VlcResult<bool> {
        let primary = screens
            .first()
            .ok_or_else(|| VlcError::NotFound("no NSScreen entries available".to_string()))?;
        Ok(self.display_id() == primary.display_id())
    }

    /// Returns `true` if the Dock appears to occupy space on this screen.
    ///
    /// Mirrors `-[NSScreen(VLCAdditions) hasDock]`:
    /// - Checks whether `visible_frame.size.width < frame.size.width` (side Dock), or
    /// - Whether `visible_frame.size.height + menu_bar_thickness < frame.size.height`
    ///   (bottom Dock, accounting for `NSStatusBar` thickness when `has_menu_bar` is `true`).
    pub fn has_dock(&self, screens: &[Screen], menu_bar_thickness: f64) -> bool {
        let f_menu_bar_thickness = if self.has_menu_bar(screens) {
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
}

/// Trait mirroring Objective-C category `NSScreen (VLCAdditions)`.
pub trait VlcScreenAdditions {
    /// Returns `true` when this screen displays the macOS menu bar.
    fn has_menu_bar(&self, screens: &[Screen]) -> bool;

    /// Returns `true` when this screen currently hosts the macOS Dock.
    fn has_dock(&self, screens: &[Screen], menu_bar_thickness: f64) -> bool;

    /// Returns the CoreGraphics direct display ID (`NSScreenNumber`).
    fn display_id(&self) -> DirectDisplayId;
}

impl VlcScreenAdditions for Screen {
    fn has_menu_bar(&self, screens: &[Screen]) -> bool {
        Screen::has_menu_bar(self, screens)
    }

    fn has_dock(&self, screens: &[Screen], menu_bar_thickness: f64) -> bool {
        Screen::has_dock(self, screens, menu_bar_thickness)
    }

    fn display_id(&self) -> DirectDisplayId {
        Screen::display_id(self)
    }
}

/// Snapshot of desktop screens and system status bar thickness.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenContext {
    /// Ordered list of active screens (`[NSScreen screens]`), index 0 being primary.
    pub screens: Vec<Screen>,
    /// System menu bar height (`[[NSStatusBar systemStatusBar] thickness]`).
    pub menu_bar_thickness: f64,
}

impl Default for ScreenContext {
    fn default() -> Self {
        Self {
            screens: Vec::new(),
            menu_bar_thickness: DEFAULT_MENU_BAR_THICKNESS,
        }
    }
}

impl ScreenContext {
    /// Creates a new [`ScreenContext`] with the given screens and menu bar thickness.
    pub fn new(screens: Vec<Screen>, menu_bar_thickness: f64) -> Self {
        Self {
            screens,
            menu_bar_thickness,
        }
    }

    /// Evaluates [`Screen::has_menu_bar`] within this context.
    pub fn has_menu_bar(&self, screen: &Screen) -> bool {
        screen.has_menu_bar(&self.screens)
    }

    /// Evaluates [`Screen::has_dock`] within this context.
    pub fn has_dock(&self, screen: &Screen) -> bool {
        screen.has_dock(&self.screens, self.menu_bar_thickness)
    }
}

/// Parses an integer prefix from a string following Cocoa `-[NSString intValue]` semantics.
fn parse_ns_int_value(s: &str) -> i32 {
    let trimmed = s.trim_start();
    if trimmed.is_empty() {
        return 0;
    }

    let mut end = 0;
    for (idx, ch) in trimmed.char_indices() {
        if idx == 0 && (ch == '+' || ch == '-') {
            end = idx + ch.len_utf8();
        } else if ch.is_ascii_digit() {
            end = idx + ch.len_utf8();
        } else {
            break;
        }
    }

    let slice = &trimmed[..end];
    if slice.is_empty() || slice == "+" || slice == "-" {
        0
    } else {
        slice.parse::<i32>().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_id_extracts_ns_screen_number() {
        let primary = Screen::new(
            69_677_440,
            ScreenRect::new(0.0, 0.0, 1920.0, 1080.0),
            ScreenRect::new(0.0, 0.0, 1920.0, 1058.0),
        );
        assert_eq!(primary.display_id(), 69_677_440);

        let string_backed = Screen::default()
            .with_device_property(NS_SCREEN_NUMBER_KEY, VlcValue::String(" 4242abc".into()));
        assert_eq!(string_backed.display_id(), 4242);

        let missing = Screen::default();
        assert_eq!(missing.display_id(), 0);
    }

    #[test]
    fn has_menu_bar_matches_primary_screen_only() {
        let primary = Screen::new(
            1,
            ScreenRect::new(0.0, 0.0, 2560.0, 1440.0),
            ScreenRect::new(0.0, 0.0, 2560.0, 1418.0),
        );
        let secondary = Screen::new(
            2,
            ScreenRect::new(2560.0, 0.0, 1920.0, 1080.0),
            ScreenRect::new(2560.0, 0.0, 1920.0, 1080.0),
        );
        let screens = vec![primary.clone(), secondary.clone()];

        assert!(primary.has_menu_bar(&screens));
        assert!(!secondary.has_menu_bar(&screens));
        assert!(!primary.has_menu_bar(&[]));
        assert!(primary.try_has_menu_bar(&[]).is_err());
    }

    #[test]
    fn has_dock_detects_bottom_and_side_dock_accounting_for_menu_bar() {
        let primary_no_dock = Screen::new(
            1,
            ScreenRect::new(0.0, 0.0, 1920.0, 1080.0),
            ScreenRect::new(0.0, 0.0, 1920.0, 1058.0),
        );
        let primary_bottom_dock = Screen::new(
            1,
            ScreenRect::new(0.0, 0.0, 1920.0, 1080.0),
            ScreenRect::new(0.0, 60.0, 1920.0, 998.0),
        );
        let secondary_side_dock = Screen::new(
            2,
            ScreenRect::new(1920.0, 0.0, 1920.0, 1080.0),
            ScreenRect::new(1990.0, 0.0, 1850.0, 1080.0),
        );
        let secondary_no_dock = Screen::new(
            2,
            ScreenRect::new(1920.0, 0.0, 1920.0, 1080.0),
            ScreenRect::new(1920.0, 0.0, 1920.0, 1080.0),
        );

        let ctx = ScreenContext::new(
            vec![primary_no_dock.clone(), secondary_no_dock.clone()],
            DEFAULT_MENU_BAR_THICKNESS,
        );

        assert!(!ctx.has_dock(&primary_no_dock));
        assert!(ctx.has_dock(&primary_bottom_dock));
        assert!(ctx.has_dock(&secondary_side_dock));
        assert!(!ctx.has_dock(&secondary_no_dock));
    }

    #[test]
    fn trait_interface_delegates_to_screen_methods() {
        let screen = Screen::new(
            77,
            ScreenRect::new(0.0, 0.0, 1440.0, 900.0),
            ScreenRect::new(64.0, 0.0, 1376.0, 878.0),
        );
        let screens = [screen.clone()];

        assert_eq!(VlcScreenAdditions::display_id(&screen), 77);
        assert!(VlcScreenAdditions::has_menu_bar(&screen, &screens));
        assert!(VlcScreenAdditions::has_dock(
            &screen,
            &screens,
            DEFAULT_MENU_BAR_THICKNESS
        ));
    }
}
