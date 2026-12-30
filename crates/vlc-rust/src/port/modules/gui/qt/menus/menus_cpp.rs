//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/menus/menus.cpp` (and its
//! companion declarations in `modules/gui/qt/menus/menus.hpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/qt/menus/menus.cpp`
//! - Copyright (C) 2006-2011 the VideoLAN team
//! - Authors: Clément Stenac, Jean-Baptiste Kempf, Jean-Philippe André
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//!
//! This module provides a 100% safe, self-contained pure-Rust representation of
//! VLC's Qt menu bar, dynamic submenus (Audio, Video, Subtitle, Navigation,
//! View, Tools, Media/File, Help), context/popup menus, checkable list menus,
//! action targets (`DialogsProvider`, `PlayerController`, `PlaylistController`),
//! and interface/player state bindings.

use std::collections::HashMap;

use crate::prelude::*;

/// Standard VLC interface text constants referenced by `menus.cpp` (`vlc_intf_strings.h`).
pub const I_OP_OPF: &str = "Open &File...";
pub const I_OP_OPDIR: &str = "Open &Folder...";
pub const I_PL_SAVE: &str = "Save Play&list to File...";
pub const I_MENU_INFO: &str = "&Media Information";
pub const I_MENU_CODECINFO: &str = "&Codec Information";
pub const I_MENU_VLM: &str = "&VLM Configurator";
pub const I_MENU_MSG: &str = "&Messages";
pub const I_MENU_BOOKMARK: &str = "Custom &Bookmarks";
pub const I_MENU_ABOUT: &str = "&About";
pub const I_MENU_GOTOTIME: &str = "Jump to Specific &Time";

/// Bitmask for `MainCtx::MAININTERFACE_MODE_PLAYER`.
pub const MAININTERFACE_MODE_PLAYER: u32 = 1 << 0;

/// VLC variable flags (`VLC_VAR_ISCOMMAND`).
pub const VLC_VAR_ISCOMMAND: u32 = 0x0020;

/// Default limit for `MLRecentMediaModel::setLimit(10)`.
pub const RECENT_MEDIA_LIMIT: usize = 10;

/// SVG icon resource paths used by `menus.cpp`.
pub mod icons {
    pub const FILE: &str = ":/menu/file.svg";
    pub const FOLDER: &str = ":/menu/folder.svg";
    pub const DISC: &str = ":/menu/disc.svg";
    pub const NETWORK: &str = ":/menu/network.svg";
    pub const CAPTURE_CARD: &str = ":/menu/capture-card.svg";
    pub const STREAM: &str = ":/menu/stream.svg";
    pub const EXIT: &str = ":/menu/exit.svg";
    pub const OPTIONS: &str = ":/menu/ic_fluent_options.svg";
    pub const INFO: &str = ":/menu/info.svg";
    pub const MESSAGES: &str = ":/menu/messages.svg";
    pub const PREFERENCES: &str = ":/menu/preferences.svg";
    pub const PLAYLIST: &str = ":/menu/ic_playlist.svg";
    pub const VOLUME_HIGH: &str = ":/menu/volume-high.svg";
    pub const VOLUME_LOW: &str = ":/menu/volume-low.svg";
    pub const VOLUME_MUTED: &str = ":/menu/volume-muted.svg";
    pub const HELP: &str = ":/menu/help.svg";
    pub const PLAY_FILLED: &str = ":/menu/ic_fluent_play_filled.svg";
    pub const PAUSE_FILLED: &str = ":/menu/ic_pause_filled.svg";
    pub const STOP: &str = ":/menu/ic_fluent_stop.svg";
    pub const PREVIOUS: &str = ":/menu/ic_fluent_previous.svg";
    pub const NEXT: &str = ":/menu/ic_fluent_next.svg";
    pub const RECORD: &str = ":/menu/ic_fluent_record.svg";
    pub const FAST_FORWARD: &str = ":/menu/ic_fluent_fast_forward.svg";
    pub const REWIND: &str = ":/menu/ic_fluent_rewind.svg";
    pub const SKIP_FORWARD_10: &str = ":/menu/ic_fluent_skip_forward_10.svg";
    pub const SKIP_BACK_10: &str = ":/menu/ic_fluent_skip_back_10.svg";
}

/// Platform menu behavior flags (matching `#ifndef __APPLE__` guards in `menus.cpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MenuPlatformConfig {
    /// macOS does not display icons on standard menu items and applies `QAction::MenuRole`.
    pub is_apple: bool,
    /// Compile-time `ENABLE_VLM` equivalent.
    pub enable_vlm: bool,
    /// Compile-time `UPDATE_CHECK` equivalent.
    pub enable_update_check: bool,
}

impl MenuPlatformConfig {
    pub const fn standard() -> Self {
        Self {
            is_apple: false,
            enable_vlm: true,
            enable_update_check: true,
        }
    }

    pub const fn apple() -> Self {
        Self {
            is_apple: true,
            enable_vlm: true,
            enable_update_check: true,
        }
    }
}

/// Mirrors `QAction::MenuRole`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MenuRole {
    #[default]
    NoRole,
    PreferencesRole,
    AboutRole,
    QuitRole,
}

/// Mirrors `QActionGroup::ExclusionPolicy`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ExclusionPolicy {
    #[default]
    None,
    Exclusive,
    ExclusiveOptional,
}

/// Mirrors `QWindow::Visibility` subset used in `ViewMenu`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowVisibility {
    #[default]
    Windowed,
    Minimized,
    Maximized,
    FullScreen,
}

/// Mirrors `PlayerController::PlayingState`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlayingState {
    #[default]
    Stopped,
    Playing,
    Paused,
}

/// Mirrors `PlaylistController::MediaStopAction`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MediaStopAction {
    #[default]
    Continue,
    Exit,
}

/// Target controller for a menu action (`THEDP`, `THEMIM`, `THEMPL`, `MainCtx`, etc.).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ActionTarget {
    DialogsProvider,
    PlayerController,
    PlaylistController,
    MainCtx,
    SidePanelCtx,
    SysTray,
    UpdateModel,
    VlcObject,
    MenuAction,
}

/// Semantic command bound to a menu action in `menus.cpp`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum MenuCommand {
    // DialogsProvider (`THEDP`)
    SimpleOpenDialog,
    OpenFileDialog,
    PlOpenDir,
    OpenDiscDialog,
    OpenNetDialog,
    OpenCaptureDialog,
    OpenUrlDialog,
    SavePlayingToPlaylist,
    OpenAndTranscodingDialogs,
    OpenAndStreamingDialogs,
    Quit,
    ExtendedDialog,
    SynchroDialog,
    MediaInfoDialog,
    MediaCodecDialog,
    VlmDialog,
    EpgDialog,
    MessagesDialog,
    PluginDialog,
    ShowToolbarEditorDialog,
    PrefsDialog,
    LoadSubtitlesFile,
    HelpDialog,
    AboutDialog,
    GotoTimeDialog,

    // PlaylistController (`THEMPL`)
    SetMediaStopActionOnExit,
    TogglePlayOrOpenFile,
    TogglePlayPause,
    Stop,
    Prev,
    Next,

    // PlayerController (`THEMIM`)
    SetVolumeUp,
    SetVolumeDown,
    ToggleMuted,
    Snapshot,
    TitlePrev,
    TitleNext,
    ChapterPrev,
    ChapterNext,
    ToggleRecord,
    Faster,
    LittleFaster,
    NormalRate,
    LittleSlower,
    Slower,
    JumpFwd,
    JumpBwd,
    BoolProperty(String),

    // MainCtx / SidePanelCtx / SysTray / UpdateModel / VLC variable
    TogglePlayqueueVisible,
    TogglePlayqueueDocked,
    ToggleAlwaysOnTop,
    TogglePlayerView,
    ToggleInterfaceFullScreen,
    ToggleMinimalView,
    ToggleGridView,
    ToggleSystrayUpdateMenu,
    CheckUpdate,
    TriggerVarCallback(String),
    NoOp,
}

