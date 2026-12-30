//! Pure-Rust port of `modules/gui/macosx/windows/convertandsave/VLCOutput.h`
//! from `videolan/vlc`.
//!
//! Copyright (C) 2002-2015 VLC authors and VideoLAN
//! Authors: Jon Lech Johansen, Christophe Massiot, Derk-Jan Hartman,
//!          Felix Paul Kühne
//! License: GPL-2.0-or-later (per upstream `VLCOutput.h`).
//!
//! This module provides self-contained pure-Rust representations of the
//! Objective-C `@interface VLCOutput : NSObject` declaration, all declared
//! `IBOutlet` UI controls, the readonly `soutMRL` output MRL array, and the
//! `IBAction` control interface for the macOS Streaming/Transcoding Output sheet.

use crate::prelude::*;

/// Default encapsulation muxer titles populated in `muxSelectorPopup`.
pub const DEFAULT_MUXERS: &[&str] = &[
    "MPEG TS",
    "MPEG PS",
    "MPEG 1",
    "Ogg",
    "AVI",
    "ASF",
    "MPEG 4",
    "Quicktime",
    "Raw",
];

/// Default audio channel count choices populated in `transcodeAudioChannelsComboBox`.
pub const DEFAULT_AUDIO_CHANNELS: &[&str] = &["1", "2", "4", "6"];

/// Default audio bitrate choices (kb/s) populated in `transcodeAudioBitrateComboBox`.
pub const DEFAULT_AUDIO_BITRATES: &[&str] =
    &["16", "32", "64", "96", "128", "192", "256", "512"];

/// Default video bitrate choices (kb/s) populated in `transcodeVideoBitrateComboBox`.
pub const DEFAULT_VIDEO_BITRATES: &[&str] = &[
    "16", "32", "64", "96", "128", "192", "256", "384", "512", "768", "1024", "2048", "3072",
];

/// Default video scale choices populated in `transcodeVideoScaleComboBox`.
pub const DEFAULT_VIDEO_SCALES: &[&str] =
    &["0.25", "0.5", "0.75", "1", "1.25", "1.5", "1.75", "2"];

/// Default audio codec FourCC-style titles populated in `transcodeAudioSelectorPopup`.
pub const DEFAULT_AUDIO_CODECS: &[&str] = &["mpga", "mp3 ", "mp4a", "a52 ", "vorb", "flac", "spx "];

/// Default video codec FourCC-style titles populated in `transcodeVideoSelectorPopup`.
pub const DEFAULT_VIDEO_CODECS: &[&str] = &[
    "mp1v", "mp2v", "mp4v", "DIV1", "DIV2", "DIV3", "h263", "h264", "WMV1", "WMV2", "MJPG", "theo",
];

/// Default stream transport titles populated in `streamTypePopup`.
pub const DEFAULT_STREAM_TYPES: &[&str] = &["HTTP", "MMSH", "UDP", "RTP"];

/// State representation for `NSPanel` sheet outlets (`outputSheet`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NsPanelState {
    pub title: String,
    pub is_visible: bool,
    pub is_sheet: bool,
}

/// State representation for `NSButton` outlets (push buttons and checkboxes).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NsButtonState {
    pub title: String,
    pub state_on: bool,
    pub enabled: bool,
}

impl NsButtonState {
    pub fn new(title: impl Into<String>, state_on: bool, enabled: bool) -> Self {
        Self {
            title: title.into(),
            state_on,
            enabled,
        }
    }
}

/// State representation for `NSBox` outlets (`optionsBox`, `transcodeBox`, `miscBox`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NsBoxState {
    pub title: String,
}

impl NsBoxState {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
        }
    }
}

/// State representation for `NSMatrix` radio-button matrices (`outputMethodMatrix`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NsMatrixState {
    pub cell_titles: Vec<String>,
    pub selected_row: usize,
    pub enabled: bool,
}

impl NsMatrixState {
    pub fn selected_title(&self) -> Option<&str> {
        self.cell_titles.get(self.selected_row).map(|s| s.as_str())
    }

    pub fn select_row(&mut self, row: usize) -> VlcResult<()> {
        if row < self.cell_titles.len() {
            self.selected_row = row;
            Ok(())
        } else {
            Err(VlcError::InvalidArg(format!(
                "matrix row {row} out of range (len={})",
                self.cell_titles.len()
            )))
        }
    }
}

/// State representation for `NSTextField` outlets (editable fields and labels).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NsTextFieldState {
    pub string_value: String,
    pub enabled: bool,
}

impl NsTextFieldState {
    pub fn new(value: impl Into<String>, enabled: bool) -> Self {
        Self {
            string_value: value.into(),
            enabled,
        }
    }

    pub fn int_value(&self) -> i32 {
        self.string_value.trim().parse::<i32>().unwrap_or(0)
    }

