//! Pure-Rust port of `videolan/vlc` `src/misc/image.c` (and `include/vlc_image.h`
//! contract).
//!
//! Wrapper for image reading, writing, format conversion, and extension/MIME
//! fourcc lookup (`image_handler_t`).
//!
//! Upstream provenance:
//! - Original C source: `src/misc/image.c` (Copyright (C) 2004-2007 VLC authors and VideoLAN,
//!   Author: Gildas Bazin <gbazin@videolan.org>)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::VecDeque;
use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

// ============================================================================
// Image Codec FourCC Constants (from `include/vlc_fourcc.h` & `src/misc/image.c`)
// ============================================================================

pub const VLC_CODEC_QOI: VlcFourcc = VlcFourcc::from_bytes(*b"qoif");
pub const VLC_CODEC_PNG: VlcFourcc = VlcFourcc::from_bytes(*b"png ");
pub const VLC_CODEC_PPM: VlcFourcc = VlcFourcc::from_bytes(*b"ppm ");
pub const VLC_CODEC_PGM: VlcFourcc = VlcFourcc::from_bytes(*b"pgm ");
pub const VLC_CODEC_PGMYUV: VlcFourcc = VlcFourcc::from_bytes(*b"pgmy");
pub const VLC_CODEC_JPEG: VlcFourcc = VlcFourcc::from_bytes(*b"jpeg");
pub const VLC_CODEC_BPG: VlcFourcc = VlcFourcc::from_bytes([b'B', b'P', b'G', 0xFB]);
pub const VLC_CODEC_JPEGLS: VlcFourcc = VlcFourcc::from_bytes(*b"MJLS");
pub const VLC_CODEC_BMP: VlcFourcc = VlcFourcc::from_bytes(*b"bmp ");
pub const VLC_CODEC_FARBFELD: VlcFourcc = VlcFourcc::from_bytes(*b"farb");
pub const VLC_CODEC_TIFF: VlcFourcc = VlcFourcc::from_bytes(*b"tiff");
pub const VLC_CODEC_GIF: VlcFourcc = VlcFourcc::from_bytes(*b"gif ");
pub const VLC_CODEC_TARGA: VlcFourcc = VlcFourcc::from_bytes(*b"tga ");
pub const VLC_CODEC_SVG: VlcFourcc = VlcFourcc::from_bytes(*b"svg ");
pub const VLC_CODEC_PNM: VlcFourcc = VlcFourcc::from_bytes(*b"pnm ");
pub const VLC_CODEC_PCX: VlcFourcc = VlcFourcc::from_bytes(*b"pcx ");
pub const VLC_CODEC_WEBP: VlcFourcc = VlcFourcc::from_bytes(*b"WEBP");

pub const VLC_CODEC_PBM: VlcFourcc = VlcFourcc::from_bytes(*b"pbm ");
pub const VLC_CODEC_PAM: VlcFourcc = VlcFourcc::from_bytes(*b"pam ");
pub const VLC_CODEC_XPM: VlcFourcc = VlcFourcc::from_bytes(*b"xpm ");
pub const VLC_CODEC_XCF: VlcFourcc = VlcFourcc::from_bytes(*b"xcf ");
pub const VLC_CODEC_LBM: VlcFourcc = VlcFourcc::from_bytes(*b"lbm ");

/// Sentinel `VlcFourcc` representing an unknown/unset codec (`0`).
pub const VLC_FOURCC_NONE: VlcFourcc = VlcFourcc(0);

// ============================================================================
// Extension & MIME Lookup Tables (`ext_table`, `mime_table`)
// ============================================================================

#[derive(Debug, Copy, Clone)]
struct ExtEntry {
    codec: VlcFourcc,
    ext: &'static str,
}

const EXT_TABLE: &[ExtEntry] = &[
    ExtEntry { codec: VLC_CODEC_JPEG, ext: "jpeg" },
    ExtEntry { codec: VLC_CODEC_JPEG, ext: "jpg" },
    ExtEntry { codec: VLC_CODEC_JPEGLS, ext: "ljpg" },
    ExtEntry { codec: VLC_CODEC_BPG, ext: "bpg" },
    ExtEntry { codec: VLC_CODEC_PNG, ext: "png" },
    ExtEntry { codec: VLC_CODEC_PGM, ext: "pgm" },
    ExtEntry { codec: VLC_CODEC_PGMYUV, ext: "pgmyuv" },
    ExtEntry { codec: VLC_CODEC_PBM, ext: "pbm" },
    ExtEntry { codec: VLC_CODEC_PAM, ext: "pam" },
    ExtEntry { codec: VLC_CODEC_TARGA, ext: "tga" },
    ExtEntry { codec: VLC_CODEC_BMP, ext: "bmp" },
    ExtEntry { codec: VLC_CODEC_FARBFELD, ext: "farb" },
    ExtEntry { codec: VLC_CODEC_PNM, ext: "pnm" },
    ExtEntry { codec: VLC_CODEC_XPM, ext: "xpm" },
    ExtEntry { codec: VLC_CODEC_XCF, ext: "xcf" },
    ExtEntry { codec: VLC_CODEC_PCX, ext: "pcx" },
    ExtEntry { codec: VLC_CODEC_GIF, ext: "gif" },
    ExtEntry { codec: VLC_CODEC_QOI, ext: "qoi" },
    ExtEntry { codec: VLC_CODEC_SVG, ext: "svg" },
    ExtEntry { codec: VLC_CODEC_TIFF, ext: "tif" },
    ExtEntry { codec: VLC_CODEC_TIFF, ext: "tiff" },
    ExtEntry { codec: VLC_CODEC_WEBP, ext: "webp" },
    ExtEntry { codec: VLC_CODEC_LBM, ext: "lbm" },
    ExtEntry { codec: VLC_CODEC_PPM, ext: "ppm" },
];

