//! Pure-Rust port of `videolan/vlc` `modules/lua/services_discovery.c`.
//!
//! Upstream provenance:
//! - Source file: `modules/lua/services_discovery.c` (~467 LOC)
//! - Copyright (C) 2010 VideoLAN and AUTHORS
//! - Authors: Fabio Ritrovato, Rémi Duraffort
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC headers & module)
//!
//! Provides Lua-backed Services Discovery (`Open_LuaSD`, `Close_LuaSD`,
//! `vlclua_probe_sd`, `Control`, `DoSearch`, and `FillDescriptor`) using a
//! safe killable query queue and a `LuaSdRuntime` host trait.

#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

/// Subdirectory under the VLC Lua scripts root for services discovery scripts.
pub const LUA_SD_SUBDIR: &str = "sd";

/// Module options accepted by generic `"lua"` / `"luasd"` SD invocations (`ppsz_sd_options`).
pub const SD_OPTIONS: &[&str] = &["sd"];

/// Supported services discovery capability names (`ppsz_capabilities`).
pub const SD_CAPABILITIES: &[&str] = &["search"];

/// Lua namespace table name for VLC bindings.
pub const LUA_VLC_NAMESPACE: &str = "vlc";

/// Worker thread name (`vlc_thread_set_name("vlc-lua-service")`).
pub const LUA_SD_THREAD_NAME: &str = "vlc-lua-service";

/// VLC Lua libraries registered into the `"vlc"` namespace for SD scripts.
pub const LUA_SD_LIBS: &[&str] = &[
    "input",
    "msg",
    "object",
    "sd_sd",
    "strings",
    "variables",
    "stream",
    "gettext",
    "xml",
];

/// Bitmask capability flag for search (`SD_CAP_SEARCH` = `1 << 0`).
pub const SD_CAP_SEARCH: u32 = 1 << 0;

/// Service discovery categories (`enum services_discovery_category_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum ServicesDiscoveryCategory {
    Devices = 1,
    Lan = 2,
    Internet = 3,
    MyComputer = 4,
}

/// Service discovery control commands (`enum services_discovery_command_e`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ServicesDiscoveryCommand {
    /// `SD_CMD_SEARCH`: enqueue a search query for asynchronous execution.
    Search(String),
    /// `SD_CMD_DESCRIPTOR`: query the script's `descriptor()` metadata.
    Descriptor,
}

/// Response from executing `Control`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ControlResponse {
    /// Search query queued (or acknowledged).
    Ack,
    /// Populated services discovery descriptor.
    Descriptor(ServicesDiscoveryDescriptor),
}

/// Service discovery descriptor (`services_discovery_descriptor_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ServicesDiscoveryDescriptor {
    /// Human-readable short description (`psz_short_desc`).
    pub short_desc: Option<String>,
    /// URL to the icon representing the service (`psz_icon_url`).
    pub icon_url: Option<String>,
    /// Service URL (`psz_url`).
    pub url: Option<String>,
    /// Bitmask of `SD_CAP_*` capability flags (`i_capabilities`).
    pub capabilities: u32,
}

/// Raw table returned by a Lua SD script's global `descriptor()` function.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct LuaSdDescriptorTable {
    pub title: Option<String>,
    pub short_description: Option<String>,
    pub icon: Option<String>,
    pub url: Option<String>,
    pub capabilities: Vec<String>,
}

/// Probe entry emitted by `vlclua_probe_sd` (`vlc_sd_probe_Add`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SdProbeEntry {
    pub chain: String,
    pub description: String,
    pub category: ServicesDiscoveryCategory,
}

/// Result of probing a Lua SD script (`VLC_PROBE_CONTINUE` vs added entry).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ProbeOutcome {
    /// Probe added an entry (`VLC_PROBE_STOP` / `VLC_SUCCESS` equivalent).
    Added(SdProbeEntry),
    /// Script missing or failed to load (`VLC_PROBE_CONTINUE`).
    Continue,
}

/// Diagnostic log severity matching `msg_Err` / `msg_Warn` / `msg_Dbg`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SdLogLevel {
    Error,
    Warn,
    Debug,
}

/// Queued search request (`struct sd_query`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SdQuery {
    pub query: String,
}

