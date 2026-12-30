//! Pure-Rust port of `videolan/vlc` `modules/services_discovery/os2drive.c`.
//!
//! Upstream provenance:
//! - Source: `modules/services_discovery/os2drive.c` ("List of disc drives for VLC media player for OS/2")
//! - Copyright (C) 2012 KO Myung-Hun <komh@chollian.net>
//! - License: GNU Lesser General Public License as published by the Free Software Foundation;
//!   either version 2.1 of the License, or (at your option) any later version (LGPL-2.1-or-later).

use crate::prelude::*;

/// OS/2 CD-ROM2 device name passed to `DosOpen`.
pub const CDROM2_DEVICE_NAME: &str = "CD-ROM2$";

/// OS/2 `DosDevIOCtl` category for CD-ROM disk queries (`IOCTL_CDROMDISK2`).
pub const IOCTL_CDROMDISK2: u32 = 0x82;

/// OS/2 `DosDevIOCtl` function code returning drive count and first drive index (`CDROMDISK2_DRIVELETTERS`).
pub const CDROMDISK2_DRIVELETTERS: u32 = 0x60;

/// Sentinel duration matching VLC's `INPUT_DURATION_INDEFINITE`.
pub const INPUT_DURATION_INDEFINITE: VlcTick = -1;

/// Module shortname (`N_("Discs")`).
pub const MODULE_SHORTNAME: &str = "Discs";

/// Module description (`N_("Discs")`).
pub const MODULE_DESCRIPTION: &str = "Discs";

/// Module capability string (`"services_discovery"`).
pub const MODULE_CAPABILITY: &str = "services_discovery";

/// Module capability priority score (`0`).
pub const MODULE_SCORE: i32 = 0;

/// Module shortcut (`"disc"`).
pub const MODULE_SHORTCUT: &str = "disc";

/// Services discovery probe category (`SD_CAT_DEVICES`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SdCategory {
    Devices,
}

/// Playlist/services-discovery module subcategory (`SUBCAT_PLAYLIST_SD`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ModuleSubcategory {
    PlaylistSd,
}

/// Descriptor matching `VLC_SD_PROBE_HELPER("disc", N_("Discs"), SD_CAT_DEVICES)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SdProbeDescriptor {
    pub name: &'static str,
    pub longname: &'static str,
    pub category: SdCategory,
}

/// Static services-discovery probe metadata for this module.
pub const SD_PROBE_DESCRIPTOR: SdProbeDescriptor = SdProbeDescriptor {
    name: MODULE_SHORTCUT,
    longname: MODULE_DESCRIPTION,
    category: SdCategory::Devices,
};

/// Descriptor mirroring the `vlc_module_begin () ... vlc_module_end ()` block.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: ModuleSubcategory,
    pub capability: &'static str,
    pub score: i32,
    pub shortcut: &'static str,
    pub probe: SdProbeDescriptor,
}

/// Static module descriptor for `os2drive`.
pub const MODULE_DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
    shortname: MODULE_SHORTNAME,
    description: MODULE_DESCRIPTION,
    subcategory: ModuleSubcategory::PlaylistSd,
    capability: MODULE_CAPABILITY,
    score: MODULE_SCORE,
    shortcut: MODULE_SHORTCUT,
    probe: SD_PROBE_DESCRIPTOR,
};

/// Discovered input item kind (`ITEM_TYPE_DISC` via `input_item_NewDisc`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InputItemType {
    Disc,
}

/// Disc entry produced by `input_item_NewDisc` and added to `services_discovery_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DiscInputItem {
    pub mrl: String,
    pub name: String,
    pub duration: VlcTick,
    pub item_type: InputItemType,
}

/// Pure-Rust representation of `services_discovery_t` for disc discovery.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ServicesDiscovery {
    pub description: String,
    pub items: Vec<DiscInputItem>,
    pub debug_logs: Vec<String>,
}

