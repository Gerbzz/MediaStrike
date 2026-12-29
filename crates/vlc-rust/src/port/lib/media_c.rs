//! Pure-Rust port of `videolan/vlc` `lib/media.c` (LibVLC media descriptor management).
//!
//! Upstream provenance: `videolan/vlc` `lib/media.c`
//! Copyright (C) 2007 VLC authors and VideoLAN
//! Authors: Pierre d'Herbemont <pdherbemont@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`) / GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`), as published by the Free Software Foundation.

use std::any::Any;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Special URI used for empty node media items (`INPUT_ITEM_URI_NOP`).
pub const INPUT_ITEM_URI_NOP: &str = "vlc://nop";

/// Option flags matching `libvlc_media_option_*` / `VLC_INPUT_OPTION_*`.
pub const LIBVLC_MEDIA_OPTION_TRUSTED: u32 = 0x2;
pub const LIBVLC_MEDIA_OPTION_UNIQUE: u32 = 0x100;
pub const VLC_INPUT_OPTION_TRUSTED: u32 = LIBVLC_MEDIA_OPTION_TRUSTED;
pub const VLC_INPUT_OPTION_UNIQUE: u32 = LIBVLC_MEDIA_OPTION_UNIQUE;

/// Filestat keys for `libvlc_media_get_filestat`.
pub const LIBVLC_MEDIA_FILESTAT_MTIME: u32 = 0;
pub const LIBVLC_MEDIA_FILESTAT_SIZE: u32 = 1;

/// LibVLC time representation (microseconds in LibVLC 4.0 `libvlc_time_t`).
pub type LibvlcTime = i64;

/// Convert a core `VlcTick` into `LibvlcTime` (`libvlc_time_from_vlc_tick`).
pub const fn libvlc_time_from_vlc_tick(time: VlcTick) -> LibvlcTime {
    time / (CLOCK_FREQ / 1_000_000)
}

/// Convert `LibvlcTime` into a core `VlcTick` (`vlc_tick_from_libvlc_time`).
pub const fn vlc_tick_from_libvlc_time(time: LibvlcTime) -> VlcTick {
    time.saturating_mul(CLOCK_FREQ / 1_000_000)
}

/// LibVLC metadata keys (`libvlc_meta_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(usize)]
pub enum LibvlcMeta {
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
    Publisher = 13,
    EncodedBy = 14,
    ArtworkUrl = 15,
    TrackId = 16,
    TrackTotal = 17,
    Director = 18,
    Season = 19,
    Episode = 20,
    ShowName = 21,
    Actors = 22,
    AlbumArtist = 23,
    DiscNumber = 24,
    DiscTotal = 25,
    Compilation = 26,
}

/// Core VLC metadata type (`vlc_meta_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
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
    Publisher = 13,
    EncodedBy = 14,
    ArtworkUrl = 15,
    TrackId = 16,
    TrackTotal = 17,
    Director = 18,
    Season = 19,
    Episode = 20,
    ShowName = 21,
    Actors = 22,
    AlbumArtist = 23,
    DiscNumber = 24,
    DiscTotal = 25,
    Compilation = 26,
}

impl VlcMetaType {
    /// Canonical string key used in `crate::prelude::VlcMeta`.
    pub const fn as_key(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Artist => "artist",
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
            Self::AlbumArtist => "album_artist",
            Self::DiscNumber => "disc_number",
            Self::DiscTotal => "disc_total",
            Self::Compilation => "compilation",
        }
    }
}

/// Static mapping table mirroring `libvlc_to_vlc_meta[]` in `lib/media.c`.
pub const LIBVLC_TO_VLC_META: [VlcMetaType; 27] = [
    VlcMetaType::Title,
    VlcMetaType::Artist,
    VlcMetaType::Genre,
    VlcMetaType::Copyright,
    VlcMetaType::Album,
    VlcMetaType::TrackNumber,
    VlcMetaType::Description,
    VlcMetaType::Rating,
    VlcMetaType::Date,
    VlcMetaType::Setting,
    VlcMetaType::Url,
    VlcMetaType::Language,
    VlcMetaType::NowPlaying,
    VlcMetaType::Publisher,
    VlcMetaType::EncodedBy,
    VlcMetaType::ArtworkUrl,
    VlcMetaType::TrackId,
    VlcMetaType::TrackTotal,
    VlcMetaType::Director,
    VlcMetaType::Season,
    VlcMetaType::Episode,
    VlcMetaType::ShowName,
    VlcMetaType::Actors,
    VlcMetaType::AlbumArtist,
    VlcMetaType::DiscNumber,
    VlcMetaType::DiscTotal,
    VlcMetaType::Compilation,
];

impl LibvlcMeta {
    pub const fn to_vlc_meta(self) -> VlcMetaType {
        LIBVLC_TO_VLC_META[self as usize]
    }
}

/// Video orientation (`libvlc_video_orient_t` / `video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum LibvlcVideoOrient {
    TopLeft = 0,
    TopRight = 1,
    BottomLeft = 2,
    BottomRight = 3,
    LeftTop = 4,
    LeftBottom = 5,
    RightTop = 6,
    RightBottom = 7,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum VideoOrientation {
    TopLeft = 0,
    TopRight = 1,
    BottomLeft = 2,
    BottomRight = 3,
    LeftTop = 4,
    LeftBottom = 5,
    RightTop = 6,
    RightBottom = 7,
}

/// Video projection (`libvlc_video_projection_t` / `video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum LibvlcVideoProjection {
    Rectangular = 0,
    Equirectangular = 1,
    CubemapLayoutStandard = 0x100,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum VideoProjectionMode {
    Rectangular = 0,
    Equirectangular = 1,
    CubemapLayoutStandard = 0x100,
}

/// Video multiview mode (`libvlc_video_multiview_t` / `video_multiview_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum LibvlcVideoMultiview {
    Mode2D = 0,
    StereoSbs = 1,
    StereoTb = 2,
    StereoRow = 3,
    StereoCol = 4,
    StereoFrame = 5,
    StereoCheckerboard = 6,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum VideoMultiviewMode {
    Mode2D = 0,
    StereoSbs = 1,
    StereoTb = 2,
    StereoRow = 3,
    StereoCol = 4,
    StereoFrame = 5,
    StereoCheckerboard = 6,
}

