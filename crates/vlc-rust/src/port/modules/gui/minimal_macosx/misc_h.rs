//! Pure-Rust port of `videolan/vlc` `modules/gui/minimal_macosx/misc.h`.
//!
//! Original upstream header: `modules/gui/minimal_macosx/misc.h`
//! Copyright (C) 2012 VLC authors and VideoLAN
//! Authors: Felix Paul Kühne <fkuehne at videolan dot org>
//!          David Fuhrmann <david dot fuhrmann at googlemail dot com>
//!          Pierre d'Herbemont <pdherbemont # videolan dot org>
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (LGPL-2.1-or-later).

use std::collections::BTreeMap;

#[allow(unused_imports)]
use crate::prelude::*;

/// CoreGraphics direct display identifier (`CGDirectDisplayID`).
pub type CgDirectDisplayId = u32;

/// C/CoreGraphics-compatible type alias matching upstream `CGDirectDisplayID`.
#[allow(non_camel_case_types)]
pub type CGDirectDisplayID = CgDirectDisplayId;

/// Key used in `NSScreen.deviceDescription` to identify the display (`@"NSScreenNumber"`).
pub const NS_SCREEN_NUMBER_KEY: &str = "NSScreenNumber";

/// Default macOS menu bar thickness (`[[NSStatusBar systemStatusBar] thickness]`) in points.
pub const DEFAULT_MENU_BAR_THICKNESS: f64 = 22.0;

/// 2D point in Cocoa screen coordinates (`NSPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    /// Creates a new `NsPoint`.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Returns `true` when both coordinates are finite.
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

/// 2D extent in Cocoa screen coordinates (`NSSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    /// Creates a new `NsSize`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// Returns `true` when both dimensions are finite and non-negative.
    pub fn is_valid(self) -> bool {
        self.width.is_finite()
            && self.height.is_finite()
            && self.width >= 0.0
            && self.height >= 0.0
    }
}

/// Rectangle in Cocoa screen coordinates (`NSRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    /// Creates a new `NsRect` from origin coordinates and dimensions.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }

    /// Returns `true` when origin is finite and size is finite and non-negative.
    pub fn is_valid(self) -> bool {
        self.origin.is_finite() && self.size.is_valid()
    }
}

/// Category interface corresponding to `@interface NSScreen (VLCAdditions)`.
pub trait NsScreenVlcAdditions {
    /// Returns `true` if this screen hosts the macOS menu bar (`- (BOOL)hasMenuBar`).
    fn has_menu_bar(&self) -> bool;

    /// Returns `true` if the macOS Dock occupies space on this screen (`- (BOOL)hasDock`).
    fn has_dock(&self) -> bool;

    /// Returns the CoreGraphics display identifier for this screen (`- (CGDirectDisplayID)displayID`).
    fn display_id(&self) -> CgDirectDisplayId;
}

/// Pure-Rust representation of Cocoa `NSScreen` with `VLCAdditions` support.
#[derive(Debug, Clone, PartialEq)]
pub struct NsScreen {
    frame: NsRect,
    visible_frame: NsRect,
    device_description: BTreeMap<String, VlcValue>,
    primary_display_id: Option<CgDirectDisplayId>,
    menu_bar_thickness: f64,
}

impl Default for NsScreen {
    fn default() -> Self {
        Self::new(0, NsRect::default(), NsRect::default())
    }
}

impl NsScreen {
    /// Creates a screen descriptor with an explicit `NSScreenNumber`, `frame`, and `visible_frame`.
    pub fn new(display_id: CgDirectDisplayId, frame: NsRect, visible_frame: NsRect) -> Self {
        let mut device_description = BTreeMap::new();
        device_description.insert(
            NS_SCREEN_NUMBER_KEY.to_string(),
            VlcValue::Int(i64::from(display_id)),
        );
        Self {
            frame,
            visible_frame,
            device_description,
            primary_display_id: None,
            menu_bar_thickness: DEFAULT_MENU_BAR_THICKNESS,
        }
    }

    /// Validating constructor for `NsScreen`.
    pub fn try_new(
        display_id: CgDirectDisplayId,
        frame: NsRect,
        visible_frame: NsRect,
    ) -> VlcResult<Self> {
        if !frame.is_valid() {
            return Err(VlcError::InvalidArg(
                "screen frame must have finite coordinates and non-negative size".to_string(),
            ));
        }
        if !visible_frame.is_valid() {
            return Err(VlcError::InvalidArg(
                "visible frame must have finite coordinates and non-negative size".to_string(),
            ));
        }
        Ok(Self::new(display_id, frame, visible_frame))
    }