impl ServicesDiscovery {
    /// Creates an empty `ServicesDiscovery` instance.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a discovered disc item (`services_discovery_AddItem`).
    pub fn add_item(&mut self, item: DiscInputItem) {
        self.items.push(item);
    }

    /// Returns all discovered disc items.
    pub fn items(&self) -> &[DiscInputItem] {
        &self.items
    }

    /// Returns captured `msg_Dbg` messages emitted during discovery.
    pub fn debug_logs(&self) -> &[String] {
        &self.debug_logs
    }
}

/// Extracts the low 16-bit unsigned integer (`LOUSHORT(ulData)`): drive count.
#[inline]
pub const fn loushort(ul_data: u32) -> u16 {
    (ul_data & 0xFFFF) as u16
}

/// Extracts the high 16-bit unsigned integer (`HIUSHORT(ulData)`): first 0-based drive index (`0` = `'A'`).
#[inline]
pub const fn hiushort(ul_data: u32) -> u16 {
    ((ul_data >> 16) & 0xFFFF) as u16
}

/// Packs `(count, first_drive)` into an OS/2 `ULONG` compatible with `CDROMDISK2_DRIVELETTERS`.
#[inline]
pub const fn pack_drive_letters_ul_data(count: u16, first_drive: u16) -> u32 {
    (count as u32) | ((first_drive as u32) << 16)
}

/// Creates a disc input item (`input_item_NewDisc`), returning `None` if `mrl` or `name` is empty.
pub fn input_item_new_disc(mrl: &str, name: &str, duration: VlcTick) -> Option<DiscInputItem> {
    if mrl.is_empty() || name.is_empty() {
        return None;
    }
    Some(DiscInputItem {
        mrl: mrl.to_owned(),
        name: name.to_owned(),
        duration,
        item_type: InputItemType::Disc,
    })
}

/// Converts a 0-based OS/2 drive index (`0..=25`) into its uppercase ASCII drive letter (`'A'..='Z'`).
#[inline]
pub fn drive_index_to_letter(drive_index: u32) -> Option<char> {
    if drive_index < 26 {
        Some((b'A' + drive_index as u8) as char)
    } else {
        None
    }
}

/// Safe abstraction over OS/2 `DosOpen` / `DosDevIOCtl` / `DosClose` on `CD-ROM2$`.
pub trait Os2CdromDriver {
    type Handle;

    /// Opens `CD-ROM2$` read-only (`DosOpen`).
    fn open_cdrom2(&mut self) -> VlcResult<Self::Handle>;

    /// Queries `(IOCTL_CDROMDISK2, CDROMDISK2_DRIVELETTERS)` and returns raw `ulData` (`DosDevIOCtl`).
    fn query_drive_letters(&mut self, handle: &Self::Handle) -> VlcResult<u32>;

    /// Closes the opened `CD-ROM2$` handle (`DosClose`).
    fn close_cdrom2(&mut self, handle: Self::Handle) -> VlcResult<()>;
}

/// Default host driver for environments without the OS/2 `CD-ROM2$` device driver.
#[derive(Debug, Copy, Clone, Default)]
pub struct HostOs2CdromDriver;

impl Os2CdromDriver for HostOs2CdromDriver {
    type Handle = ();

    fn open_cdrom2(&mut self) -> VlcResult<Self::Handle> {
        Err(VlcError::Generic(format!(
            "failed to open {CDROM2_DEVICE_NAME}: OS/2 CD-ROM2$ driver unavailable"
        )))
    }

    fn query_drive_letters(&mut self, _handle: &Self::Handle) -> VlcResult<u32> {
        Err(VlcError::Generic(format!(
            "{CDROM2_DEVICE_NAME} IOCTL 0x{IOCTL_CDROMDISK2:02x}/0x{CDROMDISK2_DRIVELETTERS:02x} unavailable"
        )))
    }

    fn close_cdrom2(&mut self, _handle: Self::Handle) -> VlcResult<()> {
        Ok(())
    }
}

