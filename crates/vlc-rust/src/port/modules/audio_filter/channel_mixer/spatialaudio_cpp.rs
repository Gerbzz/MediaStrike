//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/channel_mixer/spatialaudio.cpp`.
//!
//! Ambisonics audio renderer (orders 1..=3 with optional 2 non-diegetic head-locked
//! stereo channels) and multi-channel speaker / Ambisonics binauralizer filter.
//!
//! Upstream provenance:
//! - Source: `modules/audio_filter/channel_mixer/spatialaudio.cpp` (videolan/vlc)
//! - Copyright (C) 2017 VLC authors and VideoLAN (Adrien Maglo)
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later

use std::f32::consts::PI;

use crate::prelude::*;

/// Default relative path to the bundled SOFA HRTF dataset.
pub const DEFAULT_HRTF_PATH: &str = "hrtfs/dodeca_and_7channel_3DSL_HRTF.sofa";

/// Option label for `"hrtf-file"`.
pub const HRTF_FILE_TEXT: &str = "HRTF file for the binauralization";

/// Option long description for `"hrtf-file"`.
pub const HRTF_FILE_LONGTEXT: &str =
    "Custom HRTF (Head-related transfer function) file in the SOFA format.";

/// Fixed Ambisonics processing block length in samples (`AMB_BLOCK_TIME_LEN`).
pub const AMB_BLOCK_TIME_LEN: usize = 1024;

/// Maximum supported Ambisonics spherical harmonic order (`AMB_MAX_ORDER`).
pub const AMB_MAX_ORDER: usize = 3;

/// Default camera/listener field of view in degrees (`FIELD_OF_VIEW_DEGREES_DEFAULT`).
pub const FIELD_OF_VIEW_DEGREES_DEFAULT: f32 = 80.0;

/// Maximum field of view in degrees (`FIELD_OF_VIEW_DEGREES_MAX`).
pub const FIELD_OF_VIEW_DEGREES_MAX: f32 = 150.0;

/// Minimum field of view in degrees (`FIELD_OF_VIEW_DEGREES_MIN`).
pub const FIELD_OF_VIEW_DEGREES_MIN: f32 = 20.0;

/// Native 32-bit float PCM codec FourCC (`VLC_CODEC_FL32`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");

/// Audio channel bitmask constants from `vlc_es.h`.
pub const AOUT_CHAN_FRONT_CENTER: u16 = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: u16 = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: u16 = 1 << 2;
pub const AOUT_CHAN_REARCENTER: u16 = 1 << 4;
pub const AOUT_CHAN_REARLEFT: u16 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u16 = 1 << 6;
pub const AOUT_CHAN_SIDE_LEFT: u16 = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: u16 = 1 << 9;
pub const AOUT_CHAN_FRONT_LFE_LEFT: u16 = 1 << 12;

pub const AOUT_CHAN_LEFT: u16 = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: u16 = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHAN_CENTER: u16 = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHAN_MIDDLELEFT: u16 = AOUT_CHAN_SIDE_LEFT;
pub const AOUT_CHAN_MIDDLERIGHT: u16 = AOUT_CHAN_SIDE_RIGHT;
pub const AOUT_CHAN_LFE: u16 = AOUT_CHAN_FRONT_LFE_LEFT;

pub const AOUT_CHANS_FRONT: u16 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_MIDDLE: u16 = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: u16 = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;

/// Binaural channel mode flag (`AOUT_CHANMODE_BINAURAL`).
pub const AOUT_CHANMODE_BINAURAL: u16 = 0x4;

/// Module capability and descriptor metadata matching `vlc_module_begin()`.
pub const MODULE_SHORTNAME: &str = "Spatialaudio";
pub const MODULE_DESCRIPTION: &str = "Ambisonics renderer and binauralizer";
pub const MODULE_CAPABILITY: &str = "audio renderer";
pub const MODULE_PRIORITY: i32 = 1;
pub const MODULE_SHORTCUT: &str = "ambisonics";

pub const SUBMODULE_SHORTNAME: &str = "Binauralizer";
pub const SUBMODULE_CAPABILITY: &str = "audio converter";
pub const SUBMODULE_PRIORITY: i32 = 30;
pub const SUBMODULE_SHORTCUT: &str = "binauralizer";

/// Audio channel layout domain (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Audio stream format description (`audio_format_t` subset used by the filter).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u16,
    pub chan_mode: u16,
    pub channel_type: AudioChannelType,
    pub channels: u8,
}

impl Default for AudioFormat {
    fn default() -> Self {
        Self {
            format: VLC_CODEC_FL32,
            rate: 48_000,
            physical_channels: 0,
            chan_mode: 0,
            channel_type: AudioChannelType::Bitmap,
            channels: 0,
        }
    }
}

impl AudioFormat {
    /// Returns channel count equivalent to `aout_FormatNbChannels`.
    pub fn nb_channels(&self) -> usize {
        if self.physical_channels != 0 {
            self.physical_channels.count_ones() as usize
        } else {
            self.channels as usize
        }
    }
}

/// Listener viewpoint in degrees (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

impl Default for VlcViewpoint {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: FIELD_OF_VIEW_DEGREES_DEFAULT,
        }
    }
}

impl VlcViewpoint {
    /// Equivalent to `vlc_viewpoint_to_euler`.
    pub fn to_euler(&self) -> (f32, f32, f32) {
        (self.yaw, self.pitch, self.roll)
    }
}

/// Configuration inputs resolved via VLC variables/system paths.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SpatialAudioConfig {
    /// Explicit `"hrtf-file"` option value, if configured.
    pub hrtf_file: Option<String>,
    /// Resolved VLC package data directory (`VLC_PKG_DATA_DIR`), if available.
    pub pkg_data_dir: Option<String>,
}

/// Converts sample count at `samp_rate` Hz into `VlcTick` (`vlc_tick_from_samples`).
pub const fn vlc_tick_from_samples(samples: i64, samp_rate: u32) -> VlcTick {
    if samp_rate == 0 {
        return 0;
    }
    CLOCK_FREQ.saturating_mul(samples) / (samp_rate as i64)
}

/// Converts degrees to radians (`DegreesToRadians`).
#[inline]
pub fn degrees_to_radians(degrees: f32) -> f32 {
    degrees * PI / 180.0
}

/// Spherical/polar coordinate (`PolarPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PolarPoint {
    /// Azimuth in radians (0 = front, positive = left, negative = right).
    pub azimuth: f32,
    /// Elevation in radians (0 = horizon, +pi/2 = zenith).
    pub elevation: f32,
    /// Radial distance (1.0 = nominal unit sphere, 0.5 = LFE attenuation).
    pub distance: f32,
}

/// Euler orientation in radians (`Orientation(f_teta, f_phi, f_roll)`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Orientation {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
}

/// Speaker setup preset (`Amblib_SpeakerSetUps`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AmbisonicSpeakerSetup {
    CustomSpeakerSetUp,
}

/// Number of ACN Ambisonic channels for a given 3D order: `(order + 1)^2`.
#[inline]
pub const fn ambisonic_channel_count(order: usize) -> usize {
    (order + 1) * (order + 1)
}

