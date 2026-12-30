//! Pure-Rust port of `videolan/vlc` `modules/lua/extension_thread.c`
//! (with companion definitions from `modules/lua/extension.h`).
//!
//! Upstream provenance:
//! - Original file: `modules/lua/extension_thread.c` ("Extensions Manager, Threads manager (no Lua here)")
//! - Copyright (C) 2009-2010 VideoLAN and authors (Jean-Philippe André)
//! - Licensed under GPL-2.0-or-later / LGPL-2.1-or-later.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

/// 10-second period for the Lua extension watch timer (`WATCH_TIMER_PERIOD`).
pub const WATCH_TIMER_PERIOD: VlcTick = vlc_tick_from_sec(10);

/// Extension capability bitflags (`EXT_*` in `modules/lua/extension.h`).
pub const EXT_HAS_MENU: u32 = 1 << 0;
pub const EXT_TRIGGER_ONLY: u32 = 1 << 1;
pub const EXT_INPUT_LISTENER: u32 = 1 << 2;
pub const EXT_META_LISTENER: u32 = 1 << 3;
pub const EXT_PLAYING_LISTENER: u32 = 1 << 4;

/// Available extension thread commands (`command_type_e`).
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

/// Lua argument data type tags (`lua_datatype_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum LuaDatatype {
    End = 0,
    Num = 1,
    Text = 2,
}

/// Typed argument passed to `lua_ExecuteFunction`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum LuaArg {
    Num(i32),
    Text(String),
}

/// Minimal safe representation of `input_item_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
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

/// Minimal safe representation of `extension_widget_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionWidget {
    pub id: u64,
    pub text: String,
}

impl ExtensionWidget {
    pub fn new(id: u64, text: impl Into<String>) -> Self {
        Self {
            id,
            text: text.into(),
        }
    }
}

/// Payload associated with an extension command (`command_t::data`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandPayload {
    None,
    Widget(ExtensionWidget),
    Int(i32),
}

/// Command entry in the extension command queue (`struct command_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub kind: CommandType,
    pub payload: CommandPayload,
}

impl Command {
    pub fn new(kind: CommandType, payload: CommandPayload) -> Self {
        Self { kind, payload }
    }

    pub fn activate() -> Self {
        Self::new(CommandType::Activate, CommandPayload::None)
    }

    pub fn deactivate() -> Self {
        Self::new(CommandType::Deactivate, CommandPayload::None)
    }

    pub fn trigger_menu(menu_id: i32) -> Self {
        Self::new(CommandType::TriggerMenu, CommandPayload::Int(menu_id))
    }

    pub fn click(widget: ExtensionWidget) -> Self {
        Self::new(CommandType::Click, CommandPayload::Widget(widget))
    }

    pub fn close() -> Self {
        Self::new(CommandType::Close, CommandPayload::None)
    }

    pub fn set_input() -> Self {
        Self::new(CommandType::SetInput, CommandPayload::None)
    }

    pub fn update_meta() -> Self {
        Self::new(CommandType::UpdateMeta, CommandPayload::None)
    }

    pub fn playing_changed(status: i32) -> Self {
        Self::new(CommandType::PlayingChanged, CommandPayload::Int(status))
    }
}

/// Opaque identifier for a registered player listener (`struct vlc_player_listener_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PlayerListenerId(pub u64);

/// Opaque identifier for an active progress dialog (`vlc_dialog_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DialogId(pub u64);

/// Watch timer state (`vlc_timer_t`) that guards against stalled Lua calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WatchTimer {
    pub armed: bool,
    pub period: VlcTick,
    pub fire_once: bool,
}

impl WatchTimer {
    /// Mirrors `vlc_timer_schedule(timer, absolute, value, interval)`.
    pub fn schedule(&mut self, _absolute: bool, value: VlcTick, interval: VlcTick) {
        self.armed = value > 0;
        self.period = value;
        self.fire_once = interval == 0;
    }

    /// Mirrors `vlc_timer_disarm(timer)`.
    pub fn disarm(&mut self) {
        self.armed = false;
    }
}

/// Interrupt descriptor table (`vlclua_dtable_t`) used by `KillExtension`.
#[derive(Debug, Default)]
pub struct LuaFdTable {
    pub has_interrupt: bool,
    pub interrupted: AtomicBool,
}

