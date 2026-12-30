//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/fast_gaussian_blur_template.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/util/fast_gaussian_blur_template.h`
//! - Original author: Basile Fraboni (2017-2022), based on Ivan Kutskir (2014)
//! - Upstream license: MIT (as included in `videolan/vlc`, distributed under LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Linear-time fast Gaussian blur approximation performed via multiple separable
//! box-blur passes and cache-blocked 2D transpositions. By the central limit
//! theorem, repeated box-blur passes converge toward a true Gaussian blur;
//! three passes (biquadratic filter) suffice in practice.

use crate::prelude::{VlcError, VlcResult};

/// Default maximum supported channel count in the dispatcher.
pub const MAX_CHANNELS: usize = 4;

/// Default maximum supported pass count in the runtime dispatcher.
pub const MAX_PASSES: usize = 10;

/// Cache-blocking tile target byte/element factor (`256 / C`) used by [`flip_block`].
const FLIP_BLOCK_FACTOR: usize = 256;

/// Border handling policies for separable box-blur passes.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Border {
    /// Clamp out-of-bounds reads to the nearest edge pixel (`kExtend`).
    Extend,
    /// Crop the averaging kernel to the in-bounds support (`kKernelCrop`).
    KernelCrop,
    /// Mirror without repeating edge pixels (`kMirror`, default).
    #[default]
    Mirror,
    /// Wrap coordinates modulo row length (`kWrap`).
    Wrap,
}

/// Kernel size classification relative to image row width `w`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Kernel {
    /// Small kernel: `r < w / 2` (and `2*r + 1 <= w`).
    Small,
    /// Medium kernel: `w / 2 <= r < w`.
    Mid,
    /// Large kernel: `r >= w`.
    Large,
}

impl Kernel {
    /// Classify box radius `r` against row width `w`.
    #[inline]
    pub const fn classify(w: usize, r: usize) -> Self {
        if r < w / 2 {
            Self::Small
        } else if r < w {
            Self::Mid
        } else {
            Self::Large
        }
    }
}

/// Helper to compute wrapped and mirrored array indices within `[begin, end)`.
pub struct Index;

impl Index {
    /// Wrap `index` cyclically into `[begin, end)`.
    ///
    /// Matches upstream `Index::wrap(begin, end, index)` for row slices where
    /// `begin` is a multiple of `end - begin`, and handles general `[begin, end)`
    /// intervals without integer overflow.
    #[inline]
    pub fn wrap(begin: isize, end: isize, index: isize) -> isize {
        let length = end - begin;
        if length <= 0 {
            return begin;
        }
        begin + (index - begin).rem_euclid(length)
    }

    /// Mirror `index` without edge repetition into `[begin, end)`.
    ///
    /// Matches upstream `Index::mirror(begin, end, index)`, with an explicit
    /// guard when `end - begin <= 1` to avoid division by zero.
    #[inline]
    pub fn mirror(begin: isize, end: isize, index: isize) -> isize {
        if index >= begin && index < end {
            return index;
        }
        let length = end - begin;
        if length <= 1 {
            return begin;
        }
        let last = end - 1;
        let slength = length - 1;
        let pindex = if index < begin {
            last - index + slength
        } else {
            index - begin
        };
        let repeat = pindex / slength;
        let modulo = pindex % slength;
        if repeat % 2 != 0 {
            slength - modulo + begin
        } else {
            modulo + begin
        }
    }
}

/// Sample type supported by fast Gaussian blur buffers.
///
/// Mirrors the C++ template `calc_type` distinction:
/// - Integral types accumulate in wide signed integers (`i64`) and add `0.5`
///   during normalization to avoid darkening/truncation bias.
/// - Floating-point types accumulate in `f32`/`f64` without rounding bias.
pub trait BlurSample: Copy + Default {
    /// Accumulator type used inside sliding box-blur sums.
    type Acc: Copy + Default;

    /// Convert a pixel sample into the accumulator domain.
    fn to_acc(self) -> Self::Acc;

    /// Return the additive identity in the accumulator domain.
    fn acc_zero() -> Self::Acc;

    /// Add two accumulators.
    fn acc_add(a: Self::Acc, b: Self::Acc) -> Self::Acc;

    /// Subtract two accumulators (`a - b`).
    fn acc_sub(a: Self::Acc, b: Self::Acc) -> Self::Acc;

    /// Scale an accumulator by an integer count `k`.
    fn acc_mul_usize(a: Self::Acc, k: usize) -> Self::Acc;

    /// Normalize an accumulator by `inv_norm` (`f32`) back into `Self`.
    fn from_acc_norm(acc: Self::Acc, inv_norm: f32) -> Self;

    /// Normalize an accumulator by `inv_norm` (`f64`) back into `Self`.
    fn from_acc_norm_f64(acc: Self::Acc, inv_norm: f64) -> Self;
}

impl BlurSample for u8 {
    type Acc = i64;

    #[inline]
    fn to_acc(self) -> i64 {
        self as i64
    }

    #[inline]
    fn acc_zero() -> i64 {
        0
    }

    #[inline]
    fn acc_add(a: i64, b: i64) -> i64 {
        a + b
    }

    #[inline]
    fn acc_sub(a: i64, b: i64) -> i64 {
        a - b
    }

    #[inline]
    fn acc_mul_usize(a: i64, k: usize) -> i64 {
        a * (k as i64)
    }

    #[inline]
    fn from_acc_norm(acc: i64, inv_norm: f32) -> Self {
        ((acc as f32) * inv_norm + 0.5_f32).clamp(0.0, u8::MAX as f32) as u8
    }

    #[inline]
    fn from_acc_norm_f64(acc: i64, inv_norm: f64) -> Self {
        ((acc as f64) * inv_norm + 0.5_f64).clamp(0.0, u8::MAX as f64) as u8
    }
}

impl BlurSample for u16 {
    type Acc = i64;

