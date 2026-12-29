//! Pure-Rust port of `videolan/vlc` `src/modules/bank.c` — Module bank and plug-in loader.
//!
//! Upstream provenance:
//! - Source file: `src/modules/bank.c` (videolan/vlc)
//! - Copyright (C) 2001-2011 VLC authors and VideoLAN
//! - Authors: Sam Hocevar, Ethan C. Baldridge, Hans-Peter Jansen, Gildas Bazin,
//!   Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Manages the global/instance module bank: static built-in module registration
//! (`core` and `vlc_static_modules`), recursive plug-in directory scanning,
//! plug-in cache lookup/validation/saving, lazy dynamic symbol mapping/unmapping,
//! and capability-indexed module lists sorted by descending module score.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::UNIX_EPOCH;

use crate::prelude::*;

/// Expected VLC plug-in ABI/API version string checked during `module_Open`.
pub const VLC_API_VERSION_STRING: &str = "4.0.6";

/// Default maximum directory recursion depth in `AllocatePluginDir`.
pub const MAX_PLUGIN_DIR_DEPTH: u32 = 5;

/// Environment variable listing additional plug-in search directories.
pub const VLC_PLUGIN_PATH_ENV: &str = "VLC_PLUGIN_PATH";

/// Default library file extension for the current target OS.
#[cfg(target_os = "windows")]
pub const DEFAULT_LIB_EXT: &str = ".dll";
#[cfg(target_os = "macos")]
pub const DEFAULT_LIB_EXT: &str = ".dylib";
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub const DEFAULT_LIB_EXT: &str = ".so";

/// Path separator used in `VLC_PLUGIN_PATH`.
#[cfg(target_os = "windows")]
pub const DEFAULT_PATH_SEP: char = ';';
#[cfg(not(target_os = "windows"))]
pub const DEFAULT_PATH_SEP: char = ':';

/// Bitmask controlling plug-in cache reading, directory scanning, and cache writing
/// (`cache_mode_t` in `src/modules/bank.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CacheMode(u8);

impl CacheMode {
    pub const NONE: Self = Self(0);
    pub const READ_FILE: Self = Self(0x1);
    pub const SCAN_DIR: Self = Self(0x2);
    pub const WRITE_FILE: Self = Self(0x4);

    /// Creates a `CacheMode` from raw bit flags.
    pub const fn from_bits(bits: u8) -> Self {
        Self(bits & 0x7)
    }

    /// Returns the raw bit representation.
    pub const fn bits(self) -> u8 {
        self.0
    }

    /// Returns `true` if all bits in `other` are set.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Returns the bitwise OR of two cache modes.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Returns `self` with all bits from `other` cleared.
    pub const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}

/// Metadata describing an individual VLC module (`module_t` projection for the bank).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcModule {
    /// Module capability string (e.g., `"video output"`, `"audio filter"`, `"core"`).
    pub capability: String,
    /// Priority score used to rank modules sharing a capability (higher = preferred).
    pub score: i32,
    /// Module short name / identifier.
    pub name: String,
    /// Optional shortcuts registered by the module.
    pub shortcuts: Vec<String>,
    /// Whether this module belongs to the built-in core module.
    pub is_core: bool,
}

impl VlcModule {
    /// Creates a new module descriptor.
    pub fn new(
        name: impl Into<String>,
        capability: impl Into<String>,
        score: i32,
    ) -> Self {
        Self {
            capability: capability.into(),
            score,
            name: name.into(),
            shortcuts: Vec::new(),
            is_core: false,
        }
    }
}

/// Comparator equivalent to `vlc_module_cmp`: sorts in descending `score` order.
pub fn vlc_module_cmp(a: &VlcModule, b: &VlcModule) -> std::cmp::Ordering {
    b.score.cmp(&a.score)
}

/// Capability bucket (`vlc_modcap_t`) holding all modules with a given capability name.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcModCap {
    pub name: String,
    pub modv: Vec<Arc<VlcModule>>,
}

impl VlcModCap {
    /// Creates an empty capability bucket.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            modv: Vec::new(),
        }
    }

    /// Sorts modules inside this capability bucket by descending score (`vlc_modcap_sort`).
    pub fn sort(&mut self) {
        self.modv.sort_by(|a, b| vlc_module_cmp(a, b));
    }

    /// Number of modules registered under this capability (`modc`).
    pub fn len(&self) -> usize {
        self.modv.len()
    }

    /// Returns `true` if no modules are registered under this capability.
    pub fn is_empty(&self) -> bool {
        self.modv.is_empty()
    }
}

/// Comparator equivalent to `vlc_modcap_cmp`: lexicographical ordering on capability name.
pub fn vlc_modcap_cmp(a: &VlcModCap, b: &VlcModCap) -> std::cmp::Ordering {
    a.name.cmp(&b.name)
}

/// Descriptor of a statically or dynamically loaded VLC plug-in (`vlc_plugin_t`).
#[derive(Debug)]
pub struct VlcPlugin {
    /// Path relative to the plug-in base directory (`path`).
    pub path: Option<String>,
    /// Full filesystem path (`abspath`), `None` for static/built-in plug-ins.
    pub abspath: Option<String>,
    /// Cached modification timestamp (seconds since epoch).
    pub mtime: i64,
    /// Cached file size in bytes.
    pub size: u64,
    /// Whether the dynamic library handle can be unloaded on `vlc_plugin_Unmap`.
    pub unloadable: bool,
    /// Opaque dynamic library handle (`0` means unmapped).
    pub handle: AtomicUsize,
    /// Modules provided by this plug-in.
    pub modules: Vec<Arc<VlcModule>>,
    /// Entry symbol or static plug-in identifier used when resolving.
    pub entry_symbol: String,
    /// Indicates whether `vlc_plugin_resolve` has completed for this plug-in.
    pub resolved: bool,
}