/// Populates `sd` from the packed `ulData` word returned by `CDROMDISK2_DRIVELETTERS`.
///
/// Mirrors the loop in `Open()`:
/// - `count = LOUSHORT(ulData)`
/// - `drive = HIUSHORT(ulData)`
/// - For each drive: builds `"file:///X:/"` and `"X:"`, logs `"adding <mrl> (<name>)"`,
///   and appends `input_item_new_disc(...)` to `sd`.
pub fn populate_drives_from_ul_data(sd: &mut ServicesDiscovery, ul_data: u32) {
    let count = loushort(ul_data) as u32;
    let first_drive = hiushort(ul_data) as u32;

    for offset in 0..count {
        let Some(drive_index) = first_drive.checked_add(offset) else {
            break;
        };
        let Some(letter) = drive_index_to_letter(drive_index) else {
            break;
        };

        let mrl = format!("file:///{letter}:/");
        let name = format!("{letter}:");
        let item = input_item_new_disc(&mrl, &name, INPUT_DURATION_INDEFINITE);
        sd.debug_logs.push(format!("adding {mrl} ({name})"));

        match item {
            Some(disc) => sd.add_item(disc),
            None => break,
        }
    }
}

/// Probes and initializes OS/2 optical drive discovery using the supplied `Os2CdromDriver`.
///
/// Mirrors `static int Open(vlc_object_t *obj)` in `modules/services_discovery/os2drive.c`:
/// sets `sd.description = "Discs"`, opens `CD-ROM2$`, executes `CDROMDISK2_DRIVELETTERS`,
/// closes the handle unconditionally, and registers each discovered disc item.
pub fn open_with_driver<D: Os2CdromDriver>(
    sd: &mut ServicesDiscovery,
    driver: &mut D,
) -> VlcResult<()> {
    sd.description = MODULE_DESCRIPTION.to_owned();

    let handle = driver.open_cdrom2()?;
    let ioctl_result = driver.query_drive_letters(&handle);
    let _ = driver.close_cdrom2(handle);

    let ul_data = ioctl_result.map_err(|_| {
        VlcError::Generic(format!(
            "DosDevIOCtl(0x{IOCTL_CDROMDISK2:02x}, 0x{CDROMDISK2_DRIVELETTERS:02x}) failed"
        ))
    })?;

    populate_drives_from_ul_data(sd, ul_data);
    Ok(())
}

