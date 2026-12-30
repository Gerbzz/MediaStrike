//! Pure-Rust port of `videolan/vlc` `modules/keystore/keychain.m` (Darwin Keychain keystore module).
//!
//! # Upstream Provenance
//! - Upstream file: `modules/keystore/keychain.m` (~568 LOC)
//! - Copyright © 2016, 2018 VLC authors, VideoLAN and VideoLabs
//! - Author: Felix Paul Kühne `<fkuehne # videolabs.io>`
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`) /
//!   GNU General Public License v2.0 or later (`GPL-2.0-or-later`).
//!
//! # Scope & Architecture
//! This module faithfully ports all constants, configuration options, attribute mappings,
//! OSStatus error translations, query builders, vlc3/vlc4 secret format handling, and
//! `Store` / `Find` / `Remove` / `Open` state machines into 100% safe, self-contained
//! pure Rust without Objective-C FFI or external crates.

use std::cmp::Ordering;
use std::fmt;

use crate::prelude::*;

/// Marker to recognize changed format in VLC 4: secret does not have `\0` cut off anymore.
/// Matches `int kVlc4Creator = 'vlc4';`.
pub const K_VLC4_CREATOR: i32 = i32::from_be_bytes(*b"vlc4");

/// Legacy macOS service attribute (`kSecAttrService`) value used on non-iOS Apple platforms.
pub const KEYCHAIN_SERVICE_NAME: &str = "VLC-Password-Service";

/// VLC module configuration option names.
pub const OPT_KEYCHAIN_SYNCHRONIZE: &str = "keychain-synchronize";
pub const OPT_KEYCHAIN_ACCESSIBILITY_TYPE: &str = "keychain-accessibility-type";
pub const OPT_KEYCHAIN_ACCESS_GROUP: &str = "keychain-access-group";

/// VLC module descriptor metadata (`vlc_module_begin` / `vlc_module_end`).
pub const MODULE_SHORTNAME: &str = "Keychain keystore";
pub const MODULE_DESCRIPTION: &str = "Keystore for iOS, macOS and tvOS";
pub const MODULE_CAPABILITY: &str = "keystore";
pub const MODULE_PRIORITY: i32 = 100;

/// Option texts matching `SYNC_ITEMS_*`, `ACCESSIBILITY_TYPE_*`, and `ACCESS_GROUP_*`.
pub const SYNC_ITEMS_TEXT: &str = "Synchronize stored items";
pub const SYNC_ITEMS_LONGTEXT: &str =
    "Synchronizes stored items via iCloud Keychain if enabled in the user domain.";
pub const ACCESSIBILITY_TYPE_TEXT: &str = "Accessibility type";
pub const ACCESSIBILITY_TYPE_LONGTEXT: &str =
    "Accessibility type for all future passwords saved to the Keychain";
pub const ACCESS_GROUP_TEXT: &str = "Keychain access group";
pub const ACCESS_GROUP_LONGTEXT: &str =
    "Keychain access group as defined by the app entitlements.";

/// Integer/label list for `keychain-synchronize` (`sync_list` / `sync_list_text`).
pub const SYNC_LIST: &[(i32, &str)] = &[(0, "Yes"), (1, "No"), (2, "Any")];

/// Integer/label list for `keychain-accessibility-type` (`accessibility_list` / `accessibility_list_text`).
pub const ACCESSIBILITY_LIST: &[(i32, &str)] = &[
    (0, "System default"),
    (1, "After first unlock"),
    (2, "After first unlock, on this device only"),
    (3, "Always"),
    (4, "When passcode set, on this device only"),
    (5, "Always, on this device only"),
    (6, "When unlocked"),
    (7, "When unlocked, on this device only"),
];

/// Total number of slots in `vlc_keystore_entry::ppsz_values` (`KEY_MAX`).
pub const KEY_MAX: usize = 8;

/// Apple Security framework `OSStatus` codes handled by `ErrorForStatus`.
pub const ERR_SEC_SUCCESS: i32 = 0;
pub const ERR_SEC_UNIMPLEMENTED: i32 = -4;
pub const ERR_SEC_PARAM: i32 = -50;
pub const ERR_SEC_ALLOCATE: i32 = -108;
pub const ERR_SEC_NOT_AVAILABLE: i32 = -25291;
pub const ERR_SEC_AUTH_FAILED: i32 = -25293;
pub const ERR_SEC_DUPLICATE_ITEM: i32 = -25299;
pub const ERR_SEC_ITEM_NOT_FOUND: i32 = -25300;
pub const ERR_SEC_INTERACTION_NOT_ALLOWED: i32 = -25308;
pub const ERR_SEC_DECODE: i32 = -26275;
pub const ERR_SEC_ICLOUD_KEYCHAIN_FAILURE: i32 = -34018;

/// Key indices mirroring `enum vlc_keystore_key` in `include/vlc_keystore.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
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
    /// Returns the zero-based array index (`0..KEY_MAX`).
    pub const fn index(self) -> usize {
        self as usize
    }
}

/// Fixed-size key/value array mirroring `ppsz_values[KEY_MAX]`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct KeystoreValues {
    slots: [Option<String>; KEY_MAX],
}

