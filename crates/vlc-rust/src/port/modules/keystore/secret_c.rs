//! libsecret keystore module (`modules/keystore/secret.c`).
//!
//! Pure-Rust port of `videolan/vlc` `modules/keystore/secret.c`.
//!
//! Original upstream notice:
//! Copyright © 2015-2016 VLC authors, VideoLAN and VideoLabs
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use crate::prelude::*;

/// Upstream VLC module metadata for `modules/keystore/secret.c`.
pub const MODULE_SHORTNAME: &str = "libsecret keystore";
pub const MODULE_DESCRIPTION: &str = "Secrets are stored via libsecret";
pub const MODULE_CAPABILITY: &str = "keystore";
pub const MODULE_SCORE: i32 = 100;
pub const MODULE_CANNOT_UNLOAD: bool = true;

/// VLC keystore creator identifier (`VLC_KEYSTORE_NAME` in `vlc_keystore.h`).
pub const VLC_KEYSTORE_NAME: &str = "libVLC";

/// Attribute key marking items created by VLC (`.created_by`).
pub const KEYSTORE_CREATED_BY_ATTR: &str = ".created_by";

/// D-Bus well-known name for the Secret Service API.
pub const SECRET_SERVICE_BUS_NAME: &str = "org.freedesktop.secrets";

/// MIME content type used when storing secrets (`"text/plain"`).
pub const SECRET_CONTENT_TYPE: &str = "text/plain";

/// Default collection alias (`SECRET_COLLECTION_DEFAULT`).
pub const SECRET_COLLECTION_DEFAULT: &str = "default";

/// Flag matching `SECRET_SERVICE_NONE`.
pub const SECRET_SERVICE_NONE: u32 = 0;

/// Search flags matching `SECRET_SEARCH_*` in libsecret.
pub const SECRET_SEARCH_NONE: u32 = 0;
pub const SECRET_SEARCH_ALL: u32 = 1 << 1;
pub const SECRET_SEARCH_UNLOCK: u32 = 1 << 2;
pub const SECRET_SEARCH_LOAD_SECRETS: u32 = 1 << 3;

/// Number of keystore lookup keys (`KEY_MAX` in `vlc_keystore.h`).
pub const KEY_MAX: usize = 8;

/// Ordered key names matching `ppsz_keys` in `modules/keystore/secret.c`.
pub const PPSZ_KEYS: [&str; KEY_MAX] = [
    "protocol",
    "user",
    "server",
    "path",
    "port",
    "realm",
    "authtype",
    "scope",
];

/// Keystore attribute indices (`enum vlc_keystore_key`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(usize)]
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
    /// Returns the attribute string corresponding to this key.
    pub const fn as_str(self) -> &'static str {
        PPSZ_KEYS[self as usize]
    }

    /// Returns the array index (`0..KEY_MAX`) for this key.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Converts an index (`0..KEY_MAX`) to a `KeystoreKey`.
    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::Protocol),
            1 => Some(Self::User),
            2 => Some(Self::Server),
            3 => Some(Self::Path),
            4 => Some(Self::Port),
            5 => Some(Self::Realm),
            6 => Some(Self::Authtype),
            7 => Some(Self::Scope),
            _ => None,
        }
    }

    /// Parses a keystore attribute name (`str2key`).
    pub fn from_name(key: &str) -> Option<Self> {
        PPSZ_KEYS
            .iter()
            .position(|&k| k == key)
            .and_then(Self::from_index)
    }
}

/// Maps an attribute name to its `KeystoreKey` index, or `-1` if unknown
/// (mirrors upstream `str2key`).
pub fn str2key(key: &str) -> i32 {
    match KeystoreKey::from_name(key) {
        Some(k) => k.index() as i32,
        None => -1,
    }
}

/// Keystore entry returned by `find` (`vlc_keystore_entry`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeystoreEntry {
    pub values: [Option<String>; KEY_MAX],
    pub secret: Vec<u8>,
}

impl KeystoreEntry {
    /// Creates an empty keystore entry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Copies a secret payload into the entry (`vlc_keystore_entry_set_secret`).
    pub fn set_secret(&mut self, secret: &[u8]) {
        self.secret.clear();
        self.secret.extend_from_slice(secret);
    }