// Compile-time enum value parity checks matching the `static_assert`s in `lib/media.c`.
const _: () = {
    assert!(VideoOrientation::TopLeft as i32 == LibvlcVideoOrient::TopLeft as i32);
    assert!(VideoOrientation::TopRight as i32 == LibvlcVideoOrient::TopRight as i32);
    assert!(VideoOrientation::BottomLeft as i32 == LibvlcVideoOrient::BottomLeft as i32);
    assert!(VideoOrientation::BottomRight as i32 == LibvlcVideoOrient::BottomRight as i32);
    assert!(VideoOrientation::LeftTop as i32 == LibvlcVideoOrient::LeftTop as i32);
    assert!(VideoOrientation::LeftBottom as i32 == LibvlcVideoOrient::LeftBottom as i32);
    assert!(VideoOrientation::RightTop as i32 == LibvlcVideoOrient::RightTop as i32);
    assert!(VideoOrientation::RightBottom as i32 == LibvlcVideoOrient::RightBottom as i32);

    assert!(VideoProjectionMode::Rectangular as i32 == LibvlcVideoProjection::Rectangular as i32);
    assert!(
        VideoProjectionMode::Equirectangular as i32
            == LibvlcVideoProjection::Equirectangular as i32
    );
    assert!(
        VideoProjectionMode::CubemapLayoutStandard as i32
            == LibvlcVideoProjection::CubemapLayoutStandard as i32
    );

    assert!(VideoMultiviewMode::Mode2D as i32 == LibvlcVideoMultiview::Mode2D as i32);
    assert!(VideoMultiviewMode::StereoSbs as i32 == LibvlcVideoMultiview::StereoSbs as i32);
    assert!(VideoMultiviewMode::StereoTb as i32 == LibvlcVideoMultiview::StereoTb as i32);
    assert!(VideoMultiviewMode::StereoRow as i32 == LibvlcVideoMultiview::StereoRow as i32);
    assert!(VideoMultiviewMode::StereoCol as i32 == LibvlcVideoMultiview::StereoCol as i32);
    assert!(VideoMultiviewMode::StereoFrame as i32 == LibvlcVideoMultiview::StereoFrame as i32);
    assert!(
        VideoMultiviewMode::StereoCheckerboard as i32
            == LibvlcVideoMultiview::StereoCheckerboard as i32
    );
};

/// Media or media player playback state (`libvlc_state_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum LibvlcState {
    #[default]
    NothingSpecial = 0,
    Opening = 1,
    Playing = 2,
    Paused = 3,
    Stopped = 4,
    Stopping = 5,
    Error = 6,
}

/// Internal parse status (`libvlc_media_parsed_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum LibvlcMediaParsedStatus {
    #[default]
    None = 0,
    Done = 1,
}

/// Media type exposed by `libvlc_media_get_type` (`libvlc_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum LibvlcMediaType {
    #[default]
    Unknown = 0,
    File = 1,
    Directory = 2,
    Disc = 3,
    Stream = 4,
    Playlist = 5,
}

/// Internal input item type (`enum input_item_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemType {
    #[default]
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Stream,
    Playlist,
    Node,
}

/// Track category (`libvlc_track_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum LibvlcTrackType {
    #[default]
    Unknown = -1,
    Audio = 0,
    Video = 1,
    Text = 2,
}

/// Map `libvlc_track_type_t` to `es_format_category_e` (`libvlc_track_type_to_escat`).
pub const fn libvlc_track_type_to_escat(track_type: LibvlcTrackType) -> EsCategory {
    match track_type {
        LibvlcTrackType::Audio => EsCategory::Audio,
        LibvlcTrackType::Video => EsCategory::Video,
        LibvlcTrackType::Text => EsCategory::Spu,
        LibvlcTrackType::Unknown => EsCategory::Unknown,
    }
}

/// Media slave type (`libvlc_media_slave_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum LibvlcMediaSlaveType {
    Subtitle = 0,
    Generic = 1,
}

impl LibvlcMediaSlaveType {
    /// Alias matching `libvlc_media_slave_type_audio = libvlc_media_slave_type_generic`.
    pub const AUDIO: Self = Self::Generic;
}

/// Internal input slave type (`enum slave_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SlaveType {
    Spu,
    Generic,
}

/// Internal input slave priority (`enum slave_priority`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u32)]
pub enum SlavePriority {
    MatchNone = 0,
    MatchRight = 1,
    MatchLeft = 2,
    MatchAll = 3,
    User = 4,
}

/// External slave descriptor (`libvlc_media_slave_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibvlcMediaSlave {
    pub uri: String,
    pub slave_type: LibvlcMediaSlaveType,
    pub priority: u32,
}

/// Internal slave record (`input_item_slave_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItemSlave {
    pub uri: String,
    pub slave_type: SlaveType,
    pub priority: SlavePriority,
}

/// Media statistics (`libvlc_media_stats_t` / `input_stats_t`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LibvlcMediaStats {
    pub read_bytes: u64,
    pub input_bitrate: f32,
    pub demux_read_bytes: u64,
    pub demux_bitrate: f32,
    pub demux_corrupted: u64,
    pub demux_discontinuity: u64,
    pub decoded_video: u64,
    pub decoded_audio: u64,
    pub displayed_pictures: u64,
    pub late_pictures: u64,
    pub lost_pictures: u64,
    pub played_abuffers: u64,
    pub lost_abuffers: u64,
}

/// Track descriptor stored in a `LibvlcMediaTracklist`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibvlcMediaTrack {
    pub id: String,
    pub track_type: LibvlcTrackType,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub profile: i32,
    pub level: i32,
    pub bitrate: u32,
    pub language: Option<String>,
    pub description: Option<String>,
}

/// Track list returned by `libvlc_media_get_tracklist` (`libvlc_media_tracklist_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LibvlcMediaTracklist {
    pub tracks: Vec<LibvlcMediaTrack>,
}

