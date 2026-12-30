//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/open/open.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/dialogs/open/open.cpp` (and companion declarations in `open.hpp`)
//! - Copyright © 2006-2011 the VideoLAN team
//! - Authors: Jean-Baptiste Kempf <jb@videolan.org>
//! - License: GPL-2.0-or-later (compatible with LGPL-2.1-or-later project distribution)
//!
//! Implements the Advanced Open Media dialog state machine, tab/panel coordination,
//! action-mode button configuration, MRL/option assembly, time-to-millisecond formatting,
//! caching method inheritance, playlist enqueue / streaming dispatch, and quoted entry splitting.

use std::collections::HashMap;

use crate::prelude::*;

/// Window title for the Open Media dialog (`qtr("Open Media")`).
pub const OPEN_DIALOG_TITLE: &str = "Open Media";
/// Window role identifier (`setWindowRole("vlc-open-media")`).
pub const OPEN_DIALOG_ROLE: &str = "vlc-open-media";
/// Maximum dialog width in logical pixels (`setMaximumWidth(900)`).
pub const OPEN_DIALOG_MAX_WIDTH: i32 = 900;
/// Default dialog size `(width, height)` when no saved setting is present.
pub const OPEN_DIALOG_DEFAULT_SIZE: (i32, i32) = (500, 400);
/// Settings key storing whether the advanced options panel is expanded.
pub const SETTINGS_KEY_ADVANCED: &str = "OpenDialog/advanced";
/// Settings key storing the dialog dimensions.
pub const SETTINGS_KEY_SIZE: &str = "OpenDialog/size";
/// Default caching variable inherited at dialog initialization.
pub const DEFAULT_CACHING_METHOD: &str = "file-caching";
/// Number of tabs in the Open Media dialog (`OpenDialog::OPEN_TAB_MAX`).
pub const OPEN_TAB_MAX: usize = 4;

/// Tab indices in `OpenDialog` (`OpenDialog::OpenTab`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(usize)]
pub enum OpenTab {
    #[default]
    OpenFileTab = 0,
    OpenDiscTab = 1,
    OpenNetworkTab = 2,
    OpenCaptureTab = 3,
}

impl OpenTab {
    /// Convert a numeric tab index (`0..OPEN_TAB_MAX`) into an [`OpenTab`].
    pub fn from_index(index: usize) -> VlcResult<Self> {
        match index {
            0 => Ok(Self::OpenFileTab),
            1 => Ok(Self::OpenDiscTab),
            2 => Ok(Self::OpenNetworkTab),
            3 => Ok(Self::OpenCaptureTab),
            _ => Err(VlcError::InvalidArg(format!("invalid open tab index: {index}"))),
        }
    }

    /// Return the zero-based tab index.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Return the icon resource path and localized tab label from `OpenDialog::OpenDialog`.
    pub const fn metadata(self) -> (&'static str, &'static str) {
        match self {
            Self::OpenFileTab => (":/menu/file.svg", "&File"),
            Self::OpenDiscTab => (":/menu/disc.svg", "&Disc"),
            Self::OpenNetworkTab => (":/menu/network.svg", "&Network"),
            Self::OpenCaptureTab => (":/menu/capture-card.svg", "Capture &Device"),
        }
    }
}

/// Primary action mode for the Open Media dialog (`OpenDialog::ActionFlag`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ActionFlag {
    #[default]
    OpenAndPlay,
    OpenAndEnqueue,
    OpenAndStream,
    OpenAndSave,
    /// Special mode to select an MRL (for VLM or input slave selection).
    Select,
}

/// Context passed to the active `OpenPanel` (`OpenPanel::Context`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PanelContext {
    #[default]
    Interactive,
    Batch,
}

/// Menu action entry attached to the Play tool button.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MenuActionSpec {
    pub label: &'static str,
    pub shortcut: &'static str,
    pub flag: ActionFlag,
}

/// Menu actions wired onto `playButton` in `OpenDialog::OpenDialog`.
pub const PLAY_MENU_ACTIONS: [MenuActionSpec; 4] = [
    MenuActionSpec {
        label: "&Enqueue",
        shortcut: "Alt+E",
        flag: ActionFlag::OpenAndEnqueue,
    },
    MenuActionSpec {
        label: "&Play",
        shortcut: "Alt+P",
        flag: ActionFlag::OpenAndPlay,
    },
    MenuActionSpec {
        label: "&Stream",
        shortcut: "Alt+S",
        flag: ActionFlag::OpenAndStream,
    },
    MenuActionSpec {
        label: "C&onvert",
        shortcut: "Alt+O",
        flag: ActionFlag::OpenAndSave,
    },
];

