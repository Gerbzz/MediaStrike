//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/vlcaccess_image_provider.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/util/vlcaccess_image_provider.hpp`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (see upstream VLC headers)
//!
//! Provides the `VlcIoDevice` stream adapter (`VLCIODevice`), the asynchronous
//! `VlcAccessImageProvider` (`VLCAccessImageProvider`) for `image://vlcaccess/`
//! URIs, and the QML-facing `VlcAccessImage` URI helper (`VLCAccessImage`).

use std::io::{self, Read};
use std::sync::Arc;

use crate::prelude::*;

/// Provider identifier registered with QML (`VLCAccessImageProvider::providerId`).
pub const PROVIDER_ID: &str = "vlcaccess";

/// Query parameter key carrying the wrapped VLC MRL (`PATH_KEY` in upstream).
pub const PATH_KEY: &str = "uri";

/// Open mode flags mirroring `QIODevice::OpenMode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OpenMode(pub u32);

impl OpenMode {
    pub const NOT_OPEN: Self = Self(0);
    pub const READ_ONLY: Self = Self(1 << 0);
    pub const WRITE_ONLY: Self = Self(1 << 1);
    pub const READ_WRITE: Self = Self(Self::READ_ONLY.0 | Self::WRITE_ONLY.0);
    pub const APPEND: Self = Self(1 << 2);
    pub const TRUNCATE: Self = Self(1 << 3);
    pub const TEXT: Self = Self(1 << 4);
    pub const UNBUFFERED: Self = Self(1 << 5);

    /// Returns `true` if `flag` bits are all set in `self`.
    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }

    /// Returns `true` if any write bit is set (`QIODevice::WriteOnly`).
    pub const fn is_write_only(self) -> bool {
        (self.0 & Self::WRITE_ONLY.0) != 0
    }

    /// Returns `true` if `READ_ONLY` is requested.
    pub const fn is_read_only(self) -> bool {
        (self.0 & Self::READ_ONLY.0) != 0 && !self.is_write_only()
    }
}

/// Dimensions mirroring `QSize`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ImageSize {
    pub width: i32,
    pub height: i32,
}

impl ImageSize {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }

    /// Mirrors `QSize::isValid()` (`width >= 0 && height >= 0` with non-zero area for scaling).
    pub const fn is_valid(self) -> bool {
        self.width > 0 && self.height > 0
    }

    /// Mirrors `QSize::scaled(target, Qt::KeepAspectRatioByExpanding)`.
    pub fn scaled_expanding(self, target: Self) -> Self {
        if !self.is_valid() || !target.is_valid() {
            return target;
        }
        let sw = self.width as i64;
        let sh = self.height as i64;
        let tw = target.width as i64;
        let th = target.height as i64;

        // Compare sw / sh vs tw / th without floating point inaccuracy.
        if sw * th > tw * sh {
            // Source is wider than target ratio: match target height, expand width.
            let scaled_w = ((sw * th + sh / 2) / sh).max(1) as i32;
            Self::new(scaled_w, target.height)
        } else {
            // Source is taller or equal ratio: match target width, expand height.
            let scaled_h = ((sh * tw + sw / 2) / sw).max(1) as i32;
            Self::new(target.width, scaled_h)
        }
    }
}

/// Pure-Rust image buffer mirroring `QImage`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ImageData {
    pub width: u32,
    pub height: u32,
    pub rgba8: Vec<u8>,
}

impl ImageData {
    pub fn new(width: u32, height: u32, rgba8: Vec<u8>) -> VlcResult<Self> {
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or_else(|| VlcError::InvalidArg("image dimensions overflow".into()))?;
        if rgba8.len() != expected {
            return Err(VlcError::InvalidArg(format!(
                "expected {expected} RGBA bytes, got {}",
                rgba8.len()
            )));
        }
        Ok(Self {
            width,
            height,
            rgba8,
        })
    }

    pub const fn null() -> Self {
        Self {
            width: 0,
            height: 0,
            rgba8: Vec::new(),
        }
    }

    /// Mirrors `QImage::isNull()`.
    pub fn is_null(&self) -> bool {
        self.width == 0 || self.height == 0 || self.rgba8.is_empty()
    }

    pub const fn size(&self) -> ImageSize {
        ImageSize::new(self.width as i32, self.height as i32)
    }
}

/// Post-processing callback mirroring `VLCAccessImageProvider::ImagePostProcessCb`.
pub type ImagePostProcessCb = Arc<dyn Fn(&mut ImageData, ImageSize) -> ImageData + Send + Sync>;