impl LibvlcMediaTracklist {
    pub fn count(&self) -> usize {
        self.tracks.len()
    }

    pub fn at(&self, index: usize) -> Option<&LibvlcMediaTrack> {
        self.tracks.get(index)
    }
}

/// Custom bitstream callbacks for `libvlc_media_new_callbacks` (`struct libvlc_media_open_cbs`).
#[derive(Clone)]
pub struct LibvlcMediaOpenCbs {
    pub version: u32,
    pub open: Option<Arc<dyn Fn(&mut Option<Box<dyn Any + Send + Sync>>, &mut u64) -> i32 + Send + Sync>>,
    pub read: Arc<dyn Fn(&mut [u8]) -> isize + Send + Sync>,
    pub seek: Option<Arc<dyn Fn(u64) -> i32 + Send + Sync>>,
    pub close: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl std::fmt::Debug for LibvlcMediaOpenCbs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LibvlcMediaOpenCbs")
            .field("version", &self.version)
            .field("has_open", &self.open.is_some())
            .field("has_seek", &self.seek.is_some())
            .field("has_close", &self.close.is_some())
            .finish()
    }
}

/// Subitems container mirroring `libvlc_media_list_t`.
#[derive(Debug, Default)]
pub struct LibvlcMediaList {
    pub read_only: bool,
    pub items: Vec<LibvlcMedia>,
}

impl LibvlcMediaList {
    pub fn new() -> Self {
        Self {
            read_only: false,
            items: Vec::new(),
        }
    }

    pub fn count(&self) -> usize {
        self.items.len()
    }

    pub fn item_at(&self, index: usize) -> Option<LibvlcMedia> {
        self.items.get(index).cloned()
    }

    pub(crate) fn internal_clear(&mut self) {
        self.items.clear();
    }

    pub(crate) fn internal_add_media(&mut self, media: LibvlcMedia) {
        self.items.push(media);
    }
}

/// Shared input item backing a `LibvlcMedia` (`input_item_t`).
#[derive(Debug)]
pub struct InputItem {
    has_libvlc_owner: AtomicBool,
    state: Mutex<InputItemState>,
}

#[derive(Debug, Clone)]
struct InputItemState {
    uri: String,
    name: Option<String>,
    item_type: InputItemType,
    duration: VlcTick,
    preparsed: bool,
    meta: VlcMeta,
    meta_extra: HashMap<String, String>,
    saved_meta_snapshot: Option<(VlcMeta, HashMap<String, String>)>,
    info: HashMap<String, HashMap<String, String>>,
    options: Vec<(String, u32)>,
    opaques: HashMap<String, Arc<dyn Any + Send + Sync>>,
    stats: Option<LibvlcMediaStats>,
    slaves: Vec<InputItemSlave>,
    tracks: Vec<LibvlcMediaTrack>,
}

impl InputItem {
    pub fn new(uri: impl Into<String>, name: Option<&str>) -> Self {
        let uri_str = uri.into();
        let item_type = infer_item_type_from_uri(&uri_str);
        Self {
            has_libvlc_owner: AtomicBool::new(false),
            state: Mutex::new(InputItemState {
                uri: uri_str,
                name: name.map(ToOwned::to_owned),
                item_type,
                duration: VLC_TICK_INVALID,
                preparsed: false,
                meta: VlcMeta::new(),
                meta_extra: HashMap::new(),
                saved_meta_snapshot: None,
                info: HashMap::new(),
                options: Vec::new(),
                opaques: HashMap::new(),
                stats: None,
                slaves: Vec::new(),
                tracks: Vec::new(),
            }),
        }
    }

    pub fn set_type(&self, item_type: InputItemType) {
        let mut g = self.state.lock().expect("input_item lock poisoned");
        g.item_type = item_type;
    }

    pub fn set_duration(&self, duration: VlcTick) {
        let mut g = self.state.lock().expect("input_item lock poisoned");
        g.duration = duration;
    }

    pub fn set_preparsed(&self, preparsed: bool) {
        let mut g = self.state.lock().expect("input_item lock poisoned");
        g.preparsed = preparsed;
    }

    pub fn set_stats(&self, stats: Option<LibvlcMediaStats>) {
        let mut g = self.state.lock().expect("input_item lock poisoned");
        g.stats = stats;
    }

    pub fn add_info(&self, category: &str, name: &str, value: &str) {
        let mut g = self.state.lock().expect("input_item lock poisoned");
        g.info
            .entry(category.to_owned())
            .or_default()
            .insert(name.to_owned(), value.to_owned());
    }

    pub fn add_track(&self, track: LibvlcMediaTrack) {
        let mut g = self.state.lock().expect("input_item lock poisoned");
        g.tracks.push(track);
    }

    pub fn add_opaque<T: Any + Send + Sync>(&self, key: &str, val: T) {
        let mut g = self.state.lock().expect("input_item lock poisoned");
        g.opaques.insert(key.to_owned(), Arc::new(val));
    }

    pub fn get_opaque<T: Any + Send + Sync>(&self, key: &str) -> Option<Arc<T>> {
        let g = self.state.lock().expect("input_item lock poisoned");
        g.opaques.get(key).and_then(|v| Arc::clone(v).downcast::<T>().ok())
    }

    pub fn options(&self) -> Vec<(String, u32)> {
        let g = self.state.lock().expect("input_item lock poisoned");
        g.options.clone()
    }

    pub fn duplicate_item(&self) -> Arc<Self> {
        let g = self.state.lock().expect("input_item lock poisoned");
        Arc::new(Self {
            has_libvlc_owner: AtomicBool::new(false),
            state: Mutex::new(g.clone()),
        })
    }
}

fn infer_item_type_from_uri(uri: &str) -> InputItemType {
    if uri == INPUT_ITEM_URI_NOP {
        InputItemType::Node
    } else if uri.starts_with("file://") || uri.starts_with("fd://") {
        InputItemType::File
    } else if uri.starts_with("http://")
        || uri.starts_with("https://")
        || uri.starts_with("rtsp://")
        || uri.starts_with("rtp://")
        || uri.starts_with("udp://")
        || uri.starts_with("imem://")
    {
        InputItemType::Stream
    } else {
        InputItemType::Unknown
    }
}