impl KeystoreValues {
    /// Creates an empty key/value set (equivalent to `VLC_KEYSTORE_VALUES_INIT`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds a `KeystoreValues` from `(KeystoreKey, &str)` pairs.
    pub fn from_pairs<'a, I>(pairs: I) -> Self
    where
        I: IntoIterator<Item = (KeystoreKey, &'a str)>,
    {
        let mut values = Self::new();
        for (key, val) in pairs {
            values.set(key, val);
        }
        values
    }

    /// Gets the value for a keystore key.
    pub fn get(&self, key: KeystoreKey) -> Option<&str> {
        self.slots[key.index()].as_deref()
    }

    /// Sets the value for a keystore key.
    pub fn set(&mut self, key: KeystoreKey, value: impl Into<String>) {
        self.slots[key.index()] = Some(value.into());
    }

    /// Clears the value for a keystore key.
    pub fn clear(&mut self, key: KeystoreKey) {
        self.slots[key.index()] = None;
    }

    /// Returns the underlying fixed array.
    pub fn as_array(&self) -> &[Option<String>; KEY_MAX] {
        &self.slots
    }

    pub fn protocol(&self) -> Option<&str> {
        self.get(KeystoreKey::Protocol)
    }

    pub fn user(&self) -> Option<&str> {
        self.get(KeystoreKey::User)
    }

    pub fn server(&self) -> Option<&str> {
        self.get(KeystoreKey::Server)
    }

    pub fn path(&self) -> Option<&str> {
        self.get(KeystoreKey::Path)
    }

    pub fn port(&self) -> Option<&str> {
        self.get(KeystoreKey::Port)
    }

    pub fn realm(&self) -> Option<&str> {
        self.get(KeystoreKey::Realm)
    }

    pub fn authtype(&self) -> Option<&str> {
        self.get(KeystoreKey::Authtype)
    }

    pub fn scope(&self) -> Option<&str> {
        self.get(KeystoreKey::Scope)
    }
}

/// Keystore entry returned by `Find` (`struct vlc_keystore_entry`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct KeystoreEntry {
    pub values: KeystoreValues,
    pub secret: Vec<u8>,
}

impl KeystoreEntry {
    /// Creates an entry with the given values and secret payload.
    pub fn new(values: KeystoreValues, secret: impl Into<Vec<u8>>) -> Self {
        Self {
            values,
            secret: secret.into(),
        }
    }
}

/// Target Apple platform family distinguishing `#if !TARGET_OS_IPHONE` vs `TARGET_OS_IPHONE`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum KeychainPlatform {
    /// macOS (`!TARGET_OS_IPHONE`): includes `kSecAttrService = "VLC-Password-Service"`.
    #[default]
    MacOs,
    /// iOS / tvOS (`TARGET_OS_IPHONE`): omits `kSecAttrService` to avoid `errSecNoSuchAttr`.
    AppleMobile,
}

/// iCloud Keychain synchronization mode (`keychain-synchronize`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum SyncMode {
    Yes = 0,
    #[default]
    No = 1,
    Any = 2,
}

impl SyncMode {
    /// Mirrors `CreateQuery` integer decoding: `2 -> Any`, `0 -> Yes`, anything else -> `No`.
    pub const fn from_int(val: i64) -> Self {
        match val {
            0 => Self::Yes,
            2 => Self::Any,
            _ => Self::No,
        }
    }

    /// Converts to the `kSecAttrSynchronizable` query value.
    pub const fn to_synchronizable(self) -> SynchronizableValue {
        match self {
            Self::Yes => SynchronizableValue::Bool(true),
            Self::No => SynchronizableValue::Bool(false),
            Self::Any => SynchronizableValue::Any,
        }
    }
}

/// Value stored under `kSecAttrSynchronizable`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SynchronizableValue {
    Bool(bool),
    Any,
}

impl SynchronizableValue {
    /// Checks whether this query filter matches a stored item's `synchronizable` flag.
    pub const fn matches(self, item_synchronizable: bool) -> bool {
        match self {
            Self::Any => true,
            Self::Bool(b) => b == item_synchronizable,
        }
    }
}

/// Keychain item accessibility level (`keychain-accessibility-type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum AccessibilityType {
    #[default]
    SystemDefault = 0,
    AfterFirstUnlock = 1,
    AfterFirstUnlockThisDeviceOnly = 2,
    Always = 3,
    WhenPasscodeSetThisDeviceOnly = 4,
    AlwaysThisDeviceOnly = 5,
    WhenUnlocked = 6,
    WhenUnlockedThisDeviceOnly = 7,
}

impl AccessibilityType {
    /// Converts an integer option value into `AccessibilityType`, defaulting to `SystemDefault`.
    pub const fn from_int(val: i64) -> Self {
        match val {
            1 => Self::AfterFirstUnlock,
            2 => Self::AfterFirstUnlockThisDeviceOnly,
            3 => Self::Always,
            4 => Self::WhenPasscodeSetThisDeviceOnly,
            5 => Self::AlwaysThisDeviceOnly,
            6 => Self::WhenUnlocked,
            7 => Self::WhenUnlockedThisDeviceOnly,
            _ => Self::SystemDefault,
        }
    }

    /// Returns the `kSecAttrAccessible*` constant name, or `None` for `SystemDefault`.
    pub const fn sec_attr_name(self) -> Option<&'static str> {
        match self {
            Self::SystemDefault => None,
            Self::AfterFirstUnlock => Some("kSecAttrAccessibleAfterFirstUnlock"),
            Self::AfterFirstUnlockThisDeviceOnly => {
                Some("kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly")
            }
            Self::Always => Some("kSecAttrAccessibleAlways"),
            Self::WhenPasscodeSetThisDeviceOnly => {
                Some("kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly")
            }
            Self::AlwaysThisDeviceOnly => Some("kSecAttrAccessibleAlwaysThisDeviceOnly"),
            Self::WhenUnlocked => Some("kSecAttrAccessibleWhenUnlocked"),
            Self::WhenUnlockedThisDeviceOnly => Some("kSecAttrAccessibleWhenUnlockedThisDeviceOnly"),
        }
    }
}

/// Keychain item class (`kSecClass`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SecClass {
    #[default]
    InternetPassword,
}

/// Supported Keychain internet password protocols (`kSecAttrProtocol*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SecProtocol {
    Ftp,
    Ftps,
    Http,
    Https,
    Rtsp,
    Ssh,
    Smb,
}

/// Sorted mapping table mirroring `struct vlc2secattr tab[]` in `SetAttributesForQuery`.
/// Must stay in alphabetical order by `vlc` key for binary search.
const PROTOCOL_TABLE: &[(&str, SecProtocol)] = &[
    ("ftp", SecProtocol::Ftp),
    ("ftps", SecProtocol::Ftps),
    ("http", SecProtocol::Http),
    ("https", SecProtocol::Https),
    ("rtsp", SecProtocol::Rtsp),
    ("sftp", SecProtocol::Ssh),
    ("smb", SecProtocol::Smb),
];

