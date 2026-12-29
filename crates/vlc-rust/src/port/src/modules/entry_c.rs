//! Pure-Rust port of `videolan/vlc` `src/modules/entry.c`
//! ("Callbacks for module entry point").
//!
//! Upstream provenance:
//! - File: `src/modules/entry.c` (plus companion definitions from `include/vlc_plugin.h`,
//!   `include/vlc_configuration.h`, `src/modules/modules.h`, and `src/config/configuration.h`)
//! - Copyright (C) 2007 VLC authors and VideoLAN
//! - Copyright (C) 2007-2008 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later)

use crate::prelude::*;
use std::any::Any;
use std::collections::BTreeMap;
use std::fmt;
use std::sync::atomic::{AtomicI64, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};

/// Maximum number of shortcuts per module (`MODULE_SHORTCUT_MAX` in `src/modules/modules.h`).
pub const MODULE_SHORTCUT_MAX: usize = 20;

/// Current VLC plugin ABI version string (`VLC_API_VERSION_STRING` in `include/vlc_plugin.h`).
pub const VLC_API_VERSION_STRING: &str = "4.0.6";

// ---------------------------------------------------------------------------
// Configuration hint and item type constants (`include/vlc_plugin.h`)
// ---------------------------------------------------------------------------

pub const CONFIG_HINT_CATEGORY: u8 = 0x02;
pub const CONFIG_SUBCATEGORY: u8 = 0x07;
pub const CONFIG_SECTION: u8 = 0x08;

pub const CONFIG_ITEM_FLOAT: u8 = 1 << 5;
pub const CONFIG_ITEM_INTEGER: u8 = 2 << 5;
pub const CONFIG_ITEM_RGB: u8 = CONFIG_ITEM_INTEGER | 0x01;
pub const CONFIG_ITEM_BOOL: u8 = 3 << 5;
pub const CONFIG_ITEM_STRING: u8 = 4 << 5;
pub const CONFIG_ITEM_PASSWORD: u8 = CONFIG_ITEM_STRING | 0x01;
pub const CONFIG_ITEM_KEY: u8 = CONFIG_ITEM_STRING | 0x02;
pub const CONFIG_ITEM_MODULE: u8 = CONFIG_ITEM_STRING | 0x04;
pub const CONFIG_ITEM_MODULE_CAT: u8 = CONFIG_ITEM_STRING | 0x05;
pub const CONFIG_ITEM_MODULE_LIST: u8 = CONFIG_ITEM_STRING | 0x06;
pub const CONFIG_ITEM_MODULE_LIST_CAT: u8 = CONFIG_ITEM_STRING | 0x07;
pub const CONFIG_ITEM_LOADFILE: u8 = CONFIG_ITEM_STRING | 0x0C;
pub const CONFIG_ITEM_SAVEFILE: u8 = CONFIG_ITEM_STRING | 0x0D;
pub const CONFIG_ITEM_DIRECTORY: u8 = CONFIG_ITEM_STRING | 0x0E;
pub const CONFIG_ITEM_FONT: u8 = CONFIG_ITEM_STRING | 0x0F;

/// Reduce specific configuration type to its type class (`CONFIG_CLASS`).
pub const fn config_class(x: u8) -> u8 {
    x & !0x1F
}

/// True if `x` is a proper configuration option rather than a hint (`CONFIG_ITEM`).
pub const fn config_item(x: u8) -> bool {
    (x & !0x0F) != 0
}

/// True if `ty` belongs to the string configuration type family (`IsConfigStringType`).
pub const fn is_config_string_type(ty: u8) -> bool {
    (ty & CONFIG_ITEM_STRING) != 0
}

/// True if `ty` belongs to the integer configuration type family (`IsConfigIntegerType`).
///
/// Note: in VLC, `CONFIG_ITEM_BOOL` (`3 << 5`) has the `CONFIG_ITEM_INTEGER` (`2 << 5`) bit set,
/// so booleans intentionally satisfy `is_config_integer_type`.
pub const fn is_config_integer_type(ty: u8) -> bool {
    (ty & CONFIG_ITEM_INTEGER) != 0
}

/// True if `ty` is a floating-point configuration type (`IsConfigFloatType`).
pub const fn is_config_float_type(ty: u8) -> bool {
    ty == CONFIG_ITEM_FLOAT
}

// ---------------------------------------------------------------------------
// Module descriptor property IDs (`enum vlc_module_properties`)
// ---------------------------------------------------------------------------

pub const VLC_MODULE_CREATE: i32 = 0;
pub const VLC_CONFIG_CREATE: i32 = 1;

pub const VLC_MODULE_CPU_REQUIREMENT: i32 = 0x100;
pub const VLC_MODULE_SHORTCUT: i32 = 0x101;
pub const VLC_MODULE_CAPABILITY: i32 = 0x102;
pub const VLC_MODULE_SCORE: i32 = 0x103;
pub const VLC_MODULE_CB_OPEN: i32 = 0x104;
pub const VLC_MODULE_CB_CLOSE: i32 = 0x105;
pub const VLC_MODULE_NO_UNLOAD: i32 = 0x106;
pub const VLC_MODULE_NAME: i32 = 0x107;
pub const VLC_MODULE_SHORTNAME: i32 = 0x108;
pub const VLC_MODULE_DESCRIPTION: i32 = 0x109;
pub const VLC_MODULE_HELP: i32 = 0x10A;
pub const VLC_MODULE_TEXTDOMAIN: i32 = 0x10B;
pub const VLC_MODULE_HELP_HTML: i32 = 0x10C;

pub const VLC_CONFIG_NAME: i32 = 0x1000;
pub const VLC_CONFIG_VALUE: i32 = 0x1001;
pub const VLC_CONFIG_RANGE: i32 = 0x1002;
pub const VLC_CONFIG_ADVANCED_RESERVED: i32 = 0x1003;
pub const VLC_CONFIG_VOLATILE: i32 = 0x1004;
pub const VLC_CONFIG_PERSISTENT_OBSOLETE: i32 = 0x1005;
pub const VLC_CONFIG_PRIVATE: i32 = 0x1006;
pub const VLC_CONFIG_REMOVED: i32 = 0x1007;
pub const VLC_CONFIG_CAPABILITY: i32 = 0x1008;
pub const VLC_CONFIG_SHORTCUT: i32 = 0x1009;
pub const VLC_CONFIG_OLDNAME_OBSOLETE: i32 = 0x100A;
pub const VLC_CONFIG_SAFE: i32 = 0x100B;
pub const VLC_CONFIG_DESC: i32 = 0x100C;
pub const VLC_CONFIG_LIST_OBSOLETE: i32 = 0x100D;
pub const VLC_CONFIG_ADD_ACTION_OBSOLETE: i32 = 0x100E;
pub const VLC_CONFIG_LIST: i32 = 0x100F;
pub const VLC_CONFIG_LIST_CB_OBSOLETE: i32 = 0x1010;

