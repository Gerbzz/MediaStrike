//! Pure-Rust port of `videolan/vlc` `modules/services_discovery/winvolumes.c`.
//!
//! Original C module copyright:
//! - Copyright © 2010 Rémi Denis-Courmont
//! - Copyright © 2024 Prince Gupta <prince@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License as published by the Free
//! Software Foundation; either version 2.1 of the License, or (at your option)
//! any later version (LGPL-2.1-or-later / GPL-2.0-or-later).
//!
//! This module discovers mounted logical drive volumes (`A:`–`Z:`), classifies
//! optical drives (`DRIVE_CDROM`) as disc items with indefinite duration and
//! other volumes as local directory items, and processes `WM_DEVICECHANGE`
//! volume arrival/removal notifications via an observer state machine and
//! background message-pump thread.

use std::collections::{BTreeMap, VecDeque};
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, RwLock};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

/// Maximum number of drives allowed because of single-letter assignment (`A`–`Z`).
pub const MAX_DRIVES: usize = 26;

/// Window class name and title used for the hidden Windows volume observer.
pub const WINDOW_CLASS_NAME: &str = "VLCWinVolumesDeviceObserver";

/// Indefinite duration sentinel for disc input items (`INPUT_DURATION_INDEFINITE`).
pub const INPUT_DURATION_INDEFINITE: VlcTick = -1;

/// VLC services discovery module metadata constants.
pub const MODULE_SHORTNAME: &str = "Volumes";
pub const MODULE_DESCRIPTION: &str = "Lists volumes on host computer";
pub const MODULE_CAPABILITY: &str = "services_discovery";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTCUT: &str = "volume";
pub const SD_PROBE_NAME: &str = "volume";
pub const SD_PROBE_LONGNAME: &str = "Volumes";

/// Win32 window message identifiers mirrored from `<windows.h>`.
pub const WM_CREATE: u32 = 0x0001;
pub const WM_DESTROY: u32 = 0x0002;
pub const WM_QUIT: u32 = 0x0012;
pub const WM_DEVICECHANGE: u32 = 0x0219;

/// Win32 device broadcast event codes (`wParam`) mirrored from `<dbt.h>`.
pub const DBT_DEVICEARRIVAL: usize = 0x8000;
pub const DBT_DEVICEREMOVECOMPLETE: usize = 0x8004;

/// Win32 device broadcast header types mirrored from `<dbt.h>`.
pub const DBT_DEVTYP_VOLUME: u32 = 0x0000_0002;

/// Win32 `ERROR_CLASS_ALREADY_EXISTS` code.
pub const ERROR_CLASS_ALREADY_EXISTS: u32 = 1410;

/// Services discovery category (`SD_CAT_MYCOMPUTER`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ServicesDiscoveryCategory {
    MyComputer,
}

/// Module descriptor mirroring `vlc_module_begin () ... vlc_module_end ()`
/// and `VLC_SD_PROBE_HELPER`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub shortcut: &'static str,
    pub probe_name: &'static str,
    pub probe_longname: &'static str,
    pub category: ServicesDiscoveryCategory,
}

pub const MODULE_DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
    shortname: MODULE_SHORTNAME,
    description: MODULE_DESCRIPTION,
    capability: MODULE_CAPABILITY,
    score: MODULE_SCORE,
    shortcut: MODULE_SHORTCUT,
    probe_name: SD_PROBE_NAME,
    probe_longname: SD_PROBE_LONGNAME,
    category: ServicesDiscoveryCategory::MyComputer,
};

/// Win32 drive type values returned by `GetDriveTypeA`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum DriveType {
    #[default]
    Unknown = 0,
    NoRootDir = 1,
    Removable = 2,
    Fixed = 3,
    Remote = 4,
    CdRom = 5,
    RamDisk = 6,
}

impl DriveType {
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
}

/// Kind of VLC input item created for a discovered volume.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InputItemKind {
    /// Optical drive item (`input_item_NewDisc(..., INPUT_DURATION_INDEFINITE)`).
    Disc,
    /// Directory/local drive item (`input_item_NewDirectory(..., ITEM_LOCAL)`).
    Directory,
}

/// Pure-Rust representation of `input_item_t` created by `CreateInput`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VolumeInputItem {
    pub drive_letter: char,
    pub mrl: String,
    pub name: String,
    pub kind: InputItemKind,
    pub duration: VlcTick,
    pub is_local: bool,
}

