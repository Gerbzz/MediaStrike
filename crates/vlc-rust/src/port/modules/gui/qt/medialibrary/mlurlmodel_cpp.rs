//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlurlmodel.cpp`
//! (with declarations from `modules/gui/qt/medialibrary/mlurlmodel.hpp`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/medialibrary/mlurlmodel.cpp`
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with VLC / MediaStrike LGPL-2.1-or-later / GPL-2.0-or-later)

use std::collections::HashMap;

use crate::prelude::*;

/// Qt `Qt::UserRole` base offset (`0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Numeric role constant for `MLUrlModel::URL_ID` (`Qt::UserRole + 1`).
pub const URL_ID: i32 = QT_USER_ROLE + 1;
/// Numeric role constant for `MLUrlModel::URL_URL`.
pub const URL_URL: i32 = QT_USER_ROLE + 2;
/// Numeric role constant for `MLUrlModel::URL_LAST_PLAYED_DATE`.
pub const URL_LAST_PLAYED_DATE: i32 = QT_USER_ROLE + 3;
/// Numeric role constant for `MLUrlModel::URL_IS_DELETABLE`.
pub const URL_IS_DELETABLE: i32 = QT_USER_ROLE + 4;

/// Role identifiers exposed by `MLUrlModel` to QML (`MLUrlModel::Roles`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum UrlRole {
    Id = URL_ID,
    Url = URL_URL,
    LastPlayedDate = URL_LAST_PLAYED_DATE,
    IsDeletable = URL_IS_DELETABLE,
}

impl UrlRole {
    /// Converts a raw integer role code into a [`UrlRole`].
    pub const fn from_raw(role: i32) -> Option<Self> {
        match role {
            URL_ID => Some(Self::Id),
            URL_URL => Some(Self::Url),
            URL_LAST_PLAYED_DATE => Some(Self::LastPlayedDate),
            URL_IS_DELETABLE => Some(Self::IsDeletable),
            _ => None,
        }
    }

    /// Returns the QML role name associated with this role.
    pub const fn role_name(self) -> &'static str {
        match self {
            Self::Id => "id",
            Self::Url => "url",
            Self::LastPlayedDate => "last_played_date",
            Self::IsDeletable => "isDeletable",
        }
    }
}

/// Parent category for [`MlItemId`] (`vlc_ml_parent_type`).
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

/// Unique identifier for a medialibrary item (`MLItemId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MlItemId {
    pub id: i64,
    pub parent_type: MlParentType,
}

impl MlItemId {
    /// Creates a new medialibrary item identifier.
    pub const fn new(id: i64, parent_type: MlParentType) -> Self {
        Self { id, parent_type }
    }

    /// Returns `true` when the item carries a positive database id.
    pub const fn is_valid(self) -> bool {
        self.id > 0
    }
}

/// History scope selector (`vlc_ml_history_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MlHistoryType {
    Global,
    Local,
    Network,
}

/// Medialibrary event kind (`vlc_ml_event_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MlEventType {
    MediaAdded,
    MediaUpdated,
    MediaDeleted,
    HistoryChanged,
    Other(u32),
}

/// Medialibrary notification event (`MLEvent`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MlEvent {
    pub event_type: MlEventType,
}

/// File entry attached to a medialibrary media (`vlc_ml_file_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlFile {
    pub mrl: String,
}

/// Medialibrary media descriptor (`vlc_ml_media_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlMedia {
    pub id: i64,
    pub files: Vec<MlFile>,
    pub last_played_date: i64,
    pub is_network_stream: bool,
}

/// Query parameters passed to medialibrary list/count calls (`vlc_ml_query_params_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlQueryParams {
    pub nb_results: Option<usize>,
    pub offset: usize,
    pub desc: bool,
    pub pattern: Option<String>,
}

/// Typed role value returned by [`MlUrlModel::item_role_data`] (mirrors `QVariant`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MlRoleValue {
    None,
    ItemId(MlItemId),
    String(String),
    Bool(bool),
}

impl MlRoleValue {
    /// Returns `true` if no role value was produced.
    pub const fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }

    /// Converts scalar variants into [`VlcValue`].
    pub fn to_vlc_value(&self) -> VlcValue {
        match self {
            Self::None => VlcValue::Void,
            Self::ItemId(id) => VlcValue::Int(id.id),
            Self::String(s) => VlcValue::String(s.clone()),
            Self::Bool(b) => VlcValue::Bool(*b),
        }
    }
}

