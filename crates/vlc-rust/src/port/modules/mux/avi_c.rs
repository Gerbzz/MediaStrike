//! Pure-Rust port of `videolan/vlc` `modules/mux/avi.c` (AVI RIFF muxer).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/mux/avi.c` (~943 LOC), with inline
//!   `WAVEFORMATEX` / `VLC_BITMAPINFOHEADER` / `CreateBitmapInfoHeader`
//!   definitions from `include/vlc_codecs.h`, `include/vlc_boxes.h`,
//!   `include/vlc_frame.h`, `include/vlc_fourcc.h`, and
//!   `modules/demux/avi/bitmapinfoheader.h`.
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later (Copyright (C) 2001-2009 VLC authors and VideoLAN).

use std::io::{Seek, SeekFrom, Write};

use crate::prelude::*;

/// Module configuration prefix (`SOUT_CFG_PREFIX`).
pub const SOUT_CFG_PREFIX: &str = "sout-avi-";

/// Default AVI header buffer reservation (`HDR_BASE_SIZE`).
pub const HDR_BASE_SIZE: usize = 512;

/// Maximum number of streams supported by the AVI muxer.
pub const MAX_AVI_STREAMS: usize = 100;

/// Initial `idx1` entry capacity preallocated on open.
pub const INITIAL_IDX1_CAPACITY: usize = 10_000;

/// Flags in `avih` (`AVIF_*`).
pub const AVIF_HASINDEX: u32 = 0x0000_0010;
pub const AVIF_ISINTERLEAVED: u32 = 0x0000_0100;
pub const AVIF_TRUSTCKTYPE: u32 = 0x0000_0800;

/// Flags in `idx1` (`AVIIF_*`).
pub const AVIIF_KEYFRAME: u32 = 0x0000_0010;

/// Frame flags from `vlc_frame.h` / `vlc_block.h`.
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
pub const BLOCK_FLAG_TYPE_P: u32 = 0x0004;
pub const BLOCK_FLAG_TYPE_B: u32 = 0x0008;
pub const BLOCK_FLAG_TYPE_PB: u32 = 0x0010;
pub const BLOCK_FLAG_TYPE_MASK: u32 =
    BLOCK_FLAG_TYPE_I | BLOCK_FLAG_TYPE_P | BLOCK_FLAG_TYPE_B | BLOCK_FLAG_TYPE_PB;

/// Bitmap compression constants (`BI_*`) from `bitmapinfoheader.h`.
pub const BI_RGB: u32 = 0x0000;
pub const BI_RLE8: u32 = 0x0001;
pub const BI_RLE4: u32 = 0x0002;
pub const BI_BITFIELDS: u32 = 0x0003;
pub const BI_JPEG: u32 = 0x0004;
pub const BI_PNG: u32 = 0x0005;

/// WAVE format tag constants (`WAVE_FORMAT_*`) from `vlc_codecs.h`.
pub const WAVE_FORMAT_UNKNOWN: u16 = 0x0000;
pub const WAVE_FORMAT_PCM: u16 = 0x0001;
pub const WAVE_FORMAT_ALAW: u16 = 0x0006;
pub const WAVE_FORMAT_MULAW: u16 = 0x0007;
pub const WAVE_FORMAT_MPEG: u16 = 0x0050;
pub const WAVE_FORMAT_MPEGLAYER3: u16 = 0x0055;
pub const WAVE_FORMAT_WMA1: u16 = 0x0160;
pub const WAVE_FORMAT_WMA2: u16 = 0x0161;
pub const WAVE_FORMAT_WMAP: u16 = 0x0162;
pub const WAVE_FORMAT_WMAL: u16 = 0x0163;
pub const WAVE_FORMAT_A52: u16 = 0x2000;

/// Audio codec FourCCs used by the AVI muxer.
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_MP2: VlcFourcc = VlcFourcc::from_bytes(*b"mp2 ");
pub const VLC_CODEC_WMA1: VlcFourcc = VlcFourcc::from_bytes(*b"WMA1");
pub const VLC_CODEC_WMA2: VlcFourcc = VlcFourcc::from_bytes(*b"WMA2");
pub const VLC_CODEC_WMAP: VlcFourcc = VlcFourcc::from_bytes(*b"WMAP");
pub const VLC_CODEC_WMAL: VlcFourcc = VlcFourcc::from_bytes(*b"WMAL");
pub const VLC_CODEC_ALAW: VlcFourcc = VlcFourcc::from_bytes(*b"alaw");
pub const VLC_CODEC_MULAW: VlcFourcc = VlcFourcc::from_bytes(*b"mlaw");
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");

/// Video codec & chroma FourCCs used by `avi.c` and `CreateBitmapInfoHeader`.
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const FOURCC_XVID: VlcFourcc = VlcFourcc::from_bytes(*b"XVID");
pub const VLC_CODEC_RGBP: VlcFourcc = VlcFourcc::from_bytes(*b"RGBP");
pub const VLC_CODEC_GREY: VlcFourcc = VlcFourcc::from_bytes(*b"GREY");
pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_RGBX: VlcFourcc = VlcFourcc::from_bytes(*b"RGBX");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_XBGR: VlcFourcc = VlcFourcc::from_bytes(*b"XBGR");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");
pub const VLC_CODEC_RGB565LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_BGR565LE: VlcFourcc = VlcFourcc::from_bytes(*b"BL16");
pub const VLC_CODEC_RGB555LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");
pub const VLC_CODEC_BGR555LE: VlcFourcc = VlcFourcc::from_bytes(*b"BL15");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");

