//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/registry.cpp`
//! (and `modules/gui/qt/util/registry.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/util/registry.cpp`
//! - Copyright (C) 2008 the VideoLAN team (Andre Weber)
//! - License: GPL-2.0-or-later
//!
//! Provides `QVlcRegistry`, a safe, platform-independent pure-Rust port of
//! VLC's Qt Windows Registry wrapper (`QVLCRegistry`). It faithfully models
//! Win32 registry hive roots (`HKEY_*`), value types (`REG_DWORD`, `REG_SZ`,
//! `REG_BINARY`), case-insensitive subkey/value lookup, byte-accurate encoding
//! for `i32`, `&str`, and `f64`, and Win32 error semantics for `delete_value`
//! and `delete_key`.

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use crate::prelude::*;

/// Win32 `ERROR_SUCCESS` status code.
pub const ERROR_SUCCESS: i32 = 0;
/// Win32 `ERROR_FILE_NOT_FOUND` status code (missing key or value).
pub const ERROR_FILE_NOT_FOUND: i32 = 2;
/// Win32 `ERROR_ACCESS_DENIED` status code (e.g. deleting a key with subkeys).
pub const ERROR_ACCESS_DENIED: i32 = 5;
/// Win32 `ERROR_INVALID_PARAMETER` status code.
pub const ERROR_INVALID_PARAMETER: i32 = 87;

/// Win32 `REG_NONE` value type identifier.
pub const REG_NONE: u32 = 0;
/// Win32 `REG_SZ` NUL-terminated string value type identifier.
pub const REG_SZ: u32 = 1;
/// Win32 `REG_EXPAND_SZ` expandable string value type identifier.
pub const REG_EXPAND_SZ: u32 = 2;
/// Win32 `REG_BINARY` raw byte slice value type identifier.
pub const REG_BINARY: u32 = 3;
/// Win32 `REG_DWORD` 32-bit little-endian integer value type identifier.
pub const REG_DWORD: u32 = 4;

/// Size in bytes of a Win32 `REG_DWORD` (`int` in `registry.cpp`).
pub const REG_DWORD_SIZE: usize = std::mem::size_of::<i32>();
/// Size in bytes of a serialized `f64` (`sizeof(double)` in `registry.cpp`).
pub const REG_DOUBLE_SIZE: usize = std::mem::size_of::<f64>();

/// Predefined Windows Registry root keys (`HKEY` constants).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub enum RegistryRootKey {
    /// `HKEY_CLASSES_ROOT` (`0x80000000`)
    ClassesRoot,
    /// `HKEY_CURRENT_USER` (`0x80000001`)
    #[default]
    CurrentUser,
    /// `HKEY_LOCAL_MACHINE` (`0x80000002`)
    LocalMachine,
    /// `HKEY_USERS` (`0x80000003`)
    Users,
    /// `HKEY_CURRENT_CONFIG` (`0x80000005`)
    CurrentConfig,
    /// Any non-standard/custom `HKEY` handle value.
    Custom(u32),
}

impl RegistryRootKey {
    /// Converts a raw Win32 predefined `HKEY` integer into `RegistryRootKey`.
    pub const fn from_raw(hkey: u32) -> Self {
        match hkey {
            0x8000_0000 => Self::ClassesRoot,
            0x8000_0001 => Self::CurrentUser,
            0x8000_0002 => Self::LocalMachine,
            0x8000_0003 => Self::Users,
            0x8000_0005 => Self::CurrentConfig,
            other => Self::Custom(other),
        }
    }

    /// Returns the raw Win32 `HKEY` numeric constant.
    pub const fn to_raw(self) -> u32 {
        match self {
            Self::ClassesRoot => 0x8000_0000,
            Self::CurrentUser => 0x8000_0001,
            Self::LocalMachine => 0x8000_0002,
            Self::Users => 0x8000_0003,
            Self::CurrentConfig => 0x8000_0005,
            Self::Custom(v) => v,
        }
    }
}

/// Typed registry value stored under a key.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum RegistryValue {
    /// `REG_DWORD`: 32-bit signed/unsigned integer (`WriteRegistry(..., int)`).
    Dword(i32),
    /// `REG_SZ`: String value (`WriteRegistry(..., const char *)`).
    Sz(String),
    /// `REG_BINARY`: Raw byte blob (`WriteRegistry(..., double)` uses 8 bytes).
    Binary(Vec<u8>),
}

