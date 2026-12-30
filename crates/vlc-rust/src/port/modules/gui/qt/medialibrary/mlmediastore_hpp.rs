//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlmediastore.hpp`.
//!
//! Copyright (C) 2024 VLC authors and VideoLAN
//! Upstream author: Prince Gupta <guptaprince8832@gmail.com>
//!
//! License: GPL-2.0-or-later (GNU General Public License, version 2 or later),
//! matching the upstream Qt medialibrary module in `videolan/vlc`.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Invalid medialibrary item identifier sentinel (`INVALID_MLITEMID_ID`).
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Queue identifier used when dispatching media update tasks (`UPDATE_QUEUE`).
pub const UPDATE_QUEUE: &str = "MLMEDIASTORE_UPDATEQUEUE";

/// Opaque event callback registration identifier (`vlc_ml_event_callback_t*`).
pub type MlEventCallbackId = u64;

/// Listener invoked when a tracked media entry is updated (`updated(mrl, media)`).
pub type UpdatedListener = Box<dyn FnMut(&str, &MLMedia)>;

/// Parent category associated with a medialibrary item (`vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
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

impl MlParentType {
    /// Returns the upstream VLC C enum symbol name.
    pub const fn as_vlc_str(self) -> &'static str {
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

    /// Parses an upstream VLC parent type symbol name.
    pub fn from_vlc_str(s: &str) -> Self {
        match s.trim() {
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
}

/// Identifier for a medialibrary item (`MLItemId` in `mlqmltypes.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct MLItemId {
    pub id: i64,
    pub parent_type: MlParentType,
}

impl Default for MLItemId {
    fn default() -> Self {
        Self {
            id: INVALID_MLITEMID_ID,
            parent_type: MlParentType::Unknown,
        }
    }
}

impl MLItemId {
    /// Creates a new medialibrary item identifier.
    pub const fn new(id: i64, parent_type: MlParentType) -> Self {
        Self { id, parent_type }
    }

    /// Returns `true` if `id` is not `INVALID_MLITEMID_ID`.
    pub const fn is_valid(&self) -> bool {
        self.id != INVALID_MLITEMID_ID
    }

    /// Returns `true` if this item carries a known parent type.
    pub const fn has_parent(&self) -> bool {
        !matches!(self.parent_type, MlParentType::Unknown)
    }

    /// Parses a serialized identifier in `"<PARENT_TYPE> - <id>"` format.
    pub fn from_serialized(serialized_id: &str) -> Self {
        let mut parts = serialized_id.split('-');
        let Some(type_part) = parts.next() else {
            return Self::default();
        };
        let Some(id_part) = parts.next() else {
            return Self::default();
        };
        if parts.next().is_some() {
            return Self::default();
        }
        let Ok(item_id) = id_part.trim().parse::<i64>() else {
            return Self::default();
        };
        Self::new(item_id, MlParentType::from_vlc_str(type_part))
    }
}

impl fmt::Display for MLItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} - {}", self.parent_type.as_vlc_str(), self.id)
    }
}

/// Media type classification (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
    Stream,
}

/// Thumbnail generation state (`vlc_ml_thumbnail_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlThumbnailStatus {
    #[default]
    Missing,
    Available,
    Failure,
    Crash,
    PersistentFailure,
}

/// Thumbnail descriptor (`MLMedia::MLThumbnail`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlThumbnail {
    pub mrl: String,
    pub status: MlThumbnailStatus,
}

/// File role inside a medialibrary media entry (`vlc_ml_file_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlFileType {
    #[default]
    Unknown,
    Main,
    External,
    Soundtrack,
    Playlist,
    Disc,
}

/// File reference attached to a medialibrary media entry (`vlc_ml_file_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlFileEntry {
    pub file_type: MlFileType,
    pub mrl: String,
}

