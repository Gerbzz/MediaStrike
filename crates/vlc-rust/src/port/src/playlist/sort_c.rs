//! Pure-Rust port of `videolan/vlc` `src/playlist/sort.c`.
//!
//! Upstream provenance:
//! - Source: `src/playlist/sort.c` (with supporting contracts from
//!   `include/vlc_playlist.h`, `src/playlist/playlist.h`, `src/playlist/item.h`,
//!   `src/playlist/control.c`, `src/playlist/notify.c`, `src/text/strings.c`,
//!   and `compat/strverscmp.c`)
//! - Copyright (C) 2018 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GPL-2.0-or-later, matching upstream VLC licensing.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Placeholder duration for items with no known duration at creation time
/// (`INPUT_DURATION_UNSET` in `include/vlc_input_item.h`).
pub const INPUT_DURATION_UNSET: VlcTick = VLC_TICK_INVALID;

/// Item with a known indefinite duration such as a live stream
/// (`INPUT_DURATION_INDEFINITE` in `include/vlc_input_item.h`).
pub const INPUT_DURATION_INDEFINITE: VlcTick = -1;

/// Playlist sort key (`enum vlc_playlist_sort_key` in `include/vlc_playlist.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlaylistSortKey {
    Title,
    Duration,
    Artist,
    Album,
    AlbumArtist,
    Genre,
    Date,
    TrackNumber,
    DiscNumber,
    Url,
    Rating,
    FileSize,
    FileModified,
}

/// Playlist sort direction (`enum vlc_playlist_sort_order` in `include/vlc_playlist.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistSortOrder {
    #[default]
    Ascending,
    Descending,
}

/// Single sorting criterion (`struct vlc_playlist_sort_criterion`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcPlaylistSortCriterion {
    pub key: VlcPlaylistSortKey,
    pub order: VlcPlaylistSortOrder,
}

impl VlcPlaylistSortCriterion {
    pub const fn new(key: VlcPlaylistSortKey, order: VlcPlaylistSortOrder) -> Self {
        Self { key, order }
    }
}

/// Playlist playback repeat mode (`enum vlc_playlist_playback_repeat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPlaybackRepeat {
    #[default]
    None,
    Current,
    All,
}

/// Playlist playback order (`enum vlc_playlist_playback_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPlaybackOrder {
    #[default]
    Normal,
    Random,
}

/// Metadata field keys used by playlist sorting (`vlc_meta_type_t` subset).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMetaType {
    Title,
    Artist,
    Album,
    AlbumArtist,
    Genre,
    Date,
    TrackNumber,
    DiscNumber,
    Url,
    Rating,
}

impl VlcMetaType {
    /// Canonical key name stored in [`VlcMeta`].
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Title => "Title",
            Self::Artist => "Artist",
            Self::Album => "Album",
            Self::AlbumArtist => "AlbumArtist",
            Self::Genre => "Genre",
            Self::Date => "Date",
            Self::TrackNumber => "TrackNumber",
            Self::DiscNumber => "DiscNumber",
            Self::Url => "URL",
            Self::Rating => "Rating",
        }
    }
}

/// Media item metadata and info representation (`input_item_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcInputItem {
    pub name: String,
    pub uri: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub infos: HashMap<(String, String), String>,
}

impl VlcInputItem {
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            uri: uri.into(),
            duration: INPUT_DURATION_UNSET,
            meta: VlcMeta::new(),
            infos: HashMap::new(),
        }
    }

    pub fn set_meta(&mut self, meta_type: VlcMetaType, value: impl Into<String>) {
        self.meta.set(meta_type.as_str(), value);
    }

    pub fn get_meta(&self, meta_type: VlcMetaType) -> Option<&str> {
        self.meta.get(meta_type.as_str())
    }

    pub fn set_info(
        &mut self,
        category: impl Into<String>,
        name: impl Into<String>,
        value: impl Into<String>,
    ) {
        self.infos.insert((category.into(), name.into()), value.into());
    }

    pub fn get_info(&self, category: &str, name: &str) -> Option<&str> {
        self.infos
            .get(&(category.to_owned(), name.to_owned()))
            .map(String::as_str)
    }
}

