//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/vlcaccess_image_provider.cpp`
//! (and corresponding declarations from `vlcaccess_image_provider.hpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2024 VLC authors and VideoLAN.
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later),
//! redistributed as part of the MediaStrike `vlc-rust` port (LGPL-2.1-or-later / GPL-2.0-or-later).
//!
//! Provides:
//! - [`VlcIoDevice`]: A read-only sequential [`IoDevice`] backed by a VLC access [`VlcStream`].
//! - [`VlcAccessImageProvider`]: An asynchronous image provider wrapping/unwrapping `image://vlcaccess/?uri=...` URIs.
//! - [`VlcAccessImageResponse`]: Asynchronous image load/decode/post-process response handle.
//! - [`VlcAccessImage`]: QML-facing URI helper deciding when to wrap artwork paths via `vlcaccess`.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::ops::{BitAnd, BitOr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::prelude::*;

/// Query item key used by [`VlcAccessImageProvider`] (`#define PATH_KEY "uri"`).
pub const PATH_KEY: &str = "uri";

/// Image provider identifier registered with QML (`VLCAccessImageProvider::providerId`).
pub const PROVIDER_ID: &str = "vlcaccess";

/// Aspect-ratio scaling mode mirroring `Qt::AspectRatioMode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AspectRatioMode {
    IgnoreAspectRatio,
    KeepAspectRatio,
    KeepAspectRatioByExpanding,
}

/// 2D integer size mirroring `QSize`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

impl Size {
    /// Creates a new `Size`.
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }

    /// Returns an invalid `Size(-1, -1)` matching default-constructed `QSize`.
    pub const fn invalid() -> Self {
        Self {
            width: -1,
            height: -1,
        }
    }

    /// Returns `true` if both dimensions are non-negative (`QSize::isValid`).
    pub const fn is_valid(self) -> bool {
        self.width >= 0 && self.height >= 0
    }

    /// Returns `true` if either dimension is `<= 0` (`QSize::isEmpty`).
    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// Scales `self` to `target` using `mode`, matching `QSize::scaled`.
    pub fn scaled(self, target: Size, mode: AspectRatioMode) -> Size {
        if mode == AspectRatioMode::IgnoreAspectRatio || self.width == 0 || self.height == 0 {
            return target;
        }

        let wd = self.width as i64;
        let ht = self.height as i64;
        let t_wd = target.width as i64;
        let t_ht = target.height as i64;

        let rw = t_ht.saturating_mul(wd) / ht;
        let use_height = match mode {
            AspectRatioMode::KeepAspectRatio => rw <= t_wd,
            AspectRatioMode::KeepAspectRatioByExpanding => rw >= t_wd,
            AspectRatioMode::IgnoreAspectRatio => unreachable!(),
        };

        if use_height {
            Size::new(rw as i32, target.height)
        } else {
            let rh = t_wd.saturating_mul(ht) / wd;
            Size::new(target.width, rh as i32)
        }
    }
}

/// Pixel format for [`Image`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ImageFormat {
    #[default]
    Invalid,
    Rgba8888,
    Rgb888,
    Grayscale8,
}

impl ImageFormat {
    /// Bytes per pixel for this format.
    pub const fn bytes_per_pixel(self) -> usize {
        match self {
            Self::Invalid => 0,
            Self::Rgba8888 => 4,
            Self::Rgb888 => 3,
            Self::Grayscale8 => 1,
        }
    }
}

/// Decoded raster image mirroring `QImage`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Image {
    pub width: i32,
    pub height: i32,
    pub format: ImageFormat,
    pub pixels: Vec<u8>,
}

impl Image {
    /// Returns a null/empty image (`QImage()`).
    pub fn null() -> Self {
        Self::default()
    }

    /// Constructs a validated image buffer.
    pub fn new(width: i32, height: i32, format: ImageFormat, pixels: Vec<u8>) -> VlcResult<Self> {
        if width <= 0 || height <= 0 || format == ImageFormat::Invalid {
            return Err(VlcError::InvalidArg(
                "invalid image dimensions or format".to_string(),
            ));
        }
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(format.bytes_per_pixel()))
            .ok_or_else(|| VlcError::InvalidArg("image buffer size overflow".to_string()))?;
        if pixels.len() != expected {
            return Err(VlcError::InvalidArg(format!(
                "pixel buffer length {} does not match expected {}",
                pixels.len(),
                expected
            )));
        }
        Ok(Self {
            width,
            height,
            format,
            pixels,
        })
    }

    /// Returns `true` if the image has no valid pixels (`QImage::isNull`).
    pub fn is_null(&self) -> bool {
        self.format == ImageFormat::Invalid
            || self.width <= 0
            || self.height <= 0
            || self.pixels.is_empty()
    }

    /// Returns the dimensions of the image.
    pub const fn size(&self) -> Size {
        Size::new(self.width, self.height)
    }

    /// Scales the image using nearest-neighbor sampling when a target size is provided.
    pub fn scaled_nearest(&self, target: Size) -> VlcResult<Self> {
        if self.is_null() {
            return Ok(Self::null());
        }
        if target.width <= 0 || target.height <= 0 {
            return Err(VlcError::InvalidArg(
                "target scaled size must be positive".to_string(),
            ));
        }
        if target.width == self.width && target.height == self.height {
            return Ok(self.clone());
        }

        let bpp = self.format.bytes_per_pixel();
        let src_w = self.width as usize;
        let src_h = self.height as usize;
        let dst_w = target.width as usize;
        let dst_h = target.height as usize;
        let mut out = vec![0u8; dst_w * dst_h * bpp];

        for dy in 0..dst_h {
            let sy = (dy * src_h) / dst_h;
            for dx in 0..dst_w {
                let sx = (dx * src_w) / dst_w;
                let src_idx = (sy * src_w + sx) * bpp;
                let dst_idx = (dy * dst_w + dx) * bpp;
                out[dst_idx..dst_idx + bpp].copy_from_slice(&self.pixels[src_idx..src_idx + bpp]);
            }
        }

        Self::new(target.width, target.height, self.format, out)
    }
}

/// Texture wrapper returned by [`VlcAccessImageResponse::texture_factory`],
/// mirroring `QQuickTextureFactory`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TextureFactory {
    pub image: Image,
}

