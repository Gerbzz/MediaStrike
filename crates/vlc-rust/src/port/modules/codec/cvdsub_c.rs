//! Pure-Rust port of `videolan/vlc` `modules/codec/cvdsub.c` (CVD Subtitle decoder and packetizer).
//!
//! Upstream provenance:
//! - Source: `modules/codec/cvdsub.c` (~653 LOC) in `videolan/vlc`
//! - Copyright © 2003, 2004 VLC authors and VideoLAN
//! - Authors: Rocky Bernstein, Gildas Bazin, Julio Sanchez Fernandez, Laurent Aimar
//! - Licensed under LGPL-2.1-or-later / GPL-2.0-or-later.

#![allow(dead_code)]

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Upstream VLC constants mirrored for standalone compilation
// ---------------------------------------------------------------------------

/// `VLC_CODEC_CVD` (`'c','v','d',' '`)
pub const VLC_CODEC_CVD: VlcFourcc = VlcFourcc::from_bytes(*b"cvd ");
/// `VLC_CODEC_YUVP` (`'Y','U','V','P'`)
pub const VLC_CODEC_YUVP: VlcFourcc = VlcFourcc::from_bytes(*b"YUVP");

/// `BLOCK_FLAG_CORRUPTED` (`VLC_FRAME_FLAG_CORRUPTED` in `vlc_frame.h`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Leading SPU stream header length stripped before CVD payload reassembly.
pub const SPU_HEADER_LEN: usize = 1;

/// Subtitle block gathering state constants (`SUBTITLE_BLOCK_*`).
pub const SUBTITLE_BLOCK_EMPTY: i32 = 0;
pub const SUBTITLE_BLOCK_PARTIAL: i32 = 1;
pub const SUBTITLE_BLOCK_COMPLETE: i32 = 2;

/// Module descriptor metadata constants.
pub const CVDSUB_DECODER_DESCRIPTION: &str = "CVD subtitle decoder";
pub const CVDSUB_PACKETIZER_DESCRIPTION: &str = "Chaoji VCD subtitle packetizer";
pub const CVDSUB_CAPABILITY_DECODER: &str = "spu decoder";
pub const CVDSUB_CAPABILITY_PACKETIZER: &str = "spu packetizer";
pub const CVDSUB_PRIORITY: i32 = 50;

/// Converts a 90 kHz MPEG timestamp delta into microseconds (`FROM_SCALE_NZ` in `timestamps.h`).
#[inline]
pub const fn from_scale_nz(ticks_90khz: i64) -> VlcTick {
    ((ticks_90khz as i128) * 100 / 9) as VlcTick
}

/// Extracts 10-bit `(x, y)` coordinates from a 4-byte CVD metadata command (`ExtractXY`).
#[inline]
pub const fn extract_xy(p: &[u8; 4]) -> (u16, u16) {
    let x = (((p[1] & 0x0f) as u16) << 6) + ((p[2] >> 2) as u16);
    let y = (((p[2] & 0x03) as u16) << 8) + (p[3] as u16);
    (x, y)
}

// ---------------------------------------------------------------------------
// Data-gathering state & bitstream helper (`vlc_bits.h`)
// ---------------------------------------------------------------------------

/// Data-gathering state for reassembling multi-packet CVD subtitles.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum SubtitleBlockState {
    #[default]
    Empty = SUBTITLE_BLOCK_EMPTY,
    Partial = SUBTITLE_BLOCK_PARTIAL,
    Complete = SUBTITLE_BLOCK_COMPLETE,
}

/// MSB-first bitstream reader mirroring VLC's `bs_t` (`vlc_bits.h`).
#[derive(Debug, Clone)]
pub struct BitReader<'a> {
    data: &'a [u8],
    byte_idx: usize,
    current_byte: u8,
    bits_left: u8,
    error: bool,
}

