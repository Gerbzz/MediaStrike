//! Pure-Rust port of `modules/gui/macosx/library/media-source/VLCMediaSource.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/media-source/VLCMediaSource.h`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Author: Felix Paul Kühne <fkuehne # videolan -dot- org>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (see upstream COPYING / COPYING.LIB).

use std::cmp::Ordering;
use std::collections::VecDeque;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::prelude::*;

/// Notification emitted when a media source resets the children of a node.
pub const VLC_MEDIA_SOURCE_CHILDREN_RESET: &str = "VLCMediaSourceChildrenReset";

/// Notification emitted when child nodes are added to a parent node.
pub const VLC_MEDIA_SOURCE_CHILDREN_ADDED: &str = "VLCMediaSourceChildrenAdded";

/// Notification emitted when child nodes are removed from a parent node.
pub const VLC_MEDIA_SOURCE_CHILDREN_REMOVED: &str = "VLCMediaSourceChildrenRemoved";

/// Notification emitted when preparsing begins for an input item.
pub const VLC_MEDIA_SOURCE_PREPARSING_STARTED: &str = "VLCMediaSourcePreparsingStarted";

/// Notification emitted when preparsing finishes for an input item.
pub const VLC_MEDIA_SOURCE_PREPARSING_ENDED: &str = "VLCMediaSourcePreparsingEnded";

/// Notification `userInfo` key holding the parent `VlcInputItem` for child updates.
pub const VLC_MEDIA_SOURCE_CHILDREN_PARENT_INPUT_ITEM_KEY: &str =
    "VLCMediaSourceChildrenParentInputItemKey";

/// Notification `userInfo` key holding the `VlcInputItem` being preparsed.
pub const VLC_MEDIA_SOURCE_PREPARSE_INPUT_ITEM_KEY: &str =
    "VLCMediaSourcePreparseInputItemKey";

/// Notification `userInfo` key holding the numeric preparse status code.
pub const VLC_MEDIA_SOURCE_PREPARSE_STATUS_KEY: &str = "VLCMediaSourcePreparseStatusKey";

const LOCAL_DEVICES_DESCRIPTION: &str = "My Machine";
const MY_FOLDERS_DESCRIPTION: &str = "My Folders";
const REMOTE_BROWSE_DESCRIPTION: &str = "Remote Browse";

/// Preparse success status matching `VLC_SUCCESS`.
pub const VLC_PREPARSE_STATUS_SUCCESS: i32 = 0;

/// Preparse generic failure status matching `VLC_EGENERIC`.
pub const VLC_PREPARSE_STATUS_GENERIC_ERROR: i32 = -1;

/// Preparse allocation failure status matching `VLC_ENOMEM`.
pub const VLC_PREPARSE_STATUS_NO_MEM: i32 = -2;

/// Service discovery category mirroring `enum services_discovery_category_e`
/// from `include/vlc_services_discovery.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum ServicesDiscoveryCategory {
    Devices = 1,
    Lan = 2,
    Internet = 3,
    MyComputer = 4,
}

impl Default for ServicesDiscoveryCategory {
    fn default() -> Self {
        Self::MyComputer
    }
}

impl ServicesDiscoveryCategory {
    /// Returns the human-readable category description matching
    /// `-[VLCMediaSource categoryDescription]`.
    pub const fn description(self) -> &'static str {
        match self {
            Self::Devices => "Devices",
            Self::Lan => "LAN",
            Self::Internet => "Internet",
            Self::MyComputer => "My Computer",
        }
    }

    /// Converts a raw C `services_discovery_category_e` integer value.
    pub const fn from_raw(raw: u32) -> Option<Self> {
        match raw {
            1 => Some(Self::Devices),
            2 => Some(Self::Lan),
            3 => Some(Self::Internet),
            4 => Some(Self::MyComputer),
            _ => None,
        }
    }
}

impl fmt::Display for ServicesDiscoveryCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.description())
    }
}

/// Change notification kind mirroring `VLCMediaSourceNodeChange` from
/// `VLCMediaSourceNodeObservation.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMediaSourceNodeChange {
    ChildrenUpdated,
    Invalidated,
}

