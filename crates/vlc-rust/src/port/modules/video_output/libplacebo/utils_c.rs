//! Pure-Rust port of `videolan/vlc` `modules/video_output/libplacebo/utils.c`.
//!
//! Copyright (C) 2018 Niklas Haas (upstream VLC C implementation)
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (`LGPL-2.1-or-later`).

use std::collections::HashMap;

use crate::prelude::*;

// ============================================================================
// Upstream VLC FourCC Constants
// ============================================================================

pub const VLC_CODEC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_I420_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I09L");
pub const VLC_CODEC_I420_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I09B");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_I420_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I0AB");
pub const VLC_CODEC_I420_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I0CL");
pub const VLC_CODEC_I420_12B: VlcFourcc = VlcFourcc::from_bytes(*b"I0CB");
pub const VLC_CODEC_I420_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I0FL");
pub const VLC_CODEC_I420_16B: VlcFourcc = VlcFourcc::from_bytes(*b"I0FB");

pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_I422_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I29L");
pub const VLC_CODEC_I422_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I29B");
pub const VLC_CODEC_I422_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I2AL");
pub const VLC_CODEC_I422_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I2AB");
pub const VLC_CODEC_I422_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I2CL");
pub const VLC_CODEC_I422_12B: VlcFourcc = VlcFourcc::from_bytes(*b"I2CB");
pub const VLC_CODEC_I422_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I2FL");
pub const VLC_CODEC_I422_16B: VlcFourcc = VlcFourcc::from_bytes(*b"I2FB");

pub const VLC_CODEC_I440: VlcFourcc = VlcFourcc::from_bytes(*b"I440");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_I444_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I49L");
pub const VLC_CODEC_I444_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I49B");
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");
pub const VLC_CODEC_I444_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I4AB");
pub const VLC_CODEC_I444_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I4CL");
pub const VLC_CODEC_I444_12B: VlcFourcc = VlcFourcc::from_bytes(*b"I4CB");
pub const VLC_CODEC_I444_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I4FL");
pub const VLC_CODEC_I444_16B: VlcFourcc = VlcFourcc::from_bytes(*b"I4FB");

pub const VLC_CODEC_GREY: VlcFourcc = VlcFourcc::from_bytes(*b"GREY");

pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
pub const VLC_CODEC_YUV422A: VlcFourcc = VlcFourcc::from_bytes(*b"I42A");
pub const VLC_CODEC_YUV420A: VlcFourcc = VlcFourcc::from_bytes(*b"I40A");
pub const VLC_CODEC_YUVA_444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"YA0L");
pub const VLC_CODEC_YUVA_444_10B: VlcFourcc = VlcFourcc::from_bytes(*b"YA0B");
pub const VLC_CODEC_YUVA_444_12L: VlcFourcc = VlcFourcc::from_bytes(*b"YA2L");
pub const VLC_CODEC_YUVA_444_12B: VlcFourcc = VlcFourcc::from_bytes(*b"YA2B");

pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_NV21: VlcFourcc = VlcFourcc::from_bytes(*b"NV21");
pub const VLC_CODEC_NV16: VlcFourcc = VlcFourcc::from_bytes(*b"NV16");
pub const VLC_CODEC_NV61: VlcFourcc = VlcFourcc::from_bytes(*b"NV61");
pub const VLC_CODEC_NV24: VlcFourcc = VlcFourcc::from_bytes(*b"NV24");
pub const VLC_CODEC_NV42: VlcFourcc = VlcFourcc::from_bytes(*b"NV42");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
pub const VLC_CODEC_P012: VlcFourcc = VlcFourcc::from_bytes(*b"P012");
pub const VLC_CODEC_P016: VlcFourcc = VlcFourcc::from_bytes(*b"P016");
pub const VLC_CODEC_P210: VlcFourcc = VlcFourcc::from_bytes(*b"P210");
pub const VLC_CODEC_P410: VlcFourcc = VlcFourcc::from_bytes(*b"P410");

pub const VLC_CODEC_YUV4: VlcFourcc = VlcFourcc::from_bytes(*b"yuv4");
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_VYUY: VlcFourcc = VlcFourcc::from_bytes(*b"VYUY");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_YUV2: VlcFourcc = VlcFourcc::from_bytes(*b"yuv2");
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");
pub const VLC_CODEC_Y211: VlcFourcc = VlcFourcc::from_bytes(*b"Y211");
pub const VLC_CODEC_CYUV: VlcFourcc = VlcFourcc::from_bytes(*b"cyuv");
pub const VLC_CODEC_V210: VlcFourcc = VlcFourcc::from_bytes(*b"v210");
pub const VLC_CODEC_V308: VlcFourcc = VlcFourcc::from_bytes(*b"v308");
pub const VLC_CODEC_V408: VlcFourcc = VlcFourcc::from_bytes(*b"v408");
pub const VLC_CODEC_V410: VlcFourcc = VlcFourcc::from_bytes(*b"v410");
pub const VLC_CODEC_R420: VlcFourcc = VlcFourcc::from_bytes(*b"r420");
pub const VLC_CODEC_Y210: VlcFourcc = VlcFourcc::from_bytes(*b"Y210");
pub const VLC_CODEC_Y212: VlcFourcc = VlcFourcc::from_bytes(*b"Y212");
pub const VLC_CODEC_Y410: VlcFourcc = VlcFourcc::from_bytes(*b"Y410");
pub const VLC_CODEC_Y412: VlcFourcc = VlcFourcc::from_bytes(*b"Y412");
pub const VLC_CODEC_VUYA: VlcFourcc = VlcFourcc::from_bytes(*b"VUYA");
pub const VLC_CODEC_VUYX: VlcFourcc = VlcFourcc::from_bytes(*b"VUYX");

pub const VLC_CODEC_RGB233: VlcFourcc = VlcFourcc::from_bytes(*b"RGB8");
pub const VLC_CODEC_BGR233: VlcFourcc = VlcFourcc::from_bytes(*b"B233");
pub const VLC_CODEC_RGB332: VlcFourcc = VlcFourcc::from_bytes(*b"R332");
pub const VLC_CODEC_RGB565LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_RGB555LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");

pub const VLC_CODEC_GBR_PLANAR: VlcFourcc = VlcFourcc::from_bytes(*b"GBR8");
pub const VLC_CODEC_GBR_PLANAR_9L: VlcFourcc = VlcFourcc::from_bytes(*b"GB9L");
pub const VLC_CODEC_GBR_PLANAR_9B: VlcFourcc = VlcFourcc::from_bytes(*b"GB9B");
pub const VLC_CODEC_GBR_PLANAR_10L: VlcFourcc = VlcFourcc::from_bytes(*b"GBAL");
pub const VLC_CODEC_GBR_PLANAR_10B: VlcFourcc = VlcFourcc::from_bytes(*b"GBAB");
pub const VLC_CODEC_GBR_PLANAR_16L: VlcFourcc = VlcFourcc::from_bytes(*b"GBFL");
pub const VLC_CODEC_GBR_PLANAR_16B: VlcFourcc = VlcFourcc::from_bytes(*b"GBFB");

pub const VLC_CODEC_XYZ_12L: VlcFourcc = VlcFourcc::from_bytes(*b"XYcL");
pub const VLC_CODEC_XYZ_12B: VlcFourcc = VlcFourcc::from_bytes(*b"XYcB");

pub const VLC_CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_U16L: VlcFourcc = VlcFourcc::from_bytes(*b"u16l");
pub const VLC_CODEC_U16B: VlcFourcc = VlcFourcc::from_bytes(*b"u16b");
pub const VLC_CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const VLC_CODEC_S24B: VlcFourcc = VlcFourcc::from_bytes(*b"s24b");
pub const VLC_CODEC_U24L: VlcFourcc = VlcFourcc::from_bytes(*b"u24l");
pub const VLC_CODEC_U24B: VlcFourcc = VlcFourcc::from_bytes(*b"u24b");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
pub const VLC_CODEC_U32L: VlcFourcc = VlcFourcc::from_bytes(*b"u32l");
pub const VLC_CODEC_U32B: VlcFourcc = VlcFourcc::from_bytes(*b"u32b");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
pub const VLC_CODEC_F64L: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
pub const VLC_CODEC_F64B: VlcFourcc = VlcFourcc::from_bytes(*b"f64b");

#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_U16N: VlcFourcc = VLC_CODEC_U16B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S24N: VlcFourcc = VLC_CODEC_S24B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_U24N: VlcFourcc = VLC_CODEC_U24B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_U32N: VlcFourcc = VLC_CODEC_U32B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64B;

