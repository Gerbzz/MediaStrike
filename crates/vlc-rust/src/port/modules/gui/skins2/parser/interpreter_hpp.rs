//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/parser/interpreter.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/parser/interpreter.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with crate LGPL-2.1-or-later provenance)
//!
//! Command and expression interpreter for skins2 XML scripts: resolves global
//! and theme-scoped action tags into `CmdGeneric` instances, evaluates boolean
//! variable expressions (`and`, `or`, `not`, `.isVisible`, `.isMaximized`,
//! `.isActive`), looks up typed skin variables (`VarBool`, `VarPercent`,
//! `VarList`, `VarTree`), and resolves registered constants.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Base abstraction for skins2 objects bound to an interface instance
/// (`SkinObject` in `skins2`).
pub trait SkinObject {
    /// Returns the identifier of the owning interface instance, if any.
    fn intf_id(&self) -> u64;
}

/// Abstract base command interface (`CmdGeneric` in `cmd_generic.hpp`).
pub trait CmdGeneric: fmt::Debug + Send + Sync {
    /// Executes the command's action.
    fn execute(&self);

    /// Returns the symbolic type name of this command.
    fn get_type(&self) -> &str {
        ""
    }

    /// Checks whether this command should be removed during queue reductions.
    fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }
}

/// Reference-counted skins2 command handle (`CmdGenericPtr` / `CountedPtr<CmdGeneric>`).
pub type CmdGenericPtr = Arc<dyn CmdGeneric + Send + Sync>;

/// Built-in or named action command executing a deterministic skin action.
#[derive(Debug, Clone)]
pub struct ActionCommand {
    cmd_type: String,
    action_name: String,
    executed_count: Arc<Mutex<u64>>,
}

impl ActionCommand {
    /// Creates a new named action command.
    pub fn new(cmd_type: impl Into<String>, action_name: impl Into<String>) -> Self {
        Self {
            cmd_type: cmd_type.into(),
            action_name: action_name.into(),
            executed_count: Arc::new(Mutex::new(0)),
        }
    }

    /// Returns the action name bound to this command.
    pub fn action_name(&self) -> &str {
        &self.action_name
    }

    /// Returns how many times this command has been executed.
    pub fn execution_count(&self) -> u64 {
        self.executed_count.lock().map(|g| *g).unwrap_or(0)
    }
}

impl CmdGeneric for ActionCommand {
    fn execute(&self) {
        if let Ok(mut guard) = self.executed_count.lock() {
            *guard = guard.saturating_add(1);
        }
    }

    fn get_type(&self) -> &str {
        &self.cmd_type
    }
}

/// Multiplexer command executing a sequence of sub-commands (`CmdMuxer`).
#[derive(Debug, Clone)]
pub struct MuxerCommand {
    commands: Vec<CmdGenericPtr>,
}

impl MuxerCommand {
    /// Creates a command multiplexer from an ordered list of sub-commands.
    pub fn new(commands: Vec<CmdGenericPtr>) -> Self {
        Self { commands }
    }

    /// Returns the underlying list of sub-commands.
    pub fn commands(&self) -> &[CmdGenericPtr] {
        &self.commands
    }
}

impl CmdGeneric for MuxerCommand {
    fn execute(&self) {
        for cmd in &self.commands {
            cmd.execute();
        }
    }

    fn get_type(&self) -> &str {
        "muxer"
    }
}

/// Boolean skin variable (`VarBool` in `skins2`).
#[derive(Debug, Clone)]
pub struct VarBool {
    name: String,
    kind: VarBoolKind,
}

#[derive(Debug, Clone)]
enum VarBoolKind {
    State(Arc<AtomicBool>),
    Not(Box<VarBool>),
    And(Box<VarBool>, Box<VarBool>),
    Or(Box<VarBool>, Box<VarBool>),
}

impl VarBool {
    /// Creates a mutable boolean variable with an initial state.
    pub fn new(name: impl Into<String>, initial: bool) -> Self {
        Self {
            name: name.into(),
            kind: VarBoolKind::State(Arc::new(AtomicBool::new(initial))),
        }
    }

