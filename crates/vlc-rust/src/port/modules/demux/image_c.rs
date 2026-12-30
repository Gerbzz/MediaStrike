//! Pure-Rust port of `videolan/vlc` `modules/demux/image.c` — Image demuxer
//! (including `modules/demux/mxpeg_helper.h` MXPEG header probe).
//!
//! Upstream provenance:
//! - File: `modules/demux/image.c` (~891 LOC) and `modules/demux/mxpeg_helper.h` (~92 LOC)
//! - Copyright (C) 2010 Laurent Aimar `<fenrir _AT_ videolan _DOT_ org>`
//! - `mxpeg_helper.h`: Copyright (C) 2012 VLC authors and VideoLAN (Sébastien Escudier)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use crate::prelude::*;

/// Module descriptor metadata matching `vlc_module_begin()` in `modules/demux/image.c`.
pub const MODULE_DESCRIPTION: &str = "Image demuxer";
pub const MODULE_SHORTNAME: &str = "Image";
pub const MODULE_CAPABILITY: &str = "demux";
pub const MODULE_SCORE: i32 = 10;

/// Option keys and default values matching `add_*` in `modules/demux/image.c`.
pub const OPT_ID: &str = "image-id";
pub const OPT_GROUP: &str = "image-group";
pub const OPT_DECODE: &str = "image-decode";
pub const OPT_CHROMA: &str = "image-chroma";
pub const OPT_DURATION: &str = "image-duration";
pub const OPT_FPS: &str = "image-fps";
pub const OPT_REALTIME: &str = "image-realtime";

pub const DEFAULT_ID: i32 = -1;
pub const DEFAULT_GROUP: i32 = 0;
pub const DEFAULT_DECODE: bool = true;
pub const DEFAULT_DURATION_SEC: f64 = 10.0;
pub const DEFAULT_FPS: &str = "10/1";
pub const DEFAULT_REALTIME: bool = false;

/// Maximum image file size accepted by `Load()` (`4096 * 4096 * 8` = 128 MiB).
pub const MAX_IMAGE_SIZE: usize = 4096 * 4096 * 8;

/// Realtime clock polling wait cap (`VLC_TICK_FROM_MS(20)`).
pub const REALTIME_MAX_WAIT: VlcTick = vlc_tick_from_ms(20);

/// Ancillary identifier for embedded ICC color profiles (`VLC_ANCILLARY_ID_ICC`).
pub const VLC_ANCILLARY_ID_ICC: VlcFourcc = VlcFourcc::from_bytes(*b"ICC ");

/// FourCC constants referenced by `modules/demux/image.c` and `include/vlc_fourcc.h`.
pub const VLC_CODEC_XCF: VlcFourcc = VlcFourcc::from_bytes(*b"XCF ");
pub const VLC_CODEC_LBM: VlcFourcc = VlcFourcc::from_bytes(*b"LBM ");
pub const VLC_CODEC_PNG: VlcFourcc = VlcFourcc::from_bytes(*b"png ");
pub const VLC_CODEC_GIF: VlcFourcc = VlcFourcc::from_bytes(*b"gif ");
pub const VLC_CODEC_TIFF: VlcFourcc = VlcFourcc::from_bytes(*b"tiff");
pub const VLC_CODEC_BMP: VlcFourcc = VlcFourcc::from_bytes(*b"bmp ");
pub const VLC_CODEC_PCX: VlcFourcc = VlcFourcc::from_bytes(*b"pcx ");
pub const VLC_CODEC_PNM: VlcFourcc = VlcFourcc::from_bytes(*b"pnm ");
pub const VLC_CODEC_MXPEG: VlcFourcc = VlcFourcc::from_bytes(*b"MXPG");
pub const VLC_CODEC_JPEG: VlcFourcc = VlcFourcc::from_bytes(*b"jpeg");
pub const VLC_CODEC_WEBP: VlcFourcc = VlcFourcc::from_bytes(*b"WEBP");
pub const VLC_CODEC_FARBFELD: VlcFourcc = VlcFourcc::from_bytes(*b"farb");
pub const VLC_CODEC_BPG: VlcFourcc = VlcFourcc::from_bytes([b'B', b'P', b'G', 0xFB]);
pub const VLC_CODEC_SVG: VlcFourcc = VlcFourcc::from_bytes(*b"svg ");
pub const VLC_CODEC_TARGA: VlcFourcc = VlcFourcc::from_bytes(*b"tga ");
pub const VLC_CODEC_RGBA64: VlcFourcc = VlcFourcc::from_bytes(*b"RGA4");

/// Demuxer return codes mirroring `VLC_DEMUXER_*` from `include/vlc_demux.h`.
pub const VLC_DEMUXER_EGENERIC: i32 = -1;
pub const VLC_DEMUXER_EOF: i32 = 0;
pub const VLC_DEMUXER_SUCCESS: i32 = 1;

/// Status returned by [`ImageDemuxer::demux`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
#[repr(i32)]
pub enum DemuxStatus {
    /// End of stream (`VLC_DEMUXER_EOF = 0`).
    Eof = VLC_DEMUXER_EOF,
    /// One or more frames demuxed up to deadline (`VLC_DEMUXER_SUCCESS = 1`).
    Success = VLC_DEMUXER_SUCCESS,
    /// Generic error (`VLC_DEMUXER_EGENERIC = -1`).
    GenericError = VLC_DEMUXER_EGENERIC,
}

/// Returns a human-readable codec description mirroring `vlc_fourcc_GetDescription(VIDEO_ES, codec)`.
pub fn codec_description(codec: VlcFourcc) -> &'static str {
    if codec == VLC_CODEC_XCF {
        "GIMP XCF Image"
    } else if codec == VLC_CODEC_PNG {
        "PNG Image"
    } else if codec == VLC_CODEC_GIF {
        "GIF Image"
    } else if codec == VLC_CODEC_TIFF {
        "TIFF Image"
    } else if codec == VLC_CODEC_BMP {
        "BMP Image"
    } else if codec == VLC_CODEC_PCX {
        "PCX Image"
    } else if codec == VLC_CODEC_LBM {
        "IFF ILBM/PBM Image"
    } else if codec == VLC_CODEC_PNM {
        "PNM Image"
    } else if codec == VLC_CODEC_MXPEG {
        "Mobotix MxPEG"
    } else if codec == VLC_CODEC_JPEG {
        "JPEG Image"
    } else if codec == VLC_CODEC_WEBP {
        "WebP Image"
    } else if codec == VLC_CODEC_FARBFELD {
        "Farbfeld Image"
    } else if codec == VLC_CODEC_BPG {
        "BPG Image"
    } else if codec == VLC_CODEC_SVG {
        "SVG Scalable Vector Graphics"
    } else if codec == VLC_CODEC_TARGA {
        "Truevision Targa Image"
    } else if codec == VLC_CODEC_RGBA64 {
        "64-bit RGBA"
    } else {
        "Unknown Image"
    }
}

