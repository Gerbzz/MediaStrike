//! Pure-Rust port of `videolan/vlc` `src/test/vector.c` (`vlc_vector` test suite).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `src/test/vector.c` (and `include/vlc_vector.h` semantics)
//! - Copyright (C) 2018 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module provides a faithful, 100% safe pure-Rust port of the `vlc_vector`
//! dynamic-array container semantics and all 14 unit tests from `src/test/vector.c`.

use std::ops::{Deref, DerefMut, Index, IndexMut};

use crate::prelude::*;

/// Minimum non-zero allocation capacity (`VLC_VECTOR_MINCAP_` in `include/vlc_vector.h`).
pub const VLC_VECTOR_MINCAP: usize = 10;

/// Safe pure-Rust equivalent of `struct VLC_VECTOR(T)` from `include/vlc_vector.h`.
///
/// Tracks the logical capacity (`cap`) according to VLC's 1.5x growth and
/// autoshrink rules while backing storage in a safe `Vec<T>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcVector<T> {
    cap: usize,
    data: Vec<T>,
}

impl<T> Default for VlcVector<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> VlcVector<T> {
    /// Creates an empty vector (`VLC_VECTOR_INITIALIZER` / `vlc_vector_init`).
    pub const fn new() -> Self {
        Self {
            cap: 0,
            data: Vec::new(),
        }
    }

    /// Returns the number of elements currently stored (`vec.size`).
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Returns `true` if the vector contains no elements.
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Returns the current logical capacity (`vec.cap`).
    pub const fn cap(&self) -> usize {
        self.cap
    }

    /// Returns a slice of the vector's contents (`vec.data`).
    pub fn as_slice(&self) -> &[T] {
        &self.data
    }

