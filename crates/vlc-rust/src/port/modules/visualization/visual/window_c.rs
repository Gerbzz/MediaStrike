//! Pure-Rust port of `videolan/vlc` `modules/visualization/visual/window.c`
//! (and its paired declarations from `window.h` / `window_presets.h`).
//!
//! Implementation of FFT window routines for audio visualization spectrum
//! analyzers (Hann, Flat Top, Blackman-Harris, Kaiser, and Rectangular/None).
//!
//! Upstream provenance:
//! - Original file: `modules/visualization/visual/window.c`
//! - Copyright (C) 2014 Ronald Wright
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::collections::HashMap;
use std::f32::consts::PI;

use crate::prelude::*;

/// Number of supported FFT window presets (`NB_WINDOWS` in `window_presets.h`).
pub const NB_WINDOWS: usize = 5;

/// Preset identifier names (`window_list` in `window_presets.h`).
pub const WINDOW_LIST: [&str; NB_WINDOWS] = [
    "none",
    "hann",
    "flattop",
    "blackmanharris",
    "kaiser",
];

/// Human-readable preset names (`window_list_text` in `window_presets.h`).
pub const WINDOW_LIST_TEXT: [&str; NB_WINDOWS] = [
    "None",
    "Hann",
    "Flat Top",
    "Blackman-Harris",
    "Kaiser",
];

/// Flat top window coefficients (`FT_A0`..`FT_A4`).
pub const FT_A0: f32 = 1.000;
pub const FT_A1: f32 = 1.930;
pub const FT_A2: f32 = 1.290;
pub const FT_A3: f32 = 0.388;
pub const FT_A4: f32 = 0.028;

/// Blackman-Harris window coefficients (`BH_A0`..`BH_A3`).
pub const BH_A0: f32 = 0.35875;
pub const BH_A1: f32 = 0.48829;
pub const BH_A2: f32 = 0.14128;
pub const BH_A3: f32 = 0.01168;

/// Window type enum (`enum _enum_window_type` / `window_type` in `window.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum WindowType {
    /// Rectangular window (no windowing applied).
    #[default]
    None = 0,
    /// Hann window.
    Hann = 1,
    /// Flat top window.
    Flattop = 2,
    /// Blackman-Harris window.
    BlackmanHarris = 3,
    /// Kaiser-Bessel window.
    Kaiser = 4,
}

impl WindowType {
    /// Converts a preset index (`0..NB_WINDOWS`) to `WindowType`.
    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::None),
            1 => Some(Self::Hann),
            2 => Some(Self::Flattop),
            3 => Some(Self::BlackmanHarris),
            4 => Some(Self::Kaiser),
            _ => None,
        }
    }

    /// Returns the canonical preset string from `WINDOW_LIST`.
    pub const fn as_str(self) -> &'static str {
        WINDOW_LIST[self as usize]
    }
}

/// Window parameter structure (`struct _struct_window_param` / `window_param` in `window.h`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct WindowParam {
    /// Window type.
    pub wind_type: WindowType,
    /// Kaiser window alpha parameter.
    pub f_kaiser_alpha: f32,
}

/// Window context structure (`struct _struct_window_context` / `window_context` in `window.h`).
///
/// Replaces `DEFINE_WIND_CONTEXT(name)` with `WindowContext::new()` / `WindowContext::default()`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WindowContext {
    /// Storage for window function values (`pf_window_table`).
    pub pf_window_table: Vec<f32>,
    /// Buffer size for the window (`i_buffer_size`).
    pub i_buffer_size: usize,
}

impl WindowContext {
    /// Creates an empty window context matching `DEFINE_WIND_CONTEXT`.
    pub const fn new() -> Self {
        Self {
            pf_window_table: Vec::new(),
            i_buffer_size: 0,
        }
    }
}

/// Trait abstracting VLC variable inheritance (`var_InheritFloat` / `var_InheritString`)
/// for `window_get_param`.
pub trait WindowConfigSource {
    /// Retrieves a floating-point variable by name (defaults to `0.0` if absent).
    fn inherit_float(&self, name: &str) -> f32;

