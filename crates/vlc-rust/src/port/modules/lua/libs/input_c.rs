//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/input.c`.
//!
//! Upstream source: `modules/lua/libs/input.c` (and `modules/lua/libs/input.h`).
//! Copyright (C) 2007-2008 the VideoLAN team (Antoine Cellerier).
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//! GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) provenance.
//!
//! Provides Lua scripting bindings for VLC player control (`vlc.player.*`) and
//! input item inspection/metadata (`input_item` userdata methods).

use crate::prelude::*;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// Total number of canonical `VlcMetaType` entries (`VLC_META_TYPE_COUNT`).
pub const VLC_META_TYPE_COUNT: usize = 28;

/// Standard VLC metadata key identifiers (`vlc_meta_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u8)]
pub enum VlcMetaType {
    Title = 0,
    Artist = 1,
    Genre = 2,
    Copyright = 3,
    Album = 4,
    TrackNumber = 5,
    Description = 6,
    Rating = 7,
    Date = 8,
    Setting = 9,
    Url = 10,
    Language = 11,
    NowPlaying = 12,
    EsNowPlaying = 13,
    Publisher = 14,
    EncodedBy = 15,
    ArtworkUrl = 16,
    TrackId = 17,
    TrackTotal = 18,
    Director = 19,
    Season = 20,
    Episode = 21,
    ShowName = 22,
    Actors = 23,
    AlbumArtist = 24,
    DiscNumber = 25,
    DiscTotal = 26,
    Compilation = 27,
}

/// Mapping table mirroring `pp_meta_types` in `vlclua_input_item_set_meta`.
pub const META_TYPE_MAPPINGS: [(&str, VlcMetaType); VLC_META_TYPE_COUNT] = [
    ("title", VlcMetaType::Title),
    ("artist", VlcMetaType::Artist),
    ("genre", VlcMetaType::Genre),
    ("copyright", VlcMetaType::Copyright),
    ("album", VlcMetaType::Album),
    ("track_number", VlcMetaType::TrackNumber),
    ("description", VlcMetaType::Description),
    ("rating", VlcMetaType::Rating),
    ("date", VlcMetaType::Date),
    ("setting", VlcMetaType::Setting),
    ("url", VlcMetaType::Url),
    ("language", VlcMetaType::Language),
    ("now_playing", VlcMetaType::NowPlaying),
    ("now_playing", VlcMetaType::EsNowPlaying),
    ("publisher", VlcMetaType::Publisher),
    ("encoded_by", VlcMetaType::EncodedBy),
    ("artwork_url", VlcMetaType::ArtworkUrl),
    ("track_id", VlcMetaType::TrackId),
    ("track_total", VlcMetaType::TrackTotal),
    ("director", VlcMetaType::Director),
    ("season", VlcMetaType::Season),
    ("episode", VlcMetaType::Episode),
    ("show_name", VlcMetaType::ShowName),
    ("actors", VlcMetaType::Actors),
    ("album_artist", VlcMetaType::AlbumArtist),
    ("disc_number", VlcMetaType::DiscNumber),
    ("disc_total", VlcMetaType::DiscTotal),
    ("compilation", VlcMetaType::Compilation),
];

/// Standard metadata fields exported by `vlclua_input_metas_internal`.
const EXPORTED_META_FIELDS: [(VlcMetaType, &str); 23] = [
    (VlcMetaType::Title, "title"),
    (VlcMetaType::Artist, "artist"),
    (VlcMetaType::Genre, "genre"),
    (VlcMetaType::Copyright, "copyright"),
    (VlcMetaType::Album, "album"),
    (VlcMetaType::TrackNumber, "track_number"),
    (VlcMetaType::Description, "description"),
    (VlcMetaType::Rating, "rating"),
    (VlcMetaType::Date, "date"),
    (VlcMetaType::Setting, "setting"),
    (VlcMetaType::Url, "url"),
    (VlcMetaType::Language, "language"),
    (VlcMetaType::NowPlaying, "now_playing"),
    (VlcMetaType::Publisher, "publisher"),
    (VlcMetaType::EncodedBy, "encoded_by"),
    (VlcMetaType::ArtworkUrl, "artwork_url"),
    (VlcMetaType::TrackId, "track_id"),
    (VlcMetaType::TrackTotal, "track_total"),
    (VlcMetaType::Director, "director"),
    (VlcMetaType::Season, "season"),
    (VlcMetaType::Episode, "episode"),
    (VlcMetaType::ShowName, "show_name"),
    (VlcMetaType::Actors, "actors"),
];

/// Converts a `VlcTick` to microseconds (`US_FROM_VLC_TICK`).
#[inline]
pub const fn us_from_vlc_tick(tick: VlcTick) -> i64 {
    ((tick as i128 * 1_000_000) / (CLOCK_FREQ as i128)) as i64
}

/// Converts microseconds to a `VlcTick` (`VLC_TICK_FROM_US`).
#[inline]
pub const fn vlc_tick_from_us(us: i64) -> VlcTick {
    ((us as i128 * (CLOCK_FREQ as i128)) / 1_000_000) as VlcTick
}

/// Converts a `VlcTick` to floating-point seconds (`secf_from_vlc_tick`).
#[inline]
pub fn secf_from_vlc_tick(tick: VlcTick) -> f64 {
    (tick as f64) / (CLOCK_FREQ as f64)
}

/// Converts floating-point seconds to a `VlcTick` (`vlc_tick_from_sec`).
#[inline]
pub fn vlc_tick_from_secf(sec: f64) -> VlcTick {
    if !sec.is_finite() {
        return VLC_TICK_INVALID;
    }
    let scaled = sec * (CLOCK_FREQ as f64);
    if scaled >= i64::MAX as f64 {
        i64::MAX
    } else if scaled <= i64::MIN as f64 {
        i64::MIN
    } else {
        scaled.round() as VlcTick
    }
}

/// Decodes percent-encoded UTF-8 URI segments (`vlc_uri_decode`).
pub fn vlc_uri_decode(encoded: &str) -> VlcResult<String> {
    let bytes = encoded.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }

    String::from_utf8(out)
        .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 after URI decode: {e}")))
}

