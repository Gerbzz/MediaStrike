//! Pure-Rust port of `videolan/vlc`'s `modules/misc/preparser_serializer/json/fromjson.c`.
//!
//! Translates parsed JSON objects (`JsonObject` / `JsonValue`) and accompanying
//! binary payload streams (`SerdesSys`) into VLC preparser IPC messages
//! (`VlcPreparserMsg`), elementary stream formats (`EsFormat`, `AudioFormat`,
//! `VideoFormat`, `SubsFormat`), metadata (`VlcMetaData`), input items
//! (`InputItem`, `InputItemNode`, `InputAttachment`, `InputItemSlave`), and
//! decoded pictures (`Picture`, `Plane`).
//!
//! Upstream provenance:
//! - File: `modules/misc/preparser_serializer/json/fromjson.c`
//! - Copyright © 2025 Videolabs, VideoLAN and VLC authors
//! - Author: Gabriel Lafond Thenaille <gabriel@videolabs.io>
//! - License: LGPL-2.1-or-later

#![allow(dead_code)]

use std::collections::HashMap;

use crate::prelude::*;

// ============================================================================
// Constants & Upstream Limits
// ============================================================================

/// Unknown codec / chroma sentinel (`VLC_CODEC_UNKNOWN`).
pub const VLC_CODEC_UNKNOWN: VlcFourcc = VlcFourcc(0);

/// Maximum number of replay gain categories (`AUDIO_REPLAY_GAIN_MAX`).
pub const AUDIO_REPLAY_GAIN_MAX: usize = 2;
/// Track replay gain index (`AUDIO_REPLAY_GAIN_TRACK`).
pub const AUDIO_REPLAY_GAIN_TRACK: usize = 0;
/// Album replay gain index (`AUDIO_REPLAY_GAIN_ALBUM`).
pub const AUDIO_REPLAY_GAIN_ALBUM: usize = 1;

/// Maximum number of entries in a `VideoPalette` (`VIDEO_PALETTE_COLORS_MAX`).
pub const VIDEO_PALETTE_COLORS_MAX: usize = 256;
/// Number of CLUT palette entries in `SubsSpuFormat` (`VIDEO_PALETTE_CLUT_COUNT`).
pub const VIDEO_PALETTE_CLUT_COUNT: usize = 16;

/// Number of standard metadata tag types (`VLC_META_TYPE_COUNT`).
pub const VLC_META_TYPE_COUNT: usize = 28;

/// Number of input item types (`ITEM_TYPE_NUMBER`).
pub const ITEM_TYPE_NUMBER: i32 = 8;

/// Maximum software picture allocation size (`PICTURE_SW_SIZE_MAX = 1 << 28`).
pub const PICTURE_SW_SIZE_MAX: usize = 1 << 28;

/// VLC status codes used by `SerdesSys`.
pub const VLC_SUCCESS: i32 = 0;
pub const VLC_EGENERIC: i32 = -1;
pub const VLC_ENOMEM: i32 = -2;
pub const VLC_EINVAL: i32 = -3;

// ============================================================================
// JSON DOM Representation (mirrors `modules/demux/json/json.h`)
// ============================================================================

/// JSON value discriminant (`enum json_type`).
#[derive(Debug, Clone, PartialEq)]
pub enum JsonValue {
    Null,
    Boolean(bool),
    Number(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(JsonObject),
}

/// Key-value member inside a `JsonObject` (`struct json_member`).
#[derive(Debug, Clone, PartialEq)]
pub struct JsonMember {
    pub name: String,
    pub value: JsonValue,
}

/// JSON object representation (`struct json_object`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct JsonObject {
    pub members: Vec<JsonMember>,
}

impl JsonObject {
    /// Creates an empty JSON object.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or replaces a member by name.
    pub fn insert(&mut self, name: impl Into<String>, value: JsonValue) {
        let name = name.into();
        if let Some(m) = self.members.iter_mut().find(|m| m.name == name) {
            m.value = value;
        } else {
            self.members.push(JsonMember { name, value });
        }
    }

    /// Looks up a member value by key (`json_get`).
    pub fn get(&self, name: &str) -> Option<&JsonValue> {
        self.members
            .iter()
            .rev()
            .find(|m| m.name == name)
            .map(|m| &m.value)
    }

    /// Looks up an object member by key (`json_get_object`).
    pub fn get_object(&self, name: &str) -> Option<&JsonObject> {
        match self.get(name)? {
            JsonValue::Object(obj) => Some(obj),
            _ => None,
        }
    }

    /// Looks up an array member by key (`json_get_array`).
    pub fn get_array(&self, name: &str) -> Option<&[JsonValue]> {
        match self.get(name)? {
            JsonValue::Array(arr) => Some(arr.as_slice()),
            _ => None,
        }
    }

    /// Looks up a string member by key (`json_get_str`).
    pub fn get_str(&self, name: &str) -> Option<&str> {
        match self.get(name)? {
            JsonValue::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Looks up a numeric member by key (`json_get_num`).
    pub fn get_num(&self, name: &str) -> Option<f64> {
        match self.get(name)? {
            JsonValue::Number(n) => Some(*n),
            _ => None,
        }
    }
}

pub fn json_get<'a>(obj: &'a JsonObject, name: &str) -> Option<&'a JsonValue> {
    obj.get(name)
}

pub fn json_get_object<'a>(obj: &'a JsonObject, name: &str) -> Option<&'a JsonObject> {
    obj.get_object(name)
}

pub fn json_get_array<'a>(obj: &'a JsonObject, name: &str) -> Option<&'a [JsonValue]> {
    obj.get_array(name)
}

// ============================================================================
// Serdes Stream Context (mirrors `serializer.h`)
// ============================================================================

/// Serializer/deserializer stream state (`struct serdes_sys`).
#[derive(Debug, Clone, Default)]
pub struct SerdesSys {
    pub bin_data: bool,
    pub current_type: i32,
    pub error: i32,
    pub attach_data: Vec<u8>,
    pub buffer: Vec<u8>,
    read_pos: usize,
}

impl SerdesSys {
    /// Creates a new `SerdesSys` with an optional preloaded binary payload buffer.
    pub fn new(bin_data: bool, binary_payload: Vec<u8>) -> Self {
        Self {
            bin_data,
            current_type: 0,
            error: VLC_SUCCESS,
            attach_data: Vec::new(),
            buffer: binary_payload,
            read_pos: 0,
        }
    }

    /// Reads exactly `size` bytes from the binary attachment/plane stream
    /// (`serdes_buf_read`).
    pub fn buf_read(&mut self, size: usize, _eod: bool) -> Result<Vec<u8>, i32> {
        if size == 0 {
            return Ok(Vec::new());
        }
        let end = self.read_pos.checked_add(size).ok_or(VLC_EINVAL)?;
        if end > self.buffer.len() {
            return Err(VLC_EGENERIC);
        }
        let slice = self.buffer[self.read_pos..end].to_vec();
        self.read_pos = end;
        Ok(slice)
    }

    /// Returns the number of unread bytes remaining in `buffer`.
    pub fn remaining(&self) -> usize {
        self.buffer.len().saturating_sub(self.read_pos)
    }
}

// ============================================================================
// Domain Types (mirrors `vlc_es.h`, `vlc_meta.h`, `vlc_input*.h`, `vlc_preparser*.h`)
// ============================================================================

/// Audio channel layout type (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum AudioChannelType {
    #[default]
    Bitmap = 0,
    Ambisonics = 1,
}

impl AudioChannelType {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::Bitmap),
            1 => Some(Self::Ambisonics),
            _ => None,
        }
    }
}

/// Audio elementary stream format (`audio_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioFormat {
    pub i_format: VlcFourcc,
    pub i_rate: u32,
    pub i_physical_channels: u16,
    pub i_chan_mode: u16,
    pub channel_type: AudioChannelType,
    pub i_bytes_per_frame: u32,
    pub i_frame_length: u32,
    pub i_bitspersample: u32,
    pub i_blockalign: u32,
    pub i_channels: u8,
}

/// Audio replay gain metadata (`audio_replay_gain_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AudioReplayGain {
    pub pb_reference_loudness: bool,
    pub pf_reference_loudness: f32,
    pub pb_gain: [bool; AUDIO_REPLAY_GAIN_MAX],
    pub pf_gain: [f32; AUDIO_REPLAY_GAIN_MAX],
    pub pb_peak: [bool; AUDIO_REPLAY_GAIN_MAX],
    pub pf_peak: [f32; AUDIO_REPLAY_GAIN_MAX],
}

/// Video palette (`video_palette_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoPalette {
    pub i_entries: i32,
    pub palette: [[u8; 4]; VIDEO_PALETTE_COLORS_MAX],
}

impl Default for VideoPalette {
    fn default() -> Self {
        Self {
            i_entries: 0,
            palette: [[0u8; 4]; VIDEO_PALETTE_COLORS_MAX],
        }
    }
}

/// Picture orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VideoOrientation {
    #[default]
    TopLeft = 0,
    TopRight = 1,
    BottomLeft = 2,
    BottomRight = 3,
    LeftTop = 4,
    LeftBottom = 5,
    RightTop = 6,
    RightBottom = 7,
}

impl VideoOrientation {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::TopLeft),
            1 => Some(Self::TopRight),
            2 => Some(Self::BottomLeft),
            3 => Some(Self::BottomRight),
            4 => Some(Self::LeftTop),
            5 => Some(Self::LeftBottom),
            6 => Some(Self::RightTop),
            7 => Some(Self::RightBottom),
            _ => None,
        }
    }
}

/// Video color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VideoColorPrimaries {
    #[default]
    Undef = 0,
    Bt601_525 = 1,
    Bt601_625 = 2,
    Bt709 = 3,
    Bt2020 = 4,
    DciP3 = 5,
    Fcc1953 = 6,
}

impl VideoColorPrimaries {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::Undef),
            1 => Some(Self::Bt601_525),
            2 => Some(Self::Bt601_625),
            3 => Some(Self::Bt709),
            4 => Some(Self::Bt2020),
            5 => Some(Self::DciP3),
            6 => Some(Self::Fcc1953),
            _ => None,
        }
    }
}

/// Video transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VideoTransferFunc {
    #[default]
    Undef = 0,
    Linear = 1,
    Srgb = 2,
    Bt470Bg = 3,
    Bt470M = 4,
    Bt709 = 5,
    SmpteSt2084 = 6,
    Smpte240 = 7,
    Hlg = 8,
}

impl VideoTransferFunc {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::Undef),
            1 => Some(Self::Linear),
            2 => Some(Self::Srgb),
            3 => Some(Self::Bt470Bg),
            4 => Some(Self::Bt470M),
            5 => Some(Self::Bt709),
            6 => Some(Self::SmpteSt2084),
            7 => Some(Self::Smpte240),
            8 => Some(Self::Hlg),
            _ => None,
        }
    }
}

/// Video color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VideoColorSpace {
    #[default]
    Undef = 0,
    Bt601 = 1,
    Bt709 = 2,
    Bt2020 = 3,
}

impl VideoColorSpace {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::Undef),
            1 => Some(Self::Bt601),
            2 => Some(Self::Bt709),
            3 => Some(Self::Bt2020),
            _ => None,
        }
    }
}

/// Video color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VideoColorRange {
    #[default]
    Undef = 0,
    Full = 1,
    Limited = 2,
}

impl VideoColorRange {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::Undef),
            1 => Some(Self::Full),
            2 => Some(Self::Limited),
            _ => None,
        }
    }
}

/// Video chroma sample location (`video_chroma_location_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VideoChromaLocation {
    #[default]
    Undef = 0,
    Left = 1,
    Center = 2,
    TopLeft = 3,
    TopCenter = 4,
    BottomLeft = 5,
    BottomCenter = 6,
}