// ---------------------------------------------------------------------------
// Safe callback handles (`pf_activate` and `vlc_deactivate_cb`)
// ---------------------------------------------------------------------------

/// Safe handle to a module activation callback (`void *pf_activate`).
#[derive(Clone)]
pub struct VlcActivateRef {
    addr: usize,
    func: Option<Arc<dyn Fn(&mut dyn Any) -> i32 + Send + Sync>>,
}

impl VlcActivateRef {
    /// Wraps a static function pointer into a `VlcActivateRef`.
    pub fn from_fn(func: fn(&mut dyn Any) -> i32) -> Self {
        let addr = func as usize;
        Self {
            addr,
            func: Some(Arc::new(func)),
        }
    }

    /// Wraps a shared closure into a `VlcActivateRef`.
    pub fn from_arc(func: Arc<dyn Fn(&mut dyn Any) -> i32 + Send + Sync>) -> Self {
        let addr = Arc::as_ptr(&func) as *const () as usize;
        Self {
            addr,
            func: Some(func),
        }
    }

    /// Creates an address-only handle (for descriptor metadata or tests without a body).
    pub const fn from_addr(addr: usize) -> Self {
        Self { addr, func: None }
    }

    /// Returns the opaque address identity of this callback.
    pub const fn addr(&self) -> usize {
        self.addr
    }

    /// Invokes the underlying activation callback if present.
    pub fn call(&self, obj: &mut dyn Any) -> Option<i32> {
        self.func.as_ref().map(|f| f(obj))
    }
}

impl fmt::Debug for VlcActivateRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VlcActivateRef(0x{:x})", self.addr)
    }
}

impl PartialEq for VlcActivateRef {
    fn eq(&self, other: &Self) -> bool {
        self.addr == other.addr
    }
}

impl Eq for VlcActivateRef {}

/// Safe handle to a module deactivation callback (`vlc_deactivate_cb`).
#[derive(Clone)]
pub struct VlcDeactivateRef {
    addr: usize,
    func: Option<Arc<dyn Fn(&mut dyn Any) + Send + Sync>>,
}

impl VlcDeactivateRef {
    /// Wraps a static function pointer into a `VlcDeactivateRef`.
    pub fn from_fn(func: fn(&mut dyn Any)) -> Self {
        let addr = func as usize;
        Self {
            addr,
            func: Some(Arc::new(func)),
        }
    }

    /// Wraps a shared closure into a `VlcDeactivateRef`.
    pub fn from_arc(func: Arc<dyn Fn(&mut dyn Any) + Send + Sync>) -> Self {
        let addr = Arc::as_ptr(&func) as *const () as usize;
        Self {
            addr,
            func: Some(func),
        }
    }

    /// Creates an address-only handle.
    pub const fn from_addr(addr: usize) -> Self {
        Self { addr, func: None }
    }

    /// Returns the opaque address identity of this callback.
    pub const fn addr(&self) -> usize {
        self.addr
    }

    /// Invokes the underlying deactivation callback if present.
    pub fn call(&self, obj: &mut dyn Any) -> bool {
        if let Some(f) = &self.func {
            f(obj);
            true
        } else {
            false
        }
    }
}

impl fmt::Debug for VlcDeactivateRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VlcDeactivateRef(0x{:x})", self.addr)
    }
}

impl PartialEq for VlcDeactivateRef {
    fn eq(&self, other: &Self) -> bool {
        self.addr == other.addr
    }
}

impl Eq for VlcDeactivateRef {}

// ---------------------------------------------------------------------------
// Configuration structures (`module_config_t` and `struct vlc_param`)
// ---------------------------------------------------------------------------

/// Stored scalar/string configuration value (`module_value_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModuleValue {
    pub psz: Option<String>,
    pub i: i64,
    pub f: f32,
}

/// Possible choice values for a configuration item (`module_config_t::list`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum ModuleConfigList {
    #[default]
    Empty,
    Strings(Vec<String>),
    Integers(Vec<i32>),
}

/// Public representation of a configuration item (`struct module_config_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModuleConfig {
    pub i_type: u8,
    pub psz_type: Option<String>,
    pub psz_name: Option<String>,
    pub psz_text: Option<String>,
    pub psz_longtext: Option<String>,
    pub value: ModuleValue,
    pub orig: ModuleValue,
    pub min: ModuleValue,
    pub max: ModuleValue,
    pub list_count: u16,
    pub list: ModuleConfigList,
    pub list_text: Vec<String>,
}

/// Atomic runtime storage for a configuration parameter (`struct vlc_param::value`).
#[derive(Debug, Default)]
pub struct VlcParamAtomicValue {
    pub i: AtomicI64,
    f_bits: AtomicU32,
    str_val: RwLock<Option<String>>,
}

impl VlcParamAtomicValue {
    /// Reads the current integer/boolean value atomically.
    pub fn load_int(&self, order: Ordering) -> i64 {
        self.i.load(order)
    }

    /// Stores the current integer/boolean value atomically.
    pub fn store_int(&self, val: i64, order: Ordering) {
        self.i.store(val, order);
    }

    /// Reads the current floating-point value atomically.
    pub fn load_float(&self, order: Ordering) -> f32 {
        f32::from_bits(self.f_bits.load(order))
    }

    /// Stores the current floating-point value atomically.
    pub fn store_float(&self, val: f32, order: Ordering) {
        self.f_bits.store(val.to_bits(), order);
    }

    /// Reads a clone of the current string value.
    pub fn load_str(&self) -> Option<String> {
        self.str_val.read().ok().and_then(|g| g.clone())
    }

    /// Replaces the current string value.
    pub fn store_str(&self, val: Option<&str>) {
        if let Ok(mut g) = self.str_val.write() {
            *g = val.map(str::to_owned);
        }
    }
}

/// Internal configuration parameter (`struct vlc_param`).
#[derive(Debug)]
pub struct VlcParam {
    pub value: VlcParamAtomicValue,
    pub owner_plugin_id: usize,
    pub shortname: Option<char>,
    pub internal: bool,
    pub unsaved: bool,
    pub safe: bool,
    pub obsolete: bool,
    pub item: ModuleConfig,
}

impl VlcParam {
    fn new(owner_plugin_id: usize) -> Self {
        Self {
            value: VlcParamAtomicValue::default(),
            owner_plugin_id,
            shortname: None,
            internal: false,
            unsaved: false,
            safe: false,
            obsolete: false,
            item: ModuleConfig::default(),
        }
    }
}

/// Sets the runtime string value of a `VlcParam` (`vlc_param_SetString`).
pub fn vlc_param_set_string(param: &mut VlcParam, value: Option<&str>) {
    param.item.value.psz = value.map(str::to_owned);
    param.value.store_str(value);
}

// ---------------------------------------------------------------------------
// Module & Plugin structures (`module_t` and `vlc_plugin_t`)
// ---------------------------------------------------------------------------

