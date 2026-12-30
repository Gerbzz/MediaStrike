//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/playqueue/VLCPlayerTitle.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/playqueue/VLCPlayerTitle.h`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Models the macOS play queue title header interface (`VLCPlayerTitle`),
//! its forward-declared chapter element (`VLCPlayerChapter`), and the
//! underlying `struct vlc_player_title` / `struct vlc_player_chapter` input
//! descriptors from `<vlc_player.h>` in 100% self-contained safe Rust.

use std::fmt;

use crate::prelude::*;

/// `vlc_player_title.flags`: The title is a menu (`VLC_PLAYER_TITLE_MENU`).
pub const VLC_PLAYER_TITLE_MENU: u32 = 0x01;

/// `vlc_player_title.flags`: The title is interactive (`VLC_PLAYER_TITLE_INTERACTIVE`).
pub const VLC_PLAYER_TITLE_INTERACTIVE: u32 = 0x02;

/// `vlc_player_title.flags`: The title is the main one (`VLC_PLAYER_TITLE_MAIN`).
pub const VLC_PLAYER_TITLE_MAIN: u32 = 0x04;

/// Fallback display string used when a duration is non-positive (`duration <= 0`).
pub const VLC_PLAYER_TITLE_INVALID_DURATION_STR: &str = "--:--";

/// Pure-Rust representation of `struct vlc_player_chapter` from `<vlc_player.h>`.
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
    /// Creates a raw chapter descriptor with the given name and start timestamp.
    pub fn new(name: impl Into<String>, time: VlcTick) -> Self {
        Self {
            name: name.into(),
            time,
        }
    }
}

/// Pure-Rust representation of the forward-declared `@class VLCPlayerChapter`
/// referenced by `VLCPlayerTitle.chapters`.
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
    /// Constructs a chapter wrapper from a `vlc_player_chapter` descriptor and
    /// computed duration (`-initWithChapter:duration:`).
    pub fn init_with_chapter(chapter: &vlc_player_chapter, duration: VlcTick) -> Self {
        Self {
            name: chapter.name.clone(),
            time: chapter.time,
            time_string: format_time_from_ticks(chapter.time),
            duration,
            duration_string: if duration > 0 {
                format_time_from_ticks(duration)
            } else {
                VLC_PLAYER_TITLE_INVALID_DURATION_STR.to_owned()
            },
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

/// Pure-Rust representation of `struct vlc_player_title` from `<vlc_player.h>`,
/// passed into `VLCPlayerTitle::init_with_title`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcPlayerTitleRaw {
    /// Title name (`const char *name`).
    pub name: String,
    /// Length of the title (`vlc_tick_t length`).
    pub length: VlcTick,
    /// Bit flag of [`VLC_PLAYER_TITLE_MENU`], [`VLC_PLAYER_TITLE_INTERACTIVE`],
    /// and [`VLC_PLAYER_TITLE_MAIN`] (`unsigned flags`).
    pub flags: u32,
    /// List of chapters (`size_t chapter_count` + `const struct vlc_player_chapter *chapters`).
    pub chapters: Vec<vlc_player_chapter>,
}

/// Upstream C struct alias for `struct vlc_player_title`.
#[allow(non_camel_case_types)]
pub type vlc_player_title = VlcPlayerTitleRaw;

impl VlcPlayerTitleRaw {
    /// Creates a raw title descriptor with the given metadata and chapters.
    pub fn new(
        name: impl Into<String>,
        length: VlcTick,
        flags: u32,
        chapters: Vec<vlc_player_chapter>,
    ) -> Self {
        Self {
            name: name.into(),
            length,
            flags,
            chapters,
        }
    }

    /// Returns the number of chapters (`chapter_count`).
    pub fn chapter_count(&self) -> usize {
        self.chapters.len()
    }
}

/// Pure-Rust port of `@interface VLCPlayerTitle` from
/// `modules/gui/macosx/playqueue/VLCPlayerTitle.h`.
///
/// All properties exposed in the Objective-C header are read-only once
/// constructed via [`VLCPlayerTitle::init_with_title`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VLCPlayerTitle {
    index: usize,
    name: String,
    length: VlcTick,
    length_string: String,
    flags: usize,
    chapter_count: usize,
    chapters: Vec<VLCPlayerChapter>,
}

/// Idiomatic PascalCase alias for [`VLCPlayerTitle`].
pub type VlcPlayerTitle = VLCPlayerTitle;

impl Default for VLCPlayerTitle {
    fn default() -> Self {
        Self {
            index: 0,
            name: String::new(),
            length: VLC_TICK_INVALID,
            length_string: format_time_from_ticks(VLC_TICK_INVALID),
            flags: 0,
            chapter_count: 0,
            chapters: Vec::new(),
        }
    }
}

impl VLCPlayerTitle {
    /// Initializes a `VLCPlayerTitle` from a `vlc_player_title` descriptor
    /// at `index` (`-initWithTitle:atIndex:`).
    pub fn init_with_title(title: &vlc_player_title, index: usize) -> Self {
        let chapter_count = title.chapters.len();
        let mut chapters = Vec::with_capacity(chapter_count);

        for (i, ch) in title.chapters.iter().enumerate() {
            let next_time = if i + 1 < chapter_count {
                title.chapters[i + 1].time
            } else {
                title.length
            };
            let duration = next_time.saturating_sub(ch.time);
            chapters.push(VLCPlayerChapter::init_with_chapter(ch, duration));
        }

        Self {
            index,
            name: title.name.clone(),
            length: title.length,
            length_string: format_time_from_ticks(title.length),
            flags: title.flags as usize,
            chapter_count,
            chapters,
        }
    }

    /// Alias for [`VLCPlayerTitle::init_with_title`].
    pub fn new(title: &vlc_player_title, index: usize) -> Self {
        Self::init_with_title(title, index)
    }

