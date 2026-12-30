//! Pure-Rust port of `videolan/vlc` `modules/misc/preparser_serializer/json/tojson.c`.
//!
//! Upstream provenance:
//! - Source: `modules/misc/preparser_serializer/json/tojson.c`
//! - License: LGPL-2.1-or-later
//! - Copyright © 2025 Videolabs, VideoLAN and VLC authors
//! - Original author: Gabriel Lafond Thenaille <gabriel@videolabs.io>
//!
//! Serializes VLC preparser IPC messages (`vlc_preparser_msg`), input items,
//! metadata, ES formats (audio/video/subtitles), pictures/planes, attachments,
//! and thumbnailer requests/responses to JSON (with optional out-of-band binary
//! attachment/pixel buffer accumulation via `SerdesSys::bin_data`).

#![allow(dead_code)]

use crate::prelude::*;

/// Maximum number of replay-gain entries (`AUDIO_REPLAY_GAIN_MAX`: track=0, album=1).
pub const AUDIO_REPLAY_GAIN_MAX: usize = 2;

/// Maximum number of colors in a video palette (`VIDEO_PALETTE_COLORS_MAX`).
pub const VIDEO_PALETTE_COLORS_MAX: usize = 256;

/// Number of CLUT palette entries in SPU subtitles (`VIDEO_PALETTE_CLUT_COUNT`).
pub const VIDEO_PALETTE_CLUT_COUNT: usize = 16;

/// Maximum integer representable without precision loss in IEEE-754 double / JSON (`2^53 - 1`).
pub const JSON_MAX_SAFE_INT: i64 = (1_i64 << 53) - 1;

/// Metadata priority (`vlc_meta_priority_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
#[repr(i32)]
pub enum VlcMetaPriority {
    #[default]
    Basic = 0,
    Playlist = 1,
    Inband = 2,
}

/// Standard VLC metadata keys (`vlc_meta_type_t`), in the exact JSON serialization order
/// used by `toJSON_meta` in `tojson.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(usize)]
pub enum VlcMetaType {
    Title = 0,
    Artist = 1,
    AlbumArtist = 2,
    Genre = 3,
    Copyright = 4,
    Album = 5,
    TrackNumber = 6,
    Description = 7,
    Rating = 8,
    Date = 9,
    Setting = 10,
    Url = 11,
    Language = 12,
    NowPlaying = 13,
    EsNowPlaying = 14,
    Publisher = 15,
    EncodedBy = 16,
    ArtworkUrl = 17,
    TrackId = 18,
    TrackTotal = 19,
    Director = 20,
    Season = 21,
    Episode = 22,
    ShowName = 23,
    Actors = 24,
    DiscNumber = 25,
    DiscTotal = 26,
    Compilation = 27,
}

impl VlcMetaType {
    /// All 28 standard metadata fields in the exact order emitted by `toJSON_meta`.
    pub const ALL: [(Self, &'static str); 28] = [
        (Self::Title, "Title"),
        (Self::Artist, "Artist"),
        (Self::AlbumArtist, "AlbumArtist"),
        (Self::Genre, "Genre"),
        (Self::Copyright, "Copyright"),
        (Self::Album, "Album"),
        (Self::TrackNumber, "TrackNumber"),
        (Self::Description, "Description"),
        (Self::Rating, "Rating"),
        (Self::Date, "Date"),
        (Self::Setting, "Setting"),
        (Self::Url, "URL"),
        (Self::Language, "Language"),
        (Self::NowPlaying, "NowPlaying"),
        (Self::EsNowPlaying, "ESNowPlaying"),
        (Self::Publisher, "Publisher"),
        (Self::EncodedBy, "EncodedBy"),
        (Self::ArtworkUrl, "ArtworkURL"),
        (Self::TrackId, "TrackID"),
        (Self::TrackTotal, "TrackTotal"),
        (Self::Director, "Director"),
        (Self::Season, "Season"),
        (Self::Episode, "Episode"),
        (Self::ShowName, "ShowName"),
        (Self::Actors, "Actors"),
        (Self::DiscNumber, "DiscNumber"),
        (Self::DiscTotal, "DiscTotal"),
        (Self::Compilation, "Compilation"),
    ];
}

/// Thumbnailer seek type (`vlc_thumbnailer_arg::seek::type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcThumbnailerSeekType {
    #[default]
    None = 0,
    Time = 1,
    Pos = 2,
}

/// Thumbnailer seek speed (`vlc_thumbnailer_arg::seek::speed`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcThumbnailerSeekSpeed {
    #[default]
    Precise = 0,
    Fast = 1,
}

/// Thumbnailer output image format (`enum vlc_thumbnailer_format`).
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

/// Preparser IPC request type (`enum vlc_preparser_msg_req_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcPreparserMsgReqType {
    #[default]
    Parse = 0,
    Thumbnail = 1,
    ThumbnailToFiles = 2,
}

/// Preparser IPC top-level message type (`vlc_preparser_msg::type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcPreparserMsgType {
    #[default]
    Req = 0,
    Res = 1,
}

/// Input item type (`enum input_item_type_e`).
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

/// Extra language description (`extra_languages_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtraLanguages {
    pub psz_language: Option<String>,
    pub psz_description: Option<String>,
}

/// Audio format description (`audio_format_t`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct AudioFormat {
    pub i_format: u32,
    pub i_rate: u32,
    pub i_physical_channels: u16,
    pub i_chan_mode: u16,
    pub channel_type: u32,
    pub i_bytes_per_frame: u32,
    pub i_frame_length: u32,
    pub i_bitspersample: u32,
    pub i_blockalign: u32,
    pub i_channels: u8,
}

/// Audio replay gain (`audio_replay_gain_t`).
#[derive(Debug, Copy, Clone, Default, PartialEq)]
pub struct AudioReplayGain {
    pub pb_peak: [bool; AUDIO_REPLAY_GAIN_MAX],
    pub pf_peak: [f32; AUDIO_REPLAY_GAIN_MAX],
    pub pb_gain: [bool; AUDIO_REPLAY_GAIN_MAX],
    pub pf_gain: [f32; AUDIO_REPLAY_GAIN_MAX],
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
            palette: [[0; 4]; VIDEO_PALETTE_COLORS_MAX],
        }
    }
}

/// Viewpoint pose (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

impl Default for VlcViewpoint {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: 80.0,
        }
    }
}

/// Mastering display color volume (`video_format_t::mastering`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct VideoMastering {
    pub primaries: [u16; 6],
    pub white_point: [u16; 2],
    pub max_luminance: u32,
    pub min_luminance: u32,
}

/// Content light level (`video_format_t::lighting`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct VideoLighting {
    pub max_cll: u16,
    pub max_fall: u16,
}

/// Dolby Vision metadata (`video_format_t::dovi`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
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

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, Default, PartialEq)]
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
    pub p_palette: Option<VideoPalette>,
    pub orientation: u32,
    pub primaries: u32,
    pub transfer: u32,
    pub space: u32,
    pub color_range: u32,
    pub chroma_location: u32,
    pub multiview_mode: u32,
    pub b_multiview_right_eye_first: bool,
    pub projection_mode: u32,
    pub pose: VlcViewpoint,
    pub mastering: VideoMastering,
    pub lighting: VideoLighting,
    pub dovi: VideoDovi,
    pub i_cubemap_padding: u32,
}

/// SPU subtitle details (`subs_format_t::spu`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct SubsSpu {
    pub i_original_frame_width: u32,
    pub i_original_frame_height: u32,
    pub palette: [u32; VIDEO_PALETTE_CLUT_COUNT],
    pub b_palette: bool,
}

/// DVB subtitle details (`subs_format_t::dvb`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct SubsDvb {
    pub i_id: i32,
}

/// Teletext subtitle details (`subs_format_t::teletext`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct SubsTeletext {
    pub i_magazine: u8,
    pub i_page: u8,
}

/// Closed captions subtitle details (`subs_format_t::cc`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct SubsCc {
    pub i_channel: u8,
    pub i_reorder_depth: i32,
}

