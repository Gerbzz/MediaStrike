//! Pure-Rust port of `videolan/vlc` `src/interface/interface.c`.
//!
//! Upstream provenance:
//! - Source: `src/interface/interface.c` (and declarations in `include/vlc_interface.h`,
//!   `src/libvlc.h`)
//! - Copyright (C) 1998-2007 VLC authors and VideoLAN
//! - Authors: Vincent Seguin <seguin@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides interface thread creation, playlist startup/insertion helpers,
//! autorun module invocation, runtime `"intf-add"` variable callback handling,
//! and interface teardown.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Object variable name used to spawn an interface dynamically at runtime.
pub const INTF_VAR_ADD: &str = "intf-add";
/// Inherited configuration variable naming the default interface chain.
pub const INTF_VAR_DEFAULT: &str = "intf";
/// Inherited boolean variable controlling whether playback starts automatically.
pub const INTF_VAR_AUTOSTART: &str = "playlist-autostart";

/// Module capability for user interface plugins.
pub const CAPABILITY_INTERFACE: &str = "interface";
/// Module capability for startup autorun hooks.
pub const CAPABILITY_AUTORUN: &str = "autorun";

/// Built-in `"intf-add"` choice for the interactive console (`rc`) interface.
pub const INTF_CHOICE_CONSOLE: (&str, &str) = ("rc,none", "Console");
/// Built-in `"intf-add"` choice for the telnet interface.
pub const INTF_CHOICE_TELNET: (&str, &str) = ("telnet,none", "Telnet");
/// Built-in `"intf-add"` choice for the HTTP web interface.
pub const INTF_CHOICE_HTTP: (&str, &str) = ("http,none", "Web");
/// Built-in `"intf-add"` choice for the UPnP server interface.
pub const INTF_CHOICE_UPNP: (&str, &str) = ("upnp,none", "Upnp");
/// Built-in `"intf-add"` choice for mouse gestures.
pub const INTF_CHOICE_GESTURES: (&str, &str) = ("gestures,none", "Mouse Gestures");

/// Dialog identifiers from `enum vlc_intf_dialog` in `include/vlc_interface.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum VlcIntfDialog {
    FileSimple = 1,
    File = 2,
    Disc = 3,
    Net = 4,
    Capture = 5,
    Sat = 6,
    Directory = 7,
    StreamWizard = 8,
    Wizard = 9,
    Playlist = 10,
    Playlists = 11,
    Messages = 12,
    FileInfo = 13,
    Prefs = 14,
    Bookmarks = 15,
    Extended = 16,
    Renderer = 17,
    PopupMenu = 20,
    AudioPopupMenu = 21,
    VideoPopupMenu = 22,
    MiscPopupMenu = 23,
    FileGeneric = 30,
    Interaction = 50,
    SendKey = 51,
    UpdateVlc = 90,
    Vlm = 91,
    Exit = 99,
}

/// Dialog type / option bitflags from `include/vlc_interface.h`.
pub const DIALOG_GOT_ANSWER: i32 = 0x01;
pub const DIALOG_YES_NO_CANCEL: i32 = 0x02;
pub const DIALOG_LOGIN_PW_OK_CANCEL: i32 = 0x04;
pub const DIALOG_PSZ_INPUT_OK_CANCEL: i32 = 0x08;
pub const DIALOG_BLOCKING_ERROR: i32 = 0x10;
pub const DIALOG_NONBLOCKING_ERROR: i32 = 0x20;
pub const DIALOG_USER_PROGRESS: i32 = 0x80;
pub const DIALOG_INTF_PROGRESS: i32 = 0x100;

/// Single option in a parsed `config_chain_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ConfigChainItem {
    pub name: String,
    pub value: Option<String>,
}

