//! Pure-Rust port of `videolan/vlc` `src/misc/addons.c` (with companion
//! definitions from `include/vlc_addons.h`).
//!
//! Upstream provenance:
//! - File: `src/misc/addons.c` ("addons.c: VLC addons manager")
//! - Copyright (C) 2014 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! This module implements the VLC addons manager lifecycle, reference-counted
//! `AddonEntry` descriptors, UUID parsing/formatting, source merging with
//! update detection, and background finder/installer worker threads with
//! cooperative interruption.

use std::any::Any;
use std::collections::VecDeque;
use std::fmt;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, Deref};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::prelude::*;

/// Maximum addon review score (`ADDON_MAX_SCORE`, 0..=500 in hundredths).
pub const ADDON_MAX_SCORE: i32 = 5 * 100;

/// Binary UUID byte length (`ADDON_UUID_SIZE`).
pub const ADDON_UUID_SIZE: usize = 16;

/// String UUID length in `8-4-4-4-12` hyphenated hex format (`ADDON_UUID_PSZ_SIZE`).
pub const ADDON_UUID_PSZ_SIZE: usize = ADDON_UUID_SIZE * 2 + 4;

/// 128-bit addon UUID (`addon_uuid_t`).
pub type AddonUuid = [u8; ADDON_UUID_SIZE];

/// Zeroed sentinel UUID.
pub const ZERO_UUID: AddonUuid = [0u8; ADDON_UUID_SIZE];

/// Cooperative wait timeout slice inside worker loops so interrupt/shutdown
/// flags are always re-checked promptly without indefinite blocking.
const WORKER_WAIT_SLICE: Duration = Duration::from_millis(50);

/// Addon category (`addon_type_t`).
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

impl AddonType {
    /// Returns `true` if this addon type can be queued for installation or removal,
    /// matching the `InstallEntry` guard in `src/misc/addons.c`.
    pub const fn is_installable(self) -> bool {
        !matches!(self, Self::Unknown | Self::Plugin | Self::Other)
    }
}

/// Addon installation lifecycle state (`addon_state_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum AddonState {
    #[default]
    NotInstalled = 0,
    Installing = 1,
    Installed = 2,
    Uninstalling = 3,
}

/// Addon capability/status bitflags (`addon_flags_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct AddonFlags(pub u32);

impl AddonFlags {
    pub const NONE: Self = Self(0);
    /// Has installation inconsistency (`ADDON_BROKEN`).
    pub const BROKEN: Self = Self(1);
    /// Has manifest and can install or uninstall files (`ADDON_MANAGEABLE`).
    pub const MANAGEABLE: Self = Self(1 << 1);
    /// Newer version discovered in a remote source (`ADDON_UPDATABLE`).
    pub const UPDATABLE: Self = Self(1 << 2);

    pub const fn empty() -> Self {
        Self::NONE
    }

    pub const fn from_bits_truncate(bits: u32) -> Self {
        Self(bits & (Self::BROKEN.0 | Self::MANAGEABLE.0 | Self::UPDATABLE.0))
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

/// File entry belonging to an addon (`addon_file_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AddonFile {
    pub filetype: AddonType,
    pub download_uri: Option<String>,
    pub filename: Option<String>,
}

/// Mutable payload of an `AddonEntry` protected by its per-entry mutex.
#[derive(Default)]
pub struct AddonEntryInner {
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
    pub score: i32,

    pub source_module: Option<String>,

    pub archive_uri: Option<String>,
    pub files: Vec<AddonFile>,

    pub custom: Option<Arc<dyn Any + Send + Sync>>,
}

impl fmt::Debug for AddonEntryInner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AddonEntryInner")
            .field("addon_type", &self.addon_type)
            .field("state", &self.state)
            .field("flags", &self.flags)
            .field("uuid", &addons_uuid_to_string(&self.uuid))
            .field("name", &self.name)
            .field("version", &self.version)
            .field("downloads", &self.downloads)
            .field("score", &self.score)
            .field("files", &self.files.len())
            .field("has_custom", &self.custom.is_some())
            .finish()
    }
}

/// Reference-counted, mutex-protected addon descriptor (`addon_entry_owner_t` + `addon_entry_t`).
///
/// Atomic reference counting (`vlc_atomic_rc_t`) is provided by `Arc<AddonEntry>`.
#[derive(Debug, Default)]
pub struct AddonEntry {
    inner: Mutex<AddonEntryInner>,
}

