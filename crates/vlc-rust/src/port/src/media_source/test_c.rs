//! Pure-Rust port of `videolan/vlc` `src/media_source/test.c`.
//!
//! Copyright (C) 2018 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use crate::prelude::*;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

static NEXT_LISTENER_ID: AtomicU64 = AtomicU64::new(1);

/// Reference-counted media item (`input_item_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
}

impl InputItem {
    /// Creates a new `input_item_t` equivalent wrapped in `Arc`.
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Arc<Self> {
        Arc::new(Self {
            uri: uri.into(),
            name: name.into(),
        })
    }
}

/// Node in a `VlcMediaTree` (`input_item_node_t`).
#[derive(Debug)]
pub struct InputItemNode {
    item: Option<Arc<InputItem>>,
    children: Mutex<Vec<Arc<InputItemNode>>>,
}

impl InputItemNode {
    /// Creates an empty root node (`p_item == NULL`).
    pub fn new_root() -> Arc<Self> {
        Arc::new(Self {
            item: None,
            children: Mutex::new(Vec::new()),
        })
    }

    /// Creates a node holding `item`.
    pub fn with_item(item: Arc<InputItem>) -> Arc<Self> {
        Arc::new(Self {
            item: Some(item),
            children: Mutex::new(Vec::new()),
        })
    }

    /// Returns the attached `InputItem`, if any (`None` for the root node).
    pub fn item(&self) -> Option<&Arc<InputItem>> {
        self.item.as_ref()
    }

    /// Returns the number of direct children (`i_children`).
    pub fn children_count(&self) -> usize {
        self.children.lock().expect("node children lock poisoned").len()
    }

    /// Returns the child at `index` (`pp_children[index]`), if in bounds.
    pub fn child(&self, index: usize) -> Option<Arc<InputItemNode>> {
        self.children
            .lock()
            .expect("node children lock poisoned")
            .get(index)
            .cloned()
    }

    /// Returns a snapshot of all direct children.
    pub fn children_snapshot(&self) -> Vec<Arc<InputItemNode>> {
        self.children
            .lock()
            .expect("node children lock poisoned")
            .clone()
    }

    fn append_child(&self, child: Arc<InputItemNode>) {
        self.children
            .lock()
            .expect("node children lock poisoned")
            .push(child);
    }

    fn remove_child_ptr(&self, target: &Arc<InputItemNode>) -> bool {
        let mut guard = self.children.lock().expect("node children lock poisoned");
        if let Some(pos) = guard.iter().position(|c| Arc::ptr_eq(c, target)) {
            guard.remove(pos);
            true
        } else {
            false
        }
    }
}

/// Callback signature for `on_children_reset`.
pub type ChildrenResetFn = Arc<dyn Fn(&VlcMediaTree, &Arc<InputItemNode>) + Send + Sync>;
/// Callback signature for `on_children_added`.
pub type ChildrenAddedFn =
    Arc<dyn Fn(&VlcMediaTree, &Arc<InputItemNode>, &[Arc<InputItemNode>]) + Send + Sync>;
/// Callback signature for `on_children_removed`.
pub type ChildrenRemovedFn =
    Arc<dyn Fn(&VlcMediaTree, &Arc<InputItemNode>, &[Arc<InputItemNode>]) + Send + Sync>;
/// Callback signature for `on_preparse_end`.
pub type PreparseEndFn = Arc<dyn Fn(&VlcMediaTree, &Arc<InputItemNode>, i32) + Send + Sync>;

/// Callbacks to receive media tree events (`struct vlc_media_tree_callbacks`).
#[derive(Clone, Default)]
pub struct VlcMediaTreeCallbacks {
    pub on_children_reset: Option<ChildrenResetFn>,
    pub on_children_added: Option<ChildrenAddedFn>,
    pub on_children_removed: Option<ChildrenRemovedFn>,
    pub on_preparse_end: Option<PreparseEndFn>,
}

/// Opaque listener handle (`vlc_media_tree_listener_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcMediaTreeListenerId(u64);

