//! Pure-Rust port of `videolan/vlc` `src/video_output/vout_wrapper.h`.
//!
//! Copyright (C) 2009 Laurent Aimar
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use crate::prelude::*;

/// Use the aspect ratio from the source video format (`VLC_DAR_FROM_SOURCE`).
pub const VLC_DAR_FROM_SOURCE: VlcRational = VlcRational::new(0, 0);

/// Use the whole display area to show the video (`VLC_DAR_FILL_DISPLAY`).
pub const VLC_DAR_FILL_DISPLAY: VlcRational = VlcRational::new(1, 0);

/// Default field of view in degrees (`FIELD_OF_VIEW_DEGREES_DEFAULT`).
pub const FIELD_OF_VIEW_DEGREES_DEFAULT: f32 = 80.0;

/// Minimum field of view in degrees (`FIELD_OF_VIEW_DEGREES_MIN`).
pub const FIELD_OF_VIEW_DEGREES_MIN: f32 = 20.0;

/// Maximum field of view in degrees (`FIELD_OF_VIEW_DEGREES_MAX`).
pub const FIELD_OF_VIEW_DEGREES_MAX: f32 = 150.0;

/// Video horizontal/vertical center alignment (`VLC_VIDEO_ALIGN_CENTER`).
pub const VLC_VIDEO_ALIGN_CENTER: u8 = 0;

/// Video horizontal left alignment (`VLC_VIDEO_ALIGN_LEFT`).
pub const VLC_VIDEO_ALIGN_LEFT: u8 = 1;

/// Video horizontal right alignment (`VLC_VIDEO_ALIGN_RIGHT`).
pub const VLC_VIDEO_ALIGN_RIGHT: u8 = 2;

/// Video vertical top alignment (`VLC_VIDEO_ALIGN_TOP`).
pub const VLC_VIDEO_ALIGN_TOP: u8 = 1;

/// Video vertical bottom alignment (`VLC_VIDEO_ALIGN_BOTTOM`).
pub const VLC_VIDEO_ALIGN_BOTTOM: u8 = 2;

/// Returns `true` if `r` equals [`VLC_DAR_FROM_SOURCE`] (`VLC_DAR_IS_FROM_SOURCE`).
#[inline]
pub const fn vlc_dar_is_from_source(r: VlcRational) -> bool {
    r.num == VLC_DAR_FROM_SOURCE.num && r.den == VLC_DAR_FROM_SOURCE.den
}

/// Returns `true` if `r` equals [`VLC_DAR_FILL_DISPLAY`] (`VLC_DAR_IS_FILL_DISPLAY`).
#[inline]
pub const fn vlc_dar_is_fill_display(r: VlcRational) -> bool {
    r.num == VLC_DAR_FILL_DISPLAY.num && r.den == VLC_DAR_FILL_DISPLAY.den
}

/// Video automatic scale fitting (`enum vlc_video_fitting`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVideoFitting {
    /// No automatic scaling (use explicit zoom ratio).
    #[default]
    None = 0,
    /// Fit inside / to smallest dimension.
    Smaller = 1,
    /// Fit outside / to largest dimension.
    Larger = 2,
    /// Fit to width.
    Width = 3,
    /// Fit to height.
    Height = 4,
}

/// Crop mode selector (`enum vout_crop_mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VoutCropMode {
    #[default]
    None = 0,
    Ratio = 1,
    Window = 2,
    Border = 3,
}

/// Rectangular crop window (`struct vout_crop::window`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VoutCropWindow {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// Border-inset crop specification (`struct vout_crop::border`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VoutCropBorder {
    pub left: u32,
    pub right: u32,
    pub top: u32,
    pub bottom: u32,
}

/// Crop specification (`struct vout_crop`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VoutCrop {
    #[default]
    None,
    Ratio(VlcRational),
    Window(VoutCropWindow),
    Border(VoutCropBorder),
}

impl VoutCrop {
    /// Returns the corresponding [`VoutCropMode`].
    pub const fn mode(&self) -> VoutCropMode {
        match self {
            Self::None => VoutCropMode::None,
            Self::Ratio(_) => VoutCropMode::Ratio,
            Self::Window(_) => VoutCropMode::Window,
            Self::Border(_) => VoutCropMode::Border,
        }
    }

    /// Semantic crop equality (`vout_CropEqual`), comparing ratio crops by
    /// cross-multiplication.
    pub fn equals(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::None, Self::None) => true,
            (Self::Ratio(a), Self::Ratio(b)) => {
                (a.num as u64) * (b.den as u64) == (b.num as u64) * (a.den as u64)
            }
            (Self::Window(a), Self::Window(b)) => a == b,
            (Self::Border(a), Self::Border(b)) => a == b,
            _ => false,
        }
    }
}

