//! Pure-Rust port of `videolan/vlc` `modules/hw/vdpau/adjust.c`
//! ("VDPAU colour adjust video filter").
//!
//! Upstream copyright and license provenance:
//! - Copyright (C) 2013 Rémi Denis-Courmont
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later).

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::prelude::*;

/// FourCC for VDPAU video surface chroma (`VLC_FOURCC('V','D','V','Y')`).
pub const VLC_CODEC_VDPAU_VIDEO: VlcFourcc = VlcFourcc::from_bytes(*b"VDVY");

/// Module subcategory for video filters (`SUBCAT_VIDEO_VFILTER`).
pub const SUBCAT_VIDEO_VFILTER: i32 = 303;

/// Upstream module description (`N_("VDPAU adjust video filter")`).
pub const MODULE_DESCRIPTION: &str = "VDPAU adjust video filter";

/// Upstream module shortcut (`add_shortcut("adjust")`).
pub const MODULE_SHORTCUT: &str = "adjust";

/// Supported filter chain configuration option names.
pub const OPTIONS: [&str; 4] = ["brightness", "contrast", "saturation", "hue"];

/// VDPAU `VdpProcamp` struct version constant.
pub const VDP_PROCAMP_VERSION: u32 = 0;

/// Thread-safe atomic `f32` backed by `AtomicU32` (mirrors C11 `_Atomic float`).
#[derive(Debug, Default)]
pub struct AtomicF32 {
    bits: AtomicU32,
}

impl AtomicF32 {
    /// Creates a new atomic float initialized with `value`.
    pub fn new(value: f32) -> Self {
        Self {
            bits: AtomicU32::new(value.to_bits()),
        }
    }

    /// Loads the current float value with `Ordering::Relaxed`.
    pub fn load_relaxed(&self) -> f32 {
        f32::from_bits(self.bits.load(Ordering::Relaxed))
    }

    /// Stores a new float value with `Ordering::Relaxed`.
    pub fn store_relaxed(&self, value: f32) {
        self.bits.store(value.to_bits(), Ordering::Relaxed);
    }
}

/// VDPAU colour adjustment parameters (`VdpProcamp`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VdpProcamp {
    pub struct_version: u32,
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub hue: f32,
}

impl Default for VdpProcamp {
    fn default() -> Self {
        Self {
            struct_version: VDP_PROCAMP_VERSION,
            brightness: 0.0,
            contrast: 1.0,
            saturation: 1.0,
            hue: 0.0,
        }
    }
}

/// Per-field VDPAU video context attached to a decoded picture (`vlc_vdp_video_field_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcVdpVideoField {
    pub procamp: VdpProcamp,
    pub sharpen: f32,
}

/// Minimal VLC picture representation carrying an optional VDPAU field context (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPicture {
    pub frame: VlcFrame,
    pub context: Option<VlcVdpVideoField>,
}

impl VlcPicture {
    /// Creates a picture with raw frame metadata and an optional VDPAU video field context.
    pub fn new(frame: VlcFrame, context: Option<VlcVdpVideoField>) -> Self {
        Self { frame, context }
    }

    /// Creates a picture backed by a default `VlcFrame` and the given VDPAU field context.
    pub fn with_vdpau_field(field: VlcVdpVideoField) -> Self {
        Self {
            frame: VlcFrame::new(Vec::new()),
            context: Some(field),
        }
    }
}

/// Video context discriminator (`enum vlc_video_context_type`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VlcVideoContextType {
    Vdpau,
    Other(String),
}

/// Minimal VLC video context (`vlc_video_context`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcVideoContext {
    pub ctx_type: VlcVideoContextType,
}

impl VlcVideoContext {
    /// Creates a VDPAU video context (`VLC_VIDEO_CONTEXT_VDPAU`).
    pub fn vdpau() -> Self {
        Self {
            ctx_type: VlcVideoContextType::Vdpau,
        }
    }