impl TextureFactory {
    /// Mirrors `QQuickTextureFactory::textureFactoryForImage`.
    pub fn for_image(image: &Image) -> Option<Self> {
        if image.is_null() {
            None
        } else {
            Some(Self {
                image: image.clone(),
            })
        }
    }
}

/// Optional post-processing callback (`VLCAccessImageProvider::ImagePostProcessCb`).
pub type ImagePostProcessCb = Arc<dyn Fn(&Image, Size) -> Image + Send + Sync>;

/// Bitflags mirroring `QIODevice::OpenMode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OpenMode(u32);

impl OpenMode {
    pub const NOT_OPEN: Self = Self(0x0000);
    pub const READ_ONLY: Self = Self(0x0001);
    pub const WRITE_ONLY: Self = Self(0x0002);
    pub const READ_WRITE: Self = Self(0x0003);
    pub const APPEND: Self = Self(0x0004);
    pub const TRUNCATE: Self = Self(0x0008);
    pub const TEXT: Self = Self(0x0010);
    pub const UNBUFFERED: Self = Self(0x0020);

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }
}

impl BitOr for OpenMode {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitAnd for OpenMode {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

/// Byte-stream abstraction mirroring VLC's `stream_t` (`vlc_stream_*` / `vlc_access_NewMRL`).
pub trait VlcStream: Send {
    fn tell(&self) -> u64;
    fn size(&self) -> Option<u64>;
    fn seek(&mut self, pos: u64) -> VlcResult<()>;
    fn eof(&self) -> bool;
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
    fn can_seek(&self) -> bool {
        true
    }
}

/// Factory opening MRLs into [`VlcStream`] instances (mirroring `vlc_access_NewMRL`).
pub trait VlcAccessOpener: Send + Sync {
    fn open_mrl(&self, mrl: &str) -> VlcResult<Box<dyn VlcStream>>;
}

/// In-memory [`VlcStream`] implementation suitable for testing and buffered streams.
#[derive(Debug, Clone)]
pub struct MemoryVlcStream {
    data: Vec<u8>,
    pos: usize,
    eof_reached: bool,
    report_size: bool,
    seekable: bool,
}

impl MemoryVlcStream {
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            pos: 0,
            eof_reached: false,
            report_size: true,
            seekable: true,
        }
    }

    /// Configures whether `size()` reports `Some(len)` or `None` (unknown size).
    pub fn with_report_size(mut self, report_size: bool) -> Self {
        self.report_size = report_size;
        self
    }

    /// Configures whether `seek()` is supported.
    pub fn with_seekable(mut self, seekable: bool) -> Self {
        self.seekable = seekable;
        self
    }
}

impl VlcStream for MemoryVlcStream {
    fn tell(&self) -> u64 {
        self.pos as u64
    }

    fn size(&self) -> Option<u64> {
        if self.report_size {
            Some(self.data.len() as u64)
        } else {
            None
        }
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if !self.seekable {
            return Err(VlcError::Unsupported("stream is not seekable".to_string()));
        }
        let target = usize::try_from(pos)
            .map_err(|_| VlcError::InvalidArg("seek position overflows usize".to_string()))?;
        if target > self.data.len() {
            return Err(VlcError::InvalidArg("seek past end of stream".to_string()));
        }
        self.pos = target;
        self.eof_reached = false;
        Ok(())
    }

    fn eof(&self) -> bool {
        self.eof_reached || self.pos >= self.data.len()
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        if self.pos >= self.data.len() {
            self.eof_reached = true;
            return Ok(0);
        }
        let avail = self.data.len() - self.pos;
        let to_copy = avail.min(buf.len());
        buf[..to_copy].copy_from_slice(&self.data[self.pos..self.pos + to_copy]);
        self.pos += to_copy;
        if self.pos >= self.data.len() && to_copy < buf.len() {
            self.eof_reached = true;
        }
        Ok(to_copy)
    }

    fn can_seek(&self) -> bool {
        self.seekable
    }
}

/// Local filesystem [`VlcStream`] backed by `std::fs::File`.
pub struct LocalFileVlcStream {
    file: File,
    pos: u64,
    total_size: Option<u64>,
    eof_reached: bool,
}

impl LocalFileVlcStream {
    pub fn open(path: &str) -> VlcResult<Self> {
        let file = File::open(path)
            .map_err(|e| VlcError::Io(format!("failed to open local file '{path}': {e}")))?;
        let total_size = file.metadata().ok().map(|m| m.len());
        Ok(Self {
            file,
            pos: 0,
            total_size,
            eof_reached: false,
        })
    }
}

impl VlcStream for LocalFileVlcStream {
    fn tell(&self) -> u64 {
        self.pos
    }

    fn size(&self) -> Option<u64> {
        self.total_size
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        let new_pos = self
            .file
            .seek(SeekFrom::Start(pos))
            .map_err(|e| VlcError::Io(format!("seek failed: {e}")))?;
        self.pos = new_pos;
        self.eof_reached = false;
        Ok(())
    }

    fn eof(&self) -> bool {
        self.eof_reached
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let n = self
            .file
            .read(buf)
            .map_err(|e| VlcError::Io(format!("read failed: {e}")))?;
        self.pos = self.pos.saturating_add(n as u64);
        if n == 0 && !buf.is_empty() {
            self.eof_reached = true;
        }
        Ok(n)
    }
}

/// Default MRL opener supporting `file://` URLs and registered in-memory resources.
#[derive(Default)]
pub struct DefaultVlcAccessOpener {
    virtual_mrls: Mutex<HashMap<String, Vec<u8>>>,
}

impl DefaultVlcAccessOpener {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an in-memory payload for an arbitrary MRL (e.g. `http://...` or `smb://...`).
    pub fn register_mrl(&self, mrl: impl Into<String>, bytes: Vec<u8>) {
        if let Ok(mut map) = self.virtual_mrls.lock() {
            map.insert(mrl.into(), bytes);
        }
    }
}

