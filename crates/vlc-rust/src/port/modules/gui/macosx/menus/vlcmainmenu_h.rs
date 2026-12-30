//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/menus/VLCMainMenu.h`.
//!
//! Upstream file: `modules/gui/macosx/menus/VLCMainMenu.h`
//! Copyright (C) 2011-2026 Felix Paul Kühne
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version.
//!
//! This module ports the complete macOS `VLCMainMenu` interface contract—including all
//! AppKit menu/control outlets, menu sections, `NSUserInterfaceValidations` validation
//! semantics, video-output choice queries, and `IBAction` dispatch identifiers—into
//! platform-independent, safe pure Rust using `std` and `crate::prelude::*`.

use std::collections::HashMap;
use std::fmt;

use crate::prelude::{VlcError, VlcResult, VlcValue};

/// Control state mirroring Cocoa `NSControlStateValue` (`NSOffState`, `NSOnState`, `NSMixedState`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ControlState {
    #[default]
    Off,
    On,
    Mixed,
}

/// Logical grouping of outlets declared on `VLCMainMenu`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MainMenuSection {
    Main,
    File,
    Edit,
    View,
    Controls,
    Audio,
    Video,
    Subtitles,
    Window,
    Help,
    Dock,
    Vout,
    PlaylistSaveAccessory,
}

/// Pure-Rust representation of a Cocoa `NSMenuItem` outlet.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MenuItem {
    pub identifier: String,
    pub title: String,
    pub action: Option<MainMenuAction>,
    pub enabled: bool,
    pub hidden: bool,
    pub state: ControlState,
    pub tag: isize,
    pub key_equivalent: String,
    pub represented_object: Option<VlcValue>,
    pub submenu: Option<Menu>,
}

impl MenuItem {
    /// Creates a new enabled menu item with the given outlet identifier and title.
    pub fn new(identifier: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            title: title.into(),
            action: None,
            enabled: true,
            hidden: false,
            state: ControlState::Off,
            tag: 0,
            key_equivalent: String::new(),
            represented_object: None,
            submenu: None,
        }
    }

    /// Attaches an `IBAction` selector equivalent to this menu item.
    pub fn with_action(mut self, action: MainMenuAction) -> Self {
        self.action = Some(action);
        self
    }

    /// Attaches a `representedObject` value (mirrored as `VlcValue`).
    pub fn with_represented_object(mut self, value: VlcValue) -> Self {
        self.represented_object = Some(value);
        self
    }

    /// Attaches a numeric tag to this menu item.
    pub fn with_tag(mut self, tag: isize) -> Self {
        self.tag = tag;
        self
    }

    /// Clears `represented_object` on this item and recursively on any attached submenu.
    pub fn release_represented_object(&mut self) {
        self.represented_object = None;
        if let Some(sub) = &mut self.submenu {
            sub.release_represented_objects();
        }
    }
}

/// Pure-Rust representation of a Cocoa `NSMenu` outlet.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Menu {
    pub identifier: String,
    pub title: String,
    pub autoenables_items: bool,
    pub items: Vec<MenuItem>,
}

impl Menu {
    /// Creates an empty menu with `autoenables_items = true` (AppKit default).
    pub fn new(identifier: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            title: title.into(),
            autoenables_items: true,
            items: Vec::new(),
        }
    }

    /// Appends a menu item to this menu.
    pub fn add_item(&mut self, item: MenuItem) {
        self.items.push(item);
    }

    /// Releases `represented_object` from all items (and nested submenus),
    /// corresponding to `- (void)releaseRepresentedObjects:(NSMenu *)the_menu;`.
    pub fn release_represented_objects(&mut self) {
        for item in &mut self.items {
            item.release_represented_object();
        }
    }

    /// Returns the number of direct items in the menu.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` if the menu has no items.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// Pure-Rust representation of an `NSView` outlet.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ViewControl {
    pub identifier: String,
    pub hidden: bool,
    pub width: f64,
    pub height: f64,
}

impl ViewControl {
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            hidden: false,
            width: 0.0,
            height: 0.0,
        }
    }
}

/// Pure-Rust representation of an `NSLayoutConstraint` outlet.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutConstraintControl {
    pub identifier: String,
    pub constant: f64,
    pub active: bool,
}

impl Default for LayoutConstraintControl {
    fn default() -> Self {
        Self {
            identifier: String::new(),
            constant: 0.0,
            active: true,
        }
    }
}

impl LayoutConstraintControl {
    pub fn new(identifier: impl Into<String>, constant: f64) -> Self {
        Self {
            identifier: identifier.into(),
            constant,
            active: true,
        }
    }
}

/// Pure-Rust representation of an `NSTextField` outlet.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextFieldControl {
    pub identifier: String,
    pub string_value: String,
    pub enabled: bool,
    pub editable: bool,
}

impl TextFieldControl {
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            string_value: String::new(),
            enabled: true,
            editable: false,
        }
    }
}

/// Pure-Rust representation of an `NSSlider` outlet.
#[derive(Debug, Clone, PartialEq)]
pub struct SliderControl {
    pub identifier: String,
    pub min_value: f64,
    pub max_value: f64,
    pub value: f64,
    pub enabled: bool,
}

impl Default for SliderControl {
    fn default() -> Self {
        Self {
            identifier: String::new(),
            min_value: 0.0,
            max_value: 1.0,
            value: 0.0,
            enabled: true,
        }
    }
}

impl SliderControl {
    pub fn new(identifier: impl Into<String>, min_value: f64, max_value: f64, value: f64) -> Self {
        let clamped = if min_value <= max_value {
            value.clamp(min_value, max_value)
        } else {
            value
        };
        Self {
            identifier: identifier.into(),
            min_value,
            max_value,
            value: clamped,
            enabled: true,
        }
    }

    /// Sets the slider value clamped to `[min_value, max_value]`.
    pub fn set_clamped(&mut self, value: f64) {
        if self.min_value <= self.max_value {
            self.value = value.clamp(self.min_value, self.max_value);
        } else {
            self.value = value;
        }
    }
}

/// Pure-Rust representation of an `NSPopUpButton` outlet.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PopUpButtonControl {
    pub identifier: String,
    pub items: Vec<String>,
    pub selected_index: Option<usize>,
    pub enabled: bool,
}

impl PopUpButtonControl {
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            items: Vec::new(),
            selected_index: None,
            enabled: true,
        }
    }
}

/// Opaque handle representing an `NSWindow *` target window.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct WindowHandle {
    pub window_id: u64,
    pub title: String,
}

impl WindowHandle {
    pub fn new(window_id: u64, title: impl Into<String>) -> Self {
        Self {
            window_id,
            title: title.into(),
        }
    }
}

/// Pure-Rust descriptor representing a `vout_thread_t *` video output instance
/// and its exposed variable choices.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VoutThreadHandle {
    pub id: u64,
    pub variable_choices: HashMap<String, Vec<VoutVariableChoice>>,
}

impl VoutThreadHandle {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            variable_choices: HashMap::new(),
        }
    }
}

/// A choice entry attached to a VLC video output variable (`var_Change(..., VLC_VAR_GETCHOICES)`).
#[derive(Debug, Clone, PartialEq)]
pub struct VoutVariableChoice {
    pub title: String,
    pub value: VlcValue,
    pub is_current: bool,
}

/// Pure-Rust model of `@class VLCRendererMenuController` referenced by `VLCMainMenu.h`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RendererMenuController {
    pub renderers: Vec<String>,
    pub selected_renderer: Option<String>,
}