#[derive(Debug, Copy, Clone)]
struct MimeEntry {
    codec: VlcFourcc,
    mime: &'static str,
}

const MIME_TABLE: &[MimeEntry] = &[
    MimeEntry { codec: VLC_CODEC_BMP, mime: "image/bmp" },
    MimeEntry { codec: VLC_CODEC_BMP, mime: "image/x-bmp" },
    MimeEntry { codec: VLC_CODEC_BMP, mime: "image/x-bitmap" },
    MimeEntry { codec: VLC_CODEC_BMP, mime: "image/x-ms-bmp" },
    MimeEntry { codec: VLC_CODEC_PNM, mime: "image/x-portable-anymap" },
    MimeEntry { codec: VLC_CODEC_PNM, mime: "image/x-portable-bitmap" },
    MimeEntry { codec: VLC_CODEC_PNM, mime: "image/x-portable-graymap" },
    MimeEntry { codec: VLC_CODEC_PNM, mime: "image/x-portable-pixmap" },
    MimeEntry { codec: VLC_CODEC_GIF, mime: "image/gif" },
    MimeEntry { codec: VLC_CODEC_JPEG, mime: "image/jpeg" },
    MimeEntry { codec: VLC_CODEC_BPG, mime: "image/bpg" },
    MimeEntry { codec: VLC_CODEC_FARBFELD, mime: "image/farbfeld" },
    MimeEntry { codec: VLC_CODEC_PCX, mime: "image/pcx" },
    MimeEntry { codec: VLC_CODEC_PNG, mime: "image/png" },
    MimeEntry { codec: VLC_CODEC_QOI, mime: "image/qoi" },
    MimeEntry { codec: VLC_CODEC_SVG, mime: "image/svg+xml" },
    MimeEntry { codec: VLC_CODEC_TIFF, mime: "image/tiff" },
    MimeEntry { codec: VLC_CODEC_TARGA, mime: "image/x-tga" },
    MimeEntry { codec: VLC_CODEC_WEBP, mime: "image/webp" },
    MimeEntry { codec: VLC_CODEC_XPM, mime: "image/x-xpixmap" },
];

/// Port of `image_Type2Fourcc`: maps an image type / extension string (case-insensitive)
/// to its `VlcFourcc`, returning `VLC_FOURCC_NONE` (`VlcFourcc(0)`) if unknown.
pub fn image_type_to_fourcc(image_type: &str) -> VlcFourcc {
    for entry in EXT_TABLE {
        if entry.ext.eq_ignore_ascii_case(image_type) {
            return entry.codec;
        }
    }
    VLC_FOURCC_NONE
}

/// Port of `image_Ext2Fourcc`: extracts the extension after the last `'.'` in `name`
/// and maps it via [`image_type_to_fourcc`].
pub fn image_ext_to_fourcc(name: &str) -> VlcFourcc {
    match name.rsplit_once('.') {
        Some((_, ext)) => image_type_to_fourcc(ext),
        None => VLC_FOURCC_NONE,
    }
}

/// Port of `image_Mime2Fourcc`: maps an exact MIME type string (e.g. `"image/png"`)
/// to its `VlcFourcc`, returning `VLC_FOURCC_NONE` (`VlcFourcc(0)`) if unknown.
pub fn image_mime_to_fourcc(mime: &str) -> VlcFourcc {
    for entry in MIME_TABLE {
        if entry.mime == mime {
            return entry.codec;
        }
    }
    VLC_FOURCC_NONE
}

// ============================================================================
// Video / ES Format, Picture & Picture FIFO Primitives
// ============================================================================

/// Color transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef,
    Linear,
    Srgb,
    Bt470Bg,
    Bt470M,
    Bt709,
    SmpteSt2084,
    Hlg,
}

/// Color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt2020,
    DciP3,
}

/// Color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601Limited,
    Bt601Full,
    Bt709Limited,
    Bt709Full,
    Bt2020Limited,
    Bt2020Full,
}

/// Video format description (`video_format_t` subset used by `image.c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub transfer: VideoTransferFunc,
    pub primaries: VideoColorPrimaries,
    pub space: VideoColorSpace,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self::new(VLC_FOURCC_NONE)
    }
}

impl VideoFormat {
    /// Initializes a `VideoFormat` matching `video_format_Init`.
    pub fn new(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            width: 0,
            height: 0,
            x_offset: 0,
            y_offset: 0,
            visible_width: 0,
            visible_height: 0,
            sar_num: 1,
            sar_den: 1,
            frame_rate: 0,
            frame_rate_base: 0,
            transfer: VideoTransferFunc::Undef,
            primaries: VideoColorPrimaries::Undef,
            space: VideoColorSpace::Undef,
        }
    }

    /// Port of `video_format_IsSameChroma`.
    pub fn is_same_chroma(&self, other: &Self) -> bool {
        self.chroma == other.chroma
    }
}

/// Elementary stream format description (`es_format_t` subset used by `image.c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self::init(EsCategory::Unknown, VLC_FOURCC_NONE)
    }
}

impl EsFormat {
    /// Port of `es_format_Init`.
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            video: VideoFormat::new(VLC_FOURCC_NONE),
        }
    }

    /// Port of `es_format_InitFromVideo`.
    pub fn init_from_video(video: VideoFormat) -> Self {
        Self {
            cat: EsCategory::Video,
            codec: video.chroma,
            video,
        }
    }
}

/// Decoded/converted video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub data: Vec<u8>,
    pub date: VlcTick,
    pub video_context: Option<u64>,
    pub has_chained_pics: bool,
}

