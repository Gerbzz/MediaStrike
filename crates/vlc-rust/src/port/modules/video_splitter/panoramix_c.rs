//! Pure-Rust port of `videolan/vlc` `modules/video_splitter/panoramix.c`.
//!
//! Panoramix: wall panoramic video splitter with edge blending and gamma/crush
//! attenuation across overlapping projector/monitor regions.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/video_splitter/panoramix.c`
//! - Copyright (C) 2000, 2001, 2002, 2003 VideoLAN
//! - Authors: Cedric Cocquebert <cedric.cocquebert@supelec.fr>,
//!   based on Samuel Hocevar <sam@zoy.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Maximum number of rows supported by the Panoramix wall splitter (`ROW_MAX`).
pub const ROW_MAX: usize = 15;
/// Maximum number of columns supported by the Panoramix wall splitter (`COL_MAX`).
pub const COL_MAX: usize = 15;
/// Maximum number of planes in a VLC picture (`VOUT_MAX_PLANES`).
pub const VOUT_MAX_PLANES: usize = 5;
/// Fixed-point blending LUT resolution (`ACCURACY`).
pub const ACCURACY: usize = 1000;
/// Configuration option prefix (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "panoramix-";

/// Module metadata matching the upstream `vlc_module_begin()` descriptor.
pub const MODULE_NAME: &str = "panoramix";
pub const MODULE_SHORTNAME: &str = "Panoramix";
pub const MODULE_DESCRIPTION: &str = "Panoramix: wall with overlap video filter";
pub const MODULE_HELP: &str = "Split the video in multiple windows to display on a wall of screens";
pub const MODULE_CAPABILITY: &str = "video splitter";

/// Supported filter option names (`ppsz_filter_options`).
pub const FILTER_OPTIONS: &[&str] = &[
    "cols",
    "rows",
    "bz-length",
    "bz-height",
    "attenuate",
    "bz-begin",
    "bz-middle",
    "bz-end",
    "bz-middle-pos",
    "bz-gamma-red",
    "bz-gamma-green",
    "bz-gamma-blue",
    "bz-blackcrush-red",
    "bz-blackcrush-green",
    "bz-blackcrush-blue",
    "bz-whitecrush-red",
    "bz-whitecrush-green",
    "bz-whitecrush-blue",
    "bz-blacklevel-red",
    "bz-blacklevel-green",
    "bz-blacklevel-blue",
    "bz-whitelevel-red",
    "bz-whitelevel-green",
    "bz-whitelevel-blue",
    "active",
];

// Upstream planar YUV fourccs from `vlc_fourcc.h`.
pub const VLC_CODEC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_I440: VlcFourcc = VlcFourcc::from_bytes(*b"I440");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");

/// Clips an integer blending index to `[0, ACCURACY]` (`clip_accuracy`).
#[inline]
pub fn clip_accuracy(a: i32) -> i32 {
    if a > ACCURACY as i32 {
        ACCURACY as i32
    } else if a < 0 {
        0
    } else {
        a
    }
}

/// Clips a floating-point unit factor to `[0.0, 1.0]` (`clip_unit`).
#[inline]
pub fn clip_unit(f: f32) -> f32 {
    if f < 0.0 {
        0.0
    } else if f > 1.0 {
        1.0
    } else {
        f
    }
}

/// Per-plane gamma and crush calibration (`panoramix_gamma_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct PanoramixGamma {
    pub f_black_crush: f32,
    pub f_black_level: f32,
    pub f_white_crush: f32,
    pub f_white_level: f32,
    pub f_gamma: f32,
}

impl Default for PanoramixGamma {
    fn default() -> Self {
        Self {
            f_black_crush: 140.0 / 255.0,
            f_black_level: 150.0 / 255.0,
            f_white_crush: 200.0 / 255.0,
            f_white_level: 0.0 / 255.0,
            f_gamma: 1.0,
        }
    }
}

/// Computes the gamma correction factor in `[0.0, 1.0]` for a normalized
/// pixel intensity (`GammaFactor`).
pub fn gamma_factor(g: &PanoramixGamma, f_value: f32) -> f64 {
    if f_value <= g.f_black_crush {
        let f_input = f_value * g.f_black_level / g.f_black_crush + (1.0 - g.f_black_level);
        (f_input as f64).powf(1.0 / (g.f_gamma as f64))
    } else if f_value >= g.f_white_crush {
        let f_input = (f_value * (1.0 - (g.f_white_level + 1.0))
            + (g.f_white_level + 1.0) * g.f_white_crush
            - 1.0)
            / (g.f_white_crush - 1.0);
        (f_input as f64).powf(1.0 / (g.f_gamma as f64))
    } else {
        1.0
    }
}

/// Directional edge extents in pixels (used for `black` and `attenuate` regions).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PanoramixEdge {
    pub i_left: i32,
    pub i_right: i32,
    pub i_top: i32,
    pub i_bottom: i32,
}

/// Per-output border and blend filter geometry (`panoramix_filter_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PanoramixFilter {
    pub black: PanoramixEdge,
    pub attenuate: PanoramixEdge,
}

/// Layout and cropping parameters for one output tile (`panoramix_output_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PanoramixOutput {
    pub b_active: bool,
    pub i_output: usize,
    pub i_width: i32,
    pub i_height: i32,
    pub i_src_x: i32,
    pub i_src_y: i32,
    pub i_src_width: i32,
    pub i_src_height: i32,
    pub filter: PanoramixFilter,
}

/// Planar chroma descriptor (`panoramix_chroma_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PanoramixChroma {
    pub i_chroma: VlcFourcc,
    pub pi_div_w: [i32; VOUT_MAX_PLANES],
    pub pi_div_h: [i32; VOUT_MAX_PLANES],
    pub pi_black: [i32; VOUT_MAX_PLANES],
    pub b_planar: bool,
}

