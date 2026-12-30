//! Pure-Rust port of `videolan/vlc` `modules/codec/svg.c` (SVG video decoder).
//!
//! Upstream provenance: `videolan/vlc` `modules/codec/svg.c`
//! Copyright (C) 2014 VLC authors and VideoLAN
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later.
//!
//! In upstream VLC, `svg.c` decodes SVG frames via `librsvg2` and `cairo` into
//! `VLC_CODEC_BGRA` (little-endian) or `VLC_CODEC_ARGB` (big-endian) pictures.
//! This module provides a 100% self-contained safe-Rust port of the module
//! descriptor, configuration options, dimension/aspect-ratio/scale computation,
//! block decoding lifecycle, SVG XML dimension/shape parser, and software
//! RGBA rasterizer.

use crate::prelude::*;

/// FourCC for SVG elementary stream input (`VLC_FOURCC('s','v','g',' ')`).
pub const VLC_CODEC_SVG: VlcFourcc = VlcFourcc::from_bytes(*b"svg ");

/// FourCC for 32-bit ARGB pixel output (`VLC_FOURCC('A','R','G','B')`).
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");

/// FourCC for 32-bit BGRA pixel output (`VLC_FOURCC('B','G','R','A')`).
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");

/// Corrupted frame flag (`BLOCK_FLAG_CORRUPTED == VLC_FRAME_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Module capability and registration metadata matching `vlc_module_begin()`.
pub const MODULE_NAME: &str = "svg";
pub const MODULE_DESCRIPTION: &str = "SVG video decoder";
pub const MODULE_CAPABILITY: &str = "video decoder";
pub const MODULE_SCORE: i32 = 100;

/// Option keys and help strings matching `svg.c`.
pub const CFG_SVG_WIDTH: &str = "svg-width";
pub const CFG_SVG_HEIGHT: &str = "svg-height";
pub const CFG_SVG_SCALE: &str = "svg-scale";

pub const TEXT_WIDTH: &str = "Image width";
pub const LONG_TEXT_WIDTH: &str = "Specify the width to decode the image too";
pub const TEXT_HEIGHT: &str = "Image height";
pub const LONG_TEXT_HEIGHT: &str = "Specify the height to decode the image too";
pub const TEXT_SCALE: &str = "Scale factor";
pub const LONG_TEXT_SCALE: &str = "Scale factor to apply to image";

/// Inclusive range bounds for `svg-width` and `svg-height`.
pub const SVG_DIM_MIN: i32 = -1;
pub const SVG_DIM_MAX: i32 = 65_535;
pub const SVG_DEFAULT_DIM: i32 = -1;
pub const SVG_DEFAULT_SCALE: f64 = -1.0;

/// Maximum pixel dimension allowed for safe software rasterization.
const MAX_RASTER_DIM: i32 = 65_535;

/// Default CSS/SVG pixels-per-inch conversion factor (96 DPI).
const SVG_DPI: f64 = 96.0;

/// Returns the native output chroma for the current target endianness,
/// matching `OpenDecoder` and `DecodeBlock` in `svg.c`.
pub const fn native_output_chroma() -> VlcFourcc {
    #[cfg(target_endian = "big")]
    {
        VLC_CODEC_ARGB
    }
    #[cfg(not(target_endian = "big"))]
    {
        VLC_CODEC_BGRA
    }
}

/// Decoder configuration mirroring `decoder_sys_t` in `svg.c`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SvgDecoderConfig {
    /// Target width (`svg-width`), `-1` for intrinsic/aspect-derived width.
    pub width: i32,
    /// Target height (`svg-height`), `-1` for intrinsic/aspect-derived height.
    pub height: i32,
    /// Uniform scale factor (`svg-scale`), `<= 0.0` disables explicit scaling.
    pub scale: f64,
}

impl Default for SvgDecoderConfig {
    fn default() -> Self {
        Self {
            width: SVG_DEFAULT_DIM,
            height: SVG_DEFAULT_DIM,
            scale: SVG_DEFAULT_SCALE,
        }
    }
}

impl SvgDecoderConfig {
    /// Creates a new configuration, clamping integer dimensions to `[-1, 65535]`.
    pub fn new(width: i32, height: i32, scale: f64) -> Self {
        Self {
            width: width.clamp(SVG_DIM_MIN, SVG_DIM_MAX),
            height: height.clamp(SVG_DIM_MIN, SVG_DIM_MAX),
            scale,
        }
    }
}

/// Output video format metadata updated during `DecodeBlock`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SvgVideoFormat {
    pub codec: VlcFourcc,
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
}

impl Default for SvgVideoFormat {
    fn default() -> Self {
        let chroma = native_output_chroma();
        Self {
            codec: chroma,
            chroma,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            sar: VlcRational::new(1, 1),
        }
    }
}

/// Decoded video picture (`picture_t`) produced by `SvgDecoder`.
#[derive(Debug, Clone, PartialEq)]
pub struct SvgPicture {
    pub format: SvgVideoFormat,
    /// Packed 32-bit pixels in `format.chroma` (`BGRA` on LE, `ARGB` on BE).
    pub pixels: Vec<u8>,
    /// Row stride in bytes (`width * 4`).
    pub pitch: usize,
    /// Number of pixel rows (`height`).
    pub lines: usize,
    /// Progressive scan flag (`p_pic->b_progressive = true`).
    pub progressive: bool,
    /// Presentation timestamp (`pts != VLC_TICK_INVALID ? pts : dts`).
    pub date: VlcTick,
}

/// Intrinsic SVG dimensions mirroring `RsvgDimensionData`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SvgDimensions {
    pub width: i32,
    pub height: i32,
}

/// SVG `viewBox="min_x min_y width height"` rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SvgViewBox {
    pub min_x: f64,
    pub min_y: f64,
    pub width: f64,
    pub height: f64,
}

/// Pure-Rust SVG decoder state mirroring `decoder_t` + `decoder_sys_t`.
#[derive(Debug, Clone)]
pub struct SvgDecoder {
    pub fmt_in_codec: VlcFourcc,
    pub fmt_out: SvgVideoFormat,
    pub sys: SvgDecoderConfig,
    pub decoded_frames: u64,
}

