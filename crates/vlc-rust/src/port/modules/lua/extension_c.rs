//! Pure-Rust port of `videolan/vlc` `modules/lua/extension.c`.
//!
//! Upstream source: `modules/lua/extension.c` (with associated definitions from
//! `modules/lua/extension.h` and `include/vlc_extensions.h`).
//!
//! Copyright (C) 2009-2010 VideoLAN and authors
//! Author: Jean-Philippe André <jpeg # videolan.org>
//!
//! Licensed under the GNU General Public License v2.0 or later
//! (GPL-2.0-or-later) and GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later), matching upstream `videolan/vlc` provenance.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex};

use crate::prelude::*;

/// 10s watch timer period (`WATCH_TIMER_PERIOD` in `modules/lua/extension.h`).
pub const WATCH_TIMER_PERIOD: VlcTick = vlc_tick_from_sec(10);

/// 100ms re-poll period once the unresponsive-extension dialog is shown.
pub const WATCH_TIMER_POLL_PERIOD: VlcTick = vlc_tick_from_ms(100);

/// Extension capability bitflags (must stay in sync with `EXTENSION_CAPABILITY_NAMES`).
pub const EXT_HAS_MENU: u32 = 1 << 0;
pub const EXT_TRIGGER_ONLY: u32 = 1 << 1;
pub const EXT_INPUT_LISTENER: u32 = 1 << 2;
pub const EXT_META_LISTENER: u32 = 1 << 3;
pub const EXT_PLAYING_LISTENER: u32 = 1 << 4;

/// Capability strings from `static const char caps[][20]` in `modules/lua/extension.c`.
pub const EXTENSION_CAPABILITY_NAMES: [&str; 5] = [
    "menu",
    "trigger",
    "input-listener",
    "meta-listener",
    "playing-listener",
];

/// Extension package prefix for `.vle` zip archives.
pub const VLE_ZIP_PREFIX: &str = "zip://";

/// Entry script path inside `.vle` zip archives.
pub const VLE_SCRIPT_ENTRY: &str = "!/script.lua";

/// Registry key sentinel for `vlclua_extension_set` / `vlclua_extension_get`.
pub const EXT_REGISTRY_KEY: u64 = 0x564C_435F_4558_5401;

/// All standard VLC Lua libraries opened by `GetLuaState`.
pub const VLC_LUA_EXTENSION_LIBS: &[&str] = &[
    "msg",
    "config",
    "dialog",
    "input",
    "object",
    "osd",
    "playlist",
    "stream",
    "strings",
    "variables",
    "video",
    "vlm",
    "volume",
    "xml",
    "vlcio",
    "errno",
    "rand",
    "rd",
    "ml",
];

/// List of available extension thread commands (`command_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum CommandType {
    Activate = 1,
    Deactivate = 2,
    TriggerMenu = 3,
    Click = 4,
    Close = 5,
    SetInput = 6,
    UpdateMeta = 7,
    PlayingChanged = 8,
}

/// Variadic argument type tags (`lua_datatype_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum LuaDatatype {
    End = 0,
    Num = 1,
    Text = 2,
}

/// Typed argument passed to `lua_execute_function` / `lua_execute_function_va`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum LuaArg {
    Num(i64),
    Text(String),
}

/// Control commands for `extensions_manager_t::pf_control` (`EXTENSION_*`).
#[derive(Debug, Clone, PartialEq)]
pub enum ExtensionControl {
    Activate,
    Deactivate,
    IsActivated,
    HasMenu,
    GetMenu,
    TriggerOnly,
    Trigger,
    TriggerMenu(i32),
    SetInput(Option<InputItem>),
    PlayingChanged(i32),
    MetaChanged,
}

/// Result returned from [`ExtensionsManager::control`].
#[derive(Debug, Clone, PartialEq)]
pub enum ExtensionControlResult {
    Unit,
    Bool(bool),
    Menu(Vec<ExtensionMenuEntry>),
}

/// Menu entry returned by `GetMenuEntries`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ExtensionMenuEntry {
    pub id: u16,
    pub title: String,
}

/// User interface event types (`extension_dialog_event_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ExtensionDialogEvent {
    Click { widget_id: u64 },
    Close,
    Unknown(i32),
}

/// Command sent to the extension dialog owner (`extension_dialog_command_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ExtensionDialogCommand {
    pub extension_id: u64,
    pub dialog_id: u64,
    pub event: ExtensionDialogEvent,
}

/// Extension widget types (`extension_widget_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ExtensionWidgetType {
    Label,
    Button,
    Image,
    Html,
    TextField,
    Password,
    Dropdown,
    List,
    CheckBox,
    SpinIcon,
}

/// Lightweight input item handle (`input_item_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItem {
    pub id: u64,
    pub uri: String,
    pub name: String,
    pub meta: VlcMeta,
}

impl InputItem {
    pub fn new(id: u64, uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id,
            uri: uri.into(),
            name: name.into(),
            meta: VlcMeta::new(),
        }
    }
}

/// Command queued in `lua_extension::command`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ExtensionCommand {
    pub kind: CommandType,
    pub int_arg: Option<i32>,
    pub widget_id: Option<u64>,
}

impl ExtensionCommand {
    pub fn simple(kind: CommandType) -> Self {
        Self {
            kind,
            int_arg: None,
            widget_id: None,
        }
    }

    pub fn with_int(kind: CommandType, val: i32) -> Self {
        Self {
            kind,
            int_arg: Some(val),
            widget_id: None,
        }
    }

    pub fn click(widget_id: u64) -> Self {
        Self {
            kind: CommandType::Click,
            int_arg: None,
            widget_id: Some(widget_id),
        }
    }
}

/// Lua value representation for descriptor inspection, menu tables, and registry.
#[derive(Debug, Clone, PartialEq)]
pub enum LuaValue {
    Nil,
    Bool(bool),
    Integer(i64),
    Number(f64),
    Str(String),
    Bytes(Vec<u8>),
    Table(Vec<(LuaValue, LuaValue)>),
    Function(String),
    LightUserData(u64),
}

impl LuaValue {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_bytes(&self) -> Option<&[u8]> {
        match self {
            Self::Bytes(b) => Some(b.as_slice()),
            Self::Str(s) => Some(s.as_bytes()),
            _ => None,
        }
    }

    pub fn as_integer(&self) -> Option<i64> {
        match self {
            Self::Integer(i) => Some(*i),
            Self::Number(f) if f.is_finite() => Some(*f as i64),
            _ => None,
        }
    }

    pub fn table_entries(&self) -> Option<&[(LuaValue, LuaValue)]> {
        match self {
            Self::Table(entries) => Some(entries.as_slice()),
            _ => None,
        }
    }

    pub fn get_field(&self, name: &str) -> Option<&LuaValue> {
        let entries = self.table_entries()?;
        entries.iter().find_map(|(k, v)| match k {
            LuaValue::Str(s) if s == name => Some(v),
            _ => None,
        })
    }
}

/// Outcome of invoking a Lua function inside [`LuaScriptVm`].
#[derive(Debug, Clone, PartialEq)]
pub struct LuaCallResult {
    pub return_value: LuaValue,
    pub dialog_flush_ok: bool,
}

