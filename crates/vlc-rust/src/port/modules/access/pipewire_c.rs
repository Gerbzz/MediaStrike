//! Pure-Rust port of `videolan/vlc` `modules/access/pipewire.c`.
//!
//! Upstream source: `modules/access/pipewire.c` (~650 LOC)
//! Copyright (C) 2024 VLC authors and VideoLAN
//! Authors: Ayush Dey <deyayush6@gmail.com>, Thomas Guillem <tguillem@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later, matching upstream `videolan/vlc`.

use std::collections::HashMap;

use crate::prelude::*;

/// Help text shown for the PipeWire access module (`HELP_TEXT`).
pub const HELP_TEXT: &str = "Pass pipewire:// to open the default PipeWire source, \
     or pipewire://SOURCE to open a specific source named SOURCE.";

/// Module metadata constants mirroring `vlc_module_begin () ... vlc_module_end ()`.
pub const MODULE_SHORTNAME: &str = "PipeWire";
pub const MODULE_DESCRIPTION: &str = "PipeWire input";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTCUTS: [&str; 2] = ["pipewire", "pw"];

/// Maximum number of audio channels in VLC's `aout` channel table (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 9;

/// Maximum number of channel positions in `spa_audio_info_raw` (`SPA_AUDIO_MAX_CHANNELS`).
pub const SPA_AUDIO_MAX_CHANNELS: usize = 64;

/// VLC frame discontinuity flag (`VLC_FRAME_FLAG_DISCONTINUITY`).
pub const VLC_FRAME_FLAG_DISCONTINUITY: u32 = 0x0001;

/// PipeWire interface and property keys used during registry discovery and stream setup.
pub const PW_TYPE_INTERFACE_NODE: &str = "PipeWire:Interface:Node";
pub const PW_KEY_NODE_NAME: &str = "node.name";
pub const PW_KEY_MEDIA_CLASS: &str = "media.class";
pub const PW_KEY_MEDIA_TYPE: &str = "media.type";
pub const PW_KEY_MEDIA_CATEGORY: &str = "media.category";
pub const PW_KEY_MEDIA_ROLE: &str = "media.role";
pub const PW_KEY_TARGET_OBJECT: &str = "target.object";
pub const PW_ID_ANY: u32 = u32::MAX;

/// Canonical VLC audio channel bitmasks (`vlc_aout.h`).
pub const AOUT_CHAN_CENTER: u32 = 0x0001;
pub const AOUT_CHAN_LEFT: u32 = 0x0002;
pub const AOUT_CHAN_RIGHT: u32 = 0x0004;
pub const AOUT_CHAN_REARCENTER: u32 = 0x0010;
pub const AOUT_CHAN_REARLEFT: u32 = 0x0020;
pub const AOUT_CHAN_REARRIGHT: u32 = 0x0040;
pub const AOUT_CHAN_MIDDLELEFT: u32 = 0x0100;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = 0x0200;
pub const AOUT_CHAN_LFE: u32 = 0x1000;
pub const AOUT_CHAN_FRONT_LEFT_CENTER: u32 = 0x2000;
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: u32 = 0x4000;
pub const AOUT_CHAN_TOP_CENTER: u32 = 0x8000;
pub const AOUT_CHAN_TOP_FRONT_LEFT: u32 = 0x1_0000;
pub const AOUT_CHAN_TOP_FRONT_CENTER: u32 = 0x2_0000;
pub const AOUT_CHAN_TOP_FRONT_RIGHT: u32 = 0x4_0000;

/// Canonical VLC audio channel ordering used by `aout_CheckChannelReorder`.
pub const VLC_CHAN_ORDER: [u32; 15] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    AOUT_CHAN_FRONT_LEFT_CENTER,
    AOUT_CHAN_FRONT_RIGHT_CENTER,
    AOUT_CHAN_TOP_CENTER,
    AOUT_CHAN_TOP_FRONT_LEFT,
    AOUT_CHAN_TOP_FRONT_CENTER,
    AOUT_CHAN_TOP_FRONT_RIGHT,
];

/// VLC audio/video fourcc codec constants (`vlc_fourcc.h`).
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_ALAW: VlcFourcc = VlcFourcc::from_bytes(*b"alaw");
pub const VLC_CODEC_MULAW: VlcFourcc = VlcFourcc::from_bytes(*b"mlaw");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
pub const VLC_CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const VLC_CODEC_S24B: VlcFourcc = VlcFourcc::from_bytes(*b"s24b");
pub const VLC_CODEC_S24L32: VlcFourcc = VlcFourcc::from_bytes(*b"s244");
pub const VLC_CODEC_S24B32: VlcFourcc = VlcFourcc::from_bytes(*b"S244");

pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_RGBX: VlcFourcc = VlcFourcc::from_bytes(*b"RGBX");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");

/// Host-endian S16 fourcc matching `SPA_AUDIO_FORMAT_S16`.
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;

/// PipeWire SPA audio sample formats (`enum spa_audio_format`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum SpaAudioFormat {
    #[default]
    Unknown = 0,
    U8 = 1,
    Alaw = 2,
    Ulaw = 3,
    S16Le = 4,
    S16Be = 5,
    F32Le = 6,
    F32Be = 7,
    S32Le = 8,
    S32Be = 9,
    S24Le = 10,
    S24Be = 11,
    S24_32Le = 12,
    S24_32Be = 13,
}

impl SpaAudioFormat {
    /// Host-endian 16-bit signed integer format (`SPA_AUDIO_FORMAT_S16`).
    #[cfg(target_endian = "little")]
    pub const S16: Self = Self::S16Le;
    /// Host-endian 16-bit signed integer format (`SPA_AUDIO_FORMAT_S16`).
    #[cfg(target_endian = "big")]
    pub const S16: Self = Self::S16Be;