/// Viewpoint orientation and field of view (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcViewpoint {
    /// Yaw in degrees.
    pub yaw: f32,
    /// Pitch in degrees.
    pub pitch: f32,
    /// Roll in degrees.
    pub roll: f32,
    /// Field of view in degrees.
    pub fov: f32,
}

impl Default for VlcViewpoint {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcViewpoint {
    /// Initializes a viewpoint to the default pose (`vlc_viewpoint_init`).
    pub const fn new() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: FIELD_OF_VIEW_DEGREES_DEFAULT,
        }
    }

    /// Wraps Euler angles into `(-360, 360)` and clamps `fov` (`vlc_viewpoint_clip`).
    pub fn clip(&mut self) {
        self.yaw %= 360.0;
        self.pitch %= 360.0;
        self.roll %= 360.0;
        self.fov = self
            .fov
            .clamp(FIELD_OF_VIEW_DEGREES_MIN, FIELD_OF_VIEW_DEGREES_MAX);
    }
}

/// Video projection mode (`video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoProjectionMode {
    #[default]
    Rectangular = 0,
    Equirectangular = 1,
    CubemapLayoutStandard = 0x100,
}

/// Stereoscopic display mode (`vlc_stereoscopic_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcStereoscopicMode {
    #[default]
    Auto = 0,
    Stereo = 1,
    LeftOnly = 2,
    RightOnly = 3,
    SideBySide = 4,
}

/// Picture orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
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

impl VideoOrientation {
    /// Returns `true` when width and height are swapped (`ORIENT_IS_SWAP`).
    pub const fn is_swap(self) -> bool {
        matches!(
            self,
            Self::LeftTop | Self::LeftBottom | Self::RightTop | Self::RightBottom
        )
    }
}

/// ICC color profile payload (`vlc_icc_profile_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcIccProfile {
    pub data: Vec<u8>,
}

/// Hardware/decoder video context handle (`vlc_video_context`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcVideoContext {
    pub id: u64,
    pub device_type: String,
}

/// Video format description (`video_format_t`).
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
    pub orientation: VideoOrientation,
    pub projection_mode: VideoProjectionMode,
    pub pose: VlcViewpoint,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self::new(VlcFourcc::default(), 0, 0)
    }
}

impl VideoFormat {
    /// Initializes a `VideoFormat` with a chroma and pixel dimensions (`video_format_Init`).
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            x_offset: 0,
            y_offset: 0,
            visible_width: width,
            visible_height: height,
            sar_num: 1,
            sar_den: 1,
            orientation: VideoOrientation::TopLeft,
            projection_mode: VideoProjectionMode::Rectangular,
            pose: VlcViewpoint::new(),
        }
    }

    /// Copies crop region fields from `source` (`video_format_CopyCrop`).
    pub fn copy_crop_from(&mut self, source: &Self) {
        self.x_offset = source.x_offset;
        self.y_offset = source.y_offset;
        self.visible_width = source.visible_width;
        self.visible_height = source.visible_height;
    }

    /// Checks whether all non-SAR fields match (`vout_display` converter check).
    pub fn matches_without_sar(&self, other: &Self) -> bool {
        self.chroma == other.chroma
            && self.width == other.width
            && self.height == other.height
            && self.x_offset == other.x_offset
            && self.y_offset == other.y_offset
            && self.visible_width == other.visible_width
            && self.visible_height == other.visible_height
            && self.orientation == other.orientation
            && self.projection_mode == other.projection_mode
            && self.pose == other.pose
    }
}

/// Decoded video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub frame: VlcFrame,
}

impl Picture {
    pub fn new(format: VideoFormat, frame: VlcFrame) -> Self {
        Self { format, frame }
    }
}

/// Video alignment within the display (`vlc_video_align_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcVideoAlign {
    pub horizontal: u8,
    pub vertical: u8,
}

/// Computed picture placement rectangle (`vout_display_place_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Display placement and zoom configuration (`struct vout_display_placement`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VoutDisplayPlacement {
    pub width: u32,
    pub height: u32,
    pub sar: VlcRational,
    pub align: VlcVideoAlign,
    pub fitting: VlcVideoFitting,
    pub zoom: VlcRational,
}

impl Default for VoutDisplayPlacement {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            sar: VlcRational::new(1, 1),
            align: VlcVideoAlign::default(),
            fitting: VlcVideoFitting::Smaller,
            zoom: VlcRational::new(1, 1),
        }
    }
}

/// User configuration for a video output display (`vout_display_cfg_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VoutDisplayCfg {
    pub display: VoutDisplayPlacement,
    pub icc_profile: Option<VlcIccProfile>,
    pub projection: VideoProjectionMode,
    pub viewpoint: VlcViewpoint,
    pub stereo_mode: VlcStereoscopicMode,
}

impl Default for VoutDisplayCfg {
    fn default() -> Self {
        Self {
            display: VoutDisplayPlacement::default(),
            icc_profile: None,
            projection: VideoProjectionMode::Rectangular,
            viewpoint: VlcViewpoint::new(),
            stereo_mode: VlcStereoscopicMode::Auto,
        }
    }
}