impl SecProtocol {
    /// Looks up a `SecProtocol` from a VLC protocol string using case-insensitive binary search
    /// (`bsearch` + `strcasecmp` in `SetAttributesForQuery`).
    pub fn from_vlc_str(protocol: &str) -> Option<Self> {
        bsearch_ascii_case(PROTOCOL_TABLE, protocol)
    }

    /// Returns the `kSecAttrProtocol*` string stored in Apple Keychain items.
    pub const fn as_sec_attr(self) -> &'static str {
        match self {
            Self::Ftp => "ftp ",
            Self::Ftps => "ftps",
            Self::Http => "http",
            Self::Https => "htps",
            Self::Rtsp => "rtsp",
            Self::Ssh => "ssh ",
            Self::Smb => "smb ",
        }
    }

    /// Returns the canonical VLC protocol name (`KEY_PROTOCOL`).
    pub const fn as_vlc_str(self) -> &'static str {
        match self {
            Self::Ftp => "ftp",
            Self::Ftps => "ftps",
            Self::Http => "http",
            Self::Https => "https",
            Self::Rtsp => "rtsp",
            Self::Ssh => "sftp",
            Self::Smb => "smb",
        }
    }

    /// Parses either a Security framework attribute code or a VLC protocol string.
    pub fn from_sec_attr(attr: &str) -> Option<Self> {
        match attr {
            "ftp " => Some(Self::Ftp),
            "ftps" => Some(Self::Ftps),
            "http" => Some(Self::Http),
            "htps" => Some(Self::Https),
            "rtsp" => Some(Self::Rtsp),
            "ssh " => Some(Self::Ssh),
            "smb " => Some(Self::Smb),
            other => Self::from_vlc_str(other),
        }
    }
}

/// Supported Keychain authentication types (`kSecAttrAuthenticationType*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SecAuthType {
    HttpBasic,
    HttpDigest,
    Msn,
}

/// Sorted mapping table for HTTP auth types in `SetAttributesForQuery`.
const HTTP_AUTH_TABLE: &[(&str, SecAuthType)] = &[
    ("Basic", SecAuthType::HttpBasic),
    ("Digest", SecAuthType::HttpDigest),
];

impl SecAuthType {
    /// Returns the `KEY_AUTHTYPE` string produced by `FillEntryValues`.
    pub const fn as_vlc_str(self) -> &'static str {
        match self {
            Self::HttpBasic => "Basic",
            Self::HttpDigest => "Digest",
            Self::Msn => "2",
        }
    }
}

/// Distinguishes legacy VLC 3 Keychain entries from VLC 4 entries.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SecretFormat {
    /// VLC 3 entries did not have `kSecAttrCreator = 'vlc4'` and require NUL-byte padding.
    Vlc3,
    /// VLC 4 entries carry `kSecAttrCreator = 'vlc4'` and preserve exact secret bytes.
    Vlc4,
}

/// Decodes raw secret bytes according to `kSecAttrCreator` (`K_VLC4_CREATOR` vs legacy VLC 3).
///
/// Note: Upstream `keychain.m` lines 498–512 pad VLC 3 secrets with a trailing `0u8`
/// (`calloc(1, secretDataLength + 1)`), followed by an unintended duplicate call on line 514;
/// this pure-Rust port implements the intended VLC 3 NUL-termination vs VLC 4 verbatim rule.
pub fn decode_secret_for_creator(secret: &[u8], creator: Option<i32>) -> (SecretFormat, Vec<u8>) {
    if creator == Some(K_VLC4_CREATOR) {
        (SecretFormat::Vlc4, secret.to_vec())
    } else {
        let mut padded = Vec::with_capacity(secret.len() + 1);
        padded.extend_from_slice(secret);
        padded.push(0);
        (SecretFormat::Vlc3, padded)
    }
}

/// Typed representation of Apple Keychain `OSStatus` failures.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SecError {
    Unimplemented,
    Param,
    Allocate,
    NotAvailable,
    AuthFailed,
    DuplicateItem,
    ItemNotFound,
    InteractionNotAllowed,
    Decode,
    ICloudKeychainFailure,
    Other(i32),
}

impl SecError {
    /// Maps a numeric `OSStatus` to `Option<SecError>` (`None` for `errSecSuccess == 0`).
    pub const fn from_os_status(status: i32) -> Option<Self> {
        match status {
            ERR_SEC_SUCCESS => None,
            ERR_SEC_UNIMPLEMENTED => Some(Self::Unimplemented),
            ERR_SEC_PARAM => Some(Self::Param),
            ERR_SEC_ALLOCATE => Some(Self::Allocate),
            ERR_SEC_NOT_AVAILABLE => Some(Self::NotAvailable),
            ERR_SEC_AUTH_FAILED => Some(Self::AuthFailed),
            ERR_SEC_DUPLICATE_ITEM => Some(Self::DuplicateItem),
            ERR_SEC_ITEM_NOT_FOUND => Some(Self::ItemNotFound),
            ERR_SEC_INTERACTION_NOT_ALLOWED => Some(Self::InteractionNotAllowed),
            ERR_SEC_DECODE => Some(Self::Decode),
            ERR_SEC_ICLOUD_KEYCHAIN_FAILURE => Some(Self::ICloudKeychainFailure),
            other => Some(Self::Other(other)),
        }
    }

    /// Converts back to the numeric Apple `OSStatus` code.
    pub const fn to_os_status(self) -> i32 {
        match self {
            Self::Unimplemented => ERR_SEC_UNIMPLEMENTED,
            Self::Param => ERR_SEC_PARAM,
            Self::Allocate => ERR_SEC_ALLOCATE,
            Self::NotAvailable => ERR_SEC_NOT_AVAILABLE,
            Self::AuthFailed => ERR_SEC_AUTH_FAILED,
            Self::DuplicateItem => ERR_SEC_DUPLICATE_ITEM,
            Self::ItemNotFound => ERR_SEC_ITEM_NOT_FOUND,
            Self::InteractionNotAllowed => ERR_SEC_INTERACTION_NOT_ALLOWED,
            Self::Decode => ERR_SEC_DECODE,
            Self::ICloudKeychainFailure => ERR_SEC_ICLOUD_KEYCHAIN_FAILURE,
            Self::Other(code) => code,
        }
    }

