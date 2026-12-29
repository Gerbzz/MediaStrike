//! Pure-Rust port of `videolan/vlc` `modules/video_filter/opencv_wrapper.cpp`.
//!
//! Upstream provenance:
//! - Original file: `modules/video_filter/opencv_wrapper.cpp` (OpenCV wrapper video filter)
//! - Copyright (C) 2006-2012 VLC authors and VideoLAN
//! - Copyright (C) 2012 Edward Wang
//! - Authors: Dugal Harris, Edward Wang
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Maximum number of picture planes supported by VLC (`VOUT_MAX_PLANES`).
pub const VOUT_MAX_PLANES: usize = 5;

/// OpenCV 8-bit unsigned pixel depth (`IPL_DEPTH_8U`).
pub const IPL_DEPTH_8U: i32 = 8;

/// FourCC for 24-bit packed RGB (`VLC_CODEC_RGB24` / `"RV24"`).
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");

/// FourCC for 32-bit packed RGB (`VLC_CODEC_RGB32` / `"RV32"`).
pub const VLC_CODEC_RGB32: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");

/// FourCC for planar YUV 4:2:0 (`VLC_CODEC_I420` / `"I420"`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");

/// Module metadata constants mirroring `vlc_module_begin () ... vlc_module_end ()`.
pub const MODULE_SHORTCUT: &str = "opencv_wrapper";
pub const MODULE_SHORTNAME: &str = "OpenCV";
pub const MODULE_DESCRIPTION: &str = "OpenCV video filter wrapper";
pub const INTERNAL_FILTER_CAPABILITY: &str = "opencv internal filter";

pub const CFG_OPENCV_SCALE: &str = "opencv-scale";
pub const CFG_OPENCV_CHROMA: &str = "opencv-chroma";
pub const CFG_OPENCV_OUTPUT: &str = "opencv-output";
pub const CFG_OPENCV_FILTER_NAME: &str = "opencv-filter-name";

pub const OPENCV_SCALE_DEFAULT: f32 = 1.0;
pub const OPENCV_SCALE_MIN: f32 = 0.1;
pub const OPENCV_SCALE_MAX: f32 = 2.0;

pub const CHROMA_LIST: [&str; 3] = ["input", "I420", "RGB32"];
pub const CHROMA_LIST_TEXT: [&str; 3] = [
    "Use input chroma unaltered",
    "I420 - first plane is grayscale",
    "RGB32",
];

pub const OUTPUT_LIST: [&str; 3] = ["none", "input", "processed"];
pub const OUTPUT_LIST_TEXT: [&str; 3] = [
    "Don't display any video",
    "Display the input video",
    "Display the processed video",
];

/// Determines what video (if any) is output by the wrapper (`wrapper_output_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WrapperOutput {
    None,
    #[default]
    VInput,
    Processed,
}

impl WrapperOutput {
    /// Parses `"opencv-output"`, defaulting to `VInput` on missing/unknown values
    /// to match upstream `Create()`.
    pub fn from_config_str(value: Option<&str>) -> Self {
        match value {
            Some("none") => Self::None,
            Some("input") => Self::VInput,
            Some("processed") => Self::Processed,
            _ => Self::VInput,
        }
    }

    pub const fn as_config_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::VInput => "input",
            Self::Processed => "processed",
        }
    }
}

/// Determines which chroma format is sent to the internal OpenCV filter (`internal_chroma_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InternalChroma {
    #[default]
    CInput,
    Grey,
    Rgb,
}

impl InternalChroma {
    /// Parses `"opencv-chroma"`, defaulting to `Grey` on missing/unknown values
    /// to match upstream `Create()`.
    pub fn from_config_str(value: Option<&str>) -> Self {
        match value {
            Some("input") => Self::CInput,
            Some("I420") => Self::Grey,
            Some("RGB32") => Self::Rgb,
            _ => Self::Grey,
        }
    }

    pub const fn as_config_str(self) -> &'static str {
        match self {
            Self::CInput => "input",
            Self::Grey => "I420",
            Self::Rgb => "RGB32",
        }
    }
}

/// Video format descriptor (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub sar: VlcRational,
}

impl VideoFormat {
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            i_chroma: chroma,
            i_width: width,
            i_height: height,
            i_visible_width: width,
            i_visible_height: height,
            sar: VlcRational::new(1, 1),
        }
    }
}

/// Single image plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Plane {
    pub p_pixels: Vec<u8>,
    pub i_lines: i32,
    pub i_pitch: i32,
    pub i_pixel_pitch: i32,
    pub i_visible_lines: i32,
    pub i_visible_pitch: i32,
}

