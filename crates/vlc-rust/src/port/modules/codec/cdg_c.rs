//! Pure-Rust port of `videolan/vlc` `modules/codec/cdg.c` (CD+G video decoder).
//!
//! Upstream source: `modules/codec/cdg.c`
//! Copyright (C) 2007 Laurent Aimar
//! License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use crate::prelude::*;

/// Full internal CD+G screen width in pixels (including left/right borders).
pub const CDG_SCREEN_WIDTH: usize = 300;
/// Full internal CD+G screen height in pixels (including top/bottom borders).
pub const CDG_SCREEN_HEIGHT: usize = 216;

/// Horizontal border width in pixels on each side of the screen.
pub const CDG_SCREEN_BORDER_WIDTH: usize = 6;
/// Vertical border height in pixels on top and bottom of the screen.
pub const CDG_SCREEN_BORDER_HEIGHT: usize = 12;

/// Visible CD+G display width in pixels (`300 - 2 * 6 = 288`).
pub const CDG_DISPLAY_WIDTH: usize = CDG_SCREEN_WIDTH - 2 * CDG_SCREEN_BORDER_WIDTH;
/// Visible CD+G display height in pixels (`216 - 2 * 12 = 192`).
pub const CDG_DISPLAY_HEIGHT: usize = CDG_SCREEN_HEIGHT - 2 * CDG_SCREEN_BORDER_HEIGHT;

/// Internal screen buffer stride in bytes.
pub const CDG_SCREEN_PITCH: usize = CDG_SCREEN_WIDTH;

/// Size in bytes of a single CD+G subcode packet.
pub const CDG_PACKET_SIZE: usize = 24;

/// CD+G command identifier stored in `buffer[0] & 0x3f`.
pub const CDG_COMMAND: u8 = 0x09;

/// FourCC for CD+G input elementary streams (`VLC_CODEC_CDG`).
pub const VLC_CODEC_CDG: VlcFourcc = VlcFourcc::from_bytes(*b"CDG ");
/// FourCC for RGBX 32-bit output pictures (`VLC_CODEC_RGBX`).
pub const VLC_CODEC_RGBX: VlcFourcc = VlcFourcc::from_bytes(*b"RGBX");

/// Block/frame flag indicating corrupted input data (`BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// CD+G packet instruction opcodes (`buffer[1] & 0x3f`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum CdgInstruction {
    MemoryPreset = 1,
    BorderPreset = 2,
    TileBlock = 6,
    ScrollPreset = 20,
    ScrollCopy = 24,
    DefineTransparentColor = 28,
    LoadColorTableLow = 30,
    LoadColorTableHigh = 31,
    TileBlockXor = 38,
}

impl CdgInstruction {
    /// Converts a raw 6-bit instruction byte into a known `CdgInstruction`.
    pub const fn from_u8(val: u8) -> Option<Self> {
        match val {
            1 => Some(Self::MemoryPreset),
            2 => Some(Self::BorderPreset),
            6 => Some(Self::TileBlock),
            20 => Some(Self::ScrollPreset),
            24 => Some(Self::ScrollCopy),
            28 => Some(Self::DefineTransparentColor),
            30 => Some(Self::LoadColorTableLow),
            31 => Some(Self::LoadColorTableHigh),
            38 => Some(Self::TileBlockXor),
            _ => None,
        }
    }
}

/// Output video format descriptor produced by [`CdgDecoder`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CdgVideoFormat {
    pub codec: VlcFourcc,
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub sar: VlcRational,
}

impl Default for CdgVideoFormat {
    fn default() -> Self {
        Self {
            codec: VLC_CODEC_RGBX,
            chroma: VLC_CODEC_RGBX,
            width: CDG_DISPLAY_WIDTH as u32,
            height: CDG_DISPLAY_HEIGHT as u32,
            sar: VlcRational::new(1, 1),
        }
    }
}

/// Decoded RGBX picture emitted by [`CdgDecoder`].
#[derive(Debug, Clone, PartialEq)]
pub struct CdgPicture {
    pub format: CdgVideoFormat,
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub progressive: bool,
    pub date: VlcTick,
}

impl CdgPicture {
    /// Allocates a new zero-initialized RGBX picture matching the given format.
    pub fn new(format: CdgVideoFormat) -> Self {
        let pitch = (format.width as usize) * 4;
        let len = pitch * (format.height as usize);
        Self {
            format,
            pixels: vec![0u8; len],
            pitch,
            progressive: true,
            date: VLC_TICK_INVALID,
        }
    }