    /// Creates a logical negation composite boolean variable (`VarNotBool`).
    pub fn not(inner: VarBool) -> Self {
        Self {
            name: format!("not({})", inner.name),
            kind: VarBoolKind::Not(Box::new(inner)),
        }
    }

    /// Creates a logical conjunction composite boolean variable (`VarBoolAndBool`).
    pub fn and(lhs: VarBool, rhs: VarBool) -> Self {
        Self {
            name: format!("({} and {})", lhs.name, rhs.name),
            kind: VarBoolKind::And(Box::new(lhs), Box::new(rhs)),
        }
    }

    /// Creates a logical disjunction composite boolean variable (`VarBoolOrBool`).
    pub fn or(lhs: VarBool, rhs: VarBool) -> Self {
        Self {
            name: format!("({} or {})", lhs.name, rhs.name),
            kind: VarBoolKind::Or(Box::new(lhs), Box::new(rhs)),
        }
    }

    /// Returns the variable name or expression label.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Evaluates the current boolean value.
    pub fn get(&self) -> bool {
        match &self.kind {
            VarBoolKind::State(flag) => flag.load(Ordering::Relaxed),
            VarBoolKind::Not(inner) => !inner.get(),
            VarBoolKind::And(lhs, rhs) => lhs.get() && rhs.get(),
            VarBoolKind::Or(lhs, rhs) => lhs.get() || rhs.get(),
        }
    }

    /// Updates the underlying state if this is a primitive stateful variable.
    pub fn set(&self, value: bool) -> VlcResult<()> {
        match &self.kind {
            VarBoolKind::State(flag) => {
                flag.store(value, Ordering::Relaxed);
                Ok(())
            }
            _ => Err(VlcError::BadVar),
        }
    }
}

/// Percentage skin variable clamped to `[0.0, 1.0]` (`VarPercent` in `skins2`).
#[derive(Debug, Clone)]
pub struct VarPercent {
    name: String,
    value: Arc<Mutex<f32>>,
}

impl VarPercent {
    /// Creates a new percent variable clamped to `[0.0, 1.0]`.
    pub fn new(name: impl Into<String>, initial: f32) -> Self {
        let clamped = if initial.is_nan() {
            0.0
        } else {
            initial.clamp(0.0, 1.0)
        };
        Self {
            name: name.into(),
            value: Arc::new(Mutex::new(clamped)),
        }
    }

    /// Returns the variable name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Gets the current normalized value in `[0.0, 1.0]`.
    pub fn get(&self) -> f32 {
        self.value.lock().map(|g| *g).unwrap_or(0.0)
    }

    /// Sets the value, clamping to `[0.0, 1.0]`.
    pub fn set(&self, value: f32) {
        let clamped = if value.is_nan() {
            0.0
        } else {
            value.clamp(0.0, 1.0)
        };
        if let Ok(mut guard) = self.value.lock() {
            *guard = clamped;
        }
    }
}

/// List skin variable (`VarList` in `skins2`).
#[derive(Debug, Clone)]
pub struct VarList {
    name: String,
    items: Arc<Mutex<Vec<String>>>,
}

impl VarList {
    /// Creates a new list variable with the given initial entries.
    pub fn new(name: impl Into<String>, items: Vec<String>) -> Self {
        Self {
            name: name.into(),
            items: Arc::new(Mutex::new(items)),
        }
    }

    /// Returns the variable name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns a snapshot of the list entries.
    pub fn items(&self) -> Vec<String> {
        self.items.lock().map(|g| g.clone()).unwrap_or_default()
    }

    /// Appends an entry to the list.
    pub fn push(&self, item: impl Into<String>) {
        if let Ok(mut guard) = self.items.lock() {
            guard.push(item.into());
        }
    }
}

/// Node in a hierarchical `VarTree` (`VarTree` in `skins2`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeNode {
    pub label: String,
    pub selected: bool,
    pub children: Vec<TreeNode>,
}

impl TreeNode {
    /// Creates a leaf tree node.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            selected: false,
            children: Vec::new(),
        }
    }
}

/// Hierarchical tree skin variable (`VarTree` in `skins2`).
#[derive(Debug, Clone)]
pub struct VarTree {
    name: String,
    roots: Arc<Mutex<Vec<TreeNode>>>,
}

