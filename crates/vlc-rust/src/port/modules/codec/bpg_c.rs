//! Pure-Rust port of `videolan/vlc` `modules/codec/bpg.c` (BPG image decoder module).
//!
//! Upstream source: `modules/codec/bpg.c` (~171 LOC)
//! Original copyright: (C) 2015 VLC authors and VideoLAN (Author: Tristan Matthews).
//! License provenance: LGPL-2.1-or-later / GPL-2.0-or-later (per upstream VLC licensing).

use crate::prelude::*;

/// FourCC for BPG compressed image streams (`VLC_FOURCC('B','P','G',0xFB)`).
pub const VLC_CODEC_BPG: VlcFourcc = VlcFourcc::from_bytes([b'B', b'P', b'G', 0xFB]);

/// FourCC for packed 24-bit RGB output (`VLC_FOURCC('R','V','2','4')`).
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");

/// Corrupted frame/block flag (`BLOCK_FLAG_CORRUPTED` / `VLC_FRAME_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// VLC decoder callback return status for success (`VLCDEC_SUCCESS` == `VLC_SUCCESS`).
pub const VLCDEC_SUCCESS: i32 = 0;

/// Module capability string declared in `vlc_module_begin()`.
pub const BPG_MODULE_CAPABILITY: &str = "video decoder";

/// Module priority declared in `vlc_module_begin()`.
pub const BPG_MODULE_PRIORITY: i32 = 60;

/// Module description declared in `vlc_module_begin()`.
pub const BPG_MODULE_DESCRIPTION: &str = "BPG image decoder";

/// Module shortcut declared in `vlc_module_begin()`.
pub const BPG_MODULE_SHORTCUT: &str = "bpg";

/// BPG file format magic bytes (`'B'`, `'P'`, `'G'`, `0xFB`).
pub const BPG_MAGIC: [u8; 4] = [0x42, 0x50, 0x47, 0xFB];

/// Output pixel formats supported by `libbpg` (`BPGOutputFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum BpgOutputFormat {
    Rgb24,
    Rgba32,
    Rgb48,
    Rgba64,
    Cmyk32,
    Cmyk64,
}

impl BpgOutputFormat {
    /// Bytes per pixel for the output format.
    pub const fn bytes_per_pixel(self) -> usize {
        match self {
            Self::Rgb24 => 3,
            Self::Rgba32 | Self::Cmyk32 => 4,
            Self::Rgb48 => 6,
            Self::Rgba64 | Self::Cmyk64 => 8,
        }
    }
}

/// BPG pixel chroma format encoded in header byte 4 (`pixel_format`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum BpgPixelFormat {
    Grayscale = 0,
    YCbCr420 = 1,
    YCbCr422 = 2,
    YCbCr444 = 3,
    YCbCr420Video = 4,
    YCbCr422Video = 5,
}

impl BpgPixelFormat {
    pub fn from_raw(val: u8) -> VlcResult<Self> {
        match val {
            0 => Ok(Self::Grayscale),
            1 => Ok(Self::YCbCr420),
            2 => Ok(Self::YCbCr422),
            3 => Ok(Self::YCbCr444),
            4 => Ok(Self::YCbCr420Video),
            5 => Ok(Self::YCbCr422Video),
            _ => Err(VlcError::InvalidArg(format!("unknown BPG pixel format: {val}"))),
        }
    }
}

/// BPG color space encoded in header byte 5 (`color_space`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum BpgColorSpace {
    YCbCr = 0,
    Rgb = 1,
    YCgCo = 2,
    YCbCrBt709 = 3,
    YCbCrBt2020 = 4,
}

impl BpgColorSpace {
    pub fn from_raw(val: u8) -> VlcResult<Self> {
        match val {
            0 => Ok(Self::YCbCr),
            1 => Ok(Self::Rgb),
            2 => Ok(Self::YCgCo),
            3 => Ok(Self::YCbCrBt709),
            4 => Ok(Self::YCbCrBt2020),
            _ => Err(VlcError::InvalidArg(format!("unknown BPG color space: {val}"))),
        }
    }
}