impl<'a> BitReader<'a> {
    /// Initializes a reader over `data` (`bs_init`).
    pub const fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_idx: 0,
            current_byte: 0,
            bits_left: 0,
            error: false,
        }
    }

    #[inline]
    fn refill(&mut self) -> bool {
        if self.bits_left == 0 {
            if self.byte_idx >= self.data.len() {
                return false;
            }
            self.current_byte = self.data[self.byte_idx];
            self.byte_idx += 1;
            self.bits_left = 8;
        }
        self.bits_left > 0
    }

    /// Reads up to 32 bits MSB-first (`bs_read`).
    pub fn read(&mut self, mut count: u8) -> u32 {
        let mut drop_bits = 0u8;
        let mut result = 0u32;

        if count > 32 {
            drop_bits = count - 32;
            count = 32;
        }

        while count > 0 {
            if !self.refill() {
                self.error = true;
                break;
            }

            if self.bits_left > count {
                let mask = (1u32 << count) - 1;
                let shr = self.bits_left - count;
                result |= ((self.current_byte as u32) >> shr) & mask;
                self.bits_left -= count;
                break;
            } else {
                let mask = (1u32 << self.bits_left) - 1;
                let shr = count - self.bits_left;
                if shr >= 32 {
                    result = 0;
                } else {
                    result |= ((self.current_byte as u32) & mask) << shr;
                }
                count -= self.bits_left;
                self.bits_left = 0;
            }
        }

        if drop_bits > 0 {
            self.skip(drop_bits as usize);
        }

        result
    }

    /// Reads a single bit (`bs_read1`).
    pub fn read1(&mut self) -> u32 {
        if !self.refill() {
            self.error = true;
            return 0;
        }
        self.bits_left -= 1;
        ((self.current_byte >> self.bits_left) & 0x01) as u32
    }

    /// Skips `count` bits (`bs_skip`).
    pub fn skip(&mut self, mut count: usize) {
        if count == 0 {
            return;
        }
        if !self.refill() {
            self.error = true;
            return;
        }
        if count > self.bits_left as usize {
            count -= self.bits_left as usize;
            self.bits_left = 0;
            let bytes = count / 8;
            if bytes > 0 {
                if self.byte_idx + bytes > self.data.len() {
                    self.byte_idx = self.data.len();
                    self.error = true;
                    return;
                }
                self.byte_idx += bytes;
            }
            let rem = (count % 8) as u8;
            if rem > 0 {
                if self.refill() {
                    self.bits_left = 8 - rem;
                } else {
                    self.error = true;
                }
            }
        } else {
            self.bits_left -= count as u8;
        }
    }

    /// Discards any remaining bits in the current byte (`bs_align`).
    #[inline]
    pub fn align(&mut self) {
        if self.bits_left % 8 != 0 {
            self.bits_left = 0;
        }
    }

    /// Returns whether the reader is byte-aligned (`bs_aligned`).
    #[inline]
    pub const fn is_aligned(&self) -> bool {
        self.bits_left % 8 == 0
    }

    /// Returns whether a read/skip encountered EOF (`bs_error`).
    #[inline]
    pub const fn is_error(&self) -> bool {
        self.error
    }

    /// Current bit offset from the start of the buffer (`bs_pos`).
    #[inline]
    pub const fn pos(&self) -> usize {
        self.byte_idx * 8 - (self.bits_left as usize)
    }
}

// ---------------------------------------------------------------------------
// Subpicture output structures
// ---------------------------------------------------------------------------

/// Rendered `VLC_CODEC_YUVP` subpicture region produced by [`CvdSubDecoder`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CvdSubpictureRegion {
    pub chroma: VlcFourcc,
    pub sar: VlcRational,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub pitch: usize,
    pub palette_entries: usize,
    /// 4-entry `[Y, Cb/U, Cr/V, Alpha]` palette.
    pub palette: [[u8; 4]; 4],
    pub pixels: Vec<u8>,
    pub absolute: bool,
    pub in_window: bool,
}

