//! Pure-Rust port of `videolan/vlc` `src/video_output/display.h`
//! (including the `"vout display"` wrapper contract from `src/video_output/vout_wrapper.h`).
//!
//! Upstream provenance:
//! - File: `src/video_output/display.h`
//! - Copyright (C) 2009 Laurent Aimar <fenrir _AT_ videolan _DOT_ org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! This module provides self-contained safe Rust definitions and state-management
//! routines for `vout_display_t`, `video_format_t` aspect/crop synchronization,
//! display placement, and wrapper property updates.

use crate::prelude::*;

/// Use the aspect ratio from the source video format (`VLC_DAR_FROM_SOURCE`).
pub const VLC_DAR_FROM_SOURCE: VlcRational = VlcRational { num: 0, den: 0 };

/// Use the whole display area to show the video (`VLC_DAR_FILL_DISPLAY`).
pub const VLC_DAR_FILL_DISPLAY: VlcRational = VlcRational { num: 1, den: 0 };

/// Maximum numerator/denominator bound used by [`VoutFixFormatAR`] when reducing SAR.
pub const VOUT_AR_REDUCE_MAX: u64 = 50_000;

/// Horizontal alignment constants (`VLC_VIDEO_ALIGN_*`).
pub const VLC_VIDEO_ALIGN_CENTER: i8 = 0;
pub const VLC_VIDEO_ALIGN_LEFT: i8 = 1;
pub const VLC_VIDEO_ALIGN_RIGHT: i8 = 2;
pub const VLC_VIDEO_ALIGN_TOP: i8 = 1;
pub const VLC_VIDEO_ALIGN_BOTTOM: i8 = 2;

/// Checks whether `r` equals [`VLC_DAR_FROM_SOURCE`].
#[inline]
pub const fn vlc_dar_is_from_source(r: VlcRational) -> bool {
    r.num == VLC_DAR_FROM_SOURCE.num && r.den == VLC_DAR_FROM_SOURCE.den
}

/// Checks whether `r` equals [`VLC_DAR_FILL_DISPLAY`].
#[inline]
pub const fn vlc_dar_is_fill_display(r: VlcRational) -> bool {
    r.num == VLC_DAR_FILL_DISPLAY.num && r.den == VLC_DAR_FILL_DISPLAY.den
}

/// Picture orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum video_orientation_t {
    #[default]
    ORIENT_TOP_LEFT = 0,
    ORIENT_TOP_RIGHT = 1,
    ORIENT_BOTTOM_LEFT = 2,
    ORIENT_BOTTOM_RIGHT = 3,
    ORIENT_LEFT_TOP = 4,
    ORIENT_LEFT_BOTTOM = 5,
    ORIENT_RIGHT_TOP = 6,
    ORIENT_RIGHT_BOTTOM = 7,
}

impl video_orientation_t {
    pub const ORIENT_NORMAL: Self = Self::ORIENT_TOP_LEFT;
    pub const ORIENT_HFLIPPED: Self = Self::ORIENT_TOP_RIGHT;
    pub const ORIENT_VFLIPPED: Self = Self::ORIENT_BOTTOM_LEFT;
    pub const ORIENT_ROTATED_180: Self = Self::ORIENT_BOTTOM_RIGHT;
    pub const ORIENT_TRANSPOSED: Self = Self::ORIENT_LEFT_TOP;
    pub const ORIENT_ROTATED_270: Self = Self::ORIENT_LEFT_BOTTOM;
    pub const ORIENT_ROTATED_90: Self = Self::ORIENT_RIGHT_TOP;
    pub const ORIENT_ANTI_TRANSPOSED: Self = Self::ORIENT_RIGHT_BOTTOM;

    /// Returns `true` if this orientation swaps width and height (`ORIENT_IS_SWAP`).
    #[inline]
    pub const fn is_swap(self) -> bool {
        ((self as u8) & 4) != 0
    }
}

/// Video projection mode (`video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum video_projection_mode_t {
    #[default]
    PROJECTION_MODE_RECTANGULAR = 0,
    PROJECTION_MODE_EQUIRECTANGULAR = 1,
    PROJECTION_MODE_CUBEMAP_LAYOUT_STANDARD = 0x100,
}

/// Stereoscopic display mode (`vlc_stereoscopic_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum vlc_stereoscopic_mode_t {
    #[default]
    VIDEO_STEREO_OUTPUT_AUTO = 0,
    VIDEO_STEREO_OUTPUT_STEREO = 1,
    VIDEO_STEREO_OUTPUT_LEFT_ONLY = 2,
    VIDEO_STEREO_OUTPUT_RIGHT_ONLY = 3,
    VIDEO_STEREO_OUTPUT_SIDE_BY_SIDE = 4,
}

/// Video alignment within the display (`vlc_video_align_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct vlc_video_align_t {
    pub horizontal: i8,
    pub vertical: i8,
}

/// Video automatic scale fitting (`enum vlc_video_fitting`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum vlc_video_fitting {
    #[default]
    VLC_VIDEO_FIT_NONE = 0,
    VLC_VIDEO_FIT_SMALLER = 1,
    VLC_VIDEO_FIT_LARGER = 2,
    VLC_VIDEO_FIT_WIDTH = 3,
    VLC_VIDEO_FIT_HEIGHT = 4,
}