impl SvgDecoder {
    /// Opens the SVG decoder (`OpenDecoder`).
    ///
    /// Rejects non-SVG codecs with `VlcError::Unsupported` (analogous to
    /// returning `VLC_EGENERIC` when `p_dec->fmt_in->i_codec != VLC_CODEC_SVG`).
    pub fn open(fmt_in_codec: VlcFourcc, config: SvgDecoderConfig) -> VlcResult<Self> {
        if fmt_in_codec != VLC_CODEC_SVG {
            return Err(VlcError::Unsupported(format!(
                "expected SVG codec ({VLC_CODEC_SVG}), got {fmt_in_codec}"
            )));
        }
        let clamped = SvgDecoderConfig::new(config.width, config.height, config.scale);
        Ok(Self {
            fmt_in_codec,
            fmt_out: SvgVideoFormat::default(),
            sys: clamped,
            decoded_frames: 0,
        })
    }

    /// Decodes a single compressed SVG block (`DecodeBlock`).
    ///
    /// - Passing `None` represents a drain request and returns `Ok(None)` (`VLCDEC_SUCCESS`).
    /// - Blocks with `BLOCK_FLAG_CORRUPTED` are discarded and return `Ok(None)`.
    /// - Otherwise parses the SVG document, computes target output dimensions and
    ///   render scale factors, updates `fmt_out`, and rasterizes into an
    ///   `SvgPicture` with `date = pts != VLC_TICK_INVALID ? pts : dts`.
    pub fn decode_block(&mut self, block: Option<VlcFrame>) -> VlcResult<Option<SvgPicture>> {
        let Some(block) = block else {
            return Ok(None);
        };

        if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            return Ok(None);
        }

        let doc = parse_svg_document(&block.data)?;
        let (out_w, out_h) = compute_output_dimensions(doc.dimensions, &self.sys)?;

        let chroma = native_output_chroma();
        self.fmt_out = SvgVideoFormat {
            codec: chroma,
            chroma,
            width: out_w as u32,
            height: out_h as u32,
            visible_width: out_w as u32,
            visible_height: out_h as u32,
            sar: VlcRational::new(1, 1),
        };

        let (sw, sh) =
            compute_render_scale(doc.dimensions, out_w, out_h, self.fmt_out.sar, &self.sys);

        let pitch = (out_w as usize)
            .checked_mul(4)
            .ok_or(VlcError::NoMem)?;
        let lines = out_h as usize;
        let total_bytes = pitch.checked_mul(lines).ok_or(VlcError::NoMem)?;
        let mut pixels = vec![0u8; total_bytes];

        rasterize_svg(&doc, out_w, out_h, pitch, sw, sh, &mut pixels);

        let date = if block.pts != VLC_TICK_INVALID {
            block.pts
        } else {
            block.dts
        };

        self.decoded_frames = self.decoded_frames.saturating_add(1);

        Ok(Some(SvgPicture {
            format: self.fmt_out,
            pixels,
            pitch,
            lines,
            progressive: true,
            date,
        }))
    }

    /// Closes the SVG decoder (`CloseDecoder`).
    pub fn close(self) {
        // Pure-Rust state drops cleanly with no global librsvg/glib teardown needed.
    }
}

/// Computes target `(i_width, i_height)` from intrinsic SVG dimensions and
/// `SvgDecoderConfig`, matching lines 153-181 of `svg.c`.
pub fn compute_output_dimensions(
    dim: SvgDimensions,
    sys: &SvgDecoderConfig,
) -> VlcResult<(i32, i32)> {
    if dim.width <= 0 || dim.height <= 0 {
        return Err(VlcError::InvalidArg(format!(
            "SVG dimensions must be positive, got {}x{}",
            dim.width, dim.height
        )));
    }

    let (i_width, i_height) = if sys.scale > 0.0 && sys.scale.is_finite() {
        (
            (sys.scale * f64::from(dim.width)) as i32,
            (sys.scale * f64::from(dim.height)) as i32,
        )
    } else if sys.width < 0 && sys.height > 0 {
        let w = (i64::from(dim.width) * i64::from(sys.height)) / i64::from(dim.height);
        (w as i32, sys.height)
    } else if sys.width > 0 && sys.height < 0 {
        // Preserves exact formula from upstream `svg.c` line 169:
        // `i_height = dim.height * p_sys->i_width / dim.height;`
        let h = (i64::from(dim.height) * i64::from(sys.width)) / i64::from(dim.height);
        (sys.width, h as i32)
    } else if sys.width > 0 && sys.height > 0 {
        let w = (i64::from(dim.width) * i64::from(sys.height)) / i64::from(dim.height);
        (w as i32, sys.height)
    } else {
        (dim.width, dim.height)
    };

    if i_width <= 0 || i_height <= 0 || i_width > MAX_RASTER_DIM || i_height > MAX_RASTER_DIM {
        return Err(VlcError::InvalidArg(format!(
            "computed output dimensions out of range: {i_width}x{i_height}"
        )));
    }

    Ok((i_width, i_height))
}

/// Computes `(sw, sh)` Cairo/rasterizer scale factors matching lines 230-243 of `svg.c`.
pub fn compute_render_scale(
    dim: SvgDimensions,
    out_width: i32,
    out_height: i32,
    sar: VlcRational,
    sys: &SvgDecoderConfig,
) -> (f64, f64) {
    if out_width == dim.width && out_height == dim.height {
        return (1.0, 1.0);
    }

    if sys.scale > 0.0 && sys.scale.is_finite() && !(sys.width > 0 || sys.height > 0) {
        (sys.scale, sys.scale)
    } else {
        let sar_num = f64::from(sar.num.max(1));
        let sar_den = f64::from(sar.den.max(1));
        let denom = f64::from(dim.height.max(1)) * sar_den;
        let aspect = (f64::from(dim.width) * sar_num) / denom;
        let sw = aspect * f64::from(out_width) / f64::from(dim.width.max(1));
        let sh = aspect * f64::from(out_height) / f64::from(dim.height.max(1));
        (sw, sh)
    }
}

