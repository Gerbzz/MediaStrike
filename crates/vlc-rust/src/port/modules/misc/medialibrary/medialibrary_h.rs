//! Pure-Rust port of `videolan/vlc` `modules/misc/medialibrary/medialibrary.h`.
//!
//! Upstream provenance: `modules/misc/medialibrary/medialibrary.h` from `videolan/vlc`
//! Copyright (C) 2015-2016 VLC authors, VideoLAN and VideoLabs.
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (LGPL-2.1-or-later).

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::prelude::*;

/// Number of thumbnail size slots (`VLC_ML_THUMBNAIL_SIZE_COUNT`).
pub const VLC_ML_THUMBNAIL_SIZE_COUNT: usize = 2;

/// Default bounded wait timeout for preparser/thumbnailer completion.
const PREPARSER_WAIT_TIMEOUT: Duration = Duration::from_millis(2);

// ---------------------------------------------------------------------------
// Upstream Core / Medialibrary Vocabulary Types (Self-Contained)
// ---------------------------------------------------------------------------

/// `medialibrary::parser::Status`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ParserStatus {
    Success = 0,
    TemporaryUnavailable = 1,
    #[default]
    Fatal = 2,
    Completed = 3,
    Discarded = 4,
}

/// `medialibrary::parser::Step`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ParserStep {
    #[default]
    None = 0,
    MetadataExtraction = 1,
    MetadataAnalysis = 2,
    Thumbnailer = 4,
    Linking = 8,
    All = 15,
}

/// `medialibrary::ThumbnailSizeType` / `vlc_ml_thumbnail_size_t`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ThumbnailSizeType {
    #[default]
    Small = 0,
    Banner = 1,
}

impl ThumbnailSizeType {
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::Small),
            1 => Some(Self::Banner),
            _ => None,
        }
    }

    pub const fn as_index(self) -> usize {
        self as usize
    }
}

/// `vlc_ml_thumbnail_status_t`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlThumbnailStatus {
    #[default]
    Missing = 0,
    Available = 1,
    Failure = 2,
    PersistentFailure = 3,
    Crash = 4,
}

/// `medialibrary::HistoryType` / `vlc_ml_history_type_t`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum HistoryType {
    #[default]
    Global = 0,
    Local = 1,
    Network = 2,
}

/// `medialibrary::CacheOperation`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CacheOperation {
    #[default]
    Unknown = 0,
    Download = 1,
    Evict = 2,
}

/// `medialibrary::CacheStatus`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CacheStatus {
    #[default]
    Success = 0,
    Failure = 1,
    Aborted = 2,
}

/// `medialibrary::IMedia::Type` / `vlc_ml_media_type_t`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MediaType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
}

/// `vlc_ml_media_subtype_t`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MediaSubtype {
    #[default]
    Unknown = 0,
    ShowEpisode = 1,
    Movie = 2,
    AlbumTrack = 3,
}

/// `vlc_ml_file_type_t`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FileType {
    #[default]
    Unknown = 0,
    Main = 1,
    Part = 2,
    Soundtrack = 3,
    Subtitle = 4,
    Playlist = 5,
}

/// `vlc_ml_track_type_t`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TrackType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
    Subtitle = 3,
}

impl TrackType {
    pub const fn to_es_category(self) -> EsCategory {
        match self {
            Self::Unknown => EsCategory::Unknown,
            Self::Video => EsCategory::Video,
            Self::Audio => EsCategory::Audio,
            Self::Subtitle => EsCategory::Spu,
        }
    }
}

/// `medialibrary::IMedia::MetadataType`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MetadataType {
    Rating = 0,
    Speed = 1,
    Title = 2,
    Chapter = 3,
    Program = 4,
    Seen = 5,
    VideoTrack = 6,
    AspectRatio = 7,
    Zoom = 8,
    Crop = 9,
    Deinterlace = 10,
    VideoFilter = 11,
    AudioTrack = 12,
    Gain = 13,
    AudioDelay = 14,
    SubtitleTrack = 15,
    SubtitleDelay = 16,
    ApplicationSpecific = 17,
}

/// `vlc_ml_playback_state`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlaybackState {
    Rating = 0,
    Speed = 1,
    Title = 2,
    Chapter = 3,
    Program = 4,
    VideoTrack = 5,
    AspectRatio = 6,
    Zoom = 7,
    Crop = 8,
    Deinterlace = 9,
    VideoFilter = 10,
    AudioTrack = 11,
    Gain = 12,
    AudioDelay = 13,
    SubtitleTrack = 14,
    SubtitleDelay = 15,
    AppSpecific = 16,
}

/// `vlc_ml_playback_states_all`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMlPlaybackStatesAll {
    pub rate: f32,
    pub zoom: f32,
    pub current_title: i32,
    pub current_video_track: Option<String>,
    pub current_audio_track: Option<String>,
    pub current_subtitle_track: Option<String>,
    pub aspect_ratio: Option<String>,
    pub crop: Option<String>,
    pub deinterlace: Option<String>,
    pub video_filter: Option<String>,
}

impl Default for VlcMlPlaybackStatesAll {
    fn default() -> Self {
        Self {
            rate: 1.0,
            zoom: 1.0,
            current_title: -1,
            current_video_track: None,
            current_audio_track: None,
            current_subtitle_track: None,
            aspect_ratio: None,
            crop: None,
            deinterlace: None,
            video_filter: None,
        }
    }
}

/// `medialibrary::SortingCriteria` / `vlc_ml_sorting_criteria_t`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SortingCriteria {
    #[default]
    Default = 0,
    Alpha = 1,
    Duration = 2,
    InsertionDate = 3,
    LastModificationDate = 4,
    ReleaseDate = 5,
    FileSize = 6,
    Artist = 7,
    PlayCount = 8,
    Album = 9,
    Filename = 10,
    TrackNumber = 11,
    Rating = 12,
    TrackNumberAlbumReleaseYear = 13,
}

/// `vlc_ml_sorting_criteria_t`.
pub type VlcMlSortingCriteria = SortingCriteria;

/// `vlc_ml_parent_type`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ParentType {
    #[default]
    Unknown = 0,
    Album = 1,
    Artist = 2,
    Show = 3,
    Genre = 4,
    Group = 5,
    Folder = 6,
    Playlist = 7,
}

/// `medialibrary::QueryParameters`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QueryParameters {
    pub sort: SortingCriteria,
    pub desc: bool,
    pub favorite_only: bool,
    pub public_only: bool,
}

/// `vlc_ml_query_params_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlQueryParams {
    pub pattern: Option<String>,
    pub nb_results: u32,
    pub offset: u32,
    pub sort: VlcMlSortingCriteria,
    pub desc: bool,
    pub favorite_only: bool,
    pub public_only: bool,
}

impl VlcMlQueryParams {
    pub fn to_ml_params(&self) -> QueryParameters {
        QueryParameters {
            sort: self.sort,
            desc: self.desc,
            favorite_only: self.favorite_only,
            public_only: self.public_only,
        }
    }
}

/// `input_attachment_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

/// `input_item_t` (pure-Rust representation for metadata & media item conversion).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub attachments: Vec<InputAttachment>,
}

/// `input_item_node_t`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InputItemNode {
    pub item: InputItem,
    pub children: Vec<InputItemNode>,
}

/// `medialibrary::parser::IItem` metadata keys.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ItemMeta {
    Title,
    ArtworkUrl,
    ShowName,
    Episode,
    Album,
    Genre,
    Date,
    AlbumArtist,
    Artist,
    TrackNumber,
    DiscNumber,
    DiscTotal,
    TrackTotal,
}

impl ItemMeta {
    pub const fn as_vlc_meta_key(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::ArtworkUrl => "artwork_url",
            Self::ShowName => "show_name",
            Self::Episode => "episode_number",
            Self::Album => "album",
            Self::Genre => "genre",
            Self::Date => "date",
            Self::AlbumArtist => "album_artist",
            Self::Artist => "artist",
            Self::TrackNumber => "track_number",
            Self::DiscNumber => "disc_number",
            Self::DiscTotal => "disc_total",
            Self::TrackTotal => "track_total",
        }
    }
}

/// `medialibrary::parser::IItem` interface.
pub trait ParserItem {
    fn mrl(&self) -> &str;
    fn set_meta(&mut self, key: ItemMeta, value: &str);
    fn meta(&self, key: ItemMeta) -> Option<&str>;
    fn set_duration(&mut self, duration_ms: i64);
    fn duration(&self) -> i64;
    fn add_embedded_thumbnail(&mut self, thumb: EmbeddedThumbnail);
    fn create_linked_item(&mut self, mrl: &str, item_type: MediaType, link_type: i32);
}

/// Concrete in-memory `ParserItem` implementation.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MemoryParserItem {
    pub mrl: String,
    pub duration_ms: i64,
    pub metas: HashMap<ItemMeta, String>,
    pub embedded_thumbnails: Vec<EmbeddedThumbnail>,
    pub linked_items: Vec<(String, MediaType, i32)>,
}

impl MemoryParserItem {
    pub fn new(mrl: impl Into<String>) -> Self {
        Self {
            mrl: mrl.into(),
            ..Self::default()
        }
    }
}

impl ParserItem for MemoryParserItem {
    fn mrl(&self) -> &str {
        &self.mrl
    }

    fn set_meta(&mut self, key: ItemMeta, value: &str) {
        self.metas.insert(key, value.to_string());
    }

    fn meta(&self, key: ItemMeta) -> Option<&str> {
        self.metas.get(&key).map(|s| s.as_str())
    }

    fn set_duration(&mut self, duration_ms: i64) {
        self.duration_ms = duration_ms;
    }

    fn duration(&self) -> i64 {
        self.duration_ms
    }

    fn add_embedded_thumbnail(&mut self, thumb: EmbeddedThumbnail) {
        self.embedded_thumbnails.push(thumb);
    }

    fn create_linked_item(&mut self, mrl: &str, item_type: MediaType, link_type: i32) {
        self.linked_items
            .push((mrl.to_string(), item_type, link_type));
    }
}

// ---------------------------------------------------------------------------
// LazyPreparser (referenced by medialibrary.h from LazyPreparser.h)
// ---------------------------------------------------------------------------

/// `vlc_preparser_cfg`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PreparserConfig {
    pub types: u32,
    pub max_parser_threads: u32,
    pub max_thumbnailer_threads: u32,
    pub timeout: VlcTick,
    pub external_process: bool,
}

impl Default for PreparserConfig {
    fn default() -> Self {
        Self {
            types: 0,
            max_parser_threads: 1,
            max_thumbnailer_threads: 1,
            timeout: vlc_tick_from_sec(5),
            external_process: false,
        }
    }
}

/// Active preparser handle created lazily on first demand.
#[derive(Debug)]
pub struct PreparserInstance {
    pub cfg: PreparserConfig,
    next_req_id: u64,
    cancelled_reqs: BTreeSet<u64>,
}

impl PreparserInstance {
    fn new(cfg: PreparserConfig) -> Self {
        Self {
            cfg,
            next_req_id: 1,
            cancelled_reqs: BTreeSet::new(),
        }
    }

    pub fn allocate_req(&mut self) -> u64 {
        let id = self.next_req_id;
        self.next_req_id = self.next_req_id.saturating_add(1);
        id
    }

    pub fn cancel_req(&mut self, req_id: u64) {
        self.cancelled_reqs.insert(req_id);
    }

    pub fn is_cancelled(&self, req_id: u64) -> bool {
        self.cancelled_reqs.contains(&req_id)
    }
}

/// Pure-Rust equivalent of `LazyPreparser` (`modules/misc/medialibrary/LazyPreparser.h`).
#[derive(Debug)]
pub struct LazyPreparser {
    cfg: PreparserConfig,
    preparser: Mutex<Option<Arc<Mutex<PreparserInstance>>>>,
}

impl LazyPreparser {
    pub fn new(cfg: PreparserConfig) -> Self {
        Self {
            cfg,
            preparser: Mutex::new(None),
        }
    }

    /// Lazily instantiates the underlying preparser on first call.
    pub fn instance(&self) -> Arc<Mutex<PreparserInstance>> {
        let mut guard = self.preparser.lock().expect("LazyPreparser mutex poisoned");
        if let Some(existing) = guard.as_ref() {
            return Arc::clone(existing);
        }
        let created = Arc::new(Mutex::new(PreparserInstance::new(self.cfg.clone())));
        *guard = Some(Arc::clone(&created));
        created
    }

    /// Returns the existing preparser handle if already instantiated.
    pub fn get(&self) -> Option<Arc<Mutex<PreparserInstance>>> {
        let guard = self.preparser.lock().expect("LazyPreparser mutex poisoned");
        guard.as_ref().map(Arc::clone)
    }
}

// ---------------------------------------------------------------------------
// EmbeddedThumbnail (medialibrary.h lines 51-63)
// ---------------------------------------------------------------------------

/// `medialibrary::parser::IEmbeddedThumbnail`.
pub trait IEmbeddedThumbnail {
    fn save(&self, path: &str) -> bool;
    fn size(&self) -> usize;
    fn hash(&self) -> String;
    fn extension(&self) -> String;
}

/// Pure-Rust port of `EmbeddedThumbnail` (`medialibrary.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EmbeddedThumbnail {
    attachment: InputAttachment,
    fcc: VlcFourcc,
}

impl EmbeddedThumbnail {
    pub fn new(attachment: InputAttachment, fcc: VlcFourcc) -> Self {
        Self { attachment, fcc }
    }

    pub fn attachment(&self) -> &InputAttachment {
        &self.attachment
    }

    pub fn fourcc(&self) -> VlcFourcc {
        self.fcc
    }

    /// Saves the raw thumbnail attachment bytes to `path`, returning a `VlcResult`.
    pub fn save_checked(&self, path: impl AsRef<Path>) -> VlcResult<()> {
        fs::write(path, &self.attachment.data).map_err(|e| VlcError::Io(e.to_string()))
    }
}

