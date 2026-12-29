//! Pure-Rust port of `videolan/vlc` `src/input/item.c` (and its directly
//! coupled contracts from `include/vlc_input_item.h`, `include/vlc_meta.h`,
//! `include/vlc_epg.h`, `src/input/item.h`, and `src/input/info.h`).
//!
//! Upstream source: `src/input/item.c` (~1876 LOC)
//! Copyright (C) 1998-2004 VLC authors and VideoLAN
//! Authors: Clément Stenac <zorglub@videolan.org>
//!
//! License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//! / GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::any::Any;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::MAIN_SEPARATOR;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Dummy URI used for node/directory items (`INPUT_ITEM_URI_NOP`).
pub const INPUT_ITEM_URI_NOP: &str = "vlc://nop";

/// Placeholder duration for items with no known duration at creation (`INPUT_DURATION_UNSET`).
pub const INPUT_DURATION_UNSET: VlcTick = VLC_TICK_INVALID;

/// Item with a known indefinite duration, e.g. live/continuous source (`INPUT_DURATION_INDEFINITE`).
pub const INPUT_DURATION_INDEFINITE: VlcTick = -1;

/// Default record filename prefix (`INPUT_RECORD_PREFIX`).
pub const INPUT_RECORD_PREFIX: &str = "vlc-record-%Y-%m-%d-%Hh%Mm%Ss-$ N-$ p";

/// Meta status bitflags (`vlc_meta_status_e`).
pub const ITEM_PREPARSED: i32 = 1;
pub const ITEM_ART_FETCHED: i32 = 2;
pub const ITEM_ART_NOTFOUND: i32 = 4;

/// Number of standard metadata keys (`VLC_META_TYPE_COUNT`).
pub const VLC_META_TYPE_COUNT: usize = 28;

/// Input option flags (`enum input_item_option_e`).
pub const VLC_INPUT_OPTION_TRUSTED: u32 = 0x2;
pub const VLC_INPUT_OPTION_UNIQUE: u32 = 0x100;

/// Sorted master media file extensions (`MASTER_EXTENSIONS`).
pub const MASTER_EXTENSIONS: &[&str] = &[
    "asf", "avi", "divx", "f4v", "flv", "m1v", "m2v", "m4v", "mkv", "mov", "mp2", "mp2v", "mp4",
    "mp4v", "mpe", "mpeg", "mpeg1", "mpeg2", "mpeg4", "mpg", "mpv2", "mxf", "ogv", "ogx", "ps",
    "vro", "webm", "wmv", "wtv",
];

/// Sorted subtitle slave file extensions (`SLAVE_SPU_EXTENSIONS`).
pub const SLAVE_SPU_EXTENSIONS: &[&str] = &[
    "aqt", "ass", "cdg", "dks", "idx", "jss", "mpl2", "mpsub", "pjs", "psb", "rt", "sami", "sbv",
    "scc", "smi", "srt", "ssa", "stl", "sub", "tt", "ttml", "usf", "vtt", "webvtt",
];

/// Sorted audio slave file extensions (`SLAVE_AUDIO_EXTENSIONS`).
pub const SLAVE_AUDIO_EXTENSIONS: &[&str] = &[
    "aac", "ac3", "dts", "dtshd", "eac3", "flac", "m4a", "mp3", "pcm",
];

/// Input item types (`enum input_item_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum InputItemType {
    #[default]
    Unknown = 0,
    File = 1,
    Directory = 2,
    Disc = 3,
    Card = 4,
    Stream = 5,
    Playlist = 6,
    Node = 7,
}

/// Network classification hint (`enum input_item_net_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum InputItemNetType {
    #[default]
    Unknown = 0,
    Net = 1,
    Local = 2,
}

/// Slave media type (`enum slave_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum SlaveType {
    Spu = 0,
    Generic = 1,
}

/// Slave match priority (`enum slave_priority`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(u8)]
pub enum SlavePriority {
    MatchNone = 1,
    MatchRight = 2,
    MatchLeft = 3,
    MatchAll = 4,
    User = 5,
}

impl SlavePriority {
    pub fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            1 => Some(Self::MatchNone),
            2 => Some(Self::MatchRight),
            3 => Some(Self::MatchLeft),
            4 => Some(Self::MatchAll),
            5 => Some(Self::User),
            _ => None,
        }
    }
}

/// Standard VLC metadata fields (`enum vlc_meta_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(usize)]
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

impl VlcMetaType {
    pub const ALL: [Self; VLC_META_TYPE_COUNT] = [
        Self::Title,
        Self::Artist,
        Self::Genre,
        Self::Copyright,
        Self::Album,
        Self::TrackNumber,
        Self::Description,
        Self::Rating,
        Self::Date,
        Self::Setting,
        Self::Url,
        Self::Language,
        Self::NowPlaying,
        Self::EsNowPlaying,
        Self::Publisher,
        Self::EncodedBy,
        Self::ArtworkUrl,
        Self::TrackId,
        Self::TrackTotal,
        Self::Director,
        Self::Season,
        Self::Episode,
        Self::ShowName,
        Self::Actors,
        Self::AlbumArtist,
        Self::DiscNumber,
        Self::DiscTotal,
        Self::Compilation,
    ];

    /// POSIX metadata key string matching `vlc_meta_TypeToString`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Title => "Title",
            Self::Artist => "Artist",
            Self::Genre => "Genre",
            Self::Copyright => "Copyright",
            Self::Album => "Album",
            Self::TrackNumber => "Track number",
            Self::Description => "Description",
            Self::Rating => "Rating",
            Self::Date => "Date",
            Self::Setting => "Setting",
            Self::Url => "URL",
            Self::Language => "Language",
            Self::NowPlaying => "Now Playing",
            Self::EsNowPlaying => "Now Playing",
            Self::Publisher => "Publisher",
            Self::EncodedBy => "Encoded by",
            Self::ArtworkUrl => "Artwork URL",
            Self::TrackId => "Track ID",
            Self::TrackTotal => "Number of Tracks",
            Self::Director => "Director",
            Self::Season => "Season",
            Self::Episode => "Episode",
            Self::ShowName => "Show Name",
            Self::Actors => "Actors",
            Self::AlbumArtist => "Album Artist",
            Self::DiscNumber => "Disc number",
            Self::DiscTotal => "Total disc number",
            Self::Compilation => "Compilation",
        }
    }
}

/// Metadata priority (`vlc_meta_priority_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
#[repr(u8)]
pub enum VlcMetaPriority {
    #[default]
    Basic = 0,
    Playlist = 1,
    Inband = 2,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct MetaValueEntry {
    priority: VlcMetaPriority,
    value: Option<String>,
}

/// Priority-aware metadata container (`vlc_meta_t` semantics for `input_item_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItemMeta {
    fields: [MetaValueEntry; VLC_META_TYPE_COUNT],
    extra_tags: HashMap<String, (VlcMetaPriority, String)>,
    status: i32,
}

impl Default for InputItemMeta {
    fn default() -> Self {
        Self::new()
    }
}

impl InputItemMeta {
    pub fn new() -> Self {
        Self {
            fields: std::array::from_fn(|_| MetaValueEntry::default()),
            extra_tags: HashMap::new(),
            status: 0,
        }
    }

    pub fn status(&self) -> i32 {
        self.status
    }

    pub fn set_status(&mut self, status: i32) {
        self.status = status;
    }

    pub fn set(&mut self, meta_type: VlcMetaType, value: Option<&str>) {
        self.set_with_priority(meta_type, value, VlcMetaPriority::Basic);
    }

    pub fn set_with_priority(
        &mut self,
        meta_type: VlcMetaType,
        value: Option<&str>,
        priority: VlcMetaPriority,
    ) {
        let slot = &mut self.fields[meta_type as usize];
        slot.value = value.map(ToOwned::to_owned);
        slot.priority = priority;
    }

    pub fn get(&self, meta_type: VlcMetaType) -> Option<&str> {
        self.fields[meta_type as usize].value.as_deref()
    }

    pub fn get_with_priority(&self, meta_type: VlcMetaType) -> (Option<&str>, VlcMetaPriority) {
        let slot = &self.fields[meta_type as usize];
        (slot.value.as_deref(), slot.priority)
    }

    pub fn set_extra(&mut self, name: &str, value: Option<&str>) {
        self.set_extra_with_priority(name, value, VlcMetaPriority::Basic);
    }

    pub fn set_extra_with_priority(
        &mut self,
        name: &str,
        value: Option<&str>,
        priority: VlcMetaPriority,
    ) {
        self.extra_tags.remove(name);
        if let Some(val) = value {
            self.extra_tags
                .insert(name.to_owned(), (priority, val.to_owned()));
        }
    }

    pub fn get_extra(&self, name: &str) -> Option<&str> {
        self.extra_tags.get(name).map(|(_, v)| v.as_str())
    }

    pub fn get_extra_with_priority(&self, name: &str) -> Option<(&str, VlcMetaPriority)> {
        self.extra_tags.get(name).map(|(p, v)| (v.as_str(), *p))
    }

    pub fn extra_count(&self) -> usize {
        self.extra_tags.len()
    }

    pub fn copy_extra_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.extra_tags.keys().cloned().collect();
        names.sort();
        names
    }

    /// Merge metadata from `src` into `self` (`vlc_meta_Merge`).
    pub fn merge(&mut self, src: &Self) {
        for i in 0..VLC_META_TYPE_COUNT {
            if let Some(src_val) = &src.fields[i].value {
                if src.fields[i].priority >= self.fields[i].priority {
                    self.fields[i].value = Some(src_val.clone());
                    self.fields[i].priority = src.fields[i].priority;
                }
            }
        }
        for (k, (src_prio, src_val)) in &src.extra_tags {
            if let Some((dst_prio, _)) = self.extra_tags.get(k) {
                if *src_prio < *dst_prio {
                    continue;
                }
            }
            self.extra_tags
                .insert(k.clone(), (*src_prio, src_val.clone()));
        }
        self.status |= src.status;
    }

    /// Snapshot standard and extra fields into `crate::prelude::VlcMeta`.
    pub fn to_prelude_meta(&self) -> VlcMeta {
        let mut out = VlcMeta::new();
        for mt in VlcMetaType::ALL {
            if let Some(val) = self.get(mt) {
                out.set(mt.as_str(), val);
            }
        }
        for (k, (_, v)) in &self.extra_tags {
            out.set(k.as_str(), v.as_str());
        }
        out
    }
}

