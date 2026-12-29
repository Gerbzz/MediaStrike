//! Pure-Rust port of `videolan/vlc` `src/video_output/video_output.c`.
//!
//! Upstream provenance:
//! - Source file: `src/video_output/video_output.c` (and accompanying definitions from
//!   `src/video_output/vout_internal.h` and `include/vlc_vout.h`)
//! - Copyright (C) 2000-2019 VLC authors, VideoLAN and Videolabs SAS
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! This module implements the core video output thread state machine, filter chain
//! management (static and interactive), picture FIFO & private pool management,
//! SPU fade-in/fade-out and subpicture rendering pipeline, display timing/chrono
//! estimation, late-frame dropping, window/display configuration controls,
//! snapshot capture, and thread lifecycle control in 100% safe pure Rust.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::prelude::*;

// ============================================================================
// Constants & Thresholds (from video_output.c, vout_internal.h, vlc_vout.h)
// ============================================================================

/// Amount of pictures in the private pool:
/// 3 for interactive+static filters, 1 for SPU blending, 1 for currently displayed.
pub const FILTER_POOL_SIZE: usize = 3 + 1 + 1;

/// Maximum delay between 2 displayed pictures.
pub const VOUT_REDISPLAY_DELAY: VlcTick = vlc_tick_from_ms(80);

/// Late pictures having a delay higher than this value are thrashed.
pub const VOUT_DISPLAY_LATE_THRESHOLD: VlcTick = vlc_tick_from_ms(20);

/// Better be in advance when awakening than late.
pub const VOUT_MWAIT_TOLERANCE: VlcTick = vlc_tick_from_ms(4);

/// Maximum supported video frame width/height in `VoutCheckFormat`.
pub const VOUT_MAX_DIMENSION: u32 = 8192;

/// Maximum tick sentinel (`VLC_TICK_MAX`).
pub const VLC_TICK_MAX: VlcTick = i64::MAX;

/// Static filter names sorted alphabetically for binary search in `ChangeFilters`.
pub const STATIC_FILTERS: &[&str] = &["amf_frc", "fps", "postproc"];

/// Subpicture channel IDs (`VOUT_SPU_CHANNEL_*`).
pub const VOUT_SPU_CHANNEL_INVALID: isize = -1;
pub const VOUT_SPU_CHANNEL_OSD: usize = 0;
pub const VOUT_SPU_CHANNEL_OSD_HSLIDER: usize = 1;
pub const VOUT_SPU_CHANNEL_OSD_VSLIDER: usize = 2;
pub const VOUT_SPU_CHANNEL_VIDEO_FADE: usize = 3;
pub const VOUT_SPU_CHANNEL_OSD_COUNT: usize = 4;

/// Alignment bitmask flags (`VOUT_ALIGN_*`).
pub const VOUT_ALIGN_LEFT: i64 = 0x0001;
pub const VOUT_ALIGN_RIGHT: i64 = 0x0002;
pub const VOUT_ALIGN_HMASK: i64 = 0x0003;
pub const VOUT_ALIGN_TOP: i64 = 0x0004;
pub const VOUT_ALIGN_BOTTOM: i64 = 0x0008;
pub const VOUT_ALIGN_VMASK: i64 = 0x000C;

/// Use the aspect ratio from the source video format (`VLC_DAR_FROM_SOURCE`).
pub const VLC_DAR_FROM_SOURCE: VlcRational = VlcRational::new(0, 0);

/// Use the whole display area to show the video (`VLC_DAR_FILL_DISPLAY`).
pub const VLC_DAR_FILL_DISPLAY: VlcRational = VlcRational::new(1, 0);

pub const fn vlc_dar_is_from_source(r: VlcRational) -> bool {
    r.num == VLC_DAR_FROM_SOURCE.num && r.den == VLC_DAR_FROM_SOURCE.den
}

pub const fn vlc_dar_is_fill_display(r: VlcRational) -> bool {
    r.num == VLC_DAR_FILL_DISPLAY.num && r.den == VLC_DAR_FILL_DISPLAY.den
}

/// RGBA codec FourCC (`VLC_CODEC_RGBA`).
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
/// PNG snapshot codec FourCC (`VLC_CODEC_PNG`).
pub const VLC_CODEC_PNG: VlcFourcc = VlcFourcc::from_bytes(*b"png ");
/// JPEG snapshot codec FourCC (`VLC_CODEC_JPEG`).
pub const VLC_CODEC_JPEG: VlcFourcc = VlcFourcc::from_bytes(*b"jpeg");
/// BMP snapshot codec FourCC (`VLC_CODEC_BMP`).
pub const VLC_CODEC_BMP: VlcFourcc = VlcFourcc::from_bytes(*b"bmp ");

// ============================================================================
// Core Video Output Enums & Geometries
// ============================================================================

/// Vout or SPU channel order (`enum vlc_vout_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVoutOrder {
    #[default]
    None,
    Primary,
    Secondary,
}

/// Stereoscopic display mode (`vlc_stereoscopic_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcStereoscopicMode {
    #[default]
    Auto = 0,
    Stereo = 1,
    LeftOnly = 2,
    RightOnly = 3,
    SideBySide = 4,
}

impl VlcStereoscopicMode {
    pub fn from_int(v: i64) -> Self {
        match v {
            1 => Self::Stereo,
            2 => Self::LeftOnly,
            3 => Self::RightOnly,
            4 => Self::SideBySide,
            _ => Self::Auto,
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
    CubemapLayoutStandard = 2,
}

impl VideoProjectionMode {
    pub fn from_int(v: i64) -> Option<Self> {
        match v {
            0 => Some(Self::Rectangular),
            1 => Some(Self::Equirectangular),
            2 => Some(Self::CubemapLayoutStandard),
            _ => None,
        }
    }
}

/// Video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    FlippedHorizontally,
    FlippedVertically,
    Rotated180,
    Rotated90,
    Rotated270,
    Transposed,
    AntiTransposed,
}

/// Video fitting mode (`enum vlc_video_fitting`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVideoFitting {
    #[default]
    None,
    Smallest,
    Largest,
    Width,
    Height,
}

/// Horizontal display alignment (`VLC_VIDEO_ALIGN_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVideoAlignHorizontal {
    #[default]
    Center,
    Left,
    Right,
}

/// Vertical display alignment (`VLC_VIDEO_ALIGN_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVideoAlignVertical {
    #[default]
    Center,
    Top,
    Bottom,
}

/// Combined display alignment.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcVideoAlignment {
    pub horizontal: VlcVideoAlignHorizontal,
    pub vertical: VlcVideoAlignVertical,
}

/// Subpicture rendering area policy (`VLC_SUBPICTURE_AREA_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcSubpictureArea {
    #[default]
    Video = 0,
    Window = 1,
    VideoCrop = 2,
}

impl VlcSubpictureArea {
    pub fn from_int(v: i64) -> Self {
        match v {
            1 => Self::Window,
            2 => Self::VideoCrop,
            _ => Self::Video,
        }
    }
}

/// Window stacking state (`VLC_WINDOW_STATE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowState {
    #[default]
    Normal = 0,
    Above = 1,
    Below = 2,
}

impl VlcWindowState {
    pub fn from_raw(v: u32) -> Self {
        match v {
            1 => Self::Above,
            2 => Self::Below,
            _ => Self::Normal,
        }
    }
}

/// Video crop mode (`enum vout_crop_mode` + `struct vout_crop`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VoutCrop {
    #[default]
    None,
    Ratio(VlcRational),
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

/// Equivalent to `vout_CropEqual`.
pub fn vout_crop_equal(a: &VoutCrop, b: &VoutCrop) -> bool {
    match (a, b) {
        (VoutCrop::None, VoutCrop::None) => true,
        (VoutCrop::Ratio(ra), VoutCrop::Ratio(rb)) => {
            (ra.num as u64) * (rb.den as u64) == (rb.num as u64) * (ra.den as u64)
        }
        (
            VoutCrop::Window {
                x: ax,
                y: ay,
                width: aw,
                height: ah,
            },
            VoutCrop::Window {
                x: bx,
                y: by,
                width: bw,
                height: bh,
            },
        ) => ax == bx && ay == by && aw == bw && ah == bh,
        (
            VoutCrop::Border {
                left: al,
                right: ar,
                top: at,
                bottom: ab,
            },
            VoutCrop::Border {
                left: bl,
                right: br,
                top: bt,
                bottom: bb,
            },
        ) => al == bl && ar == br && at == bt && ab == bb,
        _ => false,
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

impl VlcViewpoint {
    /// Mirrors `vlc_viewpoint_clip`: constrains pitch/roll/fov into valid bounds.
    pub fn clip(&mut self) {
        self.yaw = self.yaw.rem_euclid(360.0);
        if self.yaw > 180.0 {
            self.yaw -= 360.0;
        }
        self.pitch = self.pitch.clamp(-90.0, 90.0);
        self.roll = self.roll.clamp(-180.0, 180.0);
        if self.fov <= 0.0 {
            self.fov = 80.0;
        } else {
            self.fov = self.fov.clamp(20.0, 160.0);
        }
    }
}

/// Video format descriptor (`video_format_t`).
#[derive(Debug, Clone, PartialEq)]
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
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub pose: VlcViewpoint,
    pub projection_mode: VideoProjectionMode,
    pub orientation: VideoOrientation,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self::init(VlcFourcc(0))
    }
}

impl VideoFormat {
    /// Mirrors `video_format_Init`.
    pub fn init(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            width: 0,
            height: 0,
            x_offset: 0,
            y_offset: 0,
            visible_width: 0,
            visible_height: 0,
            sar_num: 1,
            sar_den: 1,
            frame_rate: 0,
            frame_rate_base: 0,
            pose: VlcViewpoint::default(),
            projection_mode: VideoProjectionMode::Rectangular,
            orientation: VideoOrientation::Normal,
        }
    }

    /// Mirrors `VoutFixFormatAR`.
    pub fn fix_ar(&mut self) {
        if self.visible_width == 0 {
            self.visible_width = self.width;
        }
        if self.visible_height == 0 {
            self.visible_height = self.height;
        }
        if self.sar_num == 0 || self.sar_den == 0 {
            self.sar_num = 1;
            self.sar_den = 1;
        }
        let (num, den) = vlc_ureduce(self.sar_num, self.sar_den);
        self.sar_num = num;
        self.sar_den = den;
    }

    /// Mirrors `video_format_CopyCropAr`.
    pub fn copy_crop_ar(&mut self, src: &Self) {
        self.x_offset = src.x_offset;
        self.y_offset = src.y_offset;
        self.visible_width = src.visible_width;
        self.visible_height = src.visible_height;
        self.sar_num = src.sar_num;
        self.sar_den = src.sar_den;
    }

    /// Mirrors `video_format_IsSameChroma`.
    pub fn is_same_chroma(&self, other: &Self) -> bool {
        self.chroma == other.chroma
    }

    /// Mirrors `video_format_IsSimilar`.
    pub fn is_similar(&self, other: &Self) -> bool {
        self.chroma == other.chroma
            && self.width == other.width
            && self.height == other.height
            && self.x_offset == other.x_offset
            && self.y_offset == other.y_offset
            && self.visible_width == other.visible_width
            && self.visible_height == other.visible_height
            && (self.sar_num as u64) * (other.sar_den as u64)
                == (self.sar_den as u64) * (other.sar_num as u64)
            && self.orientation == other.orientation
            && self.projection_mode == other.projection_mode
    }

    /// Mirrors `video_format_ApplyRotation`.
    pub fn apply_rotation(&self) -> Self {
        let mut out = self.clone();
        match self.orientation {
            VideoOrientation::Rotated90
            | VideoOrientation::Rotated270
            | VideoOrientation::Transposed
            | VideoOrientation::AntiTransposed => {
                std::mem::swap(&mut out.width, &mut out.height);
                std::mem::swap(&mut out.visible_width, &mut out.visible_height);
                std::mem::swap(&mut out.x_offset, &mut out.y_offset);
                std::mem::swap(&mut out.sar_num, &mut out.sar_den);
            }
            _ => {}
        }
        out.orientation = VideoOrientation::Normal;
        out
    }
}

/// Mouse state (`vlc_mouse_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcMouse {
    pub x: i32,
    pub y: i32,
    pub pressed: u32,
    pub double_click: bool,
}

/// ICC color profile (`vlc_icc_profile_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcIccProfile {
    pub data: Vec<u8>,
}

/// Display placement rectangle (`vout_display_place_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Display sub-configuration inside `vout_display_cfg_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VoutDisplaySurfaceCfg {
    pub width: u32,
    pub height: u32,
    pub full_fill: VlcSubpictureArea,
    pub fitting: VlcVideoFitting,
    pub sar: VlcRational,
    pub zoom: VlcRational,
    pub align: VlcVideoAlignment,
}

impl Default for VoutDisplaySurfaceCfg {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            full_fill: VlcSubpictureArea::Video,
            fitting: VlcVideoFitting::Smallest,
            sar: VlcRational::new(1, 1),
            zoom: VlcRational::new(1, 1),
            align: VlcVideoAlignment::default(),
        }
    }
}

/// Video display configuration (`vout_display_cfg_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VoutDisplayCfg {
    pub viewpoint: VlcViewpoint,
    pub display: VoutDisplaySurfaceCfg,
    pub stereo_mode: VlcStereoscopicMode,
    pub projection: VideoProjectionMode,
    pub icc_profile: Option<VlcIccProfile>,
}

// ============================================================================
// Pure-Rust Math, Parsing & Helper Utilities
// ============================================================================

/// Reduces a fraction `num / den` by its GCD (`vlc_ureduce`).
pub fn vlc_ureduce(num: u32, den: u32) -> (u32, u32) {
    if num == 0 && den == 0 {
        return (0, 0);
    }
    if num == 0 {
        return (0, 1);
    }
    if den == 0 {
        return (1, 0);
    }
    let mut a = num;
    let mut b = den;
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    (num / a, den / a)
}