/// Playlist item wrapper (`vlc_playlist_item_t`).
#[derive(Debug, Clone)]
pub struct VlcPlaylistItem {
    pub id: u64,
    pub media: Arc<Mutex<VlcInputItem>>,
}

impl VlcPlaylistItem {
    pub fn new(id: u64, media: Arc<Mutex<VlcInputItem>>) -> Self {
        Self { id, media }
    }
}

/// Snapshot of (parsed) media metadata used for sorting without holding item
/// locks across comparisons (`struct vlc_playlist_item_meta`).
#[derive(Debug, Clone)]
pub struct VlcPlaylistItemMeta {
    pub item: VlcPlaylistItem,
    pub index: usize,
    pub title_or_name: Option<String>,
    pub duration: VlcTick,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub genre: Option<String>,
    pub url: Option<String>,
    pub date: i64,
    pub track_number: i64,
    pub disc_number: i64,
    pub rating: i64,
    pub has_date: bool,
    pub has_track_number: bool,
    pub has_disc_number: bool,
    pub has_rating: bool,
    pub file_size: i64,
    pub file_modified: i64,
}

/// Saved playlist cursor/navigation state (`struct vlc_playlist_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcPlaylistState {
    pub current: Option<usize>,
    pub has_prev: bool,
    pub has_next: bool,
}

/// Listener callbacks invoked when playlist sorting resets items or changes
/// current/navigation state (`struct vlc_playlist_callbacks` subset).
pub trait VlcPlaylistCallbacks {
    fn on_items_reset(&mut self, _items: &[VlcPlaylistItem], _state: VlcPlaylistState) {}
    fn on_current_index_changed(&mut self, _index: Option<usize>) {}
    fn on_has_prev_changed(&mut self, _has_prev: bool) {}
    fn on_has_next_changed(&mut self, _has_next: bool) {}
}

/// Playlist container (`vlc_playlist_t`).
#[derive(Default)]
pub struct VlcPlaylist {
    pub items: Vec<VlcPlaylistItem>,
    pub current: Option<usize>,
    pub has_prev: bool,
    pub has_next: bool,
    pub repeat: VlcPlaylistPlaybackRepeat,
    pub order: VlcPlaylistPlaybackOrder,
    pub randomizer_has_prev: bool,
    pub randomizer_has_next: bool,
    pub idgen: u64,
    listeners: Vec<Box<dyn VlcPlaylistCallbacks>>,
}

impl VlcPlaylist {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn append_media(&mut self, media: Arc<Mutex<VlcInputItem>>) -> u64 {
        let id = self.idgen;
        self.idgen = self.idgen.wrapping_add(1);
        self.items.push(VlcPlaylistItem::new(id, media));
        self.has_prev = self.compute_has_prev();
        self.has_next = self.compute_has_next();
        id
    }

    pub fn add_listener(&mut self, listener: Box<dyn VlcPlaylistCallbacks>) {
        self.listeners.push(listener);
    }

    pub fn index_of_id(&self, id: u64) -> Option<usize> {
        self.items.iter().position(|item| item.id == id)
    }

    pub fn compute_has_prev(&self) -> bool {
        match self.order {
            VlcPlaylistPlaybackOrder::Normal => {
                let Some(current) = self.current else {
                    return false;
                };
                match self.repeat {
                    VlcPlaylistPlaybackRepeat::All => !self.items.is_empty(),
                    VlcPlaylistPlaybackRepeat::None | VlcPlaylistPlaybackRepeat::Current => {
                        current > 0
                    }
                }
            }
            VlcPlaylistPlaybackOrder::Random => self.randomizer_has_prev,
        }
    }

    pub fn compute_has_next(&self) -> bool {
        match self.order {
            VlcPlaylistPlaybackOrder::Normal => {
                if self.repeat == VlcPlaylistPlaybackRepeat::All {
                    return !self.items.is_empty();
                }
                match self.current {
                    None => !self.items.is_empty(),
                    Some(current) => current + 1 < self.items.len(),
                }
            }
            VlcPlaylistPlaybackOrder::Random => {
                if self.repeat == VlcPlaylistPlaybackRepeat::All {
                    !self.items.is_empty()
                } else {
                    self.randomizer_has_next
                }
            }
        }
    }

