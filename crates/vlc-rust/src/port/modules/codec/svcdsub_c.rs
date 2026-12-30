//! Pure-Rust port of `videolan/vlc` `modules/codec/svcdsub.c`.
//!
//! Overlay Graphics Text (Philips OGT / SVCD subtitle) decoder and packetizer.
//!
//! Upstream provenance:
//! - Source: `modules/codec/svcdsub.c` (VLC media player)
//! - Copyright (C) 2003, 2004 VLC authors and VideoLAN
//! - Authors: Rocky Bernstein, Gildas Bazin, Julio Sanchez Fernandez, Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Module metadata matching upstream `vlc_module_begin ()`.
pub const MODULE_DESCRIPTION: &str = "Philips OGT (SVCD subtitle) decoder";
pub const MODULE_SHORTNAME: &str = "SVCD subtitles";
pub const PACKETIZER_DESCRIPTION: &str = "Philips OGT (SVCD subtitle) packetizer";
pub const CAPABILITY_DECODER: &str = "spu decoder";
pub const CAPABILITY_PACKETIZER: &str = "spu packetizer";
pub const MODULE_PRIORITY: i32 = 50;

/// FourCC for Philips OGT (SVCD subtitles): `'o','g','t',' '`.
pub const VLC_CODEC_OGT: VlcFourcc = VlcFourcc::from_bytes(*b"ogt ");

/// FourCC for palettized YUV (`'Y','U','V','P'`).
pub const VLC_CODEC_YUVP: VlcFourcc = VlcFourcc::from_bytes(*b"YUVP");

/// Frame corruption flag (`VLC_FRAME_FLAG_CORRUPTED` / `BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Length in bytes of the per-fragment SPU reassembly header.
pub const SPU_HEADER_LEN: usize = 5;

/// Convert a 90 kHz MPEG timestamp/duration delta to microsecond `VlcTick` (`FROM_SCALE_NZ`).
pub const fn from_scale_nz(x: i64) -> VlcTick {
    x.saturating_mul(100) / 9
}

/// Data-gathering state for an SVCD subtitle unit (`packet_state_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum PacketState {
    #[default]
    Empty = 0,
    Partial = 1,
    Complete = 2,
}

/// Four-entry YUVA palette (`video_palette_t` for 2-bit SVCD subtitles).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoPalette {
    pub entries: [[u8; 4]; 4],
    pub count: usize,
}

impl Default for VideoPalette {
    fn default() -> Self {
        Self {
            entries: [[0; 4]; 4],
            count: 4,
        }
    }
}

/// Video format descriptor (`video_format_t`) for decoded subtitle regions.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar: VlcRational,
    pub palette: Option<VideoPalette>,
}

impl VideoFormat {
    /// Equivalent of `video_format_Init( &fmt, chroma )`.
    pub fn new(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::default(),
            palette: None,
        }
    }
}

/// Decoded single-plane palettized image (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub pixels: Vec<u8>,
    pub pitch: usize,
}

impl Picture {
    /// Allocates a palettized picture buffer for the given dimensions.
    pub fn new(format: VideoFormat) -> VlcResult<Self> {
        let width = format.width as usize;
        let height = format.height as usize;
        let size = width
            .checked_mul(height)
            .ok_or(VlcError::NoMem)?;
        Ok(Self {
            format,
            pixels: vec![0u8; size],
            pitch: width,
        })
    }
}

/// Positioned region inside a `Subpicture` (`subpicture_region_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SubpictureRegion {
    pub format: VideoFormat,
    pub picture: Picture,
    pub x: i32,
    pub y: i32,
    pub absolute: bool,
    pub in_window: bool,
}

/// Decoded SVCD subtitle frame (`subpicture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Subpicture {
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
    pub regions: Vec<SubpictureRegion>,
}

/// MSB-first bit reader mirroring VLC's `bs_t` (`vlc_bits.h`).
#[derive(Debug, Clone)]
pub struct BitReader<'a> {
    data: &'a [u8],
    byte_pos: usize,
    current_byte: u8,
    bits_left: u8,
    error: bool,
}

