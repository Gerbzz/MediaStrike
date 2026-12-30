//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/convertandsave/VLCConvertAndSaveWindowController.m`
//! (and its companion interface `VLCConvertAndSaveWindowController.h`).
//!
//! Upstream copyright & license provenance:
//! - Authors: Felix Paul Kühne <fkuehne -at- videolan -dot- org>
//! - Copyright (C) 2012, 2019 Felix Paul Kühne
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing)

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::prelude::*;

/// NSMatrix encapsulation cell tags from upstream `VLCConvertAndSaveWindowController.m`.
pub const MPEGTS: usize = 0;
pub const WEBM: usize = 1;
pub const OGG: usize = 2;
pub const MP4: usize = 3;
pub const MPEGPS: usize = 4;
pub const MJPEG: usize = 5;
pub const WAV: usize = 6;
pub const FLV: usize = 7;
pub const MPEG1: usize = 8;
pub const MKV: usize = 9;
pub const RAW: usize = 10;
pub const AVI: usize = 11;
pub const ASF: usize = 12;

/// UserDefaults key for serialized CAS profile strings (`CASProfiles`).
pub const VLC_CONVERT_AND_SAVE_PROFILES_KEY: &str = "CASProfiles";
/// UserDefaults key for CAS profile display names (`CASProfileNames`).
pub const VLC_CONVERT_AND_SAVE_PROFILE_NAMES_KEY: &str = "CASProfileNames";

/// Expected field count in a semicolon-delimited Qt/macOS Convert & Save profile string.
pub const CAS_PROFILE_FIELD_COUNT: usize = 16;

/// Default Convert & Save profile definitions (Qt-compatible 16-field semicolon format).
pub const DEFAULT_PROFILES: &[&str] = &[
    "mp4;1;1;0;h264;0;0;0;0;0;mpga;128;2;44100;0;1",
    "webm;1;1;0;VP80;2000;0;0;0;0;vorb;128;2;44100;0;1",
    "ts;1;1;0;h264;800;1;0;0;0;mpga;128;2;44100;0;0",
    "ogg;1;1;0;theo;800;1;0;0;0;vorb;128;2;44100;0;0",
    "ogg;1;1;0;theo;800;1;0;0;0;flac;128;2;44100;0;0",
    "ts;1;1;0;mp2v;800;1;0;0;0;mpga;128;2;44100;0;0",
    "asf;1;1;0;WMV2;800;1;0;0;0;wma2;128;2;44100;0;0",
    "asf;1;1;0;DIV3;800;1;0;0;0;mp3;128;2;44100;0;0",
    "ogg;0;1;0;none;800;1;0;0;0;vorb;128;2;44100;none;0",
    "raw;0;1;0;none;800;1;0;0;0;mp3;128;2;44100;none;0",
    "mp4;0;1;0;none;800;1;0;0;0;mpga;128;2;44100;none;0",
    "raw;0;1;0;none;800;1;0;0;0;flac;128;2;44100;none;0",
    "wav;0;1;0;none;800;1;0;0;0;s16l;128;2;44100;none;0",
];

/// Display names corresponding 1-to-1 with [`DEFAULT_PROFILES`].
pub const DEFAULT_PROFILE_NAMES: &[&str] = &[
    "Video - H.264 + MP3 (MP4)",
    "Video - VP80 + Vorbis (Webm)",
    "Video - H.264 + MP3 (TS)",
    "Video - Theora + Vorbis (OGG)",
    "Video - Theora + Flac (OGG)",
    "Video - MPEG-2 + MPGA (TS)",
    "Video - WMV + WMA (ASF)",
    "Video - DIV3 + MP3 (ASF)",
    "Audio - Vorbis (OGG)",
    "Audio - MP3",
    "Audio - MP3 (MP4)",
    "Audio - FLAC",
    "Audio - CD",
];

/// Supported video codec display names (parallel to [`VIDEO_CODEC_IDS`]).
pub const VIDEO_CODEC_NAMES: &[&str] = &[
    "MPEG-1",
    "MPEG-2",
    "MPEG-4",
    "DIVX 1",
    "DIVX 2",
    "DIVX 3",
    "H.263",
    "H.264",
    "H.265",
    "AOMedia Video 1 (AV1)",
    "VP8",
    "VP9",
    "WMV1",
    "WMV2",
    "M-JPEG",
    "Theora",
    "Dirac",
];

/// Supported video codec fourcc/VLC identifiers (parallel to [`VIDEO_CODEC_NAMES`]).
pub const VIDEO_CODEC_IDS: &[&str] = &[
    "mpgv", "mp2v", "mp4v", "DIV1", "DIV2", "DIV3", "H263", "h264", "h265", "av01", "VP80",
    "VP90", "WMV1", "WMV2", "MJPG", "theo", "drac",
];

/// Supported audio codec display names (parallel to [`AUDIO_CODEC_IDS`]).
pub const AUDIO_CODEC_NAMES: &[&str] = &[
    "MPEG Audio",
    "MP3",
    "MPEG 4 Audio (AAC)",
    "OPUS",
    "A52/AC-3",
    "Vorbis",
    "Flac",
    "Speex",
    "WAV",
    "WMA2",
];

/// Supported audio codec fourcc/VLC identifiers (parallel to [`AUDIO_CODEC_NAMES`]).
pub const AUDIO_CODEC_IDS: &[&str] = &[
    "mpga", "mp3", "mp4a", "opus", "a52", "vorb", "flac", "spx", "s16l", "wma2",
];

/// Supported subtitle codec display names (parallel to [`SUBTITLE_CODEC_IDS`]).
pub const SUBTITLE_CODEC_NAMES: &[&str] = &["DVB subtitle", "T.140"];

/// Supported subtitle codec identifiers (parallel to [`SUBTITLE_CODEC_NAMES`]).
pub const SUBTITLE_CODEC_IDS: &[&str] = &["dvbs", "t140"];

/// Supported audio samplerate dropdown titles.
pub const AUDIO_SAMPLERATES: &[&str] = &["8000", "11025", "22050", "44100", "48000"];

/// Supported video scale dropdown titles.
pub const VIDEO_SCALES: &[&str] = &["1", "0.25", "0.5", "0.75", "1.25", "1.5", "1.75", "2"];

/// Encapsulation container tag matching the macOS customization matrix.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum EncapsulationFormat {
    MpegTs,
    Webm,
    Ogg,
    Mp4,
    MpegPs,
    Mjpeg,
    Wav,
    Flv,
    Mpeg1,
    Mkv,
    Raw,
    Avi,
    Asf,
}

