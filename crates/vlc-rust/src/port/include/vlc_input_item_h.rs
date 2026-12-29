//! Pure-Rust port of `videolan/vlc` `include/vlc_input_item.h`.
//!
//! Upstream provenance:
//! - Source: `include/vlc_input_item.h` (~631 LOC) from `videolan/vlc`
//! - Copyright (C) 1999-2009 VLC authors and VideoLAN
//! - Authors: Christophe Massiot, Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Defines core input item types, metadata accessors, info categories, slave
//! descriptors, item trees (`InputItemNode`), parser interfaces, input statistics,
//! and the directory-reading helper (`ReaddirHelper`).

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::prelude::*;

/// Dummy URI for node/directory items (`INPUT_ITEM_URI_NOP`).
pub const INPUT_ITEM_URI_NOP: &str = "vlc://nop";

/// Placeholder duration for items with no known duration at creation time
/// (`INPUT_DURATION_UNSET`).
pub const INPUT_DURATION_UNSET: VlcTick = VLC_TICK_INVALID;

/// Known indefinite duration for live/continuous sources (`INPUT_DURATION_INDEFINITE`).
pub const INPUT_DURATION_INDEFINITE: VlcTick = -1;

/// Default record filename prefix template (`INPUT_RECORD_PREFIX`).
pub const INPUT_RECORD_PREFIX: &str = "vlc-record-%Y-%m-%d-%Hh%Mm%Ss-$ N-$ p";

/// Allow VLC to trust the given input option (`VLC_INPUT_OPTION_TRUSTED`).
pub const VLC_INPUT_OPTION_TRUSTED: u32 = 0x2;

/// Add the option unless the same option is already present (`VLC_INPUT_OPTION_UNIQUE`).
pub const VLC_INPUT_OPTION_UNIQUE: u32 = 0x100;

/// Number of real variants in [`InputItemType`] (`ITEM_TYPE_NUMBER`).
pub const INPUT_ITEM_TYPE_COUNT: usize = 8;

/// Known master container/video extensions in alphabetical order (`MASTER_EXTENSIONS`).
pub const MASTER_EXTENSIONS: &[&str] = &[
    "asf", "avi", "divx", "f4v", "flv", "m1v", "m2v", "m4v", "mkv", "mov", "mp2", "mp2v", "mp4",
    "mp4v", "mpe", "mpeg", "mpeg1", "mpeg2", "mpeg4", "mpg", "mpv2", "mxf", "ogv", "ogx", "ps",
    "vro", "webm", "wmv", "wtv",
];

/// Known subtitle slave extensions in alphabetical order (`SLAVE_SPU_EXTENSIONS`).
pub const SLAVE_SPU_EXTENSIONS: &[&str] = &[
    "aqt", "ass", "cdg", "dks", "idx", "jss", "mpl2", "mpsub", "pjs", "psb", "rt", "sami", "sbv",
    "scc", "smi", "srt", "ssa", "stl", "sub", "tt", "ttml", "usf", "vtt", "webvtt",
];

/// Known audio slave extensions in alphabetical order (`SLAVE_AUDIO_EXTENSIONS`).
pub const SLAVE_AUDIO_EXTENSIONS: &[&str] = &[
    "aac", "ac3", "dts", "dtshd", "eac3", "flac", "m4a", "mp3", "pcm",
];

/// Key-value information entry inside an [`InfoCategory`] (`struct info_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    pub name: String,
    pub value: String,
}

impl Info {
    /// Creates a new [`Info`] entry.
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }
}

/// Named category of [`Info`] entries (`struct info_category_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InfoCategory {
    pub name: String,
    pub infos: Vec<Info>,
}

impl InfoCategory {
    /// Creates an empty [`InfoCategory`] with the given name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            infos: Vec::new(),
        }
    }

    /// Returns `true` if the category is hidden (`info_category_IsHidden`).
    ///
    /// Infos from hidden categories (names starting with `'.'`) should not be
    /// displayed directly by UI modules.
    pub fn is_hidden(&self) -> bool {
        self.name.starts_with('.')
    }

    /// Finds an info entry by name.
    pub fn find(&self, name: &str) -> Option<&Info> {
        self.infos.iter().find(|info| info.name == name)
    }

    /// Adds or updates an info entry in this category.
    pub fn set(&mut self, name: impl Into<String>, value: impl Into<String>) {
        let name = name.into();
        let value = value.into();
        if let Some(existing) = self.infos.iter_mut().find(|info| info.name == name) {
            existing.value = value;
        } else {
            self.infos.push(Info { name, value });
        }
    }

    /// Removes an info entry by name, returning `true` if it existed.
    pub fn remove(&mut self, name: &str) -> bool {
        if let Some(idx) = self.infos.iter().position(|info| info.name == name) {
            self.infos.remove(idx);
            true
        } else {
            false
        }
    }
}

/// Classification of an input item (`enum input_item_type_e`).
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

/// Network locality classification of an input item (`enum input_item_net_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum InputItemNetType {
    #[default]
    Unknown = 0,
    Net = 1,
    Local = 2,
}

/// Kind of media slave attached to an input item (`enum slave_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum SlaveType {
    Spu = 0,
    Generic = 1,
}

/// Match priority for an auto-detected or user-supplied slave (`enum slave_priority`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(u8)]
pub enum SlavePriority {
    MatchNone = 1,
    MatchRight = 2,
    MatchLeft = 3,
    MatchAll = 4,
    User = 5,
}

/// Attached slave resource (`struct input_item_slave`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItemSlave {
    pub slave_type: SlaveType,
    pub priority: SlavePriority,
    pub forced: bool,
    pub uri: String,
}

impl InputItemSlave {
    /// Creates a new slave entry (`input_item_slave_New`).
    pub fn new(
        uri: impl Into<String>,
        slave_type: SlaveType,
        priority: SlavePriority,
    ) -> Self {
        Self {
            slave_type,
            priority,
            forced: false,
            uri: uri.into(),
        }
    }
}

/// Elementary stream descriptor attached to an [`InputItem`] (`struct input_item_es`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItemEs {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub es_id: i32,
    pub group: i32,
    pub priority: i32,
    pub bitrate: u32,
    pub language: Option<String>,
    pub description: Option<String>,
    pub id: String,
    pub id_stable: bool,
}

