//! Pure-Rust port of `videolan/vlc` `modules/video_filter/grain.c`.
//!
//! Adds band-limited filtered Gaussian film grain to planar 8-bit YUV video frames.
//!
//! Upstream provenance:
//! - Source: `modules/video_filter/grain.c` (Copyright (C) 2010 Laurent Aimar)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::f64::consts::PI;
use std::sync::Mutex;

use crate::prelude::*;

/// Size of the square noise bank in pixels (`BANK_SIZE`).
pub const BANK_SIZE: usize = 64;

/// Configuration prefix (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "grain-";

/// Minimum allowed Gaussian noise variance (`VARIANCE_MIN`).
pub const VARIANCE_MIN: f64 = 0.0;
/// Maximum allowed Gaussian noise variance (`VARIANCE_MAX`).
pub const VARIANCE_MAX: f64 = 10.0;
/// Default Gaussian noise variance.
pub const VARIANCE_DEFAULT: f64 = 2.0;

/// Minimum allowed grain period in pixels (`PERIOD_MIN`).
pub const PERIOD_MIN: usize = 1;
/// Maximum allowed grain period in pixels (`PERIOD_MAX`).
pub const PERIOD_MAX: usize = BANK_SIZE;
/// Default minimal period in pixels.
pub const PERIOD_MIN_DEFAULT: usize = 1;
/// Default maximal period in pixels (`3 * PERIOD_MAX / 4`).
pub const PERIOD_MAX_DEFAULT: usize = 3 * PERIOD_MAX / 4;

/// Block dimension used when blending noise onto a plane (`BLEND_SIZE`).
pub const BLEND_SIZE: usize = 8;

/// Default initial xorshift32 PRNG seed (`URAND_SEED`).
pub const URAND_SEED: u32 = 2_463_534_242;

/// Chroma description subset required by the grain filter (`vlc_chroma_description_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaDescription {
    pub fcc: VlcFourcc,
    pub plane_count: usize,
    pub pixel_size: usize,
}

impl ChromaDescription {
    /// Creates a chroma description with the given FourCC, plane count, and pixel byte size.
    pub const fn new(fcc: VlcFourcc, plane_count: usize, pixel_size: usize) -> Self {
        Self {
            fcc,
            plane_count,
            pixel_size,
        }
    }
}

/// Single image plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_pitch: usize,
    pub visible_lines: usize,
}

impl Plane {
    /// Allocates a zeroed plane with tightly packed pitch (`pitch == visible_pitch`).
    pub fn new(visible_pitch: usize, visible_lines: usize) -> Self {
        Self::with_pitch(visible_pitch, visible_pitch, visible_lines)
    }

    /// Allocates a zeroed plane with an explicit row stride (`pitch >= visible_pitch`).
    pub fn with_pitch(pitch: usize, visible_pitch: usize, visible_lines: usize) -> Self {
        let effective_pitch = pitch.max(visible_pitch);
        Self {
            pixels: vec![0u8; effective_pitch.saturating_mul(visible_lines)],
            pitch: effective_pitch,
            visible_pitch,
            visible_lines,
        }
    }

    /// Validates that the backing buffer covers `visible_lines` rows of `visible_pitch` bytes.
    pub fn validate(&self) -> VlcResult<()> {
        if self.visible_pitch > self.pitch {
            return Err(VlcError::InvalidArg(format!(
                "visible_pitch ({}) exceeds pitch ({})",
                self.visible_pitch, self.pitch
            )));
        }
        if self.visible_lines > 0 && self.visible_pitch > 0 {
            let required = (self.visible_lines - 1)
                .checked_mul(self.pitch)
                .and_then(|v| v.checked_add(self.visible_pitch))
                .ok_or_else(|| VlcError::InvalidArg("plane dimensions overflow".into()))?;
            if required > self.pixels.len() {
                return Err(VlcError::InvalidArg(format!(
                    "plane buffer too small: need {required} bytes, have {}",
                    self.pixels.len()
                )));
            }
        }
        Ok(())
    }