#[derive(Debug, Copy, Clone)]
struct BitmapRgbMask {
    codec: VlcFourcc,
    rmask: u32,
    gmask: u32,
    bmask: u32,
    amask: u32,
    depth: u16,
}

const BITMAP_RGB_MASKS: &[BitmapRgbMask] = &[
    BitmapRgbMask { codec: VLC_CODEC_XRGB, rmask: 0x00ff_0000, gmask: 0x0000_ff00, bmask: 0x0000_00ff, amask: 0x0000_0000, depth: 32 },
    BitmapRgbMask { codec: VLC_CODEC_XBGR, rmask: 0x0000_00ff, gmask: 0x0000_ff00, bmask: 0x00ff_0000, amask: 0x0000_0000, depth: 32 },
    BitmapRgbMask { codec: VLC_CODEC_RGBX, rmask: 0xff00_0000, gmask: 0x00ff_0000, bmask: 0x0000_ff00, amask: 0x0000_0000, depth: 32 },
    BitmapRgbMask { codec: VLC_CODEC_BGRX, rmask: 0x0000_ff00, gmask: 0x00ff_0000, bmask: 0xff00_0000, amask: 0x0000_0000, depth: 32 },
    BitmapRgbMask { codec: VLC_CODEC_ARGB, rmask: 0x00ff_0000, gmask: 0x0000_ff00, bmask: 0x0000_00ff, amask: 0xff00_0000, depth: 32 },
    BitmapRgbMask { codec: VLC_CODEC_ABGR, rmask: 0x0000_00ff, gmask: 0x0000_ff00, bmask: 0x00ff_0000, amask: 0xff00_0000, depth: 32 },
    BitmapRgbMask { codec: VLC_CODEC_RGBA, rmask: 0xff00_0000, gmask: 0x00ff_0000, bmask: 0x0000_ff00, amask: 0x0000_00ff, depth: 32 },
    BitmapRgbMask { codec: VLC_CODEC_BGRA, rmask: 0x0000_ff00, gmask: 0x00ff_0000, bmask: 0xff00_0000, amask: 0x0000_00ff, depth: 32 },
    BitmapRgbMask { codec: VLC_CODEC_RGB24, rmask: 0x00ff_0000, gmask: 0x0000_ff00, bmask: 0x0000_00ff, amask: 0x0000_0000, depth: 24 },
    BitmapRgbMask { codec: VLC_CODEC_BGR24, rmask: 0x0000_00ff, gmask: 0x0000_ff00, bmask: 0x00ff_0000, amask: 0x0000_0000, depth: 24 },
    BitmapRgbMask { codec: VLC_CODEC_RGB565LE, rmask: 0x0000_f800, gmask: 0x0000_07e0, bmask: 0x0000_001f, amask: 0x0000_0000, depth: 16 },
    BitmapRgbMask { codec: VLC_CODEC_BGR565LE, rmask: 0x0000_001f, gmask: 0x0000_07e0, bmask: 0x0000_f800, amask: 0x0000_0000, depth: 16 },
    BitmapRgbMask { codec: VLC_CODEC_RGB555LE, rmask: 0x0000_7c00, gmask: 0x0000_03e0, bmask: 0x0000_001f, amask: 0x0000_0000, depth: 15 },
    BitmapRgbMask { codec: VLC_CODEC_BGR555LE, rmask: 0x0000_001f, gmask: 0x0000_03e0, bmask: 0x0000_7c00, amask: 0x0000_0000, depth: 15 },
];

/// `VLC_BITMAPINFOHEADER` representation (40 bytes serialized little-endian).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VlcBitmapInfoHeader {
    pub bi_size: u32,
    pub bi_width: u32,
    pub bi_height: u32,
    pub bi_planes: u16,
    pub bi_bit_count: u16,
    pub bi_compression: u32,
    pub bi_size_image: u32,
    pub bi_x_pels_per_meter: u32,
    pub bi_y_pels_per_meter: u32,
    pub bi_clr_used: u32,
    pub bi_clr_important: u32,
}

impl VlcBitmapInfoHeader {
    pub const SIZE: usize = 40;
}

/// `WAVEFORMATEX` representation (18 bytes serialized little-endian).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WaveFormatEx {
    pub w_format_tag: u16,
    pub n_channels: u16,
    pub n_samples_per_sec: u32,
    pub n_avg_bytes_per_sec: u32,
    pub n_block_align: u16,
    pub w_bits_per_sample: u16,
    pub cb_size: u16,
}

impl WaveFormatEx {
    pub const SIZE: usize = 18;
}

/// Codec-specific stream header payload (`video` vs `audio`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AviStreamFormat {
    Video {
        bih: VlcBitmapInfoHeader,
        bitmap_extra: Vec<u8>,
    },
    Audio {
        wf: WaveFormatEx,
        wav_extra: Vec<u8>,
    },
}

/// Per-stream AVI muxer state (`avi_stream_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct AviStream {
    pub cat: EsCategory,
    pub fcc: [u8; 4],
    pub duration: VlcTick,
    pub frames: i32,
    pub totalsize: i64,
    pub fps: f32,
    pub bitrate: i32,
    pub format: AviStreamFormat,
}

/// Single `idx1` index record (`avi_idx1_entry_t`, 16 bytes serialized).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AviIdx1Entry {
    pub fcc: [u8; 4],
    pub flags: u32,
    pub pos: u32,
    pub length: u32,
}

