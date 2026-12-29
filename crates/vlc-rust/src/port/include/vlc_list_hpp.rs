//! Pure-Rust port of `videolan/vlc` `include/vlc_list.hpp` (`vlc::list` wrappers).
//!
//! Upstream file: `include/vlc_list.hpp` (~461 LOC)
//! Upstream copyright: Copyright (C) 2024 Videolabs
//! Upstream authors: Alexandre Janniaux <ajanni@videolabs.io>, Pierre Lamot <pierre@videolabs.io>
//! License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//! GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! This module provides safe, zero-`unsafe` pure-Rust equivalents of the C++
//! intrusive doubly-linked list wrappers in `vlc_list.hpp`:
//! - `VlcListNode` and node equality (`operator==` / `operator!=`)
//! - `NodeMember<T>` (safe equivalent of `vlc_list NodeType::*`)
//! - `VlcList<T>` (safe sentinel-headed doubly-linked list container)
//! - `ListIteratorBase<T>`, `ListIterator<T>`, `ListConstIterator<T>`
//! - `ListReverseIterator<T>`
//! - `ConstList<'a, T>`, `List<'a, T>`, `ReverseConstList<'a, T>`, `ReverseList<'a, T>`
//! - `from` / `from_const` helpers mirroring `vlc::from`

use std::fmt;
use std::iter::FusedIterator;

use crate::prelude::*;

/// Sentinel slot ID representing the circular list head (`&list` in C `vlc_list`).
pub const VLC_LIST_HEAD_ID: usize = 0;

/// Doubly-linked list node (`struct vlc_list` in `vlc_list.h` / `vlc_list.hpp`).
///
/// Embedded inside list elements and used as the circular sentinel head of a
/// [`VlcList`]. Equality compares `prev` and `next` links directly, matching
/// `vlc::operator==(const ::vlc_list&, const ::vlc_list&)`.
#[derive(Debug, Copy, Clone, Eq)]
pub struct VlcListNode {
    /// Slot ID of the preceding node (`VLC_LIST_HEAD_ID` when first or empty head).
    pub prev: usize,
    /// Slot ID of the following node (`VLC_LIST_HEAD_ID` when last or empty head).
    pub next: usize,
}

impl Default for VlcListNode {
    fn default() -> Self {
        Self::detached()
    }
}

impl PartialEq for VlcListNode {
    /// Compares two list nodes by their `prev` and `next` links, matching
    /// `vlc::operator==(const ::vlc_list& a, const ::vlc_list& b)`.
    fn eq(&self, other: &Self) -> bool {
        self.prev == other.prev && self.next == other.next
    }
}

impl VlcListNode {
    /// Creates a `VlcListNode` with explicit `prev` and `next` slot IDs.
    pub const fn new(prev: usize, next: usize) -> Self {
        Self { prev, next }
    }

    /// Creates an initialized empty circular list head (`VLC_LIST_INITIALIZER`).
    pub const fn head_init() -> Self {
        Self {
            prev: VLC_LIST_HEAD_ID,
            next: VLC_LIST_HEAD_ID,
        }
    }

    /// Creates a detached node not linked into any list.
    pub const fn detached() -> Self {
        Self {
            prev: VLC_LIST_HEAD_ID,
            next: VLC_LIST_HEAD_ID,
        }
    }

    /// Returns `true` if this head node represents an empty circular list.
    pub const fn is_empty_head(&self) -> bool {
        self.next == VLC_LIST_HEAD_ID
    }
}

/// Free-function equivalent of `vlc::operator==(const ::vlc_list&, const ::vlc_list&)`.
pub fn vlc_list_node_eq(a: &VlcListNode, b: &VlcListNode) -> bool {
    a == b
}

/// Free-function equivalent of `vlc::operator!=(const ::vlc_list&, const ::vlc_list&)`.
pub fn vlc_list_node_ne(a: &VlcListNode, b: &VlcListNode) -> bool {
    a != b
}

/// Trait for element types with a canonical embedded [`VlcListNode`] field.
pub trait HasVlcListNode {
    /// Returns an immutable reference to the embedded list node.
    fn list_node(&self) -> &VlcListNode;
    /// Returns a mutable reference to the embedded list node.
    fn list_node_mut(&mut self) -> &mut VlcListNode;
}

/// Safe member-pointer descriptor mirroring C++ `vlc_list NodeType::*`.
///
/// Projects from a user element type `T` to its embedded [`VlcListNode`]
/// field without pointer arithmetic or `unsafe` code.
pub struct NodeMember<T> {
    get: fn(&T) -> &VlcListNode,
    get_mut: fn(&mut T) -> &mut VlcListNode,
}

impl<T> Copy for NodeMember<T> {}

impl<T> Clone for NodeMember<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> fmt::Debug for NodeMember<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NodeMember").finish_non_exhaustive()
    }
}

impl<T> NodeMember<T> {
    /// Creates a `NodeMember` from immutable and mutable field-projection functions.
    pub const fn new(
        get: fn(&T) -> &VlcListNode,
        get_mut: fn(&mut T) -> &mut VlcListNode,
    ) -> Self {
        Self { get, get_mut }
    }

    /// Creates a `NodeMember` for any type implementing [`HasVlcListNode`].
    pub const fn of() -> Self
    where
        T: HasVlcListNode,
    {
        Self {
            get: T::list_node,
            get_mut: T::list_node_mut,
        }
    }

    /// Accesses the embedded [`VlcListNode`] of `item`.
    pub fn get<'a>(&self, item: &'a T) -> &'a VlcListNode {
        (self.get)(item)
    }

    /// Mutably accesses the embedded [`VlcListNode`] of `item`.
    pub fn get_mut<'a>(&self, item: &'a mut T) -> &'a mut VlcListNode {
        (self.get_mut)(item)
    }
}

/// Safe backing storage for a circular doubly-linked `vlc_list` of `T`.
///
/// Holds the sentinel `head` node (at [`VLC_LIST_HEAD_ID`]) and owns all
/// linked elements so they can be traversed, mutated, and erased safely
/// through [`List`] and [`ConstList`] wrappers.
#[derive(Debug, Clone)]
pub struct VlcList<T> {
    head: VlcListNode,
    entries: Vec<Option<T>>,
    free_ids: Vec<usize>,
    len: usize,
}

impl<T> Default for VlcList<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> VlcList<T> {
    /// Creates and initializes an empty `VlcList` (`vlc_list_init`).
    pub fn new() -> Self {
        Self {
            head: VlcListNode::head_init(),
            entries: Vec::new(),
            free_ids: Vec::new(),
            len: 0,
        }
    }

