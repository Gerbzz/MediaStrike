//! Pure-Rust port of `videolan/vlc` `modules/stream_out/mosaic_bridge.c`.
//!
//! Original C source: `modules/stream_out/mosaic_bridge.c` (and bridge structs from
//! `modules/spu/mosaic.h`).
//! Copyright (C) 2004-2007 VLC authors and VideoLAN
//! Original authors: Antoine Cellerier, Christophe Massiot.
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).
//!
//! This module implements the `mosaic-bridge` stream output (`sout output`) which decodes an
//! incoming video elementary stream, optionally rescales it while preserving sample aspect ratio,
//! runs a user-configured video filter chain, and pushes the resulting pictures into a shared
//! mosaic bridge slot (`"mosaic-struct"`) consumed by the `mosaic` video/SPU filter.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};

use crate::prelude::*;

/// Configuration prefix for all `mosaic-bridge` module options (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "sout-mosaic-bridge-";

/// Fixed-point scaling factor used by VLC video output aspect ratio arithmetic (`VOUT_ASPECT_FACTOR`).
pub const VOUT_ASPECT_FACTOR: u64 = 432_000;

/// Default planar YUV 4:2:0 chroma fourcc (`VLC_CODEC_I420`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");

/// Module metadata constants from `vlc_module_begin()`.
pub const MODULE_SHORTNAME: &str = "Mosaic bridge";
pub const MODULE_DESCRIPTION: &str = "Mosaic bridge stream output";
pub const MODULE_CAPABILITY: &str = "sout output";
pub const MODULE_SHORTCUT: &str = "mosaic-bridge";
pub const MODULE_SCORE: i32 = 0;

/// Option names parsed from chain configuration (`ppsz_sout_options`).
pub const SOUT_OPTIONS: &[&str] = &[
    "id", "width", "height", "sar", "vfilter", "chroma", "alpha", "x", "y",
];

/// Default option values matching `vlc_module_begin()` declarations.
pub const DEFAULT_ID: &str = "Id";
pub const DEFAULT_WIDTH: i32 = 0;
pub const DEFAULT_HEIGHT: i32 = 0;
pub const DEFAULT_SAR: &str = "1:1";
pub const DEFAULT_ALPHA: i32 = 255;
pub const ALPHA_MIN: i32 = 0;
pub const ALPHA_MAX: i32 = 255;
pub const DEFAULT_X: i32 = -1;
pub const DEFAULT_Y: i32 = -1;

/// Shared variable name used to expose `MosaicBridge` across libvlc (`"mosaic-struct"`).
pub const MOSAIC_STRUCT_VAR: &str = "mosaic-struct";

/// Option descriptor mirroring VLC module option declarations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MosaicBridgeOptionDescriptor {
    pub name: &'static str,
    pub short_text: &'static str,
    pub long_text: &'static str,
}

/// Static table of module option descriptors matching `mosaic_bridge.c`.
pub const MODULE_OPTION_DESCRIPTORS: &[MosaicBridgeOptionDescriptor] = &[
    MosaicBridgeOptionDescriptor {
        name: "sout-mosaic-bridge-id",
        short_text: "ID",
        long_text: "Specify an identifier string for this subpicture",
    },
    MosaicBridgeOptionDescriptor {
        name: "sout-mosaic-bridge-width",
        short_text: "Video width",
        long_text: "Output video width.",
    },
    MosaicBridgeOptionDescriptor {
        name: "sout-mosaic-bridge-height",
        short_text: "Video height",
        long_text: "Output video height.",
    },
    MosaicBridgeOptionDescriptor {
        name: "sout-mosaic-bridge-sar",
        short_text: "Sample aspect ratio",
        long_text: "Sample aspect ratio of the destination (1:1, 3:4, 2:3).",
    },
    MosaicBridgeOptionDescriptor {
        name: "sout-mosaic-bridge-chroma",
        short_text: "Image chroma",
        long_text: "Force the use of a specific chroma. Use YUVA if you're planning to use the Alphamask or Bluescreen video filter.",
    },
    MosaicBridgeOptionDescriptor {
        name: "sout-mosaic-bridge-vfilter",
        short_text: "Video filter",
        long_text: "Video filters will be applied to the video stream.",
    },
    MosaicBridgeOptionDescriptor {
        name: "sout-mosaic-bridge-alpha",
        short_text: "Transparency",
        long_text: "Transparency of the mosaic picture.",
    },
    MosaicBridgeOptionDescriptor {
        name: "sout-mosaic-bridge-x",
        short_text: "X offset",
        long_text: "X coordinate of the upper left corner in the mosaic if non negative.",
    },
    MosaicBridgeOptionDescriptor {
        name: "sout-mosaic-bridge-y",
        short_text: "Y offset",
        long_text: "Y coordinate of the upper left corner in the mosaic if non negative.",
    },
];

/// Basic chroma plane description mirroring `vlc_chroma_description_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaDescription {
    pub fourcc: VlcFourcc,
    pub plane_count: u8,
    pub pixel_bits: u8,
}