/// Observation handle protocol mirroring `@protocol VLCMediaSourceNodeObservation`.
pub trait VlcMediaSourceNodeObservation {
    /// Cancels active observation of a media source node.
    fn cancel(&mut self);

    /// Returns whether the observation has been cancelled.
    fn is_cancelled(&self) -> bool;
}

/// Concrete observation handle for `VlcMediaSourceNodeObservation`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaSourceObservationHandle {
    node_uri: String,
    cancelled: bool,
}

impl VlcMediaSourceObservationHandle {
    /// Creates a new active observation handle for the given node URI.
    pub fn new(node_uri: impl Into<String>) -> Self {
        Self {
            node_uri: node_uri.into(),
            cancelled: false,
        }
    }

    /// Returns the observed node URI.
    pub fn node_uri(&self) -> &str {
        &self.node_uri
    }
}

impl VlcMediaSourceNodeObservation for VlcMediaSourceObservationHandle {
    fn cancel(&mut self) {
        self.cancelled = true;
    }

    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
}

/// Input item classification mirroring `enum input_item_type_e`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemType {
    #[default]
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Stream,
    Playlist,
    Node,
}

/// Network locality mirroring `enum input_item_net_type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemNetType {
    #[default]
    Unknown,
    Local,
    Net,
}

/// Pure-Rust representation of `VLCInputItem` / `input_item_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcInputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub input_type: InputItemType,
    pub net_type: InputItemNetType,
    pub meta: VlcMeta,
}

impl Default for VlcInputItem {
    fn default() -> Self {
        Self {
            uri: String::from("vlc://nop"),
            name: String::new(),
            duration: VLC_TICK_INVALID,
            input_type: InputItemType::Unknown,
            net_type: InputItemNetType::Unknown,
            meta: VlcMeta::new(),
        }
    }
}

impl VlcInputItem {
    /// Mirrors `input_item_NewExt(psz_uri, psz_name, i_duration, type, net)`.
    pub fn new_ext(
        uri: impl Into<String>,
        name: impl Into<String>,
        duration: VlcTick,
        input_type: InputItemType,
        net_type: InputItemNetType,
    ) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            duration,
            input_type,
            net_type,
            meta: VlcMeta::new(),
        }
    }

    /// Returns the MRL/URI of this input item.
    pub fn mrl(&self) -> &str {
        &self.uri
    }
}

/// Pure-Rust representation of `input_item_node_t`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InputItemNode {
    pub item: Option<Arc<VlcInputItem>>,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    /// Mirrors `input_item_node_Create`.
    pub fn new(item: Option<VlcInputItem>) -> Self {
        Self {
            item: item.map(Arc::new),
            children: Vec::new(),
        }
    }

    /// Mirrors `input_item_node_AppendNode`.
    pub fn append_node(&mut self, child: InputItemNode) {
        self.children.push(child);
    }

    /// Removes and drops all direct child nodes.
    pub fn clear_children(&mut self) {
        self.children.clear();
    }

    /// Returns the number of direct child nodes (`i_children`).
    pub fn child_count(&self) -> usize {
        self.children.len()
    }
}

/// Pure-Rust wrapper mirroring `@class VLCInputNode`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcInputNode {
    node: InputItemNode,
    children_cache_valid: bool,
}

impl VlcInputNode {
    /// Initializes a `VlcInputNode` wrapping an `InputItemNode`.
    pub fn init_with_input_node(node: InputItemNode) -> Self {
        Self {
            node,
            children_cache_valid: false,
        }
    }

    /// Returns the underlying `VlcInputItem`, if any (`inputItem`).
    pub fn input_item(&self) -> Option<&VlcInputItem> {
        self.node.item.as_deref()
    }

    /// Returns a reference to the underlying `InputItemNode` (`vlcInputItemNode`).
    pub fn vlc_input_item_node(&self) -> &InputItemNode {
        &self.node
    }

    /// Returns a mutable reference to the underlying `InputItemNode`.
    pub fn vlc_input_item_node_mut(&mut self) -> &mut InputItemNode {
        self.children_cache_valid = false;
        &mut self.node
    }