    /// Retrieves a string variable by name.
    fn inherit_string(&self, name: &str) -> Option<String>;
}

impl WindowConfigSource for HashMap<String, VlcValue> {
    fn inherit_float(&self, name: &str) -> f32 {
        match self.get(name) {
            Some(VlcValue::Float(v)) => *v,
            Some(VlcValue::Int(v)) => *v as f32,
            Some(VlcValue::String(s)) => s.trim().parse::<f32>().unwrap_or(0.0),
            _ => 0.0,
        }
    }

    fn inherit_string(&self, name: &str) -> Option<String> {
        match self.get(name) {
            Some(VlcValue::String(s)) => Some(s.clone()),
            _ => None,
        }
    }
}

impl WindowConfigSource for VlcMeta {
    fn inherit_float(&self, name: &str) -> f32 {
        self.get(name)
            .and_then(|s| s.trim().parse::<f32>().ok())
            .unwrap_or(0.0)
    }

    fn inherit_string(&self, name: &str) -> Option<String> {
        self.get(name).map(str::to_owned)
    }
}

/// The modified Bessel function of the first kind of order zero, `I0(x)`.
///
/// Ported from Numerical Recipes in C (Chapter 6) polynomial approximation,
/// accumulating polynomial terms in `f64` precision before returning `f32`.
pub fn bessi0(x: f32) -> f32 {
    let ax = x.abs();
    let ans: f64;
    if ax < 3.75 {
        let mut y = (x as f64) / 3.75;
        y *= y;
        ans = 1.0
            + y * (3.515_622_9
                + y * (3.089_942_4
                    + y * (1.206_749_2
                        + y * (0.265_973_2 + y * (0.360_768e-1 + y * 0.458_13e-2)))));
    } else {
        let y = 3.75 / (ax as f64);
        let ax_f64 = ax as f64;
        ans = (ax_f64.exp() / ax_f64.sqrt())
            * (0.398_942_28
                + y * (0.132_859_2e-1
                    + y * (0.225_319e-2
                        + y * (-0.157_565e-2
                            + y * (0.916_281e-2
                                + y * (-0.205_770_6e-1
                                    + y * (0.263_553_7e-1
                                        + y * (-0.164_763_3e-1 + y * 0.392_377e-2))))))));
    }
    ans as f32
}

/// Matches a preset string case-insensitively against `WINDOW_LIST`.
pub fn window_type_from_str(preset: &str) -> Option<WindowType> {
    for (i, &candidate) in WINDOW_LIST.iter().enumerate() {
        if preset.eq_ignore_ascii_case(candidate) {
            return WindowType::from_index(i);
        }
    }
    None
}

/// Obtain the window type and Kaiser parameter from VLC configuration variables.
///
/// Mirrors `window_get_param( vlc_object_t * p_aout, window_param * p_param )`.
/// Falls back to `WindowType::None` (rectangular window) if `"effect-fft-window"`
/// is missing or does not match any preset in `WINDOW_LIST`.
pub fn window_get_param<S: WindowConfigSource + ?Sized>(source: &S, p_param: &mut WindowParam) {
    /* Fetch Kaiser parameter */
    p_param.f_kaiser_alpha = source.inherit_float("effect-kaiser-param");

    /* Fetch window type */
    if let Some(psz_preset) = source.inherit_string("effect-fft-window") {
        if let Some(wind_type) = window_type_from_str(&psz_preset) {
            p_param.wind_type = wind_type;
            return;
        }
    }

    p_param.wind_type = WindowType::None;
}

