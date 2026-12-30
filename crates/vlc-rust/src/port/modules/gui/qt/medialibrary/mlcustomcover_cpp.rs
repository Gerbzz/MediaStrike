//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlcustomcover.cpp`
//! (with companion declarations from `mlcustomcover.hpp` and medialibrary enums
//! from `include/vlc_media_library.h`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2022 VLC authors and VideoLAN (Prince Gupta)
//! - Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!   and GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) for
//!   `include/vlc_media_library.h` types.

#![allow(dead_code)]

use std::collections::{BTreeSet, HashMap};
use std::fmt;

use crate::prelude::*;

/// QQuickAsyncImageProvider identifier (`MLCustomCover::providerId`).
pub const PROVIDER_ID: &str = "mlcustomcover";

/// URL query parameter keys used to serialize/deserialize `CoverData`.
pub const ID_KEY: &str = "id";
pub const TYPE_KEY: &str = "type";
pub const WIDTH_KEY: &str = "width";
pub const HEIGHT_KEY: &str = "height";
pub const COUNTX_KEY: &str = "countX";
pub const COUNTY_KEY: &str = "countY";
pub const BLUR_KEY: &str = "blur";
pub const SPLIT_KEY: &str = "split";
pub const DEFAULT_COVER_KEY: &str = "default_cover";

/// Default grid/blur/split options from `MLCustomCover::url` in `mlcustomcover.hpp`.
pub const DEFAULT_COUNT_X: i32 = 2;
pub const DEFAULT_COUNT_Y: i32 = 2;
pub const DEFAULT_BLUR: i32 = 0;
pub const DEFAULT_SPLIT_DUPLICATE: bool = false;

/// Sentinel invalid media library item ID (`INVALID_MLITEMID_ID`).
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Parent entity kind (`enum vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(i32)]
pub enum VlcMlParentType {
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

impl VlcMlParentType {
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

impl TryFrom<i32> for VlcMlParentType {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Unknown),
            1 => Ok(Self::Album),
            2 => Ok(Self::Artist),
            3 => Ok(Self::Show),
            4 => Ok(Self::Genre),
            5 => Ok(Self::Group),
            6 => Ok(Self::Folder),
            7 => Ok(Self::Playlist),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid value for key '{TYPE_KEY}'"
            ))),
        }
    }
}

/// Media item type (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcMlMediaType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
}

/// Thumbnail generation status (`vlc_ml_thumbnail_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcMlThumbnailStatus {
    #[default]
    Missing = 0,
    Available = 1,
    Failure = 2,
    PersistentFailure = 3,
    Crash = 4,
}

/// Cover mosaic splitting strategy (`CoverGenerator::Split`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum CoverSplit {
    #[default]
    Divide = 0,
    Duplicate = 1,
}

impl CoverSplit {
    pub const fn from_i32(value: i32) -> Self {
        if value == 0 {
            Self::Divide
        } else {
            Self::Duplicate
        }
    }
}

/// Media library item identifier (`MLItemId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct MLItemId {
    pub id: i64,
    pub item_type: VlcMlParentType,
}

impl MLItemId {
    pub const fn new(id: i64, item_type: VlcMlParentType) -> Self {
        Self { id, item_type }
    }

    pub const fn is_valid(self) -> bool {
        self.id != INVALID_MLITEMID_ID
    }

    pub const fn has_parent(self) -> bool {
        !matches!(self.item_type, VlcMlParentType::Unknown)
    }
}

/// 2D size mirroring `QSize` (defaulting to invalid `-1 x -1` like `QSize()`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct CoverSize {
    pub width: i32,
    pub height: i32,
}

impl Default for CoverSize {
    fn default() -> Self {
        Self {
            width: -1,
            height: -1,
        }
    }
}

impl CoverSize {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }

    pub const fn is_valid(self) -> bool {
        self.width >= 0 && self.height >= 0
    }

    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }
}

/// Thumbnail descriptor (`vlc_ml_thumbnail_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlThumbnail {
    pub mrl: Option<String>,
    pub status: VlcMlThumbnailStatus,
}

/// Album entry (`vlc_ml_album_t` fields used by `mlcustomcover.cpp`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlAlbum {
    pub id: i64,
    pub small_thumbnail: VlcMlThumbnail,
}

