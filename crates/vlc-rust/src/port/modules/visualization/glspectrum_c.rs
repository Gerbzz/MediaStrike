//! Pure-Rust port of `videolan/vlc` `modules/visualization/glspectrum.c`.
//!
//! Upstream source: `modules/visualization/glspectrum.c`
//! Copyright © 2009-2013 VLC authors and VideoLAN
//! Author: Adrien Maglo <magsoft@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later; embedded FFT routines derived
//! from `modules/visualization/visual/fft.{h,c}` GPL-2.0-or-later and window
//! routines from `modules/visualization/visual/window.{h,c}` LGPL-2.1-or-later).

use std::collections::VecDeque;
use std::f32::consts::PI;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Module descriptor & configuration constants
// ---------------------------------------------------------------------------

pub const MODULE_SHORTNAME: &str = "glSpectrum";
pub const MODULE_DESCRIPTION: &str = "3D OpenGL spectrum visualization";
pub const MODULE_CAPABILITY: &str = "visualization";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTCUT: &str = "glspectrum";

pub const CFG_WIDTH: &str = "glspectrum-width";
pub const CFG_HEIGHT: &str = "glspectrum-height";
pub const DEFAULT_WIDTH: u32 = 400;
pub const DEFAULT_HEIGHT: u32 = 300;
pub const WIDTH_TEXT: &str = "Video width";
pub const WIDTH_LONGTEXT: &str = "The width of the visualization window, in pixels.";
pub const HEIGHT_TEXT: &str = "Video height";
pub const HEIGHT_LONGTEXT: &str = "The height of the visualization window, in pixels.";

pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");

// ---------------------------------------------------------------------------
// Spectrum & OpenGL scene constants
// ---------------------------------------------------------------------------

pub const LOG_OFFSET: f32 = 0.1;
pub const SPECTRUM_WIDTH: f32 = 4.0;
pub const NB_BANDS: usize = 20;
pub const ROTATION_INCREMENT: f32 = 0.1;
pub const BAR_DECREMENT: f32 = 0.075;
pub const ROTATION_MAX: f32 = 20.0;
pub const BAR_MAX_HEIGHT: f32 = 4.2;

pub const LIGHT_ZERO_COLOR: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
pub const LIGHT_ZERO_POSITION: [f32; 4] = [0.0, 3.0, 10.0, 0.0];

/// Horizontal frequency bin boundaries for the 20-band equalizer.
pub const XSCALE: [usize; NB_BANDS + 1] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 11, 15, 20, 27, 36, 47, 62, 82, 107, 141, 184, 255,
];

/// OpenGL constants mirrored from legacy fixed-pipeline headers.
pub mod gl {
    pub type GlEnum = u32;
    pub type GlSizei = i32;
    pub type GlInt = i32;
    pub type GlBoolean = u8;
    pub type GlBitfield = u32;

    pub const GL_TRUE: GlBoolean = 1;
    pub const GL_FALSE: GlBoolean = 0;

    pub const GL_COLOR_BUFFER_BIT: GlBitfield = 0x0000_4000;
    pub const GL_DEPTH_BUFFER_BIT: GlBitfield = 0x0000_0100;

    pub const GL_TRIANGLES: GlEnum = 0x0004;
    pub const GL_SRC_ALPHA: GlEnum = 0x0302;
    pub const GL_ONE_MINUS_SRC_ALPHA: GlEnum = 0x0303;
    pub const GL_FRONT: GlEnum = 0x0404;
    pub const GL_CULL_FACE: GlEnum = 0x0B44;
    pub const GL_DEPTH_TEST: GlEnum = 0x0B71;
    pub const GL_LIGHTING: GlEnum = 0x0B50;
    pub const GL_COLOR_MATERIAL: GlEnum = 0x0B57;
    pub const GL_BLEND: GlEnum = 0x0BE2;
    pub const GL_AMBIENT_AND_DIFFUSE: GlEnum = 0x1602;
    pub const GL_MODELVIEW: GlEnum = 0x1700;
    pub const GL_PROJECTION: GlEnum = 0x1701;
    pub const GL_FLOAT: GlEnum = 0x1406;
    pub const GL_DIFFUSE: GlEnum = 0x1201;
    pub const GL_POSITION: GlEnum = 0x1203;
    pub const GL_SMOOTH: GlEnum = 0x1D01;
    pub const GL_LIGHT0: GlEnum = 0x4000;
    pub const GL_VERTEX_ARRAY: GlEnum = 0x8074;
    pub const GL_NORMAL_ARRAY: GlEnum = 0x8075;
}

use gl::{GlBitfield, GlBoolean, GlEnum, GlInt, GlSizei};

// ---------------------------------------------------------------------------
// Embedded FFT & Windowing (from modules/visualization/visual/{fft,window})
// ---------------------------------------------------------------------------

pub const FFT_BUFFER_SIZE_LOG: usize = 9;
pub const FFT_BUFFER_SIZE: usize = 1 << FFT_BUFFER_SIZE_LOG;
pub const FFT_MAX_VALUE_OUTPUT: u64 = (FFT_BUFFER_SIZE as u64 / 2) * (i16::MAX as u64);
pub const FFT_SCALING_VALUE: u64 = FFT_MAX_VALUE_OUTPUT * FFT_MAX_VALUE_OUTPUT * 2;

/// Window function selection (`enum _enum_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowType {
    #[default]
    None = 0,
    Hann = 1,
    Flattop = 2,
    BlackmanHarris = 3,
    Kaiser = 4,
}

