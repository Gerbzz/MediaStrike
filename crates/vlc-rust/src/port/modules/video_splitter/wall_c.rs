//! Pure-Rust port of `videolan/vlc` `modules/video_splitter/wall.c`.
//!
//! Video wall splitter module that partitions a single input video frame into
//! an `cols x rows` grid of rectangular video output tiles, optionally enabling
//! only a comma-separated subset of active windows and translating per-window
//! mouse coordinates back to the full-frame coordinate space.
//!
//! Provenance: ported from `modules/video_splitter/wall.c` in `videolan/vlc`
//! (Copyright (C) 2000-2009 VLC authors and VideoLAN, LGPL-2.1-or-later).

use std::collections::HashMap;

use crate::prelude::{
    VLC_TICK_INVALID, VlcError, VlcFourcc, VlcMeta, VlcRational, VlcResult, VlcTick, VlcValue,
};

/// Maximum number of rows supported by the wall splitter (`ROW_MAX`).
pub const ROW_MAX: usize = 15;

/// Maximum number of columns supported by the wall splitter (`COL_MAX`).
pub const COL_MAX: usize = 15;

/// Default number of columns (`wall-cols` default).
pub const DEFAULT_COLS: i32 = 3;

/// Default number of rows (`wall-rows` default).
pub const DEFAULT_ROWS: i32 = 3;

/// Module configuration prefix (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "wall-";

/// Module filter option names (`ppsz_filter_options`).
pub const FILTER_OPTIONS: &[&str] = &["cols", "rows", "active"];

/// Module metadata constants from `vlc_module_begin()`.
pub const MODULE_DESCRIPTION: &str = "Wall video filter";
pub const MODULE_SHORTNAME: &str = "Image wall";
pub const MODULE_CAPABILITY: &str = "video splitter";
pub const MODULE_SHORTCUT: &str = "wall";

/// Chroma subsampling ratio for a single image plane.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PlaneSubsampling {
    pub width_num: u32,
    pub width_den: u32,
    pub height_num: u32,
    pub height_den: u32,
}

impl PlaneSubsampling {
    pub const fn new(width_num: u32, width_den: u32, height_num: u32, height_den: u32) -> Self {
        Self {
            width_num,
            width_den,
            height_num,
            height_den,
        }
    }
}

/// Description of a chroma format (`vlc_chroma_description_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaDescription {
    pub plane_count: usize,
    pub planes: [PlaneSubsampling; 4],
    pub pixel_size: usize,
}

const FULL_PLANE: PlaneSubsampling = PlaneSubsampling::new(1, 1, 1, 1);
const HALF_XY_PLANE: PlaneSubsampling = PlaneSubsampling::new(1, 2, 1, 2);
const HALF_X_PLANE: PlaneSubsampling = PlaneSubsampling::new(1, 2, 1, 1);
const HALF_Y_PLANE: PlaneSubsampling = PlaneSubsampling::new(1, 1, 1, 2);
const QUARTER_XY_PLANE: PlaneSubsampling = PlaneSubsampling::new(1, 4, 1, 4);
const QUARTER_X_PLANE: PlaneSubsampling = PlaneSubsampling::new(1, 4, 1, 1);

