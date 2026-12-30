//! Pure-Rust port of `modules/gui/macosx/windows/video/VLCMainVideoViewController.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/windows/video/VLCMainVideoViewController.h`
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later
//!   version (GPL-2.0-or-later).

use std::fmt;

use crate::prelude::*;

/// User-defaults preference key selecting the classic video player layout
/// (`VLCUseClassicVideoPlayerLayoutKey`).
pub const VLC_USE_CLASSIC_VIDEO_PLAYER_LAYOUT_KEY: &str = "VLCUseClassicVideoPlayerLayoutKey";

/// Minimum mouse-hide timeout in VLC ticks (1 second, mirroring `MAX(timeout / 1000, 1)`).
pub const VLC_MIN_CONTROLS_AUTOHIDE_TIMEOUT: VlcTick = vlc_tick_from_sec(1);

/// Default playback-end countdown duration in VLC ticks.
pub const VLC_PLAYBACK_END_COUNTDOWN_DURATION: VlcTick = vlc_tick_from_sec(10);

/// 2D point in AppKit view/window coordinates (`NSPoint`).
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
}

/// 2D rectangle in AppKit view/window coordinates (`NSRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl NsRect {
    /// Creates a new `NsRect`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self { x, y, width, height }
    }

    /// Returns `true` if `point` lies within this rectangle (`NSPointInRect` semantics).
    pub fn contains(&self, point: NsPoint) -> bool {
        self.width > 0.0
            && self.height > 0.0
            && point.x >= self.x
            && point.x < self.x + self.width
            && point.y >= self.y
            && point.y < self.y + self.height
    }
}

/// AppKit control size (`NSControlSize`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NsControlSize {
    #[default]
    Regular,
    Small,
    Mini,
    Large,
}

/// Pure-Rust representation of an AppKit `NSView`.
#[derive(Debug, Clone, PartialEq)]
pub struct NsView {
    pub id: u64,
    pub frame: NsRect,
    pub bounds: NsRect,
    pub hidden: bool,
    pub alpha_value: f64,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub attached_to_superview: bool,
}

impl Default for NsView {
    fn default() -> Self {
        Self {
            id: 0,
            frame: NsRect::default(),
            bounds: NsRect::default(),
            hidden: false,
            alpha_value: 1.0,
            translates_autoresizing_mask_into_constraints: true,
            attached_to_superview: true,
        }
    }
}

impl NsView {
    /// Creates a new `NsView` with the given identifier and frame.
    pub fn with_frame(id: u64, frame: NsRect) -> Self {
        Self {
            id,
            frame,
            bounds: NsRect::new(0.0, 0.0, frame.width, frame.height),
            ..Self::default()
        }
    }
}

/// Forward-declared `VLCVoutView` (`<windows/video/VLCVoutView.h>`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcVoutView {
    pub view: NsView,
    pub vout_active: bool,
}

/// Pure-Rust representation of an AppKit `NSBox`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NsBox {
    pub view: NsView,
    pub title: String,
}

/// Forward-declared `VLCMainVideoViewOverlayView`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMainVideoViewOverlayView {
    pub view: NsView,
    pub draw_gradient_for_top_controls: bool,
    pub needs_display: bool,
}

/// Forward-declared `VLCMainVideoViewControlsBar`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMainVideoViewControlsBar {
    pub view: NsView,
    pub playback_settings_shown: bool,
    pub playing_item_display_hidden: bool,
}

/// Pure-Rust representation of an AppKit `NSButton`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NsButton {
    pub view: NsView,
    pub control_size: NsControlSize,
    pub state_on: bool,
}

/// Pure-Rust representation of an AppKit `NSLayoutConstraint`.
#[derive(Debug, Clone, PartialEq)]
pub struct NsLayoutConstraint {
    pub identifier: String,
    pub constant: f64,
    pub active: bool,
    pub priority: f32,
}

impl Default for NsLayoutConstraint {
    fn default() -> Self {
        Self {
            identifier: String::new(),
            constant: 0.0,
            active: false,
            priority: 1000.0,
        }
    }
}

impl NsLayoutConstraint {
    /// Creates a named layout constraint.
    pub fn new(identifier: impl Into<String>, constant: f64, active: bool) -> Self {
        Self {
            identifier: identifier.into(),
            constant,
            active,
            priority: 1000.0,
        }
    }
}

