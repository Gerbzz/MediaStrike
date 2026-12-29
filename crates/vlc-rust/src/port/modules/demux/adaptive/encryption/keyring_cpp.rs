//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/encryption/Keyring.cpp`
//! (and its companion header `modules/demux/adaptive/encryption/Keyring.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2019 VideoLabs, VLC authors and VideoLAN
//! - Licensed under GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides a thread-safe LRU-bounded cache (`MAX_KEYS = 50`) for 128-bit (16-byte)
//! AES-128 segment decryption keys retrieved over HTTP for adaptive streaming.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;

use crate::prelude::*;

/// Expected byte length of an AES-128 decryption key (`p_block->i_buffer == 16`).
pub const AES_KEY_SIZE: usize = 16;

/// Maximum number of cached keys retained by [`Keyring`] (`Keyring::MAX_KEYS`).
pub const MAX_KEYS: usize = 50;

/// Raw AES key bytes (`adaptive::encryption::KeyringKey`).
pub type KeyringKey = Vec<u8>;

/// Chunk category passed to HTTP retrieval (`adaptive::http::ChunkType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ChunkType {
    /// Encryption key payload (`http::ChunkType::Key`).
    Key,
}

/// Abstract key-fetching backend corresponding to `adaptive::SharedResources`
/// combined with `adaptive::Retrieve::HTTP`.
pub trait KeyRetriever {
    /// Retrieves a key payload block (`VlcFrame` / `block_t`) for `uri`.
    fn retrieve_http(&mut self, chunk_type: ChunkType, uri: &str) -> VlcResult<Option<VlcFrame>>;
}

impl<F> KeyRetriever for F
where
    F: FnMut(ChunkType, &str) -> VlcResult<Option<VlcFrame>>,
{
    fn retrieve_http(&mut self, chunk_type: ChunkType, uri: &str) -> VlcResult<Option<VlcFrame>> {
        self(chunk_type, uri)
    }
}

#[derive(Debug, Default)]
struct KeyringInner {
    keys: BTreeMap<String, KeyringKey>,
    lru: VecDeque<String>,
}

/// Thread-safe LRU cache of 16-byte AES keys keyed by URI
/// (`adaptive::encryption::Keyring`).
#[derive(Debug)]
pub struct Keyring {
    obj_name: String,
    inner: Mutex<KeyringInner>,
}

impl Default for Keyring {
    fn default() -> Self {
        Self::new("adaptive-keyring")
    }
}

impl Keyring {
    /// Maximum number of cached keys before oldest-used eviction triggers.
    pub const MAX_KEYS: usize = MAX_KEYS;

    /// Creates an empty keyring associated with `obj_name` (mirrors `Keyring::Keyring`).
    pub fn new(obj_name: impl Into<String>) -> Self {
        Self {
            obj_name: obj_name.into(),
            inner: Mutex::new(KeyringInner::default()),
        }
    }

    /// Returns the diagnostic object label supplied at construction.
    pub fn obj_name(&self) -> &str {
        &self.obj_name
    }

    /// Looks up the 16-byte AES key for `uri`, retrieving and caching it via
    /// `resources` on cache miss (`Keyring::getKey`).
    ///
    /// Returns an empty `KeyringKey` if retrieval fails or the payload length
    /// is not exactly [`AES_KEY_SIZE`] (16 bytes).
    pub fn get_key(&self, resources: &mut dyn KeyRetriever, uri: &str) -> KeyringKey {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());

        if let Some(existing) = guard.keys.get(uri).cloned() {
            if let Some(pos) = guard.lru.iter().position(|entry| entry == uri) {
                if pos != 0 {
                    if let Some(moved) = guard.lru.remove(pos) {
                        guard.lru.push_front(moved);
                    }
                }
            }
            return existing;
        }

        if let Ok(Some(frame)) = resources.retrieve_http(ChunkType::Key, uri) {
            if frame.data.len() == AES_KEY_SIZE {
                let key = frame.data;
                guard.keys.insert(uri.to_owned(), key.clone());
                guard.lru.push_front(uri.to_owned());
                if guard.lru.len() > Self::MAX_KEYS {
                    if let Some(evicted) = guard.lru.pop_back() {
                        guard.keys.remove(&evicted);
                    }
                }
                return key;
            }
        }

