//! Pure-Rust port of `videolan/vlc` `modules/codec/textst.c`
//! (HDMV TextST subtitles decoder).
//!
//! Adapted from libbluray `textst_decode.c`.
//! Upstream VLC provenance: Copyright (C) 2017 Videolan Authors /
//! Copyright (C) 2013 Petri Hintukainen.
//! Licensed under LGPL-2.1-or-later (matching upstream `modules/codec/textst.c`).

use crate::prelude::*;

/// FourCC for Blu-ray HDMV TextST subtitles (`VLC_CODEC_BD_TEXT = 'b','d','t','x'`).
pub const VLC_CODEC_BD_TEXT: VlcFourcc = VlcFourcc::from_bytes(*b"bdtx");

/// Frame flag indicating corrupted payload (`VLC_FRAME_FLAG_CORRUPTED` / `BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Subpicture bottom alignment flag (`SUBPICTURE_ALIGN_BOTTOM`).
pub const SUBPICTURE_ALIGN_BOTTOM: i32 = 0x8;

/// Text style feature flags (`text_style_t::i_features`).
pub const STYLE_NO_DEFAULTS: u16 = 0x0;
pub const STYLE_HAS_FONT_COLOR: u16 = 1 << 0;
pub const STYLE_HAS_FONT_ALPHA: u16 = 1 << 1;
pub const STYLE_HAS_FLAGS: u16 = 1 << 2;
pub const STYLE_HAS_OUTLINE_COLOR: u16 = 1 << 3;
pub const STYLE_HAS_OUTLINE_ALPHA: u16 = 1 << 4;

/// Text style formatting flags (`text_style_t::i_style_flags`).
pub const STYLE_BOLD: u16 = 1 << 0;
pub const STYLE_ITALIC: u16 = 1 << 1;
pub const STYLE_OUTLINE: u16 = 1 << 2;

/// HDMV TextST inline data escape marker.
pub const BD_TEXTST_ESCAPE: u8 = 0x1b;

/// HDMV TextST inline data element types (`BD_TEXTST_DATA_*`).
pub const BD_TEXTST_DATA_STRING: u8 = 1;
pub const BD_TEXTST_DATA_FONT_ID: u8 = 2;
pub const BD_TEXTST_DATA_FONT_STYLE: u8 = 3;
pub const BD_TEXTST_DATA_FONT_SIZE: u8 = 4;
pub const BD_TEXTST_DATA_FONT_COLOR: u8 = 5;
pub const BD_TEXTST_DATA_NEWLINE: u8 = 0x0a;
pub const BD_TEXTST_DATA_RESET_STYLE: u8 = 0x0b;

/// TextST font style bitmask constants within `BD_TEXTST_DATA_FONT_STYLE` payload.
const FONT_STYLE_BOLD_MASK: u8 = 0x01;
const FONT_STYLE_ITALIC_MASK: u8 = 0x02;
const FONT_STYLE_OUTLINE_MASK: u8 = 0x04;

/// Minimum dialog presentation segment size checked by `Decode` (`i_buffer > 18`).
const TEXTST_MIN_PACKET_LEN: usize = 19;
/// Offset where region payload begins in a TextST packet (`&p_block->p_buffer[13]`).
const TEXTST_REGION_OFFSET: usize = 13;

/// Convert a 90 kHz MPEG timestamp (`ts_90khz_t`) to a relative `VlcTick` (`FROM_SCALE_NZ`).
#[inline]
pub const fn from_scale_nz(ts_90khz: i64) -> VlcTick {
    ts_90khz * 100 / 9
}

/// Convert a 90 kHz MPEG timestamp (`ts_90khz_t`) to an absolute `VlcTick` (`FROM_SCALE`).
#[inline]
pub const fn from_scale(ts_90khz: i64) -> VlcTick {
    VLC_TICK_0 + from_scale_nz(ts_90khz)
}

