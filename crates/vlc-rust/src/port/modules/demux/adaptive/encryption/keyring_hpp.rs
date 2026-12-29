//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/encryption/Keyring.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/demux/adaptive/encryption/Keyring.hpp`
//! - Copyright (C) 2019 VideoLabs, VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;

use crate::prelude::*;

/// Key material stored in the adaptive encryption keyring (`adaptive::encryption::KeyringKey`).
pub type KeyringKey = Vec<u8>;

/// Default maximum number of cached keys in [`Keyring`] (`Keyring::MAX_KEYS`).
pub const KEYRING_MAX_KEYS: usize = 50;

/// Expected AES-128 key size in bytes for adaptive HLS/DASH key retrieval.
pub const KEYRING_AES_KEY_SIZE: usize = 16;

/// Abstraction over `adaptive::SharedResources` for fetching encryption key payloads by URI.
pub trait KeyResourceProvider {
    /// Fetches raw key bytes for `uri`.
    fn retrieve_key(&self, uri: &str) -> VlcResult<KeyringKey>;
}

/// Default in-memory key resource provider useful for deterministic lookups and testing.
#[derive(Debug, Default, Clone)]
pub struct MemoryKeyResources {
    entries: BTreeMap<String, KeyringKey>,
}

impl MemoryKeyResources {
    /// Creates an empty in-memory resource map.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a key payload for `uri`.
    pub fn insert(&mut self, uri: impl Into<String>, key: KeyringKey) {
        self.entries.insert(uri.into(), key);
    }
}

impl KeyResourceProvider for MemoryKeyResources {
    fn retrieve_key(&self, uri: &str) -> VlcResult<KeyringKey> {
        self.entries
            .get(uri)
            .cloned()
            .ok_or_else(|| VlcError::NotFound(uri.to_string()))
    }
}

#[derive(Debug, Default)]
struct KeyringState {
    keys: BTreeMap<String, KeyringKey>,
    lru: VecDeque<String>,
}

/// Thread-safe LRU cache for adaptive stream encryption keys (`adaptive::encryption::Keyring`).
#[derive(Debug)]
pub struct Keyring {
    object_name: String,
    max_keys: usize,
    state: Mutex<KeyringState>,
}

impl Default for Keyring {
    fn default() -> Self {
        Self::new("adaptive-keyring")
    }
}

impl Keyring {
    /// Maximum number of entries retained by default (`Keyring::MAX_KEYS = 50`).
    pub const MAX_KEYS: usize = KEYRING_MAX_KEYS;

    /// Required byte length for cached AES keys.
    pub const AES_KEY_SIZE: usize = KEYRING_AES_KEY_SIZE;

    /// Constructs a new [`Keyring`] associated with a VLC object label.
    pub fn new(object_name: impl Into<String>) -> Self {
        Self::with_max_keys(object_name, Self::MAX_KEYS)
    }

    /// Constructs a new [`Keyring`] with an explicit LRU capacity limit.
    pub fn with_max_keys(object_name: impl Into<String>, max_keys: usize) -> Self {
        Self {
            object_name: object_name.into(),
            max_keys,
            state: Mutex::new(KeyringState::default()),
        }
    }

    /// Returns the object label associated with this keyring.
    pub fn object_name(&self) -> &str {
        &self.object_name
    }

    /// Returns the maximum number of keys kept in the LRU cache.
    pub const fn max_keys(&self) -> usize {
        self.max_keys
    }

    /// Retrieves a key for `uri` from the cache, or fetches it via `resources` on a miss.
    ///
    /// Matches upstream `Keyring::getKey(SharedResources *, const std::string &)`:
    /// returns an empty `KeyringKey` if retrieval fails or the returned key is not 16 bytes.
    pub fn get_key(&self, resources: &dyn KeyResourceProvider, uri: &str) -> KeyringKey {
        self.get_key_with(uri, |target| resources.retrieve_key(target))
            .unwrap_or_default()
    }

    /// Retrieves a key for `uri`, returning a [`VlcResult`] so callers can inspect failures.
    pub fn try_get_key(
        &self,
        resources: &dyn KeyResourceProvider,
        uri: &str,
    ) -> VlcResult<KeyringKey> {
        self.get_key_with(uri, |target| resources.retrieve_key(target))
    }

    /// Retrieves a key for `uri` using a custom fetcher closure on cache misses.
    pub fn get_key_with<F>(&self, uri: &str, fetch: F) -> VlcResult<KeyringKey>
    where
        F: FnOnce(&str) -> VlcResult<KeyringKey>,
    {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("keyring mutex poisoned".to_string()))?;

        if let Some(existing) = guard.keys.get(uri).cloned() {
            Self::promote_lru(&mut guard.lru, uri);
            return Ok(existing);
        }