#[inline]
const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Converts a local filesystem path to a URI (`vlc_path2uri`).
pub fn vlc_path2uri(path: &str, scheme: Option<&str>) -> String {
    let scheme = scheme.unwrap_or("file");
    let normalized = path.replace('\\', "/");

    let mut out = String::with_capacity(scheme.len() + 4 + normalized.len() * 3);
    out.push_str(scheme);
    out.push_str("://");

    let bytes = normalized.as_bytes();
    let is_windows_drive =
        bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';

    if is_windows_drive || !normalized.starts_with('/') {
        out.push('/');
    }

    for (idx, &b) in bytes.iter().enumerate() {
        let is_drive_colon = is_windows_drive && idx == 1 && b == b':';
        if b.is_ascii_alphanumeric()
            || matches!(b, b'-' | b'_' | b'.' | b'~' | b'/')
            || is_drive_colon
        {
            out.push(b as char);
        } else {
            const HEX: &[u8; 16] = b"0123456789ABCDEF";
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }

    out
}

/// Extracts and decodes the trailing filename component from a URI, matching
/// `vlclua_input_metas_internal` (including single trailing slash handling).
pub fn extract_filename_from_uri(uri: &str) -> VlcResult<Option<String>> {
    let mut slice = uri;
    let Some(pos) = slice.rfind('/') else {
        return Ok(None);
    };

    if pos + 1 == slice.len() {
        slice = &slice[..pos];
        let Some(prev_pos) = slice.rfind('/') else {
            return Ok(None);
        };
        let decoded = vlc_uri_decode(&slice[prev_pos + 1..])?;
        return Ok(Some(decoded));
    }

    let decoded = vlc_uri_decode(&slice[pos + 1..])?;
    Ok(Some(decoded))
}

/// Input item metadata container combining typed standard fields, extra keys,
/// and `VlcMeta` interop.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputItemMeta {
    pub standard: BTreeMap<VlcMetaType, String>,
    pub extra: BTreeMap<String, String>,
    pub raw: VlcMeta,
}

impl InputItemMeta {
    pub fn new() -> Self {
        Self::default()
    }

    /// Gets a standard metadata field (`vlc_meta_Get`).
    pub fn get(&self, kind: VlcMetaType) -> Option<&str> {
        self.standard.get(&kind).map(String::as_str)
    }

    /// Sets a standard metadata field (`input_item_SetMeta`).
    pub fn set(&mut self, kind: VlcMetaType, value: impl Into<String>) {
        let value = value.into();
        for (name, mapped) in META_TYPE_MAPPINGS {
            if mapped == kind {
                self.raw.set(name, value.clone());
                break;
            }
        }
        self.standard.insert(kind, value);
    }

    /// Gets an extra metadata field (`vlc_meta_GetExtra`).
    pub fn get_extra(&self, key: &str) -> Option<&str> {
        self.extra.get(key).map(String::as_str)
    }

    /// Sets an extra metadata field (`vlc_meta_SetExtra`).
    pub fn set_extra(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key = key.into();
        let value = value.into();
        self.raw.set(key.clone(), value.clone());
        self.extra.insert(key, value);
    }

    /// Lists extra metadata field names (`vlc_meta_CopyExtraNames`).
    pub fn extra_names(&self) -> Vec<String> {
        self.extra.keys().cloned().collect()
    }
}

/// Input item info category (`info_category_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InfoCategory {
    pub name: String,
    pub hidden: bool,
    pub infos: Vec<(String, String)>,
}

impl InfoCategory {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            hidden: false,
            infos: Vec::new(),
        }
    }

    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    pub fn add_info(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.infos.push((name.into(), value.into()));
    }
}

/// Input playback statistics (`input_stats_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InputStats {
    pub read_packets: i64,
    pub read_bytes: i64,
    pub input_bitrate: f32,
    pub demux_read_packets: i64,
    pub demux_read_bytes: i64,
    pub demux_bitrate: f32,
    pub demux_corrupted: i64,
    pub demux_discontinuity: i64,
    pub decoded_audio: i64,
    pub decoded_video: i64,
    pub displayed_pictures: i64,
    pub late_pictures: i64,
    pub lost_pictures: i64,
    pub played_abuffers: i64,
    pub lost_abuffers: i64,
}

#[derive(Debug, Clone)]
struct InputItemInner {
    uri: String,
    name: String,
    duration: VlcTick,
    preparsed: bool,
    meta: Option<InputItemMeta>,
    stats: Option<InputStats>,
    categories: Vec<InfoCategory>,
}

/// Thread-safe, reference-counted input item handle (`input_item_t`).
#[derive(Debug, Clone)]
pub struct InputItem {
    inner: Arc<Mutex<InputItemInner>>,
}

impl InputItem {
    pub fn new(uri: impl Into<String>, name: impl Into<String>, duration: VlcTick) -> Self {
        Self {
            inner: Arc::new(Mutex::new(InputItemInner {
                uri: uri.into(),
                name: name.into(),
                duration,
                preparsed: false,
                meta: Some(InputItemMeta::new()),
                stats: None,
                categories: Vec::new(),
            })),
        }
    }

    pub fn is_preparsed(&self) -> VlcResult<bool> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("input_item lock poisoned".into()))?;
        Ok(guard.preparsed)
    }

    pub fn set_preparsed(&self, preparsed: bool) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("input_item lock poisoned".into()))?;
        guard.preparsed = preparsed;
        Ok(())
    }

    pub fn uri(&self) -> VlcResult<String> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("input_item lock poisoned".into()))?;
        Ok(guard.uri.clone())
    }

    pub fn name(&self) -> VlcResult<String> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("input_item lock poisoned".into()))?;
        Ok(guard.name.clone())
    }

    pub fn duration(&self) -> VlcResult<VlcTick> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("input_item lock poisoned".into()))?;
        Ok(guard.duration)
    }

    pub fn set_meta_by_name(&self, name: &str, value: &str) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("input_item lock poisoned".into()))?;
        let meta = guard.meta.get_or_insert_with(InputItemMeta::new);

        for (mapped_name, meta_type) in META_TYPE_MAPPINGS {
            if mapped_name.eq_ignore_ascii_case(name) {
                meta.set(meta_type, value);
                return Ok(());
            }
        }

        meta.set_extra(name, value);
        Ok(())
    }

    pub fn set_meta(&self, meta_type: VlcMetaType, value: &str) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("input_item lock poisoned".into()))?;
        let meta = guard.meta.get_or_insert_with(InputItemMeta::new);
        meta.set(meta_type, value);
        Ok(())
    }

    pub fn set_stats(&self, stats: Option<InputStats>) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("input_item lock poisoned".into()))?;
        guard.stats = stats;
        Ok(())
    }

    pub fn stats(&self) -> VlcResult<Option<InputStats>> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("input_item lock poisoned".into()))?;
        Ok(guard.stats.clone())
    }

    pub fn add_category(&self, category: InfoCategory) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("input_item lock poisoned".into()))?;
        guard.categories.push(category);
        Ok(())
    }

    /// Exports visible categories and their key/value pairs (`vlclua_input_item_info`).
    pub fn info(&self) -> VlcResult<BTreeMap<String, BTreeMap<String, String>>> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("input_item lock poisoned".into()))?;
        let mut out = BTreeMap::new();
        for cat in &guard.categories {
            if cat.is_hidden() {
                continue;
            }
            let mut entries = BTreeMap::new();
            for (k, v) in &cat.infos {
                entries.insert(k.clone(), v.clone());
            }
            out.insert(cat.name.clone(), entries);
        }
        Ok(out)
    }

    /// Exports metadata table (`vlclua_input_metas_internal`).
    pub fn metas(&self) -> VlcResult<BTreeMap<String, String>> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("input_item lock poisoned".into()))?;
        let mut table = BTreeMap::new();

        if let Some(filename) = extract_filename_from_uri(&guard.uri)? {
            table.insert("filename".to_string(), filename);
        }

        if let Some(meta) = &guard.meta {
            for (kind, key) in EXPORTED_META_FIELDS {
                if let Some(val) = meta.get(kind) {
                    table.insert(key.to_string(), val.to_string());
                }
            }
            for extra_key in meta.extra_names() {
                if let Some(val) = meta.get_extra(&extra_key) {
                    table.insert(extra_key, val.to_string());
                }
            }
        }

        Ok(table)
    }

    pub fn strong_count(&self) -> usize {
        Arc::strong_count(&self.inner)
    }
}

