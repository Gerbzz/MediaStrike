//! Pure-Rust port of `videolan/vlc` `modules/codec/png.c` (PNG decoder & encoder).
//!
//! Upstream source: `videolan/vlc` — `modules/codec/png.c`
//! Copyright (C) 1999-2001 VLC authors and VideoLAN
//! Authors: Gildas Bazin <gbazin@videolan.org>
//!
//! License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//! GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! This self-contained pure-Rust implementation preserves the VLC PNG decoder/encoder
//! module descriptor, format negotiation, EXIF/XMP orientation metadata handling,
//! ICC profile (`iCCP`) ancillary attachment, block I/O callbacks, and error tracking,
//! paired with a safe pure-Rust PNG + zlib/DEFLATE codec (no `unsafe` or C `libpng` FFI).

use crate::prelude::*;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

// ---------------------------------------------------------------------------
// VLC codec / frame / ancillary constants mirrored from VLC headers & png.c
// ---------------------------------------------------------------------------

/// `VLC_CODEC_PNG` (`VLC_FOURCC('p','n','g',' ')`)
pub const VLC_CODEC_PNG: VlcFourcc = VlcFourcc::from_bytes(*b"png ");
/// `VLC_FOURCC('M','P','N','G')`
pub const VLC_CODEC_MPNG: VlcFourcc = VlcFourcc::from_bytes(*b"MPNG");
/// `VLC_CODEC_RGBA` (`VLC_FOURCC('R','G','B','A')`)
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
/// `VLC_CODEC_RGB24` (`VLC_FOURCC('R','V','2','4')`)
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");

/// `VLC_FRAME_FLAG_CORRUPTED` / `BLOCK_FLAG_CORRUPTED` (`0x0400`)
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// `VLCDEC_SUCCESS` (`0`)
pub const VLCDEC_SUCCESS: i32 = 0;

/// `VLC_ANCILLARY_ID_ICC`
pub const VLC_ANCILLARY_ID_ICC: VlcFourcc = VlcFourcc::from_bytes(*b"iCCP");

/// PNG 8-byte magic signature.
pub const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// PNG color types (`png.h`).
pub const PNG_COLOR_TYPE_GRAY: u8 = 0;
pub const PNG_COLOR_TYPE_RGB: u8 = 2;
pub const PNG_COLOR_TYPE_PALETTE: u8 = 3;
pub const PNG_COLOR_TYPE_GRAY_ALPHA: u8 = 4;
pub const PNG_COLOR_TYPE_RGBA: u8 = 6;
pub const PNG_COLOR_MASK_PALETTE: u8 = 1;
pub const PNG_COLOR_MASK_COLOR: u8 = 2;
pub const PNG_COLOR_MASK_ALPHA: u8 = 4;

/// PNG interlace / compression / filter constants (`png.h`).
pub const PNG_INTERLACE_NONE: u8 = 0;
pub const PNG_INTERLACE_ADAM7: u8 = 1;
pub const PNG_COMPRESSION_TYPE_DEFAULT: u8 = 0;
pub const PNG_COMPRESSION_TYPE_BASE: u8 = 0;
pub const PNG_FILTER_TYPE_DEFAULT: u8 = 0;
pub const PNG_NO_FILTERS: u8 = 0x00;

/// `PNG_ITXT_COMPRESSION_NONE`
pub const PNG_ITXT_COMPRESSION_NONE: i32 = 0;

/// Module version string used in XMP packet `x:xmptk`.
pub const VLC_VERSION_STR: &str = "4.0.0-dev";

/// Upstream module descriptor metadata (`vlc_module_begin` .. `vlc_module_end`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PngModuleDescriptor {
    pub subcategory: &'static str,
    pub shortcut: &'static str,
    pub decoder_description: &'static str,
    pub decoder_capability: &'static str,
    pub decoder_score: i32,
    pub video_encoder_description: &'static str,
    pub video_encoder_capability: &'static str,
    pub video_encoder_score: i32,
    pub image_encoder_description: &'static str,
    pub image_encoder_capability: &'static str,
    pub image_encoder_score: i32,
}

pub const PNG_MODULE_DESCRIPTOR: PngModuleDescriptor = PngModuleDescriptor {
    subcategory: "SUBCAT_INPUT_VCODEC",
    shortcut: "png",
    decoder_description: "PNG video decoder",
    decoder_capability: "video decoder",
    decoder_score: 1000,
    video_encoder_description: "PNG video encoder",
    video_encoder_capability: "video encoder",
    video_encoder_score: 1000,
    image_encoder_description: "PNG image encoder",
    image_encoder_capability: "image encoder",
    image_encoder_score: 1000,
};

// ---------------------------------------------------------------------------
// Video format / colorimetry / orientation / picture types
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TransferFunc {
    #[default]
    Undef,
    Srgb,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorSpace {
    #[default]
    Undef,
    Srgb,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorPrimaries {
    #[default]
    Undef,
    Srgb,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// Picture orientation (`video_orientation_t` from `include/vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoOrientation {
    #[default]
    TopLeft = 0,
    TopRight = 1,
    BottomLeft = 2,
    BottomRight = 3,
    LeftTop = 4,
    LeftBottom = 5,
    RightTop = 6,
    RightBottom = 7,
}

impl VideoOrientation {
    /// Port of `ORIENT_FROM_EXIF(exif)` (`((0x57642310U >> (4 * ((exif) - 1))) & 7)`).
    pub const fn from_exif(exif: u8) -> Self {
        if exif < 1 || exif > 8 {
            return Self::TopLeft;
        }
        let code = (0x5764_2310u32 >> (4 * ((exif - 1) as u32))) & 7;
        match code {
            0 => Self::TopLeft,
            1 => Self::TopRight,
            2 => Self::BottomLeft,
            3 => Self::BottomRight,
            4 => Self::LeftTop,
            5 => Self::LeftBottom,
            6 => Self::RightTop,
            7 => Self::RightBottom,
            _ => Self::TopLeft,
        }
    }

    /// Port of `ORIENT_TO_EXIF(orient)` (`((0x76853421U >> (4 * (orient))) & 15)`).
    pub const fn to_exif(self) -> u8 {
        ((0x7685_3421u32 >> (4 * (self as u32))) & 15) as u8
    }
}

/// Video elementary stream format (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
    pub transfer: TransferFunc,
    pub space: ColorSpace,
    pub primaries: ColorPrimaries,
    pub color_range: ColorRange,
    pub orientation: VideoOrientation,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            sar: VlcRational::new(1, 1),
            transfer: TransferFunc::Undef,
            space: ColorSpace::Undef,
            primaries: ColorPrimaries::Undef,
            color_range: ColorRange::Undef,
            orientation: VideoOrientation::TopLeft,
        }
    }
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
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

/// Ancillary data attached to a decoded picture (`vlc_ancillary_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureAncillary {
    pub id: VlcFourcc,
    pub data: Vec<u8>,
}

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_pitch: usize,
    pub lines: usize,
    pub visible_lines: usize,
}

/// Decoded or input video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub plane: Plane,
    pub date: VlcTick,
    pub progressive: bool,
    pub ancillaries: Vec<PictureAncillary>,
}

impl Picture {
    /// Allocates a packed picture buffer for `RGBA` (4 bpp) or `RGB24` (3 bpp).
    pub fn new_packed(format: VideoFormat, codec: VlcFourcc) -> VlcResult<Self> {
        let bpp: usize = if codec == VLC_CODEC_RGBA {
            4
        } else if codec == VLC_CODEC_RGB24 {
            3
        } else {
            return Err(VlcError::Unsupported(format!("unsupported pixel codec {codec}")));
        };
        let w = format.width as usize;
        let h = format.height as usize;
        let pitch = w.checked_mul(bpp).ok_or(VlcError::NoMem)?;
        let size = pitch.checked_mul(h).ok_or(VlcError::NoMem)?;
        let mut fmt = format;
        fmt.chroma = codec;
        let visible_pitch = (fmt.visible_width as usize).saturating_mul(bpp);
        let visible_lines = fmt.visible_height as usize;
        Ok(Self {
            format: fmt,
            plane: Plane {
                pixels: vec![0u8; size],
                pitch,
                visible_pitch,
                lines: h,
                visible_lines,
            },
            date: VLC_TICK_INVALID,
            progressive: false,
            ancillaries: Vec::new(),
        })
    }