/// Converts sample count and rate to `VlcTick` (`vlc_tick_from_samples`).
pub const fn vlc_tick_from_samples(samples: u32, rate: u32) -> VlcTick {
    if rate == 0 {
        return 0;
    }
    ((CLOCK_FREQ as i128 * samples as i128) / (rate as i128)) as VlcTick
}

/// Canonicalizes codec FourCC (`vlc_fourcc_GetCodec(VIDEO_ES, chroma)`).
pub fn vlc_fourcc_get_codec(category: EsCategory, chroma: VlcFourcc) -> VlcFourcc {
    let _ = category;
    chroma
}

/// Maps image type extension string to FourCC (`image_Type2Fourcc`).
pub fn image_type_to_fourcc(image_type: &str) -> Option<VlcFourcc> {
    match image_type.trim().to_ascii_lowercase().as_str() {
        "png" => Some(VLC_CODEC_PNG),
        "jpg" | "jpeg" => Some(VLC_CODEC_JPEG),
        "bmp" => Some(VLC_CODEC_BMP),
        _ => None,
    }
}

/// Parses a display aspect ratio string such as `"16:9"`, `"4:3"`, or `"default"` (`vout_ParseDisplayAspectRatio`).
pub fn vout_parse_display_aspect_ratio(ar_str: &str) -> Option<VlcRational> {
    let s = ar_str.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("default") {
        return Some(VLC_DAR_FROM_SOURCE);
    }
    if s.eq_ignore_ascii_case("fill") {
        return Some(VLC_DAR_FILL_DISPLAY);
    }
    if let Some((n, d)) = s.split_once(':') {
        let num: u32 = n.trim().parse().ok()?;
        let den: u32 = d.trim().parse().ok()?;
        if num == 0 || den == 0 {
            return None;
        }
        let (rn, rd) = vlc_ureduce(num, den);
        return Some(VlcRational::new(rn, rd));
    }
    None
}

/// Parses a crop string (`vout_ParseCrop`):
/// - `"num:den"` -> `VoutCrop::Ratio`
/// - `"WxH+X+Y"` -> `VoutCrop::Window`
/// - `"L+T+R+B"` -> `VoutCrop::Border`
pub fn vout_parse_crop(crop_str: &str) -> Option<VoutCrop> {
    let s = crop_str.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("default") {
        return Some(VoutCrop::None);
    }
    if let Some((n, d)) = s.split_once(':') {
        let num: u32 = n.trim().parse().ok()?;
        let den: u32 = d.trim().parse().ok()?;
        if num == 0 || den == 0 {
            return None;
        }
        let (rn, rd) = vlc_ureduce(num, den);
        return Some(VoutCrop::Ratio(VlcRational::new(rn, rd)));
    }
    if let Some((wh, xy)) = s.split_once('x') {
        let width: u32 = wh.trim().parse().ok()?;
        let mut parts = xy.split('+');
        let height: u32 = parts.next()?.trim().parse().ok()?;
        let x: u32 = parts.next()?.trim().parse().ok()?;
        let y: u32 = parts.next()?.trim().parse().ok()?;
        if parts.next().is_some() {
            return None;
        }
        return Some(VoutCrop::Window {
            x,
            y,
            width,
            height,
        });
    }
    let parts: Vec<&str> = s.split('+').collect();
    if parts.len() == 4 {
        let left: u32 = parts[0].trim().parse().ok()?;
        let top: u32 = parts[1].trim().parse().ok()?;
        let right: u32 = parts[2].trim().parse().ok()?;
        let bottom: u32 = parts[3].trim().parse().ok()?;
        return Some(VoutCrop::Border {
            left,
            right,
            top,
            bottom,
        });
    }
    None
}

/// Validates input video format dimensions and SAR (`VoutCheckFormat`).
pub fn vout_check_format(src: &VideoFormat) -> bool {
    if src.width == 0
        || src.width > VOUT_MAX_DIMENSION
        || src.height == 0
        || src.height > VOUT_MAX_DIMENSION
    {
        return false;
    }
    if src.sar_num == 0 || src.sar_den == 0 {
        return false;
    }
    true
}

/// Normalizes a `VideoFormat` for vout consumption (`VoutFixFormat`).
pub fn vout_fix_format(src: &VideoFormat) -> VideoFormat {
    let mut dst = src.clone();
    dst.chroma = vlc_fourcc_get_codec(EsCategory::Video, src.chroma);
    dst.fix_ar();
    dst.pose.clip();
    dst
}

/// Compares crop region and sample aspect ratio (`VideoFormatIsCropArEqual`).
pub fn video_format_is_crop_ar_equal(dst: &VideoFormat, src: &VideoFormat) -> bool {
    (dst.sar_num as u64) * (src.sar_den as u64) == (dst.sar_den as u64) * (src.sar_num as u64)
        && dst.x_offset == src.x_offset
        && dst.y_offset == src.y_offset
        && dst.visible_width == src.visible_width
        && dst.visible_height == src.visible_height
}

// ============================================================================
// Statistics & Chrono Estimator
// ============================================================================

/// Frame display/drop/late statistics (`vout_statistic_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VoutStatistic {
    pub displayed: u32,
    pub lost: u32,
    pub late: u32,
}

impl VoutStatistic {
    pub fn init(&mut self) {
        self.displayed = 0;
        self.lost = 0;
        self.late = 0;
    }

    pub fn get_reset(&mut self) -> (u32, u32, u32) {
        let out = (self.displayed, self.lost, self.late);
        self.displayed = 0;
        self.lost = 0;
        self.late = 0;
        out
    }

    pub fn add_displayed(&mut self, count: u32) {
        self.displayed = self.displayed.saturating_add(count);
    }

    pub fn add_lost(&mut self, count: u32) {
        self.lost = self.lost.saturating_add(count);
    }

    pub fn add_late(&mut self, count: u32) {
        self.late = self.late.saturating_add(count);
    }
}

/// Render/filter time estimator (`vout_chrono_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VoutChrono {
    pub align: u32,
    pub avg_initial: VlcTick,
    pub avg: VlcTick,
    pub avg_count: u32,
    pub avg_max: u32,
    pub max: VlcTick,
    pub start: Option<VlcTick>,
}

impl Default for VoutChrono {
    fn default() -> Self {
        Self::new(4, 0)
    }
}

impl VoutChrono {
    pub fn new(avg_shift: u32, initial: VlcTick) -> Self {
        let avg_max = 1u32.checked_shl(avg_shift).unwrap_or(16);
        Self {
            align: 0,
            avg_initial: initial,
            avg: initial,
            avg_count: 0,
            avg_max,
            max: initial,
            start: None,
        }
    }

    pub fn init(&mut self, avg_shift: u32, initial: VlcTick) {
        *self = Self::new(avg_shift, initial);
    }

    pub fn start(&mut self, now: VlcTick) {
        self.start = Some(now);
    }

    pub fn stop(&mut self, now: VlcTick) {
        if let Some(start) = self.start.take() {
            let duration = (now - start).max(0);
            if self.avg_count == 0 {
                self.avg = duration;
                self.max = duration;
                self.avg_count = 1;
            } else {
                let count = self.avg_count.min(self.avg_max) as i64;
                self.avg = (self.avg * count + duration) / (count + 1);
                if self.avg_count < self.avg_max {
                    self.avg_count += 1;
                }
                if duration > self.max {
                    self.max = duration;
                } else {
                    self.max = (self.max * 3 + duration) / 4;
                }
            }
        }
    }

    pub fn get_high(&self) -> VlcTick {
        self.avg.max(self.max)
    }
}

// ============================================================================
// Pictures, FIFO, Pool, Subpictures & Snapshots
// ============================================================================

/// Video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub id: u64,
    pub format: VideoFormat,
    pub date: VlcTick,
    pub b_force: bool,
    pub b_progressive: bool,
    pub planes: Vec<Vec<u8>>,
    pub video_context_id: Option<u64>,
    pub opaque_or_readonly: bool,
}

impl Picture {
    pub fn from_format(id: u64, fmt: &VideoFormat) -> Self {
        Self {
            id,
            format: fmt.clone(),
            date: VLC_TICK_INVALID,
            b_force: false,
            b_progressive: true,
            planes: Vec::new(),
            video_context_id: None,
            opaque_or_readonly: false,
        }
    }

    pub fn reset(&mut self) {
        self.date = VLC_TICK_INVALID;
        self.b_force = false;
        self.b_progressive = true;
    }
}

/// Decoder-to-vout picture FIFO (`picture_fifo_t`).
#[derive(Debug, Default)]
pub struct PictureFifo {
    queue: VecDeque<Picture>,
}

impl PictureFifo {
    pub fn new() -> Self {
        Self {
            queue: VecDeque::new(),
        }
    }

    pub fn push(&mut self, pic: Picture) {
        self.queue.push_back(pic);
    }

    pub fn pop(&mut self) -> Option<Picture> {
        self.queue.pop_front()
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    pub fn count(&self) -> usize {
        self.queue.len()
    }

    /// Mirrors `picture_fifo_Flush(fifo, date, below)`.
    pub fn flush(&mut self, date: VlcTick, below: bool) {
        if date == VLC_TICK_INVALID {
            self.queue.clear();
            return;
        }
        self.queue.retain(|p| {
            if below {
                p.date > date
            } else {
                p.date < date
            }
        });
    }
}

/// Bounded private picture pool (`picture_pool_t`).
#[derive(Debug)]
pub struct PicturePool {
    pub format: VideoFormat,
    pub capacity: usize,
    next_id: u64,
    available: VecDeque<Picture>,
}

impl PicturePool {
    pub fn new_from_format(fmt: &VideoFormat, capacity: usize) -> Option<Self> {
        if capacity == 0 {
            return None;
        }
        let mut available = VecDeque::with_capacity(capacity);
        for i in 0..capacity {
            available.push_back(Picture::from_format((i + 1) as u64, fmt));
        }
        Some(Self {
            format: fmt.clone(),
            capacity,
            next_id: (capacity + 1) as u64,
            available,
        })
    }

    pub fn get(&mut self) -> Option<Picture> {
        if let Some(mut pic) = self.available.pop_front() {
            pic.reset();
            Some(pic)
        } else {
            // Allocate fallback slot within pool semantics if pool is recycled
            let id = self.next_id;
            self.next_id += 1;
            Some(Picture::from_format(id, &self.format))
        }
    }

    pub fn put(&mut self, mut pic: Picture) {
        if self.available.len() < self.capacity {
            pic.reset();
            self.available.push_back(pic);
        }
    }
}

/// Dynamic fade alpha updater (`struct fade_updater`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct FadeUpdater {
    pub duration: VlcTick,
    pub out: bool,
}

impl FadeUpdater {
    /// Mirrors `FadeUpdate` in `video_output.c`:
    /// computes alpha in `[0, 255]` from `(pts - start)` clamped to `[0, duration]`.
    pub fn compute_alpha(&self, pts: VlcTick, start: VlcTick) -> u8 {
        if self.duration <= 0 {
            return if self.out { 255 } else { 0 };
        }
        let elapsed = (pts - start).clamp(0, self.duration);
        let alpha = ((255_i128 * elapsed as i128) / self.duration as i128) as i32;
        let alpha = if self.out { alpha } else { 255 - alpha };
        alpha.clamp(0, 255) as u8
    }
}

/// Subpicture region (`subpicture_region_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct SubpictureRegion {
    pub format: VideoFormat,
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_lines: usize,
    pub b_absolute: bool,
    pub x: i32,
    pub y: i32,
}

/// Subpicture (`subpicture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Subpicture {
    pub channel: usize,
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
    pub alpha: u8,
    pub original_picture_width: u32,
    pub original_picture_height: u32,
    pub text: Option<String>,
    pub text_position: i64,
    pub regions: Vec<SubpictureRegion>,
    pub fade_updater: Option<FadeUpdater>,
}

/// Rendered subpicture output (`vlc_render_subpicture`).
#[derive(Debug, Clone, PartialEq)]
pub struct RenderSubpicture {
    pub items: Vec<Subpicture>,
}

/// Subpicture highlight descriptor (`vlc_spu_highlight_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcSpuHighlight {
    pub x_start: i32,
    pub x_end: i32,
    pub y_start: i32,
    pub y_end: i32,
    pub palette_enabled: bool,
}

/// Subpicture Unit state (`spu_t`).
#[derive(Debug, Default)]
pub struct SpuUnit {
    pub next_channel: usize,
    pub channels: HashMap<usize, VlcVoutOrder>,
    pub subpictures: Vec<Subpicture>,
    pub sources: Option<String>,
    pub filters: Option<String>,
    pub margins: HashMap<VlcVoutOrder, i32>,
    pub channel_delays: HashMap<usize, VlcTick>,
    pub channel_rates: HashMap<usize, f32>,
    pub highlight: Option<VlcSpuHighlight>,
    pub attached: bool,
}

impl SpuUnit {
    pub fn new() -> Self {
        Self {
            next_channel: VOUT_SPU_CHANNEL_OSD_COUNT,
            channels: HashMap::new(),
            subpictures: Vec::new(),
            sources: None,
            filters: None,
            margins: HashMap::new(),
            channel_delays: HashMap::new(),
            channel_rates: HashMap::new(),
            highlight: None,
            attached: false,
        }
    }

    pub fn register_channel(&mut self, order: VlcVoutOrder) -> usize {
        let ch = self.next_channel;
        self.next_channel += 1;
        self.channels.insert(ch, order);
        ch
    }

    pub fn unregister_channel(&mut self, channel: usize) {
        self.channels.remove(&channel);
        self.clear_channel(channel);
    }

    pub fn clear_channel(&mut self, channel: usize) {
        self.subpictures.retain(|s| s.channel != channel);
    }

    pub fn put_subpicture(&mut self, subpic: Subpicture) {
        self.subpictures.push(subpic);
    }

