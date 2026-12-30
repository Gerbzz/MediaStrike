//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/dialogs_provider.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/dialogs/dialogs_provider.hpp`
//! - Copyright (C) 2006-2008 the VideoLAN team
//! - Authors: Clément Stenac <zorglub@videolan.org>, Jean-Baptiste Kempf <jb@videolan.org>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) / LGPL-2.1-or-later
//!
//! Provides the `DialogsProvider` interface, dialog visibility state machine,
//! extension filter definitions, popup menu tracking, and `DialogEvent` dispatch
//! types for the Qt GUI dialog subsystem.

use std::collections::{BTreeMap, VecDeque};
use std::fmt;

use crate::prelude::*;

/// Display title for combined media file filters (`TITLE_EXTENSIONS_MEDIA`).
pub const TITLE_EXTENSIONS_MEDIA: &str = "Media Files";
/// Display title for video file filters (`TITLE_EXTENSIONS_VIDEO`).
pub const TITLE_EXTENSIONS_VIDEO: &str = "Video Files";
/// Display title for audio file filters (`TITLE_EXTENSIONS_AUDIO`).
pub const TITLE_EXTENSIONS_AUDIO: &str = "Audio Files";
/// Display title for image file filters (`TITLE_EXTENSIONS_IMAGE`).
pub const TITLE_EXTENSIONS_IMAGE: &str = "Image Files";
/// Display title for playlist file filters (`TITLE_EXTENSIONS_PLAYLIST`).
pub const TITLE_EXTENSIONS_PLAYLIST: &str = "Playlist Files";
/// Display title for subtitle file filters (`TITLE_EXTENSIONS_SUBTITLE`).
pub const TITLE_EXTENSIONS_SUBTITLE: &str = "Subtitle Files";
/// Display title for all-files wildcard filter (`TITLE_EXTENSIONS_ALL`).
pub const TITLE_EXTENSIONS_ALL: &str = "All Files";
/// Wildcard extension pattern (`EXTENSIONS_ALL`).
pub const EXTENSIONS_ALL: &str = "*";

/// Bitmask flag for media file extension filter (`EXT_FILTER_MEDIA`).
pub const EXT_FILTER_MEDIA: u32 = 0x01;
/// Bitmask flag for video file extension filter (`EXT_FILTER_VIDEO`).
pub const EXT_FILTER_VIDEO: u32 = 0x02;
/// Bitmask flag for audio file extension filter (`EXT_FILTER_AUDIO`).
pub const EXT_FILTER_AUDIO: u32 = 0x04;
/// Bitmask flag for playlist file extension filter (`EXT_FILTER_PLAYLIST`).
pub const EXT_FILTER_PLAYLIST: u32 = 0x08;
/// Bitmask flag for subtitle file extension filter (`EXT_FILTER_SUBTITLE`).
pub const EXT_FILTER_SUBTITLE: u32 = 0x10;

/// Default filter mask used by `DialogsProvider::show_simple_open`.
pub const DEFAULT_SIMPLE_OPEN_FILTERS: u32 =
    EXT_FILTER_MEDIA | EXT_FILTER_VIDEO | EXT_FILTER_AUDIO | EXT_FILTER_PLAYLIST;

/// Appends a Qt-style extension filter segment (`"<title> ( <extensions> );;"`)
/// matching the upstream `ADD_EXT_FILTER` macro.
pub fn add_ext_filter(target: &mut String, title: &str, extensions: &str) {
    target.push_str(title);
    target.push_str(" ( ");
    target.push_str(extensions);
    target.push_str(" );;");
}

/// Builds a combined Qt file-dialog filter string from `EXT_FILTER_*` bitflags.
pub fn build_extension_filters(filter_mask: u32) -> String {
    let mut out = String::new();
    if (filter_mask & EXT_FILTER_MEDIA) != 0 {
        add_ext_filter(&mut out, TITLE_EXTENSIONS_MEDIA, "*.mkv *.mp4 *.avi *.mov *.mp3 *.flac");
    }
    if (filter_mask & EXT_FILTER_VIDEO) != 0 {
        add_ext_filter(&mut out, TITLE_EXTENSIONS_VIDEO, "*.mkv *.mp4 *.avi *.mov *.webm *.ts");
    }
    if (filter_mask & EXT_FILTER_AUDIO) != 0 {
        add_ext_filter(&mut out, TITLE_EXTENSIONS_AUDIO, "*.mp3 *.flac *.ogg *.opus *.wav *.aac");
    }
    if (filter_mask & EXT_FILTER_PLAYLIST) != 0 {
        add_ext_filter(&mut out, TITLE_EXTENSIONS_PLAYLIST, "*.m3u *.m3u8 *.pls *.xspf");
    }
    if (filter_mask & EXT_FILTER_SUBTITLE) != 0 {
        add_ext_filter(&mut out, TITLE_EXTENSIONS_SUBTITLE, "*.srt *.ass *.ssa *.sub *.vtt");
    }
    add_ext_filter(&mut out, TITLE_EXTENSIONS_ALL, EXTENSIONS_ALL);
    out
}

