//! Pure-Rust port of `videolan/vlc` `modules/access/bluray.c` (Blu-ray Disc support plugin).
//!
//! Upstream source: `modules/access/bluray.c`
//! Copyright (C) 2010-2012 VideoLAN, VLC authors and libbluray AUTHORS
//! Authors: Jean-Baptiste Kempf, Hugo Beauzee-Luyssen
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::collections::VecDeque;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Supported Blu-ray player region codes.
pub const BD_REGION_CODES: [&str; 3] = ["A", "B", "C"];
/// Default region index (`1` -> Region B, bitmask `1 << 1`).
pub const REGION_DEFAULT: usize = 1;
/// Default ISO 639-2/T language code.
pub const LANGUAGE_DEFAULT: &str = "eng";

/// Blu-ray HEVC stream type identifier (`0x24`).
pub const BD_STREAM_TYPE_VIDEO_HEVC: u8 = 0x24;
/// Blu-ray MPEG-1 video stream type identifier.
pub const BLURAY_STREAM_TYPE_VIDEO_MPEG1: u8 = 0x01;
/// Blu-ray MPEG-2 video stream type identifier.
pub const BLURAY_STREAM_TYPE_VIDEO_MPEG2: u8 = 0x02;
/// Blu-ray VC-1 video stream type identifier.
pub const BLURAY_STREAM_TYPE_VIDEO_VC1: u8 = 0xEA;
/// Blu-ray H.264/AVC video stream type identifier.
pub const BLURAY_STREAM_TYPE_VIDEO_H264: u8 = 0x1B;

/// Blu-ray aligned unit cluster size in bytes (`3 * 2048`).
pub const BD_CLUSTER_SIZE: usize = 6144;
/// Default read chunk size (`10 * BD_CLUSTER_SIZE`).
pub const BD_READ_SIZE: usize = 10 * BD_CLUSTER_SIZE;

/// Maximum number of overlay planes defined by libbluray (`bd_overlay_plane_e`).
pub const MAX_OVERLAY: usize = 2;

/// Primary Blu-ray video elementary stream PID.
pub const BLURAY_PRIMARY_VIDEO_PID: u16 = 0x1011;
/// Blu-ray audio PID base (`0x1100..0x11ff`).
pub const BLURAY_AUDIO_PID_MASK: u16 = 0x1100;
/// Blu-ray PG/TextST PID base (`0x1200..0x12ff`).
pub const BLURAY_PG_PID_MASK: u16 = 0x1200;
/// Blu-ray interactive/TextST PID (`0x1800`).
pub const BLURAY_TEXTST_PID: u16 = 0x1800;

/// Sentinel for unset still-image deadline.
pub const STILL_IMAGE_NOT_SET: VlcTick = 0;
/// Sentinel for infinite still-image pause.
pub const STILL_IMAGE_INFINITE: VlcTick = -1;

/// Blu-ray 90 kHz clock frequency used by `FROM_SCALE_NZ` / `TO_SCALE_NZ`.
pub const BLURAY_TIMESCALE: i64 = 90_000;
/// Blu-ray normal playback rate (`BLURAY_RATE_NORMAL`).
pub const BLURAY_RATE_NORMAL: u32 = 0x10000;
/// Special title identifier for First Play title.
pub const BLURAY_TITLE_FIRST_PLAY: u32 = 0xffff;
/// Sentinel for `BLURAY_STREAM_ID` audio channel selection.
pub const BLURAY_AUDIO_STREAM: i32 = 0;
/// Sentinel for `BLURAY_STREAM_ID` PG/TextST channel selection.
pub const BLURAY_PG_TEXTST_STREAM: i32 = 1;

/// ECMA-167 / UDF sector size.
pub const UDF_SECTOR_SIZE: usize = 2048;
/// Anchor Volume Descriptor Pointer (AVDP) sector index.
pub const UDF_AVDP_SECTOR: u64 = 256;
/// Expected ECMA-167 AVDP descriptor tag ID (`2`).
pub const UDF_AVDP_TAG_ID: u16 = 2;

/// Blu-ray M2TS packet size (`4`-byte ATC header + `188`-byte TS packet).
pub const M2TS_PACKET_SIZE: usize = 192;
/// Discontinuity TS header prefix length inside an M2TS packet.
pub const M2TS_DISCONTINUITY_HEADER_LEN: usize = 25;

/// FourCC constants used in `bluray.c`.
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YUVP: VlcFourcc = VlcFourcc::from_bytes(*b"YUVP");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");

/// ES priority constant matching `ES_PRIORITY_NOT_SELECTABLE`.
pub const ES_PRIORITY_NOT_SELECTABLE: i32 = -1;

/// Title flag bits matching VLC `INPUT_TITLE_*`.
pub const INPUT_TITLE_MENU: u32 = 0x01;
pub const INPUT_TITLE_INTERACTIVE: u32 = 0x02;
pub const INPUT_TITLE_MAIN: u32 = 0x04;

/// Demux update flag bits matching VLC `INPUT_UPDATE_*`.
pub const INPUT_UPDATE_TITLE: u32 = 0x0010;
pub const INPUT_UPDATE_SEEKPOINT: u32 = 0x0020;
pub const INPUT_UPDATE_TITLE_LIST: u32 = 0x0100;

/// Left mouse button bitmask matching `MOUSE_BUTTON_LEFT`.
pub const MOUSE_BUTTON_LEFT: u32 = 0;

/// Item type constant matching `ITEM_TYPE_DISC`.
pub const ITEM_TYPE_DISC: i32 = 3;

/// Convert 90 kHz Blu-ray ticks to `VlcTick` (microseconds) without `VLC_TICK_0` offset (`FROM_SCALE_NZ`).
#[inline]
pub const fn from_scale_nz(ticks_90khz: u64) -> VlcTick {
    ((ticks_90khz as i128).saturating_mul(CLOCK_FREQ as i128) / (BLURAY_TIMESCALE as i128)) as VlcTick
}

/// Convert `VlcTick` (microseconds) to 90 kHz Blu-ray ticks (`TO_SCALE_NZ`).
#[inline]
pub const fn to_scale_nz(tick: VlcTick) -> u64 {
    if tick <= 0 {
        0
    } else {
        ((tick as i128).saturating_mul(BLURAY_TIMESCALE as i128) / (CLOCK_FREQ as i128)) as u64
    }
}

/// Overlay display lifecycle status (`OverlayStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum OverlayStatus {
    #[default]
    Closed = 0,
    ToDisplay = 1,
    Displayed = 2,
    Outdated = 3,
}

/// Clip application type (`clip_application_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
#[repr(u8)]
pub enum ClipApplicationType {
    TsMainPathMovie = 1,
    TsMainPathTimedSlideshow = 2,
    TsMainPathBrowsableSlideshow = 3,
    TsSubPathBrowsableSlideshow = 4,
    TsSubPathInteractiveMenu = 5,
    TsSubPathTextSubtitle = 6,
    TsSubPathElementaryStreamPath = 7,
}

impl ClipApplicationType {
    pub const fn from_raw(val: u8) -> Option<Self> {
        match val {
            1 => Some(Self::TsMainPathMovie),
            2 => Some(Self::TsMainPathTimedSlideshow),
            3 => Some(Self::TsMainPathBrowsableSlideshow),
            4 => Some(Self::TsSubPathBrowsableSlideshow),
            5 => Some(Self::TsSubPathInteractiveMenu),
            6 => Some(Self::TsSubPathTextSubtitle),
            7 => Some(Self::TsSubPathElementaryStreamPath),
            _ => None,
        }
    }
}

/// Blu-ray stream coding type (`bd_stream_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum BlurayStreamCodingType {
    Mpeg1Video,
    Mpeg2Video,
    Vc1Video,
    H264Video,
    HevcVideo,
    Other(u8),
}

impl BlurayStreamCodingType {
    pub const fn from_raw(raw: u8) -> Self {
        match raw {
            BLURAY_STREAM_TYPE_VIDEO_MPEG1 => Self::Mpeg1Video,
            BLURAY_STREAM_TYPE_VIDEO_MPEG2 => Self::Mpeg2Video,
            BLURAY_STREAM_TYPE_VIDEO_VC1 => Self::Vc1Video,
            BLURAY_STREAM_TYPE_VIDEO_H264 => Self::H264Video,
            BD_STREAM_TYPE_VIDEO_HEVC => Self::HevcVideo,
            other => Self::Other(other),
        }
    }

    /// Return the MPEG-2/VC-1/H.264/HEVC sequence-end NALU/start-code byte used by `streamFlush`.
    pub const fn sequence_end_code(self) -> u8 {
        match self {
            Self::Mpeg1Video | Self::Mpeg2Video | Self::Other(_) => 0xB7,
            Self::Vc1Video | Self::H264Video => 0x0A,
            Self::HevcVideo => 0x48,
        }
    }
}

/// AACS error codes reported by `BLURAY_DISC_INFO`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum AacsErrorCode {
    #[default]
    None,
    CorruptedDisc,
    NoConfig,
    NoPk,
    NoCert,
    CertRevoked,
    MmcFailed,
}

impl AacsErrorCode {
    pub const fn error_message(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::CorruptedDisc => Some("Blu-ray Disc is corrupted."),
            Self::NoConfig => Some("Missing AACS configuration file!"),
            Self::NoPk => Some("No valid processing key found in AACS config file."),
            Self::NoCert => Some("No valid host certificate found in AACS config file."),
            Self::CertRevoked => Some("AACS Host certificate revoked."),
            Self::MmcFailed => Some("AACS MMC failed."),
        }
    }
}

/// Events emitted by libbluray (`BD_EVENT_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum BlurayEventKind {
    None,
    Error,
    ReadError,
    Encrypted,
    Angle,
    Title,
    Playlist,
    PlayItem,
    Chapter,
    Playmark,
    EndOfTitle,
    AudioStream,
    IgStream,
    PgTextstStream,
    PipPgTextstStream,
    SecondaryAudioStream,
    SecondaryVideoStream,
    PgTextst,
    PipPgTextst,
    SecondaryAudio,
    SecondaryVideo,
    SecondaryVideoSize,
    PlaylistStop,
    Discontinuity,
    Seek,
    Still,
    StillTime,
    SoundEffect,
    Idle,
    Popup,
    Menu,
    StereoscopicStatus,
    KeyInterestTable,
    UoMaskChanged,
    Unknown(u32),
}

impl BlurayEventKind {
    pub const fn debug_name(self) -> &'static str {
        match self {
            Self::None => "BD_EVENT_NONE",
            Self::Error => "BD_EVENT_ERROR",
            Self::ReadError => "BD_EVENT_READ_ERROR",
            Self::Encrypted => "BD_EVENT_ENCRYPTED",
            Self::Angle => "BD_EVENT_ANGLE",
            Self::Title => "BD_EVENT_TITLE",
            Self::Playlist => "BD_EVENT_PLAYLIST",
            Self::PlayItem => "BD_EVENT_PLAYITEM",
            Self::Chapter => "BD_EVENT_CHAPTER",
            Self::Playmark => "BD_EVENT_PLAYMARK",
            Self::EndOfTitle => "BD_EVENT_END_OF_TITLE",
            Self::AudioStream => "BD_EVENT_AUDIO_STREAM",
            Self::IgStream => "BD_EVENT_IG_STREAM",
            Self::PgTextstStream => "BD_EVENT_PG_TEXTST_STREAM",
            Self::PipPgTextstStream => "BD_EVENT_PIP_PG_TEXTST_STREAM",
            Self::SecondaryAudioStream => "BD_EVENT_SECONDARY_AUDIO_STREAM",
            Self::SecondaryVideoStream => "BD_EVENT_SECONDARY_VIDEO_STREAM",
            Self::PgTextst => "BD_EVENT_PG_TEXTST",
            Self::PipPgTextst => "BD_EVENT_PIP_PG_TEXTST",
            Self::SecondaryAudio => "BD_EVENT_SECONDARY_AUDIO",
            Self::SecondaryVideo => "BD_EVENT_SECONDARY_VIDEO",
            Self::SecondaryVideoSize => "BD_EVENT_SECONDARY_VIDEO_SIZE",
            Self::PlaylistStop => "BD_EVENT_PLAYLIST_STOP",
            Self::Discontinuity => "BD_EVENT_DISCONTINUITY",
            Self::Seek => "BD_EVENT_SEEK",
            Self::Still => "BD_EVENT_STILL",
            Self::StillTime => "BD_EVENT_STILL_TIME",
            Self::SoundEffect => "BD_EVENT_SOUND_EFFECT",
            Self::Idle => "BD_EVENT_IDLE",
            Self::Popup => "BD_EVENT_POPUP",
            Self::Menu => "BD_EVENT_MENU",
            Self::StereoscopicStatus => "BD_EVENT_STEREOSCOPIC_STATUS",
            Self::KeyInterestTable => "BD_EVENT_KEY_INTEREST_TABLE",
            Self::UoMaskChanged => "BD_EVENT_UO_MASK_CHANGED",
            Self::Unknown(_) => "BD_EVENT_UNKNOWN",
        }
    }
}

