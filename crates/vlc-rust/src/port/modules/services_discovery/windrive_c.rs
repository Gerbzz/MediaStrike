//! Pure-Rust port of `videolan/vlc` `modules/services_discovery/windrive.c`.
//!
//! Original upstream file: `modules/services_discovery/windrive.c`
//! (`@file win_disc.c` — "List of disc drives for VLC media player for Windows")
//!
//! Copyright © 2010 Rémi Denis-Courmont (upstream C implementation)
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (`LGPL-2.1-or-later`).

use crate::prelude::*;
use std::collections::BTreeMap;

/// Short name registered in the upstream VLC module descriptor.
pub const WINDRIVE_SHORTNAME: &str = "Discs";

/// Human-readable description registered in the upstream VLC module descriptor.
pub const WINDRIVE_DESCRIPTION: &str = "Discs";

/// Capability string for VLC service discovery modules.
pub const WINDRIVE_CAPABILITY: &str = "services_discovery";

/// Capability priority (`0`) from `set_capability("services_discovery", 0)`.
pub const WINDRIVE_PRIORITY: i32 = 0;

/// Module shortcut (`"disc"`) from `add_shortcut("disc")`.
pub const WINDRIVE_SHORTCUT: &str = "disc";

/// Probe helper identifier (`"disc"`) from `VLC_SD_PROBE_HELPER`.
pub const WINDRIVE_PROBE_NAME: &str = "disc";

/// Number of Windows drive letters (`'A'` through `'Z'`).
pub const MAX_DRIVE_LETTERS: u8 = 26;

/// Indefinite input item duration (`INPUT_DURATION_INDEFINITE`) used by `input_item_NewDisc`.
pub const INPUT_DURATION_INDEFINITE: VlcTick = -1;

/// Windows `GetDriveTypeA` return codes.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum DriveType {
    /// `DRIVE_UNKNOWN` (0): The drive type cannot be determined.
    Unknown = 0,
    /// `DRIVE_NO_ROOT_DIR` (1): The root path is invalid; no volume mounted.
    NoRootDir = 1,
    /// `DRIVE_REMOVABLE` (2): Removable media (floppy, USB flash, card reader).
    Removable = 2,
    /// `DRIVE_FIXED` (3): Fixed media (hard disk drive or SSD).
    Fixed = 3,
    /// `DRIVE_REMOTE` (4): Remote (network) drive.
    Remote = 4,
    /// `DRIVE_CDROM` (5): CD-ROM / DVD / Blu-ray optical disc drive.
    CdRom = 5,
    /// `DRIVE_RAMDISK` (6): RAM disk.
    RamDisk = 6,
}

impl DriveType {
    /// Converts a raw Win32 `GetDriveTypeA` integer code into [`DriveType`].
    pub const fn from_raw(raw: u32) -> Self {
        match raw {
            1 => Self::NoRootDir,
            2 => Self::Removable,
            3 => Self::Fixed,
            4 => Self::Remote,
            5 => Self::CdRom,
            6 => Self::RamDisk,
            _ => Self::Unknown,
        }
    }

    /// Returns the raw Win32 `GetDriveTypeA` constant value.
    pub const fn to_raw(self) -> u32 {
        self as u32
    }

    /// Returns `true` if this drive type is an optical disc drive (`DRIVE_CDROM`).
    pub const fn is_disc_drive(self) -> bool {
        matches!(self, Self::CdRom)
    }
}

/// Service discovery category (`services_discovery_category_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SdCategory {
    Devices,
    Lan,
    Podcasts,
    MyComputer,
}

/// Module subcategory (`SUBCAT_PLAYLIST_SD`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ModuleSubcategory {
    PlaylistSd,
}

/// Static descriptor mirroring `vlc_module_begin () ... vlc_module_end ()` and `VLC_SD_PROBE_HELPER`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct WinDriveModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: ModuleSubcategory,
    pub capability: &'static str,
    pub priority: i32,
    pub shortcut: &'static str,
    pub probe_name: &'static str,
    pub probe_longname: &'static str,
    pub category: SdCategory,
}

