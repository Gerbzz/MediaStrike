//! Pure-Rust port of `videolan/vlc` `src/test/list.c`.
//!
//! Upstream provenance:
//! - File: `src/test/list.c` ("Test for vlc_list")
//! - Copyright (C) 2018 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module provides a safe, self-contained pure-Rust doubly-linked circular
//! list (`VlcList<T>`) and safe deletion-tolerant forward/reverse iterators
//! (`VlcListIt`) mirroring `vlc_list` / `vlc_list.h`, together with the full
//! test suite from `src/test/list.c`.

use crate::prelude::*;

const HEAD_INDEX: usize = 0;

/// Opaque handle to an element stored inside a [`VlcList`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ListNodeId(pub usize);

#[derive(Debug, Clone)]
struct ListSlot<T> {
    prev: usize,
    next: usize,
    value: Option<T>,
}

/// Safe, circular doubly-linked list mirroring `struct vlc_list` from `vlc_list.h`.
///
/// Slot `0` serves as the sentinel list head (`head.prev` points to the tail and
/// `head.next` points to the first element, or both point to `0` when empty).
#[derive(Debug, Clone)]
pub struct VlcList<T> {
    slots: Vec<ListSlot<T>>,
    free_list: Vec<usize>,
    len: usize,
}

impl<T> Default for VlcList<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// Cursor state mirroring `struct vlc_list_it` for safe iteration while removing
/// the current element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VlcListIt {
    pub head: usize,
    pub current: usize,
    pub next: usize,
}

impl VlcListIt {
    /// Returns `true` if the iterator has not yet circled back to the sentinel head.
    pub const fn should_continue(&self) -> bool {
        self.current != self.head
    }

    /// Returns the [`ListNodeId`] of the current element, or `None` if at the head.
    pub const fn current_id(&self) -> Option<ListNodeId> {
        if self.current == self.head {
            None
        } else {
            Some(ListNodeId(self.current))
        }
    }
}

impl<T> VlcList<T> {
    /// Creates and initializes an empty list (`vlc_list_init`).
    pub fn new() -> Self {
        Self {
            slots: vec![ListSlot {
                prev: HEAD_INDEX,
                next: HEAD_INDEX,
                value: None,
            }],
            free_list: Vec::new(),
            len: 0,
        }
    }

    /// Reinitializes the list to empty, dropping any existing elements (`vlc_list_init`).
    pub fn init(&mut self) {
        self.slots.truncate(1);
        self.slots[HEAD_INDEX].prev = HEAD_INDEX;
        self.slots[HEAD_INDEX].next = HEAD_INDEX;
        self.slots[HEAD_INDEX].value = None;
        self.free_list.clear();
        self.len = 0;
    }

    /// Returns `true` if the list contains no elements (`vlc_list_is_empty`).
    pub fn is_empty(&self) -> bool {
        self.slots[HEAD_INDEX].next == HEAD_INDEX
    }

    /// Returns the number of elements currently in the list.
    pub fn len(&self) -> usize {
        self.len
    }

    fn alloc_slot(&mut self, value: T) -> usize {
        if let Some(idx) = self.free_list.pop() {
            self.slots[idx].value = Some(value);
            idx
        } else {
            let idx = self.slots.len();
            self.slots.push(ListSlot {
                prev: HEAD_INDEX,
                next: HEAD_INDEX,
                value: Some(value),
            });
            idx
        }
    }

    fn is_active_index(&self, idx: usize) -> bool {
        idx != HEAD_INDEX
            && idx < self.slots.len()
            && self.slots[idx].value.is_some()
    }

    /// Inserts `node` between `prev` and `next` (`vlc_list_add_between`).
    fn add_between(&mut self, node: usize, prev: usize, next: usize) {
        self.slots[node].prev = prev;
        self.slots[node].next = next;
        self.slots[prev].next = node;
        self.slots[next].prev = node;
        self.len += 1;
    }