struct ListenerEntry {
    id: VlcMediaTreeListenerId,
    cbs: VlcMediaTreeCallbacks,
}

/// Reference-counted hierarchical media tree (`vlc_media_tree_t`).
pub struct VlcMediaTree {
    root: Arc<InputItemNode>,
    lock: Mutex<()>,
    listeners: Mutex<Vec<Arc<ListenerEntry>>>,
}

impl VlcMediaTree {
    /// Creates an empty media tree (`vlc_media_tree_New`).
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            root: InputItemNode::new_root(),
            lock: Mutex::new(()),
            listeners: Mutex::new(Vec::new()),
        })
    }

    /// Returns the root node (`&tree->root`).
    pub fn root(&self) -> &Arc<InputItemNode> {
        &self.root
    }

    /// Locks the media tree (`vlc_media_tree_Lock`).
    ///
    /// Dropping the returned guard unlocks the tree (`vlc_media_tree_Unlock`).
    pub fn lock(&self) -> VlcMediaTreeGuard<'_> {
        let guard = self.lock.lock().expect("media tree lock poisoned");
        VlcMediaTreeGuard {
            tree: self,
            _guard: guard,
        }
    }

    /// Adds a listener (`vlc_media_tree_AddListener`). The tree must NOT be locked by the caller.
    pub fn add_listener(
        &self,
        cbs: VlcMediaTreeCallbacks,
        notify_current_state: bool,
    ) -> VlcMediaTreeListenerId {
        let id = VlcMediaTreeListenerId(NEXT_LISTENER_ID.fetch_add(1, Ordering::Relaxed));
        let entry = Arc::new(ListenerEntry { id, cbs });

        let _tree_guard = self.lock();
        {
            let mut listeners = self.listeners.lock().expect("listeners lock poisoned");
            listeners.push(Arc::clone(&entry));
        }

        if notify_current_state {
            if let Some(cb) = &entry.cbs.on_children_reset {
                cb(self, &self.root);
            }
        }

        id
    }

    /// Removes a listener (`vlc_media_tree_RemoveListener`). The tree must NOT be locked by the caller.
    pub fn remove_listener(&self, listener: VlcMediaTreeListenerId) -> bool {
        let _tree_guard = self.lock();
        let mut listeners = self.listeners.lock().expect("listeners lock poisoned");
        if let Some(pos) = listeners.iter().position(|entry| entry.id == listener) {
            listeners.remove(pos);
            true
        } else {
            false
        }
    }

    fn listeners_snapshot(&self) -> Vec<Arc<ListenerEntry>> {
        self.listeners
            .lock()
            .expect("listeners lock poisoned")
            .clone()
    }
}

/// RAII lock guard for `VlcMediaTree` (`vlc_media_tree_Lock` / `vlc_media_tree_Unlock`).
pub struct VlcMediaTreeGuard<'a> {
    tree: &'a VlcMediaTree,
    _guard: MutexGuard<'a, ()>,
}

impl<'a> VlcMediaTreeGuard<'a> {
    /// Returns a reference to the underlying media tree.
    pub fn tree(&self) -> &'a VlcMediaTree {
        self.tree
    }

    /// Adds `media` as a child of `parent` (`vlc_media_tree_Add`).
    pub fn add(
        &self,
        parent: &Arc<InputItemNode>,
        media: Arc<InputItem>,
    ) -> VlcResult<Arc<InputItemNode>> {
        let node = InputItemNode::with_item(media);
        parent.append_child(Arc::clone(&node));

        let children = [Arc::clone(&node)];
        for entry in self.tree.listeners_snapshot() {
            if let Some(cb) = &entry.cbs.on_children_added {
                cb(self.tree, parent, &children);
            }
        }

        Ok(node)
    }

    /// Removes the node matching `media` by identity (`vlc_media_tree_Remove`).
    pub fn remove(&self, media: &Arc<InputItem>) -> bool {
        let Some((node, parent)) = find_node_by_media(&self.tree.root, media) else {
            return false;
        };

        if !parent.remove_child_ptr(&node) {
            return false;
        }

        let children = [node];
        for entry in self.tree.listeners_snapshot() {
            if let Some(cb) = &entry.cbs.on_children_removed {
                cb(self.tree, &parent, &children);
            }
        }

        true
    }

    /// Finds the node (and its parent) containing `media` by identity (`vlc_media_tree_Find`).
    pub fn find(
        &self,
        media: &Arc<InputItem>,
    ) -> VlcResult<(Arc<InputItemNode>, Arc<InputItemNode>)> {
        find_node_by_media(&self.tree.root, media)
            .ok_or_else(|| VlcError::NotFound(format!("media '{}' not in tree", media.uri)))
    }
}

