//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/VLCOpenWindowController.m`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/windows/VLCOpenWindowController.m` (and `.h` interface)
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (VideoLAN / VLC authors, 2002-2025)
//!
//! This module models the macOS Open Source window controller state machine,
//! MRL construction (File, Disc/Optical Media, Network/UDP/RTP, Capture/Screen/AV),
//! subtitle/timing/stream-output playback option assembly, and URI/path helpers
//! in 100% self-contained safe Rust.

#![allow(dead_code)]

use crate::prelude::*;

/// Tab identifier for the File input panel (`VLCOpenFileTabViewId`).
pub const VLC_OPEN_FILE_TAB_VIEW_ID: &str = "file";
/// Tab identifier for the Disc input panel (`VLCOpenDiscTabViewId`).
pub const VLC_OPEN_DISC_TAB_VIEW_ID: &str = "disc";
/// Tab identifier for the Network input panel (`VLCOpenNetworkTabViewId`).
pub const VLC_OPEN_NETWORK_TAB_VIEW_ID: &str = "network";
/// Tab identifier for the Capture input panel (`VLCOpenCaptureTabViewId`).
pub const VLC_OPEN_CAPTURE_TAB_VIEW_ID: &str = "capture";
/// Notification name posted when an open-panel text field is clicked (`VLCOpenTextFieldWasClicked`).
pub const VLC_OPEN_TEXT_FIELD_WAS_CLICKED: &str = "VLCOpenTextFieldWasClicked";

/// Height of the expanded MRL drawer in points.
pub const VLC_OPEN_MRL_EXPANDED_HEIGHT: f64 = 39.0;

/// Optical media identifier constants matching `NSString+Helpers.m`.
pub const K_VLC_MEDIA_AUDIO_CD: &str = "AudioCD";
pub const K_VLC_MEDIA_DVD: &str = "DVD";
pub const K_VLC_MEDIA_AUDIO_DVD: &str = "AudioDVD";
pub const K_VLC_MEDIA_VCD: &str = "VCD";
pub const K_VLC_MEDIA_SVCD: &str = "SVCD";
pub const K_VLC_MEDIA_BD: &str = "Blu-ray";
pub const K_VLC_MEDIA_VIDEO_TS_FOLDER: &str = "VIDEO_TS";
pub const K_VLC_MEDIA_BDMV_FOLDER: &str = "BDMV";
pub const K_VLC_MEDIA_UNKNOWN: &str = "Unknown";

/// Active tab in the Open Source window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum OpenTab {
    #[default]
    File,
    Disc,
    Network,
    Capture,
}

impl OpenTab {
    /// Returns the Cocoa `NSTabViewItem` identifier string.
    pub const fn as_id(self) -> &'static str {
        match self {
            Self::File => VLC_OPEN_FILE_TAB_VIEW_ID,
            Self::Disc => VLC_OPEN_DISC_TAB_VIEW_ID,
            Self::Network => VLC_OPEN_NETWORK_TAB_VIEW_ID,
            Self::Capture => VLC_OPEN_CAPTURE_TAB_VIEW_ID,
        }
    }

    /// Parses an `NSTabViewItem` identifier string.
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            VLC_OPEN_FILE_TAB_VIEW_ID => Some(Self::File),
            VLC_OPEN_DISC_TAB_VIEW_ID => Some(Self::Disc),
            VLC_OPEN_NETWORK_TAB_VIEW_ID => Some(Self::Network),
            VLC_OPEN_CAPTURE_TAB_VIEW_ID => Some(Self::Capture),
            _ => None,
        }
    }
}

/// Optical disc or special media folder classification (`kVLCMedia*`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub enum OpticalMediaType {
    AudioCd,
    Dvd,
    AudioDvd,
    Vcd,
    Svcd,
    BluRay,
    VideoTsFolder,
    BdmvFolder,
    #[default]
    Unknown,
    Custom(String),
}

impl OpticalMediaType {
    pub fn as_str(&self) -> &str {
        match self {
            Self::AudioCd => K_VLC_MEDIA_AUDIO_CD,
            Self::Dvd => K_VLC_MEDIA_DVD,
            Self::AudioDvd => K_VLC_MEDIA_AUDIO_DVD,
            Self::Vcd => K_VLC_MEDIA_VCD,
            Self::Svcd => K_VLC_MEDIA_SVCD,
            Self::BluRay => K_VLC_MEDIA_BD,
            Self::VideoTsFolder => K_VLC_MEDIA_VIDEO_TS_FOLDER,
            Self::BdmvFolder => K_VLC_MEDIA_BDMV_FOLDER,
            Self::Unknown => K_VLC_MEDIA_UNKNOWN,
            Self::Custom(s) => s.as_str(),
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            K_VLC_MEDIA_AUDIO_CD => Self::AudioCd,
            K_VLC_MEDIA_DVD => Self::Dvd,
            K_VLC_MEDIA_AUDIO_DVD => Self::AudioDvd,
            K_VLC_MEDIA_VCD => Self::Vcd,
            K_VLC_MEDIA_SVCD => Self::Svcd,
            K_VLC_MEDIA_BD => Self::BluRay,
            K_VLC_MEDIA_VIDEO_TS_FOLDER => Self::VideoTsFolder,
            K_VLC_MEDIA_BDMV_FOLDER => Self::BdmvFolder,
            K_VLC_MEDIA_UNKNOWN => Self::Unknown,
            other => Self::Custom(other.to_owned()),
        }
    }
}

/// Sub-view currently shown inside the Disc tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum OpticalMediaViewKind {
    #[default]
    NoDisc,
    AudioCd,
    Dvd,
    DvdWithoutMenus,
    Vcd,
    Bd,
}

/// Description of an optical volume or special media folder (`VLCOpenBlockDeviceDescription`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcOpenBlockDeviceDescription {
    pub path: String,
    pub device_path: String,
    pub media_type: OpticalMediaType,
    pub display_name: String,
    /// Number of audio tracks (already excluding `.TOC.plist` as in upstream).
    pub track_count: usize,
}

/// Display geometry and CoreGraphics display ID (`VLCOpenDisplayInformation`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VlcOpenDisplayInformation {
    pub display_id: u32,
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

impl VlcOpenDisplayInformation {
    pub fn popup_title(&self, index: usize) -> String {
        format!(
            "Screen {} ({}x{})",
            index + 1,
            self.width as i32,
            self.height as i32
        )
    }
}

/// AVFoundation / capture device entry.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CaptureDeviceInfo {
    pub unique_id: String,
    pub localized_name: String,
    pub is_video: bool,
    pub is_audio: bool,
    pub is_muxed: bool,
}

/// Capture tab sub-mode (`_captureModePopup`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CaptureMode {
    #[default]
    InputDevices,
    Screen,
}

/// Transport protocol in the UDP/RTP sheet (`_netUDPProtocolMatrix`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum NetProtocol {
    #[default]
    Udp = 0,
    Rtp = 1,
}

/// Addressing mode in the UDP/RTP sheet (`_netModeMatrix`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum NetMode {
    #[default]
    Unicast = 0,
    Multicast = 1,
    Other = 2,
}

/// Text fields tracked via `VLCOpenTextFieldWasClicked`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NetTextFieldKind {
    UdpPort,
    UdpMulticastAddress,
    UdpMulticastPort,
    Other,
}

/// Stepper tag in `openNetStepperChanged:`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NetStepperTag {
    UnicastPort = 0,
    MulticastPort = 1,
}

/// Actions emitted by the UDP/RTP sheet buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NetUdpPanelAction {
    OpenSheet,
    Cancel,
    Ok,
}

/// Events emitted by DVD menu / title / chapter controls (`dvdreadOptionChanged:`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DvdReadEvent {
    ToggleDisableMenus,
    EnableMenus,
    SetTitle(i32),
    SetChapter(i32),
}

/// Subtitle encoding popup entry (`subsdec-encoding`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubtitleEncodingItem {
    pub title: String,
    pub encoding_code: String,
}

