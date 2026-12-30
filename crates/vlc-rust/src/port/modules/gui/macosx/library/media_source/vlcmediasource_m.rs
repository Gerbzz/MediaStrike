//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/media-source/VLCMediaSource.m`
//! (and its public interface declarations in `VLCMediaSource.h`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/library/media-source/VLCMediaSource.m`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//!   with core media source / services discovery definitions under
//!   `LGPL-2.1-or-later`.

use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Notification name emitted when a media tree resets a node's children.
pub const VLC_MEDIA_SOURCE_CHILDREN_RESET: &str = "VLCMediaSourceChildrenReset";
/// Notification name emitted when children are added to a media tree node.
pub const VLC_MEDIA_SOURCE_CHILDREN_ADDED: &str = "VLCMediaSourceChildrenAdded";
/// Notification name emitted when children are removed from a media tree node.
pub const VLC_MEDIA_SOURCE_CHILDREN_REMOVED: &str = "VLCMediaSourceChildrenRemoved";
/// Notification name emitted when preparsing begins for an input item.
pub const VLC_MEDIA_SOURCE_PREPARSING_STARTED: &str = "VLCMediaSourcePreparsingStarted";
/// Notification name emitted when preparsing ends for an input item.
pub const VLC_MEDIA_SOURCE_PREPARSING_ENDED: &str = "VLCMediaSourcePreparsingEnded";

/// User-info key carrying the parent `InputItem` on children reset/add/remove notifications.
pub const VLC_MEDIA_SOURCE_CHILDREN_PARENT_INPUT_ITEM_KEY: &str =
    "VLCMediaSourceChildrenParentInputItemKey";
/// User-info key carrying the `InputItem` being preparsed.
pub const VLC_MEDIA_SOURCE_PREPARSE_INPUT_ITEM_KEY: &str =
    "VLCMediaSourcePreparseInputItemKey";
/// User-info key carrying the preparse termination status code.
pub const VLC_MEDIA_SOURCE_PREPARSE_STATUS_KEY: &str = "VLCMediaSourcePreparseStatusKey";

/// Synthetic description used for the local machine / devices media source.
pub const LOCAL_DEVICES_DESCRIPTION: &str = "My Machine";
/// Synthetic description used for local folders media sources.
pub const MY_FOLDERS_DESCRIPTION: &str = "My Folders";
/// Synthetic description used for remote browse media sources.
pub const REMOTE_BROWSE_DESCRIPTION: &str = "Remote Browse";

/// Upstream VLC status codes mirrored from `vlc_common.h`.
pub const VLC_STATUS_SUCCESS: i32 = 0;
pub const VLC_STATUS_EGENERIC: i32 = -1;
pub const VLC_STATUS_ENOMEM: i32 = -2;

/// Service discovery categories (`enum services_discovery_category_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum ServicesDiscoveryCategory {
    Devices = 1,
    Lan = 2,
    Internet = 3,
    MyComputer = 4,
}

impl ServicesDiscoveryCategory {
    /// Returns the human-readable category label matching `-[VLCMediaSource categoryDescription]`.
    pub const fn description(self) -> &'static str {
        match self {
            Self::Devices => "Devices",
            Self::Lan => "LAN",
            Self::Internet => "Internet",
            Self::MyComputer => "My Computer",
        }
    }
}

/// Input item type (`enum input_item_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum InputItemType {
    #[default]
    Unknown = 0,
    File = 1,
    Directory = 2,
    Disc = 3,
    Card = 4,
    Stream = 5,
    Playlist = 6,
    Node = 7,
}

/// Input item network locality (`enum input_item_net_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum InputItemNetType {
    #[default]
    Unknown = 0,
    Net = 1,
    Local = 2,
}

/// Change events reported by a node observer (`VLCMediaSourceNodeChange`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MediaSourceNodeChange {
    ChildrenUpdated,
    Invalidated,
}

/// Observation token returned by `observe_input_node` (`@protocol VLCMediaSourceNodeObservation`).
pub trait MediaSourceNodeObservation: Send + Sync {
    fn cancel(&mut self);
}

/// Pure-Rust representation of `input_item_t` / `VLCInputItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub item_type: InputItemType,
    pub net_type: InputItemNetType,
}

impl InputItem {
    /// Mirrors `input_item_NewExt(psz_uri, psz_name, duration, type, net)`.
    pub fn new_ext(
        uri: impl Into<String>,
        name: impl Into<String>,
        duration: VlcTick,
        item_type: InputItemType,
        net_type: InputItemNetType,
    ) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            duration,
            item_type,
            net_type,
        }
    }

    /// Mirrors `input_item_Playable(psz_filename)` for local media file filtering.
    pub fn is_playable_mrl(mrl: &str) -> bool {
        let stripped = mrl.split('?').next().unwrap_or(mrl);
        let ext = match stripped.rsplit_once('.') {
            Some((_, ext)) => ext.to_ascii_lowercase(),
            None => return false,
        };
        matches!(
            ext.as_str(),
            "3g2"
                | "3gp"
                | "aac"
                | "ac3"
                | "aif"
                | "aiff"
                | "alac"
                | "ape"
                | "asf"
                | "au"
                | "avi"
                | "bik"
                | "caf"
                | "cue"
                | "divx"
                | "dts"
                | "dv"
                | "f4v"
                | "flac"
                | "flv"
                | "gxf"
                | "iso"
                | "m1v"
                | "m2t"
                | "m2ts"
                | "m2v"
                | "m3u"
                | "m3u8"
                | "m4a"
                | "m4b"
                | "m4p"
                | "m4v"
                | "mka"
                | "mkv"
                | "mov"
                | "mp1"
                | "mp2"
                | "mp3"
                | "mp4"
                | "mpc"
                | "mpeg"
                | "mpg"
                | "mts"
                | "mxf"
                | "nsv"
                | "nut"
                | "oga"
                | "ogg"
                | "ogm"
                | "ogv"
                | "opus"
                | "pls"
                | "ra"
                | "ram"
                | "rec"
                | "rm"
                | "rmvb"
                | "spx"
                | "ts"
                | "tta"
                | "vob"
                | "voc"
                | "vqf"
                | "w64"
                | "wav"
                | "webm"
                | "wma"
                | "wmv"
                | "wv"
                | "xspf"
        )
    }
}