    /// Inserts `value` after `prev` (`vlc_list_add_after`).
    pub fn add_after(&mut self, value: T, prev: ListNodeId) -> Option<ListNodeId> {
        if prev.0 != HEAD_INDEX && !self.is_active_index(prev.0) {
            return None;
        }
        let node = self.alloc_slot(value);
        let next = self.slots[prev.0].next;
        self.add_between(node, prev.0, next);
        Some(ListNodeId(node))
    }

    /// Inserts `value` before `next` (`vlc_list_add_before`).
    pub fn add_before(&mut self, value: T, next: ListNodeId) -> Option<ListNodeId> {
        if next.0 != HEAD_INDEX && !self.is_active_index(next.0) {
            return None;
        }
        let node = self.alloc_slot(value);
        let prev = self.slots[next.0].prev;
        self.add_between(node, prev, next.0);
        Some(ListNodeId(node))
    }

    /// Appends an element to the back of the list (`vlc_list_append`).
    pub fn append(&mut self, value: T) -> ListNodeId {
        let node = self.alloc_slot(value);
        let prev = self.slots[HEAD_INDEX].prev;
        self.add_between(node, prev, HEAD_INDEX);
        ListNodeId(node)
    }

    /// Prepends an element to the front of the list (`vlc_list_prepend`).
    pub fn prepend(&mut self, value: T) -> ListNodeId {
        let node = self.alloc_slot(value);
        let next = self.slots[HEAD_INDEX].next;
        self.add_between(node, HEAD_INDEX, next);
        ListNodeId(node)
    }

    /// Removes the specified element from the list and returns its value (`vlc_list_remove`).
    pub fn remove(&mut self, id: ListNodeId) -> Option<T> {
        if !self.is_active_index(id.0) {
            return None;
        }
        let prev = self.slots[id.0].prev;
        let next = self.slots[id.0].next;
        self.slots[prev].next = next;
        self.slots[next].prev = prev;
        self.slots[id.0].prev = HEAD_INDEX;
        self.slots[id.0].next = HEAD_INDEX;
        let value = self.slots[id.0].value.take();
        self.free_list.push(id.0);
        self.len = self.len.saturating_sub(1);
        value
    }

    /// Replaces `original` in place with `substitute`, returning the old value (`vlc_list_replace`).
    pub fn replace(&mut self, original: ListNodeId, substitute: T) -> Option<(ListNodeId, T)> {
        if !self.is_active_index(original.0) {
            return None;
        }
        let prev = self.slots[original.0].prev;
        let next = self.slots[original.0].next;
        let new_idx = self.alloc_slot(substitute);
        self.slots[new_idx].prev = prev;
        self.slots[new_idx].next = next;
        self.slots[prev].next = new_idx;
        self.slots[next].prev = new_idx;

        self.slots[original.0].prev = HEAD_INDEX;
        self.slots[original.0].next = HEAD_INDEX;
        let old = self.slots[original.0].value.take()?;
        self.free_list.push(original.0);
        Some((ListNodeId(new_idx), old))
    }

    /// Checks whether `id` is the first element in the list (`vlc_list_is_first`).
    pub fn is_first(&self, id: ListNodeId) -> bool {
        self.is_active_index(id.0) && self.slots[id.0].prev == HEAD_INDEX
    }

    /// Checks whether `id` is the last element in the list (`vlc_list_is_last`).
    pub fn is_last(&self, id: ListNodeId) -> bool {
        self.is_active_index(id.0) && self.slots[id.0].next == HEAD_INDEX
    }

    /// Returns the first node handle, or `None` if empty (`vlc_list_first_entry_or_null`).
    pub fn first_entry_or_null(&self) -> Option<ListNodeId> {
        if self.is_empty() {
            None
        } else {
            Some(ListNodeId(self.slots[HEAD_INDEX].next))
        }
    }