/// State tracked for each tab panel (`FileOpenPanel`, `DiscOpenPanel`, `NetOpenPanel`, `CaptureOpenPanel`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OpenPanelState {
    pub tab: OpenTab,
    pub initialized: bool,
    pub focus_count: u32,
    pub accept_count: u32,
    pub mrl_refresh_count: u32,
    pub cleared: bool,
    pub context: PanelContext,
}

impl OpenPanelState {
    /// Construct initial state for a specific tab panel.
    pub const fn new(tab: OpenTab) -> Self {
        Self {
            tab,
            initialized: false,
            focus_count: 0,
            accept_count: 0,
            mrl_refresh_count: 0,
            cleared: false,
            context: PanelContext::Interactive,
        }
    }

    /// Initialize panel resources on demand (used for `CaptureOpenPanel::initialize()`).
    pub fn initialize(&mut self) {
        self.initialized = true;
    }

    /// Notify panel focus (`OpenPanel::onFocus()`).
    pub fn on_focus(&mut self) {
        self.focus_count = self.focus_count.saturating_add(1);
    }

    /// Notify panel MRL recomputation (`OpenPanel::updateMRL()`).
    pub fn update_mrl(&mut self) {
        self.mrl_refresh_count = self.mrl_refresh_count.saturating_add(1);
    }

    /// Update panel interaction context (`OpenPanel::updateContext()`).
    pub fn update_context(&mut self, context: PanelContext) {
        self.context = context;
    }

    /// Commit panel state prior to playback/streaming (`OpenPanel::onAccept()`).
    pub fn on_accept(&mut self) {
        self.accept_count = self.accept_count.saturating_add(1);
    }

    /// Reset panel contents (`OpenPanel::clear()`).
    pub fn clear(&mut self) {
        self.cleared = true;
    }
}

/// Button state mirroring Qt `QToolButton` / `QPushButton` properties manipulated in `open.cpp`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DialogButtonState {
    pub text: String,
    pub visible: bool,
    pub enabled: bool,
    pub is_default: bool,
}

impl DialogButtonState {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            visible: true,
            enabled: false,
            is_default: false,
        }
    }
}

/// Single media item pushed to the playlist controller (`vlc::playlist::Media`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaylistMedia {
    pub mrl: String,
    pub options: Vec<String>,
}

/// Dispatched playlist append action (`THEMPL->append(medias, !b_enqueue)`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaylistAppendAction {
    pub medias: Vec<PlaylistMedia>,
    pub start_playing: bool,
}

/// Dispatched streaming/transcoding dialog request (`THEDP->streamingDialog(...)`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct StreamingDialogAction {
    pub mrls: Vec<String>,
    pub transcode_only: bool,
    pub options: Vec<String>,
}

/// Outcome recorded by the last user confirmation action on [`OpenDialog`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DispatchedAction {
    PlaylistAppend(PlaylistAppendAction),
    StreamingDialog(StreamingDialogAction),
}

/// Persistent settings backing `getSettings()` (`OpenDialog/size`, `OpenDialog/advanced`)
/// and VLC variable inheritance (`var_InheritInteger`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OpenDialogEnvironment {
    pub settings: HashMap<String, VlcValue>,
    pub inherited_ints: HashMap<String, i32>,
}

impl OpenDialogEnvironment {
    /// Create a new environment with default settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Read a boolean setting (`value(key, default).toBool()`).
    pub fn get_bool(&self, key: &str, default: bool) -> bool {
        match self.settings.get(key) {
            Some(VlcValue::Bool(v)) => *v,
            Some(VlcValue::Int(v)) => *v != 0,
            _ => default,
        }
    }

    /// Read a size setting (`value(key, QSize(w, h)).toSize()`).
    pub fn get_size(&self, key: &str, default: (i32, i32)) -> (i32, i32) {
        match self.settings.get(key) {
            Some(VlcValue::Coords { x, y }) => (*x, *y),
            _ => default,
        }
    }

    /// Persist a boolean setting (`setValue(key, val)`).
    pub fn set_bool(&mut self, key: impl Into<String>, value: bool) {
        self.settings.insert(key.into(), VlcValue::Bool(value));
    }