/// Known video chroma fourccs recognized by `vlc_fourcc_get_chroma_description`.
const KNOWN_CHROMAS: &[ChromaDescription] = &[
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"I420"), plane_count: 3, pixel_bits: 8 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"YV12"), plane_count: 3, pixel_bits: 8 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"I410"), plane_count: 3, pixel_bits: 8 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"I411"), plane_count: 3, pixel_bits: 8 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"I422"), plane_count: 3, pixel_bits: 8 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"I440"), plane_count: 3, pixel_bits: 8 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"I444"), plane_count: 3, pixel_bits: 8 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"YUVA"), plane_count: 4, pixel_bits: 8 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"I40A"), plane_count: 4, pixel_bits: 8 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"I42A"), plane_count: 4, pixel_bits: 8 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"YUVP"), plane_count: 1, pixel_bits: 8 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"NV12"), plane_count: 2, pixel_bits: 8 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"NV21"), plane_count: 2, pixel_bits: 8 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"NV16"), plane_count: 2, pixel_bits: 8 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"NV61"), plane_count: 2, pixel_bits: 8 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"NV24"), plane_count: 2, pixel_bits: 8 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"NV42"), plane_count: 2, pixel_bits: 8 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"UYVY"), plane_count: 1, pixel_bits: 16 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"VYUY"), plane_count: 1, pixel_bits: 16 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"YUY2"), plane_count: 1, pixel_bits: 16 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"YVYU"), plane_count: 1, pixel_bits: 16 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"RV15"), plane_count: 1, pixel_bits: 16 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"RV16"), plane_count: 1, pixel_bits: 16 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"RV24"), plane_count: 1, pixel_bits: 24 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"BGR3"), plane_count: 1, pixel_bits: 24 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"RV32"), plane_count: 1, pixel_bits: 32 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"RGBX"), plane_count: 1, pixel_bits: 32 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"BGRX"), plane_count: 1, pixel_bits: 32 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"XBGR"), plane_count: 1, pixel_bits: 32 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"RGBA"), plane_count: 1, pixel_bits: 32 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"BGRA"), plane_count: 1, pixel_bits: 32 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"ARGB"), plane_count: 1, pixel_bits: 32 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"ABGR"), plane_count: 1, pixel_bits: 32 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"J420"), plane_count: 3, pixel_bits: 8 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"J422"), plane_count: 3, pixel_bits: 8 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"J444"), plane_count: 3, pixel_bits: 8 },
    ChromaDescription { fourcc: VlcFourcc::from_bytes(*b"GREY"), plane_count: 1, pixel_bits: 8 },
];

/// Look up chroma description for a fourcc (`vlc_fourcc_GetChromaDescription`).
pub fn vlc_fourcc_get_chroma_description(fourcc: VlcFourcc) -> Option<ChromaDescription> {
    KNOWN_CHROMAS.iter().copied().find(|d| d.fourcc == fourcc)
}

/// Reduce a fraction `num / den` using greatest common divisor and optional max bound (`vlc_ureduce`).
pub fn vlc_ureduce(num: u32, den: u32, max: u64) -> (u32, u32) {
    if num == 0 && den == 0 {
        return (0, 0);
    }
    if num == 0 {
        return (0, 1);
    }
    if den == 0 {
        return (1, 0);
    }

    let mut a = num as u64;
    let mut b = den as u64;
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    let mut rn = (num as u64) / a;
    let mut rd = (den as u64) / a;

    if max > 0 && (rn > max || rd > max) {
        // Continued fraction best rational approximation bounded by `max`.
        let mut p0: u64 = 0;
        let mut p1: u64 = 1;
        let mut q0: u64 = 1;
        let mut q1: u64 = 0;
        let mut x = rn;
        let mut y = rd;
        while y != 0 {
            let k = x / y;
            let next_p = p1.saturating_mul(k).saturating_add(p0);
            let next_q = q1.saturating_mul(k).saturating_add(q0);
            if next_p > max || next_q > max {
                let k_max_p = if p1 > 0 { (max - p0) / p1 } else { k };
                let k_max_q = if q1 > 0 { (max - q0) / q1 } else { k };
                let k_best = k_max_p.min(k_max_q);
                if k_best > 0 {
                    p1 = p1.saturating_mul(k_best).saturating_add(p0);
                    q1 = q1.saturating_mul(k_best).saturating_add(q0);
                }
                break;
            }
            p0 = p1;
            p1 = next_p;
            q0 = q1;
            q1 = next_q;
            let rem = x % y;
            x = y;
            y = rem;
        }
        rn = p1;
        rd = q1;
    }

    (rn as u32, rd as u32)
}

/// Parse an integer prefix using C `atoi`-like semantics (leading whitespace, optional sign, digits).
fn parse_c_atoi_u32(s: &str) -> u32 {
    let trimmed = s.trim_start();
    let mut neg = false;
    let mut chars = trimmed.chars().peekable();
    match chars.peek().copied() {
        Some('-') => {
            neg = true;
            chars.next();
        }
        Some('+') => {
            chars.next();
        }
        _ => {}
    }
    let mut acc: i64 = 0;
    for ch in chars {
        if let Some(d) = ch.to_digit(10) {
            acc = acc.saturating_mul(10).saturating_add(d as i64);
        } else {
            break;
        }
    }
    if neg {
        acc = -acc;
    }
    acc as i32 as u32
}

/// Parse a `num:den` sample aspect ratio string into a reduced `(sar_num, sar_den)` pair.
pub fn parse_sar(sar: Option<&str>) -> Result<(u32, u32), &'static str> {
    match sar {
        Some(raw) if !raw.is_empty() => {
            if let Some((lhs, rhs)) = raw.split_once(':') {
                let num = parse_c_atoi_u32(lhs);
                let den = parse_c_atoi_u32(rhs);
                Ok(vlc_ureduce(num, den, 0))
            } else {
                Err("bad aspect ratio")
            }
        }
        _ => Ok((1, 1)),
    }
}

/// Video format description mirroring `video_format_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc(0),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            sar_num: 1,
            sar_den: 1,
        }
    }
}

impl VideoFormat {
    /// Check format equivalence matching `video_format_IsSimilar`.
    pub fn is_similar(&self, other: &Self) -> bool {
        self.chroma == other.chroma
            && self.width == other.width
            && self.height == other.height
            && self.visible_width == other.visible_width
            && self.visible_height == other.visible_height
            && self.sar_num == other.sar_num
            && self.sar_den == other.sar_den
    }
}