/// Display module operations table (`struct vlc_display_operations`).
pub trait VoutDisplayOps {
    fn video_place_changed(&mut self, _place: &VoutDisplayPlace) -> VlcResult<()> {
        Ok(())
    }

    fn set_source_crop(&mut self, _source: &VideoFormat) -> VlcResult<()> {
        Ok(())
    }

    fn set_source_aspect(&mut self, _source: &VideoFormat) -> VlcResult<()> {
        Ok(())
    }

    fn set_viewpoint(&mut self, _viewpoint: &VlcViewpoint) -> VlcResult<()> {
        Ok(())
    }

    fn update_format(
        &mut self,
        _fmt: &VideoFormat,
        _vctx: Option<&VlcVideoContext>,
    ) -> VlcResult<()> {
        Err(VlcError::Generic("update_format not implemented".to_owned()))
    }

    fn set_icc_profile(&mut self, _profile: Option<&VlcIccProfile>) {}

    fn change_source_projection(&mut self, _projection: VideoProjectionMode) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "change_source_projection not supported".to_owned(),
        ))
    }

    fn set_stereo(&mut self, _mode: VlcStereoscopicMode) -> VlcResult<()> {
        Err(VlcError::Unsupported("set_stereo not supported".to_owned()))
    }

    fn reset_pictures(&mut self, _fmt: &mut VideoFormat) -> VlcResult<()> {
        Ok(())
    }
}

/// Default no-op display operations implementation.
#[derive(Debug, Default, Copy, Clone)]
pub struct NoopVoutDisplayOps;

impl VoutDisplayOps for NoopVoutDisplayOps {}

/// Active converter filter state between source and display formats.
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayConverter {
    pub src_format: VideoFormat,
    pub dst_format: VideoFormat,
    pub converted_frames: u64,
    pub flush_count: u64,
}

impl DisplayConverter {
    pub fn new(src_format: VideoFormat, dst_format: VideoFormat) -> Self {
        Self {
            src_format,
            dst_format,
            converted_frames: 0,
            flush_count: 0,
        }
    }

    /// Converts a picture to `dst_format` when chroma or geometry differs.
    pub fn convert(&mut self, mut picture: Picture) -> Picture {
        self.converted_frames = self.converted_frames.saturating_add(1);
        picture.format = self.dst_format.clone();
        picture
    }

    /// Flushes buffered converter filter state.
    pub fn flush(&mut self) {
        self.flush_count = self.flush_count.saturating_add(1);
    }
}

/// Video output display wrapper handle (`vout_display_t`).
pub struct VoutDisplay {
    pub source: VideoFormat,
    uncropped_source: VideoFormat,
    pub display_fmt: VideoFormat,
    pub cfg: VoutDisplayCfg,
    pub dar: VlcRational,
    pub crop: VoutCrop,
    pub place: VoutDisplayPlace,
    pub src_vctx: Option<VlcVideoContext>,
    pub converter: Option<DisplayConverter>,
    pub projection_failed: bool,
    pub reset_count: u64,
    ops: Box<dyn VoutDisplayOps>,
}

impl VoutDisplay {
    /// Creates a new `VoutDisplay` wrapper with the given source format, config, and ops.
    pub fn new(
        source: VideoFormat,
        display_fmt: VideoFormat,
        cfg: VoutDisplayCfg,
        ops: Box<dyn VoutDisplayOps>,
    ) -> Self {
        let converter = if !source.matches_without_sar(&display_fmt) {
            Some(DisplayConverter::new(source.clone(), display_fmt.clone()))
        } else {
            None
        };
        let uncropped_source = source.clone();
        let mut vd = Self {
            source,
            uncropped_source,
            display_fmt,
            cfg,
            dar: VLC_DAR_FROM_SOURCE,
            crop: VoutCrop::None,
            place: VoutDisplayPlace::default(),
            src_vctx: None,
            converter,
            projection_failed: false,
            reset_count: 0,
            ops,
        };
        vd.place_video_in_display();
        vd
    }

    /// Accesses the underlying display operations object.
    pub fn ops(&self) -> &dyn VoutDisplayOps {
        &*self.ops
    }

    /// Mutably accesses the underlying display operations object.
    pub fn ops_mut(&mut self) -> &mut dyn VoutDisplayOps {
        &mut *self.ops
    }

    fn reset(&mut self) {
        self.converter = None;
        self.reset_count = self.reset_count.saturating_add(1);
        if self.ops.reset_pictures(&mut self.display_fmt).is_ok()
            && !self.source.matches_without_sar(&self.display_fmt)
        {
            self.converter = Some(DisplayConverter::new(
                self.source.clone(),
                self.display_fmt.clone(),
            ));
        }
    }

    fn place_video_in_display(&mut self) -> bool {
        let new_place = compute_place_picture(&self.source, &self.cfg.display);
        if new_place != self.place {
            self.place = new_place;
            true
        } else {
            false
        }
    }