impl PartialEq for InputItem {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

impl Eq for InputItem {}

/// Seek origin (`enum vlc_player_whence`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlayerWhence {
    Absolute,
    Relative,
}

/// Seek precision (`enum vlc_player_seek_speed`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlayerSeekSpeed {
    Precise,
    Fast,
}

/// Track selection policy (`enum vlc_player_select_policy`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlayerSelectPolicy {
    Exclusive,
    Simultaneous,
}

/// Player media track descriptor (`struct vlc_player_track`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerTrack {
    pub es_id: i32,
    pub category: EsCategory,
    pub name: String,
    pub selected: bool,
}

/// Player title descriptor (`struct vlc_player_title`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerTitle {
    pub name: String,
    pub chapter_count: usize,
    pub selected_chapter: Option<usize>,
}

/// Associated external media entry (e.g. subtitle URI).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssociatedMedia {
    pub category: EsCategory,
    pub uri: String,
    pub autoselect: bool,
    pub notify: bool,
    pub detect_sub: bool,
}

/// Lightweight video output handle (`vout_thread_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoutHandle {
    pub id: u64,
}

/// Lightweight audio output handle (`audio_output_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AoutHandle {
    pub id: u64,
}

#[derive(Debug, Clone)]
struct PlayerInner {
    started: bool,
    titles: Vec<PlayerTitle>,
    selected_title: Option<usize>,
    time: VlcTick,
    position: f32,
    rate: f32,
    tracks: Vec<PlayerTrack>,
    audio_delay: VlcTick,
    subtitle_delay: VlcTick,
    current_media: Option<InputItem>,
    associated_media: Vec<AssociatedMedia>,
    next_frame_count: u64,
    vout: Option<VoutHandle>,
    aout: Option<AoutHandle>,
}

impl Default for PlayerInner {
    fn default() -> Self {
        Self {
            started: false,
            titles: Vec::new(),
            selected_title: None,
            time: VLC_TICK_INVALID,
            position: 0.0,
            rate: 1.0,
            tracks: Vec::new(),
            audio_delay: 0,
            subtitle_delay: 0,
            current_media: None,
            associated_media: Vec::new(),
            next_frame_count: 0,
            vout: Some(VoutHandle { id: 1 }),
            aout: Some(AoutHandle { id: 1 }),
        }
    }
}

/// Thread-safe player state matching `vlc_player_t`.
#[derive(Debug, Clone, Default)]
pub struct VlcPlayer {
    inner: Arc<Mutex<PlayerInner>>,
}