/// Input metadata item handed to `VLCPlayQueueController` (`VLCOpenInputMetadata`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcOpenInputMetadata {
    pub mrl_string: String,
    pub item_name: Option<String>,
    pub playback_options: Vec<String>,
}

impl VlcOpenInputMetadata {
    pub fn from_path(path: &str) -> VlcResult<Self> {
        let mrl_string = vlc_path2uri(path, Some("file"))?;
        Ok(Self {
            mrl_string,
            item_name: None,
            playback_options: Vec::new(),
        })
    }
}

/// Stream output (`VLCOutput`) configuration state.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcOutputSettings {
    pub sout_mrl: Vec<String>,
    pub output_sheet_open: bool,
    pub nib_loaded: bool,
}

/// Screen capture settings read from VLC config and UI controls.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenCaptureConfig {
    pub fps: f32,
    pub screen_index: i64,
    pub display_id: u32,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub follow_mouse: bool,
    pub capture_audio: bool,
}

impl Default for ScreenCaptureConfig {
    fn default() -> Self {
        Self {
            fps: 1.0,
            screen_index: 0,
            display_id: 0,
            left: 0,
            top: 0,
            width: 0,
            height: 0,
            follow_mouse: false,
            capture_audio: false,
        }
    }
}

/// Subtitle panel and sheet state.
#[derive(Debug, Clone, PartialEq)]
pub struct SubtitlePanelState {
    pub enabled: bool,
    pub settings_button_enabled: bool,
    pub sub_path: Option<String>,
    pub sub_filename_display: String,
    pub sub_path_label_hidden: bool,
    pub override_params: bool,
    pub file_sub_delay: f32,
    pub file_sub_fps: f32,
    pub encoding_items: Vec<SubtitleEncodingItem>,
    pub selected_encoding_index: Option<usize>,
    pub align_items: Vec<String>,
    pub selected_align_index: Option<usize>,
    pub sheet_open: bool,
}

impl Default for SubtitlePanelState {
    fn default() -> Self {
        Self {
            enabled: false,
            settings_button_enabled: false,
            sub_path: None,
            sub_filename_display: String::new(),
            sub_path_label_hidden: false,
            override_params: false,
            file_sub_delay: 0.0,
            file_sub_fps: 1.0,
            encoding_items: Vec::new(),
            selected_encoding_index: None,
            align_items: Vec::new(),
            selected_align_index: None,
            sheet_open: false,
        }
    }
}

/// File tab state.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FilePanelState {
    pub file_path: Option<String>,
    pub is_directory: bool,
    pub treat_as_pipe: bool,
    pub treat_as_pipe_hidden: bool,
    pub file_name_display: String,
    pub file_name_stub_hidden: bool,
    pub slave_enabled: bool,
    pub select_slave_enabled: bool,
    pub slave_path: Option<String>,
    pub slave_filename_display: String,
    pub custom_timing_enabled: bool,
    pub start_time_str: String,
    pub stop_time_str: String,
}

/// Disc tab state.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DiscPanelState {
    pub all_media_devices: Vec<VlcOpenBlockDeviceDescription>,
    pub optical_devices: Vec<VlcOpenBlockDeviceDescription>,
    pub special_media_folders: Vec<VlcOpenBlockDeviceDescription>,
    pub selected_index: Option<usize>,
    pub selector_hidden: bool,
    pub active_view: OpticalMediaViewKind,
    pub no_dvd_menus: bool,
    pub current_disc_is_dvda: bool,
    pub dvda_playing_as_video: bool,
    pub dvd_title: i32,
    pub dvd_chapter: i32,
    pub vcd_title: i32,
    pub vcd_chapter: i32,
    pub disc_label: String,
    pub audio_cd_track_label: String,
    pub dvd_disable_menus_title: String,
}

/// Network tab and UDP/RTP sheet state.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NetworkPanelState {
    pub udp_panel_visible: bool,
    pub protocol: NetProtocol,
    pub mode: NetMode,
    pub udp_port: i32,
    pub udp_mcast_address: String,
    pub udp_mcast_port: i32,
    pub http_url: String,
    pub first_responder_field: Option<NetTextFieldKind>,
}

/// Capture tab state (Screen + AVFoundation Input Devices).
#[derive(Debug, Clone, PartialEq)]
pub struct CapturePanelState {
    pub mode: CaptureMode,
    pub display_infos: Vec<VlcOpenDisplayInformation>,
    pub selected_display_index: Option<usize>,
    pub screen: ScreenCaptureConfig,
    pub screen_left_max: f64,
    pub screen_top_max: f64,
    pub screen_width_max: f64,
    pub screen_height_max: f64,
    pub video_devices: Vec<CaptureDeviceInfo>,
    pub audio_devices: Vec<CaptureDeviceInfo>,
    pub selected_video_index: Option<usize>,
    pub selected_audio_index: Option<usize>,
    pub av_current_device_uid: Option<String>,
    pub av_current_audio_device_uid: Option<String>,
    pub qtk_video_enabled: bool,
    pub qtk_audio_enabled: bool,
    pub qtk_video_popup_enabled: bool,
    pub qtk_audio_popup_enabled: bool,
    pub screen_audio_popup_enabled: bool,
}

impl Default for CapturePanelState {
    fn default() -> Self {
        Self {
            mode: CaptureMode::InputDevices,
            display_infos: Vec::new(),
            selected_display_index: None,
            screen: ScreenCaptureConfig::default(),
            screen_left_max: 0.0,
            screen_top_max: 0.0,
            screen_width_max: 0.0,
            screen_height_max: 0.0,
            video_devices: Vec::new(),
            audio_devices: Vec::new(),
            selected_video_index: None,
            selected_audio_index: None,
            av_current_device_uid: None,
            av_current_audio_device_uid: None,
            qtk_video_enabled: false,
            qtk_audio_enabled: false,
            qtk_video_popup_enabled: false,
            qtk_audio_popup_enabled: false,
            screen_audio_popup_enabled: false,
        }
    }
}

/// Pure-Rust model of `VLCOpenWindowController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcOpenWindowController {
    pub window_loaded: bool,
    pub modal_active: bool,
    mrl: String,
    pub ok_button_enabled: bool,
    pub mrl_expanded: bool,
    pub mrl_view_height: f64,
    pub mrl_box_hidden: bool,
    pub active_tab: OpenTab,
    pub output_enabled: bool,
    pub output_settings_enabled: bool,
    pub output: VlcOutputSettings,
    pub file: FilePanelState,
    pub disc: DiscPanelState,
    pub network: NetworkPanelState,
    pub capture: CapturePanelState,
    pub subtitles: SubtitlePanelState,
    pub queued_items: Vec<VlcOpenInputMetadata>,
}

impl Default for VlcOpenWindowController {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcOpenWindowController {
    /// Creates an uninitialized controller instance (`init`).
    pub fn new() -> Self {
        Self {
            window_loaded: false,
            modal_active: false,
            mrl: String::new(),
            ok_button_enabled: false,
            mrl_expanded: false,
            mrl_view_height: 0.0,
            mrl_box_hidden: true,
            active_tab: OpenTab::File,
            output_enabled: false,
            output_settings_enabled: false,
            output: VlcOutputSettings::default(),
            file: FilePanelState::default(),
            disc: DiscPanelState {
                dvd_disable_menus_title: "Disable DVD menus".to_owned(),
                ..DiscPanelState::default()
            },
            network: NetworkPanelState::default(),
            capture: CapturePanelState::default(),
            subtitles: SubtitlePanelState::default(),
            queued_items: Vec::new(),
        }
    }

    /// Initializes controller state corresponding to `windowDidLoad`.
    pub fn window_did_load(
        &mut self,
        video_devices: Vec<CaptureDeviceInfo>,
        default_video_uid: Option<&str>,
        audio_devices: Vec<CaptureDeviceInfo>,
        default_audio_uid: Option<&str>,
        encoding_items: Vec<SubtitleEncodingItem>,
        default_encoding: Option<&str>,
        align_items: Vec<String>,
        default_align_index: usize,
    ) {
        self.window_loaded = true;
        self.mrl_expanded = false;
        self.mrl_view_height = 0.0;
        self.mrl_box_hidden = true;
        self.file.treat_as_pipe_hidden = false;

        self.update_video_devices_and_representation(video_devices, default_video_uid);
        self.update_audio_devices_and_representation(audio_devices, default_audio_uid);
        self.setup_subtitles_panel(
            encoding_items,
            default_encoding,
            align_items,
            default_align_index,
        );

        self.qtk_toggle_ui_elements();
        self.update_media_selector(false);
        self.set_mrl("");
    }