impl EncapsulationFormat {
    /// Converts a matrix cell tag (`0..=12`) to an [`EncapsulationFormat`].
    pub const fn from_tag(tag: usize) -> Option<Self> {
        match tag {
            MPEGTS => Some(Self::MpegTs),
            WEBM => Some(Self::Webm),
            OGG => Some(Self::Ogg),
            MP4 => Some(Self::Mp4),
            MPEGPS => Some(Self::MpegPs),
            MJPEG => Some(Self::Mjpeg),
            WAV => Some(Self::Wav),
            FLV => Some(Self::Flv),
            MPEG1 => Some(Self::Mpeg1),
            MKV => Some(Self::Mkv),
            RAW => Some(Self::Raw),
            AVI => Some(Self::Avi),
            ASF => Some(Self::Asf),
            _ => None,
        }
    }

    /// Returns the numeric NSMatrix cell tag (`0..=12`).
    pub const fn tag(self) -> usize {
        match self {
            Self::MpegTs => MPEGTS,
            Self::Webm => WEBM,
            Self::Ogg => OGG,
            Self::Mp4 => MP4,
            Self::MpegPs => MPEGPS,
            Self::Mjpeg => MJPEG,
            Self::Wav => WAV,
            Self::Flv => FLV,
            Self::Mpeg1 => MPEG1,
            Self::Mkv => MKV,
            Self::Raw => RAW,
            Self::Avi => AVI,
            Self::Asf => ASF,
        }
    }

    /// Maps an encapsulation format string (from a profile's field 0) to its cell enum.
    pub fn from_format_str(format: &str) -> Option<Self> {
        match format {
            "ts" => Some(Self::MpegTs),
            "webm" => Some(Self::Webm),
            "ogg" | "ogm" => Some(Self::Ogg),
            "mp4" | "mov" => Some(Self::Mp4),
            "ps" => Some(Self::MpegPs),
            "mpjpeg" => Some(Self::Mjpeg),
            "wav" => Some(Self::Wav),
            "flv" => Some(Self::Flv),
            "mpeg1" => Some(Self::Mpeg1),
            "mkv" => Some(Self::Mkv),
            "raw" => Some(Self::Raw),
            "avi" => Some(Self::Avi),
            "asf" | "wmv" => Some(Self::Asf),
            _ => None,
        }
    }

    /// Returns either the muxer identifier (`as_extension == false`) or the file extension
    /// (`as_extension == true`), matching `currentEncapsulationFormatAsFileExtension:`.
    pub const fn as_str(self, as_extension: bool) -> &'static str {
        match self {
            Self::MpegTs => "ts",
            Self::Webm => "webm",
            Self::Ogg => "ogg",
            Self::Mp4 => {
                if as_extension {
                    "m4v"
                } else {
                    "mp4"
                }
            }
            Self::MpegPs => {
                if as_extension {
                    "mpg"
                } else {
                    "ps"
                }
            }
            Self::Mjpeg => "mjpeg",
            Self::Wav => "wav",
            Self::Flv => "flv",
            Self::Mpeg1 => {
                if as_extension {
                    "mpg"
                } else {
                    "mpeg1"
                }
            }
            Self::Mkv => "mkv",
            Self::Raw => "raw",
            Self::Avi => "avi",
            Self::Asf => "asf",
        }
    }
}

/// Streaming transport type selected in `_streamTypePopup`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StreamType {
    #[default]
    Http = 0,
    Mmsh = 1,
    Rtp = 2,
    Udp = 3,
}

impl StreamType {
    /// Returns the popup title string matching upstream UI items.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Http => "HTTP",
            Self::Mmsh => "MMSH",
            Self::Rtp => "RTP",
            Self::Udp => "UDP",
        }
    }

    /// Returns the popup index (`0..=3`).
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Parses a popup title into a [`StreamType`].
    pub fn from_title(title: &str) -> Option<Self> {
        match title {
            "HTTP" => Some(Self::Http),
            "MMSH" => Some(Self::Mmsh),
            "RTP" => Some(Self::Rtp),
            "UDP" => Some(Self::Udp),
            _ => None,
        }
    }
}

/// SDP announcement mode corresponding to `_streamSDPMatrix` cell tags `0..=3`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SdpMode {
    #[default]
    None = 0,
    Http = 1,
    Rtsp = 2,
    ExportFile = 3,
}

impl SdpMode {
    /// Constructs an [`SdpMode`] from a matrix cell tag (`0..=3`).
    pub const fn from_tag(tag: usize) -> Option<Self> {
        match tag {
            0 => Some(Self::None),
            1 => Some(Self::Http),
            2 => Some(Self::Rtsp),
            3 => Some(Self::ExportFile),
            _ => None,
        }
    }

    /// Returns the numeric tag (`0..=3`).
    pub const fn tag(self) -> usize {
        self as usize
    }
}

/// Active destination mode in the main Convert & Stream panel.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DestinationMode {
    #[default]
    Unselected,
    File,
    Stream,
}

/// Parsed representation of the 16-element Convert & Save profile string.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CasProfile {
    /// Raw 16 fields preserved in exact order for `composedOptions` and serialization.
    pub fields: Vec<String>,
}

impl CasProfile {
    /// Parses a semicolon-delimited 16-field profile string.
    pub fn parse(profile_str: &str) -> VlcResult<Self> {
        let fields: Vec<String> = profile_str.split(';').map(str::to_string).collect();
        if fields.len() != CAS_PROFILE_FIELD_COUNT {
            return Err(VlcError::InvalidArg(format!(
                "CAS: the requested profile '{profile_str}' is invalid (expected {CAS_PROFILE_FIELD_COUNT} fields, got {})",
                fields.len()
            )));
        }
        Ok(Self { fields })
    }

    /// Serializes the 16 fields back into a semicolon-delimited string.
    pub fn to_profile_string(&self) -> String {
        self.fields.join(";")
    }

    /// Container / muxer string (field 0).
    pub fn container(&self) -> &str {
        self.fields.first().map(String::as_str).unwrap_or("")
    }

