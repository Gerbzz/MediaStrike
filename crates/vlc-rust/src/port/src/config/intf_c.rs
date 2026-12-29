//! Interface configuration handling (`control` and `extraintf` lists).
//!
//! Pure-Rust port of `videolan/vlc` `src/config/intf.c`.
//!
//! Upstream provenance:
//! - Original file: `src/config/intf.c`
//! - Copyright (C) 2001-2007 VLC authors and VideoLAN
//! - Author: Gildas Bazin <gbazin@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GPL-2.0-or-later.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

#[allow(unused_imports)]
use crate::prelude::*;

/// Configuration key for primary control interfaces (`"control"`).
pub const CONFIG_KEY_CONTROL: &str = "control";

/// Configuration key for extra interfaces (`"extraintf"`).
pub const CONFIG_KEY_EXTRAINTF: &str = "extraintf";

/// Abstract string-option backend corresponding to VLC's `config_GetPsz` / `config_PutPsz`.
pub trait ConfigPszStore {
    /// Reads a string configuration option by key (`config_GetPsz`).
    fn get_psz(&self, name: &str) -> Option<String>;

    /// Writes a string configuration option by key (`config_PutPsz`).
    fn put_psz(&mut self, name: &str, value: &str);
}

/// In-memory key/value string store for interface configuration testing and state management.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IntfConfigStore {
    entries: HashMap<String, String>,
}

impl IntfConfigStore {
    /// Creates an empty interface configuration store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads a string configuration entry if present.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.entries.get(name).map(String::as_str)
    }

    /// Sets a string configuration entry.
    pub fn set(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.entries.insert(name.into(), value.into());
    }

    /// Returns the `"control"` interface list if configured.
    pub fn control(&self) -> Option<&str> {
        self.get(CONFIG_KEY_CONTROL)
    }

    /// Returns the `"extraintf"` interface list if configured.
    pub fn extraintf(&self) -> Option<&str> {
        self.get(CONFIG_KEY_EXTRAINTF)
    }

    /// Adds an extra interface to the configuration if not already present.
    pub fn add_intf(&mut self, intf: &str) {
        config_add_intf(self, intf);
    }

    /// Removes an extra interface from `"extraintf"` and `"control"`.
    pub fn remove_intf(&mut self, intf: &str) {
        config_remove_intf(self, intf);
    }

    /// Returns `true` if `intf` is present in `"extraintf"` or `"control"`.
    pub fn exist_intf(&self, intf: &str) -> bool {
        config_exist_intf(self, intf)
    }
}

impl ConfigPszStore for IntfConfigStore {
    fn get_psz(&self, name: &str) -> Option<String> {
        self.entries.get(name).cloned()
    }

    fn put_psz(&mut self, name: &str, value: &str) {
        self.entries.insert(name.to_owned(), value.to_owned());
    }
}

impl ConfigPszStore for VlcMeta {
    fn get_psz(&self, name: &str) -> Option<String> {
        self.get(name).map(str::to_owned)
    }

    fn put_psz(&mut self, name: &str, value: &str) {
        self.set(name, value);
    }
}

/// Scans a colon-separated interface list (`"a:b:c"`) and returns the byte offset
/// of the first segment matching `intf` via prefix comparison (`strncmp` parity).
fn find_intf_offset(config: &str, intf: &str) -> Option<usize> {
    let mut offset = 0usize;
    loop {
        let rest = &config[offset..];
        if rest.starts_with(intf) {
            return Some(offset);
        }
        match rest.find(':') {
            Some(colon_rel) => offset += colon_rel + 1,
            None => return None,
        }
    }
}

/// Removes the first matching `intf` entry from a single colon-separated config key.
fn remove_intf_from_key<S: ConfigPszStore + ?Sized>(store: &mut S, key: &str, intf: &str) {
    let Some(config) = store.get_psz(key) else {
        return;
    };
    let Some(offset) = find_intf_offset(&config, intf) else {
        return;
    };

    let mut end = offset + intf.len();
    if config.as_bytes().get(end) == Some(&b':') {
        end += 1;
    }

    let mut new_config = String::with_capacity(config.len().saturating_sub(end - offset));
    new_config.push_str(&config[..offset]);
    new_config.push_str(&config[end..]);
    store.put_psz(key, &new_config);
}

/// Adds an extra interface to the configuration (`config_AddIntf`).
///
/// Checks `"control"` and `"extraintf"` first; if `intf` is already present in either
/// colon-separated list, does nothing. Otherwise appends `intf` to `"extraintf"`.
pub fn config_add_intf<S: ConfigPszStore + ?Sized>(store: &mut S, intf: &str) {
    if store
        .get_psz(CONFIG_KEY_CONTROL)
        .is_some_and(|control| find_intf_offset(&control, intf).is_some())
    {
        return;
    }

    let extraintf = store.get_psz(CONFIG_KEY_EXTRAINTF);
    if extraintf
        .as_deref()
        .is_some_and(|existing| find_intf_offset(existing, intf).is_some())
    {
        return;
    }

    match extraintf {
        Some(existing) if !existing.is_empty() => {
            let new_config = format!("{existing}:{intf}");
            store.put_psz(CONFIG_KEY_EXTRAINTF, &new_config);
        }
        _ => {
            store.put_psz(CONFIG_KEY_EXTRAINTF, intf);
        }
    }
}