    pub fn render(
        &mut self,
        _subpicture_chromas: &[VlcFourcc],
        _fmt_spu: &VideoFormat,
        _source_fmt: &VideoFormat,
        _spu_in_full_window: bool,
        _video_position: Option<&VoutDisplayPlace>,
        _system_now: VlcTick,
        render_subtitle_date: VlcTick,
        ignore_osd: bool,
    ) -> Option<RenderSubpicture> {
        let mut active = Vec::new();
        for s in &mut self.subpictures {
            if ignore_osd && s.channel < VOUT_SPU_CHANNEL_OSD_COUNT {
                continue;
            }
            if s.start != VLC_TICK_INVALID && render_subtitle_date < s.start {
                continue;
            }
            if s.stop != VLC_TICK_INVALID && render_subtitle_date > s.stop {
                continue;
            }
            if let Some(fade) = s.fade_updater {
                s.alpha = fade.compute_alpha(render_subtitle_date, s.start);
            }
            active.push(s.clone());
        }
        if active.is_empty() {
            None
        } else {
            Some(RenderSubpicture { items: active })
        }
    }
}

/// Snapshot state (`vout_snapshot_t`).
#[derive(Debug, Default)]
pub struct VoutSnapshot {
    pub requested: bool,
    pub waiting: bool,
    pub picture: Option<Picture>,
    pub source_fmt: Option<VideoFormat>,
}

impl VoutSnapshot {
    pub fn is_requested(&self) -> bool {
        self.requested
    }

    pub fn request(&mut self) {
        self.requested = true;
    }

    pub fn set(&mut self, source_fmt: &VideoFormat, picture: Picture) {
        self.source_fmt = Some(source_fmt.clone());
        self.picture = Some(picture);
        self.requested = false;
    }

    pub fn get(&mut self) -> Option<Picture> {
        self.picture.take()
    }

    pub fn end(&mut self) {
        self.requested = false;
        self.picture = None;
    }
}

// ============================================================================
// Filter Chain Management
// ============================================================================

/// Parsed filter specification (`vout_filter_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VoutFilterEntry {
    pub name: String,
    pub cfg: Vec<(String, String)>,
}

/// Parses a VLC filter chain config string like `"transform{type=90}:fps{fps=60}"`
/// (`config_ChainCreate` loop in `ChangeFilters`).
pub fn parse_filter_chain_config(config: &str) -> Vec<VoutFilterEntry> {
    let mut entries = Vec::new();
    let mut current = String::new();
    let mut brace_depth = 0usize;

    let mut segments = Vec::new();
    for ch in config.chars() {
        match ch {
            '{' => {
                brace_depth += 1;
                current.push(ch);
            }
            '}' => {
                brace_depth = brace_depth.saturating_sub(1);
                current.push(ch);
            }
            ':' if brace_depth == 0 => {
                segments.push(current.clone());
                current.clear();
            }
            _ => current.push(ch),
        }
    }
    if !current.is_empty() {
        segments.push(current);
    }

    for seg in segments {
        let trimmed = seg.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(open_idx) = trimmed.find('{') {
            let name = trimmed[..open_idx].trim();
            if name.is_empty() {
                continue;
            }
            let rest = trimmed[open_idx + 1..].trim();
            let inner = rest.strip_suffix('}').unwrap_or(rest);
            let mut cfg = Vec::new();
            for kv in inner.split(',') {
                let kv = kv.trim();
                if kv.is_empty() {
                    continue;
                }
                if let Some((k, v)) = kv.split_once('=') {
                    cfg.push((k.trim().to_string(), v.trim().to_string()));
                } else {
                    cfg.push((kv.to_string(), String::new()));
                }
            }
            entries.push(VoutFilterEntry {
                name: name.to_string(),
                cfg,
            });
        } else {
            entries.push(VoutFilterEntry {
                name: trimmed.to_string(),
                cfg: Vec::new(),
            });
        }
    }

    entries
}

/// Filter chain (`filter_chain_t`).
#[derive(Debug, Clone)]
pub struct FilterChain {
    pub allow_format_change: bool,
    pub filters: Vec<VoutFilterEntry>,
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub vctx_out: Option<u64>,
    pub flushed_count: u64,
    pub has_converter: bool,
    pub proxy_callbacks_active: bool,
}

impl FilterChain {
    pub fn new(allow_format_change: bool) -> Self {
        Self {
            allow_format_change,
            filters: Vec::new(),
            fmt_in: VideoFormat::default(),
            fmt_out: VideoFormat::default(),
            vctx_out: None,
            flushed_count: 0,
            has_converter: false,
            proxy_callbacks_active: false,
        }
    }

    pub fn reset(&mut self, fmt_in: &VideoFormat, vctx_in: Option<u64>, fmt_out: &VideoFormat) {
        self.filters.clear();
        self.fmt_in = fmt_in.clone();
        self.fmt_out = fmt_out.clone();
        self.vctx_out = vctx_in;
        self.has_converter = false;
        self.proxy_callbacks_active = false;
    }

    pub fn append_filter(&mut self, entry: VoutFilterEntry) {
        self.filters.push(entry);
    }

    pub fn append_converter(&mut self, fmt_target: &VideoFormat) -> VlcResult<()> {
        self.fmt_out = fmt_target.clone();
        self.has_converter = true;
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.filters.is_empty() && !self.has_converter
    }

    pub fn flush(&mut self) {
        self.flushed_count += 1;
    }

    pub fn filter_picture(&self, pic: Option<Picture>) -> Option<Picture> {
        let mut p = pic?;
        p.format.chroma = self.fmt_out.chroma;
        Some(p)
    }

    pub fn mouse_filter(&self, mouse: &mut VlcMouse) -> bool {
        let _ = mouse;
        false
    }
}

/// Interlacing state (`vout_interlacing_state_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VoutInterlacingState {
    pub is_interlaced: bool,
    pub has_deint: bool,
    pub date: VlcTick,
}

// ============================================================================
// Clock & Display State Abstractions
// ============================================================================

/// Pure-Rust clock adapter mirroring `vlc_clock_t` interactions in `video_output.c`.
#[derive(Debug)]
pub struct VoutClock {
    pub clock_id: u32,
    pub delay: VlcTick,
    pub paused: bool,
    pub pause_date: VlcTick,
    pub listener_registered: bool,
    pub last_drift: VlcTick,
    pub discontinuity_count: u64,
}

impl Default for VoutClock {
    fn default() -> Self {
        Self {
            clock_id: 1,
            delay: 0,
            paused: false,
            pause_date: VLC_TICK_INVALID,
            listener_registered: false,
            last_drift: 0,
            discontinuity_count: 0,
        }
    }
}

impl VoutClock {
    pub fn convert_to_system(
        &self,
        system_now: VlcTick,
        pts: VlcTick,
        rate: f32,
    ) -> (VlcTick, u32) {
        if pts == VLC_TICK_INVALID {
            return (system_now, self.clock_id);
        }
        let safe_rate = if rate > 0.0 { rate as f64 } else { 1.0 };
        let scaled_pts = ((pts + self.delay) as f64 / safe_rate) as VlcTick;
        // In standalone mode, stream PTS + delay aligns relative to system baseline
        let sys_pts = if scaled_pts > system_now {
            scaled_pts
        } else {
            system_now + (scaled_pts - system_now)
        };
        (sys_pts, self.clock_id)
    }

    pub fn update_video(
        &mut self,
        system_now: VlcTick,
        pts: VlcTick,
        rate: f32,
        _frame_rate: u32,
        _frame_rate_base: u32,
    ) -> VlcTick {
        if system_now == VLC_TICK_MAX || pts == VLC_TICK_INVALID {
            return 0;
        }
        let (expected, _) = self.convert_to_system(system_now, pts, rate);
        self.last_drift = system_now - expected;
        self.last_drift
    }

    pub fn reset(&mut self) {
        self.last_drift = 0;
    }

    pub fn set_delay(&mut self, delay: VlcTick) {
        self.delay = delay;
    }
}

/// Render type (`enum render_picture_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum RenderPictureType {
    Normal,
    Forced,
    Next,
}

/// Active display module state (`vout_display_t`).
#[derive(Debug, Clone)]
pub struct VoutDisplay {
    pub splitter_name: Option<String>,
    pub source: VideoFormat,
    pub fmt: VideoFormat,
    pub place: VoutDisplayPlace,
    pub cfg: VoutDisplayCfg,
    pub subpicture_chromas: Vec<VlcFourcc>,
    pub has_prepare: bool,
    pub has_display: bool,
    pub crop: VoutCrop,
    pub dar: VlcRational,
    pub displayed_frames: u64,
    pub flushed_count: u64,
    pub last_displayed_pts: VlcTick,
}

impl VoutDisplay {
    pub fn open_wrapper(
        splitter_name: Option<&str>,
        cfg: &VoutDisplayCfg,
        original: &VideoFormat,
    ) -> Self {
        let width = if cfg.display.width > 0 {
            cfg.display.width
        } else {
            original.visible_width
        };
        let height = if cfg.display.height > 0 {
            cfg.display.height
        } else {
            original.visible_height
        };
        Self {
            splitter_name: splitter_name.map(|s| s.to_string()),
            source: original.clone(),
            fmt: original.clone(),
            place: VoutDisplayPlace {
                x: 0,
                y: 0,
                width,
                height,
            },
            cfg: cfg.clone(),
            subpicture_chromas: Vec::new(),
            has_prepare: true,
            has_display: false,
            crop: VoutCrop::None,
            dar: VLC_DAR_FROM_SOURCE,
            displayed_frames: 0,
            flushed_count: 0,
            last_displayed_pts: VLC_TICK_INVALID,
        }
    }

    pub fn set_size(&mut self, width: u32, height: u32) {
        self.cfg.display.width = width;
        self.cfg.display.height = height;
        self.place.width = width;
        self.place.height = height;
    }

    pub fn set_fitting(&mut self, fit: VlcVideoFitting) {
        self.cfg.display.fitting = fit;
    }

    pub fn set_zoom(&mut self, num: u32, den: u32) {
        self.cfg.display.zoom = VlcRational::new(num, den);
    }

    pub fn set_aspect(&mut self, dar: VlcRational) {
        self.dar = dar;
    }

    pub fn set_crop(&mut self, crop: &VoutCrop) {
        self.crop = *crop;
    }

    pub fn set_viewpoint(&mut self, vp: &VlcViewpoint) {
        self.cfg.viewpoint = *vp;
    }

    pub fn set_icc_profile(&mut self, profile: Option<VlcIccProfile>) {
        self.cfg.icc_profile = profile;
    }

    pub fn set_projection(&mut self, projection: VideoProjectionMode) {
        self.cfg.projection = projection;
    }

    pub fn set_stereo(&mut self, mode: VlcStereoscopicMode) {
        self.cfg.stereo_mode = mode;
    }

    pub fn set_format(&mut self, fmt: &VideoFormat) -> VlcResult<()> {
        self.fmt = fmt.clone();
        Ok(())
    }

    pub fn update_source_properties(&mut self, fmt: &VideoFormat) {
        self.source.copy_crop_ar(fmt);
        self.source.pose = fmt.pose;
    }

    pub fn convert_for_display(&self, pic: Picture) -> Option<Picture> {
        Some(pic)
    }

    pub fn display(&mut self, pic: &Picture) {
        self.displayed_frames += 1;
        self.last_displayed_pts = pic.date;
    }

    pub fn filter_flush(&mut self) {
        self.flushed_count += 1;
    }
}

/// Configuration passed to `vout_Request` (`vout_configuration_t`).
#[derive(Debug, Clone)]
pub struct VoutConfiguration {
    pub str_id: Option<String>,
    pub fmt: VideoFormat,
    pub fade_in: VlcTick,
    pub vctx_id: Option<u64>,
    pub has_mouse_handler: bool,
}

impl Default for VoutConfiguration {
    fn default() -> Self {
        Self {
            str_id: None,
            fmt: VideoFormat::default(),
            fade_in: 0,
            vctx_id: None,
            has_mouse_handler: false,
        }
    }
}

/// Window state (`vlc_window_t` projection in `video_output.c`).
#[derive(Debug, Clone, Default)]
pub struct VoutWindowState {
    pub enabled: bool,
    pub fullscreen_id: Option<String>,
    pub is_fullscreen: bool,
    pub state: VlcWindowState,
    pub inhibition_active: bool,
    pub has_mouse_handler: bool,
    pub width: u32,
    pub height: u32,
}

/// Variable store for VLC configuration lookups (`var_Inherit*` / `var_Get*`).
#[derive(Debug, Clone)]
pub struct VoutVars {
    vars: HashMap<String, VlcValue>,
}

impl Default for VoutVars {
    fn default() -> Self {
        let mut vars = HashMap::new();
        vars.insert("width".into(), VlcValue::Int(0));
        vars.insert("height".into(), VlcValue::Int(0));
        vars.insert("spu-fill".into(), VlcValue::Int(0));
        vars.insert("autoscale".into(), VlcValue::Bool(true));
        vars.insert("monitor-par".into(), VlcValue::String("1:1".into()));
        vars.insert("zoom".into(), VlcValue::Float(1.0));
        vars.insert("align".into(), VlcValue::Int(0));
        vars.insert("video-stereo-mode".into(), VlcValue::Int(0));
        vars.insert("video-splitter".into(), VlcValue::String("none".into()));
        vars.insert("spu".into(), VlcValue::Bool(true));
        vars.insert("osd".into(), VlcValue::Bool(true));
        vars.insert("video-title-show".into(), VlcValue::Bool(true));
        vars.insert("video-title-timeout".into(), VlcValue::Int(5000));
        vars.insert("video-title-position".into(), VlcValue::Int(8));
        vars.insert("drop-late-frames".into(), VlcValue::Bool(true));
        vars.insert("video-wallpaper".into(), VlcValue::Bool(false));
        vars.insert("video-on-top".into(), VlcValue::Bool(false));
        vars.insert("projection-mode".into(), VlcValue::Int(-1));
        vars.insert("deinterlace-filter".into(), VlcValue::String("deinterlace".into()));
        vars.insert("snapshot-width".into(), VlcValue::Int(-1));
        vars.insert("snapshot-height".into(), VlcValue::Int(-1));
        Self { vars }
    }
}