/// Looks up chroma plane layout (`vlc_fourcc_GetChromaDescription`).
pub const fn vlc_fourcc_get_chroma_description(chroma: VlcFourcc) -> Option<ChromaDescription> {
    let bytes = chroma.to_bytes();
    match &bytes {
        // 4:2:0 planar (3 planes)
        b"I420" | b"IYUV" | b"YV12" | b"J420" => Some(ChromaDescription {
            plane_count: 3,
            planes: [FULL_PLANE, HALF_XY_PLANE, HALF_XY_PLANE, FULL_PLANE],
            pixel_size: 1,
        }),
        // 10/12/16-bit 4:2:0 planar (3 planes, 2 bytes/sample)
        b"I0AL" | b"I0AB" | b"I0CL" | b"I0CB" | b"I0FL" | b"I0FB" => Some(ChromaDescription {
            plane_count: 3,
            planes: [FULL_PLANE, HALF_XY_PLANE, HALF_XY_PLANE, FULL_PLANE],
            pixel_size: 2,
        }),
        // 4:2:0 semi-planar (2 planes)
        b"NV12" | b"NV21" => Some(ChromaDescription {
            plane_count: 2,
            planes: [FULL_PLANE, HALF_Y_PLANE, FULL_PLANE, FULL_PLANE],
            pixel_size: 1,
        }),
        b"P010" | b"P016" => Some(ChromaDescription {
            plane_count: 2,
            planes: [FULL_PLANE, HALF_Y_PLANE, FULL_PLANE, FULL_PLANE],
            pixel_size: 2,
        }),
        // 4:2:2 planar (3 planes)
        b"I422" | b"J422" => Some(ChromaDescription {
            plane_count: 3,
            planes: [FULL_PLANE, HALF_X_PLANE, HALF_X_PLANE, FULL_PLANE],
            pixel_size: 1,
        }),
        // 4:2:2 semi-planar (2 planes)
        b"NV16" | b"NV61" => Some(ChromaDescription {
            plane_count: 2,
            planes: [FULL_PLANE, FULL_PLANE, FULL_PLANE, FULL_PLANE],
            pixel_size: 1,
        }),
        // 4:4:0 planar (3 planes)
        b"I440" | b"J440" => Some(ChromaDescription {
            plane_count: 3,
            planes: [FULL_PLANE, HALF_Y_PLANE, HALF_Y_PLANE, FULL_PLANE],
            pixel_size: 1,
        }),
        // 4:4:4 planar (3 planes)
        b"I444" | b"J444" => Some(ChromaDescription {
            plane_count: 3,
            planes: [FULL_PLANE, FULL_PLANE, FULL_PLANE, FULL_PLANE],
            pixel_size: 1,
        }),
        // 4:1:0 / 4:1:1 planar (3 planes)
        b"I410" | b"YVU9" => Some(ChromaDescription {
            plane_count: 3,
            planes: [FULL_PLANE, QUARTER_XY_PLANE, QUARTER_XY_PLANE, FULL_PLANE],
            pixel_size: 1,
        }),
        b"I411" => Some(ChromaDescription {
            plane_count: 3,
            planes: [FULL_PLANE, QUARTER_X_PLANE, QUARTER_X_PLANE, FULL_PLANE],
            pixel_size: 1,
        }),
        // Packed YUV 4:2:2 (1 plane, 2 bytes/pixel)
        b"YUY2" | b"YUYV" | b"UYVY" | b"YVYU" | b"VYUY" => Some(ChromaDescription {
            plane_count: 1,
            planes: [FULL_PLANE, FULL_PLANE, FULL_PLANE, FULL_PLANE],
            pixel_size: 2,
        }),
        // Greyscale (1 plane, 1 byte/pixel)
        b"GREY" | b"Y800" | b"Y8  " => Some(ChromaDescription {
            plane_count: 1,
            planes: [FULL_PLANE, FULL_PLANE, FULL_PLANE, FULL_PLANE],
            pixel_size: 1,
        }),
        // Packed RGB formats (1 plane)
        b"RGB8" => Some(ChromaDescription {
            plane_count: 1,
            planes: [FULL_PLANE, FULL_PLANE, FULL_PLANE, FULL_PLANE],
            pixel_size: 1,
        }),
        b"RV15" | b"RV16" => Some(ChromaDescription {
            plane_count: 1,
            planes: [FULL_PLANE, FULL_PLANE, FULL_PLANE, FULL_PLANE],
            pixel_size: 2,
        }),
        b"RV24" => Some(ChromaDescription {
            plane_count: 1,
            planes: [FULL_PLANE, FULL_PLANE, FULL_PLANE, FULL_PLANE],
            pixel_size: 3,
        }),
        b"RV32" | b"RGBA" | b"ARGB" | b"BGRA" | b"ABGR" => Some(ChromaDescription {
            plane_count: 1,
            planes: [FULL_PLANE, FULL_PLANE, FULL_PLANE, FULL_PLANE],
            pixel_size: 4,
        }),
        _ => None,
    }
}

