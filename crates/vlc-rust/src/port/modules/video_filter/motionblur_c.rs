//! Pure-Rust port of `videolan/vlc` `modules/video_filter/motionblur.c`.
//!
//! Upstream provenance:
//! - File: `modules/video_filter/motionblur.c`
//! - Copyright (C) 2000, 2001, 2002, 2003 VLC authors and VideoLAN
//! - Authors: Sigmund Augdal Helberg, Antoine Cellerier
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements a temporal IIR motion-blur video filter that blends the previous
//! filtered frame (`p_tmp`) with the incoming frame (`p_pic`) according to the
//! `blur-factor` parameter in `[1, 127]`.

use std::sync::atomic::{AtomicI32, Ordering};

use crate::prelude::*;

/// Module short name from `vlc_module_begin()`.
pub const MODULE_SHORTNAME: &str = "Motion blur";
/// Module description from `vlc_module_begin()`.
pub const MODULE_DESCRIPTION: &str = "Motion blur filter";
/// Module shortcut from `add_shortcut("blur")`.
pub const MODULE_SHORTCUT: &str = "blur";

/// Configuration prefix (`FILTER_PREFIX`).
pub const FILTER_PREFIX: &str = "blur-";
/// Option name in `ppsz_filter_options`.
pub const OPTION_FACTOR: &str = "factor";
/// Full VLC variable name (`FILTER_PREFIX "factor"`).
pub const VAR_FACTOR: &str = "blur-factor";

/// Option list (`ppsz_filter_options`).
pub const FILTER_OPTIONS: &[&str] = &[OPTION_FACTOR];

/// UI label (`FACTOR_TEXT`).
pub const FACTOR_TEXT: &str = "Blur factor (1-127)";
/// UI long help text (`FACTOR_LONGTEXT`).
pub const FACTOR_LONGTEXT: &str = "The degree of blurring from 1 to 127.";

/// Default blur factor (`add_integer_with_range(..., 80, 1, 127, ...)`).
pub const FACTOR_DEFAULT: i32 = 80;
/// Minimum allowed blur factor.
pub const FACTOR_MIN: i32 = 1;
/// Maximum allowed blur factor.
pub const FACTOR_MAX: i32 = 127;

/// Fixed-point denominator scale (`1 << 7 = 128`).
const BLUR_SCALE: i32 = 128;
/// Fixed-point rounding bias (`(1 << 7 >> 1) = 64`).
const BLUR_ROUND: i32 = 1 << 7 >> 1;

/// Subsampling ratio for a single chroma plane (`vlc_rational_t` equivalent).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PlaneSubsampling {
    pub w_num: usize,
    pub w_den: usize,
    pub h_num: usize,
    pub h_den: usize,
}

/// Chroma layout description (`vlc_chroma_description_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaDescription {
    pub plane_count: usize,
    pub pixel_size: usize,
    pub planes: [PlaneSubsampling; 4],
}

const FULL_PLANE: PlaneSubsampling = PlaneSubsampling {
    w_num: 1,
    w_den: 1,
    h_num: 1,
    h_den: 1,
};

const HALF_UV_PLANE: PlaneSubsampling = PlaneSubsampling {
    w_num: 1,
    w_den: 2,
    h_num: 1,
    h_den: 2,
};

const HALF_W_PLANE: PlaneSubsampling = PlaneSubsampling {
    w_num: 1,
    w_den: 2,
    h_num: 1,
    h_den: 1,
};

const HALF_H_PLANE: PlaneSubsampling = PlaneSubsampling {
    w_num: 1,
    w_den: 1,
    h_num: 1,
    h_den: 2,
};

const ZERO_PLANE: PlaneSubsampling = PlaneSubsampling {
    w_num: 0,
    w_den: 1,
    h_num: 0,
    h_den: 1,
};

