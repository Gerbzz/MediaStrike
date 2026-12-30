//! Pure-Rust port of `videolan/vlc` `modules/stream_out/sdi/sdiout.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/stream_out/sdi/sdiout.cpp` (with `CFG_PREFIX` / `FAKE_DRIVER` from `sdiout.hpp`)
//! - Copyright (C) 2014-2016 VideoLAN and VideoLAN Authors, 2018 VideoLabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Defines the SDI (`sdiout`) stream output module descriptor, DeckLink general/video/audio
//! configuration options, AFD/aspect-ratio/video-connection option tables, and the
//! `sout_stream_operations` callback bridge (`OpenSDIOutput`, `Add`, `Del`, `Send`,
//! `Control`, `Flush`, `Close`).

use std::collections::HashMap;
use std::fmt;
use std::str::FromStr;

use crate::prelude::*;

/// Configuration variable prefix (`CFG_PREFIX` in `sdiout.hpp`).
pub const CFG_PREFIX: &str = "sdiout-";

/// Whether fake driver fallback is enabled (`FAKE_DRIVER` in `sdiout.hpp`).
pub const FAKE_DRIVER: bool = false;

/// Module short name.
pub const MODULE_SHORTNAME: &str = "SDI output";
/// Module description.
pub const MODULE_DESCRIPTION: &str = "SDI stream output";
/// Module capability.
pub const MODULE_CAPABILITY: &str = "sout output";
/// Module capability score.
pub const MODULE_SCORE: i32 = 0;
/// Module shortcut name.
pub const MODULE_SHORTCUT: &str = "sdiout";
/// Module subcategory identifier matching `SUBCAT_SOUT_STREAM`.
pub const SUBCAT_SOUT_STREAM: &str = "sout_stream";

// Option names (`CFG_PREFIX "<option>"`).
pub const OPT_CARD_INDEX: &str = "sdiout-card-index";
pub const OPT_VIDEO_CONNECTION: &str = "sdiout-video-connection";
pub const OPT_MODE: &str = "sdiout-mode";
pub const OPT_TENBITS: &str = "sdiout-tenbits";
pub const OPT_NOSIGNAL_DELAY: &str = "sdiout-nosignal-delay";
pub const OPT_AFD_LINE: &str = "sdiout-afd-line";
pub const OPT_AFD: &str = "sdiout-afd";
pub const OPT_AR: &str = "sdiout-ar";
pub const OPT_NOSIGNAL_IMAGE: &str = "sdiout-nosignal-image";
pub const OPT_CHANNELS: &str = "sdiout-channels";
pub const OPT_AUDIO: &str = "sdiout-audio";

// Option help strings from `sdiout.cpp`.
pub const NOSIGNAL_INDEX_TEXT: &str = "Timelength after which we assume there is no signal.";
pub const NOSIGNAL_INDEX_LONGTEXT: &str =
    "Timelength after which we assume there is no signal.\nAfter this delay we black out the video.";
pub const AFD_INDEX_TEXT: &str = "Active Format Descriptor value";
pub const AR_INDEX_TEXT: &str = "Aspect Ratio";
pub const AR_INDEX_LONGTEXT: &str = "Aspect Ratio of the source picture.";
pub const AFDLINE_INDEX_TEXT: &str = "Active Format Descriptor line";
pub const AFDLINE_INDEX_LONGTEXT: &str = "VBI line on which to output Active Format Descriptor.";
pub const NOSIGNAL_IMAGE_TEXT: &str = "Picture to display on input signal loss";
pub const CARD_INDEX_TEXT: &str = "Output card";
pub const CARD_INDEX_LONGTEXT: &str =
    "DeckLink output card, if multiple exist. The cards are numbered from 0.";
pub const MODE_TEXT: &str = "Desired output mode";
pub const MODE_LONGTEXT: &str =
    "Desired output mode for DeckLink output. This value should be a FOURCC code in textual form, e.g. \"ntsc\".";
pub const CHANNELS_TEXT: &str = "Number of audio channels";
pub const CHANNELS_LONGTEXT: &str =
    "Number of output channels for DeckLink output. Must be 2, 8 or 16. 0 disables audio output.";