/// Read a 16-bit big-endian unsigned integer (`GetWBE`).
#[inline]
fn get_wbe(bytes: &[u8]) -> u16 {
    u16::from_be_bytes([bytes[0], bytes[1]])
}

/// Read a 32-bit big-endian unsigned integer (`GetDWBE`).
#[inline]
fn get_dwbe(bytes: &[u8]) -> u32 {
    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

/// Subtitle text formatting style (`text_style_t` subset used by TextST).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextStyle {
    pub features: u16,
    pub style_flags: u16,
    pub font_color: u32,
    pub font_alpha: u8,
    pub outline_color: u32,
    pub outline_alpha: u8,
}

impl TextStyle {
    /// Mirrors `text_style_Create(STYLE_NO_DEFAULTS)`.
    pub fn no_defaults() -> Self {
        Self::default()
    }
}

/// A styled text segment (`text_segment_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextSegment {
    pub text: String,
    pub style: Option<TextStyle>,
}

impl TextSegment {
    /// Mirrors `text_segment_New`.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: None,
        }
    }
}

/// Subtitle updater region (`substext_updater_region_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubstextUpdaterRegion {
    pub align: i32,
    pub absolute: bool,
    pub in_window: bool,
    pub segments: Vec<TextSegment>,
}

impl Default for SubstextUpdaterRegion {
    fn default() -> Self {
        Self {
            align: SUBPICTURE_ALIGN_BOTTOM,
            absolute: false,
            in_window: false,
            segments: Vec::new(),
        }
    }
}

/// Decoded TextST subpicture (`subpicture_t` + `subtext_updater_sys_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextstSubpicture {
    pub start: VlcTick,
    pub stop: VlcTick,
    pub regions: Vec<SubstextUpdaterRegion>,
}

/// HDMV TextST decoder state (`decoder_sys_t`).
#[derive(Debug, Clone)]
pub struct TextstDecoder {
    pub palette: [u32; 256],
}

impl Default for TextstDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl TextstDecoder {
    /// Create a decoder with the default all-`0xFF` palette (`memset(..., 0xFF, ...)`).
    pub fn new() -> Self {
        Self {
            palette: [0xFFFF_FFFF; 256],
        }
    }

    /// Open a TextST decoder for the given input codec (`Open`).
    ///
    /// Returns `Err(VlcError::Unsupported(_))` / `Generic` when `codec != VLC_CODEC_BD_TEXT`.
    pub fn open(codec: VlcFourcc) -> VlcResult<Self> {
        if codec != VLC_CODEC_BD_TEXT {
            return Err(VlcError::Generic(format!(
                "unsupported codec {codec}; expected {VLC_CODEC_BD_TEXT}"
            )));
        }
        Ok(Self::new())
    }

    /// Decode a TextST palette update block (`textst_Decode_palette`).
    ///
    /// Converts YCrCbT limited-range palette entries (`index, Y, Cr, Cb, T`) into
    /// ARGB full-range `u32` entries and returns the number of payload bytes
    /// accounted for by the declared palette size (clamped to available bytes),
    /// matching upstream `textst.c`.
    pub fn decode_palette(&mut self, data: &[u8]) -> usize {
        if data.len() < 2 {
            return data.len();
        }

        let declared_size = get_wbe(data) as usize;
        let payload = &data[2..];
        let size = payload.len().min(declared_size);
        let mut slice = &payload[..size];

        while slice.len() > 4 {
            let index = slice[0] as usize;
            let y = slice[1] as f64;
            let cr_off = (slice[2] as i32 - 128) as f64;
            let cb_off = (slice[3] as i32 - 128) as f64;
            let transparency = slice[4];

            let r = (y + 1.402_f32 as f64 * cr_off).clamp(0.0, 255.0) as u32;
            let g = (y - 0.34414 * cb_off - 0.71414 * cr_off).clamp(0.0, 255.0) as u32;
            let b = (y + 1.722 * cb_off).clamp(0.0, 255.0) as u32;
            let a = (0xFFu32 - transparency as u32) << 24;

            self.palette[index] = (r << 16) | (g << 8) | b | a;
            slice = &slice[5..];
        }

        size
    }