/// Services discovery item lifecycle notifications (`services_discovery_AddItem` /
/// `services_discovery_RemoveItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ServicesDiscoveryEvent {
    ItemAdded(VolumeInputItem),
    ItemRemoved(VolumeInputItem),
}

/// Mirrors `DEV_BROADCAST_HDR` / `DEV_BROADCAST_VOLUME` from `<dbt.h>`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DevBroadcastVolume {
    pub devicetype: u32,
    pub unitmask: u32,
    pub flags: u16,
}

impl DevBroadcastVolume {
    pub const fn new(unitmask: u32) -> Self {
        Self {
            devicetype: DBT_DEVTYP_VOLUME,
            unitmask,
            flags: 0,
        }
    }
}

/// Safe message representation dispatched to `wnd_proc`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum WindowMessage {
    Create {
        attach_context: bool,
    },
    DeviceChange {
        event: usize,
        broadcast: DevBroadcastVolume,
    },
    Destroy,
    Quit,
    Other {
        message: u32,
        w_param: usize,
        l_param: isize,
    },
}

/// Outcome returned by `wnd_proc` for a single message.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct WndProcResult {
    pub lresult: isize,
    pub handled: bool,
    pub quit_posted: bool,
}

/// State tracking the hidden observer window class and instance.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ObserverWindowState {
    pub class_name: String,
    pub class_registered: bool,
    pub window_created: bool,
    pub hidden: bool,
    pub user_data_attached: bool,
    pub quit_posted: bool,
}

impl Default for ObserverWindowState {
    fn default() -> Self {
        Self {
            class_name: WINDOW_CLASS_NAME.to_string(),
            class_registered: false,
            window_created: false,
            hidden: false,
            user_data_attached: false,
            quit_posted: false,
        }
    }
}

/// Trait abstracting Windows volume enumeration and metadata queries.
///
/// Mirrors `GetLogicalDrives`, `GetVolumeInformationA`, and `GetDriveTypeA`.
pub trait VolumeProvider: Send + Sync + 'static {
    /// Returns a 26-bit mask where bit `i` corresponds to drive `'A' + i`.
    fn get_logical_drives(&self) -> u32;

    /// Returns the volume label for `root_path` (e.g., `"C:\\"`), or `None` if
    /// volume information cannot be queried.
    fn get_volume_information(&self, root_path: &str) -> Option<String>;

    /// Returns the drive classification for `root_path`.
    fn get_drive_type(&self, root_path: &str) -> DriveType;
}

/// Standard-library volume provider using safe `std::path::Path` checks.
#[derive(Debug, Default)]
pub struct StdVolumeProvider;

impl VolumeProvider for StdVolumeProvider {
    fn get_logical_drives(&self) -> u32 {
        if !cfg!(windows) {
            return 0;
        }
        let mut mask = 0u32;
        for i in 0..MAX_DRIVES {
            if let Some(letter) = drive_letter_from_index(i) {
                if let Some(path) = format_drive_path(letter) {
                    if Path::new(&path).exists() {
                        mask |= 1u32 << i;
                    }
                }
            }
        }
        mask
    }

    fn get_volume_information(&self, root_path: &str) -> Option<String> {
        let letter = parse_drive_letter_from_path(root_path)?;
        if !Path::new(root_path).exists() {
            return None;
        }
        Some(format!("Volume ({letter}:)"))
    }

    fn get_drive_type(&self, root_path: &str) -> DriveType {
        if parse_drive_letter_from_path(root_path).is_some() && Path::new(root_path).exists() {
            DriveType::Fixed
        } else {
            DriveType::NoRootDir
        }
    }
}

/// Entry stored inside [`MemoryVolumeProvider`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MemoryVolumeEntry {
    pub label: Option<String>,
    pub drive_type: DriveType,
}

/// Deterministic in-memory [`VolumeProvider`] for testing and simulation.
#[derive(Debug, Default)]
pub struct MemoryVolumeProvider {
    volumes: RwLock<BTreeMap<char, MemoryVolumeEntry>>,
}

