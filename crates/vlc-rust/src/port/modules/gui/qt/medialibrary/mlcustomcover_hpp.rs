//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/qt/medialibrary/mlcustomcover.hpp`
//!
//! Upstream provenance:
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - Author: Prince Gupta <guptaprince8832@gmail.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Sentinel ID representing an invalid medialibrary item (`INVALID_MLITEMID_ID`).
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Medialibrary parent container type (`enum vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(i32)]
pub enum MlParentType {
    #[default]
    Unknown = 0,
    Album = 1,
    Artist = 2,
    Show = 3,
    Genre = 4,
    Group = 5,
    Folder = 6,
    Playlist = 7,
}

impl MlParentType {
    /// Converts a raw integer discriminant into [`MlParentType`].
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Unknown),
            1 => Some(Self::Album),
            2 => Some(Self::Artist),
            3 => Some(Self::Show),
            4 => Some(Self::Genre),
            5 => Some(Self::Group),
            6 => Some(Self::Folder),
            7 => Some(Self::Playlist),
            _ => None,
        }
    }

    /// Returns the integer discriminant matching `vlc_ml_parent_type`.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Identifier of a medialibrary item and its parent container (`MLItemId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MlItemId {
    pub id: i64,
    pub parent_type: MlParentType,
}

impl MlItemId {
    /// Constructs a new [`MlItemId`].
    pub const fn new(id: i64, parent_type: MlParentType) -> Self {
        Self { id, parent_type }
    }

    /// Returns `true` when `id` is non-zero (`id != INVALID_MLITEMID_ID`).
    pub const fn is_valid(self) -> bool {
        self.id != INVALID_MLITEMID_ID
    }

    /// Returns `true` when `parent_type` is not [`MlParentType::Unknown`].
    pub const fn has_parent(self) -> bool {
        !matches!(self.parent_type, MlParentType::Unknown)
    }
}

impl fmt::Display for MlItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self.parent_type {
            MlParentType::Album => "VLC_ML_PARENT_ALBUM",
            MlParentType::Artist => "VLC_ML_PARENT_ARTIST",
            MlParentType::Show => "VLC_ML_PARENT_SHOW",
            MlParentType::Genre => "VLC_ML_PARENT_GENRE",
            MlParentType::Group => "VLC_ML_PARENT_GROUP",
            MlParentType::Folder => "VLC_ML_PARENT_FOLDER",
            MlParentType::Playlist => "VLC_ML_PARENT_PLAYLIST",
            MlParentType::Unknown => "UNKNOWN",
        };
        write!(f, "{label} - {}", self.id)
    }
}

/// Pixel dimensions for generated custom cover artwork (mirroring `QSize`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CoverSize {
    pub width: i32,
    pub height: i32,
}

impl CoverSize {
    /// Creates a new [`CoverSize`].
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }

    /// Mirrors `QSize::isValid()`: both dimensions are non-negative.
    pub const fn is_valid(self) -> bool {
        self.width >= 0 && self.height >= 0
    }

    /// Mirrors `QSize::isEmpty()`: either dimension is less than 1.
    pub const fn is_empty(self) -> bool {
        self.width < 1 || self.height < 1
    }
}

/// Query keys used by `MLCustomCover` image URLs.
pub mod query_keys {
    pub const ID: &str = "id";
    pub const TYPE: &str = "type";
    pub const WIDTH: &str = "width";
    pub const HEIGHT: &str = "height";
    pub const COUNT_X: &str = "countX";
    pub const COUNT_Y: &str = "countY";
    pub const BLUR: &str = "blur";
    pub const SPLIT: &str = "split";
    pub const DEFAULT_COVER: &str = "default_cover";
}

/// Decoded cover generation parameters (`CoverData`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CoverQueryData {
    pub id: MlItemId,
    pub size: CoverSize,
    pub count_x: i32,
    pub count_y: i32,
    pub blur: i32,
    pub split_duplicate: bool,
    pub default_cover: String,
}

