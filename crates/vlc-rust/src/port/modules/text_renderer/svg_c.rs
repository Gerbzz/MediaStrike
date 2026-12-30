//! Pure-Rust port of `videolan/vlc` `modules/text_renderer/svg.c`.
//!
//! Original C module: `modules/text_renderer/svg.c` ("Put SVG on the video").
//! Copyright (C) 2002, 2003 VLC authors and VideoLAN.
//! Author: Olivier Aubert <oaubert@lisi.univ-lyon1.fr>.
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later).

use std::fs;

use crate::prelude::*;

/// Placeholder token searched inside user-provided SVG template files.
pub const SVG_TEMPLATE_BODY_TOKEN: &str = "<!--$SVGBODY$-->";

/// Byte length of [`SVG_TEMPLATE_BODY_TOKEN`].
pub const SVG_TEMPLATE_BODY_TOKEN_L: usize = 16;

/// Short option label for `"svg-template-file"`.
pub const TEMPLATE_TEXT: &str = "SVG template file";

/// Long option description for `"svg-template-file"`.
pub const TEMPLATE_LONGTEXT: &str =
    "Location of a file holding a SVG template for automatic string conversion";

/// VLC module shortcut name.
pub const SVG_MODULE_SHORTCUT: &str = "svg";

/// VLC module configuration key for the optional SVG template file path.
pub const SVG_OPTION_TEMPLATE_FILE: &str = "svg-template-file";

/// Capability priority of the SVG text renderer module.
pub const SVG_TEXT_RENDERER_PRIORITY: u32 = 99;

/// VLC BGRA chroma fourcc (`VLC_CODEC_BGRA`, equivalent to `CAIRO_FORMAT_ARGB32` on little-endian).
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");

/// Video transfer function identifier.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TransferFunc {
    #[default]
    Undef,
    Srgb,
}

/// Video color primaries identifier.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorPrimaries {
    #[default]
    Undef,
    Srgb,
}

/// Video color space identifier.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorSpace {
    #[default]
    Undef,
    Srgb,
}

/// Video color range identifier.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// Pure-Rust mirror of `video_format_t` fields used by `svg.c`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub transfer: TransferFunc,
    pub primaries: ColorPrimaries,
    pub space: ColorSpace,
    pub color_range: ColorRange,
}

impl VideoFormat {
    /// Initializes a `VideoFormat` with the specified chroma (`video_format_Init`).
    pub fn init(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            transfer: TransferFunc::Undef,
            primaries: ColorPrimaries::Undef,
            space: ColorSpace::Undef,
            color_range: ColorRange::Undef,
        }
    }
}

/// Single pixel plane inside a [`Picture`] (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub lines: usize,
}

/// Pure-Rust mirror of `picture_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<PicturePlane>,
}

impl Picture {
    /// Allocates a new zero-initialized picture matching `fmt` (`picture_NewFromFormat`).
    pub fn new_from_format(fmt: &VideoFormat) -> VlcResult<Self> {
        let bpp: usize = 4;
        let pitch = (fmt.width as usize)
            .checked_mul(bpp)
            .ok_or(VlcError::NoMem)?;
        let lines = fmt.height as usize;
        let byte_len = pitch.checked_mul(lines).ok_or(VlcError::NoMem)?;
        let pixels = vec![0u8; byte_len];
        Ok(Self {
            format: fmt.clone(),
            planes: vec![PicturePlane {
                pixels,
                pitch,
                lines,
            }],
        })
    }
}

/// Linked list node of styled subtitle text (`text_segment_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TextSegment {
    pub text: String,
    pub next: Option<Box<TextSegment>>,
}

impl TextSegment {
    /// Creates a single text segment node.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            next: None,
        }
    }

    /// Appends a child segment to the tail of this linked list.
    pub fn with_next(mut self, next: TextSegment) -> Self {
        self.next = Some(Box::new(next));
        self
    }
}

/// Pure-Rust mirror of `subpicture_region_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SubpictureRegion {
    pub x: i32,
    pub y: i32,
    pub alpha: u8,
    pub align: i32,
    pub absolute: bool,
    pub in_window: bool,
    pub text: Option<TextSegment>,
    pub picture: Option<Picture>,
}