/// Video format descriptor (`video_format_t` subset used by video splitters).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
}

impl VideoFormat {
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            x_offset: 0,
            y_offset: 0,
            visible_width: width,
            visible_height: height,
            sar: VlcRational::new(1, 1),
        }
    }
}

/// Image plane buffer (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub pixel_pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl Plane {
    /// Allocates a zero-initialized plane buffer with tightly packed rows.
    pub fn new(lines: usize, pitch: usize, pixel_pitch: usize, visible_lines: usize, visible_pitch: usize) -> Self {
        Self {
            pixels: vec![0u8; lines.saturating_mul(pitch)],
            lines,
            pitch,
            pixel_pitch,
            visible_lines,
            visible_pitch,
        }
    }
}

/// Decoded video frame (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VideoPicture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub date: VlcTick,
    pub force: bool,
    pub progressive: bool,
    pub top_field_first: bool,
    pub nb_fields: u32,
    pub meta: VlcMeta,
}

impl VideoPicture {
    /// Allocates a picture matching `format` using its chroma plane layout.
    pub fn from_format(format: VideoFormat) -> VlcResult<Self> {
        let desc = vlc_fourcc_get_chroma_description(format.chroma).ok_or_else(|| {
            VlcError::Unsupported(format!("unsupported chroma {}", format.chroma))
        })?;
        if desc.plane_count == 0 {
            return Err(VlcError::Generic("chroma has zero planes".to_string()));
        }

        let mut planes = Vec::with_capacity(desc.plane_count);
        for sub in desc.planes.iter().take(desc.plane_count) {
            let lines = (format.height as usize)
                .saturating_mul(sub.height_num as usize)
                / (sub.height_den.max(1) as usize);
            let visible_lines = (format.visible_height as usize)
                .saturating_mul(sub.height_num as usize)
                / (sub.height_den.max(1) as usize);
            let row_pixels = (format.width as usize)
                .saturating_mul(sub.width_num as usize)
                / (sub.width_den.max(1) as usize);
            let visible_row_pixels = (format.visible_width as usize)
                .saturating_mul(sub.width_num as usize)
                / (sub.width_den.max(1) as usize);

            // Semi-planar formats (NV12/NV21/P010/NV16/NV61) interleave U/V samples in plane 1.
            let pixel_pitch = if desc.plane_count == 2 && planes.len() == 1 {
                desc.pixel_size * 2
            } else {
                desc.pixel_size
            };
            let pitch = row_pixels.saturating_mul(pixel_pitch);
            let visible_pitch = visible_row_pixels.saturating_mul(pixel_pitch);

            planes.push(Plane::new(
                lines,
                pitch,
                pixel_pitch,
                visible_lines,
                visible_pitch,
            ));
        }

        Ok(Self {
            format,
            planes,
            date: VLC_TICK_INVALID,
            force: false,
            progressive: false,
            top_field_first: false,
            nb_fields: 2,
            meta: VlcMeta::new(),
        })
    }
}

/// Copies visible pixel rectangle from `src` starting at `src_offset` into `dst` (`plane_CopyPixels`).
fn plane_copy_pixels(dst: &mut Plane, src: &Plane, src_offset: usize) {
    let lines = dst.visible_lines.min(src.visible_lines);
    let pitch = dst.visible_pitch.min(src.visible_pitch);

    if lines == 0 || pitch == 0 {
        return;
    }

    for line in 0..lines {
        let s_start = src_offset.saturating_add(line.saturating_mul(src.pitch));
        let s_end = s_start.saturating_add(pitch);
        let d_start = line.saturating_mul(dst.pitch);
        let d_end = d_start.saturating_add(pitch);

        if s_end > src.pixels.len() || d_end > dst.pixels.len() {
            break;
        }
        dst.pixels[d_start..d_end].copy_from_slice(&src.pixels[s_start..s_end]);
    }
}

