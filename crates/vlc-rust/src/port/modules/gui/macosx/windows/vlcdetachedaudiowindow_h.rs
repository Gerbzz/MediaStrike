//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/windows/VLCDetachedAudioWindow.h`.
//!
//! Upstream source: `modules/gui/macosx/windows/VLCDetachedAudioWindow.h`
//! Copyright (C) 2019 VLC authors and VideoLAN
//! Author: Felix Paul Kühne <fkuehne at videolan dot org>
//! License: GNU General Public License v2.0 or later (GPL-2.0-or-later;
//!          compatible with MediaStrike LGPL-2.1-or-later / GPL-2.0-or-later provenance).
//!
//! Declares the pure-Rust equivalent of `@interface VLCDetachedAudioWindow : VLCWindow`
//! along with its `VLCWindow` base interface and forward-declared AppKit view/controller
//! outlet types (`VLCControlsBarCommon`, `VLCImageView`, `VLCBottomBarView`,
//! `VLCMainVideoViewOverlayView`, `VLCMainVideoViewAudioMediaDecorativeView`).

use std::fmt;

use crate::prelude::*;

/// Cocoa `NSWindowStyleMaskTitled` bit (`1 << 0`).
pub const NS_WINDOW_STYLE_MASK_TITLED: u64 = 1 << 0;

/// Cocoa `NSWindowStyleMaskClosable` bit (`1 << 1`).
pub const NS_WINDOW_STYLE_MASK_CLOSABLE: u64 = 1 << 1;

/// Cocoa `NSWindowStyleMaskMiniaturizable` bit (`1 << 2`).
pub const NS_WINDOW_STYLE_MASK_MINIATURIZABLE: u64 = 1 << 2;

/// Cocoa `NSWindowStyleMaskResizable` bit (`1 << 3`).
pub const NS_WINDOW_STYLE_MASK_RESIZABLE: u64 = 1 << 3;

/// Cocoa `NSWindowStyleMaskFullSizeContentView` bit (`1 << 15`).
pub const NS_WINDOW_STYLE_MASK_FULL_SIZE_CONTENT_VIEW: u64 = 1 << 15;

/// Forward-declared `@class VLCImageView` from `VLCDetachedAudioWindow.h`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VLCImageView {
    /// Optional image identifier or artwork resource key displayed by the view.
    pub image_name: Option<String>,
    /// Whether rounded/canted styling is active on the image view.
    pub rounded: bool,
}

impl VLCImageView {
    /// Creates an empty `VLCImageView`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the displayed image identifier.
    pub fn set_image_name(&mut self, name: impl Into<String>) {
        self.image_name = Some(name.into());
    }
}

/// Forward-declared `@class VLCControlsBarCommon` from `VLCDetachedAudioWindow.h`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VLCControlsBarCommon {
    /// Current playback state reflected by the controls bar.
    pub playing: bool,
    /// Current audio volume in `[0.0, 2.0]` (matching VLC's 0..200% scale).
    pub volume: f32,
    /// Current playback position in `[0.0, 1.0]`.
    pub position: f32,
    /// Current media elapsed timestamp.
    pub current_time: VlcTick,
}

impl VLCControlsBarCommon {
    /// Creates a new `VLCControlsBarCommon` with default state.
    pub fn new() -> Self {
        Self {
            playing: false,
            volume: 1.0,
            position: 0.0,
            current_time: VLC_TICK_INVALID,
        }
    }

    /// Updates playback position and timestamp, validating that `position` is finite and in `[0.0, 1.0]`.
    pub fn set_playback_progress(&mut self, position: f32, current_time: VlcTick) -> VlcResult<()> {
        if !position.is_finite() || !(0.0..=1.0).contains(&position) {
            return Err(VlcError::InvalidArg(format!(
                "playback position must be finite and within 0.0..=1.0, got {position}"
            )));
        }
        self.position = position;
        self.current_time = current_time;
        Ok(())
    }
}