    pub fn set_int_value(&mut self, val: i32) {
        self.string_value = val.to_string();
    }
}

/// State representation for `NSStepper` outlets (`streamPortStepper`, `streamTTLStepper`).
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
            int_value: 0,
            min_value: 0,
            max_value: i32::MAX,
            increment: 1,
            enabled: false,
        }
    }
}

impl NsStepperState {
    pub fn new(int_value: i32, min_value: i32, max_value: i32, enabled: bool) -> Self {
        Self {
            int_value: int_value.clamp(min_value, max_value),
            min_value,
            max_value,
            increment: 1,
            enabled,
        }
    }

    pub fn set_int_value(&mut self, val: i32) {
        self.int_value = val.clamp(self.min_value, self.max_value);
    }

    pub fn step_by(&mut self, delta: i32) {
        let next = self.int_value.saturating_add(delta.saturating_mul(self.increment));
        self.int_value = next.clamp(self.min_value, self.max_value);
    }
}

/// Menu item inside an `NSPopUpButton` with independent enablement (`setAutoenablesItems:NO`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsPopUpItem {
    pub title: String,
    pub enabled: bool,
}

impl NsPopUpItem {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            enabled: true,
        }
    }
}

/// State representation for `NSPopUpButton` outlets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NsPopUpButtonState {
    pub items: Vec<NsPopUpItem>,
    pub selected_index: Option<usize>,
    pub enabled: bool,
    pub autoenables_items: bool,
}

impl NsPopUpButtonState {
    pub fn from_titles(titles: &[&str], enabled: bool) -> Self {
        let items: Vec<NsPopUpItem> = titles.iter().map(|&t| NsPopUpItem::new(t)).collect();
        let selected_index = if items.is_empty() { None } else { Some(0) };
        Self {
            items,
            selected_index,
            enabled,
            autoenables_items: true,
        }
    }

    pub fn selected_title(&self) -> Option<&str> {
        self.selected_index
            .and_then(|idx| self.items.get(idx))
            .map(|item| item.title.as_str())
    }

    pub fn selected_item_enabled(&self) -> bool {
        self.selected_index
            .and_then(|idx| self.items.get(idx))
            .is_some_and(|item| item.enabled)
    }

    pub fn set_item_enabled(&mut self, index: usize, enabled: bool) -> VlcResult<()> {
        let Some(item) = self.items.get_mut(index) else {
            return Err(VlcError::InvalidArg(format!(
                "popup index {index} out of range (len={})",
                self.items.len()
            )));
        };
        item.enabled = enabled;
        Ok(())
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

/// State representation for `NSComboBox` outlets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NsComboBoxState {
    pub items: Vec<String>,
    pub string_value: String,
    pub enabled: bool,
}

impl NsComboBoxState {
    pub fn from_values(values: &[&str], default_value: &str, enabled: bool) -> Self {
        Self {
            items: values.iter().map(|&v| v.to_string()).collect(),
            string_value: default_value.to_string(),
            enabled,
        }
    }

    pub fn select_item_with_object_value(&mut self, value: &str) -> VlcResult<()> {
        if self.items.iter().any(|item| item == value) {
            self.string_value = value.to_string();
            Ok(())
        } else {
            Err(VlcError::NotFound(format!(
                "combo box value {value:?} not in item list"
            )))
        }
    }
}

/// Output method selected in `outputMethodMatrix`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OutputMethod {
    #[default]
    File,
    Stream,
}

/// Stream protocol selected in `streamTypePopup`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StreamType {
    #[default]
    Http,
    Mmsh,
    Udp,
    Rtp,
}

impl StreamType {
    pub const fn as_title(self) -> &'static str {
        match self {
            Self::Http => "HTTP",
            Self::Mmsh => "MMSH",
            Self::Udp => "UDP",
            Self::Rtp => "RTP",
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::Http => 0,
            Self::Mmsh => 1,
            Self::Udp => 2,
            Self::Rtp => 3,
        }
    }
}

/// Encapsulation muxer selected in `muxSelectorPopup`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MuxMethod {
    #[default]
    MpegTs,
    MpegPs,
    Mpeg1,
    Ogg,
    Avi,
    Asf,
    Mpeg4,
    Quicktime,
    Raw,
}

impl MuxMethod {
    pub fn from_title(title: &str) -> Self {
        match title {
            "AVI" => Self::Avi,
            "Ogg" => Self::Ogg,
            "MPEG PS" => Self::MpegPs,
            "MPEG 4" => Self::Mpeg4,
            "MPEG 1" => Self::Mpeg1,
            "Quicktime" => Self::Quicktime,
            "ASF" => Self::Asf,
            "Raw" => Self::Raw,
            _ => Self::MpegTs,
        }
    }