pub const VIDEO_CONNECTION_TEXT: &str = "Video connection";
pub const VIDEO_CONNECTION_LONGTEXT: &str = "Video connection for DeckLink output.";
pub const VIDEO_TENBITS_TEXT: &str = "10 bits";
pub const VIDEO_TENBITS_LONGTEXT: &str = "Use 10 bits per pixel for video frames.";
pub const AUDIO_TEXT: &str = "Audio channels configuration (Default, single, auto)";
pub const AUDIO_LONGTEXT: &str =
    "Configuration string SEL{CHANS} tokens, ':' separated. \
     SEL selectors being #145 for ES id 145, or 1 for second created ES. \
     CHANS being {n,n+1,..} channels to subframe mapping. \
     {chans=6} shortcut to request 6 channels in same order. \
     {embed} to request compressed passthrough in PCM (hack). \
     Use 'only' to accept only declared ES. \
     ex: only:#145{0,1}:#142{2,3}:2{chans=6} ";

/// Supported DeckLink video connection identifiers (`ppsz_videoconns`).
pub const VIDEO_CONNECTIONS: [&str; 6] = [
    "sdi",
    "hdmi",
    "opticalsdi",
    "component",
    "composite",
    "svideo",
];

/// Human-readable labels for `VIDEO_CONNECTIONS` (`ppsz_videoconns_text`).
pub const VIDEO_CONNECTIONS_TEXT: [&str; 6] = [
    "SDI",
    "HDMI",
    "Optical SDI",
    "Component",
    "Composite",
    "S-video",
];

/// Active Format Descriptor integer values (`rgi_afd_values`).
pub const AFD_VALUES: [i32; 11] = [0, 2, 3, 4, 8, 9, 10, 11, 13, 14, 15];

/// Active Format Descriptor labels (`rgsz_afd_text`).
pub const AFD_TEXT: [&str; 11] = [
    "Undefined",
    "Box 16:9 (top aligned)",
    "Box 14:9 (top aligned)",
    "Box > 16:9 (centre aligned)",
    "Same as coded frame (full frame)",
    "4:3  (centre aligned)",
    "16:9 (centre aligned)",
    "14:9 (centre aligned)",
    "4:3  (with shoot and protect 14:9 centre)",
    "16:9 (with shoot and protect 14:9 centre)",
    "16:9 (with shoot and protect  4:3 centre)",
];

/// Aspect Ratio integer values (`rgi_ar_values`).
pub const AR_VALUES: [i32; 2] = [0, 1];

/// Aspect Ratio labels (`rgsz_ar_text`).
pub const AR_TEXT: [&str; 2] = ["0:   4:3", "1:  16:9"];

// Compile-time table size checks matching upstream `static_assert`.
const _: () = assert!(VIDEO_CONNECTIONS.len() == VIDEO_CONNECTIONS_TEXT.len());
const _: () = assert!(AFD_VALUES.len() == AFD_TEXT.len());
const _: () = assert!(AR_VALUES.len() == AR_TEXT.len());

/// DeckLink physical video output connection.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoConnection {
    #[default]
    Sdi,
    Hdmi,
    OpticalSdi,
    Component,
    Composite,
    SVideo,
}

impl VideoConnection {
    /// Returns the canonical VLC option token (`ppsz_videoconns`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Sdi => VIDEO_CONNECTIONS[0],
            Self::Hdmi => VIDEO_CONNECTIONS[1],
            Self::OpticalSdi => VIDEO_CONNECTIONS[2],
            Self::Component => VIDEO_CONNECTIONS[3],
            Self::Composite => VIDEO_CONNECTIONS[4],
            Self::SVideo => VIDEO_CONNECTIONS[5],
        }
    }

    /// Returns the human-readable option label (`ppsz_videoconns_text`).
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Sdi => VIDEO_CONNECTIONS_TEXT[0],
            Self::Hdmi => VIDEO_CONNECTIONS_TEXT[1],
            Self::OpticalSdi => VIDEO_CONNECTIONS_TEXT[2],
            Self::Component => VIDEO_CONNECTIONS_TEXT[3],
            Self::Composite => VIDEO_CONNECTIONS_TEXT[4],
            Self::SVideo => VIDEO_CONNECTIONS_TEXT[5],
        }
    }
}

impl fmt::Display for VideoConnection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for VideoConnection {
    type Err = VlcError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "sdi" => Ok(Self::Sdi),
            "hdmi" => Ok(Self::Hdmi),
            "opticalsdi" => Ok(Self::OpticalSdi),
            "component" => Ok(Self::Component),
            "composite" => Ok(Self::Composite),
            "svideo" => Ok(Self::SVideo),
            other => Err(VlcError::InvalidArg(format!(
                "unknown sdiout video connection: {other}"
            ))),
        }
    }
}