    #[inline]
    fn to_acc(self) -> i64 {
        self as i64
    }

    #[inline]
    fn acc_zero() -> i64 {
        0
    }

    #[inline]
    fn acc_add(a: i64, b: i64) -> i64 {
        a + b
    }

    #[inline]
    fn acc_sub(a: i64, b: i64) -> i64 {
        a - b
    }

    #[inline]
    fn acc_mul_usize(a: i64, k: usize) -> i64 {
        a * (k as i64)
    }

    #[inline]
    fn from_acc_norm(acc: i64, inv_norm: f32) -> Self {
        ((acc as f32) * inv_norm + 0.5_f32).clamp(0.0, u16::MAX as f32) as u16
    }

    #[inline]
    fn from_acc_norm_f64(acc: i64, inv_norm: f64) -> Self {
        ((acc as f64) * inv_norm + 0.5_f64).clamp(0.0, u16::MAX as f64) as u16
    }
}

impl BlurSample for i16 {
    type Acc = i64;

    #[inline]
    fn to_acc(self) -> i64 {
        self as i64
    }

    #[inline]
    fn acc_zero() -> i64 {
        0
    }

    #[inline]
    fn acc_add(a: i64, b: i64) -> i64 {
        a + b
    }

    #[inline]
    fn acc_sub(a: i64, b: i64) -> i64 {
        a - b
    }

    #[inline]
    fn acc_mul_usize(a: i64, k: usize) -> i64 {
        a * (k as i64)
    }

    #[inline]
    fn from_acc_norm(acc: i64, inv_norm: f32) -> Self {
        let v = (acc as f32) * inv_norm;
        let rounded = if v >= 0.0 { v + 0.5_f32 } else { v - 0.5_f32 };
        rounded.clamp(i16::MIN as f32, i16::MAX as f32) as i16
    }

    #[inline]
    fn from_acc_norm_f64(acc: i64, inv_norm: f64) -> Self {
        let v = (acc as f64) * inv_norm;
        let rounded = if v >= 0.0 { v + 0.5_f64 } else { v - 0.5_f64 };
        rounded.clamp(i16::MIN as f64, i16::MAX as f64) as i16
    }
}

impl BlurSample for i32 {
    type Acc = i64;

    #[inline]
    fn to_acc(self) -> i64 {
        self as i64
    }

    #[inline]
    fn acc_zero() -> i64 {
        0
    }

    #[inline]
    fn acc_add(a: i64, b: i64) -> i64 {
        a + b
    }

    #[inline]
    fn acc_sub(a: i64, b: i64) -> i64 {
        a - b
    }

    #[inline]
    fn acc_mul_usize(a: i64, k: usize) -> i64 {
        a * (k as i64)
    }

    #[inline]
    fn from_acc_norm(acc: i64, inv_norm: f32) -> Self {
        let v = (acc as f64) * (inv_norm as f64);
        let rounded = if v >= 0.0 { v + 0.5 } else { v - 0.5 };
        rounded.clamp(i32::MIN as f64, i32::MAX as f64) as i32
    }

    #[inline]
    fn from_acc_norm_f64(acc: i64, inv_norm: f64) -> Self {
        let v = (acc as f64) * inv_norm;
        let rounded = if v >= 0.0 { v + 0.5 } else { v - 0.5 };
        rounded.clamp(i32::MIN as f64, i32::MAX as f64) as i32
    }
}

impl BlurSample for u32 {
    type Acc = i64;

    #[inline]
    fn to_acc(self) -> i64 {
        self as i64
    }

    #[inline]
    fn acc_zero() -> i64 {
        0
    }

    #[inline]
    fn acc_add(a: i64, b: i64) -> i64 {
        a + b
    }

    #[inline]
    fn acc_sub(a: i64, b: i64) -> i64 {
        a - b
    }

    #[inline]
    fn acc_mul_usize(a: i64, k: usize) -> i64 {
        a * (k as i64)
    }

    #[inline]
    fn from_acc_norm(acc: i64, inv_norm: f32) -> Self {
        ((acc as f64) * (inv_norm as f64) + 0.5).clamp(0.0, u32::MAX as f64) as u32
    }

    #[inline]
    fn from_acc_norm_f64(acc: i64, inv_norm: f64) -> Self {
        ((acc as f64) * inv_norm + 0.5).clamp(0.0, u32::MAX as f64) as u32
    }
}

impl BlurSample for f32 {
    type Acc = f32;

    #[inline]
    fn to_acc(self) -> f32 {
        self
    }

    #[inline]
    fn acc_zero() -> f32 {
        0.0
    }

    #[inline]
    fn acc_add(a: f32, b: f32) -> f32 {
        a + b
    }

    #[inline]
    fn acc_sub(a: f32, b: f32) -> f32 {
        a - b
    }

    #[inline]
    fn acc_mul_usize(a: f32, k: usize) -> f32 {
        a * (k as f32)
    }

    #[inline]
    fn from_acc_norm(acc: f32, inv_norm: f32) -> Self {
        acc * inv_norm
    }

    #[inline]
    fn from_acc_norm_f64(acc: f32, inv_norm: f64) -> Self {
        ((acc as f64) * inv_norm) as f32
    }
}

impl BlurSample for f64 {
    type Acc = f64;

    #[inline]
    fn to_acc(self) -> f64 {
        self
    }

    #[inline]
    fn acc_zero() -> f64 {
        0.0
    }

    #[inline]
    fn acc_add(a: f64, b: f64) -> f64 {
        a + b
    }

    #[inline]
    fn acc_sub(a: f64, b: f64) -> f64 {
        a - b
    }

    #[inline]
    fn acc_mul_usize(a: f64, k: usize) -> f64 {
        a * (k as f64)
    }

    #[inline]
    fn from_acc_norm(acc: f64, inv_norm: f32) -> Self {
        acc * (inv_norm as f64)
    }

    #[inline]
    fn from_acc_norm_f64(acc: f64, inv_norm: f64) -> Self {
        acc * inv_norm
    }
}