    /// Converts a PipeWire audio sample format to its VLC fourcc (`spa_audio_format_to_fourcc`).
    pub const fn to_fourcc(self) -> VlcFourcc {
        spa_audio_format_to_fourcc(self)
    }
}

/// PipeWire audio sample (PCM) format to VLC codec (`spa_audio_format_to_fourcc`).
pub const fn spa_audio_format_to_fourcc(spa_format: SpaAudioFormat) -> VlcFourcc {
    match spa_format {
        SpaAudioFormat::U8 => VLC_CODEC_U8,
        SpaAudioFormat::Alaw => VLC_CODEC_ALAW,
        SpaAudioFormat::Ulaw => VLC_CODEC_MULAW,
        SpaAudioFormat::S16Le => VLC_CODEC_S16L,
        SpaAudioFormat::S16Be => VLC_CODEC_S16B,
        SpaAudioFormat::F32Le => VLC_CODEC_F32L,
        SpaAudioFormat::F32Be => VLC_CODEC_F32B,
        SpaAudioFormat::S32Le => VLC_CODEC_S32L,
        SpaAudioFormat::S32Be => VLC_CODEC_S32B,
        SpaAudioFormat::S24Le => VLC_CODEC_S24L,
        SpaAudioFormat::S24Be => VLC_CODEC_S24B,
        SpaAudioFormat::S24_32Le => VLC_CODEC_S24L32,
        SpaAudioFormat::S24_32Be => VLC_CODEC_S24B32,
        SpaAudioFormat::Unknown => VlcFourcc(0),
    }
}

/// Returns bits per sample for known VLC audio codecs (`aout_BitsPerSample`).
pub const fn bits_per_sample_for_fourcc(codec: VlcFourcc) -> u16 {
    if codec.0 == VLC_CODEC_U8.0 || codec.0 == VLC_CODEC_ALAW.0 || codec.0 == VLC_CODEC_MULAW.0 {
        8
    } else if codec.0 == VLC_CODEC_S16L.0 || codec.0 == VLC_CODEC_S16B.0 {
        16
    } else if codec.0 == VLC_CODEC_S24L.0 || codec.0 == VLC_CODEC_S24B.0 {
        24
    } else if codec.0 == VLC_CODEC_F32L.0
        || codec.0 == VLC_CODEC_F32B.0
        || codec.0 == VLC_CODEC_S32L.0
        || codec.0 == VLC_CODEC_S32B.0
        || codec.0 == VLC_CODEC_S24L32.0
        || codec.0 == VLC_CODEC_S24B32.0
    {
        32
    } else {
        0
    }
}

/// PipeWire SPA video formats (`enum spa_video_format`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum SpaVideoFormat {
    #[default]
    Unknown = 0,
    Yuy2 = 1,
    Rgb = 2,
    Rgba = 3,
    Rgbx = 4,
    Bgrx = 5,
}

impl SpaVideoFormat {
    /// Converts a PipeWire video format to its VLC fourcc (`spa_video_format_to_fourcc`).
    pub const fn to_fourcc(self) -> VlcFourcc {
        spa_video_format_to_fourcc(self)
    }
}

/// PipeWire video sample format to VLC codec (`spa_video_format_to_fourcc`).
pub const fn spa_video_format_to_fourcc(spa_format: SpaVideoFormat) -> VlcFourcc {
    match spa_format {
        SpaVideoFormat::Yuy2 => VLC_CODEC_YUYV,
        SpaVideoFormat::Rgb => VLC_CODEC_RGB24,
        SpaVideoFormat::Rgba => VLC_CODEC_RGBA,
        SpaVideoFormat::Rgbx => VLC_CODEC_RGBX,
        SpaVideoFormat::Bgrx => VLC_CODEC_BGRX,
        SpaVideoFormat::Unknown => VlcFourcc(0),
    }
}

/// PipeWire SPA audio channel positions (`enum spa_audio_channel`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum SpaAudioChannel {
    Unknown = 0,
    Mono = 1,
    Fl = 2,
    Fr = 3,
    Fc = 4,
    Lfe = 5,
    Sl = 6,
    Sr = 7,
    Flc = 8,
    Frc = 9,
    Rc = 10,
    Rl = 11,
    Rr = 12,
    Tc = 13,
    Tfl = 14,
    Tfc = 15,
    Tfr = 16,
}

/// Maps a PipeWire channel index (`SPA_AUDIO_CHANNEL_*`) to a VLC `AOUT_CHAN_*` mask.
pub const fn spa_channel_to_vlc_mask(pos: u32) -> u32 {
    match pos {
        1 => AOUT_CHAN_CENTER,            // SPA_AUDIO_CHANNEL_MONO
        2 => AOUT_CHAN_LEFT,              // SPA_AUDIO_CHANNEL_FL
        3 => AOUT_CHAN_RIGHT,             // SPA_AUDIO_CHANNEL_FR
        4 => AOUT_CHAN_CENTER,            // SPA_AUDIO_CHANNEL_FC
        5 => AOUT_CHAN_LFE,               // SPA_AUDIO_CHANNEL_LFE
        6 => AOUT_CHAN_MIDDLELEFT,        // SPA_AUDIO_CHANNEL_SL
        7 => AOUT_CHAN_MIDDLERIGHT,       // SPA_AUDIO_CHANNEL_SR
        8 => AOUT_CHAN_FRONT_LEFT_CENTER, // SPA_AUDIO_CHANNEL_FLC
        9 => AOUT_CHAN_FRONT_RIGHT_CENTER,// SPA_AUDIO_CHANNEL_FRC
        10 => AOUT_CHAN_REARCENTER,       // SPA_AUDIO_CHANNEL_RC
        11 => AOUT_CHAN_REARLEFT,         // SPA_AUDIO_CHANNEL_RL
        12 => AOUT_CHAN_REARRIGHT,        // SPA_AUDIO_CHANNEL_RR
        13 => AOUT_CHAN_TOP_CENTER,       // SPA_AUDIO_CHANNEL_TC
        14 => AOUT_CHAN_TOP_FRONT_LEFT,   // SPA_AUDIO_CHANNEL_TFL
        15 => AOUT_CHAN_TOP_FRONT_CENTER, // SPA_AUDIO_CHANNEL_TFC
        16 => AOUT_CHAN_TOP_FRONT_RIGHT,  // SPA_AUDIO_CHANNEL_TFR
        _ => 0,
    }
}

