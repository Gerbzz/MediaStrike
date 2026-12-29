//! Pure-Rust port of `videolan/vlc` `include/vlc_keystore.h`.
//!
//! Upstream provenance:
//! - File: `include/vlc_keystore.h` (`videolan/vlc`)
//! - Copyright (C) 2015-2016 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Declares the VLC keystore API (`VlcKeystore`, `VlcKeystoreEntry`,
//! `VlcKeystoreKey`, `VlcKeystoreBackend`), the credential lookup/storage
//! state machine (`VlcCredential`, `CredentialGetOrder`), HTTP bearer token
//! storage helpers, and keystore implementation utilities.

use std::fmt;

use crate::prelude::*;

/// Default keystore name (`VLC_KEYSTORE_NAME`).
pub const VLC_KEYSTORE_NAME: &str = "libVLC";

/// Total number of keys defined in [`VlcKeystoreKey`] (`KEY_MAX`).
pub const KEY_MAX: usize = 8;

/// List of keys that can be stored via the keystore API (`enum vlc_keystore_key`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(usize)]
pub enum VlcKeystoreKey {
    /// Transport or application protocol (e.g. `"http"`, `"https"`, `"smb"`).
    KeyProtocol = 0,
    /// Username associated with the credential.
    KeyUser = 1,
    /// Server hostname or IP address.
    KeyServer = 2,
    /// Resource path on the server.
    KeyPath = 3,
    /// Server port number as a decimal string.
    KeyPort = 4,
    /// Authentication realm or SMB domain.
    KeyRealm = 5,
    /// Authentication scheme (e.g. `"Basic"`, `"Digest"`, `"Bearer"`).
    KeyAuthtype = 6,
    /// Authorization scope for bearer/OAuth tokens.
    KeyScope = 7,
}

impl VlcKeystoreKey {
    /// All keystore keys in canonical index order.
    pub const ALL: [Self; KEY_MAX] = [
        Self::KeyProtocol,
        Self::KeyUser,
        Self::KeyServer,
        Self::KeyPath,
        Self::KeyPort,
        Self::KeyRealm,
        Self::KeyAuthtype,
        Self::KeyScope,
    ];

    /// Returns the array index corresponding to this key.
    #[inline]
    pub const fn as_index(self) -> usize {
        self as usize
    }

    /// Converts a raw index (`0..KEY_MAX`) back into a [`VlcKeystoreKey`].
    #[inline]
    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::KeyProtocol),
            1 => Some(Self::KeyUser),
            2 => Some(Self::KeyServer),
            3 => Some(Self::KeyPath),
            4 => Some(Self::KeyPort),
            5 => Some(Self::KeyRealm),
            6 => Some(Self::KeyAuthtype),
            7 => Some(Self::KeyScope),
            _ => None,
        }
    }

    /// Returns a canonical static string label for this key.
    #[inline]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::KeyProtocol => "protocol",
            Self::KeyUser => "user",
            Self::KeyServer => "server",
            Self::KeyPath => "path",
            Self::KeyPort => "port",
            Self::KeyRealm => "realm",
            Self::KeyAuthtype => "authtype",
            Self::KeyScope => "scope",
        }
    }
}

impl fmt::Display for VlcKeystoreKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Owned array of optional keystore key values (`char *ppsz_values[KEY_MAX]`).
pub type VlcKeystoreValues = [Option<String>; KEY_MAX];

/// Borrowed query slice of optional keystore key values (`const char *const ppsz_values[KEY_MAX]`).
pub type VlcKeystoreQuery<'a> = [Option<&'a str>; KEY_MAX];

/// Initializes a zeroed/empty [`VlcKeystoreValues`] array (`VLC_KEYSTORE_VALUES_INIT`).
#[inline]
pub const fn vlc_keystore_values_init() -> VlcKeystoreValues {
    [const { None }; KEY_MAX]
}

/// Initializes an empty [`VlcKeystoreQuery`] array with all keys set to `None`.
#[inline]
pub const fn vlc_keystore_query_init<'a>() -> VlcKeystoreQuery<'a> {
    [None; KEY_MAX]
}

/// Keystore entry returned by [`VlcKeystore::find`] (`struct vlc_keystore_entry`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcKeystoreEntry {
    /// Set of key/values. Any slot may be `None`.
    pub values: VlcKeystoreValues,
    /// Secret password or binary token bytes.
    pub secret: Vec<u8>,
}

impl Default for VlcKeystoreEntry {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcKeystoreEntry {
    /// Creates an empty keystore entry with all key slots unset.
    pub const fn new() -> Self {
        Self {
            values: vlc_keystore_values_init(),
            secret: Vec::new(),
        }
    }

    /// Sets the key value at `key`.
    pub fn set_value(&mut self, key: VlcKeystoreKey, value: Option<String>) {
        self.values[key.as_index()] = value;
    }

