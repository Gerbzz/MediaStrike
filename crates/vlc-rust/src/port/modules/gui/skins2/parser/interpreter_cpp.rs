//! Pure-Rust port of VLC's skins2 script/expression interpreter.
//!
//! Upstream source: `videolan/vlc` — `modules/gui/skins2/parser/interpreter.cpp`
//! (and corresponding declarations in `modules/gui/skins2/parser/interpreter.hpp`).
//!
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//! GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//! matching upstream VideoLAN VLC provenance.

use std::collections::HashMap;
use std::rc::Rc;

use crate::prelude::*;

/// Diagnostics emitted during skin action and variable resolution
/// (corresponding to `msg_Err` / `msg_Warn` in `interpreter.cpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InterpreterDiagnostic {
    Error(String),
    Warning(String),
}

/// Concrete command variants registered by `Interpreter` or synthesized by
/// `Interpreter::parse_action`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkinCommand {
    /// `"none"` (`CmdDummy`)
    Dummy,
    /// `"dialogs.changeSkin()"` (`CmdDlgChangeSkin`)
    DlgChangeSkin,
    /// `"dialogs.fileSimple()"` (`CmdDlgFileSimple`)
    DlgFileSimple,
    /// `"dialogs.file()"` (`CmdDlgFile`)
    DlgFile,
    /// `"dialogs.directory()"` (`CmdDlgDirectory`)
    DlgDirectory,
    /// `"dialogs.disc()"` (`CmdDlgDisc`)
    DlgDisc,
    /// `"dialogs.net()"` (`CmdDlgNet`)
    DlgNet,
    /// `"dialogs.playlist()"` (`CmdDlgPlaylist`)
    DlgPlaylist,
    /// `"dialogs.messages()"` (`CmdDlgMessages`)
    DlgMessages,
    /// `"dialogs.prefs()"` (`CmdDlgPrefs`)
    DlgPrefs,
    /// `"dialogs.fileInfo()"` (`CmdDlgFileInfo`)
    DlgFileInfo,
    /// `"dialogs.streamingWizard()"` (`CmdDlgStreamingWizard`)
    DlgStreamingWizard,
    /// `"dialogs.popup()"` (`CmdDlgShowPopupMenu`)
    DlgShowPopupMenu,
    /// `"dialogs.audioPopup()"` (`CmdDlgShowAudioPopupMenu`)
    DlgShowAudioPopupMenu,
    /// `"dialogs.videoPopup()"` (`CmdDlgShowVideoPopupMenu`)
    DlgShowVideoPopupMenu,
    /// `"dialogs.miscPopup()"` (`CmdDlgShowMiscPopupMenu`)
    DlgShowMiscPopupMenu,
    /// `"dvd.nextTitle()"` (`CmdDvdNextTitle`)
    DvdNextTitle,
    /// `"dvd.previousTitle()"` (`CmdDvdPreviousTitle`)
    DvdPreviousTitle,
    /// `"dvd.nextChapter()"` (`CmdDvdNextChapter`)
    DvdNextChapter,
    /// `"dvd.previousChapter()"` (`CmdDvdPreviousChapter`)
    DvdPreviousChapter,
    /// `"dvd.rootMenu()"` (`CmdDvdRootMenu`)
    DvdRootMenu,
    /// `"playlist.load()"` (`CmdDlgPlaylistLoad`)
    DlgPlaylistLoad,
    /// `"playlist.save()"` (`CmdDlgPlaylistSave`)
    DlgPlaylistSave,
    /// `"playlist.add()"` (`CmdDlgAdd`)
    DlgAdd,
    /// `"playlist.next()"` (`CmdPlaylistNext`)
    PlaylistNext,
    /// `"playlist.previous()"` (`CmdPlaylistPrevious`)
    PlaylistPrevious,
    /// `"playlist.setRandom(true|false)"` (`CmdPlaylistRandom`)
    PlaylistRandom(bool),
    /// `"playlist.setLoop(true|false)"` (`CmdPlaylistLoop`)
    PlaylistLoop(bool),
    /// `"playlist.setRepeat(true|false)"` (`CmdPlaylistRepeat`)
    PlaylistRepeat(bool),
    /// `"playlist.del()"` / `"playtree.del()"` (`CmdPlaytreeDel`)
    PlaytreeDel,
    /// `"playlist.sort()"` / `"playtree.sort()"` (`CmdPlaytreeSort`)
    PlaytreeSort,
    /// `"vlc.fullscreen()"` (`CmdFullscreen`)
    Fullscreen,
    /// `"vlc.play()"` (`CmdPlay`)
    Play,
    /// `"vlc.pause()"` (`CmdPause`)
    Pause,
    /// `"vlc.stop()"` (`CmdStop`)
    Stop,
    /// `"vlc.faster()"` (`CmdFaster`)
    Faster,
    /// `"vlc.slower()"` (`CmdSlower`)
    Slower,
    /// `"vlc.mute()"` (`CmdMute`)
    Mute,
    /// `"vlc.volumeUp()"` (`CmdVolumeUp`)
    VolumeUp,
    /// `"vlc.volumeDown()"` (`CmdVolumeDown`)
    VolumeDown,
    /// `"vlc.minimize()"` (`CmdMinimize`)
    Minimize,
    /// `"vlc.onTop()"` (`CmdOnTop`)
    OnTop,
    /// `"vlc.snapshot()"` (`CmdSnapshot`)
    Snapshot,
    /// `"vlc.toggleRecord()"` (`CmdToggleRecord`)
    ToggleRecord,
    /// `"vlc.nextFrame()"` (`CmdNextFrame`)
    NextFrame,
    /// `"vlc.quit()"` (`CmdQuit`)
    Quit,
    /// `"equalizer.enable()"` / `"equalizer.disable()"` (`CmdSetEqualizer`)
    SetEqualizer(bool),

    /// Composite command list separated by `';'` (`CmdMuxer`).
    Muxer(Vec<Rc<SkinCommand>>),
    /// `<windowId>.setLayout(<layoutId>)` (`CmdLayout`).
    SetLayout {
        window_id: String,
        layout_id: String,
    },
    /// `<windowId>.maximize()` (`CmdMaximize`).
    Maximize { window_id: String },
    /// `<windowId>.unmaximize()` (`CmdUnmaximize`).
    Unmaximize { window_id: String },
    /// `<windowId>.show()` (`CmdShowWindow`).
    ShowWindow { window_id: String },
    /// `<popupId>.show()` (`CmdShowPopup`).
    ShowPopup { popup_id: String },
    /// `<windowId>.hide()` (`CmdHideWindow`).
    HideWindow { window_id: String },
}