/// Tree node passed to `libvlc_media_add_subtree` (`input_item_node_t`).
#[derive(Debug, Clone)]
pub struct InputItemNode {
    pub item: Arc<InputItem>,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    pub fn new(item: Arc<InputItem>) -> Self {
        Self {
            item,
            children: Vec::new(),
        }
    }

    pub fn push_child(&mut self, child: InputItemNode) {
        self.children.push(child);
    }
}

/// Minimal `libvlc_instance_t` representation for `libvlc_media_save_meta`.
#[derive(Debug, Default)]
pub struct LibvlcInstance {
    pub name: String,
}

impl LibvlcInstance {
    pub fn new() -> Self {
        Self {
            name: "libvlc".to_owned(),
        }
    }
}

#[derive(Debug)]
struct LibvlcMediaInner {
    input_item: Arc<InputItem>,
    subitems: Arc<Mutex<LibvlcMediaList>>,
    user_data: Mutex<Option<Arc<dyn Any + Send + Sync>>>,
    parsed_status: AtomicU8,
    req: Mutex<Option<u64>>,
}

/// LibVLC media descriptor (`libvlc_media_t`).
#[derive(Debug, Clone)]
pub struct LibvlcMedia {
    inner: Arc<LibvlcMediaInner>,
}

impl LibvlcMedia {
    pub fn input_item(&self) -> &Arc<InputItem> {
        &self.inner.input_item
    }

    pub fn set_parsed_status(&self, status: LibvlcMediaParsedStatus) {
        self.inner
            .parsed_status
            .store(status as u8, Ordering::Release);
    }

    pub fn parsed_status(&self) -> LibvlcMediaParsedStatus {
        match self.inner.parsed_status.load(Ordering::Acquire) {
            1 => LibvlcMediaParsedStatus::Done,
            _ => LibvlcMediaParsedStatus::None,
        }
    }

    pub fn set_preparser_req(&self, req_id: Option<u64>) {
        let mut g = self.inner.req.lock().expect("req lock poisoned");
        *g = req_id;
    }

    pub fn preparser_req(&self) -> Option<u64> {
        *self.inner.req.lock().expect("req lock poisoned")
    }
}

/// Convert a local filesystem path into a `file://` URI (`vlc_path2uri`).
pub fn vlc_path2uri(path: &str, scheme: Option<&str>) -> VlcResult<String> {
    if path.is_empty() {
        return Err(VlcError::InvalidArg("empty path".to_owned()));
    }
    let scheme = scheme.unwrap_or("file");
    let mut out = String::from(scheme);
    out.push_str("://");

    let bytes = path.as_bytes();
    // Handle Windows drive letter paths like `C:\foo\bar` or `C:/foo/bar` -> `file:///C:/foo/bar`
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        out.push('/');
        percent_encode_path_component(path, &mut out, true);
    } else if path.starts_with("\\\\") || path.starts_with("//") {
        // UNC path `\\server\share\file` -> `file://server/share/file`
        let trimmed = path.trim_start_matches(['\\', '/']);
        percent_encode_path_component(trimmed, &mut out, true);
    } else if path.starts_with('/') {
        // POSIX absolute path `/a/b` -> `file:///a/b`
        percent_encode_path_component(path, &mut out, false);
    } else {
        // Relative path: normalize separators and encode
        out.push('/');
        percent_encode_path_component(path, &mut out, true);
    }

    Ok(out)
}

fn percent_encode_path_component(path: &str, out: &mut String, convert_backslash: bool) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for &b in path.as_bytes() {
        let ch = if convert_backslash && b == b'\\' { b'/' } else { b };
        if ch.is_ascii_alphanumeric()
            || matches!(ch, b'/' | b'-' | b'_' | b'.' | b'~' | b':')
        {
            out.push(ch as char);
        } else {
            out.push('%');
            out.push(HEX[(ch >> 4) as usize] as char);
            out.push(HEX[(ch & 0x0F) as usize] as char);
        }
    }
}

fn input_item_add_subitem(md: &LibvlcMedia, item: Arc<InputItem>) -> VlcResult<LibvlcMedia> {
    let child = libvlc_media_new_from_input_item(item)?;
    let mut subitems = md.inner.subitems.lock().expect("subitems lock poisoned");
    subitems.internal_add_media(child.clone());
    Ok(child)
}

/// Port of `input_item_add_subnode` / `libvlc_media_add_subtree`.
pub fn libvlc_media_add_subtree(md: &LibvlcMedia, root: &InputItemNode) -> VlcResult<()> {
    {
        let mut subitems = md.inner.subitems.lock().expect("subitems lock poisoned");
        subitems.internal_clear();
    }

    // Depth-first traversal matching `vlc_list_append` + `vlc_list_last_entry_or_null` in `media.c`.
    let mut stack: Vec<(LibvlcMedia, &InputItemNode)> = Vec::new();
    stack.push((md.clone(), root));

    while let Some((node_media, node_item)) = stack.pop() {
        for child in &node_item.children {
            let md_child = input_item_add_subitem(&node_media, Arc::clone(&child.item))?;
            stack.push((md_child, child));
        }
    }

    Ok(())
}

/// Create a new media descriptor from an `InputItem` (`libvlc_media_new_from_input_item`).
pub fn libvlc_media_new_from_input_item(input_item: Arc<InputItem>) -> VlcResult<LibvlcMedia> {
    if input_item
        .has_libvlc_owner
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Err(VlcError::InvalidArg(
            "input_item is already wrapped by a libvlc_media_t".to_owned(),
        ));
    }

    let subitems = Arc::new(Mutex::new(LibvlcMediaList {
        read_only: true,
        items: Vec::new(),
    }));

    Ok(LibvlcMedia {
        inner: Arc::new(LibvlcMediaInner {
            input_item,
            subitems,
            user_data: Mutex::new(None),
            parsed_status: AtomicU8::new(LibvlcMediaParsedStatus::None as u8),
            req: Mutex::new(None),
        }),
    })
}