/// Key-value metadata info entry (`struct info_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InfoEntry {
    pub name: String,
    pub value: Option<String>,
}

impl InfoEntry {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: None,
        }
    }
}

/// Categorized info table (`struct info_category_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InfoCategory {
    pub name: String,
    pub infos: Vec<InfoEntry>,
}

impl InfoCategory {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            infos: Vec::new(),
        }
    }

    /// Hidden categories start with `'.'` (`info_category_IsHidden`).
    pub fn is_hidden(&self) -> bool {
        self.name.starts_with('.')
    }

    pub fn find_info(&self, name: &str) -> Option<&InfoEntry> {
        self.infos.iter().find(|info| info.name == name)
    }

    pub fn find_info_mut(&mut self, name: &str) -> Option<&mut InfoEntry> {
        self.infos.iter_mut().find(|info| info.name == name)
    }

    pub fn add_info(&mut self, name: &str, value: impl Into<String>) {
        let val = value.into();
        if let Some(existing) = self.find_info_mut(name) {
            existing.value = Some(val);
        } else {
            self.infos.push(InfoEntry {
                name: name.to_owned(),
                value: Some(val),
            });
        }
    }

    pub fn replace_info(&mut self, info: InfoEntry) {
        if let Some(pos) = self.infos.iter().position(|e| e.name == info.name) {
            self.infos.remove(pos);
        }
        self.infos.push(info);
    }

    pub fn delete_info(&mut self, name: &str) -> VlcResult<()> {
        if let Some(pos) = self.infos.iter().position(|e| e.name == name) {
            self.infos.remove(pos);
            Ok(())
        } else {
            Err(VlcError::NotFound(name.to_owned()))
        }
    }
}

/// EPG description key-value pair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpgDescriptionItem {
    pub key: String,
    pub value: String,
}

/// EPG event (`vlc_epg_event_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcEpgEvent {
    pub start: i64,
    pub duration: u32,
    pub id: u16,
    pub name: Option<String>,
    pub short_description: Option<String>,
    pub description: Option<String>,
    pub description_items: Vec<EpgDescriptionItem>,
    pub rating: u8,
}

impl VlcEpgEvent {
    pub fn new(id: u16, start: i64, duration: u32) -> Self {
        Self {
            start,
            duration,
            id,
            name: None,
            short_description: None,
            description: None,
            description_items: Vec::new(),
            rating: 0,
        }
    }
}

/// EPG table (`vlc_epg_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcEpg {
    pub name: Option<String>,
    pub id: u32,
    pub source_id: u16,
    pub events: Vec<VlcEpgEvent>,
    pub present: bool,
    pub current_index: Option<usize>,
}

impl VlcEpg {
    pub fn new(id: u32, source_id: u16) -> Self {
        Self {
            name: None,
            id,
            source_id,
            events: Vec::new(),
            present: false,
            current_index: None,
        }
    }

    pub fn add_event(&mut self, event: VlcEpgEvent) {
        self.events.push(event);
    }

    pub fn set_current(&mut self, start: i64) {
        self.current_index = self.events.iter().position(|e| e.start == start);
    }

    pub fn current(&self) -> Option<&VlcEpgEvent> {
        self.current_index.and_then(|idx| self.events.get(idx))
    }
}

/// Input runtime statistics (`struct input_stats_t`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct InputStats {
    pub read_packets: u64,
    pub read_bytes: u64,
    pub input_bitrate: f32,
    pub demux_read_packets: u64,
    pub demux_read_bytes: u64,
    pub demux_bitrate: f32,
    pub demux_corrupted: u64,
    pub demux_discontinuity: u64,
    pub decoded_audio: u64,
    pub decoded_video: u64,
    pub displayed_pictures: u64,
    pub late_pictures: u64,
    pub lost_pictures: u64,
    pub played_abuffers: u64,
    pub lost_abuffers: u64,
}

/// Elementary stream format descriptor (`es_format_t` subset needed by `input_item_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub priority: i32,
    pub bitrate: u32,
    pub profile: i32,
    pub level: i32,
    pub language: Option<String>,
    pub description: Option<String>,
    pub extra: Vec<u8>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self::new(EsCategory::Unknown, VlcFourcc(0))
    }
}

impl EsFormat {
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            original_fourcc: VlcFourcc(0),
            id: -1,
            group: -1,
            priority: 0,
            bitrate: 0,
            profile: -1,
            level: -1,
            language: None,
            description: None,
            extra: Vec::new(),
        }
    }
}

/// Track entry in `input_item_t::es_vec` (`struct input_item_es`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputItemEs {
    pub es: EsFormat,
    pub id: String,
    pub id_stable: bool,
}

/// Slave resource entry (`struct input_item_slave`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItemSlave {
    pub slave_type: SlaveType,
    pub priority: SlavePriority,
    pub forced: bool,
    pub uri: String,
}

impl InputItemSlave {
    /// Creates a new slave (`input_item_slave_New`).
    pub fn new(uri: impl Into<String>, slave_type: SlaveType, priority: SlavePriority) -> Self {
        Self {
            slave_type,
            priority,
            forced: false,
            uri: uri.into(),
        }
    }

    /// Determines slave type by filename extension (`input_item_slave_GetType`).
    pub fn get_type(filename: &str) -> Option<SlaveType> {
        input_item_slave_get_type(filename)
    }
}

/// Input option entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputOption {
    pub option: String,
    pub flags: u32,
}

/// Opaque variable entry attached to an `InputItem` (`struct input_item_opaque`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputItemOpaque {
    pub name: String,
    pub value: VlcValue,
}

/// Parsed URL components matching `struct vlc_url_t` needs in `input_item_SetURI`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ParsedUrl {
    pub protocol: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub host: Option<String>,
    pub port: u16,
    pub path: Option<String>,
    pub option: Option<String>,
    pub fragment: Option<String>,
}

impl ParsedUrl {
    /// Lightweight RFC 3986 URI splitter mirroring `vlc_UrlParse` fields used in `item.c`.
    pub fn parse(uri: &str) -> Option<Self> {
        let mut out = Self::default();
        let (base, frag) = match uri.split_once('#') {
            Some((b, f)) => (b, Some(f)),
            None => (uri, None),
        };
        out.fragment = frag.map(ToOwned::to_owned);

        let (before_query, query) = match base.split_once('?') {
            Some((b, q)) => (b, Some(q)),
            None => (base, None),
        };
        out.option = query.map(ToOwned::to_owned);

        let rest = if let Some((scheme, after_colon)) = before_query.split_once(':') {
            if scheme.is_empty()
                || !scheme
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
            {
                return None;
            }
            out.protocol = Some(scheme.to_owned());
            after_colon
        } else {
            before_query
        };

        if let Some(authority_and_path) = rest.strip_prefix("//") {
            let (authority, path) = match authority_and_path.find('/') {
                Some(idx) => (&authority_and_path[..idx], Some(&authority_and_path[idx..])),
                None => (authority_and_path, None),
            };
            out.path = path.map(ToOwned::to_owned);

            let host_port = match authority.rsplit_once('@') {
                Some((userinfo, hp)) => {
                    if let Some((user, pass)) = userinfo.split_once(':') {
                        out.username = Some(user.to_owned());
                        out.password = Some(pass.to_owned());
                    } else {
                        out.username = Some(userinfo.to_owned());
                    }
                    hp
                }
                None => authority,
            };

            if let Some(after_open) = host_port.strip_prefix('[') {
                if let Some((ipv6, after_close)) = after_open.split_once(']') {
                    out.host = Some(ipv6.to_owned());
                    if let Some(port_str) = after_close.strip_prefix(':') {
                        if let Ok(port) = port_str.parse::<u16>() {
                            out.port = port;
                        }
                    }
                } else {
                    out.host = Some(host_port.to_owned());
                }
            } else if let Some((host, port_str)) = host_port.rsplit_once(':') {
                if let Ok(port) = port_str.parse::<u16>() {
                    out.host = Some(host.to_owned());
                    out.port = port;
                } else {
                    out.host = Some(host_port.to_owned());
                }
            } else if !host_port.is_empty() {
                out.host = Some(host_port.to_owned());
            }
        } else if !rest.is_empty() {
            out.path = Some(rest.to_owned());
        }

        Some(out)
    }
}

/// Sink for `input_item_ApplyOptions`.
pub trait OptionTarget {
    fn parse_option(&mut self, option: &str, trusted: bool);
    fn set_opaque(&mut self, name: &str, value: VlcValue);
}

/// Concrete in-memory variable/option receiver for `input_item_ApplyOptions`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AppliedOptions {
    pub parsed_options: Vec<(String, bool)>,
    pub vars: HashMap<String, VlcValue>,
}

impl OptionTarget for AppliedOptions {
    fn parse_option(&mut self, option: &str, trusted: bool) {
        self.parsed_options.push((option.to_owned(), trusted));
    }

    fn set_opaque(&mut self, name: &str, value: VlcValue) {
        self.vars.insert(name.to_owned(), value);
    }
}

/// Optional LibVLC owner storage with drop callback (`input_item_owner_t`).
struct LibvlcOwnerState {
    owner: Option<Arc<dyn Any + Send + Sync>>,
    release: Option<Box<dyn FnOnce(Option<Arc<dyn Any + Send + Sync>>) + Send>>,
}

/// Internal locked fields of `input_item_t`.
#[derive(Debug, Clone)]
pub struct InputItemInner {
    pub name: Option<String>,
    pub uri: Option<String>,
    pub options: Vec<InputOption>,
    pub opaques: Vec<InputItemOpaque>,
    pub duration: VlcTick,
    pub categories: Vec<InfoCategory>,
    pub es_vec: Vec<InputItemEs>,
    pub stats: Option<InputStats>,
    pub meta: InputItemMeta,
    pub epg: Vec<VlcEpg>,
    pub epg_time: i64,
    pub epg_table_index: Option<usize>,
    pub slaves: Vec<InputItemSlave>,
    pub item_type: InputItemType,
    pub net: bool,
}