/// Script behavior model executed by [`LuaScriptVm`].
///
/// Mirrors the functions an upstream VLC Lua extension exports:
/// `descriptor()`, `activate()`, `deactivate()`, `trigger()`, `menu()`,
/// `trigger_menu(id)`, `input_changed()`, `meta_changed()`, `playing_changed(status)`,
/// and registered widget click callbacks.
#[derive(Debug, Clone)]
pub struct LuaScriptDefinition {
    pub descriptor: Option<LuaValue>,
    pub menu_result: Option<LuaValue>,
    pub activate_error: Option<String>,
    pub deactivate_error: Option<String>,
    pub trigger_error: Option<String>,
    pub trigger_menu_error: Option<String>,
    pub load_error: Option<String>,
    pub has_activate: bool,
    pub has_deactivate: bool,
    pub has_trigger: bool,
    pub has_menu: bool,
    pub has_trigger_menu: bool,
    pub dialog_flush_ok: bool,
    pub require_modules: HashMap<String, LuaScriptDefinition>,
    pub widget_callbacks: HashMap<u64, Result<LuaValue, String>>,
    pub custom_functions: HashMap<String, Result<LuaValue, String>>,
}

impl Default for LuaScriptDefinition {
    fn default() -> Self {
        Self {
            descriptor: None,
            menu_result: None,
            activate_error: None,
            deactivate_error: None,
            trigger_error: None,
            trigger_menu_error: None,
            load_error: None,
            has_activate: true,
            has_deactivate: true,
            has_trigger: true,
            has_menu: true,
            has_trigger_menu: true,
            dialog_flush_ok: true,
            require_modules: HashMap::new(),
            widget_callbacks: HashMap::new(),
            custom_functions: HashMap::new(),
        }
    }
}

/// Pure-Rust Lua VM state (`lua_State*`) for a single extension or scan pass.
#[derive(Debug, Clone)]
pub struct LuaScriptVm {
    pub script_path: String,
    pub dummy_require: bool,
    pub custom_require: bool,
    pub module_paths: Vec<String>,
    pub opened_libs: Vec<String>,
    pub registered_vlc_fns: Vec<String>,
    pub registry: HashMap<u64, LuaValue>,
    pub loaded_files: Vec<String>,
    pub call_history: Vec<(String, Vec<LuaArg>)>,
    pub definition: LuaScriptDefinition,
    pub active_extension_id: Option<u64>,
    pub closed: bool,
}

impl LuaScriptVm {
    pub fn new(script_path: impl Into<String>, definition: LuaScriptDefinition) -> Self {
        Self {
            script_path: script_path.into(),
            dummy_require: false,
            custom_require: false,
            module_paths: Vec::new(),
            opened_libs: Vec::new(),
            registered_vlc_fns: Vec::new(),
            registry: HashMap::new(),
            loaded_files: Vec::new(),
            call_history: Vec::new(),
            definition,
            active_extension_id: None,
            closed: false,
        }
    }

    /// Mirrors `lua_isfunction(L, -1)` and `lua_pcall(L, args, 1, 0)`.
    pub fn call_function(
        &mut self,
        fn_name: Option<&str>,
        args: &[LuaArg],
    ) -> Result<Option<LuaCallResult>, VlcError> {
        let resolved_name = match fn_name {
            Some(name) => name.to_string(),
            None => {
                // Function object pushed from registry (e.g. widget click).
                if let Some(LuaValue::LightUserData(widget_id)) = self.registry.get(&0) {
                    let wid = *widget_id;
                    self.call_history
                        .push((format!("widget:{wid}"), args.to_vec()));
                    if let Some(res) = self.definition.widget_callbacks.get(&wid) {
                        return match res {
                            Ok(val) => Ok(Some(LuaCallResult {
                                return_value: val.clone(),
                                dialog_flush_ok: self.definition.dialog_flush_ok,
                            })),
                            Err(msg) => Err(VlcError::Generic(msg.clone())),
                        };
                    }
                    return Ok(None);
                }
                return Ok(None);
            }
        };

        self.call_history
            .push((resolved_name.clone(), args.to_vec()));

        match resolved_name.as_str() {
            "descriptor" => match &self.definition.descriptor {
                Some(desc) => Ok(Some(LuaCallResult {
                    return_value: desc.clone(),
                    dialog_flush_ok: self.definition.dialog_flush_ok,
                })),
                None => Ok(None),
            },
            "menu" => {
                if !self.definition.has_menu {
                    return Ok(None);
                }
                Ok(Some(LuaCallResult {
                    return_value: self
                        .definition
                        .menu_result
                        .clone()
                        .unwrap_or(LuaValue::Table(Vec::new())),
                    dialog_flush_ok: self.definition.dialog_flush_ok,
                }))
            }
            "activate" => {
                if !self.definition.has_activate {
                    return Ok(None);
                }
                if let Some(err) = &self.definition.activate_error {
                    return Err(VlcError::Generic(err.clone()));
                }
                Ok(Some(LuaCallResult {
                    return_value: LuaValue::Nil,
                    dialog_flush_ok: self.definition.dialog_flush_ok,
                }))
            }
            "deactivate" => {
                if !self.definition.has_deactivate {
                    return Ok(None);
                }
                if let Some(err) = &self.definition.deactivate_error {
                    return Err(VlcError::Generic(err.clone()));
                }
                Ok(Some(LuaCallResult {
                    return_value: LuaValue::Nil,
                    dialog_flush_ok: self.definition.dialog_flush_ok,
                }))
            }
            "trigger" => {
                if !self.definition.has_trigger {
                    return Ok(None);
                }
                if let Some(err) = &self.definition.trigger_error {
                    return Err(VlcError::Generic(err.clone()));
                }
                Ok(Some(LuaCallResult {
                    return_value: LuaValue::Nil,
                    dialog_flush_ok: self.definition.dialog_flush_ok,
                }))
            }
            "trigger_menu" => {
                if !self.definition.has_trigger_menu {
                    return Ok(None);
                }
                if let Some(err) = &self.definition.trigger_menu_error {
                    return Err(VlcError::Generic(err.clone()));
                }
                Ok(Some(LuaCallResult {
                    return_value: LuaValue::Nil,
                    dialog_flush_ok: self.definition.dialog_flush_ok,
                }))
            }
            other => {
                if let Some(res) = self.definition.custom_functions.get(other) {
                    match res {
                        Ok(val) => Ok(Some(LuaCallResult {
                            return_value: val.clone(),
                            dialog_flush_ok: self.definition.dialog_flush_ok,
                        })),
                        Err(err) => Err(VlcError::Generic(err.clone())),
                    }
                } else {
                    Ok(None)
                }
            }
        }
    }
}

/// Host abstraction supplying script files, dialogs, and timer tracking.
pub trait LuaHostBackend {
    /// Lists scripts discovered in the `"extensions"` batch directory.
    fn list_extension_scripts(&self) -> VlcResult<Vec<String>>;

    /// Loads a Lua script definition (`vlclua_dofile`).
    fn load_script(&self, path: &str) -> VlcResult<LuaScriptDefinition>;

    /// Displays an unresponsive-extension progress dialog (`vlc_dialog_display_progress`).
    fn display_kill_progress_dialog(&mut self, title: &str, text: &str) -> Option<u64>;

    /// Checks whether the user cancelled/confirmed the progress dialog (`vlc_dialog_is_cancelled`).
    fn is_dialog_cancelled(&self, dialog_id: u64) -> bool;

    /// Releases an active progress dialog (`vlc_dialog_release`).
    fn release_dialog(&mut self, dialog_id: u64);

    /// Returns whether Lua scripting is disabled (`lua_Disabled`).
    fn is_lua_disabled(&self) -> bool {
        false
    }
}

