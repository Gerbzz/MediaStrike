//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_pid_fwd.h`
//! (forward declarations for MPEG-TS PID and PID-list structures).
//!
//! Upstream provenance:
//! - File: `modules/demux/mpeg/ts_pid_fwd.h`
//! - Copyright (C) 2016 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! In C, `ts_pid_fwd.h` provides incomplete forward declarations `ts_pid_t` and
//! `ts_pid_list_t` so headers can reference PID handles without depending on the
//! full `ts_pid.h` layout. In safe pure Rust, [`TsPid`] and [`TsPidList`] model
//! those opaque forward-declared types with private internal representation.

use std::fmt;

use crate::prelude::*;

/// Maximum 13-bit MPEG-TS Packet Identifier (`0x1FFF`, null/dummy PID).
pub const TS_PID_MAX: u16 = 0x1FFF;

/// Forward-declared opaque MPEG-TS PID handle (`struct ts_pid_t`).
///
/// Internal representation is intentionally private to preserve the
/// encapsulation boundary established by `ts_pid_fwd.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct TsPid {
    pid: u16,
}

impl TsPid {
    /// Creates an opaque [`TsPid`] forward handle for a valid 13-bit MPEG-TS PID (`0..=0x1FFF`).
    pub fn new(pid: u16) -> VlcResult<Self> {
        if pid > TS_PID_MAX {
            return Err(VlcError::InvalidArg(format!(
                "TS PID 0x{pid:04x} exceeds 13-bit maximum 0x{TS_PID_MAX:04x}"
            )));
        }
        Ok(Self { pid })
    }

    /// Creates a [`TsPid`] by masking a raw 16-bit header field to 13 bits (`0x1FFF`).
    pub const fn from_raw_masked(raw: u16) -> Self {
        Self {
            pid: raw & TS_PID_MAX,
        }
    }

    /// Returns the 13-bit MPEG-TS Packet Identifier value.
    pub const fn pid(self) -> u16 {
        self.pid
    }
}

impl fmt::Display for TsPid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "0x{:04X}", self.pid)
    }
}

/// Forward-declared opaque MPEG-TS PID list (`struct ts_pid_list_t`).
///
/// Internal storage is intentionally private to preserve the forward-declaration
/// boundary of `ts_pid_fwd.h` while providing safe, non-aliasing PID tracking.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TsPidList {
    entries: Vec<TsPid>,
    last_pid: Option<TsPid>,
}

impl TsPidList {
    /// Creates an empty opaque [`TsPidList`].
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            last_pid: None,
        }
    }

    /// Returns the number of tracked PIDs in the list.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if no PIDs are currently tracked.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Inserts `pid` if not already present, updating the last-accessed PID.
    ///
    /// Returns `true` if `pid` was newly inserted, or `false` if it was already present.
    pub fn insert(&mut self, pid: TsPid) -> bool {
        self.last_pid = Some(pid);
        if self.entries.contains(&pid) {
            return false;
        }
        self.entries.push(pid);
        true
    }

    /// Looks up a [`TsPid`] by its numeric 13-bit identifier.
    pub fn get(&self, pid: u16) -> Option<TsPid> {
        if let Some(last) = self
            .last_pid
            .filter(|last| last.pid == pid && self.entries.contains(last))
        {
            return Some(last);
        }
        self.entries.iter().copied().find(|entry| entry.pid == pid)
    }

    /// Returns `true` if `pid` is tracked in this list.
    pub fn contains(&self, pid: u16) -> bool {
        self.get(pid).is_some()
    }

    /// Removes and returns the [`TsPid`] matching `pid`, if present.
    pub fn remove(&mut self, pid: u16) -> Option<TsPid> {
        let idx = self.entries.iter().position(|entry| entry.pid == pid)?;
        let removed = self.entries.swap_remove(idx);
        if self.last_pid == Some(removed) {
            self.last_pid = None;
        }
        Some(removed)
    }

    /// Returns the most recently inserted PID if still present in the list.
    pub fn last_pid(&self) -> Option<TsPid> {
        self.last_pid
            .filter(|last| self.entries.contains(last))
    }

    /// Iterates over all tracked [`TsPid`] entries in the list.
    pub fn iter(&self) -> impl Iterator<Item = TsPid> + '_ {
        self.entries.iter().copied()
    }

    /// Clears all tracked PIDs and resets the cached last PID.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.last_pid = None;
    }
}

/// C-compatible forward-declaration alias for `typedef struct ts_pid_t ts_pid_t;`.
#[allow(non_camel_case_types)]
pub type ts_pid_t = TsPid;

/// C-compatible forward-declaration alias for `typedef struct ts_pid_list_t ts_pid_list_t;`.
#[allow(non_camel_case_types)]
pub type ts_pid_list_t = TsPidList;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forward_type_aliases_match_rust_types() {
        let pid: ts_pid_t = TsPid::new(0x0100).expect("valid 13-bit PID");
        let mut list: ts_pid_list_t = TsPidList::new();
        assert!(list.is_empty());
        assert!(list.insert(pid));
        assert_eq!(list.get(0x0100), Some(pid));
        assert_eq!(format!("{pid}"), "0x0100");
    }

    #[test]
    fn ts_pid_validation_and_masking() {
        assert_eq!(TsPid::new(0).expect("PAT PID 0 valid").pid(), 0);
        assert_eq!(TsPid::new(TS_PID_MAX).expect("null PID valid").pid(), 0x1FFF);
        assert!(matches!(TsPid::new(0x2000), Err(VlcError::InvalidArg(_))));
        assert_eq!(TsPid::from_raw_masked(0xE123).pid(), 0x0123);
    }

    #[test]
    fn ts_pid_list_insert_lookup_and_dedup() {
        let p0 = TsPid::new(0x0000).unwrap();
        let p1 = TsPid::new(0x0040).unwrap();
        let mut list = TsPidList::new();

        assert!(list.insert(p0));
        assert!(list.insert(p1));
        assert!(!list.insert(p0));

        assert_eq!(list.len(), 2);
        assert!(list.contains(0x0000));
        assert!(list.contains(0x0040));
        assert!(!list.contains(0x0041));
        assert_eq!(list.last_pid(), Some(p0));
        assert_eq!(list.iter().collect::<Vec<_>>(), vec![p0, p1]);
    }

    #[test]
    fn ts_pid_list_remove_and_clear() {
        let p1 = TsPid::new(0x0101).unwrap();
        let p2 = TsPid::new(0x0102).unwrap();
        let mut list = TsPidList::new();

        assert!(list.insert(p1));
        assert!(list.insert(p2));
        assert_eq!(list.remove(0x0999), None);
        assert_eq!(list.remove(0x0102), Some(p2));
        assert_eq!(list.last_pid(), None);
        assert_eq!(list.len(), 1);
        assert!(list.contains(0x0101));

        list.clear();
        assert!(list.is_empty());
        assert_eq!(list.get(0x0101), None);
    }
}