/// Media entry (`vlc_ml_media_t` fields used by `mlcustomcover.cpp`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlMedia {
    pub id: i64,
    pub media_type: VlcMlMediaType,
    pub small_thumbnail: VlcMlThumbnail,
}

/// Query parameters (`vlc_ml_query_params_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlQueryParams {
    pub nb_results: u32,
    pub offset: u32,
    pub desc: bool,
    pub favorite_only: bool,
    pub public_only: bool,
}

impl VlcMlQueryParams {
    pub fn create() -> Self {
        Self::default()
    }
}

/// Parsed cover request payload (`CoverData` in `mlcustomcover.cpp`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CoverData {
    pub id: MLItemId,
    pub size: CoverSize,
    pub count_x: i32,
    pub count_y: i32,
    pub blur: i32,
    pub split: i32,
    pub default_cover: String,
}

impl CoverData {
    pub const fn split_mode(&self) -> CoverSplit {
        CoverSplit::from_i32(self.split)
    }

    pub const fn thumbnail_count(&self) -> i32 {
        self.count_x.saturating_mul(self.count_y)
    }
}

/// Collected child thumbnails and video IDs requiring generation (`ThumbnailList`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ThumbnailList {
    pub to_generate: BTreeSet<i64>,
    pub existing: Vec<String>,
}

/// Generator settings passed to `CoverGenerator`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CoverGeneratorConfig {
    pub count_x: i32,
    pub count_y: i32,
    pub size: CoverSize,
    pub split: CoverSplit,
    pub blur: i32,
    pub default_thumbnail: Option<String>,
}

impl From<&CoverData> for CoverGeneratorConfig {
    fn from(data: &CoverData) -> Self {
        Self {
            count_x: data.count_x,
            count_y: data.count_y,
            size: data.size,
            split: data.split_mode(),
            blur: data.blur,
            default_thumbnail: if data.default_cover.is_empty() {
                None
            } else {
                Some(data.default_cover.clone())
            },
        }
    }
}

/// Rendered cover image buffer (`QImage` equivalent).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CoverImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub source_thumbnails: Vec<String>,
}

impl CoverImage {
    pub fn is_null(&self) -> bool {
        self.width == 0 || self.height == 0 || self.rgba.is_empty()
    }
}

/// Abstraction over `vlc_medialibrary_t`, `MediaLib`, `ThumbnailCollector`, and `CoverGenerator`.
pub trait MediaLibraryBackend {
    fn list_genre_albums(&self, params: &VlcMlQueryParams, genre_id: i64) -> Vec<VlcMlAlbum>;

    fn list_media_of(
        &self,
        params: &VlcMlQueryParams,
        parent_type: VlcMlParentType,
        parent_id: i64,
    ) -> Vec<VlcMlMedia>;

    fn next_task_id(&mut self) -> u64;

    fn cancel_ml_task(&mut self, task_id: u64);

    fn generate_thumbnails(&mut self, media_ids: &BTreeSet<i64>) -> Vec<String>;

    fn execute_cover_generator(
        &mut self,
        config: &CoverGeneratorConfig,
        thumbnails: &[String],
    ) -> CoverImage;
}

/// Percent-encodes a query component matching `QUrl`/`QUrlQuery` unreserved characters.
fn percent_encode_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        let is_unreserved =
            b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~');
        if is_unreserved {
            out.push(b as char);
        } else {
            out.push('%');
            let hi = (b >> 4) & 0x0F;
            let lo = b & 0x0F;
            out.push(hex_upper(hi));
            out.push(hex_upper(lo));
        }
    }
    out
}

const fn hex_upper(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        10..=15 => (b'A' + (nibble - 10)) as char,
        _ => '0',
    }
}

const fn hex_val(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Percent-decodes a query key or value (`+` -> space, `%XX` -> byte).
fn percent_decode_query(input: &str) -> VlcResult<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' => {
                if i + 2 >= bytes.len() {
                    return Err(VlcError::InvalidArg(format!(
                        "truncated percent-encoding in '{input}'"
                    )));
                }
                let hi = hex_val(bytes[i + 1]).ok_or_else(|| {
                    VlcError::InvalidArg(format!("invalid percent-encoding in '{input}'"))
                })?;
                let lo = hex_val(bytes[i + 2]).ok_or_else(|| {
                    VlcError::InvalidArg(format!("invalid percent-encoding in '{input}'"))
                })?;
                out.push((hi << 4) | lo);
                i += 3;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out)
        .map_err(|_| VlcError::InvalidArg(format!("non-UTF-8 percent-decoded query '{input}'")))
}

