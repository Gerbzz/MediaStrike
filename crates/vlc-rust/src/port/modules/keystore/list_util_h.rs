//! Pure-Rust port of `videolan/vlc` `modules/keystore/list_util.h`.
//!
//! Upstream provenance:
//! - Source: `modules/keystore/list_util.h` (and companion `modules/keystore/list_util.c` / `include/vlc_keystore.h` contracts)
//! - Copyright © 2015-2016 VLC authors, VideoLAN and VideoLabs
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later

#![allow(dead_code)]

use crate::prelude::*;

/// Maximum number of keystore metadata key slots (`KEY_MAX` in `vlc_keystore.h`).
pub const KEY_MAX: usize = 8;

/// Key index constants mirroring `enum vlc_keystore_key`.
pub const KEY_PROTOCOL: usize = 0;
pub const KEY_USER: usize = 1;
pub const KEY_SERVER: usize = 2;
pub const KEY_PATH: usize = 3;
pub const KEY_PORT: usize = 4;
pub const KEY_REALM: usize = 5;
pub const KEY_AUTHTYPE: usize = 6;
pub const KEY_SCOPE: usize = 7;

/// Allocation growth increment used by `ks_list_new_entry` in upstream `list_util.c`.
pub const KS_LIST_GROW_STEP: usize = 10;

/// Typed key slot identifier mirroring `enum vlc_keystore_key`.
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcKeystoreKey {
    Protocol = KEY_PROTOCOL,
    User = KEY_USER,
    Server = KEY_SERVER,
    Path = KEY_PATH,
    Port = KEY_PORT,
    Realm = KEY_REALM,
    Authtype = KEY_AUTHTYPE,
    Scope = KEY_SCOPE,
}

impl VlcKeystoreKey {
    /// All valid keystore key slots in canonical order.
    pub const ALL: [Self; KEY_MAX] = [
        Self::Protocol,
        Self::User,
        Self::Server,
        Self::Path,
        Self::Port,
        Self::Realm,
        Self::Authtype,
        Self::Scope,
    ];

    /// Returns the zero-based slot index into a [`KeystoreValues`] array.
    pub const fn as_index(self) -> usize {
        self as usize
    }
}

/// Fixed-size array of optional keystore key values (`ppsz_values[KEY_MAX]`).
pub type KeystoreValues = [Option<String>; KEY_MAX];

/// Creates an empty [`KeystoreValues`] array initialized to `None` (`VLC_KEYSTORE_VALUES_INIT`).
pub fn keystore_values_init() -> KeystoreValues {
    std::array::from_fn(|_| None)
}

/// Keystore entry mirroring `struct vlc_keystore_entry`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcKeystoreEntry {
    /// Set of key/values; any slot may be `None`.
    pub values: KeystoreValues,
    /// Secret password or token bytes; `None` indicates an unpopulated or released entry.
    pub secret: Option<Vec<u8>>,
}

impl Default for VlcKeystoreEntry {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcKeystoreEntry {
    /// Creates an empty entry with all key values unset and no secret.
    pub fn new() -> Self {
        Self {
            values: keystore_values_init(),
            secret: None,
        }
    }

    /// Stores a copy of `secret` in this entry, mirroring `vlc_keystore_entry_set_secret`.
    pub fn set_secret(&mut self, secret: &[u8]) -> VlcResult<()> {
        let mut buf = Vec::new();
        buf.try_reserve_exact(secret.len())
            .map_err(|_| VlcError::NoMem)?;
        buf.extend_from_slice(secret);
        self.secret = Some(buf);
        Ok(())
    }

    /// Returns the length of the stored secret in bytes (`0` if unset).
    pub fn secret_len(&self) -> usize {
        self.secret.as_ref().map_or(0, Vec::len)
    }

    /// Releases all key values and the secret buffer, mirroring `vlc_keystore_release_entry`.
    pub fn release(&mut self) {
        for slot in &mut self.values {
            *slot = None;
        }
        self.secret = None;
    }
}

/// List helper used by memory and file_crypt keystores (`struct ks_list`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct KsList {
    pub entries: Vec<VlcKeystoreEntry>,
}

impl KsList {
    /// Creates an empty `KsList`.
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Returns the number of entries currently stored (`i_count`).
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the list contains no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns the currently allocated entry capacity (`i_max`).
    pub fn capacity(&self) -> usize {
        self.entries.capacity()
    }

