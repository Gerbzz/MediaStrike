//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/addons/VLCAddonListItem.h`.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2014 VideoLAN and authors
//! - Authors: Felix Paul Kühne, David Fuhrmann
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (as distributed in VideoLAN VLC).
//!
//! Defines [`VlcAddonListItem`], the macOS addons manager list-item wrapper around
//! a thread-safe shared [`AddonEntry`] (`addon_entry_t`), exposing UUID bytes,
//! metadata strings, installation status, and [`AddonType`].

use std::sync::{Arc, Mutex, MutexGuard};

use crate::prelude::{VlcError, VlcResult};

/// Size in bytes of a binary VLC addon UUID (`ADDON_UUID_SIZE`).
pub const ADDON_UUID_SIZE: usize = 16;

/// Hyphenated ASCII string length of a VLC addon UUID (`ADDON_UUID_PSZ_SIZE`).
pub const ADDON_UUID_PSZ_SIZE: usize = ADDON_UUID_SIZE * 2 + 4;

/// Binary 128-bit addon identifier (`addon_uuid_t`).
pub type AddonUuid = [u8; ADDON_UUID_SIZE];

/// Addon category matching upstream `addon_type_t` in `vlc_addons.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum AddonType {
    #[default]
    Unknown = 0,
    Extension = 1,
    PlaylistParser = 2,
    ServiceDiscovery = 3,
    Skin2 = 4,
    Plugin = 5,
    Interface = 6,
    Meta = 7,
    Other = 8,
}

/// Addon installation lifecycle state matching upstream `addon_state_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum AddonState {
    #[default]
    NotInstalled = 0,
    Installing = 1,
    Installed = 2,
    Uninstalling = 3,
}

/// Underlying addon descriptor mirrored from `struct addon_entry_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AddonEntry {
    pub addon_type: AddonType,
    pub state: AddonState,
    pub uuid: AddonUuid,
    pub name: String,
    pub author: String,
    pub version: String,
    pub description: String,
}

impl AddonEntry {
    /// Creates a new [`AddonEntry`] with the provided core metadata.
    pub fn new(
        addon_type: AddonType,
        state: AddonState,
        uuid: AddonUuid,
        name: impl Into<String>,
        author: impl Into<String>,
        version: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        Self {
            addon_type,
            state,
            uuid,
            name: name.into(),
            author: author.into(),
            version: version.into(),
            description: description.into(),
        }
    }
}

/// Parses a hyphenated 36-character hex UUID string into [`AddonUuid`].
pub fn parse_addon_uuid(psz_uuid: &str) -> VlcResult<AddonUuid> {
    if psz_uuid.len() < ADDON_UUID_PSZ_SIZE {
        return Err(VlcError::InvalidArg(format!(
            "addon UUID string too short: expected at least {ADDON_UUID_PSZ_SIZE} chars, got {}",
            psz_uuid.len()
        )));
    }

    let bytes = psz_uuid.as_bytes();
    let mut uuid = [0u8; ADDON_UUID_SIZE];
    let mut i = 0usize;
    let mut j = 0usize;

    while i < ADDON_UUID_PSZ_SIZE && j < ADDON_UUID_SIZE {
        if bytes[i] == b'-' {
            i += 1;
            continue;
        }
        if i + 2 > bytes.len() {
            return Err(VlcError::InvalidArg("truncated hex byte in addon UUID".to_string()));
        }
        let hex_pair = std::str::from_utf8(&bytes[i..i + 2])
            .map_err(|_| VlcError::InvalidArg("non-UTF-8 addon UUID".to_string()))?;
        uuid[j] = u8::from_str_radix(hex_pair, 16)
            .map_err(|_| VlcError::InvalidArg(format!("invalid hex byte {hex_pair:?} in addon UUID")))?;
        j += 1;
        i += 2;
    }

    if j != ADDON_UUID_SIZE {
        return Err(VlcError::InvalidArg("incomplete addon UUID".to_string()));
    }

    Ok(uuid)
}