#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_U16N: VlcFourcc = VLC_CODEC_U16L;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_S24N: VlcFourcc = VLC_CODEC_S24L;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_U24N: VlcFourcc = VLC_CODEC_U24L;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32L;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_U32N: VlcFourcc = VLC_CODEC_U32L;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64L;

/// Ancillary ID for Dolby Vision metadata (`VLC_ANCILLARY_ID_DOVI`).
pub const VLC_ANCILLARY_ID_DOVI: VlcFourcc = VlcFourcc::from_bytes(*b"DoVi");

// ============================================================================
// Logging (`Log`, `vlc_placebo_CreateLog`)
// ============================================================================

/// libplacebo log severity levels (`enum pl_log_level`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(u8)]
pub enum PlLogLevel {
    None = 0,
    Fatal = 1,
    Err = 2,
    Warn = 3,
    Info = 4,
    Debug = 5,
    Trace = 6,
}

/// VLC message severity mapped from `pl_log_level` in `Log()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcLogLevel {
    Err,
    Warn,
    Dbg,
}

/// Log callback signature mirroring `pl_log_params::log_cb`.
pub type PlLogCallback = fn(obj: &mut dyn VlcObjectVars, level: PlLogLevel, msg: &str);

/// Log configuration parameters (`struct pl_log_params`).
#[derive(Clone)]
pub struct PlLogParams {
    pub log_level: PlLogLevel,
    pub log_cb: fn(level: VlcLogLevel, msg: &str),
}

/// Created libplacebo log handle (`pl_log`).
#[derive(Clone)]
pub struct PlLog {
    pub api_ver: u32,
    pub params: PlLogParams,
    pub entries: Vec<(VlcLogLevel, String)>,
}

/// Default libplacebo API version threshold used by `utils.c`.
pub const PL_API_VER: u32 = 269;

/// Trait providing VLC object variable inheritance (`var_Inherit*`).
pub trait VlcObjectVars {
    fn get_var(&self, name: &str) -> Option<&VlcValue>;

    fn inherit_integer(&self, name: &str) -> i64 {
        match self.get_var(name) {
            Some(VlcValue::Int(v)) => *v,
            _ => 0,
        }
    }

    fn inherit_float(&self, name: &str) -> f32 {
        match self.get_var(name) {
            Some(VlcValue::Float(v)) => *v,
            _ => 0.0,
        }
    }

    fn inherit_bool(&self, name: &str) -> bool {
        match self.get_var(name) {
            Some(VlcValue::Bool(v)) => *v,
            _ => false,
        }
    }
}

/// Simple in-memory VLC object variable store for configuration and tests.
#[derive(Debug, Clone, Default)]
pub struct VlcObjectStore {
    pub vars: HashMap<String, VlcValue>,
}

impl VlcObjectVars for VlcObjectStore {
    fn get_var(&self, name: &str) -> Option<&VlcValue> {
        self.vars.get(name)
    }
}

/// Maps `pl_log_level` to `VlcLogLevel` identically to upstream `Log()`.
pub const fn map_pl_log_level(level: PlLogLevel) -> Option<VlcLogLevel> {
    match level {
        PlLogLevel::Fatal | PlLogLevel::Err => Some(VlcLogLevel::Err),
        PlLogLevel::Warn => Some(VlcLogLevel::Warn),
        PlLogLevel::Info | PlLogLevel::Debug => Some(VlcLogLevel::Dbg),
        PlLogLevel::None | PlLogLevel::Trace => None,
    }
}

fn default_vlc_log_sink(_level: VlcLogLevel, _msg: &str) {}

impl PlLog {
    /// Emits a log message through `map_pl_log_level` if `level <= params.log_level`.
    pub fn log(&mut self, level: PlLogLevel, msg: &str) {
        if level > self.params.log_level {
            return;
        }
        if let Some(vlc_level) = map_pl_log_level(level) {
            (self.params.log_cb)(vlc_level, msg);
            self.entries.push((vlc_level, msg.to_owned()));
        }
    }
}

/// Port of `vlc_placebo_CreateLog`.
///
/// Uses `PL_LOG_DEBUG` when `"verbose" >= 3` (`-vvv`), otherwise `PL_LOG_INFO` (`-vv`).
pub fn vlc_placebo_create_log(obj: &dyn VlcObjectVars) -> PlLog {
    let log_level = if obj.inherit_integer("verbose") >= 3 {
        PlLogLevel::Debug
    } else {
        PlLogLevel::Info
    };
    PlLog {
        api_ver: PL_API_VER,
        params: PlLogParams {
            log_level,
            log_cb: default_vlc_log_sink,
        },
        entries: Vec::new(),
    }
}

// ============================================================================
// Pixel / Plane Formats (`formats[]`, `FindDesc`, `FillDesc`, `PlaneData`, ...)
// ============================================================================