/// Blu-ray event (`BD_EVENT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct BlurayEvent {
    pub event: BlurayEventKind,
    pub param: u32,
}

impl BlurayEvent {
    pub const fn new(event: BlurayEventKind, param: u32) -> Self {
        Self { event, param }
    }
}

/// Blu-ray virtual keys (`BD_VK_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum BlurayVirtualKey {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Popup,
    MouseActivate,
}

/// Player settings keys (`BLURAY_PLAYER_SETTING_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum BlurayPlayerSetting {
    AudioLang,
    PgLang,
    MenuLang,
    RegionCode,
    PersistentStorage,
    JavaHome,
}

/// Title selection policy for `bd_get_titles`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum BlurayTitlesFilter {
    All,
    Relevant,
}

/// Mouse state (`vlc_mouse_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcMouseState {
    pub x: i32,
    pub y: i32,
    pub pressed_mask: u32,
}

impl VlcMouseState {
    pub const fn new() -> Self {
        Self {
            x: 0,
            y: 0,
            pressed_mask: 0,
        }
    }

    pub const fn has_moved(&self, newer: &Self) -> bool {
        self.x != newer.x || self.y != newer.y
    }

    pub const fn has_pressed(&self, newer: &Self, button: u32) -> bool {
        let bit = 1u32 << button;
        (self.pressed_mask & bit) == 0 && (newer.pressed_mask & bit) != 0
    }
}

/// Stream information inside a Blu-ray clip (`BLURAY_STREAM_INFO`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BlurayStreamInfo {
    pub pid: u16,
    pub coding_type: BlurayStreamCodingType,
    pub lang: [u8; 4],
}

impl BlurayStreamInfo {
    pub fn lang_str(&self) -> String {
        let raw = &self.lang[..3.min(self.lang.len())];
        let len = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
        String::from_utf8_lossy(&raw[..len]).into_owned()
    }
}

/// Clip information inside a playlist (`BLURAY_CLIP_INFO`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BlurayClipInfo {
    pub clip_id: [u8; 6],
    pub start_time: u64,
    pub in_time: u64,
    pub pkt_count: u64,
    pub application_type: Option<ClipApplicationType>,
    pub video_streams: Vec<BlurayStreamInfo>,
    pub audio_streams: Vec<BlurayStreamInfo>,
    pub pg_streams: Vec<BlurayStreamInfo>,
    pub ig_streams: Vec<BlurayStreamInfo>,
    pub sec_audio_streams: Vec<BlurayStreamInfo>,
    pub sec_video_streams: Vec<BlurayStreamInfo>,
}

/// Chapter marker (`BLURAY_TITLE_CHAPTER`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct BlurayChapter {
    pub start: u64,
    pub clip_ref: usize,
}

/// Playlist / Title metadata (`BLURAY_TITLE_INFO`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BlurayTitleInfo {
    pub duration: u64,
    pub clips: Vec<BlurayClipInfo>,
    pub chapters: Vec<BlurayChapter>,
}

/// Disc metadata title entry (`BLURAY_TITLE`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BlurayDiscTitleMeta {
    pub name: Option<String>,
    pub interactive: bool,
}

/// Disc information (`BLURAY_DISC_INFO`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BlurayDiscInfo {
    pub bluray_detected: bool,
    pub first_play_supported: bool,
    pub top_menu_supported: bool,
    pub num_hdmv_titles: u32,
    pub num_bdj_titles: u32,
    pub num_unsupported_titles: u32,
    pub num_titles: u32,
    pub aacs_detected: bool,
    pub libaacs_detected: bool,
    pub aacs_handled: bool,
    pub aacs_error_code: AacsErrorCode,
    pub bdplus_detected: bool,
    pub libbdplus_detected: bool,
    pub bdplus_handled: bool,
    pub bdj_detected: bool,
    pub bdj_supported: bool,
    pub libjvm_detected: bool,
    pub bdj_handled: bool,
    pub first_play_interactive: bool,
    pub titles: Vec<BlurayDiscTitleMeta>,
}

/// Thumbnail entry (`META_THUMBNAIL`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BlurayMetaThumbnail {
    pub path: String,
}

/// Disc DL metadata (`META_DL`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BlurayMetaDl {
    pub di_name: String,
    pub language_code: String,
    pub filename: String,
    pub di_alternative: String,
    pub di_set_number: u32,
    pub di_num_sets: u32,
    pub thumbnails: Vec<BlurayMetaThumbnail>,
}

/// Seekpoint / chapter entry (`seekpoint_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Seekpoint {
    pub time_offset: VlcTick,
    pub name: Option<String>,
}

/// Title entry (`input_title_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputTitle {
    pub name: Option<String>,
    pub length: VlcTick,
    pub flags: u32,
    pub seekpoints: Vec<Seekpoint>,
}

/// Input attachment (`input_attachment_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: Option<String>,
    pub description: String,
    pub data: Vec<u8>,
}

/// Palette color entry (`BD_PG_PALETTE_ENTRY`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct BlurayPaletteEntry {
    pub y: u8,
    pub cb: u8,
    pub cr: u8,
    pub t: u8,
}

/// PG RLE run element (`BD_PG_RLE_ELEM`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct BlurayRleElem {
    pub len: u16,
    pub color: u8,
}

/// PG overlay command (`bd_overlay_cmd_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum BlurayOverlayCmd {
    Init,
    Close,
    Clear,
    Flush,
    Draw,
    Wipe,
}

/// PG overlay payload (`BD_OVERLAY`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BlurayOverlayEvent {
    pub cmd: BlurayOverlayCmd,
    pub plane: usize,
    pub x: i32,
    pub y: i32,
    pub w: u16,
    pub h: u16,
    pub img: Option<Vec<BlurayRleElem>>,
    pub palette: Option<Vec<BlurayPaletteEntry>>,
}

/// ARGB overlay command (`bd_argb_overlay_cmd_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum BlurayArgbOverlayCmd {
    Init,
    Close,
    Flush,
    Draw,
}

/// BD-J ARGB overlay payload (`BD_ARGB_OVERLAY`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BlurayArgbOverlayEvent {
    pub cmd: BlurayArgbOverlayCmd,
    pub plane: usize,
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    pub stride: u16,
    pub argb: Vec<u32>,
}

/// Subpicture region (`subpicture_region_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SubpictureRegion {
    pub x: i32,
    pub y: i32,
    pub width: u16,
    pub height: u16,
    pub chroma: VlcFourcc,
    pub pitch: usize,
    pub pixels: Vec<u8>,
    pub palette: Option<Vec<[u8; 4]>>,
    pub absolute: bool,
    pub in_window: bool,
    pub align: i32,
    pub alpha: u8,
}

impl SubpictureRegion {
    pub fn new(chroma: VlcFourcc, width: u16, height: u16, stride_pixels: u16) -> Self {
        let bpp = if chroma == VLC_CODEC_YUVP { 1 } else { 4 };
        let pitch = (stride_pixels as usize).max(width as usize) * bpp;
        let pixels = vec![0u8; pitch * (height as usize)];
        let palette = if chroma == VLC_CODEC_YUVP {
            Some(vec![[0u8; 4]; 256])
        } else {
            None
        };
        Self {
            x: 0,
            y: 0,
            width,
            height,
            chroma,
            pitch,
            pixels,
            palette,
            absolute: true,
            in_window: false,
            align: 0,
            alpha: 0xff,
        }
    }
}

/// Subpicture representation passed to the video output (`subpicture_t`).
#[derive(Debug, Clone)]
pub struct BluraySubpicture {
    pub original_width: u16,
    pub original_height: u16,
    pub regions: Vec<SubpictureRegion>,
    pub updater: Arc<Mutex<BluraySpuUpdaterState>>,
}

impl PartialEq for BluraySubpicture {
    fn eq(&self, other: &Self) -> bool {
        self.original_width == other.original_width
            && self.original_height == other.original_height
            && self.regions == other.regions
            && Arc::ptr_eq(&self.updater, &other.updater)
    }
}

impl Eq for BluraySubpicture {}

/// Shared state linking `BluraySubpicture` and `BlurayOverlay` (`bluray_spu_updater_sys_t`).
#[derive(Debug, Default)]
pub struct BluraySpuUpdaterState {
    pub overlay_plane: Option<usize>,
    pub ref_cnt: usize,
}

impl BluraySpuUpdaterState {
    pub fn unref(&mut self) -> usize {
        self.ref_cnt = self.ref_cnt.saturating_sub(1);
        self.overlay_plane = None;
        self.ref_cnt
    }
}

/// Per-plane overlay state (`bluray_overlay_t`).
#[derive(Debug, Clone)]
pub struct BlurayOverlay {
    pub on_vout: bool,
    pub status: OverlayStatus,
    pub regions: Vec<SubpictureRegion>,
    pub width: u16,
    pub height: u16,
    pub updater: Option<Arc<Mutex<BluraySpuUpdaterState>>>,
}

impl BlurayOverlay {
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            on_vout: false,
            status: OverlayStatus::Closed,
            regions: Vec::new(),
            width,
            height,
            updater: None,
        }
    }
}

/// Elementary stream descriptor (`es_format_t` subset used by `bluray.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BlurayEsFormat {
    pub id: i32,
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub group: i32,
    pub priority: i32,
    pub packetized: bool,
    pub language: Option<String>,
    pub width: u32,
    pub height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

impl BlurayEsFormat {
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            id: -1,
            cat,
            codec,
            group: 0,
            priority: 0,
            packetized: false,
            language: None,
            width: 0,
            height: 0,
            frame_rate: 0,
            frame_rate_base: 1,
        }
    }

    pub fn is_similar(&self, other: &Self) -> bool {
        self.cat == other.cat
            && self.codec == other.codec
            && self.width == other.width
            && self.height == other.height
            && self.frame_rate == other.frame_rate
            && self.frame_rate_base == other.frame_rate_base
    }
}

/// Local ES index entry (`es_pair_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsPair {
    pub fmt: BlurayEsFormat,
    pub es_id: usize,
    pub next_block_flags: u32,
    pub recycling: bool,
}

/// Commands emitted by `BlurayEsOut` toward downstream `es_out_t` / `timestamps_filter`.
#[derive(Debug, Clone, PartialEq)]
pub enum EsOutAction {
    Add { es_id: usize, fmt: BlurayEsFormat },
    SetEs { es_id: usize },
    UnsetEs { es_id: usize },
    SetEsFmt { es_id: usize, fmt: BlurayEsFormat },
    Del { es_id: usize },
    Send { es_id: usize, frame: VlcFrame },
    SetPcr(VlcTick),
    ResetPcr,
    Drain,
    AddOverlay { plane: usize, subpicture: BluraySubpicture },
    DelOverlay { plane: usize, channel: usize },
    SetMouseEvent { video_es_id: usize },
    TsFilterReset,
}

/// Downstream sink for `BlurayEsOut` actions.
pub trait EsOutSink {
    fn on_action(&mut self, action: EsOutAction) -> VlcResult<()>;
    fn is_empty(&self) -> bool {
        true
    }
}

/// Default in-memory recording sink for `BlurayEsOut`.
#[derive(Debug, Default)]
pub struct RecordingEsOutSink {
    pub actions: Vec<EsOutAction>,
    pub empty: bool,
}

impl RecordingEsOutSink {
    pub fn new() -> Self {
        Self {
            actions: Vec::new(),
            empty: true,
        }
    }
}

impl EsOutSink for RecordingEsOutSink {
    fn on_action(&mut self, action: EsOutAction) -> VlcResult<()> {
        if matches!(action, EsOutAction::Send { .. }) {
            self.empty = false;
        } else if matches!(action, EsOutAction::ResetPcr | EsOutAction::Drain) {
            self.empty = true;
        }
        self.actions.push(action);
        Ok(())
    }

    fn is_empty(&self) -> bool {
        self.empty
    }
}

