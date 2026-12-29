//! Pure-Rust port of `videolan/vlc` `include/vlc_arrays.h`
//! (Arrays and data structures handling: `TAB_*`, `BSEARCH`, `DECL_ARRAY`,
//! `vlc_array_t`, `DictHash`, `vlc_dictionary_t`, and `vlc_delete_all`).
//!
//! Upstream provenance:
//! - Source: `include/vlc_arrays.h` (~635 LOC) in `videolan/vlc`
//! - Copyright (C) 1999-2004 VLC authors and VideoLAN
//!   Authors: Samuel Hocevar, Clément Stenac
//! - License: GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//!   (GPL-2.0-or-later), per upstream VLC headers.

use std::cmp::Ordering;
use std::ops::{Index, IndexMut};

use crate::prelude::*;

/// Initial minimum capacity allocated by progressive `DECL_ARRAY` growth (`_ARRAY_GROW1`).
pub const VLC_ARRAY_INITIAL_CAPACITY: usize = 10;

/// Extra slack elements retained when shrinking a `DECL_ARRAY` (`_ARRAY_SHRINK`).
pub const VLC_ARRAY_SHRINK_SLACK: usize = 5;

/// Bucket chain length threshold that triggers a `VlcDictionary` rebuild (`count > 3`).
pub const VLC_DICTIONARY_BUCKET_REBUILD_THRESHOLD: usize = 3;

/// Sentinel representation corresponding to `kVLCDictionaryNotFound` (`NULL`).
pub const K_VLC_DICTIONARY_NOT_FOUND: Option<()> = None;

/// Safely shrinks a `Vec`'s capacity toward `target_capacity` without ever discarding elements
/// (mirrors `realloc_down`).
pub fn realloc_down<T>(vec: &mut Vec<T>, target_capacity: usize) {
    vec.shrink_to(target_capacity.max(vec.len()));
}

// ============================================================================
// TAB_* dynamic array helpers
// ============================================================================

/// Initializes an empty table/vector (mirrors `TAB_INIT`).
pub fn tab_init<T>(tab: &mut Vec<T>) {
    tab.clear();
    tab.shrink_to(0);
}

/// Clears a table and releases its backing allocation (mirrors `TAB_CLEAN`).
pub fn tab_clean<T>(tab: &mut Vec<T>) {
    tab.clear();
    tab.shrink_to(0);
}

/// Appends an element to the end of a table (mirrors `TAB_APPEND` / `TAB_APPEND_CAST`).
pub fn tab_append<T>(tab: &mut Vec<T>, elem: T) {
    tab.push(elem);
}

/// Finds the index of the first element equal to `elem` (mirrors `TAB_FIND`).
pub fn tab_find<T: PartialEq>(tab: &[T], elem: &T) -> Option<usize> {
    tab.iter().position(|item| item == elem)
}

/// Finds the signed index of `elem`, returning `-1` when absent (mirrors `TAB_FIND` `idx`).
pub fn tab_find_index<T: PartialEq>(tab: &[T], elem: &T) -> isize {
    match tab_find(tab, elem) {
        Some(idx) => idx as isize,
        None => -1,
    }
}

/// Removes the element at `index`, releasing capacity if the table becomes empty
/// (mirrors `TAB_ERASE`).
pub fn tab_erase<T>(tab: &mut Vec<T>, index: usize) -> VlcResult<T> {
    if index >= tab.len() {
        return Err(VlcError::InvalidArg(format!(
            "tab_erase index {index} out of bounds (len={})",
            tab.len()
        )));
    }
    let removed = tab.remove(index);
    if tab.is_empty() {
        tab.shrink_to(0);
    }
    Ok(removed)
}

/// Removes the first occurrence of `elem` from `tab`, if present (mirrors `TAB_REMOVE`).
pub fn tab_remove<T: PartialEq>(tab: &mut Vec<T>, elem: &T) -> Option<T> {
    let idx = tab_find(tab, elem)?;
    let removed = tab.remove(idx);
    if tab.is_empty() {
        tab.shrink_to(0);
    }
    Some(removed)
}

