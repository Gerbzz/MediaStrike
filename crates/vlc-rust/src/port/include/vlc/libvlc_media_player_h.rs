//! Pure-Rust port of `videolan/vlc` `include/vlc/libvlc_media_player.h`.
//!
//! Upstream provenance:
//! - File: `include/vlc/libvlc_media_player.h` (LibVLC media player external API)
//! - Copyright (C) 1998-2024 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! This module provides a 100% safe, self-contained Rust representation of the
//! LibVLC 4.x media player types, enumerations, callback traits, equalizer,
//! time-point interpolation, and player state machine.

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::ThreadId;

use crate::prelude::*;

/// Represents a time value in microseconds (`libvlc_time_t`).
pub type LibvlcTime = i64;

/// Invalid time sentinel matching LibVLC `-1` returns on time/length queries.
pub const LIBVLC_TIME_INVALID: LibvlcTime = -1;

/// Title flag: item was recognized as a menu by the demuxer.
pub const LIBVLC_TITLE_MENU: u32 = 0x01;
/// Title flag: item was recognized as interactive content by the demuxer.
pub const LIBVLC_TITLE_INTERACTIVE: u32 = 0x02;

/// Number of equalizer frequency bands (`EQZ_BANDS_MAX`).
pub const LIBVLC_EQZ_BANDS_MAX: usize = 10;

/// Number of built-in equalizer presets (`NB_PRESETS`).
pub const LIBVLC_EQZ_NB_PRESETS: usize = 18;

/// ISO 10-band equalizer center frequencies in Hz.
pub const LIBVLC_EQZ_ISO_FREQUENCIES: [f32; LIBVLC_EQZ_BANDS_MAX] = [
    31.25, 62.5, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

/// Equalizer preset display names (matching `preset_list_text`).
pub const LIBVLC_EQZ_PRESET_NAMES: [&str; LIBVLC_EQZ_NB_PRESETS] = [
    "Flat",
    "Classical",
    "Club",
    "Dance",
    "Full bass",
    "Full bass and treble",
    "Full treble",
    "Headphones",
    "Large Hall",
    "Live",
    "Party",
    "Pop",
    "Reggae",
    "Rock",
    "Ska",
    "Soft",
    "Soft rock",
    "Techno",
];

/// Built-in 10-band equalizer preset data `(preamp_db, [band_db; 10])`.
pub const LIBVLC_EQZ_PRESET_DATA: [(f32, [f32; LIBVLC_EQZ_BANDS_MAX]); LIBVLC_EQZ_NB_PRESETS] = [
    (12.0, [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    (12.0, [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -7.2, -7.2, -7.2, -9.6]),
    (6.0, [0.0, 0.0, 8.0, 5.6, 5.6, 5.6, 3.2, 0.0, 0.0, 0.0]),
    (5.0, [9.6, 7.2, 2.4, 0.0, 0.0, -5.6, -7.2, -7.2, 0.0, 0.0]),
    (5.0, [-8.0, 9.6, 9.6, 5.6, 1.6, -4.0, -8.0, -10.4, -11.2, -11.2]),
    (4.0, [7.2, 5.6, 0.0, -7.2, -4.8, 1.6, 8.0, 11.2, 12.0, 12.0]),
    (3.0, [-9.6, -9.6, -9.6, -4.0, 2.4, 11.2, 16.0, 16.0, 16.0, 16.8]),
    (4.0, [4.8, 11.2, 5.6, -3.2, -2.4, 1.6, 4.8, 9.6, 12.8, 14.4]),
    (5.0, [10.4, 10.4, 5.6, 5.6, 0.0, -4.8, -4.8, -4.8, 0.0, 0.0]),
    (7.0, [-4.8, 0.0, 4.0, 5.6, 5.6, 5.6, 4.0, 2.4, 2.4, 2.4]),
    (6.0, [7.2, 7.2, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 7.2, 7.2]),
    (6.0, [-1.6, 4.8, 7.2, 8.0, 5.6, 0.0, -2.4, -2.4, -1.6, -1.6]),
    (8.0, [0.0, 0.0, 0.0, -5.6, 0.0, 6.4, 6.4, 0.0, 0.0, 0.0]),
    (5.0, [8.0, 4.8, -5.6, -8.0, -3.2, 4.0, 8.8, 11.2, 11.2, 11.2]),
    (6.0, [-2.4, -4.8, -4.0, 0.0, 4.0, 5.6, 8.8, 9.6, 11.2, 9.6]),
    (5.0, [4.8, 1.6, 0.0, -2.4, 0.0, 4.0, 8.0, 9.6, 11.2, 12.0]),
    (7.0, [4.0, 4.0, 2.4, 0.0, -4.0, -5.6, -3.2, 0.0, 2.4, 8.8]),
    (5.0, [8.0, 5.6, 0.0, -5.6, -4.8, 0.0, 8.0, 9.6, 9.6, 8.8]),
];

/// Subpicture alignment bitflags used when mapping `LibvlcPosition`.
pub const SUBPICTURE_ALIGN_LEFT: u32 = 0x1;
pub const SUBPICTURE_ALIGN_RIGHT: u32 = 0x2;
pub const SUBPICTURE_ALIGN_TOP: u32 = 0x4;
pub const SUBPICTURE_ALIGN_BOTTOM: u32 = 0x8;

/// Media or media player state (`libvlc_state_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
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

/// Track type (`libvlc_track_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum LibvlcTrackType {
    #[default]
    Unknown = -1,
    Audio = 0,
    Video = 1,
    Text = 2,
}

impl LibvlcTrackType {
    /// Converts to `EsCategory` from `crate::prelude`.
    pub const fn to_es_category(self) -> EsCategory {
        match self {
            Self::Unknown => EsCategory::Unknown,
            Self::Audio => EsCategory::Audio,
            Self::Video => EsCategory::Video,
            Self::Text => EsCategory::Spu,
        }
    }

    /// Converts from `EsCategory`.
    pub const fn from_es_category(cat: EsCategory) -> Self {
        match cat {
            EsCategory::Audio => Self::Audio,
            EsCategory::Video => Self::Video,
            EsCategory::Spu => Self::Text,
            EsCategory::Unknown | EsCategory::Data => Self::Unknown,
        }
    }
}

/// Type of a media slave: subtitle or audio (`libvlc_media_slave_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum LibvlcMediaSlaveType {
    #[default]
    Subtitle = 0,
    Generic = 1,
}

impl LibvlcMediaSlaveType {
    /// Alias matching `libvlc_media_slave_type_audio = libvlc_media_slave_type_generic`.
    pub const AUDIO: Self = Self::Generic;
}

/// Description for a media title (`libvlc_title_description_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LibvlcTitleDescription {
    /// Duration in microseconds (`us`).
    pub duration_us: LibvlcTime,
    /// Title name.
    pub name: String,
    /// Info flags (`LIBVLC_TITLE_MENU`, `LIBVLC_TITLE_INTERACTIVE`, or 0).
    pub flags: u32,
}

/// Description for a chapter (`libvlc_chapter_description_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LibvlcChapterDescription {
    /// Time-offset of the chapter in microseconds (`us`).
    pub time_offset_us: LibvlcTime,
    /// Duration of the chapter in microseconds (`us`), 0 if unknown.
    pub duration_us: LibvlcTime,
    /// Chapter name.
    pub name: String,
}

/// Description for an audio output module (`libvlc_audio_output_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LibvlcAudioOutput {
    pub name: String,
    pub description: String,
}

/// Description for an audio output device (`libvlc_audio_output_device_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LibvlcAudioOutputDevice {
    /// Device identifier string.
    pub device: String,
    /// User-friendly device description.
    pub description: String,
}

/// Marquee options definition (`libvlc_video_marquee_option_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum LibvlcVideoMarqueeOption {
    Enable = 0,
    Text = 1,
    Color = 2,
    Opacity = 3,
    Position = 4,
    Refresh = 5,
    Size = 6,
    Timeout = 7,
    X = 8,
    Y = 9,
}

impl LibvlcVideoMarqueeOption {
    pub const fn from_u32(val: u32) -> Option<Self> {
        match val {
            0 => Some(Self::Enable),
            1 => Some(Self::Text),
            2 => Some(Self::Color),
            3 => Some(Self::Opacity),
            4 => Some(Self::Position),
            5 => Some(Self::Refresh),
            6 => Some(Self::Size),
            7 => Some(Self::Timeout),
            8 => Some(Self::X),
            9 => Some(Self::Y),
            _ => None,
        }
    }
}

/// Navigation mode (`libvlc_navigate_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum LibvlcNavigateMode {
    Activate = 0,
    Up = 1,
    Down = 2,
    Left = 3,
    Right = 4,
    Popup = 5,
}

impl LibvlcNavigateMode {
    pub const fn from_u32(val: u32) -> Option<Self> {
        match val {
            0 => Some(Self::Activate),
            1 => Some(Self::Up),
            2 => Some(Self::Down),
            3 => Some(Self::Left),
            4 => Some(Self::Right),
            5 => Some(Self::Popup),
            _ => None,
        }
    }
}

/// Position enumeration used for OSD / video title display (`libvlc_position_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum LibvlcPosition {
    #[default]
    Disable = -1,
    Center = 0,
    Left = 1,
    Right = 2,
    Top = 3,
    TopLeft = 4,
    TopRight = 5,
    Bottom = 6,
    BottomLeft = 7,
    BottomRight = 8,
}

impl LibvlcPosition {
    /// Converts position to VLC subpicture alignment bitmask.
    pub const fn to_subpicture_alignment(self) -> Option<u32> {
        match self {
            Self::Disable => None,
            Self::Center => Some(0),
            Self::Left => Some(SUBPICTURE_ALIGN_LEFT),
            Self::Right => Some(SUBPICTURE_ALIGN_RIGHT),
            Self::Top => Some(SUBPICTURE_ALIGN_TOP),
            Self::TopLeft => Some(SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT),
            Self::TopRight => Some(SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_RIGHT),
            Self::Bottom => Some(SUBPICTURE_ALIGN_BOTTOM),
            Self::BottomLeft => Some(SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_LEFT),
            Self::BottomRight => Some(SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_RIGHT),
        }
    }
}

/// Video fitting mode inside the display area (`libvlc_video_fit_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum LibvlcVideoFitMode {
    #[default]
    None = 0,
    Smaller = 1,
    Larger = 2,
    Width = 3,
    Height = 4,
}

/// Teletext keys passed via `set_teletext` (`libvlc_teletext_key_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum LibvlcTeletextKey {
    Red = ('r' as u32) << 16,
    Green = ('g' as u32) << 16,
    Yellow = ('y' as u32) << 16,
    Blue = ('b' as u32) << 16,
    Index = ('i' as u32) << 16,
}

/// A to B loop state (`libvlc_abloop_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum LibvlcAbloop {
    #[default]
    None = 0,
    A = 1,
    B = 2,
}

/// Player capability flag constants (`libvlc_capability_t`).
pub const LIBVLC_CAPABILITY_SEEK: u32 = 0x01;
pub const LIBVLC_CAPABILITY_PAUSE: u32 = 0x02;
pub const LIBVLC_CAPABILITY_CHANGE_RATE: u32 = 0x04;
pub const LIBVLC_CAPABILITY_REWIND: u32 = 0x08;

/// Player capabilities bitmask wrapper (`libvlc_capability_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct LibvlcCapabilities(pub u32);

impl LibvlcCapabilities {
    pub const SEEK: Self = Self(LIBVLC_CAPABILITY_SEEK);
    pub const PAUSE: Self = Self(LIBVLC_CAPABILITY_PAUSE);
    pub const CHANGE_RATE: Self = Self(LIBVLC_CAPABILITY_CHANGE_RATE);
    pub const REWIND: Self = Self(LIBVLC_CAPABILITY_REWIND);

    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn all() -> Self {
        Self(
            LIBVLC_CAPABILITY_SEEK
                | LIBVLC_CAPABILITY_PAUSE
                | LIBVLC_CAPABILITY_CHANGE_RATE
                | LIBVLC_CAPABILITY_REWIND,
        )
    }

    pub const fn contains(self, flag: u32) -> bool {
        (self.0 & flag) == flag
    }

    pub const fn with_flag(self, flag: u32, enabled: bool) -> Self {
        if enabled {
            Self(self.0 | flag)
        } else {
            Self(self.0 & !flag)
        }
    }
}

/// Track/program list mutation action (`libvlc_list_action_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum LibvlcListAction {
    Added = 0,
    Removed = 1,
    Updated = 2,
}

/// Reason why the current media is stopping (`libvlc_stopping_reason_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum LibvlcStoppingReason {
    Error = 0,
    Eos = 1,
    User = 2,
}

/// Video color primaries (`libvlc_video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum LibvlcVideoColorPrimaries {
    Bt601_525 = 1,
    Bt601_625 = 2,
    Bt709 = 3,
    Bt2020 = 4,
    DciP3 = 5,
    Bt470M = 6,
}

/// Video color space (`libvlc_video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum LibvlcVideoColorSpace {
    Bt601 = 1,
    Bt709 = 2,
    Bt2020 = 3,
}

/// Video transfer function (`libvlc_video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum LibvlcVideoTransferFunc {
    Linear = 1,
    Srgb = 2,
    Bt470Bg = 3,
    Bt470M = 4,
    Bt709 = 5,
    Pq = 6,
    Smpte240 = 7,
    Hlg = 8,
}

/// Video surface orientation (`libvlc_video_orient_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum LibvlcVideoOrient {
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

/// Video projection mode (`libvlc_video_projection_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum LibvlcVideoProjection {
    #[default]
    Rectangular = 0,
    Equirectangular = 1,
    CubemapLayoutStandard = 0x100,
}

/// Video viewpoint (`libvlc_video_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct LibvlcVideoViewpoint {
    /// View point yaw in degrees `]-180;180]`.
    pub yaw: f32,
    /// View point pitch in degrees `]-90;90]`.
    pub pitch: f32,
    /// View point roll in degrees `]-180;180]`.
    pub roll: f32,
    /// Field of view in degrees `]0;180[` (default 80.0).
    pub field_of_view: f32,
}

impl Default for LibvlcVideoViewpoint {
    fn default() -> Self {
        Self::new()
    }
}

impl LibvlcVideoViewpoint {
    /// Allocates a default viewpoint (`yaw=0, pitch=0, roll=0, fov=80`).
    pub const fn new() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            field_of_view: 80.0,
        }
    }

    /// Updates or increments this viewpoint and clamps angles to valid ranges.
    pub fn apply(&mut self, other: &Self, absolute: bool) -> VlcResult<()> {
        if !other.yaw.is_finite()
            || !other.pitch.is_finite()
            || !other.roll.is_finite()
            || !other.field_of_view.is_finite()
        {
            return Err(VlcError::InvalidArg("non-finite viewpoint parameter".into()));
        }
        if absolute {
            *self = *other;
        } else {
            self.yaw += other.yaw;
            self.pitch += other.pitch;
            self.roll += other.roll;
            self.field_of_view += other.field_of_view;
        }
        self.yaw = self.yaw.rem_euclid(360.0);
        if self.yaw > 180.0 {
            self.yaw -= 360.0;
        }
        self.pitch = self.pitch.clamp(-90.0, 90.0);
        self.roll = self.roll.rem_euclid(360.0);
        if self.roll > 180.0 {
            self.roll -= 360.0;
        }
        self.field_of_view = self.field_of_view.clamp(1.0, 179.0);
        Ok(())
    }
}