/// Parses a FourCC string option such as `"image-chroma"`, mirroring `vlc_fourcc_GetCodecFromString`.
pub fn fourcc_from_string(s: &str) -> Option<VlcFourcc> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    let bytes = trimmed.as_bytes();
    let buf = [
        *bytes.first().unwrap_or(&b' '),
        *bytes.get(1).unwrap_or(&b' '),
        *bytes.get(2).unwrap_or(&b' '),
        *bytes.get(3).unwrap_or(&b' '),
    ];
    Some(VlcFourcc::from_bytes(buf))
}

#[inline]
fn get_wle(data: &[u8]) -> u16 {
    u16::from_le_bytes([data[0], data[1]])
}

#[inline]
fn get_wbe(data: &[u8]) -> u16 {
    u16::from_be_bytes([data[0], data[1]])
}

#[inline]
fn get_dwle(data: &[u8]) -> u32 {
    u32::from_le_bytes([data[0], data[1], data[2], data[3]])
}

#[inline]
fn get_dwbe(data: &[u8]) -> u32 {
    u32::from_be_bytes([data[0], data[1], data[2], data[3]])
}

#[inline]
fn vlc_tick_from_sec_f64(sec: f64) -> VlcTick {
    (sec * (CLOCK_FREQ as f64)) as VlcTick
}

/// Timestamp tracker mirroring VLC's `date_t` (`include/vlc_tick.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ImageDate {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl Default for ImageDate {
    fn default() -> Self {
        Self::init(10, 1)
    }
}

impl ImageDate {
    /// Mirrors `date_Init(date, num, den)`.
    pub const fn init(num: u32, den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num: num,
            divider_den: den,
            remainder: 0,
        }
    }

    /// Mirrors `date_Set(date, value)`.
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    /// Mirrors `date_Get(date)`.
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Mirrors `date_Increment(date, count)`.
    pub fn increment(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return self.date;
        }
        let num = self.divider_num as u128;
        let total = (count as u128) * (CLOCK_FREQ as u128) * (self.divider_den as u128)
            + (self.remainder as u128);
        let ticks = (total / num) as i64;
        self.remainder = (total % num) as u32;
        self.date = self.date.saturating_add(ticks);
        self.date
    }
}

/// Video format subset used by `image.c` (`es_format_t::video`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ImageVideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

/// Elementary stream format initialized in `Open()` and optionally updated in `Decode()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ImageEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub video: ImageVideoFormat,
}

impl ImageEsFormat {
    /// Mirrors `es_format_Init(&fmt, VIDEO_ES, codec)` with `fmt.video.i_chroma = fmt.i_codec`.
    pub fn new_video(codec: VlcFourcc) -> Self {
        Self {
            category: EsCategory::Video,
            codec,
            id: DEFAULT_ID,
            group: DEFAULT_GROUP,
            video: ImageVideoFormat {
                chroma: codec,
                width: 0,
                height: 0,
                frame_rate: 10,
                frame_rate_base: 1,
            },
        }
    }
}

/// Single pixel plane mirroring `plane_t` for `Decode()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ImagePlane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub lines: usize,
    pub visible_pitch: usize,
    pub visible_lines: usize,
}

/// Decoded picture mirroring `picture_t` returned by `image_Read()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ImagePicture {
    pub format: ImageVideoFormat,
    pub planes: Vec<ImagePlane>,
    pub icc_profile: Option<Vec<u8>>,
}

/// Frame packet emitted by the image demuxer, bundling [`VlcFrame`] with optional ICC ancillary data.
#[derive(Debug, Clone, PartialEq)]
pub struct ImagePacket {
    pub frame: VlcFrame,
    pub icc_profile: Option<Vec<u8>>,
}

impl ImagePacket {
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            frame: VlcFrame::new(data),
            icc_profile: None,
        }
    }
}

/// Byte stream abstraction mirroring `stream_t` operations used in `modules/demux/image.c`.
pub trait ImageStream {
    /// Peeks up to `len` bytes from the current position without advancing (`vlc_stream_Peek`).
    fn peek(&mut self, len: usize) -> VlcResult<Vec<u8>>;

    /// Reads up to `len` bytes and advances the stream position (`vlc_stream_Read`).
    fn read(&mut self, len: usize) -> VlcResult<Vec<u8>>;

    /// Seeks to byte offset `pos` (`vlc_stream_Seek`).
    fn seek(&mut self, pos: u64) -> VlcResult<()>;

    /// Returns the current byte offset (`vlc_stream_Tell`).
    fn tell(&self) -> u64;

    /// Returns the total stream size in bytes if known (`vlc_stream_GetSize` / `stream_Size`).
    fn size(&self) -> Option<u64>;

    /// Returns whether random-access seeking is supported (`STREAM_CAN_SEEK`).
    fn can_seek(&self) -> bool;

    /// Returns the stream URL if available (`s->psz_url`).
    fn url(&self) -> Option<&str> {
        None
    }

    /// Returns whether the stream can pause (`DEMUX_CAN_PAUSE`).
    fn can_pause(&self) -> bool {
        true
    }

    /// Returns whether pace control is supported (`DEMUX_CAN_CONTROL_PACE`).
    fn can_control_pace(&self) -> bool {
        true
    }

    /// Returns default PTS delay (`DEMUX_GET_PTS_DELAY`).
    fn pts_delay(&self) -> VlcTick {
        vlc_tick_from_ms(300)
    }

    /// Sets pause state (`DEMUX_SET_PAUSE_STATE`).
    fn set_pause_state(&mut self, _paused: bool) -> VlcResult<()> {
        Ok(())
    }
}

/// In-memory [`ImageStream`] implementation for tests and buffer-backed demuxing.
#[derive(Debug, Clone)]
pub struct MemoryImageStream {
    data: Vec<u8>,
    pos: usize,
    url: Option<String>,
    seekable: bool,
    known_size: Option<u64>,
    paused: bool,
}

impl MemoryImageStream {
    pub fn new(data: Vec<u8>) -> Self {
        let len = data.len() as u64;
        Self {
            data,
            pos: 0,
            url: None,
            seekable: true,
            known_size: Some(len),
            paused: false,
        }
    }

    pub fn with_url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }

    pub fn with_seekable(mut self, seekable: bool) -> Self {
        self.seekable = seekable;
        self
    }

    pub fn with_known_size(mut self, known_size: Option<u64>) -> Self {
        self.known_size = known_size;
        self
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }
}

impl ImageStream for MemoryImageStream {
    fn peek(&mut self, len: usize) -> VlcResult<Vec<u8>> {
        if self.pos >= self.data.len() || len == 0 {
            return Ok(Vec::new());
        }
        let end = self.pos.saturating_add(len).min(self.data.len());
        Ok(self.data[self.pos..end].to_vec())
    }

    fn read(&mut self, len: usize) -> VlcResult<Vec<u8>> {
        let chunk = self.peek(len)?;
        self.pos += chunk.len();
        Ok(chunk)
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if !self.seekable {
            return Err(VlcError::Unsupported("stream is not seekable".into()));
        }
        let target = usize::try_from(pos)
            .map_err(|_| VlcError::InvalidArg("seek offset overflow".into()))?;
        if target > self.data.len() {
            return Err(VlcError::Io("seek past end of stream".into()));
        }
        self.pos = target;
        Ok(())
    }