    /// Clears all attribute values and zeroes/clears the secret (`vlc_keystore_release_entry`).
    pub fn release(&mut self) {
        for slot in &mut self.values {
            *slot = None;
        }
        self.secret.fill(0);
        self.secret.clear();
    }
}

/// Thread-safe cancellation handle mirroring `GCancellable` + `vlc_interrupt_register`.
#[derive(Debug, Clone, Default)]
pub struct Cancellable {
    cancelled: Arc<AtomicBool>,
}

impl Cancellable {
    /// Creates a new uncancelled `Cancellable`.
    pub fn new() -> Self {
        Self {
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Signals cancellation (`g_cancellable_cancel` / `cancellable_interrupted`).
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    /// Returns `true` if cancellation was requested.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

/// Converts a `[Option<&str>; KEY_MAX]` slice into a libsecret attribute map
/// (`values_to_ghashtable`).
pub fn values_to_attributes(values: &[Option<&str>; KEY_MAX]) -> HashMap<String, String> {
    let mut attrs = HashMap::new();
    for (i, val) in values.iter().enumerate() {
        if let Some(v) = val {
            attrs.insert(PPSZ_KEYS[i].to_string(), (*v).to_string());
        }
    }
    attrs
}

/// Converts an owned `[Option<String>; KEY_MAX]` array into a libsecret attribute map.
pub fn owned_values_to_attributes(values: &[Option<String>; KEY_MAX]) -> HashMap<String, String> {
    let mut attrs = HashMap::new();
    for (i, val) in values.iter().enumerate() {
        if let Some(v) = val {
            attrs.insert(PPSZ_KEYS[i].to_string(), v.clone());
        }
    }
    attrs
}

/// Inserts the VLC ownership attribute `.created_by = "libVLC"`
/// (`ghashtable_insert_vlc_id`).
pub fn insert_vlc_id(attrs: &mut HashMap<String, String>) {
    attrs.insert(
        KEYSTORE_CREATED_BY_ATTR.to_string(),
        VLC_KEYSTORE_NAME.to_string(),
    );
}

/// Converts a libsecret attribute map back into `[Option<String>; KEY_MAX]`,
/// ignoring unrecognized keys (`ghashtable_to_values` / `ghash_to_value`).
pub fn attributes_to_values(attrs: &HashMap<String, String>) -> [Option<String>; KEY_MAX] {
    let mut values: [Option<String>; KEY_MAX] = Default::default();
    for (k, v) in attrs {
        let idx = str2key(k);
        if idx >= 0 && (idx as usize) < KEY_MAX {
            values[idx as usize] = Some(v.clone());
        }
    }
    values
}

/// Stored secret payload with MIME content type (`SecretValue`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretValue {
    pub data: Vec<u8>,
    pub content_type: String,
}

impl SecretValue {
    /// Creates a new `SecretValue` (`secret_value_new`).
    pub fn new(data: Vec<u8>, content_type: impl Into<String>) -> Self {
        Self {
            data,
            content_type: content_type.into(),
        }
    }

    /// Returns the secret bytes (`secret_value_get`).
    pub fn as_bytes(&self) -> &[u8] {
        &self.data
    }
}

/// Secret item record (`SecretItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretItem {
    pub id: u64,
    pub label: String,
    pub collection: String,
    pub attributes: HashMap<String, String>,
    pub secret: SecretValue,
}

/// Pure-Rust abstraction over libsecret `SecretService` operations.
pub trait SecretServiceBackend {
    /// Stores a secret synchronously (`secret_service_store_sync`).
    fn store_sync(
        &mut self,
        collection: &str,
        attributes: &HashMap<String, String>,
        label: &str,
        value: &SecretValue,
        cancellable: Option<&Cancellable>,
    ) -> VlcResult<()>;

    /// Searches for matching secret items synchronously (`secret_service_search_sync`).
    fn search_sync(
        &mut self,
        attributes: &HashMap<String, String>,
        flags: u32,
        cancellable: Option<&Cancellable>,
    ) -> VlcResult<Vec<SecretItem>>;

    /// Deletes a secret item (`secret_item_delete`).
    fn delete_item(&mut self, item_id: u64, cancellable: Option<&Cancellable>) -> VlcResult<()>;