impl RendererMenuController {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn select_renderer(&mut self, name: Option<String>) -> VlcResult<()> {
        match name {
            None => {
                self.selected_renderer = None;
                Ok(())
            }
            Some(target) => {
                if self.renderers.iter().any(|r| r == &target) {
                    self.selected_renderer = Some(target);
                    Ok(())
                } else {
                    Err(VlcError::NotFound(format!("renderer '{target}'")))
                }
            }
        }
    }
}

/// Complete enumeration of all `IBAction` methods declared on `@interface VLCMainMenu`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MainMenuAction {
    OpenAddonManager,
    IntfOpenFile,
    IntfOpenFileGeneric,
    IntfOpenDisc,
    IntfOpenNet,
    IntfOpenCapture,
    IntfConnectToServer,
    SavePlaylist,
    SavePlayQueueToLibrary,
    Play,
    Stop,
    Prev,
    Next,
    Random,
    Repeat,
    Forward,
    Backward,
    VolumeUp,
    VolumeDown,
    Mute,
    GoToSpecificTime,
    QuitAfterPlayback,
    ToggleRecord,
    SetPlaybackRate,
    ToggleAtoBLoop,
    ToggleLibraryPlayQueueMode,
    SelectRenderer,
    ToggleFullscreen,
    ResizeVideoWindow,
    FloatOnTop,
    CreateVideoSnapshot,
    AddSubtitleFile,
    SubtitleSize,
    SwitchSubtitleBackgroundOpacity,
    TelxTransparent,
    TelxNavLink,
    ShowConvertAndSave,
    ShowVideoEffects,
    ShowAudioEffects,
    ShowTrackSynchronization,
    ShowBookmarks,
    ShowInformationPanel,
    ShowAbout,
    ShowLicense,
    ShowPreferences,
    ShowHelp,
    OpenDocumentation,
    OpenWebsite,
    OpenForum,
    OpenDonate,
    ShowErrorsAndWarnings,
    ShowMessagesPanel,
    ShowMainWindow,
    ShowPlayQueue,
}

impl MainMenuAction {
    /// Returns the exact Objective-C selector name from `VLCMainMenu.h`.
    pub const fn selector_name(self) -> &'static str {
        match self {
            Self::OpenAddonManager => "openAddonManager:",
            Self::IntfOpenFile => "intfOpenFile:",
            Self::IntfOpenFileGeneric => "intfOpenFileGeneric:",
            Self::IntfOpenDisc => "intfOpenDisc:",
            Self::IntfOpenNet => "intfOpenNet:",
            Self::IntfOpenCapture => "intfOpenCapture:",
            Self::IntfConnectToServer => "intfConnectToServer:",
            Self::SavePlaylist => "savePlaylist:",
            Self::SavePlayQueueToLibrary => "savePlayQueueToLibrary:",
            Self::Play => "play:",
            Self::Stop => "stop:",
            Self::Prev => "prev:",
            Self::Next => "next:",
            Self::Random => "random:",
            Self::Repeat => "repeat:",
            Self::Forward => "forward:",
            Self::Backward => "backward:",
            Self::VolumeUp => "volumeUp:",
            Self::VolumeDown => "volumeDown:",
            Self::Mute => "mute:",
            Self::GoToSpecificTime => "goToSpecificTime:",
            Self::QuitAfterPlayback => "quitAfterPlayback:",
            Self::ToggleRecord => "toggleRecord:",
            Self::SetPlaybackRate => "setPlaybackRate:",
            Self::ToggleAtoBLoop => "toggleAtoBloop:",
            Self::ToggleLibraryPlayQueueMode => "toggleLibraryPlayQueueMode:",
            Self::SelectRenderer => "selectRenderer:",
            Self::ToggleFullscreen => "toggleFullscreen:",
            Self::ResizeVideoWindow => "resizeVideoWindow:",
            Self::FloatOnTop => "floatOnTop:",
            Self::CreateVideoSnapshot => "createVideoSnapshot:",
            Self::AddSubtitleFile => "addSubtitleFile:",
            Self::SubtitleSize => "subtitleSize:",
            Self::SwitchSubtitleBackgroundOpacity => "switchSubtitleBackgroundOpacity:",
            Self::TelxTransparent => "telxTransparent:",
            Self::TelxNavLink => "telxNavLink:",
            Self::ShowConvertAndSave => "showConvertAndSave:",
            Self::ShowVideoEffects => "showVideoEffects:",
            Self::ShowAudioEffects => "showAudioEffects:",
            Self::ShowTrackSynchronization => "showTrackSynchronization:",
            Self::ShowBookmarks => "showBookmarks:",
            Self::ShowInformationPanel => "showInformationPanel:",
            Self::ShowAbout => "showAbout:",
            Self::ShowLicense => "showLicense:",
            Self::ShowPreferences => "showPreferences:",
            Self::ShowHelp => "showHelp:",
            Self::OpenDocumentation => "openDocumentation:",
            Self::OpenWebsite => "openWebsite:",
            Self::OpenForum => "openForum:",
            Self::OpenDonate => "openDonate:",
            Self::ShowErrorsAndWarnings => "showErrorsAndWarnings:",
            Self::ShowMessagesPanel => "showMessagesPanel:",
            Self::ShowMainWindow => "showMainWindow:",
            Self::ShowPlayQueue => "showPlayQueue:",
        }
    }

    /// Parses an Objective-C selector name from `VLCMainMenu.h` into a `MainMenuAction`.
    pub fn from_selector(selector: &str) -> Option<Self> {
        ALL_MAIN_MENU_ACTIONS
            .iter()
            .copied()
            .find(|action| action.selector_name() == selector)
    }
}

impl fmt::Display for MainMenuAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.selector_name())
    }
}

/// All 54 `IBAction` selectors declared in `VLCMainMenu.h`.
pub const ALL_MAIN_MENU_ACTIONS: &[MainMenuAction] = &[
    MainMenuAction::OpenAddonManager,
    MainMenuAction::IntfOpenFile,
    MainMenuAction::IntfOpenFileGeneric,
    MainMenuAction::IntfOpenDisc,
    MainMenuAction::IntfOpenNet,
    MainMenuAction::IntfOpenCapture,
    MainMenuAction::IntfConnectToServer,
    MainMenuAction::SavePlaylist,
    MainMenuAction::SavePlayQueueToLibrary,
    MainMenuAction::Play,
    MainMenuAction::Stop,
    MainMenuAction::Prev,
    MainMenuAction::Next,
    MainMenuAction::Random,
    MainMenuAction::Repeat,
    MainMenuAction::Forward,
    MainMenuAction::Backward,
    MainMenuAction::VolumeUp,
    MainMenuAction::VolumeDown,
    MainMenuAction::Mute,
    MainMenuAction::GoToSpecificTime,
    MainMenuAction::QuitAfterPlayback,
    MainMenuAction::ToggleRecord,
    MainMenuAction::SetPlaybackRate,
    MainMenuAction::ToggleAtoBLoop,
    MainMenuAction::ToggleLibraryPlayQueueMode,
    MainMenuAction::SelectRenderer,
    MainMenuAction::ToggleFullscreen,
    MainMenuAction::ResizeVideoWindow,
    MainMenuAction::FloatOnTop,
    MainMenuAction::CreateVideoSnapshot,
    MainMenuAction::AddSubtitleFile,
    MainMenuAction::SubtitleSize,
    MainMenuAction::SwitchSubtitleBackgroundOpacity,
    MainMenuAction::TelxTransparent,
    MainMenuAction::TelxNavLink,
    MainMenuAction::ShowConvertAndSave,
    MainMenuAction::ShowVideoEffects,
    MainMenuAction::ShowAudioEffects,
    MainMenuAction::ShowTrackSynchronization,
    MainMenuAction::ShowBookmarks,
    MainMenuAction::ShowInformationPanel,
    MainMenuAction::ShowAbout,
    MainMenuAction::ShowLicense,
    MainMenuAction::ShowPreferences,
    MainMenuAction::ShowHelp,
    MainMenuAction::OpenDocumentation,
    MainMenuAction::OpenWebsite,
    MainMenuAction::OpenForum,
    MainMenuAction::OpenDonate,
    MainMenuAction::ShowErrorsAndWarnings,
    MainMenuAction::ShowMessagesPanel,
    MainMenuAction::ShowMainWindow,
    MainMenuAction::ShowPlayQueue,
];