/// Variable kind tags passed to `VarManager::get_var` in `interpreter.cpp`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum VarKind {
    Bool,
    Percent,
    List,
    Tree,
}

impl VarKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bool => "bool",
            Self::Percent => "percent",
            Self::List => "list",
            Self::Tree => "tree",
        }
    }
}

/// Boolean variable node (`VarBool` / `VarBoolTrue` / `VarBoolFalse` /
/// `VarBoolAndBool` / `VarBoolOrBool` / `VarNotBool` / window & layout vars).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VarBool {
    /// Constant boolean (`VarBoolTrue`, `VarBoolFalse`).
    Constant(bool),
    /// Named boolean variable registered in `VarManager` (e.g. `"dvd.isActive"`).
    Named(String),
    /// `<windowId>.isVisible`.
    WindowVisible(String),
    /// `<windowId>.isMaximized`.
    WindowMaximized(String),
    /// `<layoutId>.isActive`.
    LayoutActive(String),
    /// Conjunction (`VarBoolAndBool`).
    And(Rc<VarBool>, Rc<VarBool>),
    /// Disjunction (`VarBoolOrBool`).
    Or(Rc<VarBool>, Rc<VarBool>),
    /// Negation (`VarNotBool`).
    Not(Rc<VarBool>),
}

impl VarBool {
    /// Evaluates this boolean expression tree against a `VarManager` and `Theme`.
    pub fn eval(&self, vars: &VarManager, theme: &Theme) -> bool {
        match self {
            Self::Constant(v) => *v,
            Self::Named(name) => vars
                .bool_values
                .get(name)
                .copied()
                .unwrap_or(false),
            Self::WindowVisible(win_id) => theme
                .windows
                .get(win_id)
                .map(|w| w.visible)
                .unwrap_or(false),
            Self::WindowMaximized(win_id) => theme
                .windows
                .get(win_id)
                .map(|w| w.maximized)
                .unwrap_or(false),
            Self::LayoutActive(layout_id) => theme
                .layouts
                .get(layout_id)
                .map(|l| l.active)
                .unwrap_or(false),
            Self::And(lhs, rhs) => lhs.eval(vars, theme) && rhs.eval(vars, theme),
            Self::Or(lhs, rhs) => lhs.eval(vars, theme) || rhs.eval(vars, theme),
            Self::Not(inner) => !inner.eval(vars, theme),
        }
    }
}

/// Percent variable (`VarPercent`).
#[derive(Debug, Clone, PartialEq)]
pub struct VarPercent {
    pub name: String,
    pub value: f32,
}

/// List variable (`VarList`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VarList {
    pub name: String,
    pub items: Vec<String>,
}

/// Tree variable (`VarTree`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VarTree {
    pub name: String,
    pub roots: Vec<String>,
}