/// Subtitle format description (`subs_format_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SubsFormat {
    pub psz_encoding: Option<String>,
    pub spu: SubsSpu,
    pub dvb: SubsDvb,
    pub teletext: SubsTeletext,
    pub cc: SubsCc,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, Default, PartialEq)]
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

/// Single metadata value with priority.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMetaEntry {
    pub value: Option<String>,
    pub priority: VlcMetaPriority,
}

/// Extra metadata tag entry (`extra_tags` element).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMetaExtraTag {
    pub key: String,
    pub value: Option<String>,
    pub priority: VlcMetaPriority,
}

/// Metadata container (`vlc_meta_t`) with per-field priorities, extra tags, and status.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMetaData {
    pub tags: [Option<VlcMetaEntry>; 28],
    pub extra_tags: Vec<VlcMetaExtraTag>,
    pub i_status: i32,
}

impl VlcMetaData {
    /// Creates an empty metadata container.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets a standard metadata field with priority.
    pub fn set(&mut self, meta_type: VlcMetaType, value: impl Into<String>, priority: VlcMetaPriority) {
        self.tags[meta_type as usize] = Some(VlcMetaEntry {
            value: Some(value.into()),
            priority,
        });
    }

    /// Reads a standard metadata field and its priority.
    pub fn get_with_priority(&self, meta_type: VlcMetaType) -> (Option<&str>, VlcMetaPriority) {
        match &self.tags[meta_type as usize] {
            Some(entry) => (entry.value.as_deref(), entry.priority),
            None => (None, VlcMetaPriority::Basic),
        }
    }

    /// Adds or updates an extra tag with priority.
    pub fn set_extra(
        &mut self,
        key: impl Into<String>,
        value: Option<String>,
        priority: VlcMetaPriority,
    ) {
        let key = key.into();
        if let Some(existing) = self.extra_tags.iter_mut().find(|e| e.key == key) {
            existing.value = value;
            existing.priority = priority;
        } else {
            self.extra_tags.push(VlcMetaExtraTag {
                key,
                value,
                priority,
            });
        }
    }

    /// Converts from `crate::prelude::VlcMeta` (mapping standard tag names and preserving unknown keys as `extra_tags`).
    pub fn from_vlc_meta(meta: &VlcMeta) -> Self {
        let mut out = Self::new();
        let mut keys: Vec<&String> = meta.fields.keys().collect();
        keys.sort();
        for key in keys {
            let val = &meta.fields[key];
            if let Some((ty, _)) = VlcMetaType::ALL.iter().find(|(_, name)| *name == key.as_str()) {
                out.set(*ty, val.clone(), VlcMetaPriority::Basic);
            } else {
                out.set_extra(key.clone(), Some(val.clone()), VlcMetaPriority::Basic);
            }
        }
        out
    }
}

/// Elementary stream attached to an input item (`struct input_item_es`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InputItemEs {
    pub es: EsFormat,
    pub id: Option<String>,
    pub id_stable: bool,
}

/// Input item slave (`struct input_item_slave`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputItemSlave {
    pub i_type: i32,
    pub i_priority: i32,
    pub b_forced: bool,
    pub psz_uri: Option<String>,
}

/// Input item (`input_item_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InputItem {
    pub psz_name: Option<String>,
    pub psz_uri: Option<String>,
    pub i_duration: VlcTick,
    pub es_vec: Vec<InputItemEs>,
    pub p_meta: Option<VlcMetaData>,
    pub pp_slaves: Vec<Option<InputItemSlave>>,
    pub i_type: i32,
    pub b_net: bool,
}

/// Input item tree node (`input_item_node_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InputItemNode {
    pub p_item: Option<InputItem>,
    pub pp_children: Vec<Option<InputItemNode>>,
}

/// Input attachment (`input_attachment_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputAttachment {
    pub psz_name: Option<String>,
    pub psz_mime: Option<String>,
    pub psz_description: Option<String>,
    pub p_data: Vec<u8>,
}

/// Picture plane (`plane_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plane {
    pub p_pixels: Vec<u8>,
    pub i_lines: i32,
    pub i_pitch: i32,
    pub i_pixel_pitch: i32,
    pub i_visible_lines: i32,
    pub i_visible_pitch: i32,
}

/// Video picture (`picture_t`).
#[derive(Debug, Clone, Default, PartialEq)]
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

/// Thumbnailer file output descriptor (`struct vlc_thumbnailer_output`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcThumbnailerOutput {
    pub format: VlcThumbnailerFormat,
    pub width: i32,
    pub height: i32,
    pub crop: bool,
    pub file_path: Option<String>,
    pub creat_mode: u32,
}

/// Thumbnailer seek parameters (`struct vlc_thumbnailer_arg::seek`).
#[derive(Debug, Copy, Clone, Default, PartialEq)]
pub struct VlcThumbnailerSeek {
    pub seek_type: VlcThumbnailerSeekType,
    pub time: VlcTick,
    pub pos: f64,
    pub speed: VlcThumbnailerSeekSpeed,
}

/// Thumbnailer request parameters (`struct vlc_thumbnailer_arg`).
#[derive(Debug, Copy, Clone, Default, PartialEq)]
pub struct VlcThumbnailerArg {
    pub seek: VlcThumbnailerSeek,
    pub hw_dec: bool,
}

/// Preparser IPC request (`struct vlc_preparser_msg_req`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcPreparserMsgReq {
    pub req_type: VlcPreparserMsgReqType,
    pub options: i32,
    pub arg: VlcThumbnailerArg,
    pub outputs: Vec<VlcThumbnailerOutput>,
    pub uri: Option<String>,
}

/// Preparser IPC response (`struct vlc_preparser_msg_res`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcPreparserMsgRes {
    pub res_type: VlcPreparserMsgReqType,
    pub attachments: Vec<Option<InputAttachment>>,
    pub subtree: Option<InputItemNode>,
    pub pic: Option<Picture>,
    pub result: Vec<bool>,
    pub status: i32,
    pub item: Option<InputItem>,
}

/// Preparser IPC message payload union.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcPreparserMsgPayload {
    Req(VlcPreparserMsgReq),
    Res(VlcPreparserMsgRes),
}

/// Top-level preparser IPC message (`struct vlc_preparser_msg`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPreparserMsg {
    pub msg_type: VlcPreparserMsgType,
    pub req_type: VlcPreparserMsgReqType,
    pub payload: VlcPreparserMsgPayload,
}

/// Serializer context mirroring `struct serdes_sys`.
#[derive(Debug, Clone, Default)]
pub struct SerdesSys {
    pub bin_data: bool,
    pub attach_data: Vec<u8>,
    pub buffer: Vec<u8>,
    pub error: Option<VlcError>,
}

impl SerdesSys {
    /// Creates a new JSON serializer buffer.
    ///
    /// When `bin_data` is `true`, binary payloads (`p_data`, `p_pixels`) are
    /// emitted as JSON `null` and appended raw into `attach_data`, matching
    /// `tojson.c`. When `false`, they are Base64-encoded inline.
    pub fn new(bin_data: bool) -> Self {
        Self {
            bin_data,
            attach_data: Vec::new(),
            buffer: Vec::new(),
            error: None,
        }
    }

    /// Returns the serialized JSON bytes accumulated so far.
    pub fn as_bytes(&self) -> &[u8] {
        &self.buffer
    }

    /// Returns the serialized JSON text as a `VlcResult<String>`.
    pub fn to_json_string(&self) -> VlcResult<String> {
        if let Some(err) = &self.error {
            return Err(err.clone());
        }
        String::from_utf8(self.buffer.clone())
            .map_err(|e| VlcError::Generic(format!("invalid utf-8 in serialized json: {e}")))
    }

    /// Consumes the serializer and returns `(json_string, attach_data)`.
    pub fn finish(self) -> VlcResult<(String, Vec<u8>)> {
        if let Some(err) = self.error {
            return Err(err);
        }
        let json = String::from_utf8(self.buffer)
            .map_err(|e| VlcError::Generic(format!("invalid utf-8 in serialized json: {e}")))?;
        Ok((json, self.attach_data))
    }

    #[inline]
    fn set_error(&mut self, err: VlcError) {
        if self.error.is_none() {
            self.error = Some(err);
        }
    }