/// Shared handle to an `AddonEntry` (`addon_entry_t *`).
pub type AddonEntryRef = Arc<AddonEntry>;

impl AddonEntry {
    /// Allocates a new zeroed, reference-counted addon entry (`addon_entry_New`).
    pub fn new() -> AddonEntryRef {
        Arc::new(Self {
            inner: Mutex::new(AddonEntryInner::default()),
        })
    }

    /// Allocates a new addon entry initialized by `init`.
    pub fn new_with(init: impl FnOnce(&mut AddonEntryInner)) -> AddonEntryRef {
        let mut inner = AddonEntryInner::default();
        init(&mut inner);
        Arc::new(Self {
            inner: Mutex::new(inner),
        })
    }

    /// Increments the atomic reference count and returns a held handle (`addon_entry_Hold`).
    pub fn hold(entry: &AddonEntryRef) -> AddonEntryRef {
        Arc::clone(entry)
    }

    /// Locks this entry's protected state (`vlc_mutex_lock(&p_entry->lock)`).
    pub fn lock(&self) -> MutexGuard<'_, AddonEntryInner> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Convenience wrapper matching `addon_entry_New`.
pub fn addon_entry_new() -> AddonEntryRef {
    AddonEntry::new()
}

/// Convenience wrapper matching `addon_entry_Hold`.
pub fn addon_entry_hold(entry: &AddonEntryRef) -> AddonEntryRef {
    AddonEntry::hold(entry)
}

/// Convenience wrapper matching `addon_entry_Release` (drops the `Arc` handle).
pub fn addon_entry_release(entry: AddonEntryRef) {
    drop(entry);
}

/// Parses a hyphenated hex UUID string into binary `AddonUuid` (`addons_uuid_read`).
///
/// Expects at least `ADDON_UUID_PSZ_SIZE` (36) bytes containing 16 hex byte pairs
/// separated by optional `'-'` characters.
pub fn addons_uuid_read(uuid_str: &str) -> Option<AddonUuid> {
    let bytes = uuid_str.as_bytes();
    if bytes.len() < ADDON_UUID_PSZ_SIZE {
        return None;
    }

    let mut uuid = ZERO_UUID;
    let mut i = 0usize;
    let mut j = 0usize;

    while i < ADDON_UUID_PSZ_SIZE && j < ADDON_UUID_SIZE {
        if bytes[i] == b'-' {
            i += 1;
            continue;
        }
        if i + 2 > bytes.len() {
            return None;
        }
        let hex = std::str::from_utf8(&bytes[i..i + 2]).ok()?;
        uuid[j] = u8::from_str_radix(hex, 16).ok()?;
        j += 1;
        i += 2;
    }

    if j == ADDON_UUID_SIZE {
        Some(uuid)
    } else {
        None
    }
}

/// Formats a binary `AddonUuid` as a lowercase `8-4-4-4-12` UUID string (`addons_uuid_to_psz`).
pub fn addons_uuid_to_string(uuid: &AddonUuid) -> String {
    let mut out = String::with_capacity(ADDON_UUID_PSZ_SIZE);
    for (i, byte) in uuid.iter().enumerate() {
        if matches!(i, 4 | 6 | 8 | 10) {
            out.push('-');
        }
        use std::fmt::Write as _;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// Cooperative interruption token mirroring `vlc_interrupt_t` for worker threads.
#[derive(Debug, Default)]
struct AddonInterrupt {
    killed: AtomicBool,
}

impl AddonInterrupt {
    fn new() -> Self {
        Self {
            killed: AtomicBool::new(false),
        }
    }

    fn kill(&self) {
        self.killed.store(true, Ordering::SeqCst);
    }

    fn is_killed(&self) -> bool {
        self.killed.load(Ordering::SeqCst)
    }
}

/// Callback interface implemented by the addons manager owner (`struct addons_manager_owner`).
pub trait AddonsManagerOwner: Send + Sync {
    /// Invoked when a previously unknown addon entry is discovered (`addon_found`).
    fn addon_found(&self, _manager: &AddonsManagerContext, _entry: &AddonEntryRef) {}

    /// Invoked when a queued discovery URI finishes processing (`discovery_ended`).
    fn discovery_ended(&self, _manager: &AddonsManagerContext) {}

    /// Invoked when an addon's installation state transitions (`addon_changed`).
    fn addon_changed(&self, _manager: &AddonsManagerContext, _entry: &AddonEntryRef) {}
}

/// Default no-op owner.
#[derive(Debug, Default, Copy, Clone)]
pub struct NoopAddonsOwner;

impl AddonsManagerOwner for NoopAddonsOwner {}

/// Discovery provider interface mirroring VLC's `"addons finder"` module (`addons_finder_t`).
pub trait AddonsFinder: Send + Sync {
    /// Finds addon entries. `uri` is `None` for local storage (`addons.store.list`)
    /// or `Some(uri)` for repository discovery.
    fn find(&self, uri: Option<&str>) -> VlcResult<Vec<AddonEntryRef>>;

    /// Optional extra retrieval hook (`pf_retrieve`).
    fn retrieve(&self, _entry: &AddonEntryRef) -> VlcResult<()> {
        Ok(())
    }
}

/// Persistence/install provider interface mirroring VLC's `"addons storage"` module (`addons_storage_t`).
pub trait AddonsStorage: Send + Sync {
    /// Installs an addon (`pf_install`).
    fn install(&self, entry: &AddonEntryRef) -> VlcResult<()>;

    /// Removes an installed addon (`pf_remove`).
    fn remove(&self, entry: &AddonEntryRef) -> VlcResult<()>;

    /// Writes the catalog of known entries (`pf_catalog`).
    fn catalog(&self, entries: &[AddonEntryRef]) -> VlcResult<()>;
}

/// Pluggable finder and storage backends replacing VLC `module_need` lookups.
#[derive(Clone, Default)]
pub struct AddonsModules {
    /// `"addons finder"` shortcut `"addons.store.list"`.
    pub local_finder: Option<Arc<dyn AddonsFinder>>,
    /// Default `"addons finder"` module (`NULL` shortcut).
    pub remote_finder: Option<Arc<dyn AddonsFinder>>,
    /// `"addons storage"` shortcut `"addons.store.install"`.
    pub storage: Option<Arc<dyn AddonsStorage>>,
}

struct FinderState {
    live: bool,
    shutting_down: bool,
    uris: VecDeque<String>,
    entries: Vec<AddonEntryRef>,
}

struct FinderQueue {
    state: Mutex<FinderState>,
    waitcond: Condvar,
    interrupt: AddonInterrupt,
    thread: Mutex<Option<JoinHandle<()>>>,
}

struct InstallerState {
    live: bool,
    shutting_down: bool,
    entries: VecDeque<AddonEntryRef>,
}

struct InstallerQueue {
    state: Mutex<InstallerState>,
    waitcond: Condvar,
    interrupt: AddonInterrupt,
    thread: Mutex<Option<JoinHandle<()>>>,
}

struct AddonsManagerInner {
    owner: Arc<dyn AddonsManagerOwner>,
    modules: AddonsModules,
    finder: FinderQueue,
    installer: InstallerQueue,
}

/// Non-owning handle to an `AddonsManager` passed to `AddonsManagerOwner` callbacks
/// and background worker threads.
#[derive(Clone)]
pub struct AddonsManagerContext {
    inner: Arc<AddonsManagerInner>,
}

impl fmt::Debug for AddonsManagerContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AddonsManagerContext")
            .field("entry_count", &self.entries().len())
            .finish()
    }
}

/// Top-level VLC addons manager (`addons_manager_t`).
///
/// Dropping this handle cleanly interrupts and joins both background worker
/// threads, mirroring `addons_manager_Delete`.
pub struct AddonsManager {
    ctx: AddonsManagerContext,
}

impl fmt::Debug for AddonsManager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AddonsManager")
            .field("ctx", &self.ctx)
            .finish()
    }
}