impl VlcPlugin {
    /// Creates a new static plug-in descriptor.
    pub fn new_static(entry_symbol: impl Into<String>, modules: Vec<VlcModule>) -> Self {
        Self {
            path: None,
            abspath: None,
            mtime: 0,
            size: 0,
            unloadable: false,
            handle: AtomicUsize::new(0),
            modules: modules.into_iter().map(Arc::new).collect(),
            entry_symbol: entry_symbol.into(),
            resolved: true,
        }
    }

    /// Creates a new dynamic plug-in descriptor.
    pub fn new_dynamic(
        abspath: impl Into<String>,
        relpath: Option<String>,
        mtime: i64,
        size: u64,
        modules: Vec<VlcModule>,
    ) -> Self {
        let resolved = !modules.is_empty();
        Self {
            path: relpath,
            abspath: Some(abspath.into()),
            mtime,
            size,
            unloadable: true,
            handle: AtomicUsize::new(0),
            modules: modules.into_iter().map(Arc::new).collect(),
            entry_symbol: "vlc_entry".to_string(),
            resolved,
        }
    }

    /// Returns `true` if this is a statically linked plug-in (`abspath == None`).
    pub fn is_static(&self) -> bool {
        self.abspath.is_none()
    }

    /// Returns the currently loaded dynamic handle value, or `0` if unmapped.
    pub fn handle_value(&self) -> usize {
        self.handle.load(Ordering::Acquire)
    }
}

/// Host abstraction providing config lookups, dynamic library loading, and cache I/O
/// needed by `bank.c` without coupling to unsafe FFI or external crates.
pub trait PluginHost {
    /// Returns a boolean configuration setting (`var_InheritBool`).
    fn inherit_bool(&self, name: &str) -> bool {
        match name {
            "plugins-cache" | "plugins-scan" => true,
            "reset-plugins-cache" => false,
            _ => false,
        }
    }

    /// Resolves the system plug-in directory (`config_GetSysPath(VLC_PKG_LIB_DIR, "plugins")`).
    fn sys_plugins_path(&self) -> Option<String> {
        None
    }

    /// Reads the `VLC_PLUGIN_PATH` environment variable (overrideable in tests).
    fn plugin_path_env(&self) -> Option<String> {
        env::var(VLC_PLUGIN_PATH_ENV).ok()
    }

    /// Target shared-library extension (e.g., `".so"`, `".dll"`, `".dylib"`).
    fn lib_ext(&self) -> &str {
        DEFAULT_LIB_EXT
    }

    /// Path separator for `VLC_PLUGIN_PATH`.
    fn path_sep(&self) -> char {
        DEFAULT_PATH_SEP
    }

    /// Whether OS/2 8.3 DLL naming rules apply (`__OS2__`).
    fn is_os2(&self) -> bool {
        false
    }

    /// Whether Apple `.framework` bundle probing applies (`__APPLE__`).
    fn is_apple(&self) -> bool {
        cfg!(target_os = "macos")
    }

    /// Describes the built-in `core` plug-in (`VLC_MODULE_ENTRY(core)`).
    fn describe_core_plugin(&self) -> Option<VlcPlugin> {
        let mut core_mod = VlcModule::new("core", "core", 0);
        core_mod.is_core = true;
        Some(VlcPlugin::new_static("core", vec![core_mod]))
    }

    /// Returns descriptors for all statically linked plug-ins (`vlc_static_modules`).
    fn static_plugins(&self) -> Vec<VlcPlugin> {
        Vec::new()
    }

    /// Sorts global configuration tables (`config_SortConfig`).
    fn sort_config(&mut self) {}

    /// Unsorts global configuration tables (`config_UnsortConfig`).
    fn unsort_config(&mut self) {}

    /// Loads cached plug-in entries for `base_path` (`vlc_cache_load`).
    fn cache_load(&mut self, _base_path: &str) -> (Vec<VlcPlugin>, Vec<VlcFrame>) {
        (Vec::new(), Vec::new())
    }

    /// Saves discovered plug-in metadata to the cache for `base_path` (`CacheSave`).
    fn cache_save(&mut self, _base_path: &str, _plugins: &[Arc<Mutex<VlcPlugin>>]) {}

    /// Opens a dynamic plug-in file (`vlc_dlopen`), returning a nonzero handle id.
    fn dlopen(&mut self, _path: &str, _fast: bool) -> VlcResult<usize> {
        Err(VlcError::Unsupported(
            "dynamic plug-in loading not configured on host".into(),
        ))
    }

    /// Closes a dynamic plug-in handle (`vlc_dlclose`).
    fn dlclose(&mut self, _handle: usize) {}

    /// Queries the plug-in API version symbol (`vlc_entry_api_version`).
    fn entry_api_version(&mut self, _handle: usize) -> Option<String> {
        None
    }

    /// Checks whether the `vlc_entry` symbol exists on `handle`.
    fn has_entry_symbol(&mut self, _handle: usize, _symbol: &str) -> bool {
        false
    }

    /// Resolves a named symbol address token from a mapped plug-in (`vlc_dlsym`).
    fn lookup_symbol(&mut self, _handle: usize, _name: &str) -> Option<usize> {
        None
    }

    /// Initializes and describes a dynamic plug-in from its open handle (`vlc_plugin_describe`).
    fn describe_dynamic_plugin(&mut self, _handle: usize, _abspath: &str) -> Option<VlcPlugin> {
        None
    }

    /// Completes plug-in callback/config resolution (`vlc_plugin_resolve`).
    fn resolve_plugin(&mut self, _plugin: &mut VlcPlugin, _handle: usize) -> VlcResult<()> {
        Ok(())
    }

    /// Releases a destroyed plug-in (`vlc_plugin_destroy`).
    fn destroy_plugin(&mut self, _plugin: VlcPlugin) {}
}

