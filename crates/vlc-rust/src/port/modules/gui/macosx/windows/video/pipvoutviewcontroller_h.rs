//! Pure-Rust port of `modules/gui/macosx/windows/video/PIPVoutViewController.h`
//! from `videolan/vlc`.
//!
//! Original copyright (C) 2024 VLC authors and VideoLAN.
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version.
//!
//! Declares the Picture-in-Picture (PiP) video output view controller interface
//! (`PIPVoutViewController`), pairing a PiP view controller with a
//! `VLCPlayerController` and exposing a nullable `boundsChangeHandler` callback.

use std::fmt;

use crate::prelude::*;

/// Callback invoked when the PiP video output view's layout bounds transition
/// to a new non-empty rectangle (`void (^boundsChangeHandler)(void)`).
pub type BoundsChangeHandler = Box<dyn FnMut() + Send>;

/// Two-dimensional rectangle mirroring Cocoa `NSRect` for view bounds tracking.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ViewRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl ViewRect {
    /// Zero rectangle (`NSZeroRect`).
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
    };

    /// Constructs a new `ViewRect` from origin and size components.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns `true` when the rectangle has zero or negative area (`NSIsEmptyRect`).
    pub fn is_empty(self) -> bool {
        !self.width.is_finite()
            || !self.height.is_finite()
            || self.width <= 0.0
            || self.height <= 0.0
    }
}

/// Forward-declared handle state for Apple's private `PIPViewController`.
#[derive(Debug, Clone, PartialEq)]
pub struct PipViewController {
    pub identifier: String,
    pub playing: bool,
    pub elapsed_time: f64,
    pub content_duration: f64,
    pub playback_rate: f32,
    pub requires_linear_playback: bool,
}

impl Default for PipViewController {
    fn default() -> Self {
        Self {
            identifier: String::from("PIPViewController"),
            playing: false,
            elapsed_time: 0.0,
            content_duration: 0.0,
            playback_rate: 1.0,
            requires_linear_playback: false,
        }
    }
}

impl PipViewController {
    /// Creates a new `PipViewController` descriptor with the given identifier.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            ..Self::default()
        }
    }
}

/// Forward-declared handle state for `VLCPlayerController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlayerController {
    pub time: VlcTick,
    pub length: VlcTick,
    pub buffer_fill: f32,
    pub playback_rate: f32,
    pub seekable: bool,
    pub playing: bool,
}

impl Default for VlcPlayerController {
    fn default() -> Self {
        Self {
            time: VLC_TICK_INVALID,
            length: VLC_TICK_INVALID,
            buffer_fill: 0.0,
            playback_rate: 1.0,
            seekable: false,
            playing: false,
        }
    }
}

impl VlcPlayerController {
    /// Creates a new `VlcPlayerController` snapshot.
    pub fn new(time: VlcTick, length: VlcTick) -> Self {
        Self {
            time,
            length,
            ..Self::default()
        }
    }
}

/// Pure-Rust representation of `@interface PIPVoutViewController : NSViewController`.
///
/// Manages the pairing between a `PipViewController` and a `VlcPlayerController`,
/// along with the nullable `bounds_change_handler` property triggered when the
/// view lays out into a non-empty, changed bounds rectangle.
pub struct PipVoutViewController {
    pip_view_controller: PipViewController,
    player_controller: VlcPlayerController,
    bounds_change_handler: Option<BoundsChangeHandler>,
    view_bounds: ViewRect,
    previous_bounds: ViewRect,
}

impl fmt::Debug for PipVoutViewController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PipVoutViewController")
            .field("pip_view_controller", &self.pip_view_controller)
            .field("player_controller", &self.player_controller)
            .field(
                "bounds_change_handler",
                &if self.bounds_change_handler.is_some() {
                    "Some(<handler>)"
                } else {
                    "None"
                },
            )
            .field("view_bounds", &self.view_bounds)
            .field("previous_bounds", &self.previous_bounds)
            .finish()
    }
}