/// Supported planar YUV chromas (`p_chroma_array`).
pub const CHROMA_ARRAY: &[PanoramixChroma] = &[
    PanoramixChroma {
        i_chroma: VLC_CODEC_I410,
        pi_div_w: [1, 4, 4, 0, 0],
        pi_div_h: [1, 1, 1, 0, 0],
        pi_black: [0, 128, 128, 0, 0],
        b_planar: true,
    },
    PanoramixChroma {
        i_chroma: VLC_CODEC_I411,
        pi_div_w: [1, 4, 4, 0, 0],
        pi_div_h: [1, 4, 4, 0, 0],
        pi_black: [0, 128, 128, 0, 0],
        b_planar: true,
    },
    PanoramixChroma {
        i_chroma: VLC_CODEC_YV12,
        pi_div_w: [1, 2, 2, 0, 0],
        pi_div_h: [1, 2, 2, 0, 0],
        pi_black: [0, 128, 128, 0, 0],
        b_planar: true,
    },
    PanoramixChroma {
        i_chroma: VLC_CODEC_I420,
        pi_div_w: [1, 2, 2, 0, 0],
        pi_div_h: [1, 2, 2, 0, 0],
        pi_black: [0, 128, 128, 0, 0],
        b_planar: true,
    },
    PanoramixChroma {
        i_chroma: VLC_CODEC_I422,
        pi_div_w: [1, 2, 2, 0, 0],
        pi_div_h: [1, 1, 1, 0, 0],
        pi_black: [0, 128, 128, 0, 0],
        b_planar: true,
    },
    PanoramixChroma {
        i_chroma: VLC_CODEC_I440,
        pi_div_w: [1, 1, 1, 0, 0],
        pi_div_h: [1, 2, 2, 0, 0],
        pi_black: [0, 128, 128, 0, 0],
        b_planar: true,
    },
    PanoramixChroma {
        i_chroma: VLC_CODEC_I444,
        pi_div_w: [1, 1, 1, 0, 0],
        pi_div_h: [1, 1, 1, 0, 0],
        pi_black: [0, 128, 128, 0, 0],
        b_planar: true,
    },
];

/// Looks up the chroma descriptor for `fourcc`.
pub fn find_chroma(fourcc: VlcFourcc) -> Option<&'static PanoramixChroma> {
    CHROMA_ARRAY.iter().find(|c| c.i_chroma == fourcc)
}

/// Video format description corresponding to VLC's `video_format_t` subset used by splitters.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
}

/// One output format descriptor (`video_splitter_output_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoSplitterOutput {
    pub fmt: VideoFormat,
    pub psz_module: Option<String>,
}

/// Planar pixel buffer corresponding to `plane_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub i_lines: i32,
    pub i_pitch: i32,
    pub i_pixel_pitch: i32,
    pub i_visible_lines: i32,
    pub i_visible_pitch: i32,
}

/// Planar picture container corresponding to `picture_t`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub date: VlcTick,
    pub b_force: bool,
    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub i_nb_fields: u32,
    pub meta: VlcMeta,
}

impl Picture {
    /// Allocates a new planar `Picture` sized according to `fmt` and `chroma`.
    pub fn new_from_format(fmt: &VideoFormat, chroma: &PanoramixChroma) -> VlcResult<Self> {
        let mut planes = Vec::new();
        for plane_idx in 0..VOUT_MAX_PLANES {
            let div_w = chroma.pi_div_w[plane_idx];
            let div_h = chroma.pi_div_h[plane_idx];
            if div_w <= 0 || div_h <= 0 {
                break;
            }
            let w = (fmt.i_width as i32) / div_w;
            let h = (fmt.i_height as i32) / div_h;
            if w < 0 || h < 0 {
                return Err(VlcError::InvalidArg("negative plane dimensions".into()));
            }
            let size = (w as usize)
                .checked_mul(h as usize)
                .ok_or(VlcError::NoMem)?;
            planes.push(Plane {
                pixels: vec![0u8; size],
                i_lines: h,
                i_pitch: w,
                i_pixel_pitch: 1,
                i_visible_lines: (fmt.i_visible_height as i32) / div_h,
                i_visible_pitch: (fmt.i_visible_width as i32) / div_w,
            });
        }
        Ok(Self {
            format: *fmt,
            planes,
            date: VLC_TICK_INVALID,
            b_force: false,
            b_progressive: false,
            b_top_field_first: false,
            i_nb_fields: 2,
            meta: VlcMeta::new(),
        })
    }

    /// Copies timing and metadata properties from `src` (`picture_CopyProperties`).
    pub fn copy_properties(&mut self, src: &Self) {
        self.date = src.date;
        self.b_force = src.b_force;
        self.b_progressive = src.b_progressive;
        self.b_top_field_first = src.b_top_field_first;
        self.i_nb_fields = src.i_nb_fields;
        self.meta = src.meta.clone();
    }
}

/// Mouse event (`vlc_window_mouse_event_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WindowMouseEvent {
    pub x: i32,
    pub y: i32,
    pub button_mask: u32,
    pub event_type: i32,
}

/// Optional display geometry hint for OS-independent grid autodetection.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MonitorTopology {
    pub monitor_count: u32,
    /// Optional virtual desktop width/height & primary screen width/height (Windows heuristic).
    pub virtual_screen: Option<(u32, u32)>,
    pub primary_screen: Option<(u32, u32)>,
}

/// All `panoramix-*` configuration parameters with upstream defaults.
#[derive(Debug, Clone, PartialEq)]
pub struct PanoramixConfig {
    pub cols: i32,
    pub rows: i32,
    pub bz_length: u32,
    pub bz_height: u32,
    pub attenuate: bool,
    pub bz_begin: u32,
    pub bz_middle: u32,
    pub bz_end: u32,
    pub bz_middle_pos: u32,
    pub bz_gamma_red: f32,
    pub bz_gamma_green: f32,
    pub bz_gamma_blue: f32,
    pub bz_blackcrush_red: u8,
    pub bz_blackcrush_green: u8,
    pub bz_blackcrush_blue: u8,
    pub bz_whitecrush_red: u8,
    pub bz_whitecrush_green: u8,
    pub bz_whitecrush_blue: u8,
    pub bz_blacklevel_red: u8,
    pub bz_blacklevel_green: u8,
    pub bz_blacklevel_blue: u8,
    pub bz_whitelevel_red: u8,
    pub bz_whitelevel_green: u8,
    pub bz_whitelevel_blue: u8,
    pub active: Option<String>,
    pub monitor_topology: Option<MonitorTopology>,
}