/// RGBA color with 8-bit channels (`a = 255` opaque, `a = 0` transparent).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SvgColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl SvgColor {
    pub const BLACK: Self = Self { r: 0, g: 0, b: 0, a: 255 };
    pub const TRANSPARENT: Self = Self { r: 0, g: 0, b: 0, a: 0 };

    pub fn with_opacity(self, opacity: f64) -> Self {
        let clamped = opacity.clamp(0.0, 1.0);
        let a = ((f64::from(self.a) * clamped).round() as i32).clamp(0, 255) as u8;
        Self { a, ..self }
    }
}

/// Paint styling attributes inherited or specified on SVG elements.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SvgPaintStyle {
    pub fill: Option<SvgColor>,
    pub stroke: Option<SvgColor>,
    pub stroke_width: f64,
    pub opacity: f64,
    pub fill_opacity: f64,
    pub stroke_opacity: f64,
}

impl Default for SvgPaintStyle {
    fn default() -> Self {
        Self {
            fill: Some(SvgColor::BLACK),
            stroke: None,
            stroke_width: 1.0,
            opacity: 1.0,
            fill_opacity: 1.0,
            stroke_opacity: 1.0,
        }
    }
}

/// Supported SVG vector shape primitives for pure-Rust software rendering.
#[derive(Debug, Clone, PartialEq)]
pub enum SvgShape {
    Rect {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        style: SvgPaintStyle,
    },
    Circle {
        cx: f64,
        cy: f64,
        r: f64,
        style: SvgPaintStyle,
    },
    Ellipse {
        cx: f64,
        cy: f64,
        rx: f64,
        ry: f64,
        style: SvgPaintStyle,
    },
    Line {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        style: SvgPaintStyle,
    },
    Polygon {
        points: Vec<(f64, f64)>,
        closed: bool,
        style: SvgPaintStyle,
    },
}

/// Parsed SVG document containing intrinsic dimensions, optional `viewBox`, and shapes.
#[derive(Debug, Clone, PartialEq)]
pub struct SvgDocument {
    pub dimensions: SvgDimensions,
    pub view_box: Option<SvgViewBox>,
    pub shapes: Vec<SvgShape>,
}

/// Parses raw UTF-8 SVG XML bytes into an `SvgDocument`.
pub fn parse_svg_document(data: &[u8]) -> VlcResult<SvgDocument> {
    if data.is_empty() {
        return Err(VlcError::InvalidArg("empty SVG buffer".to_string()));
    }
    let text = std::str::from_utf8(data)
        .map_err(|e| VlcError::InvalidArg(format!("SVG payload is not valid UTF-8: {e}")))?;

    let mut pos = 0usize;
    let mut found_svg = false;
    let mut raw_width: Option<f64> = None;
    let mut raw_height: Option<f64> = None;
    let mut view_box: Option<SvgViewBox> = None;
    let mut style_stack: Vec<SvgPaintStyle> = vec![SvgPaintStyle::default()];
    let mut shapes: Vec<SvgShape> = Vec::new();

    while let Some(rel_lt) = text[pos..].find('<') {
        let tag_start = pos + rel_lt;
        if text[tag_start..].starts_with("<!--") {
            let end = text[tag_start + 4..]
                .find("-->")
                .ok_or_else(|| VlcError::InvalidArg("unterminated XML comment".to_string()))?;
            pos = tag_start + 4 + end + 3;
            continue;
        }
        if text[tag_start..].starts_with("<?") {
            let end = text[tag_start + 2..]
                .find("?>")
                .ok_or_else(|| VlcError::InvalidArg("unterminated XML PI".to_string()))?;
            pos = tag_start + 2 + end + 2;
            continue;
        }
        if text[tag_start..].starts_with("<!") {
            let end = find_tag_end(text, tag_start + 2)
                .ok_or_else(|| VlcError::InvalidArg("unterminated XML declaration".to_string()))?;
            pos = end + 1;
            continue;
        }

        let tag_end = find_tag_end(text, tag_start + 1)
            .ok_or_else(|| VlcError::InvalidArg("unterminated XML tag".to_string()))?;
        let inner = text[tag_start + 1..tag_end].trim();
        pos = tag_end + 1;

        if inner.is_empty() {
            continue;
        }

        if let Some(closing) = inner.strip_prefix('/') {
            let name = strip_xml_namespace(closing.trim());
            if name.eq_ignore_ascii_case("g") && style_stack.len() > 1 {
                style_stack.pop();
            }
            continue;
        }

        let self_closing = inner.ends_with('/');
        let content = if self_closing {
            inner[..inner.len() - 1].trim_end()
        } else {
            inner
        };

        let (raw_name, attr_str) = split_tag_name_and_attrs(content);
        let tag_name = strip_xml_namespace(raw_name);
        let attrs = parse_xml_attributes(attr_str);

        if tag_name.eq_ignore_ascii_case("svg") && !found_svg {
            found_svg = true;
            if let Some(vb) = attrs.get("viewBox").or_else(|| attrs.get("viewbox")) {
                view_box = parse_view_box(vb);
            }
            let vb_w = view_box.map(|v| v.width).unwrap_or(0.0);
            let vb_h = view_box.map(|v| v.height).unwrap_or(0.0);
            raw_width = attrs
                .get("width")
                .and_then(|v| parse_svg_length_px(v, vb_w));
            raw_height = attrs
                .get("height")
                .and_then(|v| parse_svg_length_px(v, vb_h));

            let root_style = apply_style_attrs(*style_stack.last().unwrap(), &attrs);
            if !self_closing {
                style_stack.push(root_style);
            }
            continue;
        }

        if !found_svg {
            continue;
        }

        let parent_style = *style_stack.last().unwrap();
        let elem_style = apply_style_attrs(parent_style, &attrs);

        if tag_name.eq_ignore_ascii_case("g") {
            if !self_closing {
                style_stack.push(elem_style);
            }
            continue;
        }

        if tag_name.eq_ignore_ascii_case("rect") {
            let x = attr_len(&attrs, "x", 0.0);
            let y = attr_len(&attrs, "y", 0.0);
            let width = attr_len(&attrs, "width", 0.0);
            let height = attr_len(&attrs, "height", 0.0);
            if width > 0.0 && height > 0.0 {
                shapes.push(SvgShape::Rect {
                    x,
                    y,
                    width,
                    height,
                    style: elem_style,
                });
            }
        } else if tag_name.eq_ignore_ascii_case("circle") {
            let cx = attr_len(&attrs, "cx", 0.0);
            let cy = attr_len(&attrs, "cy", 0.0);
            let r = attr_len(&attrs, "r", 0.0);
            if r > 0.0 {
                shapes.push(SvgShape::Circle {
                    cx,
                    cy,
                    r,
                    style: elem_style,
                });
            }
        } else if tag_name.eq_ignore_ascii_case("ellipse") {
            let cx = attr_len(&attrs, "cx", 0.0);
            let cy = attr_len(&attrs, "cy", 0.0);
            let rx = attr_len(&attrs, "rx", 0.0);
            let ry = attr_len(&attrs, "ry", 0.0);
            if rx > 0.0 && ry > 0.0 {
                shapes.push(SvgShape::Ellipse {
                    cx,
                    cy,
                    rx,
                    ry,
                    style: elem_style,
                });
            }
        } else if tag_name.eq_ignore_ascii_case("line") {
            let x1 = attr_len(&attrs, "x1", 0.0);
            let y1 = attr_len(&attrs, "y1", 0.0);
            let x2 = attr_len(&attrs, "x2", 0.0);
            let y2 = attr_len(&attrs, "y2", 0.0);
            shapes.push(SvgShape::Line {
                x1,
                y1,
                x2,
                y2,
                style: elem_style,
            });
        } else if tag_name.eq_ignore_ascii_case("polygon")
            || tag_name.eq_ignore_ascii_case("polyline")
        {
            if let Some(pts_str) = attrs.get("points") {
                let points = parse_points_list(pts_str);
                if points.len() >= 2 {
                    shapes.push(SvgShape::Polygon {
                        points,
                        closed: tag_name.eq_ignore_ascii_case("polygon"),
                        style: elem_style,
                    });
                }
            }
        }
    }

    if !found_svg {
        return Err(VlcError::InvalidArg("missing <svg> root element".to_string()));
    }

    let resolved_w = raw_width
        .or_else(|| view_box.map(|v| v.width))
        .unwrap_or(0.0);
    let resolved_h = raw_height
        .or_else(|| view_box.map(|v| v.height))
        .unwrap_or(0.0);

    let dim_w = resolved_w.round() as i32;
    let dim_h = resolved_h.round() as i32;
    if dim_w <= 0 || dim_h <= 0 {
        return Err(VlcError::InvalidArg(format!(
            "invalid or missing SVG intrinsic dimensions: {dim_w}x{dim_h}"
        )));
    }

    Ok(SvgDocument {
        dimensions: SvgDimensions {
            width: dim_w,
            height: dim_h,
        },
        view_box,
        shapes,
    })
}

