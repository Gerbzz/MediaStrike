//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/sout/sout.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/dialogs/sout/sout.hpp`
//! - Copyright (C) 2006 the VideoLAN team
//! - Authors: Clément Stenac <zorglub@videolan.org>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   compatible with VLC dual-licensed LGPL-2.1-or-later core bindings.
//!
//! Declares [`SoutDialog`], the Qt wizard dialog model and state machine for
//! constructing VLC stream-output (`:sout=#...`) chains across file, network,
//! local display, and transcoding profiles.

use std::fmt;

use crate::prelude::*;

/// Upstream include-guard macro value (`#define QVLC_SOUT_DIALOG_H_ 1`).
pub const QVLC_SOUT_DIALOG_H: u32 = 1;

/// Default window title for [`SoutDialog`].
pub const SOUT_WINDOW_TITLE: &str = "Stream Output";

/// Default window role identifier for [`SoutDialog`].
pub const SOUT_WINDOW_ROLE: &str = "vlc-stream-output";

/// Opaque handle representing a Qt interface context (`qt_intf_t *`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct QtIntfHandle {
    pub id: usize,
}

impl QtIntfHandle {
    /// Creates a new interface handle from an identifier.
    pub const fn new(id: usize) -> Self {
        Self { id }
    }
}

/// Opaque handle representing a parent window (`QWindow *`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct QWindowHandle {
    pub id: usize,
}

impl QWindowHandle {
    /// Creates a new window handle from an identifier.
    pub const fn new(id: usize) -> Self {
        Self { id }
    }
}

/// Wizard presentation style mirroring `QWizard::WizardStyle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum WizardStyle {
    ClassicStyle,
    #[default]
    ModernStyle,
    MacStyle,
    AeroStyle,
}

/// Standard wizard buttons configured by [`SoutDialog`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WizardButton {
    Back,
    Cancel,
    Next,
    Finish,
}

/// Lightweight model of `QPushButton` referenced by `SoutDialog::okButton`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushButton {
    pub text: String,
    pub enabled: bool,
    pub visible: bool,
}

impl PushButton {
    /// Creates an enabled, visible push button with the given label.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            enabled: true,
            visible: true,
        }
    }
}

impl Default for PushButton {
    fn default() -> Self {
        Self::new("OK")
    }
}

/// Stream output destination kinds populated in `ui.destBox` and created by `addDest()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DestKind {
    File = 0,
    Http = 1,
    Mmsh = 2,
    Rtsp = 3,
    SrtTs = 4,
    RistTs = 5,
    RtpTs = 6,
    RtpAvp = 7,
    Udp = 8,
    Icecast = 9,
}

impl DestKind {
    /// All destination kinds in combo-box order (`0..=9`).
    pub const ALL: [DestKind; 10] = [
        Self::File,
        Self::Http,
        Self::Mmsh,
        Self::Rtsp,
        Self::SrtTs,
        Self::RistTs,
        Self::RtpTs,
        Self::RtpAvp,
        Self::Udp,
        Self::Icecast,
    ];

    /// Resolves a destination kind from the combo-box index (`ui.destBox->currentIndex()`).
    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::File),
            1 => Some(Self::Http),
            2 => Some(Self::Mmsh),
            3 => Some(Self::Rtsp),
            4 => Some(Self::SrtTs),
            5 => Some(Self::RistTs),
            6 => Some(Self::RtpTs),
            7 => Some(Self::RtpAvp),
            8 => Some(Self::Udp),
            9 => Some(Self::Icecast),
            _ => None,
        }
    }

    /// Display label used in the `destBox` selector.
    pub const fn selector_label(self) -> &'static str {
        match self {
            Self::File => "File",
            Self::Http => "HTTP",
            Self::Mmsh => "MS-WMSP (MMSH)",
            Self::Rtsp => "RTSP",
            Self::SrtTs => "SRT / MPEG Transport Stream",
            Self::RistTs => "RIST / MPEG Transport Stream",
            Self::RtpTs => "RTP / MPEG Transport Stream",
            Self::RtpAvp => "RTP Audio/Video Profile",
            Self::Udp => "UDP (legacy)",
            Self::Icecast => "Icecast",
        }
    }

    /// Tab caption created by `SoutDialog::addDest()`.
    pub const fn tab_caption(self) -> &'static str {
        match self {
            Self::File => "File",
            Self::Http => "HTTP",
            Self::Mmsh => "WMSP",
            Self::Rtsp => "RTSP",
            Self::SrtTs => "SRT/TS",
            Self::RistTs => "RIST/TS",
            Self::RtpTs => "RTP/TS",
            Self::RtpAvp => "RTP/AVP",
            Self::Udp => "UDP",
            Self::Icecast => "Icecast",
        }
    }

    /// Default muxer override passed to `VirtualDestBox` when applicable.
    pub const fn default_mux_override(self) -> Option<&'static str> {
        match self {
            Self::SrtTs | Self::RistTs | Self::RtpTs => Some("ts"),
            _ => None,
        }
    }
}