/// Thread-safe killable FIFO queue mirroring `vlc_queue_t` + `dead` flag.
#[derive(Debug)]
pub struct KillableQueue<T> {
    inner: Mutex<KillableQueueState<T>>,
    cv: Condvar,
}

#[derive(Debug)]
struct KillableQueueState<T> {
    items: VecDeque<T>,
    dead: bool,
}

impl<T> Default for KillableQueue<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> KillableQueue<T> {
    /// Initialize an empty live queue (`vlc_queue_Init` + `dead = false`).
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(KillableQueueState {
                items: VecDeque::new(),
                dead: false,
            }),
            cv: Condvar::new(),
        }
    }

    /// Enqueue an item and wake one waiting consumer (`vlc_queue_Enqueue`).
    pub fn enqueue(&self, item: T) {
        let mut guard = match self.inner.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        if !guard.dead {
            guard.items.push_back(item);
            self.cv.notify_one();
        }
    }

    /// Mark the queue dead and wake all consumers (`vlc_queue_Kill`).
    pub fn kill(&self) {
        let mut guard = match self.inner.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.dead = true;
        self.cv.notify_all();
    }

    /// Return `true` if `kill()` has been called.
    pub fn is_dead(&self) -> bool {
        let guard = match self.inner.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.dead
    }

    /// Block until an item is available or the queue is killed (`vlc_queue_DequeueKillable`).
    ///
    /// Matches VLC semantics: returns `None` once killed (even if items remain, or after drain).
    pub fn dequeue_killable(&self) -> Option<T> {
        let mut guard = match self.inner.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        loop {
            if guard.dead {
                return None;
            }
            if let Some(item) = guard.items.pop_front() {
                return Some(item);
            }
            guard = match self.cv.wait(guard) {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
        }
    }
}

/// Abstract Lua VM / VLC bridge contract required by `services_discovery.c`.
///
/// Implementors provide script lookup, Lua state lifecycle, and callbacks into
/// the script's `descriptor()`, `main()`, and `search(query)` functions.
pub trait LuaSdRuntime: Send + 'static {
    /// Whether Lua support is disabled (`lua_Disabled`).
    fn is_lua_disabled(&self) -> bool;

    /// Resolve a script path (`vlclua_find_file(subdir, name)`).
    fn find_file(&self, subdir: &str, name: &str) -> Option<String>;

    /// Open standard Lua libraries (`luaL_openlibs`).
    fn open_libs(&mut self) -> VlcResult<()>;

    /// Register the `"vlc"` namespace and its SD sub-libraries.
    fn register_vlc_libs(&mut self, namespace: &str, libs: &[&str]) -> VlcResult<()>;

    /// Add the script's parent directory to Lua's module search path (`vlclua_add_modules_path`).
    fn add_modules_path(&mut self, filename: &str) -> VlcResult<()>;

    /// Load and execute a Lua script file (`vlclua_dofile`).
    fn dofile(&mut self, filename: &str) -> VlcResult<()>;

    /// Invoke the script's global `descriptor()` function and read its table.
    fn call_descriptor(&mut self) -> VlcResult<LuaSdDescriptorTable>;

    /// Invoke the script's global `main()` entry point.
    fn call_main(&mut self) -> VlcResult<()>;

    /// Invoke the script's global `search(query)` function.
    fn call_search(&mut self, query: &str) -> VlcResult<()>;

    /// Trigger a full Lua GC cycle (`lua_gc(L, LUA_GCCOLLECT, 0)`).
    fn gc_collect(&mut self);

    /// Spawn a fresh isolated runtime instance for `FillDescriptor` (`luaL_newstate`).
    fn clone_fresh_state(&self) -> VlcResult<Box<dyn LuaSdRuntime>>;

    /// Emit a diagnostic log message (`msg_Err` / `msg_Warn` / `msg_Dbg`).
    fn log(&self, level: SdLogLevel, message: &str);
}

/// Configuration passed to `open_lua_sd` (mirrors `services_discovery_t` input fields).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct LuaSdConfig {
    /// Module name (`p_sd->psz_name`), e.g. `"lua"`, `"luasd"`, or a built-in SD script name.
    pub name: String,
    /// Optional explicit `"lua-sd"` option value from config chain (`p_sd->p_cfg`).
    pub lua_sd_option: Option<String>,
}

