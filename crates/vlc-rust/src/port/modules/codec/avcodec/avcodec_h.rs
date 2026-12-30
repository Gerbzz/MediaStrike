//! Pure-Rust port of `videolan/vlc` `modules/codec/avcodec/avcodec.h`.
//!
//! Copyright (C) 2001-2008 VLC authors and VideoLAN
//! Upstream authors: Laurent Aimar <fenrir@via.ecp.fr>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later, matching upstream VLC provenance.
//!
//! This module provides the pure-Rust equivalents of the shared declarations,
//! codec-table lookup contracts, decoder/encoder lifecycle interfaces,
//! context allocation/opening state machine, and module descriptor option
//! strings defined in `modules/codec/avcodec/avcodec.h`.

use std::fmt;

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Module descriptor help strings (Decoder)
// ---------------------------------------------------------------------------

pub const DR_TEXT: &str = "Direct rendering";

pub const CORRUPTED_TEXT: &str = "Show corrupted frames";
pub const CORRUPTED_LONGTEXT: &str = "Prefer visual artifacts instead of missing frames";

pub const HURRYUP_TEXT: &str = "Hurry up";
pub const HURRYUP_LONGTEXT: &str = "The decoder can partially decode or skip frame(s) \
when there is not enough time. It's useful with low CPU power \
but it can produce distorted pictures.";

pub const SKIP_FRAME_TEXT: &str = "Skip frame (default=0)";
pub const SKIP_FRAME_LONGTEXT: &str = "Force skipping of frames to speed up decoding \
(-1=None, 0=Default, 1=B-frames, 2=P-frames, 3=B+P frames, 4=all frames).";

pub const SKIP_IDCT_TEXT: &str = "Skip idct (default=0)";
pub const SKIP_IDCT_LONGTEXT: &str =
    "Force skipping of idct to speed up decoding for frame types.";

pub const DEBUG_TEXT: &str = "Debug mask";
pub const DEBUG_LONGTEXT: Option<&str> = None;

pub const CODEC_TEXT: &str = "Codec name";
pub const CODEC_LONGTEXT: &str = "Internal libavcodec codec name";

pub const SKIPLOOPF_TEXT: &str = "Skip the loop filter for H.264 decoding";
pub const SKIPLOOPF_LONGTEXT: &str = "Skipping the loop filter (aka deblocking) \
usually has a detrimental effect on quality. However it provides a big \
speedup for high definition streams.";

pub const THREADS_TEXT: &str = "Threads";
pub const THREADS_LONGTEXT: &str = "Number of threads used for decoding, 0 meaning auto";

// ---------------------------------------------------------------------------
// Module descriptor help strings (Encoder)
// ---------------------------------------------------------------------------

pub const ENC_CFG_PREFIX: &str = "sout-avcodec-";

pub const ENC_KEYINT_TEXT: &str = "Ratio of key frames";
pub const ENC_KEYINT_LONGTEXT: &str =
    "Number of frames that will be coded for one key frame.";

pub const ENC_BFRAMES_TEXT: &str = "Ratio of B frames";
pub const ENC_BFRAMES_LONGTEXT: &str =
    "Number of B frames that will be coded between two reference frames.";

pub const ENC_VT_TEXT: &str = "Video bitrate tolerance";
pub const ENC_VT_LONGTEXT: &str = "Video bitrate tolerance in kbit/s.";

pub const ENC_INTERLACE_TEXT: &str = "Interlaced encoding";
pub const ENC_INTERLACE_LONGTEXT: &str =
    "Enable dedicated algorithms for interlaced frames.";

pub const ENC_INTERLACE_ME_TEXT: &str = "Interlaced motion estimation";
pub const ENC_INTERLACE_ME_LONGTEXT: &str =
    "Enable interlaced motion estimation algorithms. This requires more CPU.";

pub const ENC_PRE_ME_TEXT: &str = "Pre-motion estimation";
pub const ENC_PRE_ME_LONGTEXT: Option<&str> = None;

pub const ENC_RC_BUF_TEXT: &str = "Rate control buffer size";
pub const ENC_RC_BUF_LONGTEXT: &str = "Rate control buffer size (in kbytes). \
A bigger buffer will allow for better rate control, but will cause a delay in the stream.";

pub const ENC_RC_BUF_AGGR_TEXT: &str = "Rate control buffer aggressiveness";