/// Fake `es_out` multiplexer managing ES PID recycling, low-delay, and overlay channels (`bluray_esout_priv_t`).
#[derive(Debug)]
pub struct BlurayEsOut {
    next_es_id: usize,
    next_channel_id: usize,
    pub es_pairs: Vec<EsPair>,
    pub entered_recycling: bool,
    pub restart_decoders_on_reuse: bool,
    pub discontinuity: bool,
    pub disable_output: bool,
    pub lowdelay: bool,
    pub selected_audio_pid: i32,
    pub selected_spu_pid: i32,
    pub overlay_video_es: Option<usize>,
    pub overlay_channels: [Option<usize>; MAX_OVERLAY],
}

impl Default for BlurayEsOut {
    fn default() -> Self {
        Self::new()
    }
}

impl BlurayEsOut {
    pub fn new() -> Self {
        Self {
            next_es_id: 1,
            next_channel_id: 1,
            es_pairs: Vec::new(),
            entered_recycling: false,
            restart_decoders_on_reuse: true,
            discontinuity: false,
            disable_output: false,
            lowdelay: false,
            selected_audio_pid: -1,
            selected_spu_pid: -1,
            overlay_video_es: None,
            overlay_channels: [None; MAX_OVERLAY],
        }
    }

    pub fn find_by_pid(&self, pid: i32) -> Option<usize> {
        self.es_pairs.iter().position(|p| p.fmt.id == pid)
    }

    pub fn find_by_es(&self, es_id: usize) -> Option<usize> {
        self.es_pairs.iter().position(|p| p.es_id == es_id)
    }

    pub fn find_unused(&self) -> Option<usize> {
        self.es_pairs.iter().position(|p| p.recycling)
    }

    /// Add or reuse an elementary stream (`bluray_esOutAddUnlocked`).
    pub fn add_es(
        &mut self,
        sink: &mut dyn EsOutSink,
        raw_fmt: &BlurayEsFormat,
        clip_info: Option<&BlurayClipInfo>,
        spu_enable: bool,
    ) -> VlcResult<Option<usize>> {
        let mut fmt = raw_fmt.clone();
        let mut select = false;

        match fmt.cat {
            EsCategory::Video => {
                if self.lowdelay {
                    fmt.frame_rate = 1;
                    fmt.frame_rate_base = 1;
                    fmt.packetized = true;
                }
                fmt.priority = ES_PRIORITY_NOT_SELECTABLE;
                select = raw_fmt.id == BLURAY_PRIMARY_VIDEO_PID as i32;
            }
            EsCategory::Audio => {
                if self.selected_audio_pid != -1 {
                    if self.selected_audio_pid == raw_fmt.id {
                        select = true;
                    }
                    fmt.priority = ES_PRIORITY_NOT_SELECTABLE;
                }
                set_stream_lang(clip_info, &mut fmt);
            }
            EsCategory::Spu => {
                if self.selected_spu_pid != -1 {
                    if self.selected_spu_pid == raw_fmt.id {
                        select = spu_enable;
                    }
                    fmt.priority = ES_PRIORITY_NOT_SELECTABLE;
                }
                set_stream_lang(clip_info, &mut fmt);
            }
            _ => {}
        }

        let mut out_es_id = None;
        if raw_fmt.id >= 0 {
            if let Some(idx) = self.find_by_pid(raw_fmt.id) {
                self.es_pairs[idx].recycling = false;
                let es_id = self.es_pairs[idx].es_id;
                let needs_reset = !raw_fmt.is_similar(&self.es_pairs[idx].fmt)
                    || raw_fmt.packetized != self.es_pairs[idx].fmt.packetized
                    || fmt.language.as_deref().unwrap_or("")
                        != self.es_pairs[idx].fmt.language.as_deref().unwrap_or("")
                    || self.restart_decoders_on_reuse;
                if needs_reset {
                    sink.on_action(EsOutAction::SetEsFmt {
                        es_id,
                        fmt: fmt.clone(),
                    })?;
                }
                self.es_pairs[idx].fmt = fmt.clone();
                out_es_id = Some(es_id);
            } else {
                let es_id = self.next_es_id;
                self.next_es_id += 1;
                sink.on_action(EsOutAction::Add {
                    es_id,
                    fmt: fmt.clone(),
                })?;
                self.es_pairs.push(EsPair {
                    fmt: fmt.clone(),
                    es_id,
                    next_block_flags: 0,
                    recycling: false,
                });
                out_es_id = Some(es_id);
            }

            if select {
                if let Some(es_id) = out_es_id {
                    sink.on_action(EsOutAction::SetEs { es_id })?;
                }
            }
        }

        if let Some(es_id) = out_es_id {
            if fmt.cat == EsCategory::Video && select {
                sink.on_action(EsOutAction::SetMouseEvent { video_es_id: es_id })?;
                self.overlay_video_es = Some(es_id);
            }
        }

        Ok(out_es_id)
    }

    /// Garbage-collect non-reused ES entries (`bluray_esOutDeleteNonReusedESUnlocked`).
    pub fn delete_non_reused_es(&mut self, sink: &mut dyn EsOutSink) -> VlcResult<()> {
        if !self.entered_recycling {
            return Ok(());
        }
        self.entered_recycling = false;
        self.restart_decoders_on_reuse = true;

        while let Some(idx) = self.find_unused() {
            let pair = self.es_pairs.remove(idx);
            if self.overlay_video_es == Some(pair.es_id) {
                self.overlay_video_es = None;
            }
            sink.on_action(EsOutAction::Del { es_id: pair.es_id })?;
        }
        Ok(())
    }

    /// Forward an ES frame (`bluray_esOutSend`).
    pub fn send(
        &mut self,
        sink: &mut dyn EsOutSink,
        es_id: usize,
        mut frame: VlcFrame,
    ) -> VlcResult<()> {
        self.delete_non_reused_es(sink)?;

        if self.discontinuity {
            self.discontinuity = false;
        }

        if let Some(idx) = self.find_by_es(es_id) {
            let flags = self.es_pairs[idx].next_block_flags;
            if flags != 0 {
                frame.flags |= flags;
                self.es_pairs[idx].next_block_flags = 0;
            }
        }

        if self.disable_output {
            return Ok(());
        }

        sink.on_action(EsOutAction::Send { es_id, frame })
    }

    /// Mark an ES for recycling (`bluray_esOutDel`).
    pub fn del_es(&mut self, es_id: usize) {
        if self.discontinuity {
            self.discontinuity = false;
        }
        if let Some(idx) = self.find_by_es(es_id) {
            self.es_pairs[idx].recycling = true;
            self.entered_recycling = true;
        }
    }

    /// Select or unselect an ES by PID (`BLURAY_ES_OUT_CONTROL_SET/UNSET_ES_BY_PID`).
    pub fn set_es_by_pid(
        &mut self,
        sink: &mut dyn EsOutSink,
        stream_type: BlurayEventKind,
        pid: i32,
        select: bool,
    ) -> VlcResult<()> {
        match stream_type {
            BlurayEventKind::AudioStream => self.selected_audio_pid = pid,
            BlurayEventKind::PgTextstStream => self.selected_spu_pid = pid,
            _ => {}
        }

        let idx = self
            .find_by_pid(pid)
            .ok_or_else(|| VlcError::NotFound(format!("PID {pid} not registered in ES table")))?;
        let es_id = self.es_pairs[idx].es_id;
        if select {
            sink.on_action(EsOutAction::SetEs { es_id })
        } else {
            sink.on_action(EsOutAction::UnsetEs { es_id })
        }
    }

    /// Create an overlay channel on the video ES (`BLURAY_ES_OUT_CONTROL_CREATE_OVERLAY`),
    /// synthesizing a 1080p I420 black background frame if no video ES exists yet (BD-J menus).
    pub fn create_overlay(
        &mut self,
        sink: &mut dyn EsOutSink,
        plane: usize,
        subpicture: BluraySubpicture,
        now: VlcTick,
    ) -> VlcResult<()> {
        if plane >= MAX_OVERLAY {
            return Err(VlcError::InvalidArg("overlay plane out of range".into()));
        }

        if self.overlay_video_es.is_none() {
            let mut fmt = BlurayEsFormat::new(EsCategory::Video, VLC_CODEC_I420);
            fmt.width = 1920;
            fmt.height = 1080;
            fmt.priority = ES_PRIORITY_NOT_SELECTABLE;
            fmt.id = BLURAY_PRIMARY_VIDEO_PID as i32;
            fmt.group = 1;
            fmt.frame_rate = 1;
            fmt.frame_rate_base = 1;
            fmt.packetized = true;

            if let Some(video_es_id) = self.add_es(sink, &fmt, None, true)? {
                self.overlay_video_es = Some(video_es_id);
                send_background_image(sink, video_es_id, 1920, 1080, now)?;
            }
        }

        if self.overlay_video_es.is_some() {
            let ch = self.next_channel_id;
            self.next_channel_id += 1;
            self.overlay_channels[plane] = Some(ch);
            sink.on_action(EsOutAction::AddOverlay { plane, subpicture })?;
            Ok(())
        } else {
            Err(VlcError::Generic("no video ES available for overlay".into()))
        }
    }

    /// Remove an overlay channel (`BLURAY_ES_OUT_CONTROL_DELETE_OVERLAY`).
    pub fn delete_overlay(&mut self, sink: &mut dyn EsOutSink, plane: usize) -> VlcResult<()> {
        if plane < MAX_OVERLAY {
            if let (Some(_), Some(channel)) = (self.overlay_video_es, self.overlay_channels[plane])
            {
                self.overlay_channels[plane] = None;
                return sink.on_action(EsOutAction::DelOverlay { plane, channel });
            }
        }
        Err(VlcError::Generic("overlay channel not active".into()))
    }
}

/// Configuration options registered in `bluray.c` module descriptor.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BlurayConfig {
    pub menu: bool,
    pub region: char,
    pub java_home: Option<String>,
    pub persistent_storage: bool,
    pub audio_language: String,
    pub sub_language: String,
    pub menu_language: String,
    pub disc_caching_ms: i64,
    pub default_dvd_device: Option<String>,
}

impl Default for BlurayConfig {
    fn default() -> Self {
        Self {
            menu: true,
            region: 'B',
            java_home: None,
            persistent_storage: true,
            audio_language: LANGUAGE_DEFAULT.to_string(),
            sub_language: LANGUAGE_DEFAULT.to_string(),
            menu_language: LANGUAGE_DEFAULT.to_string(),
            disc_caching_ms: 300,
            default_dvd_device: None,
        }
    }
}

/// Outcome of a single `blurayDemux` step.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum BlurayDemuxStatus {
    /// Read/handled data successfully.
    Success,
    /// No data available right now; caller may yield/wait `delay` before next poll.
    Yield(VlcTick),
    /// Normal end-of-stream (menuless mode).
    Eof,
}

/// Control query passed to `BlurayDemux::control`.
#[derive(Debug, Clone, PartialEq)]
pub enum BlurayControlQuery {
    CanSeek,
    CanPause,
    CanControlPace,
    GetPtsDelay,
    SetPauseState(bool),
    SetEs(i32),
    SetEsList,
    SetTitle(i32),
    SetSeekpoint(i32),
    TestAndClearFlags(u32),
    GetTitle,
    GetSeekpoint,
    GetTitleInfo,
    GetLength,
    SetTime(VlcTick),
    GetTime,
    GetPosition,
    SetPosition(f64),
    GetMeta,
    GetAttachments,
    NavActivate,
    NavUp,
    NavDown,
    NavLeft,
    NavRight,
    NavPopup,
    NavMenu,
    GetType,
    CanRecord,
    GetFps,
}

/// Control response returned by `BlurayDemux::control`.
#[derive(Debug, Clone, PartialEq)]
pub enum BlurayControlReply {
    Ack,
    Bool(bool),
    Tick(VlcTick),
    Int(i32),
    Flags(u32),
    Position(f64),
    TitleInfos {
        titles: Vec<InputTitle>,
        title_offset: i32,
        chapter_offset: i32,
    },
    Meta(VlcMeta),
    Attachments(Vec<InputAttachment>),
}

