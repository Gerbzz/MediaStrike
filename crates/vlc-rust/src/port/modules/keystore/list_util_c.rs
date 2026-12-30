//! Pure-Rust port of `videolan/vlc` `modules/keystore/list_util.c`
//! (and matching header contract in `modules/keystore/list_util.h`).
//!
//! Copyright © 2015-2016 VLC authors, VideoLAN and VideoLabs.
//! Upstream license: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).
//!
//! List helper used by memory and `file_crypt` keystores.

use std::array;

use crate::prelude::*;

/// Number of key slots in a VLC keystore entry (`KEY_MAX` in `include/vlc_keystore.h`).
pub const KEY_MAX: usize = 8;

/// Incremental allocation step used by `ks_list_new_entry` (`i_max += 10`).
pub const KS_LIST_GROW_STEP: usize = 10;

/// Keys that can be stored via the VLC keystore API (`enum vlc_keystore_key`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(usize)]
pub enum VlcKeystoreKey {
    Protocol = 0,
    User = 1,
    Server = 2,
    Path = 3,
    Port = 4,
    Realm = 5,
    Authtype = 6,
    Scope = 7,
}

impl VlcKeystoreKey {
    /// Returns the array index corresponding to this key.
    pub const fn as_index(self) -> usize {
        self as usize
    }
}

/// Keystore entry (`struct vlc_keystore_entry` in `include/vlc_keystore.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcKeystoreEntry {
    /// Set of key/values (`ppsz_values[KEY_MAX]`). Unset slots are `None`.
    pub values: [Option<String>; KEY_MAX],
    /// Secret password bytes (`p_secret` / `i_secret_len`). `None` indicates no secret.
    pub secret: Option<Vec<u8>>,
}

impl Default for VlcKeystoreEntry {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcKeystoreEntry {
    /// Creates an empty keystore entry with no secret and all key slots unset.
    pub fn new() -> Self {
        Self {
            values: array::from_fn(|_| None),
            secret: None,
        }
    }

    /// Creates a keystore entry populated with `values` and `secret`.
    pub fn with_secret(values: [Option<String>; KEY_MAX], secret: Vec<u8>) -> Self {
        Self {
            values,
            secret: Some(secret),
        }
    }

    /// Clears all key values and releases the secret buffer.
    pub fn release(&mut self) {
        vlc_keystore_values_init(&mut self.values);
        self.secret = None;
    }
}

/// Dynamic list of keystore entries (`struct ks_list` in `modules/keystore/list_util.h`).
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

    /// Returns the number of entries (`i_count`).
    pub fn count(&self) -> usize {
        self.entries.len()
    }

    /// Returns the currently allocated entry capacity (`i_max`).
    pub fn capacity(&self) -> usize {
        self.entries.capacity()
    }

    /// Returns `true` if the list contains no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Frees all entries stored in the list (`ks_list_free`).
    pub fn free(&mut self) {
        ks_list_free(self);
    }

    /// Allocates and appends a new `VlcKeystoreEntry` (`ks_list_new_entry`).
    pub fn new_entry(&mut self) -> VlcResult<&mut VlcKeystoreEntry> {
        ks_list_new_entry(self)
    }

    /// Finds an entry matching `values` (`ks_list_find_entry`).
    pub fn find_entry(
        &mut self,
        values: &[Option<&str>; KEY_MAX],
        start_index: Option<&mut usize>,
    ) -> Option<&mut VlcKeystoreEntry> {
        ks_list_find_entry(self, values, start_index)
    }
}

/// Resets all key slots to `None` (`VLC_KEYSTORE_VALUES_INIT`).
pub fn vlc_keystore_values_init(values: &mut [Option<String>; KEY_MAX]) {
    for slot in values.iter_mut() {
        *slot = None;
    }
}

/// Releases all entries in a list (`vlc_keystore_release_entries`).
pub fn vlc_keystore_release_entries(entries: &mut Vec<VlcKeystoreEntry>) {
    for entry in entries.iter_mut() {
        entry.release();
    }
    entries.clear();
    entries.shrink_to_fit();
}

/// Releases all entries stored in `list` and resets count and capacity to zero.
pub fn ks_list_free(list: &mut KsList) {
    vlc_keystore_release_entries(&mut list.entries);
}

