//! Pure-Rust port of `videolan/vlc` `modules/codec/webvtt/encvtt.c`.
//!
//! Encoder for WebVTT as ISO/IEC 14496-30 (`vttc`/`payl`/`sttg`/`vtte`) payload boxes.
//!
//! Upstream provenance:
//! - Original file: `modules/codec/webvtt/encvtt.c`
//! - Copyright (C) 2018 VideoLabs, VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// FourCC for WebVTT subtitle codec (`VLC_CODEC_WEBVTT = VLC_FOURCC('w','v','t','t')`).
pub const VLC_CODEC_WEBVTT: VlcFourcc = VlcFourcc::from_bytes(*b"wvtt");

/// ISO/IEC 14496-30 WebVTT cue box (`vttc`).
pub const ATOM_VTTC: [u8; 4] = *b"vttc";
/// ISO/IEC 14496-30 WebVTT cue payload box (`payl`).
pub const ATOM_PAYL: [u8; 4] = *b"payl";
/// ISO/IEC 14496-30 WebVTT cue settings box (`sttg`).
pub const ATOM_STTG: [u8; 4] = *b"sttg";
/// ISO/IEC 14496-30 WebVTT empty cue box (`vtte`).
pub const ATOM_VTTE: [u8; 4] = *b"vtte";

/// Feature flag indicating `style_flags` is set (`STYLE_HAS_FLAGS`).
pub const STYLE_HAS_FLAGS: u16 = 1 << 2;

/// Bold style flag (`STYLE_BOLD`).
pub const STYLE_BOLD: u16 = 1 << 0;
/// Italic style flag (`STYLE_ITALIC`).
pub const STYLE_ITALIC: u16 = 1 << 1;
/// Underline style flag (`STYLE_UNDERLINE`).
pub const STYLE_UNDERLINE: u16 = 1 << 5;

/// Subpicture region flag marking a text-based region (`VLC_SUBPIC_TEXT_FLAG_IS_TEXT`).
pub const VLC_SUBPIC_TEXT_FLAG_IS_TEXT: u32 = 1 << 7;

/// Subpicture left alignment flag (`SUBPICTURE_ALIGN_LEFT`).
pub const SUBPICTURE_ALIGN_LEFT: u32 = 0x1;
/// Subpicture right alignment flag (`SUBPICTURE_ALIGN_RIGHT`).
pub const SUBPICTURE_ALIGN_RIGHT: u32 = 0x2;
/// Subpicture top alignment flag (`SUBPICTURE_ALIGN_TOP`).
pub const SUBPICTURE_ALIGN_TOP: u32 = 0x4;
/// Subpicture bottom alignment flag (`SUBPICTURE_ALIGN_BOTTOM`).
pub const SUBPICTURE_ALIGN_BOTTOM: u32 = 0x8;

/// Text formatting style (`text_style_t` subset used by WebVTT encoder).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TextStyle {
    /// Feature flags (`i_features`), e.g. [`STYLE_HAS_FLAGS`].
    pub features: u16,
    /// Formatting style flags (`i_style_flags`), e.g. [`STYLE_BOLD`], [`STYLE_ITALIC`], [`STYLE_UNDERLINE`].
    pub style_flags: u16,
}

/// Ruby annotation span (`text_segment_ruby_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextSegmentRuby {
    /// Base text (`psz_base`).
    pub base: String,
    /// Ruby annotation text (`psz_rt`).
    pub rt: String,
}

/// Styled subtitle text segment (`text_segment_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextSegment {
    /// UTF-8 text of the segment (`psz_text`). `None` skips the segment.
    pub text: Option<String>,
    /// Optional style applied to this segment (`style`).
    pub style: Option<TextStyle>,
    /// Optional chain of ruby descriptions (`p_ruby`).
    pub ruby: Vec<TextSegmentRuby>,
}

/// Subtitle region (`subpicture_region_t` subset used by WebVTT encoder).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SubpictureRegion {
    /// Text and alignment flags (`text_flags`), including [`VLC_SUBPIC_TEXT_FLAG_IS_TEXT`],
    /// [`SUBPICTURE_ALIGN_LEFT`], and [`SUBPICTURE_ALIGN_RIGHT`].
    pub text_flags: u32,
    /// Region alignment flags (`i_align`), e.g. [`SUBPICTURE_ALIGN_TOP`].
    pub align: u32,
    /// Vertical position relative to alignment (`i_y`).
    pub y: i32,
    /// List of text segments (`p_text`).
    pub segments: Vec<TextSegment>,
}