impl<'a> BitReader<'a> {
    /// Initializes a bit reader over `data` (`bs_init`).
    pub fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_pos: 0,
            current_byte: 0,
            bits_left: 0,
            error: false,
        }
    }

    /// Returns `true` if a read exceeded the available input bytes.
    pub fn has_error(&self) -> bool {
        self.error
    }

    fn refill(&mut self) -> bool {
        if self.bits_left == 0 {
            if self.byte_pos >= self.data.len() {
                return false;
            }
            self.current_byte = self.data[self.byte_pos];
            self.byte_pos += 1;
            self.bits_left = 8;
        }
        self.bits_left > 0
    }

    /// Reads up to 32 MSB-first bits (`bs_read`). Returns `0` for unavailable bits on EOF.
    pub fn read(&mut self, mut count: u8) -> u32 {
        let mut drop_bits = 0u8;
        if count > 32 {
            drop_bits = count - 32;
            count = 32;
        }

        let mut result = 0u32;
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
                if self.byte_pos.saturating_add(bytes) > self.data.len() {
                    self.byte_pos = self.data.len();
                    self.error = true;
                    return;
                }
                self.byte_pos += bytes;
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
    pub fn align(&mut self) {
        if self.bits_left % 8 != 0 {
            self.bits_left = 0;
        }
    }
}

/// Internal state of the SVCD subtitle decoder / packetizer (`decoder_sys_t`).
#[derive(Debug, Clone)]
pub struct SvcdSubDecoder {
    pub state: PacketState,
    pub spu_chain: Vec<VlcFrame>,

    pub image: u16,
    pub packet: u8,

    pub spu_size: usize,
    pub image_offset: u16,
    pub second_field_offset: usize,

    pub duration: VlcTick,

    pub x_start: u16,
    pub y_start: u16,
    pub width: u16,
    pub height: u16,

    /// Four palette entries in `Y, U(Cb), V(Cr), T(alpha)` order.
    pub palette: [[u8; 4]; 4],

    pub codec_in: VlcFourcc,
    pub codec_out: VlcFourcc,
    pub is_packetizer: bool,
    pub warnings: Vec<String>,
}

impl SvcdSubDecoder {
    /// Opens an SVCD subtitle decoder or packetizer (`OpenCommon`).
    pub fn open(codec_in: VlcFourcc, is_packetizer: bool) -> VlcResult<Self> {
        if codec_in != VLC_CODEC_OGT {
            return Err(VlcError::Generic(format!(
                "unsupported codec {codec_in}, expected {VLC_CODEC_OGT}"
            )));
        }

        Ok(Self {
            state: PacketState::Empty,
            spu_chain: Vec::new(),
            image: u16::MAX,
            packet: 0,
            spu_size: 0,
            image_offset: 0,
            second_field_offset: 0,
            duration: 0,
            x_start: 0,
            y_start: 0,
            width: 0,
            height: 0,
            palette: [[0; 4]; 4],
            codec_in,
            codec_out: VLC_CODEC_OGT,
            is_packetizer,
            warnings: Vec::new(),
        })
    }

    /// Opens the SVCD subtitle decoder (`DecoderOpen`).
    pub fn open_decoder(codec_in: VlcFourcc) -> VlcResult<Self> {
        Self::open(codec_in, false)
    }

    /// Opens the SVCD subtitle packetizer (`PacketizerOpen`).
    pub fn open_packetizer(codec_in: VlcFourcc) -> VlcResult<Self> {
        Self::open(codec_in, true)
    }

    /// Releases any partially buffered fragments (`DecoderClose` cleanup).
    pub fn close(&mut self) {
        self.spu_chain.clear();
        self.state = PacketState::Empty;
    }

    /// Decodes one incoming frame, returning `Some(Subpicture)` once a full
    /// subtitle unit has been reassembled and decoded (`Decode`).
    pub fn decode(&mut self, block: Option<VlcFrame>) -> VlcResult<Option<Subpicture>> {
        let Some(block) = block else {
            return Ok(None);
        };

        let Some(assembled) = self.reassemble(block) else {
            return Ok(None);
        };

        Ok(self.decode_packet(&assembled))
    }