impl fmt::Display for DestKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.tab_caption())
    }
}

/// Tab entry inside `Ui::Sout::destTab`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DestTab {
    pub kind: Option<DestKind>,
    pub caption: String,
    pub mrl_fragment: String,
    pub closable: bool,
}

impl DestTab {
    /// Creates the non-closable initial overview/add tab at index 0.
    pub fn overview() -> Self {
        Self {
            kind: None,
            caption: String::new(),
            mrl_fragment: String::new(),
            closable: false,
        }
    }

    /// Creates a destination tab for `kind` with an optional initial MRL fragment.
    pub fn destination(kind: DestKind, mrl_fragment: impl Into<String>) -> Self {
        Self {
            kind: Some(kind),
            caption: kind.tab_caption().to_string(),
            mrl_fragment: mrl_fragment.into(),
            closable: true,
        }
    }
}

/// Pure-Rust representation of the generated `Ui::Sout` form state (`ui_sout.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiSout {
    pub input_mrl: String,
    pub help_text: String,
    pub mrl_edit: String,
    pub mrl_tooltip: String,
    pub tabs_closable: bool,
    pub dest_tabs: Vec<DestTab>,
    pub current_tab_index: usize,
    pub dest_box_items: Vec<DestKind>,
    pub selected_dest_index: usize,
    pub sout_all: bool,
    pub local_output: bool,
    pub transcode_enabled: bool,
    pub profile_mux: String,
    pub profile_transcode: String,
}

impl UiSout {
    /// Initializes form widgets matching `SoutDialog`'s constructor setup.
    pub fn new(input_chain: &str) -> Self {
        Self {
            input_mrl: input_chain.to_string(),
            help_text: String::from(
                "This wizard will allow you to stream or convert your media for use locally, \
                 on your private network, or on the Internet.\n\
                 You should start by checking that source matches what you want your input to be \
                 and then press the \"Next\" button to continue.\n",
            ),
            mrl_edit: String::new(),
            mrl_tooltip: String::from(
                "Stream output string.\n\
                 This is automatically generated when you change the above settings,\n\
                 but you can change it manually.",
            ),
            tabs_closable: true,
            dest_tabs: vec![DestTab::overview()],
            current_tab_index: 0,
            dest_box_items: DestKind::ALL.to_vec(),
            selected_dest_index: 0,
            sout_all: false,
            local_output: false,
            transcode_enabled: false,
            profile_mux: String::new(),
            profile_transcode: String::new(),
        }
    }
}

impl Default for UiSout {
    fn default() -> Self {
        Self::new("")
    }
}

