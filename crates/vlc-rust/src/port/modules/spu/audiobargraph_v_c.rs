//! Pure-Rust port of `videolan/vlc` `modules/spu/audiobargraph_v.c`.
//!
//! Upstream provenance:
//! - Source: `modules/spu/audiobargraph_v.c` (and `modules/spu/common.h`)
//! - Copyright (C) 2003-2006 VLC authors and VideoLAN
//! - Authors: Clement CHESNIN, Philippe COENT
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::sync::Mutex;

use crate::prelude::*;

/// Configuration prefix for all `audiobargraph_v` module variables.
pub const CFG_PREFIX: &str = "audiobargraph_v-";

pub const BARWIDTH_TEXT: &str = "Bar width in pixel";
pub const BARWIDTH_LONGTEXT: &str =
    "Width in pixel of each bar in the BarGraph to be displayed.";
pub const BARHEIGHT_TEXT: &str = "Bar Height in pixel";
pub const BARHEIGHT_LONGTEXT: &str =
    "Height in pixel of BarGraph to be displayed.";

pub const OPACITY_TEXT: &str = "Opacity";
pub const OPACITY_LONGTEXT: &str =
    "Opacity (inverse of transparency), from 0 for fully transparent to 255 for fully opaque.";
pub const POSX_TEXT: &str = "X offset";
pub const POSY_TEXT: &str = "Y offset";
pub const POSX_LONGTEXT: &str = "X offset, from top-left, or from relative position.";
pub const POSY_LONGTEXT: &str = "Y offset, from top-left, or from relative position.";
pub const POS_TEXT: &str = "Position";
pub const POS_LONGTEXT: &str = "Set the position on the video (-1=absolute, 0=center, 1=left, 2=right, 4=top, 8=bottom; you can also use combinations of these values, e.g. 6 = top-right).";

/// YUVA four-character chroma code (`VLC_CODEC_YUVA`).
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");

/// Subpicture alignment flags (`SUBPICTURE_ALIGN_*`).
pub const SUBPICTURE_ALIGN_LEFT: i32 = 0x1;
pub const SUBPICTURE_ALIGN_RIGHT: i32 = 0x2;
pub const SUBPICTURE_ALIGN_TOP: i32 = 0x4;
pub const SUBPICTURE_ALIGN_BOTTOM: i32 = 0x8;
pub const SUBPICTURE_ALIGN_MASK: i32 =
    SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_RIGHT | SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_BOTTOM;

/// YUVA plane indices.
pub const Y_PLANE: usize = 0;
pub const U_PLANE: usize = 1;
pub const V_PLANE: usize = 2;
pub const A_PLANE: usize = 3;

/// Default module option values.
pub const DEFAULT_POS_X: i32 = -1;
pub const DEFAULT_POS_Y: i32 = -1;
pub const DEFAULT_OPACITY: i32 = 255;
pub const DEFAULT_POS: i32 = -1;
pub const DEFAULT_BAR_WIDTH: i32 = 10;
pub const DEFAULT_BAR_HEIGHT: i32 = 400;

/// Valid position option values from `modules/spu/common.h`.
pub const POS_VALUES: [i32; 10] = [
    -1,
    0,
    SUBPICTURE_ALIGN_LEFT,
    SUBPICTURE_ALIGN_RIGHT,
    SUBPICTURE_ALIGN_TOP,
    SUBPICTURE_ALIGN_BOTTOM,
    SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT,
    SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_RIGHT,
    SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_LEFT,
    SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_RIGHT,
];

/// Human-readable position option descriptions from `modules/spu/common.h`.
pub const POS_DESCRIPTIONS: [&str; 10] = [
    "Absolute",
    "Center",
    "Left",
    "Right",
    "Top",
    "Bottom",
    "Top-Left",
    "Top-Right",
    "Bottom-Left",
    "Bottom-Right",
];

/// Filter configuration option names (`ppsz_filter_options`).
pub const FILTER_OPTIONS: [&str; 6] = [
    "x",
    "y",
    "opacity",
    "position",
    "barWidth",
    "barHeight",
];