    /// Disconnects the service (`secret_service_disconnect`).
    fn disconnect(&mut self) {}
}

/// Self-contained in-memory `SecretServiceBackend` modeling libsecret item
/// storage, attribute-subset search, and deletion.
#[derive(Debug, Default)]
pub struct InMemorySecretService {
    next_id: u64,
    items: Vec<SecretItem>,
    disconnected: bool,
}

impl InMemorySecretService {
    /// Creates a new connected in-memory Secret Service.
    pub fn new() -> Self {
        Self {
            next_id: 1,
            items: Vec::new(),
            disconnected: false,
        }
    }

    /// Inserts a pre-existing item (useful for simulating non-VLC entries).
    pub fn seed_item(
        &mut self,
        collection: impl Into<String>,
        attributes: HashMap<String, String>,
        label: impl Into<String>,
        value: SecretValue,
    ) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.items.push(SecretItem {
            id,
            label: label.into(),
            collection: collection.into(),
            attributes,
            secret: value,
        });
        id
    }

    /// Returns all currently stored items.
    pub fn items(&self) -> &[SecretItem] {
        &self.items
    }

    /// Returns `true` if `disconnect()` was called.
    pub fn is_disconnected(&self) -> bool {
        self.disconnected
    }
}

impl SecretServiceBackend for InMemorySecretService {
    fn store_sync(
        &mut self,
        collection: &str,
        attributes: &HashMap<String, String>,
        label: &str,
        value: &SecretValue,
        cancellable: Option<&Cancellable>,
    ) -> VlcResult<()> {
        if self.disconnected {
            return Err(VlcError::Generic("secret service disconnected".into()));
        }
        if cancellable.is_some_and(Cancellable::is_cancelled) {
            return Err(VlcError::Generic("secret store cancelled".into()));
        }

        if let Some(existing) = self
            .items
            .iter_mut()
            .find(|item| item.collection == collection && item.attributes == *attributes)
        {
            existing.label = label.to_string();
            existing.secret = value.clone();
            return Ok(());
        }

        let id = self.next_id;
        self.next_id += 1;
        self.items.push(SecretItem {
            id,
            label: label.to_string(),
            collection: collection.to_string(),
            attributes: attributes.clone(),
            secret: value.clone(),
        });
        Ok(())
    }

    fn search_sync(
        &mut self,
        attributes: &HashMap<String, String>,
        _flags: u32,
        cancellable: Option<&Cancellable>,
    ) -> VlcResult<Vec<SecretItem>> {
        if self.disconnected {
            return Err(VlcError::Generic("secret service disconnected".into()));
        }
        if cancellable.is_some_and(Cancellable::is_cancelled) {
            return Err(VlcError::Generic("secret search cancelled".into()));
        }

        let matches = self
            .items
            .iter()
            .filter(|item| {
                attributes
                    .iter()
                    .all(|(k, v)| item.attributes.get(k) == Some(v))
            })
            .cloned()
            .collect();
        Ok(matches)
    }

    fn delete_item(&mut self, item_id: u64, cancellable: Option<&Cancellable>) -> VlcResult<()> {
        if self.disconnected {
            return Err(VlcError::Generic("secret service disconnected".into()));
        }
        if cancellable.is_some_and(Cancellable::is_cancelled) {
            return Err(VlcError::Generic("secret delete cancelled".into()));
        }

        let before = self.items.len();
        self.items.retain(|item| item.id != item_id);
        if self.items.len() == before {
            return Err(VlcError::NotFound(format!("secret item {item_id}")));
        }
        Ok(())
    }

    fn disconnect(&mut self) {
        self.disconnected = true;
    }
}

/// Watch state for D-Bus name availability (`struct secrets_watch_data`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SecretsWatchData {
    pub running: bool,
    pub quit: bool,
}

