//! Pure-Rust port of `videolan/vlc` `modules/codec/scte27.c` (SCTE-27 subtitles decoder).
//!
//! Upstream provenance:
//! - Original file: `modules/codec/scte27.c` (Copyright (C) Laurent Aimar)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// SCTE-27 table identifier (`0xc6`).
pub const SCTE27_TABLE_ID: u8 = 0xc6;

/// SCTE-27 input codec FourCC (`VLC_CODEC_SCTE_27`, `'S','C','2','7'`).
pub const VLC_CODEC_SCTE_27: VlcFourcc = VlcFourcc::from_bytes(*b"SC27");

/// Palettized YUV output chroma FourCC (`VLC_CODEC_YUVP`, `'Y','U','V','P'`).
pub const VLC_CODEC_YUVP: VlcFourcc = VlcFourcc::from_bytes(*b"YUVP");

/// Corrupted input frame flag (`BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 1 << 10;

/// Module capability metadata matching `vlc_module_begin()`.
pub const SCTE27_MODULE_DESCRIPTION: &str = "SCTE-27 decoder";
pub const SCTE27_MODULE_SHORTNAME: &str = "SCTE-27";
pub const SCTE27_MODULE_CAPABILITY: &str = "spu decoder";
pub const SCTE27_MODULE_SCORE: i32 = 51;

/// YUVA color parsed from an SCTE-27 bitmap header (`scte27_color_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Scte27Color {
    pub y: u8,
    pub u: u8,
    pub v: u8,
    pub alpha: u8,
}

/// Default transparent color (`scte27_color_transparent`).
pub const SCTE27_COLOR_TRANSPARENT: Scte27Color = Scte27Color {
    y: 0x00,
    u: 0x80,
    v: 0x80,
    alpha: 0x00,
};

impl Scte27Color {
    /// Converts into a `[y, u, v, alpha]` palette entry.
    pub const fn to_palette_entry(self) -> [u8; 4] {
        [self.y, self.u, self.v, self.alpha]
    }
}

/// Palette indices used in rendered SCTE-27 YUVP regions.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum PaletteColorIndex {
    Frame = 0,
    Character = 1,
    Outline = 2,
    Shadow = 3,
}

/// 4-entry YUVA palette (`video_palette_t` for SCTE-27).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Scte27Palette {
    pub entries: usize,
    pub palette: [[u8; 4]; 4],
}

/// Rendered SCTE-27 subpicture bitmap region (`subpicture_region_t` + `VLC_CODEC_YUVP` picture).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Scte27Region {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub sar: VlcRational,
    pub chroma: VlcFourcc,
    pub palette: Scte27Palette,
    pub pixels: Vec<u8>,
    pub absolute: bool,
    pub in_window: bool,
}

impl Scte27Region {
    /// Writes a single YUVP palette index pixel (`SetYUVPPixel`).
    #[inline]
    pub fn set_yuvp_pixel(&mut self, x: i32, y: i32, value: u8) {
        if x >= 0 && y >= 0 && x < self.width && y < self.height {
            let idx = (y as usize) * (self.width as usize) + (x as usize);
            if let Some(slot) = self.pixels.get_mut(idx) {
                *slot = value;
            }
        }
    }
}

/// Decoded SCTE-27 subpicture (`subpicture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Scte27Subpicture {
    pub original_picture_width: u32,
    pub original_picture_height: u32,
    pub ephemer: bool,
    pub start: VlcTick,
    pub stop: VlcTick,
    pub regions: Vec<Scte27Region>,
}

/// Display standard timings and dimensions defined in `DecodeSubtitleMessage`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DisplayStandardInfo {
    pub original_width: u32,
    pub original_height: u32,
    pub frame_duration: VlcTick,
    pub known: bool,
}

/// Returns picture dimensions and frame duration for an SCTE-27 `display_standard` code.
pub const fn display_standard_info(display_standard: u8) -> DisplayStandardInfo {
    match display_standard {
        0 => DisplayStandardInfo {
            original_width: 720,
            original_height: 480,
            frame_duration: 33_367,
            known: true,
        },
        1 => DisplayStandardInfo {
            original_width: 720,
            original_height: 576,
            frame_duration: vlc_tick_from_ms(40),
            known: true,
        },
        2 => DisplayStandardInfo {
            original_width: 1280,
            original_height: 720,
            frame_duration: 16_683,
            known: true,
        },
        3 => DisplayStandardInfo {
            original_width: 1920,
            original_height: 1080,
            frame_duration: 16_683,
            known: true,
        },
        _ => DisplayStandardInfo {
            original_width: 0,
            original_height: 0,
            frame_duration: vlc_tick_from_ms(40),
            known: false,
        },
    }
}

