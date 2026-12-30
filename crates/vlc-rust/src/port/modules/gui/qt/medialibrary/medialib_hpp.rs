//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/medialib.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/medialibrary/medialib.hpp` (approx. 208 LOC)
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with MediaStrike pure-Rust port provenance)
//!
//! This module provides the QML-facing `MediaLib` controller facade, `MlItemId`
//! serialization/deserialization, playlist insertion/append adapters, medialibrary
//! event handling (`onMediaLibraryEvent`), and `ThreadRunner` asynchronous task
//! scheduling with target-lifetime cancellation.

use std::any::Any;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use crate::prelude::*;

/// Sentinel ID for an invalid or unset media library item (`INVALID_MLITEMID_ID`).
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Parent category of a media library item (`vlc_ml_parent_type`).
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
    /// Returns the upstream `VLC_ML_PARENT_*` identifier string.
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

    /// Parses an upstream `VLC_ML_PARENT_*` string into `MlParentType`.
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

/// Identifier of an item or parent collection in the VLC media library (`MLItemId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MlItemId {
    pub id: i64,
    pub parent_type: MlParentType,
}

impl Ord for MlItemId {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.id
            .cmp(&other.id)
            .then_with(|| self.parent_type.cmp(&other.parent_type))
    }
}

impl PartialOrd for MlItemId {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl MlItemId {
    /// Creates a new `MlItemId`.
    pub const fn new(id: i64, parent_type: MlParentType) -> Self {
        Self { id, parent_type }
    }

    /// Returns `true` if `id != INVALID_MLITEMID_ID`.
    pub const fn is_valid(self) -> bool {
        self.id != INVALID_MLITEMID_ID
    }

    /// Returns `true` if `parent_type != MlParentType::Unknown`.
    pub const fn has_parent(self) -> bool {
        !matches!(self.parent_type, MlParentType::Unknown)
    }

    /// Serializes as `"<TYPE> - <id>"` matching `MLItemId::toString()`.
    pub fn to_serialized_string(self) -> String {
        format!("{} - {}", self.parent_type.as_vlc_str(), self.id)
    }

    /// Parses `"<TYPE> - <id>"` matching `MLItemId::fromString()`.
    pub fn from_serialized_string(serialized_id: &str) -> Self {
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
        Self {
            id: item_id,
            parent_type: MlParentType::from_vlc_str(type_part),
        }
    }
}

impl std::fmt::Display for MlItemId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} - {}", self.parent_type.as_vlc_str(), self.id)
    }
}