/// Medialibrary backend abstraction mirroring `vlc_medialibrary_t` and `MediaLib`.
pub trait MediaLibraryBackend {
    /// Mirrors `vlc_ml_get_media_by_mrl`.
    fn get_media_by_mrl(&self, mrl: &str) -> Option<MlMedia>;

    /// Mirrors `vlc_ml_new_stream`.
    fn new_stream(&mut self, mrl: &str) -> VlcResult<MlMedia>;

    /// Mirrors `vlc_ml_remove_stream`.
    fn remove_stream(&mut self, id: i64) -> VlcResult<()>;

    /// Mirrors `vlc_ml_get_media`.
    fn get_media(&self, id: i64) -> Option<MlMedia>;

    /// Mirrors `vlc_ml_count_history`.
    fn count_history(&self, query_params: &MlQueryParams, history_type: MlHistoryType) -> usize;

    /// Mirrors `vlc_ml_list_history`.
    fn list_history(
        &self,
        query_params: &MlQueryParams,
        history_type: MlHistoryType,
    ) -> Vec<MlMedia>;

    /// Mirrors `MediaLib::addAndPlay(const MLItemId&)`.
    fn add_and_play_item(&mut self, item_id: MlItemId) -> VlcResult<()>;
}

/// In-memory reference implementation of [`MediaLibraryBackend`] for stream URLs and network history.
#[derive(Debug, Clone, Default)]
pub struct InMemoryMediaLibrary {
    next_id: i64,
    current_epoch_secs: i64,
    media: Vec<MlMedia>,
    played_items: Vec<MlItemId>,
}

impl InMemoryMediaLibrary {
    /// Creates an empty in-memory medialibrary with a fixed starting timestamp.
    pub fn new(current_epoch_secs: i64) -> Self {
        Self {
            next_id: 1,
            current_epoch_secs,
            media: Vec::new(),
            played_items: Vec::new(),
        }
    }

    /// Updates the timestamp applied when streams are created or played.
    pub fn set_current_epoch_secs(&mut self, secs: i64) {
        self.current_epoch_secs = secs;
    }

    /// Returns the sequence of [`MlItemId`]s queued via `add_and_play_item`.
    pub fn played_items(&self) -> &[MlItemId] {
        &self.played_items
    }

    /// Inserts an existing media entry directly (useful for fixtures and tests).
    pub fn insert_media(&mut self, mut entry: MlMedia) -> i64 {
        if entry.id <= 0 {
            entry.id = self.next_id;
            self.next_id += 1;
        } else if entry.id >= self.next_id {
            self.next_id = entry.id + 1;
        }
        let id = entry.id;
        self.media.push(entry);
        id
    }

    fn filtered_history(
        &self,
        query_params: &MlQueryParams,
        history_type: MlHistoryType,
    ) -> Vec<MlMedia> {
        let mut items: Vec<MlMedia> = self
            .media
            .iter()
            .filter(|m| {
                let matches_type = match history_type {
                    MlHistoryType::Network => m.is_network_stream,
                    MlHistoryType::Local => !m.is_network_stream,
                    MlHistoryType::Global => true,
                };
                if !matches_type {
                    return false;
                }
                match &query_params.pattern {
                    Some(pat) if !pat.is_empty() => m
                        .files
                        .iter()
                        .any(|f| f.mrl.to_lowercase().contains(&pat.to_lowercase())),
                    _ => true,
                }
            })
            .cloned()
            .collect();

        if query_params.desc {
            items.sort_by(|a, b| {
                b.last_played_date
                    .cmp(&a.last_played_date)
                    .then_with(|| b.id.cmp(&a.id))
            });
        } else {
            items.sort_by(|a, b| {
                a.last_played_date
                    .cmp(&b.last_played_date)
                    .then_with(|| a.id.cmp(&b.id))
            });
        }
        items
    }
}

impl MediaLibraryBackend for InMemoryMediaLibrary {
    fn get_media_by_mrl(&self, mrl: &str) -> Option<MlMedia> {
        self.media
            .iter()
            .find(|m| m.files.iter().any(|f| f.mrl == mrl))
            .cloned()
    }

    fn new_stream(&mut self, mrl: &str) -> VlcResult<MlMedia> {
        if mrl.trim().is_empty() {
            return Err(VlcError::InvalidArg("stream MRL must not be empty".to_owned()));
        }
        let id = self.next_id;
        self.next_id += 1;
        let entry = MlMedia {
            id,
            files: vec![MlFile {
                mrl: mrl.to_owned(),
            }],
            last_played_date: self.current_epoch_secs,
            is_network_stream: true,
        };
        self.media.push(entry.clone());
        Ok(entry)
    }

