//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/convertandsave/VLCOutput.m`.
//!
//! Upstream source: `modules/gui/macosx/windows/convertandsave/VLCOutput.m`
//! Upstream copyright: (C) 2002-2015 VLC authors and VideoLAN
//! License: GPL-2.0-or-later (compatible with MediaStrike LGPL-2.1-or-later / GPL-2.0-or-later provenance).
//!
//! Provides the state model, UI enable/disable rules, transcode option builder,
//! stream announcement mutual-exclusion logic, save-panel filename helper, and
//! `:sout=#...` / `:demux=dump` MRL generation for the macOS Output dialog.

use crate::prelude::{VlcError, VlcResult, VlcValue};

/// Available encapsulation muxer display labels (`awakeFromNib`).
pub const MUXERS: [&str; 9] = [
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

/// Available audio channel presets (`awakeFromNib`).
pub const AUDIO_CHANNELS: [&str; 4] = ["1", "2", "4", "6"];

/// Available audio bitrate presets in kb/s (`awakeFromNib`).
pub const AUDIO_BITRATES: [&str; 8] = ["16", "32", "64", "96", "128", "192", "256", "512"];

/// Available video bitrate presets in kb/s (`awakeFromNib`).
pub const VIDEO_BITRATES: [&str; 13] = [
    "16", "32", "64", "96", "128", "192", "256", "384", "512", "768", "1024", "2048", "3072",
];

/// Available video scale presets (`awakeFromNib`).
pub const VIDEO_SCALES: [&str; 8] = ["0.25", "0.5", "0.75", "1", "1.25", "1.5", "1.75", "2"];

/// Available audio codec fourcc/names (`awakeFromNib`).
pub const AUDIO_CODECS: [&str; 7] = ["mpga", "mp3 ", "mp4a", "a52 ", "vorb", "flac", "spx "];

/// Available video codec fourcc/names (`awakeFromNib`).
pub const VIDEO_CODECS: [&str; 12] = [
    "mp1v", "mp2v", "mp4v", "DIV1", "DIV2", "DIV3", "h263", "h264", "WMV1", "WMV2", "MJPG", "theo",
];

/// Available stream transport labels (`awakeFromNib`).
pub const STREAM_TYPES: [&str; 4] = ["HTTP", "MMSH", "UDP", "RTP"];

/// VLC configuration key updated by `TTLChanged:`.
pub const CONFIG_KEY_TTL: &str = "ttl";

/// Output destination mode (`File` vs `Stream`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OutputMethod {
    #[default]
    File,
    Stream,
}

impl OutputMethod {
    /// Returns the localized/canonical UI label used in `VLCOutput.m`.
    pub const fn label(self) -> &'static str {
        match self {
            Self::File => "File",
            Self::Stream => "Stream",
        }
    }

    /// Parses an output method label.
    pub fn from_label(label: &str) -> VlcResult<Self> {
        match label {
            "File" => Ok(Self::File),
            "Stream" => Ok(Self::Stream),
            other => Err(VlcError::InvalidArg(format!(
                "unknown output method: {other}"
            ))),
        }
    }
}

/// Network streaming protocol selected in `_streamTypePopup`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StreamType {
    #[default]
    Http,
    Mmsh,
    Udp,
    Rtp,
}

impl StreamType {
    /// Popup display title (`HTTP`, `MMSH`, `UDP`, `RTP`).
    pub const fn label(self) -> &'static str {
        match self {
            Self::Http => "HTTP",
            Self::Mmsh => "MMSH",
            Self::Udp => "UDP",
            Self::Rtp => "RTP",
        }
    }

    /// Lowercase access module name used in `standard{access=...}`.
    pub const fn access_name(self) -> &'static str {
        match self {
            Self::Http => "http",
            Self::Mmsh => "mmsh",
            Self::Udp => "udp",
            Self::Rtp => "rtp",
        }
    }

    /// Parses a popup title into a `StreamType`.
    pub fn from_label(label: &str) -> VlcResult<Self> {
        match label {
            "HTTP" => Ok(Self::Http),
            "MMSH" => Ok(Self::Mmsh),
            "UDP" => Ok(Self::Udp),
            "RTP" => Ok(Self::Rtp),
            other => Err(VlcError::InvalidArg(format!(
                "unknown stream type: {other}"
            ))),
        }
    }
}