    fn update_source_aspect(
        &mut self,
        sar_num: u32,
        sar_den: u32,
        allow_recrop: bool,
    ) -> VlcResult<()> {
        if sar_num == 0 || sar_den == 0 {
            return Err(VlcError::InvalidArg("SAR must be non-zero".to_owned()));
        }
        if (self.source.sar_num as u64) * (sar_den as u64)
            == (self.source.sar_den as u64) * (sar_num as u64)
        {
            return Ok(());
        }

        self.source.sar_num = sar_num;
        self.source.sar_den = sar_den;

        let place_changed = self.place_video_in_display();
        let mut first_err: Option<VlcError> = None;

        if let Err(err) = self.ops.set_source_aspect(&self.source) {
            first_err = Some(err);
        }

        if allow_recrop && self.crop.mode() == VoutCropMode::Ratio {
            if let Err(err) = self.update_source_crop() {
                if first_err.is_none() {
                    first_err = Some(err);
                }
            }
        }

        if place_changed {
            if let Err(err) = self.ops.video_place_changed(&self.place) {
                if first_err.is_none() {
                    first_err = Some(err);
                }
            }
        }

        match first_err {
            Some(err) => Err(err),
            None => Ok(()),
        }
    }

    fn update_source_sar(
        &mut self,
        source: &VideoFormat,
        allow_recrop: bool,
    ) -> VlcResult<()> {
        let (sar_num, sar_den) = if vlc_dar_is_from_source(self.dar) {
            let mut fixed = source.clone();
            vout_fix_format_ar(&mut fixed);
            (fixed.sar_num, fixed.sar_den)
        } else if vlc_dar_is_fill_display(self.dar) {
            let num = (self.cfg.display.width as u64)
                .saturating_mul(self.source.visible_height as u64);
            let den = (self.cfg.display.height as u64)
                .saturating_mul(self.source.visible_width as u64);
            if num == 0 || den == 0 {
                (1, 1)
            } else {
                vlc_ureduce(num, den, 0)
            }
        } else if self.dar.num == 0 || self.dar.den == 0 {
            return Err(VlcError::InvalidArg("invalid display aspect ratio".to_owned()));
        } else {
            let num = (self.dar.num as u64).saturating_mul(self.source.visible_height as u64);
            let den = (self.dar.den as u64).saturating_mul(self.source.visible_width as u64);
            if num == 0 || den == 0 {
                (1, 1)
            } else {
                vlc_ureduce(num, den, 0)
            }
        };

        self.update_source_aspect(sar_num, sar_den, allow_recrop)
    }

    fn update_source_crop(&mut self) -> VlcResult<()> {
        self.source.copy_crop_from(&self.uncropped_source);
        let vis_w = self.source.visible_width;
        let vis_h = self.source.visible_height;
        if vis_w == 0 || vis_h == 0 {
            return Err(VlcError::InvalidArg(
                "visible dimensions must be non-zero for crop".to_owned(),
            ));
        }

        let (mut left, mut top, mut right, mut bottom) = match self.crop {
            VoutCrop::None => (0, 0, vis_w, vis_h),
            VoutCrop::Ratio(ratio) => compute_crop_ratio(&self.source, ratio.num, ratio.den),
            VoutCrop::Window(win) => (
                win.x,
                win.y,
                win.x.saturating_add(win.width),
                win.y.saturating_add(win.height),
            ),
            VoutCrop::Border(border) => (
                border.left,
                border.top,
                vis_w.saturating_sub(border.right),
                vis_h.saturating_sub(border.bottom),
            ),
        };

        if right > vis_w {
            right = vis_w;
        }
        if bottom > vis_h {
            bottom = vis_h;
        }
        if right == 0 {
            right = 1;
        }
        if bottom == 0 {
            bottom = 1;
        }
        if left >= right {
            left = right - 1;
        }
        if top >= bottom {
            top = bottom - 1;
        }

        self.source.x_offset = self.source.x_offset.saturating_add(left);
        self.source.y_offset = self.source.y_offset.saturating_add(top);
        self.source.visible_width = right - left;
        self.source.visible_height = bottom - top;

        let src_snapshot = self.uncropped_source.clone();
        let mut first_err = self.update_source_sar(&src_snapshot, false).err();

        let place_changed = self.place_video_in_display();
        if let Err(err) = self.ops.set_source_crop(&self.source) {
            if first_err.is_none() {
                first_err = Some(err);
            }
        }
        if place_changed {
            if let Err(err) = self.ops.video_place_changed(&self.place) {
                if first_err.is_none() {
                    first_err = Some(err);
                }
            }
        }

        match first_err {
            Some(err) => Err(err),
            None => Ok(()),
        }
    }
}