pub const ENC_IQUANT_FACTOR_TEXT: &str = "I quantization factor";
pub const ENC_IQUANT_FACTOR_LONGTEXT: &str = "Quantization factor of I frames, \
compared with P frames (for instance 1.0 => same qscale for I and P frames).";

pub const ENC_NOISE_RED_TEXT: &str = "Noise reduction";
pub const ENC_NOISE_RED_LONGTEXT: &str = "Enable a simple noise reduction algorithm \
to lower the encoding length and bitrate, at the expense of lower quality frames.";

pub const ENC_MPEG4_MATRIX_TEXT: &str = "MPEG4 quantization matrix";
pub const ENC_MPEG4_MATRIX_LONGTEXT: &str = "Use the MPEG4 quantization matrix for MPEG2 \
encoding. This generally yields a better looking picture, while still retaining the \
compatibility with standard MPEG2 decoders.";

pub const ENC_HQ_TEXT: &str = "Quality level";
pub const ENC_HQ_LONGTEXT: &str = "Quality level for the encoding of motions vectors \
(this can slow down the encoding very much).";

pub const ENC_HURRYUP_TEXT: &str = "Hurry up";
pub const ENC_HURRYUP_LONGTEXT: &str = "The encoder can make on-the-fly quality tradeoffs \
if your CPU can't keep up with the encoding rate. It will disable trellis quantization, \
then the rate distortion of motion vectors (hq), and raise the noise reduction threshold \
to ease the encoder's task.";

pub const ENC_QMIN_TEXT: &str = "Minimum video quantizer scale";
pub const ENC_QMAX_TEXT: &str = "Maximum video quantizer scale";

pub const ENC_TRELLIS_TEXT: &str = "Trellis quantization";
pub const ENC_TRELLIS_LONGTEXT: &str =
    "Enable trellis quantization (rate distortion for block coefficients).";

pub const ENC_QSCALE_TEXT: &str = "Fixed quantizer scale";
pub const ENC_QSCALE_LONGTEXT: &str =
    "A fixed video quantizer scale for VBR encoding (accepted values: 0.01 to 255.0).";

pub const ENC_STRICT_TEXT: &str = "Strict standard compliance";
pub const ENC_STRICT_LONGTEXT: &str =
    "Force a strict standard compliance when encoding (accepted values: -2 to 2).";

pub const ENC_LUMI_MASKING_TEXT: &str = "Luminance masking";
pub const ENC_LUMI_MASKING_LONGTEXT: &str =
    "Raise the quantizer for very bright macroblocks (default: 0.0).";

pub const ENC_DARK_MASKING_TEXT: &str = "Darkness masking";
pub const ENC_DARK_MASKING_LONGTEXT: &str =
    "Raise the quantizer for very dark macroblocks (default: 0.0).";

pub const ENC_P_MASKING_TEXT: &str = "Motion masking";
pub const ENC_P_MASKING_LONGTEXT: &str =
    "Raise the quantizer for macroblocks with a high temporal complexity (default: 0.0).";

pub const ENC_BORDER_MASKING_TEXT: &str = "Border masking";
pub const ENC_BORDER_MASKING_LONGTEXT: &str =
    "Raise the quantizer for macroblocks at the border of the frame (default: 0.0).";

pub const ENC_LUMA_ELIM_TEXT: &str = "Luminance elimination";
pub const ENC_LUMA_ELIM_LONGTEXT: &str = "Eliminates luminance blocks when \
the PSNR isn't much changed (default: 0.0). The H264 specification recommends -4.";

pub const ENC_CHROMA_ELIM_TEXT: &str = "Chrominance elimination";
pub const ENC_CHROMA_ELIM_LONGTEXT: &str = "Eliminates chrominance blocks when \
the PSNR isn't much changed (default: 0.0). The H264 specification recommends 7.";

pub const ENC_PROFILE_TEXT: &str = "Specify AAC audio profile to use";
pub const ENC_PROFILE_LONGTEXT: &str = "Specify the AAC audio profile to use \
for encoding the audio bitstream. It takes the following options: \
main, low, ssr (not supported),ltp, hev1, hev2 (default: low). \
hev1 and hev2 are currently supported only with libfdk-aac enabled libavcodec";

// ---------------------------------------------------------------------------
// Core libavcodec / VLC bridge types
// ---------------------------------------------------------------------------

/// Identifier corresponding to libavcodec `enum AVCodecID`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct AvCodecId(pub u32);