/// Registered filter callback variable names (`ppsz_filter_callbacks`).
pub const FILTER_CALLBACKS: [&str; 6] = [
    "audiobargraph_v-x",
    "audiobargraph_v-y",
    "audiobargraph_v-opacity",
    "audiobargraph_v-position",
    "audiobargraph_v-barWidth",
    "audiobargraph_v-barHeight",
];

/// YUVA color constants used to draw the meter (`[Y, U, V, A]`).
pub const BRIGHT_RED: [u8; 4] = [76, 85, 0xff, 0xff];
pub const BLACK: [u8; 4] = [0x00, 0x80, 0x80, 0xff];
pub const WHITE: [u8; 4] = [0xff, 0x80, 0x80, 0xff];
pub const BRIGHT_GREEN: [u8; 4] = [150, 44, 21, 0xff];
pub const BRIGHT_YELLOW: [u8; 4] = [226, 1, 148, 0xff];
pub const GREEN: [u8; 4] = [74, 85, 74, 0xff];
pub const YELLOW: [u8; 4] = [112, 64, 138, 0xff];
pub const RED: [u8; 4] = [37, 106, 191, 0xff];

/// 5x7 bitmaps for scale labels `10`, `20`, `30`, `40`, `50`, `60` (representing -10..-60 dB).
pub const NUMBER_PIXMAPS: [[u8; 5]; 6] = [
    [0x17, 0x15, 0x15, 0x15, 0x17],
    [0x77, 0x45, 0x75, 0x15, 0x77],
    [0x77, 0x15, 0x75, 0x15, 0x77],
    [0x17, 0x15, 0x75, 0x55, 0x57],
    [0x77, 0x15, 0x75, 0x45, 0x77],
    [0x77, 0x55, 0x75, 0x45, 0x77],
];

/// Clips `v` to `[min_v, max_v]` without panicking if `min_v > max_v` (matching `VLC_CLIP`).
#[inline]
pub fn vlc_clip(v: i32, min_v: i32, max_v: i32) -> i32 {
    if v < min_v {
        min_v
    } else if v > max_v {
        max_v
    } else {
        v
    }
}

/// IEC 268-18 dB-to-deflection mapping (`iec_scale`, source: meterbridge).
///
/// Maps `dB` in `(-inf, 0]` to normalized `[0.0, 1.0]`.
pub fn iec_scale(db: f32) -> f32 {
    if db < -70.0 {
        0.0
    } else if db < -60.0 {
        (db + 70.0) * 0.0025
    } else if db < -50.0 {
        (db + 60.0) * 0.005 + 0.025
    } else if db < -40.0 {
        (db + 50.0) * 0.0075 + 0.075
    } else if db < -30.0 {
        (db + 40.0) * 0.015 + 0.15
    } else if db < -20.0 {
        (db + 30.0) * 0.02 + 0.3
    } else if db < -0.001 || db > 0.001 {
        (db + 20.0) * 0.025 + 0.5
    } else {
        1.0
    }
}

/// Video format description matching the subset of `video_format_t` used by `audiobargraph_v`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: usize,
    pub height: usize,
    pub visible_width: usize,
    pub visible_height: usize,
    pub x_offset: usize,
    pub y_offset: usize,
    pub sar: VlcRational,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VLC_CODEC_YUVA,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
        }
    }
}

impl VideoFormat {
    pub fn new(chroma: VlcFourcc, width: usize, height: usize) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
        }
    }

    pub fn is_similar(&self, other: &Self) -> bool {
        self.chroma == other.chroma
            && self.visible_width == other.visible_width
            && self.visible_height == other.visible_height
    }
}

/// Single image plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl Plane {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            pixels: vec![0u8; width.saturating_mul(height)],
            pitch: width,
            visible_lines: height,
            visible_pitch: width,
        }
    }
}

/// Picture buffer (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub date: VlcTick,
}