/// Abstract Blu-ray backend trait mirroring the `libbluray` API surface used by `bluray.c`.
pub trait BlurayBackend {
    fn disc_info(&self) -> &BlurayDiscInfo;
    fn meta(&self) -> Option<&BlurayMetaDl>;
    fn meta_file(&self, path: &str) -> VlcResult<Vec<u8>>;
    fn set_player_setting(&mut self, setting: BlurayPlayerSetting, value: u32) -> VlcResult<()>;
    fn set_player_setting_str(&mut self, setting: BlurayPlayerSetting, value: &str) -> VlcResult<()>;
    fn get_titles(&mut self, filter: BlurayTitlesFilter, min_title_length: u32) -> u32;
    fn get_main_title(&self) -> u32;
    fn get_current_title(&self) -> u32;
    fn get_title_info(&self, title_idx: u32, angle: u32) -> Option<BlurayTitleInfo>;
    fn get_playlist_info(&self, playlist: u32, angle: u32) -> Option<BlurayTitleInfo>;
    fn get_clip_application_type(&self, clip: u32) -> Option<ClipApplicationType>;
    fn play(&mut self) -> bool;
    fn play_title(&mut self, title: u32) -> bool;
    fn select_title(&mut self, title: u32) -> bool;
    fn menu_call(&mut self, pts: i64) -> i32;
    fn select_stream(&mut self, stream_type: i32, stream_id: u32, enable: u32);
    fn set_rate(&mut self, rate: u32) -> i32;
    fn seek_chapter(&mut self, chapter: u32);
    fn seek_time(&mut self, tick_90khz: u64);
    fn tell_time(&self) -> u64;
    fn read(&mut self, buf: &mut [u8]) -> i32;
    fn read_ext(&mut self, buf: &mut [u8]) -> (i32, BlurayEvent);
    fn get_event(&mut self) -> Option<BlurayEvent>;
    fn read_skip_still(&mut self);
    fn mouse_select(&mut self, pts: i64, x: i32, y: i32);
    fn user_input(&mut self, pts: i64, key: BlurayVirtualKey) -> i32;
}

/// Complete state of the ported `modules/access/bluray.c` demuxer (`demux_sys_t`).
pub struct BlurayDemux<B: BlurayBackend, S: EsOutSink> {
    pub backend: B,
    pub sink: S,
    pub es_out: BlurayEsOut,
    pub config: BlurayConfig,
    pub bd_path: Option<String>,
    pub draining: bool,
    pub titles: Vec<InputTitle>,
    pub main_title: usize,
    pub cur_title: usize,
    pub cur_seekpoint: usize,
    pub updates: u32,
    pub events_delayed: Vec<BlurayEvent>,
    pub pl_info: Option<BlurayTitleInfo>,
    pub cur_clip_idx: Option<usize>,
    pub clip_application_type: Option<ClipApplicationType>,
    pub attachments: Vec<InputAttachment>,
    pub cover_idx: Option<usize>,
    pub meta: Option<BlurayMetaDl>,
    pub fatal_error: bool,
    pub menu: bool,
    pub menu_open: bool,
    pub popup_available: bool,
    pub still_end_time: VlcTick,
    pub overlays: [Option<BlurayOverlay>; MAX_OVERLAY],
    pub old_mouse: VlcMouseState,
    pub spu_enable: bool,
    pub flushed: bool,
    pub pl_playing: bool,
    pub parser_generation: u64,
    pub parser_packets: VecDeque<Vec<u8>>,
    pub diagnostics: Vec<String>,
}

/// Descriptor tag checksum validation (ECMA-167, 3/7.2).
///
/// Mirrors `decode_descriptor_tag` in `bluray.c`.
pub fn decode_descriptor_tag(buf: &[u8]) -> Option<u16> {
    if buf.len() < 16 {
        return None;
    }
    let id = (buf[0] as u16) | ((buf[1] as u16) << 8);
    let mut checksum: u8 = 0;
    for &b in &buf[..4] {
        checksum = checksum.wrapping_add(b);
    }
    for &b in &buf[5..16] {
        checksum = checksum.wrapping_add(b);
    }
    if checksum != buf[4] {
        None
    } else {
        Some(id)
    }
}

/// Probe a seekable byte stream (`probeStream`): must have at least 2048 leading zero bytes.
pub fn probe_stream<R: Read>(reader: &mut R) -> VlcResult<()> {
    let mut sector = [0u8; UDF_SECTOR_SIZE];
    reader
        .read_exact(&mut sector)
        .map_err(|e| VlcError::Io(e.to_string()))?;
    if sector.iter().any(|&b| b != 0) {
        return Err(VlcError::Generic("first sector is not zero-filled".into()));
    }
    Ok(())
}

/// Probe a local file or ISO image reader (`probeFile`):
/// sector 0 must be all zeros and sector 256 must hold an ECMA-167 AVDP descriptor (tag ID `2`).
pub fn probe_reader<R: Read + Seek>(reader: &mut R) -> VlcResult<()> {
    probe_stream(reader)?;

    reader
        .seek(SeekFrom::Start(UDF_AVDP_SECTOR * UDF_SECTOR_SIZE as u64))
        .map_err(|e| VlcError::Io(e.to_string()))?;

    let mut tag = [0u8; 16];
    reader
        .read_exact(&mut tag)
        .map_err(|e| VlcError::Io(e.to_string()))?;

    match decode_descriptor_tag(&tag) {
        Some(UDF_AVDP_TAG_ID) => Ok(()),
        _ => Err(VlcError::Generic("invalid AVDP descriptor tag".into())),
    }
}

/// Probe a local Blu-ray image path on disk (`probeFile`).
pub fn probe_file(path: &Path) -> VlcResult<()> {
    let mut file = File::open(path).map_err(|e| VlcError::Io(e.to_string()))?;
    let meta = file.metadata().map_err(|e| VlcError::Io(e.to_string()))?;
    if !meta.is_file() {
        return Err(VlcError::Generic("not a regular file".into()));
    }
    probe_reader(&mut file)
}

/// Parse region letter `'A'`, `'B'`, or `'C'` into a `0..=2` index (defaulting to `REGION_DEFAULT`).
pub fn parse_region_index(region: Option<&str>) -> usize {
    let Some(s) = region else {
        return REGION_DEFAULT;
    };
    match s.as_bytes().first().copied() {
        Some(b'A') | Some(b'a') => 0,
        Some(b'B') | Some(b'b') => 1,
        Some(b'C') | Some(b'c') => 2,
        _ => REGION_DEFAULT,
    }
}

/// Extract first 3-char ISO 639-2/T language code from a comma-separated preference (`DemuxGetLanguageCode`).
pub fn normalize_language_code(value: Option<&str>) -> &str {
    let Some(raw) = value else {
        return LANGUAGE_DEFAULT;
    };
    let first = raw.split(',').next().unwrap_or("").trim();
    if first.len() == 3 && first.chars().all(|c| c.is_ascii_alphabetic()) {
        first
    } else {
        LANGUAGE_DEFAULT
    }
}

/// Validate disc AACS and BD+ copy-protection capabilities (`blurayOpen` checks).
pub fn validate_disc_protection(disc_info: &BlurayDiscInfo, forced: bool) -> VlcResult<()> {
    if !disc_info.bluray_detected {
        let msg = if forced {
            "Path doesn't appear to be a Blu-ray"
        } else {
            "Not a Blu-ray disc"
        };
        return Err(VlcError::Generic(msg.into()));
    }

    if disc_info.aacs_detected {
        if !disc_info.libaacs_detected {
            return Err(VlcError::Unsupported(
                "This Blu-ray Disc needs a library for AACS decoding, and your system does not have it.".into(),
            ));
        }
        if !disc_info.aacs_handled {
            if let Some(msg) = disc_info.aacs_error_code.error_message() {
                return Err(VlcError::Generic(msg.into()));
            }
        }
    }

    if disc_info.bdplus_detected {
        if !disc_info.libbdplus_detected {
            return Err(VlcError::Unsupported(
                "This Blu-ray Disc needs a library for BD+ decoding, and your system does not have it.".into(),
            ));
        }
        if !disc_info.bdplus_handled {
            return Err(VlcError::Generic(
                "Your system BD+ decoding library does not work. Missing configuration?".into(),
            ));
        }
    }

    Ok(())
}

/// Construct a 192-byte M2TS discontinuity packet (`writeTsPacketWDiscontinuity`).
pub fn write_ts_packet_with_discontinuity(pid: u16, payload: &[u8]) -> VlcResult<[u8; M2TS_PACKET_SIZE]> {
    if payload.len() > M2TS_PACKET_SIZE - M2TS_DISCONTINUITY_HEADER_LEN {
        return Err(VlcError::InvalidArg(
            "discontinuity TS payload exceeds 167 bytes".into(),
        ));
    }

    let mut pkt = [0xFFu8; M2TS_PACKET_SIZE];
    let adaptation_control = if payload.is_empty() { 0x20 } else { 0x30 };
    let adaptation_len = (M2TS_PACKET_SIZE - (4 + 5) - payload.len()) as u8;

    let ts_header: [u8; M2TS_DISCONTINUITY_HEADER_LEN] = [
        0x00,
        0x00,
        0x00,
        0x00, // TP extra header (ATC)
        0x47,
        0x40 | (((pid & 0x1f00) >> 8) as u8),
        (pid & 0xFF) as u8,
        adaptation_control,
        adaptation_len,
        0x82, // discontinuity indicator + private data
        0x0E, // private data size
        b'V',
        b'L',
        b'C',
        b'_',
        b'D',
        b'I',
        b'S',
        b'C',
        b'O',
        b'N',
        b'T',
        b'I',
        b'N',
        b'U',
    ];

    pkt[..M2TS_DISCONTINUITY_HEADER_LEN].copy_from_slice(&ts_header);
    if !payload.is_empty() {
        let start = M2TS_PACKET_SIZE - payload.len();
        pkt[start..].copy_from_slice(payload);
    }
    Ok(pkt)
}

/// Build the sequence-end PES TS flush packet (`streamFlush`).
pub fn build_sequence_end_packet(coding_type: BlurayStreamCodingType) -> [u8; M2TS_PACKET_SIZE] {
    let eos = coding_type.sequence_end_code();
    let seq_end_pes: [u8; 14] = [
        0x00, 0x00, 0x01, 0xe0, 0x00, 0x08, 0x80, 0x00, 0x00, // PES header
        0x00, 0x00, 0x01, eos,  // sequence end
        0x00, // HEVC 2nd NAL byte / padding
    ];
    // 14 <= 167, so this never fails.
    write_ts_packet_with_discontinuity(BLURAY_PRIMARY_VIDEO_PID, &seq_end_pes)
        .expect("14-byte PES fits inside 192-byte M2TS discontinuity packet")
}

/// Detect pathological Blu-ray playlists made of repeating dummy chapters (`blurayTitleIsRepeating`).
pub fn bluray_title_is_repeating(
    title_info: &BlurayTitleInfo,
    repeats: usize,
    ratio: usize,
) -> bool {
    if title_info.chapters.is_empty() {
        return false;
    }

    let mut prev: Option<&BlurayClipInfo> = None;
    let mut max_repeats = 0usize;
    let mut sequence = 0usize;

    for ch in &title_info.chapters {
        if let Some(clip) = title_info.clips.get(ch.clip_ref) {
            let is_reset = match prev {
                None => true,
                Some(p) => {
                    clip.start_time == 0
                        || clip.clip_id != p.clip_id
                        || p.in_time != clip.in_time
                        || p.pkt_count != clip.pkt_count
                }
            };
            if is_reset {
                sequence = 0;
                prev = Some(clip);
            } else {
                if max_repeats < sequence {
                    max_repeats = sequence;
                }
                sequence += 1;
            }
        }
    }

    max_repeats > repeats && (100 * max_repeats / title_info.chapters.len()) >= ratio
}

/// Populate `InputTitle` length and chapter seekpoints from `BlurayTitleInfo` (`blurayUpdateTitleInfo`).
pub fn update_title_info(title: &mut InputTitle, title_info: &BlurayTitleInfo) {
    title.length = from_scale_nz(title_info.duration);
    title.seekpoints.clear();

    if bluray_title_is_repeating(title_info, 50, 90) {
        return;
    }

    for ch in &title_info.chapters {
        title.seekpoints.push(Seekpoint {
            time_offset: from_scale_nz(ch.start),
            name: None,
        });
    }
}

/// Send a solid black I420 frame to initialize the video output for BD-J menus (`bluraySendBackgroundImage`).
pub fn send_background_image(
    sink: &mut dyn EsOutSink,
    video_es_id: usize,
    width: u32,
    height: u32,
    now: VlcTick,
) -> VlcResult<()> {
    let y_len = (width as usize).saturating_mul(height as usize);
    let uv_len = y_len / 2;
    let mut buf = vec![0u8; y_len + uv_len];
    for b in &mut buf[y_len..] {
        *b = 0x80;
    }

    let pts = now + vlc_tick_from_ms(40);
    let mut frame = VlcFrame::new(buf);
    frame.dts = pts;
    frame.pts = pts;

    sink.on_action(EsOutAction::SetPcr(pts - vlc_tick_from_ms(40)))?;
    sink.on_action(EsOutAction::SetEs { es_id: video_es_id })?;
    sink.on_action(EsOutAction::Send {
        es_id: video_es_id,
        frame,
    })?;
    sink.on_action(EsOutAction::SetMouseEvent { video_es_id })?;
    sink.on_action(EsOutAction::SetPcr(pts))?;
    Ok(())
}