impl VideoChromaLocation {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::Undef),
            1 => Some(Self::Left),
            2 => Some(Self::Center),
            3 => Some(Self::TopLeft),
            4 => Some(Self::TopCenter),
            5 => Some(Self::BottomLeft),
            6 => Some(Self::BottomCenter),
            _ => None,
        }
    }
}

/// Video stereoscopy multiview mode (`video_multiview_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VideoMultiviewMode {
    #[default]
    Mode2D = 0,
    StereoSbs = 1,
    StereoTb = 2,
    StereoRow = 3,
    StereoCol = 4,
    StereoFrame = 5,
    StereoCheckerboard = 6,
}

impl VideoMultiviewMode {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::Mode2D),
            1 => Some(Self::StereoSbs),
            2 => Some(Self::StereoTb),
            3 => Some(Self::StereoRow),
            4 => Some(Self::StereoCol),
            5 => Some(Self::StereoFrame),
            6 => Some(Self::StereoCheckerboard),
            _ => None,
        }
    }
}

/// Video projection mode (`video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VideoProjectionMode {
    #[default]
    Rectangular = 0,
    Equirectangular = 1,
    CubemapLayoutStandard = 0x100,
}

impl VideoProjectionMode {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::Rectangular),
            1 => Some(Self::Equirectangular),
            0x100 => Some(Self::CubemapLayoutStandard),
            _ => None,
        }
    }
}

/// 360-degree camera viewpoint (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

/// SMPTE ST 2086 mastering display color volume (`video_format_t::mastering`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoMastering {
    pub primaries: [u16; 6],
    pub white_point: [u16; 2],
    pub max_luminance: u32,
    pub min_luminance: u32,
}

/// CTA-861.3 content light level (`video_format_t::lighting`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoLighting {
    pub max_cll: u16,
    pub max_fall: u16,
}

/// Dolby Vision configuration (`video_format_t::dovi`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoDovi {
    pub version_major: u8,
    pub version_minor: u8,
    pub profile: u8,
    pub level: u8,
    pub rpu_present: u8,
    pub el_present: u8,
    pub bl_present: u8,
    pub bl_signal_compatibility_id: u8,
    pub md_compression: u8,
}

/// Video elementary stream format (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub i_frame_rate: u32,
    pub i_frame_rate_base: u32,
    pub p_palette: Option<Box<VideoPalette>>,
    pub orientation: VideoOrientation,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
    pub chroma_location: VideoChromaLocation,
    pub multiview_mode: VideoMultiviewMode,
    pub b_multiview_right_eye_first: bool,
    pub projection_mode: VideoProjectionMode,
    pub pose: VlcViewpoint,
    pub mastering: VideoMastering,
    pub lighting: VideoLighting,
    pub dovi: VideoDovi,
    pub i_cubemap_padding: u32,
}

/// SPU subtitle descriptor (`subs_format_t::spu`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SubsSpuFormat {
    pub i_original_frame_width: u32,
    pub i_original_frame_height: u32,
    pub palette: [u32; VIDEO_PALETTE_CLUT_COUNT],
    pub b_palette: bool,
}

/// DVB subtitle descriptor (`subs_format_t::dvb`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SubsDvbFormat {
    pub i_id: i32,
}

/// Teletext subtitle descriptor (`subs_format_t::teletext`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SubsTeletextFormat {
    pub i_magazine: u8,
    pub i_page: u8,
}

/// Closed caption descriptor (`subs_format_t::cc`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SubsCcFormat {
    pub i_channel: u8,
    pub i_reorder_depth: i32,
}

/// Subtitle elementary stream format (`subs_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SubsFormat {
    pub psz_encoding: Option<String>,
    pub spu: SubsSpuFormat,
    pub dvb: SubsDvbFormat,
    pub teletext: SubsTeletextFormat,
    pub cc: SubsCcFormat,
    pub b_forced: bool,
}

/// Extra language descriptor (`extra_languages_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ExtraLanguages {
    pub psz_language: Option<String>,
    pub psz_description: Option<String>,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EsFormat {
    pub i_cat: EsCategory,
    pub i_codec: VlcFourcc,
    pub i_original_fourcc: VlcFourcc,
    pub i_id: i32,
    pub i_group: i32,
    pub i_priority: i32,
    pub psz_language: Option<String>,
    pub psz_description: Option<String>,
    pub p_extra_languages: Vec<ExtraLanguages>,
    pub audio: AudioFormat,
    pub audio_replay_gain: AudioReplayGain,
    pub video: VideoFormat,
    pub subs: SubsFormat,
    pub i_bitrate: u32,
    pub i_profile: i32,
    pub i_level: i32,
    pub b_packetized: bool,
}

/// Input item elementary stream descriptor (`struct input_item_es`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InputItemEs {
    pub es: EsFormat,
    pub id: Option<String>,
    pub id_stable: bool,
}

/// Metadata tag type (`vlc_meta_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMetaType {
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

impl VlcMetaType {
    /// Returns the JSON object key name used by VLC's preparser serializer.
    pub const fn json_key(self) -> &'static str {
        match self {
            Self::Title => "Title",
            Self::Artist => "Artist",
            Self::AlbumArtist => "AlbumArtist",
            Self::Genre => "Genre",
            Self::Copyright => "Copyright",
            Self::Album => "Album",
            Self::TrackNumber => "TrackNumber",
            Self::Description => "Description",
            Self::Rating => "Rating",
            Self::Date => "Date",
            Self::Setting => "Setting",
            Self::Url => "URL",
            Self::Language => "Language",
            Self::NowPlaying => "NowPlaying",
            Self::EsNowPlaying => "ESNowPlaying",
            Self::Publisher => "Publisher",
            Self::EncodedBy => "EncodedBy",
            Self::ArtworkUrl => "ArtworkURL",
            Self::TrackId => "TrackID",
            Self::TrackTotal => "TrackTotal",
            Self::Director => "Director",
            Self::Season => "Season",
            Self::Episode => "Episode",
            Self::ShowName => "ShowName",
            Self::Actors => "Actors",
            Self::DiscNumber => "DiscNumber",
            Self::DiscTotal => "DiscTotal",
            Self::Compilation => "Compilation",
        }
    }

    /// All 28 standard metadata fields in the exact order parsed by `fromJSON_meta`.
    pub const ALL: [Self; VLC_META_TYPE_COUNT] = [
        Self::Title,
        Self::Artist,
        Self::AlbumArtist,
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
        Self::DiscNumber,
        Self::DiscTotal,
        Self::Compilation,
    ];
}

/// Metadata priority (`vlc_meta_priority_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
#[repr(i32)]
pub enum VlcMetaPriority {
    #[default]
    Basic = 0,
    Playlist = 1,
    Inband = 2,
}

impl VlcMetaPriority {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::Basic),
            1 => Some(Self::Playlist),
            2 => Some(Self::Inband),
            _ => None,
        }
    }
}

/// Rich metadata container mirroring `vlc_meta_t` (backed by `crate::prelude::VlcMeta`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMetaData {
    pub meta: VlcMeta,
    pub priorities: HashMap<VlcMetaType, VlcMetaPriority>,
    pub extra_tags: HashMap<String, (Option<String>, VlcMetaPriority)>,
    pub i_status: i32,
}

impl VlcMetaData {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_with_priority(
        &mut self,
        meta_type: VlcMetaType,
        val: Option<&str>,
        priority: VlcMetaPriority,
    ) {
        let existing = self.priorities.get(&meta_type).copied();
        if existing.is_none_or(|p| priority >= p) {
            self.priorities.insert(meta_type, priority);
            if let Some(v) = val {
                self.meta.set(meta_type.json_key(), v);
            } else {
                self.meta.fields.remove(meta_type.json_key());
            }
        }
    }

    pub fn set_extra_with_priority(
        &mut self,
        key: &str,
        val: Option<&str>,
        priority: VlcMetaPriority,
    ) {
        let existing = self.extra_tags.get(key).map(|(_, p)| *p);
        if existing.is_none_or(|p| priority >= p) {
            if let Some(v) = val {
                self.extra_tags
                    .insert(key.to_owned(), (Some(v.to_owned()), priority));
            } else {
                self.extra_tags.remove(key);
            }
        }
    }
}

/// Input item slave type (`enum slave_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum SlaveType {
    #[default]
    Spu = 0,
    Generic = 1,
}

impl SlaveType {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::Spu),
            1 => Some(Self::Generic),
            _ => None,
        }
    }
}

/// Input item slave priority (`enum slave_priority`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
#[repr(i32)]
pub enum SlavePriority {
    #[default]
    MatchNone = 1,
    MatchRight = 2,
    MatchLeft = 3,
    MatchAll = 4,
    User = 5,
}

impl SlavePriority {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            1 => Some(Self::MatchNone),
            2 => Some(Self::MatchRight),
            3 => Some(Self::MatchLeft),
            4 => Some(Self::MatchAll),
            5 => Some(Self::User),
            _ => None,
        }
    }
}

/// Slave resource attached to an `InputItem` (`struct input_item_slave`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputItemSlave {
    pub i_type: SlaveType,
    pub i_priority: SlavePriority,
    pub b_forced: bool,
    pub psz_uri: String,
}

/// Input item kind (`enum input_item_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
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

impl InputItemType {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::Unknown),
            1 => Some(Self::File),
            2 => Some(Self::Directory),
            3 => Some(Self::Disc),
            4 => Some(Self::Card),
            5 => Some(Self::Stream),
            6 => Some(Self::Playlist),
            7 => Some(Self::Node),
            _ => None,
        }
    }
}

/// Input media item (`input_item_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputItem {
    pub psz_name: Option<String>,
    pub psz_uri: Option<String>,
    pub i_duration: VlcTick,
    pub es_vec: Vec<InputItemEs>,
    pub p_meta: VlcMetaData,
    pub pp_slaves: Vec<InputItemSlave>,
    pub i_type: InputItemType,
    pub b_net: bool,
}

impl Default for InputItem {
    fn default() -> Self {
        Self {
            psz_name: None,
            psz_uri: None,
            i_duration: VLC_TICK_INVALID,
            es_vec: Vec::new(),
            p_meta: VlcMetaData::new(),
            pp_slaves: Vec::new(),
            i_type: InputItemType::Unknown,
            b_net: false,
        }
    }
}

/// Binary attachment (`input_attachment_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputAttachment {
    pub psz_name: Option<String>,
    pub psz_mime: Option<String>,
    pub psz_description: Option<String>,
    pub data: Vec<u8>,
}

/// Sub-item tree node (`input_item_node_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InputItemNode {
    pub p_item: InputItem,
    pub pp_children: Vec<InputItemNode>,
}

/// Picture plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Plane {
    pub p_pixels: Vec<u8>,
    pub i_lines: i32,
    pub i_pitch: i32,
    pub i_pixel_pitch: i32,
    pub i_visible_lines: i32,
    pub i_visible_pitch: i32,
}

/// Video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub p: Vec<Plane>,
    pub date: VlcTick,
    pub b_force: bool,
    pub b_still: bool,
    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub b_multiview_left_eye: bool,
    pub i_nb_fields: u32,
}

