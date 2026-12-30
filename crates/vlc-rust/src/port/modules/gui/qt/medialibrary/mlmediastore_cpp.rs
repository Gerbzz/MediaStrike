//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlmediastore.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/medialibrary/mlmediastore.cpp` (and companion declarations in
//!   `modules/gui/qt/medialibrary/mlmediastore.hpp`)
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Authors: Prince Gupta <guptaprince8832@gmail.com>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later

use std::collections::{HashMap, HashSet, VecDeque};

use crate::prelude::*;

/// Named task queue used by `MLMediaStore::update` to serialize overlapping updates
/// for the same media item (`UPDATE_QUEUE` in `mlmediastore.cpp`).
pub const UPDATE_QUEUE: &str = "MLMEDIASTORE_UPDATEQUEUE";

/// Sentinel ID representing an invalid `MLItemId` (`INVALID_MLITEMID_ID` in `mlqmltypes.hpp`).
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Parent category associated with a medialibrary item (`vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlParentType {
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
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MLItemId {
    pub id: i64,
    pub parent_type: VlcMlParentType,
}

impl Default for MLItemId {
    fn default() -> Self {
        Self {
            id: INVALID_MLITEMID_ID,
            parent_type: VlcMlParentType::Unknown,
        }
    }
}

impl MLItemId {
    pub const fn new(id: i64, parent_type: VlcMlParentType) -> Self {
        Self { id, parent_type }
    }

    pub const fn is_valid(&self) -> bool {
        self.id != INVALID_MLITEMID_ID
    }

    pub const fn has_parent(&self) -> bool {
        !matches!(self.parent_type, VlcMlParentType::Unknown)
    }
}

/// File role within a medialibrary media entry (`vlc_ml_file_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlFileType {
    #[default]
    Unknown,
    Main,
    Soundtrack,
    Subtitles,
    Disc,
    Playlist,
}

/// Single file reference attached to a medialibrary media (`vlc_ml_file_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMlFile {
    pub mrl: String,
    pub file_type: VlcMlFileType,
}

impl VlcMlFile {
    pub fn new(mrl: impl Into<String>, file_type: VlcMlFileType) -> Self {
        Self {
            mrl: mrl.into(),
            file_type,
        }
    }
}

/// Media classification (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
    External,
}

/// Thumbnail generation status (`vlc_ml_thumbnail_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlThumbnailStatus {
    #[default]
    Missing,
    Available,
    Failure,
    PersistentFailure,
    Crash,
}

/// Thumbnail descriptor (`MLMedia::MLThumbnail`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MLThumbnail {
    pub mrl: String,
    pub status: VlcMlThumbnailStatus,
}

/// Upstream `vlc_ml_media_t` snapshot returned by medialibrary queries and creation events.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlMedia {
    pub id: i64,
    pub title: String,
    pub filename: String,
    pub duration_ms: i64,
    pub progress: f64,
    pub play_count: u32,
    pub media_type: VlcMlMediaType,
    pub is_favorite: bool,
    pub last_played_date: i64,
    pub small_thumbnail: MLThumbnail,
    pub banner_thumbnail: MLThumbnail,
    pub files: Vec<VlcMlFile>,
}

/// Qt-layer media item wrapper (`MLMedia`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MLMedia {
    id: MLItemId,
    title: String,
    file_name: String,
    small_thumbnail: MLThumbnail,
    banner_thumbnail: MLThumbnail,
    duration: VlcTick,
    progress: f64,
    play_count: u32,
    mrl: String,
    media_type: VlcMlMediaType,
    is_favorite: bool,
    last_played_date: i64,
}