    /// Sets up subtitle defaults and `subsdec-encoding` / `subsdec-align` items.
    pub fn setup_subtitles_panel(
        &mut self,
        encoding_items: Vec<SubtitleEncodingItem>,
        default_encoding: Option<&str>,
        align_items: Vec<String>,
        default_align_index: usize,
    ) {
        self.subtitles.file_sub_fps = 1.0;
        self.subtitles.sub_path_label_hidden = false;
        self.subtitles.sub_filename_display.clear();
        self.subtitles.encoding_items = encoding_items;

        if !self.subtitles.encoding_items.is_empty() {
            let found = default_encoding.and_then(|target| {
                self.subtitles
                    .encoding_items
                    .iter()
                    .position(|item| item.encoding_code == target)
            });
            self.subtitles.selected_encoding_index = Some(found.unwrap_or(0));
        } else {
            self.subtitles.selected_encoding_index = None;
        }

        self.subtitles.align_items = align_items;
        if !self.subtitles.align_items.is_empty() {
            let clamped = default_align_index.min(self.subtitles.align_items.len() - 1);
            self.subtitles.selected_align_index = Some(clamped);
        } else {
            self.subtitles.selected_align_index = None;
        }
    }

    /// Sets the MRL after trimming whitespace and newlines, updating `ok_button_enabled` (`setMRL:`).
    pub fn set_mrl(&mut self, new_mrl: &str) {
        let trimmed = new_mrl.trim();
        self.mrl = trimmed.to_owned();
        self.ok_button_enabled = !self.mrl.is_empty();
    }

    /// Returns the current trimmed MRL (`MRL`).
    pub fn mrl(&self) -> &str {
        &self.mrl
    }

    /// Expands or collapses the MRL drawer (`expandMRLfieldAction:`).
    pub fn expand_mrl_field(&mut self, expanded: bool) {
        self.mrl_expanded = expanded;
        if expanded {
            self.mrl_view_height = VLC_OPEN_MRL_EXPANDED_HEIGHT;
            self.mrl_box_hidden = false;
        } else {
            self.mrl_view_height = 0.0;
            self.mrl_box_hidden = true;
        }
    }

    /// Switches the active tab (`tabView:didSelectTabViewItem:`).
    pub fn select_tab(&mut self, tab: OpenTab) {
        self.active_tab = tab;
        match tab {
            OpenTab::File => self.open_file_path_changed(),
            OpenTab::Disc => self.update_media_selector(false),
            OpenTab::Network => self.open_net_info_changed(),
            OpenTab::Capture => self.open_capture_mode_changed(self.capture.mode),
        }
    }

    /// Opens the modal target tab if no modal dialog is already active (`openTarget:`).
    pub fn open_target(&mut self, tab: OpenTab) -> VlcResult<()> {
        if self.modal_active {
            return Err(VlcError::Generic(
                "open modal dialog is already active".to_owned(),
            ));
        }
        self.modal_active = true;
        self.active_tab = tab;
        self.subtitles.enabled = false;
        self.subtitles.settings_button_enabled = false;
        Ok(())
    }

    /// Prepares and enters the File tab (`openFileGeneric`).
    pub fn open_file_generic(&mut self) -> VlcResult<()> {
        self.open_file_path_changed();
        self.open_target(OpenTab::File)
    }

    /// Clears special media folders, refreshes media selector, and enters the Disc tab (`openDisc`).
    pub fn open_disc(&mut self) -> VlcResult<()> {
        self.disc.special_media_folders.clear();
        self.update_media_selector(false);
        self.open_target(OpenTab::Disc)
    }

    /// Updates network info and enters the Network tab (`openNet`).
    pub fn open_net(&mut self) -> VlcResult<()> {
        self.open_net_info_changed();
        self.open_target(OpenTab::Network)
    }

    /// Updates capture mode state and enters the Capture tab (`openCapture`).
    pub fn open_capture(&mut self) -> VlcResult<()> {
        self.open_capture_mode_changed(self.capture.mode);
        self.open_target(OpenTab::Capture)
    }

    /// Sorts selected file paths case-insensitively and converts them to metadata items (`openFileWithAction:`).
    pub fn open_file_with_paths(paths: &[&str]) -> Vec<VlcOpenInputMetadata> {
        let mut sorted: Vec<&str> = paths.to_vec();
        sorted.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()));