impl VlcAccessOpener for DefaultVlcAccessOpener {
    fn open_mrl(&self, mrl: &str) -> VlcResult<Box<dyn VlcStream>> {
        if let Ok(map) = self.virtual_mrls.lock() {
            if let Some(bytes) = map.get(mrl) {
                return Ok(Box::new(MemoryVlcStream::new(bytes.clone())));
            }
        }

        let parsed = ParsedUrl::parse(mrl);
        if parsed.scheme().is_empty() || parsed.scheme() == "file" {
            let local_path = url_to_local_file_or_qrc(&parsed);
            return Ok(Box::new(LocalFileVlcStream::open(&local_path)?));
        }

        Err(VlcError::NotFound(format!(
            "no access handler registered for MRL '{mrl}'"
        )))
    }
}

/// Trait mirroring Qt's `QIODevice` interface used by `VLCIODevice` and `ImageReader`.
pub trait IoDevice: Send {
    fn open(&mut self, mode: OpenMode) -> bool;
    fn is_sequential(&self) -> bool;
    fn close(&mut self);
    fn pos(&self) -> i64;
    fn size(&self) -> i64;
    fn seek(&mut self, pos: i64) -> bool;
    fn at_end(&self) -> bool;
    fn reset(&mut self) -> bool;
    fn read_data(&mut self, data: &mut [u8]) -> i64;
    fn write_data(&mut self, data: &[u8]) -> i64;
    fn is_open(&self) -> bool;
}

/// Read-only `IoDevice` backed by VLC's access/stream layer (`VLCIODevice`).
pub struct VlcIoDevice {
    filename: String,
    stream: Option<Box<dyn VlcStream>>,
    open_mode: OpenMode,
    opener: Arc<dyn VlcAccessOpener>,
}

impl VlcIoDevice {
    /// Creates a new `VlcIoDevice` using [`DefaultVlcAccessOpener`].
    pub fn new(filename: impl Into<String>) -> Self {
        Self::with_opener(filename, Arc::new(DefaultVlcAccessOpener::new()))
    }

    /// Creates a new `VlcIoDevice` with an explicit [`VlcAccessOpener`].
    pub fn with_opener(filename: impl Into<String>, opener: Arc<dyn VlcAccessOpener>) -> Self {
        Self {
            filename: filename.into(),
            stream: None,
            open_mode: OpenMode::NOT_OPEN,
            opener,
        }
    }

    /// Returns the MRL/filename configured on this device.
    pub fn filename(&self) -> &str {
        &self.filename
    }

    /// Returns the active [`OpenMode`].
    pub fn open_mode(&self) -> OpenMode {
        self.open_mode
    }
}

impl IoDevice for VlcIoDevice {
    fn open(&mut self, mode: OpenMode) -> bool {
        // we only support reading
        if mode.intersects(OpenMode::WRITE_ONLY) {
            return false;
        }

        match self.opener.open_mrl(&self.filename) {
            Ok(stream) => {
                self.stream = Some(stream);
                self.open_mode = mode;
                true
            }
            Err(_) => {
                self.stream = None;
                self.open_mode = OpenMode::NOT_OPEN;
                false
            }
        }
    }

    fn is_sequential(&self) -> bool {
        assert!(self.stream.is_some(), "VlcIoDevice stream is not open");
        // some access (like http) will perform really poorly with the way
        // Qt uses the QIODevice (lots of seeks)
        // return !vlc_stream_CanSeek(m_stream);
        true
    }

    fn close(&mut self) {
        if self.stream.is_none() {
            return;
        }
        self.stream = None;
        self.open_mode = OpenMode::NOT_OPEN;
    }

    fn pos(&self) -> i64 {
        let stream = self
            .stream
            .as_ref()
            .expect("VlcIoDevice stream is not open");
        i64::try_from(stream.tell()).unwrap_or(i64::MAX)
    }

    fn size(&self) -> i64 {
        let stream = self
            .stream
            .as_ref()
            .expect("VlcIoDevice stream is not open");
        match stream.size() {
            Some(stream_size) => i64::try_from(stream_size).unwrap_or(-1),
            None => -1,
        }
    }

    fn seek(&mut self, pos: i64) -> bool {
        let stream = self
            .stream
            .as_mut()
            .expect("VlcIoDevice stream is not open");
        if pos < 0 {
            return false;
        }
        stream.seek(pos as u64).is_ok()
    }

    fn at_end(&self) -> bool {
        let stream = self
            .stream
            .as_ref()
            .expect("VlcIoDevice stream is not open");
        stream.eof()
    }

    fn reset(&mut self) -> bool {
        let stream = self
            .stream
            .as_mut()
            .expect("VlcIoDevice stream is not open");
        stream.seek(0).is_ok()
    }

    fn read_data(&mut self, data: &mut [u8]) -> i64 {
        let stream = self
            .stream
            .as_mut()
            .expect("VlcIoDevice stream is not open");
        match stream.read(data) {
            Ok(n) => n as i64,
            Err(_) => -1,
        }
    }

    fn write_data(&mut self, _data: &[u8]) -> i64 {
        assert!(self.stream.is_some(), "VlcIoDevice stream is not open");
        -1
    }

    fn is_open(&self) -> bool {
        self.stream.is_some()
    }
}

impl Drop for VlcIoDevice {
    fn drop(&mut self) {
        self.close();
    }
}

/// Simple `IoDevice` for `qrc://` resources and local files (mirroring `QFile(qrcPath)`).
pub struct QrcOrFileDevice {
    path: String,
    stream: Option<MemoryVlcStream>,
    file_stream: Option<LocalFileVlcStream>,
    qrc_resources: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    open_mode: OpenMode,
}

impl QrcOrFileDevice {
    pub fn new(path: impl Into<String>, qrc_resources: Arc<Mutex<HashMap<String, Vec<u8>>>>) -> Self {
        Self {
            path: path.into(),
            stream: None,
            file_stream: None,
            qrc_resources,
            open_mode: OpenMode::NOT_OPEN,
        }
    }
}

impl IoDevice for QrcOrFileDevice {
    fn open(&mut self, mode: OpenMode) -> bool {
        if mode.intersects(OpenMode::WRITE_ONLY) {
            return false;
        }
        if let Ok(map) = self.qrc_resources.lock() {
            if let Some(bytes) = map.get(&self.path) {
                self.stream = Some(MemoryVlcStream::new(bytes.clone()));
                self.open_mode = mode;
                return true;
            }
        }
        if let Ok(fs) = LocalFileVlcStream::open(&self.path) {
            self.file_stream = Some(fs);
            self.open_mode = mode;
            return true;
        }
        false
    }

