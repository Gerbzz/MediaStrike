//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/sout/sout.cpp`
//! (and its paired declaration `modules/gui/qt/dialogs/sout/sout.hpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2006-2009 the VideoLAN team
//! Authors: Clément Stenac <zorglub@videolan.org>,
//!          Jean-Baptiste Kempf <jb@videolan.org>
//! Licensed under the GNU General Public License version 2 or later
//! (`GPL-2.0-or-later`).
//!
//! This module models the Qt Stream Output (`SoutDialog`) wizard state machine,
//! destination tab management, stream output chain (`SoutChain`) assembly,
//! and MRL generation logic in 100% self-contained safe Rust.

use crate::prelude::*;
use std::fmt;

/// Window title set in `SoutDialog::SoutDialog`.
pub const SOUT_WINDOW_TITLE: &str = "Stream Output";

/// Window role set in `SoutDialog::SoutDialog`.
pub const SOUT_WINDOW_ROLE: &str = "vlc-stream-output";

/// Resource icon path for tab 0 (`+` / add destination tab).
pub const SOUT_ADD_TAB_ICON: &str = ":/menu/add.svg";

/// Introductory wizard help text displayed in `ui.helpEdit`.
pub const SOUT_HELP_TEXT: &str = "This wizard will allow you to stream or convert your media for use locally, on your private network, or on the Internet.\nYou should start by checking that source matches what you want your input to be and then press the \"Next\" button to continue.\n";

/// Tooltip displayed on `ui.mrlEdit`.
pub const SOUT_MRL_TOOLTIP: &str = "Stream output string.\nThis is automatically generated when you change the above settings,\nbut you can change it manually.";

/// Wizard Back button label.
pub const WIZARD_BUTTON_BACK: &str = "Back";

/// Wizard Cancel button label.
pub const WIZARD_BUTTON_CANCEL: &str = "Cancel";

/// Wizard Next button label.
pub const WIZARD_BUTTON_NEXT: &str = "Next";

/// Wizard Finish button label (`QWizard::FinishButton`).
pub const WIZARD_BUTTON_FINISH: &str = "Stream";

/// Prefix passed to `SoutChain` in `SoutDialog::updateChain()`.
pub const SOUT_CHAIN_HEADER: &str = ":sout=#";

/// Flag appended when `soutAll` is checked.
pub const SOUT_OPT_ALL: &str = " :sout-all";

/// Flag appended when `soutAll` is unchecked.
pub const SOUT_OPT_NO_ALL: &str = " :no-sout-all";

/// Flag always appended at the end of the generated sout chain.
pub const SOUT_OPT_KEEP: &str = " :sout-keep";

/// Wizard visual style configured by `SoutDialog::SoutDialog`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WizardStyle {
    /// `QWizard::ModernStyle` (selected to avoid Aero incompatibility with Windows dark mode).
    #[default]
    ModernStyle,
}

/// Wizard completion result passed to `SoutDialog::done(int r)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WizardResult {
    Rejected,
    Accepted,
    Custom(i32),
}

impl WizardResult {
    /// Maps a Qt `QDialog::DialogCode` integer (`0` = Rejected, `1` = Accepted) to `WizardResult`.
    pub const fn from_code(code: i32) -> Self {
        match code {
            0 => Self::Rejected,
            1 => Self::Accepted,
            other => Self::Custom(other),
        }
    }

    /// Returns the numeric Qt dialog code.
    pub const fn to_code(self) -> i32 {
        match self {
            Self::Rejected => 0,
            Self::Accepted => 1,
            Self::Custom(c) => c,
        }
    }
}

