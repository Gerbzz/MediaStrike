//! Pure-Rust port of `modules/gui/macosx/windows/convertandsave/VLCConvertAndSaveWindowController.h`
//! from `videolan/vlc`.
//!
//! Copyright (C) 2012 Felix Paul Kühne (upstream C/Objective-C header)
//! License: GPL-2.0-or-later (per upstream `VLCConvertAndSaveWindowController.h`).
//!
//! This module provides self-contained pure-Rust representations of the
//! Objective-C `@interface VLCConvertAndSaveWindowController : NSWindowController`
//! declaration, its forward-declared helper view/panel classes, all declared
//! `IBOutlet` UI element states, numeric stepper/field bindings, and the
//! `IBAction` control interface.

use crate::prelude::*;

/// Forward-declared AppKit `NSView` / `NSWindow` / control state descriptors
/// matching the outlets declared in `VLCConvertAndSaveWindowController.h`.

/// State representation for `VLCDropDisabledImageView`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcDropDisabledImageView {
    pub image_name: Option<String>,
    pub enabled: bool,
    pub hidden: bool,
}

/// State representation for `VLCDragDropView`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcDragDropView {
    pub accepted_drop_paths: Vec<String>,
    pub highlighted: bool,
    pub hidden: bool,
}

/// State representation for `VLCPopupPanelController`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcPopupPanelController {
    pub title: String,
    pub items: Vec<String>,
    pub selected_index: Option<usize>,
    pub is_open: bool,
}

/// State representation for `VLCTextfieldPanelController`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcTextfieldPanelController {
    pub title: String,
    pub subtitle: String,
    pub text_value: String,
    pub is_open: bool,
}

/// State representation for `NSTextField` outlets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NsTextFieldState {
    pub string_value: String,
    pub enabled: bool,
    pub hidden: bool,
}

impl NsTextFieldState {
    pub fn new(value: impl Into<String>) -> Self {
        Self {
            string_value: value.into(),
            enabled: true,
            hidden: false,
        }
    }
}

/// State representation for `NSButton` outlets (push buttons and checkboxes).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NsButtonState {
    pub title: String,
    pub state_on: bool,
    pub enabled: bool,
    pub hidden: bool,
}

impl NsButtonState {
    pub fn new(title: impl Into<String>, state_on: bool) -> Self {
        Self {
            title: title.into(),
            state_on,
            enabled: true,
            hidden: false,
        }
    }
}

/// State representation for `NSPopUpButton` outlets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NsPopUpButtonState {
    pub items: Vec<String>,
    pub selected_index: Option<usize>,
    pub enabled: bool,
    pub hidden: bool,
}

impl NsPopUpButtonState {
    pub fn selected_title(&self) -> Option<&str> {
        self.selected_index
            .and_then(|idx| self.items.get(idx))
            .map(|s| s.as_str())
    }

    pub fn select_index(&mut self, index: usize) -> VlcResult<()> {
        if index < self.items.len() {
            self.selected_index = Some(index);
            Ok(())
        } else {
            Err(VlcError::InvalidArg(format!(
                "popup index {index} out of range (len={})",
                self.items.len()
            )))
        }
    }
}

/// State representation for `NSBox` outlets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NsBoxState {
    pub title: String,
    pub content_hidden: bool,
    pub hidden: bool,
}

/// State representation for `NSView` outlets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NsViewState {
    pub identifier: String,
    pub hidden: bool,
}

/// State representation for `NSImageView` outlets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NsImageViewState {
    pub image_name: Option<String>,
    pub hidden: bool,
}

/// State representation for `NSWindow` sheet/panel outlets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NsWindowState {
    pub title: String,
    pub is_visible: bool,
    pub is_sheet: bool,
}

/// State representation for `NSTabView` outlets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NsTabViewState {
    pub tab_identifiers: Vec<String>,
    pub selected_tab_index: usize,
}

/// State representation for `NSMatrix` radio/cell matrix outlets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NsMatrixState {
    pub cell_titles: Vec<String>,
    pub selected_row: usize,
    pub enabled: bool,
}

/// State representation for `NSStepper` outlets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsStepperState {
    pub int_value: i32,
    pub min_value: i32,
    pub max_value: i32,
    pub increment: i32,
    pub enabled: bool,
}

impl Default for NsStepperState {
    fn default() -> Self {
        Self {
            int_value: 1,
            min_value: 1,
            max_value: 255,
            increment: 1,
            enabled: true,
        }
    }
}

/// Active destination selection mode in the main Convert & Save panel.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DestinationKind {
    #[default]
    None,
    File,
    Stream,
}

