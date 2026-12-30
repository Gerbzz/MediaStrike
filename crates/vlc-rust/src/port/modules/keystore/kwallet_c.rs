//! Pure-Rust port of `videolan/vlc` `modules/keystore/kwallet.c`.
//!
//! Upstream provenance:
//! - Source file: `modules/keystore/kwallet.c` (~1338 LOC)
//! - Copyright © 2015-2016 VLC authors, VideoLAN and VideoLabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! KWallet is the KDE keyring daemon (`org.kde.kwalletd5` / `org.kde.kwalletd`) accessed
//! over session D-Bus via the `org.kde.KWallet` interface. Secrets are stored in the
//! `"libVLC"` folder (`VLC_KEYSTORE_NAME`) as Base64-encoded binary payloads keyed by
//! structured URLs encoding protocol, user, server, port, path, Base64-encoded realm,
//! and Base64-encoded authtype.

use std::collections::BTreeMap;
use std::fmt;

use crate::prelude::*;

/// Default keystore folder name (`VLC_KEYSTORE_NAME` in `include/vlc_keystore.h`).
pub const VLC_KEYSTORE_NAME: &str = "libVLC";

/// KWallet folder used by VLC (`psz_folder`).
pub const KWALLET_FOLDER: &str = VLC_KEYSTORE_NAME;

/// KWallet D-Bus interface name (`psz_kwallet_interface`).
pub const KWALLET_INTERFACE: &str = "org.kde.KWallet";

/// Prefix for per-instance D-Bus well-known names (`DBUS_INSTANCE_PREFIX`).
pub const DBUS_INSTANCE_PREFIX: &str = "instance";

/// Base D-Bus application identifier (`KWALLET_APP_ID`).
pub const KWALLET_APP_ID: &str = "org.videolan.kwallet";

/// Maximum number of concurrent D-Bus poll watches (`MAX_WATCHES`).
pub const MAX_WATCHES: usize = 2;

/// Maximum instance suffix tried when requesting a D-Bus name (`0..=99`).
pub const MAX_DBUS_INSTANCE_INDEX: u32 = 99;

/// Number of key slots in `vlc_keystore_entry` (`KEY_MAX`).
pub const KEY_MAX: usize = 8;

/// Standard D-Bus daemon service and interface name.
pub const DBUS_SERVICE_NAME: &str = "org.freedesktop.DBus";

/// Standard D-Bus daemon object path.
pub const DBUS_SERVICE_PATH: &str = "/";

/// D-Bus reply code indicating primary ownership was granted.
pub const DBUS_REQUEST_NAME_REPLY_PRIMARY_OWNER: u32 = 1;

/// D-Bus reply code indicating the name already has an owner.
pub const DBUS_REQUEST_NAME_REPLY_EXISTS: u32 = 3;

/// Available KWallet daemon service backends (`enum serviceId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(usize)]
pub enum ServiceId {
    /// KDE Frameworks 5 KWallet daemon (`org.kde.kwalletd5`).
    KWallet5 = 0,
    /// Legacy KDE4 KWallet daemon (`org.kde.kwalletd`).
    KWallet = 1,
}

impl ServiceId {
    /// Total number of known KWallet services (`SERVICE_MAX`).
    pub const COUNT: usize = 2;

    /// Ordered list of services probed during initialization.
    pub const ALL: [Self; Self::COUNT] = [Self::KWallet5, Self::KWallet];

    /// D-Bus well-known service address (`ppsz_sAddr`).
    pub const fn dbus_address(self) -> &'static str {
        match self {
            Self::KWallet5 => "org.kde.kwalletd5",
            Self::KWallet => "org.kde.kwalletd",
        }
    }

    /// D-Bus object path (`ppsz_sPath`).
    pub const fn dbus_path(self) -> &'static str {
        match self {
            Self::KWallet5 => "/modules/kwalletd5",
            Self::KWallet => "/modules/kwalletd",
        }
    }
}

/// Keystore attribute slots (`enum vlc_keystore_key`).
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
    /// All key slots in canonical index order.
    pub const ALL: [Self; KEY_MAX] = [
        Self::Protocol,
        Self::User,
        Self::Server,
        Self::Path,
        Self::Port,
        Self::Realm,
        Self::Authtype,
        Self::Scope,
    ];
}

/// Fixed-size array of optional keystore key values (`ppsz_values[KEY_MAX]`).
pub type KeystoreValues = [Option<String>; KEY_MAX];

/// Construct an empty `KeystoreValues` array (`VLC_KEYSTORE_VALUES_INIT`).
pub fn empty_keystore_values() -> KeystoreValues {
    std::array::from_fn(|_| None)
}

/// Keystore entry returned by `find` (`struct vlc_keystore_entry`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct KeystoreEntry {
    pub values: KeystoreValues,
    pub secret: Vec<u8>,
}

impl Default for KeystoreEntry {
    fn default() -> Self {
        Self::new()
    }
}

impl KeystoreEntry {
    /// Create an empty keystore entry.
    pub fn new() -> Self {
        Self {
            values: empty_keystore_values(),
            secret: Vec::new(),
        }
    }

    /// Set the raw secret payload (`vlc_keystore_entry_set_secret`).
    pub fn set_secret(&mut self, secret: &[u8]) {
        self.secret.clear();
        self.secret.extend_from_slice(secret);
    }

    /// Clear all values and zeroize/drop the secret bytes (`vlc_keystore_release_entry`).
    pub fn release(&mut self) {
        for slot in &mut self.values {
            *slot = None;
        }
        for byte in &mut self.secret {
            *byte = 0;
        }
        self.secret.clear();
    }

    /// Borrow a specific key slot.
    pub fn get(&self, key: KeystoreKey) -> Option<&str> {
        self.values[key as usize].as_deref()
    }

    /// Set a specific key slot.
    pub fn set(&mut self, key: KeystoreKey, value: Option<String>) {
        self.values[key as usize] = value;
    }
}

/// D-Bus watch readiness flags mirroring `DBUS_WATCH_*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DbusWatchFlags(pub u32);

impl DbusWatchFlags {
    pub const READABLE: u32 = 1 << 0;
    pub const WRITABLE: u32 = 1 << 1;
    pub const ERROR: u32 = 1 << 2;
    pub const HANGUP: u32 = 1 << 3;

    pub const fn contains(self, flag: u32) -> bool {
        (self.0 & flag) != 0
    }
}