    /// Persist a size setting (`setValue(key, QSize(w, h))`).
    pub fn set_size(&mut self, key: impl Into<String>, size: (i32, i32)) {
        self.settings.insert(
            key.into(),
            VlcValue::Coords {
                x: size.0,
                y: size.1,
            },
        );
    }

    /// Query `var_InheritInteger(p_intf, name)`, returning `0` if unset.
    pub fn var_inherit_integer(&self, name: &str) -> i32 {
        self.inherited_ints.get(name).copied().unwrap_or(0)
    }
}

/// Pure-Rust representation of `OpenDialog` from `modules/gui/qt/dialogs/open/open.cpp`.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenDialog {
    pub window_title: String,
    pub window_role: String,
    pub modal: bool,
    pub visible: bool,
    /// Dialog acceptance state: `Some(true)` = accepted, `Some(false)` = rejected, `None` = open.
    pub dialog_result: Option<bool>,

    pub size: (i32, i32),
    pub min_size: (i32, i32),
    pub max_width: i32,

    pub current_tab: OpenTab,
    pub panels: [OpenPanelState; OPEN_TAB_MAX],

    pub action_flag: ActionFlag,
    pub play_button: DialogButtonState,
    pub select_button: DialogButtonState,
    pub cancel_button: DialogButtonState,

    pub slave_label_visible: bool,
    pub slave_text_visible: bool,
    pub slave_browse_visible: bool,
    pub slave_checkbox: bool,
    pub slave_text: String,

    pub advanced_frame_visible: bool,
    pub advanced_frame_enabled: bool,
    pub advanced_checkbox: bool,
    pub advanced_frame_height: i32,

    pub stored_method: String,
    pub cache_spin_box: i32,

    pub start_time_ms: i64,
    pub start_time_min_ms: i64,
    pub stop_time_ms: i64,
    pub stop_time_min_ms: i64,

    pub options_mrl: String,
    pub items_mrl: Vec<String>,
    pub advanced_line_input: String,
    pub mrl_line: String,

    pub env: OpenDialogEnvironment,
    pub debug_logs: Vec<String>,
    pub last_dispatched: Option<DispatchedAction>,
}

impl Default for OpenDialog {
    fn default() -> Self {
        Self::new(OpenDialogEnvironment::default())
    }
}

impl OpenDialog {
    /// Construct and initialize an `OpenDialog` mirroring `OpenDialog::OpenDialog(...)`.
    pub fn new(env: OpenDialogEnvironment) -> Self {
        let advanced_saved = env.get_bool(SETTINGS_KEY_ADVANCED, false);
        let initial_size = env.get_size(SETTINGS_KEY_SIZE, OPEN_DIALOG_DEFAULT_SIZE);
        let min_size = (360, 280);

        let mut dialog = Self {
            window_title: OPEN_DIALOG_TITLE.to_string(),
            window_role: OPEN_DIALOG_ROLE.to_string(),
            modal: true,
            visible: false,
            dialog_result: None,

            size: (
                initial_size.0.clamp(min_size.0, OPEN_DIALOG_MAX_WIDTH),
                initial_size.1.max(min_size.1),
            ),
            min_size,
            max_width: OPEN_DIALOG_MAX_WIDTH,

            current_tab: OpenTab::OpenFileTab,
            panels: [
                OpenPanelState::new(OpenTab::OpenFileTab),
                OpenPanelState::new(OpenTab::OpenDiscTab),
                OpenPanelState::new(OpenTab::OpenNetworkTab),
                OpenPanelState::new(OpenTab::OpenCaptureTab),
            ],

            action_flag: ActionFlag::OpenAndPlay,
            play_button: DialogButtonState::new("&Play"),
            select_button: DialogButtonState::new("&Select"),
            cancel_button: DialogButtonState::new("&Cancel"),

            slave_label_visible: false,
            slave_text_visible: false,
            slave_browse_visible: false,
            slave_checkbox: false,
            slave_text: String::new(),

            advanced_frame_visible: advanced_saved,
            advanced_frame_enabled: advanced_saved,
            advanced_checkbox: advanced_saved,
            advanced_frame_height: 120,

            stored_method: String::new(),
            cache_spin_box: 0,

            start_time_ms: 0,
            start_time_min_ms: 0,
            stop_time_ms: 0,
            stop_time_min_ms: 0,

            options_mrl: String::new(),
            items_mrl: Vec::new(),
            advanced_line_input: String::new(),
            mrl_line: String::new(),

            env,
            debug_logs: Vec::new(),
            last_dispatched: None,
        };

        dialog.set_menu_action();
        dialog.new_caching_method(DEFAULT_CACHING_METHOD);
        dialog
    }