    /// Attaches an ancillary blob (e.g., `VLC_ANCILLARY_ID_ICC`).
    pub fn attach_ancillary(&mut self, id: VlcFourcc, data: Vec<u8>) {
        self.ancillaries.push(PictureAncillary { id, data });
    }

    /// Returns the ICC profile ancillary bytes if present.
    pub fn icc_profile(&self) -> Option<&[u8]> {
        self.ancillaries
            .iter()
            .find(|a| a.id == VLC_ANCILLARY_ID_ICC)
            .map(|a| a.data.as_slice())
    }
}

// ---------------------------------------------------------------------------
// PNG common / decoder / encoder state (`png_sys_t`, `decoder_sys_t`, `encoder_sys_t`)
// ---------------------------------------------------------------------------

/// Common descriptor members (`PNG_SYS_COMMON_MEMBERS` / `png_sys_t`).
#[derive(Debug, Clone, Default)]
pub struct PngSys {
    pub b_error: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

/// Decoder descriptor (`decoder_sys_t`).
#[derive(Debug, Clone, Default)]
pub struct DecoderSys {
    pub common: PngSys,
}

/// Encoder descriptor (`encoder_sys_t`).
#[derive(Debug, Clone, Default)]
pub struct EncoderSys {
    pub common: PngSys,
    pub blocksize: usize,
}

/// Port of `user_error`.
pub fn user_error(sys: &mut PngSys, error_msg: &str) {
    sys.b_error = true;
    sys.errors.push(error_msg.to_owned());
}

/// Port of `user_warning`.
pub fn user_warning(sys: &mut PngSys, warning_msg: &str) {
    sys.warnings.push(warning_msg.to_owned());
}

// ---------------------------------------------------------------------------
// Block I/O callbacks (`user_read`, `user_write`, `user_flush`)
// ---------------------------------------------------------------------------

/// Cursor reader over a compressed input block (`user_read` state).
#[derive(Debug, Clone)]
pub struct BlockReader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> BlockReader<'a> {
    pub const fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    pub const fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    /// Port of `user_read(p_png, data, i_length)`.
    pub fn user_read(&mut self, out: &mut [u8]) -> VlcResult<()> {
        if out.len() > self.remaining() {
            return Err(VlcError::Io("not enough data".to_owned()));
        }
        let end = self.pos + out.len();
        out.copy_from_slice(&self.buf[self.pos..end]);
        self.pos = end;
        Ok(())
    }
}

/// Cursor writer into a preallocated output block (`user_write` / `user_flush` state).
#[derive(Debug)]
pub struct BlockWriter<'a> {
    buf: &'a mut [u8],
    pos: usize,
}

impl<'a> BlockWriter<'a> {
    pub fn new(buf: &'a mut [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    pub fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    pub fn written(&self) -> usize {
        self.pos
    }

    /// Port of `user_write(p_png, data, i_length)`.
    pub fn user_write(&mut self, data: &[u8]) -> VlcResult<()> {
        let rem = self.remaining();
        if data.len() > rem {
            return Err(VlcError::Io(format!(
                "block size {} too small for {} encoded bytes",
                rem,
                data.len()
            )));
        }
        let end = self.pos + data.len();
        self.buf[self.pos..end].copy_from_slice(data);
        self.pos = end;
        Ok(())
    }

    /// Port of `user_flush(p_png)` (no-op).
    pub fn user_flush(&mut self) {}
}

// ---------------------------------------------------------------------------
// Text / XMP orientation chunk helpers (`process_text_chunk`, `make_xmp_packet`)
// ---------------------------------------------------------------------------

/// Representation of a PNG `text` / `iTXt` chunk (`png_text`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PngTextChunk {
    pub compression: i32,
    pub key: String,
    pub text: String,
    pub itxt_length: usize,
    pub lang: Option<String>,
    pub lang_key: Option<String>,
}

/// Port of `process_text_chunk(decoder_t *p_dec, const png_textp chunk)`.
///
/// Extracts `<tiff:Orientation>N</tiff:Orientation>` (or `...:Orientation>N`)
/// from an uncompressed `XML:com.adobe.xmp` `iTXt` chunk and updates
/// `fmt_out.video.orientation`.
pub fn process_text_chunk(fmt_out: &mut EsFormat, chunk: &PngTextChunk) {
    if chunk.compression != PNG_ITXT_COMPRESSION_NONE
        || !chunk.key.as_bytes().starts_with(b"XML:com.adobe.xmp")
        || chunk.itxt_length < 20
    {
        return;
    }

    let limit = chunk.itxt_length.min(chunk.text.len());
    let slice = &chunk.text.as_bytes()[..limit];
    let needle = b":Orientation>";
    if let Some(pos) = slice.windows(needle.len()).position(|w| w == needle) {
        if pos > 14 && pos + needle.len() < slice.len() {
            let digit = slice[pos + needle.len()];
            if digit.is_ascii_digit() {
                fmt_out.video.orientation = VideoOrientation::from_exif(digit - b'0');
            }
        }
    }
}

/// Deterministic/caller-supplied ID variant of `make_xmp_packet`.
pub fn make_xmp_packet_with_id(fmt: &VideoFormat, id: [u8; 8]) -> VlcResult<PngTextChunk> {
    let id_str = std::str::from_utf8(&id)
        .map_err(|_| VlcError::InvalidArg("non-UTF8 XMP packet id".to_owned()))?;
    let exif_orient = fmt.orientation.to_exif();
    let text = format!(
        "<?xpacket begin='\u{FEFF}' id='{id_str}'?>\
         <x:xmpmeta xmlns:x='adobe:ns:meta/' x:xmptk='VLC {VLC_VERSION_STR}'>\
         <rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>\
         <rdf:Description rdf:about='' xmlns:tiff='http://ns.adobe.com/tiff/1.0/'>\
         <tiff:Orientation>{exif_orient}</tiff:Orientation>\
         </rdf:Description>\
         </rdf:RDF>\
         </x:xmpmeta>\
         <?xpacket end='r'?>"
    );
    let itxt_length = text.len();
    if itxt_length == 0 {
        return Err(VlcError::Generic("empty XMP packet".to_owned()));
    }
    Ok(PngTextChunk {
        compression: PNG_ITXT_COMPRESSION_NONE,
        key: "XML:com.adobe.xmp".to_owned(),
        text,
        itxt_length,
        lang: None,
        lang_key: None,
    })
}

/// Port of `make_xmp_packet(const video_format_t *fmt, png_textp chunk)`.
///
/// Generates an 8-letter uppercase random packet ID (`A..=Z`) using `std`'s
/// `RandomState` hasher (avoiding any external RNG crate) and formats the
/// Adobe XMP packet containing `<tiff:Orientation>`.
pub fn make_xmp_packet(fmt: &VideoFormat) -> VlcResult<PngTextChunk> {
    let mut id = [b'A'; 8];
    let rs = RandomState::new();
    let mut h = rs.build_hasher();
    h.write_u8(fmt.orientation as u8);
    h.write_u32(fmt.visible_width);
    h.write_u32(fmt.visible_height);
    let mut seed = h.finish();
    for slot in &mut id {
        *slot = ((seed % 26) as u8) + b'A';
        seed = seed.rotate_right(5) ^ 0x9E37_79B9_7F4A_7C15;
    }
    make_xmp_packet_with_id(fmt, id)
}

// ---------------------------------------------------------------------------
// PNG Decoder & Encoder public VLC entry points
// ---------------------------------------------------------------------------

/// Port of `decoder_t` + `decoder_sys_t` state for PNG decoding.
#[derive(Debug, Clone)]
pub struct PngDecoder {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub sys: DecoderSys,
    pub queued: Vec<Picture>,
}

impl PngDecoder {
    /// Port of `OpenDecoder(vlc_object_t *p_this)`.
    pub fn open(fmt_in: EsFormat) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_PNG && fmt_in.codec != VLC_CODEC_MPNG {
            return Err(VlcError::Generic(format!(
                "unsupported input codec {}",
                fmt_in.codec
            )));
        }

