//! Pure-Rust port of `videolan/vlc` `modules/text_renderer/freetype/lru.h`.
//!
//! Least-recently-used (LRU) string-keyed cache interface originally defined for
//! the FreeType text renderer module.
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2020 - VideoLabs, VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later) as distributed in `videolan/vlc`.

use std::collections::HashMap;
use std::fmt;

#[allow(unused_imports)]
use crate::prelude::*;

/// Intrusive arena node stored inside [`VlcLru`].
struct LruEntry<V> {
    key: String,
    value: Option<V>,
    prev: Option<usize>,
    next: Option<usize>,
}

/// Callback type invoked when a cached value is evicted, overwritten, or
/// released when the cache is dropped.
pub type LruReleaseFn<V> = Box<dyn FnMut(V)>;

/// Least-recently-used (LRU) cache keyed by string (`vlc_lru`).
///
/// Maintains O(1) key lookup via a `HashMap` and O(1) recency ordering via an
/// index-linked doubly-linked list stored in a `Vec` arena (head = MRU,
/// tail = LRU).
pub struct VlcLru<V> {
    max: usize,
    release_value: Option<LruReleaseFn<V>>,
    map: HashMap<String, usize>,
    entries: Vec<Option<LruEntry<V>>>,
    free_indices: Vec<usize>,
    head: Option<usize>,
    tail: Option<usize>,
}

/// C-style type alias matching upstream `typedef struct vlc_lru vlc_lru;`.
#[allow(non_camel_case_types)]
pub type vlc_lru<V> = VlcLru<V>;

impl<V> VlcLru<V> {
    /// Creates a new LRU cache with capacity `max` and no release callback.
    pub fn new(max: usize) -> Self {
        Self {
            max,
            release_value: None,
            map: HashMap::with_capacity(max),
            entries: Vec::with_capacity(max),
            free_indices: Vec::new(),
            head: None,
            tail: None,
        }
    }

    /// Creates a new LRU cache with capacity `max` and a value-release callback
    /// (`vlc_lru_New`).
    ///
    /// The callback is invoked whenever an entry is evicted due to capacity,
    /// overwritten by an insert with the same key, or released via
    /// [`VlcLru::release`] / [`Drop`].
    pub fn with_release<F>(max: usize, release_value: F) -> Self
    where
        F: FnMut(V) + 'static,
    {
        Self {
            max,
            release_value: Some(Box::new(release_value)),
            map: HashMap::with_capacity(max),
            entries: Vec::with_capacity(max),
            free_indices: Vec::new(),
            head: None,
            tail: None,
        }
    }

    /// Creates a new LRU cache using a boxed release callback, matching
    /// `vlc_lru_New(max, releaseValue, priv)`.
    pub fn from_boxed_release(max: usize, release_value: Option<LruReleaseFn<V>>) -> Self {
        Self {
            max,
            release_value,
            map: HashMap::with_capacity(max),
            entries: Vec::with_capacity(max),
            free_indices: Vec::new(),
            head: None,
            tail: None,
        }
    }

    /// Returns the configured maximum number of cached entries.
    pub fn capacity(&self) -> usize {
        self.max
    }

    /// Returns the current number of cached entries.
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// Returns `true` if the cache currently contains no entries.
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// Returns `true` if `key` is present without modifying recency order
    /// (`vlc_lru_HasKey`).
    pub fn has_key(&self, key: &str) -> bool {
        self.map.contains_key(key)
    }

    /// Looks up `key`, promoting it to most-recently-used if present
    /// (`vlc_lru_Get`).
    pub fn get(&mut self, key: &str) -> Option<&V> {
        let idx = *self.map.get(key)?;
        self.move_to_front(idx);
        self.entries[idx].as_ref().and_then(|e| e.value.as_ref())
    }

    /// Looks up `key` mutably, promoting it to most-recently-used if present.
    pub fn get_mut(&mut self, key: &str) -> Option<&mut V> {
        let idx = *self.map.get(key)?;
        self.move_to_front(idx);
        self.entries[idx].as_mut().and_then(|e| e.value.as_mut())
    }

    /// Looks up `key`, returning [`VlcError::NotFound`] if absent.
    pub fn try_get(&mut self, key: &str) -> VlcResult<&V> {
        self.get(key)
            .ok_or_else(|| VlcError::NotFound(format!("lru key not found: {key}")))
    }