    /// Returns the type of this video context (`vlc_video_context_GetType`).
    pub fn get_type(&self) -> &VlcVideoContextType {
        &self.ctx_type
    }
}

/// Video elementary-stream format descriptor (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub sar: VlcRational,
    pub i_orientation: u8,
}

impl VideoFormat {
    /// Constructs a VDPAU video format with 1:1 sample aspect ratio.
    pub fn new_vdpau(width: u32, height: u32) -> Self {
        Self {
            i_chroma: VLC_CODEC_VDPAU_VIDEO,
            i_width: width,
            i_height: height,
            i_visible_width: width,
            i_visible_height: height,
            i_x_offset: 0,
            i_y_offset: 0,
            sar: VlcRational::new(1, 1),
            i_orientation: 0,
        }
    }

    /// Checks whether two video formats are compatible (`video_format_IsSimilar`).
    pub fn is_similar(&self, other: &Self) -> bool {
        self.i_chroma == other.i_chroma
            && self.i_width == other.i_width
            && self.i_height == other.i_height
            && self.i_visible_width == other.i_visible_width
            && self.i_visible_height == other.i_visible_height
            && self.i_x_offset == other.i_x_offset
            && self.i_y_offset == other.i_y_offset
            && self.sar == other.sar
            && self.i_orientation == other.i_orientation
    }
}

/// Internal filter state (`filter_sys_t`).
#[derive(Debug)]
pub struct FilterSys {
    pub brightness: AtomicF32,
    pub contrast: AtomicF32,
    pub saturation: AtomicF32,
    pub hue: AtomicF32,
}

impl FilterSys {
    /// Allocates and initializes filter state with converted VDPAU values.
    pub fn new(brightness: f32, contrast: f32, saturation: f32, hue: f32) -> Self {
        Self {
            brightness: AtomicF32::new(brightness),
            contrast: AtomicF32::new(contrast),
            saturation: AtomicF32::new(saturation),
            hue: AtomicF32::new(hue),
        }
    }
}

/// Converts VLC brightness (`[0.0, 2.0]`, neutral `1.0`) to VDPAU range `[-1.0, +1.0]`.
pub fn vlc_to_vdp_brightness(brightness: f32) -> f32 {
    let mut b = brightness - 1.0_f32;
    if b > 1.0_f32 {
        b = 1.0_f32;
    }
    if b < -1.0_f32 {
        b = -1.0_f32;
    }
    b
}

/// Converts VLC contrast (`[0.0, 2.0]`, neutral `1.0`) to VDPAU range `[0.0, 10.0]`.
pub fn vlc_to_vdp_contrast(contrast: f32) -> f32 {
    let mut c = contrast;
    if c > 10.0_f32 {
        c = 10.0_f32;
    }
    if c < 0.0_f32 {
        c = 0.0_f32;
    }
    c
}

/// Converts VLC saturation (`[0.0, 2.0]`, neutral `1.0`) to VDPAU range `[0.0, 10.0]`.
///
/// Matches `#define vlc_to_vdp_saturation vlc_to_vdp_contrast` in `adjust.c`.
pub fn vlc_to_vdp_saturation(saturation: f32) -> f32 {
    vlc_to_vdp_contrast(saturation)
}

/// Converts VLC hue in degrees to VDPAU hue in radians.
///
/// Matches `modff(hue / 360.f, &dummy)`, wrapping values above `0.5` by `-1.0`,
/// and scaling by `(float)(2. * M_PI)`.
pub fn vlc_to_vdp_hue(hue: f32) -> f32 {
    let mut h = (hue / 360.0_f32).fract();
    if h > 0.5_f32 {
        h -= 1.0_f32;
    }
    h * ((2.0_f64 * std::f64::consts::PI) as f32)
}

fn value_as_float(val: &VlcValue) -> VlcResult<f32> {
    match val {
        VlcValue::Float(v) => Ok(*v),
        _ => Err(VlcError::BadVar),
    }
}