    /// Allocates and appends a new [`VlcKeystoreEntry`], returning a mutable reference to it.
    pub fn new_entry(&mut self) -> &mut VlcKeystoreEntry {
        ks_list_new_entry(self)
    }

    /// Frees all entries stored in the list and resets capacity.
    pub fn free(&mut self) {
        ks_list_free(self);
    }

    /// Finds the next entry matching `values`, advancing `start_index` when found.
    pub fn find_entry<S: AsRef<str>>(
        &mut self,
        values: &[Option<S>; KEY_MAX],
        start_index: Option<&mut usize>,
    ) -> Option<&mut VlcKeystoreEntry> {
        ks_list_find_entry(self, values, start_index)
    }

    /// Immutable variant of [`KsList::find_entry`].
    pub fn find_entry_ref<S: AsRef<str>>(
        &self,
        values: &[Option<S>; KEY_MAX],
        start_index: Option<&mut usize>,
    ) -> Option<&VlcKeystoreEntry> {
        ks_list_find_entry_ref(self, values, start_index)
    }
}

/// Copies non-`None` values from `src` into `dst` (`ks_values_copy`).
///
/// Existing slots in `dst` where `src[i]` is `None` are left unchanged, matching
/// the upstream `modules/keystore/list_util.c` implementation.
pub fn ks_values_copy<S: AsRef<str>>(
    dst: &mut KeystoreValues,
    src: &[Option<S>; KEY_MAX],
) -> VlcResult<()> {
    for i in 0..KEY_MAX {
        if let Some(val) = &src[i] {
            let s = val.as_ref();
            let mut copy = String::new();
            copy.try_reserve_exact(s.len())
                .map_err(|_| VlcError::NoMem)?;
            copy.push_str(s);
            dst[i] = Some(copy);
        }
    }
    Ok(())
}

/// Allocates and returns a new [`VlcKeystoreEntry`] stored in `list` (`ks_list_new_entry`).
///
/// Grows backing capacity in increments of [`KS_LIST_GROW_STEP`] (10) when full.
pub fn ks_list_new_entry(list: &mut KsList) -> &mut VlcKeystoreEntry {
    if list.entries.len() == list.entries.capacity() {
        list.entries.reserve_exact(KS_LIST_GROW_STEP);
    }
    list.entries.push(VlcKeystoreEntry::new());
    let last_idx = list.entries.len() - 1;
    &mut list.entries[last_idx]
}

/// Frees all entries stored in `list` (`ks_list_free`).
pub fn ks_list_free(list: &mut KsList) {
    for entry in &mut list.entries {
        entry.release();
    }
    list.entries.clear();
    list.entries.shrink_to_fit();
}

/// Returns `true` if `entry` has a secret and matches all non-`None` criteria in `values`.
fn entry_matches<S: AsRef<str>>(entry: &VlcKeystoreEntry, values: &[Option<S>; KEY_MAX]) -> bool {
    if entry.secret.is_none() {
        return false;
    }

    let mut matched = true;
    for j in 0..KEY_MAX {
        let Some(expected) = &values[j] else {
            continue;
        };
        match &entry.values[j] {
            Some(actual) if actual == expected.as_ref() => {}
            _ => matched = false,
        }
    }
    matched
}

/// Finds an entry in `list` that matches `values` (`ks_list_find_entry`).
///
/// Entries without a secret (`secret.is_none()`) are skipped. Any `None` slot
/// in `values` acts as a wildcard. When `start_index` is `Some`, searching begins
/// at `*start_index` and, upon finding a match at index `i`, updates
/// `*start_index = i + 1` so repeated calls iterate through all matches.
pub fn ks_list_find_entry<'a, S: AsRef<str>>(
    list: &'a mut KsList,
    values: &[Option<S>; KEY_MAX],
    start_index: Option<&mut usize>,
) -> Option<&'a mut VlcKeystoreEntry> {
    let start = start_index.as_deref().copied().unwrap_or(0);
    let found_idx = (start..list.entries.len()).find(|&i| entry_matches(&list.entries[i], values));

    if let Some(i) = found_idx {
        if let Some(idx_out) = start_index {
            *idx_out = i + 1;
        }
        Some(&mut list.entries[i])
    } else {
        None
    }
}