/// Abstract VLC byte stream mirroring C `stream_t` operations used by `VLCIODevice`.
pub trait VlcStream: Send {
    /// Current byte offset (`vlc_stream_Tell`).
    fn tell(&self) -> u64;

    /// Total stream byte size if known (`vlc_stream_GetSize`).
    fn size(&self) -> Option<u64>;

    /// Seek to an absolute byte offset (`vlc_stream_Seek`).
    fn seek(&mut self, pos: u64) -> VlcResult<()>;

    /// Whether end-of-stream has been reached (`vlc_stream_Eof`).
    fn eof(&self) -> bool;

    /// Read up to `buf.len()` bytes into `buf` (`vlc_stream_Read`).
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
}

/// In-memory `VlcStream` implementation useful for testing and buffered sources.
#[derive(Debug, Clone, Default)]
pub struct MemoryVlcStream {
    data: Vec<u8>,
    cursor: usize,
    eof_reached: bool,
}

impl MemoryVlcStream {
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            cursor: 0,
            eof_reached: false,
        }
    }
}

impl VlcStream for MemoryVlcStream {
    fn tell(&self) -> u64 {
        self.cursor as u64
    }

    fn size(&self) -> Option<u64> {
        Some(self.data.len() as u64)
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        let target = usize::try_from(pos)
            .map_err(|_| VlcError::InvalidArg("seek offset exceeds addressable range".into()))?;
        if target > self.data.len() {
            return Err(VlcError::InvalidArg(format!(
                "seek offset {target} beyond stream size {}",
                self.data.len()
            )));
        }
        self.cursor = target;
        self.eof_reached = false;
        Ok(())
    }

    fn eof(&self) -> bool {
        self.eof_reached || self.cursor >= self.data.len()
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        if self.cursor >= self.data.len() {
            self.eof_reached = true;
            return Ok(0);
        }
        let avail = self.data.len() - self.cursor;
        let n = avail.min(buf.len());
        buf[..n].copy_from_slice(&self.data[self.cursor..self.cursor + n]);
        self.cursor += n;
        if self.cursor >= self.data.len() && n == 0 {
            self.eof_reached = true;
        }
        Ok(n)
    }
}

/// Stream opener callback representing `vlc_access_NewMRL`.
pub type VlcStreamOpener<'a> = dyn Fn(&str) -> VlcResult<Box<dyn VlcStream>> + Send + Sync + 'a;

/// Read-only I/O device backed by a VLC access `VlcStream` (`VLCIODevice`).
pub struct VlcIoDevice {
    filename: String,
    stream: Option<Box<dyn VlcStream>>,
    open_mode: OpenMode,
}

impl VlcIoDevice {
    /// Constructs a closed `VlcIoDevice` bound to `filename`.
    pub fn new(filename: impl Into<String>) -> Self {
        Self {
            filename: filename.into(),
            stream: None,
            open_mode: OpenMode::NOT_OPEN,
        }
    }

    /// Returns the configured MRL/filename.
    pub fn filename(&self) -> &str {
        &self.filename
    }

    /// Returns whether the underlying stream is currently open.
    pub fn is_open(&self) -> bool {
        self.stream.is_some()
    }

    /// Opens the device using `opener` (`vlc_access_NewMRL`).
    ///
    /// Rejects write modes (`OpenMode::WRITE_ONLY`), matching upstream `VLCIODevice::open`.
    pub fn open(&mut self, mode: OpenMode, opener: &VlcStreamOpener<'_>) -> bool {
        if mode.is_write_only() || !mode.is_read_only() {
            return false;
        }
        if self.stream.is_some() {
            self.close();
        }
        match opener(&self.filename) {
            Ok(stream) => {
                self.stream = Some(stream);
                self.open_mode = mode;
                true
            }
            Err(_) => false,
        }
    }

    /// Opens the device directly with an already-constructed `VlcStream`.
    pub fn open_with_stream(&mut self, mode: OpenMode, stream: Box<dyn VlcStream>) -> VlcResult<()> {
        if mode.is_write_only() || !mode.is_read_only() {
            return Err(VlcError::Unsupported(
                "VLCIODevice only supports read-only open modes".into(),
            ));
        }
        if self.stream.is_some() {
            self.close();
        }
        self.stream = Some(stream);
        self.open_mode = mode;
        Ok(())
    }