impl Default for PanoramixConfig {
    fn default() -> Self {
        Self {
            cols: -1,
            rows: -1,
            bz_length: 100,
            bz_height: 100,
            attenuate: true,
            bz_begin: 0,
            bz_middle: 50,
            bz_end: 100,
            bz_middle_pos: 50,
            bz_gamma_red: 1.0,
            bz_gamma_green: 1.0,
            bz_gamma_blue: 1.0,
            bz_blackcrush_red: 140,
            bz_blackcrush_green: 140,
            bz_blackcrush_blue: 140,
            bz_whitecrush_red: 200,
            bz_whitecrush_green: 200,
            bz_whitecrush_blue: 200,
            bz_blacklevel_red: 150,
            bz_blacklevel_green: 150,
            bz_blacklevel_blue: 150,
            bz_whitelevel_red: 0,
            bz_whitelevel_green: 0,
            bz_whitelevel_blue: 0,
            active: None,
            monitor_topology: None,
        }
    }
}

impl PanoramixConfig {
    /// Applies a single `VlcValue` option (accepts names with or without `panoramix-` prefix).
    pub fn set_option(&mut self, key: &str, value: &VlcValue) -> VlcResult<()> {
        let name = key.strip_prefix(CFG_PREFIX).unwrap_or(key);
        match name {
            "cols" => self.cols = as_i64(value)?.clamp(-1, COL_MAX as i64) as i32,
            "rows" => self.rows = as_i64(value)?.clamp(-1, ROW_MAX as i64) as i32,
            "bz-length" => self.bz_length = as_i64(value)?.clamp(0, 100) as u32,
            "bz-height" => self.bz_height = as_i64(value)?.clamp(0, 100) as u32,
            "attenuate" => {
                self.attenuate = match value {
                    VlcValue::Bool(b) => *b,
                    VlcValue::Int(i) => *i != 0,
                    _ => return Err(VlcError::BadVar),
                };
            }
            "bz-begin" => self.bz_begin = as_i64(value)?.clamp(0, 100) as u32,
            "bz-middle" => self.bz_middle = as_i64(value)?.clamp(0, 100) as u32,
            "bz-end" => self.bz_end = as_i64(value)?.clamp(0, 100) as u32,
            "bz-middle-pos" => self.bz_middle_pos = as_i64(value)?.clamp(1, 99) as u32,
            "bz-gamma-red" => self.bz_gamma_red = as_f32(value)?.clamp(0.0, 5.0),
            "bz-gamma-green" => self.bz_gamma_green = as_f32(value)?.clamp(0.0, 5.0),
            "bz-gamma-blue" => self.bz_gamma_blue = as_f32(value)?.clamp(0.0, 5.0),
            "bz-blackcrush-red" => self.bz_blackcrush_red = as_i64(value)?.clamp(0, 255) as u8,
            "bz-blackcrush-green" => self.bz_blackcrush_green = as_i64(value)?.clamp(0, 255) as u8,
            "bz-blackcrush-blue" => self.bz_blackcrush_blue = as_i64(value)?.clamp(0, 255) as u8,
            "bz-whitecrush-red" => self.bz_whitecrush_red = as_i64(value)?.clamp(0, 255) as u8,
            "bz-whitecrush-green" => self.bz_whitecrush_green = as_i64(value)?.clamp(0, 255) as u8,
            "bz-whitecrush-blue" => self.bz_whitecrush_blue = as_i64(value)?.clamp(0, 255) as u8,
            "bz-blacklevel-red" => self.bz_blacklevel_red = as_i64(value)?.clamp(0, 255) as u8,
            "bz-blacklevel-green" => self.bz_blacklevel_green = as_i64(value)?.clamp(0, 255) as u8,
            "bz-blacklevel-blue" => self.bz_blacklevel_blue = as_i64(value)?.clamp(0, 255) as u8,
            "bz-whitelevel-red" => self.bz_whitelevel_red = as_i64(value)?.clamp(0, 255) as u8,
            "bz-whitelevel-green" => self.bz_whitelevel_green = as_i64(value)?.clamp(0, 255) as u8,
            "bz-whitelevel-blue" => self.bz_whitelevel_blue = as_i64(value)?.clamp(0, 255) as u8,
            "active" => {
                self.active = match value {
                    VlcValue::String(s) => Some(s.clone()),
                    VlcValue::Void => None,
                    _ => return Err(VlcError::BadVar),
                };
            }
            _ => return Err(VlcError::NoVar),
        }
        Ok(())
    }

    /// Builds a configuration from `(name, VlcValue)` option pairs.
    pub fn from_options<'a, I>(options: I) -> VlcResult<Self>
    where
        I: IntoIterator<Item = (&'a str, &'a VlcValue)>,
    {
        let mut cfg = Self::default();
        for (k, v) in options {
            cfg.set_option(k, v)?;
        }
        Ok(cfg)
    }
}

fn as_i64(value: &VlcValue) -> VlcResult<i64> {
    match value {
        VlcValue::Int(i) => Ok(*i),
        VlcValue::Float(f) => Ok(*f as i64),
        VlcValue::Bool(b) => Ok(if *b { 1 } else { 0 }),
        _ => Err(VlcError::BadVar),
    }
}

fn as_f32(value: &VlcValue) -> VlcResult<f32> {
    match value {
        VlcValue::Float(f) => Ok(*f),
        VlcValue::Int(i) => Ok(*i as f32),
        _ => Err(VlcError::BadVar),
    }
}

/// C `atoi`-compatible decimal parser for comma-separated `active` entries.
fn parse_c_atoi(s: &str) -> i32 {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    let mut sign: i64 = 1;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        if bytes[i] == b'-' {
            sign = -1;
        }
        i += 1;
    }
    let mut acc: i64 = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        acc = acc.saturating_mul(10).saturating_add((bytes[i] - b'0') as i64);
        i += 1;
    }
    (sign * acc).clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// Parses the `panoramix-active` comma-separated window index list into `[bool; COL_MAX * ROW_MAX]`.
pub fn parse_active_windows(active: Option<&str>) -> [bool; COL_MAX * ROW_MAX] {
    let mut pb_active = [active.is_none(); COL_MAX * ROW_MAX];
    if let Some(s) = active {
        if !s.is_empty() {
            for tok in s.split(',') {
                let idx = parse_c_atoi(tok);
                if idx >= 0 && (idx as usize) < COL_MAX * ROW_MAX {
                    pb_active[idx as usize] = true;
                }
            }
        }
    }
    pb_active
}