    fn is_sequential(&self) -> bool {
        false
    }

    fn close(&mut self) {
        self.stream = None;
        self.file_stream = None;
        self.open_mode = OpenMode::NOT_OPEN;
    }

    fn pos(&self) -> i64 {
        if let Some(s) = &self.stream {
            s.tell() as i64
        } else if let Some(f) = &self.file_stream {
            f.tell() as i64
        } else {
            0
        }
    }

    fn size(&self) -> i64 {
        if let Some(s) = &self.stream {
            s.size().map(|v| v as i64).unwrap_or(-1)
        } else if let Some(f) = &self.file_stream {
            f.size().map(|v| v as i64).unwrap_or(-1)
        } else {
            -1
        }
    }

    fn seek(&mut self, pos: i64) -> bool {
        if pos < 0 {
            return false;
        }
        if let Some(s) = &mut self.stream {
            s.seek(pos as u64).is_ok()
        } else if let Some(f) = &mut self.file_stream {
            f.seek(pos as u64).is_ok()
        } else {
            false
        }
    }

    fn at_end(&self) -> bool {
        if let Some(s) = &self.stream {
            s.eof()
        } else if let Some(f) = &self.file_stream {
            f.eof()
        } else {
            true
        }
    }

    fn reset(&mut self) -> bool {
        self.seek(0)
    }

    fn read_data(&mut self, data: &mut [u8]) -> i64 {
        if let Some(s) = &mut self.stream {
            s.read(data).map(|n| n as i64).unwrap_or(-1)
        } else if let Some(f) = &mut self.file_stream {
            f.read(data).map(|n| n as i64).unwrap_or(-1)
        } else {
            -1
        }
    }

    fn write_data(&mut self, _data: &[u8]) -> i64 {
        -1
    }

    fn is_open(&self) -> bool {
        self.stream.is_some() || self.file_stream.is_some()
    }
}

/// Percent-encodes a string following `QUrl::FullyEncoded` query component rules.
pub fn percent_encode(input: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
    out
}

/// Percent-decodes a UTF-8 URL/query component (`QUrl::FullyDecoded`).
pub fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Parsed URL representation mirroring the subset of `QUrl` used by `VLCAccessImageProvider`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ParsedUrl {
    scheme: String,
    rest: String,
    query: Option<String>,
    fragment: Option<String>,
}

impl ParsedUrl {
    /// Parses a raw or encoded URL string.
    pub fn parse(raw: &str) -> Self {
        let (before_frag, fragment) = match raw.split_once('#') {
            Some((a, f)) => (a, Some(f.to_string())),
            None => (raw, None),
        };
        let (before_query, query) = match before_frag.split_once('?') {
            Some((a, q)) => (a, Some(q.to_string())),
            None => (before_frag, None),
        };

        let (scheme, rest) = split_scheme(before_query);
        Self {
            scheme,
            rest,
            query,
            fragment,
        }
    }

    /// Returns the lowercased URL scheme (or empty string if none).
    pub fn scheme(&self) -> &str {
        &self.scheme
    }

    /// Updates the URL scheme (lowercased).
    pub fn set_scheme(&mut self, scheme: &str) {
        self.scheme = scheme.to_ascii_lowercase();
    }

    /// Returns the hierarchy/path portion after `scheme:`.
    pub fn rest(&self) -> &str {
        &self.rest
    }

    /// Returns the raw query string without leading `?`.
    pub fn raw_query(&self) -> Option<&str> {
        self.query.as_deref()
    }

    /// Formats the URL as a string (`QUrl::toString(QUrl::FullyEncoded)`).
    pub fn to_encoded_string(&self) -> String {
        let mut out = String::new();
        if !self.scheme.is_empty() {
            out.push_str(&self.scheme);
            out.push(':');
            if self.scheme == "file" && !self.rest.starts_with("//") {
                out.push_str("//");
            }
        }
        out.push_str(&self.rest);
        if let Some(q) = &self.query {
            out.push('?');
            out.push_str(q);
        }
        if let Some(f) = &self.fragment {
            out.push('#');
            out.push_str(f);
        }
        out
    }
}

fn split_scheme(input: &str) -> (String, String) {
    if let Some(colon_idx) = input.find(':') {
        let candidate = &input[..colon_idx];
        let valid_scheme = !candidate.is_empty()
            && candidate
                .bytes()
                .enumerate()
                .all(|(i, b)| match (i, b) {
                    (0, b'A'..=b'Z' | b'a'..=b'z') => true,
                    (0, _) => false,
                    (_, b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'+' | b'-' | b'.') => true,
                    _ => false,
                })
            && !candidate.contains('/')
            && !candidate.contains('\\');

        if valid_scheme {
            return (
                candidate.to_ascii_lowercase(),
                input[colon_idx + 1..].to_string(),
            );
        }
    }
    (String::new(), input.to_string())
}

/// Converts a `qrc:` or `file:` URL to a local file or Qt resource path (`QQmlFile::urlToLocalFileOrQrc`).
pub fn url_to_local_file_or_qrc(url: &ParsedUrl) -> String {
    if url.scheme().eq_ignore_ascii_case("qrc") {
        let rest = url.rest();
        let trimmed = rest.trim_start_matches('/');
        return format!(":/{trimmed}");
    }
    if url.scheme().eq_ignore_ascii_case("file") {
        let rest = url.rest();
        if let Some(stripped) = rest.strip_prefix("//") {
            // Handle file:///path -> /path, or file://localhost/path -> /path
            if let Some(after_host) = stripped.strip_prefix("localhost/") {
                return percent_decode(&format!("/{after_host}"));
            }
            return percent_decode(stripped);
        }
        return percent_decode(rest);
    }
    url.to_encoded_string()
}

/// URL query string builder and parser mirroring `QUrlQuery`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct UrlQuery {
    items: Vec<(String, String)>,
}

impl UrlQuery {
    pub fn new() -> Self {
        Self::default()
    }

    /// Parses query parameters from a full URL (`QUrlQuery(url)`).
    pub fn from_url(url: &ParsedUrl) -> Self {
        match url.raw_query() {
            Some(q) => Self::parse(q),
            None => Self::new(),
        }
    }