    /// Always returns `true` (`VLCIODevice::isSequential`): Qt's excessive seeking
    /// degrades remote access performance (e.g., HTTP).
    pub fn is_sequential(&self) -> bool {
        true
    }

    /// Closes the stream if open (`VLCIODevice::close`).
    pub fn close(&mut self) {
        self.stream = None;
        self.open_mode = OpenMode::NOT_OPEN;
    }

    /// Current stream position in bytes (`VLCIODevice::pos`), or `-1` if closed.
    pub fn pos(&self) -> i64 {
        match self.stream.as_deref() {
            Some(s) => i64::try_from(s.tell()).unwrap_or(-1),
            None => -1,
        }
    }

    /// Stream size in bytes (`VLCIODevice::size`), or `-1` if unknown or closed.
    pub fn size(&self) -> i64 {
        let Some(s) = self.stream.as_deref() else {
            return -1;
        };
        match s.size() {
            Some(sz) => i64::try_from(sz).unwrap_or(-1),
            None => -1,
        }
    }

    /// Seeks to `pos` (`VLCIODevice::seek`). Negative positions fail.
    pub fn seek(&mut self, pos: i64) -> bool {
        if pos < 0 {
            return false;
        }
        let Some(s) = self.stream.as_deref_mut() else {
            return false;
        };
        s.seek(pos as u64).is_ok()
    }

    /// Returns `true` if at EOF (`VLCIODevice::atEnd`), or `true` if closed.
    pub fn at_end(&self) -> bool {
        match self.stream.as_deref() {
            Some(s) => s.eof(),
            None => true,
        }
    }

    /// Resets stream position to `0` (`VLCIODevice::reset`).
    pub fn reset(&mut self) -> bool {
        self.seek(0)
    }

    /// Reads up to `data.len()` bytes (`VLCIODevice::readData`). Returns `-1` on error/closed.
    pub fn read_data(&mut self, data: &mut [u8]) -> isize {
        let Some(s) = self.stream.as_deref_mut() else {
            return -1;
        };
        match s.read(data) {
            Ok(n) => n as isize,
            Err(_) => -1,
        }
    }

    /// Writing is unsupported on `VLCIODevice`; always returns `-1` (`VLCIODevice::writeData`).
    pub fn write_data(&mut self, _data: &[u8]) -> isize {
        -1
    }

    /// Returns the active `OpenMode`.
    pub const fn open_mode(&self) -> OpenMode {
        self.open_mode
    }
}

impl Drop for VlcIoDevice {
    fn drop(&mut self) {
        self.close();
    }
}

impl Read for VlcIoDevice {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let Some(s) = self.stream.as_deref_mut() else {
            return Err(io::Error::new(
                io::ErrorKind::NotConnected,
                "VLCIODevice is not open",
            ));
        };
        s.read(buf).map_err(|e| {
            io::Error::new(io::ErrorKind::Other, e.to_string())
        })
    }
}

/// Completion state of a `VlcImageResponse`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ImageResponseState {
    Pending,
    Finished,
    Cancelled,
}

/// Image response handle mirroring `QQuickImageResponse`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcImageResponse {
    url: String,
    requested_size: ImageSize,
    result: ImageData,
    error_str: String,
    state: ImageResponseState,
}

impl VlcImageResponse {
    /// Creates a new pending response.
    pub fn pending(url: impl Into<String>, requested_size: ImageSize) -> Self {
        Self {
            url: url.into(),
            requested_size,
            result: ImageData::null(),
            error_str: String::new(),
            state: ImageResponseState::Pending,
        }
    }

