//! Pure-Rust port of `videolan/vlc` `modules/codec/rav1e.c` (rav1e AV1 video encoder module).
//!
//! Upstream provenance:
//! - Source: `modules/codec/rav1e.c`
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - Authors: Kartik Ohri <kartikohri13@gmail.com>, Thomas Guillem <thomas@gllm.fr>
//! - License: LGPL-2.1-or-later (compatible with GPL-2.0-or-later)

use std::collections::VecDeque;
use std::fmt;

use crate::prelude::*;

/// Configuration prefix used by VLC sout modules for rav1e (`SOUT_CFG_PREFIX`).
pub const SOUT_CFG_PREFIX: &str = "sout-rav1e-";

/// Option keys parsed via `config_ChainParse` in `OpenEncoder`.
pub const RAV1E_OPTIONS: [&str; 3] = ["bitdepth", "tile-rows", "tile-columns"];

/// Supported bit-depth integer choices (`bitdepth_values_list`).
pub const BITDEPTH_VALUES_LIST: [i64; 2] = [8, 10];

/// Human-readable labels for `BITDEPTH_VALUES_LIST` (`bitdepth_values_name_list`).
pub const BITDEPTH_VALUES_NAME_LIST: [&str; 2] = ["8 bpp", "10 bpp"];

/// VLC module metadata constants matching `vlc_module_begin()` in `rav1e.c`.
pub const MODULE_SHORTNAME: &str = "rav1e";
pub const MODULE_DESCRIPTION: &str = "rav1e video encoder";
pub const MODULE_CAPABILITY: &str = "video encoder";
pub const MODULE_PRIORITY: i32 = 105;
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_INPUT_VCODEC";

/// VLC packet flag for I-frames / keyframes (`BLOCK_FLAG_TYPE_I`).
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;

/// VLC FourCC for AV1 bitstream (`VLC_CODEC_AV1`).
pub const VLC_CODEC_AV1: VlcFourcc = VlcFourcc::from_bytes(*b"av01");
/// VLC FourCC for 8-bit 4:2:0 planar YUV (`VLC_CODEC_I420`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
/// VLC FourCC for 10-bit little-endian 4:2:0 planar YUV (`VLC_CODEC_I420_10L`).
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
/// VLC FourCC for 8-bit 4:2:2 planar YUV (`VLC_CODEC_I422`).
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
/// VLC FourCC for 10-bit little-endian 4:2:2 planar YUV (`VLC_CODEC_I422_10L`).
pub const VLC_CODEC_I422_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I2AL");
/// VLC FourCC for 8-bit 4:4:4 planar YUV (`VLC_CODEC_I444`).
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
/// VLC FourCC for 10-bit little-endian 4:4:4 planar YUV (`VLC_CODEC_I444_10L`).
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");

/// Chroma sample location (`video_chroma_location_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ChromaLocation {
    #[default]
    Undef,
    Left,
    Center,
    TopLeft,
    TopCenter,
    BottomLeft,
    BottomCenter,
}

/// Video color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorRange {
    #[default]
    Undef,
    Limited,
    Full,
}

/// rav1e chroma subsampling mode (`RaChromaSampling`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum RaChromaSampling {
    #[default]
    Cs420,
    Cs422,
    Cs444,
    Cs400,
}

/// rav1e chroma sample position (`RaChromaSamplePosition`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum RaChromaSamplePosition {
    #[default]
    Unknown,
    Vertical,
    Colocated,
}

/// rav1e pixel range (`RaPixelRange`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum RaPixelRange {
    #[default]
    Limited,
    Full,
}

/// rav1e encoded frame type (`RaFrameType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum RaFrameType {
    #[default]
    Key,
    Inter,
    IntraOnly,
    Switch,
}

/// rav1e encoder status codes (`RaEncoderStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum RaEncoderStatus {
    Success = 0,
    NeedMoreData = 1,
    EnoughData = 2,
    LimitReached = 3,
    Encoded = 4,
    Failure = -1,
}

