//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlrecentmediamodel.cpp`
//! (with companion declarations from `mlrecentmediamodel.hpp`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/medialibrary/mlrecentmediamodel.cpp`
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (upstream Qt module is GPL-2.0-or-later)

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Standard Qt item role constant matching `Qt::DisplayRole`.
pub const QT_DISPLAY_ROLE: i32 = 0;

/// Standard Qt user role base constant matching `Qt::UserRole`.
pub const QT_USER_ROLE: i32 = 0x0100;

/// Base media model roles matching `MLMediaModel::Roles`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum MLMediaRole {
    MediaId = QT_USER_ROLE,
    MediaTitle,
    MediaTitleFirstSymbol,
    MediaFilename,
    MediaSmallCover,
    MediaDuration,
    MediaMrl,
    MediaIsVideo,
    MediaIsFavorite,
    MediaIsLocal,
    MediaProgress,
    MediaPlaycount,
    MediaLastPlayedDate,
    MediaIsDeletableFile,
    MediaRolesCount,
}

/// Recent media model role extensions matching `MLRecentMediaModel::Roles`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum MLRecentMediaRole {
    RecentMediaUrl = MLMediaRole::MediaRolesCount as i32,
}

/// Medialibrary media type matching `vlc_ml_media_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
    Disc,
    Stream,
    External,
}

/// Medialibrary parent type matching `vlc_ml_parent_type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlParentType {
    #[default]
    Unknown,
    Album,
    Artist,
    Show,
    Genre,
    Group,
    Folder,
    Playlist,
}

/// Medialibrary history scope matching `vlc_ml_history_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlHistoryType {
    #[default]
    Global,
    Local,
    Network,
}

/// Medialibrary item identifier matching `MLItemId`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MLItemId {
    pub id: i64,
    pub parent_type: MlParentType,
}

impl MLItemId {
    pub const fn new(id: i64, parent_type: MlParentType) -> Self {
        Self { id, parent_type }
    }
}

/// Query parameters matching `vlc_ml_query_params_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MLQueryParams {
    pub search_pattern: Option<String>,
    pub nb_results: u32,
    pub offset: u32,
    pub sort: u32,
    pub desc: bool,
    pub favorite_only: bool,
}

/// Medialibrary event kind matching `vlc_ml_event_t::i_type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MlEventType {
    HistoryChanged,
    MediaAdded,
    MediaUpdated,
    MediaDeleted,
    Other(u32),
}

/// Medialibrary event payload matching `MLEvent`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MLEvent {
    pub event_type: MlEventType,
    pub item_id: i64,
}

impl MLEvent {
    pub const fn new(event_type: MlEventType, item_id: i64) -> Self {
        Self { event_type, item_id }
    }
}

/// Raw medialibrary media descriptor matching `vlc_ml_media_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct MLMediaRecord {
    pub id: i64,
    pub media_type: MlMediaType,
    pub title: String,
    pub file_name: String,
    pub mrl: String,
    pub small_cover: String,
    pub duration: VlcTick,
    pub is_favorite: bool,
    pub is_local: bool,
    pub progress: f32,
    pub playcount: u32,
    pub last_played_date: i64,
    pub is_deletable_file: bool,
}

impl Default for MLMediaRecord {
    fn default() -> Self {
        Self {
            id: 0,
            media_type: MlMediaType::Unknown,
            title: String::new(),
            file_name: String::new(),
            mrl: String::new(),
            small_cover: String::new(),
            duration: VLC_TICK_INVALID,
            is_favorite: false,
            is_local: false,
            progress: 0.0,
            playcount: 0,
            last_played_date: 0,
            is_deletable_file: false,
        }
    }
}

/// Common base media model item matching `MLMedia`.
#[derive(Debug, Clone, PartialEq)]
pub struct MLMedia {
    pub id: MLItemId,
    pub media_type: MlMediaType,
    pub title: String,
    pub file_name: String,
    pub mrl: String,
    pub small_cover: String,
    pub duration: VlcTick,
    pub is_favorite: bool,
    pub is_local: bool,
    pub progress: f32,
    pub playcount: u32,
    pub last_played_date: i64,
    pub is_deletable_file: bool,
}

