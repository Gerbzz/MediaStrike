//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/medialib.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/qt/medialibrary/medialib.cpp` (and companion
//!   declarations from `medialib.hpp` / `mlqmltypes.hpp` / `vlc_media_library.h`).
//! - Upstream license: GPL-2.0-or-later (`medialib.cpp`) and
//!   LGPL-2.1-or-later (`include/vlc_media_library.h`).
//!
//! Provides the Qt-facing `MediaLib` coordinator: deserializing `MlItemId`
//! identifiers, converting media library items / MRLs / variant lists into
//! playlist media entries, dispatching asynchronous ML-thread tasks with
//! UI-thread completion callbacks and cancellation, coalescing `ml_input_item`
//! queries, and translating `vlc_ml_event_t` notifications into state updates
//! and signals.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;

use crate::prelude::*;

/// Sentinel ID representing an invalid/unset media library item (`INVALID_MLITEMID_ID`).
pub const INVALID_ML_ITEM_ID: i64 = 0;

/// Parent entity classification matching `enum vlc_ml_parent_type`.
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
    /// Parses the upstream `VLC_ML_PARENT_*` string representation used by
    /// `MLItemId::fromString` in `mlqmltypes.hpp`.
    pub fn from_vlc_name(name: &str) -> Self {
        match name.trim() {
            "VLC_ML_PARENT_ALBUM" => Self::Album,
            "VLC_ML_PARENT_ARTIST" => Self::Artist,
            "VLC_ML_PARENT_SHOW" => Self::Show,
            "VLC_ML_PARENT_GENRE" => Self::Genre,
            "VLC_ML_PARENT_GROUP" => Self::Group,
            "VLC_ML_PARENT_FOLDER" => Self::Folder,
            "VLC_ML_PARENT_PLAYLIST" => Self::Playlist,
            _ => Self::Unknown,
        }
    }

    /// Returns the upstream `VLC_ML_PARENT_*` constant name.
    pub const fn as_vlc_name(self) -> &'static str {
        match self {
            Self::Unknown => "UNKNOWN",
            Self::Album => "VLC_ML_PARENT_ALBUM",
            Self::Artist => "VLC_ML_PARENT_ARTIST",
            Self::Show => "VLC_ML_PARENT_SHOW",
            Self::Genre => "VLC_ML_PARENT_GENRE",
            Self::Group => "VLC_ML_PARENT_GROUP",
            Self::Folder => "VLC_ML_PARENT_FOLDER",
            Self::Playlist => "VLC_ML_PARENT_PLAYLIST",
        }
    }
}

/// Typed identifier for a medialibrary media or parent collection (`MLItemId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MlItemId {
    pub id: i64,
    pub item_type: MlParentType,
}

impl MlItemId {
    pub const fn new(id: i64, item_type: MlParentType) -> Self {
        Self { id, item_type }
    }

    pub const fn is_valid(self) -> bool {
        self.id != INVALID_ML_ITEM_ID
    }

    pub const fn has_parent(self) -> bool {
        !matches!(self.item_type, MlParentType::Unknown)
    }

    /// Faithful port of `MLItemId::fromString` (`mlqmltypes.hpp`).
    ///
    /// Expects `"<VLC_ML_PARENT_*> - <id>"`; returns invalid `{0, Unknown}` if
    /// the string does not split into exactly two `-`-delimited parts or if the
    /// numeric ID fails to parse.
    pub fn from_string(serialized_id: &str) -> Self {
        let mut parts = serialized_id.split('-');
        let Some(raw_type) = parts.next() else {
            return Self::default();
        };
        let Some(raw_id) = parts.next() else {
            return Self::default();
        };
        if parts.next().is_some() {
            return Self::default();
        }

        let Ok(item_id) = raw_id.trim().parse::<i64>() else {
            return Self::default();
        };

        Self {
            id: item_id,
            item_type: MlParentType::from_vlc_name(raw_type),
        }
    }
}

impl Ord for MlItemId {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.id
            .cmp(&other.id)
            .then_with(|| self.item_type.cmp(&other.item_type))
    }
}

impl PartialOrd for MlItemId {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for MlItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} - {}", self.item_type.as_vlc_name(), self.id)
    }
}

/// Reference-counted input item representation (`SharedInputItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SharedInputItem {
    pub id: i64,
    pub mrl: String,
    pub title: String,
    pub meta: VlcMeta,
}

impl SharedInputItem {
    pub fn new(id: i64, mrl: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id,
            mrl: mrl.into(),
            title: title.into(),
            meta: VlcMeta::new(),
        }
    }
}

/// Playlist entry produced by `MediaLib` (`vlc::playlist::Media`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaylistMedia {
    pub mrl: String,
    pub title: String,
    pub options: Vec<String>,
    pub input_item: Option<SharedInputItem>,
}

impl PlaylistMedia {
    pub fn from_input_item(item: SharedInputItem, options: &[String]) -> Self {
        Self {
            mrl: item.mrl.clone(),
            title: item.title.clone(),
            options: options.to_vec(),
            input_item: Some(item),
        }
    }

    pub fn from_mrl(
        mrl: impl Into<String>,
        title: impl Into<String>,
        options: &[String],
    ) -> Self {
        Self {
            mrl: mrl.into(),
            title: title.into(),
            options: options.to_vec(),
            input_item: None,
        }
    }
}