/// Visibility transition mode (`DialogsProvider::Mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DialogMode {
    Show,
    Hide,
    #[default]
    Toggle,
}

/// Alias matching upstream `DialogsProvider::Mode`.
pub type Mode = DialogMode;

/// Tab identifiers for `OpenDialog` (`OpenDialog::OpenTab`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OpenTab {
    #[default]
    OpenFileTab,
    OpenDiscTab,
    OpenNetTab,
    OpenCaptureTab,
}

/// Playlist type filter (`MLPlaylistListModel::PlaylistType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaylistType {
    #[default]
    All,
    Audio,
    Video,
}

/// Standard message box buttons (`QMessageBox::StandardButton`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StandardButton {
    #[default]
    NoButton = 0x0000_0000,
    Ok = 0x0000_0400,
    Save = 0x0000_0800,
    SaveAll = 0x0000_1000,
    Open = 0x0000_2000,
    Yes = 0x0000_4000,
    YesToAll = 0x0000_8000,
    No = 0x0001_0000,
    NoToAll = 0x0002_0000,
    Abort = 0x0004_0000,
    Retry = 0x0008_0000,
    Ignore = 0x0010_0000,
    Close = 0x0020_0000,
    Cancel = 0x0040_0000,
    Discard = 0x0080_0000,
    Help = 0x0100_0000,
    Apply = 0x0200_0000,
    Reset = 0x0400_0000,
}

/// Bitmask of standard buttons (`QMessageBox::StandardButtons`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct StandardButtons(pub u32);

impl StandardButtons {
    pub const NONE: Self = Self(0);

    pub const fn from_button(button: StandardButton) -> Self {
        Self(button as u32)
    }

    pub const fn with(self, button: StandardButton) -> Self {
        Self(self.0 | (button as u32))
    }

    pub const fn contains(self, button: StandardButton) -> bool {
        let bit = button as u32;
        bit != 0 && (self.0 & bit) == bit
    }
}

/// Message box icon (`QMessageBox::Icon`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MessageIcon {
    #[default]
    NoIcon,
    Information,
    Warning,
    Critical,
    Question,
}

/// Lightweight descriptor for `SharedInputItem`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SharedInputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
}

/// Lightweight descriptor for `PlaylistItem`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PlaylistItem {
    pub id: u64,
    pub title: String,
    pub uri: String,
}

/// Media library item identifier (`MLItemId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MlItemId {
    pub id: i64,
    pub item_type: i32,
}

/// All dialogs owned or managed by `DialogsProvider`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum DialogKind {
    Open,
    FirstRun,
    Extended,
    Messages,
    GotoTime,
    Vlm,
    Help,
    About,
    MediaInfo,
    Bookmark,
    Podcast,
    Plugin,
    Epg,
    Prefs,
    Update,
    Playlists,
    Synchro,
    Streaming,
}

impl fmt::Display for DialogKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Open => "OpenDialog",
            Self::FirstRun => "FirstRunWizard",
            Self::Extended => "ExtendedDialog",
            Self::Messages => "MessagesDialog",
            Self::GotoTime => "GotoTimeDialog",
            Self::Vlm => "VLMDialog",
            Self::Help => "HelpDialog",
            Self::About => "AboutDialog",
            Self::MediaInfo => "MediaInfoDialog",
            Self::Bookmark => "BookmarksDialog",
            Self::Podcast => "PodcastConfigDialog",
            Self::Plugin => "PluginDialog",
            Self::Epg => "EpgDialog",
            Self::Prefs => "PrefsDialog",
            Self::Update => "UpdateDialog",
            Self::Playlists => "PlaylistsDialog",
            Self::Synchro => "SynchroDialog",
            Self::Streaming => "StreamingDialog",
        };
        f.write_str(name)
    }
}

/// Signals emitted by `DialogsProvider` (`signals:` section).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DialogSignal {
    ReleaseMouseEvents,
    ShowToolbarEditorDialog,
    VisibleChanged { dialog: DialogKind, visible: bool },
    KeyDispatched(i32),
    PlaylistSaved,
    QuitRequested,
}

/// Popup menus managed by `DialogsProvider`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PopupMenuKind {
    Main,
    Video,
    Audio,
    Misc,
}