/// Sample format type (`enum pl_fmt_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlFmtType {
    #[default]
    Unknown,
    Unorm,
    Snorm,
    Uint,
    Sint,
    Float,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct PlaneDesc {
    components: usize,
    pixel_size: usize,
    comp_bits: [i32; 4],
    comp_map: [i32; 4],
    w_denom: u32,
    h_denom: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct FmtDesc {
    fmt_type: PlFmtType,
    planes: [PlaneDesc; 4],
    num_planes: usize,
    color_bits: i32,
}

const fn size_bytes(n: usize, bits: i32, pad: i32) -> usize {
    ((n as i32 * bits + pad + 7) / 8) as usize
}

const EMPTY_PLANE_DESC: PlaneDesc = PlaneDesc {
    components: 0,
    pixel_size: 0,
    comp_bits: [0; 4],
    comp_map: [0; 4],
    w_denom: 1,
    h_denom: 1,
};

const fn make_plane(
    n: usize,
    bits: i32,
    map: [i32; 4],
    wd: u32,
    hd: u32,
    pad: i32,
) -> PlaneDesc {
    PlaneDesc {
        components: n,
        pixel_size: size_bytes(n, bits, pad),
        comp_bits: [bits, bits, bits, bits],
        comp_map: map,
        w_denom: wd,
        h_denom: hd,
    }
}

const fn planar(n: usize, bits: i32, wd: u32, hd: u32, color_bits: i32) -> FmtDesc {
    FmtDesc {
        fmt_type: PlFmtType::Unorm,
        num_planes: n,
        color_bits,
        planes: [
            make_plane(1, bits, [0, 0, 0, 0], 1, 1, 0),
            make_plane(1, bits, [1, 0, 0, 0], wd, hd, 0),
            make_plane(1, bits, [2, 0, 0, 0], wd, hd, 0),
            make_plane(1, bits, [3, 0, 0, 0], 1, 1, 0),
        ],
    }
}

const fn semiplanar(n: usize, bits: i32, wd: u32, hd: u32) -> FmtDesc {
    FmtDesc {
        fmt_type: PlFmtType::Unorm,
        num_planes: n,
        color_bits: 0,
        planes: [
            make_plane(1, bits, [0, 0, 0, 0], 1, 1, 0),
            make_plane(2, bits, [1, 2, 0, 0], wd, hd, 0),
            make_plane(1, bits, [3, 0, 0, 0], 1, 1, 0),
            EMPTY_PLANE_DESC,
        ],
    }
}

const fn packed(n: usize, bits: i32, pad: i32) -> FmtDesc {
    FmtDesc {
        fmt_type: PlFmtType::Unorm,
        num_planes: 1,
        color_bits: 0,
        planes: [
            make_plane(n, bits, [0, 1, 2, 3], 1, 1, pad),
            EMPTY_PLANE_DESC,
            EMPTY_PLANE_DESC,
            EMPTY_PLANE_DESC,
        ],
    }
}

const fn single(fmt_type: PlFmtType, bits: i32) -> FmtDesc {
    FmtDesc {
        fmt_type,
        num_planes: 1,
        color_bits: 0,
        planes: [
            make_plane(1, bits, [0, 0, 0, 0], 1, 1, 0),
            EMPTY_PLANE_DESC,
            EMPTY_PLANE_DESC,
            EMPTY_PLANE_DESC,
        ],
    }
}

const _410: (u32, u32) = (4, 2);
const _411: (u32, u32) = (4, 1);
const _420: (u32, u32) = (2, 2);
const _422: (u32, u32) = (2, 1);
const _440: (u32, u32) = (1, 2);
const _444: (u32, u32) = (1, 1);

struct FormatEntry {
    fcc: VlcFourcc,
    desc: FmtDesc,
}

const FORMATS: &[FormatEntry] = &[
    FormatEntry { fcc: VLC_CODEC_I410, desc: planar(3, 8, _410.0, _410.1, 0) },
    FormatEntry { fcc: VLC_CODEC_I411, desc: planar(3, 8, _411.0, _411.1, 0) },
    FormatEntry { fcc: VLC_CODEC_I440, desc: planar(3, 8, _440.0, _440.1, 0) },
    FormatEntry { fcc: VLC_CODEC_GREY, desc: planar(1, 8, _444.0, _444.1, 0) },

    FormatEntry { fcc: VLC_CODEC_I420, desc: planar(3, 8, _420.0, _420.1, 0) },
    #[cfg(target_endian = "big")]
    FormatEntry { fcc: VLC_CODEC_I420_9B, desc: planar(3, 16, _420.0, _420.1, 9) },
    #[cfg(target_endian = "big")]
    FormatEntry { fcc: VLC_CODEC_I420_10B, desc: planar(3, 16, _420.0, _420.1, 10) },
    #[cfg(target_endian = "big")]
    FormatEntry { fcc: VLC_CODEC_I420_12B, desc: planar(3, 16, _420.0, _420.1, 12) },
    #[cfg(target_endian = "big")]
    FormatEntry { fcc: VLC_CODEC_I420_16B, desc: planar(3, 16, _420.0, _420.1, 16) },
    #[cfg(not(target_endian = "big"))]
    FormatEntry { fcc: VLC_CODEC_I420_9L, desc: planar(3, 16, _420.0, _420.1, 9) },
    #[cfg(not(target_endian = "big"))]
    FormatEntry { fcc: VLC_CODEC_I420_10L, desc: planar(3, 16, _420.0, _420.1, 10) },
    #[cfg(not(target_endian = "big"))]
    FormatEntry { fcc: VLC_CODEC_I420_12L, desc: planar(3, 16, _420.0, _420.1, 12) },
    #[cfg(not(target_endian = "big"))]
    FormatEntry { fcc: VLC_CODEC_I420_16L, desc: planar(3, 16, _420.0, _420.1, 16) },

    FormatEntry { fcc: VLC_CODEC_I422, desc: planar(3, 8, _422.0, _422.1, 0) },
    #[cfg(target_endian = "big")]
    FormatEntry { fcc: VLC_CODEC_I422_9B, desc: planar(3, 16, _422.0, _422.1, 9) },
    #[cfg(target_endian = "big")]
    FormatEntry { fcc: VLC_CODEC_I422_10B, desc: planar(3, 16, _422.0, _422.1, 10) },
    #[cfg(target_endian = "big")]
    FormatEntry { fcc: VLC_CODEC_I422_12B, desc: planar(3, 16, _422.0, _422.1, 12) },
    #[cfg(not(target_endian = "big"))]
    FormatEntry { fcc: VLC_CODEC_I422_9L, desc: planar(3, 16, _422.0, _422.1, 9) },
    #[cfg(not(target_endian = "big"))]
    FormatEntry { fcc: VLC_CODEC_I422_10L, desc: planar(3, 16, _422.0, _422.1, 10) },
    #[cfg(not(target_endian = "big"))]
    FormatEntry { fcc: VLC_CODEC_I422_12L, desc: planar(3, 16, _422.0, _422.1, 12) },

    FormatEntry { fcc: VLC_CODEC_I444, desc: planar(3, 8, _444.0, _444.1, 0) },
    #[cfg(target_endian = "big")]
    FormatEntry { fcc: VLC_CODEC_I444_9B, desc: planar(3, 16, _444.0, _444.1, 9) },
    #[cfg(target_endian = "big")]
    FormatEntry { fcc: VLC_CODEC_I444_10B, desc: planar(3, 16, _444.0, _444.1, 10) },
    #[cfg(target_endian = "big")]
    FormatEntry { fcc: VLC_CODEC_I444_12B, desc: planar(3, 16, _444.0, _444.1, 12) },
    #[cfg(target_endian = "big")]
    FormatEntry { fcc: VLC_CODEC_I444_16B, desc: planar(3, 16, _444.0, _444.1, 16) },
    #[cfg(not(target_endian = "big"))]
    FormatEntry { fcc: VLC_CODEC_I444_9L, desc: planar(3, 16, _444.0, _444.1, 9) },
    #[cfg(not(target_endian = "big"))]
    FormatEntry { fcc: VLC_CODEC_I444_10L, desc: planar(3, 16, _444.0, _444.1, 10) },
    #[cfg(not(target_endian = "big"))]
    FormatEntry { fcc: VLC_CODEC_I444_12L, desc: planar(3, 16, _444.0, _444.1, 12) },
    #[cfg(not(target_endian = "big"))]
    FormatEntry { fcc: VLC_CODEC_I444_16L, desc: planar(3, 16, _444.0, _444.1, 16) },

    FormatEntry { fcc: VLC_CODEC_YUVA, desc: planar(4, 8, _444.0, _444.1, 0) },
    FormatEntry { fcc: VLC_CODEC_YUV422A, desc: planar(4, 8, _422.0, _422.1, 0) },
    #[cfg(target_endian = "big")]
    FormatEntry { fcc: VLC_CODEC_YUVA_444_10B, desc: planar(4, 16, _444.0, _444.1, 10) },
    #[cfg(not(target_endian = "big"))]
    FormatEntry { fcc: VLC_CODEC_YUVA_444_10L, desc: planar(4, 16, _444.0, _444.1, 10) },

    FormatEntry { fcc: VLC_CODEC_NV12, desc: semiplanar(2, 8, _420.0, _420.1) },
    FormatEntry { fcc: VLC_CODEC_NV21, desc: semiplanar(2, 8, _420.0, _420.1) },
    FormatEntry { fcc: VLC_CODEC_P010, desc: semiplanar(2, 16, _420.0, _420.1) },
    FormatEntry { fcc: VLC_CODEC_P016, desc: semiplanar(2, 16, _420.0, _420.1) },
    FormatEntry { fcc: VLC_CODEC_NV16, desc: semiplanar(2, 8, _422.0, _422.1) },
    FormatEntry { fcc: VLC_CODEC_NV61, desc: semiplanar(2, 8, _422.0, _422.1) },
    FormatEntry { fcc: VLC_CODEC_NV24, desc: semiplanar(2, 8, _444.0, _444.1) },
    FormatEntry { fcc: VLC_CODEC_NV42, desc: semiplanar(2, 8, _444.0, _444.1) },

    FormatEntry { fcc: VLC_CODEC_RGB233, desc: packed(3, 2, 2) },
    FormatEntry { fcc: VLC_CODEC_BGR233, desc: packed(3, 2, 2) },
    FormatEntry { fcc: VLC_CODEC_RGB332, desc: packed(3, 2, 2) },
    FormatEntry { fcc: VLC_CODEC_RGB565LE, desc: packed(3, 5, 1) },
    FormatEntry { fcc: VLC_CODEC_RGB555LE, desc: packed(3, 5, 1) },
    FormatEntry { fcc: VLC_CODEC_RGB24, desc: packed(3, 8, 0) },
    FormatEntry { fcc: VLC_CODEC_BGR24, desc: packed(3, 8, 0) },
    FormatEntry { fcc: VLC_CODEC_RGBA, desc: packed(4, 8, 0) },
    FormatEntry { fcc: VLC_CODEC_BGRX, desc: packed(3, 8, 8) },
    FormatEntry { fcc: VLC_CODEC_BGRA, desc: packed(4, 8, 0) },

    FormatEntry { fcc: VLC_CODEC_GBR_PLANAR, desc: planar(3, 8, _444.0, _444.1, 0) },
    #[cfg(target_endian = "big")]
    FormatEntry { fcc: VLC_CODEC_GBR_PLANAR_9B, desc: planar(3, 16, _444.0, _444.1, 9) },
    #[cfg(target_endian = "big")]
    FormatEntry { fcc: VLC_CODEC_GBR_PLANAR_10B, desc: planar(3, 16, _444.0, _444.1, 10) },
    #[cfg(target_endian = "big")]
    FormatEntry { fcc: VLC_CODEC_GBR_PLANAR_16B, desc: planar(3, 16, _444.0, _444.1, 16) },
    #[cfg(not(target_endian = "big"))]
    FormatEntry { fcc: VLC_CODEC_GBR_PLANAR_9L, desc: planar(3, 16, _444.0, _444.1, 9) },
    #[cfg(not(target_endian = "big"))]
    FormatEntry { fcc: VLC_CODEC_GBR_PLANAR_10L, desc: planar(3, 16, _444.0, _444.1, 10) },
    #[cfg(not(target_endian = "big"))]
    FormatEntry { fcc: VLC_CODEC_GBR_PLANAR_16L, desc: planar(3, 16, _444.0, _444.1, 16) },

    FormatEntry { fcc: VLC_CODEC_U8, desc: single(PlFmtType::Unorm, 8) },
    FormatEntry { fcc: VLC_CODEC_S8, desc: single(PlFmtType::Snorm, 8) },
    FormatEntry { fcc: VLC_CODEC_U16N, desc: single(PlFmtType::Unorm, 16) },
    FormatEntry { fcc: VLC_CODEC_S16N, desc: single(PlFmtType::Snorm, 16) },
    FormatEntry { fcc: VLC_CODEC_U24N, desc: single(PlFmtType::Unorm, 24) },
    FormatEntry { fcc: VLC_CODEC_S24N, desc: single(PlFmtType::Snorm, 24) },
    FormatEntry { fcc: VLC_CODEC_U32N, desc: single(PlFmtType::Unorm, 32) },
    FormatEntry { fcc: VLC_CODEC_S32N, desc: single(PlFmtType::Snorm, 32) },
    FormatEntry { fcc: VLC_CODEC_FL32, desc: single(PlFmtType::Float, 32) },
    FormatEntry { fcc: VLC_CODEC_FL64, desc: single(PlFmtType::Float, 64) },
];

fn find_desc(fcc: VlcFourcc) -> Option<&'static FmtDesc> {
    FORMATS.iter().find(|entry| entry.fcc == fcc).map(|entry| &entry.desc)
}