impl InputItemInner {
    fn get_meta_locked(&self, meta_type: VlcMetaType) -> Option<&str> {
        self.meta.get(meta_type)
    }

    fn get_meta_extra_locked(&self, name: &str) -> Option<&str> {
        self.meta.get_extra(name)
    }

    fn find_cat(&self, cat: &str) -> Option<usize> {
        self.categories.iter().position(|c| c.name == cat)
    }

    fn get_info_locked(&self, cat: &str, name: &str) -> String {
        if let Some(cat_idx) = self.find_cat(cat) {
            if let Some(info) = self.categories[cat_idx].find_info(name) {
                if let Some(val) = &info.value {
                    return val.clone();
                }
            }
        }
        String::new()
    }
}

/// Thread-safe, reference-counted media input item (`input_item_t` + `input_item_owner_t`).
pub struct InputItem {
    inner: Mutex<InputItemInner>,
    libvlc_owner: Mutex<LibvlcOwnerState>,
}

impl std::fmt::Debug for InputItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let guard = self.lock_inner();
        f.debug_struct("InputItem")
            .field("name", &guard.name)
            .field("uri", &guard.uri)
            .field("duration", &guard.duration)
            .field("item_type", &guard.item_type)
            .field("net", &guard.net)
            .finish()
    }
}

impl Drop for InputItem {
    fn drop(&mut self) {
        if let Ok(mut owner_guard) = self.libvlc_owner.lock() {
            let release = owner_guard.release.take();
            let owner = owner_guard.owner.take();
            if let Some(cb) = release {
                cb(owner);
            }
        }
    }
}

/// Shared reference handle matching C's `input_item_t *` refcounting (`input_item_Hold`/`Release`).
pub type InputItemRef = Arc<InputItem>;

impl InputItem {
    fn lock_inner(&self) -> MutexGuard<'_, InputItemInner> {
        match self.inner.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    /// Creates a new input item (`input_item_NewExt`).
    pub fn new_ext(
        uri: Option<&str>,
        name: Option<&str>,
        duration: VlcTick,
        item_type: InputItemType,
        net: InputItemNetType,
    ) -> InputItemRef {
        let item = Arc::new(Self {
            inner: Mutex::new(InputItemInner {
                name: None,
                uri: None,
                options: Vec::new(),
                opaques: Vec::new(),
                duration,
                categories: Vec::new(),
                es_vec: Vec::new(),
                stats: None,
                meta: InputItemMeta::new(),
                epg: Vec::new(),
                epg_time: 0,
                epg_table_index: None,
                slaves: Vec::new(),
                item_type: InputItemType::Unknown,
                net: false,
            }),
            libvlc_owner: Mutex::new(LibvlcOwnerState {
                owner: None,
                release: None,
            }),
        });

        if let Some(n) = name {
            item.set_name(n);
        }
        if let Some(u) = uri {
            item.set_uri(u);
        }

        {
            let mut guard = item.lock_inner();
            if item_type != InputItemType::Unknown {
                guard.item_type = item_type;
            }
            if net != InputItemNetType::Unknown {
                guard.net = net == InputItemNetType::Net;
            }
        }

        item
    }

    /// `input_item_New`
    pub fn new(uri: Option<&str>, name: Option<&str>) -> InputItemRef {
        Self::new_ext(
            uri,
            name,
            INPUT_DURATION_UNSET,
            InputItemType::Unknown,
            InputItemNetType::Unknown,
        )
    }

    /// `input_item_NewCard`
    pub fn new_card(uri: Option<&str>, name: Option<&str>) -> InputItemRef {
        Self::new_ext(
            uri,
            name,
            INPUT_DURATION_INDEFINITE,
            InputItemType::Card,
            InputItemNetType::Local,
        )
    }

    /// `input_item_NewDisc`
    pub fn new_disc(uri: Option<&str>, name: Option<&str>, duration: VlcTick) -> InputItemRef {
        Self::new_ext(
            uri,
            name,
            duration,
            InputItemType::Disc,
            InputItemNetType::Local,
        )
    }

    /// `input_item_NewStream`
    pub fn new_stream(uri: Option<&str>, name: Option<&str>, duration: VlcTick) -> InputItemRef {
        Self::new_ext(
            uri,
            name,
            duration,
            InputItemType::Stream,
            InputItemNetType::Net,
        )
    }

    /// `input_item_NewDirectory`
    pub fn new_directory(
        uri: Option<&str>,
        name: Option<&str>,
        net: InputItemNetType,
    ) -> InputItemRef {
        Self::new_ext(
            uri,
            name,
            INPUT_DURATION_UNSET,
            InputItemType::Directory,
            net,
        )
    }

    /// `input_item_NewFile`
    pub fn new_file(
        uri: Option<&str>,
        name: Option<&str>,
        duration: VlcTick,
        net: InputItemNetType,
    ) -> InputItemRef {
        Self::new_ext(uri, name, duration, InputItemType::File, net)
    }

    /// Increments the reference count (`input_item_Hold`).
    pub fn hold(self: &Arc<Self>) -> InputItemRef {
        Arc::clone(self)
    }

    /// Attaches an opaque libvlc owner and optional release callback (`input_item_SetLibvlcOwner`).
    pub fn set_libvlc_owner<F>(&self, owner: Option<Arc<dyn Any + Send + Sync>>, release: Option<F>)
    where
        F: FnOnce(Option<Arc<dyn Any + Send + Sync>>) + Send + 'static,
    {
        if let Ok(mut guard) = self.libvlc_owner.lock() {
            guard.owner = owner;
            guard.release = release.map(|f| {
                Box::new(f) as Box<dyn FnOnce(Option<Arc<dyn Any + Send + Sync>>) + Send>
            });
        }
    }

    /// Returns the attached libvlc owner (`input_item_GetLibvlcOwner`).
    pub fn get_libvlc_owner(&self) -> Option<Arc<dyn Any + Send + Sync>> {
        self.libvlc_owner.lock().ok().and_then(|g| g.owner.clone())
    }

    /// `input_item_SetPreparsed`
    pub fn set_preparsed(&self) {
        let mut guard = self.lock_inner();
        let status = guard.meta.status();
        let new_status = status | ITEM_PREPARSED;
        if status != new_status {
            guard.meta.set_status(new_status);
        }
    }

    /// `input_item_SetArtNotFound`
    pub fn set_art_not_found(&self, not_found: bool) {
        let mut guard = self.lock_inner();
        let mut status = guard.meta.status();
        if not_found {
            status |= ITEM_ART_NOTFOUND;
        } else {
            status &= !ITEM_ART_NOTFOUND;
        }
        guard.meta.set_status(status);
    }

    /// `input_item_SetArtFetched`
    pub fn set_art_fetched(&self, art_fetched: bool) {
        let mut guard = self.lock_inner();
        let mut status = guard.meta.status();
        if art_fetched {
            status |= ITEM_ART_FETCHED;
        } else {
            status &= !ITEM_ART_FETCHED;
        }
        guard.meta.set_status(status);
    }

    /// `input_item_IsPreparsed`
    pub fn is_preparsed(&self) -> bool {
        let guard = self.lock_inner();
        (guard.meta.status() & ITEM_PREPARSED) != 0
    }

    /// `input_item_IsArtFetched`
    pub fn is_art_fetched(&self) -> bool {
        let guard = self.lock_inner();
        (guard.meta.status() & ITEM_ART_FETCHED) != 0
    }

    /// `input_item_SetMeta`
    pub fn set_meta(&self, meta_type: VlcMetaType, val: Option<&str>) {
        let mut guard = self.lock_inner();
        guard.meta.set(meta_type, val);
    }

    /// `input_item_SetMetaExtra`
    pub fn set_meta_extra(&self, name: &str, value: Option<&str>) {
        let mut guard = self.lock_inner();
        guard.meta.set_extra(name, value);
    }

    /// `input_item_MetaMatch` (case-insensitive substring match).
    pub fn meta_match(&self, meta_type: VlcMetaType, needle: &str) -> bool {
        let guard = self.lock_inner();
        match guard.meta.get(meta_type) {
            Some(haystack) => contains_ignore_ascii_case(haystack, needle),
            None => false,
        }
    }

    /// `input_item_GetMeta`
    pub fn get_meta(&self, meta_type: VlcMetaType) -> Option<String> {
        let guard = self.lock_inner();
        guard.get_meta_locked(meta_type).map(ToOwned::to_owned)
    }

    /// `input_item_GetMetaExtra`
    pub fn get_meta_extra(&self, name: &str) -> Option<String> {
        let guard = self.lock_inner();
        guard.get_meta_extra_locked(name).map(ToOwned::to_owned)
    }

    /// `input_item_GetMetaExtraNames`
    pub fn get_meta_extra_names(&self) -> Vec<String> {
        let guard = self.lock_inner();
        guard.meta.copy_extra_names()
    }

    /// `input_item_GetTitleFbName`
    pub fn get_title_fb_name(&self) -> Option<String> {
        let guard = self.lock_inner();
        if let Some(title) = guard.meta.get(VlcMetaType::Title) {
            if !title.is_empty() {
                return Some(title.to_owned());
            }
        }
        guard.name.clone()
    }

    /// `input_item_GetName`
    pub fn get_name(&self) -> Option<String> {
        self.lock_inner().name.clone()
    }

    /// `input_item_SetName`
    pub fn set_name(&self, name: &str) {
        self.lock_inner().name = Some(name.to_owned());
    }

    /// `input_item_GetURI`
    pub fn get_uri(&self) -> Option<String> {
        self.lock_inner().uri.clone()
    }

    /// `input_item_SetURI`
    pub fn set_uri(&self, uri: &str) {
        let mut guard = self.lock_inner();
        guard.uri = Some(uri.to_owned());

        let (item_type, is_net) = guess_type(uri);
        guard.item_type = item_type;
        guard.net = is_net;

        if guard.name.is_some() {
            return;
        }

        if !is_net && (item_type == InputItemType::File || item_type == InputItemType::Directory) {
            if let Some((_, filename)) = uri.rsplit_once('/') {
                if !filename.is_empty() {
                    let decoded = uri_decode(filename).unwrap_or_else(|| filename.to_owned());
                    guard.name = Some(ensure_utf8_clean(&decoded));
                }
            }
        } else if let Some(url) = ParsedUrl::parse(uri) {
            let path = url.path.as_deref().unwrap_or("");
            let host = url.host.as_deref().unwrap_or("");
            let formatted = if let Some(proto) = url.protocol.as_deref() {
                if url.port > 0 {
                    format!("{proto}://{host}:{}{path}", url.port)
                } else {
                    format!("{proto}://{host}{path}")
                }
            } else if url.port > 0 {
                format!("{host}:{}{path}", url.port)
            } else {
                format!("{host}{path}")
            };
            guard.name = Some(formatted);
        }
    }