    /// Parses query parameters from a raw query string (`a=b&c=d`).
    pub fn parse(query: &str) -> Self {
        let mut items = Vec::new();
        if query.is_empty() {
            return Self { items };
        }
        for pair in query.split('&') {
            if pair.is_empty() {
                continue;
            }
            let (k, v) = match pair.split_once('=') {
                Some((raw_k, raw_v)) => (percent_decode(raw_k), percent_decode(raw_v)),
                None => (percent_decode(pair), String::new()),
            };
            items.push((k, v));
        }
        Self { items }
    }

    /// Returns `true` if `key` exists in the query (`QUrlQuery::hasQueryItem`).
    pub fn has_query_item(&self, key: &str) -> bool {
        self.items.iter().any(|(k, _)| k == key)
    }

    /// Returns the decoded value for `key` (`QUrlQuery::queryItemValue(..., QUrl::FullyDecoded)`).
    pub fn query_item_value(&self, key: &str) -> Option<&str> {
        self.items
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// Appends a `(key, value)` pair (`QUrlQuery::addQueryItem`).
    pub fn add_query_item(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.items.push((key.into(), value.into()));
    }

    /// Encodes all query items (`QUrlQuery::toString(QUrl::FullyEncoded)`).
    pub fn to_encoded_string(&self) -> String {
        self.items
            .iter()
            .map(|(k, v)| format!("{}={}", percent_encode(k), percent_encode(v)))
            .collect::<Vec<_>>()
            .join("&")
    }
}

/// Decoder abstraction mirroring `QImageReader`'s format probing and pixel decoding.
pub trait ImageDecoder: Send + Sync {
    fn probe_size(&self, data: &[u8]) -> VlcResult<Size>;
    fn decode(&self, data: &[u8], scaled_size: Option<Size>) -> VlcResult<Image>;
}

/// Built-in pure-Rust image decoder supporting PPM (`P6`/`P5`) pixel decoding and
/// header dimension probing for PNG, BMP, GIF, and PPM.
#[derive(Debug, Default)]
pub struct BuiltinImageDecoder;

impl BuiltinImageDecoder {
    pub fn new() -> Self {
        Self
    }
}

impl ImageDecoder for BuiltinImageDecoder {
    fn probe_size(&self, data: &[u8]) -> VlcResult<Size> {
        // PNG signature + IHDR chunk
        if data.len() >= 24 && &data[0..8] == b"\x89PNG\r\n\x1a\n" && &data[12..16] == b"IHDR" {
            let w = u32::from_be_bytes([data[16], data[17], data[18], data[19]]) as i32;
            let h = u32::from_be_bytes([data[20], data[21], data[22], data[23]]) as i32;
            return Ok(Size::new(w, h));
        }

        // BMP header
        if data.len() >= 26 && &data[0..2] == b"BM" {
            let w = i32::from_le_bytes([data[18], data[19], data[20], data[21]]);
            let h = i32::from_le_bytes([data[22], data[23], data[24], data[25]]).abs();
            return Ok(Size::new(w, h));
        }

        // GIF87a / GIF89a
        if data.len() >= 10 && (&data[0..6] == b"GIF87a" || &data[0..6] == b"GIF89a") {
            let w = u16::from_le_bytes([data[6], data[7]]) as i32;
            let h = u16::from_le_bytes([data[8], data[9]]) as i32;
            return Ok(Size::new(w, h));
        }

        // Netpbm P5 / P6
        if let Ok((w, h, _, _)) = parse_netpbm_header(data) {
            return Ok(Size::new(w, h));
        }

        Err(VlcError::Unsupported(
            "unsupported or unrecognized image format".to_string(),
        ))
    }

    fn decode(&self, data: &[u8], scaled_size: Option<Size>) -> VlcResult<Image> {
        let (w, h, fmt, payload_offset) = parse_netpbm_header(data)?;
        let bpp = fmt.bytes_per_pixel();
        let expected = (w as usize)
            .checked_mul(h as usize)
            .and_then(|n| n.checked_mul(bpp))
            .ok_or_else(|| VlcError::InvalidArg("image dimensions overflow".to_string()))?;
        let available = data.len().saturating_sub(payload_offset);
        if available < expected {
            return Err(VlcError::InvalidArg(format!(
                "truncated Netpbm image data: expected {expected} bytes, got {available}"
            )));
        }

        let pixels = data[payload_offset..payload_offset + expected].to_vec();
        let img = Image::new(w, h, fmt, pixels)?;
        match scaled_size {
            Some(target) if target.is_valid() && !target.is_empty() => img.scaled_nearest(target),
            _ => Ok(img),
        }
    }
}

fn parse_netpbm_header(data: &[u8]) -> VlcResult<(i32, i32, ImageFormat, usize)> {
    if data.len() < 7 {
        return Err(VlcError::InvalidArg("image data too short".to_string()));
    }
    let fmt = match &data[0..2] {
        b"P6" => ImageFormat::Rgb888,
        b"P5" => ImageFormat::Grayscale8,
        _ => {
            return Err(VlcError::Unsupported(
                "not a binary Netpbm (P5/P6) image".to_string(),
            ));
        }
    };

    let mut idx = 2usize;
    let mut tokens = Vec::with_capacity(3);
    while tokens.len() < 3 && idx < data.len() {
        // Skip whitespace and `#` comments
        while idx < data.len() {
            let b = data[idx];
            if b == b'#' {
                while idx < data.len() && data[idx] != b'\n' {
                    idx += 1;
                }
            } else if b.is_ascii_whitespace() {
                idx += 1;
            } else {
                break;
            }
        }
        if idx >= data.len() {
            break;
        }
        let start = idx;
        while idx < data.len() && !data[idx].is_ascii_whitespace() && data[idx] != b'#' {
            idx += 1;
        }
        let tok = std::str::from_utf8(&data[start..idx])
            .map_err(|_| VlcError::InvalidArg("non-UTF8 Netpbm header".to_string()))?;
        let val = tok
            .parse::<i32>()
            .map_err(|_| VlcError::InvalidArg("invalid integer in Netpbm header".to_string()))?;
        tokens.push(val);
    }

    if tokens.len() != 3 || idx >= data.len() || !data[idx].is_ascii_whitespace() {
        return Err(VlcError::InvalidArg("incomplete Netpbm header".to_string()));
    }
    let (w, h, maxval) = (tokens[0], tokens[1], tokens[2]);
    if w <= 0 || h <= 0 || !(1..=255).contains(&maxval) {
        return Err(VlcError::InvalidArg(
            "invalid Netpbm width/height/maxval".to_string(),
        ));
    }

    // Exactly one whitespace byte separates maxval from raster bytes.
    Ok((w, h, fmt, idx + 1))
}

fn read_all_from_device(device: &mut dyn IoDevice) -> VlcResult<Vec<u8>> {
    if !device.is_open() && !device.open(OpenMode::READ_ONLY) {
        return Err(VlcError::Io("failed to open image I/O device".to_string()));
    }

    let mut out = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        let n = device.read_data(&mut buf);
        if n < 0 {
            return Err(VlcError::Io("failed reading from image I/O device".to_string()));
        }
        if n == 0 {
            break;
        }
        out.extend_from_slice(&buf[..n as usize]);
        if device.at_end() {
            break;
        }
    }
    Ok(out)
}