/// Forward-declared `@class VLCBottomBarView` from `VLCDetachedAudioWindow.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VLCBottomBarView {
    /// Whether the bottom bar draws its top hairline border (`drawBorder`).
    pub draw_border: bool,
    /// Whether dark appearance vibrancy is active.
    pub is_dark: bool,
}

impl Default for VLCBottomBarView {
    fn default() -> Self {
        Self {
            draw_border: true,
            is_dark: false,
        }
    }
}

impl VLCBottomBarView {
    /// Creates a new `VLCBottomBarView`.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Forward-declared `@class VLCMainVideoViewOverlayView` from `VLCDetachedAudioWindow.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCMainVideoViewOverlayView {
    /// Whether a top gradient backdrop is drawn behind top window controls (`drawGradientForTopControls`).
    pub draw_gradient_for_top_controls: bool,
    /// Calibrated grayscale white level in `[0.0, 1.0]` for the darkest gradient stop.
    pub darkest_gradient_white: f64,
    /// Calibrated alpha in `[0.0, 1.0]` for the darkest gradient stop (`darkestGradientColor`).
    pub darkest_gradient_alpha: f64,
    /// Whether the overlay is currently hidden.
    pub hidden: bool,
}

impl Default for VLCMainVideoViewOverlayView {
    fn default() -> Self {
        Self {
            draw_gradient_for_top_controls: false,
            darkest_gradient_white: 0.0,
            darkest_gradient_alpha: 0.8,
            hidden: false,
        }
    }
}

impl VLCMainVideoViewOverlayView {
    /// Creates a new `VLCMainVideoViewOverlayView`.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Forward-declared `@class VLCMainVideoViewAudioMediaDecorativeView` from `VLCDetachedAudioWindow.h`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VLCMainVideoViewAudioMediaDecorativeView {
    /// Whether Auto Layout constraints fill the parent `contentView`.
    pub fills_superview: bool,
    /// Whether `translatesAutoresizingMaskIntoConstraints` is enabled.
    pub translates_autoresizing_mask_into_constraints: bool,
    /// Optional artwork preview image view embedded in the decorative audio view.
    pub artwork_view: VLCImageView,
}

impl VLCMainVideoViewAudioMediaDecorativeView {
    /// Creates a new `VLCMainVideoViewAudioMediaDecorativeView`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `[decorativeView applyConstraintsToFillSuperview]`.
    pub fn apply_constraints_to_fill_superview(&mut self) {
        self.translates_autoresizing_mask_into_constraints = false;
        self.fills_superview = true;
    }
}

/// Pure-Rust representation of the superclass `@interface VLCWindow : NSWindow`
/// imported from `windows/video/VLCWindow.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCWindow {
    /// Window title (`NSWindow.title`).
    pub title: String,
    /// AppKit style mask flags (`NSWindow.styleMask`).
    pub style_mask: u64,
    /// `@property (readwrite) BOOL canBecomeKeyWindow;`
    pub can_become_key_window: bool,
    /// `@property (readwrite) BOOL canBecomeMainWindow;`
    pub can_become_main_window: bool,
    /// Whether the window can be dragged by its background (`NSWindow.movableByWindowBackground`).
    pub movable_by_window_background: bool,
    /// `@property (nonatomic, readwrite) BOOL hasActiveVideo;`
    pub has_active_video: bool,
    /// `@property (nonatomic, readwrite) BOOL fullscreen;`
    pub fullscreen: bool,
    /// `@property (readonly) BOOL isInNativeFullscreen;`
    is_in_native_fullscreen: bool,
    /// Current window visibility state.
    pub visible: bool,
    /// Whether the most recent show/close transition used animation.
    pub last_transition_animated: bool,
}