    /// Copies visible pixels from `src` into `self` (`plane_CopyPixels`).
    pub fn copy_pixels_from(&mut self, src: &Plane) -> VlcResult<()> {
        src.validate()?;
        self.validate()?;
        let lines = self.visible_lines.min(src.visible_lines);
        let width = self.visible_pitch.min(src.visible_pitch);
        for y in 0..lines {
            let src_off = y * src.pitch;
            let dst_off = y * self.pitch;
            self.pixels[dst_off..dst_off + width]
                .copy_from_slice(&src.pixels[src_off..src_off + width]);
        }
        Ok(())
    }
}

/// Planar video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub chroma: ChromaDescription,
    pub planes: Vec<Plane>,
}

impl Picture {
    /// Creates a new picture with the given chroma description and planes.
    pub fn new(chroma: ChromaDescription, planes: Vec<Plane>) -> Self {
        Self { chroma, planes }
    }
}

/// Configuration parameters for [`GrainFilter`].
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct GrainConfig {
    /// Noise variance in `[VARIANCE_MIN, VARIANCE_MAX]`.
    pub variance: f64,
    /// Minimal noise grain period in pixels in `[PERIOD_MIN, PERIOD_MAX]`.
    pub period_min: usize,
    /// Maximal noise grain period in pixels in `[PERIOD_MIN, PERIOD_MAX]`.
    pub period_max: usize,
    /// Whether chroma (U/V) planes are filtered (`true` in upstream `Open`).
    pub is_uv_filtered: bool,
}

impl Default for GrainConfig {
    fn default() -> Self {
        Self {
            variance: VARIANCE_DEFAULT,
            period_min: PERIOD_MIN_DEFAULT,
            period_max: PERIOD_MAX_DEFAULT,
            is_uv_filtered: true,
        }
    }
}

/// Fast xorshift[13,17,5] pseudo-random number generator (`urand`).
#[inline]
pub fn urand(seed: &mut u32) -> u32 {
    let mut s = *seed;
    s ^= s << 13;
    s ^= s >> 17;
    s ^= s << 5;
    *seed = s;
    s
}

/// Uniform random value in `[0.0, 1.0]` (`drand`).
#[inline]
pub fn drand(seed: &mut u32) -> f64 {
    urand(seed) as f64 / (u32::MAX as f64)
}

/// Pair of independent standard Gaussian random values (mean 0, variance 1) (`grand`).
pub fn grand(seed: &mut u32) -> (f64, f64) {
    if *seed == 0 {
        return (0.0, 0.0);
    }
    loop {
        let u1 = 2.0 * drand(seed) - 1.0;
        let u2 = 2.0 * drand(seed) - 1.0;
        let s = u1 * u1 + u2 * u2;
        if s > 0.0 && s < 1.0 {
            let factor = (-2.0 * s.ln() / s).sqrt();
            return (u1 * factor, u2 * factor);
        }
    }
}

/// Clamps a signed integer to an 8-bit unsigned sample (`clip_uint8_vlc`).
#[inline]
pub fn clip_uint8_vlc(v: i32) -> u8 {
    v.clamp(0, 255) as u8
}

/// Blends a `w x h` noise patch from `noise` (strided by [`BANK_SIZE`]) onto `src` into `dst`
/// (`BlockBlend` / `BlockBlendC`).
pub fn block_blend(
    dst: &mut [u8],
    dst_pitch: usize,
    src: &[u8],
    src_pitch: usize,
    noise: &[i16],
    w: usize,
    h: usize,
) {
    for y in 0..h {
        let dst_row = y * dst_pitch;
        let src_row = y * src_pitch;
        let noise_row = y * BANK_SIZE;
        for x in 0..w {
            let val = src[src_row + x] as i32 + noise[noise_row + x] as i32;
            dst[dst_row + x] = clip_uint8_vlc(val);
        }
    }
}

/// Scales signed 7-bit+sign noise values in `src` by an 8-bit fixed-point `scale` (`Scale`).
pub fn scale_bank(dst: &mut [i16], src: &[i16], scale: i32) {
    const N: usize = BANK_SIZE;
    const SHIFT: i32 = 7 + 8;
    const ROUND: i32 = (1 << (SHIFT - 1)) - 1;

    assert!(dst.len() >= N * N && src.len() >= N * N);

    for idx in 0..(N * N) {
        let v = src[idx] as i32;
        let vq = if v >= 0 {
            (v * scale + ROUND) >> SHIFT
        } else {
            -((-v * scale + ROUND) >> SHIFT)
        };
        dst[idx] = vq.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
    }
}

