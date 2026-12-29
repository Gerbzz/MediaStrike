//! Pure-Rust port of `videolan/vlc` `src/video_output/display.c`.
//!
//! Upstream source: `src/video_output/display.c` (Copyright (C) 2009 Laurent Aimar).
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`), matching upstream `videolan/vlc`.

use std::sync::Arc;

use crate::prelude::*;

/// Video alignment constants (`VLC_VIDEO_ALIGN_*` from `include/vlc_vout_display.h`).
pub const VLC_VIDEO_ALIGN_CENTER: u8 = 0;
pub const VLC_VIDEO_ALIGN_LEFT: u8 = 1;
pub const VLC_VIDEO_ALIGN_RIGHT: u8 = 2;
pub const VLC_VIDEO_ALIGN_TOP: u8 = 1;
pub const VLC_VIDEO_ALIGN_BOTTOM: u8 = 2;

/// Default field of view in degrees (`FIELD_OF_VIEW_DEGREES_DEFAULT`).
pub const FIELD_OF_VIEW_DEGREES_DEFAULT: f32 = 80.0;
pub const FIELD_OF_VIEW_DEGREES_MIN: f32 = 20.0;
pub const FIELD_OF_VIEW_DEGREES_MAX: f32 = 150.0;

/// Use the aspect ratio from the source video format (`VLC_DAR_FROM_SOURCE`).
pub const VLC_DAR_FROM_SOURCE: VlcRational = VlcRational::new(0, 0);
/// Use the whole display area to show the video (`VLC_DAR_FILL_DISPLAY`).
pub const VLC_DAR_FILL_DISPLAY: VlcRational = VlcRational::new(1, 0);

/// Returns `true` if `r` equals `VLC_DAR_FROM_SOURCE` (`0:0`).
#[inline]
pub const fn vlc_dar_is_from_source(r: VlcRational) -> bool {
    r.num == VLC_DAR_FROM_SOURCE.num && r.den == VLC_DAR_FROM_SOURCE.den
}

/// Returns `true` if `r` equals `VLC_DAR_FILL_DISPLAY` (`1:0`).
#[inline]
pub const fn vlc_dar_is_fill_display(r: VlcRational) -> bool {
    r.num == VLC_DAR_FILL_DISPLAY.num && r.den == VLC_DAR_FILL_DISPLAY.den
}

/// Video alignment within the display (`vlc_video_align_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcVideoAlign {
    /// One of `VLC_VIDEO_ALIGN_CENTER`, `VLC_VIDEO_ALIGN_LEFT`, or `VLC_VIDEO_ALIGN_RIGHT`.
    pub horizontal: u8,
    /// One of `VLC_VIDEO_ALIGN_CENTER`, `VLC_VIDEO_ALIGN_TOP`, or `VLC_VIDEO_ALIGN_BOTTOM`.
    pub vertical: u8,
}

/// Video automatic scale fitting (`enum vlc_video_fitting`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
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

/// Area to use to position subpictures that are not fixed within the video (`enum vlc_subpicture_area`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcSubpictureArea {
    /// Use the video area to position subpictures.
    #[default]
    Video = 0,
    /// Use the whole window area to position subpictures.
    Window = 1,
    /// Use the cropped video area to position subpictures.
    VideoCrop = 2,
}

/// Picture orientation (`enum video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoOrientation {
    /// Top line represents top, left column left (`ORIENT_NORMAL`).
    #[default]
    TopLeft = 0,
    /// Flipped horizontally (`ORIENT_HFLIPPED`).
    TopRight = 1,
    /// Flipped vertically (`ORIENT_VFLIPPED`).
    BottomLeft = 2,
    /// Rotated 180 degrees (`ORIENT_ROTATED_180`).
    BottomRight = 3,
    /// Transposed (`ORIENT_TRANSPOSED`).
    LeftTop = 4,
    /// Rotated 90 degrees anti-clockwise (`ORIENT_ROTATED_270`).
    LeftBottom = 5,
    /// Rotated 90 degrees clockwise (`ORIENT_ROTATED_90`).
    RightTop = 6,
    /// Anti-transposed (`ORIENT_ANTI_TRANSPOSED`).
    RightBottom = 7,
}

impl VideoOrientation {
    /// Normal orientation alias (`ORIENT_NORMAL`).
    pub const NORMAL: Self = Self::TopLeft;
    /// Transposed orientation alias (`ORIENT_TRANSPOSED`).
    pub const TRANSPOSED: Self = Self::LeftTop;
    /// Anti-transposed orientation alias (`ORIENT_ANTI_TRANSPOSED`).
    pub const ANTI_TRANSPOSED: Self = Self::RightBottom;
    /// Horizontally flipped alias (`ORIENT_HFLIPPED`).
    pub const HFLIPPED: Self = Self::TopRight;
    /// Vertically flipped alias (`ORIENT_VFLIPPED`).
    pub const VFLIPPED: Self = Self::BottomLeft;
    /// 180-degree rotated alias (`ORIENT_ROTATED_180`).
    pub const ROTATED_180: Self = Self::BottomRight;
    /// 270-degree rotated alias (`ORIENT_ROTATED_270`).
    pub const ROTATED_270: Self = Self::LeftBottom;
    /// 90-degree rotated alias (`ORIENT_ROTATED_90`).
    pub const ROTATED_90: Self = Self::RightTop;

    /// Returns `true` if the orientation swaps width and height (`ORIENT_IS_SWAP`).
    #[inline]
    pub const fn is_swap(self) -> bool {
        ((self as u8) & 4) != 0
    }

    /// Returns `true` if the orientation is mirrored (`ORIENT_IS_MIRROR`).
    #[inline]
    pub const fn is_mirror(self) -> bool {
        (self as u8).count_ones() % 2 != 0
    }

    /// Construct from raw 3-bit orientation code.
    #[inline]
    pub const fn from_u8(v: u8) -> Self {
        match v & 7 {
            0 => Self::TopLeft,
            1 => Self::TopRight,
            2 => Self::BottomLeft,
            3 => Self::BottomRight,
            4 => Self::LeftTop,
            5 => Self::LeftBottom,
            6 => Self::RightTop,
            _ => Self::RightBottom,
        }
    }

    fn basic_ops(self) -> (u32, bool) {
        let hflip = self.is_mirror();
        let angle = match self {
            Self::RightTop | Self::LeftTop => 90,
            Self::BottomRight | Self::BottomLeft => 180,
            Self::LeftBottom | Self::RightBottom => 270,
            Self::TopRight | Self::TopLeft => 0,
        };
        (angle, hflip)
    }

    fn inverse(self) -> Self {
        match self {
            Self::RightTop => Self::LeftBottom,
            Self::LeftBottom => Self::RightTop,
            other => other,
        }
    }

    fn from_basic_ops(angle: u32, hflip: bool) -> Self {
        match angle % 360 {
            90 => {
                if hflip {
                    Self::LeftTop
                } else {
                    Self::RightTop
                }
            }
            180 => {
                if hflip {
                    Self::BottomLeft
                } else {
                    Self::BottomRight
                }
            }
            270 => {
                if hflip {
                    Self::RightBottom
                } else {
                    Self::LeftBottom
                }
            }
            _ => {
                if hflip {
                    Self::TopRight
                } else {
                    Self::TopLeft
                }
            }
        }
    }
}

/// Video projection mode (`enum video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoProjectionMode {
    #[default]
    Rectangular = 0,
    Equirectangular = 1,
    CubemapLayoutStandard = 0x100,
}

/// Stereoscopic display mode (`enum vlc_stereoscopic_mode_t`).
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

/// Video and audio viewpoint (`struct vlc_viewpoint_t`).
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
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: FIELD_OF_VIEW_DEGREES_DEFAULT,
        }
    }
}

/// ICC color profile payload (`vlc_icc_profile_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcIccProfile {
    pub data: Vec<u8>,
}

/// Color palette attached to a video format (`video_palette_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoPalette {
    pub entries: Vec<[u8; 4]>,
}

/// Video format description (`struct video_format_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VideoFormat {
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
    pub palette: Option<VideoPalette>,
    pub orientation: VideoOrientation,
    pub projection_mode: VideoProjectionMode,
    pub pose: VlcViewpoint,
    pub multiview_mode: u32,
    pub b_multiview_right_eye_first: bool,
    pub i_cubemap_padding: u32,
}

impl Default for VideoFormat {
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
            i_frame_rate_base: 0,
            palette: None,
            orientation: VideoOrientation::TopLeft,
            projection_mode: VideoProjectionMode::Rectangular,
            pose: VlcViewpoint::default(),
            multiview_mode: 0,
            b_multiview_right_eye_first: false,
            i_cubemap_padding: 0,
        }
    }
}

impl VideoFormat {
    /// Initialize a `VideoFormat` with the given chroma (`video_format_Init`).
    pub fn init(i_chroma: VlcFourcc) -> Self {
        Self {
            i_chroma,
            i_sar_num: 0,
            i_sar_den: 0,
            ..Self::default()
        }
    }