impl Deref for AddonsManager {
    type Target = AddonsManagerContext;

    fn deref(&self) -> &Self::Target {
        &self.ctx
    }
}

impl Drop for AddonsManager {
    fn drop(&mut self) {
        self.ctx.shutdown();
    }
}

impl AddonsManager {
    /// Creates a new addons manager with the given owner and no backend modules (`addons_manager_New`).
    pub fn new(owner: Arc<dyn AddonsManagerOwner>) -> Self {
        Self::with_modules(owner, AddonsModules::default())
    }

    /// Creates a new addons manager with explicit finder/storage backend modules.
    pub fn with_modules(owner: Arc<dyn AddonsManagerOwner>, modules: AddonsModules) -> Self {
        let inner = Arc::new(AddonsManagerInner {
            owner,
            modules,
            finder: FinderQueue {
                state: Mutex::new(FinderState {
                    live: false,
                    shutting_down: false,
                    uris: VecDeque::new(),
                    entries: Vec::new(),
                }),
                waitcond: Condvar::new(),
                interrupt: AddonInterrupt::new(),
                thread: Mutex::new(None),
            },
            installer: InstallerQueue {
                state: Mutex::new(InstallerState {
                    live: false,
                    shutting_down: false,
                    entries: VecDeque::new(),
                }),
                waitcond: Condvar::new(),
                interrupt: AddonInterrupt::new(),
                thread: Mutex::new(None),
            },
        });
        Self {
            ctx: AddonsManagerContext { inner },
        }
    }