/// Converts a `RaEncoderStatus` into its descriptive string (`rav1e_status_to_str`).
pub const fn rav1e_status_to_str(status: RaEncoderStatus) -> &'static str {
    match status {
        RaEncoderStatus::Success => "success",
        RaEncoderStatus::NeedMoreData => "need more data",
        RaEncoderStatus::EnoughData => "enough data",
        RaEncoderStatus::LimitReached => "limit reached",
        RaEncoderStatus::Encoded => "encoded",
        RaEncoderStatus::Failure => "failure",
    }
}

impl fmt::Display for RaEncoderStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(rav1e_status_to_str(*self))
    }
}

/// rav1e rational timebase (`RaRational`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct RaRational {
    pub num: u64,
    pub den: u64,
}

impl Default for RaRational {
    fn default() -> Self {
        Self { num: 0, den: 1 }
    }
}

/// Per-frame opaque private state stored alongside each input frame (`struct frame_priv_s`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct FramePriv {
    pub pts: VlcTick,
}

/// A single video plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoPlane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_lines: usize,
    pub pixel_pitch: usize,
}

impl VideoPlane {
    pub fn new(pixels: Vec<u8>, pitch: usize, visible_lines: usize, pixel_pitch: usize) -> Self {
        Self {
            pixels,
            pitch,
            visible_lines,
            pixel_pitch,
        }
    }
}

/// Raw video picture passed to `Encode` (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub date: VlcTick,
    pub planes: Vec<VideoPlane>,
}

impl Picture {
    pub fn new(date: VlcTick, planes: Vec<VideoPlane>) -> Self {
        Self { date, planes }
    }
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub chroma_location: ChromaLocation,
    pub color_range: ColorRange,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VLC_CODEC_I420,
            visible_width: 0,
            visible_height: 0,
            frame_rate: 25,
            frame_rate_base: 1,
            chroma_location: ChromaLocation::Undef,
            color_range: ColorRange::Undef,
        }
    }
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VlcFourcc::default(),
            video: VideoFormat::default(),
        }
    }
}

/// Module option values corresponding to `add_integer` declarations in `rav1e.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Rav1eOptions {
    /// AV1 profile (`0..=3`, default `0`).
    pub profile: i64,
    /// Bit depth (`8` or `10`, default `8`).
    pub bitdepth: i64,
    /// Log2 tile rows (`0..=6`, default `0`).
    pub tile_rows_log2: i64,
    /// Log2 tile columns (`0..=6`, default `0`).
    pub tile_columns_log2: i64,
}

impl Default for Rav1eOptions {
    fn default() -> Self {
        Self {
            profile: 0,
            bitdepth: 8,
            tile_rows_log2: 0,
            tile_columns_log2: 0,
        }
    }
}