/// Validate buffer dimensions and sizes for an image of `w * h * c` samples.
#[inline]
fn validate_buffers<T>(in_buf: &[T], out_buf: &[T], w: usize, h: usize, c: usize) -> VlcResult<usize> {
    if c == 0 {
        return Err(VlcError::InvalidArg("channel count must be > 0".into()));
    }
    let required = w
        .checked_mul(h)
        .and_then(|px| px.checked_mul(c))
        .ok_or_else(|| VlcError::InvalidArg("image dimensions overflow usize".into()))?;
    if in_buf.len() < required {
        return Err(VlcError::InvalidArg(format!(
            "input buffer too small: got {}, need {required}",
            in_buf.len()
        )));
    }
    if out_buf.len() < required {
        return Err(VlcError::InvalidArg(format!(
            "output buffer too small: got {}, need {required}",
            out_buf.len()
        )));
    }
    Ok(required)
}

/// Perform a single separable horizontal box-blur pass with border-extend policy.
pub fn horizontal_blur_extend<T: BlurSample, const C: usize>(
    in_buf: &[T],
    out_buf: &mut [T],
    w: usize,
    h: usize,
    r: usize,
) -> VlcResult<()> {
    validate_buffers(in_buf, out_buf, w, h, C)?;
    if w == 0 || h == 0 {
        return Ok(());
    }

    let iarr = 1.0_f32 / (r + r + 1) as f32;
    let kernel = Kernel::classify(w, r);

    match kernel {
        Kernel::Large => {
            for i in 0..h {
                let row_in = &in_buf[i * w * C..(i + 1) * w * C];
                let row_out = &mut out_buf[i * w * C..(i + 1) * w * C];
                let mut fv = [T::acc_zero(); C];
                let mut lv = [T::acc_zero(); C];
                let mut acc = [T::acc_zero(); C];

                for ch in 0..C {
                    fv[ch] = row_in[ch].to_acc();
                    lv[ch] = row_in[(w - 1) * C + ch].to_acc();
                    acc[ch] = T::acc_mul_usize(fv[ch], r + 1);
                }

                for j in 0..r {
                    for ch in 0..C {
                        let sample = if j < w { row_in[j * C + ch].to_acc() } else { lv[ch] };
                        acc[ch] = T::acc_add(acc[ch], sample);
                    }
                }

                for ti in 0..w {
                    for ch in 0..C {
                        acc[ch] = T::acc_add(acc[ch], T::acc_sub(lv[ch], fv[ch]));
                        row_out[ti * C + ch] = T::from_acc_norm(acc[ch], iarr);
                    }
                }
            }
        }
        Kernel::Mid => {
            for i in 0..h {
                let row_in = &in_buf[i * w * C..(i + 1) * w * C];
                let row_out = &mut out_buf[i * w * C..(i + 1) * w * C];
                let mut fv = [T::acc_zero(); C];
                let mut lv = [T::acc_zero(); C];
                let mut acc = [T::acc_zero(); C];

                for ch in 0..C {
                    fv[ch] = row_in[ch].to_acc();
                    lv[ch] = row_in[(w - 1) * C + ch].to_acc();
                    acc[ch] = T::acc_mul_usize(fv[ch], r + 1);
                }

                for j in 0..r {
                    for ch in 0..C {
                        acc[ch] = T::acc_add(acc[ch], row_in[j * C + ch].to_acc());
                    }
                }

                // 1. left side out and right side in
                for ti in 0..(w - r) {
                    let ri = ti + r;
                    for ch in 0..C {
                        acc[ch] = T::acc_add(acc[ch], T::acc_sub(row_in[ri * C + ch].to_acc(), fv[ch]));
                        row_out[ti * C + ch] = T::from_acc_norm(acc[ch], iarr);
                    }
                }

                // 4. left side out and right side out
                for ti in (w - r)..(r + 1) {
                    for ch in 0..C {
                        acc[ch] = T::acc_add(acc[ch], T::acc_sub(lv[ch], fv[ch]));
                        row_out[ti * C + ch] = T::from_acc_norm(acc[ch], iarr);
                    }
                }

                // 3. left side in and right side out
                for ti in (r + 1)..w {
                    let li = ti - r - 1;
                    for ch in 0..C {
                        acc[ch] = T::acc_add(acc[ch], T::acc_sub(lv[ch], row_in[li * C + ch].to_acc()));
                        row_out[ti * C + ch] = T::from_acc_norm(acc[ch], iarr);
                    }
                }
            }
        }
        Kernel::Small => {
            for i in 0..h {
                let row_in = &in_buf[i * w * C..(i + 1) * w * C];
                let row_out = &mut out_buf[i * w * C..(i + 1) * w * C];
                let mut fv = [T::acc_zero(); C];
                let mut lv = [T::acc_zero(); C];
                let mut acc = [T::acc_zero(); C];

                for ch in 0..C {
                    fv[ch] = row_in[ch].to_acc();
                    lv[ch] = row_in[(w - 1) * C + ch].to_acc();
                    acc[ch] = T::acc_mul_usize(fv[ch], r + 1);
                }

                for j in 0..r {
                    for ch in 0..C {
                        acc[ch] = T::acc_add(acc[ch], row_in[j * C + ch].to_acc());
                    }
                }

                // 1. left side out and right side in
                for ti in 0..(r + 1) {
                    let ri = ti + r;
                    for ch in 0..C {
                        acc[ch] = T::acc_add(acc[ch], T::acc_sub(row_in[ri * C + ch].to_acc(), fv[ch]));
                        row_out[ti * C + ch] = T::from_acc_norm(acc[ch], iarr);
                    }
                }

                // 2. left side in and right side in
                for ti in (r + 1)..(w - r) {
                    let ri = ti + r;
                    let li = ti - r - 1;
                    for ch in 0..C {
                        let diff = T::acc_sub(row_in[ri * C + ch].to_acc(), row_in[li * C + ch].to_acc());
                        acc[ch] = T::acc_add(acc[ch], diff);
                        row_out[ti * C + ch] = T::from_acc_norm(acc[ch], iarr);
                    }
                }

                // 3. left side in and right side out
                for ti in (w - r)..w {
                    let li = ti - r - 1;
                    for ch in 0..C {
                        acc[ch] = T::acc_add(acc[ch], T::acc_sub(lv[ch], row_in[li * C + ch].to_acc()));
                        row_out[ti * C + ch] = T::from_acc_norm(acc[ch], iarr);
                    }
                }
            }
        }
    }

    Ok(())
}