/// Escape special characters in a VLC config chain string (`config_StringEscape`).
///
/// Escapes `\`, `'`, and `"` with a preceding backslash `\`.
pub fn config_string_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if matches!(ch, '\\' | '\'' | '"') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// Extract the SD description title from an already-loaded Lua runtime (`vlclua_sd_description`).
///
/// Calls `descriptor()`, checks for a non-empty `title`, and logs warnings on missing
/// or failing descriptor functions, returning `None` if unavailable.
pub fn vlclua_sd_description(runtime: &mut dyn LuaSdRuntime, filename: &str) -> Option<String> {
    match runtime.call_descriptor() {
        Ok(desc) => match desc.title {
            Some(title) => Some(title),
            None => {
                runtime.log(
                    SdLogLevel::Warn,
                    &format!("'descriptor' function in '{filename}' returned no title"),
                );
                None
            }
        },
        Err(err) => {
            runtime.log(
                SdLogLevel::Warn,
                &format!("Error while running script {filename}, function descriptor(): {err}"),
            );
            None
        }
    }
}

/// Probe a Lua services discovery script (`vlclua_probe_sd`).
pub fn vlclua_probe_sd(runtime: &mut dyn LuaSdRuntime, name: &str) -> VlcResult<ProbeOutcome> {
    let Some(filename) = runtime.find_file(LUA_SD_SUBDIR, name) else {
        runtime.log(
            SdLogLevel::Error,
            &format!("Couldn't probe lua services discovery script \"{name}\"."),
        );
        return Ok(ProbeOutcome::Continue);
    };

    runtime.open_libs()?;
    if let Err(err) = runtime.add_modules_path(&filename) {
        runtime.log(
            SdLogLevel::Error,
            &format!("Error while setting the module search path for {filename}: {err}"),
        );
        return Err(VlcError::NoMem);
    }
    if let Err(err) = runtime.dofile(&filename) {
        runtime.log(
            SdLogLevel::Error,
            &format!("Error loading script {filename}: {err}"),
        );
        return Ok(ProbeOutcome::Continue);
    }

    let description =
        vlclua_sd_description(runtime, &filename).unwrap_or_else(|| name.to_string());
    let name_esc = config_string_escape(name);
    let chain = format!("lua{{sd='{name_esc}'}}");

    Ok(ProbeOutcome::Added(SdProbeEntry {
        chain,
        description,
        category: ServicesDiscoveryCategory::Internet,
    }))
}

/// Populate a `ServicesDiscoveryDescriptor` by loading `filename` in a fresh Lua state (`FillDescriptor`).
pub fn fill_descriptor(
    runtime: &dyn LuaSdRuntime,
    filename: &str,
) -> VlcResult<ServicesDiscoveryDescriptor> {
    let mut fresh = runtime.clone_fresh_state()?;

    if let Err(err) = fresh.dofile(filename) {
        fresh.log(
            SdLogLevel::Error,
            &format!("Error loading script {filename}: {err}"),
        );
        return Err(VlcError::Generic(format!(
            "Error loading script {filename}: {err}"
        )));
    }

    let table = match fresh.call_descriptor() {
        Ok(t) => t,
        Err(err) => {
            fresh.log(
                SdLogLevel::Warn,
                &format!("Error getting the descriptor in '{filename}': {err}"),
            );
            return Err(VlcError::Generic(format!(
                "Error getting the descriptor in '{filename}': {err}"
            )));
        }
    };

    let mut capabilities: u32 = 0;
    for cap in &table.capabilities {
        if let Some(idx) = SD_CAPABILITIES.iter().position(|&known| known == cap) {
            if idx < 32 {
                capabilities |= 1u32 << idx;
            }
        } else {
            fresh.log(
                SdLogLevel::Warn,
                &format!("Services discovery capability '{cap}' unknown in script '{filename}'"),
            );
        }
    }

    Ok(ServicesDiscoveryDescriptor {
        short_desc: table.short_description,
        icon_url: table.icon,
        url: table.url,
        capabilities,
    })
}

