//! Pure-Rust port of `videolan/vlc` header `modules/gui/qt/dialogs/open/open.hpp`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/qt/dialogs/open/open.hpp` (Jean-Baptiste Kempf)
//! - Upstream license: GPL-2.0-or-later (compatible with MediaStrike's
//!   LGPL-2.1-or-later / GPL-2.0-or-later VLC port provenance).
//!
//! Provides the pure-Rust state machine, tab/action enumerations, panel state
//! descriptors, MRL entry splitting, and option assembly corresponding to the
//! Qt `OpenDialog` class declaration.

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Upstream header guard constant (`QVLC_OPEN_DIALOG_H_`).
pub const QVLC_OPEN_DIALOG_H: u8 = 1;

/// Maximum number of primary tabs in `OpenDialog` (`OPEN_TAB_MAX`).
pub const OPEN_TAB_MAX: usize = 4;

/// Tab pages exposed by `OpenDialog` (`OpenDialog::OpenTab`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum OpenTab {
    /// Local file / subtitle selection (`OPEN_FILE_TAB`).
    #[default]
    File = 0,
    /// Optical disc / Blu-ray / DVD / Audio CD (`OPEN_DISC_TAB`).
    Disc = 1,
    /// Network stream URL (`OPEN_NETWORK_TAB`).
    Network = 2,
    /// Capture device (`OPEN_CAPTURE_TAB`).
    Capture = 3,
}

impl OpenTab {
    /// Upstream C++ enumerator alias `OPEN_FILE_TAB`.
    pub const OPEN_FILE_TAB: Self = Self::File;
    /// Upstream C++ enumerator alias `OPEN_DISC_TAB`.
    pub const OPEN_DISC_TAB: Self = Self::Disc;
    /// Upstream C++ enumerator alias `OPEN_NETWORK_TAB`.
    pub const OPEN_NETWORK_TAB: Self = Self::Network;
    /// Upstream C++ enumerator alias `OPEN_CAPTURE_TAB`.
    pub const OPEN_CAPTURE_TAB: Self = Self::Capture;

    /// Converts a zero-based tab index (`int` in `signalCurrent(int)`) into an `OpenTab`.
    pub fn from_index(index: usize) -> VlcResult<Self> {
        match index {
            0 => Ok(Self::File),
            1 => Ok(Self::Disc),
            2 => Ok(Self::Network),
            3 => Ok(Self::Capture),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid OpenTab index {index}; expected 0..{OPEN_TAB_MAX}"
            ))),
        }
    }

    /// Returns the zero-based tab index matching the C++ enum value.
    pub const fn as_index(self) -> usize {
        self as usize
    }

    /// Human-readable tab identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Disc => "disc",
            Self::Network => "network",
            Self::Capture => "capture",
        }
    }
}

impl fmt::Display for OpenTab {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Action mode determining what happens when the user confirms `OpenDialog`
/// (`OpenDialog::ActionFlag`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum ActionFlag {
    /// Open the MRL and start playback immediately (`OPEN_AND_PLAY`).
    #[default]
    OpenAndPlay = 0,
    /// Open the MRL and enqueue it in the playlist (`OPEN_AND_ENQUEUE`).
    OpenAndEnqueue = 1,
    /// Open the MRL and launch the stream output wizard (`OPEN_AND_STREAM`).
    OpenAndStream = 2,
    /// Open the MRL and launch transcode / save (`OPEN_AND_SAVE`).
    OpenAndSave = 3,
    /// Special mode to select an MRL for VLM or caller inspection (`SELECT`).
    Select = 4,
}

impl ActionFlag {
    /// Upstream C++ enumerator alias `OPEN_AND_PLAY`.
    pub const OPEN_AND_PLAY: Self = Self::OpenAndPlay;
    /// Upstream C++ enumerator alias `OPEN_AND_ENQUEUE`.
    pub const OPEN_AND_ENQUEUE: Self = Self::OpenAndEnqueue;
    /// Upstream C++ enumerator alias `OPEN_AND_STREAM`.
    pub const OPEN_AND_STREAM: Self = Self::OpenAndStream;
    /// Upstream C++ enumerator alias `OPEN_AND_SAVE`.
    pub const OPEN_AND_SAVE: Self = Self::OpenAndSave;
    /// Upstream C++ enumerator alias `SELECT`.
    pub const SELECT: Self = Self::Select;