impl Picture {
    pub fn new(format: VideoFormat, data: Vec<u8>) -> Self {
        Self {
            format,
            data,
            date: VLC_TICK_INVALID,
            video_context: None,
            has_chained_pics: false,
        }
    }
}

/// Thread-safe picture FIFO (`picture_fifo_t`).
#[derive(Debug, Default)]
pub struct PictureFifo {
    inner: Mutex<VecDeque<Picture>>,
}

impl PictureFifo {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(VecDeque::new()),
        }
    }

    /// Pushes a picture to the back of the FIFO (`picture_fifo_Push`).
    pub fn push(&self, pic: Picture) {
        if let Ok(mut queue) = self.inner.lock() {
            queue.push_back(pic);
        }
    }

    /// Pops the oldest picture from the FIFO (`picture_fifo_Pop`).
    pub fn pop(&self) -> Option<Picture> {
        self.inner.lock().ok().and_then(|mut queue| queue.pop_front())
    }

    /// Atomically pops the first picture and drains all remaining pictures,
    /// returning `(first_pic, lost_count)` as done in `ImageRead`.
    pub fn pop_one_and_drain(&self) -> (Option<Picture>, usize) {
        match self.inner.lock() {
            Ok(mut queue) => {
                let first = queue.pop_front();
                let lost = queue.len();
                queue.clear();
                (first, lost)
            }
            Err(_) => (None, 0),
        }
    }
}

// ============================================================================
// Pluggable Module Traits (`decoder_t`, `encoder_t`, `filter_t`, `stream_t`)
// ============================================================================

/// Image decoder instance (`decoder_t` + `decoder_owner`).
pub trait ImageDecoder: Send {
    fn fmt_in(&self) -> &EsFormat;
    fn fmt_out(&self) -> &EsFormat;

    /// Decode a frame (or drain when `frame` is `None`), queuing output pictures
    /// into `outfifo` (equivalent to `ImageQueueVideo`).
    fn decode(&mut self, frame: Option<&VlcFrame>, outfifo: &PictureFifo) -> VlcResult<()>;
}

/// Image encoder instance (`encoder_t`).
pub trait ImageEncoder: Send {
    fn fmt_in(&self) -> &EsFormat;
    fn fmt_out(&self) -> &EsFormat;

    /// Encode a picture into a compressed image frame (`vlc_encoder_EncodeVideo`).
    fn encode_video(&mut self, pic: &Picture) -> VlcResult<VlcFrame>;
}

/// Video format converter / resizer (`filter_t`).
pub trait VideoConverter: Send {
    fn fmt_in(&self) -> &EsFormat;
    fn fmt_out(&self) -> &EsFormat;

    /// Updates input and output formats for on-the-fly size changes.
    fn update_formats(&mut self, fmt_in: EsFormat, fmt_out: EsFormat);

    /// Converts/resizes a picture (`ops->filter_video`).
    fn filter_video(&mut self, pic: Picture) -> VlcResult<Picture>;
}

/// Stream data returned when opening a URL (`stream_t` snapshot).
#[derive(Debug, Clone)]
pub struct StreamData {
    pub bytes: Vec<u8>,
    pub mime_type: Option<String>,
}

/// Module factory trait analogous to `module_need_var` / `module_need` /
/// `vlc_filter_LoadModule` / `vlc_stream_NewURL`.
pub trait ImageModuleBackend: Send {
    fn create_decoder(&mut self, fmt_in: &EsFormat) -> VlcResult<Box<dyn ImageDecoder>>;

    fn create_encoder(
        &mut self,
        fmt_in: &EsFormat,
        fmt_out: &EsFormat,
    ) -> VlcResult<Box<dyn ImageEncoder>>;

    fn create_converter(
        &mut self,
        fmt_in: &EsFormat,
        video_context: Option<u64>,
        fmt_out: &EsFormat,
    ) -> VlcResult<Box<dyn VideoConverter>>;

    /// Reads bytes and optional MIME type from a URL/path.
    /// Defaults to reading local files and `file://` URLs via `std::fs`.
    fn read_url(&mut self, url: &str) -> VlcResult<StreamData> {
        read_local_url(url)
    }

    /// Writes encoded image bytes to a URL/path.
    /// Defaults to writing local files and `file://` URLs via `std::fs`.
    fn write_url(&mut self, url: &str, bytes: &[u8]) -> VlcResult<()> {
        write_local_url(url, bytes)
    }
}

/// Default filesystem-only backend when no codec modules are registered;
/// returns `VlcError::Unsupported` for decoder/encoder/converter creation
/// and uses `std::fs` for local URLs.
#[derive(Debug, Default)]
pub struct DefaultImageBackend;

impl ImageModuleBackend for DefaultImageBackend {
    fn create_decoder(&mut self, fmt_in: &EsFormat) -> VlcResult<Box<dyn ImageDecoder>> {
        Err(VlcError::Unsupported(format!(
            "no suitable decoder module for fourcc `{}`",
            fmt_in.codec
        )))
    }

    fn create_encoder(
        &mut self,
        _fmt_in: &EsFormat,
        fmt_out: &EsFormat,
    ) -> VlcResult<Box<dyn ImageEncoder>> {
        Err(VlcError::Unsupported(format!(
            "no suitable encoder module for fourcc `{}`",
            fmt_out.codec
        )))
    }

    fn create_converter(
        &mut self,
        _fmt_in: &EsFormat,
        _video_context: Option<u64>,
        _fmt_out: &EsFormat,
    ) -> VlcResult<Box<dyn VideoConverter>> {
        Err(VlcError::Unsupported("no video converter found".to_string()))
    }
}