/// Plane upload descriptor (`struct pl_plane_data`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PlPlaneData {
    pub fmt_type: PlFmtType,
    pub width: u32,
    pub height: u32,
    pub pixel_stride: usize,
    pub row_stride: usize,
    pub component_size: [i32; 4],
    pub component_map: [i32; 4],
    /// Byte offset into the source `Plane::pixels` buffer for the visible origin.
    pub pixels_offset: usize,
}

/// Rendered plane mapping (`struct pl_plane`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PlPlane {
    pub components: usize,
    pub component_mapping: [i32; 4],
}

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: i32,
    pub pitch: usize,
    pub pixel_pitch: usize,
    pub visible_lines: i32,
    pub visible_pitch: usize,
}

/// Video color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef = 0,
    Bt601_525 = 1,
    Bt601_625 = 2,
    Bt709 = 3,
    Bt2020 = 4,
    DciP3 = 5,
    Bt470M = 6,
}

/// Video transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef = 0,
    Linear = 1,
    Srgb = 2,
    Bt470Bg = 3,
    Bt470M = 4,
    Bt709 = 5,
    SmpteSt2084 = 6,
    Smpte240 = 7,
    Hlg = 8,
}

/// Video YCbCr color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef = 0,
    Bt601 = 1,
    Bt709 = 2,
    Bt2020 = 3,
}

/// Video color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef = 0,
    Full = 1,
    Limited = 2,
}

/// Video chroma location (`video_chroma_location_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoChromaLocation {
    #[default]
    Undef = 0,
    Left = 1,
    Center = 2,
    TopLeft = 3,
    TopCenter = 4,
    BottomLeft = 5,
    BottomCenter = 6,
}

/// SMPTE ST 2086 mastering display metadata (`video_format_t::mastering`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoMasteringMetadata {
    /// G, B, R / x, y in units of 1/50000.
    pub primaries: [u16; 6],
    /// White point x, y in units of 1/50000.
    pub white_point: [u16; 2],
    /// Max luminance in units of 1/10000 cd/m².
    pub max_luminance: u32,
    /// Min luminance in units of 1/10000 cd/m².
    pub min_luminance: u32,
}

/// CTA-861.3 content light level (`video_format_t::lighting`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoLightingMetadata {
    pub max_cll: u16,
    pub max_fall: u16,
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
    pub chroma_location: VideoChromaLocation,
    pub mastering: VideoMasteringMetadata,
    pub lighting: VideoLightingMetadata,
}

/// Typed ancillary payloads attachable to a [`Picture`].
#[derive(Debug, Clone, PartialEq)]
pub enum PictureAncillary {
    Dovi(VlcVideoDoviMetadata),
    Hdr10Plus(VlcVideoHdrDynamicMetadata),
}

/// Video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub ancillaries: HashMap<VlcFourcc, PictureAncillary>,
}

impl Picture {
    pub fn get_dovi_ancillary(&self) -> Option<&VlcVideoDoviMetadata> {
        match self.ancillaries.get(&VLC_ANCILLARY_ID_DOVI) {
            Some(PictureAncillary::Dovi(dovi)) => Some(dovi),
            _ => None,
        }
    }
}

/// GPU capability check interface mirroring `pl_plane_find_fmt`.
pub trait PlGpu {
    fn plane_find_fmt(&self, data: &PlPlaneData) -> bool;
}

/// Fills everything except `width`/`height` (left as `1`), matching `FillDesc()`.
fn fill_desc(fcc: VlcFourcc, desc: &FmtDesc, data: &mut [PlPlaneData; 4]) {
    assert!(desc.num_planes <= 4);
    for i in 0..desc.num_planes {
        let p = &desc.planes[i];
        data[i] = PlPlaneData {
            fmt_type: desc.fmt_type,
            width: 1,
            height: 1,
            pixel_stride: p.pixel_size,
            row_stride: 0,
            component_size: [0; 4],
            component_map: [0; 4],
            pixels_offset: 0,
        };
        for c in 0..p.components {
            data[i].component_size[c] = p.comp_bits[c];
            data[i].component_map[c] = p.comp_map[c];
        }
    }

    // Exceptions to the rule
    if fcc == VLC_CODEC_YV12 {
        // Planar Y:V:U
        data[1].component_map[0] = 2;
        data[2].component_map[0] = 1;
    } else if fcc == VLC_CODEC_BGRX || fcc == VLC_CODEC_BGRA {
        // Packed BGR
        data[0].component_map[0] = 2;
        data[0].component_map[1] = 1;
        data[0].component_map[2] = 0;
    } else if fcc == VLC_CODEC_GBR_PLANAR
        || fcc == VLC_CODEC_GBR_PLANAR_9L
        || fcc == VLC_CODEC_GBR_PLANAR_10L
        || fcc == VLC_CODEC_GBR_PLANAR_16L
        || fcc == VLC_CODEC_GBR_PLANAR_9B
        || fcc == VLC_CODEC_GBR_PLANAR_10B
        || fcc == VLC_CODEC_GBR_PLANAR_16B
    {
        // Planar GBR
        data[0].component_map[0] = 1;
        data[1].component_map[0] = 2;
        data[2].component_map[0] = 0;
    } else if fcc == VLC_CODEC_RGB565LE {
        // 5:6:5 instead of 5:5:5
        data[0].component_size[1] += 1;
    } else if fcc == VLC_CODEC_RGB233 {
        // 2:3:3 instead of 2:2:2
        data[0].component_size[1] += 1;
        data[0].component_size[2] += 1;
    } else if fcc == VLC_CODEC_BGR233 {
        // 2:3:3 instead of 2:2:2
        data[0].component_size[1] += 1;
        data[0].component_size[2] += 1;
        // Packed BGR
        data[0].component_map[0] = 2;
        data[0].component_map[1] = 1;
        data[0].component_map[2] = 0;
    } else if fcc == VLC_CODEC_RGB332 {
        // 3:3:2 instead of 2:2:2
        data[0].component_size[0] += 1;
        data[0].component_size[1] += 1;
    }
}

/// Port of `vlc_placebo_PlaneData`.
///
/// Returns the number of populated planes, or `0` if `pic.format.i_chroma` is unsupported.
pub fn vlc_placebo_plane_data(pic: &Picture, data: &mut [PlPlaneData; 4]) -> usize {
    let Some(desc) = find_desc(pic.format.i_chroma) else {
        return 0;
    };
    if desc.num_planes == 0 {
        return 0;
    }
    assert_eq!(desc.num_planes, pic.planes.len());

    fill_desc(pic.format.i_chroma, desc, data);
    for i in 0..desc.num_planes {
        let p = &desc.planes[i];
        data[i].width = (pic.format.i_visible_width + p.w_denom - 1) / p.w_denom;
        data[i].height = (pic.format.i_visible_height + p.h_denom - 1) / p.h_denom;
        data[i].row_stride = pic.planes[i].pitch;

        let pixels_offset =
            ((pic.format.i_y_offset + p.w_denom - 1) / p.w_denom) as usize * pic.planes[i].pitch
                + ((pic.format.i_x_offset + p.h_denom - 1) / p.h_denom) as usize
                    * pic.planes[i].pixel_pitch;

        data[i].pixels_offset = pixels_offset;
    }

    desc.num_planes
}

