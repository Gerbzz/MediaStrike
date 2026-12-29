//! Pure-Rust port of `videolan/vlc` `src/test/arrays.c`.
//!
//! Original C header & provenance:
//!   arrays.c / arrays.h : Test for ARRAY_* macros
//!   Copyright (C) 2018 VLC authors and VideoLAN
//!   Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later).

use std::cmp::Ordering;

use crate::prelude::*;

/// Safe pure-Rust equivalent of VLC's `DECL_ARRAY(type)` progressive dynamic array.
///
/// Mirrors the behavior of `ARRAY_INIT`, `ARRAY_RESET`, `ARRAY_APPEND`,
/// `ARRAY_INSERT`, `ARRAY_REMOVE`, `ARRAY_VAL`, `ARRAY_FIND`,
/// `ARRAY_FOREACH`, and `ARRAY_BSEARCH` from `include/vlc_arrays.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DynArray<T> {
    elems: Vec<T>,
}

impl<T> Default for DynArray<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> DynArray<T> {
    /// Equivalent to `ARRAY_INIT(array)`.
    pub fn new() -> Self {
        Self { elems: Vec::new() }
    }

    /// Equivalent to `ARRAY_RESET(array)`.
    pub fn reset(&mut self) {
        self.elems = Vec::new();
    }

    /// Equivalent to `array.i_size`.
    pub fn len(&self) -> usize {
        self.elems.len()
    }

    /// Returns `true` when the array contains no elements.
    pub fn is_empty(&self) -> bool {
        self.elems.is_empty()
    }

    /// Equivalent to `array.i_alloc` (current backing capacity).
    pub fn capacity(&self) -> usize {
        self.elems.capacity()
    }

    /// Equivalent to `_ARRAY_GROW1(array)`: ensures at least capacity 10 on first
    /// growth, then grows by 1.5x when full.
    fn grow_one(&mut self) {
        let cap = self.elems.capacity();
        if cap < 10 {
            self.elems.reserve_exact(10usize.saturating_sub(self.elems.len()));
        } else if cap == self.elems.len() {
            let target = (cap * 3) / 2;
            let extra = target.saturating_sub(self.elems.len()).max(1);
            self.elems.reserve_exact(extra);
        }
    }

    /// Equivalent to `_ARRAY_SHRINK(array)`: shrinks capacity to `size + 5`
    /// when `size > 10` and `size < alloc / 1.5`.
    fn maybe_shrink(&mut self) {
        let size = self.elems.len();
        let cap = self.elems.capacity();
        let threshold = (cap * 2) / 3;
        if size > 10 && size < threshold {
            self.elems.shrink_to(size + 5);
        }
    }

    /// Equivalent to `ARRAY_APPEND(array, elem)`.
    pub fn append(&mut self, elem: T) {
        self.grow_one();
        self.elems.push(elem);
    }

    /// Equivalent to `ARRAY_INSERT(array, elem, pos)`.
    ///
    /// Returns `Err(VlcError::InvalidArg)` if `pos > self.len()`.
    pub fn insert(&mut self, elem: T, pos: usize) -> VlcResult<()> {
        if pos > self.elems.len() {
            return Err(VlcError::InvalidArg(format!(
                "insert index {pos} out of bounds for length {}",
                self.elems.len()
            )));
        }
        self.grow_one();
        self.elems.insert(pos, elem);
        Ok(())
    }

    /// Equivalent to `ARRAY_REMOVE(array, pos)`.
    ///
    /// Returns `Err(VlcError::InvalidArg)` if `pos >= self.len()`.
    pub fn remove(&mut self, pos: usize) -> VlcResult<T> {
        if pos >= self.elems.len() {
            return Err(VlcError::InvalidArg(format!(
                "remove index {pos} out of bounds for length {}",
                self.elems.len()
            )));
        }
        let removed = self.elems.remove(pos);
        self.maybe_shrink();
        Ok(removed)
    }

    /// Equivalent to `ARRAY_VAL(array, pos)`.
    pub fn val(&self, pos: usize) -> Option<&T> {
        self.elems.get(pos)
    }

    /// Equivalent to `ARRAY_FOREACH(item, array)` iteration.
    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.elems.iter()
    }

    /// Returns a read-only slice view of all elements.
    pub fn as_slice(&self) -> &[T] {
        &self.elems
    }

    /// Equivalent to `ARRAY_FIND(array, p, idx)`, returning `-1` when absent.
    pub fn find_index(&self, target: &T) -> isize
    where
        T: PartialEq,
    {
        match self.elems.iter().position(|item| item == target) {
            Some(idx) => idx as isize,
            None => -1,
        }
    }

    /// Equivalent to `ARRAY_BSEARCH(array, elem, zetype, key, answer)`,
    /// returning `-1` when absent.
    pub fn bsearch_by_key<K, F>(&self, key: &K, mut key_fn: F) -> isize
    where
        K: Ord,
        F: FnMut(&T) -> K,
    {
        let mut low: isize = 0;
        let mut high: isize = self.elems.len() as isize - 1;
        while low <= high {
            let mid = ((low as usize) + (high as usize)) >> 1;
            let mid_val = key_fn(&self.elems[mid]);
            match mid_val.cmp(key) {
                Ordering::Less => low = mid as isize + 1,
                Ordering::Greater => high = mid as isize - 1,
                Ordering::Equal => return mid as isize,
            }
        }
        -1
    }
}

