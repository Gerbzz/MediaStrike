//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/vars/playtree.cpp`
//! (and its paired `Playtree` / `VarTree` contract from `playtree.hpp` and
//! `utils/var_tree.hpp`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/vars/playtree.cpp`
//! - Copyright (C) 2005 the VideoLAN team
//! - Authors: Antoine Cellerier, Clément Stenac, Erwan Tulou
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Opaque handle to a node inside a [`Playtree`] (`VarTree::Iterator` equivalent).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(pub usize);

/// Type of notification emitted when the playtree changes (`tree_update::type_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TreeUpdateType {
    ItemUpdated,
    ItemInserted,
    ItemDeleted,
    DeletingItem,
    ResetAll,
    SliderChanged,
}

/// Description of an update to the tree (`struct tree_update`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TreeUpdate {
    pub update_type: TreeUpdateType,
    /// `None` corresponds to `VarTree::end()`.
    pub item: Option<NodeId>,
}

impl TreeUpdate {
    pub const fn new(update_type: TreeUpdateType, item: Option<NodeId>) -> Self {
        Self { update_type, item }
    }
}

/// Observer receiving [`TreeUpdate`] notifications from [`Playtree`].
pub trait TreeObserver {
    fn on_tree_update(&mut self, update: &TreeUpdate);
}

/// Media item representation mirroring `input_item_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub id: u64,
    pub uri: String,
    pub title: Option<String>,
    pub name: Option<String>,
    pub meta: VlcMeta,
    pub duration: VlcTick,
}

impl InputItem {
    pub fn new(id: u64, uri: impl Into<String>, name: Option<String>) -> Self {
        Self {
            id,
            uri: uri.into(),
            title: None,
            name,
            meta: VlcMeta::new(),
            duration: VLC_TICK_INVALID,
        }
    }

    /// Mirrors `input_item_GetTitleFbName`: returns title if set, else name,
    /// else decoded filename/fallback from URI.
    pub fn title_fb_name(&self) -> String {
        if let Some(title) = &self.title {
            if !title.is_empty() {
                return title.clone();
            }
        }
        if let Some(title) = self.meta.get("title") {
            if !title.is_empty() {
                return title.to_string();
            }
        }
        if let Some(name) = &self.name {
            if !name.is_empty() {
                return name.clone();
            }
        }

        let no_frag = self.uri.split('#').next().unwrap_or(&self.uri);
        let no_query = no_frag.split('?').next().unwrap_or(no_frag);
        let tail = no_query
            .rsplit(['/', '\\'])
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.uri);
        percent_decode_lossy(tail)
    }
}

/// Entry inside [`VlcPlaylist`] mirroring `vlc_playlist_item_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistItem {
    pub id: u64,
    pub media: InputItem,
}

/// Thread-safe playlist model mirroring `vlc_playlist_t` operations used by
/// `playtree.cpp`.
#[derive(Debug, Clone)]
pub struct VlcPlaylist {
    items: Vec<PlaylistItem>,
    current_index: isize,
    next_item_id: u64,
    next_media_id: u64,
    last_played_index: Option<usize>,
}