impl MemoryVolumeProvider {
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or replaces a simulated volume at uppercase drive letter `letter`.
    pub fn set_volume(
        &self,
        letter: char,
        label: Option<impl Into<String>>,
        drive_type: DriveType,
    ) -> VlcResult<()> {
        let upper = normalize_drive_letter(letter)?;
        let mut guard = self
            .volumes
            .write()
            .map_err(|_| VlcError::Generic("volume provider lock poisoned".into()))?;
        guard.insert(
            upper,
            MemoryVolumeEntry {
                label: label.map(Into::into),
                drive_type,
            },
        );
        Ok(())
    }

    /// Removes a simulated volume for `letter`.
    pub fn remove_volume(&self, letter: char) -> VlcResult<()> {
        let upper = normalize_drive_letter(letter)?;
        let mut guard = self
            .volumes
            .write()
            .map_err(|_| VlcError::Generic("volume provider lock poisoned".into()))?;
        guard.remove(&upper);
        Ok(())
    }
}

impl VolumeProvider for MemoryVolumeProvider {
    fn get_logical_drives(&self) -> u32 {
        let Ok(guard) = self.volumes.read() else {
            return 0;
        };
        let mut mask = 0u32;
        for &letter in guard.keys() {
            if let Some(idx) = drive_index_from_letter(letter) {
                mask |= 1u32 << idx;
            }
        }
        mask
    }

    fn get_volume_information(&self, root_path: &str) -> Option<String> {
        let letter = parse_drive_letter_from_path(root_path)?;
        let guard = self.volumes.read().ok()?;
        guard.get(&letter).and_then(|entry| entry.label.clone())
    }

    fn get_drive_type(&self, root_path: &str) -> DriveType {
        let Some(letter) = parse_drive_letter_from_path(root_path) else {
            return DriveType::NoRootDir;
        };
        let Ok(guard) = self.volumes.read() else {
            return DriveType::Unknown;
        };
        guard
            .get(&letter)
            .map(|entry| entry.drive_type)
            .unwrap_or(DriveType::NoRootDir)
    }
}

/// Converts a drive index (`0..26`) into an ASCII uppercase drive letter (`'A'..='Z'`).
pub const fn drive_letter_from_index(index: usize) -> Option<char> {
    if index < MAX_DRIVES {
        Some((b'A' + index as u8) as char)
    } else {
        None
    }
}

/// Converts an ASCII drive letter (`'A'..='Z'` or `'a'..='z'`) into an index (`0..26`).
pub const fn drive_index_from_letter(letter: char) -> Option<usize> {
    if letter.is_ascii_alphabetic() {
        Some((letter.to_ascii_uppercase() as u8 - b'A') as usize)
    } else {
        None
    }
}

/// Normalizes a drive letter to uppercase ASCII `'A'..='Z'`.
pub fn normalize_drive_letter(letter: char) -> VlcResult<char> {
    if letter.is_ascii_alphabetic() {
        Ok(letter.to_ascii_uppercase())
    } else {
        Err(VlcError::InvalidArg(format!(
            "invalid drive letter: {letter:?}"
        )))
    }
}

/// Formats the VLC MRL `"file:///X:/"` for drive letter `letter`.
pub fn format_drive_mrl(letter: char) -> Option<String> {
    if !letter.is_ascii_alphabetic() {
        return None;
    }
    let upper = letter.to_ascii_uppercase();
    Some(format!("file:///{upper}:/"))
}

/// Formats the Windows root path `"X:\\"` for drive letter `letter`.
pub fn format_drive_path(letter: char) -> Option<String> {
    if !letter.is_ascii_alphabetic() {
        return None;
    }
    let upper = letter.to_ascii_uppercase();
    Some(format!("{upper}:\\"))
}

/// Extracts the drive letter from a root path such as `"C:\\"` or `"c:/"`.
fn parse_drive_letter_from_path(root_path: &str) -> Option<char> {
    let mut chars = root_path.chars();
    let letter = chars.next()?;
    let colon = chars.next()?;
    if !letter.is_ascii_alphabetic() || colon != ':' {
        return None;
    }
    Some(letter.to_ascii_uppercase())
}

/// Expands a 26-bit Win32 drive mask into sorted drive letters (`'A'..='Z'`).
pub fn mask_to_letters(disk_mask: u32) -> Vec<char> {
    let mut letters = Vec::new();
    for i in 0..MAX_DRIVES {
        if (disk_mask & (1u32 << i)) != 0 {
            if let Some(letter) = drive_letter_from_index(i) {
                letters.push(letter);
            }
        }
    }
    letters
}