        let mut fmt_out = EsFormat::new_video(VLC_CODEC_RGBA);
        fmt_out.video.transfer = TransferFunc::Srgb;
        fmt_out.video.space = ColorSpace::Srgb;
        fmt_out.video.primaries = ColorPrimaries::Srgb;
        fmt_out.video.color_range = ColorRange::Full;

        Ok(Self {
            fmt_in,
            fmt_out,
            sys: DecoderSys::default(),
            queued: Vec::new(),
        })
    }

    /// Port of `DecodeBlock(decoder_t *p_dec, block_t *p_block)`.
    ///
    /// Returns `VLCDEC_SUCCESS` (`0`) just like upstream `png.c` (including when
    /// `block` is `None`, corrupted, or encounters a decode error, recording any
    /// error diagnostic in `self.sys.common` and releasing the input block).
    pub fn decode_block(&mut self, block: Option<VlcFrame>) -> i32 {
        let Some(p_block) = block else {
            // No drain.
            return VLCDEC_SUCCESS;
        };

        self.sys.common.b_error = false;

        if (p_block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            return VLCDEC_SUCCESS;
        }

        match self.decode_frame_inner(&p_block) {
            Ok(pic) => {
                self.queued.push(pic);
            }
            Err(err) => {
                user_error(&mut self.sys.common, &err.to_string());
            }
        }

        VLCDEC_SUCCESS
    }

    fn decode_frame_inner(&mut self, block: &VlcFrame) -> VlcResult<Picture> {
        let parsed = parse_png_chunks(&block.data)?;

        self.fmt_out.codec = VLC_CODEC_RGBA;
        self.fmt_out.video.width = parsed.ihdr.width;
        self.fmt_out.video.height = parsed.ihdr.height;
        self.fmt_out.video.visible_width = parsed.ihdr.width;
        self.fmt_out.video.visible_height = parsed.ihdr.height;
        self.fmt_out.video.sar = VlcRational::new(1, 1);

        for text_chunk in &parsed.texts {
            process_text_chunk(&mut self.fmt_out, text_chunk);
        }

        let has_alpha = (parsed.ihdr.color_type & PNG_COLOR_MASK_ALPHA) != 0 || parsed.trns.is_some();
        let out_codec = if has_alpha {
            VLC_CODEC_RGBA
        } else {
            VLC_CODEC_RGB24
        };
        self.fmt_out.codec = out_codec;

        let mut pic = Picture::new_packed(self.fmt_out.video.clone(), out_codec)?;
        pic.progressive = true;

        if let Some((_name, compressed_icc)) = &parsed.iccp {
            let icc_data = zlib_decompress(compressed_icc)?;
            pic.attach_ancillary(VLC_ANCILLARY_ID_ICC, icc_data);
        }

        let decompressed = zlib_decompress(&parsed.idat)?;
        reconstruct_pixels(
            &parsed.ihdr,
            &decompressed,
            parsed.palette.as_deref(),
            parsed.trns.as_deref(),
            out_codec == VLC_CODEC_RGBA,
            &mut pic.plane.pixels,
        )?;

        pic.date = if block.pts != VLC_TICK_INVALID {
            block.pts
        } else {
            block.dts
        };

        Ok(pic)
    }
}

/// Port of `encoder_t` + `encoder_sys_t` state for PNG encoding.
#[derive(Debug, Clone)]
pub struct PngEncoder {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub sys: EncoderSys,
}

impl PngEncoder {
    /// Port of `OpenEncoder(vlc_object_t *p_this)`.
    pub fn open(mut fmt_in: EsFormat, fmt_out: EsFormat) -> VlcResult<Self> {
        if fmt_out.codec != VLC_CODEC_PNG {
            return Err(VlcError::Generic(format!(
                "unsupported output codec {}",
                fmt_out.codec
            )));
        }

        let blocksize = 3usize
            .checked_mul(fmt_in.video.visible_width as usize)
            .and_then(|v| v.checked_mul(fmt_in.video.visible_height as usize))
            .ok_or_else(|| VlcError::Generic("encoder blocksize overflow".to_owned()))?;

        fmt_in.codec = VLC_CODEC_RGB24;
        fmt_in.video.chroma = VLC_CODEC_RGB24;

        Ok(Self {
            fmt_in,
            fmt_out,
            sys: EncoderSys {
                common: PngSys::default(),
                blocksize,
            },
        })
    }

    /// Port of `EncodeBlock(encoder_t *p_enc, picture_t *p_pic)`.
    pub fn encode_block(&mut self, pic: Option<&Picture>) -> Option<VlcFrame> {
        let p_pic = pic?;
        self.sys.common.b_error = false;

        match self.encode_picture_inner(p_pic) {
            Ok(frame) => Some(frame),
            Err(err) => {
                user_error(&mut self.sys.common, &err.to_string());
                None
            }
        }
    }

    fn encode_picture_inner(&self, pic: &Picture) -> VlcResult<VlcFrame> {
        let width = self.fmt_in.video.visible_width;
        let height = self.fmt_in.video.visible_height;
        if width == 0 || height == 0 {
            return Err(VlcError::InvalidArg("zero picture dimensions".to_owned()));
        }

        let row_bytes = (width as usize)
            .checked_mul(3)
            .ok_or(VlcError::NoMem)?;
        let vis_lines = pic.plane.visible_lines.min(height as usize);
        if vis_lines < height as usize {
            return Err(VlcError::InvalidArg(
                "picture has fewer visible lines than visible_height".to_owned(),
            ));
        }

        // Build raw unfiltered scanlines (PNG_NO_FILTERS -> filter byte 0 per row).
        let raw_len = (row_bytes + 1)
            .checked_mul(height as usize)
            .ok_or(VlcError::NoMem)?;
        let mut raw_scanlines = Vec::with_capacity(raw_len);
        for y in 0..(height as usize) {
            let row_start = y
                .checked_mul(pic.plane.pitch)
                .ok_or(VlcError::InvalidArg("pitch overflow".to_owned()))?;
            let row_end = row_start
                .checked_add(row_bytes)
                .ok_or(VlcError::InvalidArg("row end overflow".to_owned()))?;
            if row_end > pic.plane.pixels.len() {
                return Err(VlcError::InvalidArg(
                    "picture plane buffer smaller than visible dimensions".to_owned(),
                ));
            }
            raw_scanlines.push(0u8); // PNG filter type 0 (None)
            raw_scanlines.extend_from_slice(&pic.plane.pixels[row_start..row_end]);
        }

        let compressed_idat = zlib_compress_stored(&raw_scanlines);

        // Estimate capacity using `sys.blocksize` plus chunk/header headroom.
        let mut out = Vec::with_capacity(self.sys.blocksize.saturating_add(512));
        out.extend_from_slice(&PNG_SIGNATURE);

        // IHDR
        let mut ihdr_data = [0u8; 13];
        ihdr_data[0..4].copy_from_slice(&width.to_be_bytes());
        ihdr_data[4..8].copy_from_slice(&height.to_be_bytes());
        ihdr_data[8] = 8; // bit depth 8
        ihdr_data[9] = PNG_COLOR_TYPE_RGB;
        ihdr_data[10] = PNG_COMPRESSION_TYPE_DEFAULT;
        ihdr_data[11] = PNG_FILTER_TYPE_DEFAULT;
        ihdr_data[12] = PNG_INTERLACE_NONE;
        write_png_chunk(&mut out, b"IHDR", &ihdr_data);

        // iTXt XMP packet (best effort, matching png.c #ifdef PNG_TEXT_SUPPORTED)
        if let Ok(xmp) = make_xmp_packet(&pic.format) {
            let mut itxt = Vec::with_capacity(xmp.key.len() + xmp.text.len() + 6);
            itxt.extend_from_slice(xmp.key.as_bytes());
            itxt.push(0); // NUL after keyword
            itxt.push(0); // compression flag = 0 (uncompressed)
            itxt.push(0); // compression method = 0
            itxt.push(0); // empty language tag NUL
            itxt.push(0); // empty translated keyword NUL
            itxt.extend_from_slice(xmp.text.as_bytes());
            write_png_chunk(&mut out, b"iTXt", &itxt);
        }

        // IDAT
        write_png_chunk(&mut out, b"IDAT", &compressed_idat);

        // IEND
        write_png_chunk(&mut out, b"IEND", &[]);

        let mut frame = VlcFrame::new(out);
        frame.dts = pic.date;
        frame.pts = pic.date;
        Ok(frame)
    }
}

