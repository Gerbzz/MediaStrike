//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/vars/playtree.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/vars/playtree.hpp` (~86 LOC, paired semantics from
//!   `modules/gui/skins2/vars/playtree.cpp` and `modules/gui/skins2/utils/var_tree.hpp`)
//! - Copyright (C) 2005 the VideoLAN team
//! - Authors: Antoine Cellerier <dionoea@videolan.org>,
//!   Clément Stenac <zorglub@videolan.org>, Erwan Tulou <erwan10@videolan.org>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Provides [`Playtree`], the skins2 playlist tree variable bridging a VLC
//! playlist (`VlcPlaylist`) with a hierarchical [`VarTree`] and observable
//! [`TreeUpdate`] notifications.

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;
use std::ops::Deref;
use std::sync::{Arc, Mutex};

/// Variable type identifier for [`VarTree`] / [`Playtree`] (`VarTree::m_type = "tree"`).
pub const VAR_TREE_TYPE: &str = "tree";

/// Default display label of the top-level playlist node in [`Playtree::build_tree`].
pub const PLAYTREE_ROOT_LABEL: &str = "Playlist";

/// Path from the [`VarTree`] root to a descendant node (`children` indices).
pub type TreePath = Vec<usize>;

/// Unicode string wrapper mirroring `UString` from `modules/gui/skins2/utils/ustring.hpp`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct UString(String);

impl UString {
    /// Create a new `UString` from UTF-8 text.
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// Borrow the underlying UTF-8 string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Return the length in Unicode scalar values.
    pub fn len(&self) -> usize {
        self.0.chars().count()
    }

    /// Return `true` when the string is empty.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Deref for UString {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl fmt::Display for UString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<&str> for UString {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

impl From<String> for UString {
    fn from(value: String) -> Self {
        Self(value)
    }
}

/// Pure-Rust representation of `input_item_t` referenced by [`VarTree`] and [`VlcPlaylist`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    /// Stable item identity (replaces `input_item_t*` pointer equality).
    pub id: u64,
    /// Media URI (`psz_uri`).
    pub uri: String,
    /// Item name (`psz_name`).
    pub name: String,
    /// Optional explicit title metadata.
    pub title: Option<String>,
    /// Media duration in VLC ticks.
    pub duration: VlcTick,
    /// Metadata dictionary (`vlc_meta_t`).
    pub meta: VlcMeta,
}

impl InputItem {
    /// Construct a new `InputItem` with a unique `id`, `uri`, and optional `name`.
    pub fn new(id: u64, uri: impl Into<String>, name: Option<String>) -> Self {
        let uri_str = uri.into();
        let resolved_name = name.unwrap_or_else(|| fallback_name_from_uri(&uri_str));
        Self {
            id,
            uri: uri_str,
            name: resolved_name,
            title: None,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }

    /// Return the display title falling back to item name or URI (`input_item_GetTitleFbName`).
    pub fn title_fb_name(&self) -> &str {
        if let Some(title) = self.title.as_deref().filter(|s| !s.is_empty()) {
            return title;
        }
        if let Some(meta_title) = self.meta.get("title").filter(|s| !s.is_empty()) {
            return meta_title;
        }
        if !self.name.is_empty() {
            return &self.name;
        }
        &self.uri
    }
}

fn fallback_name_from_uri(uri: &str) -> String {
    let trimmed = uri.trim_end_matches('/');
    if let Some((_, tail)) = trimmed.rsplit_once('/') {
        if !tail.is_empty() {
            return tail.to_owned();
        }
    }
    uri.to_owned()
}

/// Entry stored inside [`VlcPlaylist`] (`vlc_playlist_item_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistItem {
    /// Unique playlist item identifier.
    pub id: u64,
    /// Associated input media item (`vlc_playlist_item_GetMedia`).
    pub media: Arc<InputItem>,
}

/// In-memory pure-Rust model of `vlc_playlist_t` used by [`Playtree`].
#[derive(Debug, Clone, Default)]
pub struct VlcPlaylist {
    items: Vec<PlaylistItem>,
    current_index: isize,
    next_id: u64,
}