/// Area to use to position subpictures (`enum vlc_subpicture_area`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum vlc_subpicture_area {
    #[default]
    VLC_SUBPICTURE_AREA_VIDEO = 0,
    VLC_SUBPICTURE_AREA_WINDOW = 1,
    VLC_SUBPICTURE_AREA_VIDEO_CROP = 2,
}

/// Viewpoint orientation (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct vlc_viewpoint_t {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

/// ICC color profile payload (`vlc_icc_profile_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct vlc_icc_profile_t {
    pub data: Vec<u8>,
}

/// Video context descriptor (`vlc_video_context`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct vlc_video_context {
    pub id: u64,
    pub device_name: String,
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct video_format_t {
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
    pub orientation: video_orientation_t,
    pub projection_mode: video_projection_mode_t,
    pub pose: vlc_viewpoint_t,
}

impl Default for video_format_t {
    fn default() -> Self {
        Self {
            i_chroma: VlcFourcc::default(),
            i_width: 0,
            i_height: 0,
            i_x_offset: 0,
            i_y_offset: 0,
            i_visible_width: 0,
            i_visible_height: 0,
            i_sar_num: 1,
            i_sar_den: 1,
            i_frame_rate: 0,
            i_frame_rate_base: 1,
            orientation: video_orientation_t::ORIENT_TOP_LEFT,
            projection_mode: video_projection_mode_t::PROJECTION_MODE_RECTANGULAR,
            pose: vlc_viewpoint_t::default(),
        }
    }
}

impl video_format_t {
    /// Copies visible crop rectangle fields from `src` (`video_format_CopyCrop`).
    pub fn copy_crop(&mut self, src: &Self) {
        self.i_x_offset = src.i_x_offset;
        self.i_y_offset = src.i_y_offset;
        self.i_visible_width = src.i_visible_width;
        self.i_visible_height = src.i_visible_height;
    }

    /// Returns a copy of `self` with orientation rotation applied to dimensions and SAR
    /// (`video_format_ApplyRotation`).
    pub fn apply_rotation(&self) -> Self {
        let mut out = self.clone();
        if self.orientation.is_swap() {
            out.i_width = self.i_height;
            out.i_height = self.i_width;
            out.i_visible_width = self.i_visible_height;
            out.i_visible_height = self.i_visible_width;
            out.i_x_offset = self.i_y_offset;
            out.i_y_offset = self.i_x_offset;
            out.i_sar_num = self.i_sar_den;
            out.i_sar_den = self.i_sar_num;
        }
        out.orientation = video_orientation_t::ORIENT_TOP_LEFT;
        out
    }
}

/// Display placement rectangle (`vout_display_place_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct vout_display_place_t {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Display placement and zoom configuration (`struct vout_display_placement`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct vout_display_placement {
    pub width: u32,
    pub height: u32,
    pub sar: VlcRational,
    pub align: vlc_video_align_t,
    pub fitting: vlc_video_fitting,
    pub zoom: VlcRational,
    pub full_fill: vlc_subpicture_area,
}

impl Default for vout_display_placement {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            sar: VlcRational::new(1, 1),
            align: vlc_video_align_t::default(),
            fitting: vlc_video_fitting::VLC_VIDEO_FIT_SMALLER,
            zoom: VlcRational::new(1, 1),
            full_fill: vlc_subpicture_area::VLC_SUBPICTURE_AREA_VIDEO,
        }
    }
}

/// User configuration for a video output display (`vout_display_cfg_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct vout_display_cfg_t {
    pub display: vout_display_placement,
    pub icc_profile: Option<vlc_icc_profile_t>,
    pub projection: video_projection_mode_t,
    pub viewpoint: vlc_viewpoint_t,
    pub stereo_mode: vlc_stereoscopic_mode_t,
}

/// Crop specification (`struct vout_crop`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum vout_crop {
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

/// Compares two [`vout_crop`] values for semantic equality (`vout_CropEqual`).
pub fn vout_CropEqual(a: &vout_crop, b: &vout_crop) -> bool {
    match (a, b) {
        (vout_crop::None, vout_crop::None) => true,
        (vout_crop::Ratio(ra), vout_crop::Ratio(rb)) => {
            (ra.num as u64) * (rb.den as u64) == (rb.num as u64) * (ra.den as u64)
        }
        (
            vout_crop::Window { x: ax, y: ay, width: aw, height: ah },
            vout_crop::Window { x: bx, y: by, width: bw, height: bh },
        ) => ax == bx && ay == by && aw == bw && ah == bh,
        (
            vout_crop::Border { left: al, right: ar, top: at, bottom: ab },
            vout_crop::Border { left: bl, right: br, top: bt, bottom: bb },
        ) => al == bl && ar == br && at == bt && ab == bb,
        _ => false,
    }
}

/// Video picture payload (`picture_t`) passed through `vout_ConvertForDisplay`.
#[derive(Debug, Clone, PartialEq)]
pub struct picture_t {
    pub format: video_format_t,
    pub frame: VlcFrame,
}