impl SubpictureRegion {
    /// Returns `true` if the region is a text-based region (`subpicture_region_IsText`).
    pub const fn is_text(&self) -> bool {
        (self.text_flags & VLC_SUBPIC_TEXT_FLAG_IS_TEXT) != 0
    }
}

/// Subtitle picture (`subpicture_t` subset used by WebVTT encoder).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Subpicture {
    /// Regions composing this subtitle (`regions`).
    pub regions: Vec<SubpictureRegion>,
    /// Beginning of display date (`i_start`).
    pub start: VlcTick,
    /// End of display date (`i_stop`), or [`VLC_TICK_INVALID`].
    pub stop: VlcTick,
    /// Original height of the movie (`i_original_picture_height`).
    pub original_picture_height: u32,
}

/// Safe MP4/ISOBMFF box buffer writer mirroring VLC's `bo_t` (`vlc_boxes.h`).
#[derive(Debug, Clone, Default)]
struct BoxWriter {
    buf: Vec<u8>,
}

impl BoxWriter {
    fn with_capacity(capacity: usize) -> Self {
        Self {
            buf: Vec::with_capacity(capacity),
        }
    }

    fn len(&self) -> usize {
        self.buf.len()
    }

    fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    fn add_u8(&mut self, val: u8) {
        self.buf.push(val);
    }

    fn add_32be(&mut self, val: u32) {
        self.buf.extend_from_slice(&val.to_be_bytes());
    }

    fn set_32be(&mut self, offset: usize, val: u32) {
        let bytes = val.to_be_bytes();
        if let Some(dst) = self.buf.get_mut(offset..offset + 4) {
            dst.copy_from_slice(&bytes);
        }
    }

    fn add_mem(&mut self, data: &[u8]) {
        self.buf.extend_from_slice(data);
    }

    fn add_fourcc(&mut self, fcc: [u8; 4]) {
        self.buf.extend_from_slice(&fcc);
    }

    fn into_vec(self) -> Vec<u8> {
        self.buf
    }
}

/// WebVTT ISO/IEC 14496-30 subtitle encoder instance (`encoder_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WebvttEncoder {
    /// Output codec FourCC (`fmt_out.i_codec`).
    pub codec: VlcFourcc,
}

impl WebvttEncoder {
    /// Opens a WebVTT encoder if `codec` matches [`VLC_CODEC_WEBVTT`].
    pub fn open(codec: VlcFourcc) -> VlcResult<Self> {
        webvtt_open_encoder(codec)
    }

    /// Encodes a [`Subpicture`] into an ISO 14496-30 WebVTT [`VlcFrame`].
    pub fn encode(&self, spu: Option<&Subpicture>) -> Option<VlcFrame> {
        encode(spu)
    }
}

/// Opens the WebVTT encoder (`webvtt_OpenEncoder` in `encvtt.c`).
///
/// Returns [`VlcError::Generic`] when `codec != VLC_CODEC_WEBVTT`.
pub fn webvtt_open_encoder(codec: VlcFourcc) -> VlcResult<WebvttEncoder> {
    if codec != VLC_CODEC_WEBVTT {
        return Err(VlcError::Generic(format!(
            "unsupported output codec {codec}, expected {VLC_CODEC_WEBVTT}"
        )));
    }
    Ok(WebvttEncoder { codec })
}

/// Appends `data` to `box_writer`, escaping `&`, `<`, and `>` as numeric character references
/// (`bo_add_escaped` in `encvtt.c`).
fn bo_add_escaped(box_writer: &mut BoxWriter, data: &[u8]) {
    if !data.iter().any(|&b| matches!(b, b'&' | b'<' | b'>')) {
        box_writer.add_mem(data);
        return;
    }

    for &b in data {
        match b {
            b'&' => box_writer.add_mem(b"&#x26;"),
            b'<' => box_writer.add_mem(b"&#x3c;"),
            // Escapes forbidden `-->` sequence.
            b'>' => box_writer.add_mem(b"&#x3e;"),
            other => box_writer.add_u8(other),
        }
    }
}

/// Writes UTF-8 cue text while escaping special characters and breaking any double-newline
/// sequence across or within segments (`WriteText` in `encvtt.c`).
fn write_text(text: &str, box_writer: &mut BoxWriter, c_last: &mut u8) {
    let mut rem = text.as_bytes();
    while !rem.is_empty() {
        if let Some(newline_pos) = rem.iter().position(|&b| b == b'\n') {
            bo_add_escaped(box_writer, &rem[..newline_pos]);
            if (*c_last == b'\n' || *c_last == 0) && rem[0] == b'\n' {
                // Add line separator entity for empty line.
                box_writer.add_mem(b"&#x2028;");
            }
            box_writer.add_u8(b'\n');
            *c_last = b'\n';
            rem = &rem[newline_pos + 1..];
        } else {
            bo_add_escaped(box_writer, rem);
            *c_last = *rem.last().unwrap_or(&0);
            break;
        }
    }
}