    #[inline]
    fn write_bytes(&mut self, bytes: &[u8]) -> bool {
        if self.error.is_some() {
            return false;
        }
        self.buffer.extend_from_slice(bytes);
        true
    }

    #[inline]
    fn puts(&mut self, s: &str) -> bool {
        self.write_bytes(s.as_bytes())
    }

    #[inline]
    fn putc(&mut self, b: u8) -> bool {
        if self.error.is_some() {
            return false;
        }
        self.buffer.push(b);
        true
    }
}

/// Maps `EsCategory` to the integer value of `enum es_format_category_e`.
const fn es_category_to_int(cat: EsCategory) -> i32 {
    match cat {
        EsCategory::Unknown => 0,
        EsCategory::Video => 1,
        EsCategory::Audio => 2,
        EsCategory::Spu => 3,
        EsCategory::Data => 4,
    }
}

/// Encodes `data` into standard Base64 (matching `vlc_b64_encode_binary`).
pub fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    let mut i = 0;
    while i + 3 <= data.len() {
        let n = ((data[i] as u32) << 16) | ((data[i + 1] as u32) << 8) | (data[i + 2] as u32);
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 6) & 0x3F) as usize] as char);
        out.push(TABLE[(n & 0x3F) as usize] as char);
        i += 3;
    }
    let rem = data.len() - i;
    if rem == 1 {
        let n = (data[i] as u32) << 16;
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        out.push('=');
        out.push('=');
    } else if rem == 2 {
        let n = ((data[i] as u32) << 16) | ((data[i + 1] as u32) << 8);
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 6) & 0x3F) as usize] as char);
        out.push('=');
    }
    out
}

/// Formats a Unicode scalar value in JSON `\uXXXX` (or UTF-16 surrogate pair) notation,
/// matching `json_stringify_utf8char`.
pub fn json_stringify_utf8char(sys: &mut SerdesSys, character: u32) {
    if character < 0x10000 {
        let s = format!("\\u{:04x}", character);
        let _ = sys.puts(&s);
    } else if character <= 0x10FFFF {
        let code = character - 0x10000;
        let high = 0xD800 | (code >> 10);
        let low = 0xDC00 | (code & 0x3FF);
        let s = format!("\\u{:04x}\\u{:04x}", high, low);
        let _ = sys.puts(&s);
    }
}

/// Writes a byte slice as a JSON string if valid UTF-8, or `null` if invalid UTF-8,
/// matching `json_stringify_utf8string`.
pub fn json_stringify_utf8_bytes(sys: &mut SerdesSys, bytes: &[u8]) {
    let Ok(s) = std::str::from_utf8(bytes) else {
        let _ = sys.puts("null");
        return;
    };
    json_stringify_utf8string(sys, s);
}

/// Writes a UTF-8 string escaped as a JSON string literal, matching `json_stringify_utf8string`.
pub fn json_stringify_utf8string(sys: &mut SerdesSys, s: &str) {
    if !sys.putc(b'"') {
        return;
    }

    for ch in s.chars() {
        let code = ch as u32;
        match ch {
            '\x08' => {
                if !sys.puts("\\b") {
                    return;
                }
            }
            '\x0C' => {
                if !sys.puts("\\f") {
                    return;
                }
            }
            '\n' => {
                if !sys.puts("\\n") {
                    return;
                }
            }
            '\r' => {
                if !sys.puts("\\r") {
                    return;
                }
            }
            '\t' => {
                if !sys.puts("\\t") {
                    return;
                }
            }
            '\\' => {
                if !sys.puts("\\\\") {
                    return;
                }
            }
            '"' => {
                if !sys.puts("\\\"") {
                    return;
                }
            }
            _ if code <= 0x1F || code == 0x7F => {
                let esc = format!("\\u{:04x}", code);
                if !sys.puts(&esc) {
                    return;
                }
            }
            _ if code < 0x80 => {
                if !sys.putc(code as u8) {
                    return;
                }
            }
            _ => {
                json_stringify_utf8char(sys, code);
                if sys.error.is_some() {
                    return;
                }
            }
        }
    }

    let _ = sys.putc(b'"');
}

/// Formats an `f64` similarly to C `snprintf("%.*g", DBL_DECIMAL_DIG, number)` (17 significant digits,
/// always using `.` as decimal point and stripping trailing fractional zeros).
fn format_c_g17(number: f64) -> String {
    if !number.is_finite() {
        if number.is_nan() {
            return "nan".to_string();
        }
        return if number.is_sign_negative() {
            "-inf".to_string()
        } else {
            "inf".to_string()
        };
    }

    if number == 0.0 {
        return if number.is_sign_negative() {
            "-0".to_string()
        } else {
            "0".to_string()
        };
    }

    // Fast exact path for integral values that fit cleanly within 17 significant digits.
    let abs = number.abs();
    if abs.fract() == 0.0 && abs < 1e17 {
        // Check if Rust's default formatting produces a plain integer without exceeding 17 digits.
        let int_val = number as i64;
        if (int_val as f64) == number {
            return format!("{int_val}");
        }
    }

    // Use exponential formatting with 16 fractional digits (= 17 total significant digits)
    // and convert to `%.*g` representation.
    let neg = number.is_sign_negative();
    let exp_str = format!("{:.16e}", abs);
    let Some((mantissa_part, exp_part)) = exp_str.split_once('e') else {
        return format!("{number}");
    };
    let exp: i32 = exp_part.parse().unwrap_or(0);

    // Collect the 17 significant digits without decimal point.
    let mut digits = String::with_capacity(17);
    for b in mantissa_part.bytes() {
        if b.is_ascii_digit() {
            digits.push(b as char);
        }
    }
    while digits.len() > 1 && digits.ends_with('0') {
        digits.pop();
    }

    let mut out = String::new();
    if neg {
        out.push('-');
    }

    if (-4..17).contains(&exp) {
        if exp < 0 {
            out.push_str("0.");
            for _ in 0..((-exp - 1) as usize) {
                out.push('0');
            }
            out.push_str(&digits);
        } else {
            let int_digits = (exp + 1) as usize;
            if int_digits >= digits.len() {
                out.push_str(&digits);
                for _ in 0..(int_digits - digits.len()) {
                    out.push('0');
                }
            } else {
                out.push_str(&digits[..int_digits]);
                out.push('.');
                out.push_str(&digits[int_digits..]);
            }
        }
    } else {
        let mut chars = digits.chars();
        if let Some(first) = chars.next() {
            out.push(first);
        }
        let rest: &str = chars.as_str();
        if !rest.is_empty() {
            out.push('.');
            out.push_str(rest);
        }
        out.push('e');
        if exp >= 0 {
            out.push('+');
        } else {
            out.push('-');
        }
        let abs_exp = exp.unsigned_abs();
        if abs_exp < 10 {
            out.push('0');
        }
        out.push_str(&abs_exp.to_string());
    }

    out
}

/// Writes a floating-point number in JSON format (`json_stringify_double`).
pub fn json_stringify_double(sys: &mut SerdesSys, number: f64) {
    let s = format_c_g17(number);
    let _ = sys.puts(&s);
}

/// Writes a signed 64-bit integer, quoting it if outside `[-JSON_MAX_SAFE_INT, JSON_MAX_SAFE_INT]`
/// (`json_stringify_int64`).
pub fn json_stringify_int64(sys: &mut SerdesSys, number: i64) {
    let s = if !(-JSON_MAX_SAFE_INT..=JSON_MAX_SAFE_INT).contains(&number) {
        format!("\"{number}\"")
    } else {
        format!("{number}")
    };
    let _ = sys.puts(&s);
}

/// Writes an unsigned 64-bit integer, quoting it if `> JSON_MAX_SAFE_INT`
/// (`json_stringify_uint64`).
pub fn json_stringify_uint64(sys: &mut SerdesSys, number: u64) {
    let s = if number > JSON_MAX_SAFE_INT as u64 {
        format!("\"{number}\"")
    } else {
        format!("{number}")
    };
    let _ = sys.puts(&s);
}

/// Writes an optional string (`"..."` or `null`), matching `json_stringify_string`.
pub fn json_stringify_string(sys: &mut SerdesSys, s: Option<&str>) {
    match s {
        Some(v) => json_stringify_utf8string(sys, v),
        None => {
            let _ = sys.puts("null");
        }
    }
}