impl WindowType {
    /// Parse a VLC `"effect-fft-window"` preset string (case-insensitive).
    pub fn from_preset_str(s: &str) -> Self {
        if s.eq_ignore_ascii_case("hann") {
            Self::Hann
        } else if s.eq_ignore_ascii_case("flattop") {
            Self::Flattop
        } else if s.eq_ignore_ascii_case("blackmanharris") {
            Self::BlackmanHarris
        } else if s.eq_ignore_ascii_case("kaiser") {
            Self::Kaiser
        } else {
            Self::None
        }
    }
}

/// Window configuration (`window_param`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct WindowParam {
    pub wind_type: WindowType,
    pub kaiser_alpha: f32,
}

impl Default for WindowParam {
    fn default() -> Self {
        Self {
            wind_type: WindowType::None,
            kaiser_alpha: 3.0,
        }
    }
}

/// Precomputed FFT window lookup table (`window_context`).
#[derive(Debug, Clone, Default)]
pub struct WindowContext {
    pub window_table: Vec<f32>,
}

const FT_A0: f32 = 1.000;
const FT_A1: f32 = 1.930;
const FT_A2: f32 = 1.290;
const FT_A3: f32 = 0.388;
const FT_A4: f32 = 0.028;

const BH_A0: f32 = 0.35875;
const BH_A1: f32 = 0.48829;
const BH_A2: f32 = 0.14128;
const BH_A3: f32 = 0.01168;

fn bessi0(x: f32) -> f32 {
    let ax = x.abs();
    if ax < 3.75 {
        let mut y = (x as f64) / 3.75;
        y *= y;
        (1.0 + y
            * (3.5156229
                + y * (3.0899424
                    + y * (1.2067492 + y * (0.2659732 + y * (0.360768e-1 + y * 0.45813e-2))))))
            as f32
    } else {
        let y = 3.75 / (ax as f64);
        (((ax as f64).exp() / (ax as f64).sqrt())
            * (0.39894228
                + y * (0.1328592e-1
                    + y * (0.225319e-2
                        + y * (-0.157565e-2
                            + y * (0.916281e-2
                                + y * (-0.2057706e-1
                                    + y * (0.2635537e-1
                                        + y * (-0.1647633e-1 + y * 0.392377e-2)))))))))
            as f32
    }
}

impl WindowContext {
    /// Initialize lookup table for `buffer_size` samples (`window_init`).
    pub fn init(buffer_size: usize, param: WindowParam) -> Self {
        if buffer_size <= 1 || param.wind_type == WindowType::None {
            return Self {
                window_table: Vec::new(),
            };
        }

        let mut table = vec![0.0_f32; buffer_size];
        let denom = (buffer_size - 1) as f32;

        match param.wind_type {
            WindowType::None => {}
            WindowType::Hann => {
                for (i, slot) in table.iter_mut().enumerate() {
                    let val = i as f32 / denom;
                    *slot = 0.5 - 0.5 * (2.0 * PI * val).cos();
                }
            }
            WindowType::Flattop => {
                for (i, slot) in table.iter_mut().enumerate() {
                    let val = i as f32 / denom;
                    *slot = FT_A0
                        - FT_A1 * (2.0 * PI * val).cos()
                        + FT_A2 * (4.0 * PI * val).cos()
                        - FT_A3 * (6.0 * PI * val).cos()
                        + FT_A4 * (8.0 * PI * val).cos();
                }
            }
            WindowType::BlackmanHarris => {
                for (i, slot) in table.iter_mut().enumerate() {
                    let val = i as f32 / denom;
                    *slot = BH_A0
                        - BH_A1 * (2.0 * PI * val).cos()
                        + BH_A2 * (4.0 * PI * val).cos()
                        - BH_A3 * (6.0 * PI * val).cos();
                }
            }
            WindowType::Kaiser => {
                let pialph = PI * param.kaiser_alpha;
                let bessi0_pialph = bessi0(pialph);
                for (i, slot) in table.iter_mut().enumerate() {
                    let val = i as f32 / denom;
                    let term = 2.0 * val - 1.0;
                    let sqr = (1.0 - term * term).max(0.0).sqrt();
                    *slot = bessi0(pialph * sqr) / bessi0_pialph;
                }
            }
        }

        Self {
            window_table: table,
        }
    }

    /// Scale an integer sample buffer in-place (`window_scale_in_place`).
    pub fn scale_in_place(&self, buffer: &mut [i16]) {
        for (sample, &factor) in buffer.iter_mut().zip(self.window_table.iter()) {
            *sample = ((*sample as f32) * factor) as i16;
        }
    }
}

/// Iterative radix-2 FFT state (`fft_state`).
#[derive(Debug, Clone)]
pub struct FftState {
    real: [f32; FFT_BUFFER_SIZE],
    imag: [f32; FFT_BUFFER_SIZE],
    bit_reverse: [usize; FFT_BUFFER_SIZE],
    sintable: [f32; FFT_BUFFER_SIZE / 2],
    costable: [f32; FFT_BUFFER_SIZE / 2],
}

impl Default for FftState {
    fn default() -> Self {
        Self::new()
    }
}

impl FftState {
    /// Allocate and precompute twiddle and bit-reversal tables (`visual_fft_init`).
    pub fn new() -> Self {
        let mut bit_reverse = [0usize; FFT_BUFFER_SIZE];
        for (i, slot) in bit_reverse.iter_mut().enumerate() {
            *slot = reverse_bits(i);
        }

        let mut costable = [0.0_f32; FFT_BUFFER_SIZE / 2];
        let mut sintable = [0.0_f32; FFT_BUFFER_SIZE / 2];
        for i in 0..(FFT_BUFFER_SIZE / 2) {
            let angle = 2.0 * PI * (i as f32) / (FFT_BUFFER_SIZE as f32);
            costable[i] = angle.cos();
            sintable[i] = angle.sin();
        }

        Self {
            real: [0.0; FFT_BUFFER_SIZE],
            imag: [0.0; FFT_BUFFER_SIZE],
            bit_reverse,
            sintable,
            costable,
        }
    }