    /// Primary action button label associated with this flag.
    pub const fn primary_label(self) -> &'static str {
        match self {
            Self::OpenAndPlay => "Play",
            Self::OpenAndEnqueue => "Enqueue",
            Self::OpenAndStream => "Stream",
            Self::OpenAndSave => "Convert",
            Self::Select => "Select",
        }
    }
}

/// State corresponding to `FileOpenPanel *fileOpenPanel`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct FileOpenPanelState {
    pub items: Vec<String>,
    pub options: String,
    pub subtitle_file: Option<String>,
}

/// State corresponding to `NetOpenPanel *netOpenPanel`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct NetOpenPanelState {
    pub items: Vec<String>,
    pub options: String,
}

/// State corresponding to `DiscOpenPanel *discOpenPanel`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct DiscOpenPanelState {
    pub items: Vec<String>,
    pub options: String,
}

/// State corresponding to `CaptureOpenPanel *captureOpenPanel`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct CaptureOpenPanelState {
    pub items: Vec<String>,
    pub options: String,
}

/// Button visibility and label state corresponding to
/// `cancelButton`, `selectButton`, and `playButton`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DialogButtonState {
    pub cancel_visible: bool,
    pub select_visible: bool,
    pub play_visible: bool,
    pub play_label: String,
}

impl Default for DialogButtonState {
    fn default() -> Self {
        Self {
            cancel_visible: true,
            select_visible: false,
            play_visible: true,
            play_label: ActionFlag::OpenAndPlay.primary_label().to_owned(),
        }
    }
}

/// UI container state corresponding to `Ui::Open ui`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct OpenUiState {
    pub advanced_panel_visible: bool,
    pub mrl_line: String,
    pub options_line: String,
    pub caching_ms: Option<i64>,
    pub start_time_ms: Option<i64>,
    pub stop_time_ms: Option<i64>,
    pub input_slave: Option<String>,
}

/// Resulting command emitted by `OpenDialog` slots (`play`, `enqueue`, `stream`, `transcode`, `selectSlots`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DialogOutcome {
    Play {
        mrls: Vec<String>,
        options: String,
    },
    Enqueue {
        mrls: Vec<String>,
        options: String,
        enqueue: bool,
    },
    Stream {
        mrls: Vec<String>,
        options: String,
        transcode_only: bool,
    },
    Select {
        mrls: Vec<String>,
        options: String,
    },
    Cancelled,
}

/// Pure-Rust representation of `OpenDialog` from `modules/gui/qt/dialogs/open/open.hpp`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OpenDialog {
    options_mrl: String,
    stored_method: String,
    items_mrl: Vec<String>,
    ui: OpenUiState,
    file_open_panel: FileOpenPanelState,
    net_open_panel: NetOpenPanelState,
    disc_open_panel: DiscOpenPanelState,
    capture_open_panel: CaptureOpenPanelState,
    action_flag: ActionFlag,
    active_tab: OpenTab,
    visible: bool,
    buttons: DialogButtonState,
    last_outcome: Option<DialogOutcome>,
}

impl Default for OpenDialog {
    fn default() -> Self {
        Self::new()
    }
}

impl OpenDialog {
    /// Constructs a new `OpenDialog` matching `OpenDialog(qt_intf_t *, QWindow *parent = nullptr)`.
    pub fn new() -> Self {
        let mut dlg = Self {
            options_mrl: String::new(),
            stored_method: String::new(),
            items_mrl: Vec::new(),
            ui: OpenUiState::default(),
            file_open_panel: FileOpenPanelState::default(),
            net_open_panel: NetOpenPanelState::default(),
            disc_open_panel: DiscOpenPanelState::default(),
            capture_open_panel: CaptureOpenPanelState::default(),
            action_flag: ActionFlag::OPEN_AND_PLAY,
            active_tab: OpenTab::OPEN_FILE_TAB,
            visible: false,
            buttons: DialogButtonState::default(),
            last_outcome: None,
        };
        dlg.set_menu_action();
        dlg
    }