/// Writes a boolean (`true` or `false`), matching `json_stringify_boolean`.
pub fn json_stringify_boolean(sys: &mut SerdesSys, boolean: bool) {
    let _ = sys.puts(if boolean { "true" } else { "false" });
}

/// Writes `null`, matching `json_stringify_null`.
pub fn json_stringify_null(sys: &mut SerdesSys) {
    let _ = sys.puts("null");
}

/// Writes a FourCC code as a JSON string, escaping non-printable bytes as `\\xHH`,
/// matching `json_stringify_fourcc`.
pub fn json_stringify_fourcc(sys: &mut SerdesSys, fourcc: VlcFourcc) {
    let bytes = fourcc.to_bytes();
    let mut out = String::with_capacity(18);
    out.push('"');
    for b in bytes {
        if !(0x20..0x7F).contains(&b) {
            out.push_str(&format!("\\\\x{:02x}", b));
        } else {
            // Note: in `tojson.c`, printable ASCII bytes are copied directly; escape `"` or `\` if ever present.
            if b == b'"' || b == b'\\' {
                out.push('\\');
            }
            out.push(b as char);
        }
    }
    out.push('"');
    let _ = sys.puts(&out);
}

fn write_key_prefix(sys: &mut SerdesSys, name: Option<&str>) -> bool {
    if let Some(n) = name {
        json_stringify_utf8string(sys, n);
        if sys.error.is_some() {
            return false;
        }
        return sys.puts(": ");
    }
    true
}

fn write_field_key(sys: &mut SerdesSys, name: &str) -> bool {
    json_stringify_utf8string(sys, name);
    if sys.error.is_some() {
        return false;
    }
    sys.puts(": ")
}

fn write_array<T, F>(sys: &mut SerdesSys, name: Option<&str>, items: &[T], mut f: F)
where
    F: FnMut(&mut SerdesSys, &T),
{
    if !write_key_prefix(sys, name) || !sys.putc(b'[') {
        return;
    }
    for (idx, item) in items.iter().enumerate() {
        if idx > 0 && !sys.puts(", ") {
            return;
        }
        f(sys, item);
        if sys.error.is_some() {
            return;
        }
    }
    let _ = sys.putc(b']');
}

/// Serializes `extra_languages_t` (`toJSON_extra_languages`).
pub fn to_json_extra_languages(
    sys: &mut SerdesSys,
    el: Option<&ExtraLanguages>,
    name: Option<&str>,
) {
    if !write_key_prefix(sys, name) {
        return;
    }
    let Some(el) = el else {
        let _ = sys.puts("null");
        return;
    };
    if !sys.putc(b'{') {
        return;
    }
    if !write_field_key(sys, "psz_language") {
        return;
    }
    json_stringify_string(sys, el.psz_language.as_deref());
    if !sys.puts(", ") || !write_field_key(sys, "psz_description") {
        return;
    }
    json_stringify_string(sys, el.psz_description.as_deref());
    let _ = sys.putc(b'}');
}

/// Serializes `audio_format_t` (`toJSON_audio_format`).
pub fn to_json_audio_format(sys: &mut SerdesSys, a: Option<&AudioFormat>, name: Option<&str>) {
    if !write_key_prefix(sys, name) {
        return;
    }
    let Some(a) = a else {
        let _ = sys.puts("null");
        return;
    };
    if !sys.putc(b'{') {
        return;
    }
    let fields: [(&str, f64); 10] = [
        ("i_format", a.i_format as f64),
        ("i_rate", a.i_rate as f64),
        ("i_physical_channels", a.i_physical_channels as f64),
        ("i_chan_mode", a.i_chan_mode as f64),
        ("channel_type", a.channel_type as f64),
        ("i_bytes_per_frame", a.i_bytes_per_frame as f64),
        ("i_frame_length", a.i_frame_length as f64),
        ("i_bitspersample", a.i_bitspersample as f64),
        ("i_blockalign", a.i_blockalign as f64),
        ("i_channels", a.i_channels as f64),
    ];
    for (idx, (k, v)) in fields.iter().enumerate() {
        if idx > 0 && !sys.puts(", ") {
            return;
        }
        if !write_field_key(sys, k) {
            return;
        }
        json_stringify_double(sys, *v);
    }
    let _ = sys.putc(b'}');
}

/// Serializes `audio_replay_gain_t` (`toJSON_audio_replay_gain`).
pub fn to_json_audio_replay_gain(
    sys: &mut SerdesSys,
    ag: Option<&AudioReplayGain>,
    name: Option<&str>,
) {
    if !write_key_prefix(sys, name) {
        return;
    }
    let Some(ag) = ag else {
        let _ = sys.puts("null");
        return;
    };
    if !sys.putc(b'{') {
        return;
    }
    write_array(sys, Some("pb_peak"), &ag.pb_peak, |s, &v| {
        json_stringify_boolean(s, v);
    });
    if !sys.puts(", ") {
        return;
    }
    write_array(sys, Some("pf_peak"), &ag.pf_peak, |s, &v| {
        json_stringify_double(s, v as f64);
    });
    if !sys.puts(", ") {
        return;
    }
    write_array(sys, Some("pb_gain"), &ag.pb_gain, |s, &v| {
        json_stringify_boolean(s, v);
    });
    if !sys.puts(", ") {
        return;
    }
    write_array(sys, Some("pf_gain"), &ag.pf_gain, |s, &v| {
        json_stringify_double(s, v as f64);
    });
    let _ = sys.putc(b'}');
}

/// Serializes `video_palette_t` (`toJSON_video_palette`).
pub fn to_json_video_palette(
    sys: &mut SerdesSys,
    palette: Option<&VideoPalette>,
    name: Option<&str>,
) {
    if !write_key_prefix(sys, name) {
        return;
    }
    let Some(palette) = palette else {
        let _ = sys.puts("null");
        return;
    };
    if !sys.putc(b'{') || !write_field_key(sys, "i_entries") {
        return;
    }
    json_stringify_double(sys, palette.i_entries as f64);
    if !sys.puts(", ") {
        return;
    }
    write_array(sys, Some("palette"), &palette.palette, |s, row| {
        write_array(s, None, row, |s2, &c| {
            json_stringify_double(s2, c as f64);
        });
    });
    let _ = sys.putc(b'}');
}