/// Deterministic in-memory [`LuaHostBackend`] suitable for standalone execution & unit tests.
#[derive(Debug, Default)]
pub struct MemoryLuaBackend {
    pub lua_disabled: bool,
    pub scripts: Vec<(String, LuaScriptDefinition)>,
    pub extra_files: HashMap<String, LuaScriptDefinition>,
    pub next_dialog_id: u64,
    pub active_dialogs: HashMap<u64, (String, String)>,
    pub cancelled_dialogs: HashMap<u64, bool>,
    pub fail_dialog_creation: bool,
}

impl MemoryLuaBackend {
    pub fn new() -> Self {
        Self {
            next_dialog_id: 1,
            ..Self::default()
        }
    }

    pub fn add_script(&mut self, path: impl Into<String>, def: LuaScriptDefinition) {
        self.scripts.push((path.into(), def));
    }

    pub fn add_file(&mut self, path: impl Into<String>, def: LuaScriptDefinition) {
        self.extra_files.insert(path.into(), def);
    }

    pub fn mark_dialog_cancelled(&mut self, dialog_id: u64, cancelled: bool) {
        self.cancelled_dialogs.insert(dialog_id, cancelled);
    }
}

impl LuaHostBackend for MemoryLuaBackend {
    fn list_extension_scripts(&self) -> VlcResult<Vec<String>> {
        Ok(self.scripts.iter().map(|(p, _)| p.clone()).collect())
    }

    fn load_script(&self, path: &str) -> VlcResult<LuaScriptDefinition> {
        if let Some((_, def)) = self.scripts.iter().find(|(p, _)| p == path) {
            if let Some(err) = &def.load_error {
                return Err(VlcError::Generic(err.clone()));
            }
            return Ok(def.clone());
        }
        // Also match if path was wrapped as zip://<filename>!/script.lua
        if let Some(inner) = strip_vle_zip_wrapper(path) {
            if let Some((_, def)) = self.scripts.iter().find(|(p, _)| p == inner) {
                if let Some(err) = &def.load_error {
                    return Err(VlcError::Generic(err.clone()));
                }
                return Ok(def.clone());
            }
        }
        if let Some(def) = self.extra_files.get(path) {
            if let Some(err) = &def.load_error {
                return Err(VlcError::Generic(err.clone()));
            }
            return Ok(def.clone());
        }
        Err(VlcError::NotFound(format!("script not found: {path}")))
    }

    fn display_kill_progress_dialog(&mut self, title: &str, text: &str) -> Option<u64> {
        if self.fail_dialog_creation {
            return None;
        }
        let id = self.next_dialog_id;
        self.next_dialog_id = self.next_dialog_id.saturating_add(1);
        self.active_dialogs
            .insert(id, (title.to_string(), text.to_string()));
        Some(id)
    }

    fn is_dialog_cancelled(&self, dialog_id: u64) -> bool {
        self.cancelled_dialogs
            .get(&dialog_id)
            .copied()
            .unwrap_or(false)
    }

    fn release_dialog(&mut self, dialog_id: u64) {
        self.active_dialogs.remove(&dialog_id);
        self.cancelled_dialogs.remove(&dialog_id);
    }

    fn is_lua_disabled(&self) -> bool {
        self.lua_disabled
    }
}

/// Fields protected by `command_lock` in `struct lua_extension`.
#[derive(Debug, Default)]
pub struct ExtensionCommandState {
    pub command_queue: VecDeque<ExtensionCommand>,
    pub dtable_initialized: bool,
    pub dtable_interrupted: bool,
    pub progress_id: Option<u64>,
    pub timer_period: Option<VlcTick>,
    pub timer_fire_count: u64,
    pub exiting: bool,
    pub thread_running: bool,
    pub activated: bool,
    pub activating: bool,
    pub deactivating: bool,
    pub player_listener_active: bool,
}

/// Fields protected by `running_lock` in `struct lua_extension`.
#[derive(Debug, Default)]
pub struct ExtensionRunningState {
    pub lua_state: Option<LuaScriptVm>,
    pub item: Option<InputItem>,
}

/// Runtime state of a single Lua extension (`extension_t` + `struct lua_extension`).
pub struct LuaExtension {
    pub id: u64,
    /// Script path or `zip://<archive>!/script.lua` (`psz_name`).
    pub name: String,
    /// Display title (`psz_title`).
    pub title: String,
    pub author: Option<String>,
    pub version: Option<String>,
    pub url: Option<String>,
    pub description: Option<String>,
    pub short_description: Option<String>,
    pub icon_data: Option<Vec<u8>>,
    /// Bitmask of `EXT_*` flags (`i_capabilities`).
    pub capabilities: u32,
    pub command_state: Mutex<ExtensionCommandState>,
    pub running_state: Mutex<ExtensionRunningState>,
    pub wait_cond: Condvar,
}

impl LuaExtension {
    pub fn has_capability(&self, flag: u32) -> bool {
        (self.capabilities & flag) != 0
    }

    /// Mirrors `QueueDeactivateCommand` (`command_lock` must be held by caller).
    pub fn queue_deactivate_command_locked(&self, cmd_state: &mut ExtensionCommandState) -> bool {
        // Free queued commands after the currently running head if any;
        // push CMD_DEACTIVATE.
        if cmd_state.command_queue.len() > 1 {
            cmd_state.command_queue.truncate(1);
        }
        cmd_state
            .command_queue
            .push_back(ExtensionCommand::simple(CommandType::Deactivate));
        cmd_state.deactivating = true;
        cmd_state.activating = false;
        cmd_state.player_listener_active = false;
        self.wait_cond.notify_one();
        true
    }

    /// Mirrors `KillExtension` (`command_lock` must be held by caller).
    pub fn kill_extension_locked(&self, cmd_state: &mut ExtensionCommandState) {
        if cmd_state.dtable_initialized {
            cmd_state.dtable_interrupted = true;
        }
        cmd_state.activated = false;
        cmd_state.exiting = true;
        self.wait_cond.notify_one();
    }

    /// Mirrors `PushCommand__` (`PushCommand` / `PushCommandUnique`).
    pub fn push_command(&self, unique: bool, cmd: ExtensionCommand) {
        let mut cmd_state = self.command_state.lock().unwrap_or_else(|e| e.into_inner());
        if unique {
            let duplicate = cmd_state
                .command_queue
                .iter()
                .any(|existing| existing == &cmd);
            if duplicate {
                self.wait_cond.notify_one();
                return;
            }
        }
        cmd_state.command_queue.push_back(cmd);
        self.wait_cond.notify_one();
    }

    /// Mirrors `DestroyTable(struct lua_extension *sys)` under `command_lock`.
    pub fn destroy_table(&self) {
        let mut cmd_state = self.command_state.lock().unwrap_or_else(|e| e.into_inner());
        cmd_state.dtable_initialized = false;
        cmd_state.dtable_interrupted = false;
    }

    /// Mirrors `Activate(extension_t *p_ext)` from `extension_thread.c`.
    pub fn activate(&self) -> VlcResult<()> {
        let mut cmd_state = self.command_state.lock().unwrap_or_else(|e| e.into_inner());
        if cmd_state.activating {
            return Ok(());
        }
        if !cmd_state.activated {
            cmd_state
                .command_queue
                .push_back(ExtensionCommand::simple(CommandType::Activate));
            if cmd_state.thread_running {
                self.wait_cond.notify_one();
            }
            cmd_state.activating = true;
        }
        if !cmd_state.thread_running {
            cmd_state.exiting = false;
            cmd_state.thread_running = true;
        }
        cmd_state.player_listener_active = true;
        Ok(())
    }