/// Display backend callbacks mirroring `struct vlc_display_operations`.
pub trait VoutDisplayOps {
    fn set_display_size(&mut self, _width: u32, _height: u32) -> VlcResult<()> {
        Ok(())
    }

    fn set_source_crop(&mut self, _source: &video_format_t) -> VlcResult<()> {
        Ok(())
    }

    fn set_source_aspect(&mut self, _source: &video_format_t) -> VlcResult<()> {
        Ok(())
    }

    fn video_place_changed(&mut self, _place: &vout_display_place_t) -> VlcResult<()> {
        Ok(())
    }

    fn reset_pictures(&mut self, _fmt: &mut video_format_t) -> VlcResult<()> {
        Ok(())
    }

    fn set_viewpoint(&mut self, _vp: &vlc_viewpoint_t) -> VlcResult<()> {
        Ok(())
    }

    fn set_icc_profile(&mut self, _profile: Option<&vlc_icc_profile_t>) {}

    fn set_projection(&mut self, _projection: video_projection_mode_t) -> VlcResult<()> {
        Ok(())
    }

    fn set_stereo(&mut self, _mode: vlc_stereoscopic_mode_t) -> VlcResult<()> {
        Err(VlcError::Unsupported("stereo mode not supported by display".to_string()))
    }

    fn update_format(
        &mut self,
        _fmt: &video_format_t,
        _vctx: Option<&vlc_video_context>,
    ) -> VlcResult<()> {
        Err(VlcError::Generic("update_format not implemented".to_string()))
    }

    fn convert_picture(&mut self, picture: picture_t) -> picture_t {
        picture
    }

    fn flush_filters(&mut self) {}
}

/// Video output display state (`vout_display_t` + private wrapper state).
pub struct vout_display_t {
    pub cfg: vout_display_cfg_t,
    pub projection_failed: bool,
    pub crop: vout_crop,
    pub dar: VlcRational,
    pub source: video_format_t,
    pub display_fmt: video_format_t,
    pub src_vctx: Option<vlc_video_context>,
    pub src_place: vout_display_place_t,
    pub converter_active: bool,
    pub reset_count: u64,
    pub filter_flush_count: u64,
    pub ops: Option<Box<dyn VoutDisplayOps>>,
}

impl Default for vout_display_t {
    fn default() -> Self {
        Self {
            cfg: vout_display_cfg_t::default(),
            projection_failed: false,
            crop: vout_crop::None,
            dar: VLC_DAR_FROM_SOURCE,
            source: video_format_t::default(),
            display_fmt: video_format_t::default(),
            src_vctx: None,
            src_place: vout_display_place_t::default(),
            converter_active: false,
            reset_count: 0,
            filter_flush_count: 0,
            ops: None,
        }
    }
}

impl vout_display_t {
    /// Creates a new [`vout_display_t`] initialized with a source format and display configuration.
    pub fn new(
        source: video_format_t,
        cfg: vout_display_cfg_t,
        vctx: Option<vlc_video_context>,
        ops: Option<Box<dyn VoutDisplayOps>>,
    ) -> Self {
        let mut vd = Self {
            cfg,
            projection_failed: false,
            crop: vout_crop::None,
            dar: VLC_DAR_FROM_SOURCE,
            display_fmt: source.clone(),
            source,
            src_vctx: vctx,
            src_place: vout_display_place_t::default(),
            converter_active: false,
            reset_count: 0,
            filter_flush_count: 0,
            ops,
        };
        vd.converter_active = formats_require_converter(&vd.source, &vd.display_fmt);
        let _ = place_video_in_display(&mut vd);
        vd
    }
}

/// Reduces `nom / den` to fit within `max` using continued fractions (`vlc_ureduce`).
///
/// Returns `((dst_num, dst_den), is_exact)`.
pub fn vlc_ureduce(mut nom: u64, mut den: u64, mut max: u64) -> ((u32, u32), bool) {
    if den == 0 {
        return ((0, 1), true);
    }

    let mut gcd = nom;
    let mut b = den;
    while b != 0 {
        let r = gcd % b;
        gcd = b;
        b = r;
    }
    if gcd != 0 {
        nom /= gcd;
        den /= gcd;
    }

    let u32_max = u32::MAX as u64;
    if max == 0 || max > u32_max {
        max = u32_max;
    }

    let mut exact = true;
    if nom > max || den > max {
        let mut a0_num: u64 = 0;
        let mut a0_den: u64 = 1;
        let mut a1_num: u64 = 1;
        let mut a1_den: u64 = 0;
        exact = false;

        loop {
            let x = nom / den;
            if x > max {
                break;
            }
            let Some(mul_n) = x.checked_mul(a1_num) else { break };
            let Some(a2_num) = mul_n.checked_add(a0_num) else { break };
            let Some(mul_d) = x.checked_mul(a1_den) else { break };
            let Some(a2_den) = mul_d.checked_add(a0_den) else { break };

            if a2_num > max || a2_den > max {
                break;
            }

            nom %= den;
            a0_num = a1_num;
            a0_den = a1_den;
            a1_num = a2_num;
            a1_den = a2_den;

            if nom == 0 {
                break;
            }
            core::mem::swap(&mut nom, &mut den);
        }

        nom = a1_num;
        den = a1_den;

        if den == 0 {
            nom = max;
            den = 1;
        }
    }

    ((nom as u32, den as u32), exact)
}

