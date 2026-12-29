//! Pure-Rust port of `videolan/vlc` `include/vlc_vector.h`.
//!
//! Provenance: `videolan/vlc` `include/vlc_vector.h` (LGPL-2.1-or-later / GPL-2.0-or-later).
//! Copyright (C) 2018 VLC authors and VideoLAN.
//!
//! Provides `VlcVector<T>`, a dynamic array mirroring VLC's `VLC_VECTOR` growth
//! factor (1.5x), minimum initial capacity (`VLC_VECTOR_MINCAP = 10`), automatic
//! hysteresis shrinking (`autoshrink`), hole insertion, in-place slice moves via
//! three-reversal rotation, O(1) swap-removal, and search helpers in 100% safe Rust.

use std::fmt;
use std::ops::{Index, IndexMut};
use std::slice::{Iter, IterMut};

use crate::prelude::{VlcError, VlcResult};

/// Minimal allocation capacity, in number of items (`VLC_VECTOR_MINCAP_`).
pub const VLC_VECTOR_MINCAP: usize = 10;

/// Returns the smaller of two `usize` values (`vlc_vector_min_`).
#[inline]
pub const fn vlc_vector_min(a: usize, b: usize) -> usize {
    if a < b { a } else { b }
}

/// Returns the larger of two `usize` values (`vlc_vector_max_`).
#[inline]
pub const fn vlc_vector_max(a: usize, b: usize) -> usize {
    if a > b { a } else { b }
}

/// Clamps `x` to `[min, max]` (`vlc_vector_between_`).
#[inline]
pub const fn vlc_vector_between(x: usize, min: usize, max: usize) -> usize {
    vlc_vector_max(min, vlc_vector_min(max, x))
}

/// Computes the 1.5x growth capacity (`value + (value >> 1)`) (`vlc_vector_growsize_`).
#[inline]
pub const fn vlc_vector_growsize(value: usize) -> usize {
    value.saturating_add(value >> 1)
}

/// Returns the maximum capacity for elements of type `T` (`vlc_vector_max_cap_`).
///
/// Mirrors `SIZE_MAX / 2 / sizeof(T)` so signed index differences and `1.5x`
/// growth calculations cannot overflow `isize`/`usize`.
#[inline]
pub const fn vlc_vector_max_cap<T>() -> usize {
    let elem_size = std::mem::size_of::<T>();
    if elem_size == 0 {
        usize::MAX / 2
    } else {
        (usize::MAX / 2) / elem_size
    }
}

/// Reverses a mutable slice in place (`vlc_vector_reverse_array_`).
#[inline]
pub fn vlc_vector_reverse_slice<T>(slice: &mut [T]) {
    let len = slice.len();
    for i in 0..(len / 2) {
        slice.swap(i, len - i - 1);
    }
}

/// Left-rotates `slice` in place by `distance` elements using the three-reversal
/// algorithm (`vlc_vector_rotate_array_left_`).
///
/// For example, left-rotating `[1, 2, 3, 4, 5, 6]` by `4` yields `[5, 6, 1, 2, 3, 4]`.
#[inline]
pub fn vlc_vector_rotate_left<T>(slice: &mut [T], distance: usize) {
    let len = slice.len();
    if len == 0 {
        return;
    }
    let d = distance % len;
    if d == 0 {
        return;
    }
    vlc_vector_reverse_slice(&mut slice[..d]);
    vlc_vector_reverse_slice(&mut slice[d..]);
    vlc_vector_reverse_slice(slice);
}

/// Right-rotates `slice` in place by `distance` elements (`vlc_vector_rotate_array_right_`).
///
/// For example, right-rotating `[1, 2, 3, 4, 5, 6]` by `2` yields `[5, 6, 1, 2, 3, 4]`.
#[inline]
pub fn vlc_vector_rotate_right<T>(slice: &mut [T], distance: usize) {
    let len = slice.len();
    if len == 0 {
        return;
    }
    let d = distance % len;
    if d == 0 {
        return;
    }
    vlc_vector_rotate_left(slice, len - d);
}