    /// Returns the human-readable message from `ErrorForStatus`.
    pub const fn message(self) -> &'static str {
        error_for_status(self.to_os_status())
    }
}

impl fmt::Display for SecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.message(), self.to_os_status())
    }
}

impl std::error::Error for SecError {}

/// Faithful port of `ErrorForStatus(OSStatus status)` (iOS switch table + generic fallback).
pub const fn error_for_status(status: i32) -> &'static str {
    match status {
        ERR_SEC_UNIMPLEMENTED => "Query unimplemented",
        ERR_SEC_PARAM => "Faulty parameter",
        ERR_SEC_ALLOCATE => "Allocation failure",
        ERR_SEC_NOT_AVAILABLE => "Query not available",
        ERR_SEC_DUPLICATE_ITEM => "Duplicated item",
        ERR_SEC_ITEM_NOT_FOUND => "Item not found",
        ERR_SEC_INTERACTION_NOT_ALLOWED => "Interaction not allowed",
        ERR_SEC_DECODE => "Decoding failure",
        ERR_SEC_AUTH_FAILED => "Authentication failure",
        ERR_SEC_ICLOUD_KEYCHAIN_FAILURE => "iCloud Keychain failure",
        _ => "Unknown generic error",
    }
}

/// Runtime configuration inherited from VLC variables (`var_Inherit*`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct KeychainConfig {
    pub synchronize: SyncMode,
    pub accessibility_type: AccessibilityType,
    pub access_group: Option<String>,
    pub platform: KeychainPlatform,
}

impl Default for KeychainConfig {
    fn default() -> Self {
        Self {
            synchronize: SyncMode::No,
            accessibility_type: AccessibilityType::SystemDefault,
            access_group: None,
            platform: KeychainPlatform::MacOs,
        }
    }
}

/// Pure-Rust representation of the Apple Keychain query dictionary (`NSMutableDictionary`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct KeychainQuery {
    pub sec_class: SecClass,
    pub service: Option<String>,
    pub access_group: Option<String>,
    pub synchronizable: SynchronizableValue,
    pub accessible: Option<AccessibilityType>,
    pub label: Option<String>,
    pub protocol: Option<SecProtocol>,
    pub account: Option<String>,
    pub server: Option<String>,
    pub path: Option<String>,
    pub port: Option<i32>,
    pub security_domain: Option<String>,
    pub auth_type: Option<SecAuthType>,
    pub return_ref: bool,
    pub return_attributes: bool,
    pub return_data: bool,
    pub match_limit_all: bool,
}

/// Stored Keychain internet password item returned or persisted by a `KeychainBackend`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct KeychainItemRecord {
    pub sec_class: SecClass,
    pub service: Option<String>,
    pub access_group: Option<String>,
    pub synchronizable: bool,
    pub accessible: Option<AccessibilityType>,
    pub label: Option<String>,
    pub protocol: Option<SecProtocol>,
    pub account: Option<String>,
    pub server: Option<String>,
    pub path: Option<String>,
    pub port: Option<i32>,
    pub security_domain: Option<String>,
    pub auth_type: Option<SecAuthType>,
    pub creator: Option<i32>,
    pub secret_data: Vec<u8>,
}

/// Fields updated by `SecItemUpdate` in `Store`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct KeychainUpdatePayload {
    pub secret_data: Vec<u8>,
    pub creator: Option<i32>,
}

/// Abstraction over Apple Security framework item operations (`SecItemCopyMatching`,
/// `SecItemAdd`, `SecItemUpdate`, `SecItemDelete`).
pub trait KeychainBackend {
    fn copy_matching(&self, query: &KeychainQuery) -> Result<Vec<KeychainItemRecord>, SecError>;
    fn add(&mut self, item: KeychainItemRecord) -> Result<(), SecError>;
    fn update(
        &mut self,
        query: &KeychainQuery,
        payload: &KeychainUpdatePayload,
    ) -> Result<(), SecError>;
    fn delete(&mut self, query: &KeychainQuery) -> Result<usize, SecError>;
}

/// Deterministic, safe pure-Rust in-memory Keychain backend mirroring Security.framework semantics.
#[derive(Debug, Clone, Default)]
pub struct InMemoryKeychainBackend {
    items: Vec<KeychainItemRecord>,
}

impl InMemoryKeychainBackend {
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts a raw record directly (useful for testing legacy VLC 3 records without `creator`).
    pub fn insert_raw_record(&mut self, record: KeychainItemRecord) {
        self.items.push(record);
    }

    /// Returns all currently stored records.
    pub fn records(&self) -> &[KeychainItemRecord] {
        &self.items
    }

    fn matches_query(item: &KeychainItemRecord, query: &KeychainQuery) -> bool {
        if item.sec_class != query.sec_class {
            return false;
        }
        if query
            .service
            .as_deref()
            .is_some_and(|svc| item.service.as_deref() != Some(svc))
        {
            return false;
        }
        if query
            .access_group
            .as_deref()
            .is_some_and(|ag| item.access_group.as_deref() != Some(ag))
        {
            return false;
        }
        if !query.synchronizable.matches(item.synchronizable) {
            return false;
        }
        if query
            .label
            .as_deref()
            .is_some_and(|label| item.label.as_deref() != Some(label))
        {
            return false;
        }
        if query
            .protocol
            .is_some_and(|proto| item.protocol != Some(proto))
        {
            return false;
        }
        if query
            .account
            .as_deref()
            .is_some_and(|account| item.account.as_deref() != Some(account))
        {
            return false;
        }
        if query
            .server
            .as_deref()
            .is_some_and(|server| item.server.as_deref() != Some(server))
        {
            return false;
        }
        if query
            .path
            .as_deref()
            .is_some_and(|path| item.path.as_deref() != Some(path))
        {
            return false;
        }
        if query.port.is_some_and(|port| item.port != Some(port)) {
            return false;
        }
        if query
            .security_domain
            .as_deref()
            .is_some_and(|domain| item.security_domain.as_deref() != Some(domain))
        {
            return false;
        }
        if query
            .auth_type
            .is_some_and(|auth| item.auth_type != Some(auth))
        {
            return false;
        }
        true
    }

