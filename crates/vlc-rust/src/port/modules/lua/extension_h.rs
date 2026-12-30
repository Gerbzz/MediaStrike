//! Pure-Rust port of `videolan/vlc` `modules/lua/extension.h`
//! (Lua Extensions: metadata, capabilities, command queue, and lifecycle state).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/lua/extension.h`
//! - Copyright (C) 2009-2010 VideoLAN and authors (Jean-Philippe André)
//! - License: GPL-2.0-or-later (compatible with MediaStrike VLC pure-Rust port;
//!   see upstream `modules/lua/extension.h` and `include/vlc_extensions.h`
//!   under GPL-2.0-or-later / LGPL-2.1-or-later).

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::Duration;

use crate::prelude::{VlcError, VlcResult, VlcTick, vlc_tick_from_sec};

/// 10s period for the Lua extension watch timer (`WATCH_TIMER_PERIOD`).
pub const WATCH_TIMER_PERIOD: VlcTick = vlc_tick_from_sec(10);

/// Maximum number of opaque arguments carried by a legacy C `command_t`.
pub const COMMAND_MAX_DATA: usize = 10;

/// Extension capability flag: hook `menu` (`EXT_HAS_MENU`).
pub const EXT_HAS_MENU: u32 = 1 << 0;
/// Extension capability flag: hook `trigger`, not activable (`EXT_TRIGGER_ONLY`).
pub const EXT_TRIGGER_ONLY: u32 = 1 << 1;
/// Extension capability flag: hook `input_changed` (`EXT_INPUT_LISTENER`).
pub const EXT_INPUT_LISTENER: u32 = 1 << 2;
/// Extension capability flag: hook `meta_changed` (`EXT_META_LISTENER`).
pub const EXT_META_LISTENER: u32 = 1 << 3;
/// Extension capability flag: hook `status_changed` (`EXT_PLAYING_LISTENER`).
pub const EXT_PLAYING_LISTENER: u32 = 1 << 4;

/// Bitmask wrapper for Lua extension capabilities (`i_capabilities`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ExtensionCapabilities(pub u32);

impl ExtensionCapabilities {
    /// Empty capability set.
    pub const EMPTY: Self = Self(0);

    /// Creates a capability bitmask from raw flags.
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    /// Returns the underlying raw bitmask.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Inserts the specified capability bits.
    pub fn insert(&mut self, flags: u32) {
        self.0 |= flags;
    }

    /// Returns `true` if all bits in `flags` are set.
    pub const fn contains(self, flags: u32) -> bool {
        (self.0 & flags) == flags
    }

    /// Hook: `menu` (`EXT_HAS_MENU`).
    pub const fn has_menu(self) -> bool {
        self.contains(EXT_HAS_MENU)
    }

    /// Hook: `trigger`, not activable (`EXT_TRIGGER_ONLY`).
    pub const fn is_trigger_only(self) -> bool {
        self.contains(EXT_TRIGGER_ONLY)
    }

    /// Hook: `input_changed` (`EXT_INPUT_LISTENER`).
    pub const fn has_input_listener(self) -> bool {
        self.contains(EXT_INPUT_LISTENER)
    }

    /// Hook: `meta_changed` (`EXT_META_LISTENER`).
    pub const fn has_meta_listener(self) -> bool {
        self.contains(EXT_META_LISTENER)
    }

    /// Hook: `status_changed` (`EXT_PLAYING_LISTENER`).
    pub const fn has_playing_listener(self) -> bool {
        self.contains(EXT_PLAYING_LISTENER)
    }

    /// Parses a VLC Lua extension capability string into its corresponding flag.
    pub fn from_capability_name(name: &str) -> Option<u32> {
        match name {
            "menu" => Some(EXT_HAS_MENU),
            "trigger" => Some(EXT_TRIGGER_ONLY),
            "input-listener" => Some(EXT_INPUT_LISTENER),
            "meta-listener" => Some(EXT_META_LISTENER),
            "playing-listener" => Some(EXT_PLAYING_LISTENER),
            _ => None,
        }
    }