    /// Compute frequency-bin intensities (`fft_perform`).
    /// Writes `FFT_BUFFER_SIZE / 2 + 1` elements into `output`.
    pub fn perform(&mut self, input: &[i16; FFT_BUFFER_SIZE], output: &mut [f32; FFT_BUFFER_SIZE]) {
        for (i, &rev) in self.bit_reverse.iter().enumerate() {
            self.real[i] = input[rev] as f32;
            self.imag[i] = 0.0;
        }

        let mut exchanges = 1usize;
        let mut factfact = FFT_BUFFER_SIZE / 2;

        for _ in 0..FFT_BUFFER_SIZE_LOG {
            for j in 0..exchanges {
                let fact_real = self.costable[j * factfact];
                let fact_imag = self.sintable[j * factfact];

                let mut k = j;
                while k < FFT_BUFFER_SIZE {
                    let k1 = k + exchanges;
                    let tmp_real = fact_real * self.real[k1] - fact_imag * self.imag[k1];
                    let tmp_imag = fact_real * self.imag[k1] + fact_imag * self.real[k1];
                    self.real[k1] = self.real[k] - tmp_real;
                    self.imag[k1] = self.imag[k] - tmp_imag;
                    self.real[k] += tmp_real;
                    self.imag[k] += tmp_imag;
                    k += exchanges << 1;
                }
            }
            exchanges <<= 1;
            factfact >>= 1;
        }

        let half = FFT_BUFFER_SIZE / 2;
        for i in 0..=half {
            output[i] = self.real[i] * self.real[i] + self.imag[i] * self.imag[i];
        }
        output[0] /= 4.0;
        output[half] /= 4.0;
    }
}

fn reverse_bits(mut initial: usize) -> usize {
    let mut reversed = 0usize;
    for _ in 0..FFT_BUFFER_SIZE_LOG {
        reversed <<= 1;
        reversed += initial & 1;
        initial >>= 1;
    }
    reversed
}

// ---------------------------------------------------------------------------
// OpenGL vtable abstraction (mirrors struct glspectrum_opengl_vtable + vlc_gl)
// ---------------------------------------------------------------------------

/// Safe Rust equivalent of `struct glspectrum_opengl_vtable` plus `vlc_gl_t`
/// surface lifecycle hooks.
pub trait GlSpectrumBackend: Send {
    fn make_current(&mut self) -> VlcResult<()>;
    fn release_current(&mut self);
    /// Returns `Some((width, height))` when the drawable size changed.
    fn check_size(&mut self) -> Option<(u32, u32)>;
    fn swap(&mut self);

    // Usual GL functions
    fn enable(&mut self, cap: GlEnum);
    fn clear(&mut self, mask: GlBitfield);
    fn draw_arrays(&mut self, mode: GlEnum, first: GlInt, count: GlSizei);
    fn depth_mask(&mut self, flag: GlBoolean);
    fn blend_func(&mut self, sfactor: GlEnum, dfactor: GlEnum);
    fn viewport(&mut self, x: GlInt, y: GlInt, width: GlSizei, height: GlSizei);

    // Legacy fixed-pipeline GL functions
    fn matrix_mode(&mut self, mode: GlEnum);
    fn push_matrix(&mut self);
    fn pop_matrix(&mut self);
    fn frustum(
        &mut self,
        left: f64,
        right: f64,
        bottom: f64,
        top: f64,
        z_near: f64,
        z_far: f64,
    );
    fn translatef(&mut self, x: f32, y: f32, z: f32);
    fn scalef(&mut self, x: f32, y: f32, z: f32);
    fn rotatef(&mut self, angle: f32, x: f32, y: f32, z: f32);
    fn color_material(&mut self, face: GlEnum, mode: GlEnum);
    fn color4f(&mut self, red: f32, green: f32, blue: f32, alpha: f32);
    fn light_fv(&mut self, light: GlEnum, pname: GlEnum, params: &[f32; 4]);
    fn shade_model(&mut self, mode: GlEnum);
    fn vertex_pointer(&mut self, size: GlInt, kind: GlEnum, stride: GlSizei, ptr: &[f32]);
    fn normal_pointer(&mut self, kind: GlEnum, stride: GlSizei, ptr: &[f32]);
    fn enable_client_state(&mut self, array: GlEnum);
    fn disable_client_state(&mut self, array: GlEnum);
}

/// Recorded OpenGL call for deterministic headless verification or software dispatch.
#[derive(Debug, Clone, PartialEq)]
pub enum GlCommand {
    MakeCurrent,
    ReleaseCurrent,
    Viewport(GlInt, GlInt, GlSizei, GlSizei),
    Swap,
    Enable(GlEnum),
    Clear(GlBitfield),
    DrawArrays { mode: GlEnum, first: GlInt, count: GlSizei },
    DepthMask(GlBoolean),
    BlendFunc(GlEnum, GlEnum),
    MatrixMode(GlEnum),
    PushMatrix,
    PopMatrix,
    Frustum(f64, f64, f64, f64, f64, f64),
    Translatef(f32, f32, f32),
    Scalef(f32, f32, f32),
    Rotatef(f32, f32, f32, f32),
    ColorMaterial(GlEnum, GlEnum),
    Color4f(f32, f32, f32, f32),
    Lightfv(GlEnum, GlEnum, [f32; 4]),
    ShadeModel(GlEnum),
    VertexPointer { size: GlInt, kind: GlEnum, stride: GlSizei, len: usize },
    NormalPointer { kind: GlEnum, stride: GlSizei, len: usize },
    EnableClientState(GlEnum),
    DisableClientState(GlEnum),
}

