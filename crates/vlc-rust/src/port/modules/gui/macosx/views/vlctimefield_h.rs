//! Pure-Rust port of `videolan/vlc` header `modules/gui/macosx/views/VLCTimeField.h`.
//!
//! Upstream file: `modules/gui/macosx/views/VLCTimeField.h`
//! Copyright (C) 2003-2017 VLC authors and VideoLAN
//! Authors: Jon Lech Johansen, Felix Paul Kühne, Marvin Scholz, Serhii Bykov
//!
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later),
//! consistent with upstream `videolan/vlc` (`VLCTimeField.h`) and VideoLAN licensing
//! (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::collections::HashMap;

use crate::prelude::*;

/// Preference key / display mode constant corresponding to `VLCTimeFieldDisplayTimeAsElapsed`.
pub const VLC_TIME_FIELD_DISPLAY_TIME_AS_ELAPSED: &str = "DisplayTimeAsTimeElapsed";

/// Preference key / display mode constant corresponding to `VLCTimeFieldDisplayTimeAsRemaining`.
pub const VLC_TIME_FIELD_DISPLAY_TIME_AS_REMAINING: &str = "DisplayTimeAsTimeRemaining";

/// Exact upstream symbol alias for `VLCTimeFieldDisplayTimeAsElapsed`.
#[allow(non_upper_case_globals)]
pub const VLCTimeFieldDisplayTimeAsElapsed: &str = VLC_TIME_FIELD_DISPLAY_TIME_AS_ELAPSED;

/// Exact upstream symbol alias for `VLCTimeFieldDisplayTimeAsRemaining`.
#[allow(non_upper_case_globals)]
pub const VLCTimeFieldDisplayTimeAsRemaining: &str = VLC_TIME_FIELD_DISPLAY_TIME_AS_REMAINING;

/// Display mode for a playback time field.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TimeDisplayMode {
    /// Show elapsed playback time (`VLCTimeFieldDisplayTimeAsElapsed`).
    #[default]
    Elapsed,
    /// Show remaining playback time (`VLCTimeFieldDisplayTimeAsRemaining`).
    Remaining,
}

impl TimeDisplayMode {
    /// Returns the upstream preference identifier string associated with this mode.
    pub const fn as_preference_key(self) -> &'static str {
        match self {
            Self::Elapsed => VLC_TIME_FIELD_DISPLAY_TIME_AS_ELAPSED,
            Self::Remaining => VLC_TIME_FIELD_DISPLAY_TIME_AS_REMAINING,
        }
    }

    /// Parses a preference key string into a [`TimeDisplayMode`].
    pub fn from_preference_key(key: &str) -> Option<Self> {
        match key {
            VLC_TIME_FIELD_DISPLAY_TIME_AS_ELAPSED => Some(Self::Elapsed),
            VLC_TIME_FIELD_DISPLAY_TIME_AS_REMAINING => Some(Self::Remaining),
            _ => None,
        }
    }

    /// Returns `true` when displaying remaining time.
    pub const fn is_remaining(self) -> bool {
        matches!(self, Self::Remaining)
    }
}

/// Pure-Rust interface contract mirroring `@interface VLCTimeField : NSButton`.
pub trait TimeFieldInterface {
    /// Returns the preferences identifier used to persist `is_time_remaining`.
    fn preferences_identifier(&self) -> Option<&str>;

    /// Sets the preferences identifier (`setPreferencesIdentifier:`).
    fn set_preferences_identifier(&mut self, identifier: Option<String>);

    /// Returns whether the field is currently displaying remaining time (`isTimeRemaining`).
    fn is_time_remaining(&self) -> bool;

    /// Sets whether the field displays remaining time (`setIsTimeRemaining:`).
    fn set_is_time_remaining(&mut self, is_time_remaining: bool);

    /// Updates both elapsed and remaining time strings (`setTime:withRemainingTime:`).
    fn set_time_with_remaining_time(&mut self, time: Option<&str>, remaining_time: Option<&str>);

    /// Returns the currently displayed title string based on the active display mode.
    fn displayed_title(&self) -> &str;
}

/// Exact upstream type alias for [`VlcTimeField`].
#[allow(non_camel_case_types)]
pub type VLCTimeField = VlcTimeField;

/// Pure-Rust state model for `VLCTimeField` (`modules/gui/macosx/views/VLCTimeField.h`).
///
/// Tracks the `preferencesIdentifier`, `isTimeRemaining` flag, and cached
/// elapsed / remaining playback time strings, updating the displayed title
/// whenever the mode or time values change.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcTimeField {
    preferences_identifier: Option<String>,
    is_time_remaining: bool,
    elapsed_time: String,
    remaining_time: String,
    title: String,
    preferences_store: HashMap<String, bool>,
}