    /// Returns a mutable slice of the vector's contents (`vec.data`).
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        &mut self.data
    }

    /// Returns an iterator over shared references (`vlc_vector_foreach_ref`).
    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.data.iter()
    }

    /// Returns an iterator over mutable references.
    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, T> {
        self.data.iter_mut()
    }

    /// Returns a shared reference to the last element (`vlc_vector_last_ref`).
    pub fn last(&self) -> Option<&T> {
        self.data.last()
    }

    /// Returns a mutable reference to the last element.
    pub fn last_mut(&mut self) -> Option<&mut T> {
        self.data.last_mut()
    }

    /// Removes all elements and releases capacity (`vlc_vector_clear`).
    pub fn clear(&mut self) {
        self.data.clear();
        self.data.shrink_to_fit();
        self.cap = 0;
    }

    /// Integer multiplication by 1.5 (`vlc_vector_growsize_`).
    const fn grow_size(value: usize) -> usize {
        value.saturating_add(value >> 1)
    }

    /// Maximum allowed capacity (`vlc_vector_max_cap_`).
    const fn max_cap() -> usize {
        let elem_size = std::mem::size_of::<T>();
        let denom = if elem_size == 0 { 1 } else { elem_size };
        (usize::MAX / 2) / denom
    }

    /// Resizes the logical and backing capacity to `new_cap` (`vlc_vector_resize_`).
    fn resize_cap(&mut self, new_cap: usize) -> bool {
        if self.cap == new_cap {
            return true;
        }
        if new_cap == 0 {
            self.clear();
            return true;
        }
        if new_cap > Self::max_cap() {
            return false;
        }
        if new_cap > self.data.capacity() {
            let additional = new_cap - self.data.len();
            if self.data.try_reserve_exact(additional).is_err() {
                return false;
            }
        } else if new_cap < self.cap {
            if self.data.len() > new_cap {
                self.data.truncate(new_cap);
            }
            self.data.shrink_to(new_cap);
        }
        self.cap = new_cap;
        true
    }

    /// Ensures capacity is at least `max(mincap, VLC_VECTOR_MINCAP)` (`vlc_vector_reserve`).
    pub fn reserve(&mut self, mincap: usize) -> bool {
        let mincap = mincap.max(VLC_VECTOR_MINCAP);
        if mincap <= self.cap {
            return true;
        }
        let max_cap = Self::max_cap();
        if mincap > max_cap {
            return false;
        }
        let grown = Self::grow_size(self.cap);
        let new_cap = grown.clamp(mincap, max_cap);
        self.resize_cap(new_cap)
    }

    /// Checked variant of `reserve` returning `VlcResult<()>`.
    pub fn try_reserve(&mut self, mincap: usize) -> VlcResult<()> {
        if self.reserve(mincap) {
            Ok(())
        } else {
            Err(VlcError::NoMem)
        }
    }

    /// Shrinks capacity to match `self.len()` (`vlc_vector_shrink_to_fit`).
    pub fn shrink_to_fit(&mut self) {
        let _ = self.resize_cap(self.data.len());
    }

    /// Automatically shrinks oversized capacity after removals (`vlc_vector_autoshrink`).
    pub fn autoshrink(&mut self) {
        if self.cap <= VLC_VECTOR_MINCAP {
            return;
        }
        let target = self.data.len().saturating_add(5);
        if self.cap < Self::grow_size(target) {
            return;
        }
        let new_cap = target.max(VLC_VECTOR_MINCAP);
        let _ = self.resize_cap(new_cap);
    }

    /// Appends one element (`vlc_vector_push`).
    pub fn push(&mut self, item: T) -> bool {
        let Some(needed) = self.data.len().checked_add(1) else {
            return false;
        };
        if !self.reserve(needed) {
            return false;
        }
        self.data.push(item);
        true
    }

    /// Inserts one element at `index`, shifting subsequent items right (`vlc_vector_insert`).
    pub fn insert(&mut self, index: usize, item: T) -> bool {
        assert!(index <= self.data.len(), "insert index out of bounds");
        let Some(needed) = self.data.len().checked_add(1) else {
            return false;
        };
        if !self.reserve(needed) {
            return false;
        }
        self.data.insert(index, item);
        true
    }

    /// Appends `count` default-initialized slots at the end (`vlc_vector_push_hole`).
    pub fn push_hole(&mut self, count: usize) -> bool
    where
        T: Default,
    {
        if count == 0 {
            return true;
        }
        let Some(needed) = self.data.len().checked_add(count) else {
            return false;
        };
        if !self.reserve(needed) {
            return false;
        }
        self.data.resize_with(needed, T::default);
        true
    }

    /// Inserts `count` default-initialized slots at `index` (`vlc_vector_insert_hole`).
    pub fn insert_hole(&mut self, index: usize, count: usize) -> bool
    where
        T: Default,
    {
        assert!(index <= self.data.len(), "insert_hole index out of bounds");
        if count == 0 {
            return true;
        }
        let Some(needed) = self.data.len().checked_add(count) else {
            return false;
        };
        if !self.reserve(needed) {
            return false;
        }
        self.data
            .splice(index..index, std::iter::repeat_with(T::default).take(count));
        true
    }

    /// Appends all cloned items from `items` (`vlc_vector_push_all`).
    pub fn push_all(&mut self, items: &[T]) -> bool
    where
        T: Clone,
    {
        if items.is_empty() {
            return true;
        }
        let Some(needed) = self.data.len().checked_add(items.len()) else {
            return false;
        };
        if !self.reserve(needed) {
            return false;
        }
        self.data.extend_from_slice(items);
        true
    }

    /// Inserts all cloned items from `items` at `index` (`vlc_vector_insert_all`).
    pub fn insert_all(&mut self, index: usize, items: &[T]) -> bool
    where
        T: Clone,
    {
        assert!(index <= self.data.len(), "insert_all index out of bounds");
        if items.is_empty() {
            return true;
        }
        let Some(needed) = self.data.len().checked_add(items.len()) else {
            return false;
        };
        if !self.reserve(needed) {
            return false;
        }
        self.data.splice(index..index, items.iter().cloned());
        true
    }

    /// Removes a slice `[index .. index + count)` without shrinking (`vlc_vector_remove_slice_noshrink`).
    pub fn remove_slice_noshrink(&mut self, index: usize, count: usize) {
        assert!(count > 0, "remove_slice count must be positive");
        let end = index
            .checked_add(count)
            .expect("remove_slice range overflow");
        assert!(end <= self.data.len(), "remove_slice range out of bounds");
        self.data.drain(index..end);
    }

    /// Removes a slice `[index .. index + count)` and autoshrinks (`vlc_vector_remove_slice`).
    pub fn remove_slice(&mut self, index: usize, count: usize) {
        self.remove_slice_noshrink(index, count);
        self.autoshrink();
    }

    /// Removes one item at `index` without shrinking (`vlc_vector_remove_noshrink`).
    pub fn remove_noshrink(&mut self, index: usize) -> T {
        assert!(index < self.data.len(), "remove index out of bounds");
        self.data.remove(index)
    }

    /// Removes one item at `index` and autoshrinks (`vlc_vector_remove`).
    pub fn remove(&mut self, index: usize) -> T {
        let item = self.remove_noshrink(index);
        self.autoshrink();
        item
    }

    /// Removes the item at `index` by swapping with the last item (`vlc_vector_swap_remove`).
    pub fn swap_remove(&mut self, index: usize) -> T {
        assert!(index < self.data.len(), "swap_remove index out of bounds");
        self.data.swap_remove(index)
    }

    /// Moves a slice of `count` items starting at `index` so its new start is `target`
    /// (`vlc_vector_move_slice`).
    pub fn move_slice(&mut self, index: usize, count: usize, target: usize) {
        assert!(count > 0, "move_slice count must be positive");
        if index < target {
            let end = target
                .checked_add(count)
                .expect("move_slice target range overflow");
            assert!(end <= self.data.len(), "move_slice range out of bounds");
            self.data[index..end].rotate_left(count);
        } else if index > target {
            let end = index
                .checked_add(count)
                .expect("move_slice source range overflow");
            assert!(end <= self.data.len(), "move_slice range out of bounds");
            self.data[target..end].rotate_right(count);
        } else {
            let end = index
                .checked_add(count)
                .expect("move_slice range overflow");
            assert!(end <= self.data.len(), "move_slice range out of bounds");
        }
    }

    /// Moves the item at `index` so its new position is `target` (`vlc_vector_move`).
    pub fn move_item(&mut self, index: usize, target: usize) {
        self.move_slice(index, 1, target);
    }

    /// Returns the index of `item` as `isize`, or `-1` if not found (`vlc_vector_index_of`).
    pub fn index_of(&self, item: &T) -> isize
    where
        T: PartialEq,
    {
        match self.data.iter().position(|x| x == item) {
            Some(idx) => isize::try_from(idx).unwrap_or(-1),
            None => -1,
        }
    }
}

