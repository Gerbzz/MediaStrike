//! Pure-Rust port of `videolan/vlc` header `modules/visualization/visual/window.h`.
//!
//! Upstream provenance:
//! - File: `modules/visualization/visual/window.h` (with window synthesis and
//!   scaling routines from `modules/visualization/visual/window.c` and presets
//!   from `modules/visualization/visual/window_presets.h`)
//! - Upstream author: Ronald Wright <logiconcepts819@gmail.com> (2014)
//! - Upstream license: LGPL-2.1-or-later
//! - MediaStrike crate license: LGPL-2.1-or-later / GPL-2.0-or-later

use std::fmt;

use crate::prelude::*;

/// Number of FFT window presets defined by upstream `window_presets.h`.
pub const NB_WINDOWS: usize = 5;

/// Canonical preset names matching upstream `window_list` in `window_presets.h`.
pub const WINDOW_PRESETS: [&str; NB_WINDOWS] =
    ["none", "hann", "flattop", "blackmanharris", "kaiser"];

/// Flat top window coefficients (`FT_A0`..`FT_A4`).
const FT_A0: f32 = 1.000;
const FT_A1: f32 = 1.930;
const FT_A2: f32 = 1.290;
const FT_A3: f32 = 0.388;
const FT_A4: f32 = 0.028;

/// Blackman-Harris window coefficients (`BH_A0`..`BH_A3`).
const BH_A0: f32 = 0.35875;
const BH_A1: f32 = 0.48829;
const BH_A2: f32 = 0.14128;
const BH_A3: f32 = 0.01168;

/// FFT window type (`enum _enum_window_type` / `window_type`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowType {
    /// Rectangular window (no scaling applied).
    #[default]
    None = 0,
    /// Hann raised-cosine window.
    Hann = 1,
    /// 5-term Flat Top window.
    FlatTop = 2,
    /// 4-term Blackman-Harris window.
    BlackmanHarris = 3,
    /// Kaiser-Bessel window parameterized by `f_kaiser_alpha`.
    Kaiser = 4,
}

/// C-compatible type alias for [`WindowType`] (`enum _enum_window_type`).
#[allow(non_camel_case_types)]
pub type _enum_window_type = WindowType;

/// C-compatible type alias for [`WindowType`] (`typedef enum _enum_window_type window_type`).
#[allow(non_camel_case_types)]
pub type window_type = WindowType;

/// Upstream C enum variant constant `NONE`.
pub const NONE: WindowType = WindowType::None;
/// Upstream C enum variant constant `HANN`.
pub const HANN: WindowType = WindowType::Hann;
/// Upstream C enum variant constant `FLATTOP`.
pub const FLATTOP: WindowType = WindowType::FlatTop;
/// Upstream C enum variant constant `BLACKMANHARRIS`.
pub const BLACKMANHARRIS: WindowType = WindowType::BlackmanHarris;
/// Upstream C enum variant constant `KAISER`.
pub const KAISER: WindowType = WindowType::Kaiser;

impl WindowType {
    /// Parses a preset string (case-insensitive) matching `window_presets.h`.
    pub fn from_preset_name(name: &str) -> Option<Self> {
        if name.eq_ignore_ascii_case("none") {
            Some(Self::None)
        } else if name.eq_ignore_ascii_case("hann") {
            Some(Self::Hann)
        } else if name.eq_ignore_ascii_case("flattop") {
            Some(Self::FlatTop)
        } else if name.eq_ignore_ascii_case("blackmanharris") {
            Some(Self::BlackmanHarris)
        } else if name.eq_ignore_ascii_case("kaiser") {
            Some(Self::Kaiser)
        } else {
            Option::None
        }
    }

    /// Returns the lowercase preset identifier from `window_presets.h`.
    pub const fn as_str(self) -> &'static str {
        WINDOW_PRESETS[self as usize]
    }
}