    /// Parse a single TextST region payload into `region` (`textst_FillRegion`).
    ///
    /// Returns `data_length` (or remaining bytes if truncated before `data_length`),
    /// matching upstream `textst.c`.
    pub fn fill_region(&self, data: &[u8], region: &mut SubstextUpdaterRegion) -> usize {
        if data.len() < 4 {
            return data.len();
        }

        let data_length = get_wbe(&data[2..4]) as usize;
        let body = &data[4..];
        if body.len() < data_length {
            return body.len();
        }

        let mut rem = &body[..data_length];
        let mut style: Option<TextStyle> = None;

        while rem.len() > 3 {
            let code = rem[0];
            if code != BD_TEXTST_ESCAPE {
                rem = &rem[1..];
                continue;
            }

            let elem_type = rem[1];
            let length = rem[2] as usize;
            rem = &rem[3..];

            if length > rem.len() {
                break;
            }

            match elem_type {
                BD_TEXTST_DATA_STRING => {
                    let raw = &rem[..length];
                    let nul_end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
                    let text = String::from_utf8_lossy(&raw[..nul_end]).into_owned();
                    let mut seg = TextSegment::new(text);
                    if let Some(ref st) = style {
                        seg.style = Some(st.clone());
                    }
                    region.segments.push(seg);
                }
                BD_TEXTST_DATA_FONT_ID => {
                    // font_id in rem[0] (unused in upstream)
                }
                BD_TEXTST_DATA_FONT_STYLE => {
                    if rem.len() > 2 {
                        let st = style.get_or_insert_with(TextStyle::no_defaults);
                        if (rem[0] & FONT_STYLE_BOLD_MASK) != 0 {
                            st.style_flags |= STYLE_BOLD;
                        }
                        if (rem[0] & FONT_STYLE_ITALIC_MASK) != 0 {
                            st.style_flags |= STYLE_ITALIC;
                        }
                        if (rem[0] & FONT_STYLE_OUTLINE_MASK) != 0 {
                            st.style_flags |= STYLE_OUTLINE;
                        }
                        let pal_entry = self.palette[rem[1] as usize];
                        st.outline_color = pal_entry & 0x00FF_FFFF;
                        st.outline_alpha = (pal_entry >> 24) as u8;
                        st.features |=
                            STYLE_HAS_FLAGS | STYLE_HAS_OUTLINE_ALPHA | STYLE_HAS_OUTLINE_COLOR;
                    }
                }
                BD_TEXTST_DATA_FONT_SIZE => {
                    // unused in upstream
                }
                BD_TEXTST_DATA_FONT_COLOR => {
                    if rem.len() > 1 {
                        let st = style.get_or_insert_with(TextStyle::no_defaults);
                        let pal_entry = self.palette[rem[1] as usize];
                        st.font_color = pal_entry & 0x00FF_FFFF;
                        st.font_alpha = (pal_entry >> 24) as u8;
                        st.features |= STYLE_HAS_FONT_ALPHA | STYLE_HAS_FONT_COLOR;
                    }
                }
                BD_TEXTST_DATA_NEWLINE => {
                    region.segments.push(TextSegment::new("\n"));
                }
                BD_TEXTST_DATA_RESET_STYLE => {
                    style = None;
                }
                _ => {}
            }

            rem = &rem[length..];
        }

        data_length
    }

