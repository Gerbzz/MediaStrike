//! Pure-Rust port of `videolan/vlc` `src/test/list_cpp.cpp`.
//!
//! Original C++ test suite:
//! - Copyright (C) 2024 VideoLabs
//! - Authors: Alexandre Janniaux, Pierre Lamot
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides a safe, self-contained pure-Rust implementation of the intrusive
//! doubly-linked list primitives (`vlc_list.h`), C++-style `vlc::list` /
//! `vlc::const_list` bidirectional iteration and reverse-view wrappers
//! (`vlc_list.hpp`), and the full test suite from `src/test/list_cpp.cpp`.

use std::fmt;

use crate::prelude::{VlcError, VlcResult};

/// Opaque handle identifying a list node or sentinel head inside a [`VlcListArena`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct NodeId(pub usize);

/// Internal slot storing doubly-linked pointers and an optional payload.
///
/// Sentinel head nodes store `value: None`, while item nodes store `Some(T)`.
/// Removing an item via [`VlcListArena::vlc_list_remove`] unlinks its `prev`/`next`
/// neighbors without dropping `value`, preserving safe inspection of the
/// removed element through existing cursors (matching `vlc_list_remove` +
/// `erase` semantics in `src/test/list_cpp.cpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
struct Slot<T> {
    prev: NodeId,
    next: NodeId,
    value: Option<T>,
}

/// Safe arena storing intrusive doubly-linked list heads and item nodes.
#[derive(Debug, Clone)]
pub struct VlcListArena<T> {
    slots: Vec<Slot<T>>,
}

impl<T> Default for VlcListArena<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> VlcListArena<T> {
    /// Creates an empty arena for list heads and item nodes.
    pub fn new() -> Self {
        Self { slots: Vec::new() }
    }

    /// Allocates and initializes a new empty sentinel list head (`vlc_list_init`).
    pub fn alloc_head(&mut self) -> NodeId {
        let id = NodeId(self.slots.len());
        self.slots.push(Slot {
            prev: id,
            next: id,
            value: None,
        });
        id
    }

    /// Allocates a detached item node wrapping `value`.
    pub fn alloc_item(&mut self, value: T) -> NodeId {
        let id = NodeId(self.slots.len());
        self.slots.push(Slot {
            prev: id,
            next: id,
            value: Some(value),
        });
        id
    }

    /// Returns `true` if `id` is a valid slot within this arena.
    pub fn contains(&self, id: NodeId) -> bool {
        id.0 < self.slots.len()
    }

    /// Returns `true` if `id` is a sentinel head (`value.is_none()`).
    pub fn is_head(&self, id: NodeId) -> bool {
        self.slots.get(id.0).is_some_and(|s| s.value.is_none())
    }

    /// Returns an immutable reference to the item stored at `id`, or `None` for
    /// sentinel heads or out-of-range IDs.
    pub fn get(&self, id: NodeId) -> Option<&T> {
        self.slots.get(id.0).and_then(|s| s.value.as_ref())
    }

    /// Returns a mutable reference to the item stored at `id`, or `None` for
    /// sentinel heads or out-of-range IDs.
    pub fn get_mut(&mut self, id: NodeId) -> Option<&mut T> {
        self.slots.get_mut(id.0).and_then(|s| s.value.as_mut())
    }

    fn slot(&self, id: NodeId) -> VlcResult<&Slot<T>> {
        self.slots
            .get(id.0)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid node id {}", id.0)))
    }

    /// Initializes an empty list head (`vlc_list_init`).
    pub fn vlc_list_init(&mut self, head: NodeId) -> VlcResult<()> {
        if !self.contains(head) {
            return Err(VlcError::InvalidArg(format!("invalid head id {}", head.0)));
        }
        self.slots[head.0].prev = head;
        self.slots[head.0].next = head;
        Ok(())
    }

    /// Inserts `node` between `prev` and `next` (`vlc_list_add_between`).
    pub fn vlc_list_add_between(
        &mut self,
        node: NodeId,
        prev: NodeId,
        next: NodeId,
    ) -> VlcResult<()> {
        if !self.contains(node) || !self.contains(prev) || !self.contains(next) {
            return Err(VlcError::InvalidArg("node id out of bounds".into()));
        }
        self.slots[node.0].prev = prev;
        self.slots[node.0].next = next;
        self.slots[prev.0].next = node;
        self.slots[next.0].prev = node;
        Ok(())
    }

    /// Inserts `node` immediately after `prev` (`vlc_list_add_after`).
    pub fn vlc_list_add_after(&mut self, node: NodeId, prev: NodeId) -> VlcResult<()> {
        let next = self.slot(prev)?.next;
        self.vlc_list_add_between(node, prev, next)
    }