    fn is_duplicate(a: &KeychainItemRecord, b: &KeychainItemRecord) -> bool {
        a.sec_class == b.sec_class
            && a.service == b.service
            && a.access_group == b.access_group
            && a.synchronizable == b.synchronizable
            && a.protocol == b.protocol
            && a.account == b.account
            && a.server == b.server
            && a.path == b.path
            && a.port == b.port
            && a.security_domain == b.security_domain
            && a.auth_type == b.auth_type
    }
}

impl KeychainBackend for InMemoryKeychainBackend {
    fn copy_matching(&self, query: &KeychainQuery) -> Result<Vec<KeychainItemRecord>, SecError> {
        let mut matched = Vec::new();
        for item in &self.items {
            if Self::matches_query(item, query) {
                matched.push(item.clone());
                if !query.match_limit_all {
                    break;
                }
            }
        }
        if matched.is_empty() {
            Err(SecError::ItemNotFound)
        } else {
            Ok(matched)
        }
    }

    fn add(&mut self, item: KeychainItemRecord) -> Result<(), SecError> {
        if self.items.iter().any(|existing| Self::is_duplicate(existing, &item)) {
            return Err(SecError::DuplicateItem);
        }
        self.items.push(item);
        Ok(())
    }

    fn update(
        &mut self,
        query: &KeychainQuery,
        payload: &KeychainUpdatePayload,
    ) -> Result<(), SecError> {
        let mut updated = 0usize;
        for item in &mut self.items {
            if Self::matches_query(item, query) {
                item.secret_data = payload.secret_data.clone();
                item.creator = payload.creator;
                updated += 1;
                if !query.match_limit_all {
                    break;
                }
            }
        }
        if updated == 0 {
            Err(SecError::ItemNotFound)
        } else {
            Ok(())
        }
    }

    fn delete(&mut self, query: &KeychainQuery) -> Result<usize, SecError> {
        let before = self.items.len();
        self.items.retain(|item| !Self::matches_query(item, query));
        let removed = before - self.items.len();
        if removed == 0 {
            Err(SecError::ItemNotFound)
        } else {
            Ok(removed)
        }
    }
}

/// Faithful port of `CreateQuery(vlc_keystore *p_keystore)`.
pub fn create_query(config: &KeychainConfig) -> KeychainQuery {
    let service = match config.platform {
        KeychainPlatform::MacOs => Some(KEYCHAIN_SERVICE_NAME.to_string()),
        KeychainPlatform::AppleMobile => None,
    };

    KeychainQuery {
        sec_class: SecClass::InternetPassword,
        service,
        access_group: config.access_group.clone(),
        synchronizable: config.synchronize.to_synchronizable(),
        accessible: None,
        label: None,
        protocol: None,
        account: None,
        server: None,
        path: None,
        port: None,
        security_domain: None,
        auth_type: None,
        return_ref: false,
        return_attributes: false,
        return_data: false,
        match_limit_all: false,
    }
}

/// Faithful port of `SetAccessibilityForQuery(vlc_keystore *, NSMutableDictionary *)`.
pub fn set_accessibility_for_query(config: &KeychainConfig, query: &mut KeychainQuery) {
    if config.accessibility_type != AccessibilityType::SystemDefault {
        query.accessible = Some(config.accessibility_type);
    }
}

/// Faithful port of `SetAttributesForQuery(ppsz_values, query, psz_label)`.
pub fn set_attributes_for_query(
    values: &KeystoreValues,
    query: &mut KeychainQuery,
    label: Option<&str>,
) -> VlcResult<()> {
    if let Some(lbl) = label {
        query.label = Some(lbl.to_string());
    }

    if let Some(proto_str) = values.protocol() {
        let proto = SecProtocol::from_vlc_str(proto_str).ok_or_else(|| {
            VlcError::Generic(format!("unsupported keychain protocol: {proto_str}"))
        })?;
        query.protocol = Some(proto);
    }

    if let Some(user) = values.user() {
        query.account = Some(user.to_string());
    }
    if let Some(server) = values.server() {
        query.server = Some(server.to_string());
    }
    if let Some(path) = values.path() {
        query.path = Some(path.to_string());
    }
    if let Some(port_str) = values.port() {
        query.port = Some(parse_c_atoi(port_str));
    }
    if let Some(realm) = values.realm() {
        query.security_domain = Some(realm.to_string());
    }

    if let (Some(authtype), Some(proto_str)) = (values.authtype(), values.protocol()) {
        if ascii_starts_with_ignore_case(proto_str, "http") {
            if let Some(auth) = bsearch_ascii_case(HTTP_AUTH_TABLE, authtype) {
                query.auth_type = Some(auth);
            }
        } else if proto_str.eq_ignore_ascii_case("smb") && authtype == "2" {
            query.auth_type = Some(SecAuthType::Msn);
        }
    }

    Ok(())
}