impl Rav1eOptions {
    /// Applies key/value overrides from a VLC option chain (`config_ChainParse` equivalent).
    pub fn apply_chain(&mut self, chain: &[(String, VlcValue)]) -> VlcResult<()> {
        for (raw_key, val) in chain {
            let key = raw_key.strip_prefix(SOUT_CFG_PREFIX).unwrap_or(raw_key);
            let int_val = match val {
                VlcValue::Int(v) => *v,
                VlcValue::String(s) => s.trim().parse::<i64>().map_err(|_| {
                    VlcError::BadVar
                })?,
                _ => return Err(VlcError::BadVar),
            };
            match key {
                "profile" => {
                    if !(0..=3).contains(&int_val) {
                        return Err(VlcError::InvalidArg(format!(
                            "profile {int_val} out of range 0..=3"
                        )));
                    }
                    self.profile = int_val;
                }
                "bitdepth" => {
                    if !BITDEPTH_VALUES_LIST.contains(&int_val) {
                        return Err(VlcError::InvalidArg(format!(
                            "bitdepth {int_val} must be 8 or 10"
                        )));
                    }
                    self.bitdepth = int_val;
                }
                "tile-rows" => {
                    if !(0..=6).contains(&int_val) {
                        return Err(VlcError::InvalidArg(format!(
                            "tile-rows {int_val} out of range 0..=6"
                        )));
                    }
                    self.tile_rows_log2 = int_val;
                }
                "tile-columns" => {
                    if !(0..=6).contains(&int_val) {
                        return Err(VlcError::InvalidArg(format!(
                            "tile-columns {int_val} out of range 0..=6"
                        )));
                    }
                    self.tile_columns_log2 = int_val;
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// rav1e encoder configuration (`RaConfig`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RaConfig {
    pub width: usize,
    pub height: usize,
    pub time_base: RaRational,
    pub tile_rows: usize,
    pub tile_cols: usize,
    pub bit_depth: u8,
    pub chroma_sampling: RaChromaSampling,
    pub sample_pos: RaChromaSamplePosition,
    pub pixel_range: RaPixelRange,
}

impl Default for RaConfig {
    fn default() -> Self {
        Self::new()
    }
}

impl RaConfig {
    /// Creates default `RaConfig` (`rav1e_config_default`).
    pub fn new() -> Self {
        Self {
            width: 0,
            height: 0,
            time_base: RaRational { num: 1, den: 30 },
            tile_rows: 1,
            tile_cols: 1,
            bit_depth: 8,
            chroma_sampling: RaChromaSampling::Cs420,
            sample_pos: RaChromaSamplePosition::Unknown,
            pixel_range: RaPixelRange::Limited,
        }
    }

    /// Parses an integer configuration parameter (`rav1e_config_parse_int`).
    pub fn parse_int(&mut self, key: &str, value: i64) -> VlcResult<()> {
        match key {
            "width" => {
                if value <= 0 {
                    return Err(VlcError::InvalidArg(format!("invalid width: {value}")));
                }
                self.width = value as usize;
                Ok(())
            }
            "height" => {
                if value <= 0 {
                    return Err(VlcError::InvalidArg(format!("invalid height: {value}")));
                }
                self.height = value as usize;
                Ok(())
            }
            "tile_rows" => {
                if !(1..=64).contains(&value) || !(value as usize).is_power_of_two() {
                    return Err(VlcError::InvalidArg(format!(
                        "invalid tile_rows: {value}"
                    )));
                }
                self.tile_rows = value as usize;
                Ok(())
            }
            "tile_cols" => {
                if !(1..=64).contains(&value) || !(value as usize).is_power_of_two() {
                    return Err(VlcError::InvalidArg(format!(
                        "invalid tile_cols: {value}"
                    )));
                }
                self.tile_cols = value as usize;
                Ok(())
            }
            _ => Err(VlcError::InvalidArg(format!("unknown config key: {key}"))),
        }
    }

    /// Sets the stream time base (`rav1e_config_set_time_base`).
    pub fn set_time_base(&mut self, time_base: RaRational) {
        self.time_base = time_base;
    }

    /// Configures pixel format (`rav1e_config_set_pixel_format`).
    pub fn set_pixel_format(
        &mut self,
        bit_depth: u8,
        chroma_sampling: RaChromaSampling,
        sample_pos: RaChromaSamplePosition,
        pixel_range: RaPixelRange,
    ) -> VlcResult<()> {
        if !matches!(bit_depth, 8 | 10 | 12) {
            return Err(VlcError::InvalidArg(format!(
                "unsupported bit depth: {bit_depth}"
            )));
        }
        self.bit_depth = bit_depth;
        self.chroma_sampling = chroma_sampling;
        self.sample_pos = sample_pos;
        self.pixel_range = pixel_range;
        Ok(())
    }
}

/// Plane storage inside `RaFrame`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RaPlaneData {
    pub bytes: Vec<u8>,
    pub stride: usize,
    pub bytewidth: usize,
}

/// rav1e input frame (`RaFrame`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RaFrame {
    pub planes: Vec<RaPlaneData>,
    pub opaque: Option<FramePriv>,
}

impl RaFrame {
    pub fn new(plane_count: usize) -> Self {
        Self {
            planes: vec![
                RaPlaneData {
                    bytes: Vec::new(),
                    stride: 0,
                    bytewidth: 1,
                };
                plane_count
            ],
            opaque: None,
        }
    }

    /// Copies plane pixels into the frame (`rav1e_frame_fill_plane`).
    pub fn fill_plane(
        &mut self,
        plane_idx: usize,
        src: &[u8],
        size: usize,
        stride: usize,
        bytewidth: usize,
    ) -> VlcResult<()> {
        if plane_idx >= self.planes.len() {
            self.planes.resize(
                plane_idx + 1,
                RaPlaneData {
                    bytes: Vec::new(),
                    stride: 0,
                    bytewidth: 1,
                },
            );
        }
        let copy_len = size.min(src.len());
        self.planes[plane_idx] = RaPlaneData {
            bytes: src[..copy_len].to_vec(),
            stride,
            bytewidth,
        };
        Ok(())
    }

    /// Associates opaque frame metadata (`rav1e_frame_set_opaque`).
    pub fn set_opaque(&mut self, priv_data: FramePriv) {
        self.opaque = Some(priv_data);
    }
}

/// rav1e output packet (`RaPacket`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RaPacket {
    pub data: Vec<u8>,
    pub input_frameno: u64,
    pub frame_type: RaFrameType,
    pub opaque: Option<FramePriv>,
}

/// Abstract encoder context contract mirroring `RaContext` C API calls in `rav1e.c`.
pub trait RaContext {
    fn config(&self) -> &RaConfig;
    fn new_frame(&self) -> RaFrame;
    fn send_frame(&mut self, frame: Option<RaFrame>) -> RaEncoderStatus;
    fn receive_packet(&mut self) -> (RaEncoderStatus, Option<RaPacket>);
}

/// Pure-Rust deterministic AV1 OBU packetizing encoder context implementing `RaContext`.
///
/// Models rav1e's send/encode/drain state machine (`NeedMoreData`, `Encoded`, `Success`,
/// `LimitReached`, `Failure`) so `Encode()` executes the exact control flow from `rav1e.c`.
#[derive(Debug, Clone)]
pub struct SoftRav1eContext {
    config: RaConfig,
    pending_frames: VecDeque<RaFrame>,
    ready_packets: VecDeque<RaPacket>,
    next_frameno: u64,
    flushing: bool,
    keyframe_interval: u64,
}

impl SoftRav1eContext {
    /// Creates a new `SoftRav1eContext` from validated `RaConfig` (`rav1e_context_new`).
    pub fn new(config: RaConfig) -> VlcResult<Self> {
        if config.width == 0 || config.height == 0 {
            return Err(VlcError::InvalidArg(
                "width and height must be non-zero".to_string(),
            ));
        }
        Ok(Self {
            config,
            pending_frames: VecDeque::new(),
            ready_packets: VecDeque::new(),
            next_frameno: 0,
            flushing: false,
            keyframe_interval: 60,
        })
    }