impl VlcPlaylist {
    /// Create an empty playlist with no active item (`current_index = -1`).
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            current_index: -1,
            next_id: 1,
        }
    }

    /// Allocate a fresh monotonic identifier for newly created items.
    pub fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    /// Return the number of items (`vlc_playlist_Count`).
    pub fn count(&self) -> usize {
        self.items.len()
    }

    /// Return `true` when the playlist has no items.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Borrow the item at `pos` (`vlc_playlist_Get`).
    pub fn get(&self, pos: usize) -> Option<&PlaylistItem> {
        self.items.get(pos)
    }

    /// Return the index of the first item whose media matches `media_id`
    /// (`vlc_playlist_IndexOfMedia`).
    pub fn index_of_media(&self, media_id: u64) -> Option<usize> {
        self.items.iter().position(|it| it.media.id == media_id)
    }

    /// Append a media item to the end of the playlist and return its index.
    pub fn append_media(&mut self, media: Arc<InputItem>) -> usize {
        let id = self.alloc_id();
        self.items.push(PlaylistItem { id, media });
        self.items.len() - 1
    }

    /// Insert a media item at `pos` (clamped to `self.items.len()`, `vlc_playlist_Insert`).
    pub fn insert_media(&mut self, pos: usize, media: Arc<InputItem>) -> usize {
        let insert_at = pos.min(self.items.len());
        let id = self.alloc_id();
        self.items.insert(insert_at, PlaylistItem { id, media });
        if self.current_index >= 0 && (insert_at as isize) <= self.current_index {
            self.current_index += 1;
        }
        insert_at
    }

    /// Remove `count` items starting at `pos` (`vlc_playlist_Remove`).
    pub fn remove(&mut self, pos: usize, count: usize) -> usize {
        if pos >= self.items.len() || count == 0 {
            return 0;
        }
        let end = pos.saturating_add(count).min(self.items.len());
        let removed = end - pos;
        self.items.drain(pos..end);

        if self.current_index >= 0 {
            let cur = self.current_index as usize;
            if cur >= pos && cur < end {
                self.current_index = -1;
            } else if cur >= end {
                self.current_index -= removed as isize;
            }
        }
        removed
    }

    /// Return the active playing index, or `-1` when nothing is playing
    /// (`vlc_playlist_GetCurrentIndex`).
    pub fn current_index(&self) -> isize {
        self.current_index
    }

    /// Start playing the item at `pos` (`vlc_playlist_PlayAt`).
    pub fn play_at(&mut self, pos: usize) -> VlcResult<()> {
        if pos >= self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "playlist index {pos} out of bounds (len {})",
                self.items.len()
            )));
        }
        self.current_index = pos as isize;
        Ok(())
    }
}

/// Thread-safe handle to a [`VlcPlaylist`] (`vlc_playlist_Lock` / `vlc_playlist_Unlock`).
pub type SharedPlaylist = Arc<Mutex<VlcPlaylist>>;

/// Notification kind matching `tree_update::type_t` in `var_tree.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TreeUpdateType {
    ItemUpdated,
    ItemInserted,
    ItemDeleted,
    DeletingItem,
    ResetAll,
    SliderChanged,
}

/// Tree change event emitted to observers (`struct tree_update` in `var_tree.hpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TreeUpdate {
    pub kind: TreeUpdateType,
    pub path: Option<TreePath>,
}

impl TreeUpdate {
    /// Construct a new [`TreeUpdate`] event.
    pub fn new(kind: TreeUpdateType, path: Option<TreePath>) -> Self {
        Self { kind, path }
    }
}

/// Observer callback trait for [`Playtree`] / [`VarTree`] updates (`Observer<VarTree, tree_update>`).
pub trait TreeObserver: Send + Sync {
    /// Called whenever the playtree emits a [`TreeUpdate`] notification.
    fn on_update(&mut self, update: &TreeUpdate);
}

/// Shared observer handle stored by [`Playtree`].
pub type TreeObserverHandle = Arc<Mutex<dyn TreeObserver>>;

/// Hierarchical skins2 tree node (`class VarTree` in `modules/gui/skins2/utils/var_tree.hpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct VarTree {
    media: Option<Arc<InputItem>>,
    title: UString,
    readonly: bool,
    selected: bool,
    playing: bool,
    expanded: bool,
    flat: bool,
    position: f32,
    children: Vec<VarTree>,
}