/// SPA media type (`enum spa_media_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SpaMediaType {
    #[default]
    Unknown,
    Audio,
    Video,
}

/// SPA media subtype (`enum spa_media_subtype`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SpaMediaSubtype {
    #[default]
    Unknown,
    Raw,
}

/// SPA rectangle (`struct spa_rectangle`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SpaRectangle {
    pub width: u32,
    pub height: u32,
}

/// Raw SPA audio stream description (`struct spa_audio_info_raw`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SpaAudioInfoRaw {
    pub format: SpaAudioFormat,
    pub flags: u32,
    pub rate: u32,
    pub channels: u32,
    pub position: [u32; SPA_AUDIO_MAX_CHANNELS],
}

impl Default for SpaAudioInfoRaw {
    fn default() -> Self {
        let mut position = [0u32; SPA_AUDIO_MAX_CHANNELS];
        position[0] = SpaAudioChannel::Fl as u32;
        position[1] = SpaAudioChannel::Fr as u32;
        Self {
            format: SpaAudioFormat::S16,
            flags: 0,
            rate: 48_000,
            channels: 2,
            position,
        }
    }
}

/// SPA audio format info (`struct spa_audio_info`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SpaAudioInfo {
    pub media_type: SpaMediaType,
    pub media_subtype: SpaMediaSubtype,
    pub raw: SpaAudioInfoRaw,
}

/// Raw SPA video stream description (`struct spa_video_info_raw`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SpaVideoInfoRaw {
    pub format: SpaVideoFormat,
    pub size: SpaRectangle,
    pub framerate: VlcRational,
    pub pixel_aspect_ratio: VlcRational,
}

impl Default for SpaVideoInfoRaw {
    fn default() -> Self {
        Self {
            format: SpaVideoFormat::Rgb,
            size: SpaRectangle {
                width: 320,
                height: 240,
            },
            framerate: VlcRational::new(25, 1),
            pixel_aspect_ratio: VlcRational::new(1, 1),
        }
    }
}

/// SPA video format info (`struct spa_video_info`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SpaVideoInfo {
    pub media_type: SpaMediaType,
    pub media_subtype: SpaMediaSubtype,
    pub raw: SpaVideoInfoRaw,
}

/// SPA parameter identifiers (`enum spa_param_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SpaParamId {
    EnumFormat,
    Format,
    Other(u32),
}

/// Parsed SPA Pod parameter payload (`const struct spa_pod *param`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SpaParam {
    Audio(SpaAudioInfo),
    Video(SpaVideoInfo),
    Invalid,
}

/// VLC audio elementary stream format (`audio_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u16,
    pub physical_channels: u32,
    pub bitspersample: u16,
    pub blockalign: u16,
}

impl AudioFormat {
    /// Mirrors `aout_FormatPrepare`: derives `channels` and `bitspersample` from
    /// `physical_channels` and `format`.
    pub fn prepare(&mut self) {
        self.channels = self.physical_channels.count_ones() as u16;
        self.bitspersample = bits_per_sample_for_fourcc(self.format);
    }
}

/// VLC video elementary stream format (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub sar_num: u32,
    pub sar_den: u32,
}

impl VideoFormat {
    /// Mirrors `video_format_Setup`.
    #[allow(clippy::too_many_arguments)]
    pub fn setup(
        &mut self,
        chroma: VlcFourcc,
        width: u32,
        height: u32,
        visible_width: u32,
        visible_height: u32,
        sar_num: u32,
        sar_den: u32,
    ) {
        self.chroma = chroma;
        self.width = width;
        self.height = height;
        self.visible_width = visible_width;
        self.visible_height = visible_height;
        self.sar_num = sar_num;
        self.sar_den = if sar_den == 0 { 1 } else { sar_den };
    }
}

/// VLC elementary stream descriptor (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub bitrate: u32,
    pub audio: AudioFormat,
    pub video: VideoFormat,
}

impl EsFormat {
    /// Mirrors `es_format_Init`.
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            bitrate: 0,
            audio: AudioFormat::default(),
            video: VideoFormat::default(),
        }
    }
}

/// PipeWire stream connection state (`enum pw_stream_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PwStreamState {
    Error,
    Unconnected,
    Connecting,
    Paused,
    Streaming,
}

impl PwStreamState {
    /// Mirrors `pw_stream_state_as_string`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Unconnected => "unconnected",
            Self::Connecting => "connecting",
            Self::Paused => "paused",
            Self::Streaming => "streaming",
        }
    }
}

/// PipeWire stream creation flags (`enum pw_stream_flags`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PwStreamFlags(pub u32);