/// Inserts `elem` at `index`, shifting trailing elements right
/// (mirrors `TAB_INSERT` / `TAB_INSERT_CAST`).
pub fn tab_insert<T>(tab: &mut Vec<T>, elem: T, index: usize) -> VlcResult<()> {
    if index > tab.len() {
        return Err(VlcError::InvalidArg(format!(
            "tab_insert index {index} out of bounds (len={})",
            tab.len()
        )));
    }
    tab.insert(index, elem);
    Ok(())
}

// ============================================================================
// Binary search (BSEARCH)
// ============================================================================

/// Performs a binary search over a sorted slice using `key_fn` to extract the key
/// (mirrors `BSEARCH`).
pub fn bsearch_by_key<T, K, F>(entries: &[T], key: &K, mut key_fn: F) -> Option<usize>
where
    K: Ord,
    F: FnMut(&T) -> K,
{
    if entries.is_empty() {
        return None;
    }
    let mut low: usize = 0;
    let mut high: usize = entries.len() - 1;
    while low <= high {
        let mid = low + ((high - low) >> 1);
        match key_fn(&entries[mid]).cmp(key) {
            Ordering::Less => low = mid + 1,
            Ordering::Greater => {
                if mid == 0 {
                    break;
                }
                high = mid - 1;
            }
            Ordering::Equal => return Some(mid),
        }
    }
    None
}

/// Performs a binary search and returns `-1` when the key is not found
/// (mirrors `BSEARCH` `answer`).
pub fn bsearch_index_by_key<T, K, F>(entries: &[T], key: &K, key_fn: F) -> isize
where
    K: Ord,
    F: FnMut(&T) -> K,
{
    match bsearch_by_key(entries, key, key_fn) {
        Some(idx) => idx as isize,
        None => -1,
    }
}

// ============================================================================
// Dynamic arrays with progressive allocation (DECL_ARRAY / ARRAY_*)
// ============================================================================

/// Dynamic array with progressive 1.5x growth and slack-based shrinking
/// (mirrors `DECL_ARRAY(type)` and `ARRAY_*` macros).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcDeclArray<T> {
    elems: Vec<T>,
}

impl<T> Default for VlcDeclArray<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> VlcDeclArray<T> {
    /// Creates an empty `VlcDeclArray` (mirrors `ARRAY_INIT`).
    pub const fn new() -> Self {
        Self { elems: Vec::new() }
    }

    /// Re-initializes the array to empty without preserving existing items (mirrors `ARRAY_INIT`).
    pub fn init(&mut self) {
        self.elems = Vec::new();
    }

    /// Clears all elements and frees the backing allocation (mirrors `ARRAY_RESET`).
    pub fn reset(&mut self) {
        self.elems.clear();
        self.elems.shrink_to(0);
    }

    /// Returns the number of stored elements (`i_size`).
    pub fn len(&self) -> usize {
        self.elems.len()
    }

    /// Returns `true` if the array contains no elements.
    pub fn is_empty(&self) -> bool {
        self.elems.is_empty()
    }

    /// Returns the allocated element capacity (`i_alloc`).
    pub fn capacity(&self) -> usize {
        self.elems.capacity()
    }

    /// Progressive growth matching `_ARRAY_GROW1`:
    /// grows to at least 10 elements first, then by 1.5x when full.
    fn grow1(&mut self) {
        let cap = self.elems.capacity();
        if cap < VLC_ARRAY_INITIAL_CAPACITY {
            let needed = VLC_ARRAY_INITIAL_CAPACITY.saturating_sub(self.elems.len());
            self.elems.reserve_exact(needed);
        } else if cap == self.elems.len() {
            let new_cap = ((cap as f64) * 1.5) as usize;
            let target = new_cap.max(cap + 1);
            let needed = target.saturating_sub(self.elems.len());
            self.elems.reserve_exact(needed);
        }
    }

    /// Progressive shrink matching `_ARRAY_SHRINK`:
    /// if `len > 10 && len < (int)(cap / 1.5)`, shrinks capacity toward `len + 5`.
    fn shrink(&mut self) {
        let len = self.elems.len();
        let cap = self.elems.capacity();
        let threshold = ((cap as f64) / 1.5) as usize;
        if len > VLC_ARRAY_INITIAL_CAPACITY && len < threshold {
            self.elems.shrink_to(len + VLC_ARRAY_SHRINK_SLACK);
        }
    }