/// Stream transport mode toggled in the stream panel (`streamTypePopup` / `streamTypeToggle:`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StreamTransportType {
    #[default]
    Http,
    Rtp,
    Udp,
    Rtsp,
    Icecast,
}

/// Identifiers for the `IBAction` methods declared on `VLCConvertAndSaveWindowController`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConvertAndSaveAction {
    FinalizePanel,
    OpenMedia { path: Option<String> },
    SwitchProfile { index: usize },
    IWantAFile,
    IWantAStream,
    CancelDestination,
    BrowseFileDestination { selected_path: Option<String> },
    CustomizeProfile,
    CloseCustomizationSheet { apply_changes: bool },
    VideoSettingsChanged,
    AudioSettingsChanged,
    SubSettingsChanged,
    NewProfileAction { name: String },
    ShowStreamPanel,
    CloseStreamPanel { apply_changes: bool },
    StreamTypeToggle { transport: StreamTransportType },
    StreamAnnouncementToggle,
    SdpFileLocationSelector { sdp_path: Option<String> },
}

/// Trait mirroring the `IBAction` contract of `VLCConvertAndSaveWindowController`.
pub trait VlcConvertAndSaveActions {
    fn finalize_panel(&mut self) -> VlcResult<()>;
    fn open_media(&mut self, path: Option<&str>) -> VlcResult<()>;
    fn switch_profile(&mut self, index: usize) -> VlcResult<()>;
    fn i_want_a_file(&mut self);
    fn i_want_a_stream(&mut self);
    fn cancel_destination(&mut self);
    fn browse_file_destination(&mut self, selected_path: Option<&str>) -> VlcResult<()>;

    fn customize_profile(&mut self);
    fn close_customization_sheet(&mut self, apply_changes: bool);
    fn video_settings_changed(&mut self);
    fn audio_settings_changed(&mut self);
    fn sub_settings_changed(&mut self);
    fn new_profile_action(&mut self, name: &str) -> VlcResult<()>;

    fn show_stream_panel(&mut self);
    fn close_stream_panel(&mut self, apply_changes: bool);
    fn stream_type_toggle(&mut self, transport: StreamTransportType);
    fn stream_announcement_toggle(&mut self);
    fn sdp_file_location_selector(&mut self, sdp_path: Option<&str>) -> VlcResult<()>;
}