fn strip_file_scheme(url: &str) -> Result<&str, VlcError> {
    if let Some(rest) = url.strip_prefix("file://") {
        // Handle `file:///C:/...` on Windows vs `file:///path` on Unix.
        let bytes = rest.as_bytes();
        if bytes.len() >= 3 && bytes[0] == b'/' && bytes[2] == b':' && bytes[1].is_ascii_alphabetic()
        {
            Ok(&rest[1..])
        } else {
            Ok(rest)
        }
    } else if url.contains("://") {
        Err(VlcError::Unsupported(format!(
            "unsupported URL scheme in default backend: {url}"
        )))
    } else {
        Ok(url)
    }
}

fn read_local_url(url: &str) -> VlcResult<StreamData> {
    let path_str = strip_file_scheme(url)?;
    let path = Path::new(path_str);
    let meta = fs::metadata(path).map_err(|e| VlcError::Io(format!("{url}: {e}")))?;
    if meta.len() > isize::MAX as u64 {
        return Err(VlcError::InvalidArg(format!("{url}: stream exceeds maximum size")));
    }
    let bytes = fs::read(path).map_err(|e| VlcError::Io(format!("{url}: {e}")))?;
    Ok(StreamData {
        bytes,
        mime_type: None,
    })
}

fn write_local_url(url: &str, bytes: &[u8]) -> VlcResult<()> {
    let path_str = strip_file_scheme(url)?;
    fs::write(Path::new(path_str), bytes).map_err(|e| VlcError::Io(format!("{url}: {e}")))
}

fn vlc_tick_now() -> VlcTick {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let micros = dur.as_micros();
    let clamped = micros.min(i64::MAX as u128) as i64;
    VLC_TICK_0.saturating_add(clamped)
}

// ============================================================================
// ImageHandler (`image_handler_t`)
// ============================================================================

/// Pure-Rust port of `image_handler_t` (`image_HandlerCreate` / `image_HandlerDelete`
/// and `pf_read`, `pf_read_url`, `pf_write`, `pf_write_url`, `pf_convert`).
pub struct ImageHandler<B: ImageModuleBackend = DefaultImageBackend> {
    backend: B,
    dec: Option<Box<dyn ImageDecoder>>,
    enc: Option<Box<dyn ImageEncoder>>,
    converter: Option<Box<dyn VideoConverter>>,
    outfifo: PictureFifo,
    last_warnings: Vec<String>,
}

impl ImageHandler<DefaultImageBackend> {
    /// Creates an [`ImageHandler`] using the default filesystem-only backend.
    pub fn new() -> Self {
        Self::with_backend(DefaultImageBackend)
    }
}

impl Default for ImageHandler<DefaultImageBackend> {
    fn default() -> Self {
        Self::new()
    }
}

impl<B: ImageModuleBackend> ImageHandler<B> {
    /// Port of `image_HandlerCreate`: creates a new `ImageHandler` backed by `backend`.
    pub fn with_backend(backend: B) -> Self {
        Self {
            backend,
            dec: None,
            enc: None,
            converter: None,
            outfifo: PictureFifo::new(),
            last_warnings: Vec::new(),
        }
    }

    /// Returns any non-fatal diagnostic warnings recorded during image operations
    /// (e.g., extra decoded pictures discarded from `outfifo`).
    pub fn warnings(&self) -> &[String] {
        &self.last_warnings
    }

    /// Clears recorded warnings.
    pub fn clear_warnings(&mut self) {
        self.last_warnings.clear();
    }