/// Encapsulation method selectable in `_muxSelectorPopup`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum OutputMuxer {
    #[default]
    MpegTs = 0,
    MpegPs = 1,
    Mpeg1 = 2,
    Ogg = 3,
    Avi = 4,
    Asf = 5,
    Mpeg4 = 6,
    Quicktime = 7,
    Raw = 8,
}

impl OutputMuxer {
    /// Zero-based index in `_muxSelectorPopup`.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Converts a popup index into an `OutputMuxer`.
    pub fn from_index(index: usize) -> VlcResult<Self> {
        match index {
            0 => Ok(Self::MpegTs),
            1 => Ok(Self::MpegPs),
            2 => Ok(Self::Mpeg1),
            3 => Ok(Self::Ogg),
            4 => Ok(Self::Avi),
            5 => Ok(Self::Asf),
            6 => Ok(Self::Mpeg4),
            7 => Ok(Self::Quicktime),
            8 => Ok(Self::Raw),
            other => Err(VlcError::InvalidArg(format!(
                "muxer index out of range: {other}"
            ))),
        }
    }

    /// Display label in `_muxSelectorPopup`.
    pub const fn label(self) -> &'static str {
        MUXERS[self.index()]
    }

    /// Parses a display label from `_muxSelectorPopup`.
    pub fn from_label(label: &str) -> VlcResult<Self> {
        match label {
            "MPEG TS" => Ok(Self::MpegTs),
            "MPEG PS" => Ok(Self::MpegPs),
            "MPEG 1" => Ok(Self::Mpeg1),
            "Ogg" => Ok(Self::Ogg),
            "AVI" => Ok(Self::Avi),
            "ASF" => Ok(Self::Asf),
            "MPEG 4" => Ok(Self::Mpeg4),
            "Quicktime" => Ok(Self::Quicktime),
            "Raw" => Ok(Self::Raw),
            other => Err(VlcError::InvalidArg(format!("unknown muxer: {other}"))),
        }
    }

    /// Stream-output `mux=` identifier used in `outputInfoChanged:`.
    pub const fn sout_mux_name(self) -> &'static str {
        match self {
            Self::MpegTs => "ts",
            Self::MpegPs => "ps",
            Self::Mpeg1 => "mpeg1",
            Self::Ogg => "ogg",
            Self::Avi => "avi",
            Self::Asf => "asf",
            Self::Mpeg4 => "mp4",
            Self::Quicktime => "mov",
            Self::Raw => "raw",
        }
    }

    /// Default file extension used by `outputFileBrowse:`.
    pub const fn file_extension(self) -> &'static str {
        match self {
            Self::MpegTs => "ts",
            Self::MpegPs => "vob",
            Self::Mpeg1 => "mpg",
            Self::Ogg => "ogm",
            Self::Avi => "avi",
            Self::Asf => "asf",
            Self::Mpeg4 => "mp4",
            Self::Quicktime => "mov",
            Self::Raw => "raw",
        }
    }

    /// Default file name populated in `NSSavePanel` by `outputFileBrowse:`.
    pub fn default_save_filename(self) -> String {
        format!("vlc-output.{}", self.file_extension())
    }
}

/// Which announcement checkbox triggered `announceChanged:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AnnounceSender {
    Sap,
    Rtsp,
    Http,
    File,
}

/// Save-panel metadata returned by `VlcOutput::prepare_file_browse`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SavePanelSpec {
    pub title: String,
    pub prompt: String,
    pub name_field: String,
}