/// Encodes a subpicture into ISO/IEC 14496-30 WebVTT boxes (`Encode` in `encvtt.c`).
pub fn encode(spu: Option<&Subpicture>) -> Option<VlcFrame> {
    let spu = spu?;
    let mut box_writer = BoxWriter::with_capacity(8);

    for region in &spu.regions {
        if !region.is_text()
            || region
                .segments
                .first()
                .and_then(|seg| seg.text.as_ref())
                .is_none()
        {
            continue;
        }

        let i_offset = box_writer.len();

        box_writer.add_32be(0);
        box_writer.add_fourcc(ATOM_VTTC);

        // Payload box (`payl`).
        box_writer.add_32be(0);
        box_writer.add_fourcc(ATOM_PAYL);

        let mut prevchar: u8 = 0;
        for segment in &region.segments {
            let Some(seg_text) = segment.text.as_deref() else {
                continue;
            };

            if !segment.ruby.is_empty() {
                box_writer.add_mem(b"<ruby>");
                for ruby in &segment.ruby {
                    write_text(&ruby.base, &mut box_writer, &mut prevchar);
                    box_writer.add_mem(b"<rt>");
                    write_text(&ruby.rt, &mut box_writer, &mut prevchar);
                    box_writer.add_mem(b"</rt>");
                }
                box_writer.add_mem(b"</ruby>");
                continue;
            }

            let styled = segment
                .style
                .filter(|s| (s.features & STYLE_HAS_FLAGS) != 0);

            if let Some(style) = styled {
                if (style.style_flags & STYLE_BOLD) != 0 {
                    box_writer.add_mem(b"<b>");
                }
                if (style.style_flags & STYLE_UNDERLINE) != 0 {
                    box_writer.add_mem(b"<u>");
                }
                if (style.style_flags & STYLE_ITALIC) != 0 {
                    box_writer.add_mem(b"<i>");
                }
            }

            write_text(seg_text, &mut box_writer, &mut prevchar);

            if let Some(style) = styled {
                if (style.style_flags & STYLE_BOLD) != 0 {
                    box_writer.add_mem(b"</b>");
                }
                if (style.style_flags & STYLE_UNDERLINE) != 0 {
                    box_writer.add_mem(b"</u>");
                }
                if (style.style_flags & STYLE_ITALIC) != 0 {
                    box_writer.add_mem(b"</i>");
                }
            }
        }

        let payl_size = (box_writer.len() - i_offset - 8) as u32;
        box_writer.set_32be(i_offset + 8, payl_size);

        // Settings box (`sttg`).
        if (region.text_flags & (SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_RIGHT)) != 0
            || (region.align & SUBPICTURE_ALIGN_TOP) != 0
        {
            let i_start = box_writer.len();

            box_writer.add_32be(0);
            box_writer.add_fourcc(ATOM_STTG);

            if (region.text_flags & SUBPICTURE_ALIGN_LEFT) != 0 {
                box_writer.add_mem(b"align:left");
            } else if (region.text_flags & SUBPICTURE_ALIGN_RIGHT) != 0 {
                box_writer.add_mem(b"align:right");
            }

            if (region.align & SUBPICTURE_ALIGN_TOP) != 0 {
                let mut offset: f32 = 100.0;
                if spu.original_picture_height > 0 {
                    offset = offset * (region.y as f32) / (spu.original_picture_height as f32);
                }
                if box_writer.len() != i_start + 8 {
                    box_writer.add_u8(b' ');
                }
                let line = format!("line:{offset:.2}%");
                box_writer.add_mem(line.as_bytes());
            }

            let sttg_size = (box_writer.len() - i_start) as u32;
            box_writer.set_32be(i_start, sttg_size);
        }

        let vttc_size = (box_writer.len() - i_offset) as u32;
        box_writer.set_32be(i_offset, vttc_size);
    }

    // No cue emitted -> emit empty cue box (`vtte`).
    if box_writer.is_empty() {
        box_writer.add_32be(8);
        box_writer.add_fourcc(ATOM_VTTE);
    }

    let mut frame = VlcFrame::new(box_writer.into_vec());
    frame.pts = spu.start;
    frame.dts = spu.start;
    if spu.stop != VLC_TICK_INVALID && spu.stop > spu.start {
        frame.length = spu.stop - spu.start;
    }

    Some(frame)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_encoder_validates_webvtt_codec() {
        assert!(webvtt_open_encoder(VLC_CODEC_WEBVTT).is_ok());
        let other = VlcFourcc::from_bytes(*b"subt");
        assert!(matches!(webvtt_open_encoder(other), Err(VlcError::Generic(_))));
    }

    #[test]
    fn encode_none_and_empty_spu_emit_none_and_vtte() {
        let enc = WebvttEncoder::open(VLC_CODEC_WEBVTT).unwrap();
        assert!(enc.encode(None).is_none());

        let empty_spu = Subpicture {
            regions: vec![],
            start: vlc_tick_from_ms(1_000),
            stop: vlc_tick_from_ms(3_500),
            original_picture_height: 1080,
        };
        let frame = enc.encode(Some(&empty_spu)).expect("empty spu emits vtte");
        assert_eq!(frame.data, [0, 0, 0, 8, b'v', b't', b't', b'e']);
        assert_eq!(frame.pts, vlc_tick_from_ms(1_000));
        assert_eq!(frame.dts, vlc_tick_from_ms(1_000));
        assert_eq!(frame.length, vlc_tick_from_ms(2_500));
    }

    #[test]
    fn encode_escapes_html_and_double_newlines_across_segments() {
        let spu = Subpicture {
            regions: vec![SubpictureRegion {
                text_flags: VLC_SUBPIC_TEXT_FLAG_IS_TEXT,
                align: 0,
                y: 0,
                segments: vec![
                    TextSegment {
                        text: Some("A & B <tag> -->\n".to_string()),
                        style: Some(TextStyle {
                            features: STYLE_HAS_FLAGS,
                            style_flags: STYLE_BOLD | STYLE_ITALIC,
                        }),
                        ruby: vec![],
                    },
                    TextSegment {
                        text: Some("\nNext".to_string()),
                        style: None,
                        ruby: vec![],
                    },
                ],
            }],
            start: vlc_tick_from_sec(2),
            stop: VLC_TICK_INVALID,
            original_picture_height: 0,
        };

        let frame = encode(Some(&spu)).unwrap();
        let expected_payl =
            b"<b><i>A &#x26; B &#x3c;tag&#x3e; --&#x3e;\n</b></i>&#x2028;\nNext";
        let payl_len = (8 + expected_payl.len()) as u32;
        let vttc_len = 8 + payl_len;

        assert_eq!(&frame.data[0..4], &vttc_len.to_be_bytes());
        assert_eq!(&frame.data[4..8], b"vttc");
        assert_eq!(&frame.data[8..12], &payl_len.to_be_bytes());
        assert_eq!(&frame.data[12..16], b"payl");
        assert_eq!(&frame.data[16..], expected_payl);
        assert_eq!(frame.length, 0);
    }

    #[test]
    fn encode_ruby_and_settings_box() {
        let spu = Subpicture {
            regions: vec![SubpictureRegion {
                text_flags: VLC_SUBPIC_TEXT_FLAG_IS_TEXT | SUBPICTURE_ALIGN_LEFT,
                align: SUBPICTURE_ALIGN_TOP,
                y: 270,
                segments: vec![TextSegment {
                    text: Some("fallback".to_string()),
                    style: None,
                    ruby: vec![TextSegmentRuby {
                        base: "漢".to_string(),
                        rt: "かん".to_string(),
                    }],
                }],
            }],
            start: vlc_tick_from_ms(500),
            stop: vlc_tick_from_ms(1_500),
            original_picture_height: 1080,
        };

        let frame = encode(Some(&spu)).unwrap();
        let expected_payl = "<ruby>漢<rt>かん</rt></ruby>".as_bytes();
        let expected_sttg = b"align:left line:25.00%";
        let payl_box_len = 8 + expected_payl.len();
        let sttg_box_len = 8 + expected_sttg.len();
        let total_len = 8 + payl_box_len + sttg_box_len;

        assert_eq!(frame.data.len(), total_len);
        assert_eq!(&frame.data[0..4], &(total_len as u32).to_be_bytes());
        assert_eq!(&frame.data[4..8], b"vttc");
        assert_eq!(&frame.data[16..16 + expected_payl.len()], expected_payl);
        let sttg_off = 8 + payl_box_len;
        assert_eq!(
            &frame.data[sttg_off..sttg_off + 4],
            &(sttg_box_len as u32).to_be_bytes()
        );
        assert_eq!(&frame.data[sttg_off + 4..sttg_off + 8], b"sttg");
        assert_eq!(&frame.data[sttg_off + 8..], expected_sttg);
    }
}