/// Pure-Rust representation of `input_item_node_t` / `VLCInputNode`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct InputItemNode {
    pub item: Option<InputItem>,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    pub fn new(item: Option<InputItem>) -> Self {
        Self {
            item,
            children: Vec::new(),
        }
    }

    pub fn append_child(&mut self, child: InputItemNode) {
        self.children.push(child);
    }

    pub fn clear_children(&mut self) {
        self.children.clear();
    }

    /// Removes the first child whose `item.uri` matches `uri`, returning true if removed.
    pub fn remove_child_by_uri(&mut self, uri: &str) -> bool {
        if let Some(pos) = self
            .children
            .iter()
            .position(|c| c.item.as_ref().is_some_and(|it| it.uri == uri))
        {
            self.children.remove(pos);
            true
        } else {
            false
        }
    }
}

/// Typed value carried inside a notification's `user_info` dictionary.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum NotificationValue {
    InputItem(InputItem),
    Status(i32),
}

/// Notification posted to the main queue / observer center by `MediaSource`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaSourceNotification {
    pub name: &'static str,
    pub user_info: HashMap<&'static str, NotificationValue>,
}

impl MediaSourceNotification {
    fn with_parent(name: &'static str, parent_item: Option<InputItem>) -> Self {
        let mut user_info = HashMap::new();
        if let Some(item) = parent_item {
            user_info.insert(
                VLC_MEDIA_SOURCE_CHILDREN_PARENT_INPUT_ITEM_KEY,
                NotificationValue::InputItem(item),
            );
        }
        Self { name, user_info }
    }

    fn preparse_started(input_item: InputItem) -> Self {
        let mut user_info = HashMap::new();
        user_info.insert(
            VLC_MEDIA_SOURCE_PREPARSE_INPUT_ITEM_KEY,
            NotificationValue::InputItem(input_item),
        );
        Self {
            name: VLC_MEDIA_SOURCE_PREPARSING_STARTED,
            user_info,
        }
    }

    fn preparse_ended(input_item: Option<InputItem>, status: i32) -> Self {
        let mut user_info = HashMap::new();
        if let Some(item) = input_item {
            user_info.insert(
                VLC_MEDIA_SOURCE_PREPARSE_INPUT_ITEM_KEY,
                NotificationValue::InputItem(item),
            );
        }
        user_info.insert(
            VLC_MEDIA_SOURCE_PREPARSE_STATUS_KEY,
            NotificationValue::Status(status),
        );
        Self {
            name: VLC_MEDIA_SOURCE_PREPARSING_ENDED,
            user_info,
        }
    }
}

/// Listener callbacks for `MediaTree` events (`struct vlc_media_tree_callbacks`).
pub trait MediaTreeCallbacks: Send + Sync {
    fn on_children_reset(&self, node: &InputItemNode);
    fn on_children_added(&self, node: &InputItemNode, added: &[InputItemNode]);
    fn on_children_removed(&self, node: &InputItemNode, removed: &[InputItemNode]);
    fn on_preparse_end(&self, node: &InputItemNode, status: i32);
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MediaTreeListenerId(u64);

struct ListenerEntry {
    id: MediaTreeListenerId,
    callbacks: Arc<dyn MediaTreeCallbacks>,
}

/// Pure-Rust representation of `vlc_media_tree_t` with thread-safe root & listeners.
pub struct MediaTree {
    root: Mutex<InputItemNode>,
    listeners: Mutex<Vec<ListenerEntry>>,
    next_listener_id: AtomicU64,
}

impl Default for MediaTree {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for MediaTree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let child_count = self.root.lock().map(|r| r.children.len()).unwrap_or(0);
        f.debug_struct("MediaTree")
            .field("root_children", &child_count)
            .finish()
    }
}

impl MediaTree {
    pub fn new() -> Self {
        Self {
            root: Mutex::new(InputItemNode::new(None)),
            listeners: Mutex::new(Vec::new()),
            next_listener_id: AtomicU64::new(1),
        }
    }

    pub fn add_listener(
        &self,
        callbacks: Arc<dyn MediaTreeCallbacks>,
        notify_current_state: bool,
    ) -> MediaTreeListenerId {
        let id = MediaTreeListenerId(self.next_listener_id.fetch_add(1, Ordering::Relaxed));
        if let Ok(mut guard) = self.listeners.lock() {
            guard.push(ListenerEntry {
                id,
                callbacks: Arc::clone(&callbacks),
            });
        }
        if notify_current_state {
            let snapshot = self.root_snapshot();
            callbacks.on_children_reset(&snapshot);
        }
        id
    }