impl Default for VarTree {
    fn default() -> Self {
        Self::new()
    }
}

impl VarTree {
    /// Create an empty root `VarTree` node with `position = 1.0`.
    pub fn new() -> Self {
        Self {
            media: None,
            title: UString::default(),
            readonly: false,
            selected: false,
            playing: false,
            expanded: false,
            flat: false,
            position: 1.0,
            children: Vec::new(),
        }
    }

    /// Create a child `VarTree` node with explicit metadata and state flags.
    pub fn with_item(
        media: Option<Arc<InputItem>>,
        title: UString,
        selected: bool,
        playing: bool,
        expanded: bool,
        readonly: bool,
    ) -> Self {
        Self {
            media,
            title,
            readonly,
            selected,
            playing,
            expanded,
            flat: false,
            position: 1.0,
            children: Vec::new(),
        }
    }

    /// Return the variable type identifier (`"tree"`).
    pub fn get_type(&self) -> &str {
        VAR_TREE_TYPE
    }

    /// Add a child at `pos` (`None` appends to the end, matching `pos = -1`), returning its index.
    pub fn add(
        &mut self,
        media: Option<Arc<InputItem>>,
        title: UString,
        selected: bool,
        playing: bool,
        expanded: bool,
        readonly: bool,
        pos: Option<usize>,
    ) -> usize {
        let idx = match pos {
            Some(p) if p <= self.children.len() => p,
            _ => self.children.len(),
        };
        self.children.insert(
            idx,
            VarTree::with_item(media, title, selected, playing, expanded, readonly),
        );
        idx
    }

    /// Remove all direct children (`VarTree::clear()`).
    pub fn clear(&mut self) {
        self.children.clear();
    }

    /// Return the number of direct children (`VarTree::size()`).
    pub fn size(&self) -> usize {
        self.children.len()
    }

    /// Return `true` if this node has no direct children.
    pub fn is_empty(&self) -> bool {
        self.children.is_empty()
    }

    /// Return the associated media item, if any.
    pub fn media(&self) -> Option<&Arc<InputItem>> {
        self.media.as_ref()
    }

    /// Replace the associated media item.
    pub fn set_media(&mut self, media: Option<Arc<InputItem>>) {
        self.media = media;
    }

    /// Return the display string (`getString()`).
    pub fn string(&self) -> &UString {
        &self.title
    }

    /// Set the display string (`setString()`).
    pub fn set_string(&mut self, val: UString) {
        self.title = val;
    }

    pub fn is_readonly(&self) -> bool {
        self.readonly
    }