/// Removes an extra interface from `"extraintf"` and `"control"` (`config_RemoveIntf`).
pub fn config_remove_intf<S: ConfigPszStore + ?Sized>(store: &mut S, intf: &str) {
    remove_intf_from_key(store, CONFIG_KEY_EXTRAINTF, intf);
    remove_intf_from_key(store, CONFIG_KEY_CONTROL, intf);
}

/// Returns `true` if `intf` is present in `"extraintf"` or `"control"` (`config_ExistIntf`).
pub fn config_exist_intf<S: ConfigPszStore + ?Sized>(store: &S, intf: &str) -> bool {
    if store
        .get_psz(CONFIG_KEY_EXTRAINTF)
        .is_some_and(|extraintf| find_intf_offset(&extraintf, intf).is_some())
    {
        return true;
    }

    store
        .get_psz(CONFIG_KEY_CONTROL)
        .is_some_and(|control| find_intf_offset(&control, intf).is_some())
}

fn global_intf_store() -> &'static Mutex<IntfConfigStore> {
    static STORE: OnceLock<Mutex<IntfConfigStore>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(IntfConfigStore::new()))
}

/// Process-global equivalent of C `config_AddIntf`.
#[allow(non_snake_case)]
pub fn config_AddIntf(intf: &str) {
    let mut guard = global_intf_store()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    config_add_intf(&mut *guard, intf);
}

/// Process-global equivalent of C `config_RemoveIntf`.
#[allow(non_snake_case)]
pub fn config_RemoveIntf(intf: &str) {
    let mut guard = global_intf_store()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    config_remove_intf(&mut *guard, intf);
}

/// Process-global equivalent of C `config_ExistIntf`.
#[allow(non_snake_case)]
pub fn config_ExistIntf(intf: &str) -> bool {
    let guard = global_intf_store()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    config_exist_intf(&*guard, intf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_intf_appends_and_deduplicates() {
        let mut store = IntfConfigStore::new();

        store.add_intf("http");
        assert_eq!(store.extraintf(), Some("http"));

        store.add_intf("telnet");
        assert_eq!(store.extraintf(), Some("http:telnet"));

        // Already in extraintf -> unchanged.
        store.add_intf("http");
        store.add_intf("telnet");
        assert_eq!(store.extraintf(), Some("http:telnet"));

        // Already in control -> not added to extraintf.
        store.set(CONFIG_KEY_CONTROL, "rc:dbus");
        store.add_intf("rc");
        store.add_intf("dbus");
        assert_eq!(store.extraintf(), Some("http:telnet"));
    }

    #[test]
    fn exist_intf_checks_extraintf_and_control() {
        let mut store = IntfConfigStore::new();
        assert!(!store.exist_intf("http"));

        store.set(CONFIG_KEY_EXTRAINTF, "http:telnet");
        store.set(CONFIG_KEY_CONTROL, "rc:dbus");

        assert!(store.exist_intf("http"));
        assert!(store.exist_intf("telnet"));
        assert!(store.exist_intf("rc"));
        assert!(store.exist_intf("dbus"));
        assert!(!store.exist_intf("qt"));
    }

    #[test]
    fn remove_intf_handles_first_middle_last_and_both_keys() {
        let mut store = IntfConfigStore::new();
        store.set(CONFIG_KEY_EXTRAINTF, "http:rc:telnet");
        store.set(CONFIG_KEY_CONTROL, "rc:dbus");

        // Removing middle item from extraintf also removes from control.
        store.remove_intf("rc");
        assert_eq!(store.extraintf(), Some("http:telnet"));
        assert_eq!(store.control(), Some("dbus"));

        // Removing first item strips trailing ':'.
        store.remove_intf("http");
        assert_eq!(store.extraintf(), Some("telnet"));

        // Removing sole remaining item leaves empty string.
        store.remove_intf("telnet");
        assert_eq!(store.extraintf(), Some(""));

        // Removing last segment after ':' matches upstream C pointer behavior.
        store.set(CONFIG_KEY_EXTRAINTF, "http:telnet");
        store.remove_intf("telnet");
        assert_eq!(store.extraintf(), Some("http:"));
    }

    #[test]
    fn vlc_meta_works_as_config_psz_store() {
        let mut meta = VlcMeta::new();
        assert!(!config_exist_intf(&meta, "dummy"));

        config_add_intf(&mut meta, "dummy");
        assert!(config_exist_intf(&meta, "dummy"));
        assert_eq!(meta.get(CONFIG_KEY_EXTRAINTF), Some("dummy"));

        config_remove_intf(&mut meta, "dummy");
        assert!(!config_exist_intf(&meta, "dummy"));
    }
}