/// Lookup a stream by PID inside a clip (`blurayGetStreamInfoByPIDUnlocked`) and assign its language.
fn set_stream_lang(clip_info: Option<&BlurayClipInfo>, fmt: &mut BlurayEsFormat) {
    let Some(clip) = clip_info else {
        return;
    };
    let pid = fmt.id;
    let lists = [
        clip.audio_streams.as_slice(),
        clip.pg_streams.as_slice(),
        clip.ig_streams.as_slice(),
        clip.sec_audio_streams.as_slice(),
        clip.sec_video_streams.as_slice(),
    ];
    for streams in lists {
        if let Some(stream) = streams.iter().find(|s| i32::from(s.pid) == pid) {
            fmt.language = Some(stream.lang_str());
            return;
        }
    }
}

impl<B: BlurayBackend, S: EsOutSink> BlurayDemux<B, S> {
    /// Open and initialize a Blu-ray demuxer instance (`blurayOpen`).
    pub fn open(
        mut backend: B,
        sink: S,
        config: BlurayConfig,
        bd_path: Option<String>,
        forced: bool,
    ) -> VlcResult<Self> {
        let mut diagnostics = Vec::new();
        let disc_info = backend.disc_info().clone();

        validate_disc_protection(&disc_info, forced)?;

        let region_idx = parse_region_index(Some(&config.region.to_string()));
        backend.set_player_setting(BlurayPlayerSetting::RegionCode, 1u32 << region_idx)?;
        backend.set_player_setting(
            BlurayPlayerSetting::PersistentStorage,
            u32::from(config.persistent_storage),
        )?;
        if let Some(java_home) = &config.java_home {
            backend.set_player_setting_str(BlurayPlayerSetting::JavaHome, java_home)?;
        }

        let audio_lang = normalize_language_code(Some(&config.audio_language)).to_string();
        let sub_lang = normalize_language_code(Some(&config.sub_language)).to_string();
        let menu_lang = normalize_language_code(Some(&config.menu_language)).to_string();
        backend.set_player_setting_str(BlurayPlayerSetting::AudioLang, &audio_lang)?;
        backend.set_player_setting_str(BlurayPlayerSetting::PgLang, &sub_lang)?;
        backend.set_player_setting_str(BlurayPlayerSetting::MenuLang, &menu_lang)?;

        let meta = backend.meta().cloned();
        if meta.is_none() {
            diagnostics.push("Failed to get meta info.".to_string());
        }

        let mut menu = config.menu;
        if menu && disc_info.bdj_detected && !disc_info.bdj_handled {
            diagnostics.push(
                "BD-J menus not supported (JVM missing/unusable). Playing without menus."
                    .to_string(),
            );
            menu = false;
        }

        let mut demux = Self {
            backend,
            sink,
            es_out: BlurayEsOut::new(),
            config,
            bd_path,
            draining: false,
            titles: Vec::new(),
            main_title: 0,
            cur_title: 0,
            cur_seekpoint: 0,
            updates: 0,
            events_delayed: Vec::new(),
            pl_info: None,
            cur_clip_idx: None,
            clip_application_type: None,
            attachments: Vec::new(),
            cover_idx: None,
            meta,
            fatal_error: false,
            menu,
            menu_open: false,
            popup_available: false,
            still_end_time: STILL_IMAGE_NOT_SET,
            overlays: [None, None],
            old_mouse: VlcMouseState::new(),
            spu_enable: false,
            flushed: false,
            pl_playing: false,
            parser_generation: 1,
            parser_packets: VecDeque::new(),
            diagnostics,
        };

        demux.attach_thumbnail();
        let menu_titles = disc_info.num_hdmv_titles + disc_info.num_bdj_titles + 2;
        demux.init_titles(&disc_info, menu_titles);

        // Drain initial event queue just like `bd_get_event(p_sys->bluray, NULL)`
        while demux.backend.get_event().is_some() {}

        if demux.menu {
            if !demux.backend.play() {
                return Err(VlcError::Generic(
                    "Failed to start bluray playback. Please try without menu support.".into(),
                ));
            }
        } else {
            demux.set_title(demux.main_title as i32)?;
        }

        Ok(demux)
    }

    /// Close and release overlays/resources (`blurayClose`).
    pub fn close(&mut self) -> VlcResult<()> {
        self.set_title_info(None);
        for plane in 0..MAX_OVERLAY {
            self.close_overlay(plane);
        }
        self.titles.clear();
        self.attachments.clear();
        self.events_delayed.clear();
        self.parser_packets.clear();
        Ok(())
    }

    /// Extract cover thumbnail attachment (`attachThumbnail`).
    pub fn attach_thumbnail(&mut self) {
        let Some(meta) = self.meta.as_ref() else {
            return;
        };
        let Some(first) = meta.thumbnails.first() else {
            return;
        };
        if let Ok(data) = self.backend.meta_file(&first.path) {
            if !data.is_empty() {
                let idx = self.attachments.len();
                let name = format!("picture{idx}_{}", first.path);
                self.attachments.push(InputAttachment {
                    name,
                    mime: None,
                    description: "Album art".to_string(),
                    data,
                });
                self.cover_idx = Some(idx);
            }
        }
    }

    /// Initialize title list (`blurayInitTitles`).
    pub fn init_titles(&mut self, di: &BlurayDiscInfo, menu_titles: u32) {
        let count = if !self.menu {
            let n = self.backend.get_titles(BlurayTitlesFilter::Relevant, 60);
            self.main_title = self.backend.get_main_title() as usize;
            n
        } else {
            menu_titles
        };

        self.titles.clear();
        for i in 0..count {
            let mut t = InputTitle::default();
            if !self.menu {
                if let Some(info) = self.backend.get_title_info(i, 0) {
                    update_title_info(&mut t, &info);
                }
            } else if i == 0 {
                t.name = Some("Top Menu".to_string());
                t.flags = INPUT_TITLE_MENU | INPUT_TITLE_INTERACTIVE;
            } else if i == count - 1 {
                t.name = Some("First Play".to_string());
                if di.first_play_interactive {
                    t.flags = INPUT_TITLE_INTERACTIVE;
                }
            } else if let Some(meta) = di.titles.get(i as usize) {
                t.name = meta.name.clone();
                if meta.interactive {
                    t.flags = INPUT_TITLE_INTERACTIVE;
                }
            }
            self.titles.push(t);
        }

        if let Some(main) = self.titles.get_mut(self.main_title) {
            main.flags |= INPUT_TITLE_MAIN;
        }
    }

    /// Cache current playlist info and point `cur_clip_idx` to clip `0` (`setTitleInfo`).
    pub fn set_title_info(&mut self, info: Option<BlurayTitleInfo>) {
        self.pl_info = info;
        self.cur_clip_idx = self
            .pl_info
            .as_ref()
            .and_then(|pi| if pi.clips.is_empty() { None } else { Some(0) });
    }

    /// Borrow active clip info, if any.
    pub fn current_clip(&self) -> Option<&BlurayClipInfo> {
        let idx = self.cur_clip_idx?;
        self.pl_info.as_ref()?.clips.get(idx)
    }

    /// Resolve elementary stream PID for a stream type and 0-based index (`blurayGetStreamPID`).
    pub fn get_stream_pid(&self, stream_type: BlurayEventKind, stream_idx: usize) -> Option<u16> {
        let clip = self.current_clip()?;
        match stream_type {
            BlurayEventKind::AudioStream => clip.audio_streams.get(stream_idx).map(|s| s.pid),
            BlurayEventKind::PgTextstStream => clip.pg_streams.get(stream_idx).map(|s| s.pid),
            _ => None,
        }
    }

    /// Restart the chained TS demuxer (`blurayRestartParser`).
    pub fn restart_parser(&mut self, flush: bool, random_access: bool) {
        if flush {
            self.es_out.disable_output = true;
        }
        self.parser_packets.clear();
        self.parser_generation += 1;
        if flush {
            let _ = self.sink.on_action(EsOutAction::TsFilterReset);
        }
        self.es_out.disable_output = false;
        self.es_out.restart_decoders_on_reuse = !random_access;
    }

    /// Emit 192-byte discontinuity TS packets for all streams in the current clip (`notifyDiscontinuityToParser`).
    pub fn notify_discontinuity_to_parser(&mut self) {
        let Some(clip) = self.current_clip().cloned() else {
            return;
        };
        let groups = [
            &clip.audio_streams,
            &clip.video_streams,
            &clip.pg_streams,
            &clip.ig_streams,
            &clip.sec_audio_streams,
            &clip.sec_video_streams,
        ];
        for list in groups {
            for stream in list {
                if let Ok(pkt) = write_ts_packet_with_discontinuity(stream.pid, &[]) {
                    self.parser_packets.push_back(pkt.to_vec());
                }
            }
        }
    }

    /// Flush the MPEG-TS parser and video decoder with a sequence-end packet (`streamFlush`).
    pub fn stream_flush(&mut self) {
        if self.flushed {
            return;
        }
        let coding_type = self
            .current_clip()
            .and_then(|c| c.video_streams.first())
            .map(|v| v.coding_type)
            .unwrap_or(BlurayStreamCodingType::Other(0));

        let pkt = build_sequence_end_packet(coding_type);
        self.parser_packets.push_back(pkt.to_vec());
        self.flushed = true;
    }

    /// Select a new Blu-ray title (`bluraySetTitle`).
    pub fn set_title(&mut self, mut title_idx: i32) -> VlcResult<()> {
        if self.menu {
            let ok = if title_idx <= 0 {
                self.backend.menu_call(-1) != 0
            } else if title_idx >= (self.titles.len() as i32) - 1 {
                self.backend.play_title(BLURAY_TITLE_FIRST_PLAY)
            } else {
                self.backend.play_title(title_idx as u32)
            };
            if !ok {
                return Err(VlcError::Generic(format!(
                    "cannot play bd title '{title_idx}'"
                )));
            }
            return Ok(());
        }

        if title_idx < 0 {
            title_idx = self.main_title as i32;
        } else if (title_idx as usize) > self.titles.len() {
            return Err(VlcError::InvalidArg(format!(
                "title {title_idx} out of bounds"
            )));
        }

        if !self.backend.select_title(title_idx as u32) {
            return Err(VlcError::Generic(format!(
                "cannot select bd title '{title_idx}'"
            )));
        }
        self.cur_title = title_idx as usize;
        self.set_title_info(self.backend.get_title_info(title_idx as u32, 0));
        Ok(())
    }

    /// Handle user audio/subtitle ES selection (`blurayOnUserStreamSelection`).
    pub fn on_user_stream_selection(&mut self, pid: i32) {
        if pid == -(EsCategory::Audio as i32) {
            self.backend.select_stream(BLURAY_AUDIO_STREAM, 0, 0);
            return;
        }
        if pid == -(EsCategory::Spu as i32) {
            self.backend.select_stream(BLURAY_PG_TEXTST_STREAM, 0, 0);
            return;
        }
        let Some(clip) = self.current_clip().cloned() else {
            return;
        };

        if (pid & 0xff00) == BLURAY_AUDIO_PID_MASK as i32 {
            let mut in_playlist = false;
            for (idx, stream) in clip.audio_streams.iter().enumerate() {
                if i32::from(stream.pid) == pid {
                    self.backend
                        .select_stream(BLURAY_AUDIO_STREAM, (idx + 1) as u32, 1);
                    if !self.menu {
                        let _ = self.backend.set_player_setting_str(
                            BlurayPlayerSetting::AudioLang,
                            &stream.lang_str(),
                        );
                    }
                    in_playlist = true;
                    break;
                }
            }
            if !in_playlist && !self.menu {
                self.diagnostics
                    .push("Incorrect playlist for menuless track, forcing audio PID".to_string());
                let _ = self.es_out.set_es_by_pid(
                    &mut self.sink,
                    BlurayEventKind::AudioStream,
                    pid,
                    true,
                );
            }
        } else if (pid & 0xff00) == BLURAY_PG_PID_MASK as i32 || pid == BLURAY_TEXTST_PID as i32 {
            let mut in_playlist = false;
            for (idx, stream) in clip.pg_streams.iter().enumerate() {
                if i32::from(stream.pid) == pid {
                    self.backend
                        .select_stream(BLURAY_PG_TEXTST_STREAM, (idx + 1) as u32, 1);
                    if !self.menu {
                        let _ = self.backend.set_player_setting_str(
                            BlurayPlayerSetting::PgLang,
                            &stream.lang_str(),
                        );
                    }
                    in_playlist = true;
                    break;
                }
            }
            if !in_playlist && !self.menu {
                self.diagnostics
                    .push("Incorrect playlist for menuless track, forcing SPU PID".to_string());
                let _ = self.es_out.set_es_by_pid(
                    &mut self.sink,
                    BlurayEventKind::PgTextstStream,
                    pid,
                    true,
                );
            }
        }
    }