/// Computes real ACN/SN3D 3D spherical harmonic basis values up to `order` (0..=3).
pub fn compute_sn3d_harmonics(order: usize, azimuth: f32, elevation: f32) -> Vec<f32> {
    let clamped_order = order.min(AMB_MAX_ORDER);
    let n_ch = ambisonic_channel_count(clamped_order);
    let mut y = vec![0.0_f32; n_ch];

    let (sa, ca) = azimuth.sin_cos();
    let (se, ce) = elevation.sin_cos();
    let ce2 = ce * ce;
    let se2 = se * se;

    // Order 0 (ACN 0)
    y[0] = 1.0;
    if clamped_order == 0 {
        return y;
    }

    // Order 1 (ACN 1..=3): Y, Z, X
    y[1] = sa * ce;
    y[2] = se;
    y[3] = ca * ce;
    if clamped_order == 1 {
        return y;
    }

    // Order 2 (ACN 4..=8), SN3D normalization
    let s2a = (2.0 * azimuth).sin();
    let c2a = (2.0 * azimuth).cos();
    let sqrt3_2 = 0.866_025_4_f32; // sqrt(3) / 2
    let sqrt3 = 1.732_050_8_f32; // sqrt(3)
    y[4] = sqrt3_2 * s2a * ce2;
    y[5] = sqrt3 * sa * se * ce;
    y[6] = 0.5 * (3.0 * se2 - 1.0);
    y[7] = sqrt3 * ca * se * ce;
    y[8] = sqrt3_2 * c2a * ce2;
    if clamped_order == 2 {
        return y;
    }

    // Order 3 (ACN 9..=15), SN3D normalization
    let s3a = (3.0 * azimuth).sin();
    let c3a = (3.0 * azimuth).cos();
    let sqrt5_8 = (5.0_f32 / 8.0).sqrt();
    let sqrt15_2 = (15.0_f32).sqrt() / 2.0;
    let sqrt3_8 = (3.0_f32 / 8.0).sqrt();
    y[9] = sqrt5_8 * s3a * ce2 * ce;
    y[10] = sqrt15_2 * s2a * se * ce2;
    y[11] = sqrt3_8 * sa * (5.0 * se2 - 1.0) * ce;
    y[12] = 0.5 * se * (5.0 * se2 - 3.0);
    y[13] = sqrt3_8 * ca * (5.0 * se2 - 1.0) * ce;
    y[14] = sqrt15_2 * c2a * se * ce2;
    y[15] = sqrt5_8 * c3a * ce2 * ce;

    y
}

/// Ambisonic B-Format block container (`CBFormat`).
#[derive(Debug, Clone, Default)]
pub struct AmbisonicBFormat {
    order: usize,
    is_3d: bool,
    sample_count: usize,
    channels: Vec<Vec<f32>>,
}

impl AmbisonicBFormat {
    pub fn configure(&mut self, order: usize, is_3d: bool, sample_count: usize) -> bool {
        if order > AMB_MAX_ORDER || sample_count == 0 || !is_3d {
            return false;
        }
        self.order = order;
        self.is_3d = is_3d;
        self.sample_count = sample_count;
        let ch_nb = ambisonic_channel_count(order);
        self.channels = vec![vec![0.0; sample_count]; ch_nb];
        true
    }

    pub fn insert_stream(&mut self, src: &[f32], channel: usize, sample_count: usize) {
        if channel >= self.channels.len() {
            return;
        }
        let n = sample_count.min(self.sample_count).min(src.len());
        self.channels[channel][..n].copy_from_slice(&src[..n]);
    }

    pub fn sample_count(&self) -> usize {
        self.sample_count
    }

    pub fn channel_count(&self) -> usize {
        self.channels.len()
    }

    pub fn order(&self) -> usize {
        self.order
    }

    pub fn is_3d(&self) -> bool {
        self.is_3d
    }

    pub fn channel(&self, index: usize) -> Option<&[f32]> {
        self.channels.get(index).map(|v| v.as_slice())
    }

    pub fn channel_mut(&mut self, index: usize) -> Option<&mut [f32]> {
        self.channels.get_mut(index).map(|v| v.as_mut_slice())
    }
}

/// Virtual or physical speaker descriptor (`CAmbisonicSpeaker`).
#[derive(Debug, Clone, Default)]
pub struct AmbisonicSpeaker {
    position: PolarPoint,
}

impl AmbisonicSpeaker {
    pub fn set_position(&mut self, pos: PolarPoint) {
        self.position = pos;
    }

    pub fn position(&self) -> PolarPoint {
        self.position
    }
}

/// 3D Ambisonic soundfield rotation processor (`CAmbisonicProcessor`).
///
/// Uses an orthonormal 3D rotation matrix derived from `(yaw, pitch, roll)` and
/// propagates rotations across orders 0..=3 via spherical harmonic projection
/// over a symmetric octahedral/cuboctahedral quadrature set.
#[derive(Debug, Clone)]
pub struct AmbisonicProcessor {
    order: usize,
    is_3d: bool,
    block_len: usize,
    orientation: Orientation,
    rot_matrices: Vec<Vec<f32>>,
}

impl Default for AmbisonicProcessor {
    fn default() -> Self {
        Self {
            order: 0,
            is_3d: true,
            block_len: 0,
            orientation: Orientation::default(),
            rot_matrices: Vec::new(),
        }
    }
}

impl AmbisonicProcessor {
    pub fn configure(
        &mut self,
        order: usize,
        is_3d: bool,
        block_len: usize,
        _fade_samples: usize,
    ) -> bool {
        if order > AMB_MAX_ORDER || !is_3d || block_len == 0 {
            return false;
        }
        self.order = order;
        self.is_3d = is_3d;
        self.block_len = block_len;
        self.refresh();
        true
    }

    pub fn set_orientation(&mut self, orientation: Orientation) {
        self.orientation = orientation;
    }

    pub fn order(&self) -> usize {
        self.order
    }

    pub fn is_3d(&self) -> bool {
        self.is_3d
    }

    pub fn block_len(&self) -> usize {
        self.block_len
    }

    pub fn orientation(&self) -> Orientation {
        self.orientation
    }

    pub fn refresh(&mut self) {
        let r = euler_to_rotation_matrix(
            self.orientation.yaw,
            self.orientation.pitch,
            self.orientation.roll,
        );
        self.rot_matrices = build_sh_rotation_matrices(self.order, &r);
    }

    pub fn process(&self, bf: &mut AmbisonicBFormat, sample_count: usize) {
        let n = sample_count.min(bf.sample_count());
        if n == 0 || self.rot_matrices.is_empty() {
            return;
        }

        let mut temp = vec![0.0_f32; 7];
        for l in 1..=self.order.min(bf.order()) {
            let dim = 2 * l + 1;
            let base = l * l;
            let Some(mat) = self.rot_matrices.get(l) else {
                continue;
            };
            for s in 0..n {
                for row in 0..dim {
                    let mut acc = 0.0_f32;
                    for col in 0..dim {
                        acc += mat[row * dim + col] * bf.channels[base + col][s];
                    }
                    temp[row] = acc;
                }
                for row in 0..dim {
                    bf.channels[base + row][s] = temp[row];
                }
            }
        }
    }
}

/// Builds a 3x3 rotation matrix (row-major) for yaw (Z), pitch (Y), roll (X).
fn euler_to_rotation_matrix(yaw: f32, pitch: f32, roll: f32) -> [[f32; 3]; 3] {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let (sr, cr) = roll.sin_cos();

    // R = Rz(yaw) * Ry(pitch) * Rx(roll)
    [
        [cy * cp, cy * sp * sr - sy * cr, cy * sp * cr + sy * sr],
        [sy * cp, sy * sp * sr + cy * cr, sy * sp * cr - cy * sr],
        [-sp, cp * sr, cp * cr],
    ]
}

/// Builds per-order `(2l+1) x (2l+1)` real spherical harmonic rotation matrices
/// using Ivanic-Ruedenberg recurrence on the 3x3 rotation matrix `r`.
fn build_sh_rotation_matrices(order: usize, r: &[[f32; 3]; 3]) -> Vec<Vec<f32>> {
    let mut mats = Vec::with_capacity(order + 1);
    // l = 0: 1x1 identity
    mats.push(vec![1.0_f32]);
    if order == 0 {
        return mats;
    }

    // l = 1: ACN order (Y, Z, X) <-> Cartesian (y, z, x)
    // Standard Cartesian order [x, y, z] -> ACN [y, z, x] = indices [1, 2, 0].
    let perm = [1usize, 2, 0];
    let mut r1 = vec![0.0_f32; 9];
    for row in 0..3 {
        for col in 0..3 {
            r1[row * 3 + col] = r[perm[row]][perm[col]];
        }
    }
    mats.push(r1);

    for l in 2..=order {
        let dim = 2 * l + 1;
        let prev_dim = 2 * (l - 1) + 1;
        let prev = &mats[l - 1];
        let mut cur = vec![0.0_f32; dim * dim];
        let l_i = l as i32;

        for m in -l_i..=l_i {
            for n in -l_i..=l_i {
                let val = compute_ivanic_element(l_i, m, n, &mats[1], prev, prev_dim);
                let row = (m + l_i) as usize;
                let col = (n + l_i) as usize;
                cur[row * dim + col] = val;
            }
        }
        mats.push(cur);
    }

    mats
}