/// Normalizes and bounds a [`video_format_t`]'s sample aspect ratio (`VoutFixFormatAR`).
///
/// Reduces `i_sar_num / i_sar_den` with a maximum bound of `50000`, and resets invalid
/// or non-positive ratios to `1:1`.
pub fn VoutFixFormatAR(fmt: &mut video_format_t) {
    let ((num, den), _) =
        vlc_ureduce(fmt.i_sar_num as u64, fmt.i_sar_den as u64, VOUT_AR_REDUCE_MAX);
    if num == 0 || den == 0 {
        fmt.i_sar_num = 1;
        fmt.i_sar_den = 1;
    } else {
        fmt.i_sar_num = num;
        fmt.i_sar_den = den;
    }
}

/// Computes the default display dimensions for `source` and `dp` (`vout_display_GetDefaultDisplaySize`).
pub fn vout_display_GetDefaultDisplaySize(
    source: &video_format_t,
    dp: &vout_display_placement,
) -> (u32, u32) {
    let src_sar_num = source.i_sar_num.max(1) as u64;
    let src_sar_den = source.i_sar_den.max(1) as u64;
    let dp_sar_num = dp.sar.num.max(1) as u64;
    let dp_sar_den = dp.sar.den.max(1) as u64;

    let (mut width, mut height) = if src_sar_num >= src_sar_den {
        let w = (source.i_visible_width as u64) * src_sar_num * dp_sar_den / src_sar_den / dp_sar_num;
        (w, source.i_visible_height as u64)
    } else {
        let h = (source.i_visible_height as u64) * src_sar_den * dp_sar_num / src_sar_num / dp_sar_den;
        (source.i_visible_width as u64, h)
    };

    let zoom_num = dp.zoom.num.max(1) as u64;
    let zoom_den = dp.zoom.den.max(1) as u64;
    width = width * zoom_num / zoom_den;
    height = height * zoom_num / zoom_den;

    if source.orientation.is_swap() {
        core::mem::swap(&mut width, &mut height);
    }

    (width as u32, height as u32)
}

/// Computes the display placement rectangle for `source` within `dp` (`vout_display_PlacePicture`).
pub fn vout_display_PlacePicture(
    source: &video_format_t,
    dp: &vout_display_placement,
) -> vout_display_place_t {
    let source_rot = source.apply_rotation();
    if dp.width == 0 || dp.height == 0 {
        return vout_display_place_t::default();
    }

    let (display_width, display_height) = if dp.fitting != vlc_video_fitting::VLC_VIDEO_FIT_NONE {
        (dp.width, dp.height)
    } else {
        vout_display_GetDefaultDisplaySize(&source_rot, dp)
    };

    let mut place = vout_display_place_t::default();

    if source_rot.projection_mode == video_projection_mode_t::PROJECTION_MODE_RECTANGULAR
        && source_rot.i_visible_width > 0
        && source_rot.i_visible_height > 0
        && source_rot.i_sar_num > 0
        && source_rot.i_sar_den > 0
        && dp.sar.num > 0
        && dp.sar.den > 0
    {
        let vis_w = source_rot.i_visible_width as i64;
        let vis_h = source_rot.i_visible_height as i64;
        let sar_n = source_rot.i_sar_num as i64;
        let sar_d = source_rot.i_sar_den as i64;
        let dp_n = dp.sar.num as i64;
        let dp_d = dp.sar.den as i64;

        let scaled_height = (vis_h * sar_d * dp_n * display_width as i64) / (vis_w * sar_n * dp_d);
        let scaled_width = (vis_w * sar_n * dp_d * display_height as i64) / (vis_h * sar_d * dp_n);

        let fit_height = match dp.fitting {
            vlc_video_fitting::VLC_VIDEO_FIT_NONE | vlc_video_fitting::VLC_VIDEO_FIT_SMALLER => {
                scaled_width <= dp.width as i64
            }
            vlc_video_fitting::VLC_VIDEO_FIT_LARGER => scaled_width >= dp.width as i64,
            vlc_video_fitting::VLC_VIDEO_FIT_WIDTH => false,
            vlc_video_fitting::VLC_VIDEO_FIT_HEIGHT => true,
        };

        if fit_height {
            place.width = scaled_width.max(0) as u32;
            place.height = display_height;
        } else {
            place.width = display_width;
            place.height = scaled_height.max(0) as u32;
        }
    } else {
        place.width = display_width;
        place.height = display_height;
    }

    place.x = match dp.align.horizontal {
        x if x == VLC_VIDEO_ALIGN_LEFT => 0,
        x if x == VLC_VIDEO_ALIGN_RIGHT => dp.width as i32 - place.width as i32,
        _ => (dp.width as i32 - place.width as i32) / 2,
    };

    place.y = match dp.align.vertical {
        y if y == VLC_VIDEO_ALIGN_TOP => 0,
        y if y == VLC_VIDEO_ALIGN_BOTTOM => dp.height as i32 - place.height as i32,
        _ => (dp.height as i32 - place.height as i32) / 2,
    };

    place
}