impl SecretsWatchData {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Callback invoked when `org.freedesktop.secrets` appears on D-Bus
/// (`dbus_appeared_cb`).
pub fn dbus_appeared_cb(watch_data: &mut SecretsWatchData) {
    watch_data.running = true;
    watch_data.quit = true;
}

/// Callback invoked when `org.freedesktop.secrets` vanishes from D-Bus
/// (`dbus_vanished_cb`).
pub fn dbus_vanished_cb(watch_data: &mut SecretsWatchData) {
    watch_data.quit = true;
}

/// Callback invoked when the watch loop is interrupted (`mainloop_interrupted`).
pub fn mainloop_interrupted(watch_data: &mut SecretsWatchData) {
    watch_data.quit = true;
}

/// Atomic cache for `check_service_running` (`static atomic_int cache_running`).
///
/// Encoding matches upstream: `0` = uncached, `1` = running, `-1` = unavailable.
#[derive(Debug, Default)]
pub struct ServiceCheckCache {
    state: AtomicI32,
}

impl ServiceCheckCache {
    pub const fn new() -> Self {
        Self {
            state: AtomicI32::new(0),
        }
    }

    /// Returns the raw cached state (`0`, `1`, or `-1`).
    pub fn raw_state(&self) -> i32 {
        self.state.load(Ordering::Relaxed)
    }

    /// Resets the cached probe result back to `0` (uncached).
    pub fn reset(&self) {
        self.state.store(0, Ordering::Relaxed);
    }

    /// Checks whether `org.freedesktop.secrets` is running, caching the result
    /// atomically (`check_service_running`).
    pub fn check_service_running_with<F>(&self, probe: F) -> VlcResult<()>
    where
        F: FnOnce(&mut SecretsWatchData),
    {
        let running = self.state.load(Ordering::Relaxed);
        if running != 0 {
            return if running == 1 {
                Ok(())
            } else {
                Err(VlcError::Generic(format!(
                    "{SECRET_SERVICE_BUS_NAME} service is not running (cached)"
                )))
            };
        }

        let mut watch_data = SecretsWatchData::new();
        probe(&mut watch_data);

        let cached_val = if watch_data.running { 1 } else { -1 };
        self.state.store(cached_val, Ordering::Relaxed);

        if watch_data.running {
            Ok(())
        } else {
            Err(VlcError::Generic(format!(
                "{SECRET_SERVICE_BUS_NAME} service is not running"
            )))
        }
    }
}

/// Process-wide cache mirroring `static atomic_int cache_running` in `secret.c`.
pub static SERVICE_RUNNING_CACHE: ServiceCheckCache = ServiceCheckCache::new();

/// Checks if the D-Bus Secret Service is running using [`SERVICE_RUNNING_CACHE`].
pub fn check_service_running<F>(probe: F) -> VlcResult<()>
where
    F: FnOnce(&mut SecretsWatchData),
{
    SERVICE_RUNNING_CACHE.check_service_running_with(probe)
}

/// Pure-Rust representation of the opened `libsecret` keystore (`vlc_keystore`).
#[derive(Debug)]
pub struct SecretKeystore<B: SecretServiceBackend> {
    service: Option<B>,
}

impl<B: SecretServiceBackend> SecretKeystore<B> {
    /// Opens the libsecret keystore (`Open`).
    ///
    /// When `force` is `false`, `cache` / `probe` is consulted first to avoid
    /// spawning a secret service daemon on non-supporting desktops.
    pub fn open<P, C>(
        force: bool,
        cache: &ServiceCheckCache,
        probe: P,
        connect: C,
    ) -> VlcResult<Self>
    where
        P: FnOnce(&mut SecretsWatchData),
        C: FnOnce(&Cancellable) -> VlcResult<B>,
    {
        if !force {
            cache.check_service_running_with(probe)?;
        }

        let cancellable = Cancellable::new();
        let service = connect(&cancellable)?;
        Ok(Self {
            service: Some(service),
        })
    }

    /// Wraps an already-connected backend directly.
    pub fn from_backend(service: B) -> Self {
        Self {
            service: Some(service),
        }
    }

    fn service_mut(&mut self) -> VlcResult<&mut B> {
        self.service
            .as_mut()
            .ok_or_else(|| VlcError::Generic("keystore is closed".into()))
    }

    /// Returns a shared reference to the underlying backend if open.
    pub fn backend(&self) -> Option<&B> {
        self.service.as_ref()
    }

