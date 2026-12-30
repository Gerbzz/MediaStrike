//! Pure-Rust port of `videolan/vlc` `modules/text_renderer/freetype/lru.c`
//! (and its public interface in `modules/text_renderer/freetype/lru.h`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2020 - VideoLabs, VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::HashMap;
use std::fmt;

/// Internal entry node stored in the LRU cache (`struct vlc_lru_entry`).
struct VlcLruEntry<T> {
    key: String,
    value: T,
    prev: Option<usize>,
    next: Option<usize>,
}

/// Least-recently-used string-keyed cache (`struct vlc_lru`).
///
/// Matches upstream `modules/text_renderer/freetype/lru.c` semantics:
/// - `get` promotes an existing entry to the front (most-recently-used).
/// - `insert` adds at the front and evicts the least-recently-used (`last`)
///   entry whenever the total key count reaches or exceeds `max` (`>= max`),
///   matching `vlc_dictionary_keys_count(&lru->dict) >= lru->max`.
/// - `apply` visits entries from most-recently-used to least-recently-used.
pub struct VlcLru<T> {
    release_value: Option<Box<dyn FnMut(T)>>,
    max: usize,
    dict: HashMap<String, usize>,
    entries: Vec<Option<VlcLruEntry<T>>>,
    free_slots: Vec<usize>,
    head: Option<usize>,
    last: Option<usize>,
}

impl<T> VlcLru<T> {
    /// Creates a new LRU cache without an explicit release callback
    /// (`vlc_lru_New(max, NULL, NULL)`).
    pub fn new(max: usize) -> Self {
        Self {
            release_value: None,
            max,
            dict: HashMap::with_capacity(max),
            entries: Vec::with_capacity(max),
            free_slots: Vec::new(),
            head: None,
            last: None,
        }
    }

    /// Creates a new LRU cache with a custom value-release callback
    /// (`vlc_lru_New(max, releaseValue, priv)`).
    pub fn with_release<F>(max: usize, release_value: F) -> Self
    where
        F: FnMut(T) + 'static,
    {
        Self {
            release_value: Some(Box::new(release_value)),
            max,
            dict: HashMap::with_capacity(max),
            entries: Vec::with_capacity(max),
            free_slots: Vec::new(),
            head: None,
            last: None,
        }
    }

    /// Creates a new LRU cache with an optional boxed release callback.
    pub fn from_parts(max: usize, release_value: Option<Box<dyn FnMut(T)>>) -> Self {
        Self {
            release_value,
            max,
            dict: HashMap::with_capacity(max),
            entries: Vec::with_capacity(max),
            free_slots: Vec::new(),
            head: None,
            last: None,
        }
    }

    /// Returns the configured `max` threshold.
    pub fn max(&self) -> usize {
        self.max
    }

    /// Returns the number of entries currently stored in the cache.
    pub fn len(&self) -> usize {
        self.dict.len()
    }

    /// Returns `true` if the cache contains no entries.
    pub fn is_empty(&self) -> bool {
        self.dict.is_empty()
    }

    /// Checks whether `key` is present without modifying LRU ordering
    /// (`vlc_lru_HasKey`).
    pub fn has_key(&self, key: &str) -> bool {
        self.dict.contains_key(key)
    }

    /// Looks up `key`, promoting it to most-recently-used if present
    /// (`vlc_lru_Get`).
    pub fn get(&mut self, key: &str) -> Option<&T> {
        let idx = *self.dict.get(key)?;
        self.move_to_front(idx);
        self.entries[idx].as_ref().map(|e| &e.value)
    }

    /// Mutable variant of [`VlcLru::get`], promoting `key` to
    /// most-recently-used if present.
    pub fn get_mut(&mut self, key: &str) -> Option<&mut T> {
        let idx = *self.dict.get(key)?;
        self.move_to_front(idx);
        self.entries[idx].as_mut().map(|e| &mut e.value)
    }

    /// Inserts `key` and `value` at the front of the cache (`vlc_lru_Insert`).
    ///
    /// If `key` already exists, its previous value is passed to `release_value`
    /// (if configured) and the entry is promoted to the front.
    /// When inserting a new key brings `len() >= max`, the least-recently-used
    /// entry (`last`) is evicted and released.
    pub fn insert(&mut self, key: &str, value: T) {
        if let Some(&existing_idx) = self.dict.get(key) {
            if let Some(entry) = self.entries[existing_idx].as_mut() {
                let old_value = std::mem::replace(&mut entry.value, value);
                if let Some(ref mut release) = self.release_value {
                    release(old_value);
                }
            }
            self.move_to_front(existing_idx);
            return;
        }

        let idx = self.alloc_slot(VlcLruEntry {
            key: key.to_owned(),
            value,
            prev: None,
            next: None,
        });
        self.dict.insert(key.to_owned(), idx);
        self.push_front(idx);

        if self.dict.len() >= self.max {
            if let Some(last_idx) = self.last {
                self.unlink(last_idx);
                if let Some(removed) = self.free_slot(last_idx) {
                    self.dict.remove(&removed.key);
                    if let Some(ref mut release) = self.release_value {
                        release(removed.value);
                    }
                }
            }
        }
    }

