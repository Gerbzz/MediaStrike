//! Pure-Rust port of `videolan/vlc` `src/player/title.c` (`player_title.c`).
//!
//! Upstream copyright & license provenance:
//! Copyright © 2018-2019 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

use std::sync::Arc;

use crate::prelude::*;

/// `vlc_player_title.flags`: The title is a menu (`VLC_PLAYER_TITLE_MENU`).
pub const VLC_PLAYER_TITLE_MENU: u32 = 0x01;
/// `vlc_player_title.flags`: The title is interactive (`VLC_PLAYER_TITLE_INTERACTIVE`).
pub const VLC_PLAYER_TITLE_INTERACTIVE: u32 = 0x02;
/// `vlc_player_title.flags`: The title is the main one (`VLC_PLAYER_TITLE_MAIN`).
pub const VLC_PLAYER_TITLE_MAIN: u32 = 0x04;

/// `input_title_t.i_flags`: Menu title (`INPUT_TITLE_MENU`).
pub const INPUT_TITLE_MENU: u32 = 0x01;
/// `input_title_t.i_flags`: Interactive title (`INPUT_TITLE_INTERACTIVE`).
pub const INPUT_TITLE_INTERACTIVE: u32 = 0x02;
/// `input_title_t.i_flags`: Main title (`INPUT_TITLE_MAIN`).
pub const INPUT_TITLE_MAIN: u32 = 0x04;

/// Seek point / chapter input descriptor (`seekpoint_t` from `vlc_input.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seekpoint {
    /// Time offset in VLC ticks (`i_time_offset`), `-1` when unknown.
    pub time_offset: VlcTick,
    /// Optional chapter name (`psz_name`).
    pub name: Option<String>,
}

impl Default for Seekpoint {
    fn default() -> Self {
        Self {
            time_offset: -1,
            name: None,
        }
    }
}

impl Seekpoint {
    /// Creates a new seekpoint matching `vlc_seekpoint_New()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a seekpoint with an explicit time offset and optional name.
    pub fn with_name(time_offset: VlcTick, name: Option<impl Into<String>>) -> Self {
        Self {
            time_offset,
            name: name.map(Into::into),
        }
    }
}

/// Input title descriptor (`input_title_t` from `vlc_input.h`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputTitle {
    /// Optional title name (`psz_name`).
    pub name: Option<String>,
    /// Length in microseconds (`i_length`) if known, else `0`.
    pub length: VlcTick,
    /// Title flags (`i_flags`: menu, interactive, main).
    pub flags: u32,
    /// Title seekpoints / chapters (`seekpoint`).
    pub seekpoints: Vec<Seekpoint>,
}

impl InputTitle {
    /// Creates an empty input title matching `vlc_input_title_New()`.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Player chapter structure (`struct vlc_player_chapter` from `vlc_player.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlayerChapter {
    /// Chapter name, always valid.
    pub name: String,
    /// Position of this chapter.
    pub time: VlcTick,
}

/// Player title structure (`struct vlc_player_title` from `vlc_player.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlayerTitle {
    /// Title name, always valid.
    pub name: String,
    /// Length of the title.
    pub length: VlcTick,
    /// Bit flag of `VLC_PLAYER_TITLE_MENU`, `VLC_PLAYER_TITLE_INTERACTIVE`,
    /// and `VLC_PLAYER_TITLE_MAIN`.
    pub flags: u32,
    /// Chapters belonging to this title.
    pub chapters: Vec<VlcPlayerChapter>,
}

impl VlcPlayerTitle {
    /// Number of chapters in this title.
    pub fn chapter_count(&self) -> usize {
        self.chapters.len()
    }

    /// Returns `true` if `VLC_PLAYER_TITLE_MENU` is set.
    pub const fn is_menu(&self) -> bool {
        (self.flags & VLC_PLAYER_TITLE_MENU) != 0
    }

    /// Returns `true` if `VLC_PLAYER_TITLE_INTERACTIVE` is set.
    pub const fn is_interactive(&self) -> bool {
        (self.flags & VLC_PLAYER_TITLE_INTERACTIVE) != 0
    }

    /// Returns `true` if `VLC_PLAYER_TITLE_MAIN` is set.
    pub const fn is_main(&self) -> bool {
        (self.flags & VLC_PLAYER_TITLE_MAIN) != 0
    }
}