impl MLMedia {
    pub fn from_record(record: &MLMediaRecord) -> Self {
        Self {
            id: MLItemId::new(record.id, MlParentType::Unknown),
            media_type: record.media_type,
            title: record.title.clone(),
            file_name: record.file_name.clone(),
            mrl: record.mrl.clone(),
            small_cover: record.small_cover.clone(),
            duration: record.duration,
            is_favorite: record.is_favorite,
            is_local: record.is_local,
            progress: record.progress,
            playcount: record.playcount,
            last_played_date: record.last_played_date,
            is_deletable_file: record.is_deletable_file,
        }
    }

    pub fn is_video(&self) -> bool {
        self.media_type != MlMediaType::Audio
    }

    pub fn mrl(&self) -> &str {
        &self.mrl
    }

    pub fn first_symbol(&self) -> String {
        self.title
            .chars()
            .find(|c| !c.is_whitespace())
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_default()
    }
}

/// Video item wrapper matching `MLVideo`.
#[derive(Debug, Clone, PartialEq)]
pub struct MLVideo {
    pub media: MLMedia,
}

impl MLVideo {
    pub fn from_record(record: &MLMediaRecord) -> Self {
        Self {
            media: MLMedia::from_record(record),
        }
    }
}

/// Audio item wrapper matching `MLAudio`.
#[derive(Debug, Clone, PartialEq)]
pub struct MLAudio {
    pub media: MLMedia,
}

impl MLAudio {
    pub fn from_record(record: &MLMediaRecord) -> Self {
        Self {
            media: MLMedia::from_record(record),
        }
    }
}

/// Polymorphic medialibrary item matching `std::unique_ptr<MLItem>`.
#[derive(Debug, Clone, PartialEq)]
pub enum MLItem {
    Video(MLVideo),
    Audio(MLAudio),
}

impl MLItem {
    pub fn as_media(&self) -> &MLMedia {
        match self {
            Self::Video(v) => &v.media,
            Self::Audio(a) => &a.media,
        }
    }

    pub fn into_media(self) -> MLMedia {
        match self {
            Self::Video(v) => v.media,
            Self::Audio(a) => a.media,
        }
    }

    pub fn is_video(&self) -> bool {
        matches!(self, Self::Video(_))
    }

    pub fn is_audio(&self) -> bool {
        matches!(self, Self::Audio(_))
    }
}

/// Abstract medialibrary backend interface (`vlc_medialibrary_t` + `MediaLib`).
pub trait MediaLibraryBackend: Send + Sync {
    fn count_history(&self, query_params: &MLQueryParams, history_type: MlHistoryType) -> usize;
    fn list_history(
        &self,
        query_params: &MLQueryParams,
        history_type: MlHistoryType,
    ) -> Vec<MLMediaRecord>;
    fn get_media(&self, id: i64) -> Option<MLMediaRecord>;
    fn clear_history(&self, history_type: MlHistoryType) -> VlcResult<()>;
}

/// Thread-safe in-memory medialibrary store for standalone pure-Rust execution.
#[derive(Debug, Default)]
pub struct InMemoryMediaLibrary {
    state: Mutex<InMemoryMlState>,
}

#[derive(Debug, Default)]
struct InMemoryMlState {
    media_by_id: HashMap<i64, MLMediaRecord>,
    global_history: Vec<i64>,
    local_history: Vec<i64>,
    network_history: Vec<i64>,
}

impl InMemoryMediaLibrary {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert_history_media(&self, record: MLMediaRecord, history_type: MlHistoryType) {
        let mut guard = self.state.lock().expect("InMemoryMediaLibrary lock poisoned");
        let id = record.id;
        guard.media_by_id.insert(id, record);
        let list = match history_type {
            MlHistoryType::Global => &mut guard.global_history,
            MlHistoryType::Local => &mut guard.local_history,
            MlHistoryType::Network => &mut guard.network_history,
        };
        if !list.contains(&id) {
            list.push(id);
        }
    }

