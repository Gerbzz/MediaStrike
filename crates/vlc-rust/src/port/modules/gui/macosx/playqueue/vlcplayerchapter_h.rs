//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/playqueue/VLCPlayerChapter.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/playqueue/VLCPlayerChapter.h`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later
//!
//! Models the macOS play queue chapter header interface (`VLCPlayerChapter`)
//! and its underlying `struct vlc_player_chapter` input descriptor using safe,
//! self-contained Rust types.

use std::fmt;

use crate::prelude::*;

/// Fallback display string used when a chapter's duration is non-positive
/// (`duration <= 0`).
pub const VLC_PLAYER_CHAPTER_INVALID_DURATION_STR: &str = "--:--";

/// Pure-Rust representation of `struct vlc_player_chapter` from
/// `<vlc_player.h>`, passed into `VLCPlayerChapter::init_with_chapter`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcPlayerChapterRaw {
    /// Chapter name (`const char *name`).
    pub name: String,
    /// Position of this chapter within the title (`vlc_tick_t time`).
    pub time: VlcTick,
}

/// Upstream C struct alias for `struct vlc_player_chapter`.
#[allow(non_camel_case_types)]
pub type vlc_player_chapter = VlcPlayerChapterRaw;

impl VlcPlayerChapterRaw {
    /// Creates a chapter descriptor with the given name and start timestamp.
    pub fn new(name: impl Into<String>, time: VlcTick) -> Self {
        Self {
            name: name.into(),
            time,
        }
    }
}

/// Pure-Rust port of `@interface VLCPlayerChapter` from
/// `modules/gui/macosx/playqueue/VLCPlayerChapter.h`.
///
/// All properties exposed in the Objective-C header are read-only once
/// constructed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VLCPlayerChapter {
    name: String,
    time: VlcTick,
    time_string: String,
    duration: VlcTick,
    duration_string: String,
}

/// Idiomatic PascalCase alias for [`VLCPlayerChapter`].
pub type VlcPlayerChapter = VLCPlayerChapter;

impl Default for VLCPlayerChapter {
    fn default() -> Self {
        Self {
            name: String::new(),
            time: VLC_TICK_INVALID,
            time_string: String::new(),
            duration: VLC_TICK_INVALID,
            duration_string: String::new(),
        }
    }
}

impl VLCPlayerChapter {
    /// Initializes a chapter wrapper from a `vlc_player_chapter` descriptor and
    /// computed chapter duration (`-initWithChapter:duration:`).
    pub fn new(chapter: &vlc_player_chapter, duration: VlcTick) -> Self {
        Self {
            name: chapter.name.clone(),
            time: chapter.time,
            time_string: format_time_from_ticks(chapter.time),
            duration,
            duration_string: if duration > 0 {
                format_time_from_ticks(duration)
            } else {
                VLC_PLAYER_CHAPTER_INVALID_DURATION_STR.to_owned()
            },
        }
    }

    /// Initializes a chapter wrapper from an optional `vlc_player_chapter`
    /// pointer equivalent (`-initWithChapter:duration:`), returning a default
    /// unpopulated instance when `chapter` is `None`.
    pub fn init_with_chapter(chapter: Option<&vlc_player_chapter>, duration: VlcTick) -> Self {
        match chapter {
            Some(ch) => Self::new(ch, duration),
            None => Self::default(),
        }
    }

    /// Chapter display name (`@property (readonly) NSString *name`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Chapter start position in VLC ticks (`@property (readonly) vlc_tick_t time`).
    pub const fn time(&self) -> VlcTick {
        self.time
    }

    /// Formatted chapter start time (`@property (readonly) NSString *timeString`).
    pub fn time_string(&self) -> &str {
        &self.time_string
    }

    /// Chapter duration in VLC ticks (`@property (readonly) vlc_tick_t duration`).
    pub const fn duration(&self) -> VlcTick {
        self.duration
    }

    /// Formatted chapter duration, or `"--:--"` when `duration <= 0`
    /// (`@property (readonly) NSString *durationString`).
    pub fn duration_string(&self) -> &str {
        &self.duration_string
    }
}

impl fmt::Display for VLCPlayerChapter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} ({}, duration {})",
            self.name, self.time_string, self.duration_string
        )
    }
}

/// Formats a `VlcTick` duration/timestamp matching VLC's `vlc_tick_to_str` and
/// `[NSString stringWithTimeFromTicks:]` (`MM:SS` or `H:MM:SS`, prefixed with
/// `'-'` for negative ticks).
pub fn format_time_from_ticks(ticks: VlcTick) -> String {
    let total_seconds = ticks.unsigned_abs() / (CLOCK_FREQ as u64);
    let seconds = total_seconds % 60;
    let total_minutes = total_seconds / 60;
    let minutes = total_minutes % 60;
    let hours = total_minutes / 60;

    let body = if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    };

    if ticks < 0 {
        format!("-{body}")
    } else {
        body
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_with_chapter_populates_readonly_properties() {
        let raw = vlc_player_chapter::new("Opening Credits", vlc_tick_from_sec(95));
        let chapter = VLCPlayerChapter::new(&raw, vlc_tick_from_sec(3661));

        assert_eq!(chapter.name(), "Opening Credits");
        assert_eq!(chapter.time(), vlc_tick_from_sec(95));
        assert_eq!(chapter.time_string(), "01:35");
        assert_eq!(chapter.duration(), vlc_tick_from_sec(3661));
        assert_eq!(chapter.duration_string(), "1:01:01");
    }

    #[test]
    fn non_positive_duration_uses_placeholder_string() {
        let raw = vlc_player_chapter::new("Final Chapter", vlc_tick_from_sec(1200));

        let zero_dur = VLCPlayerChapter::init_with_chapter(Some(&raw), 0);
        assert_eq!(zero_dur.duration(), 0);
        assert_eq!(
            zero_dur.duration_string(),
            VLC_PLAYER_CHAPTER_INVALID_DURATION_STR
        );
        assert_eq!(zero_dur.time_string(), "20:00");

        let neg_dur = VLCPlayerChapter::new(&raw, -vlc_tick_from_sec(5));
        assert_eq!(neg_dur.duration_string(), "--:--");
    }

    #[test]
    fn none_chapter_returns_default_empty_instance() {
        let empty = VLCPlayerChapter::init_with_chapter(None, vlc_tick_from_sec(60));
        assert_eq!(empty.name(), "");
        assert_eq!(empty.time(), VLC_TICK_INVALID);
        assert_eq!(empty.time_string(), "");
        assert_eq!(empty.duration(), VLC_TICK_INVALID);
        assert_eq!(empty.duration_string(), "");
    }

    #[test]
    fn format_time_from_ticks_handles_negative_and_zero() {
        assert_eq!(format_time_from_ticks(0), "00:00");
        assert_eq!(format_time_from_ticks(vlc_tick_from_sec(59)), "00:59");
        assert_eq!(format_time_from_ticks(-vlc_tick_from_sec(65)), "-01:05");
        assert_eq!(format_time_from_ticks(-vlc_tick_from_sec(3605)), "-1:00:05");
    }
}