/// Reference-counted list of player titles (`struct vlc_player_title_list`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlayerTitleList {
    titles: Arc<Vec<VlcPlayerTitle>>,
}

impl VlcPlayerTitleList {
    /// Creates a new title list from input titles, matching `vlc_player_title_list_Create`.
    ///
    /// Returns `None` if `array` is empty.
    pub fn create(array: &[InputTitle], title_offset: i32, chapter_offset: i32) -> Option<Self> {
        if array.is_empty() {
            return None;
        }

        let mut titles = Vec::with_capacity(array.len());
        for (title_idx, input_title) in array.iter().enumerate() {
            let name = input_title_get_name(input_title, title_idx, title_offset);
            let mut chapters = Vec::with_capacity(input_title.seekpoints.len());
            for (chapter_idx, seekpoint) in input_title.seekpoints.iter().enumerate() {
                chapters.push(VlcPlayerChapter {
                    name: seekpoint_get_name(seekpoint, chapter_idx, chapter_offset),
                    time: seekpoint.time_offset,
                });
            }

            titles.push(VlcPlayerTitle {
                name,
                length: input_title.length,
                flags: input_title.flags,
                chapters,
            });
        }

        Some(Self {
            titles: Arc::new(titles),
        })
    }

    /// Increments the atomic reference count and returns a held handle,
    /// matching `vlc_player_title_list_Hold`.
    pub fn hold(&self) -> Self {
        Self {
            titles: Arc::clone(&self.titles),
        }
    }

    /// Releases a held title list handle, matching `vlc_player_title_list_Release`.
    pub fn release(self) {
        drop(self);
    }

    /// Returns the number of titles in the list, matching `vlc_player_title_list_GetCount`.
    pub fn get_count(&self) -> usize {
        self.titles.len()
    }

    /// Returns the title at `idx`, asserting `idx < count` to match `vlc_player_title_list_GetAt`.
    pub fn get_at(&self, idx: usize) -> &VlcPlayerTitle {
        assert!(idx < self.titles.len());
        &self.titles[idx]
    }

    /// Checked lookup returning `None` when `idx` is out of bounds.
    pub fn get(&self, idx: usize) -> Option<&VlcPlayerTitle> {
        self.titles.get(idx)
    }

    /// Returns all titles as a slice.
    pub fn as_slice(&self) -> &[VlcPlayerTitle] {
        &self.titles
    }

    /// Returns the current strong atomic reference count.
    pub fn strong_count(&self) -> usize {
        Arc::strong_count(&self.titles)
    }
}

/// Formats `ticks` as `h:mm:ss` or `mm:ss` matching `vlc_tick_to_str`.
fn vlc_tick_to_str(ticks: VlcTick) -> String {
    if ticks < 0 {
        let total_seconds = ticks.unsigned_abs() / (CLOCK_FREQ as u64);
        return format!("-{}", format_seconds(total_seconds));
    }
    let total_seconds = sec_from_vlc_tick(ticks) as u64;
    format_seconds(total_seconds)
}