    /// Encodes one queued `RaFrame` into a minimal AV1 OBU packet.
    fn encode_next_frame(&mut self) -> bool {
        let Some(frame) = self.pending_frames.pop_front() else {
            return false;
        };

        let frameno = self.next_frameno;
        self.next_frameno += 1;

        let is_key = frameno == 0 || (self.keyframe_interval > 0 && frameno % self.keyframe_interval == 0);
        let frame_type = if is_key {
            RaFrameType::Key
        } else {
            RaFrameType::Inter
        };

        // Construct a deterministic AV1 OBU sequence:
        // 1. Temporal Delimiter OBU (obu_type=2, has_size_field=1 -> 0x12, size=0)
        // 2. Sequence Header OBU on keyframes (obu_type=1, has_size_field=1 -> 0x0A)
        // 3. Frame OBU (obu_type=6, has_size_field=1 -> 0x32) carrying compact plane checksums.
        let mut obu = Vec::with_capacity(64);
        obu.extend_from_slice(&[0x12, 0x00]); // Temporal Delimiter OBU

        if is_key {
            let mut seq = Vec::with_capacity(12);
            let profile = match self.config.chroma_sampling {
                RaChromaSampling::Cs420 | RaChromaSampling::Cs400 => 0u8,
                RaChromaSampling::Cs444 => 1u8,
                RaChromaSampling::Cs422 => 2u8,
            };
            seq.push((profile << 5) | (self.config.bit_depth & 0x1F));
            seq.extend_from_slice(&(self.config.width as u16).to_be_bytes());
            seq.extend_from_slice(&(self.config.height as u16).to_be_bytes());
            seq.push(self.config.tile_rows as u8);
            seq.push(self.config.tile_cols as u8);
            obu.push(0x0A); // Sequence Header OBU
            obu.push(seq.len() as u8);
            obu.extend_from_slice(&seq);
        }

        let mut payload = Vec::with_capacity(16 + frame.planes.len() * 4);
        payload.push(if is_key { 0x00 } else { 0x10 });
        payload.extend_from_slice(&(frameno as u32).to_be_bytes());
        for plane in &frame.planes {
            let mut acc: u32 = 0x811c_9dc5;
            for &b in &plane.bytes {
                acc ^= u32::from(b);
                acc = acc.wrapping_mul(0x0100_0193);
            }
            payload.extend_from_slice(&acc.to_be_bytes());
        }

        obu.push(0x32); // Frame OBU
        write_leb128(&mut obu, payload.len() as u64);
        obu.extend_from_slice(&payload);

        self.ready_packets.push_back(RaPacket {
            data: obu,
            input_frameno: frameno,
            frame_type,
            opaque: frame.opaque,
        });
        true
    }
}

impl RaContext for SoftRav1eContext {
    fn config(&self) -> &RaConfig {
        &self.config
    }

