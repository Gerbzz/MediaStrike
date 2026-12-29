//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/logic/IDownloadRateObserver.h`.
//!
//! Upstream provenance:
//! - File: `modules/demux/adaptive/logic/IDownloadRateObserver.h`
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;

use crate::prelude::*;

/// Self-contained representation of upstream `adaptive::ID` (`modules/demux/adaptive/ID.hpp`),
/// identifying an adaptive stream, adaptation set, or representation.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct AdaptiveId(String);

/// Alias matching the C++ identifier spelling.
pub type Id = AdaptiveId;

impl AdaptiveId {
    /// Creates an identifier from a string slice or owned string.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Creates a numeric identifier matching `adaptive::ID(uint64_t)`.
    pub fn from_u64(value: u64) -> Self {
        Self(value.to_string())
    }

    /// Returns the string representation (`adaptive::ID::str()`).
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns `true` when the identifier is non-empty (`adaptive::ID::isValid()`).
    pub fn is_valid(&self) -> bool {
        !self.0.is_empty()
    }
}

impl From<&str> for AdaptiveId {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl From<String> for AdaptiveId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl From<u64> for AdaptiveId {
    fn from(value: u64) -> Self {
        Self::from_u64(value)
    }
}

impl fmt::Display for AdaptiveId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Snapshot of a single download-rate notification passed to [`IDownloadRateObserver`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadRateSample {
    pub id: AdaptiveId,
    pub size_bytes: usize,
    pub download_duration: VlcTick,
    pub media_duration: VlcTick,
}

impl DownloadRateSample {
    /// Computes the instantaneous bitrate in bits per second (`CLOCK_FREQ * size * 8 / time`),
    /// returning `None` if `download_duration <= 0` or on overflow.
    pub fn bitrate_bps(&self) -> Option<u64> {
        if self.download_duration <= 0 {
            return None;
        }
        let bits = (self.size_bytes as u128)
            .checked_mul(8)?
            .checked_mul(CLOCK_FREQ as u128)?;
        let bps = bits / (self.download_duration as u128);
        u64::try_from(bps).ok()
    }
}

/// Pure-Rust trait port of `adaptive::IDownloadRateObserver`.
///
/// Upstream C++ declaration:
/// ```cpp
/// class IDownloadRateObserver
/// {
///     PREREQ_INTERFACE(IDownloadRateObserver);
///     public:
///         virtual void updateDownloadRate(const ID &, size_t,
///                                         vlc_tick_t, vlc_tick_t) = 0;
/// };
/// ```
pub trait IDownloadRateObserver {
    /// Notifies the observer of a completed or partial segment download.
    ///
    /// - `id`: adaptive stream/source identifier (`const ID &`)
    /// - `size`: number of bytes downloaded (`size_t`)
    /// - `download_duration`: elapsed download duration in VLC ticks (`vlc_tick_t`)
    /// - `media_duration`: corresponding media/chunk duration in VLC ticks (`vlc_tick_t`)
    fn update_download_rate(
        &mut self,
        id: &AdaptiveId,
        size: usize,
        download_duration: VlcTick,
        media_duration: VlcTick,
    );
}

impl<T: IDownloadRateObserver + ?Sized> IDownloadRateObserver for Box<T> {
    fn update_download_rate(
        &mut self,
        id: &AdaptiveId,
        size: usize,
        download_duration: VlcTick,
        media_duration: VlcTick,
    ) {
        (**self).update_download_rate(id, size, download_duration, media_duration);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct RecordingObserver {
        samples: Vec<DownloadRateSample>,
    }

    impl IDownloadRateObserver for RecordingObserver {
        fn update_download_rate(
            &mut self,
            id: &AdaptiveId,
            size: usize,
            download_duration: VlcTick,
            media_duration: VlcTick,
        ) {
            self.samples.push(DownloadRateSample {
                id: id.clone(),
                size_bytes: size,
                download_duration,
                media_duration,
            });
        }
    }

    #[test]
    fn adaptive_id_validity_and_formatting() {
        let empty = AdaptiveId::default();
        assert!(!empty.is_valid());
        assert_eq!(empty.as_str(), "");

        let numeric = AdaptiveId::from_u64(42);
        assert!(numeric.is_valid());
        assert_eq!(numeric.to_string(), "42");

        let named = AdaptiveId::from("video-1080p");
        assert!(named.is_valid());
        assert_eq!(named.as_str(), "video-1080p");
        assert!(numeric < named);
    }

    #[test]
    fn observer_trait_records_samples_and_boxed_dispatch() {
        let mut observer: Box<dyn IDownloadRateObserver> = Box::new(RecordingObserver::default());
        let id = AdaptiveId::new("rep-0");
        let dl_time = vlc_tick_from_ms(250);
        let media_time = vlc_tick_from_sec(2);

        observer.update_download_rate(&id, 125_000, dl_time, media_time);

        let mut concrete = RecordingObserver::default();
        concrete.update_download_rate(&id, 125_000, dl_time, media_time);
        assert_eq!(concrete.samples.len(), 1);
        assert_eq!(concrete.samples[0].id, id);
        assert_eq!(concrete.samples[0].size_bytes, 125_000);
        assert_eq!(concrete.samples[0].download_duration, vlc_tick_from_ms(250));
        assert_eq!(concrete.samples[0].media_duration, vlc_tick_from_sec(2));
    }

    #[test]
    fn sample_bitrate_calculation_and_invalid_duration_guard() {
        let valid = DownloadRateSample {
            id: AdaptiveId::from_u64(1),
            size_bytes: 125_000,
            download_duration: vlc_tick_from_ms(250),
            media_duration: vlc_tick_from_sec(2),
        };
        assert_eq!(valid.bitrate_bps(), Some(4_000_000));

        let zero_dur = DownloadRateSample {
            id: AdaptiveId::from_u64(1),
            size_bytes: 125_000,
            download_duration: VLC_TICK_INVALID,
            media_duration: vlc_tick_from_sec(2),
        };
        assert_eq!(zero_dur.bitrate_bps(), None);

        let neg_dur = DownloadRateSample {
            id: AdaptiveId::from_u64(1),
            size_bytes: 125_000,
            download_duration: -100,
            media_duration: vlc_tick_from_sec(2),
        };
        assert_eq!(neg_dur.bitrate_bps(), None);
    }
}