impl PipVoutViewController {
    /// Designated initializer matching
    /// `- (instancetype)initWithPIPViewController:playerController:`.
    pub fn init_with_pip_view_controller(
        pip_view_controller: PipViewController,
        player_controller: VlcPlayerController,
    ) -> Self {
        Self {
            pip_view_controller,
            player_controller,
            bounds_change_handler: None,
            view_bounds: ViewRect::ZERO,
            previous_bounds: ViewRect::ZERO,
        }
    }

    /// Returns a shared reference to the associated `PipViewController`.
    pub fn pip_view_controller(&self) -> &PipViewController {
        &self.pip_view_controller
    }

    /// Returns a mutable reference to the associated `PipViewController`.
    pub fn pip_view_controller_mut(&mut self) -> &mut PipViewController {
        &mut self.pip_view_controller
    }

    /// Returns a shared reference to the associated `VlcPlayerController`.
    pub fn player_controller(&self) -> &VlcPlayerController {
        &self.player_controller
    }

    /// Returns a mutable reference to the associated `VlcPlayerController`.
    pub fn player_controller_mut(&mut self) -> &mut VlcPlayerController {
        &mut self.player_controller
    }

    /// Returns `true` if `bounds_change_handler` is currently set (`!= nil`).
    pub fn has_bounds_change_handler(&self) -> bool {
        self.bounds_change_handler.is_some()
    }

    /// Sets `@property (nonatomic, copy, nullable) void (^boundsChangeHandler)(void)`.
    pub fn set_bounds_change_handler<F>(&mut self, handler: F)
    where
        F: FnMut() + Send + 'static,
    {
        self.bounds_change_handler = Some(Box::new(handler));
    }

    /// Clears `bounds_change_handler` (equivalent to setting it to `nil`).
    pub fn clear_bounds_change_handler(&mut self) {
        self.bounds_change_handler = None;
    }

    /// Takes ownership of the current `bounds_change_handler`, leaving `None`.
    pub fn take_bounds_change_handler(&mut self) -> Option<BoundsChangeHandler> {
        self.bounds_change_handler.take()
    }

    /// Returns the current view bounds.
    pub fn view_bounds(&self) -> ViewRect {
        self.view_bounds
    }

    /// Returns the last laid-out non-empty view bounds.
    pub fn previous_bounds(&self) -> ViewRect {
        self.previous_bounds
    }

    /// Resets the tracked previous bounds to `ViewRect::ZERO` (matching `setView:`).
    pub fn reset_view(&mut self) {
        self.view_bounds = ViewRect::ZERO;
        self.previous_bounds = ViewRect::ZERO;
    }

    /// Applies a new layout bounds rectangle and triggers/clears `bounds_change_handler`
    /// if the rectangle is non-empty and differs from `previous_bounds`.
    ///
    /// Returns `true` if a non-empty bounds change was recorded and the handler fired.
    pub fn notify_bounds_layout(&mut self, current_bounds: ViewRect) -> bool {
        self.view_bounds = current_bounds;
        if !current_bounds.is_empty() && current_bounds != self.previous_bounds {
            self.previous_bounds = current_bounds;
            if let Some(mut handler) = self.bounds_change_handler.take() {
                handler();
                return true;
            }
        }
        false
    }