impl CvdSubpictureRegion {
    /// Allocates a zero-initialized `VLC_CODEC_YUVP` region matching `subpicture_region_New`.
    pub fn new_yuvp(width: u16, height: u16, palette: [[u8; 4]; 4]) -> Self {
        let w = width as usize;
        let h = height as usize;
        Self {
            chroma: VLC_CODEC_YUVP,
            sar: VlcRational::new(1, 1),
            x: 0,
            y: 0,
            width: width as u32,
            height: height as u32,
            pitch: w,
            palette_entries: 4,
            palette,
            pixels: vec![0u8; w.saturating_mul(h)],
            absolute: true,
            in_window: false,
        }
    }
}

/// Decoded CVD subpicture output mirroring VLC's `subpicture_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CvdSubpicture {
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
    pub regions: Vec<CvdSubpictureRegion>,
}

// ---------------------------------------------------------------------------
// CVD Subtitle Decoder & Packetizer (`decoder_sys_t`)
// ---------------------------------------------------------------------------

/// Pure-Rust port of VLC's `cvdsub.c` decoder and packetizer (`decoder_sys_t`).
#[derive(Debug, Clone)]
pub struct CvdSubDecoder {
    i_state: SubtitleBlockState,
    is_packetizer: bool,
    fmt_in_codec: VlcFourcc,
    fmt_out_codec: VlcFourcc,

    p_spu: Option<VlcFrame>,
    i_spu_size: usize,

    i_image_offset: u16,
    first_field_offset: usize,
    second_field_offset: usize,
    metadata_offset: usize,
    metadata_length: usize,

    i_duration: VlcTick,
    i_x_start: u16,
    i_y_start: u16,
    i_width: u16,
    i_height: u16,

    p_palette: [[u8; 4]; 4],
    p_palette_highlight: [[u8; 4]; 4],
}

impl CvdSubDecoder {
    /// Opens the CVD subtitle decoder (`DecoderOpen`).
    pub fn decoder_open(fmt_in_codec: VlcFourcc) -> VlcResult<Self> {
        Self::open_common(fmt_in_codec, false)
    }

    /// Opens the Chaoji VCD subtitle packetizer (`PacketizerOpen`).
    pub fn packetizer_open(fmt_in_codec: VlcFourcc) -> VlcResult<Self> {
        Self::open_common(fmt_in_codec, true)
    }

    /// Common initialization for decoder and packetizer (`OpenCommon`).
    pub fn open_common(fmt_in_codec: VlcFourcc, b_packetizer: bool) -> VlcResult<Self> {
        if fmt_in_codec != VLC_CODEC_CVD {
            return Err(VlcError::Unsupported(format!(
                "expected CVD codec ({VLC_CODEC_CVD}), got {fmt_in_codec}"
            )));
        }

        let fmt_out_codec = if b_packetizer {
            VLC_CODEC_CVD
        } else {
            VLC_CODEC_YUVP
        };

        Ok(Self {
            i_state: SubtitleBlockState::Empty,
            is_packetizer: b_packetizer,
            fmt_in_codec,
            fmt_out_codec,
            p_spu: None,
            i_spu_size: 0,
            i_image_offset: 0,
            first_field_offset: 0,
            second_field_offset: 0,
            metadata_offset: 0,
            metadata_length: 0,
            i_duration: 0,
            i_x_start: 0,
            i_y_start: 0,
            i_width: 0,
            i_height: 0,
            p_palette: [[0u8; 4]; 4],
            p_palette_highlight: [[0u8; 4]; 4],
        })
    }

    /// Releases queued packet state and consumes the decoder (`DecoderClose`).
    pub fn close(mut self) {
        self.p_spu = None;
    }

    /// Decodes an incoming CVD block (`Decode`).
    ///
    /// Returns `Ok(None)` on drain (`None`), corrupted blocks, or incomplete packets.
    pub fn decode(&mut self, block: Option<VlcFrame>) -> VlcResult<Option<CvdSubpicture>> {
        let Some(p_block) = block else {
            return Ok(None);
        };

        if (p_block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            return Ok(None);
        }

        let Some(p_data) = self.reassemble(p_block) else {
            return Ok(None);
        };

        Ok(self.decode_packet(&p_data))
    }

