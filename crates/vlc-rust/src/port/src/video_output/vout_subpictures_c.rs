//! Pure-Rust port of `videolan/vlc` `src/video_output/vout_subpictures.c`
//! (Subpicture management, channel scheduling, region placement/scaling,
//! overlap resolution, palette/crop handling, and background prerendering).
//!
//! # Upstream Provenance
//! - Source file: `src/video_output/vout_subpictures.c` (~2518 LOC)
//! - Copyright (C) 2000-2019 VLC authors, VideoLAN and Videolabs SAS
//! - Authors: Vincent Seguin, Samuel Hocevar, Gildas Bazin
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!   / GNU General Public License v2.0 or later (`GPL-2.0-or-later`).

use std::cmp::Ordering;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

// ============================================================================
// Constants & FourCC Definitions
// ============================================================================

/// Maximum number of chromas tracked in the prerender chroma list (`SPU_CHROMALIST_COUNT`).
pub const SPU_CHROMALIST_COUNT: usize = 10;

/// Fixed-point denominator for subpicture scaling (`SCALE_UNIT`).
pub const SCALE_UNIT: u32 = 10_000;

/// Maximum valid VLC tick (`VLC_TICK_MAX`).
pub const VLC_TICK_MAX: VlcTick = i64::MAX;

/// Invalid subpicture channel identifier (`VOUT_SPU_CHANNEL_INVALID`).
pub const VOUT_SPU_CHANNEL_INVALID: isize = -1;
/// Default OSD subpicture channel (`VOUT_SPU_CHANNEL_OSD`), automatically cleared on put.
pub const VOUT_SPU_CHANNEL_OSD: usize = 0;
/// Horizontal slider OSD channel (`VOUT_SPU_CHANNEL_OSD_HSLIDER`).
pub const VOUT_SPU_CHANNEL_OSD_HSLIDER: usize = 1;
/// Vertical slider OSD channel (`VOUT_SPU_CHANNEL_OSD_VSLIDER`).
pub const VOUT_SPU_CHANNEL_OSD_VSLIDER: usize = 2;
/// Video fade OSD channel (`VOUT_SPU_CHANNEL_VIDEO_FADE`).
pub const VOUT_SPU_CHANNEL_VIDEO_FADE: usize = 3;
/// Number of reserved OSD channels (`VOUT_SPU_CHANNEL_OSD_COUNT`).
pub const VOUT_SPU_CHANNEL_OSD_COUNT: usize = 4;

/// Subpicture alignment flags (`SUBPICTURE_ALIGN_*`).
pub const SUBPICTURE_ALIGN_LEFT: i32 = 0x1;
pub const SUBPICTURE_ALIGN_RIGHT: i32 = 0x2;
pub const SUBPICTURE_ALIGN_TOP: i32 = 0x4;
pub const SUBPICTURE_ALIGN_BOTTOM: i32 = 0x8;
pub const SUBPICTURE_ALIGN_MASK: i32 =
    SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_RIGHT | SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_BOTTOM;

/// Text region flags (`VLC_SUBPIC_TEXT_FLAG_*`).
pub const VLC_SUBPIC_TEXT_FLAG_NO_REGION_BG: i32 = 1 << 4;
pub const VLC_SUBPIC_TEXT_FLAG_GRID_MODE: i32 = 1 << 5;
pub const VLC_SUBPIC_TEXT_FLAG_TEXT_NOT_BALANCED: i32 = 1 << 6;
pub const VLC_SUBPIC_TEXT_FLAG_IS_TEXT: i32 = 1 << 7;

/// Maximum number of entries in a video palette (`VIDEO_PALETTE_COLORS_MAX`).
pub const VIDEO_PALETTE_COLORS_MAX: usize = 256;

/// Palettized YUV 8-bit Y:U:V:A (`VLC_CODEC_YUVP`).
pub const VLC_CODEC_YUVP: VlcFourcc = VlcFourcc::from_bytes(*b"YUVP");
/// Planar YUV 4:4:4 Y:U:V:A (`VLC_CODEC_YUVA`).
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
/// Packed 32-bit RGBA (`VLC_CODEC_RGBA`).
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
/// Packed 32-bit ARGB (`VLC_CODEC_ARGB`).
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
/// Packed 32-bit BGRA (`VLC_CODEC_BGRA`).
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
/// Packed 32-bit ABGR (`VLC_CODEC_ABGR`).
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");

/// Default fallback chroma list when the destination format is YUV.
pub const CHROMA_LIST_DEFAULT_YUV: [VlcFourcc; 6] = [
    VLC_CODEC_YUVA,
    VLC_CODEC_RGBA,
    VLC_CODEC_ARGB,
    VLC_CODEC_BGRA,
    VLC_CODEC_ABGR,
    VLC_CODEC_YUVP,
];

/// Default fallback chroma list when the destination format is RGB.
pub const CHROMA_LIST_DEFAULT_RGB: [VlcFourcc; 6] = [
    VLC_CODEC_RGBA,
    VLC_CODEC_ARGB,
    VLC_CODEC_BGRA,
    VLC_CODEC_ABGR,
    VLC_CODEC_YUVA,
    VLC_CODEC_YUVP,
];

// ============================================================================
// Core Enums & Video Format Types
// ============================================================================

/// Video output / subpicture channel priority order (`enum vlc_vout_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVoutOrder {
    #[default]
    None,
    Primary,
    Secondary,
}

/// Video color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt2020,
    DciP3,
    Fcc1953,
}

impl VideoColorPrimaries {
    pub const SRGB: Self = Self::Bt709;
}

/// Video transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef,
    Linear,
    Srgb,
    Bt470Bg,
    Bt470M,
    Bt709,
    SmpteSt2084,
    Smpte240,
    Hlg,
}

/// Video color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

impl VideoColorSpace {
    pub const SRGB: Self = Self::Bt709;
}

/// Video color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// Video picture orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    LeftTop,
    LeftBottom,
    RightTop,
    RightBottom,
}

/// Video multiview mode (`video_multiview_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoMultiviewMode {
    #[default]
    Mode2D,
    StereoSbs,
    StereoTb,
    StereoRow,
    StereoCol,
    StereoFrame,
    StereoCheckerboard,
}

/// Video palette (`video_palette_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoPalette {
    pub entries: usize,
    pub palette: [[u8; 4]; VIDEO_PALETTE_COLORS_MAX],
}

impl Default for VideoPalette {
    fn default() -> Self {
        Self {
            entries: 0,
            palette: [[0u8; 4]; VIDEO_PALETTE_COLORS_MAX],
        }
    }
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub palette: Option<VideoPalette>,
    pub orientation: VideoOrientation,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
    pub multiview_mode: VideoMultiviewMode,
}

impl VideoFormat {
    /// Initializes a `VideoFormat` with the given chroma (`video_format_Init`).
    pub fn init(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            ..Self::default()
        }
    }

    /// Checks whether two formats are similar (`video_format_IsSimilar`).
    pub fn is_similar(&self, other: &Self) -> bool {
        if self.chroma != other.chroma {
            return false;
        }
        if self.width != other.width
            || self.height != other.height
            || self.visible_width != other.visible_width
            || self.visible_height != other.visible_height
            || self.x_offset != other.x_offset
            || self.y_offset != other.y_offset
        {
            return false;
        }
        if (self.sar_num as u64).saturating_mul(other.sar_den as u64)
            != (other.sar_num as u64).saturating_mul(self.sar_den as u64)
        {
            return false;
        }
        if self.orientation != other.orientation || self.multiview_mode != other.multiview_mode {
            return false;
        }
        true
    }
}

/// Returns `true` if `fcc` represents a YUV pixel format (`vlc_fourcc_IsYUV`).
pub fn vlc_fourcc_is_yuv(fcc: VlcFourcc) -> bool {
    matches!(
        &fcc.to_bytes(),
        b"I410"
            | b"I411"
            | b"YV12"
            | b"I420"
            | b"I09L"
            | b"I09B"
            | b"I0AL"
            | b"I0AB"
            | b"I0CL"
            | b"I0CB"
            | b"I0FL"
            | b"I0FB"
            | b"I422"
            | b"I29L"
            | b"I29B"
            | b"I2AL"
            | b"I2AB"
            | b"I2CL"
            | b"I2CB"
            | b"I2FL"
            | b"I2FB"
            | b"I440"
            | b"I444"
            | b"I49L"
            | b"I49B"
            | b"I4AL"
            | b"I4AB"
            | b"I4CL"
            | b"I4CB"
            | b"I4FL"
            | b"I4FB"
            | b"YUVP"
            | b"YUVA"
            | b"I42A"
            | b"I40A"
            | b"YA0L"
            | b"YA0B"
            | b"YA2L"
            | b"YA2B"
            | b"NV12"
            | b"NV21"
            | b"NV16"
            | b"NV61"
            | b"NV24"
            | b"NV42"
            | b"P010"
            | b"P012"
            | b"P016"
            | b"P210"
            | b"P410"
            | b"yuv4"
            | b"UYVY"
            | b"VYUY"
            | b"YUY2"
            | b"yuv2"
            | b"YVYU"
            | b"Y211"
            | b"cyuv"
            | b"v210"
            | b"v308"
            | b"v408"
            | b"v410"
            | b"r420"
            | b"Y210"
            | b"Y212"
            | b"Y410"
            | b"Y412"
            | b"VUYA"
            | b"VUYX"
    )
}

/// Video placement rectangle (`vout_display_place_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// DVD/menu subpicture highlight crop & forced palette (`vlc_spu_highlight_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcSpuHighlight {
    pub x_start: i32,
    pub x_end: i32,
    pub y_start: i32,
    pub y_end: i32,
    pub palette: VideoPalette,
}

/// Active highlight crop rectangle.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SpuCrop {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

// ============================================================================
// Picture, Subpicture Region, and Rendered Output Types
// ============================================================================

/// Picture buffer (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Picture {
    pub format: VideoFormat,
    pub data: Vec<u8>,
}

impl Picture {
    pub fn new(format: VideoFormat) -> Self {
        Self {
            format,
            data: Vec::new(),
        }
    }

    pub fn with_data(format: VideoFormat, data: Vec<u8>) -> Self {
        Self { format, data }
    }
}

/// Cached scaled/chroma-converted picture attached to a `SubpictureRegion`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SubpictureRegionCache {
    pub format: VideoFormat,
    pub picture: Picture,
}

/// Video subtitle or OSD region (`subpicture_region_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SubpictureRegion {
    /// Stable region identity (replaces raw pointer equality in `subtitle_position_cache`).
    pub id: u64,
    pub fmt: VideoFormat,
    pub picture: Option<Picture>,
    pub b_absolute: bool,
    pub b_in_window: bool,
    pub x: i32,
    pub y: i32,
    pub align: i32,
    pub alpha: i32,
    pub text: Option<String>,
    pub text_flags: i32,
    pub max_width: i32,
    pub max_height: i32,
    pub cache: Option<SubpictureRegionCache>,
}

impl Default for SubpictureRegion {
    fn default() -> Self {
        Self {
            id: 0,
            fmt: VideoFormat::default(),
            picture: None,
            b_absolute: false,
            b_in_window: false,
            x: 0,
            y: 0,
            align: 0,
            alpha: 0xff,
            text: None,
            text_flags: 0,
            max_width: 0,
            max_height: 0,
            cache: None,
        }
    }
}

impl SubpictureRegion {
    /// Creates a new graphic region (`subpicture_region_New`).
    pub fn new_picture(id: u64, mut fmt: VideoFormat, picture: Picture) -> Self {
        if fmt.transfer == VideoTransferFunc::Undef {
            fmt.transfer = VideoTransferFunc::Srgb;
        }
        if fmt.primaries == VideoColorPrimaries::Undef {
            fmt.primaries = VideoColorPrimaries::SRGB;
        }
        if fmt.space == VideoColorSpace::Undef {
            fmt.space = VideoColorSpace::SRGB;
        }
        if fmt.color_range == VideoColorRange::Undef {
            fmt.color_range = VideoColorRange::Full;
        }
        Self {
            id,
            fmt,
            picture: Some(picture),
            alpha: 0xff,
            ..Self::default()
        }
    }