/// Port of `vlc_placebo_FormatSupported`.
pub fn vlc_placebo_format_supported(gpu: &dyn PlGpu, fcc: VlcFourcc) -> bool {
    let Some(desc) = find_desc(fcc) else {
        return false;
    };

    let mut data: [PlPlaneData; 4] = Default::default();
    fill_desc(fcc, desc, &mut data);
    for item in data.iter().take(desc.num_planes) {
        if !gpu.plane_find_fmt(item) {
            return false;
        }
    }

    true
}

/// Port of `vlc_placebo_PlaneComponents`.
pub fn vlc_placebo_plane_components(fmt: &VideoFormat, planes: &mut [PlPlane; 4]) -> usize {
    let Some(desc) = find_desc(fmt.i_chroma) else {
        return 0;
    };

    let mut data: [PlPlaneData; 4] = Default::default();
    fill_desc(fmt.i_chroma, desc, &mut data);

    for i in 0..desc.num_planes {
        let p = &desc.planes[i];
        planes[i].components = p.components;
        for c in 0..p.components {
            planes[i].component_mapping[c] = data[i].component_map[c];
        }
    }

    desc.num_planes
}

// ============================================================================
// Color Space & Representation (`ColorSpace`, `ColorRepr`, `ChromaLoc`)
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlColorPrimaries {
    #[default]
    Unknown = 0,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt470M,
    Bt2020,
    DciP3,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlColorTransfer {
    #[default]
    Unknown = 0,
    Bt1886,
    Srgb,
    Linear,
    Pq,
    Hlg,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlColorSystem {
    #[default]
    Unknown = 0,
    Bt601,
    Bt709,
    Bt2020Nc,
    Rgb,
    Xyz,
    DolbyVision,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlAlphaMode {
    #[default]
    Unknown = 0,
    Independent,
    Premultiplied,
    None,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlColorLevels {
    #[default]
    Unknown = 0,
    Tv,
    Pc,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlChromaLocation {
    #[default]
    Unknown = 0,
    Left,
    Center,
    TopLeft,
    TopCenter,
    BottomLeft,
    BottomCenter,
}

#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PlCieXy {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PlRawPrimaries {
    pub red: PlCieXy,
    pub green: PlCieXy,
    pub blue: PlCieXy,
    pub white: PlCieXy,
}

#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PlHdrOotf {
    pub target_luma: f32,
    pub knee_x: f32,
    pub knee_y: f32,
    pub num_anchors: u8,
    pub anchors: [f32; 15],
}

#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PlHdrMetadata {
    pub prim: PlRawPrimaries,
    pub min_luma: f32,
    pub max_luma: f32,
    pub max_cll: f32,
    pub max_fall: f32,
    pub scene_max: [f32; 3],
    pub scene_avg: f32,
    pub ootf: PlHdrOotf,
}

#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PlColorSpace {
    pub primaries: PlColorPrimaries,
    pub transfer: PlColorTransfer,
    pub hdr: PlHdrMetadata,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PlBitEncoding {
    pub sample_depth: i32,
    pub color_depth: i32,
    pub bit_shift: i32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlColorRepr {
    pub sys: PlColorSystem,
    pub alpha: PlAlphaMode,
    pub levels: PlColorLevels,
    pub bits: PlBitEncoding,
    pub dovi: Option<PlDoviMetadata>,
}

/// Port of `vlc_placebo_ColorSpace`.
pub fn vlc_placebo_color_space(fmt: &VideoFormat) -> PlColorSpace {
    let primaries = match fmt.primaries {
        VideoColorPrimaries::Undef => PlColorPrimaries::Unknown,
        VideoColorPrimaries::Bt601_525 => PlColorPrimaries::Bt601_525,
        VideoColorPrimaries::Bt601_625 => PlColorPrimaries::Bt601_625,
        VideoColorPrimaries::Bt709 => PlColorPrimaries::Bt709,
        VideoColorPrimaries::Bt2020 => PlColorPrimaries::Bt2020,
        VideoColorPrimaries::DciP3 => PlColorPrimaries::DciP3,
        VideoColorPrimaries::Bt470M => PlColorPrimaries::Bt470M,
    };

    let transfer = match fmt.transfer {
        VideoTransferFunc::Undef => PlColorTransfer::Unknown,
        VideoTransferFunc::Linear => PlColorTransfer::Linear,
        VideoTransferFunc::Srgb => PlColorTransfer::Srgb,
        VideoTransferFunc::SmpteSt2084 => PlColorTransfer::Pq,
        VideoTransferFunc::Hlg => PlColorTransfer::Hlg,
        // These are all designed to be displayed on BT.1886 displays
        VideoTransferFunc::Bt470Bg
        | VideoTransferFunc::Bt470M
        | VideoTransferFunc::Bt709
        | VideoTransferFunc::Smpte240 => PlColorTransfer::Bt1886,
    };

    PlColorSpace {
        primaries,
        transfer,
        hdr: PlHdrMetadata {
            prim: PlRawPrimaries {
                green: PlCieXy {
                    x: fmt.mastering.primaries[0] as f32 / 50000.0,
                    y: fmt.mastering.primaries[1] as f32 / 50000.0,
                },
                blue: PlCieXy {
                    x: fmt.mastering.primaries[2] as f32 / 50000.0,
                    y: fmt.mastering.primaries[3] as f32 / 50000.0,
                },
                red: PlCieXy {
                    x: fmt.mastering.primaries[4] as f32 / 50000.0,
                    y: fmt.mastering.primaries[5] as f32 / 50000.0,
                },
                white: PlCieXy {
                    x: fmt.mastering.white_point[0] as f32 / 50000.0,
                    y: fmt.mastering.white_point[1] as f32 / 50000.0,
                },
            },
            min_luma: fmt.mastering.min_luminance as f32 / 10000.0,
            max_luma: fmt.mastering.max_luminance as f32 / 10000.0,
            max_cll: fmt.lighting.max_cll as f32,
            max_fall: fmt.lighting.max_fall as f32,
            ..PlHdrMetadata::default()
        },
    }
}

/// Returns `true` if `fcc` is a YUV chroma format (mirrors `vlc_fourcc_IsYUV`).
pub fn vlc_fourcc_is_yuv(fcc: VlcFourcc) -> bool {
    matches!(
        fcc,
        VLC_CODEC_I410
            | VLC_CODEC_I411
            | VLC_CODEC_YV12
            | VLC_CODEC_I420
            | VLC_CODEC_I420_9L
            | VLC_CODEC_I420_9B
            | VLC_CODEC_I420_10L
            | VLC_CODEC_I420_10B
            | VLC_CODEC_I420_12L
            | VLC_CODEC_I420_12B
            | VLC_CODEC_I420_16L
            | VLC_CODEC_I420_16B
            | VLC_CODEC_I422
            | VLC_CODEC_I422_9L
            | VLC_CODEC_I422_9B
            | VLC_CODEC_I422_10L
            | VLC_CODEC_I422_10B
            | VLC_CODEC_I422_12L
            | VLC_CODEC_I422_12B
            | VLC_CODEC_I422_16L
            | VLC_CODEC_I422_16B
            | VLC_CODEC_I440
            | VLC_CODEC_I444
            | VLC_CODEC_I444_9L
            | VLC_CODEC_I444_9B
            | VLC_CODEC_I444_10L
            | VLC_CODEC_I444_10B
            | VLC_CODEC_I444_12L
            | VLC_CODEC_I444_12B
            | VLC_CODEC_I444_16L
            | VLC_CODEC_I444_16B
            | VLC_CODEC_YUVA
            | VLC_CODEC_YUV422A
            | VLC_CODEC_YUV420A
            | VLC_CODEC_YUVA_444_10L
            | VLC_CODEC_YUVA_444_10B
            | VLC_CODEC_YUVA_444_12L
            | VLC_CODEC_YUVA_444_12B
            | VLC_CODEC_NV12
            | VLC_CODEC_NV21
            | VLC_CODEC_NV16
            | VLC_CODEC_NV61
            | VLC_CODEC_NV24
            | VLC_CODEC_NV42
            | VLC_CODEC_P010
            | VLC_CODEC_P012
            | VLC_CODEC_P016
            | VLC_CODEC_P210
            | VLC_CODEC_P410
            | VLC_CODEC_YUV4
            | VLC_CODEC_UYVY
            | VLC_CODEC_VYUY
            | VLC_CODEC_YUYV
            | VLC_CODEC_YUV2
            | VLC_CODEC_YVYU
            | VLC_CODEC_Y211
            | VLC_CODEC_CYUV
            | VLC_CODEC_V210
            | VLC_CODEC_V308
            | VLC_CODEC_V408
            | VLC_CODEC_V410
            | VLC_CODEC_R420
            | VLC_CODEC_Y210
            | VLC_CODEC_Y212
            | VLC_CODEC_Y410
            | VLC_CODEC_Y412
            | VLC_CODEC_VUYA
            | VLC_CODEC_VUYX
    )
}

/// Port of `vlc_placebo_ColorRepr`.
pub fn vlc_placebo_color_repr(fmt: &VideoFormat) -> VlcResult<PlColorRepr> {
    let sys = if vlc_fourcc_is_yuv(fmt.i_chroma) {
        match fmt.space {
            VideoColorSpace::Undef => PlColorSystem::Bt709, // _UNKNOWN is RGB
            VideoColorSpace::Bt601 => PlColorSystem::Bt601,
            VideoColorSpace::Bt709 => PlColorSystem::Bt709,
            VideoColorSpace::Bt2020 => PlColorSystem::Bt2020Nc,
        }
    } else if fmt.i_chroma == VLC_CODEC_XYZ_12L || fmt.i_chroma == VLC_CODEC_XYZ_12B {
        PlColorSystem::Xyz
    } else {
        PlColorSystem::Rgb
    };

    let desc = find_desc(fmt.i_chroma).ok_or_else(|| {
        VlcError::Unsupported(format!("unsupported chroma for ColorRepr: {}", fmt.i_chroma))
    })?;
    let sample_depth = desc.planes[0].comp_bits[0];

    Ok(PlColorRepr {
        sys,
        alpha: PlAlphaMode::Premultiplied,
        levels: if fmt.color_range == VideoColorRange::Full {
            PlColorLevels::Pc
        } else {
            PlColorLevels::Tv
        },
        bits: PlBitEncoding {
            sample_depth,
            color_depth: if desc.color_bits != 0 {
                desc.color_bits
            } else {
                sample_depth
            },
            bit_shift: 0,
        },
        dovi: None,
    })
}

/// Port of `vlc_placebo_ChromaLoc`.
pub fn vlc_placebo_chroma_loc(fmt: &VideoFormat) -> PlChromaLocation {
    match fmt.chroma_location {
        VideoChromaLocation::Undef => PlChromaLocation::Unknown,
        VideoChromaLocation::Left => PlChromaLocation::Left,
        VideoChromaLocation::Center => PlChromaLocation::Center,
        VideoChromaLocation::TopLeft => PlChromaLocation::TopLeft,
        VideoChromaLocation::TopCenter => PlChromaLocation::TopCenter,
        VideoChromaLocation::BottomLeft => PlChromaLocation::BottomLeft,
        VideoChromaLocation::BottomCenter => PlChromaLocation::BottomCenter,
    }
}

// ============================================================================
// HDR10+ & Dolby Vision Metadata (`HdrMetadata`, `DoviMetadata`, `frame_DoviMetadata`)
// ============================================================================

/// HDR10+ histogram entry (`vlc_video_hdr_dynamic_metadata_t::histogram`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcHdrHistogramBin {
    pub percentage: u8,
    pub percentile: f32,
}

/// HDR10+ dynamic metadata (`vlc_video_hdr_dynamic_metadata_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcVideoHdrDynamicMetadata {
    pub country_code: u8,
    pub application_version: u8,
    pub targeted_luminance: f32,
    pub maxscl: [f32; 3],
    pub average_maxrgb: f32,
    pub num_histogram: u8,
    pub histogram: [VlcHdrHistogramBin; 15],
    pub fraction_bright_pixels: f32,
    pub tone_mapping_flag: u8,
    pub knee_point_x: f32,
    pub knee_point_y: f32,
    pub num_bezier_anchors: u8,
    pub bezier_curve_anchors: [f32; 15],
}

/// Port of `vlc_placebo_HdrMetadata` (for `PL_API_VER >= 242`).
pub fn vlc_placebo_hdr_metadata(src: &VlcVideoHdrDynamicMetadata, dst: &mut PlHdrMetadata) {
    dst.scene_max = src.maxscl;
    dst.scene_avg = src.average_maxrgb;

    if src.tone_mapping_flag != 0 {
        dst.ootf.anchors = src.bezier_curve_anchors;
        dst.ootf.num_anchors = src.num_bezier_anchors;
        dst.ootf.target_luma = src.targeted_luminance;
        dst.ootf.knee_x = src.knee_point_x;
        dst.ootf.knee_y = src.knee_point_y;
    }
}

/// Dolby Vision reshape method (`enum vlc_dovi_reshape_method_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VlcDoviReshapeMethod {
    #[default]
    Polynomial = 0,
    Mmr = 1,
}