    pub fn save_state(&self) -> VlcPlaylistState {
        VlcPlaylistState {
            current: self.current,
            has_prev: self.has_prev,
            has_next: self.has_next,
        }
    }

    pub fn sort(&mut self, criteria: &[VlcPlaylistSortCriterion]) -> VlcResult<()> {
        vlc_playlist_sort(self, criteria)
    }
}

/// Parses an integer string using the semantics of `vlc_playlist_item_meta_GetNumber`:
/// an empty string yields `0`; otherwise parses a base-10 integer matching C's
/// `strtoull(..., 10)` cast to `int64_t`, failing with [`VlcError::Generic`] if
/// no digits are present or trailing non-empty characters remain.
pub fn vlc_playlist_item_meta_get_number(s: &str) -> VlcResult<i64> {
    if s.is_empty() {
        return Ok(0);
    }

    let trimmed = s.trim_start();
    let bytes = trimmed.as_bytes();
    if bytes.is_empty() {
        return Err(VlcError::Generic("invalid number string".to_owned()));
    }

    let (negative, digits) = match bytes[0] {
        b'-' => (true, &bytes[1..]),
        b'+' => (false, &bytes[1..]),
        _ => (false, bytes),
    };

    if digits.is_empty() || !digits.iter().all(|b| b.is_ascii_digit()) {
        return Err(VlcError::Generic(format!("invalid number string: {s:?}")));
    }

    let mut acc: u64 = 0;
    for &b in digits {
        acc = acc.saturating_mul(10).saturating_add((b - b'0') as u64);
    }

    let val = if negative { acc.wrapping_neg() } else { acc };
    Ok(val as i64)
}

/// Parses leading base-10 integer prefix matching C `atoll(str)`.
fn c_atoll(s: &str) -> i64 {
    let bytes = s.trim_start().as_bytes();
    if bytes.is_empty() {
        return 0;
    }

    let (negative, rest) = match bytes[0] {
        b'-' => (true, &bytes[1..]),
        b'+' => (false, &bytes[1..]),
        _ => (false, bytes),
    };

    let mut acc: u64 = 0;
    for &b in rest {
        if !b.is_ascii_digit() {
            break;
        }
        acc = acc.saturating_mul(10).saturating_add((b - b'0') as u64);
    }

    let val = if negative { acc.wrapping_neg() } else { acc };
    val as i64
}

fn copy_optional_str(value: Option<&str>) -> Option<String> {
    value.map(str::to_owned)
}