    /// Packetizes an incoming CVD block (`Packetize`).
    ///
    /// When a full subtitle packet has been gathered, sets `dts = pts` and `length = 0`.
    pub fn packetize(&mut self, block: Option<VlcFrame>) -> Option<VlcFrame> {
        let p_block = block?;
        let mut p_spu = self.reassemble(p_block)?;
        p_spu.dts = p_spu.pts;
        p_spu.length = 0;
        Some(p_spu)
    }

    /// Reassembles fragmented subtitle packets into a complete CVD unit (`Reassemble`).
    pub fn reassemble(&mut self, mut p_block: VlcFrame) -> Option<VlcFrame> {
        if p_block.data.len() < SPU_HEADER_LEN {
            return None;
        }

        // First packet in a subtitle has a valid PTS; subsequent packets for the same image do not.
        if self.i_state == SubtitleBlockState::Empty && p_block.pts == VLC_TICK_INVALID {
            return None;
        }

        p_block.data.drain(..SPU_HEADER_LEN);

        if self.i_state == SubtitleBlockState::Empty && self.parse_header(&p_block.data).is_err() {
            return None;
        }

        match &mut self.p_spu {
            None => {
                self.p_spu = Some(p_block);
            }
            Some(existing) => {
                existing.data.extend_from_slice(&p_block.data);
            }
        }

        let buffered_len = self.p_spu.as_ref()?.data.len();
        if buffered_len >= self.i_spu_size {
            let p_spu = self.p_spu.take()?;
            self.parse_meta_info(&p_spu.data);
            self.i_state = SubtitleBlockState::Empty;
            Some(p_spu)
        } else {
            self.i_state = SubtitleBlockState::Partial;
            None
        }
    }

    /// Parses the 4-byte big-endian CVD packet header (`ParseHeader`).
    pub fn parse_header(&mut self, data: &[u8]) -> VlcResult<()> {
        if data.len() < 4 {
            return Err(VlcError::InvalidArg(
                "CVD header requires at least 4 bytes".to_string(),
            ));
        }

        self.i_spu_size = ((data[0] as usize) << 8) + (data[1] as usize) + 4;
        self.metadata_offset = ((data[2] as usize) << 8) + (data[3] as usize);
        if self.i_spu_size > self.metadata_offset {
            self.metadata_length = self.i_spu_size - self.metadata_offset;
        } else {
            self.metadata_length = 0;
        }
        self.i_image_offset = 4;

        Ok(())
    }