/// Dolby Vision NLQ method (`enum vlc_dovi_nlq_method_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i8)]
pub enum VlcDoviNlqMethod {
    #[default]
    None = -1,
    LinearDz = 0,
}

/// Dolby Vision reshaping curve (`struct vlc_dovi_reshape_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcDoviReshape {
    pub num_pivots: u8,
    pub pivots: [u16; 9],
    pub mapping_idc: [VlcDoviReshapeMethod; 8],
    pub poly_order: [u8; 8],
    pub poly_coef: [[i64; 3]; 8],
    pub mmr_order: [u8; 8],
    pub mmr_constant: [i64; 8],
    pub mmr_coef: [[[i64; 7]; 3]; 8],
}

/// Dolby Vision NLQ parameters (`struct vlc_dovi_nlq_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcDoviNlq {
    pub offset_depth: u8,
    pub offset: u16,
    pub hdr_in_max: u64,
    pub dz_slope: u64,
    pub dz_threshold: u64,
}

/// Raw Dolby Vision metadata (`vlc_video_dovi_metadata_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcVideoDoviMetadata {
    pub coef_log2_denom: u8,
    pub bl_bit_depth: u8,
    pub el_bit_depth: u8,
    pub nlq_method_idc: VlcDoviNlqMethod,
    pub nonlinear_offset: [f32; 3],
    pub nonlinear_matrix: [f32; 9],
    pub linear_matrix: [f32; 9],
    pub source_min_pq: u16,
    pub source_max_pq: u16,
    pub curves: [VlcDoviReshape; 3],
    pub nlq: [VlcDoviNlq; 3],
}

/// 3x3 matrix (`pl_matrix3x3`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PlMatrix3x3 {
    pub m: [[f32; 3]; 3],
}

/// Per-component Dolby Vision reshape data (`struct pl_reshape_data`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlReshapeData {
    pub num_pivots: u8,
    pub pivots: [f32; 9],
    pub method: [VlcDoviReshapeMethod; 8],
    pub poly_coeffs: [[f32; 3]; 8],
    pub mmr_order: [u8; 8],
    pub mmr_constant: [f32; 8],
    pub mmr_coeffs: [[[f32; 7]; 3]; 8],
}

/// libplacebo Dolby Vision metadata (`struct pl_dovi_metadata`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlDoviMetadata {
    pub nonlinear_offset: [f32; 3],
    pub nonlinear: PlMatrix3x3,
    pub linear: PlMatrix3x3,
    pub comp: [PlReshapeData; 3],
}

/// libplacebo frame metadata wrapper (`struct pl_frame`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlFrame {
    pub color: PlColorSpace,
    pub repr: PlColorRepr,
}

/// HDR luminance scales for `pl_hdr_rescale`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlHdrScale {
    Pq,
    Nits,
}