/// Variable update callback for `"brightness"` (`BrightnessCallback`).
pub fn brightness_callback(atom: &AtomicF32, cur: &VlcValue) -> VlcResult<()> {
    let v = value_as_float(cur)?;
    atom.store_relaxed(vlc_to_vdp_brightness(v));
    Ok(())
}

/// Variable update callback for `"contrast"` (`ContrastCallback`).
pub fn contrast_callback(atom: &AtomicF32, cur: &VlcValue) -> VlcResult<()> {
    let v = value_as_float(cur)?;
    atom.store_relaxed(vlc_to_vdp_contrast(v));
    Ok(())
}

/// Variable update callback for `"saturation"` (`SaturationCallback`).
pub fn saturation_callback(atom: &AtomicF32, cur: &VlcValue) -> VlcResult<()> {
    let v = value_as_float(cur)?;
    atom.store_relaxed(vlc_to_vdp_saturation(v));
    Ok(())
}

/// Variable update callback for `"hue"` (`HueCallback`).
pub fn hue_callback(atom: &AtomicF32, cur: &VlcValue) -> VlcResult<()> {
    let v = value_as_float(cur)?;
    atom.store_relaxed(vlc_to_vdp_hue(v));
    Ok(())
}

/// Parses configured chain options (`config_ChainParse` + `var_CreateGetFloatCommand`).
fn parse_float_option(cfg: &HashMap<String, VlcValue>, name: &str) -> VlcResult<f32> {
    match cfg.get(name) {
        Some(val) => value_as_float(val),
        None => Ok(0.0_f32),
    }
}

/// VDPAU colour adjust video filter instance (`filter_t` + `filter_ops`).
#[derive(Debug)]
pub struct VdpauAdjustFilter {
    sys: Arc<FilterSys>,
    registered_callbacks: Vec<&'static str>,
}

impl VdpauAdjustFilter {
    /// Opens and validates a VDPAU colour adjust video filter (`Open`).
    ///
    /// Rejects non-VDPAU video contexts, non-`VDVY` input chromas, and dissimilar
    /// input/output video formats with `VlcError::Generic`.
    pub fn open(
        vctx_in: Option<&VlcVideoContext>,
        fmt_in: &VideoFormat,
        fmt_out: &VideoFormat,
        cfg: &HashMap<String, VlcValue>,
    ) -> VlcResult<Self> {
        let Some(vctx) = vctx_in else {
            return Err(VlcError::Generic("missing input video context".into()));
        };
        if *vctx.get_type() != VlcVideoContextType::Vdpau {
            return Err(VlcError::Generic("input video context is not VDPAU".into()));
        }
        if fmt_in.i_chroma != VLC_CODEC_VDPAU_VIDEO {
            return Err(VlcError::Generic("input chroma is not VLC_CODEC_VDPAU_VIDEO".into()));
        }
        if !fmt_in.is_similar(fmt_out) {
            return Err(VlcError::Generic("input and output video formats are not similar".into()));
        }

        let mut parsed = HashMap::with_capacity(OPTIONS.len());
        for &opt in &OPTIONS {
            if let Some(v) = cfg.get(opt) {
                parsed.insert(opt.to_owned(), v.clone());
            }
        }

        let brightness = vlc_to_vdp_brightness(parse_float_option(&parsed, "brightness")?);
        let contrast = vlc_to_vdp_contrast(parse_float_option(&parsed, "contrast")?);
        let saturation = vlc_to_vdp_saturation(parse_float_option(&parsed, "saturation")?);
        let hue = vlc_to_vdp_hue(parse_float_option(&parsed, "hue")?);

        let sys = Arc::new(FilterSys::new(brightness, contrast, saturation, hue));
        let registered_callbacks = vec!["brightness", "contrast", "saturation", "hue"];

        Ok(Self {
            sys,
            registered_callbacks,
        })
    }

    /// Returns a shared reference to the atomic filter state.
    pub fn sys(&self) -> &Arc<FilterSys> {
        &self.sys
    }

