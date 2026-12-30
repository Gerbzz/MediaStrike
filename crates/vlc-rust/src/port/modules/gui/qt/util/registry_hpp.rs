//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/registry.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/util/registry.hpp`
//! - Copyright (C) 2008 the VideoLAN team
//! - Author: Andre Weber
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Provides `QVlcRegistry` (aliased as `QVLCRegistry`), a safe pure-Rust
//! Windows-style hierarchical registry abstraction supporting `REG_DWORD`
//! (`i32`), `REG_SZ` (`String`), and `REG_BINARY` (`f64`) values, key/value
//! existence checks, and key/value deletion with Win32-compatible status codes.

use std::collections::BTreeMap;

use crate::prelude::*;

/// Win32-compatible `ERROR_SUCCESS` status code.
pub const REGISTRY_ERROR_SUCCESS: i32 = 0;
/// Win32-compatible `ERROR_FILE_NOT_FOUND` status code.
pub const REGISTRY_ERROR_FILE_NOT_FOUND: i32 = 2;
/// Win32-compatible `ERROR_ACCESS_DENIED` status code (e.g. deleting a key that still has subkeys).
pub const REGISTRY_ERROR_ACCESS_DENIED: i32 = 5;
/// Win32-compatible `ERROR_INVALID_PARAMETER` status code.
pub const REGISTRY_ERROR_INVALID_PARAMETER: i32 = 87;

/// Registry root handle (`HKEY`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct HKey(pub usize);

/// Predefined Windows registry root key `HKEY_CLASSES_ROOT`.
pub const HKEY_CLASSES_ROOT: HKey = HKey(0x8000_0000);
/// Predefined Windows registry root key `HKEY_CURRENT_USER`.
pub const HKEY_CURRENT_USER: HKey = HKey(0x8000_0001);
/// Predefined Windows registry root key `HKEY_LOCAL_MACHINE`.
pub const HKEY_LOCAL_MACHINE: HKey = HKey(0x8000_0002);
/// Predefined Windows registry root key `HKEY_USERS`.
pub const HKEY_USERS: HKey = HKey(0x8000_0003);
/// Predefined Windows registry root key `HKEY_CURRENT_CONFIG`.
pub const HKEY_CURRENT_CONFIG: HKey = HKey(0x8000_0005);

/// Registry value type discriminant matching Win32 `REG_*` types used by `QVLCRegistry`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RegistryValueType {
    /// 32-bit integer (`REG_DWORD`).
    Dword,
    /// Null-terminated string (`REG_SZ`).
    Sz,
    /// Raw binary payload (`REG_BINARY`, used for `double` / `f64`).
    Binary,
}

/// Typed value stored inside a registry key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryValue {
    /// `REG_DWORD` value.
    Dword(i32),
    /// `REG_SZ` string value.
    Sz(String),
    /// `REG_BINARY` raw bytes (e.g. 8-byte little-endian IEEE 754 `f64`).
    Binary(Vec<u8>),
}