impl Default for InputItemEs {
    fn default() -> Self {
        Self {
            category: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            original_fourcc: VlcFourcc::default(),
            es_id: -1,
            group: 0,
            priority: 0,
            bitrate: 0,
            language: None,
            description: None,
            id: String::new(),
            id_stable: false,
        }
    }
}

/// Input option paired with option flags (`ppsz_options` / `optflagv`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputOption {
    pub option: String,
    pub flags: u32,
}

/// Named opaque value stored on an [`InputItem`] (`input_item_opaque_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputItemOpaque {
    pub name: String,
    pub value: VlcValue,
}

/// EPG entry summary attached to an [`InputItem`] (`vlc_epg_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputEpgEntry {
    pub id: u32,
    pub source_id: u16,
    pub name: String,
    pub present: bool,
}

/// Attachment summary emitted during item parsing (`input_attachment_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

/// Standard VLC metadata keys mirrored from the `INPUT_META(...)` macros
/// (`vlc_meta_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MetaType {
    Title,
    Artist,
    AlbumArtist,
    Genre,
    Copyright,
    Album,
    TrackNumber,
    Description,
    Rating,
    Date,
    Setting,
    Url,
    Language,
    NowPlaying,
    EsNowPlaying,
    Publisher,
    EncodedBy,
    ArtworkUrl,
    TrackId,
    TrackTotal,
    Director,
    Season,
    Episode,
    ShowName,
    Actors,
    DiscNumber,
    DiscTotal,
    Compilation,
}

impl MetaType {
    /// Returns the canonical string key used in [`VlcMeta`].
    pub const fn as_key(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Artist => "artist",
            Self::AlbumArtist => "album_artist",
            Self::Genre => "genre",
            Self::Copyright => "copyright",
            Self::Album => "album",
            Self::TrackNumber => "track_number",
            Self::Description => "description",
            Self::Rating => "rating",
            Self::Date => "date",
            Self::Setting => "setting",
            Self::Url => "url",
            Self::Language => "language",
            Self::NowPlaying => "now_playing",
            Self::EsNowPlaying => "es_now_playing",
            Self::Publisher => "publisher",
            Self::EncodedBy => "encoded_by",
            Self::ArtworkUrl => "artwork_url",
            Self::TrackId => "track_id",
            Self::TrackTotal => "track_total",
            Self::Director => "director",
            Self::Season => "season",
            Self::Episode => "episode",
            Self::ShowName => "show_name",
            Self::Actors => "actors",
            Self::DiscNumber => "disc_number",
            Self::DiscTotal => "disc_total",
            Self::Compilation => "compilation",
        }
    }
}

/// Real-time playback, demux, decoder, video, and audio statistics (`struct input_stats_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InputStats {
    /* Input */
    pub read_packets: u64,
    pub read_bytes: u64,
    pub input_bitrate: f32,

    /* Demux */
    pub demux_read_packets: u64,
    pub demux_read_bytes: u64,
    pub demux_bitrate: f32,
    pub demux_corrupted: u64,
    pub demux_discontinuity: u64,

    /* Decoders */
    pub decoded_audio: u64,
    pub decoded_video: u64,

    /* Vout */
    pub displayed_pictures: u64,
    pub late_pictures: u64,
    pub lost_pictures: u64,

    /* Aout */
    pub played_abuffers: u64,
    pub lost_abuffers: u64,
}

/// Internal locked state of an [`InputItem`].
#[derive(Debug, Clone)]
pub struct InputItemData {
    pub name: Option<String>,
    pub uri: Option<String>,
    pub options: Vec<InputOption>,
    pub opaques: Vec<InputItemOpaque>,
    pub duration: VlcTick,
    pub categories: Vec<InfoCategory>,
    pub es_vec: Vec<InputItemEs>,
    pub stats: Option<InputStats>,
    pub meta: VlcMeta,
    pub extra_meta: HashMap<String, String>,
    pub epg: Vec<InputEpgEntry>,
    pub epg_time: i64,
    pub epg_table: Option<InputEpgEntry>,
    pub slaves: Vec<InputItemSlave>,
    pub item_type: InputItemType,
    pub is_network: bool,
    pub preparsed: bool,
    pub art_fetched: bool,
}

impl Default for InputItemData {
    fn default() -> Self {
        Self {
            name: None,
            uri: None,
            options: Vec::new(),
            opaques: Vec::new(),
            duration: INPUT_DURATION_UNSET,
            categories: Vec::new(),
            es_vec: Vec::new(),
            stats: None,
            meta: VlcMeta::new(),
            extra_meta: HashMap::new(),
            epg: Vec::new(),
            epg_time: 0,
            epg_table: None,
            slaves: Vec::new(),
            item_type: InputItemType::Unknown,
            is_network: false,
            preparsed: false,
            art_fetched: false,
        }
    }
}

/// Thread-safe, reference-counted input item descriptor (`struct input_item_t`).
#[derive(Debug, Clone)]
pub struct InputItem {
    inner: Arc<Mutex<InputItemData>>,
}

impl InputItem {
    fn lock_data(&self) -> MutexGuard<'_, InputItemData> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Creates a new input item with explicit type and network flags (`input_item_NewExt`).
    pub fn new_ext(
        uri: Option<&str>,
        name: Option<&str>,
        duration: VlcTick,
        item_type: InputItemType,
        net_type: InputItemNetType,
    ) -> Self {
        let is_network = match item_type {
            InputItemType::Stream => true,
            _ => matches!(net_type, InputItemNetType::Net),
        };
        let resolved_name = name.map(str::to_owned).or_else(|| uri.map(str::to_owned));
        let data = InputItemData {
            name: resolved_name,
            uri: uri.map(str::to_owned),
            duration,
            item_type,
            is_network,
            ..InputItemData::default()
        };
        Self {
            inner: Arc::new(Mutex::new(data)),
        }
    }

    /// Creates a new generic input item (`input_item_New`).
    pub fn new(uri: Option<&str>, name: Option<&str>) -> Self {
        Self::new_ext(
            uri,
            name,
            INPUT_DURATION_UNSET,
            InputItemType::Unknown,
            InputItemNetType::Unknown,
        )
    }

    /// Creates a capture-card input item (`input_item_NewCard`).
    pub fn new_card(uri: Option<&str>, name: Option<&str>) -> Self {
        Self::new_ext(
            uri,
            name,
            INPUT_DURATION_INDEFINITE,
            InputItemType::Card,
            InputItemNetType::Local,
        )
    }