/// Encodes a slice of drive letters into a 26-bit Win32 drive mask.
pub fn letters_to_mask(letters: &[char]) -> u32 {
    let mut mask = 0u32;
    for &letter in letters {
        if let Some(idx) = drive_index_from_letter(letter) {
            mask |= 1u32 << idx;
        }
    }
    mask
}

/// Builds a [`VolumeInputItem`] for `letter` using `provider`, mirroring `CreateInput`.
pub fn create_input(letter: char, provider: &dyn VolumeProvider) -> Option<VolumeInputItem> {
    let upper = if letter.is_ascii_alphabetic() {
        letter.to_ascii_uppercase()
    } else {
        return None;
    };
    let mrl = format_drive_mrl(upper)?;
    let path = format_drive_path(upper)?;
    let name = provider.get_volume_information(&path)?;

    if provider.get_drive_type(&path) == DriveType::CdRom {
        Some(VolumeInputItem {
            drive_letter: upper,
            mrl,
            name,
            kind: InputItemKind::Disc,
            duration: INPUT_DURATION_INDEFINITE,
            is_local: false,
        })
    } else {
        Some(VolumeInputItem {
            drive_letter: upper,
            mrl,
            name,
            kind: InputItemKind::Directory,
            duration: 0,
            is_local: true,
        })
    }
}

/// Shared state equivalent to `volumes_observer_t` + `services_discovery_t`.
struct ObserverInner {
    description: &'static str,
    provider: Arc<dyn VolumeProvider>,
    items: [Option<VolumeInputItem>; MAX_DRIVES],
    events: Vec<ServicesDiscoveryEvent>,
    window: ObserverWindowState,
    message_queue: VecDeque<WindowMessage>,
    quit_signal: bool,
    errors: Vec<String>,
}

impl ObserverInner {
    fn new(provider: Arc<dyn VolumeProvider>) -> Self {
        Self {
            description: MODULE_DESCRIPTION,
            provider,
            items: std::array::from_fn(|_| None),
            events: Vec::new(),
            window: ObserverWindowState::default(),
            message_queue: VecDeque::new(),
            quit_signal: false,
            errors: Vec::new(),
        }
    }

    fn add_mask(&mut self, disk_mask: u32) -> VlcResult<()> {
        for i in 0..MAX_DRIVES {
            let mask = 1u32 << i;
            if (disk_mask & mask) == 0 {
                continue;
            }

            let letter = drive_letter_from_index(i).ok_or(VlcError::NoMem)?;
            let item = create_input(letter, self.provider.as_ref()).ok_or(VlcError::NoMem)?;

            if let Some(old_item) = self.items[i].take() {
                self.events.push(ServicesDiscoveryEvent::ItemRemoved(old_item));
            }

            self.items[i] = Some(item.clone());
            self.events.push(ServicesDiscoveryEvent::ItemAdded(item));
        }
        Ok(())
    }

    fn remove_mask(&mut self, disk_mask: u32) {
        for i in 0..MAX_DRIVES {
            let mask = 1u32 << i;
            if (disk_mask & mask) == 0 {
                continue;
            }

            if let Some(old_item) = self.items[i].take() {
                self.events.push(ServicesDiscoveryEvent::ItemRemoved(old_item));
            }
        }
    }

    fn add_existing_drives(&mut self) -> VlcResult<()> {
        let drives = self.provider.get_logical_drives();
        self.add_mask(drives)
    }

    fn release_items(&mut self) {
        for slot in &mut self.items {
            *slot = None;
        }
    }

    fn register_window_class(&mut self, class_name: &str) -> bool {
        if class_name.is_empty() {
            return false;
        }
        self.window.class_name = class_name.to_string();
        self.window.class_registered = true;
        true
    }

    fn start_window(&mut self, class_name: &str, attach_context: bool) -> bool {
        if !self.window.class_registered || self.window.class_name != class_name {
            return false;
        }
        self.window.window_created = true;
        self.window.hidden = true;
        let _ = self.wnd_proc(&WindowMessage::Create { attach_context });
        true
    }