/// Minimal lookup mirroring `vlc_fourcc_GetChromaDescription` for common formats.
///
/// Formats with `plane_count == 0` represent opaque hardware surfaces where
/// software pixel-plane filtering is unsupported (`Create` returns `VlcError::Generic`).
pub fn vlc_fourcc_get_chroma_description(chroma: VlcFourcc) -> Option<ChromaDescription> {
    let b = chroma.to_bytes();
    match &b {
        b"I420" | b"YV12" | b"J420" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            planes: [FULL_PLANE, HALF_UV_PLANE, HALF_UV_PLANE, ZERO_PLANE],
        }),
        b"NV12" | b"NV21" => Some(ChromaDescription {
            plane_count: 2,
            pixel_size: 1,
            planes: [FULL_PLANE, HALF_H_PLANE, ZERO_PLANE, ZERO_PLANE],
        }),
        b"I422" | b"J422" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            planes: [FULL_PLANE, HALF_W_PLANE, HALF_W_PLANE, ZERO_PLANE],
        }),
        b"I444" | b"J444" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            planes: [FULL_PLANE, FULL_PLANE, FULL_PLANE, ZERO_PLANE],
        }),
        b"YUY2" | b"UYVY" => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 2,
            planes: [FULL_PLANE, ZERO_PLANE, ZERO_PLANE, ZERO_PLANE],
        }),
        b"RV24" => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 3,
            planes: [FULL_PLANE, ZERO_PLANE, ZERO_PLANE, ZERO_PLANE],
        }),
        b"RV32" | b"RGBA" | b"BGRA" => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 4,
            planes: [FULL_PLANE, ZERO_PLANE, ZERO_PLANE, ZERO_PLANE],
        }),
        b"GREY" | b"Y800" => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 1,
            planes: [FULL_PLANE, ZERO_PLANE, ZERO_PLANE, ZERO_PLANE],
        }),
        // Opaque GPU / zero-plane chromas
        b"VAOP" | b"DXA9" | b"D311" | b"CVPX" | b"MMAL" => Some(ChromaDescription {
            plane_count: 0,
            pixel_size: 0,
            planes: [ZERO_PLANE; 4],
        }),
        _ => None,
    }
}

/// Video format subset used by `Create` (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: usize,
    pub height: usize,
}

impl VideoFormat {
    pub const fn new(chroma: VlcFourcc, width: usize, height: usize) -> Self {
        Self {
            chroma,
            width,
            height,
        }
    }
}

/// Single pixel plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_pitch: usize,
    pub visible_lines: usize,
}

impl Plane {
    /// Creates a zero-initialized plane with the given stride (`pitch`),
    /// visible byte width (`visible_pitch`), and visible line count.
    pub fn new(pitch: usize, visible_pitch: usize, visible_lines: usize) -> VlcResult<Self> {
        if pitch < visible_pitch {
            return Err(VlcError::InvalidArg(format!(
                "plane pitch ({pitch}) is smaller than visible_pitch ({visible_pitch})"
            )));
        }
        let byte_len = pitch
            .checked_mul(visible_lines)
            .ok_or(VlcError::NoMem)?;
        Ok(Self {
            pixels: vec![0u8; byte_len],
            pitch,
            visible_pitch,
            visible_lines,
        })
    }

    /// Validates that the backing buffer covers `pitch * visible_lines` bytes.
    pub fn validate(&self) -> VlcResult<()> {
        if self.pitch < self.visible_pitch {
            return Err(VlcError::InvalidArg(format!(
                "plane pitch ({}) < visible_pitch ({})",
                self.pitch, self.visible_pitch
            )));
        }
        let required = self
            .pitch
            .checked_mul(self.visible_lines)
            .ok_or(VlcError::NoMem)?;
        if self.pixels.len() < required {
            return Err(VlcError::InvalidArg(format!(
                "plane buffer too small: {} < required {required}",
                self.pixels.len()
            )));
        }
        Ok(())
    }
}