    /// Persist dialog state on teardown mirroring `OpenDialog::~OpenDialog()`.
    pub fn save_settings(&mut self) {
        let adjusted_height = if self.advanced_frame_enabled {
            self.size.1.saturating_sub(self.advanced_frame_height)
        } else {
            self.size.1
        };
        self.env
            .set_size(SETTINGS_KEY_SIZE, (self.size.0, adjusted_height));
        self.env
            .set_bool(SETTINGS_KEY_ADVANCED, self.advanced_frame_visible);
    }

    /// Resize the dialog while respecting `min_size` and `max_width` (`900`).
    pub fn resize(&mut self, width: i32, height: i32) {
        let clamped_w = width.clamp(self.min_size.0, self.max_width);
        let clamped_h = height.max(self.min_size.1);
        self.size = (clamped_w, clamped_h);
    }

    /// Update the active [`ActionFlag`] and refresh button text/visibility (`OpenDialog::setActionFlag`).
    pub fn set_action_flag(&mut self, flag: ActionFlag) {
        if self.action_flag == flag {
            return;
        }
        self.action_flag = flag;
        self.set_menu_action();
    }

    /// Configure primary button text and visibility for the current [`ActionFlag`] (`OpenDialog::setMenuAction`).
    pub fn set_menu_action(&mut self) {
        if self.action_flag == ActionFlag::Select {
            self.play_button.visible = false;
            self.select_button.visible = true;
            self.select_button.is_default = true;
        } else {
            let label = match self.action_flag {
                ActionFlag::OpenAndStream => "&Stream",
                ActionFlag::OpenAndSave => "C&onvert / Save",
                ActionFlag::OpenAndEnqueue => "&Enqueue",
                ActionFlag::OpenAndPlay | ActionFlag::Select => "&Play",
            };
            self.play_button.text = label.to_string();
            self.play_button.visible = true;
            self.select_button.visible = false;
        }
    }

    /// Return the primary MRL, optionally with appended advanced options (`OpenDialog::getMRL`).
    pub fn get_mrl(&self, include_options: bool) -> String {
        let Some(first) = self.items_mrl.first() else {
            return String::new();
        };
        if include_options {
            format!("{first}{}", self.get_options())
        } else {
            first.clone()
        }
    }

    /// Return all queued MRL items (`OpenDialog::getMRLs`).
    pub fn get_mrls(&self) -> &[String] {
        &self.items_mrl
    }

    /// Return the current options string from `ui.advancedLineInput` (`OpenDialog::getOptions`).
    pub fn get_options(&self) -> &str {
        &self.advanced_line_input
    }

    /// Switch to `tab`, set `action`, show the dialog, and focus the selected panel (`OpenDialog::showTab`).
    pub fn show_tab(&mut self, tab: OpenTab, action: ActionFlag) {
        self.set_action_flag(action);
        if tab == OpenTab::OpenCaptureTab {
            self.panels[OpenTab::OpenCaptureTab.index()].initialize();
        }
        self.current_tab = tab;
        self.visible = true;
        self.panels[tab.index()].on_focus();
    }

    /// Expand or collapse the advanced options panel and adjust height (`OpenDialog::toggleAdvancedPanel`).
    pub fn toggle_advanced_panel(&mut self) {
        if self.advanced_frame_visible {
            self.advanced_frame_visible = false;
            self.advanced_frame_enabled = false;
            if self.size.0 >= 0 && self.size.1 >= 0 {
                let target_h = self.size.1.saturating_sub(self.advanced_frame_height);
                self.resize(self.size.0, target_h);
            }
        } else {
            self.advanced_frame_visible = true;
            self.advanced_frame_enabled = true;
            if self.size.0 >= 0 && self.size.1 >= 0 {
                let target_h = self.size.1.saturating_add(self.advanced_frame_height);
                self.resize(self.size.0, target_h);
            }
        }
    }

    /// Apply a selected slave MRL from a child `SELECT`-mode dialog (`OpenDialog::browseInputSlave`).
    pub fn browse_input_slave_with_selector(&mut self, selected_items: Vec<String>) {
        let mut child = OpenDialog::new(self.env.clone());
        child.set_action_flag(ActionFlag::Select);
        child.update_mrl_from_panel(selected_items, String::new());
        child.close();
        self.slave_text = child.get_mrl(false);
        self.update_mrl();
    }