/// Moves the contiguous slice `array[index .. index + count]` in place so that
/// its first item lands at `target` (`vlc_vector_move_`).
///
/// Returns `Err(VlcError::InvalidArg)` if `index + count > array.len()` or
/// `target + count > array.len()`.
pub fn vlc_vector_move<T>(
    array: &mut [T],
    index: usize,
    count: usize,
    target: usize,
) -> VlcResult<()> {
    let len = array.len();
    match index.checked_add(count) {
        Some(end) if end <= len => {}
        _ => {
            return Err(VlcError::InvalidArg(format!(
                "source slice [{index}..+{count}] out of bounds for len {len}"
            )));
        }
    }
    match target.checked_add(count) {
        Some(end) if end <= len => {}
        _ => {
            return Err(VlcError::InvalidArg(format!(
                "target slice [{target}..+{count}] out of bounds for len {len}"
            )));
        }
    }
    if count == 0 || index == target {
        return Ok(());
    }
    if index < target {
        let span = target - index + count;
        vlc_vector_rotate_left(&mut array[index..index + span], count);
    } else {
        let span = index - target + count;
        vlc_vector_rotate_right(&mut array[target..target + span], count);
    }
    Ok(())
}

/// Dynamic array matching the semantics of VLC's `VLC_VECTOR(type)`.
///
/// Maintains VLC's minimum allocation capacity (`VLC_VECTOR_MINCAP = 10`),
/// 1.5x exponential growth capped at `vlc_vector_max_cap::<T>()`, and automatic
/// shrink hysteresis (`autoshrink`).
#[derive(Clone, Eq, PartialEq)]
pub struct VlcVector<T> {
    data: Vec<T>,
}

impl<T> Default for VlcVector<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: fmt::Debug> fmt::Debug for VlcVector<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcVector")
            .field("cap", &self.cap())
            .field("size", &self.size())
            .field("data", &self.data)
            .finish()
    }
}

impl<T> VlcVector<T> {
    /// Creates an empty vector (`VLC_VECTOR_INITIALIZER`).
    #[inline]
    pub const fn new() -> Self {
        Self { data: Vec::new() }
    }

    /// Re-initializes the vector to an empty state, freeing any backing buffer
    /// (`vlc_vector_init`).
    #[inline]
    pub fn init(&mut self) {
        self.data = Vec::new();
    }

    /// Destroys the vector contents and releases the backing allocation
    /// (`vlc_vector_destroy`).
    #[inline]
    pub fn destroy(&mut self) {
        self.data = Vec::new();
    }

    /// Clears all items from the vector and resets capacity to 0
    /// (`vlc_vector_clear`).
    #[inline]
    pub fn clear(&mut self) {
        self.data = Vec::new();
    }

    /// Returns the number of elements currently stored (`vec.size`).
    #[inline]
    pub fn size(&self) -> usize {
        self.data.len()
    }

    /// Alias for [`Self::size`].
    #[inline]
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Returns the currently allocated capacity in elements (`vec.cap`).
    #[inline]
    pub fn cap(&self) -> usize {
        self.data.capacity()
    }

    /// Alias for [`Self::cap`].
    #[inline]
    pub fn capacity(&self) -> usize {
        self.data.capacity()
    }

    /// Returns `true` if the vector contains no elements.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Returns an immutable slice over the stored elements (`vec.data`).
    #[inline]
    pub fn data(&self) -> &[T] {
        &self.data
    }

    /// Returns a mutable slice over the stored elements (`vec.data`).
    #[inline]
    pub fn data_mut(&mut self) -> &mut [T] {
        &mut self.data
    }

    /// Alias for [`Self::data`].
    #[inline]
    pub fn as_slice(&self) -> &[T] {
        &self.data
    }