    /// Prepares deactivation under `command_lock`, returning any progress dialog ID to release.
    pub fn prepare_deactivate(&self) -> VlcResult<Option<u64>> {
        let mut cmd_state = self.command_state.lock().unwrap_or_else(|e| e.into_inner());
        if !cmd_state.activated && !cmd_state.activating {
            return Ok(None);
        }
        if cmd_state.exiting {
            return Err(VlcError::Generic("extension is already exiting".into()));
        }
        if let Some(progress_id) = cmd_state.progress_id.take() {
            self.kill_extension_locked(&mut cmd_state);
            Ok(Some(progress_id))
        } else if self.queue_deactivate_command_locked(&mut cmd_state) {
            Ok(None)
        } else {
            Err(VlcError::NoMem)
        }
    }

    /// Mirrors `Deactivate(extensions_manager_t *, extension_t *)`.
    pub fn deactivate(&self, backend: &mut dyn LuaHostBackend) -> VlcResult<()> {
        if let Some(progress_id) = self.prepare_deactivate()? {
            backend.release_dialog(progress_id);
        }
        Ok(())
    }

    /// Drains the next pending command from `command_queue` (used by worker/tests).
    pub fn pop_command(&self) -> Option<ExtensionCommand> {
        let mut cmd_state = self.command_state.lock().unwrap_or_else(|e| e.into_inner());
        cmd_state.command_queue.pop_front()
    }
}

/// Manager owning scanned Lua extensions (`extensions_manager_t`).
pub struct ExtensionsManager {
    pub extensions: Vec<Arc<ExtensionHandle>>,
    pub dialog_event_registered: bool,
    pub logs: Mutex<Vec<String>>,
    pub backend: Mutex<Box<dyn LuaHostBackend + Send>>,
    next_ext_id: Mutex<u64>,
}

/// Shared handle to a [`LuaExtension`] (`extension_t *`).
pub type ExtensionHandle = LuaExtension;

impl ExtensionsManager {
    pub fn new(backend: Box<dyn LuaHostBackend + Send>) -> Self {
        Self {
            extensions: Vec::new(),
            dialog_event_registered: false,
            logs: Mutex::new(Vec::new()),
            backend: Mutex::new(backend),
            next_ext_id: Mutex::new(1),
        }
    }

    fn log(&self, msg: impl Into<String>) {
        if let Ok(mut logs) = self.logs.lock() {
            logs.push(msg.into());
        }
    }

    fn alloc_ext_id(&self) -> u64 {
        let mut guard = self.next_ext_id.lock().unwrap_or_else(|e| e.into_inner());
        let id = *guard;
        *guard = id.saturating_add(1);
        id
    }

    /// Mirrors `Open_Extension(vlc_object_t *p_this)`.
    pub fn open_extension(&mut self) -> VlcResult<()> {
        {
            let backend = self.backend.lock().unwrap_or_else(|e| e.into_inner());
            if backend.is_lua_disabled() {
                return Err(VlcError::Generic("Lua is disabled".into()));
            }
        }
        self.log("Opening Lua Extension module");

        if self.scan_extensions().is_err() {
            self.log("Can't load extensions modules");
            return Err(VlcError::Generic("Can't load extensions modules".into()));
        }

        self.dialog_event_registered = true;
        Ok(())
    }

    /// Mirrors `Close_Extension(vlc_object_t *p_this)`.
    pub fn close_extension(&mut self) {
        self.dialog_event_registered = false;

        let exts = std::mem::take(&mut self.extensions);
        for ext in exts {
            {
                let mut cmd_state = ext.command_state.lock().unwrap_or_else(|e| e.into_inner());
                if cmd_state.activated
                    && cmd_state.progress_id.is_none()
                    && !cmd_state.deactivating
                {
                    cmd_state.exiting = true;
                    ext.queue_deactivate_command_locked(&mut cmd_state);
                } else {
                    if cmd_state.dtable_initialized {
                        cmd_state.dtable_interrupted = true;
                    }
                    cmd_state.exiting = true;
                    ext.wait_cond.notify_one();
                }
                cmd_state.thread_running = false;
                cmd_state.timer_period = None;
            }

            {
                let mut run_state = ext.running_state.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(mut vm) = run_state.lua_state.take() {
                    vm.closed = true;
                    ext.destroy_table();
                }
                run_state.item = None;
            }
        }
    }

    /// Mirrors `ScanExtensions(extensions_manager_t *p_mgr)`.
    pub fn scan_extensions(&mut self) -> VlcResult<()> {
        let scripts = {
            let backend = self.backend.lock().unwrap_or_else(|e| e.into_inner());
            backend.list_extension_scripts()?
        };

        for script in scripts {
            self.scan_lua_callback(&script)?;
        }
        Ok(())
    }

    /// Mirrors `ScanLuaCallback`.
    ///
    /// Note: per-script load/descriptor warnings discard that script and continue
    /// scanning remaining extensions, matching upstream `return VLC_EGENERIC`
    /// batch continuation.
    pub fn scan_lua_callback(&mut self, filename: &str) -> VlcResult<Option<Arc<LuaExtension>>> {
        self.log(format!("Scanning Lua script {filename}"));

        let script_name = normalize_extension_script_name(filename);
        let def = {
            let backend = self.backend.lock().unwrap_or_else(|e| e.into_inner());
            match backend.load_script(&script_name) {
                Ok(d) => d,
                Err(e) => {
                    self.log(format!("Error loading script {script_name}: {e}"));
                    return Ok(None);
                }
            }
        };

        let mut scan_vm = LuaScriptVm::new(&script_name, def);
        scan_vm.dummy_require = true;
        scan_vm.loaded_files.push(script_name.clone());

        let desc_call = match scan_vm.call_function(Some("descriptor"), &[]) {
            Ok(Some(res)) => res,
            Ok(None) => {
                self.log(format!(
                    "Error while running script {script_name}, function descriptor() not found"
                ));
                return Ok(None);
            }
            Err(e) => {
                self.log(format!(
                    "Error while running script {script_name}, function descriptor(): {e}"
                ));
                return Ok(None);
            }
        };

        let desc_table = &desc_call.return_value;
        if desc_table.table_entries().is_none() {
            self.log(format!(
                "In script {script_name}, function descriptor() did not return a table!"
            ));
            return Ok(None);
        }

        let mut capabilities: u32 = 0;
        if let Some(caps_val) = desc_table.get_field("capabilities") {
            if let Some(entries) = caps_val.table_entries() {
                for (_, v) in entries {
                    if let Some(cap_str) = v.as_str() {
                        if let Some(bit) = capability_bit_for_name(cap_str) {
                            capabilities |= bit;
                        } else {
                            self.log(format!(
                                "Extension capability '{cap_str}' unknown in script {script_name}"
                            ));
                        }
                    }
                }
            } else {
                self.log(format!(
                    "In script {script_name}, function descriptor() did not return a table of capabilities."
                ));
            }
        } else {
            self.log(format!(
                "In script {script_name}, function descriptor() did not return a table of capabilities."
            ));
        }

        let title = match desc_table.get_field("title").and_then(LuaValue::as_str) {
            Some(t) => t.to_string(),
            None => {
                self.log(format!(
                    "In script {script_name}, function descriptor() did not return a string as title."
                ));
                script_name.clone()
            }
        };

        let author = get_string_field_or_null(desc_table, "author");
        let description = get_string_field_or_null(desc_table, "description");
        let short_description = get_string_field_or_null(desc_table, "shortdesc");
        let url = get_string_field_or_null(desc_table, "url");
        let version = get_string_field_or_null(desc_table, "version");
        let icon_data = desc_table
            .get_field("icon")
            .and_then(LuaValue::as_bytes)
            .map(|b| b.to_vec());

        self.log(format!(
            "Script {script_name} has the following capability flags: 0x{capabilities:x}"
        ));

        let ext = Arc::new(LuaExtension {
            id: self.alloc_ext_id(),
            name: script_name,
            title,
            author,
            version,
            url,
            description,
            short_description,
            icon_data,
            capabilities,
            command_state: Mutex::new(ExtensionCommandState::default()),
            running_state: Mutex::new(ExtensionRunningState::default()),
            wait_cond: Condvar::new(),
        });
        self.extensions.push(Arc::clone(&ext));
        Ok(Some(ext))
    }