/// Convenience function matching `OpenDecoder`.
pub fn open_decoder(fmt_in: EsFormat) -> VlcResult<PngDecoder> {
    PngDecoder::open(fmt_in)
}

/// Convenience function matching `OpenEncoder`.
pub fn open_encoder(fmt_in: EsFormat, fmt_out: EsFormat) -> VlcResult<PngEncoder> {
    PngEncoder::open(fmt_in, fmt_out)
}

// ---------------------------------------------------------------------------
// Pure-Rust PNG chunk parser & writer
// ---------------------------------------------------------------------------

/// Parsed PNG `IHDR` header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PngIhdr {
    pub width: u32,
    pub height: u32,
    pub bit_depth: u8,
    pub color_type: u8,
    pub compression_method: u8,
    pub filter_method: u8,
    pub interlace_method: u8,
}

impl PngIhdr {
    pub fn channels(&self) -> VlcResult<usize> {
        match self.color_type {
            PNG_COLOR_TYPE_GRAY => Ok(1),
            PNG_COLOR_TYPE_RGB => Ok(3),
            PNG_COLOR_TYPE_PALETTE => Ok(1),
            PNG_COLOR_TYPE_GRAY_ALPHA => Ok(2),
            PNG_COLOR_TYPE_RGBA => Ok(4),
            other => Err(VlcError::Unsupported(format!("invalid PNG color type {other}"))),
        }
    }

    pub fn validate(&self) -> VlcResult<()> {
        if self.width == 0 || self.height == 0 {
            return Err(VlcError::InvalidArg("PNG dimensions cannot be zero".to_owned()));
        }
        if self.compression_method != PNG_COMPRESSION_TYPE_DEFAULT {
            return Err(VlcError::Unsupported(format!(
                "unsupported PNG compression method {}",
                self.compression_method
            )));
        }
        if self.filter_method != PNG_FILTER_TYPE_DEFAULT {
            return Err(VlcError::Unsupported(format!(
                "unsupported PNG filter method {}",
                self.filter_method
            )));
        }
        if self.interlace_method != PNG_INTERLACE_NONE
            && self.interlace_method != PNG_INTERLACE_ADAM7
        {
            return Err(VlcError::Unsupported(format!(
                "unsupported PNG interlace method {}",
                self.interlace_method
            )));
        }
        let valid_depth = match self.color_type {
            PNG_COLOR_TYPE_GRAY => matches!(self.bit_depth, 1 | 2 | 4 | 8 | 16),
            PNG_COLOR_TYPE_RGB | PNG_COLOR_TYPE_GRAY_ALPHA | PNG_COLOR_TYPE_RGBA => {
                matches!(self.bit_depth, 8 | 16)
            }
            PNG_COLOR_TYPE_PALETTE => matches!(self.bit_depth, 1 | 2 | 4 | 8),
            _ => false,
        };
        if !valid_depth {
            return Err(VlcError::InvalidArg(format!(
                "invalid PNG bit depth {} for color type {}",
                self.bit_depth, self.color_type
            )));
        }
        Ok(())
    }
}

struct ParsedPng {
    ihdr: PngIhdr,
    palette: Option<Vec<u8>>,
    trns: Option<Vec<u8>>,
    iccp: Option<(String, Vec<u8>)>,
    texts: Vec<PngTextChunk>,
    idat: Vec<u8>,
}

fn write_png_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    let crc = crc32_parts(&[chunk_type, data]);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn parse_png_chunks(input: &[u8]) -> VlcResult<ParsedPng> {
    let mut reader = BlockReader::new(input);
    let mut sig = [0u8; 8];
    reader.user_read(&mut sig)?;
    if sig != PNG_SIGNATURE {
        return Err(VlcError::InvalidArg("invalid PNG signature".to_owned()));
    }

    let mut ihdr: Option<PngIhdr> = None;
    let mut palette: Option<Vec<u8>> = None;
    let mut trns: Option<Vec<u8>> = None;
    let mut iccp: Option<(String, Vec<u8>)> = None;
    let mut texts: Vec<PngTextChunk> = Vec::new();
    let mut idat: Vec<u8> = Vec::new();
    let mut seen_iend = false;

    while reader.remaining() > 0 {
        let mut len_buf = [0u8; 4];
        reader.user_read(&mut len_buf)?;
        let len = u32::from_be_bytes(len_buf) as usize;

        let mut chunk_type = [0u8; 4];
        reader.user_read(&mut chunk_type)?;

        if len > reader.remaining().saturating_sub(4) {
            return Err(VlcError::Io("truncated PNG chunk payload".to_owned()));
        }
        let mut data = vec![0u8; len];
        reader.user_read(&mut data)?;

        let mut crc_buf = [0u8; 4];
        reader.user_read(&mut crc_buf)?;
        let expected_crc = u32::from_be_bytes(crc_buf);
        let actual_crc = crc32_parts(&[&chunk_type, &data]);
        if expected_crc != actual_crc {
            return Err(VlcError::InvalidArg(format!(
                "CRC mismatch in {:?} chunk: expected {expected_crc:#010x}, got {actual_crc:#010x}",
                std::str::from_utf8(&chunk_type).unwrap_or("????")
            )));
        }

        match &chunk_type {
            b"IHDR" => {
                if ihdr.is_some() || data.len() != 13 {
                    return Err(VlcError::InvalidArg("malformed IHDR chunk".to_owned()));
                }
                let parsed = PngIhdr {
                    width: u32::from_be_bytes([data[0], data[1], data[2], data[3]]),
                    height: u32::from_be_bytes([data[4], data[5], data[6], data[7]]),
                    bit_depth: data[8],
                    color_type: data[9],
                    compression_method: data[10],
                    filter_method: data[11],
                    interlace_method: data[12],
                };
                parsed.validate()?;
                ihdr = Some(parsed);
            }
            b"PLTE" => {
                if ihdr.is_none() || data.is_empty() || data.len() % 3 != 0 || data.len() > 256 * 3 {
                    return Err(VlcError::InvalidArg("malformed PLTE chunk".to_owned()));
                }
                palette = Some(data);
            }
            b"tRNS" => {
                if ihdr.is_none() {
                    return Err(VlcError::InvalidArg("tRNS before IHDR".to_owned()));
                }
                trns = Some(data);
            }
            b"iCCP" => {
                if let Some(nul) = data.iter().position(|&b| b == 0) {
                    if nul + 2 <= data.len() {
                        let name = String::from_utf8_lossy(&data[..nul]).into_owned();
                        let compression = data[nul + 1];
                        if compression != PNG_COMPRESSION_TYPE_BASE {
                            return Err(VlcError::Unsupported(format!(
                                "unsupported iCCP compression {compression}"
                            )));
                        }
                        iccp = Some((name, data[nul + 2..].to_vec()));
                    }
                }
            }
            b"iTXt" => {
                if let Some(chunk) = parse_itxt_chunk(&data) {
                    texts.push(chunk);
                }
            }
            b"tEXt" => {
                if let Some(nul) = data.iter().position(|&b| b == 0) {
                    let key = String::from_utf8_lossy(&data[..nul]).into_owned();
                    let text = String::from_utf8_lossy(&data[nul + 1..]).into_owned();
                    let len = text.len();
                    texts.push(PngTextChunk {
                        compression: PNG_ITXT_COMPRESSION_NONE,
                        key,
                        text,
                        itxt_length: len,
                        lang: None,
                        lang_key: None,
                    });
                }
            }
            b"IDAT" => {
                if ihdr.is_none() {
                    return Err(VlcError::InvalidArg("IDAT before IHDR".to_owned()));
                }
                idat.extend_from_slice(&data);
            }
            b"IEND" => {
                seen_iend = true;
                break;
            }
            _ => {}
        }
    }

    if !seen_iend {
        return Err(VlcError::Io("missing IEND chunk".to_owned()));
    }
    let ihdr = ihdr.ok_or_else(|| VlcError::InvalidArg("missing IHDR chunk".to_owned()))?;
    if ihdr.color_type == PNG_COLOR_TYPE_PALETTE && palette.is_none() {
        return Err(VlcError::InvalidArg("indexed PNG missing PLTE chunk".to_owned()));
    }

    Ok(ParsedPng {
        ihdr,
        palette,
        trns,
        iccp,
        texts,
        idat,
    })
}