/// Elementary stream format mirroring `es_format_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
}

impl EsFormat {
    /// Initialize an ES format (`es_format_Init`).
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        let mut video = VideoFormat::default();
        if cat == EsCategory::Video {
            video.chroma = codec;
        }
        Self { cat, codec, video }
    }

    /// Initialize an ES format from a video format (`es_format_InitFromVideo`).
    pub fn init_from_video(video: &VideoFormat) -> Self {
        Self {
            cat: EsCategory::Video,
            codec: video.chroma,
            video: video.clone(),
        }
    }
}

/// Hardware/decoder device handle placeholder mirroring `vlc_decoder_device`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecoderDevice {
    pub id: u64,
    pub hw_enabled: bool,
}

/// Video context handle mirroring `vlc_video_context`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoContext {
    pub id: u64,
    pub device_id: Option<u64>,
}

/// Decoded/filtered video picture mirroring `picture_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub date: VlcTick,
    pub data: Vec<u8>,
}

impl Picture {
    /// Allocate a picture matching `picture_NewFromFormat`.
    pub fn new_from_format(format: &VideoFormat) -> Self {
        Self {
            format: format.clone(),
            date: VLC_TICK_INVALID,
            data: Vec::new(),
        }
    }
}

/// Picture FIFO queue mirroring `vlc_picture_chain_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PictureChain {
    queue: VecDeque<Picture>,
}

impl PictureChain {
    /// Initialize an empty picture chain (`vlc_picture_chain_Init`).
    pub fn new() -> Self {
        Self {
            queue: VecDeque::new(),
        }
    }

    /// Return `true` if no pictures are queued (`vlc_picture_chain_IsEmpty`).
    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// Pop the oldest picture (`vlc_picture_chain_PopFront`).
    pub fn pop_front(&mut self) -> Option<Picture> {
        self.queue.pop_front()
    }

    /// Push a picture to the back of the chain (`vlc_picture_chain_Append`).
    pub fn append(&mut self, pic: Picture) {
        self.queue.push_back(pic);
    }

    /// Return number of queued pictures.
    pub fn len(&self) -> usize {
        self.queue.len()
    }
}

/// Video filter chain mirroring `filter_chain_t`.
#[derive(Debug, Clone, Default)]
pub struct FilterChain {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub vctx: Option<VideoContext>,
    pub filters: Vec<String>,
    pub has_converter: bool,
    pub flush_count: usize,
}

impl FilterChain {
    /// Create a new video filter chain (`filter_chain_NewVideo`).
    pub fn new_video() -> Self {
        Self::default()
    }

    /// Reset input/output formats and clear configured filters (`filter_chain_Reset`).
    pub fn reset(&mut self, fmt_in: &EsFormat, vctx: Option<VideoContext>, fmt_out: &EsFormat) {
        self.fmt_in = fmt_in.clone();
        self.vctx = vctx;
        self.fmt_out = fmt_out.clone();
        self.filters.clear();
        self.has_converter = false;
    }

    /// Append a chroma/scale converter toward `target` (`filter_chain_AppendConverter`).
    pub fn append_converter(&mut self, target: &EsFormat) -> VlcResult<()> {
        if target.cat != EsCategory::Video {
            return Err(VlcError::InvalidArg("converter target must be video".into()));
        }
        if vlc_fourcc_get_chroma_description(target.video.chroma).is_none() {
            return Err(VlcError::Unsupported(format!(
                "unsupported chroma {}",
                target.video.chroma
            )));
        }
        self.fmt_out = target.clone();
        self.has_converter = true;
        Ok(())
    }

    /// Parse and append user filter chain string (`filter_chain_AppendFromString`).
    pub fn append_from_string(&mut self, config: &str) -> VlcResult<usize> {
        let mut added = 0usize;
        for token in config.split(':').map(str::trim).filter(|t| !t.is_empty()) {
            self.filters.push(token.to_string());
            added += 1;
        }
        Ok(added)
    }

    /// Flush buffered state in the filter chain (`filter_chain_VideoFlush`).
    pub fn video_flush(&mut self) {
        self.flush_count += 1;
    }

    /// Run a picture through the configured filter chain (`filter_chain_VideoFilter`).
    pub fn video_filter(&self, mut pic: Picture) -> Picture {
        if self.has_converter {
            pic.format = self.fmt_out.video.clone();
        }
        pic
    }
}

/// Trait abstracting a video decoder module loaded in `Add()` (`decoder_LoadModule` + `pf_decode`).
pub trait VideoDecoder: Send {
    /// Produce decoded pictures and optional output format update from an input `VlcFrame`.
    fn decode(&mut self, frame: &VlcFrame, fmt_in: &EsFormat) -> VlcResult<Vec<Picture>>;
}

/// Built-in passthrough video decoder for standalone stream operation and tests.
#[derive(Debug, Default)]
pub struct PassthroughVideoDecoder;

impl VideoDecoder for PassthroughVideoDecoder {
    fn decode(&mut self, frame: &VlcFrame, fmt_in: &EsFormat) -> VlcResult<Vec<Picture>> {
        let mut fmt = fmt_in.video.clone();
        if fmt.chroma.0 == 0 {
            fmt.chroma = if fmt_in.codec.0 != 0 {
                fmt_in.codec
            } else {
                VLC_CODEC_I420
            };
        }
        if fmt.sar_num == 0 {
            fmt.sar_num = 1;
        }
        if fmt.sar_den == 0 {
            fmt.sar_den = 1;
        }
        Ok(vec![Picture {
            format: fmt,
            date: frame.pts,
            data: frame.data.clone(),
        }])
    }
}

