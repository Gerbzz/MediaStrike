//! Pure-Rust port of `videolan/vlc` `modules/codec/xwd.c` (X Window system raster image dump pseudo-decoder).
//!
//! Upstream source: `modules/codec/xwd.c`
//! Copyright (C) 2012 Rémi Denis-Courmont
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use crate::prelude::*;

/// Module descriptor metadata mirroring `vlc_module_begin ()` in `modules/codec/xwd.c`.
pub const MODULE_NAME: &str = "xwd";
pub const MODULE_DESCRIPTION: &str = "XWD image decoder";
pub const MODULE_CAPABILITY: &str = "video decoder";
pub const MODULE_SCORE: u32 = 50;
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_INPUT_VCODEC";

/// FourCC for X Window Dump images (`VLC_CODEC_XWD`).
pub const VLC_CODEC_XWD: VlcFourcc = VlcFourcc::from_bytes(*b"XWD ");
/// FourCC for 8-bit RGB 2:3:3 (`VLC_CODEC_RGB233`).
pub const VLC_CODEC_RGB233: VlcFourcc = VlcFourcc::from_bytes(*b"RGB8");
/// FourCC for 15-bit little-endian RGB 5:5:5 (`VLC_CODEC_RGB555LE`).
pub const VLC_CODEC_RGB555LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");
/// FourCC for 15-bit big-endian RGB 5:5:5 (`VLC_CODEC_RGB555BE`).
pub const VLC_CODEC_RGB555BE: VlcFourcc = VlcFourcc::from_bytes(*b"RB15");
/// FourCC for 16-bit little-endian RGB 5:6:5 (`VLC_CODEC_RGB565LE`).
pub const VLC_CODEC_RGB565LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
/// FourCC for 16-bit big-endian RGB 5:6:5 (`VLC_CODEC_RGB565BE`).
pub const VLC_CODEC_RGB565BE: VlcFourcc = VlcFourcc::from_bytes(*b"RB16");
/// FourCC for 32-bit XRGB (`VLC_CODEC_XRGB`).
pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
/// FourCC for 24-bit RGB (`VLC_CODEC_RGB24`).
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
/// FourCC for 32-bit ARGB (`VLC_CODEC_ARGB`).
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");

/// Size in bytes of the fixed `XWDFileHeader` structure (`sz_XWDheader`).
pub const SZ_XWD_HEADER: usize = 100;
/// Size in bytes of a single `XWDColor` colormap entry (`sz_XWDColor`).
pub const SZ_XWD_COLOR: usize = 12;
/// Minimum supported XWD file format version (`XWD_FILE_VERSION`).
pub const XWD_FILE_VERSION: u32 = 7;

/// XWD pixmap formats from `<X11/X.h>`.
pub const XWD_PIXMAP_FORMAT_XY_BITMAP: u32 = 0;
pub const XWD_PIXMAP_FORMAT_XY_PIXMAP: u32 = 1;
pub const XWD_PIXMAP_FORMAT_Z_PIXMAP: u32 = 2;

/// XWD byte order constants from `<X11/X.h>`.
pub const XWD_LSB_FIRST: u32 = 0;
pub const XWD_MSB_FIRST: u32 = 1;

/// Decoder return status (`VLCDEC_SUCCESS` / `VLCDEC_ECRITICAL`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DecodeStatus {
    Success,
    Critical,
}

/// Big-endian X Window Dump file header (`XWDFileHeader` from `<X11/XWDFile.h>`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct XwdFileHeader {
    pub header_size: u32,
    pub file_version: u32,
    pub pixmap_format: u32,
    pub pixmap_depth: u32,
    pub pixmap_width: u32,
    pub pixmap_height: u32,
    pub xoffset: u32,
    pub byte_order: u32,
    pub bitmap_unit: u32,
    pub bitmap_bit_order: u32,
    pub bitmap_pad: u32,
    pub bits_per_pixel: u32,
    pub bytes_per_line: u32,
    pub visual_class: u32,
    pub red_mask: u32,
    pub green_mask: u32,
    pub blue_mask: u32,
    pub bits_per_rgb: u32,
    pub colormap_entries: u32,
    pub ncolors: u32,
    pub window_width: u32,
    pub window_height: u32,
    pub window_x: u32,
    pub window_y: u32,
    pub window_bdrwidth: u32,
}