impl Picture {
    /// Constructs a `Picture` from a `VideoFormat` following VLC's
    /// `picture_Setup` / `picture_NewFromFormat` alignment and plane rules.
    pub fn new_from_format(fmt: &VideoFormat) -> Option<Self> {
        let dsc = chroma_description(fmt.i_chroma)?;

        let mut i_modulo_w: u32 = 1;
        let mut i_modulo_h: u32 = 1;
        for p_dsc in dsc.planes {
            i_modulo_w = lcm_u32(i_modulo_w, 64 * p_dsc.w_den);
            i_modulo_h = lcm_u32(i_modulo_h, 16 * p_dsc.h_den);
        }
        i_modulo_h = lcm_u32(i_modulo_h, 32);

        let aligned_w = fmt
            .i_width
            .checked_add(i_modulo_w - 1)?
            .wrapping_div(i_modulo_w)
            .checked_mul(i_modulo_w)?;
        let aligned_h = fmt
            .i_height
            .checked_add(i_modulo_h - 1)?
            .wrapping_div(i_modulo_h)
            .checked_mul(i_modulo_h)?;

        let mut planes = Vec::with_capacity(dsc.planes.len());
        let mut total_size: usize = 0;

        for p_dsc in dsc.planes {
            let mul_h = aligned_h.checked_mul(p_dsc.h_num)? / p_dsc.h_den;
            let i_lines = i32::try_from(mul_h).ok()?;
            let vis_h = fmt
                .i_visible_height
                .checked_add(p_dsc.h_den - 1)?
                .wrapping_div(p_dsc.h_den)
                .checked_mul(p_dsc.h_num)?;
            let i_visible_lines = i32::try_from(vis_h).ok()?;

            let mul_w = aligned_w.checked_mul(p_dsc.w_num)? / p_dsc.w_den;
            let mul_w_bytes = mul_w.checked_mul(dsc.pixel_size)?;
            let i_pitch = i32::try_from(mul_w_bytes).ok()?;
            let vis_w = fmt
                .i_visible_width
                .checked_add(p_dsc.w_den - 1)?
                .wrapping_div(p_dsc.w_den)
                .checked_mul(p_dsc.w_num)?
                .checked_mul(dsc.pixel_size)?;
            let i_visible_pitch = i32::try_from(vis_w).ok()?;
            let i_pixel_pitch = i32::try_from(dsc.pixel_size).ok()?;

            let plane_bytes = (i_lines as usize).checked_mul(i_pitch as usize)?;
            total_size = total_size.checked_add(plane_bytes)?;
            if total_size >= PICTURE_SW_SIZE_MAX {
                return None;
            }

            planes.push(Plane {
                p_pixels: vec![0u8; plane_bytes],
                i_lines,
                i_pitch,
                i_pixel_pitch,
                i_visible_lines,
                i_visible_pitch,
            });
        }

        Some(Self {
            format: fmt.clone(),
            p: planes,
            date: VLC_TICK_INVALID,
            b_force: false,
            b_still: false,
            b_progressive: false,
            b_top_field_first: false,
            b_multiview_left_eye: false,
            i_nb_fields: 2,
        })
    }
}

#[derive(Copy, Clone)]
struct PlaneDesc {
    w_num: u32,
    w_den: u32,
    h_num: u32,
    h_den: u32,
}

#[derive(Copy, Clone)]
struct ChromaDesc {
    pixel_size: u32,
    planes: &'static [PlaneDesc],
}

const PLANES_1_1_1: &[PlaneDesc] = &[PlaneDesc {
    w_num: 1,
    w_den: 1,
    h_num: 1,
    h_den: 1,
}];

const PLANES_YUV_420: &[PlaneDesc] = &[
    PlaneDesc {
        w_num: 1,
        w_den: 1,
        h_num: 1,
        h_den: 1,
    },
    PlaneDesc {
        w_num: 1,
        w_den: 2,
        h_num: 1,
        h_den: 2,
    },
    PlaneDesc {
        w_num: 1,
        w_den: 2,
        h_num: 1,
        h_den: 2,
    },
];

const PLANES_NV12: &[PlaneDesc] = &[
    PlaneDesc {
        w_num: 1,
        w_den: 1,
        h_num: 1,
        h_den: 1,
    },
    PlaneDesc {
        w_num: 1,
        w_den: 2,
        h_num: 1,
        h_den: 2,
    },
];

const PLANES_YUV_422: &[PlaneDesc] = &[
    PlaneDesc {
        w_num: 1,
        w_den: 1,
        h_num: 1,
        h_den: 1,
    },
    PlaneDesc {
        w_num: 1,
        w_den: 2,
        h_num: 1,
        h_den: 1,
    },
    PlaneDesc {
        w_num: 1,
        w_den: 2,
        h_num: 1,
        h_den: 1,
    },
];

const PLANES_YUV_444: &[PlaneDesc] = &[
    PlaneDesc {
        w_num: 1,
        w_den: 1,
        h_num: 1,
        h_den: 1,
    },
    PlaneDesc {
        w_num: 1,
        w_den: 1,
        h_num: 1,
        h_den: 1,
    },
    PlaneDesc {
        w_num: 1,
        w_den: 1,
        h_num: 1,
        h_den: 1,
    },
];

fn chroma_description(chroma: VlcFourcc) -> Option<ChromaDesc> {
    match &chroma.to_bytes() {
        b"I420" | b"IYUV" | b"YV12" | b"J420" => Some(ChromaDesc {
            pixel_size: 1,
            planes: PLANES_YUV_420,
        }),
        b"NV12" | b"NV21" => Some(ChromaDesc {
            pixel_size: 1,
            planes: PLANES_NV12,
        }),
        b"I422" | b"J422" => Some(ChromaDesc {
            pixel_size: 1,
            planes: PLANES_YUV_422,
        }),
        b"I444" | b"J444" => Some(ChromaDesc {
            pixel_size: 1,
            planes: PLANES_YUV_444,
        }),
        b"GREY" | b"Y800" | b"RGB8" => Some(ChromaDesc {
            pixel_size: 1,
            planes: PLANES_1_1_1,
        }),
        b"YUY2" | b"UYVY" | b"RV16" => Some(ChromaDesc {
            pixel_size: 2,
            planes: PLANES_1_1_1,
        }),
        b"RV24" => Some(ChromaDesc {
            pixel_size: 3,
            planes: PLANES_1_1_1,
        }),
        b"RGBA" | b"BGRA" | b"ARGB" | b"ABGR" | b"RGBX" | b"BGRX" | b"XRGB" | b"XBGR"
        | b"RV32" => Some(ChromaDesc {
            pixel_size: 4,
            planes: PLANES_1_1_1,
        }),
        _ => None,
    }
}

const fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    if a == 0 { 1 } else { a }
}

const fn lcm_u32(a: u32, b: u32) -> u32 {
    (a / gcd_u32(a, b)) * b
}

/// Thumbnailer image output format (`enum vlc_thumbnailer_format`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcThumbnailerFormat {
    #[default]
    Png = 0,
    Webp = 1,
    Jpeg = 2,
    Rgba = 3,
    Argb = 4,
}

impl VlcThumbnailerFormat {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::Png),
            1 => Some(Self::Webp),
            2 => Some(Self::Jpeg),
            3 => Some(Self::Rgba),
            4 => Some(Self::Argb),
            _ => None,
        }
    }
}

/// Thumbnailer output specification (`struct vlc_thumbnailer_output`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcThumbnailerOutput {
    pub format: VlcThumbnailerFormat,
    pub width: i32,
    pub height: i32,
    pub crop: bool,
    pub file_path: Option<String>,
    pub creat_mode: u32,
}

/// Thumbnailer seek mode (`vlc_thumbnailer_arg::seek::type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcThumbnailerSeekType {
    #[default]
    None = 0,
    Time = 1,
    Pos = 2,
}

impl VlcThumbnailerSeekType {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::None),
            1 => Some(Self::Time),
            2 => Some(Self::Pos),
            _ => None,
        }
    }
}

/// Thumbnailer seek speed (`vlc_thumbnailer_arg::seek::speed`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcThumbnailerSeekSpeed {
    #[default]
    Precise = 0,
    Fast = 1,
}

impl VlcThumbnailerSeekSpeed {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::Precise),
            1 => Some(Self::Fast),
            _ => None,
        }
    }
}

/// Thumbnailer seek parameters (`struct vlc_thumbnailer_arg::seek`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcThumbnailerSeek {
    pub seek_type: VlcThumbnailerSeekType,
    pub time: VlcTick,
    pub pos: f64,
    pub speed: VlcThumbnailerSeekSpeed,
}

/// Thumbnailer request parameters (`struct vlc_thumbnailer_arg`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcThumbnailerArg {
    pub seek: VlcThumbnailerSeek,
    pub hw_dec: bool,
}

/// Preparser IPC request/response kind (`enum vlc_preparser_msg_req_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcPreparserMsgReqType {
    #[default]
    Parse = 0,
    Thumbnail = 1,
    ThumbnailToFiles = 2,
}

impl VlcPreparserMsgReqType {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::Parse),
            1 => Some(Self::Thumbnail),
            2 => Some(Self::ThumbnailToFiles),
            _ => None,
        }
    }
}

/// Preparser IPC request (`struct vlc_preparser_msg_req`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcPreparserMsgReq {
    pub req_type: VlcPreparserMsgReqType,
    pub options: i32,
    pub arg: VlcThumbnailerArg,
    pub outputs_path: Vec<String>,
    pub outputs: Vec<VlcThumbnailerOutput>,
    pub uri: Option<String>,
}

/// Preparser IPC response (`struct vlc_preparser_msg_res`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcPreparserMsgRes {
    pub res_type: VlcPreparserMsgReqType,
    pub attachments: Vec<InputAttachment>,
    pub subtree: Option<Box<InputItemNode>>,
    pub pic: Option<Box<Picture>>,
    pub result: Vec<bool>,
    pub status: i32,
    pub item: Option<Box<InputItem>>,
}

/// Preparser IPC message envelope kind (`vlc_preparser_msg::type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcPreparserMsgType {
    #[default]
    Req = 0,
    Res = 1,
}

impl VlcPreparserMsgType {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::Req),
            1 => Some(Self::Res),
            _ => None,
        }
    }
}

/// Preparser IPC message payload (`union { req; res; }`).
#[derive(Debug, Clone, PartialEq)]
pub enum VlcPreparserMsgPayload {
    Req(VlcPreparserMsgReq),
    Res(VlcPreparserMsgRes),
}

impl Default for VlcPreparserMsgPayload {
    fn default() -> Self {
        Self::Req(VlcPreparserMsgReq::default())
    }
}

/// Top-level preparser IPC message (`struct vlc_preparser_msg`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcPreparserMsg {
    pub msg_type: VlcPreparserMsgType,
    pub req_type: VlcPreparserMsgReqType,
    pub payload: VlcPreparserMsgPayload,
}

impl VlcPreparserMsg {
    /// Initializes a message for the given message & request type (`vlc_preparser_msg_Init`).
    pub fn init(msg_type: VlcPreparserMsgType, req_type: VlcPreparserMsgReqType) -> Self {
        let payload = match msg_type {
            VlcPreparserMsgType::Req => VlcPreparserMsgPayload::Req(VlcPreparserMsgReq {
                req_type,
                ..VlcPreparserMsgReq::default()
            }),
            VlcPreparserMsgType::Res => VlcPreparserMsgPayload::Res(VlcPreparserMsgRes {
                res_type: req_type,
                ..VlcPreparserMsgRes::default()
            }),
        };
        Self {
            msg_type,
            req_type,
            payload,
        }
    }

    /// Resets/cleans all allocated message state (`vlc_preparser_msg_Clean`).
    pub fn clean(&mut self) {
        *self = Self::default();
    }
}

// ============================================================================
// Helpers (mirrors `fromjson.c` lines 33–474)
// ============================================================================