/// Forward-declared `VLCVisualEffectView`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcVisualEffectView {
    pub view: NsView,
}

/// Pure-Rust representation of an AppKit `NSProgressIndicator`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NsProgressIndicator {
    pub hidden: bool,
    pub animating: bool,
}

/// Pure-Rust representation of an AppKit `NSImageView`.
#[derive(Debug, Clone, PartialEq)]
pub struct NsImageView {
    pub hidden: bool,
    pub alpha_value: f64,
    pub image_name: Option<String>,
}

impl Default for NsImageView {
    fn default() -> Self {
        Self {
            hidden: false,
            alpha_value: 1.0,
            image_name: None,
        }
    }
}

/// Forward-declared `VLCMainVideoViewAudioMediaDecorativeView`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMainVideoViewAudioMediaDecorativeView {
    pub view: NsView,
    pub foreground_cover_art_frame: NsRect,
}

/// Forward-declared `VLCPlaybackEndViewController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlaybackEndViewController {
    pub presented: bool,
    pub hide_library_controls: bool,
    pub countdown_active: bool,
    pub countdown_remaining_ticks: VlcTick,
}

impl Default for VlcPlaybackEndViewController {
    fn default() -> Self {
        Self {
            presented: false,
            hide_library_controls: false,
            countdown_active: false,
            countdown_remaining_ticks: VLC_TICK_INVALID,
        }
    }
}

/// Dismissal callback type matching `void (^endViewDismissHandler)(void)`.
pub type EndViewDismissHandler = Box<dyn FnMut() + Send + 'static>;

/// Pure-Rust interface and state model for `VLCMainVideoViewController`
/// (`NSViewController` subclass in `VLCMainVideoViewController.h`).
pub struct VlcMainVideoViewController {
    // @property (readwrite, ...) IBOutlet properties
    pub vout_containing_view: Option<NsView>,
    pub vout_view: Option<VlcVoutView>,
    pub main_controls_view: Option<NsBox>,
    pub overlay_view: Option<VlcMainVideoViewOverlayView>,
    pub bottom_bar_view: Option<NsView>,
    pub controls_bar: Option<VlcMainVideoViewControlsBar>,
    pub return_button: Option<NsButton>,
    pub play_queue_button: Option<NsButton>,
    pub return_button_top_constraint: Option<NsLayoutConstraint>,
    pub return_button_leading_constraint: Option<NsLayoutConstraint>,
    pub play_queue_button_top_constraint: Option<NsLayoutConstraint>,
    pub play_queue_button_trailing_constraint: Option<NsLayoutConstraint>,
    pub video_view_bottom_constraint: Option<NsLayoutConstraint>,
    pub fake_title_bar: Option<VlcVisualEffectView>,
    pub fake_title_bar_height_constraint: Option<NsLayoutConstraint>,
    pub loading_indicator: Option<NsProgressIndicator>,
    pub float_on_top_indicator_image_view: Option<NsImageView>,
    pub classic_view_bottom_bar_container_view: Option<NsView>,

    // @property (readonly) / backing state
    video_view_bottom_to_view_constraint: Option<NsLayoutConstraint>,
    audio_decorative_view: VlcMainVideoViewAudioMediaDecorativeView,
    autohide_controls: bool,
    display_library_controls: bool,
    pip_is_active: bool,
    playback_end_view_controller: VlcPlaybackEndViewController,
    end_view_dismiss_handler: Option<EndViewDismissHandler>,

    // Controller state tracked across show/hide, PiP acquire/return, and IBActions
    classic_layout: bool,
    vout_taken: bool,
    controls_visible: bool,
    autohide_timer_active: bool,
    autohide_timeout: VlcTick,
    pointer_location: Option<NsPoint>,
    play_queue_toggled_count: u64,
    return_to_library_count: u64,
}