    /// Appends an element to the end of the array (mirrors `ARRAY_APPEND`).
    pub fn append(&mut self, elem: T) {
        self.grow1();
        self.elems.push(elem);
    }

    /// Inserts an element at `pos`, shifting trailing elements right (mirrors `ARRAY_INSERT`).
    pub fn insert(&mut self, elem: T, pos: usize) -> VlcResult<()> {
        if pos > self.elems.len() {
            return Err(VlcError::InvalidArg(format!(
                "VlcDeclArray::insert pos {pos} out of bounds (len={})",
                self.elems.len()
            )));
        }
        self.grow1();
        self.elems.insert(pos, elem);
        Ok(())
    }

    /// Finds the index of the first element matching `elem` (mirrors `ARRAY_FIND`).
    pub fn find(&self, elem: &T) -> Option<usize>
    where
        T: PartialEq,
    {
        tab_find(&self.elems, elem)
    }

    /// Removes and returns the element at `pos`, shrinking if under-utilized
    /// (mirrors `ARRAY_REMOVE`).
    pub fn remove(&mut self, pos: usize) -> VlcResult<T> {
        if pos >= self.elems.len() {
            return Err(VlcError::InvalidArg(format!(
                "VlcDeclArray::remove pos {pos} out of bounds (len={})",
                self.elems.len()
            )));
        }
        let removed = self.elems.remove(pos);
        self.shrink();
        Ok(removed)
    }

    /// Returns a reference to the element at `pos` (mirrors `ARRAY_VAL`).
    pub fn val(&self, pos: usize) -> Option<&T> {
        self.elems.get(pos)
    }

    /// Returns a mutable reference to the element at `pos` (mirrors `ARRAY_VAL`).
    pub fn val_mut(&mut self, pos: usize) -> Option<&mut T> {
        self.elems.get_mut(pos)
    }

    /// Binary searches the sorted array by key (mirrors `ARRAY_BSEARCH`).
    pub fn bsearch_by_key<K, F>(&self, key: &K, key_fn: F) -> Option<usize>
    where
        K: Ord,
        F: FnMut(&T) -> K,
    {
        bsearch_by_key(&self.elems, key, key_fn)
    }

    /// Iterates over elements by reference (mirrors `ARRAY_FOREACH`).
    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.elems.iter()
    }

    /// Iterates over elements by mutable reference (mirrors `ARRAY_FOREACH`).
    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, T> {
        self.elems.iter_mut()
    }

    /// Returns a slice of all stored elements.
    pub fn as_slice(&self) -> &[T] {
        &self.elems
    }

    /// Returns a mutable slice of all stored elements.
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        &mut self.elems
    }
}

impl<T> Index<usize> for VlcDeclArray<T> {
    type Output = T;

    fn index(&self, index: usize) -> &Self::Output {
        &self.elems[index]
    }
}

impl<T> IndexMut<usize> for VlcDeclArray<T> {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        &mut self.elems[index]
    }
}

impl<T> IntoIterator for VlcDeclArray<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        self.elems.into_iter()
    }
}

impl<'a, T> IntoIterator for &'a VlcDeclArray<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.elems.iter()
    }
}

impl<'a, T> IntoIterator for &'a mut VlcDeclArray<T> {
    type Item = &'a mut T;
    type IntoIter = std::slice::IterMut<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.elems.iter_mut()
    }
}

impl<T> FromIterator<T> for VlcDeclArray<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let mut arr = Self::new();
        for item in iter {
            arr.append(item);
        }
        arr
    }
}

// ============================================================================
// Preferred dynamic array API (vlc_array_t)
// ============================================================================

/// Preferred dynamic array container (mirrors `vlc_array_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcArray<T> {
    elems: Vec<T>,
}

impl<T> Default for VlcArray<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> VlcArray<T> {
    /// Creates an empty `VlcArray` (mirrors `vlc_array_init`).
    pub const fn new() -> Self {
        Self { elems: Vec::new() }
    }

    /// Initializes an empty array (mirrors `vlc_array_init`).
    pub fn init(&mut self) {
        self.elems = Vec::new();
    }

    /// Clears the array and releases its backing memory (mirrors `vlc_array_clear`).
    pub fn clear(&mut self) {
        self.elems.clear();
        self.elems.shrink_to(0);
    }