impl<T> Deref for VlcVector<T> {
    type Target = [T];

    fn deref(&self) -> &Self::Target {
        &self.data
    }
}

impl<T> DerefMut for VlcVector<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.data
    }
}

impl<T> Index<usize> for VlcVector<T> {
    type Output = T;

    fn index(&self, index: usize) -> &Self::Output {
        &self.data[index]
    }
}

impl<T> IndexMut<usize> for VlcVector<T> {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        &mut self.data[index]
    }
}

impl<'a, T> IntoIterator for &'a VlcVector<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.data.iter()
    }
}

impl<'a, T> IntoIterator for &'a mut VlcVector<T> {
    type Item = &'a mut T;
    type IntoIter = std::slice::IterMut<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.data.iter_mut()
    }
}

impl<T> IntoIterator for VlcVector<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        self.data.into_iter()
    }
}

/// Port of `test_vector_insert_remove` from `src/test/vector.c`.
pub fn test_vector_insert_remove() {
    let mut vec: VlcVector<i32> = VlcVector::new();

    assert!(vec.push(42));
    assert_eq!(vec[0], 42);
    assert_eq!(vec.len(), 1);
    assert_eq!(vec.last().copied(), Some(42));
    assert_eq!(vec.last(), Some(&42));

    assert!(vec.push(37));
    assert_eq!(vec.len(), 2);
    assert_eq!(vec[0], 42);
    assert_eq!(vec[1], 37);

    assert!(vec.insert(1, 100));
    assert_eq!(vec.len(), 3);
    assert_eq!(vec[0], 42);
    assert_eq!(vec[1], 100);
    assert_eq!(vec[2], 37);

    assert!(vec.push(77));
    assert_eq!(vec.len(), 4);
    assert_eq!(vec[0], 42);
    assert_eq!(vec[1], 100);
    assert_eq!(vec[2], 37);
    assert_eq!(vec[3], 77);

    vec.remove(1);
    assert_eq!(vec.len(), 3);
    assert_eq!(vec[0], 42);
    assert_eq!(vec[1], 37);
    assert_eq!(vec[2], 77);
    assert_eq!(vec.last().copied(), Some(77));
    assert_eq!(vec.last(), Some(&77));

    vec.clear();
    assert_eq!(vec.len(), 0);
}

/// Port of `test_vector_push_array` from `src/test/vector.c`.
pub fn test_vector_push_array() {
    let mut vec: VlcVector<i32> = VlcVector::new();

    assert!(vec.push(3));
    assert!(vec.push(14));
    assert!(vec.push(15));
    assert!(vec.push(92));
    assert!(vec.push(65));
    assert_eq!(vec.len(), 5);

    let items = [1, 2, 3, 4, 5, 6, 7, 8];
    assert!(vec.push_all(&items));

    let items_hole = [7, 6, 5, 4, 3, 2, 1, 0];
    assert!(vec.push_hole(8));
    let len = vec.len();
    for (i, &val) in items_hole.iter().enumerate() {
        vec[len - 8 + i] = val;
    }

    assert_eq!(vec.len(), 21);
    assert_eq!(
        vec.as_slice(),
        &[3, 14, 15, 92, 65, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0]
    );
}