/// Unescapes `\\`, `\'`, and `\"` sequences once, matching `config_StringUnescape`.
pub fn config_string_unescape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.peek().copied() {
                Some('\\') | Some('\'') | Some('"') => {
                    if let Some(escaped) = chars.next() {
                        out.push(escaped);
                    }
                }
                _ => out.push(c),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Parses a VLC module configuration chain (`module{opt=val,flag}[:next...]`).
///
/// Mirrors `config_ChainCreate` for a single interface link: extracts the
/// optional module name and the parsed `ConfigChainItem` list, discarding any
/// trailing `:next` links just as `free(config_ChainCreate(...))` does in
/// `intf_Create`.
pub fn parse_config_chain(chain: Option<&str>) -> (Option<String>, Vec<ConfigChainItem>) {
    let Some(raw) = chain else {
        return (None, Vec::new());
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (None, Vec::new());
    }

    let mut module_name = String::new();
    let mut chars = trimmed.char_indices().peekable();
    let mut opts_start: Option<usize> = None;

    while let Some((idx, ch)) = chars.next() {
        match ch {
            '{' => {
                opts_start = Some(idx + 1);
                break;
            }
            ':' => {
                break;
            }
            _ => module_name.push(ch),
        }
    }

    let module_trimmed = module_name.trim();
    let module = if module_trimmed.is_empty() {
        None
    } else {
        Some(module_trimmed.to_string())
    };

    let mut items = Vec::new();
    if let Some(start) = opts_start {
        let rest = &trimmed[start..];
        let mut cur = String::new();
        let mut in_quote: Option<char> = None;
        let mut chars = rest.chars().peekable();

        while let Some(ch) = chars.next() {
            if let Some(q) = in_quote {
                if ch == '\\'
                    && matches!(chars.peek().copied(), Some('\\') | Some('\'') | Some('"'))
                {
                    cur.push(ch);
                    if let Some(next_ch) = chars.next() {
                        cur.push(next_ch);
                    }
                } else if ch == q {
                    in_quote = None;
                } else {
                    cur.push(ch);
                }
                continue;
            }
            match ch {
                '\\' if matches!(chars.peek().copied(), Some('\\') | Some('\'') | Some('"')) => {
                    cur.push(ch);
                    if let Some(next_ch) = chars.next() {
                        cur.push(next_ch);
                    }
                }
                '\'' | '"' => in_quote = Some(ch),
                ',' => {
                    push_chain_option(&mut items, &cur);
                    cur.clear();
                }
                '}' => {
                    break;
                }
                _ => cur.push(ch),
            }
        }
        push_chain_option(&mut items, &cur);
    }

    (module, items)
}

fn push_chain_option(items: &mut Vec<ConfigChainItem>, raw_opt: &str) {
    let opt = raw_opt.trim();
    if opt.is_empty() {
        return;
    }
    if let Some(eq_idx) = opt.find('=') {
        let name = opt[..eq_idx].trim();
        let val = opt[eq_idx + 1..].trim();
        if !name.is_empty() {
            items.push(ConfigChainItem {
                name: name.to_string(),
                value: Some(config_string_unescape(val)),
            });
        }
    } else {
        items.push(ConfigChainItem {
            name: opt.to_string(),
            value: None,
        });
    }
}

/// Choice entry for an interface variable (`VLC_VAR_ADDCHOICE`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct IntfChoice {
    pub value: String,
    pub label: String,
}

/// Variable attached to an `IntfThread` (e.g. `"intf-add"`).
#[derive(Debug, Clone, PartialEq)]
pub struct IntfVar {
    pub name: String,
    pub text: Option<String>,
    pub is_command: bool,
    pub value: VlcValue,
    pub choices: Vec<IntfChoice>,
    pub callbacks: Vec<String>,
}

/// Input item inserted into the playlist during CLI/interface startup.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItem {
    pub mrl: String,
    pub name: Option<String>,
    pub options: Vec<String>,
    pub flags: u32,
}

impl InputItem {
    /// Creates a new input item (`input_item_New`).
    pub fn new(mrl: impl Into<String>, name: Option<String>) -> Self {
        Self {
            mrl: mrl.into(),
            name,
            options: Vec::new(),
            flags: 0,
        }
    }

    /// Appends options and records flags (`input_item_AddOptions`).
    pub fn add_options(&mut self, opts: &[&str], flags: u32) -> VlcResult<()> {
        self.options.extend(opts.iter().map(|s| (*s).to_string()));
        self.flags |= flags;
        Ok(())
    }
}

/// Main playlist state (`vlc_playlist_t`).
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct VlcPlaylist {
    pub items: Vec<InputItem>,
    pub current_index: Option<usize>,
    pub started: bool,
}

impl VlcPlaylist {
    /// Creates an empty playlist.
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of items in the playlist (`vlc_playlist_Count`).
    pub fn count(&self) -> usize {
        self.items.len()
    }