/// State of a popup menu instance.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PopupMenuState {
    pub active: bool,
    pub entries: Vec<String>,
}

/// Generic interface dialog arguments (`intf_dialog_args_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct IntfDialogArgs {
    pub dialog_id: i32,
    pub title: String,
    pub message: String,
    pub extensions: String,
    pub results: Vec<String>,
    pub save: bool,
    pub multiple: bool,
}

/// Event posted to `DialogsProvider::custom_event` (`DialogEvent`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DialogEvent {
    pub event_type: u32,
    pub i_dialog: i32,
    pub i_arg: i32,
    pub p_arg: Option<IntfDialogArgs>,
}

impl DialogEvent {
    /// Custom event type identifier (`DialogEvent::DialogEvent_Type`).
    pub const DIALOG_EVENT_TYPE: u32 = 1001;

    /// Constructs a new `DialogEvent`.
    pub fn new(i_dialog: i32, i_arg: i32, p_arg: Option<IntfDialogArgs>) -> Self {
        Self {
            event_type: Self::DIALOG_EVENT_TYPE,
            i_dialog,
            i_arg,
            p_arg,
        }
    }
}

/// Window/widget event categories inspected by `DialogsProvider::event_filter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FilterEventKind {
    Show,
    Hide,
    Close,
    KeyPress(i32),
    Other,
}

/// Internal tracking record for a lazily instantiated dialog.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DialogState {
    pub instantiated: bool,
    pub visible: bool,
    pub open_tab: OpenTab,
    pub messages_page: i32,
    pub active_playlist_type: Option<PlaylistType>,
    pub last_media_uri: Option<String>,
    pub last_ml_item: Option<MlItemId>,
    pub streaming_mrls: Vec<String>,
    pub streaming_options: Vec<String>,
    pub streaming_mode: bool,
}

/// Configuration & state snapshot for `qt_intf_t` references passed to `DialogsProvider`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QtIntfContext {
    pub default_directory: String,
    pub update_check_enabled: bool,
    pub vlm_enabled: bool,
}

/// Pure-Rust representation of VLC's `DialogsProvider`.
///
/// Mirrors all Q_PROPERTY visibility flags, dialog lifecycle helpers
/// (`ensure_dialog`, `toggle_dialog_visible`), popup menus, file/directory
/// prompt helpers, slot actions, and signal emissions.
#[derive(Debug, Clone)]
pub struct DialogsProvider {
    intf: QtIntfContext,
    is_dying: bool,
    dialogs: BTreeMap<DialogKind, DialogState>,
    popup_menu: Option<PopupMenuState>,
    video_popup_menu: Option<PopupMenuState>,
    audio_popup_menu: Option<PopupMenuState>,
    misc_popup_menu: Option<PopupMenuState>,
    signals: VecDeque<DialogSignal>,
    dispatched_keys: Vec<i32>,
    loaded_media_files: Vec<(EsCategory, u32, String)>,
    pending_open_dirs: Vec<(String, bool)>,
    save_playlist_count: usize,
}

impl Default for DialogsProvider {
    fn default() -> Self {
        Self::new(QtIntfContext::default())
    }
}

impl DialogsProvider {
    /// Creates a new `DialogsProvider` bound to a `QtIntfContext`.
    pub fn new(intf: QtIntfContext) -> Self {
        Self {
            intf,
            is_dying: false,
            dialogs: BTreeMap::new(),
            popup_menu: None,
            video_popup_menu: None,
            audio_popup_menu: None,
            misc_popup_menu: None,
            signals: VecDeque::new(),
            dispatched_keys: Vec::new(),
            loaded_media_files: Vec::new(),
            pending_open_dirs: Vec::new(),
            save_playlist_count: 0,
        }
    }

    /// Returns whether shutdown has been requested (`isDying()`).
    pub fn is_dying(&self) -> bool {
        self.is_dying
    }

    /// Returns a reference to the associated interface context.
    pub fn intf(&self) -> &QtIntfContext {
        &self.intf
    }

    /// Pops the oldest emitted `DialogSignal`, if any.
    pub fn pop_signal(&mut self) -> Option<DialogSignal> {
        self.signals.pop_front()
    }

    /// Drains all queued signals into a `Vec`.
    pub fn drain_signals(&mut self) -> Vec<DialogSignal> {
        self.signals.drain(..).collect()
    }

    /// Returns recorded keys dispatched via `send_key`.
    pub fn dispatched_keys(&self) -> &[i32] {
        &self.dispatched_keys
    }

    /// Returns recorded `load_media_file` requests `(category, filter_mask, title)`.
    pub fn loaded_media_files(&self) -> &[(EsCategory, u32, String)] {
        &self.loaded_media_files
    }

