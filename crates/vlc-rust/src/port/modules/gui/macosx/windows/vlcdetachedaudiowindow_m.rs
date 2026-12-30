//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/VLCDetachedAudioWindow.m`
//! (and its companion interface in `modules/gui/macosx/windows/VLCDetachedAudioWindow.h`).
//!
//! Upstream provenance:
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Author: Felix Paul Kühne
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Models the detached audio playback window for the macOS GUI, including its
//! hover-tracked titlebar visibility toggle, gradient overlay configuration,
//! borderless bottom bar, decorative audio media subview layout, and Cmd+W /
//! hotkey keyboard-equivalent dispatch.

#[allow(unused_imports)]
use crate::prelude::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// AppKit `NSWindowStyleMaskTitled` bit (`1 << 0`).
pub const NS_WINDOW_STYLE_MASK_TITLED: u64 = 1 << 0;

/// AppKit `NSEventModifierFlagCommand` bit (`1 << 20`).
pub const NS_EVENT_MODIFIER_FLAG_COMMAND: u64 = 1 << 20;

/// macOS virtual key code for ANSI `W` (`kVK_ANSI_W = 13`), used for `Cmd+W`.
pub const KVK_ANSI_W: u16 = 13;

/// Default calibrated white alpha for `overlayView.darkestGradientColor`.
pub const DEFAULT_OVERLAY_DARKEST_ALPHA: f64 = 0.8;

/// Subview ordering relative to a sibling view (`NSWindowOrderingMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WindowOrderingMode {
    /// Positioned above the reference view (`NSWindowAbove`).
    Above,
    /// Positioned below the reference view (`NSWindowBelow`).
    Below,
}

/// Target view controlled by `VLCTrackingView` mouse enter/exit transitions.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum TrackedTarget {
    /// The window's `VLCMainVideoViewOverlayView`.
    OverlayView,
    /// Another named view target.
    Named(String),
}

/// Calibrated grayscale + alpha color (`[NSColor colorWithCalibratedWhite:alpha:]`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct CalibratedColor {
    pub white: f64,
    pub alpha: f64,
}

impl CalibratedColor {
    /// Creates a calibrated grayscale color with alpha clamped to `[0.0, 1.0]`.
    pub fn calibrated_white(white: f64, alpha: f64) -> Self {
        Self {
            white: white.clamp(0.0, 1.0),
            alpha: alpha.clamp(0.0, 1.0),
        }
    }
}

impl Default for CalibratedColor {
    fn default() -> Self {
        Self::calibrated_white(0.0, 1.0)
    }
}

/// State corresponding to `VLCMainVideoViewAudioMediaDecorativeView`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioMediaDecorativeView {
    /// Whether the view was instantiated from its NIB with `contentView` as owner.
    pub loaded_from_nib: bool,
    /// Mirrors `translatesAutoresizingMaskIntoConstraints` (set to `false` in setup).
    pub translates_autoresizing_mask_into_constraints: bool,
    /// Mirrors `[self.decorativeView applyConstraintsToFillSuperview]`.
    pub constraints_fill_superview: bool,
    /// Ordering mode used when inserted into `contentView` relative to `overlayView`.
    pub subview_order: Option<WindowOrderingMode>,
    /// Sibling target name relative to which this decorative view is ordered.
    pub relative_to_view: Option<TrackedTarget>,
}

/// State corresponding to `VLCMainVideoViewOverlayView`.
#[derive(Debug, Clone, PartialEq)]
pub struct MainVideoViewOverlayView {
    /// Mirrors `drawGradientForTopControls`.
    pub draw_gradient_for_top_controls: bool,
    /// Mirrors `darkestGradientColor`.
    pub darkest_gradient_color: CalibratedColor,
}

impl Default for MainVideoViewOverlayView {
    fn default() -> Self {
        Self {
            draw_gradient_for_top_controls: false,
            darkest_gradient_color: CalibratedColor::default(),
        }
    }
}