/// Reduces `num / den` using Euclid's GCD algorithm, optionally bounding both
/// terms to `max` (`vlc_ureduce`).
pub fn vlc_ureduce(num: u64, den: u64, max: u64) -> (u32, u32) {
    if num == 0 && den == 0 {
        return (0, 0);
    }
    if den == 0 {
        return (1, 0);
    }
    if num == 0 {
        return (0, 1);
    }

    let mut a = num;
    let mut b = den;
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }

    let mut r_num = num / a;
    let mut r_den = den / a;

    let limit = if max == 0 { u32::MAX as u64 } else { max };
    if r_num > limit || r_den > limit {
        // Continued-fraction approximation bounded by `limit`.
        let mut p0: u64 = 0;
        let mut q0: u64 = 1;
        let mut p1: u64 = 1;
        let mut q1: u64 = 0;
        let mut x = num;
        let mut y = den;
        while y != 0 {
            let k = x / y;
            let p2 = p0.saturating_add(k.saturating_mul(p1));
            let q2 = q0.saturating_add(k.saturating_mul(q1));
            if p2 > limit || q2 > limit {
                break;
            }
            p0 = p1;
            q0 = q1;
            p1 = p2;
            q1 = q2;
            let rem = x % y;
            x = y;
            y = rem;
        }
        if p1 != 0 && q1 != 0 {
            r_num = p1;
            r_den = q1;
        } else {
            r_num = r_num.min(limit);
            r_den = r_den.min(limit).max(1);
        }
    }

    (r_num as u32, r_den as u32)
}

/// Normalizes a format's SAR (`VoutFixFormatAR`).
pub fn vout_fix_format_ar(fmt: &mut VideoFormat) {
    let (num, den) = vlc_ureduce(fmt.sar_num as u64, fmt.sar_den as u64, 50_000);
    if num == 0 || den == 0 {
        fmt.sar_num = 1;
        fmt.sar_den = 1;
    } else {
        fmt.sar_num = num;
        fmt.sar_den = den;
    }
}

fn compute_crop_ratio(source: &VideoFormat, num: u32, den: u32) -> (u32, u32, u32, u32) {
    if num == 0 || den == 0 || source.sar_num == 0 || source.sar_den == 0 {
        return (0, 0, source.visible_width, source.visible_height);
    }

    let scaled_width = ((source.visible_height as u64)
        .saturating_mul(num as u64)
        .saturating_mul(source.sar_den as u64)
        / (den as u64)
        / (source.sar_num as u64)) as u32;
    let scaled_height = ((source.visible_width as u64)
        .saturating_mul(den as u64)
        .saturating_mul(source.sar_num as u64)
        / (num as u64)
        / (source.sar_den as u64)) as u32;

    if source.visible_width > scaled_width {
        let left = (source.visible_width - scaled_width) / 2;
        (left, 0, left + scaled_width, source.visible_height)
    } else if source.visible_height > scaled_height {
        let top = (source.visible_height - scaled_height) / 2;
        (0, top, source.visible_width, top + scaled_height)
    } else {
        (0, 0, source.visible_width, source.visible_height)
    }
}

fn get_default_display_size(source: &VideoFormat, dp: &VoutDisplayPlacement) -> (u32, u32) {
    let sar_num = source.sar_num.max(1) as u64;
    let sar_den = source.sar_den.max(1) as u64;
    let dp_sar_num = dp.sar.num.max(1) as u64;
    let dp_sar_den = dp.sar.den.max(1) as u64;
    let zoom_num = dp.zoom.num.max(1) as u64;
    let zoom_den = dp.zoom.den.max(1) as u64;

    let (mut width, mut height) = if sar_num >= sar_den {
        let w = (source.visible_width as u64) * sar_num * dp_sar_den / sar_den / dp_sar_num;
        (w as u32, source.visible_height)
    } else {
        let h = (source.visible_height as u64) * sar_den * dp_sar_num / sar_num / dp_sar_den;
        (source.visible_width, h as u32)
    };

    width = ((width as u64) * zoom_num / zoom_den) as u32;
    height = ((height as u64) * zoom_num / zoom_den) as u32;

    if source.orientation.is_swap() {
        (height, width)
    } else {
        (width, height)
    }
}

