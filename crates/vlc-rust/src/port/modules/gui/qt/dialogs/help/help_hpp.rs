//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/help/help.hpp`.
//!
//! Original C++ header:
//! - File: `modules/gui/qt/dialogs/help/help.hpp` ("Help and About dialogs")
//! - Copyright (C) 2007 the VideoLAN team
//! - Author: Jean-Baptiste Kempf <jb (at) videolan.org>
//! - License: GPL-2.0-or-later (compatible with upstream VLC GPL-2.0-or-later /
//!   LGPL-2.1-or-later distribution terms).
//!
//! This module provides pure-Rust representations of `HelpDialog`,
//! `AboutDialog`, `UpdateModel` (including `UpdateModel::Status`, properties,
//! signals, and pimpl state), and `UpdateDialog`.

use std::fmt;

#[allow(unused_imports)]
use crate::prelude::*;

/// Handle/context mirroring `qt_intf_t *` passed to Qt dialog and model constructors.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QtIntfContext {
    pub instance_id: u64,
    pub app_name: String,
    pub version_string: String,
}

impl QtIntfContext {
    /// Creates a new Qt interface context handle.
    pub fn new(
        instance_id: u64,
        app_name: impl Into<String>,
        version_string: impl Into<String>,
    ) -> Self {
        Self {
            instance_id,
            app_name: app_name.into(),
            version_string: version_string.into(),
        }
    }
}

/// Event kinds handled by `AboutDialog::eventFilter`, `AboutDialog::showEvent`,
/// and `UpdateDialog::event`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum QtEventKind {
    Show,
    Hide,
    Close,
    MouseButtonPress,
    KeyPress,
    UpdateStateChanged,
    Custom(u32),
}

/// Lightweight event payload mirroring `QEvent` / `QShowEvent`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QtEvent {
    pub kind: QtEventKind,
    pub accepted: bool,
}

impl QtEvent {
    /// Creates a new unaccepted event of the given kind.
    pub const fn new(kind: QtEventKind) -> Self {
        Self {
            kind,
            accepted: false,
        }
    }

    /// Marks the event as accepted.
    pub fn accept(&mut self) {
        self.accepted = true;
    }

    /// Marks the event as ignored.
    pub fn ignore(&mut self) {
        self.accepted = false;
    }
}

/// Shared window visibility state mirroring `QVLCFrame` / `QVLCDialog`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FrameState {
    pub visible: bool,
}

impl FrameState {
    /// Toggles visibility (mirrors `QVLCFrame::toggleVisible()`).
    pub fn toggle_visible(&mut self) {
        self.visible = !self.visible;
    }

    /// Shows the frame/dialog.
    pub fn show(&mut self) {
        self.visible = true;
    }

    /// Hides the frame/dialog.
    pub fn hide(&mut self) {
        self.visible = false;
    }
}

/// Help dialog window (`HelpDialog : public QVLCFrame`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelpDialog {
    pub intf: QtIntfContext,
    pub frame: FrameState,
}

impl HelpDialog {
    /// Constructs a new `HelpDialog` (`HelpDialog(qt_intf_t *)`).
    pub fn new(intf: QtIntfContext) -> Self {
        Self {
            intf,
            frame: FrameState::default(),
        }
    }

    /// Returns whether the help dialog is currently visible.
    pub fn is_visible(&self) -> bool {
        self.frame.visible
    }

    /// Toggles dialog visibility.
    pub fn toggle_visible(&mut self) {
        self.frame.toggle_visible();
    }

    /// Closes the dialog by toggling visibility (`void close() override { toggleVisible(); }`).
    pub fn close(&mut self) {
        self.toggle_visible();
    }
}

/// Active information page inside `Ui::aboutWidget`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum AboutSection {
    #[default]
    Main,
    License,
    Authors,
    Credit,
}

/// Pure-Rust representation of `Ui::aboutWidget`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AboutWidgetUi {
    pub active_section: AboutSection,
    pub show_advanced_info: bool,
    pub last_target_filtered: Option<String>,
}