/// Device setup configuration (`libvlc_video_setup_device_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct LibvlcVideoSetupDeviceCfg {
    pub hardware_decoding: bool,
}

/// Backend-specific device handles (`libvlc_video_setup_device_info_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LibvlcVideoSetupDeviceInfo {
    D3d11 {
        device_context_id: usize,
        context_mutex_id: usize,
    },
    D3d9 {
        device_id: usize,
        adapter: i32,
    },
    None,
}

impl Default for LibvlcVideoSetupDeviceInfo {
    fn default() -> Self {
        Self::None
    }
}

/// Rendering input configuration (`libvlc_video_render_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LibvlcVideoRenderCfg {
    pub width: u32,
    pub height: u32,
    pub bitdepth: u32,
    pub full_range: bool,
    pub colorspace: LibvlcVideoColorSpace,
    pub primaries: LibvlcVideoColorPrimaries,
    pub transfer: LibvlcVideoTransferFunc,
    pub device_id: usize,
}

/// Output format variant (`libvlc_video_output_cfg_t::u`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LibvlcVideoOutputFormat {
    DxgiFormat(i32),
    D3d9Format(u32),
    OpenglFormat(i32),
    Surface(usize),
    Anw { video: usize, subtitle: usize },
}

/// Rendering output configuration (`libvlc_video_output_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LibvlcVideoOutputCfg {
    pub format: LibvlcVideoOutputFormat,
    pub full_range: bool,
    pub colorspace: LibvlcVideoColorSpace,
    pub primaries: LibvlcVideoColorPrimaries,
    pub transfer: LibvlcVideoTransferFunc,
    pub orientation: LibvlcVideoOrient,
}

/// HDR10 frame mastering metadata (`libvlc_video_frame_hdr10_metadata_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct LibvlcVideoFrameHdr10Metadata {
    pub red_primary: [u16; 2],
    pub green_primary: [u16; 2],
    pub blue_primary: [u16; 2],
    pub white_point: [u16; 2],
    pub max_mastering_luminance: u32,
    pub min_mastering_luminance: u32,
    pub max_content_light_level: u16,
    pub max_frame_average_light_level: u16,
}

/// Frame metadata type (`libvlc_video_metadata_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum LibvlcVideoMetadataType {
    FrameHdr10 = 0,
}

/// Frame metadata payload passed to `frame_metadata` callback.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LibvlcVideoFrameMetadata {
    Hdr10(LibvlcVideoFrameHdr10Metadata),
}

/// Video output rendering engine (`libvlc_video_engine_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum LibvlcVideoEngine {
    #[default]
    Disable = 0,
    OpenGl = 1,
    Gles2 = 2,
    D3d11 = 3,
    D3d9 = 4,
    Anw = 5,
}

/// Mouse button identifiers (`libvlc_video_output_mouse_button_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum LibvlcVideoOutputMouseButton {
    Left = 0,
    Middle = 1,
    Right = 2,
}

/// Video stereo modes (`libvlc_video_stereo_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum LibvlcVideoStereoMode {
    #[default]
    Auto = 0,
    Stereo = 1,
    LeftEye = 2,
    RightEye = 3,
    SideBySide = 4,
}

/// Video logo filter options (`libvlc_video_logo_option_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum LibvlcVideoLogoOption {
    Enable = 0,
    File = 1,
    X = 2,
    Y = 3,
    Delay = 4,
    Repeat = 5,
    Opacity = 6,
    Position = 7,
}

impl LibvlcVideoLogoOption {
    pub const fn from_u32(val: u32) -> Option<Self> {
        match val {
            0 => Some(Self::Enable),
            1 => Some(Self::File),
            2 => Some(Self::X),
            3 => Some(Self::Y),
            4 => Some(Self::Delay),
            5 => Some(Self::Repeat),
            6 => Some(Self::Opacity),
            7 => Some(Self::Position),
            _ => None,
        }
    }
}

/// Video adjust filter options (`libvlc_video_adjust_option_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum LibvlcVideoAdjustOption {
    Enable = 0,
    Contrast = 1,
    Brightness = 2,
    Hue = 3,
    Saturation = 4,
    Gamma = 5,
}

impl LibvlcVideoAdjustOption {
    pub const fn from_u32(val: u32) -> Option<Self> {
        match val {
            0 => Some(Self::Enable),
            1 => Some(Self::Contrast),
            2 => Some(Self::Brightness),
            3 => Some(Self::Hue),
            4 => Some(Self::Saturation),
            5 => Some(Self::Gamma),
            _ => None,
        }
    }
}

/// Audio stereo modes (`libvlc_audio_output_stereomode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum LibvlcAudioOutputStereomode {
    #[default]
    Unset = 0,
    Stereo = 1,
    RStereo = 2,
    Left = 3,
    Right = 4,
    Dolbys = 5,
    Mono = 7,
}

/// Audio mix modes (`libvlc_audio_output_mixmode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum LibvlcAudioOutputMixmode {
    #[default]
    Unset = 0,
    Stereo = 1,
    Binaural = 2,
    Mode4_0 = 3,
    Mode5_1 = 4,
    Mode7_1 = 5,
}

/// Media player roles (`libvlc_media_player_role_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum LibvlcMediaPlayerRole {
    #[default]
    None = 0,
    Music = 1,
    Video = 2,
    Communication = 3,
    Game = 4,
    Notification = 5,
    Animation = 6,
    Production = 7,
    Accessibility = 8,
    Test = 9,
}

impl LibvlcMediaPlayerRole {
    pub const LAST: Self = Self::Test;

    pub const fn from_u32(val: u32) -> Option<Self> {
        match val {
            0 => Some(Self::None),
            1 => Some(Self::Music),
            2 => Some(Self::Video),
            3 => Some(Self::Communication),
            4 => Some(Self::Game),
            5 => Some(Self::Notification),
            6 => Some(Self::Animation),
            7 => Some(Self::Production),
            8 => Some(Self::Accessibility),
            9 => Some(Self::Test),
            _ => None,
        }
    }
}

/// Program descriptor (`libvlc_player_program_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LibvlcPlayerProgram {
    /// Identifier used for `select_program_id`.
    pub group_id: i32,
    /// Program name.
    pub name: String,
    /// True if the program is selected.
    pub selected: bool,
    /// True if the program is scrambled.
    pub scrambled: bool,
}

/// Audio-specific track properties (`libvlc_audio_track_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct LibvlcAudioTrack {
    pub channels: u32,
    pub rate: u32,
}

/// Video-specific track properties (`libvlc_video_track_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct LibvlcVideoTrack {
    pub height: u32,
    pub width: u32,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
    pub orientation: LibvlcVideoOrient,
    pub projection: LibvlcVideoProjection,
    pub pose: LibvlcVideoViewpoint,
}

/// Subtitle-specific track properties (`libvlc_subtitle_track_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LibvlcSubtitleTrack {
    pub encoding: String,
}

/// Track-type-specific payload (`libvlc_media_track_t::u`).
#[derive(Debug, Clone, PartialEq)]
pub enum LibvlcMediaTrackDetail {
    Audio(LibvlcAudioTrack),
    Video(LibvlcVideoTrack),
    Subtitle(LibvlcSubtitleTrack),
    Unknown,
}

/// Elementary stream track description (`libvlc_media_track_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct LibvlcMediaTrack {
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub track_type: LibvlcTrackType,
    pub profile: i32,
    pub level: i32,
    pub detail: LibvlcMediaTrackDetail,
    pub bitrate: u32,
    pub language: Option<String>,
    pub description: Option<String>,
    pub id: String,
    pub id_stable: bool,
    pub name: String,
    pub selected: bool,
}

/// Media slave entry (`libvlc_media_slave_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibvlcMediaSlave {
    pub uri: String,
    pub slave_type: LibvlcMediaSlaveType,
    pub priority: u32,
}

/// Attached picture descriptor (`libvlc_picture_t` summary for attachments).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibvlcPictureAttachment {
    pub mime_type: String,
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

/// Media descriptor (`libvlc_media_t`) usable with `LibvlcMediaPlayer`.
#[derive(Debug, Clone, PartialEq)]
pub struct LibvlcMedia {
    pub mrl: String,
    pub duration_us: LibvlcTime,
    pub seekable: bool,
    pub pausable: bool,
    pub parsed: bool,
    pub meta: VlcMeta,
    pub tracks: Vec<LibvlcMediaTrack>,
    pub programs: Vec<LibvlcPlayerProgram>,
    pub titles: Vec<LibvlcTitleDescription>,
    pub chapters: Vec<Vec<LibvlcChapterDescription>>,
    pub slaves: Vec<LibvlcMediaSlave>,
    pub subitems: Vec<LibvlcMedia>,
    pub attachments: Vec<LibvlcPictureAttachment>,
}

impl Default for LibvlcMedia {
    fn default() -> Self {
        Self::new("")
    }
}

impl LibvlcMedia {
    /// Creates a new media descriptor for the given MRL / path.
    pub fn new(mrl: impl Into<String>) -> Self {
        Self {
            mrl: mrl.into(),
            duration_us: LIBVLC_TIME_INVALID,
            seekable: true,
            pausable: true,
            parsed: false,
            meta: VlcMeta::new(),
            tracks: Vec::new(),
            programs: Vec::new(),
            titles: Vec::new(),
            chapters: Vec::new(),
            slaves: Vec::new(),
            subitems: Vec::new(),
            attachments: Vec::new(),
        }
    }
}

/// LibVLC instance descriptor (`libvlc_instance_t`).
#[derive(Debug, Clone)]
pub struct LibvlcInstance {
    pub audio_outputs: Vec<LibvlcAudioOutput>,
    pub audio_devices: HashMap<String, Vec<LibvlcAudioOutputDevice>>,
}

impl Default for LibvlcInstance {
    fn default() -> Self {
        Self {
            audio_outputs: vec![
                LibvlcAudioOutput {
                    name: "dummy".into(),
                    description: "Dummy audio output".into(),
                },
                LibvlcAudioOutput {
                    name: "pulse".into(),
                    description: "PulseAudio audio output".into(),
                },
                LibvlcAudioOutput {
                    name: "wasapi".into(),
                    description: "Windows Audio Session API output".into(),
                },
            ],
            audio_devices: HashMap::new(),
        }
    }
}

/// Equalizer instance (`libvlc_equalizer_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct LibvlcEqualizer {
    preamp: f32,
    amps: [f32; LIBVLC_EQZ_BANDS_MAX],
}

impl Default for LibvlcEqualizer {
    fn default() -> Self {
        Self::new()
    }
}

impl LibvlcEqualizer {
    /// `libvlc_audio_equalizer_get_preset_count`
    pub const fn preset_count() -> usize {
        LIBVLC_EQZ_NB_PRESETS
    }

    /// `libvlc_audio_equalizer_get_preset_name`
    pub fn preset_name(index: usize) -> Option<&'static str> {
        LIBVLC_EQZ_PRESET_NAMES.get(index).copied()
    }

    /// `libvlc_audio_equalizer_get_band_count`
    pub const fn band_count() -> usize {
        LIBVLC_EQZ_BANDS_MAX
    }

    /// `libvlc_audio_equalizer_get_band_frequency`
    pub fn band_frequency(index: usize) -> f32 {
        LIBVLC_EQZ_ISO_FREQUENCIES.get(index).copied().unwrap_or(-1.0)
    }

    /// `libvlc_audio_equalizer_new`
    pub const fn new() -> Self {
        Self {
            preamp: 0.0,
            amps: [0.0; LIBVLC_EQZ_BANDS_MAX],
        }
    }

    /// `libvlc_audio_equalizer_new_from_preset`
    pub fn new_from_preset(index: usize) -> Option<Self> {
        let &(preamp, amps) = LIBVLC_EQZ_PRESET_DATA.get(index)?;
        Some(Self { preamp, amps })
    }

    /// `libvlc_audio_equalizer_set_preamp` (clamps to `[-20.0, 20.0]`, rejects `NaN`).
    pub fn set_preamp(&mut self, preamp: f32) -> VlcResult<()> {
        if preamp.is_nan() {
            return Err(VlcError::InvalidArg("equalizer preamp is NaN".into()));
        }
        self.preamp = preamp.clamp(-20.0, 20.0);
        Ok(())
    }

    /// `libvlc_audio_equalizer_get_preamp`
    pub const fn get_preamp(&self) -> f32 {
        self.preamp
    }

    /// `libvlc_audio_equalizer_set_amp_at_index` (clamps to `[-20.0, 20.0]`, rejects `NaN` or OOB).
    pub fn set_amp_at_index(&mut self, amp: f32, band: usize) -> VlcResult<()> {
        if band >= LIBVLC_EQZ_BANDS_MAX {
            return Err(VlcError::InvalidArg(format!("invalid equalizer band {band}")));
        }
        if amp.is_nan() {
            return Err(VlcError::InvalidArg("equalizer band gain is NaN".into()));
        }
        self.amps[band] = amp.clamp(-20.0, 20.0);
        Ok(())
    }

    /// `libvlc_audio_equalizer_get_amp_at_index` (returns `NaN` if `band` is out of range).
    pub fn get_amp_at_index(&self, band: usize) -> f32 {
        self.amps.get(band).copied().unwrap_or(f32::NAN)
    }

    /// Returns all 10 band amplification values.
    pub const fn bands(&self) -> &[f32; LIBVLC_EQZ_BANDS_MAX] {
        &self.amps
    }
}

/// Media player timer point (`libvlc_media_player_time_point_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct LibvlcMediaPlayerTimePoint {
    /// Position in `[0.0, 1.0]`.
    pub position: f64,
    /// Playback rate.
    pub rate: f64,
    /// Media timestamp in microseconds (`>= 0` or `-1`).
    pub ts_us: LibvlcTime,
    /// Media length in microseconds (`>= 1` or `0`).
    pub length_us: LibvlcTime,
    /// System clock date in microseconds; `i64::MAX` means clock is paused.
    pub system_date_us: LibvlcTime,
}

