//! Pure-Rust port of `videolan/vlc` `src/test/dictionary.c`.
//!
//! Upstream provenance:
//! - File: `src/test/dictionary.c` (tests for `vlc_dictionary_t` defined in
//!   `include/vlc_arrays.h`)
//! - Copyright (C) 2007 Pierre d'Herbemont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module provides a self-contained safe Rust implementation of VLC's
//! chained hash dictionary (`VlcDictionary`, `dict_hash`) alongside the full
//! test suite ported from `src/test/dictionary.c`.

use crate::prelude::*;

/// Test key set from upstream `src/test/dictionary.c`.
pub const OUR_KEYS: [&str; 9] = [
    "Hello",
    "Hella",
    "flowmeter",
    "Frostnipped",
    "frostnipped",
    "remiform",
    "quadrifoliolate",
    "singularity",
    "unafflicted",
];

/// Bucket growth threshold before triggering a rehash (`count > 3` in `vlc_arrays.h`).
const REHASH_BUCKET_CHAIN_LIMIT: usize = 3;

/// Computes VLC's `DictHash(psz_string, hashsize)` bucket index.
///
/// Mirrors the non-cryptographic mixing hash from `include/vlc_arrays.h`.
/// Returns `0` when `hash_size == 0`.
pub fn dict_hash(key: &str, hash_size: usize) -> usize {
    if hash_size == 0 {
        return 0;
    }

    let mut hash: u64 = 0;
    for &byte in key.as_bytes() {
        hash = hash.wrapping_add(u64::from(byte));
        hash = hash.wrapping_add(hash << 10);
        hash ^= hash >> 8;
    }
    (hash as usize) % hash_size
}

/// Single key-value entry stored in a `VlcDictionary` hash bucket.
#[derive(Debug, Clone, PartialEq, Eq)]
struct DictionaryEntry<T> {
    key: String,
    value: T,
}

/// Safe pure-Rust equivalent of `vlc_dictionary_t` (`include/vlc_arrays.h`).
///
/// Uses separate chaining with dynamic table growth when any bucket's chain
/// length exceeds [`REHASH_BUCKET_CHAIN_LIMIT`].
#[derive(Debug, Clone)]
pub struct VlcDictionary<T> {
    buckets: Vec<Vec<DictionaryEntry<T>>>,
}

impl<T> Default for VlcDictionary<T> {
    fn default() -> Self {
        Self::new(0)
    }
}

impl<T> VlcDictionary<T> {
    /// Initializes a dictionary with `initial_size` buckets (`vlc_dictionary_init`).
    ///
    /// When `initial_size == 0`, no bucket storage is allocated until the first insert.
    pub fn new(initial_size: usize) -> Self {
        let mut buckets = Vec::new();
        if initial_size > 0 {
            buckets.resize_with(initial_size, Vec::new);
        }
        Self { buckets }
    }

    /// Returns the current bucket table size (`i_size`).
    pub fn bucket_count(&self) -> usize {
        self.buckets.len()
    }

    /// Clears all entries and resets the bucket table (`vlc_dictionary_clear`).
    pub fn clear(&mut self) {
        self.buckets.clear();
    }

    /// Clears all entries, invoking `on_free` on every removed value (`vlc_dictionary_clear`).
    pub fn clear_with<F>(&mut self, mut on_free: F)
    where
        F: FnMut(T),
    {
        for bucket in self.buckets.drain(..) {
            for entry in bucket {
                on_free(entry.value);
            }
        }
    }

    /// Returns `true` if `key` is present in the dictionary (`vlc_dictionary_has_key`).
    pub fn has_key(&self, key: &str) -> bool {
        if self.buckets.is_empty() {
            return false;
        }
        let pos = dict_hash(key, self.buckets.len());
        self.buckets[pos].iter().any(|entry| entry.key == key)
    }

    /// Looks up the value associated with `key` (`vlc_dictionary_value_for_key`).
    pub fn value_for_key(&self, key: &str) -> Option<&T> {
        if self.buckets.is_empty() {
            return None;
        }
        let pos = dict_hash(key, self.buckets.len());
        self.buckets[pos]
            .iter()
            .find(|entry| entry.key == key)
            .map(|entry| &entry.value)
    }

    /// Looks up a mutable reference to the value associated with `key`.
    pub fn value_for_key_mut(&mut self, key: &str) -> Option<&mut T> {
        if self.buckets.is_empty() {
            return None;
        }
        let pos = dict_hash(key, self.buckets.len());
        self.buckets[pos]
            .iter_mut()
            .find(|entry| entry.key == key)
            .map(|entry| &mut entry.value)
    }