/// Internal module descriptor (`module_t` / `struct module_t`).
#[derive(Debug, Clone)]
pub struct VlcModule {
    pub plugin_id: usize,
    pub next: Option<usize>,
    pub shortcuts: Vec<String>,
    pub psz_shortname: Option<String>,
    pub psz_longname: Option<String>,
    pub psz_help: Option<String>,
    pub psz_help_html: Option<String>,
    pub psz_capability: Option<String>,
    pub i_score: i32,
    pub activate_name: Option<String>,
    pub deactivate_name: Option<String>,
    pub pf_activate: Option<VlcActivateRef>,
    pub deactivate: Option<VlcDeactivateRef>,
}

impl VlcModule {
    fn new(plugin_id: usize, score: i32) -> Self {
        Self {
            plugin_id,
            next: None,
            shortcuts: Vec::new(),
            psz_shortname: None,
            psz_longname: None,
            psz_help: None,
            psz_help_html: None,
            psz_capability: None,
            i_score: score,
            activate_name: None,
            deactivate_name: None,
            pf_activate: None,
            deactivate: None,
        }
    }

    /// Returns the number of shortcuts registered on this module (`i_shortcuts`).
    pub fn i_shortcuts(&self) -> usize {
        self.shortcuts.len()
    }
}

/// Configuration block owned by a plugin (`vlc_plugin_t::conf`).
#[derive(Debug, Default)]
pub struct VlcPluginConfig {
    pub params: Vec<VlcParam>,
    pub size: usize,
    pub count: usize,
    pub booleans: usize,
}

/// Frees all configuration parameters in a plugin (`config_Free`).
pub fn config_free(conf: &mut VlcPluginConfig) {
    conf.params.clear();
    conf.size = 0;
    conf.count = 0;
    conf.booleans = 0;
}

static NEXT_PLUGIN_ID: AtomicUsize = AtomicUsize::new(1);

/// VLC plug-in container (`vlc_plugin_t`).
#[derive(Debug)]
pub struct VlcPlugin {
    pub id: usize,
    pub first_module: Option<usize>,
    pub modules: Vec<VlcModule>,
    pub modules_count: usize,
    pub textdomain: Option<String>,
    pub conf: VlcPluginConfig,
    pub unloadable: bool,
    pub handle: AtomicUsize,
    pub abspath: Option<String>,
    pub path: Option<String>,
    pub mtime: i64,
    pub size: u64,
}

impl VlcPlugin {
    /// Iterates over the plugin's modules in exact `plugin->module -> next` order.
    pub fn iter_modules(&self) -> VlcModuleIter<'_> {
        VlcModuleIter {
            plugin: self,
            cursor: self.first_module,
        }
    }

    /// Returns the ordered list of module indices in `plugin->module -> next` order.
    pub fn module_indices(&self) -> Vec<usize> {
        let mut out = Vec::with_capacity(self.modules_count);
        let mut cur = self.first_module;
        while let Some(idx) = cur {
            out.push(idx);
            cur = self.modules.get(idx).and_then(|m| m.next);
        }
        out
    }

    /// Looks up a module by its arena index.
    pub fn module(&self, idx: usize) -> Option<&VlcModule> {
        self.modules.get(idx)
    }

    /// Looks up a mutable module by its arena index.
    pub fn module_mut(&mut self, idx: usize) -> Option<&mut VlcModule> {
        self.modules.get_mut(idx)
    }

    /// Looks up a configuration parameter by index.
    pub fn param(&self, idx: usize) -> Option<&VlcParam> {
        self.conf.params.get(idx)
    }

    /// Looks up a mutable configuration parameter by index.
    pub fn param_mut(&mut self, idx: usize) -> Option<&mut VlcParam> {
        self.conf.params.get_mut(idx)
    }
}

/// Iterator over modules in a `VlcPlugin` following the `next` chain.
pub struct VlcModuleIter<'a> {
    plugin: &'a VlcPlugin,
    cursor: Option<usize>,
}

impl<'a> Iterator for VlcModuleIter<'a> {
    type Item = &'a VlcModule;

    fn next(&mut self) -> Option<Self::Item> {
        let idx = self.cursor?;
        let module = self.plugin.modules.get(idx)?;
        self.cursor = module.next;
        Some(module)
    }
}

// ---------------------------------------------------------------------------
// Core lifecycle functions (`vlc_module_create`, `vlc_plugin_create`, etc.)
// ---------------------------------------------------------------------------

/// Creates a new module attached to `plugin` (`vlc_module_create`).
///
/// Preserves the upstream invariant that the first module stays at the head
/// (`plugin.first_module`) while subsequent modules are linked directly after it.
pub fn vlc_module_create(plugin: &mut VlcPlugin) -> usize {
    let parent_idx = plugin.first_module;
    let score = parent_idx
        .and_then(|i| plugin.modules.get(i))
        .map(|p| p.i_score)
        .unwrap_or(1);

    let idx = plugin.modules.len();
    let mut module = VlcModule::new(plugin.id, score);

    if let Some(p_idx) = parent_idx {
        module.next = plugin.modules[p_idx].next;
        plugin.modules[p_idx].next = Some(idx);
    } else {
        module.next = None;
        plugin.first_module = Some(idx);
    }

    plugin.modules.push(module);
    plugin.modules_count += 1;
    idx
}

/// Destroys all modules attached to `plugin` (`vlc_module_destroy`).
pub fn vlc_module_destroy(plugin: &mut VlcPlugin) {
    let mut cur = plugin.first_module.take();
    while let Some(idx) = cur {
        cur = plugin.modules.get_mut(idx).and_then(|m| m.next.take());
    }
    plugin.modules.clear();
    plugin.modules_count = 0;
}

/// Allocates and initializes a new `VlcPlugin` (`vlc_plugin_create`).
pub fn vlc_plugin_create() -> VlcPlugin {
    VlcPlugin {
        id: NEXT_PLUGIN_ID.fetch_add(1, Ordering::Relaxed),
        first_module: None,
        modules: Vec::new(),
        modules_count: 0,
        textdomain: None,
        conf: VlcPluginConfig::default(),
        unloadable: true,
        handle: AtomicUsize::new(0),
        abspath: None,
        path: None,
        mtime: 0,
        size: 0,
    }
}

/// Destroys a `VlcPlugin`, checking unloadable handle invariants (`vlc_plugin_destroy`).
pub fn vlc_plugin_destroy(mut plugin: VlcPlugin) {
    debug_assert!(!plugin.unloadable || plugin.handle.load(Ordering::SeqCst) == 0);
    if plugin.first_module.is_some() {
        vlc_module_destroy(&mut plugin);
    }
    config_free(&mut plugin.conf);
}