/// Multi-plane video frame (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub date: VlcTick,
}

impl Picture {
    /// Allocates a new picture from `VideoFormat` (`picture_NewFromFormat`).
    pub fn new_from_format(format: &VideoFormat) -> VlcResult<Self> {
        let desc = vlc_fourcc_get_chroma_description(format.chroma).ok_or_else(|| {
            VlcError::Generic(format!("unknown chroma {}", format.chroma))
        })?;
        if desc.plane_count == 0 {
            return Err(VlcError::Generic(format!(
                "chroma {} has zero planes",
                format.chroma
            )));
        }

        let mut planes = Vec::with_capacity(desc.plane_count);
        for sub in desc.planes.iter().take(desc.plane_count) {
            let visible_pitch = format
                .width
                .saturating_mul(sub.w_num)
                .div_ceil(sub.w_den)
                .saturating_mul(desc.pixel_size);
            let visible_lines = format.height.saturating_mul(sub.h_num).div_ceil(sub.h_den);
            planes.push(Plane::new(visible_pitch, visible_pitch, visible_lines)?);
        }

        Ok(Self {
            format: format.clone(),
            planes,
            date: VLC_TICK_INVALID,
        })
    }

    /// Creates a picture from pre-built planes (useful when planes have padded pitches).
    pub fn from_planes(format: VideoFormat, planes: Vec<Plane>) -> VlcResult<Self> {
        for plane in &planes {
            plane.validate()?;
        }
        Ok(Self {
            format,
            planes,
            date: VLC_TICK_INVALID,
        })
    }

    /// Copies visible pixel regions from `src` into `self` (`picture_CopyPixels`).
    pub fn copy_pixels_from(&mut self, src: &Picture) -> VlcResult<()> {
        if self.planes.len() != src.planes.len() {
            return Err(VlcError::InvalidArg(format!(
                "plane count mismatch: dst {} != src {}",
                self.planes.len(),
                src.planes.len()
            )));
        }

        for (dst_plane, src_plane) in self.planes.iter_mut().zip(src.planes.iter()) {
            dst_plane.validate()?;
            src_plane.validate()?;
            let lines = dst_plane.visible_lines.min(src_plane.visible_lines);
            let width = dst_plane.visible_pitch.min(src_plane.visible_pitch);

            for line in 0..lines {
                let src_off = line * src_plane.pitch;
                let dst_off = line * dst_plane.pitch;
                dst_plane.pixels[dst_off..dst_off + width]
                    .copy_from_slice(&src_plane.pixels[src_off..src_off + width]);
            }
        }
        Ok(())
    }
}

/// Filter chain configuration entry (`config_chain_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigOption {
    pub name: String,
    pub value: VlcValue,
}

impl ConfigOption {
    pub fn new(name: impl Into<String>, value: VlcValue) -> Self {
        Self {
            name: name.into(),
            value,
        }
    }
}

/// Clips `value` to `[FACTOR_MIN, FACTOR_MAX]` (`VLC_CLIP(val, 1, 127)`).
#[inline]
pub const fn clip_factor(value: i64) -> i32 {
    if value < FACTOR_MIN as i64 {
        FACTOR_MIN
    } else if value > FACTOR_MAX as i64 {
        FACTOR_MAX
    } else {
        value as i32
    }
}

/// Parses `config_ChainParse` options for `blur-factor` (accepting `"factor"` or `"blur-factor"`).
pub fn parse_factor_from_config(cfg: &[ConfigOption]) -> i32 {
    let mut factor = FACTOR_DEFAULT;
    for opt in cfg {
        if opt.name == OPTION_FACTOR || opt.name == VAR_FACTOR {
            match &opt.value {
                VlcValue::Int(v) => factor = clip_factor(*v),
                VlcValue::String(s) => {
                    if let Ok(parsed) = s.trim().parse::<i64>() {
                        factor = clip_factor(parsed);
                    }
                }
                _ => {}
            }
        }
    }
    factor
}