/// Stream output destination kinds populated in `ui.destBox` (`0..=9`)
/// and instantiated in `SoutDialog::addDest()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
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
    /// Ordered list of all destination kinds matching `ui.destBox` combo-box indices.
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

    /// Ordered display strings added to `ui.destBox` in `SoutDialog::SoutDialog`.
    pub const SELECTOR_LABELS: [&'static str; 10] = [
        "File",
        "HTTP",
        "MS-WMSP (MMSH)",
        "RTSP",
        "SRT / MPEG Transport Stream",
        "RIST / MPEG Transport Stream",
        "RTP / MPEG Transport Stream",
        "RTP Audio/Video Profile",
        "UDP (legacy)",
        "Icecast",
    ];

    /// Resolves a `ui.destBox` combo-box index (`0..=9`) into a `DestKind`.
    pub fn from_index(index: usize) -> VlcResult<Self> {
        match index {
            0 => Ok(Self::File),
            1 => Ok(Self::Http),
            2 => Ok(Self::Mmsh),
            3 => Ok(Self::Rtsp),
            4 => Ok(Self::SrtTs),
            5 => Ok(Self::RistTs),
            6 => Ok(Self::RtpTs),
            7 => Ok(Self::RtpAvp),
            8 => Ok(Self::Udp),
            9 => Ok(Self::Icecast),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid sout destination index: {index}"
            ))),
        }
    }

    /// Returns the 0-based `ui.destBox` index.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Returns the combo-box label in `ui.destBox`.
    pub const fn selector_label(self) -> &'static str {
        Self::SELECTOR_LABELS[self as usize]
    }

    /// Returns the tab caption added to `ui.destTab` in `SoutDialog::addDest()`.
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

    /// Returns the forced muxer passed to the destination widget constructor, if any.
    ///
    /// Upstream `SoutDialog::addDest()` passes `"ts"` to `SRTDestBox`, `RISTDestBox`,
    /// and the TS variant of `RTPDestBox`.
    pub const fn forced_mux(self) -> Option<&'static str> {
        match self {
            Self::SrtTs | Self::RistTs | Self::RtpTs => Some("ts"),
            _ => None,
        }
    }
}

/// Escapes `'`, `"`, and `\` with a leading backslash, mirroring `config_StringEscape()`.
fn config_string_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if matches!(ch, '\'' | '"' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// A value attached to a `SoutModule` option (`SoutOption`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SoutOption {
    /// Unescaped string value; quoted with `'...'` if it contains `=`, `,`, space, or tab.
    String(String),
    /// Pre-escaped / raw string value emitted verbatim (e.g. `smrl.option("dst", tempMRL, true)`).
    EscapedString(String),
    /// Nested `SoutModule` value.
    Nested(SoutModule),
}

impl SoutOption {
    /// Serializes this option value according to `SoutOption::to_string()`.
    pub fn to_sout_string(&self) -> String {
        match self {
            Self::EscapedString(s) => s.clone(),
            Self::String(s) => {
                if s.is_empty() {
                    return String::new();
                }
                let needs_quotes = s.contains(['=', ',', ' ', '\t']);
                let escaped = config_string_escape(s);
                if needs_quotes {
                    format!("'{escaped}'")
                } else {
                    escaped
                }
            }
            Self::Nested(module) => module.to_sout_string(),
        }
    }
}

impl fmt::Display for SoutOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_sout_string())
    }
}

/// A single stream-output module node (`name{k1=v1,k2=v2}`) in a `SoutChain`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SoutModule {
    module_name: String,
    options: Vec<(String, SoutOption)>,
}

impl SoutModule {
    /// Creates a new `SoutModule` with the given module name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            module_name: name.into(),
            options: Vec::new(),
        }
    }

    /// Returns the module name.
    pub fn name(&self) -> &str {
        &self.module_name
    }

    /// Appends a flag-only option (`name` with empty value).
    pub fn option_flag(&mut self, name: impl Into<String>) {
        self.options
            .push((name.into(), SoutOption::String(String::new())));
    }

    /// Appends a key/value option with optional pre-escaped marker.
    pub fn option(&mut self, name: impl Into<String>, value: impl Into<String>, escaped: bool) {
        let val = if escaped {
            SoutOption::EscapedString(value.into())
        } else {
            SoutOption::String(value.into())
        };
        self.options.push((name.into(), val));
    }

    /// Appends a nested module option.
    pub fn option_nested(&mut self, name: impl Into<String>, module: SoutModule) {
        self.options.push((name.into(), SoutOption::Nested(module)));
    }

    /// Serializes the module (`moduleName` or `moduleName{opt1=val1,opt2}`).
    pub fn to_sout_string(&self) -> String {
        let mut s = self.module_name.clone();
        if !self.options.is_empty() {
            s.push('{');
            for (idx, (key, opt)) in self.options.iter().enumerate() {
                s.push_str(key);
                let val = opt.to_sout_string();
                if !val.is_empty() {
                    s.push('=');
                    s.push_str(&val);
                }
                if idx + 1 < self.options.len() {
                    s.push(',');
                }
            }
            s.push('}');
        }
        s
    }
}