/// Source picture aspect ratio option (`rgi_ar_values`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum AspectRatioOption {
    FourThree = 0,
    #[default]
    SixteenNine = 1,
}

impl AspectRatioOption {
    /// Parses an integer value from `rgi_ar_values`.
    pub fn from_i32(value: i32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::FourThree),
            1 => Ok(Self::SixteenNine),
            other => Err(VlcError::InvalidArg(format!(
                "invalid aspect ratio option {other} (expected 0 or 1)"
            ))),
        }
    }

    /// Returns the integer option value (`0` or `1`).
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Returns the rational aspect ratio (`4:3` or `16:9`).
    pub const fn as_rational(self) -> VlcRational {
        match self {
            Self::FourThree => VlcRational::new(4, 3),
            Self::SixteenNine => VlcRational::new(16, 9),
        }
    }

    /// Returns the upstream label from `rgsz_ar_text`.
    pub const fn label(self) -> &'static str {
        match self {
            Self::FourThree => AR_TEXT[0],
            Self::SixteenNine => AR_TEXT[1],
        }
    }
}

/// Returns the descriptive text for an AFD code if it is in `AFD_VALUES`.
pub fn afd_description(value: i32) -> Option<&'static str> {
    AFD_VALUES
        .iter()
        .position(|&v| v == value)
        .map(|idx| AFD_TEXT[idx])
}

/// Returns `true` if `value` is a listed AFD code in `AFD_VALUES`.
pub fn is_listed_afd_value(value: i32) -> bool {
    AFD_VALUES.contains(&value)
}

/// Returns `true` if `channels` is one of the documented DeckLink channel counts (`0`, `2`, `8`, `16`).
pub const fn is_standard_decklink_channels(channels: i32) -> bool {
    matches!(channels, 0 | 2 | 8 | 16)
}

/// Parses a textual FOURCC mode string (e.g. `"ntsc"`) into a [`VlcFourcc`].
///
/// An empty string returns `Ok(None)`. Non-empty strings must be 1..=4 ASCII bytes
/// (space-padded on the right if shorter than 4 bytes, matching VLC FOURCC conventions).
pub fn parse_mode_fourcc(mode: &str) -> VlcResult<Option<VlcFourcc>> {
    if mode.is_empty() {
        return Ok(None);
    }
    let bytes = mode.as_bytes();
    if bytes.len() > 4 || !bytes.iter().all(u8::is_ascii) {
        return Err(VlcError::InvalidArg(format!(
            "invalid sdiout mode FOURCC {mode:?}: expected up to 4 ASCII characters"
        )));
    }
    let mut padded = [b' '; 4];
    padded[..bytes.len()].copy_from_slice(bytes);
    Ok(Some(VlcFourcc::from_bytes(padded)))
}

/// Parsed configuration for the `sdiout` stream output module.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SdiOutConfig {
    /// `sdiout-card-index` (default `0`).
    pub card_index: i32,
    /// `sdiout-video-connection` (default `VideoConnection::Sdi`).
    pub video_connection: VideoConnection,
    /// `sdiout-mode` (default `""`).
    pub mode: String,
    /// `sdiout-tenbits` (default `true`).
    pub tenbits: bool,
    /// `sdiout-nosignal-delay` in seconds (default `5`).
    pub nosignal_delay_secs: i32,
    /// `sdiout-afd-line` VBI line number (default `16`).
    pub afd_line: i32,
    /// `sdiout-afd` Active Format Descriptor value (`0..=16`, default `8`).
    pub afd: i32,
    /// `sdiout-ar` Aspect ratio option (`0..=1`, default `1` = 16:9).
    pub ar: AspectRatioOption,
    /// `sdiout-nosignal-image` path to image displayed on input signal loss (default `None`).
    pub nosignal_image: Option<String>,
    /// `sdiout-channels` output audio channel count (`0..=16`, default `2`).
    pub channels: i32,
    /// `sdiout-audio` channel mapping string (default `""`).
    pub audio: String,
}

impl Default for SdiOutConfig {
    fn default() -> Self {
        Self {
            card_index: 0,
            video_connection: VideoConnection::Sdi,
            mode: String::new(),
            tenbits: true,
            nosignal_delay_secs: 5,
            afd_line: 16,
            afd: 8,
            ar: AspectRatioOption::SixteenNine,
            nosignal_image: None,
            channels: 2,
            audio: String::new(),
        }
    }
}