fn find_tag_end(text: &str, start: usize) -> Option<usize> {
    let mut quote: Option<u8> = None;
    for (idx, b) in text.as_bytes()[start..].iter().enumerate() {
        match quote {
            Some(q) if *b == q => quote = None,
            Some(_) => {}
            None if *b == b'"' || *b == b'\'' => quote = Some(*b),
            None if *b == b'>' => return Some(start + idx),
            None => {}
        }
    }
    None
}

fn strip_xml_namespace(name: &str) -> &str {
    name.rsplit_once(':').map_or(name, |(_, local)| local)
}

fn split_tag_name_and_attrs(content: &str) -> (&str, &str) {
    match content.find(|c: char| c.is_ascii_whitespace()) {
        Some(idx) => (&content[..idx], content[idx..].trim_start()),
        None => (content, ""),
    }
}

fn parse_xml_attributes(mut input: &str) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    while !input.is_empty() {
        input = input.trim_start();
        if input.is_empty() {
            break;
        }
        let Some(eq_idx) = input.find('=') else {
            break;
        };
        let key = input[..eq_idx].trim();
        let rest = input[eq_idx + 1..].trim_start();
        if rest.is_empty() {
            break;
        }
        let first = rest.as_bytes()[0];
        if first == b'"' || first == b'\'' {
            let after_open = &rest[1..];
            if let Some(close_idx) = after_open.find(first as char) {
                let val = &after_open[..close_idx];
                if !key.is_empty() {
                    map.insert(key.to_string(), val.to_string());
                }
                input = &after_open[close_idx + 1..];
            } else {
                break;
            }
        } else {
            let end_idx = rest
                .find(|c: char| c.is_ascii_whitespace())
                .unwrap_or(rest.len());
            if !key.is_empty() {
                map.insert(key.to_string(), rest[..end_idx].to_string());
            }
            input = &rest[end_idx..];
        }
    }
    map
}

fn attr_len(
    attrs: &std::collections::HashMap<String, String>,
    key: &str,
    default: f64,
) -> f64 {
    attrs
        .get(key)
        .and_then(|v| parse_svg_length_px(v, 0.0))
        .unwrap_or(default)
}

/// Parses an SVG/CSS length string into CSS pixels (96 DPI).
pub fn parse_svg_length_px(raw: &str, percent_ref: f64) -> Option<f64> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }

    let b = s.as_bytes();
    let mut i = 0usize;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let mut has_digit = false;
    while i < b.len() && b[i].is_ascii_digit() {
        has_digit = true;
        i += 1;
    }
    if i < b.len() && b[i] == b'.' {
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() {
            has_digit = true;
            i += 1;
        }
    }
    if !has_digit {
        return None;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut exp_i = i + 1;
        if exp_i < b.len() && (b[exp_i] == b'+' || b[exp_i] == b'-') {
            exp_i += 1;
        }
        if exp_i < b.len() && b[exp_i].is_ascii_digit() {
            while exp_i < b.len() && b[exp_i].is_ascii_digit() {
                exp_i += 1;
            }
            i = exp_i;
        }
    }

    let num_str = &s[..i];
    let unit_str = s[i..].trim();

    let val: f64 = num_str.parse().ok()?;
    if !val.is_finite() {
        return None;
    }

    let factor = match unit_str.to_ascii_lowercase().as_str() {
        "" | "px" => 1.0,
        "in" => SVG_DPI,
        "cm" => SVG_DPI / 2.54,
        "mm" => SVG_DPI / 25.4,
        "pt" => SVG_DPI / 72.0,
        "pc" => SVG_DPI / 6.0,
        "em" | "ex" => 16.0,
        "%" => {
            if percent_ref > 0.0 {
                return Some(val * percent_ref / 100.0);
            }
            return None;
        }
        _ => return None,
    };

    Some(val * factor)
}

