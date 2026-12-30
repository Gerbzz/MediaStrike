//! Pure-Rust port of `videolan/vlc` `modules/misc/medialibrary/MetadataExtractor.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/misc/medialibrary/MetadataExtractor.cpp` (~323 LOC)
//! - Copyright © 2008-2018 VLC authors, VideoLAN and VideoLabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements `EmbeddedThumbnail` and `MetadataExtractor` (`IParserService`
//! implementation backed by libvlccore preparser primitives).

use std::collections::VecDeque;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex};

use crate::prelude::*;

/// FourCC for JPEG images (`VLC_CODEC_JPEG`).
pub const VLC_CODEC_JPEG: VlcFourcc = VlcFourcc::from_bytes(*b"jpeg");
/// FourCC for PNG images (`VLC_CODEC_PNG`).
pub const VLC_CODEC_PNG: VlcFourcc = VlcFourcc::from_bytes(*b"png ");
/// FourCC for GIF images (`VLC_CODEC_GIF`).
pub const VLC_CODEC_GIF: VlcFourcc = VlcFourcc::from_bytes(*b"gif ");
/// FourCC for BMP images (`VLC_CODEC_BMP`).
pub const VLC_CODEC_BMP: VlcFourcc = VlcFourcc::from_bytes(*b"bmp ");
/// FourCC for WebP images (`VLC_CODEC_WEBP`).
pub const VLC_CODEC_WEBP: VlcFourcc = VlcFourcc::from_bytes(*b"WEBP");
/// FourCC for TIFF images (`VLC_CODEC_TIFF`).
pub const VLC_CODEC_TIFF: VlcFourcc = VlcFourcc::from_bytes(*b"tiff");

/// MD5 digest length in raw bytes (`VLC_HASH_MD5_DIGEST_SIZE`).
pub const VLC_HASH_MD5_DIGEST_SIZE: usize = 16;
/// MD5 digest length as hexadecimal string (`VLC_HASH_MD5_DIGEST_HEX_SIZE`).
pub const VLC_HASH_MD5_DIGEST_HEX_SIZE: usize = 32;

/// Preparser task flag: parse item metadata/tracks (`VLC_PREPARSER_TYPE_PARSE`).
pub const VLC_PREPARSER_TYPE_PARSE: u32 = 0x01;
/// Preparser option flag: expand subitems (`VLC_PREPARSER_OPTION_SUBITEMS`).
pub const VLC_PREPARSER_OPTION_SUBITEMS: u32 = 0x02;

/// Default preparser timeout (`VLC_TICK_FROM_SEC(5)`).
pub const DEFAULT_PREPARSER_TIMEOUT: VlcTick = vlc_tick_from_sec(5);

/// Service name returned by `MetadataExtractor::name()`.
pub const METADATA_EXTRACTOR_NAME: &str = "libvlccore extraction";

/// Maps an image MIME type string to its corresponding VLC FourCC (`image_Mime2Fourcc`).
pub fn image_mime_to_fourcc(mime: &str) -> VlcFourcc {
    let normalized = mime.trim().to_ascii_lowercase();
    match normalized.as_str() {
        "image/jpeg" | "image/jpg" | "image/pjpeg" => VLC_CODEC_JPEG,
        "image/png" | "image/x-png" => VLC_CODEC_PNG,
        "image/gif" => VLC_CODEC_GIF,
        "image/bmp" | "image/x-bmp" | "image/x-ms-bmp" => VLC_CODEC_BMP,
        "image/webp" => VLC_CODEC_WEBP,
        "image/tiff" => VLC_CODEC_TIFF,
        _ => VlcFourcc(0),
    }
}

/// VLC input attachment (`input_attachment_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

impl InputAttachment {
    pub fn new(
        name: impl Into<String>,
        mime: impl Into<String>,
        description: impl Into<String>,
        data: Vec<u8>,
    ) -> Self {
        Self {
            name: name.into(),
            mime: mime.into(),
            description: description.into(),
            data,
        }
    }
}

/// Audio elementary stream parameters (`audio_format_t` subset).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct AudioFormat {
    pub channels: u16,
    pub rate: u32,
}

/// Video elementary stream parameters (`video_format_t` subset).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub width: u32,
    pub height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
}

/// Elementary stream format descriptor (`es_format_t` subset used by `MetadataExtractor`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub bitrate: u32,
    pub language: Option<String>,
    pub description: Option<String>,
    pub audio: AudioFormat,
    pub video: VideoFormat,
}