    fn history_ids(state: &InMemoryMlState, history_type: MlHistoryType) -> &[i64] {
        match history_type {
            MlHistoryType::Global => &state.global_history,
            MlHistoryType::Local => &state.local_history,
            MlHistoryType::Network => &state.network_history,
        }
    }

    fn matches_query(record: &MLMediaRecord, query: &MLQueryParams) -> bool {
        if query.favorite_only && !record.is_favorite {
            return false;
        }
        if let Some(ref pattern) = query.search_pattern {
            if !pattern.is_empty() {
                let needle = pattern.to_lowercase();
                let title_match = record.title.to_lowercase().contains(&needle);
                let mrl_match = record.mrl.to_lowercase().contains(&needle);
                if !title_match && !mrl_match {
                    return false;
                }
            }
        }
        true
    }
}

impl MediaLibraryBackend for InMemoryMediaLibrary {
    fn count_history(&self, query_params: &MLQueryParams, history_type: MlHistoryType) -> usize {
        let guard = self.state.lock().expect("InMemoryMediaLibrary lock poisoned");
        Self::history_ids(&guard, history_type)
            .iter()
            .filter_map(|id| guard.media_by_id.get(id))
            .filter(|rec| Self::matches_query(rec, query_params))
            .count()
    }

    fn list_history(
        &self,
        query_params: &MLQueryParams,
        history_type: MlHistoryType,
    ) -> Vec<MLMediaRecord> {
        let guard = self.state.lock().expect("InMemoryMediaLibrary lock poisoned");
        let mut items: Vec<MLMediaRecord> = Self::history_ids(&guard, history_type)
            .iter()
            .filter_map(|id| guard.media_by_id.get(id))
            .filter(|rec| Self::matches_query(rec, query_params))
            .cloned()
            .collect();

        if query_params.desc {
            items.reverse();
        }

        let offset = query_params.offset as usize;
        if offset >= items.len() {
            return Vec::new();
        }
        let sliced = &items[offset..];
        if query_params.nb_results > 0 {
            sliced
                .iter()
                .take(query_params.nb_results as usize)
                .cloned()
                .collect()
        } else {
            sliced.to_vec()
        }
    }

    fn get_media(&self, id: i64) -> Option<MLMediaRecord> {
        let guard = self.state.lock().expect("InMemoryMediaLibrary lock poisoned");
        guard.media_by_id.get(&id).cloned()
    }

    fn clear_history(&self, history_type: MlHistoryType) -> VlcResult<()> {
        let mut guard = self.state.lock().expect("InMemoryMediaLibrary lock poisoned");
        match history_type {
            MlHistoryType::Global => {
                guard.global_history.clear();
                guard.local_history.clear();
                guard.network_history.clear();
            }
            MlHistoryType::Local => guard.local_history.clear(),
            MlHistoryType::Network => guard.network_history.clear(),
        }
        Ok(())
    }
}

/// Converts a raw media record into `MLVideo` or `MLAudio`, matching upstream:
/// non-audio types construct `MLVideo`, while `VLC_ML_MEDIA_TYPE_AUDIO` constructs `MLAudio`.
fn wrap_media_item(record: &MLMediaRecord) -> MLItem {
    if record.media_type != MlMediaType::Audio {
        MLItem::Video(MLVideo::from_record(record))
    } else {
        MLItem::Audio(MLAudio::from_record(record))
    }
}

/// Loader implementation matching `MLRecentMediaModel::Loader`.
#[derive(Debug, Default, Clone)]
pub struct MLRecentMediaLoader;

impl MLRecentMediaLoader {
    pub fn new() -> Self {
        Self
    }