/// Heterogeneous input variant mirroring `QVariantList` entries handled in
/// `convertQVariantListToPlaylistMedias`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MediaInputVariant {
    Url(String),
    MrlString(String),
    ItemId(MlItemId),
    Other,
}

/// Medialibrary backend abstraction replacing direct C calls
/// (`vlc_ml_get_input_item`, `vlc_ml_list_media_of`, `vlc_ml_reload_folder`).
pub trait MediaLibraryBackend {
    fn get_input_item(&self, media_id: i64) -> Option<SharedInputItem>;
    fn list_media_ids_of(&self, parent_type: MlParentType, parent_id: i64) -> Vec<i64>;
    fn reload_folder(&mut self, mrl: Option<&str>) -> VlcResult<()>;
}

/// In-memory `MediaLibraryBackend` suitable for standalone operation and tests.
#[derive(Debug, Default, Clone)]
pub struct InMemoryMediaLibrary {
    pub items: HashMap<i64, SharedInputItem>,
    pub parent_children: HashMap<(MlParentType, i64), Vec<i64>>,
    pub reloaded_folders: Vec<Option<String>>,
}

impl InMemoryMediaLibrary {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert_item(&mut self, item: SharedInputItem) {
        self.items.insert(item.id, item);
    }

    pub fn assign_to_parent(
        &mut self,
        parent_type: MlParentType,
        parent_id: i64,
        media_ids: Vec<i64>,
    ) {
        self.parent_children
            .insert((parent_type, parent_id), media_ids);
    }
}

impl MediaLibraryBackend for InMemoryMediaLibrary {
    fn get_input_item(&self, media_id: i64) -> Option<SharedInputItem> {
        self.items.get(&media_id).cloned()
    }

    fn list_media_ids_of(&self, parent_type: MlParentType, parent_id: i64) -> Vec<i64> {
        self.parent_children
            .get(&(parent_type, parent_id))
            .cloned()
            .unwrap_or_default()
    }

    fn reload_folder(&mut self, mrl: Option<&str>) -> VlcResult<()> {
        if mrl == Some("") {
            return Err(VlcError::InvalidArg("empty folder MRL".to_owned()));
        }
        self.reloaded_folders.push(mrl.map(ToOwned::to_owned));
        Ok(())
    }
}

/// Playlist controller sink mirroring `vlc::playlist::PlaylistController`.
pub trait PlaylistSink {
    fn append(&mut self, medias: Vec<PlaylistMedia>, start_playing: bool);
    fn insert(&mut self, index: usize, medias: Vec<PlaylistMedia>);
}

/// Recording implementation of `PlaylistSink` for deterministic verification.
#[derive(Debug, Default, Clone)]
pub struct RecordingPlaylistController {
    pub items: Vec<PlaylistMedia>,
    pub last_start_playing: Option<bool>,
    pub append_calls: usize,
    pub insert_calls: usize,
}

impl PlaylistSink for RecordingPlaylistController {
    fn append(&mut self, medias: Vec<PlaylistMedia>, start_playing: bool) {
        self.append_calls += 1;
        self.last_start_playing = Some(start_playing);
        self.items.extend(medias);
    }

    fn insert(&mut self, index: usize, medias: Vec<PlaylistMedia>) {
        self.insert_calls += 1;
        let clamped = index.min(self.items.len());
        self.items.splice(clamped..clamped, medias);
    }
}

/// Extracts the terminal file name component from an encoded URL/MRL, matching
/// `QUrl::fileName()`.
pub fn url_file_name(url: &str) -> String {
    let without_fragment = url.split('#').next().unwrap_or(url);
    let without_query = without_fragment.split('?').next().unwrap_or(without_fragment);
    let trimmed = without_query.trim_end_matches('/');
    trimmed
        .rsplit('/')
        .next()
        .map(percent_decode)
        .unwrap_or_default()
}

/// Converts a `file://` URL to a local filesystem path when applicable, matching
/// the `entryPoint.isLocalFile() ? entryPoint.toLocalFile() : entryPoint.toDisplayString()`
/// logic in `MediaLib::onMediaLibraryEvent`.
pub fn format_entry_point(entry_point: &str) -> String {
    if let Some(rest) = entry_point.strip_prefix("file://") {
        let decoded = percent_decode(rest);
        // Handle Windows drive paths such as `file:///C:/Music` -> `C:/Music`.
        let bytes = decoded.as_bytes();
        if bytes.len() >= 3
            && bytes[0] == b'/'
            && bytes[1].is_ascii_alphabetic()
            && bytes[2] == b':'
        {
            return decoded[1..].to_owned();
        }
        return decoded;
    }
    entry_point.to_owned()
}