impl SdiOutConfig {
    /// Validates option bounds matching the `vlc_module_begin` descriptor.
    pub fn validate(&self) -> VlcResult<()> {
        if !(0..=16).contains(&self.afd) {
            return Err(VlcError::InvalidArg(format!(
                "{OPT_AFD} must be in 0..=16, got {}",
                self.afd
            )));
        }
        if !(0..=16).contains(&self.channels) {
            return Err(VlcError::InvalidArg(format!(
                "{OPT_CHANNELS} must be in 0..=16, got {}",
                self.channels
            )));
        }
        let _ = parse_mode_fourcc(&self.mode)?;
        Ok(())
    }

    /// Returns `nosignal_delay_secs` converted to a [`VlcTick`] duration.
    pub const fn nosignal_delay_tick(&self) -> VlcTick {
        vlc_tick_from_sec(self.nosignal_delay_secs as i64)
    }

    /// Returns the parsed FOURCC for `mode`, if non-empty.
    pub fn mode_fourcc(&self) -> VlcResult<Option<VlcFourcc>> {
        parse_mode_fourcc(&self.mode)
    }

    /// Constructs an [`SdiOutConfig`] by reading recognized `sdiout-*` keys from a variable map.
    pub fn from_vlc_vars(vars: &HashMap<String, VlcValue>) -> VlcResult<Self> {
        let mut cfg = Self::default();

        if let Some(val) = vars.get(OPT_CARD_INDEX) {
            cfg.card_index = expect_int(OPT_CARD_INDEX, val)?;
        }
        if let Some(val) = vars.get(OPT_VIDEO_CONNECTION) {
            let s = expect_str(OPT_VIDEO_CONNECTION, val)?;
            cfg.video_connection = VideoConnection::from_str(s)?;
        }
        if let Some(val) = vars.get(OPT_MODE) {
            cfg.mode = expect_str(OPT_MODE, val)?.to_owned();
        }
        if let Some(val) = vars.get(OPT_TENBITS) {
            cfg.tenbits = expect_bool(OPT_TENBITS, val)?;
        }
        if let Some(val) = vars.get(OPT_NOSIGNAL_DELAY) {
            cfg.nosignal_delay_secs = expect_int(OPT_NOSIGNAL_DELAY, val)?;
        }
        if let Some(val) = vars.get(OPT_AFD_LINE) {
            cfg.afd_line = expect_int(OPT_AFD_LINE, val)?;
        }
        if let Some(val) = vars.get(OPT_AFD) {
            cfg.afd = expect_int(OPT_AFD, val)?;
        }
        if let Some(val) = vars.get(OPT_AR) {
            cfg.ar = AspectRatioOption::from_i32(expect_int(OPT_AR, val)?)?;
        }
        if let Some(val) = vars.get(OPT_NOSIGNAL_IMAGE) {
            match val {
                VlcValue::Void => cfg.nosignal_image = None,
                VlcValue::String(s) if s.is_empty() => cfg.nosignal_image = None,
                VlcValue::String(s) => cfg.nosignal_image = Some(s.clone()),
                _ => {
                    return Err(VlcError::BadVar);
                }
            }
        }
        if let Some(val) = vars.get(OPT_CHANNELS) {
            cfg.channels = expect_int(OPT_CHANNELS, val)?;
        }
        if let Some(val) = vars.get(OPT_AUDIO) {
            cfg.audio = expect_str(OPT_AUDIO, val)?.to_owned();
        }

        cfg.validate()?;
        Ok(cfg)
    }

    /// Serializes this configuration into a VLC variable map keyed by `sdiout-*`.
    pub fn to_vlc_vars(&self) -> HashMap<String, VlcValue> {
        let mut vars = HashMap::new();
        vars.insert(OPT_CARD_INDEX.to_owned(), VlcValue::Int(self.card_index as i64));
        vars.insert(
            OPT_VIDEO_CONNECTION.to_owned(),
            VlcValue::String(self.video_connection.as_str().to_owned()),
        );
        vars.insert(OPT_MODE.to_owned(), VlcValue::String(self.mode.clone()));
        vars.insert(OPT_TENBITS.to_owned(), VlcValue::Bool(self.tenbits));
        vars.insert(
            OPT_NOSIGNAL_DELAY.to_owned(),
            VlcValue::Int(self.nosignal_delay_secs as i64),
        );
        vars.insert(OPT_AFD_LINE.to_owned(), VlcValue::Int(self.afd_line as i64));
        vars.insert(OPT_AFD.to_owned(), VlcValue::Int(self.afd as i64));
        vars.insert(OPT_AR.to_owned(), VlcValue::Int(self.ar.as_i32() as i64));
        vars.insert(
            OPT_NOSIGNAL_IMAGE.to_owned(),
            match &self.nosignal_image {
                Some(path) => VlcValue::String(path.clone()),
                None => VlcValue::Void,
            },
        );
        vars.insert(OPT_CHANNELS.to_owned(), VlcValue::Int(self.channels as i64));
        vars.insert(OPT_AUDIO.to_owned(), VlcValue::String(self.audio.clone()));
        vars
    }
}