/// Enablement flags mirroring the Cocoa control states managed in `VLCOutput.m`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OutputUiEnablement {
    pub file_text_field: bool,
    pub browse_button: bool,
    pub dump_checkbox: bool,
    pub stream_address_text_field: bool,
    pub stream_port_controls: bool,
    pub stream_ttl_controls: bool,
    pub stream_type_popup: bool,
    pub mux_selector_popup: bool,
    pub mux_items: [bool; 9],
    pub sap_checkbox: bool,
    pub rtsp_checkbox: bool,
    pub http_checkbox: bool,
    pub file_checkbox: bool,
    pub channel_name_text_field: bool,
    pub sdp_url_text_field: bool,
    pub transcode_video_controls: bool,
    pub transcode_audio_controls: bool,
}

impl Default for OutputUiEnablement {
    fn default() -> Self {
        Self {
            file_text_field: true,
            browse_button: true,
            dump_checkbox: true,
            stream_address_text_field: false,
            stream_port_controls: false,
            stream_ttl_controls: false,
            stream_type_popup: false,
            mux_selector_popup: true,
            mux_items: [true; 9],
            sap_checkbox: false,
            rtsp_checkbox: false,
            http_checkbox: false,
            file_checkbox: false,
            channel_name_text_field: false,
            sdp_url_text_field: false,
            transcode_video_controls: false,
            transcode_audio_controls: false,
        }
    }
}

/// Pure-Rust controller state ported from `VLCOutput` (`VLCOutput.h` / `VLCOutput.m`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcOutput {
    pub sheet_open: bool,
    pub display_on_local_screen: bool,
    pub output_method: OutputMethod,
    pub file_path: String,
    pub dump_raw_input: bool,
    pub stream_address: String,
    pub stream_port: String,
    pub stream_ttl: i32,
    pub stream_type: StreamType,
    pub selected_muxer: OutputMuxer,

    pub transcode_video_enabled: bool,
    pub transcode_video_codec: String,
    pub transcode_video_bitrate: String,
    pub transcode_video_scale: String,

    pub transcode_audio_enabled: bool,
    pub transcode_audio_codec: String,
    pub transcode_audio_bitrate: String,
    pub transcode_audio_channels: String,

    pub sap_announce: bool,
    pub rtsp_announce: bool,
    pub http_announce: bool,
    pub file_announce: bool,
    pub channel_name: String,
    pub sdp_url: String,

    pub ui: OutputUiEnablement,
    last_ttl_config: Option<VlcValue>,
    transcode_fragment: String,
    sout_mrl: Vec<String>,
}

impl Default for VlcOutput {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcOutput {
    /// Initializes a `VlcOutput` instance mirroring `awakeFromNib` defaults.
    pub fn new() -> Self {
        let mut out = Self {
            sheet_open: false,
            display_on_local_screen: false,
            output_method: OutputMethod::File,
            file_path: String::new(),
            dump_raw_input: false,
            stream_address: String::new(),
            stream_port: String::new(),
            stream_ttl: 0,
            stream_type: StreamType::Http,
            selected_muxer: OutputMuxer::MpegTs,
            transcode_video_enabled: false,
            transcode_video_codec: VIDEO_CODECS[0].to_string(),
            transcode_video_bitrate: VIDEO_BITRATES[0].to_string(),
            transcode_video_scale: "1".to_string(),
            transcode_audio_enabled: false,
            transcode_audio_codec: AUDIO_CODECS[0].to_string(),
            transcode_audio_bitrate: AUDIO_BITRATES[0].to_string(),
            transcode_audio_channels: AUDIO_CHANNELS[0].to_string(),
            sap_announce: false,
            rtsp_announce: false,
            http_announce: false,
            file_announce: false,
            channel_name: String::new(),
            sdp_url: String::new(),
            ui: OutputUiEnablement::default(),
            last_ttl_config: None,
            transcode_fragment: String::new(),
            sout_mrl: Vec::new(),
        };
        out.transcode_changed();
        out.output_method_changed();
        out
    }

    /// Returns the generated `:sout=#...` or `:demux=dump` MRL list (`soutMRL`).
    pub fn sout_mrl(&self) -> &[String] {
        &self.sout_mrl
    }

    /// Returns the current transcode prefix fragment (`_transcode`).
    pub fn transcode_fragment(&self) -> &str {
        &self.transcode_fragment
    }