/// MSB-first bitstream reader mirroring `vlc_bits.h` (`bs_t`).
#[derive(Debug, Clone)]
pub struct BitReader<'a> {
    data: &'a [u8],
    pos_bits: usize,
}

impl<'a> BitReader<'a> {
    /// Initializes a bitstream reader over `data` (`bs_init`).
    pub const fn new(data: &'a [u8]) -> Self {
        Self { data, pos_bits: 0 }
    }

    /// Returns `true` when all bits have been consumed (`bs_eof`).
    pub const fn eof(&self) -> bool {
        self.pos_bits >= self.data.len() * 8
    }

    /// Skips `count` bits (`bs_skip`).
    pub fn skip(&mut self, count: usize) {
        let total_bits = self.data.len() * 8;
        self.pos_bits = self.pos_bits.saturating_add(count).min(total_bits);
    }

    /// Reads a single bit (`bs_read1`), returning `0` at EOF.
    pub fn read1(&mut self) -> u32 {
        let total_bits = self.data.len() * 8;
        if self.pos_bits >= total_bits {
            return 0;
        }
        let byte = self.data[self.pos_bits / 8];
        let shift = 7 - (self.pos_bits % 8);
        self.pos_bits += 1;
        u32::from((byte >> shift) & 1)
    }

    /// Reads `count` (up to 32) bits MSB-first (`bs_read`).
    pub fn read(&mut self, count: usize) -> u32 {
        let mut value = 0u32;
        for _ in 0..count {
            value = (value << 1) | self.read1();
        }
        value
    }
}

/// Reads a 16-bit SCTE-27 YUVA color (`bs_read_color`).
pub fn bs_read_color(bs: &mut BitReader<'_>) -> Scte27Color {
    let y = (bs.read(5) as u8) << 3;
    let alpha = if bs.read1() != 0 { 0xff } else { 0x80 };
    let v = (bs.read(5) as u8) << 3;
    let u = (bs.read(5) as u8) << 3;
    Scte27Color { y, u, v, alpha }
}