    /// Copy crop rectangle properties from `src` (`video_format_CopyCrop`).
    pub fn copy_crop(&mut self, src: &Self) {
        self.i_x_offset = src.i_x_offset;
        self.i_y_offset = src.i_y_offset;
        self.i_visible_width = src.i_visible_width;
        self.i_visible_height = src.i_visible_height;
    }

    /// Apply a transform operation in-place (`video_format_TransformBy`).
    pub fn transform_by(&mut self, transform: VideoOrientation) {
        let (angle1, hflip1) = transform.basic_ops();
        let (angle2, hflip2) = self.orientation.basic_ops();
        let angle = (angle2 + 360 - angle1) % 360;
        let hflip = hflip2 ^ hflip1;

        let dst_orient = if hflip {
            match angle {
                0 => VideoOrientation::HFLIPPED,
                90 => VideoOrientation::ANTI_TRANSPOSED,
                180 => VideoOrientation::VFLIPPED,
                270 => VideoOrientation::TRANSPOSED,
                _ => VideoOrientation::NORMAL,
            }
        } else {
            match angle {
                90 => VideoOrientation::ROTATED_90,
                180 => VideoOrientation::ROTATED_180,
                270 => VideoOrientation::ROTATED_270,
                _ => VideoOrientation::NORMAL,
            }
        };

        if self.orientation.is_swap() != dst_orient.is_swap() {
            std::mem::swap(&mut self.i_width, &mut self.i_height);
            std::mem::swap(&mut self.i_visible_width, &mut self.i_visible_height);
            std::mem::swap(&mut self.i_x_offset, &mut self.i_y_offset);
            std::mem::swap(&mut self.i_sar_num, &mut self.i_sar_den);
        }

        self.orientation = dst_orient;
    }

    /// Transform in-place to `dst_orientation` (`video_format_TransformTo`).
    pub fn transform_to(&mut self, dst_orientation: VideoOrientation) {
        let (angle1, hflip1) = self.orientation.basic_ops();
        let (angle2, hflip2) = dst_orientation.inverse().basic_ops();
        let angle = (angle1 + angle2) % 360;
        let hflip = hflip1 ^ hflip2;
        let transform = VideoOrientation::from_basic_ops(angle, hflip);
        self.transform_by(transform);
    }

    /// Returns a copy normalized to `ORIENT_NORMAL` (`video_format_ApplyRotation`).
    pub fn apply_rotation(&self) -> Self {
        let mut out = self.clone();
        out.transform_to(VideoOrientation::NORMAL);
        out
    }

    /// Checks whether two formats have the same chroma (`video_format_IsSameChroma`).
    #[inline]
    pub fn is_same_chroma(&self, other: &Self) -> bool {
        self.i_chroma == other.i_chroma
    }

    /// Checks whether two formats match in every field except SAR (`memcmp` after zeroing SAR).
    pub fn equals_ignoring_sar(&self, other: &Self) -> bool {
        let mut a = self.clone();
        let mut b = other.clone();
        a.i_sar_num = 0;
        a.i_sar_den = 0;
        b.i_sar_num = 0;
        b.i_sar_den = 0;
        a == b
    }
}

/// Crop mode (`enum vout_crop_mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VoutCropMode {
    #[default]
    None,
    Ratio,
    Window,
    Border,
}

/// Crop configuration (`struct vout_crop`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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

impl VoutCrop {
    /// Returns the `VoutCropMode` corresponding to this crop specification.
    pub const fn mode(&self) -> VoutCropMode {
        match self {
            Self::None => VoutCropMode::None,
            Self::Ratio(_) => VoutCropMode::Ratio,
            Self::Window { .. } => VoutCropMode::Window,
            Self::Border { .. } => VoutCropMode::Border,
        }
    }
}

/// Compares two `VoutCrop` specifications (`vout_CropEqual`).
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

/// Display placement and zoom configuration (`struct vout_display_placement`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VoutDisplayPlacement {
    pub width: u32,
    pub height: u32,
    pub sar: VlcRational,
    pub align: VlcVideoAlign,
    pub fitting: VlcVideoFitting,
    pub zoom: VlcRational,
    pub full_fill: VlcSubpictureArea,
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
            full_fill: VlcSubpictureArea::Video,
        }
    }
}

/// Computed picture placement inside the display (`vout_display_place_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Compares two `VoutDisplayPlace` values (`vout_display_PlaceEquals`).
#[inline]
pub const fn vout_display_place_equals(p1: &VoutDisplayPlace, p2: &VoutDisplayPlace) -> bool {
    p1.x == p2.x && p1.width == p2.width && p1.y == p2.y && p1.height == p2.height
}

/// Window type for `vout_display_cfg_t` (`vout_display_cfg_IsWindowed`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowType {
    Dummy,
    #[default]
    Windowed,
}

/// User configuration for a video output display (`vout_display_cfg_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VoutDisplayCfg {
    pub window_type: VlcWindowType,
    pub display: VoutDisplayPlacement,
    pub icc_profile: Option<VlcIccProfile>,
    pub projection: VideoProjectionMode,
    pub viewpoint: VlcViewpoint,
    pub stereo_mode: VlcStereoscopicMode,
}

impl Default for VoutDisplayCfg {
    fn default() -> Self {
        Self {
            window_type: VlcWindowType::Windowed,
            display: VoutDisplayPlacement::default(),
            icc_profile: None,
            projection: VideoProjectionMode::Rectangular,
            viewpoint: VlcViewpoint::default(),
            stereo_mode: VlcStereoscopicMode::Auto,
        }
    }
}

/// Returns `true` when the display configuration uses a non-dummy window (`vout_display_cfg_IsWindowed`).
#[inline]
pub const fn vout_display_cfg_is_windowed(cfg: &VoutDisplayCfg) -> bool {
    !matches!(cfg.window_type, VlcWindowType::Dummy)
}

/// Information from a `vout_display` module to configure core behavior (`vout_display_info_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplayInfo {
    pub subpicture_chromas: Vec<VlcFourcc>,
}

/// Owner event callbacks (`struct vout_display_owner_t`).
pub type ViewpointMovedCallback = Box<dyn FnMut(&VlcViewpoint) + Send>;

#[derive(Default)]
pub struct VoutDisplayOwner {
    pub viewpoint_moved: Option<ViewpointMovedCallback>,
}

/// Decoder device reference (`vlc_decoder_device`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcDecoderDevice {
    pub name: String,
}

/// Video context (`vlc_video_context`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcVideoContext {
    pub id: u64,
    pub device: Option<VlcDecoderDevice>,
}

impl VlcVideoContext {
    /// Returns a reference to the held decoder device (`vlc_video_context_HoldDevice`).
    pub fn hold_device(&self) -> Option<VlcDecoderDevice> {
        self.device.clone()
    }
}

/// Video picture buffer (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub frame: VlcFrame,
}

impl Picture {
    /// Create a picture buffer for the given format.
    pub fn from_format(format: VideoFormat) -> Self {
        Self {
            format,
            frame: VlcFrame::new(Vec::new()),
        }
    }
}

/// Subpicture render placeholder (`struct vlc_render_subpicture`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcRenderSubpicture {
    pub region_count: usize,
}

/// Picture pool (`picture_pool_t`) used by the display converter.
#[derive(Debug, Clone)]
pub struct PicturePool {
    format: VideoFormat,
    capacity: usize,
    pictures: Vec<Picture>,
}

impl PicturePool {
    /// Allocates a pool of `count` pictures from `fmt` (`picture_pool_NewFromFormat`).
    pub fn new_from_format(fmt: &VideoFormat, count: usize) -> VlcResult<Self> {
        if count == 0 {
            return Err(VlcError::InvalidArg(
                "picture pool capacity must be non-zero".into(),
            ));
        }
        let pictures = (0..count)
            .map(|_| Picture::from_format(fmt.clone()))
            .collect();
        Ok(Self {
            format: fmt.clone(),
            capacity: count,
            pictures,
        })
    }

    /// Borrows/retrieves a picture from the pool (`picture_pool_Get`).
    pub fn get(&mut self) -> Option<Picture> {
        if let Some(pic) = self.pictures.pop() {
            Some(pic)
        } else {
            Some(Picture::from_format(self.format.clone()))
        }
    }