/// Representation of a `QAction` created by `menus.cpp`.
#[derive(Debug, Clone, PartialEq)]
pub struct MenuAction {
    pub text: String,
    pub icon: Option<String>,
    pub shortcut: Option<String>,
    pub role: MenuRole,
    pub target: ActionTarget,
    pub command: MenuCommand,
    pub checkable: bool,
    pub checked: bool,
    pub enabled: bool,
    pub visible: bool,
    pub data: Option<String>,
    pub property_name: Option<String>,
}

impl MenuAction {
    pub fn new(text: impl Into<String>, target: ActionTarget, command: MenuCommand) -> Self {
        Self {
            text: text.into(),
            icon: None,
            shortcut: None,
            role: MenuRole::NoRole,
            target,
            command,
            checkable: false,
            checked: false,
            enabled: true,
            visible: true,
            data: None,
            property_name: None,
        }
    }
}

/// Representation of a `CheckableListMenu` backed by a `VarChoiceModel`.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckableListMenuSpec {
    pub title: String,
    pub exclusion_policy: ExclusionPolicy,
    pub items: Vec<ChoiceEntry>,
    pub tear_off_enabled: bool,
}

/// An entry in a `VLCVarChoiceModel` or player list model.
#[derive(Debug, Clone, PartialEq)]
pub struct ChoiceEntry {
    pub id: i64,
    pub label: String,
    pub checked: bool,
}

impl ChoiceEntry {
    pub fn new(id: i64, label: impl Into<String>, checked: bool) -> Self {
        Self {
            id,
            label: label.into(),
            checked,
        }
    }
}

/// Model mirroring `VLCVarChoiceModel` / `PlayerController` list models.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VarChoiceModel {
    pub var_name: String,
    pub entries: Vec<ChoiceEntry>,
}

impl VarChoiceModel {
    pub fn new(var_name: impl Into<String>, entries: Vec<ChoiceEntry>) -> Self {
        Self {
            var_name: var_name.into(),
            entries,
        }
    }

    pub fn row_count(&self) -> usize {
        self.entries.len()
    }
}

/// Nodes contained inside a `VlcMenu`.
#[derive(Debug, Clone, PartialEq)]
pub enum MenuItem {
    Action(MenuAction),
    Submenu(Box<VlcMenu>),
    CheckableList(CheckableListMenuSpec),
    Separator,
}

/// Pure-Rust representation of `VLCMenu` / `QMenu`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcMenu {
    pub title: String,
    pub items: Vec<MenuItem>,
    pub enabled: bool,
    pub tear_off_enabled: bool,
    pub popup_shown: bool,
    pub data: Option<String>,
}

impl VlcMenu {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            items: Vec::new(),
            enabled: true,
            tear_off_enabled: false,
            popup_shown: false,
            data: None,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn add_separator(&mut self) {
        self.items.push(MenuItem::Separator);
    }

    pub fn add_action(&mut self, action: MenuAction) -> usize {
        let idx = self.items.len();
        self.items.push(MenuItem::Action(action));
        idx
    }

    pub fn add_submenu(&mut self, submenu: VlcMenu) -> usize {
        let idx = self.items.len();
        self.items.push(MenuItem::Submenu(Box::new(submenu)));
        idx
    }

    pub fn add_checkable_list(&mut self, spec: CheckableListMenuSpec) -> usize {
        let idx = self.items.len();
        self.items.push(MenuItem::CheckableList(spec));
        idx
    }

    pub fn set_tear_off_enabled(&mut self, enabled: bool) {
        self.tear_off_enabled = enabled;
    }

    pub fn popup(&mut self) {
        self.popup_shown = true;
    }

    /// Finds the first action with matching `text` recursively.
    pub fn find_action(&self, text: &str) -> Option<&MenuAction> {
        for item in &self.items {
            match item {
                MenuItem::Action(a) if a.text == text => return Some(a),
                MenuItem::Submenu(sub) => {
                    if let Some(found) = sub.find_action(text) {
                        return Some(found);
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// Finds a direct submenu by title.
    pub fn find_submenu(&self, title: &str) -> Option<&VlcMenu> {
        self.items.iter().find_map(|item| match item {
            MenuItem::Submenu(sub) if sub.title == title => Some(sub.as_ref()),
            _ => None,
        })
    }

    /// Counts direct `MenuItem::Action` items.
    pub fn action_count(&self) -> usize {
        self.items
            .iter()
            .filter(|i| matches!(i, MenuItem::Action(_)))
            .count()
    }

    /// Counts direct submenus (`Submenu` + `CheckableList`).
    pub fn submenu_count(&self) -> usize {
        self.items
            .iter()
            .filter(|i| matches!(i, MenuItem::Submenu(_) | MenuItem::CheckableList(_)))
            .count()
    }
}

/// Side-panel state (`SidePanelCtx`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SidePanelState {
    pub visible: bool,
    pub docked: bool,
}

/// Main interface context state (`MainCtx`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MainCtxState {
    pub has_media_library: bool,
    pub has_systray: bool,
    pub playqueue_panel: SidePanelState,
    pub interface_always_on_top: bool,
    pub main_interface_modes: u32,
    pub interface_visibility: WindowVisibility,
    pub minimal_view: bool,
    pub grid_view: bool,
    pub color_scheme: VarChoiceModel,
    pub recent_media: Vec<String>,
    pub bookmarks: Vec<String>,
}

/// Player controller state (`THEMIM` / `PlayerController`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlayerControllerState {
    pub has_input: bool,
    pub has_vout: bool,
    pub has_video_output: bool,
    pub playing_state: PlayingState,
    pub has_titles: bool,
    pub has_chapters: bool,
    pub fullscreen: bool,
    pub autoscale: bool,
    pub wallpaper_mode: bool,
    pub audio_tracks: VarChoiceModel,
    pub audio_devices: VarChoiceModel,
    pub audio_mix_mode: VarChoiceModel,
    pub audio_stereo_mode: VarChoiceModel,
    pub audio_visualizations: VarChoiceModel,
    pub subtitle_tracks: VarChoiceModel,
    pub video_tracks: VarChoiceModel,
    pub video_stereo_mode: VarChoiceModel,
    pub zoom: VarChoiceModel,
    pub aspect_ratio: VarChoiceModel,
    pub crop: VarChoiceModel,
    pub fit: VarChoiceModel,
    pub deinterlace: VarChoiceModel,
    pub deinterlace_mode: VarChoiceModel,
    pub titles: VarChoiceModel,
    pub chapters: VarChoiceModel,
    pub programs: VarChoiceModel,
}

/// Playlist controller state (`THEMPL` / `PlaylistController`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlaylistControllerState {
    pub empty: bool,
    pub media_stop_action: MediaStopAction,
}

/// Extensions manager state (`ExtensionsManager`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtensionsManagerState {
    pub loaded: bool,
    pub cannot_load: bool,
    pub extension_entries: Vec<String>,
}

impl ExtensionsManagerState {
    pub fn load_extensions(&mut self) {
        if !self.cannot_load {
            self.loaded = true;
        }
    }