impl Default for VlcPlaylist {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcPlaylist {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            current_index: -1,
            next_item_id: 1,
            next_media_id: 1,
            last_played_index: None,
        }
    }

    /// Allocates a new [`InputItem`] with a unique internal identity.
    pub fn create_media(&mut self, uri: impl Into<String>, name: Option<String>) -> InputItem {
        let id = self.next_media_id;
        self.next_media_id += 1;
        InputItem::new(id, uri, name)
    }

    /// Mirrors `vlc_playlist_Count`.
    pub fn count(&self) -> usize {
        self.items.len()
    }

    /// Mirrors `vlc_playlist_Get`.
    pub fn get(&self, index: usize) -> Option<&PlaylistItem> {
        self.items.get(index)
    }

    /// Mirrors `vlc_playlist_GetCurrentIndex`.
    pub fn current_index(&self) -> isize {
        self.current_index
    }

    /// Updates the current playing index directly (for test/playback state sync).
    pub fn set_current_index(&mut self, index: isize) {
        self.current_index = index;
    }

    /// Returns the index last passed to [`VlcPlaylist::play_at`], if any.
    pub fn last_played_index(&self) -> Option<usize> {
        self.last_played_index
    }

    /// Mirrors `vlc_playlist_IndexOfMedia`.
    pub fn index_of_media(&self, media_id: u64) -> isize {
        self.items
            .iter()
            .position(|item| item.media.id == media_id)
            .map(|idx| idx as isize)
            .unwrap_or(-1)
    }

    /// Mirrors `vlc_playlist_Insert`.
    pub fn insert(&mut self, index: usize, media_items: Vec<InputItem>) -> VlcResult<()> {
        if media_items.is_empty() {
            return Ok(());
        }
        let insert_at = index.min(self.items.len());
        let added = media_items.len();

        let mut new_entries = Vec::with_capacity(added);
        for mut media in media_items {
            if media.id == 0 {
                media.id = self.next_media_id;
                self.next_media_id += 1;
            }
            let item_id = self.next_item_id;
            self.next_item_id += 1;
            new_entries.push(PlaylistItem { id: item_id, media });
        }

        self.items.splice(insert_at..insert_at, new_entries);
        if self.current_index >= 0 && (self.current_index as usize) >= insert_at {
            self.current_index += added as isize;
        }
        Ok(())
    }

    /// Mirrors `vlc_playlist_Remove`.
    pub fn remove(&mut self, index: usize, count: usize) -> VlcResult<()> {
        let end = index
            .checked_add(count)
            .ok_or_else(|| VlcError::InvalidArg("remove range overflow".into()))?;
        if end > self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "remove range {index}..{end} exceeds playlist length {}",
                self.items.len()
            )));
        }
        if count == 0 {
            return Ok(());
        }

        self.items.drain(index..end);
        if self.current_index >= 0 {
            let cur = self.current_index as usize;
            if cur >= index && cur < end {
                self.current_index = -1;
            } else if cur >= end {
                self.current_index -= count as isize;
            }
        }
        Ok(())
    }

    /// Mirrors `vlc_playlist_PlayAt`.
    pub fn play_at(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "play_at index {index} out of bounds (len={})",
                self.items.len()
            )));
        }
        self.current_index = index as isize;
        self.last_played_index = Some(index);
        Ok(())
    }
}

/// Node in the skins2 variable tree (`VarTree` node).
#[derive(Debug, Clone)]
pub struct VarTreeNode {
    pub id: NodeId,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    pub media: Option<InputItem>,
    pub label: String,
    pub readonly: bool,
    pub selected: bool,
    pub playing: bool,
    pub expanded: bool,
}

impl VarTreeNode {
    pub fn media_id(&self) -> Option<u64> {
        self.media.as_ref().map(|m| m.id)
    }

    pub fn size(&self) -> usize {
        self.children.len()
    }
}

/// Skins2 playlist tree variable (`class Playtree : public VarTree`).
pub struct Playtree {
    nodes: Vec<Option<VarTreeNode>>,
    current_index: isize,
    playlist: Arc<Mutex<VlcPlaylist>>,
    position: f64,
    dont_move: bool,
    flat: bool,
    updates: Vec<TreeUpdate>,
    observers: Vec<Box<dyn TreeObserver>>,
}

impl Playtree {
    /// Mirrors `Playtree::Playtree( intf_thread_t *pIntf )`.
    pub fn new(playlist: Arc<Mutex<VlcPlaylist>>) -> Self {
        let mut tree = Self {
            nodes: vec![Some(VarTreeNode {
                id: NodeId(0),
                parent: None,
                children: Vec::new(),
                media: None,
                label: String::new(),
                readonly: false,
                selected: false,
                playing: false,
                expanded: false,
            })],
            current_index: -1,
            playlist,
            position: 1.0,
            dont_move: false,
            flat: false,
            updates: Vec::new(),
            observers: Vec::new(),
        };
        tree.build_tree();
        tree
    }

    /// Returns the root container node ID (equivalent to `this` in `VarTree`).
    pub const fn root_id(&self) -> NodeId {
        NodeId(0)
    }

    /// Returns the top-level `"Playlist"` entry node, if built.
    pub fn playlist_node_id(&self) -> Option<NodeId> {
        self.first_child(self.root_id())
    }

    /// Returns the tracked currently playing index (`m_currentIndex`).
    pub const fn current_index(&self) -> isize {
        self.current_index
    }

    /// Returns the shared playlist handle.
    pub fn playlist(&self) -> &Arc<Mutex<VlcPlaylist>> {
        &self.playlist
    }

    /// Returns the slider position value (`VarPercent`, in `[0.0, 1.0]`).
    pub const fn position(&self) -> f64 {
        self.position
    }

    /// Sets the slider position (`VarPercent::set`) and triggers `on_update_slider`.
    pub fn set_position(&mut self, value: f64) {
        let clamped = value.clamp(0.0, 1.0);
        self.position = clamped;
        if !self.dont_move {
            self.on_update_slider();
        }
    }

    /// Sets flat display mode (`VarTree::setFlat`).
    pub fn set_flat(&mut self, flat: bool) {
        self.flat = flat;
    }

