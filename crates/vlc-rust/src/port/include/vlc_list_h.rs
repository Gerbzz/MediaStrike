//! Pure-Rust port of `videolan/vlc` `include/vlc_list.h` — intrusive-style circular
//! doubly-linked list, safe removal-tolerant forward/reverse iterators, and list helpers.
//!
//! Upstream provenance:
//! - Source file: `include/vlc_list.h` (Copyright © 2018 Rémi Denis-Courmont)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::fmt;
use std::iter::FusedIterator;

use crate::prelude::*;

const HEAD_INDEX: usize = 0;

/// Handle identifying a node (or the sentinel head) inside a [`VlcList`].
///
/// Mirrors the role of `struct vlc_list *` node pointers in `include/vlc_list.h`
/// without raw pointers or `unsafe` code. Generational validation prevents
/// accidental use of removed or stale node handles.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct VlcListNode {
    index: usize,
    generation: u64,
}

impl VlcListNode {
    /// Sentinel head handle corresponding to `&head` in C `vlc_list`.
    pub const HEAD: Self = Self {
        index: HEAD_INDEX,
        generation: 0,
    };

    /// Returns `true` if this handle refers to the list sentinel head.
    pub const fn is_head(self) -> bool {
        self.index == HEAD_INDEX && self.generation == 0
    }
}

#[derive(Debug, Clone)]
struct Slot<T> {
    prev: usize,
    next: usize,
    generation: u64,
    value: Option<T>,
}

impl<T> Slot<T> {
    fn sentinel() -> Self {
        Self {
            prev: HEAD_INDEX,
            next: HEAD_INDEX,
            generation: 0,
            value: None,
        }
    }
}

/// Circular doubly-linked list mirroring `struct vlc_list` from `include/vlc_list.h`.
///
/// Slot `0` is permanently reserved as the circular sentinel head (`prev == 0`,
/// `next == 0` when empty). All insertions, removals, replacements, and boundary
/// queries run in O(1) time.
pub struct VlcList<T> {
    slots: Vec<Slot<T>>,
    free_slots: Vec<usize>,
    len: usize,
    next_generation: u64,
}

impl<T> Default for VlcList<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Clone> Clone for VlcList<T> {
    fn clone(&self) -> Self {
        self.iter().cloned().collect()
    }
}

impl<T: PartialEq> PartialEq for VlcList<T> {
    fn eq(&self, other: &Self) -> bool {
        self.len == other.len && self.iter().eq(other.iter())
    }
}

impl<T: Eq> Eq for VlcList<T> {}

impl<T: fmt::Debug> fmt::Debug for VlcList<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl<T> VlcList<T> {
    /// Creates an empty circular doubly-linked list (`VLC_LIST_INITIALIZER`).
    pub fn new() -> Self {
        Self {
            slots: vec![Slot::sentinel()],
            free_slots: Vec::new(),
            len: 0,
            next_generation: 1,
        }
    }

    /// Initializes/resets the list to an empty state (`vlc_list_init`).
    ///
    /// Any previously issued [`VlcListNode`] handles are invalidated.
    pub fn init(&mut self) {
        self.slots.clear();
        self.slots.push(Slot::sentinel());
        self.free_slots.clear();
        self.len = 0;
        let _ = self.alloc_generation();
    }

    /// Clears all elements from the list.
    pub fn clear(&mut self) {
        self.init();
    }

    /// Returns the number of elements in the list.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Returns `true` if the list contains no elements (`vlc_list_is_empty`).
    pub fn is_empty(&self) -> bool {
        self.slots[HEAD_INDEX].next == HEAD_INDEX
    }

    /// Returns the sentinel head handle for this list.
    pub const fn head(&self) -> VlcListNode {
        VlcListNode::HEAD
    }

    /// Returns `true` if `node` refers to a live element currently in this list.
    pub fn contains_node(&self, node: VlcListNode) -> bool {
        self.resolve_slot(node).is_some()
    }

    /// Returns `true` if `node` is the first element in the list (`vlc_list_is_first`).
    pub fn is_first(&self, node: VlcListNode) -> bool {
        match self.resolve_slot(node) {
            Some(idx) => self.slots[idx].prev == HEAD_INDEX,
            None => false,
        }
    }

    /// Returns `true` if `node` is the last element in the list (`vlc_list_is_last`).
    pub fn is_last(&self, node: VlcListNode) -> bool {
        match self.resolve_slot(node) {
            Some(idx) => self.slots[idx].next == HEAD_INDEX,
            None => false,
        }
    }