/// Dynamic variable stored in `VarManager`.
#[derive(Debug, Clone, PartialEq)]
pub enum SkinVar {
    Bool(Rc<VarBool>),
    Percent(Rc<VarPercent>),
    List(Rc<VarList>),
    Tree(Rc<VarTree>),
}

/// Skin variable & constant registry mirroring `VarManager`.
#[derive(Debug, Default, Clone)]
pub struct VarManager {
    vars: HashMap<String, SkinVar>,
    anonymous_vars: Vec<SkinVar>,
    constants: HashMap<String, String>,
    bool_values: HashMap<String, bool>,
}

impl VarManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_bool(&mut self, name: impl Into<String>, var: Rc<VarBool>, value: bool) {
        let name = name.into();
        self.bool_values.insert(name.clone(), value);
        self.vars.insert(name, SkinVar::Bool(var));
    }

    pub fn set_bool_value(&mut self, name: impl Into<String>, value: bool) {
        self.bool_values.insert(name.into(), value);
    }

    pub fn register_anonymous_bool(&mut self, var: Rc<VarBool>) {
        self.anonymous_vars.push(SkinVar::Bool(var));
    }

    pub fn register_percent(&mut self, name: impl Into<String>, var: Rc<VarPercent>) {
        self.vars.insert(name.into(), SkinVar::Percent(var));
    }

    pub fn register_list(&mut self, name: impl Into<String>, var: Rc<VarList>) {
        self.vars.insert(name.into(), SkinVar::List(var));
    }

    pub fn register_tree(&mut self, name: impl Into<String>, var: Rc<VarTree>) {
        self.vars.insert(name.into(), SkinVar::Tree(var));
    }

    pub fn register_const(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.constants.insert(name.into(), value.into());
    }

    pub fn get_bool_var(&self, name: &str) -> Option<Rc<VarBool>> {
        match self.vars.get(name) {
            Some(SkinVar::Bool(v)) => Some(Rc::clone(v)),
            _ => None,
        }
    }

    pub fn get_percent_var(&self, name: &str) -> Option<Rc<VarPercent>> {
        match self.vars.get(name) {
            Some(SkinVar::Percent(v)) => Some(Rc::clone(v)),
            _ => None,
        }
    }

    pub fn get_list_var(&self, name: &str) -> Option<Rc<VarList>> {
        match self.vars.get(name) {
            Some(SkinVar::List(v)) => Some(Rc::clone(v)),
            _ => None,
        }
    }

    pub fn get_tree_var(&self, name: &str) -> Option<Rc<VarTree>> {
        match self.vars.get(name) {
            Some(SkinVar::Tree(v)) => Some(Rc::clone(v)),
            _ => None,
        }
    }

    pub fn get_const(&self, name: &str) -> Option<&str> {
        self.constants.get(name).map(String::as_str)
    }

    pub fn anonymous_count(&self) -> usize {
        self.anonymous_vars.len()
    }
}

/// Top-level window metadata (`TopWindow`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopWindowInfo {
    pub id: String,
    pub visible: bool,
    pub maximized: bool,
}

/// Layout metadata (`GenericLayout`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutInfo {
    pub id: String,
    pub window_id: String,
    pub active: bool,
}

/// Popup metadata (`Popup`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PopupInfo {
    pub id: String,
}

/// Skin theme model queried and mutated by `Interpreter` (`Theme`).
#[derive(Debug, Clone)]
pub struct Theme {
    pub windows: HashMap<String, TopWindowInfo>,
    pub layouts: HashMap<String, LayoutInfo>,
    pub popups: HashMap<String, PopupInfo>,
    /// Equivalent to `var_InheritBool( getIntf(), "skinned-playlist" )`.
    pub skinned_playlist: bool,
    /// Pool of dynamically constructed commands (`Theme::m_commands`).
    pub commands: Vec<Rc<SkinCommand>>,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            windows: HashMap::new(),
            layouts: HashMap::new(),
            popups: HashMap::new(),
            skinned_playlist: true,
            commands: Vec::new(),
        }
    }
}

impl Theme {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_window(&mut self, id: impl Into<String>, visible: bool, maximized: bool) {
        let id = id.into();
        self.windows.insert(
            id.clone(),
            TopWindowInfo {
                id,
                visible,
                maximized,
            },
        );
    }

    pub fn add_layout(
        &mut self,
        id: impl Into<String>,
        window_id: impl Into<String>,
        active: bool,
    ) {
        let id = id.into();
        self.layouts.insert(
            id.clone(),
            LayoutInfo {
                id,
                window_id: window_id.into(),
                active,
            },
        );
    }

    pub fn add_popup(&mut self, id: impl Into<String>) {
        let id = id.into();
        self.popups.insert(id.clone(), PopupInfo { id });
    }