/// Parsed VLC input item (`input_item_t` subset).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: Option<VlcMeta>,
    pub es_vec: Vec<EsFormat>,
}

impl InputItem {
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            duration: VLC_TICK_INVALID,
            meta: None,
            es_vec: Vec::new(),
        }
    }
}

/// Node in a parsed subitem tree (`input_item_node_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItemNode {
    pub item: InputItem,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    pub fn new(item: InputItem) -> Self {
        Self {
            item,
            children: Vec::new(),
        }
    }
}

/// VLC metadata keys (`vlc_meta_type_t` subset mapped by `MetadataExtractor`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMetaType {
    Title,
    ArtworkUrl,
    ShowName,
    Episode,
    Album,
    Genre,
    Date,
    Rating,
    AlbumArtist,
    Artist,
    TrackNumber,
    DiscNumber,
    DiscTotal,
}

impl VlcMetaType {
    /// Canonical key string stored in `VlcMeta`.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::ArtworkUrl => "artwork_url",
            Self::ShowName => "show_name",
            Self::Episode => "episode",
            Self::Album => "album",
            Self::Genre => "genre",
            Self::Date => "date",
            Self::Rating => "rating",
            Self::AlbumArtist => "album_artist",
            Self::Artist => "artist",
            Self::TrackNumber => "track_number",
            Self::DiscNumber => "disc_number",
            Self::DiscTotal => "disc_total",
        }
    }
}

/// Medialibrary parser item metadata field (`medialibrary::parser::IItem::Metadata`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ItemMetadata {
    Title,
    ArtworkUrl,
    ShowName,
    Episode,
    Album,
    Genre,
    Date,
    Rating,
    AlbumArtist,
    Artist,
    TrackNumber,
    DiscNumber,
    DiscTotal,
}

/// Field mapping table matching `MetadataExtractor::populateItem`.
const META_FIELD_MAP: &[(ItemMetadata, VlcMetaType)] = &[
    (ItemMetadata::Title, VlcMetaType::Title),
    (ItemMetadata::ArtworkUrl, VlcMetaType::ArtworkUrl),
    (ItemMetadata::ShowName, VlcMetaType::ShowName),
    (ItemMetadata::Episode, VlcMetaType::Episode),
    (ItemMetadata::Album, VlcMetaType::Album),
    (ItemMetadata::Genre, VlcMetaType::Genre),
    (ItemMetadata::Date, VlcMetaType::Date),
    (ItemMetadata::Rating, VlcMetaType::Rating),
    (ItemMetadata::AlbumArtist, VlcMetaType::AlbumArtist),
    (ItemMetadata::Artist, VlcMetaType::Artist),
    (ItemMetadata::TrackNumber, VlcMetaType::TrackNumber),
    (ItemMetadata::DiscNumber, VlcMetaType::DiscNumber),
    (ItemMetadata::DiscTotal, VlcMetaType::DiscTotal),
];

/// Medialibrary file type (`medialibrary::IFile::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FileType {
    #[default]
    Unknown,
    Main,
    External,
    Sub,
    Disc,
    Playlist,
}

/// Medialibrary parser execution status (`medialibrary::parser::Status`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ParserStatus {
    Success,
    Fatal,
    TemporaryUnavailable,
    Completed,
}

/// Medialibrary parser pipeline step (`medialibrary::parser::Step`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ParserStep {
    None,
    MetadataExtraction,
    MetadataAnalysis,
    Completed,
}

/// Track media type (`medialibrary::parser::IItem::Track::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TrackType {
    Unknown,
    Video,
    Audio,
    Subtitle,
}

/// Audio track details (`IItem::Track::u.a`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioTrackInfo {
    pub nb_channels: u16,
    pub rate: u32,
}

/// Video track details (`IItem::Track::u.v`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoTrackInfo {
    pub fps_num: u32,
    pub fps_den: u32,
    pub width: u32,
    pub height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
}

/// Type-specific track payload (`IItem::Track::u`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TrackDetails {
    Audio(AudioTrackInfo),
    Video(VideoTrackInfo),
    Subtitle,
}

/// Extracted track descriptor (`medialibrary::parser::IItem::Track`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Track {
    pub track_type: TrackType,
    pub details: TrackDetails,
    pub codec: String,
    pub bitrate: u32,
    pub language: String,
    pub description: String,
}

/// Embedded artwork attachment extracted during preparsing (`EmbeddedThumbnail`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EmbeddedThumbnail {
    attachment: Arc<InputAttachment>,
    fcc: VlcFourcc,
}