    /// Parses trailing 4-byte CVD metadata commands (`ParseMetaInfo`).
    pub fn parse_meta_info(&mut self, spu_data: &[u8]) {
        let start = self.metadata_offset.min(spu_data.len());
        let end = self
            .metadata_offset
            .saturating_add(self.metadata_length)
            .min(spu_data.len());
        let meta = &spu_data[start..end];

        for chunk in meta.chunks_exact(4) {
            let p: [u8; 4] = [chunk[0], chunk[1], chunk[2], chunk[3]];
            match p[0] {
                0x04 => {
                    // Subtitle duration in 1/90000ths of a second.
                    let ticks = ((p[1] as i64) << 16) + ((p[2] as i64) << 8) + (p[3] as i64);
                    self.i_duration = from_scale_nz(ticks);
                }
                0x0c => {
                    // Unknown command (ignored).
                }
                0x17 => {
                    // Upper-left (x, y) position.
                    let (x, y) = extract_xy(&p);
                    self.i_x_start = x;
                    self.i_y_start = y;
                }
                0x1f => {
                    // Bottom-right (x, y) position.
                    let (lastx, lasty) = extract_xy(&p);
                    if lastx >= self.i_x_start {
                        self.i_width = lastx - self.i_x_start + 1;
                    } else {
                        self.i_width = 0;
                    }
                    if lasty >= self.i_y_start {
                        self.i_height = lasty - self.i_y_start + 1;
                    } else {
                        self.i_height = 0;
                    }
                }
                0x24..=0x27 => {
                    // Primary palette Y, Cb/U, Cr/V.
                    let v = (p[0] - 0x24) as usize;
                    self.p_palette[v][0] = p[1];
                    self.p_palette[v][1] = p[2];
                    self.p_palette[v][2] = p[3];
                }
                0x2c..=0x2f => {
                    // Highlight palette Y, Cb/U, Cr/V.
                    let v = (p[0] - 0x2c) as usize;
                    self.p_palette_highlight[v][0] = p[1];
                    self.p_palette_highlight[v][1] = p[2];
                    self.p_palette_highlight[v][2] = p[3];
                }
                0x37 => {
                    // Transparency for primary palette entries 0..3.
                    self.p_palette[0][3] = (p[3] & 0x0f) << 4;
                    self.p_palette[1][3] = (p[3] >> 4) << 4;
                    self.p_palette[2][3] = (p[2] & 0x0f) << 4;
                    self.p_palette[3][3] = (p[2] >> 4) << 4;
                }
                0x3f => {
                    // Transparency for highlight palette entries 0..3.
                    self.p_palette_highlight[0][3] = (p[2] & 0x0f) << 4;
                    self.p_palette_highlight[1][3] = (p[2] >> 4) << 4;
                    self.p_palette_highlight[2][3] = (p[1] & 0x0f) << 4;
                    self.p_palette_highlight[3][3] = (p[1] >> 4) << 4;
                }
                0x47 => {
                    // Offset to start of even rows of interlaced image.
                    let raw = ((p[2] as usize) << 8) + (p[3] as usize);
                    if raw < self.i_image_offset as usize {
                        self.first_field_offset = raw.wrapping_sub(self.i_image_offset as usize);
                    } else {
                        self.first_field_offset = 0;
                    }
                }
                0x4f => {
                    // Offset to start of odd rows of interlaced image.
                    let raw = ((p[2] as usize) << 8) + (p[3] as usize);
                    if raw < self.i_image_offset as usize {
                        self.second_field_offset = raw.wrapping_sub(self.i_image_offset as usize);
                    } else {
                        self.second_field_offset = 0;
                    }
                }
                _ => {}
            }
        }
    }

    /// Parses and decodes a complete SPU packet into a [`CvdSubpicture`] (`DecodePacket`).
    pub fn decode_packet(&self, p_data: &VlcFrame) -> Option<CvdSubpicture> {
        let mut region = CvdSubpictureRegion::new_yuvp(self.i_width, self.i_height, self.p_palette);
        region.absolute = true;
        region.in_window = false;
        region.x = (self.i_x_start as i32) * 3 / 4;
        region.y = self.i_y_start as i32;

        if self.render_image(&p_data.data, &mut region).is_err() {
            return None;
        }

        Some(CvdSubpicture {
            start: p_data.pts,
            stop: p_data.pts.saturating_add(self.i_duration),
            ephemer: true,
            regions: vec![region],
        })
    }

