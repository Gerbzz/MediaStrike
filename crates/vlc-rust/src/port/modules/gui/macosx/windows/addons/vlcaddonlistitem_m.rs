//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/addons/VLCAddonListItem.m`
//! (and its companion declarations from `VLCAddonListItem.h` and `include/vlc_addons.h`).
//!
//! Original upstream provenance:
//! - `modules/gui/macosx/windows/addons/VLCAddonListItem.m`
//!   Copyright (C) 2014 VideoLAN and authors
//!   Authors: Felix Paul Kühne, David Fuhrmann
//!   License: GPL-2.0-or-later
//! - `include/vlc_addons.h`
//!   Copyright (C) 2013 VideoLAN and authors
//!   License: LGPL-2.1-or-later
//!
//! In Objective-C, `VLCAddonListItem` retains an `addon_entry_t *` via
//! `addon_entry_Hold` / `addon_entry_Release` and guards every property read
//! with `vlc_mutex_lock(&p_addon_entry->lock)` / `vlc_mutex_unlock`.
//! In safe Rust, shared ownership and per-entry mutual exclusion are modeled
//! with `Arc<Mutex<AddonEntry>>`.

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard};

#[allow(unused_imports)]
use crate::prelude::*;

/// Maximum addon rating score (`ADDON_MAX_SCORE`, representing 5.00 in hundredths).
pub const ADDON_MAX_SCORE: i32 = 5 * 100;

/// Binary length in bytes of an addon UUID (`ADDON_UUID_SIZE`).
pub const ADDON_UUID_SIZE: usize = 16;

/// Formatted ASCII length of a hyphenated addon UUID string (`ADDON_UUID_PSZ_SIZE`).
pub const ADDON_UUID_PSZ_SIZE: usize = ADDON_UUID_SIZE * 2 + 4;

/// Addon entry flag: installation inconsistency detected (`ADDON_BROKEN`).
pub const ADDON_BROKEN: u32 = 1;

/// Addon entry flag: manifest present; files can be installed or removed (`ADDON_MANAGEABLE`).
pub const ADDON_MANAGEABLE: u32 = 1 << 1;

/// Addon entry flag: newer version available (`ADDON_UPDATABLE`).
pub const ADDON_UPDATABLE: u32 = 1 << 2;

/// 16-byte binary UUID identifying an addon (`addon_uuid_t`).
pub type AddonUuid = [u8; ADDON_UUID_SIZE];

/// Shared thread-safe handle to an [`AddonEntry`] (`addon_entry_t *` with refcounting).
pub type AddonEntryHandle = Arc<Mutex<AddonEntry>>;

/// Category of an addon (`addon_type_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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

/// Installation lifecycle state of an addon (`addon_state_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AddonState {
    #[default]
    NotInstalled = 0,
    Installing = 1,
    Installed = 2,
    Uninstalling = 3,
}

/// Descriptor for an individual file belonging to an addon (`addon_file_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AddonFile {
    pub filetype: AddonType,
    pub download_uri: Option<String>,
    pub filename: Option<String>,
}

/// Core metadata and state for a VLC addon (`struct addon_entry_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AddonEntry {
    pub addon_type: AddonType,
    pub state: AddonState,
    pub flags: u32,
    pub uuid: AddonUuid,
    pub name: Option<String>,
    pub summary: Option<String>,
    pub description: Option<String>,
    pub author: Option<String>,
    pub source_uri: Option<String>,
    pub image_uri: Option<String>,
    pub image_data: Option<String>,
    pub version: Option<String>,
    pub downloads: i64,
    pub score: i32,
    pub source_module: Option<String>,
    pub archive_uri: Option<String>,
    pub files: Vec<AddonFile>,
}

impl AddonEntry {
    /// Creates a new default-initialized [`AddonEntry`] wrapped in a shared handle,
    /// mirroring `addon_entry_New()`.
    pub fn new_handle() -> AddonEntryHandle {
        Arc::new(Mutex::new(Self::default()))
    }
}