    /// Creates a new text region (`subpicture_region_NewText`).
    pub fn new_text(id: u64, text: impl Into<String>) -> Self {
        let mut fmt = VideoFormat::init(VlcFourcc(0));
        fmt.transfer = VideoTransferFunc::Srgb;
        fmt.primaries = VideoColorPrimaries::SRGB;
        fmt.space = VideoColorSpace::SRGB;
        fmt.color_range = VideoColorRange::Full;
        Self {
            id,
            fmt,
            text: Some(text.into()),
            text_flags: VLC_SUBPIC_TEXT_FLAG_IS_TEXT,
            alpha: 0xff,
            ..Self::default()
        }
    }

    /// Returns `true` if the region is text-based (`subpicture_region_IsText`).
    pub fn is_text(&self) -> bool {
        (self.text_flags & VLC_SUBPIC_TEXT_FLAG_IS_TEXT) != 0
    }

    /// Ensures rendered text regions default to sRGB / full range (`region_FixFmt`).
    pub fn fix_fmt(&mut self) {
        if self.fmt.transfer == VideoTransferFunc::Undef {
            self.fmt.transfer = VideoTransferFunc::Srgb;
        }
        if self.fmt.primaries == VideoColorPrimaries::Undef {
            self.fmt.primaries = VideoColorPrimaries::SRGB;
        }
        if self.fmt.space == VideoColorSpace::Undef {
            self.fmt.space = VideoColorSpace::SRGB;
        }
        if self.fmt.color_range == VideoColorRange::Undef {
            self.fmt.color_range = VideoColorRange::Full;
        }
        if let Some(pic) = self.picture.as_mut() {
            if pic.format.transfer == VideoTransferFunc::Undef {
                pic.format.transfer = VideoTransferFunc::Srgb;
            }
            if pic.format.primaries == VideoColorPrimaries::Undef {
                pic.format.primaries = VideoColorPrimaries::SRGB;
            }
            if pic.format.space == VideoColorSpace::Undef {
                pic.format.space = VideoColorSpace::SRGB;
            }
            if pic.format.color_range == VideoColorRange::Undef {
                pic.format.color_range = VideoColorRange::Full;
            }
        }
    }

    pub fn cache_is_valid(&self) -> bool {
        self.cache
            .as_ref()
            .is_some_and(|c| c.format.chroma.0 != 0)
    }

    pub fn cache_format(&self) -> Option<&VideoFormat> {
        self.cache.as_ref().map(|c| &c.format)
    }

    pub fn cache_picture(&self) -> Option<&Picture> {
        self.cache.as_ref().map(|c| &c.picture)
    }

    pub fn cache_invalidate(&mut self) {
        self.cache = None;
    }

    pub fn cache_assign(&mut self, picture: Picture) {
        let format = picture.format.clone();
        self.cache = Some(SubpictureRegionCache { format, picture });
    }
}

/// A rendered region ready for compositing (`struct subpicture_region_rendered`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SubpictureRegionRendered {
    pub picture: Picture,
    pub place: VoutDisplayPlace,
    pub alpha: i32,
}

/// Final rendered subpicture output (`vlc_render_subpicture`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcRenderSubpicture {
    pub regions: Vec<SubpictureRegionRendered>,
    pub order: i64,
}

/// Snapshot passed to dynamic subpicture updaters (`vlc_spu_updater_configuration`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SpuUpdaterState {
    pub video_src: VideoFormat,
    pub video_dst: VideoFormat,
    pub display_width: u32,
    pub display_height: u32,
}

/// Configuration passed to [`SpuUpdater::update`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SpuUpdaterConfig {
    pub current: SpuUpdaterState,
    pub previous: Option<SpuUpdaterState>,
    pub pts: VlcTick,
}

/// Dynamic subpicture updater interface (`subpicture_updater_t`).
pub trait SpuUpdater: Send + Sync {
    fn update(&self, subpic: &mut Subpicture, cfg: &SpuUpdaterConfig);
}

/// Video subtitle or OSD unit (`subpicture_t`).
pub struct Subpicture {
    pub channel: isize,
    pub order: i64,
    pub regions: Vec<SubpictureRegion>,
    pub start: VlcTick,
    pub stop: VlcTick,
    pub b_ephemer: bool,
    pub b_fade: bool,
    pub b_subtitle: bool,
    pub original_picture_width: u32,
    pub original_picture_height: u32,
    pub alpha: i32,
    pub updater: Option<Arc<dyn SpuUpdater>>,
    prev_updater_state: Option<SpuUpdaterState>,
}

impl Clone for Subpicture {
    fn clone(&self) -> Self {
        Self {
            channel: self.channel,
            order: self.order,
            regions: self.regions.clone(),
            start: self.start,
            stop: self.stop,
            b_ephemer: self.b_ephemer,
            b_fade: self.b_fade,
            b_subtitle: self.b_subtitle,
            original_picture_width: self.original_picture_width,
            original_picture_height: self.original_picture_height,
            alpha: self.alpha,
            updater: self.updater.clone(),
            prev_updater_state: self.prev_updater_state.clone(),
        }
    }
}

impl Default for Subpicture {
    fn default() -> Self {
        Self {
            channel: VOUT_SPU_CHANNEL_INVALID,
            order: 0,
            regions: Vec::new(),
            start: VLC_TICK_INVALID,
            stop: VLC_TICK_INVALID,
            b_ephemer: false,
            b_fade: false,
            b_subtitle: false,
            original_picture_width: 0,
            original_picture_height: 0,
            alpha: 0xff,
            updater: None,
            prev_updater_state: None,
        }
    }
}

impl Subpicture {
    pub fn new(channel: isize) -> Self {
        Self {
            channel,
            ..Self::default()
        }
    }

    /// Invokes the attached updater if present and records format state (`subpicture_Update`).
    pub fn update(
        &mut self,
        fmt_src: &VideoFormat,
        fmt_dst: &VideoFormat,
        display_width: u32,
        display_height: u32,
        ts: VlcTick,
    ) {
        let Some(updater) = self.updater.clone() else {
            return;
        };
        let current = SpuUpdaterState {
            video_src: fmt_src.clone(),
            video_dst: fmt_dst.clone(),
            display_width,
            display_height,
        };
        let cfg = SpuUpdaterConfig {
            current: current.clone(),
            previous: self.prev_updater_state.clone(),
            pts: ts,
        };
        updater.update(self, &cfg);
        self.prev_updater_state = Some(current);
    }
}

// ============================================================================
// Trait Abstractions for Clock, Text Renderer, Scaler, Filters, and Sources
// ============================================================================

/// Subpicture clock conversion interface (`vlc_clock_t`).
pub trait SpuClock: Send + Sync {
    fn convert_to_system(&self, system_now: VlcTick, ts: VlcTick, rate: f32) -> VlcTick;
    fn set_delay(&mut self, delay: VlcTick);
    fn reset(&mut self);
}

/// Simple linear SPU clock for testing and standalone pipelines.
#[derive(Debug, Copy, Clone)]
pub struct LinearSpuClock {
    pub system_offset: VlcTick,
    pub delay: VlcTick,
}

impl LinearSpuClock {
    pub const fn new(system_offset: VlcTick) -> Self {
        Self {
            system_offset,
            delay: 0,
        }
    }
}

impl SpuClock for LinearSpuClock {
    fn convert_to_system(&self, _system_now: VlcTick, ts: VlcTick, rate: f32) -> VlcTick {
        let safe_rate = if rate > 0.0 { rate as f64 } else { 1.0 };
        let scaled = ((ts as f64) / safe_rate).round() as i64;
        scaled
            .saturating_add(self.system_offset)
            .saturating_add(self.delay)
    }

    fn set_delay(&mut self, delay: VlcTick) {
        self.delay = delay;
    }

    fn reset(&mut self) {}
}

/// Text-to-picture renderer (`filter_t` `"text renderer"`).
pub trait SpuTextRenderer: Send {
    fn render(
        &mut self,
        region: &SubpictureRegion,
        output_width: u32,
        output_height: u32,
        chroma_list: &[VlcFourcc],
    ) -> Option<SubpictureRegion>;
}

/// Video converter / scaler (`filter_t` `"video converter"`).
pub trait SpuVideoFilter: Send {
    fn filter_video(
        &mut self,
        fmt_in: &VideoFormat,
        fmt_out: &VideoFormat,
        picture: Picture,
    ) -> Option<Picture>;
}

/// Subpicture filter stage (`filter_t` `"sub filter"`).
pub trait SpuSubFilter: Send {
    fn filter_sub(&mut self, subpic: Subpicture) -> Option<Subpicture>;
}

/// Subpicture source generator (`filter_t` `"sub source"`).
pub trait SpuSubSource: Send {
    fn channel(&self) -> isize;
    fn source_sub(&mut self, display_date: VlcTick) -> Option<Subpicture>;
}

/// Optional factory for resolving `"sub filter"` / `"sub source"` chain strings.
pub trait SpuChainFactory: Send + Sync {
    fn create_sub_filters(&self, chain_desc: &str) -> Vec<Box<dyn SpuSubFilter>>;
    fn create_sub_sources(
        &self,
        chain_desc: &str,
        channels: &[isize],
    ) -> Vec<Box<dyn SpuSubSource>>;
    fn count_sub_sources(&self, chain_desc: &str) -> usize {
        chain_desc
            .split(':')
            .filter(|s| !s.trim().is_empty())
            .count()
    }
}

/// Diagnostic log entry emitted by `SpuUnit`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SpuLogMessage {
    pub level: &'static str,
    pub message: String,
}

// ============================================================================
// Rational Reduction, Scaling, and Area Geometry Helpers
// ============================================================================

/// Reduces a rational fraction `num / den` so neither component exceeds `max`
/// (`vlc_ureduce` from `src/extras/libc.c`). Returns `true` when exact.
pub fn vlc_ureduce(mut num: u64, mut den: u64, mut max: u64) -> (u32, u32, bool) {
    if den == 0 {
        return (0, 1, true);
    }

    let mut gcd = num;
    let mut b = den;
    while b != 0 {
        let r = gcd % b;
        gcd = b;
        b = r;
    }
    if gcd > 0 {
        num /= gcd;
        den /= gcd;
    }

    if max == 0 || max > u32::MAX as u64 {
        max = u32::MAX as u64;
    }

    let mut exact = true;
    if num > max || den > max {
        let (mut a0_num, mut a0_den) = (0u64, 1u64);
        let (mut a1_num, mut a1_den) = (1u64, 0u64);
        exact = false;

        loop {
            let mut x = num / den;
            if x > max {
                break;
            }
            let a2n = x.saturating_mul(a1_num).saturating_add(a0_num);
            let a2d = x.saturating_mul(a1_den).saturating_add(a0_den);
            if a2n > max || a2d > max {
                break;
            }

            num %= den;
            a0_num = a1_num;
            a0_den = a1_den;
            a1_num = a2n;
            a1_den = a2d;
            if num == 0 {
                break;
            }
            x = num;
            num = den;
            den = x;
        }

        num = a1_num;
        den = a1_den;
        if den == 0 {
            num = max;
            den = 1;
        }
    }

    (num as u32, den as u32, exact)
}

/// Fixed-point subpicture scale (`spu_scale_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SpuScale {
    pub w: u32,
    pub h: u32,
}

impl Default for SpuScale {
    fn default() -> Self {
        Self::unit()
    }
}

impl SpuScale {
    /// Creates a scale, defaulting zero components to `SCALE_UNIT` (`spu_scale_create`).
    pub const fn create(w: u32, h: u32) -> Self {
        Self {
            w: if w == 0 { SCALE_UNIT } else { w },
            h: if h == 0 { SCALE_UNIT } else { h },
        }
    }

    /// Identity scale `(SCALE_UNIT, SCALE_UNIT)` (`spu_scale_unit`).
    pub const fn unit() -> Self {
        Self {
            w: SCALE_UNIT,
            h: SCALE_UNIT,
        }
    }

    /// Creates a scale from rational numerator/denominator pairs (`spu_scale_createq`).
    pub const fn createq(wn: u64, wd: u64, hn: u64, hd: u64) -> Self {
        let w = if wd == 0 {
            SCALE_UNIT
        } else {
            ((wn * SCALE_UNIT as u64) / wd) as u32
        };
        let h = if hd == 0 {
            SCALE_UNIT
        } else {
            ((hn * SCALE_UNIT as u64) / hd) as u32
        };
        Self::create(w, h)
    }