    /// Shows the specified tab and sets the action mode (`showTab(OpenTab, ActionFlag)`).
    pub fn show_tab(&mut self, tab: OpenTab, action: ActionFlag) {
        self.active_tab = tab;
        self.set_action_flag(action);
        self.visible = true;
        self.update_mrl();
    }

    /// Returns the primary MRL string (`getMRL(bool b = true)`).
    ///
    /// When `with_options` is `true`, appends `options_mrl` if non-empty.
    pub fn get_mrl(&self, with_options: bool) -> String {
        let first = match self.items_mrl.first() {
            Some(mrl) if !mrl.is_empty() => mrl.as_str(),
            _ => return String::new(),
        };

        if with_options && !self.options_mrl.trim().is_empty() {
            format!("{first} {}", self.options_mrl.trim())
        } else {
            first.to_owned()
        }
    }

    /// Returns the list of queued MRLs (`getMRLs()`).
    pub fn get_mrls(&self) -> &[String] {
        &self.items_mrl
    }

    /// Returns the current options string (`getOptions()`).
    pub fn get_options(&self) -> &str {
        &self.options_mrl
    }

    /// Updates the action flag (`setActionFlag(ActionFlag)`).
    pub fn set_action_flag(&mut self, action_flag: ActionFlag) {
        self.action_flag = action_flag;
        self.set_menu_action();
    }

    /// Returns the current `ActionFlag`.
    pub const fn action_flag(&self) -> ActionFlag {
        self.action_flag
    }

    /// Returns the active `OpenTab`.
    pub const fn active_tab(&self) -> OpenTab {
        self.active_tab
    }

    /// Returns whether the dialog is currently visible.
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Returns whether the advanced options panel is expanded.
    pub const fn is_advanced_panel_visible(&self) -> bool {
        self.ui.advanced_panel_visible
    }

    /// Returns the current button visibility and label configuration.
    pub const fn buttons(&self) -> &DialogButtonState {
        &self.buttons
    }

    /// Returns the current UI state snapshot.
    pub const fn ui_state(&self) -> &OpenUiState {
        &self.ui
    }

    /// Returns the last completed or cancelled dialog outcome.
    pub const fn last_outcome(&self) -> Option<&DialogOutcome> {
        self.last_outcome.as_ref()
    }

    /// Mutable access to the file panel state.
    pub fn file_panel_mut(&mut self) -> &mut FileOpenPanelState {
        &mut self.file_open_panel
    }

    /// Mutable access to the network panel state.
    pub fn net_panel_mut(&mut self) -> &mut NetOpenPanelState {
        &mut self.net_open_panel
    }

    /// Mutable access to the disc panel state.
    pub fn disc_panel_mut(&mut self) -> &mut DiscOpenPanelState {
        &mut self.disc_open_panel
    }

    /// Mutable access to the capture panel state.
    pub fn capture_panel_mut(&mut self) -> &mut CaptureOpenPanelState {
        &mut self.capture_open_panel
    }

    /// Public slot `selectSlots()`: confirms selection in `Select` mode or dispatches
    /// the configured action.
    pub fn select_slots(&mut self) -> VlcResult<DialogOutcome> {
        if self.items_mrl.is_empty() {
            return Err(VlcError::InvalidArg("no MRL selected".to_owned()));
        }
        let outcome = match self.action_flag {
            ActionFlag::OpenAndPlay => DialogOutcome::Play {
                mrls: self.items_mrl.clone(),
                options: self.options_mrl.clone(),
            },
            ActionFlag::OpenAndEnqueue => DialogOutcome::Enqueue {
                mrls: self.items_mrl.clone(),
                options: self.options_mrl.clone(),
                enqueue: true,
            },
            ActionFlag::OpenAndStream => DialogOutcome::Stream {
                mrls: self.items_mrl.clone(),
                options: self.options_mrl.clone(),
                transcode_only: false,
            },
            ActionFlag::OpenAndSave => DialogOutcome::Stream {
                mrls: self.items_mrl.clone(),
                options: self.options_mrl.clone(),
                transcode_only: true,
            },
            ActionFlag::Select => DialogOutcome::Select {
                mrls: self.items_mrl.clone(),
                options: self.options_mrl.clone(),
            },
        };
        self.last_outcome = Some(outcome.clone());
        self.visible = false;
        Ok(outcome)
    }