/// Translates a string fourcc (including `\xHH` escapes) to `VlcFourcc`
/// (`vlc_fourcc_from_char`).
pub fn vlc_fourcc_from_char(fourcc: &str) -> VlcFourcc {
    let bytes = fourcc.as_bytes();
    let mut f = [0u8; 4];
    let mut idx = 0usize;
    let mut pos = 0usize;

    while pos < bytes.len() && idx < 4 {
        if bytes[pos] == b'\\' {
            if bytes.len() - pos < 4 || bytes[pos + 1] != b'x' {
                return VLC_CODEC_UNKNOWN;
            }
            let hex = match std::str::from_utf8(&bytes[pos + 2..pos + 4]) {
                Ok(s) => s,
                Err(_) => return VLC_CODEC_UNKNOWN,
            };
            match u8::from_str_radix(hex, 16) {
                Ok(val) => {
                    f[idx] = val;
                    idx += 1;
                    pos += 4;
                }
                Err(_) => return VLC_CODEC_UNKNOWN,
            }
        } else {
            f[idx] = bytes[pos];
            idx += 1;
            pos += 1;
        }
    }

    if pos != bytes.len() {
        return VLC_CODEC_UNKNOWN;
    }
    VlcFourcc::from_bytes(f)
}

/// Reads a JSON number within `[min, max]` (`json_object_to_number`).
pub fn json_object_to_number(
    obj: &JsonObject,
    name: &str,
    number: &mut f64,
    error: &mut bool,
    min: f64,
    max: f64,
) -> bool {
    if *error {
        return *error;
    }
    match obj.get(name) {
        Some(JsonValue::Number(v)) if *v >= min && *v <= max => {
            *number = *v;
        }
        _ => {
            *error = true;
        }
    }
    *error
}

/// Reads a JSON integer without fractional part within `[min, max]`
/// (`json_object_to_integer`).
pub fn json_object_to_integer(
    obj: &JsonObject,
    name: &str,
    number: &mut i32,
    error: &mut bool,
    min: i32,
    max: i32,
) -> bool {
    let mut n = f64::NAN;
    json_object_to_number(obj, name, &mut n, error, min as f64, max as f64);
    if *error || n.is_nan() || n.is_infinite() || (n.floor() != n.ceil()) {
        *error = true;
        return *error;
    }
    *number = n as i32;
    *error
}

fn json_object_to_bounded_int<T>(
    obj: &JsonObject,
    name: &str,
    error: &mut bool,
    min: f64,
    max: f64,
    convert: impl FnOnce(f64) -> T,
    out: &mut T,
) -> bool {
    if *error {
        return *error;
    }
    let Some(JsonValue::Number(v)) = obj.get(name) else {
        *error = true;
        return *error;
    };
    if v.is_nan() || v.is_infinite() || (v.floor() != v.ceil()) || *v < min || *v > max {
        *error = true;
        return *error;
    }
    *out = convert(*v);
    *error
}

pub fn json_object_to_i8(
    obj: &JsonObject,
    name: &str,
    number: &mut i8,
    error: &mut bool,
) -> bool {
    json_object_to_bounded_int(
        obj,
        name,
        error,
        i8::MIN as f64,
        i8::MAX as f64,
        |v| v as i8,
        number,
    )
}

pub fn json_object_to_i16(
    obj: &JsonObject,
    name: &str,
    number: &mut i16,
    error: &mut bool,
) -> bool {
    json_object_to_bounded_int(
        obj,
        name,
        error,
        i16::MIN as f64,
        i16::MAX as f64,
        |v| v as i16,
        number,
    )
}

pub fn json_object_to_i32(
    obj: &JsonObject,
    name: &str,
    number: &mut i32,
    error: &mut bool,
) -> bool {
    json_object_to_bounded_int(
        obj,
        name,
        error,
        i32::MIN as f64,
        i32::MAX as f64,
        |v| v as i32,
        number,
    )
}

pub fn json_object_to_u8(
    obj: &JsonObject,
    name: &str,
    number: &mut u8,
    error: &mut bool,
) -> bool {
    json_object_to_bounded_int(obj, name, error, 0.0, u8::MAX as f64, |v| v as u8, number)
}

pub fn json_object_to_u16(
    obj: &JsonObject,
    name: &str,
    number: &mut u16,
    error: &mut bool,
) -> bool {
    json_object_to_bounded_int(obj, name, error, 0.0, u16::MAX as f64, |v| v as u16, number)
}

pub fn json_object_to_u32(
    obj: &JsonObject,
    name: &str,
    number: &mut u32,
    error: &mut bool,
) -> bool {
    json_object_to_bounded_int(obj, name, error, 0.0, u32::MAX as f64, |v| v as u32, number)
}

/// Reads a 64-bit signed integer from either a JSON number or a decimal string
/// (`json_object_to_int64`).
pub fn json_object_to_i64(
    obj: &JsonObject,
    name: &str,
    number: &mut i64,
    error: &mut bool,
) -> bool {
    if *error {
        return *error;
    }
    let Some(v) = obj.get(name) else {
        *error = true;
        return *error;
    };
    match v {
        JsonValue::Number(n) => {
            if n.is_nan()
                || n.is_infinite()
                || (n.floor() != n.ceil())
                || *n < (i64::MIN as f64)
                || *n > (i64::MAX as f64)
            {
                *error = true;
                return *error;
            }
            *number = *n as i64;
        }
        JsonValue::String(s) => match s.parse::<i64>() {
            Ok(n) => *number = n,
            Err(_) => {
                *error = true;
                return *error;
            }
        },
        _ => {
            *error = true;
            return *error;
        }
    }
    *error
}

/// Reads a 64-bit unsigned integer from either a JSON number or a decimal string
/// (`json_object_to_uint64`).
pub fn json_object_to_u64(
    obj: &JsonObject,
    name: &str,
    number: &mut u64,
    error: &mut bool,
) -> bool {
    if *error {
        return *error;
    }
    let Some(v) = obj.get(name) else {
        *error = true;
        return *error;
    };
    match v {
        JsonValue::Number(n) => {
            if n.is_nan()
                || n.is_infinite()
                || (n.floor() != n.ceil())
                || *n < 0.0
                || *n > (u64::MAX as f64)
            {
                *error = true;
                return *error;
            }
            *number = *n as u64;
        }
        JsonValue::String(s) => match s.parse::<u64>() {
            Ok(n) => *number = n,
            Err(_) => {
                *error = true;
                return *error;
            }
        },
        _ => {
            *error = true;
            return *error;
        }
    }
    *error
}

/// Reads a `f64` (`json_object_to_double`).
pub fn json_object_to_double(
    obj: &JsonObject,
    name: &str,
    number: &mut f64,
    error: &mut bool,
) -> bool {
    json_object_to_number(obj, name, number, error, -f64::MAX, f64::MAX)
}

/// Reads a `f32` (`json_object_to_float`).
pub fn json_object_to_float(
    obj: &JsonObject,
    name: &str,
    number: &mut f32,
    error: &mut bool,
) -> bool {
    let mut n = f64::NAN;
    json_object_to_number(obj, name, &mut n, error, -(f32::MAX as f64), f32::MAX as f64);
    if !*error {
        *number = n as f32;
    }
    *error
}

/// Reads a nullable JSON string (`json_object_to_string`).
pub fn json_object_to_string(
    obj: &JsonObject,
    name: &str,
    out: &mut Option<String>,
    error: &mut bool,
) -> bool {
    if *error {
        return *error;
    }
    match obj.get(name) {
        Some(JsonValue::String(s)) => {
            *out = Some(s.clone());
        }
        Some(JsonValue::Null) => {
            *out = None;
        }
        _ => {
            *error = true;
        }
    }
    *error
}

/// Reads a JSON boolean (`json_object_to_boolean`).
pub fn json_object_to_boolean(
    obj: &JsonObject,
    name: &str,
    out: &mut bool,
    error: &mut bool,
) -> bool {
    if *error {
        return *error;
    }
    match obj.get(name) {
        Some(JsonValue::Boolean(b)) => {
            *out = *b;
        }
        _ => {
            *error = true;
        }
    }
    *error
}

fn json_array_f32_load(
    obj: &JsonObject,
    name: &str,
    error: &mut bool,
    out: &mut [f32],
    min: f64,
    max: f64,
) {
    let Some(arr) = obj.get_array(name) else {
        *error = true;
        return;
    };
    let mut idx = 0usize;
    for v in arr {
        let JsonValue::Number(num) = v else {
            *error = true;
            break;
        };
        if idx >= out.len() {
            *error = true;
            break;
        }
        if *num >= min && *num <= max {
            out[idx] = *num as f32;
            idx += 1;
        }
    }
    if idx != out.len() {
        *error = true;
    }
}

fn json_array_integer_load<T>(
    obj: &JsonObject,
    name: &str,
    error: &mut bool,
    out: &mut [T],
    min: f64,
    max: f64,
    convert: impl Fn(f64) -> T,
) {
    let Some(arr) = obj.get_array(name) else {
        *error = true;
        return;
    };
    let mut idx = 0usize;
    for v in arr {
        let JsonValue::Number(num) = v else {
            *error = true;
            break;
        };
        if idx >= out.len() {
            *error = true;
            break;
        }
        if num.is_nan() || num.is_infinite() || (num.floor() != num.ceil()) {
            break;
        }
        if *num >= min && *num <= max {
            out[idx] = convert(*num);
            idx += 1;
        }
    }
    if idx != out.len() {
        *error = true;
    }
}

fn json_array_boolean_load(
    obj: &JsonObject,
    name: &str,
    error: &mut bool,
    out: &mut [bool],
) {
    let Some(arr) = obj.get_array(name) else {
        *error = true;
        return;
    };
    let mut idx = 0usize;
    for v in arr {
        let JsonValue::Boolean(b) = v else {
            *error = true;
            break;
        };
        if idx >= out.len() {
            *error = true;
            break;
        }
        out[idx] = *b;
        idx += 1;
    }
    if idx != out.len() {
        *error = true;
    }
}

fn json_object_from_name<T>(
    sys: &mut SerdesSys,
    parent: &JsonObject,
    name: &str,
    target: &mut T,
    error: &mut bool,
    or_null: bool,
    func: impl FnOnce(&mut SerdesSys, &JsonObject, &mut T, &mut bool),
) {
    match parent.get(name) {
        None => {
            *error = true;
        }
        Some(JsonValue::Null) if or_null => {}
        Some(JsonValue::Object(subobj)) => {
            func(sys, subobj, target, error);
        }
        _ => {
            *error = true;
        }
    }
}

// ============================================================================
// FromJSON Functions (mirrors `fromjson.c` lines 479–1491)
// ============================================================================

/// Deserializes `audio_format_t` (`fromJSON_audio_format`).
pub fn fromjson_audio_format(
    _sys: &mut SerdesSys,
    obj: &JsonObject,
    audio: &mut AudioFormat,
    error: &mut bool,
) {
    let mut err = false;

    json_object_to_u32(obj, "i_rate", &mut audio.i_rate, &mut err);
    json_object_to_u16(
        obj,
        "i_physical_channels",
        &mut audio.i_physical_channels,
        &mut err,
    );
    json_object_to_u16(obj, "i_chan_mode", &mut audio.i_chan_mode, &mut err);

    let mut ch_type = 0i32;
    json_object_to_integer(
        obj,
        "channel_type",
        &mut ch_type,
        &mut err,
        AudioChannelType::Bitmap as i32,
        AudioChannelType::Ambisonics as i32,
    );
    if !err {
        if let Some(t) = AudioChannelType::from_i32(ch_type) {
            audio.channel_type = t;
        } else {
            err = true;
        }
    }

    json_object_to_u32(
        obj,
        "i_bytes_per_frame",
        &mut audio.i_bytes_per_frame,
        &mut err,
    );
    json_object_to_u32(obj, "i_frame_length", &mut audio.i_frame_length, &mut err);
    json_object_to_u32(obj, "i_bitspersample", &mut audio.i_bitspersample, &mut err);
    json_object_to_u32(obj, "i_blockalign", &mut audio.i_blockalign, &mut err);
    json_object_to_u8(obj, "i_channels", &mut audio.i_channels, &mut err);

    *error |= err;
}