impl VlcPlayer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_started(&self, started: bool) -> VlcResult<()> {
        let mut g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        g.started = started;
        Ok(())
    }

    pub fn is_started(&self) -> VlcResult<bool> {
        let g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        Ok(g.started)
    }

    pub fn set_current_media(&self, item: Option<InputItem>) -> VlcResult<()> {
        let mut g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        g.current_media = item;
        Ok(())
    }

    pub fn current_media(&self) -> VlcResult<Option<InputItem>> {
        let g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        Ok(g.current_media.clone())
    }

    pub fn vout_hold(&self) -> VlcResult<Option<VoutHandle>> {
        let g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        Ok(g.vout.clone())
    }

    pub fn aout_hold(&self) -> VlcResult<Option<AoutHandle>> {
        let g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        Ok(g.aout.clone())
    }

    pub fn set_titles(&self, titles: Vec<PlayerTitle>, selected: Option<usize>) -> VlcResult<()> {
        let mut g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        g.titles = titles;
        g.selected_title = selected.filter(|&i| i < g.titles.len());
        Ok(())
    }

    pub fn selected_title_idx(&self) -> VlcResult<isize> {
        let g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        Ok(g.selected_title.map_or(-1, |idx| idx as isize))
    }

    pub fn titles_count(&self) -> VlcResult<usize> {
        let g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        Ok(g.titles.len())
    }

    pub fn select_next_title(&self) -> VlcResult<()> {
        let mut g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        if g.titles.is_empty() {
            return Ok(());
        }
        g.selected_title = match g.selected_title {
            None => Some(0),
            Some(idx) if idx + 1 < g.titles.len() => Some(idx + 1),
            Some(idx) => Some(idx),
        };
        Ok(())
    }

    pub fn select_prev_title(&self) -> VlcResult<()> {
        let mut g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        if let Some(idx) = g.selected_title {
            if idx > 0 {
                g.selected_title = Some(idx - 1);
            }
        }
        Ok(())
    }

    pub fn select_title_idx(&self, idx: isize) -> VlcResult<()> {
        let mut g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        if idx >= 0 && (idx as usize) < g.titles.len() {
            g.selected_title = Some(idx as usize);
        }
        Ok(())
    }

    pub fn selected_chapter_idx(&self) -> VlcResult<isize> {
        let g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        let Some(title_idx) = g.selected_title else {
            return Ok(-1);
        };
        let Some(title) = g.titles.get(title_idx) else {
            return Ok(-1);
        };
        Ok(title.selected_chapter.map_or(-1, |c| c as isize))
    }

    pub fn chapters_count(&self) -> VlcResult<usize> {
        let g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        let Some(title_idx) = g.selected_title else {
            return Ok(0);
        };
        Ok(g.titles.get(title_idx).map_or(0, |t| t.chapter_count))
    }

    pub fn select_next_chapter(&self) -> VlcResult<()> {
        let mut g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        let Some(title_idx) = g.selected_title else {
            return Ok(());
        };
        if let Some(title) = g.titles.get_mut(title_idx) {
            if title.chapter_count > 0 {
                title.selected_chapter = match title.selected_chapter {
                    None => Some(0),
                    Some(c) if c + 1 < title.chapter_count => Some(c + 1),
                    Some(c) => Some(c),
                };
            }
        }
        Ok(())
    }

    pub fn select_prev_chapter(&self) -> VlcResult<()> {
        let mut g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        let Some(title_idx) = g.selected_title else {
            return Ok(());
        };
        if let Some(title) = g.titles.get_mut(title_idx) {
            if let Some(c) = title.selected_chapter {
                if c > 0 {
                    title.selected_chapter = Some(c - 1);
                }
            }
        }
        Ok(())
    }

    pub fn select_chapter_idx(&self, idx: isize) -> VlcResult<()> {
        let mut g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        let Some(title_idx) = g.selected_title else {
            return Ok(());
        };
        if let Some(title) = g.titles.get_mut(title_idx) {
            if idx >= 0 && (idx as usize) < title.chapter_count {
                title.selected_chapter = Some(idx as usize);
            }
        }
        Ok(())
    }

    pub fn get_time(&self) -> VlcResult<VlcTick> {
        let g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        Ok(g.time)
    }

    pub fn get_position(&self) -> VlcResult<f32> {
        let g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        Ok(g.position)
    }

    pub fn get_rate(&self) -> VlcResult<f32> {
        let g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        Ok(g.rate)
    }

    pub fn change_rate(&self, rate: f32) -> VlcResult<()> {
        let mut g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        if rate.is_finite() && rate > 0.0 {
            g.rate = rate.clamp(0.03, 64.0);
        }
        Ok(())
    }

    pub fn increment_rate(&self) -> VlcResult<()> {
        let mut g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        g.rate = (g.rate * 1.5).clamp(0.03, 64.0);
        Ok(())
    }

    pub fn decrement_rate(&self) -> VlcResult<()> {
        let mut g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        g.rate = (g.rate / 1.5).clamp(0.03, 64.0);
        Ok(())
    }

    pub fn set_tracks(&self, tracks: Vec<PlayerTrack>) -> VlcResult<()> {
        let mut g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        g.tracks = tracks;
        Ok(())
    }

    pub fn tracks_by_category(&self, cat: EsCategory) -> VlcResult<Vec<PlayerTrack>> {
        let g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        Ok(g.tracks
            .iter()
            .filter(|t| t.category == cat)
            .cloned()
            .collect())
    }

    pub fn toggle_track(&self, cat: EsCategory, id: i32) -> VlcResult<()> {
        let mut g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        if id == -1 {
            for t in &mut g.tracks {
                if t.category == cat {
                    t.selected = false;
                }
            }
            return Ok(());
        }

        let target_selected = g
            .tracks
            .iter()
            .find(|t| t.category == cat && t.es_id == id)
            .map(|t| t.selected);

        let Some(was_selected) = target_selected else {
            return Ok(());
        };

        if was_selected {
            if let Some(t) = g
                .tracks
                .iter_mut()
                .find(|t| t.category == cat && t.es_id == id)
            {
                t.selected = false;
            }
        } else {
            for t in &mut g.tracks {
                if t.category == cat {
                    t.selected = t.es_id == id;
                }
            }
        }
        Ok(())
    }

    pub fn next_video_frame(&self) -> VlcResult<()> {
        let mut g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        g.next_frame_count = g.next_frame_count.saturating_add(1);
        Ok(())
    }

    pub fn next_frame_count(&self) -> VlcResult<u64> {
        let g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        Ok(g.next_frame_count)
    }

    pub fn seek_by_pos(
        &self,
        pos: f32,
        _speed: PlayerSeekSpeed,
        whence: PlayerWhence,
    ) -> VlcResult<()> {
        if !pos.is_finite() {
            return Ok(());
        }
        let mut g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        let next = match whence {
            PlayerWhence::Absolute => pos,
            PlayerWhence::Relative => g.position + pos,
        };
        g.position = next.clamp(0.0, 1.0);
        if let Some(media) = &g.current_media {
            if let Ok(dur) = media.duration() {
                if dur > 0 {
                    g.time = ((dur as f64) * (g.position as f64)).round() as VlcTick;
                }
            }
        }
        Ok(())
    }

    pub fn seek_by_time(
        &self,
        time: VlcTick,
        _speed: PlayerSeekSpeed,
        whence: PlayerWhence,
    ) -> VlcResult<()> {
        let mut g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        let base = if g.time == VLC_TICK_INVALID { 0 } else { g.time };
        let next = match whence {
            PlayerWhence::Absolute => time,
            PlayerWhence::Relative => base.saturating_add(time),
        };
        g.time = next.max(0);
        if let Some(media) = &g.current_media {
            if let Ok(dur) = media.duration() {
                if dur > 0 {
                    g.position = ((g.time as f64) / (dur as f64)).clamp(0.0, 1.0) as f32;
                }
            }
        }
        Ok(())
    }

    pub fn get_audio_delay(&self) -> VlcResult<VlcTick> {
        let g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        Ok(g.audio_delay)
    }

    pub fn set_audio_delay(&self, delay: VlcTick, whence: PlayerWhence) -> VlcResult<()> {
        let mut g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        g.audio_delay = match whence {
            PlayerWhence::Absolute => delay,
            PlayerWhence::Relative => g.audio_delay.saturating_add(delay),
        };
        Ok(())
    }

    pub fn get_subtitle_delay(&self) -> VlcResult<VlcTick> {
        let g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        Ok(g.subtitle_delay)
    }

    pub fn set_subtitle_delay(&self, delay: VlcTick, whence: PlayerWhence) -> VlcResult<()> {
        let mut g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        g.subtitle_delay = match whence {
            PlayerWhence::Absolute => delay,
            PlayerWhence::Relative => g.subtitle_delay.saturating_add(delay),
        };
        Ok(())
    }

    pub fn add_associated_media(
        &self,
        category: EsCategory,
        uri: impl Into<String>,
        autoselect: bool,
        notify: bool,
        detect_sub: bool,
    ) -> VlcResult<()> {
        let mut g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        g.associated_media.push(AssociatedMedia {
            category,
            uri: uri.into(),
            autoselect,
            notify,
            detect_sub,
        });
        Ok(())
    }

    pub fn associated_media(&self) -> VlcResult<Vec<AssociatedMedia>> {
        let g = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("player lock poisoned".into()))?;
        Ok(g.associated_media.clone())
    }
}