/// Poll event mask mirroring `POLLIN` / `POLLOUT` / `POLLERR` / `POLLHUP`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PollEvents(pub u16);

impl PollEvents {
    pub const IN: u16 = 0x0001;
    pub const OUT: u16 = 0x0004;
    pub const ERR: u16 = 0x0008;
    pub const HUP: u16 = 0x0010;
}

/// Poll descriptor state corresponding to `struct vlc_dbus_watch_data`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcDbusWatchData {
    pub fd: i32,
    pub events: u16,
    pub revents: u16,
    pub watch_id: Option<u64>,
    pub enabled: bool,
}

impl Default for VlcDbusWatchData {
    fn default() -> Self {
        Self {
            fd: -1,
            events: 0,
            revents: 0,
            watch_id: None,
            enabled: false,
        }
    }
}

/// Convert `DbusWatchFlags` into poll event bits (`vlc_dbus_watch_get_poll_events`).
pub const fn vlc_dbus_watch_get_poll_events(flags: DbusWatchFlags) -> u16 {
    let mut events = 0u16;
    if flags.contains(DbusWatchFlags::READABLE) {
        events |= PollEvents::IN;
    }
    if flags.contains(DbusWatchFlags::WRITABLE) {
        events |= PollEvents::OUT;
    }
    events
}

/// Convert poll `revents` back into `DbusWatchFlags` (lines 446-455 of `kwallet.c`).
pub const fn poll_revents_to_dbus_flags(revents: u16) -> DbusWatchFlags {
    let mut flags = 0u32;
    if (revents & PollEvents::IN) != 0 {
        flags |= DbusWatchFlags::READABLE;
    }
    if (revents & PollEvents::OUT) != 0 {
        flags |= DbusWatchFlags::WRITABLE;
    }
    if (revents & PollEvents::HUP) != 0 {
        flags |= DbusWatchFlags::HANGUP;
    }
    if (revents & PollEvents::ERR) != 0 {
        flags |= DbusWatchFlags::ERROR;
    }
    DbusWatchFlags(flags)
}

/// Fixed-size watch table managing up to `MAX_WATCHES` active D-Bus file descriptors.
#[derive(Debug, Clone, Default)]
pub struct DbusWatchTable {
    slots: [VlcDbusWatchData; MAX_WATCHES],
}

impl DbusWatchTable {
    pub fn new() -> Self {
        Self::default()
    }

    /// Find an existing slot for `watch_id` or the first free slot (`vlc_dbus_watch_get_data`).
    fn find_or_alloc_slot(&mut self, watch_id: u64) -> Option<&mut VlcDbusWatchData> {
        if let Some(idx) = self.slots.iter().position(|s| s.watch_id == Some(watch_id)) {
            return Some(&mut self.slots[idx]);
        }
        self.slots.iter_mut().find(|s| s.watch_id.is_none())
    }

    /// Register a watch (`vlc_dbus_watch_add_function`).
    pub fn add_watch(
        &mut self,
        watch_id: u64,
        fd: i32,
        flags: DbusWatchFlags,
        enabled: bool,
    ) -> bool {
        let Some(slot) = self.find_or_alloc_slot(watch_id) else {
            return false;
        };
        let mut events = PollEvents::HUP | PollEvents::ERR;
        if enabled {
            events |= vlc_dbus_watch_get_poll_events(flags);
        }
        slot.fd = fd;
        slot.events = events;
        slot.revents = 0;
        slot.watch_id = Some(watch_id);
        slot.enabled = enabled;
        true
    }

    /// Toggle a watch's poll mask (`vlc_dbus_watch_toggled_function`).
    pub fn toggle_watch(&mut self, watch_id: u64, flags: DbusWatchFlags, enabled: bool) -> bool {
        let Some(slot) = self.slots.iter_mut().find(|s| s.watch_id == Some(watch_id)) else {
            return false;
        };
        let mask = vlc_dbus_watch_get_poll_events(flags);
        if enabled {
            slot.events |= mask;
        } else {
            slot.events &= !mask;
        }
        slot.enabled = enabled;
        true
    }

    /// Count active pollable descriptors.
    pub fn active_count(&self) -> usize {
        self.slots.iter().take_while(|s| s.fd != -1).count()
    }

    /// Return slice of slots.
    pub fn slots(&self) -> &[VlcDbusWatchData; MAX_WATCHES] {
        &self.slots
    }
}