    fn tell(&self) -> u64 {
        self.pos as u64
    }

    fn size(&self) -> Option<u64> {
        self.known_size
    }

    fn can_seek(&self) -> bool {
        self.seekable
    }

    fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    fn set_pause_state(&mut self, paused: bool) -> VlcResult<()> {
        self.paused = paused;
        Ok(())
    }
}

/// Optional decoder hook mirroring `image_HandlerCreate` + `image_Read` in `Decode()`.
pub trait ImageDecoder {
    fn decode_image(
        &mut self,
        data: &[u8],
        src_fmt: &ImageEsFormat,
        target_chroma: Option<VlcFourcc>,
    ) -> Option<ImagePicture>;
}

/// Clock hook mirroring `vlc_tick_now()` and `vlc_tick_wait()` for realtime mode.
pub trait ImageClock {
    fn now(&self) -> VlcTick;
    fn wait(&mut self, deadline: VlcTick);
}

/// Deterministic clock for testing realtime pacing without sleeping.
#[derive(Debug, Clone, Default)]
pub struct MockImageClock {
    pub current: VlcTick,
    pub waits: Vec<VlcTick>,
}

impl MockImageClock {
    pub fn new(initial: VlcTick) -> Self {
        Self {
            current: initial,
            waits: Vec::new(),
        }
    }
}

impl ImageClock for MockImageClock {
    fn now(&self) -> VlcTick {
        self.current
    }

    fn wait(&mut self, deadline: VlcTick) {
        self.waits.push(deadline);
        if deadline > self.current {
            self.current = deadline;
        }
    }
}

/// Elementary stream output sink mirroring `es_out_Add`, `es_out_SetPCR`, and `es_out_Send`.
pub trait ImageEsOut {
    fn add(&mut self, fmt: &ImageEsFormat) -> Option<u64>;
    fn set_pcr(&mut self, pcr: VlcTick);
    fn send(&mut self, es_id: u64, packet: ImagePacket);
}

/// In-memory [`ImageEsOut`] recording emitted formats, PCRs, and packets.
#[derive(Debug, Default, Clone)]
pub struct MemoryEsOut {
    pub formats: Vec<ImageEsFormat>,
    pub pcrs: Vec<VlcTick>,
    pub packets: Vec<(u64, ImagePacket)>,
}

impl ImageEsOut for MemoryEsOut {
    fn add(&mut self, fmt: &ImageEsFormat) -> Option<u64> {
        let id = (self.formats.len() + 1) as u64;
        self.formats.push(fmt.clone());
        Some(id)
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }

    fn send(&mut self, es_id: u64, packet: ImagePacket) {
        self.packets.push((es_id, packet));
    }
}

/// Configuration options read from VLC variables in `Open()`.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageDemuxConfig {
    pub id: i32,
    pub group: i32,
    pub decode: bool,
    pub chroma: Option<String>,
    pub duration_sec: f64,
    pub fps: String,
    pub realtime: bool,
}

impl Default for ImageDemuxConfig {
    fn default() -> Self {
        Self {
            id: DEFAULT_ID,
            group: DEFAULT_GROUP,
            decode: DEFAULT_DECODE,
            chroma: None,
            duration_sec: DEFAULT_DURATION_SEC,
            fps: DEFAULT_FPS.to_string(),
            realtime: DEFAULT_REALTIME,
        }
    }
}

/// Parses an `"N/D"` or `"N"` frame-rate string mirroring `var_InheritURational`.
pub fn parse_fps(spec: &str) -> VlcRational {
    let trimmed = spec.trim();
    let parsed = if let Some((num_s, den_s)) = trimmed.split_once('/') {
        let num = num_s.trim().parse::<u32>().ok();
        let den = den_s.trim().parse::<u32>().ok();
        match (num, den) {
            (Some(n), Some(d)) if n > 0 && d > 0 => Some(VlcRational::new(n, d)),
            _ => None,
        }
    } else if let Ok(n) = trimmed.parse::<u32>() {
        if n > 0 {
            Some(VlcRational::new(n, 1))
        } else {
            None
        }
    } else {
        None
    };

    parsed.unwrap_or_else(|| VlcRational::new(10, 1))
}

/// Size in bytes of a GIF color table described by a packed field, or 0 (`GifColorTableSize`).
pub const fn gif_color_table_size(packed: u8) -> usize {
    if (packed & 0x80) != 0 {
        3usize << ((packed & 0x07) + 1)
    } else {
        0
    }
}

/// Skip GIF data sub-blocks up to and including the block terminator (`GifSkipSubBlocks`).
pub fn gif_skip_sub_blocks(data: &[u8], mut pos: usize) -> usize {
    while pos < data.len() && data[pos] != 0 {
        pos = pos.saturating_add(1 + data[pos] as usize);
    }
    pos.saturating_add(1)
}

/// Walk the GIF block structure and report whether it holds more than one image (`IsAnimatedGif`).
///
/// A truncated or corrupt stream is reported as a still image (`false`).
pub fn is_animated_gif(data: &[u8]) -> bool {
    /* Header (6) + Logical Screen Descriptor (7) + Global Color Table */
    if data.len() < 13 {
        return false;
    }

    let mut pos = 13usize.saturating_add(gif_color_table_size(data[10]));
    let mut images: u32 = 0;

    while pos < data.len() {
        let block_type = data[pos];
        pos += 1;
        match block_type {
            0x21 => {
                /* Extension: skip the label */
                pos = pos.saturating_add(1);
            }
            0x2C => {
                /* Image Descriptor */
                images += 1;
                if images > 1 {
                    return true;
                }
                if data.len() - pos < 9 {
                    return false;
                }
                /* Descriptor (9), Local Color Table, LZW minimum code size (1) */
                let packed = data[pos + 8];
                pos = pos.saturating_add(9 + gif_color_table_size(packed) + 1);
            }
            _ => {
                /* Trailer or unknown block */
                return false;
            }
        }
        pos = gif_skip_sub_blocks(data, pos);
    }
    false
}

/// Checks whether a stream begins with a valid BMP header (`IsBmp`).
pub fn is_bmp(stream: &mut dyn ImageStream) -> bool {
    let Ok(header) = stream.peek(18) else {
        return false;
    };
    if header.len() < 18 {
        return false;
    }
    let magic = &header[0..2];
    if !matches!(magic, b"BM" | b"BA" | b"CI" | b"CP" | b"IC" | b"PT") {
        return false;
    }
    let file_size = get_dwle(&header[2..6]);
    let data_offset = get_dwle(&header[10..14]);
    let header_size = get_dwle(&header[14..18]);
    let Some(min_offset) = 14u32.checked_add(header_size) else {
        return false;
    };
    if file_size != 14 && file_size != min_offset && file_size <= data_offset {
        return false;
    }
    if data_offset < min_offset {
        return false;
    }
    matches!(header_size, 12 | 40 | 56 | 64 | 108 | 124)
}