/// Image metadata returned by `bpg_decoder_get_info` (`BPGImageInfo`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BpgImageInfo {
    pub width: u32,
    pub height: u32,
    pub format: BpgPixelFormat,
    pub has_alpha: bool,
    pub color_space: BpgColorSpace,
    pub bit_depth: u8,
    pub premultiplied_alpha: bool,
    pub has_w_plane: bool,
    pub limited_range: bool,
    pub has_animation: bool,
    pub loop_count: u16,
}

/// Decoded BPG header plus byte offset to the HEVC picture payload.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BpgHeader {
    pub info: BpgImageInfo,
    pub picture_data_length: u32,
    pub extension_data_length: u32,
    pub payload_offset: usize,
}

/// Decode a BPG unsigned base-128 variable-length integer (`ue7`).
pub fn decode_ue7(input: &[u8]) -> VlcResult<(u32, usize)> {
    let mut value: u32 = 0;
    for (idx, &byte) in input.iter().enumerate() {
        if idx >= 5 || value > (u32::MAX >> 7) {
            return Err(VlcError::InvalidArg("ue7 integer overflow".into()));
        }
        value = (value << 7) | u32::from(byte & 0x7F);
        if (byte & 0x80) == 0 {
            return Ok((value, idx + 1));
        }
    }
    Err(VlcError::Eof)
}

/// Parse a BPG bitstream header according to the BPG container specification.
pub fn parse_bpg_header(data: &[u8]) -> VlcResult<BpgHeader> {
    if data.len() < 6 {
        return Err(VlcError::InvalidArg("BPG buffer too short for header".into()));
    }
    if data[0..4] != BPG_MAGIC {
        return Err(VlcError::InvalidArg("invalid BPG magic bytes".into()));
    }

    let b4 = data[4];
    let pixel_format = BpgPixelFormat::from_raw((b4 >> 5) & 0x07)?;
    let alpha1_flag = (b4 & 0x10) != 0;
    let bit_depth_minus_8 = b4 & 0x0F;
    if bit_depth_minus_8 > 6 {
        return Err(VlcError::InvalidArg(format!(
            "unsupported BPG bit depth: {}",
            8 + bit_depth_minus_8
        )));
    }
    let bit_depth = 8 + bit_depth_minus_8;

    let b5 = data[5];
    let color_space = BpgColorSpace::from_raw((b5 >> 4) & 0x0F)?;
    let extension_present = (b5 & 0x08) != 0;
    let alpha2_flag = (b5 & 0x04) != 0;
    let limited_range = (b5 & 0x02) != 0;
    let has_animation = (b5 & 0x01) != 0;

    let has_alpha = alpha1_flag || alpha2_flag;
    let has_w_plane = alpha1_flag && alpha2_flag;
    let premultiplied_alpha = !alpha1_flag && alpha2_flag;

    let mut pos = 6;
    let (width, used) = decode_ue7(&data[pos..])?;
    pos += used;
    let (height, used) = decode_ue7(&data[pos..])?;
    pos += used;
    let (picture_data_length, used) = decode_ue7(&data[pos..])?;
    pos += used;

    if width == 0 || height == 0 {
        return Err(VlcError::InvalidArg("BPG dimensions must be non-zero".into()));
    }

    let mut extension_data_length = 0u32;
    if extension_present {
        let (ext_len, used) = decode_ue7(&data[pos..])?;
        pos += used;
        let ext_len_usize = usize::try_from(ext_len)
            .map_err(|_| VlcError::InvalidArg("extension length overflow".into()))?;
        if pos.saturating_add(ext_len_usize) > data.len() {
            return Err(VlcError::Eof);
        }
        extension_data_length = ext_len;
        pos += ext_len_usize;
    }

    Ok(BpgHeader {
        info: BpgImageInfo {
            width,
            height,
            format: pixel_format,
            has_alpha,
            color_space,
            bit_depth,
            premultiplied_alpha,
            has_w_plane,
            limited_range,
            has_animation,
            loop_count: 0,
        },
        picture_data_length,
        extension_data_length,
        payload_offset: pos,
    })
}