    /// Returns whether flat display mode is enabled (`VarTree::isFlat`).
    pub const fn is_flat(&self) -> bool {
        self.flat
    }

    /// Registers an observer for [`TreeUpdate`] events.
    pub fn add_observer(&mut self, observer: Box<dyn TreeObserver>) {
        self.observers.push(observer);
    }

    /// Returns all recorded [`TreeUpdate`] events in order.
    pub fn updates(&self) -> &[TreeUpdate] {
        &self.updates
    }

    /// Drains and returns recorded [`TreeUpdate`] events.
    pub fn drain_updates(&mut self) -> Vec<TreeUpdate> {
        std::mem::take(&mut self.updates)
    }

    /// Returns a reference to a tree node by [`NodeId`].
    pub fn node(&self, id: NodeId) -> Option<&VarTreeNode> {
        self.nodes.get(id.0).and_then(|slot| slot.as_ref())
    }

    /// Returns a mutable reference to a tree node by [`NodeId`].
    pub fn node_mut(&mut self, id: NodeId) -> Option<&mut VarTreeNode> {
        self.nodes.get_mut(id.0).and_then(|slot| slot.as_mut())
    }

    /// Mirrors `VarTree::clear()`.
    pub fn clear(&mut self) {
        self.nodes.truncate(1);
        if let Some(root) = self.node_mut(self.root_id()) {
            root.children.clear();
        }
    }

    /// Mirrors `VarTree::add(...)`.
    #[allow(clippy::too_many_arguments)]
    pub fn add_node(
        &mut self,
        parent_id: NodeId,
        media: Option<InputItem>,
        label: impl Into<String>,
        selected: bool,
        playing: bool,
        expanded: bool,
        readonly: bool,
        pos: Option<usize>,
    ) -> VlcResult<NodeId> {
        if self.node(parent_id).is_none() {
            return Err(VlcError::InvalidArg(format!(
                "invalid parent node id {}",
                parent_id.0
            )));
        }
        let id = NodeId(self.nodes.len());
        self.nodes.push(Some(VarTreeNode {
            id,
            parent: Some(parent_id),
            children: Vec::new(),
            media,
            label: label.into(),
            readonly,
            selected,
            playing,
            expanded,
        }));

        if let Some(parent) = self.node_mut(parent_id) {
            match pos {
                None => parent.children.push(id),
                Some(idx) => {
                    let insert_at = idx.min(parent.children.len());
                    parent.children.insert(insert_at, id);
                }
            }
        }
        Ok(id)
    }

    /// Mirrors `VarTree::removeChild( Iterator it )`.
    pub fn remove_child(&mut self, parent_id: NodeId, child_id: NodeId) -> bool {
        let removed = if let Some(parent) = self.node_mut(parent_id) {
            if let Some(pos) = parent.children.iter().position(|&c| c == child_id) {
                parent.children.remove(pos);
                true
            } else {
                false
            }
        } else {
            false
        };

        if removed {
            self.remove_subtree(child_id);
        }
        removed
    }

    fn remove_subtree(&mut self, node_id: NodeId) {
        let children = self
            .node(node_id)
            .map(|n| n.children.clone())
            .unwrap_or_default();
        for child in children {
            self.remove_subtree(child);
        }
        if let Some(slot) = self.nodes.get_mut(node_id.0) {
            *slot = None;
        }
    }

    /// Mirrors `Playtree::delSelected()`.
    pub fn del_selected(&mut self) -> VlcResult<()> {
        let mut cursor = self.first_child(self.root_id());
        while let Some(node_id) = cursor {
            let (selected, readonly, media_id) = match self.node(node_id) {
                Some(n) => (n.selected, n.readonly, n.media_id()),
                None => break,
            };

            if selected && !readonly {
                if let Some(mid) = media_id {
                    let mut pl = self
                        .playlist
                        .lock()
                        .map_err(|_| VlcError::Generic("playlist mutex poisoned".into()))?;
                    let idx = pl.index_of_media(mid);
                    if idx != -1 {
                        pl.remove(idx as usize, 1)?;
                    }
                }
                cursor = self.get_next_sibling_or_uncle(node_id);
            } else {
                cursor = self.get_next_item(node_id);
            }
        }
        Ok(())
    }

    /// Mirrors `Playtree::action( VarTree *pElem )`.
    pub fn action(&mut self, elem_id: NodeId) -> VlcResult<()> {
        let media_id = match self.node(elem_id).and_then(|n| n.media_id()) {
            Some(id) => id,
            None => return Ok(()),
        };

        let mut pl = self
            .playlist
            .lock()
            .map_err(|_| VlcError::Generic("playlist mutex poisoned".into()))?;
        let idx = pl.index_of_media(media_id);
        if idx != -1 {
            pl.play_at(idx as usize)?;
        }
        Ok(())
    }