    /// Returns recorded directory open/append operations `(path, append)`.
    pub fn pending_open_dirs(&self) -> &[(String, bool)] {
        &self.pending_open_dirs
    }

    /// Returns the number of times `save_playing_to_playlist` was invoked.
    pub fn save_playlist_count(&self) -> usize {
        self.save_playlist_count
    }

    /// Returns the tracked state for a specific dialog, if instantiated.
    pub fn dialog_state(&self, kind: DialogKind) -> Option<&DialogState> {
        self.dialogs.get(&kind)
    }

    /// Returns the popup menu state for `kind`, if created.
    pub fn popup_menu(&self, kind: PopupMenuKind) -> Option<&PopupMenuState> {
        match kind {
            PopupMenuKind::Main => self.popup_menu.as_ref(),
            PopupMenuKind::Video => self.video_popup_menu.as_ref(),
            PopupMenuKind::Audio => self.audio_popup_menu.as_ref(),
            PopupMenuKind::Misc => self.misc_popup_menu.as_ref(),
        }
    }

    /// Lazily ensures a dialog exists (`ensureDialog`).
    pub fn ensure_dialog(&mut self, kind: DialogKind) -> &mut DialogState {
        self.dialogs.entry(kind).or_insert_with(|| DialogState {
            instantiated: true,
            ..DialogState::default()
        })
    }

    /// Sets a dialog's visibility and emits `VisibleChanged` on transitions.
    pub fn set_dialog_visible(&mut self, kind: DialogKind, visible: bool) {
        let prev = {
            let state = self.ensure_dialog(kind);
            let prev = state.visible;
            state.visible = visible;
            prev
        };
        if prev != visible {
            self.signals
                .push_back(DialogSignal::VisibleChanged { dialog: kind, visible });
        }
    }

    /// Toggles a dialog's visibility (`toggleDialogVisible`).
    pub fn toggle_dialog_visible(&mut self, kind: DialogKind) {
        let next = !self.is_dialog_visible(kind);
        self.set_dialog_visible(kind, next);
    }

    /// Applies an explicit `DialogMode` (`Show`, `Hide`, `Toggle`) to a dialog.
    pub fn apply_dialog_mode(&mut self, kind: DialogKind, mode: DialogMode) {
        match mode {
            DialogMode::Show => self.set_dialog_visible(kind, true),
            DialogMode::Hide => {
                if self.dialogs.contains_key(&kind) {
                    self.set_dialog_visible(kind, false);
                }
            }
            DialogMode::Toggle => self.toggle_dialog_visible(kind),
        }
    }

    /// Returns whether `kind` is currently visible.
    pub fn is_dialog_visible(&self, kind: DialogKind) -> bool {
        self.dialogs.get(&kind).is_some_and(|d| d.visible)
    }

    // --- Q_PROPERTY visibility accessors ---

    pub fn open_dialog_visible(&self) -> bool {
        self.is_dialog_visible(DialogKind::Open)
    }

    pub fn first_run_dialog_visible(&self) -> bool {
        self.is_dialog_visible(DialogKind::FirstRun)
    }

    pub fn extended_dialog_visible(&self) -> bool {
        self.is_dialog_visible(DialogKind::Extended)
    }

    pub fn messages_dialog_visible(&self) -> bool {
        self.is_dialog_visible(DialogKind::Messages)
    }

    pub fn goto_time_dialog_visible(&self) -> bool {
        self.is_dialog_visible(DialogKind::GotoTime)
    }

    pub fn vlm_dialog_visible(&self) -> bool {
        self.is_dialog_visible(DialogKind::Vlm)
    }

    pub fn help_dialog_visible(&self) -> bool {
        self.is_dialog_visible(DialogKind::Help)
    }

    pub fn about_dialog_visible(&self) -> bool {
        self.is_dialog_visible(DialogKind::About)
    }

    pub fn media_info_dialog_visible(&self) -> bool {
        self.is_dialog_visible(DialogKind::MediaInfo)
    }

    pub fn bookmark_dialog_visible(&self) -> bool {
        self.is_dialog_visible(DialogKind::Bookmark)
    }

    pub fn podcast_dialog_visible(&self) -> bool {
        self.is_dialog_visible(DialogKind::Podcast)
    }

    pub fn plugin_dialog_visible(&self) -> bool {
        self.is_dialog_visible(DialogKind::Plugin)
    }

    /// Preserves upstream property spelling (`egpDialogVisible`).
    pub fn egp_dialog_visible(&self) -> bool {
        self.is_dialog_visible(DialogKind::Epg)
    }

    /// Alias with corrected spelling for `egp_dialog_visible`.
    pub fn epg_dialog_visible(&self) -> bool {
        self.egp_dialog_visible()
    }