/// Video format description (`video_format_t` subset used by `bpg.c`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BpgVideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
}

/// Elementary stream format (`es_format_t` subset used by `bpg.c`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BpgEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: BpgVideoFormat,
}

/// Decoded video frame (`picture_t` subset produced by `bpg.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BpgPicture {
    pub format: BpgVideoFormat,
    pub pitch: usize,
    pub pixels: Vec<u8>,
    pub progressive: bool,
    pub date: VlcTick,
}

impl BpgPicture {
    /// Allocate a packed RGB24 picture matching `decoder_NewPicture`.
    pub fn new_rgb24(format: BpgVideoFormat) -> VlcResult<Self> {
        let width = usize::try_from(format.width)
            .map_err(|_| VlcError::InvalidArg("width overflow".into()))?;
        let height = usize::try_from(format.height)
            .map_err(|_| VlcError::InvalidArg("height overflow".into()))?;
        let pitch = width
            .checked_mul(BpgOutputFormat::Rgb24.bytes_per_pixel())
            .ok_or(VlcError::NoMem)?;
        let total_bytes = pitch.checked_mul(height).ok_or(VlcError::NoMem)?;
        let mut pixels = Vec::new();
        pixels.try_reserve_exact(total_bytes).map_err(|_| VlcError::NoMem)?;
        pixels.resize(total_bytes, 0);
        Ok(Self {
            format,
            pitch,
            pixels,
            progressive: false,
            date: VLC_TICK_INVALID,
        })
    }
}

/// Abstract `libbpg` decoder backend mirroring `BPGDecoderContext` operations.
pub trait BpgBackend {
    /// Corresponds to `bpg_decoder_decode(ctx, buf, len)`.
    fn decode(&mut self, data: &[u8]) -> VlcResult<()>;

    /// Corresponds to `bpg_decoder_get_info(ctx, &img_info)`.
    fn get_info(&self) -> VlcResult<BpgImageInfo>;

    /// Corresponds to `bpg_decoder_start(ctx, BPG_OUTPUT_FORMAT_RGB24)`.
    fn start(&mut self, output_format: BpgOutputFormat) -> VlcResult<()>;

    /// Corresponds to `bpg_decoder_get_line(ctx, row_ptr)`.
    fn get_line(&mut self, out_row: &mut [u8]) -> VlcResult<()>;

    /// Corresponds to `bpg_decoder_close(ctx)`.
    fn close(&mut self) {}
}

/// Pure-Rust default `libbpg` context that parses BPG container headers and
/// validates bitstream bounds; full HEVC entropy decoding requires an external
/// HEVC/libbpg backend implementation of [`BpgBackend`].
#[derive(Debug, Default)]
pub struct PureRustBpgContext {
    header: Option<BpgHeader>,
    output_format: Option<BpgOutputFormat>,
    current_row: u32,
    closed: bool,
}

impl PureRustBpgContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn header(&self) -> Option<&BpgHeader> {
        self.header.as_ref()
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }
}

impl BpgBackend for PureRustBpgContext {
    fn decode(&mut self, data: &[u8]) -> VlcResult<()> {
        let header = parse_bpg_header(data)?;
        self.header = Some(header);
        self.output_format = None;
        self.current_row = 0;
        Ok(())
    }

    fn get_info(&self) -> VlcResult<BpgImageInfo> {
        self.header
            .as_ref()
            .map(|h| h.info.clone())
            .ok_or_else(|| VlcError::Generic("no decoded BPG image info available".into()))
    }