/// Default filesystem-backed [`PluginHost`] implementation.
#[derive(Debug, Default)]
pub struct DefaultPluginHost {
    pub sys_path: Option<String>,
    pub config_sorted: bool,
    pub log_messages: Vec<String>,
}

impl DefaultPluginHost {
    /// Creates a new `DefaultPluginHost` with an optional system plug-in directory.
    pub fn new(sys_path: Option<String>) -> Self {
        Self {
            sys_path,
            config_sorted: false,
            log_messages: Vec::new(),
        }
    }
}

impl PluginHost for DefaultPluginHost {
    fn sys_plugins_path(&self) -> Option<String> {
        self.sys_path.clone()
    }

    fn sort_config(&mut self) {
        self.config_sorted = true;
    }

    fn unsort_config(&mut self) {
        self.config_sorted = false;
    }
}

/// Staging state corresponding to `module_InitBank` -> `module_LoadPlugins` -> `module_EndBank`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum BankInitStage {
    Uninitialized,
    CoreInitialized,
    PluginsLoaded,
}

/// Internal module bank storage matching the `modules` singleton and `vlc_plugins` list in `bank.c`.
#[derive(Debug, Default)]
struct BankInner {
    caches: Vec<VlcFrame>,
    caps_tree: BTreeMap<String, VlcModCap>,
    plugins: Vec<Arc<Mutex<VlcPlugin>>>,
    count: usize,
    usage: u32,
    stage: BankInitStage,
    log_messages: Vec<String>,
}

impl Default for BankInitStage {
    fn default() -> Self {
        Self::Uninitialized
    }
}

/// Pure-Rust VLC Module Bank (`src/modules/bank.c`).
///
/// Coordinates module registration, capability indexing/sorting, plug-in directory
/// traversal, plug-in cache reconciliation, and thread-safe lazy dynamic mapping.
#[derive(Debug)]
pub struct ModuleBank {
    inner: Mutex<BankInner>,
    map_lock: Mutex<()>,
}

impl Default for ModuleBank {
    fn default() -> Self {
        Self::new()
    }
}