/// Converts a `CoverData` struct into ordered query pairs (`toQuery`).
pub fn to_query_items(data: &CoverData) -> Vec<(&'static str, String)> {
    vec![
        (ID_KEY, data.id.id.to_string()),
        (TYPE_KEY, data.id.item_type.as_i32().to_string()),
        (WIDTH_KEY, data.size.width.to_string()),
        (HEIGHT_KEY, data.size.height.to_string()),
        (COUNTX_KEY, data.count_x.to_string()),
        (COUNTY_KEY, data.count_y.to_string()),
        (BLUR_KEY, data.blur.to_string()),
        (SPLIT_KEY, data.split.to_string()),
        (DEFAULT_COVER_KEY, data.default_cover.clone()),
    ]
}

/// Serializes `CoverData` into a percent-encoded query string (`toQuery`).
pub fn to_query_string(data: &CoverData) -> String {
    let items = to_query_items(data);
    let mut query = String::new();
    for (idx, (k, v)) in items.into_iter().enumerate() {
        if idx > 0 {
            query.push('&');
        }
        query.push_str(&percent_encode_query(k));
        query.push('=');
        query.push_str(&percent_encode_query(&v));
    }
    query
}

/// Parses a `QUrlQuery` string into `CoverData` (`fromQuery`).
pub fn from_query_str(query: &str) -> VlcResult<CoverData> {
    let trimmed = query.strip_prefix('?').unwrap_or(query);
    let mut map: HashMap<String, String> = HashMap::new();

    if !trimmed.is_empty() {
        for pair in trimmed.split('&') {
            if pair.is_empty() {
                continue;
            }
            let (raw_k, raw_v) = match pair.split_once('=') {
                Some((k, v)) => (k, v),
                None => (pair, ""),
            };
            let key = percent_decode_query(raw_k)?;
            let val = percent_decode_query(raw_v)?;
            map.entry(key).or_insert(val);
        }
    }

    let get_value = |key: &str| -> VlcResult<String> {
        map.get(key)
            .cloned()
            .ok_or_else(|| VlcError::InvalidArg(format!("key '{key}' doesn't exist")))
    };

    let i64_value = |key: &str| -> VlcResult<i64> {
        let value = get_value(key)?;
        value
            .parse::<i64>()
            .map_err(|_| VlcError::InvalidArg(format!("invalid value for key '{key}'")))
    };

    let i32_value = |key: &str| -> VlcResult<i32> {
        let value = get_value(key)?;
        value
            .parse::<i32>()
            .map_err(|_| VlcError::InvalidArg(format!("invalid value for key '{key}'")))
    };

    let id = i64_value(ID_KEY)?;
    let raw_type = i32_value(TYPE_KEY)?;
    let item_type = VlcMlParentType::try_from(raw_type)?;
    let width = i32_value(WIDTH_KEY)?;
    let height = i32_value(HEIGHT_KEY)?;
    let count_x = i32_value(COUNTX_KEY)?;
    let count_y = i32_value(COUNTY_KEY)?;
    let blur = i32_value(BLUR_KEY)?;
    let split = i32_value(SPLIT_KEY)?;
    let default_cover = get_value(DEFAULT_COVER_KEY)?;

    Ok(CoverData {
        id: MLItemId::new(id, item_type),
        size: CoverSize::new(width, height),
        count_x,
        count_y,
        blur,
        split,
        default_cover,
    })
}

/// Converts a `file://` MRL into a local file path (`toValidLocalFile` in `mlhelper.cpp`).
pub fn to_valid_local_file(mrl: Option<&str>) -> String {
    let Some(raw) = mrl else {
        return String::new();
    };
    let Some(rest) = raw
        .strip_prefix("file://")
        .or_else(|| raw.strip_prefix("FILE://"))
    else {
        return String::new();
    };

    let path_part = if let Some(after_host) = rest.strip_prefix("localhost/") {
        format!("/{after_host}")
    } else if rest.starts_with('/') {
        rest.to_string()
    } else {
        // UNC / non-empty host path; keep `/host/path` or empty if malformed
        match rest.split_once('/') {
            Some((host, tail)) if !host.is_empty() => format!("//{host}/{tail}"),
            _ => return String::new(),
        }
    };

    let decoded = match percent_decode_query(&path_part) {
        Ok(s) => s,
        Err(_) => return String::new(),
    };

    // Strip leading '/' before a Windows drive letter (`file:///C:/foo` -> `C:/foo`),
    // matching `QUrl::toLocalFile()`.
    let bytes = decoded.as_bytes();
    if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
        decoded[1..].to_string()
    } else {
        decoded
    }
}