impl CoverQueryData {
    /// Creates a [`CoverQueryData`] with VLC's default grid/blur/split parameters.
    pub fn with_defaults(parent_id: MlItemId, size: CoverSize, default_cover: impl Into<String>) -> Self {
        Self {
            id: parent_id,
            size,
            count_x: MLCustomCover::DEFAULT_COUNT_X,
            count_y: MLCustomCover::DEFAULT_COUNT_Y,
            blur: MLCustomCover::DEFAULT_BLUR,
            split_duplicate: MLCustomCover::DEFAULT_SPLIT_DUPLICATE,
            default_cover: default_cover.into(),
        }
    }

    /// Encodes the query payload as `key=value&...`.
    pub fn to_query_string(&self) -> String {
        let split_val = if self.split_duplicate { 1 } else { 0 };
        format!(
            "{}={}&{}={}&{}={}&{}={}&{}={}&{}={}&{}={}&{}={}&{}={}",
            query_keys::ID,
            self.id.id,
            query_keys::TYPE,
            self.id.parent_type.as_i32(),
            query_keys::WIDTH,
            self.size.width,
            query_keys::HEIGHT,
            self.size.height,
            query_keys::COUNT_X,
            self.count_x,
            query_keys::COUNT_Y,
            self.count_y,
            query_keys::BLUR,
            self.blur,
            query_keys::SPLIT,
            split_val,
            query_keys::DEFAULT_COVER,
            percent_encode(&self.default_cover),
        )
    }

    /// Parses a query string (with or without leading `?` or `image://mlcustomcover?`).
    pub fn from_query_string(raw: &str) -> VlcResult<Self> {
        let query = strip_url_prefix(raw);
        let mut pairs: Vec<(&str, &str)> = Vec::new();
        for segment in query.split('&') {
            if segment.is_empty() {
                continue;
            }
            let (k, v) = segment.split_once('=').ok_or_else(|| {
                VlcError::InvalidArg(format!("malformed query segment '{segment}'"))
            })?;
            pairs.push((k, v));
        }

        let get_value = |key: &str| -> VlcResult<String> {
            let raw_val = pairs
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| *v)
                .ok_or_else(|| VlcError::InvalidArg(format!("key '{key}' doesn't exist")))?;
            percent_decode(raw_val)
        };

        let parse_i32 = |key: &str| -> VlcResult<i32> {
            let val = get_value(key)?;
            val.parse::<i32>()
                .map_err(|_| VlcError::InvalidArg(format!("invalid value for key '{key}'")))
        };

        let parse_i64 = |key: &str| -> VlcResult<i64> {
            let val = get_value(key)?;
            val.parse::<i64>()
                .map_err(|_| VlcError::InvalidArg(format!("invalid value for key '{key}'")))
        };

        let item_id = parse_i64(query_keys::ID)?;
        let raw_type = parse_i32(query_keys::TYPE)?;
        let parent_type = MlParentType::from_i32(raw_type).ok_or_else(|| {
            VlcError::InvalidArg(format!("invalid value for key '{}'", query_keys::TYPE))
        })?;
        let width = parse_i32(query_keys::WIDTH)?;
        let height = parse_i32(query_keys::HEIGHT)?;
        let count_x = parse_i32(query_keys::COUNT_X)?;
        let count_y = parse_i32(query_keys::COUNT_Y)?;
        let blur = parse_i32(query_keys::BLUR)?;
        let split_int = parse_i32(query_keys::SPLIT)?;
        let default_cover = get_value(query_keys::DEFAULT_COVER)?;

        Ok(Self {
            id: MlItemId::new(item_id, parent_type),
            size: CoverSize::new(width, height),
            count_x,
            count_y,
            blur,
            split_duplicate: split_int != 0,
            default_cover,
        })
    }
}

/// Abstract medialibrary handle mirroring the forward-declared `MediaLib *` in `mlcustomcover.hpp`.
pub trait MediaLibraryBackend: Send + Sync {
    /// Returns whether the underlying medialibrary instance is active/ready.
    fn is_available(&self) -> bool;

    /// Lists thumbnail MRIs for a parent item up to `limit` entries.
    fn child_thumbnails(&self, parent_id: MlItemId, limit: usize) -> VlcResult<Vec<String>>;
}

/// Execution state of a [`CustomCoverImageResponse`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum CoverResponseStatus {
    Pending,
    Ready,
    Cancelled,
    Error(String),
}