fn find_node_by_media(
    parent: &Arc<InputItemNode>,
    media: &Arc<InputItem>,
) -> Option<(Arc<InputItemNode>, Arc<InputItemNode>)> {
    let children = parent.children_snapshot();
    for child in children {
        if let Some(item) = child.item() {
            if Arc::ptr_eq(item, media) {
                return Some((child, Arc::clone(parent)));
            }
        }
        if let Some(found) = find_node_by_media(&child, media) {
            return Some(found);
        }
    }
    None
}

/// Recorded `on_children_reset` event (`struct children_reset_report`).
#[derive(Debug, Clone)]
pub struct ChildrenResetReport {
    pub node: Arc<InputItemNode>,
}

/// Recorded `on_children_added` event (`struct children_added_report`).
#[derive(Debug, Clone)]
pub struct ChildrenAddedReport {
    pub node: Arc<InputItemNode>,
    pub first_media: Arc<InputItem>,
    pub count: usize,
}

/// Recorded `on_children_removed` event (`struct children_removed_report`).
#[derive(Debug, Clone)]
pub struct ChildrenRemovedReport {
    pub node: Arc<InputItemNode>,
    pub first_media: Arc<InputItem>,
    pub count: usize,
}

/// Accumulates callback reports emitted by `VlcMediaTree` (`struct callback_ctx`).
#[derive(Debug, Default)]
pub struct CallbackCtx {
    pub vec_children_reset: Vec<ChildrenResetReport>,
    pub vec_children_added: Vec<ChildrenAddedReport>,
    pub vec_children_removed: Vec<ChildrenRemovedReport>,
}

impl CallbackCtx {
    /// Initializes an empty `CallbackCtx` (`CALLBACK_CTX_INITIALIZER`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Releases held report items (`callback_ctx_destroy_reports`).
    pub fn destroy_reports(&mut self) {
        self.vec_children_added.clear();
        self.vec_children_removed.clear();
    }

    /// Clears all recorded event vectors (`callback_ctx_reset`).
    pub fn reset(&mut self) {
        self.destroy_reports();
        self.vec_children_reset.clear();
    }

    /// Destroys all recorded reports and vectors (`callback_ctx_destroy`).
    pub fn destroy(&mut self) {
        self.reset();
    }
}

/// Callback handler matching `on_children_reset` in `src/media_source/test.c`.
pub fn on_children_reset(
    _tree: &VlcMediaTree,
    node: &Arc<InputItemNode>,
    ctx: &mut CallbackCtx,
) {
    ctx.vec_children_reset.push(ChildrenResetReport {
        node: Arc::clone(node),
    });
}

/// Callback handler matching `on_children_added` in `src/media_source/test.c`.
pub fn on_children_added(
    _tree: &VlcMediaTree,
    node: &Arc<InputItemNode>,
    children: &[Arc<InputItemNode>],
    ctx: &mut CallbackCtx,
) {
    let first = children
        .first()
        .expect("on_children_added called with empty children");
    let first_media = first
        .item()
        .expect("added child node missing input item");
    ctx.vec_children_added.push(ChildrenAddedReport {
        node: Arc::clone(node),
        first_media: Arc::clone(first_media),
        count: children.len(),
    });
}