    /// Suggests the default output file extension for this profile, matching
    /// `suggestedFileExtensionForCurrentProfile`.
    pub fn suggested_file_extension(&self) -> Option<&str> {
        if self.fields.len() != CAS_PROFILE_FIELD_COUNT {
            return None;
        }
        let container = self.fields[0].as_str();
        if container == "raw" {
            let video_enabled = parse_c_int(&self.fields[1]) != 0;
            let audio_enabled = parse_c_int(&self.fields[2]) != 0;
            if video_enabled || !audio_enabled {
                return None;
            }
            let audio_codec = self.fields[10].as_str();
            if audio_codec == "flac" || audio_codec == "mp3" {
                return Some(audio_codec);
            }
            return None;
        }

        match container {
            "ts" => Some("ts"),
            "webm" => Some("webm"),
            "ogg" | "ogm" => Some("ogg"),
            "mp4" | "mov" => Some("m4v"),
            "ps" => Some("mpg"),
            "mpjpeg" | "mjpeg" => Some("mjpeg"),
            "wav" => Some("wav"),
            "flv" => Some("flv"),
            "mpeg1" => Some("mpg"),
            "mkv" => Some("mkv"),
            "avi" => Some("avi"),
            "asf" | "wmv" => Some("asf"),
            _ => None,
        }
    }
}

/// Output metadata emitted by `finalizePanel:` for queuing into VLC's play queue.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OpenInputMetadata {
    pub mrl_string: String,
    pub item_name: String,
    pub playback_options: Vec<String>,
}

/// Persistent profile store mirroring `NSUserDefaults` (`CASProfiles` / `CASProfileNames`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ProfileStore {
    pub profile_names: Vec<String>,
    pub profile_values: Vec<String>,
}

impl Default for ProfileStore {
    fn default() -> Self {
        Self {
            profile_names: DEFAULT_PROFILE_NAMES.iter().map(|s| (*s).to_string()).collect(),
            profile_values: DEFAULT_PROFILES.iter().map(|s| (*s).to_string()).collect(),
        }
    }
}

impl ProfileStore {
    /// Serializes into a key-value map matching `VLCConvertAndSaveProfilesKey` and
    /// `VLCConvertAndSaveProfileNamesKey`.
    pub fn to_defaults_map(&self) -> HashMap<&'static str, Vec<String>> {
        let mut map = HashMap::new();
        map.insert(VLC_CONVERT_AND_SAVE_PROFILE_NAMES_KEY, self.profile_names.clone());
        map.insert(VLC_CONVERT_AND_SAVE_PROFILES_KEY, self.profile_values.clone());
        map
    }
}

/// UI/model state for the Convert & Save customization sheet.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CustomizationSheetState {
    pub selected_encap: Option<EncapsulationFormat>,
    pub vid_enabled: bool,
    pub vid_keep: bool,
    pub vid_keep_enabled: bool,
    pub vid_settings_enabled: bool,
    pub vid_codec_index: Option<usize>,
    pub vid_bitrate: i32,
    pub vid_scale_title: String,
    pub vid_framerate: i32,
    pub vid_width: String,
    pub vid_height: String,

    pub aud_enabled: bool,
    pub aud_keep: bool,
    pub aud_keep_enabled: bool,
    pub aud_settings_enabled: bool,
    pub aud_codec_index: Option<usize>,
    pub aud_bitrate: i32,
    pub aud_channels: i32,
    pub aud_samplerate_title: String,

    pub subs_enabled: bool,
    pub subs_settings_enabled: bool,
    pub subs_codec_index: Option<usize>,
    pub subs_overlay: bool,
}

impl Default for CustomizationSheetState {
    fn default() -> Self {
        Self {
            selected_encap: None,
            vid_enabled: false,
            vid_keep: false,
            vid_keep_enabled: false,
            vid_settings_enabled: false,
            vid_codec_index: None,
            vid_bitrate: 0,
            vid_scale_title: "1".to_string(),
            vid_framerate: 0,
            vid_width: "0".to_string(),
            vid_height: "0".to_string(),
            aud_enabled: false,
            aud_keep: false,
            aud_keep_enabled: false,
            aud_settings_enabled: false,
            aud_codec_index: None,
            aud_bitrate: 128,
            aud_channels: 2,
            aud_samplerate_title: "44100".to_string(),
            subs_enabled: false,
            subs_settings_enabled: false,
            subs_codec_index: None,
            subs_overlay: false,
        }
    }
}

/// UI/model state for the Streaming sheet.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct StreamPanelState {
    pub stream_type: StreamType,
    pub address: String,
    pub port: String,
    pub ttl: i32,
    pub ttl_enabled: bool,
    pub ttl_stepper_enabled: bool,
    pub sap_enabled: bool,
    pub sap_checked: bool,
    pub channel_name: String,
    pub channel_field_enabled: bool,
    pub sdp_matrix_enabled: bool,
    pub sdp_mode: SdpMode,
    pub sdp_field: String,
    pub sdp_field_enabled: bool,
    pub sdp_browse_enabled: bool,
    pub destination_url_label: String,
}

impl Default for StreamPanelState {
    fn default() -> Self {
        Self {
            stream_type: StreamType::Http,
            address: String::new(),
            port: "8080".to_string(),
            ttl: 1,
            ttl_enabled: false,
            ttl_stepper_enabled: false,
            sap_enabled: false,
            sap_checked: false,
            channel_name: String::new(),
            channel_field_enabled: false,
            sdp_matrix_enabled: false,
            sdp_mode: SdpMode::None,
            sdp_field: String::new(),
            sdp_field_enabled: false,
            sdp_browse_enabled: false,
            destination_url_label: "Select Streaming Method".to_string(),
        }
    }
}

/// Pure-Rust state machine mirroring `VLCConvertAndSaveWindowController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcConvertAndSaveWindowController {
    pub mrl: String,
    pub output_destination: String,
    pub destination_mode: DestinationMode,
    pub b_streaming: bool,
    pub ok_button_enabled: bool,
    pub ok_button_title: String,
    pub drop_in_media_label: String,
    pub file_destination_display_name: String,
    pub file_destination_hidden: bool,
    pub profile_store: ProfileStore,
    pub selected_profile_index: usize,
    pub current_profile: CasProfile,
    pub customization: CustomizationSheetState,
    pub stream_panel: StreamPanelState,
    pub window_closed: bool,
}