/// Asynchronous image reader task mirroring `ImageReader : public AsyncTask<QImage>`.
pub struct ImageReader {
    device: Box<dyn IoDevice>,
    requested_size: Size,
    error_str: String,
    post_process_cb: Option<ImagePostProcessCb>,
    decoder: Arc<dyn ImageDecoder>,
}

impl ImageReader {
    /// Creates a new `ImageReader` using [`BuiltinImageDecoder`].
    pub fn new(
        device: Box<dyn IoDevice>,
        requested_size: Size,
        post_process_cb: Option<ImagePostProcessCb>,
    ) -> Self {
        Self::with_decoder(
            device,
            requested_size,
            post_process_cb,
            Arc::new(BuiltinImageDecoder::new()),
        )
    }

    /// Creates a new `ImageReader` with an explicit [`ImageDecoder`].
    pub fn with_decoder(
        device: Box<dyn IoDevice>,
        requested_size: Size,
        post_process_cb: Option<ImagePostProcessCb>,
        decoder: Arc<dyn ImageDecoder>,
    ) -> Self {
        Self {
            device,
            requested_size,
            error_str: String::new(),
            post_process_cb,
            decoder,
        }
    }

    /// Returns the error string captured during execution (`ImageReader::errorString`).
    pub fn error_string(&self) -> &str {
        &self.error_str
    }

    /// Reads, optionally scales (`PreserveAspectCrop` / `KeepAspectRatioByExpanding`),
    /// and post-processes the image (`ImageReader::execute`).
    pub fn execute(&mut self) -> Image {
        let bytes = match read_all_from_device(&mut *self.device) {
            Ok(b) => b,
            Err(e) => {
                self.error_str = e.to_string();
                return Image::null();
            }
        };

        let scaled_size = if self.requested_size.is_valid() {
            match self.decoder.probe_size(&bytes) {
                Ok(source_size) if source_size.is_valid() => Some(
                    source_size.scaled(self.requested_size, AspectRatioMode::KeepAspectRatioByExpanding),
                ),
                _ => None,
            }
        } else {
            None
        };

        let mut img = match self.decoder.decode(&bytes, scaled_size) {
            Ok(img) => img,
            Err(e) => {
                self.error_str = e.to_string();
                return Image::null();
            }
        };

        if img.is_null() && self.error_str.is_empty() {
            self.error_str = "Decoded image is null.".to_string();
        }

        if !img.is_null() {
            if let Some(cb) = &self.post_process_cb {
                img = cb(&img, self.requested_size);
            }
        }

        img
    }
}

/// Shared runtime environment for resolving `vlcaccess` streams, `qrc://` assets, and decoders.
#[derive(Clone)]
pub struct AccessEnvironment {
    pub opener: Arc<dyn VlcAccessOpener>,
    pub qrc_resources: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    pub decoder: Arc<dyn ImageDecoder>,
}

impl Default for AccessEnvironment {
    fn default() -> Self {
        Self {
            opener: Arc::new(DefaultVlcAccessOpener::new()),
            qrc_resources: Arc::new(Mutex::new(HashMap::new())),
            decoder: Arc::new(BuiltinImageDecoder::new()),
        }
    }
}

#[derive(Debug, Default)]
struct ResponseState {
    finished: bool,
    result: Option<Image>,
    error_str: String,
}