    /// Alias for [`Self::data_mut`].
    #[inline]
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        &mut self.data
    }

    /// Returns a reference to the element at `index`, if in bounds.
    #[inline]
    pub fn get(&self, index: usize) -> Option<&T> {
        self.data.get(index)
    }

    /// Returns a mutable reference to the element at `index`, if in bounds.
    #[inline]
    pub fn get_mut(&mut self, index: usize) -> Option<&mut T> {
        self.data.get_mut(index)
    }

    /// Increases capacity to at least `max(mincap, VLC_VECTOR_MINCAP)` using
    /// VLC's 1.5x growth rule (`vlc_vector_reserve`).
    ///
    /// Leaves the vector untouched and returns `Err(VlcError::NoMem)` if
    /// `mincap` exceeds `vlc_vector_max_cap::<T>()` or allocation fails.
    pub fn reserve(&mut self, mincap: usize) -> VlcResult<()> {
        let effective_min = vlc_vector_max(mincap, VLC_VECTOR_MINCAP);
        let cur_cap = self.data.capacity();
        if effective_min <= cur_cap {
            return Ok(());
        }
        let max_cap = vlc_vector_max_cap::<T>();
        if effective_min > max_cap {
            return Err(VlcError::NoMem);
        }
        let target_cap = vlc_vector_between(
            vlc_vector_growsize(cur_cap),
            effective_min,
            max_cap,
        );
        let additional = target_cap.saturating_sub(self.data.len());
        self.data
            .try_reserve_exact(additional)
            .map_err(|_| VlcError::NoMem)
    }

    /// Shrinks the vector capacity to match its current size
    /// (`vlc_vector_shrink_to_fit`).
    #[inline]
    pub fn shrink_to_fit(&mut self) {
        self.data.shrink_to_fit();
    }

    /// Automatically shrinks the vector down when `cap > (size + 5) * 1.5` and
    /// `cap > VLC_VECTOR_MINCAP`, leaving capacity at `max(size + 5, VLC_VECTOR_MINCAP)`
    /// (`vlc_vector_autoshrink`).
    pub fn autoshrink(&mut self) {
        let cur_cap = self.data.capacity();
        if cur_cap <= VLC_VECTOR_MINCAP {
            return;
        }
        let size_plus_5 = self.data.len().saturating_add(5);
        if cur_cap < vlc_vector_growsize(size_plus_5) {
            return;
        }
        let target_cap = vlc_vector_max(size_plus_5, VLC_VECTOR_MINCAP);
        self.data.shrink_to(target_cap);
    }

    /// Pushes an item at the end of the vector in amortized O(1) time
    /// (`vlc_vector_push`).
    pub fn push(&mut self, item: T) -> VlcResult<()> {
        let needed = self.data.len().checked_add(1).ok_or(VlcError::NoMem)?;
        self.reserve(needed)?;
        self.data.push(item);
        Ok(())
    }

    /// Appends a hole of `count` elements initialized via `Default::default()`
    /// at the end of the vector and returns a mutable slice to it
    /// (`vlc_vector_push_hole`).
    pub fn push_hole(&mut self, count: usize) -> VlcResult<&mut [T]>
    where
        T: Default,
    {
        self.push_hole_with(count, T::default)
    }

    /// Appends a hole of `count` elements populated by `fill` at the end of
    /// the vector and returns a mutable slice to it.
    pub fn push_hole_with<F>(&mut self, count: usize, fill: F) -> VlcResult<&mut [T]>
    where
        F: FnMut() -> T,
    {
        let start = self.data.len();
        let needed = start.checked_add(count).ok_or(VlcError::NoMem)?;
        self.reserve(needed)?;
        self.data.extend(std::iter::repeat_with(fill).take(count));
        Ok(&mut self.data[start..needed])
    }

    /// Appends all cloned items from `items` to the end of the vector
    /// (`vlc_vector_push_all`).
    pub fn push_all(&mut self, items: &[T]) -> VlcResult<()>
    where
        T: Clone,
    {
        if items.is_empty() {
            return Ok(());
        }
        let needed = self
            .data
            .len()
            .checked_add(items.len())
            .ok_or(VlcError::NoMem)?;
        self.reserve(needed)?;
        self.data.extend_from_slice(items);
        Ok(())
    }

    /// Inserts a hole of `count` elements initialized via `Default::default()`
    /// at `index`, shifting `[index..size]` right, and returns a mutable slice
    /// to the hole (`vlc_vector_insert_hole`).
    pub fn insert_hole(&mut self, index: usize, count: usize) -> VlcResult<&mut [T]>
    where
        T: Default,
    {
        self.insert_hole_with(index, count, T::default)
    }

    /// Inserts a hole of `count` elements populated by `fill` at `index`.
    pub fn insert_hole_with<F>(
        &mut self,
        index: usize,
        count: usize,
        mut fill: F,
    ) -> VlcResult<&mut [T]>
    where
        F: FnMut() -> T,
    {
        let len = self.data.len();
        if index > len {
            return Err(VlcError::InvalidArg(format!(
                "insert index {index} out of bounds for len {len}"
            )));
        }
        if count == 0 {
            return Ok(&mut self.data[index..index]);
        }
        let needed = len.checked_add(count).ok_or(VlcError::NoMem)?;
        self.reserve(needed)?;
        self.data
            .splice(index..index, std::iter::repeat_with(&mut fill).take(count));
        Ok(&mut self.data[index..index + count])
    }

    /// Inserts `item` at `index`, shifting `[index..size]` right (`vlc_vector_insert`).
    pub fn insert(&mut self, index: usize, item: T) -> VlcResult<()> {
        let len = self.data.len();
        if index > len {
            return Err(VlcError::InvalidArg(format!(
                "insert index {index} out of bounds for len {len}"
            )));
        }
        let needed = len.checked_add(1).ok_or(VlcError::NoMem)?;
        self.reserve(needed)?;
        self.data.insert(index, item);
        Ok(())
    }

    /// Inserts all cloned elements from `items` at `index`, shifting
    /// `[index..size]` right (`vlc_vector_insert_all`).
    pub fn insert_all(&mut self, index: usize, items: &[T]) -> VlcResult<()>
    where
        T: Clone,
    {
        let len = self.data.len();
        if index > len {
            return Err(VlcError::InvalidArg(format!(
                "insert index {index} out of bounds for len {len}"
            )));
        }
        if items.is_empty() {
            return Ok(());
        }
        let needed = len.checked_add(items.len()).ok_or(VlcError::NoMem)?;
        self.reserve(needed)?;
        self.data.splice(index..index, items.iter().cloned());
        Ok(())
    }

    /// Moves the slice `[index .. index + count]` so its first item lands at
    /// `target` (`vlc_vector_move_slice`).
    #[inline]
    pub fn move_slice(&mut self, index: usize, count: usize, target: usize) -> VlcResult<()> {
        vlc_vector_move(&mut self.data, index, count, target)
    }

    /// Moves the item at `index` so its new position is `target` (`vlc_vector_move`).
    #[inline]
    pub fn move_item(&mut self, index: usize, target: usize) -> VlcResult<()> {
        self.move_slice(index, 1, target)
    }

    /// Removes `count` items starting at `index` without shrinking capacity
    /// (`vlc_vector_remove_slice_noshrink`).
    pub fn remove_slice_noshrink(&mut self, index: usize, count: usize) -> VlcResult<()> {
        let len = self.data.len();
        let end = match index.checked_add(count) {
            Some(end) if end <= len => end,
            _ => {
                return Err(VlcError::InvalidArg(format!(
                    "remove slice [{index}..+{count}] out of bounds for len {len}"
                )));
            }
        };
        if count > 0 {
            self.data.drain(index..end);
        }
        Ok(())
    }

    /// Removes `count` items starting at `index` and runs `autoshrink`
    /// (`vlc_vector_remove_slice`).
    pub fn remove_slice(&mut self, index: usize, count: usize) -> VlcResult<()> {
        self.remove_slice_noshrink(index, count)?;
        self.autoshrink();
        Ok(())
    }

    /// Removes and returns the item at `index` without shrinking capacity
    /// (`vlc_vector_remove_noshrink`).
    pub fn remove_noshrink(&mut self, index: usize) -> VlcResult<T> {
        let len = self.data.len();
        if index >= len {
            return Err(VlcError::InvalidArg(format!(
                "remove index {index} out of bounds for len {len}"
            )));
        }
        Ok(self.data.remove(index))
    }

    /// Removes and returns the item at `index` and runs `autoshrink`
    /// (`vlc_vector_remove`).
    pub fn remove(&mut self, index: usize) -> VlcResult<T> {
        let item = self.remove_noshrink(index)?;
        self.autoshrink();
        Ok(item)
    }

    /// Removes and returns the item at `index` in O(1) time by swapping it with
    /// the last element, without preserving order (`vlc_vector_swap_remove`).
    pub fn swap_remove(&mut self, index: usize) -> VlcResult<T> {
        let len = self.data.len();
        if index >= len {
            return Err(VlcError::InvalidArg(format!(
                "swap_remove index {index} out of bounds for len {len}"
            )));
        }
        Ok(self.data.swap_remove(index))
    }

    /// Returns the index of the first element equal to `item`, or `None` if not
    /// found (`vlc_vector_index_of`).
    #[inline]
    pub fn index_of(&self, item: &T) -> Option<usize>
    where
        T: PartialEq,
    {
        self.data.iter().position(|x| x == item)
    }

    /// Returns the signed index of `item`, or `-1` if not found, matching the
    /// `ssize_t` output convention of C `vlc_vector_index_of`.
    #[inline]
    pub fn index_of_signed(&self, item: &T) -> isize
    where
        T: PartialEq,
    {
        match self.index_of(item) {
            Some(idx) if idx <= isize::MAX as usize => idx as isize,
            _ => -1,
        }
    }

    /// Returns a reference to the last element, or `None` if empty
    /// (`vlc_vector_last` / `vlc_vector_last_ref`).
    #[inline]
    pub fn last(&self) -> Option<&T> {
        self.data.last()
    }

    /// Returns a mutable reference to the last element, or `None` if empty.
    #[inline]
    pub fn last_mut(&mut self) -> Option<&mut T> {
        self.data.last_mut()
    }

    /// Returns an iterator over shared references (`vlc_vector_foreach_ref`).
    #[inline]
    pub fn iter(&self) -> Iter<'_, T> {
        self.data.iter()
    }

    /// Returns an iterator over mutable references.
    #[inline]
    pub fn iter_mut(&mut self) -> IterMut<'_, T> {
        self.data.iter_mut()
    }

    /// Consumes the `VlcVector` and returns the underlying `Vec<T>`.
    #[inline]
    pub fn into_vec(self) -> Vec<T> {
        self.data
    }
}