    /// Resets the list to empty (`vlc_list_init`), dropping any stored items.
    pub fn init(&mut self) {
        self.head = VlcListNode::head_init();
        self.entries.clear();
        self.free_ids.clear();
        self.len = 0;
    }

    /// Returns a reference to the sentinel head [`VlcListNode`].
    pub fn head(&self) -> &VlcListNode {
        &self.head
    }

    /// Returns `true` if the list contains no elements (`vlc_list_is_empty`).
    pub fn is_empty(&self) -> bool {
        self.head.is_empty_head()
    }

    /// Returns the number of elements currently linked in the list.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Returns the slot ID of the first element, or `None` if empty.
    pub fn first_id(&self) -> Option<usize> {
        if self.is_empty() {
            None
        } else {
            Some(self.head.next)
        }
    }

    /// Returns the slot ID of the last element, or `None` if empty.
    pub fn last_id(&self) -> Option<usize> {
        if self.is_empty() {
            None
        } else {
            Some(self.head.prev)
        }
    }

    /// Returns an immutable reference to the element at `id` (`None` for head or removed slot).
    pub fn get(&self, id: usize) -> Option<&T> {
        if id == VLC_LIST_HEAD_ID {
            None
        } else {
            self.entries.get(id - 1).and_then(|slot| slot.as_ref())
        }
    }

    /// Returns a mutable reference to the element at `id` (`None` for head or removed slot).
    pub fn get_mut(&mut self, id: usize) -> Option<&mut T> {
        if id == VLC_LIST_HEAD_ID {
            None
        } else {
            self.entries.get_mut(id - 1).and_then(|slot| slot.as_mut())
        }
    }

    /// Returns a reference to the first element, or `None` if empty.
    pub fn first(&self) -> Option<&T> {
        self.first_id().and_then(|id| self.get(id))
    }

    /// Returns a reference to the last element, or `None` if empty.
    pub fn last(&self) -> Option<&T> {
        self.last_id().and_then(|id| self.get(id))
    }

    /// Returns a mutable reference to the first element, or `None` if empty.
    pub fn first_mut(&mut self) -> Option<&mut T> {
        self.first_id().and_then(|id| self.get_mut(id))
    }

    /// Returns a mutable reference to the last element, or `None` if empty.
    pub fn last_mut(&mut self) -> Option<&mut T> {
        self.last_id().and_then(|id| self.get_mut(id))
    }

    /// Reads the [`VlcListNode`] at `id` (`head` for `VLC_LIST_HEAD_ID`, or the item's node).
    pub fn node_at(&self, id: usize, node_ptr: NodeMember<T>) -> VlcListNode {
        if id == VLC_LIST_HEAD_ID {
            self.head
        } else {
            self.get(id)
                .map(|item| *node_ptr.get(item))
                .unwrap_or_else(VlcListNode::detached)
        }
    }

    /// Returns `true` if `id` is the first element in the list (`vlc_list_is_first`).
    pub fn is_first(&self, id: usize, node_ptr: NodeMember<T>) -> bool {
        id != VLC_LIST_HEAD_ID
            && self.get(id).is_some()
            && self.node_at(id, node_ptr).prev == VLC_LIST_HEAD_ID
    }

    /// Returns `true` if `id` is the last element in the list (`vlc_list_is_last`).
    pub fn is_last(&self, id: usize, node_ptr: NodeMember<T>) -> bool {
        id != VLC_LIST_HEAD_ID
            && self.get(id).is_some()
            && self.node_at(id, node_ptr).next == VLC_LIST_HEAD_ID
    }

    /// Prepends `item` to the front of the list (`vlc_list_prepend`), returning its slot ID.
    pub fn push_front(&mut self, item: T, node_ptr: NodeMember<T>) -> usize {
        let next_id = self.head.next;
        self.insert_between(item, VLC_LIST_HEAD_ID, next_id, node_ptr)
    }

    /// Appends `item` to the back of the list (`vlc_list_append`), returning its slot ID.
    pub fn push_back(&mut self, item: T, node_ptr: NodeMember<T>) -> usize {
        let prev_id = self.head.prev;
        self.insert_between(item, prev_id, VLC_LIST_HEAD_ID, node_ptr)
    }

    /// Removes the element at `id` from the list (`vlc_list_remove`) and returns it.
    pub fn remove(&mut self, id: usize, node_ptr: NodeMember<T>) -> Option<T> {
        if id == VLC_LIST_HEAD_ID {
            return None;
        }
        let slot_idx = id - 1;
        let mut item = self.entries.get_mut(slot_idx)?.take()?;
        let links = *node_ptr.get(&item);
        self.set_next(links.prev, links.next, node_ptr);
        self.set_prev(links.next, links.prev, node_ptr);
        *node_ptr.get_mut(&mut item) = VlcListNode::detached();
        self.free_ids.push(id);
        self.len = self.len.saturating_sub(1);
        Some(item)
    }

    /// Replaces the element at `id` with `substitute` (`vlc_list_replace`),
    /// preserving list links and returning the previous item.
    pub fn replace(
        &mut self,
        id: usize,
        mut substitute: T,
        node_ptr: NodeMember<T>,
    ) -> VlcResult<T> {
        if id == VLC_LIST_HEAD_ID {
            return Err(VlcError::InvalidArg("cannot replace list sentinel head".into()));
        }
        let slot_idx = id - 1;
        let slot = self
            .entries
            .get_mut(slot_idx)
            .and_then(|s| s.as_mut())
            .ok_or_else(|| VlcError::NotFound(format!("list node id {id} not present")))?;
        *node_ptr.get_mut(&mut substitute) = *node_ptr.get(slot);
        let mut previous = std::mem::replace(slot, substitute);
        *node_ptr.get_mut(&mut previous) = VlcListNode::detached();
        Ok(previous)
    }

    /// Removes and returns the first element, or `None` if empty.
    pub fn pop_front(&mut self, node_ptr: NodeMember<T>) -> Option<T> {
        let id = self.first_id()?;
        self.remove(id, node_ptr)
    }

    /// Removes and returns the last element, or `None` if empty.
    pub fn pop_back(&mut self, node_ptr: NodeMember<T>) -> Option<T> {
        let id = self.last_id()?;
        self.remove(id, node_ptr)
    }