impl Default for VlcConvertAndSaveWindowController {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcConvertAndSaveWindowController {
    /// Initializes the controller and loads the first default profile, mirroring `init` + `windowDidLoad`.
    pub fn new() -> Self {
        let store = ProfileStore::default();
        let initial_profile = CasProfile::parse(
            store
                .profile_values
                .first()
                .map(String::as_str)
                .unwrap_or(DEFAULT_PROFILES[0]),
        )
        .unwrap_or_else(|_| CasProfile {
            fields: vec!["none".to_string(); CAS_PROFILE_FIELD_COUNT],
        });

        let mut controller = Self {
            mrl: String::new(),
            output_destination: String::new(),
            destination_mode: DestinationMode::Unselected,
            b_streaming: false,
            ok_button_enabled: false,
            ok_button_title: "Go!".to_string(),
            drop_in_media_label: String::new(),
            file_destination_display_name: String::new(),
            file_destination_hidden: true,
            profile_store: store,
            selected_profile_index: 0,
            current_profile: initial_profile.clone(),
            customization: CustomizationSheetState::default(),
            stream_panel: StreamPanelState::default(),
            window_closed: false,
        };
        let _ = controller.reset_customization_sheet_based_on_profile(&initial_profile.to_profile_string());
        controller
    }

    /// Initializes from an explicit [`ProfileStore`] (e.g., persisted user defaults).
    pub fn with_profile_store(store: ProfileStore) -> VlcResult<Self> {
        let mut controller = Self::new();
        controller.profile_store = store;
        if let Some(first) = controller.profile_store.profile_values.first().cloned() {
            controller.reset_customization_sheet_based_on_profile(&first)?;
        }
        Ok(controller)
    }

    /// Returns the popup menu items generated by `recreateProfilePopup` (names + "Custom" + separator + "Organize Profiles...").
    pub fn profile_popup_items(&self) -> Vec<Option<String>> {
        let mut items: Vec<Option<String>> = self
            .profile_store
            .profile_names
            .iter()
            .cloned()
            .map(Some)
            .collect();
        items.push(Some("Custom".to_string()));
        items.push(None); // separator
        items.push(Some("Organize Profiles...".to_string()));
        items
    }

    /// Sets the input media MRL and updates drop view and OK button state (`openMedia:` / `handlePasteBoardFromDragSession:`).
    pub fn set_input_mrl(&mut self, mrl: impl Into<String>) {
        self.mrl = mrl.into();
        self.update_ok_button();
        self.update_drop_view();
    }

    /// Handles a drag-and-drop list of local file paths (sorts case-insensitively and picks the first,
    /// mirroring `handlePasteBoardFromDragSession:`).
    pub fn handle_dropped_files(&mut self, paths: &[&str]) -> bool {
        if paths.is_empty() {
            return false;
        }
        let mut sorted: Vec<&str> = paths.to_vec();
        sorted.sort_by_key(|s| s.to_ascii_lowercase());
        if let Some(first) = sorted.first() {
            if first.is_empty() {
                return false;
            }
            let uri = vlc_path_to_uri(first);
            self.set_input_mrl(uri);
            return true;
        }
        false
    }