impl LibvlcMediaPlayerTimePoint {
    /// `libvlc_media_player_time_point_interpolate`
    ///
    /// Interpolates the timestamp and position to `system_now_us`.
    /// Returns `Err` if the interpolated timestamp or position is negative.
    pub fn interpolate(&self, system_now_us: LibvlcTime) -> VlcResult<(LibvlcTime, f64)> {
        if system_now_us <= 0 {
            return Err(VlcError::InvalidArg("system_now_us must be > 0".into()));
        }
        let drift_us: LibvlcTime = if self.system_date_us == LibvlcTime::MAX {
            0
        } else {
            ((system_now_us - self.system_date_us) as f64 * self.rate) as LibvlcTime
        };

        let mut ts = self.ts_us;
        let mut pos = self.position;

        if ts != LIBVLC_TIME_INVALID {
            ts = ts.saturating_add(drift_us);
            if ts < 0 {
                return Err(VlcError::Generic("interpolated timestamp is negative".into()));
            }
        }

        if self.length_us > 0 {
            pos += drift_us as f64 / self.length_us as f64;
            if pos < 0.0 {
                return Err(VlcError::Generic("interpolated position is negative".into()));
            }
            if pos > 1.0 {
                pos = 1.0;
            }
            if ts > self.length_us {
                ts = self.length_us;
            }
        }

        Ok((ts, pos))
    }

    /// `libvlc_media_player_time_point_get_next_date`
    ///
    /// Computes the absolute system date (in `us`) at which the media reaches the
    /// next `next_interval_us` boundary from `interpolated_ts_us`.
    pub fn get_next_date(
        &self,
        system_now_us: LibvlcTime,
        interpolated_ts_us: LibvlcTime,
        next_interval_us: LibvlcTime,
    ) -> VlcResult<LibvlcTime> {
        if system_now_us <= 0 || next_interval_us <= 0 {
            return Err(VlcError::InvalidArg(
                "system_now_us and next_interval_us must be > 0".into(),
            ));
        }
        if self.rate <= 0.0 || !self.rate.is_finite() {
            return Err(VlcError::InvalidArg("rate must be positive and finite".into()));
        }
        let ts_interval = interpolated_ts_us / next_interval_us;
        let ts_next_interval = (ts_interval + 1).saturating_mul(next_interval_us);
        let delta_sys = ((ts_next_interval - interpolated_ts_us) as f64 / self.rate) as LibvlcTime;
        Ok(system_now_us.saturating_add(delta_sys))
    }
}

/// Callback trait mirroring `struct libvlc_media_player_cbs`.
pub trait LibvlcMediaPlayerCallbacks: Send + Sync {
    fn version(&self) -> u32 {
        0
    }
    fn on_media_changed(&self, _media: Option<&LibvlcMedia>) {}
    fn on_media_stopping(&self, _media: &LibvlcMedia, _reason: LibvlcStoppingReason) {}
    fn on_state_changed(&self, _state: LibvlcState) {}
    fn on_buffering_changed(&self, _buffering: f32) {}
    fn on_rate_changed(&self, _rate: f32) {}
    fn on_capabilities_changed(&self, _old_caps: LibvlcCapabilities, _new_caps: LibvlcCapabilities) {}
    fn on_position_changed(&self, _time_us: LibvlcTime, _pos: f64) {}
    fn on_length_changed(&self, _length_us: LibvlcTime) {}
    fn on_track_list_changed(&self, _action: LibvlcListAction, _track_type: LibvlcTrackType, _id: &str) {}
    fn on_track_selection_changed(
        &self,
        _track_type: LibvlcTrackType,
        _unselected_id: Option<&str>,
        _selected_id: Option<&str>,
    ) {
    }
    fn on_program_list_changed(&self, _action: LibvlcListAction, _group_id: i32) {}
    fn on_program_selection_changed(&self, _unselected_group_id: i32, _selected_group_id: i32) {}
    fn on_titles_changed(&self) {}
    fn on_title_selection_changed(&self, _title: &LibvlcTitleDescription, _idx: u32) {}
    fn on_chapter_selection_changed(
        &self,
        _title: &LibvlcTitleDescription,
        _title_idx: u32,
        _chapter: &LibvlcChapterDescription,
        _chapter_idx: u32,
    ) {
    }
    fn on_recording_changed(&self, _recording: bool, _file_path: Option<&str>) {}
    fn on_screenshot_taken(&self, _file_path: &str) {}
    fn on_media_parsed(&self, _media: &LibvlcMedia) {}
    fn on_media_meta_changed(&self, _media: &LibvlcMedia) {}
    fn on_media_subitems_changed(&self, _media: &LibvlcMedia) {}
    fn on_media_attachments_added(&self, _media: &LibvlcMedia, _list: &[LibvlcPictureAttachment]) {}
    fn on_next_frame_status(&self, _status: i32) {}
    fn on_prev_frame_status(&self, _status: i32) {}
    fn on_vout_changed(&self, _vout_count: u32) {}
    fn on_cork_changed(&self, _corked: bool) {}
    fn on_audio_volume_changed(&self, _volume: f32) {}
    fn on_audio_mute_changed(&self, _muted: bool) {}
    fn on_audio_device_changed(&self, _device: &str) {}
}

/// Callback trait mirroring `libvlc_media_player_watch_time_cbs`.
pub trait LibvlcWatchTimeCallbacks: Send + Sync {
    fn version(&self) -> u32 {
        0
    }
    fn on_update(&self, point: &LibvlcMediaPlayerTimePoint);
    fn on_paused(&self, _system_date_us: LibvlcTime) {}
    fn on_seek(&self, _point: Option<&LibvlcMediaPlayerTimePoint>) {}
}

/// Custom software video memory rendering callbacks (`libvlc_video_set_callbacks`).
pub trait LibvlcVideoMemoryCallbacks: Send + Sync {
    fn lock(&self, planes: &mut [&mut [u8]]) -> usize;
    fn unlock(&self, _picture_id: usize, _planes: &[&[u8]]) {}
    fn display(&self, _picture_id: usize) {}
}

/// Custom video format configuration callbacks (`libvlc_video_set_format_callbacks`).
pub trait LibvlcVideoFormatCallbacks: Send + Sync {
    fn setup(
        &self,
        chroma: &mut [u8; 4],
        width: &mut u32,
        height: &mut u32,
        pitches: &mut Vec<u32>,
        lines: &mut Vec<u32>,
    ) -> u32;
    fn cleanup(&self) {}
}

/// GPU output rendering callbacks (`libvlc_video_set_output_callbacks`).
pub trait LibvlcVideoOutputCallbacks: Send + Sync {
    fn setup(&self, _cfg: &LibvlcVideoSetupDeviceCfg) -> Option<LibvlcVideoSetupDeviceInfo> {
        Some(LibvlcVideoSetupDeviceInfo::None)
    }
    fn cleanup(&self) {}
    fn update_output(&self, cfg: &LibvlcVideoRenderCfg) -> Option<LibvlcVideoOutputCfg>;
    fn swap(&self) {}
    fn make_current(&self, _enter: bool) -> bool {
        true
    }
    fn get_proc_address(&self, _fct_name: &str) -> Option<usize> {
        None
    }
    fn frame_metadata(&self, _metadata: &LibvlcVideoFrameMetadata) {}
    fn select_plane(&self, _plane: usize, _output_handle: usize) -> bool {
        true
    }
}

/// Custom audio playback callbacks (`libvlc_audio_set_callbacks`).
pub trait LibvlcAudioCallbacks: Send + Sync {
    fn play(&self, samples: &[u8], count: u32, pts: LibvlcTime);
    fn pause(&self, _pts: LibvlcTime) {}
    fn resume(&self, _pts: LibvlcTime) {}
    fn flush(&self) {}
    fn drain(&self) {}
    fn set_volume(&self, _volume: f32, _mute: bool) {}
}

/// Custom audio format configuration callbacks (`libvlc_audio_set_format_callbacks`).
pub trait LibvlcAudioFormatCallbacks: Send + Sync {
    fn setup(&self, format: &mut [u8; 4], rate: &mut u32, channels: &mut u32) -> VlcResult<()>;
    fn cleanup(&self) {}
}

/// Video crop state enforcing mutual override between ratio, window, and border.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum LibvlcCropMode {
    #[default]
    None,
    Ratio {
        num: u32,
        den: u32,
    },
    Window {
        x: u32,
        y: u32,
        width: u32,
        height: u32,
    },
    Border {
        left: u32,
        right: u32,
        top: u32,
        bottom: u32,
    },
}

/// Fixed video memory format configured via `video_set_format`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LibvlcVideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub pitch: u32,
}

/// Fixed audio memory format configured via `audio_set_format`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LibvlcAudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u32,
}

/// Platform window drawable handle set on a media player.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum LibvlcWindowHandle {
    #[default]
    None,
    NsObject(usize),
    XWindow(u32),
    Hwnd(usize),
    AndroidContext(usize),
}

/// Marquee filter configuration state.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibvlcMarqueeState {
    pub enabled: bool,
    pub text: String,
    pub color: i32,
    pub opacity: i32,
    pub position: i32,
    pub refresh: i32,
    pub size: i32,
    pub timeout: i32,
    pub x: i32,
    pub y: i32,
}

impl Default for LibvlcMarqueeState {
    fn default() -> Self {
        Self {
            enabled: false,
            text: String::new(),
            color: 0x00FF_FFFF,
            opacity: 255,
            position: 0,
            refresh: 1000,
            size: 0,
            timeout: 0,
            x: 0,
            y: 0,
        }
    }
}

/// Logo overlay filter configuration state.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibvlcLogoState {
    pub enabled: bool,
    pub file: String,
    pub x: i32,
    pub y: i32,
    pub delay: i32,
    pub repeat: i32,
    pub opacity: i32,
    pub position: i32,
}

impl Default for LibvlcLogoState {
    fn default() -> Self {
        Self {
            enabled: false,
            file: String::new(),
            x: 0,
            y: 0,
            delay: 1000,
            repeat: -1,
            opacity: 255,
            position: 0,
        }
    }
}

/// Video image adjustment filter state.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct LibvlcAdjustState {
    pub enabled: bool,
    pub contrast: f32,
    pub brightness: f32,
    pub hue: f32,
    pub saturation: f32,
    pub gamma: f32,
}

impl Default for LibvlcAdjustState {
    fn default() -> Self {
        Self {
            enabled: false,
            contrast: 1.0,
            brightness: 1.0,
            hue: 0.0,
            saturation: 1.0,
            gamma: 1.0,
        }
    }
}

#[derive(Debug, Clone)]
struct AbloopState {
    mode: LibvlcAbloop,
    a_time: LibvlcTime,
    a_pos: f64,
    b_time: LibvlcTime,
    b_pos: f64,
}

impl Default for AbloopState {
    fn default() -> Self {
        Self {
            mode: LibvlcAbloop::None,
            a_time: LIBVLC_TIME_INVALID,
            a_pos: -1.0,
            b_time: LIBVLC_TIME_INVALID,
            b_pos: -1.0,
        }
    }
}

struct WatchTimerState {
    min_period_us: LibvlcTime,
    cbs: Arc<dyn LibvlcWatchTimeCallbacks>,
    seeking: bool,
}

#[allow(dead_code)]
struct PlayerInner {
    instance: LibvlcInstance,
    cbs: Option<Arc<dyn LibvlcMediaPlayerCallbacks>>,

    media: Option<LibvlcMedia>,
    next_media: Option<LibvlcMedia>,
    state: LibvlcState,
    capabilities: LibvlcCapabilities,
    rate: f32,
    time_us: LibvlcTime,
    abloop: AbloopState,

    current_title: i32,
    current_chapter: i32,
    selected_program_id: Option<i32>,
    preferred_track_ids: HashMap<LibvlcTrackType, Vec<String>>,

    renderer_name: Option<String>,
    window: LibvlcWindowHandle,

    // Video state
    vout_count: u32,
    fullscreen: bool,
    key_input: bool,
    mouse_input: bool,
    video_scale: f32,
    aspect_ratio: Option<String>,
    display_fit: LibvlcVideoFitMode,
    viewpoint: LibvlcVideoViewpoint,
    video_stereo_mode: LibvlcVideoStereoMode,
    projection_mode: Option<LibvlcVideoProjection>,
    spu_delay_us: LibvlcTime,
    spu_text_scale: f32,
    crop: LibvlcCropMode,
    teletext_page: i32,
    teletext_transparent: bool,
    deinterlace_state: i32,
    deinterlace_mode: Option<String>,
    title_display_pos: LibvlcPosition,
    title_display_timeout_ms: u32,
    marquee: LibvlcMarqueeState,
    logo: LibvlcLogoState,
    adjust: LibvlcAdjustState,
    cursor_pos: (i32, i32),

    video_mem_cbs: Option<Arc<dyn LibvlcVideoMemoryCallbacks>>,
    video_fmt_cbs: Option<Arc<dyn LibvlcVideoFormatCallbacks>>,
    video_fmt: Option<LibvlcVideoFormat>,
    video_engine: LibvlcVideoEngine,
    video_output_cbs: Option<Arc<dyn LibvlcVideoOutputCallbacks>>,

    // Audio state
    audio_output: String,
    audio_device: Option<String>,
    muted: bool,
    volume: i32,
    audio_stereomode: LibvlcAudioOutputStereomode,
    audio_mixmode: LibvlcAudioOutputMixmode,
    audio_delay_us: LibvlcTime,
    equalizer: Option<LibvlcEqualizer>,
    role: LibvlcMediaPlayerRole,
    recording: bool,
    recording_dir: Option<String>,

    audio_cbs: Option<Arc<dyn LibvlcAudioCallbacks>>,
    audio_fmt_cbs: Option<Arc<dyn LibvlcAudioFormatCallbacks>>,
    audio_fmt: Option<LibvlcAudioFormat>,

    watch_timer: Option<WatchTimerState>,
}

struct LockState {
    owner: Option<ThreadId>,
    depth: usize,
}

/// Safe, thread-safe LibVLC media player (`libvlc_media_player_t`).
///
/// Supports reference-counted cloning (`retain` equivalent via `Clone` on `Arc`
/// or `Self`), recursive player locking (`lock`/`unlock`/`wait`/`signal`),
/// playback state machine, A-B looping, track/program selection, video/audio
/// controls, equalizer, and time-point watching.
#[derive(Clone)]
pub struct LibvlcMediaPlayer {
    inner: Arc<Mutex<PlayerInner>>,
    user_lock: Arc<(Mutex<LockState>, Condvar)>,
    signal_cv: Arc<(Mutex<()>, Condvar)>,
}