fn formats_require_converter(src: &video_format_t, dst: &video_format_t) -> bool {
    let mut a = src.clone();
    a.i_sar_num = 0;
    a.i_sar_den = 0;
    let mut b = dst.clone();
    b.i_sar_num = 0;
    b.i_sar_den = 0;
    a != b
}

fn place_video_in_display(vd: &mut vout_display_t) -> bool {
    let prev = vd.src_place;
    vd.src_place = vout_display_PlacePicture(&vd.source, &vd.cfg.display);
    prev != vd.src_place
}

fn vout_display_reset(vd: &mut vout_display_t) {
    vd.converter_active = false;
    vd.reset_count += 1;
    let mut fmt = vd.display_fmt.clone();
    let reset_ok = match vd.ops.as_mut() {
        Some(ops) => ops.reset_pictures(&mut fmt).is_ok(),
        None => true,
    };
    vd.display_fmt = fmt;
    if reset_ok {
        vd.converter_active = formats_require_converter(&vd.source, &vd.display_fmt);
    }
}

fn vout_display_crop_ratio(source: &video_format_t, num: u32, den: u32) -> (u32, u32, u32, u32) {
    if num == 0 || den == 0 || source.i_sar_num == 0 || source.i_sar_den == 0 {
        return (0, 0, source.i_visible_width, source.i_visible_height);
    }

    let scaled_width = ((source.i_visible_height as u64) * (num as u64) * (source.i_sar_den as u64)
        / (den as u64)
        / (source.i_sar_num as u64)) as u32;
    let scaled_height = ((source.i_visible_width as u64) * (den as u64) * (source.i_sar_num as u64)
        / (num as u64)
        / (source.i_sar_den as u64)) as u32;

    if source.i_visible_width > scaled_width {
        let left = (source.i_visible_width - scaled_width) / 2;
        (left, 0, left + scaled_width, source.i_visible_height)
    } else if source.i_visible_height > scaled_height {
        let top = (source.i_visible_height - scaled_height) / 2;
        (0, top, source.i_visible_width, top + scaled_height)
    } else {
        (0, 0, source.i_visible_width, source.i_visible_height)
    }
}

fn vout_set_source_aspect(vd: &mut vout_display_t, sar_num: u32, sar_den: u32) -> VlcResult<()> {
    let mut err: VlcResult<()> = Ok(());
    if sar_num == 0 || sar_den == 0 {
        return Err(VlcError::InvalidArg("SAR numerator and denominator must be > 0".to_string()));
    }

    if (vd.source.i_sar_num as u64) * (sar_den as u64)
        == (vd.source.i_sar_den as u64) * (sar_num as u64)
    {
        return Ok(());
    }

    vd.source.i_sar_num = sar_num;
    vd.source.i_sar_den = sar_den;

    let place_changed = place_video_in_display(vd);

    if let Some(ops) = vd.ops.as_mut() {
        if let Err(e) = ops.set_source_aspect(&vd.source) {
            err = Err(e);
        }
    }

    if vd.crop != vout_crop::None {
        if let Err(e) = vout_update_source_crop(vd) {
            err = Err(e);
        }
    }

    if place_changed {
        if let Some(ops) = vd.ops.as_mut() {
            if let Err(e) = ops.video_place_changed(&vd.src_place) {
                err = Err(e);
            }
        }
    }

    err
}

fn update_source_sar(vd: &mut vout_display_t, source: &video_format_t) -> VlcResult<()> {
    let (sar_num, sar_den) = if vlc_dar_is_from_source(vd.dar) {
        let mut fixed_src = source.clone();
        VoutFixFormatAR(&mut fixed_src);
        (fixed_src.i_sar_num, fixed_src.i_sar_den)
    } else if vlc_dar_is_fill_display(vd.dar) {
        let ((n, d), _) = vlc_ureduce(
            (vd.cfg.display.width as u64) * (vd.source.i_visible_height as u64),
            (vd.cfg.display.height as u64) * (vd.source.i_visible_width as u64),
            0,
        );
        (n.max(1), d.max(1))
    } else if vd.dar.num == 0 || vd.dar.den == 0 {
        return Err(VlcError::InvalidArg("Invalid display aspect ratio".to_string()));
    } else {
        let ((n, d), _) = vlc_ureduce(
            (vd.dar.num as u64) * (vd.source.i_visible_height as u64),
            (vd.dar.den as u64) * (vd.source.i_visible_width as u64),
            0,
        );
        (n.max(1), d.max(1))
    };

    vout_set_source_aspect(vd, sar_num, sar_den)
}