/// Port of `test_vector_insert_array` from `src/test/vector.c`.
pub fn test_vector_insert_array() {
    let mut vec: VlcVector<i32> = VlcVector::new();

    assert!(vec.push(3));
    assert!(vec.push(14));
    assert!(vec.push(15));
    assert!(vec.push(92));
    assert!(vec.push(65));
    assert_eq!(vec.len(), 5);

    let items = [1, 2, 3, 4, 5, 6, 7, 8];
    assert!(vec.insert_all(3, &items));
    assert_eq!(vec.len(), 13);
    assert_eq!(
        vec.as_slice(),
        &[3, 14, 15, 1, 2, 3, 4, 5, 6, 7, 8, 92, 65]
    );
}

/// Port of `test_vector_remove_slice` from `src/test/vector.c`.
pub fn test_vector_remove_slice() {
    let mut vec: VlcVector<i32> = VlcVector::new();

    for i in 0..100 {
        assert!(vec.push(i));
    }
    assert_eq!(vec.len(), 100);

    vec.remove_slice(32, 60);
    assert_eq!(vec.len(), 40);
    assert_eq!(vec[31], 31);
    assert_eq!(vec[32], 92);
}

/// Port of `test_vector_swap_remove` from `src/test/vector.c`.
pub fn test_vector_swap_remove() {
    let mut vec: VlcVector<i32> = VlcVector::new();

    assert!(vec.push(3));
    assert!(vec.push(14));
    assert!(vec.push(15));
    assert!(vec.push(92));
    assert!(vec.push(65));
    assert_eq!(vec.len(), 5);

    vec.swap_remove(1);
    assert_eq!(vec.len(), 4);
    assert_eq!(vec.as_slice(), &[3, 65, 15, 92]);
}

/// Port of `test_vector_index_of` from `src/test/vector.c`.
pub fn test_vector_index_of() {
    let mut vec: VlcVector<i32> = VlcVector::new();

    for i in 0..10 {
        assert!(vec.push(i));
    }

    assert_eq!(vec.index_of(&0), 0);
    assert_eq!(vec.index_of(&1), 1);
    assert_eq!(vec.index_of(&4), 4);
    assert_eq!(vec.index_of(&9), 9);
    assert_eq!(vec.index_of(&12), -1);
}

/// Port of `test_vector_foreach` from `src/test/vector.c`.
pub fn test_vector_foreach() {
    let mut vec: VlcVector<i32> = VlcVector::new();

    for i in 0..10 {
        assert!(vec.push(i));
    }

    let mut count = 0;
    for &item in &vec {
        assert_eq!(item, count);
        count += 1;
    }
    assert_eq!(count, 10);

    count = 0;
    for item_ref in vec.iter() {
        assert_eq!(*item_ref, count);
        assert!(std::ptr::eq(item_ref, &vec[count as usize]));
        count += 1;
    }
    assert_eq!(count, 10);
}

/// Port of `test_vector_grow` from `src/test/vector.c`.
pub fn test_vector_grow() {
    let mut vec: VlcVector<i32> = VlcVector::new();

    for i in 0..50 {
        assert!(vec.push(i));
    }
    assert!(vec.cap() >= 50);
    assert_eq!(vec.len(), 50);

    for i in 0..25 {
        assert!(vec.insert(20, i));
    }
    assert!(vec.cap() >= 75);
    assert_eq!(vec.len(), 75);

    for i in 0..25 {
        assert!(vec.insert(0, i));
    }
    assert!(vec.cap() >= 100);
    assert_eq!(vec.len(), 100);

    for _ in 0..50 {
        vec.remove(20);
    }
    assert!(vec.cap() >= 50);
    assert_eq!(vec.len(), 50);

    for _ in 0..25 {
        vec.remove(0);
    }
    assert!(vec.cap() >= 25);
    assert_eq!(vec.len(), 25);

    for i in (0..=24).rev() {
        vec.remove(i);
    }
    assert_eq!(vec.len(), 0);
}

/// Port of `test_vector_exp_growth` from `src/test/vector.c`.
pub fn test_vector_exp_growth() {
    let mut vec: VlcVector<i32> = VlcVector::new();

    let mut old_cap = vec.cap();
    let mut realloc_count = 0usize;
    for i in 0..10_000 {
        assert!(vec.push(i));
        if vec.cap() != old_cap {
            realloc_count += 1;
            old_cap = vec.cap();
        }
    }

    // Expected growth factor of 1.5: ln(10000) / ln(1.5) ~= 23.
    assert!(realloc_count <= 23);

    realloc_count = 0;
    for i in (0..10_000).rev() {
        vec.remove(i);
        if vec.cap() != old_cap {
            realloc_count += 1;
            old_cap = vec.cap();
        }
    }

    assert!(realloc_count <= 23);
    assert!(realloc_count > 0);
}