/// Playlist entry produced when resolving media library items or MRLs (`vlc::playlist::Media`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistMedia {
    pub mrl: String,
    pub title: String,
    pub options: Vec<String>,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl PlaylistMedia {
    /// Creates a `PlaylistMedia` from an MRL, title, and option list.
    pub fn new(
        mrl: impl Into<String>,
        title: impl Into<String>,
        options: Vec<String>,
    ) -> Self {
        Self {
            mrl: mrl.into(),
            title: title.into(),
            options,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Dynamic variant argument accepted by `QVariantList` playlist operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaylistItemArg {
    Url { mrl: String, file_name: String },
    Mrl(String),
    ItemId(MlItemId),
}

/// Action dispatched to the playlist controller (`vlc::playlist::PlaylistController`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaylistAction {
    Append {
        medias: Vec<PlaylistMedia>,
        start_playing: bool,
    },
    Insert {
        index: usize,
        medias: Vec<PlaylistMedia>,
    },
}

/// Sink receiving playlist mutations from `MediaLib`.
pub trait PlaylistControllerSink {
    fn append(&mut self, medias: Vec<PlaylistMedia>, start_playing: bool);
    fn insert(&mut self, index: usize, medias: Vec<PlaylistMedia>);
}

/// Default in-memory playlist controller sink recording actions and current playlist items.
#[derive(Debug, Default, Clone)]
pub struct InMemoryPlaylistController {
    pub items: Vec<PlaylistMedia>,
    pub actions: Vec<PlaylistAction>,
    pub playing: bool,
}

impl PlaylistControllerSink for InMemoryPlaylistController {
    fn append(&mut self, medias: Vec<PlaylistMedia>, start_playing: bool) {
        self.actions.push(PlaylistAction::Append {
            medias: medias.clone(),
            start_playing,
        });
        self.items.extend(medias);
        if start_playing && !self.items.is_empty() {
            self.playing = true;
        }
    }

    fn insert(&mut self, index: usize, medias: Vec<PlaylistMedia>) {
        self.actions.push(PlaylistAction::Insert {
            index,
            medias: medias.clone(),
        });
        let pos = index.min(self.items.len());
        self.items.splice(pos..pos, medias);
    }
}

/// Backend abstraction over `vlc_medialibrary_t`.
pub trait MediaLibraryBackend {
    fn get_input_item(&self, id: i64) -> Option<PlaylistMedia>;
    fn list_media_of(&self, parent_type: MlParentType, parent_id: i64) -> Vec<i64>;
    fn reload_folder(&mut self, entry_point: Option<&str>) -> VlcResult<()>;
}

/// In-memory `vlc_medialibrary_t` implementation suitable for testing and standalone routing.
#[derive(Debug, Default, Clone)]
pub struct InMemoryMediaLibrary {
    pub items: BTreeMap<i64, PlaylistMedia>,
    pub collections: BTreeMap<(MlParentType, i64), Vec<i64>>,
    pub reload_requests: Vec<Option<String>>,
}

impl InMemoryMediaLibrary {
    pub fn insert_media(&mut self, id: i64, media: PlaylistMedia) {
        self.items.insert(id, media);
    }

    pub fn insert_collection(
        &mut self,
        parent_type: MlParentType,
        parent_id: i64,
        media_ids: Vec<i64>,
    ) {
        self.collections.insert((parent_type, parent_id), media_ids);
    }
}

impl MediaLibraryBackend for InMemoryMediaLibrary {
    fn get_input_item(&self, id: i64) -> Option<PlaylistMedia> {
        self.items.get(&id).cloned()
    }

    fn list_media_of(&self, parent_type: MlParentType, parent_id: i64) -> Vec<i64> {
        self.collections
            .get(&(parent_type, parent_id))
            .cloned()
            .unwrap_or_default()
    }

    fn reload_folder(&mut self, entry_point: Option<&str>) -> VlcResult<()> {
        self.reload_requests
            .push(entry_point.map(ToOwned::to_owned));
        Ok(())
    }
}

/// Status of a task run on `ThreadRunner` (`ThreadRunner::MLTaskStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MlTaskStatus {
    Succeed,
    Canceled,
}

/// Identifier of a scheduled task (`quint64`).
pub type MlTaskId = u64;

/// Opaque lifetime/cancellation target identifier representing a `const QObject*`.
pub type MlTargetId = u64;

/// Events emitted by `vlc_medialibrary_t` (`vlc_ml_event_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MlEvent {
    ParsingProgressUpdated { percent: u32 },
    DiscoveryStarted,
    DiscoveryProgress { entry_point: String },
    DiscoveryCompleted,
    BackgroundIdleChanged { idle: bool },
    Other,
}

/// Qt signals emitted by `MediaLib`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MlSignal {
    DiscoveryStarted,
    DiscoveryCompleted,
    ParsingProgressChanged(u32),
    DiscoveryEntryPointChanged(String),
    DiscoveryPendingChanged(bool),
    IdleChanged(bool),
}

/// Handle returned by `MediaLib::register_event_listener`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct MlEventListenerId(pub u64);

/// Event callback function type mirroring `void (*callback)(void*, const vlc_ml_event_t*)`.
pub type MlEventCallback = Arc<dyn Fn(&MlEvent) + Send + Sync>;

type BoxedMlWork = Box<dyn FnOnce(&mut dyn MediaLibraryBackend) -> Box<dyn Any> + Send>;
type BoxedUiWork = Box<dyn FnOnce(MlTaskId, Box<dyn Any>, &mut MediaLibState, &mut dyn PlaylistControllerSink)>;

struct QueuedTask {
    id: MlTaskId,
    target: MlTargetId,
    queue: Option<String>,
    canceled: Arc<AtomicBool>,
    ml_work: BoxedMlWork,
    ui_work: Option<BoxedUiWork>,
}

/// Task scheduler mirroring `ThreadRunner` for executing medialibrary operations off the UI thread.
///
/// Tasks targeting the same `queue` execute in strict FIFO order; tasks without a queue run
/// independently. Tasks bound to a `target` are skipped/canceled if `cancel_task` or
/// `cancel_target` is invoked before UI callback delivery.
pub struct ThreadRunner {
    shutting_down: bool,
    next_task_id: MlTaskId,
    max_thread_count: usize,
    pending_unbounded: VecDeque<QueuedTask>,
    serial_queues: BTreeMap<String, VecDeque<QueuedTask>>,
    active_targets: HashMap<MlTaskId, (MlTargetId, Arc<AtomicBool>)>,
}

impl Default for ThreadRunner {
    fn default() -> Self {
        Self::new()
    }
}

impl ThreadRunner {
    pub fn new() -> Self {
        Self {
            shutting_down: false,
            next_task_id: 1,
            max_thread_count: 4,
            pending_unbounded: VecDeque::new(),
            serial_queues: BTreeMap::new(),
            active_targets: HashMap::new(),
        }
    }

