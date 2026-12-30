//! Pure-Rust port of `videolan/vlc` `modules/spu/mosaic.c` — Mosaic video subpicture source plugin.
//!
//! Upstream source: `modules/spu/mosaic.c` (VLC authors and VideoLAN, 2004–2008;
//! Antoine Cellerier, Christophe Massiot).
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use std::collections::VecDeque;
use std::sync::Mutex;

use crate::prelude::*;

/// Module configuration prefix (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "mosaic-";

/// Maximum age past scheduled display time before an isolated frame is dropped (`BLANK_DELAY`).
pub const BLANK_DELAY: VlcTick = vlc_tick_from_sec(1);

/// Subpicture alignment flags from `include/vlc_subpicture.h`.
pub const SUBPICTURE_ALIGN_CENTER: i32 = 0;
pub const SUBPICTURE_ALIGN_LEFT: i32 = 0x1;
pub const SUBPICTURE_ALIGN_RIGHT: i32 = 0x2;
pub const SUBPICTURE_ALIGN_TOP: i32 = 0x4;
pub const SUBPICTURE_ALIGN_BOTTOM: i32 = 0x8;

/// Supported alignment integer values (`pi_align_values`).
pub const ALIGN_VALUES: [i32; 9] = [
    SUBPICTURE_ALIGN_CENTER,
    SUBPICTURE_ALIGN_LEFT,
    SUBPICTURE_ALIGN_RIGHT,
    SUBPICTURE_ALIGN_TOP,
    SUBPICTURE_ALIGN_BOTTOM,
    SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT,
    SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_RIGHT,
    SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_LEFT,
    SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_RIGHT,
];

/// Human-readable descriptions corresponding to [`ALIGN_VALUES`] (`ppsz_align_descriptions`).
pub const ALIGN_DESCRIPTIONS: [&str; 9] = [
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

/// Supported positioning integer values (`pi_pos_values`).
pub const POS_VALUES: [i32; 3] = [0, 1, 2];

/// Human-readable descriptions corresponding to [`POS_VALUES`] (`ppsz_pos_descriptions`).
pub const POS_DESCRIPTIONS: [&str; 3] = ["auto", "fixed", "offsets"];

/// Filter option keys (`ppsz_filter_options`).
pub const FILTER_OPTIONS: [&str; 16] = [
    "alpha",
    "height",
    "width",
    "align",
    "xoffset",
    "yoffset",
    "borderw",
    "borderh",
    "position",
    "rows",
    "cols",
    "keep-aspect-ratio",
    "keep-picture",
    "order",
    "offsets",
    "delay",
];

/// Chroma FourCC codes used during mosaic element conversion.
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");

/// Mosaic positioning method (`position_auto`, `position_fixed`, `position_offsets`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum MosaicPosition {
    #[default]
    Auto = 0,
    Fixed = 1,
    Offsets = 2,
}

impl MosaicPosition {
    /// Converts a raw integer option value into a [`MosaicPosition`].
    pub fn from_i32(value: i32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Auto),
            1 => Ok(Self::Fixed),
            2 => Ok(Self::Offsets),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid mosaic position value: {value}"
            ))),
        }
    }

    /// Returns the human-readable description matching `ppsz_pos_descriptions`.
    pub const fn description(self) -> &'static str {
        POS_DESCRIPTIONS[self as usize]
    }
}

/// Normalizes conflicting horizontal alignment combinations (`LEFT | RIGHT`),
/// matching `CreateFilter` and `MosaicCallback`.
pub const fn normalize_align(align: i32) -> i32 {
    if align == (SUBPICTURE_ALIGN_RIGHT | SUBPICTURE_ALIGN_LEFT)
        || align == (SUBPICTURE_ALIGN_RIGHT | SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_TOP)
    {
        SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT
    } else {
        align
    }
}

/// Returns the description string for an alignment value if it is in [`ALIGN_VALUES`].
pub fn align_description(align: i32) -> Option<&'static str> {
    ALIGN_VALUES
        .iter()
        .position(|&v| v == align)
        .map(|idx| ALIGN_DESCRIPTIONS[idx])
}