    /// Collects the canonical capability names enabled in this mask.
    pub fn to_capability_names(self) -> Vec<&'static str> {
        let mut names = Vec::new();
        if self.has_menu() {
            names.push("menu");
        }
        if self.is_trigger_only() {
            names.push("trigger");
        }
        if self.has_input_listener() {
            names.push("input-listener");
        }
        if self.has_meta_listener() {
            names.push("meta-listener");
        }
        if self.has_playing_listener() {
            names.push("playing-listener");
        }
        names
    }
}

/// List of available extension thread commands (`command_type_e`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CommandType {
    /// Activate extension (`CMD_ACTIVATE = 1`).
    Activate = 1,
    /// Deactivate extension (`CMD_DEACTIVATE = 2`).
    Deactivate = 2,
    /// Trigger a menu item by ID (`CMD_TRIGGERMENU = 3`, Arg1 = menu ID).
    TriggerMenu = 3,
    /// Click a dialog widget (`CMD_CLICK = 4`, Arg1 = widget reference).
    Click = 4,
    /// Close extension dialog (`CMD_CLOSE = 5`).
    Close = 5,
    /// Signal current input changed (`CMD_SET_INPUT = 6`).
    SetInput = 6,
    /// Signal current input item metadata changed (`CMD_UPDATE_META = 7`).
    UpdateMeta = 7,
    /// Signal playback status changed (`CMD_PLAYING_CHANGED = 8`, Arg1 = status).
    PlayingChanged = 8,
}

impl TryFrom<u32> for CommandType {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Activate),
            2 => Ok(Self::Deactivate),
            3 => Ok(Self::TriggerMenu),
            4 => Ok(Self::Click),
            5 => Ok(Self::Close),
            6 => Ok(Self::SetInput),
            7 => Ok(Self::UpdateMeta),
            8 => Ok(Self::PlayingChanged),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown Lua extension command type: {value}"
            ))),
        }
    }
}

/// Lua function argument data types (`lua_datatype_e`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LuaDatatype {
    /// Sentinel terminating variadic argument lists (`LUA_END = 0`).
    #[default]
    End = 0,
    /// Numeric argument (`LUA_NUM = 1`).
    Num = 1,
    /// String argument (`LUA_TEXT = 2`).
    Text = 2,
}

impl TryFrom<u32> for LuaDatatype {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::End),
            1 => Ok(Self::Num),
            2 => Ok(Self::Text),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown Lua datatype: {value}"
            ))),
        }
    }
}

/// Safe typed argument passed to `lua_execute_function`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum LuaArg {
    /// Integer/numeric value (`LUA_NUM`).
    Num(i32),
    /// UTF-8 text string (`LUA_TEXT`).
    Text(String),
}

impl LuaArg {
    /// Returns the corresponding `LuaDatatype` discriminant.
    pub const fn datatype(&self) -> LuaDatatype {
        match self {
            Self::Num(_) => LuaDatatype::Num,
            Self::Text(_) => LuaDatatype::Text,
        }
    }
}

/// Safe typed payload associated with an `ExtensionCommand`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum CommandPayload {
    /// No argument.
    #[default]
    None,
    /// Menu item identifier for `CommandType::TriggerMenu`.
    MenuId(i32),
    /// Widget handle/identifier for `CommandType::Click`.
    WidgetId(u64),
    /// Player playing status for `CommandType::PlayingChanged`.
    PlayingStatus(i32),
}

/// Command entry in the Lua extension execution queue (`struct command_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ExtensionCommand {
    /// Command kind (`i_command`).
    pub command: CommandType,
    /// Typed payload replacing raw `void *data[10]`.
    pub payload: CommandPayload,
}

impl ExtensionCommand {
    /// Creates a new command with an explicit payload.
    pub const fn new(command: CommandType, payload: CommandPayload) -> Self {
        Self { command, payload }
    }

    /// Creates a `CMD_ACTIVATE` command.
    pub const fn activate() -> Self {
        Self::new(CommandType::Activate, CommandPayload::None)
    }

    /// Creates a `CMD_DEACTIVATE` command.
    pub const fn deactivate() -> Self {
        Self::new(CommandType::Deactivate, CommandPayload::None)
    }

    /// Creates a `CMD_TRIGGERMENU` command.
    pub const fn trigger_menu(id: i32) -> Self {
        Self::new(CommandType::TriggerMenu, CommandPayload::MenuId(id))
    }