/// Checks whether a stream begins with a valid PCX header (`IsPcx`).
pub fn is_pcx(stream: &mut dyn ImageStream) -> bool {
    let Ok(header) = stream.peek(66) else {
        return false;
    };
    if header.len() < 66 {
        return false;
    }
    if header[0] != 0x0A
        || !matches!(header[1], 0x00 | 0x02 | 0x03 | 0x05)
        || (header[2] != 0 && header[2] != 1)
        || !matches!(header[3], 1 | 2 | 4 | 8)
        || header[64] != 0
        || header[65] == 0
        || header[65] > 4
    {
        return false;
    }
    if get_wle(&header[4..6]) > get_wle(&header[8..10])
        || get_wle(&header[6..8]) > get_wle(&header[10..12])
    {
        return false;
    }
    true
}

/// Checks whether a stream begins with a valid IFF ILBM/PBM header (`IsLbm`).
pub fn is_lbm(stream: &mut dyn ImageStream) -> bool {
    let Ok(header) = stream.peek(12) else {
        return false;
    };
    if header.len() < 12 {
        return false;
    }
    if &header[0..4] != b"FORM"
        || get_dwbe(&header[4..8]) <= 4
        || (&header[8..12] != b"ILBM" && &header[8..12] != b"PBM ")
    {
        return false;
    }
    true
}

#[inline]
const fn is_pnm_blank(v: u8) -> bool {
    matches!(v, b' ' | b'\t' | b'\r' | b'\n')
}

/// Checks whether a stream begins with a valid PNM (`P1`..`P6`) header (`IsPnm`).
pub fn is_pnm(stream: &mut dyn ImageStream) -> bool {
    let Ok(header) = stream.peek(256) else {
        return false;
    };
    if header.len() < 3 {
        return false;
    }
    if header[0] != b'P' || header[1] < b'1' || header[1] > b'6' || !is_pnm_blank(header[2]) {
        return false;
    }

    let mut number_count = 0;
    let mut parsing_number = false;
    for &b in &header[3..] {
        if number_count >= 2 {
            break;
        }
        if is_pnm_blank(b) {
            if parsing_number {
                parsing_number = false;
                number_count += 1;
            }
        } else if b.is_ascii_digit() {
            parsing_number = true;
        } else {
            break;
        }
    }
    number_count >= 2
}

/// JPEG marker scanner matching `FindJpegMarker` in `modules/demux/image.c`.
fn find_jpeg_marker(position: &mut usize, data: &[u8]) -> u8 {
    let mut i = *position;
    while i + 1 < data.len() {
        if data[i] != 0xff || data[i + 1] == 0x00 {
            return 0xff;
        }
        if data[i + 1] != 0xff {
            *position = i + 2;
            return data[i + 1];
        }
        i += 1;
    }
    0xff
}

/// JPEG marker scanner matching `find_jpeg_marker` in `modules/demux/mxpeg_helper.h`.
fn find_mxpeg_jpeg_marker(position: &mut usize, data: &[u8]) -> u8 {
    let mut i = *position;
    while i + 1 < data.len() {
        if data[i] != 0xff {
            i += 1;
            continue;
        }
        if data[i + 1] != 0xff {
            *position = i + 2;
            return data[i + 1];
        }
        i += 1;
    }
    0xff
}

/// Checks whether a stream is Mobotix MxPEG (`IsMxpeg` from `modules/demux/mxpeg_helper.h`).
pub fn is_mxpeg(stream: &mut dyn ImageStream) -> bool {
    let Ok(mut header) = stream.peek(256) else {
        return false;
    };
    if header.len() < 8 {
        return false;
    }
    let mut position = 0usize;

    if find_mxpeg_jpeg_marker(&mut position, &header) != 0xd8 || position > header.len() - 2 {
        return false;
    }
    let app_limit = (position + 2).min(header.len());
    if find_mxpeg_jpeg_marker(&mut position, &header[..app_limit]) != 0xe0 {
        return false;
    }
    if position > header.len() - 2 {
        return false;
    }

    /* Skip this jpeg header */
    let mut header_size = get_wbe(&header[position..position + 2]) as usize;
    position = match position.checked_add(header_size) {
        Some(p) => p,
        None => return false,
    };

    /* Get enough data to analyse the next header */
    if position.saturating_add(8) > header.len() {
        let needed = position + 8;
        let Ok(more) = stream.peek(needed) else {
            return false;
        };
        if more.len() < needed {
            return false;
        }
        header = more;
    }

    if !(header[position] == 0xFF && header[position + 1] == 0xFE) {
        return false;
    }

    header_size = get_wbe(&header[position + 2..position + 4]) as usize;

    /* Check if this is a MXF header. We may have a jpeg comment first */
    if &header[position + 4..position + 8] == b"MXF\0" {
        return true;
    }

    /* Skip the jpeg comment and find the MXF header after that */
    let next_pos = match position.checked_add(2).and_then(|v| v.checked_add(header_size)) {
        Some(p) => p,
        None => return false,
    };
    let needed = match next_pos.checked_add(8) {
        Some(n) => n,
        None => return false,
    };
    let Ok(more) = stream.peek(needed) else {
        return false;
    };
    if more.len() < needed {
        return false;
    }
    header = more;

    if !(header[next_pos] == 0xFF && header[next_pos + 1] == 0xFE) {
        return false;
    }
    &header[next_pos + 4..next_pos + 8] == b"MXF\0"
}

/// Checks whether a stream is a JPEG JFIF image (`IsJfif`).
pub fn is_jfif(stream: &mut dyn ImageStream) -> bool {
    let Ok(header) = stream.peek(4096) else {
        return false;
    };
    if header.len() < 256 {
        return false;
    }
    let mut position = 0usize;

    if find_jpeg_marker(&mut position, &header) != 0xd8 {
        return false;
    }

    loop {
        let marker = find_jpeg_marker(&mut position, &header);
        match marker {
            0xe2 => {
                // ICC Profile
                if position + 14 > header.len() {
                    return false;
                }
                let icc_size = get_wbe(&header[position..position + 2]) as usize;
                if icc_size < 2 {
                    return false;
                }
                position += 2;
                if &header[position..position + 12] != b"ICC_PROFILE\0" {
                    return false;
                }
                position = match position.checked_add(icc_size - 2) {
                    Some(p) => p,
                    None => return false,
                };
            }
            0xe0 => {
                // APP0
                if position + 7 > header.len() {
                    return false;
                }
                position += 2; /* Skip size */
                return &header[position..position + 5] == b"JFIF\0";
            }
            _ => return false,
        }
    }
}

/// Checks whether a stream is a WebP VP8 image and skips its 20-byte header (`IsWebP`).
pub fn is_webp(stream: &mut dyn ImageStream) -> bool {
    let Ok(header) = stream.peek(20) else {
        return false;
    };
    if header.len() < 20 {
        return false;
    }
    if &header[0..4] != b"RIFF" {
        return false;
    }
    if &header[8..16] != b"WEBPVP8 " {
        return false;
    }
    stream.seek(20).is_ok()
}