    /// Packetizes one incoming frame, returning a complete gathered SPU block
    /// with `dts = pts` and `length = VLC_TICK_INVALID` (`Packetize`).
    pub fn packetize(&mut self, block: Option<VlcFrame>) -> Option<VlcFrame> {
        let block = block?;
        let mut spu = self.reassemble(block)?;
        spu.dts = spu.pts;
        spu.length = VLC_TICK_INVALID;
        Some(spu)
    }

    /// Reassembles fragmented SVCD subtitle packets into one complete unit (`Reassemble`).
    pub fn reassemble(&mut self, mut block: VlcFrame) -> Option<VlcFrame> {
        if block.flags & BLOCK_FLAG_CORRUPTED != 0 {
            return None;
        }

        if block.data.len() < SPU_HEADER_LEN {
            return None;
        }

        let (expected_image, expected_packet) = if self.state == PacketState::Empty {
            (self.image.wrapping_add(1), 0u8)
        } else {
            (self.image, self.packet.wrapping_add(1))
        };

        // Bytes 0..2 hold channel / dummy 0x70 header prefix stripped by upstream.
        let pkt_byte = block.data[2];
        let packet = if pkt_byte & 0x80 != 0 {
            self.state = PacketState::Complete;
            pkt_byte & 0x7F
        } else {
            self.state = PacketState::Partial;
            pkt_byte
        };

        self.image = u16::from_be_bytes([block.data[3], block.data[4]]);

        if self.image != expected_image {
            self.warnings.push(format!(
                "expected subtitle image {} but found {}",
                expected_image, self.image
            ));
        }

        if packet != expected_packet {
            self.warnings.push(format!(
                "expected subtitle image packet {} but found {}",
                expected_packet, packet
            ));
        }

        block.data.drain(..SPU_HEADER_LEN);
        self.packet = packet;

        if self.packet == 0 {
            self.parse_header(&block.data);
        }

        self.spu_chain.push(block);

        if self.state == PacketState::Complete {
            let spu = gather_chain(&mut self.spu_chain);
            self.state = PacketState::Empty;
            let Some(spu) = spu else {
                self.warnings
                    .push("unable to assemble blocks, discarding".to_string());
                return None;
            };

            if spu.data.len() != self.spu_size {
                self.warnings.push(format!(
                    "subtitle packets size={} should be {}",
                    spu.data.len(),
                    self.spu_size
                ));
            }

            return Some(spu);
        }

        None
    }

    /// Parses the big-endian SVCD subtitle header at the start of packet 0 (`ParseHeader`).
    pub fn parse_header(&mut self, buf: &[u8]) {
        let mut pos = 0usize;

        if buf.len().saturating_sub(pos) < 4 {
            return;
        }

        self.spu_size = u16::from_be_bytes([buf[pos], buf[pos + 1]]) as usize;
        let options = buf[pos + 2];
        // buf[pos + 3] is unused.
        pos += 4;

        if options & 0x08 != 0 {
            if buf.len().saturating_sub(pos) < 4 {
                return;
            }
            let raw_duration = u32::from_be_bytes([buf[pos], buf[pos + 1], buf[pos + 2], buf[pos + 3]]);
            self.duration = from_scale_nz(raw_duration as i64);
            pos += 4;
        } else {
            // Ephemeral subtitle ("until next subtitle").
            self.duration = 0;
        }

        if buf.len().saturating_sub(pos) < 25 {
            return;
        }

        self.x_start = u16::from_be_bytes([buf[pos], buf[pos + 1]]);
        self.y_start = u16::from_be_bytes([buf[pos + 2], buf[pos + 3]]);
        self.width = u16::from_be_bytes([buf[pos + 4], buf[pos + 5]]);
        self.height = u16::from_be_bytes([buf[pos + 6], buf[pos + 7]]);
        pos += 8;

        for entry in &mut self.palette {
            entry[0] = buf[pos];     // Y
            entry[2] = buf[pos + 1]; // Cr / V
            entry[1] = buf[pos + 2]; // Cb / U
            entry[3] = buf[pos + 3]; // T
            pos += 4;
        }

        let cmd = buf[pos];
        pos += 1;

        if cmd != 0 {
            if buf.len().saturating_sub(pos) < 4 {
                return;
            }
            pos += 4;
        }

        if buf.len().saturating_sub(pos) < 2 {
            return;
        }
        self.second_field_offset = u16::from_be_bytes([buf[pos], buf[pos + 1]]) as usize;
        pos += 2;

        self.image_offset = pos as u16;
    }