impl RegistryValue {
    /// Returns the Win32-equivalent value type of this entry.
    pub fn value_type(&self) -> RegistryValueType {
        match self {
            Self::Dword(_) => RegistryValueType::Dword,
            Self::Sz(_) => RegistryValueType::Sz,
            Self::Binary(_) => RegistryValueType::Binary,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct RegistryKeyNode {
    subkeys: BTreeMap<String, RegistryKeyNode>,
    values: BTreeMap<String, RegistryValue>,
}

/// In-memory hierarchical registry store keyed by `HKey` root handles.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RegistryStore {
    roots: BTreeMap<HKey, RegistryKeyNode>,
}

impl RegistryStore {
    /// Creates an empty registry store.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Splits a Windows registry path on `\` into normalized (ASCII-lowercased) segments.
fn normalize_segments(path: &str) -> Vec<String> {
    path.split('\\')
        .filter(|seg| !seg.is_empty())
        .map(|seg| seg.to_ascii_lowercase())
        .collect()
}

fn normalize_name(name: &str) -> String {
    name.to_ascii_lowercase()
}

/// Trait enabling C++-like overloaded `write_registry` calls for `i32`, `&str`, `String`, and `f64`.
pub trait RegistryWritable {
    /// Converts `self` into a typed [`RegistryValue`].
    fn into_registry_value(self) -> RegistryValue;
}

impl RegistryWritable for i32 {
    fn into_registry_value(self) -> RegistryValue {
        RegistryValue::Dword(self)
    }
}

impl RegistryWritable for &str {
    fn into_registry_value(self) -> RegistryValue {
        RegistryValue::Sz(self.to_owned())
    }
}

impl RegistryWritable for String {
    fn into_registry_value(self) -> RegistryValue {
        RegistryValue::Sz(self)
    }
}

impl RegistryWritable for f64 {
    fn into_registry_value(self) -> RegistryValue {
        RegistryValue::Binary(self.to_le_bytes().to_vec())
    }
}

/// Trait enabling C++-like overloaded `read_registry` calls for `i32`, `&str`, `String`, and `f64`.
pub trait RegistryReadable {
    /// Value returned by [`QVlcRegistry::read_registry`].
    type Output;

    /// Extracts the typed value from `entry`, or falls back to `self` if absent or mismatched.
    fn read_or_default(self, entry: Option<&RegistryValue>) -> Self::Output;
}

impl RegistryReadable for i32 {
    type Output = i32;

    fn read_or_default(self, entry: Option<&RegistryValue>) -> Self::Output {
        match entry {
            Some(RegistryValue::Dword(v)) => *v,
            _ => self,
        }
    }
}

impl RegistryReadable for &str {
    type Output = String;

    fn read_or_default(self, entry: Option<&RegistryValue>) -> Self::Output {
        match entry {
            Some(RegistryValue::Sz(s)) => s.clone(),
            _ => self.to_owned(),
        }
    }
}

impl RegistryReadable for String {
    type Output = String;

    fn read_or_default(self, entry: Option<&RegistryValue>) -> Self::Output {
        match entry {
            Some(RegistryValue::Sz(s)) => s.clone(),
            _ => self,
        }
    }
}

impl RegistryReadable for f64 {
    type Output = f64;

    fn read_or_default(self, entry: Option<&RegistryValue>) -> Self::Output {
        match entry {
            Some(RegistryValue::Binary(bytes)) if bytes.len() == std::mem::size_of::<f64>() => {
                let mut buf = [0u8; 8];
                buf.copy_from_slice(bytes);
                f64::from_le_bytes(buf)
            }
            _ => self,
        }
    }
}

/// Pure-Rust equivalent of upstream `QVLCRegistry` (`modules/gui/qt/util/registry.hpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QVlcRegistry {
    root_key: HKey,
    store: RegistryStore,
}

/// C++-cased type alias matching upstream `QVLCRegistry`.
pub type QVLCRegistry = QVlcRegistry;

impl QVlcRegistry {
    /// Constructs a registry handle bound to `root_key` (`QVLCRegistry::QVLCRegistry(HKEY rootKey)`).
    pub fn new(root_key: HKey) -> Self {
        Self::with_store(root_key, RegistryStore::new())
    }

    /// Constructs a registry handle bound to `root_key` backed by the provided [`RegistryStore`].
    pub fn with_store(root_key: HKey, mut store: RegistryStore) -> Self {
        store.roots.entry(root_key).or_default();
        Self { root_key, store }
    }

    /// Returns the root `HKey` bound to this handle (`m_RootKey`).
    pub const fn root_key(&self) -> HKey {
        self.root_key
    }

    /// Borrows the underlying [`RegistryStore`].
    pub fn store(&self) -> &RegistryStore {
        &self.store
    }

    /// Consumes this handle and returns its [`RegistryStore`].
    pub fn into_store(self) -> RegistryStore {
        self.store
    }

    fn get_or_create_key_mut(&mut self, path: &str) -> &mut RegistryKeyNode {
        let mut node = self.store.roots.entry(self.root_key).or_default();
        for seg in normalize_segments(path) {
            node = node.subkeys.entry(seg).or_default();
        }
        node
    }

    fn get_key(&self, path: &str) -> Option<&RegistryKeyNode> {
        let mut node = self.store.roots.get(&self.root_key)?;
        for seg in normalize_segments(path) {
            node = node.subkeys.get(&seg)?;
        }
        Some(node)
    }

    fn get_key_mut(&mut self, path: &str) -> Option<&mut RegistryKeyNode> {
        let mut node = self.store.roots.get_mut(&self.root_key)?;
        for seg in normalize_segments(path) {
            node = node.subkeys.get_mut(&seg)?;
        }
        Some(node)
    }

    /// Writes a typed value (`i32`, `&str`, `String`, or `f64`) to `path` / `value_name`.
    pub fn write_registry<V: RegistryWritable>(
        &mut self,
        path: &str,
        value_name: &str,
        value: V,
    ) {
        let key_node = self.get_or_create_key_mut(path);
        key_node
            .values
            .insert(normalize_name(value_name), value.into_registry_value());
    }

    /// Writes an integer (`REG_DWORD`) value (`WriteRegistry(const char*, const char*, int)`).
    pub fn write_int(&mut self, path: &str, value_name: &str, value: i32) {
        self.write_registry(path, value_name, value);
    }

    /// Writes a string (`REG_SZ`) value (`WriteRegistry(const char*, const char*, const char*)`).
    pub fn write_str(&mut self, path: &str, value_name: &str, value: &str) {
        self.write_registry(path, value_name, value);
    }

    /// Writes a floating-point (`REG_BINARY` 8-byte `f64`) value (`WriteRegistry(const char*, const char*, double)`).
    pub fn write_f64(&mut self, path: &str, value_name: &str, value: f64) {
        self.write_registry(path, value_name, value);
    }

    /// Reads a typed value from `path` / `value_name`, returning `default_value` if missing or mismatched.
    pub fn read_registry<V: RegistryReadable>(
        &self,
        path: &str,
        value_name: &str,
        default_value: V,
    ) -> V::Output {
        let entry = self
            .get_key(path)
            .and_then(|node| node.values.get(&normalize_name(value_name)));
        default_value.read_or_default(entry)
    }

    /// Reads an integer (`REG_DWORD`) value (`ReadRegistry(const char*, const char*, int)`).
    pub fn read_int(&self, path: &str, value_name: &str, default_value: i32) -> i32 {
        self.read_registry(path, value_name, default_value)
    }

    /// Reads a string (`REG_SZ`) value (`ReadRegistry(const char*, const char*, const char*)`).
    pub fn read_str(&self, path: &str, value_name: &str, default_value: &str) -> String {
        self.read_registry(path, value_name, default_value)
    }

    /// Reads a floating-point (`REG_BINARY` 8-byte `f64`) value (`ReadRegistry(const char*, const char*, double)`).
    pub fn read_f64(&self, path: &str, value_name: &str, default_value: f64) -> f64 {
        self.read_registry(path, value_name, default_value)
    }

    /// Returns `true` if the key at `path` exists under `root_key` (`RegistryKeyExists`).
    pub fn registry_key_exists(&self, path: &str) -> bool {
        self.get_key(path).is_some()
    }

    /// Returns `true` if `value_name` exists under `path` (`RegistryValueExists`).
    pub fn registry_value_exists(&self, path: &str, value_name: &str) -> bool {
        self.get_key(path)
            .is_some_and(|node| node.values.contains_key(&normalize_name(value_name)))
    }

    /// Deletes `value_name` from `path` (`DeleteValue`).
    ///
    /// Returns [`REGISTRY_ERROR_SUCCESS`] (`0`) on success or a Win32 error code on failure.
    pub fn delete_value(&mut self, path: &str, value_name: &str) -> i32 {
        let Some(node) = self.get_key_mut(path) else {
            return REGISTRY_ERROR_FILE_NOT_FOUND;
        };
        if node.values.remove(&normalize_name(value_name)).is_some() {
            REGISTRY_ERROR_SUCCESS
        } else {
            REGISTRY_ERROR_FILE_NOT_FOUND
        }
    }

    /// Deletes subkey `key_name` under `path` (`DeleteKey`).
    ///
    /// Matches Win32 `RegDeleteKeyA` semantics: deletes values within the target subkey,
    /// but refuses with [`REGISTRY_ERROR_ACCESS_DENIED`] if the subkey itself still has child subkeys.
    pub fn delete_key(&mut self, path: &str, key_name: &str) -> i64 {
        let segments = normalize_segments(key_name);
        if segments.is_empty() {
            return i64::from(REGISTRY_ERROR_INVALID_PARAMETER);
        }

        let Some(mut parent) = self.get_key_mut(path) else {
            return i64::from(REGISTRY_ERROR_FILE_NOT_FOUND);
        };

        for seg in &segments[..segments.len() - 1] {
            let Some(next) = parent.subkeys.get_mut(seg) else {
                return i64::from(REGISTRY_ERROR_FILE_NOT_FOUND);
            };
            parent = next;
        }

        let leaf = &segments[segments.len() - 1];
        match parent.subkeys.get(leaf) {
            None => i64::from(REGISTRY_ERROR_FILE_NOT_FOUND),
            Some(target) if !target.subkeys.is_empty() => i64::from(REGISTRY_ERROR_ACCESS_DENIED),
            Some(_) => {
                parent.subkeys.remove(leaf);
                i64::from(REGISTRY_ERROR_SUCCESS)
            }
        }
    }

    /// Converts a Win32 registry status code returned by `delete_value` / `delete_key` into `VlcResult<()>`.
    pub fn status_to_result(code: i64) -> VlcResult<()> {
        match code as i32 {
            REGISTRY_ERROR_SUCCESS => Ok(()),
            REGISTRY_ERROR_FILE_NOT_FOUND => Err(VlcError::NotFound("registry key or value".into())),
            REGISTRY_ERROR_ACCESS_DENIED => Err(VlcError::Generic("registry access denied".into())),
            REGISTRY_ERROR_INVALID_PARAMETER => {
                Err(VlcError::InvalidArg("invalid registry key name".into()))
            }
            other => Err(VlcError::Io(format!("registry error code {other}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_and_read_typed_values_with_case_insensitivity() {
        let mut reg = QVLCRegistry::new(HKEY_CURRENT_USER);
        let path = r"Software\VideoLAN\VLC";

        reg.write_int(path, "Volume", 75);
        reg.write_str(path, "SkinPath", r"C:\vlc\default.vlt");
        reg.write_f64(path, "PlaybackRate", 1.25);

        assert!(reg.registry_key_exists(r"software\videolan\vlc"));
        assert!(reg.registry_value_exists(r"SOFTWARE\VideoLAN\VLC", "volume"));
        assert_eq!(reg.read_int(r"software\videolan\vlc", "VOLUME", -1), 75);
        assert_eq!(
            reg.read_str(path, "skinpath", "fallback"),
            r"C:\vlc\default.vlt"
        );
        assert!((reg.read_f64(path, "playbackrate", 1.0) - 1.25).abs() < f64::EPSILON);
    }

    #[test]
    fn type_mismatch_and_missing_keys_return_defaults() {
        let mut reg = QVlcRegistry::new(HKEY_LOCAL_MACHINE);
        let path = r"Software\VideoLAN\Prefs";

        reg.write_registry(path, "Port", 8080_i32);
        reg.write_registry(path, "Host", "127.0.0.1");

        // Type mismatch must preserve the caller's default, matching upstream registry.cpp.
        assert_eq!(reg.read_str(path, "Port", "default_str"), "default_str");
        assert_eq!(reg.read_int(path, "Host", 99), 99);
        assert!((reg.read_f64(path, "Port", 2.5) - 2.5).abs() < f64::EPSILON);

        // Missing key/value returns defaults and existence checks return false.
        assert!(!reg.registry_key_exists(r"Software\Missing"));
        assert!(!reg.registry_value_exists(path, "NonExistent"));
        assert_eq!(reg.read_int(r"Software\Missing", "Key", 42), 42);
    }

    #[test]
    fn delete_value_and_non_recursive_delete_key_semantics() {
        let mut reg = QVlcRegistry::new(HKEY_CURRENT_USER);
        reg.write_int(r"Software\VideoLAN\VLC\Recent", "Count", 3);
        reg.write_str(r"Software\VideoLAN\VLC", "Version", "4.0");

        // Deleting a parent key that still has a child subkey fails with ERROR_ACCESS_DENIED.
        assert_eq!(
            reg.delete_key(r"Software\VideoLAN", "VLC"),
            i64::from(REGISTRY_ERROR_ACCESS_DENIED)
        );
        assert!(reg.registry_key_exists(r"Software\VideoLAN\VLC"));

        // Deleting the value succeeds, second delete reports ERROR_FILE_NOT_FOUND.
        assert_eq!(
            reg.delete_value(r"Software\VideoLAN\VLC", "Version"),
            REGISTRY_ERROR_SUCCESS
        );
        assert_eq!(
            reg.delete_value(r"Software\VideoLAN\VLC", "Version"),
            REGISTRY_ERROR_FILE_NOT_FOUND
        );

        // Deleting the leaf subkey first, then its parent, succeeds.
        assert_eq!(
            reg.delete_key(r"Software\VideoLAN\VLC", "Recent"),
            i64::from(REGISTRY_ERROR_SUCCESS)
        );
        assert_eq!(
            reg.delete_key(r"Software\VideoLAN", "VLC"),
            i64::from(REGISTRY_ERROR_SUCCESS)
        );
        assert!(!reg.registry_key_exists(r"Software\VideoLAN\VLC"));
        assert!(QVlcRegistry::status_to_result(0).is_ok());
        assert!(QVlcRegistry::status_to_result(i64::from(REGISTRY_ERROR_FILE_NOT_FOUND)).is_err());
    }
}