/// Bridged elementary stream slot shared between `mosaic_bridge` and `mosaic` (`bridged_es_t`).
#[derive(Debug, Clone)]
pub struct BridgedEs {
    pub fmt: EsFormat,
    pub pictures: PictureChain,
    pub b_empty: bool,
    pub id: String,
    pub alpha: i32,
    pub x: i32,
    pub y: i32,
}

/// Shared mosaic bridge table (`bridge_t` from `modules/spu/mosaic.h`).
#[derive(Debug, Clone, Default)]
pub struct MosaicBridge {
    pub es_list: Vec<BridgedEs>,
}

/// Thread-safe registry holding the optional `"mosaic-struct"` bridge (`VLC_MOSAIC_MUTEX`).
#[derive(Debug, Default)]
pub struct BridgeRegistry {
    bridge: Mutex<Option<MosaicBridge>>,
}

impl BridgeRegistry {
    /// Create a fresh isolated bridge registry.
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            bridge: Mutex::new(None),
        })
    }

    /// Snapshot the current bridge slots if present (`GetBridge`).
    pub fn snapshot(&self) -> Option<MosaicBridge> {
        self.bridge.lock().ok().and_then(|g| g.clone())
    }

    /// Pop the next picture from a bridge slot by mosaic stream `id`.
    pub fn pop_picture_by_id(&self, id: &str) -> Option<Picture> {
        let mut guard = self.bridge.lock().ok()?;
        let bridge = guard.as_mut()?;
        let slot = bridge
            .es_list
            .iter_mut()
            .find(|es| !es.b_empty && es.id == id)?;
        slot.pictures.pop_front()
    }
}

static GLOBAL_BRIDGE_REGISTRY: OnceLock<Arc<BridgeRegistry>> = OnceLock::new();

/// Access the process-wide mosaic bridge registry (`"mosaic-struct"` on libvlc).
pub fn global_bridge_registry() -> Arc<BridgeRegistry> {
    GLOBAL_BRIDGE_REGISTRY
        .get_or_init(|| BridgeRegistry::new())
        .clone()
}

/// Configuration options for opening a `mosaic-bridge` stream output.
#[derive(Debug, Clone)]
pub struct MosaicBridgeConfig {
    pub id: String,
    pub width: i32,
    pub height: i32,
    pub sar: Option<String>,
    pub chroma: Option<String>,
    pub vfilter: Option<String>,
    pub alpha: i32,
    pub x: i32,
    pub y: i32,
    pub hw_dec: bool,
}

impl Default for MosaicBridgeConfig {
    fn default() -> Self {
        Self {
            id: DEFAULT_ID.to_string(),
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            sar: Some(DEFAULT_SAR.to_string()),
            chroma: None,
            vfilter: None,
            alpha: DEFAULT_ALPHA,
            x: DEFAULT_X,
            y: DEFAULT_Y,
            hw_dec: false,
        }
    }
}

/// Mutable module state protected by `var_lock` (`sout_stream_sys_t`).
#[derive(Debug, Clone)]
pub struct MosaicBridgeSys {
    pub has_decoder: bool,
    pub height: i32,
    pub width: i32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub id: String,
    pub chroma: VlcFourcc,
    pub filters_config: Option<String>,
    pub alpha: i32,
    pub x: i32,
    pub y: i32,
    pub hw_dec: bool,
}

/// Per-ES decoder owner state (`struct decoder_owner`).
pub struct DecoderOwner {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub dec_dev: Option<DecoderDevice>,
    pub vctx: Option<VideoContext>,
    pub filters: FilterChain,
    pub need_filter_reset: bool,
    pub b_frame_drop_allowed: bool,
    pub es_index: usize,
    decoder: Box<dyn VideoDecoder>,
}

/// Stream output control queries (`sout_stream_query_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SoutControlQuery {
    IsSynchronous,
    Other(i32),
}

/// Stream output control responses.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SoutControlReply {
    IsSynchronous(bool),
}

/// Compute rescaled video format preserving aspect ratio (`ApplyRescale`).
///
/// Mirrors `mosaic_bridge.c` lines 328–358:
/// - If `sys.height == 0`, derives an even height from `sys.width` and SAR.
/// - If `sys.width == 0`, derives an even width from `sys.height` and SAR.
/// - If both are non-zero, overrides width, height, and SAR directly.
pub fn apply_rescale(
    dst: &mut VideoFormat,
    src: &VideoFormat,
    sys: &MosaicBridgeSys,
) -> VlcResult<()> {
    let src_den_h = (src.sar_den as u64).checked_mul(src.height as u64);
    if matches!(src_den_h, None | Some(0)) {
        return Err(VlcError::InvalidArg(
            "source sar_den and height must be non-zero for rescale".into(),
        ));
    }
    let dec_out_aspect = VOUT_ASPECT_FACTOR
        .saturating_mul(src.sar_num as u64)
        .saturating_mul(src.width as u64)
        / src_den_h.unwrap();

    if sys.height == 0 {
        if sys.width < 0 || sys.sar_den == 0 || dec_out_aspect == 0 {
            return Err(VlcError::InvalidArg(
                "invalid width, sar_den, or source aspect ratio".into(),
            ));
        }
        let target_w = sys.width as u64;
        let h = target_w
            .saturating_mul(VOUT_ASPECT_FACTOR)
            .saturating_mul(sys.sar_num as u64)
            / (sys.sar_den as u64)
            / dec_out_aspect;
        dst.width = target_w as u32;
        dst.height = (h as u32) & !0x1;
    } else if sys.width == 0 {
        if sys.height < 0 || sys.sar_num == 0 {
            return Err(VlcError::InvalidArg(
                "invalid height or target sar_num".into(),
            ));
        }
        let target_h = sys.height as u64;
        let w = target_h
            .saturating_mul(dec_out_aspect)
            .saturating_mul(sys.sar_den as u64)
            / (sys.sar_num as u64)
            / VOUT_ASPECT_FACTOR;
        dst.height = target_h as u32;
        dst.width = (w as u32) & !0x1;
    } else {
        if sys.width < 0 || sys.height < 0 {
            return Err(VlcError::InvalidArg(
                "target width and height must be non-negative".into(),
            ));
        }
        dst.width = sys.width as u32;
        dst.height = sys.height as u32;
        dst.sar_num = sys.sar_num;
        dst.sar_den = sys.sar_den;
    }

    dst.visible_width = dst.width;
    dst.visible_height = dst.height;
    Ok(())
}