    fn remove_stream(&mut self, id: i64) -> VlcResult<()> {
        let before = self.media.len();
        self.media.retain(|m| m.id != id);
        if self.media.len() == before {
            return Err(VlcError::NotFound(format!("stream id {id} not found")));
        }
        Ok(())
    }

    fn get_media(&self, id: i64) -> Option<MlMedia> {
        self.media.iter().find(|m| m.id == id).cloned()
    }

    fn count_history(&self, query_params: &MlQueryParams, history_type: MlHistoryType) -> usize {
        self.filtered_history(query_params, history_type).len()
    }

    fn list_history(
        &self,
        query_params: &MlQueryParams,
        history_type: MlHistoryType,
    ) -> Vec<MlMedia> {
        let items = self.filtered_history(query_params, history_type);
        let iter = items.into_iter().skip(query_params.offset);
        match query_params.nb_results {
            Some(limit) => iter.take(limit).collect(),
            None => iter.collect(),
        }
    }

    fn add_and_play_item(&mut self, item_id: MlItemId) -> VlcResult<()> {
        if let Some(entry) = self.media.iter_mut().find(|m| m.id == item_id.id) {
            entry.last_played_date = self.current_epoch_secs;
            self.played_items.push(item_id);
            Ok(())
        } else {
            Err(VlcError::NotFound(format!(
                "media id {} not found",
                item_id.id
            )))
        }
    }
}

/// Converts a Unix timestamp in seconds into a UTC `YYYY-MM-DD HH:MM:SS` date string
/// using the proleptic Gregorian calendar.
pub fn format_epoch_secs_short_date(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;
    let second = rem % 60;

    // Howard Hinnant's civil_from_days algorithm.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };

    format!("{year:04}-{m:02}-{d:02} {hour:02}:{minute:02}:{second:02}")
}

/// Port of `MLUrl` representing a network stream URL item in the medialibrary.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlUrl {
    id: MlItemId,
    url: String,
    last_played_date: String,
}

impl MlUrl {
    /// Constructs an [`MlUrl`] from a medialibrary media entry (`MLUrl::MLUrl(const vlc_ml_media_t*)`).
    pub fn from_media(data: &MlMedia) -> Self {
        let id = MlItemId::new(data.id, MlParentType::Unknown);
        let url = data
            .files
            .first()
            .map(|f| f.mrl.clone())
            .unwrap_or_default();
        let last_played_date = format_epoch_secs_short_date(data.last_played_date);
        Self {
            id,
            url,
            last_played_date,
        }
    }

    /// Returns the item identifier (`MLItem::getId`).
    pub const fn id(&self) -> MlItemId {
        self.id
    }

    /// Returns the stream URL (`MLUrl::getUrl`).
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Returns the formatted last-played date (`MLUrl::getLastPlayedDate`).
    pub fn last_played_date(&self) -> &str {
        &self.last_played_date
    }
}

/// Cache loader operations for [`MlUrlModel`] (port of `MLUrlModel::Loader`).
#[derive(Debug, Copy, Clone, Default)]
pub struct MlUrlLoader;

impl MlUrlLoader {
    /// Creates a new [`MlUrlLoader`].
    pub const fn new() -> Self {
        Self
    }

    /// Counts network history entries (`MLUrlModel::Loader::count`).
    pub fn count<B: MediaLibraryBackend>(
        &self,
        ml: &B,
        query_params: &MlQueryParams,
    ) -> usize {
        ml.count_history(query_params, MlHistoryType::Network)
    }

    /// Loads network history entries (`MLUrlModel::Loader::load`).
    pub fn load<B: MediaLibraryBackend>(
        &self,
        ml: &B,
        query_params: &MlQueryParams,
    ) -> Vec<MlUrl> {
        ml.list_history(query_params, MlHistoryType::Network)
            .iter()
            .map(MlUrl::from_media)
            .collect()
    }

    /// Loads a single [`MlUrl`] by its [`MlItemId`] (`MLUrlModel::Loader::loadItemById`).
    ///
    /// Enforces `item_id.parent_type == MlParentType::Unknown` as in upstream `assert`.
    pub fn load_item_by_id<B: MediaLibraryBackend>(
        &self,
        ml: &B,
        item_id: MlItemId,
    ) -> VlcResult<Option<MlUrl>> {
        if item_id.parent_type != MlParentType::Unknown {
            return Err(VlcError::InvalidArg(
                "MLUrlModel itemId.type must be MlParentType::Unknown".to_owned(),
            ));
        }
        Ok(ml.get_media(item_id.id).map(|m| MlUrl::from_media(&m)))
    }
}

