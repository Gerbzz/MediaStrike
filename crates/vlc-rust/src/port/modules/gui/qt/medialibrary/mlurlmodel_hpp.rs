//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlurlmodel.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/medialibrary/mlurlmodel.hpp` (paired with `mlurlmodel.cpp`)
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Declares `MlUrl` (upstream `MLUrl`) and `MlUrlModel` (upstream `MLUrlModel`),
//! the Qt/QML model exposing network stream URL history items from VLC's
//! medialibrary, along with `MlUrlLoader` (`MLUrlModel::Loader`).

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Base numeric offset for custom Qt item data roles (`Qt::UserRole == 0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Sentinel invalid medialibrary item ID (`INVALID_MLITEMID_ID`).
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Data roles exposed by [`MlUrlModel`] (`MLUrlModel::Roles`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum UrlRole {
    UrlId = QT_USER_ROLE + 1,
    UrlUrl = QT_USER_ROLE + 2,
    UrlLastPlayedDate = QT_USER_ROLE + 3,
    UrlIsDeletable = QT_USER_ROLE + 4,
}

impl UrlRole {
    /// All URL roles in upstream declaration order.
    pub const ALL: [Self; 4] = [
        Self::UrlId,
        Self::UrlUrl,
        Self::UrlLastPlayedDate,
        Self::UrlIsDeletable,
    ];

    /// Converts a raw integer role identifier to a [`UrlRole`].
    pub const fn from_i32(role: i32) -> Option<Self> {
        match role {
            x if x == Self::UrlId as i32 => Some(Self::UrlId),
            x if x == Self::UrlUrl as i32 => Some(Self::UrlUrl),
            x if x == Self::UrlLastPlayedDate as i32 => Some(Self::UrlLastPlayedDate),
            x if x == Self::UrlIsDeletable as i32 => Some(Self::UrlIsDeletable),
            _ => None,
        }
    }

    /// Returns the QML role name string corresponding to `MLUrlModel::roleNames()`.
    pub const fn role_name(self) -> &'static str {
        match self {
            Self::UrlId => "id",
            Self::UrlUrl => "url",
            Self::UrlLastPlayedDate => "last_played_date",
            Self::UrlIsDeletable => "isDeletable",
        }
    }
}

/// Media-library parent entity category (`vlc_ml_parent_type`).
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

/// Strongly typed media-library item identifier (`MLItemId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MlItemId {
    pub id: i64,
    pub parent_type: MlParentType,
}

impl MlItemId {
    pub const fn new(id: i64, parent_type: MlParentType) -> Self {
        Self { id, parent_type }
    }

    pub const fn is_valid(self) -> bool {
        self.id != INVALID_MLITEMID_ID
    }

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

/// Media-library sorting criteria (`vlc_ml_sorting_criteria_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlSortingCriteria {
    #[default]
    Default,
    Alpha,
    Duration,
    InsertionDate,
    LastModificationDate,
    ReleaseDate,
    FileSize,
    Artist,
    PlayCount,
    Album,
    Filename,
    TrackNumber,
}

/// History scope (`vlc_ml_history_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlHistoryType {
    Global,
    Local,
    #[default]
    Network,
}

/// Query parameters passed to media-library list/count calls (`vlc_ml_query_params_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlQueryParams {
    pub search_pattern: Option<String>,
    pub sort: MlSortingCriteria,
    pub desc: bool,
    pub favorite_only: bool,
    pub offset: u32,
    pub limit: u32,
}

/// Media file entry (`vlc_ml_file_t` projection).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlMediaFile {
    pub mrl: String,
}

/// Media record snapshot (`vlc_ml_media_t` projection used by `MLUrl`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlMediaData {
    pub id: i64,
    pub files: Vec<MlMediaFile>,
    /// Last played timestamp as Unix epoch seconds (`i_last_played_date`).
    pub last_played_date: i64,
    /// Optional pre-formatted display string for `last_played_date`.
    pub last_played_date_formatted: Option<String>,
}

/// Formats non-negative Unix epoch seconds as UTC `YYYY-MM-DD HH:MM:SS`.
fn format_epoch_utc(secs: i64) -> String {
    if secs <= 0 {
        return String::new();
    }
    let days = secs.div_euclid(86_400);
    let sod = secs.rem_euclid(86_400);
    let hour = sod / 3_600;
    let minute = (sod % 3_600) / 60;
    let second = sod % 60;

    // Howard Hinnant's civil-from-days algorithm.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    let year = y + if month <= 2 { 1 } else { 0 };

    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}")
}