/// Headless recording backend useful for software consumers and unit tests.
#[derive(Debug, Clone)]
pub struct RecordingGlBackend {
    pub width: u32,
    pub height: u32,
    pub size_dirty: bool,
    pub current: bool,
    pub commands: Vec<GlCommand>,
}

impl RecordingGlBackend {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            size_dirty: true,
            current: false,
            commands: Vec::new(),
        }
    }
}

impl GlSpectrumBackend for RecordingGlBackend {
    fn make_current(&mut self) -> VlcResult<()> {
        self.current = true;
        self.commands.push(GlCommand::MakeCurrent);
        Ok(())
    }

    fn release_current(&mut self) {
        self.current = false;
        self.commands.push(GlCommand::ReleaseCurrent);
    }

    fn check_size(&mut self) -> Option<(u32, u32)> {
        if self.size_dirty {
            self.size_dirty = false;
            Some((self.width, self.height))
        } else {
            None
        }
    }

    fn swap(&mut self) {
        self.commands.push(GlCommand::Swap);
    }

    fn enable(&mut self, cap: GlEnum) {
        self.commands.push(GlCommand::Enable(cap));
    }

    fn clear(&mut self, mask: GlBitfield) {
        self.commands.push(GlCommand::Clear(mask));
    }

    fn draw_arrays(&mut self, mode: GlEnum, first: GlInt, count: GlSizei) {
        self.commands
            .push(GlCommand::DrawArrays { mode, first, count });
    }

    fn depth_mask(&mut self, flag: GlBoolean) {
        self.commands.push(GlCommand::DepthMask(flag));
    }

    fn blend_func(&mut self, sfactor: GlEnum, dfactor: GlEnum) {
        self.commands.push(GlCommand::BlendFunc(sfactor, dfactor));
    }

    fn viewport(&mut self, x: GlInt, y: GlInt, width: GlSizei, height: GlSizei) {
        self.commands
            .push(GlCommand::Viewport(x, y, width, height));
    }

    fn matrix_mode(&mut self, mode: GlEnum) {
        self.commands.push(GlCommand::MatrixMode(mode));
    }

    fn push_matrix(&mut self) {
        self.commands.push(GlCommand::PushMatrix);
    }

    fn pop_matrix(&mut self) {
        self.commands.push(GlCommand::PopMatrix);
    }

    fn frustum(
        &mut self,
        left: f64,
        right: f64,
        bottom: f64,
        top: f64,
        z_near: f64,
        z_far: f64,
    ) {
        self.commands
            .push(GlCommand::Frustum(left, right, bottom, top, z_near, z_far));
    }

    fn translatef(&mut self, x: f32, y: f32, z: f32) {
        self.commands.push(GlCommand::Translatef(x, y, z));
    }

    fn scalef(&mut self, x: f32, y: f32, z: f32) {
        self.commands.push(GlCommand::Scalef(x, y, z));
    }

    fn rotatef(&mut self, angle: f32, x: f32, y: f32, z: f32) {
        self.commands.push(GlCommand::Rotatef(angle, x, y, z));
    }

    fn color_material(&mut self, face: GlEnum, mode: GlEnum) {
        self.commands.push(GlCommand::ColorMaterial(face, mode));
    }

    fn color4f(&mut self, red: f32, green: f32, blue: f32, alpha: f32) {
        self.commands.push(GlCommand::Color4f(red, green, blue, alpha));
    }

    fn light_fv(&mut self, light: GlEnum, pname: GlEnum, params: &[f32; 4]) {
        self.commands.push(GlCommand::Lightfv(light, pname, *params));
    }

    fn shade_model(&mut self, mode: GlEnum) {
        self.commands.push(GlCommand::ShadeModel(mode));
    }

    fn vertex_pointer(&mut self, size: GlInt, kind: GlEnum, stride: GlSizei, ptr: &[f32]) {
        self.commands.push(GlCommand::VertexPointer {
            size,
            kind,
            stride,
            len: ptr.len(),
        });
    }

    fn normal_pointer(&mut self, kind: GlEnum, stride: GlSizei, ptr: &[f32]) {
        self.commands.push(GlCommand::NormalPointer {
            kind,
            stride,
            len: ptr.len(),
        });
    }

    fn enable_client_state(&mut self, array: GlEnum) {
        self.commands.push(GlCommand::EnableClientState(array));
    }

    fn disable_client_state(&mut self, array: GlEnum) {
        self.commands.push(GlCommand::DisableClientState(array));
    }
}

// ---------------------------------------------------------------------------
// Bar geometry & OpenGL scene helpers
// ---------------------------------------------------------------------------

