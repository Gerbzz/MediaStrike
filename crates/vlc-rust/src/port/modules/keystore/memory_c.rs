//! Pure-Rust port of `videolan/vlc` `modules/keystore/memory.c`.
//!
//! Memory keystore: stores and queries secrets in an in-memory, mutex-protected
//! entry list for the lifetime of the keystore instance.
//!
//! # Upstream Provenance
//! - Source file: `modules/keystore/memory.c` (with list/entry contracts from
//!   `modules/keystore/list_util.h`, `modules/keystore/list_util.c`, and
//!   `include/vlc_keystore.h`)
//! - Copyright © 2015-2016 VLC authors, VideoLAN and VideoLabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GPL-2.0-or-later

use std::sync::Mutex;

use crate::prelude::{VlcError, VlcResult};

/// Module short name from `vlc_module_begin()`.
pub const MODULE_SHORTNAME: &str = "Memory keystore";
/// Module description from `vlc_module_begin()`.
pub const MODULE_DESCRIPTION: &str = "Secrets are stored in memory";
/// Module capability name from `set_capability("keystore", 0)`.
pub const MODULE_CAPABILITY: &str = "keystore";
/// Module capability priority score from `set_capability("keystore", 0)`.
pub const MODULE_SCORE: i32 = 0;
/// Module shortcut from `add_shortcut("memory")`.
pub const MODULE_SHORTCUT: &str = "memory";

/// Total number of key slots in a keystore entry (`KEY_MAX` in `vlc_keystore.h`).
pub const KEY_MAX: usize = 8;

/// Key indices stored alongside a keystore secret (`enum vlc_keystore_key`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum KeystoreKey {
    Protocol = 0,
    User = 1,
    Server = 2,
    Path = 3,
    Port = 4,
    Realm = 5,
    Authtype = 6,
    Scope = 7,
}

impl KeystoreKey {
    /// All key variants in upstream `enum vlc_keystore_key` order.
    pub const ALL: [KeystoreKey; KEY_MAX] = [
        Self::Protocol,
        Self::User,
        Self::Server,
        Self::Path,
        Self::Port,
        Self::Realm,
        Self::Authtype,
        Self::Scope,
    ];

    /// Returns the array slot index (`0..KEY_MAX`) for this key.
    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }
}

/// Fixed-size array of optional key strings (`ppsz_values[KEY_MAX]`).
pub type KeystoreValues = [Option<String>; KEY_MAX];

/// Converts an array of optional string slices into owned [`KeystoreValues`].
pub fn keystore_values_from_refs(refs: &[Option<&str>; KEY_MAX]) -> KeystoreValues {
    std::array::from_fn(|i| refs[i].map(str::to_owned))
}

/// A single stored credential entry (`struct vlc_keystore_entry`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct KeystoreEntry {
    /// Key/value metadata slots (`ppsz_values[KEY_MAX]`).
    pub values: KeystoreValues,
    /// Secret payload (`p_secret` / `i_secret_len`). `None` indicates an
    /// uninitialized or released entry.
    pub secret: Option<Vec<u8>>,
}

impl KeystoreEntry {
    /// Creates an empty, uninitialized keystore entry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the value stored at `key`, if set.
    #[inline]
    pub fn value(&self, key: KeystoreKey) -> Option<&str> {
        self.values[key.index()].as_deref()
    }

    /// Returns the secret bytes if initialized.
    #[inline]
    pub fn secret_bytes(&self) -> Option<&[u8]> {
        self.secret.as_deref()
    }

    /// Returns the secret as UTF-8 text if initialized and valid UTF-8.
    #[inline]
    pub fn secret_str(&self) -> Option<&str> {
        self.secret.as_deref().and_then(|b| std::str::from_utf8(b).ok())
    }

    /// Releases values and secret, resetting the entry to uninitialized state
    /// (`vlc_keystore_release_entry`).
    pub fn release(&mut self) {
        for slot in &mut self.values {
            *slot = None;
        }
        self.secret = None;
    }