impl SubpictureRegion {
    /// Creates a subpicture region backed by a rendered [`Picture`] (`subpicture_region_ForPicture`).
    pub fn for_picture(picture: Picture) -> Self {
        Self {
            x: 0,
            y: 0,
            alpha: 255,
            align: 0,
            absolute: false,
            in_window: false,
            text: None,
            picture: Some(picture),
        }
    }
}

/// Parsed SVG template split around [`SVG_TEMPLATE_BODY_TOKEN`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SvgTemplate {
    pub prefix: String,
    pub suffix: String,
}

impl SvgTemplate {
    /// Splits `content` at [`SVG_TEMPLATE_BODY_TOKEN`], mirroring `svg_LoadTemplate`.
    pub fn parse(content: &str) -> VlcResult<Self> {
        let Some(pos) = content.find(SVG_TEMPLATE_BODY_TOKEN) else {
            return Err(VlcError::InvalidArg(format!(
                "'{SVG_TEMPLATE_BODY_TOKEN}' not found in SVG template"
            )));
        };
        let prefix = content[..pos].to_string();
        let suffix = content[pos + SVG_TEMPLATE_BODY_TOKEN_L..].to_string();
        Ok(Self { prefix, suffix })
    }

    /// Renders `body` into this template.
    pub fn render(&self, body: &str) -> String {
        let mut out = String::with_capacity(self.prefix.len() + body.len() + self.suffix.len());
        out.push_str(&self.prefix);
        out.push_str(body);
        out.push_str(&self.suffix);
        out
    }
}

/// Internal filter state (`filter_sys_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct FilterSys {
    pub file_template: Option<SvgTemplate>,
}

/// Pure-Rust SVG text renderer filter (`filter_t` + `filter_sys_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SvgFilter {
    pub fmt_out_video: VideoFormat,
    pub sys: FilterSys,
    pub diagnostics: Vec<String>,
}

impl SvgFilter {
    /// Allocates and initializes the SVG text renderer (`Create`).
    pub fn create(
        visible_width: u32,
        visible_height: u32,
        template_file: Option<&str>,
    ) -> VlcResult<Self> {
        let mut fmt_out = VideoFormat::init(VLC_CODEC_BGRA);
        fmt_out.width = visible_width;
        fmt_out.height = visible_height;
        fmt_out.visible_width = visible_width;
        fmt_out.visible_height = visible_height;

        let mut filter = Self {
            fmt_out_video: fmt_out,
            sys: FilterSys::default(),
            diagnostics: Vec::new(),
        };
        filter.load_template(template_file);
        Ok(filter)
    }

    /// Releases filter state (`Destroy`).
    pub fn destroy(mut self) {
        self.sys.file_template = None;
    }

    /// Loads and splits the SVG template file if configured (`svg_LoadTemplate`).
    pub fn load_template(&mut self, filename: Option<&str>) {
        self.sys.file_template = None;
        let Some(path) = filename.filter(|s| !s.is_empty()) else {
            return;
        };

        let content = match fs::read_to_string(path) {
            Ok(data) => {
                self.diagnostics.push(format!(
                    "reading {} bytes from template {path}",
                    data.len()
                ));
                data
            }
            Err(_) => {
                self.diagnostics
                    .push(format!("SVG template file {path} does not exist."));
                return;
            }
        };

        match SvgTemplate::parse(&content) {
            Ok(tpl) => self.sys.file_template = Some(tpl),
            Err(err) => {
                self.diagnostics.push(format!("{err}"));
            }
        }
    }

    /// Builds a complete SVG document wrapping `body` (`svg_GetDocument`).
    pub fn get_document(&self, _width: i32, _height: i32, body: &str) -> String {
        if let Some(tpl) = &self.sys.file_template {
            tpl.render(body)
        } else {
            format!(
                "<?xml version='1.0' encoding='UTF-8' standalone='no'?>\
                <svg preserveAspectRatio='xMinYMin meet'>\
                <rect fill='none' width='100%' height='100%'></rect>\
                <text fill='white' font-family='sans-serif' font-size='32px'>{body}</text>\
                </svg>"
            )
        }
    }