    /// Scales a horizontal coordinate/length (`spu_scale_w`).
    pub const fn scale_w(self, v: i32) -> i32 {
        ((v as i64 * self.w as i64) / SCALE_UNIT as i64) as i32
    }

    /// Scales a vertical coordinate/length (`spu_scale_h`).
    pub const fn scale_h(self, v: i32) -> i32 {
        ((v as i64 * self.h as i64) / SCALE_UNIT as i64) as i32
    }

    /// Inverse-scales a horizontal coordinate/length (`spu_invscale_w`).
    pub const fn invscale_w(self, v: i32) -> i32 {
        ((v as i64 * SCALE_UNIT as i64) / self.w as i64) as i32
    }

    /// Inverse-scales a vertical coordinate/length (`spu_invscale_h`).
    pub const fn invscale_h(self, v: i32) -> i32 {
        ((v as i64 * SCALE_UNIT as i64) / self.h as i64) as i32
    }
}

/// Scaled subpicture area (`spu_area_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SpuArea {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub scale: SpuScale,
}

impl SpuArea {
    pub const fn create(x: i32, y: i32, width: i32, height: i32, scale: SpuScale) -> Self {
        Self {
            x,
            y,
            width,
            height,
            scale,
        }
    }

    /// Converts this area into unit scale (`spu_area_scaled`).
    pub const fn scaled(mut self) -> Self {
        if self.scale.w == SCALE_UNIT && self.scale.h == SCALE_UNIT {
            return self;
        }
        self.x = self.scale.scale_w(self.x);
        self.y = self.scale.scale_h(self.y);
        self.width = self.scale.scale_w(self.width);
        self.height = self.scale.scale_h(self.height);
        self.scale = SpuScale::unit();
        self
    }

    /// Converts this area to scale `s` (`spu_area_unscaled`).
    pub const fn unscaled(mut self, s: SpuScale) -> Self {
        if self.scale.w == s.w && self.scale.h == s.h {
            return self;
        }
        self = self.scaled();
        self.x = s.invscale_w(self.x);
        self.y = s.invscale_h(self.y);
        self.width = s.invscale_w(self.width);
        self.height = s.invscale_h(self.height);
        self.scale = s;
        self
    }

    /// Returns `true` if two areas overlap (`spu_area_overlap`).
    pub fn overlaps(self, other: Self) -> bool {
        let a = self.scaled();
        let b = other.scaled();
        a.x.max(b.x) < (a.x + a.width).min(b.x + b.width)
            && a.y.max(b.y) < (a.y + a.height).min(b.y + b.height)
    }

    /// Resolves vertical overlaps against previously placed subtitle areas (`SpuAreaFixOverlap`).
    pub fn fix_overlap(&mut self, sub_array: &[SpuArea], align: i32) {
        let mut a = self.scaled();
        let mut is_moved = false;
        let max_iters = sub_array.len().saturating_mul(2).saturating_add(4);

        for _ in 0..max_iters {
            let mut is_ok = true;
            for &sub_raw in sub_array {
                let sub = sub_raw.scaled();
                if !a.overlaps(sub) {
                    continue;
                }
                if (align & SUBPICTURE_ALIGN_TOP) != 0 {
                    a.y = sub.y + sub.height;
                    is_moved = true;
                } else if (align & SUBPICTURE_ALIGN_BOTTOM) != 0 {
                    a.y = sub.y - a.height;
                    is_moved = true;
                } else {
                    break;
                }
                is_ok = false;
                break;
            }
            if is_ok {
                break;
            }
        }

        if is_moved {
            *self = a.unscaled(self.scale);
        }
    }

    /// Clamps this area inside `[0, boundary_width) x [0, boundary_height)` (`SpuAreaMoveInside`).
    pub fn move_inside(&mut self, boundary_width: u32, boundary_height: u32) {
        let mut a = self.scaled();
        let mut modified = false;

        let bw = boundary_width.min(i32::MAX as u32) as i32;
        let bh = boundary_height.min(i32::MAX as u32) as i32;

        let error_x = (a.x + a.width) - bw;
        if error_x > 0 {
            a.x -= error_x;
            modified = true;
        }
        if a.x < 0 {
            a.x = 0;
            modified = true;
        }

        let error_y = (a.y + a.height) - bh;
        if error_y > 0 {
            a.y -= error_y;
            modified = true;
        }
        if a.y < 0 {
            a.y = 0;
            modified = true;
        }

        if modified {
            *self = a.unscaled(self.scale);
        }
    }
}

