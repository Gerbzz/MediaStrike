//! Pure-Rust port of `videolan/vlc` `src/config/core.c` — modules configuration management.
//!
//! Upstream source: `src/config/core.c` (along with configuration item types and
//! structures from `include/vlc_configuration.h`, `include/vlc_plugin.h`,
//! `include/vlc_variables.h`, `src/config/configuration.h`, and
//! `src/modules/modules.h`).
//!
//! Copyright (C) 2001-2007 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::cmp::Ordering as CmpOrdering;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, RwLock};
use std::thread::{self, ThreadId};

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Configuration item & variable type constants (from vlc_plugin.h / vlc_variables.h)
// ---------------------------------------------------------------------------

/// Configuration hint: start of new category.
pub const CONFIG_HINT_CATEGORY: u8 = 0x02;
/// Configuration hint: set subcategory.
pub const CONFIG_SUBCATEGORY: u8 = 0x07;
/// Configuration hint: start of new section.
pub const CONFIG_SECTION: u8 = 0x08;

/// Float configuration option.
pub const CONFIG_ITEM_FLOAT: u8 = 1 << 5;
/// Integer configuration option.
pub const CONFIG_ITEM_INTEGER: u8 = 2 << 5;
/// RGB color integer configuration option.
pub const CONFIG_ITEM_RGB: u8 = CONFIG_ITEM_INTEGER | 0x01;
/// Boolean configuration option.
pub const CONFIG_ITEM_BOOL: u8 = 3 << 5;
/// String configuration option.
pub const CONFIG_ITEM_STRING: u8 = 4 << 5;
/// Password string configuration option.
pub const CONFIG_ITEM_PASSWORD: u8 = CONFIG_ITEM_STRING | 0x01;
/// Hot key string configuration option.
pub const CONFIG_ITEM_KEY: u8 = CONFIG_ITEM_STRING | 0x02;
/// Module selection string configuration option.
pub const CONFIG_ITEM_MODULE: u8 = CONFIG_ITEM_STRING | 0x04;
/// Module category selection string configuration option.
pub const CONFIG_ITEM_MODULE_CAT: u8 = CONFIG_ITEM_STRING | 0x05;
/// Module list string configuration option.
pub const CONFIG_ITEM_MODULE_LIST: u8 = CONFIG_ITEM_STRING | 0x06;
/// Module list category string configuration option.
pub const CONFIG_ITEM_MODULE_LIST_CAT: u8 = CONFIG_ITEM_STRING | 0x07;
/// Read file path string configuration option.
pub const CONFIG_ITEM_LOADFILE: u8 = CONFIG_ITEM_STRING | 0x0C;
/// Save file path string configuration option.
pub const CONFIG_ITEM_SAVEFILE: u8 = CONFIG_ITEM_STRING | 0x0D;
/// Directory path string configuration option.
pub const CONFIG_ITEM_DIRECTORY: u8 = CONFIG_ITEM_STRING | 0x0E;
/// Font name string configuration option.
pub const CONFIG_ITEM_FONT: u8 = CONFIG_ITEM_STRING | 0x0F;

/// VLC variable type: void (`VLC_VAR_VOID`).
pub const VLC_VAR_VOID: i32 = 0x0010;
/// VLC variable type: boolean (`VLC_VAR_BOOL`).
pub const VLC_VAR_BOOL: i32 = 0x0020;
/// VLC variable type: integer (`VLC_VAR_INTEGER`).
pub const VLC_VAR_INTEGER: i32 = 0x0030;
/// VLC variable type: string (`VLC_VAR_STRING`).
pub const VLC_VAR_STRING: i32 = 0x0040;
/// VLC variable type: float (`VLC_VAR_FLOAT`).
pub const VLC_VAR_FLOAT: i32 = 0x0050;

/// Reduces a specific configuration item type to its type class (`CONFIG_CLASS`).
#[inline]
pub const fn config_class(item_type: u8) -> u8 {
    item_type & !0x1F
}

/// Returns `true` if `item_type` is a real configuration option rather than a hint (`CONFIG_ITEM`).
#[inline]
pub const fn config_item(item_type: u8) -> bool {
    (item_type & !0x0F) != 0
}

/// Returns `true` if `item_type` is a string-class configuration option (`IsConfigStringType`).
#[inline]
pub const fn is_config_string_type(item_type: u8) -> bool {
    (item_type & CONFIG_ITEM_STRING) != 0
}

/// Returns `true` if `item_type` is an integer or boolean configuration option (`IsConfigIntegerType`).
#[inline]
pub const fn is_config_integer_type(item_type: u8) -> bool {
    (item_type & CONFIG_ITEM_INTEGER) != 0
}

/// Returns `true` if `item_type` is a float configuration option (`IsConfigFloatType`).
#[inline]
pub const fn is_config_float_type(item_type: u8) -> bool {
    item_type == CONFIG_ITEM_FLOAT
}

// ---------------------------------------------------------------------------
// Core configuration types (`module_value_t`, `module_config_t`, `vlc_param`, `vlc_plugin_t`)
// ---------------------------------------------------------------------------

/// Typed configuration value (`module_value_t`).
#[derive(Debug, Clone, PartialEq)]
pub enum ModuleValue {
    Int(i64),
    Float(f32),
    String(Option<String>),
}