impl MLMedia {
    /// Constructs an invalid, empty `MLMedia`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Converts a `VlcMlMedia` record into an `MLMedia` matching `MLMedia(const vlc_ml_media_t*)`.
    pub fn from_vlc_media(media: &VlcMlMedia) -> Self {
        let resolve_thumbnail = |thumb: &MLThumbnail| MLThumbnail {
            mrl: if thumb.status == VlcMlThumbnailStatus::Available {
                thumb.mrl.clone()
            } else {
                String::new()
            },
            status: thumb.status,
        };

        let main_mrl = media
            .files
            .iter()
            .find(|f| f.file_type == VlcMlFileType::Main)
            .map(|f| f.mrl.clone())
            .unwrap_or_default();

        Self {
            id: MLItemId::new(media.id, VlcMlParentType::Unknown),
            title: media.title.clone(),
            file_name: media.filename.clone(),
            small_thumbnail: resolve_thumbnail(&media.small_thumbnail),
            banner_thumbnail: resolve_thumbnail(&media.banner_thumbnail),
            duration: vlc_tick_from_ms(media.duration_ms),
            progress: media.progress,
            play_count: media.play_count,
            mrl: main_mrl,
            media_type: media.media_type,
            is_favorite: media.is_favorite,
            last_played_date: media.last_played_date,
        }
    }

    pub const fn id(&self) -> MLItemId {
        self.id
    }

    pub const fn valid(&self) -> bool {
        self.id.is_valid()
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    pub const fn duration(&self) -> VlcTick {
        self.duration
    }

    pub const fn duration_ms(&self) -> i64 {
        ms_from_vlc_tick(self.duration)
    }

    pub const fn progress(&self) -> f64 {
        self.progress
    }

    pub fn progress_time(&self) -> VlcTick {
        ((self.duration as f64) * self.progress) as VlcTick
    }

    pub const fn play_count(&self) -> u32 {
        self.play_count
    }

    pub fn mrl(&self) -> &str {
        &self.mrl
    }

    pub const fn media_type(&self) -> VlcMlMediaType {
        self.media_type
    }

    pub const fn is_favorite(&self) -> bool {
        self.is_favorite
    }

    pub fn set_is_favorite(&mut self, is_favorite: bool) {
        self.is_favorite = is_favorite;
    }

    pub const fn last_played_date(&self) -> i64 {
        self.last_played_date
    }

    pub fn small_cover(&self) -> (&str, VlcMlThumbnailStatus) {
        (&self.small_thumbnail.mrl, self.small_thumbnail.status)
    }

    pub fn banner_cover(&self) -> (&str, VlcMlThumbnailStatus) {
        (&self.banner_thumbnail.mrl, self.banner_thumbnail.status)
    }
}

/// Medialibrary notification event (`vlc_ml_event_t`).
#[derive(Debug, Clone, PartialEq)]
pub enum VlcMlEvent {
    MediaAdded(VlcMlMedia),
    MediaUpdated { entity_id: i64 },
    MediaDeleted { entity_id: i64 },
    Other,
}

/// Opaque handle returned when registering an event listener with `MediaLibBackend`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MlEventHandle(pub u64);

/// Abstraction over `MediaLib` / `vlc_medialibrary_t` operations required by `MLMediaStore`.
pub trait MediaLibBackend {
    fn register_event_listener(&mut self) -> VlcResult<MlEventHandle>;
    fn unregister_event_listener(&mut self, handle: MlEventHandle);
    fn get_media_by_mrl(&self, mrl: &str) -> VlcResult<Option<VlcMlMedia>>;
    fn get_media(&self, id: i64) -> VlcResult<Option<VlcMlMedia>>;
}

/// Queued work item scheduled on the medialibrary worker thread (`runOnMLThread`).
#[derive(Debug, Clone, PartialEq)]
enum MlTask {
    LookupByMrl {
        mrl: String,
    },
    LookupById {
        id: MLItemId,
        queue: &'static str,
    },
}

/// Queued work item scheduled on the UI thread (`QMetaObject::invokeMethod` / `runOnMLThread` UI callback).
#[derive(Debug, Clone, PartialEq)]
enum UiTask {
    FinishInsert { mrl: String, media: MLMedia },
    SetMedia { mrl: String, media: MLMedia },
    Update { id: MLItemId },
    FinishUpdate { id: MLItemId, media: MLMedia },
    Remove { id: MLItemId },
}

/// Listener invoked whenever a tracked media item is updated (`updated(mrl, media)` signal).
pub type UpdatedCallback = Box<dyn FnMut(&str, &MLMedia)>;

/// Stores and tracks `MLMedia` entries by MRL and `MLItemId`, reacting to medialibrary
/// creation, update, and deletion events (`MLMediaStore`).
pub struct MLMediaStore<B: MediaLibBackend> {
    ml: B,
    ml_event_handle: Option<MlEventHandle>,
    /// Set of MRLs tracked by this store to handle media creation events (`m_files`).
    files: HashSet<String>,
    /// Map from `MLItemId` to MRL for fast lookup on medialibrary events (`m_mrls`).
    mrls: HashMap<MLItemId, String>,
    /// Pending medialibrary thread tasks.
    pending_ml_tasks: VecDeque<MlTask>,
    /// Pending UI thread tasks.
    pending_ui_tasks: VecDeque<UiTask>,
    /// Registered `updated` signal listeners.
    updated_listeners: Vec<UpdatedCallback>,
}

impl<B: MediaLibBackend> MLMediaStore<B> {
    /// Creates a new `MLMediaStore` and registers its event listener on `ml`.
    pub fn new(mut ml: B) -> VlcResult<Self> {
        let handle = ml.register_event_listener()?;
        Ok(Self {
            ml,
            ml_event_handle: Some(handle),
            files: HashSet::new(),
            mrls: HashMap::new(),
            pending_ml_tasks: VecDeque::new(),
            pending_ui_tasks: VecDeque::new(),
            updated_listeners: Vec::new(),
        })
    }