    /// Sets the primary display ID (corresponding to `[[NSScreen screens] objectAtIndex:0] displayID]`).
    pub fn with_primary_display_id(mut self, primary_display_id: CgDirectDisplayId) -> Self {
        self.primary_display_id = Some(primary_display_id);
        self
    }

    /// Updates the primary display ID used by `has_menu_bar`.
    pub fn set_primary_display_id(&mut self, primary_display_id: Option<CgDirectDisplayId>) {
        self.primary_display_id = primary_display_id;
    }

    /// Sets the menu bar thickness in points (defaults to `DEFAULT_MENU_BAR_THICKNESS`).
    pub fn set_menu_bar_thickness(&mut self, thickness: f64) -> VlcResult<()> {
        if !thickness.is_finite() || thickness < 0.0 {
            return Err(VlcError::InvalidArg(
                "menu bar thickness must be finite and non-negative".to_string(),
            ));
        }
        self.menu_bar_thickness = thickness;
        Ok(())
    }

    /// Returns the full screen frame (`[self frame]`).
    pub const fn frame(&self) -> NsRect {
        self.frame
    }

    /// Returns the usable visible screen frame (`[self visibleFrame]`).
    pub const fn visible_frame(&self) -> NsRect {
        self.visible_frame
    }

    /// Returns the configured menu bar thickness in points.
    pub const fn menu_bar_thickness(&self) -> f64 {
        self.menu_bar_thickness
    }

    /// Returns an immutable view of `[self deviceDescription]`.
    pub const fn device_description(&self) -> &BTreeMap<String, VlcValue> {
        &self.device_description
    }

    /// Inserts or updates a key in `[self deviceDescription]`.
    pub fn set_device_description_value(&mut self, key: impl Into<String>, value: VlcValue) {
        self.device_description.insert(key.into(), value);
    }

    /// Evaluates whether this screen hosts the menu bar given the ordered `[NSScreen screens]` list.
    ///
    /// Upstream `hasMenuBar` returns `YES` iff `self.displayID == screens[0].displayID`.
    pub fn has_menu_bar_in_screens(&self, screens: &[NsScreen]) -> bool {
        screens
            .first()
            .is_some_and(|primary| self.display_id() == primary.display_id())
    }

    /// Evaluates whether the Dock occupies space on this screen using an explicit menu bar thickness.
    pub fn has_dock_with_thickness(&self, menu_bar_thickness: f64) -> bool {
        let effective_menu_bar = if self.has_menu_bar() && menu_bar_thickness.is_finite() {
            menu_bar_thickness.max(0.0)
        } else {
            0.0
        };

        if self.visible_frame.size.width < self.frame.size.width {
            return true;
        }
        if self.visible_frame.size.height + effective_menu_bar < self.frame.size.height {
            return true;
        }
        false
    }

    /// Resolves `CGDirectDisplayID` from `deviceDescription[@"NSScreenNumber"]` (`-displayID`).
    pub fn display_id(&self) -> CgDirectDisplayId {
        match self.device_description.get(NS_SCREEN_NUMBER_KEY) {
            Some(VlcValue::Int(id)) => (*id as i32) as u32,
            Some(VlcValue::Float(id)) => (*id as i32) as u32,
            Some(VlcValue::String(s)) => parse_objc_int_prefix(s) as u32,
            _ => 0,
        }
    }

    /// Returns `true` when this screen's `display_id()` matches the configured primary display ID.
    pub fn has_menu_bar(&self) -> bool {
        self.primary_display_id
            .is_some_and(|primary_id| primary_id == self.display_id())
    }

    /// Returns `true` if the Dock narrows either width or height beyond the menu bar allowance.
    pub fn has_dock(&self) -> bool {
        self.has_dock_with_thickness(self.menu_bar_thickness)
    }
}

impl NsScreenVlcAdditions for NsScreen {
    fn has_menu_bar(&self) -> bool {
        self.has_menu_bar()
    }

    fn has_dock(&self) -> bool {
        self.has_dock()
    }

    fn display_id(&self) -> CgDirectDisplayId {
        self.display_id()
    }
}