/// Copies non-`None` key values from `src` into `dst`.
///
/// Mirrors upstream `ks_values_copy`: slots where `src[i]` is `None` leave `dst[i]` unchanged.
pub fn ks_values_copy(
    dst: &mut [Option<String>; KEY_MAX],
    src: &[Option<&str>; KEY_MAX],
) -> VlcResult<()> {
    for i in 0..KEY_MAX {
        if let Some(val) = src[i] {
            dst[i] = Some(val.to_owned());
        }
    }
    Ok(())
}

/// Copies non-`None` owned key values from `src` into `dst`.
///
/// Mirrors upstream `ks_values_copy`: slots where `src[i]` is `None` leave `dst[i]` unchanged.
pub fn ks_values_copy_owned(
    dst: &mut [Option<String>; KEY_MAX],
    src: &[Option<String>; KEY_MAX],
) -> VlcResult<()> {
    for i in 0..KEY_MAX {
        if let Some(val) = src[i].as_deref() {
            dst[i] = Some(val.to_owned());
        }
    }
    Ok(())
}

/// Allocates and returns a mutable reference to a new entry stored in `list`.
///
/// Grows capacity in steps of `KS_LIST_GROW_STEP` (10). If reservation fails, frees `list`
/// and returns `Err(VlcError::NoMem)`.
pub fn ks_list_new_entry(list: &mut KsList) -> VlcResult<&mut VlcKeystoreEntry> {
    if list.entries.len().saturating_add(1) > list.entries.capacity()
        && list.entries.try_reserve(KS_LIST_GROW_STEP).is_err()
    {
        ks_list_free(list);
        return Err(VlcError::NoMem);
    }

    list.entries.push(VlcKeystoreEntry::new());
    Ok(list
        .entries
        .last_mut()
        .expect("newly pushed keystore entry must exist"))
}