/// Compile-time module descriptor matching `modules/services_discovery/windrive.c`.
pub const WINDRIVE_MODULE_DESCRIPTOR: WinDriveModuleDescriptor = WinDriveModuleDescriptor {
    shortname: WINDRIVE_SHORTNAME,
    description: WINDRIVE_DESCRIPTION,
    subcategory: ModuleSubcategory::PlaylistSd,
    capability: WINDRIVE_CAPABILITY,
    priority: WINDRIVE_PRIORITY,
    shortcut: WINDRIVE_SHORTCUT,
    probe_name: WINDRIVE_PROBE_NAME,
    probe_longname: WINDRIVE_DESCRIPTION,
    category: SdCategory::Devices,
};

/// Disc item kind corresponding to `input_item_NewDisc` (`ITEM_TYPE_DISC`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DiscItemKind {
    Disc,
}

/// Disc drive entry emitted by `services_discovery_AddItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DiscDriveItem {
    /// MRL of the form `"file:///D:/"`.
    pub mrl: String,
    /// Display name of the form `"D:"`.
    pub name: String,
    /// Normalized uppercase Windows drive letter (`'A'..='Z'`).
    pub drive_letter: char,
    /// Root path queried via `GetDriveTypeA`, e.g. `"D:\\"`.
    pub root_path: String,
    /// Item duration (`INPUT_DURATION_INDEFINITE`).
    pub duration: VlcTick,
    /// Item type (`DiscItemKind::Disc`).
    pub kind: DiscItemKind,
    /// Optional metadata attached to the input item.
    pub meta: VlcMeta,
}

impl DiscDriveItem {
    /// Constructs a new disc drive item mirroring `input_item_NewDisc(mrl, name, INPUT_DURATION_INDEFINITE)`.
    pub fn new_disc(letter: char) -> VlcResult<Self> {
        let upper = normalize_drive_letter(letter)?;
        let mrl = format_drive_mrl(upper)?;
        let name = format_drive_name(upper)?;
        let root_path = format_drive_path(upper)?;
        let mut meta = VlcMeta::new();
        meta.set("title", &name);
        meta.set("mrl", &mrl);
        Ok(Self {
            mrl,
            name,
            drive_letter: upper,
            root_path,
            duration: INPUT_DURATION_INDEFINITE,
            kind: DiscItemKind::Disc,
            meta,
        })
    }
}

/// Safe trait abstracting Win32 `GetLogicalDrives()` and `GetDriveTypeA()`.
pub trait DriveEnumerator {
    /// Returns a 26-bit drive presence bitmask (`bit 0 = 'A'`, ..., `bit 25 = 'Z'`).
    fn logical_drives_mask(&self) -> u32;

    /// Returns the drive type for a root path such as `"D:\\"`.
    fn drive_type(&self, root_path: &str) -> DriveType;
}

/// Deterministic in-memory [`DriveEnumerator`] backed by an explicit drive-letter table.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct TableDriveEnumerator {
    drives: BTreeMap<char, DriveType>,
}

impl TableDriveEnumerator {
    /// Creates an empty drive table.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or updates a drive letter (`'A'..='Z'` or `'a'..='z'`) and its [`DriveType`].
    pub fn with_drive(mut self, letter: char, drive_type: DriveType) -> VlcResult<Self> {
        let upper = normalize_drive_letter(letter)?;
        self.drives.insert(upper, drive_type);
        Ok(self)
    }

    /// Inserts or updates a drive letter in place.
    pub fn set_drive(&mut self, letter: char, drive_type: DriveType) -> VlcResult<()> {
        let upper = normalize_drive_letter(letter)?;
        self.drives.insert(upper, drive_type);
        Ok(())
    }

    /// Removes a drive letter from the table.
    pub fn remove_drive(&mut self, letter: char) -> VlcResult<Option<DriveType>> {
        let upper = normalize_drive_letter(letter)?;
        Ok(self.drives.remove(&upper))
    }
}

impl DriveEnumerator for TableDriveEnumerator {
    fn logical_drives_mask(&self) -> u32 {
        let mut mask = 0u32;
        for &letter in self.drives.keys() {
            if let Some(idx) = drive_index_from_letter(letter) {
                mask |= 1u32 << idx;
            }
        }
        mask
    }

    fn drive_type(&self, root_path: &str) -> DriveType {
        let Some(first) = root_path.chars().next() else {
            return DriveType::Unknown;
        };
        let Ok(upper) = normalize_drive_letter(first) else {
            return DriveType::Unknown;
        };
        self.drives
            .get(&upper)
            .copied()
            .unwrap_or(DriveType::NoRootDir)
    }
}