fn vout_update_source_crop(vd: &mut vout_display_t) -> VlcResult<()> {
    let (mut left, mut top, mut right, mut bottom) = match vd.crop {
        vout_crop::None => (0, 0, vd.source.i_visible_width, vd.source.i_visible_height),
        vout_crop::Ratio(ratio) => vout_display_crop_ratio(&vd.source, ratio.num, ratio.den),
        vout_crop::Window { x, y, width, height } => (x, y, x.saturating_add(width), y.saturating_add(height)),
        vout_crop::Border { left, right: b_right, top, bottom: b_bottom } => (
            left,
            top,
            vd.source.i_visible_width.saturating_sub(b_right),
            vd.source.i_visible_height.saturating_sub(b_bottom),
        ),
    };

    if right > vd.source.i_visible_width {
        right = vd.source.i_visible_width;
    }
    if bottom > vd.source.i_visible_height {
        bottom = vd.source.i_visible_height;
    }
    if left >= right {
        left = right.saturating_sub(1);
    }
    if top >= bottom {
        top = bottom.saturating_sub(1);
    }

    vd.source.i_x_offset = vd.source.i_x_offset.saturating_add(left);
    vd.source.i_y_offset = vd.source.i_y_offset.saturating_add(top);
    vd.source.i_visible_width = right.saturating_sub(left);
    vd.source.i_visible_height = bottom.saturating_sub(top);

    let source_snapshot = vd.source.clone();
    let mut err = update_source_sar(vd, &source_snapshot);

    let place_changed = place_video_in_display(vd);

    if let Some(ops) = vd.ops.as_mut() {
        if let Err(e) = ops.set_source_crop(&vd.source) {
            err = Err(e);
        }
    }

    if place_changed {
        if let Some(ops) = vd.ops.as_mut() {
            if let Err(e) = ops.video_place_changed(&vd.src_place) {
                err = Err(e);
            }
        }
    }

    err
}

/// Updates display source properties (`vout_UpdateDisplaySourceProperties`).
///
/// Synchronizes the source SAR when the DAR follows the source and reapplies user crop
/// settings whenever the decoder's visible crop rectangle changes.
pub fn vout_UpdateDisplaySourceProperties(vd: &mut vout_display_t, source: &video_format_t) {
    let mut err: VlcResult<()> = Ok(());

    if vlc_dar_is_from_source(vd.dar) {
        err = update_source_sar(vd, source);
    }

    if source.i_x_offset != vd.source.i_x_offset
        || source.i_y_offset != vd.source.i_y_offset
        || source.i_visible_width != vd.source.i_visible_width
        || source.i_visible_height != vd.source.i_visible_height
    {
        vd.source.copy_crop(source);
        if let Err(e) = vout_update_source_crop(vd) {
            err = Err(e);
        }
    }

    if err.is_err() {
        vout_display_reset(vd);
    }
}

/// Converts a picture for display (`vout_ConvertForDisplay`).
pub fn vout_ConvertForDisplay(vd: &mut vout_display_t, picture: picture_t) -> picture_t {
    if !vd.converter_active {
        return picture;
    }
    match vd.ops.as_mut() {
        Some(ops) => ops.convert_picture(picture),
        None => picture,
    }
}

/// Flushes display conversion filters (`vout_FilterFlush`).
pub fn vout_FilterFlush(vd: &mut vout_display_t) {
    if vd.converter_active {
        vd.filter_flush_count += 1;
        if let Some(ops) = vd.ops.as_mut() {
            ops.flush_filters();
        }
    }
}

/// Sets display fitting mode (`vout_SetDisplayFitting`).
pub fn vout_SetDisplayFitting(vd: &mut vout_display_t, fit: vlc_video_fitting) {
    if fit == vd.cfg.display.fitting {
        return;
    }

    vd.cfg.display.fitting = fit;
    let place_changed = place_video_in_display(vd);
    if place_changed {
        if let Some(ops) = vd.ops.as_mut() {
            if ops.video_place_changed(&vd.src_place).is_err() {
                vout_display_reset(vd);
            }
        }
    }
}

/// Sets display zoom ratio (`vout_SetDisplayZoom`).
pub fn vout_SetDisplayZoom(vd: &mut vout_display_t, num: u32, den: u32) {
    let onum = vd.cfg.display.zoom.num;
    let oden = vd.cfg.display.zoom.den;

    vd.cfg.display.zoom = VlcRational::new(num, den);

    if vd.cfg.display.fitting != vlc_video_fitting::VLC_VIDEO_FIT_NONE {
        return;
    }
    if (onum as u64) * (den as u64) == (num as u64) * (oden as u64) {
        return;
    }

    let place_changed = place_video_in_display(vd);
    if place_changed {
        if let Some(ops) = vd.ops.as_mut() {
            if ops.video_place_changed(&vd.src_place).is_err() {
                vout_display_reset(vd);
            }
        }
    }
}

/// Sets display aspect ratio (`vout_SetDisplayAspect`).
pub fn vout_SetDisplayAspect(vd: &mut vout_display_t, dar: VlcRational) {
    vd.dar = dar;
    let source_snapshot = vd.source.clone();
    if update_source_sar(vd, &source_snapshot).is_err() {
        vout_display_reset(vd);
    }
}

/// Sets display crop (`vout_SetDisplayCrop`).
pub fn vout_SetDisplayCrop(vd: &mut vout_display_t, crop: &vout_crop) {
    if !vout_CropEqual(crop, &vd.crop) {
        vd.crop = *crop;
        if vout_update_source_crop(vd).is_err() {
            vout_display_reset(vd);
        }
    }
}

/// Sets display 360/VR viewpoint (`vout_SetDisplayViewpoint`).
pub fn vout_SetDisplayViewpoint(vd: &mut vout_display_t, viewpoint: &vlc_viewpoint_t) {
    let old_vp = vd.cfg.viewpoint;
    vd.cfg.viewpoint = *viewpoint;

    if let Some(ops) = vd.ops.as_mut() {
        if ops.set_viewpoint(&vd.cfg.viewpoint).is_err() {
            vd.cfg.viewpoint = old_vp;
        }
    }
}