    /// Returns the last `"ttl"` value written via `config_PutInt`.
    pub fn last_ttl_config(&self) -> Option<&VlcValue> {
        self.last_ttl_config.as_ref()
    }

    /// Mirrors `outputCloseSheet:`.
    pub fn output_close_sheet(&mut self) {
        self.sheet_open = false;
    }

    /// Mirrors `outputMethodChanged:`.
    pub fn output_method_changed(&mut self) {
        self.ui.sap_checkbox = false;
        self.ui.http_checkbox = false;
        self.ui.rtsp_checkbox = false;
        self.ui.file_checkbox = false;
        self.ui.channel_name_text_field = false;
        self.ui.sdp_url_text_field = false;
        self.ui.mux_items[OutputMuxer::MpegTs.index()] = true;

        match self.output_method {
            OutputMethod::File => {
                self.ui.file_text_field = true;
                self.ui.browse_button = true;
                self.ui.dump_checkbox = true;
                self.ui.stream_address_text_field = false;
                self.ui.stream_port_controls = false;
                self.ui.stream_ttl_controls = false;
                self.ui.stream_type_popup = false;
                self.ui.mux_selector_popup = true;
                for item in &mut self.ui.mux_items[1..=8] {
                    *item = true;
                }
            }
            OutputMethod::Stream => {
                self.ui.file_text_field = false;
                self.ui.dump_checkbox = false;
                self.ui.browse_button = false;
                self.ui.stream_port_controls = true;
                self.ui.stream_type_popup = true;
                self.ui.mux_selector_popup = true;

                match self.stream_type {
                    StreamType::Http => {
                        self.ui.stream_address_text_field = true;
                        self.ui.stream_ttl_controls = false;
                        self.ui.mux_items[1] = true; // MPEG PS
                        self.ui.mux_items[2] = true; // MPEG 1
                        self.ui.mux_items[3] = true; // Ogg
                        self.ui.mux_items[4] = false; // AVI
                        self.ui.mux_items[5] = true; // ASF
                        self.ui.mux_items[6] = false; // MPEG 4
                        self.ui.mux_items[7] = false; // Quicktime
                        self.ui.mux_items[8] = true; // Raw
                    }
                    StreamType::Mmsh => {
                        self.ui.stream_address_text_field = true;
                        self.ui.stream_ttl_controls = false;
                        self.ui.mux_items = [false; 9];
                        self.ui.mux_items[OutputMuxer::Asf.index()] = true;
                        self.selected_muxer = OutputMuxer::Asf;
                    }
                    StreamType::Udp => {
                        self.ui.stream_address_text_field = true;
                        self.ui.stream_ttl_controls = true;
                        for item in &mut self.ui.mux_items[1..=7] {
                            *item = false;
                        }
                        self.ui.mux_items[OutputMuxer::Raw.index()] = true;
                        self.ui.sap_checkbox = true;
                        self.ui.channel_name_text_field = true;
                    }
                    StreamType::Rtp => {
                        self.ui.stream_address_text_field = true;
                        self.ui.stream_ttl_controls = true;
                        self.ui.mux_items = [false; 9];
                        self.ui.mux_items[OutputMuxer::Raw.index()] = true;
                        self.selected_muxer = OutputMuxer::Raw;
                        self.ui.sap_checkbox = true;
                        self.ui.rtsp_checkbox = true;
                        self.ui.http_checkbox = true;
                        self.ui.file_checkbox = true;
                        self.ui.channel_name_text_field = true;
                    }
                }
            }
        }

        if !self.ui.mux_items[self.selected_muxer.index()] {
            if self.output_method == OutputMethod::Stream && self.stream_type == StreamType::Rtp {
                self.selected_muxer = OutputMuxer::Raw;
            } else {
                self.selected_muxer = OutputMuxer::MpegTs;
            }
        }

        self.output_info_changed();
    }