    /// Returns a cloneable context handle for inspecting or driving the manager.
    pub fn context(&self) -> AddonsManagerContext {
        self.ctx.clone()
    }

    /// Explicitly shuts down and destroys the addons manager (`addons_manager_Delete`).
    pub fn delete(self) {
        drop(self);
    }
}

impl AddonsManagerContext {
    /// Returns a snapshot of all currently known addon entries.
    pub fn entries(&self) -> Vec<AddonEntryRef> {
        let guard = self
            .inner
            .finder
            .state
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        guard.entries.iter().map(AddonEntry::hold).collect()
    }

    /// Looks up an entry by UUID and returns a held reference (`getHeldEntryByUUID`).
    pub fn held_entry_by_uuid(&self, uuid: &AddonUuid) -> Option<AddonEntryRef> {
        let guard = self
            .inner
            .finder
            .state
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        for entry in &guard.entries {
            let entry_guard = entry.lock();
            if &entry_guard.uuid == uuid {
                return Some(AddonEntry::hold(entry));
            }
        }
        None
    }

    /// Queues a repository URI (or `""`) for asynchronous addon discovery (`addons_manager_Gather`).
    ///
    /// Mirrors C behavior: passing `None` (`NULL`) is a no-op.
    pub fn gather(&self, uri: Option<&str>) {
        let Some(uri) = uri else {
            return;
        };

        let mut guard = self
            .inner
            .finder
            .state
            .lock()
            .unwrap_or_else(|p| p.into_inner());

        if guard.shutting_down {
            return;
        }

        guard.uris.push_back(uri.to_owned());

        if !guard.live {
            let worker_ctx = self.clone();
            match thread::Builder::new()
                .name("vlc-addon-find".to_owned())
                .spawn(move || finder_thread_loop(worker_ctx))
            {
                Ok(handle) => {
                    guard.live = true;
                    let mut th = self
                        .inner
                        .finder
                        .thread
                        .lock()
                        .unwrap_or_else(|p| p.into_inner());
                    *th = Some(handle);
                }
                Err(_) => {
                    return;
                }
            }
        }

        self.inner.finder.waitcond.notify_one();
    }

    /// Loads currently installed, usable, and manageable addons synchronously (`addons_manager_LoadCatalog`).
    pub fn load_catalog(&self) -> VlcResult<()> {
        self.load_local_storage();
        Ok(())
    }

    /// Writes the catalog of known entries to storage (`addons_manager_WriteCatalog`).
    pub fn write_catalog(&self) -> VlcResult<()> {
        let Some(storage) = &self.inner.modules.storage else {
            return Err(VlcError::Generic("no addons storage module".to_owned()));
        };

        let snapshot = {
            let guard = self
                .inner
                .finder
                .state
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            guard.entries.iter().map(AddonEntry::hold).collect::<Vec<_>>()
        };

        storage.catalog(&snapshot)
    }

    /// Queues installation (or removal toggle, depending on current state) for `uuid` (`addons_manager_Install`).
    pub fn install(&self, uuid: &AddonUuid) -> VlcResult<()> {
        let Some(entry) = self.held_entry_by_uuid(uuid) else {
            return Err(VlcError::Generic("addon entry not found".to_owned()));
        };
        self.install_entry(entry)
    }