/// Pure-Rust representation of `MLMedia` (`mlmedia.hpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct MLMedia {
    pub id: MLItemId,
    pub title: String,
    pub file_name: String,
    pub small_thumbnail: MlThumbnail,
    pub banner_thumbnail: MlThumbnail,
    pub duration: VlcTick,
    pub progress: f64,
    pub play_count: i32,
    pub mrl: String,
    pub files: Vec<MlFileEntry>,
    pub media_type: MlMediaType,
    pub is_favorite: bool,
    pub last_played_date: i64,
}

impl Default for MLMedia {
    fn default() -> Self {
        Self {
            id: MLItemId::default(),
            title: String::new(),
            file_name: String::new(),
            small_thumbnail: MlThumbnail::default(),
            banner_thumbnail: MlThumbnail::default(),
            duration: VLC_TICK_INVALID,
            progress: 0.0,
            play_count: 0,
            mrl: String::new(),
            files: Vec::new(),
            media_type: MlMediaType::Unknown,
            is_favorite: false,
            last_played_date: 0,
        }
    }
}

impl MLMedia {
    /// Creates a new `MLMedia` with the given numeric media ID and main MRL.
    pub fn with_id_and_mrl(id: i64, mrl: impl Into<String>) -> Self {
        let mrl = mrl.into();
        let files = if mrl.is_empty() {
            Vec::new()
        } else {
            vec![MlFileEntry {
                file_type: MlFileType::Main,
                mrl: mrl.clone(),
            }]
        };
        Self {
            id: MLItemId::new(id, MlParentType::Unknown),
            mrl,
            files,
            ..Self::default()
        }
    }

    /// Sets the media duration from milliseconds (`VLCDuration::fromMS`).
    pub fn set_duration_ms(&mut self, duration_ms: i64) {
        self.duration = if duration_ms <= 0 {
            VLC_TICK_INVALID
        } else {
            vlc_tick_from_ms(duration_ms)
        };
    }

    /// Returns the item's medialibrary identifier (`MLItem::getId`).
    pub const fn get_id(&self) -> MLItemId {
        self.id
    }

    /// Returns `true` when this media has a valid medialibrary identifier.
    pub const fn valid(&self) -> bool {
        self.id.is_valid()
    }

    /// Returns the current playback position tick (`m_duration * m_progress`).
    pub fn progress_time(&self) -> VlcTick {
        if self.duration <= VLC_TICK_INVALID || self.progress <= 0.0 {
            return VLC_TICK_INVALID;
        }
        (self.duration as f64 * self.progress.clamp(0.0, 1.0)).round() as VlcTick
    }

    /// Extracts the main MRL from attached files, falling back to `self.mrl`.
    pub fn main_mrl(&self) -> Option<&str> {
        self.files
            .iter()
            .find(|f| f.file_type == MlFileType::Main && !f.mrl.is_empty())
            .map(|f| f.mrl.as_str())
            .or_else(|| (!self.mrl.is_empty()).then_some(self.mrl.as_str()))
    }
}

/// Medialibrary change notification (`vlc_ml_event_t`).
#[derive(Debug, Clone, PartialEq)]
pub enum MlEvent {
    /// `VLC_ML_EVENT_MEDIA_ADDED`
    MediaAdded { media: MLMedia },
    /// `VLC_ML_EVENT_MEDIA_UPDATED`
    MediaUpdated { entity_id: i64 },
    /// `VLC_ML_EVENT_MEDIA_DELETED`
    MediaDeleted { entity_id: i64 },
    /// Any other medialibrary event ignored by `MLMediaStore`.
    Other(i32),
}

/// Abstraction over `MediaLib` used by `MLMediaStore` to resolve media and manage event listeners.
pub trait MediaLib: Send + Sync {
    /// Looks up a media entry by its MRL (`vlc_ml_get_media_by_mrl`).
    fn get_media_by_mrl(&self, mrl: &str) -> VlcResult<Option<MLMedia>>;

    /// Looks up a media entry by its numeric ID (`vlc_ml_get_media`).
    fn get_media(&self, id: i64) -> VlcResult<Option<MLMedia>>;

    /// Registers an event listener handle (`registerEventListener`).
    fn register_event_listener(&self) -> VlcResult<MlEventCallbackId>;