    /// Inserts `node` immediately before `next` (`vlc_list_add_before`).
    pub fn vlc_list_add_before(&mut self, node: NodeId, next: NodeId) -> VlcResult<()> {
        let prev = self.slot(next)?.prev;
        self.vlc_list_add_between(node, prev, next)
    }

    /// Appends `node` to the tail of `head` (`vlc_list_append`).
    pub fn vlc_list_append(&mut self, node: NodeId, head: NodeId) -> VlcResult<()> {
        self.vlc_list_add_before(node, head)
    }

    /// Prepends `node` to the front of `head` (`vlc_list_prepend`).
    pub fn vlc_list_prepend(&mut self, node: NodeId, head: NodeId) -> VlcResult<()> {
        self.vlc_list_add_after(node, head)
    }

    /// Removes `node` from its list (`vlc_list_remove`).
    ///
    /// Returns an error if `node` is out of bounds or is a sentinel head.
    pub fn vlc_list_remove(&mut self, node: NodeId) -> VlcResult<()> {
        let slot = self.slot(node)?;
        if slot.value.is_none() {
            return Err(VlcError::InvalidArg("cannot remove list sentinel head".into()));
        }
        let prev = slot.prev;
        let next = slot.next;
        if !self.contains(prev) || !self.contains(next) {
            return Err(VlcError::InvalidArg("corrupt neighbor links".into()));
        }
        self.slots[prev.0].next = next;
        self.slots[next.0].prev = prev;
        Ok(())
    }

    /// Replaces `original` in-place with `substitute` (`vlc_list_replace`).
    pub fn vlc_list_replace(&mut self, original: NodeId, substitute: NodeId) -> VlcResult<()> {
        let orig = self.slot(original)?;
        let prev = orig.prev;
        let next = orig.next;
        self.vlc_list_add_between(substitute, prev, next)
    }

    /// Checks whether the list `head` is empty (`vlc_list_is_empty`).
    pub fn vlc_list_is_empty(&self, head: NodeId) -> bool {
        self.slots.get(head.0).is_some_and(|s| s.next == head)
    }

    /// Checks whether `node` is the first element of `head` (`vlc_list_is_first`).
    pub fn vlc_list_is_first(&self, node: NodeId, head: NodeId) -> bool {
        self.slots
            .get(node.0)
            .is_some_and(|s| s.value.is_some() && s.prev == head)
    }

    /// Checks whether `node` is the last element of `head` (`vlc_list_is_last`).
    pub fn vlc_list_is_last(&self, node: NodeId, head: NodeId) -> bool {
        self.slots
            .get(node.0)
            .is_some_and(|s| s.value.is_some() && s.next == head)
    }

    /// Compares two list nodes by their `(prev, next)` links, mirroring
    /// `vlc::operator==(const vlc_list&, const vlc_list&)`.
    pub fn nodes_equal(&self, a: NodeId, b: NodeId) -> bool {
        match (self.slots.get(a.0), self.slots.get(b.0)) {
            (Some(sa), Some(sb)) => sa.prev == sb.prev && sa.next == sb.next,
            _ => false,
        }
    }
}

/// Test item mirroring `struct item { int index = 0; struct vlc_list node; };`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Item {
    pub index: i32,
}

impl Item {
    pub const fn new(index: i32) -> Self {
        Self { index }
    }
}

/// Test list fixture mirroring `struct test_list` from `src/test/list_cpp.cpp`.
#[derive(Debug, Clone)]
pub struct TestList {
    pub arena: VlcListArena<Item>,
    pub head: NodeId,
}

impl Default for TestList {
    fn default() -> Self {
        Self::new()
    }
}

impl TestList {
    /// Constructs a `TestList` and calls `vlc_list_init(&list)`.
    pub fn new() -> Self {
        let mut arena = VlcListArena::new();
        let head = arena.alloc_head();
        Self { arena, head }
    }

    /// Allocates an unlinked [`Item`] node with the given `index`.
    pub fn new_item(&mut self, index: i32) -> NodeId {
        self.arena.alloc_item(Item::new(index))
    }

    /// Appends an existing item node to the tail of this list.
    pub fn append(&mut self, node: NodeId) -> VlcResult<()> {
        self.arena.vlc_list_append(node, self.head)
    }

    /// Creates a mutable `vlc::list`-equivalent view (`vlc::from(list)`).
    pub fn as_list(&mut self) -> ListView<'_, Item> {
        from_mut(&mut self.arena, self.head)
    }

    /// Creates an immutable `vlc::const_list`-equivalent view (`vlc::from(const list)`).
    pub fn as_const_list(&self) -> ConstListView<'_, Item> {
        from_ref(&self.arena, self.head)
    }
}