/// Complete set of `IBOutlet` and `readonly` properties declared on `@interface VLCMainMenu`.
#[derive(Debug, Clone, PartialEq)]
pub struct MainMenuOutlets {
    // --- Main menu ---
    pub about: MenuItem,
    pub prefs: MenuItem,
    pub check_for_update: MenuItem,
    pub extensions: MenuItem,
    pub extensions_menu: Menu,
    pub addon_manager: MenuItem,
    pub add_intf: MenuItem,
    pub add_intf_menu: Menu,
    pub services: MenuItem,
    pub hide: MenuItem,
    pub hide_others: MenuItem,
    pub show_all: MenuItem,
    pub quit: MenuItem,

    // --- File menu ---
    pub file_menu: Menu,
    pub open_file: MenuItem,
    pub open_generic: MenuItem,
    pub open_disc: MenuItem,
    pub open_net: MenuItem,
    pub open_capture: MenuItem,
    pub connect_to_server: MenuItem,
    pub open_recent: MenuItem,
    pub recent_streams: MenuItem,
    pub recent_streams_menu: Menu,
    pub close_window: MenuItem,
    pub convert_and_save: MenuItem,
    pub save_playlist: MenuItem,
    pub save_playqueue_to_library: MenuItem,
    pub reveal_in_finder: MenuItem,

    // --- Edit menu ---
    pub edit_menu: Menu,
    pub cut_item: MenuItem,
    pub mcopy_item: MenuItem,
    pub paste_item: MenuItem,
    pub clear_item: MenuItem,
    pub select_all: MenuItem,
    pub find_item: MenuItem,

    // --- View menu ---
    pub view_menu: Menu,
    pub toggle_jump_buttons: MenuItem,
    pub toggle_playmode_buttons: MenuItem,
    pub toggle_effects_button: MenuItem,

    // --- Controls menu ---
    pub controls_menu: Menu,
    pub play: MenuItem,
    pub stop: MenuItem,
    pub record: MenuItem,
    pub rate: MenuItem,
    pub rate_view: ViewControl,
    pub rate_view_offset_constraint: LayoutConstraintControl,
    pub rate_label: TextFieldControl,
    pub rate_slower_label: TextFieldControl,
    pub rate_normal_label: TextFieldControl,
    pub rate_faster_label: TextFieldControl,
    pub rate_sld: SliderControl,
    pub rate_text_field: TextFieldControl,
    pub track_synchronization: MenuItem,
    pub previous: MenuItem,
    pub next: MenuItem,
    pub random: MenuItem,
    pub repeat: MenuItem,
    pub a_to_b_loop: MenuItem,
    pub lyrics: MenuItem,
    pub library_play_queue_mode: MenuItem,
    pub sort_play_queue: MenuItem,
    pub quit_after_pb: MenuItem,
    pub fwd: MenuItem,
    pub bwd: MenuItem,
    pub jump_to_time: MenuItem,
    pub renderer_menu: Menu,
    pub renderer_menu_item: MenuItem,
    pub renderer_none_item: MenuItem,
    pub program: MenuItem,
    pub program_menu: Menu,
    pub title: MenuItem,
    pub title_menu: Menu,
    pub chapter: MenuItem,
    pub chapter_menu: Menu,

    // --- Audio menu ---
    pub audio_menu: Menu,
    pub vol_up: MenuItem,
    pub vol_down: MenuItem,
    pub mute: MenuItem,
    pub audiotrack: MenuItem,
    pub audiotrack_menu: Menu,
    pub channels: MenuItem,
    pub channels_menu: Menu,
    pub audio_device: MenuItem,
    pub audio_device_menu: Menu,
    pub visual: MenuItem,
    pub visual_menu: Menu,

    // --- Video menu ---
    pub video_menu: Menu,
    pub half_window: MenuItem,
    pub normal_window: MenuItem,
    pub double_window: MenuItem,
    pub fittoscreen: MenuItem,
    pub fullscreen_item: MenuItem,
    pub floatontop: MenuItem,
    pub snapshot: MenuItem,
    pub videotrack: MenuItem,
    pub videotrack_menu: Menu,
    pub screen: MenuItem,
    pub screen_menu: Menu,
    pub aspect_ratio: MenuItem,
    pub aspect_ratio_menu: Menu,
    pub crop: MenuItem,
    pub crop_menu: Menu,
    pub deinterlace: MenuItem,
    pub deinterlace_menu: Menu,
    pub deinterlace_mode: MenuItem,
    pub deinterlace_mode_menu: Menu,
    pub postprocessing: MenuItem,
    pub postprocessing_menu: Menu,

    // --- Subtitles menu ---
    pub subtitles_menu: Menu,
    pub subtitle_track: MenuItem,
    pub subtitle_tracks_menu: Menu,
    pub open_subtitle_file: MenuItem,
    pub subtitle_size: MenuItem,
    pub subtitle_size_view: ViewControl,
    pub subtitle_size_view_offset_constraint: LayoutConstraintControl,
    pub subtitle_size_label: TextFieldControl,
    pub subtitle_size_smaller_label: TextFieldControl,
    pub subtitle_size_larger_label: TextFieldControl,
    pub subtitle_size_slider: SliderControl,
    pub subtitle_size_text_field: TextFieldControl,
    pub subtitle_textcolor_menu: Menu,
    pub subtitle_textcolor: MenuItem,
    pub subtitle_bgcolor_menu: Menu,
    pub subtitle_bgcolor: MenuItem,
    pub subtitle_bgopacity: MenuItem,
    pub subtitle_bgopacity_view: ViewControl,
    pub subtitle_bgopacity_view_offset_constraint: LayoutConstraintControl,
    pub subtitle_bgopacity_label: TextFieldControl,
    pub subtitle_bgopacity_label_gray: TextFieldControl,
    pub subtitle_bgopacity_sld: SliderControl,
    pub subtitle_outlinethickness_menu: Menu,
    pub subtitle_outlinethickness: MenuItem,
    pub teletext: MenuItem,
    pub teletext_transparent: MenuItem,
    pub teletext_index: MenuItem,
    pub teletext_red: MenuItem,
    pub teletext_green: MenuItem,
    pub teletext_yellow: MenuItem,
    pub teletext_blue: MenuItem,

