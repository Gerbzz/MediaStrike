//! Pure-Rust port of `videolan/vlc` `modules/video_filter/canvas.c`.
//!
//! Canvas video filter: automatically resizes and pads (or crops) a video
//! stream to fit within configured canvas dimensions while preserving aspect
//! ratio.
//!
//! # Upstream Provenance
//! - File: `modules/video_filter/canvas.c` (~413 LOC)
//! - Copyright (C) 2008 VLC authors and VideoLAN
//! - Author: Antoine Cellerier <dionoea at videolan dot org>
//! - License: GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//!   (GPL-2.0-or-later)

use std::fmt;

use crate::prelude::{
    EsCategory, VlcError, VlcFourcc, VlcFrame, VlcRational, VlcResult, VlcValue,
};

/// Scale factor used internally by VLC vout for picture aspect ratios
/// (`VOUT_ASPECT_FACTOR` in `include/vlc_config.h`).
pub const VOUT_ASPECT_FACTOR: u32 = 432_000;

/// Configuration option prefix (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "canvas-";

/// Module short name.
pub const MODULE_SHORTNAME: &str = "Canvas";
/// Module description.
pub const MODULE_DESCRIPTION: &str = "Canvas video filter";
/// Module help text.
pub const CANVAS_HELP: &str = "Automatically resize and pad a video";

pub const WIDTH_TEXT: &str = "Output width";
pub const WIDTH_LONGTEXT: &str = "Output (canvas) image width";
pub const HEIGHT_TEXT: &str = "Output height";
pub const HEIGHT_LONGTEXT: &str = "Output (canvas) image height";
pub const ASPECT_TEXT: &str = "Output picture aspect ratio";
pub const ASPECT_LONGTEXT: &str =
    "Set the canvas' picture aspect ratio. \
     If omitted, the canvas is assumed to have the same SAR as the input.";
pub const PADD_TEXT: &str = "Pad video";
pub const PADD_LONGTEXT: &str =
    "If enabled, video will be padded to fit in canvas after scaling. \
     Otherwise, video will be cropped to fix in canvas after scaling.";

/// Filter chain option keys (`ppsz_filter_options`).
pub const FILTER_OPTIONS: [&str; 4] = ["width", "height", "aspect", "padd"];

/// Video format subset mirrored from `video_format_t` / `es_format_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub category: EsCategory,
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar_num: u32,
    pub sar_den: u32,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            x_offset: 0,
            y_offset: 0,
            sar_num: 1,
            sar_den: 1,
        }
    }
}

impl VideoFormat {
    /// Creates a new `VideoFormat` with matching coded and visible dimensions.
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            category: EsCategory::Video,
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            x_offset: 0,
            y_offset: 0,
            sar_num: 1,
            sar_den: 1,
        }
    }

    /// Returns the sample aspect ratio as a `VlcRational`.
    pub fn sar(&self) -> VlcRational {
        VlcRational::new(self.sar_num, self.sar_den)
    }

    /// Mirrors `video_format_IsSameChroma`.
    pub fn is_same_chroma(&self, other: &Self) -> bool {
        self.chroma == other.chroma
    }
}

/// Picture container pairing a `VideoFormat` with a `VlcFrame` payload.
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasPicture {
    pub format: VideoFormat,
    pub frame: VlcFrame,
}

impl CanvasPicture {
    /// Creates a new picture from format and raw pixel payload.
    pub fn new(format: VideoFormat, data: Vec<u8>) -> Self {
        Self {
            format,
            frame: VlcFrame::new(data),
        }
    }
}

/// Configuration parameters for the `canvas` video filter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanvasConfig {
    /// Output (canvas) image width (`canvas-width`, must be positive and even).
    pub width: u32,
    /// Output (canvas) image height (`canvas-height`, must be positive and even).
    pub height: u32,
    /// Optional output picture aspect ratio string (`canvas-aspect`, e.g. `"16:9"`).
    pub aspect: Option<String>,
    /// Pad video to fit in canvas after scaling; crop if `false` (`canvas-padd`).
    pub padd: bool,
}

impl Default for CanvasConfig {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            aspect: None,
            padd: true,
        }
    }
}