impl Default for VlcMainVideoViewController {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for VlcMainVideoViewController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcMainVideoViewController")
            .field("vout_containing_view", &self.vout_containing_view)
            .field("vout_view", &self.vout_view)
            .field("main_controls_view", &self.main_controls_view)
            .field("overlay_view", &self.overlay_view)
            .field("bottom_bar_view", &self.bottom_bar_view)
            .field("controls_bar", &self.controls_bar)
            .field("return_button", &self.return_button)
            .field("play_queue_button", &self.play_queue_button)
            .field("autohide_controls", &self.autohide_controls)
            .field("display_library_controls", &self.display_library_controls)
            .field("pip_is_active", &self.pip_is_active)
            .field("playback_end_view_controller", &self.playback_end_view_controller)
            .field("has_end_view_dismiss_handler", &self.end_view_dismiss_handler.is_some())
            .field("classic_layout", &self.classic_layout)
            .field("vout_taken", &self.vout_taken)
            .field("controls_visible", &self.controls_visible)
            .field("autohide_timer_active", &self.autohide_timer_active)
            .field("autohide_timeout", &self.autohide_timeout)
            .finish()
    }
}

impl VlcMainVideoViewController {
    /// Creates a new `VlcMainVideoViewController` with default outlet state.
    pub fn new() -> Self {
        Self {
            vout_containing_view: Some(NsView::with_frame(1, NsRect::new(0.0, 0.0, 1280.0, 720.0))),
            vout_view: Some(VlcVoutView::default()),
            main_controls_view: Some(NsBox::default()),
            overlay_view: Some(VlcMainVideoViewOverlayView::default()),
            bottom_bar_view: Some(NsView::default()),
            controls_bar: Some(VlcMainVideoViewControlsBar::default()),
            return_button: Some(NsButton::default()),
            play_queue_button: Some(NsButton::default()),
            return_button_top_constraint: Some(NsLayoutConstraint::new("returnButtonTop", 0.0, true)),
            return_button_leading_constraint: Some(NsLayoutConstraint::new("returnButtonLeading", 0.0, true)),
            play_queue_button_top_constraint: Some(NsLayoutConstraint::new("playQueueButtonTop", 0.0, true)),
            play_queue_button_trailing_constraint: Some(NsLayoutConstraint::new("playQueueButtonTrailing", 0.0, true)),
            video_view_bottom_constraint: Some(NsLayoutConstraint::new("videoViewBottom", 0.0, true)),
            fake_title_bar: Some(VlcVisualEffectView::default()),
            fake_title_bar_height_constraint: Some(NsLayoutConstraint::new("fakeTitleBarHeight", 0.0, true)),
            loading_indicator: Some(NsProgressIndicator {
                hidden: true,
                animating: false,
            }),
            float_on_top_indicator_image_view: Some(NsImageView {
                hidden: true,
                alpha_value: 1.0,
                image_name: None,
            }),
            classic_view_bottom_bar_container_view: None,
            video_view_bottom_to_view_constraint: Some(NsLayoutConstraint::new(
                "videoViewBottomToView",
                0.0,
                false,
            )),
            audio_decorative_view: VlcMainVideoViewAudioMediaDecorativeView::default(),
            autohide_controls: true,
            display_library_controls: false,
            pip_is_active: false,
            playback_end_view_controller: VlcPlaybackEndViewController::default(),
            end_view_dismiss_handler: None,
            classic_layout: false,
            vout_taken: false,
            controls_visible: true,
            autohide_timer_active: false,
            autohide_timeout: VLC_MIN_CONTROLS_AUTOHIDE_TIMEOUT,
            pointer_location: None,
            play_queue_toggled_count: 0,
            return_to_library_count: 0,
        }
    }

    /// `@property (readonly) NSLayoutConstraint *videoViewBottomToViewConstraint;`
    pub fn video_view_bottom_to_view_constraint(&self) -> Option<&NsLayoutConstraint> {
        self.video_view_bottom_to_view_constraint.as_ref()
    }

    /// `@property (readonly, strong) VLCMainVideoViewAudioMediaDecorativeView *audioDecorativeView;`
    pub fn audio_decorative_view(&self) -> &VlcMainVideoViewAudioMediaDecorativeView {
        &self.audio_decorative_view
    }

    /// `@property (readwrite, nonatomic) BOOL autohideControls;`
    pub fn autohide_controls(&self) -> bool {
        self.autohide_controls
    }

    /// Setter for `autohideControls`.
    pub fn set_autohide_controls(&mut self, autohide: bool) {
        if self.autohide_controls == autohide {
            return;
        }
        self.autohide_controls = autohide;
        if autohide {
            self.autohide_timer_active = true;
        } else {
            self.show_controls();
        }
    }