    /// Mirrors `outputInfoChanged:`.
    pub fn output_info_changed(&mut self) {
        let mut announce = String::new();
        let mut mrl_string = String::from(":sout=#");

        mrl_string.push_str(&self.transcode_fragment);
        if self.display_on_local_screen {
            mrl_string.push_str("duplicate{dst=display,dst=");
        }

        let mut mux_string = self.selected_muxer.sout_mux_name();
        let filename_string = self.file_path.replace('"', "\\\"");

        match self.output_method {
            OutputMethod::File => {
                if self.dump_raw_input {
                    self.sout_mrl = vec![
                        String::from(":demux=dump"),
                        format!(":demuxdump-file=\"{filename_string}\""),
                    ];
                    return;
                }
                mrl_string.push_str(&format!(
                    "standard{{mux={mux_string},access=file{{no-overwrite}},dst=\"{filename_string}\"}}"
                ));
            }
            OutputMethod::Stream => {
                if self.stream_type == StreamType::Mmsh && self.selected_muxer == OutputMuxer::Asf {
                    mux_string = "asfh";
                }
                if self.stream_type == StreamType::Udp && self.sap_announce {
                    if !self.channel_name.is_empty() {
                        announce.push_str(&format!(",sap,name={}", self.channel_name));
                    } else {
                        announce.push_str(",sap");
                    }
                }

                if self.stream_type != StreamType::Rtp {
                    // Preserves upstream VLCOutput.m `componentsSeparatedByString:@"/"`
                    // formatting behavior for host[:port] and trailing path segments.
                    let url_items: Vec<&str> = self.stream_address.split('/').collect();
                    let mut final_stream_address = String::new();
                    if url_items.len() == 1 {
                        final_stream_address.push_str(&format!(
                            "\"{}:{}\"",
                            self.stream_address, self.stream_port
                        ));
                    } else {
                        final_stream_address.push_str(&format!(
                            "\"{}:{}",
                            url_items[0], self.stream_port
                        ));
                        for item in url_items {
                            final_stream_address.push('/');
                            final_stream_address.push_str(item);
                        }
                        final_stream_address.push('"');
                    }

                    mrl_string.push_str(&format!(
                        "standard{{mux={mux_string},access={},dst={final_stream_address}{announce}}}",
                        self.stream_type.access_name()
                    ));
                } else {
                    let stream_name = if !self.channel_name.is_empty() {
                        format!(",name={}", self.channel_name)
                    } else {
                        String::new()
                    };

                    if self.sap_announce {
                        announce.push_str(",sdp=sap");
                    }
                    if self.rtsp_announce {
                        announce.push_str(&format!(",sdp=\"rtsp://{}\"", self.sdp_url));
                    }
                    if self.http_announce {
                        announce.push_str(&format!(",sdp=\"http://{}\"", self.sdp_url));
                    }
                    if self.file_announce {
                        announce.push_str(&format!(",sdp=\"file://{}\"", self.sdp_url));
                    }

                    mrl_string.push_str(&format!(
                        "rtp{{mux=ts,dst=\"{}\",port={}{}{}}}",
                        self.stream_address, self.stream_port, stream_name, announce
                    ));
                }
            }
        }

        if self.display_on_local_screen {
            mrl_string.push('}');
        }

        self.sout_mrl = vec![mrl_string];
    }

    /// Mirrors `TTLChanged:` (`config_PutInt("ttl", ...)`).
    pub fn ttl_changed(&mut self) -> VlcValue {
        let val = VlcValue::Int(i64::from(self.stream_ttl));
        self.last_ttl_config = Some(val.clone());
        val
    }

    /// Mirrors `outputFileBrowse:` save-panel specification.
    pub fn prepare_file_browse(&self) -> SavePanelSpec {
        SavePanelSpec {
            title: String::from("Save File"),
            prompt: String::from("Save"),
            name_field: self.selected_muxer.default_save_filename(),
        }
    }

    /// Applies the path selected from `outputFileBrowse:` and refreshes `soutMRL`.
    pub fn apply_browse_save_path(&mut self, path: impl Into<String>) {
        self.file_path = path.into();
        self.output_info_changed();
    }