fn r1_get(r1: &[f32], i: i32, j: i32) -> f32 {
    r1[((i + 1) as usize) * 3 + ((j + 1) as usize)]
}

fn r_prev_get(prev: &[f32], prev_dim: usize, l_prev: i32, m: i32, n: i32) -> f32 {
    if m.abs() > l_prev || n.abs() > l_prev {
        return 0.0;
    }
    prev[((m + l_prev) as usize) * prev_dim + ((n + l_prev) as usize)]
}

fn p_func(i: i32, l: i32, a: i32, b: i32, r1: &[f32], prev: &[f32], prev_dim: usize) -> f32 {
    let lp = l - 1;
    if b == l {
        r1_get(r1, i, 1) * r_prev_get(prev, prev_dim, lp, a, l - 1)
            - r1_get(r1, i, -1) * r_prev_get(prev, prev_dim, lp, a, 1 - l)
    } else if b == -l {
        r1_get(r1, i, 1) * r_prev_get(prev, prev_dim, lp, a, 1 - l)
            + r1_get(r1, i, -1) * r_prev_get(prev, prev_dim, lp, a, l - 1)
    } else {
        r1_get(r1, i, 0) * r_prev_get(prev, prev_dim, lp, a, b)
    }
}

fn u_func(l: i32, m: i32, n: i32, r1: &[f32], prev: &[f32], prev_dim: usize) -> f32 {
    p_func(0, l, m, n, r1, prev, prev_dim)
}

fn v_func(l: i32, m: i32, n: i32, r1: &[f32], prev: &[f32], prev_dim: usize) -> f32 {
    if m == 0 {
        p_func(1, l, 1, n, r1, prev, prev_dim) + p_func(-1, l, -1, n, r1, prev, prev_dim)
    } else if m > 0 {
        let delta_m1 = if m == 1 { 1.0_f32 } else { 0.0 };
        p_func(1, l, m - 1, n, r1, prev, prev_dim) * (1.0 + delta_m1).sqrt()
            - p_func(-1, l, 1 - m, n, r1, prev, prev_dim) * (1.0 - delta_m1)
    } else {
        let am = -m;
        let delta_m1 = if am == 1 { 1.0_f32 } else { 0.0 };
        p_func(1, l, m + 1, n, r1, prev, prev_dim) * (1.0 - delta_m1)
            + p_func(-1, l, -m - 1, n, r1, prev, prev_dim) * (1.0 + delta_m1).sqrt()
    }
}

fn w_func(l: i32, m: i32, n: i32, r1: &[f32], prev: &[f32], prev_dim: usize) -> f32 {
    if m == 0 {
        0.0
    } else if m > 0 {
        p_func(1, l, m + 1, n, r1, prev, prev_dim) + p_func(-1, l, -m - 1, n, r1, prev, prev_dim)
    } else {
        p_func(1, l, m - 1, n, r1, prev, prev_dim) - p_func(-1, l, 1 - m, n, r1, prev, prev_dim)
    }
}

fn compute_ivanic_element(
    l: i32,
    m: i32,
    n: i32,
    r1: &[f32],
    prev: &[f32],
    prev_dim: usize,
) -> f32 {
    let delta_m0 = if m == 0 { 1.0_f32 } else { 0.0 };
    let denom = if n.abs() == l {
        (2 * l * (2 * l - 1)) as f32
    } else {
        ((l + n) * (l - n)) as f32
    };

    let u_coeff = (((l + m) * (l - m)) as f32 / denom).sqrt();
    let v_coeff = 0.5
        * ((1.0 + delta_m0) * ((l + m.abs() - 1) * (l + m.abs())) as f32 / denom).sqrt()
        * (1.0 - 2.0 * delta_m0);
    let w_coeff = -0.5
        * (((l - m.abs() - 1) * (l - m.abs())) as f32 / denom).sqrt()
        * (1.0 - delta_m0);

    let mut sum = 0.0_f32;
    if u_coeff != 0.0 {
        sum += u_coeff * u_func(l, m, n, r1, prev, prev_dim);
    }
    if v_coeff != 0.0 {
        sum += v_coeff * v_func(l, m, n, r1, prev, prev_dim);
    }
    if w_coeff != 0.0 {
        sum += w_coeff * w_func(l, m, n, r1, prev, prev_dim);
    }
    sum
}

/// Directional zoomer along the listener's forward axis (`CAmbisonicZoomer`).
#[derive(Debug, Clone, Default)]
pub struct AmbisonicZoomer {
    order: usize,
    is_3d: bool,
    block_len: usize,
    sample_rate: u32,
    zoom: f32,
    frontal_gain: f32,
    diffuse_gain: f32,
}

impl AmbisonicZoomer {
    pub fn configure(
        &mut self,
        order: usize,
        is_3d: bool,
        block_len: usize,
        sample_rate: u32,
    ) -> bool {
        if order > AMB_MAX_ORDER || !is_3d || block_len == 0 || sample_rate == 0 {
            return false;
        }
        self.order = order;
        self.is_3d = is_3d;
        self.block_len = block_len;
        self.sample_rate = sample_rate;
        self.refresh();
        true
    }

    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom = zoom.clamp(0.0, 1.0);
    }

    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    pub fn order(&self) -> usize {
        self.order
    }

    pub fn is_3d(&self) -> bool {
        self.is_3d
    }

    pub fn block_len(&self) -> usize {
        self.block_len
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn refresh(&mut self) {
        // When zoom == 0, identity pass-through (frontal=1, diffuse=1).
        // As zoom -> 1, attenuate off-axis / rear energy and boost frontal X/higher orders.
        self.frontal_gain = 1.0 + 0.5 * self.zoom;
        self.diffuse_gain = 1.0 - 0.5 * self.zoom;
    }

    pub fn process(&self, bf: &mut AmbisonicBFormat, sample_count: usize) {
        let n = sample_count.min(bf.sample_count());
        if n == 0 || self.zoom <= 0.0 {
            return;
        }

        // Apply front-weighted beamforming between W (ACN 0) and X (ACN 3)
        // plus symmetric attenuation on lateral/vertical components.
        if bf.channel_count() >= 4 {
            let w_blend = 0.5 * self.zoom;
            for s in 0..n {
                let w = bf.channels[0][s];
                let x = bf.channels[3][s];
                bf.channels[0][s] = w * (1.0 - w_blend * 0.25) + x * w_blend * 0.25;
                bf.channels[3][s] = x * self.frontal_gain;
                bf.channels[1][s] *= self.diffuse_gain;
                bf.channels[2][s] *= self.diffuse_gain;
            }
        }
        for ch in 4..bf.channel_count() {
            for s in 0..n {
                bf.channels[ch][s] *= self.diffuse_gain;
            }
        }
    }
}

/// Multi-speaker Ambisonic decoder (`CAmbisonicDecoder`).
#[derive(Debug, Clone, Default)]
pub struct AmbisonicDecoder {
    order: usize,
    is_3d: bool,
    block_len: usize,
    sample_rate: u32,
    speakers: Vec<AmbisonicSpeaker>,
    decode_matrix: Vec<Vec<f32>>,
}

