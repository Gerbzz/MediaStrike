//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/SharedResources.cpp`
//! (and its companion declarations in `SharedResources.hpp`).
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/SharedResources.cpp`
//! - Copyright © 2019 VideoLabs, VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::{HashMap, VecDeque};
use std::fmt;

use crate::prelude::*;

/// VLC configuration variable controlling whether adaptive streaming restricts
/// HTTP access to the regular access backend (`"adaptive-use-access"`).
pub const ADAPTIVE_USE_ACCESS_VAR: &str = "adaptive-use-access";

/// Maximum number of cached decryption keys held by [`Keyring`] (`Keyring::MAX_KEYS`).
pub const KEYRING_MAX_KEYS: usize = 50;

/// Minimal configuration/object container mirroring `vlc_object_t` variable inheritance
/// needed by [`SharedResources::create_default`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AdaptiveObjectConfig {
    vars: HashMap<String, VlcValue>,
}

impl AdaptiveObjectConfig {
    /// Creates an empty object configuration with default variable values.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a configuration with [`ADAPTIVE_USE_ACCESS_VAR`] set to `use_access`.
    pub fn with_adaptive_use_access(use_access: bool) -> Self {
        let mut cfg = Self::new();
        cfg.set_var(ADAPTIVE_USE_ACCESS_VAR, VlcValue::Bool(use_access));
        cfg
    }

    /// Sets a named variable on the configuration object.
    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    /// Reads a boolean variable (`var_InheritBool`), defaulting to `false` when unset.
    pub fn var_inherit_bool(&self, name: &str) -> bool {
        match self.vars.get(name) {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(i)) => *i != 0,
            _ => false,
        }
    }
}

/// Parsed connection parameters mirroring `adaptive::http::ConnectionParams`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionParams {
    uri: String,
    scheme: String,
    hostname: String,
    path: String,
    port: u16,
    use_access: bool,
}

impl ConnectionParams {
    /// Parses a playlist or media URL into scheme, hostname, port, and path.
    pub fn new(uri: impl Into<String>) -> Self {
        let uri = uri.into();
        let mut params = Self {
            uri,
            scheme: String::new(),
            hostname: String::new(),
            path: String::new(),
            port: 80,
            use_access: false,
        };
        params.parse();
        params
    }

    /// Returns the original URI string.
    pub fn url(&self) -> &str {
        &self.uri
    }

    /// Returns the lowercased URI scheme (empty when no scheme is present).
    pub fn scheme(&self) -> &str {
        &self.scheme
    }

    /// Returns the parsed hostname, if any.
    pub fn hostname(&self) -> &str {
        &self.hostname
    }

    /// Returns the parsed path (including any query string).
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Returns the resolved TCP port (80 for HTTP/unspecified, 443 for HTTPS).
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Returns whether the URI targets a local/non-HTTP(S) resource
    /// (`scheme != "http" && scheme != "https"`).
    pub fn is_local(&self) -> bool {
        self.scheme != "http" && self.scheme != "https"
    }

    /// Returns whether fallback to regular VLC access is forced.
    pub fn uses_access(&self) -> bool {
        self.use_access
    }

    /// Sets whether fallback to regular VLC access is forced.
    pub fn set_use_access(&mut self, use_access: bool) {
        self.use_access = use_access;
    }

    fn parse(&mut self) {
        let raw = self.uri.trim();
        let after_scheme = if let Some(idx) = raw.find("://") {
            let raw_scheme = &raw[..idx];
            if !raw_scheme.is_empty()
                && raw_scheme
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'-' || b == b'.')
            {
                self.scheme = raw_scheme.to_ascii_lowercase();
                &raw[idx + 3..]
            } else {
                raw
            }
        } else {
            raw
        };

        let mut parsed_port: Option<u16> = None;

        if self.scheme.is_empty() {
            self.path = raw.to_string();
        } else if self.scheme == "file" {
            if let Some(rest) = after_scheme.strip_prefix("localhost") {
                self.hostname = "localhost".to_string();
                self.path = rest.to_string();
            } else {
                self.path = after_scheme.to_string();
            }
        } else {
            let (authority, path_part) = match after_scheme.find(['/', '?', '#']) {
                Some(pos) => (&after_scheme[..pos], &after_scheme[pos..]),
                None => (after_scheme, ""),
            };

            let host_port = authority
                .rsplit_once('@')
                .map_or(authority, |(_, hp)| hp);

            if let Some(stripped) = host_port.strip_prefix('[') {
                if let Some(end_bracket) = stripped.find(']') {
                    self.hostname = stripped[..end_bracket].to_string();
                    let remainder = &stripped[end_bracket + 1..];
                    if let Some(port_str) = remainder.strip_prefix(':') {
                        parsed_port = port_str.parse::<u16>().ok();
                    }
                } else {
                    self.hostname = host_port.to_string();
                }
            } else if let Some((host, port_str)) = host_port.rsplit_once(':') {
                if let Ok(port) = port_str.parse::<u16>() {
                    self.hostname = host.to_string();
                    parsed_port = Some(port);
                } else {
                    self.hostname = host_port.to_string();
                }
            } else {
                self.hostname = host_port.to_string();
            }

            let path_no_frag = path_part.split('#').next().unwrap_or("");
            self.path = path_no_frag.to_string();
        }

        self.port = match parsed_port {
            Some(p) if p != 0 => p,
            _ if self.scheme == "https" => 443,
            _ => 80,
        };
    }
}

/// Cookie and HTTP authentication storage (`adaptive::http::AuthStorage`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AuthStorage {
    cookies: HashMap<String, String>,
    use_access: bool,
}

impl AuthStorage {
    /// Creates an [`AuthStorage`] initialized from `obj`.
    pub fn new(obj: &AdaptiveObjectConfig) -> Self {
        Self {
            cookies: HashMap::new(),
            use_access: obj.var_inherit_bool(ADAPTIVE_USE_ACCESS_VAR),
        }
    }

    /// Associates a cookie value with a host or origin key.
    pub fn add_cookie(&mut self, host_or_origin: impl Into<String>, cookie: impl Into<String>) {
        self.cookies.insert(host_or_origin.into(), cookie.into());
    }

    /// Retrieves the stored cookie for `host_or_origin`, if present.
    pub fn get_cookie(&self, host_or_origin: &str) -> Option<&str> {
        self.cookies.get(host_or_origin).map(String::as_str)
    }

    /// Returns the number of stored cookies.
    pub fn cookie_count(&self) -> usize {
        self.cookies.len()
    }

    /// Returns whether the parent object inherited `"adaptive-use-access"`.
    pub fn uses_access(&self) -> bool {
        self.use_access
    }
}

/// LRU decryption key cache (`adaptive::encryption::Keyring`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Keyring {
    keys: HashMap<String, Vec<u8>>,
    lru: VecDeque<String>,
    max_keys: usize,
}

impl Keyring {
    /// Creates a [`Keyring`] bounded to [`KEYRING_MAX_KEYS`] entries.
    pub fn new(_obj: &AdaptiveObjectConfig) -> Self {
        Self {
            keys: HashMap::new(),
            lru: VecDeque::new(),
            max_keys: KEYRING_MAX_KEYS,
        }
    }

    /// Inserts or refreshes a decryption key for `uri`, evicting the oldest entry if full.
    pub fn insert_key(&mut self, uri: impl Into<String>, key: Vec<u8>) {
        let uri = uri.into();
        if self.keys.contains_key(&uri) {
            self.lru.retain(|k| k != &uri);
        } else if self.keys.len() >= self.max_keys {
            if let Some(oldest) = self.lru.pop_back() {
                self.keys.remove(&oldest);
            }
        }
        self.lru.push_front(uri.clone());
        self.keys.insert(uri, key);
    }

    /// Retrieves a cached key for `uri` and promotes it in the LRU list.
    pub fn get_key(&mut self, uri: &str) -> Option<&[u8]> {
        if self.keys.contains_key(uri) {
            self.lru.retain(|k| k != uri);
            self.lru.push_front(uri.to_string());
        }
        self.keys.get(uri).map(Vec::as_slice)
    }

    /// Returns the number of cached keys.
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    /// Returns `true` when the keyring contains no keys.
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }
}

/// Connection factory descriptors registered on [`HTTPConnectionManager`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectionFactoryKind {
    /// `LibVLCHTTPConnectionFactory(auth)` backed by `AuthStorage`.
    LibVlcHttp { has_auth_storage: bool },
    /// `StreamUrlConnectionFactory()`.
    StreamUrl,
    /// Additional named factory.
    Custom(String),
}

/// Abstract connection manager interface (`adaptive::http::AbstractConnectionManager`).
pub trait AbstractConnectionManager: fmt::Debug {
    /// Closes all managed connections.
    fn close_all_connections(&mut self);

    /// Returns the registered connection factories in registration order.
    fn factories(&self) -> &[ConnectionFactoryKind];

    /// Returns whether local (non-HTTP/HTTPS) connections are permitted.
    fn local_connections_allowed(&self) -> bool;

    /// Permits local (non-HTTP/HTTPS) connections.
    fn set_local_connections_allowed(&mut self);

    /// Records a download rate observation (`IDownloadRateObserver::updateDownloadRate`).
    fn update_download_rate(&mut self, id: &str, bytes: usize, time: VlcTick, latency: VlcTick);

    /// Downcasts to [`HTTPConnectionManager`] when backed by the standard HTTP manager.
    fn as_http_manager(&self) -> Option<&HTTPConnectionManager> {
        None
    }

    /// Mutably downcasts to [`HTTPConnectionManager`] when backed by the standard HTTP manager.
    fn as_http_manager_mut(&mut self) -> Option<&mut HTTPConnectionManager> {
        None
    }
}

/// Concrete adaptive HTTP connection manager (`adaptive::http::HTTPConnectionManager`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HTTPConnectionManager {
    factories: Vec<ConnectionFactoryKind>,
    local_allowed: bool,
    closed: bool,
    total_bytes_observed: usize,
    last_update_tick: VlcTick,
}

impl HTTPConnectionManager {
    /// Creates a new [`HTTPConnectionManager`] with local connections disabled by default.
    pub fn new(_obj: &AdaptiveObjectConfig) -> Self {
        Self {
            factories: Vec::new(),
            local_allowed: false,
            closed: false,
            total_bytes_observed: 0,
            last_update_tick: VLC_TICK_INVALID,
        }
    }

    /// Appends a connection factory (`HTTPConnectionManager::addFactory`).
    pub fn add_factory(&mut self, factory: ConnectionFactoryKind) {
        self.factories.push(factory);
    }

    /// Enables local/file connections (`HTTPConnectionManager::setLocalConnectionsAllowed`).
    pub fn set_local_connections_allowed(&mut self) {
        self.local_allowed = true;
    }

    /// Returns whether local connections are allowed.
    pub fn is_local_connections_allowed(&self) -> bool {
        self.local_allowed
    }

    /// Returns the registered connection factories.
    pub fn factories(&self) -> &[ConnectionFactoryKind] {
        &self.factories
    }

    /// Marks all active connections closed (`HTTPConnectionManager::closeAllConnections`).
    pub fn close_all_connections(&mut self) {
        self.closed = true;
    }

    /// Returns whether `close_all_connections` has been invoked.
    pub fn is_closed(&self) -> bool {
        self.closed
    }
}

impl AbstractConnectionManager for HTTPConnectionManager {
    fn close_all_connections(&mut self) {
        HTTPConnectionManager::close_all_connections(self);
    }

    fn factories(&self) -> &[ConnectionFactoryKind] {
        HTTPConnectionManager::factories(self)
    }

    fn local_connections_allowed(&self) -> bool {
        self.local_allowed
    }

    fn set_local_connections_allowed(&mut self) {
        HTTPConnectionManager::set_local_connections_allowed(self);
    }

    fn update_download_rate(&mut self, _id: &str, bytes: usize, time: VlcTick, _latency: VlcTick) {
        self.total_bytes_observed = self.total_bytes_observed.saturating_add(bytes);
        if time != VLC_TICK_INVALID {
            self.last_update_tick = time;
        }
    }

    fn as_http_manager(&self) -> Option<&HTTPConnectionManager> {
        Some(self)
    }

    fn as_http_manager_mut(&mut self) -> Option<&mut HTTPConnectionManager> {
        Some(self)
    }
}

/// Container of shared adaptive streaming resources (`adaptive::SharedResources`).
///
/// Field declaration order mirrors `SharedResources::~SharedResources()` so that
/// `conn_manager` is dropped first, `encryption_keyring` second, and
/// `auth_storage` last.
#[derive(Debug)]
pub struct SharedResources {
    conn_manager: Box<dyn AbstractConnectionManager>,
    encryption_keyring: Keyring,
    auth_storage: AuthStorage,
}

impl SharedResources {
    /// Constructs a [`SharedResources`] instance taking ownership of `auth_storage`,
    /// `encryption_keyring`, and `conn_manager` (`SharedResources::SharedResources`).
    pub fn new(
        auth_storage: AuthStorage,
        encryption_keyring: Keyring,
        conn_manager: Box<dyn AbstractConnectionManager>,
    ) -> Self {
        Self {
            conn_manager,
            encryption_keyring,
            auth_storage,
        }
    }

    /// Convenience constructor accepting a concrete [`HTTPConnectionManager`].
    pub fn with_http_manager(
        auth_storage: AuthStorage,
        encryption_keyring: Keyring,
        conn_manager: HTTPConnectionManager,
    ) -> Self {
        Self::new(auth_storage, encryption_keyring, Box::new(conn_manager))
    }

    /// Returns a shared reference to the cookie/authentication jar (`getAuthStorage`).
    pub fn get_auth_storage(&self) -> &AuthStorage {
        &self.auth_storage
    }

    /// Returns a mutable reference to the cookie/authentication jar.
    pub fn get_auth_storage_mut(&mut self) -> &mut AuthStorage {
        &mut self.auth_storage
    }

    /// Returns a shared reference to the encryption keyring (`getKeyring`).
    pub fn get_keyring(&self) -> &Keyring {
        &self.encryption_keyring
    }

    /// Returns a mutable reference to the encryption keyring.
    pub fn get_keyring_mut(&mut self) -> &mut Keyring {
        &mut self.encryption_keyring
    }

    /// Returns a shared reference to the connection manager (`getConnManager`).
    pub fn get_conn_manager(&self) -> &dyn AbstractConnectionManager {
        self.conn_manager.as_ref()
    }

    /// Returns a mutable reference to the connection manager.
    pub fn get_conn_manager_mut(&mut self) -> &mut dyn AbstractConnectionManager {
        self.conn_manager.as_mut()
    }

    /// Builds the default adaptive [`SharedResources`] bundle for `playlist_url`
    /// (`SharedResources::createDefault`).
    ///
    /// - Unless `var_InheritBool(obj, "adaptive-use-access")` is true, registers
    ///   [`ConnectionFactoryKind::LibVlcHttp`] before [`ConnectionFactoryKind::StreamUrl`].
    /// - Always registers [`ConnectionFactoryKind::StreamUrl`].
    /// - Enables local connections on the connection manager when `playlist_url`
    ///   is local according to [`ConnectionParams::is_local`].
    pub fn create_default(obj: &AdaptiveObjectConfig, playlist_url: &str) -> Self {
        let auth = AuthStorage::new(obj);
        let keyring = Keyring::new(obj);
        let mut manager = HTTPConnectionManager::new(obj);

        if !obj.var_inherit_bool(ADAPTIVE_USE_ACCESS_VAR) {
            manager.add_factory(ConnectionFactoryKind::LibVlcHttp {
                has_auth_storage: true,
            });
        }
        manager.add_factory(ConnectionFactoryKind::StreamUrl);

        let params = ConnectionParams::new(playlist_url);
        if params.is_local() {
            manager.set_local_connections_allowed();
        }

        Self::with_http_manager(auth, keyring, manager)
    }

    /// Fallible variant of [`SharedResources::create_default`] rejecting empty playlist URLs.
    pub fn try_create_default(obj: &AdaptiveObjectConfig, playlist_url: &str) -> VlcResult<Self> {
        if playlist_url.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "playlist_url must not be empty".to_string(),
            ));
        }
        Ok(Self::create_default(obj, playlist_url))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_default_http_registers_libvlc_and_stream_url_and_disallows_local() {
        let cfg = AdaptiveObjectConfig::new();
        let res = SharedResources::create_default(&cfg, "https://example.com/stream/manifest.mpd");

        let mgr = res.get_conn_manager();
        assert!(!mgr.local_connections_allowed());
        assert_eq!(
            mgr.factories(),
            &[
                ConnectionFactoryKind::LibVlcHttp {
                    has_auth_storage: true,
                },
                ConnectionFactoryKind::StreamUrl,
            ]
        );
        assert!(!res.get_auth_storage().uses_access());
        assert!(res.get_keyring().is_empty());
    }

    #[test]
    fn create_default_with_adaptive_use_access_skips_libvlc_http_factory() {
        let cfg = AdaptiveObjectConfig::with_adaptive_use_access(true);
        let res = SharedResources::create_default(&cfg, "HTTP://cdn.example.org/live.m3u8");

        let mgr = res.get_conn_manager();
        assert!(!mgr.local_connections_allowed());
        assert_eq!(mgr.factories(), &[ConnectionFactoryKind::StreamUrl]);
        assert!(res.get_auth_storage().uses_access());
    }

    #[test]
    fn create_default_local_playlist_allows_local_connections() {
        let cfg = AdaptiveObjectConfig::new();
        let res = SharedResources::create_default(&cfg, "file:///media/dash/manifest.mpd");
        assert!(res.get_conn_manager().local_connections_allowed());

        let rel = SharedResources::create_default(&cfg, "/tmp/playlist.m3u8");
        assert!(rel.get_conn_manager().local_connections_allowed());
    }

    #[test]
    fn auth_storage_keyring_and_manager_accessors_mutate_state() {
        let cfg = AdaptiveObjectConfig::new();
        let mut res = SharedResources::create_default(&cfg, "https://example.com/a.mpd");

        res.get_auth_storage_mut()
            .add_cookie("example.com", "session=abc123");
        assert_eq!(
            res.get_auth_storage().get_cookie("example.com"),
            Some("session=abc123")
        );
        assert_eq!(res.get_auth_storage().cookie_count(), 1);

        res.get_keyring_mut()
            .insert_key("https://example.com/key.bin", vec![1, 2, 3, 4]);
        assert_eq!(
            res.get_keyring_mut().get_key("https://example.com/key.bin"),
            Some(&[1u8, 2, 3, 4][..])
        );

        res.get_conn_manager_mut()
            .update_download_rate("seg1", 4096, vlc_tick_from_ms(500), vlc_tick_from_ms(20));
        res.get_conn_manager_mut().close_all_connections();
        assert!(res.get_conn_manager().as_http_manager().is_some_and(HTTPConnectionManager::is_closed));
    }

    #[test]
    fn try_create_default_rejects_empty_playlist_url() {
        let cfg = AdaptiveObjectConfig::new();
        let err = SharedResources::try_create_default(&cfg, "   ").unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