/// Pure-Rust representation of `MLUrl` (`MLUrl : public MLItem`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlUrl {
    m_id: MlItemId,
    m_url: String,
    m_last_played_date: String,
}

impl MlUrl {
    /// Constructs an [`MlUrl`] from explicit fields.
    pub fn new(
        id: MlItemId,
        url: impl Into<String>,
        last_played_date: impl Into<String>,
    ) -> Self {
        Self {
            m_id: id,
            m_url: url.into(),
            m_last_played_date: last_played_date.into(),
        }
    }

    /// Constructs an [`MlUrl`] from a `vlc_ml_media_t` snapshot (`MLUrl(const vlc_ml_media_t*)`).
    pub fn from_media(data: &MlMediaData) -> Self {
        let url = data
            .files
            .first()
            .map(|f| f.mrl.clone())
            .unwrap_or_default();
        let last_played_date = data
            .last_played_date_formatted
            .clone()
            .unwrap_or_else(|| format_epoch_utc(data.last_played_date));
        Self {
            m_id: MlItemId::new(data.id, MlParentType::Unknown),
            m_url: url,
            m_last_played_date: last_played_date,
        }
    }

    /// Returns the item identifier (`MLItem::getId`).
    pub const fn id(&self) -> MlItemId {
        self.m_id
    }

    /// Returns the URL/MRL string (`MLUrl::getUrl`).
    pub fn url(&self) -> &str {
        &self.m_url
    }

    /// Returns the formatted last-played date string (`MLUrl::getLastPlayedDate`).
    pub fn last_played_date(&self) -> &str {
        &self.m_last_played_date
    }
}

/// Role data returned by [`MlUrlModel::item_role_data`] (`QVariant` projection).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum UrlRoleValue {
    ItemId(MlItemId),
    Text(String),
    Bool(bool),
}

impl UrlRoleValue {
    /// Converts into [`VlcValue`] for generic VLC bindings.
    pub fn to_vlc_value(&self) -> VlcValue {
        match self {
            Self::ItemId(id) => VlcValue::Int(id.id),
            Self::Text(s) => VlcValue::String(s.clone()),
            Self::Bool(b) => VlcValue::Bool(*b),
        }
    }
}

/// Media-library event payload (`MLEvent` / `vlc_ml_event_t` subset handled by `MLUrlModel`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MlEvent {
    MediaUpdated { entity_id: i64 },
    HistoryChanged,
    Other(u32),
}

/// Action requested in response to an [`MlEvent`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MlEventOutcome {
    ResetRequested,
    DelegateToBase,
}

/// Media-library backend contract required by [`MlUrlModel`] and [`MlUrlLoader`].
pub trait MlUrlDataSource {
    fn count_history(&self, query: &MlQueryParams, history_type: MlHistoryType) -> VlcResult<usize>;
    fn list_history(
        &self,
        query: &MlQueryParams,
        history_type: MlHistoryType,
    ) -> VlcResult<Vec<MlMediaData>>;
    fn get_media(&self, media_id: i64) -> VlcResult<Option<MlMediaData>>;
    fn get_media_by_mrl(&self, mrl: &str) -> VlcResult<Option<MlMediaData>>;
    fn new_stream(&mut self, mrl: &str) -> VlcResult<MlMediaData>;
    fn remove_stream(&mut self, media_id: i64) -> VlcResult<()>;
}

/// Cache-loader operations contract (`MLListCacheLoader::MLOp`).
pub trait MlUrlLoaderOp {
    fn count(&self, query: &MlQueryParams) -> VlcResult<usize>;
    fn load(&self, query: &MlQueryParams) -> VlcResult<Vec<MlUrl>>;
    fn load_item_by_id(&self, item_id: MlItemId) -> VlcResult<Option<MlUrl>>;
}

/// Concrete URL history cache-loader (`MLUrlModel::Loader`).
#[derive(Debug, Clone)]
pub struct MlUrlLoader<S> {
    pub parent: MlItemId,
    pub search_pattern: Option<String>,
    pub sort: MlSortingCriteria,
    pub sort_desc: bool,
    pub favorite_only: bool,
    source: S,
}