/// Generated raw RGBA cover image buffer.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CoverImageBuffer {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Async image response handle returned by [`MLCustomCover::request_image_response`],
/// mirroring `QQuickImageResponse *` in `mlcustomcover.hpp`.
#[derive(Debug, Clone)]
pub struct CustomCoverImageResponse {
    data: CoverQueryData,
    status: CoverResponseStatus,
    image: Option<CoverImageBuffer>,
    thumbnails: Vec<String>,
    has_backend: bool,
}

impl CustomCoverImageResponse {
    /// Creates a new pending response for the parsed [`CoverQueryData`].
    pub fn new(data: CoverQueryData, has_backend: bool) -> Self {
        Self {
            data,
            status: CoverResponseStatus::Pending,
            image: None,
            thumbnails: Vec::new(),
            has_backend,
        }
    }

    /// Returns the parsed cover request parameters.
    pub fn data(&self) -> &CoverQueryData {
        &self.data
    }

    /// Returns the current response lifecycle state.
    pub fn status(&self) -> &CoverResponseStatus {
        &self.status
    }

    /// Returns `true` when a medialibrary backend was attached.
    pub fn has_backend(&self) -> bool {
        self.has_backend
    }

    /// Returns the collected thumbnail MRIs associated with this request.
    pub fn thumbnails(&self) -> &[String] {
        &self.thumbnails
    }

    /// Returns the resolved image buffer if ready.
    pub fn image(&self) -> Option<&CoverImageBuffer> {
        self.image.as_ref()
    }

    /// Mirrors `QQuickImageResponse::errorString()`:
    /// returns `"Unspecified error."` when no image is present without a specific error,
    /// or `""` when an image has been produced.
    pub fn error_string(&self) -> &str {
        match &self.status {
            CoverResponseStatus::Error(msg) => msg.as_str(),
            CoverResponseStatus::Ready if self.image.is_some() => "",
            _ => "Unspecified error.",
        }
    }

    /// Marks the response complete with the generated image and source thumbnails.
    pub fn complete(&mut self, image: CoverImageBuffer, thumbnails: Vec<String>) {
        if self.status == CoverResponseStatus::Cancelled {
            return;
        }
        self.thumbnails = thumbnails;
        self.image = Some(image);
        self.status = CoverResponseStatus::Ready;
    }

    /// Marks the response failed with an error message.
    pub fn fail(&mut self, message: impl Into<String>) {
        if self.status == CoverResponseStatus::Cancelled {
            return;
        }
        self.image = None;
        self.status = CoverResponseStatus::Error(message.into());
    }

    /// Cancels any pending cover generation (`QQuickImageResponse::cancel()`).
    pub fn cancel(&mut self) {
        self.image = None;
        self.status = CoverResponseStatus::Cancelled;
    }

    /// Returns `true` once the response has reached a terminal state.
    pub fn is_finished(&self) -> bool {
        !matches!(self.status, CoverResponseStatus::Pending)
    }
}

/// Pure-Rust representation of `MLCustomCover` (`modules/gui/qt/medialibrary/mlcustomcover.hpp`).
///
/// Generates `image://mlcustomcover?...` URLs and parses/dispatches cover image requests
/// against a medialibrary backend.
#[derive(Clone, Default)]
pub struct MLCustomCover {
    m_ml: Option<Arc<dyn MediaLibraryBackend>>,
}

impl fmt::Debug for MLCustomCover {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MLCustomCover")
            .field("has_ml", &self.m_ml.is_some())
            .finish()
    }
}

impl MLCustomCover {
    /// Image provider host identifier (`MLCustomCover::providerId`).
    pub const PROVIDER_ID: &'static str = "mlcustomcover";

    /// Default horizontal tile count (`countX = 2`).
    pub const DEFAULT_COUNT_X: i32 = 2;

    /// Default vertical tile count (`countY = 2`).
    pub const DEFAULT_COUNT_Y: i32 = 2;

    /// Default Gaussian blur radius (`blur = 0`).
    pub const DEFAULT_BLUR: i32 = 0;

    /// Default split-duplicate flag (`split_duplicate = false`).
    pub const DEFAULT_SPLIT_DUPLICATE: bool = false;