/// Asynchronous image response mirroring `VLCAccessImageResponse : public QQuickImageResponse`.
pub struct VlcAccessImageResponse {
    image_post_process_cb: Option<ImagePostProcessCb>,
    state: Arc<(Mutex<ResponseState>, Condvar)>,
    cancelled: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl VlcAccessImageResponse {
    /// Creates and starts an asynchronous image response (`VLCAccessImageResponse::VLCAccessImageResponse`).
    pub fn new(
        url: &ParsedUrl,
        requested_size: Size,
        post_process_cb: Option<ImagePostProcessCb>,
    ) -> Self {
        Self::with_environment(url, requested_size, post_process_cb, &AccessEnvironment::default())
    }

    /// Creates and starts an asynchronous image response using an explicit [`AccessEnvironment`].
    pub fn with_environment(
        url: &ParsedUrl,
        requested_size: Size,
        post_process_cb: Option<ImagePostProcessCb>,
        env: &AccessEnvironment,
    ) -> Self {
        let mut reader = Self::build_reader(url, requested_size, post_process_cb.clone(), env);
        let state = Arc::new((Mutex::new(ResponseState::default()), Condvar::new()));
        let cancelled = Arc::new(AtomicBool::new(false));

        let state_bg = Arc::clone(&state);
        let cancelled_bg = Arc::clone(&cancelled);
        let worker = thread::spawn(move || {
            if cancelled_bg.load(Ordering::Acquire) {
                return;
            }
            let img = reader.execute();
            let err = reader.error_string().to_string();
            if cancelled_bg.load(Ordering::Acquire) {
                return;
            }

            let (lock, cvar) = &*state_bg;
            if let Ok(mut guard) = lock.lock() {
                if !guard.finished {
                    guard.result = if img.is_null() { None } else { Some(img) };
                    guard.error_str = err;
                    guard.finished = true;
                }
                cvar.notify_all();
            }
        });

        Self {
            image_post_process_cb: post_process_cb,
            state,
            cancelled,
            worker: Some(worker),
        }
    }

    fn build_reader(
        url: &ParsedUrl,
        requested_size: Size,
        post_process_cb: Option<ImagePostProcessCb>,
        env: &AccessEnvironment,
    ) -> ImageReader {
        let device: Box<dyn IoDevice> = if url.scheme().eq_ignore_ascii_case("qrc") {
            let qrc_path = url_to_local_file_or_qrc(url);
            Box::new(QrcOrFileDevice::new(
                qrc_path,
                Arc::clone(&env.qrc_resources),
            ))
        } else {
            let mut file_url = url.clone();
            if file_url.scheme().is_empty() {
                file_url.set_scheme("file");
            }
            Box::new(VlcIoDevice::with_opener(
                file_url.to_encoded_string(),
                Arc::clone(&env.opener),
            ))
        };

        ImageReader::with_decoder(device, requested_size, post_process_cb, Arc::clone(&env.decoder))
    }

    /// Returns the configured post-process callback, if any.
    pub fn post_process_cb(&self) -> Option<&ImagePostProcessCb> {
        self.image_post_process_cb.as_ref()
    }

    /// Waits up to `timeout` for the response to finish (`finished()` signal).
    pub fn wait_finished(&self, timeout: Duration) -> bool {
        let (lock, cvar) = &*self.state;
        let Ok(guard) = lock.lock() else {
            return false;
        };
        if guard.finished {
            return true;
        }
        let Ok((guard, _)) = cvar.wait_timeout(guard, timeout) else {
            return false;
        };
        guard.finished
    }

    /// Returns `true` if the response has finished or been cancelled.
    pub fn is_finished(&self) -> bool {
        let (lock, _) = &*self.state;
        lock.lock().map(|g| g.finished).unwrap_or(true)
    }

    /// Returns a [`TextureFactory`] if a valid image was produced (`VLCAccessImageResponse::textureFactory`).
    pub fn texture_factory(&self) -> Option<TextureFactory> {
        let (lock, _) = &*self.state;
        let guard = lock.lock().ok()?;
        guard.result.as_ref().and_then(TextureFactory::for_image)
    }

    /// Returns the error description (`VLCAccessImageResponse::errorString`).
    pub fn error_string(&self) -> String {
        let (lock, _) = &*self.state;
        let Ok(guard) = lock.lock() else {
            return "Unspecified error.".to_string();
        };
        let is_null = guard.result.as_ref().is_none_or(Image::is_null);
        if is_null && guard.error_str.is_empty() {
            "Unspecified error.".to_string()
        } else {
            guard.error_str.clone()
        }
    }

    /// Cancels the in-flight response and notifies waiters (`VLCAccessImageResponse::cancel`).
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
        let (lock, cvar) = &*self.state;
        if let Ok(mut guard) = lock.lock() {
            guard.finished = true;
            cvar.notify_all();
        }
    }
}