    /// Mirrors `Control(extensions_manager_t *, int, extension_t *, va_list)`.
    pub fn control(
        &self,
        ext: &LuaExtension,
        control: ExtensionControl,
    ) -> VlcResult<ExtensionControlResult> {
        match control {
            ExtensionControl::Activate => {
                ext.activate()?;
                Ok(ExtensionControlResult::Unit)
            }
            ExtensionControl::Deactivate => {
                if let Some(progress_id) = ext.prepare_deactivate()? {
                    let mut backend = self.backend.lock().unwrap_or_else(|e| e.into_inner());
                    backend.release_dialog(progress_id);
                }
                Ok(ExtensionControlResult::Unit)
            }
            ExtensionControl::IsActivated => {
                let cmd_state = ext.command_state.lock().unwrap_or_else(|e| e.into_inner());
                Ok(ExtensionControlResult::Bool(cmd_state.activated))
            }
            ExtensionControl::HasMenu => Ok(ExtensionControlResult::Bool(
                ext.has_capability(EXT_HAS_MENU),
            )),
            ExtensionControl::GetMenu => {
                let entries = self.get_menu_entries(ext)?;
                Ok(ExtensionControlResult::Menu(entries))
            }
            ExtensionControl::TriggerOnly => Ok(ExtensionControlResult::Bool(
                ext.has_capability(EXT_TRIGGER_ONLY),
            )),
            ExtensionControl::Trigger => {
                self.trigger_extension(ext)?;
                Ok(ExtensionControlResult::Unit)
            }
            ExtensionControl::TriggerMenu(id) => {
                Self::trigger_menu(ext, id);
                Ok(ExtensionControlResult::Unit)
            }
            ExtensionControl::SetInput(new_item) => {
                {
                    let cmd_state = ext.command_state.lock().unwrap_or_else(|e| e.into_inner());
                    if cmd_state.exiting {
                        return Err(VlcError::Generic("extension is exiting".into()));
                    }
                }
                {
                    let mut run_state = ext.running_state.lock().unwrap_or_else(|e| e.into_inner());
                    run_state.item = new_item;
                    if ext.has_capability(EXT_INPUT_LISTENER) {
                        ext.push_command(true, ExtensionCommand::simple(CommandType::SetInput));
                    }
                }
                Ok(ExtensionControlResult::Unit)
            }
            ExtensionControl::PlayingChanged(status) => {
                debug_assert!(!ext.name.is_empty());
                if ext.has_capability(EXT_PLAYING_LISTENER) {
                    ext.push_command(
                        false,
                        ExtensionCommand::with_int(CommandType::PlayingChanged, status),
                    );
                }
                Ok(ExtensionControlResult::Unit)
            }
            ExtensionControl::MetaChanged => {
                ext.push_command(false, ExtensionCommand::simple(CommandType::UpdateMeta));
                Ok(ExtensionControlResult::Unit)
            }
        }
    }

    /// Mirrors `lua_ExtensionActivate`.
    pub fn lua_extension_activate(&self, ext: &LuaExtension) -> VlcResult<()> {
        self.lua_execute_function(ext, Some("activate"), &[])
    }

    /// Mirrors `lua_ExtensionDeactivate`.
    pub fn lua_extension_deactivate(&self, ext: &LuaExtension) -> VlcResult<()> {
        let has_lua = {
            let mut run_state = ext.running_state.lock().unwrap_or_else(|e| e.into_inner());
            run_state.item = None;
            run_state.lua_state.is_some()
        };

        if !has_lua {
            return Ok(());
        }

        {
            let mut cmd_state = ext.command_state.lock().unwrap_or_else(|e| e.into_inner());
            if cmd_state.dtable_initialized {
                cmd_state.dtable_interrupted = true;
            }
        }

        let res = self.lua_execute_function(ext, Some("deactivate"), &[]);

        {
            let mut run_state = ext.running_state.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(mut vm) = run_state.lua_state.take() {
                vm.closed = true;
            }
        }
        ext.destroy_table();

        res
    }

    /// Mirrors `lua_ExtensionWidgetClick`.
    pub fn lua_extension_widget_click(
        &self,
        ext: &LuaExtension,
        widget_id: u64,
    ) -> VlcResult<()> {
        let has_lua = {
            let run_state = ext.running_state.lock().unwrap_or_else(|e| e.into_inner());
            run_state.lua_state.is_some()
        };
        if !has_lua {
            return Ok(());
        }

        self.ensure_lua_state_for_ext(ext)?;
        {
            let mut run_state = ext.running_state.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(vm) = run_state.lua_state.as_mut() {
                vm.registry.insert(0, LuaValue::LightUserData(widget_id));
            }
        }
        self.lua_execute_function(ext, None, &[])
    }

    /// Mirrors `GetMenuEntries`.
    pub fn get_menu_entries(&self, ext: &LuaExtension) -> VlcResult<Vec<ExtensionMenuEntry>> {
        {
            let cmd_state = ext.command_state.lock().unwrap_or_else(|e| e.into_inner());
            if !cmd_state.activated || cmd_state.exiting {
                self.log("Can't get menu of an unactivated/dying extension!");
                return Err(VlcError::Generic(
                    "cannot get menu of an unactivated/dying extension".into(),
                ));
            }
        }

        if !ext.has_capability(EXT_HAS_MENU) {
            self.log("can't get a menu from an extension without menu!");
            return Err(VlcError::Generic(
                "extension does not declare menu capability".into(),
            ));
        }

        self.ensure_lua_state_for_ext(ext)?;
        let mut run_state = ext.running_state.lock().unwrap_or_else(|e| e.into_inner());
        let vm = run_state
            .lua_state
            .as_mut()
            .ok_or_else(|| VlcError::Generic("missing Lua state".into()))?;

        let call = match vm.call_function(Some("menu"), &[]) {
            Ok(Some(c)) => c,
            Ok(None) => {
                self.log(format!(
                    "Error while running script {}, function menu() not found",
                    ext.name
                ));
                return Err(VlcError::NotFound("menu() not found".into()));
            }
            Err(e) => {
                self.log(format!(
                    "Error while running script {}, function menu(): {e}",
                    ext.name
                ));
                return Err(e);
            }
        };

        let Some(entries) = call.return_value.table_entries() else {
            self.log(format!(
                "Function menu() in script {} did not return a table",
                ext.name
            ));
            return Err(VlcError::Generic("menu() did not return a table".into()));
        };

        let mut out = Vec::with_capacity(entries.len());
        for (k, v) in entries {
            let Some(id_raw) = k.as_integer() else {
                self.log(format!(
                    "In script {}, an entry in the menu table is invalid!",
                    ext.name
                ));
                return Err(VlcError::InvalidArg("invalid menu table key".into()));
            };
            let Some(title) = v.as_str() else {
                self.log(format!(
                    "In script {}, an entry in the menu table is invalid!",
                    ext.name
                ));
                return Err(VlcError::InvalidArg("invalid menu table value".into()));
            };
            out.push(ExtensionMenuEntry {
                id: (id_raw & 0xFFFF) as u16,
                title: title.to_string(),
            });
        }
        Ok(out)
    }