    pub const fn as_sout_mux(self) -> &'static str {
        match self {
            Self::Avi => "avi",
            Self::Ogg => "ogg",
            Self::MpegPs => "ps",
            Self::Mpeg4 => "mp4",
            Self::Mpeg1 => "mpeg1",
            Self::Quicktime => "mov",
            Self::Asf => "asf",
            Self::Raw => "raw",
            Self::MpegTs => "ts",
        }
    }

    pub const fn as_file_extension(self) -> &'static str {
        match self {
            Self::MpegPs => "vob",
            Self::Mpeg1 => "mpg",
            Self::Avi => "avi",
            Self::Asf => "asf",
            Self::Ogg => "ogm",
            Self::Mpeg4 => "mp4",
            Self::Quicktime => "mov",
            Self::Raw => "raw",
            Self::MpegTs => "ts",
        }
    }
}

/// Announcement checkbox that triggered `announceChanged:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AnnounceSource {
    Sap,
    Rtsp,
    Http,
    File,
}

/// Command enum mirroring the `IBAction` methods declared on `VLCOutput`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputAction {
    OutputCloseSheet,
    OutputMethodChanged,
    OutputInfoChanged,
    OutputFileBrowse { selected_path: Option<String> },
    StreamPortStepperChanged,
    StreamTtlStepperChanged,
    TranscodeChanged,
    TranscodeInfoChanged,
    AnnounceChanged { source: Option<AnnounceSource> },
}

/// Trait mirroring the `IBAction` selector contract of `VLCOutput`.
pub trait VlcOutputActions {
    fn output_close_sheet(&mut self);
    fn output_method_changed(&mut self);
    fn output_info_changed(&mut self);
    fn output_file_browse(&mut self, selected_path: Option<&str>) -> VlcResult<String>;
    fn stream_port_stepper_changed(&mut self);
    fn stream_ttl_stepper_changed(&mut self);
    fn transcode_changed(&mut self);
    fn transcode_info_changed(&mut self);
    fn announce_changed(&mut self, source: Option<AnnounceSource>);
}

/// Pure-Rust representation of `@interface VLCOutput : NSObject`.
///
/// Every `@property` from `VLCOutput.h` is represented with exact 1-to-1
/// field correspondence and default state matching `awakeFromNib`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcOutput {
    pub output_sheet: NsPanelState,
    pub ok_button: NsButtonState,

    pub options_box: NsBoxState,
    pub display_on_local_screen_checkbox: NsButtonState,
    pub output_method_matrix: NsMatrixState,
    pub file_text_field: NsTextFieldState,
    pub dump_checkbox: NsButtonState,
    pub browse_button: NsButtonState,
    pub stream_address_text_field: NsTextFieldState,
    pub stream_address_label: NsTextFieldState,
    pub stream_port_text_field: NsTextFieldState,
    pub stream_port_stepper: NsStepperState,
    pub stream_port_label: NsTextFieldState,
    pub stream_ttl_text_field: NsTextFieldState,
    pub stream_ttl_stepper: NsStepperState,
    pub stream_ttl_label: NsTextFieldState,
    pub stream_type_popup: NsPopUpButtonState,
    pub stream_type_label: NsTextFieldState,

    pub mux_label: NsTextFieldState,
    pub mux_selector_popup: NsPopUpButtonState,

    pub transcode_box: NsBoxState,
    pub transcode_audio_bitrate_combo_box: NsComboBoxState,
    pub transcode_audio_bitrate_label: NsTextFieldState,
    pub transcode_audio_channels_combo_box: NsComboBoxState,
    pub transcode_audio_channels_label: NsTextFieldState,
    pub transcode_audio_checkbox: NsButtonState,
    pub transcode_audio_selector_popup: NsPopUpButtonState,
    pub transcode_video_bitrate_combo_box: NsComboBoxState,
    pub transcode_video_bitrate_label: NsTextFieldState,
    pub transcode_video_scale_combo_box: NsComboBoxState,
    pub transcode_video_scale_label: NsTextFieldState,
    pub transcode_video_checkbox: NsButtonState,
    pub transcode_video_selector_popup: NsPopUpButtonState,

    pub misc_box: NsBoxState,
    pub sap_checkbox: NsButtonState,
    pub channel_name_text_field: NsTextFieldState,
    pub channel_name_label: NsTextFieldState,

    pub sdp_url_text_field: NsTextFieldState,
    pub sdp_url_label: NsTextFieldState,
    pub rtsp_checkbox: NsButtonState,
    pub http_checkbox: NsButtonState,
    pub file_checkbox: NsButtonState,

    /// Backing store for `@property (readonly) NSArray<NSString *> *soutMRL`.
    sout_mrl: Vec<String>,
    /// Current `transcode{...}:` prefix computed by `transcode_info_changed`.
    transcode_string: String,
    /// Last TTL persisted via `TTLChanged:` (`config_PutInt("ttl", ...)`).
    ttl_config_value: i32,
}