    /// Mirrors `Playtree::onChange()`.
    pub fn on_change(&mut self) {
        self.build_tree();
        self.notify(TreeUpdate::new(TreeUpdateType::ResetAll, None));
    }

    /// Mirrors `Playtree::onUpdateItem( int pos )`.
    pub fn on_update_item(&mut self, pos: isize) -> VlcResult<()> {
        let Some(node_id) = self.get_playlist_it(pos) else {
            return Ok(());
        };
        if pos < 0 {
            return Ok(());
        }

        let media = {
            let pl = self
                .playlist
                .lock()
                .map_err(|_| VlcError::Generic("playlist mutex poisoned".into()))?;
            pl.get(pos as usize).map(|item| item.media.clone())
        };
        let Some(media) = media else {
            return Err(VlcError::NotFound(format!(
                "playlist item at position {pos} not found"
            )));
        };

        let is_playing = pos == self.current_index;
        let new_name = Self::get_title(&media);
        let mut update_needed = false;

        if let Some(node) = self.node_mut(node_id) {
            if node.media_id() != Some(media.id) {
                node.media = Some(media);
            }
            if node.playing != is_playing {
                node.playing = is_playing;
                update_needed = true;
            }
            if node.label != new_name {
                node.label = new_name;
                update_needed = true;
            }
        }

        if update_needed {
            self.notify(TreeUpdate::new(TreeUpdateType::ItemUpdated, Some(node_id)));
        }
        Ok(())
    }

    /// Mirrors `Playtree::onUpdatePlaying( int pos )`.
    pub fn on_update_playing(&mut self, pos: isize) {
        if self.current_index != -1 && self.current_index != pos {
            // De-highlight previous item
            if let Some(prev_id) = self.get_playlist_it(self.current_index) {
                if let Some(node) = self.node_mut(prev_id) {
                    node.playing = false;
                }
                self.notify(TreeUpdate::new(TreeUpdateType::ItemUpdated, Some(prev_id)));
            }
        }
        self.current_index = pos;
        if self.current_index != -1 {
            // Highlight new item
            if let Some(cur_id) = self.get_playlist_it(self.current_index) {
                if let Some(node) = self.node_mut(cur_id) {
                    node.playing = true;
                }
                self.notify(TreeUpdate::new(TreeUpdateType::ItemUpdated, Some(cur_id)));
            }
        }
    }

    /// Mirrors `Playtree::onDelete( int pos )`.
    pub fn on_delete(&mut self, pos: isize) {
        if let Some(node_id) = self.get_playlist_it(pos) {
            if let Some(parent_id) = self.node(node_id).and_then(|n| n.parent) {
                self.notify(TreeUpdate::new(TreeUpdateType::DeletingItem, Some(node_id)));
                self.remove_child(parent_id, node_id);
                self.notify(TreeUpdate::new(TreeUpdateType::ItemDeleted, None));
            }
        }
    }

    /// Mirrors `Playtree::onAppend( int pos )`.
    pub fn on_append(&mut self, pos: isize) -> VlcResult<()> {
        if pos < 0 {
            return Err(VlcError::InvalidArg(format!(
                "negative append position {pos}"
            )));
        }
        let Some(playlist_node_id) = self.first_child(self.root_id()) else {
            return Err(VlcError::NoObj);
        };

        if let Some(pl_node) = self.node_mut(playlist_node_id) {
            pl_node.expanded = true;
        }

        let (media, is_playing) = {
            let pl = self
                .playlist
                .lock()
                .map_err(|_| VlcError::Generic("playlist mutex poisoned".into()))?;
            let item = pl.get(pos as usize).ok_or_else(|| {
                VlcError::NotFound(format!("playlist item at position {pos} not found"))
            })?;
            let playing = pos == pl.current_index();
            (item.media.clone(), playing)
        };

        let name = Self::get_title(&media);
        let new_id = self.add_node(
            playlist_node_id,
            Some(media),
            name,
            false,
            is_playing,
            false,
            false,
            Some(pos as usize),
        )?;

        self.notify(TreeUpdate::new(TreeUpdateType::ItemInserted, Some(new_id)));
        Ok(())
    }