    /// Mirrors `streamPortStepperChanged:`.
    pub fn stream_port_stepper_changed(&mut self, port: i32) {
        self.stream_port = port.to_string();
        self.output_info_changed();
    }

    /// Mirrors `streamTTLStepperChanged:`.
    pub fn stream_ttl_stepper_changed(&mut self, ttl: i32) -> VlcValue {
        self.stream_ttl = ttl;
        self.ttl_changed()
    }

    /// Mirrors `transcodeChanged:`.
    pub fn transcode_changed(&mut self) {
        self.ui.transcode_video_controls = self.transcode_video_enabled;
        self.ui.transcode_audio_controls = self.transcode_audio_enabled;
        self.transcode_info_changed();
    }

    /// Mirrors `transcodeInfoChanged:`.
    pub fn transcode_info_changed(&mut self) {
        let mut transcode_string = String::with_capacity(200);

        if self.transcode_video_enabled || self.transcode_audio_enabled {
            transcode_string.push_str("transcode{");
            if self.transcode_video_enabled {
                transcode_string.push_str(&format!(
                    "vcodec=\"{}\",vb=\"{}\",scale=\"{}\"",
                    self.transcode_video_codec,
                    self.transcode_video_bitrate,
                    self.transcode_video_scale
                ));
                if self.transcode_audio_enabled {
                    transcode_string.push(',');
                }
            }
            if self.transcode_audio_enabled {
                transcode_string.push_str(&format!(
                    "acodec=\"{}\",ab=\"{}\"",
                    self.transcode_audio_codec, self.transcode_audio_bitrate
                ));
                if !self.transcode_audio_channels.is_empty() {
                    transcode_string
                        .push_str(&format!(",channels=\"{}\"", self.transcode_audio_channels));
                }
            }
            transcode_string.push_str("}:");
        }

        self.transcode_fragment = transcode_string;
        self.output_info_changed();
    }