/// Computes the picture placement inside the display (`vout_display_PlacePicture`).
pub fn compute_place_picture(
    source: &VideoFormat,
    dp: &VoutDisplayPlacement,
) -> VoutDisplayPlace {
    if dp.width == 0 || dp.height == 0 {
        return VoutDisplayPlace::default();
    }

    let (vis_w, vis_h, sar_num, sar_den) = if source.orientation.is_swap() {
        (
            source.visible_height,
            source.visible_width,
            source.sar_den,
            source.sar_num,
        )
    } else {
        (
            source.visible_width,
            source.visible_height,
            source.sar_num,
            source.sar_den,
        )
    };

    let (display_width, display_height) = if dp.fitting != VlcVideoFitting::None {
        (dp.width, dp.height)
    } else {
        get_default_display_size(source, dp)
    };

    let (place_w, place_h) = if source.projection_mode == VideoProjectionMode::Rectangular
        && vis_w > 0
        && vis_h > 0
        && sar_num > 0
        && sar_den > 0
        && dp.sar.num > 0
        && dp.sar.den > 0
    {
        let denom_w = (vis_w as i64) * (sar_num as i64) * (dp.sar.den as i64);
        let denom_h = (vis_h as i64) * (sar_den as i64) * (dp.sar.num as i64);
        let scaled_height =
            ((vis_h as i64) * (sar_den as i64) * (dp.sar.num as i64) * (display_width as i64))
                / denom_w.max(1);
        let scaled_width =
            ((vis_w as i64) * (sar_num as i64) * (dp.sar.den as i64) * (display_height as i64))
                / denom_h.max(1);

        let fit_height = match dp.fitting {
            VlcVideoFitting::None | VlcVideoFitting::Smaller => scaled_width <= dp.width as i64,
            VlcVideoFitting::Larger => scaled_width >= dp.width as i64,
            VlcVideoFitting::Width => false,
            VlcVideoFitting::Height => true,
        };

        if fit_height {
            (scaled_width.max(0) as u32, display_height)
        } else {
            (display_width, scaled_height.max(0) as u32)
        }
    } else {
        (display_width, display_height)
    };

    let x = match dp.align.horizontal {
        VLC_VIDEO_ALIGN_LEFT => 0,
        VLC_VIDEO_ALIGN_RIGHT => dp.width as i32 - place_w as i32,
        _ => (dp.width as i32 - place_w as i32) / 2,
    };

    let y = match dp.align.vertical {
        VLC_VIDEO_ALIGN_TOP => 0,
        VLC_VIDEO_ALIGN_BOTTOM => dp.height as i32 - place_h as i32,
        _ => (dp.height as i32 - place_h as i32) / 2,
    };

    VoutDisplayPlace {
        x,
        y,
        width: place_w,
        height: place_h,
    }
}

/// Converts a picture through the display converter if one is active
/// (`vout_ConvertForDisplay`).
pub fn vout_convert_for_display(vd: &mut VoutDisplay, picture: Picture) -> Picture {
    match vd.converter.as_mut() {
        Some(conv) => conv.convert(picture),
        None => picture,
    }
}

/// Flushes the display converter filter chain if active (`vout_FilterFlush`).
pub fn vout_filter_flush(vd: &mut VoutDisplay) {
    if let Some(conv) = vd.converter.as_mut() {
        conv.flush();
    }
}

/// Updates the display fitting mode (`vout_SetDisplayFitting`).
pub fn vout_set_display_fitting(vd: &mut VoutDisplay, fit: VlcVideoFitting) {
    if fit == vd.cfg.display.fitting {
        return;
    }

    vd.cfg.display.fitting = fit;

    let place_changed = vd.place_video_in_display();
    if place_changed && vd.ops.video_place_changed(&vd.place).is_err() {
        vd.reset();
    }
}

/// Updates the display zoom factor (`vout_SetDisplayZoom`).
pub fn vout_set_display_zoom(vd: &mut VoutDisplay, num: u32, den: u32) {
    let onum = vd.cfg.display.zoom.num;
    let oden = vd.cfg.display.zoom.den;

    vd.cfg.display.zoom.num = num;
    vd.cfg.display.zoom.den = den;

    if vd.cfg.display.fitting != VlcVideoFitting::None {
        return;
    }
    if (onum as u64) * (den as u64) == (num as u64) * (oden as u64) {
        return;
    }

    let place_changed = vd.place_video_in_display();
    if place_changed && vd.ops.video_place_changed(&vd.place).is_err() {
        vd.reset();
    }
}

/// Updates the display aspect ratio (`vout_SetDisplayAspect`).
pub fn vout_set_display_aspect(vd: &mut VoutDisplay, dar: VlcRational) {
    vd.dar = dar;
    let source = vd.uncropped_source.clone();
    if vd.update_source_sar(&source, true).is_err() {
        vd.reset();
    }
}

/// Updates the display crop (`vout_SetDisplayCrop`).
pub fn vout_set_display_crop(vd: &mut VoutDisplay, crop: &VoutCrop) {
    if !crop.equals(&vd.crop) {
        vd.crop = *crop;
        if vd.update_source_crop().is_err() {
            vd.reset();
        }
    }
}

/// Updates the display 360/VR viewpoint (`vout_SetDisplayViewpoint`).
pub fn vout_set_display_viewpoint(vd: &mut VoutDisplay, viewpoint: &VlcViewpoint) {
    let old_vp = vd.cfg.viewpoint;
    vd.cfg.viewpoint = *viewpoint;

    if vd.ops.set_viewpoint(&vd.cfg.viewpoint).is_err() {
        vd.cfg.viewpoint = old_vp;
    }
}