impl VarTree {
    /// Creates a new tree variable with optional root nodes.
    pub fn new(name: impl Into<String>, roots: Vec<TreeNode>) -> Self {
        Self {
            name: name.into(),
            roots: Arc::new(Mutex::new(roots)),
        }
    }

    /// Returns the variable name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns a snapshot of the root nodes.
    pub fn roots(&self) -> Vec<TreeNode> {
        self.roots.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

/// Top-level window model referenced by `Interpreter` actions and boolean vars.
#[derive(Debug, Clone)]
pub struct TopWindow {
    pub id: String,
    pub visible: VarBool,
    pub maximized: VarBool,
}

impl TopWindow {
    /// Creates a window descriptor with initial visibility and maximization state.
    pub fn new(id: impl Into<String>, visible: bool, maximized: bool) -> Self {
        let id = id.into();
        Self {
            visible: VarBool::new(format!("{id}.isVisible"), visible),
            maximized: VarBool::new(format!("{id}.isMaximized"), maximized),
            id,
        }
    }
}

/// Window layout model referenced by `<window>.setLayout(<layout>)` and `<layout>.isActive`.
#[derive(Debug, Clone)]
pub struct GenericLayout {
    pub id: String,
    pub window_id: String,
    pub active: VarBool,
}

impl GenericLayout {
    /// Creates a layout descriptor associated with `window_id`.
    pub fn new(
        id: impl Into<String>,
        window_id: impl Into<String>,
        active: bool,
    ) -> Self {
        let id = id.into();
        Self {
            active: VarBool::new(format!("{id}.isActive"), active),
            id,
            window_id: window_id.into(),
        }
    }
}

/// Theme context passed to `Interpreter` methods (`Theme` in `skins2`).
#[derive(Debug, Default)]
pub struct Theme {
    pub windows: HashMap<String, TopWindow>,
    pub layouts: HashMap<String, GenericLayout>,
    pub popups: HashMap<String, String>,
    pub skinned_playlist: bool,
    pub commands: Vec<CmdGenericPtr>,
}

impl Theme {
    /// Creates an empty theme context.
    pub fn new() -> Self {
        Self {
            windows: HashMap::new(),
            layouts: HashMap::new(),
            popups: HashMap::new(),
            skinned_playlist: true,
            commands: Vec::new(),
        }
    }

    /// Registers a top-level window in the theme.
    pub fn add_window(&mut self, window: TopWindow) {
        self.windows.insert(window.id.clone(), window);
    }

    /// Registers a layout in the theme.
    pub fn add_layout(&mut self, layout: GenericLayout) {
        self.layouts.insert(layout.id.clone(), layout);
    }

    /// Registers a popup menu identifier in the theme.
    pub fn add_popup(&mut self, popup_id: impl Into<String>) {
        let id = popup_id.into();
        self.popups.insert(id.clone(), id);
    }

    /// Looks up a window by identifier.
    pub fn get_window_by_id(&self, id: &str) -> Option<&TopWindow> {
        self.windows.get(id)
    }

    /// Looks up a layout by identifier.
    pub fn get_layout_by_id(&self, id: &str) -> Option<&GenericLayout> {
        self.layouts.get(id)
    }

    /// Looks up a popup by identifier.
    pub fn get_popup_by_id(&self, id: &str) -> Option<&str> {
        self.popups.get(id).map(String::as_str)
    }
}

/// Minimal interface-thread context owning the singleton `Interpreter`.
#[derive(Debug)]
pub struct IntfThread {
    pub id: u64,
    interpreter: Option<Box<Interpreter>>,
}

impl IntfThread {
    /// Creates a new skins2 interface context handle.
    pub fn new(id: u64) -> Self {
        Self {
            id,
            interpreter: None,
        }
    }
}

/// Command interpreter for scripts in the XML (`Interpreter: public SkinObject`).
#[derive(Debug)]
pub struct Interpreter {
    intf_id: u64,
    /// Map of global commands (`m_commandMap`).
    command_map: BTreeMap<String, CmdGenericPtr>,
    /// Registered boolean variables.
    bool_vars: HashMap<String, VarBool>,
    /// Registered percent variables.
    percent_vars: HashMap<String, VarPercent>,
    /// Registered list variables.
    list_vars: HashMap<String, VarList>,
    /// Registered tree variables.
    tree_vars: HashMap<String, VarTree>,
    /// Registered string constants.
    constants: HashMap<String, String>,
}

impl SkinObject for Interpreter {
    fn intf_id(&self) -> u64 {
        self.intf_id
    }
}

impl Default for Interpreter {
    fn default() -> Self {
        Self::with_intf_id(0)
    }
}

impl Interpreter {
    /// Private-equivalent constructor matching `Interpreter(intf_thread_t *pIntf)`.
    fn with_intf_id(intf_id: u64) -> Self {
        let mut command_map: BTreeMap<String, CmdGenericPtr> = BTreeMap::new();

        let builtins: &[(&str, &str)] = &[
            ("none", "dummy"),
            ("dialogs.changeSkin()", "change skin"),
            ("dialogs.fileSimple()", "open file simple"),
            ("dialogs.file()", "open file"),
            ("dialogs.directory()", "open directory"),
            ("dialogs.disc()", "open disc"),
            ("dialogs.net()", "open network"),
            ("dialogs.playlist()", "show playlist dialog"),
            ("dialogs.messages()", "show messages"),
            ("dialogs.prefs()", "show preferences"),
            ("dialogs.fileInfo()", "show file info"),
            ("dialogs.streamingWizard()", "show streaming wizard"),
            ("dialogs.popup()", "show popup menu"),
            ("dialogs.audioPopup()", "show audio popup"),
            ("dialogs.videoPopup()", "show video popup"),
            ("dialogs.miscPopup()", "show misc popup"),
            ("dvd.nextTitle()", "dvd next title"),
            ("dvd.previousTitle()", "dvd previous title"),
            ("dvd.nextChapter()", "dvd next chapter"),
            ("dvd.previousChapter()", "dvd previous chapter"),
            ("dvd.rootMenu()", "dvd root menu"),
            ("playlist.load()", "playlist load"),
            ("playlist.save()", "playlist save"),
            ("playlist.add()", "playlist add"),
            ("playlist.next()", "playlist next"),
            ("playlist.previous()", "playlist previous"),
            ("playlist.setRandom(true)", "playlist random on"),
            ("playlist.setRandom(false)", "playlist random off"),
            ("playlist.setLoop(true)", "playlist loop on"),
            ("playlist.setLoop(false)", "playlist loop off"),
            ("playlist.setRepeat(true)", "playlist repeat on"),
            ("playlist.setRepeat(false)", "playlist repeat off"),
            ("playlist.del()", "playlist delete"),
            ("playtree.del()", "playtree delete"),
            ("playlist.sort()", "playlist sort"),
            ("playtree.sort()", "playtree sort"),
            ("vlc.fullscreen()", "fullscreen"),
            ("vlc.play()", "play"),
            ("vlc.pause()", "pause"),
            ("vlc.stop()", "stop"),
            ("vlc.faster()", "faster"),
            ("vlc.slower()", "slower"),
            ("vlc.mute()", "mute"),
            ("vlc.volumeUp()", "volume up"),
            ("vlc.volumeDown()", "volume down"),
            ("vlc.minimize()", "minimize"),
            ("vlc.onTop()", "on top"),
            ("vlc.snapshot()", "snapshot"),
            ("vlc.toggleRecord()", "toggle record"),
            ("vlc.nextFrame()", "next frame"),
            ("vlc.quit()", "quit"),
            ("equalizer.enable()", "equalizer enable"),
            ("equalizer.disable()", "equalizer disable"),
        ];

        for &(name, cmd_type) in builtins {
            command_map.insert(
                name.to_string(),
                Arc::new(ActionCommand::new(cmd_type, name)),
            );
        }

        let mut bool_vars = HashMap::new();
        bool_vars.insert("true".to_string(), VarBool::new("true", true));
        bool_vars.insert("false".to_string(), VarBool::new("false", false));

        Self {
            intf_id,
            command_map,
            bool_vars,
            percent_vars: HashMap::new(),
            list_vars: HashMap::new(),
            tree_vars: HashMap::new(),
            constants: HashMap::new(),
        }
    }

    /// Creates a standalone interpreter instance.
    pub fn new() -> Self {
        Self::default()
    }

    /// Gets or creates the singleton `Interpreter` bound to `intf`
    /// (`Interpreter::instance(intf_thread_t *pIntf)`).
    pub fn instance(intf: &mut IntfThread) -> &mut Self {
        let id = intf.id;
        intf.interpreter
            .get_or_insert_with(|| Box::new(Self::with_intf_id(id)))
    }

    /// Destroys the singleton `Interpreter` bound to `intf`
    /// (`Interpreter::destroy(intf_thread_t *pIntf)`).
    pub fn destroy(intf: &mut IntfThread) {
        intf.interpreter = None;
    }

    /// Returns a read-only view of the global command map (`m_commandMap`).
    pub fn command_map(&self) -> &BTreeMap<String, CmdGenericPtr> {
        &self.command_map
    }

    /// Registers or overrides a global command in `m_commandMap`.
    pub fn register_command(&mut self, name: impl Into<String>, cmd: CmdGenericPtr) {
        self.command_map.insert(name.into(), cmd);
    }

    /// Registers a named boolean variable.
    pub fn register_var_bool(&mut self, name: impl Into<String>, var: VarBool) {
        self.bool_vars.insert(name.into(), var);
    }

    /// Registers a named percent variable.
    pub fn register_var_percent(&mut self, name: impl Into<String>, var: VarPercent) {
        self.percent_vars.insert(name.into(), var);
    }

    /// Registers a named list variable.
    pub fn register_var_list(&mut self, name: impl Into<String>, var: VarList) {
        self.list_vars.insert(name.into(), var);
    }

    /// Registers a named tree variable.
    pub fn register_var_tree(&mut self, name: impl Into<String>, var: VarTree) {
        self.tree_vars.insert(name.into(), var);
    }

    /// Registers a constant replacement value for `get_constant`.
    pub fn register_constant(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.constants.insert(key.into(), value.into());
    }

    /// Parses an action tag and returns a shared command handle
    /// (`CmdGeneric *parseAction(const std::string &rAction, Theme *pTheme)`).
    ///
    /// Newly created theme-specific commands are appended to `theme.commands`.
    pub fn parse_action(&self, action: &str, theme: &mut Theme) -> VlcResult<CmdGenericPtr> {
        if let Some(cmd) = self.command_map.get(action) {
            return Ok(Arc::clone(cmd));
        }

        if action.contains(';') {
            let mut sub_commands = Vec::new();
            for part in action.split(';') {
                let trimmed = part.trim();
                if trimmed.is_empty() {
                    continue;
                }
                if let Ok(cmd) = self.parse_action(trimmed, theme) {
                    sub_commands.push(cmd);
                }
            }
            if sub_commands.is_empty() {
                return Err(VlcError::InvalidArg(format!("empty compound action: {action}")));
            }
            let muxed: CmdGenericPtr = Arc::new(MuxerCommand::new(sub_commands));
            theme.commands.push(Arc::clone(&muxed));
            return Ok(muxed);
        }

        let created: CmdGenericPtr = if let Some(left_pos) = action.find(".setLayout(") {
            let window_id = &action[..left_pos];
            let rest = &action[left_pos + ".setLayout(".len()..];
            let right_pos = rest
                .find(')')
                .ok_or_else(|| VlcError::InvalidArg(format!("unclosed setLayout: {action}")))?;
            let layout_id = &rest[..right_pos];

            let win = theme
                .get_window_by_id(window_id)
                .ok_or_else(|| VlcError::NotFound(format!("unknown window ({window_id})")))?;
            let layout = theme
                .get_layout_by_id(layout_id)
                .ok_or_else(|| VlcError::NotFound(format!("unknown layout ({layout_id})")))?;

            if layout.window_id != win.id {
                return Err(VlcError::InvalidArg(format!(
                    "layout {layout_id} is not associated to window {window_id}"
                )));
            }

            Arc::new(ActionCommand::new(
                "layout",
                format!("{window_id}.setLayout({layout_id})"),
            ))
        } else if let Some(left_pos) = action.find(".maximize()") {
            let window_id = &action[..left_pos];
            if theme.get_window_by_id(window_id).is_none() {
                return Err(VlcError::NotFound(format!("unknown window ({window_id})")));
            }
            Arc::new(ActionCommand::new("maximize", action))
        } else if let Some(left_pos) = action.find(".unmaximize()") {
            let window_id = &action[..left_pos];
            if theme.get_window_by_id(window_id).is_none() {
                return Err(VlcError::NotFound(format!("unknown window ({window_id})")));
            }
            Arc::new(ActionCommand::new("unmaximize", action))
        } else if let Some(left_pos) = action.find(".show()") {
            let window_id = &action[..left_pos];
            if window_id == "playlist_window" && !theme.skinned_playlist {
                let mut cmds: Vec<CmdGenericPtr> =
                    vec![Arc::new(ActionCommand::new("show playlist dialog", "dialogs.playlist()"))];
                if theme.get_window_by_id(window_id).is_some() {
                    cmds.push(Arc::new(ActionCommand::new("hide window", format!("{window_id}.hide()"))));
                }
                Arc::new(MuxerCommand::new(cmds))
            } else if theme.get_window_by_id(window_id).is_some() {
                Arc::new(ActionCommand::new("show window", action))
            } else if theme.get_popup_by_id(window_id).is_some() {
                Arc::new(ActionCommand::new("show popup", action))
            } else {
                return Err(VlcError::NotFound(format!(
                    "unknown window or popup ({window_id})"
                )));
            }
        } else if let Some(left_pos) = action.find(".hide()") {
            let window_id = &action[..left_pos];
            if window_id == "playlist_window" && !theme.skinned_playlist {
                let mut cmds: Vec<CmdGenericPtr> =
                    vec![Arc::new(ActionCommand::new("show playlist dialog", "dialogs.playlist()"))];
                if theme.get_window_by_id(window_id).is_some() {
                    cmds.push(Arc::new(ActionCommand::new("hide window", action)));
                }
                Arc::new(MuxerCommand::new(cmds))
            } else if theme.get_window_by_id(window_id).is_some() {
                Arc::new(ActionCommand::new("hide window", action))
            } else {
                return Err(VlcError::NotFound(format!("unknown window ({window_id})")));
            }
        } else {
            return Err(VlcError::NotFound(format!("unknown action: {action}")));
        };

        theme.commands.push(Arc::clone(&created));
        Ok(created)
    }

    /// Returns the boolean variable corresponding to the given expression
    /// (`VarBool *getVarBool(const std::string &rName, Theme *pTheme)`).
    ///
    /// Supports infix expressions with `and`, `or`, `not`, parentheses `( )`,
    /// registered bool variables, `<window>.isVisible`, `<window>.isMaximized`,
    /// and `<layout>.isActive`.
    pub fn get_var_bool(&self, name: &str, theme: &Theme) -> VlcResult<VarBool> {
        let rpn = bool_expr_to_rpn(name)?;
        let mut stack: Vec<VarBool> = Vec::new();

        for token in rpn {
            match token.as_str() {
                "and" => {
                    let rhs = stack.pop().ok_or_else(|| {
                        VlcError::InvalidArg(format!("invalid boolean expression: {name}"))
                    })?;
                    let lhs = stack.pop().ok_or_else(|| {
                        VlcError::InvalidArg(format!("invalid boolean expression: {name}"))
                    })?;
                    stack.push(VarBool::and(lhs, rhs));
                }
                "or" => {
                    let rhs = stack.pop().ok_or_else(|| {
                        VlcError::InvalidArg(format!("invalid boolean expression: {name}"))
                    })?;
                    let lhs = stack.pop().ok_or_else(|| {
                        VlcError::InvalidArg(format!("invalid boolean expression: {name}"))
                    })?;
                    stack.push(VarBool::or(lhs, rhs));
                }
                "not" => {
                    let inner = stack.pop().ok_or_else(|| {
                        VlcError::InvalidArg(format!("invalid boolean expression: {name}"))
                    })?;
                    stack.push(VarBool::not(inner));
                }
                ident => {
                    if let Some(var) = self.bool_vars.get(ident) {
                        stack.push(var.clone());
                    } else if let Some(pos) = ident.find(".isVisible") {
                        let window_id = &ident[..pos];
                        let win = theme.get_window_by_id(window_id).ok_or_else(|| {
                            VlcError::NotFound(format!("unknown window ({window_id})"))
                        })?;
                        stack.push(win.visible.clone());
                    } else if let Some(pos) = ident.find(".isMaximized") {
                        let window_id = &ident[..pos];
                        let win = theme.get_window_by_id(window_id).ok_or_else(|| {
                            VlcError::NotFound(format!("unknown window ({window_id})"))
                        })?;
                        stack.push(win.maximized.clone());
                    } else if let Some(pos) = ident.find(".isActive") {
                        let layout_id = &ident[..pos];
                        let layout = theme.get_layout_by_id(layout_id).ok_or_else(|| {
                            VlcError::NotFound(format!("unknown layout ({layout_id})"))
                        })?;
                        stack.push(layout.active.clone());
                    } else {
                        return Err(VlcError::NoVar);
                    }
                }
            }
        }

        if stack.len() != 1 {
            return Err(VlcError::InvalidArg(format!(
                "invalid boolean expression: {name}"
            )));
        }

        Ok(stack.pop().expect("verified stack length == 1"))
    }

    /// Returns the percent variable corresponding to the given name
    /// (`VarPercent *getVarPercent(const std::string &rName, Theme *pTheme)`).
    pub fn get_var_percent(&self, name: &str, _theme: &Theme) -> VlcResult<VarPercent> {
        self.percent_vars.get(name).cloned().ok_or(VlcError::NoVar)
    }

    /// Returns the list variable corresponding to the given name
    /// (`VarList *getVarList(const std::string &rName, Theme *pTheme)`).
    pub fn get_var_list(&self, name: &str, _theme: &Theme) -> VlcResult<VarList> {
        self.list_vars.get(name).cloned().ok_or(VlcError::NoVar)
    }

    /// Returns the tree variable corresponding to the given name
    /// (`VarTree *getVarTree(const std::string &rName, Theme *pTheme)`).
    pub fn get_var_tree(&self, name: &str, _theme: &Theme) -> VlcResult<VarTree> {
        self.tree_vars.get(name).cloned().ok_or(VlcError::NoVar)
    }

    /// Resolves a registered constant value, or returns `value` unchanged
    /// (`std::string getConstant(const std::string &rValue)`).
    pub fn get_constant(&self, value: &str) -> String {
        match self.constants.get(value) {
            Some(resolved) if !resolved.is_empty() => resolved.clone(),
            _ => value.to_string(),
        }
    }
}

/// Tokenizes and converts an infix boolean expression to Reverse Polish Notation
/// (matching `ExprEvaluator` precedence: `not` > `and` > `or`).
fn bool_expr_to_rpn(expr: &str) -> VlcResult<Vec<String>> {
    let mut tokens = Vec::new();
    let mut current = String::new();

    for ch in expr.chars() {
        if ch.is_whitespace() {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
        } else if ch == '(' || ch == ')' || ch == '!' {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
            if ch == '!' {
                tokens.push("not".to_string());
            } else {
                tokens.push(ch.to_string());
            }
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }

    if tokens.is_empty() {
        return Err(VlcError::InvalidArg("empty boolean expression".to_string()));
    }

    let precedence = |op: &str| -> u8 {
        match op {
            "not" => 3,
            "and" => 2,
            "or" => 1,
            _ => 0,
        }
    };

    let mut output = Vec::new();
    let mut ops: Vec<String> = Vec::new();

    for tok in tokens {
        match tok.as_str() {
            "(" => ops.push(tok),
            ")" => {
                let mut found_open = false;
                while let Some(top) = ops.pop() {
                    if top == "(" {
                        found_open = true;
                        break;
                    }
                    output.push(top);
                }
                if !found_open {
                    return Err(VlcError::InvalidArg(format!(
                        "mismatched parentheses in expression: {expr}"
                    )));
                }
            }
            "not" => {
                // Unary `not` is right-associative.
                while let Some(top) = ops.last() {
                    if top != "(" && precedence(top) > precedence("not") {
                        output.push(ops.pop().unwrap());
                    } else {
                        break;
                    }
                }
                ops.push(tok);
            }
            "and" | "or" => {
                let p = precedence(&tok);
                while let Some(top) = ops.last() {
                    if top != "(" && precedence(top) >= p {
                        output.push(ops.pop().unwrap());
                    } else {
                        break;
                    }
                }
                ops.push(tok);
            }
            _ => output.push(tok),
        }
    }

    while let Some(op) = ops.pop() {
        if op == "(" || op == ")" {
            return Err(VlcError::InvalidArg(format!(
                "mismatched parentheses in expression: {expr}"
            )));
        }
        output.push(op);
    }

    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn singleton_instance_and_destroy_lifecycle() {
        let mut intf = IntfThread::new(42);
        {
            let interp = Interpreter::instance(&mut intf);
            assert_eq!(interp.intf_id(), 42);
            assert!(interp.command_map().contains_key("vlc.play()"));
            assert!(interp.command_map().contains_key("none"));
        }
        Interpreter::destroy(&mut intf);
        assert!(intf.interpreter.is_none());
    }

    #[test]
    fn parse_action_builtin_compound_and_theme_commands() {
        let interp = Interpreter::new();
        let mut theme = Theme::new();
        theme.add_window(TopWindow::new("main", true, false));
        theme.add_layout(GenericLayout::new("compact", "main", true));
        theme.add_popup("ctx_menu");

        let play_cmd = interp.parse_action("vlc.play()", &mut theme).unwrap();
        assert_eq!(play_cmd.get_type(), "play");
        play_cmd.execute();

        let compound = interp
            .parse_action("main.setLayout(compact); main.maximize(); ctx_menu.show()", &mut theme)
            .unwrap();
        assert_eq!(compound.get_type(), "muxer");
        compound.execute();
        assert!(!theme.commands.is_empty());

        let err = interp.parse_action("missing.show()", &mut theme);
        assert!(matches!(err, Err(VlcError::NotFound(_))));
    }

    #[test]
    fn boolean_expression_evaluation_and_theme_vars() {
        let mut interp = Interpreter::new();
        interp.register_var_bool("vlc.isPlaying", VarBool::new("vlc.isPlaying", true));
        interp.register_var_bool("vlc.isMuted", VarBool::new("vlc.isMuted", false));

        let mut theme = Theme::new();
        theme.add_window(TopWindow::new("main", true, false));
        theme.add_layout(GenericLayout::new("normal", "main", true));

        let expr = interp
            .get_var_bool(
                "vlc.isPlaying and not vlc.isMuted and (main.isVisible or main.isMaximized) and normal.isActive",
                &theme,
            )
            .unwrap();
        assert!(expr.get());

        // Toggling window visibility off updates the live composite expression.
        theme.get_window_by_id("main").unwrap().visible.set(false).unwrap();
        assert!(!expr.get());
    }

    #[test]
    fn typed_variables_and_constants_lookup() {
        let mut interp = Interpreter::new();
        let theme = Theme::new();

        interp.register_var_percent("volume", VarPercent::new("volume", 0.75));
        interp.register_var_list("playlist", VarList::new("playlist", vec!["track1".into()]));
        interp.register_var_tree("playtree", VarTree::new("playtree", vec![TreeNode::new("root")]));
        interp.register_constant("$THEME_DIR", "/usr/share/vlc/skins2");

        let vol = interp.get_var_percent("volume", &theme).unwrap();
        assert!((vol.get() - 0.75).abs() < f32::EPSILON);

        let list = interp.get_var_list("playlist", &theme).unwrap();
        assert_eq!(list.items(), vec!["track1".to_string()]);

        let tree = interp.get_var_tree("playtree", &theme).unwrap();
        assert_eq!(tree.roots().len(), 1);
        assert_eq!(tree.roots()[0].label, "root");

        assert_eq!(interp.get_constant("$THEME_DIR"), "/usr/share/vlc/skins2");
        assert_eq!(interp.get_constant("literal"), "literal");
        assert!(matches!(interp.get_var_percent("missing", &theme), Err(VlcError::NoVar)));
    }
}