/// Pure-Rust representation of `VLCConvertAndSaveWindowController : NSWindowController`.
///
/// Field names preserve exact correspondence with every `@property` declared in
/// `VLCConvertAndSaveWindowController.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcConvertAndSaveWindowController {
    // -------------------------------------------------------------------------
    // Main panel outlets
    // -------------------------------------------------------------------------
    pub drop_box: VlcDragDropView,
    pub drop_label: NsTextFieldState,
    pub drop_image: VlcDropDisabledImageView,
    pub drop_button: NsButtonState,
    pub profile_label: NsTextFieldState,
    pub profile_popup: NsPopUpButtonState,
    pub customize_button: NsButtonState,

    pub destination_label: NsTextFieldState,
    pub destination_box: NsBoxState,

    pub destination_cancel_btn: NsButtonState,
    pub destination_stream_button: NsButtonState,
    pub destination_file_button: NsButtonState,

    pub ok_button: NsButtonState,

    pub dropin_view: NsViewState,
    pub dropin_icon: VlcDropDisabledImageView,
    pub dropin_media_label: NsTextFieldState,
    pub file_destination_view: NsViewState,
    pub file_destination_icon: NsImageViewState,
    pub file_destination_file_name: NsTextFieldState,
    pub file_destination_file_name_stub: NsTextFieldState,
    pub file_destination_browse_button: NsButtonState,
    pub stream_destination_view: NsViewState,
    pub stream_destination_url_label: NsTextFieldState,
    pub stream_destination_button: NsButtonState,

    // -------------------------------------------------------------------------
    // Customize panel outlets
    // -------------------------------------------------------------------------
    pub customize_panel: NsWindowState,
    pub customize_new_profile_button: NsButtonState,
    pub customize_cancel_button: NsButtonState,
    pub customize_ok_button: NsButtonState,
    pub customize_tab_view: NsTabViewState,
    pub customize_encap_matrix: NsMatrixState,

    // Customize panel: video
    pub customize_vid_checkbox: NsButtonState,
    pub customize_vid_keep_checkbox: NsButtonState,
    pub customize_vid_settings_box: NsBoxState,
    pub customize_vid_codec_label: NsTextFieldState,
    pub customize_vid_bitrate_label: NsTextFieldState,
    pub customize_vid_framerate_label: NsTextFieldState,
    pub customize_vid_resolution_box: NsBoxState,
    pub customize_vid_width_label: NsTextFieldState,
    pub customize_vid_height_label: NsTextFieldState,
    pub customize_vid_scale_label: NsTextFieldState,
    pub customize_vid_res_label: NsTextFieldState,
    pub customize_vid_codec_popup: NsPopUpButtonState,
    pub customize_vid_bitrate_field: NsTextFieldState,
    pub customize_vid_framerate_field: NsTextFieldState,
    pub customize_vid_width_field: NsTextFieldState,
    pub customize_vid_height_field: NsTextFieldState,
    pub customize_vid_scale_popup: NsPopUpButtonState,

    // Customize panel: audio
    pub customize_aud_checkbox: NsButtonState,
    pub customize_aud_keep_checkbox: NsButtonState,
    pub customize_aud_settings_box: NsBoxState,
    pub customize_aud_codec_label: NsTextFieldState,
    pub customize_aud_bitrate_label: NsTextFieldState,
    pub customize_aud_channels_label: NsTextFieldState,
    pub customize_aud_samplerate_label: NsTextFieldState,
    pub customize_aud_codec_popup: NsPopUpButtonState,
    pub customize_aud_bitrate_field: NsTextFieldState,
    pub customize_aud_channels_field: NsTextFieldState,
    pub customize_aud_samplerate_popup: NsPopUpButtonState,

    // Customize panel: subs
    pub customize_subs_checkbox: NsButtonState,
    pub customize_subs_overlay_checkbox: NsButtonState,
    pub customize_subs_popup: NsPopUpButtonState,

    // -------------------------------------------------------------------------
    // Stream panel outlets
    // -------------------------------------------------------------------------
    pub stream_panel: NsWindowState,
    pub stream_destination_label: NsTextFieldState,
    pub stream_type_label: NsTextFieldState,
    pub stream_address_label: NsTextFieldState,
    pub stream_type_popup: NsPopUpButtonState,
    pub stream_address_field: NsTextFieldState,
    pub stream_ttl_label: NsTextFieldState,
    pub stream_ttl_field: NsTextFieldState,
    pub stream_ttl_stepper: NsStepperState,
    pub stream_port_label: NsTextFieldState,
    pub stream_port_field: NsTextFieldState,
    pub stream_announcement_label: NsTextFieldState,
    pub stream_sap_checkbox: NsButtonState,
    pub stream_channel_label: NsTextFieldState,
    pub stream_channel_field: NsTextFieldState,
    pub stream_sdp_matrix: NsMatrixState,
    pub stream_sdp_file_browse_button: NsButtonState,
    pub stream_sdp_label: NsTextFieldState,
    pub stream_sdp_field: NsTextFieldState,
    pub stream_cancel_button: NsButtonState,
    pub stream_ok_button: NsButtonState,

    // -------------------------------------------------------------------------
    // Other properties
    // -------------------------------------------------------------------------
    pub popup_panel: VlcPopupPanelController,
    pub textfield_panel: VlcTextfieldPanelController,

    // -------------------------------------------------------------------------
    // Bindings for field / stepper combis (`int` in Objective-C header)
    // -------------------------------------------------------------------------
    pub vid_bitrate: i32,
    pub vid_framerate: i32,
    pub aud_bitrate: i32,
    pub aud_channels: i32,

    // -------------------------------------------------------------------------
    // Derived controller state
    // -------------------------------------------------------------------------
    pub active_destination: DestinationKind,
    pub active_stream_transport: StreamTransportType,
    pub finalized: bool,
}