/// Resolves grid dimensions when `cols < 0 || rows < 0` using the upstream monitor heuristics
/// and `2x1` fallback.
pub fn autodetect_grid(
    cols: i32,
    rows: i32,
    topology: Option<MonitorTopology>,
) -> (i32, i32) {
    let mut out_col = cols;
    let mut out_row = rows;

    if out_col < 0 || out_row < 0 {
        if let Some(topo) = topology {
            if topo.monitor_count > 1 {
                if let (Some((vw, vh)), Some((sw, sh))) =
                    (topo.virtual_screen, topo.primary_screen)
                {
                    if sw > 0 && sh > 0 {
                        let c = (vw / sw) as i32;
                        let r = (vh / sh) as i32;
                        if c * r == topo.monitor_count as i32 {
                            out_col = c;
                            out_row = r;
                        } else {
                            out_col = topo.monitor_count as i32;
                            out_row = 1;
                        }
                    } else {
                        out_col = topo.monitor_count as i32;
                        out_row = 1;
                    }
                } else {
                    // Closest-to-square factorization (upstream CountMonitors heuristic).
                    let mut w = 1u32;
                    while (topo.monitor_count / w) >= w {
                        if topo.monitor_count % w == 0 {
                            out_row = w as i32;
                            out_col = (topo.monitor_count / w) as i32;
                        }
                        w += 1;
                    }
                }
            }
        }

        if out_row < 0 {
            out_row = 1;
        }
        if out_col < 0 {
            out_col = 2;
        }
    }

    (
        out_col.clamp(1, COL_MAX as i32),
        out_row.clamp(1, ROW_MAX as i32),
    )
}

/// Computes the full `COL_MAX x ROW_MAX` tile layout (`Configuration`).
/// Returns the number of active output tiles.
#[allow(clippy::too_many_arguments)]
pub fn compute_configuration(
    pp_output: &mut [[PanoramixOutput; ROW_MAX]; COL_MAX],
    i_col: i32,
    i_row: i32,
    i_src_width: i32,
    i_src_height: i32,
    i_half_w: i32,
    i_half_h: i32,
    b_attenuate: bool,
    pb_active: &[bool; COL_MAX * ROW_MAX],
) -> usize {
    const B_OVERLAP: bool = true;

    let mut i_output = 0usize;
    let mut i_src_y = 0i32;

    for y in 0..i_row {
        let b_row_first = y == 0;
        let b_row_last = y == i_row - 1;

        let mut i_win_height = (i_src_height / i_row) & !1;
        if b_row_last {
            i_win_height = i_src_height - y * i_win_height;
        }

        let mut i_src_x = 0i32;
        for x in 0..i_col {
            let b_col_first = x == 0;
            let b_col_last = x == i_col - 1;

            let mut i_win_width = (i_src_width / i_col) & !1;
            if b_col_last {
                i_win_width = i_src_width - x * i_win_width;
            }

            let mut cfg = PanoramixFilter::default();
            if B_OVERLAP && b_attenuate {
                if i_col > 2 {
                    if b_col_first {
                        cfg.black.i_left = i_half_w;
                    }
                    if b_col_last {
                        cfg.black.i_right = i_half_w;
                    }
                }
                if i_row > 2 {
                    if b_row_first {
                        cfg.black.i_top = i_half_h;
                    }
                    if b_row_last {
                        cfg.black.i_bottom = i_half_h;
                    }
                }
                if !b_col_first {
                    cfg.attenuate.i_left = 2 * i_half_w;
                }
                if !b_col_last {
                    cfg.attenuate.i_right = 2 * i_half_w;
                }
                if !b_row_first {
                    cfg.attenuate.i_top = 2 * i_half_h;
                }
                if !b_row_last {
                    cfg.attenuate.i_bottom = 2 * i_half_h;
                }
            }

            let out = &mut pp_output[x as usize][y as usize];
            out.i_src_x = i_src_x - cfg.attenuate.i_left / 2;
            out.i_src_y = i_src_y - cfg.attenuate.i_top / 2;
            out.i_src_width = i_win_width + cfg.attenuate.i_left / 2 + cfg.attenuate.i_right / 2;
            out.i_src_height = i_win_height + cfg.attenuate.i_top / 2 + cfg.attenuate.i_bottom / 2;
            out.filter = cfg;
            out.i_width = cfg.black.i_left + out.i_src_width + cfg.black.i_right;
            out.i_height = cfg.black.i_top + out.i_src_height + cfg.black.i_bottom;

            let active_idx = (y * i_col + x) as usize;
            out.b_active = pb_active[active_idx] && out.i_width > 0 && out.i_height > 0;
            if out.b_active {
                out.i_output = i_output;
                i_output += 1;
            }

            i_src_x += i_win_width;
        }
        i_src_y += i_win_height;
    }

    i_output
}