    /// Gets the key value at `key`, if present.
    pub fn get_value(&self, key: VlcKeystoreKey) -> Option<&str> {
        self.values[key.as_index()].as_deref()
    }

    /// Returns the secret bytes interpreted as UTF-8, if valid.
    pub fn secret_str(&self) -> Option<&str> {
        std::str::from_utf8(&self.secret).ok()
    }

    /// Sets the binary secret on this entry (`vlc_keystore_entry_set_secret`).
    pub fn set_secret(&mut self, secret: &[u8]) -> VlcResult<()> {
        self.wipe_secret();
        self.secret.extend_from_slice(secret);
        Ok(())
    }

    /// Sets a UTF-8 string secret on this entry.
    pub fn set_secret_str(&mut self, secret: &str) -> VlcResult<()> {
        self.set_secret(secret.as_bytes())
    }

    /// Releases and clears all values and secret bytes (`vlc_keystore_release_entry`).
    pub fn release(&mut self) {
        for slot in &mut self.values {
            *slot = None;
        }
        self.wipe_secret();
    }

    /// Returns `true` if every `Some(q)` in `query` equals this entry's value at that key.
    /// `None` slots in `query` act as wildcards.
    pub fn matches(&self, query: &VlcKeystoreQuery<'_>) -> bool {
        self.values
            .iter()
            .zip(query.iter())
            .all(|(entry_val, query_val)| match query_val {
                Some(q) => entry_val.as_deref() == Some(*q),
                None => true,
            })
    }

    /// Returns `true` if all key slots are identical to `other.values`.
    pub fn has_same_values(&self, other: &VlcKeystoreValues) -> bool {
        self.values == *other
    }

    fn wipe_secret(&mut self) {
        for byte in &mut self.secret {
            *byte = 0;
        }
        self.secret.clear();
    }
}

/// Free-function equivalent of `vlc_keystore_entry_set_secret()`.
pub fn vlc_keystore_entry_set_secret(
    entry: &mut VlcKeystoreEntry,
    secret: &[u8],
) -> VlcResult<()> {
    entry.set_secret(secret)
}

/// Free-function equivalent of `vlc_keystore_release_entry()`.
pub fn vlc_keystore_release_entry(entry: &mut VlcKeystoreEntry) {
    entry.release();
}

/// Free-function equivalent of `vlc_keystore_release_entries()`.
pub fn vlc_keystore_release_entries(entries: &mut Vec<VlcKeystoreEntry>) {
    for entry in entries.iter_mut() {
        entry.release();
    }
    entries.clear();
}

/// Backend module interface implemented by keystore providers (`pf_store`, `pf_find`, `pf_remove`).
pub trait VlcKeystoreBackend: Send + Sync {
    /// Stores a secret associated with `values` and an optional user-friendly `label`.
    fn store(
        &mut self,
        values: &VlcKeystoreQuery<'_>,
        secret: &[u8],
        label: Option<&str>,
    ) -> VlcResult<()>;