impl AvCodecId {
    /// `AV_CODEC_ID_NONE`
    pub const NONE: Self = Self(0);

    pub const fn is_none(self) -> bool {
        self.0 == 0
    }
}

impl fmt::Display for AvCodecId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "AVCodecID({})", self.0)
    }
}

/// Mirror of `enum AVSampleFormat` passed to `GetVlcAudioFormat(int i_sample_fmt)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum AvSampleFormat {
    None = -1,
    U8 = 0,
    S16 = 1,
    S32 = 2,
    Flt = 3,
    Dbl = 4,
    U8P = 5,
    S16P = 6,
    S32P = 7,
    FltP = 8,
    DblP = 9,
    S64 = 10,
    S64P = 11,
}

impl AvSampleFormat {
    /// Converts a raw C `int` (`AVSampleFormat`) into a typed `AvSampleFormat`.
    pub const fn from_raw(raw: i32) -> Self {
        match raw {
            0 => Self::U8,
            1 => Self::S16,
            2 => Self::S32,
            3 => Self::Flt,
            4 => Self::Dbl,
            5 => Self::U8P,
            6 => Self::S16P,
            7 => Self::S32P,
            8 => Self::FltP,
            9 => Self::DblP,
            10 => Self::S64,
            11 => Self::S64P,
            _ => Self::None,
        }
    }

    /// Returns `true` if this sample format stores channels in separate planes.
    pub const fn is_planar(self) -> bool {
        matches!(
            self,
            Self::U8P | Self::S16P | Self::S32P | Self::FltP | Self::DblP | Self::S64P
        )
    }
}

/// Frame-skip policy corresponding to `SKIP_FRAME_LONGTEXT` (`-1..=4`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum SkipFrameMode {
    None = -1,
    #[default]
    Default = 0,
    BFrames = 1,
    PFrames = 2,
    BPFrames = 3,
    All = 4,
}

impl SkipFrameMode {
    pub fn from_i32(value: i32) -> VlcResult<Self> {
        match value {
            -1 => Ok(Self::None),
            0 => Ok(Self::Default),
            1 => Ok(Self::BFrames),
            2 => Ok(Self::PFrames),
            3 => Ok(Self::BPFrames),
            4 => Ok(Self::All),
            other => Err(VlcError::InvalidArg(format!(
                "invalid skip-frame mode {other}; expected -1..=4"
            ))),
        }
    }

    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Strict standard compliance level (`-2..=2`) from `ENC_STRICT_LONGTEXT`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct StrictCompliance(i32);

impl Default for StrictCompliance {
    fn default() -> Self {
        Self(0)
    }
}

impl StrictCompliance {
    pub const MIN: i32 = -2;
    pub const MAX: i32 = 2;

    pub fn new(level: i32) -> VlcResult<Self> {
        if !(Self::MIN..=Self::MAX).contains(&level) {
            return Err(VlcError::InvalidArg(format!(
                "strict compliance {level} out of accepted range -2..=2"
            )));
        }
        Ok(Self(level))
    }

    pub const fn get(self) -> i32 {
        self.0
    }
}

/// AAC encoder audio profile options documented in `ENC_PROFILE_LONGTEXT`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AacProfile {
    Main,
    #[default]
    Low,
    Ssr,
    Ltp,
    Hev1,
    Hev2,
}

impl AacProfile {
    pub fn parse(name: &str) -> VlcResult<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "main" => Ok(Self::Main),
            "low" => Ok(Self::Low),
            "ssr" => Ok(Self::Ssr),
            "ltp" => Ok(Self::Ltp),
            "hev1" => Ok(Self::Hev1),
            "hev2" => Ok(Self::Hev2),
            other => Err(VlcError::InvalidArg(format!(
                "unknown AAC profile {other:?}"
            ))),
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Main => "main",
            Self::Low => "low",
            Self::Ssr => "ssr",
            Self::Ltp => "ltp",
            Self::Hev1 => "hev1",
            Self::Hev2 => "hev2",
        }
    }

    /// Per `ENC_PROFILE_LONGTEXT`, `ssr` is explicitly marked as not supported.
    pub const fn is_supported(self) -> bool {
        !matches!(self, Self::Ssr)
    }
}