    /// Title index within the title list (`@property (readonly) size_t index`).
    pub const fn index(&self) -> usize {
        self.index
    }

    /// Title display name (`@property (readonly) NSString *name`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Title duration in VLC ticks (`@property (readonly) vlc_tick_t length`).
    pub const fn length(&self) -> VlcTick {
        self.length
    }

    /// Formatted title length string (`@property (readonly) NSString *lengthString`).
    pub fn length_string(&self) -> &str {
        &self.length_string
    }

    /// Title bit flags (`@property (readonly) NSUInteger flags`).
    pub const fn flags(&self) -> usize {
        self.flags
    }

    /// Number of chapters in this title (`@property (readonly) NSUInteger chapterCount`).
    pub const fn chapter_count(&self) -> usize {
        self.chapter_count
    }

    /// Ordered slice of chapters in this title (`@property (readonly) NSArray<VLCPlayerChapter *> *chapters`).
    pub fn chapters(&self) -> &[VLCPlayerChapter] {
        &self.chapters
    }

    /// Returns `true` if [`VLC_PLAYER_TITLE_MENU`] is set in `flags`.
    pub const fn is_menu(&self) -> bool {
        (self.flags & (VLC_PLAYER_TITLE_MENU as usize)) != 0
    }

    /// Returns `true` if [`VLC_PLAYER_TITLE_INTERACTIVE`] is set in `flags`.
    pub const fn is_interactive(&self) -> bool {
        (self.flags & (VLC_PLAYER_TITLE_INTERACTIVE as usize)) != 0
    }

    /// Returns `true` if [`VLC_PLAYER_TITLE_MAIN`] is set in `flags`.
    pub const fn is_main(&self) -> bool {
        (self.flags & (VLC_PLAYER_TITLE_MAIN as usize)) != 0
    }
}

impl fmt::Display for VLCPlayerTitle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Title #{}: {} ({}, {} chapters)",
            self.index, self.name, self.length_string, self.chapter_count
        )
    }
}

/// Formats a `VlcTick` value matching VLC's `vlc_tick_to_str` and macOS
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
    fn init_with_title_populates_properties_and_chapter_durations() {
        let raw = vlc_player_title::new(
            "Main Feature",
            vlc_tick_from_sec(5430), // 1:30:30
            VLC_PLAYER_TITLE_MAIN,
            vec![
                vlc_player_chapter::new("Intro", vlc_tick_from_sec(0)),
                vlc_player_chapter::new("Act I", vlc_tick_from_sec(125)),
                vlc_player_chapter::new("Credits", vlc_tick_from_sec(5100)),
            ],
        );

        let title = VLCPlayerTitle::init_with_title(&raw, 2);

        assert_eq!(title.index(), 2);
        assert_eq!(title.name(), "Main Feature");
        assert_eq!(title.length(), vlc_tick_from_sec(5430));
        assert_eq!(title.length_string(), "1:30:30");
        assert_eq!(title.flags(), VLC_PLAYER_TITLE_MAIN as usize);
        assert!(title.is_main());
        assert!(!title.is_menu());
        assert!(!title.is_interactive());
        assert_eq!(title.chapter_count(), 3);

        let chapters = title.chapters();
        assert_eq!(chapters[0].name(), "Intro");
        assert_eq!(chapters[0].time(), 0);
        assert_eq!(chapters[0].duration(), vlc_tick_from_sec(125));
        assert_eq!(chapters[0].duration_string(), "02:05");

        assert_eq!(chapters[1].name(), "Act I");
        assert_eq!(chapters[1].duration(), vlc_tick_from_sec(4975));
        assert_eq!(chapters[1].duration_string(), "1:22:55");

        assert_eq!(chapters[2].name(), "Credits");
        assert_eq!(chapters[2].duration(), vlc_tick_from_sec(330));
        assert_eq!(chapters[2].duration_string(), "05:30");
    }

    #[test]
    fn title_flags_helpers_reflect_bitmask_combinations() {
        let raw = vlc_player_title::new(
            "DVD Root Menu",
            vlc_tick_from_sec(30),
            VLC_PLAYER_TITLE_MENU | VLC_PLAYER_TITLE_INTERACTIVE,
            Vec::new(),
        );

        let title = VLCPlayerTitle::new(&raw, 0);

        assert!(title.is_menu());
        assert!(title.is_interactive());
        assert!(!title.is_main());
        assert_eq!(title.chapter_count(), 0);
        assert!(title.chapters().is_empty());
        assert_eq!(title.length_string(), "00:30");
    }

    #[test]
    fn zero_or_reversed_chapter_duration_formats_with_placeholder() {
        let raw = vlc_player_title::new(
            "Short Clip",
            vlc_tick_from_sec(10),
            0,
            vec![
                vlc_player_chapter::new("Zero", vlc_tick_from_sec(10)),
                vlc_player_chapter::new("AtEnd", vlc_tick_from_sec(10)),
                vlc_player_chapter::new("PastEnd", vlc_tick_from_sec(20)),
            ],
        );

        let title = VLCPlayerTitle::init_with_title(&raw, 1);
        assert_eq!(title.chapters()[0].duration(), 0);
        assert_eq!(
            title.chapters()[0].duration_string(),
            VLC_PLAYER_TITLE_INVALID_DURATION_STR
        );
        assert_eq!(title.chapters()[1].duration(), vlc_tick_from_sec(10));
        assert_eq!(title.chapters()[1].duration_string(), "00:10");
        assert_eq!(title.chapters()[2].duration(), -vlc_tick_from_sec(10));
        assert_eq!(
            title.chapters()[2].duration_string(),
            VLC_PLAYER_TITLE_INVALID_DURATION_STR
        );
    }
}
