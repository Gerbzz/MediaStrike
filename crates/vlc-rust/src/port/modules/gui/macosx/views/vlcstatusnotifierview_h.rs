//! Pure-Rust port of `modules/gui/macosx/views/VLCStatusNotifierView.h` from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/views/VLCStatusNotifierView.h`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later

use std::fmt;

use crate::prelude::{VlcError, VlcResult};

/// Notification name posted when the status notifier view becomes active.
pub const VLC_STATUS_NOTIFIER_VIEW_ACTIVATED: &str = "VLCStatusNotifierViewActivated";

/// Notification name posted when the status notifier view becomes inactive.
pub const VLC_STATUS_NOTIFIER_VIEW_DEACTIVATED: &str = "VLCStatusNotifierViewDeactivated";

/// Typed notification events emitted by [`VLCStatusNotifierView`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum StatusNotifierNotification {
    /// Corresponds to [`VLC_STATUS_NOTIFIER_VIEW_ACTIVATED`].
    Activated,
    /// Corresponds to [`VLC_STATUS_NOTIFIER_VIEW_DEACTIVATED`].
    Deactivated,
}

impl StatusNotifierNotification {
    /// Returns the upstream `NSNotificationName` string constant for this event.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Activated => VLC_STATUS_NOTIFIER_VIEW_ACTIVATED,
            Self::Deactivated => VLC_STATUS_NOTIFIER_VIEW_DEACTIVATED,
        }
    }

    /// Parses an upstream notification name string into a [`StatusNotifierNotification`].
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            VLC_STATUS_NOTIFIER_VIEW_ACTIVATED => Some(Self::Activated),
            VLC_STATUS_NOTIFIER_VIEW_DEACTIVATED => Some(Self::Deactivated),
            _ => None,
        }
    }
}

impl fmt::Display for StatusNotifierNotification {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl TryFrom<&str> for StatusNotifierNotification {
    type Error = VlcError;

    fn try_from(value: &str) -> VlcResult<Self> {
        Self::from_name(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown status notifier notification: {value}"))
        })
    }
}

/// Pure-Rust representation of an `NSProgressIndicator` outlet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressIndicator {
    pub hidden: bool,
    pub animating: bool,
}

impl Default for ProgressIndicator {
    fn default() -> Self {
        Self {
            hidden: true,
            animating: false,
        }
    }
}

impl ProgressIndicator {
    /// Starts the progress indicator animation.
    pub fn start_animation(&mut self) {
        self.animating = true;
    }

    /// Stops the progress indicator animation.
    pub fn stop_animation(&mut self) {
        self.animating = false;
    }
}

/// Pure-Rust representation of an `NSTextField` label outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextField {
    pub string_value: String,
    pub hidden: bool,
}

impl TextField {
    /// Updates the displayed text value (`stringValue`).
    pub fn set_string_value(&mut self, value: impl Into<String>) {
        self.string_value = value.into();
    }
}

/// Pure-Rust representation of an `NSImageView` outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ImageView {
    pub hidden: bool,
}

/// Pure-Rust interface contract for `VLCStatusNotifierView` (`NSVisualEffectView` subclass).
///
/// Mirrors the `@property (readwrite, weak) IBOutlet` bindings declared in
/// `VLCStatusNotifierView.h` along with base view visibility/alpha state.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCStatusNotifierView {
    pub progress_indicator: ProgressIndicator,
    pub label: TextField,
    pub info_image_view: ImageView,
    pub hidden: bool,
    pub alpha_value: f64,
}

impl Default for VLCStatusNotifierView {
    fn default() -> Self {
        Self {
            progress_indicator: ProgressIndicator::default(),
            label: TextField::default(),
            info_image_view: ImageView::default(),
            hidden: true,
            alpha_value: 0.0,
        }
    }
}

impl VLCStatusNotifierView {
    /// Creates a new [`VLCStatusNotifierView`] initialized to its default hidden state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a shared reference to the `progressIndicator` outlet.
    pub fn progress_indicator(&self) -> &ProgressIndicator {
        &self.progress_indicator
    }