    /// `@property (readwrite, nonatomic) BOOL displayLibraryControls;`
    pub fn display_library_controls(&self) -> bool {
        self.display_library_controls
    }

    /// Setter for `displayLibraryControls`.
    pub fn set_display_library_controls(&mut self, display: bool) {
        self.display_library_controls = display;
        if let Some(btn) = &mut self.return_button {
            btn.view.hidden = !display;
        }
        if let Some(btn) = &mut self.play_queue_button {
            btn.view.hidden = !display;
        }
    }

    /// `@property (readonly) BOOL mouseOnControls;`
    pub fn mouse_on_controls(&self) -> bool {
        let Some(pos) = self.pointer_location else {
            return false;
        };

        let on_bottom_bar = self
            .bottom_bar_view
            .as_ref()
            .is_some_and(|v| !v.hidden && v.frame.contains(pos));
        let on_return_button = self
            .return_button
            .as_ref()
            .is_some_and(|b| !b.view.hidden && b.view.frame.contains(pos));
        let on_play_queue_button = self
            .play_queue_button
            .as_ref()
            .is_some_and(|b| !b.view.hidden && b.view.frame.contains(pos));

        on_bottom_bar || on_return_button || on_play_queue_button
    }

    /// `@property (readonly) BOOL pipIsActive;`
    pub fn pip_is_active(&self) -> bool {
        self.pip_is_active
    }

    /// `@property (readonly) VLCPlaybackEndViewController *playbackEndViewController;`
    pub fn playback_end_view_controller(&self) -> &VlcPlaybackEndViewController {
        &self.playback_end_view_controller
    }

    /// `@property (readwrite) void (^endViewDismissHandler)(void);`
    pub fn set_end_view_dismiss_handler(&mut self, handler: Option<EndViewDismissHandler>) {
        self.end_view_dismiss_handler = handler;
    }

    /// Invokes `endViewDismissHandler` if set.
    pub fn invoke_end_view_dismiss_handler(&mut self) -> bool {
        if let Some(handler) = self.end_view_dismiss_handler.as_mut() {
            handler();
            true
        } else {
            false
        }
    }

    /// Configures whether the controller uses the classic layout (`VLCUseClassicVideoPlayerLayoutKey`).
    pub fn set_classic_layout(&mut self, classic: bool) {
        self.classic_layout = classic;
    }

    /// Returns whether classic video player layout is enabled.
    pub fn classic_layout(&self) -> bool {
        self.classic_layout
    }

    /// Updates the current pointer position in window coordinates for `mouseOnControls` checks.
    pub fn set_pointer_location(&mut self, location: Option<NsPoint>) {
        self.pointer_location = location;
    }

    /// Sets the autohide timeout in milliseconds, clamped to at least 1 second.
    pub fn set_autohide_timeout_ms(&mut self, timeout_ms: i64) {
        let clamped_sec = (timeout_ms / 1000).max(1);
        self.autohide_timeout = vlc_tick_from_sec(clamped_sec);
    }

    /// Returns the configured autohide timeout in VLC ticks.
    pub fn autohide_timeout(&self) -> VlcTick {
        self.autohide_timeout
    }

    /// Returns `true` when playback controls are currently visible.
    pub fn controls_visible(&self) -> bool {
        self.controls_visible
    }

    /// Returns `true` when the autohide timer is armed.
    pub fn autohide_timer_active(&self) -> bool {
        self.autohide_timer_active
    }

    /// Returns how many times `togglePlayQueue:` was invoked.
    pub fn play_queue_toggled_count(&self) -> u64 {
        self.play_queue_toggled_count
    }

    /// Returns how many times `returnToLibrary:` was invoked.
    pub fn return_to_library_count(&self) -> u64 {
        self.return_to_library_count
    }

    /// `- (void)showControls;`
    pub fn show_controls(&mut self) {
        if self.vout_taken {
            return;
        }

        self.autohide_timer_active = false;

        if self.classic_layout {
            if let Some(c) = &mut self.video_view_bottom_to_view_constraint {
                c.active = false;
            }
            if let Some(c) = &mut self.video_view_bottom_constraint {
                c.active = true;
            }
        }

        if let Some(controls) = &mut self.main_controls_view {
            controls.view.alpha_value = 1.0;
        }
        if let Some(indicator) = &mut self.float_on_top_indicator_image_view {
            indicator.alpha_value = 1.0;
        }

        self.controls_visible = true;
        if self.autohide_controls {
            self.autohide_timer_active = true;
        }
    }