/// Callback handler matching `on_children_removed` in `src/media_source/test.c`.
pub fn on_children_removed(
    _tree: &VlcMediaTree,
    node: &Arc<InputItemNode>,
    children: &[Arc<InputItemNode>],
    ctx: &mut CallbackCtx,
) {
    let first = children
        .first()
        .expect("on_children_removed called with empty children");
    let first_media = first
        .item()
        .expect("removed child node missing input item");
    ctx.vec_children_removed.push(ChildrenRemovedReport {
        node: Arc::clone(node),
        first_media: Arc::clone(first_media),
        count: children.len(),
    });
}

/// Port of `test_media_tree(void)` from `src/media_source/test.c`.
pub fn test_media_tree() {
    let tree = VlcMediaTree::new();
    let guard = tree.lock();

    assert!(tree.root().item().is_none());
    assert_eq!(tree.root().children_count(), 0);

    let media = InputItem::new("vlc://item", "aaa");
    let media_weak = Arc::downgrade(&media);
    let node = guard
        .add(tree.root(), Arc::clone(&media))
        .expect("failed to add root child");
    drop(media); /* there is still 1 ref after that */
    assert_eq!(media_weak.strong_count(), 1);
    let media_ref = media_weak.upgrade().expect("media dropped prematurely");

    assert_eq!(tree.root().children_count(), 1);
    assert!(Arc::ptr_eq(&tree.root().child(0).unwrap(), &node));
    assert!(Arc::ptr_eq(node.item().unwrap(), &media_ref));
    assert_eq!(node.children_count(), 0);
    drop(media_ref);

    let media2 = InputItem::new("vlc://child", "bbb");
    let media2_weak = Arc::downgrade(&media2);
    let node2 = guard
        .add(&node, Arc::clone(&media2))
        .expect("failed to add first grandchild");
    drop(media2);
    assert_eq!(media2_weak.strong_count(), 1);
    let media2_ref = media2_weak.upgrade().expect("media2 dropped prematurely");

    assert_eq!(node.children_count(), 1);
    assert!(Arc::ptr_eq(&node.child(0).unwrap(), &node2));
    assert!(Arc::ptr_eq(node2.item().unwrap(), &media2_ref));
    assert_eq!(node2.children_count(), 0);

    let media3 = InputItem::new("vlc://child2", "ccc");
    let media3_weak = Arc::downgrade(&media3);
    let node3 = guard
        .add(&node, Arc::clone(&media3))
        .expect("failed to add second grandchild");
    drop(media3);
    assert_eq!(media3_weak.strong_count(), 1);
    let media3_ref = media3_weak.upgrade().expect("media3 dropped prematurely");

    assert_eq!(node.children_count(), 2);
    assert!(Arc::ptr_eq(&node.child(0).unwrap(), &node2));
    assert!(Arc::ptr_eq(&node.child(1).unwrap(), &node3));
    assert!(Arc::ptr_eq(node3.item().unwrap(), &media3_ref));
    assert_eq!(node3.children_count(), 0);
    drop(media3_ref);

    let removed = guard.remove(&media2_ref);
    assert!(removed);
    assert_eq!(node.children_count(), 1);
    assert!(Arc::ptr_eq(&node.child(0).unwrap(), &node3));

    drop(media2_ref);
    drop(guard);
    drop(tree);
}