/// Execute a single search query on the Lua state (`DoSearch`).
pub fn do_search(runtime: &mut dyn LuaSdRuntime, filename: &str, query: &str) -> VlcResult<()> {
    if let Err(err) = runtime.call_search(query) {
        runtime.log(
            SdLogLevel::Error,
            &format!("Error while running the script '{filename}': {err}"),
        );
        return Err(VlcError::Generic(format!(
            "Error while running the script '{filename}': {err}"
        )));
    }
    Ok(())
}

/// Active Lua Services Discovery instance (`services_discovery_t` + `services_discovery_sys_t`).
pub struct LuaSdService {
    /// Human-readable description (`p_sd->description`).
    pub description: String,
    /// Resolved script filename (`p_sys->psz_filename`).
    pub filename: String,
    queue: Arc<KillableQueue<SdQuery>>,
    runtime_template: Arc<Mutex<Box<dyn LuaSdRuntime>>>,
    worker: Option<JoinHandle<()>>,
}

impl LuaSdService {
    /// Open and start a Lua services discovery instance (`Open_LuaSD`).
    pub fn open(config: &LuaSdConfig, mut runtime: Box<dyn LuaSdRuntime>) -> VlcResult<Self> {
        if runtime.is_lua_disabled() {
            return Err(VlcError::Generic("Lua is disabled".to_string()));
        }

        let script_name = if config.name == "lua" || config.name == "luasd" {
            config
                .lua_sd_option
                .clone()
                .unwrap_or_default()
        } else {
            config.name.clone()
        };

        let Some(filename) = runtime.find_file(LUA_SD_SUBDIR, &script_name) else {
            runtime.log(
                SdLogLevel::Error,
                &format!("Couldn't find lua services discovery script \"{script_name}\"."),
            );
            return Err(VlcError::NotFound(format!(
                "Couldn't find lua services discovery script \"{script_name}\""
            )));
        };

        runtime.open_libs()?;
        runtime.register_vlc_libs(LUA_VLC_NAMESPACE, LUA_SD_LIBS)?;

        if let Err(err) = runtime.add_modules_path(&filename) {
            runtime.log(
                SdLogLevel::Warn,
                &format!("Error while setting the module search path for {filename}: {err}"),
            );
            return Err(VlcError::Generic(format!(
                "Error while setting the module search path for {filename}: {err}"
            )));
        }

        if let Err(err) = runtime.dofile(&filename) {
            runtime.log(
                SdLogLevel::Error,
                &format!("Error loading script {filename}: {err}"),
            );
            return Err(VlcError::Generic(format!(
                "Error loading script {filename}: {err}"
            )));
        }

        let description = vlclua_sd_description(&mut *runtime, &filename)
            .unwrap_or_else(|| config.name.clone());

        let descriptor_template = runtime.clone_fresh_state()?;
        let runtime_template = Arc::new(Mutex::new(descriptor_template));
        let queue = Arc::new(KillableQueue::new());

        let thread_queue = Arc::clone(&queue);
        let thread_filename = filename.clone();

        let worker = thread::Builder::new()
            .name(LUA_SD_THREAD_NAME.to_string())
            .spawn(move || {
                run_worker(runtime, &thread_filename, &thread_queue);
            })
            .map_err(|e| VlcError::Generic(format!("Failed to spawn Lua SD thread: {e}")))?;

        Ok(Self {
            description,
            filename,
            queue,
            runtime_template,
            worker: Some(worker),
        })
    }

    /// Issue a control command to the services discovery instance (`Control`).
    pub fn control(&self, cmd: ServicesDiscoveryCommand) -> VlcResult<ControlResponse> {
        match cmd {
            ServicesDiscoveryCommand::Search(query) => {
                self.queue.enqueue(SdQuery { query });
                Ok(ControlResponse::Ack)
            }
            ServicesDiscoveryCommand::Descriptor => {
                let guard = match self.runtime_template.lock() {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };
                let desc = fill_descriptor(&**guard, &self.filename)?;
                Ok(ControlResponse::Descriptor(desc))
            }
        }
    }

    /// Close the services discovery instance, killing the queue and joining the thread (`Close_LuaSD`).
    pub fn close(mut self) {
        self.shutdown_internal();
    }