/// Lua value representation used by the ported Lua C bindings.
#[derive(Debug, Clone, PartialEq)]
pub enum LuaValue {
    Nil,
    Bool(bool),
    Integer(i64),
    Number(f64),
    String(String),
    Table(BTreeMap<String, LuaValue>),
    Array(Vec<LuaValue>),
    InputItem(InputItem),
}

/// Lua registry function entry (`luaL_Reg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LuaRegEntry {
    pub name: &'static str,
    pub symbol: &'static str,
}

/// Player binding registry (`vlclua_input_reg`).
pub const VLCLUA_INPUT_REG: &[LuaRegEntry] = &[
    LuaRegEntry { name: "is_playing", symbol: "vlclua_input_is_playing" },
    LuaRegEntry { name: "item", symbol: "vlclua_input_item_get_current" },
    LuaRegEntry { name: "add_subtitle", symbol: "vlclua_input_add_subtitle_path" },
    LuaRegEntry { name: "add_subtitle_mrl", symbol: "vlclua_input_add_subtitle_mrl" },
    LuaRegEntry { name: "get_title_index", symbol: "vlclua_player_get_title_index" },
    LuaRegEntry { name: "get_titles_count", symbol: "vlclua_player_get_titles_count" },
    LuaRegEntry { name: "title_next", symbol: "vlclua_player_title_next" },
    LuaRegEntry { name: "title_prev", symbol: "vlclua_player_title_prev" },
    LuaRegEntry { name: "title_goto", symbol: "vlclua_player_title_goto" },
    LuaRegEntry { name: "get_chapter_index", symbol: "vlclua_player_get_chapter_index" },
    LuaRegEntry { name: "get_chapters_count", symbol: "vlclua_player_get_chapters_count" },
    LuaRegEntry { name: "chapter_next", symbol: "vlclua_player_chapter_next" },
    LuaRegEntry { name: "chapter_prev", symbol: "vlclua_player_chapter_prev" },
    LuaRegEntry { name: "chapter_goto", symbol: "vlclua_player_chapter_goto" },
    LuaRegEntry { name: "get_time", symbol: "vlclua_player_get_time" },
    LuaRegEntry { name: "get_position", symbol: "vlclua_player_get_position" },
    LuaRegEntry { name: "get_rate", symbol: "vlclua_player_get_rate" },
    LuaRegEntry { name: "set_rate", symbol: "vlclua_player_set_rate" },
    LuaRegEntry { name: "increment_rate", symbol: "vlclua_player_increment_rate" },
    LuaRegEntry { name: "decrement_rate", symbol: "vlclua_player_decrement_rate" },
    LuaRegEntry { name: "get_video_tracks", symbol: "vlclua_player_get_video_tracks" },
    LuaRegEntry { name: "get_audio_tracks", symbol: "vlclua_player_get_audio_tracks" },
    LuaRegEntry { name: "get_spu_tracks", symbol: "vlclua_player_get_spu_tracks" },
    LuaRegEntry { name: "toggle_video_track", symbol: "vlclua_player_toggle_video_track" },
    LuaRegEntry { name: "toggle_audio_track", symbol: "vlclua_player_toggle_audio_track" },
    LuaRegEntry { name: "toggle_spu_track", symbol: "vlclua_player_toggle_spu_track" },
    LuaRegEntry { name: "next_video_frame", symbol: "vlclua_player_next_video_frame" },
    LuaRegEntry { name: "seek_by_pos_absolute", symbol: "vlclua_player_seek_by_pos_absolute" },
    LuaRegEntry { name: "seek_by_pos_relative", symbol: "vlclua_player_seek_by_pos_relative" },
    LuaRegEntry { name: "seek_by_time_absolute", symbol: "vlclua_player_seek_by_time_absolute" },
    LuaRegEntry { name: "seek_by_time_relative", symbol: "vlclua_player_seek_by_time_relative" },
    LuaRegEntry { name: "get_audio_delay", symbol: "vlclua_player_get_audio_delay" },
    LuaRegEntry { name: "set_audio_delay", symbol: "vlclua_player_set_audio_delay" },
    LuaRegEntry { name: "get_subtitle_delay", symbol: "vlclua_player_get_subtitle_delay" },
    LuaRegEntry { name: "set_subtitle_delay", symbol: "vlclua_player_set_subtitle_delay" },
];

/// Input-item userdata binding registry (`vlclua_input_item_reg`).
pub const VLCLUA_INPUT_ITEM_REG: &[LuaRegEntry] = &[
    LuaRegEntry { name: "is_preparsed", symbol: "vlclua_input_item_is_preparsed" },
    LuaRegEntry { name: "metas", symbol: "vlclua_input_item_metas" },
    LuaRegEntry { name: "set_meta", symbol: "vlclua_input_item_set_meta" },
    LuaRegEntry { name: "uri", symbol: "vlclua_input_item_uri" },
    LuaRegEntry { name: "name", symbol: "vlclua_input_item_name" },
    LuaRegEntry { name: "duration", symbol: "vlclua_input_item_duration" },
    LuaRegEntry { name: "stats", symbol: "vlclua_input_item_stats" },
    LuaRegEntry { name: "info", symbol: "vlclua_input_item_info" },
];

/// Execution state for Lua input/player bindings (`lua_State` equivalent).
#[derive(Debug, Clone, Default)]
pub struct LuaInputState {
    pub player: VlcPlayer,
    pub globals: BTreeMap<String, Vec<LuaRegEntry>>,
    pub bound_item: Option<InputItem>,
}

impl LuaInputState {
    pub fn new(player: VlcPlayer) -> Self {
        Self {
            player,
            globals: BTreeMap::new(),
            bound_item: None,
        }
    }
}

/// `vlclua_get_vout_internal`
pub fn vlclua_get_vout_internal(state: &LuaInputState) -> VlcResult<Option<VoutHandle>> {
    state.player.vout_hold()
}

/// `vlclua_get_aout_internal`
pub fn vlclua_get_aout_internal(state: &LuaInputState) -> VlcResult<Option<AoutHandle>> {
    state.player.aout_hold()
}

/// `vlclua_input_is_playing`
pub fn vlclua_input_is_playing(state: &LuaInputState) -> VlcResult<bool> {
    state.player.is_started()
}

/// `vlclua_player_get_title_index`
pub fn vlclua_player_get_title_index(state: &LuaInputState) -> VlcResult<isize> {
    state.player.selected_title_idx()
}

/// `vlclua_player_get_titles_count`
pub fn vlclua_player_get_titles_count(state: &LuaInputState) -> VlcResult<usize> {
    state.player.titles_count()
}

/// `vlclua_player_title_next`
pub fn vlclua_player_title_next(state: &LuaInputState) -> VlcResult<()> {
    state.player.select_next_title()
}