impl XwdFileHeader {
    /// Parses a 100-byte big-endian `XWDFileHeader` from the start of `buf`.
    pub fn parse(buf: &[u8]) -> VlcResult<Self> {
        if buf.len() < SZ_XWD_HEADER {
            return Err(VlcError::InvalidArg(format!(
                "XWD header too short: {} < {}",
                buf.len(),
                SZ_XWD_HEADER
            )));
        }

        let read_be_u32 = |index: usize| -> u32 {
            let offset = index * 4;
            u32::from_be_bytes([
                buf[offset],
                buf[offset + 1],
                buf[offset + 2],
                buf[offset + 3],
            ])
        };

        Ok(Self {
            header_size: read_be_u32(0),
            file_version: read_be_u32(1),
            pixmap_format: read_be_u32(2),
            pixmap_depth: read_be_u32(3),
            pixmap_width: read_be_u32(4),
            pixmap_height: read_be_u32(5),
            xoffset: read_be_u32(6),
            byte_order: read_be_u32(7),
            bitmap_unit: read_be_u32(8),
            bitmap_bit_order: read_be_u32(9),
            bitmap_pad: read_be_u32(10),
            bits_per_pixel: read_be_u32(11),
            bytes_per_line: read_be_u32(12),
            visual_class: read_be_u32(13),
            red_mask: read_be_u32(14),
            green_mask: read_be_u32(15),
            blue_mask: read_be_u32(16),
            bits_per_rgb: read_be_u32(17),
            colormap_entries: read_be_u32(18),
            ncolors: read_be_u32(19),
            window_width: read_be_u32(20),
            window_height: read_be_u32(21),
            window_x: read_be_u32(22),
            window_y: read_be_u32(23),
            window_bdrwidth: read_be_u32(24),
        })
    }

    /// Serializes this `XwdFileHeader` into its 100-byte big-endian wire representation.
    pub fn to_be_bytes(&self) -> [u8; SZ_XWD_HEADER] {
        let fields = [
            self.header_size,
            self.file_version,
            self.pixmap_format,
            self.pixmap_depth,
            self.pixmap_width,
            self.pixmap_height,
            self.xoffset,
            self.byte_order,
            self.bitmap_unit,
            self.bitmap_bit_order,
            self.bitmap_pad,
            self.bits_per_pixel,
            self.bytes_per_line,
            self.visual_class,
            self.red_mask,
            self.green_mask,
            self.blue_mask,
            self.bits_per_rgb,
            self.colormap_entries,
            self.ncolors,
            self.window_width,
            self.window_height,
            self.window_x,
            self.window_y,
            self.window_bdrwidth,
        ];
        let mut out = [0u8; SZ_XWD_HEADER];
        for (i, val) in fields.into_iter().enumerate() {
            let bytes = val.to_be_bytes();
            let offset = i * 4;
            out[offset..offset + 4].copy_from_slice(&bytes);
        }
        out
    }

    /// Computes total byte offset to pixel data (`header_size + ncolors * sz_XWDColor`).
    pub fn pixel_data_offset(&self) -> VlcResult<usize> {
        let header_len = usize::try_from(self.header_size)
            .map_err(|_| VlcError::InvalidArg("header_size overflows usize".to_string()))?;
        let ncolors = usize::try_from(self.ncolors)
            .map_err(|_| VlcError::InvalidArg("ncolors overflows usize".to_string()))?;
        let colormap_bytes = ncolors
            .checked_mul(SZ_XWD_COLOR)
            .ok_or_else(|| VlcError::InvalidArg("colormap byte size overflow".to_string()))?;
        header_len
            .checked_add(colormap_bytes)
            .ok_or_else(|| VlcError::InvalidArg("XWD total header offset overflow".to_string()))
    }
}