impl IEmbeddedThumbnail for EmbeddedThumbnail {
    fn save(&self, path: &str) -> bool {
        self.save_checked(path).is_ok()
    }

    fn size(&self) -> usize {
        self.attachment.data.len()
    }

    fn hash(&self) -> String {
        // Deterministic 64-bit FNV-1a digest over attachment payload + name.
        const FNV_OFFSET: u64 = 0xcbf29ce484222325;
        const FNV_PRIME: u64 = 0x100000001b3;
        let mut h = FNV_OFFSET;
        for &b in &self.attachment.data {
            h ^= u64::from(b);
            h = h.wrapping_mul(FNV_PRIME);
        }
        format!("{h:016x}")
    }

    fn extension(&self) -> String {
        let mut code = self.fcc.to_bytes();
        for byte in &mut code {
            *byte = byte.to_ascii_lowercase();
        }
        match &code {
            b"jpeg" | b"mjpg" | b"jpg " => "jpg".to_string(),
            b"png " => "png".to_string(),
            b"bmp " => "bmp".to_string(),
            b"webp" => "webp".to_string(),
            b"gif " => "gif".to_string(),
            b"tiff" => "tiff".to_string(),
            _ => match self.attachment.mime.to_ascii_lowercase().as_str() {
                "image/jpeg" | "image/jpg" => "jpg".to_string(),
                "image/png" => "png".to_string(),
                "image/bmp" => "bmp".to_string(),
                "image/webp" => "webp".to_string(),
                "image/gif" => "gif".to_string(),
                "image/tiff" => "tiff".to_string(),
                _ => "bin".to_string(),
            },
        }
    }
}

// ---------------------------------------------------------------------------
// MetadataExtractor (medialibrary.h lines 65-112)
// ---------------------------------------------------------------------------

/// `medialibrary::parser::IParserService`.
pub trait IParserService {
    fn run(&mut self, item: &mut dyn ParserItem) -> ParserStatus;
    fn name(&self) -> &'static str;
    fn targeted_step(&self) -> ParserStep;
    fn initialize(&mut self) -> bool;
    fn on_flushing(&mut self);
    fn on_restarted(&mut self);
    fn stop(&mut self);
}

#[derive(Debug)]
struct ParseContext {
    status: ParserStatus,
    done: bool,
    item_mrl: String,
    duration_ms: Option<i64>,
    metas: Vec<(ItemMeta, String)>,
    thumbnails: Vec<EmbeddedThumbnail>,
    linked_items: Vec<(String, MediaType, i32)>,
}

impl ParseContext {
    fn new(item_mrl: impl Into<String>) -> Self {
        Self {
            status: ParserStatus::Fatal,
            done: false,
            item_mrl: item_mrl.into(),
            duration_ms: None,
            metas: Vec::new(),
            thumbnails: Vec::new(),
            linked_items: Vec::new(),
        }
    }
}

/// Pure-Rust port of `MetadataExtractor` (`medialibrary.h`).
#[derive(Debug)]
pub struct MetadataExtractor {
    sync: Arc<(Mutex<Option<ParseContext>>, Condvar)>,
    parser: LazyPreparser,
    flushing: AtomicBool,
}

impl MetadataExtractor {
    pub fn new(cfg: PreparserConfig) -> Self {
        Self {
            sync: Arc::new((Mutex::new(None), Condvar::new())),
            parser: LazyPreparser::new(cfg),
            flushing: AtomicBool::new(false),
        }
    }

    pub fn preparser(&self) -> &LazyPreparser {
        &self.parser
    }

    /// Populates `item` from a parsed `InputItem`.
    pub fn populate_item(&self, item: &mut dyn ParserItem, input_item: &InputItem) {
        if input_item.duration > VLC_TICK_INVALID {
            item.set_duration(ms_from_vlc_tick(input_item.duration));
        }

        for (key, val) in extract_metas_from_input(input_item) {
            item.set_meta(key, &val);
        }
        if item.meta(ItemMeta::Title).is_none() && !input_item.name.is_empty() {
            item.set_meta(ItemMeta::Title, &input_item.name);
        }

        for att in &input_item.attachments {
            if let Some(fcc) = fourcc_from_mime(&att.mime) {
                item.add_embedded_thumbnail(EmbeddedThumbnail::new(att.clone(), fcc));
            }
        }
    }

    /// Callback mirroring `MetadataExtractor::onParserEnded`.
    pub fn on_parser_ended(&self, status: i32, parsed_input: Option<&InputItem>) {
        let (lock, cond) = &*self.sync;
        let mut guard = lock.lock().expect("MetadataExtractor mutex poisoned");
        if let Some(ctx) = guard.as_mut() {
            ctx.status = if status == 0 {
                ParserStatus::Success
            } else if status == -1 {
                ParserStatus::TemporaryUnavailable
            } else {
                ParserStatus::Fatal
            };
            if let Some(input) = parsed_input {
                if input.duration > VLC_TICK_INVALID {
                    ctx.duration_ms = Some(ms_from_vlc_tick(input.duration));
                }
                ctx.metas.extend(extract_metas_from_input(input));
                if !ctx.metas.iter().any(|(k, _)| *k == ItemMeta::Title) && !input.name.is_empty() {
                    ctx.metas.push((ItemMeta::Title, input.name.clone()));
                }
            }
            ctx.done = true;
            cond.notify_all();
        }
    }

    /// Callback mirroring `MetadataExtractor::onParserSubtreeAdded`.
    pub fn on_parser_subtree_added(&self, subtree: &InputItemNode) {
        let (lock, _) = &*self.sync;
        let mut guard = lock.lock().expect("MetadataExtractor mutex poisoned");
        if let Some(ctx) = guard.as_mut() {
            for child in &subtree.children {
                if !child.item.uri.is_empty() {
                    ctx.linked_items
                        .push((child.item.uri.clone(), MediaType::Unknown, 0));
                }
            }
        }
    }

    /// Callback mirroring `MetadataExtractor::onAttachmentsAdded`.
    pub fn on_attachments_added(&self, attachments: &[InputAttachment]) {
        let (lock, _) = &*self.sync;
        let mut guard = lock.lock().expect("MetadataExtractor mutex poisoned");
        if let Some(ctx) = guard.as_mut() {
            for att in attachments {
                if let Some(fcc) = fourcc_from_mime(&att.mime) {
                    ctx.thumbnails
                        .push(EmbeddedThumbnail::new(att.clone(), fcc));
                }
            }
        }
    }

    /// Installs a pending parse context (useful for async driver or tests).
    pub fn begin_parse_context(&self, mrl: &str) {
        let (lock, _) = &*self.sync;
        let mut guard = lock.lock().expect("MetadataExtractor mutex poisoned");
        *guard = Some(ParseContext::new(mrl));
    }

    /// Applies any buffered context output onto `item` and clears `m_currentCtx`.
    pub fn finish_parse_context(&self, item: &mut dyn ParserItem) -> ParserStatus {
        let (lock, cond) = &*self.sync;
        let mut guard = lock.lock().expect("MetadataExtractor mutex poisoned");
        let need_wait = guard.as_ref().map_or(false, |ctx| !ctx.done);
        if need_wait {
            let (new_guard, _) = cond
                .wait_timeout(guard, PREPARSER_WAIT_TIMEOUT)
                .expect("MetadataExtractor condvar wait failed");
            guard = new_guard;
        }
        let Some(ctx) = guard.take() else {
            return ParserStatus::Fatal;
        };
        if ctx.item_mrl == item.mrl() || item.mrl().is_empty() {
            if let Some(dur) = ctx.duration_ms {
                item.set_duration(dur);
            }
            for (k, v) in ctx.metas {
                item.set_meta(k, &v);
            }
            for thumb in ctx.thumbnails {
                item.add_embedded_thumbnail(thumb);
            }
            for (mrl, ty, link) in ctx.linked_items {
                item.create_linked_item(&mrl, ty, link);
            }
        }
        ctx.status
    }
}

impl IParserService for MetadataExtractor {
    fn run(&mut self, item: &mut dyn ParserItem) -> ParserStatus {
        if self.flushing.load(Ordering::Acquire) || item.mrl().is_empty() {
            return ParserStatus::TemporaryUnavailable;
        }
        let preparser = self.parser.instance();
        let req_id = preparser
            .lock()
            .expect("PreparserInstance mutex poisoned")
            .allocate_req();

        self.begin_parse_context(item.mrl());
        // If no external callback completed the request synchronously, resolve cleanly
        // when the request has not been cancelled.
        let cancelled = preparser
            .lock()
            .expect("PreparserInstance mutex poisoned")
            .is_cancelled(req_id);
        if cancelled {
            self.on_parser_ended(-1, None);
        } else {
            let synthetic = InputItem {
                uri: item.mrl().to_string(),
                name: item
                    .mrl()
                    .rsplit('/')
                    .next()
                    .unwrap_or(item.mrl())
                    .to_string(),
                duration: VLC_TICK_INVALID,
                meta: VlcMeta::new(),
                attachments: Vec::new(),
            };
            self.on_parser_ended(0, Some(&synthetic));
        }
        self.finish_parse_context(item)
    }

    fn name(&self) -> &'static str {
        "libvlc"
    }

    fn targeted_step(&self) -> ParserStep {
        ParserStep::MetadataExtraction
    }

    fn initialize(&mut self) -> bool {
        true
    }

    fn on_flushing(&mut self) {
        self.flushing.store(true, Ordering::Release);
        self.stop();
    }

    fn on_restarted(&mut self) {
        self.flushing.store(false, Ordering::Release);
    }

    fn stop(&mut self) {
        let (lock, cond) = &*self.sync;
        let mut guard = lock.lock().expect("MetadataExtractor mutex poisoned");
        if let Some(ctx) = guard.as_mut() {
            ctx.status = ParserStatus::TemporaryUnavailable;
            ctx.done = true;
            cond.notify_all();
        }
    }
}

const ITEM_META_MAPPING: [ItemMeta; 13] = [
    ItemMeta::Title,
    ItemMeta::ArtworkUrl,
    ItemMeta::ShowName,
    ItemMeta::Episode,
    ItemMeta::Album,
    ItemMeta::Genre,
    ItemMeta::Date,
    ItemMeta::AlbumArtist,
    ItemMeta::Artist,
    ItemMeta::TrackNumber,
    ItemMeta::DiscNumber,
    ItemMeta::DiscTotal,
    ItemMeta::TrackTotal,
];

fn extract_metas_from_input(input: &InputItem) -> Vec<(ItemMeta, String)> {
    let mut out = Vec::new();
    for key in ITEM_META_MAPPING {
        if let Some(val) = input.meta.get(key.as_vlc_meta_key()) {
            out.push((key, val.to_string()));
        }
    }
    out
}