impl LuaFdTable {
    pub fn new(has_interrupt: bool) -> Self {
        Self {
            has_interrupt,
            interrupted: AtomicBool::new(false),
        }
    }

    /// Mirrors `vlclua_fd_interrupt(&sys->dtable)`.
    pub fn interrupt(&self) {
        if self.has_interrupt {
            self.interrupted.store(true, Ordering::SeqCst);
        }
    }

    pub fn is_interrupted(&self) -> bool {
        self.interrupted.load(Ordering::SeqCst)
    }
}

/// Callback type invoked when the player's current media item changes.
pub type CurrentMediaChangedFn =
    Arc<dyn Fn(&Player, Option<Arc<InputItem>>) + Send + Sync>;

/// Player abstraction providing `vlc_player_Lock`, `AddListener`, `RemoveListener`, `Unlock`.
#[derive(Default)]
pub struct Player {
    inner: Mutex<PlayerInner>,
}

#[derive(Default)]
struct PlayerInner {
    next_listener_id: u64,
    listeners: Vec<(PlayerListenerId, CurrentMediaChangedFn)>,
    fail_add_listener: bool,
}

impl Player {
    pub fn new() -> Self {
        Self::default()
    }

    /// Configures whether `add_listener` should simulate failure (returning `None`).
    pub fn set_fail_add_listener(&self, fail: bool) {
        let mut inner = self.inner.lock().expect("player lock poisoned");
        inner.fail_add_listener = fail;
    }

    /// Mirrors `vlc_player_AddListener`.
    pub fn add_listener(&self, cb: CurrentMediaChangedFn) -> Option<PlayerListenerId> {
        let mut inner = self.inner.lock().expect("player lock poisoned");
        if inner.fail_add_listener {
            return None;
        }
        inner.next_listener_id += 1;
        let id = PlayerListenerId(inner.next_listener_id);
        inner.listeners.push((id, cb));
        Some(id)
    }

    /// Mirrors `vlc_player_RemoveListener`.
    pub fn remove_listener(&self, id: PlayerListenerId) -> bool {
        let mut inner = self.inner.lock().expect("player lock poisoned");
        let before = inner.listeners.len();
        inner.listeners.retain(|(entry_id, _)| *entry_id != id);
        inner.listeners.len() != before
    }

    pub fn listener_count(&self) -> usize {
        let inner = self.inner.lock().expect("player lock poisoned");
        inner.listeners.len()
    }

    /// Dispatches `on_current_media_changed` to all registered listeners.
    pub fn notify_current_media_changed(&self, new_media: Option<Arc<InputItem>>) {
        let callbacks: Vec<CurrentMediaChangedFn> = {
            let inner = self.inner.lock().expect("player lock poisoned");
            inner.listeners.iter().map(|(_, cb)| Arc::clone(cb)).collect()
        };
        for cb in callbacks {
            cb(self, new_media.clone());
        }
    }
}

/// Host callbacks implemented by the Lua extension backend (`extension.c` / dialogs).
pub trait ExtensionHost: Send + Sync {
    /// Mirrors `lua_ExecuteFunction(p_mgr, p_ext, psz_function, ...)`.
    /// Returns `Ok(())` on `>= 0`, or `Err` on `< 0`.
    fn execute_function(
        &self,
        mgr: &ExtensionsManager,
        ext: &Extension,
        function: &str,
        args: &[LuaArg],
    ) -> VlcResult<()>;

    /// Mirrors `lua_ExtensionDeactivate(p_mgr, p_ext)`.
    fn extension_deactivate(&self, mgr: &ExtensionsManager, ext: &Extension) -> VlcResult<()>;

    /// Mirrors `lua_ExtensionWidgetClick(p_mgr, p_ext, p_widget)`.
    fn extension_widget_click(
        &self,
        mgr: &ExtensionsManager,
        ext: &Extension,
        widget: &ExtensionWidget,
    ) -> VlcResult<()>;

    /// Mirrors `lua_ExtensionTriggerMenu(p_mgr, p_ext, id)`.
    fn extension_trigger_menu(
        &self,
        mgr: &ExtensionsManager,
        ext: &Extension,
        menu_id: i32,
    ) -> VlcResult<()>;

