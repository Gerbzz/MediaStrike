//! Pure-Rust port of `videolan/vlc` header `modules/gui/macosx/extensions/NSScreen+VLCAdditions.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/extensions/NSScreen+VLCAdditions.h`
//! - Copyright (C) 2003-2014 VLC authors and VideoLAN
//! - Authors: Jon Lech Johansen <jon-vl@nanocrew.net>, Felix Paul Kühne <fkuehne at videolan dot org>
//! - License: GPL-2.0-or-later (compatible with MediaStrike `vlc-rust` LGPL-2.1-or-later port)
//!
//! Provides safe, platform-independent Rust abstractions for the `NSScreen (VLCAdditions)`
//! category interface: display ID lookup, menu bar and dock detection, screen identity checks,
//! multi-monitor blackout window state, and fullscreen/non-fullscreen presentation options.

use crate::prelude::{VlcError, VlcResult};

/// CoreGraphics direct display identifier (`CGDirectDisplayID` / `uint32_t`).
pub type CgDirectDisplayId = u32;

/// Default menu bar thickness on macOS in points (`[[NSStatusBar systemStatusBar] thickness]`).
pub const DEFAULT_MENU_BAR_THICKNESS: f64 = 22.0;

/// Floating window level used by blackout windows so Expose/Mission Control remains usable
/// (`NSFloatingWindowLevel`).
pub const FLOATING_WINDOW_LEVEL: i32 = 3;

/// Two-dimensional rectangle matching `NSRect` / `CGRect` screen coordinates.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct ScreenRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl ScreenRect {
    /// Creates a new `ScreenRect` from origin `(x, y)` and dimensions `(width, height)`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns a rectangle with the same size and origin reset to `(0.0, 0.0)`,
    /// matching `screen_rect.origin.x = screen_rect.origin.y = 0` for blackout window placement.
    pub const fn with_zero_origin(self) -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: self.width,
            height: self.height,
        }
    }
}

/// Bitmask mirroring `NSApplicationPresentationOptions` flags toggled by
/// `setFullscreenPresentationOptions` and `setNonFullscreenPresentationOptions`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct PresentationOptions(pub u32);

impl PresentationOptions {
    /// Default application presentation options (`NSApplicationPresentationDefault`).
    pub const DEFAULT: Self = Self(0);
    /// Automatically hide the Dock (`NSApplicationPresentationAutoHideDock`).
    pub const AUTO_HIDE_DOCK: Self = Self(1 << 0);
    /// Automatically hide the menu bar (`NSApplicationPresentationAutoHideMenuBar`).
    pub const AUTO_HIDE_MENU_BAR: Self = Self(1 << 2);

    /// Returns `true` if all bits in `other` are set in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Sets all bits from `other`.
    pub const fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    /// Clears all bits from `other`.
    pub const fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }
}

/// Specification and lifecycle state for a secondary-display blackout window.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct BlackoutWindowState {
    pub display_id: CgDirectDisplayId,
    pub content_rect: ScreenRect,
    pub borderless: bool,
    pub buffered_backing: bool,
    pub window_level: i32,
    pub visible: bool,
    pub animated: bool,
}

impl BlackoutWindowState {
    /// Constructs a blackout window descriptor for the given screen frame.
    pub const fn for_screen(display_id: CgDirectDisplayId, screen_frame: ScreenRect) -> Self {
        Self {
            display_id,
            content_rect: screen_frame.with_zero_origin(),
            borderless: true,
            buffered_backing: true,
            window_level: FLOATING_WINDOW_LEVEL,
            visible: true,
            animated: true,
        }
    }
}

/// Pure-Rust representation of an `NSScreen` instance and its display geometry/flags.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ScreenDescriptor {
    pub display_id: CgDirectDisplayId,
    pub frame: ScreenRect,
    pub visible_frame: ScreenRect,
    pub menu_bar_thickness: f64,
    pub screens_have_separate_spaces: bool,
    pub is_primary_screen: bool,
}

impl ScreenDescriptor {
    /// Creates a new `ScreenDescriptor` with standard menu bar thickness.
    pub const fn new(
        display_id: CgDirectDisplayId,
        frame: ScreenRect,
        visible_frame: ScreenRect,
        screens_have_separate_spaces: bool,
        is_primary_screen: bool,
    ) -> Self {
        Self {
            display_id,
            frame,
            visible_frame,
            menu_bar_thickness: DEFAULT_MENU_BAR_THICKNESS,
            screens_have_separate_spaces,
            is_primary_screen,
        }
    }
}