/// Bidirectional iterator cursor mirroring `vlc::list_iterator_base` and
/// `vlc::list_reverse_iterator`.
///
/// Caches `current`, `next`, and `prev` node handles so that removing `current`
/// during iteration still allows advancing (`++it`), retreating (`--it`), or
/// inspecting the removed element via `erase(it)`.
#[derive(Debug, Copy, Clone)]
pub struct ListCursor {
    head: NodeId,
    current: NodeId,
    next: NodeId,
    prev: NodeId,
    reverse_dir: bool,
}

impl PartialEq for ListCursor {
    fn eq(&self, other: &Self) -> bool {
        self.head == other.head
            && self.current == other.current
            && self.reverse_dir == other.reverse_dir
    }
}

impl Eq for ListCursor {}

impl ListCursor {
    fn at_sentinel<T>(arena: &VlcListArena<T>, head: NodeId, reverse_dir: bool) -> Self {
        let (prev, next) = arena
            .slots
            .get(head.0)
            .map_or((head, head), |s| (s.prev, s.next));
        Self {
            head,
            current: head,
            next,
            prev,
            reverse_dir,
        }
    }

    /// Returns the underlying [`NodeId`] currently referenced by this cursor.
    pub fn node_id(self) -> NodeId {
        self.current
    }

    /// Returns `true` if this cursor is positioned at the sentinel `end`/`rend`.
    pub fn is_end(self) -> bool {
        self.current == self.head
    }

    /// Advances the cursor by one step in its direction (`++it`).
    pub fn advance<T>(&mut self, arena: &VlcListArena<T>) -> VlcResult<()> {
        if self.reverse_dir {
            let target = self.prev;
            let slot = arena.slot(target)?;
            self.next = slot.next;
            self.current = target;
            self.prev = slot.prev;
        } else {
            let target = self.next;
            let slot = arena.slot(target)?;
            self.prev = slot.prev;
            self.current = target;
            self.next = slot.next;
        }
        Ok(())
    }

    /// Moves the cursor backward by one step (`--it`).
    pub fn retreat<T>(&mut self, arena: &VlcListArena<T>) -> VlcResult<()> {
        if self.reverse_dir {
            let target = self.next;
            let slot = arena.slot(target)?;
            self.prev = slot.prev;
            self.current = target;
            self.next = slot.next;
        } else {
            let target = self.prev;
            let slot = arena.slot(target)?;
            self.next = slot.next;
            self.current = target;
            self.prev = slot.prev;
        }
        Ok(())
    }

    /// Returns the item referenced by this cursor, or `None` if at `end()`.
    pub fn get<T>(self, arena: &VlcListArena<T>) -> Option<&T> {
        arena.get(self.current)
    }

    /// Returns a mutable reference to the item referenced by this cursor.
    pub fn get_mut<T>(self, arena: &mut VlcListArena<T>) -> Option<&mut T> {
        arena.get_mut(self.current)
    }
}

/// Immutable view over a `vlc_list`, mirroring `vlc::const_list<T>`.
pub struct ConstListView<'a, T> {
    arena: &'a VlcListArena<T>,
    head: NodeId,
    reversed: bool,
}

impl<'a, T> Copy for ConstListView<'a, T> {}

impl<'a, T> Clone for ConstListView<'a, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<'a, T: fmt::Debug> fmt::Debug for ConstListView<'a, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConstListView")
            .field("head", &self.head)
            .field("reversed", &self.reversed)
            .field("empty", &self.empty())
            .finish()
    }
}

impl<'a, T> PartialEq for ConstListView<'a, T> {
    fn eq(&self, other: &Self) -> bool {
        self.arena.nodes_equal(self.head, other.head)
    }
}

impl<'a, T> ConstListView<'a, T> {
    /// Creates an immutable list view (`vlc::const_list`).
    pub fn new(arena: &'a VlcListArena<T>, head: NodeId) -> Self {
        Self {
            arena,
            head,
            reversed: false,
        }
    }

    /// Returns a reversed view (`as_reverse()`).
    pub fn as_reverse(&self) -> Self {
        Self {
            arena: self.arena,
            head: self.head,
            reversed: !self.reversed,
        }
    }

    /// Returns `true` if the underlying list is empty.
    pub fn empty(&self) -> bool {
        self.arena.vlc_list_is_empty(self.head)
    }

    /// Returns a cursor to the first element in view order (`begin()` / `cbegin()`).
    pub fn begin(&self) -> ListCursor {
        let mut c = self.end();
        let _ = c.advance(self.arena);
        c
    }