fn parse_view_box(raw: &str) -> Option<SvgViewBox> {
    let nums: Vec<f64> = raw
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|tok| !tok.is_empty())
        .filter_map(|tok| tok.parse::<f64>().ok())
        .collect();
    if nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0 {
        Some(SvgViewBox {
            min_x: nums[0],
            min_y: nums[1],
            width: nums[2],
            height: nums[3],
        })
    } else {
        None
    }
}

fn parse_points_list(raw: &str) -> Vec<(f64, f64)> {
    let nums: Vec<f64> = raw
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|tok| !tok.is_empty())
        .filter_map(|tok| tok.parse::<f64>().ok())
        .collect();
    nums.chunks_exact(2).map(|p| (p[0], p[1])).collect()
}

fn apply_style_attrs(
    base: SvgPaintStyle,
    attrs: &std::collections::HashMap<String, String>,
) -> SvgPaintStyle {
    let mut style = base;
    if let Some(inline) = attrs.get("style") {
        for decl in inline.split(';') {
            if let Some((k, v)) = decl.split_once(':') {
                apply_single_style_prop(&mut style, k.trim(), v.trim());
            }
        }
    }
    for key in [
        "fill",
        "stroke",
        "stroke-width",
        "opacity",
        "fill-opacity",
        "stroke-opacity",
    ] {
        if let Some(v) = attrs.get(key) {
            apply_single_style_prop(&mut style, key, v);
        }
    }
    style
}

fn apply_single_style_prop(style: &mut SvgPaintStyle, key: &str, val: &str) {
    match key.to_ascii_lowercase().as_str() {
        "fill" => {
            if val.eq_ignore_ascii_case("none") {
                style.fill = None;
            } else if let Some(c) = parse_svg_color(val) {
                style.fill = Some(c);
            }
        }
        "stroke" => {
            if val.eq_ignore_ascii_case("none") {
                style.stroke = None;
            } else if let Some(c) = parse_svg_color(val) {
                style.stroke = Some(c);
            }
        }
        "stroke-width" => {
            if let Some(w) = parse_svg_length_px(val, 0.0) {
                style.stroke_width = w.max(0.0);
            }
        }
        "opacity" => {
            if let Ok(o) = val.trim().parse::<f64>() {
                style.opacity = o.clamp(0.0, 1.0);
            }
        }
        "fill-opacity" => {
            if let Ok(o) = val.trim().parse::<f64>() {
                style.fill_opacity = o.clamp(0.0, 1.0);
            }
        }
        "stroke-opacity" => {
            if let Ok(o) = val.trim().parse::<f64>() {
                style.stroke_opacity = o.clamp(0.0, 1.0);
            }
        }
        _ => {}
    }
}

/// Parses CSS/SVG colors (`#RGB`, `#RRGGBB`, `#RRGGBBAA`, `rgb(...)`, `rgba(...)`, named colors).
pub fn parse_svg_color(raw: &str) -> Option<SvgColor> {
    let s = raw.trim();
    if let Some(hex) = s.strip_prefix('#') {
        return match hex.len() {
            3 => {
                let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
                let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
                let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
                Some(SvgColor { r, g, b, a: 255 })
            }
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                Some(SvgColor { r, g, b, a: 255 })
            }
            8 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                Some(SvgColor { r, g, b, a })
            }
            _ => None,
        };
    }

    let lower = s.to_ascii_lowercase();
    if let Some(inner) = lower.strip_prefix("rgb(").and_then(|t| t.strip_suffix(')')) {
        let parts: Vec<f64> = inner
            .split(',')
            .filter_map(|p| p.trim().parse::<f64>().ok())
            .collect();
        if parts.len() == 3 {
            return Some(SvgColor {
                r: parts[0].round().clamp(0.0, 255.0) as u8,
                g: parts[1].round().clamp(0.0, 255.0) as u8,
                b: parts[2].round().clamp(0.0, 255.0) as u8,
                a: 255,
            });
        }
    }
    if let Some(inner) = lower.strip_prefix("rgba(").and_then(|t| t.strip_suffix(')')) {
        let parts: Vec<f64> = inner
            .split(',')
            .filter_map(|p| p.trim().parse::<f64>().ok())
            .collect();
        if parts.len() == 4 {
            return Some(SvgColor {
                r: parts[0].round().clamp(0.0, 255.0) as u8,
                g: parts[1].round().clamp(0.0, 255.0) as u8,
                b: parts[2].round().clamp(0.0, 255.0) as u8,
                a: (parts[3].clamp(0.0, 1.0) * 255.0).round() as u8,
            });
        }
    }

    match lower.as_str() {
        "black" => Some(SvgColor { r: 0, g: 0, b: 0, a: 255 }),
        "white" => Some(SvgColor { r: 255, g: 255, b: 255, a: 255 }),
        "red" => Some(SvgColor { r: 255, g: 0, b: 0, a: 255 }),
        "green" => Some(SvgColor { r: 0, g: 128, b: 0, a: 255 }),
        "lime" => Some(SvgColor { r: 0, g: 255, b: 0, a: 255 }),
        "blue" => Some(SvgColor { r: 0, g: 0, b: 255, a: 255 }),
        "yellow" => Some(SvgColor { r: 255, g: 255, b: 0, a: 255 }),
        "cyan" | "aqua" => Some(SvgColor { r: 0, g: 255, b: 255, a: 255 }),
        "magenta" | "fuchsia" => Some(SvgColor { r: 255, g: 0, b: 255, a: 255 }),
        "gray" | "grey" => Some(SvgColor { r: 128, g: 128, b: 128, a: 255 }),
        "orange" => Some(SvgColor { r: 255, g: 165, b: 0, a: 255 }),
        "purple" => Some(SvgColor { r: 128, g: 0, b: 128, a: 255 }),
        "transparent" => Some(SvgColor::TRANSPARENT),
        _ => None,
    }
}