/// About dialog window (`AboutDialog : public QVLCDialog`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AboutDialog {
    pub intf: QtIntfContext,
    pub frame: FrameState,
    b_advanced: bool,
    ui: AboutWidgetUi,
}

impl AboutDialog {
    /// Constructs a new `AboutDialog` (`AboutDialog(qt_intf_t *)`).
    pub fn new(intf: QtIntfContext) -> Self {
        Self {
            intf,
            frame: FrameState::default(),
            b_advanced: false,
            ui: AboutWidgetUi::default(),
        }
    }

    /// Returns whether advanced information is enabled (`b_advanced`).
    pub fn is_advanced(&self) -> bool {
        self.b_advanced
    }

    /// Sets the `b_advanced` flag and synchronizes the UI state.
    pub fn set_advanced(&mut self, advanced: bool) {
        self.b_advanced = advanced;
        self.ui.show_advanced_info = advanced;
    }

    /// Returns a read-only view of the `Ui::aboutWidget` state.
    pub fn ui(&self) -> &AboutWidgetUi {
        &self.ui
    }

    /// Handles filtered child object events (`bool eventFilter(QObject *obj, QEvent *event) override`).
    ///
    /// Toggles `b_advanced` on mouse/key interaction when targeting the Easter-egg/info widget
    /// and accepts the event.
    pub fn event_filter(&mut self, obj_name: &str, event: &mut QtEvent) -> bool {
        self.ui.last_target_filtered = Some(obj_name.to_owned());
        match event.kind {
            QtEventKind::MouseButtonPress | QtEventKind::KeyPress => {
                let next = !self.b_advanced;
                self.set_advanced(next);
                event.accept();
                true
            }
            _ => false,
        }
    }

    /// Handles dialog show events (`void showEvent(QShowEvent *) override`).
    pub fn show_event(&mut self, event: &mut QtEvent) {
        if event.kind == QtEventKind::Show {
            self.frame.show();
            self.ui.active_section = AboutSection::Main;
            event.accept();
        }
    }

    /// Slot `showLicense()`: switches the about widget to the License view.
    pub fn show_license(&mut self) {
        self.ui.active_section = AboutSection::License;
    }

    /// Slot `showAuthors()`: switches the about widget to the Authors view.
    pub fn show_authors(&mut self) {
        self.ui.active_section = AboutSection::Authors;
    }

    /// Slot `showCredit()`: switches the about widget to the Credits view.
    pub fn show_credit(&mut self) {
        self.ui.active_section = AboutSection::Credit;
    }
}

/// Update check/download status (`UpdateModel::Status`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
#[repr(i32)]
pub enum UpdateStatus {
    #[default]
    Unchecked = 0,
    Checking = 1,
    UpToDate = 2,
    NeedUpdate = 3,
    CheckFailed = 4,
    Downloading = 5,
}

impl UpdateStatus {
    /// Returns a human-readable identifier matching the C++ enumerator name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unchecked => "Unchecked",
            Self::Checking => "Checking",
            Self::UpToDate => "UpToDate",
            Self::NeedUpdate => "NeedUpdate",
            Self::CheckFailed => "CheckFailed",
            Self::Downloading => "Downloading",
        }
    }

    /// Converts a raw integer discriminant into an `UpdateStatus`, if valid.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Unchecked),
            1 => Some(Self::Checking),
            2 => Some(Self::UpToDate),
            3 => Some(Self::NeedUpdate),
            4 => Some(Self::CheckFailed),
            5 => Some(Self::Downloading),
            _ => None,
        }
    }

    /// Converts this status to its integer discriminant.
    pub const fn to_i32(self) -> i32 {
        self as i32
    }
}

impl fmt::Display for UpdateStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Parsed update version components (`major`, `minor`, `revision`, `extra`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct UpdateVersion {
    pub major: i32,
    pub minor: i32,
    pub revision: i32,
    pub extra: i32,
}

impl UpdateVersion {
    /// Constructs a new `UpdateVersion`.
    pub const fn new(major: i32, minor: i32, revision: i32, extra: i32) -> Self {
        Self {
            major,
            minor,
            revision,
            extra,
        }
    }
}

/// Signals emitted by `UpdateModel`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum UpdateSignal {
    UpdateStatusChanged,
    ProgressChanged,
    ExplicitCheckChanged,
    UpdateStatusOnAcknowledgmentChanged(UpdateStatus),
}