impl PwStreamFlags {
    pub const NONE: Self = Self(0);
    pub const AUTOCONNECT: Self = Self(1 << 0);
    pub const MAP_BUFFERS: Self = Self(1 << 2);

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// PipeWire timing structure (`struct pw_time`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PwTime {
    pub now_ns: i64,
    pub rate_num: i32,
    pub rate_denom: u32,
    pub ticks: u64,
    pub delay: i64,
    pub queued: u64,
}

/// SPA buffer chunk descriptor (`struct spa_chunk`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SpaChunk {
    pub offset: usize,
    pub size: usize,
    pub stride: i32,
    pub flags: i32,
}

/// PipeWire dequeued buffer (`struct pw_buffer`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PwBuffer {
    pub data: Vec<u8>,
    pub chunk: SpaChunk,
}

/// Opaque elementary stream identifier (`es_out_id_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EsId(pub usize);

/// Elementary stream output sink abstraction matching VLC's `es_out_t`.
pub trait EsOut {
    fn add(&mut self, fmt: &EsFormat) -> Option<EsId>;
    fn set_pcr(&mut self, pcr: VlcTick);
    fn send(&mut self, es: EsId, frame: VlcFrame);
}

/// Demux control queries handled in `Control()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxQuery {
    GetTime,
    GetPtsDelay,
    HasUnsupportedMeta,
    CanRecord,
    CanPause,
    CanControlPace,
    CanControlRate,
    CanSeek,
}

/// Response from `Control()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxControlResult {
    Tick(VlcTick),
    Bool(bool),
}

/// PipeWire stream timing/state/buffer interface decoupling the core demux logic from FFI.
pub trait PipewireStreamOps {
    fn get_nsec(&self) -> i64;
    fn get_time_n(&self) -> Option<PwTime>;
    fn dequeue_buffer(&mut self) -> Option<PwBuffer>;
    fn queue_buffer(&mut self, buf: PwBuffer);
    fn state(&self) -> PwStreamState;
    fn flush(&mut self, drain: bool);
    fn disconnect(&mut self);
}

/// Converts nanoseconds to `VlcTick` (`VLC_TICK_FROM_NS`).
pub const fn vlc_tick_from_ns(ns: i64) -> VlcTick {
    ns / 1_000
}

/// Converts a rational fraction `(num / denom)` seconds to `VlcTick` (`vlc_tick_from_frac`).
pub fn vlc_tick_from_frac(num: i64, denom: i64) -> VlcTick {
    if denom == 0 {
        return VLC_TICK_INVALID;
    }
    ((num as i128 * CLOCK_FREQ as i128) / denom as i128) as VlcTick
}

/// Converts sample count and sample rate to `VlcTick` (`vlc_tick_from_samples`).
pub fn vlc_tick_from_samples(samples: u32, rate: u32) -> VlcTick {
    if rate == 0 {
        return VLC_TICK_INVALID;
    }
    vlc_tick_from_frac(samples as i64, rate as i64)
}

/// Parses a `pipewire://SOURCE` or `pw://SOURCE` MRL into its target source name.
pub fn parse_pipewire_mrl(mrl: &str) -> VlcResult<&str> {
    if let Some(rest) = mrl.strip_prefix("pipewire://") {
        Ok(rest)
    } else if let Some(rest) = mrl.strip_prefix("pw://") {
        Ok(rest)
    } else if !mrl.contains("://") {
        Ok(mrl)
    } else {
        Err(VlcError::InvalidArg(format!(
            "unsupported MRL scheme for PipeWire access: {mrl}"
        )))
    }
}

/// Computes the channel reordering table (`aout_CheckChannelReorder`).
///
/// `chans_in` lists each input channel's `AOUT_CHAN_*` mask in input order;
/// `chans_out_mask` is the target physical channel bitmask ordered by `VLC_CHAN_ORDER`.
/// Returns the number of channels when reordering is required, or `0` if the input
/// already matches VLC's canonical channel order.
pub fn aout_check_channel_reorder(
    chans_in: &[u32],
    chans_out_mask: u32,
    chans_table: &mut [u8; AOUT_CHAN_MAX],
) -> u8 {
    chans_table.fill(0);

    let mut chans_out = [0u32; AOUT_CHAN_MAX];
    let mut out_count = 0usize;
    for &chan in &VLC_CHAN_ORDER {
        if (chans_out_mask & chan) != 0 && out_count < AOUT_CHAN_MAX {
            chans_out[out_count] = chan;
            out_count += 1;
        }
    }

    let in_count = chans_in.iter().take(AOUT_CHAN_MAX).filter(|&&c| c != 0).count();
    if in_count == 0 || in_count != out_count {
        return 0;
    }

    let mut needs_reorder = false;
    for (i, &in_chan) in chans_in.iter().take(in_count).enumerate() {
        let Some(dst_idx) = chans_out[..out_count].iter().position(|&c| c == in_chan) else {
            return 0;
        };
        chans_table[i] = dst_idx as u8;
        if dst_idx != i {
            needs_reorder = true;
        }
    }

    if needs_reorder {
        in_count as u8
    } else {
        0
    }
}