/// Filters and edge-blends a single planar video plane (`FilterPlanar`).
#[allow(clippy::too_many_arguments)]
pub fn filter_planar(
    p_out: &mut [u8],
    i_out_pitch: usize,
    p_in: &[u8],
    i_in_start: usize,
    i_in_pitch: usize,
    i_copy_pitch: usize,
    i_copy_lines: usize,
    i_pixel_black: u8,
    p_cfg: &PanoramixFilter,
    p_lut: &[[u8; 256]],
    lambdav: &[Vec<i32>; 2],
    lambdah: &[Vec<i32>; 2],
) -> VlcResult<()> {
    let black_left = p_cfg.black.i_left.max(0) as usize;
    let black_right = p_cfg.black.i_right.max(0) as usize;
    let black_top = p_cfg.black.i_top.max(0) as usize;
    let black_bottom = p_cfg.black.i_bottom.max(0) as usize;

    let att_left = p_cfg.attenuate.i_left.max(0) as usize;
    let att_right = p_cfg.attenuate.i_right.max(0) as usize;
    let att_top = p_cfg.attenuate.i_top.max(0) as usize;
    let att_bottom = p_cfg.attenuate.i_bottom.max(0) as usize;

    if (black_left > 0 && att_left > 0)
        || (black_right > 0 && att_right > 0)
        || (black_top > 0 && att_top > 0)
        || (black_bottom > 0 && att_bottom > 0)
    {
        return Err(VlcError::InvalidArg(
            "black border and attenuation cannot both be active on the same edge".into(),
        ));
    }
    if i_copy_pitch < att_left + att_right {
        return Err(VlcError::InvalidArg(
            "copy pitch smaller than horizontal attenuation width".into(),
        ));
    }

    let i_out_width = black_left + i_copy_pitch + black_right;
    let total_out_lines = black_top + i_copy_lines + black_bottom;
    if i_out_width > i_out_pitch {
        return Err(VlcError::InvalidArg("output pitch too small".into()));
    }
    if total_out_lines > 0 && p_out.len() < (total_out_lines - 1) * i_out_pitch + i_out_width {
        return Err(VlcError::InvalidArg("output buffer too small".into()));
    }
    if i_copy_lines > 0 && p_in.len() < i_in_start + (i_copy_lines - 1) * i_in_pitch + i_copy_pitch
    {
        return Err(VlcError::InvalidArg("input buffer too small".into()));
    }
    if att_left > lambdav[0].len()
        || att_right > lambdav[1].len()
        || att_top > lambdah[0].len()
        || att_bottom > lambdah[1].len()
    {
        return Err(VlcError::InvalidArg("attenuation exceeds lambda table length".into()));
    }

    let mut out_offset = 0usize;
    let mut in_offset = i_in_start;

    // Top black border
    for _ in 0..black_top {
        p_out[out_offset..out_offset + i_out_width].fill(i_pixel_black);
        out_offset += i_out_pitch;
    }

    let i_unmodified_width = i_copy_pitch - att_left - att_right;

    for y in 0..i_copy_lines {
        let mut dst_pos = out_offset;
        let mut src_pos = in_offset;

        // Black border on the left
        if black_left > 0 {
            p_out[dst_pos..dst_pos + black_left].fill(i_pixel_black);
            dst_pos += black_left;
        }

        // Attenuated video on the left
        for i in 0..att_left {
            let lambda = lambdav[0][i] as usize;
            let px = p_in[src_pos + i] as usize;
            p_out[dst_pos + i] = p_lut[lambda][px];
        }
        dst_pos += att_left;
        src_pos += att_left;

        // Unmodified video
        p_out[dst_pos..dst_pos + i_unmodified_width]
            .copy_from_slice(&p_in[src_pos..src_pos + i_unmodified_width]);
        dst_pos += i_unmodified_width;
        src_pos += i_unmodified_width;

        // Attenuated video on the right
        for i in 0..att_right {
            let lambda = lambdav[1][i] as usize;
            let px = p_in[src_pos + i] as usize;
            p_out[dst_pos + i] = p_lut[lambda][px];
        }
        dst_pos += att_right;

        // Black border on the right
        if black_right > 0 {
            p_out[dst_pos..dst_pos + black_right].fill(i_pixel_black);
        }

        // Attenuate complete line at top/bottom
        let b_attenuate_top = y < att_top;
        let b_attenuate_bottom = y >= i_copy_lines.saturating_sub(att_bottom);
        if b_attenuate_top || b_attenuate_bottom {
            let i_index = if b_attenuate_top {
                lambdah[0][y]
            } else {
                lambdah[1][y - (i_copy_lines - att_bottom)]
            } as usize;
            let lut_row = &p_lut[i_index];
            for px in &mut p_out[out_offset..out_offset + i_out_width] {
                *px = lut_row[*px as usize];
            }
        }

        in_offset += i_in_pitch;
        out_offset += i_out_pitch;
    }

    // Bottom black border
    for _ in 0..black_bottom {
        p_out[out_offset..out_offset + i_out_width].fill(i_pixel_black);
        out_offset += i_out_pitch;
    }

    Ok(())
}

/// Stateful Panoramix wall video splitter (`video_splitter_sys_t` + `video_splitter_t`).
#[derive(Debug, Clone)]
pub struct PanoramixSplitter {
    pub fmt: VideoFormat,
    pub chroma: &'static PanoramixChroma,
    pub b_attenuate: bool,
    pub bz_length: u32,
    pub bz_height: u32,
    pub bz_begin: u32,
    pub bz_middle: u32,
    pub bz_end: u32,
    pub bz_middle_pos: u32,
    pub a_0: i64,
    pub a_1: i64,
    pub a_2: i64,
    pub lambdav: [[Vec<i32>; 2]; VOUT_MAX_PLANES],
    pub lambdah: [[Vec<i32>; 2]; VOUT_MAX_PLANES],
    pub i_overlap_w2: u32,
    pub i_overlap_h2: u32,
    /// Heap-allocated LUT `[VOUT_MAX_PLANES][ACCURACY + 1][256]`.
    pub p_lut: Vec<Vec<[u8; 256]>>,
    pub i_col: i32,
    pub i_row: i32,
    pub pp_output: [[PanoramixOutput; ROW_MAX]; COL_MAX],
    pub outputs: Vec<VideoSplitterOutput>,
}