/// Elementary stream descriptor mirroring the subset of `es_format_t` needed by
/// `avcodec.h` codec matching and decoder/encoder setup.
#[derive(Debug, Clone, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub profile: i32,
    pub level: i32,
    pub bitrate: u32,
    pub sample_rate: u32,
    pub channels: u16,
    pub width: u32,
    pub height: u32,
    pub frame_rate: VlcRational,
    pub extra: Vec<u8>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Unknown,
            codec: VlcFourcc(0),
            profile: -1,
            level: -1,
            bitrate: 0,
            sample_rate: 0,
            channels: 0,
            width: 0,
            height: 0,
            frame_rate: VlcRational::default(),
            extra: Vec::new(),
        }
    }
}

/// Metadata describing a resolved `AVCodec`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AvCodecDescriptor {
    pub id: AvCodecId,
    pub name: &'static str,
    pub long_name: &'static str,
    pub category: EsCategory,
    pub is_encoder: bool,
    pub is_hw_accel: bool,
}

/// Decoder module configuration matching `avcodec.h` decoder option strings.
#[derive(Debug, Clone, PartialEq)]
pub struct AvcodecDecoderOptions {
    pub direct_rendering: bool,
    pub show_corrupted: bool,
    pub hurry_up: bool,
    pub skip_frame: SkipFrameMode,
    pub skip_idct: SkipFrameMode,
    pub debug_mask: i32,
    pub codec_name: Option<String>,
    pub skip_loop_filter: i32,
    pub threads: u32,
}

impl Default for AvcodecDecoderOptions {
    fn default() -> Self {
        Self {
            direct_rendering: true,
            show_corrupted: false,
            hurry_up: true,
            skip_frame: SkipFrameMode::Default,
            skip_idct: SkipFrameMode::Default,
            debug_mask: 0,
            codec_name: None,
            skip_loop_filter: 0,
            threads: 0,
        }
    }
}

/// Encoder module configuration matching `sout-avcodec-*` options in `avcodec.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct AvcodecEncoderOptions {
    pub keyint: i32,
    pub bframes: i32,
    pub video_bitrate_tolerance_kbps: i32,
    pub interlaced: bool,
    pub interlaced_me: bool,
    pub pre_me: i32,
    pub rc_buffer_size_kb: i32,
    pub rc_buffer_aggressiveness: f32,
    pub i_quant_factor: f32,
    pub noise_reduction: i32,
    pub mpeg4_matrix: bool,
    pub hq_level: i32,
    pub hurry_up: bool,
    pub qmin: i32,
    pub qmax: i32,
    pub trellis: bool,
    pub qscale: Option<f32>,
    pub strict: StrictCompliance,
    pub lumi_masking: f32,
    pub dark_masking: f32,
    pub p_masking: f32,
    pub border_masking: f32,
    pub luma_elim: f32,
    pub chroma_elim: f32,
    pub aac_profile: AacProfile,
}

impl Default for AvcodecEncoderOptions {
    fn default() -> Self {
        Self {
            keyint: 0,
            bframes: 0,
            video_bitrate_tolerance_kbps: 0,
            interlaced: false,
            interlaced_me: false,
            pre_me: 0,
            rc_buffer_size_kb: 0,
            rc_buffer_aggressiveness: 1.0,
            i_quant_factor: 0.0,
            noise_reduction: 0,
            mpeg4_matrix: false,
            hq_level: 0,
            hurry_up: false,
            qmin: 0,
            qmax: 0,
            trellis: false,
            qscale: None,
            strict: StrictCompliance::default(),
            lumi_masking: 0.0,
            dark_masking: 0.0,
            p_masking: 0.0,
            border_masking: 0.0,
            luma_elim: 0.0,
            chroma_elim: 0.0,
            aac_profile: AacProfile::Low,
        }
    }
}

impl AvcodecEncoderOptions {
    /// Builds a full VLC option name prefixed with `ENC_CFG_PREFIX` (`"sout-avcodec-"`).
    pub fn config_key(suffix: &str) -> String {
        format!("{ENC_CFG_PREFIX}{suffix}")
    }

    /// Validates range-constrained encoder options documented in `avcodec.h`.
    pub fn validate(&self) -> VlcResult<()> {
        if let Some(qscale) = self.qscale {
            if !qscale.is_finite() || !(0.01..=255.0).contains(&qscale) {
                return Err(VlcError::InvalidArg(format!(
                    "fixed quantizer scale {qscale} must be within 0.01..=255.0"
                )));
            }
        }
        if !self.aac_profile.is_supported() {
            return Err(VlcError::Unsupported(format!(
                "AAC profile '{}' is not supported",
                self.aac_profile.as_str()
            )));
        }
        if self.qmin > 0 && self.qmax > 0 && self.qmin > self.qmax {
            return Err(VlcError::InvalidArg(format!(
                "qmin ({}) cannot exceed qmax ({})",
                self.qmin, self.qmax
            )));
        }
        Ok(())
    }