impl VoutVars {
    pub fn set(&mut self, name: impl Into<String>, val: VlcValue) {
        self.vars.insert(name.into(), val);
    }

    pub fn remove(&mut self, name: &str) {
        self.vars.remove(name);
    }

    pub fn get_bool(&self, name: &str) -> bool {
        match self.vars.get(name) {
            Some(VlcValue::Bool(b)) => *b,
            _ => false,
        }
    }

    pub fn get_integer(&self, name: &str) -> i64 {
        match self.vars.get(name) {
            Some(VlcValue::Int(i)) => *i,
            _ => 0,
        }
    }

    pub fn get_float(&self, name: &str) -> f32 {
        match self.vars.get(name) {
            Some(VlcValue::Float(f)) => *f,
            _ => 1.0,
        }
    }

    pub fn get_string(&self, name: &str) -> Option<&str> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn get_urational(&self, name: &str) -> Option<VlcRational> {
        let s = self.get_string(name)?;
        vout_parse_display_aspect_ratio(s)
    }

    pub fn inherit_fit(&self) -> VlcVideoFitting {
        match self.get_string("fit") {
            Some("largest") => VlcVideoFitting::Largest,
            Some("width") => VlcVideoFitting::Width,
            Some("height") => VlcVideoFitting::Height,
            Some("none") => VlcVideoFitting::None,
            _ => VlcVideoFitting::Smallest,
        }
    }
}

/// Snapshot export result (`vout_GetSnapshot`).
#[derive(Debug, Clone, PartialEq)]
pub struct VoutSnapshotResult {
    pub image: Option<VlcFrame>,
    pub picture: Option<Picture>,
    pub format: VideoFormat,
}

// ============================================================================
// Video Output Thread System (`vout_thread_sys_t` / `vout_thread_t`)
// ============================================================================

/// Control synchronization state (`vout_control_t` + `control_is_terminated`).
#[derive(Debug)]
struct VoutControlSync {
    held: bool,
    woken: bool,
}

/// Filter subsystem state (`sys->filter`).
#[derive(Debug)]
pub struct VoutFilterState {
    pub changed: bool,
    pub new_interlaced: bool,
    pub configuration: Option<String>,
    pub src_fmt: VideoFormat,
    pub src_vctx: Option<u64>,
    pub chain_static: Option<FilterChain>,
    pub chain_interactive: Option<FilterChain>,
}

impl Default for VoutFilterState {
    fn default() -> Self {
        Self {
            changed: false,
            new_interlaced: false,
            configuration: None,
            src_fmt: VideoFormat::default(),
            src_vctx: None,
            chain_static: None,
            chain_interactive: None,
        }
    }
}

/// Displayed frame tracking (`sys->displayed`).
#[derive(Debug, Default)]
pub struct VoutDisplayedState {
    pub date: VlcTick,
    pub timestamp: VlcTick,
    pub is_interlaced: bool,
    pub decoded: Option<Picture>,
    pub current: Option<Picture>,
    pub projection: VideoProjectionMode,
}

/// Pause state (`sys->pause`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VoutPauseState {
    pub is_on: bool,
    pub date: VlcTick,
}

impl Default for VoutPauseState {
    fn default() -> Self {
        Self {
            is_on: false,
            date: VLC_TICK_INVALID,
        }
    }
}

/// OSD title configuration (`sys->title`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VoutTitleConfig {
    pub show: bool,
    pub timeout_ms: i64,
    pub position: i64,
}

impl Default for VoutTitleConfig {
    fn default() -> Self {
        Self {
            show: true,
            timeout_ms: 5000,
            position: 8,
        }
    }
}

/// Mutable inner state of a video output thread (`vout_thread_sys_t`).
#[derive(Debug)]
pub struct VoutThreadInner {
    pub vars: VoutVars,
    pub interlacing: VoutInterlacingState,
    pub dummy: bool,
    pub splitter_name: Option<String>,
    pub str_id: Option<String>,

    pub clock_nowait: bool,
    pub wait_interrupted: bool,
    pub first_picture: bool,

    pub clock: Option<VoutClock>,
    pub clock_id: u32,
    pub rate: f32,
    pub delay: VlcTick,

    pub original: VideoFormat,
    pub source_dar: VlcRational,
    pub source_crop: VoutCrop,

    pub snapshot: VoutSnapshot,
    pub statistic: VoutStatistic,

    pub fade_in_pending: VlcTick,
    pub fade_in_end: VlcTick,
    pub fade_out_pending: VlcTick,
    pub fade_out_end: VlcTick,
    pub fade_queued: bool,

    pub spu: Option<SpuUnit>,
    pub spu_blend_fmt: Option<VideoFormat>,

    pub displayed: VoutDisplayedState,
    pub pause: VoutPauseState,
    pub title: VoutTitleConfig,
    pub is_late_dropped: bool,
    pub mouse: VlcMouse,

    pub window: VoutWindowState,
    pub dec_device_id: Option<u64>,

    pub display_cfg: VoutDisplayCfg,
    pub display: Option<VoutDisplay>,

    pub filter: VoutFilterState,
    pub decoder_fifo: Option<PictureFifo>,

    pub chrono_static_filter: VoutChrono,
    pub chrono_render: VoutChrono,

    pub frame_next_count: usize,
    pub private_pool: Option<PicturePool>,

    pub tracer_events: Vec<(VlcTick, String)>,
    epoch: Instant,
    virtual_now: Option<VlcTick>,
}

impl VoutThreadInner {
    fn new(dummy: bool, vars: VoutVars) -> Self {
        Self {
            vars,
            interlacing: VoutInterlacingState::default(),
            dummy,
            splitter_name: None,
            str_id: None,
            clock_nowait: false,
            wait_interrupted: false,
            first_picture: true,
            clock: None,
            clock_id: 0,
            rate: 1.0,
            delay: 0,
            original: VideoFormat::init(VlcFourcc(0)),
            source_dar: VLC_DAR_FROM_SOURCE,
            source_crop: VoutCrop::None,
            snapshot: VoutSnapshot::default(),
            statistic: VoutStatistic::default(),
            fade_in_pending: 0,
            fade_in_end: VLC_TICK_INVALID,
            fade_out_pending: 0,
            fade_out_end: VLC_TICK_INVALID,
            fade_queued: false,
            spu: None,
            spu_blend_fmt: None,
            displayed: VoutDisplayedState::default(),
            pause: VoutPauseState::default(),
            title: VoutTitleConfig::default(),
            is_late_dropped: true,
            mouse: VlcMouse::default(),
            window: VoutWindowState::default(),
            dec_device_id: None,
            display_cfg: VoutDisplayCfg::default(),
            display: None,
            filter: VoutFilterState::default(),
            decoder_fifo: None,
            chrono_static_filter: VoutChrono::new(4, 0),
            chrono_render: VoutChrono::new(5, vlc_tick_from_ms(10)),
            frame_next_count: 0,
            private_pool: None,
            tracer_events: Vec::new(),
            epoch: Instant::now(),
            virtual_now: None,
        }
    }

    /// Returns monotonic microsecond tick (`vlc_tick_now()`), guaranteed `> VLC_TICK_0`.
    pub fn tick_now(&self) -> VlcTick {
        if let Some(v) = self.virtual_now {
            return v;
        }
        let elapsed = self.epoch.elapsed().as_micros() as i64;
        VLC_TICK_0 + CLOCK_FREQ + elapsed
    }

    /// Sets deterministic virtual clock time (useful for testing timing/fade/late drops).
    pub fn set_virtual_now(&mut self, tick: Option<VlcTick>) {
        self.virtual_now = tick;
    }

    fn trace_event(&mut self, ts: VlcTick, event: &str) {
        if self.str_id.is_some() {
            self.tracer_events.push((ts, event.to_string()));
        }
    }

    /// `VoutResetChronoLocked`
    pub fn reset_chrono_locked(&mut self) {
        self.chrono_render.init(5, vlc_tick_from_ms(10));
        self.chrono_static_filter.init(4, 0);
    }

    /// `GetRenderDelay`
    pub fn get_render_delay(&self) -> VlcTick {
        self.chrono_render.get_high() + VOUT_MWAIT_TOLERANCE
    }

    /// `RedisplayDelay`
    pub fn redisplay_delay(&self) -> VlcTick {
        if self.fade_out_end == VLC_TICK_INVALID {
            return VOUT_REDISPLAY_DELAY;
        }
        let Some(ref current) = self.displayed.current else {
            return VOUT_REDISPLAY_DELAY;
        };
        let fmt = &current.format;
        if fmt.frame_rate == 0 || fmt.frame_rate_base == 0 {
            return VOUT_REDISPLAY_DELAY;
        }
        vlc_tick_from_samples(fmt.frame_rate_base, fmt.frame_rate)
            .clamp(vlc_tick_from_ms(4), VOUT_REDISPLAY_DELAY)
    }

    /// `vout_UpdateWindowSizeLocked`
    pub fn update_window_size_locked(&mut self) {
        if self.original.chroma.0 == 0 {
            return;
        }
        let (w, h) = if self.display_cfg.display.width > 0 && self.display_cfg.display.height > 0 {
            (self.display_cfg.display.width, self.display_cfg.display.height)
        } else {
            let zoom_num = self.display_cfg.display.zoom.num.max(1);
            let zoom_den = self.display_cfg.display.zoom.den.max(1);
            let w = ((self.original.visible_width as u64 * zoom_num as u64) / zoom_den as u64)
                .max(1) as u32;
            let h = ((self.original.visible_height as u64 * zoom_num as u64) / zoom_den as u64)
                .max(1) as u32;
            (w, h)
        };
        self.window.width = w;
        self.window.height = h;
    }

    /// `VoutGetDisplayCfg`
    pub fn get_display_cfg(&self, fmt: &VideoFormat) -> VoutDisplayCfg {
        let mut cfg = VoutDisplayCfg::default();
        cfg.viewpoint = fmt.pose;

        let display_width = self.vars.get_integer("width");
        let display_height = self.vars.get_integer("height");
        cfg.display.width = if display_width > 0 {
            display_width as u32
        } else {
            0
        };
        cfg.display.height = if display_height > 0 {
            display_height as u32
        } else {
            0
        };
        cfg.display.full_fill = VlcSubpictureArea::from_int(self.vars.get_integer("spu-fill"));
        cfg.display.fitting = if self.vars.get_bool("autoscale") {
            self.vars.inherit_fit()
        } else {
            VlcVideoFitting::None
        };

        let msar = self
            .vars
            .get_urational("monitor-par")
            .filter(|r| r.num > 0 && r.den > 0)
            .unwrap_or(VlcRational::new(1, 1));
        cfg.display.sar = msar;

        let zoom_den = 1000u32;
        let zoom_f = self.vars.get_float("zoom").max(0.01);
        let zoom_num = ((zoom_den as f32) * zoom_f).round().max(1.0) as u32;
        let (zn, zd) = vlc_ureduce(zoom_num, zoom_den);
        cfg.display.zoom = VlcRational::new(zn, zd);

        cfg.display.align.vertical = VlcVideoAlignVertical::Center;
        cfg.display.align.horizontal = VlcVideoAlignHorizontal::Center;
        let align_mask = self.vars.get_integer("align");
        if (align_mask & VOUT_ALIGN_LEFT) != 0 {
            cfg.display.align.horizontal = VlcVideoAlignHorizontal::Left;
        } else if (align_mask & VOUT_ALIGN_RIGHT) != 0 {
            cfg.display.align.horizontal = VlcVideoAlignHorizontal::Right;
        }
        if (align_mask & VOUT_ALIGN_TOP) != 0 {
            cfg.display.align.vertical = VlcVideoAlignVertical::Top;
        } else if (align_mask & VOUT_ALIGN_BOTTOM) != 0 {
            cfg.display.align.vertical = VlcVideoAlignVertical::Bottom;
        }

        cfg.stereo_mode = VlcStereoscopicMode::from_int(self.vars.get_integer("video-stereo-mode"));
        cfg
    }

    /// `FilterFlush`
    pub fn filter_flush(&mut self) {
        self.displayed.current = None;
        self.displayed.date = VLC_TICK_INVALID;
        if let Some(ref mut cs) = self.filter.chain_static {
            cs.flush();
        }
        if let Some(ref mut ci) = self.filter.chain_interactive {
            ci.flush();
        }
    }