    /// Creates a `CMD_CLICK` command.
    pub const fn click(widget_id: u64) -> Self {
        Self::new(CommandType::Click, CommandPayload::WidgetId(widget_id))
    }

    /// Creates a `CMD_CLOSE` command.
    pub const fn close() -> Self {
        Self::new(CommandType::Close, CommandPayload::None)
    }

    /// Creates a `CMD_SET_INPUT` command.
    pub const fn set_input() -> Self {
        Self::new(CommandType::SetInput, CommandPayload::None)
    }

    /// Creates a `CMD_UPDATE_META` command.
    pub const fn update_meta() -> Self {
        Self::new(CommandType::UpdateMeta, CommandPayload::None)
    }

    /// Creates a `CMD_PLAYING_CHANGED` command.
    pub const fn playing_changed(status: i32) -> Self {
        Self::new(
            CommandType::PlayingChanged,
            CommandPayload::PlayingStatus(status),
        )
    }
}

/// Read-only extension descriptor metadata (`extension_t` fields referenced by Lua extensions).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ExtensionDescriptor {
    /// Real name / script path of the extension (`psz_name`).
    pub name: String,
    /// Display title (`psz_title`).
    pub title: String,
    /// Author (`psz_author`).
    pub author: String,
    /// Version (`psz_version`).
    pub version: String,
    /// Official URL (`psz_url`).
    pub url: String,
    /// Full description (`psz_description`).
    pub description: String,
    /// Short single-line description (`psz_shortdescription`).
    pub short_description: String,
    /// Optional embedded icon bytes (`p_icondata`).
    pub icon_data: Vec<u8>,
}

/// Per-extension Lua runtime state (`struct lua_extension`).
///
/// Models the capabilities, Lua VM lifecycle handle, descriptor interrupt state,
/// player/input binding, queued commands, watch timer deadline, and activation
/// state machine protected by `command_lock` and `running_lock`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LuaExtension {
    /// Extension capability flags (`i_capabilities`).
    pub capabilities: ExtensionCapabilities,

    /// Whether a Lua VM (`lua_State *L`) is currently open for this extension.
    pub lua_state_open: bool,

    /// Interrupt state of the Lua descriptor table (`vlclua_dtable_t dtable`).
    pub dtable_interrupted: bool,

    /// Input item identifier bound for `vlc.input`, or `None` to use playlist current (`p_item`).
    pub item_id: Option<u64>,
    /// Active player listener token (`player_listener`).
    pub player_listener_id: Option<u64>,
    /// Parent extensions manager token (`p_mgr`).
    pub manager_id: Option<u64>,

    /// FIFO queue of commands to execute (`command`).
    pub command_queue: VecDeque<ExtensionCommand>,

    /// Active progress dialog token when a script exceeds the watch timer (`p_progress_id`).
    pub progress_dialog_id: Option<u64>,
    /// Next watch timer deadline in VLC ticks (`timer` scheduled at `WATCH_TIMER_PERIOD`).
    pub watch_timer_deadline: Option<VlcTick>,

    /// True when the extension thread is shutting down (`b_exiting`).
    pub exiting: bool,
    /// True while the worker thread is alive (`b_thread_running`, accessed outside worker thread).
    pub thread_running: bool,
    /// True once `activate()` succeeded and `deactivate()` has not yet run (`b_activated`).
    pub activated: bool,
    /// True while `CMD_ACTIVATE` is queued or running (`b_activating`).
    pub activating: bool,
    /// True while `CMD_DEACTIVATE` is queued or running (`b_deactivating`).
    pub deactivating: bool,
}

impl Default for LuaExtension {
    fn default() -> Self {
        Self::new(ExtensionCapabilities::EMPTY)
    }
}

impl LuaExtension {
    /// Creates a new unactivated `LuaExtension` with the given capabilities.
    pub const fn new(capabilities: ExtensionCapabilities) -> Self {
        Self {
            capabilities,
            lua_state_open: false,
            dtable_interrupted: false,
            item_id: None,
            player_listener_id: None,
            manager_id: None,
            command_queue: VecDeque::new(),
            progress_dialog_id: None,
            watch_timer_deadline: None,
            exiting: false,
            thread_running: false,
            activated: false,
            activating: false,
            deactivating: false,
        }
    }