    pub fn remove_listener(&self, id: MediaTreeListenerId) -> bool {
        if let Ok(mut guard) = self.listeners.lock() {
            let before = guard.len();
            guard.retain(|e| e.id != id);
            return guard.len() != before;
        }
        false
    }

    pub fn with_root<R>(&self, f: impl FnOnce(&InputItemNode) -> R) -> R {
        let guard = self.root.lock().unwrap_or_else(|e| e.into_inner());
        f(&guard)
    }

    pub fn with_root_mut<R>(&self, f: impl FnOnce(&mut InputItemNode) -> R) -> R {
        let mut guard = self.root.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut guard)
    }

    pub fn root_snapshot(&self) -> InputItemNode {
        self.with_root(|r| r.clone())
    }

    fn snapshot_listeners(&self) -> Vec<Arc<dyn MediaTreeCallbacks>> {
        self.listeners
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .map(|e| Arc::clone(&e.callbacks))
            .collect()
    }

    pub fn notify_children_reset(&self, node: &InputItemNode) {
        for cb in self.snapshot_listeners() {
            cb.on_children_reset(node);
        }
    }

    pub fn notify_children_added(&self, node: &InputItemNode, added: &[InputItemNode]) {
        for cb in self.snapshot_listeners() {
            cb.on_children_added(node, added);
        }
    }

    pub fn notify_children_removed(&self, node: &InputItemNode, removed: &[InputItemNode]) {
        for cb in self.snapshot_listeners() {
            cb.on_children_removed(node, removed);
        }
    }

    pub fn notify_preparse_end(&self, node: &InputItemNode, status: i32) {
        for cb in self.snapshot_listeners() {
            cb.on_preparse_end(node, status);
        }
    }
}

/// Abstract preparser matching `vlc_preparser_t` + `vlc_media_tree_Preparse`.
pub trait MediaPreparser: Send + Sync {
    /// Requests preparsing of `item` within `tree`. Returns `false` if allocation/enqueue fails
    /// (corresponding to `request == NULL` / `VLC_ENOMEM` in upstream `VLCMediaSource.m`).
    fn preparse(&self, tree: &Arc<MediaTree>, item: &InputItem) -> bool;
}

/// Mounted volume descriptor used by local-device discovery and mount/unmount handlers.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MountedVolume {
    pub uri: String,
    pub localized_name: String,
    pub is_volume: bool,
    pub is_ejectable: bool,
    pub is_internal: bool,
    pub is_local: bool,
}

/// Distinguishes synthetic tree ownership rules in `VLCMediaSource.m`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MediaSourceKind {
    LocalDevices,
    MyFolders,
    RemoteBrowse,
    External,
}

/// Backing `vlc_media_source_t` representation.
#[derive(Debug)]
pub struct RawMediaSource {
    pub description: String,
    pub tree: Arc<MediaTree>,
    pub kind: MediaSourceKind,
}

impl RawMediaSource {
    pub fn new(description: impl Into<String>, kind: MediaSourceKind) -> Self {
        Self {
            description: description.into(),
            tree: Arc::new(MediaTree::new()),
            kind,
        }
    }
}

/// Notification sink receiving main-queue notifications dispatched by `MediaSource`.
pub trait NotificationSink: Send + Sync {
    fn post(&self, notification: MediaSourceNotification);
}

/// Default in-memory notification collector for deterministic inspection and tests.
#[derive(Debug, Default)]
pub struct RecordingNotificationSink {
    pub events: Mutex<Vec<MediaSourceNotification>>,
}

impl RecordingNotificationSink {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn take_all(&self) -> Vec<MediaSourceNotification> {
        let mut guard = self.events.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *guard)
    }

    pub fn snapshot(&self) -> Vec<MediaSourceNotification> {
        self.events
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

impl NotificationSink for RecordingNotificationSink {
    fn post(&self, notification: MediaSourceNotification) {
        if let Ok(mut guard) = self.events.lock() {
            guard.push(notification);
        }
    }
}

struct TreeNotificationBridge {
    sink: Arc<dyn NotificationSink>,
}

impl MediaTreeCallbacks for TreeNotificationBridge {
    fn on_children_reset(&self, node: &InputItemNode) {
        self.sink.post(MediaSourceNotification::with_parent(
            VLC_MEDIA_SOURCE_CHILDREN_RESET,
            node.item.clone(),
        ));
    }

    fn on_children_added(&self, node: &InputItemNode, _added: &[InputItemNode]) {
        self.sink.post(MediaSourceNotification::with_parent(
            VLC_MEDIA_SOURCE_CHILDREN_ADDED,
            node.item.clone(),
        ));
    }

    fn on_children_removed(&self, node: &InputItemNode, _removed: &[InputItemNode]) {
        self.sink.post(MediaSourceNotification::with_parent(
            VLC_MEDIA_SOURCE_CHILDREN_REMOVED,
            node.item.clone(),
        ));
    }

    fn on_preparse_end(&self, node: &InputItemNode, status: i32) {
        self.sink.post(MediaSourceNotification::preparse_ended(
            node.item.clone(),
            status,
        ));
    }
}

pub type NodeGenerationHandler = Arc<dyn Fn(&InputItemNode) + Send + Sync>;

/// Pure-Rust port of `VLCMediaSource`.
pub struct MediaSource {
    responds_to_disk_changes: AtomicBool,
    preparser: Option<Arc<dyn MediaPreparser>>,
    media_source: Mutex<Option<Arc<RawMediaSource>>>,
    tree_listener_id: Mutex<Option<MediaTreeListenerId>>,
    category: ServicesDiscoveryCategory,
    sink: Arc<dyn NotificationSink>,
    dir_generation_lock: Mutex<()>,
    will_start_handler: Mutex<Option<NodeGenerationHandler>>,
    did_finish_handler: Mutex<Option<NodeGenerationHandler>>,
}

impl fmt::Debug for MediaSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MediaSource")
            .field("description", &self.media_source_description())
            .field("category", &self.category)
            .field(
                "responds_to_disk_changes",
                &self.responds_to_disk_changes.load(Ordering::Relaxed),
            )
            .finish()
    }
}