/// Standard RFC 4648 Base64 alphabet.
const B64_ENCODE_TABLE: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Encode binary bytes as standard Base64 (`vlc_b64_encode_binary`).
pub fn vlc_b64_encode_binary(input: &[u8]) -> String {
    if input.is_empty() {
        return String::new();
    }
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(B64_ENCODE_TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(B64_ENCODE_TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64_ENCODE_TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(B64_ENCODE_TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn b64_val(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

/// Decode Base64 string into binary bytes (`vlc_b64_decode_binary`).
pub fn vlc_b64_decode_binary(input: &str) -> VlcResult<Vec<u8>> {
    let bytes: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    if bytes.len() % 4 != 0 {
        return Err(VlcError::InvalidArg(
            "invalid base64 length".to_string(),
        ));
    }

    let mut out = Vec::with_capacity((bytes.len() / 4) * 3);
    for (idx, quad) in bytes.chunks_exact(4).enumerate() {
        let is_last = idx + 1 == bytes.len() / 4;
        let v0 = b64_val(quad[0])
            .ok_or_else(|| VlcError::InvalidArg("invalid base64 character".to_string()))?;
        let v1 = b64_val(quad[1])
            .ok_or_else(|| VlcError::InvalidArg("invalid base64 character".to_string()))?;

        match (quad[2], quad[3]) {
            (b'=', b'=') => {
                if !is_last {
                    return Err(VlcError::InvalidArg("unexpected base64 padding".to_string()));
                }
                out.push((v0 << 2) | (v1 >> 4));
            }
            (c2, b'=') => {
                if !is_last {
                    return Err(VlcError::InvalidArg("unexpected base64 padding".to_string()));
                }
                let v2 = b64_val(c2)
                    .ok_or_else(|| VlcError::InvalidArg("invalid base64 character".to_string()))?;
                out.push((v0 << 2) | (v1 >> 4));
                out.push((v1 << 4) | (v2 >> 2));
            }
            (b'=', _) => {
                return Err(VlcError::InvalidArg("malformed base64 padding".to_string()));
            }
            (c2, c3) => {
                let v2 = b64_val(c2)
                    .ok_or_else(|| VlcError::InvalidArg("invalid base64 character".to_string()))?;
                let v3 = b64_val(c3)
                    .ok_or_else(|| VlcError::InvalidArg("invalid base64 character".to_string()))?;
                out.push((v0 << 2) | (v1 >> 4));
                out.push((v1 << 4) | (v2 >> 2));
                out.push((v2 << 6) | v3);
            }
        }
    }

    Ok(out)
}

/// Decode Base64 string into a UTF-8 string (`vlc_b64_decode`).
pub fn vlc_b64_decode(input: &str) -> VlcResult<String> {
    let raw = vlc_b64_decode_binary(input)?;
    String::from_utf8(raw)
        .map_err(|_| VlcError::InvalidArg("decoded base64 is not valid UTF-8".to_string()))
}

/// Format keystore attribute values into a KWallet entry URL key (`values2key`).
///
/// When `search` is `false`, `Protocol` and `Server` are mandatory and missing fields
/// are omitted. When `search` is `true`, missing fields are replaced by `*` wildcards
/// matching KWallet's `readPasswordList` pattern syntax.
pub fn values2key(values: &[Option<String>; KEY_MAX], search: bool) -> Option<String> {
    let proto = values[KeystoreKey::Protocol as usize].as_deref();
    let user = values[KeystoreKey::User as usize].as_deref();
    let server = values[KeystoreKey::Server as usize].as_deref();
    let path = values[KeystoreKey::Path as usize].as_deref();
    let port = values[KeystoreKey::Port as usize].as_deref();
    let realm = values[KeystoreKey::Realm as usize].as_deref();
    let authtype = values[KeystoreKey::Authtype as usize].as_deref();

    if (proto.is_none() || server.is_none()) && !search {
        return None;
    }

    let mut key = String::new();

    // Protocol section
    if let Some(p) = proto {
        key.push_str(p);
        key.push_str("://");
    } else if search {
        key.push_str("*://");
    }

    // User section
    if let Some(u) = user {
        key.push_str(u);
        key.push('@');
    } else if search {
        key.push('*');
    }

    // Server section
    if let Some(s) = server {
        key.push_str(s);
    } else if search {
        key.push('*');
    }

    // Port section
    if let Some(pt) = port {
        key.push(':');
        key.push_str(pt);
    } else if search {
        key.push('*');
    }

    // Path section
    if let Some(pa) = path {
        if !pa.starts_with('/') {
            key.push('/');
        }
        key.push_str(pa);
    } else if search {
        key.push('*');
    }

    // Realm and authtype section
    if realm.is_some() || authtype.is_some() {
        key.push('?');
        if realm.is_some() || search {
            if let Some(r) = realm {
                let b64_realm = vlc_b64_encode_binary(r.as_bytes());
                key.push_str("realm=");
                key.push_str(&b64_realm);
            } else {
                key.push('*');
            }
            if authtype.is_some() {
                key.push('&');
            }
        }
        if authtype.is_some() || search {
            if let Some(a) = authtype {
                let b64_auth = vlc_b64_encode_binary(a.as_bytes());
                key.push_str("authtype=");
                key.push_str(&b64_auth);
            } else {
                key.push('*');
            }
        }
    } else if search {
        key.push('*');
    }

    Some(key)
}

/// Helper borrowing `&[Option<&str>; KEY_MAX]` to call `values2key`.
pub fn values_refs_to_key(values: &[Option<&str>; KEY_MAX], search: bool) -> Option<String> {
    let owned: KeystoreValues = std::array::from_fn(|i| values[i].map(str::to_string));
    values2key(&owned, search)
}

/// Parsed URL components matching the subset of `vlc_url_t` used by `key2values`.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
struct ParsedKeyUrl {
    protocol: Option<String>,
    username: Option<String>,
    host: Option<String>,
    port: Option<u16>,
    path: Option<String>,
    option: Option<String>,
}

fn parse_key_url(raw: &str) -> ParsedKeyUrl {
    let mut parsed = ParsedKeyUrl::default();

    let (before_query, query) = match raw.split_once('?') {
        Some((head, q)) => (head, if q.is_empty() { None } else { Some(q) }),
        None => (raw, None),
    };
    parsed.option = query.map(str::to_string);

    let rest = match before_query.split_once("://") {
        Some((proto, after_proto)) => {
            if !proto.is_empty() {
                parsed.protocol = Some(proto.to_string());
            }
            after_proto
        }
        None => before_query,
    };

    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], Some(&rest[idx..])),
        None => (rest, None),
    };
    parsed.path = path.map(str::to_string);

    let host_port = match authority.rsplit_once('@') {
        Some((user, hp)) => {
            if !user.is_empty() {
                parsed.username = Some(user.to_string());
            }
            hp
        }
        None => authority,
    };

    if !host_port.is_empty() {
        if host_port.starts_with('[') {
            if let Some(end_bracket) = host_port.find(']') {
                let host = &host_port[1..end_bracket];
                if !host.is_empty() {
                    parsed.host = Some(host.to_string());
                }
                let after = &host_port[end_bracket + 1..];
                if let Some(port_str) = after.strip_prefix(':') {
                    if let Ok(port) = port_str.parse::<u16>() {
                        if port != 0 {
                            parsed.port = Some(port);
                        }
                    }
                }
            } else {
                parsed.host = Some(host_port.to_string());
            }
        } else if let Some((host, port_str)) = host_port.rsplit_once(':') {
            if !host.is_empty() {
                parsed.host = Some(host.to_string());
            }
            if let Ok(port) = port_str.parse::<u16>() {
                if port != 0 {
                    parsed.port = Some(port);
                }
            }
        } else {
            parsed.host = Some(host_port.to_string());
        }
    }

    parsed
}

/// Split a KWallet entry URL key back into `KeystoreEntry` values (`key2values`).
pub fn key2values(key: &str, entry: &mut KeystoreEntry) -> VlcResult<()> {
    for slot in &mut entry.values {
        *slot = None;
    }

    let url = parse_key_url(key);

    if let Some(proto) = url.protocol {
        entry.values[KeystoreKey::Protocol as usize] = Some(proto);
    }
    if let Some(user) = url.username {
        entry.values[KeystoreKey::User as usize] = Some(user);
    }
    if let Some(host) = url.host {
        entry.values[KeystoreKey::Server as usize] = Some(host);
    }
    if let Some(port) = url.port {
        entry.values[KeystoreKey::Port as usize] = Some(port.to_string());
    }
    if let Some(path) = url.path {
        entry.values[KeystoreKey::Path as usize] = Some(path);
    }

    if let Some(option) = url.option {
        for token in option.split('&').filter(|s| !s.is_empty()) {
            let decoded_target = if let Some(val) = token.strip_prefix("realm=") {
                Some((KeystoreKey::Realm, val))
            } else if let Some(val) = token.strip_prefix("authtype=") {
                Some((KeystoreKey::Authtype, val))
            } else {
                None
            };

            if let Some((slot, b64_val)) = decoded_target {
                match vlc_b64_decode(b64_val) {
                    Ok(decoded) => {
                        entry.values[slot as usize] = Some(decoded);
                    }
                    Err(err) => {
                        entry.release();
                        return Err(err);
                    }
                }
            }
        }
    }

    Ok(())
}

/// D-Bus method call payload constructed by `vlc_dbus_new_method` / `NameHasOwner`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DbusMethodCall {
    pub destination: String,
    pub path: String,
    pub interface: String,
    pub method: String,
    pub args: Vec<DbusArg>,
}

/// Typed D-Bus argument value matching the primitive types used in `kwallet.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DbusArg {
    Int32(i32),
    Int64(i64),
    Bool(bool),
    String(String),
    DictStringString(Vec<(String, String)>),
}