    /// Verifies circular doubly-linked invariants across every node in the list.
    pub fn check_integrity(&self, node_ptr: NodeMember<T>) -> VlcResult<()> {
        let mut visited = 0usize;
        let mut prev_id = VLC_LIST_HEAD_ID;
        let mut cur_id = self.head.next;

        while cur_id != VLC_LIST_HEAD_ID {
            if visited >= self.len {
                return Err(VlcError::Generic("cycle detected in vlc_list".into()));
            }
            let item = self
                .get(cur_id)
                .ok_or_else(|| VlcError::NotFound(format!("dangling node id {cur_id}")))?;
            let node = node_ptr.get(item);
            if node.prev != prev_id {
                return Err(VlcError::Generic(format!(
                    "broken prev link at id {cur_id}: expected {prev_id}, got {}",
                    node.prev
                )));
            }
            visited += 1;
            prev_id = cur_id;
            cur_id = node.next;
        }

        if self.head.prev != prev_id {
            return Err(VlcError::Generic(format!(
                "broken head.prev link: expected {prev_id}, got {}",
                self.head.prev
            )));
        }
        if visited != self.len {
            return Err(VlcError::Generic(format!(
                "length mismatch: visited {visited}, stored {}",
                self.len
            )));
        }
        Ok(())
    }

    fn insert_between(
        &mut self,
        mut item: T,
        prev_id: usize,
        next_id: usize,
        node_ptr: NodeMember<T>,
    ) -> usize {
        let id = if let Some(reused) = self.free_ids.pop() {
            reused
        } else {
            self.entries.push(None);
            self.entries.len()
        };
        {
            let node = node_ptr.get_mut(&mut item);
            node.prev = prev_id;
            node.next = next_id;
        }
        self.entries[id - 1] = Some(item);
        self.set_next(prev_id, id, node_ptr);
        self.set_prev(next_id, id, node_ptr);
        self.len += 1;
        id
    }

    fn set_next(&mut self, id: usize, next_id: usize, node_ptr: NodeMember<T>) {
        if id == VLC_LIST_HEAD_ID {
            self.head.next = next_id;
        } else if let Some(Some(item)) = self.entries.get_mut(id - 1) {
            node_ptr.get_mut(item).next = next_id;
        }
    }

    fn set_prev(&mut self, id: usize, prev_id: usize, node_ptr: NodeMember<T>) {
        if id == VLC_LIST_HEAD_ID {
            self.head.prev = prev_id;
        } else if let Some(Some(item)) = self.entries.get_mut(id - 1) {
            node_ptr.get_mut(item).prev = prev_id;
        }
    }
}

/// Forward bidirectional cursor over a [`VlcList`] (`vlc::list_iterator_base`).
///
/// Caches `current`, `next`, and `prev` slot IDs so erasing the current item
/// does not invalidate subsequent `advance` calls.
pub struct ListIteratorBase<T> {
    current: usize,
    next: usize,
    prev: usize,
    node_ptr: NodeMember<T>,
}

impl<T> Copy for ListIteratorBase<T> {}

impl<T> Clone for ListIteratorBase<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> fmt::Debug for ListIteratorBase<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ListIteratorBase")
            .field("current", &self.current)
            .field("next", &self.next)
            .field("prev", &self.prev)
            .finish()
    }
}

impl<T> PartialEq for ListIteratorBase<T> {
    /// Compares two iterators by their current node (`a._current == b._current`).
    fn eq(&self, other: &Self) -> bool {
        self.current == other.current
    }
}

impl<T> Eq for ListIteratorBase<T> {}

impl<T> ListIteratorBase<T> {
    /// Constructs an iterator positioned at the sentinel head (`end()`).
    pub fn new(list: &VlcList<T>, node_ptr: NodeMember<T>) -> Self {
        Self {
            current: VLC_LIST_HEAD_ID,
            next: list.head.next,
            prev: list.head.prev,
            node_ptr,
        }
    }

    /// Constructs an iterator positioned at a specific node slot ID.
    pub fn at(list: &VlcList<T>, id: usize, node_ptr: NodeMember<T>) -> Self {
        let node = list.node_at(id, node_ptr);
        Self {
            current: id,
            next: node.next,
            prev: node.prev,
            node_ptr,
        }
    }

    /// Returns the slot ID currently pointed to (`VLC_LIST_HEAD_ID` at `end()`).
    pub const fn current_id(&self) -> usize {
        self.current
    }

    /// Returns the cached next slot ID.
    pub const fn next_id(&self) -> usize {
        self.next
    }

    /// Returns the cached previous slot ID.
    pub const fn prev_id(&self) -> usize {
        self.prev
    }

    /// Returns `true` if the cursor is positioned at the sentinel head (`end()`).
    pub const fn is_end(&self) -> bool {
        self.current == VLC_LIST_HEAD_ID
    }

    /// Dereferences the current element (`operator*` / `operator->`).
    pub fn get<'a>(&self, list: &'a VlcList<T>) -> Option<&'a T> {
        list.get(self.current)
    }

    /// Mutably dereferences the current element.
    pub fn get_mut<'a>(&self, list: &'a mut VlcList<T>) -> Option<&'a mut T> {
        list.get_mut(self.current)
    }

    /// Advances the cursor one element forward (`operator++()`).
    pub fn advance(&mut self, list: &VlcList<T>) -> &mut Self {
        let target = self.next;
        let target_node = list.node_at(target, self.node_ptr);
        self.prev = target_node.prev;
        self.current = target;
        self.next = target_node.next;
        self
    }

    /// Returns a cursor positioned at the next element (`operator++(int)`).
    pub fn peek_next(&self, list: &VlcList<T>) -> Self {
        Self::at(list, self.next, self.node_ptr)
    }

    /// Moves the cursor one element backward (`operator--()`).
    pub fn retreat(&mut self, list: &VlcList<T>) -> &mut Self {
        let target = self.prev;
        let target_node = list.node_at(target, self.node_ptr);
        self.next = target_node.next;
        self.current = target;
        self.prev = target_node.prev;
        self
    }

    /// Returns a cursor positioned at the previous element (`operator--(int)`).
    pub fn peek_prev(&self, list: &VlcList<T>) -> Self {
        Self::at(list, self.prev, self.node_ptr)
    }
}

/// Mutable iterator cursor alias matching `vlc::list_iterator<NodeType>`.
pub type ListIterator<T> = ListIteratorBase<T>;

/// Const iterator cursor alias matching `vlc::list_const_iterator<NodeType>`.
pub type ListConstIterator<T> = ListIteratorBase<T>;

/// Reverse bidirectional cursor over a [`VlcList`] (`vlc::list_reverse_iterator`).
///
/// Traverses from tail to head (`prev` links), caching neighboring IDs so
/// erasing the current item during reverse iteration remains safe.
pub struct ListReverseIterator<T> {
    current: usize,
    next: usize,
    prev: usize,
    node_ptr: NodeMember<T>,
}