/// Port of `MLUrlModel`, managing network stream URL history and playback requests.
#[derive(Debug, Clone, Default)]
pub struct MlUrlModel {
    reset_requested_count: u64,
    base_events_forwarded: u64,
}

impl MlUrlModel {
    /// Creates a new [`MlUrlModel`] (`MLUrlModel::MLUrlModel`).
    pub const fn new() -> Self {
        Self {
            reset_requested_count: 0,
            base_events_forwarded: 0,
        }
    }

    /// Returns the number of times `resetRequested()` has been emitted.
    pub const fn reset_requested_count(&self) -> u64 {
        self.reset_requested_count
    }

    /// Returns the number of events delegated to `MLBaseModel::onVlcMlEvent`.
    pub const fn base_events_forwarded(&self) -> u64 {
        self.base_events_forwarded
    }

    /// Maps a model item and role code to its [`MlRoleValue`] (`MLUrlModel::itemRoleData`).
    pub fn item_role_data(&self, item: Option<&MlUrl>, role: i32) -> MlRoleValue {
        let Some(ml_url) = item else {
            return MlRoleValue::None;
        };

        match UrlRole::from_raw(role) {
            Some(UrlRole::Id) => MlRoleValue::ItemId(ml_url.id()),
            Some(UrlRole::Url) => MlRoleValue::String(ml_url.url().to_owned()),
            Some(UrlRole::LastPlayedDate) => {
                MlRoleValue::String(ml_url.last_played_date().to_owned())
            }
            Some(UrlRole::IsDeletable) => MlRoleValue::Bool(true),
            None => MlRoleValue::None,
        }
    }