/// State corresponding to `VLCBottomBarView`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BottomBarView {
    /// Mirrors `drawBorder`.
    pub draw_border: bool,
}

impl Default for BottomBarView {
    fn default() -> Self {
        Self { draw_border: true }
    }
}

/// State corresponding to `VLCControlsBarCommon` outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ControlsBarCommon {
    /// Whether the controls bar outlet is connected.
    pub connected: bool,
}

/// State corresponding to `VLCTrackingView` (`self.contentView`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrackingView {
    /// Whether mouse tracking is active.
    pub enabled: bool,
    /// Mirrors `viewToHide`.
    pub view_to_hide: Option<TrackedTarget>,
    /// Mirrors `animatesTransition`.
    pub animates_transition: bool,
    /// Whether the `mouseEnteredBlock` callback is installed.
    pub has_mouse_entered_block: bool,
    /// Whether the `mouseExitedBlock` callback is installed.
    pub has_mouse_exited_block: bool,
}

/// Minimal representation of an AppKit `NSEvent` for key-equivalent routing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyEvent {
    /// Modifier flags bitmask (e.g., `NS_EVENT_MODIFIER_FLAG_COMMAND`).
    pub modifier_flags: u64,
    /// Hardware-independent virtual key code (e.g., `KVK_ANSI_W == 13`).
    pub key_code: u16,
    /// Optional character payload.
    pub characters: String,
    /// Optional VLC event timestamp (`VLC_TICK_INVALID` when unspecified).
    pub timestamp: VlcTick,
}

impl KeyEvent {
    /// Creates a new key event with the given modifier flags and virtual key code.
    pub fn new(modifier_flags: u64, key_code: u16) -> Self {
        Self {
            modifier_flags,
            key_code,
            characters: String::new(),
            timestamp: VLC_TICK_INVALID,
        }
    }

    /// Returns `true` if the Command modifier flag is active.
    pub const fn has_command_modifier(&self) -> bool {
        (self.modifier_flags & NS_EVENT_MODIFIER_FLAG_COMMAND) != 0
    }
}

/// Abstraction over `VLCHotkeysController` (`[VLCMain.sharedInstance.hotkeysController performKeyEquivalent:]`).
pub trait HotkeysController {
    /// Attempts to handle a key equivalent; returns `true` if consumed.
    fn perform_key_equivalent(&mut self, event: &KeyEvent) -> bool;
}

/// Abstraction over `[super performKeyEquivalent:]` on `VLCWindow` / `NSWindow`.
pub trait SuperKeyEquivalent {
    /// Delegates unhandled key equivalents to the superclass window.
    fn super_perform_key_equivalent(&mut self, event: &KeyEvent) -> bool;
}

/// Default no-op superclass handler returning `false` when no base handler consumes the key.
#[derive(Debug, Copy, Clone, Default)]
pub struct DefaultSuperKeyEquivalent;

impl SuperKeyEquivalent for DefaultSuperKeyEquivalent {
    fn super_perform_key_equivalent(&mut self, _event: &KeyEvent) -> bool {
        false
    }
}

/// Pure-Rust model of `VLCDetachedAudioWindow` (`VLCWindow` subclass).
#[derive(Debug, Clone)]
pub struct VlcDetachedAudioWindow {
    /// Window title (cleared to `""` in `awakeFromNib`).
    pub title: String,
    /// Window style mask bitfield (`NSWindow.styleMask`).
    pub style_mask: u64,
    /// Optional identifier representing `_playerController` from `VLCMain`.
    pub player_controller_id: Option<u64>,
    /// Content view acting as `VLCTrackingView`.
    pub tracking_view: TrackingView,
    /// Read-only decorative audio artwork/backdrop view (`_decorativeView`).
    decorative_view: AudioMediaDecorativeView,
    /// Top/bottom gradient overlay outlet (`overlayView`).
    pub overlay_view: MainVideoViewOverlayView,
    /// Controls bar outlet (`controlsBar`).
    pub controls_bar: ControlsBarCommon,
    /// Bottom bar outlet (`bottomBarView`).
    pub bottom_bar_view: BottomBarView,
    /// Whether the window is currently closed.
    pub is_closed: bool,
    /// Whether the most recent close requested animation (`closeAndAnimate:`).
    pub last_close_animated: bool,
    /// Tracks whether `NSNotificationCenter` has an active observer for this window.
    pub observer_registered: bool,
    /// Optional external flag cleared on `Drop` (mirrors `dealloc` observer removal).
    observer_dropped_signal: Option<Arc<AtomicBool>>,
}