impl Plane {
    pub fn new(lines: i32, pitch: i32, pixel_pitch: i32, visible_lines: i32, visible_pitch: i32) -> Self {
        let byte_len = if lines > 0 && pitch > 0 {
            (lines as usize).saturating_mul(pitch as usize)
        } else {
            0
        };
        Self {
            p_pixels: vec![0u8; byte_len],
            i_lines: lines,
            i_pitch: pitch,
            i_pixel_pitch: pixel_pitch,
            i_visible_lines: visible_lines,
            i_visible_pitch: visible_pitch,
        }
    }
}

/// Video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub p: Vec<Plane>,
    pub date: VlcTick,
    pub b_force: bool,
    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub i_nb_fields: u32,
}

impl Default for Picture {
    fn default() -> Self {
        Self {
            format: VideoFormat::default(),
            p: Vec::new(),
            date: VLC_TICK_INVALID,
            b_force: false,
            b_progressive: false,
            b_top_field_first: false,
            i_nb_fields: 2,
        }
    }
}

impl Picture {
    /// Allocates a new picture from `VideoFormat` (`picture_NewFromFormat` / `filter_NewPicture`).
    pub fn new_from_format(fmt: VideoFormat) -> VlcResult<Self> {
        let w = i32::try_from(fmt.i_width)
            .map_err(|_| VlcError::InvalidArg("picture width exceeds i32::MAX".into()))?;
        let h = i32::try_from(fmt.i_height)
            .map_err(|_| VlcError::InvalidArg("picture height exceeds i32::MAX".into()))?;

        let planes = if fmt.i_chroma == VLC_CODEC_I420 {
            let cw = ((w as i64 + 1) / 2) as i32;
            let ch = ((h as i64 + 1) / 2) as i32;
            vec![
                Plane::new(h, w, 1, h, w),
                Plane::new(ch, cw, 1, ch, cw),
                Plane::new(ch, cw, 1, ch, cw),
            ]
        } else if fmt.i_chroma == VLC_CODEC_RGB24 {
            let pitch = w.saturating_mul(3);
            vec![Plane::new(h, pitch, 3, h, pitch)]
        } else if fmt.i_chroma == VLC_CODEC_RGB32 {
            let pitch = w.saturating_mul(4);
            vec![Plane::new(h, pitch, 4, h, pitch)]
        } else {
            // Generic single-plane fallback (1 byte per pixel).
            vec![Plane::new(h, w, 1, h, w)]
        };

        Ok(Self {
            format: fmt,
            p: planes,
            date: VLC_TICK_INVALID,
            b_force: false,
            b_progressive: false,
            b_top_field_first: false,
            i_nb_fields: 2,
        })
    }

    pub fn i_planes(&self) -> usize {
        self.p.len()
    }

    /// Mirrors `picture_CopyPixels`.
    pub fn copy_pixels(&mut self, src: &Self) {
        let plane_count = self.p.len().min(src.p.len());
        for i in 0..plane_count {
            let dst_plane = &mut self.p[i];
            let src_plane = &src.p[i];
            let lines = dst_plane.i_visible_lines.min(src_plane.i_visible_lines).max(0) as usize;
            let copy_pitch = dst_plane.i_visible_pitch.min(src_plane.i_visible_pitch).max(0) as usize;
            let dst_stride = dst_plane.i_pitch.max(0) as usize;
            let src_stride = src_plane.i_pitch.max(0) as usize;
            if dst_stride == 0 || src_stride == 0 || copy_pitch == 0 {
                continue;
            }
            for row in 0..lines {
                let d_off = row.saturating_mul(dst_stride);
                let s_off = row.saturating_mul(src_stride);
                let d_end = d_off.saturating_add(copy_pitch).min(dst_plane.p_pixels.len());
                let s_end = s_off.saturating_add(copy_pitch).min(src_plane.p_pixels.len());
                let n = d_end.saturating_sub(d_off).min(s_end.saturating_sub(s_off));
                if n > 0 {
                    dst_plane.p_pixels[d_off..d_off + n]
                        .copy_from_slice(&src_plane.p_pixels[s_off..s_off + n]);
                }
            }
        }
    }

    /// Mirrors `picture_CopyProperties`.
    pub fn copy_properties(&mut self, src: &Self) {
        self.date = src.date;
        self.b_force = src.b_force;
        self.b_progressive = src.b_progressive;
        self.b_top_field_first = src.b_top_field_first;
        self.i_nb_fields = src.i_nb_fields;
    }

    /// Mirrors `picture_Copy`.
    pub fn copy_from(&mut self, src: &Self) {
        self.copy_pixels(src);
        self.copy_properties(src);
    }
}