    /// Converts a named `sout-avcodec-*` option into a `VlcValue` snapshot.
    pub fn get_option_value(&self, suffix: &str) -> Option<VlcValue> {
        match suffix {
            "keyint" => Some(VlcValue::Int(i64::from(self.keyint))),
            "bframes" => Some(VlcValue::Int(i64::from(self.bframes))),
            "vt" => Some(VlcValue::Int(i64::from(self.video_bitrate_tolerance_kbps))),
            "interlace" => Some(VlcValue::Bool(self.interlaced)),
            "interlace-me" => Some(VlcValue::Bool(self.interlaced_me)),
            "trellis" => Some(VlcValue::Bool(self.trellis)),
            "strict" => Some(VlcValue::Int(i64::from(self.strict.get()))),
            "aac-profile" => Some(VlcValue::String(self.aac_profile.as_str().to_owned())),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// VLC <-> avcodec tables (`GetFfmpegCodec`, `GetVlcFourcc`, `GetVlcAudioFormat`)
// ---------------------------------------------------------------------------

/// Entry mapping a VLC FourCC + ES category to an `AVCodecID` and canonical name.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AvCodecMapping {
    pub fourcc: VlcFourcc,
    pub codec_id: AvCodecId,
    pub category: EsCategory,
    pub name: &'static str,
}

/// Lookup table implementing `GetFfmpegCodec` and `GetVlcFourcc`.
#[derive(Debug, Clone, Default)]
pub struct AvCodecTable {
    entries: Vec<AvCodecMapping>,
}

impl AvCodecTable {
    pub fn new(entries: Vec<AvCodecMapping>) -> Self {
        Self { entries }
    }

    pub fn entries(&self) -> &[AvCodecMapping] {
        &self.entries
    }

    /// Pure-Rust equivalent of:
    /// `bool GetFfmpegCodec(const es_format_t *, enum AVCodecID *pi_ffmpeg_codec, const char **ppsz_name);`
    pub fn get_ffmpeg_codec(
        &self,
        fmt: &EsFormat,
    ) -> Option<(AvCodecId, &'static str)> {
        self.entries
            .iter()
            .find(|entry| {
                entry.fourcc == fmt.codec
                    && (fmt.category == EsCategory::Unknown || entry.category == fmt.category)
            })
            .map(|entry| (entry.codec_id, entry.name))
    }

    /// Pure-Rust equivalent of:
    /// `vlc_fourcc_t GetVlcFourcc(enum AVCodecID i_ffmpeg_codec);`
    pub fn get_vlc_fourcc(&self, codec_id: AvCodecId) -> VlcFourcc {
        if codec_id.is_none() {
            return VlcFourcc(0);
        }
        self.entries
            .iter()
            .find(|entry| entry.codec_id == codec_id)
            .map(|entry| entry.fourcc)
            .unwrap_or(VlcFourcc(0))
    }
}

/// Pure-Rust equivalent of `vlc_fourcc_t GetVlcAudioFormat(int i_sample_fmt);`.
///
/// Maps libavutil `AVSampleFormat` values (both interleaved and planar variants)
/// to the corresponding native-endian VLC audio FourCC, returning `VlcFourcc(0)`
/// for unsupported or `AV_SAMPLE_FMT_NONE` values.
pub const fn get_vlc_audio_format(sample_fmt: i32) -> VlcFourcc {
    #[cfg(target_endian = "little")]
    const fn native_fourcc(le: [u8; 4], _be: [u8; 4]) -> VlcFourcc {
        VlcFourcc::from_bytes(le)
    }
    #[cfg(target_endian = "big")]
    const fn native_fourcc(_le: [u8; 4], be: [u8; 4]) -> VlcFourcc {
        VlcFourcc::from_bytes(be)
    }

    match AvSampleFormat::from_raw(sample_fmt) {
        AvSampleFormat::U8 | AvSampleFormat::U8P => VlcFourcc::from_bytes(*b"u8  "),
        AvSampleFormat::S16 | AvSampleFormat::S16P => native_fourcc(*b"s16l", *b"s16b"),
        AvSampleFormat::S32 | AvSampleFormat::S32P => native_fourcc(*b"s32l", *b"s32b"),
        AvSampleFormat::Flt | AvSampleFormat::FltP => native_fourcc(*b"fl32", *b"f32b"),
        AvSampleFormat::Dbl | AvSampleFormat::DblP => native_fourcc(*b"fl64", *b"f64b"),
        AvSampleFormat::S64 | AvSampleFormat::S64P | AvSampleFormat::None => VlcFourcc(0),
    }
}

// ---------------------------------------------------------------------------
// Decoder / Encoder lifecycle and AVCodecContext state machine
// ---------------------------------------------------------------------------

/// Lifecycle state of an `AvCodecContext` managed by `ffmpeg_AllocContext` and
/// `ffmpeg_OpenCodec`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AvCodecContextState {
    Allocated,
    Opened,
    Closed,
}

/// Safe pure-Rust representation of `AVCodecContext` created by `ffmpeg_AllocContext`
/// and opened by `ffmpeg_OpenCodec`.
#[derive(Debug, Clone, PartialEq)]
pub struct AvCodecContext {
    pub codec: AvCodecDescriptor,
    pub format: EsFormat,
    pub hw_decode: bool,
    pub options: AvcodecDecoderOptions,
    pub state: AvCodecContextState,
    pub last_pts: VlcTick,
}

/// Trait representing the decoder, encoder, and context initialization interface
/// declared in `modules/codec/avcodec/avcodec.h`.
pub trait AvcodecModule {
    fn init_video_enc(&mut self, fmt: &EsFormat, opts: &AvcodecEncoderOptions) -> VlcResult<()>;
    fn end_video_enc(&mut self) -> VlcResult<()>;