    pub fn prefs_dialog_visible(&self) -> bool {
        self.is_dialog_visible(DialogKind::Prefs)
    }

    pub fn update_dialog_visible(&self) -> bool {
        self.is_dialog_visible(DialogKind::Update)
    }

    // --- Static / helper dialog queries ---

    /// Builds a simple open filter specification (`showSimpleOpen`).
    /// Returns `[filter_string, initial_path]` (or `[filter_string]` if `path` is empty)
    /// when invoked headlessly without a windowing server.
    pub fn show_simple_open(&self, help: &str, filters: u32, path: &str) -> Vec<String> {
        let effective_filters = if filters == 0 {
            DEFAULT_SIMPLE_OPEN_FILTERS
        } else {
            filters
        };
        let mut spec = build_extension_filters(effective_filters);
        if !help.is_empty() {
            spec.push_str(" # ");
            spec.push_str(help);
        }
        if path.is_empty() {
            vec![spec]
        } else {
            vec![spec, path.to_string()]
        }
    }

    /// Resolves the directory dialog initial path (`getDirectoryDialog`).
    pub fn get_directory_dialog(intf: &QtIntfContext) -> Option<String> {
        if intf.default_directory.is_empty() {
            None
        } else {
            Some(intf.default_directory.clone())
        }
    }

    /// Computes a normalized save-file dialog descriptor (`getSaveFileName`).
    pub fn get_save_file_name(
        caption: &str,
        dir: &str,
        filter: &str,
        selected_filter: Option<&mut String>,
    ) -> Option<String> {
        if let Some(sel) = selected_filter {
            *sel = if filter.is_empty() {
                build_extension_filters(0)
            } else {
                filter.to_string()
            };
        }
        if dir.is_empty() && caption.is_empty() {
            None
        } else if dir.is_empty() {
            Some(caption.to_string())
        } else {
            Some(dir.to_string())
        }
    }

    /// Returns a text-prompt default value if non-empty (`getTextDialog`).
    pub fn get_text_dialog(
        _title: &str,
        _label: &str,
        placeholder: &str,
        ok: Option<&mut bool>,
    ) -> Option<String> {
        if placeholder.is_empty() {
            if let Some(flag) = ok {
                *flag = false;
            }
            None
        } else {
            if let Some(flag) = ok {
                *flag = true;
            }
            Some(placeholder.to_string())
        }
    }

    // --- Event hooks ---

    /// Dispatches a `DialogEvent` (`customEvent`).
    pub fn custom_event(&mut self, event: &DialogEvent) -> VlcResult<()> {
        if event.event_type != DialogEvent::DIALOG_EVENT_TYPE {
            return Err(VlcError::InvalidArg(format!(
                "unexpected dialog event type: {}",
                event.event_type
            )));
        }
        if self.is_dying {
            return Err(VlcError::Generic("dialogs provider is shutting down".to_string()));
        }

        if let Some(mut args) = event.p_arg.clone() {
            return self.open_file_generic_dialog(&mut args);
        }

        match event.i_dialog {
            0 => self.open_dialog(),
            1 => self.prefs_dialog(),
            2 => self.messages_dialog(event.i_arg),
            3 => self.about_dialog(),
            4 => self.help_dialog(),
            5 => self.goto_time_dialog(),
            6 => self.extended_dialog(),
            7 => self.bookmarks_dialog(),
            8 => self.media_info_dialog(),
            9 => self.epg_dialog(),
            10 => self.plugin_dialog(),
            _ => {
                return Err(VlcError::Unsupported(format!(
                    "unknown dialog event id: {}",
                    event.i_dialog
                )));
            }
        }
        Ok(())
    }

    /// Filters visibility/key events for a watched dialog (`eventFilter`).
    pub fn event_filter(&mut self, dialog: DialogKind, event: FilterEventKind) -> bool {
        match event {
            FilterEventKind::Show => {
                self.set_dialog_visible(dialog, true);
                false
            }
            FilterEventKind::Hide | FilterEventKind::Close => {
                self.set_dialog_visible(dialog, false);
                false
            }
            FilterEventKind::KeyPress(key) => {
                self.send_key(key);
                false
            }
            FilterEventKind::Other => false,
        }
    }

    // --- Private / internal helpers ---

    /// Loads media files for the given elementary-stream category (`loadMediaFile`).
    pub fn load_media_file(
        &mut self,
        category: EsCategory,
        filter: u32,
        dialog_title: &str,
    ) -> VlcResult<()> {
        if self.is_dying {
            return Err(VlcError::Generic("dialogs provider is shutting down".to_string()));
        }
        self.loaded_media_files
            .push((category, filter, dialog_title.to_string()));
        Ok(())
    }