    /// Creates a completed response with `result` and optional `error_str`.
    pub fn finished(
        url: impl Into<String>,
        requested_size: ImageSize,
        result: ImageData,
        error_str: impl Into<String>,
    ) -> Self {
        Self {
            url: url.into(),
            requested_size,
            result,
            error_str: error_str.into(),
            state: ImageResponseState::Finished,
        }
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub const fn requested_size(&self) -> ImageSize {
        self.requested_size
    }

    pub const fn state(&self) -> &ImageResponseState {
        &self.state
    }

    pub fn is_finished(&self) -> bool {
        self.state != ImageResponseState::Pending
    }

    /// Returns the decoded image if available (`textureFactory` analogue).
    pub fn image(&self) -> Option<&ImageData> {
        if self.result.is_null() {
            None
        } else {
            Some(&self.result)
        }
    }

    /// Consumes and returns the decoded image if non-null.
    pub fn into_image(self) -> Option<ImageData> {
        if self.result.is_null() {
            None
        } else {
            Some(self.result)
        }
    }

    /// Mirrors `VLCAccessImageResponse::errorString()`.
    pub fn error_string(&self) -> &str {
        if self.result.is_null() && self.error_str.is_empty() {
            "Unspecified error."
        } else {
            &self.error_str
        }
    }

    /// Cancels the pending response (`VLCAccessImageResponse::cancel()`).
    pub fn cancel(&mut self) {
        self.result = ImageData::null();
        self.state = ImageResponseState::Cancelled;
    }

    /// Marks the response complete with the decoded `image` or error message.
    pub fn complete(&mut self, image: ImageData, error: impl Into<String>) {
        if self.state == ImageResponseState::Cancelled {
            return;
        }
        self.result = image;
        self.error_str = error.into();
        self.state = ImageResponseState::Finished;
    }
}

/// Decoder callback turning raw stream bytes (or an open `VlcIoDevice`) into `ImageData`.
pub type ImageDecodeFn<'a> =
    dyn Fn(&mut VlcIoDevice, ImageSize) -> VlcResult<ImageData> + Send + Sync + 'a;

/// Image provider for `image://vlcaccess/?uri=...` requests (`VLCAccessImageProvider`).
#[derive(Clone, Default)]
pub struct VlcAccessImageProvider {
    post_process_cb: Option<ImagePostProcessCb>,
}

impl VlcAccessImageProvider {
    /// Provider identifier (`VLCAccessImageProvider::providerId`).
    pub const PROVIDER_ID: &'static str = PROVIDER_ID;

    /// Creates a new provider with an optional post-processing callback.
    pub fn new(post_process_cb: Option<ImagePostProcessCb>) -> Self {
        Self { post_process_cb }
    }

    /// Wraps a raw URI/path into an `image://vlcaccess/?uri=...` URI (`wrapUri`).
    pub fn wrap_uri(path: &str) -> String {
        let encoded = percent_encode_query_value(path);
        format!("image://{}/?{}={}", Self::PROVIDER_ID, PATH_KEY, encoded)
    }

    /// Extracts and decodes the `uri` query item from a `requestImageResponse` `id`.
    pub fn unwrap_uri(id: &str) -> VlcResult<String> {
        let query = match id.split_once('?') {
            Some((_, q)) => q,
            None => id,
        };
        let query = query.split('#').next().unwrap_or(query);
        for pair in query.split('&') {
            if pair.is_empty() {
                continue;
            }
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            if k == PATH_KEY {
                return percent_decode(v);
            }
        }
        Err(VlcError::NotFound(format!(
            "missing '{PATH_KEY}' query item in '{id}'"
        )))
    }

    /// Initiates an image response for a wrapped `id` (`requestImageResponse`).
    ///
    /// Returns `None` if `id` lacks the `uri` query item, matching upstream behavior.
    pub fn request_image_response(
        &self,
        id: &str,
        requested_size: ImageSize,
    ) -> Option<VlcImageResponse> {
        let vlc_url = Self::unwrap_uri(id).ok()?;
        Some(Self::request_image_response_unwrapped(
            &vlc_url,
            requested_size,
            self.post_process_cb.clone(),
        ))
    }

    /// Synchronously resolves an image response using `opener` and `decoder`, applying
    /// `post_process_cb` if the decoded image is non-null.
    pub fn resolve_image_response(
        &self,
        id: &str,
        requested_size: ImageSize,
        opener: &VlcStreamOpener<'_>,
        decoder: &ImageDecodeFn<'_>,
    ) -> Option<VlcImageResponse> {
        let vlc_url = Self::unwrap_uri(id).ok()?;
        Some(Self::resolve_image_response_unwrapped(
            &vlc_url,
            requested_size,
            self.post_process_cb.clone(),
            opener,
            decoder,
        ))
    }

    /// Creates a pending unwrapped response (`requestImageResponseUnWrapped`).
    pub fn request_image_response_unwrapped(
        url: &str,
        requested_size: ImageSize,
        _cb: Option<ImagePostProcessCb>,
    ) -> VlcImageResponse {
        let normalized = normalize_unwrapped_url(url);
        VlcImageResponse::pending(normalized, requested_size)
    }