/// Decodes a simple bitmap subtitle payload into a `VLC_CODEC_YUVP` region (`DecodeSimpleBitmap`).
pub fn decode_simple_bitmap(data: &[u8]) -> Option<Scte27Region> {
    let mut bs = BitReader::new(data);

    bs.skip(5);
    let is_framed = bs.read(1);
    let outline_style = bs.read(2);
    let character_color = bs_read_color(&mut bs);
    let top_h = bs.read(12) as i32;
    let top_v = bs.read(12) as i32;
    let bottom_h = bs.read(12) as i32;
    let bottom_v = bs.read(12) as i32;
    if top_h >= bottom_h || top_v >= bottom_v {
        return None;
    }

    let mut frame_top_h = top_h;
    let mut frame_top_v = top_v;
    let mut frame_bottom_h = bottom_h;
    let mut frame_bottom_v = bottom_v;
    let mut frame_color = SCTE27_COLOR_TRANSPARENT;

    if is_framed != 0 {
        frame_top_h = bs.read(12) as i32;
        frame_top_v = bs.read(12) as i32;
        frame_bottom_h = bs.read(12) as i32;
        frame_bottom_v = bs.read(12) as i32;
        frame_color = bs_read_color(&mut bs);
        if frame_top_h > top_h
            || frame_top_v > top_v
            || frame_bottom_h < bottom_h
            || frame_bottom_v < bottom_v
        {
            return None;
        }
    }

    let mut outline_thickness: i32 = 0;
    let mut outline_color = SCTE27_COLOR_TRANSPARENT;
    let mut shadow_right: i32 = 0;
    let mut shadow_bottom: i32 = 0;
    let mut shadow_color = SCTE27_COLOR_TRANSPARENT;

    if outline_style == 1 {
        bs.skip(4);
        outline_thickness = bs.read(4) as i32;
        outline_color = bs_read_color(&mut bs);
    } else if outline_style == 2 {
        shadow_right = bs.read(4) as i32;
        shadow_bottom = bs.read(4) as i32;
        shadow_color = bs_read_color(&mut bs);
    } else if outline_style == 3 {
        bs.skip(24);
    }

    bs.skip(16); // bitmap_compressed_length

    let bitmap_h = (bottom_h - top_h) as usize;
    let bitmap_v = (bottom_v - top_v) as usize;
    let bitmap_size = bitmap_h.checked_mul(bitmap_v)?;
    let mut bitmap = vec![false; bitmap_size];

    let mut position = 0usize;
    while position < bitmap_size {
        if bs.eof() {
            bitmap[position..bitmap_size].fill(false);
            break;
        }

        let mut run_on_length = 0usize;
        let mut run_off_length = 0usize;

        if bs.read1() == 0 {
            if bs.read1() == 0 {
                if bs.read1() == 0 {
                    if bs.read(2) == 1 {
                        let next = ((position / bitmap_h + 1) * bitmap_h).min(bitmap_size);
                        while position < next {
                            bitmap[position] = false;
                            position += 1;
                        }
                    }
                } else {
                    run_on_length = 4;
                }
            } else {
                run_off_length = 6;
            }
        } else {
            run_on_length = 3;
            run_off_length = 5;
        }

        if run_on_length > 0 {
            let mut run = bs.read(run_on_length) as usize;
            if run == 0 {
                run = 1 << run_on_length;
            }
            while position < bitmap_size && run > 0 {
                bitmap[position] = true;
                position += 1;
                run -= 1;
            }
        }
        if run_off_length > 0 {
            let mut run = bs.read(run_off_length) as usize;
            if run == 0 {
                run = 1 << run_off_length;
            }
            while position < bitmap_size && run > 0 {
                bitmap[position] = false;
                position += 1;
                run -= 1;
            }
        }
    }

    let (margin_h, margin_v) = if outline_style == 1 {
        (outline_thickness, outline_thickness)
    } else if outline_style == 2 {
        (shadow_right, shadow_bottom)
    } else {
        (0, 0)
    };

    frame_top_h -= margin_h;
    frame_top_v -= margin_v;
    frame_bottom_h += margin_h;
    frame_bottom_v += margin_v;

    let frame_h = frame_bottom_h - frame_top_h;
    let frame_v = frame_bottom_v - frame_top_v;
    let bitmap_oh = top_h - frame_top_h;
    let bitmap_ov = top_v - frame_top_v;

    let palette = Scte27Palette {
        entries: 4,
        palette: [
            frame_color.to_palette_entry(),
            character_color.to_palette_entry(),
            outline_color.to_palette_entry(),
            shadow_color.to_palette_entry(),
        ],
    };

    let pixel_count = usize::try_from(frame_h).ok()?.checked_mul(usize::try_from(frame_v).ok()?)?;
    let mut region = Scte27Region {
        x: frame_top_h,
        y: frame_top_v,
        width: frame_h,
        height: frame_v,
        sar: VlcRational::new(0, 1),
        chroma: VLC_CODEC_YUVP,
        palette,
        pixels: vec![PaletteColorIndex::Frame as u8; pixel_count],
        absolute: true,
        in_window: false,
    };

    if outline_style == 1 {
        let mut circle = [[false; 16]; 16];
        let thickness_sq = outline_thickness * outline_thickness;
        for dy in 0..=15 {
            for dx in 0..=15 {
                let dxi = dx as i32;
                let dyi = dy as i32;
                circle[dy][dx] = (dxi > 0 || dyi > 0) && (dxi * dxi + dyi * dyi <= thickness_sq);
            }
        }
        let max_d = outline_thickness.clamp(0, 15);
        for by in 0..bitmap_v {
            for bx in 0..bitmap_h {
                if !bitmap[by * bitmap_h + bx] {
                    continue;
                }
                let cx = bx as i32 + bitmap_oh;
                let cy = by as i32 + bitmap_ov;
                for dy in 0..=max_d {
                    for dx in 0..=max_d {
                        if circle[dy as usize][dx as usize] {
                            let c = PaletteColorIndex::Outline as u8;
                            region.set_yuvp_pixel(cx + dx, cy + dy, c);
                            region.set_yuvp_pixel(cx - dx, cy + dy, c);
                            region.set_yuvp_pixel(cx + dx, cy - dy, c);
                            region.set_yuvp_pixel(cx - dx, cy - dy, c);
                        }
                    }
                }
            }
        }
    } else if outline_style == 2 {
        let c = PaletteColorIndex::Shadow as u8;
        for by in 0..bitmap_v {
            for bx in 0..bitmap_h {
                if bitmap[by * bitmap_h + bx] {
                    region.set_yuvp_pixel(
                        bx as i32 + bitmap_oh + shadow_right,
                        by as i32 + bitmap_ov + shadow_bottom,
                        c,
                    );
                }
            }
        }
    }

    let char_idx = PaletteColorIndex::Character as u8;
    for by in 0..bitmap_v {
        for bx in 0..bitmap_h {
            if bitmap[by * bitmap_h + bx] {
                region.set_yuvp_pixel(bx as i32 + bitmap_oh, by as i32 + bitmap_ov, char_idx);
            }
        }
    }

    Some(region)
}