    pub fn is_selected(&self) -> bool {
        self.selected
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    pub fn is_expanded(&self) -> bool {
        self.expanded
    }

    pub fn is_flat(&self) -> bool {
        self.flat
    }

    pub fn set_readonly(&mut self, val: bool) {
        self.readonly = val;
    }

    pub fn set_selected(&mut self, val: bool) {
        self.selected = val;
    }

    pub fn set_playing(&mut self, val: bool) {
        self.playing = val;
    }

    pub fn set_expanded(&mut self, val: bool) {
        self.expanded = val;
    }

    pub fn set_flat(&mut self, val: bool) {
        self.flat = val;
    }

    pub fn toggle_selected(&mut self) {
        self.selected = !self.selected;
    }

    pub fn toggle_expanded(&mut self) {
        self.expanded = !self.expanded;
    }

    /// Return the scroll slider position in `[0.0, 1.0]`.
    pub fn position(&self) -> f32 {
        self.position
    }

    /// Set the scroll slider position, clamped to `[0.0, 1.0]`.
    pub fn set_position(&mut self, percentage: f32) {
        self.position = if percentage.is_nan() {
            0.0
        } else {
            percentage.clamp(0.0, 1.0)
        };
    }

    /// Borrow direct children.
    pub fn children(&self) -> &[VarTree] {
        &self.children
    }

    /// Mutably borrow direct children.
    pub fn children_mut(&mut self) -> &mut Vec<VarTree> {
        &mut self.children
    }

    /// Resolve a node reference by [`TreePath`].
    pub fn node_at(&self, path: &[usize]) -> Option<&VarTree> {
        let mut cur = self;
        for &idx in path {
            cur = cur.children.get(idx)?;
        }
        Some(cur)
    }

    /// Mutably resolve a node reference by [`TreePath`].
    pub fn node_at_mut(&mut self, path: &[usize]) -> Option<&mut VarTree> {
        let mut cur = self;
        for &idx in path {
            cur = cur.children.get_mut(idx)?;
        }
        Some(cur)
    }

    /// Remove the child addressed by `path` (non-empty) and return it if present.
    pub fn remove_at(&mut self, path: &[usize]) -> Option<VarTree> {
        let (&last, parent_path) = path.split_last()?;
        let parent = self.node_at_mut(parent_path)?;
        if last < parent.children.len() {
            Some(parent.children.remove(last))
        } else {
            None
        }
    }

    /// Return the pre-order next node path (`VarTree::getNextItem`).
    pub fn next_item_path(&self, path: &[usize]) -> Option<TreePath> {
        let node = self.node_at(path)?;
        if !node.children.is_empty() {
            let mut next = path.to_vec();
            next.push(0);
            return Some(next);
        }
        self.next_sibling_or_uncle_path(path)
    }

    /// Return the next sibling or ancestor's next sibling (`VarTree::getNextSiblingOrUncle`).
    pub fn next_sibling_or_uncle_path(&self, path: &[usize]) -> Option<TreePath> {
        for depth in (0..path.len()).rev() {
            let parent_path = &path[..depth];
            if let Some(parent) = self.node_at(parent_path) {
                let next_idx = path[depth] + 1;
                if next_idx < parent.children.len() {
                    let mut next = parent_path.to_vec();
                    next.push(next_idx);
                    return Some(next);
                }
            }
        }
        None
    }

    /// Count visible items respecting `expanded` flags (`VarTree::visibleItems`).
    pub fn visible_items(&self) -> usize {
        let mut count = self.children.len();
        for child in &self.children {
            if child.expanded {
                count += child.visible_items();
            }
        }
        count
    }

    /// Clear `selected` recursively across the subtree (`VarTree::unselectTree`).
    pub fn unselect_tree(&mut self) {
        self.selected = false;
        for child in &mut self.children {
            child.unselect_tree();
        }
    }
}

/// Variable for the VLC playlist in tree format (`class Playtree : public VarTree`).
pub struct Playtree {
    tree: VarTree,
    playlist: SharedPlaylist,
    current_index: i32,
    observers: Mutex<Vec<TreeObserverHandle>>,
}

impl Playtree {
    /// Construct a `Playtree` bound to `playlist` and populate the initial tree (`Playtree::Playtree`).
    pub fn new(playlist: SharedPlaylist) -> Self {
        let mut pt = Self {
            tree: VarTree::new(),
            playlist,
            current_index: -1,
            observers: Mutex::new(Vec::new()),
        };
        pt.build_tree();
        pt
    }

    /// Access the underlying [`VarTree`] root.
    pub fn tree(&self) -> &VarTree {
        &self.tree
    }

    /// Mutably access the underlying [`VarTree`] root.
    pub fn tree_mut(&mut self) -> &mut VarTree {
        &mut self.tree
    }

    /// Access the underlying [`SharedPlaylist`].
    pub fn playlist(&self) -> &SharedPlaylist {
        &self.playlist
    }

    /// Return the currently tracked playing index (`m_currentIndex`, `-1` when none).
    pub fn current_index(&self) -> i32 {
        self.current_index
    }

    /// Return the variable type identifier (`"tree"`).
    pub fn get_type(&self) -> &str {
        self.tree.get_type()
    }

    /// Register an observer if not already registered (`Subject::addObserver`).
    pub fn add_observer(&self, observer: TreeObserverHandle) {
        let mut guard = self
            .observers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !guard
            .iter()
            .any(|existing| Arc::ptr_eq(existing, &observer))
        {
            guard.push(observer);
        }
    }

    /// Unregister an observer (`Subject::delObserver`).
    pub fn del_observer(&self, observer: &TreeObserverHandle) {
        let mut guard = self
            .observers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.retain(|existing| !Arc::ptr_eq(existing, observer));
    }