/// Checks whether a stream is a JPEG SPIFF image (`IsSpiff`).
pub fn is_spiff(stream: &mut dyn ImageStream) -> bool {
    let Ok(header) = stream.peek(36) else {
        return false;
    };
    if header.len() < 36 {
        return false;
    }
    if header[0] != 0xff || header[1] != 0xd8 || header[2] != 0xff || header[3] != 0xe8 {
        return false;
    }
    &header[6..12] == b"SPIFF\0"
}

const EXIF_STRING: &[u8] = b"Exif\0";
const EXIF_XMP_STRING: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";

/// Checks whether a stream is a JPEG Exif or XMP image (`IsExifXMP`).
pub fn is_exif_xmp(stream: &mut dyn ImageStream) -> bool {
    let Ok(header) = stream.peek(256) else {
        return false;
    };
    if header.len() < 256 {
        return false;
    }
    let mut position = 0usize;

    if find_jpeg_marker(&mut position, &header) != 0xd8 {
        return false;
    }
    if find_jpeg_marker(&mut position, &header) != 0xe1 {
        return false;
    }
    position += 2; /* Skip size */
    if position + EXIF_STRING.len() <= header.len()
        && &header[position..position + EXIF_STRING.len()] == EXIF_STRING
    {
        return true;
    }
    if position + EXIF_XMP_STRING.len() <= header.len()
        && &header[position..position + EXIF_XMP_STRING.len()] == EXIF_XMP_STRING
    {
        return true;
    }
    false
}

fn find_svg_marker(position: &mut usize, data: &[u8], marker: &[u8]) -> bool {
    if marker.is_empty() || *position >= data.len() {
        return false;
    }
    if let Some(rel) = data[*position..]
        .windows(marker.len())
        .position(|w| w == marker)
    {
        *position += rel;
        true
    } else {
        false
    }
}

/// Checks whether a stream is an SVG document (`IsSVG`).
pub fn is_svg(stream: &mut dyn ImageStream) -> bool {
    let Some(url) = stream.url() else {
        return false;
    };
    if !url.contains(".svg") {
        return false;
    }

    let Ok(header) = stream.peek(4096) else {
        return false;
    };
    let mut position = 0usize;

    if !find_svg_marker(&mut position, &header, b"<?xml version=\"") || position != 0 {
        return false;
    }
    if !find_svg_marker(&mut position, &header, b">") || position <= 15 {
        return false;
    }
    if !find_svg_marker(&mut position, &header, b"<svg") || position < 19 {
        return false;
    }
    true
}

/// Checks whether a stream is a Truevision Targa (TGA) v2 file with footer (`IsTarga`).
pub fn is_targa(stream: &mut dyn ImageStream) -> bool {
    let Ok(header) = stream.peek(18) else {
        return false;
    };
    if header.len() < 18 {
        return false;
    }
    if header[1] > 1 {
        /* Color Map Type */
        return false;
    }
    if (header[1] != 0 || header[3 + 4] != 0)
        && !matches!(header[3 + 4], 8 | 15 | 16 | 24 | 32)
    {
        return false;
    }
    if (header[2] > 3 && header[2] < 9) || header[2] > 11 {
        /* Image Type */
        return false;
    }
    if get_wle(&header[8 + 4..8 + 6]) == 0 || get_wle(&header[8 + 6..8 + 8]) == 0 {
        /* Width / Height */
        return false;
    }
    if !matches!(header[8 + 8], 8 | 15 | 16 | 24 | 32) {
        return false;
    }
    if (header[8 + 9] & 0xc0) != 0 {
        /* Reserved bits */
        return false;
    }

    let Some(size) = stream.size() else {
        return false;
    };
    if size <= 18 + 26 {
        return false;
    }
    if !stream.can_seek() {
        return false;
    }

    let position = stream.tell();
    if stream.seek(size - 26).is_err() {
        return false;
    }
    let Ok(footer) = stream.peek(26) else {
        return false;
    };
    if footer.len() < 26 || &footer[8..26] != b"TRUEVISION-XFILE.\x00" {
        return false;
    }
    stream.seek(position).is_ok()
}

enum FormatMatcher {
    Magic(&'static [u8]),
    Detector(fn(&mut dyn ImageStream) -> bool),
}

struct ImageFormatEntry {
    codec: VlcFourcc,
    matcher: FormatMatcher,
}

const FORMATS: &[ImageFormatEntry] = &[
    ImageFormatEntry {
        codec: VLC_CODEC_XCF,
        matcher: FormatMatcher::Magic(b"gimp xcf file\0"),
    },
    ImageFormatEntry {
        codec: VLC_CODEC_XCF,
        matcher: FormatMatcher::Magic(b"gimp xcf v001\0"),
    },
    ImageFormatEntry {
        codec: VLC_CODEC_XCF,
        matcher: FormatMatcher::Magic(b"gimp xcf v002\0"),
    },
    ImageFormatEntry {
        codec: VLC_CODEC_PNG,
        matcher: FormatMatcher::Magic(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]),
    },
    ImageFormatEntry {
        codec: VLC_CODEC_GIF,
        matcher: FormatMatcher::Magic(b"GIF87a"),
    },
    ImageFormatEntry {
        codec: VLC_CODEC_GIF,
        matcher: FormatMatcher::Magic(b"GIF89a"),
    },
    /* XXX TIFF detection may be a bit weak */
    ImageFormatEntry {
        codec: VLC_CODEC_TIFF,
        matcher: FormatMatcher::Magic(&[b'I', b'I', 0x2a, 0x00]),
    },
    ImageFormatEntry {
        codec: VLC_CODEC_TIFF,
        matcher: FormatMatcher::Magic(&[b'M', b'M', 0x00, 0x2a]),
    },
    ImageFormatEntry {
        codec: VLC_CODEC_BMP,
        matcher: FormatMatcher::Detector(is_bmp),
    },
    ImageFormatEntry {
        codec: VLC_CODEC_PCX,
        matcher: FormatMatcher::Detector(is_pcx),
    },
    ImageFormatEntry {
        codec: VLC_CODEC_LBM,
        matcher: FormatMatcher::Detector(is_lbm),
    },
    ImageFormatEntry {
        codec: VLC_CODEC_PNM,
        matcher: FormatMatcher::Detector(is_pnm),
    },
    ImageFormatEntry {
        codec: VLC_CODEC_MXPEG,
        matcher: FormatMatcher::Detector(is_mxpeg),
    },
    ImageFormatEntry {
        codec: VLC_CODEC_JPEG,
        matcher: FormatMatcher::Detector(is_jfif),
    },
    ImageFormatEntry {
        codec: VLC_CODEC_JPEG,
        matcher: FormatMatcher::Detector(is_spiff),
    },
    ImageFormatEntry {
        codec: VLC_CODEC_JPEG,
        matcher: FormatMatcher::Detector(is_exif_xmp),
    },
    ImageFormatEntry {
        codec: VLC_CODEC_WEBP,
        matcher: FormatMatcher::Detector(is_webp),
    },
    ImageFormatEntry {
        codec: VLC_CODEC_FARBFELD,
        matcher: FormatMatcher::Magic(b"farbfeld"),
    },
    ImageFormatEntry {
        codec: VLC_CODEC_BPG,
        matcher: FormatMatcher::Magic(&[b'B', b'P', b'G', 0xFB]),
    },
    ImageFormatEntry {
        codec: VLC_CODEC_SVG,
        matcher: FormatMatcher::Detector(is_svg),
    },
    ImageFormatEntry {
        codec: VLC_CODEC_TARGA,
        matcher: FormatMatcher::Detector(is_targa),
    },
];