/// Decodes a complete SCTE-27 `subtitle_message` buffer (`DecodeSubtitleMessage`).
pub fn decode_subtitle_message(
    data: &[u8],
    date: VlcTick,
) -> VlcResult<Option<Scte27Subpicture>> {
    if data.len() < 12 {
        return Err(VlcError::Generic("corrupted subtitle_message".to_string()));
    }

    let _pre_clear_display = (data[3] & 0x80) != 0;
    let display_standard = data[3] & 0x1f;
    let subtitle_type = data[8] >> 4;
    let display_duration = (((data[8] & 0x07) as i64) << 8) | i64::from(data[9]);
    let block_length = u16::from_be_bytes([data[10], data[11]]) as usize;

    let payload = &data[12..];
    if block_length > payload.len() {
        return Err(VlcError::Generic("corrupted subtitle_message".to_string()));
    }

    if subtitle_type != 1 {
        // Reserved subtitle_type
        return Ok(None);
    }

    let region = decode_simple_bitmap(&payload[..block_length])
        .ok_or_else(|| VlcError::Generic("corrupted subtitle_message".to_string()))?;

    let std_info = display_standard_info(display_standard);
    let stop = date.saturating_add(display_duration.saturating_mul(std_info.frame_duration));

    Ok(Some(Scte27Subpicture {
        original_picture_width: std_info.original_width,
        original_picture_height: std_info.original_height,
        ephemer: true,
        start: date,
        stop,
        regions: vec![region],
    }))
}

/// Stateful SCTE-27 SPU decoder (`decoder_sys_t` + `Open`/`Close`/`Decode`).
#[derive(Debug, Clone)]
pub struct Scte27Decoder {
    pub segment_id: i32,
    pub segment_buffer: Vec<u8>,
    pub segment_date: VlcTick,
    pub codec_in: VlcFourcc,
    pub codec_out: VlcFourcc,
}

impl Scte27Decoder {
    /// Opens an SCTE-27 decoder for `codec_in` (`Open`).
    pub fn open(codec_in: VlcFourcc) -> VlcResult<Self> {
        if codec_in != VLC_CODEC_SCTE_27 {
            return Err(VlcError::Unsupported(format!(
                "unsupported codec {codec_in} for SCTE-27 decoder"
            )));
        }
        Ok(Self {
            segment_id: -1,
            segment_buffer: Vec::new(),
            segment_date: VLC_TICK_INVALID,
            codec_in,
            codec_out: VLC_CODEC_YUVP,
        })
    }

    /// Resets any pending segmented subtitle state (`Close` / reassembly reset).
    pub fn close(&mut self) {
        self.segment_id = -1;
        self.segment_buffer.clear();
        self.segment_date = VLC_TICK_INVALID;
    }