    /// Decodes the interlaced 4-bit RLE subtitle image into `dst_pic` (`RenderImage`).
    pub fn render_image(&self, data: &[u8], dst_pic: &mut CvdSubpictureRegion) -> VlcResult<()> {
        let img_off = self.i_image_offset as usize;
        if data.len() <= img_off {
            return Err(VlcError::Generic(
                "CVD packet too short for image payload".to_string(),
            ));
        }

        let width = self.i_width as usize;
        let height = self.i_height as usize;
        let pitch = dst_pic.pitch;
        let mut bs = BitReader::new(&data[img_off..]);

        for i_field in 0..2usize {
            let mut i_row = i_field;
            while i_row < height {
                let row_base = i_row * pitch;
                let mut i_column = 0usize;
                while i_column < width {
                    let i_val = bs.read(4) as u8;
                    let (i_color, i_count, next_col) = if i_val == 0 {
                        // Fill the rest of the line with the color in the next nibble.
                        let color = bs.read(4) as u8;
                        let count = width - i_column;
                        (color, count, width)
                    } else {
                        // Normal case: 2-bit repeat count + 2-bit color index.
                        let count = ((i_val >> 2) as usize).min(width - i_column);
                        let color = i_val & 0x03;
                        (color, count, i_column + count)
                    };

                    let start = row_base + i_column;
                    let end = start + i_count;
                    if end <= dst_pic.pixels.len() {
                        dst_pic.pixels[start..end].fill(i_color);
                    }
                    i_column = next_col;
                }

                bs.align();
                i_row += 2;
            }
        }

        Ok(())
    }

    // -----------------------------------------------------------------------
    // Read-only state inspection accessors
    // -----------------------------------------------------------------------

    pub const fn state(&self) -> SubtitleBlockState {
        self.i_state
    }

    pub const fn is_packetizer(&self) -> bool {
        self.is_packetizer
    }

    pub const fn fmt_in_codec(&self) -> VlcFourcc {
        self.fmt_in_codec
    }

    pub const fn fmt_out_codec(&self) -> VlcFourcc {
        self.fmt_out_codec
    }

    pub const fn spu_size(&self) -> usize {
        self.i_spu_size
    }

    pub const fn image_offset(&self) -> u16 {
        self.i_image_offset
    }

    pub const fn first_field_offset(&self) -> usize {
        self.first_field_offset
    }

    pub const fn second_field_offset(&self) -> usize {
        self.second_field_offset
    }

    pub const fn metadata_offset(&self) -> usize {
        self.metadata_offset
    }

    pub const fn metadata_length(&self) -> usize {
        self.metadata_length
    }

    pub const fn duration(&self) -> VlcTick {
        self.i_duration
    }

    pub const fn x_start(&self) -> u16 {
        self.i_x_start
    }

    pub const fn y_start(&self) -> u16 {
        self.i_y_start
    }

    pub const fn width(&self) -> u16 {
        self.i_width
    }

    pub const fn height(&self) -> u16 {
        self.i_height
    }

    pub const fn palette(&self) -> &[[u8; 4]; 4] {
        &self.p_palette
    }

    pub const fn palette_highlight(&self) -> &[[u8; 4]; 4] {
        &self.p_palette_highlight
    }
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_xy(tag: u8, x: u16, y: u16) -> [u8; 4] {
        [
            tag,
            ((x >> 6) & 0x0f) as u8,
            (((x & 0x3f) << 2) as u8) | (((y >> 8) & 0x03) as u8),
            (y & 0xff) as u8,
        ]
    }