// ============================================================================
// Relative Subtitle Position Cache
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct SubtitlePositionKey {
    original_width: u32,
    original_height: u32,
    visible_width: u32,
    visible_height: u32,
    b_in_window: bool,
    x: i32,
    y: i32,
    align: i32,
    max_width: i32,
    max_height: i32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct SubtitlePositionCacheEntry {
    region_id: u64,
    x: i32,
    y: i32,
    is_active: bool,
    key: SubtitlePositionKey,
}

impl SubtitlePositionCacheEntry {
    fn matches(&self, subpic: &Subpicture, region: &SubpictureRegion) -> bool {
        self.region_id == region.id
            && self.key.original_width == subpic.original_picture_width
            && self.key.original_height == subpic.original_picture_height
            && self.key.visible_width == region.fmt.visible_width
            && self.key.visible_height == region.fmt.visible_height
            && self.key.b_in_window == region.b_in_window
            && self.key.x == region.x
            && self.key.y == region.y
            && self.key.align == region.align
            && self.key.max_width == region.max_width
            && self.key.max_height == region.max_height
    }
}

#[derive(Debug, Default)]
struct SubtitlePositionsCache {
    entries: Vec<SubtitlePositionCacheEntry>,
}

impl SubtitlePositionsCache {
    fn start_update(&mut self) {
        for pos in &mut self.entries {
            pos.is_active = false;
        }
    }

    fn finish_update(&mut self) {
        self.entries.retain(|pos| pos.is_active);
    }

    fn find_relative_region(
        &self,
        subpic: &Subpicture,
        region: &SubpictureRegion,
    ) -> Option<usize> {
        self.entries
            .iter()
            .position(|pos| pos.matches(subpic, region))
    }

    fn add_relative_region(
        &mut self,
        subpic: &Subpicture,
        region: &SubpictureRegion,
        area: &SpuArea,
        write_idx: Option<usize>,
    ) {
        if area.width <= 0 && area.height <= 0 {
            return;
        }
        let entry = SubtitlePositionCacheEntry {
            region_id: region.id,
            is_active: true,
            x: area.x,
            y: area.y,
            key: SubtitlePositionKey {
                original_width: subpic.original_picture_width,
                original_height: subpic.original_picture_height,
                visible_width: region.fmt.visible_width,
                visible_height: region.fmt.visible_height,
                b_in_window: region.b_in_window,
                x: region.x,
                y: region.y,
                align: region.align,
                max_width: region.max_width,
                max_height: region.max_height,
            },
        };
        if let Some(idx) = write_idx {
            self.entries[idx] = entry;
        } else {
            self.entries.push(entry);
        }
    }
}

// ============================================================================
// Region Placement, Expiration, and Render Entry Sorting
// ============================================================================

/// Computes initial `(x, y)` coordinates for a region (`SpuRegionPlace`).
pub fn spu_region_place(
    subpic: &Subpicture,
    region: &SubpictureRegion,
    align: i32,
) -> (i32, i32) {
    if region.b_absolute {
        return (region.x, region.y);
    }

    let y = if (align & SUBPICTURE_ALIGN_TOP) != 0 {
        region.y
    } else if (align & SUBPICTURE_ALIGN_BOTTOM) != 0 {
        subpic.original_picture_height as i32 - region.fmt.visible_height as i32 - region.y
    } else {
        subpic.original_picture_height as i32 / 2 - region.fmt.visible_height as i32 / 2 + region.y
    };

    let x = if (align & SUBPICTURE_ALIGN_LEFT) != 0 {
        region.x
    } else if (align & SUBPICTURE_ALIGN_RIGHT) != 0 {
        subpic.original_picture_width as i32 - region.fmt.visible_width as i32 - region.x
    } else {
        subpic.original_picture_width as i32 / 2 - region.fmt.visible_width as i32 / 2 + region.x
    };

    (x, y)
}

/// Checks whether a subpicture entry has already expired at `system_now` (`spu_HasAlreadyExpired`).
pub const fn spu_has_already_expired(
    start: VlcTick,
    stop: VlcTick,
    system_now: VlcTick,
) -> bool {
    let stop_is_valid = stop >= start;
    stop_is_valid && stop < system_now
}

/// Shared subpicture handle stored inside channels and render queues.
pub type SharedSubpicture = Arc<Mutex<Subpicture>>;

/// Entry queued inside a `SpuChannel` (`spu_render_entry_t`).
#[derive(Clone)]
pub struct SpuRenderEntry {
    pub subpic: SharedSubpicture,
    pub orgstart: VlcTick,
    pub orgstop: VlcTick,
    pub start: VlcTick,
    pub stop: VlcTick,
    pub is_late: bool,
    pub channel_order: VlcVoutOrder,
}

impl SpuRenderEntry {
    fn is_selected(&self, channel_id: usize, render_date: VlcTick, ignore_osd: bool) -> bool {
        let subpic = lock_unpoison(&self.subpic);
        debug_assert!(subpic.channel >= 0 && subpic.channel as usize == channel_id);
        if ignore_osd && subpic.channel < VOUT_SPU_CHANNEL_OSD_COUNT as isize {
            return false;
        }
        debug_assert!(render_date != VLC_TICK_INVALID);
        render_date >= self.start
    }
}

/// Compares two render entries by start date, channel, and order (`SpuRenderCmp`).
pub fn cmp_render_entries(a: &SpuRenderEntry, b: &SpuRenderEntry) -> Ordering {
    let sa = lock_unpoison(&a.subpic);
    let sb = lock_unpoison(&b.subpic);
    sa.start
        .cmp(&sb.start)
        .then_with(|| sa.channel.cmp(&sb.channel))
        .then_with(|| sa.order.cmp(&sb.order))
}

// ============================================================================
// Channel & Prerender Queue
// ============================================================================

struct SpuChannel {
    entries: Vec<SpuRenderEntry>,
    id: usize,
    order: VlcVoutOrder,
    clock: Option<Box<dyn SpuClock>>,
    delay: VlcTick,
    rate: f32,
}

impl SpuChannel {
    fn new(id: usize, order: VlcVoutOrder, clock: Option<Box<dyn SpuClock>>) -> Self {
        Self {
            entries: Vec::new(),
            id,
            order,
            clock,
            delay: 0,
            rate: 1.0,
        }
    }

    fn push(&mut self, subpic: SharedSubpicture, orgstart: VlcTick, orgstop: VlcTick) {
        let (start, stop) = {
            let s = lock_unpoison(&subpic);
            (s.start, s.stop)
        };
        self.entries.push(SpuRenderEntry {
            subpic,
            orgstart,
            orgstop,
            start,
            stop,
            is_late: false,
            channel_order: self.order,
        });
    }

    fn update_dates(&mut self, system_now: VlcTick) -> usize {
        if self.entries.is_empty() {
            return 0;
        }
        if let Some(clock) = self.clock.as_ref() {
            for entry in &mut self.entries {
                entry.start = clock.convert_to_system(system_now, entry.orgstart, self.rate);
                entry.stop = if entry.orgstop != VLC_TICK_INVALID {
                    clock.convert_to_system(system_now, entry.orgstop, self.rate)
                } else {
                    VLC_TICK_INVALID
                };
            }
        }
        self.entries.len()
    }

    fn early_remove_late(&mut self, prerender: &PrerenderState, system_now: VlcTick) {
        if self.entries.is_empty() {
            return;
        }
        // Find the newest active entry (start <= system_now and not already expired)
        // so superseded earlier ephemer subpictures can be dropped early.
        let mut max_active_start: Option<VlcTick> = None;
        let mut max_active_order: i64 = i64::MIN;

        for entry in &self.entries {
            let (b_ephemer, order) = {
                let s = lock_unpoison(&entry.subpic);
                (s.b_ephemer, s.order)
            };
            if entry.start > system_now {
                continue;
            }
            if !b_ephemer && spu_has_already_expired(entry.start, entry.stop, system_now) {
                continue;
            }
            match max_active_start {
                None => {
                    max_active_start = Some(entry.start);
                    max_active_order = order;
                }
                Some(cur) if entry.start > cur => {
                    max_active_start = Some(entry.start);
                    max_active_order = order;
                }
                Some(cur) if entry.start == cur && order > max_active_order => {
                    max_active_order = order;
                }
                _ => {}
            }
        }

        let mut i = 0;
        while i < self.entries.len() {
            let remove = {
                let entry = &self.entries[i];
                let (b_ephemer, order) = {
                    let s = lock_unpoison(&entry.subpic);
                    (s.b_ephemer, s.order)
                };
                let superseded_ephemer = b_ephemer
                    && max_active_start.is_some_and(|active_start| {
                        entry.start < active_start
                            || (entry.start == active_start && order < max_active_order)
                    });
                superseded_ephemer
                    || spu_has_already_expired(entry.start, entry.stop, system_now)
            };
            if remove {
                let removed = self.entries.remove(i);
                prerender.cancel(&removed.subpic);
            } else {
                i += 1;
            }
        }
    }
}

struct PrerenderInner {
    queue: Vec<SharedSubpicture>,
    processed: Option<SharedSubpicture>,
    fmtsrc: VideoFormat,
    fmtdst: VideoFormat,
    spu_in_full_window: bool,
    video_position: VoutDisplayPlace,
    chroma_list: [VlcFourcc; SPU_CHROMALIST_COUNT + 1],
    live: bool,
}

struct PrerenderState {
    inner: Mutex<PrerenderInner>,
    cond: Condvar,
    output_cond: Condvar,
}

impl PrerenderState {
    fn new(live: bool) -> Self {
        Self {
            inner: Mutex::new(PrerenderInner {
                queue: Vec::new(),
                processed: None,
                fmtsrc: VideoFormat::init(VlcFourcc(0)),
                fmtdst: VideoFormat::init(VlcFourcc(0)),
                spu_in_full_window: false,
                video_position: VoutDisplayPlace::default(),
                chroma_list: [VlcFourcc(0); SPU_CHROMALIST_COUNT + 1],
                live,
            }),
            cond: Condvar::new(),
            output_cond: Condvar::new(),
        }
    }

    fn wake(
        &self,
        fmt_dst: &VideoFormat,
        fmt_src: &VideoFormat,
        spu_in_full_window: bool,
        video_position: VoutDisplayPlace,
        chroma_list: &[VlcFourcc],
    ) {
        let mut inner = lock_unpoison(&self.inner);
        if !fmt_dst.is_similar(&inner.fmtdst) {
            inner.fmtdst = fmt_dst.clone();
        }
        if !fmt_src.is_similar(&inner.fmtsrc) {
            inner.fmtsrc = fmt_src.clone();
        }
        inner.spu_in_full_window = spu_in_full_window;
        inner.video_position = video_position;
        inner.chroma_list = [VlcFourcc(0); SPU_CHROMALIST_COUNT + 1];
        for (dst, &src) in inner
            .chroma_list
            .iter_mut()
            .zip(chroma_list.iter().take(SPU_CHROMALIST_COUNT))
        {
            *dst = src;
            if src.0 == 0 {
                break;
            }
        }
        self.cond.notify_one();
    }

    fn enqueue(&self, subpic: SharedSubpicture) {
        let mut inner = lock_unpoison(&self.inner);
        if !inner.live {
            return;
        }
        inner.queue.push(subpic);
        self.cond.notify_one();
    }

    fn cancel(&self, subpic: &SharedSubpicture) {
        let mut inner = lock_unpoison(&self.inner);
        if let Some(pos) = inner.queue.iter().position(|p| Arc::ptr_eq(p, subpic)) {
            inner.queue.remove(pos);
        } else {
            while inner
                .processed
                .as_ref()
                .is_some_and(|p| Arc::ptr_eq(p, subpic))
            {
                inner = wait_unpoison(&self.output_cond, inner);
            }
        }
    }

    fn pause(&self) {
        let mut inner = lock_unpoison(&self.inner);
        while inner.processed.is_some() {
            inner = wait_unpoison(&self.output_cond, inner);
        }
        inner.chroma_list[0] = VlcFourcc(0);
    }

    fn sync(&self, subpic: &SharedSubpicture) {
        let mut inner = lock_unpoison(&self.inner);
        while inner.live
            && (inner.queue.iter().any(|p| Arc::ptr_eq(p, subpic))
                || inner
                    .processed
                    .as_ref()
                    .is_some_and(|p| Arc::ptr_eq(p, subpic)))
        {
            inner = wait_unpoison(&self.output_cond, inner);
        }
    }
}

// ============================================================================
// SpuUnit (`spu_t` + `spu_private_t`)
// ============================================================================

/// Configuration options for creating an [`SpuUnit`].
#[derive(Default)]
pub struct SpuConfig {
    pub margin: i32,
    pub secondary_margin: i32,
    pub secondary_alignment: i32,
    pub text_renderer: Option<Box<dyn SpuTextRenderer>>,
    pub scale: Option<Box<dyn SpuVideoFilter>>,
    pub scale_yuvp: Option<Box<dyn SpuVideoFilter>>,
    pub chain_factory: Option<Arc<dyn SpuChainFactory>>,
    pub spawn_prerender_thread: bool,
}

impl SpuConfig {
    pub fn with_defaults() -> Self {
        Self {
            margin: 0,
            secondary_margin: 0,
            secondary_alignment: -1,
            text_renderer: None,
            scale: None,
            scale_yuvp: None,
            chain_factory: None,
            spawn_prerender_thread: true,
        }
    }
}

struct SpuCore {
    input_attached: bool,
    channels: Vec<SpuChannel>,
    scale_yuvp: Option<Box<dyn SpuVideoFilter>>,
    scale: Option<Box<dyn SpuVideoFilter>>,
    crop_highlight: bool,
    crop: SpuCrop,
    margin: i32,
    secondary_margin: i32,
    secondary_alignment: i32,
    subs_pos: SubtitlePositionsCache,
    palette: VideoPalette,
    source_chain_current: Option<String>,
    source_chain_update: Option<String>,
    source_chain: Vec<Box<dyn SpuSubSource>>,
    filter_chain_current: Option<String>,
    filter_chain_update: Option<String>,
    last_sort_date: VlcTick,
    logs: Vec<SpuLogMessage>,
}

/// Pure-Rust subpicture unit (`spu_t`).
pub struct SpuUnit {
    core: Mutex<SpuCore>,
    text_lock: Arc<Mutex<Option<Box<dyn SpuTextRenderer>>>>,
    filter_chain_lock: Mutex<Vec<Box<dyn SpuSubFilter>>>,
    prerender: Arc<PrerenderState>,
    chain_factory: Option<Arc<dyn SpuChainFactory>>,
    prerender_thread: Option<JoinHandle<()>>,
}

impl SpuUnit {
    /// Creates and initializes a new subpicture unit (`spu_Create`).
    pub fn new(config: SpuConfig) -> Self {
        let mut channels = Vec::with_capacity(VOUT_SPU_CHANNEL_OSD_COUNT);
        for i in 0..VOUT_SPU_CHANNEL_OSD_COUNT {
            channels.push(SpuChannel::new(i, VlcVoutOrder::Primary, None));
        }

        let core = SpuCore {
            input_attached: false,
            channels,
            scale_yuvp: config.scale_yuvp,
            scale: config.scale,
            crop_highlight: false,
            crop: SpuCrop::default(),
            margin: config.margin,
            secondary_margin: config.secondary_margin,
            secondary_alignment: config.secondary_alignment,
            subs_pos: SubtitlePositionsCache::default(),
            palette: VideoPalette::default(),
            source_chain_current: None,
            source_chain_update: None,
            source_chain: Vec::new(),
            filter_chain_current: None,
            filter_chain_update: None,
            last_sort_date: -1,
            logs: Vec::new(),
        };

        let text_lock = Arc::new(Mutex::new(config.text_renderer));
        let prerender = Arc::new(PrerenderState::new(config.spawn_prerender_thread));

        let prerender_thread = if config.spawn_prerender_thread {
            let pr = Arc::clone(&prerender);
            let tl = Arc::clone(&text_lock);
            let handle = thread::Builder::new()
                .name("vlc-spu-prerend".to_string())
                .spawn(move || spu_prerender_thread(pr, tl))
                .ok();
            if handle.is_none() {
                lock_unpoison(&prerender.inner).live = false;
            }
            handle
        } else {
            None
        };

        Self {
            core: Mutex::new(core),
            text_lock,
            filter_chain_lock: Mutex::new(Vec::new()),
            prerender,
            chain_factory: config.chain_factory,
            prerender_thread,
        }
    }

    /// Destroys the subpicture unit and joins its prerender thread (`spu_Destroy`).
    pub fn destroy(mut self) {
        self.shutdown_internal();
    }

    fn shutdown_internal(&mut self) {
        {
            let mut inner = lock_unpoison(&self.prerender.inner);
            inner.live = false;
            self.prerender.cond.notify_all();
            self.prerender.output_cond.notify_all();
        }
        if let Some(handle) = self.prerender_thread.take() {
            let _ = handle.join();
        }
        let mut core = lock_unpoison(&self.core);
        for ch in &mut core.channels {
            for entry in ch.entries.drain(..) {
                self.prerender.cancel(&entry.subpic);
            }
        }
        core.source_chain.clear();
        core.subs_pos.entries.clear();
        core.channels.clear();
        lock_unpoison(&self.prerender.inner).queue.clear();
        lock_unpoison(&self.filter_chain_lock).clear();
    }

    /// Attaches an input stream to the SPU and clears highlights (`spu_Attach`).
    pub fn attach(&self, text_renderer: Option<Box<dyn SpuTextRenderer>>) {
        let mut core = lock_unpoison(&self.core);
        if !core.input_attached {
            set_highlights_locked(&mut core, None);
            core.input_attached = true;
            if let Some(renderer) = text_renderer {
                let mut tl = lock_unpoison(&self.text_lock);
                *tl = Some(renderer);
            }
        }
    }

    /// Detaches the active input stream and pauses prerendering (`spu_Detach`).
    pub fn detach(&self) {
        let mut core = lock_unpoison(&self.core);
        self.prerender.pause();
        core.input_attached = false;
    }

    /// Registers a new SPU channel with optional clock and order (`spu_RegisterChannelInternal`).
    pub fn register_channel_internal(
        &self,
        clock: Option<Box<dyn SpuClock>>,
    ) -> (isize, VlcVoutOrder) {
        let mut core = lock_unpoison(&self.core);
        let (channel_id, order) = get_free_channel_id(&core.channels);
        if channel_id == VOUT_SPU_CHANNEL_INVALID {
            return (VOUT_SPU_CHANNEL_INVALID, VlcVoutOrder::None);
        }
        core.channels
            .push(SpuChannel::new(channel_id as usize, order, clock));
        (channel_id, order)
    }

    /// Registers a primary public SPU channel (`spu_RegisterChannel`).
    pub fn register_channel(&self) -> isize {
        let (id, _) = self.register_channel_internal(None);
        id
    }

    /// Clears all subpictures in `channel_id` and resets its clock (`spu_ClearChannel`).
    pub fn clear_channel(&self, channel_id: usize) {
        let mut core = lock_unpoison(&self.core);
        if let Some(ch) = core.channels.iter_mut().find(|c| c.id == channel_id) {
            for entry in ch.entries.drain(..) {
                self.prerender.cancel(&entry.subpic);
            }
            let delay = ch.delay;
            if let Some(clock) = ch.clock.as_mut() {
                clock.reset();
                clock.set_delay(delay);
            }
        }
    }

    /// Unregisters and cleans a channel (`spu_UnregisterChannel`).
    pub fn unregister_channel(&self, channel_id: usize) {
        let mut core = lock_unpoison(&self.core);
        if let Some(idx) = core.channels.iter().position(|c| c.id == channel_id) {
            let mut ch = core.channels.remove(idx);
            for entry in ch.entries.drain(..) {
                self.prerender.cancel(&entry.subpic);
            }
        }
    }

    /// Sets clock delay for a channel (`spu_SetClockDelay`).
    pub fn set_clock_delay(&self, channel_id: usize, delay: VlcTick) {
        let mut core = lock_unpoison(&self.core);
        if let Some(ch) = core.channels.iter_mut().find(|c| c.id == channel_id) {
            if let Some(clock) = ch.clock.as_mut() {
                clock.set_delay(delay);
            }
            ch.delay = delay;
        }
    }

    /// Sets clock rate for a channel (`spu_SetClockRate`).
    pub fn set_clock_rate(&self, channel_id: usize, rate: f32) {
        let mut core = lock_unpoison(&self.core);
        if let Some(ch) = core.channels.iter_mut().find(|c| c.id == channel_id) {
            ch.rate = rate;
        }
    }

    /// Schedules an updated sub-source filter chain (`spu_ChangeSources`).
    pub fn change_sources(&self, filters: Option<&str>) {
        let mut core = lock_unpoison(&self.core);
        if let Some(f) = filters {
            core.source_chain_update = Some(f.to_string());
            core.source_chain_current = Some(f.to_string());
        } else if let Some(cur) = core.source_chain_current.clone() {
            core.source_chain_update = Some(cur);
        } else {
            core.source_chain_update = None;
        }
    }

    /// Schedules an updated sub-filter chain (`spu_ChangeFilters`).
    pub fn change_filters(&self, filters: Option<&str>) {
        let mut core = lock_unpoison(&self.core);
        if let Some(f) = filters {
            core.filter_chain_update = Some(f.to_string());
            core.filter_chain_current = Some(f.to_string());
        } else if let Some(cur) = core.filter_chain_current.clone() {
            core.filter_chain_update = Some(cur);
        } else {
            core.filter_chain_update = None;
        }
    }

    /// Attaches a filter stage directly to the sub-filter chain.
    pub fn push_sub_filter(&self, filter: Box<dyn SpuSubFilter>) {
        lock_unpoison(&self.filter_chain_lock).push(filter);
    }

    /// Attaches a subpicture source directly to the sub-source chain.
    pub fn push_sub_source(&self, source: Box<dyn SpuSubSource>) {
        lock_unpoison(&self.core).source_chain.push(source);
    }

    /// Sets vertical margin for primary or secondary channel order (`spu_ChangeChannelOrderMargin`).
    pub fn change_channel_order_margin(&self, order: VlcVoutOrder, margin: i32) {
        let mut core = lock_unpoison(&self.core);
        match order {
            VlcVoutOrder::Primary => core.margin = margin,
            VlcVoutOrder::Secondary => core.secondary_margin = margin,
            VlcVoutOrder::None => {}
        }
    }

    /// Updates secondary subtitle alignment override.
    pub fn set_secondary_alignment(&self, alignment: i32) {
        lock_unpoison(&self.core).secondary_alignment = alignment;
    }

    /// Updates DVD/menu highlight crop and palette (`spu_SetHighlight`).
    pub fn set_highlight(&self, hl: Option<&VlcSpuHighlight>) {
        let mut core = lock_unpoison(&self.core);
        set_highlights_locked(&mut core, hl);
    }

    /// Replaces the text renderer module.
    pub fn set_text_renderer(&self, renderer: Option<Box<dyn SpuTextRenderer>>) {
        *lock_unpoison(&self.text_lock) = renderer;
    }

    /// Replaces the generic video scaler/converter module.
    pub fn set_scale_filter(&self, filter: Option<Box<dyn SpuVideoFilter>>) {
        lock_unpoison(&self.core).scale = filter;
    }

    /// Replaces the YUVP-to-YUVA/RGBA converter module.
    pub fn set_scale_yuvp_filter(&self, filter: Option<Box<dyn SpuVideoFilter>>) {
        lock_unpoison(&self.core).scale_yuvp = filter;
    }

    /// Enqueues a subpicture into the SPU unit (`spu_PutSubpicture`).
    ///
    /// `system_now` is passed explicitly so callers/tests remain deterministic.
    pub fn put_subpicture(&self, mut subpic: Subpicture, system_now: VlcTick) {
        let chain_update = {
            let mut core = lock_unpoison(&self.core);
            core.filter_chain_update.take()
        };

        let mut is_left_empty = false;
        {
            let mut filter_chain = lock_unpoison(&self.filter_chain_lock);
            if let Some(ref desc) = chain_update {
                filter_chain.clear();
                if !desc.is_empty() {
                    if let Some(factory) = self.chain_factory.as_ref() {
                        *filter_chain = factory.create_sub_filters(desc);
                    }
                }
                is_left_empty = filter_chain.is_empty();
            }
        }

        if is_left_empty {
            if let Some(desc) = chain_update {
                if !desc.is_empty() {
                    let mut core = lock_unpoison(&self.core);
                    let no_pending_source = core
                        .source_chain_update
                        .as_deref()
                        .is_none_or(|s| s.is_empty());
                    if no_pending_source {
                        core.source_chain_current = Some(desc.clone());
                        core.source_chain_update = Some(desc);
                    }
                }
            }
        }

        {
            let mut filter_chain = lock_unpoison(&self.filter_chain_lock);
            let mut current = Some(subpic);
            for f in filter_chain.iter_mut() {
                if let Some(s) = current.take() {
                    current = f.filter_sub(s);
                }
                if current.is_none() {
                    break;
                }
            }
            let Some(filtered) = current else {
                return;
            };
            if filtered.channel < 0 {
                return;
            }
            subpic = filtered;
        }

        if subpic.channel == VOUT_SPU_CHANNEL_OSD as isize {
            self.clear_channel(VOUT_SPU_CHANNEL_OSD);
        }

        for r in &subpic.regions {
            debug_assert!(!r.cache_is_valid());
        }

        let mut core = lock_unpoison(&self.core);
        let target_channel = subpic.channel as usize;
        let Some(ch_idx) = core.channels.iter().position(|c| c.id == target_channel) else {
            core.logs.push(SpuLogMessage {
                level: "err",
                message: format!("unknown subpicture channel {target_channel}"),
            });
            return;
        };

        let orgstart = subpic.start;
        let orgstop = subpic.stop;
        let has_clock = core.channels[ch_idx].clock.is_some();
        if has_clock {
            {
                let ch = &core.channels[ch_idx];
                if let Some(clock) = ch.clock.as_ref() {
                    subpic.start = clock.convert_to_system(system_now, orgstart, ch.rate);
                    if orgstop != VLC_TICK_INVALID {
                        subpic.stop = clock.convert_to_system(system_now, orgstop, ch.rate);
                    }
                }
            }
            if spu_has_already_expired(subpic.start, subpic.stop, system_now) {
                return;
            }
        }

        if subpic.stop != VLC_TICK_INVALID && subpic.stop < subpic.start {
            subpic.b_ephemer = true;
        }

        let shared = Arc::new(Mutex::new(subpic));
        core.channels[ch_idx].push(Arc::clone(&shared), orgstart, orgstop);
        if has_clock {
            core.channels[ch_idx].early_remove_late(&self.prerender, system_now);
        }
        if core.channels[ch_idx]
            .entries
            .iter()
            .any(|e| Arc::ptr_eq(&e.subpic, &shared))
        {
            self.prerender.enqueue(shared);
        }
    }

    /// Selects and renders all active subpictures for a frame (`spu_Render`).
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &self,
        chroma_list: Option<&[VlcFourcc]>,
        fmt_dst: &VideoFormat,
        fmt_src: &VideoFormat,
        spu_in_full_window: bool,
        video_position: Option<&VoutDisplayPlace>,
        system_now: VlcTick,
        render_subtitle_date: VlcTick,
        ignore_osd: bool,
    ) -> Option<VlcRenderSubpicture> {
        let external_scale = chroma_list.is_some();

        // Update sub-source chain if a change was scheduled.
        let source_update = {
            let mut core = lock_unpoison(&self.core);
            core.source_chain_update.take()
        };
        if let Some(desc) = source_update {
            let old_channels: Vec<isize> = {
                let mut core = lock_unpoison(&self.core);
                core.source_chain.drain(..).map(|s| s.channel()).collect()
            };
            for ch in old_channels {
                if ch >= 0 {
                    self.clear_channel(ch as usize);
                }
            }
            if !desc.is_empty() {
                if let Some(factory) = self.chain_factory.as_ref() {
                    let count = factory.count_sub_sources(&desc);
                    let mut assigned = Vec::with_capacity(count);
                    for _ in 0..count {
                        assigned.push(self.register_channel());
                    }
                    let new_sources = factory.create_sub_sources(&desc, &assigned);
                    lock_unpoison(&self.core).source_chain = new_sources;
                }
            }
        }

        // Generate subpictures from active subpicture sources.
        let mut generated = Vec::new();
        {
            let mut core = lock_unpoison(&self.core);
            for src in &mut core.source_chain {
                if let Some(subpic) = src.source_sub(system_now) {
                    generated.push(subpic);
                }
            }
        }
        for subpic in generated {
            self.put_subpicture(subpic, system_now);
        }

        let resolved_chromas: &[VlcFourcc] = match chroma_list {
            Some(list) if !list.is_empty() && list[0].0 != 0 => list,
            _ => {
                if vlc_fourcc_is_yuv(fmt_dst.chroma) {
                    &CHROMA_LIST_DEFAULT_YUV
                } else {
                    &CHROMA_LIST_DEFAULT_RGB
                }
            }
        };

        let fallback_place = VoutDisplayPlace {
            x: 0,
            y: 0,
            width: fmt_dst.visible_width,
            height: fmt_dst.visible_height,
        };
        let place = video_position.copied().unwrap_or(fallback_place);

        self.prerender.wake(
            fmt_dst,
            fmt_src,
            spu_in_full_window,
            place,
            resolved_chromas,
        );

        let mut core = lock_unpoison(&self.core);
        let mut subpicture_array = select_subpictures(
            &mut core,
            &self.prerender,
            system_now,
            render_subtitle_date,
            ignore_osd,
        );
        if subpicture_array.is_empty() {
            return None;
        }

        for entry in &subpicture_array {
            self.prerender.sync(&entry.subpic);

            let mut fmtdst = fmt_dst.clone();
            fmtdst.width = place.width;
            fmtdst.visible_width = place.width;
            fmtdst.height = place.height;
            fmtdst.visible_height = place.height;
            fmtdst.sar_num = 1;
            fmtdst.sar_den = 1;

            let (display_width, display_height) = if !spu_in_full_window {
                (place.width, place.height)
            } else {
                (fmt_dst.visible_width, fmt_dst.visible_height)
            };

            let mut subpic = lock_unpoison(&entry.subpic);
            subpic.start = entry.start;
            subpic.stop = entry.stop;
            let update_ts = if subpic.b_subtitle {
                render_subtitle_date
            } else {
                system_now
            };
            subpic.update(fmt_src, &fmtdst, display_width, display_height, update_ts);
        }

        // Order is critical for subtitle overlap positioning.
        subpicture_array.sort_by(cmp_render_entries);

        render_subpictures(
            &mut core,
            &self.text_lock,
            &subpicture_array,
            resolved_chromas,
            fmt_dst,
            fmt_src,
            spu_in_full_window,
            &place,
            system_now,
            render_subtitle_date,
            external_scale,
        )
    }

    /// Returns accumulated diagnostic logs.
    pub fn logs(&self) -> Vec<SpuLogMessage> {
        lock_unpoison(&self.core).logs.clone()
    }

    /// Returns the number of currently queued entries across all channels.
    pub fn queued_count(&self) -> usize {
        lock_unpoison(&self.core)
            .channels
            .iter()
            .map(|c| c.entries.len())
            .sum()
    }

    /// Returns the number of entries currently queued in a specific channel.
    pub fn channel_entry_count(&self, channel_id: usize) -> Option<usize> {
        lock_unpoison(&self.core)
            .channels
            .iter()
            .find(|c| c.id == channel_id)
            .map(|c| c.entries.len())
    }
}