/// Probes `stream` against all supported image formats (`Detect` in `modules/demux/image.c`).
pub fn detect_image_codec(stream: &mut dyn ImageStream) -> Option<VlcFourcc> {
    let mut cached_peek: Vec<u8> = Vec::new();

    for entry in FORMATS {
        match entry.matcher {
            FormatMatcher::Detector(detect_fn) => {
                if detect_fn(stream) {
                    return Some(entry.codec);
                }
                if stream.seek(0).is_err() {
                    return None;
                }
                /* Seeking invalidates the current peek buffer */
                cached_peek.clear();
            }
            FormatMatcher::Magic(marker) => {
                if cached_peek.len() < marker.len() {
                    if let Ok(peeked) = stream.peek(marker.len()) {
                        cached_peek = peeked;
                    } else {
                        continue;
                    }
                }
                if cached_peek.len() >= marker.len() && &cached_peek[..marker.len()] == marker {
                    return Some(entry.codec);
                }
            }
        }
    }

    None
}

/// Parses a 16-byte Farbfeld header and consumes it from `stream` (`parse_farbfeld_header`).
pub fn parse_farbfeld_header(
    stream: &mut dyn ImageStream,
    fmt: &mut ImageEsFormat,
) -> VlcResult<()> {
    let peek = stream.peek(16)?;
    if peek.len() < 16 {
        return Err(VlcError::Generic("truncated farbfeld header".into()));
    }

    let width = get_dwbe(&peek[8..12]);
    let height = get_dwbe(&peek[12..16]);
    if width == 0 || height == 0 {
        return Err(VlcError::Generic("invalid farbfeld dimensions".into()));
    }

    /* Farbfeld is essentially just a header followed by pixels. */
    fmt.video.width = width;
    fmt.video.height = height;
    fmt.video.chroma = VLC_CODEC_RGBA64;
    fmt.codec = VLC_CODEC_RGBA64;

    let _ = stream.read(16)?;
    Ok(())
}

/// Loads the image payload from `stream` up to [`MAX_IMAGE_SIZE`] (`Load`).
pub fn load_image_data(stream: &mut dyn ImageStream) -> Option<ImagePacket> {
    let read_size = match stream.size() {
        Some(size) => {
            if size > MAX_IMAGE_SIZE as u64 {
                return None;
            }
            size as usize
        }
        None => MAX_IMAGE_SIZE,
    };

    let bytes = stream.read(read_size).ok()?;
    Some(ImagePacket::new(bytes))
}

/// Decodes `data` through `decoder` and repacks visible plane lines (`Decode`).
pub fn decode_image_packet(
    decoder: &mut dyn ImageDecoder,
    fmt: &mut ImageEsFormat,
    target_chroma: Option<VlcFourcc>,
    data: ImagePacket,
) -> Option<ImagePacket> {
    let image = decoder.decode_image(&data.frame.data, fmt, target_chroma)?;

    fmt.category = EsCategory::Video;
    fmt.codec = image.format.chroma;
    fmt.video = image.format.clone();

    let mut total_size = 0usize;
    for plane in &image.planes {
        total_size = total_size.checked_add(plane.pitch.checked_mul(plane.lines)?)?;
    }

    let mut packed = Vec::with_capacity(total_size);
    for plane in &image.planes {
        for y in 0..plane.visible_lines {
            let row_start = y * plane.pitch;
            let row_end = row_start.checked_add(plane.visible_pitch)?;
            if row_end > plane.pixels.len() {
                return None;
            }
            packed.extend_from_slice(&plane.pixels[row_start..row_end]);
        }
    }

    let mut out = ImagePacket::new(packed);
    out.icc_profile = image.icc_profile;
    Some(out)
}

/// Control queries mirroring `DEMUX_*` cases in `Control()`.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxControlQuery {
    CanSeek,
    GetPosition,
    SetPosition(f64),
    GetTime,
    SetTime(VlcTick),
    SetNextDemuxTime(VlcTick),
    GetLength,
    GetFps,
    GetMeta,
    HasUnsupportedMeta,
    GetAttachments,
    CanPause,
    SetPauseState(bool),
    CanControlPace,
    GetPtsDelay,
}

/// Typed response returned by [`ImageDemuxer::control`].
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxControlValue {
    Bool(bool),
    F64(f64),
    Tick(VlcTick),
    Ack,
}

/// Stateful pure-Rust image demuxer mirroring `demux_sys_t` and `Open`/`Demux`/`Control`/`Close`.
#[derive(Debug, Clone)]
pub struct ImageDemuxer {
    pub codec: VlcFourcc,
    pub data: Option<ImagePacket>,
    pub es: Option<u64>,
    pub duration: VlcTick,
    pub is_realtime: bool,
    pub pts_offset: VlcTick,
    pub pts_next: VlcTick,
    pub pts: ImageDate,
}

impl ImageDemuxer {
    /// Opens an image stream, mirroring `Open()` in `modules/demux/image.c`.
    pub fn open(
        stream: &mut dyn ImageStream,
        es_out: &mut dyn ImageEsOut,
        config: &ImageDemuxConfig,
        mut decoder: Option<&mut dyn ImageDecoder>,
        clock: &dyn ImageClock,
    ) -> VlcResult<Self> {
        let codec = detect_image_codec(stream)
            .ok_or_else(|| VlcError::Generic("unrecognized image format".into()))?;

        if codec == VLC_CODEC_MXPEG {
            /* Let avformat demux MxPEG files */
            return Err(VlcError::Generic("MxPEG delegated to avformat".into()));
        }

        let mut fmt = ImageEsFormat::new_video(codec);
        if codec == VLC_CODEC_FARBFELD {
            parse_farbfeld_header(stream, &mut fmt)?;
        }

        let mut data = load_image_data(stream);
        if let Some(ref pkt) = data {
            if codec == VLC_CODEC_GIF && is_animated_gif(&pkt.frame.data) {
                /* Animated GIF: let avformat demux it */
                return Err(VlcError::Generic("animated GIF delegated to avformat".into()));
            }
        }

        if config.decode {
            if let (Some(pkt), Some(dec)) = (data.take(), decoder.as_deref_mut()) {
                let target_chroma = config.chroma.as_deref().and_then(fourcc_from_string);
                data = decode_image_packet(dec, &mut fmt, target_chroma, pkt);
            }
        }

        fmt.id = config.id;
        fmt.group = config.group;
        let fps = parse_fps(&config.fps);
        fmt.video.frame_rate = fps.num;
        fmt.video.frame_rate_base = fps.den;

        let mut pts = ImageDate::init(fmt.video.frame_rate, fmt.video.frame_rate_base);
        pts.set(VLC_TICK_0);

        let es = es_out
            .add(&fmt)
            .ok_or_else(|| VlcError::Generic("es_out_Add failed".into()))?;

        let duration = vlc_tick_from_sec_f64(config.duration_sec);
        let is_realtime = config.realtime;
        let pts_offset = if is_realtime { clock.now() } else { 0 };

        Ok(Self {
            codec,
            data,
            es: Some(es),
            duration,
            is_realtime,
            pts_offset,
            pts_next: VLC_TICK_INVALID,
            pts,
        })
    }