/// Thread-safe view wrapper around a shared [`AddonEntry`],
/// porting `VLCAddonListItem` from `VLCAddonListItem.m`.
#[derive(Clone)]
pub struct VlcAddonListItem {
    entry: AddonEntryHandle,
}

impl fmt::Debug for VlcAddonListItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let guard = self.lock_entry();
        f.debug_struct("VlcAddonListItem")
            .field("name", &guard.name)
            .field("author", &guard.author)
            .field("version", &guard.version)
            .field("state", &guard.state)
            .field("addon_type", &guard.addon_type)
            .finish()
    }
}

impl VlcAddonListItem {
    /// Retains a shared handle to `entry`, mirroring `-[VLCAddonListItem initWithAddon:]`
    /// (`addon_entry_Hold(p_entry)`).
    pub fn new(entry: AddonEntryHandle) -> Self {
        Self { entry }
    }

    /// Convenience constructor wrapping an owned [`AddonEntry`] into a retained handle.
    pub fn from_entry(entry: AddonEntry) -> Self {
        Self {
            entry: Arc::new(Mutex::new(entry)),
        }
    }

    /// Returns a cloned handle to the underlying [`AddonEntry`].
    pub fn entry_handle(&self) -> AddonEntryHandle {
        Arc::clone(&self.entry)
    }

    fn lock_entry(&self) -> MutexGuard<'_, AddonEntry> {
        match self.entry.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    /// Returns the 16-byte binary UUID as a `Vec<u8>`, mirroring `-[VLCAddonListItem uuid]`
    /// (`[NSData dataWithBytes:p_addon_entry->uuid length:sizeof(p_addon_entry->uuid)]`).
    pub fn uuid(&self) -> Vec<u8> {
        let guard = self.lock_entry();
        guard.uuid.to_vec()
    }

    /// Returns the fixed-size 16-byte UUID array under the entry lock.
    pub fn uuid_bytes(&self) -> AddonUuid {
        let guard = self.lock_entry();
        guard.uuid
    }

    /// Returns the addon name (or empty string if unset, matching `toNSStr(NULL)`),
    /// mirroring `-[VLCAddonListItem name]`.
    pub fn name(&self) -> String {
        let guard = self.lock_entry();
        guard.name.clone().unwrap_or_default()
    }

    /// Returns the addon author (or empty string if unset),
    /// mirroring `-[VLCAddonListItem author]`.
    pub fn author(&self) -> String {
        let guard = self.lock_entry();
        guard.author.clone().unwrap_or_default()
    }

    /// Returns the addon version string (or empty string if unset),
    /// mirroring `-[VLCAddonListItem version]`.
    pub fn version(&self) -> String {
        let guard = self.lock_entry();
        guard.version.clone().unwrap_or_default()
    }

    /// Returns the addon description (or empty string if unset),
    /// mirroring `-[VLCAddonListItem description]`.
    pub fn description(&self) -> String {
        let guard = self.lock_entry();
        guard.description.clone().unwrap_or_default()
    }

    /// Returns `true` iff the addon's state is [`AddonState::Installed`],
    /// mirroring `-[VLCAddonListItem isInstalled]`.
    pub fn is_installed(&self) -> bool {
        let guard = self.lock_entry();
        guard.state == AddonState::Installed
    }

    /// Returns the addon's [`AddonType`], mirroring `-[VLCAddonListItem type]`.
    pub fn addon_type(&self) -> AddonType {
        let guard = self.lock_entry();
        guard.addon_type
    }
}