    /// Returns a sentinel end cursor in view order (`end()` / `cend()`).
    pub fn end(&self) -> ListCursor {
        ListCursor::at_sentinel(self.arena, self.head, self.reversed)
    }

    /// Alias for [`Self::begin`] matching C++ `cbegin()`.
    pub fn cbegin(&self) -> ListCursor {
        self.begin()
    }

    /// Alias for [`Self::end`] matching C++ `cend()`.
    pub fn cend(&self) -> ListCursor {
        self.end()
    }

    /// Returns a cursor to the first element in reverse-of-view order (`rbegin()`).
    pub fn rbegin(&self) -> ListCursor {
        let mut c = self.rend();
        let _ = c.advance(self.arena);
        c
    }

    /// Returns a sentinel end cursor in reverse-of-view order (`rend()`).
    pub fn rend(&self) -> ListCursor {
        ListCursor::at_sentinel(self.arena, self.head, !self.reversed)
    }

    /// Alias for [`Self::rbegin`] matching C++ `crbegin()`.
    pub fn crbegin(&self) -> ListCursor {
        self.rbegin()
    }

    /// Alias for [`Self::rend`] matching C++ `crend()`.
    pub fn crend(&self) -> ListCursor {
        self.rend()
    }

    /// Dereferences a cursor into an immutable item reference.
    pub fn get(&self, cursor: ListCursor) -> Option<&'a T> {
        cursor.get(self.arena)
    }

    /// Returns an immutable Rust iterator over the elements in view order.
    pub fn iter(&self) -> ConstIter<'a, T> {
        ConstIter {
            arena: self.arena,
            cursor: self.begin(),
            end: self.end(),
        }
    }
}

impl<'a, T> IntoIterator for ConstListView<'a, T> {
    type Item = &'a T;
    type IntoIter = ConstIter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Standard Rust iterator yielding immutable references from a [`ConstListView`].
pub struct ConstIter<'a, T> {
    arena: &'a VlcListArena<T>,
    cursor: ListCursor,
    end: ListCursor,
}

impl<'a, T> Iterator for ConstIter<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<Self::Item> {
        if self.cursor == self.end {
            return None;
        }
        let item = self.cursor.get(self.arena);
        let _ = self.cursor.advance(self.arena);
        item
    }
}

/// Mutable view over a `vlc_list`, mirroring `vlc::list<T>`.
#[derive(Debug)]
pub struct ListView<'a, T> {
    arena: &'a mut VlcListArena<T>,
    head: NodeId,
    reversed: bool,
}

impl<'a, T> PartialEq for ListView<'a, T> {
    fn eq(&self, other: &Self) -> bool {
        self.arena.nodes_equal(self.head, other.head)
    }
}

impl<'a, T> ListView<'a, T> {
    /// Creates a mutable list view (`vlc::list`).
    pub fn new(arena: &'a mut VlcListArena<T>, head: NodeId) -> Self {
        Self {
            arena,
            head,
            reversed: false,
        }
    }