    /// Creates a disc input item (`input_item_NewDisc`).
    pub fn new_disc(uri: Option<&str>, name: Option<&str>, duration: VlcTick) -> Self {
        Self::new_ext(
            uri,
            name,
            duration,
            InputItemType::Disc,
            InputItemNetType::Local,
        )
    }

    /// Creates a network stream input item (`input_item_NewStream`).
    pub fn new_stream(uri: Option<&str>, name: Option<&str>, duration: VlcTick) -> Self {
        Self::new_ext(
            uri,
            name,
            duration,
            InputItemType::Stream,
            InputItemNetType::Net,
        )
    }

    /// Creates a directory input item (`input_item_NewDirectory`).
    pub fn new_directory(
        uri: Option<&str>,
        name: Option<&str>,
        net_type: InputItemNetType,
    ) -> Self {
        Self::new_ext(
            uri,
            name,
            INPUT_DURATION_UNSET,
            InputItemType::Directory,
            net_type,
        )
    }

    /// Creates a file input item (`input_item_NewFile`).
    pub fn new_file(
        uri: Option<&str>,
        name: Option<&str>,
        duration: VlcTick,
        net_type: InputItemNetType,
    ) -> Self {
        Self::new_ext(uri, name, duration, InputItemType::File, net_type)
    }

    /// Returns another handle sharing the same underlying item (`input_item_Hold`).
    pub fn hold(&self) -> Self {
        self.clone()
    }

    /// Creates a deep independent copy of this item (`input_item_Copy`).
    pub fn deep_copy(&self) -> Self {
        let snapshot = self.lock_data().clone();
        Self {
            inner: Arc::new(Mutex::new(snapshot)),
        }
    }

    /// Updates `self` with fields from `src` (`input_item_Update`).
    pub fn update_from(&self, src: &Self) -> VlcResult<()> {
        if Arc::ptr_eq(&self.inner, &src.inner) {
            return Ok(());
        }
        let snapshot = src.lock_data().clone();
        let mut dst = self.lock_data();
        *dst = snapshot;
        Ok(())
    }

    /// Returns the item's type and network flag (`input_item_GetType`).
    pub fn item_type(&self) -> (InputItemType, bool) {
        let guard = self.lock_data();
        (guard.item_type, guard.is_network)
    }

    /// Sets the item's display name (`input_item_SetName`).
    pub fn set_name(&self, name: &str) {
        self.lock_data().name = Some(name.to_owned());
    }

    /// Returns the item's display name (`input_item_GetName`).
    pub fn name(&self) -> Option<String> {
        self.lock_data().name.clone()
    }

    /// Returns the `Title` metadata if non-empty, otherwise falls back to the item name
    /// (`input_item_GetTitleFbName`).
    pub fn title_fb_name(&self) -> Option<String> {
        let guard = self.lock_data();
        if let Some(title) = guard.meta.get(MetaType::Title.as_key()) {
            if !title.is_empty() {
                return Some(title.to_owned());
            }
        }
        guard.name.clone()
    }

    /// Returns `NowPlaying` metadata, falling back to `ESNowPlaying`
    /// (`input_item_GetNowPlayingFb`).
    pub fn now_playing_fb(&self) -> Option<String> {
        let guard = self.lock_data();
        if let Some(np) = guard.meta.get(MetaType::NowPlaying.as_key()) {
            if !np.is_empty() {
                return Some(np.to_owned());
            }
        }
        guard
            .meta
            .get(MetaType::EsNowPlaying.as_key())
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    }

    /// Sets the item's URI/MRL (`input_item_SetURI`).
    pub fn set_uri(&self, uri: &str) {
        self.lock_data().uri = Some(uri.to_owned());
    }

    /// Returns the item's URI/MRL (`input_item_GetURI`).
    pub fn uri(&self) -> Option<String> {
        self.lock_data().uri.clone()
    }

    /// Returns the item's duration in VLC ticks (`input_item_GetDuration`).
    pub fn duration(&self) -> VlcTick {
        self.lock_data().duration
    }

    /// Sets the item's duration in VLC ticks (`input_item_SetDuration`).
    pub fn set_duration(&self, duration: VlcTick) {
        self.lock_data().duration = duration;
    }

    /// Returns whether the item has been preparsed (`input_item_IsPreparsed`).
    pub fn is_preparsed(&self) -> bool {
        self.lock_data().preparsed
    }

    /// Marks the item's preparsed state.
    pub fn set_preparsed(&self, preparsed: bool) {
        self.lock_data().preparsed = preparsed;
    }

    /// Returns whether artwork has been fetched (`input_item_IsArtFetched`).
    pub fn is_art_fetched(&self) -> bool {
        self.lock_data().art_fetched
    }

    /// Marks the item's artwork-fetched state.
    pub fn set_art_fetched(&self, fetched: bool) {
        self.lock_data().art_fetched = fetched;
    }

    /// Adds a single option to the item (`input_item_AddOption`).
    pub fn add_option(&self, option: &str, flags: u32) -> VlcResult<()> {
        if option.is_empty() {
            return Err(VlcError::InvalidArg("empty input option".to_owned()));
        }
        let mut guard = self.lock_data();
        if (flags & VLC_INPUT_OPTION_UNIQUE) != 0
            && guard.options.iter().any(|existing| existing.option == option)
        {
            return Ok(());
        }
        guard.options.push(InputOption {
            option: option.to_owned(),
            flags,
        });
        Ok(())
    }

    /// Adds multiple options to the item (`input_item_AddOptions`).
    pub fn add_options(&self, options: &[&str], flags: u32) -> VlcResult<()> {
        for opt in options {
            self.add_option(opt, flags)?;
        }
        Ok(())
    }

    /// Copies all options from `parent` onto `self` (`input_item_CopyOptions`).
    pub fn copy_options_from(&self, parent: &Self) {
        if Arc::ptr_eq(&self.inner, &parent.inner) {
            return;
        }
        let parent_opts = parent.lock_data().options.clone();
        self.lock_data().options.extend(parent_opts);
    }

    /// Returns a snapshot of configured options.
    pub fn options(&self) -> Vec<InputOption> {
        self.lock_data().options.clone()
    }

