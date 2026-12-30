//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/open/open_panels.hpp`.
//!
//! Copyright (C) 2006-2009 the VideoLAN team
//! Copyright (C) 2007 Société des arts technologiques
//! Copyright (C) 2007 Savoir-faire Linux
//!
//! Authors: Clément Stenac <zorglub@videolan.org>
//!          Jean-Baptiste Kempf <jb@videolan.org>
//!          Pierre-Luc Beaudoin <pierre-luc.beaudoin@savoirfairelinux.com>
//!
//! Licensed under the GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`), matching the upstream `open_panels.hpp` header.

#![allow(dead_code)]

use crate::prelude::*;
use std::collections::VecDeque;

/// Interactive context constant (`OpenPanel::CONTEXT_INTERACTIVE`).
pub const CONTEXT_INTERACTIVE: i32 = 0;

/// Batch context constant (`OpenPanel::CONTEXT_BATCH`).
pub const CONTEXT_BATCH: i32 = 1;

/// Capture device kind constants matching the anonymous C++ `enum` in `open_panels.hpp`.
pub const V4L2_DEVICE: u32 = 0;
pub const PVR_DEVICE: u32 = 1;
pub const DTV_DEVICE: u32 = 2;
pub const DSHOW_DEVICE: u32 = 3;
pub const SCREEN_DEVICE: u32 = 4;
pub const JACK_DEVICE: u32 = 5;

/// Typed capture device kind matching the anonymous enum in `open_panels.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(u32)]
pub enum CaptureDeviceKind {
    #[default]
    V4l2Device = V4L2_DEVICE,
    PvrDevice = PVR_DEVICE,
    DtvDevice = DTV_DEVICE,
    DshowDevice = DSHOW_DEVICE,
    ScreenDevice = SCREEN_DEVICE,
    JackDevice = JACK_DEVICE,
}

impl CaptureDeviceKind {
    /// Converts a raw enum index into a [`CaptureDeviceKind`].
    pub fn from_raw(value: u32) -> VlcResult<Self> {
        match value {
            V4L2_DEVICE => Ok(Self::V4l2Device),
            PVR_DEVICE => Ok(Self::PvrDevice),
            DTV_DEVICE => Ok(Self::DtvDevice),
            DSHOW_DEVICE => Ok(Self::DshowDevice),
            SCREEN_DEVICE => Ok(Self::ScreenDevice),
            JACK_DEVICE => Ok(Self::JackDevice),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown capture device index: {value}"
            ))),
        }
    }
}

/// Spin-box configuration state corresponding to Qt `QSpinBox` settings
/// mutated by `setSpinBoxFreq`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SpinBoxFreqConfig {
    pub min: i32,
    pub max: i32,
    pub accelerated: bool,
    pub value: i32,
}

/// Applies the upstream `setSpinBoxFreq(spinbox)` macro semantics:
/// `spinbox->setRange(0, INT_MAX); spinbox->setAccelerated(true);`.
pub fn set_spin_box_freq(spinbox: &mut SpinBoxFreqConfig) {
    spinbox.min = 0;
    spinbox.max = i32::MAX;
    spinbox.accelerated = true;
    spinbox.value = spinbox.value.clamp(spinbox.min, spinbox.max);
}

/// Context mode for [`OpenPanel`] (`OpenPanel::context`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum OpenContext {
    #[default]
    Interactive = CONTEXT_INTERACTIVE,
    Batch = CONTEXT_BATCH,
}

impl OpenContext {
    /// Converts an integer context code into an [`OpenContext`].
    pub fn from_i32(c: i32) -> VlcResult<Self> {
        match c {
            CONTEXT_INTERACTIVE => Ok(Self::Interactive),
            CONTEXT_BATCH => Ok(Self::Batch),
            _ => Err(VlcError::InvalidArg(format!("invalid open context: {c}"))),
        }
    }
}

/// Signal payload emitted by `OpenPanel::mrlUpdated(const QStringList&, const QString&)`
/// and `OpenPanel::methodChanged(const QString&)`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum OpenPanelSignal {
    MrlUpdated {
        items: Vec<String>,
        options: String,
    },
    MethodChanged {
        method: String,
    },
}