/// Precompute the 5-face (30-vertex) bar vertex coordinates and normals (`drawBar`).
pub fn bar_geometry() -> ([f32; 90], [f32; 90]) {
    let w = SPECTRUM_WIDTH / (NB_BANDS as f32) - 0.05;

    #[rustfmt::skip]
    let vertex_coords: [f32; 90] = [
        0.0, 0.0, 0.0,     w, 0.0, 0.0,   0.0, 1.0, 0.0,
        0.0, 1.0, 0.0,     w, 0.0, 0.0,     w, 1.0, 0.0,

        0.0, 0.0,  -w,   0.0, 0.0, 0.0,   0.0, 1.0,  -w,
        0.0, 1.0,  -w,   0.0, 0.0, 0.0,   0.0, 1.0, 0.0,

          w, 0.0, 0.0,     w, 0.0,  -w,     w, 1.0, 0.0,
          w, 1.0, 0.0,     w, 0.0,  -w,     w, 1.0,  -w,

          w, 0.0,  -w,   0.0, 0.0,  -w,   0.0, 1.0,  -w,
        0.0, 1.0,  -w,     w, 1.0,  -w,     w, 0.0,  -w,

        0.0, 1.0, 0.0,     w, 1.0, 0.0,     w, 1.0,  -w,
        0.0, 1.0, 0.0,     w, 1.0,  -w,   0.0, 1.0,  -w,
    ];

    #[rustfmt::skip]
    let normals: [f32; 90] = [
         0.0, 0.0,  1.0,   0.0, 0.0,  1.0,   0.0, 0.0,  1.0,
         0.0, 0.0,  1.0,   0.0, 0.0,  1.0,   0.0, 0.0,  1.0,

        -1.0, 0.0,  0.0,  -1.0, 0.0,  0.0,  -1.0, 0.0,  0.0,
        -1.0, 0.0,  0.0,  -1.0, 0.0,  0.0,  -1.0, 0.0,  0.0,

         1.0, 0.0,  0.0,   1.0, 0.0,  0.0,   1.0, 0.0,  0.0,
         1.0, 0.0,  0.0,   1.0, 0.0,  0.0,   1.0, 0.0,  0.0,

         0.0, 0.0, -1.0,   0.0, 0.0, -1.0,   0.0, 0.0, -1.0,
         0.0, 0.0, -1.0,   0.0, 0.0, -1.0,   0.0, 0.0, -1.0,

         0.0, 1.0,  0.0,   0.0, 1.0,  0.0,   0.0, 1.0,  0.0,
         0.0, 1.0,  0.0,   0.0, 1.0,  0.0,   0.0, 1.0,  0.0,
    ];

    (vertex_coords, normals)
}

/// Initialize the OpenGL scene (`initOpenGLScene`).
pub fn init_opengl_scene<B: GlSpectrumBackend + ?Sized>(vt: &mut B) {
    vt.enable(gl::GL_CULL_FACE);
    vt.enable(gl::GL_DEPTH_TEST);
    vt.depth_mask(gl::GL_TRUE);

    vt.matrix_mode(gl::GL_PROJECTION);
    vt.frustum(-1.0, 1.0, -1.0, 1.0, 0.5, 10.0);

    vt.matrix_mode(gl::GL_MODELVIEW);
    vt.translatef(0.0, -2.0, -2.0);

    // Init the light.
    vt.enable(gl::GL_LIGHTING);

    vt.color_material(gl::GL_FRONT, gl::GL_AMBIENT_AND_DIFFUSE);
    vt.enable(gl::GL_COLOR_MATERIAL);

    vt.enable(gl::GL_LIGHT0);
    vt.light_fv(gl::GL_LIGHT0, gl::GL_DIFFUSE, &LIGHT_ZERO_COLOR);
    vt.light_fv(gl::GL_LIGHT0, gl::GL_POSITION, &LIGHT_ZERO_POSITION);

    vt.shade_model(gl::GL_SMOOTH);

    vt.enable(gl::GL_BLEND);
    vt.blend_func(gl::GL_SRC_ALPHA, gl::GL_ONE_MINUS_SRC_ALPHA);
}

/// Compute clamped RGBA bar color for a bar height (`setBarColor`).
pub fn compute_bar_color(height: f32) -> [f32; 4] {
    let r = (-1.0 + 2.0 / BAR_MAX_HEIGHT * height).clamp(0.0, 1.0);
    let b = (2.0 - 2.0 / BAR_MAX_HEIGHT * height).clamp(0.0, 1.0);
    [r, 0.0, b, 1.0]
}

/// Set the color of one bar of the spectrum (`setBarColor`).
pub fn set_bar_color<B: GlSpectrumBackend + ?Sized>(vt: &mut B, height: f32) {
    let [r, g, b, a] = compute_bar_color(height);
    vt.color4f(r, g, b, a);
}

/// Draw one bar of the spectrum (`drawBar`).
pub fn draw_bar<B: GlSpectrumBackend + ?Sized>(vt: &mut B) {
    let (vertex_coords, normals) = bar_geometry();
    vt.vertex_pointer(3, gl::GL_FLOAT, 0, &vertex_coords);
    vt.normal_pointer(gl::GL_FLOAT, 0, &normals);
    vt.draw_arrays(gl::GL_TRIANGLES, 0, 6 * 5);
}

/// Draw all 20 bars of the spectrum (`drawBars`).
pub fn draw_bars<B: GlSpectrumBackend + ?Sized>(vt: &mut B, heights: &[f32; NB_BANDS]) {
    vt.push_matrix();
    vt.translatef(-2.0, 0.0, 0.0);

    vt.enable_client_state(gl::GL_VERTEX_ARRAY);
    vt.enable_client_state(gl::GL_NORMAL_ARRAY);

    let w = SPECTRUM_WIDTH / (NB_BANDS as f32);
    for &h in heights {
        vt.push_matrix();
        vt.scalef(1.0, h, 1.0);
        set_bar_color(vt, h);
        draw_bar(vt);
        vt.pop_matrix();

        vt.translatef(w, 0.0, 0.0);
    }

    vt.disable_client_state(gl::GL_VERTEX_ARRAY);
    vt.disable_client_state(gl::GL_NORMAL_ARRAY);

    vt.pop_matrix();
}

// ---------------------------------------------------------------------------
// Audio conversion & spectrum computation
// ---------------------------------------------------------------------------