impl VlcPlaylistItemMeta {
    fn init_field(
        &mut self,
        media: &VlcInputItem,
        key: VlcPlaylistSortKey,
    ) -> VlcResult<()> {
        match key {
            VlcPlaylistSortKey::Title => {
                let title = media.get_meta(VlcMetaType::Title);
                let value = match title {
                    Some(t) if !t.is_empty() => Some(t),
                    _ => Some(media.name.as_str()),
                };
                self.title_or_name = copy_optional_str(value);
                Ok(())
            }
            VlcPlaylistSortKey::Duration => {
                if media.duration == INPUT_DURATION_INDEFINITE
                    || media.duration == INPUT_DURATION_UNSET
                {
                    self.duration = 0;
                } else {
                    self.duration = media.duration;
                }
                Ok(())
            }
            VlcPlaylistSortKey::Artist => {
                self.artist = copy_optional_str(media.get_meta(VlcMetaType::Artist));
                Ok(())
            }
            VlcPlaylistSortKey::Album => {
                self.album = copy_optional_str(media.get_meta(VlcMetaType::Album));
                Ok(())
            }
            VlcPlaylistSortKey::AlbumArtist => {
                self.album_artist =
                    copy_optional_str(media.get_meta(VlcMetaType::AlbumArtist));
                Ok(())
            }
            VlcPlaylistSortKey::Genre => {
                self.genre = copy_optional_str(media.get_meta(VlcMetaType::Genre));
                Ok(())
            }
            VlcPlaylistSortKey::Date => {
                let val = media.get_meta(VlcMetaType::Date);
                self.has_date = matches!(val, Some(s) if !s.is_empty());
                if let Some(s) = val.filter(|s| !s.is_empty()) {
                    self.date = c_atoll(s);
                }
                Ok(())
            }
            VlcPlaylistSortKey::TrackNumber => {
                let val = media.get_meta(VlcMetaType::TrackNumber);
                self.has_track_number = matches!(val, Some(s) if !s.is_empty());
                if let Some(s) = val.filter(|s| !s.is_empty()) {
                    self.track_number = c_atoll(s);
                }
                Ok(())
            }
            VlcPlaylistSortKey::DiscNumber => {
                let val = media.get_meta(VlcMetaType::DiscNumber);
                self.has_disc_number = matches!(val, Some(s) if !s.is_empty());
                if let Some(s) = val.filter(|s| !s.is_empty()) {
                    self.disc_number = c_atoll(s);
                }
                Ok(())
            }
            VlcPlaylistSortKey::Url => {
                self.url = copy_optional_str(media.get_meta(VlcMetaType::Url));
                Ok(())
            }
            VlcPlaylistSortKey::Rating => {
                let val = media.get_meta(VlcMetaType::Rating);
                self.has_rating = matches!(val, Some(s) if !s.is_empty());
                if let Some(s) = val.filter(|s| !s.is_empty()) {
                    self.rating = c_atoll(s);
                }
                Ok(())
            }
            VlcPlaylistSortKey::FileSize => {
                let str_val = media
                    .get_info(".stat", "size")
                    .ok_or_else(|| VlcError::Generic("missing .stat size".to_owned()))?;
                self.file_size = vlc_playlist_item_meta_get_number(str_val)?;
                Ok(())
            }
            VlcPlaylistSortKey::FileModified => {
                let str_val = media
                    .get_info(".stat", "mtime")
                    .ok_or_else(|| VlcError::Generic("missing .stat mtime".to_owned()))?;
                self.file_modified = vlc_playlist_item_meta_get_number(str_val)?;
                Ok(())
            }
        }
    }

    pub fn new(
        index: usize,
        item: &VlcPlaylistItem,
        criteria: &[VlcPlaylistSortCriterion],
    ) -> VlcResult<Self> {
        let mut meta = Self {
            item: item.clone(),
            index,
            title_or_name: None,
            duration: 0,
            artist: None,
            album: None,
            album_artist: None,
            genre: None,
            url: None,
            date: 0,
            track_number: 0,
            disc_number: 0,
            rating: 0,
            has_date: false,
            has_track_number: false,
            has_disc_number: false,
            has_rating: false,
            file_size: 0,
            file_modified: 0,
        };

        let media = item
            .media
            .lock()
            .map_err(|_| VlcError::Generic("media mutex poisoned".to_owned()))?;

        for criterion in criteria {
            meta.init_field(&media, criterion.key)?;
        }

        Ok(meta)
    }
}

/// ASCII case-insensitive string comparison (`strcasecmp` / `vlc_ascii_strcasecmp`).
pub fn vlc_ascii_strcasecmp(a: &str, b: &str) -> Ordering {
    let mut ia = a.bytes().map(|c| c.to_ascii_lowercase());
    let mut ib = b.bytes().map(|c| c.to_ascii_lowercase());
    loop {
        match (ia.next(), ib.next()) {
            (Some(ca), Some(cb)) => match ca.cmp(&cb) {
                Ordering::Equal => continue,
                non_eq => return non_eq,
            },
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
        }
    }
}

fn parse_leading_u64(bytes: &[u8]) -> u64 {
    let mut val: u64 = 0;
    for &b in bytes {
        if !b.is_ascii_digit() {
            break;
        }
        val = val.saturating_mul(10).saturating_add((b - b'0') as u64);
    }
    val
}

/// Natural filename comparison (`vlc_filenamecmp` in `src/text/strings.c`).
pub fn vlc_filenamecmp(a: &str, b: &str) -> Ordering {
    let ba = a.as_bytes();
    let bb = b.as_bytes();
    let min_len = ba.len().min(bb.len());
    let mut i = 0;
    while i < min_len && ba[i] == bb[i] {
        i += 1;
    }

    if i == ba.len() && i == bb.len() {
        return Ordering::Equal;
    }

    let ca = ba.get(i).copied().unwrap_or(0);
    let cb = bb.get(i).copied().unwrap_or(0);
    if !ca.is_ascii_digit() || !cb.is_ascii_digit() {
        return vlc_ascii_strcasecmp(a, b);
    }

    let ua = parse_leading_u64(&ba[i..]);
    let ub = parse_leading_u64(&bb[i..]);
    if ua == ub {
        return vlc_ascii_strcasecmp(a, b);
    }

    ua.cmp(&ub)
}