/// Private pimpl state for `UpdateModel` (mirrors `UpdateModelPrivate` behind `d_ptr`).
#[derive(Debug, Clone, PartialEq)]
pub struct UpdateModelPrivate {
    pub intf: QtIntfContext,
    pub status: UpdateStatus,
    pub status_on_acknowledgment: UpdateStatus,
    pub version: UpdateVersion,
    pub description: String,
    pub url: String,
    pub progress: f64,
    pub explicit_check: bool,
    pub download_dest_dir: Option<String>,
    pub last_check_tick: VlcTick,
    pub signals: Vec<UpdateSignal>,
}

impl UpdateModelPrivate {
    fn new(intf: QtIntfContext) -> Self {
        Self {
            intf,
            status: UpdateStatus::Unchecked,
            status_on_acknowledgment: UpdateStatus::Unchecked,
            version: UpdateVersion::default(),
            description: String::new(),
            url: String::new(),
            progress: 0.0,
            explicit_check: false,
            download_dest_dir: None,
            last_check_tick: VLC_TICK_INVALID,
            signals: Vec::new(),
        }
    }

    fn emit(&mut self, signal: UpdateSignal) {
        self.signals.push(signal);
    }
}

/// QML-exposed update checker/downloader model (`UpdateModel : public QObject`).
#[derive(Debug, Clone, PartialEq)]
pub struct UpdateModel {
    d_ptr: Box<UpdateModelPrivate>,
}

impl UpdateModel {
    /// Constructs a new `UpdateModel` (`explicit UpdateModel(qt_intf_t *p_intf)`).
    pub fn new(intf: QtIntfContext) -> Self {
        Self {
            d_ptr: Box::new(UpdateModelPrivate::new(intf)),
        }
    }

    /// Factory method mirroring `static UpdateModel* create(QQmlEngine*, QJSEngine*)`.
    pub fn create(intf: QtIntfContext) -> Self {
        Self::new(intf)
    }

    /// Initiates an update check (`Q_INVOKABLE void checkUpdate(bool explicitCheck = false)`).
    pub fn check_update(&mut self, explicit_check: bool) {
        if self.d_ptr.explicit_check != explicit_check {
            self.d_ptr.explicit_check = explicit_check;
            self.d_ptr.emit(UpdateSignal::ExplicitCheckChanged);
        }
        if self.d_ptr.status != UpdateStatus::Checking {
            self.d_ptr.status = UpdateStatus::Checking;
            self.d_ptr.emit(UpdateSignal::UpdateStatusChanged);
        }
    }

    /// Transitions the model from checking to a resolved update check result.
    ///
    /// Helper for deterministic state-machine driving without external network I/O.
    pub fn apply_check_result(
        &mut self,
        status: UpdateStatus,
        version: UpdateVersion,
        description: impl Into<String>,
        url: impl Into<String>,
        checked_at: VlcTick,
    ) -> VlcResult<()> {
        match status {
            UpdateStatus::UpToDate | UpdateStatus::NeedUpdate | UpdateStatus::CheckFailed => {
                self.d_ptr.status = status;
                self.d_ptr.version = version;
                self.d_ptr.description = description.into();
                self.d_ptr.url = url.into();
                self.d_ptr.last_check_tick = checked_at;
                self.d_ptr.emit(UpdateSignal::UpdateStatusChanged);
                Ok(())
            }
            _ => Err(VlcError::InvalidArg(format!(
                "invalid check result status: {status}"
            ))),
        }
    }

    /// Starts downloading an available update into `destDir`
    /// (`Q_INVOKABLE bool download(QString destDir)`).
    pub fn download_to(&mut self, dest_dir: impl Into<String>) -> bool {
        let dest_dir = dest_dir.into();
        if self.d_ptr.status != UpdateStatus::NeedUpdate || self.d_ptr.url.is_empty() {
            return false;
        }
        self.d_ptr.download_dest_dir = if dest_dir.is_empty() {
            None
        } else {
            Some(dest_dir)
        };
        self.d_ptr.progress = 0.0;
        self.d_ptr.status = UpdateStatus::Downloading;
        self.d_ptr.emit(UpdateSignal::ProgressChanged);
        self.d_ptr.emit(UpdateSignal::UpdateStatusChanged);
        true
    }