impl CanvasConfig {
    /// Builds a `CanvasConfig` from a slice of `(key, VlcValue)` pairs,
    /// supporting both unprefixed (`"width"`) and prefixed (`"canvas-width"`) keys.
    pub fn from_options<'a, I>(opts: I) -> VlcResult<Self>
    where
        I: IntoIterator<Item = (&'a str, &'a VlcValue)>,
    {
        let mut cfg = Self::default();
        for (raw_key, val) in opts {
            let key = raw_key.strip_prefix(CFG_PREFIX).unwrap_or(raw_key);
            match key {
                "width" => match val {
                    VlcValue::Int(v) if *v >= 0 && *v <= i32::MAX as i64 => {
                        cfg.width = *v as u32;
                    }
                    VlcValue::Int(v) => {
                        return Err(VlcError::InvalidArg(format!(
                            "canvas-width out of range: {v}"
                        )));
                    }
                    _ => return Err(VlcError::BadVar),
                },
                "height" => match val {
                    VlcValue::Int(v) if *v >= 0 && *v <= i32::MAX as i64 => {
                        cfg.height = *v as u32;
                    }
                    VlcValue::Int(v) => {
                        return Err(VlcError::InvalidArg(format!(
                            "canvas-height out of range: {v}"
                        )));
                    }
                    _ => return Err(VlcError::BadVar),
                },
                "aspect" => match val {
                    VlcValue::String(s) => {
                        if s.is_empty() {
                            cfg.aspect = None;
                        } else {
                            cfg.aspect = Some(s.clone());
                        }
                    }
                    VlcValue::Void => cfg.aspect = None,
                    _ => return Err(VlcError::BadVar),
                },
                "padd" => match val {
                    VlcValue::Bool(b) => cfg.padd = *b,
                    _ => return Err(VlcError::BadVar),
                },
                _ => {}
            }
        }
        Ok(cfg)
    }
}

/// Cropping or padding parameters synthesized for the `croppadd` filter stage.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum CropPadSpec {
    None,
    PaddHorizontal { left: u32, right: u32 },
    PaddVertical { top: u32, bottom: u32 },
    CropHorizontal { left: u32, right: u32 },
    CropVertical { top: u32, bottom: u32 },
}

impl CropPadSpec {
    /// Formats the VLC filter chain string accepted by `filter_chain_AppendFromString`.
    pub fn to_filter_string(self) -> Option<String> {
        match self {
            Self::None => None,
            Self::PaddHorizontal { left, right } => {
                Some(format!("croppadd{{paddleft={left},paddright={right}}}"))
            }
            Self::PaddVertical { top, bottom } => {
                Some(format!("croppadd{{paddtop={top},paddbottom={bottom}}}"))
            }
            Self::CropHorizontal { left, right } => {
                Some(format!("croppadd{{cropleft={left},cropright={right}}}"))
            }
            Self::CropVertical { top, bottom } => {
                Some(format!("croppadd{{croptop={top},cropbottom={bottom}}}"))
            }
        }
    }
}

impl fmt::Display for CropPadSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.to_filter_string() {
            Some(s) => f.write_str(&s),
            None => f.write_str("none"),
        }
    }
}

/// Individual stage inside the internal canvas `filter_chain_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CanvasChainStage {
    ScaleConverter {
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
    },
    CropPad {
        spec: CropPadSpec,
        chain_string: String,
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
    },
}

/// Internal filter chain (`filter_chain_t`) built by `Activate`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanvasFilterChain {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub stages: Vec<CanvasChainStage>,
    pub flushed_count: u64,
}