    /// Returns a reborrowed reversed mutable view (`as_reverse()`).
    pub fn as_reverse(&mut self) -> ListView<'_, T> {
        ListView {
            arena: self.arena,
            head: self.head,
            reversed: !self.reversed,
        }
    }

    /// Borrows this view as an immutable [`ConstListView`].
    pub fn as_const(&self) -> ConstListView<'_, T> {
        ConstListView {
            arena: self.arena,
            head: self.head,
            reversed: self.reversed,
        }
    }

    /// Provides read access to the underlying [`VlcListArena`].
    pub fn arena(&self) -> &VlcListArena<T> {
        self.arena
    }

    /// Provides mutable access to the underlying [`VlcListArena`].
    pub fn arena_mut(&mut self) -> &mut VlcListArena<T> {
        self.arena
    }

    /// Returns `true` if the underlying list is empty.
    pub fn empty(&self) -> bool {
        self.arena.vlc_list_is_empty(self.head)
    }

    /// Returns a cursor to the first element in view order (`begin()`).
    pub fn begin(&self) -> ListCursor {
        self.as_const().begin()
    }

    /// Returns a sentinel end cursor in view order (`end()`).
    pub fn end(&self) -> ListCursor {
        self.as_const().end()
    }

    /// Alias for [`Self::begin`] matching C++ `cbegin()`.
    pub fn cbegin(&self) -> ListCursor {
        self.begin()
    }

    /// Alias for [`Self::end`] matching C++ `cend()`.
    pub fn cend(&self) -> ListCursor {
        self.end()
    }

    /// Returns a cursor to the first element in reverse-of-view order (`rbegin()`).
    pub fn rbegin(&self) -> ListCursor {
        self.as_const().rbegin()
    }

    /// Returns a sentinel end cursor in reverse-of-view order (`rend()`).
    pub fn rend(&self) -> ListCursor {
        self.as_const().rend()
    }

    /// Alias for [`Self::rbegin`] matching C++ `crbegin()`.
    pub fn crbegin(&self) -> ListCursor {
        self.rbegin()
    }

    /// Alias for [`Self::rend`] matching C++ `crend()`.
    pub fn crend(&self) -> ListCursor {
        self.rend()
    }

    /// Prepends `node` to the front of the list (`push_front`).
    pub fn push_front(&mut self, node: NodeId) -> VlcResult<()> {
        self.arena.vlc_list_prepend(node, self.head)
    }

    /// Appends `node` to the back of the list (`push_back`).
    pub fn push_back(&mut self, node: NodeId) -> VlcResult<()> {
        self.arena.vlc_list_append(node, self.head)
    }

    /// Unlinks the element at `cursor` and returns `cursor`, mirroring `vlc::list::erase`.
    pub fn erase(&mut self, cursor: ListCursor) -> VlcResult<ListCursor> {
        self.arena.vlc_list_remove(cursor.node_id())?;
        Ok(cursor)
    }

    /// Dereferences `cursor` immutably.
    pub fn get(&self, cursor: ListCursor) -> Option<&T> {
        cursor.get(self.arena)
    }

    /// Dereferences `cursor` mutably.
    pub fn get_mut(&mut self, cursor: ListCursor) -> Option<&mut T> {
        cursor.get_mut(self.arena)
    }

    /// Advances `cursor` by one step in its direction.
    pub fn advance(&self, cursor: &mut ListCursor) -> VlcResult<()> {
        cursor.advance(self.arena)
    }

    /// Moves `cursor` backward by one step in its direction.
    pub fn retreat(&self, cursor: &mut ListCursor) -> VlcResult<()> {
        cursor.retreat(self.arena)
    }

    /// Iterates over elements in view order, allowing safe removal of the current
    /// element inside `f` (mirroring range-for over `vlc::from(list)`).
    pub fn for_each_mut<F>(&mut self, mut f: F) -> VlcResult<()>
    where
        F: FnMut(&mut VlcListArena<T>, NodeId) -> VlcResult<()>,
    {
        let mut it = self.begin();
        let end = self.end();
        while it != end {
            let current = it.node_id();
            f(self.arena, current)?;
            it.advance(self.arena)?;
        }
        Ok(())
    }
}

/// Constructs a mutable [`ListView`] from a mutable arena and list head,
/// mirroring `vlc::from(vlc_list&, ...)`.
pub fn from_mut<T>(arena: &mut VlcListArena<T>, head: NodeId) -> ListView<'_, T> {
    ListView::new(arena, head)
}

/// Constructs an immutable [`ConstListView`] from a shared arena and list head,
/// mirroring `vlc::from(const vlc_list&, ...)`.
pub fn from_ref<T>(arena: &VlcListArena<T>, head: NodeId) -> ConstListView<'_, T> {
    ConstListView::new(arena, head)
}

fn check(cond: bool, msg: &str) -> VlcResult<()> {
    if cond {
        Ok(())
    } else {
        Err(VlcError::Generic(msg.into()))
    }
}