    /// Mirrors `vlc_dialog_release(p_mgr, p_progress_id)`.
    fn dialog_release(&self, _mgr: &ExtensionsManager, _dialog_id: DialogId) {}

    /// Mirrors `vlc_debug` / `msg_Dbg` / `vlc_warning` / `msg_Err`.
    fn log(&self, _level: LogLevel, _message: &str) {}
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Warning,
    Error,
}

/// Default no-op host implementation for standalone use.
#[derive(Debug, Default)]
pub struct NoopExtensionHost;

impl ExtensionHost for NoopExtensionHost {
    fn execute_function(
        &self,
        _mgr: &ExtensionsManager,
        _ext: &Extension,
        _function: &str,
        _args: &[LuaArg],
    ) -> VlcResult<()> {
        Ok(())
    }

    fn extension_deactivate(&self, _mgr: &ExtensionsManager, _ext: &Extension) -> VlcResult<()> {
        Ok(())
    }

    fn extension_widget_click(
        &self,
        _mgr: &ExtensionsManager,
        _ext: &Extension,
        _widget: &ExtensionWidget,
    ) -> VlcResult<()> {
        Ok(())
    }

    fn extension_trigger_menu(
        &self,
        _mgr: &ExtensionsManager,
        _ext: &Extension,
        _menu_id: i32,
    ) -> VlcResult<()> {
        Ok(())
    }
}

/// Parent extensions manager (`extensions_manager_t`).
pub struct ExtensionsManager {
    pub player: Arc<Player>,
    pub host: Arc<dyn ExtensionHost>,
}

impl ExtensionsManager {
    pub fn new(player: Arc<Player>, host: Arc<dyn ExtensionHost>) -> Self {
        Self { player, host }
    }
}

/// State protected by `command_lock`.
#[derive(Debug, Default)]
pub struct CommandState {
    pub commands: VecDeque<Command>,
    pub player_listener: Option<PlayerListenerId>,
    pub progress_id: Option<DialogId>,
    pub timer: WatchTimer,
    pub exiting: bool,
    pub activated: bool,
    pub activating: bool,
    pub deactivating: bool,
}

/// State protected by `running_lock` (lock order: always acquire `running_lock`
/// before `command_lock` if both are held simultaneously).
#[derive(Debug, Default)]
pub struct RunningState {
    pub current_item: Option<Arc<InputItem>>,
}

/// Thread sys wrapper (`struct thread_sys_t`).
pub struct ThreadSys {
    pub mgr: Arc<ExtensionsManager>,
    pub ext: Arc<Extension>,
}

/// Runtime state of a Lua extension (`struct lua_extension` + `extension_t`).
pub struct Extension {
    pub name: String,
    pub title: String,
    pub capabilities: u32,
    pub dtable: LuaFdTable,
    pub mgr: Arc<ExtensionsManager>,
    pub command_lock: Mutex<CommandState>,
    pub running_lock: Mutex<RunningState>,
    pub wait: Condvar,
    thread_handle: Mutex<Option<JoinHandle<()>>>,
    thread_running: AtomicBool,
    next_dialog_id: AtomicU64,
}

impl Extension {
    pub fn new(
        name: impl Into<String>,
        title: impl Into<String>,
        capabilities: u32,
        has_interrupt: bool,
        mgr: Arc<ExtensionsManager>,
    ) -> Arc<Self> {
        Arc::new(Self {
            name: name.into(),
            title: title.into(),
            capabilities,
            dtable: LuaFdTable::new(has_interrupt),
            mgr,
            command_lock: Mutex::new(CommandState::default()),
            running_lock: Mutex::new(RunningState::default()),
            wait: Condvar::new(),
            thread_handle: Mutex::new(None),
            thread_running: AtomicBool::new(false),
            next_dialog_id: AtomicU64::new(1),
        })
    }

    pub fn is_thread_running(&self) -> bool {
        self.thread_running.load(Ordering::SeqCst)
    }

    /// Sets an active progress dialog id (used to test/model stuck extensions).
    pub fn set_progress_dialog(&self, id: Option<DialogId>) {
        let mut cmd = self.command_lock.lock().expect("command_lock poisoned");
        cmd.progress_id = id;
    }