    /// Transitions the extension into the activating state and queues `CMD_ACTIVATE`
    /// if not already activated or activating (`Activate`).
    ///
    /// Returns `Ok(true)` if a new `CMD_ACTIVATE` command was queued (and the caller
    /// should wake/spawn the worker thread and attach a player listener), or `Ok(false)`
    /// if the extension was already activating or activated.
    pub fn activate(&mut self) -> VlcResult<bool> {
        if self.activating || self.activated {
            return Ok(false);
        }

        if !self.command_queue.is_empty() {
            return Err(VlcError::Generic(
                "cannot activate extension with non-empty command queue".to_string(),
            ));
        }

        self.exiting = false;
        self.dtable_interrupted = false;
        self.command_queue.push_back(ExtensionCommand::activate());
        self.activating = true;
        Ok(true)
    }

    /// Finalizes `CMD_ACTIVATE` execution inside the worker thread.
    pub fn complete_activate(&mut self, success: bool) {
        if success {
            self.activated = true;
            self.activating = false;
        } else {
            self.queue_deactivate_command();
        }
    }

    /// Drops pending queued commands (preserving only a currently running head if any
    /// was already popped), pushes `CMD_DEACTIVATE`, updates activation flags, and
    /// clears `player_listener_id` (`QueueDeactivateCommand`).
    pub fn queue_deactivate_command(&mut self) -> bool {
        self.command_queue.clear();
        self.command_queue
            .push_back(ExtensionCommand::deactivate());
        self.deactivating = true;
        self.activating = false;
        self.player_listener_id = None;
        true
    }

    /// Deactivates the extension (`Deactivate`).
    ///
    /// - If neither activated nor activating, succeeds as a no-op.
    /// - If already `exiting`, returns `VlcError::Generic`.
    /// - If stuck (`progress_dialog_id.is_some()`), releases the progress dialog token
    ///   and immediately terminates the extension via [`Self::kill_extension`].
    /// - Otherwise queues `CMD_DEACTIVATE` via [`Self::queue_deactivate_command`].
    pub fn deactivate(&mut self) -> VlcResult<()> {
        if !self.activated && !self.activating {
            return Ok(());
        }
        if self.exiting {
            return Err(VlcError::Generic(
                "extension is already exiting".to_string(),
            ));
        }
        if self.progress_dialog_id.take().is_some() {
            self.kill_extension();
            return Ok(());
        }

        if self.queue_deactivate_command() {
            Ok(())
        } else {
            Err(VlcError::NoMem)
        }
    }

    /// Finalizes `CMD_DEACTIVATE` execution inside the worker thread.
    pub fn complete_deactivate(&mut self) {
        self.activated = false;
        self.deactivating = false;
        self.lua_state_open = false;
        self.item_id = None;
    }

    /// Interrupts the extension immediately and marks it exiting (`KillExtension`).
    ///
    /// Caller must hold `command_lock` when using [`LuaExtensionSync`].
    pub fn kill_extension(&mut self) {
        self.dtable_interrupted = true;
        self.activated = false;
        self.activating = false;
        self.exiting = true;
    }

    /// Pushes a command onto the queue (`PushCommand__`).
    ///
    /// When `unique` is `true`, if an identical command (same `CommandType` and
    /// `CommandPayload`) is already queued, the duplicate is discarded.
    pub fn push_command(&mut self, unique: bool, cmd: ExtensionCommand) -> VlcResult<()> {
        if unique && self.command_queue.iter().any(|existing| existing == &cmd) {
            return Ok(());
        }
        self.command_queue.push_back(cmd);
        Ok(())
    }

    /// Convenience wrapper for `PushCommand` (`unique = false`).
    pub fn push(&mut self, cmd: ExtensionCommand) -> VlcResult<()> {
        self.push_command(false, cmd)
    }

    /// Convenience wrapper for `PushCommandUnique` (`unique = true`).
    pub fn push_unique(&mut self, cmd: ExtensionCommand) -> VlcResult<()> {
        self.push_command(true, cmd)
    }