/// Rebuild the decoder owner's filter chain (`ResetFilterChain`).
pub fn reset_filter_chain(owner: &mut DecoderOwner, sys: &MosaicBridgeSys) -> VlcResult<()> {
    let mut rescaled = EsFormat::init_from_video(&owner.fmt_out.video);
    rescaled.video.chroma = sys.chroma;
    rescaled.codec = sys.chroma;

    if sys.width != 0 || sys.height != 0 {
        apply_rescale(&mut rescaled.video, &owner.fmt_out.video, sys)?;
    }

    owner
        .filters
        .reset(&owner.fmt_out, owner.vctx.clone(), &rescaled);
    owner.filters.append_converter(&rescaled)?;

    if let Some(cfg) = sys.filters_config.as_deref() {
        owner.filters.append_from_string(cfg)?;
    }

    owner.need_filter_reset = false;
    Ok(())
}

/// Mosaic bridge stream output instance (`sout_stream_t` with `sout_stream_sys_t`).
pub struct MosaicBridgeStream {
    sys: Mutex<MosaicBridgeSys>,
    owner: Mutex<Option<DecoderOwner>>,
    registry: Arc<BridgeRegistry>,
}

impl MosaicBridgeStream {
    /// Open a `mosaic-bridge` stream output using the global bridge registry (`Open`).
    pub fn open(config: MosaicBridgeConfig) -> VlcResult<Self> {
        Self::open_with_registry(config, global_bridge_registry())
    }

    /// Open a `mosaic-bridge` stream output bound to a specific `BridgeRegistry`.
    pub fn open_with_registry(
        config: MosaicBridgeConfig,
        registry: Arc<BridgeRegistry>,
    ) -> VlcResult<Self> {
        let (sar_num, sar_den) = match parse_sar(config.sar.as_deref()) {
            Ok(pair) => pair,
            Err(_) => (1, 1),
        };

        let mut chroma = VLC_CODEC_I420;
        if let Some(ref cstr) = config.chroma {
            let bytes = cstr.as_bytes();
            if bytes.len() >= 4 {
                let candidate = VlcFourcc::from_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                if vlc_fourcc_get_chroma_description(candidate).is_none() {
                    return Err(VlcError::InvalidArg(format!("Unknown chroma: {cstr}")));
                }
                chroma = candidate;
            }
        }

        let filters_config = config.vfilter.filter(|s| !s.is_empty());
        let alpha = config.alpha.clamp(ALPHA_MIN, ALPHA_MAX);

        let sys = MosaicBridgeSys {
            has_decoder: false,
            height: config.height,
            width: config.width,
            sar_num,
            sar_den,
            id: config.id,
            chroma,
            filters_config,
            alpha,
            x: config.x,
            y: config.y,
            hw_dec: config.hw_dec,
        };

        Ok(Self {
            sys: Mutex::new(sys),
            owner: Mutex::new(None),
            registry,
        })
    }

    /// Read a snapshot of the current `MosaicBridgeSys` configuration.
    pub fn sys_snapshot(&self) -> VlcResult<MosaicBridgeSys> {
        self.sys
            .lock()
            .map(|g| g.clone())
            .map_err(|_| VlcError::Generic("var_lock poisoned".into()))
    }

    /// Access the underlying `BridgeRegistry`.
    pub fn registry(&self) -> &Arc<BridgeRegistry> {
        &self.registry
    }

    /// Handle stream output control queries (`Control`).
    pub fn control(&self, query: SoutControlQuery) -> VlcResult<SoutControlReply> {
        match query {
            SoutControlQuery::IsSynchronous => Ok(SoutControlReply::IsSynchronous(true)),
            SoutControlQuery::Other(q) => {
                Err(VlcError::Generic(format!("unsupported control query {q}")))
            }
        }
    }

    /// Flush the video filter chain for the active ES (`Flush`).
    pub fn flush(&self) -> VlcResult<()> {
        let mut owner_guard = self
            .owner
            .lock()
            .map_err(|_| VlcError::Generic("owner lock poisoned".into()))?;
        if let Some(owner) = owner_guard.as_mut() {
            owner.filters.video_flush();
        }
        Ok(())
    }

    /// Add a video elementary stream using the default `PassthroughVideoDecoder` (`Add`).
    pub fn add(&self, fmt: &EsFormat, es_id: Option<&str>) -> VlcResult<usize> {
        self.add_with_decoder(fmt, es_id, Box::new(PassthroughVideoDecoder))
    }