    /// Return the number of registered observers.
    pub fn observer_count(&self) -> usize {
        self.observers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .len()
    }

    fn notify(&self, update: TreeUpdate) {
        let snapshot = {
            let guard = self
                .observers
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            guard.clone()
        };
        for observer in snapshot {
            let mut obs = observer
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            obs.on_update(&update);
        }
    }

    /// Remove the selected, non-readonly elements from the VLC playlist (`Playtree::delSelected`).
    ///
    /// Returns the number of playlist entries removed.
    pub fn del_selected(&mut self) -> usize {
        let mut media_ids_to_remove = Vec::new();
        let mut cur = if self.tree.is_empty() {
            None
        } else {
            Some(vec![0])
        };

        while let Some(path) = cur {
            let next = if let Some(node) = self.tree.node_at(&path) {
                if node.is_selected() && !node.is_readonly() {
                    if let Some(media) = node.media() {
                        media_ids_to_remove.push(media.id);
                    }
                    self.tree.next_sibling_or_uncle_path(&path)
                } else {
                    self.tree.next_item_path(&path)
                }
            } else {
                None
            };
            cur = next;
        }

        let mut removed = 0usize;
        let mut pl = self
            .playlist
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        for media_id in media_ids_to_remove {
            if let Some(idx) = pl.index_of_media(media_id) {
                removed += pl.remove(idx, 1);
            }
        }
        removed
    }

    /// Execute the action associated with the node at `item_path` (`Playtree::action`).
    ///
    /// Plays the node's media in the playlist if found and returns `true`.
    pub fn action(&mut self, item_path: &[usize]) -> bool {
        let Some(media_id) = self
            .tree
            .node_at(item_path)
            .and_then(|node| node.media().map(|m| m.id))
        else {
            return false;
        };

        let mut pl = self
            .playlist
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(idx) = pl.index_of_media(media_id) {
            pl.play_at(idx).is_ok()
        } else {
            false
        }
    }

    /// Rebuild the tree from the playlist and broadcast `ResetAll` (`Playtree::onChange`).
    pub fn on_change(&mut self) {
        self.build_tree();
        self.notify(TreeUpdate::new(TreeUpdateType::ResetAll, None));
    }

    /// Sync metadata, media pointer, and playing state for item at `pos` (`Playtree::onUpdateItem`).
    pub fn on_update_item(&mut self, pos: usize) {
        let Some(path) = self.get_playlist_it(pos as isize) else {
            return;
        };

        let media = {
            let pl = self
                .playlist
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            pl.get(pos).map(|item| Arc::clone(&item.media))
        };
        let Some(media) = media else {
            return;
        };

        let mut update_needed = false;
        if let Some(node) = self.tree.node_at_mut(&path) {
            let media_changed = node.media().map(|m| m.id) != Some(media.id);
            if media_changed {
                node.set_media(Some(Arc::clone(&media)));
            }

            let is_playing = (pos as i32) == self.current_index;
            if node.is_playing() != is_playing {
                node.set_playing(is_playing);
                update_needed = true;
            }

            let name = Self::get_title(&media);
            if &name != node.string() {
                node.set_string(name);
                update_needed = true;
            }
        }

        if update_needed {
            self.notify(TreeUpdate::new(TreeUpdateType::ItemUpdated, Some(path)));
        }
    }

    /// Update the highlighted playing item when playback switches to `pos` (`Playtree::onUpdatePlaying`).
    pub fn on_update_playing(&mut self, pos: i32) {
        if self.current_index != -1 && self.current_index != pos {
            if let Some(prev_path) = self.get_playlist_it(self.current_index as isize) {
                if let Some(prev_node) = self.tree.node_at_mut(&prev_path) {
                    prev_node.set_playing(false);
                    self.notify(TreeUpdate::new(TreeUpdateType::ItemUpdated, Some(prev_path)));
                }
            }
        }

        self.current_index = pos;
        if self.current_index != -1 {
            if let Some(cur_path) = self.get_playlist_it(self.current_index as isize) {
                if let Some(cur_node) = self.tree.node_at_mut(&cur_path) {
                    cur_node.set_playing(true);
                    self.notify(TreeUpdate::new(TreeUpdateType::ItemUpdated, Some(cur_path)));
                }
            }
        }
    }