    /// Inserts `key` -> `value` as most-recently-used (`vlc_lru_Insert`).
    ///
    /// If `max == 0`, `value` is immediately passed to the release callback (if
    /// configured) and dropped. If `key` already exists, its previous value is
    /// released and the entry is promoted to most-recently-used. If the cache is
    /// full, the least-recently-used entry is evicted and its value is
    /// released.
    pub fn insert(&mut self, key: impl Into<String>, value: V) {
        if self.max == 0 {
            self.invoke_release(value);
            return;
        }

        let key = key.into();
        if let Some(&idx) = self.map.get(&key) {
            let old_val = self.entries[idx]
                .as_mut()
                .and_then(|entry| entry.value.replace(value));
            self.move_to_front(idx);
            if let Some(old) = old_val {
                self.invoke_release(old);
            }
            return;
        }

        if self.map.len() >= self.max {
            if let Some(lru_idx) = self.tail {
                self.unlink(lru_idx);
                if let Some(mut evicted) = self.entries[lru_idx].take() {
                    self.map.remove(&evicted.key);
                    self.free_indices.push(lru_idx);
                    if let Some(old) = evicted.value.take() {
                        self.invoke_release(old);
                    }
                }
            }
        }

        let idx = if let Some(free) = self.free_indices.pop() {
            free
        } else {
            self.entries.push(None);
            self.entries.len() - 1
        };

        self.entries[idx] = Some(LruEntry {
            key: key.clone(),
            value: Some(value),
            prev: None,
            next: None,
        });
        self.map.insert(key, idx);
        self.push_front(idx);
    }

    /// Applies `func` to every `(key, value)` pair in most-recently-used to
    /// least-recently-used order (`vlc_lru_Apply`).
    pub fn apply<F>(&self, mut func: F)
    where
        F: FnMut(&str, &V),
    {
        let mut cur = self.head;
        while let Some(idx) = cur {
            if let Some(entry) = &self.entries[idx] {
                if let Some(val) = &entry.value {
                    func(&entry.key, val);
                }
                cur = entry.next;
            } else {
                break;
            }
        }
    }

    /// Applies `func` mutably to every `(key, value)` pair in
    /// most-recently-used to least-recently-used order.
    pub fn apply_mut<F>(&mut self, mut func: F)
    where
        F: FnMut(&str, &mut V),
    {
        let mut cur = self.head;
        while let Some(idx) = cur {
            if let Some(entry) = self.entries[idx].as_mut() {
                let next = entry.next;
                if let Some(val) = entry.value.as_mut() {
                    func(&entry.key, val);
                }
                cur = next;
            } else {
                break;
            }
        }
    }

    /// Clears all entries, invoking the release callback on each stored value.
    pub fn clear(&mut self) {
        let mut cur = self.head.take();
        self.tail = None;
        self.map.clear();
        while let Some(idx) = cur {
            if let Some(mut entry) = self.entries[idx].take() {
                cur = entry.next;
                if let Some(val) = entry.value.take() {
                    self.invoke_release(val);
                }
            } else {
                break;
            }
        }
        self.entries.clear();
        self.free_indices.clear();
    }

    /// Releases the cache and all contained values (`vlc_lru_Release`).
    pub fn release(self) {
        drop(self);
    }

    fn invoke_release(&mut self, value: V) {
        if let Some(cb) = self.release_value.as_mut() {
            cb(value);
        }
    }

    fn unlink(&mut self, idx: usize) {
        let (prev, next) = match self.entries[idx].as_ref() {
            Some(entry) => (entry.prev, entry.next),
            None => return,
        };

        if let Some(p) = prev {
            if let Some(prev_entry) = self.entries[p].as_mut() {
                prev_entry.next = next;
            }
        } else {
            self.head = next;
        }

        if let Some(n) = next {
            if let Some(next_entry) = self.entries[n].as_mut() {
                next_entry.prev = prev;
            }
        } else {
            self.tail = prev;
        }

        if let Some(entry) = self.entries[idx].as_mut() {
            entry.prev = None;
            entry.next = None;
        }
    }

    fn push_front(&mut self, idx: usize) {
        let old_head = self.head;
        if let Some(entry) = self.entries[idx].as_mut() {
            entry.prev = None;
            entry.next = old_head;
        }
        if let Some(h) = old_head {
            if let Some(head_entry) = self.entries[h].as_mut() {
                head_entry.prev = Some(idx);
            }
        } else {
            self.tail = Some(idx);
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

impl<V> Drop for VlcLru<V> {
    fn drop(&mut self) {
        self.clear();
    }
}

impl<V: fmt::Debug> fmt::Debug for VlcLru<V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut items = Vec::with_capacity(self.map.len());
        let mut cur = self.head;
        while let Some(idx) = cur {
            if let Some(entry) = self.entries[idx].as_ref() {
                if let Some(val) = entry.value.as_ref() {
                    items.push((entry.key.as_str(), val));
                }
                cur = entry.next;
            } else {
                break;
            }
        }
        f.debug_struct("VlcLru")
            .field("max", &self.max)
            .field("len", &self.map.len())
            .field("has_release_cb", &self.release_value.is_some())
            .field("entries_mru_to_lru", &items)
            .finish()
    }
}

/// Functional wrapper matching C `vlc_lru_New`.
pub fn vlc_lru_new<V>(max: usize, release_value: Option<LruReleaseFn<V>>) -> VlcLru<V> {
    VlcLru::from_boxed_release(max, release_value)
}

/// Functional wrapper matching C `vlc_lru_Release`.
pub fn vlc_lru_release<V>(lru: VlcLru<V>) {
    lru.release();
}

/// Functional wrapper matching C `vlc_lru_HasKey`.
pub fn vlc_lru_has_key<V>(lru: &VlcLru<V>, key: &str) -> bool {
    lru.has_key(key)
}

/// Functional wrapper matching C `vlc_lru_Get`.
pub fn vlc_lru_get<'a, V>(lru: &'a mut VlcLru<V>, key: &str) -> Option<&'a V> {
    lru.get(key)
}