/// Minimal event model used by `FileOpenPanel::eventFilter` and drag/drop handlers.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PanelEventKind {
    Hide,
    HideToParent,
    DragEnter,
    DragMove,
    DragLeave,
    Drop,
    Other,
}

/// Event wrapper tracking acceptance state (`QEvent::accept()`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PanelEvent {
    pub kind: PanelEventKind,
    pub urls: Vec<String>,
    pub accepted: bool,
}

impl PanelEvent {
    /// Creates a new unaccepted panel event.
    pub fn new(kind: PanelEventKind) -> Self {
        Self {
            kind,
            urls: Vec::new(),
            accepted: false,
        }
    }

    /// Creates a drag/drop event carrying candidate URLs.
    pub fn with_urls(kind: PanelEventKind, urls: Vec<String>) -> Self {
        Self {
            kind,
            urls,
            accepted: false,
        }
    }

    /// Marks the event as accepted (`event->accept()`).
    pub fn accept(&mut self) {
        self.accepted = true;
    }
}

/// Shared base state for all `OpenPanel` subclasses.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenPanelBase {
    pub context: i32,
    pub intf_name: String,
    pub last_mrls: Vec<String>,
    pub last_options: String,
    pub last_method: String,
    pub signals: VecDeque<OpenPanelSignal>,
}

impl Default for OpenPanelBase {
    fn default() -> Self {
        Self::new("qt")
    }
}

impl OpenPanelBase {
    /// Initializes an `OpenPanel` with `context = CONTEXT_INTERACTIVE`.
    pub fn new(intf_name: impl Into<String>) -> Self {
        Self {
            context: CONTEXT_INTERACTIVE,
            intf_name: intf_name.into(),
            last_mrls: Vec::new(),
            last_options: String::new(),
            last_method: String::new(),
            signals: VecDeque::new(),
        }
    }

    /// Emits `mrlUpdated(items, options)`.
    pub fn emit_mrl_updated(&mut self, items: Vec<String>, options: String) {
        self.last_mrls = items.clone();
        self.last_options = options.clone();
        self.signals
            .push_back(OpenPanelSignal::MrlUpdated { items, options });
    }

    /// Emits `methodChanged(method)`.
    pub fn emit_method_changed(&mut self, method: impl Into<String>) {
        let method = method.into();
        self.last_method = method.clone();
        self.signals
            .push_back(OpenPanelSignal::MethodChanged { method });
    }

    /// Drains all pending signals emitted by the panel.
    pub fn drain_signals(&mut self) -> Vec<OpenPanelSignal> {
        self.signals.drain(..).collect()
    }
}

/// Common interface corresponding to the C++ `OpenPanel` abstract base class.
pub trait OpenPanel {
    const CONTEXT_INTERACTIVE: i32 = CONTEXT_INTERACTIVE;
    const CONTEXT_BATCH: i32 = CONTEXT_BATCH;

    fn base(&self) -> &OpenPanelBase;
    fn base_mut(&mut self) -> &mut OpenPanelBase;

    /// Resets the panel inputs (`virtual void clear() = 0`).
    fn clear(&mut self);

    /// Invoked when the panel gains focus (`virtual void onFocus()`).
    fn on_focus(&mut self) {}

    /// Invoked when the dialog is accepted (`virtual void onAccept()`).
    fn on_accept(&mut self) {}

    /// Updates the panel context (`virtual void updateContext(int c)`).
    fn update_context(&mut self, c: i32) {
        self.base_mut().context = c;
    }

    /// Recomputes and emits MRL updates (`virtual void updateMRL() = 0`).
    fn update_mrl(&mut self);
}

/// Port of `FileOpenBox` (`QFileDialog` subclass with overridden `accept`/`reject`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FileOpenBox {
    pub caption: String,
    pub directory_url: String,
    pub filter: String,
    pub selected_files: Vec<String>,
    pub visible: bool,
}

impl FileOpenBox {
    /// Constructs a `FileOpenBox` and sets its initial directory URL.
    pub fn new(
        caption: impl Into<String>,
        directory: impl Into<String>,
        filter: impl Into<String>,
    ) -> Self {
        let mut box_ = Self {
            caption: caption.into(),
            directory_url: String::new(),
            filter: filter.into(),
            selected_files: Vec::new(),
            visible: false,
        };
        box_.set_directory_url(directory);
        box_
    }