    /// Returns the number of elements in the array (mirrors `vlc_array_count`).
    pub fn count(&self) -> usize {
        self.elems.len()
    }

    /// Returns `true` if the array has zero elements.
    pub fn is_empty(&self) -> bool {
        self.elems.is_empty()
    }

    /// Returns a reference to the item at `idx` (mirrors `vlc_array_item_at_index`).
    pub fn item_at_index(&self, idx: usize) -> Option<&T> {
        self.elems.get(idx)
    }

    /// Returns a mutable reference to the item at `idx` (mirrors `vlc_array_item_at_index`).
    pub fn item_at_index_mut(&mut self, idx: usize) -> Option<&mut T> {
        self.elems.get_mut(idx)
    }

    /// Finds the index of the first matching item (mirrors `vlc_array_index_of_item`).
    pub fn index_of_item(&self, elem: &T) -> Option<usize>
    where
        T: PartialEq,
    {
        self.elems.iter().position(|item| item == elem)
    }

    /// Finds the signed index of `elem`, or `-1` if absent (mirrors `ssize_t vlc_array_index_of_item`).
    pub fn index_of_item_signed(&self, elem: &T) -> isize
    where
        T: PartialEq,
    {
        match self.index_of_item(elem) {
            Some(idx) => idx as isize,
            None => -1,
        }
    }

    /// Inserts `elem` at `idx` (mirrors `vlc_array_insert`).
    pub fn insert(&mut self, elem: T, idx: usize) -> VlcResult<()> {
        if idx > self.elems.len() {
            return Err(VlcError::InvalidArg(format!(
                "vlc_array_insert index {idx} out of bounds (count={})",
                self.elems.len()
            )));
        }
        self.elems.insert(idx, elem);
        Ok(())
    }

    /// Inserts `elem` at `idx`, panicking on failure (mirrors `vlc_array_insert_or_abort`).
    pub fn insert_or_abort(&mut self, elem: T, idx: usize) {
        self.elems.insert(idx, elem);
    }

    /// Appends `elem` to the end of the array (mirrors `vlc_array_append`).
    pub fn append(&mut self, elem: T) -> VlcResult<()> {
        self.elems.push(elem);
        Ok(())
    }

    /// Appends `elem` to the end of the array (mirrors `vlc_array_append_or_abort`).
    pub fn append_or_abort(&mut self, elem: T) {
        self.elems.push(elem);
    }

    /// Removes and returns the element at `idx`, shrinking storage when empty
    /// (mirrors `vlc_array_remove`).
    pub fn remove(&mut self, idx: usize) -> VlcResult<T> {
        if idx >= self.elems.len() {
            return Err(VlcError::InvalidArg(format!(
                "vlc_array_remove index {idx} out of bounds (count={})",
                self.elems.len()
            )));
        }
        let removed = self.elems.remove(idx);
        if self.elems.is_empty() {
            self.elems.shrink_to(0);
        } else {
            self.elems.shrink_to(self.elems.len());
        }
        Ok(removed)
    }

    /// Iterates over items by reference.
    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.elems.iter()
    }

    /// Iterates over items by mutable reference.
    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, T> {
        self.elems.iter_mut()
    }

    /// Returns a slice of all stored items.
    pub fn as_slice(&self) -> &[T] {
        &self.elems
    }

    /// Returns a mutable slice of all stored items.
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        &mut self.elems
    }
}

impl<T> Index<usize> for VlcArray<T> {
    type Output = T;

    fn index(&self, index: usize) -> &Self::Output {
        &self.elems[index]
    }
}

impl<T> IndexMut<usize> for VlcArray<T> {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        &mut self.elems[index]
    }
}

impl<T> IntoIterator for VlcArray<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        self.elems.into_iter()
    }
}

impl<'a, T> IntoIterator for &'a VlcArray<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.elems.iter()
    }
}

impl<'a, T> IntoIterator for &'a mut VlcArray<T> {
    type Item = &'a mut T;
    type IntoIter = std::slice::IterMut<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.elems.iter_mut()
    }
}

impl<T> FromIterator<T> for VlcArray<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        Self {
            elems: iter.into_iter().collect(),
        }
    }
}

// ============================================================================
// Dictionaries (DictHash / vlc_dictionary_t)
// ============================================================================