    /// Handle tab change notifications (`OpenDialog::signalCurrent`).
    pub fn signal_current(&mut self, tab_index: usize) -> VlcResult<()> {
        let tab = OpenTab::from_index(tab_index)?;
        self.current_tab = tab;
        if tab == OpenTab::OpenCaptureTab {
            self.panels[OpenTab::OpenCaptureTab.index()].initialize();
        }
        let context = if self.action_flag == ActionFlag::OpenAndPlay {
            PanelContext::Interactive
        } else {
            PanelContext::Batch
        };
        let panel = &mut self.panels[tab.index()];
        panel.on_focus();
        panel.update_mrl();
        panel.update_context(context);
        Ok(())
    }

    /// Clear all panels and MRL buffers, then reject (in `Select` mode) or hide (`OpenDialog::cancel`).
    pub fn cancel(&mut self) {
        for panel in &mut self.panels {
            panel.clear();
        }
        self.items_mrl.clear();
        self.options_mrl.clear();

        if self.action_flag == ActionFlag::Select {
            self.dialog_result = Some(false);
            self.visible = false;
        } else {
            self.visible = false;
        }
    }

    /// Confirm the dialog (`OpenDialog::close`).
    pub fn close(&mut self) {
        if self.action_flag == ActionFlag::Select {
            self.dialog_result = Some(true);
            self.visible = false;
        } else {
            self.select_slots();
        }
    }

    /// Dispatch the action corresponding to `action_flag` (`OpenDialog::selectSlots`).
    pub fn select_slots(&mut self) {
        match self.action_flag {
            ActionFlag::OpenAndStream => {
                let _ = self.stream(false);
            }
            ActionFlag::OpenAndSave => {
                let _ = self.transcode();
            }
            ActionFlag::OpenAndEnqueue => {
                let _ = self.enqueue(true);
            }
            ActionFlag::OpenAndPlay | ActionFlag::Select => {
                let _ = self.play();
            }
        }
    }

    /// Play immediately (`OpenDialog::play`).
    pub fn play(&mut self) -> Option<PlaylistAppendAction> {
        self.enqueue(false)
    }

    /// Commit panel edits and enqueue/play sorted MRLs (`OpenDialog::enqueue`).
    pub fn enqueue(&mut self, b_enqueue: bool) -> Option<PlaylistAppendAction> {
        self.visible = !self.visible;

        if self.action_flag == ActionFlag::Select {
            self.dialog_result = Some(true);
            return None;
        }

        for panel in &mut self.panels {
            panel.on_accept();
        }

        self.items_mrl.sort();

        let options_list: Vec<String> = self
            .get_options()
            .split(" :")
            .map(ToString::to_string)
            .collect();

        let medias: Vec<PlaylistMedia> = self
            .items_mrl
            .iter()
            .map(|mrl| PlaylistMedia {
                mrl: mrl.clone(),
                options: options_list.clone(),
            })
            .collect();

        if medias.is_empty() {
            return None;
        }

        let action = PlaylistAppendAction {
            medias,
            start_playing: !b_enqueue,
        };
        self.last_dispatched = Some(DispatchedAction::PlaylistAppend(action.clone()));
        Some(action)
    }

    /// Open streaming dialog in transcode-only mode (`OpenDialog::transcode`).
    pub fn transcode(&mut self) -> Option<StreamingDialogAction> {
        self.stream(true)
    }

    /// Commit panel edits and launch the streaming/transcode dialog (`OpenDialog::stream`).
    pub fn stream(&mut self, transcode_only: bool) -> Option<StreamingDialogAction> {
        for panel in &mut self.panels {
            panel.on_accept();
        }

        let sout_mrls = self.get_mrls().to_vec();
        if sout_mrls.is_empty() {
            return None;
        }

        self.visible = !self.visible;

        self.debug_logs.push(format!(
            "MRL(s) passed to the Sout: {}",
            sout_mrls.len()
        ));
        for mrl in &sout_mrls {
            self.debug_logs
                .push(format!("MRL(s) passed to the Sout: {mrl}"));
        }

        let options: Vec<String> = self
            .get_options()
            .split(" :")
            .map(ToString::to_string)
            .collect();

        let action = StreamingDialogAction {
            mrls: sout_mrls,
            transcode_only,
            options,
        };
        self.last_dispatched = Some(DispatchedAction::StreamingDialog(action.clone()));
        Some(action)
    }