    /// Constructs an `MLCustomCover` bound to a medialibrary backend (`MLCustomCover(MediaLib *ml)`).
    pub fn new(ml: Option<Arc<dyn MediaLibraryBackend>>) -> Self {
        Self { m_ml: ml }
    }

    /// Returns the bound medialibrary backend, if any.
    pub fn media_lib(&self) -> Option<&Arc<dyn MediaLibraryBackend>> {
        self.m_ml.as_ref()
    }

    /// Builds an `image://mlcustomcover?...` URL for the given medialibrary parent item and options,
    /// matching `MLCustomCover::url(...)`.
    pub fn url(
        parent_id: &MlItemId,
        size: CoverSize,
        default_cover: &str,
        count_x: i32,
        count_y: i32,
        blur: i32,
        split_duplicate: bool,
    ) -> String {
        let data = CoverQueryData {
            id: *parent_id,
            size,
            count_x,
            count_y,
            blur,
            split_duplicate,
            default_cover: default_cover.to_string(),
        };
        format!("image://{}?{}", Self::PROVIDER_ID, data.to_query_string())
    }

    /// Builds an `image://mlcustomcover?...` URL using the C++ header's default arguments
    /// (`countX = 2`, `countY = 2`, `blur = 0`, `split_duplicate = false`).
    pub fn url_with_defaults(
        parent_id: &MlItemId,
        size: CoverSize,
        default_cover: &str,
    ) -> String {
        Self::url(
            parent_id,
            size,
            default_cover,
            Self::DEFAULT_COUNT_X,
            Self::DEFAULT_COUNT_Y,
            Self::DEFAULT_BLUR,
            Self::DEFAULT_SPLIT_DUPLICATE,
        )
    }

    /// Parses a provider request `id` and applies `requested_size` when valid.
    pub fn parse_request(
        id: &str,
        requested_size: Option<CoverSize>,
    ) -> VlcResult<CoverQueryData> {
        let mut data = CoverQueryData::from_query_string(id)?;
        if let Some(req_size) = requested_size {
            if req_size.is_valid() {
                data.size = req_size;
            }
        }
        Ok(data)
    }

    /// Creates an async cover response for `id` (`MLCustomCover::requestImageResponse`).
    ///
    /// Returns [`VlcError::InvalidArg`] if the query string cannot be parsed (corresponding to
    /// returning `nullptr` in upstream C++).
    pub fn request_image_response(
        &self,
        id: &str,
        requested_size: Option<CoverSize>,
    ) -> VlcResult<CustomCoverImageResponse> {
        let data = Self::parse_request(id, requested_size)?;
        let mut response = CustomCoverImageResponse::new(data.clone(), self.m_ml.is_some());

        if let Some(ml) = &self.m_ml {
            if ml.is_available() {
                let count =
                    (data.count_x.max(0) as usize).saturating_mul(data.count_y.max(0) as usize);
                match ml.child_thumbnails(data.id, count) {
                    Ok(thumbs) => {
                        response.thumbnails = thumbs;
                    }
                    Err(err) => {
                        response.fail(err.to_string());
                    }
                }
            }
        }

        Ok(response)
    }
}

fn strip_url_prefix(raw: &str) -> &str {
    let prefix = format!("image://{}?", MLCustomCover::PROVIDER_ID);
    if let Some(rest) = raw.strip_prefix(&prefix) {
        return rest;
    }
    raw.strip_prefix('?').unwrap_or(raw)
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.as_bytes() {
        let is_unreserved = matches!(
            *byte,
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~'
        );
        if is_unreserved {
            out.push(*byte as char);
        } else {
            out.push('%');
            out.push(hex_upper(byte >> 4));
            out.push(hex_upper(byte & 0x0F));
        }
    }
    out
}

fn percent_decode(input: &str) -> VlcResult<String> {
    let bytes = input.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(VlcError::InvalidArg(
                    "incomplete percent-encoded sequence".to_string(),
                ));
            }
            let hi = from_hex(bytes[i + 1]).ok_or_else(|| {
                VlcError::InvalidArg("invalid hex digit in percent-encoded sequence".to_string())
            })?;
            let lo = from_hex(bytes[i + 2]).ok_or_else(|| {
                VlcError::InvalidArg("invalid hex digit in percent-encoded sequence".to_string())
            })?;
            decoded.push((hi << 4) | lo);
            i += 3;
        } else {
            decoded.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(decoded)
        .map_err(|_| VlcError::InvalidArg("invalid UTF-8 in percent-encoded value".to_string()))
}