fn percent_decode(input: &str) -> String {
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

/// Port of `convertMLItemToPlaylistMedias` (`medialib.cpp:47-72`).
pub fn convert_ml_item_to_playlist_medias(
    ml: &dyn MediaLibraryBackend,
    item_id: MlItemId,
    options: &[String],
    medias: &mut Vec<PlaylistMedia>,
) {
    // invalid item
    if item_id.id == INVALID_ML_ITEM_ID {
        return;
    }

    if item_id.item_type == MlParentType::Unknown {
        if let Some(item) = ml.get_input_item(item_id.id) {
            medias.push(PlaylistMedia::from_input_item(item, options));
        }
    } else {
        let media_ids = ml.list_media_ids_of(item_id.item_type, item_id.id);
        if media_ids.is_empty() {
            return;
        }
        for media_id in media_ids {
            if let Some(item) = ml.get_input_item(media_id) {
                medias.push(PlaylistMedia::from_input_item(item, options));
            }
        }
    }
}

/// Port of `convertQUrlToPlaylistMedias` (`medialib.cpp:74-78`).
pub fn convert_url_to_playlist_medias(
    mrl: &str,
    options: &[String],
    medias: &mut Vec<PlaylistMedia>,
) {
    let title = url_file_name(mrl);
    medias.push(PlaylistMedia::from_mrl(mrl, title, options));
}

/// Port of `convertQStringToPlaylistMedias` (`medialib.cpp:80-84`).
pub fn convert_string_to_playlist_medias(
    mrl: &str,
    options: &[String],
    medias: &mut Vec<PlaylistMedia>,
) {
    medias.push(PlaylistMedia::from_mrl(mrl, mrl, options));
}

/// Port of `convertQVariantListToPlaylistMedias` (`medialib.cpp:87-108`).
pub fn convert_variant_list_to_playlist_medias(
    ml: &dyn MediaLibraryBackend,
    item_id_list: &[MediaInputVariant],
    options: &[String],
    medias: &mut Vec<PlaylistMedia>,
) {
    for value in item_id_list {
        match value {
            MediaInputVariant::Url(mrl) => convert_url_to_playlist_medias(mrl, options, medias),
            MediaInputVariant::MrlString(mrl) => {
                convert_string_to_playlist_medias(mrl, options, medias);
            }
            MediaInputVariant::ItemId(item_id) => {
                convert_ml_item_to_playlist_medias(ml, *item_id, options, medias);
            }
            MediaInputVariant::Other => {}
        }
    }
}

/// Events handled by `MediaLib::onMediaLibraryEvent` (`medialib.cpp:354-411`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MlEvent {
    ParsingProgressUpdated { percent: i32 },
    DiscoveryStarted,
    DiscoveryProgress { entry_point: String },
    DiscoveryCompleted,
    BackgroundIdleChanged { idle: bool },
    Other { event_type: i32 },
}

/// Signals emitted by `MediaLib` on the UI thread.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MediaLibSignal {
    ParsingProgressChanged(u32),
    DiscoveryPendingChanged(bool),
    DiscoveryStarted,
    DiscoveryEntryPointChanged(String),
    DiscoveryCompleted,
    IdleChanged(bool),
}

/// Opaque handle returned by `MediaLib::register_event_listener`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EventListenerId(pub u64);

/// Handle for a scheduled ML-thread task (`quint64 taskId`).
pub type TaskId = u64;

/// Opaque caller object identity corresponding to `const QObject* obj` in
/// `runOnMLThread` and `cancelMLTask`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ObjectToken(pub u64);

/// Record of a task executed or queued on the ML thread runner.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlTaskRecord {
    pub task_id: TaskId,
    pub object: ObjectToken,
    pub queue: Option<String>,
    pub cancelled: bool,
    pub ml_executed: bool,
    pub ui_executed: bool,
}

/// Callback descriptor for `MediaLib::ml_input_item`, mirroring `QJSValue`
/// callability and identity (`strictlyEquals`) checks.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItemCallback {
    pub id: u64,
    pub callable: bool,
}

/// Coordinator mirroring `MediaLib` in `modules/gui/qt/medialibrary/medialib.cpp`.
pub struct MediaLib {
    idle: bool,
    discovery_pending: bool,
    parsing_progress: i32,
    discovery_entry_point: String,
    signals: Vec<MediaLibSignal>,
    next_listener_id: u64,
    listeners: BTreeMap<u64, Box<dyn FnMut(&MlEvent)>>,
    next_task_id: TaskId,
    tasks: BTreeMap<TaskId, MlTaskRecord>,
    cancelled_tasks: HashSet<(ObjectToken, TaskId)>,
    input_item_query: HashMap<Vec<MlItemId>, Vec<u64>>,
    input_item_results: HashMap<u64, Vec<Vec<SharedInputItem>>>,
    diagnostics: Vec<String>,
}

impl Default for MediaLib {
    fn default() -> Self {
        Self::new()
    }
}

impl MediaLib {
    pub fn new() -> Self {
        Self {
            idle: false,
            discovery_pending: false,
            parsing_progress: 0,
            discovery_entry_point: String::new(),
            signals: Vec::new(),
            next_listener_id: 1,
            listeners: BTreeMap::new(),
            next_task_id: 1,
            tasks: BTreeMap::new(),
            cancelled_tasks: HashSet::new(),
            input_item_query: HashMap::new(),
            input_item_results: HashMap::new(),
            diagnostics: Vec::new(),
        }
    }

    pub const fn idle(&self) -> bool {
        self.idle
    }

    pub const fn discovery_pending(&self) -> bool {
        self.discovery_pending
    }

    pub fn discovery_entry_point(&self) -> &str {
        &self.discovery_entry_point
    }

    pub const fn parsing_progress(&self) -> i32 {
        self.parsing_progress
    }