    pub fn get_window_by_id(&self, id: &str) -> Option<&TopWindowInfo> {
        self.windows.get(id)
    }

    pub fn get_layout_by_id(&self, id: &str) -> Option<&LayoutInfo> {
        self.layouts.get(id)
    }

    pub fn get_popup_by_id(&self, id: &str) -> Option<&PopupInfo> {
        self.popups.get(id)
    }
}

/// Command interpreter for skins2 XML scripts (`Interpreter`).
#[derive(Debug)]
pub struct Interpreter {
    command_map: HashMap<String, Rc<SkinCommand>>,
    pub var_manager: VarManager,
    pub diagnostics: Vec<InterpreterDiagnostic>,
}

impl Default for Interpreter {
    fn default() -> Self {
        Self::new()
    }
}

impl Interpreter {
    /// Constructs a new `Interpreter`, populating the 53 built-in global
    /// commands and registering `"true"` / `"false"` constants in `VarManager`.
    pub fn new() -> Self {
        let mut command_map: HashMap<String, Rc<SkinCommand>> = HashMap::new();

        let builtins: [(&str, SkinCommand); 53] = [
            ("none", SkinCommand::Dummy),
            ("dialogs.changeSkin()", SkinCommand::DlgChangeSkin),
            ("dialogs.fileSimple()", SkinCommand::DlgFileSimple),
            ("dialogs.file()", SkinCommand::DlgFile),
            ("dialogs.directory()", SkinCommand::DlgDirectory),
            ("dialogs.disc()", SkinCommand::DlgDisc),
            ("dialogs.net()", SkinCommand::DlgNet),
            ("dialogs.playlist()", SkinCommand::DlgPlaylist),
            ("dialogs.messages()", SkinCommand::DlgMessages),
            ("dialogs.prefs()", SkinCommand::DlgPrefs),
            ("dialogs.fileInfo()", SkinCommand::DlgFileInfo),
            ("dialogs.streamingWizard()", SkinCommand::DlgStreamingWizard),
            ("dialogs.popup()", SkinCommand::DlgShowPopupMenu),
            ("dialogs.audioPopup()", SkinCommand::DlgShowAudioPopupMenu),
            ("dialogs.videoPopup()", SkinCommand::DlgShowVideoPopupMenu),
            ("dialogs.miscPopup()", SkinCommand::DlgShowMiscPopupMenu),
            ("dvd.nextTitle()", SkinCommand::DvdNextTitle),
            ("dvd.previousTitle()", SkinCommand::DvdPreviousTitle),
            ("dvd.nextChapter()", SkinCommand::DvdNextChapter),
            ("dvd.previousChapter()", SkinCommand::DvdPreviousChapter),
            ("dvd.rootMenu()", SkinCommand::DvdRootMenu),
            ("playlist.load()", SkinCommand::DlgPlaylistLoad),
            ("playlist.save()", SkinCommand::DlgPlaylistSave),
            ("playlist.add()", SkinCommand::DlgAdd),
            ("playlist.next()", SkinCommand::PlaylistNext),
            ("playlist.previous()", SkinCommand::PlaylistPrevious),
            ("playlist.setRandom(true)", SkinCommand::PlaylistRandom(true)),
            ("playlist.setRandom(false)", SkinCommand::PlaylistRandom(false)),
            ("playlist.setLoop(true)", SkinCommand::PlaylistLoop(true)),
            ("playlist.setLoop(false)", SkinCommand::PlaylistLoop(false)),
            ("playlist.setRepeat(true)", SkinCommand::PlaylistRepeat(true)),
            ("playlist.setRepeat(false)", SkinCommand::PlaylistRepeat(false)),
            ("playlist.del()", SkinCommand::PlaytreeDel),
            ("playtree.del()", SkinCommand::PlaytreeDel),
            ("playlist.sort()", SkinCommand::PlaytreeSort),
            ("playtree.sort()", SkinCommand::PlaytreeSort),
            ("vlc.fullscreen()", SkinCommand::Fullscreen),
            ("vlc.play()", SkinCommand::Play),
            ("vlc.pause()", SkinCommand::Pause),
            ("vlc.stop()", SkinCommand::Stop),
            ("vlc.faster()", SkinCommand::Faster),
            ("vlc.slower()", SkinCommand::Slower),
            ("vlc.mute()", SkinCommand::Mute),
            ("vlc.volumeUp()", SkinCommand::VolumeUp),
            ("vlc.volumeDown()", SkinCommand::VolumeDown),
            ("vlc.minimize()", SkinCommand::Minimize),
            ("vlc.onTop()", SkinCommand::OnTop),
            ("vlc.snapshot()", SkinCommand::Snapshot),
            ("vlc.toggleRecord()", SkinCommand::ToggleRecord),
            ("vlc.nextFrame()", SkinCommand::NextFrame),
            ("vlc.quit()", SkinCommand::Quit),
            ("equalizer.enable()", SkinCommand::SetEqualizer(true)),
            ("equalizer.disable()", SkinCommand::SetEqualizer(false)),
        ];

        for (name, cmd) in builtins {
            command_map.insert(name.to_string(), Rc::new(cmd));
        }

        let mut var_manager = VarManager::new();
        var_manager.register_bool("true", Rc::new(VarBool::Constant(true)), true);
        var_manager.register_bool("false", Rc::new(VarBool::Constant(false)), false);

        Self {
            command_map,
            var_manager,
            diagnostics: Vec::new(),
        }
    }