impl Default for VlcConvertAndSaveWindowController {
    fn default() -> Self {
        Self {
            drop_box: VlcDragDropView::default(),
            drop_label: NsTextFieldState::new("Drop media here"),
            drop_image: VlcDropDisabledImageView::default(),
            drop_button: NsButtonState::new("Open media...", false),
            profile_label: NsTextFieldState::new("Choose Profile"),
            profile_popup: NsPopUpButtonState {
                items: vec![
                    "Video - H.264 + MP3 (MP4)".to_string(),
                    "Video - H.265 + MP3 (MP4)".to_string(),
                    "Audio - MP3".to_string(),
                ],
                selected_index: Some(0),
                enabled: true,
                hidden: false,
            },
            customize_button: NsButtonState::new("Customize...", false),

            destination_label: NsTextFieldState::new("Choose Destination"),
            destination_box: NsBoxState::default(),
            destination_cancel_btn: NsButtonState {
                title: "Cancel".to_string(),
                state_on: false,
                enabled: true,
                hidden: true,
            },
            destination_stream_button: NsButtonState::new("Stream...", false),
            destination_file_button: NsButtonState::new("Save as File...", false),

            ok_button: NsButtonState {
                title: "Save".to_string(),
                state_on: false,
                enabled: false,
                hidden: false,
            },

            dropin_view: NsViewState {
                identifier: "dropinView".to_string(),
                hidden: true,
            },
            dropin_icon: VlcDropDisabledImageView::default(),
            dropin_media_label: NsTextFieldState::default(),
            file_destination_view: NsViewState {
                identifier: "fileDestinationView".to_string(),
                hidden: true,
            },
            file_destination_icon: NsImageViewState::default(),
            file_destination_file_name: NsTextFieldState::default(),
            file_destination_file_name_stub: NsTextFieldState::new("Choose Destination..."),
            file_destination_browse_button: NsButtonState::new("Browse...", false),
            stream_destination_view: NsViewState {
                identifier: "streamDestinationView".to_string(),
                hidden: true,
            },
            stream_destination_url_label: NsTextFieldState::default(),
            stream_destination_button: NsButtonState::new("Setup Streaming...", false),

            customize_panel: NsWindowState {
                title: "Customize Profile".to_string(),
                is_visible: false,
                is_sheet: true,
            },
            customize_new_profile_button: NsButtonState::new("Save as New Profile...", false),
            customize_cancel_button: NsButtonState::new("Cancel", false),
            customize_ok_button: NsButtonState::new("Apply", false),
            customize_tab_view: NsTabViewState {
                tab_identifiers: vec![
                    "encapsulation".to_string(),
                    "video".to_string(),
                    "audio".to_string(),
                    "subtitles".to_string(),
                ],
                selected_tab_index: 0,
            },
            customize_encap_matrix: NsMatrixState {
                cell_titles: vec![
                    "MP4/MOV".to_string(),
                    "MPEG-TS".to_string(),
                    "WebM".to_string(),
                    "MKV".to_string(),
                    "Ogg".to_string(),
                ],
                selected_row: 0,
                enabled: true,
            },

            customize_vid_checkbox: NsButtonState::new("Video", true),
            customize_vid_keep_checkbox: NsButtonState::new("Keep original video track", false),
            customize_vid_settings_box: NsBoxState::default(),
            customize_vid_codec_label: NsTextFieldState::new("Codec"),
            customize_vid_bitrate_label: NsTextFieldState::new("Bitrate"),
            customize_vid_framerate_label: NsTextFieldState::new("Frame Rate"),
            customize_vid_resolution_box: NsBoxState::default(),
            customize_vid_width_label: NsTextFieldState::new("Width"),
            customize_vid_height_label: NsTextFieldState::new("Height"),
            customize_vid_scale_label: NsTextFieldState::new("Scale"),
            customize_vid_res_label: NsTextFieldState::new("Resolution"),
            customize_vid_codec_popup: NsPopUpButtonState {
                items: vec!["H-264".to_string(), "H-265".to_string(), "VP8".to_string()],
                selected_index: Some(0),
                enabled: true,
                hidden: false,
            },
            customize_vid_bitrate_field: NsTextFieldState::new("0"),
            customize_vid_framerate_field: NsTextFieldState::new("0"),
            customize_vid_width_field: NsTextFieldState::new("0"),
            customize_vid_height_field: NsTextFieldState::new("0"),
            customize_vid_scale_popup: NsPopUpButtonState {
                items: vec!["Auto".to_string(), "1".to_string(), "0.5".to_string()],
                selected_index: Some(0),
                enabled: true,
                hidden: false,
            },

            customize_aud_checkbox: NsButtonState::new("Audio", true),
            customize_aud_keep_checkbox: NsButtonState::new("Keep original audio track", false),
            customize_aud_settings_box: NsBoxState::default(),
            customize_aud_codec_label: NsTextFieldState::new("Codec"),
            customize_aud_bitrate_label: NsTextFieldState::new("Bitrate"),
            customize_aud_channels_label: NsTextFieldState::new("Channels"),
            customize_aud_samplerate_label: NsTextFieldState::new("Sample Rate"),
            customize_aud_codec_popup: NsPopUpButtonState {
                items: vec!["MP3".to_string(), "MPEG 4 Audio (AAC)".to_string(), "Opus".to_string()],
                selected_index: Some(0),
                enabled: true,
                hidden: false,
            },
            customize_aud_bitrate_field: NsTextFieldState::new("128"),
            customize_aud_channels_field: NsTextFieldState::new("2"),
            customize_aud_samplerate_popup: NsPopUpButtonState {
                items: vec!["44100 Hz".to_string(), "48000 Hz".to_string()],
                selected_index: Some(0),
                enabled: true,
                hidden: false,
            },

            customize_subs_checkbox: NsButtonState::new("Subtitles", false),
            customize_subs_overlay_checkbox: NsButtonState::new(
                "Overlay subtitles on the video",
                false,
            ),
            customize_subs_popup: NsPopUpButtonState {
                items: vec!["DVB subtitle".to_string(), "T.140".to_string()],
                selected_index: Some(0),
                enabled: false,
                hidden: false,
            },

            stream_panel: NsWindowState {
                title: "Stream Output".to_string(),
                is_visible: false,
                is_sheet: true,
            },
            stream_destination_label: NsTextFieldState::new("Destination"),
            stream_type_label: NsTextFieldState::new("Type"),
            stream_address_label: NsTextFieldState::new("Address"),
            stream_type_popup: NsPopUpButtonState {
                items: vec![
                    "HTTP".to_string(),
                    "RTP".to_string(),
                    "UDP".to_string(),
                    "RTSP".to_string(),
                    "Icecast".to_string(),
                ],
                selected_index: Some(0),
                enabled: true,
                hidden: false,
            },
            stream_address_field: NsTextFieldState::new("0.0.0.0"),
            stream_ttl_label: NsTextFieldState::new("TTL"),
            stream_ttl_field: NsTextFieldState::new("1"),
            stream_ttl_stepper: NsStepperState::default(),
            stream_port_label: NsTextFieldState::new("Port"),
            stream_port_field: NsTextFieldState::new("8080"),
            stream_announcement_label: NsTextFieldState::new("Stream Announcement"),
            stream_sap_checkbox: NsButtonState::new("SAP announce", false),
            stream_channel_label: NsTextFieldState::new("Channel Name"),
            stream_channel_field: NsTextFieldState::default(),
            stream_sdp_matrix: NsMatrixState {
                cell_titles: vec![
                    "HTTP".to_string(),
                    "RTSP".to_string(),
                    "File".to_string(),
                ],
                selected_row: 0,
                enabled: false,
            },
            stream_sdp_file_browse_button: NsButtonState {
                title: "Browse...".to_string(),
                state_on: false,
                enabled: false,
                hidden: false,
            },
            stream_sdp_label: NsTextFieldState::new("SDP URL"),
            stream_sdp_field: NsTextFieldState::default(),
            stream_cancel_button: NsButtonState::new("Cancel", false),
            stream_ok_button: NsButtonState::new("Apply", false),

            popup_panel: VlcPopupPanelController::default(),
            textfield_panel: VlcTextfieldPanelController::default(),

            vid_bitrate: 0,
            vid_framerate: 0,
            aud_bitrate: 128,
            aud_channels: 2,

            active_destination: DestinationKind::None,
            active_stream_transport: StreamTransportType::Http,
            finalized: false,
        }
    }
}