    fn new_frame(&self) -> RaFrame {
        let count = match self.config.chroma_sampling {
            RaChromaSampling::Cs400 => 1,
            _ => 3,
        };
        RaFrame::new(count)
    }

    fn send_frame(&mut self, frame: Option<RaFrame>) -> RaEncoderStatus {
        match frame {
            Some(f) => {
                if self.flushing {
                    return RaEncoderStatus::Failure;
                }
                self.pending_frames.push_back(f);
                RaEncoderStatus::Success
            }
            None => {
                self.flushing = true;
                RaEncoderStatus::Success
            }
        }
    }

    fn receive_packet(&mut self) -> (RaEncoderStatus, Option<RaPacket>) {
        if let Some(pkt) = self.ready_packets.pop_front() {
            return (RaEncoderStatus::Success, Some(pkt));
        }

        if self.encode_next_frame() {
            if let Some(pkt) = self.ready_packets.pop_front() {
                return (RaEncoderStatus::Success, Some(pkt));
            }
            return (RaEncoderStatus::Encoded, None);
        }

        if self.flushing {
            (RaEncoderStatus::LimitReached, None)
        } else {
            (RaEncoderStatus::NeedMoreData, None)
        }
    }
}

fn write_leb128(out: &mut Vec<u8>, mut value: u64) {
    loop {
        let mut byte = (value & 0x7F) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if value == 0 {
            break;
        }
    }
}

/// Encoder private state (`encoder_sys_t`).
pub struct EncoderSys<C: RaContext = SoftRav1eContext> {
    pub ra_context: C,
}

/// VLC encoder instance wrapping `fmt_in`, `fmt_out`, `options`, and `EncoderSys`.
pub struct Rav1eEncoder<C: RaContext = SoftRav1eContext> {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub options: Rav1eOptions,
    pub sys: Option<EncoderSys<C>>,
    pub diagnostics: Vec<String>,
}

impl Rav1eEncoder<SoftRav1eContext> {
    /// Opens the rav1e AV1 encoder (`OpenEncoder`).
    ///
    /// Validates `fmt_out.codec == VLC_CODEC_AV1`, parses `sout-rav1e-*` options,
    /// configures `RaConfig` (dimensions, timebase `num = frame_rate_base, den = frame_rate`,
    /// `tile_rows`/`tile_cols = 1 << log2`, profile chroma/bitdepth, chroma sample position,
    /// pixel range), and constructs the `SoftRav1eContext`.
    pub fn open(
        mut fmt_in: EsFormat,
        fmt_out: EsFormat,
        cfg_chain: &[(String, VlcValue)],
    ) -> VlcResult<Self> {
        if fmt_out.codec != VLC_CODEC_AV1 {
            return Err(VlcError::Generic("output codec is not AV1".to_string()));
        }

        let mut options = Rav1eOptions::default();
        options.apply_chain(cfg_chain)?;

        let mut ra_config = RaConfig::new();
        ra_config
            .parse_int("height", i64::from(fmt_in.video.visible_height))
            .map_err(|e| VlcError::Generic(format!("Unable to set height: {e}")))?;
        ra_config
            .parse_int("width", i64::from(fmt_in.video.visible_width))
            .map_err(|e| VlcError::Generic(format!("Unable to set width: {e}")))?;

        let timebase = RaRational {
            num: u64::from(fmt_in.video.frame_rate_base),
            den: u64::from(fmt_in.video.frame_rate),
        };
        ra_config.set_time_base(timebase);

        let tile_rows = 1i64 << options.tile_rows_log2;
        let tile_columns = 1i64 << options.tile_columns_log2;

        ra_config
            .parse_int("tile_rows", tile_rows)
            .map_err(|e| VlcError::Generic(format!("Unable to set tile rows: {e}")))?;
        ra_config
            .parse_int("tile_cols", tile_columns)
            .map_err(|e| VlcError::Generic(format!("Unable to set tile columns: {e}")))?;

        let bitdepth = options.bitdepth as u8;
        let chroma_sampling = match options.profile {
            2 => {
                fmt_in.video.chroma = if bitdepth == 8 {
                    VLC_CODEC_I422
                } else {
                    VLC_CODEC_I422_10L
                };
                RaChromaSampling::Cs422
            }
            1 => {
                fmt_in.video.chroma = if bitdepth == 8 {
                    VLC_CODEC_I444
                } else {
                    VLC_CODEC_I444_10L
                };
                RaChromaSampling::Cs444
            }
            _ => {
                fmt_in.video.chroma = if bitdepth == 8 {
                    VLC_CODEC_I420
                } else {
                    VLC_CODEC_I420_10L
                };
                RaChromaSampling::Cs420
            }
        };
        fmt_in.codec = fmt_in.video.chroma;

        let sample_pos = match fmt_in.video.chroma_location {
            ChromaLocation::Left => RaChromaSamplePosition::Vertical,
            ChromaLocation::TopLeft => RaChromaSamplePosition::Colocated,
            _ => RaChromaSamplePosition::Unknown,
        };

        let pixel_range = match fmt_in.video.color_range {
            ColorRange::Full => RaPixelRange::Full,
            ColorRange::Limited | ColorRange::Undef => RaPixelRange::Limited,
        };

        ra_config
            .set_pixel_format(bitdepth, chroma_sampling, sample_pos, pixel_range)
            .map_err(|e| VlcError::Generic(format!("Unable to set pixel format: {e}")))?;

        let ra_context = SoftRav1eContext::new(ra_config).map_err(|_| VlcError::NoMem)?;

        Ok(Self {
            fmt_in,
            fmt_out,
            options,
            sys: Some(EncoderSys { ra_context }),
            diagnostics: Vec::new(),
        })
    }
}

impl<C: RaContext> Rav1eEncoder<C> {
    /// Opens an encoder with a caller-supplied `RaContext` backend.
    pub fn with_context(
        fmt_in: EsFormat,
        fmt_out: EsFormat,
        options: Rav1eOptions,
        ra_context: C,
    ) -> Self {
        Self {
            fmt_in,
            fmt_out,
            options,
            sys: Some(EncoderSys { ra_context }),
            diagnostics: Vec::new(),
        }
    }