/// Reorders interleaved audio samples in place (`aout_ChannelReorder`).
pub fn aout_channel_reorder(
    data: &mut [u8],
    channels: u8,
    chans_table: &[u8; AOUT_CHAN_MAX],
    fourcc: VlcFourcc,
) {
    let ch_count = channels as usize;
    if ch_count <= 1 || ch_count > AOUT_CHAN_MAX {
        return;
    }
    let sample_bytes = (bits_per_sample_for_fourcc(fourcc) / 8) as usize;
    if sample_bytes == 0 {
        return;
    }
    let frame_bytes = sample_bytes * ch_count;
    if frame_bytes == 0 {
        return;
    }

    let mut scratch = [0u8; AOUT_CHAN_MAX * 4];
    for frame in data.chunks_exact_mut(frame_bytes) {
        scratch[..frame_bytes].copy_from_slice(frame);
        for src_ch in 0..ch_count {
            let dst_ch = chans_table[src_ch] as usize;
            if dst_ch < ch_count {
                let src_off = src_ch * sample_bytes;
                let dst_off = dst_ch * sample_bytes;
                frame[dst_off..dst_off + sample_bytes]
                    .copy_from_slice(&scratch[src_off..src_off + sample_bytes]);
            }
        }
    }
}

/// Builds the default raw audio format requested on `Open()` (`rawaudiofmt`).
pub fn default_audio_format_raw() -> SpaAudioInfoRaw {
    SpaAudioInfoRaw::default()
}

/// Builds PipeWire stream properties (`pw_properties_new` + `PW_KEY_TARGET_OBJECT`).
pub fn build_stream_properties(
    media_type: EsCategory,
    target_location: &str,
) -> (HashMap<&'static str, String>, &'static str) {
    let mut props = HashMap::new();
    let stream_name = match media_type {
        EsCategory::Video => {
            props.insert(PW_KEY_MEDIA_TYPE, "Video".to_string());
            props.insert(PW_KEY_MEDIA_CATEGORY, "Capture".to_string());
            props.insert(PW_KEY_MEDIA_ROLE, "Camera".to_string());
            "video stream"
        }
        _ => {
            props.insert(PW_KEY_MEDIA_TYPE, "Audio".to_string());
            props.insert(PW_KEY_MEDIA_CATEGORY, "Capture".to_string());
            props.insert(PW_KEY_MEDIA_ROLE, "Raw".to_string());
            "audio stream"
        }
    };
    props.insert(PW_KEY_TARGET_OBJECT, target_location.to_string());
    (props, stream_name)
}

/// Demuxer state mirroring `struct demux_sys_t` + `struct vlc_pw_stream`.
#[derive(Debug, Clone)]
pub struct PipewireDemux {
    pub location: String,
    pub es: Option<EsId>,
    pub es_out_added: bool,
    pub framesize: u32,
    pub caching: VlcTick,
    pub interval: VlcTick,
    pub discontinuity: bool,
    pub media_type: EsCategory,
    pub chans_table: [u8; AOUT_CHAN_MAX],
    pub chans_to_reorder: u8,
    pub format: VlcFourcc,
    pub audio_format: SpaAudioInfo,
    pub video_format: SpaVideoInfo,
    pub stream_state: PwStreamState,
    pub last_error: Option<String>,
    pub logs: Vec<String>,
}

impl PipewireDemux {
    /// Creates a new `PipewireDemux` state (`Open()` initialization).
    pub fn new(location: impl Into<String>, live_caching_ms: i64) -> VlcResult<Self> {
        let loc_raw = location.into();
        let target = parse_pipewire_mrl(&loc_raw)?.to_string();
        Ok(Self {
            location: target,
            es: None,
            es_out_added: false,
            framesize: 0,
            caching: vlc_tick_from_ms(live_caching_ms),
            interval: 0,
            discontinuity: false,
            media_type: EsCategory::Audio,
            chans_table: [0; AOUT_CHAN_MAX],
            chans_to_reorder: 0,
            format: VlcFourcc(0),
            audio_format: SpaAudioInfo::default(),
            video_format: SpaVideoInfo::default(),
            stream_state: PwStreamState::Unconnected,
            last_error: None,
            logs: Vec::new(),
        })
    }

    /// Global registry callback (`registry_global`).
    ///
    /// Detects whether the PipeWire node matching `self.location` is a video source,
    /// upgrading `media_type` to `EsCategory::Video`.
    pub fn registry_global(
        &mut self,
        node_type: &str,
        props: &HashMap<String, String>,
    ) {
        if node_type != PW_TYPE_INTERFACE_NODE {
            return;
        }
        let Some(name) = props.get(PW_KEY_NODE_NAME) else {
            return;
        };
        let Some(media_class) = props.get(PW_KEY_MEDIA_CLASS) else {
            return;
        };
        if !media_class.contains("Source") {
            return;
        }
        if name == &self.location && media_class.contains("Video") {
            self.media_type = EsCategory::Video;
        }
    }

    /// Initializes the `EsFormat` for an audio stream (`initialize_audio_format`).
    pub fn initialize_audio_format(&mut self, fourcc: VlcFourcc) -> VlcResult<EsFormat> {
        let mut fmt = EsFormat::init(EsCategory::Audio, fourcc);
        let channels = self.audio_format.raw.channels;
        if channels == 0 {
            let msg = "source should have at least one channel".to_string();
            self.last_error = Some(msg.clone());
            return Err(VlcError::InvalidArg(msg));
        }

        let mut chans_in = [0u32; AOUT_CHAN_MAX + 1];
        let limit = (channels as usize).min(AOUT_CHAN_MAX);
        for i in 0..limit {
            let pos = self.audio_format.raw.position[i];
            let vlc_chan = spa_channel_to_vlc_mask(pos);
            if vlc_chan == 0 {
                let msg = format!("unsupported channel {i} position {pos}");
                self.last_error = Some(msg.clone());
                return Err(VlcError::Unsupported(msg));
            }
            chans_in[i] = vlc_chan;
            fmt.audio.physical_channels |= vlc_chan;
        }

        self.chans_to_reorder = aout_check_channel_reorder(
            &chans_in[..limit],
            fmt.audio.physical_channels,
            &mut self.chans_table,
        );
        self.format = fourcc;
        fmt.audio.format = fourcc;
        fmt.audio.prepare();
        fmt.audio.rate = self.audio_format.raw.rate;
        fmt.audio.blockalign = (fmt.audio.bitspersample * fmt.audio.channels) / 8;
        fmt.bitrate = u32::from(fmt.audio.bitspersample)
            .saturating_mul(u32::from(fmt.audio.channels))
            .saturating_mul(fmt.audio.rate);
        self.framesize = u32::from(fmt.audio.blockalign);
        Ok(fmt)
    }

