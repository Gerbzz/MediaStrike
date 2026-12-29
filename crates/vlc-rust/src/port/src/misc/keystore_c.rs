//! Pure-Rust port of `videolan/vlc` `src/misc/keystore.c` (and `include/vlc_keystore.h`).
//!
//! Copyright (C) 2015-2016 VLC authors, VideoLAN and VideoLabs.
//! Ported for MediaStrike under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later upstream provenance.

use crate::prelude::*;
use std::fmt;

/// Default application name used by VLC keystore backends (`VLC_KEYSTORE_NAME`).
pub const VLC_KEYSTORE_NAME: &str = "libVLC";

/// Number of metadata key slots in [`VlcKeystoreEntry`] (`KEY_MAX`).
pub const KEY_MAX: usize = 8;

/// Keys that can be stored and queried via the VLC keystore API (`enum vlc_keystore_key`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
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
    /// Returns the array index in `[Option<String>; KEY_MAX]`.
    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }
}

/// Fixed-size array of owned optional keystore key values.
pub type KeystoreValues = [Option<String>; KEY_MAX];

/// Fixed-size array of borrowed optional keystore key values for queries/stores.
pub type KeystoreValueRefs<'a> = [Option<&'a str>; KEY_MAX];

/// Creates an empty [`KeystoreValues`] array (`VLC_KEYSTORE_VALUES_INIT`).
#[inline]
pub fn keystore_values_init() -> KeystoreValues {
    std::array::from_fn(|_| None)
}

/// Creates an empty [`KeystoreValueRefs`] array.
#[inline]
pub const fn keystore_value_refs_init<'a>() -> KeystoreValueRefs<'a> {
    [None; KEY_MAX]
}

/// Default ports for protocols recognized by `keystore.c` (`protocol_default_ports`).
pub const PROTOCOL_DEFAULT_PORTS: &[(&str, u16)] = &[
    ("rtsp", 80),
    ("http", 80),
    ("https", 443),
    ("ftp", 21),
    ("sftp", 22),
    ("smb", 445),
];

/// Parsed URL fields consumed by the keystore and credential state machine (`vlc_url_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcUrl {
    pub protocol: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub host: Option<String>,
    pub port: u32,
    pub path: Option<String>,
}

impl VlcUrl {
    /// Parses a URL string into protocol, userinfo, host, port, and raw path (`vlc_UrlParse`).
    pub fn parse(input: &str) -> VlcResult<Self> {
        let Some((scheme, rest)) = input.split_once("://") else {
            return Err(VlcError::InvalidArg("missing URL scheme".to_owned()));
        };
        if scheme.is_empty() {
            return Err(VlcError::InvalidArg("empty URL scheme".to_owned()));
        }

        let auth_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let authority = &rest[..auth_end];
        let tail = &rest[auth_end..];

        let path = if let Some(path_part) = tail.strip_prefix('/') {
            let path_end = path_part.find(['?', '#']).unwrap_or(path_part.len());
            Some(format!("/{}", &path_part[..path_end]))
        } else {
            None
        };

        let (userinfo, hostport) = match authority.rsplit_once('@') {
            Some((ui, hp)) => (Some(ui), hp),
            None => (None, authority),
        };

        let (username, password) = match userinfo {
            Some(ui) => match ui.split_once(':') {
                Some((u, p)) => (Some(uri_decode(u)), Some(uri_decode(p))),
                None => (Some(uri_decode(ui)), None),
            },
            None => (None, None),
        };

        let (host, port) = parse_host_port(hostport)?;

        Ok(Self {
            protocol: Some(scheme.to_owned()),
            username,
            password,
            host: if host.is_empty() { None } else { Some(host.to_owned()) },
            port,
            path,
        })
    }
}

fn parse_host_port(hostport: &str) -> VlcResult<(&str, u32)> {
    if let Some(after_open) = hostport.strip_prefix('[') {
        let Some(close_idx) = after_open.find(']') else {
            return Err(VlcError::InvalidArg("unclosed IPv6 host bracket".to_owned()));
        };
        let host = &after_open[..close_idx];
        let rem = &after_open[close_idx + 1..];
        if rem.is_empty() {
            return Ok((host, 0));
        }
        let Some(port_str) = rem.strip_prefix(':') else {
            return Err(VlcError::InvalidArg("invalid characters after IPv6 host".to_owned()));
        };
        let port = parse_url_port(port_str)?;
        return Ok((host, port));
    }

    if let Some((host, port_str)) = hostport.rsplit_once(':') {
        let port = parse_url_port(port_str)?;
        Ok((host, port))
    } else {
        Ok((hostport, 0))
    }
}

fn parse_url_port(port_str: &str) -> VlcResult<u32> {
    if port_str.is_empty() {
        return Ok(0);
    }
    port_str
        .parse::<u32>()
        .map_err(|_| VlcError::InvalidArg(format!("invalid URL port: {port_str}")))
}

/// Decodes `%XX` percent-encoded sequences in a URI component (`vlc_uri_decode_duplicate`).
pub fn uri_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    match String::from_utf8(out) {
        Ok(s) => s,
        Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
    }
}