/// Updates the display input video format and context (`vout_SetDisplayFormat`).
pub fn vout_set_display_format(
    vd: &mut VoutDisplay,
    fmt: &VideoFormat,
    vctx: Option<VlcVideoContext>,
) -> VlcResult<()> {
    vd.ops.update_format(fmt, vctx.as_ref())?;

    vd.uncropped_source = fmt.clone();
    vd.source = fmt.clone();
    vd.src_vctx = vctx;

    // On update_format success, the display accepts the target format directly.
    vd.converter = None;

    let place_changed = vd.place_video_in_display();
    if place_changed {
        vd.ops.video_place_changed(&vd.place)?;
    }

    Ok(())
}

/// Updates the active ICC profile on the display (`vout_SetDisplayIccProfile`).
pub fn vout_set_display_icc_profile(vd: &mut VoutDisplay, profile: Option<&VlcIccProfile>) {
    vd.cfg.icc_profile = profile.cloned();
    vd.ops.set_icc_profile(vd.cfg.icc_profile.as_ref());
}

/// Updates the display projection mode (`vout_SetDisplayProjection`).
pub fn vout_set_display_projection(vd: &mut VoutDisplay, projection: VideoProjectionMode) {
    if vd.cfg.projection == projection && !vd.projection_failed {
        return;
    }

    vd.cfg.projection = projection;
    vd.projection_failed = vd.ops.change_source_projection(projection).is_err();
}