    /// Append or insert the playlist entry at `pos` under the `"Playlist"` node (`Playtree::onAppend`).
    pub fn on_append(&mut self, pos: usize) {
        if self.tree.is_empty() {
            self.tree.add(
                None,
                UString::new(PLAYTREE_ROOT_LABEL),
                false,
                false,
                true,
                false,
                None,
            );
        }

        let (media, is_playing) = {
            let pl = self
                .playlist
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let Some(item) = pl.get(pos) else {
                return;
            };
            let is_playing = (pos as isize) == pl.current_index();
            (Arc::clone(&item.media), is_playing)
        };

        let title = Self::get_title(&media);
        let inserted_idx = {
            let root_node = &mut self.tree.children_mut()[0];
            root_node.set_expanded(true);
            root_node.add(
                Some(media),
                title,
                false,
                is_playing,
                false,
                false,
                Some(pos),
            )
        };

        self.notify(TreeUpdate::new(
            TreeUpdateType::ItemInserted,
            Some(vec![0, inserted_idx]),
        ));
    }

    /// Remove the tree entry corresponding to playlist position `pos` (`Playtree::onDelete`).
    pub fn on_delete(&mut self, pos: usize) {
        let Some(path) = self.get_playlist_it(pos as isize) else {
            return;
        };
        if path.is_empty() {
            return;
        }

        self.notify(TreeUpdate::new(
            TreeUpdateType::DeletingItem,
            Some(path.clone()),
        ));
        if self.tree.remove_at(&path).is_some() {
            self.notify(TreeUpdate::new(TreeUpdateType::ItemDeleted, None));
        }
    }

    /// Broadcast a slider position update (`Playtree::onUpdateSlider`).
    pub fn on_update_slider(&self) {
        self.notify(TreeUpdate::new(TreeUpdateType::SliderChanged, None));
    }

    /// Insert file paths or URIs relative to `item_path` into the playlist (`Playtree::insertItems`).
    ///
    /// When `start` is `true`, playback starts immediately on the first inserted item.
    /// Returns the number of items successfully inserted.
    pub fn insert_items(&mut self, item_path: &[usize], files: &[String], start: bool) -> usize {
        let resolved_path: TreePath = if item_path.is_empty() {
            match self.get_playlist_it(-1) {
                Some(p) => p,
                None => return 0,
            }
        } else {
            item_path.to_vec()
        };

        let playlist_root_path = self.get_playlist_it(-1);
        let is_expanded_non_empty = self
            .tree
            .node_at(&resolved_path)
            .is_some_and(|node| !node.is_empty() && node.is_expanded());
        let mut insert_pos = if Some(resolved_path.as_slice()) == playlist_root_path.as_deref() {
            if let Some(node) = self.tree.node_at_mut(&resolved_path) {
                node.set_expanded(true);
            }
            0usize
        } else if is_expanded_non_empty {
            0usize
        } else {
            resolved_path.last().copied().unwrap_or(0) + 1
        };

        let mut first = start;
        let mut inserted = 0usize;
        let mut pl = self
            .playlist
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        for file in files {
            let uri = if file.contains("://") {
                file.clone()
            } else {
                match path_to_uri(file) {
                    Some(u) => u,
                    None => continue,
                }
            };

            let id = pl.alloc_id();
            let item = Arc::new(InputItem::new(id, uri, None));
            let actual_pos = pl.insert_media(insert_pos, item);
            insert_pos = actual_pos + 1;
            inserted += 1;

            if first {
                first = false;
                let _ = pl.play_at(actual_pos);
            }
        }

        inserted
    }

    /// Build the entire tree from the current `VlcPlaylist` contents (`Playtree::buildTree`).
    fn build_tree(&mut self) {
        self.tree.clear();
        let playlist_idx = self.tree.add(
            None,
            UString::new(PLAYTREE_ROOT_LABEL),
            false,
            false,
            false,
            false,
            None,
        );

        let pl = self
            .playlist
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let count = pl.count();
        self.current_index = if pl.current_index() >= 0 {
            pl.current_index() as i32
        } else {
            -1
        };

        let playlist_node = &mut self.tree.children_mut()[playlist_idx];
        for pos in 0..count {
            if pos == 0 {
                playlist_node.set_expanded(true);
            }
            Self::build_node(&pl, pos, playlist_node);
        }
    }