impl DbusArg {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_i32(&self) -> Option<i32> {
        match self {
            Self::Int32(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Int64(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_dict(&self) -> Option<&[(String, String)]> {
        match self {
            Self::DictStringString(entries) => Some(entries.as_slice()),
            _ => None,
        }
    }
}

/// Abstract session D-Bus transport used by `KWalletKeystore`.
///
/// Mirrors the D-Bus calls issued in `kwallet.c`:
/// - `dbus_bus_get_private` / `dbus_bus_request_name` / `dbus_connection_close`
/// - `org.freedesktop.DBus.NameHasOwner`
/// - `org.kde.KWallet.{networkWallet,open,hasFolder,createFolder,hasEntry,writePassword,removeEntry,readPasswordList}`
pub trait DbusTransport {
    /// Open a private session bus connection (`dbus_bus_get_private`).
    fn connect_session(&mut self) -> VlcResult<()>;

    /// Close the private session bus connection (`dbus_connection_close` + `unref`).
    fn close_session(&mut self);

    /// Request ownership of a bus name (`dbus_bus_request_name`).
    fn request_name(&mut self, name: &str) -> VlcResult<u32>;

    /// Send a synchronous D-Bus method call and await its reply (`vlc_dbus_send_message`).
    fn send_with_reply(&mut self, call: &DbusMethodCall) -> VlcResult<DbusArg>;
}

/// In-memory simulation of the `org.freedesktop.DBus` + `org.kde.KWallet` services.
///
/// Faithfully implements the D-Bus contract used by `kwallet.c` (including multi-instance
/// name acquisition, `kwalletd5`/`kwalletd` service discovery, folder lifecycle, wildcard
/// `readPasswordList` globbing, and entry removal).
#[derive(Debug, Clone)]
pub struct InMemoryKWalletDbus {
    connected: bool,
    active_service: Option<ServiceId>,
    owned_names: Vec<String>,
    wallet_name: String,
    next_handle: i32,
    open_handles: BTreeMap<i32, String>,
    folders: BTreeMap<String, BTreeMap<String, String>>,
}

impl Default for InMemoryKWalletDbus {
    fn default() -> Self {
        Self::new(ServiceId::KWallet5, "kdewallet")
    }
}

impl InMemoryKWalletDbus {
    /// Create a simulated KWallet daemon bound to `service` and `wallet_name`.
    pub fn new(service: ServiceId, wallet_name: impl Into<String>) -> Self {
        Self {
            connected: false,
            active_service: Some(service),
            owned_names: Vec::new(),
            wallet_name: wallet_name.into(),
            next_handle: 1,
            open_handles: BTreeMap::new(),
            folders: BTreeMap::new(),
        }
    }

    /// Configure which KWallet D-Bus service is enabled (or `None` if neither is running).
    pub fn set_active_service(&mut self, service: Option<ServiceId>) {
        self.active_service = service;
    }

    /// Pre-seed an already-owned D-Bus name to test multi-instance fallback (`_00`, `_01`, ...).
    pub fn pre_register_name(&mut self, name: impl Into<String>) {
        self.owned_names.push(name.into());
    }

    /// Inspect raw folder entries stored in the simulated wallet.
    pub fn folder_entries(&self, folder: &str) -> Option<&BTreeMap<String, String>> {
        self.folders.get(folder)
    }

    fn validate_handle(&self, handle: i32) -> VlcResult<()> {
        if self.open_handles.contains_key(&handle) {
            Ok(())
        } else {
            Err(VlcError::InvalidArg(format!("invalid kwallet handle {handle}")))
        }
    }
}

/// Glob wildcard matcher (`*` matches any sequence of bytes) mirroring KWallet's
/// `readPasswordList` key filter.
pub fn wildcard_matches(pattern: &str, text: &str) -> bool {
    let p = pattern.as_bytes();
    let t = text.as_bytes();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_idx: Option<usize> = None;
    let mut match_idx = 0usize;

    while ti < t.len() {
        if pi < p.len() && p[pi] == t[ti] {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == b'*' {
            star_idx = Some(pi);
            match_idx = ti;
            pi += 1;
        } else if let Some(star) = star_idx {
            pi = star + 1;
            match_idx += 1;
            ti = match_idx;
        } else {
            return false;
        }
    }

    while pi < p.len() && p[pi] == b'*' {
        pi += 1;
    }
    pi == p.len()
}

impl DbusTransport for InMemoryKWalletDbus {
    fn connect_session(&mut self) -> VlcResult<()> {
        self.connected = true;
        Ok(())
    }

    fn close_session(&mut self) {
        self.connected = false;
    }

    fn request_name(&mut self, name: &str) -> VlcResult<u32> {
        if !self.connected {
            return Err(VlcError::Io("D-Bus session not connected".to_string()));
        }
        if self.owned_names.iter().any(|n| n == name) {
            Ok(DBUS_REQUEST_NAME_REPLY_EXISTS)
        } else {
            self.owned_names.push(name.to_string());
            Ok(DBUS_REQUEST_NAME_REPLY_PRIMARY_OWNER)
        }
    }

    fn send_with_reply(&mut self, call: &DbusMethodCall) -> VlcResult<DbusArg> {
        if !self.connected {
            return Err(VlcError::Io("D-Bus session not connected".to_string()));
        }

        if call.destination == DBUS_SERVICE_NAME && call.method == "NameHasOwner" {
            let target = call
                .args
                .first()
                .and_then(DbusArg::as_str)
                .ok_or_else(|| VlcError::InvalidArg("NameHasOwner missing target".to_string()))?;
            let owned = self
                .active_service
                .is_some_and(|sid| sid.dbus_address() == target);
            return Ok(DbusArg::Bool(owned));
        }

        let Some(active) = self.active_service else {
            return Err(VlcError::NotFound("no KWallet D-Bus service active".to_string()));
        };
        if call.destination != active.dbus_address()
            || call.path != active.dbus_path()
            || call.interface != KWALLET_INTERFACE
        {
            return Err(VlcError::NotFound(format!(
                "unknown D-Bus target {} {} {}",
                call.destination, call.path, call.interface
            )));
        }

        match call.method.as_str() {
            "networkWallet" => Ok(DbusArg::String(self.wallet_name.clone())),
            "open" => {
                let wallet = call
                    .args
                    .first()
                    .and_then(DbusArg::as_str)
                    .ok_or_else(|| VlcError::InvalidArg("open missing wallet".to_string()))?;
                let _win_id = call
                    .args
                    .get(1)
                    .and_then(DbusArg::as_i64)
                    .ok_or_else(|| VlcError::InvalidArg("open missing win_id".to_string()))?;
                let _app_id = call
                    .args
                    .get(2)
                    .and_then(DbusArg::as_str)
                    .ok_or_else(|| VlcError::InvalidArg("open missing app_id".to_string()))?;
                let handle = self.next_handle;
                self.next_handle += 1;
                self.open_handles.insert(handle, wallet.to_string());
                Ok(DbusArg::Int32(handle))
            }
            "hasFolder" => {
                let handle = call
                    .args
                    .first()
                    .and_then(DbusArg::as_i32)
                    .ok_or_else(|| VlcError::InvalidArg("hasFolder missing handle".to_string()))?;
                let folder = call
                    .args
                    .get(1)
                    .and_then(DbusArg::as_str)
                    .ok_or_else(|| VlcError::InvalidArg("hasFolder missing folder".to_string()))?;
                self.validate_handle(handle)?;
                Ok(DbusArg::Bool(self.folders.contains_key(folder)))
            }
            "createFolder" => {
                let handle = call
                    .args
                    .first()
                    .and_then(DbusArg::as_i32)
                    .ok_or_else(|| {
                        VlcError::InvalidArg("createFolder missing handle".to_string())
                    })?;
                let folder = call
                    .args
                    .get(1)
                    .and_then(DbusArg::as_str)
                    .ok_or_else(|| {
                        VlcError::InvalidArg("createFolder missing folder".to_string())
                    })?;
                self.validate_handle(handle)?;
                self.folders.entry(folder.to_string()).or_default();
                Ok(DbusArg::Bool(true))
            }
            "hasEntry" => {
                let handle = call
                    .args
                    .first()
                    .and_then(DbusArg::as_i32)
                    .ok_or_else(|| VlcError::InvalidArg("hasEntry missing handle".to_string()))?;
                let folder = call
                    .args
                    .get(1)
                    .and_then(DbusArg::as_str)
                    .ok_or_else(|| VlcError::InvalidArg("hasEntry missing folder".to_string()))?;
                let entry_name = call
                    .args
                    .get(2)
                    .and_then(DbusArg::as_str)
                    .ok_or_else(|| {
                        VlcError::InvalidArg("hasEntry missing entry_name".to_string())
                    })?;
                self.validate_handle(handle)?;
                let exists = self
                    .folders
                    .get(folder)
                    .is_some_and(|map| map.contains_key(entry_name));
                Ok(DbusArg::Bool(exists))
            }
            "writePassword" => {
                let handle = call
                    .args
                    .first()
                    .and_then(DbusArg::as_i32)
                    .ok_or_else(|| {
                        VlcError::InvalidArg("writePassword missing handle".to_string())
                    })?;
                let folder = call
                    .args
                    .get(1)
                    .and_then(DbusArg::as_str)
                    .ok_or_else(|| {
                        VlcError::InvalidArg("writePassword missing folder".to_string())
                    })?;
                let entry_name = call
                    .args
                    .get(2)
                    .and_then(DbusArg::as_str)
                    .ok_or_else(|| {
                        VlcError::InvalidArg("writePassword missing entry_name".to_string())
                    })?;
                let secret = call
                    .args
                    .get(3)
                    .and_then(DbusArg::as_str)
                    .ok_or_else(|| {
                        VlcError::InvalidArg("writePassword missing secret".to_string())
                    })?;
                self.validate_handle(handle)?;
                let map = self.folders.entry(folder.to_string()).or_default();
                map.insert(entry_name.to_string(), secret.to_string());
                Ok(DbusArg::Int32(0))
            }
            "removeEntry" => {
                let handle = call
                    .args
                    .first()
                    .and_then(DbusArg::as_i32)
                    .ok_or_else(|| {
                        VlcError::InvalidArg("removeEntry missing handle".to_string())
                    })?;
                let folder = call
                    .args
                    .get(1)
                    .and_then(DbusArg::as_str)
                    .ok_or_else(|| {
                        VlcError::InvalidArg("removeEntry missing folder".to_string())
                    })?;
                let entry_name = call
                    .args
                    .get(2)
                    .and_then(DbusArg::as_str)
                    .ok_or_else(|| {
                        VlcError::InvalidArg("removeEntry missing entry_name".to_string())
                    })?;
                self.validate_handle(handle)?;
                let rc = match self.folders.get_mut(folder) {
                    Some(map) => {
                        if map.remove(entry_name).is_some() {
                            0
                        } else {
                            -1
                        }
                    }
                    None => -1,
                };
                Ok(DbusArg::Int32(rc))
            }
            "readPasswordList" => {
                let handle = call
                    .args
                    .first()
                    .and_then(DbusArg::as_i32)
                    .ok_or_else(|| {
                        VlcError::InvalidArg("readPasswordList missing handle".to_string())
                    })?;
                let folder = call
                    .args
                    .get(1)
                    .and_then(DbusArg::as_str)
                    .ok_or_else(|| {
                        VlcError::InvalidArg("readPasswordList missing folder".to_string())
                    })?;
                let pattern = call
                    .args
                    .get(2)
                    .and_then(DbusArg::as_str)
                    .ok_or_else(|| {
                        VlcError::InvalidArg("readPasswordList missing pattern".to_string())
                    })?;
                self.validate_handle(handle)?;
                let matches = self
                    .folders
                    .get(folder)
                    .map(|map| {
                        map.iter()
                            .filter(|(k, _)| wildcard_matches(pattern, k))
                            .map(|(k, v)| (k.clone(), v.clone()))
                            .collect()
                    })
                    .unwrap_or_default();
                Ok(DbusArg::DictStringString(matches))
            }
            other => Err(VlcError::Unsupported(format!(
                "unsupported KWallet D-Bus method: {other}"
            ))),
        }
    }
}

/// Internal module state (`struct vlc_keystore_sys`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcKeystoreSys {
    pub service_id: ServiceId,
    pub handle: i32,
    pub app_id: String,
    pub wallet: String,
}

/// KWallet keystore instance (`vlc_keystore` + `vlc_keystore_sys` + transport).
pub struct KWalletKeystore<T: DbusTransport> {
    transport: T,
    sys: VlcKeystoreSys,
    closed: bool,
}

impl<T: DbusTransport + fmt::Debug> fmt::Debug for KWalletKeystore<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KWalletKeystore")
            .field("sys", &self.sys)
            .field("closed", &self.closed)
            .finish()
    }
}

impl<T: DbusTransport> KWalletKeystore<T> {
    /// Open and initialize the KWallet keystore module (`Open` in `kwallet.c`).
    pub fn open(mut transport: T) -> VlcResult<Self> {
        let mut sys = VlcKeystoreSys {
            service_id: ServiceId::KWallet5,
            handle: 0,
            app_id: String::new(),
            wallet: String::new(),
        };

        if let Err(err) = Self::vlc_dbus_init(&mut transport, &mut sys) {
            transport.close_session();
            return Err(err);
        }

        if let Err(err) = Self::kwallet_open(&mut transport, &mut sys) {
            transport.close_session();
            return Err(err);
        }

        Ok(Self {
            transport,
            sys,
            closed: false,
        })
    }