    fn start(&mut self, output_format: BpgOutputFormat) -> VlcResult<()> {
        if self.header.is_none() {
            return Err(VlcError::Generic("decoder not initialized with a BPG block".into()));
        }
        self.output_format = Some(output_format);
        self.current_row = 0;
        Ok(())
    }

    fn get_line(&mut self, _out_row: &mut [u8]) -> VlcResult<()> {
        let header = self
            .header
            .as_ref()
            .ok_or_else(|| VlcError::Generic("decoder has no active header".into()))?;
        if self.output_format.is_none() {
            return Err(VlcError::Generic("decoder output not started".into()));
        }
        if self.current_row >= header.info.height {
            return Err(VlcError::Eof);
        }
        Err(VlcError::Unsupported(
            "pure-Rust HEVC pixel synthesis requires an attached BpgBackend".into(),
        ))
    }

    fn close(&mut self) {
        self.closed = true;
        self.header = None;
        self.output_format = None;
        self.current_row = 0;
    }
}

/// Private decoder state mirroring `decoder_sys_t` (`struct BPGDecoderContext *p_bpg`).
#[derive(Debug)]
pub struct DecoderSys<B: BpgBackend> {
    pub bpg: B,
}

/// BPG video decoder module instance mirroring `decoder_t` + `decoder_sys_t`.
#[derive(Debug)]
pub struct BpgDecoder<B: BpgBackend = PureRustBpgContext> {
    pub fmt_in: BpgEsFormat,
    pub fmt_out: BpgEsFormat,
    sys: Option<DecoderSys<B>>,
    queued_pictures: Vec<BpgPicture>,
    last_error: Option<String>,
    video_format_update_fail: bool,
}

impl BpgDecoder<PureRustBpgContext> {
    /// Open a BPG decoder with the default pure-Rust container context (`OpenDecoder`).
    pub fn open(fmt_in: BpgEsFormat) -> VlcResult<Self> {
        Self::open_with_backend(fmt_in, PureRustBpgContext::new())
    }
}

impl<B: BpgBackend> BpgDecoder<B> {
    /// Corresponds to `OpenDecoder(vlc_object_t *)` in `modules/codec/bpg.c`.
    pub fn open_with_backend(fmt_in: BpgEsFormat, backend: B) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_BPG {
            return Err(VlcError::Generic(format!(
                "expected VLC_CODEC_BPG ({}), got {}",
                VLC_CODEC_BPG, fmt_in.codec
            )));
        }