/// Immutable counterpart to [`ks_list_find_entry`].
pub fn ks_list_find_entry_ref<'a, S: AsRef<str>>(
    list: &'a KsList,
    values: &[Option<S>; KEY_MAX],
    start_index: Option<&mut usize>,
) -> Option<&'a VlcKeystoreEntry> {
    let start = start_index.as_deref().copied().unwrap_or(0);
    let found_idx = (start..list.entries.len()).find(|&i| entry_matches(&list.entries[i], values));

    if let Some(i) = found_idx {
        if let Some(idx_out) = start_index {
            *idx_out = i + 1;
        }
        Some(&list.entries[i])
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ks_values_copy_preserves_existing_on_none() {
        let mut dst = keystore_values_init();
        dst[KEY_REALM] = Some("existing-realm".to_string());

        let mut src: [Option<&str>; KEY_MAX] = [None; KEY_MAX];
        src[KEY_PROTOCOL] = Some("https");
        src[KEY_SERVER] = Some("example.org");

        ks_values_copy(&mut dst, &src).expect("copy should succeed");
        assert_eq!(dst[KEY_PROTOCOL].as_deref(), Some("https"));
        assert_eq!(dst[KEY_SERVER].as_deref(), Some("example.org"));
        assert_eq!(dst[KEY_REALM].as_deref(), Some("existing-realm"));
        assert_eq!(dst[KEY_USER], None);
    }

    #[test]
    fn test_ks_list_new_entry_and_free() {
        let mut list = KsList::new();
        assert_eq!(list.len(), 0);

        for i in 0..11 {
            let entry = ks_list_new_entry(&mut list);
            assert_eq!(entry.secret, None);
            entry.values[KEY_USER] = Some(format!("user{i}"));
            entry.set_secret(b"secret").expect("set_secret");
        }

        assert_eq!(list.len(), 11);
        assert!(list.capacity() >= 11);

        ks_list_free(&mut list);
        assert_eq!(list.len(), 0);
        assert_eq!(list.capacity(), 0);
    }

    #[test]
    fn test_ks_list_find_entry_pagination_and_wildcards() {
        let mut list = KsList::new();

        // Entry 0: matches protocol=http, server=host1
        {
            let e = ks_list_new_entry(&mut list);
            e.values[KEY_PROTOCOL] = Some("http".to_string());
            e.values[KEY_SERVER] = Some("host1".to_string());
            e.values[KEY_USER] = Some("alice".to_string());
            e.set_secret(b"pw1").expect("set_secret");
        }

        // Entry 1: matches protocol=http, server=host1, but has no secret -> skipped
        {
            let e = ks_list_new_entry(&mut list);
            e.values[KEY_PROTOCOL] = Some("http".to_string());
            e.values[KEY_SERVER] = Some("host1".to_string());
            e.values[KEY_USER] = Some("deleted".to_string());
        }

        // Entry 2: matches protocol=http, server=host1
        {
            let e = ks_list_new_entry(&mut list);
            e.values[KEY_PROTOCOL] = Some("http".to_string());
            e.values[KEY_SERVER] = Some("host1".to_string());
            e.values[KEY_USER] = Some("bob".to_string());
            e.set_secret(b"pw2").expect("set_secret");
        }

        let mut query: [Option<&str>; KEY_MAX] = [None; KEY_MAX];
        query[KEY_PROTOCOL] = Some("http");
        query[KEY_SERVER] = Some("host1");

        let mut idx = 0usize;
        let first = ks_list_find_entry(&mut list, &query, Some(&mut idx))
            .expect("first match");
        assert_eq!(first.values[KEY_USER].as_deref(), Some("alice"));
        assert_eq!(idx, 1);

        let second = ks_list_find_entry(&mut list, &query, Some(&mut idx))
            .expect("second match skips entry without secret");
        assert_eq!(second.values[KEY_USER].as_deref(), Some("bob"));
        assert_eq!(idx, 3);

        assert!(ks_list_find_entry(&mut list, &query, Some(&mut idx)).is_none());
        assert_eq!(idx, 3);
    }

    #[test]
    fn test_entry_release_and_key_enum() {
        assert_eq!(VlcKeystoreKey::ALL.len(), KEY_MAX);
        assert_eq!(VlcKeystoreKey::Scope.as_index(), KEY_SCOPE);

        let mut entry = VlcKeystoreEntry::new();
        entry.values[KEY_PORT] = Some("443".to_string());
        entry.set_secret(b"topsecret").expect("set_secret");
        assert_eq!(entry.secret_len(), 9);

        entry.release();
        assert_eq!(entry.secret, None);
        assert_eq!(entry.secret_len(), 0);
        assert_eq!(entry.values[KEY_PORT], None);
    }
}