    /// Returns the currently registered variable callbacks in registration order.
    pub fn registered_callbacks(&self) -> &[&'static str] {
        &self.registered_callbacks
    }

    /// Applies the current atomic procamp values to `pic`'s VDPAU field context (`Adjust`).
    ///
    /// If `pic.context` is `None`, the picture is returned unmodified.
    pub fn adjust<'a>(&self, pic: &'a mut VlcPicture) -> &'a mut VlcPicture {
        let Some(field) = pic.context.as_mut() else {
            return pic;
        };

        field.procamp.brightness = self.sys.brightness.load_relaxed();
        field.procamp.contrast = self.sys.contrast.load_relaxed();
        field.procamp.saturation = self.sys.saturation.load_relaxed();
        field.procamp.hue = self.sys.hue.load_relaxed();

        pic
    }

    /// Dispatches a live VLC variable callback update (`var_TriggerCallback`).
    pub fn var_callback(&self, varname: &str, cur: &VlcValue) -> VlcResult<()> {
        if !self.registered_callbacks.contains(&varname) {
            return Err(VlcError::NoVar);
        }
        match varname {
            "brightness" => brightness_callback(&self.sys.brightness, cur),
            "contrast" => contrast_callback(&self.sys.contrast, cur),
            "saturation" => saturation_callback(&self.sys.saturation, cur),
            "hue" => hue_callback(&self.sys.hue, cur),
            _ => Err(VlcError::NoVar),
        }
    }

    /// Unregisters all callbacks in reverse order (`"hue"`, `"saturation"`, `"contrast"`,
    /// `"brightness"`) and closes the filter (`Close`).
    ///
    /// Returns the list of unregistered callback names in exact teardown order.
    pub fn close(mut self) -> Vec<&'static str> {
        let mut torn_down = Vec::with_capacity(self.registered_callbacks.len());
        while let Some(name) = self.registered_callbacks.pop() {
            torn_down.push(name);
        }
        torn_down
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brightness_contrast_saturation_clamping() {
        assert_eq!(vlc_to_vdp_brightness(1.0), 0.0);
        assert_eq!(vlc_to_vdp_brightness(0.0), -1.0);
        assert_eq!(vlc_to_vdp_brightness(2.0), 1.0);
        assert_eq!(vlc_to_vdp_brightness(-5.0), -1.0);
        assert_eq!(vlc_to_vdp_brightness(10.0), 1.0);

        assert_eq!(vlc_to_vdp_contrast(-1.0), 0.0);
        assert_eq!(vlc_to_vdp_contrast(1.5), 1.5);
        assert_eq!(vlc_to_vdp_contrast(10.0), 10.0);
        assert_eq!(vlc_to_vdp_contrast(25.0), 10.0);

        assert_eq!(vlc_to_vdp_saturation(-0.5), 0.0);
        assert_eq!(vlc_to_vdp_saturation(3.25), 3.25);
        assert_eq!(vlc_to_vdp_saturation(12.0), 10.0);
    }

    #[test]
    fn hue_conversion_wraps_to_radians() {
        let pi = std::f64::consts::PI as f32;
        assert!((vlc_to_vdp_hue(0.0) - 0.0).abs() < 1e-6);
        assert!((vlc_to_vdp_hue(360.0) - 0.0).abs() < 1e-6);
        assert!((vlc_to_vdp_hue(180.0) - pi).abs() < 1e-5);
        assert!((vlc_to_vdp_hue(270.0) - (-pi * 0.5)).abs() < 1e-5);
        assert!((vlc_to_vdp_hue(-90.0) - (-pi * 0.5)).abs() < 1e-5);
    }

    #[test]
    fn open_validates_vdpau_context_chroma_and_format_similarity() {
        let fmt_in = VideoFormat::new_vdpau(1920, 1080);
        let fmt_out = VideoFormat::new_vdpau(1920, 1080);
        let vctx = VlcVideoContext::vdpau();
        let cfg = HashMap::new();

        assert!(VdpauAdjustFilter::open(None, &fmt_in, &fmt_out, &cfg).is_err());

        let non_vdpau = VlcVideoContext {
            ctx_type: VlcVideoContextType::Other("vaapi".into()),
        };
        assert!(VdpauAdjustFilter::open(Some(&non_vdpau), &fmt_in, &fmt_out, &cfg).is_err());

        let mut bad_chroma = fmt_in.clone();
        bad_chroma.i_chroma = VlcFourcc::from_bytes(*b"I420");
        assert!(VdpauAdjustFilter::open(Some(&vctx), &bad_chroma, &fmt_out, &cfg).is_err());

        let diff_out = VideoFormat::new_vdpau(1280, 720);
        assert!(VdpauAdjustFilter::open(Some(&vctx), &fmt_in, &diff_out, &cfg).is_err());
    }

    #[test]
    fn open_adjust_and_callbacks_update_picture_procamp() {
        let fmt = VideoFormat::new_vdpau(1920, 1080);
        let vctx = VlcVideoContext::vdpau();
        let mut cfg = HashMap::new();
        cfg.insert("brightness".into(), VlcValue::Float(1.25));
        cfg.insert("contrast".into(), VlcValue::Float(1.5));
        cfg.insert("saturation".into(), VlcValue::Float(0.8));
        cfg.insert("hue".into(), VlcValue::Float(90.0));

        let filter = VdpauAdjustFilter::open(Some(&vctx), &fmt, &fmt, &cfg)
            .expect("valid VDPAU filter open should succeed");

        let mut pic = VlcPicture::with_vdpau_field(VlcVdpVideoField::default());
        filter.adjust(&mut pic);

        let procamp = pic.context.as_ref().unwrap().procamp;
        assert!((procamp.brightness - 0.25).abs() < 1e-6);
        assert!((procamp.contrast - 1.5).abs() < 1e-6);
        assert!((procamp.saturation - 0.8).abs() < 1e-6);
        assert!((procamp.hue - (std::f64::consts::FRAC_PI_2 as f32)).abs() < 1e-5);

        filter
            .var_callback("brightness", &VlcValue::Float(0.5))
            .unwrap();
        filter
            .var_callback("contrast", &VlcValue::Float(20.0))
            .unwrap();
        filter
            .var_callback("saturation", &VlcValue::Float(-1.0))
            .unwrap();
        filter
            .var_callback("hue", &VlcValue::Float(270.0))
            .unwrap();
        assert_eq!(
            filter.var_callback("brightness", &VlcValue::Int(1)),
            Err(VlcError::BadVar)
        );

        filter.adjust(&mut pic);
        let procamp = pic.context.as_ref().unwrap().procamp;
        assert!((procamp.brightness - (-0.5)).abs() < 1e-6);
        assert!((procamp.contrast - 10.0).abs() < 1e-6);
        assert!((procamp.saturation - 0.0).abs() < 1e-6);
        assert!((procamp.hue - (-(std::f64::consts::FRAC_PI_2 as f32))).abs() < 1e-5);

        // Missing picture context is a safe no-op.
        let mut empty_pic = VlcPicture::new(VlcFrame::new(Vec::new()), None);
        filter.adjust(&mut empty_pic);
        assert!(empty_pic.context.is_none());
    }

    #[test]
    fn close_unregisters_callbacks_in_reverse_order() {
        let fmt = VideoFormat::new_vdpau(640, 480);
        let vctx = VlcVideoContext::vdpau();
        let filter = VdpauAdjustFilter::open(Some(&vctx), &fmt, &fmt, &HashMap::new()).unwrap();
        assert_eq!(
            filter.registered_callbacks(),
            &["brightness", "contrast", "saturation", "hue"]
        );
        let torn_down = filter.close();
        assert_eq!(
            torn_down,
            vec!["hue", "saturation", "contrast", "brightness"]
        );
    }
}