/// Generates a band-limited Gaussian noise bank in `[-127, 127]` (scaled up by 127) via 2D IDCT
/// (`Generate`).
pub fn generate_bank(
    bank: &mut [i16],
    h_min: usize,
    h_max: usize,
    v_min: usize,
    v_max: usize,
) -> VlcResult<()> {
    const N: usize = BANK_SIZE;
    if bank.len() < N * N {
        return Err(VlcError::InvalidArg(format!(
            "noise bank must have at least {} elements",
            N * N
        )));
    }

    let mut gn = vec![0.0_f64; N * N];
    let mut cij = vec![0.0_f64; N * N];
    let mut tmp = vec![0.0_f64; N * N];

    // Create a Gaussian noise matrix.
    let mut seed = URAND_SEED;
    for y in 0..N {
        for x in 0..(N / 2) {
            let (r1, r2) = grand(&mut seed);
            gn[y * N + 2 * x] = r1;
            gn[y * N + 2 * x + 1] = r2;
        }
    }

    // Clear non-selected frequencies; only the central band is kept.
    let mut zero: usize = 0;
    for y in 0..N {
        for x in 0..N {
            if (x < h_min && y < v_min) || x > h_max || y > v_max {
                gn[y * N + x] = 0.0;
                zero += 1;
            }
        }
    }
    let kept = N * N - zero;
    if kept == 0 {
        return Err(VlcError::InvalidArg(
            "empty frequency band: all coefficients zeroed".into(),
        ));
    }
    let correction = ((N * N) as f64 / kept as f64).sqrt();

    // Filter the Gaussian noise using an IDCT: C * GN * C^T.
    for i in 0..N {
        let alpha = if i == 0 {
            (1.0_f64 / N as f64).sqrt()
        } else {
            (2.0_f64 / N as f64).sqrt()
        };
        for j in 0..N {
            cij[i * N + j] = if i == 0 {
                alpha
            } else {
                alpha * (((2 * j + 1) * i) as f64 * PI / 2.0 / N as f64).cos()
            };
        }
    }

    for i in 0..N {
        for j in 0..N {
            let mut v = 0.0_f64;
            for k in 0..N {
                v += gn[i * N + k] * cij[k * N + j];
            }
            tmp[i * N + j] = v;
        }
    }

    for i in 0..N {
        for j in 0..N {
            let mut v = 0.0_f64;
            for k in 0..N {
                v += cij[k * N + i] * tmp[k * N + j];
            }
            // Symmetric rounding without zero bias.
            let vq = if v >= 0.0 {
                (v * correction * 127.0 + 0.5) as i32
            } else {
                -(((-v) * correction * 127.0 + 0.5) as i32)
            };
            bank[i * N + j] = vq.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
        }
    }

    Ok(())
}

/// Validates that a chroma format is supported by the grain filter (`Open` chroma check).
pub fn validate_chroma(chroma: &ChromaDescription) -> VlcResult<()> {
    if chroma.plane_count < 3 || chroma.pixel_size != 1 {
        return Err(VlcError::Unsupported(format!(
            "Unsupported chroma ({})",
            chroma.fcc
        )));
    }
    Ok(())
}

/// Stateful film grain video filter (`filter_sys_t`).
#[derive(Debug)]
pub struct GrainFilter {
    is_uv_filtered: bool,
    seed: u32,
    scale: i32,
    bank: Vec<i16>,
    bank_y: Vec<i16>,
    bank_uv: Vec<i16>,
    variance_cfg: Mutex<f64>,
}

impl GrainFilter {
    /// Opens and initializes a [`GrainFilter`] (`Open`).
    pub fn open(chroma: &ChromaDescription, config: GrainConfig) -> VlcResult<Self> {
        validate_chroma(chroma)?;

        let mut bank = vec![0_i16; BANK_SIZE * BANK_SIZE];
        let bank_y = vec![0_i16; BANK_SIZE * BANK_SIZE];
        let bank_uv = vec![0_i16; BANK_SIZE * BANK_SIZE];

        let cutoff_low = (BANK_SIZE as isize - config.period_max as isize)
            .clamp(1, (BANK_SIZE - 1) as isize) as usize;
        let cutoff_high = (BANK_SIZE as isize - config.period_min as isize)
            .clamp(1, (BANK_SIZE - 1) as isize) as usize;

        generate_bank(&mut bank, cutoff_low, cutoff_high, cutoff_low, cutoff_high)?;

        Ok(Self {
            is_uv_filtered: config.is_uv_filtered,
            seed: URAND_SEED,
            scale: -1,
            bank,
            bank_y,
            bank_uv,
            variance_cfg: Mutex::new(config.variance),
        })
    }