    fn destroy_window(&mut self) {
        if self.window.window_created {
            let _ = self.wnd_proc(&WindowMessage::Destroy);
            self.window.window_created = false;
            self.window.hidden = false;
            self.window.user_data_attached = false;
        }
    }

    fn wnd_proc(&mut self, msg: &WindowMessage) -> WndProcResult {
        match msg {
            WindowMessage::Create { attach_context } => {
                self.window.user_data_attached = *attach_context;
                WndProcResult {
                    lresult: 0,
                    handled: true,
                    quit_posted: false,
                }
            }
            WindowMessage::DeviceChange { event, broadcast } => {
                if (*event != DBT_DEVICEARRIVAL && *event != DBT_DEVICEREMOVECOMPLETE)
                    || broadcast.devicetype != DBT_DEVTYP_VOLUME
                    || !self.window.user_data_attached
                {
                    return WndProcResult {
                        lresult: 0,
                        handled: false,
                        quit_posted: false,
                    };
                }

                match *event {
                    DBT_DEVICEARRIVAL => {
                        if let Err(err) = self.add_mask(broadcast.unitmask) {
                            self.errors.push(format!("failed to add volume(s): {err}"));
                        }
                    }
                    DBT_DEVICEREMOVECOMPLETE => {
                        self.remove_mask(broadcast.unitmask);
                    }
                    _ => {}
                }

                WndProcResult {
                    lresult: 0,
                    handled: true,
                    quit_posted: false,
                }
            }
            WindowMessage::Destroy => {
                self.window.quit_posted = true;
                self.message_queue.push_back(WindowMessage::Quit);
                WndProcResult {
                    lresult: 0,
                    handled: true,
                    quit_posted: true,
                }
            }
            WindowMessage::Quit => WndProcResult {
                lresult: 0,
                handled: true,
                quit_posted: true,
            },
            WindowMessage::Other { .. } => WndProcResult {
                lresult: 0,
                handled: false,
                quit_posted: false,
            },
        }
    }
}

struct SharedState {
    inner: Mutex<ObserverInner>,
    signal: Condvar,
}

/// Pure-Rust equivalent of the `winvolumes.c` services discovery module
/// (`services_discovery_t` + `volumes_observer_t`).
pub struct WinVolumesDiscovery {
    shared: Arc<SharedState>,
    observer_thread: Option<JoinHandle<()>>,
    opened: bool,
}

impl WinVolumesDiscovery {
    /// Creates a new closed discovery instance backed by [`StdVolumeProvider`].
    pub fn new() -> Self {
        Self::with_provider(Arc::new(StdVolumeProvider))
    }

    /// Creates a new closed discovery instance with a custom [`VolumeProvider`].
    pub fn with_provider(provider: Arc<dyn VolumeProvider>) -> Self {
        Self {
            shared: Arc::new(SharedState {
                inner: Mutex::new(ObserverInner::new(provider)),
                signal: Condvar::new(),
            }),
            observer_thread: None,
            opened: false,
        }
    }

    /// Mirrors `Open(vlc_object_t *)`: populates existing drives, initializes
    /// the quit signal, and launches the observer message-loop thread.
    pub fn open(&mut self) -> VlcResult<()> {
        if self.opened {
            return Err(VlcError::InvalidArg(
                "winvolumes discovery is already open".into(),
            ));
        }

        {
            let mut inner = self
                .shared
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("observer lock poisoned".into()))?;
            inner.description = MODULE_DESCRIPTION;
            inner.quit_signal = false;
            inner.window = ObserverWindowState::default();
            inner.message_queue.clear();

            if inner.add_existing_drives().is_err() {
                inner.errors.push("failed to find existing drives".into());
                inner.release_items();
                return Err(VlcError::Generic("failed to find existing drives".into()));
            }
        }

        let shared_for_thread = Arc::clone(&self.shared);
        let handle = thread::Builder::new()
            .name("vlc-winvolumes".to_string())
            .spawn(move || observer_run(shared_for_thread))
            .map_err(|err| {
                if let Ok(mut inner) = self.shared.inner.lock() {
                    inner.errors.push(format!("failed to start observer thread: {err}"));
                    inner.release_items();
                }
                VlcError::Generic("failed to start observer thread".into())
            })?;