#[inline]
const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Keystore entry returned by `find` (`struct vlc_keystore_entry`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcKeystoreEntry {
    /// Set of key/values (`ppsz_values[KEY_MAX]`).
    pub values: KeystoreValues,
    /// Secret bytes (`p_secret` / `i_secret_len`). String secrets end with `0u8`.
    pub secret: Vec<u8>,
}

impl Default for VlcKeystoreEntry {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcKeystoreEntry {
    /// Creates an empty keystore entry.
    pub fn new() -> Self {
        Self {
            values: keystore_values_init(),
            secret: Vec::new(),
        }
    }

    /// Sets the entry secret bytes (`vlc_keystore_entry_set_secret`).
    pub fn set_secret(&mut self, secret: &[u8]) {
        self.secret.clear();
        self.secret.extend_from_slice(secret);
    }

    /// Sets a NUL-terminated UTF-8 secret string.
    pub fn set_secret_str(&mut self, secret: &str) {
        self.secret.clear();
        self.secret.extend_from_slice(secret.as_bytes());
        self.secret.push(0);
    }

    /// Returns the secret as a UTF-8 string if it is NUL-terminated (`p_secret[len - 1] == '\0'`).
    pub fn secret_as_str(&self) -> Option<String> {
        if self.secret.is_empty() || *self.secret.last()? != 0 {
            return None;
        }
        let payload = &self.secret[..self.secret.len() - 1];
        Some(String::from_utf8_lossy(payload).into_owned())
    }

    /// Clears all values and zeros/releases secret storage (`vlc_keystore_release_entry`).
    pub fn release(&mut self) {
        for slot in &mut self.values {
            *slot = None;
        }
        for b in &mut self.secret {
            *b = 0;
        }
        self.secret.clear();
    }

    /// Borrows a key value by [`VlcKeystoreKey`].
    #[inline]
    pub fn get(&self, key: VlcKeystoreKey) -> Option<&str> {
        self.values[key.index()].as_deref()
    }

    /// Sets a key value by [`VlcKeystoreKey`].
    #[inline]
    pub fn set(&mut self, key: VlcKeystoreKey, value: Option<String>) {
        self.values[key.index()] = value;
    }
}

/// Releases a list of keystore entries (`vlc_keystore_release_entries`).
pub fn vlc_keystore_release_entries(entries: &mut Vec<VlcKeystoreEntry>) {
    for entry in entries.iter_mut() {
        entry.release();
    }
    entries.clear();
}

/// Backend operations implemented by keystore modules (`pf_store`, `pf_find`, `pf_remove`).
pub trait VlcKeystoreBackend: fmt::Debug {
    /// Stores a secret associated with `values` and optional `label`.
    fn store(
        &mut self,
        values: &KeystoreValueRefs<'_>,
        secret: &[u8],
        label: Option<&str>,
    ) -> VlcResult<()>;

    /// Finds all entries matching `values` (`None` acts as a wildcard).
    fn find(&self, values: &KeystoreValueRefs<'_>) -> Vec<VlcKeystoreEntry>;

    /// Removes all entries matching `values` and returns the removed count.
    fn remove(&mut self, values: &KeystoreValueRefs<'_>) -> usize;
}

/// In-memory keystore module implementation (mirrors VLC's `"memory"` keystore module).
#[derive(Debug, Default, Clone)]
pub struct MemoryKeystoreBackend {
    entries: Vec<VlcKeystoreEntry>,
}

impl MemoryKeystoreBackend {
    /// Creates an empty in-memory keystore backend.
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    fn entry_matches(entry: &VlcKeystoreEntry, query: &KeystoreValueRefs<'_>) -> bool {
        if entry.secret.is_empty() {
            return false;
        }
        for i in 0..KEY_MAX {
            if let Some(expected) = query[i] {
                match entry.values[i].as_deref() {
                    Some(actual) if actual == expected => {}
                    _ => return false,
                }
            }
        }
        true
    }
    fn entry_exact_match(entry: &VlcKeystoreEntry, values: &KeystoreValueRefs<'_>) -> bool {
        (0..KEY_MAX).all(|i| entry.values[i].as_deref() == values[i])
    }
}

impl VlcKeystoreBackend for MemoryKeystoreBackend {
    fn store(
        &mut self,
        values: &KeystoreValueRefs<'_>,
        secret: &[u8],
        _label: Option<&str>,
    ) -> VlcResult<()> {
        let mut owned_values = keystore_values_init();
        for i in 0..KEY_MAX {
            owned_values[i] = values[i].map(str::to_owned);
        }

        if let Some(existing) = self
            .entries
            .iter_mut()
            .find(|e| Self::entry_exact_match(e, values))
        {
            existing.values = owned_values;
            existing.set_secret(secret);
        } else {
            let mut entry = VlcKeystoreEntry {
                values: owned_values,
                secret: Vec::new(),
            };
            entry.set_secret(secret);
            self.entries.push(entry);
        }
        Ok(())
    }

    fn find(&self, values: &KeystoreValueRefs<'_>) -> Vec<VlcKeystoreEntry> {
        self.entries
            .iter()
            .filter(|e| Self::entry_matches(e, values))
            .cloned()
            .collect()
    }

    fn remove(&mut self, values: &KeystoreValueRefs<'_>) -> usize {
        let before = self.entries.len();
        self.entries.retain(|e| !Self::entry_matches(e, values));
        before - self.entries.len()
    }
}

/// Keystore instance wrapping a loaded keystore module backend (`struct vlc_keystore`).
#[derive(Debug)]
pub struct VlcKeystore {
    pub module_name: String,
    backend: Box<dyn VlcKeystoreBackend>,
}

impl VlcKeystore {
    /// Creates a keystore instance with the given module name and backend (`keystore_create`).
    pub fn new(module_name: impl Into<String>, backend: Box<dyn VlcKeystoreBackend>) -> Self {
        Self {
            module_name: module_name.into(),
            backend,
        }
    }

    /// Creates an in-memory keystore (`keystore_create(..., "memory")`).
    pub fn new_memory() -> Self {
        Self::new("memory", Box::new(MemoryKeystoreBackend::new()))
    }

    /// Stores a secret into this keystore (`vlc_keystore_store`).
    ///
    /// If `secret_len` is negative (`< 0`), `secret` is treated as a NUL-terminated string
    /// (sliced up to its first `0u8`, or stored with a trailing `0u8` appended).
    /// `secret_len == 0` is rejected as invalid.
    pub fn store(
        &mut self,
        values: &KeystoreValueRefs<'_>,
        secret: &[u8],
        secret_len: isize,
        label: Option<&str>,
    ) -> VlcResult<()> {
        if values[VlcKeystoreKey::Protocol.index()].is_none()
            || values[VlcKeystoreKey::Server.index()].is_none()
        {
            return Err(VlcError::Generic(
                "invalid store request: protocol and server should be valid".to_owned(),
            ));
        }

        if let Some(port_str) = values[VlcKeystoreKey::Port.index()]
            && !is_valid_strtol_port(port_str)
        {
            return Err(VlcError::Generic(
                "invalid store request: port is not valid number".to_owned(),
            ));
        }

        if secret_len == 0 {
            return Err(VlcError::InvalidArg("secret length must be non-zero".to_owned()));
        }

        let stored_secret: Vec<u8> = if secret_len < 0 {
            match secret.iter().position(|&b| b == 0) {
                Some(nul_idx) => secret[..=nul_idx].to_vec(),
                None => {
                    let mut buf = Vec::with_capacity(secret.len() + 1);
                    buf.extend_from_slice(secret);
                    buf.push(0);
                    buf
                }
            }
        } else {
            let len = secret_len as usize;
            if len > secret.len() {
                return Err(VlcError::InvalidArg(
                    "secret_len exceeds provided buffer".to_owned(),
                ));
            }
            secret[..len].to_vec()
        };

        self.backend.store(values, &stored_secret, label)
    }

    /// Finds all entries matching `values` (`vlc_keystore_find`).
    pub fn find(&self, values: &KeystoreValueRefs<'_>) -> Vec<VlcKeystoreEntry> {
        self.backend.find(values)
    }

    /// Removes all entries matching `values` (`vlc_keystore_remove`).
    pub fn remove(&mut self, values: &KeystoreValueRefs<'_>) -> usize {
        self.backend.remove(values)
    }
}

/// Checks `strtol(port_str, NULL, 10)` overflow semantics matching `keystore.c`.
fn is_valid_strtol_port(port_str: &str) -> bool {
    let trimmed = port_str.trim_start();
    let (neg, digits) = if let Some(rest) = trimmed.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = trimmed.strip_prefix('+') {
        (false, rest)
    } else {
        (false, trimmed)
    };

    let digit_len = digits
        .bytes()
        .take_while(|b| b.is_ascii_digit())
        .count();
    if digit_len == 0 {
        return true; // C strtol returns 0 without LONG_MIN/LONG_MAX
    }

    let num_slice = &digits[..digit_len];
    if neg {
        let mut acc: i64 = 0;
        for b in num_slice.bytes() {
            let d = (b - b'0') as i64;
            acc = match acc.checked_mul(10).and_then(|v| v.checked_sub(d)) {
                Some(v) if v != i64::MIN => v,
                _ => return false,
            };
        }
    } else {
        let mut acc: i64 = 0;
        for b in num_slice.bytes() {
            let d = (b - b'0') as i64;
            acc = match acc.checked_mul(10).and_then(|v| v.checked_add(d)) {
                Some(v) if v != i64::MAX => v,
                _ => return false,
            };
        }
    }
    true
}

/// Releases a keystore instance (`vlc_keystore_release`).
pub fn vlc_keystore_release(keystore: Option<VlcKeystore>) {
    drop(keystore);
}

/// Stores a secret in a keystore (`vlc_keystore_store`).
pub fn vlc_keystore_store(
    keystore: &mut VlcKeystore,
    values: &KeystoreValueRefs<'_>,
    secret: &[u8],
    secret_len: isize,
    label: Option<&str>,
) -> VlcResult<()> {
    keystore.store(values, secret, secret_len, label)
}

/// Finds entries in a keystore (`vlc_keystore_find`).
pub fn vlc_keystore_find(
    keystore: &VlcKeystore,
    values: &KeystoreValueRefs<'_>,
) -> Vec<VlcKeystoreEntry> {
    keystore.find(values)
}

/// Removes entries from a keystore (`vlc_keystore_remove`).
pub fn vlc_keystore_remove(keystore: &mut VlcKeystore, values: &KeystoreValueRefs<'_>) -> usize {
    keystore.remove(values)
}

/// Per-`libvlc_int_t` internal keystore state (`p_memory_keystore`).
#[derive(Debug, Default)]
pub struct LibVlcKeystore {
    pub memory_keystore: Option<VlcKeystore>,
}

impl LibVlcKeystore {
    /// Initializes the internal memory keystore (`libvlc_InternalKeystoreInit`).
    pub fn init(&mut self) -> VlcResult<()> {
        self.memory_keystore = Some(VlcKeystore::new_memory());
        Ok(())
    }

    /// Releases the internal memory keystore (`libvlc_InternalKeystoreClean`).
    pub fn clean(&mut self) {
        vlc_keystore_release(self.memory_keystore.take());
    }

    /// Returns a shared reference to the memory keystore (`get_memory_keystore`).
    pub fn memory_keystore(&self) -> Option<&VlcKeystore> {
        self.memory_keystore.as_ref()
    }

    /// Returns a mutable reference to the memory keystore (`get_memory_keystore`).
    pub fn memory_keystore_mut(&mut self) -> Option<&mut VlcKeystore> {
        self.memory_keystore.as_mut()
    }
}

/// Initializes a `LibVlcKeystore` (`libvlc_InternalKeystoreInit`).
pub fn libvlc_internal_keystore_init(libvlc: &mut LibVlcKeystore) -> VlcResult<()> {
    libvlc.init()
}

/// Cleans up a `LibVlcKeystore` (`libvlc_InternalKeystoreClean`).
pub fn libvlc_internal_keystore_clean(libvlc: &mut LibVlcKeystore) {
    libvlc.clean();
}

/// Result returned by a login dialog interaction (`vlc_dialog_wait_login_va`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct DialogLoginResponse {
    pub accepted: bool,
    pub username: Option<String>,
    pub password: Option<String>,
    pub store: bool,
}

/// Host environment abstraction replacing `vlc_object_t *p_parent` dependencies in `keystore.c`.
pub trait KeystoreHost {
    /// Reads an inherited string option (`var_InheritString`).
    fn var_inherit_string(&self, name: &str) -> Option<String>;

    /// Returns the shared per-instance memory keystore (`get_memory_keystore`).
    fn memory_keystore(&self) -> Option<&VlcKeystore>;

    /// Returns a mutable reference to the shared per-instance memory keystore.
    fn memory_keystore_mut(&mut self) -> Option<&mut VlcKeystore>;

    /// Creates a persistent keystore module (`vlc_keystore_create`).
    fn create_keystore(&mut self) -> Option<VlcKeystore>;

    /// Returns `true` if the current thread/task was interrupted (`vlc_killed`).
    fn is_killed(&self) -> bool {
        false
    }

    /// Prompts the user for login credentials (`vlc_dialog_wait_login_va`).
    fn dialog_wait_login(
        &mut self,
        allow_store: bool,
        default_username: Option<&str>,
        title: &str,
        text: &str,
    ) -> DialogLoginResponse;
}

/// Order in which [`VlcCredential::get`] resolves credentials (`i_get_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CredentialGetOrder {
    #[default]
    GetFromUrl = 0,
    GetFromOption = 1,
    GetFromMemoryKeystore = 2,
    GetFromKeystore = 3,
    GetFromDialog = 4,
}

impl CredentialGetOrder {
    #[inline]
    fn advance(self) -> Self {
        match self {
            Self::GetFromUrl => Self::GetFromOption,
            Self::GetFromOption => Self::GetFromMemoryKeystore,
            Self::GetFromMemoryKeystore => Self::GetFromKeystore,
            Self::GetFromKeystore => Self::GetFromDialog,
            Self::GetFromDialog => Self::GetFromDialog,
        }
    }
}

/// Credential state machine (`struct vlc_credential`).
#[derive(Debug, Clone)]
pub struct VlcCredential {
    /// URL to store or search (`p_url`).
    pub url: VlcUrl,
    /// HTTP realm or SMB domain to search/override (`psz_realm`).
    pub realm: Option<String>,
    /// HTTP authtype to search/override (`psz_authtype`).
    pub authtype: Option<String>,
    /// Resolved username (`psz_username`).
    pub username: Option<String>,
    /// Resolved password (`psz_password`).
    pub password: Option<String>,
    /// Resolved bearer token (`psz_token`).
    pub token: Option<String>,
    /// Scopes the bearer token must satisfy (`ppsz_scopes` / `i_scopes`).
    pub scopes: Vec<String>,

    /// Current lookup stage (`i_get_order`).
    pub get_order: CredentialGetOrder,
    /// Cached persistent keystore handle (`p_keystore`).
    pub keystore: Option<KeystoreHandle>,
    /// Matched basic/digest entries (`p_entries`).
    pub entries: Vec<VlcKeystoreEntry>,
    /// Matched bearer entries (`p_bearer_entries`).
    pub bearer_entries: Vec<VlcKeystoreEntry>,

    split_domain: Option<String>,
    var_username: Option<String>,
    var_password: Option<String>,
    dialog_username: Option<String>,
    dialog_password: Option<String>,

    /// True when the active credential or bearer token came from a keystore (`b_from_keystore`).
    pub from_keystore: bool,
    /// True when the user checked "store" in the login dialog (`b_store`).
    pub store: bool,
}

/// Owned wrapper around [`VlcKeystore`] stored inside [`VlcCredential`].
#[derive(Debug)]
pub struct KeystoreHandle(pub VlcKeystore);

impl Clone for KeystoreHandle {
    fn clone(&self) -> Self {
        // Preserve module name with an empty memory fallback if cloned, as C credentials own a unique handle.
        Self(VlcKeystore::new_memory())
    }
}

impl VlcCredential {
    /// Creates and initializes a [`VlcCredential`] for `url` (`vlc_credential_init`).
    pub fn new(url: VlcUrl) -> Self {
        Self {
            url,
            realm: None,
            authtype: None,
            username: None,
            password: None,
            token: None,
            scopes: Vec::new(),
            get_order: CredentialGetOrder::GetFromUrl,
            keystore: None,
            entries: Vec::new(),
            bearer_entries: Vec::new(),
            split_domain: None,
            var_username: None,
            var_password: None,
            dialog_username: None,
            dialog_password: None,
            from_keystore: false,
            store: false,
        }
    }

    /// Re-initializes an existing credential struct for a new `url` (`vlc_credential_init`).
    pub fn init(&mut self, url: VlcUrl) {
        *self = Self::new(url);
    }

    /// Releases keystore entries, persistent keystore, and temporary strings (`vlc_credential_clean`).
    pub fn clean(&mut self) {
        vlc_keystore_release_entries(&mut self.entries);
        vlc_keystore_release_entries(&mut self.bearer_entries);
        vlc_keystore_release(self.keystore.take().map(|h| h.0));
        self.split_domain = None;
        self.var_username = None;
        self.var_password = None;
        self.dialog_username = None;
        self.dialog_password = None;
        self.username = None;
        self.password = None;
        self.token = None;
        self.realm = None;
        self.authtype = None;
    }

    /// Returns `true` if both username and password are present (`is_credential_valid`).
    fn is_credential_valid(&mut self) -> bool {
        if self.username.is_some() && self.password.is_some() {
            return true;
        }
        self.password = None;
        false
    }

    /// Splits `DOMAIN;user` in `username` for SMB URLs (`smb_split_domain`).
    fn smb_split_domain(&mut self) {
        let Some(current) = self.username.as_deref() else {
            return;
        };
        let Some((domain, user)) = current.split_once(';') else {
            return;
        };
        let user_owned = user.to_owned();
        if !domain.is_empty() {
            let domain_owned = domain.to_owned();
            self.split_domain = Some(domain_owned.clone());
            self.realm = Some(domain_owned);
        }
        self.username = Some(user_owned);
    }

    /// Searches `keystore` for username/password entries matching this credential (`credential_find_keystore`).
    fn find_keystore(&mut self, keystore: &VlcKeystore) {
        let port_buf = protocol_set_port(&self.url);

        let mut values = keystore_value_refs_init();
        values[VlcKeystoreKey::Protocol.index()] = self.url.protocol.as_deref();
        values[VlcKeystoreKey::User.index()] = self.username.as_deref();
        values[VlcKeystoreKey::Server.index()] = self.url.host.as_deref();
        // don't try to match with the path
        values[VlcKeystoreKey::Realm.index()] = self.realm.as_deref();
        values[VlcKeystoreKey::Authtype.index()] = self.authtype.as_deref();
        values[VlcKeystoreKey::Port.index()] = port_buf.as_deref();

        let mut entries = vlc_keystore_find(keystore, &values);
        entries.retain(|entry| !entry_is_bearer(entry));

        // Remove last entries after vlc_keystore_find call since username
        // can originate from a previously matched entry.
        if !self.entries.is_empty() {
            vlc_keystore_release_entries(&mut self.entries);
            self.username = None;
        }
        self.entries = entries;

        if !self.entries.is_empty() {
            let matched = if protocol_store_path(&self.url) {
                let path = self.url.path.as_deref().unwrap_or("");
                find_closest_path(&self.entries, path).cloned()
            } else {
                Some(self.entries[0].clone())
            };

            let valid_secret = matched
                .as_ref()
                .and_then(|entry| entry.secret_as_str().map(|pw| (entry, pw)));

            if let Some((entry, password)) = valid_secret {
                self.password = Some(password);
                self.username = entry.values[VlcKeystoreKey::User.index()].clone();
                self.realm = entry.values[VlcKeystoreKey::Realm.index()].clone();
                self.authtype = entry.values[VlcKeystoreKey::Authtype.index()].clone();
                self.from_keystore = true;
            } else {
                vlc_keystore_release_entries(&mut self.entries);
            }
        }
    }

    /// Resolves a username/password pair across URL, options, memory keystore, persistent keystore,
    /// and interactive dialog (`vlc_credential_get`).
    pub fn get(
        &mut self,
        host: &mut dyn KeystoreHost,
        option_username: Option<&str>,
        option_password: Option<&str>,
        dialog_title: Option<&str>,
        dialog_text: Option<&str>,
    ) -> VlcResult<()> {
        if !is_url_valid(&self.url) {
            return Err(VlcError::InvalidArg(
                "vlc_credential_get: invalid url".to_owned(),
            ));
        }

        self.from_keystore = false;
        // Don't set username to None; callers may want to keep the last one set.
        self.password = None;

        while !self.is_credential_valid() {
            match self.get_order {
                CredentialGetOrder::GetFromUrl => {
                    self.username = self.url.username.clone();
                    self.password = self.url.password.clone();

                    if self.url.username.is_some() && protocol_is_smb(&self.url) {
                        self.smb_split_domain();
                    }
                    self.get_order = self.get_order.advance();
                }
                CredentialGetOrder::GetFromOption => {
                    self.var_username = option_username.and_then(|o| host.var_inherit_string(o));
                    self.var_password = option_password.and_then(|o| host.var_inherit_string(o));

                    if let Some(ref u) = self.var_username {
                        self.username = Some(u.clone());
                    }
                    if let Some(ref p) = self.var_password {
                        self.password = Some(p.clone());
                    }
                    self.get_order = self.get_order.advance();
                }
                CredentialGetOrder::GetFromMemoryKeystore => {
                    if let Some(mem_ks) = host.memory_keystore() {
                        self.find_keystore(mem_ks);
                    }
                    self.get_order = self.get_order.advance();
                }
                CredentialGetOrder::GetFromKeystore => {
                    if self.keystore.is_none() {
                        self.keystore = host.create_keystore().map(KeystoreHandle);
                    }
                    if let Some(ks) = self.keystore.take() {
                        self.find_keystore(&ks.0);
                        self.keystore = Some(ks);
                    }
                    if host.is_killed() {
                        return Err(VlcError::Generic("interrupted".to_owned()));
                    }
                    self.get_order = self.get_order.advance();
                }
                CredentialGetOrder::GetFromDialog => {
                    let (Some(title), Some(text)) = (dialog_title, dialog_text) else {
                        return Err(VlcError::NotFound("no dialog parameters".to_owned()));
                    };

                    let resp = host.dialog_wait_login(
                        self.keystore.is_some(),
                        self.username.as_deref(),
                        title,
                        text,
                    );

                    self.dialog_username = resp.username;
                    self.dialog_password = resp.password;
                    if self.keystore.is_some() {
                        self.store = resp.store;
                    }

                    if !resp.accepted {
                        self.username = None;
                        self.password = None;
                        return if host.is_killed() {
                            Err(VlcError::Generic("interrupted".to_owned()))
                        } else {
                            Err(VlcError::NotFound("dialog cancelled".to_owned()))
                        };
                    }

                    self.username = self.dialog_username.clone();
                    self.password = self.dialog_password.clone();

                    if protocol_is_smb(&self.url) {
                        self.smb_split_domain();
                    }
                }
            }
        }

        if self.is_credential_valid() {
            Ok(())
        } else {
            Err(VlcError::NotFound("no credential found".to_owned()))
        }
    }

    /// Searches `keystore` for a bearer token matching realm and scopes (`bearer_find`).
    fn bearer_find(
        &mut self,
        keystore: &VlcKeystore,
        values: &KeystoreValueRefs<'_>,
        unscoped: bool,
    ) -> bool {
        let realm = self.realm.as_deref();
        let scopes: &[String] = if unscoped { &[] } else { &self.scopes };

        let mut query = *values;
        query[VlcKeystoreKey::Scope.index()] = scopes.first().map(String::as_str);

        let mut entries = vlc_keystore_find(keystore, &query);
        for entry in &entries {
            let Some(token) = entry.secret_as_str() else {
                continue;
            };
            if scopes.is_empty() && entry.values[VlcKeystoreKey::Scope.index()].is_some() {
                continue;
            }
            if !bearer_realm_matches(entry, realm) {
                continue;
            }

            let all_scopes_match = scopes
                .get(1..)
                .unwrap_or(&[])
                .iter()
                .all(|scope| bearer_has_scope(keystore, &query, realm, scope, entry));
            if !all_scopes_match {
                continue;
            }

            vlc_keystore_release_entries(&mut self.bearer_entries);
            self.bearer_entries = entries;
            self.token = Some(token);
            return true;
        }

        vlc_keystore_release_entries(&mut entries);
        false
    }

    fn bearer_find_realm(
        &mut self,
        keystore: &VlcKeystore,
        values: &KeystoreValueRefs<'_>,
    ) -> bool {
        self.bearer_find(keystore, values, false)
            || (!self.scopes.is_empty() && self.bearer_find(keystore, values, true))
    }

    fn bearer_lookup(
        &mut self,
        keystore: &VlcKeystore,
        values: &mut KeystoreValueRefs<'_>,
    ) -> bool {
        if self.bearer_find_realm(keystore, values) {
            return true;
        }
        if values[VlcKeystoreKey::Realm.index()].is_none() {
            return false;
        }
        values[VlcKeystoreKey::Realm.index()] = None;
        self.bearer_find_realm(keystore, values)
    }

    /// Looks up a bearer token for the URL, realm, and scopes set on this credential
    /// (`vlc_credential_get_bearer`).
    pub fn get_bearer(&mut self, host: &dyn KeystoreHost) -> VlcResult<()> {
        vlc_credential_get_bearer(self, host)
    }

    /// Stores the last credential obtained via [`VlcCredential::get`] (`vlc_credential_store`).
    ///
    /// Returns `true` if the credential was stored or already originated from a keystore.
    pub fn store_credential(&mut self, host: &mut dyn KeystoreHost) -> bool {
        if !self.is_credential_valid() {
            return false;
        }
        if self.from_keystore {
            return true;
        }

        let path_owned = if protocol_store_path(&self.url) {
            self.url.path.as_deref().map(|raw_path| {
                let mut decoded = uri_decode(raw_path);
                if decoded.len() > 1 {
                    let slash_offset = if protocol_is_smb(&self.url) {
                        // Store the share only, not subpaths
                        decoded[1..].find('/')
                    } else {
                        // Store directory path without filename
                        decoded[1..].rfind('/')
                    };
                    if let Some(off) = slash_offset {
                        decoded.truncate(1 + off);
                    }
                }
                decoded
            })
        } else {
            None
        };

        let port_buf = protocol_set_port(&self.url);

        let mut values = keystore_value_refs_init();
        values[VlcKeystoreKey::Protocol.index()] = self.url.protocol.as_deref();
        values[VlcKeystoreKey::User.index()] = self.username.as_deref();
        values[VlcKeystoreKey::Server.index()] = self.url.host.as_deref();
        values[VlcKeystoreKey::Path.index()] = path_owned.as_deref();
        values[VlcKeystoreKey::Realm.index()] = self.realm.as_deref();
        values[VlcKeystoreKey::Authtype.index()] = self.authtype.as_deref();
        values[VlcKeystoreKey::Port.index()] = port_buf.as_deref();

        let label = format!(
            "LibVLC password for {}://{}{}",
            self.url.protocol.as_deref().unwrap_or(""),
            self.url.host.as_deref().unwrap_or(""),
            path_owned.as_deref().unwrap_or("")
        );

        let password = self.password.as_deref().unwrap_or("");
        let secret_bytes = password.as_bytes();

        if self.store {
            let Some(ref mut handle) = self.keystore else {
                return false;
            };
            vlc_keystore_store(&mut handle.0, &values, secret_bytes, -1, Some(&label)).is_ok()
        } else {
            let Some(mem_ks) = host.memory_keystore_mut() else {
                return false;
            };
            vlc_keystore_store(mem_ks, &values, secret_bytes, -1, Some(&label)).is_ok()
        }
    }
}

/// Checks if `entry` is a Bearer token entry (`entry_is_bearer`).
#[inline]
pub fn entry_is_bearer(entry: &VlcKeystoreEntry) -> bool {
    entry.values[VlcKeystoreKey::Authtype.index()].as_deref() == Some("Bearer")
}

/// Finds the entry whose `KEY_PATH` matches the longest case-insensitive prefix of the
/// URI-decoded `path` (`find_closest_path`).
pub fn find_closest_path<'a>(
    entries: &'a [VlcKeystoreEntry],
    path: &str,
) -> Option<&'a VlcKeystoreEntry> {
    let decoded_path = uri_decode(path);
    let mut best_match: Option<&'a VlcKeystoreEntry> = None;
    let mut last_path_len: usize = 0;

    for entry in entries {
        let Some(entry_path) = entry.values[VlcKeystoreKey::Path.index()].as_deref() else {
            if best_match.is_none() {
                best_match = Some(entry);
            }
            continue;
        };
        let entry_path_len = entry_path.len();
        if decoded_path.len() >= entry_path_len
            && decoded_path.is_char_boundary(entry_path_len)
            && decoded_path[..entry_path_len].eq_ignore_ascii_case(entry_path)
            && entry_path_len > last_path_len
        {
            last_path_len = entry_path_len;
            best_match = Some(entry);
        }
    }

    best_match
}