/// Serializes `video_format_t` (`toJSON_video_format`).
pub fn to_json_video_format(sys: &mut SerdesSys, video: Option<&VideoFormat>, name: Option<&str>) {
    if !write_key_prefix(sys, name) {
        return;
    }
    let Some(video) = video else {
        let _ = sys.puts("null");
        return;
    };
    if !sys.putc(b'{') || !write_field_key(sys, "i_chroma") {
        return;
    }
    json_stringify_fourcc(sys, video.i_chroma);

    let head_fields: [(&str, f64); 10] = [
        ("i_width", video.i_width as f64),
        ("i_height", video.i_height as f64),
        ("i_x_offset", video.i_x_offset as f64),
        ("i_y_offset", video.i_y_offset as f64),
        ("i_visible_width", video.i_visible_width as f64),
        ("i_visible_height", video.i_visible_height as f64),
        ("i_sar_num", video.i_sar_num as f64),
        ("i_sar_den", video.i_sar_den as f64),
        ("i_frame_rate", video.i_frame_rate as f64),
        ("i_frame_rate_base", video.i_frame_rate_base as f64),
    ];
    for (k, v) in head_fields {
        if !sys.puts(", ") || !write_field_key(sys, k) {
            return;
        }
        json_stringify_double(sys, v);
    }

    if !sys.puts(", ") {
        return;
    }
    to_json_video_palette(sys, video.p_palette.as_ref(), Some("p_palette"));

    let mid_fields: [(&str, f64); 7] = [
        ("orientation", video.orientation as f64),
        ("primaries", video.primaries as f64),
        ("transfer", video.transfer as f64),
        ("space", video.space as f64),
        ("color_range", video.color_range as f64),
        ("chroma_location", video.chroma_location as f64),
        ("multiview_mode", video.multiview_mode as f64),
    ];
    for (k, v) in mid_fields {
        if !sys.puts(", ") || !write_field_key(sys, k) {
            return;
        }
        json_stringify_double(sys, v);
    }

    if !sys.puts(", ") || !write_field_key(sys, "b_multiview_right_eye_first") {
        return;
    }
    json_stringify_boolean(sys, video.b_multiview_right_eye_first);

    if !sys.puts(", ") || !write_field_key(sys, "projection_mode") {
        return;
    }
    json_stringify_double(sys, video.projection_mode as f64);

    // pose
    if !sys.puts(", ") || !write_field_key(sys, "pose") || !sys.putc(b'{') {
        return;
    }
    let pose_fields: [(&str, f64); 4] = [
        ("yaw", video.pose.yaw as f64),
        ("pitch", video.pose.pitch as f64),
        ("roll", video.pose.roll as f64),
        ("fov", video.pose.fov as f64),
    ];
    for (idx, (k, v)) in pose_fields.iter().enumerate() {
        if idx > 0 && !sys.puts(", ") {
            return;
        }
        if !write_field_key(sys, k) {
            return;
        }
        json_stringify_double(sys, *v);
    }
    if !sys.putc(b'}') {
        return;
    }

    // mastering
    if !sys.puts(", ") || !write_field_key(sys, "mastering") || !sys.putc(b'{') {
        return;
    }
    write_array(sys, Some("primaries"), &video.mastering.primaries, |s, &v| {
        json_stringify_double(s, v as f64);
    });
    if !sys.puts(", ") {
        return;
    }
    write_array(
        sys,
        Some("white_point"),
        &video.mastering.white_point,
        |s, &v| {
            json_stringify_double(s, v as f64);
        },
    );
    if !sys.puts(", ") || !write_field_key(sys, "max_luminance") {
        return;
    }
    json_stringify_double(sys, video.mastering.max_luminance as f64);
    if !sys.puts(", ") || !write_field_key(sys, "min_luminance") {
        return;
    }
    json_stringify_double(sys, video.mastering.min_luminance as f64);
    if !sys.putc(b'}') {
        return;
    }

    // lighting
    if !sys.puts(", ") || !write_field_key(sys, "lighting") || !sys.putc(b'{') {
        return;
    }
    if !write_field_key(sys, "MaxCLL") {
        return;
    }
    json_stringify_double(sys, video.lighting.max_cll as f64);
    if !sys.puts(", ") || !write_field_key(sys, "MaxFALL") {
        return;
    }
    json_stringify_double(sys, video.lighting.max_fall as f64);
    if !sys.putc(b'}') {
        return;
    }

    // dovi
    if !sys.puts(", ") || !write_field_key(sys, "dovi") || !sys.putc(b'{') {
        return;
    }
    let dovi_fields: [(&str, f64); 9] = [
        ("version_major", video.dovi.version_major as f64),
        ("version_minor", video.dovi.version_minor as f64),
        ("profile", video.dovi.profile as f64),
        ("level", video.dovi.level as f64),
        ("rpu_present", video.dovi.rpu_present as f64),
        ("el_present", video.dovi.el_present as f64),
        ("bl_present", video.dovi.bl_present as f64),
        (
            "bl_signal_compatibility_id",
            video.dovi.bl_signal_compatibility_id as f64,
        ),
        ("md_compression", video.dovi.md_compression as f64),
    ];
    for (idx, (k, v)) in dovi_fields.iter().enumerate() {
        if idx > 0 && !sys.puts(", ") {
            return;
        }
        if !write_field_key(sys, k) {
            return;
        }
        json_stringify_double(sys, *v);
    }
    if !sys.putc(b'}') {
        return;
    }

    if !sys.puts(", ") || !write_field_key(sys, "i_cubemap_padding") {
        return;
    }
    json_stringify_double(sys, video.i_cubemap_padding as f64);
    let _ = sys.putc(b'}');
}

/// Serializes `subs_format_t` (`toJSON_subs_format`).
pub fn to_json_subs_format(sys: &mut SerdesSys, subs: Option<&SubsFormat>, name: Option<&str>) {
    if !write_key_prefix(sys, name) {
        return;
    }
    let Some(subs) = subs else {
        let _ = sys.puts("null");
        return;
    };
    if !sys.putc(b'{') || !write_field_key(sys, "psz_encoding") {
        return;
    }
    json_stringify_string(sys, subs.psz_encoding.as_deref());

    // spu
    if !sys.puts(", ") || !write_field_key(sys, "spu") || !sys.putc(b'{') {
        return;
    }
    if !write_field_key(sys, "i_original_frame_width") {
        return;
    }
    json_stringify_double(sys, subs.spu.i_original_frame_width as f64);
    if !sys.puts(", ") || !write_field_key(sys, "i_original_frame_height") {
        return;
    }
    json_stringify_double(sys, subs.spu.i_original_frame_height as f64);
    if !sys.puts(", ") {
        return;
    }
    write_array(sys, Some("palette"), &subs.spu.palette, |s, &v| {
        json_stringify_double(s, v as f64);
    });
    if !sys.puts(", ") || !write_field_key(sys, "b_palette") {
        return;
    }
    json_stringify_boolean(sys, subs.spu.b_palette);
    if !sys.putc(b'}') {
        return;
    }

    // dvb
    if !sys.puts(", ") || !write_field_key(sys, "dvb") || !sys.putc(b'{') {
        return;
    }
    if !write_field_key(sys, "i_id") {
        return;
    }
    json_stringify_double(sys, subs.dvb.i_id as f64);
    if !sys.putc(b'}') {
        return;
    }

    // teletext
    if !sys.puts(", ") || !write_field_key(sys, "teletext") || !sys.putc(b'{') {
        return;
    }
    if !write_field_key(sys, "i_magazine") {
        return;
    }
    json_stringify_double(sys, subs.teletext.i_magazine as f64);
    if !sys.puts(", ") || !write_field_key(sys, "i_page") {
        return;
    }
    json_stringify_double(sys, subs.teletext.i_page as f64);
    if !sys.putc(b'}') {
        return;
    }

    // cc
    if !sys.puts(", ") || !write_field_key(sys, "cc") || !sys.putc(b'{') {
        return;
    }
    if !write_field_key(sys, "i_channel") {
        return;
    }
    json_stringify_double(sys, subs.cc.i_channel as f64);
    if !sys.puts(", ") || !write_field_key(sys, "i_reorder_depth") {
        return;
    }
    json_stringify_double(sys, subs.cc.i_reorder_depth as f64);
    if !sys.puts("}}") {
        return;
    }
}

/// Serializes `es_format_t` (`toJSON_es_format`).
pub fn to_json_es_format(sys: &mut SerdesSys, es: Option<&EsFormat>, name: Option<&str>) {
    if !write_key_prefix(sys, name) {
        return;
    }
    let Some(es) = es else {
        let _ = sys.puts("null");
        return;
    };
    if !sys.putc(b'{') || !write_field_key(sys, "i_cat") {
        return;
    }
    json_stringify_double(sys, es_category_to_int(es.i_cat) as f64);

    if !sys.puts(", ") || !write_field_key(sys, "i_codec") {
        return;
    }
    json_stringify_fourcc(sys, es.i_codec);

    if !sys.puts(", ") || !write_field_key(sys, "i_original_fourcc") {
        return;
    }
    json_stringify_fourcc(sys, es.i_original_fourcc);

    let int_fields: [(&str, f64); 3] = [
        ("i_id", es.i_id as f64),
        ("i_group", es.i_group as f64),
        ("i_priority", es.i_priority as f64),
    ];
    for (k, v) in int_fields {
        if !sys.puts(", ") || !write_field_key(sys, k) {
            return;
        }
        json_stringify_double(sys, v);
    }

    if !sys.puts(", ") || !write_field_key(sys, "psz_language") {
        return;
    }
    json_stringify_string(sys, es.psz_language.as_deref());

    if !sys.puts(", ") || !write_field_key(sys, "psz_description") {
        return;
    }
    json_stringify_string(sys, es.psz_description.as_deref());

    if !sys.puts(", ") || !write_field_key(sys, "i_extra_languages") {
        return;
    }
    json_stringify_double(sys, es.p_extra_languages.len() as f64);

    if !sys.puts(", ") {
        return;
    }
    write_array(
        sys,
        Some("p_extra_languages"),
        &es.p_extra_languages,
        |s, el| {
            to_json_extra_languages(s, Some(el), None);
        },
    );

    match es.i_cat {
        EsCategory::Audio => {
            if !sys.puts(", ") {
                return;
            }
            to_json_audio_format(sys, Some(&es.audio), Some("audio"));
            if !sys.puts(", ") {
                return;
            }
            to_json_audio_replay_gain(sys, Some(&es.audio_replay_gain), Some("audio_replay_gain"));
        }
        EsCategory::Video => {
            if !sys.puts(", ") {
                return;
            }
            to_json_video_format(sys, Some(&es.video), Some("video"));
        }
        EsCategory::Spu => {
            if !sys.puts(", ") {
                return;
            }
            to_json_subs_format(sys, Some(&es.subs), Some("subs"));
        }
        EsCategory::Unknown | EsCategory::Data => {}
    }

    let tail_fields: [(&str, f64); 3] = [
        ("i_bitrate", es.i_bitrate as f64),
        ("i_profile", es.i_profile as f64),
        ("i_level", es.i_level as f64),
    ];
    for (k, v) in tail_fields {
        if !sys.puts(", ") || !write_field_key(sys, k) {
            return;
        }
        json_stringify_double(sys, v);
    }

    if !sys.puts(", ") || !write_field_key(sys, "b_packetized") {
        return;
    }
    json_stringify_boolean(sys, es.b_packetized);
    let _ = sys.putc(b'}');
}