/// Convert a single normalized float32 audio sample into `i16` using the exact
/// IEEE-754 +384.0f clamping trick from `glspectrum.c` / `float32tos16.c`.
#[inline]
pub fn float32_sample_to_s16(sample: f32) -> i16 {
    let bits = (sample + 384.0_f32).to_bits() as i32;
    if bits > 0x43c0_7fff_i32 {
        i16::MAX
    } else if bits < 0x43bf_8000_i32 {
        i16::MIN
    } else {
        (bits - 0x43c0_0000_i32) as i16
    }
}

/// Convert interleaved float32 samples into `i16` samples.
pub fn float32_slice_to_s16(src: &[f32], dst: &mut Vec<i16>) {
    dst.clear();
    dst.reserve(src.len());
    for &sample in src {
        dst.push(float32_sample_to_s16(sample));
    }
}

/// Decode little/native-endian float32 PCM bytes from a `VlcFrame` into `f32` samples.
pub fn decode_fl32_samples(frame: &VlcFrame, channels: usize) -> VlcResult<Vec<f32>> {
    if channels == 0 {
        return Err(VlcError::InvalidArg("channel count must be >= 1".into()));
    }
    let expected_samples = (frame.nb_samples as usize).saturating_mul(channels);
    if expected_samples == 0 {
        return Err(VlcError::InvalidArg("no samples yet".into()));
    }
    let needed_bytes = expected_samples.saturating_mul(4);
    if frame.data.len() < needed_bytes {
        return Err(VlcError::InvalidArg(format!(
            "frame data too short: {} bytes < {} needed",
            frame.data.len(),
            needed_bytes
        )));
    }
    let mut out = Vec::with_capacity(expected_samples);
    for chunk in frame.data[..needed_bytes].chunks_exact(4) {
        out.push(f32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Killable FIFO queue (mirrors vlc_queue_t + dead flag)
// ---------------------------------------------------------------------------

struct QueueInner<T> {
    items: VecDeque<T>,
    dead: bool,
}

/// Thread-safe killable FIFO queue matching `vlc_queue_Enqueue` /
/// `vlc_queue_DequeueKillable` / `vlc_queue_Kill`.
pub struct KillableQueue<T> {
    inner: Mutex<QueueInner<T>>,
    cv: Condvar,
}

impl<T> KillableQueue<T> {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(QueueInner {
                items: VecDeque::new(),
                dead: false,
            }),
            cv: Condvar::new(),
        }
    }

    pub fn enqueue(&self, item: T) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if !guard.dead {
            guard.items.push_back(item);
            self.cv.notify_one();
        }
    }

    pub fn dequeue_killable(&self) -> Option<T> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if guard.dead {
                return None;
            }
            if let Some(item) = guard.items.pop_front() {
                return Some(item);
            }
            guard = self.cv.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
    }

    pub fn try_dequeue(&self) -> Option<T> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if guard.dead {
            None
        } else {
            guard.items.pop_front()
        }
    }

    pub fn kill(&self) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.dead = true;
        guard.items.clear();
        self.cv.notify_all();
    }

    pub fn is_dead(&self) -> bool {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).dead
    }

    pub fn len(&self) -> usize {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .items
            .len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl<T> Default for KillableQueue<T> {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Core glSpectrum state machine & filter
// ---------------------------------------------------------------------------

/// Configuration for opening a `glSpectrum` visualization instance.
#[derive(Debug, Clone, PartialEq)]
pub struct GlSpectrumConfig {
    pub width: u32,
    pub height: u32,
    pub channels: usize,
    pub window_param: WindowParam,
    /// Optional frame pacer hook (`vlc_tick_wait(pts + length / 2)`).
    /// When `false` (default in headless/unit mode), rendering does not sleep.
    pub enable_tick_wait: bool,
}

impl Default for GlSpectrumConfig {
    fn default() -> Self {
        Self {
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            channels: 2,
            window_param: WindowParam::default(),
            enable_tick_wait: false,
        }
    }
}

/// Internal visualization state (`filter_sys_t` + per-thread FFT/bar state).
#[derive(Debug, Clone)]
pub struct GlSpectrumState {
    pub channels: usize,
    pub prev_nb_samples: usize,
    pub prev_s16_buff: Vec<i16>,
    pub rotation_angle: f32,
    pub rotation_increment: f32,
    pub wind_param: WindowParam,
    pub heights: [f32; NB_BANDS],
}

impl GlSpectrumState {
    pub fn new(channels: usize, wind_param: WindowParam) -> VlcResult<Self> {
        if channels == 0 {
            return Err(VlcError::InvalidArg("channels must be >= 1".into()));
        }
        Ok(Self {
            channels,
            prev_nb_samples: 0,
            prev_s16_buff: Vec::new(),
            rotation_angle: 0.0,
            rotation_increment: ROTATION_INCREMENT,
            wind_param,
            heights: [0.0; NB_BANDS],
        })
    }

    /// Process a single interleaved float32 audio buffer, update `heights` and
    /// `rotation_angle`, and issue OpenGL rendering calls on `vt`.
    pub fn process_samples<B: GlSpectrumBackend + ?Sized>(
        &mut self,
        samples_fl32: &[f32],
        nb_samples: usize,
        vt: &mut B,
    ) -> VlcResult<()> {
        if nb_samples == 0 || samples_fl32.len() < nb_samples.saturating_mul(self.channels) {
            return Err(VlcError::InvalidArg("no samples yet".into()));
        }

        if let Some((win_width, win_height)) = vt.check_size() {
            vt.viewport(0, 0, win_width as GlSizei, win_height as GlSizei);
        }

        let needed = nb_samples * self.channels;
        if nb_samples != self.prev_nb_samples {
            self.prev_s16_buff.resize(needed, 0);
            self.prev_nb_samples = nb_samples;
        }
        for (dst, &src) in self.prev_s16_buff[..needed]
            .iter_mut()
            .zip(samples_fl32[..needed].iter())
        {
            *dst = float32_sample_to_s16(src);
        }

        let mut fft_state = FftState::new();
        let wind_ctx = WindowContext::init(FFT_BUFFER_SIZE, self.wind_param);

        let mut p_output = [0.0_f32; FFT_BUFFER_SIZE];
        let mut p_buffer1 = [0_i16; FFT_BUFFER_SIZE];
        let mut p_dest = [0_u16; FFT_BUFFER_SIZE];

        let mut idx = 0usize;
        for i in 0..FFT_BUFFER_SIZE {
            p_buffer1[i] = self.prev_s16_buff[idx];
            idx += self.channels;
            if idx >= needed {
                idx = 0;
            }
        }

        wind_ctx.scale_in_place(&mut p_buffer1);
        fft_state.perform(&p_buffer1, &mut p_output);

        for i in 0..FFT_BUFFER_SIZE {
            let scaled = (p_output[i] as f64) * (u16::MAX as f64) / (FFT_SCALING_VALUE as f64);
            p_dest[i] = scaled.clamp(0.0, u16::MAX as f64) as u16;
        }

        for i in 0..NB_BANDS {
            self.heights[i] -= BAR_DECREMENT;
            if self.heights[i] < 0.0 {
                self.heights[i] = 0.0;
            }

            let mut y: u16 = 0;
            for j in XSCALE[i]..XSCALE[i + 1] {
                if p_dest[j] > y {
                    y = p_dest[j];
                }
            }

            let new_height = if y != 0 {
                ((y as f32) + LOG_OFFSET).ln() * 0.4
            } else {
                0.0
            };
            if new_height > self.heights[i] {
                self.heights[i] = new_height;
            }
        }

        self.rotation_angle += self.rotation_increment;
        if self.rotation_angle <= -ROTATION_MAX {
            self.rotation_increment = ROTATION_INCREMENT;
        } else if self.rotation_angle >= ROTATION_MAX {
            self.rotation_increment = -ROTATION_INCREMENT;
        }

        vt.clear(gl::GL_COLOR_BUFFER_BIT | gl::GL_DEPTH_BUFFER_BIT);
        vt.push_matrix();
        vt.rotatef(self.rotation_angle, 0.0, 1.0, 0.0);
        draw_bars(vt, &self.heights);
        vt.pop_matrix();

        Ok(())
    }

    /// Process a `VlcFrame` containing `VLC_CODEC_FL32` audio samples.
    pub fn process_frame<B: GlSpectrumBackend + ?Sized>(
        &mut self,
        frame: &VlcFrame,
        vt: &mut B,
    ) -> VlcResult<()> {
        let samples = decode_fl32_samples(frame, self.channels)?;
        self.process_samples(&samples, frame.nb_samples as usize, vt)
    }
}

/// Complete `glSpectrum` visualization filter with background render thread
/// (`Open`, `DoWork`, `Thread`, `Close`).
pub struct GlSpectrumFilter<B: GlSpectrumBackend + 'static> {
    queue: Arc<KillableQueue<VlcFrame>>,
    thread: Option<JoinHandle<B>>,
    pub fmt_in_fourcc: VlcFourcc,
    pub fmt_out_fourcc: VlcFourcc,
}

impl<B: GlSpectrumBackend + 'static> GlSpectrumFilter<B> {
    /// Open the module (`Open`), attach GL context, and spawn the worker thread.
    pub fn open(config: GlSpectrumConfig, mut backend: B) -> VlcResult<Self> {
        let mut state = GlSpectrumState::new(config.channels, config.window_param)?;

        backend.make_current()?;
        backend.release_current();

        let queue = Arc::new(KillableQueue::<VlcFrame>::new());
        let worker_queue = Arc::clone(&queue);
        let enable_tick_wait = config.enable_tick_wait;

        let handle = thread::Builder::new()
            .name("vlc-glspectrum".to_string())
            .spawn(move || {
                if backend.make_current().is_err() {
                    return backend;
                }

                init_opengl_scene(&mut backend);

                while let Some(frame) = worker_queue.dequeue_killable() {
                    if state.process_frame(&frame, &mut backend).is_ok() {
                        if enable_tick_wait && frame.length > 0 {
                            let wait_us = (frame.length / 2).max(0) as u64;
                            thread::sleep(Duration::from_micros(wait_us.min(50_000)));
                        }
                        backend.swap();
                    }
                }

                backend.release_current();
                backend
            })
            .map_err(|e| VlcError::Generic(format!("failed to spawn glspectrum thread: {e}")))?;

        Ok(Self {
            queue,
            thread: Some(handle),
            fmt_in_fourcc: VLC_CODEC_FL32,
            fmt_out_fourcc: VLC_CODEC_FL32,
        })
    }

    /// Filter audio callback (`DoWork`): enqueues a duplicate of the audio frame
    /// for rendering and returns the input frame unchanged.
    pub fn do_work(&self, frame: VlcFrame) -> VlcFrame {
        self.queue.enqueue(frame.clone());
        frame
    }

    /// Close the module (`Close`), terminate the worker thread, and return the
    /// owned GL backend.
    pub fn close(mut self) -> Option<B> {
        self.queue.kill();
        self.thread.take().and_then(|h| h.join().ok())
    }
}