    /// Parses metadata and renders an assembled SPU block into a `Subpicture` (`DecodePacket`).
    pub fn decode_packet(&self, data: &VlcFrame) -> Option<Subpicture> {
        let mut fmt = VideoFormat::new(VLC_CODEC_YUVP);
        fmt.sar = VlcRational::new(self.height as u32, self.width as u32);
        fmt.width = self.width as u32;
        fmt.visible_width = self.width as u32;
        fmt.height = self.height as u32;
        fmt.visible_height = self.height as u32;
        fmt.x_offset = 0;
        fmt.y_offset = 0;
        fmt.palette = Some(VideoPalette {
            entries: self.palette,
            count: 4,
        });

        let mut picture = Picture::new(fmt.clone()).ok()?;
        self.render_image(data, &mut picture);

        let region = SubpictureRegion {
            format: fmt,
            picture,
            x: self.x_start as i32,
            y: self.y_start as i32,
            absolute: true,
            in_window: false,
        };

        Some(Subpicture {
            start: data.pts,
            stop: data.pts.saturating_add(self.duration),
            ephemer: true,
            regions: vec![region],
        })
    }

    /// Expands 2-bit RLE and deinterlaces even/odd fields into `dst_pic` (`SVCDSubRenderImage`).
    pub fn render_image(&self, data: &VlcFrame, dst_pic: &mut Picture) {
        let width = self.width as usize;
        let height = self.height as usize;
        let image_offset = self.image_offset as usize;
        let pitch = dst_pic.pitch;

        if width == 0 || height == 0 || pitch < width {
            return;
        }

        let field0_slice = data.data.get(image_offset..).unwrap_or(&[]);
        let field1_offset = image_offset.saturating_add(self.second_field_offset);
        let field1_slice = data.data.get(field1_offset..).unwrap_or(&[]);

        for (field, field_data) in [field0_slice, field1_slice].into_iter().enumerate() {
            let mut bs = BitReader::new(field_data);

            let mut row = field;
            while row < height {
                let Some(row_start) = row.checked_mul(pitch) else {
                    break;
                };
                if row_start.saturating_add(width) > dst_pic.pixels.len() {
                    break;
                }

                let mut column = 0usize;
                while column < width {
                    let color = bs.read(2) as u8;
                    if color == 0 {
                        let count = bs.read(2) as usize;
                        if count != 0 {
                            let clamped = count.min(width - column - 1);
                            let run_len = clamped + 1;
                            dst_pic.pixels[row_start + column..row_start + column + run_len]
                                .fill(0);
                            column += run_len;
                            continue;
                        }
                    }

                    dst_pic.pixels[row_start + column] = color;
                    column += 1;
                }

                bs.align();
                row += 2;
            }
        }
    }
}