/// Retrieves up to `count` valid album thumbnails for a genre (`getGenreMediaThumbnails`).
pub fn get_genre_media_thumbnails(
    ml: &dyn MediaLibraryBackend,
    count: i32,
    id: i64,
) -> Vec<String> {
    if count <= 0 {
        return Vec::new();
    }
    let max_count = count as usize;

    let mut params = VlcMlQueryParams::create();
    // NOTE: We retrieve twice the count to maximize our chances to get a valid thumbnail.
    params.nb_results = (count as u32).saturating_mul(2);

    let albums = ml.list_genre_albums(&params, id);
    let mut thumbnails = Vec::new();
    for album in albums {
        if album.small_thumbnail.status != VlcMlThumbnailStatus::Available {
            continue;
        }
        let path = to_valid_local_file(album.small_thumbnail.mrl.as_deref());
        if path.is_empty() {
            continue;
        }
        thumbnails.push(path);
        if thumbnails.len() == max_count {
            break;
        }
    }
    thumbnails
}

/// Extracts available thumbnails and video IDs needing generation (`extractChildMediaThumbnailsOrIDs`).
pub fn extract_child_media_thumbnails_or_ids(
    ml: &dyn MediaLibraryBackend,
    count: i32,
    item_id: MLItemId,
) -> ThumbnailList {
    let mut result = ThumbnailList::default();
    if count <= 0 {
        return result;
    }
    let max_count = count as usize;

    let mut params = VlcMlQueryParams::create();
    // NOTE: We retrieve twice the count to maximize our chances to get a valid thumbnail.
    params.nb_results = (count as u32).saturating_mul(2);

    let media_list = ml.list_media_of(&params, item_id.item_type, item_id.id);
    for media in media_list {
        let is_thumbnail_available =
            media.small_thumbnail.status == VlcMlThumbnailStatus::Available;
        if is_thumbnail_available {
            result
                .existing
                .push(to_valid_local_file(media.small_thumbnail.mrl.as_deref()));
        } else if media.media_type == VlcMlMediaType::Video {
            result.to_generate.insert(media.id);
        }
    }

    if result.existing.len() > max_count {
        result.existing.truncate(max_count);
    }

    while result.to_generate.len() + result.existing.len() > max_count {
        if result.to_generate.pop_first().is_none() {
            break;
        }
    }

    result
}

/// Execution lifecycle state of `CustomCoverImageResponse`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ResponseState {
    Queued,
    FetchingThumbnails,
    GeneratingThumbnails,
    GeneratingCover,
    Finished,
    Cancelled,
}

/// Async image response state machine (`CustomCoverImageResponse`).
#[derive(Debug, Clone)]
pub struct CustomCoverImageResponse {
    data: CoverData,
    image: CoverImage,
    state: ResponseState,
    task_id_1: u64,
    task_id_2: u64,
    finished: bool,
}

impl CustomCoverImageResponse {
    pub fn new(data: CoverData) -> Self {
        Self {
            data,
            image: CoverImage::default(),
            state: ResponseState::Queued,
            task_id_1: 0,
            task_id_2: 0,
            finished: false,
        }
    }

    pub fn data(&self) -> &CoverData {
        &self.data
    }

    pub const fn state(&self) -> ResponseState {
        self.state
    }

    pub const fn is_finished(&self) -> bool {
        self.finished
    }

    /// Returns the rendered texture image if non-null (`textureFactory()`).
    pub fn texture_factory(&self) -> Option<&CoverImage> {
        if self.image.is_null() {
            None
        } else {
            Some(&self.image)
        }
    }