/// Parses `--mosaic-order` comma-separated picture IDs.
pub fn parse_order(order: &str) -> Vec<String> {
    if order.is_empty() {
        return Vec::new();
    }
    order.split(',').map(str::to_string).collect()
}

/// Parses `--mosaic-offsets` (`"x1,y1,x2,y2,..."`) into paired X and Y coordinate lists.
///
/// Matches `mosaic_ParseSetOffsets` for well-formed comma-separated pairs while safely
/// rejecting truncated/non-numeric tokens instead of reading past string bounds.
pub fn parse_offsets(offsets: &str) -> VlcResult<(Vec<i32>, Vec<i32>)> {
    if offsets.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }

    let tokens: Vec<&str> = offsets.split(',').collect();
    if tokens.len() % 2 != 0 {
        return Err(VlcError::InvalidArg(format!(
            "mosaic-offsets must contain x,y pairs: {offsets:?}"
        )));
    }

    let mut xs = Vec::with_capacity(tokens.len() / 2);
    let mut ys = Vec::with_capacity(tokens.len() / 2);
    for pair in tokens.chunks_exact(2) {
        let x = pair[0].trim().parse::<i32>().map_err(|e| {
            VlcError::InvalidArg(format!("invalid mosaic x offset {:?}: {e}", pair[0]))
        })?;
        let y = pair[1].trim().parse::<i32>().map_err(|e| {
            VlcError::InvalidArg(format!("invalid mosaic y offset {:?}: {e}", pair[1]))
        })?;
        xs.push(x);
        ys.push(y);
    }

    Ok((xs, ys))
}

/// Video format descriptor (`video_format_t` subset used by `mosaic.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
}

impl VideoFormat {
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
        }
    }
}

/// Decoded picture frame (`picture_t` subset used by `mosaic.c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub date: VlcTick,
    pub data: Vec<u8>,
}

impl Picture {
    pub fn new(format: VideoFormat, date: VlcTick, data: Vec<u8>) -> Self {
        Self { format, date, data }
    }
}

/// Elementary stream queue bridged from `mosaic-bridge` (`bridged_es_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgedEs {
    pub pictures: VecDeque<Picture>,
    pub empty: bool,
    pub id: Option<String>,
    pub alpha: i32,
    pub x: i32,
    pub y: i32,
}

impl Default for BridgedEs {
    fn default() -> Self {
        Self {
            pictures: VecDeque::new(),
            empty: false,
            id: None,
            alpha: 255,
            x: -1,
            y: -1,
        }
    }
}

/// Shared mosaic bridge state (`bridge_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bridge {
    pub es: Vec<BridgedEs>,
}

/// Output subpicture region (`subpicture_region_t` subset).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubpictureRegion {
    pub picture: Picture,
    pub format: VideoFormat,
    pub absolute: bool,
    pub in_window: bool,
    pub x: i32,
    pub y: i32,
    pub align: i32,
    pub alpha: i32,
}

/// Output subpicture produced by [`MosaicFilter::filter`] (`subpicture_t` subset).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subpicture {
    pub channel: i32,
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
    pub alpha: i32,
    pub original_picture_width: u32,
    pub original_picture_height: u32,
    pub regions: Vec<SubpictureRegion>,
}

/// Abstraction for `image_Convert` scaling and chroma conversion.
pub trait ImageConverter {
    fn convert(&self, src: &Picture, fmt_in: &VideoFormat, fmt_out: &VideoFormat) -> Option<Picture>;
}

/// Default pure-Rust [`ImageConverter`] updating format metadata and performing
/// nearest-neighbor resampling when raw packed pixel buffers match `width * height * bpp`.
#[derive(Debug, Default, Copy, Clone)]
pub struct DefaultImageConverter;