/// Fast non-cryptographic string hash function (mirrors `DictHash`).
pub fn dict_hash(key: &str, hashsize: usize) -> usize {
    dict_hash_bytes(key.as_bytes(), hashsize)
}

/// Byte-slice variant of `DictHash`.
pub fn dict_hash_bytes(key: &[u8], hashsize: usize) -> usize {
    if hashsize == 0 {
        return 0;
    }
    let mut hash: u64 = 0;
    for &b in key {
        hash = hash.wrapping_add(b as u64);
        hash = hash.wrapping_add(hash << 10);
        hash ^= hash >> 8;
    }
    (hash % (hashsize as u64)) as usize
}

/// Single key-value entry stored in a `VlcDictionary` bucket (mirrors `vlc_dictionary_entry_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcDictionaryEntry<V> {
    pub key: String,
    pub value: V,
}

/// Hash-table dictionary with chaining and automatic bucket-depth rehashing
/// (mirrors `vlc_dictionary_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcDictionary<V> {
    buckets: Vec<Vec<VlcDictionaryEntry<V>>>,
}

impl<V> Default for VlcDictionary<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V> VlcDictionary<V> {
    /// Creates an unallocated empty dictionary (`i_size == 0`).
    pub const fn new() -> Self {
        Self {
            buckets: Vec::new(),
        }
    }

    /// Initializes a dictionary with `size` buckets (mirrors `vlc_dictionary_init`).
    pub fn with_capacity(size: usize) -> Self {
        let mut dict = Self::new();
        dict.init(size);
        dict
    }

    /// Re-initializes the dictionary with `size` empty buckets (mirrors `vlc_dictionary_init`).
    pub fn init(&mut self, size: usize) {
        self.buckets.clear();
        if size > 0 {
            self.buckets = (0..size).map(|_| Vec::new()).collect();
        }
    }

    /// Returns the number of hash buckets (`i_size`).
    pub fn bucket_count(&self) -> usize {
        self.buckets.len()
    }

    /// Clears all entries and resets bucket count to 0 (mirrors `vlc_dictionary_clear` with `pf_free = NULL`).
    pub fn clear(&mut self) {
        self.buckets.clear();
        self.buckets.shrink_to(0);
    }

    /// Clears all entries, passing each removed value to `free_fn`, and resets bucket count to 0
    /// (mirrors `vlc_dictionary_clear`).
    pub fn clear_with<F>(&mut self, mut free_fn: F)
    where
        F: FnMut(V),
    {
        for bucket in self.buckets.drain(..) {
            for entry in bucket {
                free_fn(entry.value);
            }
        }
        self.buckets.shrink_to(0);
    }

    /// Returns `true` if `key` is present in the dictionary (mirrors `vlc_dictionary_has_key`).
    pub fn has_key(&self, key: &str) -> bool {
        if self.buckets.is_empty() {
            return false;
        }
        let pos = dict_hash(key, self.buckets.len());
        self.buckets[pos].iter().rev().any(|e| e.key == key)
    }

    /// Returns a reference to the value associated with `key`, if any
    /// (mirrors `vlc_dictionary_value_for_key`).
    pub fn value_for_key(&self, key: &str) -> Option<&V> {
        if self.buckets.is_empty() {
            return None;
        }
        let pos = dict_hash(key, self.buckets.len());
        // Search from back so most recently inserted duplicate key wins (matches C prepend).
        self.buckets[pos]
            .iter()
            .rev()
            .find(|e| e.key == key)
            .map(|e| &e.value)
    }

    /// Returns a mutable reference to the value associated with `key`, if any.
    pub fn value_for_key_mut(&mut self, key: &str) -> Option<&mut V> {
        if self.buckets.is_empty() {
            return None;
        }
        let pos = dict_hash(key, self.buckets.len());
        self.buckets[pos]
            .iter_mut()
            .rev()
            .find(|e| e.key == key)
            .map(|e| &mut e.value)
    }

    /// Returns the total number of entries stored across all buckets
    /// (mirrors `vlc_dictionary_keys_count`).
    pub fn keys_count(&self) -> usize {
        self.buckets.iter().map(Vec::len).sum()
    }

    /// Returns `true` if the dictionary contains no entries (mirrors `vlc_dictionary_is_empty`).
    pub fn is_empty(&self) -> bool {
        self.buckets.iter().all(Vec::is_empty)
    }

