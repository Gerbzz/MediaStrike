//! Pure-Rust port of `videolan/vlc` `include/vlc_addons.h` (addons handling and describing).
//!
//! Upstream provenance: `videolan/vlc` — `include/vlc_addons.h`
//! Copyright (C) 2013 VideoLAN and authors.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later, matching upstream VLC.

use std::any::Any;
use std::fmt;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Maximum addon review score (0..=500, representing 0.00..=5.00 in hundredths).
pub const ADDON_MAX_SCORE: i32 = 5 * 100;

/// Binary UUID length in bytes (`ADDON_UUID_SIZE`).
pub const ADDON_UUID_SIZE: usize = 16;

/// String UUID length in characters excluding NUL terminator (`ADDON_UUID_PSZ_SIZE`).
pub const ADDON_UUID_PSZ_SIZE: usize = ADDON_UUID_SIZE * 2 + 4;

/// 128-bit binary addon identifier (`addon_uuid_t`).
pub type AddonUuid = [u8; ADDON_UUID_SIZE];

/// Addon category (`addon_type_t`).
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

impl TryFrom<u32> for AddonType {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Unknown),
            1 => Ok(Self::Extension),
            2 => Ok(Self::PlaylistParser),
            3 => Ok(Self::ServiceDiscovery),
            4 => Ok(Self::Skin2),
            5 => Ok(Self::Plugin),
            6 => Ok(Self::Interface),
            7 => Ok(Self::Meta),
            8 => Ok(Self::Other),
            _ => Err(VlcError::InvalidArg(format!("unknown addon_type_t: {value}"))),
        }
    }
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

impl TryFrom<u32> for AddonState {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::NotInstalled),
            1 => Ok(Self::Installing),
            2 => Ok(Self::Installed),
            3 => Ok(Self::Uninstalling),
            _ => Err(VlcError::InvalidArg(format!("unknown addon_state_t: {value}"))),
        }
    }
}

/// Bitflag constants matching `addon_flags_t`.
pub const ADDON_BROKEN: u32 = 1;
pub const ADDON_MANAGEABLE: u32 = 1 << 1;
pub const ADDON_UPDATABLE: u32 = 1 << 2;

/// Bitmask describing addon status and capabilities (`addon_flags_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct AddonFlags(pub u32);

impl AddonFlags {
    pub const NONE: Self = Self(0);
    /// Have install inconsistency (`ADDON_BROKEN`).
    pub const BROKEN: Self = Self(ADDON_BROKEN);
    /// Have manifest, can install or uninstall files (`ADDON_MANAGEABLE`).
    pub const MANAGEABLE: Self = Self(ADDON_MANAGEABLE);
    /// Newer version available (`ADDON_UPDATABLE`).
    pub const UPDATABLE: Self = Self(ADDON_UPDATABLE);

    pub const fn from_bits_truncate(bits: u32) -> Self {
        Self(bits & (ADDON_BROKEN | ADDON_MANAGEABLE | ADDON_UPDATABLE))
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }

    pub const fn is_broken(self) -> bool {
        self.contains(Self::BROKEN)
    }

    pub const fn is_manageable(self) -> bool {
        self.contains(Self::MANAGEABLE)
    }

    pub const fn is_updatable(self) -> bool {
        self.contains(Self::UPDATABLE)
    }
}

impl BitOr for AddonFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for AddonFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for AddonFlags {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for AddonFlags {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

/// Single installable file belonging to an addon (`addon_file_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AddonFile {
    pub filetype: AddonType,
    pub download_uri: Option<String>,
    pub filename: Option<String>,
}

impl AddonFile {
    pub fn new(
        filetype: AddonType,
        download_uri: Option<String>,
        filename: Option<String>,
    ) -> Self {
        Self {
            filetype,
            download_uri,
            filename,
        }
    }
}

/// Metadata and state describing a single addon (`struct addon_entry_t`).
#[derive(Default)]
pub struct AddonEntry {
    pub addon_type: AddonType,
    pub state: AddonState,
    pub flags: AddonFlags,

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
    /// Score 0..=500 in hundredths (0.00..=5.00).
    pub score: i32,

    pub source_module: Option<String>,
    pub archive_uri: Option<String>,
    pub files: Vec<AddonFile>,

    pub custom: Option<Box<dyn Any + Send + Sync>>,
}

impl fmt::Debug for AddonEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AddonEntry")
            .field("addon_type", &self.addon_type)
            .field("state", &self.state)
            .field("flags", &self.flags)
            .field("uuid", &addons_uuid_to_psz(&self.uuid))
            .field("name", &self.name)
            .field("version", &self.version)
            .field("downloads", &self.downloads)
            .field("score", &self.score)
            .field("files", &self.files)
            .field("has_custom", &self.custom.is_some())
            .finish()
    }
}