/// Perform a single separable horizontal box-blur pass with kernel-crop border policy.
pub fn horizontal_blur_kernel_crop<T: BlurSample, const C: usize>(
    in_buf: &[T],
    out_buf: &mut [T],
    w: usize,
    h: usize,
    r: usize,
) -> VlcResult<()> {
    validate_buffers(in_buf, out_buf, w, h, C)?;
    if w == 0 || h == 0 {
        return Ok(());
    }

    let iarr = 1.0_f32 / (r + r + 1) as f32;
    let iwidth = 1.0_f32 / w as f32;
    let kernel = Kernel::classify(w, r);

    match kernel {
        Kernel::Large => {
            for i in 0..h {
                let row_in = &in_buf[i * w * C..(i + 1) * w * C];
                let row_out = &mut out_buf[i * w * C..(i + 1) * w * C];
                let mut acc = [T::acc_zero(); C];

                for j in 0..w {
                    for ch in 0..C {
                        acc[ch] = T::acc_add(acc[ch], row_in[j * C + ch].to_acc());
                    }
                }

                for j in 0..w {
                    for ch in 0..C {
                        row_out[j * C + ch] = T::from_acc_norm(acc[ch], iwidth);
                    }
                }
            }
        }
        Kernel::Mid => {
            for i in 0..h {
                let row_in = &in_buf[i * w * C..(i + 1) * w * C];
                let row_out = &mut out_buf[i * w * C..(i + 1) * w * C];
                let mut acc = [T::acc_zero(); C];

                for j in 0..r {
                    for ch in 0..C {
                        acc[ch] = T::acc_add(acc[ch], row_in[j * C + ch].to_acc());
                    }
                }

                // 1. left side out and right side in
                for ti in 0..(w - r) {
                    let ri = ti + r;
                    let inorm = 1.0_f32 / (ri + 1) as f32;
                    for ch in 0..C {
                        acc[ch] = T::acc_add(acc[ch], row_in[ri * C + ch].to_acc());
                        row_out[ti * C + ch] = T::from_acc_norm(acc[ch], inorm);
                    }
                }

                // 4. left side out and right side out
                for ti in (w - r)..(r + 1) {
                    for ch in 0..C {
                        row_out[ti * C + ch] = T::from_acc_norm(acc[ch], iwidth);
                    }
                }

                // 3. left side in and right side out
                for ti in (r + 1)..w {
                    let li = ti - r - 1;
                    let inorm = 1.0_f32 / (w - li - 1) as f32;
                    for ch in 0..C {
                        acc[ch] = T::acc_sub(acc[ch], row_in[li * C + ch].to_acc());
                        row_out[ti * C + ch] = T::from_acc_norm(acc[ch], inorm);
                    }
                }
            }
        }
        Kernel::Small => {
            for i in 0..h {
                let row_in = &in_buf[i * w * C..(i + 1) * w * C];
                let row_out = &mut out_buf[i * w * C..(i + 1) * w * C];
                let mut acc = [T::acc_zero(); C];

                for j in 0..r {
                    for ch in 0..C {
                        acc[ch] = T::acc_add(acc[ch], row_in[j * C + ch].to_acc());
                    }
                }

                // 1. left side out and right side in
                for ti in 0..(r + 1) {
                    let ri = ti + r;
                    let inorm = 1.0_f32 / (ri + 1) as f32;
                    for ch in 0..C {
                        acc[ch] = T::acc_add(acc[ch], row_in[ri * C + ch].to_acc());
                        row_out[ti * C + ch] = T::from_acc_norm(acc[ch], inorm);
                    }
                }

                // 2. left side in and right side in
                for ti in (r + 1)..(w - r) {
                    let ri = ti + r;
                    let li = ti - r - 1;
                    for ch in 0..C {
                        let diff = T::acc_sub(row_in[ri * C + ch].to_acc(), row_in[li * C + ch].to_acc());
                        acc[ch] = T::acc_add(acc[ch], diff);
                        row_out[ti * C + ch] = T::from_acc_norm(acc[ch], iarr);
                    }
                }

                // 3. left side in and right side out
                for ti in (w - r)..w {
                    let li = ti - r - 1;
                    let inorm = 1.0_f32 / (w - li - 1) as f32;
                    for ch in 0..C {
                        acc[ch] = T::acc_sub(acc[ch], row_in[li * C + ch].to_acc());
                        row_out[ti * C + ch] = T::from_acc_norm(acc[ch], inorm);
                    }
                }
            }
        }
    }

    Ok(())
}