    /// `input_item_GetDuration`
    pub fn get_duration(&self) -> VlcTick {
        let duration = self.lock_inner().duration;
        if duration == INPUT_DURATION_INDEFINITE || duration == INPUT_DURATION_UNSET {
            0
        } else {
            duration
        }
    }

    /// `input_item_SetDuration`
    pub fn set_duration(&self, duration: VlcTick) {
        let mut guard = self.lock_inner();
        if guard.duration != duration {
            guard.duration = duration;
        }
    }

    /// `input_item_GetNowPlayingFb`
    pub fn get_now_playing_fb(&self) -> Option<String> {
        if let Some(np) = self.get_meta(VlcMetaType::NowPlaying) {
            if !np.is_empty() {
                return Some(np);
            }
        }
        self.get_meta(VlcMetaType::EsNowPlaying)
    }

    /// `input_item_GetType`
    pub fn get_type(&self) -> (InputItemType, bool) {
        let guard = self.lock_inner();
        (guard.item_type, guard.net)
    }

    /// `input_item_CopyOptions`
    pub fn copy_options_from(&self, parent: &Self) {
        if std::ptr::eq(self, parent) {
            return;
        }
        let copied = {
            let parent_guard = parent.lock_inner();
            parent_guard.options.clone()
        };
        if !copied.is_empty() {
            let mut child_guard = self.lock_inner();
            child_guard.options.extend(copied);
        }
    }

    /// `input_item_AddOption`
    pub fn add_option(&self, option: &str, flags: u32) -> VlcResult<()> {
        let mut guard = self.lock_inner();
        if (flags & VLC_INPUT_OPTION_UNIQUE) != 0
            && guard.options.iter().any(|opt| opt.option == option)
        {
            return Ok(());
        }
        guard.options.push(InputOption {
            option: option.to_owned(),
            flags,
        });
        Ok(())
    }

    /// `input_item_AddOptions`
    pub fn add_options(&self, options: &[&str], flags: u32) -> VlcResult<()> {
        for &opt in options {
            self.add_option(opt, flags)?;
        }
        Ok(())
    }

    /// `input_item_AddOpaque`
    pub fn add_opaque(&self, name: &str, value: VlcValue) -> VlcResult<()> {
        let mut guard = self.lock_inner();
        // C prepends to `item->opaques` linked list.
        guard.opaques.insert(
            0,
            InputItemOpaque {
                name: name.to_owned(),
                value,
            },
        );
        Ok(())
    }

    /// `input_item_ApplyOptions`
    pub fn apply_options(&self, target: &mut dyn OptionTarget) {
        let guard = self.lock_inner();
        for opt in &guard.options {
            target.parse_option(&opt.option, (opt.flags & VLC_INPUT_OPTION_TRUSTED) != 0);
        }
        for opaque in &guard.opaques {
            target.set_opaque(&opaque.name, opaque.value.clone());
        }
    }

    /// `input_item_AddSlave`
    pub fn add_slave(&self, slave: InputItemSlave) -> VlcResult<()> {
        if slave.priority < SlavePriority::MatchNone {
            return Err(VlcError::InvalidArg(
                "slave priority below MatchNone".to_owned(),
            ));
        }
        let mut guard = self.lock_inner();
        guard.slaves.push(slave);
        Ok(())
    }

    /// `input_item_GetInfo`
    pub fn get_info(&self, cat: &str, name: &str) -> String {
        let guard = self.lock_inner();
        guard.get_info_locked(cat, name)
    }

    /// `input_item_AddInfo`
    pub fn add_info(&self, cat: &str, name: &str, value: &str) -> VlcResult<()> {
        let mut guard = self.lock_inner();
        if let Some(cat_idx) = guard.find_cat(cat) {
            guard.categories[cat_idx].add_info(name, value);
        } else {
            let mut category = InfoCategory::new(cat);
            category.add_info(name, value);
            guard.categories.push(category);
        }
        Ok(())
    }

    /// `input_item_DelInfo`
    pub fn del_info(&self, cat: &str, name: Option<&str>) -> VlcResult<()> {
        let mut guard = self.lock_inner();
        let Some(cat_idx) = guard.find_cat(cat) else {
            return Err(VlcError::NotFound(cat.to_owned()));
        };
        if let Some(info_name) = name {
            guard.categories[cat_idx].delete_info(info_name)?;
        } else {
            guard.categories.remove(cat_idx);
        }
        Ok(())
    }

    /// `input_item_ReplaceInfos`
    pub fn replace_infos(&self, cat: InfoCategory) {
        let mut guard = self.lock_inner();
        if let Some(idx) = guard.find_cat(&cat.name) {
            guard.categories[idx] = cat;
        } else {
            guard.categories.push(cat);
        }
    }

    /// `input_item_MergeInfos`
    pub fn merge_infos(&self, cat: InfoCategory) {
        let mut guard = self.lock_inner();
        if let Some(idx) = guard.find_cat(&cat.name) {
            let existing = &mut guard.categories[idx];
            for info in cat.infos {
                existing.replace_info(info);
            }
        } else {
            guard.categories.push(cat);
        }
    }

    /// `input_item_SetEpgEvent`
    pub fn set_epg_event(&self, evt: &VlcEpgEvent) {
        let mut guard = self.lock_inner();
        for epg in &mut guard.epg {
            for slot in &mut epg.events {
                if slot.id == evt.id {
                    *slot = evt.clone();
                    break;
                }
            }
        }
    }

    /// `input_item_SetEpg`
    pub fn set_epg(&self, update: &VlcEpg, current_source: bool) {
        let dup = update.clone();
        let mut guard = self.lock_inner();

        let existing_idx = guard
            .epg
            .iter()
            .position(|e| e.source_id == update.source_id && e.id == update.id);

        let target_idx = if let Some(idx) = existing_idx {
            if guard.epg_table_index == Some(idx) {
                guard.epg_table_index = None;
            }
            guard.epg[idx] = dup;
            idx
        } else {
            guard.epg.push(dup);
            guard.epg.len() - 1
        };

        if current_source && guard.epg[target_idx].present {
            guard.epg_table_index = Some(target_idx);
        }
    }

    /// `input_item_ChangeEPGSource`
    pub fn change_epg_source(&self, source_id: i32) {
        let mut guard = self.lock_inner();
        guard.epg_table_index = None;
        if source_id > 0 {
            let target = source_id as u16;
            guard.epg_table_index = guard
                .epg
                .iter()
                .position(|e| e.source_id == target && e.present);
        }
    }

    /// `input_item_SetEpgTime`
    pub fn set_epg_time(&self, epg_time: i64) {
        self.lock_inner().epg_time = epg_time;
    }

    /// `input_item_SetEpgOffline`
    pub fn set_epg_offline(&self) {
        self.change_epg_source(-1);
    }

    /// `input_item_UpdateTracksInfo`
    pub fn update_tracks_info(&self, fmt: &EsFormat, es_id: &str, es_id_stable: bool) {
        let mut guard = self.lock_inner();
        if let Some(existing) = guard.es_vec.iter_mut().find(|e| e.id == es_id) {
            existing.es = fmt.clone();
            return;
        }
        guard.es_vec.push(InputItemEs {
            es: fmt.clone(),
            id: es_id.to_owned(),
            id_stable: es_id_stable,
        });
    }

    /// `input_item_Copy`
    pub fn copy(&self) -> InputItemRef {
        let snapshot = self.lock_inner().clone();
        let new_item = Self::new_ext(
            snapshot.uri.as_deref(),
            snapshot.name.as_deref(),
            snapshot.duration,
            snapshot.item_type,
            InputItemNetType::Unknown,
        );
        {
            let mut dst = new_item.lock_inner();
            dst.meta.merge(&snapshot.meta);
            dst.net = snapshot.net;
            dst.slaves = snapshot.slaves;
            dst.es_vec = snapshot.es_vec;
            dst.options = snapshot.options;
        }
        new_item
    }

    /// `input_item_Update`
    pub fn update(&self, src: &Self) -> VlcResult<()> {
        if std::ptr::eq(self, src) {
            return Ok(());
        }
        {
            let dst_uri = self.get_uri();
            let src_uri = src.get_uri();
            if dst_uri != src_uri {
                return Err(VlcError::Generic(
                    "input_item_Update requires matching URIs".to_owned(),
                ));
            }
        }

        let tmp = src.copy();
        let tmp_inner = tmp.lock_inner().clone();

        let mut dst = self.lock_inner();
        if dst.name.is_none() {
            dst.name = tmp_inner.name;
        }
        dst.duration = tmp_inner.duration;
        dst.es_vec = tmp_inner.es_vec;
        dst.meta.merge(&tmp_inner.meta);
        dst.slaves = tmp_inner.slaves;
        Ok(())
    }

    /// `input_item_CreateFilename`
    pub fn create_filename(&self, dir: &str, filename_fmt: &str, ext: Option<&str>) -> String {
        let expanded = str_format(Some(self), filename_fmt);
        let sanitized = filename_sanitize(&expanded);
        match ext {
            Some(e) => format!("{dir}{MAIN_SEPARATOR}{sanitized}.{e}"),
            None => format!("{dir}{MAIN_SEPARATOR}{sanitized}"),
        }
    }

    /// Reads a snapshot of the item's ES vector.
    pub fn es_tracks(&self) -> Vec<InputItemEs> {
        self.lock_inner().es_vec.clone()
    }

    /// Reads a snapshot of attached slaves.
    pub fn slaves(&self) -> Vec<InputItemSlave> {
        self.lock_inner().slaves.clone()
    }

    /// Reads a snapshot of options.
    pub fn options(&self) -> Vec<InputOption> {
        self.lock_inner().options.clone()
    }