    fn shutdown_internal(&mut self) {
        self.queue.kill();
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for LuaSdService {
    fn drop(&mut self) {
        self.shutdown_internal();
    }
}

/// Worker thread entry point (`Run`).
fn run_worker(
    mut runtime: Box<dyn LuaSdRuntime>,
    filename: &str,
    queue: &KillableQueue<SdQuery>,
) {
    if let Err(err) = runtime.call_main() {
        runtime.log(
            SdLogLevel::Error,
            &format!("Error while running script {filename}, function main(): {err}"),
        );
        return;
    }
    runtime.log(
        SdLogLevel::Debug,
        &format!("LuaSD script loaded: {filename}"),
    );

    // Force GC because the core keeps the SD open while Lua does not collect until close.
    runtime.gc_collect();

    while let Some(req) = queue.dequeue_killable() {
        let _ = do_search(&mut *runtime, filename, &req.query);
        runtime.gc_collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::mpsc;
    use std::time::Duration;

    #[derive(Clone)]
    struct MockState {
        disabled: bool,
        has_script: bool,
        fail_dofile: bool,
        fail_main: bool,
        descriptor: LuaSdDescriptorTable,
        searches: Arc<Mutex<Vec<String>>>,
        search_tx: Option<mpsc::Sender<String>>,
        gc_count: Arc<AtomicUsize>,
        logs: Arc<Mutex<Vec<(SdLogLevel, String)>>>,
        libs_registered: Arc<AtomicBool>,
    }

    impl MockState {
        fn new() -> Self {
            Self {
                disabled: false,
                has_script: true,
                fail_dofile: false,
                fail_main: false,
                descriptor: LuaSdDescriptorTable {
                    title: Some("Jamendo Selections".to_string()),
                    short_description: Some("Free music".to_string()),
                    icon: Some("https://example.com/icon.png".to_string()),
                    url: Some("https://example.com".to_string()),
                    capabilities: vec!["search".to_string()],
                },
                searches: Arc::new(Mutex::new(Vec::new())),
                search_tx: None,
                gc_count: Arc::new(AtomicUsize::new(0)),
                logs: Arc::new(Mutex::new(Vec::new())),
                libs_registered: Arc::new(AtomicBool::new(false)),
            }
        }
    }

    impl LuaSdRuntime for MockState {
        fn is_lua_disabled(&self) -> bool {
            self.disabled
        }

        fn find_file(&self, subdir: &str, name: &str) -> Option<String> {
            if self.has_script && subdir == LUA_SD_SUBDIR && !name.is_empty() {
                Some(format!("/usr/share/vlc/lua/{subdir}/{name}.lua"))
            } else {
                None
            }
        }

        fn open_libs(&mut self) -> VlcResult<()> {
            Ok(())
        }

        fn register_vlc_libs(&mut self, namespace: &str, libs: &[&str]) -> VlcResult<()> {
            if namespace == LUA_VLC_NAMESPACE && libs == LUA_SD_LIBS {
                self.libs_registered.store(true, Ordering::SeqCst);
            }
            Ok(())
        }

        fn add_modules_path(&mut self, _filename: &str) -> VlcResult<()> {
            Ok(())
        }

        fn dofile(&mut self, filename: &str) -> VlcResult<()> {
            if self.fail_dofile {
                Err(VlcError::Generic(format!("syntax error in {filename}")))
            } else {
                Ok(())
            }
        }

        fn call_descriptor(&mut self) -> VlcResult<LuaSdDescriptorTable> {
            Ok(self.descriptor.clone())
        }

        fn call_main(&mut self) -> VlcResult<()> {
            if self.fail_main {
                Err(VlcError::Generic("main() failed".to_string()))
            } else {
                Ok(())
            }
        }

        fn call_search(&mut self, query: &str) -> VlcResult<()> {
            self.searches.lock().unwrap().push(query.to_string());
            if let Some(tx) = &self.search_tx {
                let _ = tx.send(query.to_string());
            }
            Ok(())
        }

        fn gc_collect(&mut self) {
            self.gc_count.fetch_add(1, Ordering::SeqCst);
        }

        fn clone_fresh_state(&self) -> VlcResult<Box<dyn LuaSdRuntime>> {
            Ok(Box::new(self.clone()))
        }

        fn log(&self, level: SdLogLevel, message: &str) {
            self.logs
                .lock()
                .unwrap()
                .push((level, message.to_string()));
        }
    }

    #[test]
    fn probe_sd_escapes_name_and_falls_back_when_no_title() {
        let mut rt = MockState::new();
        assert_eq!(
            config_string_escape("a'b\"c\\d"),
            "a\\'b\\\"c\\\\d"
        );

        let res = vlclua_probe_sd(&mut rt, "my'sd").unwrap();
        assert_eq!(
            res,
            ProbeOutcome::Added(SdProbeEntry {
                chain: "lua{sd='my\\'sd'}".to_string(),
                description: "Jamendo Selections".to_string(),
                category: ServicesDiscoveryCategory::Internet,
            })
        );

        rt.descriptor.title = None;
        let res_fallback = vlclua_probe_sd(&mut rt, "fallback_sd").unwrap();
        assert_eq!(
            res_fallback,
            ProbeOutcome::Added(SdProbeEntry {
                chain: "lua{sd='fallback_sd'}".to_string(),
                description: "fallback_sd".to_string(),
                category: ServicesDiscoveryCategory::Internet,
            })
        );

        rt.has_script = false;
        assert_eq!(
            vlclua_probe_sd(&mut rt, "missing").unwrap(),
            ProbeOutcome::Continue
        );
    }

    #[test]
    fn open_control_search_descriptor_and_close() {
        let mut rt = MockState::new();
        let (tx, rx) = mpsc::channel();
        rt.search_tx = Some(tx);
        let searches = Arc::clone(&rt.searches);
        let gc_count = Arc::clone(&rt.gc_count);
        let libs_registered = Arc::clone(&rt.libs_registered);

        let cfg = LuaSdConfig {
            name: "lua".to_string(),
            lua_sd_option: Some("jamendo".to_string()),
        };

        let sd = LuaSdService::open(&cfg, Box::new(rt)).expect("open should succeed");
        assert!(libs_registered.load(Ordering::SeqCst));
        assert_eq!(sd.description, "Jamendo Selections");
        assert_eq!(sd.filename, "/usr/share/vlc/lua/sd/jamendo.lua");

        let desc_resp = sd.control(ServicesDiscoveryCommand::Descriptor).unwrap();
        assert_eq!(
            desc_resp,
            ControlResponse::Descriptor(ServicesDiscoveryDescriptor {
                short_desc: Some("Free music".to_string()),
                icon_url: Some("https://example.com/icon.png".to_string()),
                url: Some("https://example.com".to_string()),
                capabilities: SD_CAP_SEARCH,
            })
        );

        let ack = sd
            .control(ServicesDiscoveryCommand::Search("ambient".to_string()))
            .unwrap();
        assert_eq!(ack, ControlResponse::Ack);

        let received = rx
            .recv_timeout(Duration::from_millis(500))
            .expect("worker thread should process queued search query");
        assert_eq!(received, "ambient");

        sd.close();
        assert_eq!(*searches.lock().unwrap(), vec!["ambient".to_string()]);
        assert!(gc_count.load(Ordering::SeqCst) >= 2);
    }

    #[test]
    fn fill_descriptor_warns_on_unknown_capability_and_rejects_disabled_lua() {
        let mut rt = MockState::new();
        rt.descriptor.capabilities = vec!["search".to_string(), "browse".to_string()];

        let desc = fill_descriptor(&rt, "/tmp/test.lua").unwrap();
        assert_eq!(desc.capabilities, SD_CAP_SEARCH);
        assert!(rt
            .logs
            .lock()
            .unwrap()
            .iter()
            .any(|(lvl, msg)| *lvl == SdLogLevel::Warn && msg.contains("browse")));

        rt.disabled = true;
        let err = LuaSdService::open(
            &LuaSdConfig {
                name: "jamendo".to_string(),
                lua_sd_option: None,
            },
            Box::new(rt),
        )
        .err()
        .expect("disabled lua must fail");
        assert!(matches!(err, VlcError::Generic(_)));
    }

    #[test]
    fn killable_queue_wakes_and_returns_none_on_kill() {
        let q = Arc::new(KillableQueue::new());
        q.enqueue(SdQuery {
            query: "first".to_string(),
        });
        assert_eq!(
            q.dequeue_killable(),
            Some(SdQuery {
                query: "first".to_string()
            })
        );
        q.kill();
        assert!(q.is_dead());
        assert_eq!(q.dequeue_killable(), None);
    }
}
