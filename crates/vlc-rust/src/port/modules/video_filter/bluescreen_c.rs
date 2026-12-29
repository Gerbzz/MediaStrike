//! Pure-Rust port of `videolan/vlc` `modules/video_filter/bluescreen.c`.
//!
//! Bluescreen (weather-channel-style chroma key) video filter for VLC.
//!
//! Upstream provenance:
//! - File: `modules/video_filter/bluescreen.c`
//! - Copyright (C) 2005-2007 VLC authors and VideoLAN
//! - Authors: Antoine Cellerier <dionoea at videolan tod org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;
use std::sync::Mutex;

use crate::prelude::*;

/// Module help text.
pub const BLUESCREEN_HELP: &str = "This effect, also known as \"greenscreen\" or \"chroma key\" blends \
the \"blue parts\" of the foreground image of the mosaic on the \
background (like weather forecasts). You can choose the \"key\" \
color for blending (blue by default).";

pub const BLUESCREEN_U_TEXT: &str = "Bluescreen U value";
pub const BLUESCREEN_U_LONGTEXT: &str =
    "\"U\" value for the bluescreen key color (in YUV values). From 0 to 255. Defaults to 120 for blue.";

pub const BLUESCREEN_V_TEXT: &str = "Bluescreen V value";
pub const BLUESCREEN_V_LONGTEXT: &str =
    "\"V\" value for the bluescreen key color (in YUV values). From 0 to 255. Defaults to 90 for blue.";

pub const BLUESCREEN_UTOL_TEXT: &str = "Bluescreen U tolerance";
pub const BLUESCREEN_UTOL_LONGTEXT: &str =
    "Tolerance of the bluescreen blender on color variations for the U plane. A value between 10 and 20 seems sensible.";

pub const BLUESCREEN_VTOL_TEXT: &str = "Bluescreen V tolerance";
pub const BLUESCREEN_VTOL_LONGTEXT: &str =
    "Tolerance of the bluescreen blender on color variations for the V plane. A value between 10 and 20 seems sensible.";

/// Configuration variable prefix (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "bluescreen-";

/// Filter option names (`ppsz_filter_options`).
pub const FILTER_OPTIONS: [&str; 4] = ["u", "v", "ut", "vt"];

/// Default key color and tolerance values.
pub const DEFAULT_U: u8 = 120;
pub const DEFAULT_V: u8 = 90;
pub const DEFAULT_UT: u8 = 17;
pub const DEFAULT_VT: u8 = 17;

/// Minimum post-convolution alpha value kept non-zero (`0xbf` = 191).
pub const ALPHA_THRESHOLD: u8 = 0xbf;

/// Sum of weights in the 5x5 Gaussian convolution kernel.
pub const GAUSSIAN_KERNEL_DIVISOR: u32 = 152;

/// `VLC_CODEC_YUVA`: Planar YUV 4:4:4 Y:U:V:A.
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");

/// Standard VLC picture plane indices.
pub const Y_PLANE: usize = 0;
pub const U_PLANE: usize = 1;
pub const V_PLANE: usize = 2;
pub const A_PLANE: usize = 3;

/// Clip an integer configuration value to `[0, 255]` (`VLC_CLIP(val, 0x00, 0xff)`).
#[inline]
pub const fn clip_u8(val: i64) -> u8 {
    if val < 0 {
        0
    } else if val > 255 {
        255
    } else {
        val as u8
    }
}

/// Planar graphic field (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub pixel_pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl Plane {
    /// Allocate a zero-initialized plane of `lines` rows and `pitch` bytes per row.
    pub fn new(lines: usize, pitch: usize) -> Self {
        let len = lines.saturating_mul(pitch);
        Self {
            pixels: vec![0; len],
            lines,
            pitch,
            pixel_pitch: 1,
            visible_lines: lines,
            visible_pitch: pitch,
        }
    }
}

/// Planar video picture (`picture_t`) carrying up to 4 planes (Y, U, V, A).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub chroma: VlcFourcc,
    pub planes: [Plane; 4],
    pub date: VlcTick,
}

impl Picture {
    /// Create a picture with the specified chroma and planes.
    pub fn new(chroma: VlcFourcc, planes: [Plane; 4]) -> Self {
        Self {
            chroma,
            planes,
            date: VLC_TICK_INVALID,
        }
    }