    fn build_sample_cvd_payload() -> Vec<u8> {
        // Image: 4x4 interlaced (2 even rows, 2 odd rows)
        // Even rows (field 0):
        //   row 0: 3x color 1 (0b11_01 = 0xD), 1x color 2 (0b01_10 = 0x6) -> 0xD6
        //   row 2: fill line with color 3 (0x0, 0x3) -> 0x03
        // Odd rows (field 1):
        //   row 1: 2x color 0 (0b10_00 = 0x8), 2x color 2 (0b10_10 = 0xA) -> 0x8A
        //   row 3: 1x color 1 (0x5), fill rest with color 0 (0x0, 0x0) -> 0x50, 0x00 (byte-aligned after 3 nibbles)
        let image = vec![0xD6, 0x03, 0x8A, 0x50, 0x00];
        let metadata_offset = 4 + image.len();

        let mut meta = Vec::new();
        // Duration: 90_000 ticks => 1_000_000 us (1000 ms)
        meta.extend_from_slice(&[0x04, 0x01, 0x5f, 0x90]);
        // Start (80, 120) -> End (83, 123) => 4x4
        meta.extend_from_slice(&encode_xy(0x17, 80, 120));
        meta.extend_from_slice(&encode_xy(0x1f, 83, 123));
        // Primary palette entries 0..3
        meta.extend_from_slice(&[0x24, 0x10, 0x80, 0x80]);
        meta.extend_from_slice(&[0x25, 0xeb, 0x80, 0x80]);
        meta.extend_from_slice(&[0x26, 0x51, 0x5a, 0xf0]);
        meta.extend_from_slice(&[0x27, 0x90, 0x36, 0x22]);
        // Primary alpha: entry0=0xF0, entry1=0xA0, entry2=0x50, entry3=0x00
        meta.extend_from_slice(&[0x37, 0x00, 0x05, 0xaf]);
        // Highlight palette entry 1 and alpha: entry0=0x10, entry1=0x30, entry2=0x30, entry3=0x40
        meta.extend_from_slice(&[0x2d, 0xaa, 0xbb, 0xcc]);
        meta.extend_from_slice(&[0x3f, 0x43, 0x31, 0x00]);

        let spu_len_field = metadata_offset + meta.len() - 4;
        let mut payload = Vec::with_capacity(4 + image.len() + meta.len());
        payload.push((spu_len_field >> 8) as u8);
        payload.push((spu_len_field & 0xff) as u8);
        payload.push((metadata_offset >> 8) as u8);
        payload.push((metadata_offset & 0xff) as u8);
        payload.extend_from_slice(&image);
        payload.extend_from_slice(&meta);
        payload
    }

    #[test]
    fn test_open_common_codec_validation() {
        let dec = CvdSubDecoder::decoder_open(VLC_CODEC_CVD).expect("CVD decoder should open");
        assert!(!dec.is_packetizer());
        assert_eq!(dec.fmt_out_codec(), VLC_CODEC_YUVP);
        assert_eq!(dec.state(), SubtitleBlockState::Empty);

        let pkt =
            CvdSubDecoder::packetizer_open(VLC_CODEC_CVD).expect("CVD packetizer should open");
        assert!(pkt.is_packetizer());
        assert_eq!(pkt.fmt_out_codec(), VLC_CODEC_CVD);

        let wrong = CvdSubDecoder::decoder_open(VLC_CODEC_YUVP);
        assert!(matches!(wrong, Err(VlcError::Unsupported(_))));
    }

    #[test]
    fn test_reassemble_and_packetize_multi_packet() {
        let payload = build_sample_cvd_payload();
        let split = 7;

        let mut f1_data = vec![0x00]; // 1-byte SPU header
        f1_data.extend_from_slice(&payload[..split]);
        let mut f1 = VlcFrame::new(f1_data);
        f1.pts = 1_500_000;
        f1.length = 1234;

        let mut f2_data = vec![0x00];
        f2_data.extend_from_slice(&payload[split..]);
        let mut f2 = VlcFrame::new(f2_data);
        f2.pts = VLC_TICK_INVALID;

        let mut pkt = CvdSubDecoder::packetizer_open(VLC_CODEC_CVD).unwrap();
        assert!(pkt.packetize(Some(f1)).is_none());
        assert_eq!(pkt.state(), SubtitleBlockState::Partial);

        let out = pkt
            .packetize(Some(f2))
            .expect("second packet should complete packetization");
        assert_eq!(pkt.state(), SubtitleBlockState::Empty);
        assert_eq!(out.pts, 1_500_000);
        assert_eq!(out.dts, 1_500_000);
        assert_eq!(out.length, 0);
        assert_eq!(out.data, payload);

        assert_eq!(pkt.duration(), from_scale_nz(90_000));
        assert_eq!(ms_from_vlc_tick(pkt.duration()), 1000);
        assert_eq!((pkt.x_start(), pkt.y_start()), (80, 120));
        assert_eq!((pkt.width(), pkt.height()), (4, 4));
        assert_eq!(pkt.palette()[0], [0x10, 0x80, 0x80, 0xf0]);
        assert_eq!(pkt.palette()[1], [0xeb, 0x80, 0x80, 0xa0]);
        assert_eq!(pkt.palette()[2], [0x51, 0x5a, 0xf0, 0x50]);
        assert_eq!(pkt.palette()[3], [0x90, 0x36, 0x22, 0x00]);
        assert_eq!(pkt.palette_highlight()[1], [0xaa, 0xbb, 0xcc, 0x30]);
    }