    /// Connects a callback to the `updated(mrl, media)` signal.
    pub fn connect_updated<F>(&mut self, listener: F)
    where
        F: FnMut(&str, &MLMedia) + 'static,
    {
        self.updated_listeners.push(Box::new(listener));
    }

    /// Returns a shared reference to the underlying medialibrary backend.
    pub fn backend(&self) -> &B {
        &self.ml
    }

    /// Returns a mutable reference to the underlying medialibrary backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.ml
    }

    /// Inserts `mrl` into the tracked set and schedules a medialibrary lookup by MRL.
    /// Call `flush()` (or `flush_ml_tasks()` / `flush_ui_tasks()`) to drive queued tasks.
    pub fn insert(&mut self, mrl: impl Into<String>) {
        let mrl = mrl.into();
        self.files.insert(mrl.clone());
        self.pending_ml_tasks.push_back(MlTask::LookupByMrl { mrl });
    }

    /// Removes the media item identified by `id` from both `m_mrls` and `m_files`.
    pub fn remove(&mut self, id: &MLItemId) {
        if let Some(mrl) = self.mrls.remove(id) {
            self.files.remove(&mrl);
        }
    }

    /// Clears the `MLItemId -> MRL` mapping (`m_mrls.clear()` in `mlmediastore.cpp`).
    pub fn clear(&mut self) {
        self.mrls.clear();
    }

    /// Returns `true` if `mrl` is currently tracked in `m_files`.
    pub fn contains(&self, mrl: &str) -> bool {
        self.files.contains(mrl)
    }

    /// Returns the tracked MRL for `id`, if present.
    pub fn mrl_for_id(&self, id: &MLItemId) -> Option<&str> {
        self.mrls.get(id).map(String::as_str)
    }

    /// Number of ID-to-MRL mappings currently stored.
    pub fn mapped_len(&self) -> usize {
        self.mrls.len()
    }

    /// Number of MRLs currently tracked in `files`.
    pub fn tracked_files_len(&self) -> usize {
        self.files.len()
    }

    /// Handles an incoming medialibrary event (`MLMediaStore::onVlcMlEvent`).
    pub fn on_vlc_ml_event(&mut self, event: &VlcMlEvent) {
        match event {
            VlcMlEvent::MediaAdded(media) => {
                let Some(main_file) = media
                    .files
                    .iter()
                    .find(|file| file.file_type == VlcMlFileType::Main)
                else {
                    return;
                };

                if main_file.mrl.is_empty() {
                    return;
                }

                let mrl = main_file.mrl.clone();
                let ml_media = MLMedia::from_vlc_media(media);
                self.pending_ui_tasks
                    .push_back(UiTask::SetMedia { mrl, media: ml_media });
            }
            VlcMlEvent::MediaUpdated { entity_id } => {
                let id = MLItemId::new(*entity_id, VlcMlParentType::Unknown);
                self.pending_ui_tasks.push_back(UiTask::Update { id });
            }
            VlcMlEvent::MediaDeleted { entity_id } => {
                let id = MLItemId::new(*entity_id, VlcMlParentType::Unknown);
                self.pending_ui_tasks.push_back(UiTask::Remove { id });
            }
            VlcMlEvent::Other => {}
        }
    }