/// Updates the target display format and video context (`vout_SetDisplayFormat`).
pub fn vout_SetDisplayFormat(
    vd: &mut vout_display_t,
    fmt: &video_format_t,
    vctx: Option<vlc_video_context>,
) -> VlcResult<()> {
    {
        let ops = vd
            .ops
            .as_mut()
            .ok_or_else(|| VlcError::Generic("display operations unavailable".to_string()))?;
        ops.update_format(fmt, vctx.as_ref())?;
    }

    vd.source = fmt.clone();
    vd.display_fmt = fmt.clone();
    vd.src_vctx = vctx;
    vd.converter_active = false;

    let place_changed = place_video_in_display(vd);
    if place_changed {
        if let Some(ops) = vd.ops.as_mut() {
            ops.video_place_changed(&vd.src_place)?;
        }
    }

    Ok(())
}

/// Sets the display ICC color profile (`vout_SetDisplayIccProfile`).
pub fn vout_SetDisplayIccProfile(vd: &mut vout_display_t, profile: Option<vlc_icc_profile_t>) {
    vd.cfg.icc_profile = profile;
    if let Some(ops) = vd.ops.as_mut() {
        ops.set_icc_profile(vd.cfg.icc_profile.as_ref());
    }
}

/// Sets the display projection mode (`vout_SetDisplayProjection`).
pub fn vout_SetDisplayProjection(
    vd: &mut vout_display_t,
    projection: video_projection_mode_t,
) {
    if vd.cfg.projection == projection && !vd.projection_failed {
        return;
    }

    vd.cfg.projection = projection;
    let ok = match vd.ops.as_mut() {
        Some(ops) => ops.set_projection(projection).is_ok(),
        None => true,
    };
    vd.projection_failed = !ok;
}

