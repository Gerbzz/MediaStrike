//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/main/VLCMain+Sparkle.h`.
//!
//! Original header:
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne <fkuehne at videolan dot org>
//!            Claudio Cambra <developer at claudiocambra dot com>
//! - License: GPL-2.0-or-later (compatible with VLC-Rust LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! Declares the pure-Rust equivalent of the macOS `VLCMain (Sparkle)` Objective-C
//! category interface (`- (void)setupSparkle;`), modeling conditional Sparkle
//! auto-updater availability (`#ifdef HAVE_SPARKLE`) and controller setup state.

use crate::prelude::*;

/// Name of the Objective-C category declared in `VLCMain+Sparkle.h`.
pub const SPARKLE_CATEGORY_NAME: &str = "Sparkle";

/// Preprocessor guard symbol gating the Sparkle category in upstream VLC.
pub const HAVE_SPARKLE_GUARD: &str = "HAVE_SPARKLE";

/// Compile-time/runtime representation of the `#ifdef HAVE_SPARKLE` guard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SparkleAvailability {
    /// Sparkle auto-updater support is available (`HAVE_SPARKLE` defined).
    #[default]
    Available,
    /// Sparkle auto-updater support is unavailable (`HAVE_SPARKLE` not defined).
    Unavailable,
}

impl SparkleAvailability {
    /// Returns `true` when Sparkle support is available.
    pub const fn is_available(self) -> bool {
        matches!(self, Self::Available)
    }
}

/// Lifecycle state of the `VLCMain (Sparkle)` updater controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SparkleUpdaterStatus {
    /// `setupSparkle` has not been invoked yet.
    #[default]
    Uninitialized,
    /// `setupSparkle` has initialized the updater controller.
    Configured,
    /// `setupSparkle` was requested while Sparkle support is unavailable.
    Disabled,
}

/// Initialization parameters for setting up the Sparkle updater controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SparkleUpdaterConfig {
    /// Whether the updater should start automatically upon initialization.
    pub start_updater: bool,
    /// Whether `VLCMain` acts as the updater delegate.
    pub has_updater_delegate: bool,
    /// Whether a custom user driver delegate is attached (`nil` by default).
    pub has_user_driver_delegate: bool,
}

impl Default for SparkleUpdaterConfig {
    fn default() -> Self {
        Self {
            start_updater: true,
            has_updater_delegate: true,
            has_user_driver_delegate: false,
        }
    }
}

impl SparkleUpdaterConfig {
    /// Creates a new Sparkle updater initialization configuration.
    pub const fn new(
        start_updater: bool,
        has_updater_delegate: bool,
        has_user_driver_delegate: bool,
    ) -> Self {
        Self {
            start_updater,
            has_updater_delegate,
            has_user_driver_delegate,
        }
    }
}

/// Pure-Rust interface corresponding to `@interface VLCMain (Sparkle)`.
///
/// Mirrors the Objective-C category declaration:
/// ```objc
/// @interface VLCMain (Sparkle)
/// - (void)setupSparkle;
/// @end
/// ```
pub trait VlcMainSparkle {
    /// Initializes and configures the Sparkle auto-updater controller.
    ///
    /// Corresponds to `- (void)setupSparkle;`.
    fn setup_sparkle(&mut self);

    /// Returns `true` when the Sparkle updater controller has been configured.
    fn is_sparkle_configured(&self) -> bool;
}

/// Pure-Rust state container backing the `VLCMain (Sparkle)` category interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMainSparkleState {
    availability: SparkleAvailability,
    status: SparkleUpdaterStatus,
    config: SparkleUpdaterConfig,
    setup_calls: usize,
}

impl Default for VlcMainSparkleState {
    fn default() -> Self {
        Self::new(SparkleAvailability::Available)
    }
}

impl VlcMainSparkleState {
    /// Creates a new Sparkle state machine for `VLCMain`.
    pub fn new(availability: SparkleAvailability) -> Self {
        Self::with_config(availability, SparkleUpdaterConfig::default())
    }

    /// Creates a new Sparkle state machine with explicit updater configuration.
    pub fn with_config(availability: SparkleAvailability, config: SparkleUpdaterConfig) -> Self {
        Self {
            availability,
            status: SparkleUpdaterStatus::Uninitialized,
            config,
            setup_calls: 0,
        }
    }