fn parse_itxt_chunk(data: &[u8]) -> Option<PngTextChunk> {
    let nul1 = data.iter().position(|&b| b == 0)?;
    if nul1 + 3 > data.len() {
        return None;
    }
    let key = String::from_utf8_lossy(&data[..nul1]).into_owned();
    let comp_flag = data[nul1 + 1];
    let _comp_method = data[nul1 + 2];
    let rest = &data[nul1 + 3..];
    let nul2 = rest.iter().position(|&b| b == 0)?;
    let lang = String::from_utf8_lossy(&rest[..nul2]).into_owned();
    let rest2 = &rest[nul2 + 1..];
    let nul3 = rest2.iter().position(|&b| b == 0)?;
    let lang_key = String::from_utf8_lossy(&rest2[..nul3]).into_owned();
    let payload = &rest2[nul3 + 1..];

    let (compression, text_bytes) = if comp_flag == 0 {
        (PNG_ITXT_COMPRESSION_NONE, payload.to_vec())
    } else {
        (1, zlib_decompress(payload).ok()?)
    };
    let text = String::from_utf8_lossy(&text_bytes).into_owned();
    let itxt_length = text.len();
    Some(PngTextChunk {
        compression,
        key,
        text,
        itxt_length,
        lang: if lang.is_empty() { None } else { Some(lang) },
        lang_key: if lang_key.is_empty() { None } else { Some(lang_key) },
    })
}

// ---------------------------------------------------------------------------
// PNG scanline unfiltering, Adam7 deinterlacing & pixel conversion
// ---------------------------------------------------------------------------

fn paeth_predictor(a: u8, b: u8, c: u8) -> u8 {
    let a = a as i32;
    let b = b as i32;
    let c = c as i32;
    let p = a + b - c;
    let pa = (p - a).abs();
    let pb = (p - b).abs();
    let pc = (p - c).abs();
    if pa <= pb && pa <= pc {
        a as u8
    } else if pb <= pc {
        b as u8
    } else {
        c as u8
    }
}

fn unfilter_scanline(
    filter_type: u8,
    row: &mut [u8],
    prev_row: &[u8],
    bpp: usize,
) -> VlcResult<()> {
    match filter_type {
        0 => Ok(()),
        1 => {
            for i in bpp..row.len() {
                row[i] = row[i].wrapping_add(row[i - bpp]);
            }
            Ok(())
        }
        2 => {
            for i in 0..row.len() {
                row[i] = row[i].wrapping_add(prev_row[i]);
            }
            Ok(())
        }
        3 => {
            for i in 0..row.len() {
                let a = if i >= bpp { row[i - bpp] as u16 } else { 0 };
                let b = prev_row[i] as u16;
                row[i] = row[i].wrapping_add(((a + b) / 2) as u8);
            }
            Ok(())
        }
        4 => {
            for i in 0..row.len() {
                let a = if i >= bpp { row[i - bpp] } else { 0 };
                let b = prev_row[i];
                let c = if i >= bpp { prev_row[i - bpp] } else { 0 };
                row[i] = row[i].wrapping_add(paeth_predictor(a, b, c));
            }
            Ok(())
        }
        other => Err(VlcError::InvalidArg(format!(
            "invalid PNG scanline filter type {other}"
        ))),
    }
}

#[inline]
fn scale_16_to_8(v: u16) -> u8 {
    (((v as u32) * 255 + 32768) >> 16) as u8
}

#[inline]
fn read_sample_bits(row: &[u8], bit_index: usize, bit_depth: u8) -> u16 {
    match bit_depth {
        1 => ((row[bit_index >> 3] >> (7 - (bit_index & 7))) & 0x01) as u16,
        2 => ((row[bit_index >> 2] >> (6 - 2 * (bit_index & 3))) & 0x03) as u16,
        4 => ((row[bit_index >> 1] >> (4 - 4 * (bit_index & 1))) & 0x0F) as u16,
        8 => row[bit_index] as u16,
        16 => {
            let idx = bit_index * 2;
            u16::from_be_bytes([row[idx], row[idx + 1]])
        }
        _ => 0,
    }
}

#[inline]
fn expand_gray_to_8(sample: u16, bit_depth: u8) -> u8 {
    match bit_depth {
        1 => if sample != 0 { 255 } else { 0 },
        2 => (sample as u8) * 85,
        4 => (sample as u8) * 17,
        8 => sample as u8,
        16 => scale_16_to_8(sample),
        _ => 0,
    }
}

#[inline]
fn expand_component_to_8(sample: u16, bit_depth: u8) -> u8 {
    if bit_depth == 16 {
        scale_16_to_8(sample)
    } else {
        sample as u8
    }
}

fn decode_pass(
    ihdr: &PngIhdr,
    pass_w: usize,
    pass_h: usize,
    x0: usize,
    y0: usize,
    dx: usize,
    dy: usize,
    src: &mut &[u8],
    palette: Option<&[u8]>,
    trns: Option<&[u8]>,
    out_rgba: bool,
    out: &mut [u8],
) -> VlcResult<()> {
    if pass_w == 0 || pass_h == 0 {
        return Ok(());
    }
    let channels = ihdr.channels()?;
    let bits_per_pixel = channels * (ihdr.bit_depth as usize);
    let row_bytes = (pass_w * bits_per_pixel + 7) / 8;
    let bpp = (bits_per_pixel + 7) / 8;

    let mut prev_row = vec![0u8; row_bytes];
    let mut cur_row = vec![0u8; row_bytes];
    let out_bpp = if out_rgba { 4usize } else { 3usize };
    let img_w = ihdr.width as usize;

    for py in 0..pass_h {
        if src.len() < 1 + row_bytes {
            return Err(VlcError::Io("truncated PNG IDAT scanline".to_owned()));
        }
        let filter_type = src[0];
        cur_row.copy_from_slice(&src[1..1 + row_bytes]);
        *src = &src[1 + row_bytes..];

        unfilter_scanline(filter_type, &mut cur_row, &prev_row, bpp)?;
        prev_row.copy_from_slice(&cur_row);

        let dst_y = y0 + py * dy;
        for px in 0..pass_w {
            let dst_x = x0 + px * dx;
            let dst_off = (dst_y * img_w + dst_x) * out_bpp;

            let (r, g, b, a) = match ihdr.color_type {
                PNG_COLOR_TYPE_GRAY => {
                    let s = read_sample_bits(&cur_row, px, ihdr.bit_depth);
                    let g8 = expand_gray_to_8(s, ihdr.bit_depth);
                    let alpha = match trns {
                        Some(t) if t.len() >= 2 && u16::from_be_bytes([t[0], t[1]]) == s => 0u8,
                        _ => 255u8,
                    };
                    (g8, g8, g8, alpha)
                }
                PNG_COLOR_TYPE_RGB => {
                    let sr = read_sample_bits(&cur_row, px * 3, ihdr.bit_depth);
                    let sg = read_sample_bits(&cur_row, px * 3 + 1, ihdr.bit_depth);
                    let sb = read_sample_bits(&cur_row, px * 3 + 2, ihdr.bit_depth);
                    let alpha = match trns {
                        Some(t)
                            if t.len() >= 6
                                && u16::from_be_bytes([t[0], t[1]]) == sr
                                && u16::from_be_bytes([t[2], t[3]]) == sg
                                && u16::from_be_bytes([t[4], t[5]]) == sb =>
                        {
                            0u8
                        }
                        _ => 255u8,
                    };
                    (
                        expand_component_to_8(sr, ihdr.bit_depth),
                        expand_component_to_8(sg, ihdr.bit_depth),
                        expand_component_to_8(sb, ihdr.bit_depth),
                        alpha,
                    )
                }
                PNG_COLOR_TYPE_PALETTE => {
                    let idx = read_sample_bits(&cur_row, px, ihdr.bit_depth) as usize;
                    let pal = palette.ok_or_else(|| {
                        VlcError::InvalidArg("palette missing during decode".to_owned())
                    })?;
                    let p_off = idx * 3;
                    if p_off + 2 >= pal.len() {
                        return Err(VlcError::InvalidArg("palette index out of range".to_owned()));
                    }
                    let alpha = trns.and_then(|t| t.get(idx).copied()).unwrap_or(255);
                    (pal[p_off], pal[p_off + 1], pal[p_off + 2], alpha)
                }
                PNG_COLOR_TYPE_GRAY_ALPHA => {
                    let sg = read_sample_bits(&cur_row, px * 2, ihdr.bit_depth);
                    let sa = read_sample_bits(&cur_row, px * 2 + 1, ihdr.bit_depth);
                    let g8 = expand_component_to_8(sg, ihdr.bit_depth);
                    let a8 = expand_component_to_8(sa, ihdr.bit_depth);
                    (g8, g8, g8, a8)
                }
                PNG_COLOR_TYPE_RGBA => {
                    let sr = read_sample_bits(&cur_row, px * 4, ihdr.bit_depth);
                    let sg = read_sample_bits(&cur_row, px * 4 + 1, ihdr.bit_depth);
                    let sb = read_sample_bits(&cur_row, px * 4 + 2, ihdr.bit_depth);
                    let sa = read_sample_bits(&cur_row, px * 4 + 3, ihdr.bit_depth);
                    (
                        expand_component_to_8(sr, ihdr.bit_depth),
                        expand_component_to_8(sg, ihdr.bit_depth),
                        expand_component_to_8(sb, ihdr.bit_depth),
                        expand_component_to_8(sa, ihdr.bit_depth),
                    )
                }
                _ => return Err(VlcError::Unsupported("unsupported color type".to_owned())),
            };

            out[dst_off] = r;
            out[dst_off + 1] = g;
            out[dst_off + 2] = b;
            if out_rgba {
                out[dst_off + 3] = a;
            }
        }
    }

    Ok(())
}