impl Default for VLCWindow {
    fn default() -> Self {
        Self {
            title: String::new(),
            style_mask: NS_WINDOW_STYLE_MASK_CLOSABLE
                | NS_WINDOW_STYLE_MASK_RESIZABLE
                | NS_WINDOW_STYLE_MASK_FULL_SIZE_CONTENT_VIEW,
            can_become_key_window: false,
            can_become_main_window: false,
            movable_by_window_background: false,
            has_active_video: false,
            fullscreen: false,
            is_in_native_fullscreen: false,
            visible: false,
            last_transition_animated: false,
        }
    }
}

impl VLCWindow {
    /// Creates a new `VLCWindow` with default AppKit state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `@property (readonly) BOOL isInNativeFullscreen`.
    pub fn is_in_native_fullscreen(&self) -> bool {
        self.is_in_native_fullscreen
    }

    /// Updates internal native fullscreen state.
    pub fn set_native_fullscreen(&mut self, active: bool) {
        self.is_in_native_fullscreen = active;
        self.fullscreen = active;
    }

    /// Mirrors `- (void)closeAndAnimate:(BOOL)animate;`.
    pub fn close_and_animate(&mut self, animate: bool) {
        self.visible = false;
        self.last_transition_animated = animate;
    }

    /// Mirrors `- (void)orderFront:(id)sender animate:(BOOL)animate;`.
    pub fn order_front(&mut self, animate: bool) {
        self.visible = true;
        self.last_transition_animated = animate;
    }

    /// Mirrors `- (void)orderOut:(id)sender animate:(BOOL)animate;`.
    pub fn order_out(&mut self, animate: bool) {
        self.visible = false;
        self.last_transition_animated = animate;
    }
}

/// Pure-Rust port of `@interface VLCDetachedAudioWindow : VLCWindow`
/// declared in `modules/gui/macosx/windows/VLCDetachedAudioWindow.h`.
///
/// Represents the detached audio playback window with a readonly decorative audio
/// view and weak `IBOutlet` bindings for overlay controls, playback controls bar,
/// and bottom bar view.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCDetachedAudioWindow {
    /// Inherited `VLCWindow` base state.
    window: VLCWindow,
    /// `@property (readonly) VLCMainVideoViewAudioMediaDecorativeView *decorativeView;`
    decorative_view: VLCMainVideoViewAudioMediaDecorativeView,
    /// `@property (nonatomic, weak) IBOutlet VLCMainVideoViewOverlayView *overlayView;`
    pub overlay_view: Option<VLCMainVideoViewOverlayView>,
    /// `@property (nonatomic, weak) IBOutlet VLCControlsBarCommon *controlsBar;`
    pub controls_bar: Option<VLCControlsBarCommon>,
    /// `@property (nonatomic, weak) IBOutlet VLCBottomBarView *bottomBarView;`
    pub bottom_bar_view: Option<VLCBottomBarView>,
}

impl Default for VLCDetachedAudioWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCDetachedAudioWindow {
    /// Constructs a new `VLCDetachedAudioWindow` with initialized window capabilities
    /// and a default readonly `decorative_view`.
    pub fn new() -> Self {
        let mut window = VLCWindow::new();
        window.can_become_key_window = true;
        window.can_become_main_window = true;
        window.movable_by_window_background = true;

        let mut decorative_view = VLCMainVideoViewAudioMediaDecorativeView::new();
        decorative_view.apply_constraints_to_fill_superview();

        Self {
            window,
            decorative_view,
            overlay_view: None,
            controls_bar: None,
            bottom_bar_view: None,
        }
    }

    /// Constructs a `VLCDetachedAudioWindow` with explicit `IBOutlet` bindings.
    pub fn with_outlets(
        overlay_view: Option<VLCMainVideoViewOverlayView>,
        controls_bar: Option<VLCControlsBarCommon>,
        bottom_bar_view: Option<VLCBottomBarView>,
    ) -> Self {
        let mut instance = Self::new();
        instance.overlay_view = overlay_view;
        instance.controls_bar = controls_bar;
        instance.bottom_bar_view = bottom_bar_view;
        instance
    }