    /// Public slot `play()`: triggers playback for the active MRL list.
    pub fn play(&mut self) -> VlcResult<DialogOutcome> {
        self.enqueue(false)
    }

    /// Public slot `stream(bool b_transode_only = false)`: triggers streaming or transcoding.
    pub fn stream(&mut self, transcode_only: bool) -> VlcResult<DialogOutcome> {
        if self.items_mrl.is_empty() {
            return Err(VlcError::InvalidArg(
                "cannot stream with empty MRL list".to_owned(),
            ));
        }
        let outcome = DialogOutcome::Stream {
            mrls: self.items_mrl.clone(),
            options: self.options_mrl.clone(),
            transcode_only,
        };
        self.last_outcome = Some(outcome.clone());
        self.visible = false;
        Ok(outcome)
    }

    /// Public slot `enqueue(bool b_enqueue = true)`: plays or enqueues the current MRLs.
    pub fn enqueue(&mut self, enqueue: bool) -> VlcResult<DialogOutcome> {
        if self.items_mrl.is_empty() {
            return Err(VlcError::InvalidArg(
                "cannot open with empty MRL list".to_owned(),
            ));
        }
        let outcome = if enqueue {
            DialogOutcome::Enqueue {
                mrls: self.items_mrl.clone(),
                options: self.options_mrl.clone(),
                enqueue: true,
            }
        } else {
            DialogOutcome::Play {
                mrls: self.items_mrl.clone(),
                options: self.options_mrl.clone(),
            }
        };
        self.last_outcome = Some(outcome.clone());
        self.visible = false;
        Ok(outcome)
    }

    /// Public slot `transcode()`: delegates to `stream(true)`.
    pub fn transcode(&mut self) -> VlcResult<DialogOutcome> {
        self.stream(true)
    }

    /// Private slot `setMenuAction()`: synchronizes button visibility and labels with `action_flag`.
    pub fn set_menu_action(&mut self) {
        let is_select = self.action_flag == ActionFlag::Select;
        self.buttons.select_visible = is_select;
        self.buttons.play_visible = !is_select;
        self.buttons.cancel_visible = true;
        self.buttons.play_label = self.action_flag.primary_label().to_owned();
    }

    /// Private slot `cancel()`: discards pending submission and hides the dialog.
    pub fn cancel(&mut self) {
        self.last_outcome = Some(DialogOutcome::Cancelled);
        self.visible = false;
    }

    /// Private slot `close()`: closes the dialog window.
    pub fn close(&mut self) {
        self.visible = false;
    }

    /// Private slot `toggleAdvancedPanel()`: toggles visibility of advanced MRL/slave options.
    pub fn toggle_advanced_panel(&mut self) -> bool {
        self.ui.advanced_panel_visible = !self.ui.advanced_panel_visible;
        self.ui.advanced_panel_visible
    }

    /// Private slot `updateMRL(const QStringList&, const QString&)`:
    /// replaces current MRL items and options, keeping UI text synchronized.
    pub fn update_mrl_with(&mut self, items: Vec<String>, options: impl Into<String>) {
        self.items_mrl = items
            .into_iter()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect();
        self.options_mrl = options.into().trim().to_owned();
        self.refresh_ui_lines();
    }