    /// Iterates over all cached entries from most-recently-used to
    /// least-recently-used (`vlc_lru_Apply`).
    pub fn apply<F>(&self, mut func: F)
    where
        F: FnMut(&str, &T),
    {
        let mut cur = self.head;
        while let Some(idx) = cur {
            if let Some(entry) = self.entries[idx].as_ref() {
                func(&entry.key, &entry.value);
                cur = entry.next;
            } else {
                break;
            }
        }
    }

    /// Mutable variant of [`VlcLru::apply`].
    pub fn apply_mut<F>(&mut self, mut func: F)
    where
        F: FnMut(&str, &mut T),
    {
        let mut cur = self.head;
        while let Some(idx) = cur {
            let next = if let Some(entry) = self.entries[idx].as_mut() {
                func(&entry.key, &mut entry.value);
                entry.next
            } else {
                break;
            };
            cur = next;
        }
    }

    /// Consumes and releases the cache and all stored entries (`vlc_lru_Release`).
    pub fn release(self) {
        drop(self);
    }

    fn alloc_slot(&mut self, entry: VlcLruEntry<T>) -> usize {
        if let Some(idx) = self.free_slots.pop() {
            self.entries[idx] = Some(entry);
            idx
        } else {
            let idx = self.entries.len();
            self.entries.push(Some(entry));
            idx
        }
    }

    fn free_slot(&mut self, idx: usize) -> Option<VlcLruEntry<T>> {
        let entry = self.entries[idx].take();
        if entry.is_some() {
            self.free_slots.push(idx);
        }
        entry
    }

    fn unlink(&mut self, idx: usize) {
        let (prev, next) = match self.entries[idx].as_ref() {
            Some(e) => (e.prev, e.next),
            None => return,
        };

        match prev {
            Some(p) => {
                if let Some(pe) = self.entries[p].as_mut() {
                    pe.next = next;
                }
            }
            None => {
                self.head = next;
            }
        }

        match next {
            Some(n) => {
                if let Some(ne) = self.entries[n].as_mut() {
                    ne.prev = prev;
                }
            }
            None => {
                self.last = prev;
            }
        }

        if let Some(e) = self.entries[idx].as_mut() {
            e.prev = None;
            e.next = None;
        }
    }

    fn push_front(&mut self, idx: usize) {
        let old_head = self.head;
        if let Some(e) = self.entries[idx].as_mut() {
            e.prev = None;
            e.next = old_head;
        }
        match old_head {
            Some(h) => {
                if let Some(he) = self.entries[h].as_mut() {
                    he.prev = Some(idx);
                }
            }
            None => {
                self.last = Some(idx);
            }
        }
        self.head = Some(idx);
    }

    fn move_to_front(&mut self, idx: usize) {
        if self.head == Some(idx) {
            return;
        }
        self.unlink(idx);
        self.push_front(idx);
    }
}

impl<T> Drop for VlcLru<T> {
    fn drop(&mut self) {
        let mut release = self.release_value.take();
        self.dict.clear();
        let mut cur = self.head.take();
        self.last = None;
        while let Some(idx) = cur {
            if let Some(entry) = self.entries[idx].take() {
                cur = entry.next;
                if let Some(ref mut cb) = release {
                    cb(entry.value);
                }
            } else {
                break;
            }
        }
        self.entries.clear();
        self.free_slots.clear();
    }
}

impl<T: fmt::Debug> fmt::Debug for VlcLru<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut ordered = Vec::with_capacity(self.dict.len());
        let mut cur = self.head;
        while let Some(idx) = cur {
            if let Some(entry) = self.entries[idx].as_ref() {
                ordered.push((entry.key.as_str(), &entry.value));
                cur = entry.next;
            } else {
                break;
            }
        }
        let mut list = f.debug_struct("VlcLru");
        list.field("max", &self.max);
        list.field("len", &self.dict.len());
        list.field("entries", &ordered);
        list.finish()
    }
}

/// C-API compatible wrapper for [`VlcLru::from_parts`] (`vlc_lru_New`).
pub fn vlc_lru_new<T>(max: usize, release_value: Option<Box<dyn FnMut(T)>>) -> VlcLru<T> {
    VlcLru::from_parts(max, release_value)
}

/// C-API compatible wrapper for [`VlcLru::release`] (`vlc_lru_Release`).
pub fn vlc_lru_release<T>(lru: VlcLru<T>) {
    lru.release();
}

/// C-API compatible wrapper for [`VlcLru::has_key`] (`vlc_lru_HasKey`).
pub fn vlc_lru_has_key<T>(lru: &VlcLru<T>, key: &str) -> bool {
    lru.has_key(key)
}