impl<T> Copy for ListReverseIterator<T> {}

impl<T> Clone for ListReverseIterator<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> fmt::Debug for ListReverseIterator<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ListReverseIterator")
            .field("current", &self.current)
            .field("next", &self.next)
            .field("prev", &self.prev)
            .finish()
    }
}

impl<T> PartialEq for ListReverseIterator<T> {
    fn eq(&self, other: &Self) -> bool {
        self.current == other.current
    }
}

impl<T> Eq for ListReverseIterator<T> {}

impl<T> ListReverseIterator<T> {
    /// Constructs a reverse iterator positioned at the sentinel head (`rend()`).
    pub fn new(list: &VlcList<T>, node_ptr: NodeMember<T>) -> Self {
        Self {
            current: VLC_LIST_HEAD_ID,
            next: list.head.prev,
            prev: list.head.next,
            node_ptr,
        }
    }

    /// Returns the slot ID currently pointed to (`VLC_LIST_HEAD_ID` at `rend()`).
    pub const fn current_id(&self) -> usize {
        self.current
    }

    /// Returns the cached next slot ID in reverse order.
    pub const fn next_id(&self) -> usize {
        self.next
    }

    /// Returns the cached previous slot ID in reverse order.
    pub const fn prev_id(&self) -> usize {
        self.prev
    }

    /// Returns `true` if positioned at the sentinel head (`rend()`).
    pub const fn is_end(&self) -> bool {
        self.current == VLC_LIST_HEAD_ID
    }

    /// Dereferences the current element.
    pub fn get<'a>(&self, list: &'a VlcList<T>) -> Option<&'a T> {
        list.get(self.current)
    }

    /// Mutably dereferences the current element.
    pub fn get_mut<'a>(&self, list: &'a mut VlcList<T>) -> Option<&'a mut T> {
        list.get_mut(self.current)
    }

    /// Advances one element backward through the list (forward in reverse order).
    pub fn advance(&mut self, list: &VlcList<T>) -> &mut Self {
        let target = self.next;
        let target_node = list.node_at(target, self.node_ptr);
        self.prev = target_node.next;
        self.current = target;
        self.next = target_node.prev;
        self
    }

    /// Retreats one element forward through the list (backward in reverse order).
    pub fn retreat(&mut self, list: &VlcList<T>) -> &mut Self {
        let target = self.prev;
        let target_node = list.node_at(target, self.node_ptr);
        self.next = target_node.prev;
        self.current = target;
        self.prev = target_node.next;
        self
    }
}

/// Standard Rust immutable iterator over a [`VlcList`].
pub struct ListIter<'a, T> {
    list: &'a VlcList<T>,
    node_ptr: NodeMember<T>,
    front: usize,
    back: usize,
    remaining: usize,
}

impl<'a, T> ListIter<'a, T> {
    fn new(list: &'a VlcList<T>, node_ptr: NodeMember<T>) -> Self {
        Self {
            list,
            node_ptr,
            front: list.head.next,
            back: list.head.prev,
            remaining: list.len(),
        }
    }
}

impl<'a, T> Iterator for ListIter<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 || self.front == VLC_LIST_HEAD_ID {
            self.remaining = 0;
            return None;
        }
        let id = self.front;
        self.front = self.list.node_at(id, self.node_ptr).next;
        self.remaining -= 1;
        self.list.get(id)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.remaining, Some(self.remaining))
    }
}

impl<'a, T> DoubleEndedIterator for ListIter<'a, T> {
    fn next_back(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 || self.back == VLC_LIST_HEAD_ID {
            self.remaining = 0;
            return None;
        }
        let id = self.back;
        self.back = self.list.node_at(id, self.node_ptr).prev;
        self.remaining -= 1;
        self.list.get(id)
    }
}

impl<'a, T> ExactSizeIterator for ListIter<'a, T> {}
impl<'a, T> FusedIterator for ListIter<'a, T> {}

/// Standard Rust immutable reverse iterator over a [`VlcList`].
pub struct ListRevIter<'a, T> {
    inner: ListIter<'a, T>,
}

impl<'a, T> ListRevIter<'a, T> {
    fn new(list: &'a VlcList<T>, node_ptr: NodeMember<T>) -> Self {
        Self {
            inner: ListIter::new(list, node_ptr),
        }
    }
}

impl<'a, T> Iterator for ListRevIter<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next_back()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl<'a, T> DoubleEndedIterator for ListRevIter<'a, T> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.inner.next()
    }
}

impl<'a, T> ExactSizeIterator for ListRevIter<'a, T> {}
impl<'a, T> FusedIterator for ListRevIter<'a, T> {}

/// Safe lending-style mutable forward iterator over a [`VlcList`].
pub struct ListIterMut<'a, T> {
    list: &'a mut VlcList<T>,
    node_ptr: NodeMember<T>,
    front: usize,
    back: usize,
    remaining: usize,
}

impl<'a, T> ListIterMut<'a, T> {
    fn new(list: &'a mut VlcList<T>, node_ptr: NodeMember<T>) -> Self {
        let front = list.head.next;
        let back = list.head.prev;
        let remaining = list.len();
        Self {
            list,
            node_ptr,
            front,
            back,
            remaining,
        }
    }

    /// Returns the number of unvisited elements remaining.
    pub fn remaining(&self) -> usize {
        self.remaining
    }

    /// Advances forward and yields a mutable reference to the next element.
    pub fn next_mut(&mut self) -> Option<&mut T> {
        if self.remaining == 0 || self.front == VLC_LIST_HEAD_ID {
            self.remaining = 0;
            return None;
        }
        let id = self.front;
        self.front = self.list.node_at(id, self.node_ptr).next;
        self.remaining -= 1;
        self.list.get_mut(id)
    }

    /// Advances backward from the tail and yields a mutable reference.
    pub fn prev_mut(&mut self) -> Option<&mut T> {
        if self.remaining == 0 || self.back == VLC_LIST_HEAD_ID {
            self.remaining = 0;
            return None;
        }
        let id = self.back;
        self.back = self.list.node_at(id, self.node_ptr).prev;
        self.remaining -= 1;
        self.list.get_mut(id)
    }
}

/// Safe lending-style mutable reverse iterator over a [`VlcList`].
pub struct ListRevIterMut<'a, T> {
    inner: ListIterMut<'a, T>,
}