    /// Emits frames up to the calculated deadline, mirroring `Demux()` in `modules/demux/image.c`.
    pub fn demux(&mut self, es_out: &mut dyn ImageEsOut, clock: &mut dyn ImageClock) -> DemuxStatus {
        if self.data.is_none() {
            return DemuxStatus::Eof;
        }

        let pts_first = self.pts_offset.saturating_add(self.pts.get());
        let deadline = if self.pts_next != VLC_TICK_INVALID {
            self.pts_next
        } else if self.is_realtime {
            let now = clock.now();
            if now.saturating_add(REALTIME_MAX_WAIT) < pts_first {
                es_out.set_pcr(now);
                clock.wait(now.saturating_add(REALTIME_MAX_WAIT));
                return DemuxStatus::Success;
            }
            now
        } else {
            pts_first.saturating_add(1)
        };

        loop {
            let pts = self.pts_offset.saturating_add(self.pts.get());
            if self.duration >= 0
                && pts >= VLC_TICK_0.saturating_add(self.pts_offset).saturating_add(self.duration)
            {
                return DemuxStatus::Eof;
            }

            if pts >= deadline {
                return DemuxStatus::Success;
            }

            let Some(template) = self.data.as_ref() else {
                return DemuxStatus::Eof;
            };
            let mut pkt = template.clone();
            let frame_pts = VLC_TICK_0.saturating_add(pts);
            pkt.frame.dts = frame_pts;
            pkt.frame.pts = frame_pts;

            es_out.set_pcr(frame_pts);
            if let Some(es_id) = self.es {
                es_out.send(es_id, pkt);
            }

            self.pts.increment(1);
        }
    }

    /// Handles demuxer control queries, mirroring `Control()` in `modules/demux/image.c`.
    pub fn control(
        &mut self,
        stream: &mut dyn ImageStream,
        query: DemuxControlQuery,
    ) -> VlcResult<DemuxControlValue> {
        match query {
            DemuxControlQuery::CanSeek => {
                Ok(DemuxControlValue::Bool(self.duration >= 0 && !self.is_realtime))
            }
            DemuxControlQuery::GetPosition => {
                let pos = if self.duration > 0 {
                    self.pts.get() as f64 / self.duration as f64
                } else {
                    0.0
                };
                Ok(DemuxControlValue::F64(pos))
            }
            DemuxControlQuery::SetPosition(position) => {
                if self.duration < 0 || self.is_realtime {
                    return Err(VlcError::Generic("cannot seek".into()));
                }
                let target = (position * self.duration as f64) as VlcTick;
                self.pts.set(target);
                Ok(DemuxControlValue::Ack)
            }
            DemuxControlQuery::GetTime => {
                Ok(DemuxControlValue::Tick(self.pts_offset.saturating_add(self.pts.get())))
            }
            DemuxControlQuery::SetTime(time) => {
                if self.duration < 0 || self.is_realtime {
                    return Err(VlcError::Generic("cannot set time".into()));
                }
                let clipped = time.saturating_sub(self.pts_offset).clamp(VLC_TICK_0, self.duration);
                self.pts.set(clipped);
                Ok(DemuxControlValue::Ack)
            }
            DemuxControlQuery::SetNextDemuxTime(next_time) => {
                let pts_next = VLC_TICK_0.saturating_add(next_time);
                if self.pts_next == VLC_TICK_INVALID {
                    self.pts_offset = pts_next - VLC_TICK_0;
                }
                self.pts_next = pts_next;
                Ok(DemuxControlValue::Ack)
            }
            DemuxControlQuery::GetLength => Ok(DemuxControlValue::Tick(self.duration.max(0))),
            DemuxControlQuery::GetFps => {
                let fps = if self.pts.divider_den == 0 {
                    0.0
                } else {
                    self.pts.divider_num as f64 / self.pts.divider_den as f64
                };
                Ok(DemuxControlValue::F64(fps))
            }
            DemuxControlQuery::GetMeta
            | DemuxControlQuery::HasUnsupportedMeta
            | DemuxControlQuery::GetAttachments => {
                Err(VlcError::Generic("not supported by image demuxer".into()))
            }
            DemuxControlQuery::CanPause => Ok(DemuxControlValue::Bool(stream.can_pause())),
            DemuxControlQuery::SetPauseState(paused) => {
                stream.set_pause_state(paused)?;
                Ok(DemuxControlValue::Ack)
            }
            DemuxControlQuery::CanControlPace => {
                Ok(DemuxControlValue::Bool(stream.can_control_pace()))
            }
            DemuxControlQuery::GetPtsDelay => Ok(DemuxControlValue::Tick(stream.pts_delay())),
        }
    }

    /// Releases held image data and closes the demuxer, mirroring `Close()`.
    pub fn close(mut self) {
        self.data = None;
        self.es = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_magic_and_structured_image_formats() {
        let mut png = MemoryImageStream::new(vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]);
        assert_eq!(detect_image_codec(&mut png), Some(VLC_CODEC_PNG));

        let mut pnm = MemoryImageStream::new(b"P6\n640 480\n255\n".to_vec());
        assert_eq!(detect_image_codec(&mut pnm), Some(VLC_CODEC_PNM));

        let mut webp = MemoryImageStream::new(b"RIFF\x24\x00\x00\x00WEBPVP8 \x10\x00\x00\x00data".to_vec());
        assert_eq!(detect_image_codec(&mut webp), Some(VLC_CODEC_WEBP));
        assert_eq!(webp.tell(), 20);

        let mut svg = MemoryImageStream::new(
            b"<?xml version=\"1.0\" encoding=\"UTF-8\"?><svg xmlns=\"http://www.w3.org/2000/svg\"/>"
                .to_vec(),
        )
        .with_url("file:///icon.svg");
        assert_eq!(detect_image_codec(&mut svg), Some(VLC_CODEC_SVG));
    }