    // --- Window menu ---
    pub window_menu: Menu,
    pub minimize: MenuItem,
    pub zoom_window: MenuItem,
    pub player: MenuItem,
    pub controller: MenuItem,
    pub audioeffects: MenuItem,
    pub videoeffects: MenuItem,
    pub bookmarks: MenuItem,
    pub play_queue: MenuItem,
    pub detached_audio_window: MenuItem,
    pub info: MenuItem,
    pub errors_and_warnings: MenuItem,
    pub messages: MenuItem,
    pub bring_atf: MenuItem,

    // --- Help menu ---
    pub help_menu: Menu,
    pub help: MenuItem,
    pub documentation: MenuItem,
    pub license: MenuItem,
    pub website: MenuItem,
    pub donation: MenuItem,
    pub forum: MenuItem,

    // --- Dock menu ---
    pub dock_menu_play: MenuItem,
    pub dock_menu_stop: MenuItem,
    pub dock_menu_next: MenuItem,
    pub dock_menu_previous: MenuItem,
    pub dock_menu_mute: MenuItem,

    // --- Vout menu ---
    pub vout_menu: Menu,
    pub vout_menu_play: MenuItem,
    pub vout_menu_stop: MenuItem,
    pub vout_menu_record: MenuItem,
    pub vout_menu_prev: MenuItem,
    pub vout_menu_next: MenuItem,
    pub vout_menu_volup: MenuItem,
    pub vout_menu_voldown: MenuItem,
    pub vout_menu_mute: MenuItem,
    pub vout_menu_audiotrack: MenuItem,
    pub vout_menu_audiotrack_menu: Menu,
    pub vout_menu_videotrack: MenuItem,
    pub vout_menu_videotrack_menu: Menu,
    pub vout_menu_open_subtitle_file: MenuItem,
    pub vout_menu_subtitlestrack: MenuItem,
    pub vout_menu_subtitlestrack_menu: Menu,
    pub vout_menu_fullscreen: MenuItem,
    pub vout_menu_snapshot: MenuItem,

    // --- Playlist save accessory ---
    pub playlist_save_accessory_view: ViewControl,
    pub playlist_save_accessory_popup: PopUpButtonControl,
    pub playlist_save_accessory_text: TextFieldControl,

    // --- Readonly renderer controller ---
    pub renderer_menu_controller: RendererMenuController,
}

impl Default for MainMenuOutlets {
    fn default() -> Self {
        Self::new()
    }
}

