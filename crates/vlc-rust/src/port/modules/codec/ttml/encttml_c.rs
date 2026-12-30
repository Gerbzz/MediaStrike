//! Pure-Rust port of `videolan/vlc` `modules/codec/ttml/encttml.c` (TTML subtitle encoder).
//!
//! Upstream source: `modules/codec/ttml/encttml.c`
//! Copyright (C) 2018-2024 VideoLabs, VLC authors and VideoLAN
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later.

use crate::prelude::*;

/// FourCC codec identifier for TTML (`"stpp"`).
pub const VLC_CODEC_TTML: VlcFourcc = VlcFourcc::from_bytes(*b"stpp");

/// Maximum buffer size for a `#rrggbb` or `#rrggbbaa` hex color string (including NUL in C).
pub const HEX_COLOR_MAX: usize = 10;

/// TTML XML namespaces (from `modules/codec/ttml/ttml.h`).
pub const TT_NS: &str = "http://www.w3.org/ns/ttml";
pub const TT_NS_STYLING: &str = "http://www.w3.org/ns/ttml#styling";

/// Default TTML frame rate used for frame-based time conversions.
pub const TT_FRAME_RATE: u32 = 30;

/// Style feature bitflags (`STYLE_HAS_*` from `include/vlc_text_style.h`).
pub const STYLE_NO_DEFAULTS: u16 = 0x0000;
pub const STYLE_FULLY_SET: u16 = 0xFFFF;
pub const STYLE_HAS_FONT_COLOR: u16 = 1 << 0;
pub const STYLE_HAS_FONT_ALPHA: u16 = 1 << 1;
pub const STYLE_HAS_FLAGS: u16 = 1 << 2;
pub const STYLE_HAS_OUTLINE_COLOR: u16 = 1 << 3;
pub const STYLE_HAS_OUTLINE_ALPHA: u16 = 1 << 4;
pub const STYLE_HAS_SHADOW_COLOR: u16 = 1 << 5;
pub const STYLE_HAS_SHADOW_ALPHA: u16 = 1 << 6;
pub const STYLE_HAS_BACKGROUND_COLOR: u16 = 1 << 7;
pub const STYLE_HAS_BACKGROUND_ALPHA: u16 = 1 << 8;

/// Text formatting style bitflags (`STYLE_*` from `include/vlc_text_style.h`).
pub const STYLE_BOLD: u16 = 1 << 0;
pub const STYLE_ITALIC: u16 = 1 << 1;
pub const STYLE_OUTLINE: u16 = 1 << 2;
pub const STYLE_SHADOW: u16 = 1 << 3;
pub const STYLE_BACKGROUND: u16 = 1 << 4;
pub const STYLE_UNDERLINE: u16 = 1 << 5;
pub const STYLE_STRIKEOUT: u16 = 1 << 6;

/// TTML timestamp representation (`tt_time_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TtTime {
    pub base: VlcTick,
    pub frames: u32,
}

impl Default for TtTime {
    fn default() -> Self {
        Self::invalid()
    }
}

impl TtTime {
    /// Initializes an invalid `TtTime` (`base = -1`, `frames = 0`).
    pub const fn invalid() -> Self {
        Self { base: -1, frames: 0 }
    }

    /// Creates a `TtTime` from a `VlcTick` base (`tt_time_Create`).
    pub const fn create(base: VlcTick) -> Self {
        Self { base, frames: 0 }
    }

    /// Returns whether the time value is valid (`tt_time_Valid`).
    pub const fn is_valid(&self) -> bool {
        self.base != -1
    }

    /// Converts to `VlcTick`, accounting for frame offsets (`tt_time_Convert`).
    pub const fn to_tick(&self) -> VlcTick {
        if !self.is_valid() {
            VLC_TICK_INVALID
        } else {
            self.base
                .saturating_add((self.frames as i64).saturating_mul(CLOCK_FREQ) / TT_FRAME_RATE as i64)
        }
    }

    /// Compares two `TtTime` values (`tt_time_Compare`).
    pub fn cmp_time(&self, other: &Self) -> std::cmp::Ordering {
        self.to_tick().cmp(&other.to_tick())
    }
}

/// Element timing interval (`tt_timings_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TtTimings {
    pub begin: TtTime,
    pub end: TtTime,
    pub dur: TtTime,
}