/// Version-number string comparison (`strverscmp` in `compat/strverscmp.c`).
pub fn strverscmp(s1: &str, s2: &str) -> Ordering {
    const S_N: usize = 0;
    const S_I: usize = 3;
    const S_F: usize = 6;
    const S_Z: usize = 9;

    const CMP: i8 = 2;
    const LEN: i8 = 3;

    #[rustfmt::skip]
    const NEXT_STATE: [usize; 12] = [
        /* state    x    d    0 */
        /* S_N */ S_N, S_I, S_Z,
        /* S_I */ S_N, S_I, S_I,
        /* S_F */ S_N, S_F, S_F,
        /* S_Z */ S_N, S_F, S_Z,
    ];

    #[rustfmt::skip]
    const RESULT_TYPE: [i8; 36] = [
        /* state   x/x  x/d  x/0  d/x  d/d  d/0  0/x  0/d  0/0 */
        /* S_N */  CMP, CMP, CMP, CMP, LEN, CMP, CMP, CMP, CMP,
        /* S_I */  CMP, -1,  -1,   1,  LEN, LEN,  1,  LEN, LEN,
        /* S_F */  CMP, CMP, CMP, CMP, CMP, CMP, CMP, CMP, CMP,
        /* S_Z */  CMP,  1,   1,  -1,  CMP, CMP, -1,  CMP, CMP,
    ];

    let b1 = s1.as_bytes();
    let b2 = s2.as_bytes();

    let char_class = |c: u8| -> usize { usize::from(c == b'0') + usize::from(c.is_ascii_digit()) };

    let mut pos = 0usize;
    let mut c1 = b1.get(pos).copied().unwrap_or(0);
    let mut c2 = b2.get(pos).copied().unwrap_or(0);
    pos += 1;

    let mut state = S_N + char_class(c1);

    while c1 == c2 {
        if c1 == 0 {
            return Ordering::Equal;
        }
        state = NEXT_STATE[state];
        c1 = b1.get(pos).copied().unwrap_or(0);
        c2 = b2.get(pos).copied().unwrap_or(0);
        pos += 1;
        state += char_class(c1);
    }

    match RESULT_TYPE[state * 3 + char_class(c2)] {
        CMP => c1.cmp(&c2),
        LEN => {
            let mut p = pos;
            loop {
                let n1 = b1.get(p).copied().unwrap_or(0);
                let n2 = b2.get(p).copied().unwrap_or(0);
                if !n1.is_ascii_digit() {
                    return if n2.is_ascii_digit() {
                        Ordering::Less
                    } else {
                        c1.cmp(&c2)
                    };
                }
                if !n2.is_ascii_digit() {
                    return Ordering::Greater;
                }
                p += 1;
            }
        }
        v if v < 0 => Ordering::Less,
        v if v > 0 => Ordering::Greater,
        _ => Ordering::Equal,
    }
}

#[inline]
pub fn compare_strings(a: Option<&str>, b: Option<&str>) -> Ordering {
    match (a, b) {
        (Some(sa), Some(sb)) => vlc_ascii_strcasecmp(sa, sb),
        (None, None) => Ordering::Equal,
        (Some(_), None) => Ordering::Greater,
        (None, Some(_)) => Ordering::Less,
    }
}

#[inline]
pub fn compare_filename_strings(a: Option<&str>, b: Option<&str>) -> Ordering {
    match (a, b) {
        (Some(sa), Some(sb)) => vlc_filenamecmp(sa, sb),
        (None, None) => Ordering::Equal,
        (Some(_), None) => Ordering::Greater,
        (None, Some(_)) => Ordering::Less,
    }
}

#[inline]
pub fn compare_version_strings(a: Option<&str>, b: Option<&str>) -> Ordering {
    match (a, b) {
        (Some(sa), Some(sb)) => strverscmp(sa, sb),
        (None, None) => Ordering::Equal,
        (Some(_), None) => Ordering::Greater,
        (None, Some(_)) => Ordering::Less,
    }
}