    /// Collects all keys stored in the dictionary (mirrors `vlc_dictionary_all_keys`).
    pub fn all_keys(&self) -> Vec<String> {
        let mut keys = Vec::with_capacity(self.keys_count());
        for bucket in &self.buckets {
            for entry in bucket.iter().rev() {
                keys.push(entry.key.clone());
            }
        }
        keys
    }

    /// Inserts `(key, value)` and optionally rebuilds if the target bucket exceeds 3 entries
    /// (mirrors `vlc_dictionary_insert_impl_`).
    fn insert_impl(&mut self, key: String, value: V, rebuild: bool) {
        if self.buckets.is_empty() {
            self.init(1);
        }
        let pos = dict_hash(&key, self.buckets.len());
        self.buckets[pos].push(VlcDictionaryEntry { key, value });

        if rebuild && self.buckets[pos].len() > VLC_DICTIONARY_BUCKET_REBUILD_THRESHOLD {
            let new_size = (self.buckets.len() + 2) * 3 / 2;
            let mut new_dict = Self::with_capacity(new_size);
            for bucket in self.buckets.drain(..) {
                for entry in bucket {
                    new_dict.insert_impl(entry.key, entry.value, false);
                }
            }
            self.buckets = new_dict.buckets;
        }
    }

    /// Inserts a key-value pair into the dictionary (mirrors `vlc_dictionary_insert`).
    pub fn insert(&mut self, key: impl Into<String>, value: V) {
        self.insert_impl(key.into(), value, true);
    }

    /// Removes and returns the most recently inserted value for `key`, if present
    /// (mirrors `vlc_dictionary_remove_value_for_key`).
    pub fn remove_value_for_key(&mut self, key: &str) -> Option<V> {
        if self.buckets.is_empty() {
            return None;
        }
        let pos = dict_hash(key, self.buckets.len());
        let bucket = &mut self.buckets[pos];
        let idx = bucket.iter().rposition(|e| e.key == key)?;
        Some(bucket.remove(idx).value)
    }

    /// Removes the entry for `key` and passes its value to `free_fn`, returning `true` if found
    /// (mirrors `vlc_dictionary_remove_value_for_key` with `pf_free`).
    pub fn remove_value_for_key_with<F>(&mut self, key: &str, free_fn: F) -> bool
    where
        F: FnOnce(V),
    {
        if let Some(val) = self.remove_value_for_key(key) {
            free_fn(val);
            true
        } else {
            false
        }
    }

    /// Iterates over all `(key, value)` pairs currently in the dictionary.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &V)> {
        self.buckets
            .iter()
            .flat_map(|bucket| bucket.iter().rev())
            .map(|entry| (entry.key.as_str(), &entry.value))
    }
}

// ============================================================================
// C++ helper (vlc_delete_all)
// ============================================================================