/// Finds the first entry in `list` starting from `start_index` (or `0` when `None`) that has
/// a secret and matches every non-`None` slot in `values`.
///
/// When a match is found at index `i` and `start_index` is `Some(idx)`, `*idx` is updated to
/// `i + 1` so repeated calls iterate through all matching entries.
pub fn ks_list_find_entry<'a>(
    list: &'a mut KsList,
    values: &[Option<&str>; KEY_MAX],
    start_index: Option<&mut usize>,
) -> Option<&'a mut VlcKeystoreEntry> {
    let start = start_index.as_deref().copied().unwrap_or(0);

    for (i, entry) in list.entries.iter_mut().enumerate().skip(start) {
        if entry.secret.is_none() {
            continue;
        }

        let is_match = values.iter().enumerate().all(|(j, expected)| match expected {
            None => true,
            Some(val1) => entry.values[j].as_deref() == Some(*val1),
        });

        if is_match {
            if let Some(idx) = start_index {
                *idx = i + 1;
            }
            return Some(entry);
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_entry_grows_and_free_resets() {
        let mut list = KsList::new();
        assert_eq!(list.count(), 0);
        assert_eq!(list.capacity(), 0);

        for idx in 0..12 {
            let entry = ks_list_new_entry(&mut list).expect("entry allocation should succeed");
            assert!(entry.secret.is_none());
            assert!(entry.values.iter().all(Option::is_none));
            entry.values[VlcKeystoreKey::User.as_index()] = Some(format!("user{idx}"));
            entry.secret = Some(vec![idx as u8]);
        }

        assert_eq!(list.count(), 12);
        assert!(list.capacity() >= 12);

        ks_list_free(&mut list);
        assert_eq!(list.count(), 0);
        assert_eq!(list.capacity(), 0);
        assert!(list.is_empty());
    }

    #[test]
    fn values_copy_preserves_unset_slots() {
        let mut dst: [Option<String>; KEY_MAX] = array::from_fn(|_| None);
        dst[VlcKeystoreKey::Realm.as_index()] = Some("existing-realm".to_string());

        let mut src: [Option<&str>; KEY_MAX] = [None; KEY_MAX];
        src[VlcKeystoreKey::Protocol.as_index()] = Some("https");
        src[VlcKeystoreKey::Server.as_index()] = Some("example.org");
        src[VlcKeystoreKey::Port.as_index()] = Some("443");

        ks_values_copy(&mut dst, &src).expect("copy should succeed");

        assert_eq!(dst[VlcKeystoreKey::Protocol.as_index()].as_deref(), Some("https"));
        assert_eq!(dst[VlcKeystoreKey::Server.as_index()].as_deref(), Some("example.org"));
        assert_eq!(dst[VlcKeystoreKey::Port.as_index()].as_deref(), Some("443"));
        assert_eq!(
            dst[VlcKeystoreKey::Realm.as_index()].as_deref(),
            Some("existing-realm")
        );
        assert!(dst[VlcKeystoreKey::User.as_index()].is_none());
    }

    #[test]
    fn find_entry_skips_missing_secret_and_iterates_with_start_index() {
        let mut list = KsList::new();

        // Entry 0: matches keys but has no secret -> must be skipped.
        {
            let e0 = ks_list_new_entry(&mut list).unwrap();
            let mut vals = [None; KEY_MAX];
            vals[VlcKeystoreKey::Protocol.as_index()] = Some("smb");
            vals[VlcKeystoreKey::Server.as_index()] = Some("nas.local");
            ks_values_copy(&mut e0.values, &vals).unwrap();
        }

        // Entry 1: matches with user "alice".
        {
            let e1 = ks_list_new_entry(&mut list).unwrap();
            let mut vals = [None; KEY_MAX];
            vals[VlcKeystoreKey::Protocol.as_index()] = Some("smb");
            vals[VlcKeystoreKey::Server.as_index()] = Some("nas.local");
            vals[VlcKeystoreKey::User.as_index()] = Some("alice");
            ks_values_copy(&mut e1.values, &vals).unwrap();
            e1.secret = Some(b"secret1".to_vec());
        }

        // Entry 2: different server -> must not match.
        {
            let e2 = ks_list_new_entry(&mut list).unwrap();
            let mut vals = [None; KEY_MAX];
            vals[VlcKeystoreKey::Protocol.as_index()] = Some("smb");
            vals[VlcKeystoreKey::Server.as_index()] = Some("other.local");
            ks_values_copy(&mut e2.values, &vals).unwrap();
            e2.secret = Some(b"secret2".to_vec());
        }

        // Entry 3: matches with user "bob".
        {
            let e3 = ks_list_new_entry(&mut list).unwrap();
            let mut vals = [None; KEY_MAX];
            vals[VlcKeystoreKey::Protocol.as_index()] = Some("smb");
            vals[VlcKeystoreKey::Server.as_index()] = Some("nas.local");
            vals[VlcKeystoreKey::User.as_index()] = Some("bob");
            ks_values_copy(&mut e3.values, &vals).unwrap();
            e3.secret = Some(b"secret3".to_vec());
        }

        let mut query = [None; KEY_MAX];
        query[VlcKeystoreKey::Protocol.as_index()] = Some("smb");
        query[VlcKeystoreKey::Server.as_index()] = Some("nas.local");

        let mut start = 0usize;
        let first = ks_list_find_entry(&mut list, &query, Some(&mut start))
            .expect("first matching entry should be found");
        assert_eq!(first.values[VlcKeystoreKey::User.as_index()].as_deref(), Some("alice"));
        assert_eq!(start, 2);

        let second = ks_list_find_entry(&mut list, &query, Some(&mut start))
            .expect("second matching entry should be found");
        assert_eq!(
            second.values[VlcKeystoreKey::User.as_index()].as_deref(),
            Some("bob")
        );
        assert_eq!(start, 4);

        assert!(ks_list_find_entry(&mut list, &query, Some(&mut start)).is_none());
        assert_eq!(start, 4);

        let without_cursor = ks_list_find_entry(&mut list, &query, None)
            .expect("search without start_index should return first match");
        assert_eq!(
            without_cursor.values[VlcKeystoreKey::User.as_index()].as_deref(),
            Some("alice")
        );
    }

    #[test]
    fn find_entry_empty_and_out_of_bounds_start() {
        let mut empty = KsList::new();
        let query = [None; KEY_MAX];
        let mut start = 0usize;
        assert!(empty.find_entry(&query, Some(&mut start)).is_none());
        assert_eq!(start, 0);

        let entry = empty.new_entry().unwrap();
        entry.secret = Some(b"pw".to_vec());

        let mut past_end = 5usize;
        assert!(empty.find_entry(&query, Some(&mut past_end)).is_none());
        assert_eq!(past_end, 5);

        let mut from_zero = 0usize;
        let found = empty
            .find_entry(&query, Some(&mut from_zero))
            .expect("wildcard query should match entry with secret");
        assert_eq!(found.secret.as_deref(), Some(b"pw".as_slice()));
        assert_eq!(from_zero, 1);
    }
}