    fn init_video_dec(&mut self, fmt: &EsFormat, opts: &AvcodecDecoderOptions) -> VlcResult<()>;
    fn init_video_hw_dec(&mut self, fmt: &EsFormat, opts: &AvcodecDecoderOptions) -> VlcResult<()>;
    fn end_video_dec(&mut self) -> VlcResult<()>;

    fn init_audio_dec(&mut self, fmt: &EsFormat, opts: &AvcodecDecoderOptions) -> VlcResult<()>;
    fn end_audio_dec(&mut self) -> VlcResult<()>;

    fn init_subtitle_dec(&mut self, fmt: &EsFormat, opts: &AvcodecDecoderOptions) -> VlcResult<()>;
    fn end_subtitle_dec(&mut self) -> VlcResult<()>;
}

/// Allocates an `AvCodecContext` for `decoder_fmt` and `codec` (`ffmpeg_AllocContext`).
pub fn ffmpeg_alloc_context(
    decoder_fmt: &EsFormat,
    codec: &AvCodecDescriptor,
    hw_decode: bool,
    options: AvcodecDecoderOptions,
) -> VlcResult<AvCodecContext> {
    if codec.id.is_none() {
        return Err(VlcError::InvalidArg(
            "cannot allocate AVCodecContext for AV_CODEC_ID_NONE".to_owned(),
        ));
    }
    if codec.is_encoder {
        return Err(VlcError::InvalidArg(format!(
            "codec '{}' is an encoder, expected decoder",
            codec.name
        )));
    }
    if decoder_fmt.category != EsCategory::Unknown && decoder_fmt.category != codec.category {
        return Err(VlcError::InvalidArg(format!(
            "ES category {:?} does not match codec category {:?}",
            decoder_fmt.category, codec.category
        )));
    }
    Ok(AvCodecContext {
        codec: codec.clone(),
        format: decoder_fmt.clone(),
        hw_decode,
        options,
        state: AvCodecContextState::Allocated,
        last_pts: VLC_TICK_INVALID,
    })
}

/// Opens an allocated `AvCodecContext` with `codec` (`ffmpeg_OpenCodec`).
pub fn ffmpeg_open_codec(
    ctx: &mut AvCodecContext,
    codec: &AvCodecDescriptor,
) -> VlcResult<()> {
    if ctx.state == AvCodecContextState::Opened {
        return Err(VlcError::Generic(format!(
            "AVCodecContext for '{}' is already open",
            ctx.codec.name
        )));
    }
    if ctx.state == AvCodecContextState::Closed {
        return Err(VlcError::Generic(format!(
            "AVCodecContext for '{}' is closed",
            ctx.codec.name
        )));
    }
    if ctx.codec.id != codec.id {
        return Err(VlcError::InvalidArg(format!(
            "codec mismatch: context expects {}, got {}",
            ctx.codec.id, codec.id
        )));
    }
    if ctx.hw_decode && !codec.is_hw_accel {
        return Err(VlcError::Unsupported(format!(
            "codec '{}' does not support hardware decoding",
            codec.name
        )));
    }
    ctx.state = AvCodecContextState::Opened;
    Ok(())
}

/// Active subsystem state tracking initialized decoders/encoders implementing
/// `AvcodecModule`.
#[derive(Debug, Clone, Default)]
pub struct AvcodecSubsystem {
    pub table: AvCodecTable,
    pub video_enc_active: bool,
    pub video_dec_ctx: Option<AvCodecContext>,
    pub audio_dec_ctx: Option<AvCodecContext>,
    pub subtitle_dec_ctx: Option<AvCodecContext>,
}

impl AvcodecSubsystem {
    pub fn new(table: AvCodecTable) -> Self {
        Self {
            table,
            ..Self::default()
        }
    }