    /// Decodes a single SCTE-27 section block (`Decode`).
    ///
    /// Passing `None` represents a drain call and returns an empty list.
    pub fn decode(&mut self, block: Option<&VlcFrame>) -> VlcResult<Vec<Scte27Subpicture>> {
        let Some(frame) = block else {
            return Ok(Vec::new());
        };

        if (frame.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            return Ok(Vec::new());
        }

        let mut subs = Vec::new();
        let buf = frame.data.as_slice();
        let frame_date = if frame.pts != VLC_TICK_INVALID {
            frame.pts
        } else {
            frame.dts
        };

        if buf.len() > 3 {
            let table_id = buf[0];
            if table_id == SCTE27_TABLE_ID {
                let section_length = ((usize::from(buf[1] & 0x0f)) << 8) | usize::from(buf[2]);
                if section_length > 1 + 4 && buf.len() >= 3 + section_length {
                    let protocol_version = buf[3] & 0x3f;
                    if protocol_version == 0 {
                        let segmentation_overlay = (buf[3] & 0x40) != 0;
                        let mut decoded = None;

                        if segmentation_overlay {
                            if section_length >= 1 + 5 + 4 {
                                let id = i32::from(u16::from_be_bytes([buf[4], buf[5]]));
                                let last = (usize::from(buf[6]) << 4) | (usize::from(buf[7]) >> 4);
                                let index =
                                    ((usize::from(buf[7] & 0x0f)) << 8) | usize::from(buf[8]);

                                if index <= last {
                                    let valid_segment = if index == 0 {
                                        self.segment_id = id;
                                        self.segment_buffer.clear();
                                        self.segment_date = frame_date;
                                        true
                                    } else if self.segment_id != id
                                        || self.segment_buffer.is_empty()
                                    {
                                        self.segment_id = -1;
                                        false
                                    } else {
                                        true
                                    };

                                    if valid_segment {
                                        let seg_len = section_length - 1 - 5 - 4;
                                        self.segment_buffer.extend_from_slice(&buf[9..9 + seg_len]);
                                        if index == last {
                                            if let Ok(Some(sub)) = decode_subtitle_message(
                                                &self.segment_buffer,
                                                self.segment_date,
                                            ) {
                                                decoded = Some(sub);
                                            }
                                            self.segment_buffer.clear();
                                        }
                                    }
                                }
                            }
                        } else {
                            let msg_len = section_length - 1 - 4;
                            if let Ok(Some(sub)) =
                                decode_subtitle_message(&buf[4..4 + msg_len], frame_date)
                            {
                                decoded = Some(sub);
                            }
                        }

                        if let Some(sub) = decoded {
                            subs.push(sub);
                        }
                    }
                }
            }
        }

        Ok(subs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct BitWriter {
        bytes: Vec<u8>,
        bit_pos: usize,
    }

    impl BitWriter {
        fn new() -> Self {
            Self {
                bytes: Vec::new(),
                bit_pos: 0,
            }
        }

        fn write_bits(&mut self, value: u32, count: usize) {
            for i in (0..count).rev() {
                let byte_idx = self.bit_pos / 8;
                if byte_idx >= self.bytes.len() {
                    self.bytes.push(0);
                }
                let bit = ((value >> i) & 1) as u8;
                let shift = 7 - (self.bit_pos % 8);
                self.bytes[byte_idx] |= bit << shift;
                self.bit_pos += 1;
            }
        }

        fn write_color(&mut self, y5: u8, opaque: bool, v5: u8, u5: u8) {
            self.write_bits(u32::from(y5 & 0x1f), 5);
            self.write_bits(u32::from(opaque), 1);
            self.write_bits(u32::from(v5 & 0x1f), 5);
            self.write_bits(u32::from(u5 & 0x1f), 5);
        }
    }

    fn build_sample_simple_bitmap() -> Vec<u8> {
        let mut bw = BitWriter::new();
        // 5 reserved bits + is_framed(0) + outline_style(0)
        bw.write_bits(0, 5);
        bw.write_bits(0, 1);
        bw.write_bits(0, 2);
        // character_color: y=31(248), opaque=true(255), v=16(128), u=16(128)
        bw.write_color(31, true, 16, 16);
        // box: top_h=10, top_v=20, bottom_h=14, bottom_v=22 -> 4x2 bitmap
        bw.write_bits(10, 12);
        bw.write_bits(20, 12);
        bw.write_bits(14, 12);
        bw.write_bits(22, 12);
        // bitmap_compressed_length (16 bits, ignored by decoder)
        bw.write_bits(0, 16);
        // Row 0: on=2, off=2 via '1' + 3-bit on(2) + 5-bit off(2)
        bw.write_bits(1, 1);
        bw.write_bits(2, 3);
        bw.write_bits(2, 5);
        // Row 1: '01' + 6-bit off(1), then '001' + 4-bit on(3)
        bw.write_bits(0b01, 2);
        bw.write_bits(1, 6);
        bw.write_bits(0b001, 3);
        bw.write_bits(3, 4);
        bw.bytes
    }

    fn build_subtitle_message(display_standard: u8, duration_frames: u16, bitmap: &[u8]) -> Vec<u8> {
        let mut msg = vec![0u8; 12 + bitmap.len()];
        msg[3] = 0x80 | (display_standard & 0x1f); // pre_clear_display=1
        msg[8] = (1 << 4) | (((duration_frames >> 8) as u8) & 0x07); // subtitle_type=1
        msg[9] = (duration_frames & 0xff) as u8;
        let len_be = (bitmap.len() as u16).to_be_bytes();
        msg[10] = len_be[0];
        msg[11] = len_be[1];
        msg[12..].copy_from_slice(bitmap);
        msg
    }

    #[test]
    fn test_open_and_color_decoding() {
        assert!(Scte27Decoder::open(VLC_CODEC_YUVP).is_err());
        let dec = Scte27Decoder::open(VLC_CODEC_SCTE_27).expect("SCTE-27 open should succeed");
        assert_eq!(dec.codec_out, VLC_CODEC_YUVP);
        assert_eq!(dec.segment_id, -1);

        let raw = [0b10101_1_01u8, 0b111_00010u8];
        let mut bs = BitReader::new(&raw);
        let c = bs_read_color(&mut bs);
        assert_eq!(c.y, 0b10101 << 3);
        assert_eq!(c.alpha, 0xff);
        assert_eq!(c.v, 0b01111 << 3);
        assert_eq!(c.u, 0b00010 << 3);
    }

    #[test]
    fn test_decode_simple_bitmap_and_message() {
        let bmp = build_sample_simple_bitmap();
        let msg = build_subtitle_message(3, 30, &bmp);
        let start = vlc_tick_from_sec(2);
        let sub = decode_subtitle_message(&msg, start)
            .expect("valid message")
            .expect("subtitle_type 1 produces subpicture");

        assert_eq!(sub.original_picture_width, 1920);
        assert_eq!(sub.original_picture_height, 1080);
        assert!(sub.ephemer);
        assert_eq!(sub.start, start);
        assert_eq!(sub.stop, start + 30 * 16_683);

        let region = &sub.regions[0];
        assert_eq!((region.x, region.y, region.width, region.height), (10, 20, 4, 2));
        assert_eq!(
            region.pixels,
            vec![
                1, 1, 0, 0, // row 0: 2 on, 2 off
                0, 1, 1, 1, // row 1: 1 off, 3 on
            ]
        );
    }

    #[test]
    fn test_segmented_scte27_section_reassembly() {
        let bmp = build_sample_simple_bitmap();
        let msg = build_subtitle_message(1, 10, &bmp);
        let split = msg.len() / 2;
        let parts = [&msg[..split], &msg[split..]];

        let mut dec = Scte27Decoder::open(VLC_CODEC_SCTE_27).unwrap();
        let pts = vlc_tick_from_ms(1500);

        for (idx, chunk) in parts.iter().enumerate() {
            let section_len = 1 + 5 + chunk.len() + 4;
            let mut section = Vec::with_capacity(3 + section_len);
            section.push(SCTE27_TABLE_ID);
            section.push(0x80 | ((section_len >> 8) as u8 & 0x0f));
            section.push((section_len & 0xff) as u8);
            section.push(0x40); // segmentation_overlay=1, protocol_version=0
            section.extend_from_slice(&0x1234u16.to_be_bytes());
            let last = 1usize;
            section.push((last >> 4) as u8);
            section.push((((last & 0x0f) << 4) | ((idx >> 8) & 0x0f)) as u8);
            section.push((idx & 0xff) as u8);
            section.extend_from_slice(chunk);
            section.extend_from_slice(&[0u8; 4]); // CRC32

            let mut frame = VlcFrame::new(section);
            frame.pts = pts;
            let out = dec.decode(Some(&frame)).unwrap();
            if idx == 0 {
                assert!(out.is_empty());
            } else {
                assert_eq!(out.len(), 1);
                assert_eq!(out[0].original_picture_width, 720);
                assert_eq!(out[0].original_picture_height, 576);
                assert_eq!(out[0].start, pts);
                assert_eq!(out[0].stop, pts + 10 * vlc_tick_from_ms(40));
            }
        }
    }

    #[test]
    fn test_corrupted_and_drain_handling() {
        let mut dec = Scte27Decoder::open(VLC_CODEC_SCTE_27).unwrap();
        assert!(dec.decode(None).unwrap().is_empty());

        let mut corrupted = VlcFrame::new(vec![SCTE27_TABLE_ID, 0, 10, 0]);
        corrupted.flags = BLOCK_FLAG_CORRUPTED;
        assert!(dec.decode(Some(&corrupted)).unwrap().is_empty());

        // Truncated subtitle_message must return an error.
        assert!(decode_subtitle_message(&[0u8; 5], VLC_TICK_0).is_err());
    }
}