/// Returns `true` when `url` has a non-empty protocol and non-empty host (`is_url_valid`).
#[inline]
pub fn is_url_valid(url: &VlcUrl) -> bool {
    url.protocol.as_deref().is_some_and(|p| !p.is_empty())
        && url.host.as_deref().is_some_and(|h| !h.is_empty())
}

/// Resolves the explicit or protocol-default port string for `url` (`protocol_set_port`).
pub fn protocol_set_port(url: &VlcUrl) -> Option<String> {
    let mut port: Option<u16> = None;

    if url.port != 0 && url.port <= u16::MAX as u32 {
        port = Some(url.port as u16);
    } else if let Some(proto) = url.protocol.as_deref() {
        for &(known_proto, default_port) in PROTOCOL_DEFAULT_PORTS {
            if proto.eq_ignore_ascii_case(known_proto) {
                port = Some(default_port);
                break;
            }
        }
    }

    port.map(|p| p.to_string())
}

/// Returns `true` if `url` uses the SMB protocol (`protocol_is_smb`).
#[inline]
pub fn protocol_is_smb(url: &VlcUrl) -> bool {
    url.protocol
        .as_deref()
        .is_some_and(|p| p.eq_ignore_ascii_case("smb"))
}

/// Returns `true` if paths should be stored and matched for `url`'s protocol (`protocol_store_path`).
#[inline]
pub fn protocol_store_path(url: &VlcUrl) -> bool {
    if url.path.is_none() {
        return false;
    }
    let Some(proto) = url.protocol.as_deref() else {
        return false;
    };
    (proto.len() >= 4 && proto[..4].eq_ignore_ascii_case("http"))
        || proto.eq_ignore_ascii_case("rtsp")
        || protocol_is_smb(url)
}

