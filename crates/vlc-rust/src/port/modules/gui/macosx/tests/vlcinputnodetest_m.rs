//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/tests/VLCInputNodeTest.m`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/tests/VLCInputNodeTest.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing)
//!
//! Models the `input_item_t` / `input_item_node_t` tree primitives, the `VLCInputItem`
//! and `VLCInputNode` macOS library wrappers (including lazy children caching, cache
//! invalidation, and malformed/null node handling), and the full unit test suite.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use crate::prelude::*;

/// Network locality classification matching VLC's `enum input_item_net_type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ItemNetType {
    #[default]
    Unknown,
    Local,
    Net,
}

/// Pure-Rust representation of VLC's `input_item_t` for input-node testing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub mrl: String,
    pub name: String,
    pub duration: VlcTick,
    pub net_type: ItemNetType,
    pub is_directory: bool,
}

impl InputItem {
    /// Mirrors `input_item_NewDirectory(psz_uri, psz_name, i_net)`.
    pub fn new_directory(
        mrl: impl Into<String>,
        name: impl Into<String>,
        net_type: ItemNetType,
    ) -> Rc<RefCell<Self>> {
        Rc::new(RefCell::new(Self {
            mrl: mrl.into(),
            name: name.into(),
            duration: VLC_TICK_INVALID,
            net_type,
            is_directory: true,
        }))
    }

    /// Mirrors `input_item_NewFile(psz_uri, psz_name, i_duration, i_net)`.
    pub fn new_file(
        mrl: impl Into<String>,
        name: impl Into<String>,
        duration: VlcTick,
        net_type: ItemNetType,
    ) -> Rc<RefCell<Self>> {
        Rc::new(RefCell::new(Self {
            mrl: mrl.into(),
            name: name.into(),
            duration,
            net_type,
            is_directory: false,
        }))
    }
}

/// Pure-Rust representation of VLC's `input_item_node_t`.
#[derive(Debug, Clone, Default)]
pub struct InputItemNode {
    pub p_item: Option<Rc<RefCell<InputItem>>>,
    pub i_children: usize,
    pub pp_children: Option<Vec<Option<Rc<RefCell<InputItemNode>>>>>,
}

impl InputItemNode {
    /// Mirrors `input_item_node_Create(p_item)`.
    pub fn create(item: Option<Rc<RefCell<InputItem>>>) -> Rc<RefCell<Self>> {
        Rc::new(RefCell::new(Self {
            p_item: item,
            i_children: 0,
            pp_children: Some(Vec::new()),
        }))
    }

    /// Mirrors `input_item_node_AppendItem(p_node, p_item)` and returns the created child node.
    pub fn append_item(
        parent: &Rc<RefCell<Self>>,
        item: Rc<RefCell<InputItem>>,
    ) -> Rc<RefCell<Self>> {
        let child = Self::create(Some(item));
        Self::append_node(parent, Rc::clone(&child));
        child
    }

    /// Mirrors `input_item_node_AppendNode(p_parent, p_child)`.
    pub fn append_node(parent: &Rc<RefCell<Self>>, child: Rc<RefCell<Self>>) {
        let mut parent_mut = parent.borrow_mut();
        let children = parent_mut.pp_children.get_or_insert_with(Vec::new);
        children.push(Some(child));
        parent_mut.i_children = children.len();
    }

    /// Returns the child handle at `index` if present and non-null.
    pub fn child_at(&self, index: usize) -> Option<Rc<RefCell<InputItemNode>>> {
        self.pp_children
            .as_ref()
            .and_then(|children| children.get(index))
            .and_then(|slot| slot.as_ref())
            .map(Rc::clone)
    }
}

/// Pure-Rust counterpart to `VLCInputItem`.
#[derive(Debug, Clone)]
pub struct VlcInputItem {
    raw: Rc<RefCell<InputItem>>,
}

impl VlcInputItem {
    /// Mirrors `-[VLCInputItem initWithInputItem:]`.
    pub fn new(item: Rc<RefCell<InputItem>>) -> Self {
        Self { raw: item }
    }

    /// Returns the item's display name (`inputItem.name`).
    pub fn name(&self) -> String {
        self.raw.borrow().name.clone()
    }

    /// Returns the item's MRL (`inputItem.MRL`).
    pub fn mrl(&self) -> String {
        self.raw.borrow().mrl.clone()
    }