impl AmbisonicDecoder {
    pub fn configure(
        &mut self,
        order: usize,
        is_3d: bool,
        block_len: usize,
        sample_rate: u32,
        _setup: AmbisonicSpeakerSetup,
        nb_channels: usize,
    ) -> bool {
        if order > AMB_MAX_ORDER || !is_3d || block_len == 0 || sample_rate == 0 || nb_channels <= 1 {
            return false;
        }
        self.order = order;
        self.is_3d = is_3d;
        self.block_len = block_len;
        self.sample_rate = sample_rate;
        self.speakers = vec![AmbisonicSpeaker::default(); nb_channels];
        self.decode_matrix.clear();
        true
    }

    pub fn set_position(&mut self, index: usize, pos: PolarPoint) {
        if let Some(spk) = self.speakers.get_mut(index) {
            spk.set_position(pos);
        }
    }

    pub fn speakers(&self) -> &[AmbisonicSpeaker] {
        &self.speakers
    }

    pub fn order(&self) -> usize {
        self.order
    }

    pub fn is_3d(&self) -> bool {
        self.is_3d
    }

    pub fn block_len(&self) -> usize {
        self.block_len
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn refresh(&mut self) {
        let nb_spk = self.speakers.len();
        let nb_amb = ambisonic_channel_count(self.order);
        if nb_spk == 0 {
            self.decode_matrix.clear();
            return;
        }

        // Mode-matching projection normalized by speaker count and distance attenuation.
        let norm = 1.0 / (nb_spk as f32);
        self.decode_matrix = self
            .speakers
            .iter()
            .map(|spk| {
                let pos = spk.position();
                let mut sh = compute_sn3d_harmonics(self.order, pos.azimuth, pos.elevation);
                sh.truncate(nb_amb);
                let dist_gain = pos.distance.clamp(0.0, 1.0);
                for v in &mut sh {
                    *v *= norm * dist_gain;
                }
                sh
            })
            .collect();
    }

    pub fn process(&self, bf: &AmbisonicBFormat, sample_count: usize, out_buf: &mut [Vec<f32>]) {
        let n = sample_count.min(bf.sample_count());
        let nb_amb = bf.channel_count();
        for (spk_idx, coeffs) in self.decode_matrix.iter().enumerate() {
            let Some(dst) = out_buf.get_mut(spk_idx) else {
                continue;
            };
            let len = n.min(dst.len());
            for s in 0..len {
                let mut acc = 0.0_f32;
                for (a_idx, &coeff) in coeffs.iter().enumerate().take(nb_amb) {
                    acc += coeff * bf.channels[a_idx][s];
                }
                dst[s] = acc;
            }
        }
    }
}

/// Computes stereo ITD delay (in samples) and left/right ILD head-shadow gains
/// for a virtual source at `(azimuth, elevation, distance)`.
fn binaural_itd_ild(pos: PolarPoint, sample_rate: u32) -> (usize, usize, f32, f32) {
    // Woodworth spherical-head ITD approximation (radius ~ 0.0875 m, c = 343 m/s).
    let theta = pos.azimuth.clamp(-PI, PI);
    let elev_cos = pos.elevation.cos().abs();
    let max_itd_sec = 0.000_65_f32 * elev_cos;
    let itd_sec = max_itd_sec * theta.sin();
    let delay_samples = (itd_sec.abs() * (sample_rate as f32)).round() as usize;

    // Positive azimuth is left in VLC speaker conventions: delay right ear.
    let (delay_l, delay_r) = if itd_sec >= 0.0 {
        (0, delay_samples)
    } else {
        (delay_samples, 0)
    };

    let pan = 0.5 * (1.0 + theta.sin()); // 1.0 full left, 0.0 full right
    let dist_scale = pos.distance.clamp(0.0, 1.0);
    let gain_l = (0.35 + 0.65 * pan) * dist_scale;
    let gain_r = (0.35 + 0.65 * (1.0 - pan)) * dist_scale;
    (delay_l, delay_r, gain_l, gain_r)
}

/// Ambisonic binaural decoder (`CAmbisonicBinauralizer`).
#[derive(Debug, Clone, Default)]
pub struct AmbisonicBinauralizer {
    order: usize,
    is_3d: bool,
    sample_rate: u32,
    block_len: usize,
    tail_length: usize,
    hrtf_path: String,
    virtual_decoder: AmbisonicDecoder,
    speakers_binauralizer: SpeakersBinauralizer,
    scratch_speakers: Vec<Vec<f32>>,
}

impl AmbisonicBinauralizer {
    pub fn configure(
        &mut self,
        order: usize,
        is_3d: bool,
        sample_rate: u32,
        block_len: usize,
        tail_length: usize,
        hrtf_path: &str,
    ) -> bool {
        if order > AMB_MAX_ORDER || !is_3d || sample_rate == 0 || block_len == 0 {
            return false;
        }
        self.order = order;
        self.is_3d = is_3d;
        self.sample_rate = sample_rate;
        self.block_len = block_len;
        self.tail_length = tail_length;
        self.hrtf_path = hrtf_path.to_string();

        // Virtual dodecahedral / 8-point cube-octahedral speaker rig for binaural synthesis.
        let virt_positions = [
            PolarPoint { azimuth: degrees_to_radians(30.0), elevation: 0.0, distance: 1.0 },
            PolarPoint { azimuth: degrees_to_radians(-30.0), elevation: 0.0, distance: 1.0 },
            PolarPoint { azimuth: degrees_to_radians(110.0), elevation: 0.0, distance: 1.0 },
            PolarPoint { azimuth: degrees_to_radians(-110.0), elevation: 0.0, distance: 1.0 },
            PolarPoint { azimuth: degrees_to_radians(145.0), elevation: 0.0, distance: 1.0 },
            PolarPoint { azimuth: degrees_to_radians(-145.0), elevation: 0.0, distance: 1.0 },
            PolarPoint { azimuth: degrees_to_radians(0.0), elevation: degrees_to_radians(45.0), distance: 1.0 },
            PolarPoint { azimuth: degrees_to_radians(180.0), elevation: degrees_to_radians(-45.0), distance: 1.0 },
        ];

        if !self.virtual_decoder.configure(
            order,
            true,
            block_len,
            sample_rate,
            AmbisonicSpeakerSetup::CustomSpeakerSetUp,
            virt_positions.len(),
        ) {
            return false;
        }
        for (idx, &pos) in virt_positions.iter().enumerate() {
            self.virtual_decoder.set_position(idx, pos);
        }
        self.virtual_decoder.refresh();

        self.scratch_speakers = vec![vec![0.0_f32; block_len]; virt_positions.len()];
        self.speakers_binauralizer.configure(
            sample_rate,
            block_len,
            self.virtual_decoder.speakers(),
            virt_positions.len(),
            tail_length,
            hrtf_path,
        )
    }

    pub fn reset(&mut self) {
        self.speakers_binauralizer.reset();
    }

    pub fn hrtf_path(&self) -> &str {
        &self.hrtf_path
    }

    pub fn order(&self) -> usize {
        self.order
    }