    pub fn populate_menu(&self, menu: &mut VlcMenu) {
        for name in &self.extension_entries {
            menu.add_action(MenuAction::new(
                name.clone(),
                ActionTarget::MenuAction,
                MenuCommand::NoOp,
            ));
        }
    }
}

/// Persistent static `RendererMenu` state (`VLCMenuBar::rendererMenu`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RendererMenuState {
    pub renderers: Vec<String>,
}

impl RendererMenuState {
    pub fn to_menu(&self) -> VlcMenu {
        let mut menu = VlcMenu::new("&Renderer");
        menu.add_action(MenuAction {
            text: "<Local>".to_string(),
            icon: None,
            shortcut: None,
            role: MenuRole::NoRole,
            target: ActionTarget::MenuAction,
            command: MenuCommand::NoOp,
            checkable: true,
            checked: self.renderers.is_empty(),
            enabled: true,
            visible: true,
            data: None,
            property_name: None,
        });
        for renderer in &self.renderers {
            menu.add_action(MenuAction::new(
                renderer.clone(),
                ActionTarget::MenuAction,
                MenuCommand::NoOp,
            ));
        }
        menu
    }
}

/// Aggregated Qt interface context (`qt_intf_t *`) passed to `VLCMenuBar` builders.
#[derive(Debug, Clone, Default)]
pub struct QtIntfContext {
    pub platform: MenuPlatformConfig,
    pub b_is_dialog_provider: bool,
    pub mi: Option<MainCtxState>,
    pub player: PlayerControllerState,
    pub playlist: PlaylistControllerState,
    pub extensions: ExtensionsManagerState,
    pub variables: HashMap<String, VlcValue>,
    pub variable_types: HashMap<String, u32>,
    pub var_choices: HashMap<String, VarChoiceModel>,
}

impl QtIntfContext {
    pub fn new() -> Self {
        Self {
            platform: MenuPlatformConfig::standard(),
            ..Self::default()
        }
    }

    pub fn inherit_bool(&self, name: &str) -> bool {
        matches!(self.variables.get(name), Some(VlcValue::Bool(true)))
    }

    pub fn var_type(&self, name: &str) -> u32 {
        self.variable_types.get(name).copied().unwrap_or(0)
    }

    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue, flags: u32) {
        let key = name.into();
        self.variables.insert(key.clone(), value);
        self.variable_types.insert(key, flags);
    }

    pub fn var_choice_model(&self, name: &str) -> VarChoiceModel {
        self.var_choices
            .get(name)
            .cloned()
            .unwrap_or_else(|| VarChoiceModel::new(name, Vec::new()))
    }

    /// Mirrors `var_TriggerCallback` when checking command-flagged variables.
    pub fn trigger_var_callback(&self, name: &str) -> VlcResult<()> {
        if self.var_type(name) & VLC_VAR_ISCOMMAND == 0 {
            return Err(VlcError::NoVar);
        }
        Ok(())
    }
}

/// Mirrors `addDPStaticEntry` in `menus.cpp`.
pub fn add_dp_static_entry(
    menu: &mut VlcMenu,
    platform: MenuPlatformConfig,
    text: impl Into<String>,
    icon: Option<&str>,
    command: MenuCommand,
    shortcut: Option<&str>,
    role: MenuRole,
) -> usize {
    let mut action = MenuAction::new(text, ActionTarget::DialogsProvider, command);
    if !platform.is_apple {
        if let Some(ic) = icon.filter(|s| !s.is_empty()) {
            action.icon = Some(ic.to_string());
        }
    }
    if let Some(sc) = shortcut.filter(|s| !s.is_empty()) {
        action.shortcut = Some(sc.to_string());
    }
    if platform.is_apple {
        action.role = role;
    }
    menu.add_action(action)
}

/// Mirrors `addMIMStaticEntry` in `menus.cpp`.
pub fn add_mim_static_entry(
    menu: &mut VlcMenu,
    platform: MenuPlatformConfig,
    text: impl Into<String>,
    icon: Option<&str>,
    command: MenuCommand,
) -> usize {
    let mut action = MenuAction::new(text, ActionTarget::PlayerController, command);
    if !platform.is_apple {
        if let Some(ic) = icon.filter(|s| !s.is_empty()) {
            action.icon = Some(ic.to_string());
        }
    }
    menu.add_action(action)
}

/// Mirrors `addMPLStaticEntry` in `menus.cpp`.
pub fn add_mpl_static_entry(
    menu: &mut VlcMenu,
    platform: MenuPlatformConfig,
    text: impl Into<String>,
    icon: Option<&str>,
    command: MenuCommand,
) -> usize {
    let mut action = MenuAction::new(text, ActionTarget::PlaylistController, command);
    if !platform.is_apple {
        if let Some(ic) = icon.filter(|s| !s.is_empty()) {
            action.icon = Some(ic.to_string());
        }
    }
    menu.add_action(action)
}

fn make_boolean_property_action(
    text: impl Into<String>,
    property_name: &str,
    checked: bool,
    enabled: bool,
) -> MenuAction {
    MenuAction {
        text: text.into(),
        icon: None,
        shortcut: None,
        role: MenuRole::NoRole,
        target: ActionTarget::PlayerController,
        command: MenuCommand::BoolProperty(property_name.to_string()),
        checkable: true,
        checked,
        enabled,
        visible: true,
        data: None,
        property_name: Some(property_name.to_string()),
    }
}

/// Pure-Rust port of `VLCMenuBar` (`menus.hpp` / `menus.cpp`).
#[derive(Debug, Clone, Default)]
pub struct VlcMenuBar {
    /// Mirrors static `VLCMenuBar::rendererMenu`.
    pub renderer_menu: Option<RendererMenuState>,
}

impl VlcMenuBar {
    pub fn new() -> Self {
        Self {
            renderer_menu: None,
        }
    }

    /// Mirrors `VLCMenuBar::freeRendererMenu()`.
    pub fn free_renderer_menu(&mut self) {
        self.renderer_menu = None;
    }