    /// Validates the controller's internal invariants.
    pub fn validate(&self) -> VlcResult<()> {
        if self.pip_view_controller.identifier.is_empty() {
            return Err(VlcError::InvalidArg(
                "PIPViewController identifier must not be empty".to_string(),
            ));
        }
        if !self.player_controller.playback_rate.is_finite()
            || self.player_controller.playback_rate < 0.0
        {
            return Err(VlcError::InvalidArg(
                "VLCPlayerController playback_rate must be finite and non-negative".to_string(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn test_init_with_pip_and_player_controller() {
        let pip = PipViewController::new("main-pip");
        let player = VlcPlayerController::new(vlc_tick_from_sec(5), vlc_tick_from_sec(120));

        let controller = PipVoutViewController::init_with_pip_view_controller(pip, player);

        assert_eq!(controller.pip_view_controller().identifier, "main-pip");
        assert_eq!(controller.player_controller().time, vlc_tick_from_sec(5));
        assert_eq!(controller.player_controller().length, vlc_tick_from_sec(120));
        assert!(!controller.has_bounds_change_handler());
        assert_eq!(controller.view_bounds(), ViewRect::ZERO);
        assert_eq!(controller.previous_bounds(), ViewRect::ZERO);
        assert!(controller.validate().is_ok());
    }

    #[test]
    fn test_bounds_change_handler_fires_once_and_clears() {
        let pip = PipViewController::default();
        let player = VlcPlayerController::default();
        let mut controller = PipVoutViewController::init_with_pip_view_controller(pip, player);

        let calls = Arc::new(AtomicUsize::new(0));
        let calls_clone = Arc::clone(&calls);
        controller.set_bounds_change_handler(move || {
            calls_clone.fetch_add(1, Ordering::SeqCst);
        });
        assert!(controller.has_bounds_change_handler());

        let rect = ViewRect::new(0.0, 0.0, 640.0, 360.0);
        assert!(controller.notify_bounds_layout(rect));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert!(!controller.has_bounds_change_handler());
        assert_eq!(controller.previous_bounds(), rect);

        // Repeating the same bounds does not fire even if a new handler is set.
        let calls_clone2 = Arc::clone(&calls);
        controller.set_bounds_change_handler(move || {
            calls_clone2.fetch_add(1, Ordering::SeqCst);
        });
        assert!(!controller.notify_bounds_layout(rect));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert!(controller.has_bounds_change_handler());
    }

    #[test]
    fn test_empty_bounds_ignored_and_reset_view_allows_refire() {
        let mut controller = PipVoutViewController::init_with_pip_view_controller(
            PipViewController::default(),
            VlcPlayerController::default(),
        );
        let calls = Arc::new(AtomicUsize::new(0));
        let calls_clone = Arc::clone(&calls);
        controller.set_bounds_change_handler(move || {
            calls_clone.fetch_add(1, Ordering::SeqCst);
        });

        assert!(!controller.notify_bounds_layout(ViewRect::ZERO));
        assert!(!controller.notify_bounds_layout(ViewRect::new(0.0, 0.0, 0.0, 100.0)));
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        assert!(controller.has_bounds_change_handler());

        let rect = ViewRect::new(0.0, 0.0, 320.0, 180.0);
        assert!(controller.notify_bounds_layout(rect));
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        controller.reset_view();
        assert_eq!(controller.previous_bounds(), ViewRect::ZERO);

        let calls_clone2 = Arc::clone(&calls);
        controller.set_bounds_change_handler(move || {
            calls_clone2.fetch_add(1, Ordering::SeqCst);
        });
        assert!(controller.notify_bounds_layout(rect));
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn test_clear_take_and_validate() {
        let mut controller = PipVoutViewController::init_with_pip_view_controller(
            PipViewController::new(""),
            VlcPlayerController::default(),
        );
        assert!(matches!(controller.validate(), Err(VlcError::InvalidArg(_))));

        controller.pip_view_controller_mut().identifier = String::from("pip");
        controller.player_controller_mut().playback_rate = -1.0;
        assert!(matches!(controller.validate(), Err(VlcError::InvalidArg(_))));

        controller.player_controller_mut().playback_rate = 1.5;
        assert!(controller.validate().is_ok());

        controller.set_bounds_change_handler(|| {});
        assert!(controller.take_bounds_change_handler().is_some());
        assert!(!controller.has_bounds_change_handler());

        controller.set_bounds_change_handler(|| {});
        controller.clear_bounds_change_handler();
        assert!(!controller.has_bounds_change_handler());
    }
}