    /// Initializes the `EsFormat` for a video stream (`initialize_video_format`).
    pub fn initialize_video_format(&mut self, fourcc: VlcFourcc) -> EsFormat {
        let mut fmt = EsFormat::init(EsCategory::Video, fourcc);
        let raw = &self.video_format.raw;
        fmt.video.frame_rate = raw.framerate.num;
        fmt.video.frame_rate_base = raw.framerate.den;
        fmt.video.setup(
            fourcc,
            raw.size.width,
            raw.size.height,
            raw.size.width,
            raw.size.height,
            raw.pixel_aspect_ratio.num,
            raw.pixel_aspect_ratio.den,
        );
        self.interval = vlc_tick_from_samples(fmt.video.frame_rate, fmt.video.frame_rate_base);
        fmt
    }

    /// Parameter change callback (`on_stream_param_changed`).
    pub fn on_stream_param_changed<E: EsOut>(
        &mut self,
        id: SpaParamId,
        param: Option<&SpaParam>,
        es_out: &mut E,
    ) {
        if self.es_out_added {
            return;
        }
        let Some(param) = param else {
            return;
        };
        if id != SpaParamId::Format {
            return;
        }

        let fmt = match (self.media_type, param) {
            (EsCategory::Audio, SpaParam::Audio(info)) => {
                if info.media_type != SpaMediaType::Audio
                    || info.media_subtype != SpaMediaSubtype::Raw
                {
                    return;
                }
                self.audio_format = info.clone();
                let fourcc = spa_audio_format_to_fourcc(info.raw.format);
                if fourcc.0 == 0 {
                    let msg = format!(
                        "unsupported PipeWire sample format {:?}",
                        info.raw.format
                    );
                    self.last_error = Some(msg);
                    return;
                }
                match self.initialize_audio_format(fourcc) {
                    Ok(fmt) => fmt,
                    Err(_) => return,
                }
            }
            (EsCategory::Video, SpaParam::Video(info)) => {
                if info.media_type != SpaMediaType::Video
                    || info.media_subtype != SpaMediaSubtype::Raw
                {
                    return;
                }
                self.video_format = info.clone();
                let fourcc = spa_video_format_to_fourcc(info.raw.format);
                if fourcc.0 == 0 {
                    let msg = format!(
                        "unsupported PipeWire sample format {:?}",
                        info.raw.format
                    );
                    self.last_error = Some(msg);
                    return;
                }
                self.initialize_video_format(fourcc)
            }
            _ => return,
        };

        self.es = es_out.add(&fmt);
        self.es_out_added = true;
    }

    /// Stream state callback (`stream_state_changed`).
    ///
    /// Returns `true` if callers waiting on state transitions should be signaled (`old != state`).
    pub fn stream_state_changed(
        &mut self,
        old: PwStreamState,
        state: PwStreamState,
        err: Option<&str>,
    ) -> bool {
        self.stream_state = state;
        if state == PwStreamState::Error {
            let msg = format!("stream error: {}", err.unwrap_or("unknown"));
            self.last_error = Some(msg.clone());
            self.logs.push(msg);
        } else {
            self.logs.push(format!("stream {}", state.as_str()));
        }
        old != state
    }

    /// Validates whether a stream state after connect is usable (`Open()` switch on state).
    pub fn validate_connected_state(state: PwStreamState) -> VlcResult<()> {
        match state {
            PwStreamState::Paused | PwStreamState::Streaming => Ok(()),
            _ => Err(VlcError::Generic(format!(
                "PipeWire stream entered invalid startup state: {}",
                state.as_str()
            ))),
        }
    }

    /// Retrieves latest stream timing and computes capture PTS (`stream_update_latency`).
    pub fn stream_update_latency<S: PipewireStreamOps>(
        stream: &S,
    ) -> (VlcTick, VlcTick) {
        let now = vlc_tick_from_ns(stream.get_nsec());
        let Some(ts) = stream.get_time_n() else {
            return (now, VLC_TICK_INVALID);
        };
        if ts.rate_denom == 0 {
            return (now, VLC_TICK_INVALID);
        }
        let delay_tick = vlc_tick_from_frac(
            ts.delay.saturating_mul(i64::from(ts.rate_num)),
            i64::from(ts.rate_denom),
        );
        let pts = vlc_tick_from_ns(ts.now_ns).saturating_add(delay_tick);
        (now, pts)
    }