impl Drop for MediaSource {
    fn drop(&mut self) {
        self.teardown();
    }
}

impl MediaSource {
    /// Mirrors `-[VLCMediaSource initForLocalDevices:]`.
    pub fn for_local_devices(
        preparser: Option<Arc<dyn MediaPreparser>>,
        sink: Arc<dyn NotificationSink>,
    ) -> Self {
        let raw = Arc::new(RawMediaSource::new(
            LOCAL_DEVICES_DESCRIPTION,
            MediaSourceKind::LocalDevices,
        ));
        Self {
            responds_to_disk_changes: AtomicBool::new(false),
            preparser,
            media_source: Mutex::new(Some(raw)),
            tree_listener_id: Mutex::new(None),
            category: ServicesDiscoveryCategory::MyComputer,
            sink,
            dir_generation_lock: Mutex::new(()),
            will_start_handler: Mutex::new(None),
            did_finish_handler: Mutex::new(None),
        }
    }

    /// Mirrors `-[VLCMediaSource initWithMediaSource:andPreparser:forCategory:]`.
    pub fn with_media_source(
        raw_media_source: Arc<RawMediaSource>,
        preparser: Option<Arc<dyn MediaPreparser>>,
        category: ServicesDiscoveryCategory,
        sink: Arc<dyn NotificationSink>,
    ) -> Self {
        let bridge: Arc<dyn MediaTreeCallbacks> = Arc::new(TreeNotificationBridge {
            sink: Arc::clone(&sink),
        });
        let listener_id = raw_media_source.tree.add_listener(bridge, false);
        Self {
            responds_to_disk_changes: AtomicBool::new(false),
            preparser,
            media_source: Mutex::new(Some(raw_media_source)),
            tree_listener_id: Mutex::new(Some(listener_id)),
            category,
            sink,
            dir_generation_lock: Mutex::new(()),
            will_start_handler: Mutex::new(None),
            did_finish_handler: Mutex::new(None),
        }
    }

    /// Mirrors `-[VLCMediaSource initMyFoldersMediaSourceWithPreparser:]` using standard user dirs.
    pub fn my_folders_with_preparser(
        preparser: Option<Arc<dyn MediaPreparser>>,
        sink: Arc<dyn NotificationSink>,
    ) -> Self {
        let dirs = default_user_directories();
        Self::my_folders_with_directories(preparser, sink, &dirs)
    }

    /// Deterministic constructor mirroring `initMyFoldersMediaSourceWithPreparser:` with explicit dirs.
    pub fn my_folders_with_directories(
        preparser: Option<Arc<dyn MediaPreparser>>,
        sink: Arc<dyn NotificationSink>,
        directories: &[PathBuf],
    ) -> Self {
        let raw = Arc::new(RawMediaSource::new(
            MY_FOLDERS_DESCRIPTION,
            MediaSourceKind::MyFolders,
        ));
        raw.tree.with_root_mut(|root| {
            for dir in directories {
                let uri = path_to_file_url(dir);
                let name = last_path_component(&uri).to_string();
                let item = InputItem::new_ext(
                    uri,
                    name,
                    VLC_TICK_INVALID,
                    InputItemType::Directory,
                    InputItemNetType::Local,
                );
                root.append_child(InputItemNode::new(Some(item)));
            }
        });
        Self {
            responds_to_disk_changes: AtomicBool::new(false),
            preparser,
            media_source: Mutex::new(Some(raw)),
            tree_listener_id: Mutex::new(None),
            category: ServicesDiscoveryCategory::MyComputer,
            sink,
            dir_generation_lock: Mutex::new(()),
            will_start_handler: Mutex::new(None),
            did_finish_handler: Mutex::new(None),
        }
    }