    /// Resolves an unwrapped URL through `VlcIoDevice`, `decoder`, and optional `cb`.
    pub fn resolve_image_response_unwrapped(
        url: &str,
        requested_size: ImageSize,
        cb: Option<ImagePostProcessCb>,
        opener: &VlcStreamOpener<'_>,
        decoder: &ImageDecodeFn<'_>,
    ) -> VlcImageResponse {
        let normalized = normalize_unwrapped_url(url);
        let mut device = VlcIoDevice::new(normalized.clone());
        if !device.open(OpenMode::READ_ONLY, opener) {
            return VlcImageResponse::finished(
                normalized,
                requested_size,
                ImageData::null(),
                "Failed to open VLC access stream.",
            );
        }
        match decoder(&mut device, requested_size) {
            Ok(mut img) => {
                if img.is_null() {
                    return VlcImageResponse::finished(
                        normalized,
                        requested_size,
                        ImageData::null(),
                        "Decoded image is null.",
                    );
                }
                if let Some(post) = cb {
                    img = post(&mut img, requested_size);
                }
                VlcImageResponse::finished(normalized, requested_size, img, "")
            }
            Err(err) => VlcImageResponse::finished(
                normalized,
                requested_size,
                ImageData::null(),
                err.to_string(),
            ),
        }
    }
}

/// QML singleton helper (`VLCAccessImage`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VlcAccessImage;

impl VlcAccessImage {
    pub const fn new() -> Self {
        Self
    }

    /// Adapts `path` to open via `VLCAccessImageProvider` (`VLCAccessImage::uri`).
    ///
    /// When `exclude_local_file_or_unknown_scheme` is `true`, paths with no scheme,
    /// `qrc`, or `file` scheme are returned unchanged; all other URIs are wrapped via
    /// [`VlcAccessImageProvider::wrap_uri`].
    pub fn uri(&self, path: &str, exclude_local_file_or_unknown_scheme: bool) -> String {
        if exclude_local_file_or_unknown_scheme {
            match extract_scheme(path) {
                None => return path.to_string(),
                Some(scheme)
                    if scheme.eq_ignore_ascii_case("qrc")
                        || scheme.eq_ignore_ascii_case("file") =>
                {
                    return path.to_string();
                }
                Some(_) => {}
            }
        }
        VlcAccessImageProvider::wrap_uri(path)
    }

    /// Convenience overload matching the C++ default argument (`excludeLocalFileOrUnknownScheme = true`).
    pub fn uri_default(&self, path: &str) -> String {
        self.uri(path, true)
    }
}

/// Normalizes scheme-less URLs to `file://...` like `VLCAccessImageResponse`.
fn normalize_unwrapped_url(url: &str) -> String {
    if extract_scheme(url).is_none() && !url.is_empty() {
        if url.starts_with('/') {
            format!("file://{url}")
        } else {
            format!("file:///{url}")
        }
    } else {
        url.to_string()
    }
}

/// Extracts an RFC 3986 URI scheme if present before `/`, `?`, or `#`.
fn extract_scheme(uri: &str) -> Option<&str> {
    let prefix_end = uri.find(['/', '?', '#']).unwrap_or(uri.len());
    let head = &uri[..prefix_end];
    let colon = head.find(':')?;
    let scheme = &head[..colon];
    let mut chars = scheme.chars();
    let first = chars.next()?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    if chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) {
        Some(scheme)
    } else {
        None
    }
}

/// Percent-encodes a query item value per RFC 3986 unreserved set (`QUrl::FullyEncoded`).
fn percent_encode_query_value(input: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
    out
}

/// Percent-decodes `%XX` sequences into a UTF-8 `String` (`QUrl::FullyDecoded`).
fn percent_decode(input: &str) -> VlcResult<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(VlcError::InvalidArg(
                    "truncated percent-escape in URI".into(),
                ));
            }
            let hi = hex_val(bytes[i + 1])?;
            let lo = hex_val(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 in URI: {e}")))
}