/// `INFO` LIST chunk metadata corresponding to `sout-avi-*` module options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AviInfoMetadata {
    pub artist: Option<String>,
    pub comment: Option<String>,
    pub copyright: Option<String>,
    pub date: Option<String>,
    pub genre: Option<String>,
    pub name: Option<String>,
    pub keywords: Option<String>,
    pub subject: Option<String>,
    pub encoder: Option<String>,
}

impl Default for AviInfoMetadata {
    fn default() -> Self {
        Self {
            artist: None,
            comment: None,
            copyright: None,
            date: None,
            genre: None,
            name: None,
            keywords: None,
            subject: None,
            encoder: Some("VLC Media Player".to_string()),
        }
    }
}

/// Stream format parameters provided to [`AviMux::add_stream`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AviStreamInputConfig {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: Option<VlcFourcc>,
    pub bitrate: u32,
    pub extra: Vec<u8>,
    pub channels: u16,
    pub rate: u32,
    pub blockalign: u16,
    pub visible_width: u32,
    pub visible_height: u32,
    pub palette: Vec<[u8; 4]>,
}

impl Default for AviStreamInputConfig {
    fn default() -> Self {
        Self {
            cat: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            original_fourcc: None,
            bitrate: 0,
            extra: Vec::new(),
            channels: 0,
            rate: 0,
            blockalign: 0,
            visible_width: 0,
            visible_height: 0,
            palette: Vec::new(),
        }
    }
}

/// Muxer control queries (`MUX_CAN_ADD_STREAM_WHILE_MUXING`, `MUX_GET_MIME`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AviControlQuery {
    CanAddStreamWhileMuxing,
    GetMime,
}

/// Response to [`AviMux::control`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AviControlResult {
    CanAddStreamWhileMuxing(bool),
    Mime(&'static str),
}

/// Byte/box writer mirroring VLC's `bo_t` (`include/vlc_boxes.h`).
#[derive(Debug, Clone, Default)]
pub struct BoxWriter {
    buf: Vec<u8>,
}