impl<'a, T> ListRevIterMut<'a, T> {
    fn new(list: &'a mut VlcList<T>, node_ptr: NodeMember<T>) -> Self {
        Self {
            inner: ListIterMut::new(list, node_ptr),
        }
    }

    /// Returns the number of unvisited elements remaining.
    pub fn remaining(&self) -> usize {
        self.inner.remaining()
    }

    /// Advances in reverse order and yields a mutable reference to the next element.
    pub fn next_mut(&mut self) -> Option<&mut T> {
        self.inner.prev_mut()
    }

    /// Advances from the opposite end and yields a mutable reference.
    pub fn prev_mut(&mut self) -> Option<&mut T> {
        self.inner.next_mut()
    }
}

fn forward_begin<T>(list: &VlcList<T>, node_ptr: NodeMember<T>) -> ListIteratorBase<T> {
    let mut it = ListIteratorBase::new(list, node_ptr);
    it.advance(list);
    it
}

fn reverse_begin<T>(list: &VlcList<T>, node_ptr: NodeMember<T>) -> ListReverseIterator<T> {
    let mut it = ListReverseIterator::new(list, node_ptr);
    it.advance(list);
    it
}

/// Immutable wrapper around a [`VlcList`] (`vlc::const_list<NodeType>`).
#[derive(Debug)]
pub struct ConstList<'a, T> {
    list: &'a VlcList<T>,
    node_ptr: NodeMember<T>,
}

impl<'a, T> Copy for ConstList<'a, T> {}

impl<'a, T> Clone for ConstList<'a, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<'a, T> PartialEq for ConstList<'a, T> {
    /// Compares two list wrappers by their underlying list heads (`a._list == b._list`).
    fn eq(&self, other: &Self) -> bool {
        self.list.head() == other.list.head()
    }
}

impl<'a, T> Eq for ConstList<'a, T> {}

impl<'a, T> ConstList<'a, T> {
    /// Constructs a `ConstList` wrapping `list` and member descriptor `node_ptr`.
    pub const fn new(list: &'a VlcList<T>, node_ptr: NodeMember<T>) -> Self {
        Self { list, node_ptr }
    }

    /// Returns a reverse view of this list (`as_reverse()`).
    pub const fn as_reverse(&self) -> ReverseConstList<'a, T> {
        ReverseConstList {
            list: self.list,
            node_ptr: self.node_ptr,
        }
    }

    /// Returns a forward const cursor to the first element (`begin()`).
    pub fn begin(&self) -> ListConstIterator<T> {
        forward_begin(self.list, self.node_ptr)
    }

    /// Returns a forward const cursor to the sentinel end (`end()`).
    pub fn end(&self) -> ListConstIterator<T> {
        ListConstIterator::new(self.list, self.node_ptr)
    }

    /// Alias for [`Self::begin`] (`cbegin()`).
    pub fn cbegin(&self) -> ListConstIterator<T> {
        self.begin()
    }

    /// Alias for [`Self::end`] (`cend()`).
    pub fn cend(&self) -> ListConstIterator<T> {
        self.end()
    }

    /// Returns a reverse const cursor to the last element (`rbegin()`).
    pub fn rbegin(&self) -> ListReverseIterator<T> {
        reverse_begin(self.list, self.node_ptr)
    }

    /// Returns a reverse const cursor to the sentinel end (`rend()`).
    pub fn rend(&self) -> ListReverseIterator<T> {
        ListReverseIterator::new(self.list, self.node_ptr)
    }

    /// Alias for [`Self::rbegin`] (`crbegin()`).
    pub fn crbegin(&self) -> ListReverseIterator<T> {
        self.rbegin()
    }

    /// Alias for [`Self::rend`] (`crend()`).
    pub fn crend(&self) -> ListReverseIterator<T> {
        self.rend()
    }

    /// Returns an immutable Rust iterator over the list elements.
    pub fn iter(&self) -> ListIter<'a, T> {
        ListIter::new(self.list, self.node_ptr)
    }

    /// Returns an immutable Rust reverse iterator over the list elements.
    pub fn rev_iter(&self) -> ListRevIter<'a, T> {
        ListRevIter::new(self.list, self.node_ptr)
    }

    /// Returns `true` if the list is empty (`empty()`).
    pub fn empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Returns `true` if the list is empty.
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Returns the number of elements in the list.
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// Dereferences a forward cursor against the wrapped list.
    pub fn get(&self, it: &ListConstIterator<T>) -> Option<&'a T> {
        it.get(self.list)
    }

    /// Dereferences a reverse cursor against the wrapped list.
    pub fn get_rev(&self, it: &ListReverseIterator<T>) -> Option<&'a T> {
        it.get(self.list)
    }

    /// Returns a reference to the underlying [`VlcList`].
    pub const fn raw(&self) -> &'a VlcList<T> {
        self.list
    }
}

impl<'a, T> IntoIterator for ConstList<'a, T> {
    type Item = &'a T;
    type IntoIter = ListIter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, T> IntoIterator for &ConstList<'a, T> {
    type Item = &'a T;
    type IntoIter = ListIter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Reverse immutable view around a [`VlcList`] (`list_base::reverse_list` on `const_list`).
#[derive(Debug)]
pub struct ReverseConstList<'a, T> {
    list: &'a VlcList<T>,
    node_ptr: NodeMember<T>,
}

impl<'a, T> Copy for ReverseConstList<'a, T> {}

impl<'a, T> Clone for ReverseConstList<'a, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<'a, T> PartialEq for ReverseConstList<'a, T> {
    fn eq(&self, other: &Self) -> bool {
        self.list.head() == other.list.head()
    }
}

impl<'a, T> Eq for ReverseConstList<'a, T> {}