    /// Returns `true` while the worker loop should keep running (either not `exiting`,
    /// or `CMD_DEACTIVATE` is at the front of the queue to run cleanup).
    pub fn should_continue_loop(&self) -> bool {
        !self.exiting
            || matches!(
                self.command_queue.front(),
                Some(cmd) if cmd.command == CommandType::Deactivate
            )
    }

    /// Pops the next command for execution and schedules the watch timer at
    /// `now + WATCH_TIMER_PERIOD` if `should_continue_loop()` holds.
    pub fn pop_command(&mut self, now: VlcTick) -> Option<ExtensionCommand> {
        if !self.should_continue_loop() {
            return None;
        }
        let cmd = self.command_queue.pop_front()?;
        self.watch_timer_deadline = Some(now.saturating_add(WATCH_TIMER_PERIOD));
        Some(cmd)
    }

    /// Clears the active watch timer once command execution returns.
    pub fn clear_watch_timer(&mut self) {
        self.watch_timer_deadline = None;
    }

    /// Returns `true` if the watch timer is armed and `now >= deadline`.
    pub fn is_watch_timer_expired(&self, now: VlcTick) -> bool {
        matches!(self.watch_timer_deadline, Some(deadline) if now >= deadline)
    }
}

/// Thread-safe synchronization wrapper pairing `LuaExtension` with `command_lock`,
/// `running_lock`, and `wait` (`vlc_mutex_t` + `vlc_cond_t` from `struct lua_extension`).
#[derive(Debug)]
pub struct LuaExtensionSync {
    command_lock: Mutex<LuaExtension>,
    running_lock: Mutex<()>,
    wait: Condvar,
}

impl Default for LuaExtensionSync {
    fn default() -> Self {
        Self::new(ExtensionCapabilities::EMPTY)
    }
}

impl LuaExtensionSync {
    /// Creates a new synchronized `LuaExtension` state.
    pub fn new(capabilities: ExtensionCapabilities) -> Self {
        Self {
            command_lock: Mutex::new(LuaExtension::new(capabilities)),
            running_lock: Mutex::new(()),
            wait: Condvar::new(),
        }
    }

    /// Acquires `command_lock`.
    pub fn lock_command(&self) -> VlcResult<MutexGuard<'_, LuaExtension>> {
        self.command_lock
            .lock()
            .map_err(|_| VlcError::Generic("command_lock poisoned".to_string()))
    }

    /// Acquires `running_lock`.
    pub fn lock_running(&self) -> VlcResult<MutexGuard<'_, ()>> {
        self.running_lock
            .lock()
            .map_err(|_| VlcError::Generic("running_lock poisoned".to_string()))
    }

    /// Pushes a command under `command_lock` and signals `wait` (`PushCommand` / `PushCommandUnique`).
    pub fn push_command(&self, unique: bool, cmd: ExtensionCommand) -> VlcResult<()> {
        let mut guard = self.lock_command()?;
        guard.push_command(unique, cmd)?;
        self.wait.notify_one();
        Ok(())
    }

    /// Activates the extension under `command_lock` and signals `wait` if a command was queued.
    pub fn activate(&self) -> VlcResult<bool> {
        let mut guard = self.lock_command()?;
        let queued = guard.activate()?;
        if queued {
            self.wait.notify_one();
        }
        Ok(queued)
    }

    /// Deactivates the extension under `command_lock` and signals `wait`.
    pub fn deactivate(&self) -> VlcResult<()> {
        let mut guard = self.lock_command()?;
        let res = guard.deactivate();
        self.wait.notify_one();
        res
    }

    /// Waits up to `timeout` for a command to become available, returning `Ok(Some(cmd))`
    /// when popped or `Ok(None)` on timeout or exit.
    pub fn pop_command_timeout(
        &self,
        timeout: Duration,
        now: VlcTick,
    ) -> VlcResult<Option<ExtensionCommand>> {
        let mut guard = self.lock_command()?;
        if let Some(cmd) = guard.pop_command(now) {
            return Ok(Some(cmd));
        }
        if !guard.should_continue_loop() {
            return Ok(None);
        }
        let (mut guard, _) = self
            .wait
            .wait_timeout(guard, timeout)
            .map_err(|_| VlcError::Generic("wait condvar poisoned".to_string()))?;
        Ok(guard.pop_command(now))
    }
}