/// Perform a single separable horizontal box-blur pass with mirror border policy.
pub fn horizontal_blur_mirror<T: BlurSample, const C: usize>(
    in_buf: &[T],
    out_buf: &mut [T],
    w: usize,
    h: usize,
    r: usize,
) -> VlcResult<()> {
    validate_buffers(in_buf, out_buf, w, h, C)?;
    if w == 0 || h == 0 {
        return Ok(());
    }

    let iarr: f64 = (1.0_f32 as f64) / ((r + r + 1) as f64);
    let kernel = Kernel::classify(w, r);

    // Note: when `r == w - 1` (which `Kernel::Mid` includes for `w >= 2`),
    // the direct `2 * begin - li` formula would index `w` (1 past row end).
    // Route `w == 1` and `r >= w - 1` through the general `Index::mirror` path.
    if matches!(kernel, Kernel::Large) || w == 1 || r >= w - 1 {
        let w_isize = w as isize;
        let r_isize = r as isize;
        for i in 0..h {
            let row_in = &in_buf[i * w * C..(i + 1) * w * C];
            let row_out = &mut out_buf[i * w * C..(i + 1) * w * C];
            let mut acc = [T::acc_zero(); C];

            for j in (-r_isize - 1)..r_isize {
                let id = Index::mirror(0, w_isize, j) as usize;
                for ch in 0..C {
                    acc[ch] = T::acc_add(acc[ch], row_in[id * C + ch].to_acc());
                }
            }

            for ti in 0..w {
                let ri = ti as isize + r_isize;
                let li = ti as isize - r_isize - 1;
                let rid = Index::mirror(0, w_isize, ri) as usize;
                let lid = Index::mirror(0, w_isize, li) as usize;
                for ch in 0..C {
                    let diff = T::acc_sub(row_in[rid * C + ch].to_acc(), row_in[lid * C + ch].to_acc());
                    acc[ch] = T::acc_add(acc[ch], diff);
                    row_out[ti * C + ch] = T::from_acc_norm_f64(acc[ch], iarr);
                }
            }
        }
        return Ok(());
    }

    match kernel {
        Kernel::Mid => {
            for i in 0..h {
                let row_in = &in_buf[i * w * C..(i + 1) * w * C];
                let row_out = &mut out_buf[i * w * C..(i + 1) * w * C];
                let mut acc = [T::acc_zero(); C];

                for j in 1..=(r + 1) {
                    for ch in 0..C {
                        acc[ch] = T::acc_add(acc[ch], row_in[j * C + ch].to_acc());
                    }
                }
                for j in 0..r {
                    for ch in 0..C {
                        acc[ch] = T::acc_add(acc[ch], row_in[j * C + ch].to_acc());
                    }
                }

                // 1. left side out and right side in
                for ti in 0..(w - r) {
                    let ri = ti + r;
                    let lid = r + 1 - ti;
                    for ch in 0..C {
                        let diff = T::acc_sub(row_in[ri * C + ch].to_acc(), row_in[lid * C + ch].to_acc());
                        acc[ch] = T::acc_add(acc[ch], diff);
                        row_out[ti * C + ch] = T::from_acc_norm_f64(acc[ch], iarr);
                    }
                }

                // 4. left side out and right side out
                for ti in (w - r)..(r + 1) {
                    let rid = 2 * w - 2 - (ti + r);
                    let lid = r + 1 - ti;
                    for ch in 0..C {
                        let diff = T::acc_sub(row_in[rid * C + ch].to_acc(), row_in[lid * C + ch].to_acc());
                        acc[ch] = T::acc_add(acc[ch], diff);
                        row_out[ti * C + ch] = T::from_acc_norm_f64(acc[ch], iarr);
                    }
                }

                // 3. left side in and right side out
                for ti in (r + 1)..w {
                    let rid = 2 * w - 2 - (ti + r);
                    let li = ti - r - 1;
                    for ch in 0..C {
                        let diff = T::acc_sub(row_in[rid * C + ch].to_acc(), row_in[li * C + ch].to_acc());
                        acc[ch] = T::acc_add(acc[ch], diff);
                        row_out[ti * C + ch] = T::from_acc_norm_f64(acc[ch], iarr);
                    }
                }
            }
        }
        Kernel::Small => {
            for i in 0..h {
                let row_in = &in_buf[i * w * C..(i + 1) * w * C];
                let row_out = &mut out_buf[i * w * C..(i + 1) * w * C];
                let mut acc = [T::acc_zero(); C];

                for j in 1..=(r + 1) {
                    for ch in 0..C {
                        acc[ch] = T::acc_add(acc[ch], row_in[j * C + ch].to_acc());
                    }
                }
                for j in 0..r {
                    for ch in 0..C {
                        acc[ch] = T::acc_add(acc[ch], row_in[j * C + ch].to_acc());
                    }
                }

                // 1. left side out and right side in
                for ti in 0..(r + 1) {
                    let ri = ti + r;
                    let lid = r + 1 - ti;
                    for ch in 0..C {
                        let diff = T::acc_sub(row_in[ri * C + ch].to_acc(), row_in[lid * C + ch].to_acc());
                        acc[ch] = T::acc_add(acc[ch], diff);
                        row_out[ti * C + ch] = T::from_acc_norm_f64(acc[ch], iarr);
                    }
                }

                // 2. left side in and right side in
                for ti in (r + 1)..(w - r) {
                    let ri = ti + r;
                    let li = ti - r - 1;
                    for ch in 0..C {
                        let diff = T::acc_sub(row_in[ri * C + ch].to_acc(), row_in[li * C + ch].to_acc());
                        acc[ch] = T::acc_add(acc[ch], diff);
                        row_out[ti * C + ch] = T::from_acc_norm_f64(acc[ch], iarr);
                    }
                }

                // 3. left side in and right side out
                for ti in (w - r)..w {
                    let rid = 2 * w - 2 - (ti + r);
                    let li = ti - r - 1;
                    for ch in 0..C {
                        let diff = T::acc_sub(row_in[rid * C + ch].to_acc(), row_in[li * C + ch].to_acc());
                        acc[ch] = T::acc_add(acc[ch], diff);
                        row_out[ti * C + ch] = T::from_acc_norm_f64(acc[ch], iarr);
                    }
                }
            }
        }
        Kernel::Large => unreachable!(),
    }

    Ok(())
}