    /// Current item index (`vlc_playlist_GetCurrentIndex`).
    pub fn current_index(&self) -> Option<usize> {
        self.current_index
    }

    /// Inserts an item at `index` (`vlc_playlist_InsertOne`).
    pub fn insert_one(&mut self, index: usize, item: InputItem) -> VlcResult<()> {
        if index > self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "playlist insert index {index} out of bounds (len={})",
                self.items.len()
            )));
        }
        self.items.insert(index, item);
        if let Some(cur) = self.current_index
            && index <= cur
        {
            self.current_index = Some(cur + 1);
        }
        Ok(())
    }

    /// Moves playback cursor to `index` (`vlc_playlist_GoTo`).
    pub fn go_to(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "playlist index {index} out of bounds (len={})",
                self.items.len()
            )));
        }
        self.current_index = Some(index);
        Ok(())
    }

    /// Starts playlist playback (`vlc_playlist_Start`).
    pub fn start(&mut self) {
        self.started = true;
    }

    /// Stops playlist playback.
    pub fn stop(&mut self) {
        self.started = false;
    }
}

/// Registered interface plugin descriptor (`module_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InterfaceModuleDesc {
    pub name: String,
    pub aliases: Vec<String>,
    pub score: i32,
}

impl InterfaceModuleDesc {
    pub fn new(name: impl Into<String>, score: i32) -> Self {
        Self {
            name: name.into(),
            aliases: Vec::new(),
            score,
        }
    }

    pub fn with_alias(mut self, alias: impl Into<String>) -> Self {
        self.aliases.push(alias.into());
        self
    }

    fn matches(&self, target: &str) -> bool {
        self.name == target || self.aliases.iter().any(|a| a == target)
    }
}

/// Activated interface module state (`p_module`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ActiveInterfaceModule {
    pub name: String,
    pub capability: String,
    pub active: bool,
}

/// Autorun hook function invoked during default interface startup.
pub type AutorunFn = Arc<dyn Fn(&LibVlcInt) + Send + Sync>;

/// Registry of `"interface"` and `"autorun"` modules available to `LibVlcInt`.
#[derive(Default, Clone)]
pub struct ModuleRegistry {
    interfaces: Vec<InterfaceModuleDesc>,
    autoruns: Vec<(String, AutorunFn)>,
}

impl std::fmt::Debug for ModuleRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let autorun_names: Vec<&str> = self.autoruns.iter().map(|(n, _)| n.as_str()).collect();
        f.debug_struct("ModuleRegistry")
            .field("interfaces", &self.interfaces)
            .field("autoruns", &autorun_names)
            .finish()
    }
}

impl ModuleRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an interface module candidate.
    pub fn register_interface(&mut self, desc: InterfaceModuleDesc) {
        self.interfaces.push(desc);
    }

    /// Registers an `"autorun"` module callback.
    pub fn register_autorun(&mut self, name: impl Into<String>, hook: AutorunFn) {
        self.autoruns.push((name.into(), hook));
    }

    /// Resolves the best interface module matching `query` (`module_need(..., "interface", ...)`).
    ///
    /// Supports comma-separated fallback lists such as `"rc,none"` or `"qt,any"`,
    /// where `"none"` disables fallback to arbitrary modules and `"any"` (or `None`/empty)
    /// selects the highest-scoring registered module with positive score.
    pub fn match_interface(&self, query: Option<&str>) -> Option<ActiveInterfaceModule> {
        let q = query.map(str::trim).filter(|s| !s.is_empty());
        let Some(chain) = q else {
            return self
                .interfaces
                .iter()
                .filter(|m| m.score > 0)
                .max_by_key(|m| m.score)
                .map(|m| ActiveInterfaceModule {
                    name: m.name.clone(),
                    capability: CAPABILITY_INTERFACE.to_string(),
                    active: true,
                });
        };

        let mut allow_any = false;
        let mut strict_none = false;

        for token in chain.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            if token == "none" {
                strict_none = true;
                break;
            }
            if token == "any" {
                allow_any = true;
                continue;
            }
            if let Some(found) = self
                .interfaces
                .iter()
                .filter(|m| m.matches(token))
                .max_by_key(|m| m.score)
            {
                return Some(ActiveInterfaceModule {
                    name: found.name.clone(),
                    capability: CAPABILITY_INTERFACE.to_string(),
                    active: true,
                });
            }
        }

        if allow_any && !strict_none {
            return self
                .interfaces
                .iter()
                .filter(|m| m.score > 0)
                .max_by_key(|m| m.score)
                .map(|m| ActiveInterfaceModule {
                    name: m.name.clone(),
                    capability: CAPABILITY_INTERFACE.to_string(),
                    active: true,
                });
        }

        None
    }
}