/// Faithful port of `FillEntryValues(const NSDictionary *item, char *ppsz_values[KEY_MAX])`.
pub fn fill_entry_values(item: &KeychainItemRecord) -> KeystoreValues {
    let mut values = KeystoreValues::new();

    if let Some(proto) = item.protocol {
        values.set(KeystoreKey::Protocol, proto.as_sec_attr());
    }
    if let Some(ref user) = item.account {
        values.set(KeystoreKey::User, user.clone());
    }
    if let Some(ref server) = item.server {
        values.set(KeystoreKey::Server, server.clone());
    }
    if let Some(ref path) = item.path {
        values.set(KeystoreKey::Path, path.clone());
    }
    if let Some(port) = item.port {
        values.set(KeystoreKey::Port, port.to_string());
    }
    if let Some(ref realm) = item.security_domain {
        values.set(KeystoreKey::Realm, realm.clone());
    }

    let auth_val = match item.protocol {
        Some(SecProtocol::Http | SecProtocol::Https) => match item.auth_type {
            Some(SecAuthType::HttpBasic) => Some("Basic"),
            Some(SecAuthType::HttpDigest) => Some("Digest"),
            _ => None,
        },
        Some(SecProtocol::Smb) => match item.auth_type {
            Some(SecAuthType::Msn) => Some("2"),
            _ => None,
        },
        _ => None,
    };
    if let Some(val) = auth_val {
        values.set(KeystoreKey::Authtype, val);
    }

    values
}

/// Pure-Rust keystore instance opened via `Open(vlc_object_t *)`.
#[derive(Debug, Clone)]
pub struct KeychainKeystore<B: KeychainBackend> {
    config: KeychainConfig,
    backend: B,
}

impl KeychainKeystore<InMemoryKeychainBackend> {
    /// Opens an in-memory Keychain keystore with the provided configuration.
    pub fn new_in_memory(config: KeychainConfig) -> Self {
        Self::open(config, InMemoryKeychainBackend::new())
    }
}

impl<B: KeychainBackend> KeychainKeystore<B> {
    /// Faithful port of `Open(vlc_object_t *)`, binding `Store`, `Find`, and `Remove`
    /// onto a `KeychainKeystore` instance.
    pub fn open(config: KeychainConfig, backend: B) -> Self {
        Self { config, backend }
    }

    pub fn config(&self) -> &KeychainConfig {
        &self.config
    }

    pub fn backend(&self) -> &B {
        &self.backend
    }

    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Faithful port of `Store(p_keystore, ppsz_values, p_secret, i_secret_len, psz_label)`.
    pub fn store(
        &mut self,
        values: &KeystoreValues,
        secret: &[u8],
        label: Option<&str>,
    ) -> VlcResult<()> {
        if values.protocol().is_none() {
            return Err(VlcError::Generic(
                "KEY_PROTOCOL is required to store a keychain entry".to_string(),
            ));
        }

        let mut search_query = create_query(&self.config);
        set_attributes_for_query(values, &mut search_query, label)?;
        search_query.return_ref = true;

        let op_result = match self.backend.copy_matching(&search_query) {
            Ok(_) => {
                let payload = KeychainUpdatePayload {
                    secret_data: secret.to_vec(),
                    creator: Some(K_VLC4_CREATOR),
                };
                self.backend.update(&search_query, &payload)
            }
            Err(SecError::ItemNotFound) => {
                let mut insert_query = create_query(&self.config);
                let _ = set_attributes_for_query(values, &mut insert_query, label);
                set_accessibility_for_query(&self.config, &mut insert_query);

                let synchronizable = match insert_query.synchronizable {
                    SynchronizableValue::Bool(b) => b,
                    SynchronizableValue::Any => false,
                };

                let record = KeychainItemRecord {
                    sec_class: insert_query.sec_class,
                    service: insert_query.service,
                    access_group: insert_query.access_group,
                    synchronizable,
                    accessible: insert_query.accessible,
                    label: insert_query.label,
                    protocol: insert_query.protocol,
                    account: insert_query.account,
                    server: insert_query.server,
                    path: insert_query.path,
                    port: insert_query.port,
                    security_domain: insert_query.security_domain,
                    auth_type: insert_query.auth_type,
                    creator: Some(K_VLC4_CREATOR),
                    secret_data: secret.to_vec(),
                };
                self.backend.add(record)
            }
            Err(err) => Err(err),
        };

        op_result.map_err(|status| {
            VlcError::Generic(format!(
                "Storage failed ({}: '{}')",
                status.to_os_status(),
                status.message()
            ))
        })
    }

    /// Faithful port of `Find(p_keystore, ppsz_values, pp_entries)` returning entries
    /// (or empty `Vec` on attribute error / no matches, matching `unsigned int` 0 return).
    pub fn find(&self, values: &KeystoreValues) -> Vec<KeystoreEntry> {
        self.try_find(values).unwrap_or_default()
    }

    /// Checked variant of `Find` surfacing attribute/lookup errors as `VlcResult`.
    pub fn try_find(&self, values: &KeystoreValues) -> VlcResult<Vec<KeystoreEntry>> {
        let mut base_lookup_query = create_query(&self.config);
        set_attributes_for_query(values, &mut base_lookup_query, None)?;

        let mut search_query = base_lookup_query.clone();
        search_query.return_attributes = true;
        search_query.match_limit_all = true;

        let list_of_results = match self.backend.copy_matching(&search_query) {
            Ok(items) => items,
            Err(SecError::ItemNotFound) => return Ok(Vec::new()),
            Err(err) => {
                return Err(VlcError::Generic(format!(
                    "lookup failed ({}: '{}')",
                    err.to_os_status(),
                    err.message()
                )));
            }
        };

        let mut entries = Vec::with_capacity(list_of_results.len());
        for keychain_item in &list_of_results {
            let entry_values = fill_entry_values(keychain_item);

            let mut password_fetch_query = base_lookup_query.clone();
            password_fetch_query.return_data = true;
            password_fetch_query.match_limit_all = false;
            if let Some(ref account_name) = keychain_item.account {
                password_fetch_query.account = Some(account_name.clone());
            }

            let secret_items = self.backend.copy_matching(&password_fetch_query).map_err(|err| {
                VlcError::Generic(format!(
                    "Lookup error: {} ({})",
                    err.to_os_status(),
                    err.message()
                ))
            })?;

            let secret_record = secret_items.first().ok_or_else(|| {
                VlcError::Generic(format!(
                    "Lookup error: {} ({})",
                    ERR_SEC_ITEM_NOT_FOUND,
                    error_for_status(ERR_SEC_ITEM_NOT_FOUND)
                ))
            })?;

            let (_fmt, decoded_secret) =
                decode_secret_for_creator(&secret_record.secret_data, keychain_item.creator);

            entries.push(KeystoreEntry::new(entry_values, decoded_secret));
        }

        Ok(entries)
    }