impl RegistryValue {
    /// Returns the Win32 `REG_*` type code for this value.
    pub const fn reg_type(&self) -> u32 {
        match self {
            Self::Dword(_) => REG_DWORD,
            Self::Sz(_) => REG_SZ,
            Self::Binary(_) => REG_BINARY,
        }
    }

    /// Returns the Win32 serialized payload size in bytes, matching
    /// `RegSetValueExA` in `registry.cpp` (including NUL byte for `REG_SZ`).
    pub fn byte_len(&self) -> usize {
        match self {
            Self::Dword(_) => REG_DWORD_SIZE,
            Self::Sz(s) => s.len() + 1,
            Self::Binary(b) => b.len(),
        }
    }

    /// Serializes the value into raw bytes matching `RegSetValueExA`.
    pub fn to_raw_bytes(&self) -> Vec<u8> {
        match self {
            Self::Dword(v) => v.to_le_bytes().to_vec(),
            Self::Sz(s) => {
                let mut buf = Vec::with_capacity(s.len() + 1);
                buf.extend_from_slice(s.as_bytes());
                buf.push(0);
                buf
            }
            Self::Binary(b) => b.clone(),
        }
    }

    /// Extracts an `i32` if this value is `REG_DWORD`.
    pub const fn as_int(&self) -> Option<i32> {
        match self {
            Self::Dword(v) => Some(*v),
            _ => None,
        }
    }

    /// Extracts a string slice if this value is `REG_SZ`.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Sz(s) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Extracts an `f64` if this value is `REG_BINARY` of exact length `sizeof(f64)`.
    pub fn as_double(&self) -> Option<f64> {
        match self {
            Self::Binary(bytes) if bytes.len() == REG_DOUBLE_SIZE => {
                let arr: [u8; REG_DOUBLE_SIZE] = bytes.as_slice().try_into().ok()?;
                Some(f64::from_le_bytes(arr))
            }
            _ => None,
        }
    }

    /// Converts this registry value into a generic [`VlcValue`].
    pub fn to_vlc_value(&self) -> VlcValue {
        match self {
            Self::Dword(v) => VlcValue::Int(i64::from(*v)),
            Self::Sz(s) => VlcValue::String(s.clone()),
            Self::Binary(bytes) => {
                if let Some(d) = self.as_double() {
                    VlcValue::Float(d as f32)
                } else {
                    VlcValue::Int(bytes.len() as i64)
                }
            }
        }
    }
}

/// Converts a Win32 registry status code into a [`VlcError`].
pub fn win32_status_to_vlc_error(code: i32, context: &str) -> VlcError {
    match code {
        ERROR_FILE_NOT_FOUND => VlcError::NotFound(context.to_string()),
        ERROR_INVALID_PARAMETER => VlcError::InvalidArg(context.to_string()),
        ERROR_ACCESS_DENIED => VlcError::Io(format!("access denied: {context}")),
        other => VlcError::Generic(format!("registry error {other}: {context}")),
    }
}

/// Normalizes and splits a Windows registry subkey path into case-folded segments.
fn split_registry_path(path: &str) -> Result<Vec<(String, String)>, i32> {
    if path.contains('\0') {
        return Err(ERROR_INVALID_PARAMETER);
    }
    let segments = path
        .split(['\\', '/'])
        .filter(|seg| !seg.is_empty())
        .map(|seg| (seg.to_ascii_lowercase(), seg.to_string()))
        .collect();
    Ok(segments)
}

#[derive(Debug, Clone, Default)]
struct RegistryKeyNode {
    /// Child subkeys keyed by ASCII-lowercased subkey name.
    subkeys: BTreeMap<String, (String, RegistryKeyNode)>,
    /// Values keyed by ASCII-lowercased value name (`""` is the default value).
    values: BTreeMap<String, (String, RegistryValue)>,
}

/// Hierarchical in-memory Windows Registry hive store.
#[derive(Debug, Clone, Default)]
pub struct RegistryStore {
    roots: BTreeMap<RegistryRootKey, RegistryKeyNode>,
}

impl RegistryStore {
    /// Creates an empty registry hive store.
    pub fn new() -> Self {
        Self::default()
    }

    fn get_key(&self, root: RegistryRootKey, path: &str) -> Result<Option<&RegistryKeyNode>, i32> {
        let segments = split_registry_path(path)?;
        let Some(mut node) = self.roots.get(&root) else {
            return Ok(None);
        };
        for (lower, _) in segments {
            let Some((_, child)) = node.subkeys.get(&lower) else {
                return Ok(None);
            };
            node = child;
        }
        Ok(Some(node))
    }

