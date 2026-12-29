//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/SharedResources.hpp`.
//!
//! Copyright © 2019 VideoLabs, VideoLAN and VLC Authors
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published
//! by the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::collections::{HashMap, VecDeque};
use std::fmt;

use crate::prelude::*;

/// Maximum number of keys retained in [`Keyring`] (`Keyring::MAX_KEYS = 50`).
pub const KEYRING_MAX_KEYS: usize = 50;

/// Configuration context replacing `vlc_object_t *` parameters for adaptive shared resources.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AdaptiveObjectConfig {
    /// Mirrors `var_InheritBool(obj, "adaptive-use-access")`.
    /// When `true`, only stream-URL access factories are registered instead of LibVLC HTTP.
    pub adaptive_use_access: bool,
    /// Optional metadata associated with the demuxer object.
    pub meta: VlcMeta,
}

impl AdaptiveObjectConfig {
    pub fn new(adaptive_use_access: bool) -> Self {
        Self {
            adaptive_use_access,
            meta: VlcMeta::new(),
        }
    }
}

/// Connection factory descriptors registered on [`HttpConnectionManager`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectionFactoryKind {
    LibVlcHttp,
    StreamUrl,
    Custom(String),
}

/// Stored HTTP cookie entry in [`AuthStorage`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CookieEntry {
    pub value: String,
    pub secure: bool,
}

/// Self-contained HTTP cookie/authentication jar (`adaptive::http::AuthStorage`).
#[derive(Debug, Clone, Default)]
pub struct AuthStorage {
    cookies: HashMap<String, CookieEntry>,
}

impl AuthStorage {
    pub fn new() -> Self {
        Self::default()
    }

    /// Stores or replaces a cookie associated with `origin_or_domain`.
    pub fn add_cookie(
        &mut self,
        origin_or_domain: impl Into<String>,
        cookie: impl Into<String>,
        secure: bool,
    ) {
        self.cookies.insert(
            origin_or_domain.into().to_ascii_lowercase(),
            CookieEntry {
                value: cookie.into(),
                secure,
            },
        );
    }

    /// Retrieves a stored cookie for `origin_or_domain`.
    /// Secure cookies are only returned when `is_secure_request` is `true`.
    pub fn get_cookie(&self, origin_or_domain: &str, is_secure_request: bool) -> Option<&str> {
        let key = origin_or_domain.to_ascii_lowercase();
        self.cookies.get(&key).and_then(|entry| {
            if entry.secure && !is_secure_request {
                None
            } else {
                Some(entry.value.as_str())
            }
        })
    }

    pub fn len(&self) -> usize {
        self.cookies.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cookies.is_empty()
    }

    pub fn clear(&mut self) {
        self.cookies.clear();
    }
}

/// Raw key bytes stored in [`Keyring`] (`adaptive::encryption::KeyringKey`).
pub type KeyringKey = Vec<u8>;

/// LRU encryption key cache (`adaptive::encryption::Keyring`).
#[derive(Debug, Clone)]
pub struct Keyring {
    max_keys: usize,
    keys: HashMap<String, KeyringKey>,
    lru: VecDeque<String>,
}

impl Default for Keyring {
    fn default() -> Self {
        Self::new()
    }
}

impl Keyring {
    pub fn new() -> Self {
        Self::with_capacity(KEYRING_MAX_KEYS)
    }

    pub fn with_capacity(max_keys: usize) -> Self {
        Self {
            max_keys: max_keys.max(1),
            keys: HashMap::new(),
            lru: VecDeque::new(),
        }
    }

    /// Inserts or updates a key for `uri`, evicting the least-recently-used key if full.
    pub fn insert_key(&mut self, uri: impl Into<String>, key: KeyringKey) {
        let uri = uri.into();
        if self.keys.contains_key(&uri) {
            self.keys.insert(uri.clone(), key);
            self.touch_lru(&uri);
            return;
        }
        while self.keys.len() >= self.max_keys {
            if let Some(evicted) = self.lru.pop_back() {
                self.keys.remove(&evicted);
            } else {
                break;
            }
        }
        self.lru.push_front(uri.clone());
        self.keys.insert(uri, key);
    }

    /// Fetches a key by `uri` and promotes it to the front of the LRU queue.
    pub fn get_key(&mut self, uri: &str) -> Option<&[u8]> {
        if !self.keys.contains_key(uri) {
            return None;
        }
        self.touch_lru(uri);
        self.keys.get(uri).map(Vec::as_slice)
    }

    pub fn len(&self) -> usize {
        self.keys.len()
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    fn touch_lru(&mut self, uri: &str) {
        if let Some(pos) = self.lru.iter().position(|existing| existing == uri) {
            self.lru.remove(pos);
        }
        self.lru.push_front(uri.to_owned());
    }
}

/// Download throughput observation recorded by [`AbstractConnectionManager`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadRateSample {
    pub id: String,
    pub bytes: usize,
    pub duration: VlcTick,
    pub latency: VlcTick,
}