    /// Mouse callback (`onMouseEvent`).
    pub fn on_mouse_event(&mut self, new_mouse: Option<VlcMouseState>) {
        let Some(new_mouse) = new_mouse else {
            self.old_mouse = VlcMouseState::new();
            return;
        };

        if self.old_mouse.has_moved(&new_mouse) {
            self.backend.mouse_select(-1, new_mouse.x, new_mouse.y);
        }
        if self.old_mouse.has_pressed(&new_mouse, MOUSE_BUTTON_LEFT) {
            self.backend
                .user_input(-1, BlurayVirtualKey::MouseActivate);
        }
        self.old_mouse = new_mouse;
    }

    /// Send a navigation virtual key (`sendKeyEvent`).
    pub fn send_key_event(&mut self, key: BlurayVirtualKey) -> VlcResult<()> {
        if self.backend.user_input(-1, key) < 0 {
            Err(VlcError::Generic("user input rejected".into()))
        } else {
            Ok(())
        }
    }

    /// Close an overlay plane and release its updater (`blurayCloseOverlay`).
    pub fn close_overlay(&mut self, plane: usize) {
        if plane >= MAX_OVERLAY {
            return;
        }
        if let Some(mut ov) = self.overlays[plane].take() {
            if let Some(updater) = ov.updater.take() {
                if let Ok(mut guard) = updater.lock() {
                    guard.unref();
                }
            }
            let _ = self.es_out.delete_overlay(&mut self.sink, plane);
            ov.regions.clear();
        }
    }

    /// Mark an overlay as ready to display or outdated (`blurayActivateOverlay`).
    pub fn activate_overlay(&mut self, plane: usize) {
        if plane >= MAX_OVERLAY {
            return;
        }
        if let Some(ov) = self.overlays[plane].as_mut() {
            if (ov.status as u8) >= (OverlayStatus::Displayed as u8) && ov.on_vout {
                ov.status = OverlayStatus::Outdated;
            } else {
                ov.status = OverlayStatus::ToDisplay;
            }
        }
    }

    /// Clear all regions in an overlay plane (`blurayClearOverlay`).
    pub fn clear_overlay(&mut self, plane: usize) {
        if plane >= MAX_OVERLAY {
            return;
        }
        if let Some(ov) = self.overlays[plane].as_mut() {
            ov.regions.clear();
            ov.status = OverlayStatus::Outdated;
        }
    }

    /// Initialize an overlay plane (`blurayInitOverlay`).
    pub fn init_overlay(&mut self, plane: usize, width: u16, height: u16) {
        if plane >= MAX_OVERLAY {
            return;
        }
        if self.overlays[plane].is_some() {
            self.clear_overlay(plane);
            self.close_overlay(plane);
        }
        self.overlays[plane] = Some(BlurayOverlay::new(width, height));
    }

    /// Decode PG RLE overlay into a `YUVP` `SubpictureRegion` (`blurayDrawOverlay`).
    pub fn draw_overlay(&mut self, ev: &BlurayOverlayEvent) {
        if ev.plane >= MAX_OVERLAY {
            return;
        }
        let Some(ov) = self.overlays[ev.plane].as_mut() else {
            return;
        };

        let existing_idx = ov.regions.iter().position(|r| {
            r.x == ev.x
                && r.y == ev.y
                && r.width == ev.w
                && r.height == ev.h
                && r.chroma == VLC_CODEC_YUVP
        });

        let Some(img) = ev.img.as_ref() else {
            if let Some(idx) = existing_idx {
                ov.regions.remove(idx);
            }
            return;
        };

        let reg_idx = match existing_idx {
            Some(idx) => idx,
            None => {
                let mut reg = SubpictureRegion::new(VLC_CODEC_YUVP, ev.w, ev.h, ev.w);
                reg.x = ev.x;
                reg.y = ev.y;
                ov.regions.push(reg);
                ov.regions.len() - 1
            }
        };

        let reg = &mut ov.regions[reg_idx];
        let mut rle_iter = img.iter();
        for y in 0..ev.h as usize {
            let row_start = y * reg.pitch;
            let mut x = 0usize;
            while x < ev.w as usize {
                let Some(elem) = rle_iter.next() else {
                    break;
                };
                let run = (elem.len as usize).min(ev.w as usize - x);
                let end = (row_start + x + run).min(reg.pixels.len());
                if row_start + x < end {
                    reg.pixels[row_start + x..end].fill(elem.color);
                }
                x += elem.len as usize;
            }
        }

        if let Some(pal) = ev.palette.as_ref() {
            let dst_pal = reg.palette.get_or_insert_with(|| vec![[0u8; 4]; 256]);
            for (i, entry) in pal.iter().take(256).enumerate() {
                dst_pal[i] = [entry.y, entry.cb, entry.cr, entry.t];
            }
        }
    }

    /// Handle PG overlay event (`blurayOverlayProc`).
    pub fn handle_overlay_event(&mut self, event: Option<&BlurayOverlayEvent>) {
        let Some(ev) = event else {
            for plane in 0..MAX_OVERLAY {
                self.close_overlay(plane);
            }
            return;
        };
        if ev.plane >= MAX_OVERLAY {
            return;
        }
        match ev.cmd {
            BlurayOverlayCmd::Init => self.init_overlay(ev.plane, ev.w, ev.h),
            BlurayOverlayCmd::Close => {
                self.clear_overlay(ev.plane);
                self.close_overlay(ev.plane);
            }
            BlurayOverlayCmd::Clear => self.clear_overlay(ev.plane),
            BlurayOverlayCmd::Flush => self.activate_overlay(ev.plane),
            BlurayOverlayCmd::Draw | BlurayOverlayCmd::Wipe => self.draw_overlay(ev),
        }
    }

    /// Draw BD-J ARGB overlay into region (`blurayDrawArgbOverlay`).
    pub fn draw_argb_overlay(&mut self, ev: &BlurayArgbOverlayEvent) {
        if ev.plane >= MAX_OVERLAY {
            return;
        }
        let Some(ov) = self.overlays[ev.plane].as_mut() else {
            return;
        };

        let rgb_chroma = if cfg!(target_endian = "big") {
            VLC_CODEC_ARGB
        } else {
            VLC_CODEC_BGRA
        };

        if ov.regions.is_empty() {
            let mut reg = SubpictureRegion::new(rgb_chroma, ov.width, ov.height, ev.stride);
            reg.x = 0;
            reg.y = 0;
            ov.regions.push(reg);
        }

        let reg = &mut ov.regions[0];
        if reg.chroma != rgb_chroma {
            return;
        }

        let stride_px = ev.stride as usize;
        let w_px = ev.w as usize;
        for row in 0..ev.h as usize {
            let src_start = row * stride_px;
            let dst_start = (ev.y as usize + row) * reg.pitch + (ev.x as usize) * 4;
            for col in 0..w_px {
                let Some(&pixel) = ev.argb.get(src_start + col) else {
                    break;
                };
                let dst_offset = dst_start + col * 4;
                if dst_offset + 4 <= reg.pixels.len() {
                    reg.pixels[dst_offset..dst_offset + 4].copy_from_slice(&pixel.to_ne_bytes());
                }
            }
        }
    }

    /// Handle BD-J ARGB overlay event (`blurayArgbOverlayProc`).
    pub fn handle_argb_overlay_event(&mut self, ev: &BlurayArgbOverlayEvent) {
        if ev.plane >= MAX_OVERLAY {
            return;
        }
        match ev.cmd {
            BlurayArgbOverlayCmd::Init => self.init_overlay(ev.plane, ev.w, ev.h),
            BlurayArgbOverlayCmd::Close => {
                self.clear_overlay(ev.plane);
                self.close_overlay(ev.plane);
            }
            BlurayArgbOverlayCmd::Flush => self.activate_overlay(ev.plane),
            BlurayArgbOverlayCmd::Draw => self.draw_argb_overlay(ev),
        }
    }

    /// Send pending overlays to vout (`blurayHandleOverlays` / `bluraySendOverlayToVout`).
    pub fn handle_overlays(&mut self, now: VlcTick) {
        for plane in 0..MAX_OVERLAY {
            let should_send = self.overlays[plane]
                .as_ref()
                .map(|ov| ov.status == OverlayStatus::ToDisplay && !ov.on_vout)
                .unwrap_or(false);
            if !should_send {
                continue;
            }

            let Some(ov) = self.overlays[plane].as_mut() else {
                continue;
            };
            if let Some(old_upd) = ov.updater.take() {
                if let Ok(mut guard) = old_upd.lock() {
                    guard.unref();
                }
            }

            let updater = Arc::new(Mutex::new(BluraySpuUpdaterState {
                overlay_plane: Some(plane),
                ref_cnt: 2,
            }));
            ov.updater = Some(Arc::clone(&updater));

            let subpic = BluraySubpicture {
                original_width: ov.width,
                original_height: ov.height,
                regions: ov.regions.clone(),
                updater: Arc::clone(&updater),
            };

            if self
                .es_out
                .create_overlay(&mut self.sink, plane, subpic, now)
                .is_ok()
            {
                if let Some(ov_mut) = self.overlays[plane].as_mut() {
                    ov_mut.on_vout = true;
                    ov_mut.status = OverlayStatus::Outdated;
                }
            } else {
                if let Ok(mut guard) = updater.lock() {
                    guard.unref();
                }
                if let Some(ov_mut) = self.overlays[plane].as_mut() {
                    ov_mut.updater = None;
                    ov_mut.on_vout = false;
                }
            }
        }
    }

    /// Reset still-image pause state (`blurayResetStillImage`).
    pub fn reset_still_image(&mut self) {
        if self.still_end_time != STILL_IMAGE_NOT_SET {
            self.still_end_time = STILL_IMAGE_NOT_SET;
            self.restart_parser(false, false);
            let _ = self.sink.on_action(EsOutAction::ResetPcr);
        }
    }

    /// Manage still-image timeout and flush (`blurayStillImage`).
    pub fn still_image(&mut self, timeout_sec: u32, now: VlcTick) -> Option<VlcTick> {
        if self.still_end_time != STILL_IMAGE_NOT_SET
            && self.still_end_time != STILL_IMAGE_INFINITE
            && self.still_end_time <= now
        {
            self.backend.read_skip_still();
            self.reset_still_image();
            return None;
        }

        if self.still_end_time == STILL_IMAGE_NOT_SET {
            self.still_end_time = if timeout_sec > 0 {
                now + vlc_tick_from_sec(timeout_sec as i64)
            } else {
                STILL_IMAGE_INFINITE
            };
            self.stream_flush();
            let _ = self.sink.on_action(EsOutAction::Drain);
        }

        Some(vlc_tick_from_ms(40))
    }

    /// Handle stream selection event (`blurayOnStreamSelectedEvent`).
    pub fn on_stream_selected_event(&mut self, event_kind: BlurayEventKind, stream_id_1based: u32) {
        if stream_id_1based == 0 {
            return;
        }
        let idx = (stream_id_1based - 1) as usize;
        let pid = match event_kind {
            BlurayEventKind::AudioStream | BlurayEventKind::PgTextstStream => {
                self.get_stream_pid(event_kind, idx)
            }
            _ => None,
        };

        if let Some(pid) = pid {
            let select = !(event_kind == BlurayEventKind::PgTextstStream && !self.spu_enable);
            let _ = self
                .es_out
                .set_es_by_pid(&mut self.sink, event_kind, i32::from(pid), select);
        }
    }