    /// Reads a snapshot of EPG tables.
    pub fn epg_tables(&self) -> (Vec<VlcEpg>, Option<usize>, i64) {
        let guard = self.lock_inner();
        (guard.epg.clone(), guard.epg_table_index, guard.epg_time)
    }

    /// Exports metadata into `crate::prelude::VlcMeta`.
    pub fn to_prelude_meta(&self) -> VlcMeta {
        self.lock_inner().meta.to_prelude_meta()
    }

    /// Updates or reads runtime statistics.
    pub fn set_stats(&self, stats: Option<InputStats>) {
        self.lock_inner().stats = stats;
    }

    pub fn stats(&self) -> Option<InputStats> {
        self.lock_inner().stats
    }
}

/// Tree node holding an `InputItem` and child nodes (`struct input_item_node_t`).
#[derive(Debug)]
pub struct InputItemNode {
    pub item: InputItemRef,
    pub children: Vec<InputItemNodeRef>,
}

/// Thread-safe handle to an `InputItemNode`.
pub type InputItemNodeRef = Arc<Mutex<InputItemNode>>;

impl InputItemNode {
    /// `input_item_node_Create`
    pub fn create(item: InputItemRef) -> InputItemNodeRef {
        Arc::new(Mutex::new(Self {
            item,
            children: Vec::new(),
        }))
    }

    /// `input_item_node_AppendItem`
    pub fn append_item(parent: &InputItemNodeRef, item: InputItemRef) -> InputItemNodeRef {
        let child = Self::create(item);
        Self::append_node(parent, Arc::clone(&child));
        child
    }

    /// `input_item_node_AppendNode`
    pub fn append_node(parent: &InputItemNodeRef, child: InputItemNodeRef) {
        let mut guard = match parent.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        guard.children.push(child);
    }

    /// `input_item_node_RemoveNode`
    pub fn remove_node(parent: &InputItemNodeRef, child: &InputItemNodeRef) -> bool {
        let mut guard = match parent.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if let Some(pos) = guard.children.iter().position(|c| Arc::ptr_eq(c, child)) {
            guard.children.remove(pos);
            true
        } else {
            false
        }
    }

    /// `input_item_node_Delete` (clears child references recursively; `Arc` drops nodes).
    pub fn delete(node: InputItemNodeRef) {
        let children = {
            let mut guard = match node.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            std::mem::take(&mut guard.children)
        };
        for child in children {
            Self::delete(child);
        }
    }
}

/// URI-scheme-to-type table entry (`struct item_type_entry` in `GuessType`).
struct ItemTypeEntry {
    scheme: &'static str,
    item_type: InputItemType,
    net: bool,
}

/// Strictly alphabetically sorted prefix table matching `GuessType` in `src/input/item.c`.
const ITEM_TYPE_TABLE: &[ItemTypeEntry] = &[
    ItemTypeEntry { scheme: "alsa", item_type: InputItemType::Card, net: false },
    ItemTypeEntry { scheme: "atsc", item_type: InputItemType::Card, net: false },
    ItemTypeEntry { scheme: "avcapt", item_type: InputItemType::Card, net: false },
    ItemTypeEntry { scheme: "bd", item_type: InputItemType::Disc, net: false },
    ItemTypeEntry { scheme: "bluray", item_type: InputItemType::Disc, net: false },
    ItemTypeEntry { scheme: "cable", item_type: InputItemType::Card, net: false },
    ItemTypeEntry { scheme: "cdda", item_type: InputItemType::Disc, net: false },
    ItemTypeEntry { scheme: "cqam", item_type: InputItemType::Card, net: false },
    ItemTypeEntry { scheme: "dc1394", item_type: InputItemType::Card, net: false },
    ItemTypeEntry { scheme: "dccp", item_type: InputItemType::Stream, net: true },
    ItemTypeEntry { scheme: "deckli", item_type: InputItemType::Card, net: false },
    ItemTypeEntry { scheme: "dir", item_type: InputItemType::Directory, net: false },
    ItemTypeEntry { scheme: "dshow", item_type: InputItemType::Card, net: false },
    ItemTypeEntry { scheme: "dtv", item_type: InputItemType::Card, net: false },
    ItemTypeEntry { scheme: "dvb", item_type: InputItemType::Card, net: false },
    ItemTypeEntry { scheme: "dvd", item_type: InputItemType::Disc, net: false },
    ItemTypeEntry { scheme: "fd", item_type: InputItemType::Unknown, net: false },
    ItemTypeEntry { scheme: "file", item_type: InputItemType::File, net: false },
    ItemTypeEntry { scheme: "ftp", item_type: InputItemType::File, net: true },
    ItemTypeEntry { scheme: "gopher", item_type: InputItemType::Stream, net: true },
    ItemTypeEntry { scheme: "http", item_type: InputItemType::File, net: true },
    ItemTypeEntry { scheme: "icyx", item_type: InputItemType::Stream, net: true },
    ItemTypeEntry { scheme: "imem", item_type: InputItemType::Unknown, net: false },
    ItemTypeEntry { scheme: "isdb-", item_type: InputItemType::Card, net: false },
    ItemTypeEntry { scheme: "itpc", item_type: InputItemType::Playlist, net: true },
    ItemTypeEntry { scheme: "jack", item_type: InputItemType::Card, net: false },
    ItemTypeEntry { scheme: "linsys", item_type: InputItemType::Card, net: false },
    ItemTypeEntry { scheme: "live", item_type: InputItemType::Stream, net: true },
    ItemTypeEntry { scheme: "mms", item_type: InputItemType::Stream, net: true },
    ItemTypeEntry { scheme: "mtp", item_type: InputItemType::Disc, net: false },
    ItemTypeEntry { scheme: "ndi", item_type: InputItemType::Stream, net: true },
    ItemTypeEntry { scheme: "nfs", item_type: InputItemType::File, net: true },
    ItemTypeEntry { scheme: "ofdm", item_type: InputItemType::Card, net: false },
    ItemTypeEntry { scheme: "oss", item_type: InputItemType::Card, net: false },
    ItemTypeEntry { scheme: "pnm", item_type: InputItemType::Stream, net: true },
    ItemTypeEntry { scheme: "pulse", item_type: InputItemType::Card, net: false },
    ItemTypeEntry { scheme: "qam", item_type: InputItemType::Card, net: false },
    ItemTypeEntry { scheme: "qpsk", item_type: InputItemType::Card, net: false },
    ItemTypeEntry { scheme: "qtsound", item_type: InputItemType::Card, net: false },
    ItemTypeEntry { scheme: "raw139", item_type: InputItemType::Card, net: false },
    ItemTypeEntry { scheme: "rt", item_type: InputItemType::Stream, net: true },
    ItemTypeEntry { scheme: "satell", item_type: InputItemType::Card, net: false },
    ItemTypeEntry { scheme: "satip", item_type: InputItemType::Stream, net: true },
    ItemTypeEntry { scheme: "screen", item_type: InputItemType::Card, net: false },
    ItemTypeEntry { scheme: "sdp", item_type: InputItemType::Stream, net: true },
    ItemTypeEntry { scheme: "sftp", item_type: InputItemType::File, net: true },
    ItemTypeEntry { scheme: "shm", item_type: InputItemType::Card, net: false },
    ItemTypeEntry { scheme: "smb", item_type: InputItemType::File, net: true },
    ItemTypeEntry { scheme: "stream", item_type: InputItemType::Stream, net: false },
    ItemTypeEntry { scheme: "svcd", item_type: InputItemType::Disc, net: false },
    ItemTypeEntry { scheme: "tcp", item_type: InputItemType::Stream, net: true },
    ItemTypeEntry { scheme: "terres", item_type: InputItemType::Card, net: false },
    ItemTypeEntry { scheme: "udp", item_type: InputItemType::Stream, net: true },
    ItemTypeEntry { scheme: "unsv", item_type: InputItemType::Stream, net: true },
    ItemTypeEntry { scheme: "upnp", item_type: InputItemType::File, net: true },
    ItemTypeEntry { scheme: "v4l", item_type: InputItemType::Card, net: false },
    ItemTypeEntry { scheme: "vcd", item_type: InputItemType::Disc, net: false },
    ItemTypeEntry { scheme: "vdr", item_type: InputItemType::Stream, net: true },
    ItemTypeEntry { scheme: "vlctest_", item_type: InputItemType::File, net: false },
    ItemTypeEntry { scheme: "wasapi", item_type: InputItemType::Card, net: false },
    ItemTypeEntry { scheme: "window", item_type: InputItemType::Card, net: false },
];

/// Guesses item type and network flag from URI prefix (`GuessType`).
pub fn guess_type(uri: &str) -> (InputItemType, bool) {
    if !uri.contains(':') {
        return (InputItemType::Unknown, false);
    }

    let uri_bytes = uri.as_bytes();
    let idx = ITEM_TYPE_TABLE.binary_search_by(|entry| {
        let scheme = entry.scheme.as_bytes();
        let prefix = &uri_bytes[..uri_bytes.len().min(scheme.len())];
        // Note: `binary_search_by` asks how `entry` compares to target `uri`,
        // so reverse the comparison relative to `typecmp(uri, entry)`.
        scheme.cmp(prefix)
    });

    match idx {
        Ok(i) => (ITEM_TYPE_TABLE[i].item_type, ITEM_TYPE_TABLE[i].net),
        Err(_) => (InputItemType::Unknown, false),
    }
}

fn extension_of(filename: &str) -> Option<&str> {
    let (_, ext) = filename.rsplit_once('.')?;
    if ext.is_empty() { None } else { Some(ext) }
}

fn bsearch_ascii_ci(ext: &str, table: &[&str]) -> bool {
    table
        .binary_search_by(|&entry| cmp_ascii_ci(entry, ext))
        .is_ok()
}

fn cmp_ascii_ci(a: &str, b: &str) -> Ordering {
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

fn contains_ignore_ascii_case(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.len() > h.len() {
        return false;
    }
    h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n))
}

/// Checks if a filename has a master media extension (`input_item_IsMaster`).
pub fn input_item_is_master(filename: &str) -> bool {
    match extension_of(filename) {
        Some(ext) => bsearch_ascii_ci(ext, MASTER_EXTENSIONS),
        None => false,
    }
}