    /// Allocates and attaches a fresh progress dialog id.
    pub fn open_progress_dialog(&self) -> DialogId {
        let id = DialogId(self.next_dialog_id.fetch_add(1, Ordering::SeqCst));
        self.set_progress_dialog(Some(id));
        id
    }

    /// Joins the background extension worker thread if one was spawned.
    pub fn join_thread(&self) {
        let handle = self
            .thread_handle
            .lock()
            .expect("thread_handle lock poisoned")
            .take();
        if let Some(h) = handle {
            let _ = h.join();
        }
        self.thread_running.store(false, Ordering::SeqCst);
    }

    /// Requests exit and joins the worker thread cleanly.
    pub fn shutdown(&self) {
        {
            let mut cmd = self.command_lock.lock().expect("command_lock poisoned");
            cmd.exiting = true;
            self.wait.notify_all();
        }
        self.join_thread();
    }
}

/// Player listener callback (`OnCurrentMediaChanged`).
pub fn on_current_media_changed(ext: &Arc<Extension>, new_media: Option<Arc<InputItem>>) {
    let running = ext.running_lock.lock().expect("running_lock poisoned");
    let _old = {
        let mut guard = running;
        let prev = guard.current_item.take();
        guard.current_item = new_media;
        // Tell the script the input changed while holding running_lock,
        // matching the upstream lock ordering (running_lock -> command_lock).
        if (ext.capabilities & EXT_INPUT_LISTENER) != 0 {
            let _ = push_command_unique(ext, Command::set_input());
        }
        prev
    };
}

/// Activate an extension (`Activate` in `modules/lua/extension_thread.c`).
pub fn activate(ext: &Arc<Extension>) -> VlcResult<()> {
    let mgr = Arc::clone(&ext.mgr);

    {
        let mut state = ext.command_lock.lock().expect("command_lock poisoned");
        if state.activating {
            return Ok(());
        }
        if !state.activated {
            assert!(
                state.commands.is_empty(),
                "extension command queue must be empty before activation"
            );
            state.commands.push_back(Command::activate());
            if ext.is_thread_running() {
                mgr.host.log(
                    LogLevel::Debug,
                    &format!("Reactivating extension {}", ext.title),
                );
                ext.wait.notify_one();
            }
            state.activating = true;
        }
    }

    if !ext.is_thread_running() {
        mgr.host.log(
            LogLevel::Debug,
            &format!("Activating extension '{}'", ext.title),
        );
        {
            let mut state = ext.command_lock.lock().expect("command_lock poisoned");
            state.exiting = false;
        }

        let thread_ext = Arc::clone(ext);
        let spawn_res = thread::Builder::new()
            .name("vlc-lua-ext".to_string())
            .spawn(move || {
                run_extension_loop(&thread_ext);
            });

        match spawn_res {
            Ok(handle) => {
                *ext.thread_handle
                    .lock()
                    .expect("thread_handle lock poisoned") = Some(handle);
                ext.thread_running.store(true, Ordering::SeqCst);
            }
            Err(_) => {
                let mut state = ext.command_lock.lock().expect("command_lock poisoned");
                state.exiting = true;
                return Err(VlcError::NoMem);
            }
        }
    }

    // Setup the listeners on the player object.
    let weak_ext = Arc::downgrade(ext);
    let listener = mgr.player.add_listener(Arc::new(move |_player, new_media| {
        if let Some(strong_ext) = weak_ext.upgrade() {
            on_current_media_changed(&strong_ext, new_media);
        }
    }));

    if let Some(id) = listener {
        let mut state = ext.command_lock.lock().expect("command_lock poisoned");
        state.player_listener = Some(id);
        Ok(())
    } else {
        // Error listener path: ask thread to exit and join it.
        {
            let mut state = ext.command_lock.lock().expect("command_lock poisoned");
            state.exiting = true;
            ext.wait.notify_one();
        }
        ext.join_thread();
        Err(VlcError::NoMem)
    }
}

/// Frees all queued commands (`FreeCommands`). Returns the number of freed commands.
pub fn free_commands(queue: &mut VecDeque<Command>) -> usize {
    let count = queue.len();
    queue.clear();
    count
}