    /// Faithful port of `Remove(p_keystore, ppsz_values)` returning the number of deleted entries.
    pub fn remove(&mut self, values: &KeystoreValues) -> VlcResult<usize> {
        let mut query = create_query(&self.config);
        if set_attributes_for_query(values, &mut query, None).is_err() {
            return Ok(0);
        }

        query.return_attributes = true;
        query.match_limit_all = true;

        let list_of_results = match self.backend.copy_matching(&query) {
            Ok(items) => items,
            Err(_) => return Ok(0),
        };
        let count = list_of_results.len();

        self.backend.delete(&query).map_err(|err| {
            VlcError::Generic(format!(
                "deleting items matching the provided attributes failed ({}: '{}')",
                err.to_os_status(),
                err.message()
            ))
        })?;

        Ok(count)
    }
}

/// Case-insensitive binary search matching `bsearch(..., vlc2secattr_cmp)` with `strcasecmp`.
fn bsearch_ascii_case<T: Copy>(table: &[(&str, T)], key: &str) -> Option<T> {
    let idx = table
        .binary_search_by(|(entry_key, _)| cmp_ascii_case(entry_key, key))
        .ok()?;
    Some(table[idx].1)
}

fn cmp_ascii_case(a: &str, b: &str) -> Ordering {
    let mut ia = a.bytes().map(|c| c.to_ascii_lowercase());
    let mut ib = b.bytes().map(|c| c.to_ascii_lowercase());
    loop {
        match (ia.next(), ib.next()) {
            (Some(ca), Some(cb)) => match ca.cmp(&cb) {
                Ordering::Equal => continue,
                non_eq => return non_eq,
            },
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (None, None) => return Ordering::Equal,
        }
    }
}

fn ascii_starts_with_ignore_case(haystack: &str, prefix: &str) -> bool {
    haystack
        .get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
}