impl CanvasFilterChain {
    /// Builds a new filter chain from input format, intermediate scaled format,
    /// and optional `CropPadSpec`.
    pub fn new(fmt_in: VideoFormat, scaled_fmt: VideoFormat, spec: CropPadSpec) -> Self {
        let mut stages = Vec::with_capacity(2);
        stages.push(CanvasChainStage::ScaleConverter {
            fmt_in: fmt_in.clone(),
            fmt_out: scaled_fmt.clone(),
        });

        let mut chain_out = scaled_fmt.clone();
        if let Some(chain_string) = spec.to_filter_string() {
            match spec {
                CropPadSpec::PaddHorizontal { left, right } => {
                    chain_out.visible_width = chain_out.visible_width.saturating_add(left + right);
                    chain_out.width = chain_out.width.saturating_add(left + right);
                }
                CropPadSpec::PaddVertical { top, bottom } => {
                    chain_out.visible_height = chain_out.visible_height.saturating_add(top + bottom);
                    chain_out.height = chain_out.height.saturating_add(top + bottom);
                }
                CropPadSpec::CropHorizontal { left, right } => {
                    chain_out.visible_width = chain_out.visible_width.saturating_sub(left + right);
                    chain_out.width = chain_out.width.saturating_sub(left + right);
                }
                CropPadSpec::CropVertical { top, bottom } => {
                    chain_out.visible_height = chain_out.visible_height.saturating_sub(top + bottom);
                    chain_out.height = chain_out.height.saturating_sub(top + bottom);
                }
                CropPadSpec::None => {}
            }
            stages.push(CanvasChainStage::CropPad {
                spec,
                chain_string,
                fmt_in: scaled_fmt,
                fmt_out: chain_out.clone(),
            });
        }

        Self {
            fmt_in,
            fmt_out: chain_out,
            stages,
            flushed_count: 0,
        }
    }

    /// Processes a picture through every stage in the filter chain
    /// (`filter_chain_VideoFilter`).
    pub fn video_filter(&self, pic: CanvasPicture) -> VlcResult<CanvasPicture> {
        let mut current = pic;
        for stage in &self.stages {
            current = match stage {
                CanvasChainStage::ScaleConverter { fmt_out, .. } => {
                    scale_picture(&current, fmt_out)
                }
                CanvasChainStage::CropPad { spec, fmt_out, .. } => {
                    croppadd_picture(&current, *spec, fmt_out)
                }
            };
        }
        Ok(current)
    }

    /// Flushes the internal filter chain (`filter_chain_VideoFlush`).
    pub fn video_flush(&mut self) {
        self.flushed_count = self.flushed_count.saturating_add(1);
    }
}

/// Active state of the Canvas video filter (`filter_t` + `filter_sys_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanvasFilter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub allow_fmt_out_change: bool,
    pub canvas_aspect: u32,
    pub croppadd_spec: CropPadSpec,
    pub warnings: Vec<String>,
    chain: Option<CanvasFilterChain>,
}