        self.observer_thread = Some(handle);
        self.opened = true;
        Ok(())
    }

    /// Mirrors `Close(vlc_object_t *)`: signals the observer thread to quit,
    /// joins it, and releases all tracked volume items.
    pub fn close(&mut self) -> VlcResult<()> {
        if !self.opened {
            return Ok(());
        }

        if let Ok(mut inner) = self.shared.inner.lock() {
            inner.quit_signal = true;
            self.shared.signal.notify_all();
        }

        if let Some(handle) = self.observer_thread.take() {
            let _ = handle.join();
        }

        if let Ok(mut inner) = self.shared.inner.lock() {
            inner.release_items();
        }
        self.opened = false;
        Ok(())
    }

    /// Returns whether the discovery module is currently open.
    pub fn is_open(&self) -> bool {
        self.opened
    }

    /// Returns the service discovery description string.
    pub fn description(&self) -> &'static str {
        MODULE_DESCRIPTION
    }

    /// Mirrors `Add(services_discovery_t *, uint32_t disk_mask)`.
    pub fn add_mask(&self, disk_mask: u32) -> VlcResult<()> {
        let mut inner = self
            .shared
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("observer lock poisoned".into()))?;
        inner.add_mask(disk_mask)
    }

    /// Mirrors `Remove(services_discovery_t *, uint32_t disk_mask)`.
    pub fn remove_mask(&self, disk_mask: u32) -> VlcResult<()> {
        let mut inner = self
            .shared
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("observer lock poisoned".into()))?;
        inner.remove_mask(disk_mask);
        Ok(())
    }

    /// Mirrors `AddExistingDrives(services_discovery_t *)`.
    pub fn add_existing_drives(&self) -> VlcResult<()> {
        let mut inner = self
            .shared
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("observer lock poisoned".into()))?;
        inner.add_existing_drives()
    }

    /// Synchronously dispatches a single [`WindowMessage`] through `WndProc`.
    pub fn dispatch_message(&self, msg: &WindowMessage) -> VlcResult<WndProcResult> {
        let mut inner = self
            .shared
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("observer lock poisoned".into()))?;
        Ok(inner.wnd_proc(msg))
    }

    /// Enqueues a [`WindowMessage`] for the running observer thread and wakes it.
    pub fn post_message(&self, msg: WindowMessage) -> VlcResult<()> {
        let mut inner = self
            .shared
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("observer lock poisoned".into()))?;
        inner.message_queue.push_back(msg);
        self.shared.signal.notify_all();
        Ok(())
    }

    /// Initializes the observer window state without spawning a thread (useful
    /// for synchronous message-pump testing).
    pub fn init_window(&self) -> VlcResult<bool> {
        let mut inner = self
            .shared
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("observer lock poisoned".into()))?;
        if !inner.register_window_class(WINDOW_CLASS_NAME) {
            return Ok(false);
        }
        Ok(inner.start_window(WINDOW_CLASS_NAME, true))
    }

    /// Returns a snapshot of all currently active [`VolumeInputItem`] slots.
    pub fn active_items(&self) -> Vec<VolumeInputItem> {
        let Ok(inner) = self.shared.inner.lock() else {
            return Vec::new();
        };
        inner.items.iter().flatten().cloned().collect()
    }

    /// Returns the active item for a specific drive letter, if present.
    pub fn item_for_letter(&self, letter: char) -> Option<VolumeInputItem> {
        let idx = drive_index_from_letter(letter)?;
        let inner = self.shared.inner.lock().ok()?;
        inner.items[idx].clone()
    }

    /// Drains and returns all recorded [`ServicesDiscoveryEvent`] items in order.
    pub fn drain_events(&self) -> Vec<ServicesDiscoveryEvent> {
        let Ok(mut inner) = self.shared.inner.lock() else {
            return Vec::new();
        };
        std::mem::take(&mut inner.events)
    }

    /// Returns a snapshot of the observer window state.
    pub fn window_state(&self) -> Option<ObserverWindowState> {
        self.shared
            .inner
            .lock()
            .ok()
            .map(|inner| inner.window.clone())
    }

    /// Returns a snapshot of any error messages logged by the observer.
    pub fn errors(&self) -> Vec<String> {
        let Ok(inner) = self.shared.inner.lock() else {
            return Vec::new();
        };
        inner.errors.clone()
    }
}