    /// Sets the directory URL (`setDirectoryUrl(directory)`).
    pub fn set_directory_url(&mut self, directory: impl Into<String>) {
        self.directory_url = directory.into();
    }

    /// Overridden no-op `accept()` slot matching `FileOpenBox::accept(){}`.
    pub fn accept(&mut self) {}

    /// Overridden no-op `reject()` slot matching `FileOpenBox::reject(){}`.
    pub fn reject(&mut self) {}
}

/// UI state model for `Ui::OpenFile`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FileOpenUiState {
    pub file_list: Vec<String>,
    pub selected_index: Option<usize>,
    pub sub_input: String,
    pub sub_check_enabled: bool,
    pub remove_button_enabled: bool,
    pub play_button_enabled: bool,
}

/// Port of `FileOpenPanel`.
#[derive(Debug, Clone, PartialEq)]
pub struct FileOpenPanel {
    pub base: OpenPanelBase,
    pub ui: FileOpenUiState,
    pub url_list: Vec<String>,
    pub sub_url: String,
    pub dialog_box: Option<FileOpenBox>,
    pub old_panel_built: bool,
}

impl Default for FileOpenPanel {
    fn default() -> Self {
        Self::new("qt")
    }
}

impl FileOpenPanel {
    /// Creates a new `FileOpenPanel`.
    pub fn new(intf_name: impl Into<String>) -> Self {
        Self {
            base: OpenPanelBase::new(intf_name),
            ui: FileOpenUiState::default(),
            url_list: Vec::new(),
            sub_url: String::new(),
            dialog_box: None,
            old_panel_built: false,
        }
    }

    /// Builds the fallback/old file panel (`BuildOldPanel()`).
    pub fn build_old_panel(&mut self) {
        self.old_panel_built = true;
        if self.dialog_box.is_none() {
            self.dialog_box = Some(FileOpenBox::new("Open File", "", ""));
        }
    }

    /// Filters hide events identically to `FileOpenPanel::eventFilter`.
    pub fn event_filter(&mut self, event: &mut PanelEvent) -> bool {
        if matches!(
            event.kind,
            PanelEventKind::Hide | PanelEventKind::HideToParent
        ) {
            event.accept();
            return true;
        }
        false
    }

    /// Handles `dragEnterEvent`.
    pub fn drag_enter_event(&mut self, event: &mut PanelEvent) {
        if !event.urls.is_empty() {
            event.accept();
        }
    }

    /// Handles `dragMoveEvent`.
    pub fn drag_move_event(&mut self, event: &mut PanelEvent) {
        if !event.urls.is_empty() {
            event.accept();
        }
    }

    /// Handles `dragLeaveEvent`.
    pub fn drag_leave_event(&mut self, event: &mut PanelEvent) {
        event.accept();
    }

    /// Handles `dropEvent`, appending dropped URLs and updating MRLs.
    pub fn drop_event(&mut self, event: &mut PanelEvent) {
        if event.urls.is_empty() {
            return;
        }
        event.accept();
        for url in &event.urls {
            if !url.is_empty() {
                self.url_list.push(url.clone());
                self.ui.file_list.push(url.clone());
            }
        }
        self.update_buttons();
        self.update_mrl();
    }

    /// Adds a subtitle file URL (`browseFileSub()`).
    pub fn browse_file_sub(&mut self, sub: impl Into<String>) {
        let sub = sub.into();
        self.sub_url = sub.clone();
        self.ui.sub_input = sub;
        self.ui.sub_check_enabled = !self.sub_url.is_empty();
        self.update_mrl();
    }

    /// Adds media file URLs (`browseFile()`).
    pub fn browse_file(&mut self, files: impl IntoIterator<Item = String>) {
        for f in files {
            if !f.is_empty() {
                self.url_list.push(f.clone());
                self.ui.file_list.push(f);
            }
        }
        self.update_buttons();
        self.update_mrl();
    }