impl VlcConvertAndSaveWindowController {
    /// Creates a new `VlcConvertAndSaveWindowController` with default Cocoa outlet state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Dispatches a `ConvertAndSaveAction` command.
    pub fn dispatch(&mut self, action: ConvertAndSaveAction) -> VlcResult<()> {
        match action {
            ConvertAndSaveAction::FinalizePanel => self.finalize_panel(),
            ConvertAndSaveAction::OpenMedia { path } => self.open_media(path.as_deref()),
            ConvertAndSaveAction::SwitchProfile { index } => self.switch_profile(index),
            ConvertAndSaveAction::IWantAFile => {
                self.i_want_a_file();
                Ok(())
            }
            ConvertAndSaveAction::IWantAStream => {
                self.i_want_a_stream();
                Ok(())
            }
            ConvertAndSaveAction::CancelDestination => {
                self.cancel_destination();
                Ok(())
            }
            ConvertAndSaveAction::BrowseFileDestination { selected_path } => {
                self.browse_file_destination(selected_path.as_deref())
            }
            ConvertAndSaveAction::CustomizeProfile => {
                self.customize_profile();
                Ok(())
            }
            ConvertAndSaveAction::CloseCustomizationSheet { apply_changes } => {
                self.close_customization_sheet(apply_changes);
                Ok(())
            }
            ConvertAndSaveAction::VideoSettingsChanged => {
                self.video_settings_changed();
                Ok(())
            }
            ConvertAndSaveAction::AudioSettingsChanged => {
                self.audio_settings_changed();
                Ok(())
            }
            ConvertAndSaveAction::SubSettingsChanged => {
                self.sub_settings_changed();
                Ok(())
            }
            ConvertAndSaveAction::NewProfileAction { name } => self.new_profile_action(&name),
            ConvertAndSaveAction::ShowStreamPanel => {
                self.show_stream_panel();
                Ok(())
            }
            ConvertAndSaveAction::CloseStreamPanel { apply_changes } => {
                self.close_stream_panel(apply_changes);
                Ok(())
            }
            ConvertAndSaveAction::StreamTypeToggle { transport } => {
                self.stream_type_toggle(transport);
                Ok(())
            }
            ConvertAndSaveAction::StreamAnnouncementToggle => {
                self.stream_announcement_toggle();
                Ok(())
            }
            ConvertAndSaveAction::SdpFileLocationSelector { sdp_path } => {
                self.sdp_file_location_selector(sdp_path.as_deref())
            }
        }
    }