impl AddonEntry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the score, clamped to `0..=ADDON_MAX_SCORE`.
    pub fn set_score(&mut self, score: i32) {
        self.score = score.clamp(0, ADDON_MAX_SCORE);
    }

    /// Formats the entry's UUID as a string via [`addons_uuid_to_psz`].
    pub fn uuid_string(&self) -> String {
        addons_uuid_to_psz(&self.uuid)
    }
}

/// Thread-safe reference-counted handle to an [`AddonEntry`] (`addon_entry_t *`).
pub type AddonEntryRef = Arc<Mutex<AddonEntry>>;

/// Allocates a new reference-counted [`AddonEntry`] (`addon_entry_New`).
pub fn addon_entry_new() -> AddonEntryRef {
    Arc::new(Mutex::new(AddonEntry::new()))
}

/// Increments the reference count on an [`AddonEntryRef`] (`addon_entry_Hold`).
pub fn addon_entry_hold(entry: &AddonEntryRef) -> AddonEntryRef {
    Arc::clone(entry)
}

/// Releases one reference to an [`AddonEntryRef`] (`addon_entry_Release`).
pub fn addon_entry_release(entry: AddonEntryRef) {
    drop(entry);
}

/// Discovery backend interface (`addons_finder_t`).
pub trait AddonsFinder: Send {
    fn uri(&self) -> Option<&str> {
        None
    }

    fn find(&mut self) -> VlcResult<Vec<AddonEntryRef>>;

    fn retrieve(&mut self, entry: &AddonEntryRef) -> VlcResult<()>;
}

/// Local storage / installation backend interface (`addons_storage_t`).
pub trait AddonsStorage: Send {
    fn install(&mut self, entry: &AddonEntryRef) -> VlcResult<()>;

    fn remove(&mut self, entry: &AddonEntryRef) -> VlcResult<()>;

    fn catalog(&mut self) -> VlcResult<Vec<AddonEntryRef>>;
}

/// Event callbacks implemented by the owner of an [`AddonsManager`] (`struct addons_manager_owner`).
pub trait AddonsManagerOwner: Send {
    fn addon_found(&mut self, _entry: &AddonEntryRef) {}

    fn discovery_ended(&mut self) {}

    fn addon_changed(&mut self, _entry: &AddonEntryRef) {}
}

/// Coordinates addon discovery, local catalog loading, installation, and removal (`addons_manager_t`).
pub struct AddonsManager {
    owner: Box<dyn AddonsManagerOwner>,
    storage: Option<Box<dyn AddonsStorage>>,
    finders: Vec<Box<dyn AddonsFinder>>,
    entries: Vec<AddonEntryRef>,
}

impl AddonsManager {
    /// Creates a new addons manager (`addons_manager_New`).
    pub fn new(owner: Box<dyn AddonsManagerOwner>) -> Self {
        Self {
            owner,
            storage: None,
            finders: Vec::new(),
            entries: Vec::new(),
        }
    }

    /// Destroys the addons manager (`addons_manager_Delete`).
    pub fn delete(self) {
        drop(self);
    }

    /// Attaches the storage backend used for catalog loading, install, and remove.
    pub fn set_storage(&mut self, storage: Box<dyn AddonsStorage>) {
        self.storage = Some(storage);
    }

    /// Registers a repository finder backend.
    pub fn add_finder(&mut self, finder: Box<dyn AddonsFinder>) {
        self.finders.push(finder);
    }

    /// Returns all currently tracked addon entries.
    pub fn entries(&self) -> &[AddonEntryRef] {
        &self.entries
    }

    /// Looks up a tracked addon entry by its 128-bit UUID.
    pub fn find_by_uuid(&self, uuid: &AddonUuid) -> Option<&AddonEntryRef> {
        self.entries.iter().find(|entry| {
            entry
                .lock()
                .map(|guard| &guard.uuid == uuid)
                .unwrap_or(false)
        })
    }

    /// Loads currently installed, usable, and manageable addons from storage (`addons_manager_LoadCatalog`).
    pub fn load_catalog(&mut self) -> VlcResult<usize> {
        let storage = self.storage.as_mut().ok_or(VlcError::NoObj)?;
        let catalog_entries = storage.catalog()?;
        let count = catalog_entries.len();
        for entry in catalog_entries {
            self.merge_entry(entry);
        }
        Ok(count)
    }