/// Determines slave type by filename extension (`input_item_slave_GetType`).
pub fn input_item_slave_get_type(filename: &str) -> Option<SlaveType> {
    let ext = extension_of(filename)?;
    if bsearch_ascii_ci(ext, SLAVE_SPU_EXTENSIONS) {
        Some(SlaveType::Spu)
    } else if bsearch_ascii_ci(ext, SLAVE_AUDIO_EXTENSIONS) {
        Some(SlaveType::Generic)
    } else {
        None
    }
}

/// Checks whether a filename has a playable master or slave extension (`input_item_Playable`).
pub fn input_item_playable(filename: &str) -> bool {
    input_item_slave_get_type(filename).is_some() || input_item_is_master(filename)
}

/// Decodes percent-encoded UTF-8 URI component (`vlc_uri_decode`).
pub fn uri_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = (bytes[i + 1] as char).to_digit(16)?;
            let lo = (bytes[i + 2] as char).to_digit(16)?;
            let val = ((hi << 4) | lo) as u8;
            if val == 0 {
                return None;
            }
            out.push(val);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn ensure_utf8_clean(s: &str) -> String {
    String::from_utf8_lossy(s.as_bytes()).into_owned()
}

/// Natural filename comparison (`vlc_filenamecmp` in `src/text/strings.c`).
pub fn vlc_filenamecmp(a: &str, b: &str) -> Ordering {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let min_len = ab.len().min(bb.len());
    let mut i = 0;
    while i < min_len && ab[i] == bb[i] {
        i += 1;
    }
    if i == min_len {
        return ab.len().cmp(&bb.len());
    }

    if ab[i].is_ascii_digit() && bb[i].is_ascii_digit() {
        let ua = parse_leading_u64(&ab[i..]);
        let ub = parse_leading_u64(&bb[i..]);
        if ua != ub {
            return ua.cmp(&ub);
        }
    }
    a.cmp(b)
}

fn parse_leading_u64(bytes: &[u8]) -> u64 {
    let mut acc: u64 = 0;
    for &b in bytes {
        if !b.is_ascii_digit() {
            break;
        }
        acc = acc.saturating_mul(10).saturating_add((b - b'0') as u64);
    }
    acc
}

/// Sanitizes a single filename (`filename_sanitize` in `src/text/strings.c`).
pub fn filename_sanitize(name: &str) -> String {
    if name == "." || name == ".." {
        return "_".repeat(name.len());
    }

    let mut chars: Vec<char> = ensure_utf8_clean(name).chars().collect();

    // Avoid leading spaces to please Windows.
    let mut idx = 0;
    while idx < chars.len() && chars[idx] == ' ' {
        chars[idx] = '_';
        idx += 1;
    }
    let start = idx;

    for ch in &mut chars[start..] {
        if (*ch as u32) < 32 || matches!(*ch, '/' | ':' | '\\' | '*' | '"' | '?' | '|' | '<' | '>')
        {
            *ch = '_';
        }
    }

    // Avoid trailing spaces to please Windows.
    let mut end = chars.len();
    while end > start {
        end -= 1;
        if chars[end] != ' ' {
            break;
        }
        chars[end] = '_';
    }

    chars.into_iter().collect()
}

/// Formats `strftime`-like time specifiers + VLC `$` item specifiers (`str_format`).
pub fn str_format(item: Option<&InputItem>, fmt: &str) -> String {
    let time_expanded = expand_strftime_utc(fmt);
    let mut out = String::with_capacity(time_expanded.len());
    let mut chars = time_expanded.chars();

    while let Some(c) = chars.next() {
        if c != '$' {
            out.push(c);
            continue;
        }

        let mut empty_if_na = false;
        let spec = match chars.next() {
            Some(' ') => {
                empty_if_na = true;
                match chars.next() {
                    Some(next_c) => next_c,
                    None => {
                        out.push('$');
                        out.push(' ');
                        break;
                    }
                }
            }
            Some(next_c) => next_c,
            None => {
                out.push('$');
                break;
            }
        };

        let write_meta = |out: &mut String, meta_type: VlcMetaType| {
            if let Some(it) = item {
                if let Some(val) = it.get_meta(meta_type) {
                    out.push_str(&val);
                }
            }
        };

        match spec {
            'a' => write_meta(&mut out, VlcMetaType::Artist),
            'b' => write_meta(&mut out, VlcMetaType::Album),
            'c' => write_meta(&mut out, VlcMetaType::Copyright),
            'd' => write_meta(&mut out, VlcMetaType::Description),
            'e' => write_meta(&mut out, VlcMetaType::EncodedBy),
            'f' => {
                if let Some(stats) = item.and_then(InputItem::stats) {
                    out.push_str(&stats.displayed_pictures.to_string());
                } else if !empty_if_na {
                    out.push('-');
                }
            }
            'g' => write_meta(&mut out, VlcMetaType::Genre),
            'l' => write_meta(&mut out, VlcMetaType::Language),
            'n' => write_meta(&mut out, VlcMetaType::TrackNumber),
            'o' => write_meta(&mut out, VlcMetaType::TrackTotal),
            'p' => {
                if let Some(val) = item.and_then(InputItem::get_now_playing_fb) {
                    out.push_str(&val);
                }
            }
            'r' => write_meta(&mut out, VlcMetaType::Rating),
            't' => write_meta(&mut out, VlcMetaType::Title),
            'u' => write_meta(&mut out, VlcMetaType::Url),
            'A' => write_meta(&mut out, VlcMetaType::Date),
            'D' => {
                if let Some(it) = item {
                    let dur_sec = sec_from_vlc_tick(it.get_duration());
                    let h = dur_sec / 3600;
                    let m = (dur_sec / 60) % 60;
                    let s = dur_sec % 60;
                    out.push_str(&format!("{h:02}:{m:02}:{s:02}"));
                } else if !empty_if_na {
                    out.push_str("--:--:--");
                }
            }
            'F' => {
                if let Some(uri) = item.and_then(InputItem::get_uri) {
                    out.push_str(&uri);
                }
            }
            'N' => {
                if let Some(name) = item.and_then(InputItem::get_name) {
                    out.push_str(&name);
                }
            }
            'U' => write_meta(&mut out, VlcMetaType::Publisher),
            '_' => out.push('\n'),
            'Z' => {
                if let Some(it) = item {
                    if let Some(np) = it.get_now_playing_fb() {
                        out.push_str(&np);
                    } else {
                        let artist = it.get_meta(VlcMetaType::Artist);
                        let title = it.get_title_fb_name();
                        if let Some(a) = &artist {
                            out.push_str(a);
                            if title.is_some() {
                                out.push_str(" - ");
                            }
                        }
                        if let Some(t) = title {
                            out.push_str(&t);
                        }
                    }
                }
            }
            's' | 'B' | 'C' | 'I' | 'O' | 'R' | 'S' => {
                if !empty_if_na {
                    out.push('-');
                }
            }
            'L' | 'T' => {
                if !empty_if_na {
                    out.push_str("--:--:--");
                }
            }
            'P' => {
                if !empty_if_na {
                    out.push_str("--.-%");
                }
            }
            'V' => {
                if !empty_if_na {
                    out.push_str("---");
                }
            }
            other => out.push(other),
        }
    }

    out
}

fn expand_strftime_utc(fmt: &str) -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (year, month, day, hour, min, sec) = unix_secs_to_ymdhms(secs);

    let mut out = String::with_capacity(fmt.len());
    let mut chars = fmt.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('Y') => out.push_str(&format!("{year:04}")),
            Some('m') => out.push_str(&format!("{month:02}")),
            Some('d') => out.push_str(&format!("{day:02}")),
            Some('H') => out.push_str(&format!("{hour:02}")),
            Some('M') => out.push_str(&format!("{min:02}")),
            Some('S') => out.push_str(&format!("{sec:02}")),
            Some('%') => out.push('%'),
            Some(other) => {
                out.push('%');
                out.push(other);
            }
            None => out.push('%'),
        }
    }
    out
}

fn unix_secs_to_ymdhms(secs: u64) -> (i64, u32, u32, u32, u32, u32) {
    let days = (secs / 86_400) as i64;
    let rem = (secs % 86_400) as u32;
    let hour = rem / 3600;
    let min = (rem % 3600) / 60;
    let sec = rem % 60;

    // Howard Hinnant's civil-from-days algorithm (UTC).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32, hour, min, sec)
}

#[derive(Debug, Clone)]
struct RdhSlave {
    slave: InputItemSlave,
    filename: String,
    node: Option<InputItemNodeRef>,
}

#[derive(Debug, Clone)]
struct RdhDir {
    node: InputItemNodeRef,
    path: String,
}

/// Configuration for `VlcReaddirHelper` (mirrors `var_Inherit*` options read in `vlc_readdir_helper_init`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReaddirHelperConfig {
    pub show_hiddenfiles: bool,
    pub ignored_exts: Option<String>,
    pub sub_autodetect_fuzzy: i32,
    pub flatten: bool,
}

impl Default for ReaddirHelperConfig {
    fn default() -> Self {
        Self {
            show_hiddenfiles: false,
            ignored_exts: None,
            sub_autodetect_fuzzy: 3,
            flatten: false,
        }
    }
}

impl ReaddirHelperConfig {
    /// Extracts readdir options from an `InputItem`'s option strings if present.
    pub fn from_item(item: &InputItem) -> Self {
        let mut cfg = Self::default();
        let mut autodetect_file = true;
        for opt in item.options() {
            let s = opt.option.trim_start_matches(':').trim_start_matches('-');
            if s == "show-hiddenfiles" {
                cfg.show_hiddenfiles = true;
            } else if s == "no-show-hiddenfiles" {
                cfg.show_hiddenfiles = false;
            } else if let Some(val) = s.strip_prefix("ignore-filetypes=") {
                cfg.ignored_exts = Some(val.to_owned());
            } else if s == "no-sub-autodetect-file" {
                autodetect_file = false;
            } else if s == "sub-autodetect-file" {
                autodetect_file = true;
            } else if let Some(val) = s.strip_prefix("sub-autodetect-fuzzy=") {
                if let Ok(parsed) = val.parse::<i32>() {
                    cfg.sub_autodetect_fuzzy = parsed;
                }
            } else if s == "extractor-flatten" {
                cfg.flatten = true;
            } else if s == "no-extractor-flatten" {
                cfg.flatten = false;
            }
        }
        if !autodetect_file {
            cfg.sub_autodetect_fuzzy = 0;
        }
        cfg
    }
}