impl Picture {
    /// Allocates a new 4-plane YUVA picture (`picture_New(VLC_CODEC_YUVA, w, h, 1, 1)`).
    pub fn new_yuva(width: usize, height: usize) -> VlcResult<Self> {
        if width == 0 || height == 0 {
            return Err(VlcError::InvalidArg(
                "picture dimensions must be non-zero".to_string(),
            ));
        }
        let format = VideoFormat::new(VLC_CODEC_YUVA, width, height);
        let planes = (0..4).map(|_| Plane::new(width, height)).collect();
        Ok(Self {
            format,
            planes,
            date: VLC_TICK_INVALID,
        })
    }

    /// Copies pixels and format metadata from `src` (`picture_Copy`).
    pub fn copy_from(&mut self, src: &Self) {
        self.format = src.format.clone();
        self.planes = src.planes.clone();
        self.date = src.date;
    }
}

/// Subpicture region (`subpicture_region_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubpictureRegion {
    pub fmt: VideoFormat,
    pub picture: Picture,
    pub absolute: bool,
    pub in_window: bool,
    pub x: i32,
    pub y: i32,
    pub align: i32,
}

/// Subpicture output (`subpicture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subpicture {
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
    pub alpha: i32,
    pub regions: Vec<SubpictureRegion>,
}

/// Bar graph properties and pixel renderer (`BarGraph_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarGraph {
    /// Alpha in `[0, 255]` (`-1` indicates default before clipping).
    pub alpha: i32,
    /// Number of audio channels (`nbChannels`).
    pub nb_channels: usize,
    /// Clipped bar heights in pixels per channel (`i_values`).
    pub values: Vec<i32>,
    /// Rendered YUVA picture (`p_pic`).
    pub pic: Option<Picture>,
    /// Timestamp (`date`).
    pub date: VlcTick,
    /// Bar height in pixels (`scale`).
    pub scale: i32,
    /// Silence/alarm indicator state (`use_alarm_indicator`).
    pub use_alarm_indicator: bool,
    /// Width of each channel bar in pixels (`barWidth`).
    pub bar_width: i32,
}

impl Default for BarGraph {
    fn default() -> Self {
        Self {
            alpha: DEFAULT_OPACITY,
            nb_channels: 0,
            values: Vec::new(),
            pic: None,
            date: VLC_TICK_INVALID,
            scale: DEFAULT_BAR_HEIGHT,
            use_alarm_indicator: false,
            bar_width: DEFAULT_BAR_WIDTH,
        }
    }
}

impl BarGraph {
    /// Parses colon-separated linear amplitude values (`parse_i_values`) into clipped pixel heights.
    ///
    /// Matches `strtok_r(i_values, ":", &tok)` + `log10(atof(res)) * 20` +
    /// `VLC_CLIP(iec_scale(db) * scale, 0, scale)`.
    pub fn parse_values(&mut self, i_values: &str) {
        self.nb_channels = 0;
        self.values.clear();

        for tok in i_values.split(':').filter(|s| !s.is_empty()) {
            let amp = parse_c_atof(tok);
            let db = (amp.log10() * 20.0) as f32;
            let scaled = (iec_scale(db) * self.scale as f32) as i32;
            let clipped = vlc_clip(scaled, 0, self.scale);
            self.values.push(clipped);
            self.nb_channels += 1;
        }
    }