    /// Rescales `(width, height)` proportionally so both fit inside `fmt_out_video` (`svg_RescaletoFit`).
    pub fn rescale_to_fit(&self, width: &mut f64, height: &mut f64) {
        let mut scale = 1.0_f64;

        if *width > 0.0 && *height > 0.0 {
            let vis_w = self.fmt_out_video.visible_width;
            let vis_h = self.fmt_out_video.visible_height;

            let w_u32 = (*width).min(u32::MAX as f64) as u32;
            if w_u32 > vis_w {
                scale = vis_w as f64 / *width;
            }

            let h_u32 = (*height).min(u32::MAX as f64) as u32;
            if h_u32 > vis_h {
                let y_scale = vis_h as f64 / *height;
                if y_scale < scale {
                    scale = y_scale;
                }
            }

            *width *= scale;
            *height *= scale;
        }
    }

    /// Renders an SVG document string into a `VLC_CODEC_BGRA` [`Picture`] (`svg_RenderPicture`).
    pub fn render_picture(&mut self, svg_data: &str) -> VlcResult<Picture> {
        let (mut width, mut height) = svg_get_dimensions_in_pixels(svg_data).inspect_err(|e| {
            self.diagnostics
                .push(format!("Unable to obtain SVG dimensions for rendering: {e}"));
        })?;

        self.rescale_to_fit(&mut width, &mut height);

        if !width.is_finite() || !height.is_finite() || width < 0.0 || height < 0.0 {
            return Err(VlcError::InvalidArg(
                "invalid non-finite or negative SVG dimensions".into(),
            ));
        }

        let mut fmt = VideoFormat::init(VLC_CODEC_BGRA);
        fmt.chroma = VLC_CODEC_BGRA;
        fmt.width = width.ceil() as u32;
        fmt.visible_width = fmt.width;
        fmt.height = height as u32;
        fmt.visible_height = fmt.height;
        fmt.transfer = TransferFunc::Srgb;
        fmt.primaries = ColorPrimaries::Srgb;
        fmt.space = ColorSpace::Srgb;
        fmt.color_range = ColorRange::Full;

        let mut picture = Picture::new_from_format(&fmt)?;
        if fmt.width > 0 && fmt.height > 0 {
            rasterize_svg_into_bgra(svg_data, width, height, &mut picture);
        }
        Ok(picture)
    }

    /// Renders a text or raw-SVG [`SubpictureRegion`] (`RenderText`).
    pub fn render_text(
        &mut self,
        region_in: &SubpictureRegion,
        chroma_list: &[VlcFourcc],
    ) -> VlcResult<SubpictureRegion> {
        let mut supported = false;
        for &chroma in chroma_list {
            if chroma == VLC_CODEC_BGRA {
                supported = true;
                break;
            }
            if chroma.0 == 0 {
                break;
            }
        }
        if !supported {
            self.diagnostics
                .push("no output chroma supported for rendering".to_string());
            return Err(VlcError::Unsupported(
                "no output chroma supported for rendering".into(),
            ));
        }

        let mut width = self.fmt_out_video.visible_width;
        if let Ok(x) = u32::try_from(region_in.x) {
            if x <= width {
                width -= x;
            }
        }

        let mut height = self.fmt_out_video.visible_height;
        if let Ok(y) = u32::try_from(region_in.y) {
            if y <= height {
                height -= y;
            }
        }

        if height == 0 || width == 0 {
            return Err(VlcError::InvalidArg(
                "render region has zero width or height".into(),
            ));
        }

        let text_seg = region_in
            .text
            .as_ref()
            .ok_or_else(|| VlcError::InvalidArg("missing input text segment".into()))?;

        let svg_doc = if text_seg.text.contains("<svg") {
            text_seg.text.clone()
        } else {
            let (body, total_size) = segments_to_svg(Some(text_seg), height);
            self.get_document(width as i32, total_size, &body)
        };

        let picture = self.render_picture(&svg_doc)?;
        let mut region_out = SubpictureRegion::for_picture(picture);
        region_out.x = region_in.x;
        region_out.y = region_in.y;
        region_out.alpha = region_in.alpha;
        region_out.align = region_in.align;
        region_out.absolute = region_in.absolute;
        region_out.in_window = region_in.in_window;

        Ok(region_out)
    }
}

/// Encodes XML special characters (`vlc_xml_encode`).
pub fn xml_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Converts a linked list of [`TextSegment`]s into `<tspan>` elements (`SegmentsToSVG`).
pub fn segments_to_svg(segment: Option<&TextSegment>, height: u32) -> (String, i32) {
    let line_height: i32 = ((6_i64 * height as i64) / 100) as i32;
    let mut total_size: i32 = 0;
    let mut out = String::new();

    let mut cur = segment;
    while let Some(seg) = cur {
        let encoded = xml_encode(&seg.text);
        let dy = line_height.max(0) as u32;
        out.push_str(&format!("<tspan x='0' dy='{dy}px'>{encoded}</tspan>\n"));
        total_size = total_size.saturating_add(line_height);
        cur = seg.next.as_deref();
    }

    (out, total_size)
}