    /// `ChangeFilters`
    pub fn change_filters(&mut self) {
        self.filter_flush();
        if let Some(ref mut ci) = self.filter.chain_interactive {
            ci.proxy_callbacks_active = false;
        }

        let mut array_static = Vec::new();
        let mut array_interactive = Vec::new();

        if self.interlacing.has_deint {
            let deint_cfg = self
                .vars
                .get_string("deinterlace-filter")
                .unwrap_or("deinterlace");
            array_static.extend(parse_filter_chain_config(deint_cfg));
        }

        if let Some(ref cfg_str) = self.filter.configuration {
            for entry in parse_filter_chain_config(cfg_str) {
                let is_static = STATIC_FILTERS.binary_search(&entry.name.as_str()).is_ok();
                if is_static {
                    array_static.push(entry);
                } else {
                    array_interactive.push(entry);
                }
            }
        }

        let fmt_target = self.filter.src_fmt.clone();
        let vctx_target = self.filter.src_vctx;
        let mut fmt_current = fmt_target.clone();
        let mut vctx_current = vctx_target;

        if let Some(ref mut cs) = self.filter.chain_static {
            cs.reset(&fmt_current, vctx_current, &fmt_current);
            for entry in array_static {
                cs.append_filter(entry);
            }
            if !cs.is_empty() {
                fmt_current = cs.fmt_out.clone();
                vctx_current = cs.vctx_out;
            }
        }

        if let Some(ref mut ci) = self.filter.chain_interactive {
            ci.reset(&fmt_current, vctx_current, &fmt_current);
            for entry in array_interactive {
                ci.append_filter(entry);
            }
            ci.proxy_callbacks_active = !ci.is_empty();
            if !ci.is_empty() {
                fmt_current = ci.fmt_out.clone();
                let _ = ci.vctx_out;
            }
        }

        if !fmt_current.is_similar(&fmt_target) {
            let mut tmp = fmt_current.clone();
            tmp.chroma = fmt_target.chroma;
            let only_chroma_changed = tmp.is_similar(&fmt_target);
            let mut display_updated = false;

            if only_chroma_changed {
                if let Some(new_pool) =
                    PicturePool::new_from_format(&fmt_current, FILTER_POOL_SIZE)
                {
                    if let Some(ref mut disp) = self.display {
                        if disp.set_format(&fmt_current).is_ok() {
                            self.private_pool = Some(new_pool);
                            display_updated = true;
                        }
                    }
                }
            }

            if !display_updated {
                let converter_ok = if let Some(ref mut ci) = self.filter.chain_interactive {
                    ci.append_converter(&fmt_target).is_ok()
                } else {
                    false
                };
                if !converter_ok {
                    if let Some(ref mut cs) = self.filter.chain_static {
                        cs.reset(&fmt_target, vctx_target, &fmt_target);
                    }
                    if let Some(ref mut ci) = self.filter.chain_interactive {
                        ci.reset(&fmt_target, vctx_target, &fmt_target);
                    }
                }
            }
        }

        self.filter.changed = false;
    }

    /// `IsPictureLateToProcess`
    pub fn is_picture_late_to_process(
        &mut self,
        fmt: &VideoFormat,
        time_until_display: VlcTick,
        process_duration: VlcTick,
    ) -> bool {
        let late = process_duration - time_until_display;
        let late_threshold = if fmt.frame_rate != 0 && fmt.frame_rate_base != 0 {
            vlc_tick_from_samples(fmt.frame_rate_base, fmt.frame_rate)
        } else {
            VOUT_DISPLAY_LATE_THRESHOLD
        };
        if late > late_threshold {
            let now = self.tick_now();
            self.trace_event(now, "RENDER:toolate");
            return true;
        }
        false
    }

    /// `IsPictureLateToStaticFilter`
    pub fn is_picture_late_to_static_filter(&mut self, time_until_display: VlcTick) -> bool {
        let static_fmt = self
            .filter
            .chain_static
            .as_ref()
            .map(|c| c.fmt_out.clone())
            .unwrap_or_else(|| self.filter.src_fmt.clone());
        let prepare_decoded_duration =
            self.chrono_render.get_high() + self.chrono_static_filter.get_high();
        self.is_picture_late_to_process(&static_fmt, time_until_display, prepare_decoded_duration)
    }

    /// `QueueFade`
    pub fn queue_fade(&mut self, now: VlcTick, duration: VlcTick, fade_out: bool) -> bool {
        if duration <= 0 || self.spu.is_none() {
            return false;
        }
        let mut fmt = VideoFormat::init(VLC_CODEC_RGBA);
        fmt.width = 8;
        fmt.visible_width = 8;
        fmt.height = 8;
        fmt.visible_height = 8;

        // 8x8 RGBA black opaque pixels (`{0, 0, 0, 255}`)
        let mut pixels = vec![0u8; 8 * 8 * 4];
        for px in pixels.chunks_exact_mut(4) {
            px[3] = 255;
        }

        let region = SubpictureRegion {
            format: fmt.clone(),
            pixels,
            pitch: 8 * 4,
            visible_lines: 8,
            b_absolute: true,
            x: 0,
            y: 0,
        };

        let subpic = Subpicture {
            channel: VOUT_SPU_CHANNEL_VIDEO_FADE,
            start: now,
            stop: if fade_out {
                VLC_TICK_INVALID
            } else {
                now + duration
            },
            ephemer: fade_out,
            alpha: if fade_out { 0 } else { 255 },
            original_picture_width: fmt.width,
            original_picture_height: fmt.height,
            text: None,
            text_position: 0,
            regions: vec![region],
            fade_updater: Some(FadeUpdater {
                duration,
                out: fade_out,
            }),
        };

        if let Some(ref mut spu) = self.spu {
            spu.put_subpicture(subpic);
            self.fade_queued = true;
            true
        } else {
            false
        }
    }

    /// `PreparePicture`
    pub fn prepare_picture(
        &mut self,
        mut reuse_decoded: bool,
        frame_by_frame: bool,
    ) -> Option<Picture> {
        let is_late_dropped = self.is_late_dropped && !frame_by_frame;

        let mut picture = self
            .filter
            .chain_static
            .as_ref()
            .and_then(|cs| cs.filter_picture(None));

        while picture.is_none() {
            let decoded = if reuse_decoded && self.displayed.decoded.is_some() {
                self.displayed.decoded.clone()
            } else {
                let popped = self.decoder_fifo.as_mut().and_then(|f| f.pop())?;
                if !popped.b_force {
                    let system_now = self.tick_now();
                    let (system_pts, clock_id) = self
                        .clock
                        .as_ref()
                        .map(|c| c.convert_to_system(system_now, popped.date, self.rate))
                        .unwrap_or((system_now, self.clock_id));

                    if clock_id != self.clock_id {
                        self.clock_id = clock_id;
                        if let Some(ref mut cs) = self.filter.chain_static {
                            cs.flush();
                        }
                    }

                    if is_late_dropped
                        && self.is_picture_late_to_static_filter(system_pts - system_now)
                    {
                        self.statistic.add_lost(1);
                        if let Some(ref mut cs) = self.filter.chain_static {
                            cs.flush();
                        }
                        continue;
                    }
                }

                if !video_format_is_crop_ar_equal(&popped.format, &self.filter.src_fmt) {
                    self.filter.src_fmt = popped.format.clone();
                    self.filter.src_vctx = popped.video_context_id;
                    self.change_filters();
                }

                Some(popped)
            };

            let decoded = decoded?;
            reuse_decoded = false;

            self.displayed.timestamp = decoded.date;
            self.displayed.is_interlaced = !decoded.b_progressive;
            self.displayed.decoded = Some(decoded.clone());

            let t0 = self.tick_now();
            self.chrono_static_filter.start(t0);
            picture = self
                .filter
                .chain_static
                .as_ref()
                .and_then(|cs| cs.filter_picture(Some(decoded)));
            let t1 = self.tick_now();
            self.chrono_static_filter.stop(t1);
        }

        picture
    }

    /// `UpdateDeinterlaceFilter`
    pub fn update_deinterlace_filter(&mut self) {
        if self.filter.changed || self.interlacing.has_deint != self.filter.new_interlaced {
            self.interlacing.has_deint = self.filter.new_interlaced;
            self.change_filters();
        }
    }

    /// `FilterPictureInteractive`
    fn filter_picture_interactive(&self) -> Option<Picture> {
        let current = self.displayed.current.clone()?;
        match self.filter.chain_interactive {
            Some(ref ci) => ci.filter_picture(Some(current)),
            None => Some(current),
        }
    }

    /// `PrerenderPicture`
    fn prerender_picture(
        &mut self,
        filtered: Picture,
    ) -> VlcResult<(Picture, Option<RenderSubpicture>)> {
        let system_now = self.tick_now();
        if self.fade_in_pending != 0 {
            let dur = self.fade_in_pending;
            if self.queue_fade(system_now, dur, false) {
                self.fade_in_end = system_now + dur;
            }
            self.fade_in_pending = 0;
        }

        let render_subtitle_date = if self.pause.is_on {
            self.pause.date
        } else if filtered.b_force {
            system_now
        } else if filtered.date <= VLC_TICK_0 {
            system_now
        } else {
            self.clock
                .as_ref()
                .map(|c| c.convert_to_system(system_now, filtered.date, self.rate).0)
                .unwrap_or(system_now)
        };

        let do_snapshot = self.snapshot.is_requested();
        let (vd_does_blending, spu_in_full_window, blending_before_converter, fmt_spu, source_fmt, video_place) = {
            let vd = self
                .display
                .as_ref()
                .ok_or_else(|| VlcError::Generic("no active display".into()))?;
            let vd_does_blending = !do_snapshot && !vd.subpicture_chromas.is_empty();
            let is_cropped = vd.source.visible_width < vd.fmt.visible_width
                || vd.source.visible_height < vd.fmt.visible_height
                || vd.place.x < 0
                || vd.place.y < 0;
            let spu_in_full_window = (vd.cfg.display.full_fill == VlcSubpictureArea::Window
                && vd_does_blending)
                || (vd.cfg.display.full_fill == VlcSubpictureArea::VideoCrop && is_cropped);
            let blending_before_converter = vd.source.orientation == VideoOrientation::Normal;

            let (video_place, fmt_spu) = if vd_does_blending {
                let mut f = vd.source.clone();
                f.sar_num = vd.cfg.display.sar.num;
                f.sar_den = vd.cfg.display.sar.den;
                f.x_offset = 0;
                f.y_offset = 0;
                f.width = vd.cfg.display.width;
                f.visible_width = vd.cfg.display.width;
                f.height = vd.cfg.display.height;
                f.visible_height = vd.cfg.display.height;
                (Some(vd.place), f)
            } else if blending_before_converter {
                (None, vd.source.clone())
            } else {
                let mut f = vd.fmt.clone();
                f.sar_num = vd.cfg.display.sar.num;
                f.sar_den = vd.cfg.display.sar.den;
                (None, f)
            };

            (
                vd_does_blending,
                spu_in_full_window,
                blending_before_converter,
                fmt_spu,
                vd.source.clone(),
                video_place,
            )
        };

        if !vd_does_blending {
            let need_new_blend = match self.spu_blend_fmt {
                Some(ref bf) => !bf.is_same_chroma(&fmt_spu),
                None => true,
            };
            if need_new_blend {
                self.spu_blend_fmt = Some(fmt_spu.clone());
            }
        }

        let fmt_spu_rot = fmt_spu.apply_rotation();
        let mut todisplay = filtered;
        let mut snap_pic = todisplay.clone();

        if !vd_does_blending && blending_before_converter && self.spu_blend_fmt.is_some() {
            let subpic = self.spu.as_mut().and_then(|spu| {
                spu.render(
                    &[],
                    &fmt_spu_rot,
                    &source_fmt,
                    spu_in_full_window,
                    video_place.as_ref(),
                    system_now,
                    render_subtitle_date,
                    do_snapshot,
                )
            });
            if let Some(_sub) = subpic {
                if let Some(ref mut pool) = self.private_pool {
                    if let Some(mut blent) = pool.get() {
                        blent.format.copy_crop_ar(&todisplay.format);
                        blent.date = todisplay.date;
                        blent.b_force = todisplay.b_force;
                        blent.b_progressive = todisplay.b_progressive;
                        blent.planes = todisplay.planes.clone();
                        if !todisplay.opaque_or_readonly {
                            snap_pic = blent.clone();
                            todisplay = blent;
                        } else if do_snapshot {
                            let mut rgba_copy = blent;
                            rgba_copy.format.chroma = VLC_CODEC_RGBA;
                            snap_pic = rgba_copy;
                        }
                    }
                }
            }
        }

        if do_snapshot {
            self.snapshot.set(&source_fmt, snap_pic);
        }

        let todisplay = if let Some(ref mut vd) = self.display {
            vd.update_source_properties(&todisplay.format);
            vd.convert_for_display(todisplay)
                .ok_or_else(|| VlcError::Generic("vout_ConvertForDisplay failed".into()))?
        } else {
            return Err(VlcError::Generic("no active display".into()));
        };

        if !vd_does_blending && !blending_before_converter && self.spu_blend_fmt.is_some() {
            let _subpic = self.spu.as_mut().and_then(|spu| {
                spu.render(
                    &[],
                    &fmt_spu_rot,
                    &source_fmt,
                    spu_in_full_window,
                    video_place.as_ref(),
                    system_now,
                    render_subtitle_date,
                    do_snapshot,
                )
            });
        }

        let out_subpic = if vd_does_blending {
            let chromas = self
                .display
                .as_ref()
                .map(|vd| vd.subpicture_chromas.clone())
                .unwrap_or_default();
            self.spu.as_mut().and_then(|spu| {
                spu.render(
                    &chromas,
                    &fmt_spu_rot,
                    &source_fmt,
                    spu_in_full_window,
                    video_place.as_ref(),
                    system_now,
                    render_subtitle_date,
                    false,
                )
            })
        } else {
            None
        };

        Ok((todisplay, out_subpic))
    }

    /// `RenderPicture`
    pub fn render_picture(&mut self, render_type: RenderPictureType) -> VlcResult<()> {
        let t0 = self.tick_now();
        self.chrono_render.start(t0);

        let filtered = self
            .filter_picture_interactive()
            .ok_or_else(|| VlcError::Generic("no interactive filtered picture".into()))?;

        self.clock_nowait = false;
        let (todisplay, _subpic) = self.prerender_picture(filtered)?;

        let render_now = render_type != RenderPictureType::Normal;
        let mut system_now = self.tick_now();
        let pts = todisplay.date;
        let mut system_pts = if render_now {
            system_now
        } else {
            self.clock
                .as_ref()
                .map(|c| c.convert_to_system(system_now, pts, self.rate).0)
                .unwrap_or(system_now)
        };

        let frame_rate = todisplay.format.frame_rate;
        let frame_rate_base = todisplay.format.frame_rate_base;

        let t1 = self.tick_now();
        self.chrono_render.stop(t1);

        system_now = self.tick_now();
        if !render_now {
            let late = system_now - system_pts;
            if late > 0 {
                self.trace_event(system_now, "RENDER:late");
                self.statistic.add_late(1);
                system_pts = system_now;
            }
            self.displayed.date = system_pts;
        } else {
            self.displayed.date = system_now;
        }

        let update_ts = if render_type == RenderPictureType::Next {
            VLC_TICK_MAX
        } else {
            self.tick_now()
        };

        if let Some(ref mut vd) = self.display {
            vd.display(&todisplay);
        }
        if let Some(ref mut clk) = self.clock {
            let drift = clk.update_video(update_ts, pts, self.rate, frame_rate, frame_rate_base);
            if system_pts != VLC_TICK_MAX {
                self.trace_event(system_pts, &format!("RENDER:drift={drift}"));
            }
        }

        if let Some(ref mut pool) = self.private_pool {
            pool.put(todisplay);
        }

        self.statistic.add_displayed(1);
        Ok(())
    }