/// Safe Rust host contract mirroring the Lua-specific functions declared in
/// `modules/lua/extension.h`.
pub trait LuaExtensionHost {
    /// Associates an extension descriptor with a Lua state (`vlclua_extension_set`).
    fn set_extension(&mut self, ext: ExtensionDescriptor) -> VlcResult<()>;

    /// Retrieves the extension descriptor bound to the Lua state (`vlclua_extension_get`).
    fn get_extension(&self) -> Option<&ExtensionDescriptor>;

    /// Invokes the extension's `activate()` Lua hook (`lua_ExtensionActivate`).
    fn lua_extension_activate(&mut self) -> VlcResult<()>;

    /// Invokes the extension's `deactivate()` Lua hook and tears down the Lua state
    /// (`lua_ExtensionDeactivate`).
    fn lua_extension_deactivate(&mut self) -> VlcResult<()>;

    /// Executes a named global function (or top-of-stack callable when `function` is `None`)
    /// with typed arguments (`lua_ExecuteFunction` / `lua_ExecuteFunctionVa`).
    fn lua_execute_function(&mut self, function: Option<&str>, args: &[LuaArg]) -> VlcResult<()>;

    /// Dispatches a click on widget `widget_id` (`lua_ExtensionWidgetClick`).
    fn lua_extension_widget_click(&mut self, widget_id: u64) -> VlcResult<()>;

    /// Triggers menu entry `id` (`lua_ExtensionTriggerMenu`).
    fn lua_extension_trigger_menu(&mut self, id: i32) -> VlcResult<()>;

    /// Flushes pending dialog updates (`lua_DialogFlush`).
    fn lua_dialog_flush(&mut self) -> VlcResult<()>;
}