/// Pure-Rust representation of `services_discovery_t` initialized by `Open()` in `windrive.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WinDriveDiscovery {
    /// `sd->description = _("Discs")`
    pub description: String,
    /// Items registered via `services_discovery_AddItem(sd, item)`.
    pub items: Vec<DiscDriveItem>,
    /// Diagnostic messages matching `msg_Dbg(sd, "adding %s (%s)", mrl, name)`.
    pub debug_messages: Vec<String>,
}

impl WinDriveDiscovery {
    /// Ports `Open(vlc_object_t *obj)` from `modules/services_discovery/windrive.c`.
    ///
    /// Scans drive indices `0..26` (`'A'..='Z'`), skips any drive bit absent in
    /// `logical_drives_mask()`, checks `drive_type("X:\\") == DriveType::CdRom`,
    /// builds `mrl = "file:///X:/"` and `name = "X:"` with `INPUT_DURATION_INDEFINITE`,
    /// logs `"adding <mrl> (<name>)"`, and appends the resulting [`DiscDriveItem`].
    pub fn open<E: DriveEnumerator>(enumerator: &E) -> VlcResult<Self> {
        let drives = enumerator.logical_drives_mask();
        Self::open_from_mask(drives, |path| enumerator.drive_type(path))
    }

    /// Scans a `GetLogicalDrives()` bitmask using a caller-supplied drive type resolver.
    pub fn open_from_mask<F>(drives_mask: u32, mut get_drive_type: F) -> VlcResult<Self>
    where
        F: FnMut(&str) -> DriveType,
    {
        let mut sd = Self {
            description: WINDRIVE_DESCRIPTION.to_string(),
            items: Vec::new(),
            debug_messages: Vec::new(),
        };

        for d in 0..MAX_DRIVE_LETTERS {
            if (drives_mask & (1u32 << d)) == 0 {
                continue;
            }

            let letter = drive_letter_from_index(d).ok_or_else(|| {
                VlcError::InvalidArg(format!("drive index out of range: {d}"))
            })?;
            let path = format_drive_path(letter)?;

            if get_drive_type(&path) != DriveType::CdRom {
                continue;
            }

            let item = DiscDriveItem::new_disc(letter)?;
            sd.debug_messages
                .push(format!("adding {} ({})", item.mrl, item.name));
            sd.items.push(item);
        }

        Ok(sd)
    }