    /// Inserts `value` between adjacent endpoints `prev` and `next` (`vlc_list_add_between`).
    ///
    /// Either `prev` or `next` (or both, when empty) may be [`VlcListNode::HEAD`].
    pub fn add_between(
        &mut self,
        value: T,
        prev: VlcListNode,
        next: VlcListNode,
    ) -> VlcResult<VlcListNode> {
        let prev_idx = self
            .resolve_endpoint(prev)
            .ok_or_else(|| VlcError::InvalidArg("invalid prev node handle".into()))?;
        let next_idx = self
            .resolve_endpoint(next)
            .ok_or_else(|| VlcError::InvalidArg("invalid next node handle".into()))?;

        if self.slots[prev_idx].next != next_idx || self.slots[next_idx].prev != prev_idx {
            return Err(VlcError::InvalidArg(
                "prev and next are not adjacent nodes in this list".into(),
            ));
        }

        Ok(self.insert_between_indices(value, prev_idx, next_idx))
    }

    /// Inserts `value` immediately after `prev` (`vlc_list_add_after`).
    pub fn add_after(&mut self, value: T, prev: VlcListNode) -> VlcResult<VlcListNode> {
        let prev_idx = self
            .resolve_endpoint(prev)
            .ok_or_else(|| VlcError::InvalidArg("invalid prev node handle".into()))?;
        let next_idx = self.slots[prev_idx].next;
        Ok(self.insert_between_indices(value, prev_idx, next_idx))
    }

    /// Inserts `value` immediately before `next` (`vlc_list_add_before`).
    pub fn add_before(&mut self, value: T, next: VlcListNode) -> VlcResult<VlcListNode> {
        let next_idx = self
            .resolve_endpoint(next)
            .ok_or_else(|| VlcError::InvalidArg("invalid next node handle".into()))?;
        let prev_idx = self.slots[next_idx].prev;
        Ok(self.insert_between_indices(value, prev_idx, next_idx))
    }

    /// Appends `value` to the end of the list (`vlc_list_append`).
    pub fn append(&mut self, value: T) -> VlcListNode {
        let prev_idx = self.slots[HEAD_INDEX].prev;
        self.insert_between_indices(value, prev_idx, HEAD_INDEX)
    }

    /// Prepends `value` to the front of the list (`vlc_list_prepend`).
    pub fn prepend(&mut self, value: T) -> VlcListNode {
        let next_idx = self.slots[HEAD_INDEX].next;
        self.insert_between_indices(value, HEAD_INDEX, next_idx)
    }

    /// Removes `node` from the list and returns its stored value (`vlc_list_remove`).
    pub fn remove(&mut self, node: VlcListNode) -> VlcResult<T> {
        let idx = self
            .resolve_slot(node)
            .ok_or_else(|| VlcError::InvalidArg("cannot remove invalid or head node".into()))?;

        let prev_idx = self.slots[idx].prev;
        let next_idx = self.slots[idx].next;
        self.slots[prev_idx].next = next_idx;
        self.slots[next_idx].prev = prev_idx;

        let value = self.slots[idx]
            .value
            .take()
            .ok_or_else(|| VlcError::Generic("list slot unexpectedly empty".into()))?;

        self.slots[idx].prev = idx;
        self.slots[idx].next = idx;
        self.slots[idx].generation = self.alloc_generation();
        self.free_slots.push(idx);
        self.len -= 1;

        Ok(value)
    }

    /// Replaces `original` with `substitute`, retiring `original` and returning
    /// `(new_node, old_value)` (`vlc_list_replace`).
    pub fn replace(
        &mut self,
        original: VlcListNode,
        substitute: T,
    ) -> VlcResult<(VlcListNode, T)> {
        let orig_idx = self
            .resolve_slot(original)
            .ok_or_else(|| VlcError::InvalidArg("cannot replace invalid or head node".into()))?;

        let prev_idx = self.slots[orig_idx].prev;
        let next_idx = self.slots[orig_idx].next;
        let (sub_idx, sub_gen) = self.alloc_slot(substitute);

        self.slots[sub_idx].prev = prev_idx;
        self.slots[sub_idx].next = next_idx;
        self.slots[prev_idx].next = sub_idx;
        self.slots[next_idx].prev = sub_idx;

        let old_value = self.slots[orig_idx]
            .value
            .take()
            .ok_or_else(|| VlcError::Generic("list slot unexpectedly empty".into()))?;

        self.slots[orig_idx].prev = orig_idx;
        self.slots[orig_idx].next = orig_idx;
        self.slots[orig_idx].generation = self.alloc_generation();
        self.free_slots.push(orig_idx);

        Ok((
            VlcListNode {
                index: sub_idx,
                generation: sub_gen,
            },
            old_value,
        ))
    }