    /// Gathers addon info from configured finders (`addons_manager_Gather`).
    ///
    /// If `uri` is `Some`, only finders matching that URI (or un-scoped finders) are queried.
    pub fn gather(&mut self, uri: Option<&str>) -> VlcResult<()> {
        let mut discovered = Vec::new();
        for finder in &mut self.finders {
            if let (Some(target), Some(finder_uri)) = (uri, finder.uri()) {
                if target != finder_uri {
                    continue;
                }
            }
            let found = finder.find()?;
            discovered.extend(found);
        }

        for entry in discovered {
            self.merge_entry(entry);
        }
        self.owner.discovery_ended();
        Ok(())
    }

    /// Installs the addon identified by `uuid` (`addons_manager_Install`).
    pub fn install(&mut self, uuid: &AddonUuid) -> VlcResult<()> {
        let entry = self
            .find_by_uuid(uuid)
            .cloned()
            .ok_or_else(|| VlcError::NotFound(addons_uuid_to_psz(uuid)))?;

        if self.storage.is_none() {
            return Err(VlcError::NoObj);
        }

        let needs_retrieve = {
            let mut guard = entry
                .lock()
                .map_err(|_| VlcError::Generic("addon entry lock poisoned".into()))?;
            match guard.state {
                AddonState::Installed => return Ok(()),
                AddonState::Installing | AddonState::Uninstalling => {
                    return Err(VlcError::Generic("addon operation already in progress".into()));
                }
                AddonState::NotInstalled => {
                    guard.state = AddonState::Installing;
                    guard.files.is_empty()
                }
            }
        };
        self.owner.addon_changed(&entry);

        if needs_retrieve {
            for finder in &mut self.finders {
                if finder.retrieve(&entry).is_ok() {
                    break;
                }
            }
        }

        let storage = self.storage.as_mut().ok_or(VlcError::NoObj)?;
        let res = storage.install(&entry);

        {
            let mut guard = entry
                .lock()
                .map_err(|_| VlcError::Generic("addon entry lock poisoned".into()))?;
            guard.state = if res.is_ok() {
                AddonState::Installed
            } else {
                AddonState::NotInstalled
            };
        }
        self.owner.addon_changed(&entry);
        res
    }

    /// Removes the addon identified by `uuid` (`addons_manager_Remove`).
    pub fn remove(&mut self, uuid: &AddonUuid) -> VlcResult<()> {
        let entry = self
            .find_by_uuid(uuid)
            .cloned()
            .ok_or_else(|| VlcError::NotFound(addons_uuid_to_psz(uuid)))?;

        if self.storage.is_none() {
            return Err(VlcError::NoObj);
        }

        {
            let mut guard = entry
                .lock()
                .map_err(|_| VlcError::Generic("addon entry lock poisoned".into()))?;
            match guard.state {
                AddonState::NotInstalled => return Ok(()),
                AddonState::Installing | AddonState::Uninstalling => {
                    return Err(VlcError::Generic("addon operation already in progress".into()));
                }
                AddonState::Installed => {
                    guard.state = AddonState::Uninstalling;
                }
            }
        }
        self.owner.addon_changed(&entry);

        let storage = self.storage.as_mut().ok_or(VlcError::NoObj)?;
        let res = storage.remove(&entry);

        {
            let mut guard = entry
                .lock()
                .map_err(|_| VlcError::Generic("addon entry lock poisoned".into()))?;
            guard.state = if res.is_ok() {
                AddonState::NotInstalled
            } else {
                AddonState::Installed
            };
        }
        self.owner.addon_changed(&entry);
        res
    }

    fn merge_entry(&mut self, incoming: AddonEntryRef) {
        let incoming_uuid = match incoming.lock() {
            Ok(guard) => guard.uuid,
            Err(_) => return,
        };

        if let Some(existing) = self.find_by_uuid(&incoming_uuid).cloned() {
            if !Arc::ptr_eq(&existing, &incoming) {
                if let (Ok(mut dst), Ok(src)) = (existing.lock(), incoming.lock()) {
                    dst.addon_type = src.addon_type;
                    dst.state = src.state;
                    dst.flags = src.flags;
                    dst.name = src.name.clone();
                    dst.summary = src.summary.clone();
                    dst.description = src.description.clone();
                    dst.author = src.author.clone();
                    dst.source_uri = src.source_uri.clone();
                    dst.image_uri = src.image_uri.clone();
                    dst.image_data = src.image_data.clone();
                    dst.version = src.version.clone();
                    dst.downloads = src.downloads;
                    dst.score = src.score;
                    dst.source_module = src.source_module.clone();
                    dst.archive_uri = src.archive_uri.clone();
                    dst.files = src.files.clone();
                }
            }
            self.owner.addon_changed(&existing);
        } else {
            self.entries.push(addon_entry_hold(&incoming));
            self.owner.addon_found(&incoming);
        }
    }
}