    /// Append a single child node for playlist index `pos` (`Playtree::buildNode`).
    fn build_node(pl: &VlcPlaylist, pos: usize, node: &mut VarTree) {
        let Some(item) = pl.get(pos) else {
            return;
        };
        let media = Arc::clone(&item.media);
        let title = Self::get_title(&media);
        let is_playing = (pos as isize) == pl.current_index();
        node.add(Some(media), title, false, is_playing, false, false, None);
    }

    /// Resolve the display title for an [`InputItem`] (`Playtree::getTitle`).
    pub fn get_title(item: &InputItem) -> UString {
        UString::new(item.title_fb_name())
    }

    /// Return the path to the `"Playlist"` node (`pos == -1`) or the `pos`-th item
    /// (`pos >= 0`) (`Playtree::getPlaylistIt`).
    pub fn get_playlist_it(&self, pos: isize) -> Option<TreePath> {
        if self.tree.is_empty() {
            return None;
        }
        let mut cur = vec![0usize];
        if pos == -1 {
            return Some(cur);
        }
        if pos < -1 {
            return None;
        }

        cur = self.tree.next_item_path(&cur)?;
        for _ in 0..pos {
            cur = self.tree.next_item_path(&cur)?;
        }
        Some(cur)
    }
}

impl fmt::Debug for Playtree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Playtree")
            .field("type", &self.get_type())
            .field("current_index", &self.current_index)
            .field("tree", &self.tree)
            .field("observer_count", &self.observer_count())
            .finish()
    }
}

