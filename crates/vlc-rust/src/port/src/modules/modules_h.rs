//! Pure-Rust port of `videolan/vlc` `src/modules/modules.h` (Module management).
//!
//! Upstream provenance:
//! - Source file: `src/modules/modules.h`
//! - Copyright (C) 2001-2016 VLC authors and VideoLAN
//! - Authors: Samuel Hocevar <sam@zoy.org>
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use crate::prelude::*;

/// Maximum number of shortcuts per module (`MODULE_SHORTCUT_MAX`).
pub const MODULE_SHORTCUT_MAX: usize = 20;

/// Magic header for serialized VLC plugin cache blobs.
const CACHE_MAGIC: &[u8; 8] = b"VLCCACHE";
const CACHE_VERSION: u32 = 1;

thread_local! {
    static LAST_DL_ERROR: RefCell<Option<String>> = const { RefCell::new(None) };
}

static NEXT_PLUGIN_ID: AtomicUsize = AtomicUsize::new(1);
static NEXT_DL_ID: AtomicUsize = AtomicUsize::new(1);
static GLOBAL_BANK: OnceLock<Mutex<ModuleBank>> = OnceLock::new();

fn global_bank() -> &'static Mutex<ModuleBank> {
    GLOBAL_BANK.get_or_init(|| Mutex::new(ModuleBank::new()))
}

fn set_dl_error(msg: Option<String>) {
    LAST_DL_ERROR.with(|cell| {
        *cell.borrow_mut() = msg;
    });
}

/// Log severity level for `VlcLogger`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcLogLevel {
    Info,
    Err,
    Warn,
    Dbg,
}

/// Lightweight pure-Rust logger mirroring `struct vlc_logger *`.
#[derive(Debug, Clone, Default)]
pub struct VlcLogger {
    pub entries: Vec<(VlcLogLevel, String)>,
}

impl VlcLogger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn log(&mut self, level: VlcLogLevel, message: impl Into<String>) {
        self.entries.push((level, message.into()));
    }
}

/// Minimal pure-Rust representation of `vlc_object_t`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcObject {
    pub name: String,
    pub object_type: String,
    pub force: bool,
    pub vars: HashMap<String, VlcValue>,
}

impl VlcObject {
    pub fn new(object_type: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            object_type: object_type.into(),
            force: false,
            vars: HashMap::new(),
        }
    }

    pub fn set_var(&mut self, key: impl Into<String>, value: VlcValue) {
        self.vars.insert(key.into(), value);
    }

    pub fn get_var(&self, key: &str) -> Option<&VlcValue> {
        self.vars.get(key)
    }
}

/// Minimal pure-Rust representation of `libvlc_int_t`.
#[derive(Debug, Clone, Default)]
pub struct LibVlcInt {
    pub object: VlcObject,
    pub plugin_paths: Vec<String>,
    pub use_cache: bool,
    pub logger: VlcLogger,
}

impl LibVlcInt {
    pub fn new() -> Self {
        Self {
            object: VlcObject::new("libvlc", "libvlc"),
            plugin_paths: Vec::new(),
            use_cache: true,
            logger: VlcLogger::new(),
        }
    }
}

/// Plugin module activation callback (`pf_activate`).
pub type VlcActivateCb = Arc<dyn Fn(&mut VlcObject) -> VlcResult<()> + Send + Sync>;

/// Plugin deactivation callback (`vlc_deactivate_cb`).
pub type VlcDeactivateCb = Arc<dyn Fn(&mut VlcObject) + Send + Sync>;

/// Configuration item / hint kind (`CONFIG_HINT_*` / `CONFIG_ITEM_*` in `vlc_plugin.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u16)]
pub enum VlcConfigItemType {
    CategoryHint = 0x02,
    SubcategoryHint = 0x07,
    SectionHint = 0x08,
    Float = 1 << 5,
    #[default]
    Integer = 2 << 5,
    Rgb = (2 << 5) | 0x01,
    Bool = 3 << 5,
    String = 4 << 5,
    Password = (4 << 5) | 0x01,
    Key = (4 << 5) | 0x02,
    Module = (4 << 5) | 0x04,
    ModuleCat = (4 << 5) | 0x05,
    ModuleList = (4 << 5) | 0x06,
    ModuleListCat = (4 << 5) | 0x07,
    LoadFile = (4 << 5) | 0x0C,
    SaveFile = (4 << 5) | 0x0D,
    Directory = (4 << 5) | 0x0E,
    Font = (4 << 5) | 0x0F,
}

impl VlcConfigItemType {
    /// Returns `true` if this entry is a real configuration option rather than a UI hint (`CONFIG_ITEM`).
    pub const fn is_option(self) -> bool {
        ((self as u16) & !0x0F) != 0
    }

    /// Returns `true` if this option has boolean type.
    pub const fn is_bool(self) -> bool {
        matches!(self, Self::Bool)
    }

    /// Returns `true` if this option is a string-class option (`IsConfigStringType`).
    pub const fn is_string(self) -> bool {
        ((self as u16) & (Self::String as u16)) != 0
    }

    /// Returns `true` if this option is an integer-class option (`IsConfigIntegerType`).
    pub const fn is_integer(self) -> bool {
        ((self as u16) & (Self::Integer as u16)) != 0
    }

    const fn from_raw(raw: u16) -> Option<Self> {
        match raw {
            0x02 => Some(Self::CategoryHint),
            0x07 => Some(Self::SubcategoryHint),
            0x08 => Some(Self::SectionHint),
            0x20 => Some(Self::Float),
            0x40 => Some(Self::Integer),
            0x41 => Some(Self::Rgb),
            0x60 => Some(Self::Bool),
            0x80 => Some(Self::String),
            0x81 => Some(Self::Password),
            0x82 => Some(Self::Key),
            0x84 => Some(Self::Module),
            0x85 => Some(Self::ModuleCat),
            0x86 => Some(Self::ModuleList),
            0x87 => Some(Self::ModuleListCat),
            0x8C => Some(Self::LoadFile),
            0x8D => Some(Self::SaveFile),
            0x8E => Some(Self::Directory),
            0x8F => Some(Self::Font),
            _ => None,
        }
    }
}