/// Software-rasterizes parsed SVG shapes into `pixels` (`BGRA` on LE, `ARGB` on BE).
fn rasterize_svg(
    doc: &SvgDocument,
    width: i32,
    height: i32,
    pitch: usize,
    sw: f64,
    sh: f64,
    pixels: &mut [u8],
) {
    let (vb_x, vb_y, vb_sx, vb_sy) = match doc.view_box {
        Some(vb) if vb.width > 0.0 && vb.height > 0.0 => (
            vb.min_x,
            vb.min_y,
            f64::from(doc.dimensions.width) / vb.width,
            f64::from(doc.dimensions.height) / vb.height,
        ),
        _ => (0.0, 0.0, 1.0, 1.0),
    };

    let scale_x = sw * vb_sx;
    let scale_y = sh * vb_sy;
    let map_x = |x: f64| (x - vb_x) * scale_x;
    let map_y = |y: f64| (y - vb_y) * scale_y;

    for shape in &doc.shapes {
        match shape {
            SvgShape::Rect {
                x,
                y,
                width: rw,
                height: rh,
                style,
            } => {
                let x0 = map_x(*x);
                let y0 = map_y(*y);
                let x1 = map_x(*x + *rw);
                let y1 = map_y(*y + *rh);
                if let Some(fill) = style.fill {
                    let c = fill.with_opacity(style.opacity * style.fill_opacity);
                    fill_rect(pixels, pitch, width, height, x0, y0, x1, y1, c);
                }
                if let Some(stroke) = style.stroke {
                    if style.stroke_width > 0.0 {
                        let c = stroke.with_opacity(style.opacity * style.stroke_opacity);
                        let sw_px = style.stroke_width * 0.5 * (scale_x + scale_y);
                        stroke_rect(pixels, pitch, width, height, x0, y0, x1, y1, sw_px, c);
                    }
                }
            }
            SvgShape::Circle { cx, cy, r, style } => {
                let mcx = map_x(*cx);
                let mcy = map_y(*cy);
                let rx = *r * scale_x;
                let ry = *r * scale_y;
                if let Some(fill) = style.fill {
                    let c = fill.with_opacity(style.opacity * style.fill_opacity);
                    fill_ellipse(pixels, pitch, width, height, mcx, mcy, rx, ry, c);
                }
                if let Some(stroke) = style.stroke {
                    if style.stroke_width > 0.0 {
                        let c = stroke.with_opacity(style.opacity * style.stroke_opacity);
                        let sw_px = style.stroke_width * 0.5 * (scale_x + scale_y);
                        stroke_ellipse(pixels, pitch, width, height, mcx, mcy, rx, ry, sw_px, c);
                    }
                }
            }
            SvgShape::Ellipse {
                cx,
                cy,
                rx,
                ry,
                style,
            } => {
                let mcx = map_x(*cx);
                let mcy = map_y(*cy);
                let mrx = *rx * scale_x;
                let mry = *ry * scale_y;
                if let Some(fill) = style.fill {
                    let c = fill.with_opacity(style.opacity * style.fill_opacity);
                    fill_ellipse(pixels, pitch, width, height, mcx, mcy, mrx, mry, c);
                }
                if let Some(stroke) = style.stroke {
                    if style.stroke_width > 0.0 {
                        let c = stroke.with_opacity(style.opacity * style.stroke_opacity);
                        let sw_px = style.stroke_width * 0.5 * (scale_x + scale_y);
                        stroke_ellipse(pixels, pitch, width, height, mcx, mcy, mrx, mry, sw_px, c);
                    }
                }
            }
            SvgShape::Line {
                x1,
                y1,
                x2,
                y2,
                style,
            } => {
                if let Some(stroke) = style.stroke {
                    if style.stroke_width > 0.0 {
                        let c = stroke.with_opacity(style.opacity * style.stroke_opacity);
                        let sw_px = (style.stroke_width * 0.5 * (scale_x + scale_y)).max(1.0);
                        draw_segment(
                            pixels,
                            pitch,
                            width,
                            height,
                            map_x(*x1),
                            map_y(*y1),
                            map_x(*x2),
                            map_y(*y2),
                            sw_px,
                            c,
                        );
                    }
                }
            }
            SvgShape::Polygon {
                points,
                closed,
                style,
            } => {
                let mapped: Vec<(f64, f64)> =
                    points.iter().map(|&(px, py)| (map_x(px), map_y(py))).collect();
                if *closed {
                    if let Some(fill) = style.fill {
                        let c = fill.with_opacity(style.opacity * style.fill_opacity);
                        fill_polygon(pixels, pitch, width, height, &mapped, c);
                    }
                }
                if let Some(stroke) = style.stroke {
                    if style.stroke_width > 0.0 && mapped.len() >= 2 {
                        let c = stroke.with_opacity(style.opacity * style.stroke_opacity);
                        let sw_px = (style.stroke_width * 0.5 * (scale_x + scale_y)).max(1.0);
                        for pair in mapped.windows(2) {
                            draw_segment(
                                pixels, pitch, width, height, pair[0].0, pair[0].1, pair[1].0,
                                pair[1].1, sw_px, c,
                            );
                        }
                        if *closed && mapped.len() >= 3 {
                            let last = mapped[mapped.len() - 1];
                            let first = mapped[0];
                            draw_segment(
                                pixels, pitch, width, height, last.0, last.1, first.0, first.1,
                                sw_px, c,
                            );
                        }
                    }
                }
            }
        }
    }
}

#[inline]
fn blend_pixel(pixels: &mut [u8], pitch: usize, x: i32, y: i32, color: SvgColor) {
    if x < 0 || y < 0 || color.a == 0 {
        return;
    }
    let idx = (y as usize) * pitch + (x as usize) * 4;
    if idx + 3 >= pixels.len() {
        return;
    }

    #[cfg(target_endian = "big")]
    let (ia, ir, ig, ib) = (0usize, 1usize, 2usize, 3usize);
    #[cfg(not(target_endian = "big"))]
    let (ib, ig, ir, ia) = (0usize, 1usize, 2usize, 3usize);

    if color.a == 255 {
        pixels[idx + ib] = color.b;
        pixels[idx + ig] = color.g;
        pixels[idx + ir] = color.r;
        pixels[idx + ia] = 255;
        return;
    }

    // Source-over blending matching Cairo ARGB32 premultiplied surface semantics.
    let sa = f64::from(color.a) / 255.0;
    let inv_sa = 1.0 - sa;
    let da = f64::from(pixels[idx + ia]) / 255.0;
    let out_a = sa + da * inv_sa;

    let blend_chan = |src: u8, dst: u8| -> u8 {
        let s = f64::from(src) * sa;
        let d = f64::from(dst);
        (s + d * inv_sa).round().clamp(0.0, 255.0) as u8
    };

    pixels[idx + ib] = blend_chan(color.b, pixels[idx + ib]);
    pixels[idx + ig] = blend_chan(color.g, pixels[idx + ig]);
    pixels[idx + ir] = blend_chan(color.r, pixels[idx + ir]);
    pixels[idx + ia] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
}