    /// Removes the currently selected file (`removeFile()`).
    pub fn remove_file(&mut self) {
        if let Some(idx) = self.ui.selected_index {
            if idx < self.url_list.len() {
                self.url_list.remove(idx);
                self.ui.file_list.remove(idx);
                self.ui.selected_index = if self.url_list.is_empty() {
                    None
                } else {
                    Some(idx.min(self.url_list.len() - 1))
                };
            }
        }
        self.update_buttons();
        self.update_mrl();
    }

    /// Updates button enablement (`updateButtons()`).
    pub fn update_buttons(&mut self) {
        let has_files = !self.url_list.is_empty();
        self.ui.play_button_enabled = has_files;
        self.ui.remove_button_enabled =
            has_files && self.ui.selected_index.is_some_and(|i| i < self.url_list.len());
    }

    /// Virtual `accept()` method on `FileOpenPanel`.
    pub fn accept(&mut self) {
        if let Some(dialog) = &mut self.dialog_box {
            let selected = std::mem::take(&mut dialog.selected_files);
            if !selected.is_empty() {
                self.browse_file(selected);
            }
        }
        self.update_mrl();
    }
}

impl OpenPanel for FileOpenPanel {
    fn base(&self) -> &OpenPanelBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut OpenPanelBase {
        &mut self.base
    }

    fn clear(&mut self) {
        self.url_list.clear();
        self.sub_url.clear();
        self.ui = FileOpenUiState::default();
        self.base.emit_mrl_updated(Vec::new(), String::new());
    }

    fn update_mrl(&mut self) {
        let mut options = String::new();
        if self.ui.sub_check_enabled && !self.sub_url.is_empty() {
            options = format!(" :sub-file={}", self.sub_url);
        }
        let items = self.url_list.clone();
        self.base.emit_mrl_updated(items, options);
    }
}

/// UI state model for `Ui::OpenNetwork`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NetOpenUiState {
    pub url_edit: String,
    pub recent_urls: Vec<String>,
    pub mrl_edit: String,
}

/// Port of `NetOpenPanel`.
#[derive(Debug, Clone, PartialEq)]
pub struct NetOpenPanel {
    pub base: OpenPanelBase,
    pub ui: NetOpenUiState,
    pub b_recent_list: bool,
}

impl Default for NetOpenPanel {
    fn default() -> Self {
        Self::new("qt")
    }
}

impl NetOpenPanel {
    /// Creates a new `NetOpenPanel`.
    pub fn new(intf_name: impl Into<String>) -> Self {
        Self {
            base: OpenPanelBase::new(intf_name),
            ui: NetOpenUiState::default(),
            b_recent_list: false,
        }
    }

    /// Sets the active network URL and updates MRL.
    pub fn set_url(&mut self, url: impl Into<String>) {
        self.ui.url_edit = url.into();
        self.update_mrl();
    }

    /// Clears the recent network URL history (`clearHistory()`).
    pub fn clear_history(&mut self) {
        self.ui.recent_urls.clear();
        self.b_recent_list = false;
    }
}

impl OpenPanel for NetOpenPanel {
    fn base(&self) -> &OpenPanelBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut OpenPanelBase {
        &mut self.base
    }

    fn clear(&mut self) {
        self.ui.url_edit.clear();
        self.ui.mrl_edit.clear();
        self.base.emit_mrl_updated(Vec::new(), String::new());
    }

    fn on_focus(&mut self) {
        self.update_mrl();
    }

    fn on_accept(&mut self) {
        let trimmed = self.ui.url_edit.trim().to_string();
        if !trimmed.is_empty() && !self.ui.recent_urls.contains(&trimmed) {
            self.ui.recent_urls.insert(0, trimmed);
            self.b_recent_list = true;
        }
        self.update_mrl();
    }

    fn update_mrl(&mut self) {
        let url = self.ui.url_edit.trim().to_string();
        self.ui.mrl_edit = url.clone();
        let items = if url.is_empty() {
            Vec::new()
        } else {
            vec![url]
        };
        self.base.emit_mrl_updated(items, String::new());
    }
}

/// Disc medium type (`DiscOpenPanel::DiscType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DiscType {
    #[default]
    None,
    Dvd,
    Vcd,
    Cdda,
    Brd,
    Dvda,
}