#[inline]
fn bearer_realm_matches(entry: &VlcKeystoreEntry, realm: Option<&str>) -> bool {
    let entry_realm = entry.values[VlcKeystoreKey::Realm.index()].as_deref();
    realm.is_none() || entry_realm.is_none() || entry_realm == realm
}

fn bearer_has_scope(
    keystore: &VlcKeystore,
    values: &KeystoreValueRefs<'_>,
    realm: Option<&str>,
    scope: &str,
    token: &VlcKeystoreEntry,
) -> bool {
    let mut query = *values;
    query[VlcKeystoreKey::Scope.index()] = Some(scope);
    let mut entries = vlc_keystore_find(keystore, &query);
    let found = entries.iter().any(|entry| {
        bearer_realm_matches(entry, realm) && entry.secret == token.secret
    });
    vlc_keystore_release_entries(&mut entries);
    found
}

fn bearer_values_init<'a>(
    url: &VlcUrl,
    realm: Option<&'a str>,
    port_buf: &'a mut Option<String>,
) -> Option<(String, KeystoreValueRefs<'a>)> {
    let proto = url.protocol.as_deref()?;
    if !proto.eq_ignore_ascii_case("https") {
        return None;
    }
    let host_lower = url.host.as_deref()?.to_ascii_lowercase();
    *port_buf = protocol_set_port(url);

    // SAFETY-by-construction: `host_lower` is returned alongside `values`?
    // Wait: in safe Rust `values` cannot borrow `host_lower` if moved out of this function!
    // We use a helper struct/macro or return `host_lower` separately and fill `Server` in caller.
    let mut values = keystore_value_refs_init();
    values[VlcKeystoreKey::Protocol.index()] = Some("https");
    values[VlcKeystoreKey::Port.index()] = port_buf.as_deref();
    values[VlcKeystoreKey::Realm.index()] = realm;
    values[VlcKeystoreKey::Authtype.index()] = Some("Bearer");
    Some((host_lower, values))
}