/// Safe Rust equivalent of C `atoi(const char *)` used for `KEY_PORT`.
pub fn parse_c_atoi(s: &str) -> i32 {
    let trimmed = s.trim_start();
    let mut chars = trimmed.bytes().peekable();
    let mut sign: i64 = 1;
    match chars.peek().copied() {
        Some(b'-') => {
            sign = -1;
            chars.next();
        }
        Some(b'+') => {
            chars.next();
        }
        _ => {}
    }

    let mut acc: i64 = 0;
    for b in chars {
        if !b.is_ascii_digit() {
            break;
        }
        acc = acc.saturating_mul(10).saturating_add(i64::from(b - b'0'));
    }

    let signed = acc.saturating_mul(sign);
    signed.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constants_and_error_for_status() {
        assert_eq!(K_VLC4_CREATOR, 0x766c_6334);
        assert_eq!(SYNC_LIST.len(), 3);
        assert_eq!(ACCESSIBILITY_LIST.len(), 8);

        assert_eq!(error_for_status(ERR_SEC_UNIMPLEMENTED), "Query unimplemented");
        assert_eq!(error_for_status(ERR_SEC_PARAM), "Faulty parameter");
        assert_eq!(error_for_status(ERR_SEC_ALLOCATE), "Allocation failure");
        assert_eq!(error_for_status(ERR_SEC_NOT_AVAILABLE), "Query not available");
        assert_eq!(error_for_status(ERR_SEC_DUPLICATE_ITEM), "Duplicated item");
        assert_eq!(error_for_status(ERR_SEC_ITEM_NOT_FOUND), "Item not found");
        assert_eq!(
            error_for_status(ERR_SEC_INTERACTION_NOT_ALLOWED),
            "Interaction not allowed"
        );
        assert_eq!(error_for_status(ERR_SEC_DECODE), "Decoding failure");
        assert_eq!(error_for_status(ERR_SEC_AUTH_FAILED), "Authentication failure");
        assert_eq!(
            error_for_status(ERR_SEC_ICLOUD_KEYCHAIN_FAILURE),
            "iCloud Keychain failure"
        );
        assert_eq!(error_for_status(-99999), "Unknown generic error");

        assert_eq!(AccessibilityType::from_int(0).sec_attr_name(), None);
        assert_eq!(
            AccessibilityType::from_int(2).sec_attr_name(),
            Some("kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly")
        );
        assert_eq!(
            AccessibilityType::from_int(7).sec_attr_name(),
            Some("kSecAttrAccessibleWhenUnlockedThisDeviceOnly")
        );
        assert_eq!(SyncMode::from_int(0), SyncMode::Yes);
        assert_eq!(SyncMode::from_int(1), SyncMode::No);
        assert_eq!(SyncMode::from_int(2), SyncMode::Any);
        assert_eq!(SyncMode::from_int(99), SyncMode::No);
    }

    #[test]
    fn test_protocol_and_authtype_attribute_mapping() {
        let mut query = create_query(&KeychainConfig::default());
        let values = KeystoreValues::from_pairs([
            (KeystoreKey::Protocol, "HTTPS"),
            (KeystoreKey::User, "alice"),
            (KeystoreKey::Server, "media.example.org"),
            (KeystoreKey::Path, "/stream"),
            (KeystoreKey::Port, " 8443abc"),
            (KeystoreKey::Realm, "VLC"),
            (KeystoreKey::Authtype, "digest"),
        ]);

        set_attributes_for_query(&values, &mut query, Some("My Stream")).unwrap();
        assert_eq!(query.protocol, Some(SecProtocol::Https));
        assert_eq!(query.account.as_deref(), Some("alice"));
        assert_eq!(query.server.as_deref(), Some("media.example.org"));
        assert_eq!(query.path.as_deref(), Some("/stream"));
        assert_eq!(query.port, Some(8443));
        assert_eq!(query.security_domain.as_deref(), Some("VLC"));
        assert_eq!(query.auth_type, Some(SecAuthType::HttpDigest));
        assert_eq!(query.label.as_deref(), Some("My Stream"));

        let mut smb_query = create_query(&KeychainConfig::default());
        let smb_values = KeystoreValues::from_pairs([
            (KeystoreKey::Protocol, "SMB"),
            (KeystoreKey::Authtype, "2"),
        ]);
        set_attributes_for_query(&smb_values, &mut smb_query, None).unwrap();
        assert_eq!(smb_query.protocol, Some(SecProtocol::Smb));
        assert_eq!(smb_query.auth_type, Some(SecAuthType::Msn));

        let mut bad_query = create_query(&KeychainConfig::default());
        let bad_values = KeystoreValues::from_pairs([(KeystoreKey::Protocol, "gopher")]);
        assert!(set_attributes_for_query(&bad_values, &mut bad_query, None).is_err());
        assert_eq!(parse_c_atoi(""), 0);
        assert_eq!(parse_c_atoi("-21"), -21);
    }

    #[test]
    fn test_create_query_platform_and_sync_modes() {
        let mac_cfg = KeychainConfig {
            synchronize: SyncMode::Any,
            accessibility_type: AccessibilityType::WhenUnlocked,
            access_group: Some("com.videolan.vlc".to_string()),
            platform: KeychainPlatform::MacOs,
        };
        let mut mac_q = create_query(&mac_cfg);
        set_accessibility_for_query(&mac_cfg, &mut mac_q);
        assert_eq!(mac_q.service.as_deref(), Some(KEYCHAIN_SERVICE_NAME));
        assert_eq!(mac_q.access_group.as_deref(), Some("com.videolan.vlc"));
        assert_eq!(mac_q.synchronizable, SynchronizableValue::Any);
        assert_eq!(mac_q.accessible, Some(AccessibilityType::WhenUnlocked));

        let ios_cfg = KeychainConfig {
            synchronize: SyncMode::Yes,
            accessibility_type: AccessibilityType::SystemDefault,
            access_group: None,
            platform: KeychainPlatform::AppleMobile,
        };
        let mut ios_q = create_query(&ios_cfg);
        set_accessibility_for_query(&ios_cfg, &mut ios_q);
        assert_eq!(ios_q.service, None);
        assert_eq!(ios_q.synchronizable, SynchronizableValue::Bool(true));
        assert_eq!(ios_q.accessible, None);
    }

    #[test]
    fn test_store_find_update_remove_lifecycle() {
        let mut ks = KeychainKeystore::new_in_memory(KeychainConfig::default());

        let invalid = KeystoreValues::from_pairs([(KeystoreKey::Server, "example.com")]);
        assert!(ks.store(&invalid, b"pw", None).is_err());

        let creds = KeystoreValues::from_pairs([
            (KeystoreKey::Protocol, "sftp"),
            (KeystoreKey::User, "bob"),
            (KeystoreKey::Server, "nas.local"),
            (KeystoreKey::Port, "22"),
        ]);
        ks.store(&creds, b"initial-secret", Some("NAS SFTP"))
            .unwrap();

        let lookup = KeystoreValues::from_pairs([
            (KeystoreKey::Protocol, "sftp"),
            (KeystoreKey::Server, "nas.local"),
        ]);
        let found = ks.find(&lookup);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].values.protocol(), Some("ssh "));
        assert_eq!(found[0].values.user(), Some("bob"));
        assert_eq!(found[0].values.port(), Some("22"));
        assert_eq!(found[0].secret, b"initial-secret");

        // Updating existing entry replaces secret and keeps creator = K_VLC4_CREATOR
        ks.store(&creds, b"rotated-secret", Some("NAS SFTP"))
            .unwrap();
        let updated = ks.find(&lookup);
        assert_eq!(updated.len(), 1);
        assert_eq!(updated[0].secret, b"rotated-secret");

        let removed = ks.remove(&lookup).unwrap();
        assert_eq!(removed, 1);
        assert!(ks.find(&lookup).is_empty());
    }

    #[test]
    fn test_vlc3_vs_vlc4_secret_format_decoding() {
        let mut ks = KeychainKeystore::new_in_memory(KeychainConfig::default());

        // Legacy VLC 3 item: no kSecAttrCreator
        ks.backend_mut().insert_raw_record(KeychainItemRecord {
            sec_class: SecClass::InternetPassword,
            service: Some(KEYCHAIN_SERVICE_NAME.to_string()),
            access_group: None,
            synchronizable: false,
            accessible: None,
            label: None,
            protocol: Some(SecProtocol::Http),
            account: Some("legacy".to_string()),
            server: Some("old.example.com".to_string()),
            path: None,
            port: Some(80),
            security_domain: None,
            auth_type: Some(SecAuthType::HttpBasic),
            creator: None,
            secret_data: b"pass3".to_vec(),
        });

        let v4_creds = KeystoreValues::from_pairs([
            (KeystoreKey::Protocol, "http"),
            (KeystoreKey::User, "modern"),
            (KeystoreKey::Server, "old.example.com"),
            (KeystoreKey::Port, "80"),
            (KeystoreKey::Authtype, "Basic"),
        ]);
        ks.store(&v4_creds, b"pass4", None).unwrap();

        let query = KeystoreValues::from_pairs([
            (KeystoreKey::Protocol, "http"),
            (KeystoreKey::Server, "old.example.com"),
        ]);
        let entries = ks.find(&query);
        assert_eq!(entries.len(), 2);

        let legacy_entry = entries
            .iter()
            .find(|e| e.values.user() == Some("legacy"))
            .unwrap();
        assert_eq!(legacy_entry.secret, b"pass3\0");
        assert_eq!(legacy_entry.values.authtype(), Some("Basic"));

        let modern_entry = entries
            .iter()
            .find(|e| e.values.user() == Some("modern"))
            .unwrap();
        assert_eq!(modern_entry.secret, b"pass4");
    }
}