    /// Attaches a named opaque value to the item (`input_item_AddOpaque`).
    pub fn add_opaque(&self, name: &str, value: VlcValue) -> VlcResult<()> {
        if name.is_empty() {
            return Err(VlcError::InvalidArg("empty opaque name".to_owned()));
        }
        self.lock_data().opaques.push(InputItemOpaque {
            name: name.to_owned(),
            value,
        });
        Ok(())
    }

    /// Returns a snapshot of attached opaque values.
    pub fn opaques(&self) -> Vec<InputItemOpaque> {
        self.lock_data().opaques.clone()
    }

    /// Adds a slave to the item (`input_item_AddSlave`).
    pub fn add_slave(&self, slave: InputItemSlave) -> VlcResult<()> {
        if slave.uri.is_empty() {
            return Err(VlcError::InvalidArg("empty slave uri".to_owned()));
        }
        self.lock_data().slaves.push(slave);
        Ok(())
    }

    /// Returns a snapshot of attached slaves.
    pub fn slaves(&self) -> Vec<InputItemSlave> {
        self.lock_data().slaves.clone()
    }

    /// Sets a standard metadata field (`input_item_SetMeta`).
    pub fn set_meta(&self, meta_type: MetaType, val: Option<&str>) {
        let mut guard = self.lock_data();
        match val {
            Some(v) => guard.meta.set(meta_type.as_key(), v),
            None => {
                guard.meta.fields.remove(meta_type.as_key());
            }
        }
    }

    /// Returns `true` if the stored metadata matches `val` case-insensitively
    /// (`input_item_MetaMatch`).
    pub fn meta_match(&self, meta_type: MetaType, val: &str) -> bool {
        let guard = self.lock_data();
        guard
            .meta
            .get(meta_type.as_key())
            .is_some_and(|existing| existing.eq_ignore_ascii_case(val))
    }

    /// Gets a standard metadata field (`input_item_GetMeta`).
    pub fn get_meta(&self, meta_type: MetaType) -> Option<String> {
        self.lock_data()
            .meta
            .get(meta_type.as_key())
            .map(str::to_owned)
    }

    /// Gets an extra (custom) metadata field (`input_item_GetMetaExtra`).
    pub fn get_meta_extra(&self, name: &str) -> Option<String> {
        self.lock_data().extra_meta.get(name).cloned()
    }