    pub fn set_max_thread_count(&mut self, count: usize) {
        self.max_thread_count = count.max(1);
    }

    pub fn max_thread_count(&self) -> usize {
        self.max_thread_count
    }

    pub fn is_shutting_down(&self) -> bool {
        self.shutting_down
    }

    /// Marks the runner as shutting down and cancels all pending tasks (`ThreadRunner::destroy`).
    pub fn destroy(&mut self) {
        self.shutting_down = true;
        for (_, canceled) in self.active_targets.values() {
            canceled.store(true, Ordering::Release);
        }
        self.pending_unbounded.clear();
        self.serial_queues.clear();
        self.active_targets.clear();
    }

    /// Cancels a specific task associated with `target` (`ThreadRunner::cancelTask`).
    pub fn cancel_task(&mut self, target: MlTargetId, task_id: MlTaskId) -> bool {
        if let Some((task_target, canceled)) = self.active_targets.get(&task_id) {
            if *task_target == target {
                canceled.store(true, Ordering::Release);
                return true;
            }
        }
        false
    }

    /// Cancels all tasks belonging to a destroyed `QObject` target (`runOnThreadTargetDestroyed`).
    pub fn cancel_target(&mut self, target: MlTargetId) -> usize {
        let mut count = 0;
        for (task_target, canceled) in self.active_targets.values() {
            if *task_target == target {
                canceled.store(true, Ordering::Release);
                count += 1;
            }
        }
        count
    }

    /// Enqueues a typed context task returning its assigned `MlTaskId` (or `0` when shutting down).
    pub fn enqueue<Ctx, F, U>(
        &mut self,
        target: MlTargetId,
        ml_fun: F,
        ui_fun: Option<U>,
        queue: Option<&str>,
    ) -> MlTaskId
    where
        Ctx: Default + 'static,
        F: FnOnce(&mut dyn MediaLibraryBackend, &mut Ctx) + Send + 'static,
        U: FnOnce(MlTaskId, &mut Ctx, &mut MediaLibState, &mut dyn PlaylistControllerSink) + 'static,
    {
        if self.shutting_down {
            return 0;
        }

        let task_id = self.next_task_id;
        self.next_task_id += 1;

        let canceled = Arc::new(AtomicBool::new(false));
        self.active_targets
            .insert(task_id, (target, Arc::clone(&canceled)));

        let ml_work: BoxedMlWork = Box::new(move |ml| {
            let mut ctx = Ctx::default();
            ml_fun(ml, &mut ctx);
            Box::new(ctx)
        });

        let ui_work: Option<BoxedUiWork> = ui_fun.map(|cb| {
            let boxed: BoxedUiWork = Box::new(move |id, raw_ctx, state, playlist| {
                if let Ok(mut ctx) = raw_ctx.downcast::<Ctx>() {
                    cb(id, &mut ctx, state, playlist);
                }
            });
            boxed
        });

        let task = QueuedTask {
            id: task_id,
            target,
            queue: queue.map(ToOwned::to_owned),
            canceled,
            ml_work,
            ui_work,
        };

        if let Some(qname) = queue {
            self.serial_queues
                .entry(qname.to_owned())
                .or_default()
                .push_back(task);
        } else {
            self.pending_unbounded.push_back(task);
        }

        task_id
    }

    /// Returns the number of queued tasks waiting to run.
    pub fn pending_count(&self) -> usize {
        let serial: usize = self.serial_queues.values().map(VecDeque::len).sum();
        self.pending_unbounded.len() + serial
    }

    /// Pops and executes the next ready task, returning `(task_id, status)` if a task ran.
    pub fn step(
        &mut self,
        ml: &mut dyn MediaLibraryBackend,
        state: &mut MediaLibState,
        playlist: &mut dyn PlaylistControllerSink,
    ) -> Option<(MlTaskId, MlTaskStatus)> {
        let task = if let Some(t) = self.pending_unbounded.pop_front() {
            Some(t)
        } else {
            let first_non_empty = self
                .serial_queues
                .iter()
                .find(|(_, q)| !q.is_empty())
                .map(|(k, _)| k.clone());
            first_non_empty.and_then(|key| {
                let q = self.serial_queues.get_mut(&key)?;
                let item = q.pop_front();
                if q.is_empty() {
                    self.serial_queues.remove(&key);
                }
                item
            })
        }?;

        let _target = task.target;
        let _queue = task.queue.as_deref();
        self.active_targets.remove(&task.id);

        if task.canceled.load(Ordering::Acquire) {
            return Some((task.id, MlTaskStatus::Canceled));
        }

        let ctx = (task.ml_work)(ml);

        if task.canceled.load(Ordering::Acquire) {
            return Some((task.id, MlTaskStatus::Canceled));
        }

        if let Some(ui_cb) = task.ui_work {
            ui_cb(task.id, ctx, state, playlist);
        }

        Some((task.id, MlTaskStatus::Succeed))
    }
}