/// Perform a single separable horizontal box-blur pass with wrap border policy.
pub fn horizontal_blur_wrap<T: BlurSample, const C: usize>(
    in_buf: &[T],
    out_buf: &mut [T],
    w: usize,
    h: usize,
    r: usize,
) -> VlcResult<()> {
    validate_buffers(in_buf, out_buf, w, h, C)?;
    if w == 0 || h == 0 {
        return Ok(());
    }

    let iarr = 1.0_f32 / (r + r + 1) as f32;
    let w_isize = w as isize;
    let r_isize = r as isize;

    for i in 0..h {
        let row_in = &in_buf[i * w * C..(i + 1) * w * C];
        let row_out = &mut out_buf[i * w * C..(i + 1) * w * C];
        let mut acc = [T::acc_zero(); C];

        for j in (-r_isize - 1)..r_isize {
            let id = Index::wrap(0, w_isize, j) as usize;
            for ch in 0..C {
                acc[ch] = T::acc_add(acc[ch], row_in[id * C + ch].to_acc());
            }
        }

        for ti in 0..w {
            let ri = ti as isize + r_isize;
            let li = ti as isize - r_isize - 1;
            let rid = Index::wrap(0, w_isize, ri) as usize;
            let lid = Index::wrap(0, w_isize, li) as usize;
            for ch in 0..C {
                let diff = T::acc_sub(row_in[rid * C + ch].to_acc(), row_in[lid * C + ch].to_acc());
                acc[ch] = T::acc_add(acc[ch], diff);
                row_out[ti * C + ch] = T::from_acc_norm(acc[ch], iarr);
            }
        }
    }

    Ok(())
}

/// Dispatch horizontal blur for compile-time channel count `C`.
pub fn horizontal_blur_channels<T: BlurSample, const C: usize>(
    in_buf: &[T],
    out_buf: &mut [T],
    w: usize,
    h: usize,
    r: usize,
    border: Border,
) -> VlcResult<()> {
    match border {
        Border::Extend => horizontal_blur_extend::<T, C>(in_buf, out_buf, w, h, r),
        Border::KernelCrop => horizontal_blur_kernel_crop::<T, C>(in_buf, out_buf, w, h, r),
        Border::Mirror => horizontal_blur_mirror::<T, C>(in_buf, out_buf, w, h, r),
        Border::Wrap => horizontal_blur_wrap::<T, C>(in_buf, out_buf, w, h, r),
    }
}

/// Dispatch horizontal blur for runtime channel count `c` (`1..=4`).
pub fn horizontal_blur<T: BlurSample>(
    in_buf: &[T],
    out_buf: &mut [T],
    w: usize,
    h: usize,
    c: usize,
    r: usize,
    border: Border,
) -> VlcResult<()> {
    match c {
        1 => horizontal_blur_channels::<T, 1>(in_buf, out_buf, w, h, r, border),
        2 => horizontal_blur_channels::<T, 2>(in_buf, out_buf, w, h, r, border),
        3 => horizontal_blur_channels::<T, 3>(in_buf, out_buf, w, h, r, border),
        4 => horizontal_blur_channels::<T, 4>(in_buf, out_buf, w, h, r, border),
        _ => Err(VlcError::Unsupported(format!(
            "horizontal_blur over {c} channels is not supported yet"
        ))),
    }
}

/// Cache-blocked 2D image transposition for compile-time channel count `C`.
pub fn flip_block_channels<T: Copy, const C: usize>(
    in_buf: &[T],
    out_buf: &mut [T],
    w: usize,
    h: usize,
) -> VlcResult<()> {
    validate_buffers(in_buf, out_buf, w, h, C)?;
    if w == 0 || h == 0 {
        return Ok(());
    }

    let block = (FLIP_BLOCK_FACTOR / C).max(1);
    let mut x = 0;
    while x < w {
        let x_end = w.min(x + block);
        let mut y = 0;
        while y < h {
            let y_end = h.min(y + block);
            for xx in x..x_end {
                for yy in y..y_end {
                    let src = (yy * w + xx) * C;
                    let dst = (xx * h + yy) * C;
                    out_buf[dst..dst + C].copy_from_slice(&in_buf[src..src + C]);
                }
            }
            y += block;
        }
        x += block;
    }

    Ok(())
}

/// Cache-blocked 2D image transposition for runtime channel count `c` (`1..=4`).
pub fn flip_block<T: Copy>(
    in_buf: &[T],
    out_buf: &mut [T],
    w: usize,
    h: usize,
    c: usize,
) -> VlcResult<()> {
    match c {
        1 => flip_block_channels::<T, 1>(in_buf, out_buf, w, h),
        2 => flip_block_channels::<T, 2>(in_buf, out_buf, w, h),
        3 => flip_block_channels::<T, 3>(in_buf, out_buf, w, h),
        4 => flip_block_channels::<T, 4>(in_buf, out_buf, w, h),
        _ => Err(VlcError::Unsupported(format!(
            "flip_block over {c} channels is not supported yet"
        ))),
    }
}

/// Convert Gaussian standard deviation `sigma` into box radii for `boxes.len()` passes.
///
/// Returns the approximate achieved `sigma` value for the resulting integer box
/// filter widths, following Peter Kovesi's "Fast Almost-Gaussian Filtering"
/// derivation.
pub fn sigma_to_box_radius(boxes: &mut [usize], sigma: f32) -> f32 {
    let n = boxes.len();
    if n == 0 {
        return 0.0;
    }
    let nf = n as f32;
    let sigma2 = sigma * sigma;

    // Ideal filter width
    let wi = ((12.0 * sigma2 / nf) + 1.0).sqrt();
    let mut wl = wi as i32;
    if wl % 2 == 0 {
        wl -= 1;
    }
    if wl < 1 {
        wl = 1;
    }
    let wu = wl + 2;

    let wlf = wl as f32;
    let mi = (12.0 * sigma2 - nf * wlf * wlf - 4.0 * nf * wlf - 3.0 * nf) / (-4.0 * wlf - 4.0);
    let m = ((mi + 0.5_f32) as i32).clamp(0, n as i32);

    for (i, slot) in boxes.iter_mut().enumerate() {
        let width = if (i as i32) < m { wl } else { wu };
        *slot = ((width - 1) / 2).max(0) as usize;
    }

    let mf = m as f32;
    let wuf = wu as f32;
    let achieved_var = (mf * wlf * wlf + (nf - mf) * wuf * wuf - nf) / 12.0_f32;
    achieved_var.max(0.0).sqrt()
}