#[allow(clippy::too_many_arguments)]
fn fill_rect(
    pixels: &mut [u8],
    pitch: usize,
    max_w: i32,
    max_h: i32,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    color: SvgColor,
) {
    let min_x = (x0.min(x1).floor() as i32).max(0);
    let max_x = (x0.max(x1).ceil() as i32).min(max_w);
    let min_y = (y0.min(y1).floor() as i32).max(0);
    let max_y = (y0.max(y1).ceil() as i32).min(max_h);

    for py in min_y..max_y {
        let cy = f64::from(py) + 0.5;
        if cy < y0.min(y1) || cy >= y0.max(y1) {
            continue;
        }
        for px in min_x..max_x {
            let cx = f64::from(px) + 0.5;
            if cx >= x0.min(x1) && cx < x0.max(x1) {
                blend_pixel(pixels, pitch, px, py, color);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn stroke_rect(
    pixels: &mut [u8],
    pitch: usize,
    max_w: i32,
    max_h: i32,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    stroke_width: f64,
    color: SvgColor,
) {
    let w = stroke_width.max(1.0);
    draw_segment(pixels, pitch, max_w, max_h, x0, y0, x1, y0, w, color);
    draw_segment(pixels, pitch, max_w, max_h, x1, y0, x1, y1, w, color);
    draw_segment(pixels, pitch, max_w, max_h, x1, y1, x0, y1, w, color);
    draw_segment(pixels, pitch, max_w, max_h, x0, y1, x0, y0, w, color);
}

#[allow(clippy::too_many_arguments)]
fn fill_ellipse(
    pixels: &mut [u8],
    pitch: usize,
    max_w: i32,
    max_h: i32,
    cx: f64,
    cy: f64,
    rx: f64,
    ry: f64,
    color: SvgColor,
) {
    if rx <= 0.0 || ry <= 0.0 {
        return;
    }
    let min_x = ((cx - rx).floor() as i32).max(0);
    let max_x = ((cx + rx).ceil() as i32 + 1).min(max_w);
    let min_y = ((cy - ry).floor() as i32).max(0);
    let max_y = ((cy + ry).ceil() as i32 + 1).min(max_h);

    for py in min_y..max_y {
        let dy = (f64::from(py) + 0.5 - cy) / ry;
        for px in min_x..max_x {
            let dx = (f64::from(px) + 0.5 - cx) / rx;
            if dx * dx + dy * dy <= 1.0 {
                blend_pixel(pixels, pitch, px, py, color);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn stroke_ellipse(
    pixels: &mut [u8],
    pitch: usize,
    max_w: i32,
    max_h: i32,
    cx: f64,
    cy: f64,
    rx: f64,
    ry: f64,
    stroke_width: f64,
    color: SvgColor,
) {
    if rx <= 0.0 || ry <= 0.0 {
        return;
    }
    let half = (stroke_width * 0.5).max(0.5);
    let outer_rx = rx + half;
    let outer_ry = ry + half;
    let inner_rx = (rx - half).max(0.0);
    let inner_ry = (ry - half).max(0.0);

    let min_x = ((cx - outer_rx).floor() as i32).max(0);
    let max_x = ((cx + outer_rx).ceil() as i32 + 1).min(max_w);
    let min_y = ((cy - outer_ry).floor() as i32).max(0);
    let max_y = ((cy + outer_ry).ceil() as i32 + 1).min(max_h);

    for py in min_y..max_y {
        let y_off = f64::from(py) + 0.5 - cy;
        for px in min_x..max_x {
            let x_off = f64::from(px) + 0.5 - cx;
            let out_d = (x_off / outer_rx).powi(2) + (y_off / outer_ry).powi(2);
            let in_d = if inner_rx > 0.0 && inner_ry > 0.0 {
                (x_off / inner_rx).powi(2) + (y_off / inner_ry).powi(2)
            } else {
                2.0
            };
            if out_d <= 1.0 && in_d >= 1.0 {
                blend_pixel(pixels, pitch, px, py, color);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_segment(
    pixels: &mut [u8],
    pitch: usize,
    max_w: i32,
    max_h: i32,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    stroke_width: f64,
    color: SvgColor,
) {
    let half = (stroke_width * 0.5).max(0.5);
    let min_x = (x0.min(x1) - half).floor().max(0.0) as i32;
    let max_x = ((x0.max(x1) + half).ceil() as i32 + 1).min(max_w);
    let min_y = (y0.min(y1) - half).floor().max(0.0) as i32;
    let max_y = ((y0.max(y1) + half).ceil() as i32 + 1).min(max_h);

    let dx = x1 - x0;
    let dy = y1 - y0;
    let len_sq = dx * dx + dy * dy;
    let half_sq = half * half;

    for py in min_y..max_y {
        let pcy = f64::from(py) + 0.5;
        for px in min_x..max_x {
            let pcx = f64::from(px) + 0.5;
            let dist_sq = if len_sq <= f64::EPSILON {
                (pcx - x0).powi(2) + (pcy - y0).powi(2)
            } else {
                let t = (((pcx - x0) * dx + (pcy - y0) * dy) / len_sq).clamp(0.0, 1.0);
                let proj_x = x0 + t * dx;
                let proj_y = y0 + t * dy;
                (pcx - proj_x).powi(2) + (pcy - proj_y).powi(2)
            };
            if dist_sq <= half_sq {
                blend_pixel(pixels, pitch, px, py, color);
            }
        }
    }
}

fn fill_polygon(
    pixels: &mut [u8],
    pitch: usize,
    max_w: i32,
    max_h: i32,
    points: &[(f64, f64)],
    color: SvgColor,
) {
    if points.len() < 3 {
        return;
    }
    let (mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY);
    for &(_, y) in points {
        min_y = min_y.min(y);
        max_y = max_y.max(y);
    }
    let y_start = (min_y.floor() as i32).max(0);
    let y_end = (max_y.ceil() as i32 + 1).min(max_h);
    let mut nodes: Vec<f64> = Vec::with_capacity(points.len());

    for py in y_start..y_end {
        let scan_y = f64::from(py) + 0.5;
        nodes.clear();
        let mut j = points.len() - 1;
        for i in 0..points.len() {
            let (xi, yi) = points[i];
            let (xj, yj) = points[j];
            if (yi < scan_y && yj >= scan_y) || (yj < scan_y && yi >= scan_y) {
                let x = xi + (scan_y - yi) / (yj - yi) * (xj - xi);
                nodes.push(x);
            }
            j = i;
        }
        nodes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        for pair in nodes.chunks_exact(2) {
            let x0 = (pair[0].floor() as i32).max(0);
            let x1 = (pair[1].ceil() as i32).min(max_w);
            for px in x0..x1 {
                blend_pixel(pixels, pitch, px, py, color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_validates_svg_fourcc_and_sets_native_chroma() {
        let err = SvgDecoder::open(VLC_CODEC_BGRA, SvgDecoderConfig::default());
        assert!(matches!(err, Err(VlcError::Unsupported(_))));

        let dec = SvgDecoder::open(VLC_CODEC_SVG, SvgDecoderConfig::new(-1, 128, -1.0))
            .expect("SVG codec should open");
        assert_eq!(dec.fmt_out.chroma, native_output_chroma());
        assert_eq!(dec.sys.width, -1);
        assert_eq!(dec.sys.height, 128);
        assert_eq!(MODULE_CAPABILITY, "video decoder");
        assert_eq!(MODULE_SCORE, 100);
        dec.close();
    }

    #[test]
    fn dimension_and_scale_calculations_match_upstream_branches() {
        let dim = SvgDimensions {
            width: 200,
            height: 100,
        };

        // f_scale > 0 overrides width/height options
        let cfg_scale = SvgDecoderConfig::new(50, 50, 1.5);
        assert_eq!(compute_output_dimensions(dim, &cfg_scale), Ok((300, 150)));

        // width < 0 && height > 0 preserves aspect ratio
        let cfg_h_only = SvgDecoderConfig::new(-1, 50, -1.0);
        assert_eq!(compute_output_dimensions(dim, &cfg_h_only), Ok((100, 50)));
        let (sw, sh) = compute_render_scale(dim, 100, 50, VlcRational::new(1, 1), &cfg_h_only);
        assert!((sw - 1.0).abs() < 1e-9);
        assert!((sh - 1.0).abs() < 1e-9);

        // width > 0 && height > 0 keeps aspect via height in upstream svg.c
        let cfg_both = SvgDecoderConfig::new(80, 50, -1.0);
        assert_eq!(compute_output_dimensions(dim, &cfg_both), Ok((100, 50)));

        // default (-1, -1, -1.0) keeps intrinsic dimensions
        let cfg_default = SvgDecoderConfig::default();
        assert_eq!(compute_output_dimensions(dim, &cfg_default), Ok((200, 100)));
    }

    #[test]
    fn decode_block_handles_drain_corrupted_and_timestamps() {
        let mut dec = SvgDecoder::open(VLC_CODEC_SVG, SvgDecoderConfig::default()).unwrap();

        // Drain (NULL block) returns Ok(None)
        assert_eq!(dec.decode_block(None).unwrap(), None);

        // Corrupted block is dropped cleanly
        let mut bad = VlcFrame::new(b"<svg width='10' height='10'/>".to_vec());
        bad.flags |= BLOCK_FLAG_CORRUPTED;
        assert_eq!(dec.decode_block(Some(bad)).unwrap(), None);

        // PTS fallback to DTS when PTS == VLC_TICK_INVALID
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"></svg>"#;
        let mut frame = VlcFrame::new(svg.to_vec());
        frame.pts = VLC_TICK_INVALID;
        frame.dts = vlc_tick_from_ms(42);
        let pic = dec.decode_block(Some(frame)).unwrap().expect("picture");
        assert_eq!(pic.date, vlc_tick_from_ms(42));
        assert!(pic.progressive);
        assert_eq!(pic.pitch, 16);
        assert_eq!(pic.lines, 4);
        assert_eq!(pic.pixels.len(), 64);
        assert_eq!(dec.decoded_frames, 1);
    }

    #[test]
    fn parses_units_viewbox_and_rasterizes_shapes() {
        let svg = br##"
            <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" width="1in" height="25.4mm">
                <rect x="0" y="0" width="10" height="10" fill="#ff0000"/>
                <circle cx="5" cy="5" r="2" fill="rgb(0, 255, 0)"/>
            </svg>
        "##;
        let doc = parse_svg_document(svg).expect("valid svg");
        assert_eq!(doc.dimensions, SvgDimensions { width: 96, height: 96 });

        let mut dec = SvgDecoder::open(VLC_CODEC_SVG, SvgDecoderConfig::new(-1, 20, -1.0)).unwrap();
        let mut frame = VlcFrame::new(svg.to_vec());
        frame.pts = vlc_tick_from_sec(1);
        let pic = dec.decode_block(Some(frame)).unwrap().expect("rasterized");

        assert_eq!(pic.format.width, 20);
        assert_eq!(pic.format.height, 20);
        // Corner pixel (0,0) is red; center pixel (10,10) is green.
        let corner = &pic.pixels[0..4];
        let center_idx = 10 * pic.pitch + 10 * 4;
        let center = &pic.pixels[center_idx..center_idx + 4];
        #[cfg(not(target_endian = "big"))]
        {
            assert_eq!(corner, &[0, 0, 255, 255]);
            assert_eq!(center, &[0, 255, 0, 255]);
        }
        #[cfg(target_endian = "big")]
        {
            assert_eq!(corner, &[255, 255, 0, 0]);
            assert_eq!(center, &[255, 0, 255, 0]);
        }
    }
}