impl Default for VlcDetachedAudioWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcDetachedAudioWindow {
    /// Creates an uninitialized `VlcDetachedAudioWindow` prior to `awake_from_nib`.
    pub fn new() -> Self {
        Self {
            title: String::from("VLC"),
            style_mask: 0,
            player_controller_id: None,
            tracking_view: TrackingView::default(),
            decorative_view: AudioMediaDecorativeView {
                loaded_from_nib: false,
                translates_autoresizing_mask_into_constraints: true,
                constraints_fill_superview: false,
                subview_order: None,
                relative_to_view: None,
            },
            overlay_view: MainVideoViewOverlayView::default(),
            controls_bar: ControlsBarCommon::default(),
            bottom_bar_view: BottomBarView::default(),
            is_closed: false,
            last_close_animated: false,
            observer_registered: true,
            observer_dropped_signal: None,
        }
    }

    /// Attaches an atomic signal that will be set to `true` when `Drop` runs (`dealloc`).
    pub fn attach_dealloc_signal(&mut self, signal: Arc<AtomicBool>) {
        self.observer_dropped_signal = Some(signal);
    }

    /// Returns a read-only reference to `decorativeView`.
    pub fn decorative_view(&self) -> &AudioMediaDecorativeView {
        &self.decorative_view
    }

    /// Mirrors `- (void)setupAudioDecorativeView`.
    ///
    /// Loads `VLCMainVideoViewAudioMediaDecorativeView` with `contentView` as owner,
    /// disables autoresizing-mask constraint translation, inserts it below `overlayView`,
    /// and applies constraints to fill the superview.
    pub fn setup_audio_decorative_view(&mut self) {
        self.decorative_view = AudioMediaDecorativeView {
            loaded_from_nib: true,
            translates_autoresizing_mask_into_constraints: false,
            constraints_fill_superview: true,
            subview_order: Some(WindowOrderingMode::Below),
            relative_to_view: Some(TrackedTarget::OverlayView),
        };
    }

    /// Mirrors `- (void)awakeFromNib`.
    ///
    /// Clears the window title, binds `_playerController`, configures `trackingView`,
    /// `overlayView`, and `bottomBarView`, and calls `setup_audio_decorative_view`.
    pub fn awake_from_nib(&mut self, player_controller_id: Option<u64>) {
        self.title.clear();
        self.player_controller_id = player_controller_id;

        self.tracking_view.enabled = true;
        self.tracking_view.view_to_hide = Some(TrackedTarget::OverlayView);
        self.tracking_view.animates_transition = true;
        self.tracking_view.has_mouse_entered_block = true;
        self.tracking_view.has_mouse_exited_block = true;

        self.overlay_view.draw_gradient_for_top_controls = true;
        self.overlay_view.darkest_gradient_color =
            CalibratedColor::calibrated_white(0.0, DEFAULT_OVERLAY_DARKEST_ALPHA);

        self.bottom_bar_view.draw_border = false;

        self.setup_audio_decorative_view();
    }

    /// Executes `trackingView.mouseEnteredBlock`: adds `NSWindowStyleMaskTitled`.
    pub fn on_mouse_entered(&mut self) {
        if self.tracking_view.has_mouse_entered_block {
            self.style_mask |= NS_WINDOW_STYLE_MASK_TITLED;
        }
    }