/// Stream output configuration wizard (`class SoutDialog : public QWizard`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoutDialog {
    pub parent: Option<QWindowHandle>,
    pub p_intf: Option<QtIntfHandle>,
    pub ui: UiSout,
    chain: String,
    ok_button: Option<PushButton>,
    wizard_style: WizardStyle,
    window_title: String,
    window_role: String,
    button_texts: [(WizardButton, &'static str); 4],
    result: Option<i32>,
    finished: bool,
}

impl SoutDialog {
    /// Constructs a new `SoutDialog` (`SoutDialog(QWindow* parent, qt_intf_t*, const QString& chain = "")`).
    pub fn new(
        parent: Option<QWindowHandle>,
        p_intf: Option<QtIntfHandle>,
        chain: &str,
    ) -> Self {
        Self {
            parent,
            p_intf,
            ui: UiSout::new(chain),
            chain: String::new(),
            ok_button: None,
            wizard_style: WizardStyle::ModernStyle,
            window_title: SOUT_WINDOW_TITLE.to_string(),
            window_role: SOUT_WINDOW_ROLE.to_string(),
            button_texts: [
                (WizardButton::Back, "Back"),
                (WizardButton::Cancel, "Cancel"),
                (WizardButton::Next, "Next"),
                (WizardButton::Finish, "Stream"),
            ],
            result: None,
            finished: false,
        }
    }

    /// Returns the generated stream-output MRL chain (`QString getChain()`).
    pub fn get_chain(&self) -> &str {
        &self.chain
    }

    /// Updates the stored chain string directly.
    pub fn set_chain(&mut self, chain: impl Into<String>) {
        self.chain = chain.into();
    }

    /// Finalizes the wizard dialog (`virtual void done(int)`), capturing the
    /// possibly user-edited text from `ui.mrl_edit` into `chain`.
    pub fn done(&mut self, r: i32) {
        self.chain = self.ui.mrl_edit.clone();
        self.result = Some(r);
        self.finished = true;
    }

    /// Returns the result code passed to [`SoutDialog::done`], if finished.
    pub fn dialog_result(&self) -> Option<i32> {
        self.result
    }

    /// Returns `true` if [`SoutDialog::done`] has been invoked.
    pub fn is_finished(&self) -> bool {
        self.finished
    }

    /// Recomputes `chain` and `ui.mrl_edit` from the current wizard widgets (`void updateChain()`).
    pub fn update_chain(&mut self) {
        let mut modules: Vec<String> = Vec::new();

        if !self.ui.profile_transcode.is_empty() && self.ui.transcode_enabled {
            modules.push(self.ui.profile_transcode.clone());
        }

        let tab_count = self.ui.dest_tabs.len();
        let multi = tab_count >= 3 || (tab_count == 2 && self.ui.local_output);

        if multi {
            let mut dst_options: Vec<String> = Vec::new();
            for tab in self.ui.dest_tabs.iter().skip(1) {
                if tab.mrl_fragment.is_empty() {
                    continue;
                }
                let escaped = escape_sout_option_value(&tab.mrl_fragment);
                dst_options.push(format!("dst=\"{escaped}\""));
            }
            if self.ui.local_output {
                dst_options.push(String::from("dst=display"));
            }
            if dst_options.is_empty() {
                modules.push(String::from("duplicate"));
            } else {
                modules.push(format!("duplicate{{{}}}", dst_options.join(",")));
            }
        } else {
            for tab in self.ui.dest_tabs.iter().skip(1) {
                if !tab.mrl_fragment.is_empty() {
                    modules.push(tab.mrl_fragment.clone());
                }
            }
            if self.ui.local_output {
                modules.push(String::from("display"));
            }
        }

        let mut built = String::from(":sout=#");
        built.push_str(&modules.join(":"));

        if self.ui.sout_all {
            built.push_str(" :sout-all");
        } else {
            built.push_str(" :no-sout-all");
        }
        built.push_str(" :sout-keep");

        self.chain = built.clone();
        self.ui.mrl_edit = built;
    }

    /// Closes a destination tab (`void closeTab(int)`), ignoring tab 0 and refreshing the chain.
    pub fn close_tab(&mut self, index: usize) -> VlcResult<()> {
        if index == 0 {
            return Ok(());
        }
        if index >= self.ui.dest_tabs.len() {
            return Err(VlcError::InvalidArg(format!(
                "tab index {index} out of bounds (count = {})",
                self.ui.dest_tabs.len()
            )));
        }
        self.ui.dest_tabs.remove(index);
        if self.ui.current_tab_index >= self.ui.dest_tabs.len() {
            self.ui.current_tab_index = self.ui.dest_tabs.len().saturating_sub(1);
        }
        self.update_chain();
        Ok(())
    }

    /// Adds a destination tab corresponding to `ui.selected_dest_index` (`void addDest()`).
    pub fn add_dest(&mut self) -> VlcResult<usize> {
        let kind = DestKind::from_index(self.ui.selected_dest_index).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "invalid destination index: {}",
                self.ui.selected_dest_index
            ))
        })?;
        self.add_dest_with_mrl(kind, "")
    }

    /// Adds a destination tab of `kind` with an initial MRL fragment and updates the chain.
    pub fn add_dest_with_mrl(
        &mut self,
        kind: DestKind,
        mrl_fragment: impl Into<String>,
    ) -> VlcResult<usize> {
        self.ui
            .dest_tabs
            .push(DestTab::destination(kind, mrl_fragment));
        let index = self.ui.dest_tabs.len() - 1;
        self.ui.current_tab_index = index;
        self.update_chain();
        Ok(index)
    }

    /// Updates the MRL fragment on an existing destination tab and regenerates the chain.
    pub fn set_dest_mrl(
        &mut self,
        tab_index: usize,
        mrl_fragment: impl Into<String>,
    ) -> VlcResult<()> {
        if tab_index == 0 || tab_index >= self.ui.dest_tabs.len() {
            return Err(VlcError::InvalidArg(format!(
                "invalid destination tab index: {tab_index}"
            )));
        }
        self.ui.dest_tabs[tab_index].mrl_fragment = mrl_fragment.into();
        self.update_chain();
        Ok(())
    }

    /// Returns the configured wizard style.
    pub const fn wizard_style(&self) -> WizardStyle {
        self.wizard_style
    }

    /// Returns the dialog window title.
    pub fn window_title(&self) -> &str {
        &self.window_title
    }

    /// Returns the dialog window role.
    pub fn window_role(&self) -> &str {
        &self.window_role
    }

    /// Returns the label assigned to a wizard button.
    pub fn button_text(&self, button: WizardButton) -> Option<&'static str> {
        self.button_texts
            .iter()
            .find(|(b, _)| *b == button)
            .map(|(_, text)| *text)
    }

    /// Returns a reference to the optional OK button (`okButton`).
    pub fn ok_button(&self) -> Option<&PushButton> {
        self.ok_button.as_ref()
    }

    /// Sets or clears the optional OK button (`okButton`).
    pub fn set_ok_button(&mut self, button: Option<PushButton>) {
        self.ok_button = button;
    }
}