    /// Stream processing callback (`on_process`): consumes a buffer from `stream` and
    /// pushes a `VlcFrame` to `es_out`.
    pub fn on_process<S: PipewireStreamOps, E: EsOut>(
        &mut self,
        stream: &mut S,
        es_out: &mut E,
    ) {
        let (now, val) = Self::stream_update_latency(stream);
        let Some(buf) = stream.dequeue_buffer() else {
            return;
        };

        let pts = if val != VLC_TICK_INVALID { val } else { now };
        es_out.set_pcr(pts);

        if let Some(es_id) = self.es {
            let offset = buf.chunk.offset;
            let length = buf.chunk.size;
            let end = offset.saturating_add(length);

            if end <= buf.data.len() {
                let mut payload = buf.data[offset..end].to_vec();
                let mut nb_samples = 0u32;

                if self.media_type == EsCategory::Audio {
                    if self.framesize > 0 {
                        nb_samples = (length as u32) / self.framesize;
                    }
                    if self.chans_to_reorder != 0 {
                        aout_channel_reorder(
                            &mut payload,
                            self.chans_to_reorder,
                            &self.chans_table,
                            self.format,
                        );
                    }
                }

                let mut frame = VlcFrame::new(payload);
                frame.pts = pts;
                frame.dts = pts;
                frame.nb_samples = nb_samples;
                if self.discontinuity {
                    frame.flags |= VLC_FRAME_FLAG_DISCONTINUITY;
                    self.discontinuity = false;
                }
                es_out.send(es_id, frame);
            } else {
                self.discontinuity = true;
            }
        }

        stream.queue_buffer(buf);
    }

    /// Handles demux control queries (`Control()`).
    pub fn control<S: PipewireStreamOps>(
        &self,
        stream: &S,
        query: DemuxQuery,
    ) -> VlcResult<DemuxControlResult> {
        match query {
            DemuxQuery::GetTime => {
                let ts = stream
                    .get_time_n()
                    .ok_or_else(|| VlcError::Generic("stream time unavailable".to_string()))?;
                Ok(DemuxControlResult::Tick(vlc_tick_from_ns(ts.now_ns)))
            }
            DemuxQuery::GetPtsDelay => {
                let mut delay = self.caching;
                if self.media_type == EsCategory::Video && delay > self.interval {
                    delay = self.interval;
                }
                Ok(DemuxControlResult::Tick(delay))
            }
            DemuxQuery::HasUnsupportedMeta
            | DemuxQuery::CanRecord
            | DemuxQuery::CanPause
            | DemuxQuery::CanControlPace
            | DemuxQuery::CanControlRate
            | DemuxQuery::CanSeek => Ok(DemuxControlResult::Bool(false)),
        }
    }