/// Create a media descriptor from a media resource location (`libvlc_media_new_location`).
pub fn libvlc_media_new_location(mrl: &str) -> VlcResult<LibvlcMedia> {
    let item = Arc::new(InputItem::new(mrl, None));
    libvlc_media_new_from_input_item(item)
}

/// Create a media descriptor for a filesystem path (`libvlc_media_new_path`).
pub fn libvlc_media_new_path(path: &str) -> VlcResult<LibvlcMedia> {
    let mrl = vlc_path2uri(path, None)?;
    libvlc_media_new_location(&mrl)
}

/// Create a media descriptor from an open file descriptor (`libvlc_media_new_fd`).
pub fn libvlc_media_new_fd(fd: i32) -> VlcResult<LibvlcMedia> {
    if fd < 0 {
        return Err(VlcError::InvalidArg("negative file descriptor".to_owned()));
    }
    let mrl = format!("fd://{fd}");
    libvlc_media_new_location(&mrl)
}

/// Create a media descriptor backed by custom bitstream callbacks (`libvlc_media_new_callbacks`).
pub fn libvlc_media_new_callbacks(
    cbs: LibvlcMediaOpenCbs,
    cbs_opaque: Option<Arc<dyn Any + Send + Sync>>,
) -> VlcResult<LibvlcMedia> {
    if cbs.version > 0 {
        return Err(VlcError::Unsupported(format!(
            "unsupported libvlc_media_open_cbs version {}",
            cbs.version
        )));
    }

    let md = libvlc_media_new_location("imem://")?;
    if let Some(opaque) = cbs_opaque {
        let mut g = md.inner.input_item.state.lock().expect("input_item lock poisoned");
        g.opaques.insert("imem-data".to_owned(), opaque);
    }
    md.inner.input_item.add_opaque("imem-cbs", cbs);
    Ok(md)
}

/// Create a media descriptor as an empty node with a given name (`libvlc_media_new_as_node`).
pub fn libvlc_media_new_as_node(name: &str) -> VlcResult<LibvlcMedia> {
    let item = Arc::new(InputItem::new(INPUT_ITEM_URI_NOP, Some(name)));
    item.set_type(InputItemType::Node);
    libvlc_media_new_from_input_item(item)
}

/// Add an option with default unique + trusted flags (`libvlc_media_add_option`).
pub fn libvlc_media_add_option(md: &LibvlcMedia, option: &str) {
    libvlc_media_add_option_flag(
        md,
        option,
        VLC_INPUT_OPTION_UNIQUE | VLC_INPUT_OPTION_TRUSTED,
    );
}

/// Add an option with explicit flags (`libvlc_media_add_option_flag`).
pub fn libvlc_media_add_option_flag(md: &LibvlcMedia, option: &str, flags: u32) {
    let mut g = md.inner.input_item.state.lock().expect("input_item lock poisoned");
    if (flags & VLC_INPUT_OPTION_UNIQUE) != 0 {
        let key = option.split('=').next().unwrap_or(option);
        g.options
            .retain(|(existing, _)| existing.split('=').next().unwrap_or(existing) != key);
    }
    g.options.push((option.to_owned(), flags));
}

/// Retain a reference to a media descriptor (`libvlc_media_retain`).
pub fn libvlc_media_retain(md: &LibvlcMedia) -> LibvlcMedia {
    md.clone()
}

/// Release a reference to a media descriptor (`libvlc_media_release`).
pub fn libvlc_media_release(md: LibvlcMedia) {
    drop(md);
}

/// Duplicate a media descriptor (`libvlc_media_duplicate`).
pub fn libvlc_media_duplicate(md_orig: &LibvlcMedia) -> VlcResult<LibvlcMedia> {
    let dup = md_orig.inner.input_item.duplicate_item();
    libvlc_media_new_from_input_item(dup)
}

/// Get the MRL of the media descriptor (`libvlc_media_get_mrl`).
pub fn libvlc_media_get_mrl(md: &LibvlcMedia) -> String {
    let g = md.inner.input_item.state.lock().expect("input_item lock poisoned");
    g.uri.clone()
}

/// Read metadata from the media descriptor (`libvlc_media_get_meta`).
///
/// Mirrors `input_item_GetNowPlayingFb` for `NowPlaying` and
/// `input_item_GetTitleFbName` for `Title`.
pub fn libvlc_media_get_meta(md: &LibvlcMedia, meta: LibvlcMeta) -> Option<String> {
    let g = md.inner.input_item.state.lock().expect("input_item lock poisoned");
    match meta {
        LibvlcMeta::NowPlaying => g
            .meta
            .get(VlcMetaType::NowPlaying.as_key())
            .or_else(|| g.meta.get(VlcMetaType::Title.as_key()))
            .map(ToOwned::to_owned)
            .or_else(|| g.name.clone()),
        LibvlcMeta::Title => g
            .meta
            .get(VlcMetaType::Title.as_key())
            .map(ToOwned::to_owned)
            .or_else(|| g.name.clone())
            .or_else(|| {
                g.uri
                    .rsplit('/')
                    .next()
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned)
            }),
        other => g
            .meta
            .get(other.to_vlc_meta().as_key())
            .map(ToOwned::to_owned),
    }
}

/// Set metadata on the media descriptor (`libvlc_media_set_meta`).
pub fn libvlc_media_set_meta(md: &LibvlcMedia, meta: LibvlcMeta, value: Option<&str>) {
    let mut g = md.inner.input_item.state.lock().expect("input_item lock poisoned");
    let key = meta.to_vlc_meta().as_key();
    match value {
        Some(v) => g.meta.set(key, v),
        None => {
            g.meta.fields.remove(key);
        }
    }
}

/// Read extra metadata (`libvlc_media_get_meta_extra`).
pub fn libvlc_media_get_meta_extra(md: &LibvlcMedia, name: &str) -> Option<String> {
    let g = md.inner.input_item.state.lock().expect("input_item lock poisoned");
    g.meta_extra.get(name).cloned()
}

