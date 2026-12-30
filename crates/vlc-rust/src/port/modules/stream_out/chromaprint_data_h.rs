//! Pure-Rust port of `videolan/vlc` `modules/stream_out/chromaprint_data.h`.
//!
//! Chromaprint's stream-output (`sout`) fingerprint data holder.
//!
//! Upstream provenance:
//! - Original file: `modules/stream_out/chromaprint_data.h`
//! - Copyright (C) 2012 VLC authors and VideoLAN
//! - License: LGPL-2.1-or-later

use crate::prelude::*;

/// Audio fingerprint payload produced by the Chromaprint stream-output module.
///
/// Mirrors C `struct chromaprint_fingerprint_t`:
/// - `fingerprint` (`psz_fingerprint`): Base64-encoded Chromaprint fingerprint string, if generated.
/// - `duration` (`i_duration`): Analyzed audio duration in whole seconds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct ChromaprintFingerprint {
    /// Encoded Chromaprint fingerprint string (`psz_fingerprint`), or `None` when unset.
    pub fingerprint: Option<String>,
    /// Duration of the fingerprinted audio stream in seconds (`i_duration`).
    pub duration: u32,
}

/// Type alias matching upstream `typedef struct chromaprint_fingerprint_t chromaprint_fingerprint_t`.
pub type ChromaprintFingerprintT = ChromaprintFingerprint;

impl ChromaprintFingerprint {
    /// Creates an empty fingerprint holder (`fingerprint: None`, `duration: 0`).
    pub const fn new() -> Self {
        Self {
            fingerprint: None,
            duration: 0,
        }
    }

    /// Creates a fingerprint holder initialized with a fingerprint string and duration in seconds.
    pub fn with_fingerprint(fingerprint: impl Into<String>, duration: u32) -> Self {
        Self {
            fingerprint: Some(fingerprint.into()),
            duration,
        }
    }

    /// Updates the stored fingerprint string and duration in seconds.
    pub fn set(&mut self, fingerprint: impl Into<String>, duration: u32) {
        self.fingerprint = Some(fingerprint.into());
        self.duration = duration;
    }

    /// Clears the stored fingerprint and resets duration to zero.
    pub fn clear(&mut self) {
        self.fingerprint = None;
        self.duration = 0;
    }

    /// Returns `true` if no fingerprint string is present or if it is empty.
    pub fn is_empty(&self) -> bool {
        self.fingerprint.as_deref().map_or(true, str::is_empty)
    }

    /// Returns the fingerprint string slice if set.
    pub fn as_str(&self) -> Option<&str> {
        self.fingerprint.as_deref()
    }

    /// Converts `duration` (in seconds) to a [`VlcTick`] (`vlc_tick_t`).
    pub const fn duration_ticks(&self) -> VlcTick {
        vlc_tick_from_sec(self.duration as i64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_and_new_are_empty() {
        let a = ChromaprintFingerprint::new();
        let b = ChromaprintFingerprint::default();
        assert_eq!(a, b);
        assert_eq!(a.fingerprint, None);
        assert_eq!(a.duration, 0);
        assert!(a.is_empty());
        assert_eq!(a.as_str(), None);
        assert_eq!(a.duration_ticks(), 0);
    }

    #[test]
    fn set_and_clear_fingerprint_state() {
        let mut data: ChromaprintFingerprintT =
            ChromaprintFingerprint::with_fingerprint("AQAA-test-fp", 90);
        assert!(!data.is_empty());
        assert_eq!(data.as_str(), Some("AQAA-test-fp"));
        assert_eq!(data.duration, 90);
        assert_eq!(data.duration_ticks(), 90 * CLOCK_FREQ);

        data.set("AQAA-updated", 120);
        assert_eq!(data.as_str(), Some("AQAA-updated"));
        assert_eq!(data.duration, 120);

        data.clear();
        assert!(data.is_empty());
        assert_eq!(data.as_str(), None);
        assert_eq!(data.duration, 0);
    }

    #[test]
    fn empty_string_is_considered_empty() {
        let data = ChromaprintFingerprint::with_fingerprint("", 15);
        assert!(data.is_empty());
        assert_eq!(data.as_str(), Some(""));
        assert_eq!(data.duration_ticks(), vlc_tick_from_sec(15));
    }
}