    /// Executes `trackingView.mouseExitedBlock`: removes `NSWindowStyleMaskTitled`.
    pub fn on_mouse_exited(&mut self) {
        if self.tracking_view.has_mouse_exited_block {
            self.style_mask &= !NS_WINDOW_STYLE_MASK_TITLED;
        }
    }

    /// Mirrors `- (BOOL)canBecomeKeyWindow` (`YES`).
    pub const fn can_become_key_window(&self) -> bool {
        true
    }

    /// Mirrors `- (BOOL)canBecomeMainWindow` (`YES`).
    pub const fn can_become_main_window(&self) -> bool {
        true
    }

    /// Mirrors `- (BOOL)isMovableByWindowBackground` (`YES`).
    pub const fn is_movable_by_window_background(&self) -> bool {
        true
    }

    /// Mirrors `- (void)closeAndAnimate:(BOOL)animate` from `VLCWindow`.
    pub fn close_and_animate(&mut self, animate: bool) {
        self.is_closed = true;
        self.last_close_animated = animate;
    }

    /// Mirrors `- (BOOL)performKeyEquivalent:(NSEvent *)event` using default super handling.
    pub fn perform_key_equivalent<H: HotkeysController>(
        &mut self,
        event: &KeyEvent,
        hotkeys: &mut H,
    ) -> bool {
        let mut default_super = DefaultSuperKeyEquivalent;
        self.perform_key_equivalent_with_super(event, hotkeys, &mut default_super)
    }

    /// Mirrors `- (BOOL)performKeyEquivalent:(NSEvent *)event` with an explicit super handler.
    pub fn perform_key_equivalent_with_super<H: HotkeysController, S: SuperKeyEquivalent>(
        &mut self,
        event: &KeyEvent,
        hotkeys: &mut H,
        super_handler: &mut S,
    ) -> bool {
        if event.has_command_modifier() && event.key_code == KVK_ANSI_W {
            self.close_and_animate(true);
            return true;
        }

        if hotkeys.perform_key_equivalent(event) {
            return true;
        }

        super_handler.super_perform_key_equivalent(event)
    }

    /// Mirrors `- (void)dealloc` notification observer deregistration.
    pub fn remove_observer(&mut self) {
        self.observer_registered = false;
    }

    /// Validates that `awake_from_nib` invariants hold for the detached audio window.
    pub fn validate_awake_state(&self) -> VlcResult<()> {
        if !self.title.is_empty() {
            return Err(VlcError::InvalidArg(
                "detached audio window title must be empty after awakeFromNib".into(),
            ));
        }
        if !self.decorative_view.loaded_from_nib
            || self.decorative_view.translates_autoresizing_mask_into_constraints
            || !self.decorative_view.constraints_fill_superview
            || self.decorative_view.subview_order != Some(WindowOrderingMode::Below)
        {
            return Err(VlcError::Generic(
                "decorative view layout was not configured".into(),
            ));
        }
        if self.bottom_bar_view.draw_border {
            return Err(VlcError::InvalidArg(
                "bottomBarView.drawBorder must be disabled".into(),
            ));
        }
        Ok(())
    }
}