    /// Starts downloading an available update using the default destination
    /// (`Q_INVOKABLE bool download()`).
    pub fn download(&mut self) -> bool {
        self.download_to("")
    }

    /// Updates download progress in `[0.0, 1.0]` and emits `progressChanged()`.
    pub fn set_progress(&mut self, progress: f64) -> VlcResult<()> {
        if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
            return Err(VlcError::InvalidArg(format!(
                "progress must be finite and in [0.0, 1.0], got {progress}"
            )));
        }
        self.d_ptr.progress = progress;
        self.d_ptr.emit(UpdateSignal::ProgressChanged);
        Ok(())
    }

    /// Resets update status and version metadata (`Q_INVOKABLE void resetStatus()`).
    pub fn reset_status(&mut self) {
        self.d_ptr.status = UpdateStatus::Unchecked;
        self.d_ptr.version = UpdateVersion::default();
        self.d_ptr.description.clear();
        self.d_ptr.url.clear();
        self.d_ptr.progress = 0.0;
        self.d_ptr.download_dest_dir = None;
        self.d_ptr.last_check_tick = VLC_TICK_INVALID;
        self.d_ptr.emit(UpdateSignal::ProgressChanged);
        self.d_ptr.emit(UpdateSignal::UpdateStatusChanged);
    }

    /// Returns the current update status (`Status updateStatus() const`).
    pub fn update_status(&self) -> UpdateStatus {
        self.d_ptr.status
    }

    /// Returns the major version component (`int getMajor() const`).
    pub fn get_major(&self) -> i32 {
        self.d_ptr.version.major
    }

    /// Returns the minor version component (`int getMinor() const`).
    pub fn get_minor(&self) -> i32 {
        self.d_ptr.version.minor
    }

    /// Returns the revision version component (`int getRevision() const`).
    pub fn get_revision(&self) -> i32 {
        self.d_ptr.version.revision
    }

    /// Returns the extra version component (`int getExtra() const`).
    pub fn get_extra(&self) -> i32 {
        self.d_ptr.version.extra
    }

    /// Returns the release description (`QString getDescription() const`).
    pub fn get_description(&self) -> &str {
        &self.d_ptr.description
    }

    /// Returns the update download URL (`QString getUrl() const`).
    pub fn get_url(&self) -> &str {
        &self.d_ptr.url
    }

    /// Returns the current download progress (`double getProgress() const`).
    pub fn get_progress(&self) -> f64 {
        self.d_ptr.progress
    }

    /// Returns whether the check was explicitly requested (`bool explicitCheck() const`).
    pub fn explicit_check(&self) -> bool {
        self.d_ptr.explicit_check
    }

    /// Resets `explicitCheck` to `false` (`void resetExplicitCheck()`).
    pub fn reset_explicit_check(&mut self) {
        if self.d_ptr.explicit_check {
            self.d_ptr.explicit_check = false;
            self.d_ptr.emit(UpdateSignal::ExplicitCheckChanged);
        }
    }

    /// Returns the status recorded on acknowledgment (`Status updateStatusOnAcknowledgment() const`).
    pub fn update_status_on_acknowledgment(&self) -> UpdateStatus {
        self.d_ptr.status_on_acknowledgment
    }

    /// Sets `updateStatusOnAcknowledgment` and emits `updateStatusOnAcknowledgmentChanged`.
    pub fn set_update_status_on_acknowledgment(&mut self, status: UpdateStatus) {
        if self.d_ptr.status_on_acknowledgment != status {
            self.d_ptr.status_on_acknowledgment = status;
            self.d_ptr
                .emit(UpdateSignal::UpdateStatusOnAcknowledgmentChanged(status));
        }
    }

    /// Mirrors `_setExplicitCheck(bool)`: QML engine workaround method that must not be called.
    pub fn try_set_explicit_check_workaround(&self, _explicit_check: bool) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "_setExplicitCheck is a QML reset workaround and must not be called".to_owned(),
        ))
    }

    /// Returns the configured download destination directory, if any.
    pub fn download_dest_dir(&self) -> Option<&str> {
        self.d_ptr.download_dest_dir.as_deref()
    }

    /// Returns the timestamp (`VlcTick`) of the last completed update check.
    pub fn last_check_tick(&self) -> VlcTick {
        self.d_ptr.last_check_tick
    }

    /// Returns all signals recorded so far.
    pub fn signals(&self) -> &[UpdateSignal] {
        &self.d_ptr.signals
    }

    /// Drains and returns all recorded signals.
    pub fn take_signals(&mut self) -> Vec<UpdateSignal> {
        std::mem::take(&mut self.d_ptr.signals)
    }
}