    /// Borrow internal `vlc_keystore_sys` metadata.
    pub fn sys(&self) -> &VlcKeystoreSys {
        &self.sys
    }

    /// Borrow the underlying D-Bus transport.
    pub fn transport(&self) -> &T {
        &self.transport
    }

    /// Build a KWallet D-Bus method call (`vlc_dbus_new_method`).
    fn new_kwallet_method(
        sys: &VlcKeystoreSys,
        method: &str,
        args: Vec<DbusArg>,
    ) -> DbusMethodCall {
        DbusMethodCall {
            destination: sys.service_id.dbus_address().to_string(),
            path: sys.service_id.dbus_path().to_string(),
            interface: KWALLET_INTERFACE.to_string(),
            method: method.to_string(),
            args,
        }
    }

    /// Query `org.freedesktop.DBus.NameHasOwner` (`kwallet_is_enabled`).
    fn kwallet_is_enabled(transport: &mut T, sid: ServiceId) -> VlcResult<bool> {
        let call = DbusMethodCall {
            destination: DBUS_SERVICE_NAME.to_string(),
            path: DBUS_SERVICE_PATH.to_string(),
            interface: DBUS_SERVICE_NAME.to_string(),
            method: "NameHasOwner".to_string(),
            args: vec![DbusArg::String(sid.dbus_address().to_string())],
        };
        let reply = transport.send_with_reply(&call)?;
        reply
            .as_bool()
            .ok_or_else(|| VlcError::Generic("NameHasOwner reply was not bool".to_string()))
    }