    /// Executes all currently queued medialibrary-thread tasks and enqueues their
    /// corresponding UI-thread continuations.
    pub fn flush_ml_tasks(&mut self) -> VlcResult<usize> {
        let mut processed = 0;
        while let Some(task) = self.pending_ml_tasks.pop_front() {
            match task {
                MlTask::LookupByMrl { mrl } => {
                    let media = match self.ml.get_media_by_mrl(&mrl)? {
                        Some(m) => MLMedia::from_vlc_media(&m),
                        None => MLMedia::new(),
                    };
                    self.pending_ui_tasks
                        .push_back(UiTask::FinishInsert { mrl, media });
                }
                MlTask::LookupById { id, queue } => {
                    debug_assert_eq!(queue, UPDATE_QUEUE);
                    let media = match self.ml.get_media(id.id)? {
                        Some(m) => MLMedia::from_vlc_media(&m),
                        None => MLMedia::new(),
                    };
                    self.pending_ui_tasks
                        .push_back(UiTask::FinishUpdate { id, media });
                }
            }
            processed += 1;
        }
        Ok(processed)
    }

    /// Executes all currently queued UI-thread tasks.
    pub fn flush_ui_tasks(&mut self) -> usize {
        let mut processed = 0;
        while let Some(task) = self.pending_ui_tasks.pop_front() {
            match task {
                UiTask::FinishInsert { mrl, media } => {
                    if media.valid() {
                        self.set_media(mrl, media);
                    }
                }
                UiTask::SetMedia { mrl, media } => {
                    self.set_media(mrl, media);
                }
                UiTask::Update { id } => {
                    self.update(id);
                }
                UiTask::FinishUpdate { id, media } => {
                    if let Some(mrl) = self.mrls.get(&id).cloned() {
                        self.emit_updated(&mrl, &media);
                    }
                }
                UiTask::Remove { id } => {
                    self.remove(&id);
                }
            }
            processed += 1;
        }
        processed
    }

    /// Drives both UI and medialibrary queues until no pending tasks remain.
    pub fn flush(&mut self) -> VlcResult<usize> {
        let mut total = 0;
        loop {
            let ui_count = self.flush_ui_tasks();
            let ml_count = self.flush_ml_tasks()?;
            total += ui_count + ml_count;
            if ui_count == 0 && ml_count == 0 && self.pending_ui_tasks.is_empty() {
                break;
            }
        }
        Ok(total)
    }

    /// Returns the number of queued medialibrary tasks waiting to run.
    pub fn pending_ml_count(&self) -> usize {
        self.pending_ml_tasks.len()
    }

    /// Returns the number of queued UI tasks waiting to run.
    pub fn pending_ui_count(&self) -> usize {
        self.pending_ui_tasks.len()
    }

    /// Schedules an update lookup for `id` if it is currently mapped (`MLMediaStore::update`).
    fn update(&mut self, id: MLItemId) {
        if !self.mrls.contains_key(&id) {
            return;
        }

        self.pending_ml_tasks.push_back(MlTask::LookupById {
            id,
            queue: UPDATE_QUEUE,
        });
    }

    /// Associates `media` with `mrl` and emits `updated` if `mrl` is tracked (`MLMediaStore::setMedia`).
    fn set_media(&mut self, mrl: String, media: MLMedia) {
        if !self.files.contains(&mrl) {
            return;
        }

        self.mrls.insert(media.id(), mrl.clone());
        self.emit_updated(&mrl, &media);
    }

    fn emit_updated(&mut self, mrl: &str, media: &MLMedia) {
        for listener in &mut self.updated_listeners {
            listener(mrl, media);
        }
    }
}