impl VlcTimeField {
    /// Creates a new `VlcTimeField` defaulting to elapsed-time display (`is_time_remaining = false`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a new `VlcTimeField` bound to a preferences identifier.
    pub fn with_preferences_identifier(identifier: impl Into<String>) -> Self {
        let mut field = Self::new();
        field.set_preferences_identifier(Some(identifier.into()));
        field
    }

    /// Returns the preferences identifier (`@property preferencesIdentifier`).
    pub fn preferences_identifier(&self) -> Option<&str> {
        self.preferences_identifier.as_deref()
    }

    /// Sets the preferences identifier (`@property preferencesIdentifier`) and
    /// synchronizes `is_time_remaining` from the stored preference if present.
    pub fn set_preferences_identifier(&mut self, identifier: Option<String>) {
        self.preferences_identifier = identifier;
        if let Some(ref key) = self.preferences_identifier {
            self.is_time_remaining = self.preferences_store.get(key).copied().unwrap_or(false);
        }
        self.update_displayed_title();
    }

    /// Returns `true` when displaying remaining time (`@property isTimeRemaining`).
    pub fn is_time_remaining(&self) -> bool {
        if let Some(ref key) = self.preferences_identifier {
            self.preferences_store
                .get(key)
                .copied()
                .unwrap_or(self.is_time_remaining)
        } else {
            self.is_time_remaining
        }
    }

    /// Sets whether remaining time is displayed (`@property isTimeRemaining`),
    /// persisting to the local preferences map when `preferences_identifier` is set.
    pub fn set_is_time_remaining(&mut self, is_time_remaining: bool) {
        self.is_time_remaining = is_time_remaining;
        if let Some(ref key) = self.preferences_identifier {
            self.preferences_store.insert(key.clone(), is_time_remaining);
        }
        self.update_displayed_title();
    }

    /// Toggles between elapsed and remaining display modes (single-click behavior)
    /// and returns the new `is_time_remaining` state.
    pub fn toggle_time_display(&mut self) -> bool {
        let next = !self.is_time_remaining();
        self.set_is_time_remaining(next);
        next
    }

    /// Sets the elapsed and remaining time strings (`- (void)setTime:(NSString *)time withRemainingTime:(NSString *)remainingTime`).
    pub fn set_time_with_remaining_time(
        &mut self,
        time: Option<&str>,
        remaining_time: Option<&str>,
    ) {
        self.elapsed_time = time.unwrap_or_default().to_owned();
        self.remaining_time = remaining_time.unwrap_or_default().to_owned();
        self.update_displayed_title();
    }

    /// Formats `elapsed` and `duration` [`VlcTick`] values into elapsed and remaining
    /// strings and updates the field.
    pub fn set_time_from_ticks(&mut self, elapsed: VlcTick, duration: VlcTick) -> VlcResult<()> {
        if elapsed <= VLC_TICK_INVALID || duration < VLC_TICK_INVALID {
            return Err(VlcError::InvalidArg(
                "elapsed tick must be valid and duration must be non-negative".to_owned(),
            ));
        }

        let elapsed_secs = sec_from_vlc_tick(elapsed.saturating_sub(VLC_TICK_0)).max(0);
        let elapsed_str = format_hms(elapsed_secs);

        let remaining_str = if duration > VLC_TICK_INVALID {
            let duration_secs = sec_from_vlc_tick(duration.saturating_sub(VLC_TICK_0)).max(0);
            let rem_secs = duration_secs.saturating_sub(elapsed_secs);
            format!("-{}", format_hms(rem_secs))
        } else {
            String::new()
        };

        self.set_time_with_remaining_time(Some(&elapsed_str), Some(&remaining_str));
        Ok(())
    }

    /// Returns the currently displayed title string.
    pub fn displayed_title(&self) -> &str {
        &self.title
    }

    /// Returns the cached elapsed time string.
    pub fn elapsed_time(&self) -> &str {
        &self.elapsed_time
    }

    /// Returns the cached remaining time string.
    pub fn remaining_time(&self) -> &str {
        &self.remaining_time
    }

    /// Returns the active [`TimeDisplayMode`].
    pub fn display_mode(&self) -> TimeDisplayMode {
        if self.is_time_remaining() {
            TimeDisplayMode::Remaining
        } else {
            TimeDisplayMode::Elapsed
        }
    }

    /// Reads a stored boolean preference for a given identifier, if set.
    pub fn stored_preference(&self, identifier: &str) -> Option<bool> {
        self.preferences_store.get(identifier).copied()
    }

    fn update_displayed_title(&mut self) {
        self.title = if self.is_time_remaining() {
            self.remaining_time.clone()
        } else {
            self.elapsed_time.clone()
        };
    }
}