impl DiscType {
    /// Returns the VLC scheme prefix for this disc type.
    pub const fn scheme(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Dvd => "dvd://",
            Self::Vcd => "vcd://",
            Self::Cdda => "cdda://",
            Self::Brd => "bluray://",
            Self::Dvda => "dvda://",
        }
    }
}

/// UI state model for `Ui::OpenDisk`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscOpenUiState {
    pub device_path: String,
    pub title: i32,
    pub chapter: i32,
    pub audio_track: i32,
    pub sub_track: i32,
    pub dvd_menus: bool,
    pub eject_enabled: bool,
}

impl Default for DiscOpenUiState {
    fn default() -> Self {
        Self {
            device_path: String::new(),
            title: 0,
            chapter: 0,
            audio_track: -1,
            sub_track: -1,
            dvd_menus: true,
            eject_enabled: false,
        }
    }
}

/// Port of `DiscOpenPanel`.
#[derive(Debug, Clone, PartialEq)]
pub struct DiscOpenPanel {
    pub base: OpenPanelBase,
    pub ui: DiscOpenUiState,
    pub dvd_disc_path: String,
    pub vcd_disc_path: String,
    pub cdda_disc_path: String,
    pub disc_type: DiscType,
}

impl Default for DiscOpenPanel {
    fn default() -> Self {
        Self::new("qt")
    }
}

impl DiscOpenPanel {
    /// Creates a new `DiscOpenPanel`.
    pub fn new(intf_name: impl Into<String>) -> Self {
        Self {
            base: OpenPanelBase::new(intf_name),
            ui: DiscOpenUiState::default(),
            dvd_disc_path: String::new(),
            vcd_disc_path: String::new(),
            cdda_disc_path: String::new(),
            disc_type: DiscType::None,
        }
    }

    /// Selects a disc type and updates buttons/MRL.
    pub fn set_disc_type(&mut self, disc_type: DiscType) {
        self.disc_type = disc_type;
        if self.ui.device_path.is_empty() {
            self.ui.device_path = match disc_type {
                DiscType::Dvd | DiscType::Brd | DiscType::Dvda => self.dvd_disc_path.clone(),
                DiscType::Vcd => self.vcd_disc_path.clone(),
                DiscType::Cdda => self.cdda_disc_path.clone(),
                DiscType::None => String::new(),
            };
        }
        self.update_buttons();
        self.update_mrl();
    }

    /// Sets the selected disc device (`browseDevice()`).
    pub fn browse_device(&mut self, device: impl Into<String>) {
        self.ui.device_path = device.into();
        self.update_buttons();
        self.update_mrl();
    }

    /// Updates disc control enablement (`updateButtons()`).
    pub fn update_buttons(&mut self) {
        self.ui.eject_enabled =
            self.disc_type != DiscType::None && !self.ui.device_path.trim().is_empty();
    }

    /// Requests disc ejection (`eject()`).
    pub fn eject(&mut self) -> VlcResult<()> {
        if self.ui.device_path.trim().is_empty() {
            return Err(VlcError::InvalidArg("no disc device selected".to_string()));
        }
        Ok(())
    }

    /// Virtual `accept()` method on `DiscOpenPanel`.
    pub fn accept(&mut self) {
        self.update_mrl();
    }
}

impl OpenPanel for DiscOpenPanel {
    fn base(&self) -> &OpenPanelBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut OpenPanelBase {
        &mut self.base
    }

    fn clear(&mut self) {
        self.ui = DiscOpenUiState::default();
        self.disc_type = DiscType::None;
        self.base.emit_mrl_updated(Vec::new(), String::new());
    }

    fn on_focus(&mut self) {
        self.update_buttons();
    }

    fn update_context(&mut self, c: i32) {
        self.base.context = c;
        self.update_buttons();
    }