impl CanvasFilter {
    /// Activates the canvas filter, mirroring `Activate(filter_t *)` in
    /// `modules/video_filter/canvas.c`.
    pub fn activate(
        fmt_in: VideoFormat,
        fmt_out_requested: &VideoFormat,
        allow_fmt_out_change: bool,
        config: &CanvasConfig,
    ) -> VlcResult<Self> {
        if !allow_fmt_out_change {
            return Err(VlcError::Generic(
                "Picture format change isn't allowed".to_string(),
            ));
        }

        if !fmt_in.is_same_chroma(fmt_out_requested) {
            return Err(VlcError::Generic(
                "Input and output chromas don't match".to_string(),
            ));
        }

        let canvas_width = config.width;
        let canvas_height = config.height;

        if canvas_width == 0 || canvas_height == 0 {
            return Err(VlcError::Generic(
                "Width and height options must be set".to_string(),
            ));
        }

        if (canvas_width & 1) != 0 || (canvas_height & 1) != 0 {
            // If this restriction were ever relaxed, it is very important to
            // get the field polarity correct.
            return Err(VlcError::Generic(
                "Width and height options must be even integers".to_string(),
            ));
        }

        if fmt_in.visible_width == 0 || fmt_in.visible_height == 0 {
            return Err(VlcError::InvalidArg(
                "Input visible dimensions must be non-zero".to_string(),
            ));
        }

        let fmt_in_aspect = compute_input_aspect(&fmt_in)?;

        let canvas_aspect = if let Some(aspect_str) = config.aspect.as_deref().filter(|s| !s.is_empty())
        {
            parse_aspect_ratio(aspect_str)?
        } else {
            // If there is no user supplied aspect ratio, assume the canvas
            // has the same sample aspect ratio as the subpicture:
            // aspect = subpic_sar * canvas_width / canvas_height
            //  where subpic_sar = subpic_ph * subpic_par / subpic_pw
            let num = (fmt_in.visible_height as u64)
                .checked_mul(fmt_in_aspect as u64)
                .and_then(|v| v.checked_mul(canvas_width as u64))
                .ok_or_else(|| {
                    VlcError::InvalidArg("Aspect calculation overflow".to_string())
                })?;
            let den = (canvas_height as u64)
                .checked_mul(fmt_in.visible_width as u64)
                .ok_or_else(|| {
                    VlcError::InvalidArg("Aspect calculation overflow".to_string())
                })?;
            (num / den) as u32
        };

        if canvas_aspect == 0 {
            return Err(VlcError::Generic(
                "Aspect ratio must be strictly positive".to_string(),
            ));
        }

        let mut scaled_fmt = fmt_in.clone();
        scaled_fmt.visible_width = canvas_width;
        scaled_fmt.visible_height = canvas_height;

        let (padd_amount, croppadd_spec) = if config.padd {
            if canvas_aspect > fmt_in_aspect {
                // Canvas has a wider aspect than the subpicture: pillarbox.
                let mut vis_w = ((canvas_width as u64 * fmt_in_aspect as u64)
                    / canvas_aspect as u64) as u32;
                if (vis_w & 1) != 0 {
                    vis_w -= 1;
                }
                scaled_fmt.visible_width = vis_w;

                let padd = (canvas_width.saturating_sub(vis_w)) / 2;
                let offset = padd & 1;
                let spec = if padd > 0 {
                    CropPadSpec::PaddHorizontal {
                        left: padd - offset,
                        right: padd + offset,
                    }
                } else {
                    CropPadSpec::None
                };
                (padd, spec)
            } else {
                // Canvas has a taller aspect than the subpicture: letterbox.
                let mut vis_h = ((canvas_height as u64 * canvas_aspect as u64)
                    / fmt_in_aspect as u64) as u32;
                if (vis_h & 1) != 0 {
                    vis_h -= 1;
                }
                scaled_fmt.visible_height = vis_h;

                let padd = (canvas_height.saturating_sub(vis_h)) / 2;
                let offset = padd & 1;
                let spec = if padd > 0 {
                    CropPadSpec::PaddVertical {
                        top: padd - offset,
                        bottom: padd + offset,
                    }
                } else {
                    CropPadSpec::None
                };
                (padd, spec)
            }
        } else if canvas_aspect < fmt_in_aspect {
            // Canvas has a narrower aspect than the subpicture: crop horizontally.
            let mut vis_w = ((canvas_width as u64 * fmt_in_aspect as u64)
                / canvas_aspect as u64) as u32;
            if (vis_w & 1) != 0 {
                vis_w -= 1;
            }
            scaled_fmt.visible_width = vis_w;

            let crop = (vis_w.saturating_sub(canvas_width)) / 2;
            let offset = crop & 1;
            let spec = if crop > 0 {
                CropPadSpec::CropHorizontal {
                    left: crop - offset,
                    right: crop + offset,
                }
            } else {
                CropPadSpec::None
            };
            (crop, spec)
        } else {
            // Canvas has a shorter aspect than the subpicture: crop vertically.
            let mut vis_h = ((canvas_height as u64 * canvas_aspect as u64)
                / fmt_in_aspect as u64) as u32;
            if (vis_h & 1) != 0 {
                vis_h -= 1;
            }
            scaled_fmt.visible_height = vis_h;

            let crop = (vis_h.saturating_sub(canvas_height)) / 2;
            let offset = crop & 1;
            let spec = if crop > 0 {
                CropPadSpec::CropVertical {
                    top: crop - offset,
                    bottom: crop + offset,
                }
            } else {
                CropPadSpec::None
            };
            (crop, spec)
        };

        if scaled_fmt.visible_width == 0 || scaled_fmt.visible_height == 0 {
            return Err(VlcError::Generic(
                "Scaled visible dimensions collapsed to zero".to_string(),
            ));
        }

        // Scale coded dimensions proportionally to the input clean area.
        scaled_fmt.width = ((fmt_in.width as u64 * scaled_fmt.visible_width as u64)
            / fmt_in.visible_width as u64) as u32;
        scaled_fmt.height = ((fmt_in.height as u64 * scaled_fmt.visible_height as u64)
            / fmt_in.visible_height as u64) as u32;

        let active_spec = if padd_amount > 0 {
            croppadd_spec
        } else {
            CropPadSpec::None
        };

        let chain = CanvasFilterChain::new(fmt_in.clone(), scaled_fmt, active_spec);
        let mut fmt_out = chain.fmt_out.clone();

        let (sar_num, sar_den, _) = vlc_ureduce(
            canvas_aspect as u64 * fmt_out.visible_height as u64,
            VOUT_ASPECT_FACTOR as u64 * fmt_out.visible_width as u64,
            0,
        );
        fmt_out.sar_num = sar_num;
        fmt_out.sar_den = sar_den;

        let mut warnings = Vec::new();
        if fmt_out.visible_width != canvas_width || fmt_out.visible_height != canvas_height {
            warnings.push(format!(
                "Looks like something went wrong. Output size is {}x{} while we asked for {}x{}",
                fmt_out.visible_width, fmt_out.visible_height, canvas_width, canvas_height
            ));
        }

        Ok(Self {
            fmt_in,
            fmt_out,
            allow_fmt_out_change,
            canvas_aspect,
            croppadd_spec: active_spec,
            warnings,
            chain: Some(chain),
        })
    }