impl<B: MediaLibBackend> Drop for MLMediaStore<B> {
    fn drop(&mut self) {
        if let Some(handle) = self.ml_event_handle.take() {
            self.ml.unregister_event_listener(handle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct MockMediaLib {
        by_id: HashMap<i64, VlcMlMedia>,
        next_handle: u64,
        active_handles: Rc<RefCell<Vec<MlEventHandle>>>,
    }

    impl MockMediaLib {
        fn insert_record(&mut self, media: VlcMlMedia) {
            self.by_id.insert(media.id, media);
        }
    }

    impl MediaLibBackend for MockMediaLib {
        fn register_event_listener(&mut self) -> VlcResult<MlEventHandle> {
            self.next_handle += 1;
            let handle = MlEventHandle(self.next_handle);
            self.active_handles.borrow_mut().push(handle);
            Ok(handle)
        }

        fn unregister_event_listener(&mut self, handle: MlEventHandle) {
            self.active_handles.borrow_mut().retain(|h| *h != handle);
        }

        fn get_media_by_mrl(&self, mrl: &str) -> VlcResult<Option<VlcMlMedia>> {
            Ok(self
                .by_id
                .values()
                .find(|m| {
                    m.files
                        .iter()
                        .any(|f| f.file_type == VlcMlFileType::Main && f.mrl == mrl)
                })
                .cloned())
        }

        fn get_media(&self, id: i64) -> VlcResult<Option<VlcMlMedia>> {
            Ok(self.by_id.get(&id).cloned())
        }
    }

    fn sample_media(id: i64, mrl: &str, title: &str) -> VlcMlMedia {
        VlcMlMedia {
            id,
            title: title.to_string(),
            filename: "clip.mkv".to_string(),
            duration_ms: 12_500,
            progress: 0.5,
            play_count: 2,
            media_type: VlcMlMediaType::Video,
            is_favorite: true,
            last_played_date: 1_700_000_000,
            small_thumbnail: MLThumbnail {
                mrl: "file:///thumb.jpg".to_string(),
                status: VlcMlThumbnailStatus::Available,
            },
            banner_thumbnail: MLThumbnail {
                mrl: "file:///ignored.jpg".to_string(),
                status: VlcMlThumbnailStatus::Missing,
            },
            files: vec![
                VlcMlFile::new("file:///sub.srt", VlcMlFileType::Subtitles),
                VlcMlFile::new(mrl, VlcMlFileType::Main),
            ],
        }
    }

    #[test]
    fn insert_resolves_media_and_unregisters_listener_on_drop() {
        let active_handles = Rc::new(RefCell::new(Vec::new()));
        let mut backend = MockMediaLib {
            active_handles: Rc::clone(&active_handles),
            ..Default::default()
        };
        backend.insert_record(sample_media(10, "file:///video.mkv", "Intro"));

        let emitted: Rc<RefCell<Vec<(String, MLMedia)>>> = Rc::new(RefCell::new(Vec::new()));
        {
            let mut store = MLMediaStore::new(backend).expect("store creation should succeed");
            assert_eq!(active_handles.borrow().len(), 1);

            let emitted_clone = Rc::clone(&emitted);
            store.connect_updated(move |mrl, media| {
                emitted_clone
                    .borrow_mut()
                    .push((mrl.to_string(), media.clone()));
            });

            store.insert("file:///video.mkv");
            store.insert("file:///missing.mkv");
            assert!(store.contains("file:///video.mkv"));
            assert!(store.contains("file:///missing.mkv"));

            store.flush().expect("flush should succeed");

            let events = emitted.borrow();
            assert_eq!(events.len(), 1);
            assert_eq!(events[0].0, "file:///video.mkv");
            assert_eq!(events[0].1.id(), MLItemId::new(10, VlcMlParentType::Unknown));
            assert_eq!(events[0].1.duration(), vlc_tick_from_ms(12_500));
            assert_eq!(events[0].1.banner_cover().0, "");
            assert_eq!(store.mapped_len(), 1);
        }

        assert!(active_handles.borrow().is_empty());
    }

    #[test]
    fn ml_events_add_update_and_delete_tracked_items() {
        let mut backend = MockMediaLib::default();
        backend.insert_record(sample_media(7, "file:///track.flac", "Track 1"));
        let mut store = MLMediaStore::new(backend).expect("store creation");

        let emitted: Rc<RefCell<Vec<(String, String)>>> = Rc::new(RefCell::new(Vec::new()));
        let emitted_clone = Rc::clone(&emitted);
        store.connect_updated(move |mrl, media| {
            emitted_clone
                .borrow_mut()
                .push((mrl.to_string(), media.title().to_string()));
        });

        // Untracked MRL added by ML event must be ignored by setMedia.
        store.on_vlc_ml_event(&VlcMlEvent::MediaAdded(sample_media(
            99,
            "file:///untracked.mp3",
            "Ignored",
        )));
        store.flush().expect("flush");
        assert!(emitted.borrow().is_empty());

        // Tracked MRL added via MediaAdded event (without prior ML query match) is mapped.
        store.insert("file:///late.mp4");
        store.flush().expect("flush initial missing lookup");
        assert!(emitted.borrow().is_empty());

        store.on_vlc_ml_event(&VlcMlEvent::MediaAdded(sample_media(
            42,
            "file:///late.mp4",
            "Late Arrival",
        )));
        store.flush().expect("flush media added");
        assert_eq!(
            store.mrl_for_id(&MLItemId::new(42, VlcMlParentType::Unknown)),
            Some("file:///late.mp4")
        );

        // Update event fetches fresh record from backend and emits updated.
        store
            .backend_mut()
            .insert_record(sample_media(42, "file:///late.mp4", "Updated Title"));
        store.on_vlc_ml_event(&VlcMlEvent::MediaUpdated { entity_id: 42 });
        store.flush().expect("flush media updated");

        assert_eq!(
            emitted.borrow().as_slice(),
            &[
                ("file:///late.mp4".to_string(), "Late Arrival".to_string()),
                ("file:///late.mp4".to_string(), "Updated Title".to_string()),
            ]
        );

        // Deletion removes from both m_mrls and m_files.
        store.on_vlc_ml_event(&VlcMlEvent::MediaDeleted { entity_id: 42 });
        store.flush().expect("flush media deleted");
        assert!(!store.contains("file:///late.mp4"));
        assert_eq!(store.mapped_len(), 0);
    }

    #[test]
    fn remove_during_inflight_update_suppresses_stale_emit() {
        let mut backend = MockMediaLib::default();
        backend.insert_record(sample_media(5, "file:///a.mkv", "Alpha"));
        let mut store = MLMediaStore::new(backend).expect("store creation");

        let update_count = Rc::new(RefCell::new(0usize));
        let count_clone = Rc::clone(&update_count);
        store.connect_updated(move |_, _| {
            *count_clone.borrow_mut() += 1;
        });

        store.insert("file:///a.mkv");
        store.flush().expect("initial insert flush");
        assert_eq!(*update_count.borrow(), 1);

        // Trigger update: UI task -> ML lookup -> UI FinishUpdate task.
        store.on_vlc_ml_event(&VlcMlEvent::MediaUpdated { entity_id: 5 });
        assert_eq!(store.flush_ui_tasks(), 1);
        assert_eq!(store.flush_ml_tasks().expect("ml task"), 1);
        assert_eq!(store.pending_ui_count(), 1);

        // Remove the item before FinishUpdate executes on the UI thread.
        store.remove(&MLItemId::new(5, VlcMlParentType::Unknown));
        assert_eq!(store.flush_ui_tasks(), 1);
        assert_eq!(*update_count.borrow(), 1);
    }

    #[test]
    fn clear_empties_id_map_and_ignores_events_without_main_file() {
        let mut backend = MockMediaLib::default();
        backend.insert_record(sample_media(11, "file:///b.mkv", "Beta"));
        let mut store = MLMediaStore::new(backend).expect("store creation");

        store.insert("file:///b.mkv");
        store.flush().expect("flush");
        assert_eq!(store.mapped_len(), 1);

        // MediaAdded with no main file or empty MRL does not enqueue anything.
        store.on_vlc_ml_event(&VlcMlEvent::MediaAdded(VlcMlMedia {
            id: 12,
            files: vec![VlcMlFile::new("file:///sub.ass", VlcMlFileType::Subtitles)],
            ..Default::default()
        }));
        store.on_vlc_ml_event(&VlcMlEvent::MediaAdded(VlcMlMedia {
            id: 13,
            files: vec![VlcMlFile::new("", VlcMlFileType::Main)],
            ..Default::default()
        }));
        assert_eq!(store.pending_ui_count(), 0);

        store.clear();
        assert_eq!(store.mapped_len(), 0);
        assert!(store.contains("file:///b.mkv"));
    }
}