    /// Query `networkWallet` to discover the user's network password wallet (`kwallet_network_wallet`).
    fn kwallet_network_wallet(transport: &mut T, sys: &mut VlcKeystoreSys) -> VlcResult<()> {
        let call = Self::new_kwallet_method(sys, "networkWallet", Vec::new());
        let reply = transport.send_with_reply(&call)?;
        let wallet = reply
            .as_str()
            .ok_or_else(|| VlcError::Generic("networkWallet reply was not string".to_string()))?;
        sys.wallet = wallet.to_string();
        Ok(())
    }

    /// Initialize D-Bus session, claim `org.videolan.kwallet.instance_NN`, select active
    /// `kwalletd5`/`kwalletd` service, and fetch `networkWallet` (`vlc_dbus_init`).
    fn vlc_dbus_init(transport: &mut T, sys: &mut VlcKeystoreSys) -> VlcResult<()> {
        transport.connect_session()?;

        let mut acquired = None;
        for idx in 0..=MAX_DBUS_INSTANCE_INDEX {
            let candidate = format!("{KWALLET_APP_ID}.{DBUS_INSTANCE_PREFIX}_{idx:02}");
            if transport.request_name(&candidate)? == DBUS_REQUEST_NAME_REPLY_PRIMARY_OWNER {
                acquired = Some(candidate);
                break;
            }
        }
        sys.app_id = acquired.ok_or_else(|| {
            VlcError::Generic("Too many kwallet instances".to_string())
        })?;

        let mut found_sid = None;
        for sid in ServiceId::ALL {
            if Self::kwallet_is_enabled(transport, sid)? {
                found_sid = Some(sid);
                break;
            }
        }
        sys.service_id = found_sid.ok_or_else(|| {
            VlcError::NotFound("No kwallet service enabled".to_string())
        })?;

        Self::kwallet_network_wallet(transport, sys)?;
        Ok(())
    }

    /// Query `hasFolder` (`kwallet_has_folder`).
    fn kwallet_has_folder(
        transport: &mut T,
        sys: &VlcKeystoreSys,
        folder_name: &str,
    ) -> VlcResult<bool> {
        let call = Self::new_kwallet_method(
            sys,
            "hasFolder",
            vec![
                DbusArg::Int32(sys.handle),
                DbusArg::String(folder_name.to_string()),
                DbusArg::String(sys.app_id.clone()),
            ],
        );
        let reply = transport.send_with_reply(&call)?;
        reply
            .as_bool()
            .ok_or_else(|| VlcError::Generic("hasFolder reply was not bool".to_string()))
    }