/// Probes and initializes OS/2 disc discovery using `HostOs2CdromDriver`.
pub fn open(sd: &mut ServicesDiscovery) -> VlcResult<()> {
    let mut driver = HostOs2CdromDriver;
    open_with_driver(sd, &mut driver)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockDriver {
        open_ok: bool,
        ioctl_result: Option<u32>,
        opened: bool,
        closed: bool,
        last_handle: Option<u32>,
    }

    impl MockDriver {
        fn success(count: u16, first_drive: u16) -> Self {
            Self {
                open_ok: true,
                ioctl_result: Some(pack_drive_letters_ul_data(count, first_drive)),
                opened: false,
                closed: false,
                last_handle: None,
            }
        }
    }

    impl Os2CdromDriver for MockDriver {
        type Handle = u32;

        fn open_cdrom2(&mut self) -> VlcResult<Self::Handle> {
            if !self.open_ok {
                return Err(VlcError::Generic("DosOpen failed".to_owned()));
            }
            self.opened = true;
            self.last_handle = Some(42);
            Ok(42)
        }

        fn query_drive_letters(&mut self, handle: &Self::Handle) -> VlcResult<u32> {
            assert_eq!(*handle, 42);
            self.ioctl_result
                .ok_or_else(|| VlcError::Generic("DosDevIOCtl failed".to_owned()))
        }

        fn close_cdrom2(&mut self, handle: Self::Handle) -> VlcResult<()> {
            assert_eq!(handle, 42);
            self.closed = true;
            Ok(())
        }
    }

    #[test]
    fn module_constants_and_descriptors_match_upstream() {
        assert_eq!(IOCTL_CDROMDISK2, 0x82);
        assert_eq!(CDROMDISK2_DRIVELETTERS, 0x60);
        assert_eq!(CDROM2_DEVICE_NAME, "CD-ROM2$");
        assert_eq!(INPUT_DURATION_INDEFINITE, -1);
        assert_eq!(MODULE_DESCRIPTOR.shortname, "Discs");
        assert_eq!(MODULE_DESCRIPTOR.description, "Discs");
        assert_eq!(MODULE_DESCRIPTOR.capability, "services_discovery");
        assert_eq!(MODULE_DESCRIPTOR.score, 0);
        assert_eq!(MODULE_DESCRIPTOR.shortcut, "disc");
        assert_eq!(MODULE_DESCRIPTOR.subcategory, ModuleSubcategory::PlaylistSd);
        assert_eq!(SD_PROBE_DESCRIPTOR.category, SdCategory::Devices);
    }

    #[test]
    fn open_discovers_consecutive_drives_and_closes_handle() {
        // 3 drives starting at index 3 ('D': D, E, F)
        let mut driver = MockDriver::success(3, 3);
        let mut sd = ServicesDiscovery::new();

        open_with_driver(&mut sd, &mut driver).expect("open_with_driver should succeed");

        assert!(driver.opened);
        assert!(driver.closed);
        assert_eq!(sd.description, "Discs");
        assert_eq!(
            sd.items(),
            &[
                DiscInputItem {
                    mrl: "file:///D:/".to_owned(),
                    name: "D:".to_owned(),
                    duration: INPUT_DURATION_INDEFINITE,
                    item_type: InputItemType::Disc,
                },
                DiscInputItem {
                    mrl: "file:///E:/".to_owned(),
                    name: "E:".to_owned(),
                    duration: INPUT_DURATION_INDEFINITE,
                    item_type: InputItemType::Disc,
                },
                DiscInputItem {
                    mrl: "file:///F:/".to_owned(),
                    name: "F:".to_owned(),
                    duration: INPUT_DURATION_INDEFINITE,
                    item_type: InputItemType::Disc,
                },
            ]
        );
        assert_eq!(
            sd.debug_logs(),
            &[
                "adding file:///D:/ (D:)".to_owned(),
                "adding file:///E:/ (E:)".to_owned(),
                "adding file:///F:/ (F:)".to_owned(),
            ]
        );
    }

    #[test]
    fn open_closes_handle_on_ioctl_error_and_propagates_failure() {
        let mut driver = MockDriver {
            open_ok: true,
            ioctl_result: None,
            opened: false,
            closed: false,
            last_handle: None,
        };
        let mut sd = ServicesDiscovery::new();

        let err = open_with_driver(&mut sd, &mut driver).expect_err("ioctl error must fail");
        assert!(matches!(err, VlcError::Generic(_)));
        assert!(driver.opened);
        assert!(driver.closed);
        assert_eq!(sd.description, "Discs");
        assert!(sd.items().is_empty());
    }

    #[test]
    fn zero_count_and_out_of_range_drive_indices_are_handled_safely() {
        let mut sd_zero = ServicesDiscovery::new();
        populate_drives_from_ul_data(&mut sd_zero, pack_drive_letters_ul_data(0, 2));
        assert!(sd_zero.items().is_empty());

        // Start at 'Y' (24) with count 5 -> only 'Y' and 'Z' are valid drive letters.
        let mut sd_tail = ServicesDiscovery::new();
        populate_drives_from_ul_data(&mut sd_tail, pack_drive_letters_ul_data(5, 24));
        assert_eq!(sd_tail.items().len(), 2);
        assert_eq!(sd_tail.items()[0].name, "Y:");
        assert_eq!(sd_tail.items()[1].name, "Z:");
    }

    #[test]
    fn default_host_open_sets_description_and_returns_generic_error() {
        let mut sd = ServicesDiscovery::new();
        let err = open(&mut sd).expect_err("non-OS/2 host lacks CD-ROM2$");
        assert_eq!(sd.description, "Discs");
        assert!(matches!(err, VlcError::Generic(_)));
    }
}