/// Parses a hyphenated 36-character hex UUID string into [`AddonUuid`],
/// mirroring `addons_uuid_read` from `include/vlc_addons.h`.
pub fn parse_addon_uuid(psz_uuid: &str) -> VlcResult<AddonUuid> {
    let bytes = psz_uuid.as_bytes();
    if bytes.len() < ADDON_UUID_PSZ_SIZE {
        return Err(VlcError::InvalidArg(format!(
            "addon uuid too short: expected at least {ADDON_UUID_PSZ_SIZE} chars, got {}",
            bytes.len()
        )));
    }

    let mut uuid = [0u8; ADDON_UUID_SIZE];
    let mut i = 0usize;
    let mut j = 0usize;

    while i < ADDON_UUID_PSZ_SIZE && j < ADDON_UUID_SIZE {
        if bytes[i] == b'-' {
            i += 1;
            continue;
        }
        if i + 1 >= bytes.len() {
            return Err(VlcError::InvalidArg("truncated hex byte in addon uuid".into()));
        }
        let hex_pair = std::str::from_utf8(&bytes[i..i + 2])
            .map_err(|_| VlcError::InvalidArg("non-UTF8 byte in addon uuid".into()))?;
        uuid[j] = u8::from_str_radix(hex_pair, 16)
            .map_err(|_| VlcError::InvalidArg(format!("invalid hex byte {hex_pair:?} in addon uuid")))?;
        j += 1;
        i += 2;
    }

    if j != ADDON_UUID_SIZE {
        return Err(VlcError::InvalidArg("incomplete addon uuid".into()));
    }

    Ok(uuid)
}

/// Formats an [`AddonUuid`] using VLC's hyphen placement (`i == 4 || 7 || 9 || 11`),
/// mirroring `addons_uuid_to_psz` from `include/vlc_addons.h`.
pub fn format_addon_uuid(uuid: &AddonUuid) -> String {
    let mut out = String::with_capacity(ADDON_UUID_PSZ_SIZE);
    for (i, &byte) in uuid.iter().enumerate() {
        if matches!(i, 4 | 7 | 9 | 11) {
            out.push('-');
        }
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_item_exposes_fields_and_null_strings_as_empty() {
        let uuid = [
            0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x10, 0x32, 0x54, 0x76, 0x98, 0xba,
            0xdc, 0xfe,
        ];
        let entry = AddonEntry {
            addon_type: AddonType::Extension,
            state: AddonState::Installed,
            uuid,
            name: Some("VLSub".to_string()),
            author: None,
            version: Some("0.11.1".to_string()),
            description: Some("Download subtitles".to_string()),
            ..AddonEntry::default()
        };

        let item = VlcAddonListItem::from_entry(entry);
        assert_eq!(item.uuid(), uuid.to_vec());
        assert_eq!(item.uuid_bytes(), uuid);
        assert_eq!(item.name(), "VLSub");
        assert_eq!(item.author(), "");
        assert_eq!(item.version(), "0.11.1");
        assert_eq!(item.description(), "Download subtitles");
        assert!(item.is_installed());
        assert_eq!(item.addon_type(), AddonType::Extension);
    }

    #[test]
    fn list_item_tracks_shared_state_mutations_under_lock() {
        let handle = AddonEntry::new_handle();
        let item = VlcAddonListItem::new(Arc::clone(&handle));

        assert!(!item.is_installed());
        assert_eq!(item.addon_type(), AddonType::Unknown);
        assert_eq!(item.name(), "");

        {
            let mut guard = handle.lock().expect("entry mutex should not be poisoned");
            guard.state = AddonState::Installing;
            guard.addon_type = AddonType::Skin2;
            guard.name = Some("Dark Skin".to_string());
        }

        assert!(!item.is_installed());
        assert_eq!(item.addon_type(), AddonType::Skin2);
        assert_eq!(item.name(), "Dark Skin");

        {
            let mut guard = handle.lock().expect("entry mutex should not be poisoned");
            guard.state = AddonState::Installed;
        }

        assert!(item.is_installed());
    }

    #[test]
    fn uuid_roundtrip_matches_vlc_addon_format() {
        let uuid: AddonUuid = [
            0xaa, 0xbb, 0xcc, 0xdd, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0x00,
            0xfe, 0xdc,
        ];
        let formatted = format_addon_uuid(&uuid);
        assert_eq!(formatted.len(), ADDON_UUID_PSZ_SIZE);
        assert_eq!(formatted, "aabbccdd-112233-4455-6677-889900fedc");

        let parsed = parse_addon_uuid(&formatted).expect("valid formatted uuid");
        assert_eq!(parsed, uuid);
        assert!(parse_addon_uuid("too-short").is_err());
    }
}