/// C-API compatible wrapper for [`VlcLru::get`] (`vlc_lru_Get`).
pub fn vlc_lru_get<'a, T>(lru: &'a mut VlcLru<T>, key: &str) -> Option<&'a T> {
    lru.get(key)
}

/// C-API compatible wrapper for [`VlcLru::insert`] (`vlc_lru_Insert`).
pub fn vlc_lru_insert<T>(lru: &mut VlcLru<T>, key: &str, value: T) {
    lru.insert(key, value);
}

/// C-API compatible wrapper for [`VlcLru::apply`] (`vlc_lru_Apply`).
pub fn vlc_lru_apply<T, F>(lru: &VlcLru<T>, func: F)
where
    F: FnMut(&str, &T),
{
    lru.apply(func);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn insert_get_and_mru_eviction_order() {
        let released: Rc<RefCell<Vec<i32>>> = Rc::new(RefCell::new(Vec::new()));
        let released_cb = Rc::clone(&released);

        let mut lru = vlc_lru_new(
            4,
            Some(Box::new(move |val: i32| {
                released_cb.borrow_mut().push(val);
            })),
        );

        vlc_lru_insert(&mut lru, "a", 1);
        vlc_lru_insert(&mut lru, "b", 2);
        vlc_lru_insert(&mut lru, "c", 3);
        assert_eq!(lru.len(), 3);
        assert!(vlc_lru_has_key(&lru, "a"));
        assert!(vlc_lru_has_key(&lru, "b"));
        assert!(vlc_lru_has_key(&lru, "c"));
        assert!(!vlc_lru_has_key(&lru, "missing"));

        // Promote "a" to MRU; order becomes ["a", "c", "b"].
        assert_eq!(vlc_lru_get(&mut lru, "a"), Some(&1));
        assert_eq!(vlc_lru_get(&mut lru, "missing"), None);

        let mut order = Vec::new();
        vlc_lru_apply(&lru, |k, v| order.push((k.to_owned(), *v)));
        assert_eq!(
            order,
            vec![("a".into(), 1), ("c".into(), 3), ("b".into(), 2)]
        );

        // 4th insert reaches `max` (4), evicting LRU ("b" -> 2).
        vlc_lru_insert(&mut lru, "d", 4);
        assert_eq!(lru.len(), 3);
        assert!(!vlc_lru_has_key(&lru, "b"));
        assert_eq!(*released.borrow(), vec![2]);

        let mut order_after = Vec::new();
        vlc_lru_apply(&lru, |k, v| order_after.push((k.to_owned(), *v)));
        assert_eq!(
            order_after,
            vec![("d".into(), 4), ("a".into(), 1), ("c".into(), 3)]
        );
    }

    #[test]
    fn replace_existing_key_and_release_all() {
        let released: Rc<RefCell<Vec<&'static str>>> = Rc::new(RefCell::new(Vec::new()));
        let released_cb = Rc::clone(&released);

        let mut lru = VlcLru::with_release(3, move |val: &'static str| {
            released_cb.borrow_mut().push(val);
        });

        lru.insert("k1", "v1_old");
        lru.insert("k2", "v2");
        assert_eq!(lru.len(), 2);

        // Replacing "k1" releases "v1_old" and promotes "k1" to MRU.
        lru.insert("k1", "v1_new");
        assert_eq!(lru.len(), 2);
        assert_eq!(*released.borrow(), vec!["v1_old"]);
        assert_eq!(lru.get("k1"), Some(&"v1_new"));

        let mut keys = Vec::new();
        lru.apply(|k, _| keys.push(k.to_owned()));
        assert_eq!(keys, vec!["k1".to_owned(), "k2".to_owned()]);

        vlc_lru_release(lru);
        assert_eq!(*released.borrow(), vec!["v1_old", "v1_new", "v2"]);
    }

    #[test]
    fn max_zero_and_one_evict_immediately() {
        let released: Rc<RefCell<Vec<usize>>> = Rc::new(RefCell::new(Vec::new()));

        for max in [0usize, 1usize] {
            released.borrow_mut().clear();
            let cb = Rc::clone(&released);
            let mut lru = VlcLru::with_release(max, move |v: usize| cb.borrow_mut().push(v));
            lru.insert("x", 10);
            lru.insert("y", 20);
            assert!(lru.is_empty());
            assert!(!lru.has_key("x"));
            assert!(!lru.has_key("y"));
            assert_eq!(*released.borrow(), vec![10, 20]);
        }
    }

    #[test]
    fn debug_formatting_preserves_mru_order() {
        let mut lru = VlcLru::new(4);
        lru.insert("first", 1);
        lru.insert("second", 2);
        let dbg = format!("{lru:?}");
        assert!(dbg.contains("max: 4"));
        assert!(dbg.contains("len: 2"));
        assert!(dbg.contains(r#"[("second", 2), ("first", 1)]"#));
    }
}