    /// Returns a reference to the underlying module backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Returns a mutable reference to the underlying module backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Port of `ImageRead`: decodes `frame` described by `es_in`, optionally converts
    /// chroma or resizes to match `fmt_out`, and populates missing fields in `fmt_out`.
    pub fn read(
        &mut self,
        mut frame: VlcFrame,
        es_in: &EsFormat,
        fmt_out: &mut VideoFormat,
    ) -> VlcResult<Picture> {
        if es_in.cat != EsCategory::Video {
            return Err(VlcError::InvalidArg(
                "input elementary stream is not VIDEO_ES".to_string(),
            ));
        }

        // Check if we can reuse the current decoder.
        if let Some(dec) = &self.dec
            && dec.fmt_in().codec != es_in.video.chroma
        {
            self.dec = None;
        }

        // Start a decoder if needed.
        if self.dec.is_none() {
            let dec = self.backend.create_decoder(es_in)?;
            if dec.fmt_out().cat != EsCategory::Video {
                return Err(VlcError::Generic(
                    "image decoder output is not VIDEO_ES".to_string(),
                ));
            }
            self.dec = Some(dec);
        }

        let now = vlc_tick_now();
        frame.pts = now;
        frame.dts = now;

        let pic = {
            let dec = self.dec.as_mut().ok_or_else(|| {
                VlcError::Generic("decoder missing after initialization".to_string())
            })?;

            let decode_res = dec.decode(Some(&frame), &self.outfifo);
            if decode_res.is_ok() {
                // Drain.
                let _ = dec.decode(None, &self.outfifo);
                let (first, lostcount) = self.outfifo.pop_one_and_drain();
                if lostcount > 0 {
                    self.last_warnings.push(format!(
                        "Image decoder output more than one picture ({lostcount})"
                    ));
                }
                first
            } else {
                None
            }
        };

        let mut pic = match pic {
            Some(p) => p,
            None => {
                self.last_warnings.push("no image decoded".to_string());
                return Err(VlcError::Generic("no image decoded".to_string()));
            }
        };

        let dec_out_video = self
            .dec
            .as_ref()
            .ok_or_else(|| VlcError::Generic("decoder missing".to_string()))?
            .fmt_out()
            .video
            .clone();
        let dec_out_es = self
            .dec
            .as_ref()
            .ok_or_else(|| VlcError::Generic("decoder missing".to_string()))?
            .fmt_out()
            .clone();

        if fmt_out.chroma == VLC_FOURCC_NONE {
            fmt_out.chroma = dec_out_video.chroma;
        }
        if fmt_out.width == 0
            && fmt_out.height != 0
            && dec_out_video.height != 0
            && dec_out_video.sar_den != 0
        {
            let w = (dec_out_video.width as i64)
                .saturating_mul(dec_out_video.sar_num as i64)
                .saturating_mul(fmt_out.height as i64)
                / (dec_out_video.height as i64)
                / (dec_out_video.sar_den as i64);
            fmt_out.width = w.max(0) as u32;
        }
        if fmt_out.height == 0
            && fmt_out.width != 0
            && dec_out_video.width != 0
            && dec_out_video.sar_num != 0
        {
            let h = (dec_out_video.height as i64)
                .saturating_mul(dec_out_video.sar_den as i64)
                .saturating_mul(fmt_out.width as i64)
                / (dec_out_video.width as i64)
                / (dec_out_video.sar_num as i64);
            fmt_out.height = h.max(0) as u32;
        }
        if fmt_out.width == 0 {
            fmt_out.width = dec_out_video.width;
        }
        if fmt_out.height == 0 {
            fmt_out.height = dec_out_video.height;
        }
        if fmt_out.visible_width == 0 {
            fmt_out.visible_width = fmt_out.width;
        }
        if fmt_out.visible_height == 0 {
            fmt_out.visible_height = fmt_out.height;
        }
        if fmt_out.transfer == VideoTransferFunc::Undef {
            fmt_out.transfer = dec_out_video.transfer;
        }
        if fmt_out.primaries == VideoColorPrimaries::Undef {
            fmt_out.primaries = dec_out_video.primaries;
        }
        if fmt_out.space == VideoColorSpace::Undef {
            fmt_out.space = dec_out_video.space;
        }

        // Check if we need chroma conversion or resizing.
        if !dec_out_video.is_same_chroma(fmt_out)
            || dec_out_video.width != fmt_out.width
            || dec_out_video.height != fmt_out.height
        {
            if let Some(conv) = &self.converter
                && (!conv.fmt_in().video.is_same_chroma(&dec_out_video)
                    || !conv.fmt_out().video.is_same_chroma(fmt_out))
            {
                self.converter = None;
            }

            if self.converter.is_none() {
                let conv = self.create_converter_internal(
                    &dec_out_es,
                    pic.video_context,
                    fmt_out,
                )?;
                self.converter = Some(conv);
            } else if let Some(conv) = self.converter.as_mut() {
                let mut new_out = conv.fmt_out().clone();
                new_out.video = fmt_out.clone();
                conv.update_formats(dec_out_es, new_out);
            }

            let conv = self.converter.as_mut().ok_or_else(|| {
                VlcError::Generic("converter missing after initialization".to_string())
            })?;
            pic = conv.filter_video(pic)?;
            if pic.has_chained_pics {
                return Err(VlcError::Generic(
                    "video converter returned chained pictures".to_string(),
                ));
            }
        } else {
            *fmt_out = dec_out_video;
        }

        Ok(pic)
    }

    /// Port of `ImageReadUrl`: reads an image from `url`, infers format from MIME
    /// type or file extension, and decodes it via [`ImageHandler::read`].
    pub fn read_url(&mut self, url: &str, fmt_out: &mut VideoFormat) -> VlcResult<Picture> {
        let stream = self.backend.read_url(url)?;
        if stream.bytes.len() > isize::MAX as usize {
            return Err(VlcError::InvalidArg(format!("could not read {url}")));
        }

        let mut chroma = VLC_FOURCC_NONE;
        if let Some(mime) = &stream.mime_type {
            chroma = image_mime_to_fourcc(mime);
        }
        if chroma == VLC_FOURCC_NONE {
            chroma = image_ext_to_fourcc(url);
        }

        let fmt_in = EsFormat::init(EsCategory::Video, chroma);
        let frame = VlcFrame::new(stream.bytes);
        self.read(frame, &fmt_in, fmt_out)
    }

    /// Port of `ImageWrite`: encodes `pic` (with input format `fmt_in`) into `codec`
    /// with target `fmt_out`, inserting a converter filter if chroma or size differs.
    pub fn write(
        &mut self,
        pic: &Picture,
        fmt_in: &VideoFormat,
        codec: VlcFourcc,
        fmt_out: &VideoFormat,
    ) -> VlcResult<VlcFrame> {
        if let Some(enc) = &self.enc
            && (enc.fmt_out().codec != codec
                || enc.fmt_out().video.width != fmt_out.width
                || enc.fmt_out().video.height != fmt_out.height)
        {
            self.enc = None;
        }

        if self.enc.is_none() {
            let enc = self.create_encoder_internal(fmt_in, codec, fmt_out)?;
            self.enc = Some(enc);
        }

        let enc_in_es = self
            .enc
            .as_ref()
            .ok_or_else(|| VlcError::Generic("encoder missing".to_string()))?
            .fmt_in()
            .clone();

        let working_pic = if !enc_in_es.video.is_same_chroma(fmt_in)
            || enc_in_es.video.width != fmt_in.width
            || enc_in_es.video.height != fmt_in.height
        {
            if let Some(conv) = &self.converter
                && (!conv.fmt_in().video.is_same_chroma(fmt_in)
                    || !conv.fmt_out().video.is_same_chroma(&enc_in_es.video))
            {
                self.converter = None;
            }

            if self.converter.is_none() {
                let conv_in = EsFormat::init_from_video(fmt_in.clone());
                let conv = self.create_converter_internal(
                    &conv_in,
                    pic.video_context,
                    &enc_in_es.video,
                )?;
                self.converter = Some(conv);
            } else if let Some(conv) = self.converter.as_mut() {
                conv.update_formats(EsFormat::init_from_video(fmt_in.clone()), enc_in_es);
            }

            let conv = self.converter.as_mut().ok_or_else(|| {
                VlcError::Generic("converter missing after initialization".to_string())
            })?;
            let converted = conv.filter_video(pic.clone())?;
            if converted.has_chained_pics {
                return Err(VlcError::Generic(
                    "video converter returned chained pictures".to_string(),
                ));
            }
            converted
        } else {
            pic.clone()
        };

        let enc = self
            .enc
            .as_mut()
            .ok_or_else(|| VlcError::Generic("encoder missing".to_string()))?;
        enc.encode_video(&working_pic)
    }