impl Default for VlcOutput {
    fn default() -> Self {
        let mut mux_selector_popup = NsPopUpButtonState::from_titles(DEFAULT_MUXERS, true);
        mux_selector_popup.autoenables_items = false;

        let mut output = Self {
            output_sheet: NsPanelState {
                title: "Streaming and Transcoding Options".to_string(),
                is_visible: false,
                is_sheet: true,
            },
            ok_button: NsButtonState::new("OK", false, true),

            options_box: NsBoxState::new("Streaming and Transcoding Options"),
            display_on_local_screen_checkbox: NsButtonState::new(
                "Display the stream locally",
                false,
                true,
            ),
            output_method_matrix: NsMatrixState {
                cell_titles: vec!["File".to_string(), "Stream".to_string()],
                selected_row: 0,
                enabled: true,
            },
            file_text_field: NsTextFieldState::new("", true),
            dump_checkbox: NsButtonState::new("Dump raw input", false, true),
            browse_button: NsButtonState::new("Browse...", true, true),
            stream_address_text_field: NsTextFieldState::new("", false),
            stream_address_label: NsTextFieldState::new("Address", true),
            stream_port_text_field: NsTextFieldState::new("1234", false),
            stream_port_stepper: NsStepperState::new(1234, 1, 65535, false),
            stream_port_label: NsTextFieldState::new("Port", true),
            stream_ttl_text_field: NsTextFieldState::new("1", false),
            stream_ttl_stepper: NsStepperState::new(1, 1, 255, false),
            stream_ttl_label: NsTextFieldState::new("TTL", true),
            stream_type_popup: NsPopUpButtonState::from_titles(DEFAULT_STREAM_TYPES, false),
            stream_type_label: NsTextFieldState::new("Type", true),

            mux_label: NsTextFieldState::new("Encapsulation Method", true),
            mux_selector_popup,

            transcode_box: NsBoxState::new("Transcoding options"),
            transcode_audio_bitrate_combo_box: NsComboBoxState::from_values(
                DEFAULT_AUDIO_BITRATES,
                "128",
                false,
            ),
            transcode_audio_bitrate_label: NsTextFieldState::new("Bitrate (kb/s)", true),
            transcode_audio_channels_combo_box: NsComboBoxState::from_values(
                DEFAULT_AUDIO_CHANNELS,
                "",
                false,
            ),
            transcode_audio_channels_label: NsTextFieldState::new("Channels", true),
            transcode_audio_checkbox: NsButtonState::new("Audio", false, true),
            transcode_audio_selector_popup: NsPopUpButtonState::from_titles(
                DEFAULT_AUDIO_CODECS,
                false,
            ),
            transcode_video_bitrate_combo_box: NsComboBoxState::from_values(
                DEFAULT_VIDEO_BITRATES,
                "1024",
                false,
            ),
            transcode_video_bitrate_label: NsTextFieldState::new("Bitrate (kb/s)", true),
            transcode_video_scale_combo_box: NsComboBoxState::from_values(
                DEFAULT_VIDEO_SCALES,
                "1",
                false,
            ),
            transcode_video_scale_label: NsTextFieldState::new("Scale", true),
            transcode_video_checkbox: NsButtonState::new("Video", false, true),
            transcode_video_selector_popup: NsPopUpButtonState::from_titles(
                DEFAULT_VIDEO_CODECS,
                false,
            ),

            misc_box: NsBoxState::new("Stream Announcing"),
            sap_checkbox: NsButtonState::new("SAP Announcement", false, false),
            channel_name_text_field: NsTextFieldState::new("", false),
            channel_name_label: NsTextFieldState::new("Channel Name", true),

            sdp_url_text_field: NsTextFieldState::new("", false),
            sdp_url_label: NsTextFieldState::new("SDP URL", true),
            rtsp_checkbox: NsButtonState::new("RTSP Announcement", false, false),
            http_checkbox: NsButtonState::new("HTTP Announcement", false, false),
            file_checkbox: NsButtonState::new("Export SDP as file", false, false),

            sout_mrl: Vec::new(),
            transcode_string: String::new(),
            ttl_config_value: 1,
        };
        output.transcode_changed();
        output
    }
}

impl VlcOutput {
    /// Creates a new `VlcOutput` dialog controller initialized as in `awakeFromNib`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the computed `:sout` / `:demux` MRL arguments (`@property (readonly) soutMRL`).
    pub fn sout_mrl(&self) -> &[String] {
        &self.sout_mrl
    }

    /// Returns the active `transcode{...}:` fragment (empty when transcoding is disabled).
    pub fn transcode_string(&self) -> &str {
        &self.transcode_string
    }

    /// Returns the last TTL value persisted by `ttl_changed`.
    pub fn ttl_config_value(&self) -> i32 {
        self.ttl_config_value
    }

