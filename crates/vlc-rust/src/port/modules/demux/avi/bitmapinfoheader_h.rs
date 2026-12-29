//! Pure-Rust port of `videolan/vlc` `modules/demux/avi/bitmapinfoheader.h`.
//!
//! Upstream provenance:
//! - File: `modules/demux/avi/bitmapinfoheader.h` (BITMAPINFOHEADER handling)
//! - Copyright (C) 2001-2009 VLC authors and VideoLAN, 2018 VideoLabs
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Size in bytes of the standard `VLC_BITMAPINFOHEADER` structure (40 bytes).
pub const VLC_BITMAPINFOHEADER_SIZE: usize = 40;

/// Maximum number of entries in a `video_palette_t` (`VIDEO_PALETTE_COLORS_MAX`).
pub const VIDEO_PALETTE_COLORS_MAX: usize = 256;

/// `biCompression` constants (others are FourCC values).
pub const BI_RGB: u32 = 0x0000;
pub const BI_RLE8: u32 = 0x0001;
pub const BI_RLE4: u32 = 0x0002;
pub const BI_BITFIELDS: u32 = 0x0003;
pub const BI_JPEG: u32 = 0x0004;
pub const BI_PNG: u32 = 0x0005;
pub const BI_ALPHAFIELDS: u32 = 0x0006;
pub const BI_CMYK: u32 = 0x000B;
pub const BI_CMYKRLE8: u32 = 0x000C;
pub const BI_CMYKRLE4: u32 = 0x000D;

/// VLC FourCC constants referenced by `bitmapinfoheader.h`.
pub const VLC_CODEC_UNKNOWN: VlcFourcc = VlcFourcc::from_bytes(*b"undf");
pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_XBGR: VlcFourcc = VlcFourcc::from_bytes(*b"XBGR");
pub const VLC_CODEC_RGBX: VlcFourcc = VlcFourcc::from_bytes(*b"RGBX");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");
pub const VLC_CODEC_RGB565LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_BGR565LE: VlcFourcc = VlcFourcc::from_bytes(*b"BL16");
pub const VLC_CODEC_RGB555LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");
pub const VLC_CODEC_BGR555LE: VlcFourcc = VlcFourcc::from_bytes(*b"BL15");
pub const VLC_CODEC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
pub const VLC_CODEC_RGBP: VlcFourcc = VlcFourcc::from_bytes(*b"RGBP");
pub const VLC_CODEC_GREY: VlcFourcc = VlcFourcc::from_bytes(*b"GREY");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_MJPG: VlcFourcc = VlcFourcc::from_bytes(*b"MJPG");
pub const VLC_CODEC_XVID: VlcFourcc = VlcFourcc::from_bytes(*b"XVID");

/// Mapping entry between `BI_BITFIELDS` RGBA masks + bit depth and a VLC FourCC.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct BitmapRgbMask {
    pub codec: VlcFourcc,
    pub i_rmask: u32,
    pub i_gmask: u32,
    pub i_bmask: u32,
    pub i_amask: u32,
    pub depth: u8,
}