    /// Queues removal (or installation toggle, depending on current state) for `uuid` (`addons_manager_Remove`).
    pub fn remove(&self, uuid: &AddonUuid) -> VlcResult<()> {
        self.install(uuid)
    }

    /// Merges discovered entries into the manager's known list (`MergeSources`).
    pub fn merge_sources(&self, addons: Vec<AddonEntryRef>) {
        for entry in addons {
            let (uuid, entry_version) = {
                let g = entry.lock();
                (g.uuid, g.version.clone())
            };

            let manager_entry = if uuid != ZERO_UUID {
                self.held_entry_by_uuid(&uuid)
            } else {
                None
            };

            match manager_entry {
                None => {
                    {
                        let mut guard = self
                            .inner
                            .finder
                            .state
                            .lock()
                            .unwrap_or_else(|p| p.into_inner());
                        guard.entries.push(AddonEntry::hold(&entry));
                    }
                    self.inner.owner.addon_found(self, &entry);
                }
                Some(mgr_entry) => {
                    let mut mgr_guard = mgr_entry.lock();
                    if let (Some(existing_ver), Some(new_ver)) =
                        (&mgr_guard.version, &entry_version)
                    {
                        if existing_ver != new_ver {
                            mgr_guard.flags.insert(AddonFlags::UPDATABLE);
                        }
                    }
                }
            }
        }
    }

    /// Loads entries from the local storage finder (`LoadLocalStorage`).
    fn load_local_storage(&self) {
        let Some(finder) = &self.inner.modules.local_finder else {
            return;
        };
        if let Ok(entries) = finder.find(None) {
            self.merge_sources(entries);
        }
    }

    /// Installs or removes a single entry via the storage backend (`installOrRemoveAddon`).
    fn install_or_remove_addon(&self, entry: &AddonEntryRef, install: bool) -> VlcResult<()> {
        let Some(storage) = &self.inner.modules.storage else {
            return Err(VlcError::Generic("no addons storage module".to_owned()));
        };

        let result = if install {
            storage.install(entry)
        } else {
            storage.remove(entry)
        };

        if result.is_ok() {
            // Reset flags on success, matching `p_entry->e_flags = ADDON_MANAGEABLE;`
            let mut guard = entry.lock();
            guard.flags = AddonFlags::MANAGEABLE;
        }

        result
    }

    /// Validates type and pushes `entry` onto the installer thread queue (`InstallEntry`).
    fn install_entry(&self, entry: AddonEntryRef) -> VlcResult<()> {
        {
            let guard = entry.lock();
            if !guard.addon_type.is_installable() {
                return Err(VlcError::InvalidArg(
                    "addon type is not installable".to_owned(),
                ));
            }
        }

        let mut guard = self
            .inner
            .installer
            .state
            .lock()
            .unwrap_or_else(|p| p.into_inner());

        if guard.shutting_down {
            return Err(VlcError::Generic("addons manager is shutting down".to_owned()));
        }

        guard.entries.push_back(entry);

        if !guard.live {
            let worker_ctx = self.clone();
            match thread::Builder::new()
                .name("vlc-addon-instl".to_owned())
                .spawn(move || installer_thread_loop(worker_ctx))
            {
                Ok(handle) => {
                    guard.live = true;
                    let mut th = self
                        .inner
                        .installer
                        .thread
                        .lock()
                        .unwrap_or_else(|p| p.into_inner());
                    *th = Some(handle);
                }
                Err(_) => {
                    return Err(VlcError::Generic(
                        "cannot spawn addons installer thread".to_owned(),
                    ));
                }
            }
        }

        self.inner.installer.waitcond.notify_one();
        Ok(())
    }

    /// Interrupts and joins both finder and installer threads (`addons_manager_Delete`).
    pub fn shutdown(&self) {
        self.inner.finder.interrupt.kill();
        {
            let mut guard = self
                .inner
                .finder
                .state
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            guard.shutting_down = true;
            guard.live = false;
            self.inner.finder.waitcond.notify_all();
        }
        let finder_handle = {
            self.inner
                .finder
                .thread
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .take()
        };
        if let Some(handle) = finder_handle {
            let _ = handle.join();
        }

        self.inner.installer.interrupt.kill();
        {
            let mut guard = self
                .inner
                .installer
                .state
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            guard.shutting_down = true;
            guard.live = false;
            self.inner.installer.waitcond.notify_all();
        }
        let installer_handle = {
            self.inner
                .installer
                .thread
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .take()
        };
        if let Some(handle) = installer_handle {
            let _ = handle.join();
        }
    }
}