    /// Returns the currently selected `OutputMethod`.
    pub fn output_method(&self) -> OutputMethod {
        match self.output_method_matrix.selected_title() {
            Some("Stream") => OutputMethod::Stream,
            _ => OutputMethod::File,
        }
    }

    /// Selects the output method (`File` or `Stream`) and updates control states.
    pub fn select_output_method(&mut self, method: OutputMethod) {
        let row = match method {
            OutputMethod::File => 0,
            OutputMethod::Stream => 1,
        };
        let _ = self.output_method_matrix.select_row(row);
        self.output_method_changed();
    }

    /// Returns the currently selected `StreamType`.
    pub fn stream_type(&self) -> StreamType {
        match self.stream_type_popup.selected_title() {
            Some("MMSH") => StreamType::Mmsh,
            Some("UDP") => StreamType::Udp,
            Some("RTP") => StreamType::Rtp,
            _ => StreamType::Http,
        }
    }

    /// Selects the stream transport type and updates control states.
    pub fn select_stream_type(&mut self, stream_type: StreamType) {
        let _ = self.stream_type_popup.select_index(stream_type.index());
        self.output_method_changed();
    }

    /// Returns the suggested default output filename (`vlc-output.<ext>`) for the active muxer.
    pub fn suggested_output_filename(&self) -> String {
        let mux = self
            .mux_selector_popup
            .selected_title()
            .map(MuxMethod::from_title)
            .unwrap_or(MuxMethod::MpegTs);
        format!("vlc-output.{}", mux.as_file_extension())
    }

    /// Mirrors `- (void)TTLChanged:(NSNotification *)notification`.
    pub fn ttl_changed(&mut self) {
        self.ttl_config_value = self.stream_ttl_text_field.int_value();
    }

    /// Dispatches an `OutputAction` command.
    pub fn dispatch(&mut self, action: OutputAction) -> VlcResult<()> {
        match action {
            OutputAction::OutputCloseSheet => {
                self.output_close_sheet();
                Ok(())
            }
            OutputAction::OutputMethodChanged => {
                self.output_method_changed();
                Ok(())
            }
            OutputAction::OutputInfoChanged => {
                self.output_info_changed();
                Ok(())
            }
            OutputAction::OutputFileBrowse { selected_path } => {
                self.output_file_browse(selected_path.as_deref())?;
                Ok(())
            }
            OutputAction::StreamPortStepperChanged => {
                self.stream_port_stepper_changed();
                Ok(())
            }
            OutputAction::StreamTtlStepperChanged => {
                self.stream_ttl_stepper_changed();
                Ok(())
            }
            OutputAction::TranscodeChanged => {
                self.transcode_changed();
                Ok(())
            }
            OutputAction::TranscodeInfoChanged => {
                self.transcode_info_changed();
                Ok(())
            }
            OutputAction::AnnounceChanged { source } => {
                self.announce_changed(source);
                Ok(())
            }
        }
    }

    fn set_mux_enable_mask(&mut self, enabled_mask: [bool; 9]) {
        for (idx, &enabled) in enabled_mask.iter().enumerate() {
            let _ = self.mux_selector_popup.set_item_enabled(idx, enabled);
        }
    }
}

impl VlcOutputActions for VlcOutput {
    fn output_close_sheet(&mut self) {
        self.output_sheet.is_visible = false;
    }