/// Perform a fast Gaussian blur with compile-time pass count `N`.
///
/// Mirrors the C++ `T *& in, T *& out` pointer-swap convention: on `Ok(())`,
/// `*out_buf` contains the final blurred image and `*in_buf` holds modified
/// scratch data.
pub fn fast_gaussian_blur_n<'a, T: BlurSample, const N: usize>(
    in_buf: &mut &'a mut [T],
    out_buf: &mut &'a mut [T],
    w: usize,
    h: usize,
    c: usize,
    sigma: f32,
    border: Border,
) -> VlcResult<()> {
    if N == 0 {
        return Err(VlcError::InvalidArg("pass count N must be > 0".into()));
    }
    validate_buffers(in_buf, out_buf, w, h, c)?;

    let mut boxes = [0usize; N];
    sigma_to_box_radius(&mut boxes, sigma);

    // Perform N horizontal blur passes.
    for &radius in &boxes {
        horizontal_blur(*in_buf, *out_buf, w, h, c, radius, border)?;
        std::mem::swap(in_buf, out_buf);
    }

    // Transpose image buffer.
    flip_block(*in_buf, *out_buf, w, h, c)?;
    std::mem::swap(in_buf, out_buf);

    // Perform N horizontal blur passes on transposed buffer (vertical passes).
    for &radius in &boxes {
        horizontal_blur(*in_buf, *out_buf, h, w, c, radius, border)?;
        std::mem::swap(in_buf, out_buf);
    }

    // Transpose back into `*out_buf`.
    flip_block(*in_buf, *out_buf, h, w, c)?;
    Ok(())
}

/// Specialized 3-pass fast Gaussian blur (biquadratic filter).
///
/// Avoids intermediate swaps between passes; on `Ok(())`, `*out_buf` contains
/// the final blurred image and `*in_buf` holds modified scratch data.
pub fn fast_gaussian_blur_3<'a, T: BlurSample>(
    in_buf: &mut &'a mut [T],
    out_buf: &mut &'a mut [T],
    w: usize,
    h: usize,
    c: usize,
    sigma: f32,
    border: Border,
) -> VlcResult<()> {
    validate_buffers(in_buf, out_buf, w, h, c)?;

    let mut boxes = [0usize; 3];
    sigma_to_box_radius(&mut boxes, sigma);

    // 3 horizontal passes: in -> out -> in -> out
    horizontal_blur(*in_buf, *out_buf, w, h, c, boxes[0], border)?;
    horizontal_blur(*out_buf, *in_buf, w, h, c, boxes[1], border)?;
    horizontal_blur(*in_buf, *out_buf, w, h, c, boxes[2], border)?;

    // Transpose: out -> in
    flip_block(*out_buf, *in_buf, w, h, c)?;

    // 3 vertical passes on transposed image: in -> out -> in -> out
    horizontal_blur(*in_buf, *out_buf, h, w, c, boxes[0], border)?;
    horizontal_blur(*out_buf, *in_buf, h, w, c, boxes[1], border)?;
    horizontal_blur(*in_buf, *out_buf, h, w, c, boxes[2], border)?;

    // Transpose back: out -> in
    flip_block(*out_buf, *in_buf, h, w, c)?;

    // Swap references so final result is in `*out_buf`.
    std::mem::swap(in_buf, out_buf);
    Ok(())
}

/// Main fast Gaussian blur dispatcher matching upstream `fast_gaussian_blur`.
///
/// Supports `n` in `1..=10` passes (`3` uses the specialized biquadratic pass),
/// `c` in `1..=4` channels, and all four [`Border`] policies. On `Ok(())`,
/// `*out_buf` contains the final blurred image and `*in_buf` holds scratch data.
pub fn fast_gaussian_blur<'a, T: BlurSample>(
    in_buf: &mut &'a mut [T],
    out_buf: &mut &'a mut [T],
    w: usize,
    h: usize,
    c: usize,
    sigma: f32,
    n: usize,
    border: Border,
) -> VlcResult<()> {
    match n {
        0 => Err(VlcError::InvalidArg("pass count n must be > 0".into())),
        1 => fast_gaussian_blur_n::<T, 1>(in_buf, out_buf, w, h, c, sigma, border),
        2 => fast_gaussian_blur_n::<T, 2>(in_buf, out_buf, w, h, c, sigma, border),
        3 => fast_gaussian_blur_3::<T>(in_buf, out_buf, w, h, c, sigma, border),
        4 => fast_gaussian_blur_n::<T, 4>(in_buf, out_buf, w, h, c, sigma, border),
        5 => fast_gaussian_blur_n::<T, 5>(in_buf, out_buf, w, h, c, sigma, border),
        6 => fast_gaussian_blur_n::<T, 6>(in_buf, out_buf, w, h, c, sigma, border),
        7 => fast_gaussian_blur_n::<T, 7>(in_buf, out_buf, w, h, c, sigma, border),
        8 => fast_gaussian_blur_n::<T, 8>(in_buf, out_buf, w, h, c, sigma, border),
        9 => fast_gaussian_blur_n::<T, 9>(in_buf, out_buf, w, h, c, sigma, border),
        10 => fast_gaussian_blur_n::<T, 10>(in_buf, out_buf, w, h, c, sigma, border),
        _ => Err(VlcError::Unsupported(format!(
            "fast_gaussian_blur with {n} passes is not supported yet"
        ))),
    }
}