    #[inline]
    fn render_pixel(&mut self, x: usize, y: usize, rgb: [u8; 3]) {
        let offset = y * self.pitch + 4 * x;
        self.pixels[offset] = rgb[0];
        self.pixels[offset + 1] = rgb[1];
        self.pixels[offset + 2] = rgb[2];
    }
}

/// CD+G video decoder state machine (`decoder_sys_t`).
#[derive(Debug, Clone)]
pub struct CdgDecoder {
    color: [[u8; 3]; 16],
    offseth: usize,
    offsetv: usize,
    screen: Vec<u8>,
    packet_count: usize,
    fmt_out: CdgVideoFormat,
}

impl CdgDecoder {
    /// Opens a CD+G decoder for the given input codec (`Open`).
    pub fn open(codec: VlcFourcc) -> VlcResult<Self> {
        if codec != VLC_CODEC_CDG {
            return Err(VlcError::Unsupported(format!(
                "cdg decoder only supports VLC_CODEC_CDG, got {codec}"
            )));
        }

        Ok(Self {
            color: [[0u8; 3]; 16],
            offseth: 0,
            offsetv: 0,
            screen: vec![0u8; CDG_SCREEN_PITCH * CDG_SCREEN_HEIGHT],
            packet_count: 0,
            fmt_out: CdgVideoFormat::default(),
        })
    }

    /// Returns the configured output video format.
    pub const fn output_format(&self) -> CdgVideoFormat {
        self.fmt_out
    }

    /// Returns the number of decoded CD+G packets since creation or last flush.
    pub const fn packet_count(&self) -> usize {
        self.packet_count
    }

    /// Returns the current horizontal and vertical display scroll offsets.
    pub const fn offsets(&self) -> (usize, usize) {
        (self.offseth, self.offsetv)
    }

    /// Returns the 16-entry RGB color palette.
    pub const fn palette(&self) -> &[[u8; 3]; 16] {
        &self.color
    }

    /// Returns a read-only slice of the `300x216` indexed screen buffer.
    pub fn screen(&self) -> &[u8] {
        &self.screen
    }

    /// Resets the decoder packet counter (`Flush`).
    pub fn flush(&mut self) {
        self.packet_count = 0;
    }

    /// Decodes a complete compressed CD+G frame (`Decode`).
    ///
    /// Passing `None` (drain) is a no-op and returns `Ok(None)`.
    /// Mirrors upstream behavior: renders an RGBX picture every 3rd packet
    /// (`packet_count % 3 == 1`) when `frame.pts == frame.dts`.
    pub fn decode(&mut self, frame: Option<&VlcFrame>) -> VlcResult<Option<CdgPicture>> {
        let Some(frame) = frame else {
            return Ok(None);
        };

        if (frame.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            self.flush();
            return Ok(None);
        }

        for packet in frame.data.chunks_exact(CDG_PACKET_SIZE) {
            self.decode_packet(packet)?;
        }

        // Only display 25 frames per second (there are 75 packets per second).
        if (self.packet_count % 3) == 1 && frame.pts == frame.dts {
            let mut pic = CdgPicture::new(self.fmt_out);
            pic.progressive = true;
            self.render(&mut pic);
            pic.date = if frame.pts != VLC_TICK_INVALID {
                frame.pts
            } else {
                frame.dts
            };
            return Ok(Some(pic));
        }

        Ok(None)
    }