/// Port of `test_media_tree_callbacks(void)` from `src/media_source/test.c`.
pub fn test_media_tree_callbacks() {
    let ctx = Arc::new(Mutex::new(CallbackCtx::new()));

    let ctx_reset = Arc::clone(&ctx);
    let ctx_added = Arc::clone(&ctx);
    let ctx_removed = Arc::clone(&ctx);
    let cbs = VlcMediaTreeCallbacks {
        on_children_reset: Some(Arc::new(move |tree, node| {
            let mut guard = ctx_reset.lock().expect("ctx lock poisoned");
            on_children_reset(tree, node, &mut guard);
        })),
        on_children_added: Some(Arc::new(move |tree, node, children| {
            let mut guard = ctx_added.lock().expect("ctx lock poisoned");
            on_children_added(tree, node, children, &mut guard);
        })),
        on_children_removed: Some(Arc::new(move |tree, node, children| {
            let mut guard = ctx_removed.lock().expect("ctx lock poisoned");
            on_children_removed(tree, node, children, &mut guard);
        })),
        on_preparse_end: None,
    };

    let tree = VlcMediaTree::new();
    let listener = tree.add_listener(cbs, false);

    let guard = tree.lock();

    let media = InputItem::new("vlc://item", "aaa");
    let media_weak = Arc::downgrade(&media);
    let node = guard
        .add(tree.root(), Arc::clone(&media))
        .expect("failed to add root child");
    drop(media); /* there is still 1 ref after that */
    let media_ref = media_weak.upgrade().expect("media dropped prematurely");

    {
        let c = ctx.lock().expect("ctx lock poisoned");
        assert_eq!(c.vec_children_reset.len(), 0);
        assert_eq!(c.vec_children_added.len(), 1);
        assert!(Arc::ptr_eq(&c.vec_children_added[0].node, tree.root()));
        assert!(Arc::ptr_eq(&c.vec_children_added[0].first_media, &media_ref));
        assert_eq!(c.vec_children_added[0].count, 1);
        assert_eq!(c.vec_children_removed.len(), 0);
    }
    drop(media_ref);
    ctx.lock().expect("ctx lock poisoned").reset();

    let media2 = InputItem::new("vlc://child", "bbb");
    let media2_weak = Arc::downgrade(&media2);
    let _node2 = guard
        .add(&node, Arc::clone(&media2))
        .expect("failed to add first grandchild");
    drop(media2);
    let media2_ref = media2_weak.upgrade().expect("media2 dropped prematurely");

    {
        let c = ctx.lock().expect("ctx lock poisoned");
        assert_eq!(c.vec_children_reset.len(), 0);
        assert_eq!(c.vec_children_added.len(), 1);
        assert!(Arc::ptr_eq(&c.vec_children_added[0].node, &node));
        assert!(Arc::ptr_eq(&c.vec_children_added[0].first_media, &media2_ref));
        assert_eq!(c.vec_children_added[0].count, 1);
        assert_eq!(c.vec_children_removed.len(), 0);
    }
    ctx.lock().expect("ctx lock poisoned").reset();

    let media3 = InputItem::new("vlc://child2", "ccc");
    let media3_weak = Arc::downgrade(&media3);
    let node3 = guard
        .add(&node, Arc::clone(&media3))
        .expect("failed to add second grandchild");
    drop(media3);
    let media3_ref = media3_weak.upgrade().expect("media3 dropped prematurely");

    {
        let c = ctx.lock().expect("ctx lock poisoned");
        assert_eq!(c.vec_children_reset.len(), 0);
        assert_eq!(c.vec_children_added.len(), 1);
        assert!(Arc::ptr_eq(&c.vec_children_added[0].node, &node));
        assert!(Arc::ptr_eq(&c.vec_children_added[0].first_media, &media3_ref));
        assert_eq!(c.vec_children_added[0].count, 1);
        assert_eq!(c.vec_children_removed.len(), 0);
    }
    drop(media3_ref);
    ctx.lock().expect("ctx lock poisoned").reset();

    let removed = guard.remove(&media2_ref);
    assert!(removed);
    assert_eq!(node.children_count(), 1);
    assert!(Arc::ptr_eq(&node.child(0).unwrap(), &node3));

    {
        let c = ctx.lock().expect("ctx lock poisoned");
        assert_eq!(c.vec_children_reset.len(), 0);
        assert_eq!(c.vec_children_added.len(), 0);
        assert_eq!(c.vec_children_removed.len(), 1);
        assert!(Arc::ptr_eq(&c.vec_children_removed[0].node, &node));
        assert!(Arc::ptr_eq(&c.vec_children_removed[0].first_media, &media2_ref));
        assert_eq!(c.vec_children_removed[0].count, 1);
    }

    drop(media2_ref);
    drop(guard);

    assert!(tree.remove_listener(listener));
    ctx.lock().expect("ctx lock poisoned").destroy();
    drop(tree);
}