/// Directory-reading helper (`struct vlc_readdir_helper`).
#[derive(Debug)]
pub struct VlcReaddirHelper {
    pub node: InputItemNodeRef,
    slaves: Vec<Option<RdhSlave>>,
    dirs: Vec<RdhDir>,
    pub sub_autodetect_fuzzy: i32,
    pub show_hiddenfiles: bool,
    pub flatten: bool,
    pub ignored_exts: Option<String>,
}

impl VlcReaddirHelper {
    /// `vlc_readdir_helper_init`
    pub fn init(node: InputItemNodeRef, config: Option<ReaddirHelperConfig>) -> Self {
        let cfg = config.unwrap_or_else(|| {
            let item = match node.lock() {
                Ok(g) => Arc::clone(&g.item),
                Err(p) => Arc::clone(&p.into_inner().item),
            };
            ReaddirHelperConfig::from_item(&item)
        });
        Self {
            node,
            slaves: Vec::new(),
            dirs: Vec::new(),
            sub_autodetect_fuzzy: cfg.sub_autodetect_fuzzy,
            show_hiddenfiles: cfg.show_hiddenfiles,
            flatten: cfg.flatten,
            ignored_exts: cfg.ignored_exts,
        }
    }

    /// `vlc_readdir_helper_additem`
    pub fn add_item(
        &mut self,
        uri: &str,
        mut flatpath: Option<&str>,
        filename: Option<&str>,
        item_type: InputItemType,
        net: InputItemNetType,
    ) -> VlcResult<Option<InputItemRef>> {
        if flatpath.is_none() && filename.is_none() {
            return Err(VlcError::InvalidArg(
                "either flatpath or filename must be provided".to_owned(),
            ));
        }

        let fname: &str = if !self.flatten {
            if let Some(name) = filename {
                name
            } else {
                let fp = flatpath.unwrap_or("");
                fp.rsplit_once('/').map_or(fp, |(_, name)| name)
            }
        } else {
            let name = filename.or(flatpath).unwrap_or("");
            flatpath = None;
            name
        };

        let mut slave_idx: Option<usize> = None;

        if self.sub_autodetect_fuzzy != 0 {
            if let Some(slave_type) = input_item_slave_get_type(fname) {
                let rdh_slave = RdhSlave {
                    slave: InputItemSlave::new(uri, slave_type, SlavePriority::MatchNone),
                    filename: fname.to_owned(),
                    node: None,
                };
                self.slaves.push(Some(rdh_slave));
                slave_idx = Some(self.slaves.len() - 1);
            }
        }

        if self.file_is_ignored(fname) {
            return Ok(None);
        }

        let mut target_node = Arc::clone(&self.node);
        if let Some(fp) = flatpath {
            self.unflatten(&mut target_node, fp, net)?;
        }

        let item = InputItem::new_ext(Some(uri), Some(fname), INPUT_DURATION_UNSET, item_type, net);
        let parent_item = match target_node.lock() {
            Ok(g) => Arc::clone(&g.item),
            Err(p) => Arc::clone(&p.into_inner().item),
        };
        item.copy_options_from(&parent_item);
        let child_node = InputItemNode::append_item(&target_node, Arc::clone(&item));

        if let Some(idx) = slave_idx {
            if let Some(Some(s)) = self.slaves.get_mut(idx) {
                s.node = Some(child_node);
            }
        }

        Ok(Some(item))
    }

    /// `vlc_readdir_helper_finish`
    pub fn finish(&mut self, success: bool) {
        if success {
            rdh_sort(&self.node);
            self.attach_slaves(&self.node.clone());
        }
        self.ignored_exts = None;
        self.slaves.clear();
        self.dirs.clear();
    }

    fn file_is_ignored(&self, filename: &str) -> bool {
        filename.is_empty()
            || filename == "."
            || filename == ".."
            || (!self.show_hiddenfiles && filename.starts_with('.'))
            || rdh_file_has_ext(filename, self.ignored_exts.as_deref())
    }

    fn unflatten(
        &mut self,
        node: &mut InputItemNodeRef,
        path: &str,
        net: InputItemNetType,
    ) -> VlcResult<()> {
        let mut search_from = 0;
        while let Some(rel_slash) = path[search_from..].find('/') {
            let slash_pos = search_from + rel_slash;
            let subpath = &path[..slash_pos];

            let existing = self
                .dirs
                .iter()
                .find(|d| d.path == subpath)
                .map(|d| Arc::clone(&d.node));

            if let Some(subnode) = existing {
                *node = subnode;
            } else {
                let subpathname = subpath.rsplit_once('/').map_or(subpath, |(_, tail)| tail);
                let item = InputItem::new_ext(
                    Some(INPUT_ITEM_URI_NOP),
                    Some(subpathname),
                    INPUT_DURATION_UNSET,
                    InputItemType::Directory,
                    net,
                );
                let parent_item = match node.lock() {
                    Ok(g) => Arc::clone(&g.item),
                    Err(p) => Arc::clone(&p.into_inner().item),
                };
                item.copy_options_from(&parent_item);
                let child_node = InputItemNode::append_item(node, item);
                *node = Arc::clone(&child_node);
                self.dirs.push(RdhDir {
                    node: child_node,
                    path: subpath.to_owned(),
                });
            }

            search_from = slash_pos + 1;
        }
        Ok(())
    }

    fn attach_slaves(&mut self, parent_node: &InputItemNodeRef) {
        if self.sub_autodetect_fuzzy == 0 {
            return;
        }

        let children: Vec<InputItemNodeRef> = {
            let guard = match parent_node.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            guard.children.clone()
        };

        for child_node in &children {
            let child_item = match child_node.lock() {
                Ok(g) => Arc::clone(&g.item),
                Err(p) => Arc::clone(&p.into_inner().item),
            };
            let item_name = child_item.get_name().unwrap_or_default();

            if !input_item_is_master(&item_name) || input_item_slave_get_type(&item_name).is_some()
            {
                continue;
            }

            for j in 0..self.slaves.len() {
                let Some(rdh_slave) = self.slaves[j].as_ref() else {
                    continue;
                };

                if rdh_slave
                    .node
                    .as_ref()
                    .is_some_and(|n| Arc::ptr_eq(n, child_node))
                    || rdh_slave.slave.priority == SlavePriority::MatchAll
                {
                    continue;
                }

                let Some(priority) =
                    rdh_get_slave_priority(&item_name, &rdh_slave.slave, &rdh_slave.filename)
                else {
                    continue;
                };

                if (priority as i32) < self.sub_autodetect_fuzzy {
                    continue;
                }

                if rdh_slave.slave.slave_type == SlaveType::Spu
                    && rdh_should_match_idx(&self.slaves, j)
                {
                    continue;
                }

                let new_slave = InputItemSlave::new(
                    rdh_slave.slave.uri.clone(),
                    rdh_slave.slave.slave_type,
                    priority,
                );
                if child_item.add_slave(new_slave).is_err() {
                    break;
                }

                let node_to_remove = self.slaves[j].as_mut().and_then(|s| {
                    s.slave.priority = priority;
                    s.node.take()
                });
                if let Some(slave_node) = node_to_remove {
                    InputItemNode::remove_node(parent_node, &slave_node);
                    InputItemNode::delete(slave_node);
                }
            }
        }

        let remaining_children: Vec<InputItemNodeRef> = {
            let guard = match parent_node.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            guard.children.clone()
        };
        for child_node in remaining_children {
            self.attach_slaves(&child_node);
        }
    }
}

fn rdh_compar_type(a: InputItemType, b: InputItemType) -> Ordering {
    if a != b {
        if a == InputItemType::Directory {
            return Ordering::Less;
        }
        if b == InputItemType::Directory {
            return Ordering::Greater;
        }
    }
    Ordering::Equal
}

fn rdh_sort(node: &InputItemNodeRef) {
    let children_after_sort = {
        let mut guard = match node.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if guard.children.is_empty() {
            return;
        }
        guard.children.sort_by(|na, nb| {
            let ia = match na.lock() {
                Ok(g) => Arc::clone(&g.item),
                Err(p) => Arc::clone(&p.into_inner().item),
            };
            let ib = match nb.lock() {
                Ok(g) => Arc::clone(&g.item),
                Err(p) => Arc::clone(&p.into_inner().item),
            };
            let (ta, _) = ia.get_type();
            let (tb, _) = ib.get_type();
            let type_cmp = rdh_compar_type(ta, tb);
            if type_cmp != Ordering::Equal {
                return type_cmp;
            }
            let name_a = ia.get_name().unwrap_or_default();
            let name_b = ib.get_name().unwrap_or_default();
            vlc_filenamecmp(&name_a, &name_b)
        });
        guard.children.clone()
    };

    for child in children_after_sort {
        rdh_sort(&child);
    }
}

fn rdh_file_has_ext(filename: &str, ignored_exts: Option<&str>) -> bool {
    let Some(exts) = ignored_exts else {
        return false;
    };
    let Some(ext) = extension_of(filename) else {
        return false;
    };
    exts.split(',').any(|t| !t.is_empty() && t.eq_ignore_ascii_case(ext))
}

fn rdh_name_from_filename(filename: &str) -> String {
    let trimmed = filename.trim_start_matches(' ');
    let without_ext = match trimmed.rfind('.') {
        Some(pos) if pos > 0 => &trimmed[..pos],
        _ => trimmed,
    };
    without_ext.trim_end_matches(' ').to_ascii_lowercase()
}

fn rdh_get_slave_priority(
    item_filename: &str,
    slave: &InputItemSlave,
    slave_filename: &str,
) -> Option<SlavePriority> {
    let item_name = rdh_name_from_filename(item_filename);
    let slave_name = rdh_name_from_filename(slave_filename);

    let item_len = item_name.len();
    let slave_len = slave_name.len();

    if item_len > slave_len || slave_len > 2 * item_len {
        return None;
    }

    if item_name == slave_name {
        return Some(SlavePriority::MatchAll);
    }

    if slave.slave_type == SlaveType::Spu {
        if let Some(ext) = extension_of(&slave_name) {
            if ext.eq_ignore_ascii_case("cdg") {
                return None;
            }
        }
    }

    if let Some(pos) = slave_name.find(&item_name) {
        if pos + item_name.len() == slave_name.len() {
            return Some(SlavePriority::MatchRight);
        } else {
            return Some(SlavePriority::MatchLeft);
        }
    }

    None
}