        Ok(Self {
            fmt_in,
            fmt_out: BpgEsFormat {
                category: EsCategory::Video,
                ..BpgEsFormat::default()
            },
            sys: Some(DecoderSys { bpg: backend }),
            queued_pictures: Vec::new(),
            last_error: None,
            video_format_update_fail: false,
        })
    }

    /// Borrow the underlying backend context.
    pub fn backend(&self) -> Option<&B> {
        self.sys.as_ref().map(|s| &s.bpg)
    }

    /// Borrow the last diagnostic error recorded during `decode_block` (`msg_Err`).
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Configure whether simulated `decoder_UpdateVideoFormat` fails (for testing/integration).
    pub fn set_video_format_update_fail(&mut self, fail: bool) {
        self.video_format_update_fail = fail;
    }

    /// Drain queued output pictures produced by `decoder_QueueVideo`.
    pub fn take_queued_pictures(&mut self) -> Vec<BpgPicture> {
        std::mem::take(&mut self.queued_pictures)
    }

    /// Corresponds to `DecodeBlock(decoder_t *, block_t *)` in `modules/codec/bpg.c`.
    ///
    /// Consumes `block` (like `block_Release(p_block)`), queues any decoded RGB24
    /// picture on success, and always returns `VLCDEC_SUCCESS` (`0`), matching
    /// upstream VLC behavior.
    pub fn decode_block(&mut self, block: Option<VlcFrame>) -> i32 {
        self.last_error = None;

        let Some(block) = block else {
            // No Drain in upstream `bpg.c`.
            return VLCDEC_SUCCESS;
        };

        if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            self.last_error = Some("corrupted input block".into());
            return VLCDEC_SUCCESS;
        }

        let Some(sys) = self.sys.as_mut() else {
            self.last_error = Some("decoder already closed".into());
            return VLCDEC_SUCCESS;
        };

        if let Err(err) = sys.bpg.decode(&block.data) {
            self.last_error = Some(format!("Could not decode block: {err}"));
            return VLCDEC_SUCCESS;
        }

        let img_info = match sys.bpg.get_info() {
            Ok(info) => info,
            Err(err) => {
                self.last_error = Some(format!("Could not get info for decoder: {err}"));
                return VLCDEC_SUCCESS;
            }
        };

        if let Err(err) = sys.bpg.start(BpgOutputFormat::Rgb24) {
            self.last_error = Some(format!("Could not start decoder: {err}"));
            return VLCDEC_SUCCESS;
        }

        // Set output properties matching `bpg.c` lines 121-128.
        self.fmt_out.category = EsCategory::Video;
        self.fmt_out.codec = VLC_CODEC_RGB24;
        self.fmt_out.video = BpgVideoFormat {
            chroma: VLC_CODEC_RGB24,
            width: img_info.width,
            height: img_info.height,
            visible_width: img_info.width,
            visible_height: img_info.height,
            sar: VlcRational::new(1, 1),
        };

        // Corresponds to `decoder_UpdateVideoFormat(p_dec)`.
        if self.video_format_update_fail {
            self.last_error = Some("decoder_UpdateVideoFormat failed".into());
            return VLCDEC_SUCCESS;
        }

        // Corresponds to `decoder_NewPicture(p_dec)`.
        let mut pic = match BpgPicture::new_rgb24(self.fmt_out.video.clone()) {
            Ok(pic) => pic,
            Err(err) => {
                self.last_error = Some(format!("Could not allocate picture: {err}"));
                return VLCDEC_SUCCESS;
            }
        };

        pic.progressive = true;

        let row_bytes = match usize::try_from(img_info.width)
            .ok()
            .and_then(|w| w.checked_mul(BpgOutputFormat::Rgb24.bytes_per_pixel()))
        {
            Some(bytes) => bytes,
            None => {
                self.last_error = Some("row byte width overflow".into());
                return VLCDEC_SUCCESS;
            }
        };

        let img_height = match usize::try_from(img_info.height) {
            Ok(h) => h,
            Err(_) => {
                self.last_error = Some("image height overflow".into());
                return VLCDEC_SUCCESS;
            }
        };

        for row in 0..img_height {
            let offset = row * pic.pitch;
            let row_slice = &mut pic.pixels[offset..offset + row_bytes];
            if let Err(err) = sys.bpg.get_line(row_slice) {
                self.last_error = Some(format!("Could not decode line: {err}"));
                return VLCDEC_SUCCESS;
            }
        }

        pic.date = if block.pts != VLC_TICK_INVALID {
            block.pts
        } else {
            block.dts
        };

        self.queued_pictures.push(pic);
        VLCDEC_SUCCESS
    }

    /// Corresponds to `CloseDecoder(vlc_object_t *)` in `modules/codec/bpg.c`.
    pub fn close(mut self) {
        if let Some(mut sys) = self.sys.take() {
            sys.bpg.close();
        }
    }
}