/// Copies timing and field properties between pictures (`picture_CopyProperties`).
fn picture_copy_properties(dst: &mut VideoPicture, src: &VideoPicture) {
    dst.date = src.date;
    dst.force = src.force;
    dst.progressive = src.progressive;
    dst.top_field_first = src.top_field_first;
    dst.nb_fields = src.nb_fields;
    dst.meta = src.meta.clone();
}

/// Window mouse event (`vlc_window_mouse_event_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MouseEventKind {
    Moved,
    Pressed,
    Released,
    DoubleClick,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct WindowMouseEvent {
    pub kind: MouseEventKind,
    pub x: i32,
    pub y: i32,
    pub button_mask: u32,
}

/// Configuration for the Wall splitter (`wall-cols`, `wall-rows`, `wall-active`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WallConfig {
    pub cols: i32,
    pub rows: i32,
    pub active: Option<String>,
}

impl Default for WallConfig {
    fn default() -> Self {
        Self {
            cols: DEFAULT_COLS,
            rows: DEFAULT_ROWS,
            active: None,
        }
    }
}

impl WallConfig {
    /// Builds a `WallConfig` from a VLC option map (`config_ChainParse` + `var_CreateGet*`).
    /// Accepts keys with or without the `"wall-"` prefix.
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> Self {
        let mut cfg = Self::default();

        if let Some(v) = get_var(vars, "cols") {
            match v {
                VlcValue::Int(i) => cfg.cols = (*i).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
                VlcValue::String(s) => cfg.cols = c_atoi(s),
                _ => {}
            }
        }

        if let Some(v) = get_var(vars, "rows") {
            match v {
                VlcValue::Int(i) => cfg.rows = (*i).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
                VlcValue::String(s) => cfg.rows = c_atoi(s),
                _ => {}
            }
        }

        if let Some(VlcValue::String(s)) = get_var(vars, "active") {
            if !s.is_empty() {
                cfg.active = Some(s.clone());
            }
        }

        cfg
    }
}

fn get_var<'a>(vars: &'a HashMap<String, VlcValue>, name: &str) -> Option<&'a VlcValue> {
    let prefixed = format!("{CFG_PREFIX}{name}");
    vars.get(&prefixed).or_else(|| vars.get(name))
}

/// C-compatible `atoi` implementation used for `wall-active` index parsing.
fn c_atoi(s: &str) -> i32 {
    let mut chars = s.trim_start().chars().peekable();
    let mut sign: i64 = 1;
    match chars.peek() {
        Some('+') => {
            chars.next();
        }
        Some('-') => {
            sign = -1;
            chars.next();
        }
        _ => {}
    }

    let mut acc: i64 = 0;
    for ch in chars {
        if let Some(digit) = ch.to_digit(10) {
            acc = acc.saturating_mul(10).saturating_add(i64::from(digit));
        } else {
            break;
        }
    }

    (acc.saturating_mul(sign)).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

/// Output cell geometry and state (`wall_output_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WallOutput {
    pub active: bool,
    pub output_index: Option<usize>,
    pub width: u32,
    pub height: u32,
    pub left: u32,
    pub top: u32,
}

/// Per-output video configuration (`video_splitter_output_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WallSplitterOutput {
    pub fmt: VideoFormat,
    pub module: Option<String>,
}

/// Wall video splitter (`video_splitter_t` + `video_splitter_sys_t`).
#[derive(Debug, Clone)]
pub struct WallSplitter {
    pub fmt: VideoFormat,
    pub outputs: Vec<WallSplitterOutput>,
    pub cols: usize,
    pub rows: usize,
    grid: [[WallOutput; ROW_MAX]; COL_MAX],
}