/// Known RGB bitfield masks (`bitmap_rgb_masks[]`).
pub const BITMAP_RGB_MASKS: [BitmapRgbMask; 14] = [
    BitmapRgbMask {
        codec: VLC_CODEC_XRGB,
        i_rmask: 0x00ff_0000,
        i_gmask: 0x0000_ff00,
        i_bmask: 0x0000_00ff,
        i_amask: 0x0000_0000,
        depth: 32,
    },
    BitmapRgbMask {
        codec: VLC_CODEC_XBGR,
        i_rmask: 0x0000_00ff,
        i_gmask: 0x0000_ff00,
        i_bmask: 0x00ff_0000,
        i_amask: 0x0000_0000,
        depth: 32,
    },
    BitmapRgbMask {
        codec: VLC_CODEC_RGBX,
        i_rmask: 0xff00_0000,
        i_gmask: 0x00ff_0000,
        i_bmask: 0x0000_ff00,
        i_amask: 0x0000_0000,
        depth: 32,
    },
    BitmapRgbMask {
        codec: VLC_CODEC_BGRX,
        i_rmask: 0x0000_ff00,
        i_gmask: 0x00ff_0000,
        i_bmask: 0xff00_0000,
        i_amask: 0x0000_0000,
        depth: 32,
    },
    BitmapRgbMask {
        codec: VLC_CODEC_ARGB,
        i_rmask: 0x00ff_0000,
        i_gmask: 0x0000_ff00,
        i_bmask: 0x0000_00ff,
        i_amask: 0xff00_0000,
        depth: 32,
    },
    BitmapRgbMask {
        codec: VLC_CODEC_ABGR,
        i_rmask: 0x0000_00ff,
        i_gmask: 0x0000_ff00,
        i_bmask: 0x00ff_0000,
        i_amask: 0xff00_0000,
        depth: 32,
    },
    BitmapRgbMask {
        codec: VLC_CODEC_RGBA,
        i_rmask: 0xff00_0000,
        i_gmask: 0x00ff_0000,
        i_bmask: 0x0000_ff00,
        i_amask: 0x0000_00ff,
        depth: 32,
    },
    BitmapRgbMask {
        codec: VLC_CODEC_BGRA,
        i_rmask: 0x0000_ff00,
        i_gmask: 0x00ff_0000,
        i_bmask: 0xff00_0000,
        i_amask: 0x0000_00ff,
        depth: 32,
    },
    BitmapRgbMask {
        codec: VLC_CODEC_RGB24,
        i_rmask: 0x00ff_0000,
        i_gmask: 0x0000_ff00,
        i_bmask: 0x0000_00ff,
        i_amask: 0x0000_0000,
        depth: 24,
    },
    BitmapRgbMask {
        codec: VLC_CODEC_BGR24,
        i_rmask: 0x0000_00ff,
        i_gmask: 0x0000_ff00,
        i_bmask: 0x00ff_0000,
        i_amask: 0x0000_0000,
        depth: 24,
    },
    BitmapRgbMask {
        codec: VLC_CODEC_RGB565LE,
        i_rmask: 0x0000_f800,
        i_gmask: 0x0000_07e0,
        i_bmask: 0x0000_001f,
        i_amask: 0x0000_0000,
        depth: 16,
    },
    BitmapRgbMask {
        codec: VLC_CODEC_BGR565LE,
        i_rmask: 0x0000_001f,
        i_gmask: 0x0000_07e0,
        i_bmask: 0x0000_f800,
        i_amask: 0x0000_0000,
        depth: 16,
    },
    BitmapRgbMask {
        codec: VLC_CODEC_RGB555LE,
        i_rmask: 0x0000_7c00,
        i_gmask: 0x0000_03e0,
        i_bmask: 0x0000_001f,
        i_amask: 0x0000_0000,
        depth: 15,
    },
    BitmapRgbMask {
        codec: VLC_CODEC_BGR555LE,
        i_rmask: 0x0000_001f,
        i_gmask: 0x0000_03e0,
        i_bmask: 0x0000_7c00,
        i_amask: 0x0000_0000,
        depth: 15,
    },
];

/// Packed `VLC_BITMAPINFOHEADER` (`include/vlc_codecs.h`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VlcBitmapInfoHeader {
    pub biSize: u32,
    pub biWidth: u32,
    pub biHeight: u32,
    pub biPlanes: u16,
    pub biBitCount: u16,
    pub biCompression: u32,
    pub biSizeImage: u32,
    pub biXPelsPerMeter: u32,
    pub biYPelsPerMeter: u32,
    pub biClrUsed: u32,
    pub biClrImportant: u32,
}

pub type VLC_BITMAPINFOHEADER = VlcBitmapInfoHeader;

