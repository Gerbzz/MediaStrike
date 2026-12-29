//! Pure-Rust port of `videolan/vlc` `modules/video_filter/anaglyph.c`.
//!
//! Creates an image compatible with anaglyph 3D glasses from a side-by-side 3D
//! planar YUV 4:2:0 (`I420` / `YV12`) video picture.
//!
//! Upstream provenance:
//! - Source: `modules/video_filter/anaglyph.c` (and color-space helpers from
//!   `modules/video_filter/filter_picture.h`)
//! - Copyright (C) 2000-2012 VLC authors and VideoLAN
//! - Authors: Antoine Cellerier <dionoea at videolan dot org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;
use std::fmt;
use std::str::FromStr;

use crate::prelude::*;

/// Option label for the color scheme setting (`SCHEME_TEXT`).
pub const SCHEME_TEXT: &str = "Color scheme";
/// Option long description (`SCHEME_LONGTEXT`).
pub const SCHEME_LONGTEXT: &str = "Define the glasses' color scheme";
/// Module variable prefix (`FILTER_PREFIX`).
pub const FILTER_PREFIX: &str = "anaglyph-";
/// Full option variable name (`FILTER_PREFIX "scheme"`).
pub const OPTION_SCHEME: &str = "anaglyph-scheme";
/// Default anaglyph color scheme name.
pub const DEFAULT_SCHEME: &str = "red-cyan";

/// Planar YUV 4:2:0 FourCC (`VLC_CODEC_I420`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
/// Planar YVU 4:2:0 FourCC (`VLC_CODEC_YV12`).
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");

/// Plane index for luma (`Y_PLANE`).
pub const Y_PLANE: usize = 0;
/// Plane index for Cb chroma (`U_PLANE`).
pub const U_PLANE: usize = 1;
/// Plane index for Cr chroma (`V_PLANE`).
pub const V_PLANE: usize = 2;

/// Known scheme names (`ppsz_scheme_values`).
pub const SCHEME_VALUES: [&str; 5] = [
    "red-green",
    "red-blue",
    "red-cyan",
    "trioscopic",
    "magenta-cyan",
];

/// Human-readable descriptions corresponding to [`SCHEME_VALUES`] (`ppsz_scheme_descriptions`).
pub const SCHEME_DESCRIPTIONS: [&str; 5] = [
    "pure red (left)  pure green (right)",
    "pure red (left)  pure blue (right)",
    "pure red (left)  pure cyan (right)",
    "pure green (left)  pure magenta (right)",
    "magenta (left)  cyan (right)",
];

/// Supported module configuration option keys (`ppsz_filter_options`).
pub const FILTER_OPTIONS: [&str; 1] = ["scheme"];

/// Anaglyph glasses color scheme (`enum scheme_e`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Scheme {
    RedGreen = 1,
    RedBlue = 2,
    #[default]
    RedCyan = 3,
    Trioscopic = 4,
    MagentaCyan = 5,
}

impl Scheme {
    /// Parses a scheme name string matching `anaglyph.c`'s `Create()`.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "red-green" => Some(Self::RedGreen),
            "red-blue" => Some(Self::RedBlue),
            "red-cyan" => Some(Self::RedCyan),
            "trioscopic" => Some(Self::Trioscopic),
            "magenta-cyan" => Some(Self::MagentaCyan),
            _ => None,
        }
    }

    /// Returns the canonical option string from [`SCHEME_VALUES`].
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::RedGreen => SCHEME_VALUES[0],
            Self::RedBlue => SCHEME_VALUES[1],
            Self::RedCyan => SCHEME_VALUES[2],
            Self::Trioscopic => SCHEME_VALUES[3],
            Self::MagentaCyan => SCHEME_VALUES[4],
        }
    }

    /// Returns the human-readable description from [`SCHEME_DESCRIPTIONS`].
    pub const fn description(self) -> &'static str {
        match self {
            Self::RedGreen => SCHEME_DESCRIPTIONS[0],
            Self::RedBlue => SCHEME_DESCRIPTIONS[1],
            Self::RedCyan => SCHEME_DESCRIPTIONS[2],
            Self::Trioscopic => SCHEME_DESCRIPTIONS[3],
            Self::MagentaCyan => SCHEME_DESCRIPTIONS[4],
        }
    }

    /// Returns the `(left, right)` RGB channel bitmasks (`0xRRGGBB`) for this scheme.
    pub const fn masks(self) -> (u32, u32) {
        match self {
            Self::RedGreen => (0xff0000, 0x00ff00),
            Self::RedBlue => (0xff0000, 0x0000ff),
            Self::RedCyan => (0xff0000, 0x00ffff),
            Self::Trioscopic => (0x00ff00, 0xff00ff),
            Self::MagentaCyan => (0xff00ff, 0x00ffff),
        }
    }
}