/// Extracts pixel dimensions from an SVG document (`svg_GetDimensionsInPixels`).
pub fn svg_get_dimensions_in_pixels(svg_data: &str) -> VlcResult<(f64, f64)> {
    let svg_tag = find_tag_slice(svg_data, "svg")
        .ok_or_else(|| VlcError::InvalidArg("error while parsing SVG: missing <svg>".into()))?;

    let mut width = parse_attr(svg_tag, "width").and_then(parse_svg_length_px);
    let mut height = parse_attr(svg_tag, "height").and_then(parse_svg_length_px);

    if let Some(vb) = parse_attr(svg_tag, "viewBox").and_then(parse_viewbox) {
        let vb_w = vb[2];
        let vb_h = vb[3];
        if width.is_none() && vb_w > 0.0 {
            width = Some(vb_w);
        }
        if height.is_none() && vb_h > 0.0 {
            height = Some(vb_h);
        }
    }

    if let (Some(w), Some(h)) = (width, height) {
        if w >= 0.0 && h >= 0.0 {
            return Ok((w, h));
        }
    }

    let (est_w, est_h) = estimate_svg_content_bounds(svg_data);
    let final_w = width.unwrap_or(est_w);
    let final_h = height.unwrap_or(est_h);
    if final_w <= 0.0 || final_h <= 0.0 {
        return Err(VlcError::InvalidArg(
            "Unable to obtain SVG dimensions for rendering".into(),
        ));
    }
    Ok((final_w, final_h))
}

fn find_tag_slice<'a>(doc: &'a str, tag_name: &str) -> Option<&'a str> {
    let needle = format!("<{tag_name}");
    let start = doc.find(&needle)?;
    let rest = &doc[start..];
    let next_char = rest.as_bytes().get(needle.len()).copied()?;
    if !matches!(next_char, b' ' | b'\t' | b'\r' | b'\n' | b'>' | b'/') {
        return None;
    }
    let end = rest.find('>')?;
    Some(&rest[..=end])
}

fn parse_attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let bytes = tag.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if let Some(rel) = tag[i..].find(name) {
            let idx = i + rel;
            let prev_ok = idx == 0
                || matches!(bytes[idx - 1], b' ' | b'\t' | b'\r' | b'\n' | b'<');
            let after_idx = idx + name.len();
            if prev_ok {
                let mut cursor = after_idx;
                while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                    cursor += 1;
                }
                if cursor < bytes.len() && bytes[cursor] == b'=' {
                    cursor += 1;
                    while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                        cursor += 1;
                    }
                    if cursor < bytes.len() && (bytes[cursor] == b'\'' || bytes[cursor] == b'"') {
                        let quote = bytes[cursor];
                        let val_start = cursor + 1;
                        if let Some(end_rel) = tag[val_start..].find(quote as char) {
                            return Some(&tag[val_start..val_start + end_rel]);
                        }
                    }
                }
            }
            i = idx + 1;
        } else {
            break;
        }
    }
    None
}

fn parse_svg_length_px(raw: &str) -> Option<f64> {
    let s = raw.trim();
    if s.is_empty() || s.ends_with('%') {
        return None;
    }
    if let Some(num) = s.strip_suffix("px") {
        num.trim().parse::<f64>().ok().filter(|v| v.is_finite())
    } else if let Some(num) = s.strip_suffix("pt") {
        num.trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .map(|pt| pt * (96.0 / 72.0))
    } else {
        s.parse::<f64>().ok().filter(|v| v.is_finite())
    }
}

fn parse_viewbox(raw: &str) -> Option<[f64; 4]> {
    let nums: Vec<f64> = raw
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f64>().ok())
        .collect();
    if nums.len() == 4 && nums.iter().all(|v| v.is_finite()) {
        Some([nums[0], nums[1], nums[2], nums[3]])
    } else {
        None
    }
}