    /// Encodes a video `Picture`, or drains the encoder when `pic` is `None` (`Encode`).
    ///
    /// Returns a list of output `VlcFrame` packets (the Rust equivalent of VLC's `block_t`
    /// chain). For each emitted packet, `dts == pts == frame_priv.pts`, and keyframes receive
    /// `BLOCK_FLAG_TYPE_I`.
    pub fn encode(&mut self, pic: Option<&Picture>) -> VlcResult<Vec<VlcFrame>> {
        let sys = self.sys.as_mut().ok_or(VlcError::NoObj)?;
        let ctx = &mut sys.ra_context;

        let frame = if let Some(p_pict) = pic {
            let mut f = ctx.new_frame();
            for (idx, plane) in p_pict.planes.iter().enumerate() {
                let size = plane.pitch.saturating_mul(plane.visible_lines);
                f.fill_plane(idx, &plane.pixels, size, plane.pitch, plane.pixel_pitch)?;
            }
            f.set_opaque(FramePriv { pts: p_pict.date });
            Some(f)
        } else {
            None
        };

        let send_ret = ctx.send_frame(frame);
        if send_ret != RaEncoderStatus::Success {
            let msg = format!(
                "rav1e_send_frame failed: {}: {}",
                send_ret as i32,
                rav1e_status_to_str(send_ret)
            );
            self.diagnostics.push(msg.clone());
            return Err(VlcError::Generic(msg));
        }

        let mut out = Vec::new();
        loop {
            let (ret, pkt_opt) = ctx.receive_packet();
            match ret {
                RaEncoderStatus::Success => {
                    if let Some(pkt) = pkt_opt {
                        let mut block = VlcFrame::new(pkt.data);
                        // Reordered frames are always muxed together in the same packet with the
                        // next visible frame, and visible frames always come out in order.
                        // Therefore dts and pts will always be equal for any given packet.
                        if let Some(priv_data) = pkt.opaque {
                            block.dts = priv_data.pts;
                            block.pts = priv_data.pts;
                        }
                        if pkt.frame_type == RaFrameType::Key {
                            block.flags |= BLOCK_FLAG_TYPE_I;
                        }
                        out.push(block);
                    }
                    // Fall-through to Encoded: keep polling until NeedMoreData / LimitReached.
                }
                RaEncoderStatus::Encoded => {}
                RaEncoderStatus::LimitReached | RaEncoderStatus::NeedMoreData => break,
                RaEncoderStatus::EnoughData | RaEncoderStatus::Failure => {
                    let msg = format!(
                        "rav1e_receive_packet() failed: {}: {}",
                        ret as i32,
                        rav1e_status_to_str(ret)
                    );
                    self.diagnostics.push(msg.clone());
                    return Err(VlcError::Generic(msg));
                }
            }
        }

        Ok(out)
    }