impl VlcBitmapInfoHeader {
    /// Parses a 40-byte little-endian `BITMAPINFOHEADER` from `buf` and returns `(header, trailing_bytes)`.
    pub fn from_le_bytes(buf: &[u8]) -> VlcResult<(Self, &[u8])> {
        if buf.len() < VLC_BITMAPINFOHEADER_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "BITMAPINFOHEADER requires at least {} bytes, got {}",
                VLC_BITMAPINFOHEADER_SIZE,
                buf.len()
            )));
        }
        let bih = Self {
            biSize: read_le_u32(&buf[0..4]),
            biWidth: read_le_u32(&buf[4..8]),
            biHeight: read_le_u32(&buf[8..12]),
            biPlanes: read_le_u16(&buf[12..14]),
            biBitCount: read_le_u16(&buf[14..16]),
            biCompression: read_le_u32(&buf[16..20]),
            biSizeImage: read_le_u32(&buf[20..24]),
            biXPelsPerMeter: read_le_u32(&buf[24..28]),
            biYPelsPerMeter: read_le_u32(&buf[28..32]),
            biClrUsed: read_le_u32(&buf[32..36]),
            biClrImportant: read_le_u32(&buf[36..40]),
        };
        Ok((bih, &buf[VLC_BITMAPINFOHEADER_SIZE..]))
    }

    /// Serializes this `BITMAPINFOHEADER` to its 40-byte little-endian wire representation.
    pub fn to_le_bytes(&self) -> [u8; VLC_BITMAPINFOHEADER_SIZE] {
        let mut out = [0u8; VLC_BITMAPINFOHEADER_SIZE];
        out[0..4].copy_from_slice(&self.biSize.to_le_bytes());
        out[4..8].copy_from_slice(&self.biWidth.to_le_bytes());
        out[8..12].copy_from_slice(&self.biHeight.to_le_bytes());
        out[12..14].copy_from_slice(&self.biPlanes.to_le_bytes());
        out[14..16].copy_from_slice(&self.biBitCount.to_le_bytes());
        out[16..20].copy_from_slice(&self.biCompression.to_le_bytes());
        out[20..24].copy_from_slice(&self.biSizeImage.to_le_bytes());
        out[24..28].copy_from_slice(&self.biXPelsPerMeter.to_le_bytes());
        out[28..32].copy_from_slice(&self.biYPelsPerMeter.to_le_bytes());
        out[32..36].copy_from_slice(&self.biClrUsed.to_le_bytes());
        out[36..40].copy_from_slice(&self.biClrImportant.to_le_bytes());
        out
    }
}

/// Video palette (`video_palette_t` in `include/vlc_es.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoPalette {
    pub i_entries: usize,
    pub palette: [[u8; 4]; VIDEO_PALETTE_COLORS_MAX],
}

pub type video_palette_t = VideoPalette;

impl Default for VideoPalette {
    fn default() -> Self {
        Self {
            i_entries: 0,
            palette: [[0u8; 4]; VIDEO_PALETTE_COLORS_MAX],
        }
    }
}

/// Video format description (`video_format_t` in `include/vlc_es.h`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub p_palette: Option<Box<VideoPalette>>,
}

pub type video_format_t = VideoFormat;

/// Elementary stream format description (`es_format_t` in `include/vlc_es.h`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct EsFormat {
    pub i_cat: EsCategory,
    pub i_codec: VlcFourcc,
    pub i_original_fourcc: VlcFourcc,
    pub video: VideoFormat,
    pub extra: Vec<u8>,
}

pub type es_format_t = EsFormat;

impl EsFormat {
    /// Initializes an `EsFormat` for a given category and codec FourCC.
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            i_cat: cat,
            i_codec: codec,
            i_original_fourcc: VlcFourcc(0),
            video: VideoFormat {
                i_chroma: codec,
                ..VideoFormat::default()
            },
            extra: Vec::new(),
        }
    }
}

/// Properties derived while parsing a `BITMAPINFOHEADER` (`struct bitmapinfoheader_properties`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct bitmapinfoheader_properties {
    pub b_flipped: bool,
    pub i_stride: u32,
}

pub type BitmapInfoHeaderProperties = bitmapinfoheader_properties;

#[inline]
fn read_le_u16(bytes: &[u8]) -> u16 {
    u16::from_le_bytes([bytes[0], bytes[1]])
}