    fn output_method_changed(&mut self) {
        self.sap_checkbox.enabled = false;
        self.http_checkbox.enabled = false;
        self.rtsp_checkbox.enabled = false;
        self.file_checkbox.enabled = false;
        self.channel_name_text_field.enabled = false;
        self.sdp_url_text_field.enabled = false;
        let _ = self.mux_selector_popup.set_item_enabled(0, true);

        let is_stream = self.output_method() == OutputMethod::Stream;
        let active_stream_type = self.stream_type();

        if !is_stream {
            self.file_text_field.enabled = true;
            self.browse_button.enabled = true;
            self.dump_checkbox.enabled = true;
            self.stream_address_text_field.enabled = false;
            self.stream_port_text_field.enabled = false;
            self.stream_ttl_text_field.enabled = false;
            self.stream_port_stepper.enabled = false;
            self.stream_ttl_stepper.enabled = false;
            self.stream_type_popup.enabled = false;
            self.mux_selector_popup.enabled = true;
            self.set_mux_enable_mask([true; 9]);
        } else {
            self.file_text_field.enabled = false;
            self.dump_checkbox.enabled = false;
            self.browse_button.enabled = false;
            self.stream_port_text_field.enabled = true;
            self.stream_port_stepper.enabled = true;
            self.stream_type_popup.enabled = true;
            self.mux_selector_popup.enabled = true;

            match active_stream_type {
                StreamType::Http => {
                    self.stream_address_text_field.enabled = true;
                    self.stream_ttl_text_field.enabled = false;
                    self.stream_ttl_stepper.enabled = false;
                    // TS, PS, MPEG1, Ogg, ASF, Raw enabled; AVI(4), MP4(6), Quicktime(7) disabled.
                    self.set_mux_enable_mask([true, true, true, true, false, true, false, false, true]);
                }
                StreamType::Mmsh => {
                    self.stream_address_text_field.enabled = true;
                    self.stream_ttl_text_field.enabled = false;
                    self.stream_ttl_stepper.enabled = false;
                    self.set_mux_enable_mask([false, false, false, false, false, true, false, false, false]);
                    let _ = self.mux_selector_popup.select_index(5);
                }
                StreamType::Udp => {
                    self.stream_address_text_field.enabled = true;
                    self.stream_ttl_text_field.enabled = true;
                    self.stream_ttl_stepper.enabled = true;
                    self.set_mux_enable_mask([true, false, false, false, false, false, false, false, true]);
                    self.sap_checkbox.enabled = true;
                    self.channel_name_text_field.enabled = true;
                }
                StreamType::Rtp => {
                    self.stream_address_text_field.enabled = true;
                    self.stream_ttl_text_field.enabled = true;
                    self.stream_ttl_stepper.enabled = true;
                    self.set_mux_enable_mask([false, false, false, false, false, false, false, false, true]);
                    let _ = self.mux_selector_popup.select_index(8);
                    self.sap_checkbox.enabled = true;
                    self.rtsp_checkbox.enabled = true;
                    self.http_checkbox.enabled = true;
                    self.file_checkbox.enabled = true;
                    self.channel_name_text_field.enabled = true;
                }
            }
        }

        if !self.mux_selector_popup.selected_item_enabled() {
            if is_stream && active_stream_type == StreamType::Rtp {
                let _ = self.mux_selector_popup.select_index(8);
            } else {
                let _ = self.mux_selector_popup.select_index(0);
            }
        }

        self.output_info_changed();
    }

    fn output_info_changed(&mut self) {
        let mut announce = String::new();
        let mut mrl_string = String::from(":sout=#");
        mrl_string.push_str(&self.transcode_string);

        if self.display_on_local_screen_checkbox.state_on {
            mrl_string.push_str("duplicate{dst=display,dst=");
        }

        let mux_title = self.mux_selector_popup.selected_title().unwrap_or("MPEG TS");
        let mut mux_string = MuxMethod::from_title(mux_title).as_sout_mux();
        let filename_string = self.file_text_field.string_value.replace('"', "\\\"");

        match self.output_method() {
            OutputMethod::File => {
                if self.dump_checkbox.state_on {
                    self.sout_mrl = vec![
                        ":demux=dump".to_string(),
                        format!(":demuxdump-file=\"{filename_string}\""),
                    ];
                    return;
                }
                mrl_string.push_str(&format!(
                    "standard{{mux={mux_string},access=file{{no-overwrite}},dst=\"{filename_string}\"}}"
                ));
            }
            OutputMethod::Stream => {
                let stream_type = self.stream_type();
                let access_mode = match stream_type {
                    StreamType::Http => "http",
                    StreamType::Mmsh => {
                        if mux_title == "ASF" {
                            mux_string = "asfh";
                        }
                        "mmsh"
                    }
                    StreamType::Udp => {
                        if self.sap_checkbox.state_on {
                            let channel = &self.channel_name_text_field.string_value;
                            if !channel.is_empty() {
                                announce.push_str(&format!(",sap,name={channel}"));
                            } else {
                                announce.push_str(",sap");
                            }
                        }
                        "udp"
                    }
                    StreamType::Rtp => "rtp",
                };

                if stream_type != StreamType::Rtp {
                    let addr = &self.stream_address_text_field.string_value;
                    let port = &self.stream_port_text_field.string_value;
                    let url_items: Vec<&str> = addr.split('/').collect();
                    let mut final_stream_address = String::new();
                    if url_items.len() <= 1 {
                        final_stream_address.push_str(&format!("\"{addr}:{port}\""));
                    } else {
                        final_stream_address.push_str(&format!("\"{}:{port}", url_items[0]));
                        for item in &url_items[1..] {
                            final_stream_address.push('/');
                            final_stream_address.push_str(item);
                        }
                        final_stream_address.push('"');
                    }
                    mrl_string.push_str(&format!(
                        "standard{{mux={mux_string},access={access_mode},dst={final_stream_address}{announce}}}"
                    ));
                } else {
                    let channel = &self.channel_name_text_field.string_value;
                    let stream_name = if !channel.is_empty() {
                        format!(",name={channel}")
                    } else {
                        String::new()
                    };

                    if self.sap_checkbox.state_on {
                        announce.push_str(",sdp=sap");
                    }
                    if self.rtsp_checkbox.state_on {
                        announce.push_str(&format!(",sdp=\"rtsp://{}\"", self.sdp_url_text_field.string_value));
                    }
                    if self.http_checkbox.state_on {
                        announce.push_str(&format!(",sdp=\"http://{}\"", self.sdp_url_text_field.string_value));
                    }
                    if self.file_checkbox.state_on {
                        announce.push_str(&format!(",sdp=\"file://{}\"", self.sdp_url_text_field.string_value));
                    }

                    mrl_string.push_str(&format!(
                        "rtp{{mux=ts,dst=\"{}\",port={}{}{}}}",
                        self.stream_address_text_field.string_value,
                        self.stream_port_text_field.string_value,
                        stream_name,
                        announce
                    ));
                }
            }
        }

        if self.display_on_local_screen_checkbox.state_on {
            mrl_string.push('}');
        }

        self.sout_mrl = vec![mrl_string];
    }