    /// Relocates an existing live `node` between `prev` and `next` in O(1) time.
    pub fn move_between(
        &mut self,
        node: VlcListNode,
        prev: VlcListNode,
        next: VlcListNode,
    ) -> VlcResult<()> {
        let idx = self
            .resolve_slot(node)
            .ok_or_else(|| VlcError::InvalidArg("cannot move invalid or head node".into()))?;
        let prev_idx = self
            .resolve_endpoint(prev)
            .ok_or_else(|| VlcError::InvalidArg("invalid prev node handle".into()))?;
        let next_idx = self
            .resolve_endpoint(next)
            .ok_or_else(|| VlcError::InvalidArg("invalid next node handle".into()))?;

        if idx == prev_idx || idx == next_idx {
            return Err(VlcError::InvalidArg(
                "cannot move a node relative to itself".into(),
            ));
        }

        if self.slots[prev_idx].next == idx && self.slots[idx].next == next_idx {
            return Ok(());
        }

        if self.slots[prev_idx].next != next_idx || self.slots[next_idx].prev != prev_idx {
            return Err(VlcError::InvalidArg(
                "prev and next are not adjacent nodes in this list".into(),
            ));
        }

        let old_prev = self.slots[idx].prev;
        let old_next = self.slots[idx].next;
        self.slots[old_prev].next = old_next;
        self.slots[old_next].prev = old_prev;

        self.slots[idx].prev = prev_idx;
        self.slots[idx].next = next_idx;
        self.slots[prev_idx].next = idx;
        self.slots[next_idx].prev = idx;

        Ok(())
    }

    /// Returns the handle of the first element, or `None` if empty.
    pub fn first_node(&self) -> Option<VlcListNode> {
        let idx = self.slots[HEAD_INDEX].next;
        if idx == HEAD_INDEX {
            None
        } else {
            Some(self.node_for_index(idx))
        }
    }

    /// Returns the handle of the last element, or `None` if empty.
    pub fn last_node(&self) -> Option<VlcListNode> {
        let idx = self.slots[HEAD_INDEX].prev;
        if idx == HEAD_INDEX {
            None
        } else {
            Some(self.node_for_index(idx))
        }
    }

    /// Returns the handle of the predecessor of `node`, or `None` if `node` is first or invalid.
    pub fn prev_node(&self, node: VlcListNode) -> Option<VlcListNode> {
        let idx = self.resolve_slot(node)?;
        let prev_idx = self.slots[idx].prev;
        if prev_idx == HEAD_INDEX {
            None
        } else {
            Some(self.node_for_index(prev_idx))
        }
    }

    /// Returns the handle of the successor of `node`, or `None` if `node` is last or invalid.
    pub fn next_node(&self, node: VlcListNode) -> Option<VlcListNode> {
        let idx = self.resolve_slot(node)?;
        let next_idx = self.slots[idx].next;
        if next_idx == HEAD_INDEX {
            None
        } else {
            Some(self.node_for_index(next_idx))
        }
    }

    /// Returns a reference to the element at `node` (`vlc_list_entry`).
    pub fn get(&self, node: VlcListNode) -> Option<&T> {
        let idx = self.resolve_slot(node)?;
        self.slots[idx].value.as_ref()
    }

    /// Returns a mutable reference to the element at `node`.
    pub fn get_mut(&mut self, node: VlcListNode) -> Option<&mut T> {
        let idx = self.resolve_slot(node)?;
        self.slots[idx].value.as_mut()
    }

    /// Returns a reference to the first element, or `None` if empty (`vlc_list_first_entry_or_null`).
    pub fn first(&self) -> Option<&T> {
        self.first_node().and_then(|n| self.get(n))
    }

    /// Returns a mutable reference to the first element, or `None` if empty.
    pub fn first_mut(&mut self) -> Option<&mut T> {
        let node = self.first_node()?;
        self.get_mut(node)
    }

    /// Returns a reference to the last element, or `None` if empty (`vlc_list_last_entry_or_null`).
    pub fn last(&self) -> Option<&T> {
        self.last_node().and_then(|n| self.get(n))
    }

    /// Returns a mutable reference to the last element, or `None` if empty.
    pub fn last_mut(&mut self) -> Option<&mut T> {
        let node = self.last_node()?;
        self.get_mut(node)
    }

    /// Returns a reference to the predecessor of `node`, or `None` (`vlc_list_prev_entry_or_null`).
    pub fn prev(&self, node: VlcListNode) -> Option<&T> {
        self.prev_node(node).and_then(|n| self.get(n))
    }

    /// Returns a mutable reference to the predecessor of `node`, or `None`.
    pub fn prev_mut(&mut self, node: VlcListNode) -> Option<&mut T> {
        let prev = self.prev_node(node)?;
        self.get_mut(prev)
    }