/// Internal filter state (`struct filter_sys_t`).
#[derive(Debug)]
pub struct FilterSys {
    p_tmp: Picture,
    b_first: bool,
    i_factor: AtomicI32,
}

impl FilterSys {
    /// Returns the current blur factor atomically.
    pub fn factor(&self) -> i32 {
        self.i_factor.load(Ordering::SeqCst)
    }

    /// Returns whether the next frame is treated as the first frame.
    pub fn is_first(&self) -> bool {
        self.b_first
    }

    /// Returns a read-only reference to the internal temporal history picture (`p_tmp`).
    pub fn tmp_picture(&self) -> &Picture {
        &self.p_tmp
    }
}

/// Motion blur video filter instance (`filter_t` + `filter_sys_t`).
#[derive(Debug)]
pub struct MotionBlurFilter {
    fmt_in: VideoFormat,
    sys: FilterSys,
}

impl MotionBlurFilter {
    /// Opens and initializes the motion blur filter (`Create`).
    ///
    /// Fails with `VlcError::Generic` if the chroma description is unknown or
    /// has zero planes (`p_chroma->plane_count == 0`).
    pub fn create(fmt_in: VideoFormat, cfg: &[ConfigOption]) -> VlcResult<Self> {
        let p_chroma = vlc_fourcc_get_chroma_description(fmt_in.chroma).ok_or_else(|| {
            VlcError::Generic(format!("unknown chroma {}", fmt_in.chroma))
        })?;
        if p_chroma.plane_count == 0 {
            return Err(VlcError::Generic(format!(
                "chroma {} has plane_count == 0",
                fmt_in.chroma
            )));
        }

        let p_tmp = Picture::new_from_format(&fmt_in)?;
        let initial_factor = parse_factor_from_config(cfg);

        Ok(Self {
            fmt_in,
            sys: FilterSys {
                p_tmp,
                b_first: true,
                i_factor: AtomicI32::new(initial_factor),
            },
        })
    }

    /// Returns the configured input format.
    pub fn input_format(&self) -> &VideoFormat {
        &self.fmt_in
    }

    /// Returns a reference to the internal `FilterSys`.
    pub fn sys(&self) -> &FilterSys {
        &self.sys
    }

    /// Processes a single video frame (`Filter`).
    ///
    /// On the very first frame (`b_first == true`), copies `p_pic` into `p_tmp`
    /// so the initial output equals `p_pic`. Subsequent frames blend `p_tmp` and
    /// `p_pic`, writing the result into `p_outpic`, and then update `p_tmp` from
    /// `p_outpic`.
    pub fn filter(&mut self, p_pic: &Picture, p_outpic: &mut Picture) -> VlcResult<()> {
        if self.sys.b_first {
            self.sys.p_tmp.copy_pixels_from(p_pic)?;
            self.sys.b_first = false;
        }

        render_blur(&self.sys, p_pic, p_outpic)?;
        self.sys.p_tmp.copy_pixels_from(p_outpic)?;
        Ok(())
    }

    /// Handles dynamic `blur-factor` updates (`MotionBlurCallback`).
    pub fn set_factor_callback(
        &self,
        var_name: &str,
        old_val: &VlcValue,
        new_val: &VlcValue,
    ) -> VlcResult<()> {
        motion_blur_callback(var_name, old_val, new_val, &self.sys)
    }

    /// Resets the temporal history state (`Destroy` cleanup / stream reset).
    pub fn reset(&mut self) {
        for plane in &mut self.sys.p_tmp.planes {
            plane.pixels.fill(0);
        }
        self.sys.b_first = true;
    }

    /// Consumes and releases the filter (`Destroy`).
    pub fn destroy(self) {}
}