    fn open_decoder_for_category(
        &self,
        expected_category: EsCategory,
        fmt: &EsFormat,
        opts: &AvcodecDecoderOptions,
        hw_decode: bool,
    ) -> VlcResult<AvCodecContext> {
        if fmt.category != expected_category {
            return Err(VlcError::InvalidArg(format!(
                "expected {:?} stream, got {:?}",
                expected_category, fmt.category
            )));
        }
        let (codec_id, codec_name) = self.table.get_ffmpeg_codec(fmt).ok_or_else(|| {
            VlcError::NotFound(format!("no ffmpeg codec mapping for {}", fmt.codec))
        })?;
        let descriptor = AvCodecDescriptor {
            id: codec_id,
            name: codec_name,
            long_name: codec_name,
            category: expected_category,
            is_encoder: false,
            is_hw_accel: hw_decode,
        };
        let mut ctx = ffmpeg_alloc_context(fmt, &descriptor, hw_decode, opts.clone())?;
        ffmpeg_open_codec(&mut ctx, &descriptor)?;
        Ok(ctx)
    }
}

impl AvcodecModule for AvcodecSubsystem {
    fn init_video_enc(&mut self, fmt: &EsFormat, opts: &AvcodecEncoderOptions) -> VlcResult<()> {
        if fmt.category != EsCategory::Video {
            return Err(VlcError::InvalidArg("expected video ES format".to_owned()));
        }
        opts.validate()?;
        if self.table.get_ffmpeg_codec(fmt).is_none() {
            return Err(VlcError::NotFound(format!(
                "no ffmpeg video encoder mapping for {}",
                fmt.codec
            )));
        }
        self.video_enc_active = true;
        Ok(())
    }

    fn end_video_enc(&mut self) -> VlcResult<()> {
        self.video_enc_active = false;
        Ok(())
    }

    fn init_video_dec(&mut self, fmt: &EsFormat, opts: &AvcodecDecoderOptions) -> VlcResult<()> {
        let ctx = self.open_decoder_for_category(EsCategory::Video, fmt, opts, false)?;
        self.video_dec_ctx = Some(ctx);
        Ok(())
    }

    fn init_video_hw_dec(&mut self, fmt: &EsFormat, opts: &AvcodecDecoderOptions) -> VlcResult<()> {
        let ctx = self.open_decoder_for_category(EsCategory::Video, fmt, opts, true)?;
        self.video_dec_ctx = Some(ctx);
        Ok(())
    }

    fn end_video_dec(&mut self) -> VlcResult<()> {
        if let Some(ctx) = self.video_dec_ctx.as_mut() {
            ctx.state = AvCodecContextState::Closed;
        }
        self.video_dec_ctx = None;
        Ok(())
    }

    fn init_audio_dec(&mut self, fmt: &EsFormat, opts: &AvcodecDecoderOptions) -> VlcResult<()> {
        let ctx = self.open_decoder_for_category(EsCategory::Audio, fmt, opts, false)?;
        self.audio_dec_ctx = Some(ctx);
        Ok(())
    }

    fn end_audio_dec(&mut self) -> VlcResult<()> {
        if let Some(ctx) = self.audio_dec_ctx.as_mut() {
            ctx.state = AvCodecContextState::Closed;
        }
        self.audio_dec_ctx = None;
        Ok(())
    }

