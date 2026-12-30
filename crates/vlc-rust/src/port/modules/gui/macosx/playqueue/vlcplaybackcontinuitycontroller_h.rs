//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/playqueue/VLCPlaybackContinuityController.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/playqueue/VLCPlaybackContinuityController.h`
//! - Copyright (C) 2015-2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, David Fuhrmann
//! - License: GPL-2.0-or-later (upstream VLC project: LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! In the upstream macOS interface module, `VLCPlaybackContinuityController.h`
//! declares the Objective-C `@interface VLCPlaybackContinuityController : NSObject`
//! with no public properties or methods in the header; all playback-position
//! persistence and notification handling live privately in the `.m` module.

#[allow(unused_imports)]
use crate::prelude::*;

/// Pure-Rust representation of `VLCPlaybackContinuityController` (`NSObject`
/// subclass) declared in `modules/gui/macosx/playqueue/VLCPlaybackContinuityController.h`.
///
/// Because the upstream header exposes no public fields or selectors beyond
/// `NSObject` lifecycle (`alloc` / `init` / `dealloc`), this type models the
/// controller's initialization lifecycle cleanly in safe Rust.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlaybackContinuityController {
    initialized: bool,
}

/// Upstream Objective-C symbol alias for [`VlcPlaybackContinuityController`].
#[allow(non_camel_case_types)]
pub type VLCPlaybackContinuityController = VlcPlaybackContinuityController;

impl VlcPlaybackContinuityController {
    /// Creates and initializes a new controller instance, mirroring
    /// `[[VLCPlaybackContinuityController alloc] init]`.
    pub const fn new() -> Self {
        Self { initialized: true }
    }

    /// Returns `true` while the controller instance is initialized.
    pub const fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Tears down the controller state, mirroring Objective-C `dealloc`.
    pub fn deinit(&mut self) {
        self.initialized = false;
    }
}

impl Default for VlcPlaybackContinuityController {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for VlcPlaybackContinuityController {
    fn drop(&mut self) {
        self.deinit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_initializes_controller() {
        let controller = VlcPlaybackContinuityController::new();
        assert!(controller.is_initialized());
    }

    #[test]
    fn default_matches_new_and_upstream_alias() {
        let by_default = VLCPlaybackContinuityController::default();
        let by_new = VlcPlaybackContinuityController::new();
        assert_eq!(by_default, by_new);
        assert!(by_default.is_initialized());
    }

    #[test]
    fn deinit_clears_initialized_state() {
        let mut controller = VlcPlaybackContinuityController::new();
        assert!(controller.is_initialized());
        controller.deinit();
        assert!(!controller.is_initialized());
    }
}