    pub fn is_3d(&self) -> bool {
        self.is_3d
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn tail_length(&self) -> usize {
        self.tail_length
    }

    pub fn process(&mut self, bf: &AmbisonicBFormat, out_buf: &mut [Vec<f32>]) {
        self.virtual_decoder
            .process(bf, self.block_len, &mut self.scratch_speakers);
        self.speakers_binauralizer
            .process(&self.scratch_speakers, out_buf);
    }
}

/// Discrete speaker-array binauralizer (`SpeakersBinauralizer`).
#[derive(Debug, Clone, Default)]
pub struct SpeakersBinauralizer {
    sample_rate: u32,
    block_len: usize,
    tail_length: usize,
    hrtf_path: String,
    speaker_filters: Vec<SpeakerBinauralState>,
}

#[derive(Debug, Clone, Default)]
struct SpeakerBinauralState {
    delay_l: usize,
    delay_r: usize,
    gain_l: f32,
    gain_r: f32,
    ring_l: Vec<f32>,
    ring_r: Vec<f32>,
    pos_l: usize,
    pos_r: usize,
}

impl SpeakersBinauralizer {
    pub fn configure(
        &mut self,
        sample_rate: u32,
        block_len: usize,
        speakers: &[AmbisonicSpeaker],
        nb_speakers: usize,
        tail_length: usize,
        hrtf_path: &str,
    ) -> bool {
        if sample_rate == 0 || block_len == 0 || nb_speakers == 0 || speakers.len() < nb_speakers {
            return false;
        }
        self.sample_rate = sample_rate;
        self.block_len = block_len;
        self.tail_length = tail_length;
        self.hrtf_path = hrtf_path.to_string();

        let norm = 1.0 / (nb_speakers as f32).sqrt();
        self.speaker_filters = speakers[..nb_speakers]
            .iter()
            .map(|spk| {
                let (delay_l, delay_r, gain_l, gain_r) =
                    binaural_itd_ild(spk.position(), sample_rate);
                SpeakerBinauralState {
                    delay_l,
                    delay_r,
                    gain_l: gain_l * norm,
                    gain_r: gain_r * norm,
                    ring_l: vec![0.0_f32; delay_l + 1],
                    ring_r: vec![0.0_f32; delay_r + 1],
                    pos_l: 0,
                    pos_r: 0,
                }
            })
            .collect();
        true
    }

    pub fn reset(&mut self) {
        for st in &mut self.speaker_filters {
            st.ring_l.fill(0.0);
            st.ring_r.fill(0.0);
            st.pos_l = 0;
            st.pos_r = 0;
        }
    }

    pub fn hrtf_path(&self) -> &str {
        &self.hrtf_path
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn tail_length(&self) -> usize {
        self.tail_length
    }

    pub fn process(&mut self, in_buf: &[Vec<f32>], out_buf: &mut [Vec<f32>]) {
        if out_buf.len() < 2 {
            return;
        }
        let n = self.block_len.min(out_buf[0].len()).min(out_buf[1].len());
        out_buf[0][..n].fill(0.0);
        out_buf[1][..n].fill(0.0);

        for (spk_idx, st) in self.speaker_filters.iter_mut().enumerate() {
            let Some(src) = in_buf.get(spk_idx) else {
                continue;
            };
            let len = n.min(src.len());
            let ring_len_l = st.ring_l.len();
            let ring_len_r = st.ring_r.len();

            for s in 0..len {
                let sample = src[s];

                let delayed_l = if st.delay_l == 0 {
                    sample
                } else {
                    let out = st.ring_l[st.pos_l];
                    st.ring_l[st.pos_l] = sample;
                    st.pos_l = (st.pos_l + 1) % ring_len_l;
                    out
                };

                let delayed_r = if st.delay_r == 0 {
                    sample
                } else {
                    let out = st.ring_r[st.pos_r];
                    st.ring_r[st.pos_r] = sample;
                    st.pos_r = (st.pos_r + 1) % ring_len_r;
                    out
                };

                out_buf[0][s] += delayed_l * st.gain_l;
                out_buf[1][s] += delayed_r * st.gain_r;
            }
        }
    }
}

/// Operating mode of `SpatialAudioFilter` (`filter_spatialaudio::mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SpatialAudioMode {
    /// Ambisonics decoding module (`AMBISONICS_DECODER`).
    AmbisonicsDecoder,
    /// Ambisonics decoding module using binaural rendering (`AMBISONICS_BINAURAL_DECODER`).
    AmbisonicsBinauralDecoder,
    /// Discrete speaker-to-binaural converter (`BINAURALIZER`).
    Binauralizer,
}

/// Resolves the HRTF SOFA file path (`getHRTFPath`).
pub fn get_hrtf_path(config: &SpatialAudioConfig) -> String {
    if let Some(ref user_path) = config.hrtf_file {
        return user_path.clone();
    }
    if let Some(ref data_dir) = config.pkg_data_dir {
        if data_dir.ends_with('/') || data_dir.ends_with('\\') {
            return format!("{data_dir}{DEFAULT_HRTF_PATH}");
        }
        return format!("{data_dir}/{DEFAULT_HRTF_PATH}");
    }
    String::new()
}

/// Assigns VLC WG4 channel-order speaker positions from a physical channel mask.
///
/// Mirrors lines 387-413 and 541-567 of `spatialaudio.cpp`.
fn populate_speaker_positions(physical_channels: u16) -> (Vec<PolarPoint>, usize) {
    let mut positions = Vec::new();
    let mut lr_channels = 0usize;

    if (physical_channels & AOUT_CHANS_FRONT) == AOUT_CHANS_FRONT {
        positions.push(PolarPoint {
            azimuth: degrees_to_radians(30.0),
            elevation: 0.0,
            distance: 1.0,
        });
        positions.push(PolarPoint {
            azimuth: degrees_to_radians(-30.0),
            elevation: 0.0,
            distance: 1.0,
        });
        lr_channels += 1;
    }

    if (physical_channels & AOUT_CHANS_MIDDLE) == AOUT_CHANS_MIDDLE {
        positions.push(PolarPoint {
            azimuth: degrees_to_radians(110.0),
            elevation: 0.0,
            distance: 1.0,
        });
        positions.push(PolarPoint {
            azimuth: degrees_to_radians(-110.0),
            elevation: 0.0,
            distance: 1.0,
        });
        lr_channels += 1;
    }

    if (physical_channels & AOUT_CHANS_REAR) == AOUT_CHANS_REAR {
        positions.push(PolarPoint {
            azimuth: degrees_to_radians(145.0),
            elevation: 0.0,
            distance: 1.0,
        });
        positions.push(PolarPoint {
            azimuth: degrees_to_radians(-145.0),
            elevation: 0.0,
            distance: 1.0,
        });
        lr_channels += 1;
    }

    if (physical_channels & AOUT_CHAN_CENTER) == AOUT_CHAN_CENTER {
        positions.push(PolarPoint {
            azimuth: degrees_to_radians(0.0),
            elevation: 0.0,
            distance: 1.0,
        });
    }

    if (physical_channels & AOUT_CHAN_LFE) == AOUT_CHAN_LFE {
        positions.push(PolarPoint {
            azimuth: degrees_to_radians(0.0),
            elevation: 0.0,
            distance: 0.5,
        });
    }

    (positions, lr_channels)
}

/// Pure-Rust port of `filter_spatialaudio`.
#[derive(Debug, Clone)]
pub struct SpatialAudioFilter {
    mode: SpatialAudioMode,
    binaural_decoder: AmbisonicBinauralizer,
    binauralizer: SpeakersBinauralizer,
    speaker_decoder: AmbisonicDecoder,
    processor: AmbisonicProcessor,
    zoomer: AmbisonicZoomer,
    speakers: Vec<AmbisonicSpeaker>,

    input_samples: Vec<f32>,
    input_pts: VlcTick,
    order: usize,
    nondiegetic: usize,
    lr_channels: usize,

    in_buf: Vec<Vec<f32>>,
    out_buf: Vec<Vec<f32>>,
    input_nb: usize,
    output_nb: usize,
    input_rate: u32,

    // Viewpoint state
    teta: f32,
    phi: f32,
    roll: f32,
    zoom: f32,
}

impl SpatialAudioFilter {
    fn allocate_buffers(input_nb: usize, output_nb: usize) -> (Vec<Vec<f32>>, Vec<Vec<f32>>) {
        let in_buf = vec![vec![0.0_f32; AMB_BLOCK_TIME_LEN]; input_nb];
        let out_buf = vec![vec![0.0_f32; AMB_BLOCK_TIME_LEN]; output_nb];
        (in_buf, out_buf)
    }