    /// Finds all entries matching `values` (`None` slots match any value).
    fn find(&mut self, values: &VlcKeystoreQuery<'_>) -> VlcResult<Vec<VlcKeystoreEntry>>;

    /// Removes all entries matching `values` and returns the number of removed entries.
    fn remove(&mut self, values: &VlcKeystoreQuery<'_>) -> VlcResult<usize>;
}

/// Stored record inside [`MemoryKeystoreBackend`].
#[derive(Debug, Clone, PartialEq, Eq)]
struct MemoryKeystoreRecord {
    entry: VlcKeystoreEntry,
    label: Option<String>,
}

/// In-memory keystore backend (`memory` keystore module).
#[derive(Debug, Default, Clone)]
pub struct MemoryKeystoreBackend {
    records: Vec<MemoryKeystoreRecord>,
}

impl MemoryKeystoreBackend {
    /// Creates an empty in-memory keystore backend.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of stored records.
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// Returns `true` if the keystore contains no records.
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}

impl VlcKeystoreBackend for MemoryKeystoreBackend {
    fn store(
        &mut self,
        values: &VlcKeystoreQuery<'_>,
        secret: &[u8],
        label: Option<&str>,
    ) -> VlcResult<()> {
        let mut owned_values = vlc_keystore_values_init();
        for (dst, src) in owned_values.iter_mut().zip(values.iter()) {
            *dst = src.map(str::to_owned);
        }

        if let Some(existing) = self
            .records
            .iter_mut()
            .find(|rec| rec.entry.has_same_values(&owned_values))
        {
            existing.entry.set_secret(secret)?;
            existing.label = label.map(str::to_owned);
            return Ok(());
        }

        let mut entry = VlcKeystoreEntry {
            values: owned_values,
            secret: Vec::new(),
        };
        entry.set_secret(secret)?;
        self.records.push(MemoryKeystoreRecord {
            entry,
            label: label.map(str::to_owned),
        });
        Ok(())
    }

    fn find(&mut self, values: &VlcKeystoreQuery<'_>) -> VlcResult<Vec<VlcKeystoreEntry>> {
        Ok(self
            .records
            .iter()
            .filter(|rec| rec.entry.matches(values))
            .map(|rec| rec.entry.clone())
            .collect())
    }

    fn remove(&mut self, values: &VlcKeystoreQuery<'_>) -> VlcResult<usize> {
        let before = self.records.len();
        self.records.retain_mut(|rec| {
            if rec.entry.matches(values) {
                rec.entry.release();
                false
            } else {
                true
            }
        });
        Ok(before - self.records.len())
    }
}

/// Persistent or in-memory VLC keystore instance (`struct vlc_keystore`).
pub struct VlcKeystore {
    /// Keystore instance name (defaults to [`VLC_KEYSTORE_NAME`]).
    pub name: String,
    backend: Box<dyn VlcKeystoreBackend>,
}

impl fmt::Debug for VlcKeystore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcKeystore")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl VlcKeystore {
    /// Creates a keystore backed by the provided [`VlcKeystoreBackend`] (`vlc_keystore_create`).
    pub fn create(backend: Box<dyn VlcKeystoreBackend>) -> Self {
        Self {
            name: VLC_KEYSTORE_NAME.to_owned(),
            backend,
        }
    }

    /// Creates a keystore backed by [`MemoryKeystoreBackend`].
    pub fn create_memory() -> Self {
        Self::create(Box::new(MemoryKeystoreBackend::new()))
    }

    /// Stores a binary secret associated with `values` (`vlc_keystore_store`).
    ///
    /// Both `values[KeyProtocol]` and `values[KeyServer]` must be non-empty strings.
    pub fn store(
        &mut self,
        values: &VlcKeystoreQuery<'_>,
        secret: &[u8],
        label: Option<&str>,
    ) -> VlcResult<()> {
        let protocol_ok = values[VlcKeystoreKey::KeyProtocol.as_index()]
            .is_some_and(|s| !s.is_empty());
        let server_ok = values[VlcKeystoreKey::KeyServer.as_index()]
            .is_some_and(|s| !s.is_empty());
        if !protocol_ok || !server_ok {
            return Err(VlcError::InvalidArg(
                "KEY_PROTOCOL and KEY_SERVER must be valid non-empty strings".into(),
            ));
        }
        self.backend.store(values, secret, label)
    }

    /// Stores a UTF-8 string secret associated with `values`
    /// (mirrors `i_secret_len < 0` NUL-terminated string handling in C).
    pub fn store_str(
        &mut self,
        values: &VlcKeystoreQuery<'_>,
        secret: &str,
        label: Option<&str>,
    ) -> VlcResult<()> {
        self.store(values, secret.as_bytes(), label)
    }

    /// Finds all entries matching `values` (`vlc_keystore_find`).
    pub fn find(&mut self, values: &VlcKeystoreQuery<'_>) -> VlcResult<Vec<VlcKeystoreEntry>> {
        self.backend.find(values)
    }

    /// Removes all entries matching `values` and returns the count removed (`vlc_keystore_remove`).
    pub fn remove(&mut self, values: &VlcKeystoreQuery<'_>) -> VlcResult<usize> {
        self.backend.remove(values)
    }

    /// Releases a keystore instance (`vlc_keystore_release`).
    pub fn release(self) {
        drop(self);
    }
}

/// Initializes an internal per-libvlc memory keystore (`libvlc_InternalKeystoreInit`).
pub fn libvlc_internal_keystore_init() -> VlcResult<VlcKeystore> {
    Ok(VlcKeystore::create_memory())
}

/// Cleans up an internal per-libvlc memory keystore (`libvlc_InternalKeystoreClean`).
pub fn libvlc_internal_keystore_clean(keystore: Option<VlcKeystore>) {
    if let Some(ks) = keystore {
        ks.release();
    }
}

/// Self-contained URL representation corresponding to the `vlc_url_t` fields
/// inspected by [`VlcCredential`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcCredentialUrl {
    pub protocol: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub path: Option<String>,
}

/// Internal lookup stage order for [`VlcCredential`] (`i_get_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CredentialGetOrder {
    #[default]
    GetFromUrl,
    GetFromOption,
    GetFromMemoryKeystore,
    GetFromKeystore,
    GetFromDialog,
}

impl CredentialGetOrder {
    /// Returns the next lookup stage in the credential state machine, if any.
    pub const fn next(self) -> Option<Self> {
        match self {
            Self::GetFromUrl => Some(Self::GetFromOption),
            Self::GetFromOption => Some(Self::GetFromMemoryKeystore),
            Self::GetFromMemoryKeystore => Some(Self::GetFromKeystore),
            Self::GetFromKeystore => Some(Self::GetFromDialog),
            Self::GetFromDialog => None,
        }
    }
}