    /// Returns a picture to the pool up to `capacity`.
    pub fn release_picture(&mut self, pic: Picture) {
        if self.pictures.len() < self.capacity {
            self.pictures.push(pic);
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn format(&self) -> &VideoFormat {
        &self.format
    }
}

/// Filter chain adapter trait for `filter_chain_t` conversion and flushing.
pub trait VideoFilterConverter: Send {
    /// Appends a converter from `src` (with optional `vctx_in`) to `dst`.
    fn append_converter(
        &mut self,
        src: &VideoFormat,
        vctx_in: Option<&Arc<VlcVideoContext>>,
        dst: &VideoFormat,
    ) -> VlcResult<()>;

    /// Converts `pic` into a pooled output picture `out`.
    fn filter(&mut self, pic: Picture, out: &mut Picture) -> VlcResult<()>;

    /// Flushes any buffered filter state.
    fn flush(&mut self) {}
}

/// Default pure-Rust video format converter used when no custom filter backend is attached.
#[derive(Debug, Default)]
pub struct DefaultVideoConverter {
    src: VideoFormat,
    dst: VideoFormat,
    configured: bool,
}

impl VideoFilterConverter for DefaultVideoConverter {
    fn append_converter(
        &mut self,
        src: &VideoFormat,
        _vctx_in: Option<&Arc<VlcVideoContext>>,
        dst: &VideoFormat,
    ) -> VlcResult<()> {
        if dst.i_width == 0 || dst.i_height == 0 {
            return Err(VlcError::Unsupported(
                "cannot convert to zero-sized display format".into(),
            ));
        }
        self.src = src.clone();
        self.dst = dst.clone();
        self.configured = true;
        Ok(())
    }

    fn filter(&mut self, pic: Picture, out: &mut Picture) -> VlcResult<()> {
        if !self.configured {
            return Err(VlcError::Generic("converter not configured".into()));
        }
        out.format = self.dst.clone();
        out.frame = pic.frame;
        Ok(())
    }
}

/// Pooled filter chain (`struct pooled_filter_chain`).
pub struct PooledFilterChain {
    pub pool: PicturePool,
    pub converter: Box<dyn VideoFilterConverter>,
    pub src_fmt: VideoFormat,
    pub dst_fmt: VideoFormat,
    pub vctx_in: Option<Arc<VlcVideoContext>>,
}

impl PooledFilterChain {
    /// Sets up a 2-picture converter pool and converter chain (`VoutSetupConverter`).
    pub fn setup(
        fmt_in: &VideoFormat,
        vctx_in: Option<Arc<VlcVideoContext>>,
        fmt_out: &VideoFormat,
        mut converter: Box<dyn VideoFilterConverter>,
    ) -> VlcResult<Self> {
        // 1 for current converter + 1 for previously displayed
        let pool = PicturePool::new_from_format(fmt_out, 2)?;
        let mut dst = fmt_out.clone();
        dst.i_sar_num = 0;
        dst.i_sar_den = 0;

        converter.append_converter(fmt_in, vctx_in.as_ref(), &dst)?;

        Ok(Self {
            pool,
            converter,
            src_fmt: fmt_in.clone(),
            dst_fmt: dst,
            vctx_in,
        })
    }

    /// Holds the source decoder device (`DisplayHoldDecoderDevice`).
    pub fn hold_decoder_device(&self) -> Option<VlcDecoderDevice> {
        self.vctx_in.as_ref().and_then(|ctx| ctx.hold_device())
    }

    /// Converts a picture using a pooled destination buffer (`SourceConverterBuffer` + `filter_chain_VideoFilter`).
    pub fn filter(&mut self, picture: Picture) -> Option<Picture> {
        let out_fmt = &self.dst_fmt;
        debug_assert!(
            self.pool.format().is_same_chroma(out_fmt)
                && self.pool.format().i_width == out_fmt.i_width
                && self.pool.format().i_height == out_fmt.i_height
        );
        let mut out = self.pool.get()?;
        if self.converter.filter(picture, &mut out).is_ok() {
            Some(out)
        } else {
            self.pool.release_picture(out);
            None
        }
    }

    /// Flushes the converter filter chain (`filter_chain_VideoFlush`).
    pub fn flush(&mut self) {
        self.converter.flush();
    }
}

/// Factory function for creating a `VideoFilterConverter`.
pub type ConverterFactory = Box<dyn FnMut() -> Box<dyn VideoFilterConverter> + Send>;

/// Reduces a fraction `nom / den` to fit within `max` (`vlc_ureduce` from `src/extras/libc.c`).
///
/// Returns `(dst_nom, dst_den, exact)`.
pub fn vlc_ureduce(mut nom: u64, mut den: u64, mut max: u64) -> (u32, u32, bool) {
    let mut exact = true;

    if den == 0 {
        return (0, 1, true);
    }

    let mut gcd = nom;
    let mut b = den;
    while b != 0 {
        let r = gcd % b;
        gcd = b;
        b = r;
    }
    nom /= gcd;
    den /= gcd;

    if max == 0 || max > u32::MAX as u64 {
        max = u32::MAX as u64;
    }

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
            let a2n = x.saturating_mul(a1_num).saturating_add(a0_num);
            let a2d = x.saturating_mul(a1_den).saturating_add(a0_den);
            if a2n > max || a2d > max {
                break;
            }
            nom %= den;
            a0_num = a1_num;
            a0_den = a1_den;
            a1_num = a2n;
            a1_den = a2d;
            if nom == 0 {
                break;
            }
            std::mem::swap(&mut nom, &mut den);
        }

        nom = a1_num;
        den = a1_den;

        if den == 0 {
            nom = max;
            den = 1;
        }
    }

    (nom as u32, den as u32, exact)
}

/// Computes the default display size given `source` and `dp` (`vout_display_GetDefaultDisplaySize`).
pub fn vout_display_get_default_display_size(
    source: &VideoFormat,
    dp: &VoutDisplayPlacement,
) -> (u32, u32) {
    let src_sar_num = if source.i_sar_num == 0 { 1 } else { source.i_sar_num } as u64;
    let src_sar_den = if source.i_sar_den == 0 { 1 } else { source.i_sar_den } as u64;
    let dp_sar_num = if dp.sar.num == 0 { 1 } else { dp.sar.num } as u64;
    let dp_sar_den = if dp.sar.den == 0 { 1 } else { dp.sar.den } as u64;
    let zoom_num = dp.zoom.num as u64;
    let zoom_den = if dp.zoom.den == 0 { 1 } else { dp.zoom.den } as u64;

    let (mut width, mut height) = if source.i_sar_num >= source.i_sar_den {
        let w = (source.i_visible_width as u64) * src_sar_num * dp_sar_den / src_sar_den / dp_sar_num;
        (w as u32, source.i_visible_height)
    } else {
        let h =
            (source.i_visible_height as u64) * src_sar_den * dp_sar_num / src_sar_num / dp_sar_den;
        (source.i_visible_width, h as u32)
    };

    width = ((width as u64) * zoom_num / zoom_den) as u32;
    height = ((height as u64) * zoom_num / zoom_den) as u32;

    if source.orientation.is_swap() {
        std::mem::swap(&mut width, &mut height);
    }

    (width, height)
}

fn vout_display_place_rotated_picture(
    source: &VideoFormat,
    dp: &VoutDisplayPlacement,
) -> VoutDisplayPlace {
    let mut place = VoutDisplayPlace::default();
    if dp.width == 0 || dp.height == 0 {
        return place;
    }

    let (display_width, display_height) = if dp.fitting != VlcVideoFitting::None {
        (dp.width, dp.height)
    } else {
        vout_display_get_default_display_size(source, dp)
    };

    if source.projection_mode == VideoProjectionMode::Rectangular {
        let h_den = (source.i_visible_width as i64)
            * (source.i_sar_num as i64)
            * (dp.sar.den as i64);
        let w_den = (source.i_visible_height as i64)
            * (source.i_sar_den as i64)
            * (dp.sar.num as i64);

        if h_den == 0 || w_den == 0 {
            return place;
        }

        let scaled_height = (source.i_visible_height as i64)
            * (source.i_sar_den as i64)
            * (dp.sar.num as i64)
            * (display_width as i64)
            / h_den;
        let scaled_width = (source.i_visible_width as i64)
            * (source.i_sar_num as i64)
            * (dp.sar.den as i64)
            * (display_height as i64)
            / w_den;

        let fit_height = match dp.fitting {
            VlcVideoFitting::None | VlcVideoFitting::Smaller => scaled_width <= dp.width as i64,
            VlcVideoFitting::Larger => scaled_width >= dp.width as i64,
            VlcVideoFitting::Width => false,
            VlcVideoFitting::Height => true,
        };

        if fit_height {
            place.width = scaled_width.max(0) as u32;
            place.height = display_height;
        } else {
            place.width = display_width;
            place.height = scaled_height.max(0) as u32;
        }
    } else {
        // No need to preserve an aspect ratio for 360 video.
        place.width = display_width;
        place.height = display_height;
    }

    place.x = match dp.align.horizontal {
        VLC_VIDEO_ALIGN_LEFT => 0,
        VLC_VIDEO_ALIGN_RIGHT => dp.width as i32 - place.width as i32,
        _ => (dp.width as i32 - place.width as i32) / 2,
    };

    place.y = match dp.align.vertical {
        VLC_VIDEO_ALIGN_TOP => 0,
        VLC_VIDEO_ALIGN_BOTTOM => dp.height as i32 - place.height as i32,
        _ => (dp.height as i32 - place.height as i32) / 2,
    };

    place
}