/// `vlclua_player_title_prev`
pub fn vlclua_player_title_prev(state: &LuaInputState) -> VlcResult<()> {
    state.player.select_prev_title()
}

/// `vlclua_player_title_goto`
pub fn vlclua_player_title_goto(state: &LuaInputState, idx: isize) -> VlcResult<()> {
    state.player.select_title_idx(idx)
}

/// `vlclua_player_get_chapter_index`
pub fn vlclua_player_get_chapter_index(state: &LuaInputState) -> VlcResult<isize> {
    state.player.selected_chapter_idx()
}

/// `vlclua_player_get_chapters_count`
pub fn vlclua_player_get_chapters_count(state: &LuaInputState) -> VlcResult<usize> {
    state.player.chapters_count()
}

/// `vlclua_player_chapter_next`
pub fn vlclua_player_chapter_next(state: &LuaInputState) -> VlcResult<()> {
    state.player.select_next_chapter()
}

/// `vlclua_player_chapter_prev`
pub fn vlclua_player_chapter_prev(state: &LuaInputState) -> VlcResult<()> {
    state.player.select_prev_chapter()
}

/// `vlclua_player_chapter_goto`
pub fn vlclua_player_chapter_goto(state: &LuaInputState, idx: isize) -> VlcResult<()> {
    state.player.select_chapter_idx(idx)
}

/// `vlclua_player_get_time` (returns microseconds).
pub fn vlclua_player_get_time(state: &LuaInputState) -> VlcResult<i64> {
    let time = state.player.get_time()?;
    Ok(us_from_vlc_tick(time))
}

/// `vlclua_player_get_position`
pub fn vlclua_player_get_position(state: &LuaInputState) -> VlcResult<f32> {
    state.player.get_position()
}

/// `vlclua_player_get_rate`
pub fn vlclua_player_get_rate(state: &LuaInputState) -> VlcResult<f32> {
    state.player.get_rate()
}

/// `vlclua_player_set_rate`
pub fn vlclua_player_set_rate(state: &LuaInputState, rate: f32) -> VlcResult<()> {
    state.player.change_rate(rate)
}

/// `vlclua_player_increment_rate`
pub fn vlclua_player_increment_rate(state: &LuaInputState) -> VlcResult<()> {
    state.player.increment_rate()
}

/// `vlclua_player_decrement_rate`
pub fn vlclua_player_decrement_rate(state: &LuaInputState) -> VlcResult<()> {
    state.player.decrement_rate()
}

fn tracks_to_lua_array(tracks: Vec<PlayerTrack>) -> LuaValue {
    let items = tracks
        .into_iter()
        .map(|track| {
            let mut tbl = BTreeMap::new();
            tbl.insert("id".to_string(), LuaValue::Integer(track.es_id as i64));
            tbl.insert("name".to_string(), LuaValue::String(track.name));
            tbl.insert("selected".to_string(), LuaValue::Bool(track.selected));
            LuaValue::Table(tbl)
        })
        .collect();
    LuaValue::Array(items)
}

/// `vlclua_player_get_tracks_`
pub fn vlclua_player_get_tracks(state: &LuaInputState, cat: EsCategory) -> VlcResult<LuaValue> {
    let tracks = state.player.tracks_by_category(cat)?;
    Ok(tracks_to_lua_array(tracks))
}

/// `vlclua_player_get_video_tracks`
pub fn vlclua_player_get_video_tracks(state: &LuaInputState) -> VlcResult<LuaValue> {
    vlclua_player_get_tracks(state, EsCategory::Video)
}

/// `vlclua_player_get_audio_tracks`
pub fn vlclua_player_get_audio_tracks(state: &LuaInputState) -> VlcResult<LuaValue> {
    vlclua_player_get_tracks(state, EsCategory::Audio)
}

/// `vlclua_player_get_spu_tracks`
pub fn vlclua_player_get_spu_tracks(state: &LuaInputState) -> VlcResult<LuaValue> {
    vlclua_player_get_tracks(state, EsCategory::Spu)
}

/// `vlclua_player_toggle_video_track`
pub fn vlclua_player_toggle_video_track(state: &LuaInputState, id: i32) -> VlcResult<()> {
    state.player.toggle_track(EsCategory::Video, id)
}

/// `vlclua_player_toggle_audio_track`
pub fn vlclua_player_toggle_audio_track(state: &LuaInputState, id: i32) -> VlcResult<()> {
    state.player.toggle_track(EsCategory::Audio, id)
}

/// `vlclua_player_toggle_spu_track`
pub fn vlclua_player_toggle_spu_track(state: &LuaInputState, id: i32) -> VlcResult<()> {
    state.player.toggle_track(EsCategory::Spu, id)
}

/// `vlclua_player_next_video_frame`
pub fn vlclua_player_next_video_frame(state: &LuaInputState) -> VlcResult<()> {
    state.player.next_video_frame()
}

/// `vlclua_player_seek_by_pos_absolute`
pub fn vlclua_player_seek_by_pos_absolute(state: &LuaInputState, position: f32) -> VlcResult<()> {
    state
        .player
        .seek_by_pos(position, PlayerSeekSpeed::Precise, PlayerWhence::Absolute)
}

/// `vlclua_player_seek_by_pos_relative`
pub fn vlclua_player_seek_by_pos_relative(state: &LuaInputState, position: f32) -> VlcResult<()> {
    state
        .player
        .seek_by_pos(position, PlayerSeekSpeed::Precise, PlayerWhence::Relative)
}

/// `vlclua_player_seek_by_time_absolute`
pub fn vlclua_player_seek_by_time_absolute(state: &LuaInputState, usec: i64) -> VlcResult<()> {
    state.player.seek_by_time(
        vlc_tick_from_us(usec),
        PlayerSeekSpeed::Precise,
        PlayerWhence::Absolute,
    )
}

/// `vlclua_player_seek_by_time_relative`
pub fn vlclua_player_seek_by_time_relative(state: &LuaInputState, usec: i64) -> VlcResult<()> {
    state.player.seek_by_time(
        vlc_tick_from_us(usec),
        PlayerSeekSpeed::Precise,
        PlayerWhence::Relative,
    )
}

/// `vlclua_player_get_audio_delay`
pub fn vlclua_player_get_audio_delay(state: &LuaInputState) -> VlcResult<f64> {
    let delay = state.player.get_audio_delay()?;
    Ok(secf_from_vlc_tick(delay))
}

/// `vlclua_player_set_audio_delay`
pub fn vlclua_player_set_audio_delay(state: &LuaInputState, delay_sec: f64) -> VlcResult<()> {
    state
        .player
        .set_audio_delay(vlc_tick_from_secf(delay_sec), PlayerWhence::Absolute)
}