/// Set or remove extra metadata (`libvlc_media_set_meta_extra`).
pub fn libvlc_media_set_meta_extra(md: &LibvlcMedia, name: &str, value: Option<&str>) {
    let mut g = md.inner.input_item.state.lock().expect("input_item lock poisoned");
    match value {
        Some(v) => {
            g.meta_extra.insert(name.to_owned(), v.to_owned());
        }
        None => {
            g.meta_extra.remove(name);
        }
    }
}

/// Read all extra metadata key names (`libvlc_media_get_meta_extra_names`).
pub fn libvlc_media_get_meta_extra_names(md: &LibvlcMedia) -> Vec<String> {
    let g = md.inner.input_item.state.lock().expect("input_item lock poisoned");
    let mut names: Vec<String> = g.meta_extra.keys().cloned().collect();
    names.sort();
    names
}

/// Release extra metadata names list (`libvlc_media_meta_extra_names_release`).
pub fn libvlc_media_meta_extra_names_release(mut names: Vec<String>) {
    names.clear();
}

/// Save previously set metadata (`libvlc_media_save_meta`).
pub fn libvlc_media_save_meta(_inst: &LibvlcInstance, md: &LibvlcMedia) -> bool {
    let mut g = md.inner.input_item.state.lock().expect("input_item lock poisoned");
    g.saved_meta_snapshot = Some((g.meta.clone(), g.meta_extra.clone()));
    true
}

/// Get subitems list (`libvlc_media_subitems`).
pub fn libvlc_media_subitems(md: &LibvlcMedia) -> Arc<Mutex<LibvlcMediaList>> {
    Arc::clone(&md.inner.subitems)
}

/// Read playback statistics (`libvlc_media_get_stats`).
pub fn libvlc_media_get_stats(md: &LibvlcMedia) -> Option<LibvlcMediaStats> {
    let g = md.inner.input_item.state.lock().expect("input_item lock poisoned");
    g.stats
}

/// Get media duration in LibVLC time units, or `-1` if unknown (`libvlc_media_get_duration`).
pub fn libvlc_media_get_duration(md: &LibvlcMedia) -> LibvlcTime {
    let g = md.inner.input_item.state.lock().expect("input_item lock poisoned");
    if g.duration == 0 && !g.preparsed {
        return -1;
    }
    libvlc_time_from_vlc_tick(g.duration)
}

/// Read `.stat` info field (`mtime` or `size`) (`libvlc_media_get_filestat`).
///
/// Returns `Ok(Some(value))` when found (C return `1`), `Ok(None)` when absent
/// (C return `0`), or `Err` on unknown stat type or malformed integer (C return `-1`).
pub fn libvlc_media_get_filestat(md: &LibvlcMedia, stat_type: u32) -> VlcResult<Option<u64>> {
    let name = match stat_type {
        LIBVLC_MEDIA_FILESTAT_MTIME => "mtime",
        LIBVLC_MEDIA_FILESTAT_SIZE => "size",
        _ => {
            return Err(VlcError::InvalidArg(format!(
                "unknown libvlc_media_stat {stat_type}"
            )));
        }
    };

    let g = md.inner.input_item.state.lock().expect("input_item lock poisoned");
    let Some(val_str) = g.info.get(".stat").and_then(|m| m.get(name)) else {
        return Ok(None);
    };

    if val_str.is_empty() || !val_str.bytes().all(|b| b.is_ascii_digit()) {
        return Err(VlcError::InvalidArg(format!(
            "invalid integer in .stat/{name}: {val_str}"
        )));
    }

    let parsed = val_str.parse::<u64>().map_err(|e| {
        VlcError::InvalidArg(format!("failed to parse .stat/{name}: {e}"))
    })?;
    Ok(Some(parsed))
}

/// Return whether the media has finished parsing (`libvlc_media_is_parsed`).
pub fn libvlc_media_is_parsed(md: &LibvlcMedia) -> bool {
    md.inner.parsed_status.load(Ordering::Acquire) == LibvlcMediaParsedStatus::Done as u8
}

/// Set opaque user data (`libvlc_media_set_user_data`).
pub fn libvlc_media_set_user_data(
    md: &LibvlcMedia,
    user_data: Option<Arc<dyn Any + Send + Sync>>,
) {
    let mut g = md.inner.user_data.lock().expect("user_data lock poisoned");
    *g = user_data;
}

/// Get opaque user data (`libvlc_media_get_user_data`).
pub fn libvlc_media_get_user_data(md: &LibvlcMedia) -> Option<Arc<dyn Any + Send + Sync>> {
    let g = md.inner.user_data.lock().expect("user_data lock poisoned");
    g.clone()
}

/// Get track list filtered by track type (`libvlc_media_get_tracklist`).
pub fn libvlc_media_get_tracklist(
    md: &LibvlcMedia,
    track_type: LibvlcTrackType,
) -> LibvlcMediaTracklist {
    let g = md.inner.input_item.state.lock().expect("input_item lock poisoned");
    let tracks = g
        .tracks
        .iter()
        .filter(|t| t.track_type == track_type)
        .cloned()
        .collect();
    LibvlcMediaTracklist { tracks }
}