/// Connection manager abstraction (`adaptive::http::AbstractConnectionManager`).
pub trait AbstractConnectionManager: fmt::Debug {
    fn close_all_connections(&mut self);
    fn local_connections_allowed(&self) -> bool;
    fn set_local_connections_allowed(&mut self);
    fn add_factory(&mut self, factory: ConnectionFactoryKind);
    fn factories(&self) -> &[ConnectionFactoryKind];
    fn update_download_rate(
        &mut self,
        id: &str,
        bytes: usize,
        duration: VlcTick,
        latency: VlcTick,
    ) -> VlcResult<()>;
    fn active_connection_count(&self) -> usize;
}

/// Default HTTP connection manager (`adaptive::http::HTTPConnectionManager`).
#[derive(Debug, Clone, Default)]
pub struct HttpConnectionManager {
    factories: Vec<ConnectionFactoryKind>,
    local_allowed: bool,
    active_connections: usize,
    last_rate_sample: Option<DownloadRateSample>,
}

impl HttpConnectionManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn open_connection(&mut self) -> VlcResult<()> {
        if self.factories.is_empty() {
            return Err(VlcError::Unsupported(
                "no connection factories registered".to_owned(),
            ));
        }
        self.active_connections = self.active_connections.saturating_add(1);
        Ok(())
    }

    pub fn last_rate_sample(&self) -> Option<&DownloadRateSample> {
        self.last_rate_sample.as_ref()
    }
}

impl AbstractConnectionManager for HttpConnectionManager {
    fn close_all_connections(&mut self) {
        self.active_connections = 0;
    }

    fn local_connections_allowed(&self) -> bool {
        self.local_allowed
    }

    fn set_local_connections_allowed(&mut self) {
        self.local_allowed = true;
    }

    fn add_factory(&mut self, factory: ConnectionFactoryKind) {
        self.factories.push(factory);
    }

    fn factories(&self) -> &[ConnectionFactoryKind] {
        &self.factories
    }

    fn update_download_rate(
        &mut self,
        id: &str,
        bytes: usize,
        duration: VlcTick,
        latency: VlcTick,
    ) -> VlcResult<()> {
        if duration == VLC_TICK_INVALID || duration < 0 {
            return Err(VlcError::InvalidArg(
                "download duration must be a positive tick count".to_owned(),
            ));
        }
        self.last_rate_sample = Some(DownloadRateSample {
            id: id.to_owned(),
            bytes,
            duration,
            latency,
        });
        Ok(())
    }

    fn active_connection_count(&self) -> usize {
        self.active_connections
    }
}

/// Shared resources container for adaptive streaming (`adaptive::SharedResources`).
///
/// Owns the HTTP [`AuthStorage`], encryption [`Keyring`], and [`AbstractConnectionManager`]
/// used across adaptive demuxer threads and chunk sources.
#[derive(Debug)]
pub struct SharedResources {
    auth_storage: AuthStorage,
    encryption_keyring: Keyring,
    conn_manager: Box<dyn AbstractConnectionManager>,
}

impl SharedResources {
    /// Constructs a `SharedResources` instance taking ownership of all three components.
    pub fn new(
        auth_storage: AuthStorage,
        encryption_keyring: Keyring,
        conn_manager: Box<dyn AbstractConnectionManager>,
    ) -> Self {
        Self {
            auth_storage,
            encryption_keyring,
            conn_manager,
        }
    }

    /// Returns an immutable reference to [`AuthStorage`] (`SharedResources::getAuthStorage`).
    pub fn get_auth_storage(&self) -> &AuthStorage {
        &self.auth_storage
    }

    /// Returns a mutable reference to [`AuthStorage`].
    pub fn get_auth_storage_mut(&mut self) -> &mut AuthStorage {
        &mut self.auth_storage
    }

    /// Returns an immutable reference to [`Keyring`] (`SharedResources::getKeyring`).
    pub fn get_keyring(&self) -> &Keyring {
        &self.encryption_keyring
    }

    /// Returns a mutable reference to [`Keyring`].
    pub fn get_keyring_mut(&mut self) -> &mut Keyring {
        &mut self.encryption_keyring
    }

    /// Returns an immutable reference to [`AbstractConnectionManager`]
    /// (`SharedResources::getConnManager`).
    pub fn get_conn_manager(&self) -> &dyn AbstractConnectionManager {
        self.conn_manager.as_ref()
    }

    /// Returns a mutable reference to [`AbstractConnectionManager`].
    pub fn get_conn_manager_mut(&mut self) -> &mut dyn AbstractConnectionManager {
        self.conn_manager.as_mut()
    }