    /// Mirrors `-[VLCMediaSource initWithFolderMrl:andPreparser:]`.
    pub fn with_folder_mrl(
        mrl: &str,
        preparser: Option<Arc<dyn MediaPreparser>>,
        sink: Arc<dyn NotificationSink>,
    ) -> VlcResult<Self> {
        let is_file_url = mrl.starts_with("file://");
        let (category, description, kind) = if is_file_url {
            let path = file_url_to_path(mrl)
                .ok_or_else(|| VlcError::InvalidArg(format!("invalid file MRL: {mrl}")))?;
            let meta = fs::metadata(&path).map_err(|e| {
                VlcError::NotFound(format!("directory not found {}: {e}", path.display()))
            })?;
            if !meta.is_dir() {
                return Err(VlcError::InvalidArg(format!(
                    "MRL target is not a directory: {}",
                    path.display()
                )));
            }
            (
                ServicesDiscoveryCategory::MyComputer,
                MY_FOLDERS_DESCRIPTION,
                MediaSourceKind::MyFolders,
            )
        } else {
            (
                ServicesDiscoveryCategory::Lan,
                REMOTE_BROWSE_DESCRIPTION,
                MediaSourceKind::RemoteBrowse,
            )
        };

        let raw = Arc::new(RawMediaSource::new(description, kind));
        let directory_desc = last_path_component(mrl).to_string();
        let net_type = if is_file_url {
            InputItemNetType::Local
        } else {
            InputItemNetType::Net
        };
        let directory_item = InputItem::new_ext(
            mrl.to_string(),
            directory_desc,
            VLC_TICK_INVALID,
            InputItemType::Directory,
            net_type,
        );

        let mut listener_id = None;
        if is_file_url {
            raw.tree.with_root_mut(|root| {
                root.item = Some(directory_item);
            });
        } else {
            raw.tree.with_root_mut(|root| {
                root.append_child(InputItemNode::new(Some(directory_item)));
            });
            let bridge: Arc<dyn MediaTreeCallbacks> = Arc::new(TreeNotificationBridge {
                sink: Arc::clone(&sink),
            });
            listener_id = Some(raw.tree.add_listener(bridge, false));
        }

        Ok(Self {
            responds_to_disk_changes: AtomicBool::new(false),
            preparser,
            media_source: Mutex::new(Some(raw)),
            tree_listener_id: Mutex::new(listener_id),
            category,
            sink,
            dir_generation_lock: Mutex::new(()),
            will_start_handler: Mutex::new(None),
            did_finish_handler: Mutex::new(None),
        })
    }

    /// Mirrors `-[VLCMediaSource applicationWillTerminate:]` / `dealloc`.
    pub fn application_will_terminate(&self) {
        self.teardown();
    }

    fn teardown(&self) {
        let raw_opt = self
            .media_source
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        let listener_opt = self
            .tree_listener_id
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();

        if let Some(raw) = raw_opt {
            if let Some(lid) = listener_opt {
                raw.tree.remove_listener(lid);
            }
            if matches!(
                raw.kind,
                MediaSourceKind::LocalDevices | MediaSourceKind::MyFolders
            ) {
                raw.tree.with_root_mut(|root| {
                    root.item = None;
                });
            }
        }
        self.responds_to_disk_changes.store(false, Ordering::Relaxed);
    }

    pub fn set_will_start_generating_child_nodes_handler(
        &self,
        handler: Option<NodeGenerationHandler>,
    ) {
        *self
            .will_start_handler
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = handler;
    }

    pub fn set_did_finish_generating_child_nodes_handler(
        &self,
        handler: Option<NodeGenerationHandler>,
    ) {
        *self
            .did_finish_handler
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = handler;
    }

    fn raw_source(&self) -> Option<Arc<RawMediaSource>> {
        self.media_source
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn category(&self) -> ServicesDiscoveryCategory {
        self.category
    }

    pub fn category_description(&self) -> &'static str {
        self.category.description()
    }

    pub fn media_source_description(&self) -> String {
        self.raw_source()
            .map(|r| r.description.clone())
            .unwrap_or_default()
    }

    pub fn description(&self) -> String {
        format!("MediaSource — {}", self.media_source_description())
    }

    pub fn responds_to_disk_changes(&self) -> bool {
        self.responds_to_disk_changes.load(Ordering::Relaxed)
    }

    /// Mirrors `-[VLCMediaSource rootNode]`.
    pub fn root_node(&self) -> Option<InputItemNode> {
        let raw = self.raw_source()?;
        Some(raw.tree.root_snapshot())
    }

    /// Mirrors `-[VLCMediaSource childCountForInputNode:error:]`.
    pub fn child_count_for_input_node(&self, _input_node: &InputItemNode) -> VlcResult<Option<usize>> {
        Ok(None)
    }

    /// Mirrors `-[VLCMediaSource observeInputNode:onChange:]`.
    pub fn observe_input_node(
        &self,
        _input_node: &InputItemNode,
    ) -> Option<Box<dyn MediaSourceNodeObservation>> {
        None
    }

    /// Mirrors `-[VLCMediaSource clearChildNodesForNode:]`.
    pub fn clear_child_nodes_for_node(&self, input_node: &mut InputItemNode) {
        input_node.clear_children();
    }

    /// Mirrors `-[VLCMediaSource preparseInputNodeWithinTree:]`.
    pub fn preparse_input_node_within_tree(
        &self,
        input_node: &mut InputItemNode,
    ) -> VlcResult<()> {
        let Some(raw) = self.raw_source() else {
            return Err(VlcError::NoObj);
        };

        if raw.kind == MediaSourceKind::LocalDevices {
            self.generate_local_devices_tree_with(
                default_home_directory(),
                &default_mounted_volumes(),
            );
        }

        let Some(input_item) = input_node.item.clone() else {
            return Ok(());
        };

        self.sink
            .post(MediaSourceNotification::preparse_started(input_item.clone()));

        if (input_item.item_type == InputItemType::Directory
            || input_item.item_type == InputItemType::Disc)
            && input_item.uri.starts_with("file://")
        {
            let dir_path = file_url_to_path(&input_item.uri).ok_or_else(|| {
                VlcError::InvalidArg(format!("invalid file URI: {}", input_item.uri))
            })?;
            return self.generate_child_nodes_for_directory_node(input_node, &dir_path);
        }

        let ok = self
            .preparser
            .as_ref()
            .is_some_and(|p| p.preparse(&raw.tree, &input_item));
        if !ok {
            self.sink.post(MediaSourceNotification::preparse_ended(
                Some(input_item),
                VLC_STATUS_ENOMEM,
            ));
            return Err(VlcError::NoMem);
        }
        Ok(())
    }