    /// Returns the last node handle, or `None` if empty (`vlc_list_last_entry_or_null`).
    pub fn last_entry_or_null(&self) -> Option<ListNodeId> {
        if self.is_empty() {
            None
        } else {
            Some(ListNodeId(self.slots[HEAD_INDEX].prev))
        }
    }

    /// Returns the previous node handle before `id`, or `None` if `id` is first (`vlc_list_prev_entry_or_null`).
    pub fn prev_entry_or_null(&self, id: ListNodeId) -> Option<ListNodeId> {
        if !self.is_active_index(id.0) || self.is_first(id) {
            None
        } else {
            Some(ListNodeId(self.slots[id.0].prev))
        }
    }

    /// Returns the next node handle after `id`, or `None` if `id` is last (`vlc_list_next_entry_or_null`).
    pub fn next_entry_or_null(&self, id: ListNodeId) -> Option<ListNodeId> {
        if !self.is_active_index(id.0) || self.is_last(id) {
            None
        } else {
            Some(ListNodeId(self.slots[id.0].next))
        }
    }

    /// Returns a shared reference to the element at `id` (`vlc_list_entry`).
    pub fn get(&self, id: ListNodeId) -> Option<&T> {
        if self.is_active_index(id.0) {
            self.slots[id.0].value.as_ref()
        } else {
            None
        }
    }

    /// Returns a mutable reference to the element at `id`.
    pub fn get_mut(&mut self, id: ListNodeId) -> Option<&mut T> {
        if self.is_active_index(id.0) {
            self.slots[id.0].value.as_mut()
        } else {
            None
        }
    }

    /// Starts a forward cursor over the list (`vlc_list_it_start`).
    pub fn it_start(&self) -> VlcListIt {
        let first = self.slots[HEAD_INDEX].next;
        VlcListIt {
            head: HEAD_INDEX,
            current: first,
            next: self.slots[first].next,
        }
    }

    /// Starts a reverse cursor over the list (`vlc_list_it_reverse_start`).
    pub fn it_reverse_start(&self) -> VlcListIt {
        let first = self.slots[HEAD_INDEX].prev;
        VlcListIt {
            head: HEAD_INDEX,
            current: first,
            next: self.slots[first].prev,
        }
    }

    /// Advances a forward cursor (`vlc_list_it_next`).
    pub fn it_next(&self, it: &mut VlcListIt) {
        let next = it.next;
        it.current = next;
        it.next = self.slots[next].next;
    }

    /// Advances a reverse cursor (`vlc_list_it_prev`).
    pub fn it_prev(&self, it: &mut VlcListIt) {
        let next = it.next;
        it.current = next;
        it.next = self.slots[next].prev;
    }

    /// Iterates forward, allowing the callback to inspect or safely remove the current node
    /// (`vlc_list_foreach`).
    pub fn foreach_mut<F>(&mut self, mut f: F) -> VlcResult<()>
    where
        F: FnMut(&mut Self, ListNodeId) -> VlcResult<()>,
    {
        let mut it = self.it_start();
        while it.should_continue() {
            let id = ListNodeId(it.current);
            f(self, id)?;
            self.it_next(&mut it);
        }
        Ok(())
    }

    /// Iterates in reverse, allowing the callback to inspect or safely remove the current node
    /// (`vlc_list_reverse_foreach`).
    pub fn reverse_foreach_mut<F>(&mut self, mut f: F) -> VlcResult<()>
    where
        F: FnMut(&mut Self, ListNodeId) -> VlcResult<()>,
    {
        let mut it = self.it_reverse_start();
        while it.should_continue() {
            let id = ListNodeId(it.current);
            f(self, id)?;
            self.it_prev(&mut it);
        }
        Ok(())
    }
}

/// Test element structure mirroring `struct test_elem` in `src/test/list.c`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TestElem {
    pub i: i32,
}