    #[test]
    fn detects_still_vs_animated_gif() {
        // Still GIF89a with 1 image descriptor (0x2C) and trailer (0x3B)
        let still_gif = vec![
            b'G', b'I', b'F', b'8', b'9', b'a', // header
            1, 0, 1, 0, 0x00, 0, 0, // LSD (no GCT)
            0x2C, 0, 0, 0, 0, 1, 0, 1, 0, 0x00, // Image Descriptor
            2,    // LZW min code size
            1, 0x44, 0, // Sub-block + terminator
            0x3B, // Trailer
        ];
        assert!(!is_animated_gif(&still_gif));

        // Animated GIF89a with 2 image descriptors
        let mut anim_gif = still_gif[..still_gif.len() - 1].to_vec();
        anim_gif.extend_from_slice(&[0x2C, 0, 0, 0, 0, 1, 0, 1, 0, 0x00, 2, 1, 0x44, 0, 0x3B]);
        assert!(is_animated_gif(&anim_gif));
    }

    #[test]
    fn detects_targa_footer_and_farbfeld_header() {
        let mut tga = vec![0u8; 64];
        tga[2] = 2; // uncompressed true-color
        tga[12] = 16; // width = 16
        tga[14] = 16; // height = 16
        tga[16] = 24; // 24 bpp
        let footer_start = tga.len() - 26;
        tga[footer_start + 8..].copy_from_slice(b"TRUEVISION-XFILE.\x00");
        let mut tga_stream = MemoryImageStream::new(tga);
        assert_eq!(detect_image_codec(&mut tga_stream), Some(VLC_CODEC_TARGA));
        assert_eq!(tga_stream.tell(), 0);

        let mut ff = Vec::new();
        ff.extend_from_slice(b"farbfeld");
        ff.extend_from_slice(&320u32.to_be_bytes());
        ff.extend_from_slice(&240u32.to_be_bytes());
        ff.extend_from_slice(&[0xAB; 16]);
        let mut ff_stream = MemoryImageStream::new(ff);
        let mut fmt = ImageEsFormat::new_video(VLC_CODEC_FARBFELD);
        assert_eq!(detect_image_codec(&mut ff_stream), Some(VLC_CODEC_FARBFELD));
        parse_farbfeld_header(&mut ff_stream, &mut fmt).expect("valid farbfeld header");
        assert_eq!(fmt.video.width, 320);
        assert_eq!(fmt.video.height, 240);
        assert_eq!(fmt.codec, VLC_CODEC_RGBA64);
        assert_eq!(ff_stream.tell(), 16);
    }

    #[test]
    fn demuxes_frames_to_duration_and_supports_seek_control() {
        let mut stream = MemoryImageStream::new(vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 1, 2]);
        let mut es_out = MemoryEsOut::default();
        let mut clock = MockImageClock::new(0);
        let cfg = ImageDemuxConfig {
            duration_sec: 0.3,
            fps: "10/1".to_string(),
            decode: false,
            ..Default::default()
        };

        let mut demuxer =
            ImageDemuxer::open(&mut stream, &mut es_out, &cfg, None, &clock).expect("open png");
        assert_eq!(
            demuxer.control(&mut stream, DemuxControlQuery::CanSeek),
            Ok(DemuxControlValue::Bool(true))
        );
        assert_eq!(
            demuxer.control(&mut stream, DemuxControlQuery::GetFps),
            Ok(DemuxControlValue::F64(10.0))
        );

        let mut steps = 0;
        while demuxer.demux(&mut es_out, &mut clock) == DemuxStatus::Success {
            steps += 1;
        }
        // 3rd call emits the final frame at 200ms, advances pts to 300ms (duration),
        // and immediately returns Eof matching upstream modules/demux/image.c.
        assert_eq!(steps, 2);
        assert_eq!(es_out.packets.len(), 3);
        assert_eq!(demuxer.demux(&mut es_out, &mut clock), DemuxStatus::Eof);
        assert_eq!(es_out.packets.len(), 3);
        assert_eq!(es_out.packets[0].1.frame.pts, VLC_TICK_0 + VLC_TICK_0);
        assert_eq!(
            es_out.packets[1].1.frame.pts,
            VLC_TICK_0 + VLC_TICK_0 + vlc_tick_from_ms(100)
        );
        assert_eq!(
            es_out.packets[2].1.frame.pts,
            VLC_TICK_0 + VLC_TICK_0 + vlc_tick_from_ms(200)
        );

        assert_eq!(
            demuxer.control(&mut stream, DemuxControlQuery::SetPosition(0.5)),
            Ok(DemuxControlValue::Ack)
        );
        assert_eq!(
            demuxer.control(&mut stream, DemuxControlQuery::GetTime),
            Ok(DemuxControlValue::Tick(vlc_tick_from_ms(150)))
        );
        demuxer.close();
    }

    #[test]
    fn decodes_planes_preserves_icc_and_rejects_mxpeg() {
        struct MockDecoder;
        impl ImageDecoder for MockDecoder {
            fn decode_image(
                &mut self,
                _data: &[u8],
                _src_fmt: &ImageEsFormat,
                target_chroma: Option<VlcFourcc>,
            ) -> Option<ImagePicture> {
                Some(ImagePicture {
                    format: ImageVideoFormat {
                        chroma: target_chroma.unwrap_or(VLC_CODEC_RGBA64),
                        width: 2,
                        height: 2,
                        frame_rate: 10,
                        frame_rate_base: 1,
                    },
                    planes: vec![ImagePlane {
                        // pitch=4, visible_pitch=2, lines=2, visible_lines=2
                        pixels: vec![0x11, 0x22, 0xFF, 0xFF, 0x33, 0x44, 0xFF, 0xFF],
                        pitch: 4,
                        lines: 2,
                        visible_pitch: 2,
                        visible_lines: 2,
                    }],
                    icc_profile: Some(vec![0xAA, 0xBB, 0xCC]),
                })
            }
        }

        let mut dec = MockDecoder;
        let mut fmt = ImageEsFormat::new_video(VLC_CODEC_BMP);
        let raw = ImagePacket::new(vec![1, 2, 3]);
        let decoded = decode_image_packet(&mut dec, &mut fmt, None, raw).expect("decoded");
        assert_eq!(decoded.frame.data, vec![0x11, 0x22, 0x33, 0x44]);
        assert_eq!(decoded.icc_profile.as_deref(), Some(&[0xAA, 0xBB, 0xCC][..]));
        assert_eq!(fmt.codec, VLC_CODEC_RGBA64);

        // MxPEG stream (SOI + APP0 + COM "MXF\0") must be detected as VLC_CODEC_MXPEG and rejected in Open()
        let mut mxpeg = vec![
            0xFF, 0xD8, // SOI
            0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00, // APP0 (size 4 -> skips to offset 8)
            0xFF, 0xFE, 0x00, 0x06, b'M', b'X', b'F', 0x00, // COM with MXF\0
        ];
        mxpeg.resize(32, 0);
        let mut mx_stream = MemoryImageStream::new(mxpeg);
        assert_eq!(detect_image_codec(&mut mx_stream), Some(VLC_CODEC_MXPEG));
        let mut mx_es = MemoryEsOut::default();
        let clock = MockImageClock::new(0);
        assert!(ImageDemuxer::open(
            &mut mx_stream,
            &mut mx_es,
            &ImageDemuxConfig::default(),
            None,
            &clock
        )
        .is_err());
    }
}