    /// Returns a reference to the successor of `node`, or `None` (`vlc_list_next_entry_or_null`).
    pub fn next(&self, node: VlcListNode) -> Option<&T> {
        self.next_node(node).and_then(|n| self.get(n))
    }

    /// Returns a mutable reference to the successor of `node`, or `None`.
    pub fn next_mut(&mut self, node: VlcListNode) -> Option<&mut T> {
        let next = self.next_node(node)?;
        self.get_mut(next)
    }

    /// Removes and returns the first element, or `None` if empty.
    pub fn pop_front(&mut self) -> Option<T> {
        let first = self.first_node()?;
        self.remove(first).ok()
    }

    /// Removes and returns the last element, or `None` if empty.
    pub fn pop_back(&mut self) -> Option<T> {
        let last = self.last_node()?;
        self.remove(last).ok()
    }

    /// Starts a forward removal-tolerant cursor iterator (`vlc_list_it_start`).
    pub fn it_start(&self) -> VlcListIt {
        VlcListIt::start(self)
    }

    /// Starts a reverse removal-tolerant cursor iterator (`vlc_list_it_reverse_start`).
    pub fn it_reverse_start(&self) -> VlcListIt {
        VlcListIt::reverse_start(self)
    }

    /// Returns a double-ended iterator over references to elements from front to back.
    pub fn iter(&self) -> VlcListIter<'_, T> {
        VlcListIter {
            slots: &self.slots,
            front_idx: self.slots[HEAD_INDEX].next,
            back_idx: self.slots[HEAD_INDEX].prev,
            remaining: self.len,
        }
    }

    /// Invokes `f` on a mutable reference to each element in forward order.
    pub fn for_each_mut(&mut self, mut f: impl FnMut(&mut T)) {
        let mut idx = self.slots[HEAD_INDEX].next;
        while idx != HEAD_INDEX {
            let next_idx = self.slots[idx].next;
            if let Some(val) = self.slots[idx].value.as_mut() {
                f(val);
            }
            idx = next_idx;
        }
    }

    /// Invokes `f` on a mutable reference to each element in reverse order.
    pub fn rev_for_each_mut(&mut self, mut f: impl FnMut(&mut T)) {
        let mut idx = self.slots[HEAD_INDEX].prev;
        while idx != HEAD_INDEX {
            let prev_idx = self.slots[idx].prev;
            if let Some(val) = self.slots[idx].value.as_mut() {
                f(val);
            }
            idx = prev_idx;
        }
    }

    /// Retains only the elements for which `f(&elem)` returns `true`.
    pub fn retain(&mut self, mut f: impl FnMut(&T) -> bool) {
        let mut it = self.it_start();
        while let Some(node) = it.next_node(self) {
            let keep = self.get(node).is_some_and(&mut f);
            if !keep {
                let _ = self.remove(node);
            }
        }
    }

    /// Retains only the elements for which `f(&mut elem)` returns `true`.
    pub fn retain_mut(&mut self, mut f: impl FnMut(&mut T) -> bool) {
        let mut it = self.it_start();
        while let Some(node) = it.next_node(self) {
            let keep = self.get_mut(node).is_some_and(&mut f);
            if !keep {
                let _ = self.remove(node);
            }
        }
    }

    /// Removes and yields all elements from the list in forward or reverse order.
    pub fn drain(&mut self) -> VlcListDrain<'_, T> {
        VlcListDrain { list: self }
    }

    /// Moves all elements from `other` to the end of `self`, leaving `other` empty.
    pub fn append_list(&mut self, other: &mut Self) {
        if std::ptr::eq(self, other) {
            return;
        }
        while let Some(val) = other.pop_front() {
            self.append(val);
        }
    }

    /// Splits the list into two at `at`, returning a new list containing `at` and all
    /// subsequent elements (`\todo Merging lists, splitting lists` in `vlc_list.h`).
    pub fn split_off(&mut self, at: VlcListNode) -> VlcResult<Self> {
        if self.resolve_slot(at).is_none() {
            return Err(VlcError::InvalidArg("invalid split node handle".into()));
        }

        let mut tail = Self::new();
        let mut cursor = Some(at);
        while let Some(node) = cursor {
            cursor = self.next_node(node);
            if let Ok(val) = self.remove(node) {
                tail.append(val);
            }
        }
        Ok(tail)
    }

    /// Copies all elements into a [`Vec<T>`] in list order.
    pub fn to_vec(&self) -> Vec<T>
    where
        T: Clone,
    {
        self.iter().cloned().collect()
    }

    fn alloc_generation(&mut self) -> u64 {
        let generation = self.next_generation;
        self.next_generation = self.next_generation.wrapping_add(1).max(1);
        generation
    }

    fn alloc_slot(&mut self, value: T) -> (usize, u64) {
        let generation = self.alloc_generation();
        if let Some(idx) = self.free_slots.pop() {
            let slot = &mut self.slots[idx];
            slot.generation = generation;
            slot.value = Some(value);
            (idx, generation)
        } else {
            let idx = self.slots.len();
            self.slots.push(Slot {
                prev: idx,
                next: idx,
                generation,
                value: Some(value),
            });
            (idx, generation)
        }
    }

    fn insert_between_indices(&mut self, value: T, prev_idx: usize, next_idx: usize) -> VlcListNode {
        let (idx, generation) = self.alloc_slot(value);
        self.slots[idx].prev = prev_idx;
        self.slots[idx].next = next_idx;
        self.slots[prev_idx].next = idx;
        self.slots[next_idx].prev = idx;
        self.len += 1;
        VlcListNode {
            index: idx,
            generation,
        }
    }

    fn resolve_slot(&self, node: VlcListNode) -> Option<usize> {
        if node.index == HEAD_INDEX {
            return None;
        }
        let slot = self.slots.get(node.index)?;
        if slot.value.is_some() && slot.generation == node.generation {
            Some(node.index)
        } else {
            None
        }
    }

    fn resolve_endpoint(&self, node: VlcListNode) -> Option<usize> {
        if node.is_head() {
            Some(HEAD_INDEX)
        } else {
            self.resolve_slot(node)
        }
    }

    fn node_for_index(&self, idx: usize) -> VlcListNode {
        if idx == HEAD_INDEX {
            VlcListNode::HEAD
        } else {
            VlcListNode {
                index: idx,
                generation: self.slots[idx].generation,
            }
        }
    }
}