/// Computes the intended picture placement inside the display (`vout_display_PlacePicture`).
pub fn vout_display_place_picture(
    source: &VideoFormat,
    dp: &VoutDisplayPlacement,
) -> VoutDisplayPlace {
    let source_rot = source.apply_rotation();
    vout_display_place_rotated_picture(&source_rot, dp)
}

/// Translates window pixel coordinates to original video sample coordinates (`vout_display_TranslateCoordinates`).
pub fn vout_display_translate_coordinates(
    wx: i32,
    wy: i32,
    source: &VideoFormat,
    dp: &VoutDisplayPlacement,
) -> (i32, i32) {
    let source_rot = source.apply_rotation();
    let place = vout_display_place_rotated_picture(&source_rot, dp);

    if place.width == 0 || place.height == 0 {
        return (wx, wy);
    }

    let pw = place.width as i32;
    let ph = place.height as i32;

    let (x, y) = match source.orientation {
        VideoOrientation::TopLeft => (wx, wy),
        VideoOrientation::TopRight => (pw - wx, wy),
        VideoOrientation::BottomLeft => (wx, ph - wy),
        VideoOrientation::BottomRight => (pw - wx, ph - wy),
        VideoOrientation::LeftTop => (wy, wx),
        VideoOrientation::LeftBottom => (ph - wy, wx),
        VideoOrientation::RightTop => (wy, pw - wx),
        VideoOrientation::RightBottom => (ph - wy, pw - wx),
    };

    let vx = source_rot.i_x_offset as i64
        + (x - place.x) as i64 * (source_rot.i_visible_width as i64) / (place.width as i64);
    let vy = source_rot.i_y_offset as i64
        + (y - place.y) as i64 * (source_rot.i_visible_height as i64) / (place.height as i64);

    (vx as i32, vy as i32)
}

/// Computes crop bounds `(left, top, right, bottom)` for a target ratio `num:den` (`VoutDisplayCropRatio`).
pub fn vout_display_crop_ratio(
    source: &VideoFormat,
    num: u32,
    den: u32,
) -> (u32, u32, u32, u32) {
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
        let top = 0;
        let right = left + scaled_width;
        let bottom = top + source.i_visible_height;
        (left, top, right, bottom)
    } else if source.i_visible_height > scaled_height {
        let left = 0;
        let top = (source.i_visible_height - scaled_height) / 2;
        let right = left + source.i_visible_width;
        let bottom = top + scaled_height;
        (left, top, right, bottom)
    } else {
        (0, 0, source.i_visible_width, source.i_visible_height)
    }
}

/// Reduces and sanitizes the SAR of a `VideoFormat` (`VoutFixFormatAR`).
pub fn vout_fix_format_ar(fmt: &mut VideoFormat) {
    let (num, den, _) = vlc_ureduce(fmt.i_sar_num as u64, fmt.i_sar_den as u64, 50_000);
    if num == 0 || den == 0 {
        fmt.i_sar_num = 1;
        fmt.i_sar_den = 1;
    } else {
        fmt.i_sar_num = num;
        fmt.i_sar_den = den;
    }
}

/// Read-only view of the `vout_display_t` public state passed to display module callbacks.
pub struct VoutDisplayState<'a> {
    pub cfg: &'a VoutDisplayCfg,
    pub source: &'a VideoFormat,
    pub place: &'a VoutDisplayPlace,
    pub fmt: &'a VideoFormat,
    pub info: &'a mut VoutDisplayInfo,
    pub owner: &'a mut VoutDisplayOwner,
    pub force: bool,
}

/// Display module operations (`struct vlc_display_operations`).
pub trait VoutDisplayOps: Send {
    /// Returns `true` if `prepare` is implemented by this display module.
    fn has_prepare(&self) -> bool {
        false
    }

    /// Returns `true` if `display` is implemented by this display module.
    fn has_display(&self) -> bool {
        true
    }

    /// Returns `true` if `update_format` is implemented by this display module.
    fn has_update_format(&self) -> bool {
        false
    }

    /// Destroys the display (`close`).
    fn close(&mut self, _state: &mut VoutDisplayState<'_>) {}

    /// Prepares a picture and optional subpicture for display (`prepare`).
    fn prepare(
        &mut self,
        _state: &mut VoutDisplayState<'_>,
        _pic: &mut Picture,
        _subpic: Option<&VlcRenderSubpicture>,
        _date: VlcTick,
    ) {
    }

    /// Displays a picture (`display`).
    fn display(&mut self, _state: &mut VoutDisplayState<'_>, _pic: Picture) {}

    /// Notifies the display module that the display size changed (`set_display_size`).
    fn set_display_size(
        &mut self,
        _state: &mut VoutDisplayState<'_>,
        _width: u32,
        _height: u32,
    ) -> VlcResult<()> {
        Ok(())
    }

    /// Resets the picture format handled by the module (`reset_pictures`).
    fn reset_pictures(
        &mut self,
        _state: &mut VoutDisplayState<'_>,
        _fmtp: &mut VideoFormat,
    ) -> VlcResult<()> {
        Ok(())
    }

    /// Notifies a change of VR/360 viewpoint (`set_viewpoint`).
    fn set_viewpoint(
        &mut self,
        _state: &mut VoutDisplayState<'_>,
        _vp: &VlcViewpoint,
    ) -> VlcResult<()> {
        Ok(())
    }

    /// Notifies a change in output ICC profile (`set_icc_profile`).
    fn set_icc_profile(
        &mut self,
        _state: &mut VoutDisplayState<'_>,
        _prof: Option<&VlcIccProfile>,
    ) {
    }

    /// Notifies a change in the input format (`update_format`).
    fn update_format(
        &mut self,
        _state: &mut VoutDisplayState<'_>,
        _fmt: &VideoFormat,
        _ctx: Option<&Arc<VlcVideoContext>>,
    ) -> VlcResult<()> {
        Err(VlcError::Generic("update_format not implemented".into()))
    }

    /// Sets the source projection used by the display (`change_source_projection`).
    fn change_source_projection(
        &mut self,
        _state: &mut VoutDisplayState<'_>,
        _projection: VideoProjectionMode,
    ) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "change_source_projection not supported".into(),
        ))
    }

    /// Notifies a new stereoscopic 3D mode (`set_stereo`).
    fn set_stereo(
        &mut self,
        _state: &mut VoutDisplayState<'_>,
        _mode: VlcStereoscopicMode,
    ) -> VlcResult<()> {
        Err(VlcError::Unsupported("set_stereo not supported".into()))
    }

    /// Notifies the display module that video placement changed (`video_place_changed`).
    fn video_place_changed(
        &mut self,
        _state: &mut VoutDisplayState<'_>,
        _place: &VoutDisplayPlace,
    ) -> VlcResult<()> {
        Ok(())
    }

    /// Notifies a change of sample aspect ratio (`set_source_aspect`).
    fn set_source_aspect(
        &mut self,
        _state: &mut VoutDisplayState<'_>,
        _source: &VideoFormat,
    ) -> VlcResult<()> {
        Ok(())
    }

    /// Notifies a change of video crop values (`set_source_crop`).
    fn set_source_crop(
        &mut self,
        _state: &mut VoutDisplayState<'_>,
        _source: &VideoFormat,
    ) -> VlcResult<()> {
        Ok(())
    }
}

/// Callback type for opening a `vout display` module (`vout_display_open_cb`).
pub type VoutDisplayOpenFn = Box<
    dyn FnMut(
            &mut VoutDisplayState<'_>,
            &mut VideoFormat,
            Option<&Arc<VlcVideoContext>>,
        ) -> VlcResult<Box<dyn VoutDisplayOps>>
        + Send,
>;

/// Candidate `vout display` module descriptor used during module probing.
pub struct VoutDisplayModule {
    pub name: String,
    pub open: VoutDisplayOpenFn,
}

/// Managed video output display (`vout_display_t` + `vout_display_priv_t`).
pub struct VoutDisplay {
    cfg: VoutDisplayCfg,
    projection_failed: bool,
    crop: VoutCrop,
    dar: VlcRational,
    source: VideoFormat,
    display_fmt: VideoFormat,
    src_vctx: Option<Arc<VlcVideoContext>>,
    src_place: VoutDisplayPlace,
    converter: Option<PooledFilterChain>,
    converter_factory: Option<ConverterFactory>,
    info: VoutDisplayInfo,
    owner: VoutDisplayOwner,
    ops: Box<dyn VoutDisplayOps>,
    module_name: String,
    force: bool,
    closed: bool,
}