    /// Stores a secret associated with `values` and `label` (`Store`).
    pub fn store(
        &mut self,
        values: &[Option<&str>; KEY_MAX],
        secret: &[u8],
        label: &str,
    ) -> VlcResult<()> {
        let mut attrs = values_to_attributes(values);
        insert_vlc_id(&mut attrs);

        let sv = SecretValue::new(secret.to_vec(), SECRET_CONTENT_TYPE);
        let cancellable = Cancellable::new();
        let ss = self.service_mut()?;
        ss.store_sync(
            SECRET_COLLECTION_DEFAULT,
            &attrs,
            label,
            &sv,
            Some(&cancellable),
        )
    }

    /// Searches for matching items (`items_search`).
    ///
    /// When `safe` is `true`, adds `.created_by = "libVLC"` so non-VLC entries
    /// are excluded (used by `remove`).
    pub fn items_search(
        &mut self,
        values: &[Option<&str>; KEY_MAX],
        safe: bool,
    ) -> VlcResult<Vec<SecretItem>> {
        let mut attrs = values_to_attributes(values);
        if safe {
            insert_vlc_id(&mut attrs);
        }

        let flags = SECRET_SEARCH_ALL | SECRET_SEARCH_UNLOCK | SECRET_SEARCH_LOAD_SECRETS;
        let cancellable = Cancellable::new();
        let ss = self.service_mut()?;
        ss.search_sync(&attrs, flags, Some(&cancellable))
    }

    /// Finds all keystore entries matching `values` (`Find`).
    pub fn find(&mut self, values: &[Option<&str>; KEY_MAX]) -> VlcResult<Vec<KeystoreEntry>> {
        let items = self.items_search(values, false)?;
        let mut entries = Vec::with_capacity(items.len());
        for item in items {
            let mut entry = KeystoreEntry::new();
            entry.values = attributes_to_values(&item.attributes);
            let secret_bytes = item.secret.as_bytes();
            if !secret_bytes.is_empty() {
                entry.set_secret(secret_bytes);
            }
            entries.push(entry);
        }
        Ok(entries)
    }

    /// Removes all VLC-created entries matching `values` and returns the
    /// number of deleted items (`Remove`).
    pub fn remove(&mut self, values: &[Option<&str>; KEY_MAX]) -> VlcResult<usize> {
        let items = self.items_search(values, true)?;
        let mut deleted = 0usize;
        let ss = self.service_mut()?;
        for item in items {
            ss.delete_item(item.id, None)?;
            deleted += 1;
        }
        Ok(deleted)
    }

    /// Closes the keystore and disconnects the backend (`Close`).
    pub fn close(&mut self) {
        if let Some(mut ss) = self.service.take() {
            ss.disconnect();
        }
    }
}

impl<B: SecretServiceBackend> Drop for SecretKeystore<B> {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_and_attribute_roundtrip() {
        assert_eq!(PPSZ_KEYS.len(), KEY_MAX);
        assert_eq!(str2key("protocol"), KeystoreKey::Protocol.index() as i32);
        assert_eq!(str2key("scope"), KeystoreKey::Scope.index() as i32);
        assert_eq!(str2key("unknown"), -1);

        let mut query: [Option<&str>; KEY_MAX] = Default::default();
        query[KeystoreKey::Protocol.index()] = Some("https");
        query[KeystoreKey::User.index()] = Some("alice");
        query[KeystoreKey::Server.index()] = Some("example.org");
        query[KeystoreKey::Port.index()] = Some("443");

        let mut attrs = values_to_attributes(&query);
        insert_vlc_id(&mut attrs);
        assert_eq!(
            attrs.get(KEYSTORE_CREATED_BY_ATTR).map(String::as_str),
            Some(VLC_KEYSTORE_NAME)
        );

        let recovered = attributes_to_values(&attrs);
        assert_eq!(recovered[KeystoreKey::Protocol.index()].as_deref(), Some("https"));
        assert_eq!(recovered[KeystoreKey::User.index()].as_deref(), Some("alice"));
        assert_eq!(recovered[KeystoreKey::Server.index()].as_deref(), Some("example.org"));
        assert_eq!(recovered[KeystoreKey::Port.index()].as_deref(), Some("443"));
        assert_eq!(recovered[KeystoreKey::Realm.index()], None);
    }