/// Constructs a [`TestElem`] mirroring `make_elem(int i)` in `src/test/list.c`.
pub const fn make_elem(i: i32) -> TestElem {
    TestElem { i }
}

fn check(cond: bool, msg: &str) -> VlcResult<()> {
    if cond {
        Ok(())
    } else {
        Err(VlcError::Generic(msg.to_string()))
    }
}

/// Executes the full test sequence from `main()` in `src/test/list.c`.
pub fn run_list_tests() -> VlcResult<()> {
    let mut list: VlcList<TestElem> = VlcList::new();

    list.init();
    list.foreach_mut(|_, _| check(false, "no iteration on an empty list"))?;
    list.reverse_foreach_mut(|_, _| check(false, "no reverse iteration on an empty list"))?;
    check(list.is_empty(), "empty list must report is_empty");

    // List can be reinitialized.
    list.init();
    list.prepend(make_elem(1));

    let mut count = 0;
    list.foreach_mut(|l, id| {
        let elem = l.get(id).ok_or_else(|| VlcError::Generic("missing elem".into()))?;
        check(elem.i == 1, "single prepended element must equal 1")?;
        count += 1;
        Ok(())
    })?;
    check(count == 1, "forward count after single prepend must be 1")?;

    count = 0;
    list.reverse_foreach_mut(|l, id| {
        let elem = l.get(id).ok_or_else(|| VlcError::Generic("missing elem".into()))?;
        check(elem.i == 1, "single prepended element in reverse must equal 1")?;
        count += 1;
        Ok(())
    })?;
    check(count == 1, "reverse count after single prepend must be 1")?;

    let back = list.append(make_elem(2));
    count = 0;
    list.foreach_mut(|l, id| {
        let elem = l.get(id).ok_or_else(|| VlcError::Generic("missing elem".into()))?;
        check(elem.i == count + 1, "append order mismatch")?;
        count += 1;
        Ok(())
    })?;
    check(count == 2, "forward count after append must be 2")?;

    count = 0;
    list.reverse_foreach_mut(|l, id| {
        let elem = l.get(id).ok_or_else(|| VlcError::Generic("missing elem".into()))?;
        check(elem.i == 2 - count, "reverse order mismatch")?;
        count += 1;
        Ok(())
    })?;
    check(count == 2, "reverse count after append must be 2")?;

    list.prepend(make_elem(3));
    let tail = list
        .last_entry_or_null()
        .ok_or_else(|| VlcError::Generic("missing tail".into()))?;
    check(tail == back, "tail handle must match appended back handle")?;
    let removed_back = list.remove(tail);
    check(
        removed_back == Some(make_elem(2)),
        "removed tail element must have i == 2",
    )?;

    count = 0;
    list.foreach_mut(|l, id| {
        let elem = l.get(id).ok_or_else(|| VlcError::Generic("missing elem".into()))?;
        let expected = if count != 0 { 1 } else { 3 };
        check(elem.i == expected, "elements after prepend(3) and tail removal")?;
        count += 1;
        Ok(())
    })?;
    check(count == 2, "count after removing back must be 2")?;

    list.foreach_mut(|l, id| {
        check(l.remove(id).is_some(), "forward remove during iteration must succeed")
    })?;
    check(list.is_empty(), "list must be empty after forward drain")?;

    list.prepend(make_elem(3));
    list.reverse_foreach_mut(|l, id| {
        check(l.remove(id).is_some(), "reverse remove during iteration must succeed")
    })?;
    check(list.is_empty(), "list must be empty after reverse drain")?;

    // Create a list from 10 to 30 (exclusive), inserting the 10 last elements first.
    for i in 20..30 {
        list.append(make_elem(i));
    }
    for i in (10..20).rev() {
        list.prepend(make_elem(i));
    }

    count = 0;
    list.foreach_mut(|l, id| {
        let elem = l.get(id).ok_or_else(|| VlcError::Generic("missing elem".into()))?;
        check(elem.i == count + 10, "range 10..30 foreach mismatch")?;
        count += 1;
        Ok(())
    })?;
    check(count == 20, "range 10..30 count must be 20")?;

    count = 0;
    let mut cur = list.first_entry_or_null();
    while let Some(id) = cur {
        let elem = list.get(id).ok_or_else(|| VlcError::Generic("missing elem".into()))?;
        check(elem.i == count + 10, "first/next cursor mismatch")?;
        count += 1;
        cur = list.next_entry_or_null(id);
    }
    check(count == 20, "first/next cursor count must be 20")?;

    count = 0;
    let mut cur = list.last_entry_or_null();
    while let Some(id) = cur {
        let elem = list.get(id).ok_or_else(|| VlcError::Generic("missing elem".into()))?;
        check(elem.i == 29 - count, "last/prev cursor mismatch")?;
        count += 1;
        cur = list.prev_entry_or_null(id);
    }
    check(count == 20, "last/prev cursor count must be 20")?;

    count = 0;
    list.foreach_mut(|l, id| {
        if (count & 1) != 0 {
            check(l.remove(id).is_some(), "odd-index removal must succeed")?;
        }
        count += 1;
        Ok(())
    })?;
    check(count == 20, "odd-index pass must visit all 20 elements")?;

    count = 0;
    list.foreach_mut(|l, id| {
        let elem = l.get(id).ok_or_else(|| VlcError::Generic("missing elem".into()))?;
        check(elem.i == count * 2 + 10, "remaining even elements mismatch")?;
        check(l.remove(id).is_some(), "final drain removal must succeed")?;
        count += 1;
        Ok(())
    })?;
    check(count == 10, "final drain must visit 10 elements")?;
    check(list.is_empty(), "list must be empty after final drain")?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_vlc_list_test_suite_passes() {
        assert_eq!(run_list_tests(), Ok(()));
    }

    #[test]
    fn empty_and_reinit_behavior() {
        let mut list: VlcList<TestElem> = VlcList::new();
        assert!(list.is_empty());
        assert_eq!(list.len(), 0);
        assert_eq!(list.first_entry_or_null(), None);
        assert_eq!(list.last_entry_or_null(), None);

        let id = list.append(make_elem(42));
        assert!(!list.is_empty());
        assert_eq!(list.len(), 1);
        assert!(list.is_first(id));
        assert!(list.is_last(id));
        assert_eq!(list.prev_entry_or_null(id), None);
        assert_eq!(list.next_entry_or_null(id), None);

        list.init();
        assert!(list.is_empty());
        assert_eq!(list.len(), 0);
        assert_eq!(list.get(id), None);
    }

    #[test]
    fn add_before_after_replace_and_double_remove_safety() {
        let mut list: VlcList<TestElem> = VlcList::new();
        let first = list.append(make_elem(10));
        let last = list.append(make_elem(30));
        let mid = list.add_after(make_elem(20), first).expect("valid prev");
        let before_first = list.add_before(make_elem(5), first).expect("valid next");

        assert_eq!(list.first_entry_or_null(), Some(before_first));
        assert_eq!(list.last_entry_or_null(), Some(last));
        assert_eq!(list.next_entry_or_null(first), Some(mid));
        assert_eq!(list.prev_entry_or_null(last), Some(mid));

        let (mid_replaced, old) = list.replace(mid, make_elem(25)).expect("valid replace");
        assert_eq!(old, make_elem(20));
        assert_eq!(list.get(mid), None);
        assert_eq!(list.get(mid_replaced), Some(&make_elem(25)));
        assert_eq!(list.len(), 4);

        assert_eq!(list.remove(mid_replaced), Some(make_elem(25)));
        // Double removal is a safe no-op returning None.
        assert_eq!(list.remove(mid_replaced), None);
        assert_eq!(list.len(), 3);
    }
}