impl MainMenuOutlets {
    /// Initializes all `VLCMainMenu` outlets with canonical identifiers, default titles,
    /// and wired `MainMenuAction` selectors matching `VLCMainMenu.h`.
    pub fn new() -> Self {
        Self {
            // Main menu
            about: MenuItem::new("about", "About VLC").with_action(MainMenuAction::ShowAbout),
            prefs: MenuItem::new("prefs", "Settings…").with_action(MainMenuAction::ShowPreferences),
            check_for_update: MenuItem::new("checkForUpdate", "Check for Updates…"),
            extensions: MenuItem::new("extensions", "Extensions"),
            extensions_menu: Menu::new("extensionsMenu", "Extensions"),
            addon_manager: MenuItem::new("addonManager", "Addons Manager")
                .with_action(MainMenuAction::OpenAddonManager),
            add_intf: MenuItem::new("add_intf", "Add Interface"),
            add_intf_menu: Menu::new("add_intfMenu", "Add Interface"),
            services: MenuItem::new("services", "Services"),
            hide: MenuItem::new("hide", "Hide VLC"),
            hide_others: MenuItem::new("hide_others", "Hide Others"),
            show_all: MenuItem::new("show_all", "Show All"),
            quit: MenuItem::new("quit", "Quit VLC"),

            // File menu
            file_menu: Menu::new("fileMenu", "File"),
            open_file: MenuItem::new("open_file", "Open File…")
                .with_action(MainMenuAction::IntfOpenFile),
            open_generic: MenuItem::new("open_generic", "Advanced Open File…")
                .with_action(MainMenuAction::IntfOpenFileGeneric),
            open_disc: MenuItem::new("open_disc", "Open Disc…")
                .with_action(MainMenuAction::IntfOpenDisc),
            open_net: MenuItem::new("open_net", "Open Network…")
                .with_action(MainMenuAction::IntfOpenNet),
            open_capture: MenuItem::new("open_capture", "Open Capture Device…")
                .with_action(MainMenuAction::IntfOpenCapture),
            connect_to_server: MenuItem::new("connect_to_server", "Connect to Server…")
                .with_action(MainMenuAction::IntfConnectToServer),
            open_recent: MenuItem::new("open_recent", "Open Recent"),
            recent_streams: MenuItem::new("recent_streams", "Open Recent Streams"),
            recent_streams_menu: Menu::new("recent_streamsMenu", "Open Recent Streams"),
            close_window: MenuItem::new("close_window", "Close Window"),
            convert_and_save: MenuItem::new("convertandsave", "Convert / Stream…")
                .with_action(MainMenuAction::ShowConvertAndSave),
            save_playlist: MenuItem::new("save_playlist", "Save Playlist…")
                .with_action(MainMenuAction::SavePlaylist),
            save_playqueue_to_library: MenuItem::new(
                "savePlayqueueToLibrary",
                "Save Play Queue to Library",
            )
            .with_action(MainMenuAction::SavePlayQueueToLibrary),
            reveal_in_finder: MenuItem::new("revealInFinder", "Reveal in Finder"),

            // Edit menu
            edit_menu: Menu::new("editMenu", "Edit"),
            cut_item: MenuItem::new("cutItem", "Cut"),
            mcopy_item: MenuItem::new("mcopyItem", "Copy"),
            paste_item: MenuItem::new("pasteItem", "Paste"),
            clear_item: MenuItem::new("clearItem", "Delete"),
            select_all: MenuItem::new("select_all", "Select All"),
            find_item: MenuItem::new("findItem", "Find…"),

            // View menu
            view_menu: Menu::new("viewMenu", "View"),
            toggle_jump_buttons: MenuItem::new("toggleJumpButtons", "Show Previous & Next Buttons"),
            toggle_playmode_buttons: MenuItem::new(
                "togglePlaymodeButtons",
                "Show Shuffle & Repeat Buttons",
            ),
            toggle_effects_button: MenuItem::new("toggleEffectsButton", "Show Effects Button"),

            // Controls menu
            controls_menu: Menu::new("controlsMenu", "Controls"),
            play: MenuItem::new("play", "Play").with_action(MainMenuAction::Play),
            stop: MenuItem::new("stop", "Stop").with_action(MainMenuAction::Stop),
            record: MenuItem::new("record", "Record").with_action(MainMenuAction::ToggleRecord),
            rate: MenuItem::new("rate", "Playback Speed")
                .with_action(MainMenuAction::SetPlaybackRate),
            rate_view: ViewControl::new("rate_view"),
            rate_view_offset_constraint: LayoutConstraintControl::new(
                "rate_view_offset_constraint",
                0.0,
            ),
            rate_label: TextFieldControl::new("rateLabel"),
            rate_slower_label: TextFieldControl::new("rate_slowerLabel"),
            rate_normal_label: TextFieldControl::new("rate_normalLabel"),
            rate_faster_label: TextFieldControl::new("rate_fasterLabel"),
            rate_sld: SliderControl::new("rate_sld", -3.0, 3.0, 0.0),
            rate_text_field: TextFieldControl::new("rateTextField"),
            track_synchronization: MenuItem::new("trackSynchronization", "Track Synchronization")
                .with_action(MainMenuAction::ShowTrackSynchronization),
            previous: MenuItem::new("previous", "Previous").with_action(MainMenuAction::Prev),
            next: MenuItem::new("next", "Next").with_action(MainMenuAction::Next),
            random: MenuItem::new("random", "Shuffle").with_action(MainMenuAction::Random),
            repeat: MenuItem::new("repeat", "Repeat").with_action(MainMenuAction::Repeat),
            a_to_b_loop: MenuItem::new("AtoBloop", "A->B Loop")
                .with_action(MainMenuAction::ToggleAtoBLoop),
            lyrics: MenuItem::new("lyrics", "Lyrics"),
            library_play_queue_mode: MenuItem::new("libraryPlayQueueMode", "Play Queue Mode")
                .with_action(MainMenuAction::ToggleLibraryPlayQueueMode),
            sort_play_queue: MenuItem::new("sortPlayQueue", "Sort Play Queue"),
            quit_after_pb: MenuItem::new("quitAfterPB", "Quit after Playback")
                .with_action(MainMenuAction::QuitAfterPlayback),
            fwd: MenuItem::new("fwd", "Step Forward").with_action(MainMenuAction::Forward),
            bwd: MenuItem::new("bwd", "Step Backward").with_action(MainMenuAction::Backward),
            jump_to_time: MenuItem::new("jumpToTime", "Jump to Time")
                .with_action(MainMenuAction::GoToSpecificTime),
            renderer_menu: Menu::new("rendererMenu", "Renderer"),
            renderer_menu_item: MenuItem::new("rendererMenuItem", "Renderer"),
            renderer_none_item: MenuItem::new("rendererNoneItem", "No Renderer")
                .with_action(MainMenuAction::SelectRenderer),
            program: MenuItem::new("program", "Program"),
            program_menu: Menu::new("programMenu", "Program"),
            title: MenuItem::new("title", "Title"),
            title_menu: Menu::new("titleMenu", "Title"),
            chapter: MenuItem::new("chapter", "Chapter"),
            chapter_menu: Menu::new("chapterMenu", "Chapter"),

            // Audio menu
            audio_menu: Menu::new("audioMenu", "Audio"),
            vol_up: MenuItem::new("vol_up", "Increase Volume")
                .with_action(MainMenuAction::VolumeUp),
            vol_down: MenuItem::new("vol_down", "Decrease Volume")
                .with_action(MainMenuAction::VolumeDown),
            mute: MenuItem::new("mute", "Mute").with_action(MainMenuAction::Mute),
            audiotrack: MenuItem::new("audiotrack", "Audio Track"),
            audiotrack_menu: Menu::new("audiotrackMenu", "Audio Track"),
            channels: MenuItem::new("channels", "Stereo Mode"),
            channels_menu: Menu::new("channelsMenu", "Stereo Mode"),
            audio_device: MenuItem::new("audioDevice", "Audio Device"),
            audio_device_menu: Menu::new("audioDeviceMenu", "Audio Device"),
            visual: MenuItem::new("visual", "Visualizations"),
            visual_menu: Menu::new("visualMenu", "Visualizations"),

            // Video menu
            video_menu: Menu::new("videoMenu", "Video"),
            half_window: MenuItem::new("half_window", "Half Size")
                .with_action(MainMenuAction::ResizeVideoWindow),
            normal_window: MenuItem::new("normal_window", "Normal Size")
                .with_action(MainMenuAction::ResizeVideoWindow),
            double_window: MenuItem::new("double_window", "Double Size")
                .with_action(MainMenuAction::ResizeVideoWindow),
            fittoscreen: MenuItem::new("fittoscreen", "Fit to Screen")
                .with_action(MainMenuAction::ResizeVideoWindow),
            fullscreen_item: MenuItem::new("fullscreenItem", "Fullscreen")
                .with_action(MainMenuAction::ToggleFullscreen),
            floatontop: MenuItem::new("floatontop", "Float on Top")
                .with_action(MainMenuAction::FloatOnTop),
            snapshot: MenuItem::new("snapshot", "Snapshot")
                .with_action(MainMenuAction::CreateVideoSnapshot),
            videotrack: MenuItem::new("videotrack", "Video Track"),
            videotrack_menu: Menu::new("videotrackMenu", "Video Track"),
            screen: MenuItem::new("screen", "Fullscreen Video Device"),
            screen_menu: Menu::new("screenMenu", "Fullscreen Video Device"),
            aspect_ratio: MenuItem::new("aspect_ratio", "Aspect Ratio"),
            aspect_ratio_menu: Menu::new("aspect_ratioMenu", "Aspect Ratio"),
            crop: MenuItem::new("crop", "Crop"),
            crop_menu: Menu::new("cropMenu", "Crop"),
            deinterlace: MenuItem::new("deinterlace", "Deinterlace"),
            deinterlace_menu: Menu::new("deinterlaceMenu", "Deinterlace"),
            deinterlace_mode: MenuItem::new("deinterlace_mode", "Deinterlace Mode"),
            deinterlace_mode_menu: Menu::new("deinterlace_modeMenu", "Deinterlace Mode"),
            postprocessing: MenuItem::new("postprocessing", "Post processing"),
            postprocessing_menu: Menu::new("postprocessingMenu", "Post processing"),

            // Subtitles menu
            subtitles_menu: Menu::new("subtitlesMenu", "Subtitles"),
            subtitle_track: MenuItem::new("subtitle_track", "Subtitles Track"),
            subtitle_tracks_menu: Menu::new("subtitle_tracksMenu", "Subtitles Track"),
            open_subtitle_file: MenuItem::new("openSubtitleFile", "Add Subtitle File…")
                .with_action(MainMenuAction::AddSubtitleFile),
            subtitle_size: MenuItem::new("subtitleSize", "Text Size")
                .with_action(MainMenuAction::SubtitleSize),
            subtitle_size_view: ViewControl::new("subtitleSizeView"),
            subtitle_size_view_offset_constraint: LayoutConstraintControl::new(
                "subtitleSizeViewOffsetConstraint",
                0.0,
            ),
            subtitle_size_label: TextFieldControl::new("subtitleSizeLabel"),
            subtitle_size_smaller_label: TextFieldControl::new("subtitleSizeSmallerLabel"),
            subtitle_size_larger_label: TextFieldControl::new("subtitleSizeLargerLabel"),
            subtitle_size_slider: SliderControl::new("subtitleSizeSlider", 1.0, 5.0, 3.0),
            subtitle_size_text_field: TextFieldControl::new("subtitleSizeTextField"),
            subtitle_textcolor_menu: Menu::new("subtitle_textcolorMenu", "Text Color"),
            subtitle_textcolor: MenuItem::new("subtitle_textcolor", "Text Color"),
            subtitle_bgcolor_menu: Menu::new("subtitle_bgcolorMenu", "Background Color"),
            subtitle_bgcolor: MenuItem::new("subtitle_bgcolor", "Background Color"),
            subtitle_bgopacity: MenuItem::new("subtitle_bgopacity", "Background Opacity")
                .with_action(MainMenuAction::SwitchSubtitleBackgroundOpacity),
            subtitle_bgopacity_view: ViewControl::new("subtitle_bgopacity_view"),
            subtitle_bgopacity_view_offset_constraint: LayoutConstraintControl::new(
                "subtitle_bgopacity_view_offset_constraint",
                0.0,
            ),
            subtitle_bgopacity_label: TextFieldControl::new("subtitle_bgopacityLabel"),
            subtitle_bgopacity_label_gray: TextFieldControl::new("subtitle_bgopacityLabel_gray"),
            subtitle_bgopacity_sld: SliderControl::new("subtitle_bgopacity_sld", 0.0, 255.0, 0.0),
            subtitle_outlinethickness_menu: Menu::new(
                "subtitle_outlinethicknessMenu",
                "Outline Thickness",
            ),
            subtitle_outlinethickness: MenuItem::new(
                "subtitle_outlinethickness",
                "Outline Thickness",
            ),
            teletext: MenuItem::new("teletext", "Teletext"),
            teletext_transparent: MenuItem::new("teletext_transparent", "Transparent")
                .with_action(MainMenuAction::TelxTransparent),
            teletext_index: MenuItem::new("teletext_index", "Index")
                .with_action(MainMenuAction::TelxNavLink),
            teletext_red: MenuItem::new("teletext_red", "Red")
                .with_action(MainMenuAction::TelxNavLink),
            teletext_green: MenuItem::new("teletext_green", "Green")
                .with_action(MainMenuAction::TelxNavLink),
            teletext_yellow: MenuItem::new("teletext_yellow", "Yellow")
                .with_action(MainMenuAction::TelxNavLink),
            teletext_blue: MenuItem::new("teletext_blue", "Blue")
                .with_action(MainMenuAction::TelxNavLink),

            // Window menu
            window_menu: Menu::new("windowMenu", "Window"),
            minimize: MenuItem::new("minimize", "Minimize"),
            zoom_window: MenuItem::new("zoom_window", "Zoom"),
            player: MenuItem::new("player", "Player").with_action(MainMenuAction::ShowMainWindow),
            controller: MenuItem::new("controller", "Main Window")
                .with_action(MainMenuAction::ShowMainWindow),
            audioeffects: MenuItem::new("audioeffects", "Audio Effects")
                .with_action(MainMenuAction::ShowAudioEffects),
            videoeffects: MenuItem::new("videoeffects", "Video Effects")
                .with_action(MainMenuAction::ShowVideoEffects),
            bookmarks: MenuItem::new("bookmarks", "Bookmarks")
                .with_action(MainMenuAction::ShowBookmarks),
            play_queue: MenuItem::new("playQueue", "Play Queue")
                .with_action(MainMenuAction::ShowPlayQueue),
            detached_audio_window: MenuItem::new("detachedAudioWindow", "Detached Audio Window"),
            info: MenuItem::new("info", "Media Information")
                .with_action(MainMenuAction::ShowInformationPanel),
            errors_and_warnings: MenuItem::new("errorsAndWarnings", "Errors and Warnings")
                .with_action(MainMenuAction::ShowErrorsAndWarnings),
            messages: MenuItem::new("messages", "Messages")
                .with_action(MainMenuAction::ShowMessagesPanel),
            bring_atf: MenuItem::new("bring_atf", "Bring All to Front"),

            // Help menu
            help_menu: Menu::new("helpMenu", "Help"),
            help: MenuItem::new("help", "VLC media player Help…")
                .with_action(MainMenuAction::ShowHelp),
            documentation: MenuItem::new("documentation", "Online Documentation…")
                .with_action(MainMenuAction::OpenDocumentation),
            license: MenuItem::new("license", "License").with_action(MainMenuAction::ShowLicense),
            website: MenuItem::new("website", "VideoLAN Website…")
                .with_action(MainMenuAction::OpenWebsite),
            donation: MenuItem::new("donation", "Make a Donation…")
                .with_action(MainMenuAction::OpenDonate),
            forum: MenuItem::new("forum", "Online Forum…").with_action(MainMenuAction::OpenForum),

            // Dock menu
            dock_menu_play: MenuItem::new("dockMenuplay", "Play")
                .with_action(MainMenuAction::Play),
            dock_menu_stop: MenuItem::new("dockMenustop", "Stop")
                .with_action(MainMenuAction::Stop),
            dock_menu_next: MenuItem::new("dockMenunext", "Next")
                .with_action(MainMenuAction::Next),
            dock_menu_previous: MenuItem::new("dockMenuprevious", "Previous")
                .with_action(MainMenuAction::Prev),
            dock_menu_mute: MenuItem::new("dockMenumute", "Mute")
                .with_action(MainMenuAction::Mute),

            // Vout menu
            vout_menu: Menu::new("voutMenu", "Video"),
            vout_menu_play: MenuItem::new("voutMenuplay", "Play")
                .with_action(MainMenuAction::Play),
            vout_menu_stop: MenuItem::new("voutMenustop", "Stop")
                .with_action(MainMenuAction::Stop),
            vout_menu_record: MenuItem::new("voutMenuRecord", "Record")
                .with_action(MainMenuAction::ToggleRecord),
            vout_menu_prev: MenuItem::new("voutMenuprev", "Previous")
                .with_action(MainMenuAction::Prev),
            vout_menu_next: MenuItem::new("voutMenunext", "Next")
                .with_action(MainMenuAction::Next),
            vout_menu_volup: MenuItem::new("voutMenuvolup", "Increase Volume")
                .with_action(MainMenuAction::VolumeUp),
            vout_menu_voldown: MenuItem::new("voutMenuvoldown", "Decrease Volume")
                .with_action(MainMenuAction::VolumeDown),
            vout_menu_mute: MenuItem::new("voutMenumute", "Mute")
                .with_action(MainMenuAction::Mute),
            vout_menu_audiotrack: MenuItem::new("voutMenuAudiotrack", "Audio Track"),
            vout_menu_audiotrack_menu: Menu::new("voutMenuAudiotrackMenu", "Audio Track"),
            vout_menu_videotrack: MenuItem::new("voutMenuVideotrack", "Video Track"),
            vout_menu_videotrack_menu: Menu::new("voutMenuVideotrackMenu", "Video Track"),
            vout_menu_open_subtitle_file: MenuItem::new(
                "voutMenuOpenSubtitleFile",
                "Add Subtitle File…",
            )
            .with_action(MainMenuAction::AddSubtitleFile),
            vout_menu_subtitlestrack: MenuItem::new("voutMenuSubtitlestrack", "Subtitles Track"),
            vout_menu_subtitlestrack_menu: Menu::new(
                "voutMenuSubtitlestrackMenu",
                "Subtitles Track",
            ),
            vout_menu_fullscreen: MenuItem::new("voutMenufullscreen", "Fullscreen")
                .with_action(MainMenuAction::ToggleFullscreen),
            vout_menu_snapshot: MenuItem::new("voutMenusnapshot", "Snapshot")
                .with_action(MainMenuAction::CreateVideoSnapshot),

            // Playlist save accessory
            playlist_save_accessory_view: ViewControl::new("playlistSaveAccessoryView"),
            playlist_save_accessory_popup: PopUpButtonControl::new("playlistSaveAccessoryPopup"),
            playlist_save_accessory_text: TextFieldControl::new("playlistSaveAccessoryText"),

            // Readonly controller
            renderer_menu_controller: RendererMenuController::new(),
        }
    }