    /// Creates and renders the YUVA bar graph image into `self.pic` (`Draw`).
    pub fn draw(&mut self) {
        let nb_channels = self.nb_channels;
        let scale = self.scale;
        let bar_width = self.bar_width;

        let mut w = 40i32;
        if nb_channels > 0 {
            w = 2i32
                .saturating_mul(nb_channels as i32)
                .saturating_mul(bar_width)
                .saturating_add(30);
        }
        let h = scale.saturating_add(30);

        if w <= 0 || h <= 0 {
            self.pic = None;
            return;
        }

        let Ok(mut pic) = Picture::new_yuva(w as usize, h as usize) else {
            self.pic = None;
            return;
        };

        let mut level = [0i32; 6];
        for (i, slot) in level.iter_mut().enumerate() {
            let db = -((i as f32 + 1.0) * 10.0);
            *slot = (iec_scale(db) * scale as f32) as i32 + 20;
        }

        for plane in &mut pic.planes {
            plane.pixels.fill(0x00);
        }

        draw_2v_lines(&mut pic.planes, scale, 20, BLACK);
        draw_2v_lines(&mut pic.planes, scale, 22, WHITE);

        for i in 0..6 {
            draw_h_lines(&mut pic.planes, h - 1 - level[i] - 1, 24, WHITE, 1, 3);
            draw_h_lines(&mut pic.planes, h - 1 - level[i], 24, BLACK, 2, 3);
            draw_number(&mut pic.planes, h, &NUMBER_PIXMAPS[i], level[i]);
        }

        let minus8 = (iec_scale(-8.0) * scale as f32) as i32 + 20;
        let minus18 = (iec_scale(-18.0) * scale as f32) as i32 + 20;
        let indicator_color = if self.use_alarm_indicator {
            BRIGHT_RED
        } else {
            BLACK
        };

        for i in 0..nb_channels {
            let pi = 30 + (i as i32) * (5 + bar_width);
            let val = self.values.get(i).copied().unwrap_or(0);

            draw_h_lines(&mut pic.planes, h - 20 - 1, pi, indicator_color, 8, bar_width);

            for line in 20..(val + 20) {
                let color = if line < minus18 {
                    BRIGHT_GREEN
                } else if line < minus8 {
                    BRIGHT_YELLOW
                } else {
                    BRIGHT_RED
                };
                draw_h_lines(&mut pic.planes, h - line - 1, pi, color, 1, bar_width);
            }

            for line in (val + 20)..(scale + 20) {
                let color = if line < minus18 {
                    GREEN
                } else if line < minus8 {
                    YELLOW
                } else {
                    RED
                };
                draw_h_lines(&mut pic.planes, h - line - 1, pi, color, 1, bar_width);
            }
        }

        self.pic = Some(pic);
    }
}

/// Parses a C `atof`-style floating-point prefix, returning `0.0` if no valid number prefix exists.
fn parse_c_atof(s: &str) -> f64 {
    let s = s.trim_start();
    if let Ok(v) = s.parse::<f64>() {
        return v;
    }
    let mut end = 0usize;
    let bytes = s.as_bytes();
    if end < bytes.len() && (bytes[end] == b'+' || bytes[end] == b'-') {
        end += 1;
    }
    let mut seen_digit = false;
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        seen_digit = true;
        end += 1;
    }
    if end < bytes.len() && bytes[end] == b'.' {
        end += 1;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            seen_digit = true;
            end += 1;
        }
    }
    if seen_digit && end < bytes.len() && (bytes[end] == b'e' || bytes[end] == b'E') {
        let exp_start = end;
        end += 1;
        if end < bytes.len() && (bytes[end] == b'+' || bytes[end] == b'-') {
            end += 1;
        }
        let mut exp_digits = false;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            exp_digits = true;
            end += 1;
        }
        if !exp_digits {
            end = exp_start;
        }
    }
    if !seen_digit {
        return 0.0;
    }
    s[..end].parse::<f64>().unwrap_or(0.0)
}

#[inline]
fn draw_h_line(planes: &mut [Plane], line: i32, col: i32, color: [u8; 4], w: i32) {
    if line < 0 || w <= 0 || planes.len() < 4 {
        return;
    }
    let start_col = col.max(0) as usize;
    let end_col = col.saturating_add(w);
    if end_col <= 0 {
        return;
    }
    let end_col = end_col as usize;
    let line_idx = line as usize;

    for (j, &c) in color.iter().enumerate() {
        let plane = &mut planes[j];
        if line_idx >= plane.visible_lines {
            continue;
        }
        let row_start = line_idx * plane.pitch;
        let row_end = (row_start + plane.pitch).min(plane.pixels.len());
        let c0 = start_col.min(plane.pitch);
        let c1 = end_col.min(plane.pitch);
        if c0 < c1 && row_start + c1 <= row_end {
            plane.pixels[row_start + c0..row_start + c1].fill(c);
        }
    }
}