    /// Call `createFolder` (`kwallet_create_folder`).
    fn kwallet_create_folder(
        transport: &mut T,
        sys: &VlcKeystoreSys,
        folder_name: &str,
    ) -> VlcResult<()> {
        let call = Self::new_kwallet_method(
            sys,
            "createFolder",
            vec![
                DbusArg::Int32(sys.handle),
                DbusArg::String(folder_name.to_string()),
                DbusArg::String(sys.app_id.clone()),
            ],
        );
        let reply = transport.send_with_reply(&call)?;
        let created = reply
            .as_bool()
            .ok_or_else(|| VlcError::Generic("createFolder reply was not bool".to_string()))?;
        if !created {
            return Err(VlcError::Generic(format!(
                "Could not create folder {folder_name}"
            )));
        }
        Ok(())
    }

    /// Open wallet and ensure the `KWALLET_FOLDER` (`"libVLC"`) exists (`kwallet_open`).
    fn kwallet_open(transport: &mut T, sys: &mut VlcKeystoreSys) -> VlcResult<()> {
        let call = Self::new_kwallet_method(
            sys,
            "open",
            vec![
                DbusArg::String(sys.wallet.clone()),
                DbusArg::Int64(0),
                DbusArg::String(sys.app_id.clone()),
            ],
        );
        let reply = transport.send_with_reply(&call)?;
        let handle = reply
            .as_i32()
            .ok_or_else(|| VlcError::Generic("open reply was not int32".to_string()))?;
        sys.handle = handle;

        if !Self::kwallet_has_folder(transport, sys, KWALLET_FOLDER)? {
            Self::kwallet_create_folder(transport, sys, KWALLET_FOLDER)?;
        }
        Ok(())
    }

    /// Query `hasEntry` (`kwallet_has_entry`).
    fn kwallet_has_entry(&mut self, entry_name: &str) -> VlcResult<bool> {
        let call = Self::new_kwallet_method(
            &self.sys,
            "hasEntry",
            vec![
                DbusArg::Int32(self.sys.handle),
                DbusArg::String(KWALLET_FOLDER.to_string()),
                DbusArg::String(entry_name.to_string()),
                DbusArg::String(self.sys.app_id.clone()),
            ],
        );
        let reply = self.transport.send_with_reply(&call)?;
        reply
            .as_bool()
            .ok_or_else(|| VlcError::Generic("hasEntry reply was not bool".to_string()))
    }

    /// Call `writePassword` (`kwallet_write_password`).
    fn kwallet_write_password(&mut self, entry_name: &str, secret_b64: &str) -> VlcResult<()> {
        let call = Self::new_kwallet_method(
            &self.sys,
            "writePassword",
            vec![
                DbusArg::Int32(self.sys.handle),
                DbusArg::String(KWALLET_FOLDER.to_string()),
                DbusArg::String(entry_name.to_string()),
                DbusArg::String(secret_b64.to_string()),
                DbusArg::String(self.sys.app_id.clone()),
            ],
        );
        let reply = self.transport.send_with_reply(&call)?;
        let _rc = reply
            .as_i32()
            .ok_or_else(|| VlcError::Generic("writePassword reply was not int32".to_string()))?;
        Ok(())
    }

    /// Verify entry presence and call `removeEntry` (`kwallet_remove_entry`).
    fn kwallet_remove_entry(&mut self, entry_name: &str) -> VlcResult<()> {
        if !self.kwallet_has_entry(entry_name)? {
            return Err(VlcError::NotFound(format!(
                "there is no such entry: {entry_name}"
            )));
        }
        let call = Self::new_kwallet_method(
            &self.sys,
            "removeEntry",
            vec![
                DbusArg::Int32(self.sys.handle),
                DbusArg::String(KWALLET_FOLDER.to_string()),
                DbusArg::String(entry_name.to_string()),
                DbusArg::String(self.sys.app_id.clone()),
            ],
        );
        let reply = self.transport.send_with_reply(&call)?;
        let _rc = reply
            .as_i32()
            .ok_or_else(|| VlcError::Generic("removeEntry reply was not int32".to_string()))?;
        Ok(())
    }

    /// Call `readPasswordList` and parse all matching entries (`kwallet_read_password_list`).
    fn kwallet_read_password_list(&mut self, entry_pattern: &str) -> VlcResult<Vec<KeystoreEntry>> {
        let call = Self::new_kwallet_method(
            &self.sys,
            "readPasswordList",
            vec![
                DbusArg::Int32(self.sys.handle),
                DbusArg::String(KWALLET_FOLDER.to_string()),
                DbusArg::String(entry_pattern.to_string()),
                DbusArg::String(self.sys.app_id.clone()),
            ],
        );
        let reply = self.transport.send_with_reply(&call)?;
        let dict = reply.as_dict().ok_or_else(|| {
            VlcError::Generic("readPasswordList reply was not a string dict".to_string())
        })?;

        let mut entries = Vec::with_capacity(dict.len());
        for (raw_key, b64_secret) in dict {
            let decoded_secret = vlc_b64_decode_binary(b64_secret)?;
            let mut entry = KeystoreEntry::new();
            key2values(raw_key, &mut entry)?;
            entry.set_secret(&decoded_secret);
            entries.push(entry);
        }
        Ok(entries)
    }

    /// Store a secret under the formatted key (`Store` in `kwallet.c`).
    pub fn store(
        &mut self,
        values: &KeystoreValues,
        secret: &[u8],
        label: Option<&str>,
    ) -> VlcResult<()> {
        let _ = label;
        let key = values2key(values, false).ok_or_else(|| {
            VlcError::InvalidArg("protocol and server are required to store a key".to_string())
        })?;
        let b64_secret = vlc_b64_encode_binary(secret);
        self.kwallet_write_password(&key, &b64_secret)
    }

    /// Find all entries matching `values` (`Find` in `kwallet.c`).
    pub fn find(&mut self, values: &KeystoreValues) -> Vec<KeystoreEntry> {
        let Some(pattern) = values2key(values, true) else {
            return Vec::new();
        };
        self.kwallet_read_password_list(&pattern)
            .unwrap_or_default()
    }