    fn update_ok_button_readiness(&mut self) {
        let has_media = !self.dropin_media_label.string_value.is_empty();
        let has_dest = match self.active_destination {
            DestinationKind::None => false,
            DestinationKind::File => !self.file_destination_file_name.string_value.is_empty(),
            DestinationKind::Stream => !self.stream_destination_url_label.string_value.is_empty(),
        };
        self.ok_button.enabled = has_media && has_dest;
    }

    fn format_stream_url(&self) -> String {
        let scheme = match self.active_stream_transport {
            StreamTransportType::Http => "http",
            StreamTransportType::Rtp => "rtp",
            StreamTransportType::Udp => "udp",
            StreamTransportType::Rtsp => "rtsp",
            StreamTransportType::Icecast => "shout",
        };
        let addr = if self.stream_address_field.string_value.is_empty() {
            "0.0.0.0"
        } else {
            self.stream_address_field.string_value.as_str()
        };
        let port = if self.stream_port_field.string_value.is_empty() {
            "8080"
        } else {
            self.stream_port_field.string_value.as_str()
        };
        format!("{scheme}://{addr}:{port}")
    }
}

impl VlcConvertAndSaveActions for VlcConvertAndSaveWindowController {
    fn finalize_panel(&mut self) -> VlcResult<()> {
        if self.dropin_media_label.string_value.is_empty() {
            return Err(VlcError::InvalidArg("no input media selected".to_string()));
        }
        match self.active_destination {
            DestinationKind::None => {
                return Err(VlcError::InvalidArg(
                    "no output destination selected".to_string(),
                ));
            }
            DestinationKind::File if self.file_destination_file_name.string_value.is_empty() => {
                return Err(VlcError::InvalidArg(
                    "output file path is empty".to_string(),
                ));
            }
            DestinationKind::Stream
                if self.stream_destination_url_label.string_value.is_empty() =>
            {
                return Err(VlcError::InvalidArg(
                    "stream destination URL is empty".to_string(),
                ));
            }
            _ => {}
        }
        self.finalized = true;
        Ok(())
    }

    fn open_media(&mut self, path: Option<&str>) -> VlcResult<()> {
        let Some(media_path) = path.map(str::trim).filter(|p| !p.is_empty()) else {
            return Err(VlcError::InvalidArg("empty media path".to_string()));
        };
        self.drop_box.accepted_drop_paths.push(media_path.to_string());
        self.dropin_media_label.string_value = media_path.to_string();
        self.dropin_view.hidden = false;
        self.finalized = false;
        self.update_ok_button_readiness();
        Ok(())
    }

    fn switch_profile(&mut self, index: usize) -> VlcResult<()> {
        self.profile_popup.select_index(index)?;
        self.finalized = false;
        Ok(())
    }

    fn i_want_a_file(&mut self) {
        self.active_destination = DestinationKind::File;
        self.destination_cancel_btn.hidden = false;
        self.destination_file_button.hidden = true;
        self.destination_stream_button.hidden = true;
        self.file_destination_view.hidden = false;
        self.stream_destination_view.hidden = true;
        self.ok_button.title = "Save".to_string();
        self.update_ok_button_readiness();
    }

    fn i_want_a_stream(&mut self) {
        self.active_destination = DestinationKind::Stream;
        self.destination_cancel_btn.hidden = false;
        self.destination_file_button.hidden = true;
        self.destination_stream_button.hidden = true;
        self.file_destination_view.hidden = true;
        self.stream_destination_view.hidden = false;
        self.ok_button.title = "Stream".to_string();
        self.update_ok_button_readiness();
    }

    fn cancel_destination(&mut self) {
        self.active_destination = DestinationKind::None;
        self.destination_cancel_btn.hidden = true;
        self.destination_file_button.hidden = false;
        self.destination_stream_button.hidden = false;
        self.file_destination_view.hidden = true;
        self.stream_destination_view.hidden = true;
        self.ok_button.enabled = false;
    }