    /// Returns a mutable reference to one of the top-level `NSMenu` outlets by section.
    pub fn section_menu_mut(&mut self, section: MainMenuSection) -> Option<&mut Menu> {
        match section {
            MainMenuSection::File => Some(&mut self.file_menu),
            MainMenuSection::Edit => Some(&mut self.edit_menu),
            MainMenuSection::View => Some(&mut self.view_menu),
            MainMenuSection::Controls => Some(&mut self.controls_menu),
            MainMenuSection::Audio => Some(&mut self.audio_menu),
            MainMenuSection::Video => Some(&mut self.video_menu),
            MainMenuSection::Subtitles => Some(&mut self.subtitles_menu),
            MainMenuSection::Window => Some(&mut self.window_menu),
            MainMenuSection::Help => Some(&mut self.help_menu),
            MainMenuSection::Vout => Some(&mut self.vout_menu),
            MainMenuSection::Main
            | MainMenuSection::Dock
            | MainMenuSection::PlaylistSaveAccessory => None,
        }
    }
}

/// Rust trait capturing the full `@interface VLCMainMenu : NSObject<NSUserInterfaceValidations>`
/// contract from `modules/gui/macosx/menus/VLCMainMenu.h`.
pub trait VlcMainMenu {
    /// Cocoa `<NSUserInterfaceValidations>` protocol method: `- (BOOL)validateUserInterfaceItem:(id<NSValidatedUserInterfaceItem>)item;`.
    fn validate_user_interface_item(&self, item: &MenuItem) -> bool;