/// Element type used in upstream `test_array_bsearch`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd)]
pub struct BsearchItem {
    pub value: i32,
}

/// Port of `static void test_array_insert_remove(void)` from `src/test/arrays.c`.
pub fn test_array_insert_remove() {
    let mut array = DynArray::<i32>::new();

    array.append(42);
    assert_eq!(array.len(), 1);
    assert_eq!(array.val(0), Some(&42));

    array.remove(0).expect("remove at index 0");
    assert_eq!(array.len(), 0);

    array.append(43);
    array.append(44);
    array.append(45);
    array.remove(1).expect("remove at index 1");
    assert_eq!(array.len(), 2);
    assert_eq!(array.val(0), Some(&43));
    assert_eq!(array.val(1), Some(&45));

    array.insert(100, 1).expect("insert at index 1");
    assert_eq!(array.len(), 3);
    assert_eq!(array.val(0), Some(&43));
    assert_eq!(array.val(1), Some(&100));
    assert_eq!(array.val(2), Some(&45));

    array.reset();
    assert_eq!(array.len(), 0);
}

/// Port of `static void test_array_foreach(void)` from `src/test/arrays.c`.
pub fn test_array_foreach() {
    let mut array = DynArray::<i32>::new();

    for i in 0..10 {
        array.append(i);
    }

    let mut count = 0;
    for &item in array.iter() {
        assert_eq!(item, count);
        count += 1;
    }
    assert_eq!(count, 10);

    array.reset();
    assert!(array.is_empty());
}

/// Port of `static void test_array_find(void)` from `src/test/arrays.c`.
pub fn test_array_find() {
    let mut array = DynArray::<i32>::new();

    array.append(17);
    array.append(52);
    array.append(26);
    array.append(13);
    array.append(40);
    array.append(20);
    array.append(10);
    array.append(5);

    assert_eq!(array.find_index(&17), 0);
    assert_eq!(array.find_index(&52), 1);
    assert_eq!(array.find_index(&26), 2);
    assert_eq!(array.find_index(&13), 3);
    assert_eq!(array.find_index(&10), 6);
    assert_eq!(array.find_index(&5), 7);
    assert_eq!(array.find_index(&14), -1);

    array.reset();
}

/// Port of `static void test_array_bsearch(void)` from `src/test/arrays.c`.
pub fn test_array_bsearch() {
    let mut array = DynArray::<BsearchItem>::new();

    array.append(BsearchItem { value: 1 });
    array.append(BsearchItem { value: 2 });
    array.append(BsearchItem { value: 3 });
    array.append(BsearchItem { value: 5 });
    array.append(BsearchItem { value: 8 });
    array.append(BsearchItem { value: 13 });
    array.append(BsearchItem { value: 21 });

    assert_eq!(array.bsearch_by_key(&1, |item| item.value), 0);
    assert_eq!(array.bsearch_by_key(&2, |item| item.value), 1);
    assert_eq!(array.bsearch_by_key(&3, |item| item.value), 2);
    assert_eq!(array.bsearch_by_key(&8, |item| item.value), 4);
    assert_eq!(array.bsearch_by_key(&21, |item| item.value), 6);
    assert_eq!(array.bsearch_by_key(&4, |item| item.value), -1);

    array.reset();
}

/// Port of `int main(void)` from `src/test/arrays.c`.
pub fn run_all_tests() {
    test_array_insert_remove();
    test_array_foreach();
    test_array_find();
    test_array_bsearch();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_insert_remove_and_foreach() {
        test_array_insert_remove();
        test_array_foreach();
    }

    #[test]
    fn upstream_find_and_bsearch() {
        test_array_find();
        test_array_bsearch();
    }

    #[test]
    fn array_bounds_and_empty_edge_cases() {
        let mut array = DynArray::<i32>::new();
        assert_eq!(array.find_index(&42), -1);
        assert_eq!(array.bsearch_by_key(&42, |&v| v), -1);
        assert!(matches!(array.remove(0), Err(VlcError::InvalidArg(_))));
        assert!(matches!(array.insert(1, 1), Err(VlcError::InvalidArg(_))));

        array.insert(10, 0).expect("insert at index 0 on empty array");
        assert_eq!(array.as_slice(), &[10]);
        assert!(array.capacity() >= 10);
    }

    #[test]
    fn run_all_matches_upstream_main() {
        run_all_tests();
    }
}