impl LibvlcMediaPlayer {
    /// `libvlc_media_player_new`
    pub fn new(
        instance: &LibvlcInstance,
        cbs: Option<Arc<dyn LibvlcMediaPlayerCallbacks>>,
    ) -> Self {
        let inner = PlayerInner {
            instance: instance.clone(),
            cbs,
            media: None,
            next_media: None,
            state: LibvlcState::NothingSpecial,
            capabilities: LibvlcCapabilities::empty(),
            rate: 1.0,
            time_us: LIBVLC_TIME_INVALID,
            abloop: AbloopState::default(),
            current_title: -1,
            current_chapter: -1,
            selected_program_id: None,
            preferred_track_ids: HashMap::new(),
            renderer_name: None,
            window: LibvlcWindowHandle::None,
            vout_count: 0,
            fullscreen: false,
            key_input: true,
            mouse_input: true,
            video_scale: 0.0,
            aspect_ratio: None,
            display_fit: LibvlcVideoFitMode::None,
            viewpoint: LibvlcVideoViewpoint::new(),
            video_stereo_mode: LibvlcVideoStereoMode::Auto,
            projection_mode: None,
            spu_delay_us: 0,
            spu_text_scale: 1.0,
            crop: LibvlcCropMode::None,
            teletext_page: 0,
            teletext_transparent: false,
            deinterlace_state: -1,
            deinterlace_mode: None,
            title_display_pos: LibvlcPosition::Bottom,
            title_display_timeout_ms: 5000,
            marquee: LibvlcMarqueeState::default(),
            logo: LibvlcLogoState::default(),
            adjust: LibvlcAdjustState::default(),
            cursor_pos: (0, 0),
            video_mem_cbs: None,
            video_fmt_cbs: None,
            video_fmt: None,
            video_engine: LibvlcVideoEngine::Disable,
            video_output_cbs: None,
            audio_output: "dummy".into(),
            audio_device: None,
            muted: false,
            volume: 100,
            audio_stereomode: LibvlcAudioOutputStereomode::Unset,
            audio_mixmode: LibvlcAudioOutputMixmode::Unset,
            audio_delay_us: 0,
            equalizer: None,
            role: LibvlcMediaPlayerRole::None,
            recording: false,
            recording_dir: None,
            audio_cbs: None,
            audio_fmt_cbs: None,
            audio_fmt: None,
            watch_timer: None,
        };
        Self {
            inner: Arc::new(Mutex::new(inner)),
            user_lock: Arc::new((
                Mutex::new(LockState {
                    owner: None,
                    depth: 0,
                }),
                Condvar::new(),
            )),
            signal_cv: Arc::new((Mutex::new(()), Condvar::new())),
        }
    }

    /// `libvlc_media_player_new_from_media`
    pub fn new_from_media(
        instance: &LibvlcInstance,
        media: LibvlcMedia,
        cbs: Option<Arc<dyn LibvlcMediaPlayerCallbacks>>,
    ) -> Self {
        let player = Self::new(instance, cbs);
        player.set_media(Some(media));
        player
    }

    /// `libvlc_media_player_retain`
    pub fn retain(&self) -> Self {
        self.clone()
    }

    /// `libvlc_media_player_set_media`
    ///
    /// Replaces both current and next media, resets per-media delays/AB-loop,
    /// and notifies `on_media_changed`.
    pub fn set_media(&self, media: Option<LibvlcMedia>) {
        let (cbs, notified_media) = {
            let mut guard = self.inner.lock().expect("player mutex poisoned");
            guard.next_media = None;
            guard.spu_delay_us = 0;
            guard.audio_delay_us = 0;
            guard.abloop = AbloopState::default();
            guard.time_us = if media.is_some() { 0 } else { LIBVLC_TIME_INVALID };
            guard.current_title = if media.as_ref().is_some_and(|m| !m.titles.is_empty()) {
                0
            } else {
                -1
            };
            guard.current_chapter = if media
                .as_ref()
                .and_then(|m| m.chapters.first())
                .is_some_and(|c| !c.is_empty())
            {
                0
            } else {
                -1
            };
            guard.selected_program_id = media
                .as_ref()
                .and_then(|m| m.programs.iter().find(|p| p.selected).map(|p| p.group_id));
            guard.media = media;
            Self::recompute_capabilities(&mut guard);
            (guard.cbs.clone(), guard.media.clone())
        };
        if let Some(cb) = cbs {
            cb.on_media_changed(notified_media.as_ref());
        }
    }

    /// `libvlc_media_player_get_media`
    pub fn get_media(&self) -> Option<LibvlcMedia> {
        self.inner.lock().expect("player mutex poisoned").media.clone()
    }

    /// `libvlc_media_player_set_next_media`
    pub fn set_next_media(&self, media: Option<LibvlcMedia>) {
        self.inner.lock().expect("player mutex poisoned").next_media = media;
    }

    /// `libvlc_media_player_get_next_media`
    pub fn get_next_media(&self) -> Option<LibvlcMedia> {
        self.inner
            .lock()
            .expect("player mutex poisoned")
            .next_media
            .clone()
    }

    /// `libvlc_media_player_is_playing`
    pub fn is_playing(&self) -> bool {
        self.inner.lock().expect("player mutex poisoned").state == LibvlcState::Playing
    }

    /// `libvlc_media_player_get_state`
    pub fn get_state(&self) -> LibvlcState {
        self.inner.lock().expect("player mutex poisoned").state
    }

    /// `libvlc_media_player_play`
    pub fn play(&self) -> VlcResult<()> {
        let mut events: Vec<LibvlcState> = Vec::new();
        let (cbs, old_caps, new_caps, new_media) = {
            let mut guard = self.inner.lock().expect("player mutex poisoned");
            if guard.media.is_none() {
                if let Some(next) = guard.next_media.take() {
                    guard.media = Some(next);
                } else {
                    return Err(VlcError::NoObj);
                }
            }
            if guard.state == LibvlcState::Playing {
                return Ok(());
            }
            let prev_caps = guard.capabilities;
            if guard.state == LibvlcState::NothingSpecial || guard.state == LibvlcState::Stopped {
                guard.state = LibvlcState::Opening;
                events.push(LibvlcState::Opening);
                if guard.time_us < 0 {
                    guard.time_us = 0;
                }
            }
            guard.state = LibvlcState::Playing;
            events.push(LibvlcState::Playing);
            if guard.vout_count == 0
                && guard
                    .media
                    .as_ref()
                    .is_some_and(|m| m.tracks.iter().any(|t| t.track_type == LibvlcTrackType::Video))
            {
                guard.vout_count = 1;
            }
            Self::recompute_capabilities(&mut guard);
            (
                guard.cbs.clone(),
                prev_caps,
                guard.capabilities,
                guard.media.clone(),
            )
        };

        if let Some(cb) = cbs {
            for st in events {
                cb.on_state_changed(st);
            }
            if old_caps != new_caps {
                cb.on_capabilities_changed(old_caps, new_caps);
            }
            if let Some(ref m) = new_media
                && m.duration_us > 0
            {
                cb.on_length_changed(m.duration_us);
            }
        }
        Ok(())
    }

    /// `libvlc_media_player_set_pause`
    pub fn set_pause(&self, do_pause: bool) {
        let (cbs, next_state) = {
            let mut guard = self.inner.lock().expect("player mutex poisoned");
            if guard.media.is_none() {
                return;
            }
            let can_pause = guard.media.as_ref().is_some_and(|m| m.pausable);
            if !can_pause && do_pause {
                return;
            }
            let target = if do_pause {
                if guard.state == LibvlcState::Playing || guard.state == LibvlcState::Opening {
                    Some(LibvlcState::Paused)
                } else {
                    None
                }
            } else if guard.state == LibvlcState::Paused {
                Some(LibvlcState::Playing)
            } else {
                None
            };
            if let Some(st) = target {
                guard.state = st;
                (guard.cbs.clone(), Some(st))
            } else {
                (None, None)
            }
        };
        if let (Some(cb), Some(st)) = (cbs, next_state) {
            cb.on_state_changed(st);
        }
    }

    /// `libvlc_media_player_pause`
    pub fn pause(&self) {
        let is_paused = self.get_state() == LibvlcState::Paused;
        self.set_pause(!is_paused);
    }

    /// `libvlc_media_player_stop_async`
    pub fn stop_async(&self) -> VlcResult<()> {
        let (cbs, stopping_media, vout_changed) = {
            let mut guard = self.inner.lock().expect("player mutex poisoned");
            if matches!(
                guard.state,
                LibvlcState::NothingSpecial | LibvlcState::Stopped
            ) {
                return Err(VlcError::InvalidArg("player already stopped".into()));
            }
            guard.state = LibvlcState::Stopping;
            let media_snap = guard.media.clone();
            let old_vout = guard.vout_count;
            guard.vout_count = 0;
            guard.state = LibvlcState::Stopped;
            guard.time_us = if guard.media.is_some() { 0 } else { LIBVLC_TIME_INVALID };
            (guard.cbs.clone(), media_snap, old_vout != 0)
        };
        if let Some(cb) = cbs {
            if let Some(ref m) = stopping_media {
                cb.on_media_stopping(m, LibvlcStoppingReason::User);
            }
            cb.on_state_changed(LibvlcState::Stopping);
            if vout_changed {
                cb.on_vout_changed(0);
            }
            cb.on_state_changed(LibvlcState::Stopped);
        }
        Ok(())
    }

    /// `libvlc_media_player_set_renderer`
    pub fn set_renderer(&self, renderer_name: Option<&str>) -> VlcResult<()> {
        let mut guard = self.inner.lock().expect("player mutex poisoned");
        if matches!(
            guard.state,
            LibvlcState::Playing | LibvlcState::Paused | LibvlcState::Opening
        ) {
            return Err(VlcError::InvalidArg(
                "renderer must be set before playback starts".into(),
            ));
        }
        guard.renderer_name = renderer_name.map(str::to_string);
        Ok(())
    }

    /// `libvlc_media_player_get_length`
    pub fn get_length(&self) -> LibvlcTime {
        let guard = self.inner.lock().expect("player mutex poisoned");
        guard
            .media
            .as_ref()
            .map(|m| m.duration_us)
            .unwrap_or(LIBVLC_TIME_INVALID)
    }

    /// `libvlc_media_player_get_time`
    pub fn get_time(&self) -> LibvlcTime {
        let guard = self.inner.lock().expect("player mutex poisoned");
        if guard.media.is_none() {
            return LIBVLC_TIME_INVALID;
        }
        guard.time_us
    }

    /// `libvlc_media_player_set_time`
    pub fn set_time(&self, time_us: LibvlcTime, _fast: bool) -> VlcResult<()> {
        let (cbs, new_time, new_pos) = {
            let mut guard = self.inner.lock().expect("player mutex poisoned");
            let Some(media) = guard.media.as_ref() else {
                return Err(VlcError::NoObj);
            };
            if !media.seekable || time_us < 0 {
                return Err(VlcError::Unsupported("media is not seekable or time < 0".into()));
            }
            let clamped = if media.duration_us > 0 {
                time_us.min(media.duration_us)
            } else {
                time_us
            };
            let pos = if media.duration_us > 0 {
                clamped as f64 / media.duration_us as f64
            } else {
                0.0
            };
            guard.time_us = clamped;
            (guard.cbs.clone(), clamped, pos)
        };
        if let Some(cb) = cbs {
            cb.on_position_changed(new_time, new_pos);
        }
        Ok(())
    }

    /// `libvlc_media_player_jump_time`
    pub fn jump_time(&self, delta_us: LibvlcTime) -> VlcResult<()> {
        let current = self.get_time();
        if current < 0 {
            return Err(VlcError::NoObj);
        }
        let target = current.saturating_add(delta_us).max(0);
        self.set_time(target, false)
    }

    /// `libvlc_media_player_get_position`
    pub fn get_position(&self) -> f64 {
        let guard = self.inner.lock().expect("player mutex poisoned");
        let Some(media) = guard.media.as_ref() else {
            return -1.0;
        };
        if media.duration_us <= 0 || guard.time_us < 0 {
            return -1.0;
        }
        (guard.time_us as f64 / media.duration_us as f64).clamp(0.0, 1.0)
    }

    /// `libvlc_media_player_set_position`
    pub fn set_position(&self, pos: f64, fast: bool) -> VlcResult<()> {
        if !pos.is_finite() || !(0.0..=1.0).contains(&pos) {
            return Err(VlcError::InvalidArg("position must be in [0.0, 1.0]".into()));
        }
        let len = self.get_length();
        if len <= 0 {
            return Err(VlcError::Unsupported("media length unknown".into()));
        }
        let target = (pos * len as f64) as LibvlcTime;
        self.set_time(target, fast)
    }

    /// `libvlc_media_player_set_abloop_time`
    pub fn set_abloop_time(&self, a_time: LibvlcTime, b_time: LibvlcTime) -> VlcResult<()> {
        if a_time < 0 || b_time <= a_time {
            return Err(VlcError::InvalidArg("b_time must be > a_time >= 0".into()));
        }
        let mut guard = self.inner.lock().expect("player mutex poisoned");
        let Some(media) = guard.media.as_ref() else {
            return Err(VlcError::NoObj);
        };
        let len = media.duration_us;
        let (a_pos, b_pos) = if len > 0 {
            (
                (a_time as f64 / len as f64).clamp(0.0, 1.0),
                (b_time as f64 / len as f64).clamp(0.0, 1.0),
            )
        } else {
            (-1.0, -1.0)
        };
        guard.abloop = AbloopState {
            mode: LibvlcAbloop::B,
            a_time,
            a_pos,
            b_time,
            b_pos,
        };
        Ok(())
    }

    /// `libvlc_media_player_set_abloop_position`
    pub fn set_abloop_position(&self, a_pos: f64, b_pos: f64) -> VlcResult<()> {
        if !a_pos.is_finite()
            || !b_pos.is_finite()
            || !(0.0..=1.0).contains(&a_pos)
            || !(0.0..=1.0).contains(&b_pos)
            || b_pos <= a_pos
        {
            return Err(VlcError::InvalidArg(
                "b_pos must be > a_pos within [0.0, 1.0]".into(),
            ));
        }
        let mut guard = self.inner.lock().expect("player mutex poisoned");
        let Some(media) = guard.media.as_ref() else {
            return Err(VlcError::NoObj);
        };
        let len = media.duration_us;
        let (a_time, b_time) = if len > 0 {
            ((a_pos * len as f64) as LibvlcTime, (b_pos * len as f64) as LibvlcTime)
        } else {
            (LIBVLC_TIME_INVALID, LIBVLC_TIME_INVALID)
        };
        guard.abloop = AbloopState {
            mode: LibvlcAbloop::B,
            a_time,
            a_pos,
            b_time,
            b_pos,
        };
        Ok(())
    }

    /// `libvlc_media_player_reset_abloop`
    pub fn reset_abloop(&self) -> VlcResult<()> {
        let mut guard = self.inner.lock().expect("player mutex poisoned");
        if guard.media.is_none() {
            return Err(VlcError::NoObj);
        }
        guard.abloop = AbloopState::default();
        Ok(())
    }

    /// `libvlc_media_player_get_abloop`
    ///
    /// Returns `(mode, a_time, a_pos, b_time, b_pos)`.
    pub fn get_abloop(&self) -> (LibvlcAbloop, LibvlcTime, f64, LibvlcTime, f64) {
        let guard = self.inner.lock().expect("player mutex poisoned");
        let ab = &guard.abloop;
        (ab.mode, ab.a_time, ab.a_pos, ab.b_time, ab.b_pos)
    }