    /// Media (File) Menu: opening, streaming and quit.
    pub fn file_menu(p_intf: &QtIntfContext, menu: &mut VlcMenu) {
        let plat = p_intf.platform;
        add_dp_static_entry(
            menu,
            plat,
            I_OP_OPF,
            Some(icons::FILE),
            MenuCommand::SimpleOpenDialog,
            Some("Ctrl+O"),
            MenuRole::NoRole,
        );
        add_dp_static_entry(
            menu,
            plat,
            "&Open Multiple Files...",
            Some(icons::FILE),
            MenuCommand::OpenFileDialog,
            Some("Ctrl+Shift+O"),
            MenuRole::NoRole,
        );
        add_dp_static_entry(
            menu,
            plat,
            I_OP_OPDIR,
            Some(icons::FOLDER),
            MenuCommand::PlOpenDir,
            Some("Ctrl+F"),
            MenuRole::NoRole,
        );
        add_dp_static_entry(
            menu,
            plat,
            "Open &Disc...",
            Some(icons::DISC),
            MenuCommand::OpenDiscDialog,
            Some("Ctrl+D"),
            MenuRole::NoRole,
        );
        add_dp_static_entry(
            menu,
            plat,
            "Open &Network Stream...",
            Some(icons::NETWORK),
            MenuCommand::OpenNetDialog,
            Some("Ctrl+N"),
            MenuRole::NoRole,
        );
        add_dp_static_entry(
            menu,
            plat,
            "Open &Capture Device...",
            Some(icons::CAPTURE_CARD),
            MenuCommand::OpenCaptureDialog,
            Some("Ctrl+C"),
            MenuRole::NoRole,
        );
        add_dp_static_entry(
            menu,
            plat,
            "Open &Location from clipboard",
            None,
            MenuCommand::OpenUrlDialog,
            Some("Ctrl+V"),
            MenuRole::NoRole,
        );

        if let Some(mi) = &p_intf.mi {
            if p_intf.inherit_bool("save-recentplay") && mi.has_media_library {
                let mut recents_menu = VlcMenu::new("Open &Recent Media");
                for mrl in mi.recent_media.iter().take(RECENT_MEDIA_LIMIT) {
                    recents_menu.add_action(MenuAction::new(
                        mrl.clone(),
                        ActionTarget::MenuAction,
                        MenuCommand::NoOp,
                    ));
                }
                menu.add_submenu(recents_menu);
            }
        }

        menu.add_separator();

        add_dp_static_entry(
            menu,
            plat,
            I_PL_SAVE,
            Some(""),
            MenuCommand::SavePlayingToPlaylist,
            Some("Ctrl+Y"),
            MenuRole::NoRole,
        );
        add_dp_static_entry(
            menu,
            plat,
            "Conve&rt / Save...",
            Some(""),
            MenuCommand::OpenAndTranscodingDialogs,
            Some("Ctrl+R"),
            MenuRole::NoRole,
        );
        add_dp_static_entry(
            menu,
            plat,
            "&Stream...",
            Some(icons::STREAM),
            MenuCommand::OpenAndStreamingDialogs,
            Some("Ctrl+S"),
            MenuRole::NoRole,
        );
        menu.add_separator();

        let mut stop_exit_action = MenuAction::new(
            "Quit at the end of play queue",
            ActionTarget::PlaylistController,
            MenuCommand::SetMediaStopActionOnExit,
        );
        stop_exit_action.checkable = true;
        stop_exit_action.checked = p_intf.playlist.media_stop_action == MediaStopAction::Exit;
        menu.add_action(stop_exit_action);

        if p_intf.mi.as_ref().is_some_and(|mi| mi.has_systray) {
            menu.add_action(MenuAction::new(
                "Close to systray",
                ActionTarget::SysTray,
                MenuCommand::ToggleSystrayUpdateMenu,
            ));
        }

        add_dp_static_entry(
            menu,
            plat,
            "&Quit",
            Some(icons::EXIT),
            MenuCommand::Quit,
            Some("Ctrl+Q"),
            MenuRole::NoRole,
        );
    }

    /// Tools Menu: Effects & Filters, Media Info, Preferences, Messages, etc.
    pub fn tools_menu(p_intf: &QtIntfContext, menu: &mut VlcMenu) {
        let plat = p_intf.platform;
        add_dp_static_entry(
            menu,
            plat,
            "&Effects and Filters",
            Some(icons::OPTIONS),
            MenuCommand::ExtendedDialog,
            Some("Ctrl+E"),
            MenuRole::NoRole,
        );
        add_dp_static_entry(
            menu,
            plat,
            "&Track Synchronization",
            Some(icons::OPTIONS),
            MenuCommand::SynchroDialog,
            Some(""),
            MenuRole::NoRole,
        );
        add_dp_static_entry(
            menu,
            plat,
            I_MENU_INFO,
            Some(icons::INFO),
            MenuCommand::MediaInfoDialog,
            Some("Ctrl+I"),
            MenuRole::NoRole,
        );
        add_dp_static_entry(
            menu,
            plat,
            I_MENU_CODECINFO,
            Some(icons::INFO),
            MenuCommand::MediaCodecDialog,
            Some("Ctrl+J"),
            MenuRole::NoRole,
        );

        if plat.enable_vlm {
            add_dp_static_entry(
                menu,
                plat,
                I_MENU_VLM,
                Some(""),
                MenuCommand::VlmDialog,
                Some("Ctrl+Shift+W"),
                MenuRole::NoRole,
            );
        }

        add_dp_static_entry(
            menu,
            plat,
            "Program Guide",
            Some(""),
            MenuCommand::EpgDialog,
            Some(""),
            MenuRole::NoRole,
        );
        add_dp_static_entry(
            menu,
            plat,
            I_MENU_MSG,
            Some(icons::MESSAGES),
            MenuCommand::MessagesDialog,
            Some("Ctrl+M"),
            MenuRole::NoRole,
        );
        add_dp_static_entry(
            menu,
            plat,
            "Plu&gins and extensions",
            Some(""),
            MenuCommand::PluginDialog,
            None,
            MenuRole::NoRole,
        );

        menu.add_separator();

        if !p_intf.b_is_dialog_provider {
            add_dp_static_entry(
                menu,
                plat,
                "Customi&ze Interface...",
                Some(icons::PREFERENCES),
                MenuCommand::ShowToolbarEditorDialog,
                None,
                MenuRole::NoRole,
            );
        }

        add_dp_static_entry(
            menu,
            plat,
            "&Preferences",
            Some(icons::PREFERENCES),
            MenuCommand::PrefsDialog,
            Some("Ctrl+P"),
            MenuRole::PreferencesRole,
        );
    }

    /// View Menu: clears and rebuilds interface modification, views, interfaces, and extensions.
    pub fn view_menu(p_intf: &mut QtIntfContext, menu: &mut VlcMenu) -> VlcResult<()> {
        let mi = p_intf
            .mi
            .as_ref()
            .ok_or(VlcError::InvalidArg("MainCtx is required for ViewMenu".into()))?
            .clone();

        // Mirrors deleting owned actions and submenus before rebuilding.
        menu.clear();

        let mut playqueue_action = MenuAction::new(
            "Play &Queue",
            ActionTarget::SidePanelCtx,
            MenuCommand::TogglePlayqueueVisible,
        );
        if !p_intf.platform.is_apple {
            playqueue_action.icon = Some(icons::PLAYLIST.to_string());
        }
        playqueue_action.shortcut = Some("Ctrl+L".to_string());
        playqueue_action.checkable = true;
        playqueue_action.checked = mi.playqueue_panel.visible;
        menu.add_action(playqueue_action);

        let mut docked_action = MenuAction::new(
            "Docked Play Queue",
            ActionTarget::SidePanelCtx,
            MenuCommand::TogglePlayqueueDocked,
        );
        docked_action.checkable = true;
        docked_action.checked = mi.playqueue_panel.docked;
        menu.add_action(docked_action);

        menu.add_separator();

        let mut aot_action = MenuAction::new(
            "Always on &top",
            ActionTarget::MainCtx,
            MenuCommand::ToggleAlwaysOnTop,
        );
        aot_action.checkable = true;
        aot_action.checked = mi.interface_always_on_top;
        menu.add_action(aot_action);

        menu.add_separator();

        let is_player_visible = (mi.main_interface_modes & MAININTERFACE_MODE_PLAYER) != 0;
        let mut big_player_action = MenuAction::new(
            "&Big Player View",
            ActionTarget::MainCtx,
            MenuCommand::TogglePlayerView,
        );
        big_player_action.checkable = true;
        big_player_action.checked = is_player_visible;
        menu.add_action(big_player_action);

        let mut fs_action = MenuAction::new(
            "&Fullscreen Interface",
            ActionTarget::MainCtx,
            MenuCommand::ToggleInterfaceFullScreen,
        );
        fs_action.shortcut = Some("F11".to_string());
        fs_action.checkable = true;
        fs_action.checked = mi.interface_visibility == WindowVisibility::FullScreen;
        menu.add_action(fs_action);

        let mut minimal_action = MenuAction::new(
            "&Minimal View",
            ActionTarget::MainCtx,
            MenuCommand::ToggleMinimalView,
        );
        minimal_action.shortcut = Some("Ctrl+H".to_string());
        minimal_action.checkable = true;
        minimal_action.checked = mi.minimal_view;
        menu.add_action(minimal_action);

        let mut grid_action = MenuAction::new(
            "&View Items as Grid",
            ActionTarget::MainCtx,
            MenuCommand::ToggleGridView,
        );
        grid_action.checkable = true;
        grid_action.checked = mi.grid_view;
        menu.add_action(grid_action);

        menu.add_checkable_list(CheckableListMenuSpec {
            title: "&Color Scheme".to_string(),
            exclusion_policy: ExclusionPolicy::Exclusive,
            items: mi.color_scheme.entries.clone(),
            tear_off_enabled: false,
        });

        menu.add_separator();

        Self::interfaces_menu(p_intf, menu);
        menu.add_separator();

        Self::extensions_menu(p_intf, menu);
        Ok(())
    }