    /// Port of `ImageWriteUrl`: encodes `pic` (guessing `codec` from `url` extension
    /// when `codec == VLC_FOURCC_NONE`) and writes the encoded bytes to `url`.
    pub fn write_url(
        &mut self,
        pic: &Picture,
        fmt_in: &VideoFormat,
        mut codec: VlcFourcc,
        fmt_out: &VideoFormat,
        url: &str,
    ) -> VlcResult<()> {
        if codec == VLC_FOURCC_NONE {
            codec = image_ext_to_fourcc(url);
        }

        let fmt_out_copy = fmt_out.clone();
        let frame = self.write(pic, fmt_in, codec, &fmt_out_copy)?;
        self.backend.write_url(url, &frame.data)
    }

    /// Port of `ImageConvert`: converts `pic` from `fmt_in` to `fmt_out`,
    /// deriving missing dimensions and SAR adjustments when unspecified.
    pub fn convert(
        &mut self,
        pic: &Picture,
        fmt_in: &VideoFormat,
        fmt_out: &mut VideoFormat,
    ) -> VlcResult<Picture> {
        if fmt_out.width == 0
            && fmt_out.height == 0
            && fmt_out.sar_num != 0
            && fmt_out.sar_den != 0
            && fmt_in.sar_den != 0
            && (fmt_out.sar_num as i64).saturating_mul(fmt_in.sar_den as i64)
                != (fmt_out.sar_den as i64).saturating_mul(fmt_in.sar_num as i64)
        {
            let w = (fmt_in.sar_num as i64)
                .saturating_mul(fmt_out.sar_den as i64)
                .saturating_mul(fmt_in.width as i64)
                / (fmt_in.sar_den as i64)
                / (fmt_out.sar_num as i64);
            let vw = (fmt_in.sar_num as i64)
                .saturating_mul(fmt_out.sar_den as i64)
                .saturating_mul(fmt_in.visible_width as i64)
                / (fmt_in.sar_den as i64)
                / (fmt_out.sar_num as i64);
            fmt_out.width = w.max(0) as u32;
            fmt_out.visible_width = vw.max(0) as u32;
        }

        if fmt_out.chroma == VLC_FOURCC_NONE {
            fmt_out.chroma = fmt_in.chroma;
        }
        if fmt_out.width == 0 {
            fmt_out.width = fmt_in.width;
            fmt_out.visible_width = fmt_in.width;
        }
        if fmt_out.height == 0 {
            fmt_out.height = fmt_in.height;
            fmt_out.visible_height = fmt_in.height;
        }
        if fmt_out.sar_num == 0 {
            fmt_out.sar_num = fmt_in.sar_num;
        }
        if fmt_out.sar_den == 0 {
            fmt_out.sar_den = fmt_in.sar_den;
        }

        if let Some(conv) = &self.converter
            && (!conv.fmt_in().video.is_same_chroma(fmt_in)
                || !conv.fmt_out().video.is_same_chroma(fmt_out))
        {
            self.converter = None;
        }

        if self.converter.is_none() {
            let conv_in = EsFormat::init_from_video(fmt_in.clone());
            let conv = self.create_converter_internal(&conv_in, pic.video_context, fmt_out)?;
            self.converter = Some(conv);
        } else if let Some(conv) = self.converter.as_mut() {
            conv.update_formats(
                EsFormat::init_from_video(fmt_in.clone()),
                EsFormat::init_from_video(fmt_out.clone()),
            );
        }

        let conv = self.converter.as_mut().ok_or_else(|| {
            VlcError::Generic("converter missing after initialization".to_string())
        })?;
        let out_pic = conv.filter_video(pic.clone())?;
        if out_pic.has_chained_pics {
            return Err(VlcError::Generic(
                "video converter returned chained pictures".to_string(),
            ));
        }
        Ok(out_pic)
    }

    /// Port of `CreateEncoder`: prepares `fmt_in` and `fmt_out` constraints before
    /// requesting an encoder from the backend.
    fn create_encoder_internal(
        &mut self,
        fmt_in: &VideoFormat,
        codec: VlcFourcc,
        fmt_out: &VideoFormat,
    ) -> VlcResult<Box<dyn ImageEncoder>> {
        let mut enc_in = EsFormat::init_from_video(fmt_in.clone());

        if fmt_out.width > 0 && fmt_out.height > 0 {
            enc_in.video.width = fmt_out.width;
            enc_in.video.height = fmt_out.height;

            if fmt_out.visible_width > 0 && fmt_out.visible_height > 0 {
                enc_in.video.visible_width = fmt_out.visible_width;
                enc_in.video.visible_height = fmt_out.visible_height;
            } else {
                enc_in.video.visible_width = fmt_out.width;
                enc_in.video.visible_height = fmt_out.height;
            }
        }

        enc_in.video.frame_rate = 25;
        enc_in.video.frame_rate_base = 1;

        let mut enc_out = EsFormat::init_from_video(fmt_out.clone());
        enc_out.codec = codec;
        enc_out.video.chroma = VLC_FOURCC_NONE;
        enc_out.video.width = enc_in.video.width;
        enc_out.video.height = enc_in.video.height;

        self.backend.create_encoder(&enc_in, &enc_out)
    }