    fn get_key_mut(
        &mut self,
        root: RegistryRootKey,
        path: &str,
    ) -> Result<Option<&mut RegistryKeyNode>, i32> {
        let segments = split_registry_path(path)?;
        let Some(mut node) = self.roots.get_mut(&root) else {
            return Ok(None);
        };
        for (lower, _) in segments {
            let Some((_, child)) = node.subkeys.get_mut(&lower) else {
                return Ok(None);
            };
            node = child;
        }
        Ok(Some(node))
    }

    fn create_key_mut(
        &mut self,
        root: RegistryRootKey,
        path: &str,
    ) -> Result<&mut RegistryKeyNode, i32> {
        let segments = split_registry_path(path)?;
        let mut node = self.roots.entry(root).or_default();
        for (lower, original) in segments {
            let (_, child) = node
                .subkeys
                .entry(lower)
                .or_insert_with(|| (original, RegistryKeyNode::default()));
            node = child;
        }
        Ok(node)
    }

    /// Checks whether a key path exists under `root`.
    pub fn key_exists(&self, root: RegistryRootKey, path: &str) -> bool {
        matches!(self.get_key(root, path), Ok(Some(_)))
    }

    /// Checks whether a value exists under `root` and `path`.
    pub fn value_exists(&self, root: RegistryRootKey, path: &str, value_name: &str) -> bool {
        if value_name.contains('\0') {
            return false;
        }
        let Ok(Some(node)) = self.get_key(root, path) else {
            return false;
        };
        node.values.contains_key(&value_name.to_ascii_lowercase())
    }

    /// Creates intermediate keys if needed and sets a typed value.
    pub fn write_value(
        &mut self,
        root: RegistryRootKey,
        path: &str,
        value_name: &str,
        value: RegistryValue,
    ) -> i32 {
        if value_name.contains('\0') {
            return ERROR_INVALID_PARAMETER;
        }
        if let RegistryValue::Sz(ref s) = value
            && s.contains('\0')
        {
            return ERROR_INVALID_PARAMETER;
        }
        match self.create_key_mut(root, path) {
            Ok(node) => {
                node.values
                    .insert(value_name.to_ascii_lowercase(), (value_name.to_string(), value));
                ERROR_SUCCESS
            }
            Err(code) => code,
        }
    }

    /// Reads a raw typed value if the key and value exist.
    pub fn read_value(
        &self,
        root: RegistryRootKey,
        path: &str,
        value_name: &str,
    ) -> Option<&RegistryValue> {
        if value_name.contains('\0') {
            return None;
        }
        let node = self.get_key(root, path).ok()??;
        node.values
            .get(&value_name.to_ascii_lowercase())
            .map(|(_, val)| val)
    }

    /// Deletes `value_name` under `path`. Mirrors `RegOpenKeyExA` + `RegDeleteValueA`.
    pub fn delete_value(&mut self, root: RegistryRootKey, path: &str, value_name: &str) -> i32 {
        if value_name.contains('\0') {
            return ERROR_INVALID_PARAMETER;
        }
        let node = match self.get_key_mut(root, path) {
            Ok(Some(node)) => node,
            Ok(None) => return ERROR_FILE_NOT_FOUND,
            Err(code) => return code,
        };
        if node
            .values
            .remove(&value_name.to_ascii_lowercase())
            .is_some()
        {
            ERROR_SUCCESS
        } else {
            ERROR_FILE_NOT_FOUND
        }
    }

    /// Deletes subkey `key_name` under `path`.
    ///
    /// Mirrors Win32 `RegDeleteKeyA` as documented in `registry.cpp`:
    /// values inside the target key are deleted, but deletion fails with
    /// `ERROR_ACCESS_DENIED` if the target key still has subkeys.
    pub fn delete_key(&mut self, root: RegistryRootKey, path: &str, key_name: &str) -> i32 {
        let Ok(rel_segments) = split_registry_path(key_name) else {
            return ERROR_INVALID_PARAMETER;
        };
        if rel_segments.is_empty() {
            return ERROR_INVALID_PARAMETER;
        }
        let mut parent = match self.get_key_mut(root, path) {
            Ok(Some(node)) => node,
            Ok(None) => return ERROR_FILE_NOT_FOUND,
            Err(code) => return code,
        };
        let (leaf_key, _) = rel_segments.last().expect("non-empty segments checked");
        for (seg_lower, _) in &rel_segments[..rel_segments.len() - 1] {
            let Some((_, next)) = parent.subkeys.get_mut(seg_lower) else {
                return ERROR_FILE_NOT_FOUND;
            };
            parent = next;
        }
        let Some((_, target)) = parent.subkeys.get(leaf_key) else {
            return ERROR_FILE_NOT_FOUND;
        };
        if !target.subkeys.is_empty() {
            return ERROR_ACCESS_DENIED;
        }
        parent.subkeys.remove(leaf_key);
        ERROR_SUCCESS
    }
}