    /// Update playlist metadata (`blurayUpdatePlaylist`).
    pub fn update_playlist(&mut self, playlist: u32) {
        self.restart_parser(true, false);
        if !self.menu {
            self.cur_title = self.backend.get_current_title() as usize;
        }
        self.cur_seekpoint = 0;
        self.updates |= INPUT_UPDATE_TITLE | INPUT_UPDATE_SEEKPOINT;

        let title_info = self.backend.get_playlist_info(playlist, 0);
        if let Some(ref info) = title_info {
            if let Some(t) = self.titles.get_mut(self.cur_title) {
                update_title_info(t, info);
            }
            if self.menu {
                self.updates |= INPUT_UPDATE_TITLE_LIST;
            }
        }
        self.set_title_info(title_info);
        self.reset_still_image();
    }

    /// Update active clip and low-delay timed-slideshow mode (`blurayOnClipUpdate`).
    pub fn on_clip_update(&mut self, clip_idx: u32) {
        let clip_usize = clip_idx as usize;
        self.cur_clip_idx = self
            .pl_info
            .as_ref()
            .and_then(|pi| if clip_usize < pi.clips.len() { Some(clip_usize) } else { None });

        if let Some(new_app_type) = self.backend.get_clip_application_type(clip_idx) {
            if Some(new_app_type) != self.clip_application_type {
                let was_slideshow =
                    self.clip_application_type == Some(ClipApplicationType::TsMainPathTimedSlideshow);
                let is_slideshow = new_app_type == ClipApplicationType::TsMainPathTimedSlideshow;
                if was_slideshow || is_slideshow {
                    self.restart_parser(false, false);
                }
                self.es_out.lowdelay = is_slideshow;
                self.clip_application_type = Some(new_app_type);
            }
        }

        self.reset_still_image();
    }

    /// Process a single libbluray event (`blurayHandleEvent`).
    pub fn handle_event(
        &mut self,
        ev: BlurayEvent,
        delayed: bool,
        now: VlcTick,
    ) -> Option<VlcTick> {
        let mut sleep_hint = None;
        match ev.event {
            BlurayEventKind::Title => {
                if ev.param == BLURAY_TITLE_FIRST_PLAY {
                    self.cur_title = self.titles.len().saturating_sub(1);
                } else {
                    self.cur_title = ev.param as usize;
                }
                self.set_title_info(None);
                self.updates |= INPUT_UPDATE_TITLE | INPUT_UPDATE_SEEKPOINT;
            }
            BlurayEventKind::Playlist => {
                self.update_playlist(ev.param);
                if self.pl_playing {
                    self.restart_parser(false, false);
                    let _ = self.sink.on_action(EsOutAction::ResetPcr);
                }
                self.pl_playing = true;
            }
            BlurayEventKind::PlayItem => {
                self.notify_discontinuity_to_parser();
                self.on_clip_update(ev.param);
            }
            BlurayEventKind::Chapter => {
                if ev.param != 0 && ev.param < 0xffff {
                    self.cur_seekpoint = (ev.param - 1) as usize;
                } else {
                    self.cur_seekpoint = 0;
                }
                self.updates |= INPUT_UPDATE_SEEKPOINT;
            }
            BlurayEventKind::Playmark | BlurayEventKind::Angle | BlurayEventKind::UoMaskChanged => {}
            BlurayEventKind::Seek => {
                self.restart_parser(true, true);
                self.notify_discontinuity_to_parser();
                let _ = self.sink.on_action(EsOutAction::ResetPcr);
            }
            BlurayEventKind::Menu => {
                self.menu_open = ev.param != 0;
            }
            BlurayEventKind::Popup => {
                self.popup_available = ev.param != 0;
            }
            BlurayEventKind::Error => {
                self.diagnostics
                    .push("Playback with BluRay menus failed".to_string());
                self.fatal_error = true;
            }
            BlurayEventKind::Encrypted => {
                self.diagnostics
                    .push("This disc seems to be encrypted".to_string());
                self.fatal_error = true;
            }
            BlurayEventKind::ReadError => {
                self.diagnostics.push("bluray: read error".to_string());
            }
            BlurayEventKind::PgTextst => {
                self.spu_enable = ev.param != 0;
            }
            BlurayEventKind::AudioStream | BlurayEventKind::PgTextstStream => {
                if delayed {
                    self.on_stream_selected_event(ev.event, ev.param);
                } else {
                    self.events_delayed.push(ev);
                }
            }
            BlurayEventKind::IgStream
            | BlurayEventKind::SecondaryAudio
            | BlurayEventKind::SecondaryAudioStream
            | BlurayEventKind::SecondaryVideo
            | BlurayEventKind::SecondaryVideoStream
            | BlurayEventKind::SecondaryVideoSize => {}
            BlurayEventKind::StillTime => {
                sleep_hint = self.still_image(ev.param, now);
            }
            BlurayEventKind::Discontinuity => {
                self.restart_parser(false, true);
                self.es_out.discontinuity = true;
            }
            BlurayEventKind::EndOfTitle => {
                if self.pl_playing {
                    self.notify_discontinuity_to_parser();
                    self.restart_parser(false, false);
                    self.draining = true;
                    self.pl_playing = false;
                }
            }
            BlurayEventKind::Idle => {
                sleep_hint = Some(vlc_tick_from_ms(40));
            }
            _ => {}
        }
        sleep_hint
    }

    /// Execute one demux iteration (`blurayDemux`).
    pub fn demux(&mut self, now: VlcTick) -> VlcResult<BlurayDemuxStatus> {
        if self.draining {
            let drain_res = self.sink.on_action(EsOutAction::Drain);
            let empty = if drain_res.is_ok() {
                self.sink.is_empty()
            } else {
                true
            };
            if empty {
                let _ = self.sink.on_action(EsOutAction::ResetPcr);
                self.draining = false;
            } else {
                return Ok(BlurayDemuxStatus::Yield(vlc_tick_from_ms(40)));
            }
        }

        let mut buf = vec![0u8; BD_READ_SIZE];
        let mut sleep_hint: Option<VlcTick> = None;

        let nread = if !self.menu {
            let n = self.backend.read(&mut buf);
            while let Some(ev) = self.backend.get_event() {
                if let Some(hint) = self.handle_event(ev, false, now) {
                    sleep_hint = Some(hint);
                }
            }
            n
        } else {
            let (n, mut ev) = self.backend.read_ext(&mut buf);
            while ev.event != BlurayEventKind::None {
                if let Some(hint) = self.handle_event(ev, false, now) {
                    sleep_hint = Some(hint);
                }
                ev = self.backend.get_event().unwrap_or(BlurayEvent::new(
                    BlurayEventKind::None,
                    0,
                ));
            }
            n
        };

        let delayed = std::mem::take(&mut self.events_delayed);
        for ev in delayed {
            self.handle_event(ev, true, now);
        }

        self.handle_overlays(now);

        if nread <= 0 {
            if self.fatal_error || nread < 0 {
                return Err(VlcError::Generic(
                    "bluray: stopping playback after fatal error".into(),
                ));
            }
            if !self.menu {
                return Ok(BlurayDemuxStatus::Eof);
            }
            return Ok(match sleep_hint {
                Some(wait) => BlurayDemuxStatus::Yield(wait),
                None => BlurayDemuxStatus::Success,
            });
        }

        buf.truncate(nread as usize);
        self.parser_packets.push_back(buf);
        self.flushed = false;

        Ok(BlurayDemuxStatus::Success)
    }