/// Pure-Rust representation of `Ui::updateWidget`.
#[derive(Debug, Clone, PartialEq)]
pub struct UpdateWidgetUi {
    pub status_message: String,
    pub action_label: String,
    pub action_enabled: bool,
    pub progress_percent: u8,
}

impl Default for UpdateWidgetUi {
    fn default() -> Self {
        Self {
            status_message: String::from("Unchecked"),
            action_label: String::from("Check for Updates"),
            action_enabled: true,
            progress_percent: 0,
        }
    }
}

/// Update dialog window (`UpdateDialog : public QVLCFrame`, guarded by `#if defined(UPDATE_CHECK)`).
#[derive(Debug, Clone, PartialEq)]
pub struct UpdateDialog {
    pub intf: QtIntfContext,
    pub frame: FrameState,
    ui: UpdateWidgetUi,
    m_model: Option<UpdateModel>,
}

impl UpdateDialog {
    /// Constructs a new `UpdateDialog` with a default `UpdateModel` (`UpdateDialog(qt_intf_t *)`).
    pub fn new(intf: QtIntfContext) -> Self {
        let model = UpdateModel::new(intf.clone());
        Self::with_model(intf, model)
    }

    /// Constructs an `UpdateDialog` bound to an existing `UpdateModel`.
    pub fn with_model(intf: QtIntfContext, model: UpdateModel) -> Self {
        let mut dialog = Self {
            intf,
            frame: FrameState::default(),
            ui: UpdateWidgetUi::default(),
            m_model: Some(model),
        };
        dialog.update_ui();
        dialog
    }

    /// Returns a read-only reference to the bound `UpdateModel`, if present.
    pub fn model(&self) -> Option<&UpdateModel> {
        self.m_model.as_ref()
    }

    /// Returns a mutable reference to the bound `UpdateModel`, if present.
    pub fn model_mut(&mut self) -> Option<&mut UpdateModel> {
        self.m_model.as_mut()
    }

    /// Returns a read-only reference to `Ui::updateWidget`.
    pub fn ui(&self) -> &UpdateWidgetUi {
        &self.ui
    }

    /// Handles Qt events (`bool event(QEvent *event) override`).
    pub fn event(&mut self, event: &mut QtEvent) -> bool {
        match event.kind {
            QtEventKind::Show | QtEventKind::UpdateStateChanged => {
                if event.kind == QtEventKind::Show {
                    self.frame.show();
                }
                self.update_ui();
                event.accept();
                true
            }
            QtEventKind::Close => {
                self.close();
                event.accept();
                true
            }
            _ => false,
        }
    }

    /// Slot `checkOrDownload()`: starts an update check or downloads an available update,
    /// then refreshes the UI.
    pub fn check_or_download(&mut self) -> bool {
        let acted = match self.m_model.as_mut() {
            Some(model) => match model.update_status() {
                UpdateStatus::Unchecked | UpdateStatus::UpToDate | UpdateStatus::CheckFailed => {
                    model.check_update(true);
                    true
                }
                UpdateStatus::NeedUpdate => model.download(),
                UpdateStatus::Checking | UpdateStatus::Downloading => false,
            },
            None => false,
        };
        self.update_ui();
        acted
    }