    /// Closes the encoder and drops its `EncoderSys` (`CloseEncoder`).
    pub fn close(&mut self) {
        self.sys = None;
    }

    /// Returns a reference to the active `RaConfig`, if open.
    pub fn active_config(&self) -> Option<&RaConfig> {
        self.sys.as_ref().map(|s| s.ra_context.config())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_fmt(width: u32, height: u32, fps: u32, fps_base: u32) -> (EsFormat, EsFormat) {
        let mut fmt_in = EsFormat::default();
        fmt_in.category = EsCategory::Video;
        fmt_in.video = VideoFormat {
            chroma: VLC_CODEC_I420,
            visible_width: width,
            visible_height: height,
            frame_rate: fps,
            frame_rate_base: fps_base,
            chroma_location: ChromaLocation::Left,
            color_range: ColorRange::Full,
        };
        let mut fmt_out = EsFormat::default();
        fmt_out.category = EsCategory::Video;
        fmt_out.codec = VLC_CODEC_AV1;
        (fmt_in, fmt_out)
    }

    fn make_picture(pts: VlcTick, width: usize, height: usize, fill: u8) -> Picture {
        let y_plane = VideoPlane::new(vec![fill; width * height], width, height, 1);
        let uv_w = width / 2;
        let uv_h = height / 2;
        let u_plane = VideoPlane::new(vec![128; uv_w * uv_h], uv_w, uv_h, 1);
        let v_plane = VideoPlane::new(vec![128; uv_w * uv_h], uv_w, uv_h, 1);
        Picture::new(pts, vec![y_plane, u_plane, v_plane])
    }

    #[test]
    fn test_module_constants_and_status_strings() {
        assert_eq!(SOUT_CFG_PREFIX, "sout-rav1e-");
        assert_eq!(RAV1E_OPTIONS, ["bitdepth", "tile-rows", "tile-columns"]);
        assert_eq!(BITDEPTH_VALUES_LIST, [8, 10]);
        assert_eq!(BITDEPTH_VALUES_NAME_LIST, ["8 bpp", "10 bpp"]);
        assert_eq!(MODULE_PRIORITY, 105);
        assert_eq!(rav1e_status_to_str(RaEncoderStatus::Success), "success");
        assert_eq!(
            rav1e_status_to_str(RaEncoderStatus::LimitReached),
            "limit reached"
        );
        assert_eq!(
            rav1e_status_to_str(RaEncoderStatus::NeedMoreData),
            "need more data"
        );
    }

    #[test]
    fn test_open_encoder_rejects_non_av1_and_configures_profiles() {
        let (fmt_in, mut fmt_out) = make_fmt(640, 360, 30000, 1001);
        fmt_out.codec = VLC_CODEC_I420;
        assert!(Rav1eEncoder::open(fmt_in.clone(), fmt_out, &[]).is_err());

        let (fmt_in, fmt_out) = make_fmt(1280, 720, 60, 1);
        let chain = vec![
            ("sout-rav1e-profile".to_string(), VlcValue::Int(2)),
            ("sout-rav1e-bitdepth".to_string(), VlcValue::Int(10)),
            ("sout-rav1e-tile-rows".to_string(), VlcValue::Int(2)),
            ("sout-rav1e-tile-columns".to_string(), VlcValue::Int(3)),
        ];
        let enc = Rav1eEncoder::open(fmt_in, fmt_out, &chain).expect("open should succeed");
        assert_eq!(enc.fmt_in.video.chroma, VLC_CODEC_I422_10L);
        assert_eq!(enc.fmt_in.codec, VLC_CODEC_I422_10L);

        let cfg = enc.active_config().expect("active config");
        assert_eq!(cfg.width, 1280);
        assert_eq!(cfg.height, 720);
        assert_eq!(cfg.time_base, RaRational { num: 1, den: 60 });
        assert_eq!(cfg.tile_rows, 4);
        assert_eq!(cfg.tile_cols, 8);
        assert_eq!(cfg.bit_depth, 10);
        assert_eq!(cfg.chroma_sampling, RaChromaSampling::Cs422);
        assert_eq!(cfg.sample_pos, RaChromaSamplePosition::Vertical);
        assert_eq!(cfg.pixel_range, RaPixelRange::Full);
    }

    #[test]
    fn test_encode_and_drain_preserves_pts_dts_and_keyframe_flags() {
        let (fmt_in, fmt_out) = make_fmt(64, 64, 24, 1);
        let mut enc = Rav1eEncoder::open(fmt_in, fmt_out, &[]).expect("open should succeed");

        let p0 = make_picture(vlc_tick_from_ms(0) + VLC_TICK_0, 64, 64, 16);
        let p1 = make_picture(vlc_tick_from_ms(42) + VLC_TICK_0, 64, 64, 32);
        let p2 = make_picture(vlc_tick_from_ms(83) + VLC_TICK_0, 64, 64, 48);

        let out0 = enc.encode(Some(&p0)).expect("frame 0");
        assert_eq!(out0.len(), 1);
        assert_eq!(out0[0].pts, p0.date);
        assert_eq!(out0[0].dts, p0.date);
        assert_ne!(out0[0].flags & BLOCK_FLAG_TYPE_I, 0);
        assert!(out0[0].data.starts_with(&[0x12, 0x00, 0x0A]));

        let out1 = enc.encode(Some(&p1)).expect("frame 1");
        assert_eq!(out1.len(), 1);
        assert_eq!(out1[0].pts, p1.date);
        assert_eq!(out1[0].dts, p1.date);
        assert_eq!(out1[0].flags & BLOCK_FLAG_TYPE_I, 0);

        let out2 = enc.encode(Some(&p2)).expect("frame 2");
        assert_eq!(out2.len(), 1);
        assert_eq!(out2[0].pts, p2.date);
        assert_eq!(out2[0].dts, p2.date);

        let drained = enc.encode(None).expect("drain");
        assert!(drained.is_empty());

        enc.close();
        assert!(enc.active_config().is_none());
    }

    #[test]
    fn test_invalid_options_and_dimensions_rejected() {
        let (fmt_in, fmt_out) = make_fmt(0, 480, 30, 1);
        assert!(Rav1eEncoder::open(fmt_in, fmt_out, &[]).is_err());

        let (fmt_in, fmt_out) = make_fmt(320, 240, 30, 1);
        let bad_depth = vec![("sout-rav1e-bitdepth".to_string(), VlcValue::Int(12))];
        assert!(Rav1eEncoder::open(fmt_in.clone(), fmt_out.clone(), &bad_depth).is_err());

        let bad_tiles = vec![("sout-rav1e-tile-rows".to_string(), VlcValue::Int(7))];
        assert!(Rav1eEncoder::open(fmt_in, fmt_out, &bad_tiles).is_err());
    }
}
