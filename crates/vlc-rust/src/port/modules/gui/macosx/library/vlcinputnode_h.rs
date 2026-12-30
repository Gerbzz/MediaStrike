//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCInputNode.h`
//! (and corresponding `VLCInputNode.m` semantics).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCInputNode.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, Claudio Cambra
//! - License: GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later
//!   version (`GPL-2.0-or-later`).

use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Input item classification mirroring `enum input_item_type_e` from `vlc_input_item.h`.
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

impl InputItemType {
    /// Human-readable description of the item type.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::File => "file",
            Self::Directory => "directory",
            Self::Disc => "disc",
            Self::Card => "card",
            Self::Stream => "stream",
            Self::Playlist => "playlist",
            Self::Node => "node",
        }
    }
}

impl fmt::Display for InputItemType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Pure-Rust representation of `VLCInputItem` / `struct input_item_t` referenced
/// by `VLCInputNode.h` via `@class VLCInputItem`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcInputItem {
    pub name: String,
    pub uri: String,
    pub duration: VlcTick,
    pub input_type: InputItemType,
    pub is_net: bool,
    pub meta: VlcMeta,
    pub options: Vec<String>,
}

impl Default for VlcInputItem {
    fn default() -> Self {
        Self {
            name: String::new(),
            uri: String::from("vlc://nop"),
            duration: VLC_TICK_INVALID,
            input_type: InputItemType::Unknown,
            is_net: false,
            meta: VlcMeta::new(),
            options: Vec::new(),
        }
    }
}

impl VlcInputItem {
    /// Creates a new input item with the given display name and MRL/URI.
    pub fn new(name: impl Into<String>, uri: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            uri: uri.into(),
            ..Self::default()
        }
    }

    /// Sets the item duration in `VlcTick` units and returns `self`.
    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }

    /// Sets the item type and updates `is_net` if it is a stream.
    pub fn with_type(mut self, input_type: InputItemType) -> Self {
        self.input_type = input_type;
        if input_type == InputItemType::Stream {
            self.is_net = true;
        }
        self
    }

    /// Returns `true` when this item represents a network stream.
    pub fn is_stream(&self) -> bool {
        self.input_type == InputItemType::Stream || self.is_net
    }
}

/// Pure-Rust tree node mirroring `struct input_item_node_t` from `vlc_input_item.h`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InputItemNode {
    pub item: Option<Arc<VlcInputItem>>,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    /// Creates a new node holding an optional `VlcInputItem` (mirrors `input_item_node_Create`).
    pub fn new(item: Option<VlcInputItem>) -> Self {
        Self {
            item: item.map(Arc::new),
            children: Vec::new(),
        }
    }

    /// Creates a new node from a shared `Arc<VlcInputItem>`.
    pub fn with_shared_item(item: Option<Arc<VlcInputItem>>) -> Self {
        Self {
            item,
            children: Vec::new(),
        }
    }

    /// Appends a child item as a new `InputItemNode` and returns a mutable reference to it
    /// (mirrors `input_item_node_AppendItem`).
    pub fn append_item(&mut self, item: VlcInputItem) -> &mut InputItemNode {
        self.children.push(InputItemNode::new(Some(item)));
        let last = self.children.len() - 1;
        &mut self.children[last]
    }

    /// Appends an existing child `InputItemNode` (mirrors `input_item_node_AppendNode`).
    pub fn append_node(&mut self, node: InputItemNode) {
        self.children.push(node);
    }

    /// Direct child count (`i_children`).
    pub fn child_count(&self) -> usize {
        self.children.len()
    }

    /// Recursively counts all descendants under this node.
    pub fn total_descendants(&self) -> usize {
        self.children
            .iter()
            .map(|child| 1 + child.total_descendants())
            .sum()
    }
}

/// Safe pure-Rust port of `@interface VLCInputNode` from `VLCInputNode.h`.
///
/// Wraps an optional `InputItemNode`, exposes its `VlcInputItem`, and caches
/// wrapped child `VlcInputNode` instances on demand until `clear_children_cache`
/// is called.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcInputNode {
    vlc_input_item_node: Option<Arc<InputItemNode>>,
    input_item: Option<Arc<VlcInputItem>>,
    cached_children: Option<Vec<VlcInputNode>>,
}

impl VlcInputNode {
    /// Initializes a `VlcInputNode` from an optional `InputItemNode`
    /// (mirrors `- (instancetype)initWithInputNode:(struct input_item_node_t *)p_inputNode`).
    pub fn init_with_input_node(input_node: Option<InputItemNode>) -> Self {
        Self::init_with_shared_node(input_node.map(Arc::new))
    }

    /// Initializes a `VlcInputNode` from an optional shared `Arc<InputItemNode>`.
    pub fn init_with_shared_node(input_node: Option<Arc<InputItemNode>>) -> Self {
        let input_item = input_node
            .as_ref()
            .and_then(|node| node.item.as_ref().map(Arc::clone));
        Self {
            vlc_input_item_node: input_node,
            input_item,
            cached_children: None,
        }
    }

    /// Returns a reference to the underlying `InputItemNode`, if present
    /// (mirrors `@property (readonly) struct input_item_node_t *vlcInputItemNode`).
    pub fn vlc_input_item_node(&self) -> Option<&InputItemNode> {
        self.vlc_input_item_node.as_deref()
    }