    /// `- (void)releaseRepresentedObjects:(NSMenu *)the_menu;`
    fn release_represented_objects(&mut self, menu: &mut Menu);

    /// `- (VLCRendererMenuController *)rendererMenuController;`
    fn renderer_menu_controller(&self) -> &RendererMenuController;

    /// `- (NSArray<NSMenuItem *> *)choicesForVideoOutput:(vout_thread_t *)vout variable:(const char *)variable;`
    fn choices_for_video_output(
        &self,
        vout: &VoutThreadHandle,
        variable: &str,
    ) -> Vec<MenuItem>;

    /// `- (NSArray<NSMenuItem *> *)fullscreenDisplayChoices;`
    fn fullscreen_display_choices(&self) -> Vec<MenuItem>;

    /// `- (void)showCustomVideoGeometryForVariable:(const char *)variable inWindow:(NSWindow *)window;`
    fn show_custom_video_geometry_for_variable(
        &mut self,
        variable: &str,
        window: &WindowHandle,
    ) -> VlcResult<()>;

    /// Unified `IBAction` dispatcher for all actions declared in `VLCMainMenu.h`.
    fn dispatch_action(
        &mut self,
        action: MainMenuAction,
        sender: Option<&MenuItem>,
    ) -> VlcResult<()>;

    fn open_addon_manager(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::OpenAddonManager, sender)
    }
    fn intf_open_file(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::IntfOpenFile, sender)
    }
    fn intf_open_file_generic(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::IntfOpenFileGeneric, sender)
    }
    fn intf_open_disc(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::IntfOpenDisc, sender)
    }
    fn intf_open_net(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::IntfOpenNet, sender)
    }
    fn intf_open_capture(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::IntfOpenCapture, sender)
    }
    fn intf_connect_to_server(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::IntfConnectToServer, sender)
    }
    fn save_playlist(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::SavePlaylist, sender)
    }
    fn save_play_queue_to_library(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::SavePlayQueueToLibrary, sender)
    }
    fn play(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::Play, sender)
    }
    fn stop(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::Stop, sender)
    }
    fn prev(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::Prev, sender)
    }
    fn next(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::Next, sender)
    }
    fn random(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::Random, sender)
    }
    fn repeat(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::Repeat, sender)
    }
    fn forward(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::Forward, sender)
    }
    fn backward(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::Backward, sender)
    }
    fn volume_up(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::VolumeUp, sender)
    }
    fn volume_down(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::VolumeDown, sender)
    }
    fn mute(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::Mute, sender)
    }
    fn go_to_specific_time(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::GoToSpecificTime, sender)
    }
    fn quit_after_playback(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::QuitAfterPlayback, sender)
    }
    fn toggle_record(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::ToggleRecord, sender)
    }
    fn set_playback_rate(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::SetPlaybackRate, sender)
    }
    fn toggle_a_to_b_loop(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::ToggleAtoBLoop, sender)
    }
    fn toggle_library_play_queue_mode(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::ToggleLibraryPlayQueueMode, sender)
    }
    fn select_renderer(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::SelectRenderer, sender)
    }
    fn toggle_fullscreen(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::ToggleFullscreen, sender)
    }
    fn resize_video_window(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::ResizeVideoWindow, sender)
    }
    fn float_on_top(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::FloatOnTop, sender)
    }
    fn create_video_snapshot(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::CreateVideoSnapshot, sender)
    }
    fn add_subtitle_file(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::AddSubtitleFile, sender)
    }
    fn subtitle_size(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::SubtitleSize, sender)
    }
    fn switch_subtitle_background_opacity(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::SwitchSubtitleBackgroundOpacity, sender)
    }
    fn telx_transparent(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::TelxTransparent, sender)
    }
    fn telx_nav_link(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::TelxNavLink, sender)
    }
    fn show_convert_and_save(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::ShowConvertAndSave, sender)
    }
    fn show_video_effects(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::ShowVideoEffects, sender)
    }
    fn show_audio_effects(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::ShowAudioEffects, sender)
    }
    fn show_track_synchronization(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::ShowTrackSynchronization, sender)
    }
    fn show_bookmarks(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::ShowBookmarks, sender)
    }
    fn show_information_panel(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::ShowInformationPanel, sender)
    }
    fn show_about(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::ShowAbout, sender)
    }
    fn show_license(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::ShowLicense, sender)
    }
    fn show_preferences(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::ShowPreferences, sender)
    }
    fn show_help(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::ShowHelp, sender)
    }
    fn open_documentation(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::OpenDocumentation, sender)
    }
    fn open_website(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::OpenWebsite, sender)
    }
    fn open_forum(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::OpenForum, sender)
    }
    fn open_donate(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::OpenDonate, sender)
    }
    fn show_errors_and_warnings(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::ShowErrorsAndWarnings, sender)
    }
    fn show_messages_panel(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::ShowMessagesPanel, sender)
    }
    fn show_main_window(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::ShowMainWindow, sender)
    }
    fn show_play_queue(&mut self, sender: Option<&MenuItem>) -> VlcResult<()> {
        self.dispatch_action(MainMenuAction::ShowPlayQueue, sender)
    }
}

/// Playback and window capability snapshot used for menu item validation
/// (`NSUserInterfaceValidations`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MainMenuValidationContext {
    pub has_active_media: bool,
    pub is_playing: bool,
    pub is_seekable: bool,
    pub has_video_output: bool,
    pub has_audio_output: bool,
    pub has_subtitles: bool,
    pub has_teletext: bool,
    pub play_queue_non_empty: bool,
    pub available_displays: Vec<String>,
}

/// Concrete pure-Rust `VLCMainMenu` state machine implementing `VlcMainMenu`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MainMenuModel {
    pub outlets: MainMenuOutlets,
    pub context: MainMenuValidationContext,
    pub custom_geometry_requests: Vec<(String, u64)>,
    pub dispatched_actions: Vec<MainMenuAction>,
}

impl MainMenuModel {
    pub fn new() -> Self {
        Self::default()
    }
}