fn expect_int(name: &str, value: &VlcValue) -> VlcResult<i32> {
    match value {
        VlcValue::Int(v) => i32::try_from(*v).map_err(|_| {
            VlcError::InvalidArg(format!("integer option {name} out of i32 range: {v}"))
        }),
        _ => Err(VlcError::BadVar),
    }
}

fn expect_bool(_name: &str, value: &VlcValue) -> VlcResult<bool> {
    match value {
        VlcValue::Bool(v) => Ok(*v),
        _ => Err(VlcError::BadVar),
    }
}

fn expect_str<'a>(_name: &str, value: &'a VlcValue) -> VlcResult<&'a str> {
    match value {
        VlcValue::String(s) => Ok(s.as_str()),
        _ => Err(VlcError::BadVar),
    }
}

/// Option kind in the VLC module descriptor.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SdiOptionKind {
    Integer { min: Option<i32>, max: Option<i32> },
    String,
    Bool,
    LoadFile,
}

/// Section grouping in the VLC module descriptor.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SdiOptionSection {
    DeckLinkGeneral,
    DeckLinkVideo,
    DeckLinkAudio,
}

/// Static descriptor for one module configuration option.
#[derive(Debug, Clone, PartialEq)]
pub struct SdiOptionDescriptor {
    pub section: SdiOptionSection,
    pub name: &'static str,
    pub kind: SdiOptionKind,
    pub default_value: VlcValue,
    pub short_text: &'static str,
    pub long_text: Option<&'static str>,
}

/// Static descriptor for the `sdiout` module (`vlc_module_begin () ... vlc_module_end ()`).
#[derive(Debug, Clone, PartialEq)]
pub struct SdiModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub shortcut: &'static str,
    pub subcategory: &'static str,
    pub options: Vec<SdiOptionDescriptor>,
}