/// Convenience wrapper that always places the final blurred image into `dst`.
///
/// Both `src` and `dst` are used as ping-pong scratch buffers and must have
/// length `>= w * h * c`.
pub fn fast_gaussian_blur_into<T: BlurSample>(
    src: &mut [T],
    dst: &mut [T],
    w: usize,
    h: usize,
    c: usize,
    sigma: f32,
    n: usize,
    border: Border,
) -> VlcResult<()> {
    let required = validate_buffers(src, dst, w, h, c)?;
    let src_ptr = src.as_ptr();
    let mut in_ref = &mut src[..required];
    let mut out_ref = &mut dst[..required];
    fast_gaussian_blur(&mut in_ref, &mut out_ref, w, h, c, sigma, n, border)?;

    // Because `2*n + 1` buffer swaps occur, `out_ref` points to the original `src`
    // buffer; copy the final result back into `dst` if needed.
    if out_ref.as_ptr() == src_ptr {
        // Re-borrow via the two mutable slice references to copy `out_ref` -> `in_ref`.
        in_ref.copy_from_slice(out_ref);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_wrap_and_mirror_behavior() {
        // Wrap within [0, 4)
        assert_eq!(Index::wrap(0, 4, 0), 0);
        assert_eq!(Index::wrap(0, 4, -1), 3);
        assert_eq!(Index::wrap(0, 4, -5), 3);
        assert_eq!(Index::wrap(0, 4, 4), 0);
        assert_eq!(Index::wrap(0, 4, 7), 3);
        assert_eq!(Index::wrap(8, 12, 7), 11);

        // Mirror without edge repetition within [0, 4)
        assert_eq!(Index::mirror(0, 4, -1), 1);
        assert_eq!(Index::mirror(0, 4, -2), 2);
        assert_eq!(Index::mirror(0, 4, -3), 3);
        assert_eq!(Index::mirror(0, 4, 4), 2);
        assert_eq!(Index::mirror(0, 4, 5), 1);
        assert_eq!(Index::mirror(0, 4, 6), 0);

        // Degenerate 1-element interval safety
        assert_eq!(Index::mirror(5, 6, 4), 5);
        assert_eq!(Index::wrap(5, 6, -3), 5);
    }

    #[test]
    fn sigma_to_box_radius_accuracy_and_zero() {
        let mut boxes_zero = [0usize; 3];
        let achieved_zero = sigma_to_box_radius(&mut boxes_zero, 0.0);
        assert_eq!(boxes_zero, [0, 0, 0]);
        assert!(achieved_zero.abs() < 1e-6);

        let mut boxes = [0usize; 3];
        let achieved = sigma_to_box_radius(&mut boxes, 3.0);
        assert!(boxes.iter().all(|&r| r >= 2));
        assert!((achieved - 3.0).abs() < 0.6);
    }

    #[test]
    fn constant_image_invariant_across_all_borders_and_kernel_sizes() {
        let borders = [Border::Extend, Border::KernelCrop, Border::Mirror, Border::Wrap];
        // Test Small (w=16, sigma=1.0), Mid (w=5, sigma=3.0), Large (w=2, sigma=5.0)
        let configs = [(16, 12, 1.0_f32), (5, 5, 3.0_f32), (2, 2, 5.0_f32)];
        for &(w, h, sigma) in &configs {
            let c = 4;
            let expected: Vec<u8> = (0..w * h)
                .flat_map(|_| [42u8, 128u8, 200u8, 255u8])
                .collect();
            for &border in &borders {
                let mut src = expected.clone();
                let mut dst = vec![0u8; expected.len()];
                fast_gaussian_blur_into(&mut src, &mut dst, w, h, c, sigma, 3, border).unwrap();
                assert_eq!(dst, expected, "failed for w={w}, h={h}, border={border:?}");
            }
        }
    }

    #[test]
    fn zero_sigma_identity_and_flip_block_roundtrip() {
        let w = 7;
        let h = 5;
        let c = 3;
        let orig: Vec<u8> = (0..(w * h * c) as u8).collect();
        let mut src = orig.clone();
        let mut dst = vec![0u8; orig.len()];

        fast_gaussian_blur_into(&mut src, &mut dst, w, h, c, 0.0, 3, Border::Mirror).unwrap();
        assert_eq!(dst, orig);

        let mut transposed = vec![0u8; orig.len()];
        let mut roundtrip = vec![0u8; orig.len()];
        flip_block(&orig, &mut transposed, w, h, c).unwrap();
        flip_block(&transposed, &mut roundtrip, h, w, c).unwrap();
        assert_eq!(roundtrip, orig);
    }

    #[test]
    fn wrap_energy_conservation_and_error_validation() {
        let w = 9;
        let h = 7;
        let c = 1;
        let mut src = vec![0.0_f32; w * h];
        src[3 * w + 4] = 100.0;
        let mut dst = vec![0.0_f32; w * h];

        fast_gaussian_blur_into(&mut src, &mut dst, w, h, c, 1.5, 4, Border::Wrap).unwrap();
        let sum: f32 = dst.iter().sum();
        assert!((sum - 100.0).abs() < 1e-3, "energy sum={sum}");
        // Peak must stay at the impulse center (3, 4) and be strictly smoothed (< 100.0)
        assert!(dst[3 * w + 4] < 100.0 && dst[3 * w + 4] > dst[0]);

        // Error checks
        let mut small = vec![0u8; 4];
        let mut small_out = vec![0u8; 4];
        let mut s_ref = small.as_mut_slice();
        let mut o_ref = small_out.as_mut_slice();
        assert!(matches!(
            fast_gaussian_blur(&mut s_ref, &mut o_ref, 2, 2, 1, 1.0, 0, Border::Mirror),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            fast_gaussian_blur(&mut s_ref, &mut o_ref, 2, 2, 1, 1.0, 11, Border::Mirror),
            Err(VlcError::Unsupported(_))
        ));
        assert!(matches!(
            horizontal_blur(&small, &mut small_out, 1, 1, 5, 1, Border::Mirror),
            Err(VlcError::Unsupported(_))
        ));
    }
}