/// Callback invoked when [`VlcCredential::get`] reaches [`CredentialGetOrder::GetFromDialog`].
///
/// Receives `(dialog_title, dialog_text, default_username)` and returns
/// `Some((username, password, store_permanently))`, or `None` if cancelled.
pub type CredentialDialogFn<'a> =
    &'a mut dyn FnMut(&str, &str, Option<&str>) -> Option<(String, String, bool)>;

/// Credential state machine for searching and storing usernames, passwords,
/// and bearer tokens (`struct vlc_credential`).
#[derive(Debug, Clone, Default)]
pub struct VlcCredential {
    /// URL to store or search.
    pub url: Option<VlcCredentialUrl>,
    /// HTTP realm or SMB domain to search; may be overridden after `get()`.
    pub realm: Option<String>,
    /// HTTP authtype to search; may be overridden after `get()`.
    pub authtype: Option<String>,
    /// Valid when `get()` returns `Ok(())`.
    pub username: Option<String>,
    /// Valid when `get()` returns `Ok(())`.
    pub password: Option<String>,
    /// Valid when `get_bearer()` returns `Ok(())`.
    pub token: Option<String>,
    /// Scopes the bearer token must be matched/stored with.
    pub scopes: Vec<String>,

    /* internal */
    get_order: CredentialGetOrder,
    entries: Vec<VlcKeystoreEntry>,
    entry_index: usize,
    bearer_entries: Vec<VlcKeystoreEntry>,
    split_domain: Option<String>,
    var_username: Option<String>,
    var_password: Option<String>,
    dialog_username: Option<String>,
    dialog_password: Option<String>,
    from_keystore: bool,
    store: bool,
}

impl VlcCredential {
    /// Initializes a [`VlcCredential`] struct (`vlc_credential_init`).
    pub fn init(url: Option<VlcCredentialUrl>) -> Self {
        Self {
            url,
            get_order: CredentialGetOrder::GetFromUrl,
            ..Self::default()
        }
    }

    /// Cleans up and zeroizes sensitive credential state (`vlc_credential_clean`).
    pub fn clean(&mut self) {
        self.url = None;
        self.realm = None;
        self.authtype = None;
        self.username = None;
        wipe_opt_string(&mut self.password);
        wipe_opt_string(&mut self.token);
        self.scopes.clear();
        self.get_order = CredentialGetOrder::GetFromUrl;
        vlc_keystore_release_entries(&mut self.entries);
        self.entry_index = 0;
        vlc_keystore_release_entries(&mut self.bearer_entries);
        self.split_domain = None;
        self.var_username = None;
        wipe_opt_string(&mut self.var_password);
        self.dialog_username = None;
        wipe_opt_string(&mut self.dialog_password);
        self.from_keystore = false;
        self.store = false;
    }

    /// Returns the current stage in the credential lookup state machine.
    pub const fn current_stage(&self) -> CredentialGetOrder {
        self.get_order
    }

    /// Returns `true` if the current credential originated from a keystore.
    pub const fn is_from_keystore(&self) -> bool {
        self.from_keystore
    }