    /// Mirrors `Playtree::buildNode( int pos, VarTree &rTree )`.
    pub fn build_node(&mut self, pos: usize, parent_id: NodeId) -> VlcResult<NodeId> {
        let (media, is_playing) = {
            let pl = self
                .playlist
                .lock()
                .map_err(|_| VlcError::Generic("playlist mutex poisoned".into()))?;
            let item = pl.get(pos).ok_or_else(|| {
                VlcError::NotFound(format!("playlist item at position {pos} not found"))
            })?;
            (item.media.clone(), (pos as isize) == pl.current_index())
        };
        let name = Self::get_title(&media);
        self.add_node(
            parent_id,
            Some(media),
            name,
            false,
            is_playing,
            false,
            false,
            None,
        )
    }

    fn build_node_from_locked(
        &mut self,
        pl: &VlcPlaylist,
        pos: usize,
        parent_id: NodeId,
    ) -> VlcResult<NodeId> {
        let item = pl.get(pos).ok_or_else(|| {
            VlcError::NotFound(format!("playlist item at position {pos} not found"))
        })?;
        let media = item.media.clone();
        let name = Self::get_title(&media);
        let is_playing = (pos as isize) == pl.current_index();
        self.add_node(
            parent_id,
            Some(media),
            name,
            false,
            is_playing,
            false,
            false,
            None,
        )
    }

    /// Mirrors `Playtree::buildTree()`.
    pub fn build_tree(&mut self) {
        self.clear();

        let playlist_node_id = self
            .add_node(
                self.root_id(),
                None,
                "Playlist",
                false,
                false,
                false,
                false,
                None,
            )
            .expect("root node always exists");

        let playlist = Arc::clone(&self.playlist);
        if let Ok(pl) = playlist.lock() {
            let count = pl.count();
            for pos in 0..count {
                if pos == 0 {
                    if let Some(node) = self.node_mut(playlist_node_id) {
                        node.expanded = true;
                    }
                }
                let _ = self.build_node_from_locked(&pl, pos, playlist_node_id);
            }
        }
    }

    /// Mirrors `Playtree::onUpdateSlider()`.
    pub fn on_update_slider(&mut self) {
        self.notify(TreeUpdate::new(TreeUpdateType::SliderChanged, None));
    }

    /// Mirrors `Playtree::insertItems( VarTree& elem, const std::list<std::string>& files, bool start )`.
    pub fn insert_items(
        &mut self,
        elem_id: Option<NodeId>,
        files: &[String],
        start: bool,
    ) -> VlcResult<()> {
        let mut first = start;
        let mut p_elem = elem_id.unwrap_or_else(|| self.root_id());
        let playlist_it = self.get_playlist_it(-1);

        if p_elem == self.root_id() {
            if let Some(pl_it) = playlist_it {
                p_elem = pl_it;
            }
        }

        let (p_node, mut i_pos): (Option<NodeId>, usize) = if Some(p_elem) == playlist_it {
            if let Some(node) = self.node_mut(p_elem) {
                node.expanded = true;
            }
            (Some(p_elem), 0)
        } else if self
            .node(p_elem)
            .is_some_and(|node| !node.children.is_empty() && node.expanded)
        {
            (Some(p_elem), 0)
        } else {
            let parent = self
                .node(p_elem)
                .and_then(|n| n.parent)
                .unwrap_or(p_elem);
            let idx = self.get_index_in_parent(p_elem);
            let pos = if idx >= 0 { (idx + 1) as usize } else { 0 };
            (Some(parent), pos)
        };

        if p_node.is_none() {
            return Err(VlcError::NoObj);
        }

        let mut pl = self
            .playlist
            .lock()
            .map_err(|_| VlcError::Generic("playlist mutex poisoned".into()))?;

        for file in files {
            let uri = if file.contains("://") {
                file.clone()
            } else {
                match path_to_uri(file) {
                    Some(u) => u,
                    None => continue,
                }
            };

            let item = pl.create_media(uri, None);
            pl.insert(i_pos, vec![item])?;
            if first {
                first = false;
                pl.play_at(i_pos)?;
            }
            i_pos += 1;
        }
        Ok(())
    }

    /// Mirrors `Playtree::getTitle( input_item_t *pItem )`.
    pub fn get_title(item: &InputItem) -> String {
        item.title_fb_name()
    }

    /// Mirrors `Playtree::getPlaylistIt( int pos )`.
    /// Returns the `"Playlist"` node for `pos == -1`, or the `pos`-th item for `pos >= 0`.
    pub fn get_playlist_it(&self, pos: isize) -> Option<NodeId> {
        let mut it = self.first_child(self.root_id())?;
        if pos == -1 {
            return Some(it);
        }
        if pos < -1 {
            return None;
        }

        // First playlist item (pos = 0)
        it = self.get_next_item(it)?;
        for _ in 0..pos {
            it = self.get_next_item(it)?;
        }
        Some(it)
    }