    /// Returns the number of discovered optical disc drives.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` if no optical disc drives were discovered.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// Converts a zero-based drive index (`0..26`) into an ASCII uppercase drive letter (`'A'..='Z'`).
pub const fn drive_letter_from_index(index: u8) -> Option<char> {
    if index < MAX_DRIVE_LETTERS {
        Some((b'A' + index) as char)
    } else {
        None
    }
}

/// Converts an ASCII drive letter (`'A'..='Z'` or `'a'..='z'`) into a zero-based index (`0..26`).
pub const fn drive_index_from_letter(letter: char) -> Option<u8> {
    if letter >= 'A' && letter <= 'Z' {
        Some((letter as u8) - b'A')
    } else if letter >= 'a' && letter <= 'z' {
        Some((letter as u8) - b'a')
    } else {
        None
    }
}

/// Validates and uppercases an ASCII Windows drive letter.
pub fn normalize_drive_letter(letter: char) -> VlcResult<char> {
    let idx = drive_index_from_letter(letter)
        .ok_or_else(|| VlcError::InvalidArg(format!("invalid Windows drive letter: {letter:?}")))?;
    drive_letter_from_index(idx)
        .ok_or_else(|| VlcError::InvalidArg(format!("drive index out of range for {letter:?}")))
}

/// Formats the VLC disc MRL (`"file:///A:/"`), matching `char mrl[12] = "file:///A:/"`.
pub fn format_drive_mrl(letter: char) -> VlcResult<String> {
    let upper = normalize_drive_letter(letter)?;
    Ok(format!("file:///{upper}:/"))
}

/// Formats the VLC disc display name (`"A:"`), matching `char name[3] = "A:"`.
pub fn format_drive_name(letter: char) -> VlcResult<String> {
    let upper = normalize_drive_letter(letter)?;
    Ok(format!("{upper}:"))
}

/// Formats the Win32 root directory string (`"A:\\"`), matching `CHAR path[4] = "A:\\"`.
pub fn format_drive_path(letter: char) -> VlcResult<String> {
    let upper = normalize_drive_letter(letter)?;
    Ok(format!("{upper}:\\"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptor_and_formatting_match_upstream_windrive() {
        assert_eq!(WINDRIVE_MODULE_DESCRIPTOR.shortname, "Discs");
        assert_eq!(WINDRIVE_MODULE_DESCRIPTOR.description, "Discs");
        assert_eq!(WINDRIVE_MODULE_DESCRIPTOR.capability, "services_discovery");
        assert_eq!(WINDRIVE_MODULE_DESCRIPTOR.priority, 0);
        assert_eq!(WINDRIVE_MODULE_DESCRIPTOR.shortcut, "disc");
        assert_eq!(WINDRIVE_MODULE_DESCRIPTOR.probe_name, "disc");
        assert_eq!(WINDRIVE_MODULE_DESCRIPTOR.category, SdCategory::Devices);

        assert_eq!(format_drive_mrl('d').unwrap(), "file:///D:/");
        assert_eq!(format_drive_name('d').unwrap(), "D:");
        assert_eq!(format_drive_path('d').unwrap(), "D:\\");
        assert!(normalize_drive_letter('1').is_err());
        assert_eq!(drive_letter_from_index(25), Some('Z'));
        assert_eq!(drive_letter_from_index(26), None);
    }

    #[test]
    fn open_filters_non_cdrom_drives_and_orders_alphabetically() {
        let enumerator = TableDriveEnumerator::new()
            .with_drive('C', DriveType::Fixed)
            .unwrap()
            .with_drive('Z', DriveType::CdRom)
            .unwrap()
            .with_drive('E', DriveType::Removable)
            .unwrap()
            .with_drive('D', DriveType::CdRom)
            .unwrap()
            .with_drive('N', DriveType::Remote)
            .unwrap();

        let sd = WinDriveDiscovery::open(&enumerator).unwrap();
        assert_eq!(sd.description, "Discs");
        assert_eq!(sd.len(), 2);

        assert_eq!(sd.items[0].drive_letter, 'D');
        assert_eq!(sd.items[0].mrl, "file:///D:/");
        assert_eq!(sd.items[0].name, "D:");
        assert_eq!(sd.items[0].root_path, "D:\\");
        assert_eq!(sd.items[0].duration, INPUT_DURATION_INDEFINITE);
        assert_eq!(sd.items[0].kind, DiscItemKind::Disc);

        assert_eq!(sd.items[1].drive_letter, 'Z');
        assert_eq!(sd.items[1].mrl, "file:///Z:/");
        assert_eq!(sd.items[1].name, "Z:");

        assert_eq!(
            sd.debug_messages,
            vec![
                "adding file:///D:/ (D:)".to_string(),
                "adding file:///Z:/ (Z:)".to_string(),
            ]
        );
    }

    #[test]
    fn open_ignores_high_bits_beyond_26_and_handles_empty_mask() {
        let empty = WinDriveDiscovery::open_from_mask(0, |_| DriveType::CdRom).unwrap();
        assert!(empty.is_empty());
        assert!(empty.debug_messages.is_empty());

        // Bits 26..31 do not correspond to A..Z and must be ignored cleanly.
        let high_bits_only = 0xFC00_0000u32;
        let sd = WinDriveDiscovery::open_from_mask(high_bits_only, |_| DriveType::CdRom).unwrap();
        assert!(sd.is_empty());
    }

    #[test]
    fn drive_type_roundtrip_matches_win32_constants() {
        let cases = [
            (0, DriveType::Unknown, false),
            (1, DriveType::NoRootDir, false),
            (2, DriveType::Removable, false),
            (3, DriveType::Fixed, false),
            (4, DriveType::Remote, false),
            (5, DriveType::CdRom, true),
            (6, DriveType::RamDisk, false),
            (99, DriveType::Unknown, false),
        ];

        for (raw, expected, is_disc) in cases {
            let parsed = DriveType::from_raw(raw);
            assert_eq!(parsed, expected);
            assert_eq!(parsed.is_disc_drive(), is_disc);
            if raw <= 6 {
                assert_eq!(parsed.to_raw(), raw);
            }
        }
    }
}