    /// Searches for a username/password pair across URL, VLC options, memory keystore,
    /// permanent keystore, and interactive dialog (`vlc_credential_get`).
    ///
    /// Can be called repeatedly when authentication fails to advance through remaining
    /// candidates. If `dialog_title` is `None`, permanent keystore and dialog stages
    /// are skipped.
    pub fn get(
        &mut self,
        option_username: Option<&str>,
        option_password: Option<&str>,
        mut memory_keystore: Option<&mut VlcKeystore>,
        mut permanent_keystore: Option<&mut VlcKeystore>,
        dialog_title: Option<&str>,
        dialog_text: Option<&str>,
        mut dialog_cb: Option<CredentialDialogFn<'_>>,
    ) -> VlcResult<()> {
        loop {
            match self.get_order {
                CredentialGetOrder::GetFromUrl => {
                    self.get_order = CredentialGetOrder::GetFromOption;
                    if let Some(url) = self.url.clone() {
                        if let Some(raw_user) = url.username {
                            let (domain, user) = split_domain_user(&raw_user);
                            if self.realm.is_none()
                                && domain.is_some()
                            {
                                let d = domain.unwrap();
                                self.split_domain = Some(d.clone());
                                self.realm = Some(d);
                            }
                            if let Some(pass) = url.password {
                                self.username = Some(user);
                                self.password = Some(pass);
                                self.from_keystore = false;
                                self.store = false;
                                return Ok(());
                            }
                            self.var_username = Some(user);
                        }
                    }
                }
                CredentialGetOrder::GetFromOption => {
                    self.get_order = CredentialGetOrder::GetFromMemoryKeystore;
                    if let Some(opt_user) = option_username {
                        self.var_username = Some(opt_user.to_owned());
                    }
                    if let Some(opt_pass) = option_password {
                        self.var_password = Some(opt_pass.to_owned());
                    }
                    if let (Some(u), Some(p)) = (option_username, option_password) {
                        self.username = Some(u.to_owned());
                        self.password = Some(p.to_owned());
                        self.from_keystore = false;
                        self.store = false;
                        return Ok(());
                    }
                }
                CredentialGetOrder::GetFromMemoryKeystore => {
                    if self.entries.is_empty() {
                        if let Some(ks) = memory_keystore.as_deref_mut() {
                            self.entries = self.find_matching_entries(ks)?;
                            self.entry_index = 0;
                        }
                    }
                    if self.try_take_next_entry() {
                        return Ok(());
                    }
                    vlc_keystore_release_entries(&mut self.entries);
                    self.entry_index = 0;
                    self.get_order = CredentialGetOrder::GetFromKeystore;
                }
                CredentialGetOrder::GetFromKeystore => {
                    if dialog_title.is_none() {
                        return Err(VlcError::NotFound(
                            "no credential found and dialog/permanent keystore disabled".into(),
                        ));
                    }
                    if self.entries.is_empty() {
                        if let Some(ks) = permanent_keystore.as_deref_mut() {
                            self.entries = self.find_matching_entries(ks)?;
                            self.entry_index = 0;
                        }
                    }
                    if self.try_take_next_entry() {
                        return Ok(());
                    }
                    vlc_keystore_release_entries(&mut self.entries);
                    self.entry_index = 0;
                    self.get_order = CredentialGetOrder::GetFromDialog;
                }
                CredentialGetOrder::GetFromDialog => {
                    let Some(title) = dialog_title else {
                        return Err(VlcError::NotFound("dialog disabled".into()));
                    };
                    let Some(cb) = dialog_cb.as_deref_mut() else {
                        return Err(VlcError::NotFound("no dialog handler available".into()));
                    };
                    let text = dialog_text.unwrap_or("");
                    let default_user = self.var_username.as_deref().or_else(|| {
                        self.url.as_ref().and_then(|u| u.username.as_deref())
                    });
                    if let Some((user, pass, store_perm)) = cb(title, text, default_user) {
                        self.dialog_username = Some(user.clone());
                        self.dialog_password = Some(pass.clone());
                        self.username = Some(user);
                        self.password = Some(pass);
                        self.from_keystore = false;
                        self.store = store_perm;
                        return Ok(());
                    }
                    return Err(VlcError::NotFound("credential dialog cancelled".into()));
                }
            }
        }
    }

    /// Stores the last credential returned by [`Self::get`] (`vlc_credential_store`).
    ///
    /// Returns `true` if the credential was stored or originated from a keystore,
    /// `false` otherwise.
    pub fn store(
        &mut self,
        memory_keystore: Option<&mut VlcKeystore>,
        permanent_keystore: Option<&mut VlcKeystore>,
        label: Option<&str>,
    ) -> bool {
        if self.from_keystore {
            return true;
        }
        let (Some(user), Some(pass), Some(url)) = (
            self.username.as_deref(),
            self.password.as_deref(),
            self.url.as_ref(),
        ) else {
            return false;
        };
        let (Some(protocol), Some(server)) = (url.protocol.as_deref(), url.host.as_deref()) else {
            return false;
        };
        if protocol.is_empty() || server.is_empty() {
            return false;
        }

        let port_str = url.port.map(|p| p.to_string());
        let mut query = vlc_keystore_query_init();
        query[VlcKeystoreKey::KeyProtocol.as_index()] = Some(protocol);
        query[VlcKeystoreKey::KeyServer.as_index()] = Some(server);
        query[VlcKeystoreKey::KeyUser.as_index()] = Some(user);
        query[VlcKeystoreKey::KeyPath.as_index()] = url.path.as_deref();
        query[VlcKeystoreKey::KeyPort.as_index()] = port_str.as_deref();
        query[VlcKeystoreKey::KeyRealm.as_index()] = self.realm.as_deref();
        query[VlcKeystoreKey::KeyAuthtype.as_index()] = self.authtype.as_deref();

        let mut stored = false;
        if let Some(mem_ks) = memory_keystore {
            if mem_ks.store_str(&query, pass, label).is_ok() {
                stored = true;
            }
        }
        if self.store {
            if let Some(perm_ks) = permanent_keystore {
                if perm_ks.store_str(&query, pass, label).is_ok() {
                    stored = true;
                }
            }
        }
        stored
    }