/// Safe list iterator state mirroring `struct vlc_list_it` in `include/vlc_list.h`.
///
/// Caches the next node handle before yielding the current node so that deleting
/// the current item during iteration is safe.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcListIt {
    pub head: VlcListNode,
    pub current: VlcListNode,
    pub next: VlcListNode,
}

impl VlcListIt {
    /// Initializes a forward iterator (`vlc_list_it_start` / `vlc_list_it_start_const`).
    pub fn start<T>(list: &VlcList<T>) -> Self {
        let head = VlcListNode::HEAD;
        let first_idx = list.slots[HEAD_INDEX].next;
        let first = list.node_for_index(first_idx);
        let next_idx = list.slots[first_idx].next;
        let next = list.node_for_index(next_idx);
        Self {
            head,
            current: first,
            next,
        }
    }

    /// Initializes a reverse iterator (`vlc_list_it_reverse_start` / `vlc_list_it_reverse_start_const`).
    pub fn reverse_start<T>(list: &VlcList<T>) -> Self {
        let head = VlcListNode::HEAD;
        let first_idx = list.slots[HEAD_INDEX].prev;
        let first = list.node_for_index(first_idx);
        let prev_idx = list.slots[first_idx].prev;
        let next = list.node_for_index(prev_idx);
        Self {
            head,
            current: first,
            next,
        }
    }

    /// Returns `true` if `current` has not yet returned to `head` (`vlc_list_it_continue`).
    pub fn should_continue(&self) -> bool {
        self.current != self.head
    }

    /// Advances a forward iterator by one step (`vlc_list_it_next`).
    pub fn step_next<T>(&mut self, list: &VlcList<T>) {
        let next = self.next;
        self.current = next;
        if let Some(idx) = list.resolve_endpoint(next) {
            let after_idx = list.slots[idx].next;
            self.next = list.node_for_index(after_idx);
        } else {
            self.current = self.head;
            self.next = self.head;
        }
    }

    /// Advances a reverse iterator by one step (`vlc_list_it_prev`).
    pub fn step_prev<T>(&mut self, list: &VlcList<T>) {
        let prev = self.next;
        self.current = prev;
        if let Some(idx) = list.resolve_endpoint(prev) {
            let before_idx = list.slots[idx].prev;
            self.next = list.node_for_index(before_idx);
        } else {
            self.current = self.head;
            self.next = self.head;
        }
    }

    /// Yields the current node handle and steps forward using the cached `next` link.
    ///
    /// It is safe for the caller to remove the returned node from `list` before calling
    /// `next_node` again.
    pub fn next_node<T>(&mut self, list: &VlcList<T>) -> Option<VlcListNode> {
        if !self.should_continue() || list.resolve_slot(self.current).is_none() {
            return None;
        }
        let yielded = self.current;
        self.step_next(list);
        Some(yielded)
    }