    /// Ports `MLRecentMediaModel::Loader::count`.
    pub fn count(&self, ml: &dyn MediaLibraryBackend, query_params: &MLQueryParams) -> usize {
        ml.count_history(query_params, MlHistoryType::Global)
    }

    /// Ports `MLRecentMediaModel::Loader::load`.
    pub fn load(
        &self,
        ml: &dyn MediaLibraryBackend,
        query_params: &MLQueryParams,
    ) -> Vec<MLItem> {
        let media_list = ml.list_history(query_params, MlHistoryType::Global);
        media_list.iter().map(wrap_media_item).collect()
    }

    /// Ports `MLRecentMediaModel::Loader::loadItemById`.
    ///
    /// Returns `Err(VlcError::InvalidArg)` if `item_id.parent_type != MlParentType::Unknown`
    /// (corresponding to upstream `assert(itemId.type == VLC_ML_PARENT_UNKNOWN)`).
    pub fn load_item_by_id(
        &self,
        ml: &dyn MediaLibraryBackend,
        item_id: MLItemId,
    ) -> VlcResult<Option<MLItem>> {
        if item_id.parent_type != MlParentType::Unknown {
            return Err(VlcError::InvalidArg(format!(
                "expected VLC_ML_PARENT_UNKNOWN for recent media item, got {:?}",
                item_id.parent_type
            )));
        }

        Ok(ml.get_media(item_id.id).as_ref().map(wrap_media_item))
    }
}

/// Cache loader pairing a medialibrary backend with `MLRecentMediaLoader`,
/// matching `std::unique_ptr<MLListCacheLoader>` returned by `createMLLoader()`.
pub struct MLListCacheLoader {
    media_lib: Arc<dyn MediaLibraryBackend>,
    op: MLRecentMediaLoader,
}

impl MLListCacheLoader {
    pub fn new(media_lib: Arc<dyn MediaLibraryBackend>, op: MLRecentMediaLoader) -> Self {
        Self { media_lib, op }
    }

    pub fn count(&self, query_params: &MLQueryParams) -> usize {
        self.op.count(self.media_lib.as_ref(), query_params)
    }

    pub fn load(&self, query_params: &MLQueryParams) -> Vec<MLItem> {
        self.op.load(self.media_lib.as_ref(), query_params)
    }

    pub fn load_item_by_id(&self, item_id: MLItemId) -> VlcResult<Option<MLItem>> {
        self.op.load_item_by_id(self.media_lib.as_ref(), item_id)
    }
}

/// Percent-decodes UTF-8 bytes from an encoded URL component.
fn percent_decode_utf8(input: &str) -> String {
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

fn is_valid_scheme(s: &str) -> bool {
    let mut chars = s.bytes();
    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() => {}
        _ => return false,
    }
    chars.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
}

/// Formats an encoded MRL using the semantics of:
/// `QUrl::fromEncoded(mrl.toUtf8()).toString(QUrl::PreferLocalFile | QUrl::RemovePassword)`.
pub fn format_recent_media_url(encoded_mrl: &str) -> String {
    if encoded_mrl.is_empty() {
        return String::new();
    }

    let Some(scheme_end) = encoded_mrl.find("://") else {
        return percent_decode_utf8(encoded_mrl);
    };
    let scheme = &encoded_mrl[..scheme_end];
    if !is_valid_scheme(scheme) {
        return percent_decode_utf8(encoded_mrl);
    }

    let after_scheme = &encoded_mrl[scheme_end + 3..];
    let authority_end = after_scheme
        .find(['/', '?', '#'])
        .unwrap_or(after_scheme.len());
    let authority = &after_scheme[..authority_end];
    let rest = &after_scheme[authority_end..];

    let sanitized_authority = if let Some(at_idx) = authority.rfind('@') {
        let userinfo = &authority[..at_idx];
        let hostport = &authority[at_idx + 1..];
        let user = match userinfo.find(':') {
            Some(colon_idx) => &userinfo[..colon_idx],
            None => userinfo,
        };
        if user.is_empty() {
            hostport.to_string()
        } else {
            format!("{}@{}", percent_decode_utf8(user), hostport)
        }
    } else {
        authority.to_string()
    };

    if scheme.eq_ignore_ascii_case("file")
        && (sanitized_authority.is_empty() || sanitized_authority.eq_ignore_ascii_case("localhost"))
    {
        // Split raw query/fragment before percent-decoding so encoded '?' (%3F)
        // and '#' (%23) characters remain part of the local file path.
        let path_end = rest.find(['?', '#']).unwrap_or(rest.len());
        let local_path = percent_decode_utf8(&rest[..path_end]);
        let bytes = local_path.as_bytes();
        // Convert Windows drive URL `/C:/...` -> `C:/...`.
        if bytes.len() >= 3
            && bytes[0] == b'/'
            && bytes[1].is_ascii_alphabetic()
            && bytes[2] == b':'
        {
            return local_path[1..].to_string();
        }
        if !local_path.is_empty() {
            return local_path;
        }
    }

    let decoded_rest = percent_decode_utf8(rest);
    format!("{scheme}://{sanitized_authority}{decoded_rest}")
}