/// Initialization routine - sets up a lookup table for scaling a sample buffer
/// by window data.
///
/// For `WindowType::None`, initializes an empty lookup table (`i_buffer_size = 0`)
/// and returns `true` (rectangular / no window).
/// For all other window types, requires `i_buffer_size > 0`; returns `false` if
/// `i_buffer_size == 0`.
pub fn window_init(
    i_buffer_size: usize,
    p_param: &WindowParam,
    p_ctx: &mut WindowContext,
) -> bool {
    let wind_type = p_param.wind_type;

    if !matches!(
        wind_type,
        WindowType::Hann | WindowType::Flattop | WindowType::BlackmanHarris | WindowType::Kaiser
    ) {
        /* Assume a rectangular window (i.e. no window) */
        p_ctx.pf_window_table.clear();
        p_ctx.i_buffer_size = 0;
        return true;
    }

    if i_buffer_size == 0 {
        return false;
    }

    let mut pf_table = Vec::with_capacity(i_buffer_size);
    let i_buffer_size_minus_1 = i_buffer_size - 1;

    match wind_type {
        WindowType::Hann => {
            /* Hann window */
            for i in 0..i_buffer_size {
                let f_val = if i_buffer_size_minus_1 == 0 {
                    0.0
                } else {
                    (i as f32) / (i_buffer_size_minus_1 as f32)
                };
                pf_table.push(0.5 - 0.5 * (2.0 * PI * f_val).cos());
            }
        }
        WindowType::Flattop => {
            /* Flat top window */
            for i in 0..i_buffer_size {
                let f_val = if i_buffer_size_minus_1 == 0 {
                    0.0
                } else {
                    (i as f32) / (i_buffer_size_minus_1 as f32)
                };
                pf_table.push(
                    FT_A0
                        - FT_A1 * (2.0 * PI * f_val).cos()
                        + FT_A2 * (4.0 * PI * f_val).cos()
                        - FT_A3 * (6.0 * PI * f_val).cos()
                        + FT_A4 * (8.0 * PI * f_val).cos(),
                );
            }
        }
        WindowType::BlackmanHarris => {
            /* Blackman-Harris window */
            for i in 0..i_buffer_size {
                let f_val = if i_buffer_size_minus_1 == 0 {
                    0.0
                } else {
                    (i as f32) / (i_buffer_size_minus_1 as f32)
                };
                pf_table.push(
                    BH_A0
                        - BH_A1 * (2.0 * PI * f_val).cos()
                        + BH_A2 * (4.0 * PI * f_val).cos()
                        - BH_A3 * (6.0 * PI * f_val).cos(),
                );
            }
        }
        WindowType::Kaiser => {
            /* Kaiser window */
            let f_pialph = PI * p_param.f_kaiser_alpha;
            let f_bessi0_pialph = bessi0(f_pialph);
            for i in 0..i_buffer_size {
                let f_val = if i_buffer_size_minus_1 == 0 {
                    0.0
                } else {
                    (i as f32) / (i_buffer_size_minus_1 as f32)
                };
                let f_term_to_square = 2.0 * f_val - 1.0;
                let f_sqd_term = f_term_to_square * f_term_to_square;
                let f_sqr_term = (1.0 - f_sqd_term).max(0.0).sqrt();
                pf_table.push(bessi0(f_pialph * f_sqr_term) / f_bessi0_pialph);
            }
        }
        WindowType::None => unreachable!(),
    }

    p_ctx.pf_window_table = pf_table;
    p_ctx.i_buffer_size = i_buffer_size;
    true
}

/// Perform an in-place scaling of the input sample buffer by the window data
/// referenced from the specified context.
pub fn window_scale_in_place(p_buffer: &mut [i16], p_ctx: &WindowContext) {
    let count = p_buffer
        .len()
        .min(p_ctx.i_buffer_size)
        .min(p_ctx.pf_window_table.len());
    for i in 0..count {
        p_buffer[i] = ((p_buffer[i] as f32) * p_ctx.pf_window_table[i]) as i16;
    }
}