/// Get human-readable codec description (`libvlc_media_get_codec_description`).
pub fn libvlc_media_get_codec_description(
    track_type: LibvlcTrackType,
    codec: VlcFourcc,
) -> &'static str {
    let cat = libvlc_track_type_to_escat(track_type);
    let bytes = codec.to_bytes();
    match (cat, &bytes) {
        (EsCategory::Video, b"h264" | b"H264" | b"avc1" | b"AVC1" | b"x264") => {
            "H264 - MPEG-4 AVC (part 10)"
        }
        (EsCategory::Video, b"hevc" | b"HEVC" | b"h265" | b"H265" | b"hev1" | b"hvc1") => {
            "MPEG-H Part2/HEVC (H.265)"
        }
        (EsCategory::Video, b"VP80") => "Google/On2's VP8 Video",
        (EsCategory::Video, b"VP90") => "Google/On2's VP9 Video",
        (EsCategory::Video, b"av01" | b"AV01") => "AOMedia's AV1 Video",
        (EsCategory::Video, b"mp4v" | b"MP4V" | b"XVID" | b"DIVX") => "MPEG-4 Video",
        (EsCategory::Video, b"mpgv" | b"mp2v" | b"mp1v") => "MPEG-1/2 Video",
        (EsCategory::Audio, b"mp4a" | b"MP4A" | b"aac ") => "MPEG AAC Audio",
        (EsCategory::Audio, b"mpga" | b"mp3 " | b"MP3 ") => "MPEG Audio layer 1/2/3",
        (EsCategory::Audio, b"Opus") => "Opus Audio",
        (EsCategory::Audio, b"vorb") => "Vorbis Audio",
        (EsCategory::Audio, b"flac" | b"fLaC") => "FLAC (Free Lossless Audio Codec)",
        (EsCategory::Audio, b"a52 " | b"ac-3") => "A/52 B Audio (aka AC3)",
        (EsCategory::Audio, b"eac3" | b"ec-3") => "A/52 E-AC3 Audio",
        (EsCategory::Audio, b"dts ") => "DTS Audio",
        (EsCategory::Audio, b"s16l" | b"s24l" | b"s32l" | b"f32l") => "PCM Linear Audio",
        (EsCategory::Spu, b"subt" | b"srt ") => "Plain text subtitles",
        (EsCategory::Spu, b"ssa " | b"ass ") => "SubStation Alpha subtitles",
        (EsCategory::Spu, b"wvtt") => "WebVTT subtitles",
        (EsCategory::Spu, b"spu ") => "DVD Subtitles",
        _ => "",
    }
}

/// Get the media type of a media descriptor (`libvlc_media_get_type`).
pub fn libvlc_media_get_type(md: &LibvlcMedia) -> LibvlcMediaType {
    let g = md.inner.input_item.state.lock().expect("input_item lock poisoned");
    match g.item_type {
        InputItemType::File => LibvlcMediaType::File,
        InputItemType::Node | InputItemType::Directory => LibvlcMediaType::Directory,
        InputItemType::Disc => LibvlcMediaType::Disc,
        InputItemType::Stream => LibvlcMediaType::Stream,
        InputItemType::Playlist => LibvlcMediaType::Playlist,
        InputItemType::Unknown | InputItemType::Card => LibvlcMediaType::Unknown,
    }
}

/// Add a slave (external subtitle or audio track) (`libvlc_media_slaves_add`).
pub fn libvlc_media_slaves_add(
    md: &LibvlcMedia,
    slave_type: LibvlcMediaSlaveType,
    priority: u32,
    uri: &str,
) -> VlcResult<()> {
    let input_slave_type = match slave_type {
        LibvlcMediaSlaveType::Subtitle => SlaveType::Spu,
        LibvlcMediaSlaveType::Generic => SlaveType::Generic,
    };

    let input_slave_priority = match priority {
        0 => SlavePriority::MatchNone,
        1 => SlavePriority::MatchRight,
        2 => SlavePriority::MatchLeft,
        3 => SlavePriority::MatchAll,
        _ => SlavePriority::User,
    };

    let mut g = md.inner.input_item.state.lock().expect("input_item lock poisoned");
    g.slaves.push(InputItemSlave {
        uri: uri.to_owned(),
        slave_type: input_slave_type,
        priority: input_slave_priority,
    });
    Ok(())
}

/// Clear all slaves attached to the media descriptor (`libvlc_media_slaves_clear`).
pub fn libvlc_media_slaves_clear(md: &LibvlcMedia) {
    let mut g = md.inner.input_item.state.lock().expect("input_item lock poisoned");
    g.slaves.clear();
}

/// Retrieve all slaves attached to the media descriptor (`libvlc_media_slaves_get`).
pub fn libvlc_media_slaves_get(md: &LibvlcMedia) -> Vec<LibvlcMediaSlave> {
    let g = md.inner.input_item.state.lock().expect("input_item lock poisoned");
    g.slaves
        .iter()
        .map(|s| {
            let slave_type = match s.slave_type {
                SlaveType::Spu => LibvlcMediaSlaveType::Subtitle,
                SlaveType::Generic => LibvlcMediaSlaveType::Generic,
            };
            let priority = match s.priority {
                SlavePriority::MatchNone => 0,
                SlavePriority::MatchRight => 1,
                SlavePriority::MatchLeft => 2,
                SlavePriority::MatchAll => 3,
                SlavePriority::User => 4,
            };
            LibvlcMediaSlave {
                uri: s.uri.clone(),
                slave_type,
                priority,
            }
        })
        .collect()
}