    /// Decodes a single 24-byte CD+G packet (`DecodePacket`).
    pub fn decode_packet(&mut self, buffer: &[u8]) -> VlcResult<()> {
        if buffer.len() != CDG_PACKET_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "expected {CDG_PACKET_SIZE}-byte CDG packet, got {} bytes",
                buffer.len()
            )));
        }

        let cmd = buffer[0] & 0x3f;
        let instruction = buffer[1] & 0x3f;
        let data = &buffer[4..];

        self.packet_count = self.packet_count.saturating_add(1);

        if cmd != CDG_COMMAND {
            return Ok(());
        }

        match CdgInstruction::from_u8(instruction) {
            Some(CdgInstruction::MemoryPreset) => self.decode_memory_preset(data),
            Some(CdgInstruction::BorderPreset) => self.decode_border_preset(data),
            Some(CdgInstruction::TileBlock) => self.decode_tile_block(data, false),
            Some(CdgInstruction::ScrollPreset) => self.decode_scroll(data, false),
            Some(CdgInstruction::ScrollCopy) => self.decode_scroll(data, true),
            Some(CdgInstruction::DefineTransparentColor) => {
                // Unimplemented in upstream cdg.c.
            }
            Some(CdgInstruction::LoadColorTableLow) => self.decode_load_color_table(data, 0),
            Some(CdgInstruction::LoadColorTableHigh) => self.decode_load_color_table(data, 8),
            Some(CdgInstruction::TileBlockXor) => self.decode_tile_block(data, true),
            None => {}
        }

        Ok(())
    }

    /// Renders the visible `288x192` region of the screen into an RGBX picture (`Render`).
    pub fn render(&self, picture: &mut CdgPicture) {
        for y in 0..CDG_DISPLAY_HEIGHT {
            for x in 0..CDG_DISPLAY_WIDTH {
                let sx = x + self.offseth + CDG_SCREEN_BORDER_WIDTH;
                let sy = y + self.offsetv + CDG_SCREEN_BORDER_HEIGHT;
                let cidx = (self.screen[sy * CDG_SCREEN_PITCH + sx] & 0x0f) as usize;
                picture.render_pixel(x, y, self.color[cidx]);
            }
        }
    }

    fn screen_fill(&mut self, sx: usize, sy: usize, dx: usize, dy: usize, color: u8) {
        let y_end = sy.saturating_add(dy).min(CDG_SCREEN_HEIGHT);
        let x_end = sx.saturating_add(dx).min(CDG_SCREEN_WIDTH);
        for y in sy..y_end {
            let row = y * CDG_SCREEN_PITCH;
            for x in sx..x_end {
                self.screen[row + x] = color;
            }
        }
    }

    fn decode_memory_preset(&mut self, data: &[u8]) {
        let color = data[0] & 0x0f;
        self.screen_fill(0, 0, CDG_SCREEN_WIDTH, CDG_SCREEN_HEIGHT, color);
    }

    fn decode_border_preset(&mut self, data: &[u8]) {
        let color = data[0] & 0x0f;

        self.screen_fill(0, 0, CDG_SCREEN_WIDTH, CDG_SCREEN_BORDER_HEIGHT, color);
        self.screen_fill(
            0,
            CDG_SCREEN_HEIGHT - CDG_SCREEN_BORDER_HEIGHT,
            CDG_SCREEN_WIDTH,
            CDG_SCREEN_BORDER_HEIGHT,
            color,
        );
        self.screen_fill(
            0,
            CDG_SCREEN_BORDER_HEIGHT,
            CDG_SCREEN_BORDER_WIDTH,
            CDG_SCREEN_HEIGHT - CDG_SCREEN_BORDER_HEIGHT,
            color,
        );
        self.screen_fill(
            CDG_SCREEN_WIDTH - CDG_SCREEN_BORDER_WIDTH,
            CDG_SCREEN_BORDER_HEIGHT,
            CDG_SCREEN_BORDER_WIDTH,
            CDG_SCREEN_HEIGHT - CDG_SCREEN_BORDER_HEIGHT,
            color,
        );
    }

    fn decode_load_color_table(&mut self, data: &[u8], base: usize) {
        for n in 0..8 {
            let c = ((data[2 * n] as u16) << 8) | (data[2 * n + 1] as u16);
            let r = ((c >> 10) & 0x0f) as u8;
            let g = (((c >> 6) & 0x0c) | ((c >> 4) & 0x03)) as u8;
            let b = (c & 0x0f) as u8;

            self.color[base + n][0] = r << 4;
            self.color[base + n][1] = g << 4;
            self.color[base + n][2] = b << 4;
        }
    }

    fn decode_tile_block(&mut self, data: &[u8], do_xor: bool) {
        let p_color = [data[0] & 0x0f, data[1] & 0x0f];
        let sy = ((data[2] & 0x1f) as usize) * 12;
        let sx = ((data[3] & 0x3f) as usize) * 6;

        for y in 0..12 {
            for x in 0..6 {
                let idx = ((data[4 + y] >> (5 - x)) & 0x01) as usize;
                let index = (sy + y) * CDG_SCREEN_PITCH + (sx + x);
                if index >= CDG_SCREEN_PITCH * CDG_SCREEN_HEIGHT {
                    return;
                }
                if do_xor {
                    self.screen[index] ^= p_color[idx];
                } else {
                    self.screen[index] = p_color[idx];
                }
            }
        }
    }

    fn decode_scroll(&mut self, data: &[u8], copy_wrap: bool) {
        let color = data[0] & 0x0f;

        self.offseth = (data[1] & 0x7) as usize;
        if self.offseth >= CDG_SCREEN_BORDER_WIDTH {
            self.offseth = CDG_SCREEN_BORDER_WIDTH - 1;
        }

        self.offsetv = (data[2] & 0xf) as usize;
        if self.offsetv >= CDG_SCREEN_BORDER_HEIGHT {
            self.offsetv = CDG_SCREEN_BORDER_HEIGHT - 1;
        }

        let shifth: isize = match (data[1] >> 4) & 0x3 {
            0x01 => 6,
            0x02 => -6,
            _ => 0,
        };
        let shiftv: isize = match (data[2] >> 4) & 0x3 {
            0x01 => 12,
            0x02 => -12,
            _ => 0,
        };

        if shifth == 0 && shiftv == 0 {
            return;
        }

        let copy = self.screen.clone();
        self.screen_fill(0, 0, CDG_SCREEN_WIDTH, CDG_SCREEN_HEIGHT, color);

        let w = CDG_SCREEN_WIDTH as isize;
        let h = CDG_SCREEN_HEIGHT as isize;

        for y in 0..CDG_SCREEN_HEIGHT {
            let mut dy = shiftv + (y as isize);
            if copy_wrap {
                dy = (dy + h) % h;
            } else if dy < 0 || dy >= h {
                continue;
            }

            for x in 0..CDG_SCREEN_WIDTH {
                let mut dx = shifth + (x as isize);
                if copy_wrap {
                    dx = (dx + w) % w;
                } else if dx < 0 || dx >= w {
                    continue;
                }

                self.screen[(dy as usize) * CDG_SCREEN_PITCH + (dx as usize)] =
                    copy[y * CDG_SCREEN_PITCH + x];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_validates_codec_and_configures_rgbx_output() {
        let wrong = VlcFourcc::from_bytes(*b"H264");
        assert!(CdgDecoder::open(wrong).is_err());

        let dec = CdgDecoder::open(VLC_CODEC_CDG).expect("CDG codec should open");
        let fmt = dec.output_format();
        assert_eq!(fmt.codec, VLC_CODEC_RGBX);
        assert_eq!(fmt.chroma, VLC_CODEC_RGBX);
        assert_eq!(fmt.width, 288);
        assert_eq!(fmt.height, 192);
        assert_eq!(fmt.sar, VlcRational::new(1, 1));
    }

    #[test]
    fn upstream_load_color_table_and_render_matches_vlc_test() {
        let mut dec = CdgDecoder::open(VLC_CODEC_CDG).unwrap();

        // Mirrors upstream test_load_colours:
        // Load colour table low (instruction 30): colour 0 -> R,G,B = 0xf,0x8,0x1
        let mut pkt = vec![0u8; CDG_PACKET_SIZE];
        pkt[0] = 0x09;
        pkt[1] = 30;
        pkt[4] = (0xf << 2) | (0x8 >> 2);
        pkt[5] = ((0x8 & 0x3) << 4) | 0x1;

        let mut frame = VlcFrame::new(pkt);
        frame.pts = vlc_tick_from_ms(40);
        frame.dts = frame.pts;

        let pic = dec
            .decode(Some(&frame))
            .unwrap()
            .expect("1st packet should trigger render");
        assert_eq!(pic.format.chroma, VLC_CODEC_RGBX);
        assert!(pic.progressive);
        assert_eq!(pic.date, vlc_tick_from_ms(40));
        assert_eq!(&pic.pixels[0..3], &[0xf0, 0x80, 0x10]);
    }

    #[test]
    fn memory_preset_border_preset_and_tile_xor() {
        let mut dec = CdgDecoder::open(VLC_CODEC_CDG).unwrap();

        // MemoryPreset to color 3
        let mut mem_pkt = [0u8; CDG_PACKET_SIZE];
        mem_pkt[0] = CDG_COMMAND;
        mem_pkt[1] = CdgInstruction::MemoryPreset as u8;
        mem_pkt[4] = 3;
        dec.decode_packet(&mem_pkt).unwrap();
        assert!(dec.screen().iter().all(|&c| c == 3));

        // BorderPreset to color 7
        let mut border_pkt = [0u8; CDG_PACKET_SIZE];
        border_pkt[0] = CDG_COMMAND;
        border_pkt[1] = CdgInstruction::BorderPreset as u8;
        border_pkt[4] = 7;
        dec.decode_packet(&border_pkt).unwrap();
        assert_eq!(dec.screen()[0], 7);
        assert_eq!(
            dec.screen()[CDG_SCREEN_BORDER_HEIGHT * CDG_SCREEN_PITCH + CDG_SCREEN_BORDER_WIDTH],
            3
        );

        // TileBlock at row=1 (y=12), col=1 (x=6), color0=2, color1=5, row0 mask=0b101010
        let mut tile_pkt = [0u8; CDG_PACKET_SIZE];
        tile_pkt[0] = CDG_COMMAND;
        tile_pkt[1] = CdgInstruction::TileBlock as u8;
        tile_pkt[4] = 2;
        tile_pkt[5] = 5;
        tile_pkt[6] = 1;
        tile_pkt[7] = 1;
        tile_pkt[8] = 0b10_1010;
        dec.decode_packet(&tile_pkt).unwrap();

        let base = 12 * CDG_SCREEN_PITCH + 6;
        assert_eq!(&dec.screen()[base..base + 6], &[5, 2, 5, 2, 5, 2]);

        // TileBlockXor with same mask and colors (2 ^ 2 = 0, 5 ^ 5 = 0)
        tile_pkt[1] = CdgInstruction::TileBlockXor as u8;
        dec.decode_packet(&tile_pkt).unwrap();
        assert_eq!(&dec.screen()[base..base + 6], &[0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn scroll_preset_and_copy_clamp_offsets_and_shift_pixels() {
        let mut dec = CdgDecoder::open(VLC_CODEC_CDG).unwrap();

        // Set (0, 0) tile pixel via MemoryPreset=1 then TileBlock at (0,0) color1=9
        let mut mem_pkt = [0u8; CDG_PACKET_SIZE];
        mem_pkt[0] = CDG_COMMAND;
        mem_pkt[1] = CdgInstruction::MemoryPreset as u8;
        mem_pkt[4] = 1;
        dec.decode_packet(&mem_pkt).unwrap();

        let mut tile_pkt = [0u8; CDG_PACKET_SIZE];
        tile_pkt[0] = CDG_COMMAND;
        tile_pkt[1] = CdgInstruction::TileBlock as u8;
        tile_pkt[4] = 1;
        tile_pkt[5] = 9;
        tile_pkt[8] = 0b10_0000;
        dec.decode_packet(&tile_pkt).unwrap();
        assert_eq!(dec.screen()[0], 9);

        // ScrollCopy right (+6) and down (+12), with out-of-range offsets 7 and 15 clamped to 5 and 11
        let mut scroll_pkt = [0u8; CDG_PACKET_SIZE];
        scroll_pkt[0] = CDG_COMMAND;
        scroll_pkt[1] = CdgInstruction::ScrollCopy as u8;
        scroll_pkt[4] = 4; // fill color
        scroll_pkt[5] = (0x01 << 4) | 0x07;
        scroll_pkt[6] = (0x01 << 4) | 0x0f;
        dec.decode_packet(&scroll_pkt).unwrap();

        assert_eq!(dec.offsets(), (5, 11));
        assert_eq!(dec.screen()[12 * CDG_SCREEN_PITCH + 6], 9);

        // ScrollPreset left (-6) with zero vertical shift moves pixel back to x=0, y=12, filling uncovered right edge with color 2
        scroll_pkt[1] = CdgInstruction::ScrollPreset as u8;
        scroll_pkt[4] = 2;
        scroll_pkt[5] = (0x02 << 4) | 0x01;
        scroll_pkt[6] = 0x02;
        dec.decode_packet(&scroll_pkt).unwrap();

        assert_eq!(dec.offsets(), (1, 2));
        assert_eq!(dec.screen()[12 * CDG_SCREEN_PITCH], 9);
        assert_eq!(dec.screen()[12 * CDG_SCREEN_PITCH + (CDG_SCREEN_WIDTH - 1)], 2);
    }

    #[test]
    fn corrupted_frame_flushes_and_drain_returns_none() {
        let mut dec = CdgDecoder::open(VLC_CODEC_CDG).unwrap();
        assert!(dec.decode(None).unwrap().is_none());

        let pkt = vec![0u8; CDG_PACKET_SIZE];
        let mut frame = VlcFrame::new(pkt.clone());
        frame.pts = 100;
        frame.dts = 100;
        assert!(dec.decode(Some(&frame)).unwrap().is_some());
        assert_eq!(dec.packet_count(), 1);

        // Second packet: packet_count becomes 2, so no render yet
        assert!(dec.decode(Some(&frame)).unwrap().is_none());
        assert_eq!(dec.packet_count(), 2);

        // Corrupted frame flushes packet_count back to 0
        let mut corrupt = VlcFrame::new(pkt);
        corrupt.flags = BLOCK_FLAG_CORRUPTED;
        assert!(dec.decode(Some(&corrupt)).unwrap().is_none());
        assert_eq!(dec.packet_count(), 0);
    }
}