    /// Drains all signals emitted since the last call.
    pub fn drain_signals(&mut self) -> Vec<MediaLibSignal> {
        std::mem::take(&mut self.signals)
    }

    /// Returns diagnostic warnings (e.g., `"callback is not callbable"`).
    pub fn diagnostics(&self) -> &[String] {
        &self.diagnostics
    }

    /// Returns recorded invocations delivered to `callback_id` by `ml_input_item`.
    pub fn take_input_item_deliveries(&mut self, callback_id: u64) -> Vec<Vec<SharedInputItem>> {
        self.input_item_results
            .remove(&callback_id)
            .unwrap_or_default()
    }

    pub fn task_record(&self, task_id: TaskId) -> Option<&MlTaskRecord> {
        self.tasks.get(&task_id)
    }

    /// Port of `MediaLib::deserializeMlItemIdFromString` (`medialib.cpp:110-112`).
    pub fn deserialize_ml_item_id_from_string(serialized_id: &str) -> MlItemId {
        MlItemId::from_string(serialized_id)
    }

    /// Port of `MediaLib::addToPlaylist(const QString&, const QStringList&)` (`medialib.cpp:114-119`).
    pub fn add_to_playlist_str(
        &self,
        playlist: &mut dyn PlaylistSink,
        mrl: &str,
        options: &[String],
    ) {
        let mut medias = Vec::new();
        convert_string_to_playlist_medias(mrl, options, &mut medias);
        playlist.append(medias, false);
    }

    /// Port of `MediaLib::addToPlaylist(const QUrl&, const QStringList&)` (`medialib.cpp:121-126`).
    pub fn add_to_playlist_url(
        &self,
        playlist: &mut dyn PlaylistSink,
        mrl: &str,
        options: &[String],
    ) {
        let mut medias = Vec::new();
        convert_url_to_playlist_medias(mrl, options, &mut medias);
        playlist.append(medias, false);
    }

    /// Port of `MediaLib::addToPlaylist(const MLItemId&, const QStringList&)` (`medialib.cpp:129-145`).
    pub fn add_to_playlist_item(
        &mut self,
        ml: &dyn MediaLibraryBackend,
        playlist: &mut dyn PlaylistSink,
        object: ObjectToken,
        item_id: MlItemId,
        options: &[String],
    ) -> TaskId {
        self.run_on_ml_thread_with_ctx(
            ml,
            object,
            None,
            Vec::<PlaylistMedia>::new,
            |backend, medias| convert_ml_item_to_playlist_medias(backend, item_id, options, medias),
            |_task_id, medias| {
                if !medias.is_empty() {
                    playlist.append(medias, false);
                }
            },
        )
    }

    /// Port of `MediaLib::addToPlaylist(const QVariantList&, const QStringList&)` (`medialib.cpp:147-164`).
    pub fn add_to_playlist_variants(
        &mut self,
        ml: &dyn MediaLibraryBackend,
        playlist: &mut dyn PlaylistSink,
        object: ObjectToken,
        item_id_list: &[MediaInputVariant],
        options: &[String],
    ) -> TaskId {
        self.run_on_ml_thread_with_ctx(
            ml,
            object,
            None,
            Vec::<PlaylistMedia>::new,
            |backend, medias| {
                convert_variant_list_to_playlist_medias(backend, item_id_list, options, medias);
            },
            |_task_id, medias| {
                if !medias.is_empty() {
                    playlist.append(medias, false);
                }
            },
        )
    }

    /// Port of `MediaLib::addAndPlay(const MLItemId&, const QStringList&)` (`medialib.cpp:168-187`).
    pub fn add_and_play_item(
        &mut self,
        ml: &dyn MediaLibraryBackend,
        playlist: &mut dyn PlaylistSink,
        object: ObjectToken,
        item_id: MlItemId,
        options: &[String],
    ) -> TaskId {
        self.run_on_ml_thread_with_ctx(
            ml,
            object,
            None,
            Vec::<PlaylistMedia>::new,
            |backend, medias| convert_ml_item_to_playlist_medias(backend, item_id, options, medias),
            |_task_id, medias| {
                if !medias.is_empty() {
                    playlist.append(medias, true);
                }
            },
        )
    }

    /// Port of `MediaLib::addAndPlay(const QString&, const QStringList&)` (`medialib.cpp:189-193`).
    pub fn add_and_play_str(
        &self,
        playlist: &mut dyn PlaylistSink,
        mrl: &str,
        options: &[String],
    ) {
        let media = PlaylistMedia::from_mrl(mrl, mrl, options);
        playlist.append(vec![media], true);
    }

    /// Port of `MediaLib::addAndPlay(const QUrl&, const QStringList&)` (`medialib.cpp:195-199`).
    pub fn add_and_play_url(
        &self,
        playlist: &mut dyn PlaylistSink,
        mrl: &str,
        options: &[String],
    ) {
        let media = PlaylistMedia::from_mrl(mrl, url_file_name(mrl), options);
        playlist.append(vec![media], true);
    }