    /// Returns an immutable reference to the inherited `VLCWindow` state.
    pub fn window(&self) -> &VLCWindow {
        &self.window
    }

    /// Returns a mutable reference to the inherited `VLCWindow` state.
    pub fn window_mut(&mut self) -> &mut VLCWindow {
        &mut self.window
    }

    /// Returns `@property (readonly) VLCMainVideoViewAudioMediaDecorativeView *decorativeView;`.
    pub fn decorative_view(&self) -> &VLCMainVideoViewAudioMediaDecorativeView {
        &self.decorative_view
    }

    /// Returns `@property (nonatomic, weak) IBOutlet VLCMainVideoViewOverlayView *overlayView;`.
    pub fn overlay_view(&self) -> Option<&VLCMainVideoViewOverlayView> {
        self.overlay_view.as_ref()
    }

    /// Sets `@property (nonatomic, weak) IBOutlet VLCMainVideoViewOverlayView *overlayView;`.
    pub fn set_overlay_view(&mut self, overlay_view: Option<VLCMainVideoViewOverlayView>) {
        self.overlay_view = overlay_view;
    }

    /// Returns `@property (nonatomic, weak) IBOutlet VLCControlsBarCommon *controlsBar;`.
    pub fn controls_bar(&self) -> Option<&VLCControlsBarCommon> {
        self.controls_bar.as_ref()
    }

    /// Sets `@property (nonatomic, weak) IBOutlet VLCControlsBarCommon *controlsBar;`.
    pub fn set_controls_bar(&mut self, controls_bar: Option<VLCControlsBarCommon>) {
        self.controls_bar = controls_bar;
    }

    /// Returns `@property (nonatomic, weak) IBOutlet VLCBottomBarView *bottomBarView;`.
    pub fn bottom_bar_view(&self) -> Option<&VLCBottomBarView> {
        self.bottom_bar_view.as_ref()
    }

    /// Sets `@property (nonatomic, weak) IBOutlet VLCBottomBarView *bottomBarView;`.
    pub fn set_bottom_bar_view(&mut self, bottom_bar_view: Option<VLCBottomBarView>) {
        self.bottom_bar_view = bottom_bar_view;
    }

    /// Validates that all three `IBOutlet` connections (`overlayView`, `controlsBar`,
    /// `bottomBarView`) are populated, returning `VlcError::NoObj` if any weak outlet is `None`.
    pub fn validate_outlets(&self) -> VlcResult<()> {
        if self.overlay_view.is_none() {
            return Err(VlcError::NoObj);
        }
        if self.controls_bar.is_none() {
            return Err(VlcError::NoObj);
        }
        if self.bottom_bar_view.is_none() {
            return Err(VlcError::NoObj);
        }
        Ok(())
    }

    /// Configures initial outlet properties upon nib loading (`awakeFromNib`).
    pub fn configure_for_awake_from_nib(&mut self) {
        self.window.title.clear();
        if let Some(overlay) = self.overlay_view.as_mut() {
            overlay.draw_gradient_for_top_controls = true;
            overlay.darkest_gradient_white = 0.0;
            overlay.darkest_gradient_alpha = 0.8;
        }
        if let Some(bottom_bar) = self.bottom_bar_view.as_mut() {
            bottom_bar.draw_border = false;
        }
        self.decorative_view.apply_constraints_to_fill_superview();
    }

    /// Updates `styleMask` title-bar visibility when the pointer enters or exits the window.
    pub fn set_pointer_inside(&mut self, inside: bool) {
        if inside {
            self.window.style_mask |= NS_WINDOW_STYLE_MASK_TITLED;
        } else {
            self.window.style_mask &= !NS_WINDOW_STYLE_MASK_TITLED;
        }
    }

    /// Returns whether the detached audio window may become the key window.
    pub fn can_become_key_window(&self) -> bool {
        self.window.can_become_key_window
    }