impl Drop for SpuUnit {
    fn drop(&mut self) {
        self.shutdown_internal();
    }
}

// ============================================================================
// Internal Selection, Rendering, Text, and Prerender Thread Functions
// ============================================================================

fn get_free_channel_id(channels: &[SpuChannel]) -> (isize, VlcVoutOrder) {
    let mut order = VlcVoutOrder::Primary;
    for id in VOUT_SPU_CHANNEL_OSD_COUNT..=channels.len() {
        let mut used = false;
        for ch in channels.iter().skip(VOUT_SPU_CHANNEL_OSD_COUNT) {
            if ch.id == id {
                used = true;
                order = VlcVoutOrder::Secondary;
                break;
            }
        }
        if !used {
            return (id as isize, order);
        }
    }
    (VOUT_SPU_CHANNEL_INVALID, order)
}

fn set_highlights_locked(core: &mut SpuCore, hl: Option<&VlcSpuHighlight>) {
    core.palette.entries = 0;
    core.crop_highlight = false;

    let Some(hl) = hl else {
        return;
    };

    core.crop_highlight = true;
    core.crop.x = hl.x_start;
    core.crop.y = hl.y_start;
    core.crop.width = hl.x_end - core.crop.x;
    core.crop.height = hl.y_end - core.crop.y;

    if hl.palette.entries == 4 {
        core.palette = hl.palette.clone();
    }

    core.logs.push(SpuLogMessage {
        level: "dbg",
        message: format!(
            "crop: {},{},{},{}, palette forced: {}",
            core.crop.x, core.crop.y, core.crop.width, core.crop.height, core.palette.entries
        ),
    });
}