    /// Port of `MediaLib::addAndPlay(const QVariantList&, const QStringList&)` (`medialib.cpp:202-219`).
    pub fn add_and_play_variants(
        &mut self,
        ml: &dyn MediaLibraryBackend,
        playlist: &mut dyn PlaylistSink,
        object: ObjectToken,
        item_id_list: &[MediaInputVariant],
        options: &[String],
    ) -> TaskId {
        self.run_on_ml_thread_with_ctx(
            ml,
            object,
            None,
            Vec::<PlaylistMedia>::new,
            |backend, medias| {
                convert_variant_list_to_playlist_medias(backend, item_id_list, options, medias);
            },
            |_task_id, medias| {
                if !medias.is_empty() {
                    playlist.append(medias, true);
                }
            },
        )
    }

    /// Port of `MediaLib::insertIntoPlaylist` (`medialib.cpp:221-239`).
    pub fn insert_into_playlist(
        &mut self,
        ml: &dyn MediaLibraryBackend,
        playlist: &mut dyn PlaylistSink,
        object: ObjectToken,
        index: usize,
        item_id_list: &[MediaInputVariant],
        options: &[String],
    ) -> TaskId {
        self.run_on_ml_thread_with_ctx(
            ml,
            object,
            None,
            Vec::<PlaylistMedia>::new,
            |backend, medias| {
                convert_variant_list_to_playlist_medias(backend, item_id_list, options, medias);
            },
            |_task_id, medias| {
                if !medias.is_empty() {
                    playlist.insert(index, medias);
                }
            },
        )
    }

    /// Port of `MediaLib::reload()` (`medialib.cpp:241-248`).
    pub fn reload(&mut self, ml: &mut dyn MediaLibraryBackend, object: ObjectToken) -> VlcResult<TaskId> {
        let mut reload_res = Ok(());
        let task_id = self.run_on_ml_thread_mut_no_ui(ml, object, None, |backend| {
            reload_res = backend.reload_folder(None);
        });
        reload_res.map(|()| task_id)
    }

    /// Queues or deduplicates an `mlInputItem` lookup (`medialib.cpp:250-342`).
    ///
    /// - Non-callable callbacks log a warning and are ignored.
    /// - Empty `item_id_vector` delivers an empty list immediately.
    /// - Identical keys (`Vec<MlItemId>`) coalesce callbacks (deduplicating by
    ///   `callback.id`) until resolved on the ML thread and fanned out to all
    ///   pending callbacks on UI completion.
    pub fn enqueue_ml_input_item(
        &mut self,
        item_id_vector: Vec<MlItemId>,
        callback: InputItemCallback,
    ) -> bool {
        if !callback.callable {
            self.diagnostics
                .push("callback is not callbable".to_owned());
            return false;
        }

        if item_id_vector.is_empty() {
            self.input_item_results
                .entry(callback.id)
                .or_default()
                .push(Vec::new());
            return false;
        }

        match self.input_item_query.get_mut(&item_id_vector) {
            None => {
                self.input_item_query
                    .insert(item_id_vector, vec![callback.id]);
                true
            }
            Some(callbacks) => {
                if !callbacks.contains(&callback.id) {
                    callbacks.push(callback.id);
                }
                false
            }
        }
    }

    /// Resolves all queued `mlInputItem` requests against `ml` and delivers the
    /// resolved `SharedInputItem` vectors to each coalesced callback.
    pub fn flush_ml_input_items(&mut self, ml: &dyn MediaLibraryBackend, object: ObjectToken) {
        let pending_keys: Vec<Vec<MlItemId>> = self.input_item_query.keys().cloned().collect();
        for key in pending_keys {
            let mut items = Vec::new();
            let _task_id = self.run_on_ml_thread_with_ctx(
                ml,
                object,
                None,
                Vec::<SharedInputItem>::new,
                |backend, ctx| {
                    for &ml_id in &key {
                        if ml_id.item_type == MlParentType::Unknown {
                            if let Some(item) = backend.get_input_item(ml_id.id) {
                                ctx.push(item);
                            }
                        } else {
                            let media_ids = backend.list_media_ids_of(ml_id.item_type, ml_id.id);
                            for id in media_ids {
                                if let Some(item) = backend.get_input_item(id) {
                                    ctx.push(item);
                                }
                            }
                        }
                    }
                },
                |_task_id, ctx| {
                    items = ctx;
                },
            );

            if let Some(callbacks) = self.input_item_query.remove(&key) {
                for cb_id in callbacks {
                    self.input_item_results
                        .entry(cb_id)
                        .or_default()
                        .push(items.clone());
                }
            }
        }
    }

    /// Single-step convenience equivalent of `MediaLib::mlInputItem`
    /// (`medialib.cpp:250-342`) when immediate resolution is desired.
    pub fn ml_input_item(
        &mut self,
        ml: &dyn MediaLibraryBackend,
        object: ObjectToken,
        item_id_vector: Vec<MlItemId>,
        callback: InputItemCallback,
    ) {
        if self.enqueue_ml_input_item(item_id_vector, callback) {
            self.flush_ml_input_items(ml, object);
        }
    }

    /// Port of `MediaLib::registerEventListener` (`medialib.cpp:344-347`).
    pub fn register_event_listener(
        &mut self,
        callback: impl FnMut(&MlEvent) + 'static,
    ) -> EventListenerId {
        let id = self.next_listener_id;
        self.next_listener_id += 1;
        self.listeners.insert(id, Box::new(callback));
        EventListenerId(id)
    }