/// Functional wrapper matching C `vlc_lru_Insert`.
pub fn vlc_lru_insert<V>(lru: &mut VlcLru<V>, key: &str, value: V) {
    lru.insert(key, value);
}

/// Functional wrapper matching C `vlc_lru_Apply`.
pub fn vlc_lru_apply<V, F>(lru: &VlcLru<V>, func: F)
where
    F: FnMut(&str, &V),
{
    lru.apply(func);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn insert_get_and_eviction_order() {
        let released = Rc::new(RefCell::new(Vec::new()));
        let released_cb = Rc::clone(&released);

        let mut lru = vlc_lru_new(
            2,
            Some(Box::new(move |val: i32| {
                released_cb.borrow_mut().push(val);
            })),
        );

        vlc_lru_insert(&mut lru, "a", 1);
        vlc_lru_insert(&mut lru, "b", 2);
        assert!(vlc_lru_has_key(&lru, "a"));
        assert!(vlc_lru_has_key(&lru, "b"));
        assert_eq!(lru.len(), 2);

        // Accessing "a" promotes it to MRU so "b" becomes LRU.
        assert_eq!(vlc_lru_get(&mut lru, "a"), Some(&1));

        // Inserting "c" must evict "b" (value 2).
        vlc_lru_insert(&mut lru, "c", 3);
        assert!(!vlc_lru_has_key(&lru, "b"));
        assert!(vlc_lru_has_key(&lru, "a"));
        assert!(vlc_lru_has_key(&lru, "c"));
        assert_eq!(*released.borrow(), vec![2]);

        // Release frees remaining entries in MRU -> LRU order ("c"=3, "a"=1).
        vlc_lru_release(lru);
        assert_eq!(*released.borrow(), vec![2, 3, 1]);
    }

    #[test]
    fn apply_preserves_mru_to_lru_and_has_key_does_not_promote() {
        let mut lru = VlcLru::new(3);
        lru.insert("first", 10);
        lru.insert("second", 20);
        lru.insert("third", 30);

        // has_key must not change recency order.
        assert!(lru.has_key("first"));
        assert!(!lru.has_key("missing"));

        let mut order = Vec::new();
        vlc_lru_apply(&lru, |k, v| order.push((k.to_owned(), *v)));
        assert_eq!(
            order,
            vec![
                ("third".to_owned(), 30),
                ("second".to_owned(), 20),
                ("first".to_owned(), 10),
            ]
        );

        assert_eq!(lru.try_get("missing"), Err(VlcError::NotFound("lru key not found: missing".to_owned())));
        assert_eq!(lru.get("first"), Some(&10));

        order.clear();
        lru.apply(|k, v| order.push((k.to_owned(), *v)));
        assert_eq!(
            order,
            vec![
                ("first".to_owned(), 10),
                ("third".to_owned(), 30),
                ("second".to_owned(), 20),
            ]
        );
    }

    #[test]
    fn overwrite_and_zero_capacity_release_values() {
        let released = Rc::new(RefCell::new(Vec::new()));
        let released_cb = Rc::clone(&released);

        let mut lru = VlcLru::with_release(2, move |val: &str| {
            released_cb.borrow_mut().push(val.to_owned());
        });

        lru.insert("k1", "v1");
        lru.insert("k2", "v2");
        // Overwriting "k1" releases "v1" and promotes "k1" to MRU.
        lru.insert("k1", "v1_new");
        assert_eq!(lru.len(), 2);
        assert_eq!(lru.get("k1"), Some(&"v1_new"));
        assert_eq!(*released.borrow(), vec!["v1".to_owned()]);

        // Zero-capacity cache immediately releases inserted values.
        let zero_released = Rc::new(RefCell::new(Vec::new()));
        let zero_cb = Rc::clone(&zero_released);
        let mut zero_lru = VlcLru::with_release(0, move |val: i32| {
            zero_cb.borrow_mut().push(val);
        });
        zero_lru.insert("x", 99);
        assert!(zero_lru.is_empty());
        assert_eq!(*zero_released.borrow(), vec![99]);
    }

    #[test]
    fn debug_formatting_and_mut_access() {
        let mut lru = VlcLru::new(3);
        assert_eq!(lru.capacity(), 3);
        lru.insert("first", 1);
        lru.insert("second", 2);

        if let Some(v) = lru.get_mut("first") {
            *v += 10;
        }
        lru.apply_mut(|_, v| *v *= 2);

        let dbg = format!("{lru:?}");
        assert!(dbg.contains("max: 3"));
        assert!(dbg.contains("len: 2"));
        assert!(dbg.contains(r#"[("first", 22), ("second", 4)]"#));

        lru.clear();
        assert!(lru.is_empty());
    }
}