/// Interface thread object (`intf_thread_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct IntfThread {
    pub id: u64,
    pub module: Option<ActiveInterfaceModule>,
    pub cfg: Vec<ConfigChainItem>,
    pub vars: HashMap<String, IntfVar>,
}

/// LibVLC instance state backing `interface.c` operations (`libvlc_int_t` + `libvlc_priv_t`).
#[derive(Debug)]
pub struct LibVlcInt {
    main_playlist: Option<Arc<Mutex<VlcPlaylist>>>,
    interfaces: Mutex<Vec<IntfThread>>,
    vars: Mutex<HashMap<String, VlcValue>>,
    modules: Mutex<ModuleRegistry>,
    logs: Mutex<Vec<String>>,
    isatty_stdin: AtomicBool,
    upnp_enabled: AtomicBool,
    next_intf_id: AtomicU64,
}

impl Default for LibVlcInt {
    fn default() -> Self {
        Self::new()
    }
}

impl LibVlcInt {
    /// Creates a LibVLC instance with an initialized main playlist and default
    /// `"playlist-autostart" = true`.
    pub fn new() -> Self {
        let mut vars = HashMap::new();
        vars.insert(INTF_VAR_AUTOSTART.to_string(), VlcValue::Bool(true));
        Self {
            main_playlist: Some(Arc::new(Mutex::new(VlcPlaylist::new()))),
            interfaces: Mutex::new(Vec::new()),
            vars: Mutex::new(vars),
            modules: Mutex::new(ModuleRegistry::new()),
            logs: Mutex::new(Vec::new()),
            isatty_stdin: AtomicBool::new(true),
            upnp_enabled: AtomicBool::new(false),
            next_intf_id: AtomicU64::new(1),
        }
    }

    /// Creates a LibVLC instance without a main playlist (for testing OOM/missing-playlist paths).
    pub fn without_playlist() -> Self {
        let mut inst = Self::new();
        inst.main_playlist = None;
        inst
    }

    /// Configures whether standard input is a TTY (`HAVE_ISATTY` / `isatty(0)`).
    pub fn set_isatty(&self, isatty: bool) {
        self.isatty_stdin.store(isatty, Ordering::Relaxed);
    }

    /// Configures whether UPnP server interface choice is advertised (`ENABLE_UPNP_SERVER`).
    pub fn set_upnp_enabled(&self, enabled: bool) {
        self.upnp_enabled.store(enabled, Ordering::Relaxed);
    }

    /// Sets an inherited LibVLC variable (e.g., `"intf"`, `"playlist-autostart"`).
    pub fn set_var(&self, name: impl Into<String>, value: VlcValue) {
        let mut vars = self.vars.lock().unwrap_or_else(|e| e.into_inner());
        vars.insert(name.into(), value);
    }

    /// Reads an inherited LibVLC variable.
    pub fn get_var(&self, name: &str) -> Option<VlcValue> {
        let vars = self.vars.lock().unwrap_or_else(|e| e.into_inner());
        vars.get(name).cloned()
    }

    /// Registers an interface module descriptor.
    pub fn register_interface_module(&self, desc: InterfaceModuleDesc) {
        let mut reg = self.modules.lock().unwrap_or_else(|e| e.into_inner());
        reg.register_interface(desc);
    }

    /// Registers an `"autorun"` module callback.
    pub fn register_autorun_module(&self, name: impl Into<String>, hook: AutorunFn) {
        let mut reg = self.modules.lock().unwrap_or_else(|e| e.into_inner());
        reg.register_autorun(name, hook);
    }