/// Queues `CMD_DEACTIVATE` while `command_lock` is already held (`QueueDeactivateCommand`).
pub fn queue_deactivate_command_locked(ext: &Extension, state: &mut CommandState) -> bool {
    // Free any commands after the current head command (matches FreeCommands(sys->command->next)).
    if state.commands.len() > 1 {
        state.commands.truncate(1);
    }
    state.commands.push_back(Command::deactivate());
    state.deactivating = true;
    state.activating = false;
    ext.wait.notify_one();

    // A second deactivation can be queued before the first one runs.
    if let Some(listener_id) = state.player_listener.take() {
        ext.mgr.player.remove_listener(listener_id);
    }

    true
}

/// Acquires `command_lock` and queues a deactivation command.
pub fn queue_deactivate_command(ext: &Extension) -> bool {
    let mut state = ext.command_lock.lock().expect("command_lock poisoned");
    queue_deactivate_command_locked(ext, &mut state)
}

/// Deactivate this extension: pushes immediate command and drops queued (`Deactivate`).
pub fn deactivate(mgr: &ExtensionsManager, ext: &Extension) -> VlcResult<()> {
    let mut state = ext.command_lock.lock().expect("command_lock poisoned");

    if !state.activated && !state.activating {
        return Ok(());
    }

    if state.exiting {
        return Err(VlcError::Generic("extension is already exiting".to_string()));
    }

    if let Some(progress_id) = state.progress_id.take() {
        // Extension is stuck, kill it now.
        mgr.host.dialog_release(mgr, progress_id);
        kill_extension_locked(ext, &mut state);
        return Ok(());
    }

    if queue_deactivate_command_locked(ext, &mut state) {
        Ok(())
    } else {
        Err(VlcError::NoMem)
    }
}

/// Kills the extension immediately while `command_lock` is held (`KillExtension`).
pub fn kill_extension_locked(ext: &Extension, state: &mut CommandState) {
    ext.mgr.host.log(LogLevel::Debug, "Killing extension now");
    ext.dtable.interrupt();
    state.activated = false;
    state.exiting = true;
    ext.wait.notify_one();
}

/// Acquires `command_lock` and kills the extension.
pub fn kill_extension(ext: &Extension) {
    let mut state = ext.command_lock.lock().expect("command_lock poisoned");
    kill_extension_locked(ext, &mut state);
}

/// Pushes a command to the queue (`PushCommand__`).
pub fn push_command_inner(ext: &Extension, unique: bool, cmd: Command) -> VlcResult<()> {
    let mut state = ext.command_lock.lock().expect("command_lock poisoned");

    let should_skip = unique
        && state
            .commands
            .iter()
            .any(|existing| existing.kind == cmd.kind && existing.payload == cmd.payload);

    if !should_skip {
        state.commands.push_back(cmd);
    }

    ext.wait.notify_one();
    Ok(())
}

/// Pushes a non-unique command (`PushCommand`).
pub fn push_command(ext: &Extension, cmd: Command) -> VlcResult<()> {
    push_command_inner(ext, false, cmd)
}

/// Pushes a unique command (`PushCommandUnique`), skipping duplicates with identical payload.
pub fn push_command_unique(ext: &Extension, cmd: Command) -> VlcResult<()> {
    push_command_inner(ext, true, cmd)
}