    /// Mirrors `VarTree::getIndex()` (index within parent's children list).
    pub fn get_index_in_parent(&self, node_id: NodeId) -> isize {
        let Some(parent_id) = self.node(node_id).and_then(|n| n.parent) else {
            return -1;
        };
        let Some(parent) = self.node(parent_id) else {
            return -1;
        };
        parent
            .children
            .iter()
            .position(|&c| c == node_id)
            .map(|i| i as isize)
            .unwrap_or(-1)
    }

    /// Mirrors `VarTree::getNextItem`.
    pub fn get_next_item(&self, node_id: NodeId) -> Option<NodeId> {
        let node = self.node(node_id)?;
        if let Some(&first) = node.children.first() {
            return Some(first);
        }
        self.get_next_sibling_or_uncle(node_id)
    }

    /// Mirrors `VarTree::getNextSiblingOrUncle`.
    pub fn get_next_sibling_or_uncle(&self, node_id: NodeId) -> Option<NodeId> {
        let parent_id = self.node(node_id)?.parent?;
        let parent = self.node(parent_id)?;
        let pos = parent.children.iter().position(|&c| c == node_id)?;
        if let Some(&next_sibling) = parent.children.get(pos + 1) {
            return Some(next_sibling);
        }
        self.next_uncle(node_id)
    }

    /// Mirrors `VarTree::next_uncle`.
    pub fn next_uncle(&self, node_id: NodeId) -> Option<NodeId> {
        let mut parent_id = self.node(node_id)?.parent?;
        while let Some(grandparent_id) = self.node(parent_id).and_then(|p| p.parent) {
            let grandparent = self.node(grandparent_id)?;
            if let Some(pos) = grandparent.children.iter().position(|&c| c == parent_id) {
                if let Some(&uncle) = grandparent.children.get(pos + 1) {
                    return Some(uncle);
                }
            }
            parent_id = grandparent_id;
        }
        None
    }

    /// Mirrors `VarTree::getNextVisibleItem`.
    pub fn get_next_visible_item(&self, node_id: NodeId) -> Option<NodeId> {
        let node = self.node(node_id)?;
        if node.expanded {
            if let Some(&first) = node.children.first() {
                return Some(first);
            }
        }
        self.get_next_sibling_or_uncle(node_id)
    }

    /// Mirrors `VarTree::visibleItems()`.
    pub fn visible_items(&self) -> usize {
        self.visible_items_under(self.root_id())
    }

    fn visible_items_under(&self, node_id: NodeId) -> usize {
        let Some(node) = self.node(node_id) else {
            return 0;
        };
        let mut count = node.children.len();
        for &child_id in &node.children {
            if let Some(child) = self.node(child_id) {
                if child.expanded {
                    count += self.visible_items_under(child_id);
                }
            }
        }
        count
    }

    /// Mirrors `VarTree::ensureExpanded`.
    pub fn ensure_expanded(&mut self, node_id: NodeId) {
        let mut cur = self.node(node_id).and_then(|n| n.parent);
        while let Some(pid) = cur {
            let grandparent = self.node(pid).and_then(|n| n.parent);
            if grandparent.is_some() {
                if let Some(pnode) = self.node_mut(pid) {
                    pnode.expanded = true;
                }
            }
            cur = grandparent;
        }
    }

    /// Mirrors `VarTree::depth()`.
    pub fn depth(&self, node_id: NodeId) -> usize {
        let mut d = 0;
        let mut cur = self.node(node_id).and_then(|n| n.parent);
        while let Some(pid) = cur {
            d += 1;
            cur = self.node(pid).and_then(|n| n.parent);
        }
        d
    }

    /// Mirrors `VarTree::setSliderFromItem`.
    pub fn set_slider_from_item(&mut self, target: NodeId) {
        let index_max = if self.flat {
            self.count_leafs_under(self.root_id()).saturating_sub(1)
        } else {
            self.visible_items().saturating_sub(1)
        };
        if index_max == 0 {
            self.dont_move = true;
            self.position = 1.0;
            self.dont_move = false;
            return;
        }
        if let Some(index) = self.get_visible_index(target) {
            let pct = 1.0 - (index as f64) / (index_max as f64);
            self.dont_move = true;
            self.position = pct.clamp(0.0, 1.0);
            self.dont_move = false;
        }
    }