impl fmt::Display for WindowType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Window context structure (`struct _struct_window_context` / `window_context`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WindowContext {
    /// Storage for window function values (`pf_window_table`).
    pub pf_window_table: Vec<f32>,
    /// Buffer size for the window (`i_buffer_size`).
    pub i_buffer_size: usize,
}

/// C-compatible type alias for [`WindowContext`] (`struct _struct_window_context`).
#[allow(non_camel_case_types)]
pub type _struct_window_context = WindowContext;

/// C-compatible type alias for [`WindowContext`] (`typedef struct _struct_window_context window_context`).
#[allow(non_camel_case_types)]
pub type window_context = WindowContext;

impl WindowContext {
    /// Creates an empty, uninitialized window context matching `DEFINE_WIND_CONTEXT`.
    pub const fn new() -> Self {
        Self {
            pf_window_table: Vec::new(),
            i_buffer_size: 0,
        }
    }

    /// Initializes the lookup table for `buffer_size` samples using `param`.
    ///
    /// Returns `true` on success and `false` if initialization fails (e.g. a
    /// non-rectangular window with `buffer_size == 0` or invalid Kaiser alpha).
    pub fn init(&mut self, buffer_size: usize, param: &WindowParam) -> bool {
        window_init(buffer_size, param, self)
    }

    /// Performs in-place window scaling on `buffer`.
    pub fn scale_in_place(&self, buffer: &mut [i16]) {
        window_scale_in_place(buffer, self);
    }

    /// Releases the window lookup table and resets `i_buffer_size` to `0`.
    pub fn close(&mut self) {
        window_close(self);
    }
}

/// Functional equivalent of C macro `DEFINE_WIND_CONTEXT(name)`.
pub const fn define_wind_context() -> WindowContext {
    WindowContext::new()
}

/// Window parameter structure (`struct _struct_window_param` / `window_param`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct WindowParam {
    /// Window type (`wind_type`).
    pub wind_type: WindowType,
    /// Kaiser window shape parameter (`f_kaiser_alpha`).
    pub f_kaiser_alpha: f32,
}

/// C-compatible type alias for [`WindowParam`] (`struct _struct_window_param`).
#[allow(non_camel_case_types)]
pub type _struct_window_param = WindowParam;

/// C-compatible type alias for [`WindowParam`] (`typedef struct _struct_window_param window_param`).
#[allow(non_camel_case_types)]
pub type window_param = WindowParam;

impl WindowParam {
    /// Creates a new [`WindowParam`] with the given window type and Kaiser alpha.
    pub const fn new(wind_type: WindowType, f_kaiser_alpha: f32) -> Self {
        Self {
            wind_type,
            f_kaiser_alpha,
        }
    }
}

/// Modified Bessel function of the first kind of order zero, `I0(x)`.
///
/// Mirrors `bessi0` from `modules/visualization/visual/window.c` (Numerical
/// Recipes polynomial approximation accumulated in `f64` precision).
pub fn bessi0(x: f32) -> f32 {
    let ax = x.abs();
    if ax < 3.75 {
        let mut y = (x as f64) / 3.75;
        y *= y;
        let ans = 1.0
            + y * (3.5156229
                + y * (3.0899424
                    + y * (1.2067492 + y * (0.2659732 + y * (0.360768e-1 + y * 0.45813e-2)))));
        ans as f32
    } else {
        let ax_f64 = ax as f64;
        let y = 3.75 / ax_f64;
        let poly = 0.39894228
            + y * (0.1328592e-1
                + y * (0.225319e-2
                    + y * (-0.157565e-2
                        + y * (0.916281e-2
                            + y * (-0.2057706e-1
                                + y * (0.2635537e-1
                                    + y * (-0.1647633e-1 + y * 0.392377e-2)))))));
        ((ax_f64.exp() / ax_f64.sqrt()) * poly) as f32
    }
}

/// Populates `p_param` from an optional preset name and Kaiser alpha value,
/// mirroring `window_get_param` in `modules/visualization/visual/window.h`.
///
/// If `preset` is `None` or does not match a known window preset, `wind_type`
/// falls back to [`WindowType::None`] and this function returns `false`.
pub fn window_get_param(
    preset: Option<&str>,
    kaiser_alpha: f32,
    p_param: &mut WindowParam,
) -> bool {
    p_param.f_kaiser_alpha = kaiser_alpha;
    if let Some(wind_type) = preset.and_then(WindowType::from_preset_name) {
        p_param.wind_type = wind_type;
        return true;
    }
    p_param.wind_type = WindowType::None;
    false
}