impl FromStr for Scheme {
    type Err = VlcError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_name(s)
            .ok_or_else(|| VlcError::InvalidArg(format!("Unknown anaglyph color scheme '{s}'")))
    }
}

impl fmt::Display for Scheme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Filter instance state (`filter_sys_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct FilterSys {
    pub left: u32,
    pub right: u32,
}

impl FilterSys {
    /// Builds a [`FilterSys`] from a [`Scheme`].
    pub const fn from_scheme(scheme: Scheme) -> Self {
        let (left, right) = scheme.masks();
        Self { left, right }
    }
}

impl Default for FilterSys {
    fn default() -> Self {
        Self::from_scheme(Scheme::RedCyan)
    }
}

/// Single image plane (`plane_t` subset used by `anaglyph.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_pitch: usize,
    pub visible_lines: usize,
}

impl Plane {
    /// Creates a zero-initialized plane with tight `pitch == visible_pitch`.
    pub fn new(visible_pitch: usize, visible_lines: usize) -> Self {
        Self {
            pixels: vec![0u8; visible_pitch.saturating_mul(visible_lines)],
            pitch: visible_pitch,
            visible_pitch,
            visible_lines,
        }
    }
}

/// Planar YUV 4:2:0 video picture (`picture_t` subset used by `anaglyph.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub chroma: VlcFourcc,
    pub planes: [Plane; 3],
}

impl Picture {
    /// Allocates an empty YUV 4:2:0 planar picture for `width x height` pixels.
    pub fn new_yuv420(chroma: VlcFourcc, width: usize, height: usize) -> VlcResult<Self> {
        if !is_supported_chroma(chroma) {
            return Err(VlcError::Unsupported(format!(
                "Unsupported input chroma ({chroma})"
            )));
        }
        let uv_w = width / 2;
        let uv_h = height / 2;
        Ok(Self {
            chroma,
            planes: [
                Plane::new(width, height),
                Plane::new(uv_w, uv_h),
                Plane::new(uv_w, uv_h),
            ],
        })
    }
}

/// Returns `true` if `chroma` is supported by the anaglyph filter (`I420` or `YV12`).
pub const fn is_supported_chroma(chroma: VlcFourcc) -> bool {
    chroma.0 == VLC_CODEC_I420.0 || chroma.0 == VLC_CODEC_YV12.0
}

/// Stateful anaglyph video filter instance corresponding to `filter_t` + `Create`/`Filter`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AnaglyphFilter {
    pub chroma: VlcFourcc,
    pub scheme: Scheme,
    pub sys: FilterSys,
    pub warnings: Vec<String>,
}

impl AnaglyphFilter {
    /// Creates an anaglyph filter (`Create(filter_t *)`).
    ///
    /// Returns [`VlcError::Unsupported`] if `chroma` is not `I420` or `YV12`.
    /// When `scheme_opt` is `Some(unknown)`, records a warning matching `msg_Err`
    /// and falls back to [`Scheme::RedCyan`], matching upstream `anaglyph.c`.
    pub fn create(chroma: VlcFourcc, scheme_opt: Option<&str>) -> VlcResult<Self> {
        if !is_supported_chroma(chroma) {
            return Err(VlcError::Unsupported(format!(
                "Unsupported input chroma ({chroma})"
            )));
        }

        let mut warnings = Vec::new();
        let scheme = match scheme_opt {
            Some(name) => match Scheme::from_name(name) {
                Some(parsed) => parsed,
                None => {
                    warnings.push(format!("Unknown anaglyph color scheme '{name}'"));
                    Scheme::RedCyan
                }
            },
            None => Scheme::RedCyan,
        };

        Ok(Self {
            chroma,
            scheme,
            sys: FilterSys::from_scheme(scheme),
            warnings,
        })
    }