    /// `libvlc_media_player_set_chapter`
    pub fn set_chapter(&self, chapter: i32) {
        let (cbs, title_desc, title_idx, chapter_desc, chapter_idx) = {
            let mut guard = self.inner.lock().expect("player mutex poisoned");
            let Some(media) = guard.media.as_ref() else {
                return;
            };
            if guard.current_title < 0 || chapter < 0 {
                return;
            }
            let t_idx = guard.current_title as usize;
            let c_idx = chapter as usize;
            let Some(chapters) = media.chapters.get(t_idx) else {
                return;
            };
            let Some(ch) = chapters.get(c_idx).cloned() else {
                return;
            };
            let Some(ti) = media.titles.get(t_idx).cloned() else {
                return;
            };
            guard.current_chapter = chapter;
            guard.time_us = ch.time_offset_us;
            (guard.cbs.clone(), Some(ti), t_idx as u32, Some(ch), c_idx as u32)
        };
        if let (Some(cb), Some(ti), Some(ch)) = (cbs, title_desc, chapter_desc) {
            cb.on_chapter_selection_changed(&ti, title_idx, &ch, chapter_idx);
        }
    }

    /// `libvlc_media_player_get_chapter`
    pub fn get_chapter(&self) -> i32 {
        let guard = self.inner.lock().expect("player mutex poisoned");
        if guard.media.is_none() { -1 } else { guard.current_chapter }
    }

    /// `libvlc_media_player_get_chapter_count`
    pub fn get_chapter_count(&self) -> i32 {
        let guard = self.inner.lock().expect("player mutex poisoned");
        let title = guard.current_title;
        if title < 0 {
            return -1;
        }
        guard
            .media
            .as_ref()
            .and_then(|m| m.chapters.get(title as usize))
            .map(|c| c.len() as i32)
            .unwrap_or(-1)
    }

    /// `libvlc_media_player_get_chapter_count_for_title`
    pub fn get_chapter_count_for_title(&self, title: i32) -> i32 {
        if title < 0 {
            return -1;
        }
        let guard = self.inner.lock().expect("player mutex poisoned");
        guard
            .media
            .as_ref()
            .and_then(|m| m.chapters.get(title as usize))
            .map(|c| c.len() as i32)
            .unwrap_or(-1)
    }

    /// `libvlc_media_player_set_title`
    pub fn set_title(&self, title: u32) {
        let (cbs, title_desc) = {
            let mut guard = self.inner.lock().expect("player mutex poisoned");
            let Some(media) = guard.media.as_ref() else {
                return;
            };
            let Some(ti) = media.titles.get(title as usize).cloned() else {
                return;
            };
            let next_chapter = if media
                .chapters
                .get(title as usize)
                .is_some_and(|c| !c.is_empty())
            {
                0
            } else {
                -1
            };
            guard.current_title = title as i32;
            guard.current_chapter = next_chapter;
            (guard.cbs.clone(), Some(ti))
        };
        if let (Some(cb), Some(ti)) = (cbs, title_desc) {
            cb.on_title_selection_changed(&ti, title);
        }
    }

    /// `libvlc_media_player_get_title`
    pub fn get_title(&self) -> i32 {
        let guard = self.inner.lock().expect("player mutex poisoned");
        if guard.media.is_none() { -1 } else { guard.current_title }
    }

    /// `libvlc_media_player_get_title_count`
    pub fn get_title_count(&self) -> i32 {
        let guard = self.inner.lock().expect("player mutex poisoned");
        guard
            .media
            .as_ref()
            .map(|m| m.titles.len() as i32)
            .unwrap_or(-1)
    }

    /// `libvlc_media_player_previous_chapter`
    pub fn previous_chapter(&self) {
        let cur = self.get_chapter();
        if cur > 0 {
            self.set_chapter(cur - 1);
        }
    }

    /// `libvlc_media_player_next_chapter`
    pub fn next_chapter(&self) {
        let cur = self.get_chapter();
        let count = self.get_chapter_count();
        if cur >= 0 && cur + 1 < count {
            self.set_chapter(cur + 1);
        }
    }

    /// `libvlc_media_player_get_full_title_descriptions`
    pub fn get_full_title_descriptions(&self) -> VlcResult<Vec<LibvlcTitleDescription>> {
        let guard = self.inner.lock().expect("player mutex poisoned");
        let Some(media) = guard.media.as_ref() else {
            return Err(VlcError::NoObj);
        };
        Ok(media.titles.clone())
    }

    /// `libvlc_media_player_get_full_chapter_descriptions`
    pub fn get_full_chapter_descriptions(
        &self,
        title_index: i32,
    ) -> VlcResult<Vec<LibvlcChapterDescription>> {
        let guard = self.inner.lock().expect("player mutex poisoned");
        let Some(media) = guard.media.as_ref() else {
            return Err(VlcError::NoObj);
        };
        let effective = if title_index < 0 {
            guard.current_title
        } else {
            title_index
        };
        if effective < 0 {
            return Err(VlcError::InvalidArg("no active title".into()));
        }
        Ok(media
            .chapters
            .get(effective as usize)
            .cloned()
            .unwrap_or_default())
    }

    /// `libvlc_media_player_get_rate`
    pub fn get_rate(&self) -> f32 {
        self.inner.lock().expect("player mutex poisoned").rate
    }

    /// `libvlc_media_player_set_rate`
    pub fn set_rate(&self, rate: f32) -> VlcResult<()> {
        if !rate.is_finite() || rate <= 0.0 {
            return Err(VlcError::InvalidArg("rate must be positive and finite".into()));
        }
        let cbs = {
            let mut guard = self.inner.lock().expect("player mutex poisoned");
            guard.rate = rate;
            guard.cbs.clone()
        };
        if let Some(cb) = cbs {
            cb.on_rate_changed(rate);
        }
        Ok(())
    }

    /// `libvlc_media_player_has_vout`
    pub fn has_vout(&self) -> u32 {
        self.inner.lock().expect("player mutex poisoned").vout_count
    }

    /// `libvlc_media_player_is_seekable`
    pub fn is_seekable(&self) -> bool {
        self.inner
            .lock()
            .expect("player mutex poisoned")
            .capabilities
            .contains(LIBVLC_CAPABILITY_SEEK)
    }

    /// `libvlc_media_player_can_pause`
    pub fn can_pause(&self) -> bool {
        self.inner
            .lock()
            .expect("player mutex poisoned")
            .capabilities
            .contains(LIBVLC_CAPABILITY_PAUSE)
    }

    /// `libvlc_media_player_program_scrambled`
    pub fn program_scrambled(&self) -> bool {
        self.get_selected_program().is_some_and(|p| p.scrambled)
    }

    /// `libvlc_media_player_next_frame`
    pub fn next_frame(&self) {
        let (cbs, state_changed, status) = {
            let mut guard = self.inner.lock().expect("player mutex poisoned");
            if guard.media.is_none() {
                (guard.cbs.clone(), None, -22) // -EINVAL
            } else if !guard.media.as_ref().is_some_and(|m| m.pausable) {
                (guard.cbs.clone(), None, -95) // -ENOTSUP
            } else {
                let mut sc = None;
                if guard.state == LibvlcState::Playing {
                    guard.state = LibvlcState::Paused;
                    sc = Some(LibvlcState::Paused);
                }
                if guard.state == LibvlcState::Paused {
                    guard.time_us = guard.time_us.saturating_add(40_000);
                    (guard.cbs.clone(), sc, 0)
                } else {
                    (guard.cbs.clone(), sc, -22)
                }
            }
        };
        if let Some(cb) = cbs {
            if let Some(st) = state_changed {
                cb.on_state_changed(st);
            }
            cb.on_next_frame_status(status);
        }
    }

    /// `libvlc_media_player_previous_frame`
    pub fn previous_frame(&self) {
        let (cbs, state_changed, status) = {
            let mut guard = self.inner.lock().expect("player mutex poisoned");
            if guard.media.is_none() {
                (guard.cbs.clone(), None, -22)
            } else if !guard.media.as_ref().is_some_and(|m| m.pausable && m.seekable) {
                (guard.cbs.clone(), None, -95)
            } else {
                let mut sc = None;
                if guard.state == LibvlcState::Playing {
                    guard.state = LibvlcState::Paused;
                    sc = Some(LibvlcState::Paused);
                }
                if guard.state == LibvlcState::Paused {
                    if guard.time_us <= 0 {
                        (guard.cbs.clone(), sc, -34) // -ERANGE
                    } else {
                        guard.time_us = guard.time_us.saturating_sub(40_000).max(0);
                        (guard.cbs.clone(), sc, 0)
                    }
                } else {
                    (guard.cbs.clone(), sc, -22)
                }
            }
        };
        if let Some(cb) = cbs {
            if let Some(st) = state_changed {
                cb.on_state_changed(st);
            }
            cb.on_prev_frame_status(status);
        }
    }

    /// `libvlc_media_player_navigate`
    pub fn navigate(&self, _mode: LibvlcNavigateMode) {}

    /// `libvlc_media_player_set_video_title_display`
    pub fn set_video_title_display(&self, position: LibvlcPosition, timeout_ms: u32) {
        let mut guard = self.inner.lock().expect("player mutex poisoned");
        guard.title_display_pos = position;
        guard.title_display_timeout_ms = timeout_ms;
    }

    /// `libvlc_media_player_get_tracklist`
    pub fn get_tracklist(&self, track_type: LibvlcTrackType, selected: bool) -> Vec<LibvlcMediaTrack> {
        let guard = self.inner.lock().expect("player mutex poisoned");
        let Some(media) = guard.media.as_ref() else {
            return Vec::new();
        };
        media
            .tracks
            .iter()
            .filter(|t| t.track_type == track_type && (!selected || t.selected))
            .cloned()
            .collect()
    }

    /// `libvlc_media_player_get_selected_track`
    pub fn get_selected_track(&self, track_type: LibvlcTrackType) -> Option<LibvlcMediaTrack> {
        let guard = self.inner.lock().expect("player mutex poisoned");
        guard.media.as_ref().and_then(|m| {
            m.tracks
                .iter()
                .find(|t| t.track_type == track_type && t.selected)
                .cloned()
        })
    }

    /// `libvlc_media_player_get_track_from_id`
    pub fn get_track_from_id(&self, id: &str) -> Option<LibvlcMediaTrack> {
        let guard = self.inner.lock().expect("player mutex poisoned");
        guard
            .media
            .as_ref()
            .and_then(|m| m.tracks.iter().find(|t| t.id == id).cloned())
    }

    /// `libvlc_media_player_select_track`
    pub fn select_track(&self, track: &LibvlcMediaTrack) {
        self.select_tracks(track.track_type, &[track]);
    }

    /// `libvlc_media_player_unselect_track_type`
    pub fn unselect_track_type(&self, track_type: LibvlcTrackType) {
        let (cbs, unselected) = {
            let mut guard = self.inner.lock().expect("player mutex poisoned");
            let mut unselected_ids = Vec::new();
            if let Some(media) = guard.media.as_mut() {
                for t in &mut media.tracks {
                    if t.track_type == track_type && t.selected {
                        t.selected = false;
                        unselected_ids.push(t.id.clone());
                    }
                }
            }
            (guard.cbs.clone(), unselected_ids)
        };
        if let Some(cb) = cbs {
            for uid in unselected {
                cb.on_track_selection_changed(track_type, Some(&uid), None);
            }
        }
    }

    /// `libvlc_media_player_select_tracks`
    pub fn select_tracks(&self, track_type: LibvlcTrackType, tracks: &[&LibvlcMediaTrack]) {
        let wanted_ids: Vec<String> = tracks.iter().map(|t| t.id.clone()).collect();
        let (cbs, unselected_ids, selected_ids) = {
            let mut guard = self.inner.lock().expect("player mutex poisoned");
            let mut unselected_ids = Vec::new();
            let mut selected_ids = Vec::new();
            if let Some(media) = guard.media.as_mut() {
                for t in &mut media.tracks {
                    if t.track_type != track_type {
                        continue;
                    }
                    let should_select = wanted_ids.iter().any(|id| id == &t.id);
                    if t.selected && !should_select {
                        t.selected = false;
                        unselected_ids.push(t.id.clone());
                    } else if !t.selected && should_select {
                        t.selected = true;
                        selected_ids.push(t.id.clone());
                    }
                }
            }
            (guard.cbs.clone(), unselected_ids, selected_ids)
        };
        if let Some(cb) = cbs {
            let pairs = unselected_ids.len().max(selected_ids.len());
            for i in 0..pairs {
                cb.on_track_selection_changed(
                    track_type,
                    unselected_ids.get(i).map(String::as_str),
                    selected_ids.get(i).map(String::as_str),
                );
            }
        }
    }

    /// `libvlc_media_player_select_tracks_by_ids`
    ///
    /// `ids` is a comma-separated list of track string identifiers (`""` unselects
    /// all tracks of `track_type`; `None` clears the preference without changing
    /// current selection).
    pub fn select_tracks_by_ids(&self, track_type: LibvlcTrackType, ids: Option<&str>) {
        let Some(ids_str) = ids else {
            self.inner
                .lock()
                .expect("player mutex poisoned")
                .preferred_track_ids
                .remove(&track_type);
            return;
        };
        let parsed: Vec<String> = ids_str
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        let (cbs, unselected_ids, selected_ids) = {
            let mut guard = self.inner.lock().expect("player mutex poisoned");
            guard.preferred_track_ids.insert(track_type, parsed.clone());
            let mut unselected_ids = Vec::new();
            let mut selected_ids = Vec::new();
            if let Some(media) = guard.media.as_mut() {
                for t in &mut media.tracks {
                    if t.track_type != track_type {
                        continue;
                    }
                    let should_select = parsed.iter().any(|id| id == &t.id);
                    if t.selected && !should_select {
                        t.selected = false;
                        unselected_ids.push(t.id.clone());
                    } else if !t.selected && should_select {
                        t.selected = true;
                        selected_ids.push(t.id.clone());
                    }
                }
            }
            (guard.cbs.clone(), unselected_ids, selected_ids)
        };
        if let Some(cb) = cbs {
            let pairs = unselected_ids.len().max(selected_ids.len());
            for i in 0..pairs {
                cb.on_track_selection_changed(
                    track_type,
                    unselected_ids.get(i).map(String::as_str),
                    selected_ids.get(i).map(String::as_str),
                );
            }
        }
    }

    /// `libvlc_media_player_add_slave`
    pub fn add_slave(
        &self,
        slave_type: LibvlcMediaSlaveType,
        uri: &str,
        select: bool,
    ) -> VlcResult<()> {
        if !uri.contains("://") {
            return Err(VlcError::InvalidArg("slave URI must contain a valid scheme".into()));
        }
        let mut guard = self.inner.lock().expect("player mutex poisoned");
        let Some(media) = guard.media.as_mut() else {
            return Err(VlcError::NoObj);
        };
        let priority = if select { 4 } else { 1 };
        media.slaves.push(LibvlcMediaSlave {
            uri: uri.to_string(),
            slave_type,
            priority,
        });
        Ok(())
    }