    /// Add a video elementary stream with a custom `VideoDecoder` (`Add`).
    ///
    /// Returns the assigned slot index in `MosaicBridge::es_list`.
    pub fn add_with_decoder(
        &self,
        fmt: &EsFormat,
        _es_id: Option<&str>,
        decoder: Box<dyn VideoDecoder>,
    ) -> VlcResult<usize> {
        if fmt.cat != EsCategory::Video {
            return Err(VlcError::Unsupported(
                "mosaic-bridge only accepts video elementary streams".into(),
            ));
        }

        // Lock ordering: bridge_lock -> var_lock -> owner_lock.
        let mut bridge_guard = self
            .registry
            .bridge
            .lock()
            .map_err(|_| VlcError::Generic("mosaic mutex poisoned".into()))?;
        let mut sys_guard = self
            .sys
            .lock()
            .map_err(|_| VlcError::Generic("var_lock poisoned".into()))?;
        let mut owner_guard = self
            .owner
            .lock()
            .map_err(|_| VlcError::Generic("owner lock poisoned".into()))?;

        if sys_guard.has_decoder || owner_guard.is_some() {
            return Err(VlcError::Generic(
                "mosaic-bridge already has an active video stream".into(),
            ));
        }

        let bridge = bridge_guard.get_or_insert_with(MosaicBridge::default);

        let slot_idx = bridge
            .es_list
            .iter()
            .position(|es| es.b_empty)
            .unwrap_or_else(|| {
                bridge.es_list.push(BridgedEs {
                    fmt: EsFormat::default(),
                    pictures: PictureChain::new(),
                    b_empty: true,
                    id: String::new(),
                    alpha: DEFAULT_ALPHA,
                    x: DEFAULT_X,
                    y: DEFAULT_Y,
                });
                bridge.es_list.len() - 1
            });

        let slot = &mut bridge.es_list[slot_idx];
        slot.alpha = sys_guard.alpha;
        slot.x = sys_guard.x;
        slot.y = sys_guard.y;
        slot.id = sys_guard.id.clone();
        slot.pictures = PictureChain::new();
        slot.b_empty = false;

        sys_guard.has_decoder = true;

        *owner_guard = Some(DecoderOwner {
            fmt_in: fmt.clone(),
            fmt_out: EsFormat::init(EsCategory::Video, VlcFourcc(0)),
            dec_dev: None,
            vctx: None,
            filters: FilterChain::new_video(),
            need_filter_reset: true,
            b_frame_drop_allowed: true,
            es_index: slot_idx,
            decoder,
        });

        Ok(slot_idx)
    }

    /// Remove the active elementary stream and release bridge slot / decoder (`Del`).
    pub fn del(&self) -> VlcResult<()> {
        let mut bridge_guard = self
            .registry
            .bridge
            .lock()
            .map_err(|_| VlcError::Generic("mosaic mutex poisoned".into()))?;
        let mut sys_guard = self
            .sys
            .lock()
            .map_err(|_| VlcError::Generic("var_lock poisoned".into()))?;
        let mut owner_guard = self
            .owner
            .lock()
            .map_err(|_| VlcError::Generic("owner lock poisoned".into()))?;

        let owner = owner_guard
            .take()
            .ok_or_else(|| VlcError::Generic("no active stream to delete".into()))?;

        if let Some(bridge) = bridge_guard.as_mut() {
            if let Some(slot) = bridge.es_list.get_mut(owner.es_index) {
                slot.b_empty = true;
                while slot.pictures.pop_front().is_some() {}
            }
            let all_empty = bridge.es_list.iter().all(|es| es.b_empty);
            if all_empty {
                *bridge_guard = None;
            }
        }

        sys_guard.has_decoder = false;
        Ok(())
    }

    /// Update decoder output format and reset filter chain if format or vctx changed (`video_update_format_decoder`).
    pub fn video_update_format_decoder(
        &self,
        new_fmt_out: &EsFormat,
        vctx: Option<VideoContext>,
    ) -> VlcResult<()> {
        let sys_guard = self
            .sys
            .lock()
            .map_err(|_| VlcError::Generic("var_lock poisoned".into()))?;
        let mut owner_guard = self
            .owner
            .lock()
            .map_err(|_| VlcError::Generic("owner lock poisoned".into()))?;
        let owner = owner_guard
            .as_mut()
            .ok_or_else(|| VlcError::Generic("no active decoder owner".into()))?;

        if owner.fmt_out.video.is_similar(&new_fmt_out.video) && owner.vctx == vctx {
            return Ok(());
        }

        owner.fmt_out = new_fmt_out.clone();
        owner.vctx = vctx;
        reset_filter_chain(owner, &sys_guard)
    }

    /// Hold or lazily create the decoder device (`MosaicHoldDecoderDevice` / `video_get_decoder_device`).
    pub fn get_decoder_device(&self) -> VlcResult<Option<DecoderDevice>> {
        let sys_guard = self
            .sys
            .lock()
            .map_err(|_| VlcError::Generic("var_lock poisoned".into()))?;
        if !sys_guard.hw_dec {
            return Ok(None);
        }
        let mut owner_guard = self
            .owner
            .lock()
            .map_err(|_| VlcError::Generic("owner lock poisoned".into()))?;
        let owner = owner_guard
            .as_mut()
            .ok_or_else(|| VlcError::Generic("no active decoder owner".into()))?;

        if owner.dec_dev.is_none() {
            owner.dec_dev = Some(DecoderDevice {
                id: owner.es_index as u64 + 1,
                hw_enabled: true,
            });
        }
        Ok(owner.dec_dev.clone())
    }