fn draw_2v_lines(planes: &mut [Plane], scale: i32, col: i32, color: [u8; 4]) {
    for i in 10..(scale + 10) {
        draw_h_line(planes, i, col, color, 2);
    }
}

fn draw_h_lines(planes: &mut [Plane], line: i32, col: i32, color: [u8; 4], h: i32, w: i32) {
    for i in line..(line + h) {
        draw_h_line(planes, i, col, color, w);
    }
}

fn draw_number(planes: &mut [Plane], h: i32, data: &[u8; 5], l: i32) {
    for (i, &byte) in data.iter().enumerate() {
        let mut x = byte;
        for j in 0..7 {
            x <<= 1;
            if (x & 0x80) != 0 {
                draw_h_line(planes, h - l + 2 - 1 - (i as i32), 12 + j, BLACK, 1);
            }
        }
    }
}

/// Filter operating mode matching `OpenSub` vs `OpenVideo`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FilterMode {
    SubSource,
    VideoFilter,
}

/// Initial configuration parameters matching `config_ChainParse` + `var_CreateGetInteger`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterConfig {
    pub x: i32,
    pub y: i32,
    pub opacity: i32,
    pub position: i32,
    pub bar_width: i32,
    pub bar_height: i32,
    pub alarm: bool,
    pub i_values: String,
}

impl Default for FilterConfig {
    fn default() -> Self {
        Self {
            x: DEFAULT_POS_X,
            y: DEFAULT_POS_Y,
            opacity: DEFAULT_OPACITY,
            position: DEFAULT_POS,
            bar_width: DEFAULT_BAR_WIDTH,
            bar_height: DEFAULT_BAR_HEIGHT,
            alarm: false,
            i_values: String::new(),
        }
    }
}

/// Internal filter state protected by mutex (`filter_sys_t`).
#[derive(Debug, Clone)]
struct FilterSys {
    bar_graph: BarGraph,
    pos: i32,
    pos_x: i32,
    pos_y: i32,
    spu_update: bool,
}

/// Pure-Rust port of the `audiobargraph_v` SPU source and video overlay filter.
#[derive(Debug)]
pub struct AudioBarGraphFilter {
    mode: FilterMode,
    fmt_in: VideoFormat,
    fmt_out: VideoFormat,
    sys: Mutex<FilterSys>,
}

impl AudioBarGraphFilter {
    /// Opens the filter in `SubSource` mode (`OpenSub`).
    pub fn open_sub(config: FilterConfig) -> VlcResult<Self> {
        Self::open_common(
            FilterMode::SubSource,
            VideoFormat::default(),
            VideoFormat::default(),
            config,
        )
    }

    /// Opens the filter in `VideoFilter` mode (`OpenVideo`).
    pub fn open_video(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        config: FilterConfig,
    ) -> VlcResult<Self> {
        Self::open_common(FilterMode::VideoFilter, fmt_in, fmt_out, config)
    }

    /// Common open implementation (`OpenCommon`).
    fn open_common(
        mode: FilterMode,
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        config: FilterConfig,
    ) -> VlcResult<Self> {
        let is_sub = mode == FilterMode::SubSource;
        if !is_sub && !fmt_in.is_similar(&fmt_out) {
            return Err(VlcError::Generic(
                "Input and output format does not match".to_string(),
            ));
        }

        let mut pos = config.position;
        let pos_x = config.x;
        let pos_y = config.y;

        if !is_sub && pos_x >= 0 && pos_y >= 0 {
            pos = -1;
        }

        let mut bar_graph = BarGraph {
            alpha: vlc_clip(config.opacity, 0, 255),
            nb_channels: 0,
            values: Vec::new(),
            pic: None,
            date: VLC_TICK_INVALID,
            scale: config.bar_height,
            use_alarm_indicator: false,
            bar_width: config.bar_width,
        };
        bar_graph.parse_values("");

        let filter = Self {
            mode,
            fmt_in,
            fmt_out,
            sys: Mutex::new(FilterSys {
                bar_graph,
                pos,
                pos_x,
                pos_y,
                spu_update: false,
            }),
        };

        // Mirrors var_TriggerCallback for alarm and i_values in OpenCommon.
        filter.bar_graph_callback("audiobargraph_v-alarm", &VlcValue::Bool(config.alarm))?;
        filter.bar_graph_callback(
            "audiobargraph_v-i_values",
            &VlcValue::String(config.i_values),
        )?;

        Ok(filter)
    }