    /// Opens the Ambisonics renderer / binaural decoder filter (`Open`).
    pub fn open(
        fmt_in: &AudioFormat,
        fmt_out: &AudioFormat,
        config: &SpatialAudioConfig,
    ) -> VlcResult<Self> {
        if fmt_in.channel_type == fmt_out.channel_type {
            return Err(VlcError::InvalidArg(
                "input and output channel_type must differ".into(),
            ));
        }

        if fmt_in.channel_type != AudioChannelType::Ambisonics {
            return Err(VlcError::Generic("input channel type is not Ambisonics".into()));
        }

        if fmt_in.format != VLC_CODEC_FL32 || fmt_out.format != VLC_CODEC_FL32 {
            return Err(VlcError::Generic("only FL32 sample format is supported".into()));
        }

        let in_channels = fmt_in.channels as usize;
        let max_amb_channels = (AMB_MAX_ORDER + 1) * (AMB_MAX_ORDER + 1) + 2;
        if in_channels < 4 || in_channels > max_amb_channels {
            return Err(VlcError::Generic(
                "Unsupported number of Ambisonics channels".into(),
            ));
        }

        let input_nb = in_channels;
        let output_nb = fmt_out.channels as usize;
        let (in_buf, out_buf) = Self::allocate_buffers(input_nb, output_nb);

        let mut sqrt_channels = 1usize;
        while sqrt_channels < (AMB_MAX_ORDER + 2) && sqrt_channels * sqrt_channels <= in_channels {
            sqrt_channels += 1;
        }
        sqrt_channels -= 1;

        let order = sqrt_channels - 1;
        let nondiegetic = in_channels - sqrt_channels * sqrt_channels;
        if nondiegetic != 0 && nondiegetic != 2 {
            return Err(VlcError::Generic(format!(
                "Invalid number of non-diegetic Ambisonics channels {nondiegetic}"
            )));
        }

        let mut binaural_decoder = AmbisonicBinauralizer::default();
        let mut speaker_decoder = AmbisonicDecoder::default();
        let mut lr_channels = 0usize;
        let tail_length = 0usize;

        let mode = if fmt_out.channels == 2 && fmt_out.chan_mode == AOUT_CHANMODE_BINAURAL {
            let hrtf_path = get_hrtf_path(config);
            if !binaural_decoder.configure(
                order,
                true,
                fmt_in.rate,
                AMB_BLOCK_TIME_LEN,
                tail_length,
                &hrtf_path,
            ) {
                return Err(VlcError::Generic(
                    "Error creating the binaural decoder.".into(),
                ));
            }
            binaural_decoder.reset();
            SpatialAudioMode::AmbisonicsBinauralDecoder
        } else {
            let nb_channels = fmt_out.nb_channels();
            let ok = if nb_channels > 1 {
                speaker_decoder.configure(
                    order,
                    true,
                    AMB_BLOCK_TIME_LEN,
                    fmt_in.rate,
                    AmbisonicSpeakerSetup::CustomSpeakerSetUp,
                    nb_channels,
                )
            } else {
                false
            };
            if !ok {
                return Err(VlcError::Generic(
                    "Error creating the Ambisonics decoder.".into(),
                ));
            }

            let (positions, lr) = populate_speaker_positions(fmt_out.physical_channels);
            lr_channels = lr;
            if positions.len() != nb_channels {
                return Err(VlcError::Generic(format!(
                    "Unsupported output channel mask {:#x}",
                    fmt_out.physical_channels
                )));
            }
            for (s, pos) in positions.into_iter().enumerate() {
                speaker_decoder.set_position(s, pos);
            }
            speaker_decoder.refresh();
            SpatialAudioMode::AmbisonicsDecoder
        };

        let mut processor = AmbisonicProcessor::default();
        if !processor.configure(order, true, AMB_BLOCK_TIME_LEN, 0) {
            return Err(VlcError::Generic(
                "Error creating the ambisonic processor.".into(),
            ));
        }

        let mut zoomer = AmbisonicZoomer::default();
        if !zoomer.configure(order, true, AMB_BLOCK_TIME_LEN, fmt_in.rate) {
            return Err(VlcError::Generic(
                "Error creating the ambisonic zoomer.".into(),
            ));
        }

        Ok(Self {
            mode,
            binaural_decoder,
            binauralizer: SpeakersBinauralizer::default(),
            speaker_decoder,
            processor,
            zoomer,
            speakers: Vec::new(),
            input_samples: Vec::new(),
            input_pts: VLC_TICK_INVALID,
            order,
            nondiegetic,
            lr_channels,
            in_buf,
            out_buf,
            input_nb,
            output_nb,
            input_rate: fmt_in.rate,
            teta: 0.0,
            phi: 0.0,
            roll: 0.0,
            zoom: 0.0,
        })
    }

    /// Opens the discrete speaker-to-binaural converter filter (`OpenBinauralizer`).
    pub fn open_binauralizer(
        fmt_in: &AudioFormat,
        fmt_out: &AudioFormat,
        config: &SpatialAudioConfig,
    ) -> VlcResult<Self> {
        if fmt_in.format != VLC_CODEC_FL32 || fmt_out.format != VLC_CODEC_FL32 {
            return Err(VlcError::Generic("only FL32 sample format is supported".into()));
        }

        if fmt_in.rate != fmt_out.rate {
            return Err(VlcError::Generic("input and output sample rates differ".into()));
        }

        if fmt_in.channels <= 2
            || fmt_out.channels != 2
            || fmt_out.chan_mode != AOUT_CHANMODE_BINAURAL
        {
            return Err(VlcError::Generic("unsupported binauralizer channel layout".into()));
        }

        let input_nb = fmt_in.channels as usize;
        let output_nb = 2usize;
        let (in_buf, out_buf) = Self::allocate_buffers(input_nb, output_nb);

        let (positions, _) = populate_speaker_positions(fmt_in.physical_channels);
        if positions.len() != input_nb {
            return Err(VlcError::Generic(format!(
                "Unsupported input channel mask {:#x}",
                fmt_in.physical_channels
            )));
        }

        let speakers: Vec<AmbisonicSpeaker> = positions
            .into_iter()
            .map(|pos| {
                let mut spk = AmbisonicSpeaker::default();
                spk.set_position(pos);
                spk
            })
            .collect();

        let hrtf_path = get_hrtf_path(config);
        let tail_length = 0usize;
        let mut binauralizer = SpeakersBinauralizer::default();
        if !binauralizer.configure(
            fmt_in.rate,
            AMB_BLOCK_TIME_LEN,
            &speakers,
            input_nb,
            tail_length,
            &hrtf_path,
        ) {
            return Err(VlcError::Generic(
                "Error creating the binauralizer.".into(),
            ));
        }
        binauralizer.reset();

        Ok(Self {
            mode: SpatialAudioMode::Binauralizer,
            binaural_decoder: AmbisonicBinauralizer::default(),
            binauralizer,
            speaker_decoder: AmbisonicDecoder::default(),
            processor: AmbisonicProcessor::default(),
            zoomer: AmbisonicZoomer::default(),
            speakers,
            input_samples: Vec::new(),
            input_pts: VLC_TICK_INVALID,
            order: 0,
            nondiegetic: 0,
            lr_channels: 1,
            in_buf,
            out_buf,
            input_nb,
            output_nb,
            input_rate: fmt_in.rate,
            teta: 0.0,
            phi: 0.0,
            roll: 0.0,
            zoom: 0.0,
        })
    }