    fn output_file_browse(&mut self, selected_path: Option<&str>) -> VlcResult<String> {
        let suggested = self.suggested_output_filename();
        if let Some(raw_path) = selected_path {
            let trimmed = raw_path.trim();
            if trimmed.is_empty() {
                return Err(VlcError::InvalidArg("output file path is empty".to_string()));
            }
            self.file_text_field.string_value = trimmed.to_string();
            self.output_info_changed();
        }
        Ok(suggested)
    }

    fn stream_port_stepper_changed(&mut self) {
        self.stream_port_text_field
            .set_int_value(self.stream_port_stepper.int_value);
        self.output_info_changed();
    }

    fn stream_ttl_stepper_changed(&mut self) {
        self.stream_ttl_text_field
            .set_int_value(self.stream_ttl_stepper.int_value);
        self.ttl_changed();
    }

    fn transcode_changed(&mut self) {
        let video_on = self.transcode_video_checkbox.state_on;
        self.transcode_video_selector_popup.enabled = video_on;
        self.transcode_video_bitrate_combo_box.enabled = video_on;
        self.transcode_video_scale_combo_box.enabled = video_on;

        let audio_on = self.transcode_audio_checkbox.state_on;
        self.transcode_audio_selector_popup.enabled = audio_on;
        self.transcode_audio_bitrate_combo_box.enabled = audio_on;
        self.transcode_audio_channels_combo_box.enabled = audio_on;

        self.transcode_info_changed();
    }

    fn transcode_info_changed(&mut self) {
        let video_on = self.transcode_video_checkbox.state_on;
        let audio_on = self.transcode_audio_checkbox.state_on;

        if video_on || audio_on {
            let mut s = String::with_capacity(200);
            s.push_str("transcode{");
            if video_on {
                let vcodec = self
                    .transcode_video_selector_popup
                    .selected_title()
                    .unwrap_or("mp1v");
                let vb = &self.transcode_video_bitrate_combo_box.string_value;
                let scale = &self.transcode_video_scale_combo_box.string_value;
                s.push_str(&format!("vcodec=\"{vcodec}\",vb=\"{vb}\",scale=\"{scale}\""));
                if audio_on {
                    s.push(',');
                }
            }
            if audio_on {
                let acodec = self
                    .transcode_audio_selector_popup
                    .selected_title()
                    .unwrap_or("mpga");
                let ab = &self.transcode_audio_bitrate_combo_box.string_value;
                s.push_str(&format!("acodec=\"{acodec}\",ab=\"{ab}\""));
                let channels = &self.transcode_audio_channels_combo_box.string_value;
                if !channels.is_empty() {
                    s.push_str(&format!(",channels=\"{channels}\""));
                }
            }
            s.push_str("}:");
            self.transcode_string = s;
        } else {
            self.transcode_string.clear();
        }

        self.output_info_changed();
    }