    /// Mirrors `GetLuaState` (initializes `sys->L` if `None`).
    pub fn ensure_lua_state_for_ext(&self, ext: &LuaExtension) -> VlcResult<()> {
        {
            let run_state = ext.running_state.lock().unwrap_or_else(|e| e.into_inner());
            if run_state.lua_state.is_some() {
                return Ok(());
            }
        }

        let def = {
            let backend = self.backend.lock().unwrap_or_else(|e| e.into_inner());
            backend.load_script(&ext.name)?
        };

        let mut vm = LuaScriptVm::new(&ext.name, def);
        vm.active_extension_id = Some(ext.id);
        for &lib in VLC_LUA_EXTENSION_LIBS {
            vm.opened_libs.push(lib.to_string());
        }
        if cfg!(windows) {
            vm.opened_libs.push("win".to_string());
        }

        {
            let mut cmd_state = ext.command_state.lock().unwrap_or_else(|e| e.into_inner());
            cmd_state.dtable_initialized = true;
            cmd_state.dtable_interrupted = false;
        }

        vm.registered_vlc_fns.push("deactivate".to_string());
        vm.registered_vlc_fns.push("keep_alive".to_string());

        if ext.name.starts_with(VLE_ZIP_PREFIX) {
            vm.custom_require = true;
        } else {
            vm.module_paths = compute_extension_module_paths(&ext.name);
        }

        vm.loaded_files.push(ext.name.clone());

        let mut run_state = ext.running_state.lock().unwrap_or_else(|e| e.into_inner());
        if run_state.lua_state.is_none() {
            run_state.lua_state = Some(vm);
        }
        Ok(())
    }

    /// Mirrors `lua_ExecuteFunction` / `lua_ExecuteFunctionVa`.
    pub fn lua_execute_function(
        &self,
        ext: &LuaExtension,
        function_name: Option<&str>,
        args: &[LuaArg],
    ) -> VlcResult<()> {
        self.ensure_lua_state_for_ext(ext)?;

        let mut run_state = ext.running_state.lock().unwrap_or_else(|e| e.into_inner());
        let vm = run_state
            .lua_state
            .as_mut()
            .ok_or_else(|| VlcError::Generic("could not create Lua state".into()))?;

        match vm.call_function(function_name, args) {
            Ok(None) => {
                if let Some(name) = function_name {
                    self.log(format!(
                        "Error while running script {}, function {name}() not found",
                        ext.name
                    ));
                }
                // Upstream returns VLC_SUCCESS when the function is absent (`goto exit;`).
                Ok(())
            }
            Ok(Some(call)) => {
                if call.dialog_flush_ok {
                    Ok(())
                } else {
                    Err(VlcError::Generic("lua_DialogFlush failed".into()))
                }
            }
            Err(e) => {
                if let Some(name) = function_name {
                    self.log(format!(
                        "Error while running script {}, function {name}(): {e}",
                        ext.name
                    ));
                }
                Err(e)
            }
        }
    }

    /// Mirrors `TriggerMenu(extension_t *p_ext, int i_id)`.
    pub fn trigger_menu(ext: &LuaExtension, id: i32) {
        ext.push_command(false, ExtensionCommand::with_int(CommandType::TriggerMenu, id));
    }

    /// Mirrors `lua_ExtensionTriggerMenu`.
    pub fn lua_extension_trigger_menu(&self, ext: &LuaExtension, id: i32) -> VlcResult<()> {
        self.ensure_lua_state_for_ext(ext)?;

        let mut run_state = ext.running_state.lock().unwrap_or_else(|e| e.into_inner());
        let vm = run_state
            .lua_state
            .as_mut()
            .ok_or_else(|| VlcError::Generic("could not create Lua state".into()))?;

        match vm.call_function(Some("trigger_menu"), &[LuaArg::Num(i64::from(id))]) {
            Ok(None) => {
                self.log(format!(
                    "Error while running script {}, function trigger_menu() not found",
                    ext.name
                ));
                Err(VlcError::Generic("trigger_menu() not found".into()))
            }
            Ok(Some(call)) => {
                if call.dialog_flush_ok {
                    Ok(())
                } else {
                    Err(VlcError::Generic("lua_DialogFlush failed".into()))
                }
            }
            Err(e) => {
                self.log(format!(
                    "Error while running script {}, function trigger_menu(): {e}",
                    ext.name
                ));
                Err(e)
            }
        }
    }

    /// Mirrors `TriggerExtension(extensions_manager_t *p_mgr, extension_t *p_ext)`.
    pub fn trigger_extension(&self, ext: &LuaExtension) -> VlcResult<()> {
        let res = self.lua_execute_function(ext, Some("trigger"), &[]);
        {
            let mut run_state = ext.running_state.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(mut vm) = run_state.lua_state.take() {
                vm.closed = true;
            }
        }
        ext.destroy_table();
        res
    }

    /// Mirrors `vlclua_extension_require`: resolves `<package>/modules/<module>.luac`
    /// and falls back to `<package>/modules/<module>.lua`.
    pub fn vlclua_extension_require(
        &self,
        ext: &LuaExtension,
        module: &str,
    ) -> VlcResult<LuaScriptDefinition> {
        self.log(format!(
            "loading module '{module}' from extension package"
        ));
        let (luac_path, lua_path) = resolve_package_module_paths(&ext.name, module)?;
        let backend = self.backend.lock().unwrap_or_else(|e| e.into_inner());
        if let Ok(def) = backend.load_script(&luac_path) {
            return Ok(def);
        }
        if let Ok(def) = backend.load_script(&lua_path) {
            return Ok(def);
        }
        Err(VlcError::NotFound(format!(
            "unable to load module '{module}' from package"
        )))
    }

    /// Mirrors `vlclua_extension_set` in `LUA_REGISTRYINDEX`.
    pub fn vlclua_extension_set(vm: &mut LuaScriptVm, ext: &LuaExtension) {
        vm.active_extension_id = Some(ext.id);
        vm.registry
            .insert(EXT_REGISTRY_KEY, LuaValue::LightUserData(ext.id));
    }

    /// Mirrors `vlclua_extension_get` from `LUA_REGISTRYINDEX`.
    pub fn vlclua_extension_get(vm: &LuaScriptVm) -> Option<u64> {
        match vm.registry.get(&EXT_REGISTRY_KEY) {
            Some(LuaValue::LightUserData(id)) => Some(*id),
            _ => vm.active_extension_id,
        }
    }

    /// Mirrors `vlclua_extension_deactivate(lua_State *L)`.
    pub fn vlclua_extension_deactivate(ext: &LuaExtension) -> i32 {
        let mut cmd_state = ext.command_state.lock().unwrap_or_else(|e| e.into_inner());
        if ext.queue_deactivate_command_locked(&mut cmd_state) {
            1
        } else {
            0
        }
    }

    /// Mirrors `vlclua_extension_keep_alive(lua_State *L)`.
    pub fn vlclua_extension_keep_alive(&self, ext: &LuaExtension) -> i32 {
        let released_id = {
            let mut cmd_state = ext.command_state.lock().unwrap_or_else(|e| e.into_inner());
            let id = cmd_state.progress_id.take();
            cmd_state.timer_period = Some(WATCH_TIMER_PERIOD);
            cmd_state.timer_fire_count = cmd_state.timer_fire_count.saturating_add(1);
            id
        };
        if let Some(progress_id) = released_id {
            let mut backend = self.backend.lock().unwrap_or_else(|e| e.into_inner());
            backend.release_dialog(progress_id);
        }
        1
    }