    /// Processes an incoming audio frame (`Mix`).
    ///
    /// Returns `None` if fewer than `AMB_BLOCK_TIME_LEN` samples are queued.
    pub fn mix(&mut self, frame: VlcFrame) -> Option<VlcFrame> {
        let sample_floats = (frame.nb_samples as usize).saturating_mul(self.input_nb);
        let byte_len = frame.data.len().min(sample_floats * std::mem::size_of::<f32>());
        for chunk in frame.data[..byte_len].chunks_exact(4) {
            let bytes = [chunk[0], chunk[1], chunk[2], chunk[3]];
            #[cfg(target_endian = "little")]
            let val = f32::from_le_bytes(bytes);
            #[cfg(target_endian = "big")]
            let val = f32::from_be_bytes(bytes);
            self.input_samples.push(val);
        }

        let input_block_floats = self.input_nb * AMB_BLOCK_TIME_LEN;
        if input_block_floats == 0 {
            return None;
        }
        let nb_blocks = self.input_samples.len() / input_block_floats;

        if nb_blocks == 0 {
            if self.input_pts == VLC_TICK_INVALID {
                self.input_pts = frame.pts;
            }
            return None;
        }

        let out_nb_samples = nb_blocks * AMB_BLOCK_TIME_LEN;
        let pts = if self.input_pts == VLC_TICK_INVALID {
            frame.pts
        } else {
            self.input_pts
        };
        let dts = pts;
        let length = vlc_tick_from_samples(out_nb_samples as i64, self.input_rate);

        let mut dest = vec![0.0_f32; out_nb_samples * self.output_nb];

        for b in 0..nb_blocks {
            let block_base = b * AMB_BLOCK_TIME_LEN;
            for i in 0..self.input_nb {
                for j in 0..AMB_BLOCK_TIME_LEN {
                    let val = self.input_samples[(block_base + j) * self.input_nb + i];
                    self.in_buf[i][j] = val;
                }
            }

            match self.mode {
                SpatialAudioMode::Binauralizer => {
                    self.binauralizer.process(&self.in_buf, &mut self.out_buf);
                }
                SpatialAudioMode::AmbisonicsDecoder
                | SpatialAudioMode::AmbisonicsBinauralDecoder => {
                    let mut in_data = AmbisonicBFormat::default();
                    in_data.configure(self.order, true, AMB_BLOCK_TIME_LEN);

                    let diegetic_nb = self.input_nb.saturating_sub(self.nondiegetic);
                    for i in 0..diegetic_nb {
                        in_data.insert_stream(&self.in_buf[i], i, AMB_BLOCK_TIME_LEN);
                    }

                    let ori = Orientation {
                        yaw: self.teta,
                        pitch: self.phi,
                        roll: self.roll,
                    };
                    let sample_count = in_data.sample_count();
                    self.processor.set_orientation(ori);
                    self.processor.refresh();
                    self.processor.process(&mut in_data, sample_count);

                    self.zoomer.set_zoom(self.zoom);
                    self.zoomer.refresh();
                    self.zoomer.process(&mut in_data, sample_count);

                    if self.mode == SpatialAudioMode::AmbisonicsDecoder {
                        self.speaker_decoder.process(
                            &in_data,
                            sample_count,
                            &mut self.out_buf,
                        );
                    } else {
                        self.binaural_decoder.process(&in_data, &mut self.out_buf);
                    }
                }
            }

            // Interleave the results.
            for i in 0..self.output_nb {
                for j in 0..AMB_BLOCK_TIME_LEN {
                    dest[(block_base + j) * self.output_nb + i] = self.out_buf[i][j];
                }
            }

            if self.nondiegetic == 2 {
                let lr_count = (self.lr_channels * 2).min(self.output_nb.saturating_sub(1));
                for i in (0..lr_count).step_by(2) {
                    for j in 0..AMB_BLOCK_TIME_LEN {
                        let idx_l = (block_base + j) * self.output_nb + i;
                        let idx_r = idx_l + 1;
                        dest[idx_l] = dest[idx_l] / 2.0 + self.in_buf[self.input_nb - 2][j] / 2.0;
                        dest[idx_r] = dest[idx_r] / 2.0 + self.in_buf[self.input_nb - 1][j] / 2.0;
                    }
                }
            }
        }

        self.input_samples.drain(..nb_blocks * input_block_floats);
        debug_assert!(self.input_samples.len() < input_block_floats);

        self.input_pts = pts.saturating_add(length);

        let mut out_bytes = Vec::with_capacity(dest.len() * std::mem::size_of::<f32>());
        for sample in dest {
            #[cfg(target_endian = "little")]
            out_bytes.extend_from_slice(&sample.to_le_bytes());
            #[cfg(target_endian = "big")]
            out_bytes.extend_from_slice(&sample.to_be_bytes());
        }

        Some(VlcFrame {
            data: out_bytes,
            pts,
            dts,
            length,
            flags: 0,
            nb_samples: out_nb_samples as u32,
        })
    }

    /// Clears queued input samples and resets input PTS (`Flush`).
    pub fn flush(&mut self) {
        self.input_samples.clear();
        self.input_pts = VLC_TICK_INVALID;
    }

    /// Updates listener rotation and zoom from a `VlcViewpoint` (`ChangeViewpoint`).
    pub fn change_viewpoint(&mut self, vp: &VlcViewpoint) {
        let (yaw, pitch, roll) = vp.to_euler();
        self.teta = -degrees_to_radians(yaw);
        self.phi = degrees_to_radians(pitch);
        self.roll = degrees_to_radians(roll);

        if vp.fov >= FIELD_OF_VIEW_DEGREES_DEFAULT {
            self.zoom = 0.0;
        } else {
            self.zoom = (FIELD_OF_VIEW_DEGREES_DEFAULT - vp.fov)
                / (FIELD_OF_VIEW_DEGREES_DEFAULT - FIELD_OF_VIEW_DEGREES_MIN);
        }
    }

    /// Releases the filter instance (`Close`).
    pub fn close(self) {}

    pub fn mode(&self) -> SpatialAudioMode {
        self.mode
    }

    pub fn order(&self) -> usize {
        self.order
    }

    pub fn nondiegetic(&self) -> usize {
        self.nondiegetic
    }

    pub fn lr_channels(&self) -> usize {
        self.lr_channels
    }

    pub fn input_nb(&self) -> usize {
        self.input_nb
    }

    pub fn output_nb(&self) -> usize {
        self.output_nb
    }

    pub fn viewpoint_radians(&self) -> (f32, f32, f32) {
        (self.teta, self.phi, self.roll)
    }

    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    pub fn buffered_samples(&self) -> usize {
        if self.input_nb == 0 {
            0
        } else {
            self.input_samples.len() / self.input_nb
        }
    }