/// Deserializes `audio_replay_gain_t` (`fromJSON_audio_replay_gain`).
pub fn fromjson_audio_replay_gain(
    _sys: &mut SerdesSys,
    obj: &JsonObject,
    ar: &mut AudioReplayGain,
    error: &mut bool,
) {
    let mut err = false;

    json_array_boolean_load(obj, "pb_peak", &mut err, &mut ar.pb_peak);
    // Upstream `fromjson.c` lines 523 & 527 pass `[-FLT_MIN, FLT_MAX]`.
    json_array_f32_load(
        obj,
        "pf_peak",
        &mut err,
        &mut ar.pf_peak,
        -(f32::MIN_POSITIVE as f64),
        f32::MAX as f64,
    );
    json_array_boolean_load(obj, "pb_gain", &mut err, &mut ar.pb_gain);
    json_array_f32_load(
        obj,
        "pf_gain",
        &mut err,
        &mut ar.pf_gain,
        -(f32::MIN_POSITIVE as f64),
        f32::MAX as f64,
    );

    *error |= err;
}

/// Deserializes `video_palette_t *` (`fromJSON_video_palette`).
pub fn fromjson_video_palette(
    _sys: &mut SerdesSys,
    obj: &JsonObject,
    palette: &mut Option<Box<VideoPalette>>,
    error: &mut bool,
) {
    let mut err = false;
    let mut p = Box::new(VideoPalette::default());

    json_object_to_i32(obj, "i_entries", &mut p.i_entries, &mut err);

    if let Some(arr) = obj.get_array("palette") {
        let mut i = 0usize;
        for v in arr {
            let JsonValue::Array(sub_arr) = v else {
                continue;
            };
            if i >= VIDEO_PALETTE_COLORS_MAX {
                err = true;
                break;
            }
            for (j, subv) in sub_arr.iter().enumerate() {
                match subv {
                    JsonValue::Number(n)
                        if *n >= 0.0 && *n <= 255.0 && j < 4 && !n.is_nan() =>
                    {
                        p.palette[i][j] = *n as u8;
                    }
                    _ => {
                        err = true;
                        break;
                    }
                }
            }
            if err {
                break;
            }
            i += 1;
        }
    } else {
        err = true;
    }

    if !err {
        *palette = Some(p);
    }
    *error |= err;
}

/// Deserializes `video_format_t` (`fromJSON_video_format`).
pub fn fromjson_video_format(
    sys: &mut SerdesSys,
    obj: &JsonObject,
    video: &mut VideoFormat,
    error: &mut bool,
) {
    let mut err = false;

    let mut chroma: Option<String> = None;
    json_object_to_string(obj, "i_chroma", &mut chroma, &mut err);
    video.i_chroma = chroma
        .as_deref()
        .map(vlc_fourcc_from_char)
        .unwrap_or(VLC_CODEC_UNKNOWN);

    json_object_to_u32(obj, "i_width", &mut video.i_width, &mut err);
    json_object_to_u32(obj, "i_height", &mut video.i_height, &mut err);
    json_object_to_u32(obj, "i_x_offset", &mut video.i_x_offset, &mut err);
    json_object_to_u32(obj, "i_y_offset", &mut video.i_y_offset, &mut err);
    json_object_to_u32(obj, "i_visible_width", &mut video.i_visible_width, &mut err);
    json_object_to_u32(
        obj,
        "i_visible_height",
        &mut video.i_visible_height,
        &mut err,
    );
    json_object_to_u32(obj, "i_sar_num", &mut video.i_sar_num, &mut err);
    json_object_to_u32(obj, "i_sar_den", &mut video.i_sar_den, &mut err);
    json_object_to_u32(obj, "i_frame_rate", &mut video.i_frame_rate, &mut err);
    json_object_to_u32(
        obj,
        "i_frame_rate_base",
        &mut video.i_frame_rate_base,
        &mut err,
    );

    video.p_palette = None;
    json_object_from_name(
        sys,
        obj,
        "p_palette",
        &mut video.p_palette,
        &mut err,
        true,
        fromjson_video_palette,
    );

    let mut enum_val = 0i32;
    json_object_to_integer(
        obj,
        "orientation",
        &mut enum_val,
        &mut err,
        VideoOrientation::TopLeft as i32,
        VideoOrientation::RightBottom as i32,
    );
    if !err {
        if let Some(v) = VideoOrientation::from_i32(enum_val) {
            video.orientation = v;
        } else {
            err = true;
        }
    }

    json_object_to_integer(
        obj,
        "primaries",
        &mut enum_val,
        &mut err,
        VideoColorPrimaries::Undef as i32,
        VideoColorPrimaries::Fcc1953 as i32,
    );
    if !err {
        if let Some(v) = VideoColorPrimaries::from_i32(enum_val) {
            video.primaries = v;
        } else {
            err = true;
        }
    }

    json_object_to_integer(
        obj,
        "transfer",
        &mut enum_val,
        &mut err,
        VideoTransferFunc::Undef as i32,
        VideoTransferFunc::Hlg as i32,
    );
    if !err {
        if let Some(v) = VideoTransferFunc::from_i32(enum_val) {
            video.transfer = v;
        } else {
            err = true;
        }
    }

    json_object_to_integer(
        obj,
        "space",
        &mut enum_val,
        &mut err,
        VideoColorSpace::Undef as i32,
        VideoColorSpace::Bt2020 as i32,
    );
    if !err {
        if let Some(v) = VideoColorSpace::from_i32(enum_val) {
            video.space = v;
        } else {
            err = true;
        }
    }

    json_object_to_integer(
        obj,
        "color_range",
        &mut enum_val,
        &mut err,
        VideoColorRange::Undef as i32,
        VideoColorRange::Limited as i32,
    );
    if !err {
        if let Some(v) = VideoColorRange::from_i32(enum_val) {
            video.color_range = v;
        } else {
            err = true;
        }
    }

    json_object_to_integer(
        obj,
        "chroma_location",
        &mut enum_val,
        &mut err,
        VideoChromaLocation::Undef as i32,
        VideoChromaLocation::BottomCenter as i32,
    );
    if !err {
        if let Some(v) = VideoChromaLocation::from_i32(enum_val) {
            video.chroma_location = v;
        } else {
            err = true;
        }
    }

    json_object_to_integer(
        obj,
        "multiview_mode",
        &mut enum_val,
        &mut err,
        VideoMultiviewMode::Mode2D as i32,
        VideoMultiviewMode::StereoCheckerboard as i32,
    );
    if !err {
        if let Some(v) = VideoMultiviewMode::from_i32(enum_val) {
            video.multiview_mode = v;
        } else {
            err = true;
        }
    }

    json_object_to_boolean(
        obj,
        "b_multiview_right_eye_first",
        &mut video.b_multiview_right_eye_first,
        &mut err,
    );

    json_object_to_integer(
        obj,
        "projection_mode",
        &mut enum_val,
        &mut err,
        VideoProjectionMode::Rectangular as i32,
        VideoProjectionMode::CubemapLayoutStandard as i32,
    );
    if !err {
        if let Some(v) = VideoProjectionMode::from_i32(enum_val) {
            video.projection_mode = v;
        } else {
            err = true;
        }
    }

    if let Some(subobj) = obj.get_object("pose") {
        if !err {
            json_object_to_float(subobj, "yaw", &mut video.pose.yaw, &mut err);
            json_object_to_float(subobj, "pitch", &mut video.pose.pitch, &mut err);
            json_object_to_float(subobj, "roll", &mut video.pose.roll, &mut err);
            json_object_to_float(subobj, "fov", &mut video.pose.fov, &mut err);
        }
    } else {
        err = true;
    }

    if let Some(subobj) = obj.get_object("mastering") {
        if !err {
            json_array_integer_load(
                subobj,
                "primaries",
                &mut err,
                &mut video.mastering.primaries,
                0.0,
                u16::MAX as f64,
                |n| n as u16,
            );
            json_array_integer_load(
                subobj,
                "white_point",
                &mut err,
                &mut video.mastering.white_point,
                0.0,
                u16::MAX as f64,
                |n| n as u16,
            );
            json_object_to_u32(
                subobj,
                "max_luminance",
                &mut video.mastering.max_luminance,
                &mut err,
            );
            json_object_to_u32(
                subobj,
                "min_luminance",
                &mut video.mastering.min_luminance,
                &mut err,
            );
        }
    } else {
        err = true;
    }

    if let Some(subobj) = obj.get_object("lighting") {
        if !err {
            json_object_to_u16(subobj, "MaxCLL", &mut video.lighting.max_cll, &mut err);
            json_object_to_u16(subobj, "MaxFALL", &mut video.lighting.max_fall, &mut err);
        }
    } else {
        err = true;
    }

    if let Some(subobj) = obj.get_object("dovi") {
        if !err {
            json_object_to_u8(
                subobj,
                "version_major",
                &mut video.dovi.version_major,
                &mut err,
            );
            json_object_to_u8(
                subobj,
                "version_minor",
                &mut video.dovi.version_minor,
                &mut err,
            );

            let mut tmp = 0i32;
            if !json_object_to_integer(subobj, "profile", &mut tmp, &mut err, 0, (1 << 7) - 1) {
                video.dovi.profile = tmp as u8;
            }
            if !json_object_to_integer(subobj, "level", &mut tmp, &mut err, 0, (1 << 6) - 1) {
                video.dovi.level = tmp as u8;
            }
            if !json_object_to_integer(subobj, "rpu_present", &mut tmp, &mut err, 0, 1) {
                video.dovi.rpu_present = tmp as u8;
            }
            if !json_object_to_integer(subobj, "el_present", &mut tmp, &mut err, 0, 1) {
                video.dovi.el_present = tmp as u8;
            }
            if !json_object_to_integer(subobj, "bl_present", &mut tmp, &mut err, 0, 1) {
                video.dovi.bl_present = tmp as u8;
            }
            if !json_object_to_integer(
                subobj,
                "bl_signal_compatibility_id",
                &mut tmp,
                &mut err,
                0,
                (1 << 4) - 1,
            ) {
                video.dovi.bl_signal_compatibility_id = tmp as u8;
            }
            if !json_object_to_integer(
                subobj,
                "md_compression",
                &mut tmp,
                &mut err,
                0,
                (1 << 2) - 1,
            ) {
                video.dovi.md_compression = tmp as u8;
            }
        }
    } else {
        err = true;
    }

    json_object_to_u32(
        obj,
        "i_cubemap_padding",
        &mut video.i_cubemap_padding,
        &mut err,
    );

    *error |= err;
}

/// Deserializes `subs_format_t` (`fromJSON_subs_format`).
pub fn fromjson_subs_format(
    _sys: &mut SerdesSys,
    obj: &JsonObject,
    sub: &mut SubsFormat,
    error: &mut bool,
) {
    let mut err = false;

    json_object_to_string(obj, "psz_encoding", &mut sub.psz_encoding, &mut err);

    if let Some(subobj) = obj.get_object("spu") {
        if !err {
            json_object_to_u32(
                subobj,
                "i_original_frame_width",
                &mut sub.spu.i_original_frame_width,
                &mut err,
            );
            json_object_to_u32(
                subobj,
                "i_original_frame_height",
                &mut sub.spu.i_original_frame_height,
                &mut err,
            );
            json_array_integer_load(
                subobj,
                "palette",
                &mut err,
                &mut sub.spu.palette,
                0.0,
                u32::MAX as f64,
                |n| n as u32,
            );
            json_object_to_boolean(subobj, "b_palette", &mut sub.spu.b_palette, &mut err);
        }
    } else {
        err = true;
    }

    if let Some(subobj) = obj.get_object("dvb") {
        if !err {
            json_object_to_i32(subobj, "i_id", &mut sub.dvb.i_id, &mut err);
        }
    } else {
        err = true;
    }

    if let Some(subobj) = obj.get_object("teletext") {
        if !err {
            json_object_to_u8(
                subobj,
                "i_magazine",
                &mut sub.teletext.i_magazine,
                &mut err,
            );
            json_object_to_u8(subobj, "i_page", &mut sub.teletext.i_page, &mut err);
        }
    } else {
        err = true;
    }

    if let Some(subobj) = obj.get_object("cc") {
        if !err {
            json_object_to_u8(subobj, "i_channel", &mut sub.cc.i_channel, &mut err);
            json_object_to_i32(
                subobj,
                "i_reorder_depth",
                &mut sub.cc.i_reorder_depth,
                &mut err,
            );
        }
    } else {
        err = true;
    }

    *error |= err;
}