    /// Looks up a bearer token matching the URL, realm, and scopes set on this credential
    /// (`vlc_credential_get_bearer`).
    pub fn get_bearer(&mut self, keystore: &mut VlcKeystore) -> VlcResult<()> {
        let Some(url) = self.url.as_ref() else {
            return Err(VlcError::InvalidArg("credential URL is unset".into()));
        };
        let port_str = url.port.map(|p| p.to_string());
        let mut query = vlc_keystore_query_init();
        query[VlcKeystoreKey::KeyProtocol.as_index()] = url.protocol.as_deref();
        query[VlcKeystoreKey::KeyServer.as_index()] = url.host.as_deref();
        query[VlcKeystoreKey::KeyPort.as_index()] = port_str.as_deref();
        // Leave KeyRealm and KeyScope unset in the query so stored wildcard entries
        // (realm = None or scope = None) are returned and matched below.
        query[VlcKeystoreKey::KeyAuthtype.as_index()] = Some("Bearer");

        let candidates = keystore.find(&query)?;
        vlc_keystore_release_entries(&mut self.bearer_entries);
        wipe_opt_string(&mut self.token);

        let mut best: Option<(u8, String, VlcKeystoreEntry)> = None;
        for entry in candidates {
            let realm_score = match (
                self.realm.as_deref(),
                entry.get_value(VlcKeystoreKey::KeyRealm),
            ) {
                (Some(req), Some(ent)) if req == ent => 2u8,
                (Some(_), Some(_)) => continue,
                (None, None) => 2u8,
                (_, None) | (None, Some(_)) => 0u8,
            };
            let scope_score = if self.scopes.is_empty() {
                match entry.get_value(VlcKeystoreKey::KeyScope) {
                    None => 1u8,
                    Some(_) => 0u8,
                }
            } else {
                match entry.get_value(VlcKeystoreKey::KeyScope) {
                    Some(entry_scope) if self.scopes.iter().any(|s| s == entry_scope) => 1u8,
                    Some(_) => continue,
                    None => 0u8,
                }
            };
            let score = realm_score + scope_score;
            if let Some(tok) = entry.secret_str().map(str::to_owned) {
                if best
                    .as_ref()
                    .is_none_or(|(best_score, _, _)| score > *best_score)
                {
                    best = Some((score, tok, entry));
                }
            }
        }

        if let Some((_, tok, entry)) = best {
            self.token = Some(tok);
            self.bearer_entries.push(entry);
            return Ok(());
        }

        Err(VlcError::NotFound("matching bearer token not found".into()))
    }

    fn find_matching_entries(&self, keystore: &mut VlcKeystore) -> VlcResult<Vec<VlcKeystoreEntry>> {
        let Some(url) = self.url.as_ref() else {
            return Ok(Vec::new());
        };
        let port_str = url.port.map(|p| p.to_string());
        let mut query = vlc_keystore_query_init();
        query[VlcKeystoreKey::KeyProtocol.as_index()] = url.protocol.as_deref();
        query[VlcKeystoreKey::KeyServer.as_index()] = url.host.as_deref();
        query[VlcKeystoreKey::KeyPort.as_index()] = port_str.as_deref();
        query[VlcKeystoreKey::KeyPath.as_index()] = url.path.as_deref();
        query[VlcKeystoreKey::KeyRealm.as_index()] = self.realm.as_deref();
        query[VlcKeystoreKey::KeyAuthtype.as_index()] = self.authtype.as_deref();
        query[VlcKeystoreKey::KeyUser.as_index()] = self
            .var_username
            .as_deref()
            .or(url.username.as_deref());
        keystore.find(&query)
    }

    fn try_take_next_entry(&mut self) -> bool {
        while self.entry_index < self.entries.len() {
            let entry = &self.entries[self.entry_index];
            self.entry_index += 1;
            if let (Some(user), Some(pass)) = (
                entry.get_value(VlcKeystoreKey::KeyUser),
                entry.secret_str(),
            ) {
                self.username = Some(user.to_owned());
                self.password = Some(pass.to_owned());
                self.from_keystore = true;
                self.store = false;
                return true;
            }
        }
        false
    }
}