/// Configuration item (`struct vlc_param`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcParam {
    pub name: String,
    pub item_type: VlcConfigItemType,
    pub value: VlcValue,
    pub short_text: Option<String>,
    pub long_text: Option<String>,
    pub is_safe: bool,
    pub is_volatile: bool,
    pub is_private: bool,
    pub is_removed: bool,
}

impl VlcParam {
    pub fn new(name: impl Into<String>, item_type: VlcConfigItemType, value: VlcValue) -> Self {
        Self {
            name: name.into(),
            item_type,
            value,
            short_text: None,
            long_text: None,
            is_safe: false,
            is_volatile: false,
            is_private: false,
            is_removed: false,
        }
    }

    pub const fn is_option(&self) -> bool {
        self.item_type.is_option()
    }

    pub const fn is_bool(&self) -> bool {
        self.item_type.is_bool()
    }
}

/// Plugin configuration storage (`vlc_plugin_t::conf`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcPluginConf {
    /// Table of configuration items (`params`).
    pub params: Vec<VlcParam>,
    /// Total count of all items (`size`).
    pub size: usize,
    /// Count of real options excluding hints (`count`).
    pub count: usize,
    /// Count of options that are of boolean type (`booleans`).
    pub booleans: usize,
}

impl VlcPluginConf {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_param(&mut self, param: VlcParam) {
        self.params.push(param);
        self.recompute_counts();
    }

    pub fn recompute_counts(&mut self) {
        self.size = self.params.len();
        self.count = self.params.iter().filter(|p| p.is_option()).count();
        self.booleans = self.params.iter().filter(|p| p.is_bool()).count();
    }
}

/// Internal module descriptor (`struct module_t`).
#[derive(Clone)]
pub struct Module {
    /// Identifier of the plug-in/library containing this module (`plugin`).
    pub plugin_id: Option<u64>,
    /// Shortcuts to the module (`pp_shortcuts` / `i_shortcuts`).
    pub shortcuts: Vec<String>,
    /// Module short name (`psz_shortname`).
    pub shortname: Option<String>,
    /// Module descriptive name (`psz_longname`).
    pub longname: Option<String>,
    /// Long help plain string for "special" modules (`psz_help`).
    pub help: Option<String>,
    /// Long help HTML string (limited HTML4 subset) (`psz_help_html`).
    pub help_html: Option<String>,
    /// Capability (`psz_capability`).
    pub capability: Option<String>,
    /// Score for the capability (`i_score`).
    pub score: i32,
    /// Symbol name for activation callback (`activate_name`).
    pub activate_name: Option<String>,
    /// Symbol name for deactivation callback (`deactivate_name`).
    pub deactivate_name: Option<String>,
    /// Activation callback (`pf_activate`).
    pub pf_activate: Option<VlcActivateCb>,
    /// Deactivation callback (`deactivate`).
    pub deactivate: Option<VlcDeactivateCb>,
}

impl Default for Module {
    fn default() -> Self {
        Self {
            plugin_id: None,
            shortcuts: Vec::new(),
            shortname: None,
            longname: None,
            help: None,
            help_html: None,
            capability: None,
            score: 0,
            activate_name: None,
            deactivate_name: None,
            pf_activate: None,
            deactivate: None,
        }
    }
}

impl fmt::Debug for Module {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Module")
            .field("plugin_id", &self.plugin_id)
            .field("shortcuts", &self.shortcuts)
            .field("shortname", &self.shortname)
            .field("longname", &self.longname)
            .field("help", &self.help)
            .field("help_html", &self.help_html)
            .field("capability", &self.capability)
            .field("score", &self.score)
            .field("activate_name", &self.activate_name)
            .field("deactivate_name", &self.deactivate_name)
            .field("pf_activate", &self.pf_activate.as_ref().map(|_| "<fn>"))
            .field("deactivate", &self.deactivate.as_ref().map(|_| "<fn>"))
            .finish()
    }
}

impl PartialEq for Module {
    fn eq(&self, other: &Self) -> bool {
        self.plugin_id == other.plugin_id
            && self.shortcuts == other.shortcuts
            && self.shortname == other.shortname
            && self.longname == other.longname
            && self.help == other.help
            && self.help_html == other.help_html
            && self.capability == other.capability
            && self.score == other.score
            && self.activate_name == other.activate_name
            && self.deactivate_name == other.deactivate_name
    }
}

impl Module {
    pub fn new(plugin_id: Option<u64>) -> Self {
        Self {
            plugin_id,
            ..Self::default()
        }
    }

    /// Adds a module shortcut, enforcing `MODULE_SHORTCUT_MAX`.
    pub fn add_shortcut(&mut self, shortcut: impl Into<String>) -> VlcResult<()> {
        if self.shortcuts.len() >= MODULE_SHORTCUT_MAX {
            return Err(VlcError::InvalidArg(format!(
                "exceeded MODULE_SHORTCUT_MAX ({MODULE_SHORTCUT_MAX})"
            )));
        }
        self.shortcuts.push(shortcut.into());
        Ok(())
    }

    /// Returns `true` if the module advertises the exact capability `name`.
    pub fn matches_capability(&self, name: &str) -> bool {
        self.capability.as_deref() == Some(name)
    }

    /// Returns `true` if `name` matches the module's shortname or any shortcut.
    pub fn matches_name(&self, name: &str) -> bool {
        if self.shortname.as_deref() == Some(name) {
            return true;
        }
        self.shortcuts.iter().any(|s| s == name)
    }

    /// Returns the preferred help string (`help_html` when `prefer_html` is true and set, else `help`).
    pub fn best_help(&self, prefer_html: bool) -> Option<&str> {
        if prefer_html {
            self.help_html.as_deref().or(self.help.as_deref())
        } else {
            self.help.as_deref()
        }
    }

    /// Invokes `pf_activate` if registered.
    pub fn activate(&self, obj: &mut VlcObject) -> VlcResult<()> {
        match &self.pf_activate {
            Some(cb) => cb(obj),
            None => Err(VlcError::Unsupported(
                "module has no activation callback".to_string(),
            )),
        }
    }

    /// Invokes `deactivate` if registered.
    pub fn deactivate(&self, obj: &mut VlcObject) {
        if let Some(cb) = &self.deactivate {
            cb(obj);
        }
    }
}