    /// Private slot `updateMRL()`: rebuilds `items_mrl` and `options_mrl` from the active panel
    /// and advanced UI settings (`stored_method`, caching, input-slave).
    pub fn update_mrl(&mut self) {
        let (panel_items, panel_opts) = match self.active_tab {
            OpenTab::File => (
                self.file_open_panel.items.clone(),
                self.file_open_panel.options.clone(),
            ),
            OpenTab::Disc => (
                self.disc_open_panel.items.clone(),
                self.disc_open_panel.options.clone(),
            ),
            OpenTab::Network => (
                self.net_open_panel.items.clone(),
                self.net_open_panel.options.clone(),
            ),
            OpenTab::Capture => (
                self.capture_open_panel.items.clone(),
                self.capture_open_panel.options.clone(),
            ),
        };

        self.items_mrl = panel_items
            .into_iter()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect();

        let mut option_parts = Vec::new();
        let trimmed_panel_opts = panel_opts.trim();
        if !trimmed_panel_opts.is_empty() {
            option_parts.push(trimmed_panel_opts.to_owned());
        }
        if let Some(cache_ms) = self.ui.caching_ms {
            let method = if self.stored_method.is_empty() {
                "file-caching"
            } else {
                self.stored_method.as_str()
            };
            option_parts.push(format!(":{method}={cache_ms}"));
        }
        if let Some(slave) = &self.ui.input_slave {
            let trimmed = slave.trim();
            if !trimmed.is_empty() {
                option_parts.push(format!(":input-slave={trimmed}"));
            }
        }
        if self.active_tab == OpenTab::File
            && let Some(sub) = &self.file_open_panel.subtitle_file
        {
            let trimmed = sub.trim();
            if !trimmed.is_empty() {
                option_parts.push(format!(":sub-file={trimmed}"));
            }
        }

        self.options_mrl = option_parts.join(" ");
        self.refresh_ui_lines();
    }

    /// Private slot `newCachingMethod(const QString&)`: records the active caching option name
    /// (e.g. `"file-caching"`, `"network-caching"`, `"disc-caching"`, `"live-caching"`).
    pub fn new_caching_method(&mut self, method: impl Into<String>) {
        self.stored_method = method.into().trim().to_owned();
        self.update_mrl();
    }

    /// Private slot `signalCurrent(int)`: switches the active tab by index and updates MRL state.
    pub fn signal_current(&mut self, index: i32) -> VlcResult<OpenTab> {
        let idx = usize::try_from(index).map_err(|_| {
            VlcError::InvalidArg(format!("negative OpenTab index {index}"))
        })?;
        let tab = OpenTab::from_index(idx)?;
        self.active_tab = tab;
        self.update_mrl();
        Ok(tab)
    }