    /// Updates the runtime grain variance (`Callback`).
    pub fn set_variance(&self, variance: f64) -> VlcResult<()> {
        let mut guard = self
            .variance_cfg
            .lock()
            .map_err(|_| VlcError::Generic("grain variance mutex poisoned".into()))?;
        *guard = variance;
        Ok(())
    }

    /// Updates variance from a dynamic [`VlcValue`] (`Callback`).
    pub fn set_variance_value(&self, newval: &VlcValue) -> VlcResult<()> {
        match *newval {
            VlcValue::Float(v) => self.set_variance(v as f64),
            VlcValue::Int(v) => self.set_variance(v as f64),
            _ => Err(VlcError::BadVar),
        }
    }

    /// Returns the currently configured (unclipped) variance.
    pub fn variance(&self) -> VlcResult<f64> {
        let guard = self
            .variance_cfg
            .lock()
            .map_err(|_| VlcError::Generic("grain variance mutex poisoned".into()))?;
        Ok(*guard)
    }

    /// Returns the current fixed-point scale factor (`-1` before the first filtered frame).
    pub fn scale(&self) -> i32 {
        self.scale
    }

    /// Returns the read-only unscaled noise bank (`BANK_SIZE * BANK_SIZE`).
    pub fn bank(&self) -> &[i16] {
        &self.bank
    }

    /// Applies film grain to `src` and writes the result into `dst` (`Filter`).
    pub fn filter(&mut self, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
        validate_chroma(&src.chroma)?;
        validate_chroma(&dst.chroma)?;
        if src.planes.len() != dst.planes.len() {
            return Err(VlcError::InvalidArg(format!(
                "plane count mismatch: src has {}, dst has {}",
                src.planes.len(),
                dst.planes.len()
            )));
        }

        let raw_variance = *self
            .variance_cfg
            .lock()
            .map_err(|_| VlcError::Generic("grain variance mutex poisoned".into()))?;
        let variance = raw_variance.clamp(VARIANCE_MIN, VARIANCE_MAX);

        let scale = (256.0 * variance.sqrt()) as i32;
        if scale != self.scale {
            self.scale = scale;
            scale_bank(&mut self.bank_y, &self.bank, self.scale);
            scale_bank(&mut self.bank_uv, &self.bank, self.scale / 2);
        }

        for (i, (src_plane, dst_plane)) in
            src.planes.iter().zip(dst.planes.iter_mut()).enumerate()
        {
            if i == 0 || self.is_uv_filtered {
                let bank = if i == 0 {
                    &self.bank_y
                } else {
                    &self.bank_uv
                };
                plane_filter(dst_plane, src_plane, bank, &mut self.seed)?;
            } else {
                dst_plane.copy_pixels_from(src_plane)?;
            }
        }

        Ok(())
    }

    /// Cleans up filter state (`Close`).
    pub fn close(self) {}
}