    /// Slot `updateUI()`: synchronizes `Ui::updateWidget` from `m_model`.
    pub fn update_ui(&mut self) {
        let Some(model) = self.m_model.as_ref() else {
            self.ui = UpdateWidgetUi {
                status_message: String::from("Update model unavailable"),
                action_label: String::from("Unavailable"),
                action_enabled: false,
                progress_percent: 0,
            };
            return;
        };

        let clamped_progress = model.get_progress().clamp(0.0, 1.0);
        self.ui.progress_percent = (clamped_progress * 100.0).round() as u8;

        match model.update_status() {
            UpdateStatus::Unchecked => {
                self.ui.status_message = String::from("Ready to check for updates");
                self.ui.action_label = String::from("Check for Updates");
                self.ui.action_enabled = true;
            }
            UpdateStatus::Checking => {
                self.ui.status_message = String::from("Checking for updates...");
                self.ui.action_label = String::from("Checking...");
                self.ui.action_enabled = false;
            }
            UpdateStatus::UpToDate => {
                self.ui.status_message = String::from("You have the latest version");
                self.ui.action_label = String::from("Recheck");
                self.ui.action_enabled = true;
            }
            UpdateStatus::NeedUpdate => {
                self.ui.status_message = format!(
                    "New version {}.{}.{}.{} available",
                    model.get_major(),
                    model.get_minor(),
                    model.get_revision(),
                    model.get_extra()
                );
                self.ui.action_label = String::from("Download");
                self.ui.action_enabled = true;
            }
            UpdateStatus::CheckFailed => {
                self.ui.status_message = String::from("Failed to check for updates");
                self.ui.action_label = String::from("Retry");
                self.ui.action_enabled = true;
            }
            UpdateStatus::Downloading => {
                self.ui.status_message =
                    format!("Downloading update ({}%)", self.ui.progress_percent);
                self.ui.action_label = String::from("Downloading...");
                self.ui.action_enabled = false;
            }
        }
    }

    /// Slot `close() override { toggleVisible(); }`.
    pub fn close(&mut self) {
        self.toggle_visible();
    }

    /// Toggles dialog visibility.
    pub fn toggle_visible(&mut self) {
        self.frame.toggle_visible();
    }