/// Populates `p_param` from dynamic VLC variable values (`effect-fft-window`
/// and `effect-kaiser-param`).
pub fn window_get_param_values(
    effect_fft_window: Option<&VlcValue>,
    effect_kaiser_param: Option<&VlcValue>,
    p_param: &mut WindowParam,
) -> VlcResult<bool> {
    let alpha = match effect_kaiser_param {
        Some(VlcValue::Float(v)) => *v,
        Some(VlcValue::Int(v)) => *v as f32,
        Some(_) => return Err(VlcError::BadVar),
        Option::None => 0.0,
    };

    let preset = match effect_fft_window {
        Some(VlcValue::String(s)) => Some(s.as_str()),
        Some(VlcValue::Void) | Option::None => Option::None,
        Some(_) => return Err(VlcError::BadVar),
    };

    Ok(window_get_param(preset, alpha, p_param))
}

/// Initializes a window lookup table for `i_buffer_size` samples according to
/// `p_param`, storing the table and buffer size into `p_ctx`.
///
/// Mirrors `window_init` in `modules/visualization/visual/window.h` and `.c`.
pub fn window_init(
    i_buffer_size: usize,
    p_param: &WindowParam,
    p_ctx: &mut WindowContext,
) -> bool {
    let wind_type = p_param.wind_type;
    if wind_type == WindowType::None {
        p_ctx.pf_window_table.clear();
        p_ctx.i_buffer_size = 0;
        return true;
    }

    if i_buffer_size == 0 {
        return false;
    }

    let mut table = Vec::new();
    if table.try_reserve_exact(i_buffer_size).is_err() {
        return false;
    }

    let tau = 2.0_f32 * std::f32::consts::PI;
    let denom = i_buffer_size.saturating_sub(1);

    let norm_pos = |i: usize| -> f32 {
        if denom == 0 {
            0.0
        } else {
            (i as f32) / (denom as f32)
        }
    };

    match wind_type {
        WindowType::Hann => {
            for i in 0..i_buffer_size {
                let f_val = norm_pos(i);
                table.push(0.5_f32 - 0.5_f32 * (tau * f_val).cos());
            }
        }
        WindowType::FlatTop => {
            for i in 0..i_buffer_size {
                let f_val = norm_pos(i);
                table.push(
                    FT_A0
                        - FT_A1 * (tau * f_val).cos()
                        + FT_A2 * (2.0_f32 * tau * f_val).cos()
                        - FT_A3 * (3.0_f32 * tau * f_val).cos()
                        + FT_A4 * (4.0_f32 * tau * f_val).cos(),
                );
            }
        }
        WindowType::BlackmanHarris => {
            for i in 0..i_buffer_size {
                let f_val = norm_pos(i);
                table.push(
                    BH_A0
                        - BH_A1 * (tau * f_val).cos()
                        + BH_A2 * (2.0_f32 * tau * f_val).cos()
                        - BH_A3 * (3.0_f32 * tau * f_val).cos(),
                );
            }
        }
        WindowType::Kaiser => {
            if !p_param.f_kaiser_alpha.is_finite() {
                return false;
            }
            let f_pialph = std::f32::consts::PI * p_param.f_kaiser_alpha;
            let f_bessi0_pialph = bessi0(f_pialph);
            if !f_bessi0_pialph.is_finite() || f_bessi0_pialph == 0.0 {
                return false;
            }
            for i in 0..i_buffer_size {
                let f_val = norm_pos(i);
                let f_term_to_square = 2.0_f32 * f_val - 1.0_f32;
                let f_sqd_term = f_term_to_square * f_term_to_square;
                let f_sqr_term = (1.0_f32 - f_sqd_term).max(0.0_f32).sqrt();
                table.push(bessi0(f_pialph * f_sqr_term) / f_bessi0_pialph);
            }
        }
        WindowType::None => unreachable!(),
    }

    p_ctx.pf_window_table = table;
    p_ctx.i_buffer_size = i_buffer_size;
    true
}

/// Performs an in-place scaling of `p_buffer` by the lookup table stored in
/// `p_ctx`, mirroring `window_scale_in_place` in `window.h`.
///
/// When `p_ctx` uses [`WindowType::None`] (`i_buffer_size == 0`), this is a
/// no-op. Scaling is bounded to the shortest of `p_buffer`,
/// `p_ctx.i_buffer_size`, and `p_ctx.pf_window_table`.
pub fn window_scale_in_place(p_buffer: &mut [i16], p_ctx: &WindowContext) {
    let count = p_buffer
        .len()
        .min(p_ctx.i_buffer_size)
        .min(p_ctx.pf_window_table.len());
    for i in 0..count {
        let scaled = (p_buffer[i] as f32) * p_ctx.pf_window_table[i];
        p_buffer[i] = scaled as i16;
    }
}