    /// Returns the total number of entries stored (`vlc_dictionary_keys_count`).
    pub fn keys_count(&self) -> usize {
        self.buckets.iter().map(Vec::len).sum()
    }

    /// Returns `true` when the dictionary contains zero entries (`vlc_dictionary_is_empty`).
    pub fn is_empty(&self) -> bool {
        self.buckets.iter().all(Vec::is_empty)
    }

    /// Collects all keys currently stored in the dictionary (`vlc_dictionary_all_keys`).
    pub fn all_keys(&self) -> Vec<String> {
        let mut keys = Vec::with_capacity(self.keys_count());
        for bucket in &self.buckets {
            for entry in bucket {
                keys.push(entry.key.clone());
            }
        }
        keys
    }

    /// Inserts a key-value pair into the dictionary (`vlc_dictionary_insert`).
    pub fn insert(&mut self, key: impl Into<String>, value: T) {
        self.insert_impl(key.into(), value, true);
    }

    fn insert_impl(&mut self, key: String, value: T, rebuild: bool) {
        if self.buckets.is_empty() {
            self.buckets.resize_with(1, Vec::new);
        }

        let pos = dict_hash(&key, self.buckets.len());
        // Prepend at index 0 to match C's `p_entry->p_next = p_dict->p_entries[i_pos]`.
        self.buckets[pos].insert(0, DictionaryEntry { key, value });

        if rebuild && self.buckets[pos].len() > REHASH_BUCKET_CHAIN_LIMIT {
            let new_size = self.buckets.len().saturating_add(2).saturating_mul(3) / 2;
            let mut new_dict = Self::new(new_size);
            let old_buckets = std::mem::take(&mut self.buckets);
            for bucket in old_buckets {
                for entry in bucket {
                    new_dict.insert_impl(entry.key, entry.value, false);
                }
            }
            self.buckets = new_dict.buckets;
        }
    }

    /// Removes the first entry matching `key` and returns its value
    /// (`vlc_dictionary_remove_value_for_key`).
    pub fn remove_value_for_key(&mut self, key: &str) -> Option<T> {
        if self.buckets.is_empty() {
            return None;
        }
        let pos = dict_hash(key, self.buckets.len());
        let bucket = &mut self.buckets[pos];
        if let Some(idx) = bucket.iter().position(|entry| entry.key == key) {
            Some(bucket.remove(idx).value)
        } else {
            None
        }
    }

    /// Removes the first entry matching `key` and passes its value to `on_free`
    /// (`vlc_dictionary_remove_value_for_key`).
    pub fn remove_value_for_key_with<F>(&mut self, key: &str, mut on_free: F) -> bool
    where
        F: FnMut(T),
    {
        if let Some(value) = self.remove_value_for_key(key) {
            on_free(value);
            true
        } else {
            false
        }
    }
}

/// Validates that `dict` contains exactly the keys in `our_keys` mapped to their
/// respective slice indices (`0..our_keys.len()`).
///
/// Port of `test_dictionary_validity` from `src/test/dictionary.c`.
pub fn test_dictionary_validity(dict: &VlcDictionary<usize>, our_keys: &[&str]) -> VlcResult<()> {
    let keys = dict.all_keys();

    for key in &keys {
        if !our_keys.iter().any(|&expected| expected == key.as_str()) {
            return Err(VlcError::Generic(format!(
                "unexpected dictionary key: {key:?}"
            )));
        }
    }

    if keys.len() != our_keys.len() {
        return Err(VlcError::Generic(format!(
            "dictionary key count mismatch: got {}, expected {}",
            keys.len(),
            our_keys.len()
        )));
    }

    for (idx, &expected_key) in our_keys.iter().enumerate() {
        match dict.value_for_key(expected_key) {
            Some(&val) if val == idx => {}
            Some(&val) => {
                return Err(VlcError::Generic(format!(
                    "value mismatch for key {expected_key:?}: got {val}, expected {idx}"
                )));
            }
            None => {
                return Err(VlcError::NotFound(format!(
                    "missing expected key {expected_key:?}"
                )));
            }
        }
    }

    Ok(())
}