#[inline]
pub fn compare_integers(a: i64, b: i64) -> Ordering {
    a.cmp(&b)
}

#[inline]
pub fn compare_optional_integers(has_a: bool, a: i64, has_b: bool, b: i64) -> Ordering {
    match (has_a, has_b) {
        (true, true) => compare_integers(a, b),
        (false, false) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
    }
}

#[inline]
pub fn compare_meta_by_key(
    a: &VlcPlaylistItemMeta,
    b: &VlcPlaylistItemMeta,
    key: VlcPlaylistSortKey,
) -> Ordering {
    match key {
        VlcPlaylistSortKey::Title => {
            compare_filename_strings(a.title_or_name.as_deref(), b.title_or_name.as_deref())
        }
        VlcPlaylistSortKey::Duration => compare_integers(a.duration, b.duration),
        VlcPlaylistSortKey::Artist => {
            compare_strings(a.artist.as_deref(), b.artist.as_deref())
        }
        VlcPlaylistSortKey::Album => {
            compare_filename_strings(a.album.as_deref(), b.album.as_deref())
        }
        VlcPlaylistSortKey::AlbumArtist => {
            compare_strings(a.album_artist.as_deref(), b.album_artist.as_deref())
        }
        VlcPlaylistSortKey::Genre => {
            compare_strings(a.genre.as_deref(), b.genre.as_deref())
        }
        VlcPlaylistSortKey::Date => {
            compare_optional_integers(a.has_date, a.date, b.has_date, b.date)
        }
        VlcPlaylistSortKey::TrackNumber => compare_optional_integers(
            a.has_track_number,
            a.track_number,
            b.has_track_number,
            b.track_number,
        ),
        VlcPlaylistSortKey::DiscNumber => compare_optional_integers(
            a.has_disc_number,
            a.disc_number,
            b.has_disc_number,
            b.disc_number,
        ),
        VlcPlaylistSortKey::Url => {
            compare_version_strings(a.url.as_deref(), b.url.as_deref())
        }
        VlcPlaylistSortKey::Rating => {
            compare_optional_integers(a.has_rating, a.rating, b.has_rating, b.rating)
        }
        VlcPlaylistSortKey::FileSize => compare_integers(a.file_size, b.file_size),
        VlcPlaylistSortKey::FileModified => {
            compare_integers(a.file_modified, b.file_modified)
        }
    }
}

/// Comparator for [`VlcPlaylistItemMeta`] across an ordered slice of
/// [`VlcPlaylistSortCriterion`], falling back to initial `index` for stability.
pub fn compare_meta(
    a: &VlcPlaylistItemMeta,
    b: &VlcPlaylistItemMeta,
    criteria: &[VlcPlaylistSortCriterion],
) -> Ordering {
    for criterion in criteria {
        let ord = compare_meta_by_key(a, b, criterion.key);
        if ord != Ordering::Equal {
            return match criterion.order {
                VlcPlaylistSortOrder::Descending => ord.reverse(),
                VlcPlaylistSortOrder::Ascending => ord,
            };
        }
    }

    // Keep initial relative order when equal under all criteria.
    a.index.cmp(&b.index)
}

fn new_meta_array(
    playlist: &VlcPlaylist,
    criteria: &[VlcPlaylistSortCriterion],
) -> VlcResult<Vec<VlcPlaylistItemMeta>> {
    let mut array = Vec::with_capacity(playlist.items.len());
    for (index, item) in playlist.items.iter().enumerate() {
        array.push(VlcPlaylistItemMeta::new(index, item, criteria)?);
    }
    Ok(array)
}