    fn init_subtitle_dec(&mut self, fmt: &EsFormat, opts: &AvcodecDecoderOptions) -> VlcResult<()> {
        let ctx = self.open_decoder_for_category(EsCategory::Spu, fmt, opts, false)?;
        self.subtitle_dec_ctx = Some(ctx);
        Ok(())
    }

    fn end_subtitle_dec(&mut self) -> VlcResult<()> {
        if let Some(ctx) = self.subtitle_dec_ctx.as_mut() {
            ctx.state = AvCodecContextState::Closed;
        }
        self.subtitle_dec_ctx = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_format_mapping_matches_vlc_fourccs() {
        assert_eq!(get_vlc_audio_format(0), VlcFourcc::from_bytes(*b"u8  "));
        assert_eq!(get_vlc_audio_format(5), VlcFourcc::from_bytes(*b"u8  "));
        assert_ne!(get_vlc_audio_format(1), VlcFourcc(0));
        assert_ne!(get_vlc_audio_format(8), VlcFourcc(0));
        assert_eq!(get_vlc_audio_format(10), VlcFourcc(0));
        assert_eq!(get_vlc_audio_format(-1), VlcFourcc(0));
    }

    #[test]
    fn codec_table_roundtrip_and_category_filter() {
        let h264 = VlcFourcc::from_bytes(*b"h264");
        let aac = VlcFourcc::from_bytes(*b"mp4a");
        let table = AvCodecTable::new(vec![
            AvCodecMapping {
                fourcc: h264,
                codec_id: AvCodecId(27),
                category: EsCategory::Video,
                name: "H264 - MPEG-4 AVC",
            },
            AvCodecMapping {
                fourcc: aac,
                codec_id: AvCodecId(86018),
                category: EsCategory::Audio,
                name: "MPEG AAC Audio",
            },
        ]);

        let fmt_video = EsFormat {
            category: EsCategory::Video,
            codec: h264,
            ..EsFormat::default()
        };
        assert_eq!(
            table.get_ffmpeg_codec(&fmt_video),
            Some((AvCodecId(27), "H264 - MPEG-4 AVC"))
        );

        let wrong_category = EsFormat {
            category: EsCategory::Audio,
            codec: h264,
            ..EsFormat::default()
        };
        assert_eq!(table.get_ffmpeg_codec(&wrong_category), None);
        assert_eq!(table.get_vlc_fourcc(AvCodecId(86018)), aac);
        assert_eq!(table.get_vlc_fourcc(AvCodecId::NONE), VlcFourcc(0));
    }

    #[test]
    fn encoder_options_and_aac_profile_validation() {
        assert_eq!(AvcodecEncoderOptions::config_key("keyint"), "sout-avcodec-keyint");
        assert!(StrictCompliance::new(-2).is_ok());
        assert!(StrictCompliance::new(2).is_ok());
        assert!(StrictCompliance::new(3).is_err());

        assert!(!AacProfile::parse("ssr").unwrap().is_supported());
        assert_eq!(AacProfile::parse("HEV1").unwrap(), AacProfile::Hev1);

        let mut opts = AvcodecEncoderOptions::default();
        assert!(opts.validate().is_ok());
        opts.qscale = Some(300.0);
        assert!(opts.validate().is_err());
        opts.qscale = Some(2.5);
        opts.aac_profile = AacProfile::Ssr;
        assert!(opts.validate().is_err());
    }

    #[test]
    fn decoder_context_alloc_open_and_subsystem_lifecycle() {
        let h264 = VlcFourcc::from_bytes(*b"h264");
        let table = AvCodecTable::new(vec![AvCodecMapping {
            fourcc: h264,
            codec_id: AvCodecId(27),
            category: EsCategory::Video,
            name: "h264",
        }]);
        let mut subsys = AvcodecSubsystem::new(table);
        let fmt = EsFormat {
            category: EsCategory::Video,
            codec: h264,
            width: 1920,
            height: 1080,
            ..EsFormat::default()
        };

        subsys
            .init_video_hw_dec(&fmt, &AvcodecDecoderOptions::default())
            .expect("hw video decoder should open");
        let ctx = subsys.video_dec_ctx.as_ref().unwrap();
        assert_eq!(ctx.state, AvCodecContextState::Opened);
        assert!(ctx.hw_decode);

        subsys.end_video_dec().expect("close should succeed");
        assert!(subsys.video_dec_ctx.is_none());
    }
}