/// Applies block-randomized grain from `bank` onto a single plane (`PlaneFilter`).
pub fn plane_filter(
    dst: &mut Plane,
    src: &Plane,
    bank: &[i16],
    seed: &mut u32,
) -> VlcResult<()> {
    src.validate()?;
    dst.validate()?;
    if bank.len() < BANK_SIZE * BANK_SIZE {
        return Err(VlcError::InvalidArg(
            "noise bank smaller than BANK_SIZE * BANK_SIZE".into(),
        ));
    }
    if src.visible_pitch < dst.visible_pitch || src.visible_lines < dst.visible_lines {
        return Err(VlcError::InvalidArg(
            "source plane smaller than destination plane".into(),
        ));
    }

    let range = (BANK_SIZE - BLEND_SIZE + 1) as u32;
    let mut y = 0;
    while y < dst.visible_lines {
        let mut x = 0;
        while x < dst.visible_pitch {
            let bx = (urand(seed) % range) as usize;
            let by = (urand(seed) % range) as usize;
            let noise = &bank[(by * BANK_SIZE + bx)..];

            let w = (dst.visible_pitch - x).min(BLEND_SIZE);
            let h = (dst.visible_lines - y).min(BLEND_SIZE);

            let src_slice = &src.pixels[(y * src.pitch + x)..];
            let dst_slice = &mut dst.pixels[(y * dst.pitch + x)..];

            block_blend(dst_slice, dst.pitch, src_slice, src.pitch, noise, w, h);

            x += BLEND_SIZE;
        }
        y += BLEND_SIZE;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn i420_chroma() -> ChromaDescription {
        ChromaDescription::new(VlcFourcc::from_bytes(*b"I420"), 3, 1)
    }

    fn make_test_picture(width: usize, height: usize, y_val: u8, u_val: u8, v_val: u8) -> Picture {
        let chroma = i420_chroma();
        let mut y = Plane::new(width, height);
        y.pixels.fill(y_val);
        let mut u = Plane::new(width / 2, height / 2);
        u.pixels.fill(u_val);
        let mut v = Plane::new(width / 2, height / 2);
        v.pixels.fill(v_val);
        Picture::new(chroma, vec![y, u, v])
    }

    #[test]
    fn rng_and_clip_match_upstream() {
        let mut seed = URAND_SEED;
        let a = urand(&mut seed);
        let b = urand(&mut seed);
        assert_ne!(a, b);
        assert_ne!(seed, 0);

        let (g1, g2) = grand(&mut seed);
        assert!(g1.is_finite() && g2.is_finite());

        assert_eq!(clip_uint8_vlc(-10), 0);
        assert_eq!(clip_uint8_vlc(0), 0);
        assert_eq!(clip_uint8_vlc(128), 128);
        assert_eq!(clip_uint8_vlc(300), 255);
    }

    #[test]
    fn open_rejects_unsupported_chroma() {
        let packed = ChromaDescription::new(VlcFourcc::from_bytes(*b"RV32"), 1, 4);
        assert!(GrainFilter::open(&packed, GrainConfig::default()).is_err());

        let planar_16bit = ChromaDescription::new(VlcFourcc::from_bytes(*b"I0AL"), 3, 2);
        assert!(GrainFilter::open(&planar_16bit, GrainConfig::default()).is_err());
    }

    #[test]
    fn zero_variance_preserves_pixels_exactly() {
        let chroma = i420_chroma();
        let cfg = GrainConfig {
            variance: 0.0,
            ..GrainConfig::default()
        };
        let mut filter = GrainFilter::open(&chroma, cfg).expect("open filter");
        let src = make_test_picture(19, 13, 120, 80, 160);
        let mut dst = make_test_picture(19, 13, 0, 0, 0);

        filter.filter(&src, &mut dst).expect("filter");
        assert_eq!(filter.scale(), 0);
        assert_eq!(dst.planes, src.planes);
    }

    #[test]
    fn nonzero_variance_adds_grain_and_respects_uv_flag() {
        let chroma = i420_chroma();
        let cfg = GrainConfig {
            variance: 4.0,
            is_uv_filtered: false,
            ..GrainConfig::default()
        };
        let mut filter = GrainFilter::open(&chroma, cfg).expect("open filter");
        let src = make_test_picture(32, 24, 128, 90, 140);
        let mut dst = make_test_picture(32, 24, 0, 0, 0);

        filter.filter(&src, &mut dst).expect("filter");
        assert_eq!(filter.scale(), 512);
        // Luma plane should have non-zero grain perturbations.
        assert_ne!(dst.planes[0].pixels, src.planes[0].pixels);
        // Chroma planes should be copied verbatim when is_uv_filtered is false.
        assert_eq!(dst.planes[1].pixels, src.planes[1].pixels);
        assert_eq!(dst.planes[2].pixels, src.planes[2].pixels);

        // Runtime variance callback update.
        filter
            .set_variance_value(&VlcValue::Float(25.0))
            .expect("update variance");
        assert_eq!(filter.variance().unwrap(), 25.0);
        filter.filter(&src, &mut dst).expect("filter clipped");
        // Clipped to VARIANCE_MAX (10.0) -> (256.0 * sqrt(10.0)) as i32 == 809.
        assert_eq!(filter.scale(), (256.0 * VARIANCE_MAX.sqrt()) as i32);
    }
}