fn rdh_should_match_idx(slaves: &[Option<RdhSlave>], sub_index: usize) -> bool {
    let Some(sub) = slaves[sub_index].as_ref() else {
        return false;
    };
    let Some(ext) = extension_of(&sub.filename) else {
        return false;
    };
    if !ext.eq_ignore_ascii_case("sub") || sub.filename.len() < 4 {
        return false;
    }
    let prefix = &sub.filename[..sub.filename.len() - 3];

    for (idx, maybe_slave) in slaves.iter().enumerate() {
        if idx == sub_index {
            continue;
        }
        let Some(other) = maybe_slave.as_ref() else {
            continue;
        };
        if other.slave.priority != sub.slave.priority {
            continue;
        }
        if other.filename.len() < prefix.len()
            || !other.filename[..prefix.len()].eq_ignore_ascii_case(prefix)
        {
            continue;
        }
        if let Some(other_ext) = extension_of(&other.filename) {
            if other_ext.eq_ignore_ascii_case("idx") {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_guess_type_table_sorted_and_uri_parsing() {
        for win in ITEM_TYPE_TABLE.windows(2) {
            assert!(
                win[0].scheme < win[1].scheme,
                "ITEM_TYPE_TABLE out of order: {} >= {}",
                win[0].scheme,
                win[1].scheme
            );
        }

        let item = InputItem::new(Some("https://user:pass@media.example.com:8443/live/stream.m3u8"), None);
        assert_eq!(item.get_type(), (InputItemType::File, true));
        // Credentials stripped from auto-generated display name.
        assert_eq!(
            item.get_name().as_deref(),
            Some("https://media.example.com:8443/live/stream.m3u8")
        );

        let file_item = InputItem::new(Some("file:///movies/My%20Film%20(2024).mkv"), None);
        assert_eq!(file_item.get_type(), (InputItemType::File, false));
        assert_eq!(file_item.get_name().as_deref(), Some("My Film (2024).mkv"));

        let rtsp_item = InputItem::new(Some("rtsp://cam.local/stream1"), None);
        assert_eq!(rtsp_item.get_type(), (InputItemType::Stream, true));
    }

    #[test]
    fn test_meta_flags_duration_and_update() {
        let item = InputItem::new_ext(
            Some("file:///audio/track01.flac"),
            Some("track01.flac"),
            INPUT_DURATION_INDEFINITE,
            InputItemType::File,
            InputItemNetType::Local,
        );
        assert_eq!(item.get_duration(), 0);
        item.set_duration(vlc_tick_from_sec(185));
        assert_eq!(item.get_duration(), 185 * CLOCK_FREQ);

        assert!(!item.is_preparsed());
        item.set_preparsed();
        assert!(item.is_preparsed());

        assert!(!item.is_art_fetched());
        item.set_art_fetched(true);
        assert!(item.is_art_fetched());

        item.set_meta(VlcMetaType::Title, Some("Track One"));
        assert!(item.meta_match(VlcMetaType::Title, "track"));
        assert_eq!(item.get_title_fb_name().as_deref(), Some("Track One"));

        item.set_meta_extra("REPLAYGAIN_TRACK_GAIN", Some("-3.20 dB"));
        assert_eq!(
            item.get_meta_extra("REPLAYGAIN_TRACK_GAIN").as_deref(),
            Some("-3.20 dB")
        );
        assert_eq!(item.get_meta_extra_names(), vec!["REPLAYGAIN_TRACK_GAIN"]);
    }

    #[test]
    fn test_playable_and_slave_extensions() {
        assert!(input_item_is_master("movie.MKV"));
        assert!(!input_item_is_master("subtitle.srt"));
        assert_eq!(input_item_slave_get_type("Movie.En.SRT"), Some(SlaveType::Spu));
        assert_eq!(input_item_slave_get_type("commentary.ac3"), Some(SlaveType::Generic));
        assert!(input_item_playable("clip.webm"));
        assert!(input_item_playable("sub.vtt"));
        assert!(!input_item_playable("notes.txt"));
    }

    #[test]
    fn test_readdir_helper_sort_unflatten_and_slave_matching() {
        let root_item = InputItem::new_directory(
            Some("file:///media"),
            Some("media"),
            InputItemNetType::Local,
        );
        root_item
            .add_option(":ignore-filetypes=srt,idx,sub", VLC_INPUT_OPTION_TRUSTED)
            .unwrap();
        let root_node = InputItemNode::create(Arc::clone(&root_item));

        let mut rdh = VlcReaddirHelper::init(Arc::clone(&root_node), None);
        rdh.add_item(
            "file:///media/sub/ep10.mkv",
            Some("sub/ep10.mkv"),
            None,
            InputItemType::File,
            InputItemNetType::Local,
        )
        .unwrap();
        rdh.add_item(
            "file:///media/sub/ep2.mkv",
            Some("sub/ep2.mkv"),
            None,
            InputItemType::File,
            InputItemNetType::Local,
        )
        .unwrap();
        rdh.add_item(
            "file:///media/sub/ep2.en.srt",
            Some("sub/ep2.en.srt"),
            None,
            InputItemType::File,
            InputItemNetType::Local,
        )
        .unwrap();
        rdh.finish(true);

        let root_guard = root_node.lock().unwrap();
        assert_eq!(root_guard.children.len(), 1);
        let sub_dir = root_guard.children[0].lock().unwrap();
        assert_eq!(sub_dir.item.get_name().as_deref(), Some("sub"));
        assert_eq!(sub_dir.children.len(), 2);

        // Natural filename ordering puts ep2.mkv before ep10.mkv.
        let first = sub_dir.children[0].lock().unwrap();
        let second = sub_dir.children[1].lock().unwrap();
        assert_eq!(first.item.get_name().as_deref(), Some("ep2.mkv"));
        assert_eq!(second.item.get_name().as_deref(), Some("ep10.mkv"));

        // Subtitle slave attached to ep2.mkv with MatchLeft priority.
        let slaves = first.item.slaves();
        assert_eq!(slaves.len(), 1);
        assert_eq!(slaves[0].slave_type, SlaveType::Spu);
        assert_eq!(slaves[0].priority, SlavePriority::MatchLeft);
        assert_eq!(slaves[0].uri, "file:///media/sub/ep2.en.srt");
    }

    #[test]
    fn test_filename_sanitize_and_epg_lifecycle() {
        assert_eq!(filename_sanitize("  a/b:c*d?  "), "__a_b_c_d___");
        assert_eq!(filename_sanitize(".."), "__");

        let item = InputItem::new_stream(Some("udp://@239.0.0.1:1234"), Some("Live TV"), INPUT_DURATION_INDEFINITE);
        let mut epg = VlcEpg::new(10, 42);
        epg.present = true;
        epg.add_event(VlcEpgEvent {
            start: 1000,
            duration: 1800,
            id: 7,
            name: Some("News".to_owned()),
            short_description: None,
            description: None,
            description_items: Vec::new(),
            rating: 0,
        });
        epg.set_current(1000);
        item.set_epg(&epg, true);

        let mut updated_evt = VlcEpgEvent::new(7, 1000, 3600);
        updated_evt.name = Some("Extended News".to_owned());
        item.set_epg_event(&updated_evt);

        let (tables, current_idx, _) = item.epg_tables();
        assert_eq!(current_idx, Some(0));
        assert_eq!(tables[0].events[0].name.as_deref(), Some("Extended News"));

        item.set_epg_offline();
        let (_, current_after_offline, _) = item.epg_tables();
        assert_eq!(current_after_offline, None);
    }

    #[test]
    fn test_update_tracks_info_and_flattened_readdir() {
        let item = InputItem::new(Some("file:///video/clip.mp4"), Some("clip.mp4"));
        let mut video_fmt = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"H264"));
        video_fmt.bitrate = 4_000_000;
        item.update_tracks_info(&video_fmt, "video/0", true);

        let mut updated_fmt = video_fmt.clone();
        updated_fmt.bitrate = 6_000_000;
        item.update_tracks_info(&updated_fmt, "video/0", false);

        let audio_fmt = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"MP4A"));
        item.update_tracks_info(&audio_fmt, "audio/1", false);

        let tracks = item.es_tracks();
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].id, "video/0");
        assert!(tracks[0].id_stable);
        assert_eq!(tracks[0].es.bitrate, 6_000_000);
        assert_eq!(tracks[1].id, "audio/1");
        assert!(!tracks[1].id_stable);

        // Exercise VlcReaddirHelper::add_item with flatten=true and distinct lifetimes.
        let root_item = InputItem::new_directory(
            Some("file:///archive"),
            Some("archive"),
            InputItemNetType::Local,
        );
        let root_node = InputItemNode::create(root_item);
        let cfg = ReaddirHelperConfig {
            flatten: true,
            ..ReaddirHelperConfig::default()
        };
        let mut rdh = VlcReaddirHelper::init(Arc::clone(&root_node), Some(cfg));
        let owned_flatpath = String::from("nested/dir/movie.mkv");
        let added = rdh
            .add_item(
                "file:///archive/nested/dir/movie.mkv",
                Some(owned_flatpath.as_str()),
                None,
                InputItemType::File,
                InputItemNetType::Local,
            )
            .unwrap()
            .expect("flattened item should be added");
        assert_eq!(added.get_name().as_deref(), Some("nested/dir/movie.mkv"));

        {
            let short_lived_filename = String::from("custom.mkv");
            let added2 = rdh
                .add_item(
                    "file:///archive/nested/dir/custom.mkv",
                    Some(owned_flatpath.as_str()),
                    Some(short_lived_filename.as_str()),
                    InputItemType::File,
                    InputItemNetType::Local,
                )
                .unwrap()
                .expect("explicit filename item should be added");
            assert_eq!(added2.get_name().as_deref(), Some("custom.mkv"));
        }

        rdh.finish(true);
        assert_eq!(root_node.lock().unwrap().children.len(), 2);
    }
}