impl EmbeddedThumbnail {
    /// Creates a new `EmbeddedThumbnail` holding a shared reference to `attachment`.
    pub fn new(attachment: Arc<InputAttachment>, fcc: VlcFourcc) -> Self {
        Self { attachment, fcc }
    }

    /// Returns the underlying attachment.
    pub fn attachment(&self) -> &InputAttachment {
        &self.attachment
    }

    /// Returns the image FourCC.
    pub fn fourcc(&self) -> VlcFourcc {
        self.fcc
    }

    /// Writes the raw embedded thumbnail bytes to `path` (`EmbeddedThumbnail::save`).
    pub fn save(&self, path: impl AsRef<Path>) -> bool {
        let Ok(mut file) = File::create(path) else {
            return false;
        };
        if file.write_all(&self.attachment.data).is_err() {
            return false;
        }
        file.flush().is_ok()
    }

    /// Returns the byte length of the thumbnail payload (`EmbeddedThumbnail::size`).
    pub fn size(&self) -> usize {
        self.attachment.data.len()
    }

    /// Computes the uppercase hexadecimal MD5 digest of the thumbnail bytes (`EmbeddedThumbnail::hash`).
    pub fn hash(&self) -> String {
        let digest = md5_digest(&self.attachment.data);
        const HEX: &[u8; 16] = b"0123456789ABCDEF";
        let mut res = String::with_capacity(VLC_HASH_MD5_DIGEST_HEX_SIZE);
        for &byte in &digest {
            res.push(HEX[(byte >> 4) as usize] as char);
            res.push(HEX[(byte & 0x0F) as usize] as char);
        }
        res
    }

    /// Returns the canonical file extension for supported thumbnail codecs (`EmbeddedThumbnail::extension`).
    pub fn try_extension(&self) -> VlcResult<&'static str> {
        if self.fcc == VLC_CODEC_JPEG {
            Ok("jpg")
        } else if self.fcc == VLC_CODEC_PNG {
            Ok("png")
        } else {
            Err(VlcError::Unsupported(format!(
                "unsupported embedded thumbnail fourcc {}",
                self.fcc
            )))
        }
    }

    /// Returns `"jpg"` or `"png"` for supported codecs, or an empty string otherwise.
    pub fn extension(&self) -> String {
        self.try_extension().unwrap_or_default().to_owned()
    }
}

/// Trait representing a medialibrary parser item (`medialibrary::parser::IItem`).
pub trait ParserItem {
    fn mrl(&self) -> &str;
    fn file_type(&self) -> FileType;
    fn nb_linked_items(&self) -> usize;
    fn set_meta(&mut self, key: ItemMetadata, value: String);
    fn set_duration(&mut self, duration_ms: i64);
    fn add_track(&mut self, track: Track);
    fn add_embedded_thumbnail(&mut self, thumbnail: Arc<EmbeddedThumbnail>);
    fn create_linked_item(
        &mut self,
        mrl: &str,
        file_type: FileType,
        index: usize,
    ) -> &mut dyn ParserItem;
}

/// Concrete in-memory `ParserItem` implementation for standalone extraction and testing.
#[derive(Debug, Clone)]
pub struct ParsedItem {
    pub mrl: String,
    pub file_type: FileType,
    pub index: usize,
    pub meta: Vec<(ItemMetadata, String)>,
    pub duration_ms: i64,
    pub tracks: Vec<Track>,
    pub embedded_thumbnails: Vec<Arc<EmbeddedThumbnail>>,
    pub linked_items: Vec<ParsedItem>,
}

impl ParsedItem {
    pub fn new(mrl: impl Into<String>, file_type: FileType) -> Self {
        Self {
            mrl: mrl.into(),
            file_type,
            index: 0,
            meta: Vec::new(),
            duration_ms: 0,
            tracks: Vec::new(),
            embedded_thumbnails: Vec::new(),
            linked_items: Vec::new(),
        }
    }

    pub fn meta_value(&self, key: ItemMetadata) -> Option<&str> {
        self.meta
            .iter()
            .rev()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.as_str())
    }
}

impl ParserItem for ParsedItem {
    fn mrl(&self) -> &str {
        &self.mrl
    }

    fn file_type(&self) -> FileType {
        self.file_type
    }

    fn nb_linked_items(&self) -> usize {
        self.linked_items.len()
    }

    fn set_meta(&mut self, key: ItemMetadata, value: String) {
        if let Some((_, existing)) = self.meta.iter_mut().find(|(k, _)| *k == key) {
            *existing = value;
        } else {
            self.meta.push((key, value));
        }
    }