fn select_subpictures(
    core: &mut SpuCore,
    prerender: &PrerenderState,
    system_now: VlcTick,
    render_subtitle_date: VlcTick,
    ignore_osd: bool,
) -> Vec<SpuRenderEntry> {
    debug_assert!(core.channels.len() >= VOUT_SPU_CHANNEL_OSD_COUNT);

    let total_size: usize = core.channels.iter().map(|c| c.entries.len()).sum();
    if total_size == 0 {
        return Vec::new();
    }

    let mut subpicture_array = Vec::with_capacity(total_size);
    let last_sort_date = core.last_sort_date;

    for ch in &mut core.channels {
        let mut start_date = render_subtitle_date;
        let mut ephemer_subtitle_date: VlcTick = 0;
        let mut ephemer_osd_date: VlcTick = 0;
        let mut selected_max_order: i64 = i64::MIN;

        if ch.update_dates(system_now) == 0 {
            continue;
        }

        let ch_id = ch.id;
        for render_entry in &mut ch.entries {
            let (b_subtitle, b_ephemer, i_start, i_stop, i_order) = {
                let s = lock_unpoison(&render_entry.subpic);
                (s.b_subtitle, s.b_ephemer, s.start, s.stop, s.order)
            };
            let render_date = if b_subtitle {
                render_subtitle_date
            } else {
                system_now
            };

            if !render_entry.is_selected(ch_id, render_date, ignore_osd) {
                continue;
            }

            let date_ptr = if b_subtitle {
                &mut ephemer_subtitle_date
            } else {
                &mut ephemer_osd_date
            };
            if i_start >= *date_ptr {
                *date_ptr = render_entry.start;
                if i_order > selected_max_order {
                    selected_max_order = i_order;
                }
            }

            let is_stop_valid = !b_ephemer
                || (render_entry.orgstop != VLC_TICK_INVALID
                    && render_entry.orgstop > render_entry.orgstart);
            render_entry.is_late =
                is_stop_valid && (i_stop == VLC_TICK_INVALID || i_stop <= render_date);

            if b_subtitle && !render_entry.is_late && !b_ephemer {
                start_date = render_entry.start;
            }
        }

        if start_date < last_sort_date {
            start_date = last_sort_date;
        }
        if start_date <= 0 {
            start_date = VLC_TICK_MAX;
        }

        let mut index = 0;
        while index < ch.entries.len() {
            let is_selected = {
                let render_entry = &ch.entries[index];
                let b_subtitle = lock_unpoison(&render_entry.subpic).b_subtitle;
                let render_date = if b_subtitle {
                    render_subtitle_date
                } else {
                    system_now
                };
                render_entry.is_selected(ch_id, render_date, ignore_osd)
            };

            if !is_selected {
                index += 1;
                continue;
            }

            let is_rejected = {
                let render_entry = &ch.entries[index];
                let s = lock_unpoison(&render_entry.subpic);
                let stop_date = if s.b_subtitle {
                    start_date.max(last_sort_date)
                } else {
                    system_now
                };
                let mut rejected = render_entry.is_late && render_entry.stop <= stop_date;
                if s.b_ephemer {
                    let ephemer_date = if s.b_subtitle {
                        ephemer_subtitle_date
                    } else {
                        ephemer_osd_date
                    };
                    if render_entry.start < ephemer_date
                        || (render_entry.start == ephemer_date && s.order < selected_max_order)
                    {
                        rejected = true;
                    }
                }
                rejected
            };

            if is_rejected {
                let removed = ch.entries.remove(index);
                prerender.cancel(&removed.subpic);
            } else {
                let mut selected = ch.entries[index].clone();
                selected.channel_order = ch.order;
                subpicture_array.push(selected);
                index += 1;
            }
        }
    }

    core.last_sort_date = render_subtitle_date;
    subpicture_array
}

fn update_original_size(core: &mut SpuCore, subpic: &mut Subpicture, fmt_src: &VideoFormat) {
    if subpic.original_picture_width == 0 || subpic.original_picture_height == 0 {
        debug_assert!(subpic.original_picture_width == 0 && subpic.original_picture_height == 0);
        core.logs.push(SpuLogMessage {
            level: "dbg",
            message: "original picture size is undefined".to_string(),
        });
        subpic.original_picture_width = fmt_src.visible_width;
        subpic.original_picture_height = fmt_src.visible_height;
    }
}

fn render_text_region(
    text_lock: &Mutex<Option<Box<dyn SpuTextRenderer>>>,
    region: &SubpictureRegion,
    output_width: u32,
    output_height: u32,
    chroma_list: &[VlcFourcc],
) -> Option<SubpictureRegion> {
    debug_assert!(region.is_text());
    region.text.as_ref()?;
    let mut guard = lock_unpoison(text_lock);
    let renderer = guard.as_mut()?;
    let rendered = renderer.render(region, output_width, output_height, chroma_list);
    if let Some(ref r) = rendered {
        debug_assert!(!r.is_text());
    }
    rendered
}

#[allow(clippy::too_many_arguments)]
fn render_region(
    core: &mut SpuCore,
    dst_area: &mut SpuArea,
    subpic: &Subpicture,
    channel_order: VlcVoutOrder,
    region: &mut SubpictureRegion,
    scale_size: SpuScale,
    mut apply_scale: bool,
    chroma_list: &[VlcFourcc],
    output_x: u32,
    output_y: u32,
    output_width: u32,
    output_height: u32,
    subtitle_area: &[SpuArea],
    render_date: VlcTick,
) -> Option<SubpictureRegionRendered> {
    debug_assert!(!region.is_text());

    if scale_size.h == SCALE_UNIT && scale_size.w == SCALE_UNIT {
        apply_scale = false;
    }

    let pic_chroma = region.picture.as_ref()?.format.chroma;
    let using_palette = pic_chroma == VLC_CODEC_YUVP;
    let force_palette = using_palette && core.palette.entries > 0;
    let crop_requested =
        (force_palette && core.crop_highlight) || region.max_width != 0 || region.max_height != 0;
    let mut changed_palette = false;

    let mut y_margin = if !crop_requested && subpic.b_subtitle {
        if apply_scale {
            scale_size.invscale_h(core.margin)
        } else {
            core.margin
        }
    } else {
        0
    };

    let align = if channel_order == VlcVoutOrder::Secondary && core.secondary_alignment >= 0 {
        core.secondary_alignment
    } else {
        region.align
    };

    let (mut x_offset, mut y_offset) = spu_region_place(subpic, region, align);

    if channel_order == VlcVoutOrder::Secondary {
        let secondary_margin = if apply_scale {
            scale_size.invscale_h(core.secondary_margin)
        } else {
            core.secondary_margin
        };
        if !region.b_absolute {
            y_offset -= secondary_margin;
        } else if subpic.b_subtitle {
            y_margin += secondary_margin;
        }
    }

    *dst_area = SpuArea::create(
        x_offset,
        y_offset,
        region.fmt.visible_width as i32,
        region.fmt.visible_height as i32,
        if apply_scale {
            scale_size
        } else {
            SpuScale::unit()
        },
    );

    if subpic.b_subtitle && !region.b_absolute {
        dst_area.fix_overlap(subtitle_area, align);
    }

    let mut restrained = *dst_area;
    if subpic.b_subtitle {
        restrained.y -= y_margin;
    }

    let boundary_w = if apply_scale {
        output_x.saturating_add(output_width)
    } else {
        scale_size
            .invscale_w(output_x.saturating_add(output_width) as i32)
            .max(0) as u32
    };
    let boundary_h = if apply_scale {
        output_y.saturating_add(output_height)
    } else {
        scale_size
            .invscale_h(output_y.saturating_add(output_height) as i32)
            .max(0) as u32
    };
    restrained.move_inside(boundary_w, boundary_h);

    x_offset = restrained.scale.scale_w(restrained.x);
    y_offset = restrained.scale.scale_h(restrained.y);

    let dst_width = if apply_scale {
        scale_size.scale_w(region.fmt.visible_width as i32).max(0) as u32
    } else {
        region.fmt.visible_width
    };
    let dst_height = if apply_scale {
        scale_size.scale_h(region.fmt.visible_height as i32).max(0) as u32
    } else {
        region.fmt.visible_height
    };

    if dst_width == 0 || dst_height == 0 {
        return None;
    }

    if force_palette {
        if let Some(pic) = region.picture.as_mut() {
            let old_palette = pic.format.palette.get_or_insert_with(VideoPalette::default);
            let mut new_palette = VideoPalette {
                entries: 4,
                ..VideoPalette::default()
            };
            let mut b_opaque = false;
            let mut b_old_opaque = false;
            for i in 0..4 {
                new_palette.palette[i] = core.palette.palette[i];
                b_opaque |= new_palette.palette[i][3] > 0;
            }
            if old_palette.entries == new_palette.entries {
                for i in 0..old_palette.entries {
                    changed_palette |= old_palette.palette[i] != new_palette.palette[i];
                    b_old_opaque |= old_palette.palette[i][3] > 0;
                }
            } else {
                changed_palette = true;
                b_old_opaque = true;
            }

            if !b_opaque {
                if !b_old_opaque {
                    old_palette.palette[1][3] = 0x80;
                    old_palette.palette[2][3] = 0x80;
                    old_palette.palette[3][3] = 0x80;
                } else {
                    changed_palette = false;
                }
            }
            if changed_palette {
                *old_palette = new_palette;
            }
        }
    }

    let mut region_fmt = region.fmt.clone();
    let mut region_picture = region.picture.clone()?;

    let mut convert_chroma = true;
    for &c in chroma_list {
        if c.0 == 0 {
            break;
        }
        if region_picture.format.chroma == c {
            convert_chroma = false;
            break;
        }
    }

    let primary_chroma = chroma_list.first().copied().unwrap_or(VlcFourcc(0));

    if (apply_scale && (scale_size.w != SCALE_UNIT || scale_size.h != SCALE_UNIT)) || convert_chroma
    {
        if region.cache_is_valid() {
            let is_changed = if let Some(cachefmt) = region.cache_format() {
                dst_width != cachefmt.visible_width
                    || dst_height != cachefmt.visible_height
                    || changed_palette
                    || (convert_chroma && cachefmt.chroma != primary_chroma)
            } else {
                false
            };
            if is_changed {
                region.cache_invalidate();
            }
        }

        if !region.cache_is_valid() {
            let mut picture = Some(region_picture.clone());

            if using_palette && core.scale_yuvp.is_some() {
                if let Some(pic_in) = picture.take() {
                    if let Some(scale_yuvp) = core.scale_yuvp.as_mut() {
                        let fmt_in = pic_in.format.clone();
                        let mut fmt_out = fmt_in.clone();
                        fmt_out.chroma = primary_chroma;
                        fmt_out.palette = None;
                        let res = scale_yuvp.filter_video(&fmt_in, &fmt_out, pic_in);
                        if res.is_none() {
                            core.logs.push(SpuLogMessage {
                                level: "warn",
                                message: format!(
                                    "{} to {} conversion failed",
                                    fmt_in.chroma, fmt_out.chroma
                                ),
                            });
                        }
                        picture = res;
                    }
                }
            }

            if let Some(pic_in) = picture.take() {
                let needs_scale_or_conv = pic_in.format.visible_width != dst_width
                    || pic_in.format.visible_height != dst_height
                    || (convert_chroma && !using_palette);
                if needs_scale_or_conv {
                    if let Some(scale) = core.scale.as_mut() {
                        let mut fmt_in = pic_in.format.clone();
                        let mut fmt_out = pic_in.format.clone();
                        if using_palette {
                            fmt_in.chroma = primary_chroma;
                        }
                        if convert_chroma {
                            fmt_out.chroma = primary_chroma;
                        }
                        fmt_out.width = dst_width;
                        fmt_out.height = dst_height;
                        fmt_out.visible_width = dst_width;
                        fmt_out.visible_height = dst_height;
                        let res = scale.filter_video(&fmt_in, &fmt_out, pic_in);
                        if res.is_none() {
                            core.logs.push(SpuLogMessage {
                                level: "err",
                                message: "scaling failed".to_string(),
                            });
                        }
                        picture = res;
                    } else {
                        // Without an external scaler plugin, preserve picture with updated geometry.
                        let mut fallback = pic_in;
                        if convert_chroma && primary_chroma.0 != 0 {
                            fallback.format.chroma = primary_chroma;
                        }
                        fallback.format.width = dst_width;
                        fallback.format.height = dst_height;
                        fallback.format.visible_width = dst_width;
                        fallback.format.visible_height = dst_height;
                        picture = Some(fallback);
                    }
                } else {
                    picture = Some(pic_in);
                }
            }

            if let Some(pic) = picture {
                region.cache_assign(pic);
            }
        }

        if region.cache_is_valid() {
            if let (Some(cf), Some(cp)) = (region.cache_format(), region.cache_picture()) {
                region_fmt = cf.clone();
                region_picture = cp.clone();
            }
        }
    }

    if crop_requested {
        let (crop_x, crop_y, mut crop_width, mut crop_height) = if core.crop_highlight {
            if apply_scale {
                (
                    scale_size.scale_w(core.crop.x),
                    scale_size.scale_h(core.crop.y),
                    scale_size.scale_w(core.crop.width),
                    scale_size.scale_h(core.crop.height),
                )
            } else {
                (
                    core.crop.x,
                    core.crop.y,
                    core.crop.width,
                    core.crop.height,
                )
            }
        } else {
            (x_offset, y_offset, dst_width as i32, dst_height as i32)
        };

        if region.max_width != 0 && scale_size.scale_w(region.max_width) < crop_width {
            crop_width = scale_size.scale_w(region.max_width);
        }
        if region.max_height != 0 && scale_size.scale_h(region.max_height) < crop_height {
            crop_height = scale_size.scale_h(region.max_height);
        }

        if crop_x + crop_width <= x_offset
            || x_offset + dst_width as i32 <= crop_x
            || crop_y + crop_height <= y_offset
            || y_offset + dst_height as i32 <= crop_y
        {
            return None;
        }

        let x = crop_x.max(x_offset);
        let y = crop_y.max(y_offset);
        let x_end = (crop_x + crop_width).min(x_offset + dst_width as i32);
        let y_end = (crop_y + crop_height).min(y_offset + dst_height as i32);

        region_fmt.x_offset = (x - x_offset).max(0) as u32;
        region_fmt.y_offset = (y - y_offset).max(0) as u32;
        region_fmt.visible_width = (x_end - x).max(0) as u32;
        region_fmt.visible_height = (y_end - y).max(0) as u32;

        x_offset = x.max(0);
        y_offset = y.max(0);
    }

    let mut dst_pic = region_picture;
    dst_pic.format.x_offset = region_fmt.x_offset;
    dst_pic.format.y_offset = region_fmt.y_offset;
    dst_pic.format.visible_width = region_fmt.visible_width;
    dst_pic.format.visible_height = region_fmt.visible_height;

    let (place_x, place_width) = if !apply_scale && scale_size.w != SCALE_UNIT {
        (
            scale_size.scale_w(x_offset),
            scale_size.scale_w(region_fmt.visible_width as i32).max(0) as u32,
        )
    } else {
        (x_offset, region_fmt.visible_width)
    };
    let (place_y, place_height) = if !apply_scale && scale_size.h != SCALE_UNIT {
        (
            scale_size.scale_h(y_offset),
            scale_size.scale_h(region_fmt.visible_height as i32).max(0) as u32,
        )
    } else {
        (y_offset, region_fmt.visible_height)
    };

    let mut fade_alpha: i32 = 255;
    if subpic.b_fade && subpic.stop != VLC_TICK_INVALID && subpic.stop > subpic.start {
        let fade_start = subpic.start + 3 * (subpic.stop - subpic.start) / 4;
        if fade_start <= render_date && fade_start < subpic.stop {
            fade_alpha =
                (255 * (subpic.stop - render_date) / (subpic.stop - fade_start)) as i32;
        }
    }
    let alpha = fade_alpha * subpic.alpha * region.alpha / (255 * 255);

    Some(SubpictureRegionRendered {
        picture: dst_pic,
        place: VoutDisplayPlace {
            x: place_x,
            y: place_y,
            width: place_width,
            height: place_height,
        },
        alpha,
    })
}