    /// Opens a generic file dialog using `IntfDialogArgs` (`openFileGenericDialog`).
    pub fn open_file_generic_dialog(&mut self, args: &mut IntfDialogArgs) -> VlcResult<()> {
        if self.is_dying {
            return Err(VlcError::Generic("dialogs provider is shutting down".to_string()));
        }
        if args.extensions.is_empty() {
            args.extensions = build_extension_filters(DEFAULT_SIMPLE_OPEN_FILTERS);
        }
        self.set_dialog_visible(DialogKind::Open, true);
        Ok(())
    }

    /// Opens the OpenDialog on a specific tab (`openDialog(OpenTab)`).
    pub fn open_dialog_tab(&mut self, tab: OpenTab) {
        let state = self.ensure_dialog(DialogKind::Open);
        state.open_tab = tab;
        self.set_dialog_visible(DialogKind::Open, true);
    }

    // --- Public slots ---

    pub fn playlists_dialog(&mut self, list_media: &[String], playlist_type: PlaylistType) {
        let state = self.ensure_dialog(DialogKind::Playlists);
        state.active_playlist_type = Some(playlist_type);
        state.streaming_mrls = list_media.to_vec();
        self.set_dialog_visible(DialogKind::Playlists, true);
    }

    pub fn bookmarks_dialog(&mut self) {
        self.toggle_dialog_visible(DialogKind::Bookmark);
    }

    pub fn media_info_dialog(&mut self) {
        self.toggle_dialog_visible(DialogKind::MediaInfo);
    }

    pub fn media_info_dialog_item(&mut self, input_item: &SharedInputItem) {
        let state = self.ensure_dialog(DialogKind::MediaInfo);
        state.last_media_uri = Some(input_item.uri.clone());
        self.set_dialog_visible(DialogKind::MediaInfo, true);
    }

    pub fn media_info_dialog_playlist(&mut self, item: &PlaylistItem) {
        let state = self.ensure_dialog(DialogKind::MediaInfo);
        state.last_media_uri = Some(item.uri.clone());
        self.set_dialog_visible(DialogKind::MediaInfo, true);
    }

    pub fn media_info_dialog_ml(&mut self, item_id: MlItemId) {
        let state = self.ensure_dialog(DialogKind::MediaInfo);
        state.last_ml_item = Some(item_id);
        self.set_dialog_visible(DialogKind::MediaInfo, true);
    }

    pub fn media_codec_dialog(&mut self) {
        self.set_dialog_visible(DialogKind::MediaInfo, true);
    }

    pub fn question_dialog(&self, text: &str, title: &str) -> bool {
        !text.is_empty() && !title.is_empty()
    }

    pub fn message_dialog(
        &self,
        _text: &str,
        _title: &str,
        buttons: StandardButtons,
        default_button: StandardButton,
        _icon: MessageIcon,
    ) -> StandardButton {
        if default_button != StandardButton::NoButton && buttons.contains(default_button) {
            return default_button;
        }
        for candidate in [
            StandardButton::Ok,
            StandardButton::Yes,
            StandardButton::Close,
            StandardButton::Cancel,
            StandardButton::No,
        ] {
            if buttons.contains(candidate) {
                return candidate;
            }
        }
        default_button
    }

    pub fn prefs_dialog(&mut self) {
        self.toggle_dialog_visible(DialogKind::Prefs);
    }

    pub fn first_run_dialog(&mut self) {
        self.toggle_dialog_visible(DialogKind::FirstRun);
    }

    pub fn extended_dialog(&mut self) {
        self.toggle_dialog_visible(DialogKind::Extended);
    }

    pub fn synchro_dialog(&mut self) {
        self.set_dialog_visible(DialogKind::Synchro, true);
    }

    pub fn messages_dialog(&mut self, page: i32) {
        let state = self.ensure_dialog(DialogKind::Messages);
        state.messages_page = page;
        self.set_dialog_visible(DialogKind::Messages, true);
    }

    pub fn send_key(&mut self, key: i32) {
        self.dispatched_keys.push(key);
        self.signals.push_back(DialogSignal::KeyDispatched(key));
    }

    pub fn vlm_dialog(&mut self) -> VlcResult<()> {
        if !self.intf.vlm_enabled {
            return Err(VlcError::Unsupported("VLM is disabled".to_string()));
        }
        self.toggle_dialog_visible(DialogKind::Vlm);
        Ok(())
    }

    pub fn help_dialog(&mut self) {
        self.toggle_dialog_visible(DialogKind::Help);
    }