    /// Port of `MediaLib::unregisterEventListener` (`medialib.cpp:349-352`).
    pub fn unregister_event_listener(&mut self, handle: EventListenerId) -> bool {
        self.listeners.remove(&handle.0).is_some()
    }

    /// Dispatches an event to all registered listeners and runs
    /// `on_media_library_event`.
    pub fn dispatch_event(&mut self, event: &MlEvent) {
        for listener in self.listeners.values_mut() {
            listener(event);
        }
        self.on_media_library_event(event);
    }

    /// Port of `MediaLib::onMediaLibraryEvent` (`medialib.cpp:354-411`).
    pub fn on_media_library_event(&mut self, event: &MlEvent) {
        match event {
            MlEvent::ParsingProgressUpdated { percent } => {
                self.parsing_progress = *percent;
                let emitted = u32::try_from((*percent).max(0)).unwrap_or(0);
                self.signals
                    .push(MediaLibSignal::ParsingProgressChanged(emitted));
            }
            MlEvent::DiscoveryStarted => {
                self.discovery_pending = true;
                self.signals
                    .push(MediaLibSignal::DiscoveryPendingChanged(self.discovery_pending));
                self.signals.push(MediaLibSignal::DiscoveryStarted);
            }
            MlEvent::DiscoveryProgress { entry_point } => {
                let entry_point_str = format_entry_point(entry_point);
                self.discovery_entry_point = entry_point_str.clone();
                self.signals
                    .push(MediaLibSignal::DiscoveryEntryPointChanged(entry_point_str));
            }
            MlEvent::DiscoveryCompleted => {
                self.discovery_pending = false;
                self.signals
                    .push(MediaLibSignal::DiscoveryPendingChanged(self.discovery_pending));
                self.signals.push(MediaLibSignal::DiscoveryCompleted);
            }
            MlEvent::BackgroundIdleChanged { idle } => {
                self.idle = *idle;
                self.signals.push(MediaLibSignal::IdleChanged(*idle));
            }
            MlEvent::Other { .. } => {}
        }
    }

    /// Generic contextual `runOnMLThread<Ctx>` (`medialib.hpp:131-135, 201-208`).
    pub fn run_on_ml_thread_with_ctx<Ctx>(
        &mut self,
        ml: &dyn MediaLibraryBackend,
        object: ObjectToken,
        queue: Option<&str>,
        init_ctx: impl FnOnce() -> Ctx,
        ml_cb: impl FnOnce(&dyn MediaLibraryBackend, &mut Ctx),
        ui_cb: impl FnOnce(TaskId, Ctx),
    ) -> TaskId {
        let task_id = self.allocate_task(object, queue);
        let mut ctx = init_ctx();
        let mut record = self.tasks.remove(&task_id).expect("allocated task must exist");

        ml_cb(ml, &mut ctx);
        record.ml_executed = true;

        let is_cancelled = self.cancelled_tasks.remove(&(object, task_id));
        if is_cancelled {
            record.cancelled = true;
        } else {
            ui_cb(task_id, ctx);
            record.ui_executed = true;
        }

        self.tasks.insert(task_id, record);
        task_id
    }

    /// Port of `MediaLib::runOnMLThread(obj, mlCb, uiCb(), queue)` (`medialib.cpp:413-427`).
    pub fn run_on_ml_thread_no_id(
        &mut self,
        ml: &dyn MediaLibraryBackend,
        object: ObjectToken,
        ml_cb: impl FnOnce(&dyn MediaLibraryBackend),
        ui_cb: impl FnOnce(),
        queue: Option<&str>,
    ) -> TaskId {
        self.run_on_ml_thread_with_ctx(
            ml,
            object,
            queue,
            || (),
            |backend, _| ml_cb(backend),
            |_, ()| ui_cb(),
        )
    }

    /// Port of `MediaLib::runOnMLThread(obj, mlCb, uiCb(taskId), queue)` (`medialib.cpp:429-442`).
    pub fn run_on_ml_thread_with_id(
        &mut self,
        ml: &dyn MediaLibraryBackend,
        object: ObjectToken,
        ml_cb: impl FnOnce(&dyn MediaLibraryBackend),
        ui_cb: impl FnOnce(TaskId),
        queue: Option<&str>,
    ) -> TaskId {
        self.run_on_ml_thread_with_ctx(
            ml,
            object,
            queue,
            || (),
            |backend, _| ml_cb(backend),
            |task_id, ()| ui_cb(task_id),
        )
    }

    /// Port of `MediaLib::runOnMLThread(obj, mlCb, queue)` (`medialib.cpp:444-456`).
    pub fn run_on_ml_thread(
        &mut self,
        ml: &dyn MediaLibraryBackend,
        object: ObjectToken,
        ml_cb: impl FnOnce(&dyn MediaLibraryBackend),
        queue: Option<&str>,
    ) -> TaskId {
        self.run_on_ml_thread_with_ctx(
            ml,
            object,
            queue,
            || (),
            |backend, _| ml_cb(backend),
            |_, ()| {},
        )
    }