/// Renders a blurred picture into `p_outpic` (`RenderBlur`).
///
/// For each visible pixel byte:
/// `out = ((old * old_factor) + 64 + (new * (128 - old_factor))) >> 7`
pub fn render_blur(
    p_sys: &FilterSys,
    p_newpic: &Picture,
    p_outpic: &mut Picture,
) -> VlcResult<()> {
    let i_oldfactor = p_sys.i_factor.load(Ordering::SeqCst);
    let i_newfactor = BLUR_SCALE - i_oldfactor;

    let plane_count = p_outpic.planes.len();
    if p_newpic.planes.len() != plane_count || p_sys.p_tmp.planes.len() != plane_count {
        return Err(VlcError::InvalidArg(format!(
            "plane count mismatch: tmp={}, new={}, out={plane_count}",
            p_sys.p_tmp.planes.len(),
            p_newpic.planes.len()
        )));
    }

    for i_plane in 0..plane_count {
        let old_plane = &p_sys.p_tmp.planes[i_plane];
        let new_plane = &p_newpic.planes[i_plane];
        let out_plane = &mut p_outpic.planes[i_plane];

        old_plane.validate()?;
        new_plane.validate()?;
        out_plane.validate()?;

        let visible_pitch = out_plane.visible_pitch;
        let visible_lines = out_plane.visible_lines;

        if old_plane.visible_pitch < visible_pitch
            || new_plane.visible_pitch < visible_pitch
            || old_plane.visible_lines < visible_lines
            || new_plane.visible_lines < visible_lines
        {
            return Err(VlcError::InvalidArg(format!(
                "plane {i_plane} dimensions smaller than output ({visible_pitch}x{visible_lines})"
            )));
        }

        for line in 0..visible_lines {
            let old_start = line * old_plane.pitch;
            let new_start = line * new_plane.pitch;
            let out_start = line * out_plane.pitch;

            let old_row = &old_plane.pixels[old_start..old_start + visible_pitch];
            let new_row = &new_plane.pixels[new_start..new_start + visible_pitch];
            let out_row = &mut out_plane.pixels[out_start..out_start + visible_pitch];

            for ((out_px, &old_px), &new_px) in
                out_row.iter_mut().zip(old_row.iter()).zip(new_row.iter())
            {
                let blended = ((old_px as i32) * i_oldfactor
                    + BLUR_ROUND
                    + (new_px as i32) * i_newfactor)
                    >> 7;
                *out_px = blended as u8;
            }
        }
    }

    Ok(())
}