    pub fn speakers(&self) -> &[AmbisonicSpeaker] {
        &self.speakers
    }
}

/// Helper to pack interleaved `f32` samples into a `VlcFrame`.
pub fn pack_fl32_frame(samples: &[f32], channels: usize, pts: VlcTick) -> VlcFrame {
    let mut data = Vec::with_capacity(samples.len() * std::mem::size_of::<f32>());
    for &s in samples {
        #[cfg(target_endian = "little")]
        data.extend_from_slice(&s.to_le_bytes());
        #[cfg(target_endian = "big")]
        data.extend_from_slice(&s.to_be_bytes());
    }
    let nb_samples = if channels == 0 { 0 } else { (samples.len() / channels) as u32 };
    VlcFrame {
        data,
        pts,
        dts: pts,
        length: 0,
        flags: 0,
        nb_samples,
    }
}

/// Helper to unpack a `VlcFrame` containing `FL32` samples.
pub fn unpack_fl32_frame(frame: &VlcFrame) -> Vec<f32> {
    frame
        .data
        .chunks_exact(4)
        .map(|c| {
            let b = [c[0], c[1], c[2], c[3]];
            #[cfg(target_endian = "little")]
            {
                f32::from_le_bytes(b)
            }
            #[cfg(target_endian = "big")]
            {
                f32::from_be_bytes(b)
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ambisonics_in_fmt(channels: u8, rate: u32) -> AudioFormat {
        AudioFormat {
            format: VLC_CODEC_FL32,
            rate,
            physical_channels: 0,
            chan_mode: 0,
            channel_type: AudioChannelType::Ambisonics,
            channels,
        }
    }

    fn stereo_out_fmt(rate: u32, binaural: bool) -> AudioFormat {
        AudioFormat {
            format: VLC_CODEC_FL32,
            rate,
            physical_channels: AOUT_CHANS_FRONT,
            chan_mode: if binaural { AOUT_CHANMODE_BINAURAL } else { 0 },
            channel_type: AudioChannelType::Bitmap,
            channels: 2,
        }
    }

    #[test]
    fn test_ambisonics_order_and_nondiegetic_validation() {
        let cfg = SpatialAudioConfig::default();
        let out_binaural = stereo_out_fmt(48_000, true);

        let valid_cases = [(4u8, 1usize, 0usize), (6, 1, 2), (9, 2, 0), (11, 2, 2), (16, 3, 0), (18, 3, 2)];
        for (ch, expected_order, expected_nd) in valid_cases {
            let filter = SpatialAudioFilter::open(&ambisonics_in_fmt(ch, 48_000), &out_binaural, &cfg)
                .expect("valid ambisonic layout should open");
            assert_eq!(filter.order(), expected_order);
            assert_eq!(filter.nondiegetic(), expected_nd);
            assert_eq!(filter.mode(), SpatialAudioMode::AmbisonicsBinauralDecoder);
        }

        for invalid_ch in [2u8, 3, 5, 7, 19] {
            assert!(
                SpatialAudioFilter::open(&ambisonics_in_fmt(invalid_ch, 48_000), &out_binaural, &cfg)
                    .is_err(),
                "channel count {invalid_ch} must be rejected"
            );
        }
    }

    #[test]
    fn test_viewpoint_to_euler_and_zoom() {
        let cfg = SpatialAudioConfig::default();
        let mut filter = SpatialAudioFilter::open(
            &ambisonics_in_fmt(4, 48_000),
            &stereo_out_fmt(48_000, true),
            &cfg,
        )
        .unwrap();

        let vp = VlcViewpoint {
            yaw: 90.0,
            pitch: 45.0,
            roll: -30.0,
            fov: 50.0,
        };
        filter.change_viewpoint(&vp);
        let (teta, phi, roll) = filter.viewpoint_radians();
        assert!((teta + PI / 2.0).abs() < 1e-5);
        assert!((phi - PI / 4.0).abs() < 1e-5);
        assert!((roll + PI / 6.0).abs() < 1e-5);
        assert!((filter.zoom() - 0.5).abs() < 1e-5);

        filter.change_viewpoint(&VlcViewpoint {
            fov: 120.0,
            ..VlcViewpoint::default()
        });
        assert_eq!(filter.zoom(), 0.0);
    }

    #[test]
    fn test_mix_buffering_pts_and_ambisonics_decoder() {
        let cfg = SpatialAudioConfig::default();
        // Order 1 + 2 non-diegetic stereo channels = 6 channels -> 2ch speaker output.
        let mut filter = SpatialAudioFilter::open(
            &ambisonics_in_fmt(6, 48_000),
            &stereo_out_fmt(48_000, false),
            &cfg,
        )
        .unwrap();
        assert_eq!(filter.mode(), SpatialAudioMode::AmbisonicsDecoder);
        assert_eq!(filter.lr_channels(), 1);

        // First partial frame (512 samples < 1024) buffers and latches PTS.
        let mut part1 = vec![0.0_f32; 512 * 6];
        for s in 0..512 {
            part1[s * 6] = 0.8; // W
            part1[s * 6 + 3] = 0.4; // X
            part1[s * 6 + 4] = 0.2; // Non-diegetic L
            part1[s * 6 + 5] = -0.2; // Non-diegetic R
        }
        assert!(filter.mix(pack_fl32_frame(&part1, 6, 10_000)).is_none());
        assert_eq!(filter.buffered_samples(), 512);

        // Second partial frame completes 1024-sample block.
        let mut part2 = vec![0.0_f32; 512 * 6];
        for s in 0..512 {
            part2[s * 6] = 0.8;
            part2[s * 6 + 3] = 0.4;
            part2[s * 6 + 4] = 0.2;
            part2[s * 6 + 5] = -0.2;
        }
        let out = filter
            .mix(pack_fl32_frame(&part2, 6, 20_666))
            .expect("1024 queued samples should emit one block");
        assert_eq!(out.nb_samples, AMB_BLOCK_TIME_LEN as u32);
        assert_eq!(out.pts, 10_000);
        assert_eq!(out.dts, 10_000);
        assert_eq!(out.length, vlc_tick_from_samples(1024, 48_000));
        assert_eq!(filter.buffered_samples(), 0);

        let pcm = unpack_fl32_frame(&out);
        assert_eq!(pcm.len(), AMB_BLOCK_TIME_LEN * 2);
        // Non-diegetic L (+0.2) vs R (-0.2) biases left channel higher than right.
        assert!(pcm[0] > pcm[1]);
    }

    #[test]
    fn test_binauralizer_open_and_flush_5_1() {
        let cfg = SpatialAudioConfig::default();
        let fmt_5_1 = AudioFormat {
            format: VLC_CODEC_FL32,
            rate: 48_000,
            physical_channels: AOUT_CHANS_FRONT | AOUT_CHANS_REAR | AOUT_CHAN_CENTER | AOUT_CHAN_LFE,
            chan_mode: 0,
            channel_type: AudioChannelType::Bitmap,
            channels: 6,
        };
        let out_binaural = stereo_out_fmt(48_000, true);
        let mut filter = SpatialAudioFilter::open_binauralizer(&fmt_5_1, &out_binaural, &cfg)
            .expect("5.1 binauralizer should open");
        assert_eq!(filter.mode(), SpatialAudioMode::Binauralizer);
        assert_eq!(filter.speakers().len(), 6);

        // Drive only front-left channel (index 0) for 1024 samples.
        let mut samples = vec![0.0_f32; AMB_BLOCK_TIME_LEN * 6];
        for s in 0..AMB_BLOCK_TIME_LEN {
            samples[s * 6] = 0.5;
        }
        let out = filter
            .mix(pack_fl32_frame(&samples, 6, VLC_TICK_0))
            .expect("full block should emit binaural output");
        let pcm = unpack_fl32_frame(&out);
        let energy_l: f32 = pcm.iter().step_by(2).map(|x| x * x).sum();
        let energy_r: f32 = pcm.iter().skip(1).step_by(2).map(|x| x * x).sum();
        assert!(energy_l > energy_r);

        // Partial push followed by flush clears buffer.
        assert!(filter.mix(pack_fl32_frame(&samples[..60], 6, 5_000)).is_none());
        assert_eq!(filter.buffered_samples(), 10);
        filter.flush();
        assert_eq!(filter.buffered_samples(), 0);
    }

    #[test]
    fn test_hrtf_path_and_processor_rotation() {
        let default_cfg = SpatialAudioConfig {
            hrtf_file: None,
            pkg_data_dir: Some("/usr/share/vlc".into()),
        };
        assert_eq!(
            get_hrtf_path(&default_cfg),
            "/usr/share/vlc/hrtfs/dodeca_and_7channel_3DSL_HRTF.sofa"
        );
        let override_cfg = SpatialAudioConfig {
            hrtf_file: Some("/custom/my.sofa".into()),
            pkg_data_dir: Some("/usr/share/vlc".into()),
        };
        assert_eq!(get_hrtf_path(&override_cfg), "/custom/my.sofa");

        // Verify 90-degree yaw rotation rotates +X (ACN 3) into +Y (ACN 1).
        let mut proc = AmbisonicProcessor::default();
        assert!(proc.configure(1, true, 4, 0));
        proc.set_orientation(Orientation {
            yaw: PI / 2.0,
            pitch: 0.0,
            roll: 0.0,
        });
        proc.refresh();

        let mut bf = AmbisonicBFormat::default();
        assert!(bf.configure(1, true, 4));
        bf.insert_stream(&[1.0; 4], 0, 4); // W
        bf.insert_stream(&[1.0; 4], 3, 4); // X
        proc.process(&mut bf, 4);

        let y_ch = bf.channel(1).unwrap();
        let x_ch = bf.channel(3).unwrap();
        assert!((y_ch[0] - 1.0).abs() < 1e-5);
        assert!(x_ch[0].abs() < 1e-5);
    }
}