    fn set_duration(&mut self, duration_ms: i64) {
        self.duration_ms = duration_ms;
    }

    fn add_track(&mut self, track: Track) {
        self.tracks.push(track);
    }

    fn add_embedded_thumbnail(&mut self, thumbnail: Arc<EmbeddedThumbnail>) {
        self.embedded_thumbnails.push(thumbnail);
    }

    fn create_linked_item(
        &mut self,
        mrl: &str,
        file_type: FileType,
        index: usize,
    ) -> &mut dyn ParserItem {
        let mut child = ParsedItem::new(mrl, file_type);
        child.index = index;
        self.linked_items.push(child);
        let idx = self.linked_items.len() - 1;
        &mut self.linked_items[idx]
    }
}

/// Configuration for `LazyPreparser` (`vlc_preparser_cfg`).
#[derive(Debug, Clone, PartialEq, Eq)]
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
            types: VLC_PREPARSER_TYPE_PARSE | VLC_PREPARSER_OPTION_SUBITEMS,
            max_parser_threads: 1,
            max_thumbnailer_threads: 0,
            timeout: DEFAULT_PREPARSER_TIMEOUT,
            external_process: false,
        }
    }
}

/// Events emitted by a `PreparserBackend` for an active parse request.
#[derive(Debug, Clone)]
pub enum PreparserEvent {
    SubtreeAdded(InputItemNode),
    AttachmentsAdded(Vec<InputAttachment>),
    Ended {
        status: VlcResult<()>,
        item: InputItem,
    },
}

#[derive(Debug, Default)]
struct ParseContextQueue {
    events: VecDeque<PreparserEvent>,
    done: bool,
}

/// Thread-safe handle passed to preparser callbacks (`ParseContext`).
#[derive(Debug)]
pub struct ParseContextHandle {
    queue: Mutex<ParseContextQueue>,
    cond: Condvar,
}

impl ParseContextHandle {
    fn new() -> Self {
        Self {
            queue: Mutex::new(ParseContextQueue::default()),
            cond: Condvar::new(),
        }
    }

    /// Pushes a preparser event and wakes the waiting `MetadataExtractor::run` loop.
    pub fn push_event(&self, event: PreparserEvent) {
        let mut guard = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(event, PreparserEvent::Ended { .. }) {
            guard.done = true;
        }
        guard.events.push_back(event);
        self.cond.notify_all();
    }

    /// Returns whether the terminal `Ended` event has been delivered.
    pub fn is_done(&self) -> bool {
        let guard = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        guard.done
    }

    fn pop_or_wait(&self) -> Option<PreparserEvent> {
        let mut guard = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(ev) = guard.events.pop_front() {
                return Some(ev);
            }
            if guard.done {
                return None;
            }
            guard = self.cond.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
    }
}

/// Abstract preparser backend replacing C `vlc_preparser_t` + `vlc_preparser_req`.
pub trait PreparserBackend: Send + Sync {
    /// Submits an item for preparsing with the given option flags.
    fn submit(
        &self,
        input_item: InputItem,
        options: u32,
        ctx: Arc<ParseContextHandle>,
    ) -> VlcResult<()>;

    /// Cancels any active preparser requests (`vlc_preparser_Cancel`).
    fn cancel(&self, ctx: Option<&Arc<ParseContextHandle>>);
}

type BackendFactory = Box<dyn Fn(&PreparserConfig) -> Option<Arc<dyn PreparserBackend>> + Send + Sync>;

/// Lazy preparser wrapper matching `LazyPreparser`.
pub struct LazyPreparser {
    config: PreparserConfig,
    instance: Mutex<Option<Arc<dyn PreparserBackend>>>,
    factory: BackendFactory,
}

impl LazyPreparser {
    /// Creates a `LazyPreparser` that creates its backend on first `instance()` call.
    pub fn new<F>(config: PreparserConfig, factory: F) -> Self
    where
        F: Fn(&PreparserConfig) -> Option<Arc<dyn PreparserBackend>> + Send + Sync + 'static,
    {
        Self {
            config,
            instance: Mutex::new(None),
            factory: Box::new(factory),
        }
    }