    /// Singleton lifecycle helper matching `Interpreter::instance`.
    pub fn instance(slot: &mut Option<Self>) -> &mut Self {
        slot.get_or_insert_with(Self::new)
    }

    /// Singleton teardown helper matching `Interpreter::destroy`.
    pub fn destroy(slot: &mut Option<Self>) {
        *slot = None;
    }

    /// Returns the number of built-in global commands registered in `command_map`.
    pub fn builtin_command_count(&self) -> usize {
        self.command_map.len()
    }

    fn err(&mut self, msg: impl Into<String>) {
        self.diagnostics
            .push(InterpreterDiagnostic::Error(msg.into()));
    }

    fn warn(&mut self, msg: impl Into<String>) {
        self.diagnostics
            .push(InterpreterDiagnostic::Warning(msg.into()));
    }

    /// Parses an action string and returns the resolved command, storing newly
    /// allocated composite/dynamic commands in `theme.commands`.
    pub fn parse_action(&mut self, action: &str, theme: &mut Theme) -> VlcResult<Rc<SkinCommand>> {
        if let Some(cmd) = self.command_map.get(action) {
            return Ok(Rc::clone(cmd));
        }

        let mut parsed: Option<SkinCommand> = None;

        if action.contains(';') {
            let mut action_list: Vec<Rc<SkinCommand>> = Vec::new();
            let mut right_part = action;
            while let Some(pos) = right_part.find(';') {
                let left_part = right_part[..pos].trim_end_matches([' ', '\t']);
                if let Ok(cmd) = self.parse_action(left_part, theme) {
                    action_list.push(cmd);
                }

                let rest = &right_part[pos..];
                let trimmed_rest = rest.trim_start_matches([' ', '\t', ';']);
                if trimmed_rest.is_empty() {
                    right_part = "";
                    break;
                }
                right_part = trimmed_rest;
            }
            if let Ok(cmd) = self.parse_action(right_part, theme) {
                action_list.push(cmd);
            }
            parsed = Some(SkinCommand::Muxer(action_list));
        } else if let Some(left_pos) = action.find(".setLayout(") {
            let window_id = &action[..left_pos];
            let layout_start = left_pos + ".setLayout(".len();
            if let Some(rel_right) = action[layout_start..].find(')') {
                let layout_id = &action[layout_start..layout_start + rel_right];
                let win_exists = theme.get_window_by_id(window_id).is_some();
                let layout_win = theme
                    .get_layout_by_id(layout_id)
                    .map(|l| l.window_id.clone());

                if !win_exists {
                    self.err(format!("unknown window ({window_id})"));
                } else if layout_win.is_none() {
                    self.err(format!("unknown layout ({layout_id})"));
                } else if layout_win.as_deref() != Some(window_id) {
                    self.err(format!(
                        "layout {layout_id} is not associated to window {window_id}"
                    ));
                } else {
                    parsed = Some(SkinCommand::SetLayout {
                        window_id: window_id.to_string(),
                        layout_id: layout_id.to_string(),
                    });
                }
            } else {
                self.err(format!("malformed setLayout action: {action}"));
            }
        } else if let Some(left_pos) = action.find(".maximize()") {
            let window_id = &action[..left_pos];
            if theme.get_window_by_id(window_id).is_none() {
                self.err(format!("unknown window ({window_id})"));
            } else {
                parsed = Some(SkinCommand::Maximize {
                    window_id: window_id.to_string(),
                });
            }
        } else if let Some(left_pos) = action.find(".unmaximize()") {
            let window_id = &action[..left_pos];
            if theme.get_window_by_id(window_id).is_none() {
                self.err(format!("unknown window ({window_id})"));
            } else {
                parsed = Some(SkinCommand::Unmaximize {
                    window_id: window_id.to_string(),
                });
            }
        } else if let Some(left_pos) = action.find(".show()") {
            let window_id = &action[..left_pos];
            if window_id == "playlist_window" && !theme.skinned_playlist {
                let mut list = vec![Rc::new(SkinCommand::DlgPlaylist)];
                if theme.get_window_by_id(window_id).is_some() {
                    list.push(Rc::new(SkinCommand::HideWindow {
                        window_id: window_id.to_string(),
                    }));
                }
                parsed = Some(SkinCommand::Muxer(list));
            } else if theme.get_window_by_id(window_id).is_some() {
                parsed = Some(SkinCommand::ShowWindow {
                    window_id: window_id.to_string(),
                });
            } else if theme.get_popup_by_id(window_id).is_some() {
                parsed = Some(SkinCommand::ShowPopup {
                    popup_id: window_id.to_string(),
                });
            } else {
                self.err(format!("unknown window or popup ({window_id})"));
            }
        } else if let Some(left_pos) = action.find(".hide()") {
            let window_id = &action[..left_pos];
            if window_id == "playlist_window" && !theme.skinned_playlist {
                let mut list = vec![Rc::new(SkinCommand::DlgPlaylist)];
                if theme.get_window_by_id(window_id).is_some() {
                    list.push(Rc::new(SkinCommand::HideWindow {
                        window_id: window_id.to_string(),
                    }));
                }
                parsed = Some(SkinCommand::Muxer(list));
            } else if theme.get_window_by_id(window_id).is_some() {
                parsed = Some(SkinCommand::HideWindow {
                    window_id: window_id.to_string(),
                });
            } else {
                self.err(format!("unknown window ({window_id})"));
            }
        }

        if let Some(cmd) = parsed {
            let rc = Rc::new(cmd);
            theme.commands.push(Rc::clone(&rc));
            Ok(rc)
        } else {
            self.warn(format!("unknown action: {action}"));
            Err(VlcError::InvalidArg(format!("unknown action: {action}")))
        }
    }