impl ImageConverter for DefaultImageConverter {
    fn convert(
        &self,
        src: &Picture,
        fmt_in: &VideoFormat,
        fmt_out: &VideoFormat,
    ) -> Option<Picture> {
        if fmt_out.width == 0 || fmt_out.height == 0 {
            return None;
        }
        let bpp_in = bytes_per_pixel_hint(fmt_in.chroma);
        let bpp_out = bytes_per_pixel_hint(fmt_out.chroma);
        let expected_in = (fmt_in.width as usize)
            .saturating_mul(fmt_in.height as usize)
            .saturating_mul(bpp_in);

        let data = if src.data.is_empty() || fmt_in.width == 0 || fmt_in.height == 0 {
            Vec::new()
        } else if bpp_in == bpp_out && src.data.len() == expected_in {
            let mut out = vec![
                0u8;
                (fmt_out.width as usize)
                    .saturating_mul(fmt_out.height as usize)
                    .saturating_mul(bpp_out)
            ];
            for y in 0..fmt_out.height {
                let sy = ((y as u64 * fmt_in.height as u64) / fmt_out.height as u64) as usize;
                for x in 0..fmt_out.width {
                    let sx = ((x as u64 * fmt_in.width as u64) / fmt_out.width as u64) as usize;
                    let src_idx = (sy * fmt_in.width as usize + sx) * bpp_in;
                    let dst_idx = (y as usize * fmt_out.width as usize + x as usize) * bpp_out;
                    out[dst_idx..dst_idx + bpp_out]
                        .copy_from_slice(&src.data[src_idx..src_idx + bpp_out]);
                }
            }
            out
        } else {
            src.data.clone()
        };

        Some(Picture {
            format: *fmt_out,
            date: src.date,
            data,
        })
    }
}

const fn bytes_per_pixel_hint(chroma: VlcFourcc) -> usize {
    if chroma.0 == VLC_CODEC_YUVA.0 || chroma.0 == VLC_CODEC_RGBA.0 {
        4
    } else {
        1
    }
}

/// Initial configuration matching `vlc_module_begin()` defaults in `modules/spu/mosaic.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MosaicConfig {
    pub alpha: i32,
    pub height: u32,
    pub width: u32,
    pub align: i32,
    pub xoffset: i32,
    pub yoffset: i32,
    pub borderw: i32,
    pub borderh: i32,
    pub position: MosaicPosition,
    pub rows: i32,
    pub cols: i32,
    pub keep_aspect_ratio: bool,
    pub keep_picture: bool,
    pub order: String,
    pub offsets: String,
    pub delay_ms: i32,
}

impl Default for MosaicConfig {
    fn default() -> Self {
        Self {
            alpha: 255,
            height: 100,
            width: 100,
            align: SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT,
            xoffset: 0,
            yoffset: 0,
            borderw: 0,
            borderh: 0,
            position: MosaicPosition::Auto,
            rows: 2,
            cols: 2,
            keep_aspect_ratio: false,
            keep_picture: false,
            order: String::new(),
            offsets: String::new(),
            delay_ms: 0,
        }
    }
}

/// Internal filter descriptor state (`filter_sys_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MosaicState {
    pub has_image_handler: bool,
    pub position: MosaicPosition,
    pub ar: bool,
    pub keep: bool,
    pub width: u32,
    pub height: u32,
    pub cols: i32,
    pub rows: i32,
    pub align: i32,
    pub xoffset: i32,
    pub yoffset: i32,
    pub borderw: i32,
    pub borderh: i32,
    pub alpha: i32,
    pub order: Vec<String>,
    pub x_offsets: Vec<i32>,
    pub y_offsets: Vec<i32>,
    pub delay: VlcTick,
}

impl MosaicState {
    /// Initializes filter state from [`MosaicConfig`], mirroring `CreateFilter`.
    pub fn from_config(cfg: &MosaicConfig) -> VlcResult<Self> {
        let order = parse_order(&cfg.order);
        let (x_offsets, y_offsets) = parse_offsets(&cfg.offsets)?;
        Ok(Self {
            has_image_handler: !cfg.keep_picture,
            position: cfg.position,
            ar: cfg.keep_aspect_ratio,
            keep: cfg.keep_picture,
            width: cfg.width,
            height: cfg.height,
            cols: cfg.cols.max(1),
            rows: cfg.rows.max(1),
            align: normalize_align(cfg.align),
            xoffset: cfg.xoffset.max(0),
            yoffset: cfg.yoffset.max(0),
            borderw: cfg.borderw.max(0),
            borderh: cfg.borderh.max(0),
            alpha: cfg.alpha.clamp(0, 255),
            order,
            x_offsets,
            y_offsets,
            delay: vlc_tick_from_ms(cfg.delay_ms.max(0) as i64),
        })
    }
}