    /// Mirrors `-[VLCMediaSource generateLocalDevicesTree]` with default environment discovery.
    pub fn generate_local_devices_tree(&self) {
        self.generate_local_devices_tree_with(
            default_home_directory(),
            &default_mounted_volumes(),
        );
    }

    /// Deterministic variant of `generateLocalDevicesTree` accepting explicit home dir and volumes.
    pub fn generate_local_devices_tree_with(
        &self,
        home_dir: Option<(PathBuf, String)>,
        mounted_volumes: &[MountedVolume],
    ) {
        let Some(raw) = self.raw_source() else {
            return;
        };

        let already_populated = raw.tree.with_root(|root| !root.children.is_empty());
        if already_populated {
            return;
        }

        raw.tree.with_root_mut(|root| {
            if !root.children.is_empty() {
                return;
            }
            if let Some((home_path, username)) = home_dir {
                let uri = path_to_file_url(&home_path);
                let desc = format!("{username}'s home");
                let item = InputItem::new_ext(
                    uri,
                    desc,
                    VLC_TICK_INVALID,
                    InputItemType::Directory,
                    InputItemNetType::Local,
                );
                root.append_child(InputItemNode::new(Some(item)));
            }

            for vol in mounted_volumes {
                if !vol.is_volume {
                    continue;
                }
                let item_type = if vol.is_ejectable {
                    InputItemType::Disc
                } else {
                    InputItemType::Directory
                };
                let net_type = if vol.is_local {
                    InputItemNetType::Local
                } else {
                    InputItemNetType::Net
                };
                let item = InputItem::new_ext(
                    vol.uri.clone(),
                    vol.localized_name.clone(),
                    VLC_TICK_INVALID,
                    item_type,
                    net_type,
                );
                root.append_child(InputItemNode::new(Some(item)));
            }
        });

        self.sink.post(MediaSourceNotification::with_parent(
            VLC_MEDIA_SOURCE_CHILDREN_RESET,
            None,
        ));
        self.responds_to_disk_changes.store(true, Ordering::Relaxed);
    }

    /// Mirrors `-[VLCMediaSource generateChildNodesForDirectoryNode:withUrl:]`.
    pub fn generate_child_nodes_for_directory_node(
        &self,
        directory_node: &mut InputItemNode,
        directory_path: &Path,
    ) -> VlcResult<()> {
        let _sync_guard = self
            .dir_generation_lock
            .lock()
            .unwrap_or_else(|e| e.into_inner());

        let will_start = self
            .will_start_handler
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if let Some(handler) = will_start {
            handler(directory_node);
        }

        // Clear pre-existing child nodes
        directory_node.clear_children();

        let entries = match fs::read_dir(directory_path) {
            Ok(rd) => rd,
            Err(err) => {
                let did_finish = self
                    .did_finish_handler
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clone();
                if let Some(handler) = did_finish {
                    handler(directory_node);
                }
                self.sink.post(MediaSourceNotification::preparse_ended(
                    directory_node.item.clone(),
                    VLC_STATUS_EGENERIC,
                ));
                return Err(VlcError::Io(err.to_string()));
            }
        };

        struct DirEntryMeta {
            path: PathBuf,
            name: String,
            is_dir: bool,
        }

        let mut children: Vec<DirEntryMeta> = Vec::new();
        for entry_res in entries {
            let Ok(entry) = entry_res else {
                continue;
            };
            let file_name = entry.file_name().to_string_lossy().into_owned();
            // NSDirectoryEnumerationSkipsHiddenFiles
            if file_name.starts_with('.') {
                continue;
            }
            let path = entry.path();
            let is_dir = entry
                .file_type()
                .map(|ft| ft.is_dir())
                .unwrap_or_else(|_| path.is_dir());
            children.push(DirEntryMeta {
                path,
                name: file_name,
                is_dir,
            });
        }

        // Directories before files, then case-insensitive comparison on lastPathComponent
        children.sort_by(|a, b| match (a.is_dir, b.is_dir) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a
                .name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.name.cmp(&b.name)),
        });

        for child in children {
            let item_type = if child.is_dir {
                InputItemType::Directory
            } else {
                InputItemType::File
            };
            let uri = path_to_file_url(&child.path);
            if item_type == InputItemType::File && !InputItem::is_playable_mrl(&uri) {
                continue;
            }
            let item = InputItem::new_ext(
                uri,
                child.name,
                VLC_TICK_INVALID,
                item_type,
                InputItemNetType::Local,
            );
            directory_node.append_child(InputItemNode::new(Some(item)));
        }

        let did_finish = self
            .did_finish_handler
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if let Some(handler) = did_finish {
            handler(directory_node);
        }

        self.sink.post(MediaSourceNotification::preparse_ended(
            directory_node.item.clone(),
            VLC_STATUS_SUCCESS,
        ));
        Ok(())
    }

    /// Mirrors `-[VLCMediaSource volumeIsMounted:]`.
    pub fn volume_is_mounted(&self, volume: &MountedVolume) {
        let Some(raw) = self.raw_source() else {
            return;
        };
        let item_type = if volume.is_ejectable {
            InputItemType::Disc
        } else {
            InputItemType::Directory
        };
        let net_type = if volume.is_local {
            InputItemNetType::Local
        } else {
            InputItemNetType::Net
        };
        let item = InputItem::new_ext(
            volume.uri.clone(),
            volume.localized_name.clone(),
            VLC_TICK_INVALID,
            item_type,
            net_type,
        );
        raw.tree.with_root_mut(|root| {
            root.append_child(InputItemNode::new(Some(item)));
        });
        self.sink.post(MediaSourceNotification::with_parent(
            VLC_MEDIA_SOURCE_CHILDREN_ADDED,
            None,
        ));
    }

    /// Mirrors `-[VLCMediaSource volumeIsUnmounted:]`.
    pub fn volume_is_unmounted(&self, volume_uri: &str) {
        let Some(raw) = self.raw_source() else {
            return;
        };
        let removed = raw
            .tree
            .with_root_mut(|root| root.remove_child_by_uri(volume_uri));
        if removed {
            self.sink.post(MediaSourceNotification::with_parent(
                VLC_MEDIA_SOURCE_CHILDREN_REMOVED,
                None,
            ));
        }
    }
}