fn path_to_uri(path: &str) -> Option<String> {
    if path.is_empty() {
        return None;
    }
    let normalized = path.replace('\\', "/");
    let mut encoded = String::with_capacity(normalized.len() + 8);
    if normalized.starts_with('/') {
        encoded.push_str("file://");
    } else {
        encoded.push_str("file:///");
    }
    for byte in normalized.as_bytes() {
        match byte {
            b' ' => encoded.push_str("%20"),
            b'%' => encoded.push_str("%25"),
            b'#' => encoded.push_str("%23"),
            b'?' => encoded.push_str("%3F"),
            _ => encoded.push(*byte as char),
        }
    }
    Some(encoded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct RecordingObserver {
        events: Vec<TreeUpdate>,
    }

    impl TreeObserver for RecordingObserver {
        fn on_update(&mut self, update: &TreeUpdate) {
            self.events.push(update.clone());
        }
    }

    fn make_playlist_with_tracks(names: &[&str], active: isize) -> SharedPlaylist {
        let mut pl = VlcPlaylist::new();
        for &name in names {
            let id = pl.alloc_id();
            let mut item = InputItem::new(id, format!("file:///music/{name}.flac"), None);
            item.title = Some(name.to_owned());
            pl.append_media(Arc::new(item));
        }
        if active >= 0 {
            let _ = pl.play_at(active as usize);
        }
        Arc::new(Mutex::new(pl))
    }

    #[test]
    fn build_tree_and_playlist_iterator_positions() {
        let pl = make_playlist_with_tracks(&["Track 1", "Track 2", "Track 3"], 1);
        let pt = Playtree::new(pl);

        assert_eq!(pt.get_type(), VAR_TREE_TYPE);
        assert_eq!(pt.current_index(), 1);
        assert_eq!(pt.get_playlist_it(-1), Some(vec![0]));
        assert_eq!(pt.get_playlist_it(0), Some(vec![0, 0]));
        assert_eq!(pt.get_playlist_it(1), Some(vec![0, 1]));
        assert_eq!(pt.get_playlist_it(2), Some(vec![0, 2]));
        assert_eq!(pt.get_playlist_it(3), None);

        let root_node = pt.tree().node_at(&[0]).unwrap();
        assert_eq!(root_node.string().as_str(), PLAYTREE_ROOT_LABEL);
        assert!(root_node.is_expanded());
        assert_eq!(root_node.size(), 3);
        assert!(!root_node.children()[0].is_playing());
        assert!(root_node.children()[1].is_playing());
        assert_eq!(root_node.children()[2].string().as_str(), "Track 3");
    }

    #[test]
    fn on_update_playing_and_on_update_item_emit_notifications() {
        let pl = make_playlist_with_tracks(&["Alpha", "Beta"], 0);
        let mut pt = Playtree::new(Arc::clone(&pl));
        let obs = Arc::new(Mutex::new(RecordingObserver::default()));
        let handle: TreeObserverHandle = obs.clone();
        pt.add_observer(handle);

        pt.on_update_playing(1);
        assert_eq!(pt.current_index(), 1);
        assert!(!pt.tree().node_at(&[0, 0]).unwrap().is_playing());
        assert!(pt.tree().node_at(&[0, 1]).unwrap().is_playing());

        {
            let mut guard = pl.lock().unwrap();
            let id = guard.alloc_id();
            let mut updated = InputItem::new(id, "file:///music/beta_remaster.flac", None);
            updated.title = Some("Beta (Remastered)".to_owned());
            guard.remove(1, 1);
            guard.insert_media(1, Arc::new(updated));
        }

        pt.on_update_item(1);
        assert_eq!(
            pt.tree().node_at(&[0, 1]).unwrap().string().as_str(),
            "Beta (Remastered)"
        );

        let events = &obs.lock().unwrap().events;
        assert_eq!(events.len(), 3);
        assert_eq!(events[0], TreeUpdate::new(TreeUpdateType::ItemUpdated, Some(vec![0, 0])));
        assert_eq!(events[1], TreeUpdate::new(TreeUpdateType::ItemUpdated, Some(vec![0, 1])));
        assert_eq!(events[2], TreeUpdate::new(TreeUpdateType::ItemUpdated, Some(vec![0, 1])));
    }

    #[test]
    fn append_delete_and_del_selected_respect_readonly() {
        let pl = make_playlist_with_tracks(&["One", "Two"], -1);
        let mut pt = Playtree::new(Arc::clone(&pl));

        {
            let mut guard = pl.lock().unwrap();
            let id = guard.alloc_id();
            let mut item = InputItem::new(id, "file:///music/three.ogg", None);
            item.title = Some("Three".to_owned());
            guard.append_media(Arc::new(item));
        }
        pt.on_append(2);
        assert_eq!(pt.tree().node_at(&[0]).unwrap().size(), 3);

        pt.tree_mut().node_at_mut(&[0, 0]).unwrap().set_selected(true);
        pt.tree_mut().node_at_mut(&[0, 1]).unwrap().set_selected(true);
        // Mark index 1 readonly: del_selected must skip it.
        pt.tree_mut().node_at_mut(&[0, 1]).unwrap().set_readonly(true);

        let removed = pt.del_selected();
        assert_eq!(removed, 1);
        assert_eq!(pl.lock().unwrap().count(), 2);

        pt.on_delete(0);
        assert_eq!(pt.tree().node_at(&[0]).unwrap().size(), 2);
        assert_eq!(pt.tree().node_at(&[0, 0]).unwrap().string().as_str(), "Two");
    }

    #[test]
    fn insert_items_and_action_trigger_playback() {
        let pl = make_playlist_with_tracks(&["Initial"], -1);
        let mut pt = Playtree::new(Arc::clone(&pl));

        let files = vec![
            "https://example.org/stream.m3u8".to_owned(),
            "C:\\Music\\My Song.mp3".to_owned(),
        ];
        let count = pt.insert_items(&[0], &files, true);
        assert_eq!(count, 2);

        {
            let guard = pl.lock().unwrap();
            assert_eq!(guard.count(), 3);
            assert_eq!(guard.current_index(), 0);
            assert_eq!(guard.get(0).unwrap().media.uri, "https://example.org/stream.m3u8");
            assert_eq!(guard.get(1).unwrap().media.uri, "file:///C:/Music/My%20Song.mp3");
        }

        pt.on_change();
        assert!(pt.action(&[0, 2]));
        assert_eq!(pl.lock().unwrap().current_index(), 2);
    }
}