    /// Unregisters a previously registered event listener handle (`unregisterEventListener`).
    fn unregister_event_listener(&self, handle: MlEventCallbackId);
}

/// RAII guard mirroring `m_ml_event_handle`'s `std::unique_ptr` custom deleter.
struct MlEventHandle {
    ml: Arc<dyn MediaLib>,
    callback_id: MlEventCallbackId,
}

impl Drop for MlEventHandle {
    fn drop(&mut self) {
        self.ml.unregister_event_listener(self.callback_id);
    }
}

/// Tracks medialibrary items by MRL and propagates live `MLMedia` updates (`MLMediaStore`).
pub struct MLMediaStore {
    ml: Arc<dyn MediaLib>,
    _ml_event_handle: Option<MlEventHandle>,
    files: HashSet<String>,
    mrls: HashMap<MLItemId, String>,
    listeners: Vec<UpdatedListener>,
}

impl fmt::Debug for MLMediaStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MLMediaStore")
            .field("files_len", &self.files.len())
            .field("mrls_len", &self.mrls.len())
            .field("listeners_len", &self.listeners.len())
            .field(
                "has_event_handle",
                &self._ml_event_handle.as_ref().map(|h| h.callback_id),
            )
            .finish()
    }
}

impl MLMediaStore {
    /// Constructs a new `MLMediaStore` bound to `ml` and registers its ML event handle.
    pub fn new(ml: Arc<dyn MediaLib>) -> Self {
        let event_handle = ml
            .register_event_listener()
            .ok()
            .map(|callback_id| MlEventHandle {
                ml: Arc::clone(&ml),
                callback_id,
            });

        Self {
            ml,
            _ml_event_handle: event_handle,
            files: HashSet::new(),
            mrls: HashMap::new(),
            listeners: Vec::new(),
        }
    }

    /// Connects a callback invoked whenever `updated(mrl, media)` is emitted.
    pub fn connect_updated<F>(&mut self, listener: F)
    where
        F: FnMut(&str, &MLMedia) + 'static,
    {
        self.listeners.push(Box::new(listener));
    }

    /// Tracks `mrl` and resolves its current `MLMedia` entry if present in the medialibrary.
    pub fn insert(&mut self, mrl: &str) {
        self.files.insert(mrl.to_string());

        if let Ok(Some(media)) = self.ml.get_media_by_mrl(mrl) {
            if media.valid() {
                self.set_media(mrl, media);
            }
        }
    }

    /// Stops tracking the media identified by `id`, removing it from both `mrls` and `files`.
    pub fn remove(&mut self, id: &MLItemId) {
        let Some(mrl) = self.mrls.remove(id) else {
            return;
        };
        self.files.remove(&mrl);
    }

    /// Clears the `MLItemId -> MRL` lookup cache (`m_mrls.clear()`).
    pub fn clear(&mut self) {
        self.mrls.clear();
    }

    /// Returns `true` if `mrl` is currently registered in this store.
    pub fn contains(&self, mrl: &str) -> bool {
        self.files.contains(mrl)
    }

    /// Returns the registered callback handle ID, if active.
    pub fn event_callback_id(&self) -> Option<MlEventCallbackId> {
        self._ml_event_handle.as_ref().map(|h| h.callback_id)
    }

    /// Returns the cached MRL for `id`, if resolved.
    pub fn mrl_for_id(&self, id: &MLItemId) -> Option<&str> {
        self.mrls.get(id).map(String::as_str)
    }

    /// Returns the number of tracked MRLs (`m_files.size()`).
    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    /// Returns the number of resolved `MLItemId -> MRL` mappings (`m_mrls.size()`).
    pub fn mrl_count(&self) -> usize {
        self.mrls.len()
    }