/// Port of `test_vector_reserve` from `src/test/vector.c`.
pub fn test_vector_reserve() {
    let mut vec: VlcVector<i32> = VlcVector::new();

    assert!(vec.reserve(800));
    assert!(vec.cap() >= 800);
    assert_eq!(vec.len(), 0);

    let initial_cap = vec.cap();
    for i in 0..800 {
        assert!(vec.push(i));
        assert_eq!(vec.cap(), initial_cap);
    }
}

/// Port of `test_vector_shrink_to_fit` from `src/test/vector.c`.
pub fn test_vector_shrink_to_fit() {
    let mut vec: VlcVector<i32> = VlcVector::new();

    assert!(vec.reserve(800));
    for i in 0..250 {
        assert!(vec.push(i));
    }

    assert!(vec.cap() >= 800);
    assert_eq!(vec.len(), 250);

    vec.shrink_to_fit();
    assert_eq!(vec.cap(), 250);
    assert_eq!(vec.len(), 250);
}

/// Port of `test_vector_move` from `src/test/vector.c`.
pub fn test_vector_move() {
    let mut vec: VlcVector<i32> = VlcVector::new();

    for i in 0..7 {
        assert!(vec.push(i));
    }

    // Move item at 1 so that its new position is 4.
    vec.move_item(1, 4);

    assert_eq!(vec.len(), 7);
    assert_eq!(vec.as_slice(), &[0, 2, 3, 4, 1, 5, 6]);
}

/// Port of `test_vector_move_slice_forward` from `src/test/vector.c`.
pub fn test_vector_move_slice_forward() {
    let mut vec: VlcVector<i32> = VlcVector::new();

    for i in 0..10 {
        assert!(vec.push(i));
    }

    // Move slice {2, 3, 4, 5} so that its new position is 5.
    vec.move_slice(2, 4, 5);

    assert_eq!(vec.len(), 10);
    assert_eq!(vec.as_slice(), &[0, 1, 6, 7, 8, 2, 3, 4, 5, 9]);
}

/// Port of `test_vector_move_slice_backward` from `src/test/vector.c`.
pub fn test_vector_move_slice_backward() {
    let mut vec: VlcVector<i32> = VlcVector::new();

    for i in 0..10 {
        assert!(vec.push(i));
    }

    // Move slice {5, 6, 7} so that its new position is 2.
    vec.move_slice(5, 3, 2);

    assert_eq!(vec.len(), 10);
    assert_eq!(vec.as_slice(), &[0, 1, 5, 6, 7, 2, 3, 4, 8, 9]);
}

/// Runs the complete `src/test/vector.c` test suite (`main` in upstream).
pub fn run_all_tests() -> VlcResult<()> {
    test_vector_insert_remove();
    test_vector_push_array();
    test_vector_insert_array();
    test_vector_remove_slice();
    test_vector_swap_remove();
    test_vector_move();
    test_vector_move_slice_forward();
    test_vector_move_slice_backward();
    test_vector_index_of();
    test_vector_foreach();
    test_vector_grow();
    test_vector_exp_growth();
    test_vector_reserve();
    test_vector_shrink_to_fit();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_vector_c_full_suite() {
        assert_eq!(run_all_tests(), Ok(()));
    }

    #[test]
    fn vector_insert_remove_and_holes() {
        test_vector_insert_remove();
        test_vector_push_array();
        test_vector_insert_array();
        test_vector_remove_slice();
        test_vector_swap_remove();
    }

    #[test]
    fn vector_move_and_search() {
        test_vector_move();
        test_vector_move_slice_forward();
        test_vector_move_slice_backward();
        test_vector_index_of();
        test_vector_foreach();
    }

    #[test]
    fn vector_capacity_and_edge_cases() {
        test_vector_grow();
        test_vector_exp_growth();
        test_vector_reserve();
        test_vector_shrink_to_fit();

        let mut empty: VlcVector<i32> = VlcVector::new();
        assert!(empty.try_reserve(16).is_ok());
        assert_eq!(empty.cap(), 16);
        assert_eq!(empty.index_of(&99), -1);
        empty.shrink_to_fit();
        assert_eq!(empty.cap(), 0);
        assert!(!empty.reserve(usize::MAX));
    }
}