    fn update_mrl(&mut self) {
        if self.disc_type == DiscType::None {
            self.base.emit_mrl_updated(Vec::new(), String::new());
            return;
        }
        let mut mrl = format!("{}{}", self.disc_type.scheme(), self.ui.device_path.trim());
        if (self.disc_type == DiscType::Dvd || self.disc_type == DiscType::Brd)
            && self.ui.title > 0
        {
            mrl.push_str(&format!("#{}", self.ui.title));
            if self.ui.chapter > 0 {
                mrl.push_str(&format!(":{}", self.ui.chapter));
            }
        }
        let mut options = String::new();
        if self.disc_type == DiscType::Dvd && !self.ui.dvd_menus {
            options.push_str(" :no-dvdnav-menu");
        }
        if self.ui.audio_track >= 0 {
            options.push_str(&format!(" :audio-track={}", self.ui.audio_track));
        }
        if self.ui.sub_track >= 0 {
            options.push_str(&format!(" :sub-track={}", self.ui.sub_track));
        }
        self.base.emit_mrl_updated(vec![mrl], options);
    }
}

/// Digital TV modulation/standard radio selection (`dvbc`, `dvbs`, `dvbs2`, `dvbt`, `dvbt2`, `atsc`, `cqam`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DtvStandard {
    Dvbc,
    Dvbs,
    Dvbs2,
    #[default]
    Dvbt,
    Dvbt2,
    Atsc,
    Cqam,
}

impl DtvStandard {
    /// Returns the VLC access scheme for this DTV standard.
    pub const fn scheme(self) -> &'static str {
        match self {
            Self::Dvbc => "dvb-c://",
            Self::Dvbs => "dvb-s://",
            Self::Dvbs2 => "dvb-s2://",
            Self::Dvbt => "dvb-t://",
            Self::Dvbt2 => "dvb-t2://",
            Self::Atsc => "atsc://",
            Self::Cqam => "cqam://",
        }
    }
}

/// UI state model for `Ui::OpenCapture`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureOpenUiState {
    pub device_kind: CaptureDeviceKind,
    pub play_button_enabled: bool,
    pub adv_button_enabled: bool,
}

impl Default for CaptureOpenUiState {
    fn default() -> Self {
        Self {
            device_kind: CaptureDeviceKind::V4l2Device,
            play_button_enabled: true,
            adv_button_enabled: true,
        }
    }
}

/// Port of `CaptureOpenPanel` including portable representation of Windows DShow
/// and Unix V4L2/PVR/JACK controls plus DTV and screen capture controls.
#[derive(Debug, Clone, PartialEq)]
pub struct CaptureOpenPanel {
    pub base: OpenPanelBase,
    pub ui: CaptureOpenUiState,
    pub is_initialized: bool,
    pub adv_mrl: String,
    pub config_list: Vec<String>,
    pub adv_open: bool,

    // Windows DirectShow controls (`#ifdef _WIN32`)
    pub vdev_dshow: String,
    pub adev_dshow: String,
    pub dshow_vsize: String,

    // Unix V4L2 / PVR / JACK controls (`#else`)
    pub pvr_freq: SpinBoxFreqConfig,
    pub v4l2_video_device: String,
    pub v4l2_audio_device: String,
    pub pvr_device: String,
    pub pvr_audio_device: String,
    pub v4l2_std: String,
    pub pvr_norm: String,
    pub jack_channels: i32,
    pub jack_pace: bool,
    pub jack_connect: bool,
    pub jack_ports_selected: String,

    // DTV / DVB / ATSC / CQAM controls
    pub dtv_standard: DtvStandard,
    pub dvb_band_label: String,
    pub dvb_srate_label: String,
    pub dvb_mod_label: String,
    pub dvb_qam: String,
    pub dvb_psk: String,
    pub dvb_band: String,
    pub dvb_card: i32,
    pub dvb_freq: SpinBoxFreqConfig,
    pub dvb_srate: SpinBoxFreqConfig,

    // Screen capture FPS
    pub screen_fps: f64,
}

impl Default for CaptureOpenPanel {
    fn default() -> Self {
        Self::new("qt")
    }
}