fn hex_val(b: u8) -> VlcResult<u8> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(VlcError::InvalidArg(format!(
            "invalid hex digit '{}' in percent-escape",
            b as char
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_and_unwrap_uri_roundtrip() {
        let original = "http://example.com/art work/cover+1.png?size=large&fmt=webp";
        let wrapped = VlcAccessImageProvider::wrap_uri(original);
        assert!(wrapped.starts_with("image://vlcaccess/?uri="));
        let decoded = VlcAccessImageProvider::unwrap_uri(&wrapped).expect("unwrap succeeds");
        assert_eq!(decoded, original);

        // Missing uri query item returns None from request_image_response.
        let provider = VlcAccessImageProvider::new(None);
        assert!(
            provider
                .request_image_response("image://vlcaccess/?other=1", ImageSize::new(64, 64))
                .is_none()
        );
    }

    #[test]
    fn vlc_access_image_uri_filtering() {
        let helper = VlcAccessImage::new();
        assert_eq!(helper.uri_default("relative/cover.png"), "relative/cover.png");
        assert_eq!(
            helper.uri_default("file:///path/to/asset.svg"),
            "file:///path/to/asset.svg"
        );
        assert_eq!(helper.uri_default("qrc:/qt/icons/play.svg"), "qrc:/qt/icons/play.svg");

        let remote = "https://cdn.example.org/album.jpg";
        assert_eq!(
            helper.uri_default(remote),
            VlcAccessImageProvider::wrap_uri(remote)
        );
        // When exclusion is disabled, even file:// URIs get wrapped.
        assert_eq!(
            helper.uri("file:///a.png", false),
            VlcAccessImageProvider::wrap_uri("file:///a.png")
        );
    }

    #[test]
    fn vlc_io_device_read_seek_reset_and_reject_write() {
        let payload = b"VLC_IMAGE_BYTES".to_vec();
        let mut dev = VlcIoDevice::new("http://example.com/img.png");

        // Write mode must be rejected.
        assert!(!dev.open(OpenMode::WRITE_ONLY, &|_| {
            Ok(Box::new(MemoryVlcStream::new(payload.clone())))
        }));
        assert!(!dev.is_open());
        assert_eq!(dev.write_data(b"abc"), -1);

        // Read-only open succeeds.
        assert!(dev.open(OpenMode::READ_ONLY, &|_| {
            Ok(Box::new(MemoryVlcStream::new(payload.clone())))
        }));
        assert!(dev.is_sequential());
        assert_eq!(dev.size(), payload.len() as i64);
        assert_eq!(dev.pos(), 0);
        assert!(!dev.at_end());

        let mut buf = [0u8; 4];
        assert_eq!(dev.read_data(&mut buf), 4);
        assert_eq!(&buf, b"VLC_");
        assert_eq!(dev.pos(), 4);

        assert!(!dev.seek(-1));
        assert!(dev.seek(10));
        assert_eq!(dev.pos(), 10);
        let mut tail = [0u8; 8];
        assert_eq!(dev.read_data(&mut tail), 5);
        assert_eq!(&tail[..5], b"BYTES");
        assert!(dev.at_end());

        assert!(dev.reset());
        assert_eq!(dev.pos(), 0);

        dev.close();
        assert!(!dev.is_open());
        assert_eq!(dev.size(), -1);
    }

    #[test]
    fn provider_resolves_and_post_processes_image() {
        let post: ImagePostProcessCb = Arc::new(|img, _req| {
            let mut out = img.clone();
            if let Some(first) = out.rgba8.first_mut() {
                *first = 255;
            }
            out
        });
        let provider = VlcAccessImageProvider::new(Some(post));
        let wrapped = VlcAccessImageProvider::wrap_uri("smb://server/share/cover.rgba");

        let opener = |_mrl: &str| -> VlcResult<Box<dyn VlcStream>> {
            Ok(Box::new(MemoryVlcStream::new(vec![10, 20, 30, 255])))
        };
        let decoder = |dev: &mut VlcIoDevice, _sz: ImageSize| -> VlcResult<ImageData> {
            let mut raw = Vec::new();
            dev.read_to_end(&mut raw)
                .map_err(|e| VlcError::Io(e.to_string()))?;
            ImageData::new(1, 1, raw)
        };

        let resp = provider
            .resolve_image_response(&wrapped, ImageSize::new(32, 32), &opener, &decoder)
            .expect("query item exists");
        assert!(resp.is_finished());
        let img = resp.image().expect("decoded image present");
        assert_eq!(img.rgba8, vec![255, 20, 30, 255]);
    }

    #[test]
    fn image_size_scaling_and_response_cancellation() {
        let src = ImageSize::new(200, 100);
        let scaled = src.scaled_expanding(ImageSize::new(50, 50));
        assert_eq!(scaled, ImageSize::new(100, 50));

        let mut pending = VlcImageResponse::pending("file:///cover.png", ImageSize::new(64, 64));
        assert!(!pending.is_finished());
        assert_eq!(pending.error_string(), "Unspecified error.");

        pending.cancel();
        assert!(pending.is_finished());
        assert_eq!(pending.state(), &ImageResponseState::Cancelled);
        assert!(pending.image().is_none());
    }
}