#[allow(clippy::too_many_arguments)]
fn render_subpictures(
    core: &mut SpuCore,
    text_lock: &Mutex<Option<Box<dyn SpuTextRenderer>>>,
    entries: &[SpuRenderEntry],
    chroma_list: &[VlcFourcc],
    fmt_dst: &VideoFormat,
    fmt_src: &VideoFormat,
    spu_in_full_window: bool,
    video_position: &VoutDisplayPlace,
    system_now: VlcTick,
    render_subtitle_date: VlcTick,
    external_scale: bool,
) -> Option<VlcRenderSubpicture> {
    let mut subtitle_region_count = 0usize;
    let mut region_count = 0usize;
    for entry in entries {
        let subpic = lock_unpoison(&entry.subpic);
        let count = subpic.regions.len();
        if subpic.b_subtitle {
            subtitle_region_count += count;
        }
        region_count += count;
    }
    if region_count == 0 {
        return None;
    }

    let mut output = VlcRenderSubpicture {
        regions: Vec::with_capacity(region_count),
        order: lock_unpoison(&entries[entries.len() - 1].subpic).order,
    };

    let mut subtitle_area: Vec<SpuArea> = Vec::with_capacity(subtitle_region_count);
    core.subs_pos.start_update();

    for entry in entries {
        let mut subpic = lock_unpoison(&entry.subpic);
        if subpic.regions.is_empty() {
            continue;
        }

        update_original_size(core, &mut subpic, fmt_src);
        let original_width = subpic.original_picture_width;
        let original_height = subpic.original_picture_height;

        let region_len = subpic.regions.len();
        for reg_idx in 0..region_len {
            // Last-minute text rendering if not already prerendered.
            if subpic.regions[reg_idx].is_text() {
                let Some(rendered_text) = render_text_region(
                    text_lock,
                    &subpic.regions[reg_idx],
                    original_width,
                    original_height,
                    chroma_list,
                ) else {
                    continue;
                };
                subpic.regions[reg_idx] = rendered_text;
            }
            subpic.regions[reg_idx].fix_fmt();

            let (subpic_in_video, output_x, output_y, output_width, output_height) = {
                let r = &subpic.regions[reg_idx];
                let in_vid = !spu_in_full_window || !r.b_in_window;
                if in_vid {
                    (
                        true,
                        video_position.x.max(0) as u32,
                        video_position.y.max(0) as u32,
                        video_position.width,
                        video_position.height,
                    )
                } else {
                    (
                        false,
                        fmt_dst.x_offset,
                        fmt_dst.y_offset,
                        fmt_dst.visible_width,
                        fmt_dst.visible_height,
                    )
                }
            };

            let (mut sar_num, mut sar_den) = {
                let r = &subpic.regions[reg_idx];
                (r.fmt.sar_num, r.fmt.sar_den)
            };
            if sar_num == 0 || sar_den == 0 {
                let i_sar_num = (output_width as u64)
                    .saturating_mul(fmt_dst.sar_num as u64)
                    .saturating_mul(original_height as u64);
                let i_sar_den = (output_height as u64)
                    .saturating_mul(fmt_dst.sar_den as u64)
                    .saturating_mul(original_width as u64);
                let (rn, rd, _) = vlc_ureduce(i_sar_num, i_sar_den, 65536);
                sar_num = rn;
                sar_den = rd;
            }

            let scale = SpuScale::createq(
                (output_height as u64)
                    .saturating_mul(fmt_dst.sar_den as u64)
                    .saturating_mul(sar_num as u64),
                (original_height as u64)
                    .saturating_mul(fmt_dst.sar_num as u64)
                    .saturating_mul(sar_den as u64),
                output_height as u64,
                original_height as u64,
            );
            debug_assert!(scale.w != 0 && scale.h != 0);

            let mut cache_pos = None;
            let mut cached_is_in_window = false;
            let mut cached_alignment = 0;

            if subpic.b_subtitle && !subpic.regions[reg_idx].b_absolute {
                cache_pos = core
                    .subs_pos
                    .find_relative_region(&subpic, &subpic.regions[reg_idx]);
                if let Some(cp_idx) = cache_pos {
                    let cp = core.subs_pos.entries[cp_idx];
                    let r = &mut subpic.regions[reg_idx];
                    cached_is_in_window = r.b_in_window;
                    cached_alignment = r.align;
                    r.x = cp.x;
                    r.y = cp.y;
                    r.align = SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT;
                    r.b_absolute = true;
                    r.b_in_window = true;
                }
            }

            let subpic_snapshot = subpic.clone();
            let render_date = if subpic.b_subtitle {
                render_subtitle_date
            } else {
                system_now
            };
            let mut area = SpuArea::default();
            let rendered_opt = render_region(
                core,
                &mut area,
                &subpic_snapshot,
                entry.channel_order,
                &mut subpic.regions[reg_idx],
                scale,
                !external_scale,
                chroma_list,
                output_x,
                output_y,
                output_width,
                output_height,
                &subtitle_area,
                render_date,
            );

            let Some(mut rendered) = rendered_opt else {
                if cache_pos.is_some() {
                    let r = &mut subpic.regions[reg_idx];
                    r.b_absolute = false;
                    r.b_in_window = cached_is_in_window;
                    r.align = cached_alignment;
                }
                continue;
            };

            if subpic_in_video {
                rendered.place.x += video_position.x;
                rendered.place.y += video_position.y;
            }

            if let Some(cp_idx) = cache_pos {
                let r = &mut subpic.regions[reg_idx];
                r.b_absolute = false;
                r.b_in_window = cached_is_in_window;
                r.align = cached_alignment;
                debug_assert_eq!(area.x, core.subs_pos.entries[cp_idx].x);
                debug_assert_eq!(area.y, core.subs_pos.entries[cp_idx].y);
            }

            output.regions.push(rendered);

            if subpic.b_subtitle {
                subtitle_area.push(area);
                if !subpic.regions[reg_idx].b_absolute {
                    let cached_area = if !external_scale {
                        area.unscaled(scale)
                    } else {
                        area
                    };
                    core.subs_pos.add_relative_region(
                        &subpic,
                        &subpic.regions[reg_idx],
                        &cached_area,
                        cache_pos,
                    );
                }
            }
        }
    }

    core.subs_pos.finish_update();
    Some(output)
}

fn spu_prerender_text(
    text_lock: &Mutex<Option<Box<dyn SpuTextRenderer>>>,
    subpic: &mut Subpicture,
    chroma_list: &[VlcFourcc],
) {
    let original_w = subpic.original_picture_width;
    let original_h = subpic.original_picture_height;
    let mut i = 0;
    while i < subpic.regions.len() {
        if !subpic.regions[i].is_text() {
            i += 1;
            continue;
        }
        if let Some(rendered) =
            render_text_region(text_lock, &subpic.regions[i], original_w, original_h, chroma_list)
        {
            subpic.regions[i] = rendered;
            i += 1;
        } else {
            subpic.regions.remove(i);
        }
    }
}