impl VlcMainMenu for MainMenuModel {
    fn validate_user_interface_item(&self, item: &MenuItem) -> bool {
        if !item.enabled {
            return false;
        }
        match item.action {
            None => true,
            Some(
                MainMenuAction::Play
                | MainMenuAction::Prev
                | MainMenuAction::Next
                | MainMenuAction::SavePlaylist
                | MainMenuAction::SavePlayQueueToLibrary,
            ) => self.context.play_queue_non_empty || self.context.has_active_media,
            Some(MainMenuAction::Stop | MainMenuAction::ToggleRecord | MainMenuAction::ShowInformationPanel) => {
                self.context.has_active_media
            }
            Some(
                MainMenuAction::Forward
                | MainMenuAction::Backward
                | MainMenuAction::GoToSpecificTime
                | MainMenuAction::ToggleAtoBLoop,
            ) => self.context.has_active_media && self.context.is_seekable,
            Some(
                MainMenuAction::VolumeUp | MainMenuAction::VolumeDown | MainMenuAction::Mute,
            ) => self.context.has_audio_output,
            Some(
                MainMenuAction::ToggleFullscreen
                | MainMenuAction::ResizeVideoWindow
                | MainMenuAction::FloatOnTop
                | MainMenuAction::CreateVideoSnapshot,
            ) => self.context.has_video_output,
            Some(
                MainMenuAction::SubtitleSize | MainMenuAction::SwitchSubtitleBackgroundOpacity,
            ) => self.context.has_subtitles,
            Some(MainMenuAction::TelxTransparent | MainMenuAction::TelxNavLink) => {
                self.context.has_teletext
            }
            Some(_) => true,
        }
    }

    fn release_represented_objects(&mut self, menu: &mut Menu) {
        menu.release_represented_objects();
    }

    fn renderer_menu_controller(&self) -> &RendererMenuController {
        &self.outlets.renderer_menu_controller
    }

    fn choices_for_video_output(
        &self,
        vout: &VoutThreadHandle,
        variable: &str,
    ) -> Vec<MenuItem> {
        let Some(choices) = vout.variable_choices.get(variable) else {
            return Vec::new();
        };
        choices
            .iter()
            .enumerate()
            .map(|(idx, choice)| {
                let mut item = MenuItem::new(format!("{variable}_{idx}"), choice.title.clone())
                    .with_represented_object(choice.value.clone())
                    .with_tag(idx as isize);
                item.state = if choice.is_current {
                    ControlState::On
                } else {
                    ControlState::Off
                };
                item
            })
            .collect()
    }

    fn fullscreen_display_choices(&self) -> Vec<MenuItem> {
        self.context
            .available_displays
            .iter()
            .enumerate()
            .map(|(idx, name)| {
                MenuItem::new(format!("screen_{idx}"), name.clone())
                    .with_represented_object(VlcValue::Int(idx as i64))
                    .with_tag(idx as isize)
            })
            .collect()
    }

    fn show_custom_video_geometry_for_variable(
        &mut self,
        variable: &str,
        window: &WindowHandle,
    ) -> VlcResult<()> {
        if variable.is_empty() {
            return Err(VlcError::InvalidArg(
                "video geometry variable name cannot be empty".to_owned(),
            ));
        }
        self.custom_geometry_requests
            .push((variable.to_owned(), window.window_id));
        Ok(())
    }

    fn dispatch_action(
        &mut self,
        action: MainMenuAction,
        sender: Option<&MenuItem>,
    ) -> VlcResult<()> {
        if let Some(item) = sender {
            if !self.validate_user_interface_item(item) {
                return Err(VlcError::Unsupported(format!(
                    "action '{}' is disabled in current context",
                    action.selector_name()
                )));
            }
        }
        if action == MainMenuAction::SelectRenderer {
            let target = sender.and_then(|item| match &item.represented_object {
                Some(VlcValue::String(name)) => Some(name.clone()),
                _ => None,
            });
            self.outlets
                .renderer_menu_controller
                .select_renderer(target)?;
        }
        self.dispatched_actions.push(action);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selector_round_trip_covers_all_actions() {
        assert_eq!(ALL_MAIN_MENU_ACTIONS.len(), 54);
        for &action in ALL_MAIN_MENU_ACTIONS {
            let selector = action.selector_name();
            assert!(selector.ends_with(':'));
            assert_eq!(MainMenuAction::from_selector(selector), Some(action));
        }
        assert_eq!(MainMenuAction::from_selector("nonExistent:"), None);
    }

    #[test]
    fn release_represented_objects_clears_nested_items() {
        let mut model = MainMenuModel::new();
        let mut submenu = Menu::new("nested", "Nested");
        submenu.add_item(
            MenuItem::new("child", "Child")
                .with_represented_object(VlcValue::String("16:9".to_owned())),
        );

        let mut root_item = MenuItem::new("aspect", "Aspect Ratio")
            .with_represented_object(VlcValue::Int(42));
        root_item.submenu = Some(submenu);

        let mut menu = Menu::new("video", "Video");
        menu.add_item(root_item);

        model.release_represented_objects(&mut menu);

        assert!(menu.items[0].represented_object.is_none());
        let nested = menu.items[0].submenu.as_ref().expect("submenu exists");
        assert!(nested.items[0].represented_object.is_none());
    }

    #[test]
    fn validation_and_vout_choices_respect_context() {
        let mut model = MainMenuModel::new();
        let snapshot_item = model.outlets.snapshot.clone();
        assert!(!model.validate_user_interface_item(&snapshot_item));
        assert!(model.create_video_snapshot(Some(&snapshot_item)).is_err());

        model.context.has_video_output = true;
        assert!(model.validate_user_interface_item(&snapshot_item));
        assert!(model.create_video_snapshot(Some(&snapshot_item)).is_ok());

        let mut vout = VoutThreadHandle::new(7);
        vout.variable_choices.insert(
            "aspect-ratio".to_owned(),
            vec![
                VoutVariableChoice {
                    title: "Default".to_owned(),
                    value: VlcValue::String(String::new()),
                    is_current: false,
                },
                VoutVariableChoice {
                    title: "16:9".to_owned(),
                    value: VlcValue::String("16:9".to_owned()),
                    is_current: true,
                },
            ],
        );
        let items = model.choices_for_video_output(&vout, "aspect-ratio");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].state, ControlState::Off);
        assert_eq!(items[1].state, ControlState::On);
        assert_eq!(
            items[1].represented_object,
            Some(VlcValue::String("16:9".to_owned()))
        );
    }

    #[test]
    fn custom_geometry_and_renderer_selection_work() {
        let mut model = MainMenuModel::new();
        model
            .outlets
            .renderer_menu_controller
            .renderers
            .push("Living Room TV".to_owned());

        let renderer_item = MenuItem::new("chromecast", "Living Room TV")
            .with_action(MainMenuAction::SelectRenderer)
            .with_represented_object(VlcValue::String("Living Room TV".to_owned()));
        model
            .select_renderer(Some(&renderer_item))
            .expect("renderer selection succeeds");
        assert_eq!(
            model.renderer_menu_controller().selected_renderer.as_deref(),
            Some("Living Room TV")
        );

        let win = WindowHandle::new(1, "VLC");
        assert!(model.show_custom_video_geometry_for_variable("", &win).is_err());
        model
            .show_custom_video_geometry_for_variable("crop", &win)
            .expect("valid variable recorded");
        assert_eq!(model.custom_geometry_requests, vec![("crop".to_owned(), 1)]);
    }
}