impl<B: BpgBackend> Drop for BpgDecoder<B> {
    fn drop(&mut self) {
        if let Some(mut sys) = self.sys.take() {
            sys.bpg.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    #[derive(Debug)]
    struct StubRgb24Backend {
        info: BpgImageInfo,
        rows: Vec<Vec<u8>>,
        cursor: usize,
        fail_decode: bool,
        fail_line_at: Option<usize>,
        closed_flag: Rc<Cell<bool>>,
    }

    impl StubRgb24Backend {
        fn new(width: u32, height: u32, closed_flag: Rc<Cell<bool>>) -> Self {
            let mut rows = Vec::with_capacity(height as usize);
            for y in 0..height {
                let mut row = Vec::with_capacity((width * 3) as usize);
                for x in 0..width {
                    row.push((x & 0xFF) as u8);
                    row.push((y & 0xFF) as u8);
                    row.push(((x ^ y) & 0xFF) as u8);
                }
                rows.push(row);
            }
            Self {
                info: BpgImageInfo {
                    width,
                    height,
                    format: BpgPixelFormat::YCbCr444,
                    has_alpha: false,
                    color_space: BpgColorSpace::Rgb,
                    bit_depth: 8,
                    premultiplied_alpha: false,
                    has_w_plane: false,
                    limited_range: false,
                    has_animation: false,
                    loop_count: 0,
                },
                rows,
                cursor: 0,
                fail_decode: false,
                fail_line_at: None,
                closed_flag,
            }
        }
    }

    impl BpgBackend for StubRgb24Backend {
        fn decode(&mut self, data: &[u8]) -> VlcResult<()> {
            if self.fail_decode || data.is_empty() {
                return Err(VlcError::Generic("decode failure".into()));
            }
            self.cursor = 0;
            Ok(())
        }

        fn get_info(&self) -> VlcResult<BpgImageInfo> {
            Ok(self.info.clone())
        }

        fn start(&mut self, output_format: BpgOutputFormat) -> VlcResult<()> {
            if output_format != BpgOutputFormat::Rgb24 {
                return Err(VlcError::Unsupported("expected RGB24".into()));
            }
            self.cursor = 0;
            Ok(())
        }

        fn get_line(&mut self, out_row: &mut [u8]) -> VlcResult<()> {
            if self.fail_line_at == Some(self.cursor) {
                return Err(VlcError::Io("line error".into()));
            }
            let src = self.rows.get(self.cursor).ok_or(VlcError::Eof)?;
            if out_row.len() != src.len() {
                return Err(VlcError::InvalidArg("row length mismatch".into()));
            }
            out_row.copy_from_slice(src);
            self.cursor += 1;
            Ok(())
        }

        fn close(&mut self) {
            self.closed_flag.set(true);
        }
    }

    #[test]
    fn open_decoder_rejects_non_bpg_codec() {
        assert_eq!(VLC_CODEC_BPG.to_bytes(), [b'B', b'P', b'G', 0xFB]);
        assert_eq!(VLC_CODEC_RGB24.to_bytes(), *b"RV24");
        assert_eq!(BPG_MODULE_PRIORITY, 60);

        let wrong_fmt = BpgEsFormat {
            category: EsCategory::Video,
            codec: VLC_CODEC_RGB24,
            video: BpgVideoFormat::default(),
        };
        assert!(BpgDecoder::open(wrong_fmt).is_err());

        let valid_fmt = BpgEsFormat {
            category: EsCategory::Video,
            codec: VLC_CODEC_BPG,
            video: BpgVideoFormat::default(),
        };
        assert!(BpgDecoder::open(valid_fmt).is_ok());
    }

    #[test]
    fn parse_bpg_header_decodes_ue7_and_flags() {
        // BPG magic + format=4:2:0(1<<5)|bit_depth=8(0) + color=YCbCr(0)|limited_range(0x02)
        // width=320 (0x82, 0x40), height=240 (0x81, 0x70), payload_len=16 (0x10)
        let bytes = [
            0x42, 0x50, 0x47, 0xFB, 0x20, 0x02, 0x82, 0x40, 0x81, 0x70, 0x10, 0xAA, 0xBB,
        ];
        let hdr = parse_bpg_header(&bytes).expect("valid BPG header");
        assert_eq!(hdr.info.width, 320);
        assert_eq!(hdr.info.height, 240);
        assert_eq!(hdr.info.format, BpgPixelFormat::YCbCr420);
        assert_eq!(hdr.info.color_space, BpgColorSpace::YCbCr);
        assert_eq!(hdr.info.bit_depth, 8);
        assert!(hdr.info.limited_range);
        assert!(!hdr.info.has_alpha);
        assert_eq!(hdr.picture_data_length, 16);
        assert_eq!(hdr.payload_offset, 11);

        assert!(parse_bpg_header(b"NOTBPG").is_err());
    }

    #[test]
    fn decode_block_outputs_rgb24_and_timestamps() {
        let closed = Rc::new(Cell::new(false));
        let backend = StubRgb24Backend::new(4, 3, Rc::clone(&closed));
        let fmt_in = BpgEsFormat {
            category: EsCategory::Video,
            codec: VLC_CODEC_BPG,
            video: BpgVideoFormat::default(),
        };
        let mut dec = BpgDecoder::open_with_backend(fmt_in, backend).unwrap();

        let mut frame1 = VlcFrame::new(vec![0x42, 0x50, 0x47, 0xFB]);
        frame1.pts = vlc_tick_from_ms(125);
        frame1.dts = vlc_tick_from_ms(100);
        assert_eq!(dec.decode_block(Some(frame1)), VLCDEC_SUCCESS);

        // Second frame with invalid PTS falls back to DTS.
        let mut frame2 = VlcFrame::new(vec![0x42, 0x50, 0x47, 0xFB]);
        frame2.pts = VLC_TICK_INVALID;
        frame2.dts = vlc_tick_from_ms(250);
        assert_eq!(dec.decode_block(Some(frame2)), VLCDEC_SUCCESS);

        let pics = dec.take_queued_pictures();
        assert_eq!(pics.len(), 2);
        assert_eq!(dec.fmt_out.codec, VLC_CODEC_RGB24);
        assert_eq!(dec.fmt_out.video.sar, VlcRational::new(1, 1));
        assert_eq!(pics[0].format.width, 4);
        assert_eq!(pics[0].format.height, 3);
        assert_eq!(pics[0].pitch, 12);
        assert!(pics[0].progressive);
        assert_eq!(pics[0].date, vlc_tick_from_ms(125));
        assert_eq!(pics[1].date, vlc_tick_from_ms(250));
        // Pixel (x=2, y=1) at offset 1*12 + 2*3 = 18 -> (2, 1, 3).
        assert_eq!(&pics[0].pixels[18..21], &[2, 1, 3]);

        dec.close();
        assert!(closed.get());
    }

    #[test]
    fn decode_block_handles_drain_corrupted_and_line_errors() {
        let closed = Rc::new(Cell::new(false));
        let mut backend = StubRgb24Backend::new(2, 2, Rc::clone(&closed));
        backend.fail_line_at = Some(1);
        let fmt_in = BpgEsFormat {
            category: EsCategory::Video,
            codec: VLC_CODEC_BPG,
            video: BpgVideoFormat::default(),
        };
        let mut dec = BpgDecoder::open_with_backend(fmt_in, backend).unwrap();

        // Drain (None) succeeds with no picture.
        assert_eq!(dec.decode_block(None), VLCDEC_SUCCESS);
        assert!(dec.take_queued_pictures().is_empty());

        // Corrupted block is discarded with VLCDEC_SUCCESS.
        let mut corrupted = VlcFrame::new(vec![1, 2, 3]);
        corrupted.flags = BLOCK_FLAG_CORRUPTED;
        assert_eq!(dec.decode_block(Some(corrupted)), VLCDEC_SUCCESS);
        assert!(dec.last_error().is_some());
        assert!(dec.take_queued_pictures().is_empty());

        // Line failure aborts queuing and records error.
        let frame = VlcFrame::new(vec![0x42, 0x50, 0x47, 0xFB]);
        assert_eq!(dec.decode_block(Some(frame)), VLCDEC_SUCCESS);
        assert!(dec.last_error().unwrap().contains("Could not decode line"));
        assert!(dec.take_queued_pictures().is_empty());
    }
}