    /// Disconnects and flushes the underlying PipeWire stream (`Close()` / `vlc_pw_stream_destroy`).
    pub fn close<S: PipewireStreamOps>(&mut self, stream: &mut S) {
        stream.flush(false);
        stream.disconnect();
        self.stream_state = PwStreamState::Unconnected;
        self.es = None;
        self.es_out_added = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[derive(Default)]
    struct MockEsOut {
        formats: Vec<EsFormat>,
        pcrs: Vec<VlcTick>,
        frames: Vec<(EsId, VlcFrame)>,
    }

    impl EsOut for MockEsOut {
        fn add(&mut self, fmt: &EsFormat) -> Option<EsId> {
            let id = EsId(self.formats.len() + 1);
            self.formats.push(fmt.clone());
            Some(id)
        }

        fn set_pcr(&mut self, pcr: VlcTick) {
            self.pcrs.push(pcr);
        }

        fn send(&mut self, es: EsId, frame: VlcFrame) {
            self.frames.push((es, frame));
        }
    }

    struct MockStream {
        nsec: i64,
        time: Option<PwTime>,
        buffers: VecDeque<PwBuffer>,
        recycled: Vec<PwBuffer>,
        state: PwStreamState,
        flushed: bool,
        disconnected: bool,
    }

    impl Default for MockStream {
        fn default() -> Self {
            Self {
                nsec: 0,
                time: None,
                buffers: VecDeque::new(),
                recycled: Vec::new(),
                state: PwStreamState::Streaming,
                flushed: false,
                disconnected: false,
            }
        }
    }

    impl PipewireStreamOps for MockStream {
        fn get_nsec(&self) -> i64 {
            self.nsec
        }

        fn get_time_n(&self) -> Option<PwTime> {
            self.time
        }

        fn dequeue_buffer(&mut self) -> Option<PwBuffer> {
            self.buffers.pop_front()
        }

        fn queue_buffer(&mut self, buf: PwBuffer) {
            self.recycled.push(buf);
        }

        fn state(&self) -> PwStreamState {
            self.state
        }

        fn flush(&mut self, _drain: bool) {
            self.flushed = true;
        }

        fn disconnect(&mut self) {
            self.disconnected = true;
        }
    }

    #[test]
    fn fourcc_and_channel_mappings_match_upstream() {
        assert_eq!(spa_audio_format_to_fourcc(SpaAudioFormat::S16Le), VLC_CODEC_S16L);
        assert_eq!(spa_audio_format_to_fourcc(SpaAudioFormat::F32Le), VLC_CODEC_F32L);
        assert_eq!(spa_audio_format_to_fourcc(SpaAudioFormat::Ulaw), VLC_CODEC_MULAW);
        assert_eq!(spa_audio_format_to_fourcc(SpaAudioFormat::Unknown), VlcFourcc(0));

        assert_eq!(spa_video_format_to_fourcc(SpaVideoFormat::Yuy2), VLC_CODEC_YUYV);
        assert_eq!(spa_video_format_to_fourcc(SpaVideoFormat::Rgb), VLC_CODEC_RGB24);
        assert_eq!(spa_video_format_to_fourcc(SpaVideoFormat::Bgrx), VLC_CODEC_BGRX);
        assert_eq!(spa_video_format_to_fourcc(SpaVideoFormat::Unknown), VlcFourcc(0));

        assert_eq!(spa_channel_to_vlc_mask(SpaAudioChannel::Fl as u32), AOUT_CHAN_LEFT);
        assert_eq!(spa_channel_to_vlc_mask(SpaAudioChannel::Fr as u32), AOUT_CHAN_RIGHT);
        assert_eq!(spa_channel_to_vlc_mask(SpaAudioChannel::Lfe as u32), AOUT_CHAN_LFE);
        assert_eq!(spa_channel_to_vlc_mask(0), 0);
        assert_eq!(parse_pipewire_mrl("pipewire://mic0").unwrap(), "mic0");
        assert_eq!(parse_pipewire_mrl("pipewire://").unwrap(), "");
    }

    #[test]
    fn audio_param_change_reorder_and_process_frame() {
        let mut demux = PipewireDemux::new("pipewire://alsa_input", 300).unwrap();
        let mut es_out = MockEsOut::default();

        // Provide FR before FL so channel reordering is required.
        let mut raw = SpaAudioInfoRaw {
            format: SpaAudioFormat::S16Le,
            flags: 0,
            rate: 48_000,
            channels: 2,
            position: [0; SPA_AUDIO_MAX_CHANNELS],
        };
        raw.position[0] = SpaAudioChannel::Fr as u32;
        raw.position[1] = SpaAudioChannel::Fl as u32;

        let param = SpaParam::Audio(SpaAudioInfo {
            media_type: SpaMediaType::Audio,
            media_subtype: SpaMediaSubtype::Raw,
            raw,
        });

        demux.on_stream_param_changed(SpaParamId::Format, Some(&param), &mut es_out);
        assert!(demux.es_out_added);
        assert_eq!(demux.framesize, 4);
        assert_eq!(demux.chans_to_reorder, 2);
        assert_eq!(es_out.formats.len(), 1);
        assert_eq!(es_out.formats[0].bitrate, 16 * 2 * 48_000);

        let mut stream = MockStream {
            nsec: 5_000_000,
            time: Some(PwTime {
                now_ns: 4_000_000,
                rate_num: 1,
                rate_denom: 48_000,
                ticks: 0,
                delay: 48, // 1 ms = 1000 ticks
                queued: 0,
            }),
            ..Default::default()
        };
        // 1 stereo S16LE sample: FR=[0x11, 0x22], FL=[0x33, 0x44]
        stream.buffers.push_back(PwBuffer {
            data: vec![0x00, 0x11, 0x22, 0x33, 0x44],
            chunk: SpaChunk {
                offset: 1,
                size: 4,
                stride: 4,
                flags: 0,
            },
        });

        demux.discontinuity = true;
        demux.on_process(&mut stream, &mut es_out);

        assert_eq!(es_out.pcrs, vec![5_000]);
        assert_eq!(es_out.frames.len(), 1);
        let (_, frame) = &es_out.frames[0];
        assert_eq!(frame.pts, 5_000);
        assert_eq!(frame.dts, 5_000);
        assert_eq!(frame.nb_samples, 1);
        assert_eq!(frame.flags & VLC_FRAME_FLAG_DISCONTINUITY, VLC_FRAME_FLAG_DISCONTINUITY);
        // Reordered to [FL, FR]
        assert_eq!(frame.data, vec![0x33, 0x44, 0x11, 0x22]);
        assert!(!demux.discontinuity);
        assert_eq!(stream.recycled.len(), 1);
    }

    #[test]
    fn registry_video_discovery_and_control_queries() {
        let mut demux = PipewireDemux::new("pipewire://cam0", 500).unwrap();
        let mut props = HashMap::new();
        props.insert(PW_KEY_NODE_NAME.to_string(), "cam0".to_string());
        props.insert(PW_KEY_MEDIA_CLASS.to_string(), "Video/Source".to_string());
        demux.registry_global(PW_TYPE_INTERFACE_NODE, &props);
        assert_eq!(demux.media_type, EsCategory::Video);

        let mut es_out = MockEsOut::default();
        let param = SpaParam::Video(SpaVideoInfo {
            media_type: SpaMediaType::Video,
            media_subtype: SpaMediaSubtype::Raw,
            raw: SpaVideoInfoRaw {
                format: SpaVideoFormat::Rgba,
                size: SpaRectangle {
                    width: 640,
                    height: 480,
                },
                framerate: VlcRational::new(1, 25),
                pixel_aspect_ratio: VlcRational::new(1, 1),
            },
        });
        demux.on_stream_param_changed(SpaParamId::Format, Some(&param), &mut es_out);
        assert!(demux.es_out_added);
        assert_eq!(demux.interval, 40_000);

        let mut stream = MockStream {
            nsec: 10_000_000,
            time: Some(PwTime {
                now_ns: 9_000_000,
                rate_num: 1,
                rate_denom: 1_000,
                ticks: 0,
                delay: 0,
                queued: 0,
            }),
            ..Default::default()
        };

        assert_eq!(
            demux.control(&stream, DemuxQuery::GetTime).unwrap(),
            DemuxControlResult::Tick(9_000)
        );
        // Caching (500ms = 500_000 ticks) is capped at interval (40_000) for Video
        assert_eq!(
            demux.control(&stream, DemuxQuery::GetPtsDelay).unwrap(),
            DemuxControlResult::Tick(40_000)
        );
        assert_eq!(
            demux.control(&stream, DemuxQuery::CanSeek).unwrap(),
            DemuxControlResult::Bool(false)
        );

        assert!(demux.stream_state_changed(
            PwStreamState::Connecting,
            PwStreamState::Error,
            Some("device lost"),
        ));
        assert!(demux.last_error.as_deref().unwrap().contains("device lost"));

        demux.close(&mut stream);
        assert!(stream.flushed);
        assert!(stream.disconnected);
        assert!(!demux.es_out_added);
    }
}
