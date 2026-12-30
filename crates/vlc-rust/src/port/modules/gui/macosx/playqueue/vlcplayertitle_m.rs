//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/playqueue/VLCPlayerTitle.m`
//! (and its companion interface `modules/gui/macosx/playqueue/VLCPlayerTitle.h`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Models a player title (`VlcPlayerTitle`) constructed from an upstream
//! `vlc_player_title` descriptor at a given title index, precomputing its
//! formatted length string and the sequence of `VlcPlayerChapter` entries with
//! per-chapter durations derived from consecutive chapter start times (or the
//! title length for the final chapter).

use crate::prelude::*;

/// `vlc_player_title.flags`: The title is a menu (`VLC_PLAYER_TITLE_MENU`).
pub const VLC_PLAYER_TITLE_MENU: u32 = 0x01;

/// `vlc_player_title.flags`: The title is interactive (`VLC_PLAYER_TITLE_INTERACTIVE`).
pub const VLC_PLAYER_TITLE_INTERACTIVE: u32 = 0x02;

/// `vlc_player_title.flags`: The title is the main one (`VLC_PLAYER_TITLE_MAIN`).
pub const VLC_PLAYER_TITLE_MAIN: u32 = 0x04;

/// Placeholder displayed when a chapter has non-positive duration, matching
/// `VLCPlayerChapter.m`'s `@"--:--"`.
pub const UNKNOWN_DURATION_STR: &str = "--:--";

/// Formats a `VlcTick` duration/timestamp using VLC's `vlc_tick_to_str` rules
/// (`[NSString stringWithTimeFromTicks:]` in `NSString+Helpers.m`).
///
/// Positive/zero values format as `MM:SS` when under one hour and `H:MM:SS`
/// when one hour or longer. Negative values are prefixed with `-`.
pub fn format_time_from_ticks(ticks: VlcTick) -> String {
    if ticks < 0 {
        let abs_secs = ticks.unsigned_abs() / (CLOCK_FREQ as u64);
        return format!("-{}", format_seconds_u64(abs_secs));
    }
    let total_secs = sec_from_vlc_tick(ticks) as u64;
    format_seconds_u64(total_secs)
}

fn format_seconds_u64(total_secs: u64) -> String {
    let seconds = total_secs % 60;
    let total_minutes = total_secs / 60;
    let minutes = total_minutes % 60;
    let hours = total_minutes / 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

/// Input descriptor mirroring `struct vlc_player_chapter` from `vlc_player.h`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcPlayerChapterDesc {
    /// Chapter name (`const char *name`; `None` converts to empty string like `toNSStr(NULL)`).
    pub name: Option<String>,
    /// Start position of this chapter in VLC ticks.
    pub time: VlcTick,
}

impl VlcPlayerChapterDesc {
    /// Creates a new chapter descriptor with the given name and start timestamp.
    pub fn new(name: impl Into<String>, time: VlcTick) -> Self {
        Self {
            name: Some(name.into()),
            time,
        }
    }
}

/// Input descriptor mirroring `struct vlc_player_title` from `vlc_player.h`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcPlayerTitleDesc {
    /// Title name (`const char *name`; `None` converts to empty string like `toNSStr(NULL)`).
    pub name: Option<String>,
    /// Total length of the title in VLC ticks.
    pub length: VlcTick,
    /// Bit flags (`VLC_PLAYER_TITLE_MENU`, `VLC_PLAYER_TITLE_INTERACTIVE`, `VLC_PLAYER_TITLE_MAIN`).
    pub flags: u32,
    /// Ordered chapters belonging to this title.
    pub chapters: Vec<VlcPlayerChapterDesc>,
}

impl VlcPlayerTitleDesc {
    /// Creates a new title descriptor.
    pub fn new(
        name: impl Into<String>,
        length: VlcTick,
        flags: u32,
        chapters: Vec<VlcPlayerChapterDesc>,
    ) -> Self {
        Self {
            name: Some(name.into()),
            length,
            flags,
            chapters,
        }
    }
}

/// Port of `VLCPlayerChapter` as constructed by `VLCPlayerTitle`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlayerChapter {
    pub name: String,
    pub time: VlcTick,
    pub time_string: String,
    pub duration: VlcTick,
    pub duration_string: String,
}

impl VlcPlayerChapter {
    /// Mirrors `-[VLCPlayerChapter initWithChapter:duration:]`.
    pub fn init_with_chapter(chapter: &VlcPlayerChapterDesc, duration: VlcTick) -> Self {
        let name = chapter.name.clone().unwrap_or_default();
        let time = chapter.time;
        let time_string = format_time_from_ticks(time);
        let duration_string = if duration > 0 {
            format_time_from_ticks(duration)
        } else {
            UNKNOWN_DURATION_STR.to_owned()
        };

        Self {
            name,
            time,
            time_string,
            duration,
            duration_string,
        }
    }
}

/// Port of `VLCPlayerTitle` (`modules/gui/macosx/playqueue/VLCPlayerTitle.m`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlayerTitle {
    pub index: usize,
    pub name: String,
    pub length: VlcTick,
    pub length_string: String,
    pub flags: u32,
    pub chapter_count: usize,
    pub chapters: Vec<VlcPlayerChapter>,
}