    /// Creates a default `SharedResources` bundle (`SharedResources::createDefault`).
    ///
    /// Registers `LibVlcHttp` unless `obj.adaptive_use_access` is set, always registers
    /// `StreamUrl`, and enables local connections when `playlist_url` is not `http`/`https`.
    pub fn create_default(obj: &AdaptiveObjectConfig, playlist_url: &str) -> Self {
        let auth = AuthStorage::new();
        let keyring = Keyring::new();
        let mut manager = HttpConnectionManager::new();
        if !obj.adaptive_use_access {
            manager.add_factory(ConnectionFactoryKind::LibVlcHttp);
        }
        manager.add_factory(ConnectionFactoryKind::StreamUrl);
        if is_local_playlist_url(playlist_url) {
            manager.set_local_connections_allowed();
        }
        Self::new(auth, keyring, Box::new(manager))
    }
}

/// Returns `true` when `uri` does not use the `http` or `https` URI scheme,
/// matching `ConnectionParams::isLocal()`.
pub fn is_local_playlist_url(uri: &str) -> bool {
    let trimmed = uri.trim();
    match trimmed.split_once("://") {
        Some((scheme, _)) => {
            // Distinguish Windows drive paths like `C:\...` from URI schemes,
            // though neither is `http`/`https`.
            let lower = scheme.to_ascii_lowercase();
            lower != "http" && lower != "https"
        }
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_default_respects_adaptive_use_access_and_http_scheme() {
        let default_cfg = AdaptiveObjectConfig::new(false);
        let res = SharedResources::create_default(&default_cfg, "https://cdn.example.com/live.mpd");
        assert_eq!(
            res.get_conn_manager().factories(),
            &[
                ConnectionFactoryKind::LibVlcHttp,
                ConnectionFactoryKind::StreamUrl,
            ]
        );
        assert!(!res.get_conn_manager().local_connections_allowed());

        let access_only_cfg = AdaptiveObjectConfig::new(true);
        let res_access =
            SharedResources::create_default(&access_only_cfg, "HTTP://cdn.example.com/live.m3u8");
        assert_eq!(
            res_access.get_conn_manager().factories(),
            &[ConnectionFactoryKind::StreamUrl]
        );
        assert!(!res_access.get_conn_manager().local_connections_allowed());
    }

    #[test]
    fn create_default_allows_local_playlists() {
        let cfg = AdaptiveObjectConfig::default();
        for local in [
            "file:///tmp/manifest.mpd",
            "/var/media/playlist.m3u8",
            "C:\\media\\stream.mpd",
        ] {
            let res = SharedResources::create_default(&cfg, local);
            assert!(
                res.get_conn_manager().local_connections_allowed(),
                "expected local connections allowed for {local}"
            );
        }
    }

    #[test]
    fn auth_storage_and_keyring_lru_behave_deterministically() {
        let cfg = AdaptiveObjectConfig::default();
        let mut res = SharedResources::create_default(&cfg, "https://example.com/master.m3u8");

        res.get_auth_storage_mut()
            .add_cookie("example.com", "sid=abc123", true);
        assert_eq!(
            res.get_auth_storage().get_cookie("EXAMPLE.COM", false),
            None
        );
        assert_eq!(
            res.get_auth_storage().get_cookie("EXAMPLE.COM", true),
            Some("sid=abc123")
        );

        let keyring = res.get_keyring_mut();
        for idx in 0..=KEYRING_MAX_KEYS {
            if idx == KEYRING_MAX_KEYS {
                // Touch key-0 before key-50 forces eviction so key-1 becomes the oldest.
                assert_eq!(keyring.get_key("https://keys/0"), Some(&[0u8; 16][..]));
            }
            keyring.insert_key(format!("https://keys/{idx}"), vec![idx as u8; 16]);
        }
        assert_eq!(keyring.len(), KEYRING_MAX_KEYS);
        assert_eq!(keyring.get_key("https://keys/0"), Some(&[0u8; 16][..]));
        assert_eq!(keyring.get_key("https://keys/1"), None);
    }

    #[test]
    fn connection_manager_rate_updates_and_close_all() {
        let mut manager = HttpConnectionManager::new();
        assert!(manager.open_connection().is_err());

        manager.add_factory(ConnectionFactoryKind::LibVlcHttp);
        manager.open_connection().expect("factory registered");
        assert_eq!(manager.active_connection_count(), 1);

        let mut res = SharedResources::new(
            AuthStorage::new(),
            Keyring::new(),
            Box::new(manager),
        );

        assert!(res
            .get_conn_manager_mut()
            .update_download_rate("seg-1", 4096, VLC_TICK_INVALID, 0)
            .is_err());

        res.get_conn_manager_mut()
            .update_download_rate("seg-1", 65_536, vlc_tick_from_ms(250), vlc_tick_from_ms(12))
            .expect("valid tick duration");

        res.get_conn_manager_mut().close_all_connections();
        assert_eq!(res.get_conn_manager().active_connection_count(), 0);
    }
}