impl fmt::Display for CommandType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Activate => "CMD_ACTIVATE",
            Self::Deactivate => "CMD_DEACTIVATE",
            Self::TriggerMenu => "CMD_TRIGGERMENU",
            Self::Click => "CMD_CLICK",
            Self::Close => "CMD_CLOSE",
            Self::SetInput => "CMD_SET_INPUT",
            Self::UpdateMeta => "CMD_UPDATE_META",
            Self::PlayingChanged => "CMD_PLAYING_CHANGED",
        };
        f.write_str(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prelude::CLOCK_FREQ;

    #[test]
    fn constants_and_capabilities_match_upstream() {
        assert_eq!(WATCH_TIMER_PERIOD, 10 * CLOCK_FREQ);
        assert_eq!(EXT_HAS_MENU, 1);
        assert_eq!(EXT_TRIGGER_ONLY, 2);
        assert_eq!(EXT_INPUT_LISTENER, 4);
        assert_eq!(EXT_META_LISTENER, 8);
        assert_eq!(EXT_PLAYING_LISTENER, 16);

        let mut caps = ExtensionCapabilities::EMPTY;
        caps.insert(EXT_HAS_MENU | EXT_INPUT_LISTENER | EXT_PLAYING_LISTENER);
        assert!(caps.has_menu());
        assert!(!caps.is_trigger_only());
        assert!(caps.has_input_listener());
        assert!(!caps.has_meta_listener());
        assert!(caps.has_playing_listener());
        assert_eq!(
            caps.to_capability_names(),
            vec!["menu", "input-listener", "playing-listener"]
        );
        assert_eq!(
            ExtensionCapabilities::from_capability_name("meta-listener"),
            Some(EXT_META_LISTENER)
        );
        assert_eq!(ExtensionCapabilities::from_capability_name("unknown"), None);

        assert_eq!(CommandType::try_from(1), Ok(CommandType::Activate));
        assert_eq!(CommandType::try_from(8), Ok(CommandType::PlayingChanged));
        assert!(CommandType::try_from(99).is_err());

        assert_eq!(LuaArg::Num(42).datatype(), LuaDatatype::Num);
        assert_eq!(
            LuaArg::Text("ok".to_string()).datatype(),
            LuaDatatype::Text
        );
        assert_eq!(LuaDatatype::try_from(0), Ok(LuaDatatype::End));
        assert!(LuaDatatype::try_from(7).is_err());
    }

    #[test]
    fn push_command_and_unique_deduplication() {
        let mut ext = LuaExtension::new(ExtensionCapabilities::from_bits(
            EXT_INPUT_LISTENER | EXT_PLAYING_LISTENER,
        ));

        // Unique pushes deduplicate identical commands while preserving distinct payloads.
        ext.push_unique(ExtensionCommand::set_input()).unwrap();
        ext.push_unique(ExtensionCommand::set_input()).unwrap();
        ext.push_unique(ExtensionCommand::playing_changed(1))
            .unwrap();
        ext.push_unique(ExtensionCommand::playing_changed(1))
            .unwrap();
        ext.push_unique(ExtensionCommand::playing_changed(2))
            .unwrap();

        // Non-unique push appends even when identical command is already queued.
        ext.push(ExtensionCommand::set_input()).unwrap();

        assert_eq!(ext.command_queue.len(), 4);
        assert_eq!(ext.command_queue[0], ExtensionCommand::set_input());
        assert_eq!(ext.command_queue[1], ExtensionCommand::playing_changed(1));
        assert_eq!(ext.command_queue[2], ExtensionCommand::playing_changed(2));
        assert_eq!(ext.command_queue[3], ExtensionCommand::set_input());
    }

    #[test]
    fn lifecycle_activate_deactivate_and_watch_timer() {
        let mut ext = LuaExtension::new(ExtensionCapabilities::from_bits(EXT_HAS_MENU));

        assert!(ext.activate().unwrap());
        // Calling activate again while activating is a no-op.
        assert!(!ext.activate().unwrap());
        assert!(ext.activating);
        assert!(!ext.activated);

        let now = 1_000_000;
        let cmd = ext.pop_command(now).expect("CMD_ACTIVATE expected");
        assert_eq!(cmd, ExtensionCommand::activate());
        assert!(!ext.is_watch_timer_expired(now + WATCH_TIMER_PERIOD - 1));
        assert!(ext.is_watch_timer_expired(now + WATCH_TIMER_PERIOD));
        ext.clear_watch_timer();
        assert!(!ext.is_watch_timer_expired(now + WATCH_TIMER_PERIOD * 2));

        ext.complete_activate(true);
        assert!(ext.activated);
        assert!(!ext.activating);

        // Queue extra work, then deactivate: pending commands are replaced by CMD_DEACTIVATE.
        ext.push(ExtensionCommand::trigger_menu(7)).unwrap();
        ext.player_listener_id = Some(99);
        ext.deactivate().unwrap();
        assert!(ext.deactivating);
        assert!(ext.player_listener_id.is_none());
        assert_eq!(ext.command_queue.len(), 1);
        assert_eq!(ext.command_queue[0], ExtensionCommand::deactivate());

        // Even if exiting is set while CMD_DEACTIVATE is at front, loop must run it.
        ext.exiting = true;
        assert!(ext.should_continue_loop());
        let deact = ext.pop_command(now + 500).expect("CMD_DEACTIVATE expected");
        assert_eq!(deact, ExtensionCommand::deactivate());
        ext.complete_deactivate();
        assert!(!ext.activated);
        assert!(!ext.deactivating);
        assert!(!ext.should_continue_loop());
    }

    #[test]
    fn deactivate_stuck_extension_kills_immediately_and_sync_works() {
        let sync = LuaExtensionSync::new(ExtensionCapabilities::from_bits(EXT_META_LISTENER));
        assert!(sync.activate().unwrap());
        {
            let mut ext = sync.lock_command().unwrap();
            let _ = ext.pop_command(10);
            ext.complete_activate(true);
            // Simulate watch timer having popped a progress dialog because script hung.
            ext.progress_dialog_id = Some(1234);
        }

        sync.deactivate().unwrap();
        {
            let ext = sync.lock_command().unwrap();
            assert!(ext.progress_dialog_id.is_none());
            assert!(ext.dtable_interrupted);
            assert!(!ext.activated);
            assert!(ext.exiting);
        }

        let popped = sync
            .pop_command_timeout(Duration::from_millis(1), 20)
            .unwrap();
        assert!(popped.is_none());
    }
}