/// Concatenates buffered fragments into a single `VlcFrame` (`block_ChainGather`).
fn gather_chain(chain: &mut Vec<VlcFrame>) -> Option<VlcFrame> {
    if chain.is_empty() {
        return None;
    }

    let first = &chain[0];
    let total_len: usize = chain.iter().map(|f| f.data.len()).sum();
    let mut gathered = VlcFrame {
        data: Vec::with_capacity(total_len),
        pts: first.pts,
        dts: first.dts,
        length: first.length,
        flags: first.flags,
        nb_samples: first.nb_samples,
    };

    for frame in chain.drain(..) {
        gathered.data.extend_from_slice(&frame.data);
    }

    Some(gathered)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_header_payload(
        spu_size: u16,
        duration_90k: Option<u32>,
        x: u16,
        y: u16,
        w: u16,
        h: u16,
        palette_stream: [[u8; 4]; 4],
        cmd: u8,
        second_field_offset: u16,
    ) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&spu_size.to_be_bytes());
        out.push(if duration_90k.is_some() { 0x08 } else { 0x00 });
        out.push(0x00); // unused
        if let Some(d) = duration_90k {
            out.extend_from_slice(&d.to_be_bytes());
        }
        out.extend_from_slice(&x.to_be_bytes());
        out.extend_from_slice(&y.to_be_bytes());
        out.extend_from_slice(&w.to_be_bytes());
        out.extend_from_slice(&h.to_be_bytes());
        for entry in palette_stream {
            out.extend_from_slice(&entry);
        }
        out.push(cmd);
        if cmd != 0 {
            out.extend_from_slice(&[0x00, 0x00, 0x03, 0xE8]);
        }
        out.extend_from_slice(&second_field_offset.to_be_bytes());
        out
    }

    fn wrap_spu_fragment(packet_num: u8, complete: bool, image_num: u16, payload: &[u8]) -> VlcFrame {
        let mut data = Vec::with_capacity(SPU_HEADER_LEN + payload.len());
        data.push(0x00); // channel
        data.push(0x70); // dummy byte
        data.push(packet_num | if complete { 0x80 } else { 0x00 });
        data.extend_from_slice(&image_num.to_be_bytes());
        data.extend_from_slice(payload);
        VlcFrame::new(data)
    }

    #[test]
    fn test_open_and_constants() {
        assert_eq!(VLC_CODEC_OGT.to_bytes(), *b"ogt ");
        assert_eq!(VLC_CODEC_YUVP.to_bytes(), *b"YUVP");
        assert_eq!(from_scale_nz(90_000), CLOCK_FREQ);

        let wrong = SvcdSubDecoder::open_decoder(VlcFourcc::from_bytes(*b"spu "));
        assert!(wrong.is_err());

        let dec = SvcdSubDecoder::open_decoder(VLC_CODEC_OGT).expect("open OGT decoder");
        assert_eq!(dec.codec_out, VLC_CODEC_OGT);
        assert_eq!(dec.state, PacketState::Empty);
        assert_eq!(dec.image, u16::MAX);
        assert!(!dec.is_packetizer);

        let pkt = SvcdSubDecoder::open_packetizer(VLC_CODEC_OGT).expect("open OGT packetizer");
        assert!(pkt.is_packetizer);
    }

    #[test]
    fn test_reassemble_multi_packet_and_packetize() {
        let mut pkt = SvcdSubDecoder::open_packetizer(VLC_CODEC_OGT).unwrap();

        // Corrupted or too-short frames are ignored cleanly.
        let mut corrupted = wrap_spu_fragment(0, true, 0, &[1, 2, 3]);
        corrupted.flags = BLOCK_FLAG_CORRUPTED;
        assert!(pkt.packetize(Some(corrupted)).is_none());
        assert!(pkt.packetize(Some(VlcFrame::new(vec![0, 1, 2, 3]))).is_none());
        assert!(pkt.packetize(None).is_none());

        let palette_in = [
            [0x10, 0x80, 0x81, 0x00],
            [0xEB, 0x90, 0x70, 0xFF],
            [0x50, 0x85, 0x75, 0x80],
            [0x30, 0x82, 0x78, 0x40],
        ];
        // Header with duration = 90_000 (1s) and cmd = 0x40 (+4 bytes shift duration).
        let mut part0_payload = build_header_payload(
            42,
            Some(90_000),
            120,
            240,
            4,
            4,
            palette_in,
            0x40,
            2,
        );
        let part1_payload = vec![0xAA, 0xBB, 0xCC, 0xDD];
        let total_len = part0_payload.len() + part1_payload.len();
        part0_payload[0..2].copy_from_slice(&(total_len as u16).to_be_bytes());

        let mut f0 = wrap_spu_fragment(0, false, 0, &part0_payload);
        f0.pts = 1_234_567;
        let f1 = wrap_spu_fragment(1, true, 0, &part1_payload);

        assert!(pkt.packetize(Some(f0)).is_none());
        assert_eq!(pkt.state, PacketState::Partial);

        let gathered = pkt.packetize(Some(f1)).expect("packetizer outputs complete frame");
        assert_eq!(pkt.state, PacketState::Empty);
        assert_eq!(gathered.pts, 1_234_567);
        assert_eq!(gathered.dts, 1_234_567);
        assert_eq!(gathered.length, VLC_TICK_INVALID);
        assert_eq!(gathered.data.len(), total_len);
        assert_eq!(pkt.duration, CLOCK_FREQ);
        assert_eq!(pkt.x_start, 120);
        assert_eq!(pkt.y_start, 240);
        assert_eq!(pkt.width, 4);
        assert_eq!(pkt.height, 4);
        // Stream order [Y, Cr/V, Cb/U, T] maps to [Y, Cb/U, Cr/V, T].
        assert_eq!(pkt.palette[1], [0xEB, 0x70, 0x90, 0xFF]);
        assert_eq!(pkt.second_field_offset, 2);
        assert!(pkt.warnings.is_empty());
    }

    #[test]
    fn test_decode_interlaced_rle_render() {
        let mut dec = SvcdSubDecoder::open_decoder(VLC_CODEC_OGT).unwrap();

        // 4x4 image:
        // Field 0 (even rows 0 and 2):
        //   Row 0: pixels [1, 2, 3, 0] -> 2-bit codes: 01, 10, 11, 00_00 -> 0b0110_1100 = 0x6C, 0b0000_0000 = 0x00
        //   Row 2: pixels [0, 0, 0, 0] -> RLE 00_11 (run of 4 zeroes) -> 0b0011_0000 = 0x30
        // Field 1 (odd rows 1 and 3), starting at second_field_offset = 3:
        //   Row 1: pixels [0, 0, 0, 2] -> RLE 00_10 (3 zeroes), literal 10 -> 0b0010_1000 = 0x28
        //   Row 3: pixels [3, 0, 0, 0] -> literal 11, RLE 00_11 (clamped to remaining 3) -> 0b1100_1100 = 0xCC
        let image_bytes = [0x6C, 0x00, 0x30, 0x28, 0xCC];
        let palette_in = [
            [0x00, 0x80, 0x80, 0x00],
            [0xFF, 0x80, 0x80, 0xFF],
            [0x80, 0x40, 0xC0, 0xFF],
            [0x40, 0xC0, 0x40, 0xFF],
        ];
        let mut payload = build_header_payload(0, Some(45_000), 10, 20, 4, 4, palette_in, 0, 3);
        let spu_len = payload.len() + image_bytes.len();
        payload[0..2].copy_from_slice(&(spu_len as u16).to_be_bytes());
        payload.extend_from_slice(&image_bytes);

        let mut frame = wrap_spu_fragment(0, true, 0, &payload);
        frame.pts = 500_000;

        let spu = dec
            .decode(Some(frame))
            .expect("decode succeeds")
            .expect("complete subpicture");

        assert!(spu.ephemer);
        assert_eq!(spu.start, 500_000);
        assert_eq!(spu.stop, 500_000 + 500_000);
        assert_eq!(spu.regions.len(), 1);

        let region = &spu.regions[0];
        assert!(region.absolute);
        assert!(!region.in_window);
        assert_eq!(region.x, 10);
        assert_eq!(region.y, 20);
        assert_eq!(region.format.chroma, VLC_CODEC_YUVP);
        assert_eq!(region.format.sar, VlcRational::new(4, 4));
        assert_eq!(
            region.picture.pixels,
            vec![
                1, 2, 3, 0, // row 0
                0, 0, 0, 2, // row 1
                0, 0, 0, 0, // row 2
                3, 0, 0, 0, // row 3
            ]
        );
    }

    #[test]
    fn test_bit_reader_and_truncated_safety() {
        let mut br = BitReader::new(&[0b1011_0100, 0b1100_0000]);
        assert_eq!(br.read(3), 0b101);
        assert_eq!(br.read(2), 0b10);
        br.align();
        assert_eq!(br.read(2), 0b11);
        assert!(!br.has_error());
        assert_eq!(br.read(16), 0);
        assert!(br.has_error());

        // Truncated header & out-of-bounds field offsets must not panic.
        let mut dec = SvcdSubDecoder::open_decoder(VLC_CODEC_OGT).unwrap();
        dec.parse_header(&[0x00, 0x10, 0x08]);
        assert_eq!(dec.width, 0);

        dec.width = 4;
        dec.height = 2;
        dec.image_offset = 100;
        dec.second_field_offset = 500;
        let small = VlcFrame::new(vec![0xFF; 8]);
        let spu = dec.decode_packet(&small).expect("renders safely on short buffer");
        assert_eq!(spu.regions[0].picture.pixels, vec![0u8; 8]);
    }
}