    /// Parses and resolves a boolean expression (`and`, `or`, `not`, parentheses,
    /// `VarManager` bool vars, `.isVisible`, `.isMaximized`, `.isActive`).
    pub fn get_var_bool(&mut self, name: &str, theme: &Theme) -> VlcResult<Rc<VarBool>> {
        let tokens = tokenize_rpn(name);
        let mut var_stack: Vec<Rc<VarBool>> = Vec::new();

        for token in tokens {
            match token.as_str() {
                "and" => {
                    let Some(var1) = var_stack.pop() else {
                        self.err(format!("invalid boolean expression: {name}"));
                        return Err(VlcError::InvalidArg(name.to_string()));
                    };
                    let Some(var2) = var_stack.pop() else {
                        self.err(format!("invalid boolean expression: {name}"));
                        return Err(VlcError::InvalidArg(name.to_string()));
                    };
                    let new_var = Rc::new(VarBool::And(var1, var2));
                    var_stack.push(Rc::clone(&new_var));
                    self.var_manager.register_anonymous_bool(new_var);
                }
                "or" => {
                    let Some(var1) = var_stack.pop() else {
                        self.err(format!("invalid boolean expression: {name}"));
                        return Err(VlcError::InvalidArg(name.to_string()));
                    };
                    let Some(var2) = var_stack.pop() else {
                        self.err(format!("invalid boolean expression: {name}"));
                        return Err(VlcError::InvalidArg(name.to_string()));
                    };
                    let new_var = Rc::new(VarBool::Or(var1, var2));
                    var_stack.push(Rc::clone(&new_var));
                    self.var_manager.register_anonymous_bool(new_var);
                }
                "not" => {
                    let Some(var) = var_stack.pop() else {
                        self.err(format!("invalid boolean expression: {name}"));
                        return Err(VlcError::InvalidArg(name.to_string()));
                    };
                    let new_var = Rc::new(VarBool::Not(var));
                    var_stack.push(Rc::clone(&new_var));
                    self.var_manager.register_anonymous_bool(new_var);
                }
                _ => {
                    // Check VarManager first so built-in vars (e.g. "dvd.isActive")
                    // take precedence over layoutId.isActive collisions.
                    if let Some(var) = self.var_manager.get_bool_var(&token) {
                        var_stack.push(var);
                    } else if let Some(left_pos) = token.find(".isVisible") {
                        let window_id = &token[..left_pos];
                        if theme.get_window_by_id(window_id).is_some() {
                            var_stack.push(Rc::new(VarBool::WindowVisible(
                                window_id.to_string(),
                            )));
                        } else {
                            self.err(format!("unknown window ({window_id})"));
                            return Err(VlcError::NotFound(window_id.to_string()));
                        }
                    } else if let Some(left_pos) = token.find(".isMaximized") {
                        let window_id = &token[..left_pos];
                        if theme.get_window_by_id(window_id).is_some() {
                            var_stack.push(Rc::new(VarBool::WindowMaximized(
                                window_id.to_string(),
                            )));
                        } else {
                            self.err(format!("unknown window ({window_id})"));
                            return Err(VlcError::NotFound(window_id.to_string()));
                        }
                    } else if let Some(left_pos) = token.find(".isActive") {
                        let layout_id = &token[..left_pos];
                        if theme.get_layout_by_id(layout_id).is_some() {
                            var_stack.push(Rc::new(VarBool::LayoutActive(
                                layout_id.to_string(),
                            )));
                        } else {
                            self.err(format!("unknown layout ({layout_id})"));
                            return Err(VlcError::NotFound(layout_id.to_string()));
                        }
                    } else {
                        self.err(format!("cannot resolve boolean variable: {token}"));
                        return Err(VlcError::NoVar);
                    }
                }
            }
        }

        if var_stack.len() != 1 {
            self.err(format!("invalid boolean expression: {name}"));
            return Err(VlcError::InvalidArg(name.to_string()));
        }

        Ok(var_stack.pop().expect("stack length checked to be 1"))
    }