impl VoutDisplay {
    /// Creates a new `vout_display` by probing candidate modules (`vout_display_New`).
    pub fn new(
        source: &VideoFormat,
        vctx: Option<Arc<VlcVideoContext>>,
        cfg: &VoutDisplayCfg,
        module: Option<&str>,
        mut owner: Option<VoutDisplayOwner>,
        modules: &mut [VoutDisplayModule],
        mut converter_factory: Option<ConverterFactory>,
    ) -> VlcResult<Self> {
        let mut resolved_cfg = cfg.clone();
        if resolved_cfg.display.width == 0 || resolved_cfg.display.height == 0 {
            let (w, h) = vout_display_get_default_display_size(source, &cfg.display);
            resolved_cfg.display.width = w;
            resolved_cfg.display.height = h;
        }

        let resolved_source = source.clone();
        let src_place = vout_display_place_picture(&resolved_source, &resolved_cfg.display);

        let requested = match module {
            Some(m) if !m.is_empty() => m,
            _ => "any",
        };

        // Determine matching candidates and strict prefix count (similar to vlc_module_match).
        let (candidates, strict): (Vec<usize>, usize) = if requested == "any" {
            ((0..modules.len()).collect(), 0)
        } else {
            let mut matched = Vec::new();
            for name in requested.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                if name == "any" {
                    for i in 0..modules.len() {
                        if !matched.contains(&i) {
                            matched.push(i);
                        }
                    }
                    break;
                }
                for (i, m) in modules.iter().enumerate() {
                    if m.name == name && !matched.contains(&i) {
                        matched.push(i);
                    }
                }
            }
            let s = matched.len();
            (matched, s)
        };

        let mut owner_val = owner.take().unwrap_or_default();

        for (pos, idx) in candidates.into_iter().enumerate() {
            let mut display_fmt = resolved_source.clone();
            let mut info = VoutDisplayInfo::default();
            let force = pos < strict;

            let open_res = {
                let mut fmt_out = display_fmt.clone();
                let mut state = VoutDisplayState {
                    cfg: &resolved_cfg,
                    source: &resolved_source,
                    place: &src_place,
                    fmt: &display_fmt,
                    info: &mut info,
                    owner: &mut owner_val,
                    force,
                };
                let res = (modules[idx].open)(&mut state, &mut fmt_out, vctx.as_ref());
                drop(state);
                display_fmt = fmt_out;
                res
            };

            if let Ok(mut ops) = open_res {
                assert!(ops.has_prepare() || ops.has_display());

                let conv_res = Self::create_converter_for(
                    &resolved_source,
                    &display_fmt,
                    vctx.clone(),
                    converter_factory.as_mut(),
                );

                match conv_res {
                    Ok(converter) => {
                        return Ok(Self {
                            cfg: resolved_cfg,
                            projection_failed: false,
                            crop: VoutCrop::None,
                            dar: VLC_DAR_FROM_SOURCE,
                            source: resolved_source,
                            display_fmt,
                            src_vctx: vctx,
                            src_place,
                            converter,
                            converter_factory,
                            info,
                            owner: owner_val,
                            ops,
                            module_name: modules[idx].name.clone(),
                            force,
                            closed: false,
                        });
                    }
                    Err(_) => {
                        let mut state = VoutDisplayState {
                            cfg: &resolved_cfg,
                            source: &resolved_source,
                            place: &src_place,
                            fmt: &display_fmt,
                            info: &mut info,
                            owner: &mut owner_val,
                            force,
                        };
                        ops.close(&mut state);
                    }
                }
            }
        }