    pub fn mode(&self) -> FilterMode {
        self.mode
    }

    pub fn fmt_in(&self) -> &VideoFormat {
        &self.fmt_in
    }

    pub fn fmt_out(&self) -> &VideoFormat {
        &self.fmt_out
    }

    /// Updates bar graph parameters on the fly (`BarGraphCallback`).
    pub fn bar_graph_callback(&self, var_name: &str, new_val: &VlcValue) -> VlcResult<()> {
        let mut sys = self
            .sys
            .lock()
            .map_err(|_| VlcError::Generic("audiobargraph_v mutex poisoned".to_string()))?;

        match var_name {
            "audiobargraph_v-x" => {
                sys.pos_x = value_as_i32(new_val)?;
            }
            "audiobargraph_v-y" => {
                sys.pos_y = value_as_i32(new_val)?;
            }
            "audiobargraph_v-position" => {
                sys.pos = value_as_i32(new_val)?;
            }
            "audiobargraph_v-opacity" => {
                sys.bar_graph.alpha = vlc_clip(value_as_i32(new_val)?, 0, 255);
            }
            "audiobargraph_v-i_values" => {
                if let VlcValue::String(s) = new_val {
                    sys.bar_graph.parse_values(s);
                } else {
                    return Err(VlcError::BadVar);
                }
                sys.bar_graph.draw();
            }
            "audiobargraph_v-alarm" => {
                if let VlcValue::Bool(b) = *new_val {
                    sys.bar_graph.use_alarm_indicator = b;
                } else {
                    return Err(VlcError::BadVar);
                }
                sys.bar_graph.draw();
            }
            "audiobargraph_v-barWidth" => {
                sys.bar_graph.bar_width = value_as_i32(new_val)?;
                sys.bar_graph.draw();
            }
            "audiobargraph_v-barHeight" => {
                sys.bar_graph.scale = value_as_i32(new_val)?;
                sys.bar_graph.draw();
            }
            _ => return Err(VlcError::NoVar),
        }

        sys.spu_update = true;
        Ok(())
    }

    /// Generates an SPU overlay subpicture when an update is active (`FilterSub`).
    pub fn filter_sub(&self, date: VlcTick) -> Option<Subpicture> {
        let sys = self.sys.lock().ok()?;
        if !sys.spu_update {
            return None;
        }

        let mut spu = Subpicture {
            start: date,
            stop: VLC_TICK_INVALID,
            ephemer: true,
            alpha: 255,
            regions: Vec::new(),
        };

        let Some(pic) = sys.bar_graph.pic.as_ref() else {
            return Some(spu);
        };
        if sys.bar_graph.alpha == 0 {
            return Some(spu);
        }

        let mut fmt = VideoFormat::new(
            VLC_CODEC_YUVA,
            pic.planes[Y_PLANE].visible_pitch,
            pic.planes[Y_PLANE].visible_lines,
        );
        fmt.sar = VlcRational::new(1, 1);

        let (align, absolute) = if sys.pos < 0 {
            (SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_TOP, true)
        } else {
            (sys.pos, false)
        };

        let region = SubpictureRegion {
            fmt,
            picture: pic.clone(),
            absolute,
            in_window: false,
            x: sys.pos_x.max(0),
            y: sys.pos_y.max(0),
            align,
        };

        spu.regions.push(region);
        spu.alpha = sys.bar_graph.alpha;

        Some(spu)
    }