    /// Processes a picture through the canvas filter (`Filter`).
    pub fn filter(&self, pic: CanvasPicture) -> VlcResult<CanvasPicture> {
        let chain = self
            .chain
            .as_ref()
            .ok_or_else(|| VlcError::Generic("Canvas filter already destroyed".to_string()))?;
        let mut out = chain.video_filter(pic)?;
        out.format.sar_num = self.fmt_out.sar_num;
        out.format.sar_den = self.fmt_out.sar_den;
        Ok(out)
    }

    /// Flushes any buffered state in the internal chain (`Flush`).
    pub fn flush(&mut self) {
        if let Some(chain) = self.chain.as_mut() {
            chain.video_flush();
        }
    }

    /// Tears down the internal filter chain (`Destroy`).
    pub fn destroy(&mut self) {
        self.chain = None;
    }

    /// Returns a reference to the internal filter chain if active.
    pub fn chain(&self) -> Option<&CanvasFilterChain> {
        self.chain.as_ref()
    }
}

/// Computes `i_fmt_in_aspect` scaled by `VOUT_ASPECT_FACTOR`.
pub fn compute_input_aspect(fmt_in: &VideoFormat) -> VlcResult<u32> {
    if fmt_in.visible_width == 0 || fmt_in.visible_height == 0 {
        return Err(VlcError::InvalidArg(
            "Input visible dimensions must be non-zero".to_string(),
        ));
    }

    let aspect = if fmt_in.sar_num != 0 {
        let sar_den = if fmt_in.sar_den == 0 { 1 } else { fmt_in.sar_den };
        (fmt_in.sar_num as i64) * (fmt_in.visible_width as i64) * (VOUT_ASPECT_FACTOR as i64)
            / (sar_den as i64)
            / (fmt_in.visible_height as i64)
    } else {
        (fmt_in.visible_width as i64) * (VOUT_ASPECT_FACTOR as i64)
            / (fmt_in.visible_height as i64)
    };

    if aspect <= 0 {
        return Err(VlcError::Generic(
            "Computed input aspect ratio is not positive".to_string(),
        ));
    }
    Ok(aspect as u32)
}

/// Parses a `"num:den"` (or `"num"`) aspect string identically to `canvas.c`.
pub fn parse_aspect_ratio(aspect: &str) -> VlcResult<u32> {
    let (num_part, den_part) = match aspect.split_once(':') {
        Some((n, d)) => (n, Some(d)),
        None => (aspect, None),
    };

    let numerator = c_atoi(num_part);
    let mut denominator = den_part.map(c_atoi).unwrap_or(0);
    if denominator == 0 {
        denominator = 1;
    }

    if numerator <= 0 || denominator < 0 {
        return Err(VlcError::Generic(
            "Aspect ratio must be strictly positive".to_string(),
        ));
    }

    let scaled = (numerator as i64) * (VOUT_ASPECT_FACTOR as i64) / (denominator as i64);
    if scaled <= 0 || scaled > u32::MAX as i64 {
        return Err(VlcError::Generic(
            "Aspect ratio out of valid range".to_string(),
        ));
    }

    Ok(scaled as u32)
}