/// Extracts the last non-empty path component of a URI or filesystem path.
pub fn last_path_component(input: &str) -> &str {
    let trimmed = input.trim_end_matches(['/', '\\']);
    if let Some((_, tail)) = trimmed.rsplit_once(['/', '\\']) {
        tail
    } else {
        trimmed
    }
}

/// Converts a filesystem `Path` into a `file://` URL string.
pub fn path_to_file_url(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    let encoded = percent_encode_path(&s);
    if encoded.starts_with('/') {
        format!("file://{encoded}")
    } else {
        format!("file:///{encoded}")
    }
}

/// Converts a `file://` URL string into a filesystem `PathBuf`.
pub fn file_url_to_path(url: &str) -> Option<PathBuf> {
    let rest = url.strip_prefix("file://")?;
    let path_part = rest.strip_prefix("localhost").unwrap_or(rest);
    let decoded = percent_decode(path_part);
    // Normalize Windows drive URLs like `/C:/foo` -> `C:/foo`
    let normalized = if cfg!(windows)
        && decoded.starts_with('/')
        && decoded.as_bytes().get(2) == Some(&b':')
    {
        decoded.strip_prefix('/').unwrap_or(decoded.as_str())
    } else {
        decoded.as_str()
    };
    Some(PathBuf::from(normalized))
}

fn percent_encode_path(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'~'
            | b'/'
            | b':' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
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

fn default_home_directory() -> Option<(PathBuf, String)> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)?;
    let user = std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_else(|_| "user".to_string());
    Some((home, user))
}

fn default_user_directories() -> Vec<PathBuf> {
    let Some((home, _)) = default_home_directory() else {
        return Vec::new();
    };
    ["Documents", "Desktop", "Downloads", "Movies", "Music", "Pictures"]
        .into_iter()
        .map(|sub| home.join(sub))
        .filter(|p| p.is_dir())
        .collect()
}

