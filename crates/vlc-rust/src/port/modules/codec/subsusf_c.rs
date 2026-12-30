//! Pure-Rust port of `videolan/vlc` `modules/codec/subsusf.c` — USF subtitles decoder.
//!
//! Upstream source: `modules/codec/subsusf.c` (1,146 LOC).
//! Copyright (C) 2000-2006 VLC authors and VideoLAN (Bernie Purcell).
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later.

use crate::prelude::*;

/// FourCC for USF subtitle streams (`VLC_CODEC_USF`).
pub const VLC_CODEC_USF: VlcFourcc = VlcFourcc::from_bytes(*b"usf ");

/// FourCC for YUVA planar image attachments/regions (`VLC_CODEC_YUVA`).
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");

/// Packet flag indicating corrupted input data (`BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0200;

/// Module metadata constants from `vlc_module_begin()`.
pub const MODULE_CAPABILITY: &str = "spu decoder";
pub const MODULE_PRIORITY: i32 = 40;
pub const MODULE_SHORTNAME: &str = "USFSubs";
pub const MODULE_DESCRIPTION: &str = "USF subtitles decoder";
pub const FORMAT_TEXT: &str = "Formatted Subtitles";
pub const FORMAT_LONGTEXT: &str = "Some subtitle formats allow for text formatting. \
    VLC partly implements this, but you can choose to disable all formatting.";

/// Subpicture alignment bitflags (`SUBPICTURE_ALIGN_*`).
pub const SUBPICTURE_ALIGN_LEFT: i32 = 0x1;
pub const SUBPICTURE_ALIGN_RIGHT: i32 = 0x2;
pub const SUBPICTURE_ALIGN_TOP: i32 = 0x4;
pub const SUBPICTURE_ALIGN_BOTTOM: i32 = 0x8;

/// Text style flags (`STYLE_*`).
pub const STYLE_BOLD: u32 = 1 << 0;
pub const STYLE_ITALIC: u32 = 1 << 1;
pub const STYLE_OUTLINE: u32 = 1 << 2;
pub const STYLE_SHADOW: u32 = 1 << 3;
pub const STYLE_UNDERLINE: u32 = 1 << 4;
pub const STYLE_STRIKEOUT: u32 = 1 << 5;
pub const STYLE_NO_DEFAULTS: u32 = 0;

/// Text style feature presence flags (`STYLE_HAS_*`).
pub const STYLE_HAS_FONT_COLOR: u32 = 1 << 0;
pub const STYLE_HAS_FONT_ALPHA: u32 = 1 << 1;
pub const STYLE_HAS_FLAGS: u32 = 1 << 2;
pub const STYLE_HAS_OUTLINE_COLOR: u32 = 1 << 3;
pub const STYLE_HAS_OUTLINE_ALPHA: u32 = 1 << 4;
pub const STYLE_HAS_SHADOW_COLOR: u32 = 1 << 5;
pub const STYLE_HAS_SHADOW_ALPHA: u32 = 1 << 6;

/// Position attribute presence bitflags from `subsusf.c`.
pub const ATTRIBUTE_ALIGNMENT: u32 = 1 << 0;
pub const ATTRIBUTE_X: u32 = 1 << 1;
pub const ATTRIBUTE_X_PERCENT: u32 = 1 << 2;
pub const ATTRIBUTE_Y: u32 = 1 << 3;
pub const ATTRIBUTE_Y_PERCENT: u32 = 1 << 4;
pub const ATTRIBUTE_REL_WINDOW: u32 = 1 << 5;

/// Parsed position attribute tuple returned by [`parse_position_attribute_list`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParsedPosition {
    pub mask: u32,
    pub align: i32,
    pub x: i32,
    pub y: i32,
}

/// Text styling attributes (`text_style_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextStyle {
    pub fontname: Option<String>,
    pub font_size: i32,
    pub style_flags: u32,
    pub features: u32,
    pub font_color: u32,
    pub font_alpha: u8,
    pub outline_color: u32,
    pub outline_alpha: u8,
    pub outline_width: i32,
    pub shadow_color: u32,
    pub shadow_alpha: u8,
    pub shadow_width: i32,
    pub spacing: i32,
}

impl TextStyle {
    /// Creates a new `TextStyle` (`text_style_Create`).
    pub fn create(_flags: u32) -> Self {
        Self::default()
    }
}

/// Text segment inside a text subpicture region (`text_segment_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextSegment {
    pub text: String,
    pub style: Option<TextStyle>,
}

impl TextSegment {
    /// Creates a text segment without inherited style (`text_segment_New`).
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: None,
        }
    }

    /// Creates a text segment inheriting a style (`text_segment_NewInheritStyle`).
    pub fn new_inherit_style(style: &TextStyle) -> Self {
        Self {
            text: String::new(),
            style: Some(style.clone()),
        }
    }
}

/// Planar YUVA image buffer (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YuvPicture {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub y_pitch: usize,
    pub u_pitch: usize,
    pub v_pitch: usize,
    pub a_pitch: usize,
    pub y_plane: Vec<u8>,
    pub u_plane: Vec<u8>,
    pub v_plane: Vec<u8>,
    pub a_plane: Vec<u8>,
}