/// Serializes `vlc_meta_t` (`toJSON_meta`).
pub fn to_json_meta(sys: &mut SerdesSys, meta: Option<&VlcMetaData>, name: Option<&str>) {
    if !write_key_prefix(sys, name) {
        return;
    }
    let Some(meta) = meta else {
        let _ = sys.puts("null");
        return;
    };
    if !sys.putc(b'{') {
        return;
    }

    for &(meta_type, label) in &VlcMetaType::ALL {
        let (value, priority) = meta.get_with_priority(meta_type);
        if !write_field_key(sys, label) || !sys.putc(b'{') || !write_field_key(sys, "value") {
            return;
        }
        json_stringify_string(sys, value);
        if !sys.puts(", ") || !write_field_key(sys, "priority") {
            return;
        }
        json_stringify_double(sys, (priority as i32) as f64);
        if !sys.puts("}, ") {
            return;
        }
    }

    if !write_field_key(sys, "extra_tags") {
        return;
    }
    write_array(sys, None, &meta.extra_tags, |s, extra| {
        if !s.putc(b'{') || !write_field_key(s, "key") {
            return;
        }
        json_stringify_string(s, Some(extra.key.as_str()));
        if !s.puts(", ") || !write_field_key(s, "value") {
            return;
        }
        json_stringify_string(s, extra.value.as_deref());
        if !s.puts(", ") || !write_field_key(s, "priority") {
            return;
        }
        json_stringify_double(s, (extra.priority as i32) as f64);
        let _ = s.putc(b'}');
    });

    if !sys.puts(", ") || !write_field_key(sys, "i_status") {
        return;
    }
    json_stringify_double(sys, meta.i_status as f64);
    let _ = sys.putc(b'}');
}

/// Serializes `struct input_item_es` (`toJSON_input_item_es`).
pub fn to_json_input_item_es(
    sys: &mut SerdesSys,
    item_es: Option<&InputItemEs>,
    name: Option<&str>,
) {
    if !write_key_prefix(sys, name) {
        return;
    }
    let Some(item_es) = item_es else {
        let _ = sys.puts("null");
        return;
    };
    if !sys.putc(b'{') {
        return;
    }
    to_json_es_format(sys, Some(&item_es.es), Some("es"));
    if !sys.puts(", ") || !write_field_key(sys, "id") {
        return;
    }
    json_stringify_string(sys, item_es.id.as_deref());
    if !sys.puts(", ") || !write_field_key(sys, "id_stable") {
        return;
    }
    json_stringify_boolean(sys, item_es.id_stable);
    let _ = sys.putc(b'}');
}

/// Serializes `struct input_item_slave` (`toJSON_input_item_slave`).
pub fn to_json_input_item_slave(
    sys: &mut SerdesSys,
    slave: Option<&InputItemSlave>,
    name: Option<&str>,
) {
    if !write_key_prefix(sys, name) {
        return;
    }
    let Some(slave) = slave else {
        let _ = sys.puts("null");
        return;
    };
    if !sys.putc(b'{') || !write_field_key(sys, "i_type") {
        return;
    }
    json_stringify_double(sys, slave.i_type as f64);
    if !sys.puts(", ") || !write_field_key(sys, "i_priority") {
        return;
    }
    json_stringify_double(sys, slave.i_priority as f64);
    if !sys.puts(", ") || !write_field_key(sys, "b_forced") {
        return;
    }
    json_stringify_boolean(sys, slave.b_forced);
    if !sys.puts(", ") || !write_field_key(sys, "psz_uri") {
        return;
    }
    json_stringify_string(sys, slave.psz_uri.as_deref());
    let _ = sys.putc(b'}');
}

/// Serializes `input_item_t` (`toJSON_input_item`).
pub fn to_json_input_item(sys: &mut SerdesSys, item: Option<&InputItem>, name: Option<&str>) {
    if !write_key_prefix(sys, name) {
        return;
    }
    let Some(item) = item else {
        let _ = sys.puts("null");
        return;
    };
    if !sys.putc(b'{') || !write_field_key(sys, "psz_name") {
        return;
    }
    json_stringify_string(sys, item.psz_name.as_deref());
    if !sys.puts(", ") || !write_field_key(sys, "psz_uri") {
        return;
    }
    json_stringify_string(sys, item.psz_uri.as_deref());
    if !sys.puts(", ") || !write_field_key(sys, "i_duration") {
        return;
    }
    json_stringify_int64(sys, item.i_duration);
    if !sys.puts(", ") {
        return;
    }
    write_array(sys, Some("es_vec"), &item.es_vec, |s, es| {
        to_json_input_item_es(s, Some(es), None);
    });
    if !sys.puts(", ") {
        return;
    }
    to_json_meta(sys, item.p_meta.as_ref(), Some("p_meta"));
    if !sys.puts(", ") || !write_field_key(sys, "i_slaves") {
        return;
    }
    json_stringify_double(sys, item.pp_slaves.len() as f64);
    if !sys.puts(", ") {
        return;
    }
    write_array(sys, Some("pp_slaves"), &item.pp_slaves, |s, slave| {
        to_json_input_item_slave(s, slave.as_ref(), None);
    });
    if !sys.puts(", ") || !write_field_key(sys, "i_type") {
        return;
    }
    json_stringify_double(sys, item.i_type as f64);
    if !sys.puts(", ") || !write_field_key(sys, "b_net") {
        return;
    }
    json_stringify_boolean(sys, item.b_net);
    let _ = sys.putc(b'}');
}

/// Serializes `input_item_node_t` (`toJSON_input_item_node`).
pub fn to_json_input_item_node(
    sys: &mut SerdesSys,
    node: Option<&InputItemNode>,
    name: Option<&str>,
) {
    if !write_key_prefix(sys, name) {
        return;
    }
    let Some(node) = node else {
        let _ = sys.puts("null");
        return;
    };
    if !sys.putc(b'{') {
        return;
    }
    to_json_input_item(sys, node.p_item.as_ref(), Some("p_item"));
    if !sys.puts(", ") || !write_field_key(sys, "i_children") {
        return;
    }
    json_stringify_double(sys, node.pp_children.len() as f64);
    if !sys.puts(", ") {
        return;
    }
    write_array(sys, Some("pp_children"), &node.pp_children, |s, child| {
        to_json_input_item_node(s, child.as_ref(), None);
    });
    let _ = sys.putc(b'}');
}