fn estimate_svg_content_bounds(svg_data: &str) -> (f64, f64) {
    let mut max_w = 0.0_f64;
    let mut max_h = 0.0_f64;

    for tag in iter_tags(svg_data, "rect") {
        let x = parse_attr(tag, "x").and_then(parse_svg_length_px).unwrap_or(0.0);
        let y = parse_attr(tag, "y").and_then(parse_svg_length_px).unwrap_or(0.0);
        if let Some(w) = parse_attr(tag, "width").and_then(parse_svg_length_px) {
            max_w = max_w.max(x + w);
        }
        if let Some(h) = parse_attr(tag, "height").and_then(parse_svg_length_px) {
            max_h = max_h.max(y + h);
        }
    }

    for tag in iter_tags(svg_data, "circle") {
        let cx = parse_attr(tag, "cx").and_then(parse_svg_length_px).unwrap_or(0.0);
        let cy = parse_attr(tag, "cy").and_then(parse_svg_length_px).unwrap_or(0.0);
        let r = parse_attr(tag, "r").and_then(parse_svg_length_px).unwrap_or(0.0);
        max_w = max_w.max(cx + r);
        max_h = max_h.max(cy + r);
    }

    let base_font = find_tag_slice(svg_data, "text")
        .and_then(|t| parse_attr(t, "font-size"))
        .and_then(parse_svg_length_px)
        .unwrap_or(32.0);

    let tspans = collect_tspans(svg_data, base_font);
    if !tspans.is_empty() {
        let mut cur_y = 0.0_f64;
        for (text, dy) in &tspans {
            let line_advance = if *dy > 0.0 { *dy } else { base_font };
            cur_y += line_advance;
            let char_count = xml_decode_len(text).max(1) as f64;
            let line_w = char_count * base_font * 0.6;
            max_w = max_w.max(line_w);
        }
        max_h = max_h.max(cur_y + base_font * 0.3);
    } else if let Some(text_body) = extract_element_text(svg_data, "text") {
        let trimmed = text_body.trim();
        if !trimmed.is_empty() {
            let line_w = xml_decode_len(trimmed) as f64 * base_font * 0.6;
            max_w = max_w.max(line_w);
            max_h = max_h.max(base_font * 1.25);
        }
    }

    (max_w, max_h)
}

fn iter_tags<'a>(doc: &'a str, tag_name: &str) -> Vec<&'a str> {
    let needle = format!("<{tag_name}");
    let mut results = Vec::new();
    let mut offset = 0;
    while let Some(rel) = doc[offset..].find(&needle) {
        let start = offset + rel;
        let rest = &doc[start..];
        let next_b = rest.as_bytes().get(needle.len()).copied();
        if matches!(next_b, Some(b' ' | b'\t' | b'\r' | b'\n' | b'>' | b'/')) {
            if let Some(end) = rest.find('>') {
                results.push(&rest[..=end]);
                offset = start + end + 1;
                continue;
            }
        }
        offset = start + needle.len();
    }
    results
}

fn collect_tspans(doc: &str, default_dy: f64) -> Vec<(String, f64)> {
    let mut out = Vec::new();
    let mut offset = 0;
    while let Some(rel) = doc[offset..].find("<tspan") {
        let start = offset + rel;
        let rest = &doc[start..];
        let Some(tag_end) = rest.find('>') else {
            break;
        };
        let open_tag = &rest[..=tag_end];
        let dy = parse_attr(open_tag, "dy")
            .and_then(parse_svg_length_px)
            .unwrap_or(default_dy);
        let body_start = start + tag_end + 1;
        if let Some(close_rel) = doc[body_start..].find("</tspan>") {
            let text = &doc[body_start..body_start + close_rel];
            out.push((text.to_string(), dy));
            offset = body_start + close_rel + "</tspan>".len();
        } else {
            break;
        }
    }
    out
}

fn extract_element_text<'a>(doc: &'a str, tag_name: &str) -> Option<&'a str> {
    let open = find_tag_slice(doc, tag_name)?;
    let start = open.as_ptr() as usize - doc.as_ptr() as usize + open.len();
    let close_needle = format!("</{tag_name}>");
    let close_rel = doc[start..].find(&close_needle)?;
    Some(&doc[start..start + close_rel])
}

fn xml_decode_len(s: &str) -> usize {
    xml_decode(s).chars().count()
}

fn xml_decode(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// RGBA color with 8-bit channels.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct Rgba8 {
    r: u8,
    g: u8,
    b: u8,
    a: u8,
}