impl YuvPicture {
    /// Allocates a new `VLC_CODEC_YUVA` picture of the given dimensions.
    pub fn new_yuva(width: u32, height: u32) -> Self {
        let w = width as usize;
        let h = height as usize;
        let size = w.saturating_mul(h);
        Self {
            chroma: VLC_CODEC_YUVA,
            width,
            height,
            visible_width: width,
            visible_height: height,
            y_pitch: w,
            u_pitch: w,
            v_pitch: w,
            a_pitch: w,
            y_plane: vec![0; size],
            u_plane: vec![128; size],
            v_plane: vec![128; size],
            a_plane: vec![255; size],
        }
    }
}

/// Embedded image attachment (`image_attach_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageAttachment {
    pub filename: String,
    pub pic: YuvPicture,
}

/// USF / SSA style entry (`ssa_style_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SsaStyle {
    pub stylename: String,
    pub style: TextStyle,
    pub align: i32,
    pub margin_h: i32,
    pub margin_v: i32,
    pub margin_percent_h: i32,
    pub margin_percent_v: i32,
}

/// Subpicture region (`subpicture_region_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubpictureRegion {
    pub is_text: bool,
    pub x: i32,
    pub y: i32,
    pub align: i32,
    pub absolute: bool,
    pub in_window: bool,
    pub text: Option<TextSegment>,
    pub picture: Option<YuvPicture>,
}

impl SubpictureRegion {
    /// Creates a new text subpicture region (`subpicture_region_NewText`).
    pub fn new_text() -> Self {
        Self {
            is_text: true,
            x: 0,
            y: 0,
            align: 0,
            absolute: false,
            in_window: false,
            text: None,
            picture: None,
        }
    }

    /// Creates a new picture subpicture region (`subpicture_region_New`).
    pub fn new_picture(picture: YuvPicture) -> Self {
        Self {
            is_text: false,
            x: 0,
            y: 0,
            align: 0,
            absolute: false,
            in_window: false,
            text: None,
            picture: Some(picture),
        }
    }
}

/// Decoded subtitle picture (`subpicture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subpicture {
    pub regions: Vec<SubpictureRegion>,
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
    pub original_picture_width: i32,
    pub original_picture_height: i32,
}

/// Configuration options read by `OpenDecoder`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UsfDecoderConfig {
    /// User override alignment (`subsdec-align`), `-1` to use style alignment.
    pub subsdec_align: i32,
    /// Whether formatted header styles are parsed (`subsdec-formatted`).
    pub subsdec_formatted: bool,
}

impl Default for UsfDecoderConfig {
    fn default() -> Self {
        Self {
            subsdec_align: -1,
            subsdec_formatted: true,
        }
    }
}

/// USF subtitles decoder state (`decoder_sys_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsfDecoder {
    pub codec: VlcFourcc,
    pub original_height: i32,
    pub original_width: i32,
    pub align: i32,
    pub ssa_styles: Vec<SsaStyle>,
    pub images: Vec<ImageAttachment>,
}

impl UsfDecoder {
    /// Probes and opens a USF subtitle decoder (`OpenDecoder`).
    pub fn open(
        codec: VlcFourcc,
        extra: &[u8],
        config: UsfDecoderConfig,
        attachments: Vec<ImageAttachment>,
    ) -> VlcResult<Self> {
        if codec != VLC_CODEC_USF {
            return Err(VlcError::Unsupported(format!(
                "expected USF codec, got {codec}"
            )));
        }

        let mut dec = Self {
            codec,
            original_height: 0,
            original_width: 0,
            align: config.subsdec_align,
            ssa_styles: Vec::new(),
            images: attachments,
        };

        if config.subsdec_formatted && !extra.is_empty() {
            dec.parse_usf_header(extra);
        }

        Ok(dec)
    }

    /// Registers an additional decoded YUVA image attachment.
    pub fn add_image_attachment(&mut self, filename: impl Into<String>, pic: YuvPicture) {
        self.images.push(ImageAttachment {
            filename: filename.into(),
            pic,
        });
    }

    /// Decodes a subtitle packet (`DecodeBlock` / `ParseText`).
    ///
    /// Returns `Ok(None)` for drain (`None`), corrupted blocks, invalid PTS,
    /// or empty input buffers, matching VLC's `DecodeBlock` / `ParseText`.
    pub fn decode_frame(&self, frame: Option<&VlcFrame>) -> VlcResult<Option<Subpicture>> {
        let Some(frame) = frame else {
            return Ok(None);
        };

        if (frame.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            return Ok(None);
        }

        if frame.pts == VLC_TICK_INVALID {
            return Ok(None);
        }

        if frame.data.is_empty() {
            return Ok(None);
        }

        // Mirror `strndup((const char *)p_block->p_buffer, p_block->i_buffer)`
        // which stops at the first NUL byte if present.
        let end = frame
            .data
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(frame.data.len());
        let raw_slice = &frame.data[..end];
        let subtitle = String::from_utf8_lossy(raw_slice);

        let mut regions = Vec::new();
        self.parse_usf_string(&subtitle, &mut regions);

        let (orig_w, orig_h) = if self.original_width > 0 && self.original_height > 0 {
            (self.original_width, self.original_height)
        } else {
            (0, 0)
        };

        Ok(Some(Subpicture {
            regions,
            start: frame.pts,
            stop: frame.pts.saturating_add(frame.length),
            ephemer: frame.length == 0,
            original_picture_width: orig_w,
            original_picture_height: orig_h,
        }))
    }