/// Stores or removes a bearer token for an HTTPS origin URL in the per-libvlc
/// memory keystore (`libvlc_InternalHttpBearerStore`).
///
/// The token replaces, scope by scope, any token previously stored for the same
/// origin and realm. `realm = None` matches any realm and an empty `scopes` slice
/// matches any scope, so a token stored with neither replaces all tokens of the origin.
///
/// If `token` is `None`, the matching tokens are removed.
pub fn libvlc_internal_http_bearer_store(
    keystore: &mut VlcKeystore,
    origin: &str,
    realm: Option<&str>,
    scopes: &[&str],
    token: Option<&str>,
) -> VlcResult<()> {
    let (protocol, server, port_str) = parse_origin(origin)?;

    let mut base_query = vlc_keystore_query_init();
    base_query[VlcKeystoreKey::KeyProtocol.as_index()] = Some(protocol);
    base_query[VlcKeystoreKey::KeyServer.as_index()] = Some(server);
    base_query[VlcKeystoreKey::KeyPort.as_index()] = port_str;
    base_query[VlcKeystoreKey::KeyRealm.as_index()] = realm;
    base_query[VlcKeystoreKey::KeyAuthtype.as_index()] = Some("Bearer");

    if scopes.is_empty() {
        keystore.remove(&base_query)?;
        if let Some(tok) = token {
            keystore.store_str(&base_query, tok, Some(origin))?;
        }
    } else {
        for &scope in scopes {
            let mut scoped_query = base_query;
            scoped_query[VlcKeystoreKey::KeyScope.as_index()] = Some(scope);
            keystore.remove(&scoped_query)?;
            if let Some(tok) = token {
                keystore.store_str(&scoped_query, tok, Some(origin))?;
            }
        }
    }
    Ok(())
}

fn parse_origin(origin: &str) -> VlcResult<(&str, &str, Option<&str>)> {
    let Some((protocol, rest)) = origin.split_once("://") else {
        return Err(VlcError::InvalidArg("origin missing scheme".into()));
    };
    let authority = rest.split('/').next().unwrap_or(rest);
    if protocol.is_empty() || authority.is_empty() {
        return Err(VlcError::InvalidArg("invalid origin URL".into()));
    }
    if let Some(after_bracket) = authority.strip_prefix('[') {
        let Some((host, tail)) = after_bracket.split_once(']') else {
            return Err(VlcError::InvalidArg("unclosed IPv6 host in origin".into()));
        };
        let port = tail.strip_prefix(':').filter(|p| !p.is_empty());
        if host.is_empty() {
            return Err(VlcError::InvalidArg("empty host in origin".into()));
        }
        return Ok((protocol, host, port));
    }
    if let Some((host, port)) = authority.rsplit_once(':') {
        if host.is_empty() {
            return Err(VlcError::InvalidArg("empty host in origin".into()));
        }
        return Ok((protocol, host, Some(port).filter(|p| !p.is_empty())));
    }
    Ok((protocol, authority, None))
}

fn split_domain_user(raw_user: &str) -> (Option<String>, String) {
    if let Some((domain, user)) = raw_user.split_once('\\') {
        if !domain.is_empty() {
            return (Some(domain.to_owned()), user.to_owned());
        }
    }
    if let Some((domain, user)) = raw_user.split_once(';') {
        if !domain.is_empty() {
            return (Some(domain.to_owned()), user.to_owned());
        }
    }
    (None, raw_user.to_owned())
}

fn wipe_opt_string(opt: &mut Option<String>) {
    if let Some(mut s) = opt.take() {
        zero_and_clear_string(&mut s);
    }
}