    /// Returns whether Sparkle support is enabled (`HAVE_SPARKLE`).
    pub const fn availability(&self) -> SparkleAvailability {
        self.availability
    }

    /// Returns the current lifecycle status of the Sparkle updater.
    pub const fn status(&self) -> SparkleUpdaterStatus {
        self.status
    }

    /// Returns the configuration used when initializing the updater.
    pub const fn config(&self) -> &SparkleUpdaterConfig {
        &self.config
    }

    /// Returns how many times `setup_sparkle` / `try_setup_sparkle` has been invoked.
    pub const fn setup_calls(&self) -> usize {
        self.setup_calls
    }

    /// Fallible variant of `- (void)setupSparkle;`, returning an error when
    /// Sparkle support is unavailable (`HAVE_SPARKLE` not defined).
    pub fn try_setup_sparkle(&mut self) -> VlcResult<()> {
        self.setup_calls = self.setup_calls.saturating_add(1);
        if !self.availability.is_available() {
            self.status = SparkleUpdaterStatus::Disabled;
            return Err(VlcError::Unsupported(format!(
                "Sparkle updater unavailable ({HAVE_SPARKLE_GUARD} is not enabled)"
            )));
        }
        self.status = SparkleUpdaterStatus::Configured;
        Ok(())
    }

    /// Resets the controller back to `Uninitialized`.
    pub fn reset(&mut self) {
        self.status = SparkleUpdaterStatus::Uninitialized;
        self.setup_calls = 0;
    }
}

impl VlcMainSparkle for VlcMainSparkleState {
    fn setup_sparkle(&mut self) {
        let _ = self.try_setup_sparkle();
    }

    fn is_sparkle_configured(&self) -> bool {
        self.status == SparkleUpdaterStatus::Configured
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_sparkle_configures_updater_when_available() {
        let mut state = VlcMainSparkleState::new(SparkleAvailability::Available);
        assert_eq!(state.status(), SparkleUpdaterStatus::Uninitialized);
        assert!(!state.is_sparkle_configured());
        assert_eq!(state.setup_calls(), 0);

        state.setup_sparkle();

        assert_eq!(state.status(), SparkleUpdaterStatus::Configured);
        assert!(state.is_sparkle_configured());
        assert_eq!(state.setup_calls(), 1);
        assert!(state.config().start_updater);
        assert!(state.config().has_updater_delegate);
        assert!(!state.config().has_user_driver_delegate);
    }

    #[test]
    fn try_setup_sparkle_rejects_when_unavailable() {
        let mut state = VlcMainSparkleState::new(SparkleAvailability::Unavailable);
        let result = state.try_setup_sparkle();

        assert!(matches!(result, Err(VlcError::Unsupported(_))));
        assert_eq!(state.status(), SparkleUpdaterStatus::Disabled);
        assert!(!state.is_sparkle_configured());
        assert_eq!(state.setup_calls(), 1);
    }

    #[test]
    fn setup_sparkle_is_idempotent_and_resettable() {
        let custom_cfg = SparkleUpdaterConfig::new(false, true, true);
        let mut state = VlcMainSparkleState::with_config(SparkleAvailability::Available, custom_cfg);

        assert!(state.try_setup_sparkle().is_ok());
        assert!(state.try_setup_sparkle().is_ok());
        assert_eq!(state.setup_calls(), 2);
        assert_eq!(state.status(), SparkleUpdaterStatus::Configured);
        assert_eq!(*state.config(), custom_cfg);

        state.reset();
        assert_eq!(state.status(), SparkleUpdaterStatus::Uninitialized);
        assert_eq!(state.setup_calls(), 0);
        assert!(!state.is_sparkle_configured());
    }

    #[test]
    fn constants_and_availability_helpers_match_header_contract() {
        assert_eq!(SPARKLE_CATEGORY_NAME, "Sparkle");
        assert_eq!(HAVE_SPARKLE_GUARD, "HAVE_SPARKLE");
        assert!(SparkleAvailability::Available.is_available());
        assert!(!SparkleAvailability::Unavailable.is_available());
    }
}