    /// Composites the bar graph directly onto a copy of `src` (`FilterVideo`).
    pub fn filter_video(&self, src: &Picture) -> VlcResult<Picture> {
        let mut dst = src.clone();
        let mut sys = self
            .sys
            .lock()
            .map_err(|_| VlcError::Generic("audiobargraph_v mutex poisoned".to_string()))?;

        let Some(pic) = sys.bar_graph.pic.clone() else {
            return Ok(dst);
        };

        let dst_w = self.fmt_out.visible_width as i32;
        let dst_h = self.fmt_out.visible_height as i32;
        let pic_w = pic.format.visible_width as i32;
        let pic_h = pic.format.visible_height as i32;

        if sys.pos >= 0 {
            sys.pos_y = if (sys.pos & SUBPICTURE_ALIGN_TOP) != 0 {
                0
            } else if (sys.pos & SUBPICTURE_ALIGN_BOTTOM) != 0 {
                dst_h - pic_h
            } else {
                (dst_h - pic_h) / 2
            };

            sys.pos_x = if (sys.pos & SUBPICTURE_ALIGN_LEFT) != 0 {
                0
            } else if (sys.pos & SUBPICTURE_ALIGN_RIGHT) != 0 {
                dst_w - pic_w
            } else {
                (dst_w - pic_w) / 2
            };
        }

        if sys.pos_x < 0 || sys.pos_y < 0 {
            sys.pos_x = sys.pos_x.max(0);
            sys.pos_y = sys.pos_y.max(0);
        }

        let global_alpha = sys.bar_graph.alpha.clamp(0, 255) as u32;
        blend_yuva(&mut dst, &pic, sys.pos_x, sys.pos_y, global_alpha);

        Ok(dst)
    }

    /// Returns a snapshot of the current `BarGraph` state.
    pub fn snapshot(&self) -> VlcResult<BarGraph> {
        let sys = self
            .sys
            .lock()
            .map_err(|_| VlcError::Generic("audiobargraph_v mutex poisoned".to_string()))?;
        Ok(sys.bar_graph.clone())
    }
}

fn value_as_i32(val: &VlcValue) -> VlcResult<i32> {
    match *val {
        VlcValue::Int(i) => Ok(i as i32),
        _ => Err(VlcError::BadVar),
    }
}