/// Drops all elements and clears the container (mirrors C++ `vlc_delete_all`).
pub fn vlc_delete_all<T>(container: &mut Vec<T>) {
    container.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_operations_and_bsearch() {
        let mut tab = Vec::new();
        tab_init(&mut tab);
        assert!(tab.is_empty());

        tab_append(&mut tab, 10);
        tab_append(&mut tab, 30);
        tab_insert(&mut tab, 20, 1).expect("insert in bounds");
        tab_append(&mut tab, 40);
        assert_eq!(tab, vec![10, 20, 30, 40]);

        assert_eq!(tab_find(&tab, &30), Some(2));
        assert_eq!(tab_find_index(&tab, &99), -1);

        assert_eq!(bsearch_by_key(&tab, &10, |&v| v), Some(0));
        assert_eq!(bsearch_by_key(&tab, &30, |&v| v), Some(2));
        assert_eq!(bsearch_index_by_key(&tab, &5, |&v| v), -1);
        assert_eq!(bsearch_index_by_key(&tab, &50, |&v| v), -1);

        assert_eq!(tab_remove(&mut tab, &20), Some(20));
        assert_eq!(tab_erase(&mut tab, 0).unwrap(), 10);
        assert_eq!(tab, vec![30, 40]);

        assert!(tab_insert(&mut tab, 99, 10).is_err());
        assert!(tab_erase(&mut tab, 10).is_err());

        tab_clean(&mut tab);
        assert!(tab.is_empty());
        assert_eq!(tab.capacity(), 0);
    }

    #[test]
    fn decl_array_progressive_growth_shrink_and_bsearch() {
        let mut arr = VlcDeclArray::new();
        assert!(arr.is_empty());

        for i in 0..16 {
            arr.append(i * 2);
        }
        assert_eq!(arr.len(), 16);
        assert!(arr.capacity() >= 16);
        assert_eq!(arr.val(5), Some(&10));
        assert_eq!(arr.find(&12), Some(6));
        assert_eq!(arr.bsearch_by_key(&20, |&x| x), Some(10));

        arr.insert(15, 8).unwrap();
        assert_eq!(arr[8], 15);
        assert_eq!(arr.remove(8).unwrap(), 15);

        let sum: i32 = arr.iter().copied().sum();
        assert_eq!(sum, (0..16).map(|i| i * 2).sum::<i32>());

        // Grow larger then remove to exercise shrink path
        for i in 16..40 {
            arr.append(i * 2);
        }
        while arr.len() > 12 {
            arr.remove(arr.len() - 1).unwrap();
        }
        assert_eq!(arr.len(), 12);

        arr.reset();
        assert!(arr.is_empty());
        assert_eq!(arr.capacity(), 0);
    }

    #[test]
    fn vlc_array_preferred_api() {
        let mut arr = VlcArray::new();
        arr.append("alpha").unwrap();
        arr.append_or_abort("gamma");
        arr.insert("beta", 1).unwrap();

        assert_eq!(arr.count(), 3);
        assert_eq!(arr.item_at_index(1), Some(&"beta"));
        assert_eq!(arr.index_of_item(&"gamma"), Some(2));
        assert_eq!(arr.index_of_item_signed(&"missing"), -1);

        assert!(arr.insert("bad", 9).is_err());
        assert_eq!(arr.remove(1).unwrap(), "beta");
        assert_eq!(arr.as_slice(), &["alpha", "gamma"]);

        arr.clear();
        assert!(arr.is_empty());
    }

    #[test]
    fn dict_hash_and_dictionary_crud_with_rehash() {
        assert_eq!(dict_hash("anything", 0), 0);
        let h1 = dict_hash("video/mp4", 17);
        let h2 = dict_hash("video/mp4", 17);
        assert_eq!(h1, h2);
        assert!(h1 < 17);

        let mut dict: VlcDictionary<i32> = VlcDictionary::new();
        assert!(dict.is_empty());
        assert_eq!(dict.keys_count(), 0);
        assert!(!dict.has_key("a"));
        assert_eq!(dict.value_for_key("a"), None);

        // Insert enough keys into a 1-bucket dict to trigger automatic rebuilds (> 3 per bucket)
        for i in 0..20 {
            dict.insert(format!("key_{i}"), i);
        }
        assert!(dict.bucket_count() > 1);
        assert_eq!(dict.keys_count(), 20);
        assert_eq!(dict.value_for_key("key_7"), Some(&7));
        assert!(dict.has_key("key_19"));

        // Duplicate key shadows older value and removes most recent first
        dict.insert("key_7", 700);
        assert_eq!(dict.value_for_key("key_7"), Some(&700));
        assert_eq!(dict.remove_value_for_key("key_7"), Some(700));
        assert_eq!(dict.value_for_key("key_7"), Some(&7));

        let mut freed = Vec::new();
        assert!(dict.remove_value_for_key_with("key_7", |v| freed.push(v)));
        assert_eq!(freed, vec![7]);
        assert!(!dict.has_key("key_7"));

        let keys = dict.all_keys();
        assert_eq!(keys.len(), 19);

        dict.clear_with(|v| freed.push(v));
        assert_eq!(freed.len(), 20);
        assert!(dict.is_empty());
        assert_eq!(dict.bucket_count(), 0);
    }

    #[test]
    fn delete_all_and_realloc_down() {
        let mut v = Vec::with_capacity(64);
        v.extend([1, 2, 3]);
        realloc_down(&mut v, 8);
        assert!(v.capacity() >= 3);
        assert_eq!(v, vec![1, 2, 3]);

        vlc_delete_all(&mut v);
        assert!(v.is_empty());
    }
}