    /// Lists all extra metadata field names (`input_item_GetMetaExtraNames`).
    pub fn get_meta_extra_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.lock_data().extra_meta.keys().cloned().collect();
        names.sort();
        names
    }

    /// Sets or removes an extra metadata field (`input_item_SetMetaExtra`).
    pub fn set_meta_extra(&self, name: &str, value: Option<&str>) {
        let mut guard = self.lock_data();
        match value {
            Some(v) => {
                guard.extra_meta.insert(name.to_owned(), v.to_owned());
            }
            None => {
                guard.extra_meta.remove(name);
            }
        }
    }

    /// Gets an info value from `(category, name)` (`input_item_GetInfo`).
    pub fn get_info(&self, category: &str, name: &str) -> Option<String> {
        let guard = self.lock_data();
        guard
            .categories
            .iter()
            .find(|cat| cat.name == category)
            .and_then(|cat| cat.find(name))
            .map(|info| info.value.clone())
    }

    /// Adds or updates an info entry under `category` (`input_item_AddInfo`).
    pub fn add_info(&self, category: &str, name: &str, value: &str) -> VlcResult<()> {
        if category.is_empty() || name.is_empty() {
            return Err(VlcError::InvalidArg(
                "info category and name must be non-empty".to_owned(),
            ));
        }
        let mut guard = self.lock_data();
        if let Some(cat) = guard.categories.iter_mut().find(|c| c.name == category) {
            cat.set(name, value);
        } else {
            let mut cat = InfoCategory::new(category);
            cat.set(name, value);
            guard.categories.push(cat);
        }
        Ok(())
    }

    /// Deletes an info entry from `category` (`input_item_DelInfo`).
    pub fn del_info(&self, category: &str, name: &str) -> VlcResult<()> {
        let mut guard = self.lock_data();
        let Some(cat_idx) = guard.categories.iter().position(|c| c.name == category) else {
            return Err(VlcError::NotFound(category.to_owned()));
        };
        if !guard.categories[cat_idx].remove(name) {
            return Err(VlcError::NotFound(name.to_owned()));
        }
        if guard.categories[cat_idx].infos.is_empty() {
            guard.categories.remove(cat_idx);
        }
        Ok(())
    }

    /// Replaces the matching category in this item (`input_item_ReplaceInfos`).
    pub fn replace_infos(&self, category: InfoCategory) {
        let mut guard = self.lock_data();
        if let Some(existing) = guard
            .categories
            .iter_mut()
            .find(|c| c.name == category.name)
        {
            *existing = category;
        } else {
            guard.categories.push(category);
        }
    }

    /// Merges entries from `category` into this item (`input_item_MergeInfos`).
    pub fn merge_infos(&self, category: InfoCategory) {
        let mut guard = self.lock_data();
        if let Some(existing) = guard
            .categories
            .iter_mut()
            .find(|c| c.name == category.name)
        {
            for info in category.infos {
                existing.set(info.name, info.value);
            }
        } else {
            guard.categories.push(category);
        }
    }

    /// Records a numeric stat under the hidden `".stat"` category (`input_item_AddStat`).
    pub fn add_stat(&self, stat_type: &str, value: u64) -> VlcResult<()> {
        self.add_info(".stat", stat_type, &value.to_string())
    }

    /// Returns a snapshot of all info categories.
    pub fn categories(&self) -> Vec<InfoCategory> {
        self.lock_data().categories.clone()
    }

    /// Adds or replaces an elementary stream descriptor.
    pub fn add_es(&self, es: InputItemEs) {
        self.lock_data().es_vec.push(es);
    }

    /// Returns a snapshot of elementary stream descriptors.
    pub fn es_list(&self) -> Vec<InputItemEs> {
        self.lock_data().es_vec.clone()
    }

    /// Sets playback statistics (`p_stats`).
    pub fn set_stats(&self, stats: InputStats) {
        self.lock_data().stats = Some(stats);
    }

    /// Returns a snapshot of playback statistics.
    pub fn stats(&self) -> Option<InputStats> {
        self.lock_data().stats.clone()
    }

    /// Creates a sanitized output filename from `path`, `prefix`, and `extension`
    /// (`input_item_CreateFilename`).
    pub fn create_filename(
        &self,
        path: &str,
        prefix: &str,
        extension: Option<&str>,
    ) -> VlcResult<String> {
        if path.is_empty() {
            return Err(VlcError::InvalidArg("empty base path".to_owned()));
        }
        let item_name = self.name().unwrap_or_else(|| "vlc".to_owned());
        let now_playing = self.now_playing_fb().unwrap_or_default();

        let expanded = prefix
            .replace("$ N", &item_name)
            .replace("$N", &item_name)
            .replace("$ p", &now_playing)
            .replace("$p", &now_playing);

        let sanitized = sanitize_filename_component(expanded.trim());
        let stem = if sanitized.is_empty() {
            "vlc-record".to_owned()
        } else {
            sanitized
        };

        let file_name = match extension.map(str::trim).filter(|ext| !ext.is_empty()) {
            Some(ext) => format!("{stem}.{}", ext.trim_start_matches('.')),
            None => stem,
        };

        let joined = Path::new(path).join(file_name);
        Ok(joined.to_string_lossy().into_owned())
    }

    pub fn set_title(&self, val: Option<&str>) {
        self.set_meta(MetaType::Title, val);
    }
    pub fn get_title(&self) -> Option<String> {
        self.get_meta(MetaType::Title)
    }

    pub fn set_artist(&self, val: Option<&str>) {
        self.set_meta(MetaType::Artist, val);
    }
    pub fn get_artist(&self) -> Option<String> {
        self.get_meta(MetaType::Artist)
    }

    pub fn set_album_artist(&self, val: Option<&str>) {
        self.set_meta(MetaType::AlbumArtist, val);
    }
    pub fn get_album_artist(&self) -> Option<String> {
        self.get_meta(MetaType::AlbumArtist)
    }

    pub fn set_genre(&self, val: Option<&str>) {
        self.set_meta(MetaType::Genre, val);
    }
    pub fn get_genre(&self) -> Option<String> {
        self.get_meta(MetaType::Genre)
    }

    pub fn set_copyright(&self, val: Option<&str>) {
        self.set_meta(MetaType::Copyright, val);
    }
    pub fn get_copyright(&self) -> Option<String> {
        self.get_meta(MetaType::Copyright)
    }

    pub fn set_album(&self, val: Option<&str>) {
        self.set_meta(MetaType::Album, val);
    }
    pub fn get_album(&self) -> Option<String> {
        self.get_meta(MetaType::Album)
    }

    pub fn set_track_number(&self, val: Option<&str>) {
        self.set_meta(MetaType::TrackNumber, val);
    }
    pub fn get_track_number(&self) -> Option<String> {
        self.get_meta(MetaType::TrackNumber)
    }

    pub fn set_track_num(&self, val: Option<&str>) {
        self.set_track_number(val);
    }
    pub fn get_track_num(&self) -> Option<String> {
        self.get_track_number()
    }

    pub fn set_description(&self, val: Option<&str>) {
        self.set_meta(MetaType::Description, val);
    }
    pub fn get_description(&self) -> Option<String> {
        self.get_meta(MetaType::Description)
    }

    pub fn set_rating(&self, val: Option<&str>) {
        self.set_meta(MetaType::Rating, val);
    }
    pub fn get_rating(&self) -> Option<String> {
        self.get_meta(MetaType::Rating)
    }

    pub fn set_date(&self, val: Option<&str>) {
        self.set_meta(MetaType::Date, val);
    }
    pub fn get_date(&self) -> Option<String> {
        self.get_meta(MetaType::Date)
    }

    pub fn set_setting(&self, val: Option<&str>) {
        self.set_meta(MetaType::Setting, val);
    }
    pub fn get_setting(&self) -> Option<String> {
        self.get_meta(MetaType::Setting)
    }

    pub fn set_url(&self, val: Option<&str>) {
        self.set_meta(MetaType::Url, val);
    }
    pub fn get_url(&self) -> Option<String> {
        self.get_meta(MetaType::Url)
    }

    pub fn set_language(&self, val: Option<&str>) {
        self.set_meta(MetaType::Language, val);
    }
    pub fn get_language(&self) -> Option<String> {
        self.get_meta(MetaType::Language)
    }

    pub fn set_now_playing(&self, val: Option<&str>) {
        self.set_meta(MetaType::NowPlaying, val);
    }
    pub fn get_now_playing(&self) -> Option<String> {
        self.get_meta(MetaType::NowPlaying)
    }

    pub fn set_es_now_playing(&self, val: Option<&str>) {
        self.set_meta(MetaType::EsNowPlaying, val);
    }
    pub fn get_es_now_playing(&self) -> Option<String> {
        self.get_meta(MetaType::EsNowPlaying)
    }

    pub fn set_publisher(&self, val: Option<&str>) {
        self.set_meta(MetaType::Publisher, val);
    }
    pub fn get_publisher(&self) -> Option<String> {
        self.get_meta(MetaType::Publisher)
    }

    pub fn set_encoded_by(&self, val: Option<&str>) {
        self.set_meta(MetaType::EncodedBy, val);
    }
    pub fn get_encoded_by(&self) -> Option<String> {
        self.get_meta(MetaType::EncodedBy)
    }

    pub fn set_artwork_url(&self, val: Option<&str>) {
        self.set_meta(MetaType::ArtworkUrl, val);
    }
    pub fn get_artwork_url(&self) -> Option<String> {
        self.get_meta(MetaType::ArtworkUrl)
    }

    pub fn set_art_url(&self, val: Option<&str>) {
        self.set_artwork_url(val);
    }
    pub fn get_art_url(&self) -> Option<String> {
        self.get_artwork_url()
    }

    pub fn set_track_id(&self, val: Option<&str>) {
        self.set_meta(MetaType::TrackId, val);
    }
    pub fn get_track_id(&self) -> Option<String> {
        self.get_meta(MetaType::TrackId)
    }

    pub fn set_track_total(&self, val: Option<&str>) {
        self.set_meta(MetaType::TrackTotal, val);
    }
    pub fn get_track_total(&self) -> Option<String> {
        self.get_meta(MetaType::TrackTotal)
    }

    pub fn set_director(&self, val: Option<&str>) {
        self.set_meta(MetaType::Director, val);
    }
    pub fn get_director(&self) -> Option<String> {
        self.get_meta(MetaType::Director)
    }

    pub fn set_season(&self, val: Option<&str>) {
        self.set_meta(MetaType::Season, val);
    }
    pub fn get_season(&self) -> Option<String> {
        self.get_meta(MetaType::Season)
    }

    pub fn set_episode(&self, val: Option<&str>) {
        self.set_meta(MetaType::Episode, val);
    }
    pub fn get_episode(&self) -> Option<String> {
        self.get_meta(MetaType::Episode)
    }

    pub fn set_show_name(&self, val: Option<&str>) {
        self.set_meta(MetaType::ShowName, val);
    }
    pub fn get_show_name(&self) -> Option<String> {
        self.get_meta(MetaType::ShowName)
    }

    pub fn set_actors(&self, val: Option<&str>) {
        self.set_meta(MetaType::Actors, val);
    }
    pub fn get_actors(&self) -> Option<String> {
        self.get_meta(MetaType::Actors)
    }

    pub fn set_disc_number(&self, val: Option<&str>) {
        self.set_meta(MetaType::DiscNumber, val);
    }
    pub fn get_disc_number(&self) -> Option<String> {
        self.get_meta(MetaType::DiscNumber)
    }

    pub fn set_disc_total(&self, val: Option<&str>) {
        self.set_meta(MetaType::DiscTotal, val);
    }
    pub fn get_disc_total(&self) -> Option<String> {
        self.get_meta(MetaType::DiscTotal)
    }

    pub fn set_compilation(&self, val: Option<&str>) {
        self.set_meta(MetaType::Compilation, val);
    }
    pub fn get_compilation(&self) -> Option<String> {
        self.get_meta(MetaType::Compilation)
    }
}