impl<S> MlUrlLoader<S> {
    pub fn new(
        parent: MlItemId,
        search_pattern: Option<String>,
        sort: MlSortingCriteria,
        sort_desc: bool,
        favorite_only: bool,
        source: S,
    ) -> Self {
        Self {
            parent,
            search_pattern,
            sort,
            sort_desc,
            favorite_only,
            source,
        }
    }

    /// Builds [`MlQueryParams`] for a paginated slice (`MLOp::getQueryParams`).
    pub fn query_params(&self, offset: u32, limit: u32) -> MlQueryParams {
        MlQueryParams {
            search_pattern: self.search_pattern.clone(),
            sort: self.sort,
            desc: self.sort_desc,
            favorite_only: self.favorite_only,
            offset,
            limit,
        }
    }

    pub fn source(&self) -> &S {
        &self.source
    }
}

impl<S: MlUrlDataSource> MlUrlLoaderOp for MlUrlLoader<S> {
    fn count(&self, query: &MlQueryParams) -> VlcResult<usize> {
        self.source.count_history(query, MlHistoryType::Network)
    }

    fn load(&self, query: &MlQueryParams) -> VlcResult<Vec<MlUrl>> {
        let list = self.source.list_history(query, MlHistoryType::Network)?;
        Ok(list.iter().map(MlUrl::from_media).collect())
    }

    fn load_item_by_id(&self, item_id: MlItemId) -> VlcResult<Option<MlUrl>> {
        if item_id.parent_type != MlParentType::Unknown {
            return Err(VlcError::InvalidArg(format!(
                "expected MlParentType::Unknown, got {:?}",
                item_id.parent_type
            )));
        }
        Ok(self.source.get_media(item_id.id)?.as_ref().map(MlUrl::from_media))
    }
}

/// Pure-Rust port of `MLUrlModel` (`modules/gui/qt/medialibrary/mlurlmodel.hpp`).
#[derive(Debug, Clone, Default)]
pub struct MlUrlModel {
    pub parent: MlItemId,
    pub favorite_only: bool,
    pub sorting_criteria: MlSortingCriteria,
    pub sort_desc: bool,
    pub search_pattern: Option<String>,
    pub needs_reset: bool,
    cache: Vec<MlUrl>,
    played_items: Vec<MlItemId>,
}