    /// `libvlc_media_player_select_program_id`
    pub fn select_program_id(&self, group_id: i32) {
        let (cbs, prev_id, changed) = {
            let mut guard = self.inner.lock().expect("player mutex poisoned");
            let prev = guard.selected_program_id.unwrap_or(-1);
            let mut found = false;
            if let Some(media) = guard.media.as_mut() {
                for p in &mut media.programs {
                    if p.group_id == group_id {
                        p.selected = true;
                        found = true;
                    } else {
                        p.selected = false;
                    }
                }
            }
            if found {
                guard.selected_program_id = Some(group_id);
            }
            (guard.cbs.clone(), prev, found)
        };
        if changed && let Some(cb) = cbs {
            cb.on_program_selection_changed(prev_id, group_id);
        }
    }

    /// `libvlc_media_player_get_selected_program`
    pub fn get_selected_program(&self) -> Option<LibvlcPlayerProgram> {
        let guard = self.inner.lock().expect("player mutex poisoned");
        guard
            .media
            .as_ref()
            .and_then(|m| m.programs.iter().find(|p| p.selected).cloned())
    }

    /// `libvlc_media_player_get_program_from_id`
    pub fn get_program_from_id(&self, group_id: i32) -> Option<LibvlcPlayerProgram> {
        let guard = self.inner.lock().expect("player mutex poisoned");
        guard
            .media
            .as_ref()
            .and_then(|m| m.programs.iter().find(|p| p.group_id == group_id).cloned())
    }

    /// `libvlc_media_player_get_programlist`
    pub fn get_programlist(&self) -> Vec<LibvlcPlayerProgram> {
        let guard = self.inner.lock().expect("player mutex poisoned");
        guard
            .media
            .as_ref()
            .map(|m| m.programs.clone())
            .unwrap_or_default()
    }

    // ---- Video controls ----

    /// `libvlc_media_player_set_nsobject`
    pub fn set_nsobject(&self, drawable: usize) {
        self.inner.lock().expect("player mutex poisoned").window = if drawable == 0 {
            LibvlcWindowHandle::None
        } else {
            LibvlcWindowHandle::NsObject(drawable)
        };
    }

    /// `libvlc_media_player_get_nsobject`
    pub fn get_nsobject(&self) -> usize {
        match self.inner.lock().expect("player mutex poisoned").window {
            LibvlcWindowHandle::NsObject(h) => h,
            _ => 0,
        }
    }

    /// `libvlc_media_player_set_xwindow`
    pub fn set_xwindow(&self, drawable: u32) {
        self.inner.lock().expect("player mutex poisoned").window = if drawable == 0 {
            LibvlcWindowHandle::None
        } else {
            LibvlcWindowHandle::XWindow(drawable)
        };
    }

    /// `libvlc_media_player_get_xwindow`
    pub fn get_xwindow(&self) -> u32 {
        match self.inner.lock().expect("player mutex poisoned").window {
            LibvlcWindowHandle::XWindow(w) => w,
            _ => 0,
        }
    }

    /// `libvlc_media_player_set_hwnd`
    pub fn set_hwnd(&self, drawable: usize) {
        self.inner.lock().expect("player mutex poisoned").window = if drawable == 0 {
            LibvlcWindowHandle::None
        } else {
            LibvlcWindowHandle::Hwnd(drawable)
        };
    }

    /// `libvlc_media_player_get_hwnd`
    pub fn get_hwnd(&self) -> usize {
        match self.inner.lock().expect("player mutex poisoned").window {
            LibvlcWindowHandle::Hwnd(h) => h,
            _ => 0,
        }
    }

    /// `libvlc_media_player_set_android_context`
    pub fn set_android_context(&self, awindow_handler: usize) {
        self.inner.lock().expect("player mutex poisoned").window = if awindow_handler == 0 {
            LibvlcWindowHandle::None
        } else {
            LibvlcWindowHandle::AndroidContext(awindow_handler)
        };
    }

    /// `libvlc_video_set_callbacks`
    pub fn video_set_callbacks(&self, cbs: Option<Arc<dyn LibvlcVideoMemoryCallbacks>>) {
        self.inner
            .lock()
            .expect("player mutex poisoned")
            .video_mem_cbs = cbs;
    }

    /// `libvlc_video_set_format`
    pub fn video_set_format(&self, chroma: VlcFourcc, width: u32, height: u32, pitch: u32) {
        let mut guard = self.inner.lock().expect("player mutex poisoned");
        guard.video_fmt_cbs = None;
        guard.video_fmt = Some(LibvlcVideoFormat {
            chroma,
            width,
            height,
            pitch,
        });
    }

    /// `libvlc_video_set_format_callbacks`
    pub fn video_set_format_callbacks(&self, cbs: Arc<dyn LibvlcVideoFormatCallbacks>) {
        let mut guard = self.inner.lock().expect("player mutex poisoned");
        guard.video_fmt = None;
        guard.video_fmt_cbs = Some(cbs);
    }

    /// `libvlc_video_set_output_callbacks`
    pub fn video_set_output_callbacks(
        &self,
        engine: LibvlcVideoEngine,
        cbs: Option<Arc<dyn LibvlcVideoOutputCallbacks>>,
    ) -> bool {
        let mut guard = self.inner.lock().expect("player mutex poisoned");
        guard.video_engine = engine;
        guard.video_output_cbs = cbs;
        true
    }

    /// `libvlc_video_set_anw_callbacks`
    pub fn video_set_anw_callbacks(&self, cbs: Arc<dyn LibvlcVideoOutputCallbacks>) -> bool {
        self.video_set_output_callbacks(LibvlcVideoEngine::Anw, Some(cbs))
    }

    /// `libvlc_toggle_fullscreen`
    pub fn toggle_fullscreen(&self) {
        let mut guard = self.inner.lock().expect("player mutex poisoned");
        guard.fullscreen = !guard.fullscreen;
    }

    /// `libvlc_set_fullscreen`
    pub fn set_fullscreen(&self, fullscreen: bool) {
        self.inner.lock().expect("player mutex poisoned").fullscreen = fullscreen;
    }

    /// `libvlc_get_fullscreen`
    pub fn get_fullscreen(&self) -> bool {
        self.inner.lock().expect("player mutex poisoned").fullscreen
    }

    /// `libvlc_video_set_key_input`
    pub fn video_set_key_input(&self, on: bool) {
        self.inner.lock().expect("player mutex poisoned").key_input = on;
    }

    /// `libvlc_video_set_mouse_input`
    pub fn video_set_mouse_input(&self, on: bool) {
        self.inner.lock().expect("player mutex poisoned").mouse_input = on;
    }

    /// `libvlc_video_get_size`
    pub fn video_get_size(&self, num: u32) -> VlcResult<(u32, u32)> {
        let guard = self.inner.lock().expect("player mutex poisoned");
        let Some(media) = guard.media.as_ref() else {
            return Err(VlcError::NoObj);
        };
        media
            .tracks
            .iter()
            .filter_map(|t| match t.detail {
                LibvlcMediaTrackDetail::Video(v) => Some((v.width, v.height)),
                _ => None,
            })
            .nth(num as usize)
            .ok_or_else(|| VlcError::NotFound(format!("video output {num} not found")))
    }

    /// `libvlc_video_get_cursor`
    pub fn video_get_cursor(&self, num: u32) -> VlcResult<(i32, i32)> {
        let guard = self.inner.lock().expect("player mutex poisoned");
        if num >= guard.vout_count && guard.vout_count == 0 {
            return Err(VlcError::NotFound(format!("video output {num} not found")));
        }
        Ok(guard.cursor_pos)
    }

    /// `libvlc_video_get_scale`
    pub fn video_get_scale(&self) -> f32 {
        self.inner.lock().expect("player mutex poisoned").video_scale
    }

    /// `libvlc_video_set_scale`
    pub fn video_set_scale(&self, factor: f32) {
        if factor.is_finite() && factor >= 0.0 {
            self.inner.lock().expect("player mutex poisoned").video_scale = factor;
        }
    }

    /// `libvlc_video_get_aspect_ratio`
    pub fn video_get_aspect_ratio(&self) -> Option<String> {
        self.inner
            .lock()
            .expect("player mutex poisoned")
            .aspect_ratio
            .clone()
    }

    /// `libvlc_video_set_aspect_ratio`
    pub fn video_set_aspect_ratio(&self, aspect: Option<&str>) {
        let mut guard = self.inner.lock().expect("player mutex poisoned");
        match aspect {
            None | Some("") => guard.aspect_ratio = None,
            Some("fill") => guard.aspect_ratio = Some("fill".into()),
            Some(ratio) => {
                if let Some((w, h)) = ratio.split_once(':')
                    && w.parse::<u32>().is_ok_and(|x| x > 0)
                    && h.parse::<u32>().is_ok_and(|y| y > 0)
                {
                    guard.aspect_ratio = Some(ratio.to_string());
                }
            }
        }
    }

    /// `libvlc_video_get_display_fit`
    pub fn video_get_display_fit(&self) -> LibvlcVideoFitMode {
        self.inner.lock().expect("player mutex poisoned").display_fit
    }

    /// `libvlc_video_set_display_fit`
    pub fn video_set_display_fit(&self, fit: LibvlcVideoFitMode) {
        self.inner.lock().expect("player mutex poisoned").display_fit = fit;
    }

    /// `libvlc_video_update_viewpoint`
    pub fn video_update_viewpoint(
        &self,
        viewpoint: &LibvlcVideoViewpoint,
        absolute: bool,
    ) -> VlcResult<()> {
        let mut guard = self.inner.lock().expect("player mutex poisoned");
        guard.viewpoint.apply(viewpoint, absolute)
    }

    /// Returns the current viewpoint.
    pub fn video_get_viewpoint(&self) -> LibvlcVideoViewpoint {
        self.inner.lock().expect("player mutex poisoned").viewpoint
    }

    /// `libvlc_video_get_video_stereo_mode`
    pub fn video_get_video_stereo_mode(&self) -> LibvlcVideoStereoMode {
        self.inner
            .lock()
            .expect("player mutex poisoned")
            .video_stereo_mode
    }

    /// `libvlc_video_set_video_stereo_mode`
    pub fn video_set_video_stereo_mode(&self, mode: LibvlcVideoStereoMode) {
        self.inner
            .lock()
            .expect("player mutex poisoned")
            .video_stereo_mode = mode;
    }

    /// `libvlc_video_get_spu_delay`
    pub fn video_get_spu_delay(&self) -> LibvlcTime {
        self.inner.lock().expect("player mutex poisoned").spu_delay_us
    }

    /// `libvlc_video_set_spu_delay`
    pub fn video_set_spu_delay(&self, delay_us: LibvlcTime) -> VlcResult<()> {
        self.inner.lock().expect("player mutex poisoned").spu_delay_us = delay_us;
        Ok(())
    }

    /// `libvlc_video_get_spu_text_scale`
    pub fn video_get_spu_text_scale(&self) -> f32 {
        self.inner
            .lock()
            .expect("player mutex poisoned")
            .spu_text_scale
    }

    /// `libvlc_video_set_spu_text_scale` (clamped to `[0.1, 5.0]`).
    pub fn video_set_spu_text_scale(&self, scale: f32) {
        if scale.is_finite() {
            self.inner
                .lock()
                .expect("player mutex poisoned")
                .spu_text_scale = scale.clamp(0.1, 5.0);
        }
    }

    /// `libvlc_video_set_crop_ratio`
    pub fn video_set_crop_ratio(&self, num: u32, den: u32) {
        let mut guard = self.inner.lock().expect("player mutex poisoned");
        guard.crop = if den == 0 {
            LibvlcCropMode::None
        } else {
            LibvlcCropMode::Ratio { num, den }
        };
    }

    /// `libvlc_video_set_crop_window`
    pub fn video_set_crop_window(&self, x: u32, y: u32, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.inner.lock().expect("player mutex poisoned").crop = LibvlcCropMode::Window {
            x,
            y,
            width,
            height,
        };
    }

    /// `libvlc_video_set_crop_border`
    pub fn video_set_crop_border(&self, left: u32, right: u32, top: u32, bottom: u32) {
        let mut guard = self.inner.lock().expect("player mutex poisoned");
        guard.crop = if left == 0 && right == 0 && top == 0 && bottom == 0 {
            LibvlcCropMode::None
        } else {
            LibvlcCropMode::Border {
                left,
                right,
                top,
                bottom,
            }
        };
    }

    /// Returns the active video crop mode.
    pub fn video_get_crop(&self) -> LibvlcCropMode {
        self.inner.lock().expect("player mutex poisoned").crop
    }

    /// `libvlc_video_get_teletext`
    pub fn video_get_teletext(&self) -> i32 {
        self.inner
            .lock()
            .expect("player mutex poisoned")
            .teletext_page
    }

    /// `libvlc_video_set_teletext`
    pub fn video_set_teletext(&self, page: i32) {
        let mut guard = self.inner.lock().expect("player mutex poisoned");
        if page == 0 || (1..1000).contains(&page) {
            guard.teletext_page = page;
        } else if page == LibvlcTeletextKey::Index as i32 {
            guard.teletext_page = 100;
        }
    }

    /// `libvlc_video_set_teletext_transparency`
    pub fn video_set_teletext_transparency(&self, transparent: bool) {
        self.inner
            .lock()
            .expect("player mutex poisoned")
            .teletext_transparent = transparent;
    }

    /// `libvlc_video_get_teletext_transparency`
    pub fn video_get_teletext_transparency(&self) -> bool {
        self.inner
            .lock()
            .expect("player mutex poisoned")
            .teletext_transparent
    }

    /// `libvlc_video_take_snapshot`
    pub fn video_take_snapshot(
        &self,
        num: u32,
        filepath: &str,
        _width: u32,
        _height: u32,
    ) -> VlcResult<()> {
        let cbs = {
            let guard = self.inner.lock().expect("player mutex poisoned");
            if guard.vout_count == 0 || num >= guard.vout_count {
                return Err(VlcError::NotFound(format!("video output {num} not found")));
            }
            guard.cbs.clone()
        };
        if let Some(cb) = cbs {
            cb.on_screenshot_taken(filepath);
        }
        Ok(())
    }

    /// `libvlc_video_get_deinterlace`
    pub fn video_get_deinterlace(&self) -> (i32, Option<String>) {
        let guard = self.inner.lock().expect("player mutex poisoned");
        (guard.deinterlace_state, guard.deinterlace_mode.clone())
    }