const fn hex_upper(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        10..=15 => (b'A' + (nibble - 10)) as char,
        _ => '0',
    }
}

const fn from_hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct StubMediaLib {
        thumbnails: Vec<String>,
    }

    impl MediaLibraryBackend for StubMediaLib {
        fn is_available(&self) -> bool {
            true
        }

        fn child_thumbnails(&self, _parent_id: MlItemId, limit: usize) -> VlcResult<Vec<String>> {
            Ok(self.thumbnails.iter().take(limit).cloned().collect())
        }
    }

    #[test]
    fn url_round_trip_preserves_fields_and_percent_encoding() {
        let item_id = MlItemId::new(42, MlParentType::Album);
        let size = CoverSize::new(256, 256);
        let default_cover = "qrc:///noart_album.svg?mode=dark&scale=2";

        let generated_url = MLCustomCover::url(&item_id, size, default_cover, 3, 2, 12, true);
        assert!(generated_url.starts_with("image://mlcustomcover?"));

        let parsed = MLCustomCover::parse_request(&generated_url, None).expect("valid cover url");
        assert_eq!(parsed.id, item_id);
        assert_eq!(parsed.size, size);
        assert_eq!(parsed.count_x, 3);
        assert_eq!(parsed.count_y, 2);
        assert_eq!(parsed.blur, 12);
        assert!(parsed.split_duplicate);
        assert_eq!(parsed.default_cover, default_cover);
    }

    #[test]
    fn url_with_defaults_uses_header_defaults() {
        let item_id = MlItemId::new(7, MlParentType::Playlist);
        let url = MLCustomCover::url_with_defaults(&item_id, CoverSize::new(128, 128), "default.png");
        let parsed = CoverQueryData::from_query_string(&url).expect("valid default url");

        assert_eq!(parsed.count_x, MLCustomCover::DEFAULT_COUNT_X);
        assert_eq!(parsed.count_y, MLCustomCover::DEFAULT_COUNT_Y);
        assert_eq!(parsed.blur, MLCustomCover::DEFAULT_BLUR);
        assert_eq!(
            parsed.split_duplicate,
            MLCustomCover::DEFAULT_SPLIT_DUPLICATE
        );
    }

    #[test]
    fn request_image_response_overrides_valid_size_and_tracks_lifecycle() {
        let ml = Arc::new(StubMediaLib {
            thumbnails: vec![
                "file:///thumb1.jpg".to_string(),
                "file:///thumb2.jpg".to_string(),
                "file:///thumb3.jpg".to_string(),
            ],
        });
        let provider = MLCustomCover::new(Some(ml));
        let item_id = MlItemId::new(99, MlParentType::Artist);
        let url = MLCustomCover::url_with_defaults(&item_id, CoverSize::new(64, 64), "fallback.svg");

        let mut response = provider
            .request_image_response(&url, Some(CoverSize::new(512, 512)))
            .expect("response created");
        assert!(response.has_backend());
        assert_eq!(response.data().size, CoverSize::new(512, 512));
        assert_eq!(response.thumbnails().len(), 3);
        assert_eq!(response.error_string(), "Unspecified error.");

        response.complete(
            CoverImageBuffer {
                width: 512,
                height: 512,
                rgba: vec![255, 0, 0, 255],
            },
            response.thumbnails().to_vec(),
        );
        assert!(response.is_finished());
        assert_eq!(response.error_string(), "");

        response.cancel();
        assert_eq!(*response.status(), CoverResponseStatus::Cancelled);
        assert!(response.image().is_none());
    }

    #[test]
    fn malformed_query_returns_invalid_arg() {
        let provider = MLCustomCover::default();
        let err = provider
            .request_image_response("id=not_an_int&type=1", None)
            .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let missing_err = CoverQueryData::from_query_string("id=1&type=99").unwrap_err();
        assert!(matches!(missing_err, VlcError::InvalidArg(_)));
    }
}