    /// Create a `VLC_CODEC_YUVA` picture with identical dimensions for all 4 planes.
    pub fn new_yuva(lines: usize, pitch: usize) -> Self {
        Self {
            chroma: VLC_CODEC_YUVA,
            planes: [
                Plane::new(lines, pitch),
                Plane::new(lines, pitch),
                Plane::new(lines, pitch),
                Plane::new(lines, pitch),
            ],
            date: VLC_TICK_INVALID,
        }
    }
}

/// Runtime parameters for the bluescreen chroma-key filter.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct BluescreenParams {
    pub u: u8,
    pub v: u8,
    pub ut: u8,
    pub vt: u8,
}

impl Default for BluescreenParams {
    fn default() -> Self {
        Self {
            u: DEFAULT_U,
            v: DEFAULT_V,
            ut: DEFAULT_UT,
            vt: DEFAULT_VT,
        }
    }
}

impl BluescreenParams {
    /// Construct parameters from a VLC configuration map, clipping integers to `0..=255`.
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> Self {
        let mut params = Self::default();
        if let Some(VlcValue::Int(val)) = vars.get("bluescreen-u") {
            params.u = clip_u8(*val);
        }
        if let Some(VlcValue::Int(val)) = vars.get("bluescreen-v") {
            params.v = clip_u8(*val);
        }
        if let Some(VlcValue::Int(val)) = vars.get("bluescreen-ut") {
            params.ut = clip_u8(*val);
        }
        if let Some(VlcValue::Int(val)) = vars.get("bluescreen-vt") {
            params.vt = clip_u8(*val);
        }
        params
    }

    /// Compute inclusive-exclusive bounds `(umin, umax, vmin, vmax)` matching `Filter`.
    #[inline]
    pub const fn chroma_bounds(self) -> (u8, u8, u8, u8) {
        (
            self.u.saturating_sub(self.ut),
            self.u.saturating_add(self.ut),
            self.v.saturating_sub(self.vt),
            self.v.saturating_add(self.vt),
        )
    }
}

/// Pure-Rust state for `filter_sys_t` in `modules/video_filter/bluescreen.c`.
#[derive(Debug)]
pub struct BluescreenFilter {
    params: Mutex<BluescreenParams>,
    at_buf: Vec<u8>,
}

impl BluescreenFilter {
    /// Port of `Create(filter_t *)`.
    ///
    /// Rejects any input chroma other than `VLC_CODEC_YUVA`.
    pub fn create(in_chroma: VlcFourcc, params: BluescreenParams) -> VlcResult<Self> {
        if in_chroma != VLC_CODEC_YUVA {
            return Err(VlcError::Unsupported(format!(
                "Unsupported input chroma \"{in_chroma}\". Bluescreen can only use \"YUVA\"."
            )));
        }
        Ok(Self {
            params: Mutex::new(params),
            at_buf: Vec::new(),
        })
    }

    /// Create a filter by reading `bluescreen-{u,v,ut,vt}` from a variable map.
    pub fn create_from_vars(
        in_chroma: VlcFourcc,
        vars: &HashMap<String, VlcValue>,
    ) -> VlcResult<Self> {
        Self::create(in_chroma, BluescreenParams::from_vars(vars))
    }

    /// Return a snapshot of the current bluescreen parameters.
    pub fn params(&self) -> VlcResult<BluescreenParams> {
        let guard = self
            .params
            .lock()
            .map_err(|_| VlcError::Generic("bluescreen mutex poisoned".to_string()))?;
        Ok(*guard)
    }

    /// Port of `BluescreenCallback`: update `bluescreen-{u,v,ut,vt}` on the fly.
    pub fn set_var(&self, var_name: &str, newval: &VlcValue) -> VlcResult<()> {
        let VlcValue::Int(raw) = *newval else {
            return Err(VlcError::BadVar);
        };
        let clipped = clip_u8(raw);

        let mut guard = self
            .params
            .lock()
            .map_err(|_| VlcError::Generic("bluescreen mutex poisoned".to_string()))?;

        match var_name {
            "bluescreen-u" => guard.u = clipped,
            "bluescreen-v" => guard.v = clipped,
            "bluescreen-ut" => guard.ut = clipped,
            "bluescreen-vt" => guard.vt = clipped,
            _ => return Err(VlcError::NoVar),
        }
        Ok(())
    }