    /// Looks up a named style in `ssa_styles` (`ParseStyle`).
    pub fn parse_style(&self, subtitle: &str) -> Option<&SsaStyle> {
        let style_name = grab_attribute_value("style", subtitle)?;
        let mut matched = None;
        for style in &self.ssa_styles {
            if style.stylename == style_name {
                matched = Some(style);
            }
        }
        matched
    }

    /// Parses USF XML header metadata and `<styles>` (`ParseUSFHeader` / `ParseUSFHeaderTags`).
    pub fn parse_usf_header(&mut self, extra: &[u8]) {
        let xml = String::from_utf8_lossy(extra);
        let events = tokenize_xml(&xml);
        let mut idx = 0usize;

        // Look for root node `<usfsubtitles>`
        while idx < events.len() {
            match &events[idx] {
                XmlEvent::StartElem { name, .. } => {
                    if name.eq_ignore_ascii_case("usfsubtitles") {
                        idx += 1;
                        self.parse_usf_header_tags(&events[idx..]);
                    }
                    break;
                }
                XmlEvent::EndElem { .. } => {
                    idx += 1;
                }
            }
        }
    }

    fn parse_usf_header_tags(&mut self, events: &[XmlEvent]) {
        let mut current_style: Option<SsaStyle> = None;
        let mut style_level: i32 = 0;
        let mut metadata_level: i32 = 0;

        for ev in events {
            match ev {
                XmlEvent::EndElem { name } => match style_level {
                    0 => {
                        if name.eq_ignore_ascii_case("metadata") && metadata_level == 1 {
                            metadata_level -= 1;
                        }
                    }
                    1 => {
                        if name.eq_ignore_ascii_case("styles") {
                            style_level -= 1;
                        }
                    }
                    2 => {
                        if name.eq_ignore_ascii_case("style") {
                            if let Some(style) = current_style.take() {
                                self.ssa_styles.push(style);
                            }
                            style_level -= 1;
                        }
                    }
                    _ => {}
                },
                XmlEvent::StartElem { name, attrs } => {
                    if name.eq_ignore_ascii_case("metadata") && style_level == 0 {
                        metadata_level += 1;
                    } else if name.eq_ignore_ascii_case("resolution") && metadata_level == 1 {
                        for (attr, val) in attrs {
                            if attr.eq_ignore_ascii_case("x") {
                                self.original_width = c_atoi(val);
                            } else if attr.eq_ignore_ascii_case("y") {
                                self.original_height = c_atoi(val);
                            }
                        }
                    } else if name.eq_ignore_ascii_case("styles") && style_level == 0 {
                        style_level += 1;
                    } else if name.eq_ignore_ascii_case("style") && style_level == 1 {
                        style_level += 1;

                        let mut ssa_style = SsaStyle {
                            style: TextStyle::create(STYLE_NO_DEFAULTS),
                            ..SsaStyle::default()
                        };

                        // Inherit from an already-parsed "Default" style.
                        for existing in &self.ssa_styles {
                            if existing.stylename.eq_ignore_ascii_case("Default") {
                                ssa_style = existing.clone();
                                ssa_style.stylename.clear();
                            }
                        }

                        for (attr, val) in attrs {
                            if attr.eq_ignore_ascii_case("name") {
                                ssa_style.stylename = val.clone();
                            }
                        }
                        current_style = Some(ssa_style);
                    } else if name.eq_ignore_ascii_case("fontstyle") && style_level == 2 {
                        if let Some(ssa_style) = current_style.as_mut() {
                            apply_fontstyle_attrs(&mut ssa_style.style, attrs);
                        }
                    } else if name.eq_ignore_ascii_case("position") && style_level == 2 {
                        if let Some(ssa_style) = current_style.as_mut() {
                            apply_position_attrs(ssa_style, attrs);
                        }
                    }
                }
            }
        }
    }

    /// Parses USF subtitle body tags into subpicture regions (`ParseUSFString`).
    pub fn parse_usf_string(&self, subtitle: &str, regions: &mut Vec<SubpictureRegion>) {
        let mut pos = 0usize;
        let len = subtitle.len();

        while pos < len {
            let Some(lt_rel) = subtitle[pos..].find('<') else {
                break;
            };
            pos += lt_rel;
            let rest = &subtitle[pos..];

            let mut end_pos: Option<usize> = None;
            let mut region: Option<SubpictureRegion> = None;

            if starts_with_ascii_ci(rest, "<karaoke ") || starts_with_ascii_ci(rest, "<karaoke>") {
                if let Some(close_rel) = find_ascii_ci(rest, "</karaoke>") {
                    let body_start = rest
                        .find('>')
                        .map(|gt| (gt + 1).min(close_rel))
                        .unwrap_or(9.min(close_rel));
                    let knodes = &rest[body_start..close_rel];
                    let flat = create_plain_text(knodes);
                    region = Some(self.create_text_region(rest, &flat, self.align));

                    let after_close = &rest[close_rel..];
                    let gt_skip = after_close.find('>').map(|i| i + 1).unwrap_or(after_close.len());
                    end_pos = Some(pos + close_rel + gt_skip);
                }
            } else if starts_with_ascii_ci(rest, "<image ") || starts_with_ascii_ci(rest, "<image>")
            {
                let close_rel = find_ascii_ci(rest, "</image>");
                let gt_rel = rest.find('>');
                let mut transparent = -1i32;

                if let Some(colorkey) = grab_attribute_value("colorkey", rest) {
                    if let Some(hex) = colorkey.strip_prefix('#') {
                        transparent = (c_strtol_hex(hex) & 0x00ff_ffff) as i32;
                    }
                }

                if let (Some(gt), Some(close)) = (gt_rel, close_rel) {
                    if gt < close {
                        let filename = &rest[gt + 1..close];
                        region = self.load_embedded_image(filename, transparent);
                    }
                }

                if let Some(close) = close_rel {
                    let after_close = &rest[close..];
                    let gt_skip = after_close.find('>').map(|i| i + 1).unwrap_or(after_close.len());
                    end_pos = Some(pos + close + gt_skip);
                }
            } else {
                end_pos = Some(len);
                let flat = create_plain_text(rest);
                region = Some(self.create_text_region(rest, &flat, self.align));
            }

            if let Some(mut reg) = region {
                setup_positions(&mut reg, rest);
                regions.push(reg);
            }

            if let Some(ep) = end_pos {
                pos = ep;
            } else if let Some(gt_rel) = subtitle[pos..].find('>') {
                pos += gt_rel + 1;
            } else {
                break;
            }
        }
    }