    fn browse_file_destination(&mut self, selected_path: Option<&str>) -> VlcResult<()> {
        let Some(path) = selected_path.map(str::trim).filter(|p| !p.is_empty()) else {
            return Err(VlcError::InvalidArg(
                "no destination file path provided".to_string(),
            ));
        };
        self.file_destination_file_name.string_value = path.to_string();
        self.file_destination_file_name_stub.hidden = true;
        self.update_ok_button_readiness();
        Ok(())
    }

    fn customize_profile(&mut self) {
        self.customize_panel.is_visible = true;
        self.video_settings_changed();
        self.audio_settings_changed();
        self.sub_settings_changed();
    }

    fn close_customization_sheet(&mut self, apply_changes: bool) {
        self.customize_panel.is_visible = false;
        if apply_changes {
            self.vid_bitrate = self
                .customize_vid_bitrate_field
                .string_value
                .trim()
                .parse::<i32>()
                .unwrap_or(self.vid_bitrate);
            self.vid_framerate = self
                .customize_vid_framerate_field
                .string_value
                .trim()
                .parse::<i32>()
                .unwrap_or(self.vid_framerate);
            self.aud_bitrate = self
                .customize_aud_bitrate_field
                .string_value
                .trim()
                .parse::<i32>()
                .unwrap_or(self.aud_bitrate);
            self.aud_channels = self
                .customize_aud_channels_field
                .string_value
                .trim()
                .parse::<i32>()
                .unwrap_or(self.aud_channels);
        }
    }

    fn video_settings_changed(&mut self) {
        let video_enabled = self.customize_vid_checkbox.state_on;
        let keep_original = self.customize_vid_keep_checkbox.state_on;
        let transcode_enabled = video_enabled && !keep_original;

        self.customize_vid_keep_checkbox.enabled = video_enabled;
        self.customize_vid_codec_popup.enabled = transcode_enabled;
        self.customize_vid_bitrate_field.enabled = transcode_enabled;
        self.customize_vid_framerate_field.enabled = transcode_enabled;
        self.customize_vid_width_field.enabled = transcode_enabled;
        self.customize_vid_height_field.enabled = transcode_enabled;
        self.customize_vid_scale_popup.enabled = transcode_enabled;
    }

    fn audio_settings_changed(&mut self) {
        let audio_enabled = self.customize_aud_checkbox.state_on;
        let keep_original = self.customize_aud_keep_checkbox.state_on;
        let transcode_enabled = audio_enabled && !keep_original;

        self.customize_aud_keep_checkbox.enabled = audio_enabled;
        self.customize_aud_codec_popup.enabled = transcode_enabled;
        self.customize_aud_bitrate_field.enabled = transcode_enabled;
        self.customize_aud_channels_field.enabled = transcode_enabled;
        self.customize_aud_samplerate_popup.enabled = transcode_enabled;
    }

    fn sub_settings_changed(&mut self) {
        let subs_enabled = self.customize_subs_checkbox.state_on;
        let overlay = self.customize_subs_overlay_checkbox.state_on;

        self.customize_subs_overlay_checkbox.enabled = subs_enabled;
        self.customize_subs_popup.enabled = subs_enabled && !overlay;
    }