fn format_seconds(total_seconds: u64) -> String {
    let seconds = total_seconds % 60;
    let total_minutes = total_seconds / 60;
    let minutes = total_minutes % 60;
    let hours = total_minutes / 60;

    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

/// Builds the display name for an `InputTitle`, matching `input_title_GetName`.
fn input_title_get_name(input_title: &InputTitle, idx: usize, title_offset: i32) -> String {
    let length_str = if input_title.length > 0 {
        format!(" [{}]", vlc_tick_to_str(input_title.length))
    } else {
        String::new()
    };

    match input_title.name.as_deref() {
        Some(name) if !name.is_empty() => format!("{name}{length_str}"),
        _ => {
            let display_idx = i64::from(title_offset).saturating_add(idx as i64);
            format!("Title {display_idx}{length_str}")
        }
    }
}

/// Builds the display name for a `Seekpoint`, matching `seekpoint_GetName`.
fn seekpoint_get_name(seekpoint: &Seekpoint, idx: usize, chapter_offset: i32) -> String {
    match seekpoint.name.as_deref() {
        Some(name) if !name.is_empty() => name.to_string(),
        _ => {
            let display_idx = i64::from(chapter_offset).saturating_add(idx as i64);
            format!("Chapter {display_idx}")
        }
    }
}

/// `vlc_player_title_list_Hold`: acquires an additional reference to the title list.
pub fn vlc_player_title_list_Hold(titles: &VlcPlayerTitleList) -> VlcPlayerTitleList {
    titles.hold()
}

/// `vlc_player_title_list_Release`: releases a reference to the title list.
pub fn vlc_player_title_list_Release(titles: VlcPlayerTitleList) {
    titles.release();
}

/// `vlc_player_title_list_Create`: creates a `VlcPlayerTitleList` from input titles.
pub fn vlc_player_title_list_Create(
    array: &[InputTitle],
    title_offset: i32,
    chapter_offset: i32,
) -> Option<VlcPlayerTitleList> {
    VlcPlayerTitleList::create(array, title_offset, chapter_offset)
}

/// `vlc_player_title_list_GetAt`: returns the title at `idx` (panics if out of range).
pub fn vlc_player_title_list_GetAt(titles: &VlcPlayerTitleList, idx: usize) -> &VlcPlayerTitle {
    titles.get_at(idx)
}

/// `vlc_player_title_list_GetCount`: returns the number of titles in `titles`.
pub fn vlc_player_title_list_GetCount(titles: &VlcPlayerTitleList) -> usize {
    titles.get_count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_input_returns_none() {
        assert!(vlc_player_title_list_Create(&[], 0, 0).is_none());
    }

    #[test]
    fn formats_named_and_unnamed_titles_and_chapters() {
        let inputs = vec![
            InputTitle {
                name: Some("Main Feature".to_string()),
                length: vlc_tick_from_sec(3661),
                flags: VLC_PLAYER_TITLE_MAIN,
                seekpoints: vec![
                    Seekpoint::with_name(vlc_tick_from_sec(0), Some("Prologue")),
                    Seekpoint::with_name(vlc_tick_from_sec(120), Some("")),
                ],
            },
            InputTitle {
                name: None,
                length: vlc_tick_from_sec(90),
                flags: VLC_PLAYER_TITLE_MENU | VLC_PLAYER_TITLE_INTERACTIVE,
                seekpoints: vec![Seekpoint::new()],
            },
            InputTitle {
                name: Some(String::new()),
                length: 0,
                flags: 0,
                seekpoints: Vec::new(),
            },
        ];

        let list = vlc_player_title_list_Create(&inputs, 1, 1).expect("non-empty title list");
        assert_eq!(vlc_player_title_list_GetCount(&list), 3);

        let t0 = vlc_player_title_list_GetAt(&list, 0);
        assert_eq!(t0.name, "Main Feature [1:01:01]");
        assert!(t0.is_main());
        assert!(!t0.is_menu());
        assert_eq!(t0.chapter_count(), 2);
        assert_eq!(t0.chapters[0].name, "Prologue");
        assert_eq!(t0.chapters[0].time, 0);
        assert_eq!(t0.chapters[1].name, "Chapter 2");
        assert_eq!(t0.chapters[1].time, vlc_tick_from_sec(120));

        let t1 = vlc_player_title_list_GetAt(&list, 1);
        assert_eq!(t1.name, "Title 2 [01:30]");
        assert!(t1.is_menu());
        assert!(t1.is_interactive());
        assert_eq!(t1.chapters[0].name, "Chapter 1");
        assert_eq!(t1.chapters[0].time, -1);

        let t2 = vlc_player_title_list_GetAt(&list, 2);
        assert_eq!(t2.name, "Title 3");
        assert_eq!(t2.chapter_count(), 0);
    }

    #[test]
    fn hold_and_release_manage_reference_count() {
        let inputs = vec![InputTitle {
            name: Some("Bonus".to_string()),
            length: -5 * CLOCK_FREQ,
            flags: 0,
            seekpoints: Vec::new(),
        }];

        let list = vlc_player_title_list_Create(&inputs, 0, 0).unwrap();
        assert_eq!(list.strong_count(), 1);
        assert_eq!(list.get_at(0).name, "Bonus");

        let held = vlc_player_title_list_Hold(&list);
        assert_eq!(list.strong_count(), 2);
        assert_eq!(held.get_count(), 1);

        vlc_player_title_list_Release(held);
        assert_eq!(list.strong_count(), 1);
        assert!(list.get(1).is_none());
    }

    #[test]
    #[should_panic]
    fn get_at_out_of_bounds_panics() {
        let inputs = vec![InputTitle::new()];
        let list = vlc_player_title_list_Create(&inputs, 0, 0).unwrap();
        let _ = vlc_player_title_list_GetAt(&list, 1);
    }
}