/// Helper that binds `host_lower` into `values[KEY_SERVER]` cleanly without self-referential borrows.
fn bearer_values_with_host<'a>(
    host_lower: &'a str,
    mut values: KeystoreValueRefs<'a>,
) -> KeystoreValueRefs<'a> {
    values[VlcKeystoreKey::Server.index()] = Some(host_lower);
    values
}

/// Looks up a bearer token using [`bearer_values_init`] (`vlc_credential_get_bearer` free wrapper).
pub fn vlc_credential_get_bearer(
    credential: &mut VlcCredential,
    host: &dyn KeystoreHost,
) -> VlcResult<()> {
    if !is_url_valid(&credential.url) {
        return Err(VlcError::InvalidArg(
            "vlc_credential_get_bearer: invalid url".to_owned(),
        ));
    }

    credential.token = None;
    credential.from_keystore = false;

    let Some(memory) = host.memory_keystore() else {
        return Err(VlcError::NotFound("no memory keystore".to_owned()));
    };

    let realm_owned = credential.realm.clone();
    let mut port_buf = None;
    let Some((host_lower, base_values)) =
        bearer_values_init(&credential.url, realm_owned.as_deref(), &mut port_buf)
    else {
        return Err(VlcError::NotFound(
            "bearer tokens require HTTPS URL".to_owned(),
        ));
    };
    let mut values = bearer_values_with_host(&host_lower, base_values);

    if !credential.bearer_lookup(memory, &mut values) {
        return Err(VlcError::NotFound("bearer token not found".to_owned()));
    }

    credential.from_keystore = true;
    Ok(())
}