    /// Interfaces Sub-Menu: lists extra interfaces from `"intf-add"`.
    pub fn interfaces_menu(p_intf: &QtIntfContext, current: &mut VlcMenu) {
        let model = p_intf.var_choice_model("intf-add");
        current.add_checkable_list(CheckableListMenuSpec {
            title: "Interfaces".to_string(),
            exclusion_policy: ExclusionPolicy::None,
            items: model.entries,
            tear_off_enabled: false,
        });
    }

    /// Extensions Menu: autoloads (if configured) and populates `ext_menu`.
    pub fn extensions_menu(p_intf: &mut QtIntfContext, ext_menu: &mut VlcMenu) {
        let autoload = p_intf.inherit_bool("qt-autoload-extensions");
        if !autoload && !p_intf.extensions.loaded {
            return;
        }
        if !p_intf.extensions.loaded && !p_intf.extensions.cannot_load {
            p_intf.extensions.load_extensions();
        }
        ext_menu.add_separator();
        p_intf.extensions.populate_menu(ext_menu);
    }

    /// Volume entries (`Increase Volume`, `Decrease Volume`, `Mute`).
    pub fn volume_entries(current: &mut VlcMenu) {
        current.add_separator();

        let mut inc = MenuAction::new(
            "&Increase Volume",
            ActionTarget::PlayerController,
            MenuCommand::SetVolumeUp,
        );
        inc.icon = Some(icons::VOLUME_HIGH.to_string());
        current.add_action(inc);

        let mut dec = MenuAction::new(
            "&Decrease Volume",
            ActionTarget::PlayerController,
            MenuCommand::SetVolumeDown,
        );
        dec.icon = Some(icons::VOLUME_LOW.to_string());
        current.add_action(dec);

        let mut mute = MenuAction::new(
            "&Mute",
            ActionTarget::PlayerController,
            MenuCommand::ToggleMuted,
        );
        mute.icon = Some(icons::VOLUME_MUTED.to_string());
        current.add_action(mute);
    }

    /// Main Audio Menu (populated lazily when `current.is_empty()`).
    pub fn audio_menu(p_intf: &QtIntfContext, current: &mut VlcMenu) {
        if !current.is_empty() {
            return;
        }

        current.add_checkable_list(CheckableListMenuSpec {
            title: "Audio &Track".to_string(),
            exclusion_policy: ExclusionPolicy::ExclusiveOptional,
            items: p_intf.player.audio_tracks.entries.clone(),
            tear_off_enabled: false,
        });
        current.add_checkable_list(CheckableListMenuSpec {
            title: "&Audio Device".to_string(),
            exclusion_policy: ExclusionPolicy::Exclusive,
            items: p_intf.player.audio_devices.entries.clone(),
            tear_off_enabled: false,
        });

        let mix_mode = &p_intf.player.audio_mix_mode;
        if mix_mode.row_count() == 0 {
            current.add_checkable_list(CheckableListMenuSpec {
                title: "&Stereo Mode".to_string(),
                exclusion_policy: ExclusionPolicy::Exclusive,
                items: p_intf.player.audio_stereo_mode.entries.clone(),
                tear_off_enabled: false,
            });
        } else {
            current.add_checkable_list(CheckableListMenuSpec {
                title: "&Mix Mode".to_string(),
                exclusion_policy: ExclusionPolicy::Exclusive,
                items: mix_mode.entries.clone(),
                tear_off_enabled: false,
            });
        }

        current.add_separator();
        current.add_checkable_list(CheckableListMenuSpec {
            title: "&Visualizations".to_string(),
            exclusion_policy: ExclusionPolicy::Exclusive,
            items: p_intf.player.audio_visualizations.entries.clone(),
            tear_off_enabled: false,
        });

        Self::volume_entries(current);
    }

    /// Subtitle Menu.
    pub fn subtitle_menu(p_intf: &QtIntfContext, current: &mut VlcMenu, b_popup: bool) {
        if current.is_empty() || b_popup {
            add_dp_static_entry(
                current,
                p_intf.platform,
                "Add &Subtitle File...",
                Some(""),
                MenuCommand::LoadSubtitlesFile,
                None,
                MenuRole::NoRole,
            );
            current.add_checkable_list(CheckableListMenuSpec {
                title: "Sub &Track".to_string(),
                exclusion_policy: ExclusionPolicy::ExclusiveOptional,
                items: p_intf.player.subtitle_tracks.entries.clone(),
                tear_off_enabled: false,
            });
            current.add_separator();
        }
    }

    /// Main Video Menu (populated lazily when `current.is_empty()`).
    pub fn video_menu(p_intf: &QtIntfContext, current: &mut VlcMenu) {
        if !current.is_empty() {
            return;
        }

        current.add_checkable_list(CheckableListMenuSpec {
            title: "Video &Track".to_string(),
            exclusion_policy: ExclusionPolicy::None,
            items: p_intf.player.video_tracks.entries.clone(),
            tear_off_enabled: false,
        });

        current.add_separator();
        current.add_checkable_list(CheckableListMenuSpec {
            title: "&3D Output".to_string(),
            exclusion_policy: ExclusionPolicy::Exclusive,
            items: p_intf.player.video_stereo_mode.entries.clone(),
            tear_off_enabled: false,
        });

        current.add_separator();
        current.add_action(make_boolean_property_action(
            "&Fullscreen",
            "fullscreen",
            p_intf.player.fullscreen,
            true,
        ));
        current.add_action(make_boolean_property_action(
            "Always Fit &Window",
            "autoscale",
            p_intf.player.autoscale,
            p_intf.player.has_video_output,
        ));
        current.add_action(make_boolean_property_action(
            "Set as Wall&paper",
            "wallpaperMode",
            p_intf.player.wallpaper_mode,
            true,
        ));

        current.add_separator();
        current.add_checkable_list(CheckableListMenuSpec {
            title: "&Zoom".to_string(),
            exclusion_policy: ExclusionPolicy::Exclusive,
            items: p_intf.player.zoom.entries.clone(),
            tear_off_enabled: false,
        });
        current.add_checkable_list(CheckableListMenuSpec {
            title: "&Aspect Ratio".to_string(),
            exclusion_policy: ExclusionPolicy::Exclusive,
            items: p_intf.player.aspect_ratio.entries.clone(),
            tear_off_enabled: false,
        });
        current.add_checkable_list(CheckableListMenuSpec {
            title: "&Crop".to_string(),
            exclusion_policy: ExclusionPolicy::Exclusive,
            items: p_intf.player.crop.entries.clone(),
            tear_off_enabled: false,
        });
        current.add_checkable_list(CheckableListMenuSpec {
            title: "&Fit".to_string(),
            exclusion_policy: ExclusionPolicy::Exclusive,
            items: p_intf.player.fit.entries.clone(),
            tear_off_enabled: false,
        });

        current.add_separator();
        current.add_checkable_list(CheckableListMenuSpec {
            title: "&Deinterlace".to_string(),
            exclusion_policy: ExclusionPolicy::Exclusive,
            items: p_intf.player.deinterlace.entries.clone(),
            tear_off_enabled: false,
        });
        current.add_checkable_list(CheckableListMenuSpec {
            title: "&Deinterlace mode".to_string(),
            exclusion_policy: ExclusionPolicy::Exclusive,
            items: p_intf.player.deinterlace_mode.entries.clone(),
            tear_off_enabled: false,
        });

        current.add_separator();
        current.add_action(MenuAction::new(
            "Take &Snapshot",
            ActionTarget::PlayerController,
            MenuCommand::Snapshot,
        ));
    }