        Err(VlcError::NotFound(format!(
            "no vout display modules matched with name {requested}"
        )))
    }

    /// Destroys the video output display (`vout_display_Delete`).
    pub fn delete(mut self) {
        self.close_internal();
    }

    fn close_internal(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        self.src_vctx = None;
        self.converter = None;
        let mut state = VoutDisplayState {
            cfg: &self.cfg,
            source: &self.source,
            place: &self.src_place,
            fmt: &self.display_fmt,
            info: &mut self.info,
            owner: &mut self.owner,
            force: self.force,
        };
        self.ops.close(&mut state);
    }

    pub fn module_name(&self) -> &str {
        &self.module_name
    }

    pub fn cfg(&self) -> &VoutDisplayCfg {
        &self.cfg
    }

    pub fn source(&self) -> &VideoFormat {
        &self.source
    }

    pub fn fmt(&self) -> &VideoFormat {
        &self.display_fmt
    }

    pub fn place(&self) -> &VoutDisplayPlace {
        &self.src_place
    }

    pub fn info(&self) -> &VoutDisplayInfo {
        &self.info
    }

    pub fn has_converter(&self) -> bool {
        self.converter.is_some()
    }

    pub fn projection_failed(&self) -> bool {
        self.projection_failed
    }

    pub fn crop(&self) -> &VoutCrop {
        &self.crop
    }

    pub fn dar(&self) -> VlcRational {
        self.dar
    }

    pub fn send_event_viewpoint_moved(&mut self, vp: &VlcViewpoint) {
        if let Some(cb) = self.owner.viewpoint_moved.as_mut() {
            cb(vp);
        }
    }

    fn create_converter_for(
        source: &VideoFormat,
        display_fmt: &VideoFormat,
        src_vctx: Option<Arc<VlcVideoContext>>,
        factory: Option<&mut ConverterFactory>,
    ) -> VlcResult<Option<PooledFilterChain>> {
        if source.equals_ignoring_sar(display_fmt) {
            return Ok(None);
        }
        let mut v_src = source.clone();
        v_src.i_sar_num = 0;
        v_src.i_sar_den = 0;

        let conv_backend = match factory {
            Some(f) => f(),
            None => Box::new(DefaultVideoConverter::default()),
        };

        let chain = PooledFilterChain::setup(&v_src, src_vctx, display_fmt, conv_backend)
            .map_err(|_| VlcError::Unsupported("Failed to adapt decoder format to display".into()))?;
        Ok(Some(chain))
    }

    fn create_converter(&mut self) -> VlcResult<()> {
        let conv = Self::create_converter_for(
            &self.source,
            &self.display_fmt,
            self.src_vctx.clone(),
            self.converter_factory.as_mut(),
        )?;
        self.converter = conv;
        Ok(())
    }

    fn place_video_in_display(&mut self) -> bool {
        let prev = self.src_place;
        self.src_place = vout_display_place_picture(&self.source, &self.cfg.display);
        !vout_display_place_equals(&prev, &self.src_place)
    }

    /// Converts a picture for display using the converter chain if present (`vout_ConvertForDisplay`).
    pub fn convert_for_display(&mut self, picture: Picture) -> Option<Picture> {
        match self.converter.as_mut() {
            None => Some(picture),
            Some(conv) => conv.filter(picture),
        }
    }

    /// Prepares a picture for display (`vout_display_Prepare`).
    pub fn prepare(
        &mut self,
        picture: Picture,
        subpic: Option<&VlcRenderSubpicture>,
        date: VlcTick,
    ) -> Option<Picture> {
        assert!(subpic.is_none(), "subpic must be None in vout_display_Prepare");
        let mut pic = self.convert_for_display(picture)?;
        if self.ops.has_prepare() {
            let mut state = VoutDisplayState {
                cfg: &self.cfg,
                source: &self.source,
                place: &self.src_place,
                fmt: &self.display_fmt,
                info: &mut self.info,
                owner: &mut self.owner,
                force: self.force,
            };
            self.ops.prepare(&mut state, &mut pic, subpic, date);
        }
        Some(pic)
    }

    /// Displays a prepared picture (`vout_display_Display`).
    pub fn display(&mut self, picture: Picture) {
        if self.ops.has_display() {
            let mut state = VoutDisplayState {
                cfg: &self.cfg,
                source: &self.source,
                place: &self.src_place,
                fmt: &self.display_fmt,
                info: &mut self.info,
                owner: &mut self.owner,
                force: self.force,
            };
            self.ops.display(&mut state, picture);
        }
    }

    /// Flushes converter filters (`vout_FilterFlush`).
    pub fn filter_flush(&mut self) {
        if let Some(conv) = self.converter.as_mut() {
            conv.flush();
        }
    }

    /// Resets converter and module pictures (`vout_display_Reset`).
    fn reset(&mut self) {
        self.converter = None;
        let reset_res = {
            let mut fmt_out = self.display_fmt.clone();
            let mut state = VoutDisplayState {
                cfg: &self.cfg,
                source: &self.source,
                place: &self.src_place,
                fmt: &self.display_fmt,
                info: &mut self.info,
                owner: &mut self.owner,
                force: self.force,
            };
            let res = self.ops.reset_pictures(&mut state, &mut fmt_out);
            drop(state);
            if res.is_ok() {
                self.display_fmt = fmt_out;
            }
            res
        };
        if reset_res.is_ok() {
            let _ = self.create_converter();
        }
    }

    fn update_source_crop(&mut self) -> VlcResult<()> {
        let vis_w = self.source.i_visible_width;
        let vis_h = self.source.i_visible_height;

        let (mut left, mut top, mut right, mut bottom) = match self.crop {
            VoutCrop::None => (0, 0, vis_w, vis_h),
            VoutCrop::Ratio(r) => vout_display_crop_ratio(&self.source, r.num, r.den),
            VoutCrop::Window {
                x,
                y,
                width,
                height,
            } => (x, y, x.saturating_add(width), y.saturating_add(height)),
            VoutCrop::Border {
                left: bl,
                right: br,
                top: bt,
                bottom: bb,
            } => (bl, bt, vis_w.saturating_sub(br), vis_h.saturating_sub(bb)),
        };

        if right > vis_w {
            right = vis_w;
        }
        if bottom > vis_h {
            bottom = vis_h;
        }
        if left >= right {
            left = right.saturating_sub(1);
        }
        if top >= bottom {
            top = bottom.saturating_sub(1);
        }

        self.source.i_x_offset += left;
        self.source.i_y_offset += top;
        self.source.i_visible_width = right - left;
        self.source.i_visible_height = bottom - top;

        let mut err1 = self.update_source_sar(&self.source.clone());
        let place_changed = self.place_video_in_display();

        {
            let mut state = VoutDisplayState {
                cfg: &self.cfg,
                source: &self.source,
                place: &self.src_place,
                fmt: &self.display_fmt,
                info: &mut self.info,
                owner: &mut self.owner,
                force: self.force,
            };
            if let Err(e) = self.ops.set_source_crop(&mut state, &self.source) {
                err1 = Err(e);
            }
            if place_changed {
                if let Err(e) = self.ops.video_place_changed(&mut state, &self.src_place) {
                    err1 = Err(e);
                }
            }
        }

        err1
    }

    fn set_source_aspect(&mut self, sar_num: u32, sar_den: u32) -> VlcResult<()> {
        assert!(sar_num > 0 && sar_den > 0);

        if (self.source.i_sar_num as u64) * (sar_den as u64)
            == (self.source.i_sar_den as u64) * (sar_num as u64)
        {
            return Ok(());
        }

        self.source.i_sar_num = sar_num;
        self.source.i_sar_den = sar_den;

        let place_changed = self.place_video_in_display();
        let mut err1: VlcResult<()> = Ok(());

        {
            let mut state = VoutDisplayState {
                cfg: &self.cfg,
                source: &self.source,
                place: &self.src_place,
                fmt: &self.display_fmt,
                info: &mut self.info,
                owner: &mut self.owner,
                force: self.force,
            };
            if let Err(e) = self.ops.set_source_aspect(&mut state, &self.source) {
                err1 = Err(e);
            }
        }

        if self.crop.mode() != VoutCropMode::None {
            if let Err(e) = self.update_source_crop() {
                err1 = Err(e);
            }
        }

        if place_changed {
            let mut state = VoutDisplayState {
                cfg: &self.cfg,
                source: &self.source,
                place: &self.src_place,
                fmt: &self.display_fmt,
                info: &mut self.info,
                owner: &mut self.owner,
                force: self.force,
            };
            if let Err(e) = self.ops.video_place_changed(&mut state, &self.src_place) {
                err1 = Err(e);
            }
        }

        err1
    }

    fn update_source_sar(&mut self, source: &VideoFormat) -> VlcResult<()> {
        let (sar_num, sar_den) = if vlc_dar_is_from_source(self.dar) {
            let mut fixed_src = source.clone();
            vout_fix_format_ar(&mut fixed_src);
            (fixed_src.i_sar_num, fixed_src.i_sar_den)
        } else if vlc_dar_is_fill_display(self.dar) {
            let (n, d, _) = vlc_ureduce(
                (self.cfg.display.width as u64) * (self.source.i_visible_height as u64),
                (self.cfg.display.height as u64) * (self.source.i_visible_width as u64),
                0,
            );
            (n, d)
        } else if self.dar.num == 0 || self.dar.den == 0 {
            return Err(VlcError::InvalidArg("invalid display aspect ratio".into()));
        } else {
            let (n, d, _) = vlc_ureduce(
                (self.dar.num as u64) * (self.source.i_visible_height as u64),
                (self.dar.den as u64) * (self.source.i_visible_width as u64),
                0,
            );
            (n, d)
        };

        if sar_num == 0 || sar_den == 0 {
            return Err(VlcError::InvalidArg(
                "computed SAR has zero numerator or denominator".into(),
            ));
        }

        self.set_source_aspect(sar_num, sar_den)
    }

    /// Updates source crop/SAR properties from a new source format (`vout_UpdateDisplaySourceProperties`).
    pub fn update_display_source_properties(&mut self, source: &VideoFormat) {
        let mut err1: VlcResult<()> = Ok(());

        if vlc_dar_is_from_source(self.dar) {
            if let Err(e) = self.update_source_sar(source) {
                err1 = Err(e);
            }
        }

        if source.i_x_offset != self.source.i_x_offset
            || source.i_y_offset != self.source.i_y_offset
            || source.i_visible_width != self.source.i_visible_width
            || source.i_visible_height != self.source.i_visible_height
        {
            self.source.copy_crop(source);
            if let Err(e) = self.update_source_crop() {
                err1 = Err(e);
            }
        }

        if err1.is_err() {
            self.reset();
        }
    }

    /// Updates the display size (`vout_display_SetSize`).
    pub fn set_size(&mut self, width: u32, height: u32) {
        self.cfg.display.width = width;
        self.cfg.display.height = height;

        let mut err1 = self.update_source_sar(&self.source.clone());
        let place_changed = self.place_video_in_display();

        {
            let mut state = VoutDisplayState {
                cfg: &self.cfg,
                source: &self.source,
                place: &self.src_place,
                fmt: &self.display_fmt,
                info: &mut self.info,
                owner: &mut self.owner,
                force: self.force,
            };
            if let Err(e) =
                self.ops
                    .set_display_size(&mut state, self.cfg.display.width, self.cfg.display.height)
            {
                err1 = Err(e);
            }
            if place_changed {
                if let Err(e) = self.ops.video_place_changed(&mut state, &self.src_place) {
                    err1 = Err(e);
                }
            }
        }

        if err1.is_err() {
            self.reset();
        }
    }

    /// Sets the video fitting mode (`vout_SetDisplayFitting`).
    pub fn set_fitting(&mut self, fit: VlcVideoFitting) {
        if fit == self.cfg.display.fitting {
            return;
        }
        self.cfg.display.fitting = fit;

        if self.place_video_in_display() {
            let res = {
                let mut state = VoutDisplayState {
                    cfg: &self.cfg,
                    source: &self.source,
                    place: &self.src_place,
                    fmt: &self.display_fmt,
                    info: &mut self.info,
                    owner: &mut self.owner,
                    force: self.force,
                };
                self.ops.video_place_changed(&mut state, &self.src_place)
            };
            if res.is_err() {
                self.reset();
            }
        }
    }

    /// Sets the display zoom ratio (`vout_SetDisplayZoom`).
    pub fn set_zoom(&mut self, num: u32, den: u32) {
        let onum = self.cfg.display.zoom.num;
        let oden = self.cfg.display.zoom.den;

        self.cfg.display.zoom.num = num;
        self.cfg.display.zoom.den = den;

        if self.cfg.display.fitting != VlcVideoFitting::None {
            return;
        }
        if (onum as u64) * (den as u64) == (num as u64) * (oden as u64) {
            return;
        }

        if self.place_video_in_display() {
            let res = {
                let mut state = VoutDisplayState {
                    cfg: &self.cfg,
                    source: &self.source,
                    place: &self.src_place,
                    fmt: &self.display_fmt,
                    info: &mut self.info,
                    owner: &mut self.owner,
                    force: self.force,
                };
                self.ops.video_place_changed(&mut state, &self.src_place)
            };
            if res.is_err() {
                self.reset();
            }
        }
    }

    /// Sets the display aspect ratio (`vout_SetDisplayAspect`).
    pub fn set_aspect(&mut self, dar: VlcRational) {
        self.dar = dar;
        if self.update_source_sar(&self.source.clone()).is_err() {
            self.reset();
        }
    }

    /// Sets the source crop (`vout_SetDisplayCrop`).
    pub fn set_crop(&mut self, crop: &VoutCrop) {
        if !vout_crop_equal(crop, &self.crop) {
            self.crop = *crop;
            if self.update_source_crop().is_err() {
                self.reset();
            }
        }
    }

    /// Sets the VR/360 viewpoint (`vout_SetDisplayViewpoint`).
    pub fn set_viewpoint(&mut self, viewpoint: &VlcViewpoint) {
        let old_vp = self.cfg.viewpoint;
        self.cfg.viewpoint = *viewpoint;

        let mut state = VoutDisplayState {
            cfg: &self.cfg,
            source: &self.source,
            place: &self.src_place,
            fmt: &self.display_fmt,
            info: &mut self.info,
            owner: &mut self.owner,
            force: self.force,
        };
        if self.ops.set_viewpoint(&mut state, &self.cfg.viewpoint).is_err() {
            self.cfg.viewpoint = old_vp;
        }
    }

    /// Sets the output ICC profile (`vout_SetDisplayIccProfile`).
    pub fn set_icc_profile(&mut self, profile: Option<VlcIccProfile>) {
        self.cfg.icc_profile = profile;
        let mut state = VoutDisplayState {
            cfg: &self.cfg,
            source: &self.source,
            place: &self.src_place,
            fmt: &self.display_fmt,
            info: &mut self.info,
            owner: &mut self.owner,
            force: self.force,
        };
        self.ops
            .set_icc_profile(&mut state, self.cfg.icc_profile.as_ref());
    }

    /// Updates the display input video format (`vout_SetDisplayFormat` / `vout_display_SetFormat`).
    pub fn set_format(
        &mut self,
        fmt: &VideoFormat,
        vctx: Option<Arc<VlcVideoContext>>,
    ) -> VlcResult<()> {
        if !self.ops.has_update_format() {
            return Err(VlcError::Generic("update_format not supported".into()));
        }

        {
            let mut state = VoutDisplayState {
                cfg: &self.cfg,
                source: &self.source,
                place: &self.src_place,
                fmt: &self.display_fmt,
                info: &mut self.info,
                owner: &mut self.owner,
                force: self.force,
            };
            self.ops.update_format(&mut state, fmt, vctx.as_ref())?;
        }

        assert!(fmt.palette.is_none(), "palettized formats not supported");
        self.source = fmt.clone();
        self.src_vctx = vctx;
        self.converter = None;

        if self.place_video_in_display() {
            let mut state = VoutDisplayState {
                cfg: &self.cfg,
                source: &self.source,
                place: &self.src_place,
                fmt: &self.display_fmt,
                info: &mut self.info,
                owner: &mut self.owner,
                force: self.force,
            };
            self.ops.video_place_changed(&mut state, &self.src_place)?;
        }

        Ok(())
    }

    /// Changes the source projection mode (`vout_display_ChangeProjection`).
    pub fn change_projection(&mut self, projection: VideoProjectionMode) -> VlcResult<()> {
        let mut state = VoutDisplayState {
            cfg: &self.cfg,
            source: &self.source,
            place: &self.src_place,
            fmt: &self.display_fmt,
            info: &mut self.info,
            owner: &mut self.owner,
            force: self.force,
        };
        self.ops.change_source_projection(&mut state, projection)
    }

    /// Sets the display projection mode (`vout_SetDisplayProjection`).
    pub fn set_projection(&mut self, projection: VideoProjectionMode) {
        if self.cfg.projection == projection && !self.projection_failed {
            return;
        }
        self.cfg.projection = projection;
        self.projection_failed = self.change_projection(projection).is_err();
    }

    /// Sets the stereoscopic 3D mode (`vout_SetDisplayStereo`).
    pub fn set_stereo(&mut self, mode: VlcStereoscopicMode) {
        if self.cfg.stereo_mode != mode {
            self.cfg.stereo_mode = mode;
            let mut state = VoutDisplayState {
                cfg: &self.cfg,
                source: &self.source,
                place: &self.src_place,
                fmt: &self.display_fmt,
                info: &mut self.info,
                owner: &mut self.owner,
                force: self.force,
            };
            let _ = self.ops.set_stereo(&mut state, mode);
        }
    }
}