impl TtTimings {
    /// Returns whether `playbacktime` falls within `[begin, end)` (`tt_timings_Contains`).
    pub fn contains(&self, playbacktime: &TtTime) -> bool {
        if self.end.is_valid() && self.end.cmp_time(playbacktime) != std::cmp::Ordering::Greater {
            return false;
        }
        if self.begin.is_valid() && self.begin.cmp_time(playbacktime) == std::cmp::Ordering::Greater {
            return false;
        }
        true
    }
}

/// Child node in a TTML DOM tree (`tt_basenode_t`).
#[derive(Debug, Clone, PartialEq)]
pub enum TtChild {
    Element(TtNode),
    Text(String),
}

/// TTML XML element node (`tt_node_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct TtNode {
    pub name: String,
    pub namespace: Option<String>,
    pub timings: TtTimings,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<TtChild>,
}

impl TtNode {
    /// Creates a new TTML element node (`tt_node_New`).
    pub fn new(name: impl Into<String>, namespace: Option<&str>) -> Self {
        Self {
            name: name.into(),
            namespace: namespace.map(str::to_owned),
            timings: TtTimings::default(),
            attributes: Vec::new(),
            children: Vec::new(),
        }
    }

    /// Adds or updates an attribute on the node (`tt_node_AddAttribute`).
    pub fn add_attribute(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key = key.into();
        let value = value.into();
        if let Some(existing) = self.attributes.iter_mut().find(|(k, _)| *k == key) {
            existing.1 = value;
        } else {
            self.attributes.push((key, value));
        }
    }

    /// Appends a child element node and returns a mutable reference to it.
    pub fn push_element(&mut self, name: impl Into<String>, namespace: Option<&str>) -> &mut TtNode {
        let child_ns = match (namespace, self.namespace.as_deref()) {
            (Some(ns), Some(parent_ns)) if ns == parent_ns => None,
            (ns, _) => ns,
        };
        self.children
            .push(TtChild::Element(TtNode::new(name, child_ns)));
        match self.children.last_mut() {
            Some(TtChild::Element(node)) => node,
            _ => unreachable!(),
        }
    }

    /// Appends a text child node (`tt_textnode_New` / `tt_subtextnode_New`).
    pub fn push_text(&mut self, text: impl Into<String>) {
        self.children.push(TtChild::Text(text.into()));
    }

    /// Serializes this node and its descendants into TTML XML (`tt_node_ToText`).
    pub fn to_xml(&self, out: &mut String, playbacktime: &TtTime) {
        if playbacktime.is_valid() && !self.timings.contains(playbacktime) {
            return;
        }

        out.push('<');
        write_xml_escaped(out, &self.name);
        self.attributes_to_text(out);

        if self.children.is_empty() {
            out.push_str("/>");
        } else {
            out.push('>');
            for child in &self.children {
                match child {
                    TtChild::Element(elem) => elem.to_xml(out, playbacktime),
                    TtChild::Text(text) => write_xml_escaped(out, text),
                }
            }
            out.push_str("</");
            write_xml_escaped(out, &self.name);
            out.push('>');
        }
    }

    fn attributes_to_text(&self, out: &mut String) {
        let mut timed_node = false;
        for (key, value) in &self.attributes {
            if key == "begin" || key == "end" || key == "dur" {
                timed_node = true;
                continue;
            }
            if key == "timeContainer" {
                continue;
            }
            out.push(' ');
            out.push_str(key);
            out.push_str("=\"");
            write_xml_escaped(out, value);
            out.push('"');
        }

        if timed_node {
            if self.timings.begin.is_valid() {
                out.push_str(" begin=\"");
                out.push_str(&format_tt_timing(self.timings.begin));
                out.push('"');
            }
            if self.timings.end.is_valid() {
                out.push_str(" end=\"");
                out.push_str(&format_tt_timing(self.timings.end));
                out.push('"');
            }
        }
    }
}

/// Subtitle text styling (`text_style_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextStyle {
    pub fontname: Option<String>,
    pub features: u16,
    pub style_flags: u16,
    pub font_relsize: f32,
    pub font_size: i32,
    pub font_color: u32,
    pub font_alpha: u8,
    pub outline_color: u32,
    pub outline_alpha: u8,
    pub background_color: u32,
    pub background_alpha: u8,
}