/// 2D integer size (`CvSize`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct CvSize {
    pub width: i32,
    pub height: i32,
}

pub const fn cv_size(width: i32, height: i32) -> CvSize {
    CvSize { width, height }
}

/// Safe pure-Rust representation of OpenCV `IplImage` header and pixel storage.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct IplImage {
    pub n_channels: i32,
    pub depth: i32,
    pub width: i32,
    pub height: i32,
    pub width_step: i32,
    pub image_data: Vec<u8>,
}

impl IplImage {
    /// Mirrors `cvCreateImageHeader(size, depth, channels)`.
    pub fn create_header(size: CvSize, depth: i32, channels: i32) -> VlcResult<Self> {
        if size.width < 0 || size.height < 0 || channels <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid IplImage header: {}x{} ch={channels}",
                size.width, size.height
            )));
        }
        Ok(Self {
            n_channels: channels,
            depth,
            width: size.width,
            height: size.height,
            width_step: size.width.saturating_mul(channels),
            image_data: Vec::new(),
        })
    }

    /// Mirrors `cvSetData(image, data, step)`.
    pub fn set_data(&mut self, data: &[u8], step: i32) -> VlcResult<()> {
        if step < 0 {
            return Err(VlcError::InvalidArg("negative IplImage step".into()));
        }
        self.width_step = step;
        self.image_data = data.to_vec();
        Ok(())
    }
}

/// Trait abstracting an internal OpenCV filter plugin (`"opencv internal filter"`).
pub trait InternalOpenCvFilter: Send {
    fn name(&self) -> &str;
    fn filter_images(&mut self, images: &mut [IplImage], format: &VideoFormat) -> VlcResult<()>;
}

/// Trait abstracting VLC's `image_Convert` (`image_handler_t`).
pub trait ImageConverter: Send {
    fn convert(
        &mut self,
        src: &Picture,
        fmt_in: &VideoFormat,
        fmt_out: &VideoFormat,
    ) -> VlcResult<Picture>;
}

/// Pure-Rust `image_handler_t` implementation supporting `I420`, `RV24` (`RGB24`), and `RV32` (`RGB32`)
/// scaling and chroma conversion.
#[derive(Debug, Default, Clone)]
pub struct DefaultImageConverter;

impl DefaultImageConverter {
    fn clamp_u8(v: i32) -> u8 {
        v.clamp(0, 255) as u8
    }

    fn is_supported(chroma: VlcFourcc) -> bool {
        chroma == VLC_CODEC_I420 || chroma == VLC_CODEC_RGB24 || chroma == VLC_CODEC_RGB32
    }

    fn sample_rgb(src: &Picture, chroma: VlcFourcc, x: u32, y: u32) -> (u8, u8, u8) {
        let w = src.format.i_width.max(1);
        let h = src.format.i_height.max(1);
        let sx = x.min(w - 1) as usize;
        let sy = y.min(h - 1) as usize;

        if chroma == VLC_CODEC_RGB24 {
            let plane = &src.p[0];
            let stride = plane.i_pitch.max(0) as usize;
            let off = sy * stride + sx * 3;
            if off + 2 < plane.p_pixels.len() {
                return (plane.p_pixels[off], plane.p_pixels[off + 1], plane.p_pixels[off + 2]);
            }
            return (0, 0, 0);
        }

        if chroma == VLC_CODEC_RGB32 {
            let plane = &src.p[0];
            let stride = plane.i_pitch.max(0) as usize;
            let off = sy * stride + sx * 4;
            if off + 2 < plane.p_pixels.len() {
                return (plane.p_pixels[off], plane.p_pixels[off + 1], plane.p_pixels[off + 2]);
            }
            return (0, 0, 0);
        }

        // I420 -> RGB (BT.601)
        if src.p.len() >= 3 {
            let y_plane = &src.p[0];
            let u_plane = &src.p[1];
            let v_plane = &src.p[2];
            let y_val = y_plane
                .p_pixels
                .get(sy * (y_plane.i_pitch.max(0) as usize) + sx)
                .copied()
                .unwrap_or(16) as i32;
            let uvx = sx / 2;
            let uvy = sy / 2;
            let u_val = u_plane
                .p_pixels
                .get(uvy * (u_plane.i_pitch.max(0) as usize) + uvx)
                .copied()
                .unwrap_or(128) as i32;
            let v_val = v_plane
                .p_pixels
                .get(uvy * (v_plane.i_pitch.max(0) as usize) + uvx)
                .copied()
                .unwrap_or(128) as i32;

            let c = y_val - 16;
            let d = u_val - 128;
            let e = v_val - 128;
            let r = (298 * c + 409 * e + 128) >> 8;
            let g = (298 * c - 100 * d - 208 * e + 128) >> 8;
            let b = (298 * c + 516 * d + 128) >> 8;
            return (Self::clamp_u8(r), Self::clamp_u8(g), Self::clamp_u8(b));
        }

        (0, 0, 0)
    }
}