    pub fn update_dialog(&mut self, mode: DialogMode) -> VlcResult<()> {
        if !self.intf.update_check_enabled {
            return Err(VlcError::Unsupported("update check is disabled".to_string()));
        }
        self.apply_dialog_mode(DialogKind::Update, mode);
        Ok(())
    }

    pub fn about_dialog(&mut self) {
        self.toggle_dialog_visible(DialogKind::About);
    }

    pub fn goto_time_dialog(&mut self) {
        self.toggle_dialog_visible(DialogKind::GotoTime);
    }

    pub fn podcast_configure_dialog(&mut self) {
        self.toggle_dialog_visible(DialogKind::Podcast);
    }

    pub fn plugin_dialog(&mut self) {
        self.toggle_dialog_visible(DialogKind::Plugin);
    }

    pub fn epg_dialog(&mut self) {
        self.toggle_dialog_visible(DialogKind::Epg);
    }

    pub fn set_popup_menu(&mut self) {
        self.destroy_popup_menu();
        self.popup_menu = Some(PopupMenuState {
            active: true,
            entries: vec!["Play".to_string(), "Stop".to_string(), "Open".to_string()],
        });
        self.video_popup_menu = Some(PopupMenuState {
            active: true,
            entries: vec!["Fullscreen".to_string(), "Aspect Ratio".to_string()],
        });
        self.audio_popup_menu = Some(PopupMenuState {
            active: true,
            entries: vec!["Audio Track".to_string(), "Mute".to_string()],
        });
        self.misc_popup_menu = Some(PopupMenuState {
            active: true,
            entries: vec!["Quit".to_string()],
        });
    }

    pub fn destroy_popup_menu(&mut self) {
        self.popup_menu = None;
        self.video_popup_menu = None;
        self.audio_popup_menu = None;
        self.misc_popup_menu = None;
    }

    pub fn simple_open_dialog(&mut self, start: bool) {
        let _ = self.show_simple_open("", DEFAULT_SIMPLE_OPEN_FILTERS, &self.intf.default_directory);
        if start {
            self.set_dialog_visible(DialogKind::Open, false);
        }
    }

    pub fn open_dialog(&mut self) {
        self.open_dialog_tab(OpenTab::OpenFileTab);
    }

    pub fn open_disc_dialog(&mut self) {
        self.open_dialog_tab(OpenTab::OpenDiscTab);
    }

    pub fn open_file_dialog(&mut self) {
        self.open_dialog_tab(OpenTab::OpenFileTab);
    }

    pub fn open_url_dialog(&mut self) {
        self.open_dialog_tab(OpenTab::OpenNetTab);
    }

    pub fn open_net_dialog(&mut self) {
        self.open_dialog_tab(OpenTab::OpenNetTab);
    }

    pub fn open_capture_dialog(&mut self) {
        self.open_dialog_tab(OpenTab::OpenCaptureTab);
    }

    pub fn pl_open_dir(&mut self) {
        if let Some(dir) = Self::get_directory_dialog(&self.intf) {
            self.pending_open_dirs.push((dir, false));
        }
    }

    pub fn pl_append_dir(&mut self) {
        if let Some(dir) = Self::get_directory_dialog(&self.intf) {
            self.pending_open_dirs.push((dir, true));
        }
    }

    pub fn pl_append_dialog(&mut self, tab: OpenTab) {
        self.open_dialog_tab(tab);
    }

    pub fn streaming_dialog(
        &mut self,
        mrls: &[String],
        b_stream: bool,
        options: &[String],
    ) {
        let state = self.ensure_dialog(DialogKind::Streaming);
        state.streaming_mrls = mrls.to_vec();
        state.streaming_options = if options.is_empty() {
            vec![String::new()]
        } else {
            options.to_vec()
        };
        state.streaming_mode = b_stream;
        self.set_dialog_visible(DialogKind::Streaming, true);
    }

    pub fn streaming_urls_dialog(&mut self, urls: &[String], b_stream: bool) {
        self.streaming_dialog(urls, b_stream, &[]);
    }

    pub fn open_and_streaming_dialogs(&mut self) {
        self.open_dialog_tab(OpenTab::OpenFileTab);
        self.streaming_dialog(&[], true, &[]);
    }

    pub fn open_and_transcoding_dialogs(&mut self) {
        self.open_dialog_tab(OpenTab::OpenFileTab);
        self.streaming_dialog(&[], false, &[]);
    }

    pub fn save_playing_to_playlist(&mut self) {
        self.save_playlist_count += 1;
        self.signals.push_back(DialogSignal::PlaylistSaved);
    }

    pub fn load_subtitles_file(&mut self) -> VlcResult<()> {
        self.load_media_file(EsCategory::Spu, EXT_FILTER_SUBTITLE, TITLE_EXTENSIONS_SUBTITLE)
    }