#[inline]
fn read_le_u32(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

/// Reduces a rational `(num, den)` by its GCD (and optional `i_max` bound), matching `vlc_ureduce`.
fn vlc_ureduce(i_num: u64, i_den: u64, i_max: u64) -> (u32, u32) {
    let mut num = i_num;
    let mut den = i_den;
    let mut a = num;
    let mut b = den;
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    if a != 0 {
        num /= a;
        den /= a;
    }
    if i_max > 0 && (num > i_max || den > i_max) {
        if num == 0 {
            return (0, 1);
        }
        if den == 0 {
            return (1, 0);
        }
        let scale = num.max(den);
        num = (num * i_max) / scale;
        den = (den * i_max) / scale;
    }
    (num as u32, den as u32)
}

/// Maps known AVI/video FourCC aliases to canonical VLC codec FourCCs (`vlc_fourcc_GetCodec`).
pub fn vlc_fourcc_get_codec(cat: EsCategory, fourcc: VlcFourcc) -> VlcFourcc {
    if cat != EsCategory::Video && cat != EsCategory::Unknown {
        return fourcc;
    }
    let bytes = fourcc.to_bytes();
    let canonical = match &bytes {
        b"XVID" | b"xvid" | b"XviD" | b"DIVX" | b"divx" | b"DX50" | b"dx50" | b"FMP4"
        | b"fmp4" | b"MP4S" | b"mp4s" | b"M4S2" | b"m4s2" | b"MP4V" | b"mp4v" => VLC_CODEC_MP4V,
        b"H264" | b"h264" | b"X264" | b"x264" | b"AVC1" | b"avc1" => VLC_CODEC_H264,
        b"MJPG" | b"mjpg" | b"dmb1" => VLC_CODEC_MJPG,
        _ => fourcc,
    };
    canonical
}

/// Returns the pixel byte size (`pixel_size`) for a known uncompressed chroma (`vlc_fourcc_GetChromaDescription`).
pub fn chroma_pixel_size(codec: VlcFourcc) -> Option<u16> {
    match codec {
        c if c == VLC_CODEC_XRGB
            || c == VLC_CODEC_XBGR
            || c == VLC_CODEC_RGBX
            || c == VLC_CODEC_BGRX
            || c == VLC_CODEC_ARGB
            || c == VLC_CODEC_ABGR
            || c == VLC_CODEC_RGBA
            || c == VLC_CODEC_BGRA
            || c == VlcFourcc::from_bytes(*b"RGA0")
            || c == VlcFourcc::from_bytes(*b"VUYA")
            || c == VlcFourcc::from_bytes(*b"VUYX")
            || c == VlcFourcc::from_bytes(*b"Y210")
            || c == VlcFourcc::from_bytes(*b"Y212")
            || c == VlcFourcc::from_bytes(*b"Y410") =>
        {
            Some(4)
        }
        c if c == VLC_CODEC_RGB24 || c == VLC_CODEC_BGR24 => Some(3),
        c if c == VLC_CODEC_RGB565LE
            || c == VLC_CODEC_BGR565LE
            || c == VLC_CODEC_RGB555LE
            || c == VLC_CODEC_BGR555LE
            || c == VlcFourcc::from_bytes(*b"RB16")
            || c == VlcFourcc::from_bytes(*b"BB16")
            || c == VlcFourcc::from_bytes(*b"RB15")
            || c == VlcFourcc::from_bytes(*b"BB15")
            || c == VlcFourcc::from_bytes(*b"YUY2")
            || c == VlcFourcc::from_bytes(*b"YVYU")
            || c == VlcFourcc::from_bytes(*b"UYVY")
            || c == VlcFourcc::from_bytes(*b"VYUY")
            || c == VlcFourcc::from_bytes(*b"yuv2")
            || c == VlcFourcc::from_bytes(*b"G0FL")
            || c == VlcFourcc::from_bytes(*b"G0FB")
            || c == VlcFourcc::from_bytes(*b"G2FL")
            || c == VlcFourcc::from_bytes(*b"G2FB")
            || c == VlcFourcc::from_bytes(*b"GRFL")
            || c == VlcFourcc::from_bytes(*b"GRFB") =>
        {
            Some(2)
        }
        c if c == VLC_CODEC_RGBP
            || c == VLC_CODEC_GREY
            || c == VLC_CODEC_I410
            || c == VlcFourcc::from_bytes(*b"YUVP")
            || c == VlcFourcc::from_bytes(*b"R332")
            || c == VlcFourcc::from_bytes(*b"RGB8")
            || c == VlcFourcc::from_bytes(*b"B233")
            || c == VlcFourcc::from_bytes(*b"I411")
            || c == VlcFourcc::from_bytes(*b"I420")
            || c == VlcFourcc::from_bytes(*b"YV12")
            || c == VlcFourcc::from_bytes(*b"NV12")
            || c == VlcFourcc::from_bytes(*b"NV21")
            || c == VlcFourcc::from_bytes(*b"I422")
            || c == VlcFourcc::from_bytes(*b"NV16")
            || c == VlcFourcc::from_bytes(*b"NV61")
            || c == VlcFourcc::from_bytes(*b"I440")
            || c == VlcFourcc::from_bytes(*b"I444")
            || c == VlcFourcc::from_bytes(*b"NV24")
            || c == VlcFourcc::from_bytes(*b"NV42")
            || c == VlcFourcc::from_bytes(*b"YUVA")
            || c == VlcFourcc::from_bytes(*b"I40A")
            || c == VlcFourcc::from_bytes(*b"I42A")
            || c == VlcFourcc::from_bytes(*b"v308")
            || c == VlcFourcc::from_bytes(*b"GBR8")
            || c == VlcFourcc::from_bytes(*b"GB08") =>
        {
            Some(1)
        }
        c if c == VlcFourcc::from_bytes(*b"RGA4") || c == VlcFourcc::from_bytes(*b"Y412") => {
            Some(8)
        }
        _ => None,
    }
}

/// Initializes `VideoFormat` dimensions, offsets, chroma, and reduced SAR (`video_format_Setup`).
pub fn video_format_Setup(
    p_fmt: &mut VideoFormat,
    i_chroma: VlcFourcc,
    i_width: u32,
    i_height: u32,
    i_visible_width: u32,
    i_visible_height: u32,
    i_sar_num: u32,
    i_sar_den: u32,
) {
    p_fmt.i_chroma = vlc_fourcc_get_codec(EsCategory::Video, i_chroma);
    p_fmt.i_width = i_width;
    p_fmt.i_visible_width = i_visible_width;
    p_fmt.i_height = i_height;
    p_fmt.i_visible_height = i_visible_height;
    p_fmt.i_x_offset = 0;
    p_fmt.i_y_offset = 0;
    let (num, den) = vlc_ureduce(i_sar_num as u64, i_sar_den as u64, 0);
    p_fmt.i_sar_num = num;
    p_fmt.i_sar_den = den;
}

/// Parses a `VLC_BITMAPINFOHEADER` and its trailing extradata bytes into `fmt` and `p_props`.
///
/// Mirrors upstream `ParseBitmapInfoHeader` in `modules/demux/avi/bitmapinfoheader.h`.
pub fn ParseBitmapInfoHeader(
    p_bih: &VlcBitmapInfoHeader,
    bihextra: &[u8],
    fmt: &mut EsFormat,
    p_props: &mut bitmapinfoheader_properties,
) -> VlcResult<()> {
    let i_bihextra = if bihextra.len() <= (i32::MAX as usize) - VLC_BITMAPINFOHEADER_SIZE {
        bihextra.len()
    } else {
        0
    };
    let p_bihextra = &bihextra[..i_bihextra];

    if p_bih.biCompression == BI_RGB || p_bih.biCompression == BI_BITFIELDS {
        let mut bi_compression = p_bih.biCompression;
        match p_bih.biBitCount {
            32 | 24 | 16 | 15 => {}
            9 => {
                fmt.i_codec = VLC_CODEC_I410;
                fmt.video.i_chroma = VLC_CODEC_I410;
            }
            8 => {
                let codec = if p_bih.biClrUsed != 0 {
                    VLC_CODEC_RGBP
                } else {
                    VLC_CODEC_GREY
                };
                fmt.i_codec = codec;
                fmt.video.i_chroma = codec;
            }
            _ => {
                if p_bih.biClrUsed < 8 {
                    fmt.i_codec = VLC_CODEC_RGBP;
                    fmt.video.i_chroma = VLC_CODEC_RGBP;
                }
            }
        }

        if p_bih.biCompression == BI_BITFIELDS {
            if i_bihextra >= 3 * 4 {
                let rmask = read_le_u32(&p_bihextra[0..4]);
                let gmask = read_le_u32(&p_bihextra[4..8]);
                let bmask = read_le_u32(&p_bihextra[8..12]);
                let amask = if i_bihextra >= 4 * 4 {
                    read_le_u32(&p_bihextra[12..16])
                } else {
                    0
                };

                let mut known_chroma = VlcFourcc(0);
                for entry in &BITMAP_RGB_MASKS {
                    if u16::from(entry.depth) == p_bih.biBitCount
                        && entry.i_rmask == rmask
                        && entry.i_gmask == gmask
                        && entry.i_bmask == bmask
                        && entry.i_amask == amask
                    {
                        known_chroma = entry.codec;
                        break;
                    }
                }

                if known_chroma.0 != 0 {
                    fmt.i_codec = known_chroma;
                    fmt.video.i_chroma = known_chroma;
                } else {
                    return Err(VlcError::Unsupported(format!(
                        "unsupported BI_BITFIELDS masks: depth={}, R={:#x} G={:#x} B={:#x} A={:#x}",
                        p_bih.biBitCount, rmask, gmask, bmask, amask
                    )));
                }
            } else {
                // Bogus mask size; assume BI_RGB positions.
                bi_compression = BI_RGB;
            }
        } else if fmt.i_codec == VLC_CODEC_RGBP {
            // The palette is not included in biSize, and comes directly after BITMAPINFOHEADER.
            let entries = (i_bihextra / 4).min(VIDEO_PALETTE_COLORS_MAX);
            let mut pal = Box::new(VideoPalette::default());
            pal.i_entries = entries;
            for k in 0..entries {
                pal.palette[k][0] = p_bihextra[4 * k];
                pal.palette[k][1] = p_bihextra[4 * k + 1];
                pal.palette[k][2] = p_bihextra[4 * k + 2];
                pal.palette[k][3] = 0xFF;
            }
            fmt.video.p_palette = Some(pal);
        }

        if bi_compression == BI_RGB {
            let bi_rgb_chroma = match p_bih.biBitCount {
                32 => VLC_CODEC_XBGR,
                24 => VLC_CODEC_BGR24,
                16 => VLC_CODEC_BGR565LE,
                15 => VLC_CODEC_BGR555LE,
                _ => {
                    return Err(VlcError::InvalidArg(format!(
                        "unsupported BI_RGB biBitCount={}",
                        p_bih.biBitCount
                    )));
                }
            };
            fmt.i_codec = bi_rgb_chroma;
            fmt.video.i_chroma = bi_rgb_chroma;
        }

        p_props.i_stride = p_bih.biWidth.wrapping_mul(u32::from(p_bih.biBitCount >> 3));
        // RGB DIBs are coded bottom-to-top unless biHeight is negative (in two's complement).
        if p_bih.biHeight <= i32::MAX as u32 {
            p_props.b_flipped = true;
        }
    } else {
        // Compressed codecs
        fmt.i_codec = vlc_fourcc_get_codec(EsCategory::Video, VlcFourcc(p_bih.biCompression));
        if i_bihextra > 0 {
            fmt.extra = p_bihextra.to_vec();
        }
    }

    let sar_num = fmt.video.i_sar_num;
    let sar_den = fmt.video.i_sar_den;
    video_format_Setup(
        &mut fmt.video,
        fmt.i_codec,
        p_bih.biWidth,
        p_bih.biHeight,
        p_bih.biWidth,
        p_bih.biHeight,
        sar_num,
        sar_den,
    );

    // Uncompressed Bitmap or YUV/compressed must have positive height.
    if fmt.video.i_height > i32::MAX as u32 {
        let positive_height = p_bih.biHeight.wrapping_neg();
        fmt.video.i_visible_height = positive_height;
        fmt.video.i_height = positive_height;
    }

    Ok(())
}

/// Convenience wrapper that parses a raw byte slice containing `BITMAPINFOHEADER` + trailing data.
pub fn parse_bitmap_info_header_bytes(
    raw: &[u8],
    fmt: &mut EsFormat,
    props: &mut BitmapInfoHeaderProperties,
) -> VlcResult<()> {
    let (bih, extra) = VlcBitmapInfoHeader::from_le_bytes(raw)?;
    ParseBitmapInfoHeader(&bih, extra, fmt, props)
}

/// Builds a `VLC_BITMAPINFOHEADER` and trailing palette/bitfields/extradata buffer from `fmt`.
///
/// Mirrors upstream `CreateBitmapInfoHeader` in `modules/demux/avi/bitmapinfoheader.h`.
pub fn CreateBitmapInfoHeader(
    fmt: &EsFormat,
) -> VlcResult<(VlcBitmapInfoHeader, Vec<u8>)> {
    let bi_bit_count = chroma_pixel_size(fmt.i_codec)
        .map(|s| s.saturating_mul(8))
        .unwrap_or(0);

    let mut b_has_alpha = false;
    let bi_compression = match fmt.i_codec {
        c if c == VLC_CODEC_XRGB
            || c == VLC_CODEC_BGR24
            || c == VLC_CODEC_BGR565LE
            || c == VLC_CODEC_BGR555LE
            || c == VLC_CODEC_RGBP
            || c == VLC_CODEC_GREY =>
        {
            BI_RGB
        }
        c if c == VLC_CODEC_BGRX || c == VLC_CODEC_XBGR || c == VLC_CODEC_RGBX => BI_BITFIELDS,
        c if c == VLC_CODEC_BGRA
            || c == VLC_CODEC_RGBA
            || c == VLC_CODEC_ARGB
            || c == VLC_CODEC_ABGR =>
        {
            b_has_alpha = true;
            BI_BITFIELDS
        }
        c if c == VLC_CODEC_RGB24 => {
            return Err(VlcError::InvalidArg(
                "RGB24 cannot be encoded directly into BITMAPINFOHEADER".into(),
            ));
        }
        c if c == VLC_CODEC_MP4V => VLC_CODEC_XVID.0,
        _ => {
            if fmt.i_original_fourcc.0 != 0 {
                fmt.i_original_fourcc.0
            } else {
                fmt.i_codec.0
            }
        }
    };

    let mut i_bih_extra: usize = 0;
    let mut i_bmi_colors: usize = 0;
    if bi_compression == BI_BITFIELDS {
        i_bmi_colors = if b_has_alpha { 16 } else { 12 };
    } else if fmt.i_codec == VLC_CODEC_RGBP {
        i_bmi_colors = fmt
            .video
            .p_palette
            .as_ref()
            .map(|p| p.i_entries.min(VIDEO_PALETTE_COLORS_MAX) * 4)
            .unwrap_or(0);
    } else {
        i_bih_extra = fmt.extra.len();
    }

    let total = i_bih_extra + i_bmi_colors;
    let mut bih_extra = vec![0u8; total];
    let mut bi_clr_used: u32 = 0;

    if bi_compression == BI_BITFIELDS {
        let entry = BITMAP_RGB_MASKS
            .iter()
            .find(|m| m.codec == fmt.i_codec)
            .ok_or_else(|| {
                VlcError::Unsupported(format!(
                    "missing bitfield mask for codec {}",
                    fmt.i_codec
                ))
            })?;
        bih_extra[0..4].copy_from_slice(&entry.i_rmask.to_le_bytes());
        bih_extra[4..8].copy_from_slice(&entry.i_gmask.to_le_bytes());
        bih_extra[8..12].copy_from_slice(&entry.i_bmask.to_le_bytes());
        if b_has_alpha {
            bih_extra[12..16].copy_from_slice(&entry.i_amask.to_le_bytes());
        }
    } else if fmt.i_codec == VLC_CODEC_RGBP {
        // Safely serialize palette entries (avoiding the upstream C `i < 3; i++` loop typo).
        if let Some(ref pal) = fmt.video.p_palette {
            let entries = pal.i_entries.min(VIDEO_PALETTE_COLORS_MAX);
            for i in 0..entries {
                for j in 0..3 {
                    bih_extra[i * 4 + j] = pal.palette[i][j];
                }
                bih_extra[i * 4 + 3] = 0;
            }
            bi_clr_used = entries as u32;
        }
    } else if !fmt.extra.is_empty() {
        bih_extra[..i_bih_extra].copy_from_slice(&fmt.extra);
    }

    let bih = VlcBitmapInfoHeader {
        biSize: (VLC_BITMAPINFOHEADER_SIZE + i_bih_extra) as u32,
        biWidth: fmt.video.i_visible_width,
        biHeight: fmt.video.i_visible_height,
        biPlanes: 1,
        biBitCount: bi_bit_count,
        biCompression: bi_compression,
        biSizeImage: 0,
        biXPelsPerMeter: 0,
        biYPelsPerMeter: 0,
        biClrUsed: bi_clr_used,
        biClrImportant: 0,
    };

    Ok((bih, bih_extra))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_rgb_bottom_up_and_top_down() {
        let mut bih = VlcBitmapInfoHeader {
            biSize: VLC_BITMAPINFOHEADER_SIZE as u32,
            biWidth: 640,
            biHeight: 480,
            biPlanes: 1,
            biBitCount: 24,
            biCompression: BI_RGB,
            ..VlcBitmapInfoHeader::default()
        };
        let mut fmt = EsFormat::init(EsCategory::Video, VLC_CODEC_UNKNOWN);
        let mut props = BitmapInfoHeaderProperties::default();

        ParseBitmapInfoHeader(&bih, &[], &mut fmt, &mut props).unwrap();
        assert_eq!(fmt.i_codec, VLC_CODEC_BGR24);
        assert_eq!(fmt.video.i_chroma, VLC_CODEC_BGR24);
        assert_eq!(fmt.video.i_width, 640);
        assert_eq!(fmt.video.i_height, 480);
        assert!(props.b_flipped);
        assert_eq!(props.i_stride, 640 * 3);

        // Negative biHeight means top-down DIB (not flipped), normalized to positive height.
        bih.biHeight = (-480i32) as u32;
        let mut fmt_top = EsFormat::init(EsCategory::Video, VLC_CODEC_UNKNOWN);
        let mut props_top = BitmapInfoHeaderProperties::default();
        ParseBitmapInfoHeader(&bih, &[], &mut fmt_top, &mut props_top).unwrap();
        assert!(!props_top.b_flipped);
        assert_eq!(fmt_top.video.i_height, 480);
        assert_eq!(fmt_top.video.i_visible_height, 480);
    }

    #[test]
    fn parse_bitfields_rgba_and_reject_unknown_masks() {
        let bih = VlcBitmapInfoHeader {
            biSize: VLC_BITMAPINFOHEADER_SIZE as u32,
            biWidth: 320,
            biHeight: 240,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_BITFIELDS,
            ..VlcBitmapInfoHeader::default()
        };
        let mut masks = Vec::new();
        masks.extend_from_slice(&0x00ff_0000u32.to_le_bytes());
        masks.extend_from_slice(&0x0000_ff00u32.to_le_bytes());
        masks.extend_from_slice(&0x0000_00ffu32.to_le_bytes());
        masks.extend_from_slice(&0xff00_0000u32.to_le_bytes());

        let mut fmt = EsFormat::init(EsCategory::Video, VLC_CODEC_UNKNOWN);
        let mut props = BitmapInfoHeaderProperties::default();
        ParseBitmapInfoHeader(&bih, &masks, &mut fmt, &mut props).unwrap();
        assert_eq!(fmt.i_codec, VLC_CODEC_ARGB);
        assert_eq!(props.i_stride, 320 * 4);

        let bad_masks = [0u8; 16];
        let mut fmt_bad = EsFormat::init(EsCategory::Video, VLC_CODEC_UNKNOWN);
        let mut props_bad = BitmapInfoHeaderProperties::default();
        let err = ParseBitmapInfoHeader(&bih, &bad_masks, &mut fmt_bad, &mut props_bad).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
    }

    #[test]
    fn create_and_roundtrip_bitfields_and_compressed_bih() {
        let mut fmt = EsFormat::init(EsCategory::Video, VLC_CODEC_BGRA);
        fmt.video.i_visible_width = 1920;
        fmt.video.i_visible_height = 1080;

        let (bih, extra) = CreateBitmapInfoHeader(&fmt).unwrap();
        assert_eq!(bih.biCompression, BI_BITFIELDS);
        assert_eq!(bih.biBitCount, 32);
        assert_eq!(bih.biSize, VLC_BITMAPINFOHEADER_SIZE as u32);
        assert_eq!(extra.len(), 16);

        let mut wire = bih.to_le_bytes().to_vec();
        wire.extend_from_slice(&extra);

        let mut parsed_fmt = EsFormat::init(EsCategory::Video, VLC_CODEC_UNKNOWN);
        let mut props = BitmapInfoHeaderProperties::default();
        parse_bitmap_info_header_bytes(&wire, &mut parsed_fmt, &mut props).unwrap();
        assert_eq!(parsed_fmt.i_codec, VLC_CODEC_BGRA);
        assert_eq!(parsed_fmt.video.i_width, 1920);
        assert_eq!(parsed_fmt.video.i_height, 1080);

        // RGB24 is explicitly rejected by CreateBitmapInfoHeader.
        let rgb24 = EsFormat::init(EsCategory::Video, VLC_CODEC_RGB24);
        assert!(matches!(
            CreateBitmapInfoHeader(&rgb24),
            Err(VlcError::InvalidArg(_))
        ));

        // MP4V maps to XVID and preserves extradata.
        let mut mp4v = EsFormat::init(EsCategory::Video, VLC_CODEC_MP4V);
        mp4v.video.i_visible_width = 1280;
        mp4v.video.i_visible_height = 720;
        mp4v.extra = vec![0x00, 0x00, 0x01, 0xb0];
        let (mp4v_bih, mp4v_extra) = CreateBitmapInfoHeader(&mp4v).unwrap();
        assert_eq!(mp4v_bih.biCompression, VLC_CODEC_XVID.0);
        assert_eq!(mp4v_bih.biSize, (VLC_BITMAPINFOHEADER_SIZE + 4) as u32);
        assert_eq!(mp4v_extra, vec![0x00, 0x00, 0x01, 0xb0]);
    }
}