    /// Returns the QML role-name lookup table (`MLUrlModel::roleNames`).
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        HashMap::from([
            (URL_ID, UrlRole::Id.role_name()),
            (URL_URL, UrlRole::Url.role_name()),
            (
                URL_LAST_PLAYED_DATE,
                UrlRole::LastPlayedDate.role_name(),
            ),
            (URL_IS_DELETABLE, UrlRole::IsDeletable.role_name()),
        ])
    }

    /// Looks up or creates a stream for `url`, queues it for playback, and emits `resetRequested`
    /// (`MLUrlModel::addAndPlay`).
    pub fn add_and_play<B: MediaLibraryBackend>(
        &mut self,
        ml: &mut B,
        url: &str,
    ) -> VlcResult<MlItemId> {
        let media = match ml.get_media_by_mrl(url) {
            Some(existing) => existing,
            None => ml.new_stream(url)?,
        };
        let item_id = MlItemId::new(media.id, MlParentType::Unknown);
        ml.add_and_play_item(item_id)?;
        self.reset_requested_count += 1;
        Ok(item_id)
    }

    /// Removes a stream by `item_id` and emits `resetRequested` (`MLUrlModel::deleteStream`).
    pub fn delete_stream<B: MediaLibraryBackend>(
        &mut self,
        ml: &mut B,
        item_id: MlItemId,
    ) -> VlcResult<()> {
        ml.remove_stream(item_id.id)?;
        self.reset_requested_count += 1;
        Ok(())
    }

    /// Handles medialibrary events (`MLUrlModel::onVlcMlEvent`).
    ///
    /// Emits `resetRequested` on `MediaUpdated` and `HistoryChanged`, otherwise delegates to base.
    pub fn on_vlc_ml_event(&mut self, event: &MlEvent) {
        match event.event_type {
            MlEventType::MediaUpdated | MlEventType::HistoryChanged => {
                self.reset_requested_count += 1;
            }
            _ => {
                self.base_events_forwarded += 1;
            }
        }
    }

    /// Creates the cache loader for this model (`MLUrlModel::createMLLoader`).
    pub const fn create_ml_loader(&self) -> MlUrlLoader {
        MlUrlLoader::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_names_and_item_role_data_match_upstream() {
        let model = MlUrlModel::new();
        let names = model.role_names();
        assert_eq!(names.len(), 4);
        assert_eq!(names.get(&URL_ID), Some(&"id"));
        assert_eq!(names.get(&URL_URL), Some(&"url"));
        assert_eq!(names.get(&URL_LAST_PLAYED_DATE), Some(&"last_played_date"));
        assert_eq!(names.get(&URL_IS_DELETABLE), Some(&"isDeletable"));

        let media = MlMedia {
            id: 42,
            files: vec![MlFile {
                mrl: "https://example.org/live.m3u8".to_owned(),
            }],
            last_played_date: 1_700_000_000,
            is_network_stream: true,
        };
        let url_item = MlUrl::from_media(&media);

        assert_eq!(
            model.item_role_data(Some(&url_item), URL_ID),
            MlRoleValue::ItemId(MlItemId::new(42, MlParentType::Unknown))
        );
        assert_eq!(
            model.item_role_data(Some(&url_item), URL_URL),
            MlRoleValue::String("https://example.org/live.m3u8".to_owned())
        );
        assert_eq!(
            model.item_role_data(Some(&url_item), URL_LAST_PLAYED_DATE),
            MlRoleValue::String("2023-11-14 22:13:20".to_owned())
        );
        assert_eq!(
            model.item_role_data(Some(&url_item), URL_IS_DELETABLE),
            MlRoleValue::Bool(true)
        );
        assert_eq!(
            model.item_role_data(Some(&url_item), 9999),
            MlRoleValue::None
        );
        assert_eq!(model.item_role_data(None, URL_URL), MlRoleValue::None);
    }

    #[test]
    fn add_and_play_and_delete_stream_lifecycle() {
        let mut ml = InMemoryMediaLibrary::new(1_700_000_000);
        let mut model = MlUrlModel::new();

        let id1 = model
            .add_and_play(&mut ml, "rtsp://camera.local/stream1")
            .expect("new stream succeeds");
        assert_eq!(model.reset_requested_count(), 1);

        // Re-playing the same MRL reuses the existing medialibrary entry instead of duplicating it.
        let id2 = model
            .add_and_play(&mut ml, "rtsp://camera.local/stream1")
            .expect("existing stream replay succeeds");
        assert_eq!(id1, id2);
        assert_eq!(model.reset_requested_count(), 2);
        assert_eq!(ml.played_items(), &[id1, id2]);

        let loader = model.create_ml_loader();
        let params = MlQueryParams::default();
        assert_eq!(loader.count(&ml, &params), 1);

        model
            .delete_stream(&mut ml, id1)
            .expect("delete stream succeeds");
        assert_eq!(model.reset_requested_count(), 3);
        assert_eq!(loader.count(&ml, &params), 0);
    }

    #[test]
    fn loader_filters_network_history_and_validates_item_id() {
        let mut ml = InMemoryMediaLibrary::new(1_700_000_100);
        ml.insert_media(MlMedia {
            id: 1,
            files: vec![MlFile {
                mrl: "file:///local/movie.mkv".to_owned(),
            }],
            last_played_date: 1_700_000_050,
            is_network_stream: false,
        });
        ml.insert_media(MlMedia {
            id: 2,
            files: vec![],
            last_played_date: 1_700_000_080,
            is_network_stream: true,
        });
        ml.insert_media(MlMedia {
            id: 3,
            files: vec![MlFile {
                mrl: "https://cdn.example.com/audio.opus".to_owned(),
            }],
            last_played_date: 1_700_000_090,
            is_network_stream: true,
        });

        let model = MlUrlModel::new();
        let loader = model.create_ml_loader();
        let params = MlQueryParams {
            desc: true,
            ..MlQueryParams::default()
        };

        assert_eq!(loader.count(&ml, &params), 2);
        let items = loader.load(&ml, &params);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id().id, 3);
        assert_eq!(items[0].url(), "https://cdn.example.com/audio.opus");
        assert_eq!(items[1].id().id, 2);
        assert_eq!(items[1].url(), "");

        let loaded = loader
            .load_item_by_id(&ml, MlItemId::new(3, MlParentType::Unknown))
            .expect("valid parent type");
        assert_eq!(
            loaded.as_ref().map(MlUrl::url),
            Some("https://cdn.example.com/audio.opus")
        );

        let err = loader
            .load_item_by_id(&ml, MlItemId::new(3, MlParentType::Album))
            .expect_err("non-unknown parent type must fail");
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn on_vlc_ml_event_resets_only_on_relevant_events() {
        let mut model = MlUrlModel::new();

        model.on_vlc_ml_event(&MlEvent {
            event_type: MlEventType::MediaUpdated,
        });
        model.on_vlc_ml_event(&MlEvent {
            event_type: MlEventType::HistoryChanged,
        });
        assert_eq!(model.reset_requested_count(), 2);
        assert_eq!(model.base_events_forwarded(), 0);

        model.on_vlc_ml_event(&MlEvent {
            event_type: MlEventType::MediaAdded,
        });
        assert_eq!(model.reset_requested_count(), 2);
        assert_eq!(model.base_events_forwarded(), 1);
    }
}