    /// Returns the 0-based visible index of `target`, mirroring `VarTree::getIndex(const Iterator&)`.
    pub fn get_visible_index(&self, target: NodeId) -> Option<usize> {
        let mut idx = 0;
        let mut cur = if self.flat {
            self.first_leaf()
        } else {
            self.first_child(self.root_id())
        };
        while let Some(id) = cur {
            if id == target {
                return Some(idx);
            }
            idx += 1;
            cur = if self.flat {
                self.get_next_leaf(id)
            } else {
                self.get_next_visible_item(id)
            };
        }
        None
    }

    fn count_leafs_under(&self, node_id: NodeId) -> usize {
        let Some(node) = self.node(node_id) else {
            return 0;
        };
        if node.children.is_empty() {
            return if node_id == self.root_id() { 0 } else { 1 };
        }
        node.children
            .iter()
            .map(|&c| self.count_leafs_under(c))
            .sum()
    }

    fn first_leaf(&self) -> Option<NodeId> {
        let b = self.first_child(self.root_id())?;
        if self.node(b).is_some_and(|n| !n.children.is_empty()) {
            self.get_next_leaf(b)
        } else {
            Some(b)
        }
    }

    fn get_next_leaf(&self, mut node_id: NodeId) -> Option<NodeId> {
        loop {
            node_id = self.get_next_item(node_id)?;
            if self.node(node_id).is_some_and(|n| n.children.is_empty()) {
                return Some(node_id);
            }
        }
    }

    fn first_child(&self, parent_id: NodeId) -> Option<NodeId> {
        self.node(parent_id)?.children.first().copied()
    }

    fn notify(&mut self, update: TreeUpdate) {
        self.updates.push(update);
        for observer in &mut self.observers {
            observer.on_tree_update(&update);
        }
    }
}

/// Converts a local filesystem path into a `file://` URI, mirroring
/// `vlc_path2uri( path, NULL )`.
pub fn path_to_uri(path: &str) -> Option<String> {
    if path.is_empty() {
        return None;
    }
    if path.contains("://") {
        return Some(path.to_string());
    }

    // UNC path: \\server\share\path
    if let Some(rest) = path.strip_prefix("\\\\") {
        let normalized = rest.replace('\\', "/");
        return Some(format!("file://{}", percent_encode_path(&normalized, false)));
    }

    // Windows drive-letter path: C:\... or C:/...
    let bytes = path.as_bytes();
    if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
    {
        let normalized = path.replace('\\', "/");
        return Some(format!("file:///{}", percent_encode_path(&normalized, true)));
    }

    // Absolute POSIX path
    if path.starts_with('/') {
        return Some(format!("file://{}", percent_encode_path(path, false)));
    }

    // Relative path: normalize separators under root
    let normalized = path.replace('\\', "/");
    Some(format!("file:///{}", percent_encode_path(&normalized, false)))
}

fn percent_encode_path(path: &str, preserve_drive_colon: bool) -> String {
    let mut out = String::with_capacity(path.len());
    for (idx, &b) in path.as_bytes().iter().enumerate() {
        let is_unreserved = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b'/');
        let is_drive_colon = preserve_drive_colon && idx == 1 && b == b':';
        if is_unreserved || is_drive_colon {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(hex_upper(b >> 4));
            out.push(hex_upper(b & 0x0f));
        }
    }
    out
}

fn hex_upper(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        10..=15 => (b'A' + (nibble - 10)) as char,
        _ => '0',
    }
}