    /// Navigation Menu: Titles, Chapters, Programs, Bookmarks, Renderer, Speed/Jump, Playback.
    pub fn navig_menu(&mut self, p_intf: &QtIntfContext, menu: &mut VlcMenu) {
        menu.add_checkable_list(CheckableListMenuSpec {
            title: "T&itle".to_string(),
            exclusion_policy: ExclusionPolicy::Exclusive,
            items: p_intf.player.titles.entries.clone(),
            tear_off_enabled: false,
        });
        menu.add_checkable_list(CheckableListMenuSpec {
            title: "&Chapter".to_string(),
            exclusion_policy: ExclusionPolicy::Exclusive,
            items: p_intf.player.chapters.entries.clone(),
            tear_off_enabled: true,
        });
        menu.add_checkable_list(CheckableListMenuSpec {
            title: "&Program".to_string(),
            exclusion_policy: ExclusionPolicy::Exclusive,
            items: p_intf.player.programs.entries.clone(),
            tear_off_enabled: false,
        });

        if let Some(mi) = &p_intf.mi {
            if mi.has_media_library {
                let mut bookmarks = VlcMenu::new(I_MENU_BOOKMARK);
                bookmarks.data = Some("bookmark".to_string());
                for bm in &mi.bookmarks {
                    bookmarks.add_action(MenuAction::new(
                        bm.clone(),
                        ActionTarget::MenuAction,
                        MenuCommand::NoOp,
                    ));
                }
                menu.add_submenu(bookmarks);
            }
        }

        menu.add_separator();

        if self.renderer_menu.is_none() {
            self.renderer_menu = Some(RendererMenuState::default());
        }
        if let Some(rm) = &self.renderer_menu {
            menu.add_submenu(rm.to_menu());
        }

        menu.add_separator();

        Self::popup_menu_control_entries(menu, p_intf.platform, true);
        Self::rebuild_navig_menu(p_intf, menu);
    }

    /// Appends title/chapter navigation visibility actions and playlist popup entries.
    pub fn rebuild_navig_menu(p_intf: &QtIntfContext, menu: &mut VlcMenu) {
        let mut add_nav_action = |title: &str, cmd: MenuCommand, visible: bool| {
            let mut action = MenuAction::new(title, ActionTarget::PlayerController, cmd);
            action.visible = visible;
            menu.add_action(action);
        };

        add_nav_action(
            "Previous Title",
            MenuCommand::TitlePrev,
            p_intf.player.has_titles,
        );
        add_nav_action(
            "Next Title",
            MenuCommand::TitleNext,
            p_intf.player.has_titles,
        );
        add_nav_action(
            "Previous Chapter",
            MenuCommand::ChapterPrev,
            p_intf.player.has_chapters,
        );
        add_nav_action(
            "Next Chapter",
            MenuCommand::ChapterNext,
            p_intf.player.has_chapters,
        );

        Self::popup_menu_playlist_entries(menu, p_intf);
    }

    /// Help / About Menu.
    pub fn help_menu(p_intf: &QtIntfContext, menu: &mut VlcMenu) {
        let plat = p_intf.platform;
        add_dp_static_entry(
            menu,
            plat,
            "&Help",
            Some(icons::HELP),
            MenuCommand::HelpDialog,
            Some("F1"),
            MenuRole::NoRole,
        );

        if plat.enable_update_check {
            add_dp_static_entry(
                menu,
                plat,
                "Check for &Updates...",
                Some(""),
                MenuCommand::CheckUpdate,
                None,
                MenuRole::NoRole,
            );
        }

        menu.add_separator();
        add_dp_static_entry(
            menu,
            plat,
            I_MENU_ABOUT,
            Some(icons::INFO),
            MenuCommand::AboutDialog,
            Some("Shift+F1"),
            MenuRole::AboutRole,
        );
    }

    /// Popup playlist playback entries (`Play`/`Pause`, `Stop`, `Previous`, `Next`, `Record`).
    pub fn popup_menu_playlist_entries(menu: &mut VlcMenu, p_intf: &QtIntfContext) {
        let has_input = p_intf.player.has_input;
        let plat = p_intf.platform;

        if !has_input || p_intf.player.playing_state != PlayingState::Playing {
            let mut action = MenuAction::new(
                "&Play",
                ActionTarget::PlaylistController,
                MenuCommand::TogglePlayOrOpenFile,
            );
            if !plat.is_apple {
                action.icon = Some(icons::PLAY_FILLED.to_string());
            }
            menu.add_action(action);
        } else {
            add_mpl_static_entry(
                menu,
                plat,
                "Pause",
                Some(icons::PAUSE_FILLED),
                MenuCommand::TogglePlayPause,
            );
        }

        let stop_idx = add_mpl_static_entry(
            menu,
            plat,
            "&Stop",
            Some(icons::STOP),
            MenuCommand::Stop,
        );
        if !has_input {
            if let MenuItem::Action(a) = &mut menu.items[stop_idx] {
                a.enabled = false;
            }
        }

        let playlist_empty = p_intf.playlist.empty;
        let prev_idx = add_mpl_static_entry(
            menu,
            plat,
            "Pre&vious",
            Some(icons::PREVIOUS),
            MenuCommand::Prev,
        );
        if let MenuItem::Action(a) = &mut menu.items[prev_idx] {
            a.enabled = !playlist_empty;
        }

        let next_idx = add_mpl_static_entry(
            menu,
            plat,
            "Ne&xt",
            Some(icons::NEXT),
            MenuCommand::Next,
        );
        if let MenuItem::Action(a) = &mut menu.items[next_idx] {
            a.enabled = !playlist_empty;
        }

        let rec_idx = add_mim_static_entry(
            menu,
            plat,
            "Record",
            Some(icons::RECORD),
            MenuCommand::ToggleRecord,
        );
        if !has_input {
            if let MenuItem::Action(a) = &mut menu.items[rec_idx] {
                a.enabled = false;
            }
        }

        menu.add_separator();
    }