impl ModuleBank {
    /// Creates an empty, uninitialized module bank.
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(BankInner::default()),
            map_lock: Mutex::new(()),
        }
    }

    /// Returns the number of registered modules (`modules.count`).
    pub fn module_count(&self) -> usize {
        self.inner.lock().map(|g| g.count).unwrap_or(0)
    }

    /// Returns the current bank reference count (`modules.usage`).
    pub fn usage_count(&self) -> u32 {
        self.inner.lock().map(|g| g.usage).unwrap_or(0)
    }

    /// Returns the current initialization stage.
    pub fn stage(&self) -> BankInitStage {
        self.inner
            .lock()
            .map(|g| g.stage)
            .unwrap_or(BankInitStage::Uninitialized)
    }

    /// Returns recorded diagnostic/error log messages.
    pub fn logs(&self) -> Vec<String> {
        self.inner
            .lock()
            .map(|g| g.log_messages.clone())
            .unwrap_or_default()
    }

    /// Adds a single module to the capability index (`vlc_module_store`).
    fn store_module_locked(inner: &mut BankInner, module: Arc<VlcModule>) {
        let cap = inner
            .caps_tree
            .entry(module.capability.clone())
            .or_insert_with(|| VlcModCap::new(module.capability.clone()));
        cap.modv.push(module);
    }

    /// Adds a plug-in and all of its modules to the bank (`vlc_plugin_store`).
    fn store_plugin_locked(inner: &mut BankInner, plugin: VlcPlugin) -> Arc<Mutex<VlcPlugin>> {
        let mods = plugin.modules.clone();
        inner.count += mods.len();
        let plugin_arc = Arc::new(Mutex::new(plugin));
        // Mirror `lib->next = vlc_plugins; vlc_plugins = lib;` (prepend order).
        inner.plugins.insert(0, Arc::clone(&plugin_arc));
        for m in mods {
            Self::store_module_locked(inner, m);
        }
        plugin_arc
    }

    /// Registers a statically linked plug-in (`module_InitStatic`).
    pub fn init_static_plugin(mut plugin: VlcPlugin) -> VlcPlugin {
        plugin.handle.store(0, Ordering::Release);
        plugin.unloadable = false;
        plugin
    }

    /// Initializes the module bank and loads the core module (`module_InitBank`).
    ///
    /// On first initialization (`usage == 0`), registers the built-in `core` module
    /// and sorts configuration options. Increments `usage`.
    pub fn module_init_bank<H: PluginHost>(&self, host: &mut H) {
        let mut inner = self.inner.lock().expect("module bank mutex poisoned");
        if inner.usage == 0 {
            if let Some(core_plugin) = host.describe_core_plugin() {
                let initialized = Self::init_static_plugin(core_plugin);
                Self::store_plugin_locked(&mut inner, initialized);
            }
            host.sort_config();
            inner.stage = BankInitStage::CoreInitialized;
        }
        inner.usage += 1;
    }

    /// Loads module descriptions for all static and dynamic plug-ins (`module_LoadPlugins`).
    ///
    /// When `usage == 1`, initializes `vlc_static_modules`, scans dynamic plug-in paths
    /// according to `plugins-cache`, `plugins-scan`, and `reset-plugins-cache`, re-sorts
    /// configuration, and sorts every capability bucket by descending module score.
    pub fn module_load_plugins<H: PluginHost>(&self, host: &mut H) {
        let should_load = {
            let inner = self.inner.lock().expect("module bank mutex poisoned");
            inner.usage == 1 && inner.stage != BankInitStage::PluginsLoaded
        };

        if should_load {
            self.init_static_modules(host);
            {
                let mut inner = self.inner.lock().expect("module bank mutex poisoned");
                inner
                    .log_messages
                    .push("searching plug-in modules".to_string());
            }
            self.allocate_all_plugins(host);
            host.unsort_config();
            host.sort_config();

            let mut inner = self.inner.lock().expect("module bank mutex poisoned");
            for cap in inner.caps_tree.values_mut() {
                cap.sort();
            }
            inner.stage = BankInitStage::PluginsLoaded;
            let count = inner.count;
            inner
                .log_messages
                .push(format!("plug-ins loaded: {count} modules"));
        } else {
            let mut inner = self.inner.lock().expect("module bank mutex poisoned");
            let count = inner.count;
            inner
                .log_messages
                .push(format!("plug-ins loaded: {count} modules"));
        }
    }

    /// Unloads all unused plug-ins and empties the module bank when `usage` drops to 0
    /// (`module_EndBank`).
    ///
    /// `plugins_loaded` matches `b_plugins` in `bank.c`, indicating whether
    /// `module_LoadPlugins` completed before tearing down.
    pub fn module_end_bank<H: PluginHost>(&self, host: &mut H, plugins_loaded: bool) {
        let (libs, caches) = {
            let mut inner = self.inner.lock().expect("module bank mutex poisoned");
            if !plugins_loaded {
                debug_assert!(
                    inner.stage == BankInitStage::CoreInitialized
                        || inner.stage == BankInitStage::Uninitialized
                );
            }
            assert!(inner.usage > 0, "module_EndBank called with usage == 0");
            inner.usage -= 1;
            if inner.usage == 0 {
                host.unsort_config();
                let libs = std::mem::take(&mut inner.plugins);
                let caches = std::mem::take(&mut inner.caches);
                inner.caps_tree.clear();
                inner.count = 0;
                inner.stage = BankInitStage::Uninitialized;
                (libs, caches)
            } else {
                (Vec::new(), Vec::new())
            }
        };

        for lib_arc in libs {
            if let Ok(mut lib) = lib_arc.lock() {
                Self::plugin_unmap_locked(host, &mut lib);
            }
            if let Ok(lib) = Arc::try_unwrap(lib_arc)
                && let Ok(plugin) = lib.into_inner()
            {
                host.destroy_plugin(plugin);
            }
        }
        drop(caches);
    }

    /// Registers all statically linked plug-ins (`module_InitStaticModules`).
    pub fn init_static_modules<H: PluginHost>(&self, host: &mut H) {
        let statics = host.static_plugins();
        if statics.is_empty() {
            return;
        }
        let mut inner = self.inner.lock().expect("module bank mutex poisoned");
        for plugin in statics {
            let initialized = Self::init_static_plugin(plugin);
            Self::store_plugin_locked(&mut inner, initialized);
        }
    }

    /// Opens a dynamic plug-in and verifies its ABI version (`module_Open`).
    pub fn module_open<H: PluginHost>(
        host: &mut H,
        path: &str,
        fast: bool,
    ) -> VlcResult<usize> {
        let handle = host.dlopen(path, fast)?;
        if handle == 0 {
            return Err(VlcError::Generic(format!(
                "cannot load plug-in {path}: null handle"
            )));
        }

        let Some(version) = host.entry_api_version(handle) else {
            host.dlclose(handle);
            return Err(VlcError::Generic(format!(
                "cannot load plug-in {path}: unknown version or not a plug-in"
            )));
        };

        if version != VLC_API_VERSION_STRING {
            host.dlclose(handle);
            return Err(VlcError::Unsupported(format!(
                "cannot load plug-in {path}: unsupported version {version}"
            )));
        }

        Ok(handle)
    }

    /// Loads a dynamically linked plug-in into memory and describes its modules
    /// (`module_InitDynamic`).
    pub fn module_init_dynamic<H: PluginHost>(
        host: &mut H,
        path: &str,
        fast: bool,
    ) -> VlcResult<VlcPlugin> {
        let handle = Self::module_open(host, path, fast)?;
        if !host.has_entry_symbol(handle, "vlc_entry") {
            host.dlclose(handle);
            return Err(VlcError::NotFound(format!(
                "cannot find plug-in entry point in {path}"
            )));
        }

        let Some(plugin) = host.describe_dynamic_plugin(handle, path) else {
            host.dlclose(handle);
            return Err(VlcError::Generic(format!(
                "cannot initialize plug-in {path}"
            )));
        };

        plugin.handle.store(handle, Ordering::Release);
        Ok(plugin)
    }

    /// Ensures that a dynamic plug-in is mapped and resolved (`vlc_plugin_Map`).
    ///
    /// Thread-safe (fast atomic acquire check before acquiring `map_lock` to resolve).
    pub fn vlc_plugin_map<H: PluginHost>(
        &self,
        host: &mut H,
        plugin_arc: &Arc<Mutex<VlcPlugin>>,
    ) -> VlcResult<()> {
        let abspath = {
            let plugin = plugin_arc.lock().expect("plugin mutex poisoned");
            if plugin.abspath.is_none() {
                return Ok(());
            }
            if plugin.handle.load(Ordering::Acquire) != 0 {
                return Ok(());
            }
            plugin
                .abspath
                .clone()
                .ok_or_else(|| VlcError::InvalidArg("missing plugin abspath".into()))?
        };

        let handle = Self::module_open(host, &abspath, false)?;
        if !host.has_entry_symbol(handle, "vlc_entry") {
            host.dlclose(handle);
            return Err(VlcError::NotFound(format!(
                "cannot find plug-in entry point in {abspath}"
            )));
        }

        let _guard = self.map_lock.lock().expect("map_lock poisoned");
        let mut plugin = plugin_arc.lock().expect("plugin mutex poisoned");
        if plugin.handle.load(Ordering::Relaxed) == 0 {
            if let Err(err) = host.resolve_plugin(&mut plugin, handle) {
                host.dlclose(handle);
                return Err(err);
            }
            plugin.resolved = true;
            plugin.handle.store(handle, Ordering::Release);
        } else {
            // Another thread won the race to load the plug-in.
            host.dlclose(handle);
        }
        Ok(())
    }

    /// Unmaps an unloadable dynamic plug-in (`vlc_plugin_Unmap`).
    pub fn vlc_plugin_unmap<H: PluginHost>(host: &mut H, plugin_arc: &Arc<Mutex<VlcPlugin>>) {
        let mut plugin = plugin_arc.lock().expect("plugin mutex poisoned");
        Self::plugin_unmap_locked(host, &mut plugin);
    }

    fn plugin_unmap_locked<H: PluginHost>(host: &mut H, plugin: &mut VlcPlugin) {
        if !plugin.unloadable {
            return;
        }
        let handle = plugin.handle.swap(0, Ordering::Acquire);
        if handle != 0 {
            host.dlclose(handle);
        }
    }

    /// Maps the plug-in if needed and resolves `name` (`vlc_plugin_Symbol`).
    pub fn vlc_plugin_symbol<H: PluginHost>(
        &self,
        host: &mut H,
        plugin_arc: &Arc<Mutex<VlcPlugin>>,
        name: &str,
    ) -> Option<usize> {
        {
            let plugin = plugin_arc.lock().expect("plugin mutex poisoned");
            plugin.abspath.as_ref()?;
        }
        if self.vlc_plugin_map(host, plugin_arc).is_err() {
            return None;
        }
        let handle = {
            let plugin = plugin_arc.lock().expect("plugin mutex poisoned");
            plugin.handle.load(Ordering::Relaxed)
        };
        if handle == 0 {
            return None;
        }
        host.lookup_symbol(handle, name)
    }

    /// Computes effective cache mode flags from configuration (`AllocateAllPlugins`).
    pub fn compute_cache_mode<H: PluginHost>(host: &H) -> CacheMode {
        let mut mode = CacheMode::NONE;
        if host.inherit_bool("plugins-cache") {
            mode = mode.union(CacheMode::READ_FILE);
        }
        if host.inherit_bool("plugins-scan") {
            mode = mode.union(CacheMode::SCAN_DIR);
        }
        if host.inherit_bool("reset-plugins-cache") {
            mode = mode
                .union(CacheMode::WRITE_FILE)
                .without(CacheMode::READ_FILE);
        }
        mode
    }

    /// Enumerates all dynamic plug-ins from the system directory and `VLC_PLUGIN_PATH`
    /// (`AllocateAllPlugins`).
    pub fn allocate_all_plugins<H: PluginHost>(&self, host: &mut H) {
        let mode = Self::compute_cache_mode(host);

        if let Some(sys_path) = host.sys_plugins_path() {
            self.allocate_plugin_path(host, &sys_path, mode);
        }

        if let Some(paths_env) = host.plugin_path_env() {
            let sep = host.path_sep();
            for raw_path in paths_env.split(sep).filter(|s| !s.is_empty()) {
                let resolved = fs::canonicalize(raw_path)
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_else(|_| raw_path.to_string());
                self.allocate_plugin_path(host, &resolved, mode);
            }
        }
    }

    /// Scans a single base plug-in path with cache lookup/save (`AllocatePluginPath`).
    pub fn allocate_plugin_path<H: PluginHost>(
        &self,
        host: &mut H,
        base_path: &str,
        mode: CacheMode,
    ) {
        let mut cache_entries = if mode.contains(CacheMode::READ_FILE) {
            let (entries, frames) = host.cache_load(base_path);
            if !frames.is_empty() {
                let mut inner = self.inner.lock().expect("module bank mutex poisoned");
                inner.caches.extend(frames);
            }
            entries
        } else {
            let mut inner = self.inner.lock().expect("module bank mutex poisoned");
            inner
                .log_messages
                .push("ignoring plugins cache file".to_string());
            Vec::new()
        };

        let mut to_save: Vec<Arc<Mutex<VlcPlugin>>> = Vec::new();

        if mode.contains(CacheMode::SCAN_DIR) {
            {
                let mut inner = self.inner.lock().expect("module bank mutex poisoned");
                inner
                    .log_messages
                    .push(format!("recursively browsing `{base_path}'"));
            }
            self.allocate_plugin_dir(
                host,
                base_path,
                mode,
                &mut cache_entries,
                &mut to_save,
                MAX_PLUGIN_DIR_DEPTH,
                Path::new(base_path),
                None,
            );
        }

        // Deal with unmatched cache entries from cache file.
        let mut inner = self.inner.lock().expect("module bank mutex poisoned");
        for plugin in cache_entries.drain(..) {
            if mode.contains(CacheMode::SCAN_DIR) {
                host.destroy_plugin(plugin);
            } else {
                Self::store_plugin_locked(&mut inner, plugin);
            }
        }
        drop(inner);

        if mode.contains(CacheMode::WRITE_FILE) {
            host.cache_save(base_path, &to_save);
        }
    }

    /// Recursively browses `absdir` up to `maxdepth` levels for plug-in files (`AllocatePluginDir`).
    #[allow(clippy::too_many_arguments)]
    fn allocate_plugin_dir<H: PluginHost>(
        &self,
        host: &mut H,
        base: &str,
        mode: CacheMode,
        cache: &mut Vec<VlcPlugin>,
        to_save: &mut Vec<Arc<Mutex<VlcPlugin>>>,
        maxdepth: u32,
        absdir: &Path,
        reldir: Option<&str>,
    ) {
        if maxdepth == 0 {
            return;
        }
        let next_depth = maxdepth - 1;

        let Ok(entries) = fs::read_dir(absdir) else {
            return;
        };

        let mut sorted_names: Vec<String> = entries
            .filter_map(|e| e.ok())
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|name| name != "." && name != "..")
            .collect();
        sorted_names.sort();

        for file in sorted_names {
            let relpath = match reldir {
                Some(rel) => format!("{rel}{}{file}", std::path::MAIN_SEPARATOR),
                None => file.clone(),
            };
            let abspath = PathBuf::from(base).join(&relpath);

            let Ok(meta) = fs::metadata(&abspath) else {
                continue;
            };

            if meta.is_file() {
                if is_plugin_filename(&file, host.lib_ext(), host.is_os2()) {
                    let (mtime, size) = file_mtime_and_size(&meta);
                    let _ = self.allocate_plugin_file(
                        host,
                        mode,
                        cache,
                        to_save,
                        &abspath.to_string_lossy(),
                        &relpath,
                        mtime,
                        size,
                    );
                }
            } else if meta.is_dir() {
                if host.is_apple() && file.len() > ".framework".len() && file.ends_with(".framework")
                {
                    let _ = self.allocate_plugin_framework(
                        host,
                        mode,
                        cache,
                        to_save,
                        &file,
                        &relpath,
                        &abspath,
                    );
                    continue;
                }
                self.allocate_plugin_dir(
                    host,
                    base,
                    mode,
                    cache,
                    to_save,
                    next_depth,
                    &abspath,
                    Some(&relpath),
                );
            }
        }
    }

    /// Apple `.framework` bundle plug-in lookup (`AllocatePluginFramework`).
    #[allow(clippy::too_many_arguments)]
    fn allocate_plugin_framework<H: PluginHost>(
        &self,
        host: &mut H,
        mode: CacheMode,
        cache: &mut Vec<VlcPlugin>,
        to_save: &mut Vec<Arc<Mutex<VlcPlugin>>>,
        file: &str,
        relpath: &str,
        abspath: &Path,
    ) -> VlcResult<()> {
        let Some(inner_name) = parse_apple_framework_plugin_name(file) else {
            return Err(VlcError::Generic(
                "framework does not match *_plugin.framework convention".into(),
            ));
        };

        let fw_abspath = abspath.join(inner_name);
        let meta = fs::metadata(&fw_abspath)
            .map_err(|e| VlcError::Io(format!("stat failed: {e}")))?;
        if !meta.is_file() {
            return Err(VlcError::NotFound(format!(
                "{} is not a regular file",
                fw_abspath.display()
            )));
        }

        let fw_relpath = format!("{relpath}{}{inner_name}", std::path::MAIN_SEPARATOR);
        let (mtime, size) = file_mtime_and_size(&meta);
        self.allocate_plugin_file(
            host,
            mode,
            cache,
            to_save,
            &fw_abspath.to_string_lossy(),
            &fw_relpath,
            mtime,
            size,
        )
    }

    /// Scans or validates a single plug-in file against the cache (`AllocatePluginFile`).
    #[allow(clippy::too_many_arguments)]
    pub fn allocate_plugin_file<H: PluginHost>(
        &self,
        host: &mut H,
        mode: CacheMode,
        cache: &mut Vec<VlcPlugin>,
        to_save: &mut Vec<Arc<Mutex<VlcPlugin>>>,
        abspath: &str,
        relpath: &str,
        mtime: i64,
        size: u64,
    ) -> VlcResult<()> {
        let mut plugin: Option<VlcPlugin> = None;

        if mode.contains(CacheMode::READ_FILE)
            && let Some(idx) = cache
                .iter()
                .position(|p| p.path.as_deref() == Some(relpath))
        {
            let cached = cache.remove(idx);
            if cached.mtime != mtime || cached.size != size {
                let stale_path = cached
                    .abspath
                    .clone()
                    .unwrap_or_else(|| relpath.to_string());
                {
                    let mut inner = self.inner.lock().expect("module bank mutex poisoned");
                    inner
                        .log_messages
                        .push(format!("stale plugins cache: modified {stale_path}"));
                }
                host.destroy_plugin(cached);
            } else {
                plugin = Some(cached);
            }
        }

        let plugin = match plugin {
            Some(p) => p,
            None => {
                let mut loaded = Self::module_init_dynamic(host, abspath, true)?;
                loaded.path = Some(relpath.to_string());
                loaded.abspath = Some(abspath.to_string());
                loaded.mtime = mtime;
                loaded.size = size;
                loaded
            }
        };

        let mut inner = self.inner.lock().expect("module bank mutex poisoned");
        let stored = Self::store_plugin_locked(&mut inner, plugin);
        drop(inner);

        if mode.contains(CacheMode::WRITE_FILE) {
            to_save.push(stored);
        }

        Ok(())
    }

    /// Returns a list of all registered modules across all plug-ins (`module_list_get`).
    pub fn module_list_get(&self) -> Vec<Arc<VlcModule>> {
        let inner = self.inner.lock().expect("module bank mutex poisoned");
        if inner.count == 0 {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(inner.count);
        for plugin_arc in &inner.plugins {
            if let Ok(plugin) = plugin_arc.lock() {
                out.extend(plugin.modules.iter().cloned());
            }
        }
        out
    }

    /// Returns the modules registered under capability `name`, sorted by descending score
    /// (`module_list_cap`).
    pub fn module_list_cap(&self, name: &str) -> Vec<Arc<VlcModule>> {
        let inner = self.inner.lock().expect("module bank mutex poisoned");
        inner
            .caps_tree
            .get(name)
            .map(|cap| cap.modv.clone())
            .unwrap_or_default()
    }
}