    /// Returns the existing backend without creating one (`LazyPreparser::get`).
    pub fn get(&self) -> Option<Arc<dyn PreparserBackend>> {
        self.instance.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Returns the backend, creating it lazily if needed (`LazyPreparser::instance`).
    pub fn instance(&self) -> Option<Arc<dyn PreparserBackend>> {
        let mut guard = self.instance.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(existing) = guard.as_ref() {
            return Some(Arc::clone(existing));
        }
        let created = (self.factory)(&self.config)?;
        *guard = Some(Arc::clone(&created));
        Some(created)
    }

    /// Returns the preparser configuration.
    pub fn config(&self) -> &PreparserConfig {
        &self.config
    }
}

/// Medialibrary `IParserService` implementation using libvlccore preparsing (`MetadataExtractor`).
pub struct MetadataExtractor {
    state: Mutex<Option<Arc<ParseContextHandle>>>,
    cond: Condvar,
    parser: LazyPreparser,
}

impl MetadataExtractor {
    /// Creates a `MetadataExtractor` with the default preparser configuration and an explicit backend factory.
    pub fn new<F>(factory: F) -> Self
    where
        F: Fn(&PreparserConfig) -> Option<Arc<dyn PreparserBackend>> + Send + Sync + 'static,
    {
        Self::with_config(PreparserConfig::default(), factory)
    }

    /// Creates a `MetadataExtractor` with an explicit `PreparserConfig` and backend factory.
    pub fn with_config<F>(config: PreparserConfig, factory: F) -> Self
    where
        F: Fn(&PreparserConfig) -> Option<Arc<dyn PreparserBackend>> + Send + Sync + 'static,
    {
        Self {
            state: Mutex::new(None),
            cond: Condvar::new(),
            parser: LazyPreparser::new(config, factory),
        }
    }

    /// Creates a `MetadataExtractor` directly bound to a pre-built `PreparserBackend`.
    pub fn with_backend(backend: Arc<dyn PreparserBackend>) -> Self {
        Self::new(move |_| Some(Arc::clone(&backend)))
    }

    /// Returns the preparser configuration.
    pub fn config(&self) -> &PreparserConfig {
        self.parser.config()
    }

    /// Populates `item` with metadata, duration, and ES tracks from `input_item` (`MetadataExtractor::populateItem`).
    pub fn populate_item(item: &mut dyn ParserItem, input_item: &InputItem) {
        let empty_string_wrapper = |opt: Option<&str>| -> String {
            opt.map(ToOwned::to_owned).unwrap_or_default()
        };

        if let Some(meta) = input_item.meta.as_ref() {
            for &(dst_key, src_key) in META_FIELD_MAP {
                item.set_meta(dst_key, empty_string_wrapper(meta.get(src_key.key())));
            }
        }

        item.set_duration(ms_from_vlc_tick(input_item.duration));

        for p_es in &input_item.es_vec {
            let (track_type, details) = match p_es.cat {
                EsCategory::Audio => (
                    TrackType::Audio,
                    TrackDetails::Audio(AudioTrackInfo {
                        nb_channels: p_es.audio.channels,
                        rate: p_es.audio.rate,
                    }),
                ),
                EsCategory::Video => (
                    TrackType::Video,
                    TrackDetails::Video(VideoTrackInfo {
                        fps_num: p_es.video.frame_rate,
                        fps_den: p_es.video.frame_rate_base,
                        width: p_es.video.width,
                        height: p_es.video.height,
                        sar_num: p_es.video.sar_num,
                        sar_den: p_es.video.sar_den,
                    }),
                ),
                EsCategory::Spu => (TrackType::Subtitle, TrackDetails::Subtitle),
                EsCategory::Unknown | EsCategory::Data => continue,
            };

            let fourcc = p_es.codec.to_bytes();
            let codec = String::from_utf8_lossy(&fourcc).into_owned();

            item.add_track(Track {
                track_type,
                details,
                codec,
                bitrate: p_es.bitrate,
                language: empty_string_wrapper(p_es.language.as_deref()),
                description: empty_string_wrapper(p_es.description.as_deref()),
            });
        }
    }

    /// Handles completion of preparsing (`MetadataExtractor::onParserEnded`).
    pub fn on_parser_ended(
        item: &mut dyn ParserItem,
        status: &VlcResult<()>,
        input_item: &InputItem,
    ) -> ParserStatus {
        if status.is_ok() {
            if item.file_type() == FileType::Playlist && item.nb_linked_items() == 0 {
                ParserStatus::Fatal
            } else {
                Self::populate_item(item, input_item);
                ParserStatus::Success
            }
        } else {
            ParserStatus::Fatal
        }
    }

    /// Handles subitems discovered during preparsing (`MetadataExtractor::onParserSubtreeAdded`).
    pub fn on_parser_subtree_added(item: &mut dyn ParserItem, subtree: &InputItemNode) {
        for (i, child) in subtree.children.iter().enumerate() {
            let sub_item = item.create_linked_item(&child.item.uri, FileType::Main, i);
            Self::populate_item(sub_item, &child.item);
        }
    }