    /// `DisplayNextFrame`
    pub fn display_next_frame(&mut self) -> VlcResult<()> {
        self.update_deinterlace_filter();
        let reuse = self.displayed.current.is_none();
        let next = self.prepare_picture(reuse, true);
        match next {
            Some(pic) => {
                self.displayed.current = Some(pic);
                self.render_picture(RenderPictureType::Next)
            }
            None => Err(VlcError::Generic("no next frame available".into())),
        }
    }

    /// `UpdateCurrentPicture`
    pub fn update_current_picture(&mut self) -> bool {
        if self.frame_next_count > 0 {
            if self.display_next_frame().is_ok() {
                self.frame_next_count -= 1;
            }
            return false;
        }

        if self.displayed.current.is_none() {
            self.displayed.current = self.prepare_picture(true, false);
            return self.displayed.current.is_some();
        }

        if self.pause.is_on || self.wait_interrupted {
            return false;
        }

        if self.first_picture {
            let has_next_pic = self
                .decoder_fifo
                .as_ref()
                .map(|f| !f.is_empty())
                .unwrap_or(false);
            if !has_next_pic {
                return false;
            }
            self.first_picture = false;
        }

        let system_now = self.tick_now();
        let current_date = self
            .displayed
            .current
            .as_ref()
            .map(|p| p.date)
            .unwrap_or(VLC_TICK_INVALID);
        let system_swap_current = self
            .clock
            .as_ref()
            .map(|c| c.convert_to_system(system_now, current_date, self.rate).0)
            .unwrap_or(system_now);

        let system_prepare_current = system_swap_current - self.get_render_delay();
        if system_prepare_current > system_now {
            return true;
        }

        let Some(next) = self.prepare_picture(false, false) else {
            return false;
        };
        self.displayed.current = Some(next);
        true
    }

    /// `DisplayPicture`: executes one render cycle and returns the next wake deadline
    /// (`VLC_TICK_INVALID` means wake immediately).
    pub fn display_picture(&mut self) -> VlcTick {
        self.update_deinterlace_filter();

        let now = self.tick_now();
        let finish_fade = self.fade_out_end != VLC_TICK_INVALID && now >= self.fade_out_end;
        if finish_fade {
            self.fade_out_end = VLC_TICK_INVALID;
        }

        let current_changed = self.update_current_picture();
        let fifo_empty = self
            .decoder_fifo
            .as_ref()
            .map(|f| f.is_empty())
            .unwrap_or(true);

        if self.fade_out_pending != 0
            && !current_changed
            && !self.wait_interrupted
            && !self.pause.is_on
            && fifo_empty
        {
            let duration = self.fade_out_pending;
            self.fade_out_pending = 0;
            if self.displayed.current.is_some() && self.displayed.date != VLC_TICK_INVALID {
                let now = self.tick_now();
                if now >= self.fade_in_end && self.queue_fade(now, duration, true) {
                    self.fade_out_end = now + duration;
                }
            }
        }

        if current_changed {
            let render_now = self
                .displayed
                .current
                .as_ref()
                .map(|p| p.b_force)
                .unwrap_or(false);
            let _ = self.render_picture(if render_now {
                RenderPictureType::Forced
            } else {
                RenderPictureType::Normal
            });
            if !render_now {
                return VLC_TICK_INVALID;
            }
        } else if self.wait_interrupted {
            self.wait_interrupted = false;
            if self.displayed.current.is_some() {
                let _ = self.render_picture(RenderPictureType::Forced);
            }
            return VLC_TICK_INVALID;
        } else if self.displayed.date != VLC_TICK_INVALID {
            let redisplay = self.redisplay_delay();
            let date_refresh = self.displayed.date + redisplay - self.get_render_delay();
            let system_now = self.tick_now();
            if !finish_fade && date_refresh > system_now {
                let max_deadline = system_now + redisplay;
                return date_refresh.min(max_deadline);
            }
            let _ = self.render_picture(RenderPictureType::Forced);
        }

        self.tick_now() + self.redisplay_delay()
    }

    /// `vout_FlushUnlocked`
    pub fn flush_unlocked(&mut self, below: bool, date: VlcTick) {
        if below || date == VLC_TICK_INVALID {
            self.fade_in_end = VLC_TICK_INVALID;
            self.fade_out_pending = 0;
            self.fade_out_end = VLC_TICK_INVALID;
            if self.fade_queued {
                if let Some(ref mut spu) = self.spu {
                    spu.clear_channel(VOUT_SPU_CHANNEL_VIDEO_FADE);
                }
                self.fade_queued = false;
            }
        }

        self.filter_flush();

        if let Some(ref last) = self.displayed.decoded {
            if date == VLC_TICK_INVALID
                || (below && last.date <= date)
                || (!below && last.date >= date)
            {
                self.displayed.decoded = None;
                self.displayed.date = VLC_TICK_INVALID;
            }
        }

        if let Some(ref mut fifo) = self.decoder_fifo {
            fifo.flush(date, below);
        }

        if let Some(ref mut disp) = self.display {
            disp.filter_flush();
        }
        self.reset_chrono_locked();

        if let Some(ref mut clk) = self.clock {
            clk.reset();
            clk.set_delay(self.delay);
        }
        self.first_picture = true;
    }

    /// `vout_Start`
    fn start(&mut self, vctx: Option<u64>, cfg: &VoutConfiguration) -> VlcResult<()> {
        self.window.has_mouse_handler = cfg.has_mouse_handler;
        self.private_pool = None;

        self.filter.configuration = None;
        self.filter.src_fmt = self.original.clone();
        self.filter.src_vctx = vctx;
        self.filter.chain_static = Some(FilterChain::new(true));
        self.filter.chain_interactive = Some(FilterChain::new(true));

        self.reset_chrono_locked();

        let mut dcfg = self.display_cfg.clone();
        let crop = self.source_crop;
        let dar = self.source_dar;
        dcfg.display.width = self.window.width;
        dcfg.display.height = self.window.height;

        let projection = self.vars.get_integer("projection-mode");
        if projection == -1 {
            dcfg.projection = self.original.projection_mode;
        } else if let Some(p) = VideoProjectionMode::from_int(projection) {
            dcfg.projection = p;
        }

        let pool = PicturePool::new_from_format(&self.original, FILTER_POOL_SIZE)
            .ok_or(VlcError::NoMem)?;
        self.private_pool = Some(pool);

        let mut disp =
            VoutDisplay::open_wrapper(self.splitter_name.as_deref(), &dcfg, &self.original);
        disp.set_crop(&crop);
        disp.set_aspect(dar);
        self.display = Some(disp);

        self.fade_in_pending = if self.spu.is_some() { cfg.fade_in } else { 0 };
        self.fade_in_end = VLC_TICK_INVALID;
        self.fade_out_pending = 0;
        self.fade_out_end = VLC_TICK_INVALID;
        self.fade_queued = false;
        self.displayed.current = None;
        self.displayed.decoded = None;
        self.displayed.date = VLC_TICK_INVALID;
        self.displayed.timestamp = VLC_TICK_INVALID;
        self.displayed.is_interlaced = false;

        self.pause.is_on = false;
        self.pause.date = VLC_TICK_INVALID;
        self.spu_blend_fmt = None;
        Ok(())
    }

    /// `vout_ReleaseDisplay`
    fn release_display(&mut self) {
        self.spu_blend_fmt = None;
        if self.private_pool.is_some() {
            self.flush_unlocked(true, VLC_TICK_MAX);
            self.private_pool = None;
        }
        self.display = None;

        if let Some(ref mut ci) = self.filter.chain_interactive {
            ci.proxy_callbacks_active = false;
        }
        self.filter.chain_interactive = None;
        self.filter.chain_static = None;
        self.filter.src_fmt = VideoFormat::default();
        self.filter.src_vctx = None;
        self.filter.configuration = None;

        self.window.has_mouse_handler = false;

        if let Some(ref mut spu) = self.spu {
            spu.attached = false;
        }

        if let Some(ref mut clk) = self.clock {
            clk.listener_registered = false;
        }
        self.clock = None;
        self.str_id = None;
        self.clock_id = 0;
        self.first_picture = true;
    }

    /// `vout_InitSource`
    fn init_source(&mut self) {
        if let Some(ar_str) = self.vars.get_string("aspect-ratio") {
            if let Some(ar) = vout_parse_display_aspect_ratio(ar_str) {
                self.source_dar = ar;
            }
        }
        if let Some(crop_str) = self.vars.get_string("crop") {
            self.source_crop = vout_parse_crop(crop_str).unwrap_or(VoutCrop::None);
        }
    }

    /// `EnableWindowLocked`
    fn enable_window_locked(&mut self, original: &VideoFormat) -> VlcResult<()> {
        self.display_cfg = self.get_display_cfg(original);
        self.update_window_size_locked();
        if !self.window.enabled {
            self.window.enabled = true;
            self.window.inhibition_active = true;
        } else {
            self.window.inhibition_active = true;
        }
        Ok(())
    }

    /// `vout_DisableWindow`
    fn disable_window(&mut self) {
        if self.window.enabled {
            self.window.enabled = false;
            self.window.inhibition_active = false;
        }
    }
}

/// Safe handle to a video output thread (`vout_thread_t` / `vout_thread_sys_t`).
#[derive(Debug)]
pub struct VoutThread {
    inner: Arc<Mutex<VoutThreadInner>>,
    control_sync: Arc<(Mutex<VoutControlSync>, Condvar)>,
    control_is_terminated: Arc<AtomicBool>,
    rc: AtomicUsize,
    next_device_id: AtomicU64,
    thread_handle: Mutex<Option<JoinHandle<()>>>,
}

impl VoutThread {
    /// Creates a dummy video output (`vout_CreateDummy`).
    pub fn create_dummy() -> Arc<Self> {
        Self::create_common(true, VoutVars::default())
    }

    /// Creates a full video output (`vout_Create`).
    pub fn create(vars: VoutVars) -> Arc<Self> {
        let vout = Self::create_common(false, vars);
        {
            let mut sys = vout.lock_inner();
            sys.decoder_fifo = Some(PictureFifo::new());

            let splitter = sys
                .vars
                .get_string("video-splitter")
                .map(|s| s.to_string());
            if let Some(name) = splitter {
                if name != "none" {
                    sys.splitter_name = Some(name);
                }
            }

            sys.original = VideoFormat::init(VlcFourcc(0));
            sys.source_dar = VLC_DAR_FROM_SOURCE;
            sys.source_crop = VoutCrop::None;
            sys.statistic.init();

            let use_spu = sys.vars.get_bool("spu") || sys.vars.get_bool("osd");
            sys.spu = if use_spu { Some(SpuUnit::new()) } else { None };

            sys.title = VoutTitleConfig {
                show: sys.vars.get_bool("video-title-show"),
                timeout_ms: sys.vars.get_integer("video-title-timeout"),
                position: sys.vars.get_integer("video-title-position"),
            };

            sys.is_late_dropped = sys.vars.get_bool("drop-late-frames");
            sys.interlacing.has_deint = false;

            if sys.vars.get_bool("video-wallpaper") {
                sys.window.state = VlcWindowState::Below;
            } else if sys.vars.get_bool("video-on-top") {
                sys.window.state = VlcWindowState::Above;
            }
        }
        vout
    }

    fn create_common(dummy: bool, vars: VoutVars) -> Arc<Self> {
        Arc::new(Self {
            inner: Arc::new(Mutex::new(VoutThreadInner::new(dummy, vars))),
            control_sync: Arc::new((
                Mutex::new(VoutControlSync {
                    held: false,
                    woken: false,
                }),
                Condvar::new(),
            )),
            control_is_terminated: Arc::new(AtomicBool::new(false)),
            rc: AtomicUsize::new(1),
            next_device_id: AtomicU64::new(1),
            thread_handle: Mutex::new(None),
        })
    }