/// Executes the full test sequence ported from `main()` in `src/test/dictionary.c`.
pub fn run_dictionary_test() -> VlcResult<()> {
    let size = OUR_KEYS.len();
    let mut dict = VlcDictionary::new(0);

    if dict.keys_count() != 0 || !dict.is_empty() {
        return Err(VlcError::Generic(
            "newly initialized dictionary must be empty".to_string(),
        ));
    }

    if !dict.all_keys().is_empty() {
        return Err(VlcError::Generic(
            "all_keys on empty dictionary must be empty".to_string(),
        ));
    }

    // Insert values sequentially and verify presence/absence invariants at each step.
    for (i, &key) in OUR_KEYS.iter().enumerate() {
        dict.insert(key, i);
        if !dict.has_key(key) {
            return Err(VlcError::NotFound(format!(
                "inserted key {key:?} not found"
            )));
        }
        for &later_key in &OUR_KEYS[(i + 1)..] {
            if dict.has_key(later_key) {
                return Err(VlcError::Generic(format!(
                    "uninserted key {later_key:?} unexpectedly present"
                )));
            }
        }
    }

    if dict.is_empty() {
        return Err(VlcError::Generic(
            "populated dictionary must not report empty".to_string(),
        ));
    }

    test_dictionary_validity(&dict, &OUR_KEYS)?;

    let removed = dict.remove_value_for_key(OUR_KEYS[size - 1]);
    if removed != Some(size - 1) {
        return Err(VlcError::Generic(format!(
            "removed value mismatch: got {removed:?}, expected {:?}",
            Some(size - 1)
        )));
    }

    test_dictionary_validity(&dict, &OUR_KEYS[..(size - 1)])?;

    dict.clear();

    if dict.keys_count() != 0 || !dict.is_empty() {
        return Err(VlcError::Generic(
            "cleared dictionary must have zero keys and be empty".to_string(),
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_upstream_dictionary_suite() {
        run_dictionary_test().expect("upstream dictionary.c test suite should succeed");
    }

    #[test]
    fn test_empty_and_zero_capacity_dictionary() {
        let mut dict: VlcDictionary<usize> = VlcDictionary::new(0);
        assert_eq!(dict.bucket_count(), 0);
        assert_eq!(dict.keys_count(), 0);
        assert!(dict.is_empty());
        assert!(!dict.has_key("Hello"));
        assert_eq!(dict.value_for_key("Hello"), None);
        assert_eq!(dict.remove_value_for_key("Hello"), None);
        assert!(dict.all_keys().is_empty());

        dict.insert("alpha", 42);
        assert!(dict.bucket_count() >= 1);
        assert_eq!(dict.value_for_key("alpha"), Some(&42));
        dict.clear();
        assert_eq!(dict.bucket_count(), 0);
        assert!(dict.is_empty());
    }

    #[test]
    fn test_bucket_rehash_and_case_sensitivity() {
        let mut dict = VlcDictionary::new(1);
        assert_eq!(dict.bucket_count(), 1);

        for (i, &key) in OUR_KEYS.iter().enumerate() {
            dict.insert(key, i);
        }

        // Inserting 9 keys into 1 initial bucket must trigger rehashing (> 3 per bucket).
        assert!(dict.bucket_count() > 1);
        assert_eq!(dict.keys_count(), OUR_KEYS.len());
        assert_eq!(dict.value_for_key("Frostnipped"), Some(&3));
        assert_eq!(dict.value_for_key("frostnipped"), Some(&4));
        assert_eq!(dict.value_for_key("Hello"), Some(&0));
        assert_eq!(dict.value_for_key("Hella"), Some(&1));
    }

    #[test]
    fn test_remove_and_clear_callbacks() {
        let mut dict = VlcDictionary::new(4);
        dict.insert("first", 10usize);
        dict.insert("second", 20usize);
        dict.insert("third", 30usize);

        let mut freed = Vec::new();
        assert!(dict.remove_value_for_key_with("second", |v| freed.push(v)));
        assert!(!dict.remove_value_for_key_with("missing", |v| freed.push(v)));
        assert_eq!(freed, vec![20]);
        assert_eq!(dict.keys_count(), 2);

        dict.clear_with(|v| freed.push(v));
        freed.sort_unstable();
        assert_eq!(freed, vec![10, 20, 30]);
        assert!(dict.is_empty());

        let mut mismatch_dict = VlcDictionary::new(2);
        mismatch_dict.insert("unexpected", 0usize);
        assert!(test_dictionary_validity(&mismatch_dict, &["expected"]).is_err());
    }
}