        let mut items = Vec::with_capacity(sorted.len());
        for path in sorted {
            if let Ok(meta) = VlcOpenInputMetadata::from_path(path) {
                items.push(meta);
            }
        }
        items
    }

    /// Toggles stream output checkbox or opens the stream output sheet (`outputSettings:`).
    pub fn output_settings_checkbox_changed(&mut self, enabled: bool) {
        self.output_enabled = enabled;
        self.output_settings_enabled = enabled;
    }

    /// Opens the stream output settings sheet (`outputSettings:`).
    pub fn open_output_settings_sheet(&mut self) {
        self.output.nib_loaded = true;
        self.output.output_sheet_open = true;
    }

    /// Updates the File panel path and refreshes the MRL.
    pub fn set_file_path(&mut self, path: Option<&str>, is_directory: bool) {
        self.file.file_path = path.map(ToOwned::to_owned);
        self.file.is_directory = is_directory;
        self.open_file_path_changed();
    }

    /// Updates the "Treat as a pipe rather than as a file" toggle (`openFileStreamChanged:`).
    pub fn open_file_stream_changed(&mut self, treat_as_pipe: bool) {
        self.file.treat_as_pipe = treat_as_pipe;
        self.open_file_path_changed();
    }

    /// Recomputes File tab UI fields and MRL from `_filePath` (`openFilePathChanged:`).
    pub fn open_file_path_changed(&mut self) {
        let Some(path) = self.file.file_path.as_deref().filter(|p| !p.is_empty()) else {
            self.file.file_name_display.clear();
            self.file.file_name_stub_hidden = false;
            self.file.treat_as_pipe_hidden = true;
            self.set_mrl("");
            return;
        };

        let Ok(mut mrl) = vlc_path2uri(path, Some("file")) else {
            return;
        };

        if self.file.is_directory {
            if let Some(rest) = mrl.strip_prefix("file") {
                mrl = format!("directory{rest}");
            }
        } else if self.file.treat_as_pipe {
            if let Some(rest) = mrl.strip_prefix("file") {
                mrl = format!("stream{rest}");
            }
        }

        self.file.file_name_display = display_name_at_path(path);
        self.file.file_name_stub_hidden = true;
        self.file.treat_as_pipe_hidden = false;
        self.set_mrl(&mrl);
    }

    /// Updates synchronous input-slave checkbox / path (`inputSlaveAction:`).
    pub fn input_slave_action(&mut self, enabled: bool, slave_path: Option<&str>) {
        self.file.slave_enabled = enabled;
        self.file.select_slave_enabled = enabled;
        if let Some(p) = slave_path {
            self.file.slave_path = Some(p.to_owned());
        }
        if enabled {
            if let Some(ref p) = self.file.slave_path {
                self.file.slave_filename_display = display_name_at_path(p);
            } else {
                self.file.slave_filename_display.clear();
            }
        } else {
            self.file.slave_filename_display.clear();
        }
    }

    /// Toggles custom start/stop playback timing (`fileTimeCustomization:`).
    pub fn file_time_customization(&mut self, enabled: bool) {
        self.file.custom_timing_enabled = enabled;
    }

    /// Cancels the modal dialog (`panelCancel:`).
    pub fn panel_cancel(&mut self) -> i32 {
        self.modal_active = false;
        0
    }

    /// Confirms the modal dialog (`panelOk:`). Fails if MRL is empty (mirrors `vlc_assert_unreachable()`).
    pub fn panel_ok(&mut self) -> VlcResult<i32> {
        if self.mrl.is_empty() {
            return Err(VlcError::InvalidArg(
                "cannot confirm Open dialog with an empty MRL".to_owned(),
            ));
        }
        self.modal_active = false;
        Ok(1)
    }

    /// Builds playback options for the current tab & settings and queues the input item
    /// (`fetchMRLcreateOptionsAndStartPlayback`).
    pub fn fetch_mrl_create_options_and_start_playback(&mut self) -> VlcResult<VlcOpenInputMetadata> {
        let mut options = Vec::new();

        if self.subtitles.enabled {
            self.add_subtitle_options_to_array(&mut options);
        }
        if self.file.custom_timing_enabled {
            self.add_timing_options_to_array(&mut options);
        }
        if self.output_enabled {
            self.add_stream_output_options_to_array(&mut options);
        }
        if self.file.slave_enabled {
            if let Some(ref slave_path) = self.file.slave_path {
                options.push(format!("input-slave={slave_path}"));
            }
        }
        if self.active_tab == OpenTab::Capture {
            match self.capture.mode {
                CaptureMode::Screen => self.add_screen_recording_options_to_array(&mut options)?,
                CaptureMode::InputDevices => self.av_device_options_to_array(&mut options),
            }
        }

        let item = VlcOpenInputMetadata {
            mrl_string: self.mrl.clone(),
            item_name: None,
            playback_options: options,
        };
        self.queued_items.push(item.clone());
        Ok(item)
    }

    /// Appends subtitle playback options (`addSubtitleOptionsToArray:`).
    pub fn add_subtitle_options_to_array(&self, options: &mut Vec<String>) {
        let sub_path = self.subtitles.sub_path.as_deref().unwrap_or("");
        options.push(format!("sub-file={sub_path}"));

        if self.subtitles.override_params {
            options.push(format!("sub-delay={:.6}", self.subtitles.file_sub_delay * 10.0));
            options.push(format!("sub-fps={:.6}", self.subtitles.file_sub_fps));
        }

        let encoding_code = self
            .subtitles
            .selected_encoding_index
            .and_then(|idx| self.subtitles.encoding_items.get(idx))
            .map(|item| item.encoding_code.as_str())
            .unwrap_or("");
        options.push(format!("subsdec-encoding={encoding_code}"));

        let align_index: isize = self
            .subtitles
            .selected_align_index
            .map(|i| i as isize)
            .unwrap_or(-1);
        options.push(format!("subsdec-align={align_index}"));
    }

    /// Appends start-time / stop-time options (`addTimingOptionsToArray:`).
    pub fn add_timing_options_to_array(&self, options: &mut Vec<String>) {
        let start_time = time_in_seconds_from_string_with_colons(&self.file.start_time_str);
        if start_time > 0 {
            options.push(format!("start-time={start_time}"));
        }

        let stop_time = time_in_seconds_from_string_with_colons(&self.file.stop_time_str);
        if stop_time > 0 {
            options.push(format!("stop-time={stop_time}"));
        }
    }

    /// Appends stream output options (`addStreamOutputOptionsToArray:`).
    pub fn add_stream_output_options_to_array(&self, options: &mut Vec<String>) {
        for item in &self.output.sout_mrl {
            options.push(item.clone());
        }
    }

    /// Appends screen recording options (`addScreenRecordingOptionsToArray:`).
    pub fn add_screen_recording_options_to_array(&self, options: &mut Vec<String>) -> VlcResult<()> {
        let idx = self.capture.selected_display_index.ok_or_else(|| {
            VlcError::InvalidArg("no display selected for screen capture".to_owned())
        })?;
        let display_info = self.capture.display_infos.get(idx).ok_or_else(|| {
            VlcError::InvalidArg(format!("selected display index {idx} out of bounds"))
        })?;

        options.push(format!("screen-fps={:.6}", self.capture.screen.fps));
        options.push(format!("screen-display-id={}", display_info.display_id));
        options.push(format!("screen-left={}", self.capture.screen.left));
        options.push(format!("screen-top={}", self.capture.screen.top));
        options.push(format!("screen-width={}", self.capture.screen.width));
        options.push(format!("screen-height={}", self.capture.screen.height));
        if self.capture.screen.follow_mouse {
            options.push("screen-follow-mouse".to_owned());
        } else {
            options.push("no-screen-follow-mouse".to_owned());
        }
        if self.capture.screen.capture_audio {
            if let Some(ref audio_uid) = self.capture.av_current_audio_device_uid {
                options.push(format!("input-slave=avaudiocapture://{audio_uid}"));
            }
        }
        Ok(())
    }

    /// Appends AV capture device slave audio option (`avDeviceOptionsToArray:`).
    pub fn av_device_options_to_array(&self, options: &mut Vec<String>) {
        if self.capture.qtk_video_enabled && self.capture.qtk_audio_enabled {
            if let Some(ref audio_uid) = self.capture.av_current_audio_device_uid {
                options.push(format!("input-slave=avaudiocapture://{audio_uid}"));
            }
        }
    }

    // =========================================================================
    // Optical Media Panel
    // =========================================================================

    /// Builds a `VlcOpenBlockDeviceDescription` from a mount path and media type (`scanPath:`).
    pub fn scan_path(
        raw_path: &str,
        media_type: OpticalMediaType,
        bsd_node: Option<&str>,
        track_count: usize,
    ) -> VlcOpenBlockDeviceDescription {
        let mut path = raw_path.to_owned();
        if media_type == OpticalMediaType::BdmvFolder {
            let trimmed = path.trim_end_matches('/');
            if let Some(parent) = trimmed.strip_suffix("/BDMV") {
                path = if parent.is_empty() {
                    "/".to_owned()
                } else {
                    parent.to_owned()
                };
            }
        }

        let device_path = match media_type {
            OpticalMediaType::VideoTsFolder
            | OpticalMediaType::BluRay
            | OpticalMediaType::BdmvFolder
            | OpticalMediaType::Unknown => path.clone(),
            _ => bsd_node.unwrap_or(&path).to_owned(),
        };

        let display_name = display_name_at_path(&path);

        VlcOpenBlockDeviceDescription {
            path,
            device_path,
            media_type,
            display_name,
            track_count,
        }
    }

    /// Replaces discovered optical devices and updates the media selector (`scanDevices`).
    pub fn set_optical_devices(&mut self, devices: Vec<VlcOpenBlockDeviceDescription>) {
        self.disc.optical_devices = devices;
        self.update_media_selector(false);
    }

    /// Adds a user-selected `VIDEO_TS` or `BDMV` folder and selects it (`scanSpecialPath:`).
    pub fn add_special_media_folder(&mut self, desc: VlcOpenBlockDeviceDescription) {
        self.disc.special_media_folders.push(desc);
        self.update_media_selector(true);
    }

    /// Rebuilds the combined media device list and updates disc UI state (`updateMediaSelector:`).
    pub fn update_media_selector(&mut self, select_last: bool) {
        self.disc.all_media_devices.clear();
        self.disc
            .all_media_devices
            .extend(self.disc.optical_devices.iter().cloned());
        self.disc
            .all_media_devices
            .extend(self.disc.special_media_folders.iter().cloned());

        let count = self.disc.all_media_devices.len();
        if count > 0 {
            self.disc.selector_hidden = count <= 1;
            if select_last {
                self.disc.selected_index = Some(count - 1);
            } else if self.disc.selected_index.is_none_or(|idx| idx >= count) {
                self.disc.selected_index = Some(0);
            }

            if self.active_tab == OpenTab::Disc {
                let _ = self.disc_selector_changed();
            }
        } else {
            self.disc.selected_index = None;
            self.disc.selector_hidden = true;
            self.set_mrl("");
            self.disc.active_view = OpticalMediaViewKind::NoDisc;
        }
    }

    /// Selects the currently active optical device (`discSelectorChanged:`).
    pub fn disc_selector_changed(&mut self) -> VlcResult<()> {
        let idx = self
            .disc
            .selected_index
            .ok_or_else(|| VlcError::NotFound("no optical media device selected".to_owned()))?;
        self.show_optical_at_path(idx)
    }

    /// Selects a specific optical device index and updates view & MRL (`discSelectorChanged:`).
    pub fn select_disc_index(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.disc.all_media_devices.len() {
            return Err(VlcError::InvalidArg(format!(
                "disc index {index} out of bounds"
            )));
        }
        self.disc.selected_index = Some(index);
        self.show_optical_at_path(index)
    }

    /// Updates disc view and MRL for the device at `index` (`showOpticalAtPath:`).
    pub fn show_optical_at_path(&mut self, index: usize) -> VlcResult<()> {
        let device = self
            .disc
            .all_media_devices
            .get(index)
            .ok_or_else(|| VlcError::InvalidArg(format!("disc index {index} out of bounds")))?
            .clone();

        self.disc.current_disc_is_dvda = device.media_type == OpticalMediaType::AudioDvd;
        self.disc.dvda_playing_as_video = false;
        if !self.disc.current_disc_is_dvda {
            self.disc.dvd_disable_menus_title = "Disable DVD menus".to_owned();
        }

        let display_name = if device.display_name.is_empty() {
            display_name_at_path(&device.path)
        } else {
            device.display_name.clone()
        };

        match device.media_type {
            OpticalMediaType::Dvd | OpticalMediaType::VideoTsFolder => {
                self.disc.disc_label = display_name;
                if !self.disc.no_dvd_menus {
                    self.set_mrl(&format!("dvdnav://{}", device.device_path));
                    self.disc.active_view = OpticalMediaViewKind::Dvd;
                } else {
                    self.set_mrl(&format!(
                        "dvdread://{}#{}:{}-",
                        device.device_path, self.disc.dvd_title, self.disc.dvd_chapter
                    ));
                    self.disc.active_view = OpticalMediaViewKind::DvdWithoutMenus;
                }
            }
            OpticalMediaType::AudioDvd => {
                self.disc.disc_label = display_name;
                self.disc.dvd_disable_menus_title = "Play as DVD-Video".to_owned();
                self.set_mrl(&format!("dvda://{}", device.device_path));
                self.disc.active_view = OpticalMediaViewKind::Dvd;
            }
            OpticalMediaType::AudioCd => {
                self.disc.disc_label = display_name;
                self.disc.audio_cd_track_label = format!("{} tracks", device.track_count);
                self.disc.active_view = OpticalMediaViewKind::AudioCd;
                self.set_mrl(&format!("cdda://{}", device.device_path));
            }
            OpticalMediaType::Vcd => {
                self.disc.disc_label = display_name;
                self.disc.active_view = OpticalMediaViewKind::Vcd;
                self.set_mrl(&format!(
                    "vcd://{}#{}:{}",
                    device.device_path, self.disc.vcd_title, self.disc.vcd_chapter
                ));
            }
            OpticalMediaType::Svcd => {
                self.disc.disc_label = display_name;
                self.disc.active_view = OpticalMediaViewKind::Vcd;
                self.set_mrl(&format!(
                    "vcd://{}@{}:{}",
                    device.device_path, self.disc.vcd_title, self.disc.vcd_chapter
                ));
            }
            OpticalMediaType::BluRay | OpticalMediaType::BdmvFolder => {
                self.disc.disc_label = display_name;
                self.disc.active_view = OpticalMediaViewKind::Bd;
                self.set_mrl(&format!("bluray://{}", device.path));
            }
            OpticalMediaType::Unknown | OpticalMediaType::Custom(_) => {
                self.disc.active_view = OpticalMediaViewKind::NoDisc;
            }
        }

        Ok(())
    }

    /// Handles DVD menu / title / chapter changes (`dvdreadOptionChanged:`).
    pub fn dvdread_option_changed(&mut self, event: DvdReadEvent) -> VlcResult<()> {
        let idx = self
            .disc
            .selected_index
            .ok_or_else(|| VlcError::NotFound("no optical disc selected".to_owned()))?;
        let device_path = self
            .disc
            .all_media_devices
            .get(idx)
            .ok_or_else(|| VlcError::InvalidArg("selected disc index out of bounds".to_owned()))?
            .device_path
            .clone();

        match event {
            DvdReadEvent::ToggleDisableMenus if self.disc.current_disc_is_dvda => {
                self.disc.dvda_playing_as_video = !self.disc.dvda_playing_as_video;
                if self.disc.dvda_playing_as_video {
                    self.disc.dvd_disable_menus_title = "Play as DVD-Audio".to_owned();
                    self.set_mrl(&format!("dvdnav://{device_path}"));
                } else {
                    self.disc.dvd_disable_menus_title = "Play as DVD-Video".to_owned();
                    self.set_mrl(&format!("dvda://{device_path}"));
                }
                return Ok(());
            }
            DvdReadEvent::EnableMenus => {
                self.disc.no_dvd_menus = false;
                self.set_mrl(&format!("dvdnav://{device_path}"));
                self.disc.active_view = OpticalMediaViewKind::Dvd;
                return Ok(());
            }
            DvdReadEvent::ToggleDisableMenus => {
                self.disc.no_dvd_menus = true;
                self.disc.active_view = OpticalMediaViewKind::DvdWithoutMenus;
            }
            DvdReadEvent::SetTitle(title) => {
                self.disc.dvd_title = title;
            }
            DvdReadEvent::SetChapter(chapter) => {
                self.disc.dvd_chapter = chapter;
            }
        }

        self.set_mrl(&format!(
            "dvdread://{device_path}#{}:{}-",
            self.disc.dvd_title, self.disc.dvd_chapter
        ));
        Ok(())
    }

    /// Handles VCD/SVCD title & chapter changes (`vcdOptionChanged:`).
    pub fn vcd_option_changed(&mut self, title: i32, chapter: i32) -> VlcResult<()> {
        self.disc.vcd_title = title;
        self.disc.vcd_chapter = chapter;
        let idx = self
            .disc
            .selected_index
            .ok_or_else(|| VlcError::NotFound("no optical disc selected".to_owned()))?;
        let device_path = self
            .disc
            .all_media_devices
            .get(idx)
            .ok_or_else(|| VlcError::InvalidArg("selected disc index out of bounds".to_owned()))?
            .device_path
            .clone();

        self.set_mrl(&format!("vcd://{device_path}@{title}:{chapter}"));
        Ok(())
    }

    // =========================================================================
    // Network Panel
    // =========================================================================

    /// Handles clicks on UDP/RTP text fields (`textFieldWasClicked:`).
    pub fn text_field_was_clicked(&mut self, kind: NetTextFieldKind) {
        self.network.mode = match kind {
            NetTextFieldKind::UdpPort => NetMode::Unicast,
            NetTextFieldKind::UdpMulticastAddress | NetTextFieldKind::UdpMulticastPort => {
                NetMode::Multicast
            }
            NetTextFieldKind::Other => NetMode::Other,
        };
        self.open_net_info_changed();
    }

    /// Handles UDP/RTP mode matrix selection (`openNetModeChanged:`).
    pub fn open_net_mode_changed(&mut self, mode: NetMode) {
        self.network.mode = mode;
        match mode {
            NetMode::Unicast => {
                self.network.first_responder_field = Some(NetTextFieldKind::UdpPort);
            }
            NetMode::Multicast => {
                self.network.first_responder_field = Some(NetTextFieldKind::UdpMulticastAddress);
            }
            NetMode::Other => {}
        }
        self.open_net_info_changed();
    }

    /// Handles UDP/RTP port stepper changes (`openNetStepperChanged:`).
    pub fn open_net_stepper_changed(&mut self, tag: NetStepperTag, value: i32) {
        match tag {
            NetStepperTag::UnicastPort => {
                self.network.udp_port = value;
                self.network.mode = NetMode::Unicast;
                self.network.first_responder_field = Some(NetTextFieldKind::UdpPort);
            }
            NetStepperTag::MulticastPort => {
                self.network.udp_mcast_port = value;
                self.network.mode = NetMode::Multicast;
                self.network.first_responder_field = Some(NetTextFieldKind::UdpMulticastPort);
            }
        }
        self.open_net_info_changed();
    }

    /// Computes the UDP/RTP MRL from current network sheet controls.
    fn build_udp_mrl(&self) -> String {
        let scheme = match self.network.protocol {
            NetProtocol::Udp => "udp://",
            NetProtocol::Rtp => "rtp://",
        };
        match self.network.mode {
            NetMode::Unicast => {
                let mut mrl = scheme.to_owned();
                if self.network.udp_port > 0 {
                    mrl.push_str(&format!("@:{}", self.network.udp_port));
                }
                mrl
            }
            NetMode::Multicast => {
                let mut mrl = format!("{scheme}@{}", self.network.udp_mcast_address);
                if self.network.udp_mcast_port > 0 {
                    mrl.push_str(&format!(":{}", self.network.udp_mcast_port));
                }
                mrl
            }
            NetMode::Other => String::new(),
        }
    }

    /// Updates MRL when network fields change (`openNetInfoChanged:`).
    pub fn open_net_info_changed(&mut self) {
        let mrl_string = if self.network.udp_panel_visible {
            self.build_udp_mrl()
        } else {
            let trimmed = self.network.http_url.trim();
            vlc_uri_fixup(trimmed)
        };
        self.set_mrl(&mrl_string);
    }

    /// Handles UDP/RTP sheet open, cancel, and OK actions (`openNetUDPButtonAction:`).
    pub fn open_net_udp_button_action(&mut self, action: NetUdpPanelAction) {
        match action {
            NetUdpPanelAction::OpenSheet => {
                self.network.udp_panel_visible = true;
                self.open_net_info_changed();
            }
            NetUdpPanelAction::Cancel => {
                self.network.udp_panel_visible = false;
            }
            NetUdpPanelAction::Ok => {
                let mrl_string = self.build_udp_mrl();
                self.set_mrl(&mrl_string);
                self.network.http_url = mrl_string;
                self.network.udp_panel_visible = false;
            }
        }
    }

    // =========================================================================
    // Capture Panel
    // =========================================================================

    /// Switches capture mode (`openCaptureModeChanged:`).
    pub fn open_capture_mode_changed(&mut self, mode: CaptureMode) {
        self.capture.mode = mode;
        match mode {
            CaptureMode::Screen => {
                self.set_mrl("screen://");
                self.apply_screen_display_selection();
            }
            CaptureMode::InputDevices => {
                self.set_mrl("");
                self.qtk_toggle_ui_elements();
            }
        }
    }

    /// Populates available displays and selects the matching configured display.
    pub fn set_display_infos(&mut self, displays: Vec<VlcOpenDisplayInformation>) {
        self.capture.display_infos = displays;
        self.apply_screen_display_selection();
    }

    fn apply_screen_display_selection(&mut self) {
        if self.capture.display_infos.is_empty() {
            self.capture.selected_display_index = None;
            return;
        }
        let target_display_id = self.capture.screen.display_id;
        let target_screen_index = self.capture.screen.screen_index;
        let mut chosen = 0;
        for (i, info) in self.capture.display_infos.iter().enumerate() {
            if i == 0
                || target_display_id == info.display_id
                || target_screen_index - 1 == i as i64
            {
                chosen = i;
            }
        }
        self.screen_changed(chosen);
    }

    /// Handles edits to the screen FPS field (`screenFPSfieldChanged:`).
    pub fn screen_fps_field_changed(&mut self, text: &str, value: f32) {
        self.capture.screen.fps = if text.is_empty() { 1.0 } else { value };
        self.set_mrl("screen://");
    }

    /// Updates stepper maximum bounds for the selected screen (`screenChanged:`).
    pub fn screen_changed(&mut self, selected_index: usize) {
        let Some(info) = self.capture.display_infos.get(selected_index).copied() else {
            return;
        };
        self.capture.selected_display_index = Some(selected_index);
        self.capture.screen_left_max = info.width;
        self.capture.screen_top_max = info.height;
        self.capture.screen_width_max = info.width;
        self.capture.screen_height_max = info.height;
        self.capture.screen_audio_popup_enabled = self.capture.screen.capture_audio;
    }

    /// Toggles screen capture audio popup (`screenAudioChanged:`).
    pub fn screen_audio_changed(&mut self, enabled: bool) {
        self.capture.screen.capture_audio = enabled;
        self.capture.screen_audio_popup_enabled = enabled;
    }

    /// Updates the MRL for AVFoundation input devices (`updateInputDevicesUrl`).
    pub fn update_input_devices_url(&mut self) {
        if self.capture.qtk_video_enabled {
            if let Some(ref uid) = self.capture.av_current_device_uid {
                self.set_mrl(&format!("avcapture://{uid}"));
                return;
            }
        }
        if self.capture.qtk_audio_enabled {
            if let Some(ref uid) = self.capture.av_current_audio_device_uid {
                self.set_mrl(&format!("avaudiocapture://{uid}"));
                return;
            }
        }
        self.set_mrl("");
    }

    /// Selects a video capture device by index (`qtkChanged:`).
    pub fn qtk_changed(&mut self, selected_device: usize) {
        let Some(dev) = self.capture.video_devices.get(selected_device) else {
            return;
        };
        self.capture.selected_video_index = Some(selected_device);
        self.capture.av_current_device_uid = Some(dev.unique_id.trim().to_owned());
        self.update_input_devices_url();
    }

    /// Selects an audio capture device by index (`qtkAudioChanged:`).
    pub fn qtk_audio_changed(&mut self, selected_device: usize) {
        let Some(dev) = self.capture.audio_devices.get(selected_device) else {
            return;
        };
        self.capture.selected_audio_index = Some(selected_device);
        self.capture.av_current_audio_device_uid = Some(dev.unique_id.trim().to_owned());
        self.update_input_devices_url();
    }

    /// Enables/disables audio and video device popups and refreshes UIDs (`qtkToggleUIElements:`).
    pub fn qtk_toggle_ui_elements(&mut self) {
        self.capture.qtk_audio_popup_enabled = self.capture.qtk_audio_enabled;
        self.capture.qtk_video_popup_enabled = self.capture.qtk_video_enabled;
        if let Some(idx) = self.capture.selected_audio_index {
            self.qtk_audio_changed(idx);
        }
        if let Some(idx) = self.capture.selected_video_index {
            self.qtk_changed(idx);
        }
    }

    /// Populates available video capture devices (`updateVideoDevicesAndRepresentation`).
    pub fn update_video_devices_and_representation(
        &mut self,
        devices: Vec<CaptureDeviceInfo>,
        default_uid: Option<&str>,
    ) {
        self.capture.video_devices = devices;
        if !self.capture.video_devices.is_empty() {
            if self.capture.av_current_device_uid.is_none() {
                self.capture.av_current_device_uid = default_uid
                    .map(|s| s.trim().to_owned())
                    .or_else(|| Some(self.capture.video_devices[0].unique_id.trim().to_owned()));
            }
            self.capture.selected_video_index = self
                .capture
                .av_current_device_uid
                .as_deref()
                .and_then(|uid| {
                    self.capture
                        .video_devices
                        .iter()
                        .position(|d| d.unique_id.trim() == uid)
                });
        } else {
            self.capture.selected_video_index = None;
        }
    }

    /// Populates available audio capture devices (`updateAudioDevicesAndRepresentation`).
    pub fn update_audio_devices_and_representation(
        &mut self,
        devices: Vec<CaptureDeviceInfo>,
        default_uid: Option<&str>,
    ) {
        self.capture.audio_devices = devices;
        if !self.capture.audio_devices.is_empty() {
            if self.capture.av_current_audio_device_uid.is_none() {
                self.capture.av_current_audio_device_uid = default_uid
                    .map(|s| s.trim().to_owned())
                    .or_else(|| Some(self.capture.audio_devices[0].unique_id.trim().to_owned()));
            }
            self.capture.selected_audio_index = self
                .capture
                .av_current_audio_device_uid
                .as_deref()
                .and_then(|uid| {
                    self.capture
                        .audio_devices
                        .iter()
                        .position(|d| d.unique_id.trim() == uid)
                });
        } else {
            self.capture.selected_audio_index = None;
        }
    }

    // =========================================================================
    // Subtitle Settings
    // =========================================================================

    /// Handles toggling the subtitle checkbox (`subsChanged:`).
    pub fn subs_changed(&mut self, enabled: bool) {
        self.subtitles.enabled = enabled;
        if enabled {
            self.subtitles.settings_button_enabled = true;
            if let Some(ref path) = self.subtitles.sub_path {
                self.subtitles.sub_filename_display = display_name_at_path(path);
            }
        } else {
            self.subtitles.settings_button_enabled = false;
            self.subtitles.sub_filename_display.clear();
        }
    }

    /// Opens the subtitle settings sheet (`subSettings:`).
    pub fn sub_settings(&mut self) {
        self.subtitles.sheet_open = true;
    }

    /// Closes the subtitle settings sheet and refreshes subtitle state (`subCloseSheet:`).
    pub fn sub_close_sheet(&mut self) {
        let enabled = self.subtitles.enabled;
        self.subs_changed(enabled);
        self.subtitles.sheet_open = false;
    }

    /// Updates the chosen subtitle file path (`subFileBrowse:`).
    pub fn sub_file_browse(&mut self, selected_path: Option<&str>) {
        if let Some(path) = selected_path.filter(|p| !p.is_empty()) {
            self.subtitles.sub_path = Some(path.to_owned());
            self.subtitles.sub_filename_display = display_name_at_path(path);
            self.subtitles.sub_path_label_hidden = true;
        } else {
            self.subtitles.sub_path_label_hidden = false;
            self.subtitles.sub_filename_display.clear();
        }
    }

    /// Toggles subtitle delay/FPS parameter overrides (`subOverride:`).
    pub fn sub_override(&mut self, enabled: bool) {
        self.subtitles.override_params = enabled;
    }
}