impl TimeFieldInterface for VlcTimeField {
    fn preferences_identifier(&self) -> Option<&str> {
        self.preferences_identifier()
    }

    fn set_preferences_identifier(&mut self, identifier: Option<String>) {
        self.set_preferences_identifier(identifier);
    }

    fn is_time_remaining(&self) -> bool {
        self.is_time_remaining()
    }

    fn set_is_time_remaining(&mut self, is_time_remaining: bool) {
        self.set_is_time_remaining(is_time_remaining);
    }

    fn set_time_with_remaining_time(&mut self, time: Option<&str>, remaining_time: Option<&str>) {
        self.set_time_with_remaining_time(time, remaining_time);
    }

    fn displayed_title(&self) -> &str {
        self.displayed_title()
    }
}

fn format_hms(total_seconds: i64) -> String {
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;
    if hours > 0 {
        format!("{hours:02}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_display_mode_roundtrip() {
        assert_eq!(
            VLC_TIME_FIELD_DISPLAY_TIME_AS_ELAPSED,
            "DisplayTimeAsTimeElapsed"
        );
        assert_eq!(
            VLC_TIME_FIELD_DISPLAY_TIME_AS_REMAINING,
            "DisplayTimeAsTimeRemaining"
        );
        assert_eq!(
            VLCTimeFieldDisplayTimeAsElapsed,
            VLC_TIME_FIELD_DISPLAY_TIME_AS_ELAPSED
        );
        assert_eq!(
            VLCTimeFieldDisplayTimeAsRemaining,
            VLC_TIME_FIELD_DISPLAY_TIME_AS_REMAINING
        );
        assert_eq!(
            TimeDisplayMode::from_preference_key(VLCTimeFieldDisplayTimeAsElapsed),
            Some(TimeDisplayMode::Elapsed)
        );
        assert_eq!(
            TimeDisplayMode::from_preference_key(VLCTimeFieldDisplayTimeAsRemaining),
            Some(TimeDisplayMode::Remaining)
        );
        assert_eq!(TimeDisplayMode::from_preference_key("Unknown"), None);
    }

    #[test]
    fn set_time_and_toggle_display_mode() {
        let mut field = VLCTimeField::new();
        assert!(!field.is_time_remaining());
        assert_eq!(field.display_mode(), TimeDisplayMode::Elapsed);

        field.set_time_with_remaining_time(Some("01:23"), Some("-04:56"));
        assert_eq!(field.displayed_title(), "01:23");
        assert_eq!(field.elapsed_time(), "01:23");
        assert_eq!(field.remaining_time(), "-04:56");

        assert!(field.toggle_time_display());
        assert!(field.is_time_remaining());
        assert_eq!(field.display_mode(), TimeDisplayMode::Remaining);
        assert_eq!(field.displayed_title(), "-04:56");

        field.set_time_with_remaining_time(None, None);
        assert_eq!(field.displayed_title(), "");
    }

    #[test]
    fn preferences_identifier_persists_remaining_state() {
        let mut field = VlcTimeField::with_preferences_identifier(VLCTimeFieldDisplayTimeAsRemaining);
        assert_eq!(
            field.preferences_identifier(),
            Some(VLCTimeFieldDisplayTimeAsRemaining)
        );
        assert!(!field.is_time_remaining());

        field.set_time_with_remaining_time(Some("00:10"), Some("-00:50"));
        field.set_is_time_remaining(true);
        assert_eq!(
            field.stored_preference(VLCTimeFieldDisplayTimeAsRemaining),
            Some(true)
        );
        assert_eq!(field.displayed_title(), "-00:50");

        field.set_preferences_identifier(Some(VLCTimeFieldDisplayTimeAsElapsed.to_owned()));
        assert!(!field.is_time_remaining());
        assert_eq!(field.displayed_title(), "00:10");

        field.set_preferences_identifier(Some(VLCTimeFieldDisplayTimeAsRemaining.to_owned()));
        assert!(field.is_time_remaining());
        assert_eq!(field.displayed_title(), "-00:50");
    }

    #[test]
    fn set_time_from_ticks_validates_and_formats() {
        let mut field = VlcTimeField::new();
        let err = field
            .set_time_from_ticks(VLC_TICK_INVALID, vlc_tick_from_sec(10))
            .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let elapsed = VLC_TICK_0 + vlc_tick_from_sec(65);
        let duration = VLC_TICK_0 + vlc_tick_from_sec(185);
        field.set_time_from_ticks(elapsed, duration).unwrap();
        assert_eq!(field.elapsed_time(), "01:05");
        assert_eq!(field.remaining_time(), "-02:00");
        assert_eq!(field.displayed_title(), "01:05");

        field.set_is_time_remaining(true);
        assert_eq!(field.displayed_title(), "-02:00");
    }
}