/// Executes all 10 test scenarios from `src/test/list_cpp.cpp` (`main()`).
pub fn run_list_cpp_tests() -> VlcResult<()> {
    // 1. Empty list invariants
    {
        let mut o = TestList::new();
        let l = o.as_list();
        check(l.begin() == l.end(), "empty begin == end")?;
        check(l.cbegin() == l.cend(), "empty cbegin == cend")?;
        check(l.rbegin() == l.rend(), "empty rbegin == rend")?;
        check(l.crbegin() == l.crend(), "empty crbegin == crend")?;
        check(l.empty(), "empty list should report empty()")?;
    }

    // 2. Append 1 and 2 items; check forward and reverse endpoints
    {
        let mut o = TestList::new();
        let t1 = o.new_item(5);
        o.append(t1)?;

        {
            let l = o.as_list();
            check(l.begin() != l.end(), "1-item begin != end")?;
            check(l.cbegin() != l.cend(), "1-item cbegin != cend")?;
            check(l.rbegin() != l.rend(), "1-item rbegin != rend")?;
            check(l.crbegin() != l.crend(), "1-item crbegin != crend")?;

            check(l.get(l.begin()).map(|v| v.index) == Some(5), "begin == 5")?;
            check(l.get(l.rbegin()).map(|v| v.index) == Some(5), "rbegin == 5")?;
            check(l.get(l.cbegin()).map(|v| v.index) == Some(5), "cbegin == 5")?;
            check(l.get(l.crbegin()).map(|v| v.index) == Some(5), "crbegin == 5")?;
        }

        let t2 = o.new_item(10);
        o.append(t2)?;

        let mut l = o.as_list();
        check(l.get(l.begin()).map(|v| v.index) == Some(5), "2-item begin == 5")?;
        check(l.get(l.cbegin()).map(|v| v.index) == Some(5), "2-item cbegin == 5")?;
        check(l.get(l.rbegin()).map(|v| v.index) == Some(10), "2-item rbegin == 10")?;
        check(l.get(l.crbegin()).map(|v| v.index) == Some(10), "2-item crbegin == 10")?;

        let lr = l.as_reverse();
        check(lr.get(lr.begin()).map(|v| v.index) == Some(10), "rev begin == 10")?;
        check(lr.get(lr.cbegin()).map(|v| v.index) == Some(10), "rev cbegin == 10")?;
        check(lr.get(lr.rbegin()).map(|v| v.index) == Some(5), "rev rbegin == 5")?;
        check(lr.get(lr.crbegin()).map(|v| v.index) == Some(5), "rev crbegin == 5")?;
    }

    // 3. Const variant check
    {
        let l = TestList::new();
        let t: ConstListView<'_, Item> = from_ref(&l.arena, l.head);
        check(t.empty(), "const empty list")?;
    }

    // 4. Mutable forward, const forward, const reverse, mutable reverse iteration
    {
        let mut l = TestList::new();
        let t1 = l.new_item(0);
        let t2 = l.new_item(0);
        l.append(t1)?;
        l.append(t2)?;

        // Mutable forward
        {
            let mut i = 1;
            let mut lw = from_mut(&mut l.arena, l.head);
            lw.for_each_mut(|arena, node| {
                let item = arena
                    .get_mut(node)
                    .ok_or_else(|| VlcError::Generic("missing item".into()))?;
                item.index = i;
                i += 1;
                Ok(())
            })?;
            check(l.arena.get(t1).map(|v| v.index) == Some(1), "t1.index == 1")?;
            check(l.arena.get(t2).map(|v| v.index) == Some(2), "t2.index == 2")?;
        }

        // Const forward
        {
            let mut i = 1;
            let lc = &l;
            for t in from_ref(&lc.arena, lc.head) {
                check(t.index == i, "const forward index match")?;
                i += 1;
            }
            check(i == 3, "const forward count == 2")?;
        }

        // Const reverse
        {
            let mut i = 2;
            let lc = &l;
            for t in from_ref(&lc.arena, lc.head).as_reverse() {
                check(t.index == i, "const reverse index match")?;
                i -= 1;
            }
            check(i == 0, "const reverse count == 2")?;
        }

        // Mutable reverse
        {
            let mut i = 2;
            let mut lw = from_mut(&mut l.arena, l.head);
            lw.as_reverse().for_each_mut(|arena, node| {
                let idx = arena
                    .get(node)
                    .ok_or_else(|| VlcError::Generic("missing item".into()))?
                    .index;
                check(idx == i, "mutable reverse index match")?;
                i -= 1;
                Ok(())
            })?;
            check(i == 0, "mutable reverse count == 2")?;
        }
    }

    // 5. Removal of current item during forward iteration
    {
        let mut l = TestList::new();
        let t1 = l.new_item(1);
        let t2 = l.new_item(2);
        l.append(t1)?;
        l.append(t2)?;

        let mut index = 0;
        from_mut(&mut l.arena, l.head).for_each_mut(|arena, node| {
            let idx = arena
                .get(node)
                .ok_or_else(|| VlcError::Generic("missing item".into()))?
                .index;
            if idx == 1 {
                arena.vlc_list_remove(node)?;
            } else {
                index = idx;
            }
            Ok(())
        })?;
        check(index == 2, "remaining index after forward remove == 2")?;
        check(l.arena.vlc_list_is_first(t2, l.head), "t2 is first")?;
        check(l.arena.vlc_list_is_last(t2, l.head), "t2 is last")?;
    }

    // 6. Removal of current item during reverse iteration
    {
        let mut l = TestList::new();
        let t1 = l.new_item(1);
        let t2 = l.new_item(2);
        l.append(t1)?;
        l.append(t2)?;

        let mut index = 0;
        from_mut(&mut l.arena, l.head)
            .as_reverse()
            .for_each_mut(|arena, node| {
                let idx = arena
                    .get(node)
                    .ok_or_else(|| VlcError::Generic("missing item".into()))?
                    .index;
                if idx == 2 {
                    arena.vlc_list_remove(node)?;
                } else {
                    index = idx;
                }
                Ok(())
            })?;
        check(index == 1, "remaining index after reverse remove == 1")?;
        check(l.arena.vlc_list_is_first(t1, l.head), "t1 is first")?;
        check(l.arena.vlc_list_is_last(t1, l.head), "t1 is last")?;
    }

    // 7. Manual cursor ++it / --it after removing current item
    {
        let mut l = TestList::new();
        let t1 = l.new_item(1);
        let t2 = l.new_item(2);
        l.append(t1)?;
        l.append(t2)?;

        let mut list = from_mut(&mut l.arena, l.head);
        let mut it = list.begin();
        check(list.get(it).map(|v| v.index) == Some(1), "cursor at t1")?;

        let node = it.node_id();
        list.arena_mut().vlc_list_remove(node)?;
        list.advance(&mut it)?;
        check(it != list.end(), "it != end after advance")?;
        check(it == list.begin(), "it == begin after advance")?;
        check(list.get(it).map(|v| v.index) == Some(2), "cursor at t2")?;
        list.retreat(&mut it)?;
        check(it == list.end(), "it == end after retreat")?;
    }

    // 8. push_front + forward iteration + erase(it)
    {
        let mut l = TestList::new();
        let t1 = l.new_item(1);
        let t2 = l.new_item(2);
        let t3 = l.new_item(3);
        let mut lw = from_mut(&mut l.arena, l.head);
        lw.push_front(t1)?;
        lw.push_front(t2)?;
        lw.push_front(t3)?;

        let mut i = 3;
        for t in lw.as_const() {
            check(t.index == i, "push_front forward order")?;
            i -= 1;
        }
        check(i == 0, "push_front forward count")?;

        let mut it = lw.begin();
        lw.advance(&mut it)?;
        check(lw.get(it).map(|v| v.index) == Some(2), "erasing 2")?;
        lw.erase(it)?;

        let mut next = lw.begin();
        lw.advance(&mut next)?;
        check(lw.get(next).map(|v| v.index) == Some(1), "after erase, second is 1")?;
    }

    // 9. push_front + reverse iteration + erase(it)
    {
        let mut l = TestList::new();
        let t1 = l.new_item(1);
        let t2 = l.new_item(2);
        let t3 = l.new_item(3);
        let mut lw = from_mut(&mut l.arena, l.head);
        lw.push_front(t1)?;
        lw.push_front(t2)?;
        lw.push_front(t3)?;

        let mut i = 1;
        for t in lw.as_const().as_reverse() {
            check(t.index == i, "push_front reverse order")?;
            i += 1;
        }
        check(i == 4, "push_front reverse count")?;

        let mut it = lw.begin();
        lw.advance(&mut it)?;
        check(lw.get(it).map(|v| v.index) == Some(2), "erasing 2")?;
        lw.erase(it)?;

        let mut next = lw.begin();
        lw.advance(&mut next)?;
        check(lw.get(next).map(|v| v.index) == Some(1), "after erase, second is 1")?;
    }

    // 10. Erasing via reverse view's begin() and rbegin()
    {
        let mut l = TestList::new();
        let t1 = l.new_item(1);
        let t2 = l.new_item(2);
        let t3 = l.new_item(3);
        {
            let mut lw = from_mut(&mut l.arena, l.head);
            lw.push_front(t1)?;
            lw.push_front(t2)?;
            lw.push_front(t3)?;
        }

        let lr_begin = from_ref(&l.arena, l.head).as_reverse().begin();
        {
            let mut lw = from_mut(&mut l.arena, l.head);
            let removed = lw.erase(lr_begin)?;
            check(
                lw.get(removed).map(|v| v.index) == Some(1),
                "removed lr.begin() == 1",
            )?;
        }
        let lr = from_ref(&l.arena, l.head).as_reverse();
        check(
            lr.get(lr.begin()).map(|v| v.index) == Some(2),
            "new lr.begin() == 2",
        )?;

        let lr_rbegin = from_ref(&l.arena, l.head).as_reverse().rbegin();
        {
            let mut lw = from_mut(&mut l.arena, l.head);
            let removed = lw.erase(lr_rbegin)?;
            check(
                lw.get(removed).map(|v| v.index) == Some(3),
                "removed lr.rbegin() == 3",
            )?;
        }
        let lr = from_ref(&l.arena, l.head).as_reverse();
        check(
            lr.get(lr.rbegin()).map(|v| v.index) == Some(2),
            "new lr.rbegin() == 2",
        )?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_and_append_forward_reverse_endpoints() {
        let mut o = TestList::new();
        {
            let l = o.as_list();
            assert_eq!(l.begin(), l.end());
            assert_eq!(l.cbegin(), l.cend());
            assert_eq!(l.rbegin(), l.rend());
            assert_eq!(l.crbegin(), l.crend());
            assert!(l.empty());
        }

        let t1 = o.new_item(5);
        o.append(t1).unwrap();
        {
            let l = o.as_list();
            assert_ne!(l.begin(), l.end());
            assert_eq!(l.get(l.begin()).unwrap().index, 5);
            assert_eq!(l.get(l.rbegin()).unwrap().index, 5);
            assert_eq!(l.get(l.cbegin()).unwrap().index, 5);
            assert_eq!(l.get(l.crbegin()).unwrap().index, 5);
        }

        let t2 = o.new_item(10);
        o.append(t2).unwrap();
        let mut l = o.as_list();
        assert_eq!(l.get(l.begin()).unwrap().index, 5);
        assert_eq!(l.get(l.rbegin()).unwrap().index, 10);

        let lr = l.as_reverse();
        assert_eq!(lr.get(lr.begin()).unwrap().index, 10);
        assert_eq!(lr.get(lr.cbegin()).unwrap().index, 10);
        assert_eq!(lr.get(lr.rbegin()).unwrap().index, 5);
        assert_eq!(lr.get(lr.crbegin()).unwrap().index, 5);
    }

    #[test]
    fn test_const_and_mutable_forward_reverse_iteration() {
        let mut l = TestList::new();
        let t1 = l.new_item(0);
        let t2 = l.new_item(0);
        l.append(t1).unwrap();
        l.append(t2).unwrap();

        let mut i = 1;
        from_mut(&mut l.arena, l.head)
            .for_each_mut(|arena, node| {
                arena.get_mut(node).unwrap().index = i;
                i += 1;
                Ok(())
            })
            .unwrap();
        assert_eq!(l.arena.get(t1).unwrap().index, 1);
        assert_eq!(l.arena.get(t2).unwrap().index, 2);

        let forward: Vec<i32> = l.as_const_list().iter().map(|it| it.index).collect();
        let reverse: Vec<i32> = l
            .as_const_list()
            .as_reverse()
            .iter()
            .map(|it| it.index)
            .collect();
        assert_eq!(forward, vec![1, 2]);
        assert_eq!(reverse, vec![2, 1]);
    }

    #[test]
    fn test_safe_removal_during_iteration_and_cursor_stepping() {
        let mut l = TestList::new();
        let t1 = l.new_item(1);
        let t2 = l.new_item(2);
        l.append(t1).unwrap();
        l.append(t2).unwrap();

        let mut list = from_mut(&mut l.arena, l.head);
        let mut it = list.begin();
        assert_eq!(list.get(it).unwrap().index, 1);

        list.arena_mut().vlc_list_remove(it.node_id()).unwrap();
        list.advance(&mut it).unwrap();
        assert_ne!(it, list.end());
        assert_eq!(it, list.begin());
        assert_eq!(list.get(it).unwrap().index, 2);
        list.retreat(&mut it).unwrap();
        assert_eq!(it, list.end());
    }

    #[test]
    fn test_push_front_erase_and_replace_edge_cases() {
        let mut l = TestList::new();
        let t1 = l.new_item(1);
        let t2 = l.new_item(2);
        let t3 = l.new_item(3);
        {
            let mut lw = from_mut(&mut l.arena, l.head);
            lw.push_front(t1).unwrap();
            lw.push_front(t2).unwrap();
            lw.push_front(t3).unwrap();
        }
        let rev_vals: Vec<i32> = l
            .as_const_list()
            .as_reverse()
            .iter()
            .map(|x| x.index)
            .collect();
        assert_eq!(rev_vals, vec![1, 2, 3]);

        // Replace middle node t2 with t4 (index 42).
        let t4 = l.new_item(42);
        l.arena.vlc_list_replace(t2, t4).unwrap();
        let fwd_vals: Vec<i32> = l.as_const_list().iter().map(|x| x.index).collect();
        assert_eq!(fwd_vals, vec![3, 42, 1]);

        // Removing the sentinel head or invalid id must fail cleanly.
        assert!(l.arena.vlc_list_remove(l.head).is_err());
        assert!(l.arena.vlc_list_remove(NodeId(999)).is_err());
    }

    #[test]
    fn test_full_cpp_list_suite() {
        assert_eq!(run_list_cpp_tests(), Ok(()));
    }
}