impl PanoramixSplitter {
    /// Opens and initializes a Panoramix splitter for `fmt` and `config` (`Open`).
    pub fn open(fmt: VideoFormat, config: PanoramixConfig) -> VlcResult<Self> {
        let chroma = find_chroma(fmt.i_chroma).ok_or_else(|| {
            VlcError::Unsupported(format!(
                "colorspace {} not supported by panoramix",
                fmt.i_chroma
            ))
        })?;

        let (i_col, i_row) = autodetect_grid(config.cols, config.rows, config.monitor_topology);

        let bz_length = config.bz_length.min(100);
        let bz_height = config.bz_height.min(100);
        let bz_begin = config.bz_begin.min(100);
        let bz_middle = config.bz_middle.min(100);
        let bz_end = config.bz_end.min(100);
        let bz_middle_pos = config.bz_middle_pos.clamp(1, 99);

        let d_p = 100.0_f64 / (bz_middle_pos as f64);
        let a_2 = (d_p * (bz_begin as f64)
            - (d_p * d_p / (d_p - 1.0)) * (bz_middle as f64)
            + (d_p / (d_p - 1.0)) * (bz_end as f64)) as i64;
        let a_1 = (-(d_p + 1.0) * (bz_begin as f64)
            + (d_p * d_p / (d_p - 1.0)) * (bz_middle as f64)
            - (1.0 / (d_p - 1.0)) * (bz_end as f64)) as i64;
        let a_0 = bz_begin as i64;

        let (i_overlap_w2, i_overlap_h2) = if bz_length > 0 && (i_row > 1 || i_col > 1) {
            let i_overlap_w2_max = (fmt.i_width as i32) / i_col / 2;
            let i_overlap_h2_max = (fmt.i_height as i32) / i_row / 2;
            let i_overlap2_max = i_overlap_w2_max.min(i_overlap_h2_max);

            let mut w2 = if i_col > 1 {
                i_overlap2_max * (bz_length as i32) / 100
            } else {
                0
            };
            let mut h2 = if i_row > 1 {
                i_overlap2_max * (bz_height as i32) / 100
            } else {
                0
            };

            let mut i_div_max_w = 1;
            let mut i_div_max_h = 1;
            for i in 0..VOUT_MAX_PLANES {
                i_div_max_w = i_div_max_w.max(chroma.pi_div_w[i]);
                i_div_max_h = i_div_max_h.max(chroma.pi_div_h[i]);
            }
            w2 = i_div_max_w * (w2 / i_div_max_w);
            h2 = i_div_max_h * (h2 / i_div_max_h);
            (w2.max(0) as u32, h2.max(0) as u32)
        } else {
            (0, 0)
        };

        let mut p_lut = vec![vec![[0u8; 256]; ACCURACY + 1]; VOUT_MAX_PLANES];
        let mut lambdav: [[Vec<i32>; 2]; VOUT_MAX_PLANES] = Default::default();
        let mut lambdah: [[Vec<i32>; 2]; VOUT_MAX_PLANES] = Default::default();

        if config.attenuate {
            let mut p_gamma = [PanoramixGamma::default(); VOUT_MAX_PLANES];
            p_gamma[0].f_gamma = config.bz_gamma_red.clamp(0.0, 5.0);
            p_gamma[1].f_gamma = config.bz_gamma_green.clamp(0.0, 5.0);
            p_gamma[2].f_gamma = config.bz_gamma_blue.clamp(0.0, 5.0);

            p_gamma[0].f_black_crush = (config.bz_blackcrush_red as f32) / 255.0;
            p_gamma[1].f_black_crush = (config.bz_blackcrush_green as f32) / 255.0;
            p_gamma[2].f_black_crush = (config.bz_blackcrush_blue as f32) / 255.0;
            p_gamma[0].f_white_crush = (config.bz_whitecrush_red as f32) / 255.0;
            p_gamma[1].f_white_crush = (config.bz_whitecrush_green as f32) / 255.0;
            p_gamma[2].f_white_crush = (config.bz_whitecrush_blue as f32) / 255.0;

            p_gamma[0].f_black_level = (config.bz_blacklevel_red as f32) / 255.0;
            p_gamma[1].f_black_level = (config.bz_blacklevel_green as f32) / 255.0;
            p_gamma[2].f_black_level = (config.bz_blacklevel_blue as f32) / 255.0;
            p_gamma[0].f_white_level = (config.bz_whitelevel_red as f32) / 255.0;
            p_gamma[1].f_white_level = (config.bz_whitelevel_green as f32) / 255.0;
            p_gamma[2].f_white_level = (config.bz_whitelevel_blue as f32) / 255.0;

            if chroma.i_chroma == VLC_CODEC_YV12 {
                // Exchange U and V for YV12
                p_gamma.swap(1, 2);
            }

            for i_index in 0..256usize {
                for i_index2 in 0..=ACCURACY {
                    for i_plane in 0..VOUT_MAX_PLANES {
                        let f_factor = gamma_factor(&p_gamma[i_plane], (i_index as f32) / 255.0);
                        let f_lut = clip_unit(
                            1.0 - (((ACCURACY as f64 - i_index2 as f64) * f_factor
                                / ((ACCURACY - 1) as f64))
                                as f32),
                        );
                        let black_contrib =
                            ((1.0 - f_lut) * (chroma.pi_black[i_plane] as f32)) as i32;
                        let val = f_lut * (i_index as f32) + (black_contrib as f32);
                        p_lut[i_plane][i_index2][i_index] = val.clamp(0.0, 255.0) as u8;
                    }
                }
            }

            for i_plane in 0..VOUT_MAX_PLANES {
                if chroma.pi_div_w[i_plane] == 0 || chroma.pi_div_h[i_plane] == 0 {
                    continue;
                }
                let i_length_w = (2 * i_overlap_w2 as i64) / (chroma.pi_div_w[i_plane] as i64);
                let i_length_h = (2 * i_overlap_h2 as i64) / (chroma.pi_div_h[i_plane] as i64);

                for i_dir in 0..2 {
                    let i_length = if i_dir == 0 { i_length_w } else { i_length_h };
                    if i_length <= 0 {
                        continue;
                    }
                    let i_den = i_length * i_length;
                    let scale = (ACCURACY / 100) as i64;
                    let a2 = a_2 * scale;
                    let a1 = a_1 * i_length * scale;
                    let a0 = a_0 * i_den * scale;

                    for i_position in 0..2 {
                        let mut vec = Vec::with_capacity(i_length as usize);
                        for i_index in 0..i_length {
                            let v = if i_position == 1 {
                                i_index
                            } else {
                                i_length - i_index
                            };
                            let poly = a2 * v * v + a1 * v + a0;
                            let lambda = clip_accuracy((ACCURACY as i64 - poly / i_den) as i32);
                            vec.push(lambda);
                        }
                        if i_dir == 0 {
                            lambdav[i_plane][i_position] = vec;
                        } else {
                            lambdah[i_plane][i_position] = vec;
                        }
                    }
                }
            }
        }

        let pb_active = parse_active_windows(config.active.as_deref());
        let mut pp_output = [[PanoramixOutput::default(); ROW_MAX]; COL_MAX];
        let i_output = compute_configuration(
            &mut pp_output,
            i_col,
            i_row,
            fmt.i_width as i32,
            fmt.i_height as i32,
            i_overlap_w2 as i32,
            i_overlap_h2 as i32,
            config.attenuate,
            &pb_active,
        );

        let mut outputs = vec![VideoSplitterOutput::default(); i_output];
        for y in 0..(i_row as usize) {
            for x in 0..(i_col as usize) {
                let p_output = &pp_output[x][y];
                if !p_output.b_active {
                    continue;
                }
                let mut out_fmt = fmt;
                out_fmt.i_width = p_output.i_width as u32;
                out_fmt.i_visible_width = p_output.i_width as u32;
                out_fmt.i_height = p_output.i_height as u32;
                out_fmt.i_visible_height = p_output.i_height as u32;
                outputs[p_output.i_output] = VideoSplitterOutput {
                    fmt: out_fmt,
                    psz_module: None,
                };
            }
        }

        Ok(Self {
            fmt,
            chroma,
            b_attenuate: config.attenuate,
            bz_length,
            bz_height,
            bz_begin,
            bz_middle,
            bz_end,
            bz_middle_pos,
            a_0,
            a_1,
            a_2,
            lambdav,
            lambdah,
            i_overlap_w2,
            i_overlap_h2,
            p_lut,
            i_col,
            i_row,
            pp_output,
            outputs,
        })
    }