    /// Private slot `browseInputSlave()`: sets the secondary input-slave MRL and updates options.
    pub fn browse_input_slave(&mut self, slave_mrl: impl Into<String>) {
        let trimmed = slave_mrl.into().trim().to_owned();
        self.ui.input_slave = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        };
        self.update_mrl();
    }

    /// Sets the caching duration in milliseconds (`ui.cacheSpinBox`) and updates MRL options.
    pub fn set_caching_ms(&mut self, caching_ms: Option<i64>) -> VlcResult<()> {
        if let Some(ms) = caching_ms {
            if ms < 0 {
                return Err(VlcError::InvalidArg(
                    "caching duration must be non-negative".to_owned(),
                ));
            }
            let _ticks: VlcTick = vlc_tick_from_ms(ms);
        }
        self.ui.caching_ms = caching_ms;
        self.update_mrl();
        Ok(())
    }

    /// Splits a space-delimited MRL entry line while respecting quoted paths (`SeparateEntries`).
    pub fn separate_entries(input: &str) -> Vec<String> {
        let mut entries = Vec::new();
        let mut current = String::new();
        let mut quote: Option<char> = None;
        let mut escaped = false;

        for ch in input.chars() {
            if escaped {
                current.push(ch);
                escaped = false;
                continue;
            }
            if ch == '\\' && quote != Some('\'') {
                escaped = true;
                continue;
            }
            match quote {
                Some(q) if ch == q => {
                    quote = None;
                }
                Some(_) => {
                    current.push(ch);
                }
                None if ch == '"' || ch == '\'' => {
                    quote = Some(ch);
                }
                None if ch.is_whitespace() => {
                    if !current.is_empty() {
                        entries.push(std::mem::take(&mut current));
                    }
                }
                None => {
                    current.push(ch);
                }
            }
        }
        if escaped {
            current.push('\\');
        }
        if !current.is_empty() {
            entries.push(current);
        }
        entries
    }

    fn refresh_ui_lines(&mut self) {
        self.ui.mrl_line = self
            .items_mrl
            .iter()
            .map(|item| {
                if item.contains(char::is_whitespace) {
                    format!("\"{item}\"")
                } else {
                    item.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        self.ui.options_line = self.options_mrl.clone();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_tab_indices_and_bounds() {
        assert_eq!(OPEN_TAB_MAX, 4);
        assert_eq!(OpenTab::OPEN_FILE_TAB.as_index(), 0);
        assert_eq!(OpenTab::OPEN_DISC_TAB.as_index(), 1);
        assert_eq!(OpenTab::OPEN_NETWORK_TAB.as_index(), 2);
        assert_eq!(OpenTab::OPEN_CAPTURE_TAB.as_index(), 3);

        for idx in 0..OPEN_TAB_MAX {
            let tab = OpenTab::from_index(idx).expect("valid index");
            assert_eq!(tab.as_index(), idx);
        }
        assert!(OpenTab::from_index(OPEN_TAB_MAX).is_err());
    }

    #[test]
    fn show_tab_action_flags_and_buttons() {
        let mut dlg = OpenDialog::new();
        assert_eq!(dlg.action_flag(), ActionFlag::OPEN_AND_PLAY);
        assert!(dlg.buttons().play_visible);
        assert!(!dlg.buttons().select_visible);

        dlg.show_tab(OpenTab::OPEN_NETWORK_TAB, ActionFlag::SELECT);
        assert!(dlg.is_visible());
        assert_eq!(dlg.active_tab(), OpenTab::Network);
        assert!(!dlg.buttons().play_visible);
        assert!(dlg.buttons().select_visible);
        assert_eq!(dlg.buttons().play_label, "Select");
    }

    #[test]
    fn update_mrl_and_caching_options() {
        let mut dlg = OpenDialog::new();
        dlg.net_panel_mut().items = vec!["https://example.org/stream.m3u8".to_owned()];
        assert!(dlg.signal_current(2).is_ok());
        assert!(dlg.signal_current(-1).is_err());

        dlg.new_caching_method("network-caching");
        dlg.set_caching_ms(Some(1500)).expect("valid caching");
        dlg.browse_input_slave("file:///tmp/audio.aac");

        assert_eq!(
            dlg.get_options(),
            ":network-caching=1500 :input-slave=file:///tmp/audio.aac"
        );
        assert_eq!(dlg.get_mrl(false), "https://example.org/stream.m3u8");
        assert_eq!(
            dlg.get_mrl(true),
            "https://example.org/stream.m3u8 :network-caching=1500 :input-slave=file:///tmp/audio.aac"
        );
    }

    #[test]
    fn separate_entries_and_outcomes() {
        let parsed = OpenDialog::separate_entries(
            r#""/media/My Movie.mkv" 'file:///tmp/a b.mp4' https://vlc.org/test.ts"#,
        );
        assert_eq!(
            parsed,
            vec![
                "/media/My Movie.mkv",
                "file:///tmp/a b.mp4",
                "https://vlc.org/test.ts",
            ]
        );

        let mut dlg = OpenDialog::new();
        assert!(dlg.play().is_err());
        dlg.update_mrl_with(parsed, ":file-caching=300");
        let outcome = dlg.transcode().expect("non-empty MRLs");
        assert!(matches!(
            outcome,
            DialogOutcome::Stream {
                transcode_only: true,
                ..
            }
        ));
        assert!(!dlg.is_visible());
    }
}