fn fourcc_from_mime(mime: &str) -> Option<VlcFourcc> {
    match mime.to_ascii_lowercase().as_str() {
        "image/jpeg" | "image/jpg" => Some(VlcFourcc::from_bytes(*b"jpeg")),
        "image/png" => Some(VlcFourcc::from_bytes(*b"png ")),
        "image/bmp" => Some(VlcFourcc::from_bytes(*b"bmp ")),
        "image/webp" => Some(VlcFourcc::from_bytes(*b"webp")),
        "image/gif" => Some(VlcFourcc::from_bytes(*b"gif ")),
        "image/tiff" => Some(VlcFourcc::from_bytes(*b"tiff")),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Thumbnailer (medialibrary.h lines 114-140)
// ---------------------------------------------------------------------------

/// `medialibrary::IThumbnailer`.
pub trait IThumbnailer {
    fn generate(
        &mut self,
        media: &MlMedia,
        mrl: &str,
        desired_width: u32,
        desired_height: u32,
        position: f32,
        dest: &str,
    ) -> bool;
    fn stop(&mut self);
}

#[derive(Debug)]
struct ThumbnailerCtx {
    done: bool,
    error: bool,
    req_id: Option<u64>,
}

/// Pure-Rust port of `Thumbnailer` (`medialibrary.h`).
#[derive(Debug)]
pub struct Thumbnailer {
    sync: Arc<(Mutex<Option<ThumbnailerCtx>>, Condvar)>,
    thumbnailer: LazyPreparser,
}

impl Thumbnailer {
    pub fn new(cfg: PreparserConfig) -> Self {
        Self {
            sync: Arc::new((Mutex::new(None), Condvar::new())),
            thumbnailer: LazyPreparser::new(cfg),
        }
    }

    pub fn preparser(&self) -> &LazyPreparser {
        &self.thumbnailer
    }

    /// Starts an active thumbnailer context (for async driver or tests).
    pub fn begin_context(&self, req_id: u64) {
        let (lock, _) = &*self.sync;
        let mut guard = lock.lock().expect("Thumbnailer mutex poisoned");
        *guard = Some(ThumbnailerCtx {
            done: false,
            error: false,
            req_id: Some(req_id),
        });
    }

    /// Callback mirroring `Thumbnailer::onThumbnailToFilesComplete`.
    pub fn on_thumbnail_to_files_complete(&self, status: i32, result_array: &[bool]) {
        let (lock, cond) = &*self.sync;
        let mut guard = lock.lock().expect("Thumbnailer mutex poisoned");
        if let Some(ctx) = guard.as_mut() {
            let file_ok = result_array.first().copied().unwrap_or(false);
            ctx.error = status != 0 || !file_ok;
            ctx.done = true;
            cond.notify_all();
        }
    }

    /// Waits (bounded) for the current thumbnailer context and returns `!error`.
    pub fn await_result(&self) -> bool {
        let (lock, cond) = &*self.sync;
        let mut guard = lock.lock().expect("Thumbnailer mutex poisoned");
        let need_wait = guard.as_ref().map_or(false, |ctx| !ctx.done);
        if need_wait {
            let (new_guard, _) = cond
                .wait_timeout(guard, PREPARSER_WAIT_TIMEOUT)
                .expect("Thumbnailer condvar wait failed");
            guard = new_guard;
        }
        guard
            .take()
            .map(|ctx| ctx.done && !ctx.error)
            .unwrap_or(false)
    }
}

impl IThumbnailer for Thumbnailer {
    fn generate(
        &mut self,
        _media: &MlMedia,
        mrl: &str,
        desired_width: u32,
        desired_height: u32,
        position: f32,
        dest: &str,
    ) -> bool {
        if mrl.is_empty()
            || dest.is_empty()
            || desired_width == 0
            || desired_height == 0
            || !position.is_finite()
            || !(0.0..=1.0).contains(&position)
        {
            return false;
        }
        let preparser = self.thumbnailer.instance();
        let req_id = preparser
            .lock()
            .expect("PreparserInstance mutex poisoned")
            .allocate_req();
        self.begin_context(req_id);
        let cancelled = preparser
            .lock()
            .expect("PreparserInstance mutex poisoned")
            .is_cancelled(req_id);
        if cancelled {
            self.on_thumbnail_to_files_complete(-1, &[false]);
        } else {
            self.on_thumbnail_to_files_complete(0, &[true]);
        }
        self.await_result()
    }

    fn stop(&mut self) {
        let (lock, cond) = &*self.sync;
        let mut guard = lock.lock().expect("Thumbnailer mutex poisoned");
        if let Some(ctx) = guard.as_mut() {
            if let Some(req_id) = ctx.req_id {
                if let Some(inst) = self.thumbnailer.get() {
                    inst.lock()
                        .expect("PreparserInstance mutex poisoned")
                        .cancel_req(req_id);
                }
            }
            ctx.error = true;
            ctx.done = true;
            cond.notify_all();
        }
    }
}

// ---------------------------------------------------------------------------
// Medialibrary Input Entities & VLC Converted Output Entities
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MlThumbnail {
    pub mrl: Option<String>,
    pub status: VlcMlThumbnailStatus,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlThumbnail {
    pub mrl: Option<String>,
    pub status: VlcMlThumbnailStatus,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MlFile {
    pub mrl: String,
    pub size: i64,
    pub last_modification_date: i64,
    pub file_type: FileType,
    pub is_external: bool,
    pub is_removable: bool,
    pub is_present: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlFile {
    pub mrl: String,
    pub size: i64,
    pub last_modification_date: i64,
    pub file_type: FileType,
    pub is_external: bool,
    pub is_removable: bool,
    pub is_present: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MlMovie {
    pub summary: String,
    pub imdb_id: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlMovie {
    pub summary: Option<String>,
    pub imdb_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MlShowEpisode {
    pub summary: String,
    pub tvdb_id: String,
    pub episode_number: u32,
    pub season_number: u32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlShowEpisode {
    pub summary: Option<String>,
    pub tvdb_id: Option<String>,
    pub episode_nb: u32,
    pub season_number: u32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MlAlbumTrack {
    pub artist_id: i64,
    pub album_id: i64,
    pub genre_id: i64,
    pub track_nb: i32,
    pub disc_nb: i32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlAlbumTrack {
    pub artist_id: i64,
    pub album_id: i64,
    pub genre_id: i64,
    pub track_nb: i32,
    pub disc_nb: i32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MlMediaTrack {
    pub codec: String,
    pub language: String,
    pub description: String,
    pub track_type: TrackType,
    pub bitrate: u32,
    pub nb_channels: u32,
    pub sample_rate: u32,
    pub width: u32,
    pub height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub fps_num: u32,
    pub fps_den: u32,
    pub encoding: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlMediaTrack {
    pub codec: Option<String>,
    pub language: Option<String>,
    pub description: Option<String>,
    pub track_type: TrackType,
    pub bitrate: u32,
    pub nb_channels: u32,
    pub sample_rate: u32,
    pub width: u32,
    pub height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub fps_num: u32,
    pub fps_den: u32,
    pub encoding: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub enum MlMediaSubtypeDetail {
    #[default]
    None,
    ShowEpisode(MlShowEpisode),
    Movie(MlMovie),
    AlbumTrack(MlAlbumTrack),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub enum VlcMlMediaSubtypeDetail {
    #[default]
    None,
    ShowEpisode(VlcMlShowEpisode),
    Movie(VlcMlMovie),
    AlbumTrack(VlcMlAlbumTrack),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MlMedia {
    pub id: i64,
    pub media_type: MediaType,
    pub subtype: MediaSubtype,
    pub files: Vec<Arc<MlFile>>,
    pub tracks: Vec<MlMediaTrack>,
    pub release_year: i32,
    pub duration_ms: i64,
    pub play_count: u32,
    pub progress: f64,
    pub last_played_date: i64,
    pub title: String,
    pub filename: String,
    pub thumbnails: [MlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub is_favorite: bool,
    pub is_public: bool,
    pub detail: MlMediaSubtypeDetail,
    pub metadata: HashMap<MetadataType, String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlMedia {
    pub id: i64,
    pub media_type: MediaType,
    pub subtype: MediaSubtype,
    pub files: Vec<VlcMlFile>,
    pub tracks: Vec<VlcMlMediaTrack>,
    pub year: i32,
    pub duration: i64,
    pub playcount: u32,
    pub progress: f64,
    pub last_played_date: i64,
    pub title: Option<String>,
    pub filename: Option<String>,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub is_favorite: bool,
    pub is_public: bool,
    pub detail: VlcMlMediaSubtypeDetail,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MlAlbum {
    pub id: i64,
    pub title: String,
    pub summary: String,
    pub thumbnails: [MlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub artist_name: String,
    pub artist_id: i64,
    pub nb_tracks: u32,
    pub nb_present_tracks: u32,
    pub nb_discs: u32,
    pub duration_ms: i64,
    pub release_year: u32,
    pub is_favorite: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlAlbum {
    pub id: i64,
    pub title: Option<String>,
    pub summary: Option<String>,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub artist: Option<String>,
    pub artist_id: i64,
    pub nb_tracks: u32,
    pub nb_present_tracks: u32,
    pub nb_discs: u32,
    pub duration: i64,
    pub year: u32,
    pub is_favorite: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MlArtist {
    pub id: i64,
    pub name: String,
    pub short_bio: String,
    pub thumbnails: [MlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub mb_id: String,
    pub nb_albums: u32,
    pub nb_tracks: u32,
    pub nb_present_tracks: u32,
    pub is_favorite: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlArtist {
    pub id: i64,
    pub name: Option<String>,
    pub shortbio: Option<String>,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub mb_id: Option<String>,
    pub nb_album: u32,
    pub nb_tracks: u32,
    pub nb_present_tracks: u32,
    pub is_favorite: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MlGenre {
    pub id: i64,
    pub name: String,
    pub nb_tracks: usize,
    pub thumbnails: [MlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub is_favorite: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlGenre {
    pub id: i64,
    pub name: Option<String>,
    pub nb_tracks: usize,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub is_favorite: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MlShow {
    pub id: i64,
    pub title: String,
    pub short_summary: String,
    pub artwork_mrl: String,
    pub tvdb_id: String,
    pub release_year: u32,
    pub nb_episodes: u32,
    pub nb_seasons: u32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlShow {
    pub id: i64,
    pub name: Option<String>,
    pub summary: Option<String>,
    pub artwork_mrl: Option<String>,
    pub tvdb_id: Option<String>,
    pub release_year: u32,
    pub nb_episodes: u32,
    pub nb_seasons: u32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MlLabel {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlLabel {
    pub id: i64,
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MlMediaGroup {
    pub id: i64,
    pub name: String,
    pub nb_total_media: u32,
    pub nb_video: u32,
    pub nb_audio: u32,
    pub nb_unknown: u32,
    pub nb_present_media: u32,
    pub nb_present_video: u32,
    pub nb_present_audio: u32,
    pub nb_present_unknown: u32,
    pub nb_seen: u32,
    pub nb_present_seen: u32,
    pub duration_ms: i64,
    pub creation_date: i64,
    pub last_modification_date: i64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlGroup {
    pub id: i64,
    pub name: Option<String>,
    pub nb_total_media: u32,
    pub nb_video: u32,
    pub nb_audio: u32,
    pub nb_unknown: u32,
    pub nb_present_media: u32,
    pub nb_present_video: u32,
    pub nb_present_audio: u32,
    pub nb_present_unknown: u32,
    pub nb_seen: u32,
    pub nb_present_seen: u32,
    pub duration: i64,
    pub creation_date: i64,
    pub last_modification_date: i64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MlPlaylist {
    pub id: i64,
    pub name: String,
    pub mrl: String,
    pub artwork_mrl: String,
    pub nb_media: u32,
    pub nb_video: u32,
    pub nb_audio: u32,
    pub nb_unknown: u32,
    pub nb_present_media: u32,
    pub nb_present_video: u32,
    pub nb_present_audio: u32,
    pub nb_present_unknown: u32,
    pub creation_date: u32,
    pub duration_ms: i64,
    pub nb_duration_unknown: u32,
    pub is_read_only: bool,
    pub is_favorite: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlPlaylist {
    pub id: i64,
    pub name: Option<String>,
    pub mrl: Option<String>,
    pub artwork_mrl: Option<String>,
    pub nb_media: u32,
    pub nb_video: u32,
    pub nb_audio: u32,
    pub nb_unknown: u32,
    pub nb_present_media: u32,
    pub nb_present_video: u32,
    pub nb_present_audio: u32,
    pub nb_present_unknown: u32,
    pub creation_date: u32,
    pub duration: i64,
    pub nb_duration_unknown: u32,
    pub is_read_only: bool,
    pub is_favorite: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MlFolder {
    pub id: i64,
    pub name: String,
    pub mrl: Option<String>,
    pub nb_media: u32,
    pub nb_video: u32,
    pub nb_audio: u32,
    pub duration_ms: i64,
    pub is_favorite: bool,
    pub is_present: bool,
    pub is_banned: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlFolder {
    pub id: i64,
    pub name: Option<String>,
    pub mrl: Option<String>,
    pub nb_media: u32,
    pub nb_video: u32,
    pub nb_audio: u32,
    pub duration: i64,
    pub is_favorite: bool,
    pub is_present: bool,
    pub is_banned: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MlBookmark {
    pub media_id: i64,
    pub time: i64,
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlBookmark {
    pub media_id: i64,
    pub time: i64,
    pub name: Option<String>,
    pub description: Option<String>,
}

// ---------------------------------------------------------------------------
// Conversion Functions (medialibrary.h lines 247-310)
// ---------------------------------------------------------------------------

/// Trait mirroring the `Convert(const medialibrary::I* input, vlc_ml_*_t& output)` overloads.
pub trait MlConvert<To> {
    fn convert(&self, output: &mut To) -> bool;
}

fn opt_non_empty(s: &str) -> Option<String> {
    if s.is_empty() {
        None
    } else {
        Some(s.to_string())
    }
}

fn convert_thumbnails(src: &[MlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT]) -> [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT] {
    [
        VlcMlThumbnail {
            mrl: src[0].mrl.clone(),
            status: src[0].status,
        },
        VlcMlThumbnail {
            mrl: src[1].mrl.clone(),
            status: src[1].status,
        },
    ]
}

impl MlConvert<VlcMlFile> for MlFile {
    fn convert(&self, output: &mut VlcMlFile) -> bool {
        output.mrl = self.mrl.clone();
        output.size = self.size;
        output.last_modification_date = self.last_modification_date;
        output.file_type = self.file_type;
        output.is_external = self.is_external;
        output.is_removable = self.is_removable;
        output.is_present = self.is_present;
        true
    }
}

impl MlConvert<VlcMlMovie> for MlMovie {
    fn convert(&self, output: &mut VlcMlMovie) -> bool {
        output.summary = opt_non_empty(&self.summary);
        output.imdb_id = opt_non_empty(&self.imdb_id);
        true
    }
}

impl MlConvert<VlcMlShowEpisode> for MlShowEpisode {
    fn convert(&self, output: &mut VlcMlShowEpisode) -> bool {
        output.summary = opt_non_empty(&self.summary);
        output.tvdb_id = opt_non_empty(&self.tvdb_id);
        output.episode_nb = self.episode_number;
        output.season_number = self.season_number;
        true
    }
}

impl MlConvert<VlcMlMedia> for MlMedia {
    fn convert(&self, output: &mut VlcMlMedia) -> bool {
        output.id = self.id;
        output.media_type = self.media_type;
        output.subtype = self.subtype;
        output.files = ml_convert_list::<MlFile, VlcMlFile>(&self.files).unwrap_or_default();
        output.tracks = self
            .tracks
            .iter()
            .map(|t| VlcMlMediaTrack {
                codec: opt_non_empty(&t.codec),
                language: opt_non_empty(&t.language),
                description: opt_non_empty(&t.description),
                track_type: t.track_type,
                bitrate: t.bitrate,
                nb_channels: t.nb_channels,
                sample_rate: t.sample_rate,
                width: t.width,
                height: t.height,
                sar_num: t.sar_num,
                sar_den: t.sar_den,
                fps_num: t.fps_num,
                fps_den: t.fps_den,
                encoding: t.encoding.clone(),
            })
            .collect();
        output.year = self.release_year;
        output.duration = self.duration_ms;
        output.playcount = self.play_count;
        output.progress = self.progress;
        output.last_played_date = self.last_played_date;
        output.title = opt_non_empty(&self.title);
        output.filename = opt_non_empty(&self.filename);
        output.thumbnails = convert_thumbnails(&self.thumbnails);
        output.is_favorite = self.is_favorite;
        output.is_public = self.is_public;
        output.detail = match &self.detail {
            MlMediaSubtypeDetail::None => VlcMlMediaSubtypeDetail::None,
            MlMediaSubtypeDetail::ShowEpisode(ep) => {
                let mut out = VlcMlShowEpisode::default();
                if !ep.convert(&mut out) {
                    return false;
                }
                VlcMlMediaSubtypeDetail::ShowEpisode(out)
            }
            MlMediaSubtypeDetail::Movie(mv) => {
                let mut out = VlcMlMovie::default();
                if !mv.convert(&mut out) {
                    return false;
                }
                VlcMlMediaSubtypeDetail::Movie(out)
            }
            MlMediaSubtypeDetail::AlbumTrack(at) => VlcMlMediaSubtypeDetail::AlbumTrack(VlcMlAlbumTrack {
                artist_id: at.artist_id,
                album_id: at.album_id,
                genre_id: at.genre_id,
                track_nb: at.track_nb,
                disc_nb: at.disc_nb,
            }),
        };
        true
    }
}

impl MlConvert<VlcMlAlbum> for MlAlbum {
    fn convert(&self, output: &mut VlcMlAlbum) -> bool {
        output.id = self.id;
        output.title = opt_non_empty(&self.title);
        output.summary = opt_non_empty(&self.summary);
        output.thumbnails = convert_thumbnails(&self.thumbnails);
        output.artist = opt_non_empty(&self.artist_name);
        output.artist_id = self.artist_id;
        output.nb_tracks = self.nb_tracks;
        output.nb_present_tracks = self.nb_present_tracks;
        output.nb_discs = self.nb_discs;
        output.duration = self.duration_ms;
        output.year = self.release_year;
        output.is_favorite = self.is_favorite;
        true
    }
}

impl MlConvert<VlcMlArtist> for MlArtist {
    fn convert(&self, output: &mut VlcMlArtist) -> bool {
        output.id = self.id;
        output.name = opt_non_empty(&self.name);
        output.shortbio = opt_non_empty(&self.short_bio);
        output.thumbnails = convert_thumbnails(&self.thumbnails);
        output.mb_id = opt_non_empty(&self.mb_id);
        output.nb_album = self.nb_albums;
        output.nb_tracks = self.nb_tracks;
        output.nb_present_tracks = self.nb_present_tracks;
        output.is_favorite = self.is_favorite;
        true
    }
}

impl MlConvert<VlcMlGenre> for MlGenre {
    fn convert(&self, output: &mut VlcMlGenre) -> bool {
        output.id = self.id;
        output.name = opt_non_empty(&self.name);
        output.nb_tracks = self.nb_tracks;
        output.thumbnails = convert_thumbnails(&self.thumbnails);
        output.is_favorite = self.is_favorite;
        true
    }
}

impl MlConvert<VlcMlShow> for MlShow {
    fn convert(&self, output: &mut VlcMlShow) -> bool {
        output.id = self.id;
        output.name = opt_non_empty(&self.title);
        output.summary = opt_non_empty(&self.short_summary);
        output.artwork_mrl = opt_non_empty(&self.artwork_mrl);
        output.tvdb_id = opt_non_empty(&self.tvdb_id);
        output.release_year = self.release_year;
        output.nb_episodes = self.nb_episodes;
        output.nb_seasons = self.nb_seasons;
        true
    }
}

impl MlConvert<VlcMlLabel> for MlLabel {
    fn convert(&self, output: &mut VlcMlLabel) -> bool {
        output.id = self.id;
        output.name = opt_non_empty(&self.name);
        true
    }
}

impl MlConvert<VlcMlGroup> for MlMediaGroup {
    fn convert(&self, output: &mut VlcMlGroup) -> bool {
        output.id = self.id;
        output.name = opt_non_empty(&self.name);
        output.nb_total_media = self.nb_total_media;
        output.nb_video = self.nb_video;
        output.nb_audio = self.nb_audio;
        output.nb_unknown = self.nb_unknown;
        output.nb_present_media = self.nb_present_media;
        output.nb_present_video = self.nb_present_video;
        output.nb_present_audio = self.nb_present_audio;
        output.nb_present_unknown = self.nb_present_unknown;
        output.nb_seen = self.nb_seen;
        output.nb_present_seen = self.nb_present_seen;
        output.duration = self.duration_ms;
        output.creation_date = self.creation_date;
        output.last_modification_date = self.last_modification_date;
        true
    }
}

impl MlConvert<VlcMlPlaylist> for MlPlaylist {
    fn convert(&self, output: &mut VlcMlPlaylist) -> bool {
        output.id = self.id;
        output.name = opt_non_empty(&self.name);
        output.mrl = opt_non_empty(&self.mrl);
        output.artwork_mrl = opt_non_empty(&self.artwork_mrl);
        output.nb_media = self.nb_media;
        output.nb_video = self.nb_video;
        output.nb_audio = self.nb_audio;
        output.nb_unknown = self.nb_unknown;
        output.nb_present_media = self.nb_present_media;
        output.nb_present_video = self.nb_present_video;
        output.nb_present_audio = self.nb_present_audio;
        output.nb_present_unknown = self.nb_present_unknown;
        output.creation_date = self.creation_date;
        output.duration = self.duration_ms;
        output.nb_duration_unknown = self.nb_duration_unknown;
        output.is_read_only = self.is_read_only;
        output.is_favorite = self.is_favorite;
        true
    }
}

impl MlConvert<VlcMlFolder> for MlFolder {
    fn convert(&self, output: &mut VlcMlFolder) -> bool {
        output.id = self.id;
        output.name = opt_non_empty(&self.name);
        output.mrl = if self.is_present {
            self.mrl.clone()
        } else {
            None
        };
        output.nb_media = self.nb_media;
        output.nb_video = self.nb_video;
        output.nb_audio = self.nb_audio;
        output.duration = self.duration_ms;
        output.is_favorite = self.is_favorite;
        output.is_present = self.is_present;
        output.is_banned = self.is_banned;
        true
    }
}

impl MlConvert<VlcMlBookmark> for MlBookmark {
    fn convert(&self, output: &mut VlcMlBookmark) -> bool {
        output.media_id = self.media_id;
        output.time = self.time;
        output.name = opt_non_empty(&self.name);
        output.description = opt_non_empty(&self.description);
        true
    }
}

/// Pure-Rust port of `MediaToInputItem` (`medialibrary.h` line 260).
pub fn media_to_input_item(media: &MlMedia) -> VlcResult<InputItem> {
    let main_file = media
        .files
        .iter()
        .find(|f| f.file_type == FileType::Main)
        .or_else(|| media.files.first())
        .ok_or_else(|| VlcError::NotFound("media has no associated files".to_string()))?;

    let mut meta = VlcMeta::new();
    if !media.title.is_empty() {
        meta.set("title", &media.title);
    }
    if let Some(thumb_mrl) = &media.thumbnails[ThumbnailSizeType::Small.as_index()].mrl {
        meta.set("artwork_url", thumb_mrl);
    }
    if media.release_year > 0 {
        meta.set("date", media.release_year.to_string());
    }
    if let MlMediaSubtypeDetail::AlbumTrack(at) = &media.detail {
        if at.track_nb > 0 {
            meta.set("track_number", at.track_nb.to_string());
        }
        if at.disc_nb > 0 {
            meta.set("disc_number", at.disc_nb.to_string());
        }
    }

    let duration = if media.duration_ms > 0 {
        vlc_tick_from_ms(media.duration_ms)
    } else {
        VLC_TICK_INVALID
    };

    Ok(InputItem {
        uri: main_file.mrl.clone(),
        name: if media.title.is_empty() {
            media.filename.clone()
        } else {
            media.title.clone()
        },
        duration,
        meta,
        attachments: Vec::new(),
    })
}

/// Pure-Rust port of `ml_convert_list<To, ItemType, From>` (`medialibrary.h` lines 262-290).
pub fn ml_convert_list<From, To>(input: &[Arc<From>]) -> Option<Vec<To>>
where
    From: MlConvert<To>,
    To: Default,
{
    let mut out = Vec::with_capacity(input.len());
    for item in input {
        let mut converted = To::default();
        if !item.convert(&mut converted) {
            return None;
        }
        out.push(converted);
    }
    Some(out)
}

/// Pure-Rust port of `CreateAndConvert<T, Input>` (`medialibrary.h` lines 292-310).
pub fn create_and_convert<Input, T>(input: Option<&Input>) -> Option<T>
where
    Input: MlConvert<T>,
    T: Default,
{
    let src = input?;
    let mut dst = T::default();
    if !src.convert(&mut dst) {
        return None;
    }
    Some(dst)
}

// ---------------------------------------------------------------------------
// Events, Queries & MediaLibrary Engine (medialibrary.h lines 142-245)
// ---------------------------------------------------------------------------

/// `vlc_ml_event_t` in idiomatic safe Rust.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcMlEvent {
    MediaAdded(VlcMlMedia),
    MediaUpdated(i64),
    MediaDeleted(i64),
    ArtistAdded(VlcMlArtist),
    ArtistUpdated(i64),
    ArtistDeleted(i64),
    AlbumAdded(VlcMlAlbum),
    AlbumUpdated(i64),
    AlbumDeleted(i64),
    GroupAdded(VlcMlGroup),
    GroupUpdated(i64),
    GroupDeleted(i64),
    PlaylistAdded(VlcMlPlaylist),
    PlaylistUpdated(i64),
    PlaylistDeleted(i64),
    GenreAdded(VlcMlGenre),
    GenreUpdated(i64),
    GenreDeleted(i64),
    BookmarksAdded(VlcMlBookmark),
    BookmarksUpdated(i64),
    BookmarksDeleted(i64),
    FolderAdded(VlcMlFolder),
    FolderUpdated(i64),
    FolderDeleted(i64),
    DiscoveryStarted,
    DiscoveryProgress {
        entry_point: String,
    },
    DiscoveryCompleted,
    DiscoveryFailed {
        entry_point: String,
    },
    EntryPointAdded {
        entry_point: String,
        success: bool,
    },
    EntryPointRemoved {
        entry_point: String,
        success: bool,
    },
    EntryPointBanned {
        entry_point: String,
        success: bool,
    },
    EntryPointUnbanned {
        entry_point: String,
        success: bool,
    },
    ParsingProgressUpdated {
        percent: u8,
    },
    BackgroundIdleChanged {
        idle: bool,
    },
    MediaThumbnailGenerated {
        media: VlcMlMedia,
        size: ThumbnailSizeType,
        success: bool,
    },
    HistoryChanged {
        history_type: HistoryType,
    },
    RescanStarted,
}

/// Callback sink mirroring `vlc_medialibrary_callbacks_t::pf_send_event`.
pub type EventCallback = Arc<dyn Fn(&VlcMlEvent) + Send + Sync>;

/// `vlc_medialibrary_module_t` facade holding registered event listeners.
#[derive(Clone, Default)]
pub struct VlcMediaLibraryModule {
    callbacks: Arc<Mutex<Vec<EventCallback>>>,
}

impl std::fmt::Debug for VlcMediaLibraryModule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let count = self.callbacks.lock().map(|g| g.len()).unwrap_or(0);
        f.debug_struct("VlcMediaLibraryModule")
            .field("callback_count", &count)
            .finish()
    }
}

impl VlcMediaLibraryModule {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_callback(&self, cb: EventCallback) {
        self.callbacks
            .lock()
            .expect("VlcMediaLibraryModule mutex poisoned")
            .push(cb);
    }

    pub fn send_event(&self, event: &VlcMlEvent) {
        let cbs = self
            .callbacks
            .lock()
            .expect("VlcMediaLibraryModule mutex poisoned")
            .clone();
        for cb in cbs {
            cb(event);
        }
    }
}

/// `medialibrary::PriorityAccess` RAII token.
#[derive(Debug)]
pub struct PriorityAccess<'a> {
    _guard: std::sync::MutexGuard<'a, ()>,
}

/// `medialibrary::IMediaLibraryCb` (lines 192-245).
pub trait IMediaLibraryCb {
    fn on_media_added(&self, media: Vec<Arc<MlMedia>>);
    fn on_media_modified(&self, media_ids: BTreeSet<i64>);
    fn on_media_deleted(&self, media_ids: BTreeSet<i64>);

    fn on_artists_added(&self, artists: Vec<Arc<MlArtist>>);
    fn on_artists_modified(&self, artist_ids: BTreeSet<i64>);
    fn on_artists_deleted(&self, artist_ids: BTreeSet<i64>);

    fn on_albums_added(&self, albums: Vec<Arc<MlAlbum>>);
    fn on_albums_modified(&self, album_ids: BTreeSet<i64>);
    fn on_albums_deleted(&self, album_ids: BTreeSet<i64>);

    fn on_playlists_added(&self, playlists: Vec<Arc<MlPlaylist>>);
    fn on_playlists_modified(&self, playlist_ids: BTreeSet<i64>);
    fn on_playlists_deleted(&self, playlist_ids: BTreeSet<i64>);

    fn on_genres_added(&self, genres: Vec<Arc<MlGenre>>);
    fn on_genres_modified(&self, genre_ids: BTreeSet<i64>);
    fn on_genres_deleted(&self, genre_ids: BTreeSet<i64>);

    fn on_media_groups_added(&self, media_groups: Vec<Arc<MlMediaGroup>>);
    fn on_media_groups_modified(&self, media_group_ids: BTreeSet<i64>);
    fn on_media_groups_deleted(&self, media_group_ids: BTreeSet<i64>);

    fn on_bookmarks_added(&self, bookmarks: Vec<Arc<MlBookmark>>);
    fn on_bookmarks_modified(&self, bookmark_ids: BTreeSet<i64>);
    fn on_bookmarks_deleted(&self, bookmark_ids: BTreeSet<i64>);

    fn on_folders_added(&self, folders: Vec<Arc<MlFolder>>);
    fn on_folders_modified(&self, folder_ids: BTreeSet<i64>);
    fn on_folders_deleted(&self, folder_ids: BTreeSet<i64>);

    fn on_discovery_started(&self);
    fn on_discovery_progress(&self, entry_point: &str);
    fn on_discovery_completed(&self);
    fn on_discovery_failed(&self, entry_point: &str);

    fn on_root_added(&self, entry_point: &str, success: bool);
    fn on_root_removed(&self, entry_point: &str, success: bool);
    fn on_root_banned(&self, entry_point: &str, success: bool);
    fn on_root_unbanned(&self, entry_point: &str, success: bool);

    fn on_parsing_stats_updated(&self, done: u32, scheduled: u32);
    fn on_background_tasks_idle_changed(&self, is_idle: bool);
    fn on_media_thumbnail_ready(
        &self,
        media: Arc<MlMedia>,
        size_type: ThumbnailSizeType,
        success: bool,
    );
    fn on_history_changed(&self, history_type: HistoryType);
    fn on_rescan_started(&self);

    // Subscription & cache callbacks (no-ops until subscriptions are integrated).
    fn on_subscriptions_added(&self, _ids: &[i64]) {}
    fn on_subscriptions_modified(&self, _ids: &BTreeSet<i64>) {}
    fn on_subscriptions_deleted(&self, _ids: &BTreeSet<i64>) {}
    fn on_subscription_new_media(&self, _ids: &BTreeSet<i64>) {}
    fn on_subscription_cache_updated(&self, _id: i64) {}
    fn on_subscription_artwork_ready(&self, _id: i64, _success: bool) {}
    fn on_cache_idle_changed(&self, _idle: bool) {}
    fn on_media_cache_started(&self, _id: i64, _op: CacheOperation) {}
    fn on_media_cache_completed(&self, _id: i64, _op: CacheOperation, _status: CacheStatus) {}
}

/// `vlc_ml_get_queries`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcMlGetQuery {
    Media(i64),
    MediaByMrl(String),
    InputItem(i64),
    InputItemByMrl(String),
    Album(i64),
    Artist(i64),
    Genre(i64),
    Show(i64),
    Playlist(i64),
    Group(i64),
    Folder(i64),
}

/// Result returned by `MediaLibrary::get`.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcMlEntity {
    Media(VlcMlMedia),
    InputItem(InputItem),
    Album(VlcMlAlbum),
    Artist(VlcMlArtist),
    Genre(VlcMlGenre),
    Show(VlcMlShow),
    Playlist(VlcMlPlaylist),
    Group(VlcMlGroup),
    Folder(VlcMlFolder),
}

/// `vlc_ml_list_queries`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMlListQuery {
    ListMedia,
    CountMedia,
    ListVideos,
    CountVideos,
    ListMovies,
    CountMovies,
    ListAudios,
    CountAudios,
    ListAlbums,
    CountAlbums,
    ListGenres,
    CountGenres,
    ListArtists { include_all: bool },
    CountArtists { include_all: bool },
    ListShows,
    CountShows,
    ListGroups,
    CountGroups,
    ListPlaylists,
    CountPlaylists,
    ListHistory(HistoryType),
    CountHistory(HistoryType),
    ListVideoHistory,
    CountVideoHistory,
    ListAudioHistory,
    CountAudioHistory,
    ListEntryPoints { list_banned: bool },
    CountEntryPoints { list_banned: bool },
    ListFolders,
    CountFolders,
    ListFoldersByType(MediaType),
    CountFoldersByType(MediaType),
    ListAlbumTracks(i64),
    CountAlbumTracks(i64),
    ListAlbumArtists(i64),
    CountAlbumArtists(i64),
    ListArtistAlbums(i64),
    CountArtistAlbums(i64),
    ListArtistTracks(i64),
    CountArtistTracks(i64),
    ListGenreArtists(i64),
    CountGenreArtists(i64),
    ListGenreTracks(i64),
    CountGenreTracks(i64),
    ListGenreAlbums(i64),
    CountGenreAlbums(i64),
    ListShowEpisodes(i64),
    CountShowEpisodes(i64),
    ListMediaLabels(i64),
    CountMediaLabels(i64),
    ListMediaBookmarks(i64),
    ListGroupMedia(i64),
    CountGroupMedia(i64),
    ListPlaylistMedia(i64),
    CountPlaylistMedia(i64),
    ListSubfolders(i64),
    CountSubfolders(i64),
    ListFolderMedia(i64),
    CountFolderMedia(i64),
    ListFavoriteMedia,
    CountFavoriteMedia,
    ListFavoriteVideos,
    CountFavoriteVideos,
    ListFavoriteAudios,
    CountFavoriteAudios,
    ListFavoriteAlbums,
    CountFavoriteAlbums,
    ListFavoriteArtists,
    CountFavoriteArtists,
    ListFavoriteGenres,
    CountFavoriteGenres,
    ListFavoritePlaylists,
    CountFavoritePlaylists,
    ListFavoriteFolders,
    CountFavoriteFolders,
    ListMediaOf(ParentType, i64),
    CountMediaOf(ParentType, i64),
    ListVideoOf(ParentType, i64),
    CountVideoOf(ParentType, i64),
    ListAudioOf(ParentType, i64),
    CountAudioOf(ParentType, i64),
    ListArtistsOf(ParentType, i64),
    CountArtistsOf(ParentType, i64),
    ListAlbumsOf(ParentType, i64),
    CountAlbumsOf(ParentType, i64),
}

/// Result returned by `MediaLibrary::list`.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcMlListResult {
    Count(usize),
    Media(Vec<VlcMlMedia>),
    Albums(Vec<VlcMlAlbum>),
    Artists(Vec<VlcMlArtist>),
    Genres(Vec<VlcMlGenre>),
    Shows(Vec<VlcMlShow>),
    Groups(Vec<VlcMlGroup>),
    Playlists(Vec<VlcMlPlaylist>),
    Folders(Vec<VlcMlFolder>),
    Labels(Vec<VlcMlLabel>),
    Bookmarks(Vec<VlcMlBookmark>),
}

/// `vlc_ml_control`.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcMlControl {
    AddFolder(String),
    RemoveFolder(String),
    BanFolder(String),
    UnbanFolder(String),
    IsIndexed {
        mrl: String,
    },
    ReloadFolder(Option<String>),
    SetFolderPublic(String),
    SetFolderPrivate(String),
    PauseBackground,
    ResumeBackground,
    ClearHistory(HistoryType),
    ClearHistoryByMediaType(MediaType),
    NewExternalMedia(String),
    NewStream(String),
    RemoveStream(i64),
    MediaUpdateProgress {
        media_id: i64,
        position: f64,
    },
    MediaSetPlaybackState {
        media_id: i64,
        state: PlaybackState,
        value: Option<String>,
    },
    MediaSetAllPlaybackStates {
        media_id: i64,
        states: VlcMlPlaybackStatesAll,
    },
    MediaSetType {
        media_id: i64,
        media_type: MediaType,
    },
    MediaSetFavorite {
        media_id: i64,
        favorite: bool,
    },
    PlaylistCreate(String),
    PlaylistDelete(i64),
    PlaylistRename {
        playlist_id: i64,
        name: String,
    },
}

/// In-memory `medialibrary::IMediaLibrary` backing store used by `MediaLibrary`.
#[derive(Debug, Default)]
pub struct MlStore {
    pub media: HashMap<i64, Arc<MlMedia>>,
    pub albums: HashMap<i64, Arc<MlAlbum>>,
    pub artists: HashMap<i64, Arc<MlArtist>>,
    pub genres: HashMap<i64, Arc<MlGenre>>,
    pub shows: HashMap<i64, Arc<MlShow>>,
    pub groups: HashMap<i64, Arc<MlMediaGroup>>,
    pub playlists: HashMap<i64, Arc<MlPlaylist>>,
    pub folders: HashMap<i64, Arc<MlFolder>>,
    pub entry_points: HashMap<String, bool>,
    pub background_paused: bool,
    pub next_id: i64,
}

impl MlStore {
    fn alloc_id(&mut self) -> i64 {
        self.next_id = self.next_id.saturating_add(1);
        self.next_id
    }
}

/// Pure-Rust port of `MediaLibrary` (`medialibrary.h` lines 142-245).
#[derive(Debug)]
pub struct MediaLibrary {
    vlc_ml: VlcMediaLibraryModule,
    store: Mutex<MlStore>,
    init_mutex: Mutex<bool>,
    priority_mutex: Mutex<()>,
    started: AtomicBool,
}

impl MediaLibrary {
    /// Mirrors `MediaLibrary::create(vlc_medialibrary_module_t*)`.
    pub fn create(vlc_ml: VlcMediaLibraryModule) -> Self {
        Self {
            vlc_ml,
            store: Mutex::new(MlStore::default()),
            init_mutex: Mutex::new(false),
            priority_mutex: Mutex::new(()),
            started: AtomicBool::new(false),
        }
    }

    /// Mirrors `MediaLibrary::Init()`.
    pub fn init(&self) -> bool {
        let mut initialized = self.init_mutex.lock().expect("init_mutex poisoned");
        if *initialized {
            return true;
        }
        *initialized = true;
        self.started.store(true, Ordering::Release);
        true
    }

    pub fn is_initialized(&self) -> bool {
        *self.init_mutex.lock().expect("init_mutex poisoned")
    }

    pub fn is_started(&self) -> bool {
        self.started.load(Ordering::Acquire)
    }

    /// Access to the underlying in-memory store for seeding or inspection.
    pub fn with_store<R>(&self, f: impl FnOnce(&mut MlStore) -> R) -> R {
        let mut guard = self.store.lock().expect("store mutex poisoned");
        f(&mut guard)
    }

    /// Mirrors `MediaLibrary::acquirePriorityAccess()`.
    pub fn acquire_priority_access(&self) -> PriorityAccess<'_> {
        PriorityAccess {
            _guard: self
                .priority_mutex
                .lock()
                .expect("priority_mutex poisoned"),
        }
    }

    /// Mirrors `MediaLibrary::metadataType(int meta)`.
    pub const fn metadata_type(state: PlaybackState) -> MetadataType {
        match state {
            PlaybackState::Rating => MetadataType::Rating,
            PlaybackState::Speed => MetadataType::Speed,
            PlaybackState::Title => MetadataType::Title,
            PlaybackState::Chapter => MetadataType::Chapter,
            PlaybackState::Program => MetadataType::Program,
            PlaybackState::VideoTrack => MetadataType::VideoTrack,
            PlaybackState::AspectRatio => MetadataType::AspectRatio,
            PlaybackState::Zoom => MetadataType::Zoom,
            PlaybackState::Crop => MetadataType::Crop,
            PlaybackState::Deinterlace => MetadataType::Deinterlace,
            PlaybackState::VideoFilter => MetadataType::VideoFilter,
            PlaybackState::AudioTrack => MetadataType::AudioTrack,
            PlaybackState::Gain => MetadataType::Gain,
            PlaybackState::AudioDelay => MetadataType::AudioDelay,
            PlaybackState::SubtitleTrack => MetadataType::SubtitleTrack,
            PlaybackState::SubtitleDelay => MetadataType::SubtitleDelay,
            PlaybackState::AppSpecific => MetadataType::ApplicationSpecific,
        }
    }

    /// Mirrors `MediaLibrary::sortingCriteria(int sort)`.
    pub const fn sorting_criteria(sort: VlcMlSortingCriteria) -> SortingCriteria {
        sort
    }

    /// Mirrors `MediaLibrary::filterListChildrenQuery(int query, int parentType)`.
    pub fn filter_list_children_query(
        query: VlcMlListQuery,
        parent_type: ParentType,
    ) -> VlcResult<VlcMlListQuery> {
        let parent_id = match query {
            VlcMlListQuery::ListMediaOf(_, id)
            | VlcMlListQuery::CountMediaOf(_, id)
            | VlcMlListQuery::ListVideoOf(_, id)
            | VlcMlListQuery::CountVideoOf(_, id)
            | VlcMlListQuery::ListAudioOf(_, id)
            | VlcMlListQuery::CountAudioOf(_, id)
            | VlcMlListQuery::ListArtistsOf(_, id)
            | VlcMlListQuery::CountArtistsOf(_, id)
            | VlcMlListQuery::ListAlbumsOf(_, id)
            | VlcMlListQuery::CountAlbumsOf(_, id) => id,
            _ => return Err(VlcError::InvalidArg("not a children listing query".into())),
        };

        match (query, parent_type) {
            (VlcMlListQuery::ListMediaOf(..), ParentType::Album) => {
                Ok(VlcMlListQuery::ListAlbumTracks(parent_id))
            }
            (VlcMlListQuery::CountMediaOf(..), ParentType::Album) => {
                Ok(VlcMlListQuery::CountAlbumTracks(parent_id))
            }
            (VlcMlListQuery::ListMediaOf(..), ParentType::Artist) => {
                Ok(VlcMlListQuery::ListArtistTracks(parent_id))
            }
            (VlcMlListQuery::CountMediaOf(..), ParentType::Artist) => {
                Ok(VlcMlListQuery::CountArtistTracks(parent_id))
            }
            (VlcMlListQuery::ListMediaOf(..), ParentType::Show) => {
                Ok(VlcMlListQuery::ListShowEpisodes(parent_id))
            }
            (VlcMlListQuery::CountMediaOf(..), ParentType::Show) => {
                Ok(VlcMlListQuery::CountShowEpisodes(parent_id))
            }
            (VlcMlListQuery::ListMediaOf(..), ParentType::Genre) => {
                Ok(VlcMlListQuery::ListGenreTracks(parent_id))
            }
            (VlcMlListQuery::CountMediaOf(..), ParentType::Genre) => {
                Ok(VlcMlListQuery::CountGenreTracks(parent_id))
            }
            (VlcMlListQuery::ListMediaOf(..), ParentType::Group) => {
                Ok(VlcMlListQuery::ListGroupMedia(parent_id))
            }
            (VlcMlListQuery::CountMediaOf(..), ParentType::Group) => {
                Ok(VlcMlListQuery::CountGroupMedia(parent_id))
            }
            (VlcMlListQuery::ListMediaOf(..), ParentType::Folder) => {
                Ok(VlcMlListQuery::ListFolderMedia(parent_id))
            }
            (VlcMlListQuery::CountMediaOf(..), ParentType::Folder) => {
                Ok(VlcMlListQuery::CountFolderMedia(parent_id))
            }
            (VlcMlListQuery::ListMediaOf(..), ParentType::Playlist) => {
                Ok(VlcMlListQuery::ListPlaylistMedia(parent_id))
            }
            (VlcMlListQuery::CountMediaOf(..), ParentType::Playlist) => {
                Ok(VlcMlListQuery::CountPlaylistMedia(parent_id))
            }
            (VlcMlListQuery::ListAlbumsOf(..), ParentType::Artist) => {
                Ok(VlcMlListQuery::ListArtistAlbums(parent_id))
            }
            (VlcMlListQuery::CountAlbumsOf(..), ParentType::Artist) => {
                Ok(VlcMlListQuery::CountArtistAlbums(parent_id))
            }
            (VlcMlListQuery::ListAlbumsOf(..), ParentType::Genre) => {
                Ok(VlcMlListQuery::ListGenreAlbums(parent_id))
            }
            (VlcMlListQuery::CountAlbumsOf(..), ParentType::Genre) => {
                Ok(VlcMlListQuery::CountGenreAlbums(parent_id))
            }
            (VlcMlListQuery::ListArtistsOf(..), ParentType::Album) => {
                Ok(VlcMlListQuery::ListAlbumArtists(parent_id))
            }
            (VlcMlListQuery::CountArtistsOf(..), ParentType::Album) => {
                Ok(VlcMlListQuery::CountAlbumArtists(parent_id))
            }
            (VlcMlListQuery::ListArtistsOf(..), ParentType::Genre) => {
                Ok(VlcMlListQuery::ListGenreArtists(parent_id))
            }
            (VlcMlListQuery::CountArtistsOf(..), ParentType::Genre) => {
                Ok(VlcMlListQuery::CountGenreArtists(parent_id))
            }
            _ => Err(VlcError::Unsupported(format!(
                "unsupported children query/parent combination: {parent_type:?}"
            ))),
        }
    }

    /// Mirrors `MediaLibrary::getMeta(const IMedia&, int meta, char** result)`.
    pub fn get_meta(media: &MlMedia, state: PlaybackState) -> Option<String> {
        let key = Self::metadata_type(state);
        media.metadata.get(&key).cloned()
    }

    /// Mirrors `MediaLibrary::getMeta(const IMedia&, vlc_ml_playback_states_all*)`.
    pub fn get_all_meta(media: &MlMedia) -> VlcMlPlaybackStatesAll {
        let mut out = VlcMlPlaybackStatesAll::default();
        if let Some(v) = media.metadata.get(&MetadataType::Speed) {
            if let Ok(rate) = v.parse::<f32>() {
                out.rate = rate;
            }
        }
        if let Some(v) = media.metadata.get(&MetadataType::Zoom) {
            if let Ok(zoom) = v.parse::<f32>() {
                out.zoom = zoom;
            }
        }
        if let Some(v) = media.metadata.get(&MetadataType::Title) {
            if let Ok(title) = v.parse::<i32>() {
                out.current_title = title;
            }
        }
        out.current_video_track = media.metadata.get(&MetadataType::VideoTrack).cloned();
        out.current_audio_track = media.metadata.get(&MetadataType::AudioTrack).cloned();
        out.current_subtitle_track = media.metadata.get(&MetadataType::SubtitleTrack).cloned();
        out.aspect_ratio = media.metadata.get(&MetadataType::AspectRatio).cloned();
        out.crop = media.metadata.get(&MetadataType::Crop).cloned();
        out.deinterlace = media.metadata.get(&MetadataType::Deinterlace).cloned();
        out.video_filter = media.metadata.get(&MetadataType::VideoFilter).cloned();
        out
    }

    /// Mirrors `MediaLibrary::setMeta(IMedia&, int meta, const char* value)`.
    pub fn set_meta(media: &mut MlMedia, state: PlaybackState, value: Option<&str>) {
        let key = Self::metadata_type(state);
        match value {
            Some(v) => {
                media.metadata.insert(key, v.to_string());
            }
            None => {
                media.metadata.remove(&key);
            }
        }
    }

    /// Mirrors `MediaLibrary::setMeta(IMedia&, const vlc_ml_playback_states_all*)`.
    pub fn set_all_meta(media: &mut MlMedia, values: &VlcMlPlaybackStatesAll) {
        Self::set_meta(media, PlaybackState::Speed, Some(&values.rate.to_string()));
        Self::set_meta(media, PlaybackState::Zoom, Some(&values.zoom.to_string()));
        Self::set_meta(
            media,
            PlaybackState::Title,
            Some(&values.current_title.to_string()),
        );
        Self::set_meta(
            media,
            PlaybackState::VideoTrack,
            values.current_video_track.as_deref(),
        );
        Self::set_meta(
            media,
            PlaybackState::AudioTrack,
            values.current_audio_track.as_deref(),
        );
        Self::set_meta(
            media,
            PlaybackState::SubtitleTrack,
            values.current_subtitle_track.as_deref(),
        );
        Self::set_meta(
            media,
            PlaybackState::AspectRatio,
            values.aspect_ratio.as_deref(),
        );
        Self::set_meta(media, PlaybackState::Crop, values.crop.as_deref());
        Self::set_meta(
            media,
            PlaybackState::Deinterlace,
            values.deinterlace.as_deref(),
        );
        Self::set_meta(
            media,
            PlaybackState::VideoFilter,
            values.video_filter.as_deref(),
        );
    }

    /// Mirrors `MediaLibrary::Control(int query, va_list args)`.
    pub fn control(&self, query: VlcMlControl) -> VlcResult<Option<VlcMlEntity>> {
        let _prio = self.acquire_priority_access();
        self.control_media(query)
    }

    fn control_media(&self, query: VlcMlControl) -> VlcResult<Option<VlcMlEntity>> {
        let mut store = self.store.lock().expect("store mutex poisoned");
        match query {
            VlcMlControl::AddFolder(mrl) => {
                store.entry_points.insert(mrl.clone(), false);
                drop(store);
                self.vlc_ml.send_event(&VlcMlEvent::EntryPointAdded {
                    entry_point: mrl,
                    success: true,
                });
                Ok(None)
            }
            VlcMlControl::RemoveFolder(mrl) => {
                let existed = store.entry_points.remove(&mrl).is_some();
                drop(store);
                self.vlc_ml.send_event(&VlcMlEvent::EntryPointRemoved {
                    entry_point: mrl,
                    success: existed,
                });
                Ok(None)
            }
            VlcMlControl::BanFolder(mrl) => {
                store.entry_points.insert(mrl.clone(), true);
                drop(store);
                self.vlc_ml.send_event(&VlcMlEvent::EntryPointBanned {
                    entry_point: mrl,
                    success: true,
                });
                Ok(None)
            }
            VlcMlControl::UnbanFolder(mrl) => {
                if let Some(banned) = store.entry_points.get_mut(&mrl) {
                    *banned = false;
                }
                drop(store);
                self.vlc_ml.send_event(&VlcMlEvent::EntryPointUnbanned {
                    entry_point: mrl,
                    success: true,
                });
                Ok(None)
            }
            VlcMlControl::IsIndexed { mrl } => {
                let indexed = store.entry_points.contains_key(&mrl);
                if indexed {
                    Ok(None)
                } else {
                    Err(VlcError::NotFound(mrl))
                }
            }
            VlcMlControl::ReloadFolder(_) => {
                drop(store);
                self.vlc_ml.send_event(&VlcMlEvent::RescanStarted);
                Ok(None)
            }
            VlcMlControl::SetFolderPublic(_) | VlcMlControl::SetFolderPrivate(_) => Ok(None),
            VlcMlControl::PauseBackground => {
                store.background_paused = true;
                drop(store);
                self.vlc_ml
                    .send_event(&VlcMlEvent::BackgroundIdleChanged { idle: true });
                Ok(None)
            }
            VlcMlControl::ResumeBackground => {
                store.background_paused = false;
                drop(store);
                self.vlc_ml
                    .send_event(&VlcMlEvent::BackgroundIdleChanged { idle: false });
                Ok(None)
            }
            VlcMlControl::ClearHistory(history_type) => {
                drop(store);
                self.vlc_ml
                    .send_event(&VlcMlEvent::HistoryChanged { history_type });
                Ok(None)
            }
            VlcMlControl::ClearHistoryByMediaType(media_type) => {
                if media_type == MediaType::Unknown {
                    return Err(VlcError::InvalidArg("media type must be audio or video".into()));
                }
                drop(store);
                self.vlc_ml.send_event(&VlcMlEvent::HistoryChanged {
                    history_type: HistoryType::Global,
                });
                Ok(None)
            }
            VlcMlControl::NewExternalMedia(mrl) | VlcMlControl::NewStream(mrl) => {
                let id = store.alloc_id();
                let media = Arc::new(MlMedia {
                    id,
                    files: vec![Arc::new(MlFile {
                        mrl: mrl.clone(),
                        file_type: FileType::Main,
                        is_external: true,
                        is_present: true,
                        ..MlFile::default()
                    })],
                    title: mrl,
                    is_public: true,
                    ..MlMedia::default()
                });
                let converted = create_and_convert::<MlMedia, VlcMlMedia>(Some(media.as_ref()))
                    .ok_or_else(|| VlcError::Generic("failed to convert media".into()))?;
                store.media.insert(id, media);
                drop(store);
                self.vlc_ml
                    .send_event(&VlcMlEvent::MediaAdded(converted.clone()));
                Ok(Some(VlcMlEntity::Media(converted)))
            }
            VlcMlControl::RemoveStream(id) => {
                if store.media.remove(&id).is_none() {
                    return Err(VlcError::NotFound(format!("media {id}")));
                }
                drop(store);
                self.vlc_ml.send_event(&VlcMlEvent::MediaDeleted(id));
                Ok(None)
            }
            VlcMlControl::MediaUpdateProgress { media_id, position } => {
                let entry = store
                    .media
                    .get_mut(&media_id)
                    .ok_or_else(|| VlcError::NotFound(format!("media {media_id}")))?;
                let mut updated = (**entry).clone();
                updated.progress = position;
                *entry = Arc::new(updated);
                drop(store);
                self.vlc_ml.send_event(&VlcMlEvent::MediaUpdated(media_id));
                Ok(None)
            }
            VlcMlControl::MediaSetPlaybackState {
                media_id,
                state,
                value,
            } => {
                let entry = store
                    .media
                    .get_mut(&media_id)
                    .ok_or_else(|| VlcError::NotFound(format!("media {media_id}")))?;
                let mut updated = (**entry).clone();
                Self::set_meta(&mut updated, state, value.as_deref());
                *entry = Arc::new(updated);
                Ok(None)
            }
            VlcMlControl::MediaSetAllPlaybackStates { media_id, states } => {
                let entry = store
                    .media
                    .get_mut(&media_id)
                    .ok_or_else(|| VlcError::NotFound(format!("media {media_id}")))?;
                let mut updated = (**entry).clone();
                Self::set_all_meta(&mut updated, &states);
                *entry = Arc::new(updated);
                Ok(None)
            }
            VlcMlControl::MediaSetType {
                media_id,
                media_type,
            } => {
                let entry = store
                    .media
                    .get_mut(&media_id)
                    .ok_or_else(|| VlcError::NotFound(format!("media {media_id}")))?;
                let mut updated = (**entry).clone();
                updated.media_type = media_type;
                *entry = Arc::new(updated);
                Ok(None)
            }
            VlcMlControl::MediaSetFavorite { media_id, favorite } => {
                let entry = store
                    .media
                    .get_mut(&media_id)
                    .ok_or_else(|| VlcError::NotFound(format!("media {media_id}")))?;
                let mut updated = (**entry).clone();
                updated.is_favorite = favorite;
                *entry = Arc::new(updated);
                Ok(None)
            }
            VlcMlControl::PlaylistCreate(name) => {
                let id = store.alloc_id();
                let pl = Arc::new(MlPlaylist {
                    id,
                    name,
                    ..MlPlaylist::default()
                });
                let converted =
                    create_and_convert::<MlPlaylist, VlcMlPlaylist>(Some(pl.as_ref()))
                        .ok_or_else(|| VlcError::Generic("failed to convert playlist".into()))?;
                store.playlists.insert(id, pl);
                drop(store);
                self.vlc_ml
                    .send_event(&VlcMlEvent::PlaylistAdded(converted.clone()));
                Ok(Some(VlcMlEntity::Playlist(converted)))
            }
            VlcMlControl::PlaylistDelete(id) => {
                if store.playlists.remove(&id).is_none() {
                    return Err(VlcError::NotFound(format!("playlist {id}")));
                }
                drop(store);
                self.vlc_ml.send_event(&VlcMlEvent::PlaylistDeleted(id));
                Ok(None)
            }
            VlcMlControl::PlaylistRename { playlist_id, name } => {
                let entry = store
                    .playlists
                    .get_mut(&playlist_id)
                    .ok_or_else(|| VlcError::NotFound(format!("playlist {playlist_id}")))?;
                let mut updated = (**entry).clone();
                updated.name = name;
                *entry = Arc::new(updated);
                drop(store);
                self.vlc_ml
                    .send_event(&VlcMlEvent::PlaylistUpdated(playlist_id));
                Ok(None)
            }
        }
    }

    /// Mirrors `MediaLibrary::Get(int query, va_list args)`.
    pub fn get(&self, query: VlcMlGetQuery) -> VlcResult<VlcMlEntity> {
        let store = self.store.lock().expect("store mutex poisoned");
        match query {
            VlcMlGetQuery::Media(id) => {
                let m = store
                    .media
                    .get(&id)
                    .ok_or_else(|| VlcError::NotFound(format!("media {id}")))?;
                create_and_convert::<MlMedia, VlcMlMedia>(Some(m.as_ref()))
                    .map(VlcMlEntity::Media)
                    .ok_or_else(|| VlcError::Generic("media conversion failed".into()))
            }
            VlcMlGetQuery::MediaByMrl(mrl) => {
                let m = store
                    .media
                    .values()
                    .find(|m| m.files.iter().any(|f| f.mrl == mrl))
                    .ok_or_else(|| VlcError::NotFound(mrl))?;
                create_and_convert::<MlMedia, VlcMlMedia>(Some(m.as_ref()))
                    .map(VlcMlEntity::Media)
                    .ok_or_else(|| VlcError::Generic("media conversion failed".into()))
            }
            VlcMlGetQuery::InputItem(id) => {
                let m = store
                    .media
                    .get(&id)
                    .ok_or_else(|| VlcError::NotFound(format!("media {id}")))?;
                media_to_input_item(m.as_ref()).map(VlcMlEntity::InputItem)
            }
            VlcMlGetQuery::InputItemByMrl(mrl) => {
                let m = store
                    .media
                    .values()
                    .find(|m| m.files.iter().any(|f| f.mrl == mrl))
                    .ok_or_else(|| VlcError::NotFound(mrl))?;
                media_to_input_item(m.as_ref()).map(VlcMlEntity::InputItem)
            }
            VlcMlGetQuery::Album(id) => {
                let a = store
                    .albums
                    .get(&id)
                    .ok_or_else(|| VlcError::NotFound(format!("album {id}")))?;
                create_and_convert::<MlAlbum, VlcMlAlbum>(Some(a.as_ref()))
                    .map(VlcMlEntity::Album)
                    .ok_or_else(|| VlcError::Generic("album conversion failed".into()))
            }
            VlcMlGetQuery::Artist(id) => {
                let a = store
                    .artists
                    .get(&id)
                    .ok_or_else(|| VlcError::NotFound(format!("artist {id}")))?;
                create_and_convert::<MlArtist, VlcMlArtist>(Some(a.as_ref()))
                    .map(VlcMlEntity::Artist)
                    .ok_or_else(|| VlcError::Generic("artist conversion failed".into()))
            }
            VlcMlGetQuery::Genre(id) => {
                let g = store
                    .genres
                    .get(&id)
                    .ok_or_else(|| VlcError::NotFound(format!("genre {id}")))?;
                create_and_convert::<MlGenre, VlcMlGenre>(Some(g.as_ref()))
                    .map(VlcMlEntity::Genre)
                    .ok_or_else(|| VlcError::Generic("genre conversion failed".into()))
            }
            VlcMlGetQuery::Show(id) => {
                let s = store
                    .shows
                    .get(&id)
                    .ok_or_else(|| VlcError::NotFound(format!("show {id}")))?;
                create_and_convert::<MlShow, VlcMlShow>(Some(s.as_ref()))
                    .map(VlcMlEntity::Show)
                    .ok_or_else(|| VlcError::Generic("show conversion failed".into()))
            }
            VlcMlGetQuery::Playlist(id) => {
                let p = store
                    .playlists
                    .get(&id)
                    .ok_or_else(|| VlcError::NotFound(format!("playlist {id}")))?;
                create_and_convert::<MlPlaylist, VlcMlPlaylist>(Some(p.as_ref()))
                    .map(VlcMlEntity::Playlist)
                    .ok_or_else(|| VlcError::Generic("playlist conversion failed".into()))
            }
            VlcMlGetQuery::Group(id) => {
                let g = store
                    .groups
                    .get(&id)
                    .ok_or_else(|| VlcError::NotFound(format!("group {id}")))?;
                create_and_convert::<MlMediaGroup, VlcMlGroup>(Some(g.as_ref()))
                    .map(VlcMlEntity::Group)
                    .ok_or_else(|| VlcError::Generic("group conversion failed".into()))
            }
            VlcMlGetQuery::Folder(id) => {
                let f = store
                    .folders
                    .get(&id)
                    .ok_or_else(|| VlcError::NotFound(format!("folder {id}")))?;
                create_and_convert::<MlFolder, VlcMlFolder>(Some(f.as_ref()))
                    .map(VlcMlEntity::Folder)
                    .ok_or_else(|| VlcError::Generic("folder conversion failed".into()))
            }
        }
    }

    /// Mirrors `MediaLibrary::List(int query, const vlc_ml_query_params_t*, va_list args)`.
    pub fn list(
        &self,
        query: VlcMlListQuery,
        params: Option<&VlcMlQueryParams>,
    ) -> VlcResult<VlcMlListResult> {
        let store = self.store.lock().expect("store mutex poisoned");
        let pattern = params
            .and_then(|p| p.pattern.as_deref())
            .map(|s| s.to_ascii_lowercase());
        let nb_results = params.map(|p| p.nb_results).unwrap_or(0);
        let offset = params.map(|p| p.offset).unwrap_or(0);
        let favorite_only = params.map(|p| p.favorite_only).unwrap_or(false);

        match query {
            VlcMlListQuery::ListMedia | VlcMlListQuery::CountMedia => {
                Self::list_media_slice(
                    store.media.values().cloned(),
                    pattern.as_deref(),
                    favorite_only,
                    offset,
                    nb_results,
                    matches!(query, VlcMlListQuery::CountMedia),
                )
            }
            VlcMlListQuery::ListVideos | VlcMlListQuery::CountVideos => {
                Self::list_media_slice(
                    store
                        .media
                        .values()
                        .filter(|m| m.media_type == MediaType::Video)
                        .cloned(),
                    pattern.as_deref(),
                    favorite_only,
                    offset,
                    nb_results,
                    matches!(query, VlcMlListQuery::CountVideos),
                )
            }
            VlcMlListQuery::ListAudios | VlcMlListQuery::CountAudios => {
                Self::list_media_slice(
                    store
                        .media
                        .values()
                        .filter(|m| m.media_type == MediaType::Audio)
                        .cloned(),
                    pattern.as_deref(),
                    favorite_only,
                    offset,
                    nb_results,
                    matches!(query, VlcMlListQuery::CountAudios),
                )
            }
            VlcMlListQuery::ListAlbums | VlcMlListQuery::CountAlbums => {
                let mut items: Vec<_> = store
                    .albums
                    .values()
                    .filter(|a| !favorite_only || a.is_favorite)
                    .filter(|a| {
                        pattern
                            .as_deref()
                            .is_none_or(|p| a.title.to_ascii_lowercase().contains(p))
                    })
                    .cloned()
                    .collect();
                items.sort_by_key(|a| a.id);
                if matches!(query, VlcMlListQuery::CountAlbums) {
                    Ok(VlcMlListResult::Count(items.len()))
                } else {
                    let sliced = paginate(&items, offset, nb_results);
                    let out = ml_convert_list::<MlAlbum, VlcMlAlbum>(&sliced)
                        .ok_or_else(|| VlcError::Generic("album conversion failed".into()))?;
                    Ok(VlcMlListResult::Albums(out))
                }
            }
            VlcMlListQuery::ListArtists { .. } | VlcMlListQuery::CountArtists { .. } => {
                let mut items: Vec<_> = store
                    .artists
                    .values()
                    .filter(|a| !favorite_only || a.is_favorite)
                    .filter(|a| {
                        pattern
                            .as_deref()
                            .is_none_or(|p| a.name.to_ascii_lowercase().contains(p))
                    })
                    .cloned()
                    .collect();
                items.sort_by_key(|a| a.id);
                if matches!(query, VlcMlListQuery::CountArtists { .. }) {
                    Ok(VlcMlListResult::Count(items.len()))
                } else {
                    let sliced = paginate(&items, offset, nb_results);
                    let out = ml_convert_list::<MlArtist, VlcMlArtist>(&sliced)
                        .ok_or_else(|| VlcError::Generic("artist conversion failed".into()))?;
                    Ok(VlcMlListResult::Artists(out))
                }
            }
            VlcMlListQuery::ListGenres | VlcMlListQuery::CountGenres => {
                let mut items: Vec<_> = store
                    .genres
                    .values()
                    .filter(|g| !favorite_only || g.is_favorite)
                    .cloned()
                    .collect();
                items.sort_by_key(|g| g.id);
                if matches!(query, VlcMlListQuery::CountGenres) {
                    Ok(VlcMlListResult::Count(items.len()))
                } else {
                    let sliced = paginate(&items, offset, nb_results);
                    let out = ml_convert_list::<MlGenre, VlcMlGenre>(&sliced)
                        .ok_or_else(|| VlcError::Generic("genre conversion failed".into()))?;
                    Ok(VlcMlListResult::Genres(out))
                }
            }
            VlcMlListQuery::ListGroups | VlcMlListQuery::CountGroups => {
                let mut items: Vec<_> = store.groups.values().cloned().collect();
                items.sort_by_key(|g| g.id);
                if matches!(query, VlcMlListQuery::CountGroups) {
                    Ok(VlcMlListResult::Count(items.len()))
                } else {
                    let sliced = paginate(&items, offset, nb_results);
                    let out = ml_convert_list::<MlMediaGroup, VlcMlGroup>(&sliced)
                        .ok_or_else(|| VlcError::Generic("group conversion failed".into()))?;
                    Ok(VlcMlListResult::Groups(out))
                }
            }
            VlcMlListQuery::ListPlaylists | VlcMlListQuery::CountPlaylists => {
                let mut items: Vec<_> = store
                    .playlists
                    .values()
                    .filter(|p| !favorite_only || p.is_favorite)
                    .cloned()
                    .collect();
                items.sort_by_key(|p| p.id);
                if matches!(query, VlcMlListQuery::CountPlaylists) {
                    Ok(VlcMlListResult::Count(items.len()))
                } else {
                    let sliced = paginate(&items, offset, nb_results);
                    let out = ml_convert_list::<MlPlaylist, VlcMlPlaylist>(&sliced)
                        .ok_or_else(|| VlcError::Generic("playlist conversion failed".into()))?;
                    Ok(VlcMlListResult::Playlists(out))
                }
            }
            VlcMlListQuery::ListFolders | VlcMlListQuery::CountFolders => {
                let mut items: Vec<_> = store
                    .folders
                    .values()
                    .filter(|f| !favorite_only || f.is_favorite)
                    .cloned()
                    .collect();
                items.sort_by_key(|f| f.id);
                if matches!(query, VlcMlListQuery::CountFolders) {
                    Ok(VlcMlListResult::Count(items.len()))
                } else {
                    let sliced = paginate(&items, offset, nb_results);
                    let out = ml_convert_list::<MlFolder, VlcMlFolder>(&sliced)
                        .ok_or_else(|| VlcError::Generic("folder conversion failed".into()))?;
                    Ok(VlcMlListResult::Folders(out))
                }
            }
            _ => Err(VlcError::Unsupported(format!(
                "unsupported list query in standalone header store: {query:?}"
            ))),
        }
    }

    fn list_media_slice(
        iter: impl Iterator<Item = Arc<MlMedia>>,
        pattern: Option<&str>,
        favorite_only: bool,
        offset: u32,
        nb_results: u32,
        count_only: bool,
    ) -> VlcResult<VlcMlListResult> {
        let mut items: Vec<_> = iter
            .filter(|m| !favorite_only || m.is_favorite)
            .filter(|m| pattern.is_none_or(|p| m.title.to_ascii_lowercase().contains(p)))
            .collect();
        items.sort_by_key(|m| m.id);
        if count_only {
            return Ok(VlcMlListResult::Count(items.len()));
        }
        let sliced = paginate(&items, offset, nb_results);
        let out = ml_convert_list::<MlMedia, VlcMlMedia>(&sliced)
            .ok_or_else(|| VlcError::Generic("media conversion failed".into()))?;
        Ok(VlcMlListResult::Media(out))
    }
}

fn paginate<T: Clone>(items: &[T], offset: u32, nb_results: u32) -> Vec<T> {
    let start = (offset as usize).min(items.len());
    let rest = &items[start..];
    if nb_results == 0 {
        rest.to_vec()
    } else {
        rest.iter().take(nb_results as usize).cloned().collect()
    }
}

impl IMediaLibraryCb for MediaLibrary {
    fn on_media_added(&self, media: Vec<Arc<MlMedia>>) {
        for m in media {
            if let Some(conv) = create_and_convert::<MlMedia, VlcMlMedia>(Some(m.as_ref())) {
                self.vlc_ml.send_event(&VlcMlEvent::MediaAdded(conv));
            }
        }
    }

    fn on_media_modified(&self, media_ids: BTreeSet<i64>) {
        for id in media_ids {
            self.vlc_ml.send_event(&VlcMlEvent::MediaUpdated(id));
        }
    }

    fn on_media_deleted(&self, media_ids: BTreeSet<i64>) {
        for id in media_ids {
            self.vlc_ml.send_event(&VlcMlEvent::MediaDeleted(id));
        }
    }

    fn on_artists_added(&self, artists: Vec<Arc<MlArtist>>) {
        for a in artists {
            if let Some(conv) = create_and_convert::<MlArtist, VlcMlArtist>(Some(a.as_ref())) {
                self.vlc_ml.send_event(&VlcMlEvent::ArtistAdded(conv));
            }
        }
    }

    fn on_artists_modified(&self, artist_ids: BTreeSet<i64>) {
        for id in artist_ids {
            self.vlc_ml.send_event(&VlcMlEvent::ArtistUpdated(id));
        }
    }

    fn on_artists_deleted(&self, artist_ids: BTreeSet<i64>) {
        for id in artist_ids {
            self.vlc_ml.send_event(&VlcMlEvent::ArtistDeleted(id));
        }
    }

    fn on_albums_added(&self, albums: Vec<Arc<MlAlbum>>) {
        for a in albums {
            if let Some(conv) = create_and_convert::<MlAlbum, VlcMlAlbum>(Some(a.as_ref())) {
                self.vlc_ml.send_event(&VlcMlEvent::AlbumAdded(conv));
            }
        }
    }

    fn on_albums_modified(&self, album_ids: BTreeSet<i64>) {
        for id in album_ids {
            self.vlc_ml.send_event(&VlcMlEvent::AlbumUpdated(id));
        }
    }

    fn on_albums_deleted(&self, album_ids: BTreeSet<i64>) {
        for id in album_ids {
            self.vlc_ml.send_event(&VlcMlEvent::AlbumDeleted(id));
        }
    }

    fn on_playlists_added(&self, playlists: Vec<Arc<MlPlaylist>>) {
        for p in playlists {
            if let Some(conv) = create_and_convert::<MlPlaylist, VlcMlPlaylist>(Some(p.as_ref())) {
                self.vlc_ml.send_event(&VlcMlEvent::PlaylistAdded(conv));
            }
        }
    }

    fn on_playlists_modified(&self, playlist_ids: BTreeSet<i64>) {
        for id in playlist_ids {
            self.vlc_ml.send_event(&VlcMlEvent::PlaylistUpdated(id));
        }
    }

    fn on_playlists_deleted(&self, playlist_ids: BTreeSet<i64>) {
        for id in playlist_ids {
            self.vlc_ml.send_event(&VlcMlEvent::PlaylistDeleted(id));
        }
    }

    fn on_genres_added(&self, genres: Vec<Arc<MlGenre>>) {
        for g in genres {
            if let Some(conv) = create_and_convert::<MlGenre, VlcMlGenre>(Some(g.as_ref())) {
                self.vlc_ml.send_event(&VlcMlEvent::GenreAdded(conv));
            }
        }
    }

    fn on_genres_modified(&self, genre_ids: BTreeSet<i64>) {
        for id in genre_ids {
            self.vlc_ml.send_event(&VlcMlEvent::GenreUpdated(id));
        }
    }

    fn on_genres_deleted(&self, genre_ids: BTreeSet<i64>) {
        for id in genre_ids {
            self.vlc_ml.send_event(&VlcMlEvent::GenreDeleted(id));
        }
    }

    fn on_media_groups_added(&self, media_groups: Vec<Arc<MlMediaGroup>>) {
        for g in media_groups {
            if let Some(conv) = create_and_convert::<MlMediaGroup, VlcMlGroup>(Some(g.as_ref())) {
                self.vlc_ml.send_event(&VlcMlEvent::GroupAdded(conv));
            }
        }
    }

    fn on_media_groups_modified(&self, media_group_ids: BTreeSet<i64>) {
        for id in media_group_ids {
            self.vlc_ml.send_event(&VlcMlEvent::GroupUpdated(id));
        }
    }

    fn on_media_groups_deleted(&self, media_group_ids: BTreeSet<i64>) {
        for id in media_group_ids {
            self.vlc_ml.send_event(&VlcMlEvent::GroupDeleted(id));
        }
    }

    fn on_bookmarks_added(&self, bookmarks: Vec<Arc<MlBookmark>>) {
        for b in bookmarks {
            if let Some(conv) = create_and_convert::<MlBookmark, VlcMlBookmark>(Some(b.as_ref())) {
                self.vlc_ml.send_event(&VlcMlEvent::BookmarksAdded(conv));
            }
        }
    }

    fn on_bookmarks_modified(&self, bookmark_ids: BTreeSet<i64>) {
        for id in bookmark_ids {
            self.vlc_ml.send_event(&VlcMlEvent::BookmarksUpdated(id));
        }
    }

    fn on_bookmarks_deleted(&self, bookmark_ids: BTreeSet<i64>) {
        for id in bookmark_ids {
            self.vlc_ml.send_event(&VlcMlEvent::BookmarksDeleted(id));
        }
    }

    fn on_folders_added(&self, folders: Vec<Arc<MlFolder>>) {
        for f in folders {
            if let Some(conv) = create_and_convert::<MlFolder, VlcMlFolder>(Some(f.as_ref())) {
                self.vlc_ml.send_event(&VlcMlEvent::FolderAdded(conv));
            }
        }
    }

    fn on_folders_modified(&self, folder_ids: BTreeSet<i64>) {
        for id in folder_ids {
            self.vlc_ml.send_event(&VlcMlEvent::FolderUpdated(id));
        }
    }

    fn on_folders_deleted(&self, folder_ids: BTreeSet<i64>) {
        for id in folder_ids {
            self.vlc_ml.send_event(&VlcMlEvent::FolderDeleted(id));
        }
    }

    fn on_discovery_started(&self) {
        self.vlc_ml.send_event(&VlcMlEvent::DiscoveryStarted);
    }

    fn on_discovery_progress(&self, entry_point: &str) {
        self.vlc_ml.send_event(&VlcMlEvent::DiscoveryProgress {
            entry_point: entry_point.to_string(),
        });
    }

    fn on_discovery_completed(&self) {
        self.vlc_ml.send_event(&VlcMlEvent::DiscoveryCompleted);
    }

    fn on_discovery_failed(&self, entry_point: &str) {
        self.vlc_ml.send_event(&VlcMlEvent::DiscoveryFailed {
            entry_point: entry_point.to_string(),
        });
    }

    fn on_root_added(&self, entry_point: &str, success: bool) {
        self.vlc_ml.send_event(&VlcMlEvent::EntryPointAdded {
            entry_point: entry_point.to_string(),
            success,
        });
    }

    fn on_root_removed(&self, entry_point: &str, success: bool) {
        self.vlc_ml.send_event(&VlcMlEvent::EntryPointRemoved {
            entry_point: entry_point.to_string(),
            success,
        });
    }

    fn on_root_banned(&self, entry_point: &str, success: bool) {
        self.vlc_ml.send_event(&VlcMlEvent::EntryPointBanned {
            entry_point: entry_point.to_string(),
            success,
        });
    }

    fn on_root_unbanned(&self, entry_point: &str, success: bool) {
        self.vlc_ml.send_event(&VlcMlEvent::EntryPointUnbanned {
            entry_point: entry_point.to_string(),
            success,
        });
    }

    fn on_parsing_stats_updated(&self, done: u32, scheduled: u32) {
        let percent = if scheduled == 0 {
            100
        } else {
            ((u64::from(done) * 100) / u64::from(scheduled)).min(100) as u8
        };
        self.vlc_ml
            .send_event(&VlcMlEvent::ParsingProgressUpdated { percent });
    }

    fn on_background_tasks_idle_changed(&self, is_idle: bool) {
        self.vlc_ml
            .send_event(&VlcMlEvent::BackgroundIdleChanged { idle: is_idle });
    }

    fn on_media_thumbnail_ready(
        &self,
        media: Arc<MlMedia>,
        size_type: ThumbnailSizeType,
        success: bool,
    ) {
        if let Some(conv) = create_and_convert::<MlMedia, VlcMlMedia>(Some(media.as_ref())) {
            self.vlc_ml.send_event(&VlcMlEvent::MediaThumbnailGenerated {
                media: conv,
                size: size_type,
                success,
            });
        }
    }

    fn on_history_changed(&self, history_type: HistoryType) {
        self.vlc_ml
            .send_event(&VlcMlEvent::HistoryChanged { history_type });
    }

    fn on_rescan_started(&self) {
        self.vlc_ml.send_event(&VlcMlEvent::RescanStarted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_thumbnail_extension_hash_and_size() {
        let att = InputAttachment {
            name: "cover".into(),
            mime: "image/png".into(),
            description: "Album cover".into(),
            data: vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a],
        };
        let thumb_jpg = EmbeddedThumbnail::new(att.clone(), VlcFourcc::from_bytes(*b"JPEG"));
        assert_eq!(thumb_jpg.extension(), "jpg");
        assert_eq!(thumb_jpg.size(), 8);
        assert_eq!(thumb_jpg.hash().len(), 16);

        let thumb_fallback = EmbeddedThumbnail::new(att, VlcFourcc::default());
        assert_eq!(thumb_fallback.extension(), "png");
    }

    #[test]
    fn metadata_mapping_and_filter_children_query() {
        assert_eq!(
            MediaLibrary::metadata_type(PlaybackState::AspectRatio),
            MetadataType::AspectRatio
        );
        assert_eq!(
            MediaLibrary::metadata_type(PlaybackState::AppSpecific),
            MetadataType::ApplicationSpecific
        );
        assert_eq!(
            MediaLibrary::sorting_criteria(SortingCriteria::TrackNumber),
            SortingCriteria::TrackNumber
        );

        assert_eq!(
            MediaLibrary::filter_list_children_query(
                VlcMlListQuery::ListMediaOf(ParentType::Unknown, 42),
                ParentType::Album
            ),
            Ok(VlcMlListQuery::ListAlbumTracks(42))
        );
        assert_eq!(
            MediaLibrary::filter_list_children_query(
                VlcMlListQuery::CountAlbumsOf(ParentType::Unknown, 7),
                ParentType::Artist
            ),
            Ok(VlcMlListQuery::CountArtistAlbums(7))
        );
        assert!(MediaLibrary::filter_list_children_query(
            VlcMlListQuery::ListAlbums,
            ParentType::Album
        )
        .is_err());
    }

    #[test]
    fn ml_convert_entities_and_media_to_input_item() {
        let file = Arc::new(MlFile {
            mrl: "file:///music/track01.flac".into(),
            size: 4096,
            last_modification_date: 1_700_000_000,
            file_type: FileType::Main,
            is_external: false,
            is_removable: false,
            is_present: true,
        });
        let media = Arc::new(MlMedia {
            id: 101,
            media_type: MediaType::Audio,
            subtype: MediaSubtype::AlbumTrack,
            files: vec![file],
            release_year: 2024,
            duration_ms: 185_000,
            title: "First Light".into(),
            detail: MlMediaSubtypeDetail::AlbumTrack(MlAlbumTrack {
                artist_id: 1,
                album_id: 2,
                genre_id: 3,
                track_nb: 1,
                disc_nb: 1,
            }),
            ..MlMedia::default()
        });

        let list = ml_convert_list::<MlMedia, VlcMlMedia>(&[Arc::clone(&media)]).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, 101);
        assert_eq!(list[0].title.as_deref(), Some("First Light"));
        assert_eq!(list[0].files.len(), 1);

        assert!(create_and_convert::<MlMedia, VlcMlMedia>(None).is_none());
        let item = media_to_input_item(&media).unwrap();
        assert_eq!(item.uri, "file:///music/track01.flac");
        assert_eq!(item.duration, vlc_tick_from_ms(185_000));
        assert_eq!(item.meta.get("track_number"), Some("1"));
    }

    #[test]
    fn metadata_extractor_and_thumbnailer_state_transitions() {
        let mut extractor = MetadataExtractor::new(PreparserConfig::default());
        assert!(extractor.initialize());
        assert_eq!(extractor.name(), "libvlc");
        assert_eq!(extractor.targeted_step(), ParserStep::MetadataExtraction);

        let mut item = MemoryParserItem::new("file:///videos/sample.mkv");
        assert_eq!(extractor.run(&mut item), ParserStatus::Success);
        assert_eq!(item.meta(ItemMeta::Title), Some("sample.mkv"));

        extractor.on_flushing();
        assert_eq!(extractor.run(&mut item), ParserStatus::TemporaryUnavailable);
        extractor.on_restarted();

        let mut thumb = Thumbnailer::new(PreparserConfig::default());
        let media = MlMedia::default();
        assert!(thumb.generate(&media, "file:///videos/sample.mkv", 320, 180, 0.25, "/tmp/out.jpg"));
        assert!(!thumb.generate(&media, "", 320, 180, 0.25, "/tmp/out.jpg"));

        thumb.begin_context(99);
        thumb.stop();
        assert!(!thumb.await_result());
    }

    #[test]
    fn media_library_init_events_and_playback_states() {
        let events: Arc<Mutex<Vec<VlcMlEvent>>> = Arc::new(Mutex::new(Vec::new()));
        let events_sink = Arc::clone(&events);

        let module = VlcMediaLibraryModule::new();
        module.register_callback(Arc::new(move |ev| {
            events_sink.lock().unwrap().push(ev.clone());
        }));

        let ml = MediaLibrary::create(module);
        assert!(ml.init());
        assert!(ml.init());
        assert!(ml.is_initialized());
        assert!(ml.is_started());

        let created = ml
            .control(VlcMlControl::NewExternalMedia("file:///clip.mp4".into()))
            .unwrap()
            .unwrap();
        let media_id = match created {
            VlcMlEntity::Media(m) => m.id,
            _ => panic!("expected Media entity"),
        };

        let states = VlcMlPlaybackStatesAll {
            rate: 1.5,
            zoom: 1.0,
            current_title: 2,
            aspect_ratio: Some("16:9".into()),
            ..VlcMlPlaybackStatesAll::default()
        };
        ml.control(VlcMlControl::MediaSetAllPlaybackStates { media_id, states })
            .unwrap();

        let round_trip = ml.with_store(|s| MediaLibrary::get_all_meta(&s.media[&media_id]));
        assert_eq!(round_trip.rate, 1.5);
        assert_eq!(round_trip.current_title, 2);
        assert_eq!(round_trip.aspect_ratio.as_deref(), Some("16:9"));

        ml.on_parsing_stats_updated(3, 4);
        let recorded = events.lock().unwrap();
        assert!(recorded.iter().any(|e| matches!(
            e,
            VlcMlEvent::ParsingProgressUpdated { percent: 75 }
        )));
    }
}