    /// Copies key values from `src` and sets `secret` (`ks_values_copy` +
    /// `vlc_keystore_entry_set_secret`).
    pub fn assign(&mut self, values: &[Option<&str>; KEY_MAX], secret: &[u8]) {
        self.values = keystore_values_from_refs(values);
        self.secret = Some(secret.to_vec());
    }

    /// Checks whether this entry matches a query pattern (`ks_list_find_entry`).
    ///
    /// Entries with `secret.is_none()` never match. Each `Some(v)` in `pattern`
    /// must match the corresponding entry slot; `None` acts as a wildcard.
    pub fn matches(&self, pattern: &[Option<&str>; KEY_MAX]) -> bool {
        if self.secret.is_none() {
            return false;
        }
        for (entry_val, query_val) in self.values.iter().zip(pattern.iter()) {
            let Some(expected) = query_val else {
                continue;
            };
            match entry_val.as_deref() {
                Some(actual) if actual == *expected => {}
                _ => return false,
            }
        }
        true
    }
}

/// Internal entry list (`struct ks_list`).
#[derive(Debug, Default)]
struct KsList {
    entries: Vec<KeystoreEntry>,
}

impl KsList {
    /// Finds the index of the next matching entry starting at `start_index`
    /// (`ks_list_find_entry`).
    fn find_index(&self, pattern: &[Option<&str>; KEY_MAX], start_index: usize) -> Option<usize> {
        self.entries
            .iter()
            .enumerate()
            .skip(start_index)
            .find_map(|(idx, entry)| entry.matches(pattern).then_some(idx))
    }

    /// Frees all entries stored in the list (`ks_list_free`).
    fn free(&mut self) {
        for entry in &mut self.entries {
            entry.release();
        }
        self.entries.clear();
    }
}

/// In-memory keystore (`vlc_keystore` + `vlc_keystore_sys` in `memory.c`).
#[derive(Debug, Default)]
pub struct MemoryKeystore {
    list: Mutex<KsList>,
}

impl MemoryKeystore {
    /// Opens a new empty memory keystore (`Open` in `memory.c`).
    pub fn open() -> Self {
        Self {
            list: Mutex::new(KsList::default()),
        }
    }

    /// Alias for [`MemoryKeystore::open`].
    pub fn new() -> Self {
        Self::open()
    }

    /// Stores or replaces the first matching entry in memory (`Store` in `memory.c`).
    ///
    /// `_label` is accepted for API parity with `vlc_keystore_store` and ignored,
    /// matching upstream `(void) psz_label;`.
    pub fn store(
        &self,
        values: &[Option<&str>; KEY_MAX],
        secret: &[u8],
        _label: Option<&str>,
    ) -> VlcResult<()> {
        let mut list = self
            .list
            .lock()
            .map_err(|_| VlcError::Generic("memory keystore lock poisoned".to_owned()))?;

        if let Some(idx) = list.find_index(values, 0) {
            list.entries[idx].release();
            list.entries[idx].assign(values, secret);
        } else {
            let mut entry = KeystoreEntry::new();
            entry.assign(values, secret);
            list.entries.push(entry);
        }
        Ok(())
    }

    /// Finds and clones all entries matching `values` (`Find` in `memory.c`).
    pub fn find(&self, values: &[Option<&str>; KEY_MAX]) -> VlcResult<Vec<KeystoreEntry>> {
        let list = self
            .list
            .lock()
            .map_err(|_| VlcError::Generic("memory keystore lock poisoned".to_owned()))?;

        let mut out = Vec::new();
        let mut index = 0usize;
        while let Some(matched) = list.find_index(values, index) {
            out.push(list.entries[matched].clone());
            index = matched + 1;
        }
        Ok(out)
    }

    /// Removes all entries matching `values` and returns the count removed
    /// (`Remove` in `memory.c`).
    pub fn remove(&self, values: &[Option<&str>; KEY_MAX]) -> VlcResult<usize> {
        let mut list = self
            .list
            .lock()
            .map_err(|_| VlcError::Generic("memory keystore lock poisoned".to_owned()))?;

        let mut count = 0usize;
        let mut index = 0usize;
        while let Some(matched) = list.find_index(values, index) {
            let mut removed = list.entries.remove(matched);
            removed.release();
            index = matched;
            count += 1;
        }
        Ok(count)
    }