    /// Handles an incoming VLC medialibrary event (`MLMediaStore::onVlcMlEvent`).
    pub fn on_vlc_ml_event(&mut self, event: &MlEvent) {
        match event {
            MlEvent::MediaAdded { media } => {
                let main_mrl = media
                    .files
                    .iter()
                    .find(|file| file.file_type == MlFileType::Main && !file.mrl.is_empty())
                    .map(|file| file.mrl.clone());

                if let Some(mrl) = main_mrl {
                    self.set_media(&mrl, media.clone());
                }
            }
            MlEvent::MediaUpdated { entity_id } => {
                let id = MLItemId::new(*entity_id, MlParentType::Unknown);
                self.update(&id);
            }
            MlEvent::MediaDeleted { entity_id } => {
                let id = MLItemId::new(*entity_id, MlParentType::Unknown);
                self.remove(&id);
            }
            MlEvent::Other(_) => {}
        }
    }

    /// Refreshes the associated `MLMedia` for `id` and emits `updated` if still tracked.
    fn update(&mut self, id: &MLItemId) {
        if !self.mrls.contains_key(id) {
            return;
        }

        let media = self
            .ml
            .get_media(id.id)
            .ok()
            .flatten()
            .unwrap_or_default();

        if let Some(mrl) = self.mrls.get(id).cloned() {
            self.emit_updated(&mrl, &media);
        }
    }

    /// Associates `media` with `mrl` when `mrl` is tracked and emits `updated`.
    fn set_media(&mut self, mrl: &str, media: MLMedia) {
        if !self.files.contains(mrl) {
            return;
        }

        self.mrls.insert(media.get_id(), mrl.to_string());
        self.emit_updated(mrl, &media);
    }

    fn emit_updated(&mut self, mrl: &str, media: &MLMedia) {
        for listener in &mut self.listeners {
            listener(mrl, media);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct MockState {
        by_mrl: HashMap<String, MLMedia>,
        by_id: HashMap<i64, MLMedia>,
        next_cb_id: MlEventCallbackId,
        active_callbacks: HashSet<MlEventCallbackId>,
    }

    struct MockMediaLib {
        state: Mutex<MockState>,
    }

    impl MockMediaLib {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                state: Mutex::new(MockState::default()),
            })
        }

        fn put_media(&self, mut media: MLMedia) {
            let mut guard = self.state.lock().expect("lock poisoned");
            if let Some(main) = media.main_mrl().map(str::to_string) {
                media.mrl = main.clone();
                guard.by_mrl.insert(main, media.clone());
            }
            guard.by_id.insert(media.id.id, media);
        }