    /// Decode an incoming frame, update/filter pictures, and push them into the mosaic bridge (`Send` + `decoder_queue_video`).
    pub fn send(&self, frame: &VlcFrame) -> VlcResult<usize> {
        let pictures = {
            let mut owner_guard = self
                .owner
                .lock()
                .map_err(|_| VlcError::Generic("owner lock poisoned".into()))?;
            let owner = owner_guard
                .as_mut()
                .ok_or_else(|| VlcError::Generic("no active decoder owner".into()))?;
            owner.decoder.decode(frame, &owner.fmt_in)?
        };

        let mut queued = 0usize;
        for pic in pictures {
            // Update output format from picture if needed (matching decoder update_format flow).
            let pic_es_fmt = EsFormat::init_from_video(&pic.format);
            self.video_update_format_decoder(&pic_es_fmt, None)?;

            let filtered = {
                let sys_guard = self
                    .sys
                    .lock()
                    .map_err(|_| VlcError::Generic("var_lock poisoned".into()))?;
                let mut owner_guard = self
                    .owner
                    .lock()
                    .map_err(|_| VlcError::Generic("owner lock poisoned".into()))?;
                let owner = owner_guard
                    .as_mut()
                    .ok_or_else(|| VlcError::Generic("no active decoder owner".into()))?;

                if owner.need_filter_reset {
                    reset_filter_chain(owner, &sys_guard)?;
                }
                owner.filters.video_filter(pic)
            };

            let es_index = {
                let owner_guard = self
                    .owner
                    .lock()
                    .map_err(|_| VlcError::Generic("owner lock poisoned".into()))?;
                owner_guard
                    .as_ref()
                    .map(|o| o.es_index)
                    .ok_or_else(|| VlcError::Generic("no active decoder owner".into()))?
            };

            let mut bridge_guard = self
                .registry
                .bridge
                .lock()
                .map_err(|_| VlcError::Generic("mosaic mutex poisoned".into()))?;
            if let Some(bridge) = bridge_guard.as_mut() {
                if let Some(slot) = bridge.es_list.get_mut(es_index) {
                    slot.pictures.append(filtered);
                    queued += 1;
                }
            }
        }

        Ok(queued)
    }

    /// Dynamic callback updating output height (`HeightCallback`).
    pub fn set_height(&self, new_height: i32) -> VlcResult<()> {
        let mut sys_guard = self
            .sys
            .lock()
            .map_err(|_| VlcError::Generic("var_lock poisoned".into()))?;
        let mut owner_guard = self
            .owner
            .lock()
            .map_err(|_| VlcError::Generic("owner lock poisoned".into()))?;
        if sys_guard.height != new_height {
            if let Some(owner) = owner_guard.as_mut() {
                owner.need_filter_reset = true;
            }
        }
        sys_guard.height = new_height;
        Ok(())
    }

    /// Dynamic callback updating output width (`WidthCallback`).
    pub fn set_width(&self, new_width: i32) -> VlcResult<()> {
        let mut sys_guard = self
            .sys
            .lock()
            .map_err(|_| VlcError::Generic("var_lock poisoned".into()))?;
        let mut owner_guard = self
            .owner
            .lock()
            .map_err(|_| VlcError::Generic("owner lock poisoned".into()))?;
        if sys_guard.width != new_width {
            if let Some(owner) = owner_guard.as_mut() {
                owner.need_filter_reset = true;
            }
        }
        sys_guard.width = new_width;
        Ok(())
    }

    /// Dynamic callback updating picture alpha transparency (`alphaCallback`).
    pub fn set_alpha(&self, new_alpha: i32) -> VlcResult<()> {
        let mut bridge_guard = self
            .registry
            .bridge
            .lock()
            .map_err(|_| VlcError::Generic("mosaic mutex poisoned".into()))?;
        let mut sys_guard = self
            .sys
            .lock()
            .map_err(|_| VlcError::Generic("var_lock poisoned".into()))?;
        let owner_guard = self
            .owner
            .lock()
            .map_err(|_| VlcError::Generic("owner lock poisoned".into()))?;

        sys_guard.alpha = new_alpha;
        if let (Some(owner), Some(bridge)) = (owner_guard.as_ref(), bridge_guard.as_mut()) {
            if let Some(slot) = bridge.es_list.get_mut(owner.es_index) {
                slot.alpha = new_alpha;
            }
        }
        Ok(())
    }

    /// Dynamic callback updating mosaic X offset (`xCallback`).
    pub fn set_x(&self, new_x: i32) -> VlcResult<()> {
        let mut bridge_guard = self
            .registry
            .bridge
            .lock()
            .map_err(|_| VlcError::Generic("mosaic mutex poisoned".into()))?;
        let mut sys_guard = self
            .sys
            .lock()
            .map_err(|_| VlcError::Generic("var_lock poisoned".into()))?;
        let owner_guard = self
            .owner
            .lock()
            .map_err(|_| VlcError::Generic("owner lock poisoned".into()))?;

        sys_guard.x = new_x;
        if let (Some(owner), Some(bridge)) = (owner_guard.as_ref(), bridge_guard.as_mut()) {
            if let Some(slot) = bridge.es_list.get_mut(owner.es_index) {
                slot.x = new_x;
            }
        }
        Ok(())
    }

    /// Dynamic callback updating mosaic Y offset (`yCallback`).
    pub fn set_y(&self, new_y: i32) -> VlcResult<()> {
        let mut bridge_guard = self
            .registry
            .bridge
            .lock()
            .map_err(|_| VlcError::Generic("mosaic mutex poisoned".into()))?;
        let mut sys_guard = self
            .sys
            .lock()
            .map_err(|_| VlcError::Generic("var_lock poisoned".into()))?;
        let owner_guard = self
            .owner
            .lock()
            .map_err(|_| VlcError::Generic("owner lock poisoned".into()))?;

        sys_guard.y = new_y;
        if let (Some(owner), Some(bridge)) = (owner_guard.as_ref(), bridge_guard.as_mut()) {
            if let Some(slot) = bridge.es_list.get_mut(owner.es_index) {
                slot.y = new_y;
            }
        }
        Ok(())
    }