    fn announce_changed(&mut self, source: Option<AnnounceSource>) {
        let is_rtp = self.stream_type() == StreamType::Rtp;
        self.channel_name_text_field.enabled = self.sap_checkbox.state_on || is_rtp;

        if is_rtp {
            match source {
                Some(AnnounceSource::Rtsp) => {
                    self.http_checkbox.state_on = false;
                    self.file_checkbox.state_on = false;
                }
                Some(AnnounceSource::Http) => {
                    self.rtsp_checkbox.state_on = false;
                    self.file_checkbox.state_on = false;
                }
                Some(AnnounceSource::File) => {
                    self.rtsp_checkbox.state_on = false;
                    self.http_checkbox.state_on = false;
                }
                Some(AnnounceSource::Sap) | None => {}
            }

            self.sdp_url_text_field.enabled = self.rtsp_checkbox.state_on
                || self.http_checkbox.state_on
                || self.file_checkbox.state_on;
        }

        self.output_info_changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_outlets_and_file_dump_mrl() {
        let mut out = VlcOutput::new();
        assert_eq!(out.output_method(), OutputMethod::File);
        assert_eq!(out.mux_selector_popup.items.len(), DEFAULT_MUXERS.len());
        assert_eq!(out.transcode_video_scale_combo_box.string_value, "1");
        assert!(!out.transcode_video_selector_popup.enabled);
        assert!(!out.transcode_audio_selector_popup.enabled);

        out.file_text_field.string_value = "/tmp/my \"clip\".ts".to_string();
        out.output_info_changed();
        assert_eq!(
            out.sout_mrl(),
            &[":sout=#standard{mux=ts,access=file{no-overwrite},dst=\"/tmp/my \\\"clip\\\".ts\"}"
                .to_string()]
        );

        out.dump_checkbox.state_on = true;
        out.output_info_changed();
        assert_eq!(
            out.sout_mrl(),
            &[
                ":demux=dump".to_string(),
                ":demuxdump-file=\"/tmp/my \\\"clip\\\".ts\"".to_string()
            ]
        );
    }

    #[test]
    fn transcode_and_local_display_duplicate_mrl() {
        let mut out = VlcOutput::new();
        out.transcode_video_checkbox.state_on = true;
        out.transcode_audio_checkbox.state_on = true;
        out.transcode_changed();
        assert!(out.transcode_video_selector_popup.enabled);
        assert!(out.transcode_audio_selector_popup.enabled);

        out.transcode_video_selector_popup.select_index(7).unwrap(); // h264
        out.transcode_audio_selector_popup.select_index(2).unwrap(); // mp4a
        out.transcode_audio_channels_combo_box
            .select_item_with_object_value("2")
            .unwrap();
        out.transcode_info_changed();

        out.mux_selector_popup.select_index(6).unwrap(); // MPEG 4 -> mp4
        out.display_on_local_screen_checkbox.state_on = true;
        out.output_file_browse(Some("/tmp/out.mp4")).unwrap();

        assert_eq!(
            out.sout_mrl(),
            &[":sout=#transcode{vcodec=\"h264\",vb=\"1024\",scale=\"1\",acodec=\"mp4a\",ab=\"128\",channels=\"2\"}:duplicate{dst=display,dst=standard{mux=mp4,access=file{no-overwrite},dst=\"/tmp/out.mp4\"}}".to_string()]
        );
    }

    #[test]
    fn stream_mmsh_udp_and_rtp_mux_and_announce_transitions() {
        let mut out = VlcOutput::new();
        out.select_output_method(OutputMethod::Stream);

        // MMSH forces ASF (index 5) and uses asfh mux
        out.select_stream_type(StreamType::Mmsh);
        assert_eq!(out.mux_selector_popup.selected_title(), Some("ASF"));
        assert!(!out.stream_ttl_text_field.enabled);
        out.stream_address_text_field.string_value = "0.0.0.0/stream".to_string();
        out.stream_port_stepper.set_int_value(8080);
        out.stream_port_stepper_changed();
        assert_eq!(
            out.sout_mrl(),
            &[":sout=#standard{mux=asfh,access=mmsh,dst=\"0.0.0.0:8080/stream\"}".to_string()]
        );

        // RTP forces Raw (index 8), enables SAP/RTSP/HTTP/File, and toggles SDP URL
        out.select_stream_type(StreamType::Rtp);
        assert_eq!(out.mux_selector_popup.selected_title(), Some("Raw"));
        assert!(out.sap_checkbox.enabled);
        assert!(out.rtsp_checkbox.enabled);
        out.sap_checkbox.state_on = true;
        out.rtsp_checkbox.state_on = true;
        out.channel_name_text_field.string_value = "Live".to_string();
        out.sdp_url_text_field.string_value = "127.0.0.1:8554/live.sdp".to_string();
        out.announce_changed(Some(AnnounceSource::Rtsp));
        assert!(out.sdp_url_text_field.enabled);
        assert_eq!(
            out.sout_mrl(),
            &[":sout=#rtp{mux=ts,dst=\"0.0.0.0/stream\",port=8080,name=Live,sdp=sap,sdp=\"rtsp://127.0.0.1:8554/live.sdp\"}".to_string()]
        );

        // Switching to HTTP announcement clears RTSP checkbox
        out.http_checkbox.state_on = true;
        out.announce_changed(Some(AnnounceSource::Http));
        assert!(!out.rtsp_checkbox.state_on);
    }

    #[test]
    fn stepper_ttl_and_sheet_close_actions() {
        let mut out = VlcOutput::new();
        out.output_sheet.is_visible = true;
        out.stream_ttl_stepper.set_int_value(16);
        out.dispatch(OutputAction::StreamTtlStepperChanged).unwrap();
        assert_eq!(out.stream_ttl_text_field.string_value, "16");
        assert_eq!(out.ttl_config_value(), 16);

        out.dispatch(OutputAction::OutputCloseSheet).unwrap();
        assert!(!out.output_sheet.is_visible);
        assert!(out.output_file_browse(Some("   ")).is_err());
    }
}