        Vec::new()
    }

    /// Returns the number of currently cached keys.
    pub fn len(&self) -> usize {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .keys
            .len()
    }

    /// Returns `true` if no keys are currently cached.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns `true` if `uri` is currently cached.
    pub fn contains_uri(&self, uri: &str) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .keys
            .contains_key(uri)
    }

    /// Returns cached URIs ordered from most-recently-used to least-recently-used.
    pub fn lru_order(&self) -> Vec<String> {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .lru
            .iter()
            .cloned()
            .collect()
    }

    /// Removes all cached keys and LRU tracking entries.
    pub fn clear(&self) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.keys.clear();
        guard.lru.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_key_bytes(seed: u8) -> Vec<u8> {
        (0..AES_KEY_SIZE as u8)
            .map(|i| seed.wrapping_add(i))
            .collect()
    }

    #[test]
    fn caches_valid_16_byte_key_and_hits_cache_on_repeat() {
        let keyring = Keyring::new("test-keyring");
        let expected = make_key_bytes(0x10);
        let mut calls = 0usize;

        let mut fetcher = |chunk_type: ChunkType, uri: &str| -> VlcResult<Option<VlcFrame>> {
            calls += 1;
            assert_eq!(chunk_type, ChunkType::Key);
            assert_eq!(uri, "https://example.invalid/key0.bin");
            Ok(Some(VlcFrame::new(expected.clone())))
        };

        let first = keyring.get_key(&mut fetcher, "https://example.invalid/key0.bin");
        let second = keyring.get_key(&mut fetcher, "https://example.invalid/key0.bin");

        assert_eq!(first, expected);
        assert_eq!(second, expected);
        assert_eq!(calls, 1);
        assert_eq!(keyring.len(), 1);
    }

    #[test]
    fn rejects_wrong_size_missing_and_error_responses() {
        let keyring = Keyring::default();

        let mut fetcher = |_chunk_type: ChunkType, uri: &str| -> VlcResult<Option<VlcFrame>> {
            match uri {
                "short" => Ok(Some(VlcFrame::new(vec![1u8; 15]))),
                "long" => Ok(Some(VlcFrame::new(vec![2u8; 17]))),
                "empty" => Ok(Some(VlcFrame::new(Vec::new()))),
                "none" => Ok(None),
                _ => Err(VlcError::Io("network failure".to_owned())),
            }
        };

        for uri in ["short", "long", "empty", "none", "err"] {
            assert!(keyring.get_key(&mut fetcher, uri).is_empty());
        }
        assert!(keyring.is_empty());
    }

    #[test]
    fn promotes_accessed_entry_to_front_of_lru() {
        let keyring = Keyring::new("lru-order");
        let mut fetcher = |_chunk_type: ChunkType, uri: &str| -> VlcResult<Option<VlcFrame>> {
            let seed = uri.bytes().next().unwrap_or(0);
            Ok(Some(VlcFrame::new(make_key_bytes(seed))))
        };

        assert_eq!(keyring.get_key(&mut fetcher, "a").len(), AES_KEY_SIZE);
        assert_eq!(keyring.get_key(&mut fetcher, "b").len(), AES_KEY_SIZE);
        assert_eq!(keyring.get_key(&mut fetcher, "c").len(), AES_KEY_SIZE);
        assert_eq!(keyring.lru_order(), vec!["c", "b", "a"]);

        // Accessing "a" moves it to the front.
        assert_eq!(keyring.get_key(&mut fetcher, "a"), make_key_bytes(b'a'));
        assert_eq!(keyring.lru_order(), vec!["a", "c", "b"]);

        // Accessing front entry again leaves order unchanged.
        assert_eq!(keyring.get_key(&mut fetcher, "a"), make_key_bytes(b'a'));
        assert_eq!(keyring.lru_order(), vec!["a", "c", "b"]);
    }

    #[test]
    fn evicts_least_recently_used_when_exceeding_max_keys() {
        let keyring = Keyring::new("eviction");
        let mut fetcher = |_chunk_type: ChunkType, uri: &str| -> VlcResult<Option<VlcFrame>> {
            let idx = uri
                .strip_prefix("k")
                .and_then(|s| s.parse::<u8>().ok())
                .unwrap_or(0);
            Ok(Some(VlcFrame::new(make_key_bytes(idx))))
        };

        for i in 0..Keyring::MAX_KEYS {
            let uri = format!("k{i}");
            assert_eq!(keyring.get_key(&mut fetcher, &uri).len(), AES_KEY_SIZE);
        }
        assert_eq!(keyring.len(), Keyring::MAX_KEYS);

        // Touch k0 so k1 becomes the least-recently-used entry.
        assert_eq!(keyring.get_key(&mut fetcher, "k0"), make_key_bytes(0));

        // Insert k50 -> k1 must be evicted, while k0 and k50 remain.
        let extra = format!("k{}", Keyring::MAX_KEYS);
        assert_eq!(keyring.get_key(&mut fetcher, &extra).len(), AES_KEY_SIZE);
        assert_eq!(keyring.len(), Keyring::MAX_KEYS);
        assert!(!keyring.contains_uri("k1"));
        assert!(keyring.contains_uri("k0"));
        assert!(keyring.contains_uri(&extra));
    }
}