/// VLC plugin (`vlc_plugin_t`).
#[derive(Debug)]
pub struct VlcPlugin {
    pub id: u64,
    pub modules: Vec<Module>,
    pub modules_count: usize,
    /// Gettext domain (`textdomain`).
    pub textdomain: Option<String>,
    /// Variables set by the module to store its config options (`conf`).
    pub conf: VlcPluginConf,
    /// Whether the plug-in can be unloaded safely (`unloadable`).
    pub unloadable: bool,
    /// Run-time linker handle (`handle`, `0` = null).
    pub handle: AtomicUsize,
    /// Absolute path (`abspath`).
    pub abspath: Option<String>,
    /// Relative path within plug-in directory (`path`).
    pub path: Option<String>,
    /// Last modification time (`mtime`).
    pub mtime: i64,
    /// File size (`size`).
    pub size: u64,
    /// Pure-Rust symbol table for `vlc_plugin_Symbol`.
    pub symbols: HashMap<String, usize>,
}

impl Clone for VlcPlugin {
    fn clone(&self) -> Self {
        Self {
            id: self.id,
            modules: self.modules.clone(),
            modules_count: self.modules_count,
            textdomain: self.textdomain.clone(),
            conf: self.conf.clone(),
            unloadable: self.unloadable,
            handle: AtomicUsize::new(self.handle.load(Ordering::Acquire)),
            abspath: self.abspath.clone(),
            path: self.path.clone(),
            mtime: self.mtime,
            size: self.size,
            symbols: self.symbols.clone(),
        }
    }
}

impl PartialEq for VlcPlugin {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.modules == other.modules
            && self.modules_count == other.modules_count
            && self.textdomain == other.textdomain
            && self.conf == other.conf
            && self.unloadable == other.unloadable
            && self.handle.load(Ordering::Relaxed) == other.handle.load(Ordering::Relaxed)
            && self.abspath == other.abspath
            && self.path == other.path
            && self.mtime == other.mtime
            && self.size == other.size
            && self.symbols == other.symbols
    }
}

impl Default for VlcPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcPlugin {
    pub fn new() -> Self {
        let id = NEXT_PLUGIN_ID.fetch_add(1, Ordering::Relaxed) as u64;
        Self {
            id,
            modules: Vec::new(),
            modules_count: 0,
            textdomain: None,
            conf: VlcPluginConf::new(),
            unloadable: true,
            handle: AtomicUsize::new(0),
            abspath: None,
            path: None,
            mtime: 0,
            size: 0,
            symbols: HashMap::new(),
        }
    }

    pub fn add_module(&mut self, mut module: Module) -> usize {
        module.plugin_id = Some(self.id);
        self.modules.push(module);
        self.modules_count = self.modules.len();
        self.modules_count - 1
    }

    pub fn remove_module(&mut self, index: usize) -> Option<Module> {
        if index < self.modules.len() {
            let removed = self.modules.remove(index);
            self.modules_count = self.modules.len();
            Some(removed)
        } else {
            None
        }
    }
}

/// Property command passed into `VlcPluginBuilder::set` (`vlc_plugin_cb` / `vlc_set_cb`).
#[derive(Clone)]
pub enum VlcModuleProperty {
    ModuleCreate,
    ConfigCreate {
        name: String,
        item_type: VlcConfigItemType,
        value: VlcValue,
    },
    Shortcut(String),
    Capability(String),
    Score(i32),
    CbOpen {
        name: String,
        cb: Option<VlcActivateCb>,
    },
    CbClose {
        name: String,
        cb: Option<VlcDeactivateCb>,
    },
    NoUnload,
    Shortname(String),
    Description(String),
    Help(String),
    HelpHtml(String),
    Textdomain(String),
    ConfigDesc {
        short_text: Option<String>,
        long_text: Option<String>,
    },
    ConfigSafe,
    ConfigVolatile,
    ConfigPrivate,
    ConfigRemoved,
}

/// Builder used to execute `vlc_plugin_describe` and `vlc_plugin_resolve` callbacks.
#[derive(Debug)]
pub struct VlcPluginBuilder<'a> {
    plugin: &'a mut VlcPlugin,
    current_module: Option<usize>,
    current_param: Option<usize>,
    resolve_only: bool,
}

impl<'a> VlcPluginBuilder<'a> {
    pub fn new(plugin: &'a mut VlcPlugin, resolve_only: bool) -> Self {
        let current_module = if plugin.modules.is_empty() {
            None
        } else {
            Some(0)
        };
        let current_param = if plugin.conf.params.is_empty() {
            None
        } else {
            Some(0)
        };
        Self {
            plugin,
            current_module,
            current_param,
            resolve_only,
        }
    }