/// Recent media list model porting `MLRecentMediaModel`.
pub struct MLRecentMediaModel {
    media_lib: Arc<dyn MediaLibraryBackend>,
    reset_count: AtomicU64,
    base_reset_count: AtomicU64,
}

impl MLRecentMediaModel {
    /// Ports `MLRecentMediaModel::MLRecentMediaModel`.
    pub fn new(media_lib: Arc<dyn MediaLibraryBackend>) -> Self {
        Self {
            media_lib,
            reset_count: AtomicU64::new(0),
            base_reset_count: AtomicU64::new(0),
        }
    }

    /// Ports `MLRecentMediaModel::roleNames`.
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        let mut hash = Self::base_role_names();
        hash.insert(MLRecentMediaRole::RecentMediaUrl as i32, "url");
        hash
    }

    /// Base `MLMediaModel::roleNames` mapping.
    fn base_role_names() -> HashMap<i32, &'static str> {
        let mut hash = HashMap::with_capacity(15);
        hash.insert(MLMediaRole::MediaId as i32, "id");
        hash.insert(MLMediaRole::MediaTitle as i32, "title");
        hash.insert(MLMediaRole::MediaTitleFirstSymbol as i32, "title_first_symbol");
        hash.insert(MLMediaRole::MediaFilename as i32, "fileName");
        hash.insert(MLMediaRole::MediaSmallCover as i32, "small_cover");
        hash.insert(MLMediaRole::MediaDuration as i32, "duration");
        hash.insert(MLMediaRole::MediaMrl as i32, "mrl");
        hash.insert(MLMediaRole::MediaIsVideo as i32, "isVideo");
        hash.insert(MLMediaRole::MediaIsFavorite as i32, "isFavorite");
        hash.insert(MLMediaRole::MediaIsLocal as i32, "isLocal");
        hash.insert(MLMediaRole::MediaProgress as i32, "progress");
        hash.insert(MLMediaRole::MediaPlaycount as i32, "playcount");
        hash.insert(MLMediaRole::MediaLastPlayedDate as i32, "last_played_date");
        hash.insert(MLMediaRole::MediaIsDeletableFile as i32, "isDeletableFile");
        hash
    }

    /// Ports `MLRecentMediaModel::itemRoleData`.
    pub fn item_role_data(&self, item: Option<&MLItem>, role: i32) -> VlcValue {
        let Some(item) = item else {
            return VlcValue::Void;
        };
        let media = item.as_media();

        if role == QT_DISPLAY_ROLE || role == MLRecentMediaRole::RecentMediaUrl as i32 {
            return VlcValue::String(format_recent_media_url(media.mrl()));
        }

        Self::base_item_role_data(media, role)
    }

    /// Base `MLMediaModel::itemRoleData` delegation.
    fn base_item_role_data(media: &MLMedia, role: i32) -> VlcValue {
        if role == MLMediaRole::MediaId as i32 {
            VlcValue::Int(media.id.id)
        } else if role == MLMediaRole::MediaTitle as i32 {
            VlcValue::String(media.title.clone())
        } else if role == MLMediaRole::MediaTitleFirstSymbol as i32 {
            VlcValue::String(media.first_symbol())
        } else if role == MLMediaRole::MediaFilename as i32 {
            VlcValue::String(media.file_name.clone())
        } else if role == MLMediaRole::MediaSmallCover as i32 {
            VlcValue::String(media.small_cover.clone())
        } else if role == MLMediaRole::MediaDuration as i32 {
            VlcValue::Int(media.duration)
        } else if role == MLMediaRole::MediaMrl as i32 {
            VlcValue::String(media.mrl.clone())
        } else if role == MLMediaRole::MediaIsVideo as i32 {
            VlcValue::Bool(media.is_video())
        } else if role == MLMediaRole::MediaIsFavorite as i32 {
            VlcValue::Bool(media.is_favorite)
        } else if role == MLMediaRole::MediaIsLocal as i32 {
            VlcValue::Bool(media.is_local)
        } else if role == MLMediaRole::MediaProgress as i32 {
            VlcValue::Float(media.progress)
        } else if role == MLMediaRole::MediaPlaycount as i32 {
            VlcValue::Int(i64::from(media.playcount))
        } else if role == MLMediaRole::MediaLastPlayedDate as i32 {
            VlcValue::Int(media.last_played_date)
        } else if role == MLMediaRole::MediaIsDeletableFile as i32 {
            VlcValue::Bool(media.is_deletable_file)
        } else {
            VlcValue::Void
        }
    }

    /// Ports `MLRecentMediaModel::clearHistory`.
    pub fn clear_history(&self) -> VlcResult<()> {
        self.media_lib.clear_history(MlHistoryType::Global)
    }

    /// Ports `MLRecentMediaModel::onVlcMlEvent`.
    pub fn on_vlc_ml_event(&self, event: &MLEvent) {
        match event.event_type {
            MlEventType::HistoryChanged => {
                self.reset_count.fetch_add(1, Ordering::Relaxed);
            }
            _ => {
                // Delegate to MLBaseModel::onVlcMlEvent(event)
                self.base_reset_count.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    /// Ports `MLRecentMediaModel::createMLLoader`.
    pub fn create_ml_loader(&self) -> MLListCacheLoader {
        MLListCacheLoader::new(Arc::clone(&self.media_lib), MLRecentMediaLoader::new())
    }

    /// Returns the number of `resetRequested` emissions triggered by `VLC_ML_EVENT_HISTORY_CHANGED`.
    pub fn reset_requested_count(&self) -> u64 {
        self.reset_count.load(Ordering::Relaxed)
    }

    /// Returns the number of events delegated to `MLBaseModel::onVlcMlEvent`.
    pub fn base_event_count(&self) -> u64 {
        self.base_reset_count.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_library() -> Arc<InMemoryMediaLibrary> {
        let ml = Arc::new(InMemoryMediaLibrary::new());
        ml.insert_history_media(
            MLMediaRecord {
                id: 101,
                media_type: MlMediaType::Video,
                title: "Big Buck Bunny".to_string(),
                file_name: "Big Buck Bunny.mp4".to_string(),
                mrl: "file:///C:/Videos/Big%20Buck%20Bunny.mp4".to_string(),
                duration: vlc_tick_from_sec(596),
                is_local: true,
                playcount: 3,
                ..Default::default()
            },
            MlHistoryType::Global,
        );
        ml.insert_history_media(
            MLMediaRecord {
                id: 102,
                media_type: MlMediaType::Audio,
                title: "Nocturne".to_string(),
                file_name: "Nocturne.flac".to_string(),
                mrl: "http://alice:s3cr3t@media.example.com:8080/Nocturne%20Op9.flac".to_string(),
                duration: vlc_tick_from_ms(245_000),
                is_favorite: true,
                playcount: 1,
                ..Default::default()
            },
            MlHistoryType::Global,
        );
        ml
    }

    #[test]
    fn role_names_and_item_role_data_url_formatting() {
        let ml = sample_library();
        let model = MLRecentMediaModel::new(ml.clone());

        let roles = model.role_names();
        assert_eq!(
            roles.get(&(MLRecentMediaRole::RecentMediaUrl as i32)),
            Some(&"url")
        );
        assert_eq!(roles.get(&(MLMediaRole::MediaTitle as i32)), Some(&"title"));
        assert_eq!(model.item_role_data(None, QT_DISPLAY_ROLE), VlcValue::Void);

        let loader = model.create_ml_loader();
        let items = loader.load(&MLQueryParams::default());
        assert_eq!(items.len(), 2);

        assert_eq!(
            model.item_role_data(Some(&items[0]), QT_DISPLAY_ROLE),
            VlcValue::String("C:/Videos/Big Buck Bunny.mp4".to_string())
        );
        assert_eq!(
            model.item_role_data(Some(&items[1]), MLRecentMediaRole::RecentMediaUrl as i32),
            VlcValue::String("http://alice@media.example.com:8080/Nocturne Op9.flac".to_string())
        );
        assert_eq!(
            model.item_role_data(Some(&items[1]), MLMediaRole::MediaTitle as i32),
            VlcValue::String("Nocturne".to_string())
        );
        assert_eq!(
            model.item_role_data(Some(&items[1]), MLMediaRole::MediaIsVideo as i32),
            VlcValue::Bool(false)
        );
    }

    #[test]
    fn loader_count_load_and_load_item_by_id() {
        let ml = sample_library();
        let model = MLRecentMediaModel::new(ml);
        let loader = model.create_ml_loader();
        let params = MLQueryParams::default();

        assert_eq!(loader.count(&params), 2);
        let items = loader.load(&params);
        assert!(items[0].is_video());
        assert!(items[1].is_audio());

        let by_id = loader
            .load_item_by_id(MLItemId::new(102, MlParentType::Unknown))
            .expect("valid parent type");
        assert!(matches!(by_id, Some(MLItem::Audio(_))));

        let missing = loader
            .load_item_by_id(MLItemId::new(999, MlParentType::Unknown))
            .expect("valid parent type");
        assert!(missing.is_none());

        let bad_parent = loader.load_item_by_id(MLItemId::new(101, MlParentType::Album));
        assert!(matches!(bad_parent, Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn clear_history_and_event_handling() {
        let ml = sample_library();
        let model = MLRecentMediaModel::new(ml);
        let loader = model.create_ml_loader();
        let params = MLQueryParams::default();

        assert_eq!(loader.count(&params), 2);
        model.clear_history().expect("clear global history");
        assert_eq!(loader.count(&params), 0);

        model.on_vlc_ml_event(&MLEvent::new(MlEventType::HistoryChanged, 0));
        assert_eq!(model.reset_requested_count(), 1);
        assert_eq!(model.base_event_count(), 0);

        model.on_vlc_ml_event(&MLEvent::new(MlEventType::MediaUpdated, 101));
        assert_eq!(model.reset_requested_count(), 1);
        assert_eq!(model.base_event_count(), 1);
    }

    #[test]
    fn url_formatting_edge_cases() {
        assert_eq!(format_recent_media_url(""), "");
        assert_eq!(
            format_recent_media_url("file:///home/vlc/Caf%C3%A9%20Mix.mp3"),
            "/home/vlc/Café Mix.mp3"
        );
        assert_eq!(
            format_recent_media_url("file://localhost/tmp/clip%231.webm"),
            "/tmp/clip#1.webm"
        );
        assert_eq!(
            format_recent_media_url("rtsp://:hidden@10.0.0.5/live"),
            "rtsp://10.0.0.5/live"
        );
    }
}