    /// Yields the current node handle and steps backward using the cached `next` link.
    ///
    /// It is safe for the caller to remove the returned node from `list` before calling
    /// `prev_node` again.
    pub fn prev_node<T>(&mut self, list: &VlcList<T>) -> Option<VlcListNode> {
        if !self.should_continue() || list.resolve_slot(self.current).is_none() {
            return None;
        }
        let yielded = self.current;
        self.step_prev(list);
        Some(yielded)
    }
}

/// Borrowed double-ended iterator over [`VlcList`] elements.
#[derive(Debug)]
pub struct VlcListIter<'a, T> {
    slots: &'a [Slot<T>],
    front_idx: usize,
    back_idx: usize,
    remaining: usize,
}

impl<'a, T> Iterator for VlcListIter<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            return None;
        }
        let idx = self.front_idx;
        self.front_idx = self.slots[idx].next;
        self.remaining -= 1;
        self.slots[idx].value.as_ref()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.remaining, Some(self.remaining))
    }
}

impl<'a, T> DoubleEndedIterator for VlcListIter<'a, T> {
    fn next_back(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            return None;
        }
        let idx = self.back_idx;
        self.back_idx = self.slots[idx].prev;
        self.remaining -= 1;
        self.slots[idx].value.as_ref()
    }
}

impl<T> ExactSizeIterator for VlcListIter<'_, T> {}
impl<T> FusedIterator for VlcListIter<'_, T> {}

/// Owning double-ended iterator over [`VlcList`] elements.
#[derive(Debug)]
pub struct VlcListIntoIter<T> {
    list: VlcList<T>,
}

impl<T> Iterator for VlcListIntoIter<T> {
    type Item = T;

    fn next(&mut self) -> Option<Self::Item> {
        self.list.pop_front()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.list.len(), Some(self.list.len()))
    }
}

impl<T> DoubleEndedIterator for VlcListIntoIter<T> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.list.pop_back()
    }
}

impl<T> ExactSizeIterator for VlcListIntoIter<T> {}
impl<T> FusedIterator for VlcListIntoIter<T> {}

/// Draining double-ended iterator over [`VlcList`] elements.
#[derive(Debug)]
pub struct VlcListDrain<'a, T> {
    list: &'a mut VlcList<T>,
}

impl<T> Iterator for VlcListDrain<'_, T> {
    type Item = T;

    fn next(&mut self) -> Option<Self::Item> {
        self.list.pop_front()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.list.len(), Some(self.list.len()))
    }
}

impl<T> DoubleEndedIterator for VlcListDrain<'_, T> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.list.pop_back()
    }
}

impl<T> ExactSizeIterator for VlcListDrain<'_, T> {}
impl<T> FusedIterator for VlcListDrain<'_, T> {}

impl<T> Drop for VlcListDrain<'_, T> {
    fn drop(&mut self) {
        self.list.clear();
    }
}

impl<T> IntoIterator for VlcList<T> {
    type Item = T;
    type IntoIter = VlcListIntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        VlcListIntoIter { list: self }
    }
}

impl<'a, T> IntoIterator for &'a VlcList<T> {
    type Item = &'a T;
    type IntoIter = VlcListIter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<T> FromIterator<T> for VlcList<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let mut list = Self::new();
        for item in iter {
            list.append(item);
        }
        list
    }
}

impl<T> Extend<T> for VlcList<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        for item in iter {
            self.append(item);
        }
    }
}

// ---------------------------------------------------------------------------
// Upstream C-API function counterparts from `include/vlc_list.h`
// ---------------------------------------------------------------------------

/// Initializes an empty list head (`vlc_list_init`).
pub fn vlc_list_init<T>(head: &mut VlcList<T>) {
    head.init();
}

/// Inserts an element between `prev` and `next` (`vlc_list_add_between`).
pub fn vlc_list_add_between<T>(
    list: &mut VlcList<T>,
    value: T,
    prev: VlcListNode,
    next: VlcListNode,
) -> VlcResult<VlcListNode> {
    list.add_between(value, prev, next)
}

/// Inserts an element after `prev` (`vlc_list_add_after`).
pub fn vlc_list_add_after<T>(
    list: &mut VlcList<T>,
    value: T,
    prev: VlcListNode,
) -> VlcResult<VlcListNode> {
    list.add_after(value, prev)
}

/// Inserts an element before `next` (`vlc_list_add_before`).
pub fn vlc_list_add_before<T>(
    list: &mut VlcList<T>,
    value: T,
    next: VlcListNode,
) -> VlcResult<VlcListNode> {
    list.add_before(value, next)
}

/// Appends an element to the list (`vlc_list_append`).
pub fn vlc_list_append<T>(list: &mut VlcList<T>, value: T) -> VlcListNode {
    list.append(value)
}