fn parse_svg_color(raw: &str) -> Option<Rgba8> {
    let s = raw.trim().to_ascii_lowercase();
    match s.as_str() {
        "none" | "transparent" => None,
        "white" => Some(Rgba8 { r: 255, g: 255, b: 255, a: 255 }),
        "black" => Some(Rgba8 { r: 0, g: 0, b: 0, a: 255 }),
        "red" => Some(Rgba8 { r: 255, g: 0, b: 0, a: 255 }),
        "green" => Some(Rgba8 { r: 0, g: 128, b: 0, a: 255 }),
        "lime" => Some(Rgba8 { r: 0, g: 255, b: 0, a: 255 }),
        "blue" => Some(Rgba8 { r: 0, g: 0, b: 255, a: 255 }),
        "yellow" => Some(Rgba8 { r: 255, g: 255, b: 0, a: 255 }),
        _ if s.starts_with('#') => {
            let hex = &s[1..];
            match hex.len() {
                3 => {
                    let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
                    let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
                    let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
                    Some(Rgba8 { r, g, b, a: 255 })
                }
                6 => {
                    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                    Some(Rgba8 { r, g, b, a: 255 })
                }
                8 => {
                    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                    let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                    Some(Rgba8 { r, g, b, a })
                }
                _ => None,
            }
        }
        _ => Some(Rgba8 { r: 255, g: 255, b: 255, a: 255 }),
    }
}

fn blend_pixel_bgra(plane: &mut PicturePlane, x: i32, y: i32, color: Rgba8) {
    if x < 0 || y < 0 || color.a == 0 {
        return;
    }
    let ux = x as usize;
    let uy = y as usize;
    if uy >= plane.lines {
        return;
    }
    let off = uy * plane.pitch + ux * 4;
    if off + 3 >= plane.pixels.len() || ux * 4 + 3 >= plane.pitch {
        return;
    }

    if color.a == 255 {
        plane.pixels[off] = color.b;
        plane.pixels[off + 1] = color.g;
        plane.pixels[off + 2] = color.r;
        plane.pixels[off + 3] = 255;
        return;
    }

    let sa = color.a as u32;
    let inv = 255 - sa;
    plane.pixels[off] = ((color.b as u32 * sa + plane.pixels[off] as u32 * inv) / 255) as u8;
    plane.pixels[off + 1] =
        ((color.g as u32 * sa + plane.pixels[off + 1] as u32 * inv) / 255) as u8;
    plane.pixels[off + 2] =
        ((color.r as u32 * sa + plane.pixels[off + 2] as u32 * inv) / 255) as u8;
    plane.pixels[off + 3] = (sa + (plane.pixels[off + 3] as u32 * inv) / 255).min(255) as u8;
}

fn fill_rect_bgra(plane: &mut PicturePlane, x: f64, y: f64, w: f64, h: f64, color: Rgba8) {
    let x0 = x.floor().max(0.0) as i32;
    let y0 = y.floor().max(0.0) as i32;
    let x1 = (x + w).ceil().min(plane.pitch as f64 / 4.0) as i32;
    let y1 = (y + h).ceil().min(plane.lines as f64) as i32;
    for py in y0..y1 {
        for px in x0..x1 {
            blend_pixel_bgra(plane, px, py, color);
        }
    }
}