    /// Returns the percent variable corresponding to `name`.
    pub fn get_var_percent(&self, name: &str, _theme: &Theme) -> Option<Rc<VarPercent>> {
        self.var_manager.get_percent_var(name)
    }

    /// Returns the list variable corresponding to `name`.
    pub fn get_var_list(&self, name: &str, _theme: &Theme) -> Option<Rc<VarList>> {
        self.var_manager.get_list_var(name)
    }

    /// Returns the tree variable corresponding to `name`.
    pub fn get_var_tree(&self, name: &str, _theme: &Theme) -> Option<Rc<VarTree>> {
        self.var_manager.get_tree_var(name)
    }

    /// Resolves `value` if it names a registered constant; otherwise returns
    /// `value` as-is.
    pub fn get_constant(&self, value: &str) -> String {
        match self.var_manager.get_const(value) {
            Some(v) if !v.is_empty() => v.to_string(),
            _ => value.to_string(),
        }
    }
}

/// Precedence predicate matching VLC `ExprEvaluator::hasPrecedency`.
fn has_precedency(op1: &str, op2: &str) -> bool {
    match op1 {
        "(" => true,
        "and" => op2 == "or" || op2 == "not",
        "or" => op2 == "not",
        _ => false,
    }
}

/// Shunting-yard RPN tokenizer matching VLC `ExprEvaluator::parse`.
fn tokenize_rpn(expr: &str) -> Vec<String> {
    let bytes = expr.as_bytes();
    let mut stack: Vec<String> = Vec::new();
    let mut op_stack: Vec<String> = Vec::new();
    let mut begin = 0usize;

    while begin < bytes.len() {
        while begin < bytes.len() && bytes[begin] == b' ' {
            begin += 1;
        }
        if begin >= bytes.len() {
            break;
        }

        if bytes[begin] == b'(' {
            op_stack.push("(".to_string());
            begin += 1;
        } else if bytes[begin] == b')' {
            while let Some(last_op) = op_stack.pop() {
                if last_op == "(" {
                    break;
                }
                stack.push(last_op);
            }
            begin += 1;
        } else {
            let mut end = begin;
            while end < bytes.len() && bytes[end] != b' ' && bytes[end] != b')' {
                end += 1;
            }
            let token = &expr[begin..end];
            begin = end;

            if token == "not" || token == "or" || token == "and" {
                while let Some(top) = op_stack.last() {
                    if has_precedency(token, top) {
                        let last_op = op_stack.pop().expect("top existed");
                        stack.push(last_op);
                    } else {
                        break;
                    }
                }
                op_stack.push(token.to_string());
            } else {
                stack.push(token.to_string());
            }
        }
    }

    while let Some(last_op) = op_stack.pop() {
        stack.push(last_op);
    }

    stack
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registers_all_builtin_commands_and_constants() {
        let mut slot = None;
        let interp = Interpreter::instance(&mut slot);
        assert_eq!(interp.builtin_command_count(), 53);

        let mut theme = Theme::new();
        assert_eq!(
            *interp.parse_action("none", &mut theme).unwrap(),
            SkinCommand::Dummy
        );
        assert_eq!(
            *interp
                .parse_action("playlist.setRandom(true)", &mut theme)
                .unwrap(),
            SkinCommand::PlaylistRandom(true)
        );
        assert_eq!(
            *interp
                .parse_action("equalizer.disable()", &mut theme)
                .unwrap(),
            SkinCommand::SetEqualizer(false)
        );
        assert_eq!(
            *interp.parse_action("playtree.del()", &mut theme).unwrap(),
            SkinCommand::PlaytreeDel
        );

        let t = interp.get_var_bool("true", &theme).unwrap();
        let f = interp.get_var_bool("false", &theme).unwrap();
        assert!(t.eval(&interp.var_manager, &theme));
        assert!(!f.eval(&interp.var_manager, &theme));

        interp.var_manager.register_const("SKIN_VER", "2.0");
        assert_eq!(interp.get_constant("SKIN_VER"), "2.0");
        assert_eq!(interp.get_constant("literal"), "literal");

        Interpreter::destroy(&mut slot);
        assert!(slot.is_none());
    }

    #[test]
    fn parses_muxed_layout_and_window_actions() {
        let mut interp = Interpreter::new();
        let mut theme = Theme::new();
        theme.add_window("main_win", true, false);
        theme.add_window("other_win", false, false);
        theme.add_layout("compact", "main_win", true);
        theme.add_popup("ctx_menu");

        let cmd = interp
            .parse_action(
                "vlc.play() ; main_win.setLayout(compact) ; ctx_menu.show(); ",
                &mut theme,
            )
            .unwrap();

        match cmd.as_ref() {
            SkinCommand::Muxer(items) => {
                assert_eq!(items.len(), 3);
                assert_eq!(*items[0], SkinCommand::Play);
                assert_eq!(
                    *items[1],
                    SkinCommand::SetLayout {
                        window_id: "main_win".to_string(),
                        layout_id: "compact".to_string(),
                    }
                );
                assert_eq!(
                    *items[2],
                    SkinCommand::ShowPopup {
                        popup_id: "ctx_menu".to_string(),
                    }
                );
            }
            other => panic!("expected Muxer, got {other:?}"),
        }

        // Layout belonging to another window must fail with diagnostic error.
        assert!(interp
            .parse_action("other_win.setLayout(compact)", &mut theme)
            .is_err());

        // Non-skinned playlist window fallback spawns DlgPlaylist + HideWindow.
        theme.skinned_playlist = false;
        theme.add_window("playlist_window", true, false);
        let pl_cmd = interp
            .parse_action("playlist_window.show()", &mut theme)
            .unwrap();
        assert_eq!(
            *pl_cmd,
            SkinCommand::Muxer(vec![
                Rc::new(SkinCommand::DlgPlaylist),
                Rc::new(SkinCommand::HideWindow {
                    window_id: "playlist_window".to_string()
                }),
            ])
        );
    }

    #[test]
    fn resolves_and_evaluates_boolean_expressions_and_precedence() {
        let mut interp = Interpreter::new();
        let mut theme = Theme::new();
        theme.add_window("main", true, false);
        // Layout intentionally named "dvd" to test VarManager precedence over ".isActive"
        theme.add_layout("dvd", "main", false);
        interp.var_manager.register_bool(
            "dvd.isActive",
            Rc::new(VarBool::Named("dvd.isActive".to_string())),
            true,
        );

        let expr = interp
            .get_var_bool("not false and (main.isVisible and not main.isMaximized)", &theme)
            .unwrap();
        assert!(expr.eval(&interp.var_manager, &theme));

        // Built-in "dvd.isActive" resolves from VarManager (true), not layout "dvd" (false).
        let dvd_expr = interp.get_var_bool("dvd.isActive", &theme).unwrap();
        assert!(dvd_expr.eval(&interp.var_manager, &theme));

        // Unbalanced / invalid expressions return errors.
        assert!(interp.get_var_bool("and true", &theme).is_err());
        assert!(interp.get_var_bool("unknown.isVisible", &theme).is_err());
        assert!(interp.get_var_bool("", &theme).is_err());
    }

    #[test]
    fn retrieves_percent_list_and_tree_variables() {
        let mut interp = Interpreter::new();
        let theme = Theme::new();

        interp.var_manager.register_percent(
            "volume",
            Rc::new(VarPercent {
                name: "volume".to_string(),
                value: 0.75,
            }),
        );
        interp.var_manager.register_list(
            "audio.tracks",
            Rc::new(VarList {
                name: "audio.tracks".to_string(),
                items: vec!["English".to_string()],
            }),
        );
        interp.var_manager.register_tree(
            "playlist",
            Rc::new(VarTree {
                name: "playlist".to_string(),
                roots: vec!["Root".to_string()],
            }),
        );

        assert_eq!(interp.get_var_percent("volume", &theme).unwrap().value, 0.75);
        assert_eq!(
            interp.get_var_list("audio.tracks", &theme).unwrap().items,
            vec!["English".to_string()]
        );
        assert_eq!(
            interp.get_var_tree("playlist", &theme).unwrap().roots,
            vec!["Root".to_string()]
        );
        assert!(interp.get_var_percent("missing", &theme).is_none());
    }
}