    /// Clears the node's cached child array (`clearChildrenCache`).
    pub fn clear_children_cache(&mut self) {
        self.children_cache_valid = false;
    }

    /// Returns whether the cached child snapshot is currently valid.
    pub fn has_valid_children_cache(&self) -> bool {
        self.children_cache_valid
    }

    /// Materializes child `VlcInputNode` wrappers and marks the cache valid.
    pub fn children(&mut self) -> Vec<VlcInputNode> {
        self.children_cache_valid = true;
        self.node
            .children
            .iter()
            .cloned()
            .map(VlcInputNode::init_with_input_node)
            .collect()
    }
}

/// Pure-Rust representation of `vlc_media_tree_t`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMediaTree {
    pub root: InputItemNode,
    pub locked: bool,
}

impl VlcMediaTree {
    /// Creates an empty media tree (`vlc_media_tree_New`).
    pub fn new() -> Self {
        Self {
            root: InputItemNode::new(None),
            locked: false,
        }
    }
}

/// Pure-Rust representation of `vlc_media_source_t` (`description` + `tree`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMediaSourceDescriptor {
    pub description: String,
    pub tree: VlcMediaTree,
}

impl VlcMediaSourceDescriptor {
    /// Creates a descriptor with a description string and an empty media tree.
    pub fn new(description: impl Into<String>) -> Self {
        Self {
            description: description.into(),
            tree: VlcMediaTree::new(),
        }
    }
}

/// Pure-Rust representation of `vlc_preparser_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPreparser {
    pub id: u64,
    pub max_threads: usize,
    pub submitted_uris: Vec<String>,
}

impl Default for VlcPreparser {
    fn default() -> Self {
        Self {
            id: 1,
            max_threads: 1,
            submitted_uris: Vec::new(),
        }
    }
}

impl VlcPreparser {
    /// Creates a preparser instance with the specified worker count.
    pub fn new(id: u64, max_threads: usize) -> Self {
        Self {
            id,
            max_threads: max_threads.max(1),
            submitted_uris: Vec::new(),
        }
    }

    /// Submits an item URI for preparsing and returns the resulting preparse status.
    pub fn submit_preparse(&mut self, uri: &str) -> VlcResult<i32> {
        if uri.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "cannot preparse empty input item URI".to_string(),
            ));
        }
        self.submitted_uris.push(uri.to_string());
        Ok(VLC_PREPARSE_STATUS_SUCCESS)
    }
}

/// Notification event emitted by [`VlcMediaSource`] matching the `NSNotificationCenter`
/// constants declared in `VLCMediaSource.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaSourceNotification {
    pub name: &'static str,
    pub input_item: Option<VlcInputItem>,
    pub preparse_status: Option<i32>,
}

/// Callback signature for `willStartGeneratingChildNodesForNodeHandler` and
/// `didFinishGeneratingChildNodesForNodeHandler`.
pub type NodeLifecycleHandler = Arc<dyn Fn(&InputItemNode) + Send + Sync>;

/// Pure-Rust port of `@interface VLCMediaSource` from
/// `modules/gui/macosx/library/media-source/VLCMediaSource.h`.
pub struct VlcMediaSource {
    media_source: Option<VlcMediaSourceDescriptor>,
    preparser: Option<VlcPreparser>,
    category: ServicesDiscoveryCategory,
    responds_to_disk_changes: bool,
    notifications: VecDeque<VlcMediaSourceNotification>,
    will_start_generating_child_nodes_for_node_handler: Option<NodeLifecycleHandler>,
    did_finish_generating_child_nodes_for_node_handler: Option<NodeLifecycleHandler>,
}

impl fmt::Debug for VlcMediaSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcMediaSource")
            .field("description", &self.media_source_description())
            .field("category", &self.category)
            .field("responds_to_disk_changes", &self.responds_to_disk_changes)
            .field("notifications_len", &self.notifications.len())
            .finish()
    }
}