    /// Filters and attaches embedded PNG/JPEG thumbnails (`MetadataExtractor::onAttachmentsAdded`).
    pub fn on_attachments_added(item: &mut dyn ParserItem, attachments: &[InputAttachment]) {
        for a in attachments {
            let fcc = image_mime_to_fourcc(&a.mime);
            if fcc != VLC_CODEC_PNG && fcc != VLC_CODEC_JPEG {
                continue;
            }
            item.add_embedded_thumbnail(Arc::new(EmbeddedThumbnail::new(
                Arc::new(a.clone()),
                fcc,
            )));
        }
    }

    /// Runs metadata extraction on `item` (`MetadataExtractor::run`).
    pub fn run(&self, item: &mut dyn ParserItem) -> ParserStatus {
        let input_item = InputItem::new(item.mrl(), "");

        let Some(preparser) = self.parser.instance() else {
            return ParserStatus::Fatal;
        };

        let ctx = Arc::new(ParseContextHandle::new());
        {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            *guard = Some(Arc::clone(&ctx));
        }

        let options = VLC_PREPARSER_TYPE_PARSE | VLC_PREPARSER_OPTION_SUBITEMS;
        if preparser.submit(input_item, options, Arc::clone(&ctx)).is_err() {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            *guard = None;
            self.cond.notify_all();
            return ParserStatus::Fatal;
        }

        let mut final_status = ParserStatus::Fatal;
        while let Some(event) = ctx.pop_or_wait() {
            match event {
                PreparserEvent::SubtreeAdded(subtree) => {
                    Self::on_parser_subtree_added(item, &subtree);
                }
                PreparserEvent::AttachmentsAdded(attachments) => {
                    Self::on_attachments_added(item, &attachments);
                }
                PreparserEvent::Ended {
                    status,
                    item: parsed_item,
                } => {
                    final_status = Self::on_parser_ended(item, &status, &parsed_item);
                    break;
                }
            }
        }

        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        *guard = None;
        self.cond.notify_all();
        final_status
    }

    /// Service name (`MetadataExtractor::name`).
    pub fn name(&self) -> &'static str {
        METADATA_EXTRACTOR_NAME
    }

    /// Targeted parser pipeline step (`MetadataExtractor::targetedStep`).
    pub fn targeted_step(&self) -> ParserStep {
        ParserStep::MetadataExtraction
    }

    /// Initializes the parser service (`MetadataExtractor::initialize`).
    pub fn initialize(&mut self) -> bool {
        true
    }

    /// Flushing hook (`MetadataExtractor::onFlushing`).
    pub fn on_flushing(&mut self) {}

    /// Restart hook (`MetadataExtractor::onRestarted`).
    pub fn on_restarted(&mut self) {}