/// Big-endian XWD colormap entry (`XWDColor`, 12 bytes).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct XwdColor {
    pub pixel: u32,
    pub red: u16,
    pub green: u16,
    pub blue: u16,
    pub flags: u8,
    pub pad: u8,
}

impl XwdColor {
    /// Parses a single 12-byte big-endian `XWDColor` entry.
    pub fn parse(buf: &[u8]) -> VlcResult<Self> {
        if buf.len() < SZ_XWD_COLOR {
            return Err(VlcError::InvalidArg(format!(
                "XWDColor too short: {} < {}",
                buf.len(),
                SZ_XWD_COLOR
            )));
        }
        Ok(Self {
            pixel: u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]),
            red: u16::from_be_bytes([buf[4], buf[5]]),
            green: u16::from_be_bytes([buf[6], buf[7]]),
            blue: u16::from_be_bytes([buf[8], buf[9]]),
            flags: buf[10],
            pad: buf[11],
        })
    }
}

/// Video format description matching `video_format_t` fields used by `xwd.c`.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            sar_num: 1,
            sar_den: 1,
        }
    }
}

impl VideoFormat {
    /// Configures video format fields, mirroring `video_format_Setup()`.
    pub fn setup(
        &mut self,
        chroma: VlcFourcc,
        width: u32,
        height: u32,
        visible_width: u32,
        visible_height: u32,
        sar_num: u32,
        sar_den: u32,
    ) {
        self.chroma = chroma;
        self.width = width;
        self.height = height;
        self.visible_width = visible_width;
        self.visible_height = visible_height;
        self.sar_num = sar_num;
        self.sar_den = sar_den;
    }
}

/// Elementary stream format (`es_format_t`) subset for video decoders.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VlcFourcc::default(),
            video: VideoFormat::default(),
        }
    }
}

impl EsFormat {
    pub fn new_video(codec: VlcFourcc) -> Self {
        Self {
            category: EsCategory::Video,
            codec,
            video: VideoFormat::default(),
        }
    }
}

/// Decoded picture plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_pitch: usize,
    pub lines: usize,
    pub visible_lines: usize,
}

impl Plane {
    /// Copies scanlines from a source pixel buffer into this plane (`plane_CopyPixels`).
    pub fn copy_pixels_from(&mut self, src_pixels: &[u8], src_pitch: usize, src_lines: usize) {
        let lines = self.visible_lines.min(self.lines).min(src_lines);
        let copy_width = self.visible_pitch.min(self.pitch).min(src_pitch);
        if lines == 0 || copy_width == 0 || self.pitch == 0 || src_pitch == 0 {
            return;
        }

        for y in 0..lines {
            let Some(src_start) = y.checked_mul(src_pitch) else {
                break;
            };
            if src_start >= src_pixels.len() {
                break;
            }
            let src_avail = (src_pixels.len() - src_start).min(copy_width);

            let Some(dst_start) = y.checked_mul(self.pitch) else {
                break;
            };
            if dst_start >= self.pixels.len() {
                break;
            }
            let dst_avail = (self.pixels.len() - dst_start).min(src_avail);
            self.pixels[dst_start..dst_start + dst_avail]
                .copy_from_slice(&src_pixels[src_start..src_start + dst_avail]);
        }
    }
}

/// Decoded video picture (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub plane: Plane,
    pub date: VlcTick,
    pub progressive: bool,
}