/// Parses an integer prefix like Objective-C `-[NSString intValue]`, returning `0` on failure.
fn parse_objc_int_prefix(s: &str) -> i32 {
    let trimmed = s.trim_start();
    let mut end = 0;
    for (idx, ch) in trimmed.char_indices() {
        let valid_char = ch.is_ascii_digit() || (idx == 0 && (ch == '+' || ch == '-'));
        if !valid_char {
            break;
        }
        end = idx + ch.len_utf8();
    }
    if end == 0 {
        return 0;
    }
    trimmed[..end].parse::<i32>().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_id_extracts_from_device_description() {
        let screen = NsScreen::try_new(
            69_732_928,
            NsRect::new(0.0, 0.0, 2560.0, 1440.0),
            NsRect::new(0.0, 0.0, 2560.0, 1418.0),
        )
        .expect("valid screen geometry");
        assert_eq!(NsScreenVlcAdditions::display_id(&screen), 69_732_928);

        let mut string_backed = NsScreen::default();
        string_backed.set_device_description_value(
            NS_SCREEN_NUMBER_KEY,
            VlcValue::String(" 4242abc".to_string()),
        );
        assert_eq!(string_backed.display_id(), 4242);

        let mut missing = NsScreen::default();
        missing.set_device_description_value(NS_SCREEN_NUMBER_KEY, VlcValue::Void);
        assert_eq!(missing.display_id(), 0);
    }

    #[test]
    fn has_menu_bar_matches_primary_screen() {
        let primary = NsScreen::new(
            1,
            NsRect::new(0.0, 0.0, 1920.0, 1080.0),
            NsRect::new(0.0, 0.0, 1920.0, 1058.0),
        )
        .with_primary_display_id(1);
        let secondary = NsScreen::new(
            2,
            NsRect::new(1920.0, 0.0, 1920.0, 1080.0),
            NsRect::new(1920.0, 0.0, 1920.0, 1080.0),
        )
        .with_primary_display_id(1);

        assert!(NsScreenVlcAdditions::has_menu_bar(&primary));
        assert!(!NsScreenVlcAdditions::has_menu_bar(&secondary));

        let screens = [primary.clone(), secondary.clone()];
        assert!(primary.has_menu_bar_in_screens(&screens));
        assert!(!secondary.has_menu_bar_in_screens(&screens));
        assert!(!primary.has_menu_bar_in_screens(&[]));
    }

    #[test]
    fn has_dock_accounts_for_menu_bar_and_side_or_bottom_dock() {
        // Primary screen with only the 22pt menu bar subtracted: no Dock.
        let no_dock_primary = NsScreen::new(
            10,
            NsRect::new(0.0, 0.0, 1440.0, 900.0),
            NsRect::new(0.0, 0.0, 1440.0, 878.0),
        )
        .with_primary_display_id(10);
        assert!(!NsScreenVlcAdditions::has_dock(&no_dock_primary));

        // Primary screen with menu bar (22pt) + bottom Dock (60pt): Dock detected.
        let bottom_dock_primary = NsScreen::new(
            10,
            NsRect::new(0.0, 0.0, 1440.0, 900.0),
            NsRect::new(0.0, 60.0, 1440.0, 818.0),
        )
        .with_primary_display_id(10);
        assert!(NsScreenVlcAdditions::has_dock(&bottom_dock_primary));

        // Secondary screen without menu bar, side Dock narrows width: Dock detected.
        let side_dock_secondary = NsScreen::new(
            20,
            NsRect::new(1440.0, 0.0, 1920.0, 1080.0),
            NsRect::new(1504.0, 0.0, 1856.0, 1080.0),
        )
        .with_primary_display_id(10);
        assert!(NsScreenVlcAdditions::has_dock(&side_dock_secondary));
    }

    #[test]
    fn invalid_geometry_and_thickness_are_rejected() {
        let bad_rect = NsRect::new(0.0, 0.0, -1.0, 100.0);
        let ok_rect = NsRect::new(0.0, 0.0, 800.0, 600.0);
        assert!(matches!(
            NsScreen::try_new(1, bad_rect, ok_rect),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            NsScreen::try_new(1, ok_rect, bad_rect),
            Err(VlcError::InvalidArg(_))
        ));

        let mut screen = NsScreen::new(1, ok_rect, ok_rect);
        assert!(matches!(
            screen.set_menu_bar_thickness(-4.0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            screen.set_menu_bar_thickness(f64::NAN),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