impl fmt::Display for SoutModule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_sout_string())
    }
}

/// Stream output chain builder (`SoutChain` from `util/soutchain.hpp`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SoutChain {
    hdr: String,
    modules: Vec<SoutModule>,
}

impl SoutChain {
    /// Creates a chain with the given header (e.g. `":sout=#"`).
    pub fn new(header: impl Into<String>) -> Self {
        Self {
            hdr: header.into(),
            modules: Vec::new(),
        }
    }

    /// Clears header and all modules.
    pub fn clear(&mut self) {
        self.hdr.clear();
        self.modules.clear();
    }

    /// Sets the chain header.
    pub fn set_header(&mut self, new_header: impl Into<String>) {
        self.hdr = new_header.into();
    }

    /// Returns the chain header.
    pub fn header(&self) -> &str {
        &self.hdr
    }

    /// Appends a new module and returns a mutable reference to it.
    pub fn begin(&mut self, module: impl Into<String>) -> &mut SoutModule {
        self.modules.push(SoutModule::new(module));
        let last = self.modules.len() - 1;
        &mut self.modules[last]
    }

    /// Compatibility marker matching `SoutChain::end()` in upstream VLC.
    pub fn end(&mut self) {}

    /// Appends an already constructed `SoutModule`.
    pub fn push_module(&mut self, module: SoutModule) {
        self.modules.push(module);
    }

    /// Appends an option to the most recently begun module, if any.
    pub fn option(&mut self, name: impl Into<String>, value: impl Into<String>, escaped: bool) {
        if let Some(last) = self.modules.last_mut() {
            last.option(name, value, escaped);
        }
    }

    /// Serializes the full chain (`<header><m0>:<m1>:...`).
    pub fn to_sout_string(&self) -> String {
        let mut chain = self.hdr.clone();
        for (idx, module) in self.modules.iter().enumerate() {
            chain.push_str(&module.to_sout_string());
            if idx + 1 < self.modules.len() {
                chain.push(':');
            }
        }
        chain
    }
}

impl fmt::Display for SoutChain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_sout_string())
    }
}

/// Abstract stream-output destination widget interface (`VirtualDestBox`).
pub trait VirtualDest: fmt::Debug {
    /// Returns the destination kind represented by this widget.
    fn kind(&self) -> DestKind;

    /// Generates the destination's MRL fragment given the profile muxer `mux`.
    /// Returning an empty string indicates the destination has no valid configuration yet.
    fn get_mrl(&self, mux: &str) -> String;
}

/// Concrete in-memory `VirtualDest` backing a destination tab created via `add_dest()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SimpleDest {
    kind: DestKind,
    mrl: String,
    respect_profile_mux: bool,
}

impl SimpleDest {
    /// Creates an unconfigured destination widget of `kind` (initially empty MRL).
    pub fn new(kind: DestKind) -> Self {
        Self {
            kind,
            mrl: String::new(),
            respect_profile_mux: false,
        }
    }

    /// Creates a destination widget returning a fixed MRL string.
    pub fn with_mrl(kind: DestKind, mrl: impl Into<String>) -> Self {
        Self {
            kind,
            mrl: mrl.into(),
            respect_profile_mux: false,
        }
    }

    /// Creates a destination widget that replaces `{mux}` with the effective muxer
    /// (the destination's `forced_mux()` if present, otherwise the profile muxer).
    pub fn with_mux_template(kind: DestKind, mrl_template: impl Into<String>) -> Self {
        Self {
            kind,
            mrl: mrl_template.into(),
            respect_profile_mux: true,
        }
    }