/// Rust trait mirroring the `NSScreen (VLCAdditions)` Objective-C category interface
/// declared in `modules/gui/macosx/extensions/NSScreen+VLCAdditions.h`.
pub trait NsScreenVlcAdditions {
    /// `+ (NSScreen *)screenWithDisplayID:(CGDirectDisplayID)displayID`
    fn screen_with_display_id<'a>(
        screens: &'a [Self],
        display_id: CgDirectDisplayId,
    ) -> Option<&'a Self>
    where
        Self: Sized;

    /// `- (BOOL)hasMenuBar`
    fn has_menu_bar(&self) -> bool;

    /// `- (BOOL)hasDock`
    fn has_dock(&self) -> bool;

    /// `- (BOOL)isScreen:(NSScreen *)screen`
    fn is_screen(&self, other: &Self) -> bool;

    /// `- (CGDirectDisplayID)displayID`
    fn display_id(&self) -> CgDirectDisplayId;

    /// `- (void)blackoutOtherScreens`
    fn blackout_other_screens(&self, context: &mut ScreenAdditionsContext);

    /// `+ (void)unblackoutScreens`
    fn unblackout_screens(context: &mut ScreenAdditionsContext);

    /// `- (void)setFullscreenPresentationOptions`
    fn set_fullscreen_presentation_options(&self, options: &mut PresentationOptions);

    /// `- (void)setNonFullscreenPresentationOptions`
    fn set_non_fullscreen_presentation_options(&self, options: &mut PresentationOptions);
}

impl NsScreenVlcAdditions for ScreenDescriptor {
    fn screen_with_display_id<'a>(
        screens: &'a [Self],
        display_id: CgDirectDisplayId,
    ) -> Option<&'a Self> {
        screens
            .iter()
            .find(|screen| screen.display_id() == display_id)
    }

    fn has_menu_bar(&self) -> bool {
        if self.screens_have_separate_spaces {
            self.is_primary_screen
        } else {
            true
        }
    }

    fn has_dock(&self) -> bool {
        let menu_bar_thickness = if self.has_menu_bar() {
            self.menu_bar_thickness
        } else {
            0.0
        };

        if self.visible_frame.width < self.frame.width {
            true
        } else {
            self.visible_frame.height + menu_bar_thickness < self.frame.height
        }
    }

    fn is_screen(&self, other: &Self) -> bool {
        self.display_id() == other.display_id()
    }

    fn display_id(&self) -> CgDirectDisplayId {
        self.display_id
    }

    fn blackout_other_screens(&self, context: &mut ScreenAdditionsContext) {
        context.blackout_other_screens_for(self.display_id());
    }

    fn unblackout_screens(context: &mut ScreenAdditionsContext) {
        context.unblackout_screens();
    }

    fn set_fullscreen_presentation_options(&self, options: &mut PresentationOptions) {
        if self.has_menu_bar() {
            options.insert(PresentationOptions::AUTO_HIDE_MENU_BAR);
        }
        if self.has_menu_bar() || self.has_dock() {
            options.insert(PresentationOptions::AUTO_HIDE_DOCK);
        }
    }

    fn set_non_fullscreen_presentation_options(&self, options: &mut PresentationOptions) {
        if self.has_menu_bar() {
            options.remove(PresentationOptions::AUTO_HIDE_MENU_BAR);
        }
        if self.has_menu_bar() || self.has_dock() {
            options.remove(PresentationOptions::AUTO_HIDE_DOCK);
        }
    }
}

/// Safe state container managing connected screens, active blackout windows, and
/// application presentation options (`[NSApp presentationOptions]`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScreenAdditionsContext {
    pub screens: Vec<ScreenDescriptor>,
    pub blackout_windows: Vec<BlackoutWindowState>,
    pub presentation_options: PresentationOptions,
}

impl ScreenAdditionsContext {
    /// Creates a new `ScreenAdditionsContext` with the given screen list.
    pub fn new(screens: Vec<ScreenDescriptor>) -> Self {
        Self {
            screens,
            blackout_windows: Vec::new(),
            presentation_options: PresentationOptions::DEFAULT,
        }
    }

    /// Looks up a screen by `CGDirectDisplayID`, returning `VlcError::NotFound` if absent.
    pub fn try_screen_with_display_id(
        &self,
        display_id: CgDirectDisplayId,
    ) -> VlcResult<&ScreenDescriptor> {
        ScreenDescriptor::screen_with_display_id(&self.screens, display_id).ok_or_else(|| {
            VlcError::NotFound(format!("display ID {display_id} not found"))
        })
    }

    /// Blacks out every screen whose `displayID` differs from `active_display_id`
    /// and applies fullscreen presentation options for each blacked-out screen.
    pub fn blackout_other_screens_for(&mut self, active_display_id: CgDirectDisplayId) {
        self.blackout_windows.clear();

        let mut next_options = self.presentation_options;
        for screen in &self.screens {
            if screen.display_id() == active_display_id {
                continue;
            }
            self.blackout_windows.push(BlackoutWindowState::for_screen(
                screen.display_id(),
                screen.frame,
            ));
            screen.set_fullscreen_presentation_options(&mut next_options);
        }
        self.presentation_options = next_options;
    }