impl VlcPlayerTitle {
    /// Mirrors `-[VLCPlayerTitle initWithTitle:atIndex:]`.
    ///
    /// Computes each chapter's duration as `next_time - chapter.time`, where
    /// `next_time` is the following chapter's start time or `title.length` for
    /// the last chapter.
    pub fn init_with_title(title: &VlcPlayerTitleDesc, index: usize) -> Self {
        let name = title.name.clone().unwrap_or_default();
        let length = title.length;
        let length_string = format_time_from_ticks(length);
        let flags = title.flags;
        let chapter_count = title.chapters.len();

        let mut chapters = Vec::with_capacity(chapter_count);
        for i in 0..chapter_count {
            let next_time = if i + 1 < chapter_count {
                title.chapters[i + 1].time
            } else {
                length
            };
            let duration = next_time.saturating_sub(title.chapters[i].time);
            chapters.push(VlcPlayerChapter::init_with_chapter(
                &title.chapters[i],
                duration,
            ));
        }

        Self {
            index,
            name,
            length,
            length_string,
            flags,
            chapter_count,
            chapters,
        }
    }

    /// Returns `true` if `VLC_PLAYER_TITLE_MENU` is set in `flags`.
    pub const fn is_menu(&self) -> bool {
        (self.flags & VLC_PLAYER_TITLE_MENU) != 0
    }

    /// Returns `true` if `VLC_PLAYER_TITLE_INTERACTIVE` is set in `flags`.
    pub const fn is_interactive(&self) -> bool {
        (self.flags & VLC_PLAYER_TITLE_INTERACTIVE) != 0
    }

    /// Returns `true` if `VLC_PLAYER_TITLE_MAIN` is set in `flags`.
    pub const fn is_main(&self) -> bool {
        (self.flags & VLC_PLAYER_TITLE_MAIN) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_with_title_computes_chapter_durations_and_formatted_strings() {
        let desc = VlcPlayerTitleDesc::new(
            "Main Feature",
            vlc_tick_from_sec(3665),
            VLC_PLAYER_TITLE_MAIN,
            vec![
                VlcPlayerChapterDesc::new("Intro", vlc_tick_from_sec(0)),
                VlcPlayerChapterDesc::new("Act I", vlc_tick_from_sec(90)),
                VlcPlayerChapterDesc::new("Credits", vlc_tick_from_sec(3600)),
            ],
        );

        let title = VlcPlayerTitle::init_with_title(&desc, 2);

        assert_eq!(title.index, 2);
        assert_eq!(title.name, "Main Feature");
        assert_eq!(title.length, vlc_tick_from_sec(3665));
        assert_eq!(title.length_string, "1:01:05");
        assert_eq!(title.flags, VLC_PLAYER_TITLE_MAIN);
        assert!(title.is_main());
        assert!(!title.is_menu());
        assert!(!title.is_interactive());
        assert_eq!(title.chapter_count, 3);
        assert_eq!(title.chapters.len(), 3);

        assert_eq!(title.chapters[0].name, "Intro");
        assert_eq!(title.chapters[0].time_string, "00:00");
        assert_eq!(title.chapters[0].duration, vlc_tick_from_sec(90));
        assert_eq!(title.chapters[0].duration_string, "01:30");

        assert_eq!(title.chapters[1].name, "Act I");
        assert_eq!(title.chapters[1].time_string, "01:30");
        assert_eq!(title.chapters[1].duration, vlc_tick_from_sec(3510));
        assert_eq!(title.chapters[1].duration_string, "58:30");

        assert_eq!(title.chapters[2].name, "Credits");
        assert_eq!(title.chapters[2].time_string, "1:00:00");
        assert_eq!(title.chapters[2].duration, vlc_tick_from_sec(65));
        assert_eq!(title.chapters[2].duration_string, "01:05");
    }

    #[test]
    fn empty_chapters_and_null_names_handled_safely() {
        let desc = VlcPlayerTitleDesc {
            name: None,
            length: 0,
            flags: VLC_PLAYER_TITLE_MENU | VLC_PLAYER_TITLE_INTERACTIVE,
            chapters: Vec::new(),
        };

        let title = VlcPlayerTitle::init_with_title(&desc, 0);

        assert_eq!(title.index, 0);
        assert_eq!(title.name, "");
        assert_eq!(title.length, 0);
        assert_eq!(title.length_string, "00:00");
        assert!(title.is_menu());
        assert!(title.is_interactive());
        assert!(!title.is_main());
        assert_eq!(title.chapter_count, 0);
        assert!(title.chapters.is_empty());
    }

    #[test]
    fn non_positive_chapter_duration_formats_as_unknown() {
        let desc = VlcPlayerTitleDesc::new(
            "Live Stream",
            0,
            0,
            vec![VlcPlayerChapterDesc::new("Start", vlc_tick_from_sec(12))],
        );

        let title = VlcPlayerTitle::init_with_title(&desc, 1);

        assert_eq!(title.chapter_count, 1);
        assert_eq!(title.chapters[0].time_string, "00:12");
        assert_eq!(title.chapters[0].duration, vlc_tick_from_sec(-12));
        assert_eq!(title.chapters[0].duration_string, "--:--");
        assert_eq!(format_time_from_ticks(vlc_tick_from_sec(-65)), "-01:05");
    }
}