    /// Updates `drop_in_media_label` from `self.mrl`, mirroring `updateDropView`.
    pub fn update_drop_view(&mut self) {
        if self.mrl.is_empty() {
            self.drop_in_media_label.clear();
        } else if let Some(path) = file_url_to_path(&self.mrl) {
            let name = Path::new(&path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(&path);
            self.drop_in_media_label = name.to_string();
        } else {
            self.drop_in_media_label = self.mrl.clone();
        }
    }

    /// Enables the Go!/Save/Stream button iff both `output_destination` and `mrl` are non-empty.
    pub fn update_ok_button(&mut self) {
        self.ok_button_enabled = !self.output_destination.is_empty() && !self.mrl.is_empty();
    }

    /// Switches active profile by popup index (`switchProfile:`). Last index is "Custom".
    pub fn switch_profile(&mut self, index: usize) -> VlcResult<()> {
        self.selected_profile_index = index;
        if index < self.profile_store.profile_values.len() {
            let profile = self.profile_store.profile_values[index].clone();
            self.reset_customization_sheet_based_on_profile(&profile)?;
        }
        Ok(())
    }

    /// Deletes a profile at `index` (`deleteProfileAction:` completion handler).
    pub fn delete_profile(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.profile_store.profile_names.len()
            || index >= self.profile_store.profile_values.len()
        {
            return Err(VlcError::InvalidArg(format!(
                "profile index {index} out of bounds"
            )));
        }
        self.profile_store.profile_names.remove(index);
        self.profile_store.profile_values.remove(index);
        if !self.profile_store.profile_values.is_empty() {
            let next_idx = self
                .selected_profile_index
                .min(self.profile_store.profile_values.len() - 1);
            self.switch_profile(next_idx)?;
        }
        Ok(())
    }

    /// Saves the current customization state as a new named profile (`newProfileAction:`).
    pub fn save_new_profile(&mut self, name: &str) -> VlcResult<()> {
        if name.is_empty() {
            return Err(VlcError::InvalidArg(
                "profile name must not be empty".to_string(),
            ));
        }
        self.update_current_profile();
        let serialized = self.current_profile.to_profile_string();
        self.profile_store.profile_names.push(name.to_string());
        self.profile_store.profile_values.push(serialized);
        let new_index = self.profile_store.profile_names.len() - 1;
        self.switch_profile(new_index)
    }

    /// Switches destination panel to File mode (`iWantAFile:`).
    pub fn i_want_a_file(&mut self) {
        self.destination_mode = DestinationMode::File;
        self.b_streaming = false;
        self.ok_button_title = "Save".to_string();
    }

    /// Switches destination panel to Stream mode (`iWantAStream:`).
    pub fn i_want_a_stream(&mut self) {
        self.destination_mode = DestinationMode::Stream;
        self.b_streaming = true;
        self.ok_button_title = "Stream".to_string();
    }

    /// Resets destination fields (`resetDestination`).
    pub fn reset_destination(&mut self) {
        self.output_destination.clear();
        self.file_destination_hidden = true;
        self.file_destination_display_name.clear();
        self.stream_panel.destination_url_label = "Select Streaming Method".to_string();
        self.b_streaming = false;
        self.update_ok_button();
    }

    /// Cancels destination selection (`cancelDestination:`).
    pub fn cancel_destination(&mut self) {
        self.destination_mode = DestinationMode::Unselected;
        self.reset_destination();
    }

    /// Suggests the default output filename (stem + suggested extension) for a file save dialog,
    /// mirroring `browseFileDestination:`.
    pub fn suggested_output_filename(&self) -> Option<String> {
        let ext = self.current_profile.suggested_file_extension()?;
        let path = file_url_to_path(&self.mrl)?;
        let stem = Path::new(&path).file_stem()?.to_str()?;
        if stem.is_empty() {
            return None;
        }
        Some(format!("{stem}.{ext}"))
    }

    /// Validates and records a chosen file destination (`browseFileDestination:` + `panel:validateURL:error:`).
    pub fn set_file_destination(&mut self, destination_path: &str) -> VlcResult<()> {
        ensure_distinct_url_resources(&self.mrl, destination_path)?;
        self.output_destination = destination_path.to_string();
        self.file_destination_display_name = Path::new(destination_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(destination_path)
            .to_string();
        self.file_destination_hidden = false;
        self.update_ok_button();
        Ok(())
    }

    /// Applies customization sheet values into `current_profile` (`closeCustomizationSheet:` with OK).
    pub fn close_customization_sheet(&mut self, apply: bool) {
        if apply {
            self.update_current_profile();
        }
    }

    /// Updates enabled state of video customization controls (`videoSettingsChanged:`).
    pub fn video_settings_changed(&mut self) {
        let vid_on = self.customization.vid_enabled;
        let keep_off = !self.customization.vid_keep;
        self.customization.vid_settings_enabled = vid_on && keep_off;
        self.customization.vid_keep_enabled = vid_on;
    }

    /// Updates enabled state of audio customization controls (`audioSettingsChanged:`).
    pub fn audio_settings_changed(&mut self) {
        let aud_on = self.customization.aud_enabled;
        let keep_off = !self.customization.aud_keep;
        self.customization.aud_settings_enabled = aud_on && keep_off;
        self.customization.aud_keep_enabled = aud_on;
    }

    /// Updates enabled state of subtitle customization controls (`subSettingsChanged:`).
    pub fn sub_settings_changed(&mut self) {
        self.customization.subs_settings_enabled = self.customization.subs_enabled;
    }

    /// Selects the encapsulation cell matching `format` (`selectCellByEncapsulationFormat:`).
    pub fn select_cell_by_encapsulation_format(&mut self, format: &str) -> VlcResult<()> {
        match EncapsulationFormat::from_format_str(format) {
            Some(encap) => {
                self.customization.selected_encap = Some(encap);
                Ok(())
            }
            None => Err(VlcError::InvalidArg(format!(
                "CAS: unknown encap format requested for customization: '{format}'"
            ))),
        }
    }

    /// Returns the currently selected encapsulation format or file extension (`currentEncapsulationFormatAsFileExtension:`).
    pub fn current_encapsulation_format_as_file_extension(&self, as_extension: bool) -> &'static str {
        match self.customization.selected_encap {
            Some(encap) => encap.as_str(as_extension),
            None => "none",
        }
    }

    /// Loads a 16-field profile string into the customization sheet state (`resetCustomizationSheetBasedOnProfile:`).
    pub fn reset_customization_sheet_based_on_profile(&mut self, profile_str: &str) -> VlcResult<()> {
        let parsed = CasProfile::parse(profile_str)?;
        let c = &parsed.fields;

        let _ = self.select_cell_by_encapsulation_format(&c[0]);
        self.customization.vid_enabled = parse_c_int(&c[1]) != 0;
        self.customization.aud_enabled = parse_c_int(&c[2]) != 0;
        self.customization.subs_enabled = parse_c_int(&c[3]) != 0;
        self.customization.vid_bitrate = parse_c_int(&c[5]);
        self.customization.vid_scale_title = c[6].clone();
        self.customization.vid_framerate = parse_c_int(&c[7]);
        self.customization.vid_width = c[8].clone();
        self.customization.vid_height = c[9].clone();
        self.customization.aud_bitrate = parse_c_int(&c[11]);
        self.customization.aud_channels = parse_c_int(&c[12]);
        self.customization.aud_samplerate_title = c[13].clone();
        self.customization.subs_overlay = parse_c_int(&c[15]) != 0;

        let vid_codec = c[4].as_str();
        let video_keep = vid_codec == "copy";
        self.customization.vid_keep = video_keep;
        if vid_codec == "none" || vid_codec == "0" || video_keep {
            self.customization.vid_codec_index = None;
        } else {
            self.customization.vid_codec_index =
                VIDEO_CODEC_IDS.iter().position(|&id| id == vid_codec);
        }

        let aud_codec = c[10].as_str();
        let audio_keep = aud_codec == "copy";
        self.customization.aud_keep = audio_keep;
        if aud_codec == "none" || aud_codec == "0" || audio_keep {
            self.customization.aud_codec_index = None;
        } else {
            self.customization.aud_codec_index =
                AUDIO_CODEC_IDS.iter().position(|&id| id == aud_codec);
        }

        let sub_codec = c[14].as_str();
        if sub_codec == "none" || sub_codec == "0" {
            self.customization.subs_codec_index = None;
        } else {
            self.customization.subs_codec_index =
                SUBTITLE_CODEC_IDS.iter().position(|&id| id == sub_codec);
        }

        self.video_settings_changed();
        self.audio_settings_changed();
        self.sub_settings_changed();

        self.current_profile = parsed;
        Ok(())
    }

    /// Rebuilds `current_profile` from `self.customization` (`updateCurrentProfile`).
    pub fn update_current_profile(&mut self) {
        let mut fields = Vec::with_capacity(CAS_PROFILE_FIELD_COUNT);
        fields.push(
            self.current_encapsulation_format_as_file_extension(false)
                .to_string(),
        );
        fields.push(if self.customization.vid_enabled { "1" } else { "0" }.to_string());
        fields.push(if self.customization.aud_enabled { "1" } else { "0" }.to_string());
        fields.push(if self.customization.subs_enabled { "1" } else { "0" }.to_string());

        let video_codec = if self.customization.vid_keep {
            "copy"
        } else if let Some(idx) = self.customization.vid_codec_index {
            VIDEO_CODEC_IDS.get(idx).copied().unwrap_or("none")
        } else {
            "none"
        };
        fields.push(video_codec.to_string());

        fields.push(self.customization.vid_bitrate.to_string());
        // Upstream line 1110: [[[_customizeVidScalePopup selectedItem] title] intValue]
        fields.push(parse_c_int(&self.customization.vid_scale_title).to_string());
        fields.push(self.customization.vid_framerate.to_string());
        fields.push(parse_c_int(&self.customization.vid_width).to_string());
        fields.push(parse_c_int(&self.customization.vid_height).to_string());

        let audio_codec = if self.customization.aud_keep {
            "copy"
        } else if let Some(idx) = self.customization.aud_codec_index {
            AUDIO_CODEC_IDS.get(idx).copied().unwrap_or("none")
        } else {
            "none"
        };
        fields.push(audio_codec.to_string());

        fields.push(self.customization.aud_bitrate.to_string());
        fields.push(self.customization.aud_channels.to_string());
        fields.push(self.customization.aud_samplerate_title.clone());

        let subs_codec = if let Some(idx) = self.customization.subs_codec_index {
            SUBTITLE_CODEC_IDS.get(idx).copied().unwrap_or("none")
        } else {
            "none"
        };
        fields.push(subs_codec.to_string());
        fields.push(if self.customization.subs_overlay { "1" } else { "0" }.to_string());

        self.current_profile = CasProfile { fields };
    }

    /// Updates stream panel control enablement when stream type changes (`streamTypeToggle:`).
    pub fn stream_type_toggle(&mut self, stream_type: StreamType) {
        self.stream_panel.stream_type = stream_type;
        match stream_type {
            StreamType::Http | StreamType::Mmsh => {
                self.stream_panel.ttl_enabled = false;
                self.stream_panel.ttl_stepper_enabled = false;
                self.stream_panel.sap_enabled = false;
                self.stream_panel.sdp_matrix_enabled = false;
            }
            StreamType::Rtp => {
                self.stream_panel.ttl_enabled = true;
                self.stream_panel.ttl_stepper_enabled = true;
                self.stream_panel.sap_enabled = true;
                self.stream_panel.sdp_matrix_enabled = true;
            }
            StreamType::Udp => {
                self.stream_panel.ttl_enabled = true;
                self.stream_panel.ttl_stepper_enabled = true;
                self.stream_panel.sap_enabled = true;
                self.stream_panel.sdp_matrix_enabled = false;
            }
        }
        self.stream_announcement_toggle();
    }

    /// Updates SAP channel and SDP input enablement (`streamAnnouncementToggle:`).
    pub fn stream_announcement_toggle(&mut self) {
        self.stream_panel.channel_field_enabled =
            self.stream_panel.sap_checked && self.stream_panel.sap_enabled;
        self.stream_panel.sdp_field_enabled =
            self.stream_panel.sdp_matrix_enabled && self.stream_panel.sdp_mode != SdpMode::None;
        self.stream_panel.sdp_browse_enabled =
            self.stream_panel.sdp_mode == SdpMode::ExportFile;
    }

    /// Validates and applies the Stream panel inputs (`closeStreamPanel:`).
    pub fn close_stream_panel(&mut self, apply: bool) -> VlcResult<()> {
        if !apply {
            return Ok(());
        }

        let sp = &mut self.stream_panel;
        let mut label_content = format!(
            "{} stream to {}:{}",
            sp.stream_type.title(),
            sp.address,
            sp.port
        );
        if sp.stream_type.index() > 1 {
            label_content.push_str(&format!(" (\"{}\")", sp.channel_name));
        }
        sp.destination_url_label = label_content;

        if sp.address.is_empty() {
            return Err(VlcError::InvalidArg(
                "No Address given: In order to stream, a valid destination address is required."
                    .to_string(),
            ));
        }
        if sp.sap_checked && sp.channel_name.is_empty() {
            return Err(VlcError::InvalidArg(
                "No Channel Name given: SAP stream announcement is enabled. However, no channel name is provided."
                    .to_string(),
            ));
        }
        if sp.sdp_matrix_enabled && sp.sdp_mode != SdpMode::None && sp.sdp_field.is_empty() {
            return Err(VlcError::InvalidArg(
                "No SDP URL given: A SDP export is requested, but no URL is provided."
                    .to_string(),
            ));
        }

        self.output_destination = sp.address.clone();
        self.update_ok_button();
        Ok(())
    }

    /// Composes the `:sout=#transcode{...}:standard{...}` / `:rtp{...}` option string (`composedOptions`).
    pub fn composed_options(&self) -> VlcResult<String> {
        let p = &self.current_profile.fields;
        if p.len() != CAS_PROFILE_FIELD_COUNT {
            return Err(VlcError::InvalidArg(
                "CAS: invalid currentProfile field count".to_string(),
            ));
        }

        let mut out = String::from(":sout=#transcode{");
        let mut have_video = true;

        if parse_c_int(&p[1]) != 0 {
            if p[4] != "copy" {
                out.push_str("vcodec=");
                out.push_str(&p[4]);
                if parse_c_int(&p[5]) > 0 {
                    out.push_str(",vb=");
                    out.push_str(&p[5]);
                }
                if parse_c_float(&p[6]) > 0.0 {
                    out.push_str(",scale=");
                    out.push_str(&p[6]);
                }
                if parse_c_float(&p[7]) > 0.0 {
                    out.push_str(",fps=");
                    out.push_str(&p[7]);
                }
                if parse_c_int(&p[8]) > 0 {
                    out.push_str(",width=");
                    out.push_str(&p[8]);
                }
                if parse_c_int(&p[9]) > 0 {
                    out.push_str(",height=");
                    out.push_str(&p[9]);
                }
            } else {
                have_video = false;
            }
        } else {
            out.push_str("vcodec=none");
        }

        let mut have_audio = true;
        if parse_c_int(&p[2]) != 0 {
            if p[10] != "copy" {
                if have_video {
                    out.push(',');
                }
                out.push_str("acodec=");
                out.push_str(&p[10]);
                out.push_str(",ab=");
                out.push_str(&p[11]);
                out.push_str(",channels=");
                out.push_str(&p[12]);
                out.push_str(",samplerate=");
                out.push_str(&p[13]);
            } else {
                have_audio = false;
            }
        } else {
            if have_video {
                out.push(',');
            }
            out.push_str("acodec=none");
        }

        // Note: upstream line 1026 checks `if ([self.currentProfile objectAtIndex:3])` (non-nil NSString),
        // which is always true for a 16-element profile, so `scodec=...` is always emitted.
        if have_video || have_audio {
            out.push(',');
        }
        out.push_str("scodec=");
        out.push_str(&p[14]);
        if parse_c_int(&p[15]) != 0 {
            out.push_str(",soverlay");
        }

        out.push('}');

        if !self.b_streaming {
            out.push_str(":standard{mux=");
            out.push_str(&p[0]);
            let escaped = config_string_escape(&self.output_destination);
            out.push_str(",access=file{no-overwrite,no-format},dst=\"");
            out.push_str(&escaped);
            out.push_str("\"}");
        } else {
            let destination = format!("\"{}:{}\"", self.output_destination, self.stream_panel.port);
            match self.stream_panel.stream_type {
                StreamType::Rtp => {
                    out.push_str(":rtp{mux=ts,dst=");
                    out.push_str(&self.output_destination);
                    out.push_str(",port=");
                    out.push_str(&self.stream_panel.port);
                }
                StreamType::Udp => {
                    out.push_str(":standard{mux=ts,dst=");
                    out.push_str(&destination);
                    out.push_str(",access=udp");
                }
                StreamType::Mmsh => {
                    out.push_str(":standard{mux=asfh,dst=");
                    out.push_str(&destination);
                    out.push_str(",access=mmsh");
                }
                StreamType::Http => {
                    out.push_str(":standard{mux=");
                    out.push_str(&p[0]);
                    out.push_str(",dst=");
                    out.push_str(&destination);
                    out.push_str(",access=http");
                }
            }

            if self.stream_panel.sap_checked {
                out.push_str(",sap,name=\"");
                out.push_str(&self.stream_panel.channel_name);
                out.push('"');
            }

            match self.stream_panel.sdp_mode {
                SdpMode::None => {}
                SdpMode::Http => {
                    out.push_str(",sdp=\"http://");
                    out.push_str(&self.stream_panel.sdp_field);
                    out.push('"');
                }
                SdpMode::Rtsp => {
                    out.push_str(",sdp=\"rtsp://");
                    out.push_str(&self.stream_panel.sdp_field);
                    out.push('"');
                }
                SdpMode::ExportFile => {
                    out.push_str(",sdp=\"");
                    out.push_str(&vlc_path_to_uri(&self.stream_panel.sdp_field));
                    out.push('"');
                }
            }

            out.push('}');
        }

        Ok(out)
    }

    /// Validates selections, builds [`OpenInputMetadata`], and marks the window closed (`finalizePanel:`).
    pub fn finalize_panel(&mut self) -> VlcResult<OpenInputMetadata> {
        if self.b_streaming {
            if self.stream_panel.stream_type == StreamType::Http {
                let mux_format = self.current_profile.container();
                if matches!(mux_format, "wav" | "mov" | "mp4" | "mkv") {
                    let ext = self
                        .current_encapsulation_format_as_file_extension(true)
                        .to_ascii_uppercase();
                    return Err(VlcError::Unsupported(format!(
                        "Invalid container format for HTTP streaming: Media encapsulated as {ext} cannot be streamed through the HTTP protocol for technical reasons."
                    )));
                }
            }
        } else {
            ensure_distinct_url_resources(&self.mrl, &self.output_destination)?;
        }

        let output_options = self.composed_options()?;
        let mut playback_options = vec![output_options];
        if self.b_streaming {
            playback_options.push(format!("ttl={}", self.stream_panel.ttl));
        }

        let item_name = if self.drop_in_media_label.is_empty() {
            self.mrl.clone()
        } else {
            self.drop_in_media_label.clone()
        };

        self.window_closed = true;

        Ok(OpenInputMetadata {
            mrl_string: self.mrl.clone(),
            item_name,
            playback_options,
        })
    }
}

/// Ensures `source_mrl` and `destination_path` do not resolve to the same local file resource,
/// mirroring `EnsureDistinctURLResources`.
pub fn ensure_distinct_url_resources(source_mrl: &str, destination_path: &str) -> VlcResult<()> {
    if source_mrl.is_empty() || destination_path.is_empty() {
        return Ok(());
    }

    let Some(source_path) = file_url_to_path(source_mrl) else {
        return Ok(());
    };
    if source_path.is_empty() {
        return Ok(());
    }

    let same_canonical = match (
        std::fs::canonicalize(&source_path),
        std::fs::canonicalize(destination_path),
    ) {
        (Ok(src), Ok(dst)) => src == dst,
        _ => false,
    };

    if !same_canonical && !paths_lexically_equal(&source_path, destination_path) {
        return Ok(());
    }

    Err(VlcError::InvalidArg(
        "The destination is the source file. Choose a different destination.".to_string(),
    ))
}

/// Escapes backslashes, double quotes, and single quotes like VLC's `config_StringEscape`.
pub fn config_string_escape(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' | '"' | '\'' => {
                escaped.push('\\');
                escaped.push(ch);
            }
            _ => escaped.push(ch),
        }
    }
    escaped
}