    /// `libvlc_video_set_deinterlace`
    pub fn video_set_deinterlace(&self, deinterlace: i32, mode: Option<&str>) -> VlcResult<()> {
        if !(-1..=1).contains(&deinterlace) {
            return Err(VlcError::InvalidArg("deinterlace state must be -1, 0, or 1".into()));
        }
        if let Some(m) = mode {
            const VALID_MODES: [&str; 10] = [
                "discard", "blend", "mean", "bob", "linear", "x", "yadif", "yadif2x", "phosphor",
                "ivtc",
            ];
            if !VALID_MODES.contains(&m) {
                return Err(VlcError::InvalidArg(format!(
                    "unrecognized deinterlace mode: {m}"
                )));
            }
        }
        let mut guard = self.inner.lock().expect("player mutex poisoned");
        guard.deinterlace_state = deinterlace;
        guard.deinterlace_mode = mode.map(str::to_string);
        Ok(())
    }

    /// `libvlc_video_get_marquee_int`
    pub fn video_get_marquee_int(&self, option: LibvlcVideoMarqueeOption) -> i32 {
        let m = &self.inner.lock().expect("player mutex poisoned").marquee;
        match option {
            LibvlcVideoMarqueeOption::Enable => i32::from(m.enabled),
            LibvlcVideoMarqueeOption::Text => 0,
            LibvlcVideoMarqueeOption::Color => m.color,
            LibvlcVideoMarqueeOption::Opacity => m.opacity,
            LibvlcVideoMarqueeOption::Position => m.position,
            LibvlcVideoMarqueeOption::Refresh => m.refresh,
            LibvlcVideoMarqueeOption::Size => m.size,
            LibvlcVideoMarqueeOption::Timeout => m.timeout,
            LibvlcVideoMarqueeOption::X => m.x,
            LibvlcVideoMarqueeOption::Y => m.y,
        }
    }

    /// `libvlc_video_set_marquee_int`
    pub fn video_set_marquee_int(&self, option: LibvlcVideoMarqueeOption, val: i32) {
        let m = &mut self.inner.lock().expect("player mutex poisoned").marquee;
        match option {
            LibvlcVideoMarqueeOption::Enable => m.enabled = val != 0,
            LibvlcVideoMarqueeOption::Text => {}
            LibvlcVideoMarqueeOption::Color => m.color = val,
            LibvlcVideoMarqueeOption::Opacity => m.opacity = val.clamp(0, 255),
            LibvlcVideoMarqueeOption::Position => m.position = val,
            LibvlcVideoMarqueeOption::Refresh => m.refresh = val,
            LibvlcVideoMarqueeOption::Size => m.size = val,
            LibvlcVideoMarqueeOption::Timeout => m.timeout = val,
            LibvlcVideoMarqueeOption::X => m.x = val,
            LibvlcVideoMarqueeOption::Y => m.y = val,
        }
    }

    /// `libvlc_video_set_marquee_string`
    pub fn video_set_marquee_string(&self, option: LibvlcVideoMarqueeOption, text: &str) {
        if option == LibvlcVideoMarqueeOption::Text {
            self.inner
                .lock()
                .expect("player mutex poisoned")
                .marquee
                .text = text.to_string();
        }
    }

    /// `libvlc_video_get_logo_int`
    pub fn video_get_logo_int(&self, option: LibvlcVideoLogoOption) -> i32 {
        let l = &self.inner.lock().expect("player mutex poisoned").logo;
        match option {
            LibvlcVideoLogoOption::Enable => i32::from(l.enabled),
            LibvlcVideoLogoOption::File => 0,
            LibvlcVideoLogoOption::X => l.x,
            LibvlcVideoLogoOption::Y => l.y,
            LibvlcVideoLogoOption::Delay => l.delay,
            LibvlcVideoLogoOption::Repeat => l.repeat,
            LibvlcVideoLogoOption::Opacity => l.opacity,
            LibvlcVideoLogoOption::Position => l.position,
        }
    }

    /// `libvlc_video_set_logo_int`
    pub fn video_set_logo_int(&self, option: LibvlcVideoLogoOption, value: i32) {
        let l = &mut self.inner.lock().expect("player mutex poisoned").logo;
        match option {
            LibvlcVideoLogoOption::Enable => l.enabled = value != 0,
            LibvlcVideoLogoOption::File => {}
            LibvlcVideoLogoOption::X => l.x = value,
            LibvlcVideoLogoOption::Y => l.y = value,
            LibvlcVideoLogoOption::Delay => l.delay = value,
            LibvlcVideoLogoOption::Repeat => l.repeat = value,
            LibvlcVideoLogoOption::Opacity => l.opacity = value.clamp(0, 255),
            LibvlcVideoLogoOption::Position => l.position = value,
        }
    }

    /// `libvlc_video_set_logo_string`
    pub fn video_set_logo_string(&self, option: LibvlcVideoLogoOption, value: &str) {
        if option == LibvlcVideoLogoOption::File {
            self.inner.lock().expect("player mutex poisoned").logo.file = value.to_string();
        }
    }

    /// `libvlc_video_get_adjust_int`
    pub fn video_get_adjust_int(&self, option: LibvlcVideoAdjustOption) -> i32 {
        let a = &self.inner.lock().expect("player mutex poisoned").adjust;
        match option {
            LibvlcVideoAdjustOption::Enable => i32::from(a.enabled),
            LibvlcVideoAdjustOption::Contrast => a.contrast as i32,
            LibvlcVideoAdjustOption::Brightness => a.brightness as i32,
            LibvlcVideoAdjustOption::Hue => a.hue as i32,
            LibvlcVideoAdjustOption::Saturation => a.saturation as i32,
            LibvlcVideoAdjustOption::Gamma => a.gamma as i32,
        }
    }

    /// `libvlc_video_set_adjust_int`
    pub fn video_set_adjust_int(&self, option: LibvlcVideoAdjustOption, value: i32) {
        let a = &mut self.inner.lock().expect("player mutex poisoned").adjust;
        match option {
            LibvlcVideoAdjustOption::Enable => a.enabled = value != 0,
            LibvlcVideoAdjustOption::Hue => a.hue = value as f32,
            LibvlcVideoAdjustOption::Contrast
            | LibvlcVideoAdjustOption::Brightness
            | LibvlcVideoAdjustOption::Saturation
            | LibvlcVideoAdjustOption::Gamma => {}
        }
    }

    /// `libvlc_video_get_adjust_float`
    pub fn video_get_adjust_float(&self, option: LibvlcVideoAdjustOption) -> f32 {
        let a = &self.inner.lock().expect("player mutex poisoned").adjust;
        match option {
            LibvlcVideoAdjustOption::Enable => {
                if a.enabled { 1.0 } else { 0.0 }
            }
            LibvlcVideoAdjustOption::Contrast => a.contrast,
            LibvlcVideoAdjustOption::Brightness => a.brightness,
            LibvlcVideoAdjustOption::Hue => a.hue,
            LibvlcVideoAdjustOption::Saturation => a.saturation,
            LibvlcVideoAdjustOption::Gamma => a.gamma,
        }
    }

    /// `libvlc_video_set_adjust_float`
    pub fn video_set_adjust_float(&self, option: LibvlcVideoAdjustOption, value: f32) {
        if !value.is_finite() {
            return;
        }
        let a = &mut self.inner.lock().expect("player mutex poisoned").adjust;
        match option {
            LibvlcVideoAdjustOption::Enable => a.enabled = value != 0.0,
            LibvlcVideoAdjustOption::Contrast => a.contrast = value.clamp(0.0, 2.0),
            LibvlcVideoAdjustOption::Brightness => a.brightness = value.clamp(0.0, 2.0),
            LibvlcVideoAdjustOption::Hue => a.hue = value.clamp(-180.0, 180.0),
            LibvlcVideoAdjustOption::Saturation => a.saturation = value.clamp(0.0, 3.0),
            LibvlcVideoAdjustOption::Gamma => a.gamma = value.clamp(0.01, 10.0),
        }
    }

    /// `libvlc_video_set_projection_mode`
    pub fn video_set_projection_mode(&self, projection_mode: LibvlcVideoProjection) {
        self.inner
            .lock()
            .expect("player mutex poisoned")
            .projection_mode = Some(projection_mode);
    }

    /// `libvlc_video_unset_projection_mode`
    pub fn video_unset_projection_mode(&self) {
        self.inner
            .lock()
            .expect("player mutex poisoned")
            .projection_mode = None;
    }

    // ---- Audio controls ----

    /// `libvlc_audio_set_callbacks`
    pub fn audio_set_callbacks(&self, cbs: Option<Arc<dyn LibvlcAudioCallbacks>>) {
        self.inner.lock().expect("player mutex poisoned").audio_cbs = cbs;
    }

    /// `libvlc_audio_set_format_callbacks`
    pub fn audio_set_format_callbacks(&self, cbs: Arc<dyn LibvlcAudioFormatCallbacks>) {
        let mut guard = self.inner.lock().expect("player mutex poisoned");
        guard.audio_fmt = None;
        guard.audio_fmt_cbs = Some(cbs);
    }

    /// `libvlc_audio_set_format`
    pub fn audio_set_format(&self, format: VlcFourcc, rate: u32, channels: u32) {
        let mut guard = self.inner.lock().expect("player mutex poisoned");
        guard.audio_fmt_cbs = None;
        guard.audio_fmt = Some(LibvlcAudioFormat {
            format,
            rate,
            channels,
        });
    }

    /// `libvlc_audio_output_list_get`
    pub fn audio_output_list_get(instance: &LibvlcInstance) -> Vec<LibvlcAudioOutput> {
        instance.audio_outputs.clone()
    }

    /// `libvlc_audio_output_set`
    pub fn audio_output_set(&self, name: &str) -> VlcResult<()> {
        let mut guard = self.inner.lock().expect("player mutex poisoned");
        if matches!(
            guard.state,
            LibvlcState::Playing | LibvlcState::Paused | LibvlcState::Opening
        ) {
            return Err(VlcError::InvalidArg(
                "audio output cannot be changed while playing".into(),
            ));
        }
        if guard.instance.audio_outputs.iter().any(|o| o.name == name) {
            guard.audio_output = name.to_string();
            Ok(())
        } else {
            Err(VlcError::NotFound(format!("audio output '{name}' not found")))
        }
    }

    /// `libvlc_audio_output_device_enum`
    pub fn audio_output_device_enum(&self) -> Vec<LibvlcAudioOutputDevice> {
        let guard = self.inner.lock().expect("player mutex poisoned");
        guard
            .instance
            .audio_devices
            .get(&guard.audio_output)
            .cloned()
            .unwrap_or_default()
    }

    /// `libvlc_audio_output_device_set`
    pub fn audio_output_device_set(&self, device_id: &str) -> VlcResult<()> {
        let cbs = {
            let mut guard = self.inner.lock().expect("player mutex poisoned");
            guard.audio_device = Some(device_id.to_string());
            guard.cbs.clone()
        };
        if let Some(cb) = cbs {
            cb.on_audio_device_changed(device_id);
        }
        Ok(())
    }

    /// `libvlc_audio_output_device_get`
    pub fn audio_output_device_get(&self) -> Option<String> {
        self.inner
            .lock()
            .expect("player mutex poisoned")
            .audio_device
            .clone()
    }

    /// `libvlc_audio_toggle_mute`
    pub fn audio_toggle_mute(&self) {
        let muted = self.audio_get_mute().unwrap_or(false);
        self.audio_set_mute(!muted);
    }

    /// `libvlc_audio_get_mute`
    pub fn audio_get_mute(&self) -> Option<bool> {
        Some(self.inner.lock().expect("player mutex poisoned").muted)
    }

    /// `libvlc_audio_set_mute`
    pub fn audio_set_mute(&self, status: bool) {
        let cbs = {
            let mut guard = self.inner.lock().expect("player mutex poisoned");
            guard.muted = status;
            guard.cbs.clone()
        };
        if let Some(cb) = cbs {
            cb.on_audio_mute_changed(status);
        }
    }

    /// `libvlc_audio_get_volume`
    pub fn audio_get_volume(&self) -> i32 {
        self.inner.lock().expect("player mutex poisoned").volume
    }

    /// `libvlc_audio_set_volume`
    ///
    /// Accepts `0..=200` (percent, where 100 = 0 dB).
    pub fn audio_set_volume(&self, volume: i32) -> VlcResult<()> {
        if !(0..=200).contains(&volume) {
            return Err(VlcError::InvalidArg("volume out of range [0, 200]".into()));
        }
        let cbs = {
            let mut guard = self.inner.lock().expect("player mutex poisoned");
            guard.volume = volume;
            guard.cbs.clone()
        };
        if let Some(cb) = cbs {
            cb.on_audio_volume_changed(volume as f32 / 100.0);
        }
        Ok(())
    }

    /// `libvlc_audio_get_stereomode`
    pub fn audio_get_stereomode(&self) -> LibvlcAudioOutputStereomode {
        self.inner
            .lock()
            .expect("player mutex poisoned")
            .audio_stereomode
    }

    /// `libvlc_audio_set_stereomode`
    pub fn audio_set_stereomode(&self, mode: LibvlcAudioOutputStereomode) -> VlcResult<()> {
        self.inner
            .lock()
            .expect("player mutex poisoned")
            .audio_stereomode = mode;
        Ok(())
    }

    /// `libvlc_audio_get_mixmode`
    pub fn audio_get_mixmode(&self) -> LibvlcAudioOutputMixmode {
        self.inner
            .lock()
            .expect("player mutex poisoned")
            .audio_mixmode
    }

    /// `libvlc_audio_set_mixmode`
    pub fn audio_set_mixmode(&self, mode: LibvlcAudioOutputMixmode) -> VlcResult<()> {
        self.inner
            .lock()
            .expect("player mutex poisoned")
            .audio_mixmode = mode;
        Ok(())
    }

    /// `libvlc_audio_get_delay`
    pub fn audio_get_delay(&self) -> LibvlcTime {
        self.inner
            .lock()
            .expect("player mutex poisoned")
            .audio_delay_us
    }

    /// `libvlc_audio_set_delay`
    pub fn audio_set_delay(&self, delay_us: LibvlcTime) -> VlcResult<()> {
        self.inner
            .lock()
            .expect("player mutex poisoned")
            .audio_delay_us = delay_us;
        Ok(())
    }

    /// `libvlc_media_player_set_equalizer`
    pub fn set_equalizer(&self, equalizer: Option<&LibvlcEqualizer>) -> VlcResult<()> {
        self.inner.lock().expect("player mutex poisoned").equalizer = equalizer.cloned();
        Ok(())
    }

    /// `libvlc_media_player_get_role`
    pub fn get_role(&self) -> LibvlcMediaPlayerRole {
        self.inner.lock().expect("player mutex poisoned").role
    }

    /// `libvlc_media_player_set_role`
    pub fn set_role(&self, role: LibvlcMediaPlayerRole) -> VlcResult<()> {
        self.inner.lock().expect("player mutex poisoned").role = role;
        Ok(())
    }

    /// `libvlc_media_player_record`
    pub fn record(&self, enable: bool, dir_path: Option<&str>) {
        let (cbs, file_path) = {
            let mut guard = self.inner.lock().expect("player mutex poisoned");
            if enable && !guard.recording {
                guard.recording_dir = dir_path.map(str::to_string);
            }
            guard.recording = enable;
            let path = if !enable {
                guard.recording_dir.clone()
            } else {
                None
            };
            (guard.cbs.clone(), path)
        };
        if let Some(cb) = cbs {
            cb.on_recording_changed(enable, file_path.as_deref());
        }
    }