impl<'a, T> ReverseConstList<'a, T> {
    /// Flips back to a forward [`ConstList`] view (`as_reverse()`).
    pub const fn as_reverse(&self) -> ConstList<'a, T> {
        ConstList::new(self.list, self.node_ptr)
    }

    /// Returns a reverse cursor positioned at the first element in reverse order (`begin()`).
    pub fn begin(&self) -> ListReverseIterator<T> {
        reverse_begin(self.list, self.node_ptr)
    }

    /// Returns a reverse cursor positioned at the sentinel end (`end()`).
    pub fn end(&self) -> ListReverseIterator<T> {
        ListReverseIterator::new(self.list, self.node_ptr)
    }

    /// Alias for [`Self::begin`] (`cbegin()`).
    pub fn cbegin(&self) -> ListReverseIterator<T> {
        self.begin()
    }

    /// Alias for [`Self::end`] (`cend()`).
    pub fn cend(&self) -> ListReverseIterator<T> {
        self.end()
    }

    /// Returns a forward cursor to the head of the original list (`rbegin()`).
    pub fn rbegin(&self) -> ListConstIterator<T> {
        forward_begin(self.list, self.node_ptr)
    }

    /// Returns a forward sentinel cursor (`rend()`).
    pub fn rend(&self) -> ListConstIterator<T> {
        ListConstIterator::new(self.list, self.node_ptr)
    }

    /// Alias for [`Self::rbegin`] (`crbegin()`).
    pub fn crbegin(&self) -> ListConstIterator<T> {
        self.rbegin()
    }

    /// Alias for [`Self::rend`] (`crend()`).
    pub fn crend(&self) -> ListConstIterator<T> {
        self.rend()
    }

    /// Returns an immutable Rust iterator yielding elements in reverse order.
    pub fn iter(&self) -> ListRevIter<'a, T> {
        ListRevIter::new(self.list, self.node_ptr)
    }

    /// Returns `true` if the list is empty (`empty()`).
    pub fn empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Returns `true` if the list is empty.
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Returns the number of elements in the list.
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// Dereferences a reverse cursor against the wrapped list.
    pub fn get(&self, it: &ListReverseIterator<T>) -> Option<&'a T> {
        it.get(self.list)
    }
}

impl<'a, T> IntoIterator for ReverseConstList<'a, T> {
    type Item = &'a T;
    type IntoIter = ListRevIter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, T> IntoIterator for &ReverseConstList<'a, T> {
    type Item = &'a T;
    type IntoIter = ListRevIter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Mutable wrapper around a [`VlcList`] (`vlc::list<NodeType>`).
#[derive(Debug)]
pub struct List<'a, T> {
    list: &'a mut VlcList<T>,
    node_ptr: NodeMember<T>,
}

impl<'a, T> PartialEq for List<'a, T> {
    /// Compares two list wrappers by their underlying list heads (`a._list == b._list`).
    fn eq(&self, other: &Self) -> bool {
        self.list.head() == other.list.head()
    }
}

impl<'a, T> Eq for List<'a, T> {}

impl<'a, T> List<'a, T> {
    /// Constructs a mutable `List` wrapper from `list` and `node_ptr`.
    pub fn new(list: &'a mut VlcList<T>, node_ptr: NodeMember<T>) -> Self {
        Self { list, node_ptr }
    }

    /// Reborrows as an immutable [`ConstList`].
    pub fn as_const(&self) -> ConstList<'_, T> {
        ConstList::new(self.list, self.node_ptr)
    }

    /// Returns a mutable reverse view (`as_reverse()`).
    pub fn as_reverse(&mut self) -> ReverseList<'_, T> {
        ReverseList {
            list: self.list,
            node_ptr: self.node_ptr,
        }
    }

    /// Returns a forward cursor to the first element (`begin()`).
    pub fn begin(&self) -> ListIterator<T> {
        forward_begin(self.list, self.node_ptr)
    }

    /// Returns a forward cursor to the sentinel end (`end()`).
    pub fn end(&self) -> ListIterator<T> {
        ListIterator::new(self.list, self.node_ptr)
    }

    /// Returns a const forward cursor to the first element (`cbegin()`).
    pub fn cbegin(&self) -> ListConstIterator<T> {
        self.begin()
    }

    /// Returns a const forward cursor to the sentinel end (`cend()`).
    pub fn cend(&self) -> ListConstIterator<T> {
        self.end()
    }

    /// Returns a reverse cursor to the last element (`rbegin()`).
    pub fn rbegin(&self) -> ListReverseIterator<T> {
        reverse_begin(self.list, self.node_ptr)
    }

    /// Returns a reverse cursor to the sentinel end (`rend()`).
    pub fn rend(&self) -> ListReverseIterator<T> {
        ListReverseIterator::new(self.list, self.node_ptr)
    }

    /// Alias for [`Self::rbegin`] (`crbegin()`).
    pub fn crbegin(&self) -> ListReverseIterator<T> {
        self.rbegin()
    }

    /// Alias for [`Self::rend`] (`crend()`).
    pub fn crend(&self) -> ListReverseIterator<T> {
        self.rend()
    }

    /// Returns an immutable Rust iterator over the list elements.
    pub fn iter(&self) -> ListIter<'_, T> {
        ListIter::new(self.list, self.node_ptr)
    }

    /// Returns a safe mutable lending iterator over the list elements.
    pub fn iter_mut(&mut self) -> ListIterMut<'_, T> {
        ListIterMut::new(self.list, self.node_ptr)
    }

    /// Returns an immutable Rust reverse iterator over the list elements.
    pub fn rev_iter(&self) -> ListRevIter<'_, T> {
        ListRevIter::new(self.list, self.node_ptr)
    }

    /// Returns a safe mutable lending reverse iterator over the list elements.
    pub fn rev_iter_mut(&mut self) -> ListRevIterMut<'_, T> {
        ListRevIterMut::new(self.list, self.node_ptr)
    }

    /// Returns `true` if the list is empty (`empty()`).
    pub fn empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Returns `true` if the list is empty.
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Returns the number of elements currently in the list.
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// Prepends `item` to the front of the list (`push_front`).
    pub fn push_front(&mut self, item: T) {
        self.list.push_front(item, self.node_ptr);
    }

    /// Appends `item` to the back of the list (`push_back`).
    pub fn push_back(&mut self, item: T) {
        self.list.push_back(item, self.node_ptr);
    }

    /// Removes and returns the first element, or `None` if empty.
    pub fn pop_front(&mut self) -> Option<T> {
        self.list.pop_front(self.node_ptr)
    }

    /// Removes and returns the last element, or `None` if empty.
    pub fn pop_back(&mut self) -> Option<T> {
        self.list.pop_back(self.node_ptr)
    }

    /// Erases the element at `it` (`vlc::list::erase`), returning `it` with its
    /// cached neighbor IDs intact so `it.advance(list.raw())` remains valid.
    pub fn erase(&mut self, it: ListIterator<T>) -> ListIterator<T> {
        let _ = self.list.remove(it.current_id(), self.node_ptr);
        it
    }

    /// Erases and returns the element at `it` along with the cursor.
    pub fn erase_take(&mut self, it: ListIterator<T>) -> (ListIterator<T>, Option<T>) {
        let removed = self.list.remove(it.current_id(), self.node_ptr);
        (it, removed)
    }

    /// Erases the element at a reverse cursor `it`, keeping cached reverse links intact.
    pub fn erase_reverse(&mut self, it: ListReverseIterator<T>) -> ListReverseIterator<T> {
        let _ = self.list.remove(it.current_id(), self.node_ptr);
        it
    }

    /// Erases and returns the element at a reverse cursor `it` along with the cursor.
    pub fn erase_reverse_take(
        &mut self,
        it: ListReverseIterator<T>,
    ) -> (ListReverseIterator<T>, Option<T>) {
        let removed = self.list.remove(it.current_id(), self.node_ptr);
        (it, removed)
    }

    /// Dereferences a forward cursor immutably.
    pub fn get(&self, it: &ListIterator<T>) -> Option<&T> {
        it.get(self.list)
    }

    /// Dereferences a forward cursor mutably.
    pub fn get_mut(&mut self, it: &ListIterator<T>) -> Option<&mut T> {
        it.get_mut(self.list)
    }

    /// Visits each element mutably in forward order.
    pub fn for_each_mut(&mut self, mut f: impl FnMut(&mut T)) {
        let mut it = self.begin();
        let end = self.end();
        while it != end {
            if let Some(item) = self.list.get_mut(it.current_id()) {
                f(item);
            }
            it.advance(self.list);
        }
    }

    /// Returns an immutable reference to the underlying [`VlcList`].
    pub fn raw(&self) -> &VlcList<T> {
        self.list
    }

    /// Returns a mutable reference to the underlying [`VlcList`].
    pub fn raw_mut(&mut self) -> &mut VlcList<T> {
        self.list
    }
}