/// Observable properties and emitted signals of `MediaLib`.
#[derive(Debug, Default, Clone)]
pub struct MediaLibState {
    pub idle: bool,
    pub discovery_pending: bool,
    pub parsing_progress: i32,
    pub discovery_entry_point: String,
    pub signals: Vec<MlSignal>,
    pub input_item_query_pending: BTreeMap<Vec<MlItemId>, usize>,
}

/// Controller exposing media library state, playlist helpers, and ML-thread scheduling (`MediaLib`).
pub struct MediaLib<M = InMemoryMediaLibrary, P = InMemoryPlaylistController>
where
    M: MediaLibraryBackend,
    P: PlaylistControllerSink,
{
    state: MediaLibState,
    ml: M,
    playlist: P,
    runner: ThreadRunner,
    listeners: BTreeMap<MlEventListenerId, MlEventCallback>,
    next_listener_id: AtomicU64,
}

impl Default for MediaLib<InMemoryMediaLibrary, InMemoryPlaylistController> {
    fn default() -> Self {
        Self::new(
            InMemoryMediaLibrary::default(),
            InMemoryPlaylistController::default(),
        )
    }
}

impl<M, P> MediaLib<M, P>
where
    M: MediaLibraryBackend,
    P: PlaylistControllerSink,
{
    /// Constructs a new `MediaLib` controller wrapping a backend and playlist sink.
    pub fn new(ml: M, playlist: P) -> Self {
        Self {
            state: MediaLibState::default(),
            ml,
            playlist,
            runner: ThreadRunner::new(),
            listeners: BTreeMap::new(),
            next_listener_id: AtomicU64::new(1),
        }
    }

    /// Destroys the internal `ThreadRunner` (mirrors `~MediaLib`).
    pub fn shutdown(&mut self) {
        self.runner.destroy();
    }

    /// Returns `m_idle` (`Q_PROPERTY(bool idle READ idle)`).
    pub const fn idle(&self) -> bool {
        self.state.idle
    }

    /// Returns `m_discoveryPending` (`Q_PROPERTY(bool discoveryPending READ discoveryPending)`).
    pub const fn discovery_pending(&self) -> bool {
        self.state.discovery_pending
    }

    /// Returns `m_discoveryEntryPoint` (`Q_PROPERTY(QString discoveryEntryPoint READ discoveryEntryPoint)`).
    pub fn discovery_entry_point(&self) -> &str {
        &self.state.discovery_entry_point
    }

    /// Returns `m_parsingProgress` (`Q_PROPERTY(int parsingProgress READ parsingProgress)`).
    pub const fn parsing_progress(&self) -> i32 {
        self.state.parsing_progress
    }

    /// Returns and drains accumulated Qt signals emitted by `MediaLib`.
    pub fn take_signals(&mut self) -> Vec<MlSignal> {
        std::mem::take(&mut self.state.signals)
    }

    /// Immutable reference to the underlying medialibrary backend.
    pub const fn backend(&self) -> &M {
        &self.ml
    }

    /// Mutable reference to the underlying medialibrary backend.
    pub fn backend_mut(&mut self) -> &mut M {
        &mut self.ml
    }

    /// Immutable reference to the underlying playlist controller sink.
    pub const fn playlist(&self) -> &P {
        &self.playlist
    }

    /// Mutable reference to the underlying playlist controller sink.
    pub fn playlist_mut(&mut self) -> &mut P {
        &mut self.playlist
    }

    /// Immutable reference to the internal `ThreadRunner`.
    pub const fn runner(&self) -> &ThreadRunner {
        &self.runner
    }

    /// Deserializes a serialized `"<TYPE> - <id>"` string into an `MlItemId`
    /// (`MediaLib::deserializeMlItemIdFromString`).
    pub fn deserialize_ml_item_id_from_string(serialized_id: &str) -> MlItemId {
        MlItemId::from_serialized_string(serialized_id)
    }

    /// Resolves an `MlItemId` into one or more `PlaylistMedia` entries.
    pub fn convert_ml_item_to_playlist_medias(
        ml: &dyn MediaLibraryBackend,
        item_id: MlItemId,
        options: &[String],
        medias: &mut Vec<PlaylistMedia>,
    ) {
        if item_id.id == INVALID_MLITEMID_ID {
            return;
        }
        if item_id.parent_type == MlParentType::Unknown {
            if let Some(mut media) = ml.get_input_item(item_id.id) {
                if !options.is_empty() {
                    media.options.extend(options.iter().cloned());
                }
                medias.push(media);
            }
        } else {
            let ids = ml.list_media_of(item_id.parent_type, item_id.id);
            for id in ids {
                if let Some(mut media) = ml.get_input_item(id) {
                    if !options.is_empty() {
                        media.options.extend(options.iter().cloned());
                    }
                    medias.push(media);
                }
            }
        }
    }

    /// Resolves a `PlaylistItemArg` list into `PlaylistMedia` entries.
    pub fn convert_variant_list_to_playlist_medias(
        ml: &dyn MediaLibraryBackend,
        items: &[PlaylistItemArg],
        options: &[String],
        medias: &mut Vec<PlaylistMedia>,
    ) {
        for item in items {
            match item {
                PlaylistItemArg::Url { mrl, file_name } => {
                    medias.push(PlaylistMedia::new(
                        mrl.clone(),
                        file_name.clone(),
                        options.to_vec(),
                    ));
                }
                PlaylistItemArg::Mrl(mrl) => {
                    medias.push(PlaylistMedia::new(
                        mrl.clone(),
                        mrl.clone(),
                        options.to_vec(),
                    ));
                }
                PlaylistItemArg::ItemId(id) => {
                    Self::convert_ml_item_to_playlist_medias(ml, *id, options, medias);
                }
            }
        }
    }

    /// Appends a raw MRL string to the playlist (`addToPlaylist(const QString&, ...)`).
    pub fn add_mrl_to_playlist(&mut self, mrl: &str, options: Vec<String>) {
        let medias = vec![PlaylistMedia::new(mrl, mrl, options)];
        self.playlist.append(medias, false);
    }

    /// Appends a URL (MRL + display filename) to the playlist (`addToPlaylist(const QUrl&, ...)`).
    pub fn add_url_to_playlist(&mut self, mrl: &str, file_name: &str, options: Vec<String>) {
        let medias = vec![PlaylistMedia::new(mrl, file_name, options)];
        self.playlist.append(medias, false);
    }

    /// Schedules resolving an `MlItemId` on the ML thread and appending to the playlist.
    pub fn add_item_to_playlist(
        &mut self,
        target: MlTargetId,
        item_id: MlItemId,
        options: Vec<String>,
    ) -> MlTaskId {
        self.run_on_ml_thread_with_ctx::<Vec<PlaylistMedia>, _, _>(
            target,
            move |ml, ctx| {
                Self::convert_ml_item_to_playlist_medias(ml, item_id, &options, ctx);
            },
            |_task_id, ctx, _state, playlist| {
                if !ctx.is_empty() {
                    playlist.append(std::mem::take(ctx), false);
                }
            },
            None,
        )
    }

    /// Schedules resolving a variant list on the ML thread and appending to the playlist.
    pub fn add_variant_list_to_playlist(
        &mut self,
        target: MlTargetId,
        items: Vec<PlaylistItemArg>,
        options: Vec<String>,
    ) -> MlTaskId {
        self.run_on_ml_thread_with_ctx::<Vec<PlaylistMedia>, _, _>(
            target,
            move |ml, ctx| {
                Self::convert_variant_list_to_playlist_medias(ml, &items, &options, ctx);
            },
            |_task_id, ctx, _state, playlist| {
                if !ctx.is_empty() {
                    playlist.append(std::mem::take(ctx), false);
                }
            },
            None,
        )
    }

    /// Appends a raw MRL string to the playlist and starts playback (`addAndPlay(const QString&, ...)`).
    pub fn add_mrl_and_play(&mut self, mrl: &str, options: Vec<String>) {
        let medias = vec![PlaylistMedia::new(mrl, mrl, options)];
        self.playlist.append(medias, true);
    }

    /// Appends a URL to the playlist and starts playback (`addAndPlay(const QUrl&, ...)`).
    pub fn add_url_and_play(&mut self, mrl: &str, file_name: &str, options: Vec<String>) {
        let medias = vec![PlaylistMedia::new(mrl, file_name, options)];
        self.playlist.append(medias, true);
    }

    /// Schedules resolving an `MlItemId`, appending it, and starting playback.
    pub fn add_item_and_play(
        &mut self,
        target: MlTargetId,
        item_id: MlItemId,
        options: Vec<String>,
    ) -> MlTaskId {
        self.run_on_ml_thread_with_ctx::<Vec<PlaylistMedia>, _, _>(
            target,
            move |ml, ctx| {
                Self::convert_ml_item_to_playlist_medias(ml, item_id, &options, ctx);
            },
            |_task_id, ctx, _state, playlist| {
                if !ctx.is_empty() {
                    playlist.append(std::mem::take(ctx), true);
                }
            },
            None,
        )
    }

    /// Schedules resolving a variant list, appending it, and starting playback.
    pub fn add_variant_list_and_play(
        &mut self,
        target: MlTargetId,
        items: Vec<PlaylistItemArg>,
        options: Vec<String>,
    ) -> MlTaskId {
        self.run_on_ml_thread_with_ctx::<Vec<PlaylistMedia>, _, _>(
            target,
            move |ml, ctx| {
                Self::convert_variant_list_to_playlist_medias(ml, &items, &options, ctx);
            },
            |_task_id, ctx, _state, playlist| {
                if !ctx.is_empty() {
                    playlist.append(std::mem::take(ctx), true);
                }
            },
            None,
        )
    }

    /// Schedules resolving a variant list and inserting it at `index` (`insertIntoPlaylist`).
    pub fn insert_into_playlist(
        &mut self,
        target: MlTargetId,
        index: usize,
        items: Vec<PlaylistItemArg>,
        options: Vec<String>,
    ) -> MlTaskId {
        self.run_on_ml_thread_with_ctx::<Vec<PlaylistMedia>, _, _>(
            target,
            move |ml, ctx| {
                Self::convert_variant_list_to_playlist_medias(ml, &items, &options, ctx);
            },
            move |_task_id, ctx, _state, playlist| {
                if !ctx.is_empty() {
                    playlist.insert(index, std::mem::take(ctx));
                }
            },
            None,
        )
    }

    /// Triggers a full media library folder reload on the ML thread (`MediaLib::reload`).
    pub fn reload(&mut self, target: MlTargetId) -> MlTaskId {
        self.run_on_ml_thread_detached(
            target,
            |ml| {
                let _ = ml.reload_folder(None);
            },
            None,
        )
    }

    /// Resolves a vector of `MlItemId`s into `PlaylistMedia` items on the ML thread and
    /// invokes `callback` on the UI thread (`MediaLib::mlInputItem`).
    pub fn ml_input_item<C>(
        &mut self,
        target: MlTargetId,
        item_id_vec: Vec<MlItemId>,
        callback: C,
    ) -> Option<MlTaskId>
    where
        C: FnOnce(Vec<PlaylistMedia>) + 'static,
    {
        if item_id_vec.is_empty() {
            callback(Vec::new());
            return None;
        }

        let pending_count = self
            .state
            .input_item_query_pending
            .entry(item_id_vec.clone())
            .or_insert(0);
        *pending_count += 1;
        let key = item_id_vec.clone();

        let task_id = self.run_on_ml_thread_with_ctx::<Vec<PlaylistMedia>, _, _>(
            target,
            move |ml, ctx| {
                for ml_id in &item_id_vec {
                    Self::convert_ml_item_to_playlist_medias(ml, *ml_id, &[], ctx);
                }
            },
            move |_task_id, ctx, state, _playlist| {
                if let Some(count) = state.input_item_query_pending.get_mut(&key) {
                    *count = count.saturating_sub(1);
                    if *count == 0 {
                        state.input_item_query_pending.remove(&key);
                    }
                }
                callback(std::mem::take(ctx));
            },
            None,
        );
        Some(task_id)
    }

    /// Registers an event listener callback (`registerEventListener`).
    pub fn register_event_listener(&mut self, callback: MlEventCallback) -> MlEventListenerId {
        let id = MlEventListenerId(self.next_listener_id.fetch_add(1, Ordering::Relaxed));
        self.listeners.insert(id, callback);
        id
    }

    /// Unregisters a previously registered event listener (`unregisterEventListener`).
    pub fn unregister_event_listener(&mut self, id: MlEventListenerId) -> bool {
        self.listeners.remove(&id).is_some()
    }

    /// Processes a medialibrary event (`MediaLib::onMediaLibraryEvent`), updating properties,
    /// recording Qt signals, and forwarding the event to registered listeners.
    pub fn on_media_library_event(&mut self, event: &MlEvent) {
        match event {
            MlEvent::ParsingProgressUpdated { percent } => {
                self.state.parsing_progress = *percent as i32;
                self.state
                    .signals
                    .push(MlSignal::ParsingProgressChanged(*percent));
            }
            MlEvent::DiscoveryStarted => {
                self.state.discovery_pending = true;
                self.state
                    .signals
                    .push(MlSignal::DiscoveryPendingChanged(true));
                self.state.signals.push(MlSignal::DiscoveryStarted);
            }
            MlEvent::DiscoveryProgress { entry_point } => {
                self.state.discovery_entry_point = entry_point.clone();
                self.state
                    .signals
                    .push(MlSignal::DiscoveryEntryPointChanged(entry_point.clone()));
            }
            MlEvent::DiscoveryCompleted => {
                self.state.discovery_pending = false;
                self.state
                    .signals
                    .push(MlSignal::DiscoveryPendingChanged(false));
                self.state.signals.push(MlSignal::DiscoveryCompleted);
            }
            MlEvent::BackgroundIdleChanged { idle } => {
                self.state.idle = *idle;
                self.state.signals.push(MlSignal::IdleChanged(*idle));
            }
            MlEvent::Other => {}
        }

        for listener in self.listeners.values() {
            listener(event);
        }
    }

    /// Schedules an ML callback and a typed-context UI callback (`runOnMLThread<Ctx>`).
    pub fn run_on_ml_thread_with_ctx<Ctx, F, U>(
        &mut self,
        target: MlTargetId,
        ml_cb: F,
        ui_cb: U,
        queue: Option<&str>,
    ) -> MlTaskId
    where
        Ctx: Default + 'static,
        F: FnOnce(&mut dyn MediaLibraryBackend, &mut Ctx) + Send + 'static,
        U: FnOnce(MlTaskId, &mut Ctx, &mut MediaLibState, &mut dyn PlaylistControllerSink) + 'static,
    {
        self.runner.enqueue::<Ctx, F, U>(target, ml_cb, Some(ui_cb), queue)
    }

    /// Schedules an ML callback followed by a parameterless UI callback (`runOnMLThread(..., void())`).
    pub fn run_on_ml_thread<F, U>(
        &mut self,
        target: MlTargetId,
        ml_cb: F,
        ui_cb: U,
        queue: Option<&str>,
    ) -> MlTaskId
    where
        F: FnOnce(&mut dyn MediaLibraryBackend) + Send + 'static,
        U: FnOnce() + 'static,
    {
        self.runner.enqueue::<(), _, _>(
            target,
            move |ml, _ctx| ml_cb(ml),
            Some(move |_id: MlTaskId, _ctx: &mut (), _state: &mut MediaLibState, _pl: &mut dyn PlaylistControllerSink| {
                ui_cb();
            }),
            queue,
        )
    }

    /// Schedules an ML callback followed by a UI callback receiving `task_id` (`runOnMLThread(..., void(quint64))`).
    pub fn run_on_ml_thread_with_id<F, U>(
        &mut self,
        target: MlTargetId,
        ml_cb: F,
        ui_cb: U,
        queue: Option<&str>,
    ) -> MlTaskId
    where
        F: FnOnce(&mut dyn MediaLibraryBackend) + Send + 'static,
        U: FnOnce(MlTaskId) + 'static,
    {
        self.runner.enqueue::<(), _, _>(
            target,
            move |ml, _ctx| ml_cb(ml),
            Some(move |id: MlTaskId, _ctx: &mut (), _state: &mut MediaLibState, _pl: &mut dyn PlaylistControllerSink| {
                ui_cb(id);
            }),
            queue,
        )
    }

    /// Schedules an ML callback with no UI callback (`runOnMLThread(..., mlCb, queue)`).
    pub fn run_on_ml_thread_detached<F>(
        &mut self,
        target: MlTargetId,
        ml_cb: F,
        queue: Option<&str>,
    ) -> MlTaskId
    where
        F: FnOnce(&mut dyn MediaLibraryBackend) + Send + 'static,
    {
        type NoUi = fn(MlTaskId, &mut (), &mut MediaLibState, &mut dyn PlaylistControllerSink);
        self.runner.enqueue::<(), _, NoUi>(
            target,
            move |ml, _ctx| ml_cb(ml),
            None,
            queue,
        )
    }

    /// Cancels a previously queued ML task (`MediaLib::cancelMLTask`).
    pub fn cancel_ml_task(&mut self, target: MlTargetId, task_id: MlTaskId) -> bool {
        self.runner.cancel_task(target, task_id)
    }

    /// Cancels all pending tasks bound to `target`.
    pub fn cancel_target_tasks(&mut self, target: MlTargetId) -> usize {
        self.runner.cancel_target(target)
    }

    /// Executes the next pending task on `ThreadRunner`, returning `(task_id, status)`.
    pub fn process_next_task(&mut self) -> Option<(MlTaskId, MlTaskStatus)> {
        self.runner
            .step(&mut self.ml, &mut self.state, &mut self.playlist)
    }

    /// Drains all currently pending tasks on `ThreadRunner`, returning the number executed.
    pub fn process_all_tasks(&mut self) -> usize {
        let mut count = 0;
        while self.process_next_task().is_some() {
            count += 1;
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn ml_item_id_roundtrip_and_validation() {
        let id = MlItemId::new(42, MlParentType::Album);
        assert!(id.is_valid());
        assert!(id.has_parent());
        let s = id.to_serialized_string();
        assert_eq!(s, "VLC_ML_PARENT_ALBUM - 42");
        assert_eq!(MediaLib::<InMemoryMediaLibrary, InMemoryPlaylistController>::deserialize_ml_item_id_from_string(&s), id);

        let invalid = MediaLib::<InMemoryMediaLibrary, InMemoryPlaylistController>::deserialize_ml_item_id_from_string("bad-format-extra");
        assert!(!invalid.is_valid());
        assert!(!invalid.has_parent());
    }

    #[test]
    fn playlist_operations_resolve_items_and_collections() {
        let mut lib = MediaLib::default();
        lib.backend_mut().insert_media(
            10,
            PlaylistMedia::new("file:///track1.flac", "Track 1", vec![]),
        );
        lib.backend_mut().insert_media(
            11,
            PlaylistMedia::new("file:///track2.flac", "Track 2", vec![]),
        );
        lib.backend_mut()
            .insert_collection(MlParentType::Album, 5, vec![10, 11]);

        lib.add_mrl_to_playlist("file:///intro.mp3", vec!["no-video".into()]);
        lib.add_item_and_play(1, MlItemId::new(5, MlParentType::Album), vec![]);
        lib.insert_into_playlist(
            1,
            1,
            vec![PlaylistItemArg::Url {
                mrl: "file:///interlude.ogg".into(),
                file_name: "interlude.ogg".into(),
            }],
            vec![],
        );

        let executed = lib.process_all_tasks();
        assert_eq!(executed, 2);
        assert!(lib.playlist().playing);
        let titles: Vec<&str> = lib
            .playlist()
            .items
            .iter()
            .map(|m| m.title.as_str())
            .collect();
        assert_eq!(titles, vec!["file:///intro.mp3", "interlude.ogg", "Track 1", "Track 2"]);
    }

    #[test]
    fn medialibrary_events_update_state_and_emit_signals() {
        let mut lib = MediaLib::default();
        let observed = Arc::new(Mutex::new(Vec::new()));
        let observed_clone = Arc::clone(&observed);
        let listener_id = lib.register_event_listener(Arc::new(move |ev| {
            observed_clone.lock().unwrap().push(ev.clone());
        }));

        lib.on_media_library_event(&MlEvent::DiscoveryStarted);
        assert!(lib.discovery_pending());

        lib.on_media_library_event(&MlEvent::DiscoveryProgress {
            entry_point: "/music".into(),
        });
        assert_eq!(lib.discovery_entry_point(), "/music");

        lib.on_media_library_event(&MlEvent::ParsingProgressUpdated { percent: 75 });
        assert_eq!(lib.parsing_progress(), 75);

        lib.on_media_library_event(&MlEvent::DiscoveryCompleted);
        assert!(!lib.discovery_pending());

        lib.on_media_library_event(&MlEvent::BackgroundIdleChanged { idle: true });
        assert!(lib.idle());

        let signals = lib.take_signals();
        assert_eq!(
            signals,
            vec![
                MlSignal::DiscoveryPendingChanged(true),
                MlSignal::DiscoveryStarted,
                MlSignal::DiscoveryEntryPointChanged("/music".into()),
                MlSignal::ParsingProgressChanged(75),
                MlSignal::DiscoveryPendingChanged(false),
                MlSignal::DiscoveryCompleted,
                MlSignal::IdleChanged(true),
            ]
        );
        assert_eq!(observed.lock().unwrap().len(), 5);
        assert!(lib.unregister_event_listener(listener_id));
        assert!(!lib.unregister_event_listener(listener_id));
    }

    #[test]
    fn task_cancellation_and_serial_queues_behave_deterministically() {
        let mut lib = MediaLib::default();
        let target: MlTargetId = 99;
        let log = Arc::new(Mutex::new(Vec::<String>::new()));

        let l1 = Arc::clone(&log);
        let t1 = lib.run_on_ml_thread(
            target,
            |ml| {
                let _ = ml.reload_folder(Some("/a"));
            },
            move || l1.lock().unwrap().push("t1".into()),
            Some("scan"),
        );

        let l2 = Arc::clone(&log);
        let t2 = lib.run_on_ml_thread_with_id(
            target,
            |ml| {
                let _ = ml.reload_folder(Some("/b"));
            },
            move |id| l2.lock().unwrap().push(format!("t2:{id}")),
            Some("scan"),
        );

        assert!(lib.cancel_ml_task(target, t1));
        assert_eq!(lib.process_next_task(), Some((t1, MlTaskStatus::Canceled)));
        assert_eq!(lib.process_next_task(), Some((t2, MlTaskStatus::Succeed)));
        assert_eq!(log.lock().unwrap().as_slice(), &[format!("t2:{t2}")]);
        assert_eq!(lib.backend().reload_requests, vec![Some("/b".into())]);
    }
}