/// Port of `test_media_tree_callbacks_on_add_listener(void)` from `src/media_source/test.c`.
pub fn test_media_tree_callbacks_on_add_listener() {
    let ctx = Arc::new(Mutex::new(CallbackCtx::new()));
    let ctx_reset = Arc::clone(&ctx);

    let cbs = VlcMediaTreeCallbacks {
        on_children_reset: Some(Arc::new(move |tree, node| {
            let mut guard = ctx_reset.lock().expect("ctx lock poisoned");
            on_children_reset(tree, node, &mut guard);
        })),
        on_children_added: None,
        on_children_removed: None,
        on_preparse_end: None,
    };

    let tree = VlcMediaTree::new();

    let node = {
        let guard = tree.lock();

        let media = InputItem::new("vlc://item", "aaa");
        let node = guard
            .add(tree.root(), media)
            .expect("failed to add root child");

        let media2 = InputItem::new("vlc://child", "bbb");
        let _node2 = guard
            .add(&node, media2)
            .expect("failed to add child");

        node
    };

    let listener = tree.add_listener(cbs, true);

    {
        let c = ctx.lock().expect("ctx lock poisoned");
        assert_eq!(c.vec_children_reset.len(), 1);
        assert!(Arc::ptr_eq(&c.vec_children_reset[0].node, tree.root()));
        assert_eq!(c.vec_children_reset[0].node.children_count(), 1);
        assert!(Arc::ptr_eq(
            &c.vec_children_reset[0].node.child(0).unwrap(),
            &node
        ));
    }

    assert!(tree.remove_listener(listener));
    ctx.lock().expect("ctx lock poisoned").destroy();
    drop(tree);
}

/// Port of `main(void)` from `src/media_source/test.c`.
pub fn run_all_tests() {
    test_media_tree();
    test_media_tree_callbacks();
    test_media_tree_callbacks_on_add_listener();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_tree_add_and_remove() {
        test_media_tree();
    }

    #[test]
    fn media_tree_listener_notifications() {
        test_media_tree_callbacks();
    }

    #[test]
    fn media_tree_listener_notify_current_state() {
        test_media_tree_callbacks_on_add_listener();
    }

    #[test]
    fn media_tree_find_missing_and_subtree_removal() {
        let tree = VlcMediaTree::new();
        let ctx = Arc::new(Mutex::new(CallbackCtx::new()));
        let ctx_removed = Arc::clone(&ctx);
        let listener = tree.add_listener(
            VlcMediaTreeCallbacks {
                on_children_removed: Some(Arc::new(move |t, n, ch| {
                    let mut c = ctx_removed.lock().unwrap();
                    on_children_removed(t, n, ch, &mut c);
                })),
                ..Default::default()
            },
            false,
        );

        let parent_item = InputItem::new("vlc://parent", "parent");
        let child_item = InputItem::new("vlc://leaf", "leaf");
        let absent_item = InputItem::new("vlc://absent", "absent");

        {
            let guard = tree.lock();
            assert!(!guard.remove(&absent_item));
            assert!(matches!(guard.find(&absent_item), Err(VlcError::NotFound(_))));

            let parent_node = guard.add(tree.root(), Arc::clone(&parent_item)).unwrap();
            let child_node = guard.add(&parent_node, Arc::clone(&child_item)).unwrap();

            let (found_node, found_parent) = guard.find(&child_item).unwrap();
            assert!(Arc::ptr_eq(&found_node, &child_node));
            assert!(Arc::ptr_eq(&found_parent, &parent_node));

            // Removing the parent detaches the whole subtree.
            assert!(guard.remove(&parent_item));
            assert!(matches!(guard.find(&child_item), Err(VlcError::NotFound(_))));
            assert_eq!(tree.root().children_count(), 0);
        }

        assert_eq!(ctx.lock().unwrap().vec_children_removed.len(), 1);
        assert!(tree.remove_listener(listener));
        assert!(!tree.remove_listener(listener));
        run_all_tests();
    }
}