/// Prepends an element to the list (`vlc_list_prepend`).
pub fn vlc_list_prepend<T>(list: &mut VlcList<T>, value: T) -> VlcListNode {
    list.prepend(value)
}

/// Removes an element from the list (`vlc_list_remove`).
pub fn vlc_list_remove<T>(list: &mut VlcList<T>, node: VlcListNode) -> VlcResult<T> {
    list.remove(node)
}

/// Replaces `original` with `substitute` (`vlc_list_replace`).
pub fn vlc_list_replace<T>(
    list: &mut VlcList<T>,
    original: VlcListNode,
    substitute: T,
) -> VlcResult<(VlcListNode, T)> {
    list.replace(original, substitute)
}

/// Checks if a list is empty (`vlc_list_is_empty`).
pub fn vlc_list_is_empty<T>(head: &VlcList<T>) -> bool {
    head.is_empty()
}

/// Checks if `node` is first in `head` (`vlc_list_is_first`).
pub fn vlc_list_is_first<T>(node: VlcListNode, head: &VlcList<T>) -> bool {
    head.is_first(node)
}

/// Checks if `node` is last in `head` (`vlc_list_is_last`).
pub fn vlc_list_is_last<T>(node: VlcListNode, head: &VlcList<T>) -> bool {
    head.is_last(node)
}

/// Starts a forward list iterator (`vlc_list_it_start`).
pub fn vlc_list_it_start<T>(head: &VlcList<T>) -> VlcListIt {
    VlcListIt::start(head)
}

/// Starts a const forward list iterator (`vlc_list_it_start_const`).
pub fn vlc_list_it_start_const<T>(head: &VlcList<T>) -> VlcListIt {
    VlcListIt::start(head)
}

/// Starts a reverse list iterator (`vlc_list_it_reverse_start`).
pub fn vlc_list_it_reverse_start<T>(head: &VlcList<T>) -> VlcListIt {
    VlcListIt::reverse_start(head)
}

/// Starts a const reverse list iterator (`vlc_list_it_reverse_start_const`).
pub fn vlc_list_it_reverse_start_const<T>(head: &VlcList<T>) -> VlcListIt {
    VlcListIt::reverse_start(head)
}

/// Checks if iterator traversal should continue (`vlc_list_it_continue`).
pub fn vlc_list_it_continue(it: &VlcListIt) -> bool {
    it.should_continue()
}

/// Advances a forward iterator (`vlc_list_it_next`).
pub fn vlc_list_it_next<T>(it: &mut VlcListIt, list: &VlcList<T>) {
    it.step_next(list);
}

/// Advances a reverse iterator (`vlc_list_it_prev`).
pub fn vlc_list_it_prev<T>(it: &mut VlcListIt, list: &VlcList<T>) {
    it.step_prev(list);
}

/// Resolves a node handle to its element reference (`vlc_list_entry`).
pub fn vlc_list_entry<T>(list: &VlcList<T>, node: VlcListNode) -> Option<&T> {
    list.get(node)
}

/// Gets the first element or `None` (`vlc_list_first_or_null` / `vlc_list_first_entry_or_null`).
pub fn vlc_list_first_or_null<T>(head: &VlcList<T>) -> Option<&T> {
    head.first()
}

/// Gets the last element or `None` (`vlc_list_last_or_null` / `vlc_list_last_entry_or_null`).
pub fn vlc_list_last_or_null<T>(head: &VlcList<T>) -> Option<&T> {
    head.last()
}

/// Gets the previous element before `node` or `None` (`vlc_list_prev_or_null`).
pub fn vlc_list_prev_or_null<T>(head: &VlcList<T>, node: VlcListNode) -> Option<&T> {
    head.prev(node)
}