/// `vlclua_player_get_subtitle_delay`
pub fn vlclua_player_get_subtitle_delay(state: &LuaInputState) -> VlcResult<f64> {
    let delay = state.player.get_subtitle_delay()?;
    Ok(secf_from_vlc_tick(delay))
}

/// `vlclua_player_set_subtitle_delay`
pub fn vlclua_player_set_subtitle_delay(state: &LuaInputState, delay_sec: f64) -> VlcResult<()> {
    state
        .player
        .set_subtitle_delay(vlc_tick_from_secf(delay_sec), PlayerWhence::Absolute)
}

/// `vlclua_input_add_subtitle_path` / `vlclua_input_add_subtitle_mrl`
pub fn vlclua_input_add_subtitle(
    state: &LuaInputState,
    sub: &str,
    is_path: bool,
    autoselect: bool,
) -> VlcResult<()> {
    let uri = if is_path {
        vlc_path2uri(sub, None)
    } else {
        sub.to_string()
    };
    state
        .player
        .add_associated_media(EsCategory::Spu, uri, autoselect, true, false)
}

/// `vlclua_input_add_subtitle_path`
pub fn vlclua_input_add_subtitle_path(
    state: &LuaInputState,
    path: &str,
    autoselect: bool,
) -> VlcResult<()> {
    vlclua_input_add_subtitle(state, path, true, autoselect)
}

/// `vlclua_input_add_subtitle_mrl`
pub fn vlclua_input_add_subtitle_mrl(
    state: &LuaInputState,
    mrl: &str,
    autoselect: bool,
) -> VlcResult<()> {
    vlclua_input_add_subtitle(state, mrl, false, autoselect)
}

/// `vlclua_input_item_get_current`
pub fn vlclua_input_item_get_current(state: &LuaInputState) -> VlcResult<Option<InputItem>> {
    state.player.current_media()
}

/// `vlclua_input_item_is_preparsed`
pub fn vlclua_input_item_is_preparsed(item: &InputItem) -> VlcResult<bool> {
    item.is_preparsed()
}

/// `vlclua_input_item_uri`
pub fn vlclua_input_item_uri(item: &InputItem) -> VlcResult<String> {
    item.uri()
}

/// `vlclua_input_item_name`
pub fn vlclua_input_item_name(item: &InputItem) -> VlcResult<String> {
    item.name()
}

/// `vlclua_input_item_duration` (returns seconds as `f64`).
pub fn vlclua_input_item_duration(item: &InputItem) -> VlcResult<f64> {
    let dur = item.duration()?;
    Ok(secf_from_vlc_tick(dur))
}

/// `vlclua_input_item_metas`
pub fn vlclua_input_item_metas(item: Option<&InputItem>) -> VlcResult<LuaValue> {
    let Some(item) = item else {
        return Ok(LuaValue::Nil);
    };
    let metas = item.metas()?;
    let mut table = BTreeMap::new();
    for (k, v) in metas {
        table.insert(k, LuaValue::String(v));
    }
    Ok(LuaValue::Table(table))
}

/// `vlclua_input_item_set_meta`
pub fn vlclua_input_item_set_meta(item: &InputItem, name: &str, value: &str) -> VlcResult<()> {
    item.set_meta_by_name(name, value)
}

/// `vlclua_input_item_stats`
pub fn vlclua_input_item_stats(item: Option<&InputItem>) -> VlcResult<LuaValue> {
    let mut table = BTreeMap::new();
    let Some(item) = item else {
        return Ok(LuaValue::Table(table));
    };
    if let Some(stats) = item.stats()? {
        table.insert("read_packets".to_string(), LuaValue::Integer(stats.read_packets));
        table.insert("read_bytes".to_string(), LuaValue::Integer(stats.read_bytes));
        table.insert("input_bitrate".to_string(), LuaValue::Number(stats.input_bitrate as f64));
        table.insert("demux_read_packets".to_string(), LuaValue::Integer(stats.demux_read_packets));
        table.insert("demux_read_bytes".to_string(), LuaValue::Integer(stats.demux_read_bytes));
        table.insert("demux_bitrate".to_string(), LuaValue::Number(stats.demux_bitrate as f64));
        table.insert("demux_corrupted".to_string(), LuaValue::Integer(stats.demux_corrupted));
        table.insert(
            "demux_discontinuity".to_string(),
            LuaValue::Integer(stats.demux_discontinuity),
        );
        table.insert("decoded_audio".to_string(), LuaValue::Integer(stats.decoded_audio));
        table.insert("decoded_video".to_string(), LuaValue::Integer(stats.decoded_video));
        table.insert(
            "displayed_pictures".to_string(),
            LuaValue::Integer(stats.displayed_pictures),
        );
        table.insert("late_pictures".to_string(), LuaValue::Integer(stats.late_pictures));
        table.insert("lost_pictures".to_string(), LuaValue::Integer(stats.lost_pictures));
        table.insert("played_abuffers".to_string(), LuaValue::Integer(stats.played_abuffers));
        table.insert("lost_abuffers".to_string(), LuaValue::Integer(stats.lost_abuffers));
    }
    Ok(LuaValue::Table(table))
}

/// `vlclua_input_item_info`
pub fn vlclua_input_item_info(item: &InputItem) -> VlcResult<LuaValue> {
    let info = item.info()?;
    let mut root = BTreeMap::new();
    for (cat_name, entries) in info {
        let mut cat_tbl = BTreeMap::new();
        for (k, v) in entries {
            cat_tbl.insert(k, LuaValue::String(v));
        }
        root.insert(cat_name, LuaValue::Table(cat_tbl));
    }
    Ok(LuaValue::Table(root))
}

/// `luaopen_input` — registers the `player` table into the Lua state.
pub fn luaopen_input(state: &mut LuaInputState) {
    state
        .globals
        .insert("player".to_string(), VLCLUA_INPUT_REG.to_vec());
}

/// `vlclua_input_item_get` — holds an `InputItem` and associates its metatable methods.
pub fn vlclua_input_item_get(state: &mut LuaInputState, item: &InputItem) -> LuaValue {
    let held = item.clone();
    state
        .globals
        .insert("input_item".to_string(), VLCLUA_INPUT_ITEM_REG.to_vec());
    LuaValue::InputItem(held)
}