    #[test]
    fn test_decode_corrupted_and_missing_pts() {
        let mut dec = CvdSubDecoder::decoder_open(VLC_CODEC_CVD).unwrap();
        assert_eq!(dec.decode(None).unwrap(), None);

        let mut corrupted = VlcFrame::new(vec![0u8; 16]);
        corrupted.pts = 1000;
        corrupted.flags = BLOCK_FLAG_CORRUPTED;
        assert_eq!(dec.decode(Some(corrupted)).unwrap(), None);
        assert_eq!(dec.state(), SubtitleBlockState::Empty);

        // First packet without PTS must be discarded.
        let no_pts = VlcFrame::new(vec![0x00, 0x00, 0x08, 0x00, 0x08]);
        assert_eq!(dec.decode(Some(no_pts)).unwrap(), None);
        assert_eq!(dec.state(), SubtitleBlockState::Empty);
    }

    #[test]
    fn test_decode_interlaced_rle_and_fill_line() {
        let payload = build_sample_cvd_payload();
        let mut frame_data = vec![0x00];
        frame_data.extend_from_slice(&payload);
        let mut frame = VlcFrame::new(frame_data);
        frame.pts = 2_000_000;

        let mut dec = CvdSubDecoder::decoder_open(VLC_CODEC_CVD).unwrap();
        let spu = dec
            .decode(Some(frame))
            .unwrap()
            .expect("complete CVD packet should decode");

        assert_eq!(spu.start, 2_000_000);
        assert_eq!(spu.stop, 3_000_000);
        assert!(spu.ephemer);
        assert_eq!(spu.regions.len(), 1);

        let region = &spu.regions[0];
        assert_eq!(region.chroma, VLC_CODEC_YUVP);
        assert_eq!(region.sar, VlcRational::new(1, 1));
        assert_eq!(region.x, 80 * 3 / 4);
        assert_eq!(region.y, 120);
        assert_eq!((region.width, region.height), (4, 4));
        assert_eq!(
            region.pixels,
            vec![
                1, 1, 1, 2, // row 0 (even)
                0, 0, 2, 2, // row 1 (odd)
                3, 3, 3, 3, // row 2 (even fill)
                1, 0, 0, 0, // row 3 (odd + fill)
            ]
        );
    }

    #[test]
    fn test_parse_header_unusable_metadata_and_empty_dimensions() {
        let mut dec = CvdSubDecoder::decoder_open(VLC_CODEC_CVD).unwrap();
        assert!(dec.parse_header(&[0x00, 0x01, 0x00]).is_err());

        // spu_size = 4 + 4 = 8 <= metadata_offset (16) -> metadata_length = 0
        dec.parse_header(&[0x00, 0x04, 0x00, 0x10]).unwrap();
        assert_eq!(dec.spu_size(), 8);
        assert_eq!(dec.metadata_offset(), 16);
        assert_eq!(dec.metadata_length(), 0);

        // lastx < x_start and lasty < y_start -> 0x0 dimensions
        let mut spu = vec![0u8; 12];
        spu[0..4].copy_from_slice(&[0x00, 0x08, 0x00, 0x04]);
        spu[4..8].copy_from_slice(&encode_xy(0x17, 100, 50));
        spu[8..12].copy_from_slice(&encode_xy(0x1f, 90, 40));
        dec.parse_header(&spu[0..4]).unwrap();
        dec.parse_meta_info(&spu);
        assert_eq!((dec.width(), dec.height()), (0, 0));
    }
}