impl Default for SoutDialog {
    fn default() -> Self {
        Self::new(None, None, "")
    }
}

/// Escapes backslashes and double quotes for nested `duplicate{dst="..."}` options.
fn escape_sout_option_value(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constructor_defaults_and_button_labels() {
        assert_eq!(QVLC_SOUT_DIALOG_H, 1);
        let dlg = SoutDialog::new(
            Some(QWindowHandle::new(7)),
            Some(QtIntfHandle::new(42)),
            "file:///tmp/input.mp4",
        );
        assert_eq!(dlg.window_title(), "Stream Output");
        assert_eq!(dlg.window_role(), "vlc-stream-output");
        assert_eq!(dlg.wizard_style(), WizardStyle::ModernStyle);
        assert_eq!(dlg.ui.input_mrl, "file:///tmp/input.mp4");
        assert_eq!(dlg.ui.dest_tabs.len(), 1);
        assert!(!dlg.ui.dest_tabs[0].closable);
        assert_eq!(dlg.button_text(WizardButton::Finish), Some("Stream"));
        assert_eq!(dlg.get_chain(), "");
    }

    #[test]
    fn test_single_dest_and_transcode_chain() {
        let mut dlg = SoutDialog::default();
        dlg.ui.transcode_enabled = true;
        dlg.ui.profile_transcode = String::from("transcode{vcodec=h264,acodec=mpga}");
        dlg.ui.sout_all = true;

        let idx = dlg
            .add_dest_with_mrl(DestKind::File, "std{access=file,mux=mp4,dst=/tmp/out.mp4}")
            .expect("add file dest");
        assert_eq!(idx, 1);
        assert_eq!(
            dlg.get_chain(),
            ":sout=#transcode{vcodec=h264,acodec=mpga}:std{access=file,mux=mp4,dst=/tmp/out.mp4} :sout-all :sout-keep"
        );
    }

    #[test]
    fn test_duplicate_chain_with_local_output_and_close_tab() {
        let mut dlg = SoutDialog::default();
        dlg.ui.local_output = true;
        dlg.ui.selected_dest_index = 1; // HTTP
        let tab1 = dlg.add_dest().expect("add http dest");
        dlg.set_dest_mrl(tab1, "std{access=http,mux=ts,dst=:8080}")
            .expect("set http mrl");

        assert_eq!(
            dlg.get_chain(),
            ":sout=#duplicate{dst=\"std{access=http,mux=ts,dst=:8080}\",dst=display} :no-sout-all :sout-keep"
        );

        // Tab 0 is protected and must remain intact.
        dlg.close_tab(0).expect("closing tab 0 is a no-op");
        assert_eq!(dlg.ui.dest_tabs.len(), 2);

        // Closing tab 1 leaves only local display output.
        dlg.close_tab(1).expect("close http tab");
        assert_eq!(dlg.ui.dest_tabs.len(), 1);
        assert_eq!(dlg.get_chain(), ":sout=#display :no-sout-all :sout-keep");
    }

    #[test]
    fn test_done_captures_manual_mrl_edit_and_rejects_invalid_indices() {
        let mut dlg = SoutDialog::default();
        dlg.ui.selected_dest_index = 99;
        assert!(dlg.add_dest().is_err());
        assert!(dlg.close_tab(5).is_err());

        dlg.ui.mrl_edit = String::from(":sout=#custom{opt=1} :sout-keep");
        dlg.done(1);
        assert!(dlg.is_finished());
        assert_eq!(dlg.dialog_result(), Some(1));
        assert_eq!(dlg.get_chain(), ":sout=#custom{opt=1} :sout-keep");
    }
}