    /// Popup control entries (`Speed` submenu and optionally `Jump Forward` / `Jump Backward` / `Go to Time`).
    pub fn popup_menu_control_entries(
        menu: &mut VlcMenu,
        platform: MenuPlatformConfig,
        b_normal: bool,
    ) {
        let mut rate_menu = VlcMenu::new("Sp&eed");
        rate_menu.set_tear_off_enabled(true);

        if b_normal {
            let mut faster = MenuAction::new(
                "&Faster",
                ActionTarget::PlayerController,
                MenuCommand::Faster,
            );
            if !platform.is_apple {
                faster.icon = Some(icons::FAST_FORWARD.to_string());
            }
            rate_menu.add_action(faster);
        }

        let mut fine_faster = MenuAction::new(
            "Faster (fine)",
            ActionTarget::PlayerController,
            MenuCommand::LittleFaster,
        );
        fine_faster.icon = Some(icons::FAST_FORWARD.to_string());
        rate_menu.add_action(fine_faster);

        rate_menu.add_action(MenuAction::new(
            "N&ormal Speed",
            ActionTarget::PlayerController,
            MenuCommand::NormalRate,
        ));

        let mut fine_slower = MenuAction::new(
            "Slower (fine)",
            ActionTarget::PlayerController,
            MenuCommand::LittleSlower,
        );
        fine_slower.icon = Some(icons::REWIND.to_string());
        rate_menu.add_action(fine_slower);

        if b_normal {
            let mut slower = MenuAction::new(
                "Slo&wer",
                ActionTarget::PlayerController,
                MenuCommand::Slower,
            );
            if !platform.is_apple {
                slower.icon = Some(icons::REWIND.to_string());
            }
            rate_menu.add_action(slower);
        }

        menu.add_submenu(rate_menu);
        menu.add_separator();

        if !b_normal {
            return;
        }

        let mut jump_fwd = MenuAction::new(
            "&Jump Forward",
            ActionTarget::PlayerController,
            MenuCommand::JumpFwd,
        );
        if !platform.is_apple {
            jump_fwd.icon = Some(icons::SKIP_FORWARD_10.to_string());
        }
        menu.add_action(jump_fwd);

        let mut jump_bwd = MenuAction::new(
            "Jump Bac&kward",
            ActionTarget::PlayerController,
            MenuCommand::JumpBwd,
        );
        if !platform.is_apple {
            jump_bwd.icon = Some(icons::SKIP_BACK_10.to_string());
        }
        menu.add_action(jump_bwd);

        let mut goto_time = MenuAction::new(
            I_MENU_GOTOTIME,
            ActionTarget::DialogsProvider,
            MenuCommand::GotoTimeDialog,
        );
        goto_time.shortcut = Some("Ctrl+T".to_string());
        menu.add_action(goto_time);

        menu.add_separator();
    }

    /// Static `Open Media` submenu + `Quit` entry for popup menus.
    pub fn popup_menu_static_entries(menu: &mut VlcMenu, platform: MenuPlatformConfig) {
        let mut openmenu = VlcMenu::new("Open Media");
        add_dp_static_entry(
            &mut openmenu,
            platform,
            I_OP_OPF,
            Some(icons::FILE),
            MenuCommand::OpenFileDialog,
            None,
            MenuRole::NoRole,
        );
        add_dp_static_entry(
            &mut openmenu,
            platform,
            I_OP_OPDIR,
            Some(icons::FOLDER),
            MenuCommand::PlOpenDir,
            None,
            MenuRole::NoRole,
        );
        add_dp_static_entry(
            &mut openmenu,
            platform,
            "Open &Disc...",
            Some(icons::DISC),
            MenuCommand::OpenDiscDialog,
            None,
            MenuRole::NoRole,
        );
        add_dp_static_entry(
            &mut openmenu,
            platform,
            "Open &Network...",
            Some(icons::NETWORK),
            MenuCommand::OpenNetDialog,
            None,
            MenuRole::NoRole,
        );
        add_dp_static_entry(
            &mut openmenu,
            platform,
            "Open &Capture Device...",
            Some(icons::CAPTURE_CARD),
            MenuCommand::OpenCaptureDialog,
            None,
            MenuRole::NoRole,
        );
        menu.add_submenu(openmenu);

        menu.add_separator();

        add_dp_static_entry(
            menu,
            platform,
            "Quit",
            Some(icons::EXIT),
            MenuCommand::Quit,
            Some("Ctrl+Q"),
            MenuRole::QuitRole,
        );
    }

    /// Video Tracks popup menu.
    pub fn video_popup_menu(p_intf: &QtIntfContext, show: bool) -> VlcMenu {
        let mut menu = VlcMenu::new("");
        Self::video_menu(p_intf, &mut menu);
        if show {
            menu.popup();
        }
        menu
    }

    /// Audio Tracks popup menu.
    pub fn audio_popup_menu(p_intf: &QtIntfContext, show: bool) -> VlcMenu {
        let mut menu = VlcMenu::new("");
        Self::audio_menu(p_intf, &mut menu);
        if show {
            menu.popup();
        }
        menu
    }

    /// Navigation & general entries popup menu (used by skins).
    pub fn misc_popup_menu(p_intf: &QtIntfContext, show: bool) -> VlcMenu {
        let mut menu = VlcMenu::new("");
        menu.add_separator();
        Self::popup_menu_playlist_entries(&mut menu, p_intf);
        menu.add_separator();
        Self::popup_menu_control_entries(&mut menu, p_intf.platform, true);
        menu.add_separator();
        Self::popup_menu_static_entries(&mut menu, p_intf.platform);
        if show {
            menu.popup();
        }
        menu
    }