    // ---- Time watcher API ----

    /// `libvlc_media_player_watch_time`
    pub fn watch_time(
        &self,
        min_period_us: LibvlcTime,
        cbs: Arc<dyn LibvlcWatchTimeCallbacks>,
    ) -> VlcResult<()> {
        let mut guard = self.inner.lock().expect("player mutex poisoned");
        if guard.watch_timer.is_some() {
            return Err(VlcError::InvalidArg("already watching for time events".into()));
        }
        guard.watch_timer = Some(WatchTimerState {
            min_period_us: min_period_us.max(0),
            cbs,
            seeking: false,
        });
        Ok(())
    }

    /// `libvlc_media_player_unwatch_time`
    pub fn unwatch_time(&self) {
        self.inner.lock().expect("player mutex poisoned").watch_timer = None;
    }

    /// Dispatches a time point update to the registered watcher if not seeking.
    pub fn notify_time_point(&self, point: &LibvlcMediaPlayerTimePoint) {
        let timer_cb = {
            let guard = self.inner.lock().expect("player mutex poisoned");
            guard.watch_timer.as_ref().and_then(|t| {
                if t.seeking {
                    None
                } else {
                    let _ = t.min_period_us;
                    Some(t.cbs.clone())
                }
            })
        };
        if let Some(cb) = timer_cb {
            cb.on_update(point);
        }
    }

    // ---- Concurrency API ----

    /// `libvlc_media_player_lock` (recursive mutex lock).
    pub fn lock(&self) {
        let me = std::thread::current().id();
        let (mtx, cv) = &*self.user_lock;
        let mut state = mtx.lock().expect("user lock poisoned");
        while state.depth > 0 && state.owner != Some(me) {
            state = cv.wait(state).expect("user lock wait poisoned");
        }
        state.owner = Some(me);
        state.depth += 1;
    }

    /// `libvlc_media_player_unlock`
    pub fn unlock(&self) {
        let me = std::thread::current().id();
        let (mtx, cv) = &*self.user_lock;
        let mut state = mtx.lock().expect("user lock poisoned");
        if state.owner == Some(me) && state.depth > 0 {
            state.depth -= 1;
            if state.depth == 0 {
                state.owner = None;
                cv.notify_one();
            }
        }
    }

    /// `libvlc_media_player_wait`
    ///
    /// Atomically releases the player lock (which must be held once by the
    /// current thread), waits for `signal()`, and re-acquires the lock.
    pub fn wait(&self) {
        self.unlock();
        {
            let (smtx, scv) = &*self.signal_cv;
            let guard = smtx.lock().expect("signal mutex poisoned");
            let _guard = scv.wait(guard).expect("signal wait poisoned");
        }
        self.lock();
    }

    /// `libvlc_media_player_signal`
    pub fn signal(&self) {
        let (_smtx, scv) = &*self.signal_cv;
        scv.notify_all();
    }

    fn recompute_capabilities(guard: &mut PlayerInner) {
        let Some(media) = guard.media.as_ref() else {
            guard.capabilities = LibvlcCapabilities::empty();
            return;
        };
        guard.capabilities = LibvlcCapabilities::empty()
            .with_flag(LIBVLC_CAPABILITY_SEEK, media.seekable)
            .with_flag(LIBVLC_CAPABILITY_PAUSE, media.pausable)
            .with_flag(LIBVLC_CAPABILITY_CHANGE_RATE, true)
            .with_flag(LIBVLC_CAPABILITY_REWIND, media.seekable);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct TestCallbacks {
        states: Mutex<Vec<LibvlcState>>,
        media_changes: AtomicUsize,
        stopping_count: AtomicUsize,
    }

    impl TestCallbacks {
        fn new() -> Self {
            Self {
                states: Mutex::new(Vec::new()),
                media_changes: AtomicUsize::new(0),
                stopping_count: AtomicUsize::new(0),
            }
        }
    }

    impl LibvlcMediaPlayerCallbacks for TestCallbacks {
        fn on_media_changed(&self, _media: Option<&LibvlcMedia>) {
            self.media_changes.fetch_add(1, Ordering::SeqCst);
        }
        fn on_media_stopping(&self, _media: &LibvlcMedia, _reason: LibvlcStoppingReason) {
            self.stopping_count.fetch_add(1, Ordering::SeqCst);
        }
        fn on_state_changed(&self, state: LibvlcState) {
            self.states.lock().unwrap().push(state);
        }
    }

    #[test]
    fn player_lifecycle_and_callbacks() {
        let inst = LibvlcInstance::default();
        let cbs = Arc::new(TestCallbacks::new());
        let mp = LibvlcMediaPlayer::new(&inst, Some(cbs.clone()));

        assert_eq!(mp.get_state(), LibvlcState::NothingSpecial);
        assert!(mp.play().is_err());

        let mut media = LibvlcMedia::new("file:///tmp/demo.mp4");
        media.duration_us = vlc_tick_from_sec(120);
        mp.set_media(Some(media));
        assert_eq!(cbs.media_changes.load(Ordering::SeqCst), 1);
        assert_eq!(mp.get_length(), 120_000_000);

        mp.play().unwrap();
        assert!(mp.is_playing());
        mp.pause();
        assert_eq!(mp.get_state(), LibvlcState::Paused);
        mp.set_pause(false);
        assert_eq!(mp.get_state(), LibvlcState::Playing);

        mp.stop_async().unwrap();
        assert_eq!(mp.get_state(), LibvlcState::Stopped);
        assert_eq!(cbs.stopping_count.load(Ordering::SeqCst), 1);

        let observed = cbs.states.lock().unwrap().clone();
        assert_eq!(
            observed,
            vec![
                LibvlcState::Opening,
                LibvlcState::Playing,
                LibvlcState::Paused,
                LibvlcState::Playing,
                LibvlcState::Stopping,
                LibvlcState::Stopped,
            ]
        );
    }

    #[test]
    fn abloop_time_position_and_reset() {
        let inst = LibvlcInstance::default();
        let mut media = LibvlcMedia::new("file:///tmp/clip.mkv");
        media.duration_us = 10_000_000; // 10s
        let mp = LibvlcMediaPlayer::new_from_media(&inst, media, None);

        assert!(mp.set_abloop_time(5_000_000, 3_000_000).is_err());
        mp.set_abloop_time(2_000_000, 6_000_000).unwrap();
        let (mode, a_t, a_p, b_t, b_p) = mp.get_abloop();
        assert_eq!(mode, LibvlcAbloop::B);
        assert_eq!(a_t, 2_000_000);
        assert_eq!(b_t, 6_000_000);
        assert!((a_p - 0.2).abs() < 1e-6);
        assert!((b_p - 0.6).abs() < 1e-6);

        mp.reset_abloop().unwrap();
        assert_eq!(mp.get_abloop().0, LibvlcAbloop::None);
    }

    #[test]
    fn equalizer_presets_and_clamping() {
        assert_eq!(LibvlcEqualizer::preset_count(), 18);
        assert_eq!(LibvlcEqualizer::band_count(), 10);
        assert_eq!(LibvlcEqualizer::preset_name(0), Some("Flat"));
        assert_eq!(LibvlcEqualizer::band_frequency(0), 31.25);
        assert_eq!(LibvlcEqualizer::band_frequency(99), -1.0);

        let mut eq = LibvlcEqualizer::new_from_preset(13).unwrap(); // Rock
        assert_eq!(eq.get_preamp(), 5.0);
        assert!(eq.set_preamp(f32::NAN).is_err());
        eq.set_preamp(42.0).unwrap();
        assert_eq!(eq.get_preamp(), 20.0);

        assert!(eq.set_amp_at_index(1.0, 10).is_err());
        eq.set_amp_at_index(-30.0, 0).unwrap();
        assert_eq!(eq.get_amp_at_index(0), -20.0);
        assert!(eq.get_amp_at_index(10).is_nan());
    }

    #[test]
    fn time_point_interpolation_and_next_date() {
        let point = LibvlcMediaPlayerTimePoint {
            position: 0.25,
            rate: 2.0,
            ts_us: 2_500_000,
            length_us: 10_000_000,
            system_date_us: 1_000_000,
        };
        let (ts, pos) = point.interpolate(1_500_000).unwrap();
        assert_eq!(ts, 3_500_000);
        assert!((pos - 0.35).abs() < 1e-9);

        let next = point
            .get_next_date(1_500_000, ts, vlc_tick_from_sec(1))
            .unwrap();
        // Next 1s boundary after 3.5s is 4.0s (delta 0.5s media time = 0.25s system time at 2x).
        assert_eq!(next, 1_750_000);

        let paused = LibvlcMediaPlayerTimePoint {
            system_date_us: LibvlcTime::MAX,
            ..point
        };
        let (pts, ppos) = paused.interpolate(5_000_000).unwrap();
        assert_eq!(pts, 2_500_000);
        assert!((ppos - 0.25).abs() < 1e-9);
    }

    #[test]
    fn track_selection_crop_and_spu_scale() {
        let inst = LibvlcInstance::default();
        let mut media = LibvlcMedia::new("file:///tmp/movie.mkv");
        media.tracks.push(LibvlcMediaTrack {
            codec: VlcFourcc::from_bytes(*b"h264"),
            original_fourcc: VlcFourcc::from_bytes(*b"avc1"),
            track_type: LibvlcTrackType::Video,
            profile: 100,
            level: 41,
            detail: LibvlcMediaTrackDetail::Video(LibvlcVideoTrack {
                height: 1080,
                width: 1920,
                ..Default::default()
            }),
            bitrate: 8_000_000,
            language: None,
            description: None,
            id: "video/0".into(),
            id_stable: true,
            name: "Video 1".into(),
            selected: false,
        });
        media.tracks.push(LibvlcMediaTrack {
            codec: VlcFourcc::from_bytes(*b"subt"),
            original_fourcc: VlcFourcc::from_bytes(*b"tx3g"),
            track_type: LibvlcTrackType::Text,
            profile: 0,
            level: 0,
            detail: LibvlcMediaTrackDetail::Subtitle(LibvlcSubtitleTrack {
                encoding: "UTF-8".into(),
            }),
            bitrate: 0,
            language: Some("eng".into()),
            description: None,
            id: "spu/0".into(),
            id_stable: true,
            name: "English".into(),
            selected: false,
        });

        let mp = LibvlcMediaPlayer::new_from_media(&inst, media, None);
        mp.select_tracks_by_ids(LibvlcTrackType::Video, Some("video/0"));
        assert_eq!(
            mp.get_selected_track(LibvlcTrackType::Video)
                .map(|t| t.id),
            Some("video/0".into())
        );
        assert_eq!(mp.video_get_size(0).unwrap(), (1920, 1080));

        mp.video_set_crop_ratio(16, 9);
        assert_eq!(
            mp.video_get_crop(),
            LibvlcCropMode::Ratio { num: 16, den: 9 }
        );
        mp.video_set_crop_border(10, 10, 0, 0);
        assert_eq!(
            mp.video_get_crop(),
            LibvlcCropMode::Border {
                left: 10,
                right: 10,
                top: 0,
                bottom: 0
            }
        );

        mp.video_set_spu_text_scale(10.0);
        assert_eq!(mp.video_get_spu_text_scale(), 5.0);
        mp.video_set_spu_text_scale(0.01);
        assert_eq!(mp.video_get_spu_text_scale(), 0.1);
    }

    #[test]
    fn title_and_chapter_selection() {
        struct TitleCallbacks {
            titles_selected: Mutex<Vec<(u32, String)>>,
            chapters_selected: Mutex<Vec<(u32, u32, String)>>,
        }

        impl LibvlcMediaPlayerCallbacks for TitleCallbacks {
            fn on_title_selection_changed(&self, title: &LibvlcTitleDescription, idx: u32) {
                self.titles_selected
                    .lock()
                    .unwrap()
                    .push((idx, title.name.clone()));
            }
            fn on_chapter_selection_changed(
                &self,
                _title: &LibvlcTitleDescription,
                title_idx: u32,
                chapter: &LibvlcChapterDescription,
                chapter_idx: u32,
            ) {
                self.chapters_selected
                    .lock()
                    .unwrap()
                    .push((title_idx, chapter_idx, chapter.name.clone()));
            }
        }

        let inst = LibvlcInstance::default();
        let cbs = Arc::new(TitleCallbacks {
            titles_selected: Mutex::new(Vec::new()),
            chapters_selected: Mutex::new(Vec::new()),
        });
        let mut media = LibvlcMedia::new("file:///tmp/dvd.iso");
        media.titles = vec![
            LibvlcTitleDescription {
                duration_us: vlc_tick_from_sec(3600),
                name: "Main Feature".into(),
                flags: 0,
            },
            LibvlcTitleDescription {
                duration_us: vlc_tick_from_sec(60),
                name: "Menu".into(),
                flags: LIBVLC_TITLE_MENU,
            },
        ];
        media.chapters = vec![
            vec![
                LibvlcChapterDescription {
                    time_offset_us: 0,
                    duration_us: vlc_tick_from_sec(600),
                    name: "Intro".into(),
                },
                LibvlcChapterDescription {
                    time_offset_us: vlc_tick_from_sec(600),
                    duration_us: vlc_tick_from_sec(3000),
                    name: "Act 1".into(),
                },
            ],
            Vec::new(),
        ];

        let mp = LibvlcMediaPlayer::new_from_media(&inst, media, Some(cbs.clone()));
        assert_eq!(mp.get_title_count(), 2);
        assert_eq!(mp.get_title(), 0);
        assert_eq!(mp.get_chapter(), 0);
        assert_eq!(mp.get_chapter_count(), 2);

        mp.next_chapter();
        assert_eq!(mp.get_chapter(), 1);
        assert_eq!(mp.get_time(), vlc_tick_from_sec(600));

        mp.previous_chapter();
        assert_eq!(mp.get_chapter(), 0);
        assert_eq!(mp.get_time(), 0);

        mp.set_title(1);
        assert_eq!(mp.get_title(), 1);
        assert_eq!(mp.get_chapter(), -1);
        assert_eq!(mp.get_chapter_count(), 0);

        // Out-of-bounds title selection is ignored.
        mp.set_title(99);
        assert_eq!(mp.get_title(), 1);

        mp.set_title(0);
        assert_eq!(mp.get_title(), 0);
        assert_eq!(mp.get_chapter(), 0);

        assert_eq!(
            *cbs.titles_selected.lock().unwrap(),
            vec![(1, "Menu".into()), (0, "Main Feature".into())]
        );
        assert_eq!(
            *cbs.chapters_selected.lock().unwrap(),
            vec![(0, 1, "Act 1".into()), (0, 0, "Intro".into())]
        );
    }
}