    /// Returns whether the detached audio window may become the main window.
    pub fn can_become_main_window(&self) -> bool {
        self.window.can_become_main_window
    }

    /// Returns whether the detached audio window is movable by dragging its background.
    pub fn is_movable_by_window_background(&self) -> bool {
        self.window.movable_by_window_background
    }
}

impl fmt::Display for VLCDetachedAudioWindow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCDetachedAudioWindow(title={:?}, visible={}, overlay={}, controls={}, bottom_bar={})",
            self.window.title,
            self.window.visible,
            self.overlay_view.is_some(),
            self.controls_bar.is_some(),
            self.bottom_bar_view.is_some(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_window_properties_and_readonly_decorative_view() {
        let win = VLCDetachedAudioWindow::new();
        assert!(win.can_become_key_window());
        assert!(win.can_become_main_window());
        assert!(win.is_movable_by_window_background());
        assert!(!win.window().is_in_native_fullscreen());
        assert!(win.decorative_view().fills_superview);
        assert!(!win.decorative_view().translates_autoresizing_mask_into_constraints);
        assert!(win.overlay_view().is_none());
        assert!(win.controls_bar().is_none());
        assert!(win.bottom_bar_view().is_none());
    }

    #[test]
    fn outlet_binding_and_validation_work() {
        let mut win = VLCDetachedAudioWindow::new();
        assert_eq!(win.validate_outlets(), Err(VlcError::NoObj));

        win.set_overlay_view(Some(VLCMainVideoViewOverlayView::new()));
        assert_eq!(win.validate_outlets(), Err(VlcError::NoObj));

        win.set_controls_bar(Some(VLCControlsBarCommon::new()));
        assert_eq!(win.validate_outlets(), Err(VlcError::NoObj));

        win.set_bottom_bar_view(Some(VLCBottomBarView::new()));
        assert_eq!(win.validate_outlets(), Ok(()));
    }

    #[test]
    fn nib_configuration_and_pointer_hover_update_outlets_and_style_mask() {
        let mut win = VLCDetachedAudioWindow::with_outlets(
            Some(VLCMainVideoViewOverlayView::new()),
            Some(VLCControlsBarCommon::new()),
            Some(VLCBottomBarView::new()),
        );
        win.window_mut().title = "Detached".to_string();
        win.configure_for_awake_from_nib();

        assert_eq!(win.window().title, "");
        let overlay = win.overlay_view().expect("overlay outlet bound");
        assert!(overlay.draw_gradient_for_top_controls);
        assert_eq!(overlay.darkest_gradient_alpha, 0.8);
        assert!(!win.bottom_bar_view().expect("bottom bar bound").draw_border);

        assert_eq!(win.window().style_mask & NS_WINDOW_STYLE_MASK_TITLED, 0);
        win.set_pointer_inside(true);
        assert_ne!(win.window().style_mask & NS_WINDOW_STYLE_MASK_TITLED, 0);
        win.set_pointer_inside(false);
        assert_eq!(win.window().style_mask & NS_WINDOW_STYLE_MASK_TITLED, 0);
    }

    #[test]
    fn controls_bar_progress_validation_and_window_visibility() {
        let mut bar = VLCControlsBarCommon::new();
        let tick = vlc_tick_from_sec(42);
        assert_eq!(bar.set_playback_progress(0.5, tick), Ok(()));
        assert_eq!(bar.position, 0.5);
        assert_eq!(bar.current_time, tick);
        assert!(matches!(
            bar.set_playback_progress(1.5, tick),
            Err(VlcError::InvalidArg(_))
        ));

        let mut win = VLCDetachedAudioWindow::new();
        win.window_mut().order_front(true);
        assert!(win.window().visible);
        assert!(win.window().last_transition_animated);

        win.window_mut().close_and_animate(false);
        assert!(!win.window().visible);
        assert!(!win.window().last_transition_animated);
    }
}