impl ImageConverter for DefaultImageConverter {
    fn convert(
        &mut self,
        src: &Picture,
        fmt_in: &VideoFormat,
        fmt_out: &VideoFormat,
    ) -> VlcResult<Picture> {
        if fmt_in.i_width == 0
            || fmt_in.i_height == 0
            || fmt_out.i_width == 0
            || fmt_out.i_height == 0
        {
            return Err(VlcError::InvalidArg("zero dimension in image conversion".into()));
        }
        if !Self::is_supported(fmt_in.i_chroma) || !Self::is_supported(fmt_out.i_chroma) {
            return Err(VlcError::Unsupported(format!(
                "unsupported chroma conversion: {} -> {}",
                fmt_in.i_chroma, fmt_out.i_chroma
            )));
        }

        let mut dst = Picture::new_from_format(*fmt_out)?;
        dst.copy_properties(src);

        let src_w = fmt_in.i_width;
        let src_h = fmt_in.i_height;
        let dst_w = fmt_out.i_width;
        let dst_h = fmt_out.i_height;

        if fmt_in.i_chroma == fmt_out.i_chroma && src_w == dst_w && src_h == dst_h {
            dst.copy_pixels(src);
            return Ok(dst);
        }

        if fmt_out.i_chroma == VLC_CODEC_RGB24 || fmt_out.i_chroma == VLC_CODEC_RGB32 {
            let bpp = if fmt_out.i_chroma == VLC_CODEC_RGB24 { 3 } else { 4 };
            let stride = dst.p[0].i_pitch.max(0) as usize;
            for dy in 0..dst_h {
                let sy = (dy as u64 * src_h as u64 / dst_h as u64) as u32;
                for dx in 0..dst_w {
                    let sx = (dx as u64 * src_w as u64 / dst_w as u64) as u32;
                    let (r, g, b) = Self::sample_rgb(src, fmt_in.i_chroma, sx, sy);
                    let off = (dy as usize) * stride + (dx as usize) * bpp;
                    if off + bpp <= dst.p[0].p_pixels.len() {
                        dst.p[0].p_pixels[off] = r;
                        dst.p[0].p_pixels[off + 1] = g;
                        dst.p[0].p_pixels[off + 2] = b;
                        if bpp == 4 {
                            dst.p[0].p_pixels[off + 3] = 255;
                        }
                    }
                }
            }
            return Ok(dst);
        }

        // Destination is I420.
        if fmt_in.i_chroma == VLC_CODEC_I420 && src.p.len() >= 3 && dst.p.len() >= 3 {
            // Fast path: scale I420 planes directly so Y/U/V values stay exact when unscaled/scaled.
            let y_src_stride = src.p[0].i_pitch.max(0) as usize;
            let y_dst_stride = dst.p[0].i_pitch.max(0) as usize;
            for dy in 0..dst_h {
                let sy = (dy as u64 * src_h as u64 / dst_h as u64) as usize;
                for dx in 0..dst_w {
                    let sx = (dx as u64 * src_w as u64 / dst_w as u64) as usize;
                    if let Some(&v) = src.p[0].p_pixels.get(sy * y_src_stride + sx) {
                        if let Some(cell) = dst.p[0].p_pixels.get_mut((dy as usize) * y_dst_stride + (dx as usize)) {
                            *cell = v;
                        }
                    }
                }
            }
            let cw_dst = (dst_w + 1) / 2;
            let ch_dst = (dst_h + 1) / 2;
            let cw_src = (src_w + 1) / 2;
            let ch_src = (src_h + 1) / 2;
            for plane_idx in 1..=2 {
                let s_stride = src.p[plane_idx].i_pitch.max(0) as usize;
                let d_stride = dst.p[plane_idx].i_pitch.max(0) as usize;
                for dy in 0..ch_dst {
                    let sy = (dy as u64 * ch_src as u64 / ch_dst as u64) as usize;
                    for dx in 0..cw_dst {
                        let sx = (dx as u64 * cw_src as u64 / cw_dst as u64) as usize;
                        if let Some(&v) = src.p[plane_idx].p_pixels.get(sy * s_stride + sx) {
                            if let Some(cell) = dst.p[plane_idx].p_pixels.get_mut((dy as usize) * d_stride + (dx as usize)) {
                                *cell = v;
                            }
                        }
                    }
                }
            }
            return Ok(dst);
        }

        // RGB -> I420 (BT.601)
        let y_stride = dst.p[0].i_pitch.max(0) as usize;
        let u_stride = dst.p[1].i_pitch.max(0) as usize;
        let v_stride = dst.p[2].i_pitch.max(0) as usize;
        for dy in 0..dst_h {
            let sy = (dy as u64 * src_h as u64 / dst_h as u64) as u32;
            for dx in 0..dst_w {
                let sx = (dx as u64 * src_w as u64 / dst_w as u64) as u32;
                let (r, g, b) = Self::sample_rgb(src, fmt_in.i_chroma, sx, sy);
                let (ri, gi, bi) = (r as i32, g as i32, b as i32);
                let y_val = ((66 * ri + 129 * gi + 25 * bi + 128) >> 8) + 16;
                let y_off = (dy as usize) * y_stride + (dx as usize);
                if y_off < dst.p[0].p_pixels.len() {
                    dst.p[0].p_pixels[y_off] = Self::clamp_u8(y_val);
                }
                if dy % 2 == 0 && dx % 2 == 0 {
                    let u_val = ((-38 * ri - 74 * gi + 112 * bi + 128) >> 8) + 128;
                    let v_val = ((112 * ri - 94 * gi - 18 * bi + 128) >> 8) + 128;
                    let uvx = (dx / 2) as usize;
                    let uvy = (dy / 2) as usize;
                    let u_off = uvy * u_stride + uvx;
                    let v_off = uvy * v_stride + uvx;
                    if u_off < dst.p[1].p_pixels.len() {
                        dst.p[1].p_pixels[u_off] = Self::clamp_u8(u_val);
                    }
                    if v_off < dst.p[2].p_pixels.len() {
                        dst.p[2].p_pixels[v_off] = Self::clamp_u8(v_val);
                    }
                }
            }
        }

        Ok(dst)
    }
}