impl<'b, 'a, T> IntoIterator for &'b List<'a, T> {
    type Item = &'b T;
    type IntoIter = ListIter<'b, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Reverse mutable view around a [`VlcList`] (`list_base::reverse_list` on `list`).
#[derive(Debug)]
pub struct ReverseList<'a, T> {
    list: &'a mut VlcList<T>,
    node_ptr: NodeMember<T>,
}

impl<'a, T> PartialEq for ReverseList<'a, T> {
    fn eq(&self, other: &Self) -> bool {
        self.list.head() == other.list.head()
    }
}

impl<'a, T> Eq for ReverseList<'a, T> {}

impl<'a, T> ReverseList<'a, T> {
    /// Flips back to a forward mutable [`List`] view (`as_reverse()`).
    pub fn as_reverse(&mut self) -> List<'_, T> {
        List::new(self.list, self.node_ptr)
    }

    /// Reborrows as an immutable [`ReverseConstList`].
    pub fn as_const(&self) -> ReverseConstList<'_, T> {
        ReverseConstList {
            list: self.list,
            node_ptr: self.node_ptr,
        }
    }

    /// Returns a reverse cursor to the first element in reverse order (`begin()`).
    pub fn begin(&self) -> ListReverseIterator<T> {
        reverse_begin(self.list, self.node_ptr)
    }

    /// Returns a reverse cursor to the sentinel end (`end()`).
    pub fn end(&self) -> ListReverseIterator<T> {
        ListReverseIterator::new(self.list, self.node_ptr)
    }

    /// Alias for [`Self::begin`] (`cbegin()`).
    pub fn cbegin(&self) -> ListReverseIterator<T> {
        self.begin()
    }

    /// Alias for [`Self::end`] (`cend()`).
    pub fn cend(&self) -> ListReverseIterator<T> {
        self.end()
    }

    /// Returns a forward cursor to the head of the original list (`rbegin()`).
    pub fn rbegin(&self) -> ListIterator<T> {
        forward_begin(self.list, self.node_ptr)
    }

    /// Returns a forward sentinel cursor (`rend()`).
    pub fn rend(&self) -> ListIterator<T> {
        ListIterator::new(self.list, self.node_ptr)
    }

    /// Alias for [`Self::rbegin`] (`crbegin()`).
    pub fn crbegin(&self) -> ListIterator<T> {
        self.rbegin()
    }

    /// Alias for [`Self::rend`] (`crend()`).
    pub fn crend(&self) -> ListIterator<T> {
        self.rend()
    }

    /// Returns an immutable Rust iterator yielding elements in reverse order.
    pub fn iter(&self) -> ListRevIter<'_, T> {
        ListRevIter::new(self.list, self.node_ptr)
    }

    /// Returns a safe mutable lending iterator yielding elements in reverse order.
    pub fn iter_mut(&mut self) -> ListRevIterMut<'_, T> {
        ListRevIterMut::new(self.list, self.node_ptr)
    }

    /// Returns `true` if the list is empty (`empty()`).
    pub fn empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Returns `true` if the list is empty.
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Returns the number of elements in the list.
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// Erases the element at `it` while preserving cached reverse links.
    pub fn erase(&mut self, it: ListReverseIterator<T>) -> ListReverseIterator<T> {
        let _ = self.list.remove(it.current_id(), self.node_ptr);
        it
    }

    /// Dereferences a reverse cursor immutably.
    pub fn get(&self, it: &ListReverseIterator<T>) -> Option<&T> {
        it.get(self.list)
    }

    /// Dereferences a reverse cursor mutably.
    pub fn get_mut(&mut self, it: &ListReverseIterator<T>) -> Option<&mut T> {
        it.get_mut(self.list)
    }

    /// Visits each element mutably in reverse order.
    pub fn for_each_mut(&mut self, mut f: impl FnMut(&mut T)) {
        let mut it = self.begin();
        let end = self.end();
        while it != end {
            if let Some(item) = self.list.get_mut(it.current_id()) {
                f(item);
            }
            it.advance(self.list);
        }
    }

    /// Returns an immutable reference to the underlying [`VlcList`].
    pub fn raw(&self) -> &VlcList<T> {
        self.list
    }
}

impl<'b, 'a, T> IntoIterator for &'b ReverseList<'a, T> {
    type Item = &'b T;
    type IntoIter = ListRevIter<'b, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Constructs a mutable [`List`] wrapper from a mutable [`VlcList`] reference
/// and member descriptor (`vlc::from(vlc_list&, vlc_list NodeType::*)`).
pub fn from<'a, T>(list: &'a mut VlcList<T>, node_ptr: NodeMember<T>) -> List<'a, T> {
    List::new(list, node_ptr)
}

/// Constructs an immutable [`ConstList`] wrapper from an immutable [`VlcList`]
/// reference and member descriptor (`vlc::from(const vlc_list&, vlc_list NodeType::*)`).
pub fn from_const<'a, T>(list: &'a VlcList<T>, node_ptr: NodeMember<T>) -> ConstList<'a, T> {
    ConstList::new(list, node_ptr)
}