/// Resolves the VLC chroma FourCC from XWD header fields.
///
/// Mirrors the `pixmap_depth` / `bits_per_pixel` / `byte_order` switch in `Decode()` of
/// `modules/codec/xwd.c`.
pub fn resolve_chroma(pixmap_depth: u32, bits_per_pixel: u32, byte_order: u32) -> Option<VlcFourcc> {
    match pixmap_depth {
        8 => {
            if bits_per_pixel == 8 {
                Some(VLC_CODEC_RGB233)
            } else {
                None
            }
        }
        15 => {
            if bits_per_pixel == 16 {
                Some(if byte_order == XWD_LSB_FIRST {
                    VLC_CODEC_RGB555LE
                } else {
                    VLC_CODEC_RGB555BE
                })
            } else {
                None
            }
        }
        16 => {
            if bits_per_pixel == 16 {
                Some(if byte_order == XWD_LSB_FIRST {
                    VLC_CODEC_RGB565LE
                } else {
                    VLC_CODEC_RGB565BE
                })
            } else {
                None
            }
        }
        24 => match bits_per_pixel {
            32 => Some(VLC_CODEC_XRGB),
            24 => Some(VLC_CODEC_RGB24),
            _ => None,
        },
        32 => {
            if bits_per_pixel == 32 {
                Some(VLC_CODEC_ARGB)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// X Window Dump (`XWD `) video decoder mirroring `decoder_t` in `modules/codec/xwd.c`.
#[derive(Debug, Clone)]
pub struct XwdDecoder {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    queued_pictures: Vec<Picture>,
}

impl XwdDecoder {
    /// Opens the XWD decoder (`Open()` in `modules/codec/xwd.c`).
    pub fn open(fmt_in: EsFormat) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_XWD {
            return Err(VlcError::Generic(format!(
                "unsupported codec {} (expected {})",
                fmt_in.codec, VLC_CODEC_XWD
            )));
        }

        let mut fmt_out = fmt_in.clone();
        fmt_out.codec = VLC_CODEC_XRGB;

        Ok(Self {
            fmt_in,
            fmt_out,
            queued_pictures: Vec::new(),
        })
    }

    /// Decodes a single XWD frame into a `Picture`, returning an error if the block is dropped.
    pub fn decode_frame(&mut self, block: &VlcFrame) -> VlcResult<Picture> {
        if block.pts == VLC_TICK_INVALID {
            return Err(VlcError::InvalidArg(
                "undated XWD block (VLC_TICK_INVALID)".to_string(),
            ));
        }

        let hdr = XwdFileHeader::parse(&block.data)?;
        if usize::try_from(hdr.header_size).unwrap_or(0) < SZ_XWD_HEADER
            || hdr.file_version < XWD_FILE_VERSION
            || hdr.pixmap_format != XWD_PIXMAP_FORMAT_Z_PIXMAP
        {
            return Err(VlcError::InvalidArg(format!(
                "invalid XWD header: size={}, version={}, format={}",
                hdr.header_size, hdr.file_version, hdr.pixmap_format
            )));
        }

        let pixel_offset = hdr.pixel_data_offset()?;
        if pixel_offset > block.data.len() {
            return Err(VlcError::InvalidArg(format!(
                "truncated XWD header/colormap: offset {} > buffer {}",
                pixel_offset,
                block.data.len()
            )));
        }
        let pixel_payload = &block.data[pixel_offset..];

        let chroma = resolve_chroma(hdr.pixmap_depth, hdr.bits_per_pixel, hdr.byte_order)
            .ok_or_else(|| {
                VlcError::Unsupported(format!(
                    "unsupported XWD pixel layout: depth={}, bpp={}, byte_order={}",
                    hdr.pixmap_depth, hdr.bits_per_pixel, hdr.byte_order
                ))
            })?;

        self.fmt_out.codec = chroma;
        self.fmt_out.video.setup(
            chroma,
            hdr.pixmap_width,
            hdr.pixmap_height,
            hdr.pixmap_width,
            hdr.pixmap_height,
            self.fmt_in.video.sar_num,
            self.fmt_in.video.sar_den,
        );

        let pitch = usize::try_from(hdr.bytes_per_line)
            .map_err(|_| VlcError::InvalidArg("bytes_per_line overflows usize".to_string()))?;
        let lines = usize::try_from(self.fmt_out.video.height)
            .map_err(|_| VlcError::InvalidArg("height overflows usize".to_string()))?;
        let visible_lines = usize::try_from(self.fmt_out.video.visible_height)
            .map_err(|_| VlcError::InvalidArg("visible_height overflows usize".to_string()))?;

        let buf_len = pitch
            .checked_mul(lines)
            .ok_or_else(|| VlcError::NoMem)?;
        let mut plane = Plane {
            pixels: vec![0u8; buf_len],
            pitch,
            visible_pitch: pitch,
            lines,
            visible_lines,
        };
        plane.copy_pixels_from(pixel_payload, pitch, lines);

        Ok(Picture {
            format: self.fmt_out.video,
            plane,
            date: block.pts,
            progressive: true,
        })
    }

    /// Mirrors `Decode(decoder_t *dec, block_t *block)` in `modules/codec/xwd.c`.
    ///
    /// - `None` indicates drain (returns `DecodeStatus::Success` without queueing).
    /// - Invalid/unsupported blocks are dropped cleanly while returning `DecodeStatus::Success`.
    /// - Valid blocks queue the decoded `Picture` for retrieval via `take_pictures()`.
    pub fn decode(&mut self, block: Option<VlcFrame>) -> DecodeStatus {
        let Some(frame) = block else {
            return DecodeStatus::Success;
        };

        if let Ok(pic) = self.decode_frame(&frame) {
            self.queued_pictures.push(pic);
        }
        DecodeStatus::Success
    }

    /// Drains all pictures queued by `decode()`.
    pub fn take_pictures(&mut self) -> Vec<Picture> {
        std::mem::take(&mut self.queued_pictures)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_xwd_block(
        width: u32,
        height: u32,
        depth: u32,
        bpp: u32,
        byte_order: u32,
        ncolors: u32,
        pts: VlcTick,
    ) -> VlcFrame {
        let bytes_per_line = width * (bpp / 8);
        let hdr = XwdFileHeader {
            header_size: SZ_XWD_HEADER as u32,
            file_version: XWD_FILE_VERSION,
            pixmap_format: XWD_PIXMAP_FORMAT_Z_PIXMAP,
            pixmap_depth: depth,
            pixmap_width: width,
            pixmap_height: height,
            xoffset: 0,
            byte_order,
            bitmap_unit: 32,
            bitmap_bit_order: byte_order,
            bitmap_pad: 32,
            bits_per_pixel: bpp,
            bytes_per_line,
            visual_class: 4,
            red_mask: 0x00ff_0000,
            green_mask: 0x0000_ff00,
            blue_mask: 0x0000_00ff,
            bits_per_rgb: 8,
            colormap_entries: 0,
            ncolors,
            window_width: width,
            window_height: height,
            window_x: 0,
            window_y: 0,
            window_bdrwidth: 0,
        };

        let mut data = Vec::from(hdr.to_be_bytes());
        data.resize(SZ_XWD_HEADER + (ncolors as usize) * SZ_XWD_COLOR, 0xAA);
        let pixel_len = (bytes_per_line * height) as usize;
        for i in 0..pixel_len {
            data.push((i & 0xff) as u8);
        }

        let mut frame = VlcFrame::new(data);
        frame.pts = pts;
        frame
    }

    #[test]
    fn open_rejects_non_xwd_and_sets_xrgb_default() {
        let bad = EsFormat::new_video(VLC_CODEC_ARGB);
        assert!(XwdDecoder::open(bad).is_err());

        let mut good = EsFormat::new_video(VLC_CODEC_XWD);
        good.video.sar_num = 4;
        good.video.sar_den = 3;
        let dec = XwdDecoder::open(good).expect("XWD codec should open");
        assert_eq!(dec.fmt_out.codec, VLC_CODEC_XRGB);
        assert_eq!(dec.fmt_out.video.sar_num, 4);
        assert_eq!(dec.fmt_out.video.sar_den, 3);
    }

    #[test]
    fn resolve_chroma_matches_all_upstream_cases() {
        assert_eq!(resolve_chroma(8, 8, XWD_LSB_FIRST), Some(VLC_CODEC_RGB233));
        assert_eq!(resolve_chroma(8, 16, XWD_LSB_FIRST), None);
        assert_eq!(
            resolve_chroma(15, 16, XWD_LSB_FIRST),
            Some(VLC_CODEC_RGB555LE)
        );
        assert_eq!(
            resolve_chroma(15, 16, XWD_MSB_FIRST),
            Some(VLC_CODEC_RGB555BE)
        );
        assert_eq!(
            resolve_chroma(16, 16, XWD_LSB_FIRST),
            Some(VLC_CODEC_RGB565LE)
        );
        assert_eq!(
            resolve_chroma(16, 16, XWD_MSB_FIRST),
            Some(VLC_CODEC_RGB565BE)
        );
        assert_eq!(resolve_chroma(24, 32, XWD_LSB_FIRST), Some(VLC_CODEC_XRGB));
        assert_eq!(resolve_chroma(24, 24, XWD_MSB_FIRST), Some(VLC_CODEC_RGB24));
        assert_eq!(resolve_chroma(24, 16, XWD_LSB_FIRST), None);
        assert_eq!(resolve_chroma(32, 32, XWD_LSB_FIRST), Some(VLC_CODEC_ARGB));
        assert_eq!(resolve_chroma(1, 1, XWD_LSB_FIRST), None);
    }

    #[test]
    fn decode_valid_xwd_with_colormap_and_sar() {
        let mut fmt_in = EsFormat::new_video(VLC_CODEC_XWD);
        fmt_in.video.sar_num = 16;
        fmt_in.video.sar_den = 9;
        let mut dec = XwdDecoder::open(fmt_in).unwrap();

        let frame = make_xwd_block(4, 2, 24, 32, XWD_LSB_FIRST, 2, VLC_TICK_0 + 500);
        assert_eq!(dec.decode(Some(frame)), DecodeStatus::Success);
        let pics = dec.take_pictures();
        assert_eq!(pics.len(), 1);

        let pic = &pics[0];
        assert_eq!(pic.format.chroma, VLC_CODEC_XRGB);
        assert_eq!(pic.format.width, 4);
        assert_eq!(pic.format.height, 2);
        assert_eq!(pic.format.sar_num, 16);
        assert_eq!(pic.format.sar_den, 9);
        assert_eq!(pic.date, VLC_TICK_0 + 500);
        assert!(pic.progressive);
        assert_eq!(pic.plane.pitch, 16);
        assert_eq!(pic.plane.lines, 2);
        assert_eq!(pic.plane.pixels.len(), 32);
        assert_eq!(&pic.plane.pixels[0..4], &[0, 1, 2, 3]);
    }

    #[test]
    fn decode_drops_invalid_undated_and_drain_blocks() {
        let mut dec = XwdDecoder::open(EsFormat::new_video(VLC_CODEC_XWD)).unwrap();

        // Drain (None)
        assert_eq!(dec.decode(None), DecodeStatus::Success);
        assert!(dec.take_pictures().is_empty());

        // Undated block (VLC_TICK_INVALID)
        let undated = make_xwd_block(2, 2, 32, 32, XWD_LSB_FIRST, 0, VLC_TICK_INVALID);
        assert_eq!(dec.decode(Some(undated)), DecodeStatus::Success);
        assert!(dec.take_pictures().is_empty());

        // Truncated header
        let mut short = VlcFrame::new(vec![0u8; 50]);
        short.pts = VLC_TICK_0;
        assert_eq!(dec.decode(Some(short)), DecodeStatus::Success);
        assert!(dec.take_pictures().is_empty());

        // Non-ZPixmap format
        let mut xy_frame = make_xwd_block(2, 2, 32, 32, XWD_LSB_FIRST, 0, VLC_TICK_0);
        xy_frame.data[8..12].copy_from_slice(&XWD_PIXMAP_FORMAT_XY_PIXMAP.to_be_bytes());
        assert_eq!(dec.decode(Some(xy_frame)), DecodeStatus::Success);
        assert!(dec.take_pictures().is_empty());
    }
}