    /// Parse palette update (if signaled) and all regions (`textst_FillRegions`).
    pub fn fill_regions(&mut self, data: &[u8]) -> Vec<SubstextUpdaterRegion> {
        let mut regions = vec![SubstextUpdaterRegion::default()];
        if data.is_empty() {
            return regions;
        }

        let palette_update_flag = (data[0] >> 7) != 0;
        let mut rem = &data[1..];

        if palette_update_flag {
            let read_len = self.decode_palette(rem);
            let advance = read_len.min(rem.len());
            rem = &rem[advance..];
        }

        if rem.len() > 2 {
            let region_count = rem[0];
            rem = &rem[1..];

            for i in 0..region_count {
                if rem.len() <= 4 {
                    break;
                }
                if i > 0 {
                    regions.push(SubstextUpdaterRegion::default());
                }
                let target = regions.last_mut().expect("region exists");
                let read_len = self.fill_region(rem, target);
                target.align = SUBPICTURE_ALIGN_BOTTOM;
                let advance = read_len.min(rem.len());
                rem = &rem[advance..];
            }
        }

        regions
    }

    /// Decode an HDMV TextST dialog presentation frame (`Decode`).
    ///
    /// Passing `None` represents a drain call and returns `Ok(None)`.
    /// Corrupted or undersized frames are ignored and return `Ok(None)`,
    /// matching upstream `VLCDEC_SUCCESS` without queuing a subpicture.
    pub fn decode(&mut self, frame: Option<&VlcFrame>) -> VlcResult<Option<TextstSubpicture>> {
        let Some(frame) = frame else {
            return Ok(None);
        };

        if frame.data.len() < TEXTST_MIN_PACKET_LEN || (frame.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            return Ok(None);
        }

        let buf = &frame.data;
        let start_90k = (((buf[3] & 0x01) as i64) << 32) | (get_dwbe(&buf[4..8]) as i64);
        let stop_90k = (((buf[8] & 0x01) as i64) << 32) | (get_dwbe(&buf[9..13]) as i64);

        let mut start = from_scale(start_90k);
        let mut stop = from_scale(stop_90k);
        if start < frame.dts {
            stop += frame.dts - start;
            start = frame.dts;
        }

        let mut regions = self.fill_regions(&buf[TEXTST_REGION_OFFSET..]);
        if let Some(first) = regions.first_mut() {
            first.absolute = false;
            first.in_window = false;
        }

        Ok(Some(TextstSubpicture {
            start,
            stop,
            regions,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_validates_codec_and_initializes_palette() {
        assert!(TextstDecoder::open(VlcFourcc::from_bytes(*b"subt")).is_err());
        let dec = TextstDecoder::open(VLC_CODEC_BD_TEXT).expect("bdtx codec opens");
        assert!(dec.palette.iter().all(|&c| c == 0xFFFF_FFFF));
    }

    #[test]
    fn decode_palette_converts_ycrcbt_to_argb() {
        let mut dec = TextstDecoder::new();
        // size = 5: index 2, Y=235, Cr=128, Cb=128, T=0x10 -> white-ish with alpha 0xEF
        let data = [0x00, 0x05, 2, 235, 128, 128, 0x10];
        let read = dec.decode_palette(&data);
        assert_eq!(read, 5);
        assert_eq!(dec.palette[2], 0xEF_EB_EB_EB);
    }

    #[test]
    fn fill_region_parses_styles_text_newline_and_reset() {
        let mut dec = TextstDecoder::new();
        dec.palette[1] = 0xFF_11_22_33; // outline
        dec.palette[2] = 0xAA_44_55_66; // font color

        // Inline elements:
        // - FONT_STYLE: bold | outline, palette 1, thickness 1 (len=3)
        // - FONT_COLOR: palette 2 (len=2)
        // - STRING: "Hi" (len=2)
        // - NEWLINE: (len=0)
        // - RESET_STYLE: (len=0)
        // - STRING: "!" (len=1)
        let body = [
            BD_TEXTST_ESCAPE, BD_TEXTST_DATA_FONT_STYLE, 3, 0x05, 1, 1,
            BD_TEXTST_ESCAPE, BD_TEXTST_DATA_FONT_COLOR, 2, 0, 2,
            BD_TEXTST_ESCAPE, BD_TEXTST_DATA_STRING, 2, b'H', b'i',
            BD_TEXTST_ESCAPE, BD_TEXTST_DATA_NEWLINE, 0,
            BD_TEXTST_ESCAPE, BD_TEXTST_DATA_RESET_STYLE, 0,
            BD_TEXTST_ESCAPE, BD_TEXTST_DATA_STRING, 1, b'!',
        ];
        let mut region_pkt = vec![0x00, 0x00];
        region_pkt.extend_from_slice(&(body.len() as u16).to_be_bytes());
        region_pkt.extend_from_slice(&body);

        let mut region = SubstextUpdaterRegion::default();
        let consumed = dec.fill_region(&region_pkt, &mut region);
        assert_eq!(consumed, body.len());
        assert_eq!(region.segments.len(), 3);

        assert_eq!(region.segments[0].text, "Hi");
        let st = region.segments[0].style.as_ref().expect("styled segment");
        assert_eq!(st.style_flags, STYLE_BOLD | STYLE_OUTLINE);
        assert_eq!(st.outline_color, 0x0011_2233);
        assert_eq!(st.outline_alpha, 0xFF);
        assert_eq!(st.font_color, 0x0044_5566);
        assert_eq!(st.font_alpha, 0xAA);
        assert_eq!(
            st.features,
            STYLE_HAS_FLAGS
                | STYLE_HAS_OUTLINE_ALPHA
                | STYLE_HAS_OUTLINE_COLOR
                | STYLE_HAS_FONT_ALPHA
                | STYLE_HAS_FONT_COLOR
        );

        assert_eq!(region.segments[1].text, "\n");
        assert!(region.segments[1].style.is_none());

        assert_eq!(region.segments[2].text, "!");
        assert!(region.segments[2].style.is_none());
    }

    #[test]
    fn decode_handles_timestamps_dts_shift_and_corrupted_frames() {
        let mut dec = TextstDecoder::new();

        // Drain and corrupted frame return Ok(None)
        assert_eq!(dec.decode(None).unwrap(), None);
        let mut bad = VlcFrame::new(vec![0u8; 25]);
        bad.flags = BLOCK_FLAG_CORRUPTED;
        assert_eq!(dec.decode(Some(&bad)).unwrap(), None);

        // Build valid 26-byte packet:
        // start_90k = 90_000 (1s), stop_90k = 270_000 (3s), dts = 5s
        let mut pkt = vec![0u8; 13];
        pkt[3] = 0;
        pkt[4..8].copy_from_slice(&90_000u32.to_be_bytes());
        pkt[8] = 0;
        pkt[9..13].copy_from_slice(&270_000u32.to_be_bytes());
        // Region header: palette_update=0, region_count=1
        pkt.push(0x00);
        pkt.push(1);
        // 1 region: flags=0, style_ref=0, data_len=5, STRING "OK"
        let body = [BD_TEXTST_ESCAPE, BD_TEXTST_DATA_STRING, 2, b'O', b'K'];
        pkt.extend_from_slice(&[0, 0]);
        pkt.extend_from_slice(&(body.len() as u16).to_be_bytes());
        pkt.extend_from_slice(&body);

        let mut frame = VlcFrame::new(pkt);
        frame.dts = vlc_tick_from_sec(5);

        let sub = dec.decode(Some(&frame)).unwrap().expect("decoded subpicture");
        assert_eq!(sub.start, vlc_tick_from_sec(5));
        assert_eq!(sub.stop, vlc_tick_from_sec(7));
        assert_eq!(sub.regions.len(), 1);
        assert_eq!(sub.regions[0].align, SUBPICTURE_ALIGN_BOTTOM);
        assert!(!sub.regions[0].absolute);
        assert!(!sub.regions[0].in_window);
        assert_eq!(sub.regions[0].segments[0].text, "OK");
    }
}