impl VlcMediaSource {
    /// Mirrors `-[VLCMediaSource initForLocalDevices:]`.
    pub fn init_for_local_devices(preparser: Option<VlcPreparser>) -> Self {
        Self {
            media_source: Some(VlcMediaSourceDescriptor::new(LOCAL_DEVICES_DESCRIPTION)),
            preparser,
            category: ServicesDiscoveryCategory::MyComputer,
            responds_to_disk_changes: false,
            notifications: VecDeque::new(),
            will_start_generating_child_nodes_for_node_handler: None,
            did_finish_generating_child_nodes_for_node_handler: None,
        }
    }

    /// Mirrors `-[VLCMediaSource initWithMediaSource:andPreparser:forCategory:]`.
    pub fn init_with_media_source(
        media_source: Option<VlcMediaSourceDescriptor>,
        preparser: Option<VlcPreparser>,
        category: ServicesDiscoveryCategory,
    ) -> Self {
        Self {
            media_source,
            preparser,
            category,
            responds_to_disk_changes: false,
            notifications: VecDeque::new(),
            will_start_generating_child_nodes_for_node_handler: None,
            did_finish_generating_child_nodes_for_node_handler: None,
        }
    }

    /// Mirrors `-[VLCMediaSource initMyFoldersMediaSourceWithPreparser:]`.
    pub fn init_my_folders_media_source_with_preparser(preparser: Option<VlcPreparser>) -> Self {
        Self {
            media_source: Some(VlcMediaSourceDescriptor::new(MY_FOLDERS_DESCRIPTION)),
            preparser,
            category: ServicesDiscoveryCategory::MyComputer,
            responds_to_disk_changes: false,
            notifications: VecDeque::new(),
            will_start_generating_child_nodes_for_node_handler: None,
            did_finish_generating_child_nodes_for_node_handler: None,
        }
    }

    /// Mirrors `-[VLCMediaSource initWithFolderMrl:andPreparser:]`.
    ///
    /// For `file://` URLs, verifies that the target path exists and is a directory;
    /// for non-file MRLs, creates a `ServicesDiscoveryCategory::Lan` remote-browse source.
    pub fn init_with_folder_mrl(
        mrl: &str,
        preparser: Option<VlcPreparser>,
    ) -> VlcResult<Self> {
        let trimmed = mrl.trim();
        if trimmed.is_empty() {
            return Err(VlcError::InvalidArg(
                "folder MRL must not be empty".to_string(),
            ));
        }

        let is_file_url = trimmed.starts_with("file://");
        let (category, description, net_type) = if is_file_url {
            let local_path = file_url_to_path(trimmed).ok_or_else(|| {
                VlcError::InvalidArg(format!("invalid file MRL: {trimmed}"))
            })?;
            if !local_path.is_dir() {
                return Err(VlcError::NotFound(format!(
                    "directory does not exist for MRL: {trimmed}"
                )));
            }
            (
                ServicesDiscoveryCategory::MyComputer,
                MY_FOLDERS_DESCRIPTION,
                InputItemNetType::Local,
            )
        } else {
            (
                ServicesDiscoveryCategory::Lan,
                REMOTE_BROWSE_DESCRIPTION,
                InputItemNetType::Net,
            )
        };

        let mut descriptor = VlcMediaSourceDescriptor::new(description);
        let dir_name = last_path_component(trimmed);
        let dir_item = VlcInputItem::new_ext(
            trimmed,
            dir_name,
            VLC_TICK_INVALID,
            InputItemType::Directory,
            net_type,
        );

        if is_file_url {
            descriptor.tree.root.item = Some(Arc::new(dir_item));
        } else {
            descriptor
                .tree
                .root
                .append_node(InputItemNode::new(Some(dir_item)));
        }

        Ok(Self {
            media_source: Some(descriptor),
            preparser,
            category,
            responds_to_disk_changes: false,
            notifications: VecDeque::new(),
            will_start_generating_child_nodes_for_node_handler: None,
            did_finish_generating_child_nodes_for_node_handler: None,
        })
    }