    fn new_profile_action(&mut self, name: &str) -> VlcResult<()> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(VlcError::InvalidArg("profile name cannot be empty".to_string()));
        }
        self.textfield_panel.text_value = trimmed.to_string();
        self.profile_popup.items.push(trimmed.to_string());
        self.profile_popup.selected_index = Some(self.profile_popup.items.len() - 1);
        Ok(())
    }

    fn show_stream_panel(&mut self) {
        self.stream_panel.is_visible = true;
    }

    fn close_stream_panel(&mut self, apply_changes: bool) {
        self.stream_panel.is_visible = false;
        if apply_changes {
            self.stream_destination_url_label.string_value = self.format_stream_url();
            self.update_ok_button_readiness();
        }
    }

    fn stream_type_toggle(&mut self, transport: StreamTransportType) {
        self.active_stream_transport = transport;
        let index = match transport {
            StreamTransportType::Http => 0,
            StreamTransportType::Rtp => 1,
            StreamTransportType::Udp => 2,
            StreamTransportType::Rtsp => 3,
            StreamTransportType::Icecast => 4,
        };
        let _ = self.stream_type_popup.select_index(index);

        let rtp_or_udp = matches!(
            transport,
            StreamTransportType::Rtp | StreamTransportType::Udp
        );
        self.stream_ttl_field.enabled = rtp_or_udp;
        self.stream_ttl_stepper.enabled = rtp_or_udp;
        self.stream_sap_checkbox.enabled = matches!(transport, StreamTransportType::Rtp | StreamTransportType::Udp);
        self.stream_announcement_toggle();
    }

    fn stream_announcement_toggle(&mut self) {
        let announce = self.stream_sap_checkbox.enabled && self.stream_sap_checkbox.state_on;
        self.stream_channel_field.enabled = announce;
        self.stream_sdp_matrix.enabled = announce;
        self.stream_sdp_field.enabled = announce;
        self.stream_sdp_file_browse_button.enabled = announce && self.stream_sdp_matrix.selected_row == 2;
    }

    fn sdp_file_location_selector(&mut self, sdp_path: Option<&str>) -> VlcResult<()> {
        let Some(path) = sdp_path.map(str::trim).filter(|p| !p.is_empty()) else {
            return Err(VlcError::InvalidArg("empty SDP file path".to_string()));
        };
        self.stream_sdp_field.string_value = path.to_string();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_controller_initializes_all_bindings_and_hidden_destinations() {
        let ctrl = VlcConvertAndSaveWindowController::new();
        assert_eq!(ctrl.active_destination, DestinationKind::None);
        assert_eq!(ctrl.aud_bitrate, 128);
        assert_eq!(ctrl.aud_channels, 2);
        assert!(!ctrl.ok_button.enabled);
        assert!(ctrl.file_destination_view.hidden);
        assert!(ctrl.stream_destination_view.hidden);
    }

    #[test]
    fn file_destination_flow_enables_ok_and_finalizes() {
        let mut ctrl = VlcConvertAndSaveWindowController::new();
        assert!(ctrl.finalize_panel().is_err());

        ctrl.open_media(Some("/tmp/input.mkv")).unwrap();
        ctrl.i_want_a_file();
        assert!(!ctrl.file_destination_view.hidden);
        assert!(!ctrl.ok_button.enabled);

        ctrl.browse_file_destination(Some("/tmp/output.mp4")).unwrap();
        assert!(ctrl.ok_button.enabled);

        ctrl.finalize_panel().unwrap();
        assert!(ctrl.finalized);

        ctrl.cancel_destination();
        assert_eq!(ctrl.active_destination, DestinationKind::None);
        assert!(!ctrl.ok_button.enabled);
    }

    #[test]
    fn customize_panel_updates_codec_enables_and_bindings() {
        let mut ctrl = VlcConvertAndSaveWindowController::new();
        ctrl.customize_profile();
        assert!(ctrl.customize_panel.is_visible);
        assert!(ctrl.customize_vid_codec_popup.enabled);

        ctrl.customize_vid_keep_checkbox.state_on = true;
        ctrl.video_settings_changed();
        assert!(!ctrl.customize_vid_codec_popup.enabled);

        ctrl.customize_subs_checkbox.state_on = true;
        ctrl.customize_subs_overlay_checkbox.state_on = false;
        ctrl.sub_settings_changed();
        assert!(ctrl.customize_subs_popup.enabled);

        ctrl.customize_vid_bitrate_field.string_value = "2500".to_string();
        ctrl.customize_aud_channels_field.string_value = "6".to_string();
        ctrl.close_customization_sheet(true);
        assert!(!ctrl.customize_panel.is_visible);
        assert_eq!(ctrl.vid_bitrate, 2500);
        assert_eq!(ctrl.aud_channels, 6);
    }

    #[test]
    fn stream_panel_toggles_and_formats_url() {
        let mut ctrl = VlcConvertAndSaveWindowController::new();
        ctrl.open_media(Some("/tmp/movie.mp4")).unwrap();
        ctrl.i_want_a_stream();
        ctrl.show_stream_panel();
        assert!(ctrl.stream_panel.is_visible);

        ctrl.stream_type_toggle(StreamTransportType::Rtp);
        ctrl.stream_address_field.string_value = "239.255.1.1".to_string();
        ctrl.stream_port_field.string_value = "5004".to_string();
        ctrl.stream_sap_checkbox.state_on = true;
        ctrl.stream_sdp_matrix.selected_row = 2;
        ctrl.stream_announcement_toggle();
        assert!(ctrl.stream_sdp_file_browse_button.enabled);

        ctrl.sdp_file_location_selector(Some("/tmp/stream.sdp")).unwrap();
        assert_eq!(ctrl.stream_sdp_field.string_value, "/tmp/stream.sdp");

        ctrl.close_stream_panel(true);
        assert!(!ctrl.stream_panel.is_visible);
        assert_eq!(
            ctrl.stream_destination_url_label.string_value,
            "rtp://239.255.1.1:5004"
        );
        assert!(ctrl.ok_button.enabled);
    }
}