    /// Creates an anaglyph filter from a VLC variable map (checking `"anaglyph-scheme"`
    /// then `"scheme"`).
    pub fn create_from_vars(
        chroma: VlcFourcc,
        vars: &HashMap<String, VlcValue>,
    ) -> VlcResult<Self> {
        let scheme_str = vars
            .get(OPTION_SCHEME)
            .or_else(|| vars.get("scheme"))
            .and_then(|v| match v {
                VlcValue::String(s) => Some(s.as_str()),
                _ => None,
            });
        Self::create(chroma, scheme_str)
    }

    /// Filters a side-by-side 3D planar YUV 4:2:0 `in_pic` into `out_pic` (`Filter`).
    pub fn filter(&self, in_pic: &Picture, out_pic: &mut Picture) -> VlcResult<()> {
        if !is_supported_chroma(in_pic.chroma) {
            return Err(VlcError::Unsupported(format!(
                "Unsupported input chroma ({})",
                in_pic.chroma
            )));
        }
        if !is_supported_chroma(out_pic.chroma) {
            return Err(VlcError::Unsupported(format!(
                "Unsupported output chroma ({})",
                out_pic.chroma
            )));
        }
        combine_side_by_side_yuv420(in_pic, out_pic, self.sys.left, self.sys.right)
    }

    /// Convenience wrapper allocating a matching output picture and filtering `in_pic`.
    pub fn filter_frame(&self, in_pic: &Picture) -> VlcResult<Picture> {
        let mut out_pic = Picture::new_yuv420(
            in_pic.chroma,
            in_pic.planes[Y_PLANE].visible_pitch,
            in_pic.planes[Y_PLANE].visible_lines,
        )?;
        self.filter(in_pic, &mut out_pic)?;
        Ok(out_pic)
    }
}

/// Clamps an integer sample to `[0, 255]` (`vlc_uint8` from `filter_picture.h`).
#[inline]
pub fn vlc_uint8(v: i32) -> u8 {
    v.clamp(0, 255) as u8
}

/// Converts a studio-swing YUV sample to 8-bit RGB (`yuv_to_rgb` from `filter_picture.h`).
#[inline]
pub fn yuv_to_rgb(y1: u8, u1: u8, v1: u8) -> (i32, i32, i32) {
    const SCALEBITS: i32 = 10;
    const ONE_HALF: i32 = 1 << (SCALEBITS - 1);
    const fn fix(x: f64) -> i32 {
        (x * (1 << SCALEBITS) as f64 + 0.5) as i32
    }

    const K_CR_R: i32 = fix(1.40200 * 255.0 / 224.0);
    const K_CB_G: i32 = fix(0.34414 * 255.0 / 224.0);
    const K_CR_G: i32 = fix(0.71414 * 255.0 / 224.0);
    const K_CB_B: i32 = fix(1.77200 * 255.0 / 224.0);
    const K_Y: i32 = fix(255.0 / 219.0);

    let cb = i32::from(u1) - 128;
    let cr = i32::from(v1) - 128;
    let r_add = K_CR_R * cr + ONE_HALF;
    let g_add = -K_CB_G * cb - K_CR_G * cr + ONE_HALF;
    let b_add = K_CB_B * cb + ONE_HALF;
    let y = (i32::from(y1) - 16) * K_Y;

    let r = i32::from(vlc_uint8((y + r_add) >> SCALEBITS));
    let g = i32::from(vlc_uint8((y + g_add) >> SCALEBITS));
    let b = i32::from(vlc_uint8((y + b_add) >> SCALEBITS));
    (r, g, b)
}