fn spu_prerender_thread(
    prerender: Arc<PrerenderState>,
    text_lock: Arc<Mutex<Option<Box<dyn SpuTextRenderer>>>>,
) {
    let mut inner = lock_unpoison(&prerender.inner);
    while inner.live {
        if inner.queue.is_empty() || inner.chroma_list[0].0 == 0 {
            inner = wait_unpoison(&prerender.cond, inner);
            continue;
        }

        let mut best_idx = 0usize;
        let mut best_start = lock_unpoison(&inner.queue[0]).start;
        for (i, item) in inner.queue.iter().enumerate().skip(1) {
            let s = lock_unpoison(item).start;
            if best_start > s {
                best_start = s;
                best_idx = i;
            }
        }
        let subpic_handle = inner.queue.remove(best_idx);
        inner.processed = Some(Arc::clone(&subpic_handle));

        let chroma_list = inner.chroma_list;
        let mut fmtdst = inner.fmtdst.clone();
        let fmtsrc = inner.fmtsrc.clone();
        let video_pos = inner.video_position;
        let spu_in_full_window = inner.spu_in_full_window;

        fmtdst.width = video_pos.width;
        fmtdst.visible_width = video_pos.width;
        fmtdst.height = video_pos.height;
        fmtdst.visible_height = video_pos.height;
        fmtdst.sar_num = 1;
        fmtdst.sar_den = 1;

        let (display_width, display_height) = if !spu_in_full_window {
            (video_pos.width, video_pos.height)
        } else {
            (inner.fmtdst.visible_width, inner.fmtdst.visible_height)
        };

        drop(inner);

        {
            let mut subpic = lock_unpoison(&subpic_handle);
            let ts = if subpic.b_subtitle {
                subpic.start
            } else {
                0
            };
            subpic.update(&fmtsrc, &fmtdst, display_width, display_height, ts);
            if subpic.original_picture_width == 0 || subpic.original_picture_height == 0 {
                subpic.original_picture_width = fmtsrc.visible_width;
                subpic.original_picture_height = fmtsrc.visible_height;
            }
            spu_prerender_text(&text_lock, &mut subpic, &chroma_list);
        }

        inner = lock_unpoison(&prerender.inner);
        inner.processed = None;
        prerender.output_cond.notify_all();
    }
}

fn lock_unpoison<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

fn wait_unpoison<'a, T>(cvar: &Condvar, guard: MutexGuard<'a, T>) -> MutexGuard<'a, T> {
    cvar.wait(guard).unwrap_or_else(|e| e.into_inner())
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn make_video_format(w: u32, h: u32, chroma: VlcFourcc) -> VideoFormat {
        let mut fmt = VideoFormat::init(chroma);
        fmt.width = w;
        fmt.height = h;
        fmt.visible_width = w;
        fmt.visible_height = h;
        fmt.sar_num = 1;
        fmt.sar_den = 1;
        fmt
    }

    fn make_graphic_subpic(
        channel: isize,
        order: i64,
        start: VlcTick,
        stop: VlcTick,
        x: i32,
        y: i32,
        w: u32,
        h: u32,
    ) -> Subpicture {
        let mut subpic = Subpicture::new(channel);
        subpic.order = order;
        subpic.start = start;
        subpic.stop = stop;
        subpic.b_subtitle = true;
        subpic.original_picture_width = 1920;
        subpic.original_picture_height = 1080;

        let fmt = make_video_format(w, h, VLC_CODEC_RGBA);
        let pic = Picture::new(fmt.clone());
        let mut region = SubpictureRegion::new_picture(order as u64 + 1, fmt, pic);
        region.x = x;
        region.y = y;
        region.align = SUBPICTURE_ALIGN_BOTTOM;
        subpic.regions.push(region);
        subpic
    }

    #[test]
    fn scale_area_overlap_and_ureduce_math() {
        // Test vlc_ureduce exact & approximate paths
        assert_eq!(vlc_ureduce(1920, 1080, 65536), (16, 9, true));
        assert_eq!(vlc_ureduce(100, 0, 65536), (0, 1, true));
        let (n, d, exact) = vlc_ureduce(100_000, 33_333, 100);
        assert!(!exact);
        assert!(n <= 100 && d <= 100);

        // Test SpuScale & SpuArea overlap resolution (bottom-aligned moves up)
        let scale = SpuScale::create(SCALE_UNIT * 2, SCALE_UNIT * 2);
        assert_eq!(scale.scale_w(50), 100);
        assert_eq!(scale.invscale_w(100), 50);

        let existing = [SpuArea::create(100, 900, 400, 60, SpuScale::unit())];
        let mut candidate = SpuArea::create(120, 920, 300, 50, SpuScale::unit());
        assert!(candidate.overlaps(existing[0]));
        candidate.fix_overlap(&existing, SUBPICTURE_ALIGN_BOTTOM);
        assert!(!candidate.overlaps(existing[0]));
        assert_eq!(candidate.y, 850);

        candidate.move_inside(1920, 1080);
        assert_eq!(candidate.y, 850);
    }

    #[test]
    fn channel_allocation_primary_secondary_and_ephemer_expiration() {
        let mut cfg = SpuConfig::with_defaults();
        cfg.spawn_prerender_thread = false;
        let spu = SpuUnit::new(cfg);

        let (ch1, order1) = spu.register_channel_internal(Some(Box::new(LinearSpuClock::new(0))));
        let (ch2, order2) = spu.register_channel_internal(Some(Box::new(LinearSpuClock::new(0))));
        assert_eq!(ch1, VOUT_SPU_CHANNEL_OSD_COUNT as isize);
        assert_eq!(order1, VlcVoutOrder::Primary);
        assert_eq!(ch2, VOUT_SPU_CHANNEL_OSD_COUNT as isize + 1);
        assert_eq!(order2, VlcVoutOrder::Secondary);

        // Push two ephemer subtitles on ch1; the newer one should expire the older one
        let mut s1 = make_graphic_subpic(ch1, 1, vlc_tick_from_sec(1), VLC_TICK_INVALID, 0, 20, 200, 40);
        s1.b_ephemer = true;
        let mut s2 = make_graphic_subpic(ch1, 2, vlc_tick_from_sec(2), vlc_tick_from_sec(5), 0, 20, 200, 40);
        s2.b_ephemer = true;

        spu.put_subpicture(s1, vlc_tick_from_sec(2));
        spu.put_subpicture(s2, vlc_tick_from_sec(2));
        assert_eq!(spu.channel_entry_count(ch1 as usize), Some(1));

        spu.unregister_channel(ch1 as usize);
        assert_eq!(spu.channel_entry_count(ch1 as usize), None);
    }

    #[test]
    fn render_places_subtitles_resolves_overlaps_and_fades() {
        struct MockTextRenderer;
        impl SpuTextRenderer for MockTextRenderer {
            fn render(
                &mut self,
                region: &SubpictureRegion,
                _output_width: u32,
                _output_height: u32,
                chroma_list: &[VlcFourcc],
            ) -> Option<SubpictureRegion> {
                let chroma = chroma_list.first().copied().unwrap_or(VLC_CODEC_RGBA);
                let fmt = make_video_format(300, 50, chroma);
                let mut out = SubpictureRegion::new_picture(region.id, fmt.clone(), Picture::new(fmt));
                out.x = region.x;
                out.y = region.y;
                out.align = region.align;
                Some(out)
            }
        }

        let mut cfg = SpuConfig::with_defaults();
        cfg.spawn_prerender_thread = false;
        cfg.margin = 10;
        cfg.text_renderer = Some(Box::new(MockTextRenderer));
        let spu = SpuUnit::new(cfg);

        let ch = spu.register_channel();
        let mut sub1 = make_graphic_subpic(ch, 10, vlc_tick_from_sec(1), vlc_tick_from_sec(5), 0, 20, 300, 50);
        sub1.b_fade = true;
        // Second subtitle uses text region at same bottom position
        let mut sub2 = Subpicture::new(ch);
        sub2.order = 11;
        sub2.start = vlc_tick_from_sec(1);
        sub2.stop = vlc_tick_from_sec(5);
        sub2.b_subtitle = true;
        sub2.original_picture_width = 1920;
        sub2.original_picture_height = 1080;
        let mut txt_reg = SubpictureRegion::new_text(99, "Second line");
        txt_reg.x = 0;
        txt_reg.y = 20;
        txt_reg.align = SUBPICTURE_ALIGN_BOTTOM;
        sub2.regions.push(txt_reg);

        spu.put_subpicture(sub1, vlc_tick_from_sec(1));
        spu.put_subpicture(sub2, vlc_tick_from_sec(1));

        let fmt_src = make_video_format(1920, 1080, VLC_CODEC_I420_CONST);
        let fmt_dst = make_video_format(1920, 1080, VLC_CODEC_RGBA);
        let pos = VoutDisplayPlace {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };

        // Render at t = 4.5s (inside fade window [4s..5s] => 50% alpha ~ 127)
        let rendered = spu
            .render(
                None,
                &fmt_dst,
                &fmt_src,
                false,
                Some(&pos),
                vlc_tick_from_ms(4500),
                vlc_tick_from_ms(4500),
                false,
            )
            .expect("expected rendered subpictures");

        assert_eq!(rendered.order, 11);
        assert_eq!(rendered.regions.len(), 2);
        // Regions must not vertically overlap after placement
        let r0 = &rendered.regions[0].place;
        let r1 = &rendered.regions[1].place;
        assert!(r1.y + r1.height as i32 <= r0.y || r0.y + r0.height as i32 <= r1.y);
        // Fade alpha on sub1 (~127) vs full alpha on sub2 (255)
        assert!(rendered.regions[0].alpha > 120 && rendered.regions[0].alpha < 135);
        assert_eq!(rendered.regions[1].alpha, 255);
    }

    const VLC_CODEC_I420_CONST: VlcFourcc = VlcFourcc::from_bytes(*b"I420");

    #[test]
    fn highlight_crop_palette_patch_and_prerender_thread() {
        let mut cfg = SpuConfig::with_defaults();
        cfg.spawn_prerender_thread = true;
        let spu = SpuUnit::new(cfg);

        let mut hl = VlcSpuHighlight {
            x_start: 100,
            x_end: 250,
            y_start: 100,
            y_end: 180,
            palette: VideoPalette::default(),
        };
        hl.palette.entries = 4;
        // All-transparent palette triggers DVD menu 0x80 alpha fallback when old palette is also transparent
        spu.set_highlight(Some(&hl));

        let ch = spu.register_channel();
        let mut sub = Subpicture::new(ch);
        sub.order = 1;
        sub.start = vlc_tick_from_sec(1);
        sub.stop = vlc_tick_from_sec(4);
        sub.original_picture_width = 720;
        sub.original_picture_height = 480;

        let mut fmt = make_video_format(200, 100, VLC_CODEC_YUVP);
        let mut pal = VideoPalette::default();
        pal.entries = 4;
        fmt.palette = Some(pal);
        let pic = Picture::new(fmt.clone());
        let mut region = SubpictureRegion::new_picture(7, fmt, pic);
        region.b_absolute = true;
        region.x = 50;
        region.y = 50;
        sub.regions.push(region);

        spu.put_subpicture(sub, vlc_tick_from_sec(1));

        let fmt_src = make_video_format(720, 480, VLC_CODEC_I420_CONST);
        let fmt_dst = make_video_format(720, 480, VLC_CODEC_RGBA);
        let pos = VoutDisplayPlace {
            x: 0,
            y: 0,
            width: 720,
            height: 480,
        };

        let rendered = spu
            .render(
                Some(&[VLC_CODEC_YUVP]),
                &fmt_dst,
                &fmt_src,
                false,
                Some(&pos),
                vlc_tick_from_sec(2),
                vlc_tick_from_sec(2),
                false,
            )
            .expect("expected cropped highlight region");

        assert_eq!(rendered.regions.len(), 1);
        assert_eq!(rendered.regions[0].place.x, 100);
        assert_eq!(rendered.regions[0].place.y, 100);
        assert_eq!(rendered.regions[0].place.width, 150);
        assert_eq!(rendered.regions[0].place.height, 50);
        assert_eq!(rendered.regions[0].picture.format.x_offset, 50);
        assert_eq!(rendered.regions[0].picture.format.y_offset, 50);

        let patched_pal = rendered.regions[0]
            .picture
            .format
            .palette
            .as_ref()
            .expect("palette present");
        assert_eq!(patched_pal.palette[1][3], 0x80);
        spu.destroy();
    }
}