    /// Mirrors `-[VLCMediaSource preparseInputNodeWithinTree:]`.
    pub fn preparse_input_node_within_tree(
        &mut self,
        input_node: &mut VlcInputNode,
    ) -> VlcResult<()> {
        let Some(item) = input_node.input_item().cloned() else {
            return Ok(());
        };

        self.notifications.push_back(VlcMediaSourceNotification {
            name: VLC_MEDIA_SOURCE_PREPARSING_STARTED,
            input_item: Some(item.clone()),
            preparse_status: None,
        });

        let is_local_dir_or_disc = matches!(
            item.input_type,
            InputItemType::Directory | InputItemType::Disc
        ) && item.mrl().starts_with("file://");

        if is_local_dir_or_disc {
            let mrl = item.mrl().to_string();
            return self.generate_child_nodes_for_directory_node(input_node, &mrl);
        }

        let Some(preparser) = self.preparser.as_mut() else {
            self.notifications.push_back(VlcMediaSourceNotification {
                name: VLC_MEDIA_SOURCE_PREPARSING_ENDED,
                input_item: Some(item),
                preparse_status: Some(VLC_PREPARSE_STATUS_NO_MEM),
            });
            return Err(VlcError::NoMem);
        };

        match preparser.submit_preparse(item.mrl()) {
            Ok(status) => {
                self.notifications.push_back(VlcMediaSourceNotification {
                    name: VLC_MEDIA_SOURCE_PREPARSING_ENDED,
                    input_item: Some(item),
                    preparse_status: Some(status),
                });
                Ok(())
            }
            Err(err) => {
                self.notifications.push_back(VlcMediaSourceNotification {
                    name: VLC_MEDIA_SOURCE_PREPARSING_ENDED,
                    input_item: Some(item),
                    preparse_status: Some(VLC_PREPARSE_STATUS_GENERIC_ERROR),
                });
                Err(err)
            }
        }
    }

    /// Mirrors `-[VLCMediaSource childCountForInputNode:error:]`.
    ///
    /// Returns `Ok(None)` when this media source cannot count children directly.
    pub fn child_count_for_input_node(&self, _input_node: &VlcInputNode) -> VlcResult<Option<usize>> {
        Ok(None)
    }

    /// Mirrors `-[VLCMediaSource clearChildNodesForNode:]`.
    pub fn clear_child_nodes_for_node(&self, input_node: &mut InputItemNode) {
        input_node.clear_children();
    }

    /// Mirrors `-[VLCMediaSource generateChildNodesForDirectoryNode:withUrl:]`.
    pub fn generate_child_nodes_for_directory_node(
        &mut self,
        directory_input_node: &mut VlcInputNode,
        directory_url: &str,
    ) -> VlcResult<()> {
        directory_input_node.clear_children_cache();
        let parent_item = directory_input_node.input_item().cloned();

        if let Some(handler) = &self.will_start_generating_child_nodes_for_node_handler {
            handler(directory_input_node.vlc_input_item_node());
        }

        self.clear_child_nodes_for_node(directory_input_node.vlc_input_item_node_mut());

        let dir_path = file_url_to_path(directory_url).ok_or_else(|| {
            VlcError::InvalidArg(format!("expected file:// URL, got: {directory_url}"))
        })?;

        let read_dir = match fs::read_dir(&dir_path) {
            Ok(iter) => iter,
            Err(err) => {
                if let Some(handler) = &self.did_finish_generating_child_nodes_for_node_handler {
                    handler(directory_input_node.vlc_input_item_node());
                }
                self.notifications.push_back(VlcMediaSourceNotification {
                    name: VLC_MEDIA_SOURCE_PREPARSING_ENDED,
                    input_item: parent_item,
                    preparse_status: Some(VLC_PREPARSE_STATUS_GENERIC_ERROR),
                });
                return Err(VlcError::Io(err.to_string()));
            }
        };

        let mut entries: Vec<(bool, String, PathBuf)> = Vec::new();
        for entry_res in read_dir {
            let entry = match entry_res {
                Ok(e) => e,
                Err(_) => continue,
            };
            let file_name = entry.file_name().to_string_lossy().into_owned();
            // Skip hidden files, matching NSDirectoryEnumerationSkipsHiddenFiles.
            if file_name.starts_with('.') {
                continue;
            }
            let path = entry.path();
            let is_dir = path.is_dir();
            entries.push((is_dir, file_name, path));
        }

        // Directories first, then case-insensitive filename ordering.
        entries.sort_by(|(dir_a, name_a, _), (dir_b, name_b, _)| {
            match (dir_a, dir_b) {
                (true, false) => Ordering::Less,
                (false, true) => Ordering::Greater,
                _ => name_a.to_lowercase().cmp(&name_b.to_lowercase()),
            }
        });

        for (is_dir, file_name, path) in entries {
            let item_type = if is_dir {
                InputItemType::Directory
            } else {
                InputItemType::File
            };
            let uri = path_to_file_url(&path);
            let item = VlcInputItem::new_ext(
                uri,
                file_name,
                VLC_TICK_INVALID,
                item_type,
                InputItemNetType::Local,
            );
            directory_input_node
                .vlc_input_item_node_mut()
                .append_node(InputItemNode::new(Some(item)));
        }

        if let Some(handler) = &self.did_finish_generating_child_nodes_for_node_handler {
            handler(directory_input_node.vlc_input_item_node());
        }

        self.notifications.push_back(VlcMediaSourceNotification {
            name: VLC_MEDIA_SOURCE_PREPARSING_ENDED,
            input_item: parent_item,
            preparse_status: Some(VLC_PREPARSE_STATUS_SUCCESS),
        });

        Ok(())
    }