    /// Returns `"Unspecified error."` if the image is null, else `""` (`errorString()`).
    pub fn error_string(&self) -> &'static str {
        if self.image.is_null() {
            "Unspecified error."
        } else {
            ""
        }
    }

    /// Cancels in-flight tasks and emits finished (`cancel()`).
    pub fn cancel(&mut self, ml: &mut dyn MediaLibraryBackend) {
        if self.task_id_1 != 0 {
            ml.cancel_ml_task(self.task_id_1);
            self.task_id_1 = 0;
        }
        if self.task_id_2 != 0 {
            ml.cancel_ml_task(self.task_id_2);
            self.task_id_2 = 0;
        }
        self.state = ResponseState::Cancelled;
        self.finished = true;
    }

    /// Runs the two-stage thumbnail discovery and cover generation pipeline (`start()`).
    pub fn start(&mut self, ml: &mut dyn MediaLibraryBackend) {
        if self.state == ResponseState::Cancelled {
            return;
        }

        let thumbnail_count = self.data.thumbnail_count();

        if self.task_id_1 != 0 {
            ml.cancel_ml_task(self.task_id_1);
        }

        self.state = ResponseState::FetchingThumbnails;
        self.task_id_1 = ml.next_task_id();

        let mut ctx = if self.data.id.item_type == VlcMlParentType::Genre {
            ThumbnailList {
                existing: get_genre_media_thumbnails(ml, thumbnail_count, self.data.id.id),
                to_generate: BTreeSet::new(),
            }
        } else {
            extract_child_media_thumbnails_or_ids(ml, thumbnail_count, self.data.id)
        };

        self.task_id_1 = 0;

        if ctx.to_generate.is_empty() {
            self.generate_cover(ml, ctx.existing);
            return;
        }

        self.state = ResponseState::GeneratingThumbnails;
        let newly_generated = ml.generate_thumbnails(&ctx.to_generate);
        ctx.existing.extend(newly_generated);
        self.generate_cover(ml, ctx.existing);
    }

    fn generate_cover(&mut self, ml: &mut dyn MediaLibraryBackend, thumbnails: Vec<String>) {
        if self.state == ResponseState::Cancelled {
            return;
        }

        if self.task_id_2 != 0 {
            ml.cancel_ml_task(self.task_id_2);
        }

        self.state = ResponseState::GeneratingCover;
        self.task_id_2 = ml.next_task_id();

        let config = CoverGeneratorConfig::from(&self.data);
        let img = ml.execute_cover_generator(&config, &thumbnails);
        self.task_id_2 = 0;
        self.do_finish(img);
    }

    fn do_finish(&mut self, result: CoverImage) {
        self.image = result;
        self.state = ResponseState::Finished;
        self.finished = true;
    }
}

/// QQuickAsyncImageProvider equivalent (`MLCustomCover`).
#[derive(Debug, Default)]
pub struct MLCustomCover;

impl MLCustomCover {
    pub const PROVIDER_ID: &'static str = PROVIDER_ID;

    pub const fn new() -> Self {
        Self
    }

    /// Builds an `image://mlcustomcover?...` URL (`MLCustomCover::url`).
    pub fn url(
        parent_id: MLItemId,
        size: CoverSize,
        default_cover: &str,
        count_x: i32,
        count_y: i32,
        blur: i32,
        split_duplicate: bool,
    ) -> String {
        let data = CoverData {
            id: parent_id,
            size,
            count_x,
            count_y,
            blur,
            split: if split_duplicate { 1 } else { 0 },
            default_cover: default_cover.to_string(),
        };
        let query = to_query_string(&data);
        format!("image://{PROVIDER_ID}?{query}")
    }

    /// Builds a cover URL using the header's default arguments (`2x2`, `blur=0`, `split=false`).
    pub fn url_default(parent_id: MLItemId, size: CoverSize, default_cover: &str) -> String {
        Self::url(
            parent_id,
            size,
            default_cover,
            DEFAULT_COUNT_X,
            DEFAULT_COUNT_Y,
            DEFAULT_BLUR,
            DEFAULT_SPLIT_DUPLICATE,
        )
    }

    /// Parses a provider request ID and applies `requested_size` if valid.
    pub fn parse_request(id: &str, requested_size: CoverSize) -> VlcResult<CoverData> {
        let query_part = id
            .strip_prefix("image://mlcustomcover")
            .unwrap_or(id);
        let mut data = from_query_str(query_part)?;
        if requested_size.is_valid() {
            data.size = requested_size;
        }
        Ok(data)
    }