/// Tree node holding an [`InputItem`] and its child subitems (`struct input_item_node_t`).
#[derive(Debug, Clone)]
pub struct InputItemNode {
    pub item: InputItem,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    /// Creates a root node for `item` (`input_item_node_Create`).
    pub fn create(item: InputItem) -> Self {
        Self {
            item,
            children: Vec::new(),
        }
    }

    /// Appends a child node wrapping `item` and returns a mutable reference to it
    /// (`input_item_node_AppendItem`).
    pub fn append_item(&mut self, item: InputItem) -> &mut InputItemNode {
        self.children.push(InputItemNode::create(item));
        let last = self.children.len() - 1;
        &mut self.children[last]
    }

    /// Appends an already constructed child node (`input_item_node_AppendNode`).
    pub fn append_node(&mut self, child: InputItemNode) {
        self.children.push(child);
    }

    /// Removes and returns the child node at `index` (`input_item_node_RemoveNode`).
    pub fn remove_node(&mut self, index: usize) -> Option<InputItemNode> {
        if index < self.children.len() {
            Some(self.children.remove(index))
        } else {
            None
        }
    }
}

/// Completion status delivered to [`InputItemParserCallbacks::on_ended`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParserStatus {
    Success,
    Timeout,
    Interrupted,
    Error(VlcError),
}

/// Callback interface for asynchronous input item parsing (`input_item_parser_cbs_t`).
pub trait InputItemParserCallbacks {
    /// Invoked when parsing finishes (`on_ended`).
    fn on_ended(&mut self, item: &InputItem, status: ParserStatus);

    /// Invoked when a subtree of child items is discovered (`on_subtree_added`).
    fn on_subtree_added(&mut self, _item: &InputItem, _subtree: InputItemNode) {}

    /// Invoked when attachments are discovered (`on_attachments_added`).
    fn on_attachments_added(&mut self, _item: &InputItem, _attachments: &[InputAttachment]) {}
}

/// Configuration for [`InputItemParserId::parse`] (`struct input_item_parser_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct InputItemParserCfg {
    pub subitems: bool,
    pub interact: bool,
}

/// Handle representing an active or completed item parse (`input_item_parser_id_t`).
#[derive(Debug, Clone)]
pub struct InputItemParserId {
    item: InputItem,
    cfg: InputItemParserCfg,
    interrupted: Arc<AtomicBool>,
    ended: Arc<AtomicBool>,
}

impl InputItemParserId {
    /// Starts parsing `item` with the supplied callbacks (`input_item_Parse`).
    pub fn parse<C: InputItemParserCallbacks>(
        item: InputItem,
        cfg: InputItemParserCfg,
        callbacks: &mut C,
    ) -> Self {
        let parser = Self {
            item: item.hold(),
            cfg,
            interrupted: Arc::new(AtomicBool::new(false)),
            ended: Arc::new(AtomicBool::new(false)),
        };

        let status = if parser.item.uri().is_some() {
            parser.item.set_preparsed(true);
            ParserStatus::Success
        } else {
            ParserStatus::Error(VlcError::InvalidArg("input item has no URI".to_owned()))
        };

        if !parser.ended.swap(true, Ordering::SeqCst) {
            callbacks.on_ended(&parser.item, status);
        }
        parser
    }

    /// Returns the parser configuration.
    pub fn config(&self) -> InputItemParserCfg {
        self.cfg
    }

    /// Returns `true` if [`Self::interrupt`] has been called.
    pub fn is_interrupted(&self) -> bool {
        self.interrupted.load(Ordering::SeqCst)
    }

    /// Interrupts parsing (`input_item_parser_id_Interrupt`).
    pub fn interrupt<C: InputItemParserCallbacks>(&self, callbacks: Option<&mut C>) {
        self.interrupted.store(true, Ordering::SeqCst);
        if !self.ended.swap(true, Ordering::SeqCst) {
            if let Some(cbs) = callbacks {
                cbs.on_ended(&self.item, ParserStatus::Interrupted);
            }
        }
    }

    /// Releases the parser, interrupting first if still active (`input_item_parser_id_Release`).
    pub fn release<C: InputItemParserCallbacks>(self, callbacks: Option<&mut C>) {
        if !self.ended.load(Ordering::SeqCst) {
            self.interrupt(callbacks);
        }
    }
}

/// Directory-reading helper that builds and optionally sorts an [`InputItemNode`] tree
/// (`struct vlc_readdir_helper`).
#[derive(Debug, Clone)]
pub struct ReaddirHelper {
    pub node: InputItemNode,
    pub sub_autodetect_fuzzy: i32,
    pub show_hiddenfiles: bool,
    pub flatten: bool,
    pub ignored_exts: Vec<String>,
    dir_items: HashMap<String, usize>,
}