/// Minimal C `atoi`-compatible base-10 integer parser.
fn c_atoi(s: &str) -> i32 {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    if i >= bytes.len() {
        return 0;
    }

    let mut sign: i64 = 1;
    if bytes[i] == b'-' {
        sign = -1;
        i += 1;
    } else if bytes[i] == b'+' {
        i += 1;
    }

    let mut acc: i64 = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        let digit = (bytes[i] - b'0') as i64;
        acc = acc.saturating_mul(10).saturating_add(digit);
        i += 1;
    }

    (sign * acc).clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// Reduces a fraction `nom / den` such that numerator and denominator fit within
/// `max` (or `u32::MAX` when `max == 0`), matching `vlc_ureduce` in `src/extras/libc.c`.
///
/// Returns `(reduced_num, reduced_den, exact)`.
pub fn vlc_ureduce(mut nom: u64, mut den: u64, mut max: u64) -> (u32, u32, bool) {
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

    let mut exact = true;
    if nom > max || den > max {
        let mut a0_num = 0u64;
        let mut a0_den = 1u64;
        let mut a1_num = 1u64;
        let mut a1_den = 0u64;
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

/// Bytes per pixel for packed chromas handled by the built-in software chain.
fn packed_bpp(chroma: VlcFourcc) -> Option<usize> {
    match &chroma.to_bytes() {
        b"GREY" | b"Y800" | b"Y8  " => Some(1),
        b"YUY2" | b"UYVY" | b"RV16" => Some(2),
        b"RV24" | b"RGB3" | b"BGR3" => Some(3),
        b"RV32" | b"RGBA" | b"BGRA" | b"ARGB" | b"ABGR" => Some(4),
        _ => None,
    }
}

/// Nearest-neighbor software scaling for packed raster frames; preserves frame
/// timestamps/flags and updates `format` even when payload is empty or planar.
fn scale_picture(pic: &CanvasPicture, fmt_out: &VideoFormat) -> CanvasPicture {
    let mut out_frame = VlcFrame::new(Vec::new());
    out_frame.pts = pic.frame.pts;
    out_frame.dts = pic.frame.dts;
    out_frame.length = pic.frame.length;
    out_frame.flags = pic.frame.flags;
    out_frame.nb_samples = pic.frame.nb_samples;

    let in_w = pic.format.width as usize;
    let in_h = pic.format.height as usize;
    let out_w = fmt_out.width as usize;
    let out_h = fmt_out.height as usize;

    if let Some(bpp) = packed_bpp(pic.format.chroma) {
        let needed_in = in_w.saturating_mul(in_h).saturating_mul(bpp);
        if in_w > 0 && in_h > 0 && out_w > 0 && out_h > 0 && pic.frame.data.len() >= needed_in {
            let mut dst = vec![0u8; out_w * out_h * bpp];
            for y in 0..out_h {
                let sy = (y * in_h) / out_h;
                for x in 0..out_w {
                    let sx = (x * in_w) / out_w;
                    let src_off = (sy * in_w + sx) * bpp;
                    let dst_off = (y * out_w + x) * bpp;
                    dst[dst_off..dst_off + bpp]
                        .copy_from_slice(&pic.frame.data[src_off..src_off + bpp]);
                }
            }
            out_frame.data = dst;
        }
    }

    CanvasPicture {
        format: fmt_out.clone(),
        frame: out_frame,
    }
}

/// Applies padding or cropping for packed raster frames according to `CropPadSpec`.
fn croppadd_picture(
    pic: &CanvasPicture,
    spec: CropPadSpec,
    fmt_out: &VideoFormat,
) -> CanvasPicture {
    if spec == CropPadSpec::None {
        return pic.clone();
    }

    let mut out_frame = VlcFrame::new(Vec::new());
    out_frame.pts = pic.frame.pts;
    out_frame.dts = pic.frame.dts;
    out_frame.length = pic.frame.length;
    out_frame.flags = pic.frame.flags;
    out_frame.nb_samples = pic.frame.nb_samples;

    let in_w = pic.format.width as usize;
    let in_h = pic.format.height as usize;
    let out_w = fmt_out.width as usize;
    let out_h = fmt_out.height as usize;

    if let Some(bpp) = packed_bpp(pic.format.chroma) {
        let needed_in = in_w.saturating_mul(in_h).saturating_mul(bpp);
        if in_w > 0 && in_h > 0 && out_w > 0 && out_h > 0 && pic.frame.data.len() >= needed_in {
            let mut dst = vec![0u8; out_w * out_h * bpp];
            match spec {
                CropPadSpec::None => unreachable!(),
                CropPadSpec::PaddHorizontal { left, .. } => {
                    let x_off = left as usize;
                    let copy_w = in_w.min(out_w.saturating_sub(x_off));
                    for y in 0..in_h.min(out_h) {
                        let src_off = y * in_w * bpp;
                        let dst_off = (y * out_w + x_off) * bpp;
                        dst[dst_off..dst_off + copy_w * bpp]
                            .copy_from_slice(&pic.frame.data[src_off..src_off + copy_w * bpp]);
                    }
                }
                CropPadSpec::PaddVertical { top, .. } => {
                    let y_off = top as usize;
                    let copy_w = in_w.min(out_w);
                    for y in 0..in_h.min(out_h.saturating_sub(y_off)) {
                        let src_off = y * in_w * bpp;
                        let dst_off = ((y + y_off) * out_w) * bpp;
                        dst[dst_off..dst_off + copy_w * bpp]
                            .copy_from_slice(&pic.frame.data[src_off..src_off + copy_w * bpp]);
                    }
                }
                CropPadSpec::CropHorizontal { left, .. } => {
                    let x_off = left as usize;
                    let copy_w = out_w.min(in_w.saturating_sub(x_off));
                    for y in 0..out_h.min(in_h) {
                        let src_off = (y * in_w + x_off) * bpp;
                        let dst_off = y * out_w * bpp;
                        dst[dst_off..dst_off + copy_w * bpp]
                            .copy_from_slice(&pic.frame.data[src_off..src_off + copy_w * bpp]);
                    }
                }
                CropPadSpec::CropVertical { top, .. } => {
                    let y_off = top as usize;
                    let copy_w = out_w.min(in_w);
                    for y in 0..out_h.min(in_h.saturating_sub(y_off)) {
                        let src_off = ((y + y_off) * in_w) * bpp;
                        let dst_off = y * out_w * bpp;
                        dst[dst_off..dst_off + copy_w * bpp]
                            .copy_from_slice(&pic.frame.data[src_off..src_off + copy_w * bpp]);
                    }
                }
            }
            out_frame.data = dst;
        }
    }

    CanvasPicture {
        format: fmt_out.clone(),
        frame: out_frame,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validation_guards() {
        let fmt_in = VideoFormat::new(VlcFourcc::from_bytes(*b"I420"), 640, 480);
        let fmt_out = fmt_in.clone();

        // Format change disallowed.
        let cfg = CanvasConfig {
            width: 1280,
            height: 720,
            aspect: None,
            padd: true,
        };
        assert!(CanvasFilter::activate(fmt_in.clone(), &fmt_out, false, &cfg).is_err());

        // Chroma mismatch.
        let bad_chroma = VideoFormat::new(VlcFourcc::from_bytes(*b"RV32"), 640, 480);
        assert!(CanvasFilter::activate(fmt_in.clone(), &bad_chroma, true, &cfg).is_err());

        // Odd dimensions rejected.
        let odd_cfg = CanvasConfig {
            width: 641,
            height: 480,
            aspect: None,
            padd: true,
        };
        assert!(CanvasFilter::activate(fmt_in.clone(), &fmt_out, true, &odd_cfg).is_err());

        // Non-positive aspect ratio rejected.
        let bad_aspect = CanvasConfig {
            width: 640,
            height: 480,
            aspect: Some("0:1".to_string()),
            padd: true,
        };
        assert!(CanvasFilter::activate(fmt_in, &fmt_out, true, &bad_aspect).is_err());
    }

    #[test]
    fn test_pillarbox_and_letterbox_pad_mode() {
        // 4:3 input (640x480) into 16:9 canvas (1280x720) with explicit 16:9 aspect -> pillarbox.
        let fmt_in = VideoFormat::new(VlcFourcc::from_bytes(*b"RV24"), 640, 480);
        let cfg = CanvasConfig {
            width: 1280,
            height: 720,
            aspect: Some("16:9".to_string()),
            padd: true,
        };
        let filter = CanvasFilter::activate(fmt_in.clone(), &fmt_in, true, &cfg).unwrap();
        assert_eq!(filter.fmt_out.visible_width, 1280);
        assert_eq!(filter.fmt_out.visible_height, 720);
        assert_eq!(filter.fmt_out.sar_num, 1);
        assert_eq!(filter.fmt_out.sar_den, 1);
        assert_eq!(
            filter.croppadd_spec,
            CropPadSpec::PaddHorizontal {
                left: 160,
                right: 160,
            }
        );
        assert_eq!(
            filter.croppadd_spec.to_filter_string().as_deref(),
            Some("croppadd{paddleft=160,paddright=160}")
        );

        // 16:9 input (1280x720) into 4:3 canvas (640x480) with explicit 4:3 aspect -> letterbox.
        let wide_in = VideoFormat::new(VlcFourcc::from_bytes(*b"RV24"), 1280, 720);
        let cfg_letter = CanvasConfig {
            width: 640,
            height: 480,
            aspect: Some("4:3".to_string()),
            padd: true,
        };
        let letter_filter =
            CanvasFilter::activate(wide_in.clone(), &wide_in, true, &cfg_letter).unwrap();
        assert_eq!(
            letter_filter.croppadd_spec,
            CropPadSpec::PaddVertical {
                top: 60,
                bottom: 60,
            }
        );
        assert_eq!(letter_filter.fmt_out.visible_width, 640);
        assert_eq!(letter_filter.fmt_out.visible_height, 480);
    }

    #[test]
    fn test_crop_mode_and_pixel_pipeline() {
        // 16:9 input (160x90) cropped into 4:3 canvas (80x60).
        let fmt_in = VideoFormat::new(VlcFourcc::from_bytes(*b"GREY"), 160, 90);
        let cfg = CanvasConfig {
            width: 80,
            height: 60,
            aspect: Some("4:3".to_string()),
            padd: false,
        };
        let mut filter = CanvasFilter::activate(fmt_in.clone(), &fmt_in, true, &cfg).unwrap();
        assert_eq!(
            filter.croppadd_spec,
            CropPadSpec::CropHorizontal {
                left: 12,
                right: 14,
            }
        );
        assert_eq!(filter.fmt_out.visible_width, 80);
        assert_eq!(filter.fmt_out.visible_height, 60);

        let pic = CanvasPicture::new(fmt_in, vec![200u8; 160 * 90]);
        let out = filter.filter(pic).unwrap();
        assert_eq!(out.format.width, 80);
        assert_eq!(out.format.height, 60);
        assert_eq!(out.frame.data.len(), 80 * 60);
        assert!(out.frame.data.iter().all(|&p| p == 200));

        filter.flush();
        assert_eq!(filter.chain().unwrap().flushed_count, 1);
        filter.destroy();
        assert!(filter.chain().is_none());
    }

    #[test]
    fn test_aspect_parsing_and_ureduce() {
        assert_eq!(parse_aspect_ratio("16:9").unwrap(), 16 * VOUT_ASPECT_FACTOR / 9);
        assert_eq!(parse_aspect_ratio("2").unwrap(), 2 * VOUT_ASPECT_FACTOR);
        assert_eq!(parse_aspect_ratio("4:0").unwrap(), 4 * VOUT_ASPECT_FACTOR);
        assert!(parse_aspect_ratio("16:-9").is_err());
        assert!(parse_aspect_ratio("-4:3").is_err());

        assert_eq!(vlc_ureduce(1920 * 9, 1080 * 16, 0), (1, 1, true));
        assert_eq!(vlc_ureduce(100, 0, 0), (0, 1, true));
    }
}