/// Thread-safe handle to a shared [`RegistryStore`].
#[derive(Debug, Clone, Default)]
pub struct SharedRegistryStore {
    inner: Arc<RwLock<RegistryStore>>,
}

impl SharedRegistryStore {
    /// Creates a new shared registry store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Runs a read-only closure against the underlying store.
    pub fn read_with<R>(&self, f: impl FnOnce(&RegistryStore) -> R) -> VlcResult<R> {
        let guard = self
            .inner
            .read()
            .map_err(|_| VlcError::Generic("registry store lock poisoned".to_string()))?;
        Ok(f(&guard))
    }

    /// Runs a mutable closure against the underlying store.
    pub fn write_with<R>(&self, f: impl FnOnce(&mut RegistryStore) -> R) -> VlcResult<R> {
        let mut guard = self
            .inner
            .write()
            .map_err(|_| VlcError::Generic("registry store lock poisoned".to_string()))?;
        Ok(f(&mut guard))
    }
}

/// Trait enabling C++-like overloaded `write_registry` / `read_registry` calls
/// on [`QVlcRegistry`] for `i32`, `&str`/`String`, and `f64`.
pub trait RegistryValueCodec {
    type Output;

    fn encode_registry_value(self) -> RegistryValue;
    fn decode_registry_value(found: Option<&RegistryValue>, default_value: Self) -> Self::Output;
}

impl RegistryValueCodec for i32 {
    type Output = i32;

    fn encode_registry_value(self) -> RegistryValue {
        RegistryValue::Dword(self)
    }

    fn decode_registry_value(found: Option<&RegistryValue>, default_value: Self) -> Self::Output {
        found.and_then(RegistryValue::as_int).unwrap_or(default_value)
    }
}

impl RegistryValueCodec for &str {
    type Output = String;

    fn encode_registry_value(self) -> RegistryValue {
        RegistryValue::Sz(self.to_string())
    }

    fn decode_registry_value(found: Option<&RegistryValue>, default_value: Self) -> Self::Output {
        found
            .and_then(RegistryValue::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| default_value.to_string())
    }
}

impl RegistryValueCodec for String {
    type Output = String;

    fn encode_registry_value(self) -> RegistryValue {
        RegistryValue::Sz(self)
    }

    fn decode_registry_value(found: Option<&RegistryValue>, default_value: Self) -> Self::Output {
        found
            .and_then(RegistryValue::as_str)
            .map(str::to_string)
            .unwrap_or(default_value)
    }
}

impl RegistryValueCodec for f64 {
    type Output = f64;

    fn encode_registry_value(self) -> RegistryValue {
        RegistryValue::Binary(self.to_le_bytes().to_vec())
    }

    fn decode_registry_value(found: Option<&RegistryValue>, default_value: Self) -> Self::Output {
        found
            .and_then(RegistryValue::as_double)
            .unwrap_or(default_value)
    }
}

/// Pure-Rust port of `QVLCRegistry` from `modules/gui/qt/util/registry.cpp`.
#[derive(Debug, Clone)]
pub struct QVlcRegistry {
    root_key: RegistryRootKey,
    store: SharedRegistryStore,
}

impl QVlcRegistry {
    /// Constructs a `QVlcRegistry` bound to `root_key` with an isolated
    /// in-memory registry store (`QVLCRegistry::QVLCRegistry(HKEY rootKey)`).
    pub fn new(root_key: RegistryRootKey) -> Self {
        Self {
            root_key,
            store: SharedRegistryStore::new(),
        }
    }

    /// Constructs a `QVlcRegistry` bound to `root_key` backed by a caller-supplied
    /// [`SharedRegistryStore`] so multiple handles share registry state.
    pub fn with_store(root_key: RegistryRootKey, store: SharedRegistryStore) -> Self {
        Self { root_key, store }
    }

    /// Returns the configured root key (`m_RootKey`).
    pub const fn root_key(&self) -> RegistryRootKey {
        self.root_key
    }

    /// Returns a handle to the backing [`SharedRegistryStore`].
    pub fn store(&self) -> &SharedRegistryStore {
        &self.store
    }