/// Configuration for `OpencvWrapperFilter`.
#[derive(Debug, Clone, PartialEq)]
pub struct OpencvWrapperConfig {
    pub scale: f32,
    pub chroma: InternalChroma,
    pub output: WrapperOutput,
    pub filter_name: String,
}

impl Default for OpencvWrapperConfig {
    fn default() -> Self {
        Self {
            scale: OPENCV_SCALE_DEFAULT,
            chroma: InternalChroma::CInput,
            output: WrapperOutput::VInput,
            filter_name: "none".to_string(),
        }
    }
}

impl OpencvWrapperConfig {
    /// Parses configuration variables from VLC variable map (`var_Inherit*` semantics in `Create()`).
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> Self {
        let chroma_str = match vars.get(CFG_OPENCV_CHROMA) {
            Some(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        };
        let output_str = match vars.get(CFG_OPENCV_OUTPUT) {
            Some(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        };
        let filter_name = match vars.get(CFG_OPENCV_FILTER_NAME) {
            Some(VlcValue::String(s)) => s.clone(),
            _ => "none".to_string(),
        };
        let scale = match vars.get(CFG_OPENCV_SCALE) {
            Some(VlcValue::Float(f)) => *f,
            _ => OPENCV_SCALE_DEFAULT,
        };

        Self {
            scale,
            chroma: InternalChroma::from_config_str(chroma_str),
            output: WrapperOutput::from_config_str(output_str),
            filter_name,
        }
    }
}

/// OpenCV video filter wrapper state (`filter_sys_t` + `filter_t` operations).
pub struct OpencvWrapperFilter {
    image_converter: Box<dyn ImageConverter>,
    cv_image_size: usize,
    proc_image: Option<Picture>,
    to_be_freed: bool,
    scale: f32,
    wrapper_output: WrapperOutput,
    internal_chroma: InternalChroma,
    cv_images: [Option<IplImage>; VOUT_MAX_PLANES],
    opencv_filter: Box<dyn InternalOpenCvFilter>,
    hacked_pic: Picture,
}

impl fmt::Debug for OpencvWrapperFilter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpencvWrapperFilter")
            .field("cv_image_size", &self.cv_image_size)
            .field("has_proc_image", &self.proc_image.is_some())
            .field("to_be_freed", &self.to_be_freed)
            .field("scale", &self.scale)
            .field("wrapper_output", &self.wrapper_output)
            .field("internal_chroma", &self.internal_chroma)
            .field("opencv_filter", &self.opencv_filter.name())
            .finish()
    }
}