/// Serializes `input_attachment_t` (`toJSON_input_attachment`).
pub fn to_json_input_attachment(
    sys: &mut SerdesSys,
    attachment: Option<&InputAttachment>,
    name: Option<&str>,
) {
    if !write_key_prefix(sys, name) {
        return;
    }
    let Some(a) = attachment else {
        let _ = sys.puts("null");
        return;
    };
    if !sys.putc(b'{') || !write_field_key(sys, "psz_name") {
        return;
    }
    json_stringify_string(sys, a.psz_name.as_deref());
    if !sys.puts(", ") || !write_field_key(sys, "psz_mime") {
        return;
    }
    json_stringify_string(sys, a.psz_mime.as_deref());
    if !sys.puts(", ") || !write_field_key(sys, "psz_description") {
        return;
    }
    json_stringify_string(sys, a.psz_description.as_deref());
    if !sys.puts(", ") || !write_field_key(sys, "i_data") {
        return;
    }
    json_stringify_uint64(sys, a.p_data.len() as u64);
    if !sys.puts(", ") || !write_field_key(sys, "p_data") {
        return;
    }
    if sys.bin_data {
        json_stringify_null(sys);
        sys.attach_data.extend_from_slice(&a.p_data);
    } else {
        let b64 = base64_encode(&a.p_data);
        json_stringify_string(sys, Some(b64.as_str()));
    }
    let _ = sys.putc(b'}');
}

/// Serializes `plane_t` (`toJSON_plane`).
pub fn to_json_plane(sys: &mut SerdesSys, plane: Option<&Plane>, name: Option<&str>) {
    if !write_key_prefix(sys, name) {
        return;
    }
    let Some(plane) = plane else {
        let _ = sys.puts("null");
        return;
    };
    if !sys.putc(b'{') || !write_field_key(sys, "p_pixels") {
        return;
    }

    let expected_len = if plane.i_pitch > 0 && plane.i_lines > 0 {
        (plane.i_pitch as usize).saturating_mul(plane.i_lines as usize)
    } else {
        plane.p_pixels.len()
    };
    let copy_len = expected_len.min(plane.p_pixels.len());
    let slice = &plane.p_pixels[..copy_len];

    if sys.bin_data {
        json_stringify_null(sys);
        sys.attach_data.extend_from_slice(slice);
    } else {
        let b64 = base64_encode(slice);
        json_stringify_string(sys, Some(b64.as_str()));
    }

    let fields: [(&str, f64); 5] = [
        ("i_lines", plane.i_lines as f64),
        ("i_pitch", plane.i_pitch as f64),
        ("i_pixel_pitch", plane.i_pixel_pitch as f64),
        ("i_visible_lines", plane.i_visible_lines as f64),
        ("i_visible_pitch", plane.i_visible_pitch as f64),
    ];
    for (k, v) in fields {
        if !sys.puts(", ") || !write_field_key(sys, k) {
            return;
        }
        json_stringify_double(sys, v);
    }
    let _ = sys.putc(b'}');
}

/// Serializes `picture_t` (`toJSON_picture`).
pub fn to_json_picture(sys: &mut SerdesSys, pic: Option<&Picture>, name: Option<&str>) {
    if !write_key_prefix(sys, name) {
        return;
    }
    let Some(pic) = pic else {
        let _ = sys.puts("null");
        return;
    };
    if !sys.putc(b'{') {
        return;
    }
    to_json_video_format(sys, Some(&pic.format), Some("format"));
    if !sys.puts(", ") {
        return;
    }
    write_array(sys, Some("p"), &pic.p, |s, plane| {
        to_json_plane(s, Some(plane), None);
    });
    if !sys.puts(", ") || !write_field_key(sys, "i_planes") {
        return;
    }
    json_stringify_double(sys, pic.p.len() as f64);
    if !sys.puts(", ") || !write_field_key(sys, "date") {
        return;
    }
    json_stringify_int64(sys, pic.date);

    let bools: [(&str, bool); 5] = [
        ("b_force", pic.b_force),
        ("b_still", pic.b_still),
        ("b_progressive", pic.b_progressive),
        ("b_top_field_first", pic.b_top_field_first),
        ("b_multiview_left_eye", pic.b_multiview_left_eye),
    ];
    for (k, v) in bools {
        if !sys.puts(", ") || !write_field_key(sys, k) {
            return;
        }
        json_stringify_boolean(sys, v);
    }

    if !sys.puts(", ") || !write_field_key(sys, "i_nb_fields") {
        return;
    }
    json_stringify_double(sys, pic.i_nb_fields as f64);
    let _ = sys.putc(b'}');
}

/// Serializes `struct vlc_thumbnailer_output` (`toJSON_vlc_thumbnailer_output`).
pub fn to_json_vlc_thumbnailer_output(
    sys: &mut SerdesSys,
    output: Option<&VlcThumbnailerOutput>,
    name: Option<&str>,
) {
    if !write_key_prefix(sys, name) {
        return;
    }
    let Some(output) = output else {
        let _ = sys.puts("null");
        return;
    };
    if !sys.putc(b'{') || !write_field_key(sys, "format") {
        return;
    }
    json_stringify_double(sys, (output.format as i32) as f64);
    if !sys.puts(", ") || !write_field_key(sys, "width") {
        return;
    }
    json_stringify_double(sys, output.width as f64);
    if !sys.puts(", ") || !write_field_key(sys, "height") {
        return;
    }
    json_stringify_double(sys, output.height as f64);
    if !sys.puts(", ") || !write_field_key(sys, "crop") {
        return;
    }
    json_stringify_boolean(sys, output.crop);
    if !sys.puts(", ") || !write_field_key(sys, "file_path") {
        return;
    }
    json_stringify_string(sys, output.file_path.as_deref());
    if !sys.puts(", ") || !write_field_key(sys, "creat_mode") {
        return;
    }
    json_stringify_double(sys, output.creat_mode as f64);
    let _ = sys.putc(b'}');
}

/// Serializes `struct vlc_preparser_msg_req` (`toJSON_vlc_preparser_msg_req`).
pub fn to_json_vlc_preparser_msg_req(
    sys: &mut SerdesSys,
    req: Option<&VlcPreparserMsgReq>,
    name: Option<&str>,
) {
    if !write_key_prefix(sys, name) {
        return;
    }
    let Some(req) = req else {
        let _ = sys.puts("null");
        return;
    };
    if !sys.putc(b'{') || !write_field_key(sys, "type") {
        return;
    }
    json_stringify_double(sys, (req.req_type as i32) as f64);

    match req.req_type {
        VlcPreparserMsgReqType::Parse => {
            if !sys.puts(", ") || !write_field_key(sys, "options") {
                return;
            }
            json_stringify_double(sys, req.options as f64);
        }
        VlcPreparserMsgReqType::Thumbnail | VlcPreparserMsgReqType::ThumbnailToFiles => {
            if req.req_type == VlcPreparserMsgReqType::ThumbnailToFiles {
                if !sys.puts(", ") {
                    return;
                }
                write_array(sys, Some("outputs"), &req.outputs, |s, out| {
                    to_json_vlc_thumbnailer_output(s, Some(out), None);
                });
            }
            if !sys.puts(", ") || !write_field_key(sys, "seek.type") {
                return;
            }
            json_stringify_double(sys, (req.arg.seek.seek_type as i32) as f64);

            match req.arg.seek.seek_type {
                VlcThumbnailerSeekType::Time => {
                    if !sys.puts(", ") || !write_field_key(sys, "seek.time") {
                        return;
                    }
                    json_stringify_int64(sys, req.arg.seek.time);
                }
                VlcThumbnailerSeekType::Pos => {
                    if !sys.puts(", ") || !write_field_key(sys, "seek.pos") {
                        return;
                    }
                    json_stringify_double(sys, req.arg.seek.pos);
                }
                VlcThumbnailerSeekType::None => {}
            }

            if !sys.puts(", ") || !write_field_key(sys, "seek.speed") {
                return;
            }
            json_stringify_double(sys, (req.arg.seek.speed as i32) as f64);
            if !sys.puts(", ") || !write_field_key(sys, "hw_dec") {
                return;
            }
            json_stringify_boolean(sys, req.arg.hw_dec);
        }
    }

    if !sys.puts(", ") || !write_field_key(sys, "uri") {
        return;
    }
    json_stringify_string(sys, req.uri.as_deref());
    let _ = sys.putc(b'}');
}