    fn run_on_ml_thread_mut_no_ui(
        &mut self,
        ml: &mut dyn MediaLibraryBackend,
        object: ObjectToken,
        queue: Option<&str>,
        ml_cb: impl FnOnce(&mut dyn MediaLibraryBackend),
    ) -> TaskId {
        let task_id = self.allocate_task(object, queue);
        if let Some(record) = self.tasks.get_mut(&task_id) {
            ml_cb(ml);
            record.ml_executed = true;
            if self.cancelled_tasks.remove(&(object, task_id)) {
                record.cancelled = true;
            }
        }
        task_id
    }

    /// Marks `(object, task_id)` as cancelled (`medialib.cpp:458-461`).
    ///
    /// Also supports pre-registering a cancellation token or cancelling an
    /// active/pending task ID.
    pub fn cancel_ml_task(&mut self, object: ObjectToken, task_id: TaskId) {
        self.cancelled_tasks.insert((object, task_id));
        if let Some(record) = self.tasks.get_mut(&task_id) {
            if record.object == object {
                record.cancelled = true;
            }
        }
    }

    /// Allocates the next `TaskId` for `object` on `queue`.
    pub fn allocate_task(&mut self, object: ObjectToken, queue: Option<&str>) -> TaskId {
        let task_id = self.next_task_id;
        self.next_task_id += 1;
        self.tasks.insert(
            task_id,
            MlTaskRecord {
                task_id,
                object,
                queue: queue.map(ToOwned::to_owned),
                cancelled: false,
                ml_executed: false,
                ui_executed: false,
            },
        );
        task_id
    }

    /// Completes a pre-allocated task (for testing asynchronous cancellation
    /// between ML scheduling and UI completion).
    pub fn complete_allocated_task<Ctx>(
        &mut self,
        ml: &dyn MediaLibraryBackend,
        task_id: TaskId,
        mut ctx: Ctx,
        ml_cb: impl FnOnce(&dyn MediaLibraryBackend, &mut Ctx),
        ui_cb: impl FnOnce(TaskId, Ctx),
    ) -> bool {
        let Some(mut record) = self.tasks.remove(&task_id) else {
            return false;
        };
        ml_cb(ml, &mut ctx);
        record.ml_executed = true;

        let is_cancelled = record.cancelled || self.cancelled_tasks.remove(&(record.object, task_id));
        if is_cancelled {
            record.cancelled = true;
            self.tasks.insert(task_id, record);
            false
        } else {
            ui_cb(task_id, ctx);
            record.ui_executed = true;
            self.tasks.insert(task_id, record);
            true
        }
    }
}