/// Release a media descriptor's slave list (`libvlc_media_slaves_release`).
pub fn libvlc_media_slaves_release(mut slaves: Vec<LibvlcMediaSlave>) {
    slaves.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meta_options_and_duplicate_isolation() {
        let md = libvlc_media_new_location("https://example.com/video.mkv").unwrap();
        assert_eq!(libvlc_media_get_mrl(&md), "https://example.com/video.mkv");
        assert_eq!(libvlc_media_get_type(&md), LibvlcMediaType::Stream);

        libvlc_media_set_meta(&md, LibvlcMeta::Title, Some("Sample Title"));
        assert_eq!(
            libvlc_media_get_meta(&md, LibvlcMeta::Title).as_deref(),
            Some("Sample Title")
        );
        assert_eq!(
            libvlc_media_get_meta(&md, LibvlcMeta::NowPlaying).as_deref(),
            Some("Sample Title")
        );

        libvlc_media_set_meta_extra(&md, "custom_tag", Some("alpha"));
        assert_eq!(
            libvlc_media_get_meta_extra(&md, "custom_tag").as_deref(),
            Some("alpha")
        );
        assert_eq!(libvlc_media_get_meta_extra_names(&md), vec!["custom_tag"]);

        libvlc_media_add_option(&md, ":network-caching=300");
        libvlc_media_add_option(&md, ":network-caching=600");
        assert_eq!(md.input_item().options().len(), 1);
        assert_eq!(md.input_item().options()[0].0, ":network-caching=600");

        let dup = libvlc_media_duplicate(&md).unwrap();
        libvlc_media_set_meta(&dup, LibvlcMeta::Title, Some("Duplicated"));
        assert_eq!(
            libvlc_media_get_meta(&md, LibvlcMeta::Title).as_deref(),
            Some("Sample Title")
        );
        assert_eq!(
            libvlc_media_get_meta(&dup, LibvlcMeta::Title).as_deref(),
            Some("Duplicated")
        );
    }

    #[test]
    fn subtree_dfs_and_subitems_population() {
        let root_media = libvlc_media_new_as_node("PlaylistRoot").unwrap();
        assert_eq!(libvlc_media_get_type(&root_media), LibvlcMediaType::Directory);

        let child_a = Arc::new(InputItem::new("file:///a.mp4", Some("A")));
        let child_b = Arc::new(InputItem::new("file:///b.mp4", Some("B")));
        let grandchild_b1 = Arc::new(InputItem::new("file:///b1.mp4", Some("B1")));

        let mut node_b = InputItemNode::new(Arc::clone(&child_b));
        node_b.push_child(InputItemNode::new(grandchild_b1));

        let mut root_node = InputItemNode::new(Arc::clone(root_media.input_item()));
        root_node.push_child(InputItemNode::new(child_a));
        root_node.push_child(node_b);

        libvlc_media_add_subtree(&root_media, &root_node).unwrap();

        let subitems = libvlc_media_subitems(&root_media);
        let guard = subitems.lock().unwrap();
        assert!(guard.read_only);
        assert_eq!(guard.count(), 2);
        assert_eq!(
            libvlc_media_get_mrl(&guard.item_at(0).unwrap()),
            "file:///a.mp4"
        );
        let b_media = guard.item_at(1).unwrap();
        assert_eq!(libvlc_media_get_mrl(&b_media), "file:///b.mp4");
        let b_sub = libvlc_media_subitems(&b_media);
        let b_guard = b_sub.lock().unwrap();
        assert_eq!(b_guard.count(), 1);
        assert_eq!(
            libvlc_media_get_mrl(&b_guard.item_at(0).unwrap()),
            "file:///b1.mp4"
        );
    }

    #[test]
    fn slaves_duration_filestat_and_parsed_status() {
        let md = libvlc_media_new_path("/tmp/my movie.mkv").unwrap();
        assert_eq!(libvlc_media_get_mrl(&md), "file:///tmp/my%20movie.mkv");
        assert!(!libvlc_media_is_parsed(&md));
        assert_eq!(libvlc_media_get_duration(&md), -1);

        md.input_item().set_duration(vlc_tick_from_ms(1250));
        md.input_item().set_preparsed(true);
        md.set_parsed_status(LibvlcMediaParsedStatus::Done);
        assert!(libvlc_media_is_parsed(&md));
        assert_eq!(libvlc_media_get_duration(&md), 1_250_000);

        md.input_item().add_info(".stat", "size", "4096");
        md.input_item().add_info(".stat", "mtime", "bad");
        assert_eq!(
            libvlc_media_get_filestat(&md, LIBVLC_MEDIA_FILESTAT_SIZE).unwrap(),
            Some(4096)
        );
        assert!(libvlc_media_get_filestat(&md, LIBVLC_MEDIA_FILESTAT_MTIME).is_err());
        assert!(libvlc_media_get_filestat(&md, 99).is_err());

        libvlc_media_slaves_add(
            &md,
            LibvlcMediaSlaveType::Subtitle,
            99,
            "file:///tmp/my%20movie.srt",
        )
        .unwrap();
        libvlc_media_slaves_add(
            &md,
            LibvlcMediaSlaveType::AUDIO,
            2,
            "file:///tmp/alt.ac3",
        )
        .unwrap();
        let slaves = libvlc_media_slaves_get(&md);
        assert_eq!(slaves.len(), 2);
        assert_eq!(slaves[0].slave_type, LibvlcMediaSlaveType::Subtitle);
        assert_eq!(slaves[0].priority, 4);
        assert_eq!(slaves[1].slave_type, LibvlcMediaSlaveType::Generic);
        assert_eq!(slaves[1].priority, 2);

        libvlc_media_slaves_clear(&md);
        assert!(libvlc_media_slaves_get(&md).is_empty());
    }

    #[test]
    fn codec_description_and_tracklist_filtering() {
        let md = libvlc_media_new_fd(3).unwrap();
        assert_eq!(libvlc_media_get_mrl(&md), "fd://3");

        md.input_item().add_track(LibvlcMediaTrack {
            id: "video/0".to_owned(),
            track_type: LibvlcTrackType::Video,
            codec: VlcFourcc::from_bytes(*b"h264"),
            original_fourcc: VlcFourcc::from_bytes(*b"avc1"),
            profile: 100,
            level: 41,
            bitrate: 5_000_000,
            language: None,
            description: Some("Main video".to_owned()),
        });
        md.input_item().add_track(LibvlcMediaTrack {
            id: "audio/1".to_owned(),
            track_type: LibvlcTrackType::Audio,
            codec: VlcFourcc::from_bytes(*b"Opus"),
            original_fourcc: VlcFourcc::from_bytes(*b"Opus"),
            profile: 0,
            level: 0,
            bitrate: 128_000,
            language: Some("eng".to_owned()),
            description: None,
        });

        let vlist = libvlc_media_get_tracklist(&md, LibvlcTrackType::Video);
        assert_eq!(vlist.count(), 1);
        assert_eq!(
            libvlc_media_get_codec_description(
                LibvlcTrackType::Video,
                vlist.at(0).unwrap().codec
            ),
            "H264 - MPEG-4 AVC (part 10)"
        );
        assert_eq!(
            libvlc_media_get_codec_description(
                LibvlcTrackType::Audio,
                VlcFourcc::from_bytes(*b"Opus")
            ),
            "Opus Audio"
        );
    }
}