/// Background repository discovery worker (`FinderThread`).
fn finder_thread_loop(ctx: AddonsManagerContext) {
    let mut guard = ctx
        .inner
        .finder
        .state
        .lock()
        .unwrap_or_else(|p| p.into_inner());

    while guard.live && !ctx.inner.finder.interrupt.is_killed() {
        while guard.uris.is_empty() && guard.live && !ctx.inner.finder.interrupt.is_killed() {
            let (next_guard, _) = ctx
                .inner
                .finder
                .waitcond
                .wait_timeout(guard, WORKER_WAIT_SLICE)
                .unwrap_or_else(|p| p.into_inner());
            guard = next_guard;
        }

        if !guard.live || ctx.inner.finder.interrupt.is_killed() {
            break;
        }

        let Some(uri) = guard.uris.pop_front() else {
            continue;
        };
        drop(guard);

        if let Some(finder) = &ctx.inner.modules.remote_finder {
            if let Ok(found) = finder.find(Some(&uri)) {
                ctx.merge_sources(found);
            }
        }

        ctx.inner.owner.discovery_ended(&ctx);

        guard = ctx
            .inner
            .finder
            .state
            .lock()
            .unwrap_or_else(|p| p.into_inner());
    }

    guard.live = false;
}

/// Background addon install/uninstall worker (`InstallerThread`).
fn installer_thread_loop(ctx: AddonsManagerContext) {
    let mut guard = ctx
        .inner
        .installer
        .state
        .lock()
        .unwrap_or_else(|p| p.into_inner());

    while guard.live && !ctx.inner.installer.interrupt.is_killed() {
        while guard.entries.is_empty() && guard.live && !ctx.inner.installer.interrupt.is_killed() {
            let (next_guard, _) = ctx
                .inner
                .installer
                .waitcond
                .wait_timeout(guard, WORKER_WAIT_SLICE)
                .unwrap_or_else(|p| p.into_inner());
            guard = next_guard;
        }

        if !guard.live || ctx.inner.installer.interrupt.is_killed() {
            break;
        }

        let Some(entry) = guard.entries.pop_front() else {
            continue;
        };
        drop(guard);

        let current_state = {
            let mut entry_guard = entry.lock();
            match entry_guard.state {
                AddonState::Installed => {
                    entry_guard.state = AddonState::Uninstalling;
                    Some(AddonState::Uninstalling)
                }
                AddonState::NotInstalled => {
                    entry_guard.state = AddonState::Installing;
                    Some(AddonState::Installing)
                }
                AddonState::Installing | AddonState::Uninstalling => None,
            }
        };

        if let Some(transitional) = current_state {
            ctx.inner.owner.addon_changed(&ctx, &entry);
            let install = transitional == AddonState::Installing;
            let op_res = ctx.install_or_remove_addon(&entry, install);

            let mut entry_guard = entry.lock();
            entry_guard.state = match (transitional, op_res.is_ok()) {
                (AddonState::Uninstalling, true) => AddonState::NotInstalled,
                (AddonState::Uninstalling, false) => AddonState::Installed,
                (AddonState::Installing, true) => AddonState::Installed,
                (AddonState::Installing, false) => AddonState::NotInstalled,
                (other, _) => other,
            };
        }

        ctx.inner.owner.addon_changed(&ctx, &entry);
        drop(entry);

        let _ = ctx.write_catalog();

        guard = ctx
            .inner
            .installer
            .state
            .lock()
            .unwrap_or_else(|p| p.into_inner());
    }

    guard.live = false;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    struct StaticFinder {
        entries: Mutex<Vec<AddonEntryRef>>,
    }

    impl StaticFinder {
        fn new(entries: Vec<AddonEntryRef>) -> Self {
            Self {
                entries: Mutex::new(entries),
            }
        }
    }

    impl AddonsFinder for StaticFinder {
        fn find(&self, _uri: Option<&str>) -> VlcResult<Vec<AddonEntryRef>> {
            Ok(self.entries.lock().unwrap().iter().map(AddonEntry::hold).collect())
        }
    }

    struct MockStorage {
        fail_ops: AtomicBool,
        catalog_writes: Mutex<usize>,
    }

    impl MockStorage {
        fn new(fail_ops: bool) -> Self {
            Self {
                fail_ops: AtomicBool::new(fail_ops),
                catalog_writes: Mutex::new(0),
            }
        }
    }

    impl AddonsStorage for MockStorage {
        fn install(&self, _entry: &AddonEntryRef) -> VlcResult<()> {
            if self.fail_ops.load(Ordering::SeqCst) {
                Err(VlcError::Io("simulated install failure".to_owned()))
            } else {
                Ok(())
            }
        }

        fn remove(&self, _entry: &AddonEntryRef) -> VlcResult<()> {
            if self.fail_ops.load(Ordering::SeqCst) {
                Err(VlcError::Io("simulated remove failure".to_owned()))
            } else {
                Ok(())
            }
        }

        fn catalog(&self, _entries: &[AddonEntryRef]) -> VlcResult<()> {
            *self.catalog_writes.lock().unwrap() += 1;
            Ok(())
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum OwnerEvent {
        Found(AddonUuid),
        DiscoveryEnded,
        Changed(AddonUuid, AddonState),
    }

    struct RecordingOwner {
        tx: mpsc::Sender<OwnerEvent>,
    }

    impl AddonsManagerOwner for RecordingOwner {
        fn addon_found(&self, _manager: &AddonsManagerContext, entry: &AddonEntryRef) {
            let uuid = entry.lock().uuid;
            let _ = self.tx.send(OwnerEvent::Found(uuid));
        }

        fn discovery_ended(&self, _manager: &AddonsManagerContext) {
            let _ = self.tx.send(OwnerEvent::DiscoveryEnded);
        }

        fn addon_changed(&self, _manager: &AddonsManagerContext, entry: &AddonEntryRef) {
            let guard = entry.lock();
            let _ = self.tx.send(OwnerEvent::Changed(guard.uuid, guard.state));
        }
    }

    #[test]
    fn test_uuid_parsing_and_formatting() {
        assert_eq!(ADDON_MAX_SCORE, 500);
        assert_eq!(ADDON_UUID_SIZE, 16);
        assert_eq!(ADDON_UUID_PSZ_SIZE, 36);

        let uuid: AddonUuid = [
            0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0xfe, 0xdc, 0xba, 0x98, 0x76, 0x54,
            0x32, 0x10,
        ];
        let s = addons_uuid_to_string(&uuid);
        assert_eq!(s, "01234567-89ab-cdef-fedc-ba9876543210");
        assert_eq!(addons_uuid_read(&s), Some(uuid));
        assert_eq!(
            addons_uuid_read("01234567-89AB-CDEF-FEDC-BA9876543210"),
            Some(uuid)
        );
        assert_eq!(addons_uuid_read("too-short"), None);
        assert_eq!(
            addons_uuid_read("zzzzzzzz-89ab-cdef-fedc-ba9876543210"),
            None
        );
    }

    #[test]
    fn test_merge_sources_updatable_and_zero_uuid() {
        let (tx, rx) = mpsc::channel();
        let owner = Arc::new(RecordingOwner { tx });
        let uuid_a = [0x11; ADDON_UUID_SIZE];

        let initial = AddonEntry::new_with(|e| {
            e.uuid = uuid_a;
            e.addon_type = AddonType::Extension;
            e.version = Some("1.0".to_owned());
        });
        let held = AddonEntry::hold(&initial);
        assert_eq!(Arc::strong_count(&initial), 2);
        addon_entry_release(held);
        assert_eq!(Arc::strong_count(&initial), 1);

        let modules = AddonsModules {
            local_finder: Some(Arc::new(StaticFinder::new(vec![initial]))),
            remote_finder: None,
            storage: None,
        };
        let manager = AddonsManager::with_modules(owner, modules);
        assert!(manager.load_catalog().is_ok());

        // Merging same UUID with a newer version sets UPDATABLE without duplicating.
        let updated = AddonEntry::new_with(|e| {
            e.uuid = uuid_a;
            e.addon_type = AddonType::Extension;
            e.version = Some("2.0".to_owned());
        });
        // Zero-UUID entries are always appended as distinct entries.
        let zero1 = AddonEntry::new_with(|e| e.name = Some("z1".to_owned()));
        let zero2 = AddonEntry::new_with(|e| e.name = Some("z2".to_owned()));
        manager.merge_sources(vec![updated, zero1, zero2]);

        let entries = manager.entries();
        assert_eq!(entries.len(), 3);
        let held_a = manager.held_entry_by_uuid(&uuid_a).unwrap();
        assert!(held_a.lock().flags.contains(AddonFlags::UPDATABLE));

        // Exactly 3 `Found` events: initial `uuid_a`, `zero1`, `zero2`.
        let events: Vec<_> = rx.try_iter().collect();
        assert_eq!(
            events,
            vec![
                OwnerEvent::Found(uuid_a),
                OwnerEvent::Found(ZERO_UUID),
                OwnerEvent::Found(ZERO_UUID),
            ]
        );
    }

    #[test]
    fn test_install_validation_and_missing_uuid() {
        let manager = AddonsManager::new(Arc::new(NoopAddonsOwner));
        let missing_uuid = [0x99; ADDON_UUID_SIZE];
        assert!(matches!(
            manager.install(&missing_uuid),
            Err(VlcError::Generic(_))
        ));

        for forbidden in [AddonType::Unknown, AddonType::Plugin, AddonType::Other] {
            let uuid = [forbidden as u8 + 1; ADDON_UUID_SIZE];
            let entry = AddonEntry::new_with(|e| {
                e.uuid = uuid;
                e.addon_type = forbidden;
            });
            manager.merge_sources(vec![entry]);
            assert!(matches!(
                manager.install(&uuid),
                Err(VlcError::InvalidArg(_))
            ));
        }
    }

    #[test]
    fn test_async_gather_install_and_remove_state_machine() {
        let (tx, rx) = mpsc::channel();
        let owner = Arc::new(RecordingOwner { tx });
        let uuid = [0x42; ADDON_UUID_SIZE];

        let remote_entry = AddonEntry::new_with(|e| {
            e.uuid = uuid;
            e.addon_type = AddonType::Skin2;
            e.state = AddonState::NotInstalled;
            e.flags = AddonFlags::BROKEN | AddonFlags::UPDATABLE;
            e.name = Some("DarkSkin".to_owned());
        });

        let storage = Arc::new(MockStorage::new(false));
        let modules = AddonsModules {
            local_finder: None,
            remote_finder: Some(Arc::new(StaticFinder::new(vec![remote_entry]))),
            storage: Some(storage.clone()),
        };

        let manager = AddonsManager::with_modules(owner, modules);
        // Gathering None is a no-op.
        manager.gather(None);
        assert!(rx.try_recv().is_err());

        // Gather from remote repository and wait deterministically for discovery_ended.
        manager.gather(Some("https://addons.videolan.org"));
        let ev1 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let ev2 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(ev1, OwnerEvent::Found(uuid));
        assert_eq!(ev2, OwnerEvent::DiscoveryEnded);

        // Install: NotInstalled -> Installing -> Installed, flags reset to MANAGEABLE.
        manager.install(&uuid).unwrap();
        let c1 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let c2 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(c1, OwnerEvent::Changed(uuid, AddonState::Installing));
        assert_eq!(c2, OwnerEvent::Changed(uuid, AddonState::Installed));

        let entry = manager.held_entry_by_uuid(&uuid).unwrap();
        {
            let guard = entry.lock();
            assert_eq!(guard.state, AddonState::Installed);
            assert_eq!(guard.flags, AddonFlags::MANAGEABLE);
        }

        // Remove: Installed -> Uninstalling -> NotInstalled.
        manager.remove(&uuid).unwrap();
        let r1 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let r2 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(r1, OwnerEvent::Changed(uuid, AddonState::Uninstalling));
        assert_eq!(r2, OwnerEvent::Changed(uuid, AddonState::NotInstalled));
        assert_eq!(entry.lock().state, AddonState::NotInstalled);

        // Dropping manager joins worker threads so both catalog writes are guaranteed complete.
        drop(manager);
        assert_eq!(*storage.catalog_writes.lock().unwrap(), 2);
    }
}