    /// Main right-click Popup Menu combining playlist, media tracks, interface, and static entries.
    pub fn popup_menu(&mut self, p_intf: &mut QtIntfContext, show: bool) -> VlcResult<VlcMenu> {
        let mut menu = VlcMenu::new("");
        let has_input = p_intf.player.has_input;
        let b_is_fullscreen = false;

        Self::popup_menu_playlist_entries(&mut menu, p_intf);
        menu.add_separator();

        if has_input {
            if p_intf.player.has_vout {
                menu.add_action(make_boolean_property_action(
                    "&Fullscreen",
                    "fullscreen",
                    p_intf.player.fullscreen,
                    true,
                ));
                menu.add_separator();
            }

            let mut audio_sub = VlcMenu::new("&Audio");
            Self::audio_menu(p_intf, &mut audio_sub);
            audio_sub.enabled = !audio_sub.is_empty();
            menu.add_submenu(audio_sub);

            let mut video_sub = VlcMenu::new("&Video");
            Self::video_menu(p_intf, &mut video_sub);
            video_sub.enabled = !video_sub.is_empty();
            menu.add_submenu(video_sub);

            let mut sub_menu = VlcMenu::new("Subti&tle");
            Self::subtitle_menu(p_intf, &mut sub_menu, true);
            menu.add_submenu(sub_menu);

            let mut playback_sub = VlcMenu::new("&Playback");
            self.navig_menu(p_intf, &mut playback_sub);
            playback_sub.enabled = !playback_sub.is_empty();
            menu.add_submenu(playback_sub);
        }

        menu.add_separator();

        if !b_is_fullscreen {
            if p_intf.b_is_dialog_provider {
                let mut submenu = VlcMenu::new("Interface");
                Self::tools_menu(p_intf, &mut submenu);
                submenu.add_separator();

                if (p_intf.var_type("intf-skins-interactive") & VLC_VAR_ISCOMMAND) != 0 {
                    let mut open_skin = MenuAction::new(
                        "Open skin...",
                        ActionTarget::VlcObject,
                        MenuCommand::TriggerVarCallback("intf-skins-interactive".to_string()),
                    );
                    open_skin.shortcut = Some("Ctrl+Shift+S".to_string());
                    submenu.add_action(open_skin);
                }

                let skin_model = p_intf.var_choice_model("intf-skins");
                submenu.add_checkable_list(CheckableListMenuSpec {
                    title: "Interface".to_string(),
                    exclusion_policy: ExclusionPolicy::ExclusiveOptional,
                    items: skin_model.entries,
                    tear_off_enabled: false,
                });

                submenu.add_separator();
                Self::extensions_menu(p_intf, &mut submenu);
                menu.add_submenu(submenu);
            } else {
                let mut tools_sub = VlcMenu::new("Tool&s");
                Self::tools_menu(p_intf, &mut tools_sub);
                menu.add_submenu(tools_sub);

                let mut view_sub = VlcMenu::new("V&iew");
                Self::view_menu(p_intf, &mut view_sub)?;
                menu.add_submenu(view_sub);
            }
        }

        if p_intf.b_is_dialog_provider {
            let mut open_sub = VlcMenu::new("Open Media");
            Self::file_menu(p_intf, &mut open_sub);
            menu.add_submenu(open_sub);

            menu.add_separator();

            let mut help_sub = VlcMenu::new("Help");
            Self::help_menu(p_intf, &mut help_sub);
            menu.add_submenu(help_sub);

            add_dp_static_entry(
                &mut menu,
                p_intf.platform,
                "Quit",
                Some(icons::EXIT),
                MenuCommand::Quit,
                Some("Ctrl+Q"),
                MenuRole::QuitRole,
            );
        } else {
            Self::popup_menu_static_entries(&mut menu, p_intf.platform);
        }

        if show {
            menu.popup();
        }
        Ok(menu)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_menu_respects_recent_limit_systray_and_apple_roles() {
        let mut ctx = QtIntfContext::new();
        ctx.platform = MenuPlatformConfig::apple();
        ctx.set_var("save-recentplay", VlcValue::Bool(true), 0);
        ctx.playlist.media_stop_action = MediaStopAction::Exit;

        let recent_items: Vec<String> = (1..=15).map(|i| format!("file:///media/{i}.mkv")).collect();
        ctx.mi = Some(MainCtxState {
            has_media_library: true,
            has_systray: true,
            recent_media: recent_items,
            ..MainCtxState::default()
        });

        let mut menu = VlcMenu::new("Media");
        VlcMenuBar::file_menu(&ctx, &mut menu);

        let recents = menu
            .find_submenu("Open &Recent Media")
            .expect("recent media submenu must be present");
        assert_eq!(recents.action_count(), RECENT_MEDIA_LIMIT);

        let stop_exit = menu
            .find_action("Quit at the end of play queue")
            .expect("stop-exit action present");
        assert!(stop_exit.checkable);
        assert!(stop_exit.checked);

        assert!(menu.find_action("Close to systray").is_some());

        let open_file = menu.find_action(I_OP_OPF).expect("open file action");
        assert_eq!(open_file.icon, None);
        assert_eq!(open_file.shortcut.as_deref(), Some("Ctrl+O"));
    }

    #[test]
    fn audio_menu_switches_between_stereo_and_mix_mode_and_is_lazy() {
        let mut ctx = QtIntfContext::new();
        ctx.player.audio_stereo_mode =
            VarChoiceModel::new("stereo-mode", vec![ChoiceEntry::new(1, "Stereo", true)]);

        let mut menu = VlcMenu::new("Audio");
        VlcMenuBar::audio_menu(&ctx, &mut menu);

        let has_stereo = menu.items.iter().any(|item| {
            matches!(item, MenuItem::CheckableList(spec) if spec.title == "&Stereo Mode")
        });
        assert!(has_stereo);

        let count_before = menu.items.len();
        ctx.player.audio_mix_mode =
            VarChoiceModel::new("mix-mode", vec![ChoiceEntry::new(2, "Binaural", false)]);
        // AudioMenu only populates when empty.
        VlcMenuBar::audio_menu(&ctx, &mut menu);
        assert_eq!(menu.items.len(), count_before);

        let mut fresh_menu = VlcMenu::new("Audio");
        VlcMenuBar::audio_menu(&ctx, &mut fresh_menu);
        let has_mix = fresh_menu.items.iter().any(|item| {
            matches!(item, MenuItem::CheckableList(spec) if spec.title == "&Mix Mode")
        });
        assert!(has_mix);
    }

    #[test]
    fn view_menu_rebuilds_and_reflects_main_ctx_flags() {
        let mut ctx = QtIntfContext::new();
        ctx.set_var("qt-autoload-extensions", VlcValue::Bool(true), 0);
        ctx.extensions.extension_entries = vec!["VLSub".to_string()];
        ctx.mi = Some(MainCtxState {
            playqueue_panel: SidePanelState {
                visible: true,
                docked: false,
            },
            interface_always_on_top: true,
            main_interface_modes: MAININTERFACE_MODE_PLAYER,
            interface_visibility: WindowVisibility::FullScreen,
            minimal_view: true,
            grid_view: true,
            ..MainCtxState::default()
        });

        let mut menu = VlcMenu::new("View");
        menu.add_action(MenuAction::new(
            "Stale Entry",
            ActionTarget::MenuAction,
            MenuCommand::NoOp,
        ));

        VlcMenuBar::view_menu(&mut ctx, &mut menu).expect("view_menu succeeds with MainCtx");
        assert!(menu.find_action("Stale Entry").is_none());
        assert!(menu.find_action("Play &Queue").unwrap().checked);
        assert!(!menu.find_action("Docked Play Queue").unwrap().checked);
        assert!(menu.find_action("Always on &top").unwrap().checked);
        assert!(menu.find_action("&Big Player View").unwrap().checked);
        assert!(menu.find_action("&Fullscreen Interface").unwrap().checked);
        assert!(menu.find_action("&Minimal View").unwrap().checked);
        assert!(menu.find_action("&View Items as Grid").unwrap().checked);
        assert!(menu.find_action("VLSub").is_some());
        assert!(ctx.extensions.loaded);
    }

    #[test]
    fn popup_menu_dialog_provider_and_renderer_lifecycle() {
        let mut bar = VlcMenuBar::new();
        let mut ctx = QtIntfContext::new();
        ctx.b_is_dialog_provider = true;
        ctx.player.has_input = true;
        ctx.player.has_vout = true;
        ctx.player.playing_state = PlayingState::Playing;
        ctx.player.has_titles = true;
        ctx.set_var("intf-skins-interactive", VlcValue::Void, VLC_VAR_ISCOMMAND);
        ctx.mi = Some(MainCtxState {
            has_media_library: true,
            ..MainCtxState::default()
        });

        let popup = bar.popup_menu(&mut ctx, true).expect("popup_menu succeeds");
        assert!(popup.popup_shown);
        assert!(popup.find_action("Pause").is_some());
        assert!(popup.find_action("&Stop").unwrap().enabled);
        assert!(popup.find_action("&Fullscreen").is_some());

        let iface = popup.find_submenu("Interface").expect("Interface submenu");
        assert!(iface.find_action("Open skin...").is_some());
        assert!(iface.find_action("Customi&ze Interface...").is_none());
        assert!(bar.renderer_menu.is_some());

        let playback = popup.find_submenu("&Playback").expect("Playback submenu");
        assert!(playback.find_action("Previous Title").unwrap().visible);
        assert!(!playback.find_action("Previous Chapter").unwrap().visible);

        bar.free_renderer_menu();
        assert!(bar.renderer_menu.is_none());
        assert_eq!(
            ctx.trigger_var_callback("missing-cmd"),
            Err(VlcError::NoVar)
        );
    }
}