    /// Creates a styled text subpicture region (`CreateTextRegion`).
    pub fn create_text_region(
        &self,
        subtitle: &str,
        plaintext: &str,
        sys_align: i32,
    ) -> SubpictureRegion {
        let mut text_region = SubpictureRegion::new_text();

        let mut ssa_style = self.parse_style(subtitle);
        if ssa_style.is_none() {
            for candidate in &self.ssa_styles {
                if candidate.stylename.eq_ignore_ascii_case("Default") {
                    ssa_style = Some(candidate);
                }
            }
        }

        text_region.x = if sys_align > 0 { 20 } else { 0 };
        text_region.y = 10;
        text_region.align = SUBPICTURE_ALIGN_BOTTOM | if sys_align > 0 { sys_align } else { 0 };

        let mut seg = if let Some(style_entry) = ssa_style {
            if sys_align == -1 {
                text_region.align = style_entry.align;
                text_region.x = style_entry.margin_h;
                text_region.y = style_entry.margin_v;
            }
            TextSegment::new_inherit_style(&style_entry.style)
        } else {
            TextSegment::new("")
        };

        seg.text = plaintext.to_string();
        text_region.text = Some(seg);
        text_region
    }

    /// Loads an embedded image attachment and applies optional RGB colorkey transparency (`LoadEmbeddedImage`).
    pub fn load_embedded_image(
        &self,
        filename: &str,
        transparent_color: i32,
    ) -> Option<SubpictureRegion> {
        let attach = self.images.iter().find(|img| img.filename == filename)?;
        let mut pic = attach.pic.clone();
        if pic.chroma != VLC_CODEC_YUVA {
            return None;
        }

        if transparent_color > 0 {
            let r = (transparent_color >> 16) & 0xff;
            let g = (transparent_color >> 8) & 0xff;
            let b = transparent_color & 0xff;

            let key_y = ((66 * r + 129 * g + 25 * b + 128) >> 8) + 16;
            let key_u = ((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128;
            let key_v = ((112 * r - 94 * g - 18 * b + 128) >> 8) + 128;

            let h = pic.height as usize;
            let w = pic.width as usize;
            for y in 0..h {
                for x in 0..w {
                    let yi = y * pic.y_pitch + x;
                    let ui = y * pic.u_pitch + x;
                    let vi = y * pic.v_pitch + x;
                    let ai = y * pic.a_pitch + x;
                    if yi < pic.y_plane.len()
                        && ui < pic.u_plane.len()
                        && vi < pic.v_plane.len()
                        && ai < pic.a_plane.len()
                        && pic.y_plane[yi] as i32 == key_y
                        && pic.u_plane[ui] as i32 == key_u
                        && pic.v_plane[vi] as i32 == key_v
                    {
                        pic.a_plane[ai] = 0;
                    }
                }
            }
        }

        let mut region = SubpictureRegion::new_picture(pic);
        region.x = 0;
        region.y = 0;
        Some(region)
    }
}

/// Extracts an `attribute="value"` string inside the opening tag before `>` (`GrabAttributeValue`).
pub fn grab_attribute_value(attribute: &str, tag_start: &str) -> Option<String> {
    let tag_end = tag_start.find('>')?;
    let tag_slice = &tag_start[..tag_end];
    let found = find_ascii_ci(tag_slice, attribute)?;
    let after_attr = &tag_slice[found + attribute.len()..];
    let quoted = after_attr.strip_prefix("=\"")?;
    let val_len = quoted.find('"').unwrap_or(quoted.len());
    Some(quoted[..val_len].to_string())
}

/// Parses alignment, margins, and `relative-to` attributes (`ParsePositionAttributeList`).
pub fn parse_position_attribute_list(subtitle: &str) -> ParsedPosition {
    let mut mask = 0u32;
    let mut align = SUBPICTURE_ALIGN_BOTTOM;
    let mut x = 0i32;
    let mut y = 0i32;

    if let Some(val) = grab_attribute_value("alignment", subtitle) {
        if let Some(parsed) = parse_alignment_name(&val) {
            align = parsed;
        }
        mask |= ATTRIBUTE_ALIGNMENT;
    }

    if let Some(val) = grab_attribute_value("horizontal-margin", subtitle) {
        x = c_atoi(&val);
        if val.contains('%') {
            mask |= ATTRIBUTE_X_PERCENT;
        } else {
            mask |= ATTRIBUTE_X;
        }
    }

    if let Some(val) = grab_attribute_value("vertical-margin", subtitle) {
        y = c_atoi(&val);
        if val.contains('%') {
            mask |= ATTRIBUTE_Y_PERCENT;
        } else {
            mask |= ATTRIBUTE_Y;
        }
    }

    if let Some(val) = grab_attribute_value("relative-to", subtitle) {
        if val.eq_ignore_ascii_case("Window") {
            mask |= ATTRIBUTE_REL_WINDOW;
        }
    }

    ParsedPosition { mask, align, x, y }
}

/// Applies parsed position attributes onto a `SubpictureRegion` (`SetupPositions`).
pub fn setup_positions(region: &mut SubpictureRegion, subtitle: &str) {
    let pos = parse_position_attribute_list(subtitle);

    region.absolute = false;
    region.in_window = (pos.mask & ATTRIBUTE_REL_WINDOW) != 0;
    if (pos.mask & ATTRIBUTE_ALIGNMENT) != 0 {
        region.align = pos.align;
    }

    if (pos.mask & ATTRIBUTE_X) != 0 {
        region.x = pos.x;
    } else if (pos.mask & ATTRIBUTE_X_PERCENT) != 0 {
        region.x = 0;
    }

    if (pos.mask & ATTRIBUTE_Y) != 0 {
        region.y = pos.y;
    } else if (pos.mask & ATTRIBUTE_Y_PERCENT) != 0 {
        region.y = 0;
    }
}

/// Strips XML/HTML tags (converting `<br/>` to `\n`) and decodes basic XML entities (`StripTags`).
pub fn strip_tags(subtitle: &str) -> String {
    let bytes = subtitle.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;

    while i < bytes.len() {
        // Mask out any pre-existing LFs in the subtitle as spaces.
        let b = if bytes[i] == b'\n' { b' ' } else { bytes[i] };

        if b == b'<' {
            if bytes[i..].len() >= 5 && bytes[i..i + 5].eq_ignore_ascii_case(b"<br/>") {
                out.push(b'\n');
            }
            while i < bytes.len() && bytes[i] != b'>' {
                i += 1;
            }
            if i >= bytes.len() {
                break;
            }
        } else if b == b'&' {
            let rest = &bytes[i..];
            if rest.len() >= 4 && rest[..4].eq_ignore_ascii_case(b"&lt;") {
                out.push(b'<');
                while i < bytes.len() && bytes[i] != b';' {
                    i += 1;
                }
            } else if rest.len() >= 4 && rest[..4].eq_ignore_ascii_case(b"&gt;") {
                out.push(b'>');
                while i < bytes.len() && bytes[i] != b';' {
                    i += 1;
                }
            } else if rest.len() >= 5 && rest[..5].eq_ignore_ascii_case(b"&amp;") {
                out.push(b'&');
                while i < bytes.len() && bytes[i] != b';' {
                    i += 1;
                }
            } else if rest.len() >= 6 && rest[..6].eq_ignore_ascii_case(b"&quot;") {
                out.push(b'"');
                while i < bytes.len() && bytes[i] != b';' {
                    i += 1;
                }
            } else {
                out.push(b'&');
            }
            if i >= bytes.len() {
                break;
            }
        } else {
            out.push(b);
        }

        i += 1;
    }

    String::from_utf8_lossy(&out).into_owned()
}

/// Converts an HTML/USF subtitle fragment into plain text with whitespace compaction (`CreatePlainText`).
pub fn create_plain_text(subtitle: &str) -> String {
    let stripped = strip_tags(subtitle);
    let bytes = stripped.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;

    while i < bytes.len() {
        if is_vlc_ws(bytes[i]) {
            let mut spc = b' ';
            while i < bytes.len() && is_vlc_ws(bytes[i]) {
                if bytes[i] == b'\n' {
                    spc = b'\n';
                }
                i += 1;
            }
            out.push(spc);
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }

    String::from_utf8_lossy(&out).into_owned()
}

fn is_vlc_ws(b: u8) -> bool {
    matches!(b, b'\t' | b'\r' | b'\n' | b' ')
}

fn parse_alignment_name(val: &str) -> Option<i32> {
    if val.eq_ignore_ascii_case("TopLeft") {
        Some(SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT)
    } else if val.eq_ignore_ascii_case("TopCenter") {
        Some(SUBPICTURE_ALIGN_TOP)
    } else if val.eq_ignore_ascii_case("TopRight") {
        Some(SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_RIGHT)
    } else if val.eq_ignore_ascii_case("MiddleLeft") {
        Some(SUBPICTURE_ALIGN_LEFT)
    } else if val.eq_ignore_ascii_case("MiddleCenter") {
        Some(0)
    } else if val.eq_ignore_ascii_case("MiddleRight") {
        Some(SUBPICTURE_ALIGN_RIGHT)
    } else if val.eq_ignore_ascii_case("BottomLeft") {
        Some(SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_LEFT)
    } else if val.eq_ignore_ascii_case("BottomCenter") {
        Some(SUBPICTURE_ALIGN_BOTTOM)
    } else if val.eq_ignore_ascii_case("BottomRight") {
        Some(SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_RIGHT)
    } else {
        None
    }
}

fn apply_fontstyle_attrs(style: &mut TextStyle, attrs: &[(String, String)]) {
    for (attr, val) in attrs {
        if attr.eq_ignore_ascii_case("face") {
            style.fontname = Some(val.clone());
        } else if attr.eq_ignore_ascii_case("size") {
            if val.starts_with('+') || val.starts_with('-') {
                let i_value = c_atoi(val);
                if (-5..=5).contains(&i_value) {
                    style.font_size += (i_value * style.font_size) / 10;
                } else if i_value < -5 {
                    style.font_size = -i_value;
                } else {
                    style.font_size = i_value;
                }
            } else {
                style.font_size = c_atoi(val);
            }
        } else if attr.eq_ignore_ascii_case("italic") {
            if val.eq_ignore_ascii_case("yes") {
                style.style_flags |= STYLE_ITALIC;
            } else {
                style.style_flags &= !STYLE_ITALIC;
            }
            style.features |= STYLE_HAS_FLAGS;
        } else if attr.eq_ignore_ascii_case("weight") {
            if val.eq_ignore_ascii_case("bold") {
                style.style_flags |= STYLE_BOLD;
            } else {
                style.style_flags &= !STYLE_BOLD;
            }
            style.features |= STYLE_HAS_FLAGS;
        } else if attr.eq_ignore_ascii_case("underline") {
            if val.eq_ignore_ascii_case("yes") {
                style.style_flags |= STYLE_UNDERLINE;
            } else {
                style.style_flags &= !STYLE_UNDERLINE;
            }
            style.features |= STYLE_HAS_FLAGS;
        } else if attr.eq_ignore_ascii_case("color") {
            if let Some(hex) = val.strip_prefix('#') {
                let col = c_strtol_hex(hex) as u64;
                style.font_color = (col & 0x00ff_ffff) as u32;
                style.font_alpha = ((col >> 24) & 0xff) as u8;
                style.features |= STYLE_HAS_FONT_COLOR | STYLE_HAS_FONT_ALPHA;
            }
        } else if attr.eq_ignore_ascii_case("outline-color") {
            if let Some(hex) = val.strip_prefix('#') {
                let col = c_strtol_hex(hex) as u64;
                style.outline_color = (col & 0x00ff_ffff) as u32;
                style.outline_alpha = ((col >> 24) & 0xff) as u8;
                style.features |= STYLE_HAS_OUTLINE_COLOR | STYLE_HAS_OUTLINE_ALPHA;
            }
        } else if attr.eq_ignore_ascii_case("outline-level") {
            style.outline_width = c_atoi(val);
        } else if attr.eq_ignore_ascii_case("shadow-color") {
            if let Some(hex) = val.strip_prefix('#') {
                let col = c_strtol_hex(hex) as u64;
                style.shadow_color = (col & 0x00ff_ffff) as u32;
                style.shadow_alpha = ((col >> 24) & 0xff) as u8;
                style.features |= STYLE_HAS_SHADOW_COLOR | STYLE_HAS_SHADOW_ALPHA;
            }
        } else if attr.eq_ignore_ascii_case("shadow-level") {
            style.shadow_width = c_atoi(val);
        } else if attr.eq_ignore_ascii_case("spacing") {
            style.spacing = c_atoi(val);
        }
    }
}

fn apply_position_attrs(ssa_style: &mut SsaStyle, attrs: &[(String, String)]) {
    for (attr, val) in attrs {
        if attr.eq_ignore_ascii_case("alignment") {
            if let Some(parsed) = parse_alignment_name(val) {
                ssa_style.align = parsed;
            }
        } else if attr.eq_ignore_ascii_case("horizontal-margin") {
            if val.contains('%') {
                ssa_style.margin_h = 0;
                ssa_style.margin_percent_h = c_atoi(val);
            } else {
                ssa_style.margin_h = c_atoi(val);
                ssa_style.margin_percent_h = 0;
            }
        } else if attr.eq_ignore_ascii_case("vertical-margin") {
            if val.contains('%') {
                ssa_style.margin_v = 0;
                ssa_style.margin_percent_v = c_atoi(val);
            } else {
                ssa_style.margin_v = c_atoi(val);
                ssa_style.margin_percent_v = 0;
            }
        }
    }
}

#[derive(Debug, Clone)]
enum XmlEvent {
    StartElem {
        name: String,
        attrs: Vec<(String, String)>,
    },
    EndElem {
        name: String,
    },
}

fn tokenize_xml(xml: &str) -> Vec<XmlEvent> {
    let mut events = Vec::new();
    let bytes = xml.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        let Some(lt_rel) = xml[i..].find('<') else {
            break;
        };
        i += lt_rel;

        if xml[i..].starts_with("<!--") {
            if let Some(end_rel) = xml[i + 4..].find("-->") {
                i += 4 + end_rel + 3;
            } else {
                break;
            }
            continue;
        }
        if xml[i..].starts_with("<?") {
            if let Some(end_rel) = xml[i + 2..].find("?>") {
                i += 2 + end_rel + 2;
            } else {
                break;
            }
            continue;
        }
        if xml[i..].starts_with("<!") {
            if let Some(end_rel) = xml[i + 2..].find('>') {
                i += 2 + end_rel + 1;
            } else {
                break;
            }
            continue;
        }

        let Some(tag_end_rel) = find_tag_close(&xml[i + 1..]) else {
            break;
        };
        let raw_tag = xml[i + 1..i + 1 + tag_end_rel].trim();
        i = i + 1 + tag_end_rel + 1;

        if raw_tag.is_empty() {
            continue;
        }

        if let Some(end_name) = raw_tag.strip_prefix('/') {
            let name = end_name.trim().to_string();
            events.push(XmlEvent::EndElem { name });
        } else {
            let (self_closing, body) = if let Some(stripped) = raw_tag.strip_suffix('/') {
                (true, stripped.trim())
            } else {
                (false, raw_tag)
            };

            let name_end = body
                .find(|c: char| c.is_ascii_whitespace())
                .unwrap_or(body.len());
            let name = body[..name_end].to_string();
            let attrs = parse_xml_attrs(&body[name_end..]);

            events.push(XmlEvent::StartElem {
                name: name.clone(),
                attrs,
            });
            if self_closing {
                events.push(XmlEvent::EndElem { name });
            }
        }
    }

    events
}

fn find_tag_close(s: &str) -> Option<usize> {
    let mut quote: Option<u8> = None;
    for (idx, &b) in s.as_bytes().iter().enumerate() {
        match quote {
            Some(q) => {
                if b == q {
                    quote = None;
                }
            }
            None => {
                if b == b'"' || b == b'\'' {
                    quote = Some(b);
                } else if b == b'>' {
                    return Some(idx);
                }
            }
        }
    }
    None
}

fn parse_xml_attrs(input: &str) -> Vec<(String, String)> {
    let mut attrs = Vec::new();
    let bytes = input.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }

        let name_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' {
            i += 1;
        }
        let name = input[name_start..i].to_string();

        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            continue;
        }
        i += 1; // skip '='
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }

        let q = bytes[i];
        let val = if q == b'"' || q == b'\'' {
            i += 1;
            let val_start = i;
            while i < bytes.len() && bytes[i] != q {
                i += 1;
            }
            let val_slice = input[val_start..i].to_string();
            if i < bytes.len() {
                i += 1;
            }
            val_slice
        } else {
            let val_start = i;
            while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            input[val_start..i].to_string()
        };

        if !name.is_empty() {
            attrs.push((name, val));
        }
    }

    attrs
}