    /// Port of `Filter(filter_t *, picture_t *)`.
    ///
    /// Thresholds the `U` and `V` planes against the configured key range to build
    /// a binary mask in `at_buf`, applies a 5x5 Gaussian blur (divisor 152), and
    /// clamps blurred alpha values below `0xbf` to `0x00` into `A_PLANE`.
    pub fn filter(&mut self, pic: &mut Picture) -> VlcResult<()> {
        if pic.chroma != VLC_CODEC_YUVA {
            return Err(VlcError::Unsupported(format!(
                "Unsupported input chroma \"{}\". Bluescreen can only use \"YUVA\".",
                pic.chroma
            )));
        }

        let lines = pic.planes[A_PLANE].lines;
        let pitch = pic.planes[A_PLANE].pitch;
        let plane_len = lines
            .checked_mul(pitch)
            .ok_or_else(|| VlcError::InvalidArg("plane dimensions overflow".to_string()))?;

        if pic.planes[A_PLANE].pixels.len() < plane_len
            || pic.planes[U_PLANE].pixels.len() < plane_len
            || pic.planes[V_PLANE].pixels.len() < plane_len
        {
            return Err(VlcError::InvalidArg(
                "YUVA plane buffer smaller than lines * pitch".to_string(),
            ));
        }

        self.at_buf.resize(plane_len, 0);

        let (umin, umax, vmin, vmax) = {
            let guard = self
                .params
                .lock()
                .map_err(|_| VlcError::Generic("bluescreen mutex poisoned".to_string()))?;
            guard.chroma_bounds()
        };

        let p_u = &pic.planes[U_PLANE].pixels[..plane_len];
        let p_v = &pic.planes[V_PLANE].pixels[..plane_len];
        let p_at = &mut self.at_buf[..plane_len];

        for i in 0..plane_len {
            if p_u[i] < umax && p_u[i] > umin && p_v[i] < vmax && p_v[i] > vmin {
                p_at[i] = 0x00;
            } else {
                p_at[i] = 0xff;
            }
        }

        let p_a = &mut pic.planes[A_PLANE].pixels[..plane_len];

        // Gaussian convolution to make it look cleaner.
        let top_clear_rows = lines.min(2);
        p_a[..top_clear_rows * pitch].fill(0x00);

        if lines > 4 {
            for i in 2..(lines - 2) {
                let row = i * pitch;
                if pitch >= 1 {
                    p_a[row] = 0x00;
                }
                if pitch >= 2 {
                    p_a[row + 1] = 0x00;
                }
                if pitch > 4 {
                    let r_m2 = (i - 2) * pitch;
                    let r_m1 = (i - 1) * pitch;
                    let r_0 = row;
                    let r_p1 = (i + 1) * pitch;
                    let r_p2 = (i + 2) * pitch;

                    for j in 2..(pitch - 2) {
                        let sum: u32 =
                            // 2 rows up
                            ((p_at[r_m2 + j - 2] as u32) << 1)
                                + ((p_at[r_m2 + j - 1] as u32) << 2)
                                + ((p_at[r_m2 + j] as u32) << 2)
                                + ((p_at[r_m2 + j + 1] as u32) << 2)
                                + ((p_at[r_m2 + j + 2] as u32) << 1)
                            // 1 row up
                                + ((p_at[r_m1 + j - 2] as u32) << 2)
                                + ((p_at[r_m1 + j - 1] as u32) << 3)
                                + (p_at[r_m1 + j] as u32) * 12
                                + ((p_at[r_m1 + j + 1] as u32) << 3)
                                + ((p_at[r_m1 + j + 2] as u32) << 2)
                            // current row
                                + ((p_at[r_0 + j - 2] as u32) << 2)
                                + (p_at[r_0 + j - 1] as u32) * 12
                                + ((p_at[r_0 + j] as u32) << 4)
                                + (p_at[r_0 + j + 1] as u32) * 12
                                + ((p_at[r_0 + j + 2] as u32) << 2)
                            // 1 row down
                                + ((p_at[r_p1 + j - 2] as u32) << 2)
                                + ((p_at[r_p1 + j - 1] as u32) << 3)
                                + (p_at[r_p1 + j] as u32) * 12
                                + ((p_at[r_p1 + j + 1] as u32) << 3)
                                + ((p_at[r_p1 + j + 2] as u32) << 2)
                            // 2 rows down
                                + ((p_at[r_p2 + j - 2] as u32) << 1)
                                + ((p_at[r_p2 + j - 1] as u32) << 2)
                                + ((p_at[r_p2 + j] as u32) << 2)
                                + ((p_at[r_p2 + j + 1] as u32) << 2)
                                + ((p_at[r_p2 + j + 2] as u32) << 1);

                        let blurred = (sum / GAUSSIAN_KERNEL_DIVISOR) as u8;
                        p_a[r_0 + j] = if blurred < ALPHA_THRESHOLD {
                            0x00
                        } else {
                            blurred
                        };
                    }
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_yuva_chroma_and_clips_vars() {
        let i420 = VlcFourcc::from_bytes(*b"I420");
        assert!(matches!(
            BluescreenFilter::create(i420, BluescreenParams::default()),
            Err(VlcError::Unsupported(_))
        ));

        let mut vars = HashMap::new();
        vars.insert("bluescreen-u".to_string(), VlcValue::Int(-10));
        vars.insert("bluescreen-v".to_string(), VlcValue::Int(300));
        vars.insert("bluescreen-ut".to_string(), VlcValue::Int(20));
        let filter = BluescreenFilter::create_from_vars(VLC_CODEC_YUVA, &vars).unwrap();
        assert_eq!(
            filter.params().unwrap(),
            BluescreenParams {
                u: 0,
                v: 255,
                ut: 20,
                vt: DEFAULT_VT,
            }
        );

        filter.set_var("bluescreen-vt", &VlcValue::Int(42)).unwrap();
        assert_eq!(filter.params().unwrap().vt, 42);
        assert!(matches!(
            filter.set_var("bluescreen-unknown", &VlcValue::Int(1)),
            Err(VlcError::NoVar)
        ));
    }

    #[test]
    fn chroma_keys_blue_region_and_keeps_foreground_opaque() {
        let mut filter =
            BluescreenFilter::create(VLC_CODEC_YUVA, BluescreenParams::default()).unwrap();
        // 8x8 YUVA frame: uniform blue-screen background (U=120, V=90) keys out to 0x00.
        let mut pic = Picture::new_yuva(8, 8);
        pic.planes[U_PLANE].pixels.fill(120);
        pic.planes[V_PLANE].pixels.fill(90);

        filter.filter(&mut pic).unwrap();
        assert!(pic.planes[A_PLANE].pixels.iter().all(|&a| a == 0x00));

        // Now make all pixels non-key foreground (U=200, V=200)
        pic.planes[U_PLANE].pixels.fill(200);
        pic.planes[V_PLANE].pixels.fill(200);
        filter.filter(&mut pic).unwrap();

        // Top 2 rows and left 2 cols of interior rows are cleared; interior [2..6, 2..6] is 0xff
        for r in 0..8 {
            for c in 0..8 {
                let a = pic.planes[A_PLANE].pixels[r * 8 + c];
                if (2..6).contains(&r) && (2..6).contains(&c) {
                    assert_eq!(a, 0xff, "expected opaque at ({r},{c})");
                } else if r < 2 || ((2..6).contains(&r) && c < 2) {
                    assert_eq!(a, 0x00, "expected cleared border at ({r},{c})");
                }
            }
        }
    }

    #[test]
    fn gaussian_edge_suppression_threshold_applies() {
        // Test the exact 5x5 convolution + `< 0xbf` cutoff on an isolated single foreground pixel.
        let mut filter =
            BluescreenFilter::create(VLC_CODEC_YUVA, BluescreenParams::default()).unwrap();
        let mut pic = Picture::new_yuva(7, 7);
        pic.planes[U_PLANE].pixels.fill(120);
        pic.planes[V_PLANE].pixels.fill(90);
        // Single foreground pixel at center (3, 3): kernel weight 16/152 * 255 = 26 < 0xbf -> 0x00
        pic.planes[U_PLANE].pixels[3 * 7 + 3] = 220;
        pic.planes[V_PLANE].pixels[3 * 7 + 3] = 220;

        filter.filter(&mut pic).unwrap();
        assert_eq!(pic.planes[A_PLANE].pixels[3 * 7 + 3], 0x00);

        // Make a 5x5 foreground block in the 7x7 frame except 1 corner pixel -> (152-2)*255/152 = 251 >= 0xbf
        pic.planes[U_PLANE].pixels.fill(220);
        pic.planes[V_PLANE].pixels.fill(220);
        pic.planes[U_PLANE].pixels[1 * 7 + 1] = 120;
        pic.planes[V_PLANE].pixels[1 * 7 + 1] = 90;

        filter.filter(&mut pic).unwrap();
        assert_eq!(pic.planes[A_PLANE].pixels[3 * 7 + 3], 251);
    }
}