    /// Remove all entries matching `values`, returning the number removed (`Remove` in `kwallet.c`).
    pub fn remove(&mut self, values: &KeystoreValues) -> usize {
        let Some(pattern) = values2key(values, true) else {
            return 0;
        };
        let Ok(entries) = self.kwallet_read_password_list(&pattern) else {
            return 0;
        };

        let mut removed = 0usize;
        for entry in &entries {
            let Some(exact_key) = values2key(&entry.values, false) else {
                return removed;
            };
            if self.kwallet_remove_entry(&exact_key).is_err() {
                return removed;
            }
            removed += 1;
        }
        removed
    }

    /// Explicitly close the D-Bus session (`Close` in `kwallet.c`).
    pub fn close(&mut self) {
        if !self.closed {
            self.transport.close_session();
            self.sys.app_id.clear();
            self.sys.wallet.clear();
            self.closed = true;
        }
    }
}

impl<T: DbusTransport> Drop for KWalletKeystore<T> {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_roundtrip_and_values2key_key2values() {
        let binary = [0x00u8, 0x01, 0x7f, 0x80, 0xff, b'a', b'b'];
        let encoded = vlc_b64_encode_binary(&binary);
        let decoded = vlc_b64_decode_binary(&encoded).expect("valid base64");
        assert_eq!(decoded, binary);

        let mut vals = empty_keystore_values();
        vals[KeystoreKey::Protocol as usize] = Some("https".to_string());
        vals[KeystoreKey::User as usize] = Some("alice".to_string());
        vals[KeystoreKey::Server as usize] = Some("media.example.org".to_string());
        vals[KeystoreKey::Port as usize] = Some("8443".to_string());
        vals[KeystoreKey::Path as usize] = Some("streams/live".to_string());
        vals[KeystoreKey::Realm as usize] = Some("VLC Realm".to_string());
        vals[KeystoreKey::Authtype as usize] = Some("Digest".to_string());

        let key = values2key(&vals, false).expect("valid store key");
        assert!(key.starts_with("https://alice@media.example.org:8443/streams/live?"));
        assert!(key.contains("realm="));
        assert!(key.contains("&authtype="));

        let mut parsed = KeystoreEntry::new();
        key2values(&key, &mut parsed).expect("parse key");
        assert_eq!(parsed.get(KeystoreKey::Protocol), Some("https"));
        assert_eq!(parsed.get(KeystoreKey::User), Some("alice"));
        assert_eq!(parsed.get(KeystoreKey::Server), Some("media.example.org"));
        assert_eq!(parsed.get(KeystoreKey::Port), Some("8443"));
        assert_eq!(parsed.get(KeystoreKey::Path), Some("/streams/live"));
        assert_eq!(parsed.get(KeystoreKey::Realm), Some("VLC Realm"));
        assert_eq!(parsed.get(KeystoreKey::Authtype), Some("Digest"));
    }

    #[test]
    fn values2key_search_wildcards_and_required_fields() {
        let mut vals = empty_keystore_values();
        assert!(values2key(&vals, false).is_none());

        let all_wildcard = values2key(&vals, true).expect("search pattern");
        assert_eq!(all_wildcard, "*://*****");

        vals[KeystoreKey::Protocol as usize] = Some("smb".to_string());
        vals[KeystoreKey::Server as usize] = Some("nas.local".to_string());
        let search_host = values2key(&vals, true).expect("host search pattern");
        assert_eq!(search_host, "smb://*nas.local***");
    }

    #[test]
    fn kwallet_store_find_remove_lifecycle() {
        let mut dbus = InMemoryKWalletDbus::new(ServiceId::KWallet5, "kdewallet");
        dbus.pre_register_name("org.videolan.kwallet.instance_00");

        let mut ks = KWalletKeystore::open(dbus).expect("open kwallet");
        assert_eq!(ks.sys().app_id, "org.videolan.kwallet.instance_01");
        assert_eq!(ks.sys().service_id, ServiceId::KWallet5);
        assert_eq!(ks.sys().wallet, "kdewallet");
        assert!(ks.transport().folder_entries(KWALLET_FOLDER).is_some());

        let mut entry_vals = empty_keystore_values();
        entry_vals[KeystoreKey::Protocol as usize] = Some("http".to_string());
        entry_vals[KeystoreKey::User as usize] = Some("neil".to_string());
        entry_vals[KeystoreKey::Server as usize] = Some("127.0.0.1".to_string());
        entry_vals[KeystoreKey::Port as usize] = Some("8080".to_string());
        entry_vals[KeystoreKey::Realm as usize] = Some("Admin".to_string());

        let secret = b"s3cr3t\x00pass";
        ks.store(&entry_vals, secret, Some("Test label"))
            .expect("store secret");

        let mut query = empty_keystore_values();
        query[KeystoreKey::Protocol as usize] = Some("http".to_string());
        query[KeystoreKey::Server as usize] = Some("127.0.0.1".to_string());

        let found = ks.find(&query);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].secret, secret);
        assert_eq!(found[0].get(KeystoreKey::User), Some("neil"));
        assert_eq!(found[0].get(KeystoreKey::Realm), Some("Admin"));

        let removed = ks.remove(&query);
        assert_eq!(removed, 1);
        assert!(ks.find(&query).is_empty());
    }

    #[test]
    fn dbus_watch_table_poll_transitions() {
        let mut watches = DbusWatchTable::new();
        assert!(watches.add_watch(
            10,
            5,
            DbusWatchFlags(DbusWatchFlags::READABLE),
            true,
        ));
        assert_eq!(watches.active_count(), 1);
        assert_eq!(
            watches.slots()[0].events,
            PollEvents::HUP | PollEvents::ERR | PollEvents::IN
        );

        assert!(watches.toggle_watch(
            10,
            DbusWatchFlags(DbusWatchFlags::WRITABLE),
            true,
        ));
        assert_eq!(
            watches.slots()[0].events,
            PollEvents::HUP | PollEvents::ERR | PollEvents::IN | PollEvents::OUT
        );

        assert!(watches.toggle_watch(
            10,
            DbusWatchFlags(DbusWatchFlags::READABLE),
            false,
        ));
        assert_eq!(
            watches.slots()[0].events,
            PollEvents::HUP | PollEvents::ERR | PollEvents::OUT
        );

        let revents_flags = poll_revents_to_dbus_flags(PollEvents::IN | PollEvents::HUP);
        assert!(revents_flags.contains(DbusWatchFlags::READABLE));
        assert!(revents_flags.contains(DbusWatchFlags::HANGUP));
        assert!(!revents_flags.contains(DbusWatchFlags::WRITABLE));
    }
}