/// Frees the lookup table and resets `p_ctx`, mirroring `window_close` in
/// `modules/visualization/visual/window.h`.
pub fn window_close(p_ctx: &mut WindowContext) {
    p_ctx.pf_window_table.clear();
    p_ctx.pf_window_table.shrink_to_fit();
    p_ctx.i_buffer_size = 0;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_lookup_and_get_param_fallback() {
        let mut param = WindowParam::default();
        assert!(window_get_param(Some("Hann"), 3.0, &mut param));
        assert_eq!(param.wind_type, WindowType::Hann);
        assert_eq!(param.f_kaiser_alpha, 3.0);

        assert!(window_get_param(Some("BLACKMANHARRIS"), 2.5, &mut param));
        assert_eq!(param.wind_type, BLACKMANHARRIS);

        assert!(!window_get_param(Some("unknown-preset"), 1.5, &mut param));
        assert_eq!(param.wind_type, NONE);
        assert_eq!(param.f_kaiser_alpha, 1.5);

        assert_eq!(
            window_get_param_values(
                Some(&VlcValue::String("kaiser".to_string())),
                Some(&VlcValue::Float(4.0)),
                &mut param,
            ),
            Ok(true)
        );
        assert_eq!(param.wind_type, KAISER);
        assert_eq!(param.f_kaiser_alpha, 4.0);
    }

    #[test]
    fn hann_window_symmetry_and_scale_in_place() {
        let mut ctx = define_wind_context();
        let param = WindowParam::new(HANN, 0.0);
        assert!(window_init(9, &param, &mut ctx));
        assert_eq!(ctx.i_buffer_size, 9);
        assert_eq!(ctx.pf_window_table.len(), 9);

        assert!(ctx.pf_window_table[0].abs() < 1e-6);
        assert!((ctx.pf_window_table[4] - 1.0).abs() < 1e-6);
        assert!(ctx.pf_window_table[8].abs() < 1e-6);
        assert!((ctx.pf_window_table[2] - ctx.pf_window_table[6]).abs() < 1e-6);

        let mut samples = [1000_i16; 9];
        window_scale_in_place(&mut samples, &ctx);
        assert_eq!(samples[0], 0);
        assert_eq!(samples[4], 1000);
        assert_eq!(samples[8], 0);

        window_close(&mut ctx);
        assert_eq!(ctx.i_buffer_size, 0);
        assert!(ctx.pf_window_table.is_empty());
    }

    #[test]
    fn kaiser_and_none_window_properties() {
        let mut ctx = define_wind_context();
        let none_param = WindowParam::new(NONE, 0.0);
        assert!(window_init(16, &none_param, &mut ctx));
        assert_eq!(ctx.i_buffer_size, 0);
        assert!(ctx.pf_window_table.is_empty());

        let mut buf = [42_i16; 4];
        window_scale_in_place(&mut buf, &ctx);
        assert_eq!(buf, [42_i16; 4]);

        let kaiser_param = WindowParam::new(KAISER, 3.0);
        assert!(window_init(17, &kaiser_param, &mut ctx));
        assert_eq!(ctx.i_buffer_size, 17);
        assert!((ctx.pf_window_table[8] - 1.0).abs() < 1e-6);
        assert!((ctx.pf_window_table[0] - ctx.pf_window_table[16]).abs() < 1e-6);
        assert!(ctx.pf_window_table[0] > 0.0 && ctx.pf_window_table[0] < 0.1);
    }

    #[test]
    fn flattop_and_blackman_harris_center_weights() {
        let mut ctx = WindowContext::new();
        assert!(window_init(5, &WindowParam::new(FLATTOP, 0.0), &mut ctx));
        let expected_ft_mid = FT_A0 + FT_A1 + FT_A2 + FT_A3 + FT_A4;
        assert!((ctx.pf_window_table[2] - expected_ft_mid).abs() < 1e-5);

        assert!(window_init(
            5,
            &WindowParam::new(BLACKMANHARRIS, 0.0),
            &mut ctx
        ));
        let expected_bh_mid = BH_A0 + BH_A1 + BH_A2 + BH_A3;
        assert!((ctx.pf_window_table[2] - expected_bh_mid).abs() < 1e-5);
    }
}