/// Formats an [`AddonUuid`] into canonical lowercase hyphenated hex form (`8-4-4-4-12`).
pub fn format_addon_uuid(uuid: &AddonUuid) -> String {
    let mut out = String::with_capacity(ADDON_UUID_PSZ_SIZE);
    for (idx, byte) in uuid.iter().enumerate() {
        if idx == 4 || idx == 6 || idx == 8 || idx == 10 {
            out.push('-');
        }
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// Pure-Rust representation of the Objective-C `VLCAddonListItem` interface
/// declared in `modules/gui/macosx/windows/addons/VLCAddonListItem.h`.
///
/// Retains a shared, mutex-protected [`AddonEntry`] (`addon_entry_t *`) and
/// provides synchronized read accessors for the macOS addons manager UI.
#[derive(Debug, Clone)]
pub struct VlcAddonListItem {
    entry: Arc<Mutex<AddonEntry>>,
}

impl VlcAddonListItem {
    /// Initializes a list item retaining a shared handle to `entry`
    /// (mirrors `- (id)initWithAddon:(addon_entry_t *)p_entry`).
    pub fn init_with_addon(entry: Arc<Mutex<AddonEntry>>) -> Self {
        Self { entry }
    }

    /// Convenience constructor wrapping an owned [`AddonEntry`].
    pub fn from_entry(entry: AddonEntry) -> Self {
        Self {
            entry: Arc::new(Mutex::new(entry)),
        }
    }

    /// Returns a clone of the underlying shared entry handle.
    pub fn entry(&self) -> &Arc<Mutex<AddonEntry>> {
        &self.entry
    }

    fn lock_entry(&self) -> MutexGuard<'_, AddonEntry> {
        self.entry
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Returns the raw 16-byte addon UUID (`- (NSData *)uuid`).
    pub fn uuid(&self) -> Vec<u8> {
        self.lock_entry().uuid.to_vec()
    }

    /// Returns the fixed-size 16-byte addon UUID array.
    pub fn uuid_bytes(&self) -> AddonUuid {
        self.lock_entry().uuid
    }

    /// Returns the display name of the addon (`- (NSString *)name`).
    pub fn name(&self) -> String {
        self.lock_entry().name.clone()
    }

    /// Returns the author name of the addon (`- (NSString *)author`).
    pub fn author(&self) -> String {
        self.lock_entry().author.clone()
    }

    /// Returns the version string of the addon (`- (NSString *)version`).
    pub fn version(&self) -> String {
        self.lock_entry().version.clone()
    }

    /// Returns the description text of the addon (`- (NSString *)description`).
    pub fn description(&self) -> String {
        self.lock_entry().description.clone()
    }

    /// Returns `true` when the addon state is [`AddonState::Installed`]
    /// (`- (BOOL)isInstalled`).
    pub fn is_installed(&self) -> bool {
        self.lock_entry().state == AddonState::Installed
    }

    /// Returns the addon's category (`- (addon_type_t)type`).
    pub fn addon_type(&self) -> AddonType {
        self.lock_entry().addon_type
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_exposes_addon_metadata_and_uuid() {
        let uuid = [
            0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x10, 0x32, 0x54, 0x76, 0x98, 0xba,
            0xdc, 0xfe,
        ];
        let entry = Arc::new(Mutex::new(AddonEntry::new(
            AddonType::Extension,
            AddonState::Installed,
            uuid,
            "VLSub",
            "VideoLAN",
            "0.11.1",
            "Download subtitles from OpenSubtitles",
        )));

        let item = VlcAddonListItem::init_with_addon(Arc::clone(&entry));
        assert_eq!(item.uuid(), uuid.to_vec());
        assert_eq!(item.uuid_bytes(), uuid);
        assert_eq!(item.name(), "VLSub");
        assert_eq!(item.author(), "VideoLAN");
        assert_eq!(item.version(), "0.11.1");
        assert_eq!(item.description(), "Download subtitles from OpenSubtitles");
        assert!(item.is_installed());
        assert_eq!(item.addon_type(), AddonType::Extension);
    }

    #[test]
    fn item_reflects_shared_entry_state_updates() {
        let entry = Arc::new(Mutex::new(AddonEntry::new(
            AddonType::Skin2,
            AddonState::NotInstalled,
            [0u8; ADDON_UUID_SIZE],
            "DarkSkin",
            "Author",
            "1.0",
            "Custom skin",
        )));
        let item = VlcAddonListItem::init_with_addon(Arc::clone(&entry));
        assert!(!item.is_installed());
        assert_eq!(item.addon_type(), AddonType::Skin2);

        {
            let mut guard = entry.lock().expect("lock should succeed");
            guard.state = AddonState::Installing;
        }
        assert!(!item.is_installed());

        {
            let mut guard = entry.lock().expect("lock should succeed");
            guard.state = AddonState::Installed;
            guard.addon_type = AddonType::Interface;
        }
        assert!(item.is_installed());
        assert_eq!(item.addon_type(), AddonType::Interface);
    }

    #[test]
    fn uuid_roundtrip_and_validation() {
        let text = "550e8400-e29b-41d4-a716-446655440000";
        let parsed = parse_addon_uuid(text).expect("valid UUID should parse");
        assert_eq!(format_addon_uuid(&parsed), text);

        let err = parse_addon_uuid("too-short").expect_err("short UUID must fail");
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let bad_hex = parse_addon_uuid("zzzzzzzz-e29b-41d4-a716-446655440000")
            .expect_err("non-hex UUID must fail");
        assert!(matches!(bad_hex, VlcError::InvalidArg(_)));
    }
}