    pub fn load_audio_file(&mut self) -> VlcResult<()> {
        self.load_media_file(EsCategory::Audio, EXT_FILTER_AUDIO, TITLE_EXTENSIONS_AUDIO)
    }

    pub fn load_video_file(&mut self) -> VlcResult<()> {
        self.load_media_file(EsCategory::Video, EXT_FILTER_VIDEO, TITLE_EXTENSIONS_VIDEO)
    }

    /// Emits `releaseMouseEvents` signal.
    pub fn emit_release_mouse_events(&mut self) {
        self.signals.push_back(DialogSignal::ReleaseMouseEvents);
    }

    /// Emits `showToolbarEditorDialog` signal.
    pub fn emit_show_toolbar_editor_dialog(&mut self) {
        self.signals.push_back(DialogSignal::ShowToolbarEditorDialog);
    }

    /// Marks the provider as dying, closes menus/dialogs, and emits `QuitRequested`.
    pub fn quit(&mut self) {
        self.is_dying = true;
        self.destroy_popup_menu();
        let kinds: Vec<DialogKind> = self.dialogs.keys().copied().collect();
        for kind in kinds {
            self.set_dialog_visible(kind, false);
        }
        self.signals.push_back(DialogSignal::QuitRequested);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_filter_builder_matches_qt_format() {
        let filter = build_extension_filters(EXT_FILTER_VIDEO | EXT_FILTER_SUBTITLE);
        assert!(filter.contains("Video Files ( "));
        assert!(filter.contains("Subtitle Files ( "));
        assert!(filter.ends_with("All Files ( * );;"));
        assert!(!filter.contains("Audio Files"));
    }

    #[test]
    fn dialog_visibility_toggles_and_emits_signals() {
        let mut provider = DialogsProvider::new(QtIntfContext {
            default_directory: "/media".to_string(),
            update_check_enabled: true,
            vlm_enabled: true,
        });

        assert!(!provider.open_dialog_visible());
        provider.open_capture_dialog();
        assert!(provider.open_dialog_visible());
        assert_eq!(
            provider.dialog_state(DialogKind::Open).map(|d| d.open_tab),
            Some(OpenTab::OpenCaptureTab)
        );

        assert!(provider.update_dialog(DialogMode::Toggle).is_ok());
        assert!(provider.update_dialog_visible());
        assert!(provider.update_dialog(DialogMode::Hide).is_ok());
        assert!(!provider.update_dialog_visible());

        let signals = provider.drain_signals();
        assert_eq!(
            signals,
            vec![
                DialogSignal::VisibleChanged {
                    dialog: DialogKind::Open,
                    visible: true,
                },
                DialogSignal::VisibleChanged {
                    dialog: DialogKind::Update,
                    visible: true,
                },
                DialogSignal::VisibleChanged {
                    dialog: DialogKind::Update,
                    visible: false,
                },
            ]
        );
    }

    #[test]
    fn load_media_file_and_quit_lifecycle() {
        let mut provider = DialogsProvider::default();
        provider.set_popup_menu();
        assert!(provider.popup_menu(PopupMenuKind::Main).is_some());
        assert!(provider.popup_menu(PopupMenuKind::Video).is_some());

        provider.load_subtitles_file().expect("load subtitles");
        provider.load_audio_file().expect("load audio");
        provider.load_video_file().expect("load video");
        assert_eq!(provider.loaded_media_files().len(), 3);
        assert_eq!(provider.loaded_media_files()[0].0, EsCategory::Spu);
        assert_eq!(provider.loaded_media_files()[1].0, EsCategory::Audio);
        assert_eq!(provider.loaded_media_files()[2].0, EsCategory::Video);

        provider.quit();
        assert!(provider.is_dying());
        assert!(provider.popup_menu(PopupMenuKind::Main).is_none());
        assert!(provider.load_audio_file().is_err());
    }

    #[test]
    fn custom_event_and_message_dialog_selection() {
        let mut provider = DialogsProvider::default();
        let ev = DialogEvent::new(2, 3, None);
        provider.custom_event(&ev).expect("messages event");
        assert!(provider.messages_dialog_visible());
        assert_eq!(
            provider.dialog_state(DialogKind::Messages).map(|s| s.messages_page),
            Some(3)
        );

        let buttons = StandardButtons::from_button(StandardButton::Yes)
            .with(StandardButton::Cancel);
        let picked = provider.message_dialog(
            "Continue?",
            "Confirm",
            buttons,
            StandardButton::Cancel,
            MessageIcon::Question,
        );
        assert_eq!(picked, StandardButton::Cancel);
    }
}