    /// Returns a mutable reference to the `progressIndicator` outlet.
    pub fn progress_indicator_mut(&mut self) -> &mut ProgressIndicator {
        &mut self.progress_indicator
    }

    /// Replaces the `progressIndicator` outlet.
    pub fn set_progress_indicator(&mut self, progress_indicator: ProgressIndicator) {
        self.progress_indicator = progress_indicator;
    }

    /// Returns a shared reference to the `label` outlet.
    pub fn label(&self) -> &TextField {
        &self.label
    }

    /// Returns a mutable reference to the `label` outlet.
    pub fn label_mut(&mut self) -> &mut TextField {
        &mut self.label
    }

    /// Replaces the `label` outlet.
    pub fn set_label(&mut self, label: TextField) {
        self.label = label;
    }

    /// Returns a shared reference to the `infoImageView` outlet.
    pub fn info_image_view(&self) -> &ImageView {
        &self.info_image_view
    }

    /// Returns a mutable reference to the `infoImageView` outlet.
    pub fn info_image_view_mut(&mut self) -> &mut ImageView {
        &mut self.info_image_view
    }

    /// Replaces the `infoImageView` outlet.
    pub fn set_info_image_view(&mut self, info_image_view: ImageView) {
        self.info_image_view = info_image_view;
    }

    /// Validates and updates the view's `alphaValue` in `[0.0, 1.0]`.
    pub fn set_alpha_value(&mut self, alpha: f64) -> VlcResult<()> {
        if !alpha.is_finite() || !(0.0..=1.0).contains(&alpha) {
            return Err(VlcError::InvalidArg(format!(
                "alpha_value must be finite and within [0.0, 1.0], got {alpha}"
            )));
        }
        self.alpha_value = alpha;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notification_constants_and_roundtrip() {
        assert_eq!(
            VLC_STATUS_NOTIFIER_VIEW_ACTIVATED,
            "VLCStatusNotifierViewActivated"
        );
        assert_eq!(
            VLC_STATUS_NOTIFIER_VIEW_DEACTIVATED,
            "VLCStatusNotifierViewDeactivated"
        );

        assert_eq!(
            StatusNotifierNotification::try_from(VLC_STATUS_NOTIFIER_VIEW_ACTIVATED),
            Ok(StatusNotifierNotification::Activated)
        );
        assert_eq!(
            StatusNotifierNotification::try_from(VLC_STATUS_NOTIFIER_VIEW_DEACTIVATED),
            Ok(StatusNotifierNotification::Deactivated)
        );
        assert_eq!(
            StatusNotifierNotification::Activated.to_string(),
            VLC_STATUS_NOTIFIER_VIEW_ACTIVATED
        );
        assert!(StatusNotifierNotification::try_from("UnknownNotification").is_err());
    }

    #[test]
    fn default_view_and_outlet_mutations() {
        let mut view = VLCStatusNotifierView::new();
        assert!(view.hidden);
        assert_eq!(view.alpha_value, 0.0);
        assert!(view.progress_indicator().hidden);
        assert!(!view.progress_indicator().animating);
        assert!(!view.info_image_view().hidden);
        assert!(view.label().string_value.is_empty());

        view.progress_indicator_mut().hidden = false;
        view.progress_indicator_mut().start_animation();
        view.info_image_view_mut().hidden = true;
        view.label_mut().set_string_value("Discovering media");

        assert!(!view.progress_indicator().hidden);
        assert!(view.progress_indicator().animating);
        assert!(view.info_image_view().hidden);
        assert_eq!(view.label().string_value, "Discovering media");

        view.progress_indicator_mut().stop_animation();
        assert!(!view.progress_indicator().animating);
    }

    #[test]
    fn alpha_value_validation() {
        let mut view = VLCStatusNotifierView::new();
        assert!(view.set_alpha_value(0.75).is_ok());
        assert_eq!(view.alpha_value, 0.75);

        assert!(matches!(
            view.set_alpha_value(-0.1),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            view.set_alpha_value(1.1),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            view.set_alpha_value(f64::NAN),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(view.alpha_value, 0.75);
    }
}