impl Default for WinVolumesDiscovery {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for WinVolumesDiscovery {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

/// Mirrors `Run(void *ctx)`: registers the window class, starts the hidden
/// observer window, pumps messages until `quit_signal` is raised, and destroys
/// the window on exit.
fn observer_run(shared: Arc<SharedState>) {
    let mut guard = match shared.inner.lock() {
        Ok(g) => g,
        Err(_) => return,
    };

    if !guard.register_window_class(WINDOW_CLASS_NAME) {
        guard.errors.push("failed to register window class".into());
        return;
    }

    if !guard.start_window(WINDOW_CLASS_NAME, true) {
        guard.errors.push("failed to start window".into());
        return;
    }

    loop {
        if guard.quit_signal {
            break;
        }

        if let Some(msg) = guard.message_queue.pop_front() {
            if matches!(msg, WindowMessage::Quit) {
                let _ = guard.wnd_proc(&msg);
                continue;
            }
            let _ = guard.wnd_proc(&msg);
            continue;
        }

        guard = match shared.signal.wait(guard) {
            Ok(g) => g,
            Err(_) => return,
        };
    }

    guard.destroy_window();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_drive_letter_mrl_path_and_mask_helpers() {
        assert_eq!(drive_letter_from_index(0), Some('A'));
        assert_eq!(drive_letter_from_index(2), Some('C'));
        assert_eq!(drive_letter_from_index(25), Some('Z'));
        assert_eq!(drive_letter_from_index(MAX_DRIVES), None);

        assert_eq!(drive_index_from_letter('a'), Some(0));
        assert_eq!(drive_index_from_letter('Z'), Some(25));
        assert_eq!(drive_index_from_letter('1'), None);

        assert_eq!(format_drive_mrl('c'), Some("file:///C:/".to_string()));
        assert_eq!(format_drive_path('d'), Some("D:\\".to_string()));
        assert_eq!(format_drive_mrl('?'), None);

        let mask = letters_to_mask(&['c', 'D', 'z']) | (1u32 << 30);
        assert_eq!(mask_to_letters(mask), vec!['C', 'D', 'Z']);
        assert_eq!(MODULE_DESCRIPTOR.shortcut, "volume");
        assert_eq!(WINDOW_CLASS_NAME, "VLCWinVolumesDeviceObserver");
    }

    #[test]
    fn test_open_populates_drives_and_classifies_cdrom_vs_local() {
        let provider = Arc::new(MemoryVolumeProvider::new());
        provider.set_volume('C', Some("System"), DriveType::Fixed).unwrap();
        provider.set_volume('D', Some("DVD_RW"), DriveType::CdRom).unwrap();
        provider.set_volume('E', Some("USB_KEY"), DriveType::Removable).unwrap();

        let mut sd = WinVolumesDiscovery::with_provider(provider);
        sd.open().unwrap();
        assert!(sd.is_open());

        let items = sd.active_items();
        assert_eq!(items.len(), 3);

        let c_item = sd.item_for_letter('C').unwrap();
        assert_eq!(c_item.mrl, "file:///C:/");
        assert_eq!(c_item.name, "System");
        assert_eq!(c_item.kind, InputItemKind::Directory);
        assert!(c_item.is_local);

        let d_item = sd.item_for_letter('D').unwrap();
        assert_eq!(d_item.mrl, "file:///D:/");
        assert_eq!(d_item.name, "DVD_RW");
        assert_eq!(d_item.kind, InputItemKind::Disc);
        assert_eq!(d_item.duration, INPUT_DURATION_INDEFINITE);
        assert!(!d_item.is_local);

        let events = sd.drain_events();
        assert_eq!(events.len(), 3);
        assert!(matches!(&events[0], ServicesDiscoveryEvent::ItemAdded(it) if it.drive_letter == 'C'));
        assert!(matches!(&events[1], ServicesDiscoveryEvent::ItemAdded(it) if it.drive_letter == 'D'));
        assert!(matches!(&events[2], ServicesDiscoveryEvent::ItemAdded(it) if it.drive_letter == 'E'));

        sd.close().unwrap();
        assert!(!sd.is_open());
        assert!(sd.active_items().is_empty());
    }

    #[test]
    fn test_wndproc_arrival_replacement_removal_and_destroy() {
        let provider = Arc::new(MemoryVolumeProvider::new());
        let sd = WinVolumesDiscovery::with_provider(provider.clone());
        assert!(sd.init_window().unwrap());

        provider.set_volume('F', Some("Backup1"), DriveType::Fixed).unwrap();
        let f_mask = letters_to_mask(&['F']);

        let res = sd
            .dispatch_message(&WindowMessage::DeviceChange {
                event: DBT_DEVICEARRIVAL,
                broadcast: DevBroadcastVolume::new(f_mask),
            })
            .unwrap();
        assert!(res.handled);
        assert_eq!(sd.item_for_letter('F').unwrap().name, "Backup1");

        // Re-arrival on same drive letter removes old item before adding new one.
        provider.set_volume('F', Some("Backup2"), DriveType::Fixed).unwrap();
        sd.dispatch_message(&WindowMessage::DeviceChange {
            event: DBT_DEVICEARRIVAL,
            broadcast: DevBroadcastVolume::new(f_mask),
        })
        .unwrap();
        assert_eq!(sd.item_for_letter('F').unwrap().name, "Backup2");

        // Non-volume broadcast type must be ignored.
        let ignored = sd
            .dispatch_message(&WindowMessage::DeviceChange {
                event: DBT_DEVICEREMOVECOMPLETE,
                broadcast: DevBroadcastVolume {
                    devicetype: 0x0000_0005,
                    unitmask: f_mask,
                    flags: 0,
                },
            })
            .unwrap();
        assert!(!ignored.handled);
        assert!(sd.item_for_letter('F').is_some());

        // Volume removal clears the slot.
        sd.dispatch_message(&WindowMessage::DeviceChange {
            event: DBT_DEVICEREMOVECOMPLETE,
            broadcast: DevBroadcastVolume::new(f_mask),
        })
        .unwrap();
        assert!(sd.item_for_letter('F').is_none());

        let events = sd.drain_events();
        assert_eq!(events.len(), 4);
        assert!(matches!(&events[0], ServicesDiscoveryEvent::ItemAdded(i) if i.name == "Backup1"));
        assert!(matches!(&events[1], ServicesDiscoveryEvent::ItemRemoved(i) if i.name == "Backup1"));
        assert!(matches!(&events[2], ServicesDiscoveryEvent::ItemAdded(i) if i.name == "Backup2"));
        assert!(matches!(&events[3], ServicesDiscoveryEvent::ItemRemoved(i) if i.name == "Backup2"));

        let destroy_res = sd.dispatch_message(&WindowMessage::Destroy).unwrap();
        assert!(destroy_res.handled);
        assert!(destroy_res.quit_posted);
        assert!(sd.window_state().unwrap().quit_posted);
    }

    #[test]
    fn test_missing_volume_info_returns_nomem_and_open_cleans_up() {
        let provider = Arc::new(MemoryVolumeProvider::new());
        provider.set_volume('C', Some("OS"), DriveType::Fixed).unwrap();
        provider.set_volume('G', None::<String>, DriveType::Removable).unwrap();

        let mut sd = WinVolumesDiscovery::with_provider(provider);
        let add_err = sd.add_mask(letters_to_mask(&['C', 'G'])).unwrap_err();
        assert_eq!(add_err, VlcError::NoMem);
        assert!(sd.item_for_letter('C').is_some());

        let open_err = sd.open().unwrap_err();
        assert!(matches!(open_err, VlcError::Generic(_)));
        assert!(!sd.is_open());
        assert!(sd.active_items().is_empty());
        assert!(sd.errors().iter().any(|e| e.contains("failed to find existing drives")));
    }

    #[test]
    fn test_observer_thread_post_and_clean_close() {
        let provider = Arc::new(MemoryVolumeProvider::new());
        provider.set_volume('H', Some("Media"), DriveType::Fixed).unwrap();

        let mut sd = WinVolumesDiscovery::with_provider(provider);
        sd.open().unwrap();
        sd.post_message(WindowMessage::DeviceChange {
            event: DBT_DEVICEARRIVAL,
            broadcast: DevBroadcastVolume::new(letters_to_mask(&['H'])),
        })
        .unwrap();
        sd.close().unwrap();

        assert!(!sd.is_open());
        assert!(sd.active_items().is_empty());
    }
}