/// Converts a filesystem path to a `file://` URI with RFC 3986 percent-encoding (`vlc_path2uri`).
pub fn vlc_path_to_uri(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    let mut encoded = String::from("file://");
    if !normalized.starts_with('/') {
        encoded.push('/');
    }
    for byte in normalized.as_bytes() {
        let ch = *byte;
        let unreserved = ch.is_ascii_alphanumeric()
            || matches!(ch, b'/' | b'-' | b'.' | b'_' | b'~' | b':');
        if unreserved {
            encoded.push(ch as char);
        } else {
            encoded.push('%');
            encoded.push(hex_upper(ch >> 4));
            encoded.push(hex_upper(ch & 0x0f));
        }
    }
    encoded
}

/// Extracts and percent-decodes the path component of a `file://` URL.
pub fn file_url_to_path(url: &str) -> Option<String> {
    let rest = url.strip_prefix("file://")?;
    let path_part = if let Some(after_localhost) = rest.strip_prefix("localhost/") {
        format!("/{after_localhost}")
    } else if rest.starts_with('/') {
        rest.to_string()
    } else {
        return None;
    };
    let decoded = percent_decode(&path_part);
    // Strip leading slash on Windows drive paths like `/C:/foo` when appropriate.
    if decoded.len() >= 3
        && decoded.as_bytes()[0] == b'/'
        && decoded.as_bytes()[1].is_ascii_alphabetic()
        && decoded.as_bytes()[2] == b':'
    {
        Some(decoded[1..].to_string())
    } else {
        Some(decoded)
    }
}