impl WallSplitter {
    /// Allocates and initializes a Wall splitter (`Open`).
    pub fn open(fmt: VideoFormat, cfg: &WallConfig) -> VlcResult<Self> {
        let chroma = vlc_fourcc_get_chroma_description(fmt.chroma);
        match chroma {
            Some(desc) if desc.plane_count > 0 => {}
            _ => {
                return Err(VlcError::Generic(format!(
                    "unsupported or unknown chroma: {}",
                    fmt.chroma
                )));
            }
        }

        let cols = cfg.cols.clamp(1, COL_MAX as i32) as usize;
        let rows = cfg.rows.clamp(1, ROW_MAX as i32) as usize;

        let active_str = cfg.active.as_deref().filter(|s| !s.is_empty());
        let mut active_flags = [active_str.is_none(); COL_MAX * ROW_MAX];

        if let Some(mut remaining) = active_str {
            while !remaining.is_empty() {
                let (token, next) = match remaining.split_once(',') {
                    Some((head, tail)) => (head, tail),
                    None => (remaining, ""),
                };
                let index = c_atoi(token);
                if index >= 0 && (index as usize) < COL_MAX * ROW_MAX {
                    active_flags[index as usize] = true;
                }
                remaining = next;
            }
        }

        let mut grid = [[WallOutput::default(); ROW_MAX]; COL_MAX];
        let mut active_count: usize = 0;
        let mut top: u32 = 0;

        for y in 0..rows {
            let rem_rows = (rows - y) as u32;
            let height = (fmt.visible_height.saturating_sub(top) / rem_rows) & !1;

            let mut left: u32 = 0;
            for x in 0..cols {
                let rem_cols = (cols - x) as u32;
                let width = (fmt.visible_width.saturating_sub(left) / rem_cols) & !1;

                let is_active = active_flags[y * cols + x];
                grid[x][y] = WallOutput {
                    active: is_active,
                    output_index: None,
                    width,
                    height,
                    left,
                    top,
                };

                if is_active {
                    active_count += 1;
                }
                left = left.saturating_add(width);
            }
            top = top.saturating_add(height);
        }

        if active_count == 0 {
            return Err(VlcError::Generic("No active video output".to_string()));
        }

        let mut outputs = Vec::with_capacity(active_count);
        let mut output_idx: usize = 0;
        for y in 0..rows {
            for x in 0..cols {
                let cell = &mut grid[x][y];
                if !cell.active {
                    continue;
                }
                cell.output_index = Some(output_idx);
                output_idx += 1;

                let mut out_fmt = fmt.clone();
                out_fmt.width = cell.width;
                out_fmt.visible_width = cell.width;
                out_fmt.height = cell.height;
                out_fmt.visible_height = cell.height;
                out_fmt.sar = fmt.sar;

                outputs.push(WallSplitterOutput {
                    fmt: out_fmt,
                    module: None,
                });
            }
        }

        Ok(Self {
            fmt,
            outputs,
            cols,
            rows,
            grid,
        })
    }

    /// Initializes a Wall splitter from a VLC configuration variable map.
    pub fn open_from_vars(fmt: VideoFormat, vars: &HashMap<String, VlcValue>) -> VlcResult<Self> {
        let cfg = WallConfig::from_vars(vars);
        Self::open(fmt, &cfg)
    }

    /// Returns the configured active output descriptors.
    pub fn outputs(&self) -> &[WallSplitterOutput] {
        &self.outputs
    }

    /// Returns the number of active output windows.
    pub fn output_count(&self) -> usize {
        self.outputs.len()
    }

    /// Returns the cell metadata at `(col, row)`, or `None` if out of range.
    pub fn cell(&self, col: usize, row: usize) -> Option<&WallOutput> {
        if col < self.cols && row < self.rows {
            Some(&self.grid[col][row])
        } else {
            None
        }
    }

    /// Allocates fresh destination pictures for all active outputs (`video_splitter_NewPicture`).
    pub fn new_pictures(&self) -> VlcResult<Vec<VideoPicture>> {
        let mut pics = Vec::with_capacity(self.outputs.len());
        for out in &self.outputs {
            pics.push(VideoPicture::from_format(out.fmt.clone())?);
        }
        Ok(pics)
    }