/// Builds the full module descriptor matching `sdiout.cpp`.
pub fn sdi_module_descriptor() -> SdiModuleDescriptor {
    SdiModuleDescriptor {
        shortname: MODULE_SHORTNAME,
        description: MODULE_DESCRIPTION,
        capability: MODULE_CAPABILITY,
        score: MODULE_SCORE,
        shortcut: MODULE_SHORTCUT,
        subcategory: SUBCAT_SOUT_STREAM,
        options: vec![
            SdiOptionDescriptor {
                section: SdiOptionSection::DeckLinkGeneral,
                name: OPT_CARD_INDEX,
                kind: SdiOptionKind::Integer {
                    min: None,
                    max: None,
                },
                default_value: VlcValue::Int(0),
                short_text: CARD_INDEX_TEXT,
                long_text: Some(CARD_INDEX_LONGTEXT),
            },
            SdiOptionDescriptor {
                section: SdiOptionSection::DeckLinkVideo,
                name: OPT_VIDEO_CONNECTION,
                kind: SdiOptionKind::String,
                default_value: VlcValue::String("sdi".to_owned()),
                short_text: VIDEO_CONNECTION_TEXT,
                long_text: Some(VIDEO_CONNECTION_LONGTEXT),
            },
            SdiOptionDescriptor {
                section: SdiOptionSection::DeckLinkVideo,
                name: OPT_MODE,
                kind: SdiOptionKind::String,
                default_value: VlcValue::String(String::new()),
                short_text: MODE_TEXT,
                long_text: Some(MODE_LONGTEXT),
            },
            SdiOptionDescriptor {
                section: SdiOptionSection::DeckLinkVideo,
                name: OPT_TENBITS,
                kind: SdiOptionKind::Bool,
                default_value: VlcValue::Bool(true),
                short_text: VIDEO_TENBITS_TEXT,
                long_text: Some(VIDEO_TENBITS_LONGTEXT),
            },
            SdiOptionDescriptor {
                section: SdiOptionSection::DeckLinkVideo,
                name: OPT_NOSIGNAL_DELAY,
                kind: SdiOptionKind::Integer {
                    min: None,
                    max: None,
                },
                default_value: VlcValue::Int(5),
                short_text: NOSIGNAL_INDEX_TEXT,
                long_text: Some(NOSIGNAL_INDEX_LONGTEXT),
            },
            SdiOptionDescriptor {
                section: SdiOptionSection::DeckLinkVideo,
                name: OPT_AFD_LINE,
                kind: SdiOptionKind::Integer {
                    min: None,
                    max: None,
                },
                default_value: VlcValue::Int(16),
                short_text: AFDLINE_INDEX_TEXT,
                long_text: Some(AFDLINE_INDEX_LONGTEXT),
            },
            SdiOptionDescriptor {
                section: SdiOptionSection::DeckLinkVideo,
                name: OPT_AFD,
                kind: SdiOptionKind::Integer {
                    min: Some(0),
                    max: Some(16),
                },
                default_value: VlcValue::Int(8),
                short_text: AFD_INDEX_TEXT,
                long_text: None,
            },
            SdiOptionDescriptor {
                section: SdiOptionSection::DeckLinkVideo,
                name: OPT_AR,
                kind: SdiOptionKind::Integer {
                    min: Some(0),
                    max: Some(1),
                },
                default_value: VlcValue::Int(1),
                short_text: AR_INDEX_TEXT,
                long_text: Some(AR_INDEX_LONGTEXT),
            },
            SdiOptionDescriptor {
                section: SdiOptionSection::DeckLinkVideo,
                name: OPT_NOSIGNAL_IMAGE,
                kind: SdiOptionKind::LoadFile,
                default_value: VlcValue::Void,
                short_text: NOSIGNAL_IMAGE_TEXT,
                long_text: None,
            },
            SdiOptionDescriptor {
                section: SdiOptionSection::DeckLinkAudio,
                name: OPT_CHANNELS,
                kind: SdiOptionKind::Integer {
                    min: Some(0),
                    max: Some(16),
                },
                default_value: VlcValue::Int(2),
                short_text: CHANNELS_TEXT,
                long_text: Some(CHANNELS_LONGTEXT),
            },
            SdiOptionDescriptor {
                section: SdiOptionSection::DeckLinkAudio,
                name: OPT_AUDIO,
                kind: SdiOptionKind::String,
                default_value: VlcValue::String(String::new()),
                short_text: AUDIO_TEXT,
                long_text: Some(AUDIO_LONGTEXT),
            },
        ],
    }
}

/// Elementary stream format summary passed into `SoutCallback_Add`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdiEsFormat {
    pub id: i32,
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub description: Option<String>,
}

/// Opaque stream handle returned by `Add` and consumed by `Del`, `Send`, and `Flush`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct SdiStreamId(pub u64);

/// Control query forwarded by `SoutCallback_Control` to `SDIOutput::Control`.
#[derive(Debug, Clone, PartialEq)]
pub enum SdiControlQuery {
    /// Checks whether the output stream controls playback pacing.
    ControlsPace,
    /// Reports whether the stream is empty.
    IsEmpty,
    /// Sets elementary-stream empty state.
    SetEsEmpty(bool),
    /// Generic integer query ID + argument payload.
    Custom { query: i32, arg: VlcValue },
}

/// Trait abstracting `sdi_sout::SDIOutput` / `sdi_sout::DBMSDIOutput` operations
/// invoked by the callbacks in `sdiout.cpp`.
pub trait SdiOutputBackend {
    /// Opens and initializes the SDI output device (`DBMSDIOutput::Open`).
    fn open(&mut self) -> VlcResult<()>;

    /// Processes and drains buffered frames (`DBMSDIOutput::Process`, called on close).
    fn process(&mut self) -> VlcResult<()>;

    /// Registers an elementary stream (`SDIOutput::Add`).
    fn add(&mut self, fmt: &SdiEsFormat, id: Option<&str>) -> Option<SdiStreamId>;

    /// Removes a previously added elementary stream (`SDIOutput::Del`).
    fn del(&mut self, stream_id: SdiStreamId);

    /// Sends a media frame/block to a registered stream (`SDIOutput::Send`).
    fn send(&mut self, stream_id: SdiStreamId, frame: VlcFrame) -> VlcResult<()>;

    /// Flushes queued data on a registered stream (`AbstractStream::Flush`).
    fn flush(&mut self, stream_id: SdiStreamId);

    /// Executes a stream control query (`SDIOutput::Control`).
    fn control(&mut self, query: SdiControlQuery) -> VlcResult<VlcValue>;
}