    /// Checks whether `path` exists under `m_RootKey` (`RegistryKeyExists`).
    pub fn registry_key_exists(&self, path: &str) -> bool {
        self.store
            .read_with(|s| s.key_exists(self.root_key, path))
            .unwrap_or(false)
    }

    /// Checks whether `value_name` exists under `path` (`RegistryValueExists`).
    pub fn registry_value_exists(&self, path: &str, value_name: &str) -> bool {
        self.store
            .read_with(|s| s.value_exists(self.root_key, path, value_name))
            .unwrap_or(false)
    }

    /// Generic typed write mirroring C++ `WriteRegistry` overloads.
    pub fn write_registry<V: RegistryValueCodec>(
        &self,
        path: &str,
        value_name: &str,
        value: V,
    ) {
        let encoded = value.encode_registry_value();
        let _ = self
            .store
            .write_with(|s| s.write_value(self.root_key, path, value_name, encoded));
    }

    /// Fallible typed write returning [`VlcResult<()>`].
    pub fn try_write_registry<V: RegistryValueCodec>(
        &self,
        path: &str,
        value_name: &str,
        value: V,
    ) -> VlcResult<()> {
        let encoded = value.encode_registry_value();
        let status = self
            .store
            .write_with(|s| s.write_value(self.root_key, path, value_name, encoded))?;
        if status == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(win32_status_to_vlc_error(status, path))
        }
    }

    /// Generic typed read mirroring C++ `ReadRegistry` overloads.
    pub fn read_registry<V: RegistryValueCodec>(
        &self,
        path: &str,
        value_name: &str,
        default_value: V,
    ) -> V::Output {
        self.store
            .read_with(|s| {
                let found = s.read_value(self.root_key, path, value_name);
                V::decode_registry_value(found, default_value)
            })
            .expect("registry store lock should not be poisoned")
    }

    /// Writes an `i32` as `REG_DWORD` (`WriteRegistry(..., int)`).
    pub fn write_int(&self, path: &str, value_name: &str, value: i32) {
        self.write_registry(path, value_name, value);
    }

    /// Writes a string slice as `REG_SZ` (`WriteRegistry(..., const char *)`).
    pub fn write_str(&self, path: &str, value_name: &str, value: &str) {
        self.write_registry(path, value_name, value);
    }

    /// Writes an `f64` as 8-byte `REG_BINARY` (`WriteRegistry(..., double)`).
    pub fn write_double(&self, path: &str, value_name: &str, value: f64) {
        self.write_registry(path, value_name, value);
    }

    /// Reads an `i32` from a `REG_DWORD` value, falling back to `default_value`.
    pub fn read_int(&self, path: &str, value_name: &str, default_value: i32) -> i32 {
        self.read_registry(path, value_name, default_value)
    }

    /// Reads a `String` from a `REG_SZ` value, falling back to `default_value`.
    pub fn read_str(&self, path: &str, value_name: &str, default_value: &str) -> String {
        self.read_registry(path, value_name, default_value)
    }

    /// Reads an `f64` from an 8-byte `REG_BINARY` value, falling back to `default_value`.
    pub fn read_double(&self, path: &str, value_name: &str, default_value: f64) -> f64 {
        self.read_registry(path, value_name, default_value)
    }

    /// Deletes `value_name` under `path` (`DeleteValue`), returning the Win32 status code.
    pub fn delete_value(&self, path: &str, value_name: &str) -> i32 {
        self.store
            .write_with(|s| s.delete_value(self.root_key, path, value_name))
            .unwrap_or(ERROR_INVALID_PARAMETER)
    }

    /// Fallible `delete_value` returning [`VlcResult<()>`].
    pub fn try_delete_value(&self, path: &str, value_name: &str) -> VlcResult<()> {
        let status = self
            .store
            .write_with(|s| s.delete_value(self.root_key, path, value_name))?;
        if status == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(win32_status_to_vlc_error(status, value_name))
        }
    }

    /// Deletes subkey `key_name` under `path` (`DeleteKey`), returning the Win32 status code.
    ///
    /// Fails with `ERROR_ACCESS_DENIED` if `key_name` still contains subkeys.
    pub fn delete_key(&self, path: &str, key_name: &str) -> i32 {
        self.store
            .write_with(|s| s.delete_key(self.root_key, path, key_name))
            .unwrap_or(ERROR_INVALID_PARAMETER)
    }

    /// Fallible `delete_key` returning [`VlcResult<()>`].
    pub fn try_delete_key(&self, path: &str, key_name: &str) -> VlcResult<()> {
        let status = self
            .store
            .write_with(|s| s.delete_key(self.root_key, path, key_name))?;
        if status == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(win32_status_to_vlc_error(status, key_name))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_and_read_typed_values_with_case_insensitivity() {
        let reg = QVlcRegistry::new(RegistryRootKey::CurrentUser);
        let path = r"Software\VideoLAN\VLC";

        assert!(!reg.registry_key_exists(path));
        assert!(!reg.registry_value_exists(path, "Volume"));

        reg.write_int(path, "Volume", 128);
        reg.write_str(path, "InstallDir", r"C:\Program Files\VideoLAN\VLC");
        reg.write_double(path, "PlaybackRate", 1.25);

        assert!(reg.registry_key_exists(r"software\videolan\vlc"));
        assert!(reg.registry_value_exists(r"software\videolan\vlc", "volume"));
        assert_eq!(reg.read_int(r"software\videolan\vlc", "VOLUME", -1), 128);
        assert_eq!(
            reg.read_str(path, "installdir", "fallback"),
            r"C:\Program Files\VideoLAN\VLC"
        );
        assert_eq!(reg.read_double(path, "playbackrate", 1.0), 1.25);
    }

    #[test]
    fn type_mismatch_and_binary_length_fall_back_to_default() {
        let store = SharedRegistryStore::new();
        let reg = QVlcRegistry::with_store(RegistryRootKey::LocalMachine, store.clone());
        let path = r"Software\VideoLAN\Test";

        reg.write_str(path, "IntAsStr", "42");
        reg.write_int(path, "DoubleAsInt", 7);
        store.write_with(|s| {
            s.write_value(
                RegistryRootKey::LocalMachine,
                path,
                "ShortBinary",
                RegistryValue::Binary(vec![1, 2, 3, 4]),
            )
        }).unwrap();

        assert_eq!(reg.read_int(path, "IntAsStr", 99), 99);
        assert_eq!(reg.read_str(path, "DoubleAsInt", "def"), "def");
        assert_eq!(reg.read_double(path, "DoubleAsInt", 3.5), 3.5);
        assert_eq!(reg.read_double(path, "ShortBinary", 2.75), 2.75);
    }

    #[test]
    fn delete_value_and_delete_key_subkey_guard() {
        let reg = QVlcRegistry::new(RegistryRootKey::CurrentUser);
        let parent = r"Software\VideoLAN";
        let child = r"Software\VideoLAN\VLC";
        let grandchild = r"Software\VideoLAN\VLC\Plugins";

        reg.write_int(grandchild, "Enabled", 1);
        reg.write_str(child, "Lang", "en");

        // Deleting a key that has subkeys must fail with ERROR_ACCESS_DENIED.
        assert_eq!(reg.delete_key(parent, "VLC"), ERROR_ACCESS_DENIED);
        assert!(reg.registry_key_exists(child));

        // Delete value first, then leaf key, then parent child key.
        assert_eq!(reg.delete_value(child, "Lang"), ERROR_SUCCESS);
        assert_eq!(reg.delete_value(child, "Lang"), ERROR_FILE_NOT_FOUND);
        assert_eq!(reg.delete_key(child, "Plugins"), ERROR_SUCCESS);
        assert_eq!(reg.delete_key(parent, "VLC"), ERROR_SUCCESS);
        assert!(!reg.registry_key_exists(child));
        assert_eq!(reg.delete_key(parent, "VLC"), ERROR_FILE_NOT_FOUND);
    }

    #[test]
    fn raw_serialization_and_vlc_error_mapping() {
        let v_sz = RegistryValue::Sz("vlc".to_string());
        assert_eq!(v_sz.reg_type(), REG_SZ);
        assert_eq!(v_sz.byte_len(), 4);
        assert_eq!(v_sz.to_raw_bytes(), b"vlc\0");

        let v_dw = RegistryValue::Dword(0x1234_5678);
        assert_eq!(v_dw.reg_type(), REG_DWORD);
        assert_eq!(v_dw.byte_len(), 4);
        assert_eq!(v_dw.to_raw_bytes(), [0x78, 0x56, 0x34, 0x12]);

        let reg = QVlcRegistry::new(RegistryRootKey::Users);
        assert!(matches!(
            reg.try_delete_value(r"Missing\Path", "Val"),
            Err(VlcError::NotFound(_))
        ));
        assert!(matches!(
            reg.try_write_registry("Bad\0Path", "Val", 1i32),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