/// Sets the stereoscopic 3D output mode (`vout_SetDisplayStereo`).
pub fn vout_SetDisplayStereo(vd: &mut vout_display_t, mode: vlc_stereoscopic_mode_t) {
    if vd.cfg.stereo_mode != mode {
        vd.cfg.stereo_mode = mode;
        if let Some(ops) = vd.ops.as_mut() {
            let _ = ops.set_stereo(mode);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct MockOpsState {
        aspect_calls: u32,
        crop_calls: u32,
        place_calls: u32,
        reset_calls: u32,
        flush_calls: u32,
        fail_viewpoint: bool,
        allow_update_format: bool,
    }

    struct MockOps(Rc<RefCell<MockOpsState>>);

    impl VoutDisplayOps for MockOps {
        fn set_source_crop(&mut self, _source: &video_format_t) -> VlcResult<()> {
            self.0.borrow_mut().crop_calls += 1;
            Ok(())
        }

        fn set_source_aspect(&mut self, _source: &video_format_t) -> VlcResult<()> {
            self.0.borrow_mut().aspect_calls += 1;
            Ok(())
        }

        fn video_place_changed(&mut self, _place: &vout_display_place_t) -> VlcResult<()> {
            self.0.borrow_mut().place_calls += 1;
            Ok(())
        }

        fn reset_pictures(&mut self, _fmt: &mut video_format_t) -> VlcResult<()> {
            self.0.borrow_mut().reset_calls += 1;
            Ok(())
        }

        fn set_viewpoint(&mut self, _vp: &vlc_viewpoint_t) -> VlcResult<()> {
            if self.0.borrow().fail_viewpoint {
                Err(VlcError::Unsupported("viewpoint rejected".to_string()))
            } else {
                Ok(())
            }
        }

        fn update_format(
            &mut self,
            _fmt: &video_format_t,
            _vctx: Option<&vlc_video_context>,
        ) -> VlcResult<()> {
            if self.0.borrow().allow_update_format {
                Ok(())
            } else {
                Err(VlcError::Generic("format update denied".to_string()))
            }
        }

        fn flush_filters(&mut self) {
            self.0.borrow_mut().flush_calls += 1;
        }
    }

    fn make_1080p_source() -> video_format_t {
        video_format_t {
            i_chroma: VlcFourcc::from_bytes(*b"I420"),
            i_width: 1920,
            i_height: 1080,
            i_visible_width: 1920,
            i_visible_height: 1080,
            i_sar_num: 1,
            i_sar_den: 1,
            ..Default::default()
        }
    }

    #[test]
    fn test_vout_fix_format_ar() {
        let mut fmt = video_format_t {
            i_sar_num: 1920,
            i_sar_den: 1080,
            ..Default::default()
        };
        VoutFixFormatAR(&mut fmt);
        assert_eq!((fmt.i_sar_num, fmt.i_sar_den), (16, 9));

        // Zero or invalid denominator/numerator falls back to 1:1.
        let mut invalid = video_format_t {
            i_sar_num: 0,
            i_sar_den: 9,
            ..Default::default()
        };
        VoutFixFormatAR(&mut invalid);
        assert_eq!((invalid.i_sar_num, invalid.i_sar_den), (1, 1));

        let mut zero_den = video_format_t {
            i_sar_num: 4,
            i_sar_den: 0,
            ..Default::default()
        };
        VoutFixFormatAR(&mut zero_den);
        assert_eq!((zero_den.i_sar_num, zero_den.i_sar_den), (1, 1));
    }

    #[test]
    fn test_update_display_source_properties_sar_and_crop() {
        let state = Rc::new(RefCell::new(MockOpsState::default()));
        let cfg = vout_display_cfg_t {
            display: vout_display_placement {
                width: 1920,
                height: 1080,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut vd = vout_display_t::new(
            make_1080p_source(),
            cfg,
            None,
            Some(Box::new(MockOps(Rc::clone(&state)))),
        );

        // Apply a user border crop first, then simulate decoder crop + SAR change.
        vout_SetDisplayCrop(
            &mut vd,
            &vout_crop::Border { left: 10, right: 10, top: 20, bottom: 20 },
        );
        assert_eq!(vd.source.i_x_offset, 10);
        assert_eq!(vd.source.i_visible_width, 1900);
        assert_eq!(vd.source.i_visible_height, 1040);

        let mut new_src = make_1080p_source();
        new_src.i_sar_num = 8;
        new_src.i_sar_den = 6;
        new_src.i_x_offset = 4;
        new_src.i_y_offset = 8;
        new_src.i_visible_width = 1280;
        new_src.i_visible_height = 720;

        vout_UpdateDisplaySourceProperties(&mut vd, &new_src);
        assert_eq!((vd.source.i_sar_num, vd.source.i_sar_den), (4, 3));
        assert_eq!(vd.source.i_x_offset, 14);
        assert_eq!(vd.source.i_y_offset, 28);
        assert_eq!(vd.source.i_visible_width, 1260);
        assert_eq!(vd.source.i_visible_height, 680);
        assert!(state.borrow().aspect_calls >= 1);
        assert!(state.borrow().crop_calls >= 2);
    }

    #[test]
    fn test_display_aspect_zoom_and_fitting_transitions() {
        let cfg = vout_display_cfg_t {
            display: vout_display_placement {
                width: 1280,
                height: 720,
                fitting: vlc_video_fitting::VLC_VIDEO_FIT_NONE,
                zoom: VlcRational::new(1, 1),
                ..Default::default()
            },
            ..Default::default()
        };
        let mut src = make_1080p_source();
        src.i_visible_width = 640;
        src.i_visible_height = 360;
        let mut vd = vout_display_t::new(src, cfg, None, None);
        assert_eq!(vd.src_place, vout_display_place_t { x: 320, y: 180, width: 640, height: 360 });

        vout_SetDisplayZoom(&mut vd, 2, 1);
        assert_eq!(vd.src_place, vout_display_place_t { x: 0, y: 0, width: 1280, height: 720 });

        vout_SetDisplayFitting(&mut vd, vlc_video_fitting::VLC_VIDEO_FIT_SMALLER);
        vout_SetDisplayAspect(&mut vd, VlcRational::new(4, 3));
        // 4:3 inside 1280x720 -> 960x720 centered at x = 160.
        assert_eq!(vd.src_place, vout_display_place_t { x: 160, y: 0, width: 960, height: 720 });
    }

    #[test]
    fn test_display_viewpoint_projection_format_and_flush() {
        let state = Rc::new(RefCell::new(MockOpsState {
            fail_viewpoint: true,
            allow_update_format: true,
            ..Default::default()
        }));
        let cfg = vout_display_cfg_t {
            display: vout_display_placement {
                width: 1920,
                height: 1080,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut vd = vout_display_t::new(
            make_1080p_source(),
            cfg,
            None,
            Some(Box::new(MockOps(Rc::clone(&state)))),
        );

        // Failed viewpoint change restores previous viewpoint.
        let initial_vp = vd.cfg.viewpoint;
        vout_SetDisplayViewpoint(
            &mut vd,
            &vlc_viewpoint_t { yaw: 45.0, pitch: 10.0, roll: 0.0, fov: 80.0 },
        );
        assert_eq!(vd.cfg.viewpoint, initial_vp);

        // Projection & stereo updates.
        vout_SetDisplayProjection(&mut vd, video_projection_mode_t::PROJECTION_MODE_EQUIRECTANGULAR);
        assert_eq!(vd.cfg.projection, video_projection_mode_t::PROJECTION_MODE_EQUIRECTANGULAR);
        assert!(!vd.projection_failed);
        vout_SetDisplayStereo(&mut vd, vlc_stereoscopic_mode_t::VIDEO_STEREO_OUTPUT_SIDE_BY_SIDE);
        assert_eq!(vd.cfg.stereo_mode, vlc_stereoscopic_mode_t::VIDEO_STEREO_OUTPUT_SIDE_BY_SIDE);

        // Simulate active converter, flush, then update_format clearing converter.
        vd.converter_active = true;
        vout_FilterFlush(&mut vd);
        assert_eq!(state.borrow().flush_calls, 1);

        let mut next_fmt = make_1080p_source();
        next_fmt.i_visible_width = 1280;
        next_fmt.i_visible_height = 720;
        assert!(vout_SetDisplayFormat(&mut vd, &next_fmt, None).is_ok());
        assert!(!vd.converter_active);
    }
}