/// Rescales HDR luminance between SMPTE ST 2084 PQ (`[0, 1]`) and nits (`[0, 10000]`).
pub fn pl_hdr_rescale(from: PlHdrScale, to: PlHdrScale, x: f32) -> f32 {
    const M1: f64 = 2610.0 / 16384.0;
    const M2: f64 = (2523.0 / 4096.0) * 128.0;
    const C1: f64 = 3424.0 / 4096.0;
    const C2: f64 = (2413.0 / 4096.0) * 32.0;
    const C3: f64 = (2392.0 / 4096.0) * 32.0;

    if from == to {
        return x;
    }

    let x64 = (x as f64).max(0.0);
    match (from, to) {
        (PlHdrScale::Pq, PlHdrScale::Nits) => {
            let p = x64.powf(1.0 / M2);
            let num = (p - C1).max(0.0);
            let den = C2 - C3 * p;
            if den <= 0.0 {
                10000.0
            } else {
                (10000.0 * (num / den).powf(1.0 / M1)) as f32
            }
        }
        (PlHdrScale::Nits, PlHdrScale::Pq) => {
            let y = (x64 / 10000.0).powf(M1);
            (((C1 + C2 * y) / (1.0 + C3 * y)).powf(M2)) as f32
        }
        _ => x,
    }
}

/// Port of `vlc_placebo_DoviMetadata`.
pub fn vlc_placebo_dovi_metadata(src: &VlcVideoDoviMetadata, dst: &mut PlDoviMetadata) {
    dst.nonlinear_offset = src.nonlinear_offset;
    for row in 0..3 {
        for col in 0..3 {
            dst.nonlinear.m[row][col] = src.nonlinear_matrix[row * 3 + col];
            dst.linear.m[row][col] = src.linear_matrix[row * 3 + col];
        }
    }

    let bl_denom = ((1u64 << src.bl_bit_depth.min(31)) - 1).max(1) as f32;
    let pivot_scale = 1.0_f32 / bl_denom;
    let coef_scale = 1.0_f32 / ((1u64 << src.coef_log2_denom.min(31)) as f32);

    for (csrc, cdst) in src.curves.iter().zip(dst.comp.iter_mut()) {
        let num_pivots = csrc.num_pivots as usize;
        assert!(num_pivots <= csrc.pivots.len());
        cdst.num_pivots = csrc.num_pivots;

        for i in 0..num_pivots {
            cdst.pivots[i] = pivot_scale * (csrc.pivots[i] as f32);
        }

        for i in 0..num_pivots.saturating_sub(1) {
            cdst.method[i] = csrc.mapping_idc[i];
            match csrc.mapping_idc[i] {
                VlcDoviReshapeMethod::Polynomial => {
                    for k in 0..cdst.poly_coeffs[i].len() {
                        cdst.poly_coeffs[i][k] = if k <= csrc.poly_order[i] as usize {
                            coef_scale * (csrc.poly_coef[i][k] as f32)
                        } else {
                            0.0
                        };
                    }
                }
                VlcDoviReshapeMethod::Mmr => {
                    let order = (csrc.mmr_order[i] as usize).min(cdst.mmr_coeffs[i].len());
                    cdst.mmr_order[i] = csrc.mmr_order[i];
                    cdst.mmr_constant[i] = coef_scale * (csrc.mmr_constant[i] as f32);
                    for j in 0..order {
                        for k in 0..cdst.mmr_coeffs[i][j].len() {
                            cdst.mmr_coeffs[i][j][k] =
                                coef_scale * (csrc.mmr_coef[i][j][k] as f32);
                        }
                    }
                }
            }
        }
    }
}

/// Port of `vlc_placebo_frame_DoviMetadata`.
pub fn vlc_placebo_frame_dovi_metadata(
    frame: &mut PlFrame,
    pic: &Picture,
    dst: &mut PlDoviMetadata,
) {
    let Some(src) = pic.get_dovi_ancillary() else {
        return;
    };

    vlc_placebo_dovi_metadata(src, dst);

    // The output of the Dolby Vision reshaping process is always BT.2020/PQ.
    frame.color.primaries = PlColorPrimaries::Bt2020;
    frame.color.transfer = PlColorTransfer::Pq;
    frame.repr.sys = PlColorSystem::DolbyVision;
    frame.repr.dovi = Some(dst.clone());

    // These fields are specified to always have 12-bit precision
    let scale = 1.0_f32 / ((1u32 << 12) - 1) as f32;
    frame.color.hdr.min_luma =
        pl_hdr_rescale(PlHdrScale::Pq, PlHdrScale::Nits, scale * (src.source_min_pq as f32));
    frame.color.hdr.max_luma =
        pl_hdr_rescale(PlHdrScale::Pq, PlHdrScale::Nits, scale * (src.source_max_pq as f32));
}

// ============================================================================
// Color Map Parameters (`vlc_placebo_ColorMapParams`)
// ============================================================================

/// Gamut-mapping option values from `utils.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i64)]
pub enum GamutMappingOption {
    Auto = 0,
    Clip = 1,
    Perceptual = 2,
    Relative = 3,
    Saturation = 4,
    Absolute = 5,
    Desaturate = 6,
    Darken = 7,
    Warn = 8,
    Linear = 9,
}