    /// Returns whether the update dialog is currently visible.
    pub fn is_visible(&self) -> bool {
        self.frame.visible
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_intf() -> QtIntfContext {
        QtIntfContext::new(1, "VLC", "4.0.0-dev")
    }

    #[test]
    fn help_dialog_close_toggles_visibility() {
        let mut dlg = HelpDialog::new(test_intf());
        assert!(!dlg.is_visible());

        dlg.close();
        assert!(dlg.is_visible());

        dlg.close();
        assert!(!dlg.is_visible());
    }

    #[test]
    fn about_dialog_sections_and_event_filter() {
        let mut dlg = AboutDialog::new(test_intf());
        assert!(!dlg.is_advanced());
        assert_eq!(dlg.ui().active_section, AboutSection::Main);

        dlg.show_license();
        assert_eq!(dlg.ui().active_section, AboutSection::License);
        dlg.show_authors();
        assert_eq!(dlg.ui().active_section, AboutSection::Authors);
        dlg.show_credit();
        assert_eq!(dlg.ui().active_section, AboutSection::Credit);

        let mut show_ev = QtEvent::new(QtEventKind::Show);
        dlg.show_event(&mut show_ev);
        assert!(show_ev.accepted);
        assert!(dlg.frame.visible);
        assert_eq!(dlg.ui().active_section, AboutSection::Main);

        let mut click_ev = QtEvent::new(QtEventKind::MouseButtonPress);
        assert!(dlg.event_filter("iconView", &mut click_ev));
        assert!(click_ev.accepted);
        assert!(dlg.is_advanced());
        assert!(dlg.ui().show_advanced_info);
    }

    #[test]
    fn update_status_discriminants_and_display() {
        let statuses = [
            UpdateStatus::Unchecked,
            UpdateStatus::Checking,
            UpdateStatus::UpToDate,
            UpdateStatus::NeedUpdate,
            UpdateStatus::CheckFailed,
            UpdateStatus::Downloading,
        ];
        for (idx, status) in statuses.iter().enumerate() {
            let i = idx as i32;
            assert_eq!(status.to_i32(), i);
            assert_eq!(UpdateStatus::from_i32(i), Some(*status));
            assert_eq!(status.to_string(), status.as_str());
        }
        assert_eq!(UpdateStatus::from_i32(99), None);
    }

    #[test]
    fn update_model_check_download_and_reset_flow() {
        let mut model = UpdateModel::create(test_intf());
        assert_eq!(model.update_status(), UpdateStatus::Unchecked);
        assert!(!model.explicit_check());
        assert!(!model.download());

        model.check_update(true);
        assert_eq!(model.update_status(), UpdateStatus::Checking);
        assert!(model.explicit_check());
        assert_eq!(
            model.take_signals(),
            vec![
                UpdateSignal::ExplicitCheckChanged,
                UpdateSignal::UpdateStatusChanged
            ]
        );

        model
            .apply_check_result(
                UpdateStatus::NeedUpdate,
                UpdateVersion::new(4, 1, 2, 0),
                "Bug fixes",
                "https://get.videolan.org/vlc/4.1.2/vlc.exe",
                vlc_tick_from_sec(42),
            )
            .expect("valid result transition");
        assert_eq!(model.get_major(), 4);
        assert_eq!(model.get_minor(), 1);
        assert_eq!(model.get_revision(), 2);
        assert_eq!(model.get_extra(), 0);
        assert_eq!(model.get_description(), "Bug fixes");
        assert_eq!(model.last_check_tick(), vlc_tick_from_sec(42));

        assert!(model.download_to("C:/Downloads"));
        assert_eq!(model.update_status(), UpdateStatus::Downloading);
        assert_eq!(model.download_dest_dir(), Some("C:/Downloads"));

        model.set_progress(0.5).expect("valid progress");
        assert!((model.get_progress() - 0.5).abs() < f64::EPSILON);

        model.set_update_status_on_acknowledgment(UpdateStatus::NeedUpdate);
        assert_eq!(
            model.update_status_on_acknowledgment(),
            UpdateStatus::NeedUpdate
        );

        model.reset_explicit_check();
        assert!(!model.explicit_check());
        model.reset_status();
        assert_eq!(model.update_status(), UpdateStatus::Unchecked);
        assert_eq!(model.get_url(), "");
        assert_eq!(model.last_check_tick(), VLC_TICK_INVALID);
        assert!(model.try_set_explicit_check_workaround(true).is_err());
    }

    #[test]
    fn update_dialog_check_or_download_and_ui_sync() {
        let mut dlg = UpdateDialog::new(test_intf());
        assert_eq!(dlg.ui().action_label, "Check for Updates");
        assert!(dlg.ui().action_enabled);

        assert!(dlg.check_or_download());
        assert_eq!(
            dlg.model().expect("model present").update_status(),
            UpdateStatus::Checking
        );
        assert!(!dlg.ui().action_enabled);
        assert_eq!(dlg.ui().action_label, "Checking...");

        dlg.model_mut()
            .expect("model present")
            .apply_check_result(
                UpdateStatus::NeedUpdate,
                UpdateVersion::new(4, 2, 0, 1),
                "New release",
                "https://get.videolan.org/vlc/4.2.0/vlc.tar.xz",
                VLC_TICK_0,
            )
            .expect("valid result");

        let mut ev = QtEvent::new(QtEventKind::UpdateStateChanged);
        assert!(dlg.event(&mut ev));
        assert!(ev.accepted);
        assert_eq!(dlg.ui().status_message, "New version 4.2.0.1 available");
        assert_eq!(dlg.ui().action_label, "Download");

        assert!(dlg.check_or_download());
        assert_eq!(
            dlg.model().expect("model present").update_status(),
            UpdateStatus::Downloading
        );
        assert!(!dlg.ui().action_enabled);

        let mut close_ev = QtEvent::new(QtEventKind::Close);
        assert!(dlg.event(&mut close_ev));
        assert!(dlg.is_visible());
    }
}