/// Sort the playlist by an ordered slice of criteria (`vlc_playlist_Sort`).
pub fn vlc_playlist_sort(
    playlist: &mut VlcPlaylist,
    criteria: &[VlcPlaylistSortCriterion],
) -> VlcResult<()> {
    if criteria.is_empty() {
        return Err(VlcError::InvalidArg(
            "sort criteria must not be empty".to_owned(),
        ));
    }

    let current_id = match playlist.current {
        Some(idx) => {
            let item = playlist.items.get(idx).ok_or_else(|| {
                VlcError::InvalidArg(format!("current index {idx} out of bounds"))
            })?;
            Some(item.id)
        }
        None => None,
    };

    let mut array = new_meta_array(playlist, criteria)?;
    array.sort_by(|a, b| compare_meta(a, b, criteria));

    // Apply the sorting result to the playlist.
    for (dst, meta) in playlist.items.iter_mut().zip(array.into_iter()) {
        *dst = meta.item;
    }

    let saved_state = if let Some(id) = current_id {
        let saved = playlist.save_state();
        playlist.current = playlist.index_of_id(id);
        playlist.has_prev = playlist.compute_has_prev();
        playlist.has_next = playlist.compute_has_next();
        Some(saved)
    } else {
        None
    };

    let new_state = playlist.save_state();
    let mut listeners = std::mem::take(&mut playlist.listeners);
    for listener in &mut listeners {
        listener.on_items_reset(&playlist.items, new_state);
    }
    if let Some(saved) = saved_state {
        if saved.current != playlist.current {
            for listener in &mut listeners {
                listener.on_current_index_changed(playlist.current);
            }
        }
        if saved.has_prev != playlist.has_prev {
            for listener in &mut listeners {
                listener.on_has_prev_changed(playlist.has_prev);
            }
        }
        if saved.has_next != playlist.has_next {
            for listener in &mut listeners {
                listener.on_has_next_changed(playlist.has_next);
            }
        }
    }
    playlist.listeners = listeners;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct TestCallbacks {
        resets: Vec<(usize, VlcPlaylistState)>,
        current_changes: Vec<Option<usize>>,
        has_prev_changes: Vec<bool>,
        has_next_changes: Vec<bool>,
    }

    struct SharedCallbacks(Arc<Mutex<TestCallbacks>>);

    impl VlcPlaylistCallbacks for SharedCallbacks {
        fn on_items_reset(&mut self, items: &[VlcPlaylistItem], state: VlcPlaylistState) {
            self.0.lock().unwrap().resets.push((items.len(), state));
        }

        fn on_current_index_changed(&mut self, index: Option<usize>) {
            self.0.lock().unwrap().current_changes.push(index);
        }

        fn on_has_prev_changed(&mut self, has_prev: bool) {
            self.0.lock().unwrap().has_prev_changes.push(has_prev);
        }

        fn on_has_next_changed(&mut self, has_next: bool) {
            self.0.lock().unwrap().has_next_changes.push(has_next);
        }
    }

    fn dummy_media(num: i32, duration: VlcTick) -> Arc<Mutex<VlcInputItem>> {
        let mut item = VlcInputItem::new(format!("vlc://item-{num}"), format!("item-{num}"));
        item.duration = duration;
        Arc::new(Mutex::new(item))
    }

    #[test]
    fn sort_multi_criteria_updates_current_and_notifications() {
        let mut playlist = VlcPlaylist::new();
        let specs = [
            (4, 42),
            (1, 5),
            (6, 100),
            (2, 1),
            (1, 8),
            (4, 23),
            (3, 60),
            (3, 40),
            (0, 42),
            (5, 42),
        ];
        let mut ids = Vec::new();
        for (num, dur) in specs {
            ids.push(playlist.append_media(dummy_media(num, dur)));
        }

        let cb_log = Arc::new(Mutex::new(TestCallbacks::default()));
        playlist.add_listener(Box::new(SharedCallbacks(Arc::clone(&cb_log))));
        playlist.current = Some(0);
        playlist.has_prev = false;
        playlist.has_next = true;

        let criteria = [
            VlcPlaylistSortCriterion::new(
                VlcPlaylistSortKey::Title,
                VlcPlaylistSortOrder::Ascending,
            ),
            VlcPlaylistSortCriterion::new(
                VlcPlaylistSortKey::Duration,
                VlcPlaylistSortOrder::Ascending,
            ),
        ];
        vlc_playlist_sort(&mut playlist, &criteria).unwrap();

        let actual_ids: Vec<u64> = playlist.items.iter().map(|i| i.id).collect();
        let expected_order = [8, 1, 4, 3, 7, 6, 5, 0, 9, 2];
        let expected_ids: Vec<u64> = expected_order.iter().map(|&idx| ids[idx]).collect();
        assert_eq!(actual_ids, expected_ids);
        assert_eq!(playlist.current, Some(7));
        assert!(playlist.has_prev);
        assert!(playlist.has_next);

        let log = cb_log.lock().unwrap();
        assert_eq!(log.resets.len(), 1);
        assert_eq!(log.resets[0].0, 10);
        assert_eq!(log.resets[0].1.current, Some(7));
        assert_eq!(log.current_changes, vec![Some(7)]);
        assert_eq!(log.has_prev_changes, vec![true]);
        assert!(log.has_next_changes.is_empty());
    }

    #[test]
    fn sort_preserves_stability_for_equal_keys() {
        let mut playlist = VlcPlaylist::new();
        let specs = [(1, 10), (1, 20), (1, 30), (3, 10), (2, 20), (2, 10)];
        let ids: Vec<u64> = specs
            .into_iter()
            .map(|(n, d)| playlist.append_media(dummy_media(n, d)))
            .collect();

        // First sort by duration ascending, then by title ascending:
        // items with equal title must preserve their duration-sorted order.
        vlc_playlist_sort(
            &mut playlist,
            &[VlcPlaylistSortCriterion::new(
                VlcPlaylistSortKey::Duration,
                VlcPlaylistSortOrder::Ascending,
            )],
        )
        .unwrap();
        vlc_playlist_sort(
            &mut playlist,
            &[VlcPlaylistSortCriterion::new(
                VlcPlaylistSortKey::Title,
                VlcPlaylistSortOrder::Ascending,
            )],
        )
        .unwrap();

        let actual_ids: Vec<u64> = playlist.items.iter().map(|i| i.id).collect();
        let expected_ids = vec![ids[0], ids[1], ids[2], ids[5], ids[4], ids[3]];
        assert_eq!(actual_ids, expected_ids);
    }

    #[test]
    fn comparators_and_stat_number_parsing() {
        assert_eq!(vlc_filenamecmp("item-2", "item-10"), Ordering::Less);
        assert_eq!(vlc_filenamecmp("Track_01", "track_1"), Ordering::Less);
        assert_eq!(strverscmp("1.2", "1.10"), Ordering::Less);
        assert_eq!(strverscmp("01", "1"), Ordering::Less);

        assert_eq!(vlc_playlist_item_meta_get_number("").unwrap(), 0);
        assert_eq!(vlc_playlist_item_meta_get_number("4096").unwrap(), 4096);
        assert!(vlc_playlist_item_meta_get_number("4096bytes").is_err());
        assert!(vlc_playlist_item_meta_get_number("   ").is_err());
    }

    #[test]
    fn duration_indefinite_and_missing_stat_handling() {
        let mut playlist = VlcPlaylist::new();
        let mut m1 = VlcInputItem::new("vlc://live", "Live");
        m1.duration = INPUT_DURATION_INDEFINITE;
        m1.set_meta(VlcMetaType::Date, "2020-05-01");
        m1.set_meta(VlcMetaType::TrackNumber, "03/12");
        m1.set_info(".stat", "size", "200");

        let mut m2 = VlcInputItem::new("vlc://vod", "VOD");
        m2.duration = vlc_tick_from_ms(500);
        m2.set_info(".stat", "size", "100");

        let id1 = playlist.append_media(Arc::new(Mutex::new(m1)));
        let id2 = playlist.append_media(Arc::new(Mutex::new(m2)));

        vlc_playlist_sort(
            &mut playlist,
            &[VlcPlaylistSortCriterion::new(
                VlcPlaylistSortKey::FileSize,
                VlcPlaylistSortOrder::Ascending,
            )],
        )
        .unwrap();
        assert_eq!(playlist.items[0].id, id2);
        assert_eq!(playlist.items[1].id, id1);

        // Requesting FileModified without `.stat`/`mtime` must fail cleanly.
        let err = vlc_playlist_sort(
            &mut playlist,
            &[VlcPlaylistSortCriterion::new(
                VlcPlaylistSortKey::FileModified,
                VlcPlaylistSortOrder::Ascending,
            )],
        );
        assert!(err.is_err());
    }
}