/// Serializes `struct vlc_preparser_msg_res` (`toJSON_vlc_preparser_msg_res`).
pub fn to_json_vlc_preparser_msg_res(
    sys: &mut SerdesSys,
    res: Option<&VlcPreparserMsgRes>,
    name: Option<&str>,
) {
    if !write_key_prefix(sys, name) {
        return;
    }
    let Some(res) = res else {
        let _ = sys.puts("null");
        return;
    };
    if !sys.putc(b'{') || !write_field_key(sys, "type") {
        return;
    }
    json_stringify_double(sys, (res.res_type as i32) as f64);

    match res.res_type {
        VlcPreparserMsgReqType::Parse => {
            if !sys.puts(", ") {
                return;
            }
            write_array(sys, Some("attachments"), &res.attachments, |s, att| {
                to_json_input_attachment(s, att.as_ref(), None);
            });
            if !sys.puts(", ") {
                return;
            }
            to_json_input_item_node(sys, res.subtree.as_ref(), Some("subtree"));
        }
        VlcPreparserMsgReqType::Thumbnail => {
            if !sys.puts(", ") {
                return;
            }
            to_json_picture(sys, res.pic.as_ref(), Some("pic"));
        }
        VlcPreparserMsgReqType::ThumbnailToFiles => {
            if !sys.puts(", ") {
                return;
            }
            write_array(sys, Some("result"), &res.result, |s, &ok| {
                json_stringify_boolean(s, ok);
            });
        }
    }

    if !sys.puts(", ") || !write_field_key(sys, "status") {
        return;
    }
    json_stringify_double(sys, res.status as f64);
    if !sys.puts(", ") {
        return;
    }
    to_json_input_item(sys, res.item.as_ref(), Some("item"));
    let _ = sys.putc(b'}');
}

/// Top-level entry point serializing `struct vlc_preparser_msg` (`toJSON_vlc_preparser_msg`).
pub fn to_json_vlc_preparser_msg(sys: &mut SerdesSys, msg: &VlcPreparserMsg) {
    if !sys.putc(b'{') || !write_field_key(sys, "type") {
        return;
    }
    json_stringify_double(sys, (msg.msg_type as i32) as f64);
    if !sys.puts(", ") || !write_field_key(sys, "req_type") {
        return;
    }
    json_stringify_double(sys, (msg.req_type as i32) as f64);

    match (&msg.msg_type, &msg.payload) {
        (VlcPreparserMsgType::Req, VlcPreparserMsgPayload::Req(req)) => {
            if !sys.puts(", ") {
                return;
            }
            to_json_vlc_preparser_msg_req(sys, Some(req), Some("req"));
        }
        (VlcPreparserMsgType::Res, VlcPreparserMsgPayload::Res(res)) => {
            if !sys.puts(", ") {
                return;
            }
            to_json_vlc_preparser_msg_res(sys, Some(res), Some("res"));
        }
        _ => {
            sys.set_error(VlcError::InvalidArg(
                "preparser msg_type does not match payload variant".to_string(),
            ));
            return;
        }
    }

    let _ = sys.putc(b'}');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_escaping_and_surrogate_pairs() {
        let mut sys = SerdesSys::new(false);
        json_stringify_utf8string(&mut sys, "a\nb\tc\"\\😀\x01");
        assert_eq!(
            sys.to_json_string().unwrap(),
            "\"a\\nb\\tc\\\"\\\\\\ud83d\\ude00\\u0001\""
        );

        let mut bad_sys = SerdesSys::new(false);
        json_stringify_utf8_bytes(&mut bad_sys, &[0xFF, 0xFE]);
        assert_eq!(bad_sys.to_json_string().unwrap(), "null");
    }

    #[test]
    fn numeric_safe_int_and_fourcc_formatting() {
        let mut sys = SerdesSys::new(false);
        json_stringify_int64(&mut sys, JSON_MAX_SAFE_INT);
        let _ = sys.putc(b',');
        json_stringify_int64(&mut sys, JSON_MAX_SAFE_INT + 1);
        let _ = sys.putc(b',');
        json_stringify_int64(&mut sys, -(JSON_MAX_SAFE_INT + 1));
        let _ = sys.putc(b',');
        json_stringify_uint64(&mut sys, (JSON_MAX_SAFE_INT as u64) + 1);
        let _ = sys.putc(b',');
        json_stringify_fourcc(&mut sys, VlcFourcc::from_bytes([b'h', b'2', b'6', 0x04]));

        let expected = format!(
            "{0},\"{1}\",\"-{1}\",\"{1}\",\"h26\\\\x04\"",
            JSON_MAX_SAFE_INT,
            JSON_MAX_SAFE_INT + 1
        );
        assert_eq!(sys.to_json_string().unwrap(), expected);
    }

    #[test]
    fn bin_data_mode_vs_base64_attachment() {
        let att = InputAttachment {
            psz_name: Some("cover.png".to_string()),
            psz_mime: Some("image/png".to_string()),
            psz_description: None,
            p_data: vec![0x89, 0x50, 0x4E, 0x47],
        };

        let mut sys_b64 = SerdesSys::new(false);
        to_json_input_attachment(&mut sys_b64, Some(&att), None);
        let (json_b64, attach_b64) = sys_b64.finish().unwrap();
        assert!(attach_b64.is_empty());
        assert_eq!(
            json_b64,
            "{\"psz_name\": \"cover.png\", \"psz_mime\": \"image/png\", \"psz_description\": null, \"i_data\": 4, \"p_data\": \"iVBORw==\"}"
        );

        let mut sys_bin = SerdesSys::new(true);
        to_json_input_attachment(&mut sys_bin, Some(&att), None);
        let (json_bin, attach_bin) = sys_bin.finish().unwrap();
        assert_eq!(attach_bin, vec![0x89, 0x50, 0x4E, 0x47]);
        assert_eq!(
            json_bin,
            "{\"psz_name\": \"cover.png\", \"psz_mime\": \"image/png\", \"psz_description\": null, \"i_data\": 4, \"p_data\": null}"
        );
    }

    #[test]
    fn preparser_msg_req_parse_and_thumbnail() {
        let msg = VlcPreparserMsg {
            msg_type: VlcPreparserMsgType::Req,
            req_type: VlcPreparserMsgReqType::Thumbnail,
            payload: VlcPreparserMsgPayload::Req(VlcPreparserMsgReq {
                req_type: VlcPreparserMsgReqType::Thumbnail,
                options: 0,
                arg: VlcThumbnailerArg {
                    seek: VlcThumbnailerSeek {
                        seek_type: VlcThumbnailerSeekType::Time,
                        time: vlc_tick_from_sec(12),
                        pos: 0.0,
                        speed: VlcThumbnailerSeekSpeed::Fast,
                    },
                    hw_dec: true,
                },
                outputs: Vec::new(),
                uri: Some("file:///movie.mkv".to_string()),
            }),
        };

        let mut sys = SerdesSys::new(false);
        to_json_vlc_preparser_msg(&mut sys, &msg);
        let json = sys.to_json_string().unwrap();
        assert_eq!(
            json,
            "{\"type\": 0, \"req_type\": 1, \"req\": {\"type\": 1, \"seek.type\": 1, \"seek.time\": 12000000, \"seek.speed\": 1, \"hw_dec\": true, \"uri\": \"file:///movie.mkv\"}}"
        );
    }

    #[test]
    fn meta_conversion_and_serialization() {
        let mut prelude_meta = VlcMeta::new();
        prelude_meta.set("Title", "Demo");
        prelude_meta.set("CustomTag", "Value");
        let meta = VlcMetaData::from_vlc_meta(&prelude_meta);

        let mut sys = SerdesSys::new(false);
        to_json_meta(&mut sys, Some(&meta), None);
        let json = sys.to_json_string().unwrap();
        assert!(json.contains("\"Title\": {\"value\": \"Demo\", \"priority\": 0}"));
        assert!(json.contains("\"extra_tags\": [{\"key\": \"CustomTag\", \"value\": \"Value\", \"priority\": 0}]"));
        assert!(json.ends_with("\"i_status\": 0}"));
    }
}