    /// Handles `MLCustomCover::requestImageResponse`, returning `None` on invalid query strings.
    pub fn request_image_response(
        &self,
        ml: &mut dyn MediaLibraryBackend,
        id: &str,
        requested_size: CoverSize,
    ) -> Option<CustomCoverImageResponse> {
        let data = Self::parse_request(id, requested_size).ok()?;
        let mut response = CustomCoverImageResponse::new(data);
        response.start(ml);
        Some(response)
    }
}

impl fmt::Display for MLItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self.item_type {
            VlcMlParentType::Album => "VLC_ML_PARENT_ALBUM",
            VlcMlParentType::Artist => "VLC_ML_PARENT_ARTIST",
            VlcMlParentType::Show => "VLC_ML_PARENT_SHOW",
            VlcMlParentType::Genre => "VLC_ML_PARENT_GENRE",
            VlcMlParentType::Group => "VLC_ML_PARENT_GROUP",
            VlcMlParentType::Folder => "VLC_ML_PARENT_FOLDER",
            VlcMlParentType::Playlist => "VLC_ML_PARENT_PLAYLIST",
            VlcMlParentType::Unknown => "UNKNOWN",
        };
        write!(f, "{label} - {}", self.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockMediaLib {
        albums: Vec<VlcMlAlbum>,
        media: Vec<VlcMlMedia>,
        generated_paths: Vec<String>,
        cancelled_tasks: Vec<u64>,
        next_id: u64,
        last_config: Option<CoverGeneratorConfig>,
        last_thumbnails: Vec<String>,
    }

    impl MockMediaLib {
        fn new() -> Self {
            Self {
                albums: Vec::new(),
                media: Vec::new(),
                generated_paths: Vec::new(),
                cancelled_tasks: Vec::new(),
                next_id: 1,
                last_config: None,
                last_thumbnails: Vec::new(),
            }
        }
    }

    impl MediaLibraryBackend for MockMediaLib {
        fn list_genre_albums(&self, params: &VlcMlQueryParams, _genre_id: i64) -> Vec<VlcMlAlbum> {
            self.albums
                .iter()
                .take(params.nb_results as usize)
                .cloned()
                .collect()
        }

        fn list_media_of(
            &self,
            params: &VlcMlQueryParams,
            _parent_type: VlcMlParentType,
            _parent_id: i64,
        ) -> Vec<VlcMlMedia> {
            self.media
                .iter()
                .take(params.nb_results as usize)
                .cloned()
                .collect()
        }

        fn next_task_id(&mut self) -> u64 {
            let id = self.next_id;
            self.next_id += 1;
            id
        }

        fn cancel_ml_task(&mut self, task_id: u64) {
            self.cancelled_tasks.push(task_id);
        }

        fn generate_thumbnails(&mut self, media_ids: &BTreeSet<i64>) -> Vec<String> {
            media_ids
                .iter()
                .zip(self.generated_paths.iter())
                .map(|(_, path)| path.clone())
                .collect()
        }

        fn execute_cover_generator(
            &mut self,
            config: &CoverGeneratorConfig,
            thumbnails: &[String],
        ) -> CoverImage {
            self.last_config = Some(config.clone());
            self.last_thumbnails = thumbnails.to_vec();
            let w = config.size.width.max(1) as u32;
            let h = config.size.height.max(1) as u32;
            CoverImage {
                width: w,
                height: h,
                rgba: vec![255; (w * h * 4) as usize],
                source_thumbnails: thumbnails.to_vec(),
            }
        }
    }

    #[test]
    fn url_roundtrip_preserves_all_fields() {
        let parent = MLItemId::new(42, VlcMlParentType::Playlist);
        let url = MLCustomCover::url(
            parent,
            CoverSize::new(256, 256),
            ":/placeholder/noart_album.svg",
            2,
            2,
            8,
            true,
        );
        assert!(url.starts_with("image://mlcustomcover?"));

        let query = url.split_once('?').map(|(_, q)| q).unwrap();
        let parsed = from_query_str(query).expect("query should parse cleanly");
        assert_eq!(parsed.id, parent);
        assert_eq!(parsed.size, CoverSize::new(256, 256));
        assert_eq!(parsed.count_x, 2);
        assert_eq!(parsed.count_y, 2);
        assert_eq!(parsed.blur, 8);
        assert_eq!(parsed.split, 1);
        assert_eq!(parsed.split_mode(), CoverSplit::Duplicate);
        assert_eq!(parsed.default_cover, ":/placeholder/noart_album.svg");
    }

    #[test]
    fn query_parser_rejects_missing_or_invalid_keys() {
        let missing = from_query_str("id=1&type=1").unwrap_err();
        assert_eq!(
            missing,
            VlcError::InvalidArg("key 'width' doesn't exist".to_string())
        );

        let bad_int = from_query_str(
            "id=abc&type=1&width=64&height=64&countX=2&countY=2&blur=0&split=0&default_cover=",
        )
        .unwrap_err();
        assert_eq!(
            bad_int,
            VlcError::InvalidArg("invalid value for key 'id'".to_string())
        );
    }

    #[test]
    fn extract_child_thumbnails_caps_existing_and_to_generate() {
        let mut ml = MockMediaLib::new();
        ml.media = vec![
            VlcMlMedia {
                id: 10,
                media_type: VlcMlMediaType::Video,
                small_thumbnail: VlcMlThumbnail {
                    mrl: Some("file:///tmp/t1.jpg".to_string()),
                    status: VlcMlThumbnailStatus::Available,
                },
            },
            VlcMlMedia {
                id: 11,
                media_type: VlcMlMediaType::Video,
                small_thumbnail: VlcMlThumbnail {
                    mrl: None,
                    status: VlcMlThumbnailStatus::Missing,
                },
            },
            VlcMlMedia {
                id: 12,
                media_type: VlcMlMediaType::Audio,
                small_thumbnail: VlcMlThumbnail {
                    mrl: None,
                    status: VlcMlThumbnailStatus::Missing,
                },
            },
            VlcMlMedia {
                id: 13,
                media_type: VlcMlMediaType::Video,
                small_thumbnail: VlcMlThumbnail {
                    mrl: None,
                    status: VlcMlThumbnailStatus::Missing,
                },
            },
            VlcMlMedia {
                id: 14,
                media_type: VlcMlMediaType::Video,
                small_thumbnail: VlcMlThumbnail {
                    mrl: Some("file:///tmp/t2%20space.jpg".to_string()),
                    status: VlcMlThumbnailStatus::Available,
                },
            },
        ];

        let res = extract_child_media_thumbnails_or_ids(
            &ml,
            3,
            MLItemId::new(7, VlcMlParentType::Folder),
        );
        assert_eq!(
            res.existing,
            vec!["/tmp/t1.jpg".to_string(), "/tmp/t2 space.jpg".to_string()]
        );
        assert_eq!(res.to_generate.len(), 1);
        assert!(res.to_generate.contains(&13));
    }

    #[test]
    fn request_image_response_runs_genre_and_overrides_size() {
        let mut ml = MockMediaLib::new();
        ml.albums = vec![
            VlcMlAlbum {
                id: 1,
                small_thumbnail: VlcMlThumbnail {
                    mrl: Some("http://remote/ignore.jpg".to_string()),
                    status: VlcMlThumbnailStatus::Available,
                },
            },
            VlcMlAlbum {
                id: 2,
                small_thumbnail: VlcMlThumbnail {
                    mrl: Some("file:///C:/covers/a.png".to_string()),
                    status: VlcMlThumbnailStatus::Available,
                },
            },
        ];

        let provider = MLCustomCover::new();
        let url = MLCustomCover::url_default(
            MLItemId::new(9, VlcMlParentType::Genre),
            CoverSize::new(64, 64),
            "qrc:/fallback.svg",
        );

        let resp = provider
            .request_image_response(&mut ml, &url, CoverSize::new(128, 128))
            .expect("valid genre cover request should succeed");

        assert!(resp.is_finished());
        assert_eq!(resp.state(), ResponseState::Finished);
        assert_eq!(resp.error_string(), "");
        let tex = resp.texture_factory().expect("cover image must exist");
        assert_eq!(tex.width, 128);
        assert_eq!(tex.height, 128);
        assert_eq!(ml.last_thumbnails, vec!["C:/covers/a.png".to_string()]);
        assert_eq!(
            ml.last_config.as_ref().and_then(|c| c.default_thumbnail.clone()),
            Some("qrc:/fallback.svg".to_string())
        );
    }
}