/// Thread-safe Mosaic video subpicture source filter (`filter_t` + `filter_sys_t`).
#[derive(Debug)]
pub struct MosaicFilter {
    state: Mutex<MosaicState>,
}

impl MosaicFilter {
    /// Creates a new [`MosaicFilter`] from [`MosaicConfig`] (`CreateFilter`).
    pub fn create(cfg: &MosaicConfig) -> VlcResult<Self> {
        let state = MosaicState::from_config(cfg)?;
        Ok(Self {
            state: Mutex::new(state),
        })
    }

    /// Returns a snapshot of the current filter state.
    pub fn state_snapshot(&self) -> VlcResult<MosaicState> {
        let guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("mosaic mutex poisoned".to_string()))?;
        Ok(guard.clone())
    }

    /// Updates a runtime variable (`MosaicCallback`).
    ///
    /// Accepts either `"mosaic-<name>"` or `"<name>"`.
    pub fn set_var(&self, var_name: &str, newval: VlcValue) -> VlcResult<()> {
        let name = var_name.strip_prefix(CFG_PREFIX).unwrap_or(var_name);
        let mut sys = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("mosaic mutex poisoned".to_string()))?;

        match name {
            "alpha" => {
                sys.alpha = (value_as_i64(&newval)? as i32).clamp(0, 255);
            }
            "height" => {
                let v = value_as_i64(&newval)?;
                sys.height = u32::try_from(v)
                    .map_err(|_| VlcError::InvalidArg(format!("invalid mosaic height: {v}")))?;
            }
            "width" => {
                let v = value_as_i64(&newval)?;
                sys.width = u32::try_from(v)
                    .map_err(|_| VlcError::InvalidArg(format!("invalid mosaic width: {v}")))?;
            }
            "xoffset" => {
                sys.xoffset = (value_as_i64(&newval)? as i32).max(0);
            }
            "yoffset" => {
                sys.yoffset = (value_as_i64(&newval)? as i32).max(0);
            }
            "align" => {
                let raw = normalize_align(value_as_i64(&newval)? as i32);
                if align_description(raw).is_none() {
                    return Err(VlcError::InvalidArg(format!(
                        "invalid mosaic alignment: {raw}"
                    )));
                }
                sys.align = raw;
            }
            "borderw" => {
                sys.borderw = (value_as_i64(&newval)? as i32).max(0);
            }
            "borderh" => {
                sys.borderh = (value_as_i64(&newval)? as i32).max(0);
            }
            "position" => {
                sys.position = MosaicPosition::from_i32(value_as_i64(&newval)? as i32)?;
            }
            "rows" => {
                sys.rows = (value_as_i64(&newval)? as i32).max(1);
            }
            "cols" => {
                sys.cols = (value_as_i64(&newval)? as i32).max(1);
            }
            "order" => {
                let s = value_as_str(&newval)?;
                sys.order = parse_order(s);
            }
            "offsets" => {
                let s = value_as_str(&newval)?;
                let (xs, ys) = parse_offsets(s)?;
                sys.x_offsets = xs;
                sys.y_offsets = ys;
            }
            "keep-aspect-ratio" => {
                sys.ar = value_as_bool(&newval)?;
            }
            "keep-picture" => {
                sys.keep = value_as_bool(&newval)?;
                if !sys.keep && !sys.has_image_handler {
                    sys.has_image_handler = true;
                }
            }
            "delay" => {
                sys.delay = vlc_tick_from_ms(value_as_i64(&newval)?.max(0));
            }
            _ => {
                return Err(VlcError::NoVar);
            }
        }

        Ok(())
    }

    /// Generates a composite mosaic [`Subpicture`] for timestamp `date` (`Filter`),
    /// using [`DefaultImageConverter`] when scaling/chroma conversion is enabled.
    pub fn filter(&self, bridge: Option<&mut Bridge>, date: VlcTick) -> VlcResult<Subpicture> {
        let converter = DefaultImageConverter;
        self.filter_with_converter(bridge, date, &converter)
    }

    /// Generates a composite mosaic [`Subpicture`] for timestamp `date` using a caller-supplied
    /// [`ImageConverter`].
    pub fn filter_with_converter<C: ImageConverter>(
        &self,
        bridge: Option<&mut Bridge>,
        date: VlcTick,
        converter: &C,
    ) -> VlcResult<Subpicture> {
        let mut sys = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("mosaic mutex poisoned".to_string()))?;

        let mut spu = Subpicture {
            channel: 0,
            start: date,
            stop: VLC_TICK_INVALID,
            ephemer: true,
            alpha: sys.alpha,
            original_picture_width: sys.width,
            original_picture_height: sys.height,
            regions: Vec::new(),
        };

        let Some(bridge) = bridge else {
            return Ok(spu);
        };

        if sys.position == MosaicPosition::Offsets && sys.x_offsets.len() != sys.order.len() {
            sys.position = MosaicPosition::Auto;
        }

        if sys.position == MosaicPosition::Auto {
            let mut numpics = sys.order.len() as i32;
            for es in &bridge.es {
                if !es.empty {
                    numpics += 1;
                    if !sys.order.is_empty() {
                        if let Some(es_id) = es.id.as_deref() {
                            if sys.order.iter().any(|ord| ord == es_id) {
                                numpics -= 1;
                            }
                        }
                    }
                }
            }
            if numpics <= 0 {
                sys.rows = 1;
                sys.cols = 1;
            } else {
                let rows = (numpics as f64).sqrt().ceil() as i32;
                let rows = rows.max(1);
                let cols = if numpics % rows == 0 {
                    numpics / rows
                } else {
                    numpics / rows + 1
                };
                sys.rows = rows;
                sys.cols = cols.max(1);
            }
        }

        let cols = sys.cols.max(1);
        let rows = sys.rows.max(1);
        let cols_u = cols as u32;
        let rows_u = rows as u32;
        let col_inner_width = sys
            .width
            .saturating_sub((cols_u - 1).saturating_mul(sys.borderw.max(0) as u32))
            / cols_u;
        let row_inner_height = sys
            .height
            .saturating_sub((rows_u - 1).saturating_mul(sys.borderh.max(0) as u32))
            / rows_u;

        let mut greatest_real_index_used = sys.order.len() as i32 - 1;
        let mut real_index: i32 = 0;

        for es in &mut bridge.es {
            if es.empty {
                continue;
            }

            while let Some(front) = es.pictures.front() {
                if front.date + sys.delay >= date {
                    break;
                }
                if es.pictures.len() > 1 {
                    let _ = es.pictures.pop_front();
                    continue;
                }
                if front.date + sys.delay + BLANK_DELAY < date {
                    let _ = es.pictures.pop_front();
                    break;
                } else {
                    break;
                }
            }

            let Some(front_pic) = es.pictures.front() else {
                continue;
            };

            if sys.order.is_empty() {
                real_index += 1;
            } else {
                let es_id = es.id.as_deref().unwrap_or("");
                if let Some(pos) = sys.order.iter().position(|ord| ord == es_id) {
                    real_index = pos as i32;
                } else {
                    greatest_real_index_used += 1;
                    real_index = greatest_real_index_used;
                }
            }

            let row = (real_index / cols) % rows;
            let col = real_index % cols;

            let converted = if !sys.keep {
                let fmt_in = front_pic.format;
                let out_chroma = if fmt_in.chroma == VLC_CODEC_YUVA || fmt_in.chroma == VLC_CODEC_RGBA {
                    VLC_CODEC_YUVA
                } else {
                    VLC_CODEC_I420
                };
                let mut fmt_out = VideoFormat::new(out_chroma, col_inner_width, row_inner_height);

                if sys.ar && fmt_in.width > 0 && fmt_in.height > 0 && fmt_out.height > 0 {
                    if (fmt_out.width as f32 / fmt_out.height as f32)
                        > (fmt_in.width as f32 / fmt_in.height as f32)
                    {
                        fmt_out.width = (fmt_out.height * fmt_in.width) / fmt_in.height;
                    } else {
                        fmt_out.height = (fmt_out.width * fmt_in.height) / fmt_in.width;
                    }
                    fmt_out.visible_width = fmt_out.width;
                    fmt_out.visible_height = fmt_out.height;
                }

                let Some(pic) = converter.convert(front_pic, &fmt_in, &fmt_out) else {
                    continue;
                };
                pic
            } else {
                front_pic.clone()
            };

            let custom_offset = if sys.position == MosaicPosition::Offsets {
                usize::try_from(real_index).ok().and_then(|idx| {
                    let x = sys.x_offsets.get(idx).copied()?;
                    let y = sys.y_offsets.get(idx).copied()?;
                    Some((x, y))
                })
            } else {
                None
            };

            let (region_x, region_y) = if es.x >= 0 && es.y >= 0 {
                (es.x, es.y)
            } else if let Some((ox, oy)) = custom_offset {
                (ox, oy)
            } else {
                let base_x = sys.xoffset
                    + col * (sys.width as i32 / cols)
                    + (col * sys.borderw) / cols;
                let rx = if converted.format.width > col_inner_width || sys.ar || sys.keep {
                    base_x
                } else {
                    base_x + (col_inner_width - converted.format.width) as i32 / 2
                };

                let base_y = sys.yoffset
                    + row * (sys.height as i32 / rows)
                    + (row * sys.borderh) / rows;
                let ry = if converted.format.height > row_inner_height || sys.ar || sys.keep {
                    base_y
                } else {
                    base_y + (row_inner_height - converted.format.height) as i32 / 2
                };

                (rx, ry)
            };

            let region_fmt = converted.format;
            spu.regions.push(SubpictureRegion {
                picture: converted,
                format: region_fmt,
                absolute: false,
                in_window: false,
                x: region_x,
                y: region_y,
                align: sys.align,
                alpha: es.alpha,
            });
        }

        Ok(spu)
    }
}