/// Stores or removes a bearer token for an HTTPS origin URL in the per-libvlc memory keystore
/// (`libvlc_InternalHttpBearerStore`).
pub fn libvlc_internal_http_bearer_store(
    libvlc: &mut LibVlcKeystore,
    origin: &str,
    realm: Option<&str>,
    scopes: &[&str],
    token: Option<&str>,
) -> VlcResult<()> {
    let Some(keystore) = libvlc.memory_keystore_mut() else {
        return Err(VlcError::Generic("memory keystore not initialized".to_owned()));
    };

    let url = VlcUrl::parse(origin)?;
    if !is_url_valid(&url) || url.port > u16::MAX as u32 {
        return Err(VlcError::Generic("invalid origin URL".to_owned()));
    }

    let mut port_buf = None;
    let Some((host_lower, base_values)) = bearer_values_init(&url, realm, &mut port_buf) else {
        return Err(VlcError::Generic("origin must be HTTPS".to_owned()));
    };
    let mut values = bearer_values_with_host(&host_lower, base_values);

    let mut i = 0;
    loop {
        values[VlcKeystoreKey::Scope.index()] = if i < scopes.len() {
            Some(scopes[i])
        } else {
            None
        };
        vlc_keystore_remove(keystore, &values);
        if let Some(tok) = token {
            vlc_keystore_store(keystore, &values, tok.as_bytes(), -1, Some(origin))?;
        }
        i += 1;
        if i >= scopes.len() {
            break;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct MockHost {
        libvlc: LibVlcKeystore,
        options: HashMap<String, String>,
        persistent: Option<VlcKeystore>,
        dialog_responses: Vec<DialogLoginResponse>,
        killed: bool,
    }

    impl MockHost {
        fn new() -> Self {
            let mut libvlc = LibVlcKeystore::default();
            libvlc.init().expect("memory keystore init");
            Self {
                libvlc,
                options: HashMap::new(),
                persistent: Some(VlcKeystore::new("mock-persistent", Box::new(MemoryKeystoreBackend::new()))),
                dialog_responses: Vec::new(),
                killed: false,
            }
        }
    }

    impl KeystoreHost for MockHost {
        fn var_inherit_string(&self, name: &str) -> Option<String> {
            self.options.get(name).cloned()
        }

        fn memory_keystore(&self) -> Option<&VlcKeystore> {
            self.libvlc.memory_keystore()
        }

        fn memory_keystore_mut(&mut self) -> Option<&mut VlcKeystore> {
            self.libvlc.memory_keystore_mut()
        }

        fn create_keystore(&mut self) -> Option<VlcKeystore> {
            self.persistent.take()
        }

        fn is_killed(&self) -> bool {
            self.killed
        }

        fn dialog_wait_login(
            &mut self,
            _allow_store: bool,
            _default_username: Option<&str>,
            _title: &str,
            _text: &str,
        ) -> DialogLoginResponse {
            if self.dialog_responses.is_empty() {
                DialogLoginResponse::default()
            } else {
                self.dialog_responses.remove(0)
            }
        }
    }

    #[test]
    fn test_protocol_default_ports_and_path_rules() {
        let https = VlcUrl::parse("https://Example.COM/media/video.mp4").unwrap();
        assert_eq!(protocol_set_port(&https).as_deref(), Some("443"));
        assert!(protocol_store_path(&https));
        assert!(!protocol_is_smb(&https));

        let custom = VlcUrl::parse("rtsp://cam.local:554/stream").unwrap();
        assert_eq!(protocol_set_port(&custom).as_deref(), Some("554"));
        assert!(protocol_store_path(&custom));

        let smb = VlcUrl::parse("smb://WORKGROUP;alice@nas.local/share/dir/movie.mkv").unwrap();
        assert_eq!(protocol_set_port(&smb).as_deref(), Some("445"));
        assert!(protocol_is_smb(&smb));
        assert!(protocol_store_path(&smb));
    }

    #[test]
    fn test_find_closest_path_prefix_matching() {
        let mut e_none = VlcKeystoreEntry::new();
        e_none.set_secret_str("root_pw");

        let mut e_short = VlcKeystoreEntry::new();
        e_short.set(VlcKeystoreKey::Path, Some("/media".to_owned()));
        e_short.set_secret_str("media_pw");

        let mut e_long = VlcKeystoreEntry::new();
        e_long.set(VlcKeystoreKey::Path, Some("/Media/Movies".to_owned()));
        e_long.set_secret_str("movies_pw");

        let entries = [e_none, e_short, e_long];
        let matched = find_closest_path(&entries, "/media/movies/sample%20film.mp4").unwrap();
        assert_eq!(matched.secret_as_str().as_deref(), Some("movies_pw"));

        let fallback = find_closest_path(&entries, "/other/path").unwrap();
        assert_eq!(fallback.secret_as_str().as_deref(), Some("root_pw"));
    }

    #[test]
    fn test_credential_resolution_smb_split_and_store() {
        let mut host = MockHost::new();
        let url = VlcUrl::parse("smb://CORP;jdoe@files.corp/videos/private/clip.mkv").unwrap();
        let mut cred = VlcCredential::new(url);

        host.dialog_responses.push(DialogLoginResponse {
            accepted: true,
            username: Some("CORP;jdoe".to_owned()),
            password: Some("hunter2".to_owned()),
            store: false,
        });

        cred.get(&mut host, None, None, Some("Auth"), Some("Enter credentials"))
            .expect("dialog credential resolution succeeds");
        assert_eq!(cred.realm.as_deref(), Some("CORP"));
        assert_eq!(cred.username.as_deref(), Some("jdoe"));
        assert_eq!(cred.password.as_deref(), Some("hunter2"));
        assert!(!cred.from_keystore);

        // Store into memory keystore (SMB truncates path to share "/videos")
        assert!(cred.store_credential(&mut host));

        let mut cred2 = VlcCredential::new(
            VlcUrl::parse("smb://files.corp/videos/other/file.mkv").unwrap(),
        );
        cred2
            .get(&mut host, None, None, None, None)
            .expect("found in memory keystore");
        assert!(cred2.from_keystore);
        assert_eq!(cred2.username.as_deref(), Some("jdoe"));
        assert_eq!(cred2.password.as_deref(), Some("hunter2"));
        assert_eq!(cred2.realm.as_deref(), Some("CORP"));

        cred.clean();
        cred2.clean();
    }

    #[test]
    fn test_http_bearer_store_and_scoped_lookup() {
        let mut host = MockHost::new();
        libvlc_internal_http_bearer_store(
            &mut host.libvlc,
            "https://API.Example.com/v1/stream",
            Some("vod"),
            &["read", "stream"],
            Some("tok_abc123"),
        )
        .expect("bearer token stored");

        let mut cred = VlcCredential::new(VlcUrl::parse("https://api.example.com/v1/play").unwrap());
        cred.realm = Some("vod".to_owned());
        cred.scopes = vec!["read".to_owned(), "stream".to_owned()];

        cred.get_bearer(&host).expect("scoped bearer lookup succeeds");
        assert_eq!(cred.token.as_deref(), Some("tok_abc123"));
        assert!(cred.from_keystore);

        // Removing with token=None clears matching scoped entries
        libvlc_internal_http_bearer_store(
            &mut host.libvlc,
            "https://api.example.com",
            Some("vod"),
            &["read"],
            None,
        )
        .expect("bearer token removed");

        assert!(vlc_credential_get_bearer(&mut cred, &host).is_err());

        // Unscoped bearer store & lookup (empty scopes slice)
        libvlc_internal_http_bearer_store(
            &mut host.libvlc,
            "https://api.example.com",
            None,
            &[],
            Some("tok_unscoped"),
        )
        .expect("unscoped bearer token stored");

        let mut unscoped_cred =
            VlcCredential::new(VlcUrl::parse("https://api.example.com/live").unwrap());
        unscoped_cred
            .get_bearer(&host)
            .expect("unscoped bearer lookup succeeds");
        assert_eq!(unscoped_cred.token.as_deref(), Some("tok_unscoped"));
    }

    #[test]
    fn test_keystore_store_validation_guards() {
        let mut ks = VlcKeystore::new_memory();
        let mut values = keystore_value_refs_init();
        values[VlcKeystoreKey::Protocol.index()] = Some("http");
        // Missing server must fail
        assert!(ks.store(&values, b"pw", -1, None).is_err());

        values[VlcKeystoreKey::Server.index()] = Some("example.com");
        values[VlcKeystoreKey::Port.index()] = Some("99999999999999999999999999999");
        // Overflowing port must fail
        assert!(ks.store(&values, b"pw", -1, None).is_err());

        values[VlcKeystoreKey::Port.index()] = Some("8080");
        // Zero secret length must fail
        assert!(ks.store(&values, b"pw", 0, None).is_err());
        // Valid store must succeed
        assert!(ks.store(&values, b"pw", -1, Some("label")).is_ok());
    }

    #[test]
    fn test_http_bearer_realm_and_unscoped_fallbacks() {
        let mut host = MockHost::new();

        // Store a bearer token for a specific realm "other"
        libvlc_internal_http_bearer_store(
            &mut host.libvlc,
            "https://media.example.com",
            Some("other"),
            &["read", "stream"],
            Some("tok_other_realm"),
        )
        .expect("other realm token stored");

        // Lookup for realm "vod" must NOT match realm "other"
        let mut cred =
            VlcCredential::new(VlcUrl::parse("https://media.example.com/live").unwrap());
        cred.realm = Some("vod".to_owned());
        cred.scopes = vec!["read".to_owned(), "stream".to_owned()];
        assert!(cred.get_bearer(&host).is_err());
        assert!(!cred.from_keystore);

        // Store an unscoped wildcard-realm token
        libvlc_internal_http_bearer_store(
            &mut host.libvlc,
            "https://media.example.com",
            None,
            &[],
            Some("tok_wildcard"),
        )
        .expect("wildcard token stored");

        // Scoped + realm-specific lookup falls back to wildcard realm & unscoped token
        cred.get_bearer(&host)
            .expect("fallback to wildcard unscoped token succeeds");
        assert_eq!(cred.token.as_deref(), Some("tok_wildcard"));
        assert!(cred.from_keystore);
    }
}