impl<T> From<Vec<T>> for VlcVector<T> {
    #[inline]
    fn from(data: Vec<T>) -> Self {
        Self { data }
    }
}

impl<T> From<VlcVector<T>> for Vec<T> {
    #[inline]
    fn from(vec: VlcVector<T>) -> Self {
        vec.data
    }
}

impl<T> Index<usize> for VlcVector<T> {
    type Output = T;

    #[inline]
    fn index(&self, index: usize) -> &Self::Output {
        &self.data[index]
    }
}

impl<T> IndexMut<usize> for VlcVector<T> {
    #[inline]
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        &mut self.data[index]
    }
}

impl<T> FromIterator<T> for VlcVector<T> {
    #[inline]
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        Self {
            data: Vec::from_iter(iter),
        }
    }
}

impl<T> Extend<T> for VlcVector<T> {
    #[inline]
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        self.data.extend(iter);
    }
}

impl<T> IntoIterator for VlcVector<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.data.into_iter()
    }
}

impl<'a, T> IntoIterator for &'a VlcVector<T> {
    type Item = &'a T;
    type IntoIter = Iter<'a, T>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.data.iter()
    }
}

impl<'a, T> IntoIterator for &'a mut VlcVector<T> {
    type Item = &'a mut T;
    type IntoIter = IterMut<'a, T>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.data.iter_mut()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_growth_and_autoshrink() {
        let mut vec = VlcVector::<i32>::new();
        assert_eq!(vec.size(), 0);
        assert_eq!(vec.cap(), 0);