fn rasterize_svg_into_bgra(
    svg_data: &str,
    render_w: f64,
    render_h: f64,
    picture: &mut Picture,
) {
    let (intrinsic_w, intrinsic_h) = svg_get_dimensions_in_pixels(svg_data).unwrap_or((render_w, render_h));
    let sx = if intrinsic_w > 0.0 { render_w / intrinsic_w } else { 1.0 };
    let sy = if intrinsic_h > 0.0 { render_h / intrinsic_h } else { 1.0 };

    let plane = &mut picture.planes[0];

    for tag in iter_tags(svg_data, "rect") {
        let Some(fill) = parse_attr(tag, "fill").and_then(parse_svg_color) else {
            continue;
        };
        let x = parse_attr(tag, "x").and_then(parse_svg_length_px).unwrap_or(0.0) * sx;
        let y = parse_attr(tag, "y").and_then(parse_svg_length_px).unwrap_or(0.0) * sy;
        let w = match parse_attr(tag, "width") {
            Some(s) if s.trim() == "100%" => render_w,
            Some(s) => parse_svg_length_px(s).unwrap_or(0.0) * sx,
            None => 0.0,
        };
        let h = match parse_attr(tag, "height") {
            Some(s) if s.trim() == "100%" => render_h,
            Some(s) => parse_svg_length_px(s).unwrap_or(0.0) * sy,
            None => 0.0,
        };
        if w > 0.0 && h > 0.0 {
            fill_rect_bgra(plane, x, y, w, h, fill);
        }
    }

    for tag in iter_tags(svg_data, "circle") {
        let Some(fill) = parse_attr(tag, "fill").and_then(parse_svg_color) else {
            continue;
        };
        let cx = parse_attr(tag, "cx").and_then(parse_svg_length_px).unwrap_or(0.0) * sx;
        let cy = parse_attr(tag, "cy").and_then(parse_svg_length_px).unwrap_or(0.0) * sy;
        let r = parse_attr(tag, "r").and_then(parse_svg_length_px).unwrap_or(0.0) * sx.min(sy);
        if r > 0.0 {
            let x0 = (cx - r).floor().max(0.0) as i32;
            let y0 = (cy - r).floor().max(0.0) as i32;
            let x1 = (cx + r).ceil() as i32;
            let y1 = (cy + r).ceil() as i32;
            let r2 = r * r;
            for py in y0..=y1 {
                for px in x0..=x1 {
                    let dx = px as f64 + 0.5 - cx;
                    let dy = py as f64 + 0.5 - cy;
                    if dx * dx + dy * dy <= r2 {
                        blend_pixel_bgra(plane, px, py, fill);
                    }
                }
            }
        }
    }

    let text_tag = find_tag_slice(svg_data, "text");
    let text_fill = text_tag
        .and_then(|t| parse_attr(t, "fill"))
        .and_then(parse_svg_color)
        .unwrap_or(Rgba8 { r: 255, g: 255, b: 255, a: 255 });
    let font_size = text_tag
        .and_then(|t| parse_attr(t, "font-size"))
        .and_then(parse_svg_length_px)
        .unwrap_or(32.0)
        * sy.min(sx);

    let tspans = collect_tspans(svg_data, font_size);
    if !tspans.is_empty() {
        let mut cursor_y = 2.0_f64;
        for (raw_text, dy) in tspans {
            let advance = if dy > 0.0 { dy * sy } else { font_size };
            let decoded = xml_decode(&raw_text);
            draw_text_run_bgra(plane, 0.0, cursor_y, &decoded, font_size.max(6.0), text_fill);
            cursor_y += advance.max(6.0);
        }
    } else if let Some(raw_text) = extract_element_text(svg_data, "text") {
        let decoded = xml_decode(raw_text.trim());
        if !decoded.is_empty() {
            draw_text_run_bgra(plane, 0.0, 2.0, &decoded, font_size.max(6.0), text_fill);
        }
    }
}