impl CaptureOpenPanel {
    /// Creates an uninitialized `CaptureOpenPanel`.
    pub fn new(intf_name: impl Into<String>) -> Self {
        Self {
            base: OpenPanelBase::new(intf_name),
            ui: CaptureOpenUiState::default(),
            is_initialized: false,
            adv_mrl: String::new(),
            config_list: Vec::new(),
            adv_open: false,
            vdev_dshow: String::new(),
            adev_dshow: String::new(),
            dshow_vsize: String::new(),
            pvr_freq: SpinBoxFreqConfig::default(),
            v4l2_video_device: String::new(),
            v4l2_audio_device: String::new(),
            pvr_device: String::new(),
            pvr_audio_device: String::new(),
            v4l2_std: String::new(),
            pvr_norm: String::new(),
            jack_channels: 2,
            jack_pace: false,
            jack_connect: false,
            jack_ports_selected: String::new(),
            dtv_standard: DtvStandard::Dvbt,
            dvb_band_label: String::from("Bandwidth"),
            dvb_srate_label: String::from("Symbol rate"),
            dvb_mod_label: String::from("Modulation"),
            dvb_qam: String::new(),
            dvb_psk: String::new(),
            dvb_band: String::new(),
            dvb_card: 0,
            dvb_freq: SpinBoxFreqConfig::default(),
            dvb_srate: SpinBoxFreqConfig::default(),
            screen_fps: 1.0,
        }
    }

    /// Initializes device widgets and frequency spin boxes (`initialize()`).
    pub fn initialize(&mut self) {
        if self.is_initialized {
            return;
        }
        set_spin_box_freq(&mut self.pvr_freq);
        set_spin_box_freq(&mut self.dvb_freq);
        set_spin_box_freq(&mut self.dvb_srate);
        self.is_initialized = true;
        self.update_buttons();
        self.update_mrl();
    }

    /// Switches active capture device kind and updates buttons/MRL.
    pub fn set_device_kind(&mut self, kind: CaptureDeviceKind) {
        self.ui.device_kind = kind;
        self.update_buttons();
        self.update_mrl();
    }

    /// Updates button state (`updateButtons()`).
    pub fn update_buttons(&mut self) {
        self.ui.adv_button_enabled = self.ui.device_kind != CaptureDeviceKind::ScreenDevice;
        self.ui.play_button_enabled = true;
    }

    /// Enables or disables the advanced capture options dialog (`enableAdvancedDialog(int)`).
    pub fn enable_advanced_dialog(&mut self, state: i32) {
        self.ui.adv_button_enabled = state != 0;
        if state == 0 {
            self.adv_open = false;
        }
    }

    /// Opens the advanced capture options dialog (`advancedDialog()`).
    pub fn advanced_dialog(&mut self) {
        if self.ui.adv_button_enabled {
            self.adv_open = true;
        }
    }
}

impl OpenPanel for CaptureOpenPanel {
    fn base(&self) -> &OpenPanelBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut OpenPanelBase {
        &mut self.base
    }

    fn clear(&mut self) {
        self.adv_mrl.clear();
        self.config_list.clear();
        self.adv_open = false;
        self.base.emit_mrl_updated(Vec::new(), String::new());
    }