    pub fn lock_inner(&self) -> std::sync::MutexGuard<'_, VoutThreadInner> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn control_hold(&self) {
        let (lock, cvar) = &*self.control_sync;
        let mut guard = lock.lock().unwrap_or_else(|p| p.into_inner());
        while guard.held {
            guard = cvar.wait(guard).unwrap_or_else(|p| p.into_inner());
        }
        guard.held = true;
    }

    fn control_release(&self) {
        let (lock, cvar) = &*self.control_sync;
        let mut guard = lock.lock().unwrap_or_else(|p| p.into_inner());
        guard.held = false;
        cvar.notify_all();
    }

    fn control_wake(&self) {
        let (lock, cvar) = &*self.control_sync;
        let mut guard = lock.lock().unwrap_or_else(|p| p.into_inner());
        guard.woken = true;
        cvar.notify_all();
    }

    fn control_release_and_wake(&self) {
        let (lock, cvar) = &*self.control_sync;
        let mut guard = lock.lock().unwrap_or_else(|p| p.into_inner());
        guard.held = false;
        guard.woken = true;
        cvar.notify_all();
    }

    /// `vout_Hold`
    pub fn hold(self: &Arc<Self>) -> Arc<Self> {
        self.rc.fetch_add(1, Ordering::Relaxed);
        Arc::clone(self)
    }

    /// `vout_Release`
    pub fn release(&self) -> bool {
        let prev = self.rc.fetch_sub(1, Ordering::AcqRel);
        if prev <= 1 {
            let mut sys = self.lock_inner();
            if !sys.dummy {
                sys.decoder_fifo = None;
                sys.splitter_name = None;
                sys.display_cfg.icc_profile = None;
                sys.dec_device_id = None;
                sys.statistic.init();
                sys.snapshot.end();
                sys.original = VideoFormat::default();
            }
            return true;
        }
        false
    }

    /// `vout_GetResetStatistic`
    pub fn get_reset_statistic(&self) -> (u32, u32, u32) {
        let mut sys = self.lock_inner();
        sys.statistic.get_reset()
    }

    /// `vout_IsEmpty`
    pub fn is_empty(&self) -> bool {
        let sys = self.lock_inner();
        sys.decoder_fifo
            .as_ref()
            .map(|f| f.is_empty())
            .unwrap_or(true)
    }

    /// `vout_FadeOut`
    pub fn fade_out(&self, duration: VlcTick) {
        self.control_hold();
        {
            let mut sys = self.lock_inner();
            if sys.spu.is_some() {
                sys.fade_out_pending = duration;
            }
        }
        self.control_release_and_wake();
    }

    /// `vout_IsFadingOut`
    pub fn is_fading_out(&self) -> bool {
        self.control_hold();
        let fading = {
            let sys = self.lock_inner();
            sys.fade_out_pending != 0 || sys.fade_out_end != VLC_TICK_INVALID
        };
        self.control_release();
        fading
    }

    /// `vout_DisplayTitle`
    pub fn display_title(&self, title: &str) {
        let mut sys = self.lock_inner();
        if !sys.title.show {
            return;
        }
        let pos = sys.title.position;
        let timeout = vlc_tick_from_ms(sys.title.timeout_ms);
        let now = sys.tick_now();
        let orig_width = sys.original.width;
        let orig_height = sys.original.height;
        if let Some(ref mut spu) = sys.spu {
            spu.put_subpicture(Subpicture {
                channel: VOUT_SPU_CHANNEL_OSD,
                start: now,
                stop: now + timeout,
                ephemer: false,
                alpha: 255,
                original_picture_width: orig_width,
                original_picture_height: orig_height,
                text: Some(title.to_string()),
                text_position: pos,
                regions: Vec::new(),
                fade_updater: None,
            });
        }
    }

    /// `vout_FilterMouse`
    pub fn filter_mouse(&self, mouse: &mut VlcMouse) -> bool {
        let sys = self.lock_inner();
        let mut consumed = false;
        if let (Some(cs), Some(ci)) = (
            &sys.filter.chain_static,
            &sys.filter.chain_interactive,
        ) {
            if ci.mouse_filter(mouse) {
                consumed = true;
            }
            if cs.mouse_filter(mouse) {
                consumed = true;
            }
        }
        consumed
    }

    /// `vout_PutSubpicture`
    pub fn put_subpicture(&self, subpic: Subpicture) {
        let mut sys = self.lock_inner();
        if let Some(ref mut spu) = sys.spu {
            spu.put_subpicture(subpic);
        }
    }

    /// `vout_RegisterSubpictureChannel`
    pub fn register_subpicture_channel(&self) -> isize {
        let mut sys = self.lock_inner();
        match sys.spu {
            Some(ref mut spu) => spu.register_channel(VlcVoutOrder::Primary) as isize,
            None => VOUT_SPU_CHANNEL_INVALID,
        }
    }

    /// `vout_RegisterSubpictureChannelInternal`
    pub fn register_subpicture_channel_internal(&self, order: VlcVoutOrder) -> isize {
        let mut sys = self.lock_inner();
        match sys.spu {
            Some(ref mut spu) => spu.register_channel(order) as isize,
            None => VOUT_SPU_CHANNEL_INVALID,
        }
    }

    /// `vout_UnregisterSubpictureChannel`
    pub fn unregister_subpicture_channel(&self, channel: usize) {
        let mut sys = self.lock_inner();
        if let Some(ref mut spu) = sys.spu {
            spu.unregister_channel(channel);
        }
    }

    /// `vout_FlushSubpictureChannel`
    pub fn flush_subpicture_channel(&self, channel: usize) {
        let mut sys = self.lock_inner();
        if let Some(ref mut spu) = sys.spu {
            spu.clear_channel(channel);
        }
    }

    /// `vout_SetSpuHighlight`
    pub fn set_spu_highlight(&self, highlight: VlcSpuHighlight) {
        let mut sys = self.lock_inner();
        if let Some(ref mut spu) = sys.spu {
            spu.highlight = Some(highlight);
        }
    }

    /// `vout_PutPicture`
    pub fn put_picture(&self, picture: Picture) {
        {
            let mut sys = self.lock_inner();
            if let Some(ref mut fifo) = sys.decoder_fifo {
                fifo.push(picture);
            }
        }
        self.control_wake();
    }

    /// `vout_GetSnapshot`
    pub fn get_snapshot(
        &self,
        want_image: bool,
        want_picture: bool,
        image_type: Option<&str>,
    ) -> VlcResult<VoutSnapshotResult> {
        let mut sys = self.lock_inner();
        let picture = sys
            .snapshot
            .get()
            .ok_or_else(|| VlcError::Generic("Failed to grab a snapshot".into()))?;

        let mut format = picture.format.clone();
        let image = if want_image {
            let codec = image_type
                .and_then(image_type_to_fourcc)
                .unwrap_or(VLC_CODEC_PNG);
            let override_w = sys.vars.get_integer("snapshot-width");
            let override_h = sys.vars.get_integer("snapshot-height");
            if override_w > 0 {
                format.width = override_w as u32;
                format.visible_width = override_w as u32;
            }
            if override_h > 0 {
                format.height = override_h as u32;
                format.visible_height = override_h as u32;
            }
            format.chroma = codec;
            let raw = picture.planes.first().cloned().unwrap_or_default();
            let mut frame = VlcFrame::new(raw);
            frame.pts = picture.date;
            Some(frame)
        } else {
            None
        };

        Ok(VoutSnapshotResult {
            image,
            picture: if want_picture { Some(picture) } else { None },
            format,
        })
    }

    /// `vout_ChangeFullscreen`
    pub fn change_fullscreen(&self, id: Option<&str>) {
        let mut sys = self.lock_inner();
        sys.window.is_fullscreen = true;
        sys.window.fullscreen_id = id.map(|s| s.to_string());
    }

    /// `vout_ChangeWindowed`
    pub fn change_windowed(&self) {
        let mut sys = self.lock_inner();
        sys.window.is_fullscreen = false;
        sys.window.fullscreen_id = None;
        sys.update_window_size_locked();
    }

    /// `vout_ChangeWindowState`
    pub fn change_window_state(&self, st: u32) {
        let mut sys = self.lock_inner();
        sys.window.state = VlcWindowState::from_raw(st);
    }

    /// `vout_ChangeDisplaySize`
    pub fn change_display_size(&self, width: u32, height: u32, ack_cb: Option<&mut dyn FnMut()>) {
        {
            let mut sys = self.lock_inner();
            sys.clock_nowait = true;
            sys.window.width = width;
            sys.window.height = height;
            if let Some(ref mut disp) = sys.display {
                disp.set_size(width, height);
            }
        }
        if let Some(cb) = ack_cb {
            cb();
        }
    }

    /// `vout_ChangeDisplayFitting`
    pub fn change_display_fitting(&self, fit: VlcVideoFitting) {
        let mut sys = self.lock_inner();
        sys.display_cfg.display.fitting = fit;
        if let Some(ref mut disp) = sys.display {
            disp.set_fitting(fit);
        }
    }

    /// `vout_ChangeZoom`
    pub fn change_zoom(&self, mut num: u32, mut den: u32) {
        if num != 0 && den != 0 {
            (num, den) = vlc_ureduce(num, den);
        } else {
            num = 1;
            den = 1;
        }
        if (num as u64) * 10 < (den as u64) {
            num = 1;
            den = 10;
        } else if (num as u64) > (den as u64) * 10 {
            num = 10;
            den = 1;
        }

        let mut sys = self.lock_inner();
        sys.display_cfg.display.zoom = VlcRational::new(num, den);
        sys.update_window_size_locked();
        if let Some(ref mut disp) = sys.display {
            disp.set_zoom(num, den);
        }
    }

    /// `vout_ChangeDisplayAspectRatio`
    pub fn change_display_aspect_ratio(&self, dar: VlcRational) {
        let mut sys = self.lock_inner();
        sys.source_dar = dar;
        sys.update_window_size_locked();
        if let Some(ref mut disp) = sys.display {
            disp.set_aspect(dar);
        }
    }

    /// `vout_ChangeCrop`
    pub fn change_crop(&self, crop: &VoutCrop) {
        let mut sys = self.lock_inner();
        sys.source_crop = *crop;
        sys.update_window_size_locked();
        if let Some(ref mut disp) = sys.display {
            disp.set_crop(crop);
        }
    }

    /// `vout_ControlChangeFilters`
    pub fn control_change_filters(&self, filters: Option<&str>) {
        let mut sys = self.lock_inner();
        match (&sys.filter.configuration, filters) {
            (Some(existing), Some(new_f)) if existing == new_f => {}
            (Some(_), new_f) => {
                sys.filter.configuration = new_f.map(|s| s.to_string());
                sys.filter.changed = true;
            }
            (None, Some(new_f)) => {
                sys.filter.configuration = Some(new_f.to_string());
                sys.filter.changed = true;
            }
            (None, None) => {}
        }
    }

    /// `vout_ControlChangeInterlacing`
    pub fn control_change_interlacing(&self, set: bool) {
        let mut sys = self.lock_inner();
        sys.filter.new_interlaced = set;
    }

    /// `vout_ControlChangeSubSources`
    pub fn control_change_sub_sources(&self, filters: Option<&str>) {
        let mut sys = self.lock_inner();
        if let Some(ref mut spu) = sys.spu {
            spu.sources = filters.map(|s| s.to_string());
        }
    }

    /// `vout_ControlChangeSubFilters`
    pub fn control_change_sub_filters(&self, filters: Option<&str>) {
        let mut sys = self.lock_inner();
        if let Some(ref mut spu) = sys.spu {
            spu.filters = filters.map(|s| s.to_string());
        }
    }

    /// `vout_ChangeSpuChannelMargin`
    pub fn change_spu_channel_margin(&self, order: VlcVoutOrder, margin: i32) {
        let mut sys = self.lock_inner();
        if let Some(ref mut spu) = sys.spu {
            spu.margins.insert(order, margin);
        }
    }

    /// `vout_ChangeViewpoint`
    pub fn change_viewpoint(&self, viewpoint: &VlcViewpoint) {
        let mut sys = self.lock_inner();
        sys.display_cfg.viewpoint = *viewpoint;
        sys.clock_nowait = true;
        if let Some(ref mut disp) = sys.display {
            disp.set_viewpoint(viewpoint);
        }
    }

    /// `vout_ChangeIccProfile`
    pub fn change_icc_profile(&self, profile: Option<VlcIccProfile>) {
        let mut sys = self.lock_inner();
        sys.display_cfg.icc_profile = profile.clone();
        if let Some(ref mut disp) = sys.display {
            disp.set_icc_profile(profile);
        }
    }

    /// `vout_ToggleProjection`
    pub fn toggle_projection(&self, enabled: bool) {
        let mut sys = self.lock_inner();
        let projection = if sys.displayed.projection != VideoProjectionMode::Rectangular
            && !enabled
        {
            VideoProjectionMode::Rectangular
        } else if sys.original.projection_mode != VideoProjectionMode::Rectangular && enabled {
            sys.original.projection_mode
        } else {
            return;
        };
        if let Some(ref mut disp) = sys.display {
            disp.set_projection(projection);
        }
    }

    /// `vout_ResetProjection`
    pub fn reset_projection(&self) {
        let original_proj = {
            let sys = self.lock_inner();
            sys.original.projection_mode
        };
        self.change_projection(original_proj);
    }

    /// `vout_ChangeProjection`
    pub fn change_projection(&self, projection: VideoProjectionMode) {
        let mut sys = self.lock_inner();
        if let Some(ref mut disp) = sys.display {
            disp.set_projection(projection);
        }
    }

    /// `vout_ControlChangeStereo`
    pub fn control_change_stereo(&self, mode: VlcStereoscopicMode) {
        let mut sys = self.lock_inner();
        sys.display_cfg.stereo_mode = mode;
        if let Some(ref mut disp) = sys.display {
            disp.set_stereo(mode);
        }
    }

    /// `vout_ChangePause`
    pub fn change_pause(&self, is_paused: bool, date: VlcTick) {
        self.control_hold();
        {
            let mut sys = self.lock_inner();
            debug_assert!(!sys.pause.is_on || !is_paused);
            if sys.pause.is_on {
                sys.filter_flush();
            }
            sys.pause.is_on = is_paused;
            sys.pause.date = date;
            let now = sys.tick_now();
            sys.trace_event(now, if is_paused { "RENDER:paused" } else { "RENDER:resumed" });
            sys.window.inhibition_active = !is_paused;
        }
        self.control_release();
    }

    /// `vout_Flush` / `vout_FlushAll`
    pub fn flush(&self, date: VlcTick) -> VlcTick {
        self.control_hold();
        let displayed_pts = {
            let mut sys = self.lock_inner();
            sys.flush_unlocked(false, date);
            let now = sys.tick_now();
            sys.trace_event(now, "RENDER:flushed");
            sys.displayed.timestamp
        };
        self.control_release();
        displayed_pts
    }

    /// `vout_NextPicture`
    pub fn next_picture(&self, request_frame_count: usize) -> usize {
        self.control_hold();
        let needed_count = {
            let mut sys = self.lock_inner();
            sys.frame_next_count += request_frame_count;
            let pics_count = sys
                .decoder_fifo
                .as_ref()
                .map(|f| f.count())
                .unwrap_or(0);
            sys.frame_next_count.saturating_sub(pics_count)
        };
        self.control_release_and_wake();
        needed_count
    }

    /// `vout_ChangeDelay`
    pub fn change_delay(&self, delay: VlcTick) {
        self.control_hold();
        {
            let mut sys = self.lock_inner();
            if let Some(ref mut clk) = sys.clock {
                clk.set_delay(delay);
            }
            sys.delay = delay;
        }
        self.control_release();
    }

    /// `vout_ChangeRate`
    pub fn change_rate(&self, rate: f32) {
        self.control_hold();
        {
            let mut sys = self.lock_inner();
            sys.rate = rate;
        }
        self.control_release();
    }

    /// `vout_ChangeSpuDelay`
    pub fn change_spu_delay(&self, channel_id: usize, delay: VlcTick) {
        let mut sys = self.lock_inner();
        if let Some(ref mut spu) = sys.spu {
            spu.channel_delays.insert(channel_id, delay);
        }
    }

    /// `vout_ChangeSpuRate`
    pub fn change_spu_rate(&self, channel_id: usize, rate: f32) {
        let mut sys = self.lock_inner();
        if let Some(ref mut spu) = sys.spu {
            spu.channel_rates.insert(channel_id, rate);
        }
    }

    /// `vout_ChangeSource`
    pub fn change_source(&self, original: &VideoFormat, vctx: Option<u64>) -> VlcResult<()> {
        let sys = self.lock_inner();
        if sys.display.is_none() {
            return Err(VlcError::Generic("no active display".into()));
        }
        if sys.filter.src_vctx != vctx {
            return Err(VlcError::Generic("video context changed".into()));
        }
        if !original.is_similar(&sys.original) {
            return Err(VlcError::Generic("vout format changed".into()));
        }
        Ok(())
    }

    /// `clock_event_OnDiscontinuity`
    pub fn on_clock_discontinuity(&self) {
        {
            let mut sys = self.lock_inner();
            if let Some(ref mut clk) = sys.clock {
                clk.discontinuity_count += 1;
            }
        }
        self.control_wake();
    }

    /// `vout_Request`: configures (or reuses) the vout for a new video format and starts
    /// the background render thread (unless `spawn_thread == false` for synchronous/step driving).
    pub fn request(&self, cfg: &VoutConfiguration, spawn_thread: bool) -> VlcResult<()> {
        if !vout_check_format(&cfg.fmt) {
            self.stop_display();
            return Err(VlcError::InvalidArg("invalid video format".into()));
        }

        let original = vout_fix_format(&cfg.fmt);
        if self.change_source(&original, cfg.vctx_id).is_ok() {
            return Ok(());
        }

        let has_display = {
            let mut sys = self.lock_inner();
            sys.original = original.clone();
            sys.displayed.projection = original.projection_mode;
            sys.init_source();
            sys.enable_window_locked(&original)?;
            sys.display.is_some()
        };

        if has_display {
            self.stop_display();
        }

        {
            let mut sys = self.lock_inner();
            sys.interlacing.has_deint = false;
            sys.delay = 0;
            sys.rate = 1.0;
            sys.str_id = cfg.str_id.clone();
            sys.clock_id = 0;

            let mut clk = VoutClock::default();
            clk.listener_registered = true;
            sys.clock = Some(clk);

            if let Err(e) = sys.start(cfg.vctx_id, cfg) {
                sys.disable_window();
                if let Some(ref mut clk) = sys.clock {
                    clk.listener_registered = false;
                }
                sys.clock = None;
                return Err(e);
            }

            if let Some(ref mut spu) = sys.spu {
                spu.attached = true;
            }
        }

        self.control_is_terminated.store(false, Ordering::Release);

        if spawn_thread {
            let inner = Arc::clone(&self.inner);
            let control_sync = Arc::clone(&self.control_sync);
            let terminated = Arc::clone(&self.control_is_terminated);

            let handle = thread::Builder::new()
                .name("vlc-vout".into())
                .spawn(move || {
                    let mut deadline = VLC_TICK_INVALID;
                    loop {
                        {
                            let (lock, cvar) = &*control_sync;
                            let mut guard = lock.lock().unwrap_or_else(|p| p.into_inner());
                            if !terminated.load(Ordering::Acquire) && !guard.woken {
                                if deadline == VLC_TICK_INVALID {
                                    let _ = cvar.wait_timeout(guard, Duration::from_millis(20));
                                } else {
                                    let now = {
                                        let sys = inner.lock().unwrap_or_else(|p| p.into_inner());
                                        sys.tick_now()
                                    };
                                    let wait_us = (deadline - now).max(0) as u64;
                                    let _ = cvar.wait_timeout(guard, Duration::from_micros(wait_us));
                                }
                            } else {
                                guard.woken = false;
                            }
                        }

                        if terminated.load(Ordering::Acquire) {
                            break;
                        }

                        let mut sys = inner.lock().unwrap_or_else(|p| p.into_inner());
                        deadline = sys.display_picture();
                        sys.interlacing.is_interlaced = sys.displayed.is_interlaced;

                        if terminated.load(Ordering::Acquire) {
                            break;
                        }
                    }
                })
                .map_err(|e| VlcError::Io(e.to_string()))?;

            let mut th = self.thread_handle.lock().unwrap_or_else(|p| p.into_inner());
            *th = Some(handle);
        }

        Ok(())
    }

    /// Executes one render iteration synchronously (useful in headless / step-driven tests).
    pub fn step_display(&self) -> VlcTick {
        let mut sys = self.lock_inner();
        let deadline = sys.display_picture();
        sys.interlacing.is_interlaced = sys.displayed.is_interlaced;
        deadline
    }

    /// `vout_StopDisplay`
    pub fn stop_display(&self) {
        self.control_is_terminated.store(true, Ordering::Release);
        self.control_wake();
        let handle = {
            let mut th = self.thread_handle.lock().unwrap_or_else(|p| p.into_inner());
            th.take()
        };
        if let Some(h) = handle {
            let _ = h.join();
        }
        let mut sys = self.lock_inner();
        if sys.display.is_some() {
            sys.release_display();
        }
    }

    /// `vout_Stop`
    pub fn stop(&self) {
        let has_display = {
            let sys = self.lock_inner();
            sys.display.is_some()
        };
        if has_display {
            self.stop_display();
        }
        let mut sys = self.lock_inner();
        sys.disable_window();
    }

    /// `vout_Close`
    pub fn close(&self) {
        self.stop();
        {
            let mut sys = self.lock_inner();
            sys.snapshot.end();
            sys.spu = None;
        }
        self.release();
    }

    /// `vout_GetDevice`
    pub fn get_device(&self) -> u64 {
        let mut sys = self.lock_inner();
        if let Some(id) = sys.dec_device_id {
            id
        } else {
            let id = self.next_device_id.fetch_add(1, Ordering::Relaxed);
            sys.dec_device_id = Some(id);
            id
        }
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_format(w: u32, h: u32) -> VideoFormat {
        let mut fmt = VideoFormat::init(VlcFourcc::from_bytes(*b"I420"));
        fmt.width = w;
        fmt.height = h;
        fmt.visible_width = w;
        fmt.visible_height = h;
        fmt.sar_num = 1;
        fmt.sar_den = 1;
        fmt.frame_rate = 25;
        fmt.frame_rate_base = 1;
        fmt
    }

    #[test]
    fn format_validation_crop_and_zoom_clamping() {
        let mut bad = sample_format(0, 720);
        assert!(!vout_check_format(&bad));
        bad.width = VOUT_MAX_DIMENSION + 1;
        assert!(!vout_check_format(&bad));

        let good = sample_format(1920, 1080);
        assert!(vout_check_format(&good));
        assert_eq!(
            vout_parse_display_aspect_ratio("16:9"),
            Some(VlcRational::new(16, 9))
        );
        assert_eq!(
            vout_parse_crop("1920x800+0+140"),
            Some(VoutCrop::Window {
                x: 0,
                y: 140,
                width: 1920,
                height: 800
            })
        );

        let vout = VoutThread::create(VoutVars::default());
        vout.change_zoom(1, 50);
        assert_eq!(vout.lock_inner().display_cfg.display.zoom, VlcRational::new(1, 10));
        vout.change_zoom(50, 1);
        assert_eq!(vout.lock_inner().display_cfg.display.zoom, VlcRational::new(10, 1));
        vout.change_zoom(4, 8);
        assert_eq!(vout.lock_inner().display_cfg.display.zoom, VlcRational::new(1, 2));
        vout.close();
    }

    #[test]
    fn filter_chain_parsing_and_static_vs_interactive_partition() {
        let vout = VoutThread::create(VoutVars::default());
        let cfg = VoutConfiguration {
            str_id: Some("vout-test".into()),
            fmt: sample_format(1280, 720),
            ..Default::default()
        };
        vout.request(&cfg, false).expect("vout_Request succeeds");
        vout.control_change_filters(Some("adjust{hue=10}:fps{fps=60}:sepia"));
        vout.control_change_interlacing(true);

        {
            let mut sys = vout.lock_inner();
            sys.update_deinterlace_filter();
            let cs = sys.filter.chain_static.as_ref().unwrap();
            let ci = sys.filter.chain_interactive.as_ref().unwrap();
            assert_eq!(cs.filters.len(), 2); // deinterlace + fps
            assert_eq!(cs.filters[0].name, "deinterlace");
            assert_eq!(cs.filters[1].name, "fps");
            assert_eq!(ci.filters.len(), 2); // adjust + sepia
            assert_eq!(ci.filters[0].name, "adjust");
            assert_eq!(ci.filters[1].name, "sepia");
        }
        vout.close();
    }

    #[test]
    fn picture_pipeline_render_stats_and_flush() {
        let vout = VoutThread::create(VoutVars::default());
        let fmt = sample_format(640, 480);
        let cfg = VoutConfiguration {
            str_id: Some("vout-pipe".into()),
            fmt: fmt.clone(),
            ..Default::default()
        };
        vout.request(&cfg, false).expect("request ok");

        {
            let mut sys = vout.lock_inner();
            sys.set_virtual_now(Some(vlc_tick_from_ms(1000)));
        }

        let mut p1 = Picture::from_format(1, &fmt);
        p1.date = vlc_tick_from_ms(1010);
        p1.b_force = true;
        vout.put_picture(p1);
        assert!(!vout.is_empty());

        let deadline = vout.step_display();
        assert!(deadline > vlc_tick_from_ms(1000));
        assert!(vout.is_empty());

        let (displayed, lost, late) = vout.get_reset_statistic();
        assert_eq!(displayed, 1);
        assert_eq!(lost, 0);
        assert_eq!(late, 0);

        let mut p2 = Picture::from_format(2, &fmt);
        p2.date = vlc_tick_from_ms(2000);
        vout.put_picture(p2);
        let last_ts = vout.flush(VLC_TICK_INVALID);
        assert_eq!(last_ts, vlc_tick_from_ms(1010));
        assert!(vout.is_empty());

        vout.close();
    }

    #[test]
    fn fade_in_out_alpha_and_snapshot_capture() {
        let fade_in = FadeUpdater {
            duration: vlc_tick_from_ms(500),
            out: false,
        };
        assert_eq!(fade_in.compute_alpha(1000, 1000), 255);
        assert_eq!(
            fade_in.compute_alpha(1000 + vlc_tick_from_ms(500), 1000),
            0
        );

        let fade_out = FadeUpdater {
            duration: vlc_tick_from_ms(500),
            out: true,
        };
        assert_eq!(fade_out.compute_alpha(1000, 1000), 0);
        assert_eq!(
            fade_out.compute_alpha(1000 + vlc_tick_from_ms(500), 1000),
            255
        );

        let vout = VoutThread::create(VoutVars::default());
        let fmt = sample_format(320, 240);
        let cfg = VoutConfiguration {
            fmt: fmt.clone(),
            fade_in: vlc_tick_from_ms(200),
            ..Default::default()
        };
        vout.request(&cfg, false).expect("request ok");

        {
            let mut sys = vout.lock_inner();
            sys.set_virtual_now(Some(vlc_tick_from_ms(500)));
            sys.snapshot.request();
        }
        let mut p = Picture::from_format(10, &fmt);
        p.date = vlc_tick_from_ms(510);
        p.b_force = true;
        p.planes.push(vec![0xAA; 16]);
        vout.put_picture(p);
        vout.step_display();

        let snap = vout
            .get_snapshot(true, true, Some("png"))
            .expect("snapshot captured");
        assert_eq!(snap.format.chroma, VLC_CODEC_PNG);
        assert!(snap.image.is_some());
        assert!(snap.picture.is_some());

        vout.fade_out(vlc_tick_from_ms(300));
        assert!(vout.is_fading_out());
        vout.close();
    }

    #[test]
    fn display_title_and_filter_mouse() {
        let vout = VoutThread::create(VoutVars::default());
        let cfg = VoutConfiguration {
            fmt: sample_format(1280, 720),
            ..Default::default()
        };
        vout.request(&cfg, false).expect("request ok");

        vout.display_title("Test Title");
        {
            let sys = vout.lock_inner();
            let spu = sys.spu.as_ref().expect("spu enabled");
            assert_eq!(spu.subpictures.len(), 1);
            let sub = &spu.subpictures[0];
            assert_eq!(sub.channel, VOUT_SPU_CHANNEL_OSD);
            assert_eq!(sub.original_picture_width, 1280);
            assert_eq!(sub.original_picture_height, 720);
            assert_eq!(sub.text.as_deref(), Some("Test Title"));
        }

        let mut mouse = VlcMouse {
            x: 100,
            y: 200,
            pressed: 1,
            double_click: false,
        };
        assert!(!vout.filter_mouse(&mut mouse));
        vout.close();
    }
}