    /// Mirrors `announceChanged:`.
    pub fn announce_changed(&mut self, sender: AnnounceSender) {
        self.ui.channel_name_text_field =
            self.sap_announce || self.stream_type == StreamType::Rtp;

        if self.stream_type == StreamType::Rtp {
            match sender {
                AnnounceSender::Sap => {}
                AnnounceSender::Rtsp => {
                    self.http_announce = false;
                    self.file_announce = false;
                }
                AnnounceSender::Http => {
                    self.rtsp_announce = false;
                    self.file_announce = false;
                }
                AnnounceSender::File => {
                    self.rtsp_announce = false;
                    self.http_announce = false;
                }
            }

            self.ui.sdp_url_text_field =
                self.rtsp_announce || self.http_announce || self.file_announce;
        }

        self.output_info_changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_tables_and_muxer_mappings_match_upstream() {
        assert_eq!(MUXERS.len(), 9);
        assert_eq!(AUDIO_CODECS.len(), 7);
        assert_eq!(VIDEO_CODECS.len(), 12);
        assert_eq!(OutputMuxer::MpegPs.sout_mux_name(), "ps");
        assert_eq!(OutputMuxer::MpegPs.file_extension(), "vob");
        assert_eq!(OutputMuxer::Mpeg1.sout_mux_name(), "mpeg1");
        assert_eq!(OutputMuxer::Mpeg1.file_extension(), "mpg");
        assert_eq!(OutputMuxer::Ogg.file_extension(), "ogm");
        assert_eq!(
            OutputMuxer::Quicktime.default_save_filename(),
            "vlc-output.mov"
        );
    }

    #[test]
    fn file_dump_and_standard_file_mrl_generation() {
        let mut out = VlcOutput::new();
        out.selected_muxer = OutputMuxer::Mpeg4;
        out.file_path = String::from("/tmp/my \"movie\".mp4");
        out.output_info_changed();
        assert_eq!(
            out.sout_mrl(),
            &[
                ":sout=#standard{mux=mp4,access=file{no-overwrite},dst=\"/tmp/my \\\"movie\\\".mp4\"}"
            ]
        );

        out.dump_raw_input = true;
        out.output_info_changed();
        assert_eq!(
            out.sout_mrl(),
            &[
                ":demux=dump",
                ":demuxdump-file=\"/tmp/my \\\"movie\\\".mp4\""
            ]
        );
    }

    #[test]
    fn stream_modes_muxer_constraints_and_mmsh_asfh() {
        let mut out = VlcOutput::new();
        out.output_method = OutputMethod::Stream;
        out.stream_type = StreamType::Mmsh;
        out.stream_address = String::from("127.0.0.1");
        out.stream_port_stepper_changed(8080);
        out.output_method_changed();

        assert_eq!(out.selected_muxer, OutputMuxer::Asf);
        assert!(out.ui.mux_items[OutputMuxer::Asf.index()]);
        assert!(!out.ui.mux_items[OutputMuxer::MpegTs.index()]);
        assert_eq!(
            out.sout_mrl(),
            &[":sout=#standard{mux=asfh,access=mmsh,dst=\"127.0.0.1:8080\"}"]
        );

        out.stream_type = StreamType::Rtp;
        out.output_method_changed();
        assert_eq!(out.selected_muxer, OutputMuxer::Raw);
        assert!(out.ui.sap_checkbox);
        assert!(out.ui.rtsp_checkbox);
        assert!(out.ui.http_checkbox);
        assert!(out.ui.file_checkbox);
    }

    #[test]
    fn transcode_display_local_and_rtp_announce_mutual_exclusion() {
        let mut out = VlcOutput::new();
        out.transcode_video_enabled = true;
        out.transcode_video_codec = String::from("h264");
        out.transcode_video_bitrate = String::from("1024");
        out.transcode_video_scale = String::from("1");
        out.transcode_audio_enabled = true;
        out.transcode_audio_codec = String::from("mp4a");
        out.transcode_audio_bitrate = String::from("128");
        out.transcode_audio_channels = String::from("2");
        out.transcode_changed();

        assert_eq!(
            out.transcode_fragment(),
            "transcode{vcodec=\"h264\",vb=\"1024\",scale=\"1\",acodec=\"mp4a\",ab=\"128\",channels=\"2\"}:"
        );

        out.output_method = OutputMethod::Stream;
        out.stream_type = StreamType::Rtp;
        out.output_method_changed();

        out.display_on_local_screen = true;
        out.stream_address = String::from("239.255.1.1");
        out.stream_port = String::from("5004");
        out.channel_name = String::from("LiveFeed");
        out.sdp_url = String::from("localhost/stream.sdp");
        out.sap_announce = true;
        out.rtsp_announce = true;
        out.http_announce = true;
        out.announce_changed(AnnounceSender::Http);

        assert!(!out.rtsp_announce);
        assert!(!out.file_announce);
        assert!(out.http_announce);
        assert!(out.ui.sdp_url_text_field);
        assert_eq!(
            out.sout_mrl(),
            &[
                ":sout=#transcode{vcodec=\"h264\",vb=\"1024\",scale=\"1\",acodec=\"mp4a\",ab=\"128\",channels=\"2\"}:duplicate{dst=display,dst=rtp{mux=ts,dst=\"239.255.1.1\",port=5004,name=LiveFeed,sdp=sap,sdp=\"http://localhost/stream.sdp\"}}"
            ]
        );
    }

    #[test]
    fn ttl_stepper_updates_config_and_browse_spec() {
        let mut out = VlcOutput::new();
        let val = out.stream_ttl_stepper_changed(12);
        assert_eq!(val, VlcValue::Int(12));
        assert_eq!(out.last_ttl_config(), Some(&VlcValue::Int(12)));

        out.selected_muxer = OutputMuxer::Ogg;
        let spec = out.prepare_file_browse();
        assert_eq!(spec.title, "Save File");
        assert_eq!(spec.prompt, "Save");
        assert_eq!(spec.name_field, "vlc-output.ogm");

        out.apply_browse_save_path("/Users/test/vlc-output.ogm");
        assert_eq!(out.file_path, "/Users/test/vlc-output.ogm");
    }
}