fn reconstruct_pixels(
    ihdr: &PngIhdr,
    decompressed: &[u8],
    palette: Option<&[u8]>,
    trns: Option<&[u8]>,
    out_rgba: bool,
    out: &mut [u8],
) -> VlcResult<()> {
    let mut cursor = decompressed;
    let w = ihdr.width as usize;
    let h = ihdr.height as usize;

    if ihdr.interlace_method == PNG_INTERLACE_NONE {
        decode_pass(
            ihdr,
            w,
            h,
            0,
            0,
            1,
            1,
            &mut cursor,
            palette,
            trns,
            out_rgba,
            out,
        )
    } else {
        const START_ROW: [usize; 7] = [0, 0, 4, 0, 2, 0, 1];
        const START_COL: [usize; 7] = [0, 4, 0, 2, 0, 1, 0];
        const ROW_INC: [usize; 7] = [8, 8, 8, 4, 4, 2, 2];
        const COL_INC: [usize; 7] = [8, 8, 4, 4, 2, 2, 1];

        for p in 0..7 {
            let pw = if w > START_COL[p] {
                (w - START_COL[p] + COL_INC[p] - 1) / COL_INC[p]
            } else {
                0
            };
            let ph = if h > START_ROW[p] {
                (h - START_ROW[p] + ROW_INC[p] - 1) / ROW_INC[p]
            } else {
                0
            };
            decode_pass(
                ihdr,
                pw,
                ph,
                START_COL[p],
                START_ROW[p],
                COL_INC[p],
                ROW_INC[p],
                &mut cursor,
                palette,
                trns,
                out_rgba,
                out,
            )?;
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Pure-Rust CRC-32, Adler-32, and RFC 1950/1951 Zlib + DEFLATE
// ---------------------------------------------------------------------------

/// ISO 3309 / PNG CRC-32 over multiple slices.
pub fn crc32_parts(parts: &[&[u8]]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for part in parts {
        for &b in *part {
            crc ^= b as u32;
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
    }
    !crc
}

/// RFC 1950 Adler-32 checksum.
pub fn adler32(data: &[u8]) -> u32 {
    const MOD_ADLER: u32 = 65521;
    let mut s1: u32 = 1;
    let mut s2: u32 = 0;
    for chunk in data.chunks(5552) {
        for &b in chunk {
            s1 += b as u32;
            s2 += s1;
        }
        s1 %= MOD_ADLER;
        s2 %= MOD_ADLER;
    }
    (s2 << 16) | s1
}

/// Compresses `input` into a valid RFC 1950 zlib stream using DEFLATE stored blocks.
pub fn zlib_compress_stored(input: &[u8]) -> Vec<u8> {
    let num_blocks = if input.is_empty() {
        1
    } else {
        (input.len() + 65534) / 65535
    };
    let mut out = Vec::with_capacity(2 + input.len() + num_blocks * 5 + 4);
    // CMF=0x78 (Deflate, 32K window), FLG=0x01 (level=fastest, FCHECK valid: 0x7801 % 31 == 0).
    out.push(0x78);
    out.push(0x01);

    if input.is_empty() {
        out.push(0x01); // BFINAL=1, BTYPE=00
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(!0u16).to_le_bytes());
    } else {
        let mut offset = 0usize;
        while offset < input.len() {
            let chunk_len = (input.len() - offset).min(65535);
            let is_last = offset + chunk_len == input.len();
            out.push(if is_last { 0x01 } else { 0x00 });
            let len16 = chunk_len as u16;
            out.extend_from_slice(&len16.to_le_bytes());
            out.extend_from_slice(&(!len16).to_le_bytes());
            out.extend_from_slice(&input[offset..offset + chunk_len]);
            offset += chunk_len;
        }
    }

    out.extend_from_slice(&adler32(input).to_be_bytes());
    out
}

struct DeflateBitReader<'a> {
    src: &'a [u8],
    byte_pos: usize,
    bit_buf: u64,
    bit_count: u8,
}

impl<'a> DeflateBitReader<'a> {
    fn new(src: &'a [u8]) -> Self {
        Self {
            src,
            byte_pos: 0,
            bit_buf: 0,
            bit_count: 0,
        }
    }

    fn ensure_bits(&mut self, n: u8) -> VlcResult<()> {
        while self.bit_count < n {
            if self.byte_pos >= self.src.len() {
                return Err(VlcError::Io("unexpected end of DEFLATE stream".to_owned()));
            }
            self.bit_buf |= (self.src[self.byte_pos] as u64) << self.bit_count;
            self.byte_pos += 1;
            self.bit_count += 8;
        }
        Ok(())
    }

    fn read_bits(&mut self, n: u8) -> VlcResult<u32> {
        if n == 0 {
            return Ok(0);
        }
        self.ensure_bits(n)?;
        let val = (self.bit_buf & ((1u64 << n) - 1)) as u32;
        self.bit_buf >>= n;
        self.bit_count -= n;
        Ok(val)
    }

    fn align_to_byte(&mut self) {
        let full_bytes = (self.bit_count / 8) as usize;
        self.byte_pos = self.byte_pos.saturating_sub(full_bytes);
        self.bit_buf = 0;
        self.bit_count = 0;
    }

    fn read_u16_le_aligned(&mut self) -> VlcResult<u16> {
        if self.byte_pos + 2 > self.src.len() {
            return Err(VlcError::Io("truncated stored DEFLATE header".to_owned()));
        }
        let v = u16::from_le_bytes([self.src[self.byte_pos], self.src[self.byte_pos + 1]]);
        self.byte_pos += 2;
        Ok(v)
    }

    fn read_bytes_aligned(&mut self, len: usize, out: &mut Vec<u8>) -> VlcResult<()> {
        if self.byte_pos + len > self.src.len() {
            return Err(VlcError::Io("truncated stored DEFLATE block".to_owned()));
        }
        out.extend_from_slice(&self.src[self.byte_pos..self.byte_pos + len]);
        self.byte_pos += len;
        Ok(())
    }
}

const HUFF_MAX_BITS: usize = 15;

struct HuffmanTable {
    counts: [u16; HUFF_MAX_BITS + 1],
    symbols: Vec<u16>,
}

impl HuffmanTable {
    fn from_lengths(lengths: &[u8]) -> VlcResult<Self> {
        let mut counts = [0u16; HUFF_MAX_BITS + 1];
        for &len in lengths {
            if len as usize > HUFF_MAX_BITS {
                return Err(VlcError::InvalidArg("Huffman code length > 15".to_owned()));
            }
            counts[len as usize] += 1;
        }
        if counts[0] as usize == lengths.len() {
            return Ok(Self {
                counts,
                symbols: Vec::new(),
            });
        }
        let mut left = 1i32;
        for &cnt in &counts[1..=HUFF_MAX_BITS] {
            left <<= 1;
            left -= cnt as i32;
            if left < 0 {
                return Err(VlcError::InvalidArg("oversubscribed Huffman table".to_owned()));
            }
        }
        let mut offsets = [0u16; HUFF_MAX_BITS + 1];
        for len in 1..HUFF_MAX_BITS {
            offsets[len + 1] = offsets[len] + counts[len];
        }
        let mut symbols = vec![0u16; lengths.len()];
        for (sym, &len) in lengths.iter().enumerate() {
            if len != 0 {
                let pos = offsets[len as usize] as usize;
                offsets[len as usize] += 1;
                symbols[pos] = sym as u16;
            }
        }
        Ok(Self { counts, symbols })
    }

    fn decode(&self, reader: &mut DeflateBitReader<'_>) -> VlcResult<u16> {
        let mut code: i32 = 0;
        let mut first: i32 = 0;
        let mut index: usize = 0;
        for len in 1..=HUFF_MAX_BITS {
            code |= reader.read_bits(1)? as i32;
            let count = self.counts[len] as i32;
            if code - count < first {
                let sym_idx = index + (code - first) as usize;
                return self
                    .symbols
                    .get(sym_idx)
                    .copied()
                    .ok_or_else(|| VlcError::InvalidArg("Huffman symbol out of range".to_owned()));
            }
            index += count as usize;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        Err(VlcError::InvalidArg("invalid Huffman code".to_owned()))
    }
}

fn fixed_huffman_tables() -> VlcResult<(HuffmanTable, HuffmanTable)> {
    let mut lit_lens = [0u8; 288];
    for i in 0..=143 {
        lit_lens[i] = 8;
    }
    for i in 144..=255 {
        lit_lens[i] = 9;
    }
    for i in 256..=279 {
        lit_lens[i] = 7;
    }
    for i in 280..=287 {
        lit_lens[i] = 8;
    }
    let dist_lens = [5u8; 32];
    Ok((
        HuffmanTable::from_lengths(&lit_lens)?,
        HuffmanTable::from_lengths(&dist_lens)?,
    ))
}

fn dynamic_huffman_tables(
    reader: &mut DeflateBitReader<'_>,
) -> VlcResult<(HuffmanTable, HuffmanTable)> {
    const CL_ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let hlit = reader.read_bits(5)? as usize + 257;
    let hdist = reader.read_bits(5)? as usize + 1;
    let hclen = reader.read_bits(4)? as usize + 4;
    if hlit > 286 || hdist > 30 {
        return Err(VlcError::InvalidArg(
            "invalid dynamic Huffman table sizes".to_owned(),
        ));
    }

    let mut cl_lens = [0u8; 19];
    for i in 0..hclen {
        cl_lens[CL_ORDER[i]] = reader.read_bits(3)? as u8;
    }
    let cl_table = HuffmanTable::from_lengths(&cl_lens)?;

    let total = hlit + hdist;
    let mut lengths = Vec::with_capacity(total);
    while lengths.len() < total {
        let sym = cl_table.decode(reader)?;
        match sym {
            0..=15 => lengths.push(sym as u8),
            16 => {
                let prev = *lengths
                    .last()
                    .ok_or_else(|| VlcError::InvalidArg("repeat with no previous length".to_owned()))?;
                let rep = reader.read_bits(2)? as usize + 3;
                if lengths.len() + rep > total {
                    return Err(VlcError::InvalidArg("code length overflow".to_owned()));
                }
                lengths.resize(lengths.len() + rep, prev);
            }
            17 => {
                let rep = reader.read_bits(3)? as usize + 3;
                if lengths.len() + rep > total {
                    return Err(VlcError::InvalidArg("code length overflow".to_owned()));
                }
                lengths.resize(lengths.len() + rep, 0);
            }
            18 => {
                let rep = reader.read_bits(7)? as usize + 11;
                if lengths.len() + rep > total {
                    return Err(VlcError::InvalidArg("code length overflow".to_owned()));
                }
                lengths.resize(lengths.len() + rep, 0);
            }
            _ => return Err(VlcError::InvalidArg("invalid code length symbol".to_owned())),
        }
    }

    Ok((
        HuffmanTable::from_lengths(&lengths[..hlit])?,
        HuffmanTable::from_lengths(&lengths[hlit..])?,
    ))
}

fn decode_huffman_block(
    reader: &mut DeflateBitReader<'_>,
    lit_table: &HuffmanTable,
    dist_table: &HuffmanTable,
    out: &mut Vec<u8>,
) -> VlcResult<()> {
    const LEN_BASE: [u16; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    const LEN_EXTRA: [u8; 29] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];
    const DIST_BASE: [u16; 30] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
        2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
    ];
    const DIST_EXTRA: [u8; 30] = [
        0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
        13, 13,
    ];

    loop {
        let sym = lit_table.decode(reader)?;
        if sym < 256 {
            out.push(sym as u8);
        } else if sym == 256 {
            break;
        } else {
            let len_idx = (sym - 257) as usize;
            if len_idx >= LEN_BASE.len() {
                return Err(VlcError::InvalidArg("invalid DEFLATE length code".to_owned()));
            }
            let length = LEN_BASE[len_idx] as usize + reader.read_bits(LEN_EXTRA[len_idx])? as usize;
            let dist_sym = dist_table.decode(reader)? as usize;
            if dist_sym >= DIST_BASE.len() {
                return Err(VlcError::InvalidArg("invalid DEFLATE distance code".to_owned()));
            }
            let dist =
                DIST_BASE[dist_sym] as usize + reader.read_bits(DIST_EXTRA[dist_sym])? as usize;
            if dist == 0 || dist > out.len() {
                return Err(VlcError::InvalidArg(
                    "DEFLATE back-reference before start of output".to_owned(),
                ));
            }
            for _ in 0..length {
                let b = out[out.len() - dist];
                out.push(b);
            }
        }
    }
    Ok(())
}

/// Decompresses an RFC 1950 zlib stream (stored, fixed, and dynamic Huffman DEFLATE).
pub fn zlib_decompress(input: &[u8]) -> VlcResult<Vec<u8>> {
    if input.len() < 6 {
        return Err(VlcError::Io("zlib stream too short".to_owned()));
    }
    let cmf = input[0];
    let flg = input[1];
    if (cmf & 0x0F) != 8 || (cmf >> 4) > 7 {
        return Err(VlcError::Unsupported("unsupported zlib compression method".to_owned()));
    }
    if ((cmf as u16) * 256 + (flg as u16)) % 31 != 0 {
        return Err(VlcError::InvalidArg("invalid zlib header FCHECK".to_owned()));
    }
    if (flg & 0x20) != 0 {
        return Err(VlcError::Unsupported("zlib preset dictionary not supported".to_owned()));
    }

    let payload = &input[2..input.len() - 4];
    let expected_adler = u32::from_be_bytes([
        input[input.len() - 4],
        input[input.len() - 3],
        input[input.len() - 2],
        input[input.len() - 1],
    ]);

    let mut reader = DeflateBitReader::new(payload);
    let mut out = Vec::new();

    loop {
        let bfinal = reader.read_bits(1)?;
        let btype = reader.read_bits(2)?;
        match btype {
            0 => {
                reader.align_to_byte();
                let len = reader.read_u16_le_aligned()?;
                let nlen = reader.read_u16_le_aligned()?;
                if len != !nlen {
                    return Err(VlcError::InvalidArg(
                        "stored DEFLATE block LEN/NLEN mismatch".to_owned(),
                    ));
                }
                reader.read_bytes_aligned(len as usize, &mut out)?;
            }
            1 => {
                let (lit_table, dist_table) = fixed_huffman_tables()?;
                decode_huffman_block(&mut reader, &lit_table, &dist_table, &mut out)?;
            }
            2 => {
                let (lit_table, dist_table) = dynamic_huffman_tables(&mut reader)?;
                decode_huffman_block(&mut reader, &lit_table, &dist_table, &mut out)?;
            }
            _ => {
                return Err(VlcError::InvalidArg("reserved DEFLATE block type 3".to_owned()));
            }
        }
        if bfinal == 1 {
            break;
        }
    }

    let actual_adler = adler32(&out);
    if actual_adler != expected_adler {
        return Err(VlcError::InvalidArg(format!(
            "zlib Adler-32 mismatch: expected {expected_adler:#010x}, got {actual_adler:#010x}"
        )));
    }

    Ok(out)
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decoder_encoder_open_and_colorimetry() {
        let bad_dec = PngDecoder::open(EsFormat::new_video(VLC_CODEC_RGB24));
        assert!(bad_dec.is_err());

        let dec_png = PngDecoder::open(EsFormat::new_video(VLC_CODEC_PNG)).unwrap();
        assert_eq!(dec_png.fmt_out.codec, VLC_CODEC_RGBA);
        assert_eq!(dec_png.fmt_out.video.transfer, TransferFunc::Srgb);
        assert_eq!(dec_png.fmt_out.video.space, ColorSpace::Srgb);
        assert_eq!(dec_png.fmt_out.video.primaries, ColorPrimaries::Srgb);
        assert_eq!(dec_png.fmt_out.video.color_range, ColorRange::Full);

        let dec_mpng = PngDecoder::open(EsFormat::new_video(VLC_CODEC_MPNG));
        assert!(dec_mpng.is_ok());

        let mut fmt_in = EsFormat::new_video(VLC_CODEC_RGBA);
        fmt_in.video.visible_width = 4;
        fmt_in.video.visible_height = 2;
        let enc = PngEncoder::open(fmt_in, EsFormat::new_video(VLC_CODEC_PNG)).unwrap();
        assert_eq!(enc.fmt_in.codec, VLC_CODEC_RGB24);
        assert_eq!(enc.fmt_in.video.chroma, VLC_CODEC_RGB24);
        assert_eq!(enc.sys.blocksize, 4 * 2 * 3);
    }

    #[test]
    fn test_exif_xmp_orientation_roundtrip() {
        for exif in 1u8..=8 {
            let orient = VideoOrientation::from_exif(exif);
            assert_eq!(orient.to_exif(), exif);
        }

        let mut fmt = VideoFormat::default();
        fmt.orientation = VideoOrientation::RightTop; // EXIF 6
        let chunk = make_xmp_packet_with_id(&fmt, *b"ABCDEFGH").unwrap();
        assert_eq!(chunk.key, "XML:com.adobe.xmp");
        assert_eq!(chunk.compression, PNG_ITXT_COMPRESSION_NONE);

        let mut fmt_out = EsFormat::new_video(VLC_CODEC_RGBA);
        process_text_chunk(&mut fmt_out, &chunk);
        assert_eq!(fmt_out.video.orientation, VideoOrientation::RightTop);
    }

    #[test]
    fn test_encode_decode_roundtrip_and_corrupted_flag() {
        let mut fmt_in = EsFormat::new_video(VLC_CODEC_RGB24);
        fmt_in.video.width = 2;
        fmt_in.video.height = 2;
        fmt_in.video.visible_width = 2;
        fmt_in.video.visible_height = 2;
        fmt_in.video.orientation = VideoOrientation::BottomRight;

        let mut pic = Picture::new_packed(fmt_in.video.clone(), VLC_CODEC_RGB24).unwrap();
        pic.date = vlc_tick_from_ms(42);
        // 2x2 RGB24 pixels: Red, Green, Blue, White
        pic.plane.pixels.copy_from_slice(&[
            255, 0, 0, 0, 255, 0, // row 0
            0, 0, 255, 255, 255, 255, // row 1
        ]);

        let mut enc = open_encoder(fmt_in, EsFormat::new_video(VLC_CODEC_PNG)).unwrap();
        let encoded = enc.encode_block(Some(&pic)).expect("encode succeeded");
        assert_eq!(encoded.pts, vlc_tick_from_ms(42));
        assert_eq!(&encoded.data[..8], &PNG_SIGNATURE);

        let mut dec = open_decoder(EsFormat::new_video(VLC_CODEC_PNG)).unwrap();
        assert_eq!(dec.decode_block(Some(encoded.clone())), VLCDEC_SUCCESS);
        assert!(!dec.sys.common.b_error);
        assert_eq!(dec.queued.len(), 1);

        let decoded = &dec.queued[0];
        assert_eq!(dec.fmt_out.codec, VLC_CODEC_RGB24);
        assert_eq!(decoded.format.width, 2);
        assert_eq!(decoded.format.height, 2);
        assert_eq!(decoded.format.orientation, VideoOrientation::BottomRight);
        assert!(decoded.progressive);
        assert_eq!(decoded.date, vlc_tick_from_ms(42));
        assert_eq!(decoded.plane.pixels, pic.plane.pixels);

        // Corrupted frame is dropped silently with VLCDEC_SUCCESS.
        let mut corrupt = encoded;
        corrupt.flags |= BLOCK_FLAG_CORRUPTED;
        assert_eq!(dec.decode_block(Some(corrupt)), VLCDEC_SUCCESS);
        assert_eq!(dec.queued.len(), 1);
    }

    #[test]
    fn test_block_io_and_crc_adler() {
        assert_eq!(crc32_parts(&[b"123456789"]), 0xCBF4_3926);
        assert_eq!(crc32_parts(&[b"IEND"]), 0xAE42_6082);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);

        let mut reader = BlockReader::new(&[1, 2, 3]);
        let mut out = [0u8; 2];
        assert!(reader.user_read(&mut out).is_ok());
        assert_eq!(out, [1, 2]);
        assert!(reader.user_read(&mut out).is_err());

        let mut buf = [0u8; 3];
        let mut writer = BlockWriter::new(&mut buf);
        assert!(writer.user_write(&[9, 8]).is_ok());
        assert!(writer.user_write(&[7, 6]).is_err());
        writer.user_flush();
        assert_eq!(writer.written(), 2);
    }

    #[test]
    fn test_palette_trns_and_iccp_decode() {
        // Construct a 1x1 indexed PNG with PLTE, tRNS, and compressed iCCP.
        let mut png = Vec::new();
        png.extend_from_slice(&PNG_SIGNATURE);

        let mut ihdr = [0u8; 13];
        ihdr[0..4].copy_from_slice(&1u32.to_be_bytes());
        ihdr[4..8].copy_from_slice(&1u32.to_be_bytes());
        ihdr[8] = 8;
        ihdr[9] = PNG_COLOR_TYPE_PALETTE;
        write_png_chunk(&mut png, b"IHDR", &ihdr);
        write_png_chunk(&mut png, b"PLTE", &[10, 20, 30]);
        write_png_chunk(&mut png, b"tRNS", &[128]);

        let mut iccp = Vec::new();
        iccp.extend_from_slice(b"sRGB\0");
        iccp.push(PNG_COMPRESSION_TYPE_BASE);
        iccp.extend_from_slice(&zlib_compress_stored(b"ICC-PROFILE-BYTES"));
        write_png_chunk(&mut png, b"iCCP", &iccp);

        let idat = zlib_compress_stored(&[0, 0]); // filter 0, palette index 0
        write_png_chunk(&mut png, b"IDAT", &idat);
        write_png_chunk(&mut png, b"IEND", &[]);

        let mut dec = open_decoder(EsFormat::new_video(VLC_CODEC_PNG)).unwrap();
        let mut frame = VlcFrame::new(png);
        frame.dts = vlc_tick_from_sec(3);
        assert_eq!(dec.decode_block(Some(frame)), VLCDEC_SUCCESS);
        assert!(!dec.sys.common.b_error);
        assert_eq!(dec.fmt_out.codec, VLC_CODEC_RGBA);
        let pic = &dec.queued[0];
        assert_eq!(pic.date, vlc_tick_from_sec(3));
        assert_eq!(pic.plane.pixels, vec![10, 20, 30, 128]);
        assert_eq!(pic.icc_profile(), Some(b"ICC-PROFILE-BYTES".as_slice()));
    }
}