impl OpencvWrapperFilter {
    /// Allocates and initializes the wrapper (`Create`).
    ///
    /// Returns `VlcError::NotFound` (`VLC_ENOENT`) if no internal OpenCV filter plugin
    /// could be opened (`!p_sys->p_opencv->p_module`).
    pub fn create(
        config: OpencvWrapperConfig,
        opencv_filter: Option<Box<dyn InternalOpenCvFilter>>,
        image_converter: Option<Box<dyn ImageConverter>>,
    ) -> VlcResult<Self> {
        let Some(opencv_filter) = opencv_filter else {
            return Err(VlcError::NotFound(format!(
                "can't open internal opencv filter: {}",
                config.filter_name
            )));
        };

        if !config.scale.is_finite() || config.scale <= 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid opencv-scale: {}",
                config.scale
            )));
        }

        Ok(Self {
            image_converter: image_converter.unwrap_or_else(|| Box::new(DefaultImageConverter)),
            cv_image_size: 0,
            proc_image: None,
            to_be_freed: false,
            scale: config.scale,
            wrapper_output: config.output,
            internal_chroma: config.chroma,
            cv_images: Default::default(),
            opencv_filter,
            hacked_pic: Picture::default(),
        })
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    pub fn wrapper_output(&self) -> WrapperOutput {
        self.wrapper_output
    }

    pub fn internal_chroma(&self) -> InternalChroma {
        self.internal_chroma
    }

    pub fn cv_image_size(&self) -> usize {
        self.cv_image_size
    }

    pub fn hacked_pic(&self) -> &Picture {
        &self.hacked_pic
    }

    /// Releases OpenCV image headers and any temporary converted picture (`ReleaseImages`).
    pub fn release_images(&mut self) {
        for slot in &mut self.cv_images {
            *slot = None;
        }
        self.cv_image_size = 0;
        if self.to_be_freed {
            self.proc_image = None;
            self.to_be_freed = false;
        }
    }

    /// Converts an input `Picture` into per-plane `IplImage` headers (`VlcPictureToIplImage`).
    pub fn vlc_picture_to_ipl_image(&mut self, input: &Picture) -> VlcResult<()> {
        let mut fmt_out = VideoFormat::default();

        let proc_pic = if (self.scale - 1.0).abs() > f32::EPSILON
            || self.internal_chroma != InternalChroma::CInput
        {
            fmt_out = input.format;
            fmt_out.i_width = ((input.format.i_width as f32) * self.scale).max(1.0) as u32;
            fmt_out.i_height = ((input.format.i_height as f32) * self.scale).max(1.0) as u32;
            fmt_out.i_visible_width = fmt_out.i_width;
            fmt_out.i_visible_height = fmt_out.i_height;

            if self.internal_chroma == InternalChroma::Rgb {
                fmt_out.i_chroma = VLC_CODEC_RGB24;
            } else if self.internal_chroma == InternalChroma::Grey {
                fmt_out.i_chroma = VLC_CODEC_I420;
            }

            self.image_converter
                .convert(input, &input.format, &fmt_out)?
        } else {
            let mut copy_pic = Picture::new_from_format(input.format)?;
            copy_pic.copy_from(input);
            copy_pic
        };

        let planes = proc_pic.i_planes().min(VOUT_MAX_PLANES);
        self.cv_image_size = planes;

        for (i, slot) in self.cv_images.iter_mut().take(planes).enumerate() {
            let plane = &proc_pic.p[i];
            if plane.i_pixel_pitch == 0 {
                return Err(VlcError::InvalidArg("plane has zero pixel pitch".into()));
            }
            let sz = cv_size(
                (plane.i_visible_pitch / plane.i_pixel_pitch).abs(),
                plane.i_visible_lines.abs(),
            );
            let mut img = IplImage::create_header(sz, IPL_DEPTH_8U, plane.i_pixel_pitch)?;
            img.set_data(&plane.p_pixels, plane.i_pitch)?;
            *slot = Some(img);
        }

        self.hacked_pic.p.resize_with(planes, Plane::default);
        self.hacked_pic.format.i_chroma = fmt_out.i_chroma;
        self.proc_image = Some(proc_pic);
        self.to_be_freed = true;

        Ok(())
    }

    /// Runs the wrapper on one input picture (`Filter`).
    ///
    /// Returns `Ok(Some(outpic))` when `wrapper_output` is `VInput` or `Processed`,
    /// or `Ok(None)` when `wrapper_output` is `None`.
    pub fn filter(&mut self, pic: Picture) -> VlcResult<Option<Picture>> {
        let mut outpic = Picture::new_from_format(pic.format)?;

        if self.wrapper_output == WrapperOutput::VInput {
            outpic.copy_from(&pic);
        }

        self.vlc_picture_to_ipl_image(&pic)?;

        // Collect active IplImage headers, invoke internal filter, and sync pixel edits back
        // into `proc_image` (mirroring C++ aliasing via `cvSetData`).
        let count = self.cv_image_size.min(VOUT_MAX_PLANES);
        let mut active: Vec<IplImage> = self.cv_images[..count]
            .iter()
            .filter_map(|opt| opt.clone())
            .collect();

        let filter_fmt = self
            .proc_image
            .as_ref()
            .map(|p| p.format)
            .unwrap_or(pic.format);

        if let Err(err) = self.opencv_filter.filter_images(&mut active, &filter_fmt) {
            self.release_images();
            return Err(err);
        }

        if let Some(proc_pic) = self.proc_image.as_mut() {
            for (i, img) in active.into_iter().enumerate() {
                if let Some(plane) = proc_pic.p.get_mut(i) {
                    let copy_len = plane.p_pixels.len().min(img.image_data.len());
                    plane.p_pixels[..copy_len].copy_from_slice(&img.image_data[..copy_len]);
                }
                if i < self.cv_images.len() {
                    self.cv_images[i] = Some(img);
                }
            }
        }

        let mut output_failed = false;
        if self.wrapper_output == WrapperOutput::Processed {
            if let Some(proc_pic) = self.proc_image.as_ref() {
                if proc_pic.i_planes() > 0 && self.internal_chroma != InternalChroma::CInput {
                    let fmt_out = pic.format;
                    match self
                        .image_converter
                        .convert(proc_pic, &proc_pic.format, &fmt_out)
                    {
                        Ok(tmp) => {
                            outpic.copy_pixels(&tmp);
                            outpic.copy_properties(&tmp);
                        }
                        Err(_) => {
                            output_failed = true;
                        }
                    }
                } else if self.internal_chroma == InternalChroma::CInput {
                    outpic.copy_pixels(proc_pic);
                    outpic.copy_properties(proc_pic);
                }
            }
        }

        self.release_images();

        if output_failed {
            return Ok(None);
        }

        if self.wrapper_output != WrapperOutput::None {
            Ok(Some(outpic))
        } else {
            Ok(None)
        }
    }

    /// Destroys the wrapper and releases held images (`Destroy`).
    pub fn destroy(mut self) {
        self.release_images();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    struct TestInvertFilter {
        recorded_dims: Arc<Mutex<Vec<(i32, i32, i32)>>>,
    }

    impl TestInvertFilter {
        fn new() -> (Self, Arc<Mutex<Vec<(i32, i32, i32)>>>) {
            let recorded_dims = Arc::new(Mutex::new(Vec::new()));
            (
                Self {
                    recorded_dims: Arc::clone(&recorded_dims),
                },
                recorded_dims,
            )
        }
    }

    impl InternalOpenCvFilter for TestInvertFilter {
        fn name(&self) -> &str {
            "test_invert"
        }

        fn filter_images(
            &mut self,
            images: &mut [IplImage],
            _format: &VideoFormat,
        ) -> VlcResult<()> {
            let mut guard = self.recorded_dims.lock().expect("lock poisoned");
            guard.clear();
            for img in images {
                guard.push((img.width, img.height, img.depth));
                for b in &mut img.image_data {
                    *b = 255u8.saturating_sub(*b);
                }
            }
            Ok(())
        }
    }

    #[test]
    fn test_config_parsing_and_missing_internal_filter() {
        let mut vars = HashMap::new();
        vars.insert(
            CFG_OPENCV_CHROMA.to_string(),
            VlcValue::String("RGB32".to_string()),
        );
        vars.insert(
            CFG_OPENCV_OUTPUT.to_string(),
            VlcValue::String("processed".to_string()),
        );
        vars.insert(CFG_OPENCV_SCALE.to_string(), VlcValue::Float(0.5));
        vars.insert(
            CFG_OPENCV_FILTER_NAME.to_string(),
            VlcValue::String("facedetect".to_string()),
        );

        let cfg = OpencvWrapperConfig::from_vars(&vars);
        assert_eq!(cfg.chroma, InternalChroma::Rgb);
        assert_eq!(cfg.output, WrapperOutput::Processed);
        assert!((cfg.scale - 0.5).abs() < f32::EPSILON);
        assert_eq!(cfg.filter_name, "facedetect");

        // Unknown/missing values fall back to upstream defaults: Grey and VInput.
        assert_eq!(InternalChroma::from_config_str(Some("bad")), InternalChroma::Grey);
        assert_eq!(InternalChroma::from_config_str(None), InternalChroma::Grey);
        assert_eq!(WrapperOutput::from_config_str(Some("bad")), WrapperOutput::VInput);
        assert_eq!(WrapperOutput::from_config_str(None), WrapperOutput::VInput);

        let err = OpencvWrapperFilter::create(cfg, None, None).unwrap_err();
        assert!(matches!(err, VlcError::NotFound(_)));
    }

    #[test]
    fn test_filter_vinput_scales_internal_and_preserves_output() {
        let cfg = OpencvWrapperConfig {
            scale: 0.5,
            chroma: InternalChroma::Grey,
            output: WrapperOutput::VInput,
            filter_name: "test_invert".to_string(),
        };
        let (flt, recorded_dims) = TestInvertFilter::new();
        let mut wrapper =
            OpencvWrapperFilter::create(cfg, Some(Box::new(flt)), None)
                .expect("wrapper create");

        let fmt = VideoFormat::new(VLC_CODEC_I420, 8, 4);
        let mut pic = Picture::new_from_format(fmt).expect("new picture");
        pic.date = vlc_tick_from_ms(42);
        for (idx, px) in pic.p[0].p_pixels.iter_mut().enumerate() {
            *px = (idx as u8).wrapping_mul(7);
        }
        let expected_y = pic.p[0].p_pixels.clone();

        let out = wrapper
            .filter(pic)
            .expect("filter ok")
            .expect("VInput returns output picture");

        assert_eq!(out.date, vlc_tick_from_ms(42));
        assert_eq!(out.p[0].p_pixels, expected_y);
        assert_eq!(wrapper.cv_image_size(), 0);
        assert_eq!(wrapper.hacked_pic().format.i_chroma, VLC_CODEC_I420);
        assert_eq!(wrapper.hacked_pic().p.len(), 3);
        let dims = recorded_dims.lock().expect("lock").clone();
        assert_eq!(
            dims,
            vec![(4, 2, IPL_DEPTH_8U), (2, 1, IPL_DEPTH_8U), (2, 1, IPL_DEPTH_8U)]
        );
    }

    #[test]
    fn test_filter_processed_rgb24_roundtrip_and_cinput() {
        // CInput + Processed: direct pixel modification without chroma conversion.
        let cfg = OpencvWrapperConfig {
            scale: 1.0,
            chroma: InternalChroma::CInput,
            output: WrapperOutput::Processed,
            filter_name: "test_invert".to_string(),
        };
        let (flt, _) = TestInvertFilter::new();
        let mut wrapper =
            OpencvWrapperFilter::create(cfg, Some(Box::new(flt)), None)
                .expect("wrapper create");

        let fmt = VideoFormat::new(VLC_CODEC_RGB24, 4, 2);
        let mut pic = Picture::new_from_format(fmt).expect("new picture");
        pic.p[0].p_pixels.fill(10);

        let out = wrapper
            .filter(pic)
            .expect("filter ok")
            .expect("Processed returns output picture");
        assert!(out.p[0].p_pixels.iter().all(|&b| b == 245));

        // Rgb + Processed: converts I420 -> RV24, inverts, and converts back to I420.
        let cfg_rgb = OpencvWrapperConfig {
            scale: 1.0,
            chroma: InternalChroma::Rgb,
            output: WrapperOutput::Processed,
            filter_name: "test_invert".to_string(),
        };
        let (flt_rgb, _) = TestInvertFilter::new();
        let mut wrapper_rgb =
            OpencvWrapperFilter::create(cfg_rgb, Some(Box::new(flt_rgb)), None)
                .expect("wrapper create");
        let fmt_yuv = VideoFormat::new(VLC_CODEC_I420, 4, 4);
        let mut yuv_pic = Picture::new_from_format(fmt_yuv).expect("new yuv picture");
        yuv_pic.p[0].p_pixels.fill(235);
        yuv_pic.p[1].p_pixels.fill(128);
        yuv_pic.p[2].p_pixels.fill(128);

        let out_yuv = wrapper_rgb
            .filter(yuv_pic)
            .expect("filter ok")
            .expect("Processed RGB->YUV returns picture");
        // Inverting near-white (~255,255,255) produces near-black (~0,0,0 -> Y ~ 16).
        assert!(out_yuv.p[0].p_pixels.iter().all(|&y| y <= 24));
    }

    #[test]
    fn test_filter_none_output_returns_none() {
        let cfg = OpencvWrapperConfig {
            scale: 1.0,
            chroma: InternalChroma::CInput,
            output: WrapperOutput::None,
            filter_name: "test_invert".to_string(),
        };
        let (flt, _) = TestInvertFilter::new();
        let mut wrapper =
            OpencvWrapperFilter::create(cfg, Some(Box::new(flt)), None)
                .expect("wrapper create");

        let pic = Picture::new_from_format(VideoFormat::new(VLC_CODEC_I420, 4, 4)).unwrap();
        let out = wrapper.filter(pic).expect("filter ok");
        assert!(out.is_none());
        wrapper.destroy();
    }
}