        fn active_listener_count(&self) -> usize {
            self.state.lock().expect("lock poisoned").active_callbacks.len()
        }
    }

    impl MediaLib for MockMediaLib {
        fn get_media_by_mrl(&self, mrl: &str) -> VlcResult<Option<MLMedia>> {
            let guard = self.state.lock().expect("lock poisoned");
            Ok(guard.by_mrl.get(mrl).cloned())
        }

        fn get_media(&self, id: i64) -> VlcResult<Option<MLMedia>> {
            let guard = self.state.lock().expect("lock poisoned");
            Ok(guard.by_id.get(&id).cloned())
        }

        fn register_event_listener(&self) -> VlcResult<MlEventCallbackId> {
            let mut guard = self.state.lock().expect("lock poisoned");
            guard.next_cb_id += 1;
            let id = guard.next_cb_id;
            guard.active_callbacks.insert(id);
            Ok(id)
        }

        fn unregister_event_listener(&self, handle: MlEventCallbackId) {
            let mut guard = self.state.lock().expect("lock poisoned");
            guard.active_callbacks.remove(&handle);
        }
    }

    #[test]
    fn insert_resolves_existing_media_and_unregisters_on_drop() {
        let ml = MockMediaLib::new();
        let mut media = MLMedia::with_id_and_mrl(42, "file:///movie.mkv");
        media.title = "Movie".to_string();
        media.set_duration_ms(10_000);
        media.progress = 0.25;
        assert_eq!(media.progress_time(), vlc_tick_from_ms(2_500));
        ml.put_media(media);

        let updates = Arc::new(Mutex::new(Vec::<(String, i64)>::new()));
        {
            let mut store = MLMediaStore::new(ml.clone());
            assert_eq!(ml.active_listener_count(), 1);
            assert!(store.event_callback_id().is_some());

            let updates_ref = Arc::clone(&updates);
            store.connect_updated(move |mrl, m| {
                updates_ref
                    .lock()
                    .expect("lock poisoned")
                    .push((mrl.to_string(), m.get_id().id));
            });

            store.insert("file:///movie.mkv");
            assert!(store.contains("file:///movie.mkv"));
            assert_eq!(store.mrl_count(), 1);
            assert_eq!(
                store.mrl_for_id(&MLItemId::new(42, MlParentType::Unknown)),
                Some("file:///movie.mkv")
            );
        }

        assert_eq!(ml.active_listener_count(), 0);
        let recorded = updates.lock().expect("lock poisoned");
        assert_eq!(recorded.as_slice(), &[("file:///movie.mkv".to_string(), 42)]);
    }

    #[test]
    fn ml_events_added_updated_deleted_and_clear() {
        let ml = MockMediaLib::new();
        let updates = Arc::new(Mutex::new(Vec::<(String, String)>::new()));

        let mut store = MLMediaStore::new(ml.clone());
        let updates_ref = Arc::clone(&updates);
        store.connect_updated(move |mrl, m| {
            updates_ref
                .lock()
                .expect("lock poisoned")
                .push((mrl.to_string(), m.title.clone()));
        });

        // Insert before media exists in medialibrary, then receive MediaAdded.
        store.insert("file:///song.flac");
        assert!(store.contains("file:///song.flac"));
        assert_eq!(store.mrl_count(), 0);

        let mut untracked = MLMedia::with_id_and_mrl(99, "file:///other.flac");
        untracked.title = "Ignored".to_string();
        store.on_vlc_ml_event(&MlEvent::MediaAdded { media: untracked });
        assert_eq!(store.mrl_count(), 0);

        let mut added = MLMedia::with_id_and_mrl(7, "file:///song.flac");
        added.title = "Initial".to_string();
        ml.put_media(added.clone());
        store.on_vlc_ml_event(&MlEvent::MediaAdded { media: added });
        assert_eq!(store.mrl_count(), 1);

        // Update title in mock backend and trigger MediaUpdated.
        let mut modified = MLMedia::with_id_and_mrl(7, "file:///song.flac");
        modified.title = "Updated Title".to_string();
        ml.put_media(modified);
        store.on_vlc_ml_event(&MlEvent::MediaUpdated { entity_id: 7 });

        // Delete via MediaDeleted removes from both mrls and files.
        store.on_vlc_ml_event(&MlEvent::MediaDeleted { entity_id: 7 });
        assert!(!store.contains("file:///song.flac"));
        assert_eq!(store.mrl_count(), 0);

        // clear() clears m_mrls while keeping inserted m_files intact.
        store.insert("file:///song.flac");
        assert_eq!(store.mrl_count(), 1);
        store.clear();
        assert_eq!(store.mrl_count(), 0);
        assert!(store.contains("file:///song.flac"));

        let log = updates.lock().expect("lock poisoned");
        assert_eq!(
            log.as_slice(),
            &[
                ("file:///song.flac".to_string(), "Initial".to_string()),
                ("file:///song.flac".to_string(), "Updated Title".to_string()),
                ("file:///song.flac".to_string(), "Updated Title".to_string()),
            ]
        );
    }

    #[test]
    fn ml_item_id_roundtrip_and_validity() {
        let id = MLItemId::new(123, MlParentType::Album);
        assert!(id.is_valid());
        assert!(id.has_parent());
        assert_eq!(id.to_string(), "VLC_ML_PARENT_ALBUM - 123");
        assert_eq!(MLItemId::from_serialized(&id.to_string()), id);

        let invalid = MLItemId::default();
        assert!(!invalid.is_valid());
        assert!(!invalid.has_parent());
        assert_eq!(MLItemId::from_serialized("bad-format-here"), invalid);
    }
}