/// Styled subtitle text segment (`text_segment_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextSegment {
    pub text: Option<String>,
    pub style: Option<TextStyle>,
}

/// Subpicture region (`subpicture_region_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SubpictureRegion {
    pub is_text: bool,
    pub segments: Vec<TextSegment>,
}

/// Subpicture input passed to the SPU encoder (`subpicture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Subpicture {
    pub start: VlcTick,
    pub stop: VlcTick,
    pub original_picture_height: u32,
    pub regions: Vec<SubpictureRegion>,
}

impl Default for Subpicture {
    fn default() -> Self {
        Self {
            start: VLC_TICK_INVALID,
            stop: VLC_TICK_INVALID,
            original_picture_height: 0,
            regions: Vec::new(),
        }
    }
}

/// Elementary stream output format descriptor (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            cat: EsCategory::Unknown,
            codec: VlcFourcc::default(),
        }
    }
}

/// TTML subtitle encoder instance (`encoder_t` + `vlc_encoder_operations`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TtmlEncoder {
    pub fmt_out: EsFormat,
}

impl TtmlEncoder {
    /// Opens the TTML encoder (`tt_OpenEncoder`).
    ///
    /// Returns `Err(VlcError::Generic(_))` if `fmt_out.codec != VLC_CODEC_TTML`,
    /// otherwise sets `fmt_out.cat = EsCategory::Spu` and returns the initialized encoder.
    pub fn open(mut fmt_out: EsFormat) -> VlcResult<Self> {
        if fmt_out.codec != VLC_CODEC_TTML {
            return Err(VlcError::Generic("unsupported output codec for TTML encoder".into()));
        }
        fmt_out.cat = EsCategory::Spu;
        Ok(Self { fmt_out })
    }

    /// Encodes a subpicture into a TTML XML frame (`Encode`).
    pub fn encode_sub(&self, spu: Option<&Subpicture>) -> Option<VlcFrame> {
        encode(spu)
    }
}

/// Entry-point equivalent of `tt_OpenEncoder(vlc_object_t *)`.
pub fn tt_open_encoder(fmt_out: &mut EsFormat) -> VlcResult<TtmlEncoder> {
    let encoder = TtmlEncoder::open(fmt_out.clone())?;
    *fmt_out = encoder.fmt_out.clone();
    Ok(encoder)
}

/// Formats a 24-bit RGB or 32-bit ARGB color into `#rrggbb` or `#rrggbbaa` (`FillHexColor`).
pub fn fill_hex_color(argb: u32, with_alpha: bool) -> String {
    if with_alpha {
        format!("#{:08x}", argb.rotate_left(8))
    } else {
        format!("#{:06x}", argb & 0x00FF_FFFF)
    }
}

/// Splits `text` on `'\n'`, inserting text nodes and `<br/>` elements into `parent` (`AddTextNode`).
pub fn add_text_node(parent: &mut TtNode, text: &str) {
    let mut rest = text;
    loop {
        if let Some(pos) = rest.find('\n') {
            parent.push_text(&rest[..pos]);
            parent.push_element("br", None);
            rest = &rest[pos + 1..];
            if rest.is_empty() {
                break;
            }
        } else {
            parent.push_text(rest);
            break;
        }
    }
}

/// Formats a `TtTime` as `HH:MM:SS`, `HH:MM:SS.frac`, or `HH:MM:SS:ff` (`tt_genTiming`).
pub fn format_tt_timing(t: TtTime) -> String {
    let base = if !t.is_valid() || t.base < 0 {
        0u64
    } else {
        t.base as u64
    };
    let freq = CLOCK_FREQ as u64;
    let f = (base % freq) as u32;
    let total_sec = base / freq;
    let h = total_sec / 3600;
    let m = (total_sec % 3600) / 60;
    let s = total_sec % 60;

    if f != 0 {
        let mut frac = format!("{f:06}");
        while frac.ends_with('0') {
            frac.pop();
        }
        format!("{h:02}:{m:02}:{s:02}.{frac}")
    } else if t.frames != 0 {
        format!("{h:02}:{m:02}:{s:02}:{:02}", t.frames)
    } else {
        format!("{h:02}:{m:02}:{s:02}")
    }
}