    /// Update item MRLs and panel options, then recompute the full option string (`OpenDialog::updateMRL(item, tempMRL)`).
    pub fn update_mrl_from_panel(&mut self, items: Vec<String>, temp_mrl: String) {
        self.options_mrl = temp_mrl;
        self.items_mrl = items;
        self.update_mrl();
    }

    /// Recompute `advancedLineInput`, `mrlLine`, and button enabled states (`OpenDialog::updateMRL()`).
    pub fn update_mrl(&mut self) {
        let mut mrl = self.options_mrl.clone();
        if self.slave_checkbox {
            mrl.push_str(" :input-slave=");
            mrl.push_str(&self.slave_text);
        }
        mrl.push_str(&format!(" :{}={}", self.stored_method, self.cache_spin_box));
        if self.start_time_ms != self.start_time_min_ms {
            mrl.push_str(" :start-time=");
            mrl.push_str(&time_to_milliseconds(
                self.start_time_min_ms,
                self.start_time_ms,
            ));
        }
        if self.stop_time_ms > self.start_time_ms {
            mrl.push_str(" :stop-time=");
            mrl.push_str(&time_to_milliseconds(
                self.stop_time_min_ms,
                self.stop_time_ms,
            ));
        }

        self.advanced_line_input = mrl;
        self.mrl_line = self.items_mrl.join(" ");

        let has_items = !self.items_mrl.is_empty();
        self.play_button.enabled = has_items;
        self.select_button.enabled = has_items;
    }

    /// Switch the active caching variable and reload its default from VLC config (`OpenDialog::newCachingMethod`).
    pub fn new_caching_method(&mut self, method: &str) {
        if method != self.stored_method {
            self.stored_method = method.to_string();
            self.cache_spin_box = self.env.var_inherit_integer(&self.stored_method);
        }
    }

    /// Split a space-delimited MRL entry string respecting double quotes (`OpenDialog::SeparateEntries`).
    pub fn separate_entries(entries: &str) -> Vec<String> {
        let chars: Vec<char> = entries.chars().collect();
        let mut quotes_mode = false;
        let mut entries_array = Vec::new();
        let mut entry = String::new();

        let mut index = 0;
        while index < chars.len() {
            let mut delim_pos = None;
            let mut i = index;
            while i < chars.len() {
                if chars[i].is_whitespace() || chars[i] == '"' {
                    delim_pos = Some(i);
                    break;
                }
                i += 1;
            }
            let end_pos = delim_pos.unwrap_or(chars.len() - 1);
            for ch in &chars[index..=end_pos] {
                entry.push(*ch);
            }
            index = end_pos + 1;

            if entry.is_empty() {
                continue;
            }

            if !quotes_mode && entry.ends_with('"') {
                // Enters quotes mode
                entry.pop();
                quotes_mode = true;
            } else if quotes_mode && entry.ends_with('"') {
                // Finished the quotes mode
                entry.pop();
                quotes_mode = false;
            } else if !quotes_mode && !entry.ends_with('"') {
                // We found a non-quoted standalone string
                if index < chars.len()
                    || entry.ends_with(' ')
                    || entry.ends_with('\t')
                    || entry.ends_with('\r')
                    || entry.ends_with('\n')
                {
                    entry.pop();
                }
                if !entry.is_empty() {
                    entries_array.push(entry.clone());
                }
                entry.clear();
            }
        }

        if !entry.is_empty() {
            entries_array.push(entry);
        }

        entries_array
    }
}

/// Format an elapsed duration between `minimum_time_ms` and `time_ms` as fractional seconds
/// with 3 decimal places (`TimeToMilliseconds`).
pub fn time_to_milliseconds(minimum_time_ms: i64, time_ms: i64) -> String {
    let delta_ms = time_ms.saturating_sub(minimum_time_ms);
    format!("{:.3}", delta_ms as f64 / 1000.0)
}

