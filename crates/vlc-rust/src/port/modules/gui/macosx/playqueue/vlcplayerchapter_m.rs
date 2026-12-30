//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/playqueue/VLCPlayerChapter.m`
//! (with interface declarations from `VLCPlayerChapter.h`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/playqueue/VLCPlayerChapter.m`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later

use std::fmt;

use crate::prelude::*;

/// Display placeholder used when chapter duration is zero or negative (`@"--:--"`).
pub const UNDEFINED_DURATION_STRING: &str = "--:--";

/// Pure-Rust representation of `struct vlc_player_chapter` from `include/vlc_player.h`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcPlayerChapterRaw {
    /// Chapter name (`const char *name`, optional in C if null).
    pub name: Option<String>,
    /// Position of this chapter in VLC ticks (`vlc_tick_t time`).
    pub time: VlcTick,
}

/// Upstream C struct name alias for [`VlcPlayerChapterRaw`].
#[allow(non_camel_case_types)]
pub type vlc_player_chapter = VlcPlayerChapterRaw;

impl VlcPlayerChapterRaw {
    /// Creates a new chapter descriptor with an optional name and timestamp in ticks.
    pub fn new(name: Option<impl Into<String>>, time: VlcTick) -> Self {
        Self {
            name: name.map(Into::into),
            time,
        }
    }
}

/// Converts an optional UTF-8 string into an owned `String`, matching `toNSStr`
/// (`str != NULL ? [NSString stringWithUTF8String:str] : @""`).
pub fn to_ns_str(s: Option<&str>) -> String {
    s.unwrap_or("").to_string()
}

/// Formats a `VlcTick` timestamp as `h:mm:ss` or `mm:ss`, matching VLC's
/// `vlc_tick_to_str` (`src/misc/mtime.c`) and `[NSString stringWithTimeFromTicks:]`.
///
/// Negative tick values are prefixed with `'-'`. Uses `unsigned_abs()` so
/// `i64::MIN` cannot overflow.
pub fn vlc_tick_to_str(ticks: VlcTick) -> String {
    let is_negative = ticks < 0;
    let abs_ticks = ticks.unsigned_abs();
    let total_seconds = abs_ticks / (CLOCK_FREQ as u64);

    let seconds = total_seconds % 60;
    let total_minutes = total_seconds / 60;
    let minutes = total_minutes % 60;
    let hours = total_minutes / 60;

    let sign = if is_negative { "-" } else { "" };
    if hours > 0 {
        format!("{sign}{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{sign}{minutes:02}:{seconds:02}")
    }
}

/// Objective-C helper equivalent of `[NSString stringWithTimeFromTicks:]`.
pub fn string_with_time_from_ticks(ticks: VlcTick) -> String {
    vlc_tick_to_str(ticks)
}

/// Pure-Rust representation of `VLCPlayerChapter` (`VLCPlayerChapter.h` / `VLCPlayerChapter.m`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcPlayerChapter {
    name: String,
    time: VlcTick,
    time_string: String,
    duration: VlcTick,
    duration_string: String,
}

/// Upstream Objective-C class name alias for [`VlcPlayerChapter`].
pub type VLCPlayerChapter = VlcPlayerChapter;

impl VlcPlayerChapter {
    /// Port of `-[VLCPlayerChapter initWithChapter:duration:]`.
    ///
    /// When `chapter` is `Some(p_chapter)`, populates `name`, `time`, `time_string`,
    /// `duration`, and `duration_string` (using `"--:--"` when `duration <= 0`).
    /// When `chapter` is `None` (analogous to `p_chapter == NULL` in Objective-C),
    /// returns the default zero-initialized instance just as `[super init]` does.
    pub fn init_with_chapter(chapter: Option<&VlcPlayerChapterRaw>, duration: VlcTick) -> Self {
        let Some(ch) = chapter else {
            return Self::default();
        };

        let name = to_ns_str(ch.name.as_deref());
        let time = ch.time;
        let time_string = string_with_time_from_ticks(time);
        let duration_string = if duration > 0 {
            string_with_time_from_ticks(duration)
        } else {
            UNDEFINED_DURATION_STRING.to_string()
        };

        Self {
            name,
            time,
            time_string,
            duration,
            duration_string,
        }
    }

    /// Checked variant of [`Self::init_with_chapter`] returning `VlcError::InvalidArg`
    /// when `chapter` is `None`.
    pub fn try_init_with_chapter(
        chapter: Option<&VlcPlayerChapterRaw>,
        duration: VlcTick,
    ) -> VlcResult<Self> {
        let ch = chapter.ok_or_else(|| {
            VlcError::InvalidArg("vlc_player_chapter pointer is null".to_string())
        })?;
        Ok(Self::init_with_chapter(Some(ch), duration))
    }