/// Appends XML-escaped text to `out`.
fn write_xml_escaped(out: &mut String, s: &str) {
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
}

/// Applies `TextStyle` attributes to a `<span>` node following `encttml.c`.
fn apply_span_style(span: &mut TtNode, style: &TextStyle, original_picture_height: u32) {
    if style.font_relsize != 0.0 && original_picture_height != 0 {
        let relem = (original_picture_height as f32 * style.font_relsize / 16.0) as u32;
        span.add_attribute("tts:fontSize", format!("{relem}%"));
    } else if style.font_size != 0 {
        span.add_attribute("tts:fontSize", format!("{}px", style.font_size));
    }

    if let Some(fontname) = &style.fontname {
        span.add_attribute("tts:fontFamily", fontname.as_str());
    }

    if (style.features & STYLE_HAS_FLAGS) != 0 {
        if (style.style_flags & STYLE_BOLD) != 0 {
            span.add_attribute("tts:fontWeight", "bold");
        }
        if (style.style_flags & STYLE_ITALIC) != 0 {
            span.add_attribute("tts:fontStyle", "italic");
        }
        if (style.style_flags & STYLE_UNDERLINE) != 0 {
            span.add_attribute("tts:textDecoration", "underline");
        }
        if (style.style_flags & STYLE_STRIKEOUT) != 0 {
            span.add_attribute("tts:textDecoration", "lineThrough");
        }
        if (style.style_flags & STYLE_OUTLINE) != 0 {
            let mut argb = style.outline_color;
            let with_alpha = (style.features & STYLE_HAS_OUTLINE_ALPHA) != 0;
            if with_alpha {
                argb |= (style.outline_alpha as u32) << 24;
            }
            span.add_attribute("tts:textOutline", fill_hex_color(argb, with_alpha));
        }
    }

    if (style.features & STYLE_HAS_FONT_COLOR) != 0 {
        let mut argb = style.font_color;
        let with_alpha = (style.features & STYLE_HAS_FONT_ALPHA) != 0;
        if with_alpha {
            argb |= (style.font_alpha as u32) << 24;
        }
        span.add_attribute("tts:color", fill_hex_color(argb, with_alpha));
    }

    if (style.features & STYLE_HAS_BACKGROUND_COLOR) != 0 {
        let mut argb = style.background_color;
        let with_alpha = (style.features & STYLE_HAS_BACKGROUND_ALPHA) != 0;
        if with_alpha {
            argb |= (style.background_alpha as u32) << 24;
        }
        span.add_attribute("tts:backgroundColor", fill_hex_color(argb, with_alpha));
    }
}