    /// Mirrors `vlclua_extension_dialog_callback`.
    pub fn dialog_callback(&self, command: ExtensionDialogCommand) -> VlcResult<()> {
        let Some(ext) = self
            .extensions
            .iter()
            .find(|e| e.id == command.extension_id)
        else {
            return Err(VlcError::NoObj);
        };

        match command.event {
            ExtensionDialogEvent::Click { widget_id } => {
                ext.push_command(true, ExtensionCommand::click(widget_id));
            }
            ExtensionDialogEvent::Close => {
                ext.push_command(true, ExtensionCommand::simple(CommandType::Close));
            }
            ExtensionDialogEvent::Unknown(code) => {
                self.log(format!("Received unknown UI event {code}, discarded"));
            }
        }
        Ok(())
    }

    /// Mirrors `WatchTimerCallback(void *data)`.
    pub fn watch_timer_callback(&self, ext: &LuaExtension) {
        let mut cmd_state = ext.command_state.lock().unwrap_or_else(|e| e.into_inner());

        let has_pending_deactivate = cmd_state
            .command_queue
            .iter()
            .any(|cmd| cmd.kind == CommandType::Deactivate);

        if has_pending_deactivate {
            if let Some(progress_id) = cmd_state.progress_id.take() {
                let mut backend = self.backend.lock().unwrap_or_else(|e| e.into_inner());
                backend.release_dialog(progress_id);
            }
            ext.kill_extension_locked(&mut cmd_state);
            return;
        }

        let mut backend = self.backend.lock().unwrap_or_else(|e| e.into_inner());
        if cmd_state.progress_id.is_none() {
            let text = format!(
                "Extension '{}' does not respond.\nDo you want to kill it now? ",
                ext.title
            );
            let progress_id =
                backend.display_kill_progress_dialog("Extension not responding!", &text);
            if progress_id.is_none() {
                ext.kill_extension_locked(&mut cmd_state);
                return;
            }
            cmd_state.progress_id = progress_id;
            cmd_state.timer_period = Some(WATCH_TIMER_POLL_PERIOD);
            cmd_state.timer_fire_count = cmd_state.timer_fire_count.saturating_add(1);
        } else if let Some(progress_id) = cmd_state.progress_id {
            if backend.is_dialog_cancelled(progress_id) {
                backend.release_dialog(progress_id);
                cmd_state.progress_id = None;
                ext.kill_extension_locked(&mut cmd_state);
                return;
            }
            cmd_state.timer_period = Some(WATCH_TIMER_POLL_PERIOD);
            cmd_state.timer_fire_count = cmd_state.timer_fire_count.saturating_add(1);
        }
    }
}

/// Maps a capability string from `descriptor().capabilities` to its `EXT_*` flag.
pub fn capability_bit_for_name(name: &str) -> Option<u32> {
    EXTENSION_CAPABILITY_NAMES
        .iter()
        .position(|&cap| cap == name)
        .map(|idx| 1u32 << idx)
}

/// Normalizes `.vle` archive paths to `zip://<filename>!/script.lua`, matching `ScanLuaCallback`.
pub fn normalize_extension_script_name(filename: &str) -> String {
    if let Some(dot_idx) = filename.rfind('.') {
        if &filename[dot_idx..] == ".vle" {
            return format!("{VLE_ZIP_PREFIX}{filename}{VLE_SCRIPT_ENTRY}");
        }
    }
    filename.to_string()
}

/// Extracts the underlying `.vle` path from `zip://<filename>!/script.lua`.
pub fn strip_vle_zip_wrapper(script_name: &str) -> Option<&str> {
    script_name
        .strip_prefix(VLE_ZIP_PREFIX)?
        .strip_suffix(VLE_SCRIPT_ENTRY)
}

/// Mirrors `GetStringFieldOrNull(lua_State *L, const char *name)`.
pub fn get_string_field_or_null(table: &LuaValue, name: &str) -> Option<String> {
    table
        .get_field(name)
        .and_then(LuaValue::as_str)
        .map(|s| s.to_string())
}

/// Mirrors `vlclua_extension_require` path resolution:
/// splits at last `'/'` and produces `("<pkg>/modules/<mod>.luac", "<pkg>/modules/<mod>.lua")`.
pub fn resolve_package_module_paths(ext_name: &str, module: &str) -> VlcResult<(String, String)> {
    let Some(slash) = ext_name.rfind('/') else {
        return Err(VlcError::InvalidArg("could not find package name".into()));
    };
    let package = &ext_name[..slash];
    let luac = format!("{package}/modules/{module}.luac");
    let lua = format!("{package}/modules/{module}.lua");
    Ok((luac, lua))
}