fn hex_upper(nibble: u8) -> char {
    match nibble & 0x0f {
        0..=9 => (b'0' + nibble) as char,
        10..=15 => (b'A' + (nibble - 10)) as char,
        _ => '0',
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (from_hex(bytes[i + 1]), from_hex(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn from_hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn paths_lexically_equal(a: &str, b: &str) -> bool {
    let pa: PathBuf = Path::new(a).components().collect();
    let pb: PathBuf = Path::new(b).components().collect();
    pa == pb
}

/// Mirrors Objective-C `[NSString intValue]`: trims leading whitespace and parses leading signed digits,
/// returning 0 if no digits are found.
fn parse_c_int(s: &str) -> i32 {
    let trimmed = s.trim_start();
    let mut end = 0;
    for (idx, ch) in trimmed.char_indices() {
        if idx == 0 && (ch == '-' || ch == '+') {
            end = idx + ch.len_utf8();
        } else if ch.is_ascii_digit() {
            end = idx + ch.len_utf8();
        } else {
            break;
        }
    }
    trimmed[..end].parse::<i32>().unwrap_or(0)
}

/// Mirrors Objective-C `[NSString floatValue]`: parses leading decimal float prefix, returning 0.0 on failure.
fn parse_c_float(s: &str) -> f32 {
    let trimmed = s.trim_start();
    let mut end = 0;
    let mut seen_dot = false;
    for (idx, ch) in trimmed.char_indices() {
        if idx == 0 && (ch == '-' || ch == '+') {
            end = idx + ch.len_utf8();
        } else if ch.is_ascii_digit() {
            end = idx + ch.len_utf8();
        } else if ch == '.' && !seen_dot {
            seen_dot = true;
            end = idx + 1;
        } else {
            break;
        }
    }
    trimmed[..end].parse::<f32>().unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_profiles_parse_and_suggest_extensions() {
        assert_eq!(DEFAULT_PROFILES.len(), DEFAULT_PROFILE_NAMES.len());
        let mp4 = CasProfile::parse(DEFAULT_PROFILES[0]).expect("valid mp4 profile");
        assert_eq!(mp4.suggested_file_extension(), Some("m4v"));

        let raw_mp3 = CasProfile::parse(DEFAULT_PROFILES[9]).expect("valid raw mp3 profile");
        assert_eq!(raw_mp3.suggested_file_extension(), Some("mp3"));

        let raw_flac = CasProfile::parse(DEFAULT_PROFILES[11]).expect("valid raw flac profile");
        assert_eq!(raw_flac.suggested_file_extension(), Some("flac"));

        let wav = CasProfile::parse(DEFAULT_PROFILES[12]).expect("valid wav profile");
        assert_eq!(wav.suggested_file_extension(), Some("wav"));

        assert!(CasProfile::parse("mp4;1;1").is_err());
    }

    #[test]
    fn compose_file_transcode_options_escapes_destination() {
        let mut ctrl = VlcConvertAndSaveWindowController::new();
        ctrl.set_input_mrl("file:///tmp/input%20clip.mov");
        ctrl.i_want_a_file();
        ctrl.set_file_destination("/tmp/out\"quoted\"\\file.m4v")
            .expect("distinct destination");

        let opts = ctrl.composed_options().expect("composed options");
        assert_eq!(
            opts,
            ":sout=#transcode{vcodec=h264,acodec=mpga,ab=128,channels=2,samplerate=44100,scodec=0,soverlay}:standard{mux=mp4,access=file{no-overwrite,no-format},dst=\"/tmp/out\\\"quoted\\\"\\\\file.m4v\"}"
        );
    }

    #[test]
    fn distinct_url_check_blocks_same_file_and_http_streaming_blocks_mp4() {
        let err = ensure_distinct_url_resources("file:///tmp/movie.mp4", "/tmp/movie.mp4");
        assert!(err.is_err());

        let mut ctrl = VlcConvertAndSaveWindowController::new();
        ctrl.set_input_mrl("file:///tmp/movie.mp4");
        ctrl.i_want_a_stream();
        ctrl.stream_type_toggle(StreamType::Http);
        ctrl.stream_panel.address = "127.0.0.1".to_string();
        ctrl.close_stream_panel(true).expect("valid HTTP stream");
        assert!(ctrl.finalize_panel().is_err());
    }

    #[test]
    fn stream_panel_toggles_and_rtp_composed_options() {
        let mut ctrl = VlcConvertAndSaveWindowController::new();
        ctrl.switch_profile(2).expect("TS H.264 profile");
        ctrl.set_input_mrl("file:///tmp/source.mkv");
        ctrl.i_want_a_stream();
        ctrl.stream_type_toggle(StreamType::Rtp);
        assert!(ctrl.stream_panel.ttl_enabled);
        assert!(ctrl.stream_panel.sap_enabled);
        assert!(ctrl.stream_panel.sdp_matrix_enabled);

        ctrl.stream_panel.address = "239.255.1.1".to_string();
        ctrl.stream_panel.port = "5004".to_string();
        ctrl.stream_panel.ttl = 5;
        ctrl.stream_panel.sap_checked = true;
        ctrl.stream_panel.channel_name = "MyStream".to_string();
        ctrl.stream_panel.sdp_mode = SdpMode::Rtsp;
        ctrl.stream_panel.sdp_field = "192.168.1.10:8554/live.sdp".to_string();
        ctrl.stream_announcement_toggle();
        assert!(ctrl.stream_panel.channel_field_enabled);
        assert!(ctrl.stream_panel.sdp_field_enabled);

        ctrl.close_stream_panel(true).expect("valid RTP stream");
        let meta = ctrl.finalize_panel().expect("finalize succeeds");
        assert!(meta.playback_options[0].contains(":rtp{mux=ts,dst=239.255.1.1,port=5004,sap,name=\"MyStream\",sdp=\"rtsp://192.168.1.10:8554/live.sdp\"}"));
        assert_eq!(meta.playback_options[1], "ttl=5");
        assert!(ctrl.window_closed);
    }

    #[test]
    fn customization_sheet_round_trip_and_profile_management() {
        let mut ctrl = VlcConvertAndSaveWindowController::new();
        ctrl.customization.selected_encap = Some(EncapsulationFormat::Mkv);
        ctrl.customization.vid_enabled = true;
        ctrl.customization.vid_keep = true;
        ctrl.video_settings_changed();
        assert!(!ctrl.customization.vid_settings_enabled);
        assert!(ctrl.customization.vid_keep_enabled);

        ctrl.customization.aud_enabled = true;
        ctrl.customization.aud_keep = false;
        ctrl.customization.aud_codec_index = Some(3); // opus
        ctrl.audio_settings_changed();
        assert!(ctrl.customization.aud_settings_enabled);

        ctrl.save_new_profile("Custom MKV Opus").expect("save new");
        assert_eq!(ctrl.profile_store.profile_names.last().map(String::as_str), Some("Custom MKV Opus"));
        assert!(ctrl.current_profile.fields[0] == "mkv");
        assert!(ctrl.current_profile.fields[4] == "copy");
        assert!(ctrl.current_profile.fields[10] == "opus");

        let last_idx = ctrl.profile_store.profile_names.len() - 1;
        ctrl.delete_profile(last_idx).expect("delete custom");
        assert_eq!(ctrl.profile_store.profile_names.len(), DEFAULT_PROFILE_NAMES.len());
    }
}