impl Drop for VoutDisplay {
    fn drop(&mut self) {
        self.close_internal();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn make_source(w: u32, h: u32, sar_num: u32, sar_den: u32) -> VideoFormat {
        VideoFormat {
            i_chroma: VlcFourcc::from_bytes(*b"I420"),
            i_width: w,
            i_height: h,
            i_visible_width: w,
            i_visible_height: h,
            i_sar_num: sar_num,
            i_sar_den: sar_den,
            ..VideoFormat::default()
        }
    }

    #[test]
    fn default_display_size_sar_zoom_and_rotation() {
        let mut src = make_source(720, 480, 32, 27);
        let mut dp = VoutDisplayPlacement {
            width: 0,
            height: 0,
            sar: VlcRational::new(1, 1),
            zoom: VlcRational::new(1, 1),
            fitting: VlcVideoFitting::None,
            ..VoutDisplayPlacement::default()
        };

        // 720 * 32 / 27 = 853
        let (w, h) = vout_display_get_default_display_size(&src, &dp);
        assert_eq!((w, h), (853, 480));

        // 2x zoom
        dp.zoom = VlcRational::new(2, 1);
        assert_eq!(vout_display_get_default_display_size(&src, &dp), (1706, 960));

        // 90-degree rotation swaps dimensions
        src.orientation = VideoOrientation::ROTATED_90;
        assert_eq!(vout_display_get_default_display_size(&src, &dp), (960, 1706));
    }

    #[test]
    fn place_picture_fitting_alignment_and_360() {
        let src = make_source(1920, 1080, 1, 1);
        let mut dp = VoutDisplayPlacement {
            width: 1280,
            height: 1024,
            sar: VlcRational::new(1, 1),
            align: VlcVideoAlign::default(),
            fitting: VlcVideoFitting::Smaller,
            zoom: VlcRational::new(1, 1),
            full_fill: VlcSubpictureArea::Video,
        };

        // 16:9 inside 1280x1024 -> 1280x720 centered vertically
        let p = vout_display_place_picture(&src, &dp);
        assert_eq!(
            p,
            VoutDisplayPlace {
                x: 0,
                y: 152,
                width: 1280,
                height: 720
            }
        );

        // Fit larger fills height 1024 -> scaled width 1820, centered horizontally -> x = -270
        dp.fitting = VlcVideoFitting::Larger;
        let p_large = vout_display_place_picture(&src, &dp);
        assert_eq!(
            p_large,
            VoutDisplayPlace {
                x: -270,
                y: 0,
                width: 1820,
                height: 1024
            }
        );

        // Bottom-right alignment with Smaller fitting
        dp.fitting = VlcVideoFitting::Smaller;
        dp.align = VlcVideoAlign {
            horizontal: VLC_VIDEO_ALIGN_RIGHT,
            vertical: VLC_VIDEO_ALIGN_BOTTOM,
        };
        let p_br = vout_display_place_picture(&src, &dp);
        assert_eq!(p_br.y, 1024 - 720);

        // 360 equirectangular fills display completely
        let mut src_360 = src;
        src_360.projection_mode = VideoProjectionMode::Equirectangular;
        let p_360 = vout_display_place_picture(&src_360, &dp);
        assert_eq!(
            p_360,
            VoutDisplayPlace {
                x: 0,
                y: 0,
                width: 1280,
                height: 1024
            }
        );
    }

    #[test]
    fn translate_coordinates_handles_orientations() {
        let dp = VoutDisplayPlacement {
            width: 1000,
            height: 500,
            sar: VlcRational::new(1, 1),
            align: VlcVideoAlign::default(),
            fitting: VlcVideoFitting::Smaller,
            zoom: VlcRational::new(1, 1),
            full_fill: VlcSubpictureArea::Video,
        };

        // 1000x500 source in 1000x500 display => place = (0, 0, 1000, 500)
        let mut src = make_source(1000, 500, 1, 1);
        assert_eq!(vout_display_translate_coordinates(250, 100, &src, &dp), (250, 100));

        // Horizontal flip maps wx -> place.width - wx
        src.orientation = VideoOrientation::HFLIPPED;
        assert_eq!(vout_display_translate_coordinates(250, 100, &src, &dp), (750, 100));

        // 90-degree clockwise rotation swaps source dimensions to 500x1000, fitted to 250x500 at x=375
        src.orientation = VideoOrientation::ROTATED_90;
        let (tx, ty) = vout_display_translate_coordinates(375, 0, &src, &dp);
        // x = wy = 0, y = pw - wx = 250 - 375 = -125 => tx = (0 - 375)*2 = -750, ty = (-125)*2 = -250
        assert_eq!((tx, ty), (-750, -250));
    }

    #[test]
    fn ureduce_fix_ar_and_crop_ratio() {
        assert_eq!(vlc_ureduce(1920, 1080, 0), (16, 9, true));
        assert_eq!(vlc_ureduce(100, 0, 0), (0, 1, true));

        let mut fmt = make_source(1920, 1080, 0, 0);
        vout_fix_format_ar(&mut fmt);
        assert_eq!((fmt.i_sar_num, fmt.i_sar_den), (1, 1));

        // Crop 16:9 1920x1080 to 4:3 => width becomes 1440 centered at x=240..1680
        let (l, t, r, b) = vout_display_crop_ratio(&fmt, 4, 3);
        assert_eq!((l, t, r, b), (240, 0, 1680, 1080));

        assert!(vout_crop_equal(
            &VoutCrop::Ratio(VlcRational::new(16, 9)),
            &VoutCrop::Ratio(VlcRational::new(32, 18))
        ));
    }

    #[derive(Default)]
    struct MockEvents {
        closed: bool,
        prepared: usize,
        displayed: usize,
        place_changes: usize,
        reset_count: usize,
        viewpoints: Vec<VlcViewpoint>,
        stereos: Vec<VlcStereoscopicMode>,
        icc_len: Option<usize>,
    }

    struct MockDisplay {
        events: Arc<Mutex<MockEvents>>,
        reject_size: bool,
        support_update_format: bool,
        support_projection: bool,
    }

    impl VoutDisplayOps for MockDisplay {
        fn has_prepare(&self) -> bool {
            true
        }

        fn has_display(&self) -> bool {
            true
        }

        fn has_update_format(&self) -> bool {
            self.support_update_format
        }

        fn close(&mut self, _state: &mut VoutDisplayState<'_>) {
            self.events.lock().unwrap().closed = true;
        }

        fn prepare(
            &mut self,
            _state: &mut VoutDisplayState<'_>,
            _pic: &mut Picture,
            _subpic: Option<&VlcRenderSubpicture>,
            _date: VlcTick,
        ) {
            self.events.lock().unwrap().prepared += 1;
        }

        fn display(&mut self, _state: &mut VoutDisplayState<'_>, _pic: Picture) {
            self.events.lock().unwrap().displayed += 1;
        }

        fn set_display_size(
            &mut self,
            _state: &mut VoutDisplayState<'_>,
            _width: u32,
            _height: u32,
        ) -> VlcResult<()> {
            if self.reject_size {
                Err(VlcError::Generic("need reset".into()))
            } else {
                Ok(())
            }
        }

        fn reset_pictures(
            &mut self,
            _state: &mut VoutDisplayState<'_>,
            fmtp: &mut VideoFormat,
        ) -> VlcResult<()> {
            self.events.lock().unwrap().reset_count += 1;
            fmtp.i_chroma = VlcFourcc::from_bytes(*b"RV32");
            Ok(())
        }

        fn set_viewpoint(
            &mut self,
            _state: &mut VoutDisplayState<'_>,
            vp: &VlcViewpoint,
        ) -> VlcResult<()> {
            if vp.fov > 140.0 {
                Err(VlcError::InvalidArg("fov too large".into()))
            } else {
                self.events.lock().unwrap().viewpoints.push(*vp);
                Ok(())
            }
        }

        fn set_icc_profile(
            &mut self,
            _state: &mut VoutDisplayState<'_>,
            prof: Option<&VlcIccProfile>,
        ) {
            self.events.lock().unwrap().icc_len = prof.map(|p| p.data.len());
        }

        fn update_format(
            &mut self,
            _state: &mut VoutDisplayState<'_>,
            _fmt: &VideoFormat,
            _ctx: Option<&Arc<VlcVideoContext>>,
        ) -> VlcResult<()> {
            if self.support_update_format {
                Ok(())
            } else {
                Err(VlcError::Generic("unsupported".into()))
            }
        }

        fn change_source_projection(
            &mut self,
            _state: &mut VoutDisplayState<'_>,
            _projection: VideoProjectionMode,
        ) -> VlcResult<()> {
            if self.support_projection {
                Ok(())
            } else {
                Err(VlcError::Unsupported("no 360".into()))
            }
        }

        fn set_stereo(
            &mut self,
            _state: &mut VoutDisplayState<'_>,
            mode: VlcStereoscopicMode,
        ) -> VlcResult<()> {
            self.events.lock().unwrap().stereos.push(mode);
            Ok(())
        }

        fn video_place_changed(
            &mut self,
            _state: &mut VoutDisplayState<'_>,
            _place: &VoutDisplayPlace,
        ) -> VlcResult<()> {
            self.events.lock().unwrap().place_changes += 1;
            Ok(())
        }
    }

    #[test]
    fn vout_display_lifecycle_and_controls() {
        let events = Arc::new(Mutex::new(MockEvents::default()));
        let ev_fail = events.clone();
        let ev_ok = events.clone();

        let mut modules = vec![
            VoutDisplayModule {
                name: "failing".into(),
                open: Box::new(move |_state, _fmtp, _ctx| {
                    let _ = &ev_fail;
                    Err(VlcError::Generic("init failed".into()))
                }),
            },
            VoutDisplayModule {
                name: "mock".into(),
                open: Box::new(move |_state, fmtp, _ctx| {
                    // Request a chroma conversion from I420 to NV12
                    fmtp.i_chroma = VlcFourcc::from_bytes(*b"NV12");
                    Ok(Box::new(MockDisplay {
                        events: ev_ok.clone(),
                        reject_size: false,
                        support_update_format: true,
                        support_projection: false,
                    }))
                }),
            },
        ];

        let src = make_source(1280, 720, 1, 1);
        let cfg = VoutDisplayCfg::default();
        let mut vd = VoutDisplay::new(&src, None, &cfg, None, None, &mut modules, None)
            .expect("should probe second module");

        assert_eq!(vd.module_name(), "mock");
        // Zero window size in cfg falls back to source display size
        assert_eq!((vd.cfg().display.width, vd.cfg().display.height), (1280, 720));
        assert!(vd.has_converter());

        // Prepare & Display through converter
        let pic = Picture::from_format(src.clone());
        let prepared = vd.prepare(pic, None, VLC_TICK_0).expect("converted pic");
        assert_eq!(prepared.format.i_chroma, VlcFourcc::from_bytes(*b"NV12"));
        vd.display(prepared);
        vd.filter_flush();

        // Aspect, crop, fitting, zoom, size
        vd.set_size(1920, 1080);
        vd.set_fitting(VlcVideoFitting::None);
        vd.set_zoom(2, 1);
        vd.set_aspect(VlcRational::new(4, 3));
        vd.set_crop(&VoutCrop::Ratio(VlcRational::new(4, 3)));

        // Viewpoint rollback on error
        let good_vp = VlcViewpoint {
            yaw: 45.0,
            pitch: 10.0,
            roll: 0.0,
            fov: 90.0,
        };
        vd.set_viewpoint(&good_vp);
        assert_eq!(vd.cfg().viewpoint, good_vp);
        vd.set_viewpoint(&VlcViewpoint {
            fov: 150.0,
            ..good_vp
        });
        assert_eq!(vd.cfg().viewpoint, good_vp);

        // ICC, projection failure tracking, stereo, and format update dropping converter
        vd.set_icc_profile(Some(VlcIccProfile { data: vec![1, 2, 3] }));
        vd.set_projection(VideoProjectionMode::Equirectangular);
        assert!(vd.projection_failed());
        vd.set_stereo(VlcStereoscopicMode::SideBySide);
        vd.set_format(&make_source(1280, 720, 1, 1), None)
            .expect("update_format succeeds");
        assert!(!vd.has_converter());

        vd.delete();

        let guard = events.lock().unwrap();
        assert!(guard.closed);
        assert_eq!(guard.prepared, 1);
        assert_eq!(guard.displayed, 1);
        assert_eq!(guard.icc_len, Some(3));
        assert_eq!(guard.stereos, vec![VlcStereoscopicMode::SideBySide]);
        assert!(guard.place_changes >= 1);
    }

    #[test]
    fn vout_display_reset_updates_format_and_converter() {
        let events = Arc::new(Mutex::new(MockEvents::default()));
        let ev_ok = events.clone();

        let mut modules = vec![VoutDisplayModule {
            name: "mock_reset".into(),
            open: Box::new(move |_state, _fmtp, _ctx| {
                Ok(Box::new(MockDisplay {
                    events: ev_ok.clone(),
                    reject_size: true,
                    support_update_format: false,
                    support_projection: false,
                }))
            }),
        }];

        let src = make_source(1280, 720, 1, 1);
        let cfg = VoutDisplayCfg::default();
        let mut vd = VoutDisplay::new(&src, None, &cfg, Some("mock_reset"), None, &mut modules, None)
            .expect("should open mock_reset");

        assert_eq!(vd.fmt().i_chroma, VlcFourcc::from_bytes(*b"I420"));
        assert!(!vd.has_converter());

        // set_size fails in MockDisplay, triggering reset() -> reset_pictures() -> RV32 + converter
        vd.set_size(1920, 1080);
        assert_eq!(vd.fmt().i_chroma, VlcFourcc::from_bytes(*b"RV32"));
        assert!(vd.has_converter());

        let pic = Picture::from_format(src);
        let prepared = vd.prepare(pic, None, VLC_TICK_0).expect("converted pic");
        assert_eq!(prepared.format.i_chroma, VlcFourcc::from_bytes(*b"RV32"));

        assert_eq!(events.lock().unwrap().reset_count, 1);
    }
}