/// Executes a single popped command with `command_lock` released.
fn dispatch_command(ext: &Extension, cmd: Command) {
    let mgr = &ext.mgr;

    let _running = ext.running_lock.lock().expect("running_lock poisoned");
    match cmd.kind {
        CommandType::Activate => {
            if mgr
                .host
                .execute_function(mgr, ext, "activate", &[])
                .is_err()
            {
                mgr.host
                    .log(LogLevel::Error, "Could not activate extension!");
                let mut state = ext.command_lock.lock().expect("command_lock poisoned");
                queue_deactivate_command_locked(ext, &mut state);
            } else {
                let mut state = ext.command_lock.lock().expect("command_lock poisoned");
                state.activated = true;
                state.activating = false;
            }
        }
        CommandType::Deactivate => {
            mgr.host.log(
                LogLevel::Debug,
                &format!("Deactivating '{}'", ext.title),
            );
            if mgr.host.extension_deactivate(mgr, ext).is_err() {
                mgr.host.log(
                    LogLevel::Warning,
                    &format!("Extension '{}' did not deactivate properly", ext.title),
                );
            }
            let mut state = ext.command_lock.lock().expect("command_lock poisoned");
            state.activated = false;
            state.deactivating = false;
        }
        CommandType::Close => {
            let _ = mgr.host.execute_function(mgr, ext, "close", &[]);
        }
        CommandType::Click => {
            if let CommandPayload::Widget(ref widget) = cmd.payload {
                mgr.host.log(
                    LogLevel::Debug,
                    &format!("Clicking '{}': '{}'", ext.name, widget.text),
                );
                if mgr.host.extension_widget_click(mgr, ext, widget).is_err() {
                    mgr.host.log(LogLevel::Debug, "Could not translate click");
                }
            }
        }
        CommandType::TriggerMenu => {
            if let CommandPayload::Int(id) = cmd.payload {
                mgr.host.log(
                    LogLevel::Debug,
                    &format!("Trigger menu {} of '{}'", id, ext.name),
                );
                let _ = mgr.host.extension_trigger_menu(mgr, ext, id);
            }
        }
        CommandType::SetInput => {
            let _ = mgr.host.execute_function(mgr, ext, "input_changed", &[]);
        }
        CommandType::UpdateMeta => {
            let _ = mgr.host.execute_function(mgr, ext, "meta_changed", &[]);
        }
        CommandType::PlayingChanged => {
            if let CommandPayload::Int(status) = cmd.payload {
                let _ = mgr.host.execute_function(
                    mgr,
                    ext,
                    "playing_changed",
                    &[LuaArg::Num(status)],
                );
            }
        }
    }
}

/// Processes a single queued command synchronously if one is ready (non-blocking).
/// Returns `true` if a command was processed, `false` if the queue was empty or exiting.
pub fn step_one_command(ext: &Extension) -> bool {
    let cmd = {
        let mut state = ext.command_lock.lock().expect("command_lock poisoned");
        let should_continue = !state.exiting
            || matches!(
                state.commands.front(),
                Some(c) if c.kind == CommandType::Deactivate
            );
        if !should_continue {
            return false;
        }
        let Some(cmd) = state.commands.pop_front() else {
            return false;
        };
        state.timer.schedule(false, WATCH_TIMER_PERIOD, 0);
        cmd
    };

    dispatch_command(ext, cmd);

    let mut state = ext.command_lock.lock().expect("command_lock poisoned");
    if let Some(progress_id) = state.progress_id.take() {
        ext.mgr.host.dialog_release(&ext.mgr, progress_id);
    }
    state.timer.disarm();
    true
}