// =============================================================================
// Upstream Helper Ports (`vlc_path2uri`, `vlc_uri_fixup`, time & path helpers)
// =============================================================================

/// Extracts the display filename component from a path, matching `NSFileManager displayNameAtPath:`.
pub fn display_name_at_path(path: &str) -> String {
    let trimmed = path.trim_end_matches(['/', '\\']);
    if trimmed.is_empty() {
        return "/".to_owned();
    }
    trimmed
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(trimmed)
        .to_owned()
}

/// Parses `HH:MM:SS`, `MM:SS`, or `SS` strings into seconds
/// (`[NSString timeInSecondsFromStringWithColons:]`).
pub fn time_in_seconds_from_string_with_colons(input: &str) -> i64 {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return 0;
    }
    let parts: Vec<&str> = trimmed.split(':').collect();
    let parse_part = |s: &str| -> i64 { s.trim().parse::<i64>().unwrap_or(0) };
    match parts.len() {
        3 => parse_part(parts[0]) * 3600 + parse_part(parts[1]) * 60 + parse_part(parts[2]),
        2 => parse_part(parts[0]) * 60 + parse_part(parts[1]),
        _ => parse_part(parts[0]),
    }
}

const fn is_uri_alnum(b: u8) -> bool {
    b.is_ascii_alphanumeric()
}