    #[test]
    fn store_find_and_safe_remove_preserve_foreign_entries() {
        let mut backend = InMemorySecretService::new();

        let mut foreign_attrs = HashMap::new();
        foreign_attrs.insert("protocol".to_string(), "https".to_string());
        foreign_attrs.insert("server".to_string(), "media.local".to_string());
        foreign_attrs.insert("user".to_string(), "bob".to_string());
        foreign_attrs.insert(KEYSTORE_CREATED_BY_ATTR.to_string(), "firefox".to_string());
        backend.seed_item(
            SECRET_COLLECTION_DEFAULT,
            foreign_attrs,
            "Foreign secret",
            SecretValue::new(b"foreign-pass".to_vec(), SECRET_CONTENT_TYPE),
        );

        let mut ks = SecretKeystore::from_backend(backend);

        let mut vlc_vals: [Option<&str>; KEY_MAX] = Default::default();
        vlc_vals[KeystoreKey::Protocol.index()] = Some("https");
        vlc_vals[KeystoreKey::Server.index()] = Some("media.local");
        vlc_vals[KeystoreKey::User.index()] = Some("alice");
        ks.store(&vlc_vals, b"s3cr3t", "VLC media.local")
            .expect("store should succeed");

        let mut search_server: [Option<&str>; KEY_MAX] = Default::default();
        search_server[KeystoreKey::Protocol.index()] = Some("https");
        search_server[KeystoreKey::Server.index()] = Some("media.local");

        // Find searches with safe=false so it returns both foreign and VLC entries.
        let found = ks.find(&search_server).expect("find should succeed");
        assert_eq!(found.len(), 2);

        // Remove searches with safe=true so only VLC-created items are deleted.
        let removed = ks.remove(&search_server).expect("remove should succeed");
        assert_eq!(removed, 1);

        let remaining = ks.find(&search_server).expect("find after remove");
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].values[KeystoreKey::User.index()].as_deref(), Some("bob"));
        assert_eq!(remaining[0].secret, b"foreign-pass");

        ks.close();
        assert!(ks.backend().is_none());
    }

    #[test]
    fn service_running_cache_and_force_open() {
        let cache = ServiceCheckCache::new();
        assert_eq!(cache.raw_state(), 0);

        let mut probe_calls = 0usize;
        let err = SecretKeystore::open(
            false,
            &cache,
            |watch| {
                probe_calls += 1;
                dbus_vanished_cb(watch);
            },
            |_canc| Ok(InMemorySecretService::new()),
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert_eq!(cache.raw_state(), -1);
        assert_eq!(probe_calls, 1);

        // Subsequent non-forced open hits the negative cache without invoking probe.
        let err2 = SecretKeystore::open(
            false,
            &cache,
            |watch| {
                probe_calls += 1;
                dbus_appeared_cb(watch);
            },
            |_canc| Ok(InMemorySecretService::new()),
        )
        .unwrap_err();
        assert!(matches!(err2, VlcError::Generic(_)));
        assert_eq!(probe_calls, 1);

        // Forced open bypasses check_service_running().
        let forced = SecretKeystore::open(
            true,
            &cache,
            |_| unreachable!("probe must be skipped when force=true"),
            |_canc| Ok(InMemorySecretService::new()),
        )
        .expect("forced open should succeed");
        drop(forced);

        // After reset, an appeared callback caches 1 (running).
        cache.reset();
        let opened = SecretKeystore::open(
            false,
            &cache,
            |watch| dbus_appeared_cb(watch),
            |_canc| Ok(InMemorySecretService::new()),
        )
        .expect("open should succeed when service appeared");
        assert_eq!(cache.raw_state(), 1);
        drop(opened);
    }

    #[test]
    fn cancellable_aborts_backend_operations() {
        let mut backend = InMemorySecretService::new();
        let canc = Cancellable::new();
        canc.cancel();

        let attrs = HashMap::new();
        let sv = SecretValue::new(b"pw".to_vec(), SECRET_CONTENT_TYPE);
        assert!(matches!(
            backend.store_sync(SECRET_COLLECTION_DEFAULT, &attrs, "lbl", &sv, Some(&canc)),
            Err(VlcError::Generic(_))
        ));
        assert!(matches!(
            backend.search_sync(&attrs, SECRET_SEARCH_ALL, Some(&canc)),
            Err(VlcError::Generic(_))
        ));

        let mut watch = SecretsWatchData::new();
        mainloop_interrupted(&mut watch);
        assert!(watch.quit);
        assert!(!watch.running);
    }
}
