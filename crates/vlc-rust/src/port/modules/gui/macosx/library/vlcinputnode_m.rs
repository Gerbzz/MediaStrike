//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCInputNode.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCInputNode.m` (and `VLCInputNode.h`)
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, Claudio Cambra
//! - License: GPL-2.0-or-later (GNU General Public License, version 2 or later)

use std::fmt;

use crate::prelude::*;

/// Minimal pure-Rust representation of `struct input_item_t` fields consumed by `VLCInputNode`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    /// Human-readable item name (`psz_name`).
    pub name: Option<String>,
    /// Media resource locator (`psz_uri`).
    pub uri: Option<String>,
    /// Duration in VLC ticks (`i_duration`).
    pub duration: VlcTick,
    /// Item metadata (`p_meta`).
    pub meta: VlcMeta,
}

impl Default for InputItem {
    fn default() -> Self {
        Self {
            name: None,
            uri: None,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

impl InputItem {
    /// Creates an `InputItem` with the given optional name and URI.
    pub fn new(name: Option<impl Into<String>>, uri: Option<impl Into<String>>) -> Self {
        Self {
            name: name.map(Into::into),
            uri: uri.map(Into::into),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Pure-Rust counterpart of macOS `VLCInputItem` wrapping an `InputItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcInputItem {
    vlc_input_item: InputItem,
}

impl VlcInputItem {
    /// Port of `-[VLCInputItem initWithInputItem:]`.
    pub fn init_with_input_item(input_item: InputItem) -> Self {
        Self {
            vlc_input_item: input_item,
        }
    }

    /// Returns a reference to the underlying `InputItem`.
    pub fn vlc_input_item(&self) -> &InputItem {
        &self.vlc_input_item
    }

    /// Returns the item's display name (`psz_name`), defaulting to an empty string if unset
    /// (matching VLC's `toNSStr` behavior).
    pub fn name(&self) -> &str {
        self.vlc_input_item.name.as_deref().unwrap_or("")
    }

    /// Returns the item's MRL/URI if present.
    pub fn mrl(&self) -> Option<&str> {
        self.vlc_input_item.uri.as_deref()
    }

    /// Returns the item's duration in `VlcTick` units.
    pub fn duration(&self) -> VlcTick {
        self.vlc_input_item.duration
    }
}

/// Pure-Rust representation of `struct input_item_node_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputItemNode {
    /// Associated input item (`p_item`).
    pub item: Option<InputItem>,
    /// Child nodes (`pp_children`, `i_children`).
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    /// Creates a new `InputItemNode` with an optional `InputItem` and no children.
    pub fn new(item: Option<InputItem>) -> Self {
        Self {
            item,
            children: Vec::new(),
        }
    }

    /// Appends a child `InputItemNode` to this node.
    pub fn append_node(&mut self, child: InputItemNode) {
        self.children.push(child);
    }
}

/// Pure-Rust port of `VLCInputNode` (`modules/gui/macosx/library/VLCInputNode.m`).
///
/// Wraps an optional `InputItemNode`, lazily instantiates and caches `VlcInputNode`
/// children, and constructs a `VlcInputItem` when `p_item` is present.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcInputNode {
    vlc_input_item_node: Option<InputItemNode>,
    input_item: Option<VlcInputItem>,
    cached_children: Option<Vec<VlcInputNode>>,
}

impl VlcInputNode {
    /// Port of `-[VLCInputNode initWithInputNode:]`.
    ///
    /// When `input_node` is `Some` and contains `item: Some(...)`, initializes `input_item`
    /// with `VlcInputItem::init_with_input_item`.
    pub fn init_with_input_node(input_node: Option<InputItemNode>) -> Self {
        let input_item = input_node
            .as_ref()
            .and_then(|node| node.item.clone())
            .map(VlcInputItem::init_with_input_item);

        Self {
            vlc_input_item_node: input_node,
            input_item,
            cached_children: None,
        }
    }

    /// Convenience constructor forwarding to [`Self::init_with_input_node`].
    pub fn new(input_node: Option<InputItemNode>) -> Self {
        Self::init_with_input_node(input_node)
    }

    /// Returns the underlying `InputItemNode` (`vlcInputItemNode`), if present.
    pub fn vlc_input_item_node(&self) -> Option<&InputItemNode> {
        self.vlc_input_item_node.as_ref()
    }

    /// Returns a mutable reference to the underlying `InputItemNode`, if present.
    pub fn vlc_input_item_node_mut(&mut self) -> Option<&mut InputItemNode> {
        self.vlc_input_item_node.as_mut()
    }

    /// Returns the wrapped `VlcInputItem` (`inputItem`), if `p_item` was non-null.
    pub fn input_item(&self) -> Option<&VlcInputItem> {
        self.input_item.as_ref()
    }

    /// Port of `-[VLCInputNode clearChildrenCache]`.
    pub fn clear_children_cache(&mut self) {
        self.cached_children = None;
    }

    /// Returns whether child nodes are currently cached.
    pub fn has_cached_children(&self) -> bool {
        self.cached_children.is_some()
    }

    /// Port of `-[VLCInputNode numberOfChildren]`.
    ///
    /// Returns the cached child count if `_cachedChildren` has been populated;
    /// otherwise returns `i_children` from `_vlcInputItemNode`, or `0` if `None`.
    pub fn number_of_children(&self) -> usize {
        if let Some(ref cached) = self.cached_children {
            return cached.len();
        }
        self.vlc_input_item_node
            .as_ref()
            .map_or(0, |node| node.children.len())
    }

    /// Port of `-[VLCInputNode children]`.
    ///
    /// Returns `None` if `_vlcInputItemNode` is `None`. Otherwise lazily wraps each
    /// child `InputItemNode` in a `VlcInputNode`, caches the resulting vector, and
    /// returns a slice to the cached children.
    pub fn children(&mut self) -> Option<&[VlcInputNode]> {
        if self.cached_children.is_none() {
            let node = self.vlc_input_item_node.as_ref()?;
            let mut built = Vec::with_capacity(node.children.len());
            for child in &node.children {
                built.push(VlcInputNode::init_with_input_node(Some(child.clone())));
            }
            self.cached_children = Some(built);
        }
        self.cached_children.as_deref()
    }

    /// Port of `-[VLCInputNode description]`.
    ///
    /// Formats class name, node pointer, input item name (or `"p_item == nil"`),
    /// and `number_of_children`.
    pub fn description(&self) -> String {
        let input_item_name = match self
            .vlc_input_item_node
            .as_ref()
            .and_then(|node| node.item.as_ref())
        {
            Some(item) => item.name.as_deref().unwrap_or(""),
            None => "p_item == nil",
        };

        let node_ptr = match self.vlc_input_item_node.as_ref() {
            Some(node) => format!("{node:p}"),
            None => "0x0".to_string(),
        };

        format!(
            "VLCInputNode: node: {node_ptr} input name: {input_item_name}, number of children: {}",
            self.number_of_children()
        )
    }
}

impl fmt::Display for VlcInputNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.description())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_with_null_node_returns_empty_state() {
        let mut node = VlcInputNode::init_with_input_node(None);
        assert!(node.vlc_input_item_node().is_none());
        assert!(node.input_item().is_none());
        assert_eq!(node.number_of_children(), 0);
        assert!(node.children().is_none());
        let desc = node.description();
        assert!(desc.contains("0x0"));
        assert!(desc.contains("p_item == nil"));
        assert!(desc.contains("number of children: 0"));
    }

    #[test]
    fn init_with_item_and_lazy_children_caching() {
        let mut root = InputItemNode::new(Some(InputItem::new(
            Some("Root Playlist"),
            Some("vlc://nop"),
        )));
        root.append_node(InputItemNode::new(Some(InputItem::new(
            Some("Track 1"),
            Some("file:///track1.mp3"),
        ))));
        root.append_node(InputItemNode::new(None));

        let mut vlc_node = VlcInputNode::init_with_input_node(Some(root));
        assert_eq!(
            vlc_node.input_item().map(VlcInputItem::name),
            Some("Root Playlist")
        );
        assert!(!vlc_node.has_cached_children());
        assert_eq!(vlc_node.number_of_children(), 2);

        let children = vlc_node.children().expect("children should be Some");
        assert_eq!(children.len(), 2);
        assert_eq!(
            children[0].input_item().map(VlcInputItem::name),
            Some("Track 1")
        );
        assert!(children[1].input_item().is_none());
        assert!(vlc_node.has_cached_children());
        assert_eq!(vlc_node.number_of_children(), 2);

        vlc_node.clear_children_cache();
        assert!(!vlc_node.has_cached_children());
        assert_eq!(vlc_node.number_of_children(), 2);
    }

    #[test]
    fn cache_reflects_stale_until_cleared_and_description_formats_name() {
        let mut root = InputItemNode::new(Some(InputItem::new(
            Some("Album"),
            Option::<String>::None,
        )));
        root.append_node(InputItemNode::new(Some(InputItem::new(
            Some("Song A"),
            Option::<String>::None,
        ))));

        let mut vlc_node = VlcInputNode::init_with_input_node(Some(root));
        assert_eq!(vlc_node.children().map(<[VlcInputNode]>::len), Some(1));

        // Mutate underlying node directly while cache is still warm.
        if let Some(inner) = vlc_node.vlc_input_item_node_mut() {
            inner.append_node(InputItemNode::new(Some(InputItem::new(
                Some("Song B"),
                Option::<String>::None,
            ))));
        }

        // Cached count remains 1 until clear_children_cache is called.
        assert_eq!(vlc_node.number_of_children(), 1);
        vlc_node.clear_children_cache();
        assert_eq!(vlc_node.number_of_children(), 2);
        assert_eq!(vlc_node.children().map(<[VlcInputNode]>::len), Some(2));

        let desc = vlc_node.to_string();
        assert!(desc.starts_with("VLCInputNode: node: 0x"));
        assert!(desc.contains("input name: Album, number of children: 2"));
    }
}