/// Callback handler mirroring `MotionBlurCallback`.
pub fn motion_blur_callback(
    psz_var: &str,
    _oldval: &VlcValue,
    newval: &VlcValue,
    p_sys: &FilterSys,
) -> VlcResult<()> {
    if psz_var != VAR_FACTOR && psz_var != OPTION_FACTOR {
        return Err(VlcError::NoVar);
    }
    match newval {
        VlcValue::Int(val) => {
            p_sys.i_factor.store(clip_factor(*val), Ordering::SeqCst);
            Ok(())
        }
        _ => Err(VlcError::BadVar),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_rejects_zero_plane_and_unknown_chroma() {
        let opaque = VideoFormat::new(VlcFourcc::from_bytes(*b"VAOP"), 16, 16);
        assert!(matches!(
            MotionBlurFilter::create(opaque, &[]),
            Err(VlcError::Generic(_))
        ));

        let unknown = VideoFormat::new(VlcFourcc::from_bytes(*b"XXXX"), 16, 16);
        assert!(matches!(
            MotionBlurFilter::create(unknown, &[]),
            Err(VlcError::Generic(_))
        ));
    }

    #[test]
    fn config_parsing_and_callback_clipping() {
        let fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"I420"), 8, 8);
        let filter = MotionBlurFilter::create(
            fmt,
            &[ConfigOption::new("factor", VlcValue::Int(64))],
        )
        .expect("I420 filter creation should succeed");

        assert_eq!(filter.sys().factor(), 64);

        filter
            .set_factor_callback(VAR_FACTOR, &VlcValue::Int(64), &VlcValue::Int(999))
            .unwrap();
        assert_eq!(filter.sys().factor(), FACTOR_MAX);

        filter
            .set_factor_callback(VAR_FACTOR, &VlcValue::Int(127), &VlcValue::Int(-10))
            .unwrap();
        assert_eq!(filter.sys().factor(), FACTOR_MIN);

        assert_eq!(
            filter.set_factor_callback(VAR_FACTOR, &VlcValue::Void, &VlcValue::Bool(true)),
            Err(VlcError::BadVar)
        );
    }

    #[test]
    fn first_frame_is_identity_and_subsequent_frames_blend_with_rounding() {
        // Factor 64 => equal 50/50 blend: (old * 64 + 64 + new * 64) >> 7
        let fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"GREY"), 4, 2);
        let mut filter = MotionBlurFilter::create(
            fmt.clone(),
            &[ConfigOption::new("factor", VlcValue::Int(64))],
        )
        .unwrap();

        let mut pic1 = Picture::new_from_format(&fmt).unwrap();
        pic1.planes[0].pixels.fill(200);
        let mut out1 = Picture::new_from_format(&fmt).unwrap();

        filter.filter(&pic1, &mut out1).unwrap();
        assert!(!filter.sys().is_first());
        assert_eq!(out1.planes[0].pixels, vec![200u8; 8]);

        // Second frame with 0: (200 * 64 + 64 + 0 * 64) >> 7 = 12864 >> 7 = 100
        let pic2 = Picture::new_from_format(&fmt).unwrap();
        let mut out2 = Picture::new_from_format(&fmt).unwrap();
        filter.filter(&pic2, &mut out2).unwrap();
        assert_eq!(out2.planes[0].pixels, vec![100u8; 8]);

        // Third frame with 0: (100 * 64 + 64 + 0 * 64) >> 7 = 6464 >> 7 = 50
        let mut out3 = Picture::new_from_format(&fmt).unwrap();
        filter.filter(&pic2, &mut out3).unwrap();
        assert_eq!(out3.planes[0].pixels, vec![50u8; 8]);
    }

    #[test]
    fn respects_padded_pitch_without_touching_padding_bytes() {
        let fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"GREY"), 2, 2);
        let mut filter = MotionBlurFilter::create(
            fmt.clone(),
            &[ConfigOption::new("factor", VlcValue::Int(64))],
        )
        .unwrap();

        let mut in_plane1 = Plane::new(4, 2, 2).unwrap();
        in_plane1.pixels = vec![
            100, 100, 0xAA, 0xAA, // row 0 (2 visible + 2 padding)
            100, 100, 0xBB, 0xBB, // row 1
        ];
        let pic1 = Picture::from_planes(fmt.clone(), vec![in_plane1]).unwrap();

        let mut out_plane = Plane::new(4, 2, 2).unwrap();
        out_plane.pixels.fill(0x55);
        let mut out = Picture::from_planes(fmt.clone(), vec![out_plane]).unwrap();

        filter.filter(&pic1, &mut out).unwrap();
        assert_eq!(
            out.planes[0].pixels,
            vec![100, 100, 0x55, 0x55, 100, 100, 0x55, 0x55]
        );

        let mut in_plane2 = Plane::new(4, 2, 2).unwrap();
        in_plane2.pixels = vec![
            200, 200, 0xCC, 0xCC, // row 0
            200, 200, 0xDD, 0xDD, // row 1
        ];
        let pic2 = Picture::from_planes(fmt, vec![in_plane2]).unwrap();

        filter.filter(&pic2, &mut out).unwrap();
        // (100 * 64 + 64 + 200 * 64) >> 7 = 19264 >> 7 = 150
        assert_eq!(
            out.planes[0].pixels,
            vec![150, 150, 0x55, 0x55, 150, 150, 0x55, 0x55]
        );
    }
}