/// Constructs a mutable [`List`] for types implementing [`HasVlcListNode`].
pub fn from_node<'a, T: HasVlcListNode>(list: &'a mut VlcList<T>) -> List<'a, T> {
    List::new(list, NodeMember::<T>::of())
}

/// Constructs an immutable [`ConstList`] for types implementing [`HasVlcListNode`].
pub fn from_const_node<'a, T: HasVlcListNode>(list: &'a VlcList<T>) -> ConstList<'a, T> {
    ConstList::new(list, NodeMember::<T>::of())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    struct Item {
        value: i32,
        node: VlcListNode,
    }

    impl Item {
        fn new(value: i32) -> Self {
            Self {
                value,
                node: VlcListNode::detached(),
            }
        }
    }

    impl HasVlcListNode for Item {
        fn list_node(&self) -> &VlcListNode {
            &self.node
        }

        fn list_node_mut(&mut self) -> &mut VlcListNode {
            &mut self.node
        }
    }

    const ITEM_NODE: NodeMember<Item> = NodeMember::new(|i| &i.node, |i| &mut i.node);

    #[test]
    fn node_equality_and_empty_list_state() {
        let a = VlcListNode::new(1, 2);
        let b = VlcListNode::new(1, 2);
        let c = VlcListNode::new(2, 1);
        assert!(vlc_list_node_eq(&a, &b));
        assert!(vlc_list_node_ne(&a, &c));

        let mut raw = VlcList::<Item>::new();
        let wrapper = from_const(&raw, ITEM_NODE);
        assert!(wrapper.empty());
        assert_eq!(wrapper.len(), 0);
        assert!(wrapper.begin() == wrapper.end());
        assert!(wrapper.rbegin() == wrapper.rend());
        assert!(raw.check_integrity(ITEM_NODE).is_ok());

        raw.init();
        assert!(raw.is_empty());
    }

    #[test]
    fn push_front_back_forward_and_reverse_iteration() {
        let mut raw = VlcList::<Item>::new();
        {
            let mut list = from(&mut raw, ITEM_NODE);
            list.push_back(Item::new(20));
            list.push_front(Item::new(10));
            list.push_back(Item::new(30));

            let fwd: Vec<i32> = list.iter().map(|i| i.value).collect();
            assert_eq!(fwd, vec![10, 20, 30]);

            let rev: Vec<i32> = list.as_reverse().iter().map(|i| i.value).collect();
            assert_eq!(rev, vec![30, 20, 10]);

            // Double reverse restores forward order.
            let mut rev_view = list.as_reverse();
            let double_rev: Vec<i32> = rev_view.as_reverse().iter().map(|i| i.value).collect();
            assert_eq!(double_rev, vec![10, 20, 30]);
        }

        let const_view = from_const_node(&raw);
        let collected: Vec<i32> = const_view.into_iter().map(|i| i.value).collect();
        assert_eq!(collected, vec![10, 20, 30]);
        assert!(raw.check_integrity(ITEM_NODE).is_ok());
    }

    #[test]
    fn safe_erase_during_forward_and_reverse_iteration() {
        let mut raw = VlcList::<Item>::new();
        {
            let mut list = from_node(&mut raw);
            for v in 1..=6 {
                list.push_back(Item::new(v));
            }

            // Erase even elements during forward cursor iteration.
            let mut it = list.begin();
            while it != list.end() {
                let is_even = list.get(&it).is_some_and(|i| i.value % 2 == 0);
                if is_even {
                    it = list.erase(it);
                }
                it.advance(list.raw());
            }
            let after_fwd: Vec<i32> = list.iter().map(|i| i.value).collect();
            assert_eq!(after_fwd, vec![1, 3, 5]);

            // Erase item == 3 during reverse cursor iteration.
            let mut rev = list.as_reverse();
            let mut rit = rev.begin();
            while rit != rev.end() {
                let is_three = rev.get(&rit).is_some_and(|i| i.value == 3);
                if is_three {
                    rit = rev.erase(rit);
                }
                rit.advance(rev.raw());
            }
            let after_rev: Vec<i32> = rev.iter().map(|i| i.value).collect();
            assert_eq!(after_rev, vec![5, 1]);
        }
        assert!(raw.check_integrity(ITEM_NODE).is_ok());
    }

    #[test]
    fn mutable_iteration_replace_and_cursor_retreat() {
        let mut raw = VlcList::<Item>::new();
        let id_mid;
        {
            let mut list = from(&mut raw, ITEM_NODE);
            list.push_back(Item::new(10));
            list.push_back(Item::new(20));
            list.push_back(Item::new(30));

            let mut it_mut = list.iter_mut();
            while let Some(item) = it_mut.next_mut() {
                item.value += 1;
            }
            assert_eq!(
                list.iter().map(|i| i.value).collect::<Vec<_>>(),
                vec![11, 21, 31]
            );

            let mut cur = list.begin();
            cur.advance(list.raw());
            id_mid = cur.current_id();
            cur.retreat(list.raw());
            assert_eq!(list.get(&cur).map(|i| i.value), Some(11));
        }

        let old = raw.replace(id_mid, Item::new(99), ITEM_NODE).unwrap();
        assert_eq!(old.value, 21);
        assert_eq!(
            from_const(&raw, ITEM_NODE)
                .iter()
                .map(|i| i.value)
                .collect::<Vec<_>>(),
            vec![11, 99, 31]
        );
        assert!(raw.replace(VLC_LIST_HEAD_ID, Item::new(0), ITEM_NODE).is_err());
        assert!(raw.check_integrity(ITEM_NODE).is_ok());
    }

    #[test]
    fn pop_and_double_ended_iterator_exhaustion() {
        let mut raw = VlcList::<Item>::new();
        {
            let mut list = from(&mut raw, ITEM_NODE);
            for v in [1, 2, 3, 4, 5] {
                list.push_back(Item::new(v));
            }
            let mut iter = list.iter();
            assert_eq!(iter.next().map(|i| i.value), Some(1));
            assert_eq!(iter.next_back().map(|i| i.value), Some(5));
            assert_eq!(iter.next().map(|i| i.value), Some(2));
            assert_eq!(iter.next_back().map(|i| i.value), Some(4));
            assert_eq!(iter.next().map(|i| i.value), Some(3));
            assert_eq!(iter.next(), None);
            assert_eq!(iter.next_back(), None);

            assert_eq!(list.pop_front().map(|i| i.value), Some(1));
            assert_eq!(list.pop_back().map(|i| i.value), Some(5));
            assert_eq!(list.len(), 3);
        }
        assert!(raw.check_integrity(ITEM_NODE).is_ok());
    }
}