impl<B: GlSpectrumBackend + 'static> Drop for GlSpectrumFilter<B> {
    fn drop(&mut self) {
        self.queue.kill();
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_bar_color_match_upstream() {
        assert_eq!(NB_BANDS, 20);
        assert_eq!(XSCALE.len(), NB_BANDS + 1);
        assert_eq!(XSCALE[0], 0);
        assert_eq!(XSCALE[NB_BANDS], 255);
        assert_eq!(FFT_BUFFER_SIZE, 512);

        let (verts, norms) = bar_geometry();
        assert_eq!(verts.len(), 90);
        assert_eq!(norms.len(), 90);
        assert!((verts[3] - 0.15).abs() < 1e-6);

        // height = 0 -> r = 0, b = 1
        assert_eq!(compute_bar_color(0.0), [0.0, 0.0, 1.0, 1.0]);
        // height = 4.2 -> r = 1, b = 0
        let top = compute_bar_color(BAR_MAX_HEIGHT);
        assert!((top[0] - 1.0).abs() < 1e-5);
        assert!((top[2] - 0.0).abs() < 1e-5);
        // midpoint = 2.1 -> r = 0, b = 1? Wait: -1 + 2/4.2*2.1 = 0, 2 - 2/4.2*2.1 = 1.
        // At 3.15 -> r = 0.5, b = 0.5
        let mid = compute_bar_color(3.15);
        assert!((mid[0] - 0.5).abs() < 1e-5);
        assert!((mid[2] - 0.5).abs() < 1e-5);
    }

    #[test]
    fn float32_to_s16_and_window_presets() {
        assert_eq!(float32_sample_to_s16(0.0), 0);
        assert_eq!(float32_sample_to_s16(1.0), i16::MAX);
        assert_eq!(float32_sample_to_s16(2.5), i16::MAX);
        assert_eq!(float32_sample_to_s16(-1.0), i16::MIN);
        assert_eq!(float32_sample_to_s16(-3.0), i16::MIN);

        assert_eq!(WindowType::from_preset_str("HANN"), WindowType::Hann);
        assert_eq!(WindowType::from_preset_str("Kaiser"), WindowType::Kaiser);
        assert_eq!(WindowType::from_preset_str("unknown"), WindowType::None);

        let hann = WindowContext::init(
            FFT_BUFFER_SIZE,
            WindowParam {
                wind_type: WindowType::Hann,
                kaiser_alpha: 3.0,
            },
        );
        assert_eq!(hann.window_table.len(), FFT_BUFFER_SIZE);
        assert!(hann.window_table[0].abs() < 1e-5);
        assert!((hann.window_table[FFT_BUFFER_SIZE / 2] - 1.0).abs() < 1e-3);
    }

    #[test]
    fn spectrum_state_processes_sine_wave_and_oscillates_rotation() {
        let mut gl = RecordingGlBackend::new(400, 300);
        init_opengl_scene(&mut gl);
        assert!(gl.commands.contains(&GlCommand::Enable(gl::GL_LIGHTING)));
        assert!(gl
            .commands
            .contains(&GlCommand::Frustum(-1.0, 1.0, -1.0, 1.0, 0.5, 10.0)));

        let mut state = GlSpectrumState::new(
            2,
            WindowParam {
                wind_type: WindowType::Hann,
                kaiser_alpha: 3.0,
            },
        )
        .unwrap();

        // Generate 512 stereo samples of a strong sine wave.
        let nb_samples = 512usize;
        let mut samples = Vec::with_capacity(nb_samples * 2);
        for i in 0..nb_samples {
            let s = (2.0 * PI * 32.0 * (i as f32) / 512.0).sin() * 0.9;
            samples.push(s);
            samples.push(s);
        }

        state.process_samples(&samples, nb_samples, &mut gl).unwrap();
        assert!(state.heights.iter().any(|&h| h > 0.0));
        assert!((state.rotation_angle - ROTATION_INCREMENT).abs() < 1e-6);

        // Verify rotation bounces at ROTATION_MAX.
        state.rotation_angle = ROTATION_MAX - 0.05;
        state.process_samples(&samples, nb_samples, &mut gl).unwrap();
        assert_eq!(state.rotation_increment, -ROTATION_INCREMENT);

        // Verify viewport was set once when size_dirty was true, and 20 bars drawn per frame.
        let viewport_count = gl
            .commands
            .iter()
            .filter(|c| matches!(c, GlCommand::Viewport(0, 0, 400, 300)))
            .count();
        assert_eq!(viewport_count, 1);

        let draw_count = gl
            .commands
            .iter()
            .filter(|c| matches!(c, GlCommand::DrawArrays { count: 30, .. }))
            .count();
        assert_eq!(draw_count, NB_BANDS * 2);
    }

    #[test]
    fn killable_queue_and_filter_open_close() {
        let q = KillableQueue::new();
        q.enqueue(10);
        q.enqueue(20);
        assert_eq!(q.len(), 2);
        assert_eq!(q.try_dequeue(), Some(10));
        q.kill();
        assert!(q.is_dead());
        assert_eq!(q.dequeue_killable(), None);

        let backend = RecordingGlBackend::new(DEFAULT_WIDTH, DEFAULT_HEIGHT);
        let filter = GlSpectrumFilter::open(GlSpectrumConfig::default(), backend).unwrap();
        assert_eq!(filter.fmt_in_fourcc, VLC_CODEC_FL32);
        assert_eq!(filter.fmt_out_fourcc, VLC_CODEC_FL32);

        let frame = VlcFrame::new(vec![0u8; 16]);
        let ret = filter.do_work(frame);
        assert_eq!(ret.data.len(), 16);

        let closed_backend = filter.close().expect("worker thread should return backend");
        assert!(!closed_backend.current);
        assert!(closed_backend
            .commands
            .contains(&GlCommand::Enable(gl::GL_CULL_FACE)));
    }
}