/// Software YUVA alpha blender matching `filter_Blend` behavior on matching-resolution planes.
fn blend_yuva(dst: &mut Picture, ovl: &Picture, pos_x: i32, pos_y: i32, global_alpha: u32) {
    if global_alpha == 0 || ovl.planes.len() < 4 || dst.planes.len() < 3 {
        return;
    }

    let ox = pos_x.max(0) as usize;
    let oy = pos_y.max(0) as usize;
    let dst_w = dst.format.visible_width;
    let dst_h = dst.format.visible_height;
    let ovl_w = ovl.format.visible_width;
    let ovl_h = ovl.format.visible_height;

    if ox >= dst_w || oy >= dst_h {
        return;
    }

    let copy_w = ovl_w.min(dst_w - ox);
    let copy_h = ovl_h.min(dst_h - oy);

    for py in 0..copy_h {
        let dy = oy + py;
        let a_row_ovl = py * ovl.planes[A_PLANE].pitch;
        let y_row_ovl = py * ovl.planes[Y_PLANE].pitch;
        let u_row_ovl = py * ovl.planes[U_PLANE].pitch;
        let v_row_ovl = py * ovl.planes[V_PLANE].pitch;

        for px in 0..copy_w {
            let dx = ox + px;
            let a_idx = a_row_ovl + px;
            if a_idx >= ovl.planes[A_PLANE].pixels.len() {
                continue;
            }
            let src_a = ovl.planes[A_PLANE].pixels[a_idx] as u32;
            let alpha = (src_a * global_alpha + 127) / 255;
            if alpha == 0 {
                continue;
            }
            let inv = 255 - alpha;

            let ovl_coords = [y_row_ovl + px, u_row_ovl + px, v_row_ovl + px];
            for plane_idx in 0..3 {
                let d_plane = &mut dst.planes[plane_idx];
                let o_plane = &ovl.planes[plane_idx];
                if dy >= d_plane.visible_lines || dx >= d_plane.pitch {
                    continue;
                }
                let d_idx = dy * d_plane.pitch + dx;
                let o_idx = ovl_coords[plane_idx];
                if d_idx < d_plane.pixels.len() && o_idx < o_plane.pixels.len() {
                    let bg = d_plane.pixels[d_idx] as u32;
                    let fg = o_plane.pixels[o_idx] as u32;
                    d_plane.pixels[d_idx] = ((bg * inv + fg * alpha + 127) / 255) as u8;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iec_scale_piecewise_boundaries() {
        assert_eq!(iec_scale(-80.0), 0.0);
        assert_eq!(iec_scale(-70.0), 0.0);
        assert!((iec_scale(-60.0) - 0.025).abs() < 1e-6);
        assert!((iec_scale(-50.0) - 0.075).abs() < 1e-6);
        assert!((iec_scale(-40.0) - 0.15).abs() < 1e-6);
        assert!((iec_scale(-30.0) - 0.3).abs() < 1e-6);
        assert!((iec_scale(-20.0) - 0.5).abs() < 1e-6);
        assert_eq!(iec_scale(0.0), 1.0);
    }

    #[test]
    fn parse_values_and_draw_dimensions() {
        let mut bg = BarGraph::default();
        bg.parse_values("1.0:0.1:0.0001:");
        assert_eq!(bg.nb_channels, 3);
        assert_eq!(bg.values[0], 400);
        assert_eq!(bg.values[1], (0.5_f32 * 400.0) as i32);
        assert_eq!(bg.values[2], 0);

        bg.draw();
        let pic = bg.pic.as_ref().expect("rendered YUVA picture");
        assert_eq!(pic.format.chroma, VLC_CODEC_YUVA);
        assert_eq!(pic.format.visible_width, 2 * 3 * 10 + 30);
        assert_eq!(pic.format.visible_height, 430);
        assert_eq!(pic.planes.len(), 4);
    }

    #[test]
    fn sub_source_callback_and_ephemeral_spu() {
        let cfg = FilterConfig {
            x: 15,
            y: 25,
            opacity: 200,
            position: -1,
            bar_width: 10,
            bar_height: 100,
            alarm: false,
            i_values: "0.5:0.25".to_string(),
        };
        let filter = AudioBarGraphFilter::open_sub(cfg).expect("open_sub");
        let spu = filter.filter_sub(vlc_tick_from_ms(100)).expect("subpicture");
        assert!(spu.ephemer);
        assert_eq!(spu.start, vlc_tick_from_ms(100));
        assert_eq!(spu.stop, VLC_TICK_INVALID);
        assert_eq!(spu.alpha, 200);
        assert_eq!(spu.regions.len(), 1);
        assert!(spu.regions[0].absolute);
        assert_eq!(spu.regions[0].x, 15);
        assert_eq!(spu.regions[0].y, 25);

        filter
            .bar_graph_callback("audiobargraph_v-opacity", &VlcValue::Int(0))
            .expect("set opacity 0");
        let cleared = filter.filter_sub(vlc_tick_from_ms(200)).expect("empty spu");
        assert!(cleared.regions.is_empty());
    }

    #[test]
    fn video_filter_rejects_mismatch_and_blends_overlay() {
        let fmt_in = VideoFormat::new(VLC_CODEC_YUVA, 320, 240);
        let fmt_mismatch = VideoFormat::new(VLC_CODEC_YUVA, 640, 480);
        assert!(AudioBarGraphFilter::open_video(
            fmt_in.clone(),
            fmt_mismatch,
            FilterConfig::default()
        )
        .is_err());

        let cfg = FilterConfig {
            position: SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT,
            bar_width: 10,
            bar_height: 100,
            alarm: true,
            i_values: "1.0".to_string(),
            ..FilterConfig::default()
        };
        let filter = AudioBarGraphFilter::open_video(fmt_in.clone(), fmt_in, cfg).expect("open_video");
        let src = Picture::new_yuva(320, 240).expect("src frame");
        let dst = filter.filter_video(&src).expect("filtered frame");
        assert!(dst.planes[Y_PLANE].pixels.iter().any(|&p| p != 0));
    }
}