/// Gets the next element after `node` or `None` (`vlc_list_next_or_null`).
pub fn vlc_list_next_or_null<T>(head: &VlcList<T>, node: VlcListNode) -> Option<&T> {
    head.next(node)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn append_prepend_insert_and_boundary_queries() {
        let mut list = VlcList::new();
        assert!(vlc_list_is_empty(&list));
        assert_eq!(vlc_list_first_or_null(&list), None);
        assert_eq!(vlc_list_last_or_null(&list), None);

        let n2 = vlc_list_append(&mut list, 20);
        let n1 = vlc_list_prepend(&mut list, 10);
        let n4 = vlc_list_append(&mut list, 40);
        let n3 = vlc_list_add_between(&mut list, 30, n2, n4).unwrap();

        assert!(!vlc_list_is_empty(&list));
        assert_eq!(list.len(), 4);
        assert!(vlc_list_is_first(n1, &list));
        assert!(!vlc_list_is_last(n1, &list));
        assert!(vlc_list_is_last(n4, &list));
        assert!(!vlc_list_is_first(n4, &list));

        assert_eq!(vlc_list_first_or_null(&list), Some(&10));
        assert_eq!(vlc_list_last_or_null(&list), Some(&40));
        assert_eq!(vlc_list_prev_or_null(&list, n1), None);
        assert_eq!(vlc_list_next_or_null(&list, n1), Some(&20));
        assert_eq!(vlc_list_prev_or_null(&list, n3), Some(&20));
        assert_eq!(vlc_list_next_or_null(&list, n3), Some(&40));
        assert_eq!(vlc_list_next_or_null(&list, n4), None);
        assert_eq!(list.to_vec(), vec![10, 20, 30, 40]);
    }

    #[test]
    fn remove_replace_and_stale_handle_rejection() {
        let mut list: VlcList<&str> = ["a", "b", "c"].into_iter().collect();
        let first = list.first_node().unwrap();
        let middle = list.next_node(first).unwrap();
        let last = list.last_node().unwrap();

        let (replaced_node, old_val) = vlc_list_replace(&mut list, middle, "B2").unwrap();
        assert_eq!(old_val, "b");
        assert_eq!(list.get(middle), None);
        assert_eq!(list.get(replaced_node), Some(&"B2"));
        assert_eq!(list.to_vec(), vec!["a", "B2", "c"]);

        assert_eq!(vlc_list_remove(&mut list, first), Ok("a"));
        assert!(vlc_list_remove(&mut list, first).is_err());
        assert!(vlc_list_remove(&mut list, VlcListNode::HEAD).is_err());
        assert!(vlc_list_is_first(replaced_node, &list));
        assert!(vlc_list_is_last(last, &list));
        assert_eq!(list.to_vec(), vec!["B2", "c"]);

        // Reusing freed slot must not revive the old handle.
        let reused = vlc_list_prepend(&mut list, "z");
        assert_ne!(reused, first);
        assert_eq!(list.get(first), None);
        assert_eq!(list.to_vec(), vec!["z", "B2", "c"]);
    }

    #[test]
    fn safe_removal_during_forward_and_reverse_iteration() {
        let mut list: VlcList<i32> = (1..=6).collect();

        // Forward iteration removing even numbers using VlcListIt.
        let mut it = vlc_list_it_start(&list);
        while let Some(node) = it.next_node(&list) {
            if *list.get(node).unwrap() % 2 == 0 {
                vlc_list_remove(&mut list, node).unwrap();
            }
        }
        assert_eq!(list.to_vec(), vec![1, 3, 5]);

        // Reverse iteration using C-style step functions, removing > 1.
        let mut rev = vlc_list_it_reverse_start(&list);
        let mut visited_rev = Vec::new();
        while vlc_list_it_continue(&rev) {
            let cur = rev.current;
            let val = *vlc_list_entry(&list, cur).unwrap();
            visited_rev.push(val);
            if val > 1 {
                vlc_list_remove(&mut list, cur).unwrap();
            }
            vlc_list_it_prev(&mut rev, &list);
        }
        assert_eq!(visited_rev, vec![5, 3, 1]);
        assert_eq!(list.to_vec(), vec![1]);
    }

    #[test]
    fn double_ended_iter_move_split_and_init_reset() {
        let mut list: VlcList<i32> = [1, 2, 3, 4].into_iter().collect();
        let n1 = list.first_node().unwrap();
        let n3 = list.next_node(list.next_node(n1).unwrap()).unwrap();
        let n4 = list.last_node().unwrap();

        // Move n1 between n3 and n4 -> [2, 3, 1, 4].
        list.move_between(n1, n3, n4).unwrap();
        let mut iter = list.iter();
        assert_eq!(iter.len(), 4);
        assert_eq!(iter.next(), Some(&2));
        assert_eq!(iter.next_back(), Some(&4));
        assert_eq!(iter.next(), Some(&3));
        assert_eq!(iter.next_back(), Some(&1));
        assert_eq!(iter.next(), None);
        assert_eq!(iter.next_back(), None);

        let mut tail = list.split_off(n1).unwrap();
        assert_eq!(list.to_vec(), vec![2, 3]);
        assert_eq!(tail.to_vec(), vec![1, 4]);

        list.append_list(&mut tail);
        assert!(tail.is_empty());
        assert_eq!(list.to_vec(), vec![2, 3, 1, 4]);

        vlc_list_init(&mut list);
        assert!(list.is_empty());
        assert_eq!(list.len(), 0);
        assert_eq!(list.get(n3), None);
    }
}