fn starts_with_ascii_ci(haystack: &str, needle: &str) -> bool {
    haystack.len() >= needle.len() && haystack.as_bytes()[..needle.len()].eq_ignore_ascii_case(needle.as_bytes())
}

fn find_ascii_ci(haystack: &str, needle: &str) -> Option<usize> {
    let hb = haystack.as_bytes();
    let nb = needle.as_bytes();
    if nb.is_empty() {
        return Some(0);
    }
    if hb.len() < nb.len() {
        return None;
    }
    (0..=hb.len() - nb.len()).find(|&idx| {
        haystack.is_char_boundary(idx)
            && haystack.is_char_boundary(idx + nb.len())
            && hb[idx..idx + nb.len()].eq_ignore_ascii_case(nb)
    })
}

fn c_atoi(s: &str) -> i32 {
    let s = s.trim_start();
    let (neg, digits) = if let Some(rest) = s.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = s.strip_prefix('+') {
        (false, rest)
    } else {
        (false, s)
    };

    let mut acc: i64 = 0;
    for &b in digits.as_bytes() {
        if !b.is_ascii_digit() {
            break;
        }
        acc = acc.saturating_mul(10).saturating_add((b - b'0') as i64);
    }

    let signed = if neg { -acc } else { acc };
    signed.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

fn c_strtol_hex(s: &str) -> i64 {
    let s = s.trim_start();
    let (neg, digits) = if let Some(rest) = s.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = s.strip_prefix('+') {
        (false, rest)
    } else {
        (false, s)
    };

    let digits = digits
        .strip_prefix("0x")
        .or_else(|| digits.strip_prefix("0X"))
        .unwrap_or(digits);

    let mut acc: i64 = 0;
    for &b in digits.as_bytes() {
        let digit = match b {
            b'0'..=b'9' => (b - b'0') as i64,
            b'a'..=b'f' => (b - b'a' + 10) as i64,
            b'A'..=b'F' => (b - b'A' + 10) as i64,
            _ => break,
        };
        acc = acc.saturating_mul(16).saturating_add(digit);
    }

    if neg { -acc } else { acc }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_tags_and_plain_text_compaction() {
        let raw = "<text style=\"Default\">Hello\n  <b>World</b> &lt;1&gt; &amp; &quot;hi&quot;<br/>   Next\t\r line</text>";
        let stripped = strip_tags(raw);
        assert_eq!(stripped, "Hello   World <1> & \"hi\"\n   Next\t\r line");

        let plain = create_plain_text(raw);
        assert_eq!(plain, "Hello World <1> & \"hi\"\nNext line");
    }

    #[test]
    fn parse_usf_header_styles_and_inheritance() {
        let header = br##"<?xml version="1.0" encoding="UTF-8"?>
<USFSubtitles version="1.0">
  <metadata>
    <resolution x="1920" y="1080"/>
  </metadata>
  <styles>
    <style name="Default">
      <fontstyle face="Arial" size="20" color="#FF112233" italic="yes" weight="bold" underline="yes"/>
      <position alignment="BottomCenter" vertical-margin="10%"/>
    </style>
    <style name="Loud">
      <fontstyle size="+2" outline-level="3" shadow-level="1" spacing="2"/>
      <position alignment="TopRight" horizontal-margin="40" vertical-margin="15"/>
    </style>
  </styles>
</USFSubtitles>"##;

        let dec = UsfDecoder::open(VLC_CODEC_USF, header, UsfDecoderConfig::default(), vec![])
            .expect("open USF decoder");

        assert_eq!(dec.original_width, 1920);
        assert_eq!(dec.original_height, 1080);
        assert_eq!(dec.ssa_styles.len(), 2);

        let def = &dec.ssa_styles[0];
        assert_eq!(def.stylename, "Default");
        assert_eq!(def.style.fontname.as_deref(), Some("Arial"));
        assert_eq!(def.style.font_size, 20);
        assert_eq!(def.style.font_color, 0x0011_2233);
        assert_eq!(def.style.font_alpha, 0xff);
        assert_eq!(def.style.style_flags, STYLE_ITALIC | STYLE_BOLD | STYLE_UNDERLINE);
        assert_eq!(def.align, SUBPICTURE_ALIGN_BOTTOM);
        assert_eq!(def.margin_v, 0);
        assert_eq!(def.margin_percent_v, 10);

        let loud = &dec.ssa_styles[1];
        assert_eq!(loud.stylename, "Loud");
        assert_eq!(loud.style.fontname.as_deref(), Some("Arial"));
        assert_eq!(loud.style.font_size, 24);
        assert_eq!(loud.style.outline_width, 3);
        assert_eq!(loud.style.shadow_width, 1);
        assert_eq!(loud.style.spacing, 2);
        assert_eq!(loud.align, SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_RIGHT);
        assert_eq!(loud.margin_h, 40);
        assert_eq!(loud.margin_v, 15);
    }

    #[test]
    fn decode_text_karaoke_and_colorkey_image() {
        let mut pic = YuvPicture::new_yuva(2, 1);
        // Pure green (0, 255, 0) in VLC's integer BT.601 studio YUV: Y=144, U=54, V=34
        pic.y_plane[0] = 144;
        pic.u_plane[0] = 54;
        pic.v_plane[0] = 34;
        pic.a_plane[0] = 255;
        // Non-matching pixel remains opaque
        pic.y_plane[1] = 200;
        pic.u_plane[1] = 128;
        pic.v_plane[1] = 128;
        pic.a_plane[1] = 255;

        let dec = UsfDecoder::open(
            VLC_CODEC_USF,
            b"",
            UsfDecoderConfig::default(),
            vec![ImageAttachment {
                filename: "logo.png".to_string(),
                pic,
            }],
        )
        .expect("open decoder");

        let payload = b"<karaoke alignment=\"MiddleCenter\" relative-to=\"Window\"><k t=\"100\"/>Sing</karaoke><image colorkey=\"#00FF00\" alignment=\"TopLeft\" horizontal-margin=\"12\">logo.png</image>\0";
        let mut frame = VlcFrame::new(payload.to_vec());
        frame.pts = vlc_tick_from_sec(2);
        frame.length = vlc_tick_from_ms(1500);

        let spu = dec
            .decode_frame(Some(&frame))
            .expect("decode")
            .expect("subpicture");
        assert_eq!(spu.start, vlc_tick_from_sec(2));
        assert_eq!(spu.stop, vlc_tick_from_sec(2) + vlc_tick_from_ms(1500));
        assert!(!spu.ephemer);
        assert_eq!(spu.regions.len(), 2);

        let kara = &spu.regions[0];
        assert!(kara.is_text);
        assert!(kara.in_window);
        assert_eq!(kara.align, 0);
        assert_eq!(kara.text.as_ref().unwrap().text, "Sing");

        let img = &spu.regions[1];
        assert!(!img.is_text);
        assert_eq!(img.align, SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT);
        assert_eq!(img.x, 12);
        let reg_pic = img.picture.as_ref().unwrap();
        assert_eq!(reg_pic.a_plane[0], 0);
        assert_eq!(reg_pic.a_plane[1], 255);
    }

    #[test]
    fn decode_edge_cases_and_ephemer() {
        assert!(UsfDecoder::open(
            VLC_CODEC_YUVA,
            b"",
            UsfDecoderConfig::default(),
            vec![]
        )
        .is_err());

        let dec = UsfDecoder::open(
            VLC_CODEC_USF,
            b"",
            UsfDecoderConfig::default(),
            vec![],
        )
        .expect("open");

        // Drain / corrupted / invalid PTS / empty buffer return None
        assert_eq!(dec.decode_frame(None).unwrap(), None);

        let mut corrupted = VlcFrame::new(b"<text>x</text>".to_vec());
        corrupted.pts = vlc_tick_from_sec(1);
        corrupted.flags = BLOCK_FLAG_CORRUPTED;
        assert_eq!(dec.decode_frame(Some(&corrupted)).unwrap(), None);

        let invalid_pts = VlcFrame::new(b"<text>x</text>".to_vec());
        assert_eq!(dec.decode_frame(Some(&invalid_pts)).unwrap(), None);

        // Single NUL byte with length == 0 creates an ephemer clearing subpicture
        let mut ephemer = VlcFrame::new(vec![0]);
        ephemer.pts = vlc_tick_from_sec(5);
        ephemer.length = 0;
        let spu = dec.decode_frame(Some(&ephemer)).unwrap().unwrap();
        assert!(spu.ephemer);
        assert!(spu.regions.is_empty());
    }
}