    /// Splits `src` into newly allocated active output pictures (`Filter`).
    pub fn filter(&self, src: &VideoPicture) -> VlcResult<Vec<VideoPicture>> {
        let mut dst = self.new_pictures()?;
        self.filter_into(&mut dst, src)?;
        Ok(dst)
    }

    /// Splits `src` into caller-supplied destination pictures (`Filter`).
    pub fn filter_into(&self, dst: &mut [VideoPicture], src: &VideoPicture) -> VlcResult<()> {
        if dst.len() < self.outputs.len() {
            return Err(VlcError::InvalidArg(format!(
                "expected at least {} destination pictures, got {}",
                self.outputs.len(),
                dst.len()
            )));
        }

        if src.planes.is_empty() {
            return Err(VlcError::Generic("source picture has zero planes".to_string()));
        }

        let p0 = &src.planes[0];
        if p0.visible_pitch == 0 || p0.visible_lines == 0 {
            return Err(VlcError::Generic(
                "source picture plane 0 has zero visible dimensions".to_string(),
            ));
        }

        for y in 0..self.rows {
            for x in 0..self.cols {
                let cell = &self.grid[x][y];
                if !cell.active {
                    continue;
                }
                let out_idx = cell
                    .output_index
                    .ok_or_else(|| VlcError::Generic("active cell missing output index".to_string()))?;
                let dst_pic = &mut dst[out_idx];

                if dst_pic.planes.len() < src.planes.len() {
                    return Err(VlcError::Generic(
                        "destination picture plane count mismatch".to_string(),
                    ));
                }

                for (i, p) in src.planes.iter().enumerate() {
                    let i_y = (cell.top as usize).saturating_mul(p.visible_pitch) / p0.visible_pitch;
                    let i_x = (cell.left as usize).saturating_mul(p.visible_lines) / p0.visible_lines;

                    let offset = i_y
                        .saturating_mul(p.pitch)
                        .saturating_add(i_x.saturating_mul(p.pixel_pitch));
                    plane_copy_pixels(&mut dst_pic.planes[i], p, offset);
                }

                picture_copy_properties(dst_pic, src);
            }
        }

        Ok(())
    }

    /// Translates a mouse event in output window `output_index` to full-frame coordinates (`Mouse`).
    pub fn mouse(&self, output_index: usize, ev: &mut WindowMouseEvent) -> VlcResult<()> {
        for y in 0..self.rows {
            for x in 0..self.cols {
                let cell = &self.grid[x][y];
                if cell.active && cell.output_index == Some(output_index) {
                    ev.x = ev.x.saturating_add(cell.left as i32);
                    ev.y = ev.y.saturating_add(cell.top as i32);
                    return Ok(());
                }
            }
        }

        Err(VlcError::InvalidArg(format!(
            "invalid wall output index: {output_index}"
        )))
    }