    fn update_mrl(&mut self) {
        let mut options = self.adv_mrl.clone();
        let mrl = match self.ui.device_kind {
            CaptureDeviceKind::V4l2Device => {
                if self.v4l2_video_device.is_empty() {
                    "v4l2://".to_string()
                } else {
                    format!("v4l2://{}", self.v4l2_video_device)
                }
            }
            CaptureDeviceKind::PvrDevice => {
                if self.pvr_freq.value > 0 {
                    options.push_str(&format!(" :pvr-frequency={}", self.pvr_freq.value));
                }
                if self.pvr_device.is_empty() {
                    "pvr://".to_string()
                } else {
                    format!("pvr://{}", self.pvr_device)
                }
            }
            CaptureDeviceKind::DtvDevice => {
                if self.dvb_freq.value > 0 {
                    format!("{}frequency={}", self.dtv_standard.scheme(), self.dvb_freq.value)
                } else {
                    self.dtv_standard.scheme().to_string()
                }
            }
            CaptureDeviceKind::DshowDevice => {
                if !self.vdev_dshow.is_empty() {
                    options.push_str(&format!(" :dshow-vdev={}", self.vdev_dshow));
                }
                if !self.adev_dshow.is_empty() {
                    options.push_str(&format!(" :dshow-adev={}", self.adev_dshow));
                }
                "dshow://".to_string()
            }
            CaptureDeviceKind::ScreenDevice => {
                options.push_str(&format!(" :screen-fps={:.2}", self.screen_fps.max(0.01)));
                "screen://".to_string()
            }
            CaptureDeviceKind::JackDevice => {
                options.push_str(&format!(" :jack-input-channels={}", self.jack_channels));
                if self.jack_pace {
                    options.push_str(" :jack-input-use-vlc-pace");
                }
                if self.jack_connect {
                    options.push_str(" :jack-input-auto-connect");
                }
                if self.jack_ports_selected.is_empty() {
                    "jack://".to_string()
                } else {
                    format!("jack://{}", self.jack_ports_selected)
                }
            }
        };

        self.base.emit_mrl_updated(vec![mrl], options.trim().to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_spinbox_freq_and_device_enum() {
        let mut cfg = SpinBoxFreqConfig {
            min: -10,
            max: 100,
            accelerated: false,
            value: -5,
        };
        set_spin_box_freq(&mut cfg);
        assert_eq!(cfg.min, 0);
        assert_eq!(cfg.max, i32::MAX);
        assert!(cfg.accelerated);
        assert_eq!(cfg.value, 0);

        assert_eq!(
            CaptureDeviceKind::from_raw(JACK_DEVICE).unwrap(),
            CaptureDeviceKind::JackDevice
        );
        assert!(CaptureDeviceKind::from_raw(99).is_err());
    }

    #[test]
    fn test_file_open_panel_events_and_mrl() {
        let mut panel = FileOpenPanel::default();
        assert_eq!(
            panel.base().context,
            <FileOpenPanel as OpenPanel>::CONTEXT_INTERACTIVE
        );

        let mut hide_ev = PanelEvent::new(PanelEventKind::HideToParent);
        assert!(panel.event_filter(&mut hide_ev));
        assert!(hide_ev.accepted);

        let mut other_ev = PanelEvent::new(PanelEventKind::Other);
        assert!(!panel.event_filter(&mut other_ev));
        assert!(!other_ev.accepted);

        let mut drop_ev = PanelEvent::with_urls(
            PanelEventKind::Drop,
            vec!["file:///tmp/movie.mkv".to_string()],
        );
        panel.drop_event(&mut drop_ev);
        assert!(drop_ev.accepted);
        panel.browse_file_sub("file:///tmp/movie.srt");

        let signals = panel.base_mut().drain_signals();
        assert!(matches!(
            signals.last(),
            Some(OpenPanelSignal::MrlUpdated { items, options })
                if items.as_slice() == ["file:///tmp/movie.mkv"] && options.contains("movie.srt")
        ));
    }

    #[test]
    fn test_net_and_disc_open_panels() {
        let mut net = NetOpenPanel::default();
        net.set_url("  https://example.org/stream.m3u8  ");
        net.on_accept();
        assert!(net.b_recent_list);
        assert_eq!(net.ui.recent_urls, vec!["https://example.org/stream.m3u8"]);
        net.clear_history();
        assert!(!net.b_recent_list);

        let mut disc = DiscOpenPanel::default();
        disc.set_disc_type(DiscType::Dvd);
        disc.browse_device("/dev/sr0");
        disc.ui.title = 2;
        disc.ui.chapter = 3;
        disc.ui.dvd_menus = false;
        disc.update_mrl();
        assert_eq!(disc.base().last_mrls, vec!["dvd:///dev/sr0#2:3"]);
        assert!(disc.base().last_options.contains(":no-dvdnav-menu"));
    }

    #[test]
    fn test_capture_open_panel_initialize_and_mrl() {
        let mut cap = CaptureOpenPanel::default();
        cap.initialize();
        assert!(cap.is_initialized);
        assert_eq!(cap.dvb_freq.max, i32::MAX);
        assert!(cap.dvb_freq.accelerated);

        cap.set_device_kind(CaptureDeviceKind::DtvDevice);
        cap.dtv_standard = DtvStandard::Dvbs2;
        cap.dvb_freq.value = 11_720_000;
        cap.update_mrl();
        assert_eq!(cap.base().last_mrls, vec!["dvb-s2://frequency=11720000"]);

        cap.enable_advanced_dialog(0);
        cap.advanced_dialog();
        assert!(!cap.adv_open);
    }
}