    /// Number of active output pictures produced per input frame.
    pub fn output_count(&self) -> usize {
        self.outputs.len()
    }

    /// Output format descriptors (`p_output`).
    pub fn outputs(&self) -> &[VideoSplitterOutput] {
        &self.outputs
    }

    /// Splits and edge-blends `p_src` into newly allocated output pictures (`Filter`).
    pub fn filter(&self, p_src: &Picture) -> VlcResult<Vec<Picture>> {
        let mut dsts = Vec::with_capacity(self.outputs.len());
        for out in &self.outputs {
            dsts.push(Picture::new_from_format(&out.fmt, self.chroma)?);
        }
        self.filter_into(p_src, &mut dsts)?;
        Ok(dsts)
    }

    /// Splits and edge-blends `p_src` into pre-allocated `pp_dst` (`Filter`).
    pub fn filter_into(&self, p_src: &Picture, pp_dst: &mut [Picture]) -> VlcResult<()> {
        if pp_dst.len() < self.outputs.len() {
            return Err(VlcError::InvalidArg("insufficient destination pictures".into()));
        }
        if !self.chroma.b_planar {
            return Err(VlcError::Unsupported("non-planar chroma not supported".into()));
        }

        for y in 0..(self.i_row as usize) {
            for x in 0..(self.i_col as usize) {
                let p_output = &self.pp_output[x][y];
                if !p_output.b_active {
                    continue;
                }

                let p_dst = &mut pp_dst[p_output.i_output];
                p_dst.copy_properties(p_src);

                for i_plane in 0..p_src.planes.len().min(VOUT_MAX_PLANES) {
                    let i_div_w = self.chroma.pi_div_w[i_plane];
                    let i_div_h = self.chroma.pi_div_h[i_plane];
                    if i_div_w == 0 || i_div_h == 0 {
                        continue;
                    }
                    if i_plane >= p_dst.planes.len() {
                        return Err(VlcError::InvalidArg("missing destination plane".into()));
                    }

                    let p_srcp = &p_src.planes[i_plane];
                    let p_dstp = &mut p_dst.planes[i_plane];

                    let filter = PanoramixFilter {
                        black: PanoramixEdge {
                            i_right: p_output.filter.black.i_right / i_div_w,
                            i_left: p_output.filter.black.i_left / i_div_w,
                            i_top: p_output.filter.black.i_top / i_div_h,
                            i_bottom: p_output.filter.black.i_bottom / i_div_h,
                        },
                        attenuate: PanoramixEdge {
                            i_right: p_output.filter.attenuate.i_right / i_div_w,
                            i_left: p_output.filter.attenuate.i_left / i_div_w,
                            i_top: p_output.filter.attenuate.i_top / i_div_h,
                            i_bottom: p_output.filter.attenuate.i_bottom / i_div_h,
                        },
                    };

                    let i_x = (p_output.i_src_x / i_div_w).max(0) as usize;
                    let i_y = (p_output.i_src_y / i_div_h).max(0) as usize;
                    let src_start =
                        i_y * (p_srcp.i_pitch as usize) + i_x * (p_srcp.i_pixel_pitch as usize);

                    filter_planar(
                        &mut p_dstp.pixels,
                        p_dstp.i_pitch as usize,
                        &p_srcp.pixels,
                        src_start,
                        p_srcp.i_pitch as usize,
                        (p_output.i_src_width / i_div_w).max(0) as usize,
                        (p_output.i_src_height / i_div_h).max(0) as usize,
                        self.chroma.pi_black[i_plane] as u8,
                        &filter,
                        &self.p_lut[i_plane],
                        &self.lambdav[i_plane],
                        &self.lambdah[i_plane],
                    )?;
                }
            }
        }

        Ok(())
    }