/// Converts 8-bit RGB to studio-swing YUV (`rgb_to_yuv` from `filter_picture.h`).
#[inline]
pub fn rgb_to_yuv(r: i32, g: i32, b: i32) -> (u8, u8, u8) {
    let y = ((66 * r + 129 * g + 25 * b + 128) >> 8) + 16;
    let u = ((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128;
    let v = ((112 * r - 94 * g - 18 * b + 128) >> 8) + 128;
    (vlc_uint8(y), vlc_uint8(u), vlc_uint8(v))
}

#[inline]
fn blend_anaglyph_pixel(
    yl: u8,
    ul: u8,
    vl: u8,
    yr: u8,
    ur: u8,
    vr: u8,
    left: u32,
    right: u32,
) -> (u8, u8, u8) {
    let (rl, gl, bl) = yuv_to_rgb(yl, ul, vl);
    let (rr, gr, br) = yuv_to_rgb(yr, ur, vr);

    let lr_on = (0xff0000 & left) != 0;
    let rr_on = (0xff0000 & right) != 0;
    let lg_on = (0x00ff00 & left) != 0;
    let rg_on = (0x00ff00 & right) != 0;
    let lb_on = (0x0000ff & left) != 0;
    let rb_on = (0x0000ff & right) != 0;

    let rshift = u32::from(lr_on && rr_on);
    let gshift = u32::from(lg_on && rg_on);
    let bshift = u32::from(lb_on && rb_on);

    let r = ((if lr_on { rl } else { 0 }) + (if rr_on { rr } else { 0 })) >> rshift;
    let g = ((if lg_on { gl } else { 0 }) + (if rg_on { gr } else { 0 })) >> gshift;
    let b = ((if lb_on { bl } else { 0 }) + (if rb_on { br } else { 0 })) >> bshift;

    rgb_to_yuv(r, g, b)
}

/// Combines a side-by-side 3D planar YUV 4:2:0 image into an anaglyph image
/// (`combine_side_by_side_yuv420`).
pub fn combine_side_by_side_yuv420(
    in_pic: &Picture,
    out_pic: &mut Picture,
    left: u32,
    right: u32,
) -> VlcResult<()> {
    let visible_pitch = in_pic.planes[Y_PLANE].visible_pitch;
    let visible_lines = in_pic.planes[Y_PLANE].visible_lines;
    let uv_visible_pitch = in_pic.planes[U_PLANE].visible_pitch;

    let in_y_pitch = in_pic.planes[Y_PLANE].pitch;
    let in_u_pitch = in_pic.planes[U_PLANE].pitch;
    let in_v_pitch = in_pic.planes[V_PLANE].pitch;

    let out_y_pitch = out_pic.planes[Y_PLANE].pitch;
    let out_u_pitch = out_pic.planes[U_PLANE].pitch;
    let out_v_pitch = out_pic.planes[V_PLANE].pitch;

    let row_pairs = visible_lines / 2;
    let half_y = visible_pitch / 2;
    let half_uv = uv_visible_pitch / 2;
    let col_pairs = half_y / 2;

    if row_pairs == 0 || col_pairs == 0 {
        return Ok(());
    }

    let req_in_y = (row_pairs * 2 - 1) * in_y_pitch + half_y + col_pairs * 2;
    let req_out_y = (row_pairs * 2 - 1) * out_y_pitch + col_pairs * 4;
    let req_in_u = (row_pairs - 1) * in_u_pitch + half_uv + col_pairs;
    let req_in_v = (row_pairs - 1) * in_v_pitch + half_uv + col_pairs;
    let req_out_u = (row_pairs - 1) * out_u_pitch + col_pairs * 2;
    let req_out_v = (row_pairs - 1) * out_v_pitch + col_pairs * 2;

    if in_pic.planes[Y_PLANE].pixels.len() < req_in_y
        || out_pic.planes[Y_PLANE].pixels.len() < req_out_y
        || in_pic.planes[U_PLANE].pixels.len() < req_in_u
        || in_pic.planes[V_PLANE].pixels.len() < req_in_v
        || out_pic.planes[U_PLANE].pixels.len() < req_out_u
        || out_pic.planes[V_PLANE].pixels.len() < req_out_v
    {
        return Err(VlcError::InvalidArg(
            "Planar picture buffers are smaller than required by visible dimensions".to_owned(),
        ));
    }

    let y_in = &in_pic.planes[Y_PLANE].pixels;
    let u_in = &in_pic.planes[U_PLANE].pixels;
    let v_in = &in_pic.planes[V_PLANE].pixels;

    let [y_out_plane, u_out_plane, v_out_plane] = &mut out_pic.planes;
    let y_out = &mut y_out_plane.pixels;
    let u_out = &mut u_out_plane.pixels;
    let v_out = &mut v_out_plane.pixels;

    for row_pair in 0..row_pairs {
        let y1_in_row = row_pair * 2 * in_y_pitch;
        let y2_in_row = y1_in_row + in_y_pitch;
        let y1_out_row = row_pair * 2 * out_y_pitch;
        let y2_out_row = y1_out_row + out_y_pitch;

        let u_in_row = row_pair * in_u_pitch;
        let v_in_row = row_pair * in_v_pitch;
        let u_out_row = row_pair * out_u_pitch;
        let v_out_row = row_pair * out_v_pitch;

        for col_pair in 0..col_pairs {
            let x_in = col_pair * 2;
            let x_out = col_pair * 4;

            let ul = u_in[u_in_row + col_pair];
            let vl = v_in[v_in_row + col_pair];
            let ur = u_in[u_in_row + half_uv + col_pair];
            let vr = v_in[v_in_row + half_uv + col_pair];

            // Top-left (row 0, col 0)
            let (y00, u00, v00) = blend_anaglyph_pixel(
                y_in[y1_in_row + x_in],
                ul,
                vl,
                y_in[y1_in_row + half_y + x_in],
                ur,
                vr,
                left,
                right,
            );
            y_out[y1_out_row + x_out] = y00;
            y_out[y1_out_row + x_out + 1] = y00;
            u_out[u_out_row + col_pair * 2] = u00;
            v_out[v_out_row + col_pair * 2] = v00;

            // Top-right (row 0, col 1)
            let (y01, u01, v01) = blend_anaglyph_pixel(
                y_in[y1_in_row + x_in + 1],
                ul,
                vl,
                y_in[y1_in_row + half_y + x_in + 1],
                ur,
                vr,
                left,
                right,
            );
            y_out[y1_out_row + x_out + 2] = y01;
            y_out[y1_out_row + x_out + 3] = y01;
            u_out[u_out_row + col_pair * 2 + 1] = u01;
            v_out[v_out_row + col_pair * 2 + 1] = v01;

            // Bottom-left (row 1, col 0) — U/V discarded (overwritten in upstream)
            let (y10, _, _) = blend_anaglyph_pixel(
                y_in[y2_in_row + x_in],
                ul,
                vl,
                y_in[y2_in_row + half_y + x_in],
                ur,
                vr,
                left,
                right,
            );
            y_out[y2_out_row + x_out] = y10;
            y_out[y2_out_row + x_out + 1] = y10;

            // Bottom-right (row 1, col 1) — U/V discarded (overwritten in upstream)
            let (y11, _, _) = blend_anaglyph_pixel(
                y_in[y2_in_row + x_in + 1],
                ul,
                vl,
                y_in[y2_in_row + half_y + x_in + 1],
                ur,
                vr,
                left,
                right,
            );
            y_out[y2_out_row + x_out + 2] = y11;
            y_out[y2_out_row + x_out + 3] = y11;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scheme_masks_and_parsing() {
        assert_eq!(Scheme::from_name("red-green"), Some(Scheme::RedGreen));
        assert_eq!(Scheme::from_name("red-blue"), Some(Scheme::RedBlue));
        assert_eq!(Scheme::from_name("red-cyan"), Some(Scheme::RedCyan));
        assert_eq!(Scheme::from_name("trioscopic"), Some(Scheme::Trioscopic));
        assert_eq!(Scheme::from_name("magenta-cyan"), Some(Scheme::MagentaCyan));
        assert_eq!(Scheme::from_name("unknown"), None);

        assert_eq!(Scheme::RedGreen.masks(), (0xff0000, 0x00ff00));
        assert_eq!(Scheme::RedBlue.masks(), (0xff0000, 0x0000ff));
        assert_eq!(Scheme::RedCyan.masks(), (0xff0000, 0x00ffff));
        assert_eq!(Scheme::Trioscopic.masks(), (0x00ff00, 0xff00ff));
        assert_eq!(Scheme::MagentaCyan.masks(), (0xff00ff, 0x00ffff));
    }

    #[test]
    fn filter_create_chroma_and_fallback() {
        assert!(AnaglyphFilter::create(VLC_CODEC_I420, Some("trioscopic")).is_ok());
        assert!(AnaglyphFilter::create(VLC_CODEC_YV12, None).is_ok());
        assert!(matches!(
            AnaglyphFilter::create(VLC_CODEC_I420, Some("bogus")),
            Ok(f) if f.scheme == Scheme::RedCyan && f.warnings.len() == 1
        ));

        let unsupported = VlcFourcc::from_bytes(*b"RGBA");
        assert!(matches!(
            AnaglyphFilter::create(unsupported, None),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn yuv_rgb_roundtrip_and_side_by_side_red_cyan() {
        // Pure white (255,255,255) -> (235, 128, 128) -> (255, 255, 255)
        let (wy, wu, wv) = rgb_to_yuv(255, 255, 255);
        assert_eq!((wy, wu, wv), (235, 128, 128));
        assert_eq!(yuv_to_rgb(wy, wu, wv), (255, 255, 255));

        // 8x2 side-by-side I420: left half = pure red, right half = pure cyan (0, 255, 255).
        // Under red-cyan (left=0xff0000, right=0x00ffff), output combines to pure white!
        let (ry, ru, rv) = rgb_to_yuv(255, 0, 0);
        let (cy, cu, cv) = rgb_to_yuv(0, 255, 255);

        let mut in_pic = Picture::new_yuv420(VLC_CODEC_I420, 8, 2).expect("valid dims");
        for row in 0..2 {
            for col in 0..4 {
                in_pic.planes[Y_PLANE].pixels[row * 8 + col] = ry;
                in_pic.planes[Y_PLANE].pixels[row * 8 + 4 + col] = cy;
            }
        }
        for col in 0..2 {
            in_pic.planes[U_PLANE].pixels[col] = ru;
            in_pic.planes[U_PLANE].pixels[2 + col] = cu;
            in_pic.planes[V_PLANE].pixels[col] = rv;
            in_pic.planes[V_PLANE].pixels[2 + col] = cv;
        }

        let filter = AnaglyphFilter::create(VLC_CODEC_I420, Some("red-cyan")).unwrap();
        let out_pic = filter.filter_frame(&in_pic).unwrap();

        assert!(out_pic.planes[Y_PLANE].pixels.iter().all(|&y| y >= 230));
        for (&u, &v) in out_pic.planes[U_PLANE]
            .pixels
            .iter()
            .zip(out_pic.planes[V_PLANE].pixels.iter())
        {
            assert!((i32::from(u) - 128).abs() <= 2);
            assert!((i32::from(v) - 128).abs() <= 2);
        }
    }

    #[test]
    fn shared_channel_averaging_in_magenta_cyan() {
        // Magenta-cyan shares blue (0x0000ff) between left (0xff00ff) and right (0x00ffff).
        // Left = pure blue (0, 0, 255), Right = black (0, 0, 0) -> averaged blue ~ 127.
        let (by, bu, bv) = rgb_to_yuv(0, 0, 255);
        let (ky, ku, kv) = rgb_to_yuv(0, 0, 0);

        let mut in_pic = Picture::new_yuv420(VLC_CODEC_YV12, 4, 2).unwrap();
        in_pic.planes[Y_PLANE].pixels.copy_from_slice(&[
            by, by, ky, ky,
            by, by, ky, ky,
        ]);
        in_pic.planes[U_PLANE].pixels.copy_from_slice(&[bu, ku]);
        in_pic.planes[V_PLANE].pixels.copy_from_slice(&[bv, kv]);

        let filter = AnaglyphFilter::create(VLC_CODEC_YV12, Some("magenta-cyan")).unwrap();
        let out_pic = filter.filter_frame(&in_pic).unwrap();

        let (r, g, b) = yuv_to_rgb(
            out_pic.planes[Y_PLANE].pixels[0],
            out_pic.planes[U_PLANE].pixels[0],
            out_pic.planes[V_PLANE].pixels[0],
        );
        assert!(r <= 4 && g <= 4);
        assert!((120..=135).contains(&b), "expected ~127 blue, got {b}");
    }
}