    pub fn set(&mut self, prop: VlcModuleProperty) -> VlcResult<()> {
        match prop {
            VlcModuleProperty::ModuleCreate => {
                if self.resolve_only {
                    let next_idx = match self.current_module {
                        None => 0,
                        Some(i) => i + 1,
                    };
                    if next_idx < self.plugin.modules.len() {
                        self.current_module = Some(next_idx);
                    } else {
                        let idx = self.plugin.add_module(Module::new(Some(self.plugin.id)));
                        self.current_module = Some(idx);
                    }
                } else {
                    let idx = self.plugin.add_module(Module::new(Some(self.plugin.id)));
                    self.current_module = Some(idx);
                }
            }
            VlcModuleProperty::ConfigCreate {
                name,
                item_type,
                value,
            } => {
                if !self.resolve_only {
                    self.plugin.conf.add_param(VlcParam::new(name, item_type, value));
                    self.current_param = Some(self.plugin.conf.params.len() - 1);
                } else if let Some(pos) = self
                    .plugin
                    .conf
                    .params
                    .iter()
                    .position(|p| p.name == name)
                {
                    self.current_param = Some(pos);
                }
            }
            VlcModuleProperty::Shortcut(s) => {
                if !self.resolve_only {
                    if let Some(idx) = self.current_module {
                        if let Some(m) = self.plugin.modules.get_mut(idx) {
                            m.add_shortcut(s)?;
                        }
                    }
                }
            }
            VlcModuleProperty::Capability(cap) => {
                if !self.resolve_only {
                    if let Some(idx) = self.current_module {
                        if let Some(m) = self.plugin.modules.get_mut(idx) {
                            m.capability = Some(cap);
                        }
                    }
                }
            }
            VlcModuleProperty::Score(score) => {
                if !self.resolve_only {
                    if let Some(idx) = self.current_module {
                        if let Some(m) = self.plugin.modules.get_mut(idx) {
                            m.score = score;
                        }
                    }
                }
            }
            VlcModuleProperty::CbOpen { name, cb } => {
                if let Some(idx) = self.current_module {
                    if let Some(m) = self.plugin.modules.get_mut(idx) {
                        m.activate_name = Some(name);
                        m.pf_activate = cb;
                    }
                }
            }
            VlcModuleProperty::CbClose { name, cb } => {
                if let Some(idx) = self.current_module {
                    if let Some(m) = self.plugin.modules.get_mut(idx) {
                        m.deactivate_name = Some(name);
                        m.deactivate = cb;
                    }
                }
            }
            VlcModuleProperty::NoUnload => {
                self.plugin.unloadable = false;
            }
            VlcModuleProperty::Shortname(s) => {
                if !self.resolve_only {
                    if let Some(idx) = self.current_module {
                        if let Some(m) = self.plugin.modules.get_mut(idx) {
                            m.shortname = Some(s);
                        }
                    }
                }
            }
            VlcModuleProperty::Description(s) => {
                if !self.resolve_only {
                    if let Some(idx) = self.current_module {
                        if let Some(m) = self.plugin.modules.get_mut(idx) {
                            m.longname = Some(s);
                        }
                    }
                }
            }
            VlcModuleProperty::Help(s) => {
                if !self.resolve_only {
                    if let Some(idx) = self.current_module {
                        if let Some(m) = self.plugin.modules.get_mut(idx) {
                            m.help = Some(s);
                        }
                    }
                }
            }
            VlcModuleProperty::HelpHtml(s) => {
                if !self.resolve_only {
                    if let Some(idx) = self.current_module {
                        if let Some(m) = self.plugin.modules.get_mut(idx) {
                            m.help_html = Some(s);
                        }
                    }
                }
            }
            VlcModuleProperty::Textdomain(td) => {
                if !self.resolve_only {
                    self.plugin.textdomain = Some(td);
                }
            }
            VlcModuleProperty::ConfigDesc {
                short_text,
                long_text,
            } => {
                if !self.resolve_only {
                    if let Some(idx) = self.current_param {
                        if let Some(p) = self.plugin.conf.params.get_mut(idx) {
                            p.short_text = short_text;
                            p.long_text = long_text;
                        }
                    }
                }
            }
            VlcModuleProperty::ConfigSafe => {
                if !self.resolve_only {
                    if let Some(idx) = self.current_param {
                        if let Some(p) = self.plugin.conf.params.get_mut(idx) {
                            p.is_safe = true;
                        }
                    }
                }
            }
            VlcModuleProperty::ConfigVolatile => {
                if !self.resolve_only {
                    if let Some(idx) = self.current_param {
                        if let Some(p) = self.plugin.conf.params.get_mut(idx) {
                            p.is_volatile = true;
                        }
                    }
                }
            }
            VlcModuleProperty::ConfigPrivate => {
                if !self.resolve_only {
                    if let Some(idx) = self.current_param {
                        if let Some(p) = self.plugin.conf.params.get_mut(idx) {
                            p.is_private = true;
                        }
                    }
                }
            }
            VlcModuleProperty::ConfigRemoved => {
                if !self.resolve_only {
                    if let Some(idx) = self.current_param {
                        if let Some(p) = self.plugin.conf.params.get_mut(idx) {
                            p.is_removed = true;
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

/// Allocates a new `VlcPlugin` (`vlc_plugin_create`).
pub fn vlc_plugin_create() -> VlcPlugin {
    VlcPlugin::new()
}

/// Destroys a `VlcPlugin` (`vlc_plugin_destroy`).
pub fn vlc_plugin_destroy(_plugin: VlcPlugin) {}

/// Creates and attaches a `Module` inside `plugin` (`vlc_module_create`), returning its index.
pub fn vlc_module_create(plugin: &mut VlcPlugin) -> usize {
    plugin.add_module(Module::new(Some(plugin.id)))
}

/// Removes and destroys a `Module` from `plugin` (`vlc_module_destroy`).
pub fn vlc_module_destroy(plugin: &mut VlcPlugin, module_idx: usize) -> Option<Module> {
    plugin.remove_module(module_idx)
}

/// Describes a plugin using its descriptor callback (`vlc_plugin_describe`).
pub fn vlc_plugin_describe<F>(cb: F) -> VlcResult<VlcPlugin>
where
    F: FnOnce(&mut VlcPluginBuilder<'_>) -> VlcResult<()>,
{
    let mut plugin = vlc_plugin_create();
    {
        let mut builder = VlcPluginBuilder::new(&mut plugin, false);
        cb(&mut builder)?;
    }
    Ok(plugin)
}

/// Resolves runtime symbols/callbacks on an already-described plugin (`vlc_plugin_resolve`).
pub fn vlc_plugin_resolve<F>(plugin: &mut VlcPlugin, cb: F) -> VlcResult<()>
where
    F: FnOnce(&mut VlcPluginBuilder<'_>) -> VlcResult<()>,
{
    let mut builder = VlcPluginBuilder::new(plugin, true);
    cb(&mut builder)
}

/// Pure-Rust representation of a dynamically loaded library handle (`vlc_dlopen`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DlHandle {
    pub id: usize,
    pub path: String,
    pub lazy: bool,
    pub symbols: HashMap<String, usize>,
}

impl DlHandle {
    /// Constructs a handle with an explicit symbol table (useful for virtual/in-memory plugins).
    pub fn with_symbols(path: impl Into<String>, lazy: bool, symbols: HashMap<String, usize>) -> Self {
        Self {
            id: NEXT_DL_ID.fetch_add(1, Ordering::Relaxed),
            path: path.into(),
            lazy,
            symbols,
        }
    }
}

/// Loads a dynamically linked library (`vlc_dlopen`).
///
/// Validates the path and checks filesystem existence; records diagnostics in `vlc_dlerror()`
/// and returns `None` on failure.
pub fn vlc_dlopen(path: &str, lazy: bool) -> Option<DlHandle> {
    if path.is_empty() {
        set_dl_error(Some("empty library path".to_string()));
        return None;
    }
    let p = Path::new(path);
    if !p.exists() {
        set_dl_error(Some(format!("cannot open shared object '{path}': file not found")));
        return None;
    }
    if p.is_dir() {
        set_dl_error(Some(format!("cannot open shared object '{path}': is a directory")));
        return None;
    }
    set_dl_error(None);
    Some(DlHandle::with_symbols(path, lazy, HashMap::new()))
}

/// Unloads a dynamic library handle (`vlc_dlclose`).
///
/// Returns `0` on success, or `-1` if the handle is invalid (`id == 0`).
pub fn vlc_dlclose(handle: DlHandle) -> i32 {
    if handle.id == 0 {
        set_dl_error(Some("invalid dynamic library handle".to_string()));
        -1
    } else {
        set_dl_error(None);
        0
    }
}

/// Looks up a named symbol within a loaded library handle (`vlc_dlsym`).
pub fn vlc_dlsym(handle: &DlHandle, name: &str) -> Option<usize> {
    if handle.id == 0 {
        set_dl_error(Some("invalid dynamic library handle".to_string()));
        return None;
    }
    if name.is_empty() {
        set_dl_error(Some("empty symbol name".to_string()));
        return None;
    }
    match handle.symbols.get(name).copied() {
        Some(addr) => {
            set_dl_error(None);
            Some(addr)
        }
        None => {
            set_dl_error(Some(format!(
                "undefined symbol '{name}' in '{}'",
                handle.path
            )));
            None
        }
    }
}

/// Formats and clears the last error message from `vlc_dlopen()` or `vlc_dlsym()` (`vlc_dlerror`).
pub fn vlc_dlerror() -> Option<String> {
    LAST_DL_ERROR.with(|cell| cell.borrow_mut().take())
}

/// Maps a plugin into memory if not already mapped (`vlc_plugin_Map`).
pub fn vlc_plugin_Map(logger: &mut VlcLogger, plugin: &mut VlcPlugin) -> VlcResult<()> {
    if plugin.handle.load(Ordering::Acquire) != 0 {
        return Ok(());
    }
    let path = plugin
        .abspath
        .as_deref()
        .or(plugin.path.as_deref())
        .ok_or_else(|| VlcError::InvalidArg("plugin has no path to map".to_string()))?;

    let handle = vlc_dlopen(path, true).ok_or_else(|| {
        let err = vlc_dlerror().unwrap_or_else(|| "unknown dlopen failure".to_string());
        logger.log(VlcLogLevel::Err, format!("cannot load plug-in {path}: {err}"));
        VlcError::Io(err)
    })?;

    let id = handle.id;
    plugin.handle.store(id, Ordering::Release);
    for (k, v) in handle.symbols {
        plugin.symbols.entry(k).or_insert(v);
    }
    logger.log(VlcLogLevel::Dbg, format!("mapped plug-in {path} (handle={id})"));
    Ok(())
}

/// Looks up a symbol from a mapped plugin (`vlc_plugin_Symbol`).
pub fn vlc_plugin_Symbol(
    logger: &mut VlcLogger,
    plugin: &VlcPlugin,
    name: &str,
) -> Option<usize> {
    if name.is_empty() {
        logger.log(VlcLogLevel::Err, "empty symbol lookup requested");
        return None;
    }
    if plugin.handle.load(Ordering::Acquire) == 0 && plugin.symbols.is_empty() {
        logger.log(VlcLogLevel::Err, format!("plugin {:?} is not mapped", plugin.path));
        return None;
    }
    match plugin.symbols.get(name).copied() {
        Some(addr) => Some(addr),
        None => {
            logger.log(
                VlcLogLevel::Warn,
                format!("symbol '{name}' not found in plugin {:?}", plugin.path),
            );
            None
        }
    }
}

/// Module bank managing all discovered/loaded `VlcPlugin` instances (`vlc_plugins`).
#[derive(Debug, Default)]
pub struct ModuleBank {
    pub plugins: Vec<VlcPlugin>,
    pub initialized: bool,
    pub textdomains: Vec<String>,
}

impl ModuleBank {
    pub fn new() -> Self {
        Self::default()
    }

    /// Initializes the module bank (`module_InitBank`).
    pub fn init_bank(&mut self) {
        self.initialized = true;
    }

    /// Registers a plugin into the bank.
    pub fn register_plugin(&mut self, plugin: VlcPlugin) -> usize {
        self.plugins.push(plugin);
        self.plugins.len() - 1
    }

    /// Loads/scans plugins for `libvlc` (`module_LoadPlugins`).
    pub fn load_plugins(&mut self, libvlc: &mut LibVlcInt) -> usize {
        if !self.initialized {
            self.init_bank();
        }
        libvlc.logger.log(
            VlcLogLevel::Dbg,
            format!(
                "module_LoadPlugins: {} registered plugins across {} search paths",
                self.plugins.len(),
                libvlc.plugin_paths.len()
            ),
        );
        self.plugins.len()
    }

    /// Tears down the module bank (`module_EndBank`).
    pub fn end_bank(&mut self, unload: bool) {
        if unload {
            for plugin in &mut self.plugins {
                if plugin.unloadable {
                    plugin.handle.store(0, Ordering::Release);
                }
            }
            self.plugins.clear();
        }
        self.initialized = false;
    }

    /// Lists all modules with exact capability `name`, sorted by decreasing score (`module_list_cap`).
    pub fn list_cap(&self, name: &str) -> Vec<&Module> {
        let mut matched: Vec<&Module> = self
            .plugins
            .iter()
            .flat_map(|p| p.modules.iter())
            .filter(|m| m.matches_capability(name))
            .collect();
        matched.sort_by(|a, b| b.score.cmp(&a.score));
        matched
    }

    /// Binds a gettext text domain (`vlc_bindtextdomain`).
    pub fn bindtextdomain(&mut self, domain: &str) -> VlcResult<()> {
        if domain.is_empty() {
            return Err(VlcError::InvalidArg("empty textdomain".to_string()));
        }
        if !self.textdomains.iter().any(|d| d == domain) {
            self.textdomains.push(domain.to_string());
        }
        Ok(())
    }
}

/// Initializes the global module bank (`module_InitBank`).
pub fn module_InitBank() {
    if let Ok(mut bank) = global_bank().lock() {
        bank.init_bank();
    }
}

/// Loads plugins into the global module bank (`module_LoadPlugins`).
pub fn module_LoadPlugins(libvlc: &mut LibVlcInt) {
    if let Ok(mut bank) = global_bank().lock() {
        bank.load_plugins(libvlc);
    }
}

/// Ends the global module bank (`module_EndBank`).
pub fn module_EndBank(unload: bool) {
    if let Ok(mut bank) = global_bank().lock() {
        bank.end_bank(unload);
    }
}

/// Lists all modules in the global bank matching `name`, sorted by decreasing score (`module_list_cap`).
pub fn module_list_cap(name: &str) -> Vec<Module> {
    match global_bank().lock() {
        Ok(bank) => bank.list_cap(name).into_iter().cloned().collect(),
        Err(_) => Vec::new(),
    }
}

/// Registers a gettext text domain (`vlc_bindtextdomain`).
pub fn vlc_bindtextdomain(domain: &str) -> VlcResult<()> {
    let mut bank = global_bank()
        .lock()
        .map_err(|_| VlcError::Generic("global module bank lock poisoned".to_string()))?;
    bank.bindtextdomain(domain)
}

fn write_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn write_i32(out: &mut Vec<u8>, v: i32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn write_i64(out: &mut Vec<u8>, v: i64) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn write_u64(out: &mut Vec<u8>, v: u64) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn write_opt_str(out: &mut Vec<u8>, s: Option<&str>) {
    match s {
        None => out.push(0),
        Some(text) => {
            out.push(1);
            let bytes = text.as_bytes();
            write_u32(out, bytes.len() as u32);
            out.extend_from_slice(bytes);
        }
    }
}

fn write_str(out: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    write_u32(out, bytes.len() as u32);
    out.extend_from_slice(bytes);
}

fn read_bytes<'a>(buf: &'a [u8], pos: &mut usize, len: usize) -> VlcResult<&'a [u8]> {
    let end = pos
        .checked_add(len)
        .ok_or_else(|| VlcError::Io("cache buffer offset overflow".to_string()))?;
    if end > buf.len() {
        return Err(VlcError::Io("unexpected EOF in plugin cache".to_string()));
    }
    let slice = &buf[*pos..end];
    *pos = end;
    Ok(slice)
}

fn read_u8(buf: &[u8], pos: &mut usize) -> VlcResult<u8> {
    Ok(read_bytes(buf, pos, 1)?[0])
}

fn read_u16(buf: &[u8], pos: &mut usize) -> VlcResult<u16> {
    let s = read_bytes(buf, pos, 2)?;
    Ok(u16::from_le_bytes([s[0], s[1]]))
}

fn read_u32(buf: &[u8], pos: &mut usize) -> VlcResult<u32> {
    let s = read_bytes(buf, pos, 4)?;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn read_i32(buf: &[u8], pos: &mut usize) -> VlcResult<i32> {
    let s = read_bytes(buf, pos, 4)?;
    Ok(i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn read_i64(buf: &[u8], pos: &mut usize) -> VlcResult<i64> {
    let s = read_bytes(buf, pos, 8)?;
    Ok(i64::from_le_bytes([
        s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
    ]))
}

fn read_u64(buf: &[u8], pos: &mut usize) -> VlcResult<u64> {
    let s = read_bytes(buf, pos, 8)?;
    Ok(u64::from_le_bytes([
        s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
    ]))
}

fn read_str(buf: &[u8], pos: &mut usize) -> VlcResult<String> {
    let len = read_u32(buf, pos)? as usize;
    let bytes = read_bytes(buf, pos, len)?;
    String::from_utf8(bytes.to_vec())
        .map_err(|e| VlcError::Io(format!("invalid UTF-8 in plugin cache: {e}")))
}

fn read_opt_str(buf: &[u8], pos: &mut usize) -> VlcResult<Option<String>> {
    match read_u8(buf, pos)? {
        0 => Ok(None),
        1 => Ok(Some(read_str(buf, pos)?)),
        tag => Err(VlcError::Io(format!("invalid optional string tag: {tag}"))),
    }
}

fn write_value(out: &mut Vec<u8>, val: &VlcValue) {
    match val {
        VlcValue::Bool(b) => {
            out.push(1);
            out.push(u8::from(*b));
        }
        VlcValue::Int(i) => {
            out.push(2);
            write_i64(out, *i);
        }
        VlcValue::Float(f) => {
            out.push(3);
            out.extend_from_slice(&f.to_le_bytes());
        }
        VlcValue::String(s) => {
            out.push(4);
            write_str(out, s);
        }
        VlcValue::Coords { x, y } => {
            out.push(5);
            write_i32(out, *x);
            write_i32(out, *y);
        }
        VlcValue::Void => out.push(0),
    }
}

fn read_value(buf: &[u8], pos: &mut usize) -> VlcResult<VlcValue> {
    match read_u8(buf, pos)? {
        0 => Ok(VlcValue::Void),
        1 => Ok(VlcValue::Bool(read_u8(buf, pos)? != 0)),
        2 => Ok(VlcValue::Int(read_i64(buf, pos)?)),
        3 => {
            let b = read_bytes(buf, pos, 4)?;
            Ok(VlcValue::Float(f32::from_le_bytes([b[0], b[1], b[2], b[3]])))
        }
        4 => Ok(VlcValue::String(read_str(buf, pos)?)),
        5 => {
            let x = read_i32(buf, pos)?;
            let y = read_i32(buf, pos)?;
            Ok(VlcValue::Coords { x, y })
        }
        tag => Err(VlcError::Io(format!("invalid VlcValue tag in cache: {tag}"))),
    }
}

/// Serializes `plugins` into a deterministic cache `VlcFrame` (`CacheSave` payload).
pub fn encode_plugin_cache(plugins: &[&VlcPlugin]) -> VlcFrame {
    let mut out = Vec::new();
    out.extend_from_slice(CACHE_MAGIC);
    write_u32(&mut out, CACHE_VERSION);
    write_u32(&mut out, plugins.len() as u32);

    for plugin in plugins {
        write_opt_str(&mut out, plugin.path.as_deref());
        write_opt_str(&mut out, plugin.abspath.as_deref());
        write_opt_str(&mut out, plugin.textdomain.as_deref());
        write_i64(&mut out, plugin.mtime);
        write_u64(&mut out, plugin.size);
        out.push(u8::from(plugin.unloadable));

        write_u32(&mut out, plugin.conf.params.len() as u32);
        for p in &plugin.conf.params {
            write_str(&mut out, &p.name);
            out.extend_from_slice(&(p.item_type as u16).to_le_bytes());
            write_value(&mut out, &p.value);
            write_opt_str(&mut out, p.short_text.as_deref());
            write_opt_str(&mut out, p.long_text.as_deref());
            let flags = (u8::from(p.is_safe))
                | (u8::from(p.is_volatile) << 1)
                | (u8::from(p.is_private) << 2)
                | (u8::from(p.is_removed) << 3);
            out.push(flags);
        }

        write_u32(&mut out, plugin.modules.len() as u32);
        for m in &plugin.modules {
            write_opt_str(&mut out, m.shortname.as_deref());
            write_opt_str(&mut out, m.longname.as_deref());
            write_opt_str(&mut out, m.help.as_deref());
            write_opt_str(&mut out, m.help_html.as_deref());
            write_opt_str(&mut out, m.capability.as_deref());
            write_i32(&mut out, m.score);
            write_opt_str(&mut out, m.activate_name.as_deref());
            write_opt_str(&mut out, m.deactivate_name.as_deref());
            write_u32(&mut out, m.shortcuts.len() as u32);
            for s in &m.shortcuts {
                write_str(&mut out, s);
            }
        }
    }

    VlcFrame::new(out)
}

/// Deserializes plugins from a serialized cache `VlcFrame`.
pub fn decode_plugin_cache(frame: &VlcFrame) -> VlcResult<Vec<VlcPlugin>> {
    let buf = &frame.data;
    let mut pos = 0usize;
    let magic = read_bytes(buf, &mut pos, CACHE_MAGIC.len())?;
    if magic != CACHE_MAGIC {
        return Err(VlcError::Io("invalid plugin cache magic".to_string()));
    }
    let version = read_u32(buf, &mut pos)?;
    if version != CACHE_VERSION {
        return Err(VlcError::Unsupported(format!(
            "unsupported plugin cache version {version}"
        )));
    }
    let count = read_u32(buf, &mut pos)? as usize;
    let mut plugins = Vec::with_capacity(count.min(1024));

    for _ in 0..count {
        let mut plugin = vlc_plugin_create();
        plugin.path = read_opt_str(buf, &mut pos)?;
        plugin.abspath = read_opt_str(buf, &mut pos)?;
        plugin.textdomain = read_opt_str(buf, &mut pos)?;
        plugin.mtime = read_i64(buf, &mut pos)?;
        plugin.size = read_u64(buf, &mut pos)?;
        plugin.unloadable = read_u8(buf, &mut pos)? != 0;

        let param_count = read_u32(buf, &mut pos)? as usize;
        for _ in 0..param_count {
            let name = read_str(buf, &mut pos)?;
            let raw_type = read_u16(buf, &mut pos)?;
            let item_type = VlcConfigItemType::from_raw(raw_type).ok_or_else(|| {
                VlcError::Io(format!("invalid config item type 0x{raw_type:04x}"))
            })?;
            let value = read_value(buf, &mut pos)?;
            let mut param = VlcParam::new(name, item_type, value);
            param.short_text = read_opt_str(buf, &mut pos)?;
            param.long_text = read_opt_str(buf, &mut pos)?;
            let flags = read_u8(buf, &mut pos)?;
            param.is_safe = (flags & 0x01) != 0;
            param.is_volatile = (flags & 0x02) != 0;
            param.is_private = (flags & 0x04) != 0;
            param.is_removed = (flags & 0x08) != 0;
            plugin.conf.add_param(param);
        }

        let mod_count = read_u32(buf, &mut pos)? as usize;
        for _ in 0..mod_count {
            let mut m = Module::new(Some(plugin.id));
            m.shortname = read_opt_str(buf, &mut pos)?;
            m.longname = read_opt_str(buf, &mut pos)?;
            m.help = read_opt_str(buf, &mut pos)?;
            m.help_html = read_opt_str(buf, &mut pos)?;
            m.capability = read_opt_str(buf, &mut pos)?;
            m.score = read_i32(buf, &mut pos)?;
            m.activate_name = read_opt_str(buf, &mut pos)?;
            m.deactivate_name = read_opt_str(buf, &mut pos)?;
            let sc_count = read_u32(buf, &mut pos)? as usize;
            for _ in 0..sc_count {
                m.add_shortcut(read_str(buf, &mut pos)?)?;
            }
            plugin.add_module(m);
        }

        plugins.push(plugin);
    }

    Ok(plugins)
}

/// Loads plugins from a cache directory (`<dir>/plugins.dat`) or provided cache `VlcFrame` (`vlc_cache_load`).
pub fn vlc_cache_load(
    libvlc: &mut LibVlcInt,
    dir: &str,
    cache_block: &mut Option<VlcFrame>,
) -> VlcResult<Vec<VlcPlugin>> {
    if !libvlc.use_cache {
        return Ok(Vec::new());
    }
    if cache_block.is_none() && !dir.is_empty() {
        let cache_file = Path::new(dir).join("plugins.dat");
        if cache_file.exists() {
            let bytes = fs::read(&cache_file).map_err(|e| {
                VlcError::Io(format!("failed to read {}: {e}", cache_file.display()))
            })?;
            *cache_block = Some(VlcFrame::new(bytes));
        }
    }
    match cache_block.as_ref() {
        Some(frame) => {
            let plugins = decode_plugin_cache(frame)?;
            libvlc.logger.log(
                VlcLogLevel::Dbg,
                format!("loaded {} cached plugins from '{dir}'", plugins.len()),
            );
            Ok(plugins)
        }
        None => Ok(Vec::new()),
    }
}

/// Finds and removes a plugin matching `relpath` from the loaded cache list (`vlc_cache_lookup`).
pub fn vlc_cache_lookup(cache: &mut Vec<VlcPlugin>, relpath: &str) -> Option<VlcPlugin> {
    let idx = cache
        .iter()
        .position(|p| p.path.as_deref() == Some(relpath))?;
    Some(cache.remove(idx))
}

/// Saves plugins to `<dir>/plugins.dat` if `dir` is non-empty (`CacheSave`).
pub fn CacheSave(libvlc: &mut LibVlcInt, dir: &str, plugins: &[&VlcPlugin]) -> VlcResult<VlcFrame> {
    let frame = encode_plugin_cache(plugins);
    if !dir.is_empty() {
        let cache_path = Path::new(dir).join("plugins.dat");
        fs::write(&cache_path, &frame.data).map_err(|e| {
            let msg = format!("failed to write {}: {e}", cache_path.display());
            libvlc.logger.log(VlcLogLevel::Err, msg.as_str());
            VlcError::Io(msg)
        })?;
    }
    Ok(frame)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugin_describe_resolve_and_conf_counts() {
        let mut plugin = vlc_plugin_describe(|b| {
            b.set(VlcModuleProperty::Textdomain("vlc-test".into()))?;
            b.set(VlcModuleProperty::NoUnload)?;
            b.set(VlcModuleProperty::ConfigCreate {
                name: "cat-hint".into(),
                item_type: VlcConfigItemType::CategoryHint,
                value: VlcValue::Void,
            })?;
            b.set(VlcModuleProperty::ConfigCreate {
                name: "enabled".into(),
                item_type: VlcConfigItemType::Bool,
                value: VlcValue::Bool(true),
            })?;
            b.set(VlcModuleProperty::ConfigSafe)?;
            b.set(VlcModuleProperty::ConfigCreate {
                name: "threads".into(),
                item_type: VlcConfigItemType::Integer,
                value: VlcValue::Int(4),
            })?;
            b.set(VlcModuleProperty::ModuleCreate)?;
            b.set(VlcModuleProperty::Shortname("avcodec".into()))?;
            b.set(VlcModuleProperty::Capability("video decoder".into()))?;
            b.set(VlcModuleProperty::Score(70))?;
            b.set(VlcModuleProperty::Shortcut("ffmpeg".into()))?;
            Ok(())
        })
        .expect("describe should succeed");

        assert!(!plugin.unloadable);
        assert_eq!(plugin.textdomain.as_deref(), Some("vlc-test"));
        assert_eq!(plugin.conf.size, 3);
        assert_eq!(plugin.conf.count, 2);
        assert_eq!(plugin.conf.booleans, 1);
        assert_eq!(plugin.modules_count, 1);
        assert!(plugin.modules[0].matches_name("ffmpeg"));

        vlc_plugin_resolve(&mut plugin, |b| {
            b.set(VlcModuleProperty::CbOpen {
                name: "OpenDecoder".into(),
                cb: Some(Arc::new(|obj| {
                    obj.set_var("opened", VlcValue::Bool(true));
                    Ok(())
                })),
            })?;
            Ok(())
        })
        .expect("resolve should succeed");

        let mut obj = VlcObject::new("decoder", "test");
        plugin.modules[0].activate(&mut obj).unwrap();
        assert_eq!(obj.get_var("opened"), Some(&VlcValue::Bool(true)));
    }

    #[test]
    fn module_list_cap_sorts_descending_and_enforces_shortcut_limit() {
        let mut bank = ModuleBank::new();
        bank.init_bank();

        let mut p1 = vlc_plugin_create();
        let idx1 = vlc_module_create(&mut p1);
        p1.modules[idx1].shortname = Some("low".into());
        p1.modules[idx1].capability = Some("audio filter".into());
        p1.modules[idx1].score = 10;

        let mut p2 = vlc_plugin_create();
        let idx2 = vlc_module_create(&mut p2);
        p2.modules[idx2].shortname = Some("high".into());
        p2.modules[idx2].capability = Some("audio filter".into());
        p2.modules[idx2].score = 250;

        for i in 0..MODULE_SHORTCUT_MAX {
            p2.modules[idx2]
                .add_shortcut(format!("sc{i}"))
                .expect("within shortcut cap");
        }
        assert!(p2.modules[idx2].add_shortcut("overflow").is_err());

        bank.register_plugin(p1);
        bank.register_plugin(p2);

        let caps = bank.list_cap("audio filter");
        assert_eq!(caps.len(), 2);
        assert_eq!(caps[0].shortname.as_deref(), Some("high"));
        assert_eq!(caps[1].shortname.as_deref(), Some("low"));
        assert!(bank.list_cap("nonexistent").is_empty());
    }

    #[test]
    fn cache_round_trip_and_lookup() {
        let mut plugin = vlc_plugin_create();
        plugin.path = Some("codec/libh264_plugin.so".into());
        plugin.mtime = 1_700_000_000;
        plugin.size = 65_536;
        plugin.conf.add_param(VlcParam::new(
            "h264-fps",
            VlcConfigItemType::Float,
            VlcValue::Float(60.0),
        ));
        let idx = vlc_module_create(&mut plugin);
        plugin.modules[idx].shortname = Some("h264".into());
        plugin.modules[idx].capability = Some("packetizer".into());
        plugin.modules[idx].score = 50;
        plugin.modules[idx].add_shortcut("avc1").unwrap();

        let frame = encode_plugin_cache(&[&plugin]);
        let mut libvlc = LibVlcInt::new();
        let mut block = Some(frame);
        let mut loaded = vlc_cache_load(&mut libvlc, "", &mut block).unwrap();
        assert_eq!(loaded.len(), 1);

        let found = vlc_cache_lookup(&mut loaded, "codec/libh264_plugin.so").unwrap();
        assert_eq!(found.mtime, 1_700_000_000);
        assert_eq!(found.conf.count, 1);
        assert_eq!(found.modules[0].shortname.as_deref(), Some("h264"));
        assert!(loaded.is_empty());
    }

    #[test]
    fn dl_handlers_and_symbol_lookup() {
        assert!(vlc_dlopen("", true).is_none());
        assert!(vlc_dlerror().is_some());
        assert!(vlc_dlerror().is_none());

        let mut syms = HashMap::new();
        syms.insert("vlc_entry__3_0_0".to_string(), 0x1000);
        let handle = DlHandle::with_symbols("virtual_plugin.so", true, syms);
        assert_eq!(vlc_dlsym(&handle, "vlc_entry__3_0_0"), Some(0x1000));
        assert_eq!(vlc_dlsym(&handle, "missing_sym"), None);
        assert!(vlc_dlerror().is_some());
        assert_eq!(vlc_dlclose(handle), 0);
    }
}