        for i in 0..10 {
            vec.push(i).unwrap();
        }
        assert_eq!(vec.size(), 10);
        assert_eq!(vec.cap(), VLC_VECTOR_MINCAP);

        // 11th item triggers 1.5x growth from 10 -> 15.
        vec.push(10).unwrap();
        assert_eq!(vec.size(), 11);
        assert_eq!(vec.cap(), 15);

        // Removing down to size 5: (5 + 5) * 1.5 == 15 <= cap (15), so it shrinks to 10.
        vec.remove_slice(5, 6).unwrap();
        assert_eq!(vec.size(), 5);
        assert_eq!(vec.cap(), VLC_VECTOR_MINCAP);
        assert_eq!(vec.as_slice(), &[0, 1, 2, 3, 4]);
    }

    #[test]
    fn test_insert_push_all_and_holes() {
        let mut vec = VlcVector::new();
        vec.push_all(&[1, 2, 5]).unwrap();
        vec.insert_all(2, &[3, 4]).unwrap();
        assert_eq!(vec.as_slice(), &[1, 2, 3, 4, 5]);

        let hole = vec.insert_hole(1, 2).unwrap();
        hole[0] = 10;
        hole[1] = 20;
        assert_eq!(vec.as_slice(), &[1, 10, 20, 2, 3, 4, 5]);

        let tail = vec.push_hole(2).unwrap();
        tail[0] = 99;
        tail[1] = 100;
        assert_eq!(vec.last(), Some(&100));
        assert_eq!(vec.index_of(&99), Some(7));
        assert_eq!(vec.index_of_signed(&999), -1);
    }

    #[test]
    fn test_rotate_and_move_slice() {
        let mut arr = [1, 2, 3, 4, 5, 6];
        vlc_vector_rotate_left(&mut arr, 4);
        assert_eq!(arr, [5, 6, 1, 2, 3, 4]);

        let mut arr2 = [1, 2, 3, 4, 5, 6];
        vlc_vector_rotate_right(&mut arr2, 2);
        assert_eq!(arr2, [5, 6, 1, 2, 3, 4]);

        let mut vec: VlcVector<i32> = (0..6).collect();
        // Move [1, 2] so its first element lands at target 3 -> [0, 3, 4, 1, 2, 5]
        vec.move_slice(1, 2, 3).unwrap();
        assert_eq!(vec.as_slice(), &[0, 3, 4, 1, 2, 5]);

        // Move [1, 2] back to target 1 -> [0, 1, 2, 3, 4, 5]
        vec.move_slice(3, 2, 1).unwrap();
        assert_eq!(vec.as_slice(), &[0, 1, 2, 3, 4, 5]);

        // Move single item 4 to index 1 -> [0, 4, 1, 2, 3, 5]
        vec.move_item(4, 1).unwrap();
        assert_eq!(vec.as_slice(), &[0, 4, 1, 2, 3, 5]);
    }

    #[test]
    fn test_remove_swap_remove_and_bounds() {
        let mut vec: VlcVector<i32> = [10, 20, 30, 40].into_iter().collect();
        assert_eq!(vec.swap_remove(1).unwrap(), 20);
        assert_eq!(vec.as_slice(), &[10, 40, 30]);

        assert!(vec.remove(10).is_err());
        assert!(vec.insert(10, 1).is_err());
        assert!(vec.move_slice(2, 2, 0).is_err());

        // Exceeding max_cap returns NoMem without modifying the vector.
        let too_big = vlc_vector_max_cap::<i32>() + 1;
        assert_eq!(vec.reserve(too_big), Err(VlcError::NoMem));
        assert_eq!(vec.as_slice(), &[10, 40, 30]);
    }
}