/// Checks whether a filename matches VLC's plug-in naming convention (`lib*_plugin<LIBEXT>`
/// on standard platforms, or `*<LIBEXT>` on OS/2).
pub fn is_plugin_filename(file: &str, lib_ext: &str, is_os2: bool) -> bool {
    if is_os2 {
        return file.len() > lib_ext.len()
            && file
                .get(file.len() - lib_ext.len()..)
                .is_some_and(|tail| tail.eq_ignore_ascii_case(lib_ext));
    }

    let prefix = "lib";
    let suffix_len = "_plugin".len() + lib_ext.len();
    file.len() > suffix_len
        && file.starts_with(prefix)
        && file.ends_with(lib_ext)
        && file[..file.len() - lib_ext.len()].ends_with("_plugin")
}

/// Extracts the inner library name from an Apple `*_plugin.framework` bundle name.
///
/// Mirrors `AllocatePluginFramework` in `src/modules/bank.c`.
pub fn parse_apple_framework_plugin_name(dir_name: &str) -> Option<&str> {
    const FW_PLUGIN_SUFFIX: &str = "_plugin.framework";
    const FW_EXT: &str = ".framework";
    if dir_name.len() < FW_PLUGIN_SUFFIX.len() || !dir_name.ends_with(FW_PLUGIN_SUFFIX) {
        return None;
    }
    Some(&dir_name[..dir_name.len() - FW_EXT.len()])
}