/// Updates the stereoscopic 3D output mode (`vout_SetDisplayStereo`).
pub fn vout_set_display_stereo(vd: &mut VoutDisplay, mode: VlcStereoscopicMode) {
    if vd.cfg.stereo_mode != mode {
        vd.cfg.stereo_mode = mode;
        let _ = vd.ops.set_stereo(mode);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct MockState {
        place_changes: Vec<VoutDisplayPlace>,
        crop_updates: u32,
        aspect_updates: u32,
        viewpoint_fail: bool,
        allow_format_update: bool,
        allow_projection: bool,
        stereo_calls: Vec<VlcStereoscopicMode>,
        icc_updates: usize,
    }

    struct MockOps {
        state: Rc<RefCell<MockState>>,
    }

    impl MockOps {
        fn new(state: Rc<RefCell<MockState>>) -> Self {
            Self { state }
        }
    }

    impl VoutDisplayOps for MockOps {
        fn video_place_changed(&mut self, place: &VoutDisplayPlace) -> VlcResult<()> {
            self.state.borrow_mut().place_changes.push(*place);
            Ok(())
        }

        fn set_source_crop(&mut self, _source: &VideoFormat) -> VlcResult<()> {
            self.state.borrow_mut().crop_updates += 1;
            Ok(())
        }

        fn set_source_aspect(&mut self, _source: &VideoFormat) -> VlcResult<()> {
            self.state.borrow_mut().aspect_updates += 1;
            Ok(())
        }

        fn set_viewpoint(&mut self, _viewpoint: &VlcViewpoint) -> VlcResult<()> {
            if self.state.borrow().viewpoint_fail {
                Err(VlcError::Generic("viewpoint rejected".to_owned()))
            } else {
                Ok(())
            }
        }

        fn update_format(
            &mut self,
            _fmt: &VideoFormat,
            _vctx: Option<&VlcVideoContext>,
        ) -> VlcResult<()> {
            if self.state.borrow().allow_format_update {
                Ok(())
            } else {
                Err(VlcError::Unsupported("format rejected".to_owned()))
            }
        }

        fn set_icc_profile(&mut self, profile: Option<&VlcIccProfile>) {
            if profile.is_some() {
                self.state.borrow_mut().icc_updates += 1;
            }
        }

        fn change_source_projection(
            &mut self,
            _projection: VideoProjectionMode,
        ) -> VlcResult<()> {
            if self.state.borrow().allow_projection {
                Ok(())
            } else {
                Err(VlcError::Unsupported("no 360 support".to_owned()))
            }
        }

        fn set_stereo(&mut self, mode: VlcStereoscopicMode) -> VlcResult<()> {
            self.state.borrow_mut().stereo_calls.push(mode);
            Ok(())
        }
    }

    fn make_display(state: Rc<RefCell<MockState>>) -> VoutDisplay {
        let src = VideoFormat::new(VlcFourcc::from_bytes(*b"I420"), 1920, 1080);
        let dst = VideoFormat::new(VlcFourcc::from_bytes(*b"RV32"), 1920, 1080);
        let mut cfg = VoutDisplayCfg::default();
        cfg.display.width = 1280;
        cfg.display.height = 720;
        VoutDisplay::new(src, dst, cfg, Box::new(MockOps::new(state)))
    }

    #[test]
    fn convert_and_flush_drop_converter_on_format_update() {
        let state = Rc::new(RefCell::new(MockState {
            allow_format_update: true,
            ..MockState::default()
        }));
        let mut vd = make_display(Rc::clone(&state));

        assert!(vd.converter.is_some());
        let pic = Picture::new(vd.source.clone(), VlcFrame::new(vec![1, 2, 3, 4]));
        let converted = vout_convert_for_display(&mut vd, pic);
        assert_eq!(converted.format.chroma, VlcFourcc::from_bytes(*b"RV32"));
        assert_eq!(vd.converter.as_ref().unwrap().converted_frames, 1);

        vout_filter_flush(&mut vd);
        assert_eq!(vd.converter.as_ref().unwrap().flush_count, 1);

        let new_fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"NV12"), 1920, 1080);
        let ctx = Some(VlcVideoContext {
            id: 42,
            device_type: "vaapi".to_owned(),
        });
        vout_set_display_format(&mut vd, &new_fmt, ctx.clone()).unwrap();
        assert!(vd.converter.is_none());
        assert_eq!(vd.source, new_fmt);
        assert_eq!(vd.src_vctx, ctx);

        // Pass-through when no converter is needed.
        let pic2 = Picture::new(new_fmt.clone(), VlcFrame::new(vec![9]));
        let passthrough = vout_convert_for_display(&mut vd, pic2.clone());
        assert_eq!(passthrough, pic2);
    }

    #[test]
    fn crop_and_aspect_update_visible_region_and_sar() {
        let state = Rc::new(RefCell::new(MockState::default()));
        let mut vd = make_display(Rc::clone(&state));

        let crop = VoutCrop::Border(VoutCropBorder {
            left: 100,
            right: 100,
            top: 40,
            bottom: 40,
        });
        vout_set_display_crop(&mut vd, &crop);
        assert_eq!(vd.source.x_offset, 100);
        assert_eq!(vd.source.y_offset, 40);
        assert_eq!(vd.source.visible_width, 1720);
        assert_eq!(vd.source.visible_height, 1000);
        assert_eq!(state.borrow().crop_updates, 1);

        vout_set_display_aspect(&mut vd, VlcRational::new(4, 3));
        // SAR = DAR * visible_height / visible_width = (4 * 1000) / (3 * 1720) = 100 / 129
        assert_eq!(vd.source.sar_num, 100);
        assert_eq!(vd.source.sar_den, 129);
        assert_eq!(state.borrow().aspect_updates, 1);
        assert!(!state.borrow().place_changes.is_empty());
    }

    #[test]
    fn viewpoint_rollback_and_projection_retry() {
        let state = Rc::new(RefCell::new(MockState {
            viewpoint_fail: true,
            allow_projection: false,
            ..MockState::default()
        }));
        let mut vd = make_display(Rc::clone(&state));

        let initial_vp = vd.cfg.viewpoint;
        let new_vp = VlcViewpoint {
            yaw: 45.0,
            pitch: -10.0,
            roll: 0.0,
            fov: 90.0,
        };
        vout_set_display_viewpoint(&mut vd, &new_vp);
        assert_eq!(vd.cfg.viewpoint, initial_vp);

        vout_set_display_projection(&mut vd, VideoProjectionMode::Equirectangular);
        assert_eq!(vd.cfg.projection, VideoProjectionMode::Equirectangular);
        assert!(vd.projection_failed);

        let icc = VlcIccProfile {
            data: vec![0x00, 0x01, 0x02],
        };
        vout_set_display_icc_profile(&mut vd, Some(&icc));
        assert_eq!(vd.cfg.icc_profile.as_ref(), Some(&icc));
        assert_eq!(state.borrow().icc_updates, 1);

        vout_set_display_stereo(&mut vd, VlcStereoscopicMode::SideBySide);
        vout_set_display_stereo(&mut vd, VlcStereoscopicMode::SideBySide);
        assert_eq!(vd.cfg.stereo_mode, VlcStereoscopicMode::SideBySide);
        assert_eq!(state.borrow().stereo_calls, vec![VlcStereoscopicMode::SideBySide]);
    }

    #[test]
    fn fitting_and_zoom_respect_fitting_mode() {
        let state = Rc::new(RefCell::new(MockState::default()));
        let mut vd = make_display(Rc::clone(&state));

        // Zoom has no effect while fitting != None.
        vout_set_display_zoom(&mut vd, 2, 1);
        assert_eq!(vd.cfg.display.zoom, VlcRational::new(2, 1));
        assert_eq!(vd.place.width, 1280);
        assert_eq!(vd.place.height, 720);

        // Disabling fitting applies the stored zoom relative to source size (1920x1080 * 2).
        vout_set_display_fitting(&mut vd, VlcVideoFitting::None);
        assert_eq!(vd.place.width, 3840);
        assert_eq!(vd.place.height, 2160);

        vout_set_display_zoom(&mut vd, 1, 2);
        assert_eq!(vd.place.width, 960);
        assert_eq!(vd.place.height, 540);
        assert_eq!(state.borrow().place_changes.len(), 2);
    }
}