/// Clear and release the window lookup table from the context.
pub fn window_close(p_ctx: &mut WindowContext) {
    if !p_ctx.pf_window_table.is_empty() || p_ctx.i_buffer_size != 0 {
        p_ctx.pf_window_table.clear();
        p_ctx.pf_window_table.shrink_to_fit();
        p_ctx.i_buffer_size = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bessi0_matches_known_values() {
        assert!((bessi0(0.0) - 1.0).abs() < 1e-6);
        assert!((bessi0(1.0) - 1.266_065_8).abs() < 1e-5);
        assert!((bessi0(-1.0) - 1.266_065_8).abs() < 1e-5);
        assert!((bessi0(5.0) - 27.239_872).abs() < 1e-3);
    }

    #[test]
    fn window_get_param_resolves_case_insensitively_and_falls_back() {
        let mut vars = HashMap::new();
        vars.insert("effect-kaiser-param".to_string(), VlcValue::Float(3.0));
        vars.insert(
            "effect-fft-window".to_string(),
            VlcValue::String("BlackmanHarris".to_string()),
        );

        let mut param = WindowParam::default();
        window_get_param(&vars, &mut param);
        assert_eq!(param.wind_type, WindowType::BlackmanHarris);
        assert!((param.f_kaiser_alpha - 3.0).abs() < 1e-6);

        vars.insert(
            "effect-fft-window".to_string(),
            VlcValue::String("unknown-preset".to_string()),
        );
        window_get_param(&vars, &mut param);
        assert_eq!(param.wind_type, WindowType::None);
    }

    #[test]
    fn hann_flattop_blackman_harris_and_kaiser_windows_init_and_close() {
        let mut ctx = WindowContext::new();

        let hann = WindowParam {
            wind_type: WindowType::Hann,
            f_kaiser_alpha: 0.0,
        };
        assert!(window_init(5, &hann, &mut ctx));
        assert_eq!(ctx.i_buffer_size, 5);
        assert_eq!(ctx.pf_window_table.len(), 5);
        assert!(ctx.pf_window_table[0].abs() < 1e-6);
        assert!((ctx.pf_window_table[2] - 1.0).abs() < 1e-6);
        assert!(ctx.pf_window_table[4].abs() < 1e-6);

        let kaiser = WindowParam {
            wind_type: WindowType::Kaiser,
            f_kaiser_alpha: 3.0,
        };
        assert!(window_init(9, &kaiser, &mut ctx));
        assert_eq!(ctx.i_buffer_size, 9);
        assert!((ctx.pf_window_table[4] - 1.0).abs() < 1e-6);
        assert!((ctx.pf_window_table[0] - ctx.pf_window_table[8]).abs() < 1e-6);

        let none = WindowParam {
            wind_type: WindowType::None,
            f_kaiser_alpha: 0.0,
        };
        assert!(window_init(16, &none, &mut ctx));
        assert_eq!(ctx.i_buffer_size, 0);
        assert!(ctx.pf_window_table.is_empty());

        assert!(window_init(8, &WindowParam {
            wind_type: WindowType::Flattop,
            f_kaiser_alpha: 0.0,
        }, &mut ctx));
        assert_eq!(ctx.pf_window_table.len(), 8);
        window_close(&mut ctx);
        assert_eq!(ctx.i_buffer_size, 0);
        assert!(ctx.pf_window_table.is_empty());
    }

    #[test]
    fn scale_in_place_applies_hann_and_noops_on_rectangular() {
        let mut ctx = WindowContext::new();
        let hann = WindowParam {
            wind_type: WindowType::Hann,
            f_kaiser_alpha: 0.0,
        };
        assert!(window_init(5, &hann, &mut ctx));

        let mut samples = [1000_i16, 1000, 1000, 1000, 1000];
        window_scale_in_place(&mut samples, &ctx);
        assert_eq!(samples[0], 0);
        assert!((samples[1] - 500).abs() <= 1);
        assert_eq!(samples[2], 1000);
        assert!((samples[3] - 500).abs() <= 1);
        assert_eq!(samples[4], 0);

        let none = WindowParam {
            wind_type: WindowType::None,
            f_kaiser_alpha: 0.0,
        };
        assert!(window_init(5, &none, &mut ctx));
        let mut raw = [1234_i16, -5678, 910, -1112, 42];
        window_scale_in_place(&mut raw, &ctx);
        assert_eq!(raw, [1234, -5678, 910, -1112, 42]);
    }
}