impl ModuleValue {
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Self::Int(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_float(&self) -> Option<f32> {
        match self {
            Self::Float(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => s.as_deref(),
            _ => None,
        }
    }
}

/// Static choice list for an integer or string configuration item.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ConfigList {
    #[default]
    None,
    Int(Vec<i64>),
    String(Vec<Option<String>>),
}

impl ConfigList {
    pub fn len(&self) -> usize {
        match self {
            Self::None => 0,
            Self::Int(v) => v.len(),
            Self::String(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Internal representation of a configuration item (`struct module_config_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleConfig {
    pub i_type: u8,
    pub psz_type: Option<String>,
    pub psz_name: String,
    pub psz_text: Option<String>,
    pub psz_longtext: Option<String>,

    pub value: ModuleValue,
    pub orig: ModuleValue,
    pub min: ModuleValue,
    pub max: ModuleValue,

    pub list: ConfigList,
    pub list_text: Vec<Option<String>>,
}

impl ModuleConfig {
    /// Creates an integer (or boolean/RGB) configuration item with default bounds.
    pub fn new_int(
        name: impl Into<String>,
        item_type: u8,
        default_val: i64,
        min_val: i64,
        max_val: i64,
    ) -> Self {
        Self {
            i_type: item_type,
            psz_type: None,
            psz_name: name.into(),
            psz_text: None,
            psz_longtext: None,
            value: ModuleValue::Int(default_val),
            orig: ModuleValue::Int(default_val),
            min: ModuleValue::Int(min_val),
            max: ModuleValue::Int(max_val),
            list: ConfigList::None,
            list_text: Vec::new(),
        }
    }

    /// Creates a boolean configuration item (`0`..`1`).
    pub fn new_bool(name: impl Into<String>, default_val: bool) -> Self {
        let v = if default_val { 1 } else { 0 };
        Self::new_int(name, CONFIG_ITEM_BOOL, v, 0, 1)
    }

    /// Creates a float configuration item (`min == 0.0 && max == 0.0` disables clamping).
    pub fn new_float(
        name: impl Into<String>,
        default_val: f32,
        min_val: f32,
        max_val: f32,
    ) -> Self {
        Self {
            i_type: CONFIG_ITEM_FLOAT,
            psz_type: None,
            psz_name: name.into(),
            psz_text: None,
            psz_longtext: None,
            value: ModuleValue::Float(default_val),
            orig: ModuleValue::Float(default_val),
            min: ModuleValue::Float(min_val),
            max: ModuleValue::Float(max_val),
            list: ConfigList::None,
            list_text: Vec::new(),
        }
    }

    /// Creates a string-class configuration item.
    pub fn new_string(
        name: impl Into<String>,
        item_type: u8,
        default_val: Option<&str>,
    ) -> Self {
        let normalized = normalize_nonempty_str(default_val);
        Self {
            i_type: item_type,
            psz_type: None,
            psz_name: name.into(),
            psz_text: None,
            psz_longtext: None,
            value: ModuleValue::String(normalized.clone()),
            orig: ModuleValue::String(normalized),
            min: ModuleValue::String(None),
            max: ModuleValue::String(None),
            list: ConfigList::None,
            list_text: Vec::new(),
        }
    }

    /// Number of configured choices (`list_count`).
    pub fn list_count(&self) -> usize {
        self.list.len()
    }

    /// Returns the human-readable label (`config_GetLabel`).
    pub fn label(&self) -> Option<&str> {
        self.psz_longtext
            .as_deref()
            .or(self.psz_text.as_deref())
    }
}

/// Normalizes an optional string following VLC's `vlc_param_SetString` convention:
/// `None` or `""` becomes `None`.
#[inline]
fn normalize_nonempty_str(s: Option<&str>) -> Option<String> {
    match s {
        Some(val) if !val.is_empty() => Some(val.to_owned()),
        _ => None,
    }
}

/// Runtime parameter backing a `ModuleConfig` (`struct vlc_param`).
#[derive(Debug)]
pub struct VlcParam {
    name_key: String,
    atomic_i: AtomicI64,
    atomic_f: AtomicU32,
    atomic_str: RwLock<Option<String>>,

    pub owner_id: usize,
    pub shortname: u8,
    pub internal: bool,
    pub unsaved: bool,
    pub safe: bool,
    pub obsolete: bool,

    item: RwLock<ModuleConfig>,
}

impl VlcParam {
    /// Constructs a runtime parameter from a `ModuleConfig` descriptor.
    pub fn new(owner_id: usize, item: ModuleConfig) -> Self {
        let init_i = item.value.as_int().unwrap_or(0);
        let init_f = item.value.as_float().unwrap_or(0.0).to_bits();
        let init_str = item.value.as_str().and_then(|s| normalize_nonempty_str(Some(s)));

        Self {
            name_key: item.psz_name.clone(),
            atomic_i: AtomicI64::new(init_i),
            atomic_f: AtomicU32::new(init_f),
            atomic_str: RwLock::new(init_str),
            owner_id,
            shortname: 0,
            internal: false,
            unsaved: false,
            safe: false,
            obsolete: false,
            item: RwLock::new(item),
        }
    }

    /// Builder helper to mark a parameter as safe for untrusted provisioning.
    pub fn with_safe(mut self, safe: bool) -> Self {
        self.safe = safe;
        self
    }

    /// Returns the parameter name (`item.psz_name`).
    pub fn name(&self) -> &str {
        &self.name_key
    }

    /// Returns a cloned snapshot of the underlying `ModuleConfig`.
    pub fn item_snapshot(&self) -> ModuleConfig {
        self.item
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Returns the configuration item type byte (`item.i_type`).
    pub fn item_type(&self) -> u8 {
        self.item
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .i_type
    }

    /// Sets the string value atomically and updates `item.value` (`vlc_param_SetString`).
    pub fn set_string(&self, value: Option<&str>) -> VlcResult<()> {
        let item_type = self.item_type();
        if !is_config_string_type(item_type) {
            return Err(VlcError::BadVar);
        }

        let normalized = normalize_nonempty_str(value);

        {
            let mut w = self.atomic_str.write().unwrap_or_else(|e| e.into_inner());
            *w = normalized.clone();
        }
        {
            let mut item = self.item.write().unwrap_or_else(|e| e.into_inner());
            item.value = ModuleValue::String(normalized);
        }

        Ok(())
    }

    /// Clears internal string storage and choice lists (`config_Free` per-item cleanup).
    pub fn clear_storage(&self) {
        {
            let mut w = self.atomic_str.write().unwrap_or_else(|e| e.into_inner());
            *w = None;
        }
        let mut item = self.item.write().unwrap_or_else(|e| e.into_inner());
        if is_config_string_type(item.i_type) {
            item.value = ModuleValue::String(None);
            if !item.list.is_empty() {
                item.list = ConfigList::None;
            }
        }
        item.list_text.clear();
    }
}

/// Dynamic integer choices callback (`vlc_entry_cfg_int_enum`).
pub type IntChoicesCallback = Arc<dyn Fn(&str) -> VlcResult<Vec<(i64, String)>> + Send + Sync>;

/// Dynamic string choices callback (`vlc_entry_cfg_str_enum`).
pub type StrChoicesCallback = Arc<dyn Fn(&str) -> VlcResult<Vec<(String, String)>> + Send + Sync>;

/// Save configuration callback (`config_SaveConfigFile`).
pub type SaveConfigCallback = Arc<dyn Fn(&ConfigStore) -> VlcResult<()> + Send + Sync>;

/// Minimal module metadata needed for `config_ListModules` (`struct module_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcModuleInfo {
    pub object_name: String,
    pub short_name: Option<String>,
    pub long_name: Option<String>,
    pub capability: String,
    pub score: i32,
}

impl VlcModuleInfo {
    pub fn new(
        object_name: impl Into<String>,
        long_name: Option<impl Into<String>>,
        capability: impl Into<String>,
        score: i32,
    ) -> Self {
        Self {
            object_name: object_name.into(),
            short_name: None,
            long_name: long_name.map(Into::into),
            capability: capability.into(),
            score,
        }
    }

    /// Returns the display name used by `config_ListModules` (`module_GetLongName`).
    pub fn display_name(&self) -> &str {
        self.long_name
            .as_deref()
            .or(self.short_name.as_deref())
            .unwrap_or(&self.object_name)
    }
}

/// Plugin descriptor owning configuration parameters and modules (`struct vlc_plugin_t`).
pub struct VlcPlugin {
    pub id: usize,
    pub textdomain: Option<String>,
    pub modules: Vec<VlcModuleInfo>,
    pub params: Vec<Arc<VlcParam>>,
    pub int_enum_cb: Option<IntChoicesCallback>,
    pub str_enum_cb: Option<StrChoicesCallback>,
}

impl VlcPlugin {
    pub fn new(id: usize) -> Self {
        Self {
            id,
            textdomain: None,
            modules: Vec::new(),
            params: Vec::new(),
            int_enum_cb: None,
            str_enum_cb: None,
        }
    }

    /// Count of real configuration options, excluding hints (`conf.count`).
    pub fn option_count(&self) -> usize {
        self.params
            .iter()
            .filter(|p| config_item(p.item_type()))
            .count()
    }
}

// ---------------------------------------------------------------------------
// Manual / RAII Configuration Lock (`config_lock`)
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
struct ManualLockState {
    owner: Option<ThreadId>,
}

/// Non-recursive mutex matching `vlc_mutex_t config_lock` without self-deadlock.
#[derive(Debug)]
struct ManualMutex {
    state: Mutex<ManualLockState>,
    cvar: Condvar,
}

impl ManualMutex {
    fn new() -> Self {
        Self {
            state: Mutex::new(ManualLockState::default()),
            cvar: Condvar::new(),
        }
    }

    fn lock(&self) {
        let me = thread::current().id();
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        assert_ne!(
            guard.owner,
            Some(me),
            "config_Lock: non-recursive lock already held by current thread"
        );
        while guard.owner.is_some() {
            guard = self.cvar.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
        guard.owner = Some(me);
    }

    fn unlock(&self) {
        let me = thread::current().id();
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if guard.owner == Some(me) {
            guard.owner = None;
            self.cvar.notify_one();
        }
    }

    fn with_lock<R>(&self, f: impl FnOnce() -> R) -> R {
        self.lock();
        struct UnlockOnDrop<'a>(&'a ManualMutex);
        impl Drop for UnlockOnDrop<'_> {
            fn drop(&mut self) {
                self.0.unlock();
            }
        }
        let _guard = UnlockOnDrop(self);
        f()
    }
}

/// RAII guard returned by [`ConfigStore::lock_guard`].
pub struct ConfigLockGuard<'a> {
    _inner: MutexGuard<'a, ()>,
}

// ---------------------------------------------------------------------------
// Configuration Store (`config_lock`, `config_dirty`, `vlc_plugins`, `config`)
// ---------------------------------------------------------------------------

/// Central configuration management state mirroring `src/config/core.c`.
pub struct ConfigStore {
    manual_lock: ManualMutex,
    guard_lock: Mutex<()>,
    dirty: AtomicBool,
    plugins: RwLock<Vec<VlcPlugin>>,
    sorted_index: RwLock<Vec<Arc<VlcParam>>>,
    save_handler: RwLock<Option<SaveConfigCallback>>,
}

impl Default for ConfigStore {
    fn default() -> Self {
        Self::new()
    }
}

impl ConfigStore {
    /// Creates an empty, clean configuration store.
    pub fn new() -> Self {
        Self {
            manual_lock: ManualMutex::new(),
            guard_lock: Mutex::new(()),
            dirty: AtomicBool::new(false),
            plugins: RwLock::new(Vec::new()),
            sorted_index: RwLock::new(Vec::new()),
            save_handler: RwLock::new(None),
        }
    }

    /// Acquires the global configuration lock (`config_Lock`).
    pub fn lock(&self) {
        self.manual_lock.lock();
    }

    /// Releases the global configuration lock (`config_Unlock`).
    pub fn unlock(&self) {
        self.manual_lock.unlock();
    }

    /// Acquires an RAII configuration lock guard for scoped access.
    pub fn lock_guard(&self) -> ConfigLockGuard<'_> {
        ConfigLockGuard {
            _inner: self.guard_lock.lock().unwrap_or_else(|e| e.into_inner()),
        }
    }

    /// Returns whether configuration has unsaved modifications (`config_dirty`).
    pub fn is_dirty(&self) -> bool {
        self.dirty.load(Ordering::Acquire)
    }

    /// Sets the `config_dirty` flag explicitly.
    pub fn set_dirty(&self, dirty: bool) {
        self.dirty.store(dirty, Ordering::Release);
    }

    /// Registers a save handler used by `auto_save_config_file`.
    pub fn set_save_handler(&self, handler: SaveConfigCallback) {
        let mut w = self.save_handler.write().unwrap_or_else(|e| e.into_inner());
        *w = Some(handler);
    }

    /// Registers a plugin (assigning an incremental plugin ID if needed) and returns its ID.
    pub fn register_plugin(&self, mut plugin: VlcPlugin) -> usize {
        let mut plugins = self.plugins.write().unwrap_or_else(|e| e.into_inner());
        let id = plugins.len();
        plugin.id = id;
        for param in &plugin.params {
            // Ensure parameter stays associated with this plugin slot when queried.
            let _ = param.owner_id;
        }
        plugins.push(plugin);
        id
    }

    /// Convenience helper to add a single `ModuleConfig` to an ad-hoc plugin and return its `Arc<VlcParam>`.
    pub fn add_item(&self, item: ModuleConfig, safe: bool) -> Arc<VlcParam> {
        let mut plugins = self.plugins.write().unwrap_or_else(|e| e.into_inner());
        let plugin_id = plugins.len();
        let param = Arc::new(VlcParam::new(plugin_id, item).with_safe(safe));
        let mut plugin = VlcPlugin::new(plugin_id);
        plugin.params.push(Arc::clone(&param));
        plugins.push(plugin);
        param
    }

    /// Registers a plugin with explicit parameters whose `owner_id` matches the assigned plugin ID.
    pub fn add_plugin_items(
        &self,
        items: Vec<(ModuleConfig, bool)>,
        modules: Vec<VlcModuleInfo>,
        int_enum_cb: Option<IntChoicesCallback>,
        str_enum_cb: Option<StrChoicesCallback>,
    ) -> usize {
        let mut plugins = self.plugins.write().unwrap_or_else(|e| e.into_inner());
        let plugin_id = plugins.len();
        let mut plugin = VlcPlugin::new(plugin_id);
        plugin.modules = modules;
        plugin.int_enum_cb = int_enum_cb;
        plugin.str_enum_cb = str_enum_cb;
        for (cfg, safe) in items {
            plugin
                .params
                .push(Arc::new(VlcParam::new(plugin_id, cfg).with_safe(safe)));
        }
        plugins.push(plugin);
        plugin_id
    }

    /// Clears all plugins and sorted index.
    pub fn clear(&self) {
        self.unsort_config();
        let mut plugins = self.plugins.write().unwrap_or_else(|e| e.into_inner());
        for plugin in plugins.iter() {
            for param in &plugin.params {
                param.clear_storage();
            }
        }
        plugins.clear();
        self.dirty.store(false, Ordering::Release);
    }

    /// Comparator for sorting `VlcParam` entries by `psz_name` (`confcmp`).
    fn confcmp(a: &Arc<VlcParam>, b: &Arc<VlcParam>) -> CmpOrdering {
        a.name_key.cmp(&b.name_key)
    }

    /// Comparator for binary searching a sorted `VlcParam` slice by key (`confnamecmp`).
    fn confnamecmp(key: &str, elem: &Arc<VlcParam>) -> CmpOrdering {
        elem.name_key.as_str().cmp(key)
    }

    /// Indexes configuration items by name for O(log N) lookups (`config_SortConfig`).
    pub fn sort_config(&self) -> VlcResult<usize> {
        let plugins = self.plugins.read().unwrap_or_else(|e| e.into_inner());
        let nconf: usize = plugins.iter().map(VlcPlugin::option_count).sum();

        let mut clist = Vec::with_capacity(nconf);
        for plugin in plugins.iter() {
            for param in &plugin.params {
                if !config_item(param.item_type()) {
                    continue; // ignore hints
                }
                clist.push(Arc::clone(param));
            }
        }

        clist.sort_by(Self::confcmp);

        let count = clist.len();
        let mut index = self.sorted_index.write().unwrap_or_else(|e| e.into_inner());
        *index = clist;
        Ok(count)
    }

    /// Releases the sorted configuration index (`config_UnsortConfig`).
    pub fn unsort_config(&self) {
        let mut index = self.sorted_index.write().unwrap_or_else(|e| e.into_inner());
        index.clear();
    }

    /// Binary-searches the sorted index for a parameter by name (`vlc_param_Find`).
    pub fn find_param(&self, name: &str) -> Option<Arc<VlcParam>> {
        let index = self.sorted_index.read().unwrap_or_else(|e| e.into_inner());
        index
            .binary_search_by(|elem| Self::confnamecmp(name, elem))
            .ok()
            .map(|idx| Arc::clone(&index[idx]))
    }

    /// Looks up a configuration item descriptor by name (`config_FindConfig`).
    pub fn find_config(&self, name: &str) -> Option<ModuleConfig> {
        if name.is_empty() {
            return None;
        }
        self.find_param(name).map(|p| p.item_snapshot())
    }

    /// Returns the human-readable label for a configuration item (`config_GetLabel`).
    pub fn get_label(&self, name: &str) -> Option<String> {
        let cfg = self.find_config(name)?;
        cfg.label().map(ToOwned::to_owned)
    }

    /// Checks the VLC variable type of a configuration item (`config_GetType`).
    /// Returns `0` if not found or unknown class.
    pub fn get_type(&self, name: &str) -> i32 {
        let Some(param) = self.find_param(name) else {
            return 0;
        };

        match config_class(param.item_type()) {
            CONFIG_ITEM_FLOAT => VLC_VAR_FLOAT,
            CONFIG_ITEM_INTEGER => VLC_VAR_INTEGER,
            CONFIG_ITEM_BOOL => VLC_VAR_BOOL,
            CONFIG_ITEM_STRING => VLC_VAR_STRING,
            _ => 0,
        }
    }

    /// Returns whether a configuration item is marked safe for untrusted sources (`config_IsSafe`).
    pub fn is_safe(&self, name: &str) -> bool {
        self.find_param(name).map(|p| p.safe).unwrap_or(false)
    }

    /// Fallible version of `config_GetInt`.
    pub fn try_get_int(&self, name: &str) -> VlcResult<i64> {
        let param = self
            .find_param(name)
            .ok_or_else(|| VlcError::NotFound(name.to_owned()))?;
        if !is_config_integer_type(param.item_type()) {
            return Err(VlcError::BadVar);
        }
        Ok(param.atomic_i.load(Ordering::Relaxed))
    }

    /// Retrieves an integer/boolean configuration item's value (`config_GetInt`).
    pub fn get_int(&self, name: &str) -> i64 {
        self.try_get_int(name)
            .expect("config_GetInt: missing or non-integer parameter")
    }

    /// Fallible version of `config_GetFloat`.
    pub fn try_get_float(&self, name: &str) -> VlcResult<f32> {
        let param = self
            .find_param(name)
            .ok_or_else(|| VlcError::NotFound(name.to_owned()))?;
        if !is_config_float_type(param.item_type()) {
            return Err(VlcError::BadVar);
        }
        Ok(f32::from_bits(param.atomic_f.load(Ordering::Relaxed)))
    }

    /// Retrieves a float configuration item's value (`config_GetFloat`).
    pub fn get_float(&self, name: &str) -> f32 {
        self.try_get_float(name)
            .expect("config_GetFloat: missing or non-float parameter")
    }

    /// Fallible version of `config_GetPsz`.
    pub fn try_get_psz(&self, name: &str) -> VlcResult<Option<String>> {
        let param = self
            .find_param(name)
            .ok_or_else(|| VlcError::NotFound(name.to_owned()))?;
        if !is_config_string_type(param.item_type()) {
            return Err(VlcError::BadVar);
        }
        let r = param.atomic_str.read().unwrap_or_else(|e| e.into_inner());
        Ok(r.clone())
    }

    /// Retrieves a cloned copy of a string configuration item's value (`config_GetPsz`).
    pub fn get_psz(&self, name: &str) -> Option<String> {
        self.try_get_psz(name)
            .expect("config_GetPsz: missing or non-string parameter")
    }

    /// Fallible version of `config_PutPsz`.
    pub fn try_put_psz(&self, name: &str, value: Option<&str>) -> VlcResult<()> {
        let param = self
            .find_param(name)
            .ok_or_else(|| VlcError::NotFound(name.to_owned()))?;
        self.manual_lock.with_lock(|| param.set_string(value))?;
        self.dirty.store(true, Ordering::Release);
        Ok(())
    }

    /// Sets a string configuration item's value (`config_PutPsz`).
    pub fn put_psz(&self, name: &str, value: Option<&str>) {
        self.try_put_psz(name, value)
            .expect("config_PutPsz: missing or non-string parameter");
    }

    /// Fallible version of `config_PutInt`.
    pub fn try_put_int(&self, name: &str, mut value: i64) -> VlcResult<()> {
        let param = self
            .find_param(name)
            .ok_or_else(|| VlcError::NotFound(name.to_owned()))?;
        {
            let cfg = param.item.read().unwrap_or_else(|e| e.into_inner());
            if !is_config_integer_type(cfg.i_type) {
                return Err(VlcError::BadVar);
            }
            if let Some(min_i) = cfg.min.as_int() {
                if value < min_i {
                    value = min_i;
                }
            }
            if let Some(max_i) = cfg.max.as_int() {
                if value > max_i {
                    value = max_i;
                }
            }
        }

        param.atomic_i.store(value, Ordering::Relaxed);
        self.manual_lock.with_lock(|| {
            let mut cfg = param.item.write().unwrap_or_else(|e| e.into_inner());
            cfg.value = ModuleValue::Int(value);
        });
        self.dirty.store(true, Ordering::Release);
        Ok(())
    }

    /// Sets an integer configuration item's value, clamping to `[min, max]` (`config_PutInt`).
    pub fn put_int(&self, name: &str, value: i64) {
        self.try_put_int(name, value)
            .expect("config_PutInt: missing or non-integer parameter");
    }

    /// Fallible version of `config_PutFloat`.
    pub fn try_put_float(&self, name: &str, mut value: f32) -> VlcResult<()> {
        let param = self
            .find_param(name)
            .ok_or_else(|| VlcError::NotFound(name.to_owned()))?;
        {
            let cfg = param.item.read().unwrap_or_else(|e| e.into_inner());
            if !is_config_float_type(cfg.i_type) {
                return Err(VlcError::BadVar);
            }
            let min_f = cfg.min.as_float().unwrap_or(0.0);
            let max_f = cfg.max.as_float().unwrap_or(0.0);
            // If f_min == f_max == 0, then do not use them.
            if min_f == 0.0 && max_f == 0.0 {
                // no clamping
            } else if value < min_f {
                value = min_f;
            } else if value > max_f {
                value = max_f;
            }
        }

        param.atomic_f.store(value.to_bits(), Ordering::Relaxed);
        self.manual_lock.with_lock(|| {
            let mut cfg = param.item.write().unwrap_or_else(|e| e.into_inner());
            cfg.value = ModuleValue::Float(value);
        });
        self.dirty.store(true, Ordering::Release);
        Ok(())
    }

    /// Sets a float configuration item's value, clamping unless `min == 0.0 && max == 0.0` (`config_PutFloat`).
    pub fn put_float(&self, name: &str, value: f32) {
        self.try_put_float(name, value)
            .expect("config_PutFloat: missing or non-float parameter");
    }

    /// Enumerates suggested integer choices `(value, description)` (`config_GetIntChoices`).
    pub fn get_int_choices(&self, name: &str) -> VlcResult<Vec<(i64, String)>> {
        let param = self
            .find_param(name)
            .ok_or_else(|| VlcError::NotFound(name.to_owned()))?;
        let cfg = param.item_snapshot();
        if cfg.list_count() == 0 {
            let cb = {
                let plugins = self.plugins.read().unwrap_or_else(|e| e.into_inner());
                plugins
                    .get(param.owner_id)
                    .and_then(|p| p.int_enum_cb.clone())
            };
            return match cb {
                Some(callback) => callback(name),
                None => Ok(Vec::new()),
            };
        }

        let ConfigList::Int(ref vals) = cfg.list else {
            return Err(VlcError::BadVar);
        };
        let mut out = Vec::with_capacity(vals.len());
        for (i, &val) in vals.iter().enumerate() {
            let txt = cfg
                .list_text
                .get(i)
                .and_then(|t| t.as_deref())
                .unwrap_or("")
                .to_owned();
            out.push((val, txt));
        }
        Ok(out)
    }

    /// Lists all modules matching `capability`, sorted by descending score (`module_list_cap`).
    pub fn list_modules_by_cap(&self, capability: &str) -> Vec<VlcModuleInfo> {
        let plugins = self.plugins.read().unwrap_or_else(|e| e.into_inner());
        let mut matched: Vec<VlcModuleInfo> = plugins
            .iter()
            .flat_map(|p| p.modules.iter())
            .filter(|m| m.capability == capability)
            .cloned()
            .collect();
        matched.sort_by(|a, b| b.score.cmp(&a.score));
        matched
    }

    /// Builds module selection choices `("any", "Automatic")`, modules, `("none", "Disable")`
    /// (`config_ListModules`).
    fn list_modules(&self, capability: &str) -> Vec<(String, String)> {
        let modules = self.list_modules_by_cap(capability);
        let mut out = Vec::with_capacity(modules.len() + 2);
        out.push(("any".to_owned(), "Automatic".to_owned()));
        for m in modules {
            out.push((m.object_name.clone(), m.display_name().to_owned()));
        }
        out.push(("none".to_owned(), "Disable".to_owned()));
        out
    }

    /// Enumerates suggested string choices `(value, description)` (`config_GetPszChoices`).
    pub fn get_psz_choices(&self, name: &str) -> VlcResult<Vec<(String, String)>> {
        let param = self
            .find_param(name)
            .ok_or_else(|| VlcError::NotFound(name.to_owned()))?;
        let cfg = param.item_snapshot();

        if cfg.i_type == CONFIG_ITEM_MODULE {
            let cap = cfg.psz_type.as_deref().unwrap_or("");
            return Ok(self.list_modules(cap));
        } else if !is_config_string_type(cfg.i_type) {
            return Err(VlcError::InvalidArg(format!(
                "configuration item '{name}' is not a string type"
            )));
        }

        if cfg.list_count() == 0 {
            let cb = {
                let plugins = self.plugins.read().unwrap_or_else(|e| e.into_inner());
                plugins
                    .get(param.owner_id)
                    .and_then(|p| p.str_enum_cb.clone())
            };
            return match cb {
                Some(callback) => callback(name),
                None => Ok(Vec::new()),
            };
        }

        let ConfigList::String(ref vals) = cfg.list else {
            return Err(VlcError::BadVar);
        };
        let mut out = Vec::with_capacity(vals.len());
        for (i, val) in vals.iter().enumerate() {
            let v = val.as_deref().unwrap_or("").to_owned();
            let txt = cfg
                .list_text
                .get(i)
                .and_then(|t| t.as_deref())
                .unwrap_or("")
                .to_owned();
            out.push((v, txt));
        }
        Ok(out)
    }

    /// Resets all configuration items across all plugins to their compile-time defaults (`config_ResetAll`).
    pub fn reset_all(&self) {
        self.manual_lock.with_lock(|| {
            let plugins = self.plugins.read().unwrap_or_else(|e| e.into_inner());
            for plugin in plugins.iter() {
                for param in &plugin.params {
                    let mut cfg = param.item.write().unwrap_or_else(|e| e.into_inner());
                    if is_config_integer_type(cfg.i_type) {
                        if let Some(orig_i) = cfg.orig.as_int() {
                            param.atomic_i.store(orig_i, Ordering::Relaxed);
                            cfg.value = ModuleValue::Int(orig_i);
                        }
                    } else if is_config_float_type(cfg.i_type) {
                        if let Some(orig_f) = cfg.orig.as_float() {
                            param.atomic_f.store(orig_f.to_bits(), Ordering::Relaxed);
                            cfg.value = ModuleValue::Float(orig_f);
                        }
                    } else if is_config_string_type(cfg.i_type) {
                        let orig_s = cfg.orig.as_str().and_then(|s| normalize_nonempty_str(Some(s)));
                        {
                            let mut w = param.atomic_str.write().unwrap_or_else(|e| e.into_inner());
                            *w = orig_s.clone();
                        }
                        cfg.value = ModuleValue::String(orig_s);
                    }
                }
            }
        });
        self.dirty.store(true, Ordering::Release);
    }

    /// Saves configuration if `config_dirty` is set, restoring `config_dirty` on write failure
    /// (`config_AutoSaveConfigFile`). Returns `Ok(true)` if saved, `Ok(false)` if clean.
    pub fn auto_save_config_file(&self) -> VlcResult<bool> {
        if !self.dirty.swap(false, Ordering::Acquire) {
            return Ok(false);
        }

        let handler = {
            let r = self.save_handler.read().unwrap_or_else(|e| e.into_inner());
            r.clone()
        };

        let result = match handler {
            Some(cb) => cb(self),
            None => Ok(()),
        };

        if let Err(err) = result {
            // On write failure, set the dirty flag back so a later call retries.
            self.dirty.store(true, Ordering::Relaxed);
            return Err(err);
        }

        Ok(true)
    }

    /// Variant of `auto_save_config_file` accepting an explicit save closure.
    pub fn auto_save_with<F>(&self, save_fn: F) -> VlcResult<bool>
    where
        F: FnOnce(&Self) -> VlcResult<()>,
    {
        if !self.dirty.swap(false, Ordering::Acquire) {
            return Ok(false);
        }

        if let Err(err) = save_fn(self) {
            self.dirty.store(true, Ordering::Relaxed);
            return Err(err);
        }

        Ok(true)
    }
}

// ---------------------------------------------------------------------------
// Global singleton & C-named API wrappers (`src/config/core.c`)
// ---------------------------------------------------------------------------

static GLOBAL_CONFIG: OnceLock<ConfigStore> = OnceLock::new();

/// Returns a reference to the process-wide configuration store.
pub fn global_config() -> &'static ConfigStore {
    GLOBAL_CONFIG.get_or_init(ConfigStore::new)
}

/// Acquires the global configuration lock (`config_Lock`).
pub fn config_Lock() {
    global_config().lock();
}

/// Releases the global configuration lock (`config_Unlock`).
pub fn config_Unlock() {
    global_config().unlock();
}

/// Checks the VLC variable type of a configuration item by name (`config_GetType`).
pub fn config_GetType(name: &str) -> i32 {
    global_config().get_type(name)
}

/// Returns `true` if the configuration item is marked safe (`config_IsSafe`).
pub fn config_IsSafe(name: &str) -> bool {
    global_config().is_safe(name)
}

/// Retrieves an integer configuration item's value (`config_GetInt`).
pub fn config_GetInt(name: &str) -> i64 {
    global_config().get_int(name)
}

/// Retrieves a float configuration item's value (`config_GetFloat`).
pub fn config_GetFloat(name: &str) -> f32 {
    global_config().get_float(name)
}

/// Retrieves a duplicate of a string configuration item's value (`config_GetPsz`).
pub fn config_GetPsz(name: &str) -> Option<String> {
    global_config().get_psz(name)
}

/// Sets a parameter's string value (`vlc_param_SetString`).
pub fn vlc_param_SetString(param: &VlcParam, value: Option<&str>) -> i32 {
    match param.set_string(value) {
        Ok(()) => 0,
        Err(_) => -1,
    }
}

/// Sets a string configuration item's value (`config_PutPsz`).
pub fn config_PutPsz(name: &str, value: Option<&str>) {
    global_config().put_psz(name, value);
}

/// Sets an integer configuration item's value (`config_PutInt`).
pub fn config_PutInt(name: &str, value: i64) {
    global_config().put_int(name, value);
}

/// Sets a float configuration item's value (`config_PutFloat`).
pub fn config_PutFloat(name: &str, value: f32) {
    global_config().put_float(name, value);
}

/// Enumerates integer configuration choices (`config_GetIntChoices`).
pub fn config_GetIntChoices(name: &str) -> VlcResult<Vec<(i64, String)>> {
    global_config().get_int_choices(name)
}

/// Enumerates string configuration choices (`config_GetPszChoices`).
pub fn config_GetPszChoices(name: &str) -> VlcResult<Vec<(String, String)>> {
    global_config().get_psz_choices(name)
}

/// Indexes configuration items by name for binary search (`config_SortConfig`).
pub fn config_SortConfig() -> VlcResult<usize> {
    global_config().sort_config()
}

/// Clears the sorted configuration index (`config_UnsortConfig`).
pub fn config_UnsortConfig() {
    global_config().unsort_config();
}

/// Looks up a runtime configuration parameter by name (`vlc_param_Find`).
pub fn vlc_param_Find(name: &str) -> Option<Arc<VlcParam>> {
    global_config().find_param(name)
}

/// Looks up a configuration item descriptor by name (`config_FindConfig`).
pub fn config_FindConfig(name: &str) -> Option<ModuleConfig> {
    global_config().find_config(name)
}

/// Gets the configuration label string (`config_GetLabel`).
pub fn config_GetLabel(name: &str) -> Option<String> {
    global_config().get_label(name)
}

/// Clears and releases an array of configuration items (`config_Free`).
pub fn config_Free(tab: &mut Vec<VlcParam>) {
    for param in tab.iter() {
        param.clear_storage();
    }
    tab.clear();
}

/// Resets all configuration items to their compile-time defaults (`config_ResetAll`).
pub fn config_ResetAll() {
    global_config().reset_all();
}

/// Auto-saves the configuration file if `config_dirty` is set (`config_AutoSaveConfigFile`).
pub fn config_AutoSaveConfigFile() -> VlcResult<bool> {
    global_config().auto_save_config_file()
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn build_sample_store() -> ConfigStore {
        let store = ConfigStore::new();

        let mut int_cfg = ModuleConfig::new_int("volume", CONFIG_ITEM_INTEGER, 100, 0, 200);
        int_cfg.list = ConfigList::Int(vec![0, 100, 200]);
        int_cfg.list_text = vec![
            Some("Mute".to_owned()),
            Some("Normal".to_owned()),
            Some("Max".to_owned()),
        ];

        let bool_cfg = ModuleConfig::new_bool("fullscreen", false);
        let float_cfg = ModuleConfig::new_float("rate", 1.0, 0.25, 4.0);
        let float_unbounded = ModuleConfig::new_float("gain", 0.0, 0.0, 0.0);

        let mut str_cfg =
            ModuleConfig::new_string("codec", CONFIG_ITEM_STRING, Some("avcodec"));
        str_cfg.psz_text = Some("Preferred codec".to_owned());
        str_cfg.psz_longtext = Some("Select preferred video codec".to_owned());
        str_cfg.list = ConfigList::String(vec![Some("avcodec".to_owned()), None]);
        str_cfg.list_text = vec![Some("FFmpeg".to_owned()), None];

        let mut mod_cfg = ModuleConfig::new_string("vout", CONFIG_ITEM_MODULE, Some("any"));
        mod_cfg.psz_type = Some("vout display".to_owned());

        let hint_cfg = ModuleConfig::new_int("section-hint", CONFIG_SECTION, 0, 0, 0);

        let modules = vec![
            VlcModuleInfo::new("gl", Some("OpenGL video output"), "vout display", 300),
            VlcModuleInfo::new("dummy", Some("Dummy video output"), "vout display", 10),
        ];

        store.add_plugin_items(
            vec![
                (int_cfg, true),
                (bool_cfg, true),
                (float_cfg, false),
                (float_unbounded, false),
                (str_cfg, true),
                (mod_cfg, false),
                (hint_cfg, false),
            ],
            modules,
            None,
            None,
        );

        let indexed = store.sort_config().unwrap();
        assert_eq!(indexed, 6); // hint_cfg excluded
        store
    }

    #[test]
    fn type_classification_and_safety_match_vlc() {
        let store = build_sample_store();

        assert_eq!(store.get_type("volume"), VLC_VAR_INTEGER);
        assert_eq!(store.get_type("fullscreen"), VLC_VAR_BOOL);
        assert_eq!(store.get_type("rate"), VLC_VAR_FLOAT);
        assert_eq!(store.get_type("codec"), VLC_VAR_STRING);
        assert_eq!(store.get_type("vout"), VLC_VAR_STRING);
        assert_eq!(store.get_type("section-hint"), 0);
        assert_eq!(store.get_type("nonexistent"), 0);

        assert!(store.is_safe("volume"));
        assert!(!store.is_safe("rate"));
        assert!(!store.is_safe("nonexistent"));
        assert_eq!(
            store.get_label("codec").as_deref(),
            Some("Select preferred video codec")
        );
    }

    #[test]
    fn put_clamping_empty_string_normalization_and_reset_all() {
        let store = build_sample_store();
        assert!(!store.is_dirty());

        // Int clamping
        store.put_int("volume", 999);
        assert_eq!(store.get_int("volume"), 200);
        store.put_int("volume", -50);
        assert_eq!(store.get_int("volume"), 0);
        assert!(store.is_dirty());

        // Bool is integer-class
        store.put_int("fullscreen", 5);
        assert_eq!(store.get_int("fullscreen"), 1);

        // Float clamping when min/max != (0, 0), and unclamped when (0, 0)
        store.put_float("rate", 10.0);
        assert_eq!(store.get_float("rate"), 4.0);
        store.put_float("rate", 0.01);
        assert_eq!(store.get_float("rate"), 0.25);
        store.put_float("gain", -42.5);
        assert_eq!(store.get_float("gain"), -42.5);

        // Empty string normalizes to None (VLC NULL)
        assert_eq!(store.get_psz("codec").as_deref(), Some("avcodec"));
        store.put_psz("codec", Some(""));
        assert_eq!(store.get_psz("codec"), None);
        store.put_psz("codec", Some("x264"));
        assert_eq!(store.get_psz("codec").as_deref(), Some("x264"));

        // Reset restores all items to orig and marks dirty
        store.set_dirty(false);
        store.reset_all();
        assert!(store.is_dirty());
        assert_eq!(store.get_int("volume"), 100);
        assert_eq!(store.get_int("fullscreen"), 0);
        assert_eq!(store.get_float("rate"), 1.0);
        assert_eq!(store.get_float("gain"), 0.0);
        assert_eq!(store.get_psz("codec").as_deref(), Some("avcodec"));
    }

    #[test]
    fn choices_and_module_list_enumeration() {
        let store = build_sample_store();

        let int_choices = store.get_int_choices("volume").unwrap();
        assert_eq!(
            int_choices,
            vec![
                (0, "Mute".to_owned()),
                (100, "Normal".to_owned()),
                (200, "Max".to_owned()),
            ]
        );

        let str_choices = store.get_psz_choices("codec").unwrap();
        assert_eq!(
            str_choices,
            vec![
                ("avcodec".to_owned(), "FFmpeg".to_owned()),
                ("".to_owned(), "".to_owned()),
            ]
        );

        let mod_choices = store.get_psz_choices("vout").unwrap();
        assert_eq!(
            mod_choices,
            vec![
                ("any".to_owned(), "Automatic".to_owned()),
                ("gl".to_owned(), "OpenGL video output".to_owned()),
                ("dummy".to_owned(), "Dummy video output".to_owned()),
                ("none".to_owned(), "Disable".to_owned()),
            ]
        );

        assert!(matches!(
            store.get_psz_choices("volume"),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            store.get_int_choices("missing"),
            Err(VlcError::NotFound(_))
        ));
    }

    #[test]
    fn autosave_dirty_retry_and_dynamic_enum_callbacks() {
        let store = ConfigStore::new();
        let dyn_int = ModuleConfig::new_int("dyn-int", CONFIG_ITEM_INTEGER, 1, 0, 10);
        let dyn_str = ModuleConfig::new_string("dyn-str", CONFIG_ITEM_STRING, None);

        store.add_plugin_items(
            vec![(dyn_int, false), (dyn_str, false)],
            Vec::new(),
            Some(Arc::new(|name| {
                assert_eq!(name, "dyn-int");
                Ok(vec![(1, "One".to_owned()), (2, "Two".to_owned())])
            })),
            Some(Arc::new(|name| {
                assert_eq!(name, "dyn-str");
                Ok(vec![("a".to_owned(), "Alpha".to_owned())])
            })),
        );
        store.sort_config().unwrap();

        assert_eq!(
            store.get_int_choices("dyn-int").unwrap(),
            vec![(1, "One".to_owned()), (2, "Two".to_owned())]
        );
        assert_eq!(
            store.get_psz_choices("dyn-str").unwrap(),
            vec![("a".to_owned(), "Alpha".to_owned())]
        );

        // Clean store skips save
        assert_eq!(store.auto_save_with(|_| Ok(())).unwrap(), false);

        // Put marks dirty; failed save restores dirty flag for retry
        store.put_int("dyn-int", 7);
        assert!(store.is_dirty());
        let err = store.auto_save_with(|_| Err(VlcError::Io("disk full".to_owned())));
        assert!(matches!(err, Err(VlcError::Io(_))));
        assert!(store.is_dirty());

        // Succeeding save clears dirty flag
        assert_eq!(store.auto_save_with(|_| Ok(())).unwrap(), true);
        assert!(!store.is_dirty());
    }
}