    /// Translates a mouse event from output window `i_index` back into source coordinates (`Mouse`).
    pub fn mouse(&self, i_index: usize, ev: &mut WindowMouseEvent) -> VlcResult<()> {
        for y in 0..(self.i_row as usize) {
            for x in 0..(self.i_col as usize) {
                let p_output = &self.pp_output[x][y];
                if p_output.b_active && p_output.i_output == i_index {
                    let i_x = ev.x - p_output.filter.black.i_left;
                    let i_y = ev.y - p_output.filter.black.i_top;

                    if i_x >= 0
                        && i_x < p_output.i_width - p_output.filter.black.i_right
                        && i_y >= 0
                        && i_y < p_output.i_height - p_output.filter.black.i_bottom
                    {
                        ev.x = p_output.i_src_x + i_x;
                        ev.y = p_output.i_src_y + i_y;
                        return Ok(());
                    }
                }
            }
        }
        Err(VlcError::Generic("mouse event outside active output".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_format(chroma: VlcFourcc, w: u32, h: u32) -> VideoFormat {
        VideoFormat {
            i_chroma: chroma,
            i_width: w,
            i_height: h,
            i_visible_width: w,
            i_visible_height: h,
            i_sar_num: 1,
            i_sar_den: 1,
        }
    }

    #[test]
    fn test_chroma_lookup_and_config_options() {
        for fourcc in [
            VLC_CODEC_I410,
            VLC_CODEC_I411,
            VLC_CODEC_YV12,
            VLC_CODEC_I420,
            VLC_CODEC_I422,
            VLC_CODEC_I440,
            VLC_CODEC_I444,
        ] {
            let c = find_chroma(fourcc).expect("planar chroma must be supported");
            assert!(c.b_planar);
            assert_eq!(c.pi_black[0], 0);
            assert_eq!(c.pi_black[1], 128);
            assert_eq!(c.pi_black[2], 128);
        }

        let bad_fmt = test_format(VlcFourcc::from_bytes(*b"RV32"), 64, 64);
        assert!(matches!(
            PanoramixSplitter::open(bad_fmt, PanoramixConfig::default()),
            Err(VlcError::Unsupported(_))
        ));

        let opts = [
            ("panoramix-cols", VlcValue::Int(3)),
            ("rows", VlcValue::Int(2)),
            ("bz-length", VlcValue::Int(50)),
            ("attenuate", VlcValue::Bool(false)),
            ("active", VlcValue::String("0,2,5".into())),
        ];
        let cfg = PanoramixConfig::from_options(opts.iter().map(|(k, v)| (*k, v))).unwrap();
        assert_eq!(cfg.cols, 3);
        assert_eq!(cfg.rows, 2);
        assert_eq!(cfg.bz_length, 50);
        assert!(!cfg.attenuate);
        let mask = parse_active_windows(cfg.active.as_deref());
        assert!(mask[0] && !mask[1] && mask[2] && mask[5]);
    }

    #[test]
    fn test_gamma_factor_and_clip_helpers() {
        assert_eq!(clip_accuracy(-5), 0);
        assert_eq!(clip_accuracy(420), 420);
        assert_eq!(clip_accuracy(5000), ACCURACY as i32);

        assert_eq!(clip_unit(-0.5), 0.0);
        assert_eq!(clip_unit(0.25), 0.25);
        assert_eq!(clip_unit(1.5), 1.0);

        let g = PanoramixGamma {
            f_black_crush: 0.5,
            f_black_level: 0.5,
            f_white_crush: 0.8,
            f_white_level: 0.0,
            f_gamma: 1.0,
        };
        assert!((gamma_factor(&g, 0.0) - 0.5).abs() < 1e-6);
        assert!((gamma_factor(&g, 0.65) - 1.0).abs() < 1e-6);
        assert!((gamma_factor(&g, 0.8) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_configuration_3x1_borders_and_overlap() {
        let fmt = test_format(VLC_CODEC_I420, 120, 40);
        let cfg = PanoramixConfig {
            cols: 3,
            rows: 1,
            bz_length: 50,
            active: Some("0,2".into()),
            ..PanoramixConfig::default()
        };
        let splitter = PanoramixSplitter::open(fmt, cfg).unwrap();
        assert_eq!(splitter.output_count(), 2);
        // i_overlap_w2_max = 120/3/2 = 20, i_overlap_h2_max = 40/1/2 = 20 -> 20 * 50 / 100 = 10 (divisible by 2)
        assert_eq!(splitter.i_overlap_w2, 10);
        assert_eq!(splitter.i_overlap_h2, 0);

        // Tile (0,0) has left black border = 10, right attenuate = 20
        let left_tile = splitter.pp_output[0][0];
        assert!(left_tile.b_active);
        assert_eq!(left_tile.i_output, 0);
        assert_eq!(left_tile.filter.black.i_left, 10);
        assert_eq!(left_tile.filter.attenuate.i_right, 20);
        assert_eq!(left_tile.i_src_x, 0);
        assert_eq!(left_tile.i_src_width, 50);
        assert_eq!(left_tile.i_width, 60);

        // Tile (1,0) is inactive
        assert!(!splitter.pp_output[1][0].b_active);

        // Tile (2,0) is active output 1 with right black border = 10
        let right_tile = splitter.pp_output[2][0];
        assert!(right_tile.b_active);
        assert_eq!(right_tile.i_output, 1);
        assert_eq!(right_tile.filter.black.i_right, 10);
        assert_eq!(right_tile.filter.attenuate.i_left, 20);
    }

    #[test]
    fn test_filter_planar_blending_and_metadata() {
        let fmt = test_format(VLC_CODEC_I420, 64, 32);
        let cfg = PanoramixConfig {
            cols: 2,
            rows: 1,
            bz_length: 50,
            attenuate: true,
            ..PanoramixConfig::default()
        };
        let splitter = PanoramixSplitter::open(fmt, cfg).unwrap();
        assert_eq!(splitter.output_count(), 2);

        let chroma = find_chroma(VLC_CODEC_I420).unwrap();
        let mut src = Picture::new_from_format(&fmt, chroma).unwrap();
        src.date = 123_456;
        src.meta.set("title", "wall-frame");
        // Fill Y plane with constant 200, U/V with 128
        src.planes[0].pixels.fill(200);
        src.planes[1].pixels.fill(128);
        src.planes[2].pixels.fill(128);

        let dsts = splitter.filter(&src).unwrap();
        assert_eq!(dsts.len(), 2);
        assert_eq!(dsts[0].date, 123_456);
        assert_eq!(dsts[0].meta.get("title"), Some("wall-frame"));

        // Unmodified left pixel of tile 0 stays 200
        assert_eq!(dsts[0].planes[0].pixels[0], 200);
        // Overlapping zone width = 2 * i_overlap_w2
        let overlap = (2 * splitter.i_overlap_w2) as usize;
        assert!(overlap >= 4);
        let w0 = dsts[0].planes[0].i_pitch as usize;
        let seam_start_0 = w0 - overlap;
        // Left tile fades down across the seam; right tile fades up across the seam
        assert!(dsts[0].planes[0].pixels[seam_start_0] > dsts[0].planes[0].pixels[w0 - 1]);
        assert!(dsts[1].planes[0].pixels[0] < dsts[1].planes[0].pixels[overlap - 1]);
        // U plane neutral chroma stays 128
        assert_eq!(dsts[0].planes[1].pixels[0], 128);
    }

    #[test]
    fn test_mouse_coordinate_mapping() {
        let fmt = test_format(VLC_CODEC_I420, 120, 40);
        let cfg = PanoramixConfig {
            cols: 3,
            rows: 1,
            bz_length: 50,
            ..PanoramixConfig::default()
        };
        let splitter = PanoramixSplitter::open(fmt, cfg).unwrap();

        // Output 0 has black.i_left = 10, i_src_x = 0. Click at (15, 12) -> (5, 12)
        let mut ev = WindowMouseEvent {
            x: 15,
            y: 12,
            ..Default::default()
        };
        splitter.mouse(0, &mut ev).unwrap();
        assert_eq!((ev.x, ev.y), (5, 12));

        // Click inside left black border of output 0 fails
        let mut border_ev = WindowMouseEvent {
            x: 4,
            y: 12,
            ..Default::default()
        };
        assert!(splitter.mouse(0, &mut border_ev).is_err());

        // Non-existent output index fails
        assert!(splitter.mouse(99, &mut ev).is_err());
    }
}