    /// Updates the destination MRL string.
    pub fn set_mrl(&mut self, mrl: impl Into<String>) {
        self.mrl = mrl.into();
    }
}

impl VirtualDest for SimpleDest {
    fn kind(&self) -> DestKind {
        self.kind
    }

    fn get_mrl(&self, mux: &str) -> String {
        if self.mrl.is_empty() {
            return String::new();
        }
        if self.respect_profile_mux {
            let effective_mux = self.kind.forced_mux().unwrap_or(mux);
            self.mrl.replace("{mux}", effective_mux)
        } else {
            self.mrl.clone()
        }
    }
}

/// Profile settings corresponding to `VLCProfileSelector` (`ui.profileSelect`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ProfileSelection {
    /// Selected muxer name returned by `profileSelect->getMux()`.
    pub mux: String,
    /// Transcode chain module returned by `profileSelect->getTranscode().to_string()`.
    pub transcode: String,
}

impl ProfileSelection {
    /// Creates a new `ProfileSelection`.
    pub fn new(mux: impl Into<String>, transcode: impl Into<String>) -> Self {
        Self {
            mux: mux.into(),
            transcode: transcode.into(),
        }
    }
}

/// A single destination tab entry (`index >= 1`) in `ui.destTab`.
#[derive(Debug)]
pub struct DestTab {
    caption: String,
    dest: Box<dyn VirtualDest>,
}

impl DestTab {
    /// Returns the tab caption displayed on `ui.destTab`.
    pub fn caption(&self) -> &str {
        &self.caption
    }

    /// Returns a reference to the underlying `VirtualDest`.
    pub fn dest(&self) -> &dyn VirtualDest {
        self.dest.as_ref()
    }
}

/// Pure-Rust state machine for VLC's `SoutDialog` (`QWizard` stream output dialog).
#[derive(Debug)]
pub struct SoutDialog {
    window_title: String,
    window_role: String,
    wizard_style: WizardStyle,
    input_chain: String,
    help_text: String,
    mrl_tooltip: String,
    tabs_closable: bool,
    tab0_close_button_hidden: bool,
    selected_dest_index: usize,
    tabs: Vec<DestTab>,
    current_tab_index: usize,
    sout_all: bool,
    local_output: bool,
    transcode_enabled: bool,
    profile: ProfileSelection,
    mrl_edit: String,
    chain: String,
    dialog_result: Option<WizardResult>,
}

impl SoutDialog {
    /// Constructs a `SoutDialog` initialized with `input_chain`, mirroring `SoutDialog::SoutDialog()`.
    pub fn new(input_chain: impl Into<String>) -> Self {
        let mut dlg = Self {
            window_title: SOUT_WINDOW_TITLE.to_string(),
            window_role: SOUT_WINDOW_ROLE.to_string(),
            wizard_style: WizardStyle::ModernStyle,
            input_chain: input_chain.into(),
            help_text: SOUT_HELP_TEXT.to_string(),
            mrl_tooltip: SOUT_MRL_TOOLTIP.to_string(),
            tabs_closable: true,
            tab0_close_button_hidden: true,
            selected_dest_index: 0,
            tabs: Vec::new(),
            current_tab_index: 0,
            sout_all: false,
            local_output: false,
            transcode_enabled: false,
            profile: ProfileSelection::default(),
            mrl_edit: String::new(),
            chain: String::new(),
            dialog_result: None,
        };
        dlg.update_chain();
        dlg
    }

    /// Returns the window title (`"Stream Output"`).
    pub fn window_title(&self) -> &str {
        &self.window_title
    }

    /// Returns the window role (`"vlc-stream-output"`).
    pub fn window_role(&self) -> &str {
        &self.window_role
    }

    /// Returns the wizard style (`WizardStyle::ModernStyle`).
    pub const fn wizard_style(&self) -> WizardStyle {
        self.wizard_style
    }

    /// Returns the initial input MRL passed to `ui.inputBox->setMRL(inputChain)`.
    pub fn input_chain(&self) -> &str {
        &self.input_chain
    }