fn default_mounted_volumes() -> Vec<MountedVolume> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    struct DummyPreparser {
        succeed: bool,
        calls: AtomicUsize,
    }

    impl MediaPreparser for DummyPreparser {
        fn preparse(&self, _tree: &Arc<MediaTree>, _item: &InputItem) -> bool {
            self.calls.fetch_add(1, Ordering::Relaxed);
            self.succeed
        }
    }

    #[test]
    fn category_descriptions_and_constants_match_upstream() {
        assert_eq!(ServicesDiscoveryCategory::Devices.description(), "Devices");
        assert_eq!(ServicesDiscoveryCategory::Lan.description(), "LAN");
        assert_eq!(ServicesDiscoveryCategory::Internet.description(), "Internet");
        assert_eq!(
            ServicesDiscoveryCategory::MyComputer.description(),
            "My Computer"
        );

        assert_eq!(
            VLC_MEDIA_SOURCE_CHILDREN_RESET,
            "VLCMediaSourceChildrenReset"
        );
        assert_eq!(
            VLC_MEDIA_SOURCE_PREPARSING_ENDED,
            "VLCMediaSourcePreparsingEnded"
        );
        assert_eq!(LOCAL_DEVICES_DESCRIPTION, "My Machine");
    }

    #[test]
    fn local_devices_tree_and_volume_mount_unmount_lifecycle() {
        let sink = Arc::new(RecordingNotificationSink::new());
        let ms = MediaSource::for_local_devices(None, sink.clone());
        assert_eq!(ms.media_source_description(), "My Machine");
        assert_eq!(ms.category(), ServicesDiscoveryCategory::MyComputer);
        assert!(!ms.responds_to_disk_changes());

        let vol = MountedVolume {
            uri: "file:///Volumes/TestDisc".to_string(),
            localized_name: "TestDisc".to_string(),
            is_volume: true,
            is_ejectable: true,
            is_internal: false,
            is_local: true,
        };
        ms.generate_local_devices_tree_with(
            Some((PathBuf::from("/Users/tester"), "tester".to_string())),
            std::slice::from_ref(&vol),
        );
        assert!(ms.responds_to_disk_changes());

        let root = ms.root_node().expect("root node");
        assert_eq!(root.children.len(), 2);
        assert_eq!(root.children[0].item.as_ref().unwrap().name, "tester's home");
        assert_eq!(
            root.children[1].item.as_ref().unwrap().item_type,
            InputItemType::Disc
        );

        // Mount an additional volume, then unmount it.
        let extra = MountedVolume {
            uri: "file:///Volumes/Backup".to_string(),
            localized_name: "Backup".to_string(),
            is_volume: true,
            is_ejectable: false,
            is_internal: false,
            is_local: true,
        };
        ms.volume_is_mounted(&extra);
        assert_eq!(ms.root_node().unwrap().children.len(), 3);

        ms.volume_is_unmounted("file:///Volumes/Backup");
        assert_eq!(ms.root_node().unwrap().children.len(), 2);

        let events = sink.take_all();
        assert_eq!(events.len(), 3);
        assert_eq!(events[0].name, VLC_MEDIA_SOURCE_CHILDREN_RESET);
        assert_eq!(events[1].name, VLC_MEDIA_SOURCE_CHILDREN_ADDED);
        assert_eq!(events[2].name, VLC_MEDIA_SOURCE_CHILDREN_REMOVED);
    }

    #[test]
    fn directory_generation_sorts_dirs_first_skips_hidden_and_unplayable() {
        let base = std::env::temp_dir().join(format!(
            "mediastrike_vlcmediasource_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("zeta_dir")).unwrap();
        fs::create_dir_all(base.join("Alpha_dir")).unwrap();
        fs::create_dir_all(base.join(".hidden_dir")).unwrap();
        fs::write(base.join("song.mp3"), b"mp3").unwrap();
        fs::write(base.join("Clip.MKV"), b"mkv").unwrap();
        fs::write(base.join("notes.txt"), b"txt").unwrap();
        fs::write(base.join(".hidden.mp3"), b"hid").unwrap();

        let sink = Arc::new(RecordingNotificationSink::new());
        let mrl = path_to_file_url(&base);
        let ms = MediaSource::with_folder_mrl(&mrl, None, sink.clone()).unwrap();
        let mut root = ms.root_node().unwrap();

        let start_hits = Arc::new(AtomicUsize::new(0));
        let finish_hits = Arc::new(AtomicUsize::new(0));
        let sh = Arc::clone(&start_hits);
        let fh = Arc::clone(&finish_hits);
        ms.set_will_start_generating_child_nodes_handler(Some(Arc::new(move |_| {
            sh.fetch_add(1, Ordering::Relaxed);
        })));
        ms.set_did_finish_generating_child_nodes_handler(Some(Arc::new(move |_| {
            fh.fetch_add(1, Ordering::Relaxed);
        })));

        ms.preparse_input_node_within_tree(&mut root).unwrap();

        assert_eq!(start_hits.load(Ordering::Relaxed), 1);
        assert_eq!(finish_hits.load(Ordering::Relaxed), 1);

        let names: Vec<&str> = root
            .children
            .iter()
            .filter_map(|c| c.item.as_ref().map(|i| i.name.as_str()))
            .collect();
        // Directories first (case-insensitive), then playable files (case-insensitive).
        assert_eq!(names, vec!["Alpha_dir", "zeta_dir", "Clip.MKV", "song.mp3"]);

        let events = sink.take_all();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].name, VLC_MEDIA_SOURCE_PREPARSING_STARTED);
        assert_eq!(events[1].name, VLC_MEDIA_SOURCE_PREPARSING_ENDED);
        assert_eq!(
            events[1].user_info.get(VLC_MEDIA_SOURCE_PREPARSE_STATUS_KEY),
            Some(&NotificationValue::Status(VLC_STATUS_SUCCESS))
        );

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn remote_preparse_failure_emits_enomem_and_returns_error() {
        let sink = Arc::new(RecordingNotificationSink::new());
        let preparser = Arc::new(DummyPreparser {
            succeed: false,
            calls: AtomicUsize::new(0),
        });
        let ms = MediaSource::with_folder_mrl(
            "smb://nas.local/media",
            Some(preparser.clone()),
            sink.clone(),
        )
        .unwrap();
        assert_eq!(ms.category(), ServicesDiscoveryCategory::Lan);
        assert_eq!(ms.media_source_description(), REMOTE_BROWSE_DESCRIPTION);

        let mut root = ms.root_node().unwrap();
        let mut child = root.children.remove(0);
        let err = ms.preparse_input_node_within_tree(&mut child).unwrap_err();
        assert_eq!(err, VlcError::NoMem);
        assert_eq!(preparser.calls.load(Ordering::Relaxed), 1);

        let events = sink.take_all();
        assert_eq!(events.len(), 2);
        assert_eq!(events[1].name, VLC_MEDIA_SOURCE_PREPARSING_ENDED);
        assert_eq!(
            events[1].user_info.get(VLC_MEDIA_SOURCE_PREPARSE_STATUS_KEY),
            Some(&NotificationValue::Status(VLC_STATUS_ENOMEM))
        );
    }
}