    /// `- (void)hideControls;`
    pub fn hide_controls(&mut self) {
        if self.vout_taken {
            return;
        }

        self.autohide_timer_active = false;

        if self.mouse_on_controls() {
            self.show_controls();
            return;
        }

        if self.classic_layout {
            if let Some(c) = &mut self.video_view_bottom_constraint {
                c.active = false;
            }
            if let Some(c) = &mut self.video_view_bottom_to_view_constraint {
                c.active = true;
            }
        }

        if let Some(controls) = &mut self.main_controls_view {
            controls.view.alpha_value = 0.0;
        }
        if let Some(indicator) = &mut self.float_on_top_indicator_image_view {
            indicator.alpha_value = 0.0;
        }

        self.controls_visible = false;
    }

    /// `- (nullable NSView *)acquireVideoView;`
    pub fn acquire_video_view(&mut self) -> Option<NsView> {
        if self.vout_taken {
            return None;
        }
        let mut view = self.vout_containing_view.take()?;
        view.attached_to_superview = false;
        self.vout_taken = true;
        self.pip_is_active = true;
        Some(view)
    }

    /// `- (void)returnVideoView:(NSView *)videoView;`
    pub fn return_video_view(&mut self, mut video_view: NsView) -> VlcResult<()> {
        if !self.vout_taken {
            return Err(VlcError::InvalidArg(
                "cannot return video view when none is acquired".to_owned(),
            ));
        }

        video_view.attached_to_superview = true;
        if self.classic_layout {
            video_view.translates_autoresizing_mask_into_constraints = false;
            if let Some(c) = &mut self.video_view_bottom_constraint {
                c.active = true;
            }
            if let Some(c) = &mut self.video_view_bottom_to_view_constraint {
                c.active = false;
            }
        }

        self.vout_containing_view = Some(video_view);
        self.vout_taken = false;
        self.pip_is_active = false;
        Ok(())
    }

    /// `- (void)displayPlaybackEndView;`
    pub fn display_playback_end_view(&mut self) {
        self.playback_end_view_controller.hide_library_controls = !self.display_library_controls;
        self.playback_end_view_controller.presented = true;
        self.playback_end_view_controller.countdown_active = true;
        self.playback_end_view_controller.countdown_remaining_ticks =
            VLC_PLAYBACK_END_COUNTDOWN_DURATION;
    }

    /// Dismisses the playback end view, invoking `endViewDismissHandler` if present.
    pub fn dismiss_playback_end_view(&mut self, return_to_library_if_unhandled: bool) {
        self.playback_end_view_controller.countdown_active = false;
        self.playback_end_view_controller.countdown_remaining_ticks = VLC_TICK_INVALID;
        self.playback_end_view_controller.presented = false;

        if !self.invoke_end_view_dismiss_handler() && return_to_library_if_unhandled {
            self.return_to_library(None);
        }
    }

    /// `- (IBAction)togglePlayQueue:(id)sender;`
    pub fn toggle_play_queue(&mut self, _sender: Option<&str>) {
        self.play_queue_toggled_count = self.play_queue_toggled_count.saturating_add(1);
        if let Some(btn) = &mut self.play_queue_button {
            btn.state_on = !btn.state_on;
        }
    }