/// Encodes a `Subpicture` into a TTML `VlcFrame` (`Encode` in `encttml.c`).
pub fn encode(spu: Option<&Subpicture>) -> Option<VlcFrame> {
    let spu = spu?;

    let mut root = TtNode::new("tt", Some(TT_NS));
    root.add_attribute("xmlns", TT_NS);
    root.add_attribute("xmlns:tts", TT_NS_STYLING);

    let body = root.push_element("body", None);
    let div = body.push_element("div", None);

    for region in &spu.regions {
        if !region.is_text {
            continue;
        }
        let has_first_text = region
            .segments
            .first()
            .and_then(|seg| seg.text.as_deref())
            .is_some();
        if !has_first_text {
            continue;
        }

        let par = div.push_element("p", None);
        if spu.start != VLC_TICK_INVALID {
            par.timings.begin = TtTime::create(spu.start - VLC_TICK_0);
            if spu.stop != VLC_TICK_INVALID && spu.stop > spu.start {
                par.timings.end = TtTime::create(spu.stop - VLC_TICK_0);
            }
            par.add_attribute("begin", "");
        }

        for segment in &region.segments {
            let Some(text) = segment.text.as_deref() else {
                continue;
            };

            if let Some(style) = &segment.style {
                if style.features != 0 {
                    let span = par.push_element("span", None);
                    apply_span_style(span, style, spu.original_picture_height);
                    add_text_node(span, text);
                } else {
                    add_text_node(par, text);
                }
            } else {
                add_text_node(par, text);
            }
        }
    }

    let mut xml = String::new();
    let playbacktime = TtTime::create(spu.start);
    root.to_xml(&mut xml, &playbacktime);

    let mut frame = VlcFrame::new(xml.into_bytes());
    let pts = VLC_TICK_0.saturating_add(spu.start);
    frame.dts = pts;
    frame.pts = pts;
    if spu.stop != VLC_TICK_INVALID && spu.stop > spu.start {
        frame.length = spu.stop - spu.start;
    }
    Some(frame)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fill_hex_color() {
        assert_eq!(fill_hex_color(0x0012_3456, false), "#123456");
        assert_eq!(fill_hex_color(0xFF12_3456, false), "#123456");
        assert_eq!(fill_hex_color(0x8012_3456, true), "#12345680");
        assert_eq!(fill_hex_color(0x0000_000F, true), "#00000f00");
    }

    #[test]
    fn test_add_text_node_line_breaks() {
        let mut p = TtNode::new("p", None);
        add_text_node(&mut p, "hello\nworld\n");
        let mut xml = String::new();
        p.to_xml(&mut xml, &TtTime::invalid());
        assert_eq!(xml, "<p>hello<br/>world<br/></p>");

        let mut p2 = TtNode::new("p", None);
        add_text_node(&mut p2, "a\nb");
        let mut xml2 = String::new();
        p2.to_xml(&mut xml2, &TtTime::invalid());
        assert_eq!(xml2, "<p>a<br/>b</p>");
    }

    #[test]
    fn test_open_encoder_checks_codec() {
        let mut bad_fmt = EsFormat {
            cat: EsCategory::Unknown,
            codec: VlcFourcc::from_bytes(*b"subt"),
        };
        assert!(tt_open_encoder(&mut bad_fmt).is_err());

        let mut good_fmt = EsFormat {
            cat: EsCategory::Unknown,
            codec: VLC_CODEC_TTML,
        };
        let enc = tt_open_encoder(&mut good_fmt).expect("TTML codec must open");
        assert_eq!(good_fmt.cat, EsCategory::Spu);
        assert_eq!(enc.fmt_out.cat, EsCategory::Spu);
        assert!(enc.encode_sub(None).is_none());
    }

    #[test]
    fn test_encode_styled_subpicture() {
        let spu = Subpicture {
            start: VLC_TICK_0 + vlc_tick_from_ms(1500),
            stop: VLC_TICK_0 + vlc_tick_from_ms(4000),
            original_picture_height: 1080,
            regions: vec![SubpictureRegion {
                is_text: true,
                segments: vec![TextSegment {
                    text: Some("Hi & <bye>\nline2".to_string()),
                    style: Some(TextStyle {
                        fontname: Some("Sans".to_string()),
                        features: STYLE_HAS_FLAGS | STYLE_HAS_FONT_COLOR | STYLE_HAS_FONT_ALPHA,
                        style_flags: STYLE_BOLD | STYLE_ITALIC,
                        font_size: 24,
                        font_color: 0x00FF_8800,
                        font_alpha: 0xCC,
                        ..Default::default()
                    }),
                }],
            }],
        };

        let frame = encode(Some(&spu)).expect("should encode TTML frame");
        assert_eq!(frame.pts, VLC_TICK_0 + spu.start);
        assert_eq!(frame.dts, frame.pts);
        assert_eq!(frame.length, vlc_tick_from_ms(2500));

        let xml = std::str::from_utf8(&frame.data).expect("valid UTF-8 XML");
        assert!(xml.starts_with(
            "<tt xmlns=\"http://www.w3.org/ns/ttml\" xmlns:tts=\"http://www.w3.org/ns/ttml#styling\"><body><div>"
        ));
        assert!(xml.contains("<p begin=\"00:00:01.5\" end=\"00:00:04\">"));
        assert!(xml.contains("tts:fontSize=\"24px\""));
        assert!(xml.contains("tts:fontFamily=\"Sans\""));
        assert!(xml.contains("tts:fontWeight=\"bold\""));
        assert!(xml.contains("tts:fontStyle=\"italic\""));
        assert!(xml.contains("tts:color=\"#ff8800cc\""));
        assert!(xml.contains("Hi &amp; &lt;bye&gt;<br/>line2"));
    }
}