/// Derives module search paths for non-zip extension scripts (`vlclua_add_modules_path`).
pub fn compute_extension_module_paths(script_name: &str) -> Vec<String> {
    let Some(slash) = script_name.rfind(['/', '\\']) else {
        return vec!["modules/?.luac".into(), "modules/?.lua".into()];
    };
    let base = &script_name[..slash];
    vec![
        format!("{base}/modules/?.luac"),
        format!("{base}/modules/?.lua"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_descriptor(title: &str, caps: &[&str]) -> LuaValue {
        let cap_entries = caps
            .iter()
            .enumerate()
            .map(|(i, c)| (LuaValue::Integer((i + 1) as i64), LuaValue::Str((*c).into())))
            .collect();
        LuaValue::Table(vec![
            (LuaValue::Str("title".into()), LuaValue::Str(title.into())),
            (
                LuaValue::Str("capabilities".into()),
                LuaValue::Table(cap_entries),
            ),
            (
                LuaValue::Str("author".into()),
                LuaValue::Str("VideoLAN".into()),
            ),
            (
                LuaValue::Str("version".into()),
                LuaValue::Str("1.0".into()),
            ),
            (
                LuaValue::Str("shortdesc".into()),
                LuaValue::Str("Short".into()),
            ),
            (
                LuaValue::Str("icon".into()),
                LuaValue::Bytes(vec![0x89, b'P', b'N', b'G']),
            ),
        ])
    }

    #[test]
    fn scan_descriptor_capabilities_and_vle_package_require() {
        let mut backend = MemoryLuaBackend::new();
        backend.add_script(
            "/ext/sample.vle",
            LuaScriptDefinition {
                descriptor: Some(sample_descriptor(
                    "Sample Ext",
                    &["menu", "input-listener", "unknown-cap"],
                )),
                ..LuaScriptDefinition::default()
            },
        );
        backend.add_file(
            "zip:///ext/sample.vle!/modules/helper.lua",
            LuaScriptDefinition::default(),
        );

        let mut mgr = ExtensionsManager::new(Box::new(backend));
        mgr.open_extension().expect("open_extension should succeed");
        assert!(mgr.dialog_event_registered);
        assert_eq!(mgr.extensions.len(), 1);

        let ext = &mgr.extensions[0];
        assert_eq!(ext.name, "zip:///ext/sample.vle!/script.lua");
        assert_eq!(ext.title, "Sample Ext");
        assert_eq!(ext.short_description.as_deref(), Some("Short"));
        assert_eq!(ext.icon_data.as_deref(), Some(&[0x89, b'P', b'N', b'G'][..]));
        assert_eq!(ext.capabilities, EXT_HAS_MENU | EXT_INPUT_LISTENER);

        // Package require resolves .luac first and falls back to .lua
        let helper = mgr.vlclua_extension_require(ext, "helper");
        assert!(helper.is_ok());

        let missing = mgr.vlclua_extension_require(ext, "missing");
        assert!(missing.is_err());

        mgr.close_extension();
        assert!(!mgr.dialog_event_registered);
        assert!(mgr.extensions.is_empty());
    }

    #[test]
    fn control_lifecycle_menu_and_unique_commands() {
        let mut backend = MemoryLuaBackend::new();
        backend.add_script(
            "/ext/menu_ext.lua",
            LuaScriptDefinition {
                descriptor: Some(sample_descriptor(
                    "Menu Ext",
                    &["menu", "input-listener", "playing-listener"],
                )),
                menu_result: Some(LuaValue::Table(vec![
                    (LuaValue::Integer(1), LuaValue::Str("Fetch".into())),
                    (LuaValue::Integer(0x1_0002), LuaValue::Str("Apply".into())),
                ])),
                ..LuaScriptDefinition::default()
            },
        );

        let mut mgr = ExtensionsManager::new(Box::new(backend));
        mgr.open_extension().unwrap();
        let ext = Arc::clone(&mgr.extensions[0]);

        // Unactivated menu lookup must fail
        assert!(mgr.get_menu_entries(&ext).is_err());

        mgr.control(&ext, ExtensionControl::Activate).unwrap();
        assert_eq!(ext.pop_command(), Some(ExtensionCommand::simple(CommandType::Activate)));
        {
            let mut cs = ext.command_state.lock().unwrap();
            cs.activated = true;
            cs.activating = false;
        }

        let res = mgr.control(&ext, ExtensionControl::GetMenu).unwrap();
        assert_eq!(
            res,
            ExtensionControlResult::Menu(vec![
                ExtensionMenuEntry {
                    id: 1,
                    title: "Fetch".into()
                },
                ExtensionMenuEntry {
                    id: 2,
                    title: "Apply".into()
                },
            ])
        );

        // Unique SET_INPUT deduplicates consecutive SetInput commands
        let item = InputItem::new(7, "file:///movie.mkv", "movie.mkv");
        mgr.control(&ext, ExtensionControl::SetInput(Some(item.clone())))
            .unwrap();
        mgr.control(&ext, ExtensionControl::SetInput(Some(item)))
            .unwrap();
        mgr.control(&ext, ExtensionControl::PlayingChanged(3))
            .unwrap();
        mgr.control(&ext, ExtensionControl::MetaChanged).unwrap();

        assert_eq!(
            ext.pop_command(),
            Some(ExtensionCommand::simple(CommandType::SetInput))
        );
        assert_eq!(
            ext.pop_command(),
            Some(ExtensionCommand::with_int(CommandType::PlayingChanged, 3))
        );
        assert_eq!(
            ext.pop_command(),
            Some(ExtensionCommand::simple(CommandType::UpdateMeta))
        );
        assert_eq!(ext.pop_command(), None);
    }

    #[test]
    fn watch_timer_and_keep_alive_flow() {
        struct SharedBackend(Arc<Mutex<MemoryLuaBackend>>);
        impl LuaHostBackend for SharedBackend {
            fn list_extension_scripts(&self) -> VlcResult<Vec<String>> {
                self.0.lock().unwrap().list_extension_scripts()
            }
            fn load_script(&self, path: &str) -> VlcResult<LuaScriptDefinition> {
                self.0.lock().unwrap().load_script(path)
            }
            fn display_kill_progress_dialog(&mut self, title: &str, text: &str) -> Option<u64> {
                self.0
                    .lock()
                    .unwrap()
                    .display_kill_progress_dialog(title, text)
            }
            fn is_dialog_cancelled(&self, dialog_id: u64) -> bool {
                self.0.lock().unwrap().is_dialog_cancelled(dialog_id)
            }
            fn release_dialog(&mut self, dialog_id: u64) {
                self.0.lock().unwrap().release_dialog(dialog_id);
            }
            fn is_lua_disabled(&self) -> bool {
                self.0.lock().unwrap().is_lua_disabled()
            }
        }

        let mut inner = MemoryLuaBackend::new();
        inner.add_script(
            "/ext/hung.lua",
            LuaScriptDefinition {
                descriptor: Some(sample_descriptor("Hung Ext", &["trigger"])),
                ..LuaScriptDefinition::default()
            },
        );
        let shared = Arc::new(Mutex::new(inner));

        let mut mgr = ExtensionsManager::new(Box::new(SharedBackend(Arc::clone(&shared))));
        mgr.open_extension().unwrap();
        let ext = Arc::clone(&mgr.extensions[0]);

        mgr.ensure_lua_state_for_ext(&ext).unwrap();

        // First watch timer tick opens confirmation dialog & schedules 100ms re-poll
        mgr.watch_timer_callback(&ext);
        let dlg_id = {
            let cs = ext.command_state.lock().unwrap();
            assert_eq!(cs.timer_period, Some(WATCH_TIMER_POLL_PERIOD));
            cs.progress_id.expect("progress dialog must be open")
        };

        // keep_alive cancels progress dialog and resets timer to 10s
        assert_eq!(mgr.vlclua_extension_keep_alive(&ext), 1);
        {
            let cs = ext.command_state.lock().unwrap();
            assert_eq!(cs.progress_id, None);
            assert_eq!(cs.timer_period, Some(WATCH_TIMER_PERIOD));
        }
        assert!(!shared.lock().unwrap().active_dialogs.contains_key(&dlg_id));

        // Second hang -> user confirms kill via cancelled progress dialog -> KillExtension
        mgr.watch_timer_callback(&ext);
        let dlg_id_2 = ext.command_state.lock().unwrap().progress_id.unwrap();
        shared.lock().unwrap().mark_dialog_cancelled(dlg_id_2, true);
        mgr.watch_timer_callback(&ext);

        let cs_after = ext.command_state.lock().unwrap();
        assert!(cs_after.exiting);
        assert!(cs_after.dtable_interrupted);
        assert_eq!(cs_after.progress_id, None);
    }

    #[test]
    fn trigger_extension_and_dialog_callbacks() {
        let mut backend = MemoryLuaBackend::new();
        let mut def = LuaScriptDefinition {
            descriptor: Some(sample_descriptor("Trigger Ext", &["trigger"])),
            ..LuaScriptDefinition::default()
        };
        def.widget_callbacks.insert(42, Ok(LuaValue::Nil));
        backend.add_script("/ext/trig.lua", def);

        let mut mgr = ExtensionsManager::new(Box::new(backend));
        mgr.open_extension().unwrap();
        let ext = Arc::clone(&mgr.extensions[0]);

        // TriggerExtension executes trigger() and tears down lua_State immediately
        mgr.control(&ext, ExtensionControl::Trigger).unwrap();
        assert!(ext.running_state.lock().unwrap().lua_state.is_none());

        // Dialog click and close events push unique commands
        mgr.dialog_callback(ExtensionDialogCommand {
            extension_id: ext.id,
            dialog_id: 1,
            event: ExtensionDialogEvent::Click { widget_id: 42 },
        })
        .unwrap();
        mgr.dialog_callback(ExtensionDialogCommand {
            extension_id: ext.id,
            dialog_id: 1,
            event: ExtensionDialogEvent::Click { widget_id: 42 },
        })
        .unwrap();
        mgr.dialog_callback(ExtensionDialogCommand {
            extension_id: ext.id,
            dialog_id: 1,
            event: ExtensionDialogEvent::Close,
        })
        .unwrap();

        assert_eq!(ext.pop_command(), Some(ExtensionCommand::click(42)));
        assert_eq!(
            ext.pop_command(),
            Some(ExtensionCommand::simple(CommandType::Close))
        );
        assert_eq!(ext.pop_command(), None);
    }
}