/// Deserializes `es_format_t` (`fromJSON_es_format`).
pub fn fromjson_es_format(
    sys: &mut SerdesSys,
    obj: &JsonObject,
    es: &mut EsFormat,
    error: &mut bool,
) {
    let mut err = false;

    let mut cat = 0i32;
    json_object_to_integer(obj, "i_cat", &mut cat, &mut err, 0, 4);
    if !err {
        es.i_cat = match cat {
            0 => EsCategory::Unknown,
            1 => EsCategory::Video,
            2 => EsCategory::Audio,
            3 => EsCategory::Spu,
            4 => EsCategory::Data,
            _ => {
                err = true;
                EsCategory::Unknown
            }
        };
    }

    let mut fourcc: Option<String> = None;
    json_object_to_string(obj, "i_codec", &mut fourcc, &mut err);
    es.i_codec = fourcc
        .as_deref()
        .map(vlc_fourcc_from_char)
        .unwrap_or(VLC_CODEC_UNKNOWN);

    fourcc = None;
    json_object_to_string(obj, "i_original_fourcc", &mut fourcc, &mut err);
    es.i_original_fourcc = fourcc
        .as_deref()
        .map(vlc_fourcc_from_char)
        .unwrap_or(VLC_CODEC_UNKNOWN);

    json_object_to_integer(obj, "i_id", &mut es.i_id, &mut err, -1, i32::MAX);
    json_object_to_integer(obj, "i_group", &mut es.i_group, &mut err, -1, i32::MAX);
    json_object_to_integer(obj, "i_priority", &mut es.i_priority, &mut err, -2, i32::MAX);
    json_object_to_string(obj, "psz_language", &mut es.psz_language, &mut err);
    json_object_to_string(obj, "psz_description", &mut es.psz_description, &mut err);

    let mut elvec_size: u32 = 0;
    json_object_to_u32(obj, "i_extra_languages", &mut elvec_size, &mut err);
    let mut el_vec: Vec<ExtraLanguages> = Vec::new();

    if let Some(arr) = obj.get_array("p_extra_languages") {
        for v in arr {
            let JsonValue::Object(subobj) = v else {
                continue;
            };
            let mut el = ExtraLanguages::default();
            json_object_to_string(subobj, "psz_language", &mut el.psz_language, &mut err);
            json_object_to_string(subobj, "psz_description", &mut el.psz_description, &mut err);
            if !err {
                el_vec.push(el);
            }
        }
    } else {
        err = true;
    }

    if elvec_size as usize == el_vec.len() {
        es.p_extra_languages = el_vec;
    } else {
        err = true;
    }

    match es.i_cat {
        EsCategory::Audio => {
            json_object_from_name(
                sys,
                obj,
                "audio",
                &mut es.audio,
                &mut err,
                false,
                fromjson_audio_format,
            );
            json_object_from_name(
                sys,
                obj,
                "audio_replay_gain",
                &mut es.audio_replay_gain,
                &mut err,
                false,
                fromjson_audio_replay_gain,
            );
        }
        EsCategory::Video => {
            json_object_from_name(
                sys,
                obj,
                "video",
                &mut es.video,
                &mut err,
                false,
                fromjson_video_format,
            );
        }
        EsCategory::Spu => {
            json_object_from_name(
                sys,
                obj,
                "subs",
                &mut es.subs,
                &mut err,
                false,
                fromjson_subs_format,
            );
        }
        EsCategory::Unknown | EsCategory::Data => {}
    }

    json_object_to_u32(obj, "i_bitrate", &mut es.i_bitrate, &mut err);
    json_object_to_i32(obj, "i_profile", &mut es.i_profile, &mut err);
    json_object_to_i32(obj, "i_level", &mut es.i_level, &mut err);
    json_object_to_boolean(obj, "b_packetized", &mut es.b_packetized, &mut err);

    *error |= err;
}

/// Deserializes `struct input_item_es` (`fromJSON_input_item_es`).
pub fn fromjson_input_item_es(
    sys: &mut SerdesSys,
    obj: &JsonObject,
    item_es: &mut InputItemEs,
    error: &mut bool,
) {
    let mut err = false;

    json_object_to_string(obj, "id", &mut item_es.id, &mut err);
    json_object_to_boolean(obj, "id_stable", &mut item_es.id_stable, &mut err);
    json_object_from_name(
        sys,
        obj,
        "es",
        &mut item_es.es,
        &mut err,
        false,
        fromjson_es_format,
    );

    *error |= err;
}

/// Deserializes `vlc_meta_t` (`fromJSON_meta`).
pub fn fromjson_meta(
    _sys: &mut SerdesSys,
    obj: &JsonObject,
    meta: &mut VlcMetaData,
    error: &mut bool,
) {
    let mut err = false;

    for meta_type in VlcMetaType::ALL {
        let Some(subobj) = obj.get_object(meta_type.json_key()) else {
            err = true;
            continue;
        };
        let mut p_val = VlcMetaPriority::Basic as i32;
        json_object_to_integer(
            subobj,
            "priority",
            &mut p_val,
            &mut err,
            VlcMetaPriority::Basic as i32,
            VlcMetaPriority::Inband as i32,
        );
        let mut val: Option<String> = None;
        json_object_to_string(subobj, "value", &mut val, &mut err);
        if !err {
            if let Some(priority) = VlcMetaPriority::from_i32(p_val) {
                meta.set_with_priority(meta_type, val.as_deref(), priority);
            } else {
                err = true;
            }
        }
    }

    if let Some(arr) = obj.get_array("extra_tags") {
        for v in arr {
            let JsonValue::Object(subobj) = v else {
                continue;
            };
            let mut key: Option<String> = None;
            json_object_to_string(subobj, "key", &mut key, &mut err);
            let mut value: Option<String> = None;
            json_object_to_string(subobj, "value", &mut value, &mut err);
            let mut p_val = VlcMetaPriority::Basic as i32;
            json_object_to_integer(
                subobj,
                "priority",
                &mut p_val,
                &mut err,
                VlcMetaPriority::Basic as i32,
                VlcMetaPriority::Inband as i32,
            );
            if !err {
                if let (Some(k), Some(priority)) = (key, VlcMetaPriority::from_i32(p_val)) {
                    meta.set_extra_with_priority(&k, value.as_deref(), priority);
                } else {
                    err = true;
                }
            }
        }
    } else {
        err = true;
    }

    let mut status = 0i32;
    json_object_to_i32(obj, "i_status", &mut status, &mut err);
    meta.i_status = status;

    *error |= err;
}

/// Deserializes `struct input_item_slave *` (`fromJSON_input_item_slave`).
pub fn fromjson_input_item_slave(
    _sys: &mut SerdesSys,
    obj: &JsonObject,
    slave: &mut Option<InputItemSlave>,
    error: &mut bool,
) {
    let mut err = false;

    let mut uri: Option<String> = None;
    json_object_to_string(obj, "psz_uri", &mut uri, &mut err);

    let mut i_type = SlaveType::Spu as i32;
    json_object_to_integer(
        obj,
        "i_type",
        &mut i_type,
        &mut err,
        SlaveType::Spu as i32,
        SlaveType::Generic as i32,
    );

    let mut i_priority = SlavePriority::MatchNone as i32;
    json_object_to_integer(
        obj,
        "i_priority",
        &mut i_priority,
        &mut err,
        SlavePriority::MatchNone as i32,
        SlavePriority::User as i32,
    );

    let mut b_forced = false;
    json_object_to_boolean(obj, "b_forced", &mut b_forced, &mut err);

    if !err {
        match (
            uri,
            SlaveType::from_i32(i_type),
            SlavePriority::from_i32(i_priority),
        ) {
            (Some(psz_uri), Some(t), Some(p)) => {
                *slave = Some(InputItemSlave {
                    i_type: t,
                    i_priority: p,
                    b_forced,
                    psz_uri,
                });
            }
            _ => {
                err = true;
            }
        }
    }

    *error |= err;
}

/// Deserializes `input_item_t *` (`fromJSON_input_item`).
pub fn fromjson_input_item(
    sys: &mut SerdesSys,
    obj: &JsonObject,
    item: &mut Option<Box<InputItem>>,
    error: &mut bool,
) {
    let mut err = false;
    let mut i = Box::new(InputItem::default());

    json_object_to_string(obj, "psz_name", &mut i.psz_name, &mut err);
    json_object_to_string(obj, "psz_uri", &mut i.psz_uri, &mut err);
    json_object_to_i64(obj, "i_duration", &mut i.i_duration, &mut err);

    if let Some(arr) = obj.get_array("es_vec") {
        for v in arr {
            let JsonValue::Object(subobj) = v else {
                continue;
            };
            let mut item_es = InputItemEs::default();
            fromjson_input_item_es(sys, subobj, &mut item_es, &mut err);
            if !err {
                i.es_vec.push(item_es);
            }
        }
    } else {
        err = true;
    }

    if !err {
        json_object_from_name(
            sys,
            obj,
            "p_meta",
            &mut i.p_meta,
            &mut err,
            false,
            fromjson_meta,
        );
    }

    if let Some(arr) = obj.get_array("pp_slaves") {
        for v in arr {
            let JsonValue::Object(subobj) = v else {
                continue;
            };
            let mut slave: Option<InputItemSlave> = None;
            fromjson_input_item_slave(sys, subobj, &mut slave, &mut err);
            if !err {
                if let Some(s) = slave {
                    i.pp_slaves.push(s);
                }
            }
        }
    } else {
        err = true;
    }

    let mut check = 0i32;
    json_object_to_i32(obj, "i_slaves", &mut check, &mut err);
    if check as usize != i.pp_slaves.len() {
        err = true;
    }

    let mut item_type = InputItemType::Unknown as i32;
    json_object_to_integer(
        obj,
        "i_type",
        &mut item_type,
        &mut err,
        InputItemType::Unknown as i32,
        ITEM_TYPE_NUMBER - 1,
    );
    if !err {
        if let Some(t) = InputItemType::from_i32(item_type) {
            i.i_type = t;
        } else {
            err = true;
        }
    }

    json_object_to_boolean(obj, "b_net", &mut i.b_net, &mut err);

    *error |= err;
    if !err {
        *item = Some(i);
    }
}

/// Deserializes `input_attachment_t *` (`fromJSON_input_attachment`).
pub fn fromjson_input_attachment(
    sys: &mut SerdesSys,
    obj: &JsonObject,
    attachment: &mut Option<InputAttachment>,
    error: &mut bool,
) {
    let mut err = false;

    let mut name: Option<String> = None;
    json_object_to_string(obj, "psz_name", &mut name, &mut err);
    let mut mime: Option<String> = None;
    json_object_to_string(obj, "psz_mime", &mut mime, &mut err);
    let mut description: Option<String> = None;
    json_object_to_string(obj, "psz_description", &mut description, &mut err);
    let mut i_data: u64 = 0;
    json_object_to_u64(obj, "i_data", &mut i_data, &mut err);
    let mut p_data: Option<String> = None;
    json_object_to_string(obj, "p_data", &mut p_data, &mut err);
    if p_data.is_some() {
        err = true;
    }

    if err {
        *error |= err;
        return;
    }

    let Ok(len) = usize::try_from(i_data) else {
        *error = true;
        return;
    };

    match sys.buf_read(len, false) {
        Ok(data) if data.len() == len => {
            *attachment = Some(InputAttachment {
                psz_name: name,
                psz_mime: mime,
                psz_description: description,
                data,
            });
        }
        Ok(_) => {
            *error = true;
        }
        Err(ret) => {
            sys.error = ret;
            *error = true;
        }
    }
}