    /// Returns a reference to the wrapped `VlcInputItem`, if present
    /// (mirrors `@property (readonly, nullable) VLCInputItem *inputItem`).
    pub fn input_item(&self) -> Option<&VlcInputItem> {
        self.input_item.as_deref()
    }

    /// Returns the number of direct child nodes, using the cached children slice
    /// if already materialized (mirrors `@property (readonly) int numberOfChildren`).
    pub fn number_of_children(&self) -> usize {
        if let Some(cached) = &self.cached_children {
            return cached.len();
        }
        self.vlc_input_item_node
            .as_ref()
            .map_or(0, |node| node.children.len())
    }

    /// Lazily materializes, caches, and returns the child `VlcInputNode` list,
    /// or `None` if this node wraps a null/empty underlying node
    /// (mirrors `@property (readonly, nullable) NSArray<VLCInputNode *> *children`).
    pub fn children(&mut self) -> Option<&[VlcInputNode]> {
        if self.cached_children.is_none() {
            let node = self.vlc_input_item_node.as_ref()?;
            let built: Vec<VlcInputNode> = node
                .children
                .iter()
                .cloned()
                .map(|child| VlcInputNode::init_with_input_node(Some(child)))
                .collect();
            self.cached_children = Some(built);
        }
        self.cached_children.as_deref()
    }

    /// Clears the lazily materialized child node cache
    /// (mirrors `- (void)clearChildrenCache`).
    pub fn clear_children_cache(&mut self) {
        self.cached_children = None;
    }

    /// Returns `true` if `children` have currently been cached.
    pub fn has_cached_children(&self) -> bool {
        self.cached_children.is_some()
    }
}

impl fmt::Display for VlcInputNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let item_name = self
            .input_item
            .as_ref()
            .map(|item| item.name.as_str())
            .unwrap_or("p_item == nil");
        write!(
            f,
            "VlcInputNode: has_node: {} input name: {}, number of children: {}",
            self.vlc_input_item_node.is_some(),
            item_name,
            self.number_of_children()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_with_null_node_yields_empty_properties() {
        let mut node = VlcInputNode::init_with_input_node(None);
        assert!(node.vlc_input_item_node().is_none());
        assert!(node.input_item().is_none());
        assert_eq!(node.number_of_children(), 0);
        assert!(node.children().is_none());
        assert!(!node.has_cached_children());
    }

    #[test]
    fn children_caching_and_clear_children_cache() {
        let mut root = InputItemNode::new(Some(
            VlcInputItem::new("Playlist", "file:///music/playlist.m3u")
                .with_type(InputItemType::Playlist),
        ));
        root.append_item(
            VlcInputItem::new("Track 1", "file:///music/track1.flac")
                .with_type(InputItemType::File)
                .with_duration(vlc_tick_from_ms(185_000)),
        );
        root.append_item(
            VlcInputItem::new("Live Radio", "https://example.org/stream")
                .with_type(InputItemType::Stream),
        );

        let mut vlc_node = VlcInputNode::init_with_input_node(Some(root));
        assert_eq!(vlc_node.number_of_children(), 2);
        assert!(!vlc_node.has_cached_children());

        let children = vlc_node.children().expect("children should be Some");
        assert_eq!(children.len(), 2);
        assert_eq!(
            children[0].input_item().map(|i| i.name.as_str()),
            Some("Track 1")
        );
        assert_eq!(
            children[0].input_item().map(|i| i.duration),
            Some(185_000 * 1_000)
        );
        assert!(children[1].input_item().is_some_and(VlcInputItem::is_stream));
        assert!(vlc_node.has_cached_children());

        vlc_node.clear_children_cache();
        assert!(!vlc_node.has_cached_children());
        assert_eq!(vlc_node.number_of_children(), 2);
        assert_eq!(vlc_node.children().map(<[VlcInputNode]>::len), Some(2));
    }

    #[test]
    fn description_formatting_and_missing_item() {
        let empty_item_node = InputItemNode::new(None);
        let node = VlcInputNode::init_with_input_node(Some(empty_item_node));
        assert!(node.input_item().is_none());
        assert_eq!(
            node.to_string(),
            "VlcInputNode: has_node: true input name: p_item == nil, number of children: 0"
        );

        let named_node = VlcInputNode::init_with_input_node(Some(InputItemNode::new(Some(
            VlcInputItem::new("Root Folder", "file:///media").with_type(InputItemType::Directory),
        ))));
        assert_eq!(
            named_node.to_string(),
            "VlcInputNode: has_node: true input name: Root Folder, number of children: 0"
        );
    }

    #[test]
    fn nested_tree_descendant_count_and_meta() {
        let mut item = VlcInputItem::new("Album", "file:///album");
        item.meta.set("artist", "VideoLAN");

        let mut root = InputItemNode::new(Some(item));
        let disc1 = root.append_item(VlcInputItem::new("Disc 1", "vlc://nop"));
        disc1.append_item(VlcInputItem::new("Intro", "file:///album/01.opus"));
        disc1.append_item(VlcInputItem::new("Outro", "file:///album/02.opus"));

        assert_eq!(root.child_count(), 1);
        assert_eq!(root.total_descendants(), 3);

        let wrapped = VlcInputNode::init_with_input_node(Some(root));
        assert_eq!(
            wrapped
                .input_item()
                .and_then(|i| i.meta.get("artist")),
            Some("VideoLAN")
        );
    }
}