    /// `- (IBAction)returnToLibrary:(id)sender;`
    pub fn return_to_library(&mut self, _sender: Option<&str>) {
        self.playback_end_view_controller.countdown_active = false;
        self.playback_end_view_controller.countdown_remaining_ticks = VLC_TICK_INVALID;
        self.playback_end_view_controller.presented = false;
        self.return_to_library_count = self.return_to_library_count.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn key_constant_and_default_state() {
        assert_eq!(
            VLC_USE_CLASSIC_VIDEO_PLAYER_LAYOUT_KEY,
            "VLCUseClassicVideoPlayerLayoutKey"
        );
        let ctrl = VlcMainVideoViewController::new();
        assert!(ctrl.autohide_controls());
        assert!(!ctrl.display_library_controls());
        assert!(!ctrl.pip_is_active());
        assert!(!ctrl.mouse_on_controls());
        assert!(ctrl.controls_visible());
        assert_eq!(ctrl.autohide_timeout(), vlc_tick_from_sec(1));
    }

    #[test]
    fn acquire_and_return_video_view_lifecycle() {
        let mut ctrl = VlcMainVideoViewController::new();
        ctrl.set_classic_layout(true);

        let acquired = ctrl.acquire_video_view().expect("video view should be available");
        assert!(!acquired.attached_to_superview);
        assert!(ctrl.pip_is_active());
        assert!(ctrl.acquire_video_view().is_none(), "double acquire must return None");

        ctrl.return_video_view(acquired)
            .expect("returning acquired video view should succeed");
        assert!(!ctrl.pip_is_active());
        let restored = ctrl.vout_containing_view.as_ref().expect("view restored");
        assert!(restored.attached_to_superview);
        assert!(!restored.translates_autoresizing_mask_into_constraints);
        assert!(ctrl.video_view_bottom_constraint.as_ref().unwrap().active);
        assert!(!ctrl.video_view_bottom_to_view_constraint().unwrap().active);

        let stray = NsView::default();
        assert!(ctrl.return_video_view(stray).is_err());
    }

    #[test]
    fn controls_autohide_and_mouse_hit_testing() {
        let mut ctrl = VlcMainVideoViewController::new();
        ctrl.set_classic_layout(true);
        ctrl.bottom_bar_view = Some(NsView::with_frame(2, NsRect::new(100.0, 20.0, 400.0, 50.0)));

        // Pointer over bottom bar prevents hiding controls.
        ctrl.set_pointer_location(Some(NsPoint::new(150.0, 40.0)));
        assert!(ctrl.mouse_on_controls());
        ctrl.hide_controls();
        assert!(ctrl.controls_visible());
        assert_eq!(ctrl.main_controls_view.as_ref().unwrap().view.alpha_value, 1.0);

        // Moving pointer away allows hide_controls to switch classic constraints and fade alpha.
        ctrl.set_pointer_location(Some(NsPoint::new(10.0, 10.0)));
        assert!(!ctrl.mouse_on_controls());
        ctrl.hide_controls();
        assert!(!ctrl.controls_visible());
        assert_eq!(ctrl.main_controls_view.as_ref().unwrap().view.alpha_value, 0.0);
        assert!(!ctrl.video_view_bottom_constraint.as_ref().unwrap().active);
        assert!(ctrl.video_view_bottom_to_view_constraint().unwrap().active);

        // Disabling autohide forces controls visible and disarms the timer.
        ctrl.set_autohide_controls(false);
        assert!(ctrl.controls_visible());
        assert!(!ctrl.autohide_timer_active());
    }

    #[test]
    fn playback_end_view_and_actions() {
        let mut ctrl = VlcMainVideoViewController::new();
        ctrl.set_display_library_controls(true);
        assert!(!ctrl.return_button.as_ref().unwrap().view.hidden);
        assert!(!ctrl.play_queue_button.as_ref().unwrap().view.hidden);

        ctrl.toggle_play_queue(Some("menu"));
        assert_eq!(ctrl.play_queue_toggled_count(), 1);
        assert!(ctrl.play_queue_button.as_ref().unwrap().state_on);

        let dismissed = Arc::new(AtomicBool::new(false));
        let dismissed_clone = Arc::clone(&dismissed);
        ctrl.set_end_view_dismiss_handler(Some(Box::new(move || {
            dismissed_clone.store(true, Ordering::SeqCst);
        })));

        ctrl.display_playback_end_view();
        let end_vc = ctrl.playback_end_view_controller();
        assert!(end_vc.presented);
        assert!(!end_vc.hide_library_controls);
        assert!(end_vc.countdown_active);
        assert_eq!(end_vc.countdown_remaining_ticks, VLC_PLAYBACK_END_COUNTDOWN_DURATION);

        ctrl.dismiss_playback_end_view(true);
        assert!(dismissed.load(Ordering::SeqCst));
        assert!(!ctrl.playback_end_view_controller().presented);
        assert_eq!(ctrl.return_to_library_count(), 0);

        ctrl.display_playback_end_view();
        ctrl.return_to_library(Some("returnButton"));
        assert!(!ctrl.playback_end_view_controller().presented);
        assert_eq!(ctrl.return_to_library_count(), 1);
    }
}