    /// Port of `CreateConverter`: resets target offsets to `(0, 0)` and sets output
    /// codec to `fmt_out.chroma` before requesting a video converter from the backend.
    fn create_converter_internal(
        &mut self,
        fmt_in: &EsFormat,
        video_context: Option<u64>,
        fmt_out: &VideoFormat,
    ) -> VlcResult<Box<dyn VideoConverter>> {
        let mut filter_out = fmt_in.clone();
        filter_out.video = fmt_out.clone();
        // Whatever the input offset, write at offset 0 in the target image.
        filter_out.video.x_offset = 0;
        filter_out.video.y_offset = 0;
        filter_out.codec = fmt_out.chroma;

        self.backend.create_converter(fmt_in, video_context, &filter_out)
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    const FOURCC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
    const FOURCC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");

    struct MockDecoder {
        fmt_in: EsFormat,
        fmt_out: EsFormat,
        emit_count: usize,
    }

    impl ImageDecoder for MockDecoder {
        fn fmt_in(&self) -> &EsFormat {
            &self.fmt_in
        }

        fn fmt_out(&self) -> &EsFormat {
            &self.fmt_out
        }

        fn decode(&mut self, frame: Option<&VlcFrame>, outfifo: &PictureFifo) -> VlcResult<()> {
            if let Some(f) = frame {
                for _ in 0..self.emit_count {
                    outfifo.push(Picture::new(self.fmt_out.video.clone(), f.data.clone()));
                }
            }
            Ok(())
        }
    }

    struct MockEncoder {
        fmt_in: EsFormat,
        fmt_out: EsFormat,
    }

    impl ImageEncoder for MockEncoder {
        fn fmt_in(&self) -> &EsFormat {
            &self.fmt_in
        }

        fn fmt_out(&self) -> &EsFormat {
            &self.fmt_out
        }

        fn encode_video(&mut self, pic: &Picture) -> VlcResult<VlcFrame> {
            let mut out = Vec::with_capacity(4 + pic.data.len());
            out.extend_from_slice(&self.fmt_out.codec.to_bytes());
            out.extend_from_slice(&pic.data);
            Ok(VlcFrame::new(out))
        }
    }

    struct MockConverter {
        fmt_in: EsFormat,
        fmt_out: EsFormat,
    }

    impl VideoConverter for MockConverter {
        fn fmt_in(&self) -> &EsFormat {
            &self.fmt_in
        }

        fn fmt_out(&self) -> &EsFormat {
            &self.fmt_out
        }

        fn update_formats(&mut self, fmt_in: EsFormat, fmt_out: EsFormat) {
            self.fmt_in = fmt_in;
            self.fmt_out = fmt_out;
        }

        fn filter_video(&mut self, mut pic: Picture) -> VlcResult<Picture> {
            pic.format = self.fmt_out.video.clone();
            Ok(pic)
        }
    }

    struct MockBackend {
        decoder_calls: usize,
        encoder_calls: usize,
        converter_calls: usize,
        written_files: Vec<(String, Vec<u8>)>,
    }

    impl MockBackend {
        fn new() -> Self {
            Self {
                decoder_calls: 0,
                encoder_calls: 0,
                converter_calls: 0,
                written_files: Vec::new(),
            }
        }
    }

    impl ImageModuleBackend for MockBackend {
        fn create_decoder(&mut self, fmt_in: &EsFormat) -> VlcResult<Box<dyn ImageDecoder>> {
            self.decoder_calls += 1;
            let mut dec_in = fmt_in.clone();
            dec_in.codec = fmt_in.video.chroma;
            let mut out_vid = VideoFormat::new(FOURCC_I420);
            out_vid.width = 640;
            out_vid.height = 480;
            out_vid.visible_width = 640;
            out_vid.visible_height = 480;
            out_vid.transfer = VideoTransferFunc::Srgb;
            out_vid.primaries = VideoColorPrimaries::Bt709;
            out_vid.space = VideoColorSpace::Bt709Full;
            Ok(Box::new(MockDecoder {
                fmt_in: dec_in,
                fmt_out: EsFormat::init_from_video(out_vid),
                emit_count: 2,
            }))
        }

        fn create_encoder(
            &mut self,
            fmt_in: &EsFormat,
            fmt_out: &EsFormat,
        ) -> VlcResult<Box<dyn ImageEncoder>> {
            self.encoder_calls += 1;
            Ok(Box::new(MockEncoder {
                fmt_in: fmt_in.clone(),
                fmt_out: fmt_out.clone(),
            }))
        }

        fn create_converter(
            &mut self,
            fmt_in: &EsFormat,
            _video_context: Option<u64>,
            fmt_out: &EsFormat,
        ) -> VlcResult<Box<dyn VideoConverter>> {
            self.converter_calls += 1;
            assert_eq!(fmt_out.video.x_offset, 0);
            assert_eq!(fmt_out.video.y_offset, 0);
            assert_eq!(fmt_out.codec, fmt_out.video.chroma);
            Ok(Box::new(MockConverter {
                fmt_in: fmt_in.clone(),
                fmt_out: fmt_out.clone(),
            }))
        }

        fn read_url(&mut self, url: &str) -> VlcResult<StreamData> {
            Ok(StreamData {
                bytes: vec![0x89, b'P', b'N', b'G'],
                mime_type: if url.ends_with(".unknown") {
                    Some("image/webp".to_string())
                } else {
                    None
                },
            })
        }

        fn write_url(&mut self, url: &str, bytes: &[u8]) -> VlcResult<()> {
            self.written_files.push((url.to_string(), bytes.to_vec()));
            Ok(())
        }
    }

    #[test]
    fn fourcc_type_ext_and_mime_lookups() {
        assert_eq!(image_type_to_fourcc("jpg"), VLC_CODEC_JPEG);
        assert_eq!(image_type_to_fourcc("JPEG"), VLC_CODEC_JPEG);
        assert_eq!(image_type_to_fourcc("qoi"), VLC_CODEC_QOI);
        assert_eq!(image_type_to_fourcc("farb"), VLC_CODEC_FARBFELD);
        assert_eq!(image_type_to_fourcc("unknown"), VLC_FOURCC_NONE);

        assert_eq!(image_ext_to_fourcc("/tmp/photo.TIFF"), VLC_CODEC_TIFF);
        assert_eq!(image_ext_to_fourcc("archive.tar.png"), VLC_CODEC_PNG);
        assert_eq!(image_ext_to_fourcc("no_extension"), VLC_FOURCC_NONE);

        assert_eq!(image_mime_to_fourcc("image/svg+xml"), VLC_CODEC_SVG);
        assert_eq!(image_mime_to_fourcc("image/x-ms-bmp"), VLC_CODEC_BMP);
        assert_eq!(image_mime_to_fourcc("image/x-xpixmap"), VLC_CODEC_XPM);
        assert_eq!(image_mime_to_fourcc("IMAGE/PNG"), VLC_FOURCC_NONE);
    }

    #[test]
    fn image_read_aspect_ratio_conversion_and_extra_picture_warning() {
        let mut handler = ImageHandler::with_backend(MockBackend::new());
        let mut es_in = EsFormat::init(EsCategory::Video, VLC_CODEC_PNG);
        es_in.video.chroma = VLC_CODEC_PNG;

        // Request height = 240 with width = 0 and RGBA chroma -> width computed as 320
        // and converter instantiated with offsets reset to (0, 0).
        let mut fmt_out = VideoFormat::new(FOURCC_RGBA);
        fmt_out.height = 240;

        let pic = handler
            .read(VlcFrame::new(vec![1, 2, 3, 4]), &es_in, &mut fmt_out)
            .expect("decode and convert succeeds");

        assert_eq!(fmt_out.width, 320);
        assert_eq!(fmt_out.height, 240);
        assert_eq!(fmt_out.visible_width, 320);
        assert_eq!(fmt_out.visible_height, 240);
        assert_eq!(fmt_out.transfer, VideoTransferFunc::Srgb);
        assert_eq!(fmt_out.primaries, VideoColorPrimaries::Bt709);
        assert_eq!(fmt_out.space, VideoColorSpace::Bt709Full);
        assert_eq!(pic.format.chroma, FOURCC_RGBA);
        assert_eq!(pic.format.width, 320);
        assert_eq!(handler.backend().decoder_calls, 1);
        assert_eq!(handler.backend().converter_calls, 1);
        assert_eq!(handler.warnings().len(), 1);
        assert!(handler.warnings()[0].contains("more than one picture (1)"));

        // Second read with same codec reuses the decoder & converter.
        let mut fmt_out2 = VideoFormat::new(FOURCC_RGBA);
        fmt_out2.height = 240;
        let _ = handler
            .read(VlcFrame::new(vec![5, 6]), &es_in, &mut fmt_out2)
            .expect("reused decode succeeds");
        assert_eq!(handler.backend().decoder_calls, 1);
        assert_eq!(handler.backend().converter_calls, 1);
    }

    #[test]
    fn image_convert_computes_sar_adjusted_width() {
        let mut handler = ImageHandler::with_backend(MockBackend::new());

        let mut fmt_in = VideoFormat::new(FOURCC_I420);
        fmt_in.width = 720;
        fmt_in.height = 480;
        fmt_in.visible_width = 704;
        fmt_in.visible_height = 480;
        fmt_in.x_offset = 8;
        fmt_in.y_offset = 4;
        fmt_in.sar_num = 8;
        fmt_in.sar_den = 9;

        let pic_in = Picture::new(fmt_in.clone(), vec![0u8; 16]);

        // Convert to square pixels (1:1 SAR) and RGBA.
        let mut fmt_out = VideoFormat::new(FOURCC_RGBA);
        fmt_out.sar_num = 1;
        fmt_out.sar_den = 1;

        let pic_out = handler
            .convert(&pic_in, &fmt_in, &mut fmt_out)
            .expect("convert succeeds");

        assert_eq!(fmt_out.width, 640);
        assert_eq!(fmt_out.visible_width, 625);
        assert_eq!(fmt_out.height, 480);
        assert_eq!(pic_out.format.x_offset, 0);
        assert_eq!(pic_out.format.y_offset, 0);
        assert_eq!(pic_out.format.chroma, FOURCC_RGBA);
    }

    #[test]
    fn image_write_url_guesses_codec_from_extension() {
        let mut handler = ImageHandler::with_backend(MockBackend::new());

        let mut fmt_in = VideoFormat::new(FOURCC_RGBA);
        fmt_in.width = 16;
        fmt_in.height = 16;
        let pic = Picture::new(fmt_in.clone(), vec![42u8; 8]);
        let fmt_out = VideoFormat::new(VLC_FOURCC_NONE);

        handler
            .write_url(&pic, &fmt_in, VLC_FOURCC_NONE, &fmt_out, "/tmp/out.webp")
            .expect("write_url succeeds");

        assert_eq!(handler.backend().written_files.len(), 1);
        let (path, bytes) = &handler.backend().written_files[0];
        assert_eq!(path, "/tmp/out.webp");
        assert_eq!(&bytes[..4], &VLC_CODEC_WEBP.to_bytes());
        assert_eq!(&bytes[4..], &[42u8; 8]);
    }
}