    /// Restores non-fullscreen presentation options for all blacked-out screens
    /// and closes their blackout windows.
    pub fn unblackout_screens(&mut self) {
        let mut next_options = self.presentation_options;
        for blackout in &mut self.blackout_windows {
            if let Some(screen) =
                ScreenDescriptor::screen_with_display_id(&self.screens, blackout.display_id)
            {
                screen.set_non_fullscreen_presentation_options(&mut next_options);
            }
            blackout.visible = false;
            blackout.animated = true;
        }
        self.presentation_options = next_options;
        self.blackout_windows.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_primary_screen(separate_spaces: bool) -> ScreenDescriptor {
        ScreenDescriptor::new(
            101,
            ScreenRect::new(0.0, 0.0, 1920.0, 1080.0),
            ScreenRect::new(0.0, 70.0, 1920.0, 988.0),
            separate_spaces,
            true,
        )
    }

    fn sample_secondary_screen(separate_spaces: bool) -> ScreenDescriptor {
        ScreenDescriptor::new(
            202,
            ScreenRect::new(1920.0, 0.0, 2560.0, 1440.0),
            ScreenRect::new(1920.0, 0.0, 2560.0, 1440.0),
            separate_spaces,
            false,
        )
    }

    #[test]
    fn screen_lookup_and_identity() {
        let primary = sample_primary_screen(true);
        let secondary = sample_secondary_screen(true);
        let ctx = ScreenAdditionsContext::new(vec![primary, secondary]);

        let found = ScreenDescriptor::screen_with_display_id(&ctx.screens, 202)
            .expect("secondary screen should be found");
        assert!(found.is_screen(&secondary));
        assert!(!found.is_screen(&primary));
        assert_eq!(found.display_id(), 202);

        let err = ctx.try_screen_with_display_id(999).unwrap_err();
        assert_eq!(
            err,
            VlcError::NotFound("display ID 999 not found".to_string())
        );
    }

    #[test]
    fn menu_bar_and_dock_detection() {
        let primary = sample_primary_screen(true);
        let secondary_separate = sample_secondary_screen(true);
        let secondary_shared = sample_secondary_screen(false);

        assert!(primary.has_menu_bar());
        assert!(primary.has_dock());

        // With separate spaces, secondary display has no menu bar and full visible height => no dock.
        assert!(!secondary_separate.has_menu_bar());
        assert!(!secondary_separate.has_dock());

        // Without separate spaces, secondary display reports menu bar, and visible_height + 22 > height is false,
        // so 1440 + 22 < 1440 is false => no dock, while menu bar is present.
        assert!(secondary_shared.has_menu_bar());
        assert!(!secondary_shared.has_dock());

        // Side-mounted dock narrows visible width.
        let side_dock = ScreenDescriptor::new(
            303,
            ScreenRect::new(0.0, 0.0, 1920.0, 1080.0),
            ScreenRect::new(64.0, 0.0, 1856.0, 1058.0),
            true,
            false,
        );
        assert!(side_dock.has_dock());
    }

    #[test]
    fn fullscreen_and_non_fullscreen_presentation_options() {
        let primary = sample_primary_screen(true);
        let mut opts = PresentationOptions::DEFAULT;

        primary.set_fullscreen_presentation_options(&mut opts);
        assert!(opts.contains(PresentationOptions::AUTO_HIDE_MENU_BAR));
        assert!(opts.contains(PresentationOptions::AUTO_HIDE_DOCK));

        primary.set_non_fullscreen_presentation_options(&mut opts);
        assert!(!opts.contains(PresentationOptions::AUTO_HIDE_MENU_BAR));
        assert!(!opts.contains(PresentationOptions::AUTO_HIDE_DOCK));
        assert_eq!(opts, PresentationOptions::DEFAULT);
    }

    #[test]
    fn blackout_and_unblackout_lifecycle() {
        let primary = sample_primary_screen(false);
        let secondary = sample_secondary_screen(false);
        let mut ctx = ScreenAdditionsContext::new(vec![primary, secondary]);

        primary.blackout_other_screens(&mut ctx);
        assert_eq!(ctx.blackout_windows.len(), 1);
        assert_eq!(ctx.blackout_windows[0].display_id, 202);
        assert_eq!(
            ctx.blackout_windows[0].content_rect,
            ScreenRect::new(0.0, 0.0, 2560.0, 1440.0)
        );
        assert!(ctx.blackout_windows[0].visible);
        assert!(
            ctx.presentation_options
                .contains(PresentationOptions::AUTO_HIDE_MENU_BAR)
        );
        assert!(
            ctx.presentation_options
                .contains(PresentationOptions::AUTO_HIDE_DOCK)
        );

        ScreenDescriptor::unblackout_screens(&mut ctx);
        assert!(ctx.blackout_windows.is_empty());
        assert_eq!(ctx.presentation_options, PresentationOptions::DEFAULT);
    }
}