impl Drop for VlcDetachedAudioWindow {
    fn drop(&mut self) {
        self.remove_observer();
        if let Some(signal) = &self.observer_dropped_signal {
            signal.store(true, Ordering::SeqCst);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockHotkeys {
        handled_key_codes: Vec<u16>,
        should_consume: bool,
    }

    impl HotkeysController for MockHotkeys {
        fn perform_key_equivalent(&mut self, event: &KeyEvent) -> bool {
            self.handled_key_codes.push(event.key_code);
            self.should_consume
        }
    }

    struct MockSuper {
        called: bool,
        consume: bool,
    }

    impl SuperKeyEquivalent for MockSuper {
        fn super_perform_key_equivalent(&mut self, _event: &KeyEvent) -> bool {
            self.called = true;
            self.consume
        }
    }

    #[test]
    fn awake_from_nib_configures_views_and_decorative_subview() {
        let mut window = VlcDetachedAudioWindow::new();
        window.awake_from_nib(Some(42));

        assert_eq!(window.title, "");
        assert_eq!(window.player_controller_id, Some(42));
        assert_eq!(
            window.tracking_view.view_to_hide,
            Some(TrackedTarget::OverlayView)
        );
        assert!(window.tracking_view.animates_transition);
        assert!(window.overlay_view.draw_gradient_for_top_controls);
        assert_eq!(
            window.overlay_view.darkest_gradient_color,
            CalibratedColor::calibrated_white(0.0, 0.8)
        );
        assert!(!window.bottom_bar_view.draw_border);

        let dec = window.decorative_view();
        assert!(dec.loaded_from_nib);
        assert!(!dec.translates_autoresizing_mask_into_constraints);
        assert!(dec.constraints_fill_superview);
        assert_eq!(dec.subview_order, Some(WindowOrderingMode::Below));
        assert_eq!(dec.relative_to_view, Some(TrackedTarget::OverlayView));
        assert!(window.validate_awake_state().is_ok());
    }

    #[test]
    fn mouse_enter_and_exit_toggle_titled_style_mask() {
        let mut window = VlcDetachedAudioWindow::new();
        // Pre-seed another unrelated window style bit to verify bitwise preservation.
        const OTHER_MASK: u64 = 1 << 3;
        window.style_mask = OTHER_MASK;
        window.awake_from_nib(None);

        window.on_mouse_entered();
        assert_eq!(window.style_mask, OTHER_MASK | NS_WINDOW_STYLE_MASK_TITLED);

        window.on_mouse_exited();
        assert_eq!(window.style_mask, OTHER_MASK);
    }

    #[test]
    fn window_capability_flags_and_dealloc_signal() {
        let dealloc_flag = Arc::new(AtomicBool::new(false));
        {
            let mut window = VlcDetachedAudioWindow::new();
            window.attach_dealloc_signal(Arc::clone(&dealloc_flag));
            assert!(window.can_become_key_window());
            assert!(window.can_become_main_window());
            assert!(window.is_movable_by_window_background());
            assert!(window.observer_registered);
        }
        assert!(dealloc_flag.load(Ordering::SeqCst));
    }

    #[test]
    fn perform_key_equivalent_handles_cmd_w_hotkeys_and_super() {
        let mut window = VlcDetachedAudioWindow::new();
        window.awake_from_nib(Some(1));

        let mut hotkeys = MockHotkeys {
            handled_key_codes: Vec::new(),
            should_consume: false,
        };
        let mut sup = MockSuper {
            called: false,
            consume: true,
        };

        // Cmd+W closes with animation immediately and short-circuits hotkeys/super.
        let cmd_w = KeyEvent::new(NS_EVENT_MODIFIER_FLAG_COMMAND, KVK_ANSI_W);
        assert!(window.perform_key_equivalent_with_super(&cmd_w, &mut hotkeys, &mut sup));
        assert!(window.is_closed);
        assert!(window.last_close_animated);
        assert!(hotkeys.handled_key_codes.is_empty());
        assert!(!sup.called);

        // Non-Cmd+W falls through to hotkeys, then super if hotkeys returns false.
        let space_key = KeyEvent::new(0, 49);
        assert!(window.perform_key_equivalent_with_super(&space_key, &mut hotkeys, &mut sup));
        assert_eq!(hotkeys.handled_key_codes, vec![49]);
        assert!(sup.called);

        // When hotkeys consumes the event, super is not called.
        hotkeys.should_consume = true;
        sup.called = false;
        let arrow_key = KeyEvent::new(0, 124);
        assert!(window.perform_key_equivalent_with_super(&arrow_key, &mut hotkeys, &mut sup));
        assert_eq!(hotkeys.handled_key_codes, vec![49, 124]);
        assert!(!sup.called);
    }
}