fn zero_and_clear_string(s: &mut String) {
    let len = s.len();
    s.replace_range(.., &"\0".repeat(len));
    s.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keystore_key_indices_and_init() {
        assert_eq!(KEY_MAX, 8);
        assert_eq!(VLC_KEYSTORE_NAME, "libVLC");
        for (idx, key) in VlcKeystoreKey::ALL.iter().enumerate() {
            assert_eq!(key.as_index(), idx);
            assert_eq!(VlcKeystoreKey::from_index(idx), Some(*key));
        }
        assert_eq!(VlcKeystoreKey::from_index(KEY_MAX), None);

        let vals = vlc_keystore_values_init();
        assert!(vals.iter().all(Option::is_none));
    }

    #[test]
    fn entry_secret_release_and_wildcard_matching() {
        let mut entry = VlcKeystoreEntry::new();
        entry.set_value(VlcKeystoreKey::KeyProtocol, Some("https".into()));
        entry.set_value(VlcKeystoreKey::KeyServer, Some("media.example.org".into()));
        entry.set_value(VlcKeystoreKey::KeyUser, Some("alice".into()));
        entry.set_secret_str("s3cr3t").unwrap();

        assert_eq!(entry.secret_str(), Some("s3cr3t"));

        let mut wildcard_query = vlc_keystore_query_init();
        wildcard_query[VlcKeystoreKey::KeyProtocol.as_index()] = Some("https");
        assert!(entry.matches(&wildcard_query));

        wildcard_query[VlcKeystoreKey::KeyUser.as_index()] = Some("bob");
        assert!(!entry.matches(&wildcard_query));

        vlc_keystore_release_entry(&mut entry);
        assert!(entry.values.iter().all(Option::is_none));
        assert!(entry.secret.is_empty());
    }

    #[test]
    fn keystore_store_find_remove_and_validation() {
        let mut ks = libvlc_internal_keystore_init().unwrap();

        let mut invalid = vlc_keystore_query_init();
        invalid[VlcKeystoreKey::KeyProtocol.as_index()] = Some("http");
        assert!(matches!(
            ks.store_str(&invalid, "pw", None),
            Err(VlcError::InvalidArg(_))
        ));

        let mut query = vlc_keystore_query_init();
        query[VlcKeystoreKey::KeyProtocol.as_index()] = Some("smb");
        query[VlcKeystoreKey::KeyServer.as_index()] = Some("nas.local");
        query[VlcKeystoreKey::KeyUser.as_index()] = Some("neil");
        ks.store_str(&query, "hunter2", Some("NAS")).unwrap();

        let mut search = vlc_keystore_query_init();
        search[VlcKeystoreKey::KeyServer.as_index()] = Some("nas.local");
        let mut found = ks.find(&search).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].secret_str(), Some("hunter2"));
        vlc_keystore_release_entries(&mut found);
        assert!(found.is_empty());

        let removed = ks.remove(&search).unwrap();
        assert_eq!(removed, 1);
        assert!(ks.find(&search).unwrap().is_empty());

        libvlc_internal_keystore_clean(Some(ks));
    }

    #[test]
    fn credential_lookup_state_machine_and_storage() {
        let mut mem_ks = VlcKeystore::create_memory();
        let mut perm_ks = VlcKeystore::create_memory();

        let url = VlcCredentialUrl {
            protocol: Some("http".into()),
            host: Some("stream.example.com".into()),
            port: Some(8080),
            ..Default::default()
        };
        let mut cred = VlcCredential::init(Some(url));
        cred.realm = Some("Media".into());

        // Dialog supplies credentials and requests permanent storage.
        let mut dialog = |_title: &str, _text: &str, _default_user: Option<&str>| {
            Some(("viewer".to_owned(), "pass123".to_owned(), true))
        };
        cred.get(
            None,
            None,
            Some(&mut mem_ks),
            Some(&mut perm_ks),
            Some("Login"),
            Some("Enter credentials"),
            Some(&mut dialog),
        )
        .unwrap();

        assert_eq!(cred.username.as_deref(), Some("viewer"));
        assert_eq!(cred.password.as_deref(), Some("pass123"));
        assert_eq!(cred.current_stage(), CredentialGetOrder::GetFromDialog);
        assert!(cred.store(Some(&mut mem_ks), Some(&mut perm_ks), Some("Stream")));

        // Subsequent lookup without dialog finds it in the memory keystore.
        let mut cred2 = VlcCredential::init(cred.url.clone());
        cred2.realm = Some("Media".into());
        cred2
            .get(None, None, Some(&mut mem_ks), None, None, None, None)
            .unwrap();
        assert_eq!(cred2.username.as_deref(), Some("viewer"));
        assert_eq!(cred2.password.as_deref(), Some("pass123"));
        assert!(cred2.is_from_keystore());

        cred.clean();
        cred2.clean();
    }

    #[test]
    fn bearer_token_store_replace_and_remove() {
        let mut ks = VlcKeystore::create_memory();

        libvlc_internal_http_bearer_store(
            &mut ks,
            "https://api.example.com:8443",
            Some("API"),
            &["read", "write"],
            Some("tok_v1"),
        )
        .unwrap();

        let mut cred = VlcCredential::init(Some(VlcCredentialUrl {
            protocol: Some("https".into()),
            host: Some("api.example.com".into()),
            port: Some(8443),
            ..Default::default()
        }));
        cred.realm = Some("API".into());
        cred.scopes = vec!["write".into()];
        cred.get_bearer(&mut ks).unwrap();
        assert_eq!(cred.token.as_deref(), Some("tok_v1"));

        // Mismatched realm must not match a realm-scoped token.
        cred.realm = Some("OTHER".into());
        assert!(matches!(cred.get_bearer(&mut ks), Err(VlcError::NotFound(_))));
        cred.realm = Some("API".into());

        // Replace all scopes on the origin with a realm-less, scope-less token.
        libvlc_internal_http_bearer_store(
            &mut ks,
            "https://api.example.com:8443",
            None,
            &[],
            Some("tok_v2"),
        )
        .unwrap();
        cred.get_bearer(&mut ks).unwrap();
        assert_eq!(cred.token.as_deref(), Some("tok_v2"));

        // Exact realm/scope token takes precedence over wildcard token.
        libvlc_internal_http_bearer_store(
            &mut ks,
            "https://api.example.com:8443",
            Some("API"),
            &["write"],
            Some("tok_v3_exact"),
        )
        .unwrap();
        cred.get_bearer(&mut ks).unwrap();
        assert_eq!(cred.token.as_deref(), Some("tok_v3_exact"));

        // Remove all matching tokens.
        libvlc_internal_http_bearer_store(
            &mut ks,
            "https://api.example.com:8443",
            None,
            &[],
            None,
        )
        .unwrap();
        assert!(matches!(cred.get_bearer(&mut ks), Err(VlcError::NotFound(_))));
    }
}