    /// Cancels active preparsing and waits for completion (`MetadataExtractor::stop`).
    pub fn stop(&self) {
        let Some(preparser) = self.parser.get() else {
            return;
        };

        // `cancel` may invoke callbacks synchronously on this thread, so the mutex
        // must remain unlocked while calling it.
        preparser.cancel(None);

        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        while let Some(ctx) = guard.as_ref() {
            if ctx.is_done() {
                break;
            }
            guard = self.cond.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
    }
}

/// Pure-Rust RFC 1321 MD5 digest for `EmbeddedThumbnail::hash`.
fn md5_digest(input: &[u8]) -> [u8; VLC_HASH_MD5_DIGEST_SIZE] {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
        5,  9, 14, 20, 5,  9, 14, 20, 5,  9, 14, 20, 5,  9, 14, 20,
        4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
        6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee,
        0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
        0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be,
        0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
        0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa,
        0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
        0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
        0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c,
        0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
        0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05,
        0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
        0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039,
        0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1,
        0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
    ];

    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(input.len() + 72);
    padded.extend_from_slice(input);
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_le_bytes());

    let mut a0: u32 = 0x67452301;
    let mut b0: u32 = 0xefcdab89;
    let mut c0: u32 = 0x98badcfe;
    let mut d0: u32 = 0x10325476;

    for chunk in padded.chunks_exact(64) {
        let mut m = [0u32; 16];
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            m[i] = u32::from_le_bytes([word[0], word[1], word[2], word[3]]);
        }

        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let temp = f
                .wrapping_add(a)
                .wrapping_add(K[i])
                .wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(temp.rotate_left(S[i]));
        }

        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut out = [0u8; VLC_HASH_MD5_DIGEST_SIZE];
    out[0..4].copy_from_slice(&a0.to_le_bytes());
    out[4..8].copy_from_slice(&b0.to_le_bytes());
    out[8..12].copy_from_slice(&c0.to_le_bytes());
    out[12..16].copy_from_slice(&d0.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct SyncMockPreparser {
        events: Vec<PreparserEvent>,
        cancel_count: AtomicUsize,
    }

    impl PreparserBackend for SyncMockPreparser {
        fn submit(
            &self,
            _input_item: InputItem,
            _options: u32,
            ctx: Arc<ParseContextHandle>,
        ) -> VlcResult<()> {
            for ev in &self.events {
                ctx.push_event(ev.clone());
            }
            Ok(())
        }

        fn cancel(&self, _ctx: Option<&Arc<ParseContextHandle>>) {
            self.cancel_count.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn embedded_thumbnail_hash_size_extension_and_save() {
        let empty_att = Arc::new(InputAttachment::new("empty", "image/png", "", vec![]));
        let empty_thumb = EmbeddedThumbnail::new(empty_att, VLC_CODEC_PNG);
        assert_eq!(empty_thumb.size(), 0);
        assert_eq!(empty_thumb.extension(), "png");
        assert_eq!(empty_thumb.hash(), "D41D8CD98F00B204E9800998ECF8427E");

        let abc_att = Arc::new(InputAttachment::new(
            "cover",
            "image/jpeg",
            "front",
            b"abc".to_vec(),
        ));
        let abc_thumb = EmbeddedThumbnail::new(abc_att, VLC_CODEC_JPEG);
        assert_eq!(abc_thumb.size(), 3);
        assert_eq!(abc_thumb.extension(), "jpg");
        assert_eq!(abc_thumb.hash(), "900150983CD24FB0D6963F7D28E17F72");

        let tmp_path = std::env::temp_dir().join("mediastrike_metadataextractor_thumb_test.jpg");
        assert!(abc_thumb.save(&tmp_path));
        let saved = std::fs::read(&tmp_path).expect("saved thumbnail readable");
        assert_eq!(saved, b"abc");
        let _ = std::fs::remove_file(&tmp_path);
    }

    #[test]
    fn populate_item_maps_metadata_duration_and_tracks() {
        let mut meta = VlcMeta::new();
        meta.set("title", "Test Title");
        meta.set("artist", "Test Artist");
        meta.set("track_number", "7");

        let mut input = InputItem::new("file:///media/song.mkv", "song.mkv");
        input.duration = vlc_tick_from_ms(12_345);
        input.meta = Some(meta);
        input.es_vec = vec![
            EsFormat {
                cat: EsCategory::Audio,
                codec: VlcFourcc::from_bytes(*b"mp4a"),
                bitrate: 192_000,
                language: Some("eng".into()),
                description: None,
                audio: AudioFormat {
                    channels: 2,
                    rate: 48_000,
                },
                video: VideoFormat::default(),
            },
            EsFormat {
                cat: EsCategory::Video,
                codec: VlcFourcc::from_bytes(*b"h264"),
                bitrate: 4_000_000,
                language: None,
                description: Some("Main".into()),
                audio: AudioFormat::default(),
                video: VideoFormat {
                    frame_rate: 24_000,
                    frame_rate_base: 1001,
                    width: 1920,
                    height: 1080,
                    sar_num: 1,
                    sar_den: 1,
                },
            },
            EsFormat {
                cat: EsCategory::Spu,
                codec: VlcFourcc::from_bytes(*b"subt"),
                bitrate: 0,
                language: Some("fra".into()),
                description: None,
                audio: AudioFormat::default(),
                video: VideoFormat::default(),
            },
            EsFormat {
                cat: EsCategory::Data,
                codec: VlcFourcc::from_bytes(*b"data"),
                ..EsFormat::default()
            },
        ];

        let mut out = ParsedItem::new("file:///media/song.mkv", FileType::Main);
        MetadataExtractor::populate_item(&mut out, &input);

        assert_eq!(out.duration_ms, 12_345);
        assert_eq!(out.meta_value(ItemMetadata::Title), Some("Test Title"));
        assert_eq!(out.meta_value(ItemMetadata::Artist), Some("Test Artist"));
        assert_eq!(out.meta_value(ItemMetadata::TrackNumber), Some("7"));
        assert_eq!(out.meta_value(ItemMetadata::Album), Some(""));
        assert_eq!(out.meta_value(ItemMetadata::DiscTotal), Some(""));

        assert_eq!(out.tracks.len(), 3);
        assert_eq!(out.tracks[0].codec, "mp4a");
        assert_eq!(
            out.tracks[0].details,
            TrackDetails::Audio(AudioTrackInfo {
                nb_channels: 2,
                rate: 48_000
            })
        );
        assert_eq!(out.tracks[1].codec, "h264");
        assert_eq!(out.tracks[1].description, "Main");
        assert_eq!(
            out.tracks[1].details,
            TrackDetails::Video(VideoTrackInfo {
                fps_num: 24_000,
                fps_den: 1001,
                width: 1920,
                height: 1080,
                sar_num: 1,
                sar_den: 1,
            })
        );
        assert_eq!(out.tracks[2].track_type, TrackType::Subtitle);
        assert_eq!(out.tracks[2].language, "fra");
    }

    #[test]
    fn extractor_run_handles_playlists_subitems_and_attachments() {
        let empty_playlist_backend = Arc::new(SyncMockPreparser {
            events: vec![PreparserEvent::Ended {
                status: Ok(()),
                item: InputItem::new("file:///empty.m3u", "empty.m3u"),
            }],
            cancel_count: AtomicUsize::new(0),
        });
        let mde_empty = MetadataExtractor::with_backend(empty_playlist_backend);
        let mut playlist_item = ParsedItem::new("file:///empty.m3u", FileType::Playlist);
        assert_eq!(mde_empty.run(&mut playlist_item), ParserStatus::Fatal);

        let mut child_meta = VlcMeta::new();
        child_meta.set("title", "Track One");
        let mut child_input = InputItem::new("file:///track1.flac", "track1.flac");
        child_input.duration = vlc_tick_from_sec(180);
        child_input.meta = Some(child_meta);

        let mut root_node = InputItemNode::new(InputItem::new("file:///list.m3u", "list.m3u"));
        root_node.children.push(InputItemNode::new(child_input));

        let rich_backend = Arc::new(SyncMockPreparser {
            events: vec![
                PreparserEvent::AttachmentsAdded(vec![
                    InputAttachment::new("gif", "image/gif", "", vec![1, 2]),
                    InputAttachment::new("cover", "image/png", "", vec![3, 4, 5]),
                ]),
                PreparserEvent::SubtreeAdded(root_node),
                PreparserEvent::Ended {
                    status: Ok(()),
                    item: InputItem::new("file:///list.m3u", "list.m3u"),
                },
            ],
            cancel_count: AtomicUsize::new(0),
        });

        let mde = MetadataExtractor::with_backend(rich_backend);
        let mut item = ParsedItem::new("file:///list.m3u", FileType::Playlist);
        assert_eq!(mde.run(&mut item), ParserStatus::Success);
        assert_eq!(item.embedded_thumbnails.len(), 1);
        assert_eq!(item.embedded_thumbnails[0].extension(), "png");
        assert_eq!(item.linked_items.len(), 1);
        assert_eq!(item.linked_items[0].duration_ms, 180_000);
        assert_eq!(
            item.linked_items[0].meta_value(ItemMetadata::Title),
            Some("Track One")
        );
    }

    #[test]
    fn service_metadata_lazy_stop_and_mime_lookup() {
        let init_calls = Arc::new(AtomicUsize::new(0));
        let init_calls_clone = Arc::clone(&init_calls);
        let mut mde = MetadataExtractor::new(move |_| {
            init_calls_clone.fetch_add(1, Ordering::SeqCst);
            None
        });

        assert_eq!(mde.name(), "libvlccore extraction");
        assert_eq!(mde.targeted_step(), ParserStep::MetadataExtraction);
        assert!(mde.initialize());
        assert_eq!(
            mde.config().types,
            VLC_PREPARSER_TYPE_PARSE | VLC_PREPARSER_OPTION_SUBITEMS
        );
        assert_eq!(mde.config().max_parser_threads, 1);
        assert_eq!(mde.config().max_thumbnailer_threads, 0);
        assert_eq!(mde.config().timeout, vlc_tick_from_sec(5));

        mde.on_flushing();
        mde.on_restarted();
        mde.stop();
        assert_eq!(init_calls.load(Ordering::SeqCst), 0);

        assert_eq!(image_mime_to_fourcc(" image/JPEG "), VLC_CODEC_JPEG);
        assert_eq!(image_mime_to_fourcc("image/png"), VLC_CODEC_PNG);
        assert_eq!(image_mime_to_fourcc("application/octet-stream"), VlcFourcc(0));
    }
}