    /// Constructs a chapter directly from a non-null [`VlcPlayerChapterRaw`] and duration.
    pub fn from_chapter(chapter: &VlcPlayerChapterRaw, duration: VlcTick) -> Self {
        Self::init_with_chapter(Some(chapter), duration)
    }

    /// Convenience constructor from chapter name, start time, and duration in VLC ticks.
    pub fn new(name: impl Into<String>, time: VlcTick, duration: VlcTick) -> Self {
        let raw = VlcPlayerChapterRaw::new(Some(name), time);
        Self::from_chapter(&raw, duration)
    }

    /// Chapter display name (`@property (readonly) NSString *name`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Chapter start position in VLC ticks (`@property (readonly) vlc_tick_t time`).
    pub fn time(&self) -> VlcTick {
        self.time
    }

    /// Formatted start time (`@property (readonly) NSString *timeString`).
    pub fn time_string(&self) -> &str {
        &self.time_string
    }

    /// Chapter duration in VLC ticks (`@property (readonly) vlc_tick_t duration`).
    pub fn duration(&self) -> VlcTick {
        self.duration
    }

    /// Formatted duration (`@property (readonly) NSString *durationString`).
    pub fn duration_string(&self) -> &str {
        &self.duration_string
    }
}

impl fmt::Display for VlcPlayerChapter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} ({} / {})",
            self.name, self.time_string, self.duration_string
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_with_valid_chapter_and_positive_duration() {
        let raw = VlcPlayerChapterRaw::new(Some("Opening Credits"), vlc_tick_from_sec(65));
        let chapter = VlcPlayerChapter::init_with_chapter(Some(&raw), vlc_tick_from_sec(3661));

        assert_eq!(chapter.name(), "Opening Credits");
        assert_eq!(chapter.time(), vlc_tick_from_sec(65));
        assert_eq!(chapter.time_string(), "01:05");
        assert_eq!(chapter.duration(), vlc_tick_from_sec(3661));
        assert_eq!(chapter.duration_string(), "1:01:01");
    }

    #[test]
    fn init_with_non_positive_duration_uses_placeholder() {
        let raw = VlcPlayerChapterRaw::new(Some("Finale"), vlc_tick_from_sec(120));

        let zero_dur = VlcPlayerChapter::from_chapter(&raw, 0);
        assert_eq!(zero_dur.duration(), 0);
        assert_eq!(zero_dur.duration_string(), UNDEFINED_DURATION_STRING);
        assert_eq!(zero_dur.time_string(), "02:00");

        let neg_dur = VlcPlayerChapter::from_chapter(&raw, -vlc_tick_from_sec(5));
        assert_eq!(neg_dur.duration(), -vlc_tick_from_sec(5));
        assert_eq!(neg_dur.duration_string(), "--:--");
    }

    #[test]
    fn init_with_null_chapter_matches_objc_super_init_and_checked_error() {
        let empty = VlcPlayerChapter::init_with_chapter(None, vlc_tick_from_sec(10));
        assert_eq!(empty, VlcPlayerChapter::default());
        assert_eq!(empty.name(), "");
        assert_eq!(empty.time(), 0);
        assert_eq!(empty.time_string(), "");
        assert_eq!(empty.duration(), 0);
        assert_eq!(empty.duration_string(), "");

        let err = VlcPlayerChapter::try_init_with_chapter(None, vlc_tick_from_sec(10))
            .expect_err("null chapter should fail checked init");
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn tick_formatting_covers_bounds_and_negative_values() {
        assert_eq!(vlc_tick_to_str(0), "00:00");
        assert_eq!(vlc_tick_to_str(vlc_tick_from_ms(500)), "00:00");
        assert_eq!(vlc_tick_to_str(vlc_tick_from_sec(59)), "00:59");
        assert_eq!(vlc_tick_to_str(vlc_tick_from_sec(3600)), "1:00:00");
        assert_eq!(vlc_tick_to_str(-vlc_tick_from_sec(65)), "-01:05");
        assert_eq!(vlc_tick_to_str(-vlc_tick_from_ms(500)), "-00:00");

        let min_str = vlc_tick_to_str(i64::MIN);
        assert!(min_str.starts_with('-'));
    }

    #[test]
    fn null_chapter_name_converts_to_empty_and_display_formats() {
        let raw = VlcPlayerChapterRaw::new(None::<String>, vlc_tick_from_sec(30));
        let chapter = VlcPlayerChapter::from_chapter(&raw, vlc_tick_from_sec(90));

        assert_eq!(chapter.name(), "");
        assert_eq!(chapter.time_string(), "00:30");
        assert_eq!(chapter.duration_string(), "01:30");
        assert_eq!(chapter.to_string(), " (00:30 / 01:30)");

        let named = VlcPlayerChapter::new("Scene 2", vlc_tick_from_sec(90), vlc_tick_from_sec(45));
        assert_eq!(named.to_string(), "Scene 2 (01:30 / 00:45)");
    }
}