/// Extracts `(mtime_secs, size_bytes)` from filesystem metadata.
fn file_mtime_and_size(meta: &fs::Metadata) -> (i64, u64) {
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    (mtime, meta.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct MockPluginHost {
        sys_dir: Option<String>,
        env_paths: Option<String>,
        plugins_cache: bool,
        plugins_scan: bool,
        reset_cache: bool,
        statics: Vec<VlcPlugin>,
        cached_entries: HashMap<String, Vec<VlcPlugin>>,
        saved_caches: Vec<(String, usize)>,
        dl_files: HashMap<String, (String, Vec<VlcModule>)>,
        open_handles: HashMap<usize, String>,
        next_handle: usize,
        closed_handles: Vec<usize>,
        resolved_count: usize,
        config_sorted: bool,
    }

    impl MockPluginHost {
        fn new() -> Self {
            Self {
                sys_dir: None,
                env_paths: None,
                plugins_cache: true,
                plugins_scan: true,
                reset_cache: false,
                statics: Vec::new(),
                cached_entries: HashMap::new(),
                saved_caches: Vec::new(),
                dl_files: HashMap::new(),
                open_handles: HashMap::new(),
                next_handle: 100,
                closed_handles: Vec::new(),
                resolved_count: 0,
                config_sorted: false,
            }
        }
    }

    impl PluginHost for MockPluginHost {
        fn inherit_bool(&self, name: &str) -> bool {
            match name {
                "plugins-cache" => self.plugins_cache,
                "plugins-scan" => self.plugins_scan,
                "reset-plugins-cache" => self.reset_cache,
                _ => false,
            }
        }

        fn sys_plugins_path(&self) -> Option<String> {
            self.sys_dir.clone()
        }

        fn plugin_path_env(&self) -> Option<String> {
            self.env_paths.clone()
        }

        fn static_plugins(&self) -> Vec<VlcPlugin> {
            self.statics
                .iter()
                .map(|p| {
                    VlcPlugin::new_static(
                        p.entry_symbol.clone(),
                        p.modules.iter().map(|m| (**m).clone()).collect(),
                    )
                })
                .collect()
        }

        fn sort_config(&mut self) {
            self.config_sorted = true;
        }

        fn unsort_config(&mut self) {
            self.config_sorted = false;
        }

        fn cache_load(&mut self, base_path: &str) -> (Vec<VlcPlugin>, Vec<VlcFrame>) {
            let entries = self.cached_entries.remove(base_path).unwrap_or_default();
            (entries, vec![VlcFrame::new(vec![1, 2, 3, 4])])
        }

        fn cache_save(&mut self, base_path: &str, plugins: &[Arc<Mutex<VlcPlugin>>]) {
            self.saved_caches.push((base_path.to_string(), plugins.len()));
        }

        fn dlopen(&mut self, path: &str, _fast: bool) -> VlcResult<usize> {
            if self.dl_files.contains_key(path) {
                let h = self.next_handle;
                self.next_handle += 1;
                self.open_handles.insert(h, path.to_string());
                Ok(h)
            } else {
                Err(VlcError::NotFound(format!("missing {path}")))
            }
        }

        fn dlclose(&mut self, handle: usize) {
            self.open_handles.remove(&handle);
            self.closed_handles.push(handle);
        }

        fn entry_api_version(&mut self, handle: usize) -> Option<String> {
            let path = self.open_handles.get(&handle)?;
            self.dl_files.get(path).map(|(v, _)| v.clone())
        }

        fn has_entry_symbol(&mut self, _handle: usize, symbol: &str) -> bool {
            symbol == "vlc_entry"
        }

        fn lookup_symbol(&mut self, _handle: usize, name: &str) -> Option<usize> {
            if name == "custom_sym" {
                Some(0xDEAD_BEEF)
            } else {
                None
            }
        }

        fn describe_dynamic_plugin(&mut self, _handle: usize, abspath: &str) -> Option<VlcPlugin> {
            let (_, mods) = self.dl_files.get(abspath)?;
            Some(VlcPlugin::new_dynamic(abspath, None, 0, 0, mods.clone()))
        }

        fn resolve_plugin(&mut self, _plugin: &mut VlcPlugin, _handle: usize) -> VlcResult<()> {
            self.resolved_count += 1;
            Ok(())
        }
    }

    #[test]
    fn test_bank_lifecycle_and_capability_sorting() {
        let bank = ModuleBank::new();
        let mut host = MockPluginHost::new();
        host.statics.push(VlcPlugin::new_static(
            "static_vout",
            vec![
                VlcModule::new("gl_low", "vout", 50),
                VlcModule::new("vulkan_hi", "vout", 300),
                VlcModule::new("direct_mid", "vout", 150),
            ],
        ));

        bank.module_init_bank(&mut host);
        assert_eq!(bank.usage_count(), 1);
        assert_eq!(bank.stage(), BankInitStage::CoreInitialized);
        assert!(host.config_sorted);

        // Second init increments usage without re-initializing.
        bank.module_init_bank(&mut host);
        assert_eq!(bank.usage_count(), 2);

        // End one reference; bank stays active.
        bank.module_end_bank(&mut host, false);
        assert_eq!(bank.usage_count(), 1);

        bank.module_load_plugins(&mut host);
        assert_eq!(bank.stage(), BankInitStage::PluginsLoaded);
        assert_eq!(bank.module_count(), 4); // 1 core + 3 vout

        let vouts = bank.module_list_cap("vout");
        let names: Vec<&str> = vouts.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, vec!["vulkan_hi", "direct_mid", "gl_low"]);
        assert_eq!(bank.module_list_get().len(), 4);

        bank.module_end_bank(&mut host, true);
        assert_eq!(bank.usage_count(), 0);
        assert_eq!(bank.module_count(), 0);
        assert_eq!(bank.stage(), BankInitStage::Uninitialized);
    }

    #[test]
    fn test_plugin_filename_and_apple_framework_matching() {
        assert!(is_plugin_filename("libdummy_plugin.so", ".so", false));
        assert!(is_plugin_filename("libx264_plugin.dll", ".dll", false));
        assert!(!is_plugin_filename("dummy_plugin.so", ".so", false));
        assert!(!is_plugin_filename("libdummy.so", ".so", false));
        assert!(is_plugin_filename("lib_plugin.so", ".so", false));
        assert!(!is_plugin_filename("_plugin.so", ".so", false));
        assert!(is_plugin_filename("MOD123.DLL", ".dll", true));

        assert_eq!(
            parse_apple_framework_plugin_name("libvout_macosx_plugin.framework"),
            Some("libvout_macosx_plugin")
        );
        assert_eq!(
            parse_apple_framework_plugin_name("CoreVideo.framework"),
            None
        );
    }

    #[test]
    fn test_cache_mode_and_stale_cache_reconciliation() {
        let bank = ModuleBank::new();
        let mut host = MockPluginHost::new();
        host.plugins_cache = true;
        host.plugins_scan = false;
        host.reset_cache = true;
        let mode = ModuleBank::compute_cache_mode(&host);
        assert!(!mode.contains(CacheMode::READ_FILE));
        assert!(mode.contains(CacheMode::WRITE_FILE));

        // Simulate stale cache hit vs fresh cache hit.
        let stale = VlcPlugin::new_dynamic(
            "/plugins/libstale_plugin.so",
            Some("libstale_plugin.so".into()),
            100,
            200,
            vec![VlcModule::new("old_mod", "demux", 10)],
        );
        let fresh = VlcPlugin::new_dynamic(
            "/plugins/libfresh_plugin.so",
            Some("libfresh_plugin.so".into()),
            500,
            1024,
            vec![VlcModule::new("fresh_mod", "demux", 42)],
        );

        host.dl_files.insert(
            "/plugins/libstale_plugin.so".into(),
            (
                VLC_API_VERSION_STRING.into(),
                vec![VlcModule::new("reloaded_mod", "demux", 99)],
            ),
        );

        let mut cache = vec![stale, fresh];
        let mut to_save = Vec::new();

        // Fresh entry uses cached metadata without dlopen.
        bank.allocate_plugin_file(
            &mut host,
            CacheMode::READ_FILE.union(CacheMode::WRITE_FILE),
            &mut cache,
            &mut to_save,
            "/plugins/libfresh_plugin.so",
            "libfresh_plugin.so",
            500,
            1024,
        )
        .unwrap();

        // Stale entry (mtime changed) triggers reload via module_InitDynamic.
        bank.allocate_plugin_file(
            &mut host,
            CacheMode::READ_FILE.union(CacheMode::WRITE_FILE),
            &mut cache,
            &mut to_save,
            "/plugins/libstale_plugin.so",
            "libstale_plugin.so",
            101,
            200,
        )
        .unwrap();

        assert_eq!(to_save.len(), 2);
        let demuxers = bank.module_list_cap("demux");
        let mod_names: Vec<&str> = demuxers.iter().map(|m| m.name.as_str()).collect();
        assert!(mod_names.contains(&"fresh_mod"));
        assert!(mod_names.contains(&"reloaded_mod"));
        assert!(!mod_names.contains(&"old_mod"));
    }

    #[test]
    fn test_dynamic_plugin_map_symbol_and_unmap() {
        let bank = ModuleBank::new();
        let mut host = MockPluginHost::new();
        host.dl_files.insert(
            "/plugins/libcodec_plugin.so".into(),
            (
                VLC_API_VERSION_STRING.into(),
                vec![VlcModule::new("codec_a", "video decoder", 200)],
            ),
        );

        let plugin = Arc::new(Mutex::new(VlcPlugin::new_dynamic(
            "/plugins/libcodec_plugin.so",
            Some("libcodec_plugin.so".into()),
            1,
            2,
            vec![VlcModule::new("codec_a", "video decoder", 200)],
        )));

        assert!(bank.vlc_plugin_map(&mut host, &plugin).is_ok());
        assert_ne!(plugin.lock().unwrap().handle_value(), 0);
        assert_eq!(host.resolved_count, 1);

        // Mapping again hits fast path without re-resolving.
        assert!(bank.vlc_plugin_map(&mut host, &plugin).is_ok());
        assert_eq!(host.resolved_count, 1);

        assert_eq!(
            bank.vlc_plugin_symbol(&mut host, &plugin, "custom_sym"),
            Some(0xDEAD_BEEF)
        );
        assert_eq!(
            bank.vlc_plugin_symbol(&mut host, &plugin, "missing_sym"),
            None
        );

        ModuleBank::vlc_plugin_unmap(&mut host, &plugin);
        assert_eq!(plugin.lock().unwrap().handle_value(), 0);
        assert_eq!(host.closed_handles.len(), 1);
    }
}