    /// Sets the input MRL on `ui.inputBox`.
    pub fn set_input_chain(&mut self, input_chain: impl Into<String>) {
        self.input_chain = input_chain.into();
    }

    /// Returns the wizard help text.
    pub fn help_text(&self) -> &str {
        &self.help_text
    }

    /// Returns the MRL edit tooltip text.
    pub fn mrl_tooltip(&self) -> &str {
        &self.mrl_tooltip
    }

    /// Returns whether destination tabs are closable (`true`).
    pub const fn tabs_closable(&self) -> bool {
        self.tabs_closable
    }

    /// Returns whether tab 0's close button is hidden (`true`).
    pub const fn tab0_close_button_hidden(&self) -> bool {
        self.tab0_close_button_hidden
    }

    /// Returns the items populated in `ui.destBox`.
    pub const fn dest_box_items() -> &'static [&'static str] {
        &DestKind::SELECTOR_LABELS
    }

    /// Returns the currently selected index in `ui.destBox`.
    pub const fn selected_dest_index(&self) -> usize {
        self.selected_dest_index
    }

    /// Selects an index in `ui.destBox` (`0..=9`).
    pub fn set_selected_dest_index(&mut self, index: usize) -> VlcResult<()> {
        let _ = DestKind::from_index(index)?;
        self.selected_dest_index = index;
        Ok(())
    }

    /// Total number of tabs in `ui.destTab`, including the permanent tab 0 (`1 + self.tabs.len()`).
    pub fn tab_count(&self) -> usize {
        1 + self.tabs.len()
    }

    /// Returns the active tab index in `ui.destTab`.
    pub const fn current_tab_index(&self) -> usize {
        self.current_tab_index
    }

    /// Sets the active tab index in `ui.destTab`.
    pub fn set_current_tab_index(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.tab_count() {
            return Err(VlcError::InvalidArg(format!(
                "tab index {index} out of bounds (tab_count = {})",
                self.tab_count()
            )));
        }
        self.current_tab_index = index;
        Ok(())
    }

    /// Returns the caption for tab `index` (`1..tab_count()`), or `None` for tab 0 / out of bounds.
    pub fn tab_caption(&self, index: usize) -> Option<&str> {
        if index == 0 {
            return None;
        }
        self.tabs.get(index - 1).map(DestTab::caption)
    }

    /// Returns the destination tabs (`tab_index >= 1`).
    pub fn dest_tabs(&self) -> &[DestTab] {
        &self.tabs
    }

    /// Closes a destination tab at `index`, mirroring `SoutDialog::closeTab(int i)`.
    ///
    /// Tab `0` (the add-destination tab) is never closed and returns `false`.
    /// Valid tabs `1..tab_count()` are removed, `update_chain()` is run, and `true` is returned.
    pub fn close_tab(&mut self, index: usize) -> bool {
        if index == 0 || index >= self.tab_count() {
            return false;
        }
        self.tabs.remove(index - 1);
        if self.current_tab_index >= self.tab_count() {
            self.current_tab_index = self.tab_count() - 1;
        } else if self.current_tab_index > index {
            self.current_tab_index -= 1;
        }
        self.update_chain();
        true
    }

    /// Adds a destination tab corresponding to `selected_dest_index`, mirroring `SoutDialog::addDest()`.
    ///
    /// Returns the new tab index (`>= 1`) and updates the generated chain.
    pub fn add_dest(&mut self) -> VlcResult<usize> {
        let kind = DestKind::from_index(self.selected_dest_index)?;
        let idx = self.add_dest_box(Box::new(SimpleDest::new(kind)));
        Ok(idx)
    }

    /// Adds a custom `VirtualDest` box as a new destination tab, selects it, and updates the chain.
    pub fn add_dest_box(&mut self, dest: Box<dyn VirtualDest>) -> usize {
        let caption = dest.kind().tab_caption().to_string();
        self.tabs.push(DestTab { caption, dest });
        let index = self.tabs.len();
        self.current_tab_index = index;
        self.update_chain();
        index
    }

    /// Returns whether `ui.soutAll` is checked.
    pub const fn sout_all(&self) -> bool {
        self.sout_all
    }

    /// Sets `ui.soutAll` and triggers `update_chain()`.
    pub fn set_sout_all(&mut self, enabled: bool) {
        self.sout_all = enabled;
        self.update_chain();
    }

    /// Returns whether `ui.localOutput` is checked.
    pub const fn local_output(&self) -> bool {
        self.local_output
    }

    /// Sets `ui.localOutput` and triggers `update_chain()`.
    pub fn set_local_output(&mut self, enabled: bool) {
        self.local_output = enabled;
        self.update_chain();
    }

    /// Returns whether `ui.transcodeBox` is checked.
    pub const fn transcode_enabled(&self) -> bool {
        self.transcode_enabled
    }

    /// Sets `ui.transcodeBox` and triggers `update_chain()`.
    pub fn set_transcode_enabled(&mut self, enabled: bool) {
        self.transcode_enabled = enabled;
        self.update_chain();
    }

    /// Returns the current profile selection.
    pub fn profile(&self) -> &ProfileSelection {
        &self.profile
    }

    /// Updates `ui.profileSelect` and triggers `update_chain()`.
    pub fn set_profile(&mut self, profile: ProfileSelection) {
        self.profile = profile;
        self.update_chain();
    }

    /// Returns the current text in `ui.mrlEdit`.
    pub fn mrl_edit(&self) -> &str {
        &self.mrl_edit
    }

    /// Allows manual editing of `ui.mrlEdit`, matching the tooltip note that users may edit it manually.
    pub fn set_mrl_edit(&mut self, text: impl Into<String>) {
        self.mrl_edit = text.into();
    }

    /// Returns the stored `chain` string (`SoutDialog::getChain()`).
    pub fn get_chain(&self) -> &str {
        &self.chain
    }

    /// Returns the recorded wizard completion result from `done()`, if called.
    pub const fn dialog_result(&self) -> Option<WizardResult> {
        self.dialog_result
    }

    /// Rebuilds the stream output chain and updates `mrl_edit` and `chain`,
    /// mirroring `SoutDialog::updateChain()`.
    pub fn update_chain(&mut self) {
        let qs_mux = &self.profile.mux;

        let mut smrl = SoutChain::new(SOUT_CHAIN_HEADER);
        if !self.profile.transcode.is_empty() && self.transcode_enabled {
            smrl.begin(self.profile.transcode.clone());
            smrl.end();
        }

        let tab_count = self.tab_count();
        let multi = tab_count >= 3 || (tab_count == 2 && self.local_output);

        if multi {
            smrl.begin("duplicate");
        }

        for tab in &self.tabs {
            let temp_mrl = tab.dest.get_mrl(qs_mux);
            if temp_mrl.is_empty() {
                continue;
            }
            if multi {
                smrl.option("dst", temp_mrl, true);
            } else {
                smrl.begin(temp_mrl);
                smrl.end();
            }
        }

        if self.local_output {
            if multi {
                smrl.option("dst", "display", false);
            } else {
                smrl.begin("display");
                smrl.end();
            }
        }

        if multi {
            smrl.end();
        }

        let mut chain = smrl.to_sout_string();

        if self.sout_all {
            chain.push_str(SOUT_OPT_ALL);
        } else {
            chain.push_str(SOUT_OPT_NO_ALL);
        }

        chain.push_str(SOUT_OPT_KEEP);

        self.chain = chain.clone();
        self.mrl_edit = chain;
    }

    /// Finalizes the wizard dialog (`SoutDialog::done(int r)`), capturing the
    /// current text of `mrl_edit` (including any manual edits) into `chain`.
    pub fn done(&mut self, result: i32) -> &str {
        self.chain = self.mrl_edit.clone();
        self.dialog_result = Some(WizardResult::from_code(result));
        &self.chain
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dest_kind_mapping_and_constants() {
        assert_eq!(SoutDialog::dest_box_items().len(), 10);
        assert_eq!(DestKind::from_index(0).unwrap(), DestKind::File);
        assert_eq!(DestKind::from_index(2).unwrap().tab_caption(), "WMSP");
        assert_eq!(DestKind::from_index(4).unwrap().forced_mux(), Some("ts"));
        assert_eq!(DestKind::from_index(5).unwrap().forced_mux(), Some("ts"));
        assert_eq!(DestKind::from_index(6).unwrap().forced_mux(), Some("ts"));
        assert_eq!(DestKind::from_index(7).unwrap().forced_mux(), None);
        assert_eq!(DestKind::from_index(9).unwrap().tab_caption(), "Icecast");
        assert!(matches!(
            DestKind::from_index(10),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn single_dest_transcode_and_flags() {
        let mut dlg = SoutDialog::new("file:///input.mkv");
        assert_eq!(dlg.window_title(), "Stream Output");
        assert_eq!(dlg.window_role(), "vlc-stream-output");
        assert_eq!(dlg.tab_count(), 1);
        assert_eq!(dlg.get_chain(), ":sout=# :no-sout-all :sout-keep");

        dlg.set_profile(ProfileSelection::new(
            "mp4",
            "transcode{vcodec=h264,vb=800,acodec=mp4a}",
        ));
        dlg.set_transcode_enabled(true);
        dlg.set_sout_all(true);

        let tab_idx = dlg.add_dest_box(Box::new(SimpleDest::with_mux_template(
            DestKind::File,
            "file{mux={mux},dst=/tmp/out.mp4,no-overwrite}",
        )));
        assert_eq!(tab_idx, 1);
        assert_eq!(dlg.tab_count(), 2);
        assert_eq!(dlg.tab_caption(1), Some("File"));
        assert_eq!(
            dlg.get_chain(),
            ":sout=#transcode{vcodec=h264,vb=800,acodec=mp4a}:file{mux=mp4,dst=/tmp/out.mp4,no-overwrite} :sout-all :sout-keep"
        );
    }

    #[test]
    fn multi_dest_duplicate_and_close_tab_semantics() {
        let mut dlg = SoutDialog::new("udp://@:1234");
        dlg.add_dest_box(Box::new(SimpleDest::with_mrl(
            DestKind::Http,
            "http{mux=ffmpeg{mux=flv},dst=:8080/}",
        )));
        // 1 dest + localOutput => duplicate
        dlg.set_local_output(true);
        assert_eq!(
            dlg.get_chain(),
            ":sout=#duplicate{dst=http{mux=ffmpeg{mux=flv},dst=:8080/},dst=display} :no-sout-all :sout-keep"
        );

        // Tab 0 cannot be closed
        assert!(!dlg.close_tab(0));
        assert_eq!(dlg.tab_count(), 2);

        // Add a second dest, turn off localOutput => still duplicate (tab_count == 3)
        dlg.set_local_output(false);
        dlg.add_dest_box(Box::new(SimpleDest::with_mrl(
            DestKind::Udp,
            "udp{dst=239.255.1.1:1234}",
        )));
        assert_eq!(dlg.tab_count(), 3);
        assert_eq!(
            dlg.get_chain(),
            ":sout=#duplicate{dst=http{mux=ffmpeg{mux=flv},dst=:8080/},dst=udp{dst=239.255.1.1:1234}} :no-sout-all :sout-keep"
        );

        // Close first destination tab (index 1) => reverts to single module
        assert!(dlg.close_tab(1));
        assert_eq!(dlg.tab_count(), 2);
        assert_eq!(
            dlg.get_chain(),
            ":sout=#udp{dst=239.255.1.1:1234} :no-sout-all :sout-keep"
        );
    }

    #[test]
    fn done_captures_manual_mrl_edit_and_local_only() {
        let mut dlg = SoutDialog::new("screen://");
        dlg.set_local_output(true);
        assert_eq!(dlg.get_chain(), ":sout=#display :no-sout-all :sout-keep");

        dlg.set_mrl_edit(":sout=#display{delay=100} :sout-all :sout-keep");
        let captured = dlg.done(1);
        assert_eq!(captured, ":sout=#display{delay=100} :sout-all :sout-keep");
        assert_eq!(dlg.dialog_result(), Some(WizardResult::Accepted));
    }
}