impl BoxWriter {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            buf: Vec::with_capacity(capacity),
        }
    }

    pub fn len(&self) -> usize {
        self.buf.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.buf
    }

    pub fn into_vec(self) -> Vec<u8> {
        self.buf
    }

    pub fn add_u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    pub fn add_u16_le(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn add_u32_le(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn add_u32_be(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    pub fn set_u32_le(&mut self, offset: usize, v: u32) {
        if offset + 4 <= self.buf.len() {
            self.buf[offset..offset + 4].copy_from_slice(&v.to_le_bytes());
        }
    }

    pub fn add_mem(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    pub fn add_fourcc(&mut self, fcc: &[u8; 4]) {
        self.buf.extend_from_slice(fcc);
    }

    /// Begins a RIFF box (`AVI_BOX_ENTER`), returning the offset of its 32-bit LE size field.
    pub fn enter_box(&mut self, fcc: &[u8; 4]) -> usize {
        self.add_fourcc(fcc);
        let size_offset = self.buf.len();
        self.add_u32_le(0);
        size_offset
    }

    /// Begins a RIFF `LIST` box (`AVI_BOX_ENTER_LIST`), returning the size field offset.
    pub fn enter_list(&mut self, list_fcc: &[u8; 4]) -> usize {
        let size_offset = self.enter_box(b"LIST");
        self.add_fourcc(list_fcc);
        size_offset
    }

    /// Finishes a RIFF box (`AVI_BOX_EXIT`), aligning to 2 bytes and patching its size.
    pub fn exit_box(&mut self, size_offset: usize) {
        if (self.buf.len() & 0x01) != 0 {
            self.add_u8(0);
        }
        let payload_len = self.buf.len().saturating_sub(size_offset + 4) as u32;
        self.set_u32_le(size_offset, payload_len);
    }
}

/// Returns the bits-per-pixel for uncompressed chromas recognized by `CreateBitmapInfoHeader`.
fn chroma_bit_count(codec: VlcFourcc) -> u16 {
    if let Some(m) = BITMAP_RGB_MASKS.iter().find(|m| m.codec == codec) {
        // VLC_CODEC_RGB555LE has pixel_size == 2 (16 bits per pixel in memory),
        // while its mask depth is 15. `desc->pixel_size * 8` yields 16.
        return if m.depth == 15 { 16 } else { m.depth };
    }
    if codec == VLC_CODEC_RGBP || codec == VLC_CODEC_GREY {
        return 8;
    }
    0
}

/// Port of `CreateBitmapInfoHeader` from `modules/demux/avi/bitmapinfoheader.h`.
pub fn create_bitmap_info_header(
    fmt: &AviStreamInputConfig,
) -> VlcResult<(VlcBitmapInfoHeader, Vec<u8>)> {
    let bi_bit_count = chroma_bit_count(fmt.codec);
    let mut has_alpha = false;
    let bi_compression = if fmt.codec == VLC_CODEC_XRGB
        || fmt.codec == VLC_CODEC_BGR24
        || fmt.codec == VLC_CODEC_BGR565LE
        || fmt.codec == VLC_CODEC_BGR555LE
        || fmt.codec == VLC_CODEC_RGBP
        || fmt.codec == VLC_CODEC_GREY
    {
        BI_RGB
    } else if fmt.codec == VLC_CODEC_BGRX
        || fmt.codec == VLC_CODEC_XBGR
        || fmt.codec == VLC_CODEC_RGBX
    {
        BI_BITFIELDS
    } else if fmt.codec == VLC_CODEC_BGRA
        || fmt.codec == VLC_CODEC_RGBA
        || fmt.codec == VLC_CODEC_ARGB
        || fmt.codec == VLC_CODEC_ABGR
    {
        has_alpha = true;
        BI_BITFIELDS
    } else if fmt.codec == VLC_CODEC_RGB24 {
        return Err(VlcError::InvalidArg("RGB24 cannot be stored directly in BMP".into()));
    } else if fmt.codec == VLC_CODEC_MP4V {
        FOURCC_XVID.0
    } else {
        match fmt.original_fourcc {
            Some(orig) if orig.0 != 0 => orig.0,
            _ => fmt.codec.0,
        }
    };

    let mut bih = VlcBitmapInfoHeader {
        bi_size: VlcBitmapInfoHeader::SIZE as u32,
        bi_width: fmt.visible_width,
        bi_height: fmt.visible_height,
        bi_planes: 1,
        bi_bit_count,
        bi_compression,
        bi_size_image: 0,
        bi_x_pels_per_meter: 0,
        bi_y_pels_per_meter: 0,
        bi_clr_used: 0,
        bi_clr_important: 0,
    };

    let mut extra = Vec::new();
    if bi_compression == BI_BITFIELDS {
        let mask = BITMAP_RGB_MASKS
            .iter()
            .find(|m| m.codec == fmt.codec)
            .ok_or_else(|| VlcError::InvalidArg("missing RGB bitfield mask for codec".into()))?;
        extra.extend_from_slice(&mask.rmask.to_le_bytes());
        extra.extend_from_slice(&mask.gmask.to_le_bytes());
        extra.extend_from_slice(&mask.bmask.to_le_bytes());
        if has_alpha {
            extra.extend_from_slice(&mask.amask.to_le_bytes());
        }
    } else if fmt.codec == VLC_CODEC_RGBP {
        let count = fmt.palette.len().min(256);
        extra.reserve(count * 4);
        for entry in &fmt.palette[..count] {
            extra.push(entry[0]);
            extra.push(entry[1]);
            extra.push(entry[2]);
            extra.push(0);
        }
        bih.bi_clr_used = count as u32;
    } else if !fmt.extra.is_empty() {
        bih.bi_size += fmt.extra.len() as u32;
        extra.extend_from_slice(&fmt.extra);
    }

    Ok((bih, extra))
}

/// Pure-Rust AVI RIFF muxer (`sout_mux_t` + `sout_mux_sys_t`).
#[derive(Debug, Clone)]
pub struct AviMux {
    write_header: bool,
    stream_video: Option<usize>,
    movi_size: u32,
    streams: Vec<AviStream>,
    idx1: Vec<AviIdx1Entry>,
    idx1_size: u32,
    info: AviInfoMetadata,
    closed: bool,
}

impl Default for AviMux {
    fn default() -> Self {
        Self::new(AviInfoMetadata::default())
    }
}

impl AviMux {
    /// Opens a new AVI muxer instance (port of `Open`).
    pub fn new(info: AviInfoMetadata) -> Self {
        Self {
            write_header: true,
            stream_video: None,
            movi_size: 0,
            streams: Vec::new(),
            idx1: Vec::with_capacity(INITIAL_IDX1_CAPACITY),
            idx1_size: 0,
            info,
            closed: false,
        }
    }

    /// Returns whether the initial RIFF header still needs to be emitted.
    pub fn needs_header(&self) -> bool {
        self.write_header
    }

    /// Returns the number of registered streams.
    pub fn stream_count(&self) -> usize {
        self.streams.len()
    }

    /// Returns read-only access to the registered streams.
    pub fn streams(&self) -> &[AviStream] {
        &self.streams
    }

    /// Returns the accumulated `idx1` entries.
    pub fn idx1_entries(&self) -> &[AviIdx1Entry] {
        &self.idx1
    }

    /// Returns the current `movi` payload byte count.
    pub fn movi_size(&self) -> u32 {
        self.movi_size
    }

    /// Port of `Control`.
    pub fn control(&self, query: AviControlQuery) -> VlcResult<AviControlResult> {
        match query {
            AviControlQuery::CanAddStreamWhileMuxing => {
                Ok(AviControlResult::CanAddStreamWhileMuxing(false))
            }
            AviControlQuery::GetMime => Ok(AviControlResult::Mime("video/avi")),
        }
    }

    /// Adds an audio or video elementary stream (port of `AddStream`), returning its stream index.
    pub fn add_stream(&mut self, input: &AviStreamInputConfig) -> VlcResult<usize> {
        let stream_idx = self.streams.len();
        if stream_idx >= MAX_AVI_STREAMS {
            return Err(VlcError::Generic("too many streams".into()));
        }

        let d0 = b'0' + (stream_idx / 10) as u8;
        let d1 = b'0' + (stream_idx % 10) as u8;

        let format = match input.cat {
            EsCategory::Audio => {
                let cb_size = u16::try_from(input.extra.len())
                    .map_err(|_| VlcError::InvalidArg("audio extradata exceeds u16::MAX".into()))?;
                let mut wf = WaveFormatEx {
                    w_format_tag: WAVE_FORMAT_UNKNOWN,
                    n_channels: input.channels,
                    n_samples_per_sec: input.rate,
                    n_avg_bytes_per_sec: input.bitrate / 8,
                    n_block_align: input.blockalign,
                    w_bits_per_sample: 0,
                    cb_size,
                };

                if input.codec == VLC_CODEC_A52 {
                    wf.w_format_tag = WAVE_FORMAT_A52;
                    wf.n_block_align = 1;
                } else if input.codec == VLC_CODEC_MP3 {
                    wf.w_format_tag = WAVE_FORMAT_MPEGLAYER3;
                    wf.n_block_align = 1;
                } else if input.codec == VLC_CODEC_MPGA || input.codec == VLC_CODEC_MP2 {
                    wf.w_format_tag = WAVE_FORMAT_MPEG;
                    wf.n_block_align = 1;
                } else if input.codec == VLC_CODEC_WMA1 {
                    wf.w_format_tag = WAVE_FORMAT_WMA1;
                } else if input.codec == VLC_CODEC_WMA2 {
                    wf.w_format_tag = WAVE_FORMAT_WMA2;
                } else if input.codec == VLC_CODEC_WMAP {
                    wf.w_format_tag = WAVE_FORMAT_WMAP;
                } else if input.codec == VLC_CODEC_WMAL {
                    wf.w_format_tag = WAVE_FORMAT_WMAL;
                } else if input.codec == VLC_CODEC_ALAW {
                    wf.w_format_tag = WAVE_FORMAT_ALAW;
                } else if input.codec == VLC_CODEC_MULAW {
                    wf.w_format_tag = WAVE_FORMAT_MULAW;
                } else if input.codec == VLC_CODEC_U8 {
                    Self::configure_pcm(&mut wf, 8);
                } else if input.codec == VLC_CODEC_S16L {
                    Self::configure_pcm(&mut wf, 16);
                } else if input.codec == VLC_CODEC_S24L {
                    Self::configure_pcm(&mut wf, 24);
                } else if input.codec == VLC_CODEC_S32L {
                    Self::configure_pcm(&mut wf, 32);
                } else {
                    return Err(VlcError::Unsupported(format!(
                        "unsupported audio codec {} for AVI mux",
                        input.codec
                    )));
                }

                AviStreamFormat::Audio {
                    wf,
                    wav_extra: input.extra.clone(),
                }
            }
            EsCategory::Video => {
                if self.stream_video.is_none() {
                    self.stream_video = Some(stream_idx);
                }
                let (bih, bitmap_extra) = create_bitmap_info_header(input)?;
                AviStreamFormat::Video { bih, bitmap_extra }
            }
            _ => {
                return Err(VlcError::Unsupported(
                    "only audio and video streams are supported in AVI mux".into(),
                ));
            }
        };

        let fcc = match input.cat {
            EsCategory::Audio => [d0, d1, b'w', b'b'],
            EsCategory::Video => [d0, d1, b'd', b'c'],
            _ => unreachable!(),
        };

        self.streams.push(AviStream {
            cat: input.cat,
            fcc,
            duration: 0,
            frames: 0,
            totalsize: 0,
            fps: 25.0,
            bitrate: 128 * 1024,
            format,
        });

        Ok(stream_idx)
    }

    fn configure_pcm(wf: &mut WaveFormatEx, bits: u16) {
        let bytes_per_sample = (bits / 8) as u32;
        wf.w_format_tag = WAVE_FORMAT_PCM;
        wf.n_block_align = wf.n_channels.saturating_mul(bits / 8);
        wf.w_bits_per_sample = bits;
        wf.n_avg_bytes_per_sec = bytes_per_sample
            .saturating_mul(wf.n_samples_per_sec)
            .saturating_mul(wf.n_channels as u32);
    }

    /// Port of `DelStream` (no-op stream handle release in pure Rust).
    pub fn del_stream(&mut self, stream_idx: usize) -> VlcResult<()> {
        if stream_idx >= self.streams.len() {
            return Err(VlcError::InvalidArg("invalid stream index".into()));
        }
        Ok(())
    }

    /// Port of `PrepareSamples`: prepends XVID extradata to the first video frame.
    pub fn prepare_samples(stream: &AviStream, frame: &mut VlcFrame) {
        if stream.frames == 0
            && stream.cat == EsCategory::Video
            && let AviStreamFormat::Video { bih, bitmap_extra } = &stream.format
            && bih.bi_compression == FOURCC_XVID.0
            && !bitmap_extra.is_empty()
        {
            let mut combined = Vec::with_capacity(bitmap_extra.len() + frame.data.len());
            combined.extend_from_slice(bitmap_extra);
            combined.extend_from_slice(&frame.data);
            frame.data = combined;
        }
    }

    /// Ensures the initial RIFF header has been written to `out`.
    pub fn ensure_header_written<W: Write>(&mut self, out: &mut W) -> VlcResult<()> {
        if self.write_header {
            let hdr = self.header_create_riff();
            out.write_all(&hdr)
                .map_err(|e| VlcError::Io(e.to_string()))?;
            self.write_header = false;
        }
        Ok(())
    }

    /// Muxes a batch of frames for one stream (port of the inner `Mux` loop).
    pub fn mux_stream<W: Write>(
        &mut self,
        stream_idx: usize,
        mut frames: Vec<VlcFrame>,
        out: &mut W,
    ) -> VlcResult<()> {
        if self.closed {
            return Err(VlcError::Generic("AVI muxer already closed".into()));
        }
        if stream_idx >= self.streams.len() {
            return Err(VlcError::InvalidArg("invalid stream index".into()));
        }

        self.ensure_header_written(out)?;

        for i in 0..frames.len() {
            let next_dts = frames.get(i + 1).map(|f| f.dts);
            let frame = &mut frames[i];
            if let Some(ndts) = next_dts {
                frame.length = ndts - frame.dts;
            }

            {
                let stream = &mut self.streams[stream_idx];
                Self::prepare_samples(stream, frame);
                stream.frames += 1;
            }

            if frame.length < 0 {
                continue;
            }

            let payload_len = frame.data.len();
            let stream = &mut self.streams[stream_idx];
            stream.duration += frame.length;
            stream.totalsize += payload_len as i64;

            let idx_flags = if (frame.flags & BLOCK_FLAG_TYPE_MASK) == 0
                || (frame.flags & BLOCK_FLAG_TYPE_I) != 0
            {
                AVIIF_KEYFRAME
            } else {
                0
            };

            self.idx1.push(AviIdx1Entry {
                fcc: stream.fcc,
                flags: idx_flags,
                pos: self.movi_size + 4,
                length: payload_len as u32,
            });

            let pad = payload_len & 0x01;
            let chunk_size = 8 + payload_len + pad;
            let mut chunk = Vec::with_capacity(chunk_size);
            chunk.extend_from_slice(&stream.fcc);
            chunk.extend_from_slice(&(payload_len as u32).to_le_bytes());
            chunk.extend_from_slice(&frame.data);
            if pad != 0 {
                chunk.push(0);
            }

            self.movi_size = self.movi_size.saturating_add(chunk.len() as u32);
            out.write_all(&chunk)
                .map_err(|e| VlcError::Io(e.to_string()))?;
        }

        Ok(())
    }

    /// Muxes frames across multiple streams (port of `Mux`).
    pub fn mux_batch<W: Write>(
        &mut self,
        batches: &mut [(usize, Vec<VlcFrame>)],
        out: &mut W,
    ) -> VlcResult<()> {
        self.ensure_header_written(out)?;
        for (stream_idx, frames) in batches.iter_mut() {
            let taken = std::mem::take(frames);
            self.mux_stream(*stream_idx, taken, out)?;
        }
        Ok(())
    }

    /// Finalizes the AVI file: writes `idx1`, updates stream stats, and rewrites the RIFF header at offset 0 (port of `Close`).
    pub fn close<W: Write + Seek>(&mut self, out: &mut W) -> VlcResult<()> {
        if self.closed {
            return Ok(());
        }

        if let Some(idx1_bytes) = self.header_create_idx1() {
            self.idx1_size = idx1_bytes.len() as u32;
            out.write_all(&idx1_bytes)
                .map_err(|e| VlcError::Io(e.to_string()))?;
        } else {
            self.idx1_size = 0;
        }

        for stream in &mut self.streams {
            if stream.duration > 0 {
                stream.fps =
                    stream.frames as f32 / (stream.duration as f32 / CLOCK_FREQ as f32);
                stream.bitrate = ((8u64 * 1_000_000u64 * (stream.totalsize.max(0) as u64))
                    / (stream.duration as u64)) as i32;
            } else {
                stream.fps = 25.0;
                stream.bitrate = 128 * 1024;
            }
        }

        let hdr = self.header_create_riff();
        out.seek(SeekFrom::Start(0))
            .map_err(|e| VlcError::Io(e.to_string()))?;
        out.write_all(&hdr)
            .map_err(|e| VlcError::Io(e.to_string()))?;

        self.closed = true;
        Ok(())
    }

    fn header_add_avih(&self, bo: &mut BoxWriter) {
        let size_offset = bo.enter_box(b"avih");

        let video = self.stream_video.and_then(|idx| self.streams.get(idx));
        let (microsec_per_frame, total_frames, width, height) = match video {
            Some(v) => {
                let mspf = if v.fps > 0.0 {
                    (1_000_000.0_f32 / v.fps) as u32
                } else {
                    0
                };
                let (w, h) = match &v.format {
                    AviStreamFormat::Video { bih, .. } => (bih.bi_width, bih.bi_height),
                    AviStreamFormat::Audio { .. } => (0, 0),
                };
                (mspf, v.frames as u32, w, h)
            }
            None => (0, 0, 0, 0),
        };

        let mut max_bytes_per_sec: i64 = 0;
        for s in &self.streams {
            if s.duration > 0 {
                max_bytes_per_sec += s.totalsize / s.duration;
            }
        }

        bo.add_u32_le(microsec_per_frame);
        bo.add_u32_le(max_bytes_per_sec as u32);
        bo.add_u32_le(0); // padding
        bo.add_u32_le(AVIF_TRUSTCKTYPE | AVIF_HASINDEX | AVIF_ISINTERLEAVED);
        bo.add_u32_le(total_frames);
        bo.add_u32_le(0); // initial frame
        bo.add_u32_le(self.streams.len() as u32);
        bo.add_u32_le(1024 * 1024); // suggested buffer size
        bo.add_u32_le(width);
        bo.add_u32_le(height);
        bo.add_u32_le(0);
        bo.add_u32_le(0);
        bo.add_u32_le(0);
        bo.add_u32_le(0);

        bo.exit_box(size_offset);
    }

    fn header_add_strh(bo: &mut BoxWriter, stream: &AviStream) {
        let size_offset = bo.enter_box(b"strh");

        match &stream.format {
            AviStreamFormat::Video { bih, .. } => {
                bo.add_fourcc(b"vids");
                if bih.bi_bit_count != 0 {
                    bo.add_fourcc(b"DIB ");
                } else {
                    bo.add_u32_le(bih.bi_compression);
                }
                bo.add_u32_le(0); // flags
                bo.add_u16_le(0); // priority
                bo.add_u16_le(0); // language
                bo.add_u32_le(0); // initial frame
                bo.add_u32_le(1000); // scale
                bo.add_u32_le((1000.0_f32 * stream.fps) as u32); // rate
                bo.add_u32_le(0); // start
                bo.add_u32_le(stream.frames as u32);
                bo.add_u32_le(1024 * 1024);
                bo.add_u32_le(u32::MAX); // quality (-1)
                bo.add_u32_le(0); // sample size
                bo.add_u16_le(0);
                bo.add_u16_le(0);
                bo.add_u16_le(bih.bi_width as u16);
                bo.add_u16_le(bih.bi_height as u16);
            }
            AviStreamFormat::Audio { wf, .. } => {
                let mut sample_size = wf.n_block_align as i32;
                let (scale, rate) = if sample_size > 1 {
                    (sample_size, stream.bitrate / 8)
                } else {
                    sample_size = 1;
                    let r = ((1000i64 * stream.bitrate as i64) / 8) as i32;
                    (1000, r)
                };

                bo.add_fourcc(b"auds");
                bo.add_u32_le(0); // tag
                bo.add_u32_le(0); // flags
                bo.add_u16_le(0); // priority
                bo.add_u16_le(0); // language
                bo.add_u32_le(0); // initial frame
                bo.add_u32_le(scale as u32);
                bo.add_u32_le(rate as u32);
                bo.add_u32_le(0); // start
                bo.add_u32_le(stream.frames as u32);
                bo.add_u32_le(10 * 1024);
                bo.add_u32_le(u32::MAX); // quality (-1)
                bo.add_u32_le(sample_size as u32);
                bo.add_u16_le(0);
                bo.add_u16_le(0);
                bo.add_u16_le(0);
                bo.add_u16_le(0);
            }
        }

        bo.exit_box(size_offset);
    }

    fn header_add_strf(bo: &mut BoxWriter, stream: &AviStream) {
        let size_offset = bo.enter_box(b"strf");

        match &stream.format {
            AviStreamFormat::Audio { wf, wav_extra } => {
                bo.add_u16_le(wf.w_format_tag);
                bo.add_u16_le(wf.n_channels);
                bo.add_u32_le(wf.n_samples_per_sec);
                bo.add_u32_le(wf.n_avg_bytes_per_sec);
                bo.add_u16_le(wf.n_block_align);
                bo.add_u16_le(wf.w_bits_per_sample);
                bo.add_u16_le(wf.cb_size);
                bo.add_mem(wav_extra);
            }
            AviStreamFormat::Video { bih, bitmap_extra } => {
                bo.add_u32_le(bih.bi_size);
                bo.add_u32_le(bih.bi_width);
                bo.add_u32_le(bih.bi_height);
                bo.add_u16_le(bih.bi_planes);
                bo.add_u16_le(bih.bi_bit_count);
                bo.add_u32_le(bih.bi_compression);
                bo.add_u32_le(bih.bi_size_image);
                bo.add_u32_le(bih.bi_x_pels_per_meter);
                bo.add_u32_le(bih.bi_y_pels_per_meter);
                bo.add_u32_le(bih.bi_clr_used);
                bo.add_u32_le(bih.bi_clr_important);
                bo.add_mem(bitmap_extra);
            }
        }

        bo.exit_box(size_offset);
    }

    fn header_add_strl(bo: &mut BoxWriter, stream: &AviStream) {
        let size_offset = bo.enter_list(b"strl");
        Self::header_add_strh(bo, stream);
        Self::header_add_strf(bo, stream);
        bo.exit_box(size_offset);
    }

    fn header_add_meta(bo: &mut BoxWriter, fourcc: &[u8; 4], data: Option<&str>) {
        let Some(text) = data else {
            return;
        };
        let size_offset = bo.enter_box(fourcc);
        bo.add_mem(text.as_bytes());
        bo.add_u8(0);
        bo.exit_box(size_offset);
    }

    fn header_add_info(&self, bo: &mut BoxWriter) {
        let size_offset = bo.enter_list(b"INFO");
        Self::header_add_meta(bo, b"IART", self.info.artist.as_deref());
        Self::header_add_meta(bo, b"ICMT", self.info.comment.as_deref());
        Self::header_add_meta(bo, b"ICOP", self.info.copyright.as_deref());
        Self::header_add_meta(bo, b"ICRD", self.info.date.as_deref());
        Self::header_add_meta(bo, b"IGNR", self.info.genre.as_deref());
        Self::header_add_meta(bo, b"INAM", self.info.name.as_deref());
        Self::header_add_meta(bo, b"IKEY", self.info.keywords.as_deref());
        Self::header_add_meta(bo, b"ISBJ", self.info.subject.as_deref());
        Self::header_add_meta(bo, b"ISFT", self.info.encoder.as_deref());
        bo.exit_box(size_offset);
    }

    /// Generates the RIFF `AVI ` header up through the `LIST movi` tag (port of `avi_HeaderCreateRIFF`).
    pub fn header_create_riff(&self) -> Vec<u8> {
        let mut bo = BoxWriter::with_capacity(HDR_BASE_SIZE);

        bo.add_fourcc(b"RIFF");
        let riff_size_offset = bo.len();
        bo.add_u32_le(0xEFBE_ADDE);
        bo.add_fourcc(b"AVI ");

        bo.add_fourcc(b"LIST");
        let hdrl_list_size_offset = bo.len();
        bo.add_u32_le(0xEFBE_ADDE);
        bo.add_fourcc(b"hdrl");
        let hdrl_data_start = bo.len();

        self.header_add_avih(&mut bo);
        for stream in &self.streams {
            Self::header_add_strl(&mut bo, stream);
        }

        // Align on 16 bytes
        let align = (bo.len() + 12 + 0x0E) & !0x0F;
        let junk = align.saturating_sub(bo.len());
        bo.add_fourcc(b"JUNK");
        bo.add_u32_le(junk as u32);
        for _ in 0..junk {
            bo.add_u8(0);
        }

        let hdrl_size = (bo.len() + 4 - hdrl_data_start) as u32;
        bo.set_u32_le(hdrl_list_size_offset, hdrl_size);

        self.header_add_info(&mut bo);

        bo.add_fourcc(b"LIST");
        bo.add_u32_le(self.movi_size + 4);
        bo.add_fourcc(b"movi");

        let riff_size = (bo.len() - 8) as u32 + self.movi_size + self.idx1_size;
        bo.set_u32_le(riff_size_offset, riff_size);

        bo.into_vec()
    }

    /// Generates the `idx1` index chunk (port of `avi_HeaderCreateidx1`).
    pub fn header_create_idx1(&self) -> Option<Vec<u8>> {
        let idx1_size = 16 * self.idx1.len() + 8;
        if idx1_size == 0 {
            return None;
        }
        let mut bo = BoxWriter::with_capacity(idx1_size);
        bo.add_fourcc(b"idx1");
        bo.add_u32_le((idx1_size - 8) as u32);

        for entry in &self.idx1 {
            bo.add_fourcc(&entry.fcc);
            bo.add_u32_le(entry.flags);
            bo.add_u32_le(entry.pos);
            bo.add_u32_le(entry.length);
        }

        Some(bo.into_vec())
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    #[test]
    fn control_queries_match_upstream() {
        let mux = AviMux::default();
        assert_eq!(
            mux.control(AviControlQuery::CanAddStreamWhileMuxing),
            Ok(AviControlResult::CanAddStreamWhileMuxing(false))
        );
        assert_eq!(
            mux.control(AviControlQuery::GetMime),
            Ok(AviControlResult::Mime("video/avi"))
        );
    }

    #[test]
    fn stream_addition_formats_fourcc_and_headers() {
        let mut mux = AviMux::default();
        let v_idx = mux
            .add_stream(&AviStreamInputConfig {
                cat: EsCategory::Video,
                codec: VLC_CODEC_MP4V,
                visible_width: 640,
                visible_height: 480,
                extra: vec![0x00, 0x00, 0x01, 0xB0],
                ..Default::default()
            })
            .expect("video stream");
        assert_eq!(v_idx, 0);
        assert_eq!(&mux.streams()[0].fcc, b"00dc");

        let a_idx = mux
            .add_stream(&AviStreamInputConfig {
                cat: EsCategory::Audio,
                codec: VLC_CODEC_S16L,
                channels: 2,
                rate: 48_000,
                ..Default::default()
            })
            .expect("audio stream");
        assert_eq!(a_idx, 1);
        assert_eq!(&mux.streams()[1].fcc, b"01wb");
        match &mux.streams()[1].format {
            AviStreamFormat::Audio { wf, .. } => {
                assert_eq!(wf.w_format_tag, WAVE_FORMAT_PCM);
                assert_eq!(wf.n_block_align, 4);
                assert_eq!(wf.w_bits_per_sample, 16);
                assert_eq!(wf.n_avg_bytes_per_sec, 192_000);
            }
            _ => panic!("expected audio format"),
        }
    }

    #[test]
    fn mux_roundtrip_writes_riff_movi_and_idx1() {
        let mut mux = AviMux::new(AviInfoMetadata {
            name: Some("TestClip".to_string()),
            encoder: Some("MediaStrike".to_string()),
            ..Default::default()
        });

        let v_idx = mux
            .add_stream(&AviStreamInputConfig {
                cat: EsCategory::Video,
                codec: VLC_CODEC_MP4V,
                visible_width: 320,
                visible_height: 240,
                extra: vec![0xAA, 0xBB],
                ..Default::default()
            })
            .unwrap();

        let mut f1 = VlcFrame::new(vec![1, 2, 3]); // odd payload size -> padded to 4
        f1.dts = VLC_TICK_0;
        f1.flags = BLOCK_FLAG_TYPE_I;

        let mut f2 = VlcFrame::new(vec![4, 5, 6, 7]);
        f2.dts = VLC_TICK_0 + vlc_tick_from_ms(40);
        f2.length = vlc_tick_from_ms(40);
        f2.flags = BLOCK_FLAG_TYPE_P;

        let mut out = Cursor::new(Vec::new());
        mux.mux_stream(v_idx, vec![f1, f2], &mut out).unwrap();
        assert_eq!(mux.idx1_entries().len(), 2);
        assert_eq!(mux.idx1_entries()[0].flags, AVIIF_KEYFRAME);
        assert_eq!(mux.idx1_entries()[1].flags, 0);
        // First frame had 2-byte XVID extra prepended: 2 + 3 = 5 bytes -> chunk 8+5+1 = 14
        assert_eq!(mux.idx1_entries()[0].length, 5);
        assert_eq!(mux.idx1_entries()[1].pos, 4 + 14);

        mux.close(&mut out).unwrap();
        let bytes = out.into_inner();
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"AVI ");
        let riff_size = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        assert_eq!(riff_size + 8, bytes.len());
        assert!(bytes.windows(4).any(|w| w == b"idx1"));
        assert!(bytes.windows(4).any(|w| w == b"movi"));
    }

    #[test]
    fn reject_more_than_100_streams() {
        let mut mux = AviMux::default();
        let cfg = AviStreamInputConfig {
            cat: EsCategory::Audio,
            codec: VLC_CODEC_MP3,
            channels: 2,
            rate: 44_100,
            bitrate: 128_000,
            ..Default::default()
        };
        for _ in 0..MAX_AVI_STREAMS {
            mux.add_stream(&cfg).unwrap();
        }
        assert!(mux.add_stream(&cfg).is_err());
    }
}