    /// Mirrors `-[VLCMediaSource observeInputNode:onChange:]`.
    pub fn observe_input_node<F>(
        &self,
        _input_node: &VlcInputNode,
        _on_change: F,
    ) -> Option<Box<dyn VlcMediaSourceNodeObservation>>
    where
        F: FnMut(VlcMediaSourceNodeChange) + 'static,
    {
        None
    }

    /// Mirrors `@property (nonatomic, readonly) NSString *mediaSourceDescription`.
    pub fn media_source_description(&self) -> &str {
        self.media_source
            .as_ref()
            .map(|ms| ms.description.as_str())
            .unwrap_or("")
    }

    /// Mirrors `@property (nonatomic, readonly) VLCInputNode *rootNode`.
    pub fn root_node(&self) -> Option<VlcInputNode> {
        self.media_source
            .as_ref()
            .map(|ms| VlcInputNode::init_with_input_node(ms.tree.root.clone()))
    }

    /// Mirrors `@property (nonatomic, readonly) enum services_discovery_category_e category`.
    pub fn category(&self) -> ServicesDiscoveryCategory {
        self.category
    }

    /// Mirrors `@property (nonatomic, readonly) NSString *categoryDescription`.
    pub fn category_description(&self) -> &'static str {
        self.category.description()
    }

    /// Sets `willStartGeneratingChildNodesForNodeHandler`.
    pub fn set_will_start_generating_child_nodes_for_node_handler(
        &mut self,
        handler: Option<NodeLifecycleHandler>,
    ) {
        self.will_start_generating_child_nodes_for_node_handler = handler;
    }

    /// Returns `willStartGeneratingChildNodesForNodeHandler`.
    pub fn will_start_generating_child_nodes_for_node_handler(
        &self,
    ) -> Option<&NodeLifecycleHandler> {
        self.will_start_generating_child_nodes_for_node_handler
            .as_ref()
    }

    /// Sets `didFinishGeneratingChildNodesForNodeHandler`.
    pub fn set_did_finish_generating_child_nodes_for_node_handler(
        &mut self,
        handler: Option<NodeLifecycleHandler>,
    ) {
        self.did_finish_generating_child_nodes_for_node_handler = handler;
    }

    /// Returns `didFinishGeneratingChildNodesForNodeHandler`.
    pub fn did_finish_generating_child_nodes_for_node_handler(
        &self,
    ) -> Option<&NodeLifecycleHandler> {
        self.did_finish_generating_child_nodes_for_node_handler
            .as_ref()
    }

    /// Pops the next queued notification emitted by this media source.
    pub fn pop_notification(&mut self) -> Option<VlcMediaSourceNotification> {
        self.notifications.pop_front()
    }

    /// Returns all currently queued notifications without removing them.
    pub fn pending_notifications(&self) -> &VecDeque<VlcMediaSourceNotification> {
        &self.notifications
    }
}