/// `luaopen_input_item` — binds the given `InputItem` under `"item"`.
pub fn luaopen_input_item(state: &mut LuaInputState, item: &InputItem) {
    let _ = vlclua_input_item_get(state, item);
    state.bound_item = Some(item.clone());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_meta_table_and_uri_filename_decoding() {
        assert_eq!(META_TYPE_MAPPINGS.len(), VLC_META_TYPE_COUNT);

        let item = InputItem::new(
            "file:///media/My%20Movie%20%282026%29.mkv/",
            "My Movie",
            vlc_tick_from_sec(125),
        );
        vlclua_input_item_set_meta(&item, "TITLE", "Neon Horizon").unwrap();
        vlclua_input_item_set_meta(&item, "NOW_PLAYING", "Scene 1").unwrap();
        vlclua_input_item_set_meta(&item, "custom_tag", "hdr10").unwrap();

        let LuaValue::Table(metas) = vlclua_input_item_metas(Some(&item)).unwrap() else {
            panic!("expected table");
        };
        assert_eq!(
            metas.get("filename"),
            Some(&LuaValue::String("My Movie (2026).mkv".to_string()))
        );
        assert_eq!(
            metas.get("title"),
            Some(&LuaValue::String("Neon Horizon".to_string()))
        );
        assert_eq!(
            metas.get("now_playing"),
            Some(&LuaValue::String("Scene 1".to_string()))
        );
        assert_eq!(
            metas.get("custom_tag"),
            Some(&LuaValue::String("hdr10".to_string()))
        );
        assert!((vlclua_input_item_duration(&item).unwrap() - 125.0).abs() < 1e-6);
    }

    #[test]
    fn test_player_tracks_and_exclusive_toggle() {
        let player = VlcPlayer::new();
        player
            .set_tracks(vec![
                PlayerTrack {
                    es_id: 1,
                    category: EsCategory::Audio,
                    name: "English".into(),
                    selected: true,
                },
                PlayerTrack {
                    es_id: 2,
                    category: EsCategory::Audio,
                    name: "Japanese".into(),
                    selected: false,
                },
                PlayerTrack {
                    es_id: 10,
                    category: EsCategory::Video,
                    name: "HEVC".into(),
                    selected: true,
                },
            ])
            .unwrap();

        let state = LuaInputState::new(player);
        vlclua_player_toggle_audio_track(&state, 2).unwrap();
        let LuaValue::Array(audio) = vlclua_player_get_audio_tracks(&state).unwrap() else {
            panic!("expected track array");
        };
        assert_eq!(audio.len(), 2);
        if let LuaValue::Table(first) = &audio[0] {
            assert_eq!(first.get("selected"), Some(&LuaValue::Bool(false)));
        }
        if let LuaValue::Table(second) = &audio[1] {
            assert_eq!(second.get("selected"), Some(&LuaValue::Bool(true)));
        }

        // Passing -1 unselects all tracks in the category.
        vlclua_player_toggle_audio_track(&state, -1).unwrap();
        let tracks = state.player.tracks_by_category(EsCategory::Audio).unwrap();
        assert!(tracks.iter().all(|t| !t.selected));
    }

    #[test]
    fn test_player_seek_delay_and_titles_chapters() {
        let player = VlcPlayer::new();
        let item = InputItem::new("https://example.org/video.mp4", "Clip", vlc_tick_from_sec(100));
        player.set_current_media(Some(item)).unwrap();
        player
            .set_titles(
                vec![
                    PlayerTitle {
                        name: "Title 0".into(),
                        chapter_count: 3,
                        selected_chapter: Some(0),
                    },
                    PlayerTitle {
                        name: "Title 1".into(),
                        chapter_count: 2,
                        selected_chapter: None,
                    },
                ],
                Some(0),
            )
            .unwrap();

        let mut state = LuaInputState::new(player);
        luaopen_input(&mut state);
        assert_eq!(state.globals.get("player").map(|v| v.len()), Some(35));

        vlclua_player_chapter_next(&state).unwrap();
        assert_eq!(vlclua_player_get_chapter_index(&state).unwrap(), 1);
        vlclua_player_title_next(&state).unwrap();
        assert_eq!(vlclua_player_get_title_index(&state).unwrap(), 1);

        vlclua_player_seek_by_pos_absolute(&state, 0.25).unwrap();
        assert_eq!(vlclua_player_get_time(&state).unwrap(), 25_000_000);
        vlclua_player_seek_by_time_relative(&state, 10_000_000).unwrap();
        assert_eq!(vlclua_player_get_time(&state).unwrap(), 35_000_000);
        assert!((vlclua_player_get_position(&state).unwrap() - 0.35).abs() < 1e-4);

        vlclua_player_set_audio_delay(&state, 0.25).unwrap();
        vlclua_player_set_subtitle_delay(&state, -1.5).unwrap();
        assert!((vlclua_player_get_audio_delay(&state).unwrap() - 0.25).abs() < 1e-6);
        assert!((vlclua_player_get_subtitle_delay(&state).unwrap() + 1.5).abs() < 1e-6);
    }

    #[test]
    fn test_item_info_stats_and_subtitle_uri() {
        let item = InputItem::new("file:///tmp/movie.mkv", "Movie", vlc_tick_from_sec(60));
        let mut vis = InfoCategory::new("Stream 0");
        vis.add_info("Codec", "H264");
        let mut hidden = InfoCategory::new("Internal");
        hidden.hidden = true;
        hidden.add_info("Secret", "Hidden");
        item.add_category(vis).unwrap();
        item.add_category(hidden).unwrap();

        item.set_stats(Some(InputStats {
            read_packets: 42,
            input_bitrate: 1.5,
            ..InputStats::default()
        }))
        .unwrap();

        let LuaValue::Table(info_tbl) = vlclua_input_item_info(&item).unwrap() else {
            panic!("expected info table");
        };
        assert!(info_tbl.contains_key("Stream 0"));
        assert!(!info_tbl.contains_key("Internal"));

        let LuaValue::Table(stats_tbl) = vlclua_input_item_stats(Some(&item)).unwrap() else {
            panic!("expected stats table");
        };
        assert_eq!(stats_tbl.get("read_packets"), Some(&LuaValue::Integer(42)));

        let mut state = LuaInputState::new(VlcPlayer::new());
        let held_val = vlclua_input_item_get(&mut state, &item);
        assert_eq!(held_val, LuaValue::InputItem(item.clone()));
        let other = InputItem::new("file:///tmp/movie.mkv", "Movie", vlc_tick_from_sec(60));
        assert_ne!(held_val, LuaValue::InputItem(other));

        luaopen_input_item(&mut state, &item);
        assert_eq!(state.bound_item.as_ref(), Some(&item));

        vlclua_input_add_subtitle_path(&state, "C:\\subs\\my sub.srt", true).unwrap();
        let assoc = state.player.associated_media().unwrap();
        assert_eq!(assoc.len(), 1);
        assert_eq!(assoc[0].uri, "file:///C:/subs/my%20sub.srt");
        assert!(assoc[0].autoselect);
    }
}