/// Deserializes `input_item_node_t *` (`fromJSON_input_item_node`).
pub fn fromjson_input_item_node(
    sys: &mut SerdesSys,
    obj: &JsonObject,
    node: &mut Option<Box<InputItemNode>>,
    error: &mut bool,
) {
    let mut err = false;
    let mut item: Option<Box<InputItem>> = None;

    json_object_from_name(
        sys,
        obj,
        "p_item",
        &mut item,
        &mut err,
        true,
        fromjson_input_item,
    );
    let Some(item) = item.filter(|_| !err) else {
        *error = true;
        return;
    };

    let mut nd = Box::new(InputItemNode {
        p_item: *item,
        pp_children: Vec::new(),
    });

    let mut children = 0i32;
    json_object_to_i32(obj, "i_children", &mut children, &mut err);

    if let Some(arr) = obj.get_array("pp_children") {
        for v in arr {
            let JsonValue::Object(subobj) = v else {
                continue;
            };
            let mut child: Option<Box<InputItemNode>> = None;
            fromjson_input_item_node(sys, subobj, &mut child, &mut err);
            if err {
                break;
            }
            if let Some(c) = child {
                nd.pp_children.push(*c);
            }
        }
    } else {
        err = true;
    }

    if children < 0 || children as usize != nd.pp_children.len() {
        err = true;
    }

    *error |= err;
    if !err {
        *node = Some(nd);
    }
}

/// Deserializes a single `plane_t` (`fromJSON_plane`).
pub fn fromjson_plane(
    sys: &mut SerdesSys,
    obj: &JsonObject,
    p: &mut Plane,
    error: &mut bool,
) {
    let mut err = false;

    let mut lines = 0i32;
    json_object_to_i32(obj, "i_lines", &mut lines, &mut err);
    err |= lines != p.i_lines;

    let mut pitch = 0i32;
    json_object_to_i32(obj, "i_pitch", &mut pitch, &mut err);
    err |= pitch != p.i_pitch;

    let mut pixel_pitch = 0i32;
    json_object_to_i32(obj, "i_pixel_pitch", &mut pixel_pitch, &mut err);
    err |= pixel_pitch != p.i_pixel_pitch;

    let mut visible_lines = 0i32;
    json_object_to_i32(obj, "i_visible_lines", &mut visible_lines, &mut err);
    err |= visible_lines != p.i_visible_lines;

    let mut visible_pitch = 0i32;
    json_object_to_i32(obj, "i_visible_pitch", &mut visible_pitch, &mut err);
    err |= visible_pitch != p.i_visible_pitch;

    if err || lines < 0 || pitch < 0 {
        *error |= true;
        return;
    }

    let Some(size) = (lines as usize).checked_mul(pitch as usize) else {
        *error = true;
        return;
    };

    match sys.buf_read(size, false) {
        Ok(data) if data.len() == size => {
            if p.p_pixels.len() == data.len() {
                p.p_pixels.copy_from_slice(&data);
            } else {
                p.p_pixels = data;
            }
        }
        Ok(_) => {
            *error = true;
        }
        Err(ret) => {
            sys.error = ret;
            *error = true;
        }
    }
}

/// Deserializes `picture_t *` (`fromJSON_picture`).
pub fn fromjson_picture(
    sys: &mut SerdesSys,
    obj: &JsonObject,
    pic_out: &mut Option<Box<Picture>>,
    error: &mut bool,
) {
    let mut err = false;

    let mut fmt = VideoFormat::default();
    json_object_from_name(
        sys,
        obj,
        "format",
        &mut fmt,
        &mut err,
        false,
        fromjson_video_format,
    );
    if err {
        *error = true;
        return;
    }

    let Some(mut pic) = Picture::new_from_format(&fmt) else {
        *error = true;
        return;
    };

    if let Some(arr) = obj.get_array("p") {
        let mut i = 0usize;
        for v in arr {
            let JsonValue::Object(subobj) = v else {
                continue;
            };
            if i >= pic.p.len() {
                err = true;
                break;
            }
            fromjson_plane(sys, subobj, &mut pic.p[i], &mut err);
            if err {
                break;
            }
            i += 1;
        }
    } else {
        err = true;
    }

    json_object_to_i64(obj, "date", &mut pic.date, &mut err);
    json_object_to_boolean(obj, "b_force", &mut pic.b_force, &mut err);
    json_object_to_boolean(obj, "b_still", &mut pic.b_still, &mut err);
    json_object_to_boolean(obj, "b_progressive", &mut pic.b_progressive, &mut err);
    json_object_to_boolean(
        obj,
        "b_top_field_first",
        &mut pic.b_top_field_first,
        &mut err,
    );
    json_object_to_boolean(
        obj,
        "b_multiview_left_eye",
        &mut pic.b_multiview_left_eye,
        &mut err,
    );

    let mut nb_fields = 0u32;
    json_object_to_u32(obj, "i_nb_fields", &mut nb_fields, &mut err);
    err |= nb_fields != pic.i_nb_fields;

    if !err {
        *pic_out = Some(Box::new(pic));
    }
    *error |= err;
}

/// Deserializes `struct vlc_thumbnailer_output` (`fromJSON_vlc_thumbnailer_output`).
pub fn fromjson_vlc_thumbnailer_output(
    _sys: &mut SerdesSys,
    obj: &JsonObject,
    out: &mut VlcThumbnailerOutput,
    error: &mut bool,
) {
    let mut err = false;

    let mut fmt_val = VlcThumbnailerFormat::Png as i32;
    json_object_to_integer(
        obj,
        "format",
        &mut fmt_val,
        &mut err,
        VlcThumbnailerFormat::Png as i32,
        VlcThumbnailerFormat::Jpeg as i32,
    );
    if !err {
        if let Some(f) = VlcThumbnailerFormat::from_i32(fmt_val) {
            out.format = f;
        } else {
            err = true;
        }
    }

    json_object_to_i32(obj, "width", &mut out.width, &mut err);
    json_object_to_i32(obj, "height", &mut out.height, &mut err);
    json_object_to_boolean(obj, "crop", &mut out.crop, &mut err);
    json_object_to_u32(obj, "creat_mode", &mut out.creat_mode, &mut err);

    *error |= err;
}

/// Deserializes `struct vlc_preparser_msg_req` (`fromJSON_vlc_preparser_msg_req`).
pub fn fromjson_vlc_preparser_msg_req(
    sys: &mut SerdesSys,
    obj: &JsonObject,
    req: &mut VlcPreparserMsgReq,
    error: &mut bool,
) {
    let mut err = false;

    let mut req_type_val = 0i32;
    json_object_to_integer(
        obj,
        "type",
        &mut req_type_val,
        &mut err,
        VlcPreparserMsgReqType::Parse as i32,
        VlcPreparserMsgReqType::ThumbnailToFiles as i32,
    );
    if err {
        *error = true;
        return;
    }
    let Some(req_type) = VlcPreparserMsgReqType::from_i32(req_type_val) else {
        *error = true;
        return;
    };
    req.req_type = req_type;

    if req.req_type == VlcPreparserMsgReqType::Parse {
        json_object_to_i32(obj, "options", &mut req.options, &mut err);
    } else {
        if req.req_type == VlcPreparserMsgReqType::ThumbnailToFiles {
            if let Some(arr) = obj.get_array("outputs") {
                for v in arr {
                    let JsonValue::Object(subobj) = v else {
                        err = true;
                        break;
                    };
                    let mut ptr: Option<String> = None;
                    json_object_to_string(subobj, "file_path", &mut ptr, &mut err);
                    if !err {
                        if let Some(p) = ptr {
                            req.outputs_path.push(p);
                        } else {
                            err = true;
                            break;
                        }
                    }
                }
            } else {
                err = true;
            }

            if let Some(arr) = obj.get_array("outputs") {
                for v in arr {
                    let JsonValue::Object(subobj) = v else {
                        err = true;
                        break;
                    };
                    let mut out = VlcThumbnailerOutput::default();
                    fromjson_vlc_thumbnailer_output(sys, subobj, &mut out, &mut err);
                    let idx = req.outputs.len();
                    if idx >= req.outputs_path.len() {
                        err = true;
                        break;
                    }
                    if !err {
                        out.file_path = Some(req.outputs_path[idx].clone());
                        req.outputs.push(out);
                    }
                }
            } else {
                err = true;
            }
        }

        let mut seek_type_val = VlcThumbnailerSeekType::None as i32;
        json_object_to_integer(
            obj,
            "seek.type",
            &mut seek_type_val,
            &mut err,
            VlcThumbnailerSeekType::None as i32,
            VlcThumbnailerSeekType::Pos as i32,
        );
        if !err {
            if let Some(st) = VlcThumbnailerSeekType::from_i32(seek_type_val) {
                req.arg.seek.seek_type = st;
            } else {
                err = true;
            }
        }

        if req.arg.seek.seek_type == VlcThumbnailerSeekType::Time {
            json_object_to_i64(obj, "seek.time", &mut req.arg.seek.time, &mut err);
        } else if req.arg.seek.seek_type == VlcThumbnailerSeekType::Pos {
            json_object_to_double(obj, "seek.pos", &mut req.arg.seek.pos, &mut err);
        }

        let mut seek_speed_val = VlcThumbnailerSeekSpeed::Precise as i32;
        json_object_to_integer(
            obj,
            "seek.speed",
            &mut seek_speed_val,
            &mut err,
            VlcThumbnailerSeekSpeed::Precise as i32,
            VlcThumbnailerSeekSpeed::Fast as i32,
        );
        if !err {
            if let Some(sp) = VlcThumbnailerSeekSpeed::from_i32(seek_speed_val) {
                req.arg.seek.speed = sp;
            } else {
                err = true;
            }
        }

        json_object_to_boolean(obj, "hw_dec", &mut req.arg.hw_dec, &mut err);
    }

    json_object_to_string(obj, "uri", &mut req.uri, &mut err);
    *error |= err;
}

/// Deserializes `struct vlc_preparser_msg_res` (`fromJSON_vlc_preparser_msg_res`).
pub fn fromjson_vlc_preparser_msg_res(
    sys: &mut SerdesSys,
    obj: &JsonObject,
    res: &mut VlcPreparserMsgRes,
    error: &mut bool,
) {
    let mut err = false;

    let mut res_type_val = 0i32;
    json_object_to_integer(
        obj,
        "type",
        &mut res_type_val,
        &mut err,
        VlcPreparserMsgReqType::Parse as i32,
        VlcPreparserMsgReqType::ThumbnailToFiles as i32,
    );
    let Some(res_type) = VlcPreparserMsgReqType::from_i32(res_type_val).filter(|_| !err) else {
        *error = true;
        return;
    };
    res.res_type = res_type;

    match res.res_type {
        VlcPreparserMsgReqType::Parse => {
            if let Some(arr) = obj.get_array("attachments") {
                for v in arr {
                    let JsonValue::Object(subobj) = v else {
                        err = true;
                        break;
                    };
                    let mut a: Option<InputAttachment> = None;
                    fromjson_input_attachment(sys, subobj, &mut a, &mut err);
                    if !err {
                        if let Some(att) = a {
                            res.attachments.push(att);
                        }
                    }
                }
            } else {
                err = true;
            }
            json_object_from_name(
                sys,
                obj,
                "subtree",
                &mut res.subtree,
                &mut err,
                true,
                fromjson_input_item_node,
            );
        }
        VlcPreparserMsgReqType::Thumbnail => {
            json_object_from_name(
                sys,
                obj,
                "pic",
                &mut res.pic,
                &mut err,
                true,
                fromjson_picture,
            );
        }
        VlcPreparserMsgReqType::ThumbnailToFiles => {
            if let Some(arr) = obj.get_array("result") {
                for v in arr {
                    let JsonValue::Boolean(b) = v else {
                        err = true;
                        break;
                    };
                    res.result.push(*b);
                }
            } else {
                err = true;
            }
        }
    }

    json_object_to_i32(obj, "status", &mut res.status, &mut err);
    json_object_from_name(
        sys,
        obj,
        "item",
        &mut res.item,
        &mut err,
        true,
        fromjson_input_item,
    );

    *error |= err;
}