/// Active SDI stream output instance wrapping a backend (`sout_stream_t::p_sys` + `ops`).
#[derive(Debug)]
pub struct SdiSoutStream<B: SdiOutputBackend> {
    backend: B,
    opened: bool,
}

impl<B: SdiOutputBackend> SdiSoutStream<B> {
    /// Returns a shared reference to the underlying backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Returns a mutable reference to the underlying backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Returns `true` if `backend.open()` succeeded (or fake driver mode allowed opening).
    pub const fn is_opened(&self) -> bool {
        self.opened
    }

    /// Equivalent to `SoutCallback_Add`.
    pub fn add(&mut self, fmt: &SdiEsFormat, id: Option<&str>) -> Option<SdiStreamId> {
        self.backend.add(fmt, id)
    }

    /// Equivalent to `SoutCallback_Del`.
    pub fn del(&mut self, stream_id: SdiStreamId) {
        self.backend.del(stream_id);
    }

    /// Equivalent to `SoutCallback_Send`.
    pub fn send(&mut self, stream_id: SdiStreamId, frame: VlcFrame) -> VlcResult<()> {
        self.backend.send(stream_id, frame)
    }

    /// Equivalent to `SoutCallback_Control`.
    pub fn control(&mut self, query: SdiControlQuery) -> VlcResult<VlcValue> {
        self.backend.control(query)
    }

    /// Equivalent to `SoutCallback_Flush`.
    pub fn flush(&mut self, stream_id: SdiStreamId) {
        self.backend.flush(stream_id);
    }

    /// Equivalent to `SoutCallback_Close`: drains via `Process()` before dropping the backend.
    pub fn close(mut self) -> VlcResult<()> {
        self.backend.process()
    }
}

/// Equivalent to `OpenSDIOutput(vlc_object_t *)` using the compile-time `FAKE_DRIVER` flag.
pub fn open_sdi_output<B: SdiOutputBackend>(backend: B) -> VlcResult<SdiSoutStream<B>> {
    open_sdi_output_with_fake_driver(backend, FAKE_DRIVER)
}