    /// Returns the number of entries currently stored.
    pub fn len(&self) -> VlcResult<usize> {
        let list = self
            .list
            .lock()
            .map_err(|_| VlcError::Generic("memory keystore lock poisoned".to_owned()))?;
        Ok(list.entries.len())
    }

    /// Returns `true` if no entries are currently stored.
    pub fn is_empty(&self) -> VlcResult<bool> {
        Ok(self.len()? == 0)
    }

    /// Releases all entries and closes the keystore (`Close` in `memory.c`).
    pub fn close(self) {
        if let Ok(mut list) = self.list.lock() {
            list.free();
        }
    }
}

impl Drop for MemoryKeystore {
    fn drop(&mut self) {
        if let Ok(mut list) = self.list.lock() {
            list.free();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query<'a>(
        protocol: Option<&'a str>,
        user: Option<&'a str>,
        server: Option<&'a str>,
        path: Option<&'a str>,
    ) -> [Option<&'a str>; KEY_MAX] {
        let mut vals = [None; KEY_MAX];
        vals[KeystoreKey::Protocol.index()] = protocol;
        vals[KeystoreKey::User.index()] = user;
        vals[KeystoreKey::Server.index()] = server;
        vals[KeystoreKey::Path.index()] = path;
        vals
    }

    #[test]
    fn store_find_and_overwrite_matching_entry() {
        let ks = MemoryKeystore::open();
        assert!(ks.is_empty().unwrap());
        assert_eq!(MODULE_SHORTCUT, "memory");
        assert_eq!(MODULE_CAPABILITY, "keystore");
        assert_eq!(MODULE_SCORE, 0);
        assert_eq!(KeystoreKey::ALL.len(), KEY_MAX);

        let k1 = query(Some("https"), Some("alice"), Some("example.com"), None);
        ks.store(&k1, b"s3cr3t-1", Some("Example")).unwrap();
        assert_eq!(ks.len().unwrap(), 1);
        assert!(!ks.is_empty().unwrap());

        // Overwrite using same keys updates in-place instead of appending.
        ks.store(&k1, b"s3cr3t-2", None).unwrap();
        assert_eq!(ks.len().unwrap(), 1);

        let wildcard = query(Some("https"), None, Some("example.com"), None);
        let found = ks.find(&wildcard).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].value(KeystoreKey::User), Some("alice"));
        assert_eq!(found[0].secret_str(), Some("s3cr3t-2"));
    }

    #[test]
    fn find_multiple_and_remove_subset() {
        let ks = MemoryKeystore::open();
        ks.store(
            &query(Some("smb"), Some("alice"), Some("nas.local"), Some("/media")),
            b"pw-alice",
            None,
        )
        .unwrap();
        ks.store(
            &query(Some("smb"), Some("bob"), Some("nas.local"), Some("/docs")),
            b"pw-bob",
            None,
        )
        .unwrap();
        ks.store(
            &query(Some("ftp"), Some("carol"), Some("files.org"), None),
            b"pw-carol",
            None,
        )
        .unwrap();

        let all_smb = ks.find(&query(Some("smb"), None, None, None)).unwrap();
        assert_eq!(all_smb.len(), 2);

        let removed = ks
            .remove(&query(Some("smb"), None, Some("nas.local"), None))
            .unwrap();
        assert_eq!(removed, 2);
        assert_eq!(ks.len().unwrap(), 1);

        let remaining = ks.find(&[None; KEY_MAX]).unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].value(KeystoreKey::Protocol), Some("ftp"));
        assert_eq!(remaining[0].value(KeystoreKey::User), Some("carol"));
    }

    #[test]
    fn uninitialized_entry_does_not_match_and_empty_secret_works() {
        let empty_entry = KeystoreEntry::new();
        assert!(!empty_entry.matches(&[None; KEY_MAX]));

        let ks = MemoryKeystore::open();
        let k = query(Some("http"), Some("guest"), Some("localhost"), None);
        ks.store(&k, b"", None).unwrap();

        let found = ks.find(&k).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].secret_bytes(), Some(&b""[..]));

        ks.close();
    }
}