fn value_as_i64(val: &VlcValue) -> VlcResult<i64> {
    match val {
        VlcValue::Int(i) => Ok(*i),
        VlcValue::Bool(b) => Ok(if *b { 1 } else { 0 }),
        _ => Err(VlcError::BadVar),
    }
}

fn value_as_bool(val: &VlcValue) -> VlcResult<bool> {
    match val {
        VlcValue::Bool(b) => Ok(*b),
        VlcValue::Int(i) => Ok(*i != 0),
        _ => Err(VlcError::BadVar),
    }
}

fn value_as_str(val: &VlcValue) -> VlcResult<&str> {
    match val {
        VlcValue::String(s) => Ok(s.as_str()),
        _ => Err(VlcError::BadVar),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_offsets_and_order() {
        assert_eq!(parse_order(""), Vec::<String>::new());
        assert_eq!(parse_order("cam1,cam2,cam3"), vec!["cam1", "cam2", "cam3"]);

        let (xs, ys) = parse_offsets("10,20,150, 30").expect("valid offsets");
        assert_eq!(xs, vec![10, 150]);
        assert_eq!(ys, vec![20, 30]);
        assert!(parse_offsets("10,20,30").is_err());
    }

    #[test]
    fn test_align_normalization_and_callbacks() {
        assert_eq!(
            normalize_align(SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_RIGHT),
            SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT
        );

        let filter = MosaicFilter::create(&MosaicConfig::default()).expect("create filter");
        filter
            .set_var("mosaic-alpha", VlcValue::Int(128))
            .expect("set alpha");
        filter
            .set_var("mosaic-position", VlcValue::Int(2))
            .expect("set position");
        filter
            .set_var("mosaic-order", VlcValue::String("a,b".to_string()))
            .expect("set order");
        filter
            .set_var("mosaic-offsets", VlcValue::String("5,15,25,35".to_string()))
            .expect("set offsets");
        filter
            .set_var("mosaic-keep-aspect-ratio", VlcValue::Bool(true))
            .expect("set ar");

        let state = filter.state_snapshot().expect("snapshot");
        assert_eq!(state.alpha, 128);
        assert_eq!(state.position, MosaicPosition::Offsets);
        assert_eq!(state.order, vec!["a", "b"]);
        assert_eq!(state.x_offsets, vec![5, 25]);
        assert_eq!(state.y_offsets, vec![15, 35]);
        assert!(state.ar);
    }

    #[test]
    fn test_filter_auto_grid_aspect_ratio_and_picture_expiry() {
        let cfg = MosaicConfig {
            width: 210,
            height: 210,
            borderw: 10,
            borderh: 10,
            keep_aspect_ratio: true,
            order: "s1,s2".to_string(),
            ..MosaicConfig::default()
        };
        let filter = MosaicFilter::create(&cfg).expect("create filter");

        let fmt_4_3 = VideoFormat::new(VLC_CODEC_RGBA, 160, 120);
        let fmt_i420 = VideoFormat::new(VLC_CODEC_I420, 100, 100);

        let mut es1 = BridgedEs {
            id: Some("s1".to_string()),
            alpha: 200,
            ..BridgedEs::default()
        };
        // First frame is late and followed by a newer frame -> popped/skipped.
        es1.pictures
            .push_back(Picture::new(fmt_4_3, vlc_tick_from_sec(1), Vec::new()));
        es1.pictures
            .push_back(Picture::new(fmt_4_3, vlc_tick_from_sec(5), Vec::new()));

        let mut es2 = BridgedEs {
            id: Some("s2".to_string()),
            alpha: 255,
            ..BridgedEs::default()
        };
        // Isolated frame older than BLANK_DELAY -> dropped.
        es2.pictures
            .push_back(Picture::new(fmt_i420, vlc_tick_from_sec(1), Vec::new()));

        let mut es3 = BridgedEs {
            id: Some("s3".to_string()),
            alpha: 180,
            ..BridgedEs::default()
        };
        // Slightly late (< BLANK_DELAY) -> retained and assigned next slot after order.
        es3.pictures
            .push_back(Picture::new(fmt_i420, vlc_tick_from_ms(4_500), Vec::new()));

        let mut bridge = Bridge {
            es: vec![es1, es2, es3],
        };

        let spu = filter
            .filter(Some(&mut bridge), vlc_tick_from_sec(5))
            .expect("filter");

        // 3 active/ordered slots -> ceil(sqrt(3)) = 2 rows x 2 cols -> inner cell 100x100.
        assert_eq!(spu.regions.len(), 2);
        assert_eq!(spu.regions[0].format.chroma, VLC_CODEC_YUVA);
        assert_eq!(spu.regions[0].format.width, 100);
        assert_eq!(spu.regions[0].format.height, 75);
        assert_eq!(spu.regions[0].x, 0);
        assert_eq!(spu.regions[0].y, 0);
        assert_eq!(spu.regions[0].alpha, 200);

        // s3 gets real_index = 2 -> row 1, col 0 -> y = (210/2) + (1*10)/2 = 110.
        assert_eq!(spu.regions[1].format.chroma, VLC_CODEC_I420);
        assert_eq!(spu.regions[1].x, 0);
        assert_eq!(spu.regions[1].y, 110);
        assert_eq!(spu.regions[1].alpha, 180);
    }

    #[test]
    fn test_offsets_fallback_when_mismatched() {
        let cfg = MosaicConfig {
            position: MosaicPosition::Offsets,
            order: "a,b".to_string(),
            offsets: "10,20".to_string(), // Only 1 pair for 2 ordered streams
            ..MosaicConfig::default()
        };
        let filter = MosaicFilter::create(&cfg).expect("create filter");
        let mut bridge = Bridge::default();

        let _ = filter
            .filter(Some(&mut bridge), vlc_tick_from_sec(1))
            .expect("filter");
        let state = filter.state_snapshot().expect("snapshot");
        assert_eq!(state.position, MosaicPosition::Auto);
    }
}