fn draw_text_run_bgra(
    plane: &mut PicturePlane,
    start_x: f64,
    start_y: f64,
    text: &str,
    font_px: f64,
    color: Rgba8,
) {
    let cell_w = (font_px * 0.55).max(4.0);
    let cell_h = (font_px * 0.75).max(5.0);
    let stroke = (font_px / 8.0).max(1.0);
    let mut x = start_x;
    for ch in text.chars() {
        if !ch.is_whitespace() {
            // Draw crisp glyph bounding strokes so rendered text produces deterministic BGRA coverage.
            fill_rect_bgra(plane, x + stroke, start_y, cell_w - stroke * 2.0, stroke, color);
            fill_rect_bgra(
                plane,
                x + stroke,
                start_y + cell_h - stroke,
                cell_w - stroke * 2.0,
                stroke,
                color,
            );
            fill_rect_bgra(plane, x, start_y, stroke, cell_h, color);
            fill_rect_bgra(
                plane,
                x + cell_w - stroke,
                start_y,
                stroke,
                cell_h,
                color,
            );
        }
        x += cell_w * 1.1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_encode_and_segments_to_svg_match_vlc_behavior() {
        assert_eq!(xml_encode("A & B <C> \"D\" 'E'"), "A &amp; B &lt;C&gt; &quot;D&quot; &#39;E&#39;");

        let seg = TextSegment::new("Hello & World")
            .with_next(TextSegment::new("Line <2>"));
        let (svg, total) = segments_to_svg(Some(&seg), 1000);
        // 6 * 1000 / 100 = 60 px per segment -> 120 px total
        assert_eq!(total, 120);
        assert!(svg.contains("<tspan x='0' dy='60px'>Hello &amp; World</tspan>\n"));
        assert!(svg.contains("<tspan x='0' dy='60px'>Line &lt;2&gt;</tspan>\n"));
    }

    #[test]
    fn template_parsing_and_document_generation() {
        let valid = format!(
            "<svg width='400' height='200'>{SVG_TEMPLATE_BODY_TOKEN}</svg>"
        );
        let tpl = SvgTemplate::parse(&valid).expect("template with token must parse");
        assert_eq!(tpl.prefix, "<svg width='400' height='200'>");
        assert_eq!(tpl.suffix, "</svg>");

        let mut filter = SvgFilter::create(1920, 1080, None).expect("filter create");
        let default_doc = filter.get_document(800, 600, "<tspan>Hi</tspan>");
        assert!(default_doc.contains("width='100%'"));
        assert!(default_doc.contains("<tspan>Hi</tspan>"));

        filter.sys.file_template = Some(tpl);
        let templated_doc = filter.get_document(800, 600, "<tspan>Hi</tspan>");
        assert_eq!(
            templated_doc,
            "<svg width='400' height='200'><tspan>Hi</tspan></svg>"
        );

        assert!(SvgTemplate::parse("<svg>missing token</svg>").is_err());
    }

    #[test]
    fn rescale_to_fit_preserves_aspect_ratio() {
        let filter = SvgFilter::create(1280, 720, None).expect("filter create");

        let (mut w, mut h) = (2560.0, 1440.0);
        filter.rescale_to_fit(&mut w, &mut h);
        assert!((w - 1280.0).abs() < 1e-6);
        assert!((h - 720.0).abs() < 1e-6);

        // Constrained by height (3840 -> 1280 is 1/3, 2880 -> 720 is 1/4)
        let (mut w2, mut h2) = (3840.0, 2880.0);
        filter.rescale_to_fit(&mut w2, &mut h2);
        assert!((w2 - 960.0).abs() < 1e-6);
        assert!((h2 - 720.0).abs() < 1e-6);
    }

    #[test]
    fn render_text_produces_bgra_region_for_plain_and_svg_inputs() {
        let mut filter = SvgFilter::create(640, 360, None).expect("filter create");
        let region_in = SubpictureRegion {
            x: 10,
            y: 20,
            alpha: 200,
            align: 4,
            absolute: true,
            in_window: false,
            text: Some(TextSegment::new("Subtitles!")),
            picture: None,
        };

        let out = filter
            .render_text(&region_in, &[VLC_CODEC_BGRA, VlcFourcc(0)])
            .expect("render plain text");
        assert_eq!(out.x, 10);
        assert_eq!(out.y, 20);
        assert_eq!(out.alpha, 200);
        assert_eq!(out.align, 4);
        assert!(out.absolute);
        let pic = out.picture.expect("rendered picture");
        assert_eq!(pic.format.chroma, VLC_CODEC_BGRA);
        assert_eq!(pic.format.color_range, ColorRange::Full);
        assert!(pic.format.width > 0 && pic.format.height > 0);
        assert!(pic.planes[0].pixels.iter().any(|&b| b != 0));

        // Direct SVG input path
        let svg_region = SubpictureRegion {
            text: Some(TextSegment::new(
                "<svg width='40' height='20'><rect width='40' height='20' fill='#ff0000'/></svg>",
            )),
            ..Default::default()
        };
        let svg_out = filter
            .render_text(&svg_region, &[VLC_CODEC_BGRA])
            .expect("render direct svg");
        let svg_pic = svg_out.picture.expect("svg picture");
        assert_eq!(svg_pic.format.width, 40);
        assert_eq!(svg_pic.format.height, 20);
        // BGRA little-endian red pixel: [B=0, G=0, R=255, A=255]
        assert_eq!(&svg_pic.planes[0].pixels[0..4], &[0, 0, 255, 255]);

        // Unsupported chroma list must fail cleanly
        let bad_chroma = [VlcFourcc::from_bytes(*b"RGBA"), VlcFourcc(0)];
        assert!(filter.render_text(&region_in, &bad_chroma).is_err());
    }
}