        let fetched = fetch(uri)?;
        if fetched.len() != Self::AES_KEY_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "expected {}-byte AES key, got {} bytes",
                Self::AES_KEY_SIZE,
                fetched.len()
            )));
        }

        Self::insert_locked(&mut guard, self.max_keys, uri.to_string(), fetched.clone());
        Ok(fetched)
    }

    /// Inserts or updates a key directly in the cache, updating LRU order and evicting if full.
    pub fn insert_key(&self, uri: impl Into<String>, key: KeyringKey) -> VlcResult<()> {
        if key.len() != Self::AES_KEY_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "expected {}-byte AES key, got {} bytes",
                Self::AES_KEY_SIZE,
                key.len()
            )));
        }
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("keyring mutex poisoned".to_string()))?;
        Self::insert_locked(&mut guard, self.max_keys, uri.into(), key);
        Ok(())
    }

    /// Returns `true` if `uri` is currently cached.
    pub fn contains(&self, uri: &str) -> bool {
        self.state
            .lock()
            .map(|guard| guard.keys.contains_key(uri))
            .unwrap_or(false)
    }

    /// Returns the number of cached keys.
    pub fn len(&self) -> usize {
        self.state
            .lock()
            .map(|guard| guard.keys.len())
            .unwrap_or(0)
    }

    /// Returns `true` when the keyring contains no cached keys.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Removes all cached keys and clears the LRU list.
    pub fn clear(&self) {
        if let Ok(mut guard) = self.state.lock() {
            guard.keys.clear();
            guard.lru.clear();
        }
    }

    /// Returns the cached URIs ordered from most recently used to least recently used.
    pub fn lru_order(&self) -> Vec<String> {
        self.state
            .lock()
            .map(|guard| guard.lru.iter().cloned().collect())
            .unwrap_or_default()
    }

    fn promote_lru(lru: &mut VecDeque<String>, uri: &str) {
        if lru.front().map(String::as_str) == Some(uri) {
            return;
        }
        if let Some(pos) = lru.iter().position(|entry| entry == uri) {
            if let Some(item) = lru.remove(pos) {
                lru.push_front(item);
            }
        }
    }

    fn insert_locked(state: &mut KeyringState, max_keys: usize, uri: String, key: KeyringKey) {
        if state.keys.contains_key(&uri) {
            state.keys.insert(uri.clone(), key);
            Self::promote_lru(&mut state.lru, &uri);
            return;
        }

        state.keys.insert(uri.clone(), key);
        state.lru.push_front(uri);
        while state.lru.len() > max_keys {
            if let Some(evicted) = state.lru.pop_back() {
                state.keys.remove(&evicted);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct CountingResources {
        inner: MemoryKeyResources,
        fetches: Cell<usize>,
    }

    impl CountingResources {
        fn new(inner: MemoryKeyResources) -> Self {
            Self {
                inner,
                fetches: Cell::new(0),
            }
        }
    }

    impl KeyResourceProvider for CountingResources {
        fn retrieve_key(&self, uri: &str) -> VlcResult<KeyringKey> {
            self.fetches.set(self.fetches.get() + 1);
            self.inner.retrieve_key(uri)
        }
    }

    #[test]
    fn constants_and_cache_hit_avoid_refetch() {
        assert_eq!(Keyring::MAX_KEYS, 50);
        assert_eq!(Keyring::AES_KEY_SIZE, 16);

        let key = vec![0x42u8; 16];
        let mut mem = MemoryKeyResources::new();
        mem.insert("https://example.test/key1", key.clone());
        let resources = CountingResources::new(mem);

        let ring = Keyring::new("test-ring");
        assert_eq!(ring.object_name(), "test-ring");
        assert!(ring.is_empty());

        let first = ring.get_key(&resources, "https://example.test/key1");
        let second = ring.get_key(&resources, "https://example.test/key1");
        assert_eq!(first, key);
        assert_eq!(second, key);
        assert_eq!(resources.fetches.get(), 1);
        assert_eq!(ring.len(), 1);
    }

    #[test]
    fn lru_promotion_and_eviction() {
        let mut mem = MemoryKeyResources::new();
        mem.insert("k1", vec![1u8; 16]);
        mem.insert("k2", vec![2u8; 16]);
        mem.insert("k3", vec![3u8; 16]);
        let resources = CountingResources::new(mem);

        let ring = Keyring::with_max_keys("lru-test", 2);
        assert_eq!(ring.get_key(&resources, "k1"), vec![1u8; 16]);
        assert_eq!(ring.get_key(&resources, "k2"), vec![2u8; 16]);
        assert_eq!(ring.lru_order(), vec!["k2".to_string(), "k1".to_string()]);

        // Accessing k1 promotes it to MRU so k2 becomes LRU and gets evicted on k3.
        assert_eq!(ring.get_key(&resources, "k1"), vec![1u8; 16]);
        assert_eq!(ring.lru_order(), vec!["k1".to_string(), "k2".to_string()]);

        assert_eq!(ring.get_key(&resources, "k3"), vec![3u8; 16]);
        assert_eq!(ring.len(), 2);
        assert!(ring.contains("k1"));
        assert!(!ring.contains("k2"));
        assert!(ring.contains("k3"));
    }

    #[test]
    fn rejects_invalid_key_lengths_and_missing_keys() {
        let mut mem = MemoryKeyResources::new();
        mem.insert("short", vec![0xAA; 8]);
        let resources = CountingResources::new(mem);

        let ring = Keyring::default();
        assert!(ring.get_key(&resources, "short").is_empty());
        assert!(ring.get_key(&resources, "missing").is_empty());
        assert!(ring.is_empty());

        let err = ring
            .try_get_key(&resources, "short")
            .expect_err("short key must return error");
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