/// Creates and appends a configuration parameter entry (`vlc_config_create`).
pub fn vlc_config_create(plugin: &mut VlcPlugin, item_type: u8) -> usize {
    let idx = plugin.conf.size;
    let mut param = VlcParam::new(plugin.id);

    if is_config_integer_type(item_type) {
        param.item.max.i = i64::MAX;
        param.item.min.i = i64::MIN;
    } else if is_config_float_type(item_type) {
        param.item.max.f = f32::MAX;
        param.item.min.f = -f32::MAX;
    } else {
        param.value.store_str(None);
    }
    param.item.i_type = item_type;

    if config_item(item_type) {
        plugin.conf.count += 1;
        if item_type == CONFIG_ITEM_BOOL {
            plugin.conf.booleans += 1;
        }
    }
    plugin.conf.size += 1;
    plugin.conf.params.push(param);
    idx
}

// ---------------------------------------------------------------------------
// Descriptor & symbol callbacks (`vlc_plugin_desc_cb`, `vlc_plugin_gpa_cb`)
// ---------------------------------------------------------------------------

/// Target handle passed to `vlc_plugin_desc_cb` (replaces C `void *tgt`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcTarget {
    Plugin,
    Module(usize),
    Param(usize),
}

/// Typed representation of the variadic properties accepted by `vlc_plugin_desc_cb`.
#[derive(Debug, Clone)]
pub enum VlcModuleProp<'a> {
    ModuleCreate,
    ConfigCreate(u8),
    ModuleCpuRequirement(u32),
    ModuleShortcut(&'a [&'a str]),
    ModuleCapability(&'a str),
    ModuleScore(i32),
    ModuleCbOpen {
        name: Option<&'a str>,
        cb: VlcActivateRef,
    },
    ModuleCbClose {
        name: Option<&'a str>,
        cb: VlcDeactivateRef,
    },
    ModuleNoUnload,
    ModuleName(&'a str),
    ModuleShortname(&'a str),
    ModuleDescription(&'a str),
    ModuleHelp(&'a str),
    ModuleHelpHtml(&'a str),
    ModuleTextdomain(&'a str),
    ConfigName(&'a str),
    ConfigValueInt(i64),
    ConfigValueFloat(f64),
    ConfigValueString(Option<&'a str>),
    ConfigRangeInt {
        min: i64,
        max: i64,
    },
    ConfigRangeFloat {
        min: f64,
        max: f64,
    },
    ConfigVolatile,
    ConfigPrivate,
    ConfigRemoved,
    ConfigCapability(Option<&'a str>),
    ConfigShortcut(char),
    ConfigSafe,
    ConfigDesc {
        text: Option<&'a str>,
        longtext: Option<&'a str>,
    },
    ConfigListInt {
        values: &'a [i32],
        texts: &'a [&'a str],
    },
    ConfigListString {
        values: &'a [&'a str],
        texts: &'a [&'a str],
    },
    Unknown(i32),
}

impl<'a> VlcModuleProp<'a> {
    /// Returns the matching upstream `VLC_MODULE_*` / `VLC_CONFIG_*` integer ID.
    pub const fn prop_id(&self) -> i32 {
        match self {
            Self::ModuleCreate => VLC_MODULE_CREATE,
            Self::ConfigCreate(_) => VLC_CONFIG_CREATE,
            Self::ModuleCpuRequirement(_) => VLC_MODULE_CPU_REQUIREMENT,
            Self::ModuleShortcut(_) => VLC_MODULE_SHORTCUT,
            Self::ModuleCapability(_) => VLC_MODULE_CAPABILITY,
            Self::ModuleScore(_) => VLC_MODULE_SCORE,
            Self::ModuleCbOpen { .. } => VLC_MODULE_CB_OPEN,
            Self::ModuleCbClose { .. } => VLC_MODULE_CB_CLOSE,
            Self::ModuleNoUnload => VLC_MODULE_NO_UNLOAD,
            Self::ModuleName(_) => VLC_MODULE_NAME,
            Self::ModuleShortname(_) => VLC_MODULE_SHORTNAME,
            Self::ModuleDescription(_) => VLC_MODULE_DESCRIPTION,
            Self::ModuleHelp(_) => VLC_MODULE_HELP,
            Self::ModuleHelpHtml(_) => VLC_MODULE_HELP_HTML,
            Self::ModuleTextdomain(_) => VLC_MODULE_TEXTDOMAIN,
            Self::ConfigName(_) => VLC_CONFIG_NAME,
            Self::ConfigValueInt(_) | Self::ConfigValueFloat(_) | Self::ConfigValueString(_) => {
                VLC_CONFIG_VALUE
            }
            Self::ConfigRangeInt { .. } | Self::ConfigRangeFloat { .. } => VLC_CONFIG_RANGE,
            Self::ConfigVolatile => VLC_CONFIG_VOLATILE,
            Self::ConfigPrivate => VLC_CONFIG_PRIVATE,
            Self::ConfigRemoved => VLC_CONFIG_REMOVED,
            Self::ConfigCapability(_) => VLC_CONFIG_CAPABILITY,
            Self::ConfigShortcut(_) => VLC_CONFIG_SHORTCUT,
            Self::ConfigSafe => VLC_CONFIG_SAFE,
            Self::ConfigDesc { .. } => VLC_CONFIG_DESC,
            Self::ConfigListInt { .. } | Self::ConfigListString { .. } => VLC_CONFIG_LIST,
            Self::Unknown(id) => *id,
        }
    }
}

fn require_module_idx(target: VlcTarget) -> VlcResult<usize> {
    match target {
        VlcTarget::Module(idx) => Ok(idx),
        _ => Err(VlcError::InvalidArg("expected module target".to_owned())),
    }
}

fn require_param_idx(target: VlcTarget) -> VlcResult<usize> {
    match target {
        VlcTarget::Param(idx) => Ok(idx),
        _ => Err(VlcError::InvalidArg("expected config param target".to_owned())),
    }
}

/// Plug-in descriptor callback (`vlc_plugin_desc_cb`).
///
/// Populates modules, configuration items, and properties of a plug-in from
/// its descriptor stream. Returns `Some(VlcTarget::Module(idx))` or
/// `Some(VlcTarget::Param(idx))` when a new module or config item is created.
pub fn vlc_plugin_desc_cb(
    plugin: &mut VlcPlugin,
    target: VlcTarget,
    prop: VlcModuleProp<'_>,
) -> VlcResult<Option<VlcTarget>> {
    match prop {
        VlcModuleProp::ModuleCreate => {
            let super_idx = plugin.first_module;
            let sub_idx = vlc_module_create(plugin);
            if let Some(s_idx) = super_idx {
                let first_shortcut = plugin.modules[s_idx].shortcuts.first().cloned();
                let shortname = plugin.modules[s_idx].psz_shortname.clone();
                let longname = plugin.modules[s_idx].psz_longname.clone();
                let capability = plugin.modules[s_idx].psz_capability.clone();

                let sub = &mut plugin.modules[sub_idx];
                if let Some(sc) = first_shortcut {
                    sub.shortcuts = vec![sc];
                }
                sub.psz_shortname = shortname;
                sub.psz_longname = longname;
                sub.psz_capability = capability;
            }
            Ok(Some(VlcTarget::Module(sub_idx)))
        }

        VlcModuleProp::ConfigCreate(item_type) => {
            let idx = vlc_config_create(plugin, item_type);
            Ok(Some(VlcTarget::Param(idx)))
        }

        VlcModuleProp::ModuleShortcut(tab) => {
            let m_idx = require_module_idx(target)?;
            let module = plugin
                .module_mut(m_idx)
                .ok_or_else(|| VlcError::NotFound("module index out of range".to_owned()))?;
            let total = module.shortcuts.len().saturating_add(tab.len());
            if total > MODULE_SHORTCUT_MAX {
                return Err(VlcError::InvalidArg(format!(
                    "shortcut count {total} exceeds MODULE_SHORTCUT_MAX ({MODULE_SHORTCUT_MAX})"
                )));
            }
            module.shortcuts.extend(tab.iter().map(|s| (*s).to_owned()));
            Ok(None)
        }

        VlcModuleProp::ModuleCapability(cap) => {
            let m_idx = require_module_idx(target)?;
            let module = plugin
                .module_mut(m_idx)
                .ok_or_else(|| VlcError::NotFound("module index out of range".to_owned()))?;
            module.psz_capability = Some(cap.to_owned());
            Ok(None)
        }

        VlcModuleProp::ModuleScore(score) => {
            let m_idx = require_module_idx(target)?;
            let module = plugin
                .module_mut(m_idx)
                .ok_or_else(|| VlcError::NotFound("module index out of range".to_owned()))?;
            module.i_score = score;
            Ok(None)
        }

        VlcModuleProp::ModuleCbOpen { name, cb } => {
            let m_idx = require_module_idx(target)?;
            let module = plugin
                .module_mut(m_idx)
                .ok_or_else(|| VlcError::NotFound("module index out of range".to_owned()))?;
            module.activate_name = name.map(str::to_owned);
            module.pf_activate = Some(cb);
            Ok(None)
        }

        VlcModuleProp::ModuleCbClose { name, cb } => {
            let m_idx = require_module_idx(target)?;
            let module = plugin
                .module_mut(m_idx)
                .ok_or_else(|| VlcError::NotFound("module index out of range".to_owned()))?;
            module.deactivate_name = name.map(str::to_owned);
            module.deactivate = Some(cb);
            Ok(None)
        }

        VlcModuleProp::ModuleNoUnload => {
            plugin.unloadable = false;
            Ok(None)
        }

        VlcModuleProp::ModuleName(value) => {
            let m_idx = require_module_idx(target)?;
            let module = plugin
                .module_mut(m_idx)
                .ok_or_else(|| VlcError::NotFound("module index out of range".to_owned()))?;
            if !module.shortcuts.is_empty() {
                return Err(VlcError::InvalidArg(
                    "VLC_MODULE_NAME requires shortcuts to be empty".to_owned(),
                ));
            }
            if module.psz_longname.is_some() {
                return Err(VlcError::InvalidArg(
                    "VLC_MODULE_NAME requires psz_longname to be unset".to_owned(),
                ));
            }
            module.shortcuts = vec![value.to_owned()];
            module.psz_longname = Some(value.to_owned());
            Ok(None)
        }

        VlcModuleProp::ModuleShortname(shortname) => {
            let m_idx = require_module_idx(target)?;
            let module = plugin
                .module_mut(m_idx)
                .ok_or_else(|| VlcError::NotFound("module index out of range".to_owned()))?;
            module.psz_shortname = Some(shortname.to_owned());
            Ok(None)
        }

        VlcModuleProp::ModuleDescription(desc) => {
            let m_idx = require_module_idx(target)?;
            let module = plugin
                .module_mut(m_idx)
                .ok_or_else(|| VlcError::NotFound("module index out of range".to_owned()))?;
            module.psz_longname = Some(desc.to_owned());
            Ok(None)
        }

        VlcModuleProp::ModuleHelp(help) => {
            let m_idx = require_module_idx(target)?;
            let module = plugin
                .module_mut(m_idx)
                .ok_or_else(|| VlcError::NotFound("module index out of range".to_owned()))?;
            module.psz_help = Some(help.to_owned());
            Ok(None)
        }

        VlcModuleProp::ModuleHelpHtml(help_html) => {
            let m_idx = require_module_idx(target)?;
            let module = plugin
                .module_mut(m_idx)
                .ok_or_else(|| VlcError::NotFound("module index out of range".to_owned()))?;
            module.psz_help_html = Some(help_html.to_owned());
            Ok(None)
        }

        VlcModuleProp::ModuleTextdomain(domain) => {
            plugin.textdomain = Some(domain.to_owned());
            Ok(None)
        }

        VlcModuleProp::ConfigName(name) => {
            let p_idx = require_param_idx(target)?;
            let param = plugin
                .param_mut(p_idx)
                .ok_or_else(|| VlcError::NotFound("param index out of range".to_owned()))?;
            param.item.psz_name = Some(name.to_owned());
            Ok(None)
        }

        VlcModuleProp::ConfigValueInt(v) => {
            let p_idx = require_param_idx(target)?;
            let param = plugin
                .param_mut(p_idx)
                .ok_or_else(|| VlcError::NotFound("param index out of range".to_owned()))?;
            let ty = param.item.i_type;
            if is_config_integer_type(ty) || !config_item(ty) {
                param.item.orig.i = v;
                param.item.value.i = v;
                param.value.store_int(v, Ordering::Relaxed);
            }
            Ok(None)
        }

        VlcModuleProp::ConfigValueFloat(v) => {
            let p_idx = require_param_idx(target)?;
            let param = plugin
                .param_mut(p_idx)
                .ok_or_else(|| VlcError::NotFound("param index out of range".to_owned()))?;
            if is_config_float_type(param.item.i_type) {
                let f = v as f32;
                param.item.orig.f = f;
                param.item.value.f = f;
                param.value.store_float(f, Ordering::Relaxed);
            }
            Ok(None)
        }

        VlcModuleProp::ConfigValueString(v) => {
            let p_idx = require_param_idx(target)?;
            let param = plugin
                .param_mut(p_idx)
                .ok_or_else(|| VlcError::NotFound("param index out of range".to_owned()))?;
            if is_config_string_type(param.item.i_type) {
                param.item.orig.psz = v.map(str::to_owned);
                vlc_param_set_string(param, v);
            }
            Ok(None)
        }

        VlcModuleProp::ConfigRangeInt { min, max } => {
            let p_idx = require_param_idx(target)?;
            let param = plugin
                .param_mut(p_idx)
                .ok_or_else(|| VlcError::NotFound("param index out of range".to_owned()))?;
            if !is_config_float_type(param.item.i_type) {
                param.item.min.i = min;
                param.item.max.i = max;
            }
            Ok(None)
        }

        VlcModuleProp::ConfigRangeFloat { min, max } => {
            let p_idx = require_param_idx(target)?;
            let param = plugin
                .param_mut(p_idx)
                .ok_or_else(|| VlcError::NotFound("param index out of range".to_owned()))?;
            if is_config_float_type(param.item.i_type) {
                param.item.min.f = min as f32;
                param.item.max.f = max as f32;
            }
            Ok(None)
        }

        VlcModuleProp::ConfigVolatile => {
            let p_idx = require_param_idx(target)?;
            let param = plugin
                .param_mut(p_idx)
                .ok_or_else(|| VlcError::NotFound("param index out of range".to_owned()))?;
            param.unsaved = true;
            Ok(None)
        }

        VlcModuleProp::ConfigPrivate => {
            let p_idx = require_param_idx(target)?;
            let param = plugin
                .param_mut(p_idx)
                .ok_or_else(|| VlcError::NotFound("param index out of range".to_owned()))?;
            param.internal = true;
            Ok(None)
        }

        VlcModuleProp::ConfigRemoved => {
            let p_idx = require_param_idx(target)?;
            let param = plugin
                .param_mut(p_idx)
                .ok_or_else(|| VlcError::NotFound("param index out of range".to_owned()))?;
            param.obsolete = true;
            Ok(None)
        }

        VlcModuleProp::ConfigCapability(cap) => {
            let p_idx = require_param_idx(target)?;
            let param = plugin
                .param_mut(p_idx)
                .ok_or_else(|| VlcError::NotFound("param index out of range".to_owned()))?;
            param.item.psz_type = cap.map(str::to_owned);
            Ok(None)
        }

        VlcModuleProp::ConfigShortcut(c) => {
            if c == '\0' || c == '?' || c == ':' {
                return Err(VlcError::InvalidArg(format!(
                    "invalid config shortcut character: {c:?}"
                )));
            }
            let p_idx = require_param_idx(target)?;
            let param = plugin
                .param_mut(p_idx)
                .ok_or_else(|| VlcError::NotFound("param index out of range".to_owned()))?;
            param.shortname = Some(c);
            Ok(None)
        }

        VlcModuleProp::ConfigSafe => {
            let p_idx = require_param_idx(target)?;
            let param = plugin
                .param_mut(p_idx)
                .ok_or_else(|| VlcError::NotFound("param index out of range".to_owned()))?;
            param.safe = true;
            Ok(None)
        }

        VlcModuleProp::ConfigDesc { text, longtext } => {
            let p_idx = require_param_idx(target)?;
            let param = plugin
                .param_mut(p_idx)
                .ok_or_else(|| VlcError::NotFound("param index out of range".to_owned()))?;
            param.item.psz_text = text.map(str::to_owned);
            param.item.psz_longtext = longtext.map(str::to_owned);
            Ok(None)
        }

        VlcModuleProp::ConfigListInt { values, texts } => {
            let p_idx = require_param_idx(target)?;
            let param = plugin
                .param_mut(p_idx)
                .ok_or_else(|| VlcError::NotFound("param index out of range".to_owned()))?;
            if param.item.list_count != 0 {
                return Err(VlcError::InvalidArg(
                    "cannot replace existing config choices".to_owned(),
                ));
            }
            let len = values.len();
            if len == 0 {
                return Ok(None);
            }
            if !is_config_integer_type(param.item.i_type) {
                return Ok(None);
            }
            if texts.len() < len || len > u16::MAX as usize {
                return Err(VlcError::InvalidArg(
                    "mismatched or oversized config list".to_owned(),
                ));
            }
            param.item.list = ModuleConfigList::Integers(values.to_vec());
            param.item.list_text = texts[..len].iter().map(|s| (*s).to_owned()).collect();
            param.item.list_count = len as u16;
            Ok(None)
        }

        VlcModuleProp::ConfigListString { values, texts } => {
            let p_idx = require_param_idx(target)?;
            let param = plugin
                .param_mut(p_idx)
                .ok_or_else(|| VlcError::NotFound("param index out of range".to_owned()))?;
            if param.item.list_count != 0 {
                return Err(VlcError::InvalidArg(
                    "cannot replace existing config choices".to_owned(),
                ));
            }
            let len = values.len();
            if len == 0 {
                return Ok(None);
            }
            if !is_config_string_type(param.item.i_type) {
                return Ok(None);
            }
            if texts.len() < len || len > u16::MAX as usize {
                return Err(VlcError::InvalidArg(
                    "mismatched or oversized config list".to_owned(),
                ));
            }
            param.item.list =
                ModuleConfigList::Strings(values.iter().map(|s| (*s).to_owned()).collect());
            param.item.list_text = texts[..len].iter().map(|s| (*s).to_owned()).collect();
            param.item.list_count = len as u16;
            Ok(None)
        }

        VlcModuleProp::ModuleCpuRequirement(_) => Ok(None),

        VlcModuleProp::Unknown(propid) => Err(VlcError::Unsupported(format!(
            "LibVLC: unknown module property {propid}"
        ))),
    }
}

/// Sink passed to plugin entry descriptors so the exact same entry function can
/// serve both `vlc_plugin_describe` and `vlc_plugin_resolve`.
pub struct VlcPluginSink<'a> {
    mode: SinkMode<'a>,
}

enum SinkMode<'a> {
    Describe(&'a mut VlcPlugin),
    GetSymbols(&'a mut VlcSymbolTable),
}

impl<'a> VlcPluginSink<'a> {
    /// Applies a module or configuration property (`vlc_set_cb`).
    pub fn set(
        &mut self,
        target: VlcTarget,
        prop: VlcModuleProp<'_>,
    ) -> VlcResult<Option<VlcTarget>> {
        match &mut self.mode {
            SinkMode::Describe(plugin) => vlc_plugin_desc_cb(plugin, target, prop),
            SinkMode::GetSymbols(syms) => match &prop {
                VlcModuleProp::ModuleCreate => Ok(Some(VlcTarget::Module(0))),
                VlcModuleProp::ConfigCreate(_) => Ok(Some(VlcTarget::Param(0))),
                _ => {
                    vlc_plugin_gpa_cb(syms, target, prop)?;
                    Ok(None)
                }
            },
        }
    }

    /// Convenience helper mirroring `vlc_plugin_set(VLC_MODULE_CREATE, ...)`.
    pub fn create_module(&mut self) -> VlcResult<VlcTarget> {
        self.set(VlcTarget::Plugin, VlcModuleProp::ModuleCreate)?
            .ok_or_else(|| VlcError::Generic("ModuleCreate did not yield a target".to_owned()))
    }

    /// Convenience helper mirroring `vlc_plugin_set(VLC_CONFIG_CREATE, ...)`.
    pub fn create_config(&mut self, item_type: u8) -> VlcResult<VlcTarget> {
        self.set(VlcTarget::Plugin, VlcModuleProp::ConfigCreate(item_type))?
            .ok_or_else(|| VlcError::Generic("ConfigCreate did not yield a target".to_owned()))
    }

    /// Convenience helper mirroring `vlc_module_set(...)`.
    pub fn module_set(&mut self, module: VlcTarget, prop: VlcModuleProp<'_>) -> VlcResult<()> {
        self.set(module, prop).map(|_| ())
    }

    /// Convenience helper mirroring `vlc_config_set(...)`.
    pub fn config_set(&mut self, config: VlcTarget, prop: VlcModuleProp<'_>) -> VlcResult<()> {
        self.set(config, prop).map(|_| ())
    }
}

/// Runs a plug-in descriptor, loading its module and configuration metadata (`vlc_plugin_describe`).
pub fn vlc_plugin_describe<F>(mut entry: F) -> VlcResult<VlcPlugin>
where
    F: FnMut(&mut VlcPluginSink<'_>) -> VlcResult<()>,
{
    let mut plugin = vlc_plugin_create();
    let res = {
        let mut sink = VlcPluginSink {
            mode: SinkMode::Describe(&mut plugin),
        };
        entry(&mut sink)
    };
    match res {
        Ok(()) => Ok(plugin),
        Err(err) => {
            vlc_plugin_destroy(plugin);
            Err(err)
        }
    }
}

// ---------------------------------------------------------------------------
// Symbol extraction & resolution (`vlc_plugin_symbol`, `vlc_plugin_resolve`)
// ---------------------------------------------------------------------------

/// Value stored in the plugin symbol table (`struct vlc_plugin_symbol`).
#[derive(Debug, Clone)]
pub enum VlcPluginSymbol {
    Activate(VlcActivateRef),
    Deactivate(VlcDeactivateRef),
}

impl VlcPluginSymbol {
    /// Returns the underlying symbol address.
    pub const fn addr(&self) -> usize {
        match self {
            Self::Activate(r) => r.addr(),
            Self::Deactivate(r) => r.addr(),
        }
    }
}

/// Ordered symbol map replacing the POSIX `tsearch`/`tfind`/`tdestroy` tree.
pub type VlcSymbolTable = BTreeMap<String, VlcPluginSymbol>;

/// Plug-in symbols callback (`vlc_plugin_gpa_cb`).
///
/// Records `VLC_MODULE_CB_OPEN` and `VLC_MODULE_CB_CLOSE` symbol bindings into `syms`.
pub fn vlc_plugin_gpa_cb(
    syms: &mut VlcSymbolTable,
    _target: VlcTarget,
    prop: VlcModuleProp<'_>,
) -> VlcResult<()> {
    let (name, sym) = match prop {
        VlcModuleProp::ModuleCbOpen { name, cb } => (name, VlcPluginSymbol::Activate(cb)),
        VlcModuleProp::ModuleCbClose { name, cb } => (name, VlcPluginSymbol::Deactivate(cb)),
        _ => return Ok(()),
    };

    let Some(name) = name else {
        return Err(VlcError::InvalidArg("plugin symbol name is missing".to_owned()));
    };

    if let Some(existing) = syms.get(name) {
        if existing.addr() != sym.addr() {
            return Err(VlcError::InvalidArg(format!(
                "duplicate symbol {name:?} with mismatched address (0x{:x} != 0x{:x})",
                existing.addr(),
                sym.addr()
            )));
        }
        return Ok(());
    }

    syms.insert(name.to_owned(), sym);
    Ok(())
}

/// Extracts all activation/deactivation symbols from a plugin descriptor (`vlc_plugin_get_symbols`).
pub fn vlc_plugin_get_symbols<F>(mut entry: F) -> VlcResult<VlcSymbolTable>
where
    F: FnMut(&mut VlcPluginSink<'_>) -> VlcResult<()>,
{
    let mut syms = VlcSymbolTable::new();
    let mut sink = VlcPluginSink {
        mode: SinkMode::GetSymbols(&mut syms),
    };
    entry(&mut sink)?;
    Ok(syms)
}

/// Clears and releases a symbol table (`vlc_plugin_free_symbols`).
pub fn vlc_plugin_free_symbols(mut syms: VlcSymbolTable) {
    syms.clear();
}

/// Resolves a single symbol name from `syms` (`vlc_plugin_get_symbol`).
///
/// Mirrors C behavior: if `name` is `None`, succeeds and returns `Ok(None)`.
pub fn vlc_plugin_get_symbol<'a>(
    syms: &'a VlcSymbolTable,
    name: Option<&str>,
) -> VlcResult<Option<&'a VlcPluginSymbol>> {
    match name {
        None => Ok(None),
        Some(n) => syms
            .get(n)
            .map(Some)
            .ok_or_else(|| VlcError::NotFound(format!("unresolved plugin symbol {n:?}"))),
    }
}

/// Resolves `pf_activate` and `deactivate` callbacks for every module in `plugin`
/// using `entry` (`vlc_plugin_resolve`).
pub fn vlc_plugin_resolve<F>(plugin: &mut VlcPlugin, entry: F) -> VlcResult<()>
where
    F: FnMut(&mut VlcPluginSink<'_>) -> VlcResult<()>,
{
    let syms = vlc_plugin_get_symbols(entry)?;
    let order = plugin.module_indices();
    let mut res = Ok(());

    for idx in order {
        let act_name = plugin.modules[idx].activate_name.clone();
        let deact_name = plugin.modules[idx].deactivate_name.clone();

        let act_sym = match vlc_plugin_get_symbol(&syms, act_name.as_deref()) {
            Ok(Some(VlcPluginSymbol::Activate(r))) => Some(r.clone()),
            Ok(Some(VlcPluginSymbol::Deactivate(d))) => Some(VlcActivateRef::from_addr(d.addr())),
            Ok(None) => None,
            Err(e) => {
                res = Err(e);
                break;
            }
        };

        let deact_sym = match vlc_plugin_get_symbol(&syms, deact_name.as_deref()) {
            Ok(Some(VlcPluginSymbol::Deactivate(d))) => Some(d.clone()),
            Ok(Some(VlcPluginSymbol::Activate(r))) => Some(VlcDeactivateRef::from_addr(r.addr())),
            Ok(None) => None,
            Err(e) => {
                res = Err(e);
                break;
            }
        };

        plugin.modules[idx].pf_activate = act_sym;
        plugin.modules[idx].deactivate = deact_sym;
    }

    vlc_plugin_free_symbols(syms);
    res
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_open(_obj: &mut dyn Any) -> i32 {
        42
    }

    fn dummy_sub_open(_obj: &mut dyn Any) -> i32 {
        99
    }

    fn dummy_close(_obj: &mut dyn Any) {}

    #[test]
    fn config_type_predicates_match_vlc_bitmasks() {
        assert!(is_config_integer_type(CONFIG_ITEM_INTEGER));
        assert!(is_config_integer_type(CONFIG_ITEM_RGB));
        assert!(is_config_integer_type(CONFIG_ITEM_BOOL));
        assert!(!is_config_integer_type(CONFIG_ITEM_FLOAT));
        assert!(!is_config_integer_type(CONFIG_ITEM_STRING));

        assert!(is_config_float_type(CONFIG_ITEM_FLOAT));
        assert!(!is_config_float_type(CONFIG_ITEM_INTEGER));

        assert!(is_config_string_type(CONFIG_ITEM_STRING));
        assert!(is_config_string_type(CONFIG_ITEM_PASSWORD));
        assert!(is_config_string_type(CONFIG_ITEM_KEY));
        assert!(is_config_string_type(CONFIG_ITEM_LOADFILE));

        assert!(config_item(CONFIG_ITEM_BOOL));
        assert!(!config_item(CONFIG_SUBCATEGORY));
        assert!(!config_item(CONFIG_SECTION));
        assert_eq!(config_class(CONFIG_ITEM_RGB), CONFIG_ITEM_INTEGER);
    }

    #[test]
    fn plugin_describe_inherits_and_orders_submodules() {
        let plugin = vlc_plugin_describe(|sink| {
            let m0 = sink.create_module()?;
            sink.module_set(m0, VlcModuleProp::ModuleName("main_mod"))?;
            sink.module_set(m0, VlcModuleProp::ModuleShortname("Main"))?;
            sink.module_set(m0, VlcModuleProp::ModuleCapability("video filter"))?;
            sink.module_set(m0, VlcModuleProp::ModuleScore(50))?;
            sink.module_set(m0, VlcModuleProp::ModuleShortcut(&["alias1", "alias2"]))?;
            sink.module_set(m0, VlcModuleProp::ModuleNoUnload)?;
            sink.module_set(m0, VlcModuleProp::ModuleTextdomain("vlc"))?;

            let m1 = sink.create_module()?;
            sink.module_set(m1, VlcModuleProp::ModuleScore(10))?;

            let m2 = sink.create_module()?;
            sink.module_set(m2, VlcModuleProp::ModuleScore(20))?;

            let cfg = sink.create_config(CONFIG_ITEM_INTEGER)?;
            sink.config_set(cfg, VlcModuleProp::ConfigName("threads"))?;
            sink.config_set(cfg, VlcModuleProp::ConfigValueInt(4))?;
            sink.config_set(cfg, VlcModuleProp::ConfigRangeInt { min: 1, max: 64 })?;
            sink.config_set(cfg, VlcModuleProp::ConfigShortcut('t'))?;
            sink.config_set(
                cfg,
                VlcModuleProp::ConfigListInt {
                    values: &[1, 4],
                    texts: &["Single", "Quad"],
                },
            )?;

            let bcfg = sink.create_config(CONFIG_ITEM_BOOL)?;
            sink.config_set(bcfg, VlcModuleProp::ConfigName("fast"))?;
            sink.config_set(bcfg, VlcModuleProp::ConfigValueInt(1))?;
            Ok(())
        })
        .expect("describe must succeed");

        assert_eq!(plugin.modules_count, 3);
        assert!(!plugin.unloadable);
        assert_eq!(plugin.textdomain.as_deref(), Some("vlc"));

        // First module stays head; later submodules insert right after head: [0, 2, 1]
        let scores: Vec<i32> = plugin.iter_modules().map(|m| m.i_score).collect();
        assert_eq!(scores, vec![50, 20, 10]);

        let sub = plugin.module(1).unwrap();
        assert_eq!(sub.shortcuts, vec!["main_mod"]);
        assert_eq!(sub.psz_shortname.as_deref(), Some("Main"));
        assert_eq!(sub.psz_capability.as_deref(), Some("video filter"));

        assert_eq!(plugin.conf.size, 2);
        assert_eq!(plugin.conf.count, 2);
        assert_eq!(plugin.conf.booleans, 1);

        let p0 = plugin.param(0).unwrap();
        assert_eq!(p0.item.psz_name.as_deref(), Some("threads"));
        assert_eq!(p0.value.load_int(Ordering::Relaxed), 4);
        assert_eq!(p0.item.min.i, 1);
        assert_eq!(p0.item.max.i, 64);
        assert_eq!(p0.shortname, Some('t'));
        assert_eq!(p0.item.list_count, 2);
    }

    #[test]
    fn plugin_resolve_binds_activate_and_deactivate_symbols() {
        let descriptor = |sink: &mut VlcPluginSink<'_>| -> VlcResult<()> {
            let m0 = sink.create_module()?;
            sink.module_set(m0, VlcModuleProp::ModuleName("codec_main"))?;
            sink.module_set(
                m0,
                VlcModuleProp::ModuleCbOpen {
                    name: Some("OpenDecoder"),
                    cb: VlcActivateRef::from_fn(dummy_open),
                },
            )?;
            sink.module_set(
                m0,
                VlcModuleProp::ModuleCbClose {
                    name: Some("CloseDecoder"),
                    cb: VlcDeactivateRef::from_fn(dummy_close),
                },
            )?;

            let m1 = sink.create_module()?;
            sink.module_set(
                m1,
                VlcModuleProp::ModuleCbOpen {
                    name: Some("OpenSub"),
                    cb: VlcActivateRef::from_fn(dummy_sub_open),
                },
            )?;
            Ok(())
        };

        let mut plugin = vlc_plugin_describe(descriptor).unwrap();
        // Clear resolved pointers to verify vlc_plugin_resolve restores them from entry.
        plugin.modules[0].pf_activate = None;
        plugin.modules[0].deactivate = None;
        plugin.modules[1].pf_activate = None;

        vlc_plugin_resolve(&mut plugin, descriptor).unwrap();

        let mut ctx: u8 = 0;
        assert_eq!(
            plugin.modules[0]
                .pf_activate
                .as_ref()
                .and_then(|cb| cb.call(&mut ctx)),
            Some(42)
        );
        assert!(plugin.modules[0].deactivate.is_some());
        assert_eq!(
            plugin.modules[1]
                .pf_activate
                .as_ref()
                .and_then(|cb| cb.call(&mut ctx)),
            Some(99)
        );
        assert!(plugin.modules[1].deactivate.is_none());
    }

    #[test]
    fn shortcut_limit_and_invalid_config_shortcut_rejected() {
        let many: Vec<&str> = (0..=MODULE_SHORTCUT_MAX).map(|_| "s").collect();
        let err = vlc_plugin_describe(|sink| {
            let m = sink.create_module()?;
            sink.module_set(m, VlcModuleProp::ModuleShortcut(&many))
        })
        .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let bad_char = vlc_plugin_describe(|sink| {
            let c = sink.create_config(CONFIG_ITEM_STRING)?;
            sink.config_set(c, VlcModuleProp::ConfigShortcut('?'))
        })
        .unwrap_err();
        assert!(matches!(bad_char, VlcError::InvalidArg(_)));
    }
}