    /// Execute a demux control query (`blurayControl`).
    pub fn control(&mut self, query: BlurayControlQuery) -> VlcResult<BlurayControlReply> {
        match query {
            BlurayControlQuery::CanSeek
            | BlurayControlQuery::CanPause
            | BlurayControlQuery::CanControlPace => Ok(BlurayControlReply::Bool(true)),

            BlurayControlQuery::GetPtsDelay => Ok(BlurayControlReply::Tick(vlc_tick_from_ms(
                self.config.disc_caching_ms,
            ))),

            BlurayControlQuery::SetPauseState(paused) => {
                let rate = if paused { 0 } else { BLURAY_RATE_NORMAL };
                if self.backend.set_rate(rate) < 0 {
                    return Err(VlcError::Generic("bd_set_rate failed".into()));
                }
                Ok(BlurayControlReply::Ack)
            }

            BlurayControlQuery::SetEs(pid) => {
                self.on_user_stream_selection(pid);
                Ok(BlurayControlReply::Ack)
            }

            BlurayControlQuery::SetTitle(title_idx) => {
                if let Err(err) = self.set_title(title_idx) {
                    self.updates |= INPUT_UPDATE_TITLE | INPUT_UPDATE_SEEKPOINT;
                    return Err(err);
                }
                self.restart_parser(true, false);
                self.notify_discontinuity_to_parser();
                self.draining = false;
                let _ = self.sink.on_action(EsOutAction::ResetPcr);
                self.es_out.discontinuity = true;
                Ok(BlurayControlReply::Ack)
            }

            BlurayControlQuery::SetSeekpoint(chapter) => {
                self.backend.seek_chapter(chapter.max(0) as u32);
                self.restart_parser(true, false);
                self.notify_discontinuity_to_parser();
                self.draining = false;
                let _ = self.sink.on_action(EsOutAction::ResetPcr);
                self.updates |= INPUT_UPDATE_SEEKPOINT;
                Ok(BlurayControlReply::Ack)
            }

            BlurayControlQuery::TestAndClearFlags(mask) => {
                let active = mask & self.updates;
                self.updates &= !active;
                Ok(BlurayControlReply::Flags(active))
            }

            BlurayControlQuery::GetTitle => Ok(BlurayControlReply::Int(self.cur_title as i32)),
            BlurayControlQuery::GetSeekpoint => {
                Ok(BlurayControlReply::Int(self.cur_seekpoint as i32))
            }

            BlurayControlQuery::GetTitleInfo => Ok(BlurayControlReply::TitleInfos {
                titles: self.titles.clone(),
                title_offset: 0,
                chapter_offset: 0,
            }),

            BlurayControlQuery::GetLength => {
                if let Some(title) = self.titles.get(self.cur_title) {
                    if (title.flags & INPUT_TITLE_INTERACTIVE) != 0 {
                        return Err(VlcError::Generic("interactive title has no fixed length".into()));
                    }
                    Ok(BlurayControlReply::Tick(title.length))
                } else {
                    Ok(BlurayControlReply::Tick(0))
                }
            }

            BlurayControlQuery::SetTime(time) => {
                self.backend.seek_time(to_scale_nz(time));
                self.restart_parser(true, true);
                self.notify_discontinuity_to_parser();
                self.draining = false;
                self.es_out.discontinuity = true;
                Ok(BlurayControlReply::Ack)
            }

            BlurayControlQuery::GetTime => {
                if let Some(title) = self.titles.get(self.cur_title) {
                    if (title.flags & INPUT_TITLE_INTERACTIVE) != 0 {
                        return Err(VlcError::Generic("interactive title has no fixed time".into()));
                    }
                }
                Ok(BlurayControlReply::Tick(from_scale_nz(
                    self.backend.tell_time(),
                )))
            }

            BlurayControlQuery::GetPosition => {
                if let Some(title) = self.titles.get(self.cur_title) {
                    if (title.flags & INPUT_TITLE_INTERACTIVE) != 0 {
                        return Err(VlcError::Generic("interactive title has no position".into()));
                    }
                    if title.length > 0 {
                        let cur = from_scale_nz(self.backend.tell_time()) as f64;
                        return Ok(BlurayControlReply::Position(cur / (title.length as f64)));
                    }
                }
                Ok(BlurayControlReply::Position(0.0))
            }

            BlurayControlQuery::SetPosition(pos) => {
                let len = self
                    .titles
                    .get(self.cur_title)
                    .map(|t| t.length)
                    .unwrap_or(0);
                let target_tick = ((pos.clamp(0.0, 1.0)) * (len as f64)) as VlcTick;
                self.backend.seek_time(to_scale_nz(target_tick));
                self.restart_parser(true, true);
                self.notify_discontinuity_to_parser();
                self.draining = false;
                self.es_out.discontinuity = true;
                Ok(BlurayControlReply::Ack)
            }

            BlurayControlQuery::GetMeta => {
                let Some(meta_dl) = self.meta.as_ref() else {
                    return Err(VlcError::NotFound("no disc metadata".into()));
                };
                let mut out = VlcMeta::new();
                if !meta_dl.di_name.is_empty() {
                    out.set("Title", meta_dl.di_name.as_str());
                }
                if !meta_dl.language_code.is_empty() {
                    out.set("Language", meta_dl.language_code.as_str());
                }
                if !meta_dl.filename.is_empty() {
                    out.set("Filename", meta_dl.filename.as_str());
                }
                if !meta_dl.di_alternative.is_empty() {
                    out.set("Alternative", meta_dl.di_alternative.as_str());
                }
                if let Some(cover_idx) = self.cover_idx {
                    if let Some(att) = self.attachments.get(cover_idx) {
                        out.set("ArtworkURL", format!("attachment://{}", att.name));
                    }
                } else if let (Some(thumb), Some(bd_path)) =
                    (meta_dl.thumbnails.first(), self.bd_path.as_ref())
                {
                    let clean_base = bd_path.trim_end_matches(['/', '\\']);
                    out.set(
                        "ArtworkURL",
                        format!("file://{clean_base}/BDMV/META/DL/{}", thumb.path),
                    );
                }
                Ok(BlurayControlReply::Meta(out))
            }

            BlurayControlQuery::GetAttachments => {
                if self.attachments.is_empty() {
                    return Err(VlcError::NotFound("no attachments".into()));
                }
                Ok(BlurayControlReply::Attachments(self.attachments.clone()))
            }

            BlurayControlQuery::NavActivate => {
                if self.popup_available && !self.menu_open {
                    self.send_key_event(BlurayVirtualKey::Popup)?;
                } else {
                    self.send_key_event(BlurayVirtualKey::Enter)?;
                }
                Ok(BlurayControlReply::Ack)
            }
            BlurayControlQuery::NavUp => {
                self.send_key_event(BlurayVirtualKey::Up)?;
                Ok(BlurayControlReply::Ack)
            }
            BlurayControlQuery::NavDown => {
                self.send_key_event(BlurayVirtualKey::Down)?;
                Ok(BlurayControlReply::Ack)
            }
            BlurayControlQuery::NavLeft => {
                self.send_key_event(BlurayVirtualKey::Left)?;
                Ok(BlurayControlReply::Ack)
            }
            BlurayControlQuery::NavRight => {
                self.send_key_event(BlurayVirtualKey::Right)?;
                Ok(BlurayControlReply::Ack)
            }
            BlurayControlQuery::NavPopup => {
                self.send_key_event(BlurayVirtualKey::Popup)?;
                Ok(BlurayControlReply::Ack)
            }
            BlurayControlQuery::NavMenu => {
                if !self.menu {
                    return Err(VlcError::Unsupported("menus disabled".into()));
                }
                if self.backend.menu_call(-1) == 1 {
                    self.updates |= INPUT_UPDATE_TITLE | INPUT_UPDATE_SEEKPOINT;
                    return Ok(BlurayControlReply::Ack);
                }
                self.send_key_event(BlurayVirtualKey::Popup)?;
                Ok(BlurayControlReply::Ack)
            }

            BlurayControlQuery::GetType => Ok(BlurayControlReply::Int(ITEM_TYPE_DISC)),

            BlurayControlQuery::SetEsList
            | BlurayControlQuery::CanRecord
            | BlurayControlQuery::GetFps => {
                Err(VlcError::Unsupported("unsupported control query".into()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[derive(Default)]
    struct MockBlurayBackend {
        disc: BlurayDiscInfo,
        events: VecDeque<BlurayEvent>,
        chunks: VecDeque<Vec<u8>>,
        playlist_info: Option<BlurayTitleInfo>,
        settings: Vec<(BlurayPlayerSetting, String)>,
        rate: u32,
        cur_time_90k: u64,
        keys_sent: Vec<BlurayVirtualKey>,
    }

    impl BlurayBackend for MockBlurayBackend {
        fn disc_info(&self) -> &BlurayDiscInfo {
            &self.disc
        }
        fn meta(&self) -> Option<&BlurayMetaDl> {
            None
        }
        fn meta_file(&self, _path: &str) -> VlcResult<Vec<u8>> {
            Err(VlcError::NotFound("no meta".into()))
        }
        fn set_player_setting(&mut self, s: BlurayPlayerSetting, v: u32) -> VlcResult<()> {
            self.settings.push((s, v.to_string()));
            Ok(())
        }
        fn set_player_setting_str(&mut self, s: BlurayPlayerSetting, v: &str) -> VlcResult<()> {
            self.settings.push((s, v.to_string()));
            Ok(())
        }
        fn get_titles(&mut self, _filter: BlurayTitlesFilter, _min_len: u32) -> u32 {
            1
        }
        fn get_main_title(&self) -> u32 {
            0
        }
        fn get_current_title(&self) -> u32 {
            0
        }
        fn get_title_info(&self, _idx: u32, _angle: u32) -> Option<BlurayTitleInfo> {
            self.playlist_info.clone()
        }
        fn get_playlist_info(&self, _pl: u32, _angle: u32) -> Option<BlurayTitleInfo> {
            self.playlist_info.clone()
        }
        fn get_clip_application_type(&self, _clip: u32) -> Option<ClipApplicationType> {
            Some(ClipApplicationType::TsMainPathMovie)
        }
        fn play(&mut self) -> bool {
            true
        }
        fn play_title(&mut self, _title: u32) -> bool {
            true
        }
        fn select_title(&mut self, _title: u32) -> bool {
            true
        }
        fn menu_call(&mut self, _pts: i64) -> i32 {
            1
        }
        fn select_stream(&mut self, _stream_type: i32, _stream_id: u32, _enable: u32) {}
        fn set_rate(&mut self, rate: u32) -> i32 {
            self.rate = rate;
            0
        }
        fn seek_chapter(&mut self, _ch: u32) {}
        fn seek_time(&mut self, tick_90khz: u64) {
            self.cur_time_90k = tick_90khz;
        }
        fn tell_time(&self) -> u64 {
            self.cur_time_90k
        }
        fn read(&mut self, buf: &mut [u8]) -> i32 {
            if let Some(chunk) = self.chunks.pop_front() {
                let n = chunk.len().min(buf.len());
                buf[..n].copy_from_slice(&chunk[..n]);
                n as i32
            } else {
                0
            }
        }
        fn read_ext(&mut self, buf: &mut [u8]) -> (i32, BlurayEvent) {
            let n = self.read(buf);
            let ev = self
                .events
                .pop_front()
                .unwrap_or(BlurayEvent::new(BlurayEventKind::None, 0));
            (n, ev)
        }
        fn get_event(&mut self) -> Option<BlurayEvent> {
            self.events.pop_front()
        }
        fn read_skip_still(&mut self) {}
        fn mouse_select(&mut self, _pts: i64, _x: i32, _y: i32) {}
        fn user_input(&mut self, _pts: i64, key: BlurayVirtualKey) -> i32 {
            self.keys_sent.push(key);
            0
        }
    }

    #[test]
    fn probe_reader_checks_zero_sector_and_avdp_checksum() {
        let mut image = vec![0u8; (UDF_AVDP_SECTOR as usize + 1) * UDF_SECTOR_SIZE];
        let avdp_off = UDF_AVDP_SECTOR as usize * UDF_SECTOR_SIZE;
        image[avdp_off] = 2; // ID low byte = 2
        image[avdp_off + 1] = 0; // ID high byte = 0
        image[avdp_off + 5] = 0x10;
        let checksum: u8 = image[avdp_off..avdp_off + 4]
            .iter()
            .chain(image[avdp_off + 5..avdp_off + 16].iter())
            .fold(0u8, |acc, &b| acc.wrapping_add(b));
        image[avdp_off + 4] = checksum;

        let mut cursor = Cursor::new(image.clone());
        assert!(probe_reader(&mut cursor).is_ok());

        // Corrupt checksum
        image[avdp_off + 4] ^= 0xff;
        let mut bad_cursor = Cursor::new(image);
        assert!(probe_reader(&mut bad_cursor).is_err());
    }

    #[test]
    fn discontinuity_and_sequence_end_packets_are_well_formed() {
        let pkt = build_sequence_end_packet(BlurayStreamCodingType::HevcVideo);
        assert_eq!(pkt.len(), M2TS_PACKET_SIZE);
        // ATC + sync byte + PUSI + PID 0x1011
        assert_eq!(pkt[4], 0x47);
        assert_eq!(pkt[5], 0x50);
        assert_eq!(pkt[6], 0x11);
        assert_eq!(pkt[7], 0x30); // adaptation + payload
        assert_eq!(&pkt[11..25], b"VLC_DISCONTINU");
        // HEVC sequence end NAL byte at offset (192 - 2)
        assert_eq!(pkt[M2TS_PACKET_SIZE - 2], 0x48);
    }

    #[test]
    fn timescale_conversions_and_repeating_title_detection() {
        assert_eq!(from_scale_nz(90_000), CLOCK_FREQ);
        assert_eq!(to_scale_nz(CLOCK_FREQ), 90_000);

        let clip = BlurayClipInfo {
            clip_id: *b"00001\0",
            start_time: 10,
            in_time: 100,
            pkt_count: 50,
            ..Default::default()
        };
        let chapters = vec![BlurayChapter { start: 0, clip_ref: 0 }; 60];
        let info = BlurayTitleInfo {
            duration: 900_000,
            clips: vec![clip],
            chapters,
        };
        assert!(bluray_title_is_repeating(&info, 50, 90));
    }

    #[test]
    fn demux_handles_delayed_stream_events_and_rle_overlay() {
        let mut backend = MockBlurayBackend::default();
        backend.disc.bluray_detected = true;
        backend.playlist_info = Some(BlurayTitleInfo {
            duration: 180_000,
            clips: vec![BlurayClipInfo {
                video_streams: vec![BlurayStreamInfo {
                    pid: BLURAY_PRIMARY_VIDEO_PID,
                    coding_type: BlurayStreamCodingType::H264Video,
                    lang: *b"eng\0",
                }],
                audio_streams: vec![BlurayStreamInfo {
                    pid: 0x1100,
                    coding_type: BlurayStreamCodingType::Other(0x81),
                    lang: *b"jpn\0",
                }],
                ..Default::default()
            }],
            chapters: vec![],
        });
        backend.chunks.push_back(vec![0x47; 192]);

        let sink = RecordingEsOutSink::new();
        let config = BlurayConfig {
            menu: false,
            ..Default::default()
        };

        let mut demux = BlurayDemux::open(backend, sink, config, None, true).unwrap();

        // Register audio ES in fake es_out
        let mut audio_fmt = BlurayEsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"ac3 "));
        audio_fmt.id = 0x1100;
        let clip = demux.current_clip().cloned();
        let audio_es = demux
            .es_out
            .add_es(
                &mut demux.sink,
                &audio_fmt,
                clip.as_ref(),
                demux.spu_enable,
            )
            .unwrap()
            .unwrap();
        assert_eq!(demux.es_out.es_pairs[0].fmt.language.as_deref(), Some("jpn"));

        // Queue playlist + audio selection event for demux step
        demux
            .backend
            .events
            .push_back(BlurayEvent::new(BlurayEventKind::Playlist, 1));
        demux
            .backend
            .events
            .push_back(BlurayEvent::new(BlurayEventKind::AudioStream, 1));

        let status = demux.demux(VLC_TICK_0 + 1000).unwrap();
        assert_eq!(status, BlurayDemuxStatus::Success);
        assert_eq!(demux.es_out.selected_audio_pid, 0x1100);
        assert!(demux
            .sink
            .actions
            .iter()
            .any(|a| matches!(a, EsOutAction::SetEs { es_id } if *es_id == audio_es)));

        // Draw & flush PG RLE overlay
        demux.handle_overlay_event(Some(&BlurayOverlayEvent {
            cmd: BlurayOverlayCmd::Init,
            plane: 0,
            x: 0,
            y: 0,
            w: 4,
            h: 2,
            img: None,
            palette: None,
        }));
        demux.handle_overlay_event(Some(&BlurayOverlayEvent {
            cmd: BlurayOverlayCmd::Draw,
            plane: 0,
            x: 0,
            y: 0,
            w: 4,
            h: 2,
            img: Some(vec![
                BlurayRleElem { len: 4, color: 7 },
                BlurayRleElem { len: 4, color: 9 },
            ]),
            palette: None,
        }));
        demux.handle_overlay_event(Some(&BlurayOverlayEvent {
            cmd: BlurayOverlayCmd::Flush,
            plane: 0,
            x: 0,
            y: 0,
            w: 4,
            h: 2,
            img: None,
            palette: None,
        }));
        demux.handle_overlays(VLC_TICK_0 + 2000);
        assert!(demux.overlays[0].as_ref().unwrap().on_vout);
        assert_eq!(
            &demux.overlays[0].as_ref().unwrap().regions[0].pixels[..8],
            &[7, 7, 7, 7, 9, 9, 9, 9]
        );
    }
}