impl ReaddirHelper {
    /// Initializes a directory-reading helper around `node` (`vlc_readdir_helper_init`).
    pub fn init(
        node: InputItemNode,
        sub_autodetect_fuzzy: i32,
        show_hiddenfiles: bool,
        flatten: bool,
        ignored_exts: Option<&str>,
    ) -> Self {
        let parsed_ignored = ignored_exts
            .unwrap_or("")
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.trim_start_matches('.').to_ascii_lowercase())
            .collect();

        Self {
            node,
            sub_autodetect_fuzzy,
            show_hiddenfiles,
            flatten,
            ignored_exts: parsed_ignored,
            dir_items: HashMap::new(),
        }
    }

    /// Adds an entry to the directory tree (`vlc_readdir_helper_additem`).
    ///
    /// When `flatpath` is provided and `flatten` is `false`, intermediate directory
    /// nodes separated by `'/'` are created automatically. Returns `Ok(None)` if the
    /// item is filtered out (hidden file or ignored extension).
    pub fn add_item(
        &mut self,
        uri: &str,
        flatpath: Option<&str>,
        filename: Option<&str>,
        item_type: InputItemType,
        net_type: InputItemNetType,
    ) -> VlcResult<Option<InputItem>> {
        if uri.is_empty() {
            return Err(VlcError::InvalidArg("empty item URI".to_owned()));
        }

        let effective_name = match filename {
            Some(f) if !f.is_empty() => f,
            _ => match flatpath {
                Some(fp) if !fp.is_empty() => fp.rsplit('/').next().unwrap_or(fp),
                _ => {
                    return Err(VlcError::InvalidArg(
                        "either flatpath or filename must be valid".to_owned(),
                    ));
                }
            },
        };

        if !self.show_hiddenfiles && effective_name.starts_with('.') {
            return Ok(None);
        }

        if item_type != InputItemType::Directory {
            if let Some(ext) = extract_extension(effective_name) {
                if self.ignored_exts.iter().any(|ignored| ignored == &ext) {
                    return Ok(None);
                }
            }
        }

        let target_node = if !self.flatten {
            match flatpath {
                Some(fp) if fp.contains('/') => {
                    let parts: Vec<&str> = fp.split('/').filter(|s| !s.is_empty()).collect();
                    if parts.len() > 1 {
                        ensure_dir_path(&mut self.node, &parts[..parts.len() - 1], net_type)
                    } else {
                        &mut self.node
                    }
                }
                _ => &mut self.node,
            }
        } else {
            &mut self.node
        };

        let item = InputItem::new_ext(
            Some(uri),
            Some(effective_name),
            INPUT_DURATION_UNSET,
            item_type,
            net_type,
        );
        target_node.append_item(item.hold());
        if item_type == InputItemType::Directory {
            let idx = target_node.children.len().saturating_sub(1);
            self.dir_items.insert(uri.to_owned(), idx);
        }
        Ok(Some(item))
    }

    /// Returns the number of tracked directory entries.
    pub fn dir_count(&self) -> usize {
        self.dir_items.len()
    }

    /// Finalizes the directory tree (`vlc_readdir_helper_finish`).
    ///
    /// When `success` is `true`, child nodes are sorted recursively with directories
    /// before files, ordered case-insensitively by item name.
    pub fn finish(mut self, success: bool) -> InputItemNode {
        if success {
            sort_node_recursive(&mut self.node);
        }
        self.node
    }
}

/// Checks whether a URI or file path has a playable media extension (`input_item_Playable`).
pub fn input_item_playable(uri_or_path: &str) -> bool {
    let Some(ext) = extract_extension(uri_or_path) else {
        return false;
    };
    MASTER_EXTENSIONS.binary_search(&ext.as_str()).is_ok()
        || SLAVE_AUDIO_EXTENSIONS.binary_search(&ext.as_str()).is_ok()
}

/// Determines the [`SlaveType`] for a URI or filename based on its extension
/// (`input_item_slave_GetType`).
pub fn input_item_slave_get_type(uri_or_path: &str) -> Option<SlaveType> {
    let ext = extract_extension(uri_or_path)?;
    if SLAVE_SPU_EXTENSIONS.binary_search(&ext.as_str()).is_ok() {
        Some(SlaveType::Spu)
    } else if SLAVE_AUDIO_EXTENSIONS.binary_search(&ext.as_str()).is_ok() {
        Some(SlaveType::Generic)
    } else {
        None
    }
}

fn extract_extension(uri_or_path: &str) -> Option<String> {
    let without_fragment = uri_or_path.split('#').next().unwrap_or(uri_or_path);
    let without_query = without_fragment
        .split('?')
        .next()
        .unwrap_or(without_fragment);
    let segment = without_query
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(without_query);
    let (_, ext) = segment.rsplit_once('.')?;
    if ext.is_empty() {
        None
    } else {
        Some(ext.to_ascii_lowercase())
    }
}

fn sanitize_filename_component(input: &str) -> String {
    input
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            other => other,
        })
        .collect()
}

fn ensure_dir_path<'a>(
    root: &'a mut InputItemNode,
    dirs: &[&str],
    net_type: InputItemNetType,
) -> &'a mut InputItemNode {
    let mut current = root;
    for dir_name in dirs {
        let existing_idx = current.children.iter().position(|child| {
            let (ty, _) = child.item.item_type();
            ty == InputItemType::Directory && child.item.name().as_deref() == Some(*dir_name)
        });
        let idx = if let Some(idx) = existing_idx {
            idx
        } else {
            let dir_item = InputItem::new_directory(Some(INPUT_ITEM_URI_NOP), Some(dir_name), net_type);
            current.append_item(dir_item);
            current.children.len() - 1
        };
        current = &mut current.children[idx];
    }
    current
}