/// Worker thread loop (`Run` in `modules/lua/extension_thread.c`).
pub fn run_extension_loop(ext: &Extension) {
    let mut state = ext.command_lock.lock().expect("command_lock poisoned");

    while !state.exiting
        || matches!(
            state.commands.front(),
            Some(c) if c.kind == CommandType::Deactivate
        )
    {
        let Some(cmd) = state.commands.pop_front() else {
            state = ext.wait.wait(state).expect("command_lock poisoned");
            continue;
        };

        // Arm watch timer for the command execution.
        state.timer.schedule(false, WATCH_TIMER_PERIOD, 0);
        drop(state);

        dispatch_command(ext, cmd);

        state = ext.command_lock.lock().expect("command_lock poisoned");
        if let Some(progress_id) = state.progress_id.take() {
            ext.mgr.host.dialog_release(&ext.mgr, progress_id);
        }
        state.timer.disarm();
    }

    drop(state);
    ext.mgr.host.log(
        LogLevel::Debug,
        &format!("Extension thread end: '{}'", ext.title),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    struct RecordingHost {
        events: Mutex<Vec<String>>,
        fail_activate: AtomicBool,
        released_dialogs: Mutex<Vec<DialogId>>,
        done_signal: Condvar,
    }

    impl RecordingHost {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                events: Mutex::new(Vec::new()),
                fail_activate: AtomicBool::new(false),
                released_dialogs: Mutex::new(Vec::new()),
                done_signal: Condvar::new(),
            })
        }

        fn push_event(&self, event: String) {
            let mut events = self.events.lock().unwrap();
            events.push(event);
            self.done_signal.notify_all();
        }

        fn wait_for_event(&self, target: &str) -> bool {
            let guard = self.events.lock().unwrap();
            let (guard, timeout) = self
                .done_signal
                .wait_timeout_while(guard, Duration::from_millis(500), |ev| {
                    !ev.iter().any(|e| e == target)
                })
                .unwrap();
            !timeout.timed_out() && guard.iter().any(|e| e == target)
        }
    }

    impl ExtensionHost for RecordingHost {
        fn execute_function(
            &self,
            _mgr: &ExtensionsManager,
            _ext: &Extension,
            function: &str,
            args: &[LuaArg],
        ) -> VlcResult<()> {
            if function == "activate" && self.fail_activate.load(Ordering::SeqCst) {
                self.push_event("activate:err".to_string());
                return Err(VlcError::Generic("activate failed".to_string()));
            }
            if args.is_empty() {
                self.push_event(format!("fn:{function}"));
            } else {
                self.push_event(format!("fn:{function}:{args:?}"));
            }
            Ok(())
        }

        fn extension_deactivate(
            &self,
            _mgr: &ExtensionsManager,
            _ext: &Extension,
        ) -> VlcResult<()> {
            self.push_event("deactivate".to_string());
            Ok(())
        }

        fn extension_widget_click(
            &self,
            _mgr: &ExtensionsManager,
            _ext: &Extension,
            widget: &ExtensionWidget,
        ) -> VlcResult<()> {
            self.push_event(format!("click:{}", widget.text));
            Ok(())
        }

        fn extension_trigger_menu(
            &self,
            _mgr: &ExtensionsManager,
            _ext: &Extension,
            menu_id: i32,
        ) -> VlcResult<()> {
            self.push_event(format!("menu:{menu_id}"));
            Ok(())
        }

        fn dialog_release(&self, _mgr: &ExtensionsManager, dialog_id: DialogId) {
            self.released_dialogs.lock().unwrap().push(dialog_id);
        }
    }

    fn make_ext(
        capabilities: u32,
        has_interrupt: bool,
    ) -> (Arc<Player>, Arc<RecordingHost>, Arc<ExtensionsManager>, Arc<Extension>) {
        let player = Arc::new(Player::new());
        let host = RecordingHost::new();
        let mgr = Arc::new(ExtensionsManager::new(
            Arc::clone(&player),
            Arc::clone(&host) as Arc<dyn ExtensionHost>,
        ));
        let ext = Extension::new(
            "test_ext",
            "Test Extension",
            capabilities,
            has_interrupt,
            Arc::clone(&mgr),
        );
        (player, host, mgr, ext)
    }

    #[test]
    fn constants_and_command_deduplication() {
        assert_eq!(WATCH_TIMER_PERIOD, 10_000_000);
        assert_eq!(
            EXT_HAS_MENU
                | EXT_TRIGGER_ONLY
                | EXT_INPUT_LISTENER
                | EXT_META_LISTENER
                | EXT_PLAYING_LISTENER,
            0b11111
        );

        let (_player, _host, _mgr, ext) = make_ext(EXT_INPUT_LISTENER, true);
        push_command_unique(&ext, Command::set_input()).unwrap();
        push_command_unique(&ext, Command::set_input()).unwrap();
        push_command_unique(&ext, Command::trigger_menu(10)).unwrap();
        push_command_unique(&ext, Command::trigger_menu(10)).unwrap();
        push_command_unique(&ext, Command::trigger_menu(11)).unwrap();
        push_command(&ext, Command::set_input()).unwrap();

        let mut state = ext.command_lock.lock().unwrap();
        assert_eq!(state.commands.len(), 4);
        assert_eq!(free_commands(&mut state.commands), 4);
        assert!(state.commands.is_empty());
    }

    #[test]
    fn on_current_media_changed_updates_item_and_queues_input() {
        let (_player, _host, _mgr, ext_with_listener) = make_ext(EXT_INPUT_LISTENER, false);
        let item1 = Arc::new(InputItem::new(1, "file:///a.mp4", "A"));
        let item2 = Arc::new(InputItem::new(2, "file:///b.mp4", "B"));

        on_current_media_changed(&ext_with_listener, Some(Arc::clone(&item1)));
        on_current_media_changed(&ext_with_listener, Some(Arc::clone(&item2)));

        {
            let running = ext_with_listener.running_lock.lock().unwrap();
            assert_eq!(running.current_item.as_ref().map(|i| i.id), Some(2));
        }
        {
            let cmd = ext_with_listener.command_lock.lock().unwrap();
            // Duplicate CMD_SET_INPUT was coalesced by PushCommandUnique.
            assert_eq!(cmd.commands.len(), 1);
            assert_eq!(cmd.commands[0].kind, CommandType::SetInput);
        }

        let (_p2, _h2, _m2, ext_no_listener) = make_ext(0, false);
        on_current_media_changed(&ext_no_listener, Some(item1));
        assert!(ext_no_listener.command_lock.lock().unwrap().commands.is_empty());
    }

    #[test]
    fn activate_run_and_deactivate_lifecycle() {
        let (player, host, mgr, ext) = make_ext(EXT_INPUT_LISTENER | EXT_HAS_MENU, true);

        activate(&ext).unwrap();
        assert!(host.wait_for_event("fn:activate"));
        assert_eq!(player.listener_count(), 1);

        push_command(&ext, Command::click(ExtensionWidget::new(7, "Apply"))).unwrap();
        push_command(&ext, Command::trigger_menu(42)).unwrap();
        push_command(&ext, Command::playing_changed(1)).unwrap();
        assert!(host.wait_for_event("fn:playing_changed:[Num(1)]"));

        deactivate(&mgr, &ext).unwrap();
        assert!(host.wait_for_event("deactivate"));
        assert_eq!(player.listener_count(), 0);

        ext.shutdown();

        let events = host.events.lock().unwrap().clone();
        assert_eq!(
            events,
            vec![
                "fn:activate",
                "click:Apply",
                "menu:42",
                "fn:playing_changed:[Num(1)]",
                "deactivate",
            ]
        );
        let state = ext.command_lock.lock().unwrap();
        assert!(!state.activated);
        assert!(!state.deactivating);
        assert!(!state.timer.armed);
    }

    #[test]
    fn stuck_extension_with_progress_dialog_is_killed_on_deactivate() {
        let (_player, host, mgr, ext) = make_ext(0, true);
        {
            let mut state = ext.command_lock.lock().unwrap();
            state.activated = true;
        }
        let dlg = ext.open_progress_dialog();

        deactivate(&mgr, &ext).unwrap();

        assert!(ext.dtable.is_interrupted());
        assert_eq!(*host.released_dialogs.lock().unwrap(), vec![dlg]);

        let state = ext.command_lock.lock().unwrap();
        assert!(!state.activated);
        assert!(state.exiting);
        drop(state);

        // Subsequent deactivate while exiting returns Generic error (VLC_EGENERIC).
        {
            let mut state = ext.command_lock.lock().unwrap();
            state.activated = true;
        }
        let err = deactivate(&mgr, &ext).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
    }

    #[test]
    fn failed_activate_queues_deactivate_and_listener_failure_cleans_up() {
        let (player, host, _mgr, ext) = make_ext(0, false);
        host.fail_activate.store(true, Ordering::SeqCst);

        // Synchronous step test for failed activate -> auto-queued deactivate.
        {
            let mut state = ext.command_lock.lock().unwrap();
            state.activating = true;
            state.commands.push_back(Command::activate());
        }
        assert!(step_one_command(&ext));
        assert!(step_one_command(&ext));
        assert!(!step_one_command(&ext));

        let events = host.events.lock().unwrap().clone();
        assert_eq!(events, vec!["activate:err", "deactivate"]);

        // Listener registration failure during activate() returns NoMem and joins thread.
        let (_p2, _h2, _m2, ext2) = make_ext(0, false);
        player.set_fail_add_listener(true);
        // Use a dedicated player on ext2 that fails listener add.
        ext2.mgr.player.set_fail_add_listener(true);
        let res = activate(&ext2);
        assert_eq!(res, Err(VlcError::NoMem));
        assert!(!ext2.is_thread_running());
    }
}