/// Opens an SDI output backend, ignoring `open()` errors only when `fake_driver` is `true`
/// (`if (output->Open() != VLC_SUCCESS && !FAKE_DRIVER)`).
pub fn open_sdi_output_with_fake_driver<B: SdiOutputBackend>(
    mut backend: B,
    fake_driver: bool,
) -> VlcResult<SdiSoutStream<B>> {
    match backend.open() {
        Ok(()) => Ok(SdiSoutStream {
            backend,
            opened: true,
        }),
        Err(_) if fake_driver => Ok(SdiSoutStream {
            backend,
            opened: false,
        }),
        Err(err) => Err(err),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::*;

    #[derive(Debug, Default)]
    struct MockSdiBackend {
        fail_open: bool,
        opened_calls: usize,
        process_calls: Rc<Cell<usize>>,
        next_stream_id: u64,
        active_streams: Vec<SdiStreamId>,
        sent_frames: Vec<(SdiStreamId, usize)>,
        flushed_streams: Vec<SdiStreamId>,
    }

    impl SdiOutputBackend for MockSdiBackend {
        fn open(&mut self) -> VlcResult<()> {
            self.opened_calls += 1;
            if self.fail_open {
                Err(VlcError::Generic("no decklink hardware".to_owned()))
            } else {
                Ok(())
            }
        }

        fn process(&mut self) -> VlcResult<()> {
            self.process_calls.set(self.process_calls.get() + 1);
            Ok(())
        }

        fn add(&mut self, fmt: &SdiEsFormat, _id: Option<&str>) -> Option<SdiStreamId> {
            if fmt.category == EsCategory::Unknown {
                return None;
            }
            self.next_stream_id += 1;
            let sid = SdiStreamId(self.next_stream_id);
            self.active_streams.push(sid);
            Some(sid)
        }

        fn del(&mut self, stream_id: SdiStreamId) {
            self.active_streams.retain(|&id| id != stream_id);
        }

        fn send(&mut self, stream_id: SdiStreamId, frame: VlcFrame) -> VlcResult<()> {
            if !self.active_streams.contains(&stream_id) {
                return Err(VlcError::NotFound("unknown stream".to_owned()));
            }
            self.sent_frames.push((stream_id, frame.data.len()));
            Ok(())
        }

        fn flush(&mut self, stream_id: SdiStreamId) {
            self.flushed_streams.push(stream_id);
        }

        fn control(&mut self, query: SdiControlQuery) -> VlcResult<VlcValue> {
            match query {
                SdiControlQuery::ControlsPace => Ok(VlcValue::Bool(true)),
                _ => Err(VlcError::Unsupported("unsupported control query".to_owned())),
            }
        }
    }

    #[test]
    fn option_tables_and_module_descriptor_match_upstream() {
        assert_eq!(VIDEO_CONNECTIONS.len(), VIDEO_CONNECTIONS_TEXT.len());
        assert_eq!(AFD_VALUES.len(), AFD_TEXT.len());
        assert_eq!(AR_VALUES.len(), AR_TEXT.len());

        assert_eq!(afd_description(8), Some("Same as coded frame (full frame)"));
        assert_eq!(afd_description(12), None);
        assert!(is_listed_afd_value(15));
        assert!(!is_listed_afd_value(1));

        let desc = sdi_module_descriptor();
        assert_eq!(desc.capability, "sout output");
        assert_eq!(desc.shortcut, "sdiout");
        assert_eq!(desc.options.len(), 11);
        assert_eq!(desc.options[0].name, "sdiout-card-index");
        assert_eq!(desc.options[10].name, "sdiout-audio");
    }

    #[test]
    fn config_roundtrip_and_validation() {
        let mut cfg = SdiOutConfig::default();
        assert_eq!(cfg.card_index, 0);
        assert_eq!(cfg.video_connection, VideoConnection::Sdi);
        assert!(cfg.tenbits);
        assert_eq!(cfg.nosignal_delay_tick(), vlc_tick_from_sec(5));
        assert_eq!(cfg.afd_line, 16);
        assert_eq!(cfg.afd, 8);
        assert_eq!(cfg.ar, AspectRatioOption::SixteenNine);
        assert_eq!(cfg.channels, 2);

        cfg.video_connection = VideoConnection::from_str("opticalsdi").unwrap();
        cfg.mode = "ntsc".to_owned();
        cfg.channels = 8;
        cfg.ar = AspectRatioOption::from_i32(0).unwrap();
        assert_eq!(cfg.ar.as_rational(), VlcRational::new(4, 3));
        assert_eq!(
            cfg.mode_fourcc().unwrap(),
            Some(VlcFourcc::from_bytes(*b"ntsc"))
        );

        let vars = cfg.to_vlc_vars();
        let parsed = SdiOutConfig::from_vlc_vars(&vars).unwrap();
        assert_eq!(parsed, cfg);

        let mut bad = cfg.clone();
        bad.afd = 17;
        assert!(bad.validate().is_err());

        let mut bad_ch = cfg;
        bad_ch.channels = 17;
        assert!(bad_ch.validate().is_err());
        assert!(is_standard_decklink_channels(16));
        assert!(!is_standard_decklink_channels(6));
    }

    #[test]
    fn open_callbacks_and_drain_on_close() {
        let failing = MockSdiBackend {
            fail_open: true,
            ..Default::default()
        };
        assert!(open_sdi_output(failing).is_err());

        let fake_ok = open_sdi_output_with_fake_driver(
            MockSdiBackend {
                fail_open: true,
                ..Default::default()
            },
            true,
        )
        .unwrap();
        assert!(!fake_ok.is_opened());

        let process_calls = Rc::new(Cell::new(0));
        let mut stream = open_sdi_output(MockSdiBackend {
            process_calls: Rc::clone(&process_calls),
            ..Default::default()
        })
        .unwrap();
        assert!(stream.is_opened());
        assert_eq!(stream.backend().opened_calls, 1);
        assert_eq!(
            stream.control(SdiControlQuery::ControlsPace).unwrap(),
            VlcValue::Bool(true)
        );

        let vfmt = SdiEsFormat {
            id: 145,
            category: EsCategory::Video,
            codec: VlcFourcc::from_bytes(*b"UYVY"),
            description: None,
        };
        let sid = stream.add(&vfmt, None).expect("video stream added");
        stream.send(sid, VlcFrame::new(vec![1, 2, 3, 4])).unwrap();
        stream.flush(sid);
        assert_eq!(stream.backend().sent_frames, vec![(sid, 4)]);
        assert_eq!(stream.backend().flushed_streams, vec![sid]);

        stream.del(sid);
        assert!(stream.backend().active_streams.is_empty());
        stream.close().unwrap();
        assert_eq!(process_calls.get(), 1);
    }
}