fn percent_decode_lossy(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (from_hex(bytes[i + 1]), from_hex(bytes[i + 2])) {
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

fn from_hex(b: u8) -> Option<u8> {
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

    fn make_playlist_with(items: &[(&str, Option<&str>)], current: isize) -> Arc<Mutex<VlcPlaylist>> {
        let mut pl = VlcPlaylist::new();
        let media: Vec<InputItem> = items
            .iter()
            .map(|(uri, name)| pl.create_media(*uri, name.map(str::to_string)))
            .collect();
        pl.insert(0, media).expect("insert succeeds");
        pl.set_current_index(current);
        Arc::new(Mutex::new(pl))
    }

    #[test]
    fn build_tree_and_playlist_iterator_mapping() {
        let pl = make_playlist_with(
            &[
                ("file:///music/track%201.mp3", Some("Track One")),
                ("file:///music/track%202.mp3", None),
            ],
            1,
        );
        let tree = Playtree::new(pl);

        let root_pl = tree.get_playlist_it(-1).expect("Playlist root exists");
        let pl_node = tree.node(root_pl).unwrap();
        assert_eq!(pl_node.label, "Playlist");
        assert!(pl_node.expanded);
        assert_eq!(pl_node.children.len(), 2);

        let first = tree.get_playlist_it(0).unwrap();
        let second = tree.get_playlist_it(1).unwrap();
        assert_eq!(tree.node(first).unwrap().label, "Track One");
        assert!(!tree.node(first).unwrap().playing);
        assert_eq!(tree.node(second).unwrap().label, "track 2.mp3");
        assert!(tree.node(second).unwrap().playing);
        assert!(tree.get_playlist_it(2).is_none());
    }

    #[test]
    fn update_playing_and_item_notifications() {
        let pl = make_playlist_with(
            &[
                ("file:///a.ogg", Some("Alpha")),
                ("file:///b.ogg", Some("Beta")),
            ],
            0,
        );
        let mut tree = Playtree::new(Arc::clone(&pl));
        tree.on_update_playing(0);
        tree.drain_updates();

        tree.on_update_playing(1);
        let updates = tree.drain_updates();
        assert_eq!(updates.len(), 2);
        assert_eq!(updates[0].update_type, TreeUpdateType::ItemUpdated);
        assert_eq!(updates[1].update_type, TreeUpdateType::ItemUpdated);
        assert!(!tree.node(tree.get_playlist_it(0).unwrap()).unwrap().playing);
        assert!(tree.node(tree.get_playlist_it(1).unwrap()).unwrap().playing);
        assert_eq!(tree.current_index(), 1);

        {
            let mut guard = pl.lock().unwrap();
            // Replace item at index 1 with updated title
            guard.remove(1, 1).unwrap();
            let mut renamed = guard.create_media("file:///b.ogg", Some("Beta Remastered".into()));
            renamed.title = Some("Beta Remastered".into());
            guard.insert(1, vec![renamed]).unwrap();
        }
        tree.on_update_item(1).unwrap();
        assert_eq!(
            tree.node(tree.get_playlist_it(1).unwrap()).unwrap().label,
            "Beta Remastered"
        );
        assert_eq!(tree.updates().last().unwrap().update_type, TreeUpdateType::ItemUpdated);
    }

    #[test]
    fn append_delete_and_del_selected() {
        let pl = make_playlist_with(&[("file:///one.mp3", Some("One"))], -1);
        let mut tree = Playtree::new(Arc::clone(&pl));

        // Append a second item via playlist + on_append
        {
            let mut guard = pl.lock().unwrap();
            let m = guard.create_media("file:///two.mp3", Some("Two".into()));
            guard.insert(1, vec![m]).unwrap();
        }
        tree.on_append(1).unwrap();
        let node_two = tree.get_playlist_it(1).unwrap();
        assert_eq!(tree.node(node_two).unwrap().label, "Two");
        assert_eq!(tree.updates().last().unwrap().update_type, TreeUpdateType::ItemInserted);

        // Select node 0 and invoke del_selected -> removes from playlist
        let node_one = tree.get_playlist_it(0).unwrap();
        tree.node_mut(node_one).unwrap().selected = true;
        tree.del_selected().unwrap();
        assert_eq!(pl.lock().unwrap().count(), 1);
        assert_eq!(pl.lock().unwrap().get(0).unwrap().media.title_fb_name(), "Two");

        // Trigger on_delete for removed item 0
        tree.drain_updates();
        tree.on_delete(0);
        let del_updates = tree.drain_updates();
        assert_eq!(del_updates.len(), 2);
        assert_eq!(del_updates[0].update_type, TreeUpdateType::DeletingItem);
        assert_eq!(del_updates[1].update_type, TreeUpdateType::ItemDeleted);
        assert_eq!(tree.get_playlist_it(0).unwrap(), node_two);
    }

    #[test]
    fn insert_items_and_action_playback() {
        let pl = make_playlist_with(&[("file:///init.mp3", Some("Init"))], -1);
        let mut tree = Playtree::new(Arc::clone(&pl));
        let first_item = tree.get_playlist_it(0).unwrap();

        let files = vec![
            "https://example.org/stream.m3u8".to_string(),
            "/media/my song.flac".to_string(),
            r"C:\Audio\Track #1.wav".to_string(),
        ];
        tree.insert_items(Some(first_item), &files, true).unwrap();

        let guard = pl.lock().unwrap();
        assert_eq!(guard.count(), 4);
        assert_eq!(guard.get(1).unwrap().media.uri, "https://example.org/stream.m3u8");
        assert_eq!(guard.get(2).unwrap().media.uri, "file:///media/my%20song.flac");
        assert_eq!(guard.get(3).unwrap().media.uri, "file:///C:/Audio/Track%20%231.wav");
        assert_eq!(guard.last_played_index(), Some(1));
        drop(guard);

        tree.action(first_item).unwrap();
        assert_eq!(pl.lock().unwrap().last_played_index(), Some(0));
    }
}