impl Drop for VlcAccessImageResponse {
    fn drop(&mut self) {
        self.cancel();
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

/// Asynchronous image provider (`VLCAccessImageProvider : public QQuickAsyncImageProvider`).
#[derive(Clone, Default)]
pub struct VlcAccessImageProvider {
    post_process_cb: Option<ImagePostProcessCb>,
    env: AccessEnvironment,
}

impl VlcAccessImageProvider {
    /// Provider ID (`VLCAccessImageProvider::providerId`).
    pub const PROVIDER_ID: &'static str = PROVIDER_ID;

    /// Constructs a new `VlcAccessImageProvider` with an optional post-process callback.
    pub fn new(cb: Option<ImagePostProcessCb>) -> Self {
        Self {
            post_process_cb: cb,
            env: AccessEnvironment::default(),
        }
    }

    /// Constructs a provider with an explicit [`AccessEnvironment`].
    pub fn with_environment(cb: Option<ImagePostProcessCb>, env: AccessEnvironment) -> Self {
        Self {
            post_process_cb: cb,
            env,
        }
    }

    /// Handles a QML image request (`VLCAccessImageProvider::requestImageResponse`).
    ///
    /// Returns `None` if the `id` URL does not contain the `uri` query item (`PATH_KEY`).
    pub fn request_image_response(
        &self,
        id: &str,
        requested_size: Size,
    ) -> Option<VlcAccessImageResponse> {
        let url = ParsedUrl::parse(id);
        let query = UrlQuery::from_url(&url);
        if !query.has_query_item(PATH_KEY) {
            return None;
        }

        let vlcurl = query.query_item_value(PATH_KEY)?;
        let target_url = ParsedUrl::parse(vlcurl);
        Some(VlcAccessImageResponse::with_environment(
            &target_url,
            requested_size,
            self.post_process_cb.clone(),
            &self.env,
        ))
    }

    /// Wraps an arbitrary artwork path into an `image://vlcaccess/?uri=...` URL
    /// (`VLCAccessImageProvider::wrapUri`).
    pub fn wrap_uri(path: &str) -> String {
        let mut query = UrlQuery::new();
        query.add_query_item(PATH_KEY, path);
        format!("image://{}/?{}", Self::PROVIDER_ID, query.to_encoded_string())
    }

    /// Requests an image directly from an unwrapped [`ParsedUrl`]
    /// (`VLCAccessImageProvider::requestImageResponseUnWrapped`).
    pub fn request_image_response_unwrapped(
        url: &ParsedUrl,
        requested_size: Size,
        cb: Option<ImagePostProcessCb>,
    ) -> VlcAccessImageResponse {
        VlcAccessImageResponse::new(url, requested_size, cb)
    }

    /// Variant of [`Self::request_image_response_unwrapped`] using a custom [`AccessEnvironment`].
    pub fn request_image_response_unwrapped_with_env(
        url: &ParsedUrl,
        requested_size: Size,
        cb: Option<ImagePostProcessCb>,
        env: &AccessEnvironment,
    ) -> VlcAccessImageResponse {
        VlcAccessImageResponse::with_environment(url, requested_size, cb, env)
    }
}

/// QML singleton helper (`VLCAccessImage`).
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct VlcAccessImage;

impl VlcAccessImage {
    pub const fn new() -> Self {
        Self
    }

    /// Adapts `path` for loading via `VlcAccessImageProvider` when needed (`VLCAccessImage::uri`).
    ///
    /// When `exclude_local_file_or_unknown_scheme` is `true`, paths with an empty,
    /// `qrc`, or `file` scheme are returned unchanged.
    pub fn uri(&self, path: &str, exclude_local_file_or_unknown_scheme: bool) -> String {
        if exclude_local_file_or_unknown_scheme {
            let url = ParsedUrl::parse(path);
            if url.scheme().is_empty() || url.scheme() == "qrc" || url.scheme() == "file" {
                return path.to_string();
            }
        }
        VlcAccessImageProvider::wrap_uri(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_ppm_p6(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
        let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
        for _ in 0..(w * h) {
            out.extend_from_slice(&rgb);
        }
        out
    }

    #[test]
    fn wrap_uri_and_access_image_scheme_filtering() {
        let helper = VlcAccessImage::new();
        assert_eq!(helper.uri("file:///tmp/cover.png", true), "file:///tmp/cover.png");
        assert_eq!(helper.uri("qrc:///icons/play.svg", true), "qrc:///icons/play.svg");
        assert_eq!(helper.uri("/local/cover.png", true), "/local/cover.png");

        let wrapped = helper.uri("http://example.com/art work.jpg?a=1&b=2", true);
        assert_eq!(
            wrapped,
            "image://vlcaccess/?uri=http%3A%2F%2Fexample.com%2Fart%20work.jpg%3Fa%3D1%26b%3D2"
        );

        let wrapped_local = helper.uri("file:///tmp/cover.png", false);
        assert_eq!(
            wrapped_local,
            "image://vlcaccess/?uri=file%3A%2F%2F%2Ftmp%2Fcover.png"
        );
    }

    #[test]
    fn size_scaled_keep_aspect_ratio_by_expanding() {
        let src = Size::new(200, 100);
        let req = Size::new(100, 100);
        let scaled = src.scaled(req, AspectRatioMode::KeepAspectRatioByExpanding);
        assert_eq!(scaled, Size::new(200, 100));

        let portrait = Size::new(100, 200);
        assert_eq!(
            portrait.scaled(req, AspectRatioMode::KeepAspectRatioByExpanding),
            Size::new(100, 200)
        );
    }

    #[test]
    fn vlc_io_device_lifecycle_and_operations() {
        let opener = Arc::new(DefaultVlcAccessOpener::new());
        opener.register_mrl("http://media.local/test.bin", vec![10, 20, 30, 40, 50]);

        let mut dev = VlcIoDevice::with_opener("http://media.local/test.bin", opener);
        assert!(!dev.open(OpenMode::WRITE_ONLY));
        assert!(!dev.open(OpenMode::READ_WRITE));
        assert!(dev.open(OpenMode::READ_ONLY));

        assert!(dev.is_sequential());
        assert_eq!(dev.size(), 5);
        assert_eq!(dev.pos(), 0);
        assert!(!dev.at_end());

        let mut buf = [0u8; 2];
        assert_eq!(dev.read_data(&mut buf), 2);
        assert_eq!(buf, [10, 20]);
        assert_eq!(dev.pos(), 2);

        assert!(!dev.seek(-1));
        assert!(dev.seek(4));
        assert_eq!(dev.read_data(&mut buf), 1);
        assert_eq!(buf[0], 50);
        assert!(dev.at_end());

        assert!(dev.reset());
        assert_eq!(dev.pos(), 0);
        assert_eq!(dev.write_data(&[1, 2]), -1);

        dev.close();
        assert!(!dev.is_open());
    }

    #[test]
    fn provider_request_image_response_decodes_scales_and_postprocesses() {
        let opener = Arc::new(DefaultVlcAccessOpener::new());
        opener.register_mrl("http://cdn.local/cover.ppm", make_ppm_p6(4, 2, [12, 34, 56]));

        let env = AccessEnvironment {
            opener,
            ..Default::default()
        };
        let cb: ImagePostProcessCb = Arc::new(|img, _req| {
            let mut modified = img.clone();
            if !modified.pixels.is_empty() {
                modified.pixels[0] = 255;
            }
            modified
        });

        let provider = VlcAccessImageProvider::with_environment(Some(cb), env);
        assert!(provider.request_image_response("image://vlcaccess/?other=1", Size::invalid()).is_none());

        let wrapped = VlcAccessImageProvider::wrap_uri("http://cdn.local/cover.ppm");
        let resp = provider
            .request_image_response(&wrapped, Size::new(2, 2))
            .expect("uri query item present");

        assert!(resp.wait_finished(Duration::from_millis(500)));
        let factory = resp.texture_factory().expect("decoded texture factory");
        // 4x2 scaled with KeepAspectRatioByExpanding into 2x2 => 4x2
        assert_eq!(factory.image.size(), Size::new(4, 2));
        assert_eq!(factory.image.pixels[0], 255);
        assert_eq!(factory.image.pixels[1], 34);
        assert_eq!(factory.image.pixels[2], 56);
    }

    #[test]
    fn qrc_response_and_error_reporting() {
        let env = AccessEnvironment::default();
        if let Ok(mut qrc) = env.qrc_resources.lock() {
            qrc.insert(":/art/badge.ppm".to_string(), make_ppm_p6(2, 2, [1, 2, 3]));
        }

        let qrc_url = ParsedUrl::parse("qrc:///art/badge.ppm");
        let ok_resp = VlcAccessImageProvider::request_image_response_unwrapped_with_env(
            &qrc_url,
            Size::invalid(),
            None,
            &env,
        );
        assert!(ok_resp.wait_finished(Duration::from_millis(500)));
        assert!(ok_resp.texture_factory().is_some());
        assert!(ok_resp.error_string().is_empty());

        let missing_url = ParsedUrl::parse("qrc:///art/missing.ppm");
        let err_resp = VlcAccessImageProvider::request_image_response_unwrapped_with_env(
            &missing_url,
            Size::invalid(),
            None,
            &env,
        );
        assert!(err_resp.wait_finished(Duration::from_millis(500)));
        assert!(err_resp.texture_factory().is_none());
        assert!(!err_resp.error_string().is_empty());
    }
}