    /// Close the stream output (`Close`). Cleans up any dangling active ES if still attached.
    pub fn close(self) -> VlcResult<()> {
        let has_owner = self
            .owner
            .lock()
            .map_err(|_| VlcError::Generic("owner lock poisoned".into()))?
            .is_some();
        if has_owner {
            self.del()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sar_parsing_and_chroma_validation() {
        assert_eq!(parse_sar(Some("16:12")), Ok((4, 3)));
        assert_eq!(parse_sar(Some("2:3")), Ok((2, 3)));
        assert!(parse_sar(Some("invalid")).is_err());
        assert_eq!(parse_sar(None), Ok((1, 1)));

        let reg = BridgeRegistry::new();
        let err = MosaicBridgeStream::open_with_registry(
            MosaicBridgeConfig {
                chroma: Some("XXXX".into()),
                ..Default::default()
            },
            reg.clone(),
        );
        assert!(matches!(err, Err(VlcError::InvalidArg(_))));

        let stream = MosaicBridgeStream::open_with_registry(
            MosaicBridgeConfig {
                id: "cam1".into(),
                sar: Some("6:4".into()),
                chroma: Some("YUVA".into()),
                ..Default::default()
            },
            reg,
        )
        .expect("valid mosaic bridge config should open");

        let sys = stream.sys_snapshot().unwrap();
        assert_eq!(sys.sar_num, 3);
        assert_eq!(sys.sar_den, 2);
        assert_eq!(sys.chroma, VlcFourcc::from_bytes(*b"YUVA"));
        assert_eq!(
            stream.control(SoutControlQuery::IsSynchronous),
            Ok(SoutControlReply::IsSynchronous(true))
        );
    }

    #[test]
    fn test_apply_rescale_aspect_preservation() {
        let src = VideoFormat {
            chroma: VLC_CODEC_I420,
            width: 1920,
            height: 1080,
            visible_width: 1920,
            visible_height: 1080,
            sar_num: 1,
            sar_den: 1,
        };

        // Width specified, height == 0 -> derive even height preserving 16:9.
        let mut sys = MosaicBridgeSys {
            has_decoder: false,
            height: 0,
            width: 640,
            sar_num: 1,
            sar_den: 1,
            id: "s1".into(),
            chroma: VLC_CODEC_I420,
            filters_config: None,
            alpha: 255,
            x: -1,
            y: -1,
            hw_dec: false,
        };
        let mut dst = src.clone();
        apply_rescale(&mut dst, &src, &sys).unwrap();
        assert_eq!(dst.width, 640);
        assert_eq!(dst.height, 360);
        assert_eq!(dst.height % 2, 0);

        // Height specified, width == 0 -> derive even width preserving 16:9.
        sys.width = 0;
        sys.height = 180;
        let mut dst2 = src.clone();
        apply_rescale(&mut dst2, &src, &sys).unwrap();
        assert_eq!(dst2.height, 180);
        assert_eq!(dst2.width, 320);
        assert_eq!(dst2.width % 2, 0);
    }

    #[test]
    fn test_stream_lifecycle_send_callbacks_and_del() {
        let reg = BridgeRegistry::new();
        let stream = MosaicBridgeStream::open_with_registry(
            MosaicBridgeConfig {
                id: "tile-a".into(),
                width: 320,
                height: 0,
                chroma: Some("YUVA".into()),
                vfilter: Some("alphamask:bluescreen".into()),
                alpha: 200,
                x: 10,
                y: 20,
                ..Default::default()
            },
            reg.clone(),
        )
        .unwrap();

        // Non-video ES must be rejected.
        let audio_fmt = EsFormat::init(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));
        assert!(stream.add(&audio_fmt, Some("a0")).is_err());

        let mut video_fmt = EsFormat::init(EsCategory::Video, VLC_CODEC_I420);
        video_fmt.video.width = 640;
        video_fmt.video.height = 360;
        video_fmt.video.visible_width = 640;
        video_fmt.video.visible_height = 360;

        let slot_idx = stream.add(&video_fmt, Some("v0")).unwrap();
        assert_eq!(slot_idx, 0);

        let mut frame = VlcFrame::new(vec![1, 2, 3, 4]);
        frame.pts = vlc_tick_from_ms(40);
        assert_eq!(stream.send(&frame).unwrap(), 1);

        // Dynamic parameter callbacks propagate to the active bridge slot and filter state.
        stream.set_alpha(128).unwrap();
        stream.set_x(50).unwrap();
        stream.set_y(60).unwrap();
        stream.set_width(160).unwrap();

        let snap = reg.snapshot().expect("bridge should exist while ES active");
        assert_eq!(snap.es_list[0].alpha, 128);
        assert_eq!(snap.es_list[0].x, 50);
        assert_eq!(snap.es_list[0].y, 60);
        assert_eq!(snap.es_list[0].pictures.len(), 1);

        let popped = reg.pop_picture_by_id("tile-a").unwrap();
        assert_eq!(popped.format.chroma, VlcFourcc::from_bytes(*b"YUVA"));
        assert_eq!(popped.format.width, 320);
        assert_eq!(popped.format.height, 180);

        // Next frame picks up the new width (160x90) after need_filter_reset.
        assert_eq!(stream.send(&frame).unwrap(), 1);
        let popped2 = reg.pop_picture_by_id("tile-a").unwrap();
        assert_eq!(popped2.format.width, 160);
        assert_eq!(popped2.format.height, 90);

        stream.flush().unwrap();
        stream.del().unwrap();
        assert!(
            reg.snapshot().is_none(),
            "last ES removal must destroy bridge"
        );
    }
}