    /// Returns the item's duration in VLC ticks.
    pub fn duration(&self) -> VlcTick {
        self.raw.borrow().duration
    }

    /// Returns a handle to the underlying `InputItem`.
    pub fn raw_item(&self) -> &Rc<RefCell<InputItem>> {
        &self.raw
    }
}

/// Pure-Rust counterpart to `VLCInputNode` in `modules/gui/macosx/library/VLCInputNode.m`.
#[derive(Debug, Clone)]
pub struct VlcInputNode {
    vlc_input_item_node: Option<Rc<RefCell<InputItemNode>>>,
    input_item: Option<VlcInputItem>,
    cached_children: RefCell<Option<Rc<Vec<VlcInputNode>>>>,
}

impl VlcInputNode {
    /// Mirrors `-[VLCInputNode initWithInputNode:]`.
    pub fn new(input_node: Option<Rc<RefCell<InputItemNode>>>) -> Self {
        let input_item = input_node
            .as_ref()
            .and_then(|node| node.borrow().p_item.as_ref().map(Rc::clone))
            .map(VlcInputItem::new);

        Self {
            vlc_input_item_node: input_node,
            input_item,
            cached_children: RefCell::new(None),
        }
    }

    /// Mirrors `@property (readonly) struct input_item_node_t *vlcInputItemNode`.
    pub fn vlc_input_item_node(&self) -> Option<&Rc<RefCell<InputItemNode>>> {
        self.vlc_input_item_node.as_ref()
    }

    /// Mirrors `@property (readonly, nullable) VLCInputItem *inputItem`.
    pub fn input_item(&self) -> Option<&VlcInputItem> {
        self.input_item.as_ref()
    }

    /// Mirrors `-[VLCInputNode clearChildrenCache]`.
    pub fn clear_children_cache(&self) {
        *self.cached_children.borrow_mut() = None;
    }

    /// Mirrors `@property (readonly) int numberOfChildren`.
    ///
    /// Returns the cached child count when populated, otherwise falls back to
    /// `i_children` on the underlying `InputItemNode` (or `0` when `None`).
    pub fn number_of_children(&self) -> usize {
        if let Some(cached) = self.cached_children.borrow().as_ref() {
            return cached.len();
        }
        self.vlc_input_item_node
            .as_ref()
            .map_or(0, |node| node.borrow().i_children)
    }

    /// Mirrors `@property (readonly, nullable) NSArray<VLCInputNode *> *children`.
    ///
    /// Returns `None` if the wrapped node pointer is `None`. Otherwise lazily wraps
    /// and caches up to `i_children` entries, stopping safely if `pp_children` is
    /// missing (`None`) and wrapping any `None` child slots as empty `VlcInputNode`s.
    pub fn children(&self) -> Option<Rc<Vec<VlcInputNode>>> {
        if let Some(cached) = self.cached_children.borrow().as_ref() {
            return Some(Rc::clone(cached));
        }

        let node = self.vlc_input_item_node.as_ref()?;
        let child_handles: Vec<Option<Rc<RefCell<InputItemNode>>>> = {
            let borrowed = node.borrow();
            let mut handles = Vec::with_capacity(borrowed.i_children);
            if let Some(pp_children) = borrowed.pp_children.as_ref() {
                for i in 0..borrowed.i_children {
                    match pp_children.get(i) {
                        Some(slot) => handles.push(slot.clone()),
                        None => break,
                    }
                }
            }
            handles
        };

        let wrapped: Vec<VlcInputNode> = child_handles
            .into_iter()
            .map(VlcInputNode::new)
            .collect();
        let cached = Rc::new(wrapped);
        *self.cached_children.borrow_mut() = Some(Rc::clone(&cached));
        Some(cached)
    }

    /// Mirrors `-[VLCInputNode description]`.
    pub fn description(&self) -> String {
        let node_ptr = self
            .vlc_input_item_node
            .as_ref()
            .map_or(std::ptr::null(), |node| Rc::as_ptr(node));
        let input_item_name = self
            .input_item
            .as_ref()
            .map_or_else(|| "p_item == nil".to_string(), VlcInputItem::name);
        format!(
            "VLCInputNode: node: {:p} input name: {}, number of children: {}",
            node_ptr,
            input_item_name,
            self.number_of_children()
        )
    }
}

impl fmt::Display for VlcInputNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.description())
    }
}