/// Format a [`VlcTick`] delta using `crate::prelude::ms_from_vlc_tick` (`TimeToMilliseconds`).
pub fn vlc_tick_to_milliseconds(minimum_tick: VlcTick, tick: VlcTick) -> String {
    let delta_ms = ms_from_vlc_tick(tick.saturating_sub(minimum_tick));
    format!("{:.3}", delta_ms as f64 / 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_separate_entries_quotes_and_whitespace() {
        let parsed = OpenDialog::separate_entries(
            "\"/tmp/my movie.mkv\"   https://example.org/stream.mp4\t\"a b\"",
        );
        assert_eq!(
            parsed,
            vec![
                "/tmp/my movie.mkv",
                "https://example.org/stream.mp4",
                "a b",
            ]
        );
        assert!(OpenDialog::separate_entries("").is_empty());
        assert!(OpenDialog::separate_entries("   \t\n").is_empty());
    }

    #[test]
    fn test_update_mrl_and_time_formatting() {
        assert_eq!(time_to_milliseconds(0, 1250), "1.250");
        assert_eq!(
            vlc_tick_to_milliseconds(VLC_TICK_0, VLC_TICK_0 + vlc_tick_from_ms(2500)),
            "2.500"
        );

        let mut env = OpenDialogEnvironment::new();
        env.inherited_ints.insert("file-caching".to_string(), 300);
        let mut dlg = OpenDialog::new(env);
        dlg.slave_checkbox = true;
        dlg.slave_text = "subtitles.srt".to_string();
        dlg.start_time_ms = 1500;
        dlg.stop_time_ms = 4250;
        dlg.update_mrl_from_panel(
            vec!["file:///b.mp4".to_string(), "file:///a.mp4".to_string()],
            ":sub-autodetect-file".to_string(),
        );

        assert_eq!(
            dlg.get_options(),
            ":sub-autodetect-file :input-slave=subtitles.srt :file-caching=300 :start-time=1.500 :stop-time=4.250"
        );
        assert_eq!(dlg.mrl_line, "file:///b.mp4 file:///a.mp4");
        assert!(dlg.play_button.enabled);
        assert!(dlg.select_button.enabled);
        assert_eq!(
            dlg.get_mrl(true),
            "file:///b.mp4:sub-autodetect-file :input-slave=subtitles.srt :file-caching=300 :start-time=1.500 :stop-time=4.250"
        );
    }

    #[test]
    fn test_enqueue_sorts_mrls_and_dispatches() {
        let mut dlg = OpenDialog::default();
        dlg.show_tab(OpenTab::OpenCaptureTab, ActionFlag::OpenAndEnqueue);
        assert!(dlg.panels[OpenTab::OpenCaptureTab.index()].initialized);
        assert_eq!(dlg.play_button.text, "&Enqueue");

        dlg.update_mrl_from_panel(
            vec!["file:///z.mkv".to_string(), "file:///a.mkv".to_string()],
            String::new(),
        );

        let action = dlg.enqueue(true).expect("enqueue should dispatch");
        assert!(!action.start_playing);
        assert_eq!(action.medias.len(), 2);
        assert_eq!(action.medias[0].mrl, "file:///a.mkv");
        assert_eq!(action.medias[1].mrl, "file:///z.mkv");
        assert!(dlg.panels.iter().all(|p| p.accept_count == 1));
    }

    #[test]
    fn test_select_mode_cancel_and_advanced_settings_roundtrip() {
        let mut env = OpenDialogEnvironment::new();
        env.set_bool(SETTINGS_KEY_ADVANCED, true);
        env.set_size(SETTINGS_KEY_SIZE, (1200, 420));

        let mut dlg = OpenDialog::new(env);
        assert_eq!(dlg.size, (OPEN_DIALOG_MAX_WIDTH, 420));
        assert!(dlg.advanced_frame_visible);

        dlg.toggle_advanced_panel();
        assert!(!dlg.advanced_frame_visible);
        assert_eq!(dlg.size, (OPEN_DIALOG_MAX_WIDTH, 300));

        dlg.set_action_flag(ActionFlag::Select);
        assert!(!dlg.play_button.visible);
        assert!(dlg.select_button.visible);
        assert!(dlg.select_button.is_default);

        dlg.cancel();
        assert_eq!(dlg.dialog_result, Some(false));
        assert!(dlg.panels.iter().all(|p| p.cleared));
        assert!(dlg.get_mrls().is_empty());

        dlg.save_settings();
        assert_eq!(
            dlg.env.get_size(SETTINGS_KEY_SIZE, (0, 0)),
            (OPEN_DIALOG_MAX_WIDTH, 300)
        );
        assert!(!dlg.env.get_bool(SETTINGS_KEY_ADVANCED, true));
    }
}