const fn is_uri_safe(b: u8) -> bool {
    is_uri_alnum(b) || matches!(b, b'-' | b'.' | b'_' | b'~')
}

const fn is_uri_subdelim(b: u8) -> bool {
    matches!(
        b,
        b'!' | b'$' | b'&' | b'\'' | b'(' | b')' | b'*' | b'+' | b',' | b';' | b'='
    )
}

const fn is_uri_hex(b: u8) -> bool {
    b.is_ascii_hexdigit()
}

fn push_percent_encoded(out: &mut String, byte: u8) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    out.push('%');
    out.push(HEX[(byte >> 4) as usize] as char);
    out.push(HEX[(byte & 0x0F) as usize] as char);
}

fn encode_uri_component(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        if is_uri_safe(b) {
            out.push(b as char);
        } else {
            push_percent_encoded(&mut out, b);
        }
    }
    out
}

/// Converts a local filesystem path into a VLC URI (`vlc_path2uri` in `src/text/url.c`).
pub fn vlc_path2uri(path: &str, scheme: Option<&str>) -> VlcResult<String> {
    if path.is_empty() {
        return Err(VlcError::InvalidArg("empty path".to_owned()));
    }
    if scheme.is_none() && path == "-" {
        return Ok("fd://0".to_owned());
    }

    let scheme = scheme.unwrap_or("file");
    let bytes = path.as_bytes();

    // Windows drive-letter path (e.g., `C:\...` or `C:/...`).
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let rest = &path[2..];
        if !rest.starts_with('\\') && !rest.starts_with('/') {
            return Err(VlcError::Unsupported(
                "drive-letter relative path not implemented".to_owned(),
            ));
        }
        let mut uri = format!("{scheme}:///{}:", bytes[0] as char);
        for segment in rest[1..].split(['\\', '/']) {
            uri.push('/');
            uri.push_str(&encode_uri_component(segment.as_bytes()));
        }
        return Ok(uri);
    }

    // Windows UNC path (`\\host\share\path`).
    if let Some(unc) = path.strip_prefix("\\\\") {
        let mut parts = unc.splitn(2, ['\\', '/']);
        let host = parts.next().unwrap_or("");
        let mut uri = format!("file://{host}");
        if let Some(rest) = parts.next() {
            for segment in rest.split(['\\', '/']) {
                uri.push('/');
                uri.push_str(&encode_uri_component(segment.as_bytes()));
            }
        }
        return Ok(uri);
    }

    // POSIX absolute path (`/dir/file`).
    if let Some(rest) = path.strip_prefix('/') {
        let mut uri = format!("{scheme}://");
        for segment in rest.split('/') {
            uri.push('/');
            uri.push_str(&encode_uri_component(segment.as_bytes()));
        }
        return Ok(uri);
    }

    Err(VlcError::InvalidArg(format!(
        "relative path requires working directory resolution: {path}"
    )))
}