/// Fixture helper matching `-[VLCInputNodeTest newRootNodeWithRootItem:childOne:childTwo:]`.
pub struct RootNodeFixture {
    pub root_item: Rc<RefCell<InputItem>>,
    pub child_one: Rc<RefCell<InputItem>>,
    pub child_two: Rc<RefCell<InputItem>>,
    pub root_node: Rc<RefCell<InputItemNode>>,
}

/// Creates a root directory node containing `child_one` and an unattached `child_two`.
pub fn new_root_node_fixture() -> RootNodeFixture {
    let root_item = InputItem::new_directory("vlc://root", "Root", ItemNetType::Local);
    let child_one = InputItem::new_file(
        "file:///tmp/One.mp4",
        "One",
        vlc_tick_from_sec(1),
        ItemNetType::Local,
    );
    let child_two = InputItem::new_file(
        "file:///tmp/Two.mp4",
        "Two",
        vlc_tick_from_sec(2),
        ItemNetType::Local,
    );

    let root_node = InputItemNode::create(Some(Rc::clone(&root_item)));
    InputItemNode::append_item(&root_node, Rc::clone(&child_one));

    RootNodeFixture {
        root_item,
        child_one,
        child_two,
        root_node,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_root_children_and_leaf_nodes() {
        // Mirrors testRootAndChildrenMapToInputItems
        let fixture = new_root_node_fixture();
        InputItemNode::append_item(&fixture.root_node, Rc::clone(&fixture.child_two));

        let input_node = VlcInputNode::new(Some(Rc::clone(&fixture.root_node)));

        assert!(Rc::ptr_eq(
            input_node.vlc_input_item_node().unwrap(),
            &fixture.root_node
        ));
        assert_eq!(input_node.input_item().unwrap().name(), "Root");
        assert_eq!(input_node.number_of_children(), 2);

        let children = input_node.children().unwrap();
        assert_eq!(children.len(), 2);
        assert_eq!(children[0].input_item().unwrap().name(), "One");
        assert_eq!(children[1].input_item().unwrap().name(), "Two");
        assert_eq!(
            children[0].input_item().unwrap().mrl(),
            "file:///tmp/One.mp4"
        );
        assert_eq!(
            children[1].input_item().unwrap().mrl(),
            "file:///tmp/Two.mp4"
        );
        assert!(Rc::ptr_eq(
            children[0].vlc_input_item_node().unwrap(),
            &fixture.root_node.borrow().child_at(0).unwrap()
        ));
        assert!(Rc::ptr_eq(
            children[1].vlc_input_item_node().unwrap(),
            &fixture.root_node.borrow().child_at(1).unwrap()
        ));

        let description = input_node.description();
        assert!(description.contains("Root"));
        assert!(description.contains("number of children: 2"));

        // Mirrors testLeafNodeWithAnInputItemHasNoChildren
        let leaf_item = InputItem::new_file(
            "file:///tmp/Leaf.mp4",
            "Leaf",
            vlc_tick_from_sec(3),
            ItemNetType::Local,
        );
        let leaf_node = InputItemNode::create(Some(leaf_item));
        let leaf_input_node = VlcInputNode::new(Some(Rc::clone(&leaf_node)));

        assert!(Rc::ptr_eq(
            leaf_input_node.vlc_input_item_node().unwrap(),
            &leaf_node
        ));
        assert_eq!(leaf_input_node.input_item().unwrap().name(), "Leaf");
        assert_eq!(leaf_input_node.number_of_children(), 0);
        let leaf_children = leaf_input_node.children().unwrap();
        assert_eq!(leaf_children.len(), 0);
        assert!(leaf_input_node
            .description()
            .contains("number of children: 0"));
    }

    #[test]
    fn test_nested_nodes_are_wrapped_recursively() {
        // Mirrors testNestedNodesAreWrappedRecursively
        let root_item = InputItem::new_directory("vlc://root", "Root", ItemNetType::Local);
        let directory_item =
            InputItem::new_directory("vlc://directory", "Directory", ItemNetType::Local);
        let leaf_item = InputItem::new_file(
            "file:///tmp/Nested.mp4",
            "Nested",
            vlc_tick_from_sec(4),
            ItemNetType::Local,
        );

        let root_node = InputItemNode::create(Some(root_item));
        let directory_node = InputItemNode::append_item(&root_node, directory_item);
        let leaf_node = InputItemNode::append_item(&directory_node, leaf_item);

        let input_node = VlcInputNode::new(Some(root_node));
        let root_children = input_node.children().unwrap();
        let directory_input_node = &root_children[0];
        let dir_children = directory_input_node.children().unwrap();
        let leaf_input_node = &dir_children[0];

        assert_eq!(input_node.number_of_children(), 1);
        assert!(Rc::ptr_eq(
            directory_input_node.vlc_input_item_node().unwrap(),
            &directory_node
        ));
        assert_eq!(
            directory_input_node.input_item().unwrap().name(),
            "Directory"
        );
        assert_eq!(directory_input_node.number_of_children(), 1);
        assert!(Rc::ptr_eq(
            leaf_input_node.vlc_input_item_node().unwrap(),
            &leaf_node
        ));
        assert_eq!(leaf_input_node.input_item().unwrap().name(), "Nested");
        assert_eq!(leaf_input_node.number_of_children(), 0);
        assert!(leaf_input_node.children().unwrap().is_empty());
    }

    #[test]
    fn test_children_are_cached_until_cleared() {
        // Mirrors testChildrenAreCachedUntilCleared
        let fixture = new_root_node_fixture();
        let input_node = VlcInputNode::new(Some(Rc::clone(&fixture.root_node)));

        let initial_children = input_node.children().unwrap();
        assert_eq!(initial_children.len(), 1);
        assert_eq!(input_node.number_of_children(), 1);

        InputItemNode::append_item(&fixture.root_node, Rc::clone(&fixture.child_two));
        assert_eq!(input_node.number_of_children(), 1);
        assert!(Rc::ptr_eq(
            &input_node.children().unwrap(),
            &initial_children
        ));

        input_node.clear_children_cache();
        assert_eq!(input_node.number_of_children(), 2);
        let refreshed_children = input_node.children().unwrap();
        assert!(!Rc::ptr_eq(&refreshed_children, &initial_children));
        assert_eq!(refreshed_children.len(), 2);
        assert_eq!(refreshed_children[1].input_item().unwrap().name(), "Two");
    }

    #[test]
    fn test_empty_and_nil_nodes() {
        // Mirrors testNodeWithoutAnInputItem
        let empty_node = Rc::new(RefCell::new(InputItemNode::default()));
        let empty_input_node = VlcInputNode::new(Some(Rc::clone(&empty_node)));

        assert!(Rc::ptr_eq(
            empty_input_node.vlc_input_item_node().unwrap(),
            &empty_node
        ));
        assert!(empty_input_node.input_item().is_none());
        assert_eq!(empty_input_node.number_of_children(), 0);
        assert!(empty_input_node.children().unwrap().is_empty());
        assert!(empty_input_node.description().contains("p_item == nil"));

        // Mirrors testNilNodeHasEmptyState
        let nil_input_node = VlcInputNode::new(None);
        assert!(nil_input_node.vlc_input_item_node().is_none());
        assert!(nil_input_node.input_item().is_none());
        assert_eq!(nil_input_node.number_of_children(), 0);
        assert!(nil_input_node.children().is_none());
        nil_input_node.clear_children_cache();
        assert!(nil_input_node.children().is_none());
        assert!(nil_input_node.description().contains("p_item == nil"));
    }

    #[test]
    fn test_malformed_nodes_handled_safely() {
        // Mirrors testMalformedNodeWithMissingChildrenArrayDoesNotCrash
        let missing_array_node = Rc::new(RefCell::new(InputItemNode {
            p_item: None,
            i_children: 1,
            pp_children: None,
        }));
        let missing_input_node = VlcInputNode::new(Some(missing_array_node));

        assert_eq!(missing_input_node.number_of_children(), 1);
        assert!(missing_input_node.children().unwrap().is_empty());
        assert_eq!(missing_input_node.number_of_children(), 0);

        // Mirrors testMalformedNodeWithNullChildSlotIsWrappedSafely
        let null_slot_node = Rc::new(RefCell::new(InputItemNode {
            p_item: None,
            i_children: 1,
            pp_children: Some(vec![None]),
        }));
        let null_slot_input_node = VlcInputNode::new(Some(null_slot_node));

        let children = null_slot_input_node.children().unwrap();
        assert_eq!(null_slot_input_node.number_of_children(), 1);
        assert_eq!(children.len(), 1);
        assert!(children[0].vlc_input_item_node().is_none());
        assert!(children[0].input_item().is_none());
        assert!(children[0].children().is_none());
    }
}