/// Deserializes a full `vlc_preparser_msg` (`fromJSON_vlc_preparser_msg`).
///
/// Matches the upstream C return convention: returns `false` on success and
/// `true` on error (cleaning `msg` on error).
pub fn fromjson_vlc_preparser_msg(
    sys: &mut SerdesSys,
    msg: &mut VlcPreparserMsg,
    obj: &JsonObject,
) -> bool {
    let mut err = false;

    let mut msg_type_val = 0i32;
    json_object_to_integer(
        obj,
        "type",
        &mut msg_type_val,
        &mut err,
        VlcPreparserMsgType::Req as i32,
        VlcPreparserMsgType::Res as i32,
    );

    let mut req_type_val = 0i32;
    json_object_to_integer(
        obj,
        "req_type",
        &mut req_type_val,
        &mut err,
        VlcPreparserMsgReqType::Parse as i32,
        VlcPreparserMsgReqType::ThumbnailToFiles as i32,
    );

    let (Some(msg_type), Some(req_type)) = (
        VlcPreparserMsgType::from_i32(msg_type_val),
        VlcPreparserMsgReqType::from_i32(req_type_val),
    ) else {
        msg.clean();
        return true;
    };

    *msg = VlcPreparserMsg::init(msg_type, req_type);

    match &mut msg.payload {
        VlcPreparserMsgPayload::Req(req) => {
            json_object_from_name(
                sys,
                obj,
                "req",
                req,
                &mut err,
                false,
                fromjson_vlc_preparser_msg_req,
            );
        }
        VlcPreparserMsgPayload::Res(res) => {
            json_object_from_name(
                sys,
                obj,
                "res",
                res,
                &mut err,
                false,
                fromjson_vlc_preparser_msg_res,
            );
        }
    }

    if err {
        msg.clean();
    }
    err
}

/// Idiomatic Rust wrapper around `fromjson_vlc_preparser_msg`.
pub fn decode_preparser_msg(sys: &mut SerdesSys, obj: &JsonObject) -> VlcResult<VlcPreparserMsg> {
    let mut msg = VlcPreparserMsg::default();
    if fromjson_vlc_preparser_msg(sys, &mut msg, obj) {
        Err(VlcError::InvalidArg(
            "failed to deserialize vlc_preparser_msg from JSON".to_owned(),
        ))
    } else {
        Ok(msg)
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn make_meta_json() -> JsonObject {
        let mut obj = JsonObject::new();
        for key in VlcMetaType::ALL.iter().map(|t| t.json_key()) {
            let mut entry = JsonObject::new();
            entry.insert("priority", JsonValue::Number(0.0));
            if key == "Title" {
                entry.insert("value", JsonValue::String("Sample Track".to_owned()));
            } else {
                entry.insert("value", JsonValue::Null);
            }
            obj.insert(key, JsonValue::Object(entry));
        }
        let mut extra = JsonObject::new();
        extra.insert("key", JsonValue::String("custom_tag".to_owned()));
        extra.insert("value", JsonValue::String("custom_val".to_owned()));
        extra.insert("priority", JsonValue::Number(2.0));
        obj.insert("extra_tags", JsonValue::Array(vec![JsonValue::Object(extra)]));
        obj.insert("i_status", JsonValue::Number(1.0));
        obj
    }

    #[test]
    fn fourcc_from_char_handles_ascii_and_hex_escapes() {
        assert_eq!(vlc_fourcc_from_char("h264"), VlcFourcc::from_bytes(*b"h264"));
        assert_eq!(
            vlc_fourcc_from_char(r"I4\x32\x30"),
            VlcFourcc::from_bytes(*b"I420")
        );
        assert_eq!(vlc_fourcc_from_char("ab"), VlcFourcc::from_bytes([b'a', b'b', 0, 0]));
        assert_eq!(vlc_fourcc_from_char("too_long"), VLC_CODEC_UNKNOWN);
        assert_eq!(vlc_fourcc_from_char(r"a\xZZ"), VLC_CODEC_UNKNOWN);
        assert_eq!(vlc_fourcc_from_char(r"a\q12"), VLC_CODEC_UNKNOWN);
    }

    #[test]
    fn decode_parse_request_and_thumbnail_to_files_request() {
        let mut sys = SerdesSys::new(false, Vec::new());

        let mut req_obj = JsonObject::new();
        req_obj.insert("type", JsonValue::Number(0.0));
        req_obj.insert("options", JsonValue::Number(0x1000 as f64));
        req_obj.insert("uri", JsonValue::String("file:///tmp/movie.mkv".to_owned()));

        let mut root = JsonObject::new();
        root.insert("type", JsonValue::Number(0.0));
        root.insert("req_type", JsonValue::Number(0.0));
        root.insert("req", JsonValue::Object(req_obj));

        let msg = decode_preparser_msg(&mut sys, &root).expect("parse request should decode");
        assert_eq!(msg.msg_type, VlcPreparserMsgType::Req);
        assert_eq!(msg.req_type, VlcPreparserMsgReqType::Parse);
        match msg.payload {
            VlcPreparserMsgPayload::Req(r) => {
                assert_eq!(r.options, 0x1000);
                assert_eq!(r.uri.as_deref(), Some("file:///tmp/movie.mkv"));
            }
            _ => panic!("expected request payload"),
        }

        // ThumbnailToFiles request with seek time as stringified int64
        let mut out_obj = JsonObject::new();
        out_obj.insert("file_path", JsonValue::String("/tmp/thumb.png".to_owned()));
        out_obj.insert("format", JsonValue::Number(0.0));
        out_obj.insert("width", JsonValue::Number(320.0));
        out_obj.insert("height", JsonValue::Number(180.0));
        out_obj.insert("crop", JsonValue::Boolean(true));
        out_obj.insert("creat_mode", JsonValue::Number(0o644 as f64));

        let mut thumb_req = JsonObject::new();
        thumb_req.insert("type", JsonValue::Number(2.0));
        thumb_req.insert("outputs", JsonValue::Array(vec![JsonValue::Object(out_obj)]));
        thumb_req.insert("seek.type", JsonValue::Number(1.0));
        thumb_req.insert("seek.time", JsonValue::String("5000000".to_owned()));
        thumb_req.insert("seek.speed", JsonValue::Number(1.0));
        thumb_req.insert("hw_dec", JsonValue::Boolean(false));
        thumb_req.insert("uri", JsonValue::String("file:///tmp/movie.mkv".to_owned()));

        let mut thumb_root = JsonObject::new();
        thumb_root.insert("type", JsonValue::Number(0.0));
        thumb_root.insert("req_type", JsonValue::Number(2.0));
        thumb_root.insert("req", JsonValue::Object(thumb_req));

        let thumb_msg =
            decode_preparser_msg(&mut sys, &thumb_root).expect("thumbnail req should decode");
        match thumb_msg.payload {
            VlcPreparserMsgPayload::Req(r) => {
                assert_eq!(r.arg.seek.time, 5_000_000);
                assert_eq!(r.arg.seek.speed, VlcThumbnailerSeekSpeed::Fast);
                assert_eq!(r.outputs.len(), 1);
                assert_eq!(r.outputs[0].file_path.as_deref(), Some("/tmp/thumb.png"));
                assert_eq!(r.outputs[0].width, 320);
                assert!(r.outputs[0].crop);
            }
            _ => panic!("expected request payload"),
        }
    }

    #[test]
    fn decode_parse_response_with_attachment_and_item() {
        let payload = b"PNGDATA!".to_vec();
        let mut sys = SerdesSys::new(true, payload.clone());

        let mut att = JsonObject::new();
        att.insert("psz_name", JsonValue::String("cover.png".to_owned()));
        att.insert("psz_mime", JsonValue::String("image/png".to_owned()));
        att.insert("psz_description", JsonValue::Null);
        att.insert("i_data", JsonValue::Number(payload.len() as f64));
        att.insert("p_data", JsonValue::Null);

        let mut item = JsonObject::new();
        item.insert("psz_name", JsonValue::String("Track 1".to_owned()));
        item.insert("psz_uri", JsonValue::String("file:///track1.mp3".to_owned()));
        item.insert("i_duration", JsonValue::String("123456789".to_owned()));
        item.insert("es_vec", JsonValue::Array(Vec::new()));
        item.insert("p_meta", JsonValue::Object(make_meta_json()));
        item.insert("pp_slaves", JsonValue::Array(Vec::new()));
        item.insert("i_slaves", JsonValue::Number(0.0));
        item.insert("i_type", JsonValue::Number(1.0));
        item.insert("b_net", JsonValue::Boolean(false));

        let mut res_obj = JsonObject::new();
        res_obj.insert("type", JsonValue::Number(0.0));
        res_obj.insert("attachments", JsonValue::Array(vec![JsonValue::Object(att)]));
        res_obj.insert("subtree", JsonValue::Null);
        res_obj.insert("status", JsonValue::Number(0.0));
        res_obj.insert("item", JsonValue::Object(item));

        let mut root = JsonObject::new();
        root.insert("type", JsonValue::Number(1.0));
        root.insert("req_type", JsonValue::Number(0.0));
        root.insert("res", JsonValue::Object(res_obj));

        let msg = decode_preparser_msg(&mut sys, &root).expect("parse response should decode");
        match msg.payload {
            VlcPreparserMsgPayload::Res(r) => {
                assert_eq!(r.status, 0);
                assert_eq!(r.attachments.len(), 1);
                assert_eq!(r.attachments[0].data, payload);
                let parsed_item = r.item.expect("item should exist");
                assert_eq!(parsed_item.i_duration, 123_456_789);
                assert_eq!(parsed_item.i_type, InputItemType::File);
                assert_eq!(parsed_item.p_meta.meta.get("Title"), Some("Sample Track"));
                assert_eq!(parsed_item.p_meta.i_status, 1);
            }
            _ => panic!("expected response payload"),
        }
    }

    #[test]
    fn rejects_invalid_non_integer_and_truncated_attachment() {
        let mut obj = JsonObject::new();
        obj.insert("val", JsonValue::Number(1.5));
        let mut n = 0i32;
        let mut err = false;
        assert!(json_object_to_integer(&obj, "val", &mut n, &mut err, 0, 10));

        // Truncated attachment buffer must return an error
        let mut sys = SerdesSys::new(true, vec![1, 2, 3]);
        let mut att_obj = JsonObject::new();
        att_obj.insert("psz_name", JsonValue::String("a.bin".to_owned()));
        att_obj.insert("psz_mime", JsonValue::String("application/octet-stream".to_owned()));
        att_obj.insert("psz_description", JsonValue::Null);
        att_obj.insert("i_data", JsonValue::Number(10.0));
        att_obj.insert("p_data", JsonValue::Null);

        let mut att = None;
        let mut att_err = false;
        fromjson_input_attachment(&mut sys, &att_obj, &mut att, &mut att_err);
        assert!(att_err);
        assert!(att.is_none());
    }
}