    /// Terminates the splitter (`Close`).
    pub fn close(self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rv32() -> VlcFourcc {
        VlcFourcc::from_bytes(*b"RV32")
    }

    fn i420() -> VlcFourcc {
        VlcFourcc::from_bytes(*b"I420")
    }

    #[test]
    fn open_clips_dimensions_and_enforces_even_tile_sizes() {
        let fmt = VideoFormat::new(i420(), 1920, 1080);
        let cfg = WallConfig {
            cols: 99,
            rows: 0,
            active: None,
        };
        let splitter = WallSplitter::open(fmt, &cfg).expect("open should succeed");
        assert_eq!(splitter.cols, COL_MAX);
        assert_eq!(splitter.rows, 1);
        assert_eq!(splitter.output_count(), COL_MAX);

        let mut total_w = 0;
        for c in 0..splitter.cols {
            let cell = splitter.cell(c, 0).unwrap();
            assert_eq!(cell.width % 2, 0);
            assert_eq!(cell.height, 1080);
            assert_eq!(cell.left, total_w);
            total_w += cell.width;
        }
        assert_eq!(total_w, 1920);
    }

    #[test]
    fn open_parses_active_list_and_maps_mouse_coordinates() {
        let fmt = VideoFormat::new(rv32(), 120, 80);
        let cfg = WallConfig {
            cols: 3,
            rows: 2,
            active: Some("1,4,999,-1".to_string()),
        };
        let splitter = WallSplitter::open(fmt, &cfg).expect("open should succeed");
        assert_eq!(splitter.output_count(), 2);

        // Index 1 -> (col=1, row=0) -> left=40, top=0
        // Index 4 -> (col=1, row=1) -> left=40, top=40
        assert_eq!(splitter.cell(0, 0).unwrap().active, false);
        assert_eq!(splitter.cell(1, 0).unwrap().output_index, Some(0));
        assert_eq!(splitter.cell(1, 1).unwrap().output_index, Some(1));

        let mut ev = WindowMouseEvent {
            kind: MouseEventKind::Moved,
            x: 10,
            y: 15,
            button_mask: 0,
        };
        splitter.mouse(1, &mut ev).expect("valid output index");
        assert_eq!(ev.x, 50);
        assert_eq!(ev.y, 55);

        assert!(splitter.mouse(2, &mut ev).is_err());
    }

    #[test]
    fn open_rejects_unknown_chroma_and_no_active_outputs() {
        let bad_fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"XXXX"), 64, 64);
        assert!(WallSplitter::open(bad_fmt, &WallConfig::default()).is_err());

        let fmt = VideoFormat::new(rv32(), 64, 64);
        let cfg = WallConfig {
            cols: 2,
            rows: 2,
            active: Some("250".to_string()),
        };
        assert!(WallSplitter::open(fmt, &cfg).is_err());
    }

    #[test]
    fn filter_splits_planes_and_copies_properties() {
        let fmt = VideoFormat::new(i420(), 8, 8);
        let cfg = WallConfig {
            cols: 2,
            rows: 2,
            active: Some("0,3".to_string()),
        };
        let splitter = WallSplitter::open(fmt.clone(), &cfg).expect("open should succeed");

        let mut src = VideoPicture::from_format(fmt).expect("picture allocation");
        src.date = 42_000;
        src.progressive = true;
        src.nb_fields = 1;
        src.meta.set("title", "wall-test");

        // Fill Y plane (8x8) with y * 10 + x, and U/V planes (4x4) with distinct markers.
        for y in 0..8 {
            for x in 0..8 {
                src.planes[0].pixels[y * 8 + x] = (y * 10 + x) as u8;
            }
        }
        for y in 0..4 {
            for x in 0..4 {
                src.planes[1].pixels[y * 4 + x] = (100 + y * 4 + x) as u8;
                src.planes[2].pixels[y * 4 + x] = (200 + y * 4 + x) as u8;
            }
        }

        let outputs = splitter.filter(&src).expect("filter should succeed");
        assert_eq!(outputs.len(), 2);

        // Output 0 is top-left (x=0..4, y=0..4)
        assert_eq!(outputs[0].date, 42_000);
        assert!(outputs[0].progressive);
        assert_eq!(outputs[0].nb_fields, 1);
        assert_eq!(outputs[0].meta.get("title"), Some("wall-test"));
        assert_eq!(&outputs[0].planes[0].pixels[0..4], &[0, 1, 2, 3]);
        assert_eq!(&outputs[0].planes[0].pixels[4..8], &[10, 11, 12, 13]);
        assert_eq!(&outputs[0].planes[1].pixels[0..2], &[100, 101]);

        // Output 1 is bottom-right (index 3 -> x=4..8, y=4..8)
        assert_eq!(&outputs[1].planes[0].pixels[0..4], &[44, 45, 46, 47]);
        assert_eq!(&outputs[1].planes[0].pixels[12..16], &[74, 75, 76, 77]);
        assert_eq!(&outputs[1].planes[1].pixels[0..2], &[110, 111]);
        assert_eq!(&outputs[1].planes[2].pixels[2..4], &[214, 215]);
    }
}