impl MlUrlModel {
    /// Creates an empty [`MlUrlModel`] (`MLUrlModel::MLUrlModel`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the role-id to role-name mapping (`MLUrlModel::roleNames`).
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        UrlRole::ALL
            .iter()
            .map(|&role| (role as i32, role.role_name()))
            .collect()
    }

    /// Extracts role data for an [`MlUrl`] item (`MLUrlModel::itemRoleData`).
    pub fn item_role_data(&self, item: &MlUrl, role: i32) -> Option<UrlRoleValue> {
        match UrlRole::from_i32(role)? {
            UrlRole::UrlId => Some(UrlRoleValue::ItemId(item.id())),
            UrlRole::UrlUrl => Some(UrlRoleValue::Text(item.url().to_string())),
            UrlRole::UrlLastPlayedDate => {
                Some(UrlRoleValue::Text(item.last_played_date().to_string()))
            }
            UrlRole::UrlIsDeletable => Some(UrlRoleValue::Bool(true)),
        }
    }

    /// Resolves or creates a network stream for `url`, queues playback, and requests model reset
    /// (`MLUrlModel::addAndPlay`).
    pub fn add_and_play<S: MlUrlDataSource>(
        &mut self,
        source: &mut S,
        url: &str,
    ) -> VlcResult<MlItemId> {
        if url.is_empty() {
            return Err(VlcError::InvalidArg("url must not be empty".to_string()));
        }
        let media = match source.get_media_by_mrl(url)? {
            Some(existing) => existing,
            None => source.new_stream(url)?,
        };
        let item_id = MlItemId::new(media.id, MlParentType::Unknown);
        self.played_items.push(item_id);
        self.needs_reset = true;
        Ok(item_id)
    }

    /// Deletes a stream from the medialibrary and requests model reset (`MLUrlModel::deleteStream`).
    pub fn delete_stream<S: MlUrlDataSource>(
        &mut self,
        source: &mut S,
        item_id: MlItemId,
    ) -> VlcResult<()> {
        if !item_id.is_valid() {
            return Err(VlcError::InvalidArg("item_id must be non-zero".to_string()));
        }
        source.remove_stream(item_id.id)?;
        self.cache.retain(|item| item.id().id != item_id.id);
        self.needs_reset = true;
        Ok(())
    }

    /// Handles a media-library event (`MLUrlModel::onVlcMlEvent`).
    pub fn on_vlc_ml_event(&mut self, event: &MlEvent) -> MlEventOutcome {
        match *event {
            MlEvent::MediaUpdated { .. } | MlEvent::HistoryChanged => {
                self.needs_reset = true;
                MlEventOutcome::ResetRequested
            }
            MlEvent::Other(_) => MlEventOutcome::DelegateToBase,
        }
    }

    /// Creates a cache loader bound to this model's current filter/sort state
    /// (`MLUrlModel::createMLLoader`).
    pub fn create_ml_loader<S>(&self, source: S) -> MlUrlLoader<S> {
        MlUrlLoader::new(
            self.parent,
            self.search_pattern.clone(),
            self.sorting_criteria,
            self.sort_desc,
            self.favorite_only,
            source,
        )
    }

    /// Replaces cached URL items and clears `needs_reset`.
    pub fn set_cache(&mut self, items: Vec<MlUrl>) {
        self.cache = items;
        self.needs_reset = false;
    }

    /// Returns cached URL items.
    pub fn items(&self) -> &[MlUrl] {
        &self.cache
    }

    /// Returns a cached item by row index.
    pub fn get(&self, index: usize) -> Option<&MlUrl> {
        self.cache.get(index)
    }

    /// Returns the number of cached items.
    pub fn len(&self) -> usize {
        self.cache.len()
    }

    /// Returns `true` if no items are cached.
    pub fn is_empty(&self) -> bool {
        self.cache.is_empty()
    }

    /// Returns item IDs queued via [`Self::add_and_play`].
    pub fn played_items(&self) -> &[MlItemId] {
        &self.played_items
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockUrlSource {
        streams: Vec<MlMediaData>,
        next_id: i64,
    }

    impl MockUrlSource {
        fn new(initial: Vec<MlMediaData>) -> Self {
            let max_id = initial.iter().map(|m| m.id).max().unwrap_or(0);
            Self {
                streams: initial,
                next_id: max_id + 1,
            }
        }
    }

    impl MlUrlDataSource for MockUrlSource {
        fn count_history(
            &self,
            _query: &MlQueryParams,
            history_type: MlHistoryType,
        ) -> VlcResult<usize> {
            if history_type != MlHistoryType::Network {
                return Ok(0);
            }
            Ok(self.streams.len())
        }

        fn list_history(
            &self,
            query: &MlQueryParams,
            history_type: MlHistoryType,
        ) -> VlcResult<Vec<MlMediaData>> {
            if history_type != MlHistoryType::Network {
                return Ok(Vec::new());
            }
            let start = usize::min(query.offset as usize, self.streams.len());
            let end = if query.limit == 0 {
                self.streams.len()
            } else {
                usize::min(start.saturating_add(query.limit as usize), self.streams.len())
            };
            Ok(self.streams[start..end].to_vec())
        }

        fn get_media(&self, media_id: i64) -> VlcResult<Option<MlMediaData>> {
            Ok(self.streams.iter().find(|m| m.id == media_id).cloned())
        }

        fn get_media_by_mrl(&self, mrl: &str) -> VlcResult<Option<MlMediaData>> {
            Ok(self
                .streams
                .iter()
                .find(|m| m.files.iter().any(|f| f.mrl == mrl))
                .cloned())
        }

        fn new_stream(&mut self, mrl: &str) -> VlcResult<MlMediaData> {
            let id = self.next_id;
            self.next_id += 1;
            let media = MlMediaData {
                id,
                files: vec![MlMediaFile {
                    mrl: mrl.to_string(),
                }],
                last_played_date: 1_700_000_000,
                last_played_date_formatted: None,
            };
            self.streams.push(media.clone());
            Ok(media)
        }

        fn remove_stream(&mut self, media_id: i64) -> VlcResult<()> {
            self.streams.retain(|m| m.id != media_id);
            Ok(())
        }
    }

    #[test]
    fn role_names_and_item_role_data() {
        let model = MlUrlModel::new();
        let names = model.role_names();
        assert_eq!(names.len(), 4);
        assert_eq!(names.get(&(UrlRole::UrlId as i32)), Some(&"id"));
        assert_eq!(names.get(&(UrlRole::UrlUrl as i32)), Some(&"url"));
        assert_eq!(
            names.get(&(UrlRole::UrlLastPlayedDate as i32)),
            Some(&"last_played_date")
        );
        assert_eq!(
            names.get(&(UrlRole::UrlIsDeletable as i32)),
            Some(&"isDeletable")
        );

        let media = MlMediaData {
            id: 42,
            files: vec![MlMediaFile {
                mrl: "https://example.org/live.m3u8".to_string(),
            }],
            last_played_date: 1_700_000_000,
            last_played_date_formatted: None,
        };
        let item = MlUrl::from_media(&media);
        assert_eq!(item.last_played_date(), "2023-11-14 22:13:20");

        assert_eq!(
            model.item_role_data(&item, UrlRole::UrlId as i32),
            Some(UrlRoleValue::ItemId(MlItemId::new(42, MlParentType::Unknown)))
        );
        assert_eq!(
            model.item_role_data(&item, UrlRole::UrlUrl as i32),
            Some(UrlRoleValue::Text(
                "https://example.org/live.m3u8".to_string()
            ))
        );
        assert_eq!(
            model.item_role_data(&item, UrlRole::UrlIsDeletable as i32),
            Some(UrlRoleValue::Bool(true))
        );
        assert_eq!(model.item_role_data(&item, -1), None);
    }

    #[test]
    fn add_and_play_and_delete_stream_update_state() {
        let mut model = MlUrlModel::new();
        let mut source = MockUrlSource::new(vec![MlMediaData {
            id: 10,
            files: vec![MlMediaFile {
                mrl: "rtsp://cam.local/stream".to_string(),
            }],
            last_played_date: 0,
            last_played_date_formatted: Some("Today".to_string()),
        }]);

        let existing_id = model
            .add_and_play(&mut source, "rtsp://cam.local/stream")
            .unwrap();
        assert_eq!(existing_id, MlItemId::new(10, MlParentType::Unknown));
        assert!(model.needs_reset);

        let created_id = model
            .add_and_play(&mut source, "https://streams.test/radio.ogg")
            .unwrap();
        assert_eq!(created_id, MlItemId::new(11, MlParentType::Unknown));
        assert_eq!(model.played_items().len(), 2);

        model.set_cache(vec![
            MlUrl::from_media(&source.streams[0]),
            MlUrl::from_media(&source.streams[1]),
        ]);
        assert!(!model.needs_reset);
        assert_eq!(model.len(), 2);

        model.delete_stream(&mut source, existing_id).unwrap();
        assert!(model.needs_reset);
        assert_eq!(model.len(), 1);
        assert_eq!(model.get(0).map(|u| u.id()), Some(created_id));
        assert!(model.add_and_play(&mut source, "").is_err());
    }

    #[test]
    fn ml_events_and_loader_queries() {
        let mut model = MlUrlModel::new();
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::MediaUpdated { entity_id: 5 }),
            MlEventOutcome::ResetRequested
        );
        assert!(model.needs_reset);

        model.needs_reset = false;
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::HistoryChanged),
            MlEventOutcome::ResetRequested
        );
        assert!(model.needs_reset);

        model.needs_reset = false;
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::Other(99)),
            MlEventOutcome::DelegateToBase
        );
        assert!(!model.needs_reset);

        let source = MockUrlSource::new(vec![MlMediaData {
            id: 7,
            files: vec![MlMediaFile {
                mrl: "http://example.com/a.mp4".to_string(),
            }],
            last_played_date: 0,
            last_played_date_formatted: None,
        }]);
        let loader = model.create_ml_loader(source);
        let qp = loader.query_params(0, 10);
        assert_eq!(loader.count(&qp).unwrap(), 1);
        assert_eq!(loader.load(&qp).unwrap().len(), 1);
        assert_eq!(
            loader
                .load_item_by_id(MlItemId::new(7, MlParentType::Unknown))
                .unwrap()
                .map(|u| u.url().to_string()),
            Some("http://example.com/a.mp4".to_string())
        );
        assert!(
            loader
                .load_item_by_id(MlItemId::new(7, MlParentType::Album))
                .is_err()
        );
    }
}