impl fmt::Display for VlcMediaSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VLCMediaSource — {}", self.media_source_description())
    }
}

fn last_path_component(mrl: &str) -> String {
    let trimmed = mrl.trim_end_matches(['/', '\\']);
    trimmed
        .rsplit(['/', '\\'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(trimmed)
        .to_string()
}

fn file_url_to_path(url: &str) -> Option<PathBuf> {
    let rest = url.strip_prefix("file://")?;
    let decoded = percent_decode(rest);
    let bytes = decoded.as_bytes();
    // Handle Windows drive URLs formatted as `file:///C:/...`.
    let normalized = if bytes.len() >= 3
        && bytes[0] == b'/'
        && bytes[1].is_ascii_alphabetic()
        && bytes[2] == b':'
    {
        &decoded[1..]
    } else {
        decoded.as_str()
    };
    if normalized.is_empty() {
        return None;
    }
    Some(PathBuf::from(normalized))
}

fn path_to_file_url(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    if raw.starts_with('/') {
        format!("file://{raw}")
    } else {
        format!("file:///{raw}")
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};

    #[test]
    fn category_descriptions_and_constants_match_upstream() {
        assert_eq!(VLC_MEDIA_SOURCE_CHILDREN_RESET, "VLCMediaSourceChildrenReset");
        assert_eq!(
            VLC_MEDIA_SOURCE_PREPARSING_ENDED,
            "VLCMediaSourcePreparsingEnded"
        );
        assert_eq!(
            ServicesDiscoveryCategory::Devices.description(),
            "Devices"
        );
        assert_eq!(ServicesDiscoveryCategory::Lan.description(), "LAN");
        assert_eq!(
            ServicesDiscoveryCategory::Internet.description(),
            "Internet"
        );
        assert_eq!(
            ServicesDiscoveryCategory::MyComputer.description(),
            "My Computer"
        );
        assert_eq!(ServicesDiscoveryCategory::from_raw(2), Some(ServicesDiscoveryCategory::Lan));
        assert_eq!(ServicesDiscoveryCategory::from_raw(99), None);
    }

    #[test]
    fn initializers_configure_expected_descriptions_and_categories() {
        let local = VlcMediaSource::init_for_local_devices(Some(VlcPreparser::default()));
        assert_eq!(local.media_source_description(), "My Machine");
        assert_eq!(local.category(), ServicesDiscoveryCategory::MyComputer);
        assert_eq!(local.category_description(), "My Computer");
        assert!(local.root_node().is_some());

        let my_folders =
            VlcMediaSource::init_my_folders_media_source_with_preparser(None);
        assert_eq!(my_folders.media_source_description(), "My Folders");
        assert_eq!(my_folders.category(), ServicesDiscoveryCategory::MyComputer);

        let remote = VlcMediaSource::init_with_folder_mrl("smb://nas.local/movies", None)
            .expect("remote LAN MRL should initialize");
        assert_eq!(remote.media_source_description(), "Remote Browse");
        assert_eq!(remote.category(), ServicesDiscoveryCategory::Lan);
        let root = remote.root_node().expect("remote root node");
        assert_eq!(root.vlc_input_item_node().child_count(), 1);
        assert_eq!(
            root.vlc_input_item_node().children[0]
                .item
                .as_ref()
                .map(|i| i.name.as_str()),
            Some("movies")
        );
    }

    #[test]
    fn preparse_input_node_emits_notifications_and_handles_missing_preparser() {
        let mut no_preparser = VlcMediaSource::init_with_media_source(
            Some(VlcMediaSourceDescriptor::new("UPnP")),
            None,
            ServicesDiscoveryCategory::Lan,
        );
        let mut stream_node = VlcInputNode::init_with_input_node(InputItemNode::new(Some(
            VlcInputItem::new_ext(
                "http://example.org/video.mp4",
                "video.mp4",
                VLC_TICK_INVALID,
                InputItemType::Stream,
                InputItemNetType::Net,
            ),
        )));

        let err = no_preparser
            .preparse_input_node_within_tree(&mut stream_node)
            .expect_err("missing preparser must report NoMem");
        assert_eq!(err, VlcError::NoMem);
        assert_eq!(
            no_preparser.pop_notification().map(|n| n.name),
            Some(VLC_MEDIA_SOURCE_PREPARSING_STARTED)
        );
        let ended = no_preparser
            .pop_notification()
            .expect("ended notification should be queued");
        assert_eq!(ended.name, VLC_MEDIA_SOURCE_PREPARSING_ENDED);
        assert_eq!(ended.preparse_status, Some(VLC_PREPARSE_STATUS_NO_MEM));

        let mut with_preparser = VlcMediaSource::init_with_media_source(
            Some(VlcMediaSourceDescriptor::new("UPnP")),
            Some(VlcPreparser::new(1, 2)),
            ServicesDiscoveryCategory::Lan,
        );
        with_preparser
            .preparse_input_node_within_tree(&mut stream_node)
            .expect("valid preparser should succeed");
        assert_eq!(
            with_preparser.pop_notification().map(|n| n.name),
            Some(VLC_MEDIA_SOURCE_PREPARSING_STARTED)
        );
        let ok_ended = with_preparser
            .pop_notification()
            .expect("success ended notification");
        assert_eq!(ok_ended.preparse_status, Some(VLC_PREPARSE_STATUS_SUCCESS));
    }

    #[test]
    fn generate_child_nodes_sorts_directories_before_files_and_fires_handlers() {
        let base_dir = std::env::temp_dir().join("vlc_media_source_rust_test_dir");
        let _ = fs::remove_dir_all(&base_dir);
        fs::create_dir_all(base_dir.join("beta_dir")).expect("create subdir");
        fs::write(base_dir.join("Alpha.mp4"), b"test").expect("create file");
        fs::write(base_dir.join(".hidden"), b"skip").expect("create hidden file");

        let folder_mrl = path_to_file_url(&base_dir);
        let mut source = VlcMediaSource::init_with_folder_mrl(&folder_mrl, None)
            .expect("existing directory file:// MRL should initialize");

        let started_calls = Arc::new(AtomicUsize::new(0));
        let finished_calls = Arc::new(AtomicUsize::new(0));
        let started_clone = Arc::clone(&started_calls);
        let finished_clone = Arc::clone(&finished_calls);

        source.set_will_start_generating_child_nodes_for_node_handler(Some(Arc::new(move |_| {
            started_clone.fetch_add(1, AtomicOrdering::SeqCst);
        })));
        source.set_did_finish_generating_child_nodes_for_node_handler(Some(Arc::new(move |_| {
            finished_clone.fetch_add(1, AtomicOrdering::SeqCst);
        })));

        let mut root = source.root_node().expect("root node");
        source
            .generate_child_nodes_for_directory_node(&mut root, &folder_mrl)
            .expect("directory enumeration should succeed");

        assert_eq!(started_calls.load(AtomicOrdering::SeqCst), 1);
        assert_eq!(finished_calls.load(AtomicOrdering::SeqCst), 1);

        let children = root.children();
        assert_eq!(children.len(), 2);
        assert_eq!(
            children[0].input_item().map(|i| (i.name.as_str(), i.input_type)),
            Some(("beta_dir", InputItemType::Directory))
        );
        assert_eq!(
            children[1].input_item().map(|i| (i.name.as_str(), i.input_type)),
            Some(("Alpha.mp4", InputItemType::File))
        );
        assert_eq!(source.child_count_for_input_node(&root), Ok(None));

        let mut obs = VlcMediaSourceObservationHandle::new(&folder_mrl);
        assert!(!obs.is_cancelled());
        obs.cancel();
        assert!(obs.is_cancelled());

        let _ = fs::remove_dir_all(&base_dir);
    }
}