impl Drop for MediaLib {
    fn drop(&mut self) {
        self.listeners.clear();
        self.tasks.clear();
        self.cancelled_tasks.clear();
        self.input_item_query.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_backend() -> InMemoryMediaLibrary {
        let mut ml = InMemoryMediaLibrary::new();
        ml.insert_item(SharedInputItem::new(10, "file:///music/track1.flac", "Track 1"));
        ml.insert_item(SharedInputItem::new(11, "file:///music/track2.flac", "Track 2"));
        ml.assign_to_parent(MlParentType::Album, 5, vec![10, 11]);
        ml
    }

    #[test]
    fn deserialize_ml_item_id_handles_valid_and_invalid_inputs() {
        let album = MediaLib::deserialize_ml_item_id_from_string("VLC_ML_PARENT_ALBUM - 42");
        assert_eq!(album, MlItemId::new(42, MlParentType::Album));
        assert!(album.is_valid());
        assert!(album.has_parent());
        assert_eq!(album.to_string(), "VLC_ML_PARENT_ALBUM - 42");

        let playlist = MediaLib::deserialize_ml_item_id_from_string(" VLC_ML_PARENT_PLAYLIST - 9 ");
        assert_eq!(playlist, MlItemId::new(9, MlParentType::Playlist));

        let unknown = MediaLib::deserialize_ml_item_id_from_string("SOMETHING_ELSE - 7");
        assert_eq!(unknown, MlItemId::new(7, MlParentType::Unknown));
        assert!(!unknown.has_parent());

        let invalid_fmt = MediaLib::deserialize_ml_item_id_from_string("not-a-valid-id");
        assert_eq!(invalid_fmt, MlItemId::default());
        assert!(!invalid_fmt.is_valid());

        let invalid_num = MediaLib::deserialize_ml_item_id_from_string("VLC_ML_PARENT_ALBUM - abc");
        assert_eq!(invalid_num, MlItemId::default());
    }

    #[test]
    fn playlist_conversion_add_and_insert_preserve_order_and_flags() {
        let ml = sample_backend();
        let mut lib = MediaLib::new();
        let mut playlist = RecordingPlaylistController::default();
        let opts = vec![":no-video".to_owned()];

        lib.add_to_playlist_url(
            &mut playlist,
            "file:///videos/My%20Clip.mp4?t=1#frag",
            &opts,
        );
        assert_eq!(playlist.items.len(), 1);
        assert_eq!(playlist.items[0].title, "My Clip.mp4");
        assert_eq!(playlist.last_start_playing, Some(false));

        lib.add_and_play_item(
            &ml,
            &mut playlist,
            ObjectToken(1),
            MlItemId::new(5, MlParentType::Album),
            &opts,
        );
        assert_eq!(playlist.items.len(), 3);
        assert_eq!(playlist.items[1].title, "Track 1");
        assert_eq!(playlist.items[2].title, "Track 2");
        assert_eq!(playlist.last_start_playing, Some(true));

        lib.insert_into_playlist(
            &ml,
            &mut playlist,
            ObjectToken(1),
            1,
            &[
                MediaInputVariant::MrlString("https://example.org/stream.m3u8".to_owned()),
                MediaInputVariant::Other,
                MediaInputVariant::ItemId(MlItemId::new(0, MlParentType::Unknown)),
            ],
            &[],
        );
        assert_eq!(playlist.items.len(), 4);
        assert_eq!(playlist.items[1].mrl, "https://example.org/stream.m3u8");
        assert_eq!(playlist.items[1].title, "https://example.org/stream.m3u8");
    }

    #[test]
    fn ml_input_item_coalesces_duplicate_queries_and_rejects_non_callable() {
        let ml = sample_backend();
        let mut lib = MediaLib::new();

        assert!(!lib.enqueue_ml_input_item(
            vec![MlItemId::new(10, MlParentType::Unknown)],
            InputItemCallback {
                id: 1,
                callable: false,
            },
        ));
        assert_eq!(lib.diagnostics(), &["callback is not callbable"]);

        lib.ml_input_item(
            &ml,
            ObjectToken(2),
            Vec::new(),
            InputItemCallback {
                id: 2,
                callable: true,
            },
        );
        assert_eq!(lib.take_input_item_deliveries(2), vec![Vec::new()]);

        let query = vec![MlItemId::new(5, MlParentType::Album)];
        assert!(lib.enqueue_ml_input_item(
            query.clone(),
            InputItemCallback {
                id: 10,
                callable: true,
            },
        ));
        // Duplicate callback id is ignored; new callback id coalesces onto same query.
        assert!(!lib.enqueue_ml_input_item(
            query.clone(),
            InputItemCallback {
                id: 10,
                callable: true,
            },
        ));
        assert!(!lib.enqueue_ml_input_item(
            query,
            InputItemCallback {
                id: 11,
                callable: true,
            },
        ));

        lib.flush_ml_input_items(&ml, ObjectToken(2));
        let d10 = lib.take_input_item_deliveries(10);
        let d11 = lib.take_input_item_deliveries(11);
        assert_eq!(d10.len(), 1);
        assert_eq!(d10[0].len(), 2);
        assert_eq!(d10, d11);
    }

    #[test]
    fn media_library_events_update_state_and_emit_signals() {
        use std::cell::Cell;
        use std::rc::Rc;

        let mut lib = MediaLib::new();
        let observed = Rc::new(Cell::new(0usize));
        let observed_cb = Rc::clone(&observed);
        let listener = lib.register_event_listener(move |_| {
            observed_cb.set(observed_cb.get() + 1);
        });

        lib.dispatch_event(&MlEvent::DiscoveryStarted);
        lib.dispatch_event(&MlEvent::DiscoveryProgress {
            entry_point: "file:///C:/Users/Music%20Library".to_owned(),
        });
        lib.dispatch_event(&MlEvent::ParsingProgressUpdated { percent: 75 });
        lib.dispatch_event(&MlEvent::DiscoveryCompleted);
        lib.dispatch_event(&MlEvent::BackgroundIdleChanged { idle: true });
        lib.dispatch_event(&MlEvent::Other { event_type: 999 });

        assert_eq!(observed.get(), 6);
        assert!(!lib.discovery_pending());
        assert_eq!(lib.discovery_entry_point(), "C:/Users/Music Library");
        assert_eq!(lib.parsing_progress(), 75);
        assert!(lib.idle());
        assert!(lib.unregister_event_listener(listener));
        assert!(!lib.unregister_event_listener(listener));

        let signals = lib.drain_signals();
        assert_eq!(
            signals,
            vec![
                MediaLibSignal::DiscoveryPendingChanged(true),
                MediaLibSignal::DiscoveryStarted,
                MediaLibSignal::DiscoveryEntryPointChanged("C:/Users/Music Library".to_owned()),
                MediaLibSignal::ParsingProgressChanged(75),
                MediaLibSignal::DiscoveryPendingChanged(false),
                MediaLibSignal::DiscoveryCompleted,
                MediaLibSignal::IdleChanged(true),
            ]
        );
    }

    #[test]
    fn reload_and_cancel_ml_task_behavior() {
        let mut ml = sample_backend();
        let mut lib = MediaLib::new();
        let obj = ObjectToken(77);

        let reload_id = lib.reload(&mut ml, obj).expect("reload should succeed");
        assert_eq!(ml.reloaded_folders, vec![None]);
        assert!(lib.task_record(reload_id).is_some_and(|r| r.ml_executed));

        let task_id = lib.allocate_task(obj, Some("serial"));
        lib.cancel_ml_task(obj, task_id);

        let mut ui_called = false;
        let ran_ui = lib.complete_allocated_task(
            &ml,
            task_id,
            0_i32,
            |_backend, val| {
                *val = 42;
            },
            |_id, _val| {
                ui_called = true;
            },
        );
        assert!(!ran_ui);
        assert!(!ui_called);
        let rec = lib.task_record(task_id).expect("record exists");
        assert!(rec.cancelled);
        assert!(rec.ml_executed);
        assert!(!rec.ui_executed);
    }
}