fn sort_node_recursive(node: &mut InputItemNode) {
    for child in &mut node.children {
        sort_node_recursive(child);
    }
    node.children.sort_by(|a, b| {
        let (a_ty, _) = a.item.item_type();
        let (b_ty, _) = b.item.item_type();
        let a_is_dir = a_ty == InputItemType::Directory;
        let b_is_dir = b_ty == InputItemType::Directory;
        b_is_dir.cmp(&a_is_dir).then_with(|| {
            let a_name = a.item.name().unwrap_or_default().to_ascii_lowercase();
            let b_name = b.item.name().unwrap_or_default().to_ascii_lowercase();
            a_name.cmp(&b_name)
        })
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestCallbacks {
        ended_statuses: Vec<ParserStatus>,
    }

    impl InputItemParserCallbacks for TestCallbacks {
        fn on_ended(&mut self, _item: &InputItem, status: ParserStatus) {
            self.ended_statuses.push(status);
        }
    }

    #[test]
    fn extension_tables_are_sorted_and_classify_correctly() {
        assert!(MASTER_EXTENSIONS.windows(2).all(|w| w[0] < w[1]));
        assert!(SLAVE_SPU_EXTENSIONS.windows(2).all(|w| w[0] < w[1]));
        assert!(SLAVE_AUDIO_EXTENSIONS.windows(2).all(|w| w[0] < w[1]));

        assert!(input_item_playable("file:///media/movie.MKV?t=10#chap1"));
        assert!(input_item_playable("C:\\Audio\\track.flac"));
        assert!(!input_item_playable("notes.txt"));

        assert_eq!(input_item_slave_get_type("subtitles.SRT"), Some(SlaveType::Spu));
        assert_eq!(
            input_item_slave_get_type("dubbing.eac3"),
            Some(SlaveType::Generic)
        );
        assert_eq!(input_item_slave_get_type("movie.mp4"), None);
    }

    #[test]
    fn item_metadata_info_and_options_behave_faithfully() {
        let item = InputItem::new_file(
            Some("file:///tmp/demo.mp4"),
            Some("demo.mp4"),
            vlc_tick_from_sec(125),
            InputItemNetType::Local,
        );
        assert_eq!(item.duration(), vlc_tick_from_sec(125));
        assert_eq!(item.item_type(), (InputItemType::File, false));
        assert_eq!(item.title_fb_name().as_deref(), Some("demo.mp4"));

        item.set_title(Some("Demo Video"));
        assert_eq!(item.title_fb_name().as_deref(), Some("Demo Video"));
        assert!(item.meta_match(MetaType::Title, "demo video"));

        item.set_es_now_playing(Some("Track B"));
        assert_eq!(item.now_playing_fb().as_deref(), Some("Track B"));
        item.set_now_playing(Some("Track A"));
        assert_eq!(item.now_playing_fb().as_deref(), Some("Track A"));

        item.add_option(":no-audio", VLC_INPUT_OPTION_UNIQUE).unwrap();
        item.add_option(":no-audio", VLC_INPUT_OPTION_UNIQUE).unwrap();
        assert_eq!(item.options().len(), 1);

        item.add_stat("read_bytes", 4096).unwrap();
        let cats = item.categories();
        assert_eq!(cats.len(), 1);
        assert!(cats[0].is_hidden());
        assert_eq!(item.get_info(".stat", "read_bytes").as_deref(), Some("4096"));
    }

    #[test]
    fn readdir_helper_unflattens_filters_and_sorts() {
        let root = InputItem::new_directory(
            Some(INPUT_ITEM_URI_NOP),
            Some("Root"),
            InputItemNetType::Local,
        );
        let mut rdh = ReaddirHelper::init(
            InputItemNode::create(root),
            3,
            false,
            false,
            Some("tmp, bak"),
        );

        assert!(
            rdh.add_item(
                "file:///root/.hidden.mkv",
                Some(".hidden.mkv"),
                None,
                InputItemType::File,
                InputItemNetType::Local,
            )
            .unwrap()
            .is_none()
        );
        assert!(
            rdh.add_item(
                "file:///root/cache.BAK",
                Some("cache.BAK"),
                None,
                InputItemType::File,
                InputItemNetType::Local,
            )
            .unwrap()
            .is_none()
        );

        rdh.add_item(
            "file:///root/z_song.flac",
            Some("z_song.flac"),
            None,
            InputItemType::File,
            InputItemNetType::Local,
        )
        .unwrap();
        rdh.add_item(
            "file:///root/Albums/Live/01.mp3",
            Some("Albums/Live/01.mp3"),
            None,
            InputItemType::File,
            InputItemNetType::Local,
        )
        .unwrap();

        let tree = rdh.finish(true);
        assert_eq!(tree.children.len(), 2);
        assert_eq!(tree.children[0].item.name().as_deref(), Some("Albums"));
        assert_eq!(
            tree.children[0].children[0].item.name().as_deref(),
            Some("Live")
        );
        assert_eq!(
            tree.children[0].children[0].children[0].item.name().as_deref(),
            Some("01.mp3")
        );
        assert_eq!(tree.children[1].item.name().as_deref(), Some("z_song.flac"));
    }

    #[test]
    fn parser_lifecycle_and_update_work() {
        let item = InputItem::new(Some("file:///video.mkv"), Some("video.mkv"));
        let mut cbs = TestCallbacks {
            ended_statuses: Vec::new(),
        };
        let parser = InputItemParserId::parse(item.hold(), InputItemParserCfg::default(), &mut cbs);
        assert!(item.is_preparsed());
        assert_eq!(cbs.ended_statuses, vec![ParserStatus::Success]);
        parser.release::<TestCallbacks>(None);

        let updated = InputItem::new_stream(
            Some("https://example.com/live.m3u8"),
            Some("Live"),
            INPUT_DURATION_INDEFINITE,
        );
        item.update_from(&updated).unwrap();
        assert_eq!(item.duration(), INPUT_DURATION_INDEFINITE);
        assert_eq!(item.item_type(), (InputItemType::Stream, true));
    }

    #[test]
    fn readdir_helper_tracks_explicit_directories() {
        let root = InputItem::new_directory(
            Some(INPUT_ITEM_URI_NOP),
            Some("Root"),
            InputItemNetType::Local,
        );
        let mut rdh = ReaddirHelper::init(InputItemNode::create(root), 3, false, false, None);

        let dir_item = rdh
            .add_item(
                "file:///root/Season1",
                None,
                Some("Season1"),
                InputItemType::Directory,
                InputItemNetType::Local,
            )
            .unwrap()
            .expect("directory item should be added");

        assert_eq!(rdh.dir_count(), 1);
        assert_eq!(dir_item.name().as_deref(), Some("Season1"));
        assert_eq!(dir_item.item_type(), (InputItemType::Directory, false));

        let tree = rdh.finish(true);
        assert_eq!(tree.children.len(), 1);
        assert_eq!(tree.children[0].item.name().as_deref(), Some("Season1"));
    }
}