/// Parses a hyphenated hexadecimal UUID string into a 16-byte [`AddonUuid`] (`addons_uuid_read`).
///
/// Matches upstream VLC behavior: skips `'-'` separators within the first
/// `ADDON_UUID_PSZ_SIZE` (36) characters and decodes 16 two-digit hex bytes.
pub fn addons_uuid_read(psz_uuid: &str) -> Option<AddonUuid> {
    let bytes = psz_uuid.as_bytes();
    if bytes.len() < ADDON_UUID_PSZ_SIZE {
        return None;
    }

    let mut uuid = [0u8; ADDON_UUID_SIZE];
    let mut i = 0usize;
    let mut j = 0usize;

    while i < ADDON_UUID_PSZ_SIZE && j < ADDON_UUID_SIZE {
        if bytes[i] == b'-' {
            i += 1;
        }
        if i + 2 > bytes.len() {
            return None;
        }
        let hi = hex_nibble(bytes[i])?;
        let lo = hex_nibble(bytes[i + 1])?;
        uuid[j] = (hi << 4) | lo;
        j += 1;
        i += 2;
    }

    if j == ADDON_UUID_SIZE {
        Some(uuid)
    } else {
        None
    }
}

/// Formats a 16-byte [`AddonUuid`] as a 36-character lowercase hex string (`addons_uuid_to_psz`).
///
/// Preserves upstream `include/vlc_addons.h` hyphen positions (`i == 4 || i == 7 || i == 9 || i == 11`).
pub fn addons_uuid_to_psz(uuid: &AddonUuid) -> String {
    let mut out = String::with_capacity(ADDON_UUID_PSZ_SIZE);
    for (i, &byte) in uuid.iter().enumerate() {
        if i == 4 || i == 7 || i == 9 || i == 11 {
            out.push('-');
        }
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

const fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    #[derive(Default)]
    struct OwnerStats {
        found: AtomicUsize,
        changed: AtomicUsize,
        discovery_ended: AtomicUsize,
    }

    struct TestOwner {
        stats: Arc<OwnerStats>,
    }

    impl AddonsManagerOwner for TestOwner {
        fn addon_found(&mut self, _entry: &AddonEntryRef) {
            self.stats.found.fetch_add(1, Ordering::Relaxed);
        }

        fn discovery_ended(&mut self) {
            self.stats.discovery_ended.fetch_add(1, Ordering::Relaxed);
        }

        fn addon_changed(&mut self, _entry: &AddonEntryRef) {
            self.stats.changed.fetch_add(1, Ordering::Relaxed);
        }
    }

    struct MockStorage {
        fail_install: bool,
    }

    impl AddonsStorage for MockStorage {
        fn install(&mut self, _entry: &AddonEntryRef) -> VlcResult<()> {
            if self.fail_install {
                Err(VlcError::Io("disk full".into()))
            } else {
                Ok(())
            }
        }

        fn remove(&mut self, _entry: &AddonEntryRef) -> VlcResult<()> {
            Ok(())
        }

        fn catalog(&mut self) -> VlcResult<Vec<AddonEntryRef>> {
            let entry = addon_entry_new();
            {
                let mut g = entry.lock().unwrap();
                g.addon_type = AddonType::Extension;
                g.state = AddonState::Installed;
                g.flags = AddonFlags::MANAGEABLE;
                g.name = Some("CatalogAddon".into());
                g.uuid = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
            }
            Ok(vec![entry])
        }
    }

    struct MockFinder {
        uuid: AddonUuid,
        retrieved: bool,
    }

    impl AddonsFinder for MockFinder {
        fn uri(&self) -> Option<&str> {
            Some("https://addons.videolan.org/repo")
        }

        fn find(&mut self) -> VlcResult<Vec<AddonEntryRef>> {
            let entry = addon_entry_new();
            {
                let mut g = entry.lock().unwrap();
                g.addon_type = AddonType::Skin2;
                g.state = AddonState::NotInstalled;
                g.flags = AddonFlags::MANAGEABLE | AddonFlags::UPDATABLE;
                g.name = Some("FinderSkin".into());
                g.uuid = self.uuid;
                g.set_score(750);
            }
            Ok(vec![entry])
        }

        fn retrieve(&mut self, entry: &AddonEntryRef) -> VlcResult<()> {
            self.retrieved = true;
            let mut g = entry.lock().unwrap();
            g.files.push(AddonFile::new(
                AddonType::Skin2,
                Some("https://addons.videolan.org/skin.vlt".into()),
                Some("skin.vlt".into()),
            ));
            Ok(())
        }
    }

    #[test]
    fn constants_and_flags() {
        assert_eq!(ADDON_MAX_SCORE, 500);
        assert_eq!(ADDON_UUID_SIZE, 16);
        assert_eq!(ADDON_UUID_PSZ_SIZE, 36);

        let mut flags = AddonFlags::MANAGEABLE | AddonFlags::UPDATABLE;
        assert!(flags.is_manageable());
        assert!(flags.is_updatable());
        assert!(!flags.is_broken());
        flags.insert(AddonFlags::BROKEN);
        assert!(flags.is_broken());
        flags.remove(AddonFlags::UPDATABLE);
        assert!(!flags.is_updatable());
        assert_eq!(AddonType::try_from(4).unwrap(), AddonType::Skin2);
        assert!(AddonType::try_from(99).is_err());
    }

    #[test]
    fn uuid_roundtrip_and_standard_parse() {
        let uuid: AddonUuid = [
            0x55, 0x0e, 0x84, 0x00, 0xe2, 0x9b, 0x41, 0xd4,
            0xa7, 0x16, 0x44, 0x66, 0x55, 0x44, 0x00, 0x00,
        ];
        let psz = addons_uuid_to_psz(&uuid);
        assert_eq!(psz.len(), ADDON_UUID_PSZ_SIZE);
        assert_eq!(addons_uuid_read(&psz), Some(uuid));

        // Standard 8-4-4-4-12 UUID formatting also parses cleanly.
        let std_uuid = "550e8400-e29b-41d4-a716-446655440000";
        assert_eq!(addons_uuid_read(std_uuid), Some(uuid));

        // Too short or invalid hex fails safely.
        assert_eq!(addons_uuid_read("550e8400"), None);
        assert_eq!(
            addons_uuid_read("550e8400-zzzz-41d4-a716-446655440000"),
            None
        );
    }

    #[test]
    fn manager_lifecycle_install_and_remove() {
        let finder_uuid: AddonUuid = [0xaa; ADDON_UUID_SIZE];
        let stats = Arc::new(OwnerStats::default());
        let mut mgr = AddonsManager::new(Box::new(TestOwner {
            stats: Arc::clone(&stats),
        }));
        mgr.set_storage(Box::new(MockStorage { fail_install: false }));
        mgr.add_finder(Box::new(MockFinder {
            uuid: finder_uuid,
            retrieved: false,
        }));

        assert_eq!(mgr.load_catalog().unwrap(), 1);
        mgr.gather(Some("https://addons.videolan.org/repo")).unwrap();
        assert_eq!(mgr.entries().len(), 2);
        assert_eq!(stats.found.load(Ordering::Relaxed), 2);
        assert_eq!(stats.discovery_ended.load(Ordering::Relaxed), 1);

        let entry = mgr.find_by_uuid(&finder_uuid).unwrap().clone();
        assert_eq!(entry.lock().unwrap().score, ADDON_MAX_SCORE);
        assert_eq!(entry.lock().unwrap().state, AddonState::NotInstalled);

        mgr.install(&finder_uuid).unwrap();
        {
            let g = entry.lock().unwrap();
            assert_eq!(g.state, AddonState::Installed);
            assert_eq!(g.files.len(), 1);
        }

        mgr.remove(&finder_uuid).unwrap();
        assert_eq!(entry.lock().unwrap().state, AddonState::NotInstalled);
        assert_eq!(stats.changed.load(Ordering::Relaxed), 4);
    }

    #[test]
    fn manager_install_error_rolls_back_state() {
        let finder_uuid: AddonUuid = [0xbb; ADDON_UUID_SIZE];
        let stats = Arc::new(OwnerStats::default());
        let mut mgr = AddonsManager::new(Box::new(TestOwner {
            stats: Arc::clone(&stats),
        }));
        mgr.set_storage(Box::new(MockStorage { fail_install: true }));
        mgr.add_finder(Box::new(MockFinder {
            uuid: finder_uuid,
            retrieved: false,
        }));

        mgr.gather(None).unwrap();
        let err = mgr.install(&finder_uuid).unwrap_err();
        assert!(matches!(err, VlcError::Io(_)));

        let entry = mgr.find_by_uuid(&finder_uuid).unwrap();
        assert_eq!(entry.lock().unwrap().state, AddonState::NotInstalled);
        assert_eq!(stats.discovery_ended.load(Ordering::Relaxed), 1);
    }
}