/// Tone-mapping option values from `utils.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i64)]
pub enum TonemapOption {
    Auto = 0,
    Clip = 1,
    Bt2390 = 2,
    Reinhard = 3,
    Mobius = 4,
    Hable = 5,
    Gamma = 6,
    Linear = 7,
    Bt2446a = 8,
    Spline = 9,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlGamutMapFunction {
    Clip,
    Perceptual,
    Relative,
    Saturation,
    Absolute,
    Desaturate,
    Darken,
    Highlight,
    Linear,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlToneMapFunction {
    Clip,
    Bt2390,
    Reinhard,
    Mobius,
    Hable,
    Gamma,
    Linear,
    Bt2446a,
    Spline,
}

/// `struct pl_color_map_params` subset configured by `vlc_placebo_ColorMapParams`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PlColorMapParams {
    pub gamut_mapping: Option<PlGamutMapFunction>,
    pub tone_mapping_function: Option<PlToneMapFunction>,
    pub tone_mapping_param: f32,
    pub inverse_tone_mapping: bool,
}

/// Port of `vlc_placebo_ColorMapParams`.
pub fn vlc_placebo_color_map_params(
    obj: &dyn VlcObjectVars,
    prefix: &str,
    params: &mut PlColorMapParams,
) {
    *params = PlColorMapParams::default();

    let gamut_opt = format!("{prefix}-gamut-mapping");
    params.gamut_mapping = match obj.inherit_integer(&gamut_opt) {
        1 => Some(PlGamutMapFunction::Clip),
        2 => Some(PlGamutMapFunction::Perceptual),
        3 => Some(PlGamutMapFunction::Relative),
        4 => Some(PlGamutMapFunction::Saturation),
        5 => Some(PlGamutMapFunction::Absolute),
        6 => Some(PlGamutMapFunction::Desaturate),
        7 => Some(PlGamutMapFunction::Darken),
        8 => Some(PlGamutMapFunction::Highlight),
        9 => Some(PlGamutMapFunction::Linear),
        _ => None, // GAMUT_AUTO or unknown
    };

    let tonemap_opt = format!("{prefix}-tone-mapping-function");
    params.tone_mapping_function = match obj.inherit_integer(&tonemap_opt) {
        1 => Some(PlToneMapFunction::Clip),
        2 => Some(PlToneMapFunction::Bt2390),
        3 => Some(PlToneMapFunction::Reinhard),
        4 => Some(PlToneMapFunction::Mobius),
        5 => Some(PlToneMapFunction::Hable),
        6 => Some(PlToneMapFunction::Gamma),
        7 => Some(PlToneMapFunction::Linear),
        8 => Some(PlToneMapFunction::Bt2446a),
        9 => Some(PlToneMapFunction::Spline),
        _ => None, // TONEMAP_AUTO or unknown
    };

    let param_opt = format!("{prefix}-tone-mapping-param");
    params.tone_mapping_param = obj.inherit_float(&param_opt);

    let inv_opt = format!("{prefix}-inverse-tone-mapping");
    params.inverse_tone_mapping = obj.inherit_bool(&inv_opt);
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    struct MockGpu {
        max_components: usize,
        allow_float: bool,
    }

    impl PlGpu for MockGpu {
        fn plane_find_fmt(&self, data: &PlPlaneData) -> bool {
            let comps = data.component_size.iter().filter(|&&b| b > 0).count();
            if comps == 0 || comps > self.max_components {
                return false;
            }
            if data.fmt_type == PlFmtType::Float && !self.allow_float {
                return false;
            }
            true
        }
    }

    #[test]
    fn test_plane_data_and_exceptions() {
        let pic = Picture {
            format: VideoFormat {
                i_chroma: VLC_CODEC_I420,
                i_visible_width: 1920,
                i_visible_height: 1080,
                i_x_offset: 4,
                i_y_offset: 2,
                ..VideoFormat::default()
            },
            planes: vec![
                Plane { pitch: 1920, pixel_pitch: 1, ..Plane::default() },
                Plane { pitch: 960, pixel_pitch: 1, ..Plane::default() },
                Plane { pitch: 960, pixel_pitch: 1, ..Plane::default() },
            ],
            ancillaries: HashMap::new(),
        };

        let mut data: [PlPlaneData; 4] = Default::default();
        let n = vlc_placebo_plane_data(&pic, &mut data);
        assert_eq!(n, 3);
        assert_eq!(data[0].width, 1920);
        assert_eq!(data[0].height, 1080);
        assert_eq!(data[1].width, 960);
        assert_eq!(data[1].height, 540);
        assert_eq!(data[1].component_map[0], 1);
        assert_eq!(data[2].component_map[0], 2);
        assert_eq!(data[0].pixels_offset, 2 * 1920 + 4);
        assert_eq!(data[1].pixels_offset, 960 + 2);

        // Verify packed exceptions (RGB565LE and BGR233)
        let mut planes = [PlPlane::default(); 4];
        let fmt_gbr = VideoFormat { i_chroma: VLC_CODEC_GBR_PLANAR, ..VideoFormat::default() };
        assert_eq!(vlc_placebo_plane_components(&fmt_gbr, &mut planes), 3);
        assert_eq!(planes[0].component_mapping[0], 1);
        assert_eq!(planes[1].component_mapping[0], 2);
        assert_eq!(planes[2].component_mapping[0], 0);

        let gpu = MockGpu { max_components: 4, allow_float: false };
        assert!(vlc_placebo_format_supported(&gpu, VLC_CODEC_I420));
        assert!(vlc_placebo_format_supported(&gpu, VLC_CODEC_BGR233));
        assert!(!vlc_placebo_format_supported(&gpu, VLC_CODEC_FL32));
        assert!(!vlc_placebo_format_supported(&gpu, VlcFourcc::from_bytes(*b"NONE")));
    }

    #[test]
    fn test_color_space_and_repr() {
        let mut fmt = VideoFormat {
            i_chroma: VLC_CODEC_NV12,
            primaries: VideoColorPrimaries::Bt2020,
            transfer: VideoTransferFunc::SmpteSt2084,
            space: VideoColorSpace::Bt2020,
            color_range: VideoColorRange::Limited,
            chroma_location: VideoChromaLocation::TopLeft,
            mastering: VideoMasteringMetadata {
                primaries: [8500, 39850, 6550, 2300, 35400, 14600],
                white_point: [15635, 16450],
                max_luminance: 10_000_000,
                min_luminance: 500,
            },
            lighting: VideoLightingMetadata { max_cll: 1000, max_fall: 400 },
            ..VideoFormat::default()
        };

        let cs = vlc_placebo_color_space(&fmt);
        assert_eq!(cs.primaries, PlColorPrimaries::Bt2020);
        assert_eq!(cs.transfer, PlColorTransfer::Pq);
        assert!((cs.hdr.max_luma - 1000.0).abs() < 1e-4);
        assert!((cs.hdr.min_luma - 0.05).abs() < 1e-5);
        assert_eq!(cs.hdr.max_cll, 1000.0);
        assert_eq!(cs.hdr.max_fall, 400.0);

        let repr = vlc_placebo_color_repr(&fmt).expect("NV12 supported");
        assert_eq!(repr.sys, PlColorSystem::Bt2020Nc);
        assert_eq!(repr.levels, PlColorLevels::Tv);
        assert_eq!(repr.bits.sample_depth, 8);
        assert_eq!(repr.bits.color_depth, 8);
        assert_eq!(vlc_placebo_chroma_loc(&fmt), PlChromaLocation::TopLeft);

        fmt.i_chroma = VLC_CODEC_RGBA;
        fmt.color_range = VideoColorRange::Full;
        let rgb_repr = vlc_placebo_color_repr(&fmt).expect("RGBA supported");
        assert_eq!(rgb_repr.sys, PlColorSystem::Rgb);
        assert_eq!(rgb_repr.levels, PlColorLevels::Pc);
    }

    #[test]
    fn test_hdr_and_dovi_metadata() {
        let mut hdr = PlHdrMetadata::default();
        let src_hdr = VlcVideoHdrDynamicMetadata {
            maxscl: [0.4, 0.5, 0.6],
            average_maxrgb: 0.25,
            tone_mapping_flag: 1,
            targeted_luminance: 400.0,
            knee_point_x: 0.1,
            knee_point_y: 0.2,
            num_bezier_anchors: 3,
            bezier_curve_anchors: [0.1, 0.5, 0.9, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            ..VlcVideoHdrDynamicMetadata::default()
        };
        vlc_placebo_hdr_metadata(&src_hdr, &mut hdr);
        assert_eq!(hdr.scene_max, [0.4, 0.5, 0.6]);
        assert_eq!(hdr.scene_avg, 0.25);
        assert_eq!(hdr.ootf.num_anchors, 3);
        assert_eq!(hdr.ootf.target_luma, 400.0);

        let mut dovi = VlcVideoDoviMetadata {
            coef_log2_denom: 10,
            bl_bit_depth: 10,
            source_min_pq: 62,   // ~0.05 nits
            source_max_pq: 3079, // ~1000 nits
            nonlinear_offset: [0.5, 0.5, 0.5],
            ..VlcVideoDoviMetadata::default()
        };
        dovi.curves[0].num_pivots = 2;
        dovi.curves[0].pivots[0] = 0;
        dovi.curves[0].pivots[1] = 1023;
        dovi.curves[0].mapping_idc[0] = VlcDoviReshapeMethod::Polynomial;
        dovi.curves[0].poly_order[0] = 1;
        dovi.curves[0].poly_coef[0][0] = 512;
        dovi.curves[0].poly_coef[0][1] = 1024;
        dovi.curves[0].poly_coef[0][2] = 9999;

        let mut pic = Picture::default();
        pic.ancillaries.insert(VLC_ANCILLARY_ID_DOVI, PictureAncillary::Dovi(dovi));

        let mut frame = PlFrame::default();
        let mut dst_dovi = PlDoviMetadata::default();
        vlc_placebo_frame_dovi_metadata(&mut frame, &pic, &mut dst_dovi);

        assert_eq!(frame.color.primaries, PlColorPrimaries::Bt2020);
        assert_eq!(frame.color.transfer, PlColorTransfer::Pq);
        assert_eq!(frame.repr.sys, PlColorSystem::DolbyVision);
        assert!(frame.repr.dovi.is_some());
        assert!((dst_dovi.comp[0].pivots[1] - 1.0).abs() < 1e-6);
        assert!((dst_dovi.comp[0].poly_coeffs[0][0] - 0.5).abs() < 1e-6);
        assert!((dst_dovi.comp[0].poly_coeffs[0][1] - 1.0).abs() < 1e-6);
        assert_eq!(dst_dovi.comp[0].poly_coeffs[0][2], 0.0);
        assert!(frame.color.hdr.max_luma > 900.0 && frame.color.hdr.max_luma < 1100.0);
    }

    #[test]
    fn test_log_and_color_map_params() {
        let mut store = VlcObjectStore::default();
        store.vars.insert("verbose".to_owned(), VlcValue::Int(3));
        store.vars.insert("pl-gamut-mapping".to_owned(), VlcValue::Int(GamutMappingOption::Perceptual as i64));
        store.vars.insert("pl-tone-mapping-function".to_owned(), VlcValue::Int(TonemapOption::Bt2390 as i64));
        store.vars.insert("pl-tone-mapping-param".to_owned(), VlcValue::Float(1.25));
        store.vars.insert("pl-inverse-tone-mapping".to_owned(), VlcValue::Bool(true));

        let mut log = vlc_placebo_create_log(&store);
        assert_eq!(log.params.log_level, PlLogLevel::Debug);
        log.log(PlLogLevel::Err, "shader fail");
        log.log(PlLogLevel::Debug, "trace detail");
        assert_eq!(log.entries.len(), 2);
        assert_eq!(log.entries[0].0, VlcLogLevel::Err);
        assert_eq!(log.entries[1].0, VlcLogLevel::Dbg);

        let mut params = PlColorMapParams::default();
        vlc_placebo_color_map_params(&store, "pl", &mut params);
        assert_eq!(params.gamut_mapping, Some(PlGamutMapFunction::Perceptual));
        assert_eq!(params.tone_mapping_function, Some(PlToneMapFunction::Bt2390));
        assert_eq!(params.tone_mapping_param, 1.25);
        assert!(params.inverse_tone_mapping);
    }
}