    /// Returns a snapshot of active interface threads in head-to-tail order.
    pub fn interfaces_snapshot(&self) -> Vec<IntfThread> {
        self.interfaces
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Returns the number of currently active interfaces.
    pub fn interface_count(&self) -> usize {
        self.interfaces
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .len()
    }

    /// Returns recorded log messages (`msg_Info` / `msg_Err`).
    pub fn logs_snapshot(&self) -> Vec<String> {
        self.logs.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn log(&self, msg: impl Into<String>) {
        self.logs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(msg.into());
    }

    fn inherit_bool(&self, name: &str) -> bool {
        match self.get_var(name) {
            Some(VlcValue::Bool(b)) => b,
            Some(VlcValue::Int(i)) => i != 0,
            _ => false,
        }
    }

    fn inherit_string(&self, name: &str) -> Option<String> {
        match self.get_var(name) {
            Some(VlcValue::String(s)) if !s.is_empty() => Some(s),
            _ => None,
        }
    }
}

/// Returns the main playlist associated with the LibVLC instance (`vlc_intf_GetMainPlaylist`).
pub fn vlc_intf_get_main_playlist(libvlc: &LibVlcInt) -> VlcResult<Arc<Mutex<VlcPlaylist>>> {
    libvlc.main_playlist.clone().ok_or(VlcError::NoMem)
}

/// Creates and starts an interface (`intf_Create`).
///
/// Mirrors `src/interface/interface.c:intf_Create`:
/// 1. Ensures the main playlist exists (`VlcError::NoMem` if absent).
/// 2. Creates `"intf-add"` command variable and populates interface choices.
/// 3. Parses `chain` into module name and `ConfigChainItem` list.
/// 4. Probes matching `"interface"` module; returns `VlcError::Generic` on failure.
/// 5. Prepends the initialized interface to `libvlc`'s interface list and returns its ID.
pub fn intf_create(libvlc: &LibVlcInt, chain: Option<&str>) -> VlcResult<u64> {
    if libvlc.main_playlist.is_none() {
        return Err(VlcError::NoMem);
    }

    let mut choices = Vec::new();
    if libvlc.isatty_stdin.load(Ordering::Relaxed) {
        choices.push(IntfChoice {
            value: INTF_CHOICE_CONSOLE.0.to_string(),
            label: INTF_CHOICE_CONSOLE.1.to_string(),
        });
    }
    choices.push(IntfChoice {
        value: INTF_CHOICE_TELNET.0.to_string(),
        label: INTF_CHOICE_TELNET.1.to_string(),
    });
    choices.push(IntfChoice {
        value: INTF_CHOICE_HTTP.0.to_string(),
        label: INTF_CHOICE_HTTP.1.to_string(),
    });
    if libvlc.upnp_enabled.load(Ordering::Relaxed) {
        choices.push(IntfChoice {
            value: INTF_CHOICE_UPNP.0.to_string(),
            label: INTF_CHOICE_UPNP.1.to_string(),
        });
    }
    choices.push(IntfChoice {
        value: INTF_CHOICE_GESTURES.0.to_string(),
        label: INTF_CHOICE_GESTURES.1.to_string(),
    });

    let mut vars = HashMap::new();
    vars.insert(
        INTF_VAR_ADD.to_string(),
        IntfVar {
            name: INTF_VAR_ADD.to_string(),
            text: Some("Add Interface".to_string()),
            is_command: true,
            value: VlcValue::String(String::new()),
            choices,
            callbacks: vec!["AddIntfCallback".to_string()],
        },
    );

    let (module_query, cfg) = parse_config_chain(chain);
    let active_mod = {
        let reg = libvlc.modules.lock().unwrap_or_else(|e| e.into_inner());
        reg.match_interface(module_query.as_deref())
    };

    let Some(module) = active_mod else {
        libvlc.log("no suitable interface module");
        return Err(VlcError::Generic("no suitable interface module".to_string()));
    };

    let id = libvlc.next_intf_id.fetch_add(1, Ordering::Relaxed);
    let intf = IntfThread {
        id,
        module: Some(module),
        cfg,
        vars,
    };

    let mut list = libvlc.interfaces.lock().unwrap_or_else(|e| e.into_inner());
    list.insert(0, intf);
    Ok(id)
}

/// Inserts an item at the beginning of the main playlist (`intf_InsertItem`).
///
/// Used during initialization to compensate for reverse CLI parsing order.
pub fn intf_insert_item(
    libvlc: &LibVlcInt,
    mrl: &str,
    options: &[&str],
    flags: u32,
) -> VlcResult<()> {
    let mut item = InputItem::new(mrl, None);
    item.add_options(options, flags)?;

    let playlist = vlc_intf_get_main_playlist(libvlc)?;
    let mut guard = playlist.lock().unwrap_or_else(|e| e.into_inner());
    guard.insert_one(0, item)
}

/// Automatically starts playlist playback when `"playlist-autostart"` is enabled (`libvlc_InternalPlay`).
pub fn libvlc_internal_play(libvlc: &LibVlcInt) {
    if !libvlc.inherit_bool(INTF_VAR_AUTOSTART) {
        return;
    }
    let Some(playlist) = libvlc.main_playlist.clone() else {
        return;
    };
    let mut guard = playlist.lock().unwrap_or_else(|e| e.into_inner());
    if guard.count() > 0 {
        if guard.current_index().is_none() {
            let _ = guard.go_to(0);
        }
        guard.start();
    }
}

/// Runs all registered `"autorun"` modules (`libvlc_AutoRun`).
pub fn libvlc_auto_run(libvlc: &LibVlcInt) {
    let hooks: Vec<AutorunFn> = {
        let reg = libvlc.modules.lock().unwrap_or_else(|e| e.into_inner());
        reg.autoruns.iter().map(|(_, f)| Arc::clone(f)).collect()
    };
    for hook in hooks {
        hook(libvlc);
    }
}

/// Starts an interface plugin, or runs autorun + default interface if `name` is `None`
/// (`libvlc_InternalAddIntf`).
pub fn libvlc_internal_add_intf(libvlc: &LibVlcInt, name: Option<&str>) -> VlcResult<u64> {
    let (display_name, res) = match name {
        Some(n) => (n.to_string(), intf_create(libvlc, Some(n))),
        None => {
            libvlc_auto_run(libvlc);
            let intf = libvlc.inherit_string(INTF_VAR_DEFAULT);
            if intf.is_none() {
                libvlc.log(
                    "Running vlc with the default interface. Use 'cvlc' to use vlc without interface.",
                );
            }
            let r = intf_create(libvlc, intf.as_deref());
            ("default".to_string(), r)
        }
    };

    if res.is_err() {
        libvlc.log(format!(
            "interface \"{display_name}\" initialization failed"
        ));
    }
    res
}

/// Stops and destroys all active interfaces (`intf_DestroyAll`), returning the count destroyed.
pub fn intf_destroy_all(libvlc: &LibVlcInt) -> usize {
    let mut destroyed = 0;
    loop {
        let next = {
            let mut list = libvlc.interfaces.lock().unwrap_or_else(|e| e.into_inner());
            if list.is_empty() {
                None
            } else {
                Some(list.remove(0))
            }
        };

        let Some(mut intf) = next else {
            break;
        };

        if let Some(ref mut m) = intf.module {
            m.active = false;
        }
        intf.module = None;
        intf.cfg.clear();
        if let Some(var) = intf.vars.get_mut(INTF_VAR_ADD) {
            var.callbacks.clear();
        }
        destroyed += 1;
    }
    destroyed
}

/// Variable callback for `"intf-add"` (`AddIntfCallback`).
pub fn add_intf_callback(
    libvlc: &LibVlcInt,
    _var: &str,
    _old: &VlcValue,
    cur: &VlcValue,
) -> VlcResult<u64> {
    let chain = match cur {
        VlcValue::String(s) => s.as_str(),
        _ => return Err(VlcError::BadVar),
    };
    let res = intf_create(libvlc, Some(chain));
    if res.is_err() {
        libvlc.log(format!("interface \"{chain}\" initialization failed"));
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup_libvlc() -> LibVlcInt {
        let libvlc = LibVlcInt::new();
        libvlc.register_interface_module(
            InterfaceModuleDesc::new("qt", 100).with_alias("default"),
        );
        libvlc.register_interface_module(InterfaceModuleDesc::new("rc", 20));
        libvlc.register_interface_module(InterfaceModuleDesc::new("http", 10));
        libvlc.register_interface_module(InterfaceModuleDesc::new("telnet", 10));
        libvlc
    }

    #[test]
    fn parse_config_chain_extracts_module_and_unescaped_options() {
        let (module, cfg) = parse_config_chain(Some(
            r#"http{port=8080,host="127.0.0.1",msg="a,b\"c",verbose}:dummy"#,
        ));
        assert_eq!(module.as_deref(), Some("http"));
        assert_eq!(
            cfg,
            vec![
                ConfigChainItem {
                    name: "port".into(),
                    value: Some("8080".into()),
                },
                ConfigChainItem {
                    name: "host".into(),
                    value: Some("127.0.0.1".into()),
                },
                ConfigChainItem {
                    name: "msg".into(),
                    value: Some("a,b\"c".into()),
                },
                ConfigChainItem {
                    name: "verbose".into(),
                    value: None,
                },
            ]
        );
    }

    #[test]
    fn intf_create_populates_choices_prepends_and_destroys_all() {
        let libvlc = setup_libvlc();
        libvlc.set_isatty(true);
        libvlc.set_upnp_enabled(true);

        let id1 = intf_create(&libvlc, Some("rc,none")).expect("rc interface");
        let id2 = intf_create(&libvlc, Some("http{port=8080}")).expect("http interface");
        assert_ne!(id1, id2);

        let snap = libvlc.interfaces_snapshot();
        assert_eq!(snap.len(), 2);
        // Most recently created interface is prepended at head.
        assert_eq!(snap[0].id, id2);
        assert_eq!(snap[0].module.as_ref().unwrap().name, "http");
        assert_eq!(snap[1].id, id1);

        let add_var = &snap[0].vars[INTF_VAR_ADD];
        assert!(add_var.is_command);
        assert_eq!(add_var.choices.len(), 5);
        assert_eq!(add_var.choices[0].value, "rc,none");
        assert_eq!(add_var.choices[3].value, "upnp,none");

        assert!(intf_create(&libvlc, Some("nonexistent,none")).is_err());
        assert_eq!(intf_destroy_all(&libvlc), 2);
        assert_eq!(libvlc.interface_count(), 0);
    }

    #[test]
    fn insert_item_and_internal_play_autostart() {
        let libvlc = setup_libvlc();
        intf_insert_item(&libvlc, "file:///second.mkv", &[], 0).unwrap();
        intf_insert_item(&libvlc, "file:///first.mkv", &[":no-video"], 1).unwrap();

        let pl = vlc_intf_get_main_playlist(&libvlc).unwrap();
        {
            let guard = pl.lock().unwrap();
            assert_eq!(guard.count(), 2);
            assert_eq!(guard.items[0].mrl, "file:///first.mkv");
            assert_eq!(guard.items[0].options, vec![":no-video"]);
            assert_eq!(guard.items[1].mrl, "file:///second.mkv");
            assert!(!guard.started);
        }

        libvlc.set_var(INTF_VAR_AUTOSTART, VlcValue::Bool(false));
        libvlc_internal_play(&libvlc);
        assert!(!pl.lock().unwrap().started);

        libvlc.set_var(INTF_VAR_AUTOSTART, VlcValue::Bool(true));
        libvlc_internal_play(&libvlc);
        let guard = pl.lock().unwrap();
        assert!(guard.started);
        assert_eq!(guard.current_index(), Some(0));
    }

    #[test]
    fn internal_add_intf_runs_autorun_and_callback_spawns_intf() {
        let libvlc = setup_libvlc();
        let autorun_ran = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&autorun_ran);
        libvlc.register_autorun_module(
            "test-autorun",
            Arc::new(move |_inst| {
                flag.store(true, Ordering::SeqCst);
            }),
        );

        let default_id = libvlc_internal_add_intf(&libvlc, None).expect("default intf");
        assert!(autorun_ran.load(Ordering::SeqCst));
        assert_eq!(libvlc.interface_count(), 1);
        assert_eq!(libvlc.interfaces_snapshot()[0].id, default_id);
        assert_eq!(
            libvlc.interfaces_snapshot()[0].module.as_ref().unwrap().name,
            "qt"
        );
        assert!(libvlc
            .logs_snapshot()
            .iter()
            .any(|l| l.contains("default interface")));

        let cb_id = add_intf_callback(
            &libvlc,
            INTF_VAR_ADD,
            &VlcValue::Void,
            &VlcValue::String("telnet,none".to_string()),
        )
        .expect("callback spawns telnet");
        assert_eq!(libvlc.interface_count(), 2);
        assert_eq!(libvlc.interfaces_snapshot()[0].id, cb_id);

        assert!(LibVlcInt::without_playlist()
            .main_playlist
            .is_none());
        assert_eq!(
            intf_create(&LibVlcInt::without_playlist(), Some("rc")),
            Err(VlcError::NoMem)
        );
    }
}