fn vlc_uri_putc(out: &mut String, byte: u8, extras: &[u8]) {
    if is_uri_safe(byte) || is_uri_subdelim(byte) || extras.contains(&byte) {
        out.push(byte as char);
    } else {
        push_percent_encoded(out, byte);
    }
}

/// Normalizes a user-entered URI by percent-encoding unsafe characters (`vlc_uri_fixup`).
pub fn vlc_uri_fixup(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut encode_percent = false;
    for i in 0..bytes.len() {
        if bytes[i] == b'%'
            && !(i + 2 < bytes.len() && is_uri_hex(bytes[i + 1]) && is_uri_hex(bytes[i + 2]))
        {
            encode_percent = true;
            break;
        }
    }

    let mut out = String::with_capacity(bytes.len());
    let mut i = 0;
    let mut absolute = false;
    let mut encode_brackets = true;

    while i < bytes.len() && (is_uri_alnum(bytes[i]) || matches!(bytes[i], b'+' | b'-' | b'.')) {
        out.push(bytes[i] as char);
        i += 1;
    }

    if i > 0 && i < bytes.len() && bytes[i] == b':' {
        out.push(':');
        i += 1;
        absolute = true;
        encode_brackets = false;
    }

    if (absolute || i == 0) && bytes[i..].starts_with(b"//") {
        out.push_str("//");
        i += 2;
        encode_brackets = true;
        let auth_extras: &[u8] = if encode_percent { b":[]@" } else { b"%:[]@" };
        while i < bytes.len() && !matches!(bytes[i], b'/' | b'?' | b'#') {
            vlc_uri_putc(&mut out, bytes[i], auth_extras);
            i += 1;
        }
    }

    let path_extras: &[u8] = match (encode_brackets, encode_percent) {
        (true, true) => b"/?#@",
        (true, false) => b"%/?#@",
        (false, true) => b":/?#[]@",
        (false, false) => b"%:/?#[]@",
    };

    while i < bytes.len() {
        vlc_uri_putc(&mut out, bytes[i], path_extras);
        i += 1;
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_panel_mrl_and_timing_options() {
        let mut ctrl = VlcOpenWindowController::new();
        ctrl.open_file_generic().unwrap();
        assert!(!ctrl.ok_button_enabled);

        ctrl.set_file_path(Some("/Users/alice/My Video.mp4"), false);
        assert_eq!(ctrl.mrl(), "file:///Users/alice/My%20Video.mp4");
        assert!(ctrl.ok_button_enabled);
        assert_eq!(ctrl.file.file_name_display, "My Video.mp4");

        ctrl.open_file_stream_changed(true);
        assert_eq!(ctrl.mrl(), "stream:///Users/alice/My%20Video.mp4");

        ctrl.set_file_path(Some("/Users/alice/Movies"), true);
        assert_eq!(ctrl.mrl(), "directory:///Users/alice/Movies");

        ctrl.file_time_customization(true);
        ctrl.file.start_time_str = "01:02:03".to_owned();
        ctrl.file.stop_time_str = "02:00".to_owned();
        ctrl.input_slave_action(true, Some("/Users/alice/audio.mka"));

        let meta = ctrl.fetch_mrl_create_options_and_start_playback().unwrap();
        assert_eq!(meta.mrl_string, "directory:///Users/alice/Movies");
        assert_eq!(
            meta.playback_options,
            vec![
                "start-time=3723",
                "stop-time=120",
                "input-slave=/Users/alice/audio.mka",
            ]
        );
    }

    #[test]
    fn disc_panel_dvd_dvda_bdmv_and_vcd_transitions() {
        let mut ctrl = VlcOpenWindowController::new();
        let dvd = VlcOpenWindowController::scan_path(
            "/Volumes/MY_DVD",
            OpticalMediaType::Dvd,
            Some("/dev/rdisk2"),
            0,
        );
        let bdmv = VlcOpenWindowController::scan_path(
            "/Volumes/BD_DISC/BDMV",
            OpticalMediaType::BdmvFolder,
            None,
            0,
        );
        let dvda = VlcOpenWindowController::scan_path(
            "/Volumes/AUDIO_DVD",
            OpticalMediaType::AudioDvd,
            Some("/dev/rdisk3"),
            0,
        );
        assert_eq!(bdmv.path, "/Volumes/BD_DISC");

        ctrl.set_optical_devices(vec![dvd, bdmv, dvda]);
        ctrl.open_disc().unwrap();
        ctrl.select_disc_index(0).unwrap();
        assert_eq!(ctrl.mrl(), "dvdnav:///dev/rdisk2");
        assert_eq!(ctrl.disc.active_view, OpticalMediaViewKind::Dvd);

        ctrl.dvdread_option_changed(DvdReadEvent::ToggleDisableMenus)
            .unwrap();
        ctrl.dvdread_option_changed(DvdReadEvent::SetTitle(2))
            .unwrap();
        ctrl.dvdread_option_changed(DvdReadEvent::SetChapter(5))
            .unwrap();
        assert_eq!(ctrl.mrl(), "dvdread:///dev/rdisk2#2:5-");
        assert_eq!(
            ctrl.disc.active_view,
            OpticalMediaViewKind::DvdWithoutMenus
        );

        ctrl.select_disc_index(1).unwrap();
        assert_eq!(ctrl.mrl(), "bluray:///Volumes/BD_DISC");

        ctrl.select_disc_index(2).unwrap();
        assert_eq!(ctrl.mrl(), "dvda:///dev/rdisk3");
        ctrl.dvdread_option_changed(DvdReadEvent::ToggleDisableMenus)
            .unwrap();
        assert_eq!(ctrl.mrl(), "dvdnav:///dev/rdisk3");
        assert_eq!(ctrl.disc.dvd_disable_menus_title, "Play as DVD-Audio");
    }

    #[test]
    fn network_panel_udp_rtp_and_uri_fixup() {
        let mut ctrl = VlcOpenWindowController::new();
        ctrl.open_net().unwrap();

        ctrl.network.http_url = "  https://example.com/my stream?a=100%  ".to_owned();
        ctrl.open_net_info_changed();
        assert_eq!(ctrl.mrl(), "https://example.com/my%20stream?a=100%25");

        ctrl.open_net_udp_button_action(NetUdpPanelAction::OpenSheet);
        ctrl.network.protocol = NetProtocol::Rtp;
        ctrl.open_net_stepper_changed(NetStepperTag::UnicastPort, 5004);
        assert_eq!(ctrl.mrl(), "rtp://@:5004");

        ctrl.network.protocol = NetProtocol::Udp;
        ctrl.network.udp_mcast_address = "239.255.1.1".to_owned();
        ctrl.open_net_stepper_changed(NetStepperTag::MulticastPort, 1234);
        ctrl.open_net_udp_button_action(NetUdpPanelAction::Ok);
        assert_eq!(ctrl.mrl(), "udp://@239.255.1.1:1234");
        assert_eq!(ctrl.network.http_url, "udp://@239.255.1.1:1234");
        assert!(!ctrl.network.udp_panel_visible);
    }

    #[test]
    fn capture_panel_screen_and_av_devices_and_subtitles() {
        let mut ctrl = VlcOpenWindowController::new();
        ctrl.window_did_load(
            vec![CaptureDeviceInfo {
                unique_id: " cam-01 ".to_owned(),
                localized_name: "FaceTime HD".to_owned(),
                is_video: true,
                is_audio: false,
                is_muxed: false,
            }],
            Some(" cam-01 "),
            vec![CaptureDeviceInfo {
                unique_id: " mic-01 ".to_owned(),
                localized_name: "Built-in Mic".to_owned(),
                is_video: false,
                is_audio: true,
                is_muxed: false,
            }],
            Some(" mic-01 "),
            vec![SubtitleEncodingItem {
                title: "UTF-8".to_owned(),
                encoding_code: "UTF-8".to_owned(),
            }],
            Some("UTF-8"),
            vec!["Center".to_owned(), "Left".to_owned()],
            0,
        );

        ctrl.open_capture().unwrap();
        ctrl.capture.qtk_video_enabled = true;
        ctrl.capture.qtk_audio_enabled = true;
        ctrl.qtk_toggle_ui_elements();
        assert_eq!(ctrl.mrl(), "avcapture://cam-01");

        ctrl.set_display_infos(vec![VlcOpenDisplayInformation {
            display_id: 42,
            left: 0.0,
            top: 0.0,
            width: 2560.0,
            height: 1440.0,
        }]);
        ctrl.open_capture_mode_changed(CaptureMode::Screen);
        ctrl.screen_fps_field_changed("30", 30.0);
        ctrl.screen_audio_changed(true);
        ctrl.capture.screen.width = 1280;
        ctrl.capture.screen.height = 720;
        ctrl.capture.screen.follow_mouse = true;

        ctrl.subs_changed(true);
        ctrl.sub_file_browse(Some("/tmp/movie.srt"));
        ctrl.sub_override(true);
        ctrl.subtitles.file_sub_delay = 1.5;
        ctrl.subtitles.file_sub_fps = 24.0;

        let item = ctrl.fetch_mrl_create_options_and_start_playback().unwrap();
        assert_eq!(item.mrl_string, "screen://");
        assert!(item.playback_options.contains(&"sub-file=/tmp/movie.srt".to_owned()));
        assert!(item.playback_options.contains(&"sub-delay=15.000000".to_owned()));
        assert!(item.playback_options.contains(&"subsdec-encoding=UTF-8".to_owned()));
        assert!(item.playback_options.contains(&"screen-display-id=42".to_owned()));
        assert!(item.playback_options.contains(&"screen-follow-mouse".to_owned()));
        assert!(
            item.playback_options
                .contains(&"input-slave=avaudiocapture://mic-01".to_owned())
        );
    }
}
