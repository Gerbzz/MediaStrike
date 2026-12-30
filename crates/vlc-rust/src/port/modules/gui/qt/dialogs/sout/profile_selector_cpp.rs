//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/sout/profile_selector.cpp`.
//!
//! Upstream source: `modules/gui/qt/dialogs/sout/profile_selector.cpp`
//! Copyright (C) 2009 the VideoLAN team
//! Authors: Jean-Baptiste Kempf <jb@videolan.org>
//! License: GPL-2.0-or-later (compatible with upstream VLC Qt module licensing).
//!
//! Provides the stream-output transcode profile selector (`VlcProfileSelector`),
//! profile editor (`VlcProfileEditor`), built-in codec/muxer/profile catalogs,
//! legacy and key-value profile serialization/deserialization, and `SoutChain`
//! MRL construction.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::prelude::*;

/// Prefix used to bind widget/field identifiers to `categ_prop` keys.
pub const VALUEHOLDER_PREFIX: &str = "valueholder_";

/// Constructs a valueholder identifier (`valueholder_<val>`), matching `CATPROP2NAME`.
pub fn cat_prop_to_name(val: &str) -> String {
    format!("{VALUEHOLDER_PREFIX}{val}")
}

/// Constructs a `category_property` key (`<cat>_<prop>`), matching `CATANDPROP`.
pub fn cat_and_prop(cat: &str, prop: &str) -> String {
    format!("{cat}_{prop}")
}

/// Returns `true` if `options` matches the legacy semicolon-delimited profile
/// header regex `^\w+;\d+;\d+;\d+;` (`OLDFORMAT`).
pub fn is_old_format(options: &str) -> bool {
    let mut parts = options.splitn(5, ';');
    let Some(mux) = parts.next() else {
        return false;
    };
    let Some(v_flag) = parts.next() else {
        return false;
    };
    let Some(a_flag) = parts.next() else {
        return false;
    };
    let Some(s_flag) = parts.next() else {
        return false;
    };
    // Require a trailing ';' after the 4th field so splitn(5, ';') produced 5 pieces.
    if parts.next().is_none() {
        return false;
    }

    !mux.is_empty()
        && mux.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && !v_flag.is_empty()
        && v_flag.bytes().all(|b| b.is_ascii_digit())
        && !a_flag.is_empty()
        && a_flag.bytes().all(|b| b.is_ascii_digit())
        && !s_flag.is_empty()
        && s_flag.bytes().all(|b| b.is_ascii_digit())
}

/// Parses an integer string the way Qt's `QString::toInt()` behaves for decimal
/// profile fields: trims surrounding ASCII whitespace and returns `0` on failure.
fn qt_to_int(s: &str) -> i32 {
    s.trim().parse::<i32>().unwrap_or(0)
}

/// Parses a floating-point string the way Qt's `QString::toDouble()` behaves:
/// trims surrounding ASCII whitespace and returns `0.0` on failure.
fn qt_to_double(s: &str) -> f64 {
    s.trim().parse::<f64>().unwrap_or(0.0)
}

/// Decodes `%XX` percent-encoded sequences (UTF-8 / Latin-1 fallback), matching
/// `QUrl::fromPercentEncoding`.
pub fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|e| {
        e.into_bytes().into_iter().map(|b| b as char).collect()
    })
}

/// Percent-encodes UTF-8 bytes of `input`, matching `QUrl::toPercentEncoding(input, exclude, include)`.
///
/// Unreserved URI characters (`A-Za-z0-9-._~`) are kept literal unless listed in `include`.
/// All other bytes are percent-encoded unless listed in `exclude`.
pub fn percent_encode(input: &str, exclude: &str, include: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        let ch = b as char;
        let is_unreserved =
            b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~');
        let in_exclude = b < 0x80 && exclude.contains(ch);
        let in_include = b < 0x80 && include.contains(ch);
        if (is_unreserved && !in_include) || in_exclude {
            out.push(ch);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
    out
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Escapes `\` and `'` inside an unescaped sout string (mirroring `config_StringEscape`),
/// wrapping in single quotes when `s` contains `=`, `,`, `' '`, or `'\t'`.
fn sout_escape_string(s: &str) -> String {
    if s.is_empty() {
        return String::new();
    }
    let needs_quotes = s.contains(['=', ',', ' ', '\t']);
    let mut escaped = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '\'' => escaped.push_str("\\'"),
            '"' => escaped.push_str("\\\""),
            _ => escaped.push(ch),
        }
    }
    if needs_quotes {
        format!("'{escaped}'")
    } else {
        escaped
    }
}

/// An option value inside a [`SoutModule`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoutOption {
    String(String),
    EscapedString(String),
    Nested(SoutModule),
}

impl SoutOption {
    /// Formats this option value into an MRL fragment.
    pub fn to_mrl_string(&self) -> String {
        match self {
            Self::EscapedString(s) => s.clone(),
            Self::String(s) => sout_escape_string(s),
            Self::Nested(m) => m.to_mrl_string(),
        }
    }
}

impl fmt::Display for SoutOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_mrl_string())
    }
}

/// A single module in a stream-output MRL chain (e.g. `transcode{vcodec=h264,vb=800}`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoutModule {
    pub module_name: String,
    pub options: Vec<(String, SoutOption)>,
}

impl SoutModule {
    /// Creates a new module with the given name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            module_name: name.into(),
            options: Vec::new(),
        }
    }

    /// Appends a typed option.
    pub fn option_value(&mut self, name: impl Into<String>, value: SoutOption) {
        self.options.push((name.into(), value));
    }

    /// Appends a string option (escaped or unescaped).
    pub fn option(&mut self, name: impl Into<String>, value: impl Into<String>, escaped: bool) {
        let val = value.into();
        let opt = if escaped {
            SoutOption::EscapedString(val)
        } else {
            SoutOption::String(val)
        };
        self.options.push((name.into(), opt));
    }

    /// Appends a flag option without a value.
    pub fn option_flag(&mut self, name: impl Into<String>) {
        self.options
            .push((name.into(), SoutOption::String(String::new())));
    }

    /// Formats this module into an MRL string.
    pub fn to_mrl_string(&self) -> String {
        let mut s = self.module_name.clone();
        if !self.options.is_empty() {
            s.push('{');
            for (idx, (k, v)) in self.options.iter().enumerate() {
                s.push_str(k);
                let rendered = v.to_mrl_string();
                if !rendered.is_empty() {
                    s.push('=');
                    s.push_str(&rendered);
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
        f.write_str(&self.to_mrl_string())
    }
}

/// Stream Output Chain builder (`SoutChain`), producing VLC MRL strings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SoutChain {
    hdr: String,
    modules: Vec<SoutModule>,
}

impl SoutChain {
    /// Creates a new chain with an optional header (e.g. `":sout=#"`).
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
    pub fn set_header(&mut self, header: impl Into<String>) {
        self.hdr = header.into();
    }

    /// Returns the chain header.
    pub fn header(&self) -> &str {
        &self.hdr
    }

    /// Returns the slice of modules in this chain.
    pub fn modules(&self) -> &[SoutModule] {
        &self.modules
    }

    /// Begins a new module and returns a mutable reference to it.
    pub fn begin(&mut self, module: impl Into<String>) -> &mut SoutModule {
        self.modules.push(SoutModule::new(module));
        let idx = self.modules.len() - 1;
        &mut self.modules[idx]
    }

    /// Compatibility no-op matching `SoutChain::end()`.
    pub fn end(&mut self) {}

    /// Appends an already-built module.
    pub fn module(&mut self, module: SoutModule) {
        self.modules.push(module);
    }

    /// Adds a string option to the active (last) module.
    pub fn option(&mut self, name: impl Into<String>, value: impl Into<String>) {
        if let Some(last) = self.modules.last_mut() {
            last.option(name, value, false);
        }
    }

    /// Adds a pre-escaped string option to the active (last) module.
    pub fn option_escaped(&mut self, name: impl Into<String>, value: impl Into<String>) {
        if let Some(last) = self.modules.last_mut() {
            last.option(name, value, true);
        }
    }

    /// Adds a flag option without a value to the active (last) module.
    pub fn option_flag(&mut self, name: impl Into<String>) {
        if let Some(last) = self.modules.last_mut() {
            last.option_flag(name);
        }
    }

    /// Adds an integer option to the active (last) module.
    pub fn option_int(&mut self, name: impl Into<String>, value: i32) {
        self.option(name, value.to_string());
    }

    /// Adds a floating-point option to the active (last) module.
    pub fn option_float(&mut self, name: impl Into<String>, value: f64) {
        self.option(name, value.to_string());
    }

    /// Adds a nested module option to the active (last) module.
    pub fn option_nested(&mut self, name: impl Into<String>, nested: SoutModule) {
        if let Some(last) = self.modules.last_mut() {
            last.option_value(name, SoutOption::Nested(nested));
        }
    }

    /// Serializes the full chain into an MRL string.
    pub fn to_mrl_string(&self) -> String {
        let mut chain = self.hdr.clone();
        for (idx, m) in self.modules.iter().enumerate() {
            chain.push_str(&m.to_mrl_string());
            if idx + 1 < self.modules.len() {
                chain.push(':');
            }
        }
        chain
    }
}

impl fmt::Display for SoutChain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_mrl_string())
    }
}

/// Capabilities reported for a container muxer in the profile editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MuxerCapabilities {
    pub video: bool,
    pub audio: bool,
    pub menu: bool,
    pub subs: bool,
    pub stream: bool,
    pub chaps: bool,
}

/// Static specification of a muxer option registered by `VLCProfileEditor::registerCodecs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MuxerSpec {
    pub sout: &'static str,
    pub module: &'static str,
    pub capabilities: MuxerCapabilities,
}

/// All 15 muxers registered in `VLCProfileEditor::registerCodecs()`.
pub const MUXER_SPECS: &[MuxerSpec] = &[
    MuxerSpec {
        sout: "ps",
        module: "ps",
        capabilities: MuxerCapabilities {
            video: true,
            audio: true,
            menu: false,
            subs: true,
            stream: false,
            chaps: true,
        },
    },
    MuxerSpec {
        sout: "ts",
        module: "ts",
        capabilities: MuxerCapabilities {
            video: true,
            audio: true,
            menu: false,
            subs: true,
            stream: true,
            chaps: false,
        },
    },
    MuxerSpec {
        sout: "webm",
        module: "avformat",
        capabilities: MuxerCapabilities {
            video: true,
            audio: true,
            menu: false,
            subs: false,
            stream: true,
            chaps: false,
        },
    },
    MuxerSpec {
        sout: "mpeg1",
        module: "ps",
        capabilities: MuxerCapabilities {
            video: true,
            audio: true,
            menu: false,
            subs: false,
            stream: false,
            chaps: false,
        },
    },
    MuxerSpec {
        sout: "ogg",
        module: "ogg",
        capabilities: MuxerCapabilities {
            video: true,
            audio: true,
            menu: false,
            subs: false,
            stream: true,
            chaps: true,
        },
    },
    MuxerSpec {
        sout: "asf",
        module: "asf",
        capabilities: MuxerCapabilities {
            video: true,
            audio: true,
            menu: false,
            subs: true,
            stream: true,
            chaps: true,
        },
    },
    MuxerSpec {
        sout: "mp4",
        module: "mp4",
        capabilities: MuxerCapabilities {
            video: true,
            audio: true,
            menu: true,
            subs: true,
            stream: true,
            chaps: false,
        },
    },
    MuxerSpec {
        sout: "wav",
        module: "wav",
        capabilities: MuxerCapabilities {
            video: false,
            audio: true,
            menu: false,
            subs: false,
            stream: false,
            chaps: false,
        },
    },
    MuxerSpec {
        sout: "flac",
        module: "dummy",
        capabilities: MuxerCapabilities {
            video: false,
            audio: true,
            menu: false,
            subs: false,
            stream: false,
            chaps: false,
        },
    },
    MuxerSpec {
        sout: "mp3",
        module: "dummy",
        capabilities: MuxerCapabilities {
            video: false,
            audio: true,
            menu: false,
            subs: false,
            stream: false,
            chaps: false,
        },
    },
    MuxerSpec {
        sout: "raw",
        module: "dummy",
        capabilities: MuxerCapabilities {
            video: true,
            audio: true,
            menu: false,
            subs: false,
            stream: false,
            chaps: false,
        },
    },
    MuxerSpec {
        sout: "flv",
        module: "avformat",
        capabilities: MuxerCapabilities {
            video: true,
            audio: true,
            menu: false,
            subs: false,
            stream: true,
            chaps: false,
        },
    },
    MuxerSpec {
        sout: "mkv",
        module: "avformat",
        capabilities: MuxerCapabilities {
            video: true,
            audio: true,
            menu: true,
            subs: true,
            stream: true,
            chaps: true,
        },
    },
    MuxerSpec {
        sout: "avi",
        module: "avi",
        capabilities: MuxerCapabilities {
            video: true,
            audio: true,
            menu: false,
            subs: false,
            stream: false,
            chaps: false,
        },
    },
    MuxerSpec {
        sout: "mpjpeg",
        module: "mpjpeg",
        capabilities: MuxerCapabilities {
            video: true,
            audio: false,
            menu: false,
            subs: false,
            stream: false,
            chaps: false,
        },
    },
];

/// Codec entry pairing a human-readable label, short VLC codec string, and fourcc bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodecSpec {
    pub category: EsCategory,
    pub label: &'static str,
    pub codec_id: &'static str,
    pub fourcc: VlcFourcc,
}

const fn fourcc_from_str(s: &str) -> VlcFourcc {
    let b = s.as_bytes();
    let b0 = if b.len() > 0 { b[0] } else { b' ' };
    let b1 = if b.len() > 1 { b[1] } else { b' ' };
    let b2 = if b.len() > 2 { b[2] } else { b' ' };
    let b3 = if b.len() > 3 { b[3] } else { b' ' };
    VlcFourcc::from_bytes([b0, b1, b2, b3])
}

/// Video codecs registered in `VLCProfileEditor::registerCodecs()`.
pub const VIDEO_CODECS: &[CodecSpec] = &[
    CodecSpec { category: EsCategory::Video, label: "MPEG-1", codec_id: "mp1v", fourcc: fourcc_from_str("mp1v") },
    CodecSpec { category: EsCategory::Video, label: "MPEG-2", codec_id: "mp2v", fourcc: fourcc_from_str("mp2v") },
    CodecSpec { category: EsCategory::Video, label: "MPEG-4", codec_id: "mp4v", fourcc: fourcc_from_str("mp4v") },
    CodecSpec { category: EsCategory::Video, label: "DIVX 1", codec_id: "DIV1", fourcc: fourcc_from_str("DIV1") },
    CodecSpec { category: EsCategory::Video, label: "DIVX 2", codec_id: "DIV2", fourcc: fourcc_from_str("DIV2") },
    CodecSpec { category: EsCategory::Video, label: "DIVX 3", codec_id: "DIV3", fourcc: fourcc_from_str("DIV3") },
    CodecSpec { category: EsCategory::Video, label: "H-263", codec_id: "H263", fourcc: fourcc_from_str("H263") },
    CodecSpec { category: EsCategory::Video, label: "H-264 (AVC)", codec_id: "h264", fourcc: fourcc_from_str("h264") },
    CodecSpec { category: EsCategory::Video, label: "H-265 (HEVC)", codec_id: "hevc", fourcc: fourcc_from_str("hevc") },
    CodecSpec { category: EsCategory::Video, label: "AV1", codec_id: "av01", fourcc: fourcc_from_str("av01") },
    CodecSpec { category: EsCategory::Video, label: "VP8", codec_id: "VP80", fourcc: fourcc_from_str("VP80") },
    CodecSpec { category: EsCategory::Video, label: "WMV1", codec_id: "WMV1", fourcc: fourcc_from_str("WMV1") },
    CodecSpec { category: EsCategory::Video, label: "WMV2", codec_id: "WMV2", fourcc: fourcc_from_str("WMV2") },
    CodecSpec { category: EsCategory::Video, label: "M-JPEG", codec_id: "MJPG", fourcc: fourcc_from_str("MJPG") },
    CodecSpec { category: EsCategory::Video, label: "Theora", codec_id: "theo", fourcc: fourcc_from_str("theo") },
];

/// Video codecs supporting quality preset (`qpcodecsList`).
pub const QP_CODECS: &[&str] = &["h264"];

/// Audio codecs registered in `VLCProfileEditor::registerCodecs()`.
pub const AUDIO_CODECS: &[CodecSpec] = &[
    CodecSpec { category: EsCategory::Audio, label: "MPEG Audio", codec_id: "mpga", fourcc: fourcc_from_str("mpga") },
    CodecSpec { category: EsCategory::Audio, label: "MP3", codec_id: "mp3", fourcc: fourcc_from_str("mp3 ") },
    CodecSpec { category: EsCategory::Audio, label: "MPEG 4 Audio ( AAC )", codec_id: "mp4a", fourcc: fourcc_from_str("mp4a") },
    CodecSpec { category: EsCategory::Audio, label: "A52/AC-3", codec_id: "a52", fourcc: fourcc_from_str("a52 ") },
    CodecSpec { category: EsCategory::Audio, label: "Vorbis", codec_id: "vorb", fourcc: fourcc_from_str("vorb") },
    CodecSpec { category: EsCategory::Audio, label: "Flac", codec_id: "flac", fourcc: fourcc_from_str("flac") },
    CodecSpec { category: EsCategory::Audio, label: "Opus", codec_id: "opus", fourcc: fourcc_from_str("opus") },
    CodecSpec { category: EsCategory::Audio, label: "Speex", codec_id: "spx", fourcc: fourcc_from_str("spx ") },
    CodecSpec { category: EsCategory::Audio, label: "PCM 16-bit", codec_id: "s16l", fourcc: fourcc_from_str("s16l") },
    CodecSpec { category: EsCategory::Audio, label: "WMA2", codec_id: "wma2", fourcc: fourcc_from_str("wma2") },
];

/// Subtitle codecs registered in `VLCProfileEditor::registerCodecs()`.
pub const SUBTITLE_CODECS: &[CodecSpec] = &[
    CodecSpec { category: EsCategory::Spu, label: "DVBS (DVB subtitles)", codec_id: "dvbs", fourcc: fourcc_from_str("dvbs") },
    CodecSpec { category: EsCategory::Spu, label: "tx3g (MPEG-4 timed text)", codec_id: "tx3g", fourcc: fourcc_from_str("tx3g") },
    CodecSpec { category: EsCategory::Spu, label: "T-REC 140 (for rtp)", codec_id: "t140", fourcc: fourcc_from_str("t140") },
];

/// Scaling factors registered in `VLCProfileEditor::registerCodecs()`.
pub const SCALING_FACTORS: &[&str] = &[
    "Auto", "1", "0.25", "0.5", "0.75", "1.25", "1.5", "1.75", "2",
];

/// Audio sample rates registered in `VLCProfileEditor::registerCodecs()`.
pub const AUDIO_SAMPLE_RATES: &[(&str, i32)] = &[
    ("8000 Hz", 8000),
    ("11025 Hz", 11025),
    ("22050 Hz", 22050),
    ("44100 Hz", 44100),
    ("48000 Hz", 48000),
];

/// Built-in default transcode profiles (`video_profile_name_list` / `video_profile_value_list`).
pub const DEFAULT_PROFILES: &[(&str, &str)] = &[
    (
        "Video - H.264 + MP3 (MP4)",
        "audio_enable=yes;audio_codec=mpga;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=0;vcodec_qp=0;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    ),
    (
        "Video - H.264 + AAC (MP4)",
        "audio_enable=yes;audio_codec=mp4a;video_enable=yes;video_codec=h264;vcodec_bitrate=0;vcodec_qp=0;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    ),
    (
        "Video - VP80 + Vorbis (Webm)",
        "video_enable=yes;video_codec=VP80;vcodec_bitrate=2000;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;audio_enable=yes;audio_codec=vorb;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;muxer_mux=webm",
    ),
    (
        "Video - H.264 + MPGA (TS)",
        "audio_enable=yes;audio_codec=mpga;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=800;vcodec_qp=0;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;subtitles_enable=yes;subtitles_codec=dvbs;muxer_mux=ts",
    ),
    (
        "Video - H.265 + AAC (TS)",
        "audio_enable=yes;audio_codec=mp4a;video_enable=yes;video_codec=hevc;vcodec_bitrate=0;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;subtitles_enable=yes;subtitles_codec=dvbs;muxer_mux=ts",
    ),
    (
        "Video - H.265 + AAC (MP4)",
        "audio_enable=yes;audio_codec=mp4a;video_enable=yes;video_codec=hevc;vcodec_bitrate=0;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    ),
    (
        "Video - Theora + Vorbis (OGG)",
        "audio_enable=yes;audio_codec=vorb;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=theo;vcodec_bitrate=800;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;muxer_mux=ogg",
    ),
    (
        "Video - MPEG-2 + MPGA (TS)",
        "audio_enable=yes;audio_codec=mpga;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=mp2v;vcodec_bitrate=800;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;subtitles_enable=yes;subtitles_codec=dvbs;muxer_mux=ts",
    ),
    (
        "Video - WMV + WMA (ASF)",
        "audio_enable=yes;audio_codec=wma2;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=WMV2;vcodec_bitrate=800;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;muxer_mux=asf",
    ),
    (
        "Video - DIV3 + MP3 (ASF)",
        "audio_enable=yes;audio_codec=mp3;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=DIV3;vcodec_bitrate=800;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;muxer_mux=asf",
    ),
    (
        "Audio - AAC (MP4A)",
        "audio_enable=yes;audio_codec=mp4a;muxer_mux=mp4",
    ),
    (
        "Audio - Vorbis (OGG)",
        "audio_enable=yes;audio_codec=vorb;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;muxer_mux=ogg",
    ),
    (
        "Audio - MP3",
        "audio_enable=yes;audio_codec=mp3;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;muxer_mux=mp3",
    ),
    (
        "Audio - FLAC",
        "audio_enable=yes;audio_codec=flac;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;muxer_mux=flac",
    ),
    (
        "Audio - CD (uncompressed)",
        "audio_enable=yes;audio_codec=s16l;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;muxer_mux=wav",
    ),
    (
        "Video for MPEG4 720p TV/device",
        "audio_enable=yes;audio_codec=mp3;acodec_bitrate=192;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=1500;vcodec_qp=0;vcodec_framerate=0;vcodec_width=1280;vcodec_height=720;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    ),
    (
        "Video for MPEG4 1080p TV/device",
        "audio_enable=yes;audio_codec=mp3;acodec_bitrate=192;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=3500;vcodec_qp=0;vcodec_framerate=0;vcodec_width=1920;vcodec_height=1080;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    ),
    (
        "Video for DivX compatible player",
        "video_enable=yes;video_codec=DIV3;vcodec_bitrate=900;vcodec_framerate=0;vcodec_width=720;vcodec_height=576;audio_enable=yes;audio_codec=mp3;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;muxer_mux=avi",
    ),
    (
        "Video for iPod SD",
        "audio_enable=yes;audio_codec=mp3;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=600;vcodec_qp=0;vcodec_framerate=0;vcodec_width=320;vcodec_height=180;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    ),
    (
        "Video for iPod HD/iPhone/PSP",
        "audio_enable=yes;audio_codec=mp3;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=700;vcodec_qp=0;vcodec_framerate=0;vcodec_width=480;vcodec_height=272;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    ),
    (
        "Video for Android SD Low",
        "audio_enable=yes;audio_codec=mp3;acodec_bitrate=24;acodec_channels=1;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=56;vcodec_qp=0;vcodec_framerate=12;vcodec_width=176;vcodec_height=144;vcodec_custom=profile%3Dbaseline;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    ),
    (
        "Video for Android SD High",
        "audio_enable=yes;audio_codec=mp3;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=500;vcodec_qp=0;vcodec_framerate=0;vcodec_width=480;vcodec_height=360;vcodec_custom=profile%3Dbaseline;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    ),
    (
        "Video for Android HD",
        "audio_enable=yes;audio_codec=mp3;acodec_bitrate=192;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=2000;vcodec_qp=0;vcodec_framerate=0;vcodec_width=1280;vcodec_height=720;vcodec_custom=profile%3Dbaseline;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    ),
    (
        "Video for Youtube SD",
        "audio_enable=yes;audio_codec=mp3;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=800;vcodec_qp=0;vcodec_framerate=0;vcodec_width=640;vcodec_height=480;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    ),
    (
        "Video for Youtube HD",
        "audio_enable=yes;audio_codec=mp3;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=1500;vcodec_qp=0;vcodec_framerate=0;vcodec_width=1280;vcodec_height=720;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    ),
];

/// Saved profile entry (`Profile-Name`, `Profile-Value`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileEntry {
    pub name: String,
    pub value: String,
}

impl ProfileEntry {
    /// Creates a new profile entry.
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }
}

/// Pure-Rust port of `VLCProfileSelector`.
///
/// Manages the profile list, active selection, and builds the `mux` and
/// `transcode` [`SoutChain`] representation from either key-value or legacy
/// profile strings.
#[derive(Debug, Clone)]
pub struct VlcProfileSelector {
    profiles: Vec<ProfileEntry>,
    current_index: Option<usize>,
    mux: String,
    transcode: SoutChain,
    options_changed_count: u64,
}

impl Default for VlcProfileSelector {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcProfileSelector {
    /// Initializes a profile selector populated with [`DEFAULT_PROFILES`] and
    /// selects index 0 (mirroring `VLCProfileSelector::VLCProfileSelector`).
    pub fn new() -> Self {
        let mut selector = Self {
            profiles: Vec::new(),
            current_index: None,
            mux: String::new(),
            transcode: SoutChain::default(),
            options_changed_count: 0,
        };
        selector.fill_profiles_combo(&[], None);
        selector
    }

    /// Populates the profile list from stored `saved` entries (skipping empty names),
    /// falling back to [`DEFAULT_PROFILES`] when `saved` is empty, and optionally
    /// selects `selected_name`.
    pub fn fill_profiles_combo(&mut self, saved: &[ProfileEntry], selected_name: Option<&str>) {
        self.profiles.clear();
        if saved.is_empty() {
            for &(name, value) in DEFAULT_PROFILES {
                self.profiles.push(ProfileEntry::new(name, value));
            }
        } else {
            for entry in saved {
                if entry.name.is_empty() {
                    continue;
                }
                self.profiles.push(entry.clone());
            }
        }

        self.current_index = selected_name
            .and_then(|target| self.profiles.iter().position(|p| p.name == target))
            .or_else(|| if self.profiles.is_empty() { None } else { Some(0) });

        if let Some(idx) = self.current_index {
            self.update_options(idx);
        }
    }

    /// Returns the list of profiles (mirroring `saveProfiles` serialization source).
    pub fn profiles(&self) -> &[ProfileEntry] {
        &self.profiles
    }

    /// Returns the currently selected index, if any.
    pub fn current_index(&self) -> Option<usize> {
        self.current_index
    }

    /// Returns the currently selected profile entry, if any.
    pub fn current_profile(&self) -> Option<&ProfileEntry> {
        self.current_index.and_then(|idx| self.profiles.get(idx))
    }

    /// Returns the active muxer identifier (`getMux()`).
    pub fn get_mux(&self) -> &str {
        &self.mux
    }

    /// Returns the generated transcode chain (`getTranscode()`).
    pub fn get_transcode(&self) -> &SoutChain {
        &self.transcode
    }

    /// Returns how many times `optionsChanged` has been emitted.
    pub fn options_changed_count(&self) -> u64 {
        self.options_changed_count
    }

    /// Selects a profile by index and rebuilds `mux` and `transcode`.
    pub fn select_profile(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.profiles.len() {
            return Err(VlcError::InvalidArg(format!(
                "profile index {index} out of range (len={})",
                self.profiles.len()
            )));
        }
        self.current_index = Some(index);
        self.update_options(index);
        Ok(())
    }

    /// Applies the result of a profile editor session (`editProfilePrivate` / `newProfile` / `editProfile`).
    ///
    /// If `original_name` is empty, inserts a new profile; otherwise updates the
    /// matching profile and refreshes options.
    pub fn apply_editor_result(
        &mut self,
        original_name: &str,
        new_name: impl Into<String>,
        new_value: impl Into<String>,
    ) -> VlcResult<usize> {
        let new_name = new_name.into();
        let new_value = new_value.into();
        if new_name.is_empty() {
            return Err(VlcError::InvalidArg(
                "You must set a name for the profile.".to_owned(),
            ));
        }

        if original_name.is_empty() {
            self.profiles.push(ProfileEntry::new(new_name, new_value));
            let idx = self.profiles.len() - 1;
            self.current_index = Some(idx);
            self.update_options(idx);
            Ok(idx)
        } else {
            let idx = self
                .profiles
                .iter()
                .position(|p| p.name == original_name)
                .ok_or_else(|| {
                    VlcError::NotFound(format!("profile '{original_name}' not found"))
                })?;
            self.profiles[idx].name = new_name;
            self.profiles[idx].value = new_value;
            self.current_index = Some(idx);
            self.update_options(idx);
            Ok(idx)
        }
    }

    /// Deletes the currently selected profile (`deleteProfile()`).
    pub fn delete_current_profile(&mut self) -> Option<ProfileEntry> {
        let idx = self.current_index?;
        if idx >= self.profiles.len() {
            return None;
        }
        let removed = self.profiles.remove(idx);
        if self.profiles.is_empty() {
            self.current_index = None;
            self.mux.clear();
            self.transcode.clear();
        } else {
            let next_idx = idx.min(self.profiles.len() - 1);
            self.current_index = Some(next_idx);
            self.update_options(next_idx);
        }
        Some(removed)
    }

    /// Exports profiles for persistence (`saveProfiles()`).
    pub fn save_profiles(&self) -> Vec<ProfileEntry> {
        self.profiles.clone()
    }

    /// Parses the profile at `index` and updates `mux` and `transcode`
    /// (`VLCProfileSelector::updateOptions`).
    pub fn update_options(&mut self, index: usize) {
        let Some(entry) = self.profiles.get(index) else {
            return;
        };
        let options = entry.value.clone();
        if !options.contains(';') {
            return;
        }
        if is_old_format(&options) {
            self.update_options_old_format(index);
            return;
        }

        self.transcode.clear();

        // Build nested category -> (property -> value) map matching C++ QHash structure.
        let mut categ_map: BTreeMap<&str, BTreeMap<&str, &str>> = BTreeMap::new();
        for tuple in options.split(';') {
            let mut kv = tuple.split('=');
            let (Some(key), Some(val), None) = (kv.next(), kv.next(), kv.next()) else {
                continue;
            };
            let mut cp = key.split('_');
            let (Some(categ), Some(prop), None) = (cp.next(), cp.next(), cp.next()) else {
                continue;
            };
            categ_map.entry(categ).or_default().insert(prop, val);
        }

        let pick = |map: &mut BTreeMap<&str, BTreeMap<&str, &str>>,
                    categ: &str,
                    prop: &str|
         -> String {
            map.get_mut(categ)
                .and_then(|props| props.remove(prop))
                .unwrap_or_default()
                .to_owned()
        };

        self.transcode.begin("transcode");

        // First muxer options
        let mux_val = pick(&mut categ_map, "muxer", "mux");
        if mux_val.is_empty() {
            self.options_changed_count += 1;
            return;
        }
        self.mux = mux_val;

        // Video
        if !pick(&mut categ_map, "video", "enable").is_empty() {
            let vcodec = pick(&mut categ_map, "video", "codec");
            if !vcodec.is_empty() {
                self.transcode.option("vcodec", vcodec);

                let vb_str = pick(&mut categ_map, "vcodec", "bitrate");
                let vb = qt_to_int(&vb_str);
                if vb > 0 {
                    self.transcode.option_int("vb", vb);
                }

                let vfilters = pick(&mut categ_map, "video", "filters");
                if !vfilters.is_empty() {
                    let decoded = percent_decode(&vfilters);
                    let joined: Vec<&str> = decoded.split(';').collect();
                    self.transcode.option("vfilter", joined.join(":"));
                }

                // Codec-specific x264 options
                let mut codec_options = Vec::new();
                let qp = pick(&mut categ_map, "vcodec", "qp");
                if qt_to_int(&qp) > 0 {
                    codec_options.push(format!("qp={qp}"));
                }
                let custom = pick(&mut categ_map, "vcodec", "custom");
                if !custom.is_empty() {
                    codec_options.push(percent_decode(&custom));
                }
                if !codec_options.is_empty() {
                    self.transcode
                        .option("venc", format!("x264{{{}}}", codec_options.join(",")));
                }

                let fps = pick(&mut categ_map, "vcodec", "framerate");
                if !fps.is_empty() && qt_to_int(&fps) > 0 {
                    self.transcode.option("fps", fps);
                }

                let scale = pick(&mut categ_map, "vcodec", "scale");
                if !scale.is_empty() {
                    self.transcode.option("scale", scale);
                }

                let width = pick(&mut categ_map, "vcodec", "width");
                if !width.is_empty() && qt_to_int(&width) > 0 {
                    self.transcode.option("width", width);
                }

                let height = pick(&mut categ_map, "vcodec", "height");
                if !height.is_empty() && qt_to_int(&height) > 0 {
                    self.transcode.option("height", height);
                }
            }
        } else {
            self.transcode.option("vcodec", "none");
        }

        // Audio
        if !pick(&mut categ_map, "audio", "enable").is_empty() {
            let acodec = pick(&mut categ_map, "audio", "codec");
            if !acodec.is_empty() {
                self.transcode.option("acodec", acodec);

                let ab = qt_to_int(&pick(&mut categ_map, "acodec", "bitrate"));
                self.transcode.option_int("ab", ab);

                let channels = qt_to_int(&pick(&mut categ_map, "acodec", "channels"));
                self.transcode.option_int("channels", channels);

                let samplerate = qt_to_int(&pick(&mut categ_map, "acodec", "samplerate"));
                self.transcode.option_int("samplerate", samplerate);

                // Build audio filter chain: user-selected filters + optional gain boost
                let mut audio_filters: Vec<String> = Vec::new();
                let afilters = pick(&mut categ_map, "audio", "filters");
                if !afilters.is_empty() {
                    for part in percent_decode(&afilters).split(';') {
                        audio_filters.push(part.to_owned());
                    }
                }

                let again = pick(&mut categ_map, "acodec", "gain");
                if !again.is_empty() {
                    let gain_pct = qt_to_double(&again);
                    if gain_pct > 0.0 {
                        // normvol peak-level multiplier: 100% = 1.0, 200% = 2.0, 50% = 0.5
                        let gain_mult = gain_pct / 100.0;
                        audio_filters.insert(0, format!("normvol{{max-level={gain_mult:.2}}}"));
                    }
                }

                if !audio_filters.is_empty() {
                    self.transcode.option("afilter", audio_filters.join(":"));
                }
            }
        } else {
            self.transcode.option("acodec", "none");
        }

        // Subtitles
        if !pick(&mut categ_map, "subtitles", "enable").is_empty() {
            let overlay = pick(&mut categ_map, "subtitles", "overlay");
            if overlay.is_empty() {
                let scodec = pick(&mut categ_map, "subtitles", "codec");
                self.transcode.option("scodec", scodec);
            } else {
                self.transcode.option_flag("soverlay");
            }
        } else {
            self.transcode.option("scodec", "none");
        }

        self.transcode.end();
        self.options_changed_count += 1;
    }

    /// Parses a legacy 16+-field semicolon-delimited profile (`updateOptionsOldFormat`).
    pub fn update_options_old_format(&mut self, index: usize) {
        let Some(entry) = self.profiles.get(index) else {
            return;
        };
        let options: Vec<&str> = entry.value.split(';').collect();
        if options.len() < 16 {
            return;
        }

        self.mux = options[0].to_owned();

        if qt_to_int(options[1]) != 0 || qt_to_int(options[2]) != 0 || qt_to_int(options[3]) != 0 {
            self.transcode.clear();
            self.transcode.begin("transcode");

            if qt_to_int(options[1]) != 0 {
                self.transcode.option("vcodec", options[4]);
                if options[4] != "none" {
                    self.transcode.option_int("vb", qt_to_int(options[5]));
                    if !options[7].is_empty() && qt_to_int(options[7]) > 0 {
                        self.transcode.option("fps", options[7]);
                    }
                    if !options[6].is_empty() {
                        self.transcode.option("scale", options[6]);
                    }
                    if !options[8].is_empty() && qt_to_int(options[8]) > 0 {
                        self.transcode.option_int("width", qt_to_int(options[8]));
                    }
                    if !options[9].is_empty() && qt_to_int(options[9]) > 0 {
                        self.transcode.option_int("height", qt_to_int(options[9]));
                    }
                }
            }

            if qt_to_int(options[2]) != 0 {
                self.transcode.option("acodec", options[10]);
                if options[10] != "none" {
                    self.transcode.option_int("ab", qt_to_int(options[11]));
                    self.transcode.option_int("channels", qt_to_int(options[12]));
                    self.transcode.option_int("samplerate", qt_to_int(options[13]));
                }
            }

            if qt_to_int(options[3]) != 0 {
                self.transcode.option("scodec", options[14]);
                if qt_to_int(options[15]) != 0 {
                    self.transcode.option_flag("soverlay");
                }
            }

            self.transcode.end();
        } else {
            self.transcode.clear();
        }

        self.options_changed_count += 1;
    }
}

/// Warning state displayed when choosing a muxer in [`VlcProfileEditor`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MuxerWarning {
    None,
    /// `module == "avformat"`
    AvformatExternal(&'static str),
    /// Neither `<module>` nor `mux_<module>` is present in available muxers.
    MissingMuxer(&'static str),
}

/// Registered video or audio filter item inside [`VlcProfileEditor`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterItem {
    pub object_name: String,
    pub long_name: String,
    pub help: String,
    pub checked: bool,
}

/// Pure-Rust port of `VLCProfileEditor`.
///
/// Encapsulates the profile editing state machine, muxer capability resolution,
/// mutually-exclusive bitrate vs QP state, copy/overlay panel enablement, legacy
/// and key-value loading (`fillProfile`/`fillProfileOldFormat`), validation
/// (`accept`), and serialization (`transcodeValue`).
#[derive(Debug, Clone)]
pub struct VlcProfileEditor {
    pub name: String,
    pub name_read_only: bool,
    pub mux_value: String,
    pub available_muxers: BTreeSet<String>,
    pub muxer_capabilities: MuxerCapabilities,
    pub muxer_warning: MuxerWarning,

    // Video state
    pub video_enable: bool,
    pub video_copy: bool,
    pub transcode_video_enabled: bool,
    pub video_codec: String,
    pub vcodec_bitrate: i32,
    pub vcodec_qp: i32,
    pub vcodec_qp_enabled: bool,
    pub vcodec_custom: String,
    pub vcodec_framerate: f64,
    pub vcodec_scale: String,
    pub vcodec_width: i32,
    pub vcodec_height: i32,
    pub video_filters: Vec<FilterItem>,

    // Audio state
    pub audio_enable: bool,
    pub audio_copy: bool,
    pub transcode_audio_enabled: bool,
    pub audio_codec: String,
    pub acodec_bitrate: i32,
    pub acodec_channels: i32,
    pub acodec_samplerate: i32,
    pub acodec_gain: f64,
    pub audio_filters: Vec<FilterItem>,

    // Subtitles state
    pub subtitles_enable: bool,
    pub subtitles_overlay: bool,
    pub subtitles_codec: String,
    pub subtitles_codec_enabled: bool,
}

impl VlcProfileEditor {
    /// Creates a new profile editor matching `VLCProfileEditor::VLCProfileEditor`.
    ///
    /// Pass `available_muxers` (e.g. from module capability probing) and optional
    /// filter descriptors `(capability, object_name, long_name, help)`.
    pub fn new(
        name: &str,
        value: &str,
        available_muxers: BTreeSet<String>,
        filters: &[(&str, &str, &str, &str)],
    ) -> Self {
        let mut editor = Self {
            name: name.to_owned(),
            name_read_only: !name.is_empty(),
            mux_value: MUXER_SPECS[0].sout.to_owned(),
            available_muxers,
            muxer_capabilities: MuxerCapabilities::default(),
            muxer_warning: MuxerWarning::None,

            video_enable: false,
            video_copy: false,
            transcode_video_enabled: true,
            video_codec: VIDEO_CODECS[0].codec_id.to_owned(),
            vcodec_bitrate: 0,
            vcodec_qp: 0,
            vcodec_qp_enabled: false,
            vcodec_custom: String::new(),
            vcodec_framerate: 0.0,
            vcodec_scale: SCALING_FACTORS[0].to_owned(),
            vcodec_width: 0,
            vcodec_height: 0,
            video_filters: Vec::new(),

            audio_enable: false,
            audio_copy: false,
            transcode_audio_enabled: true,
            audio_codec: AUDIO_CODECS[0].codec_id.to_owned(),
            acodec_bitrate: 0,
            acodec_channels: 0,
            acodec_samplerate: 44100,
            acodec_gain: 0.0,
            audio_filters: Vec::new(),

            subtitles_enable: false,
            subtitles_overlay: false,
            subtitles_codec: SUBTITLE_CODECS[0].codec_id.to_owned(),
            subtitles_codec_enabled: true,
        };

        editor.register_filters(filters);
        editor.reset();
        editor.fill_profile(value);
        editor.mux_selected();
        editor.codec_selected();
        editor
    }

    fn register_filters(&mut self, filters: &[(&str, &str, &str, &str)]) {
        for &(capability, object_name, long_name, help) in filters {
            let item = FilterItem {
                object_name: object_name.to_owned(),
                long_name: long_name.to_owned(),
                help: help.to_owned(),
                checked: false,
            };
            match capability {
                "video filter" => self.video_filters.push(item),
                "audio filter" => self.audio_filters.push(item),
                _ => {}
            }
        }
        self.video_filters
            .sort_by(|a, b| a.long_name.cmp(&b.long_name));
        self.audio_filters
            .sort_by(|a, b| a.long_name.cmp(&b.long_name));
    }

    /// Resets editor state to defaults (`VLCProfileEditor::reset`).
    pub fn reset(&mut self) {
        self.video_copy = false;
        self.audio_copy = false;
        self.activate_panels();
        self.fix_bitrate_state();
        self.video_enable = false;
        self.audio_enable = false;
        self.subtitles_enable = false;
    }

    /// Updates sub-panel enablement based on copy and overlay flags (`activatePanels`).
    pub fn activate_panels(&mut self) {
        self.transcode_video_enabled = !self.video_copy;
        self.transcode_audio_enabled = !self.audio_copy;
        self.subtitles_codec_enabled = !self.subtitles_overlay;
    }

    /// Clears QP when bitrate is edited (`fixBirateState`).
    pub fn fix_bitrate_state(&mut self) {
        self.vcodec_qp = 0;
    }

    /// Clears bitrate when QP is edited (`fixQPState`).
    pub fn fix_qp_state(&mut self) {
        self.vcodec_bitrate = 0;
    }

    /// Selects a muxer by `sout` identifier and updates capabilities and warnings.
    pub fn select_muxer(&mut self, sout: &str) -> VlcResult<()> {
        if !MUXER_SPECS.iter().any(|m| m.sout == sout) {
            return Err(VlcError::NotFound(format!("unknown muxer '{sout}'")));
        }
        self.mux_value = sout.to_owned();
        self.mux_selected();
        Ok(())
    }

    /// Refreshes `muxer_capabilities` and `muxer_warning` from `mux_value` (`muxSelected`).
    pub fn mux_selected(&mut self) {
        let Some(spec) = MUXER_SPECS.iter().find(|m| m.sout == self.mux_value) else {
            self.muxer_capabilities = MuxerCapabilities::default();
            self.muxer_warning = MuxerWarning::None;
            return;
        };

        self.muxer_capabilities = spec.capabilities;
        if spec.module == "avformat" {
            self.muxer_warning = MuxerWarning::AvformatExternal(
                "This muxer is not provided directly by VLC: It could be missing.",
            );
        } else {
            let prefixed = format!("mux_{}", spec.module);
            if !self.available_muxers.contains(spec.module)
                && !self.available_muxers.contains(&prefixed)
            {
                self.muxer_warning = MuxerWarning::MissingMuxer(
                    "This muxer is missing. Using this profile will fail",
                );
            } else {
                self.muxer_warning = MuxerWarning::None;
            }
        }
    }

    /// Selects a video codec by codec id/fourcc and updates `vcodec_qp_enabled`.
    pub fn select_video_codec(&mut self, codec_id: &str) {
        self.video_codec = codec_id.to_owned();
        self.codec_selected();
    }

    /// Updates `vcodec_qp_enabled` based on `video_codec` (`codecSelected`).
    pub fn codec_selected(&mut self) {
        self.vcodec_qp_enabled = QP_CODECS.contains(&self.video_codec.as_str());
    }

    /// Populates editor fields from a serialized profile string (`fillProfile`).
    pub fn fill_profile(&mut self, qs: &str) {
        if is_old_format(qs) {
            self.fill_profile_old_format(qs);
            return;
        }

        for tuple in qs.split(';') {
            let mut kv = tuple.split('=');
            let (Some(key), Some(val), None) = (kv.next(), kv.next(), kv.next()) else {
                continue;
            };
            match key {
                "muxer_mux" => {
                    if MUXER_SPECS.iter().any(|m| m.sout == val) {
                        self.mux_value = val.to_owned();
                    }
                }
                "video_enable" => self.video_enable = !val.is_empty(),
                "video_copy" => self.video_copy = !val.is_empty(),
                "video_codec" => self.video_codec = val.to_owned(),
                "vcodec_bitrate" => self.vcodec_bitrate = qt_to_int(val),
                "vcodec_qp" => self.vcodec_qp = qt_to_int(val),
                "vcodec_custom" => self.vcodec_custom = percent_decode(val),
                "vcodec_framerate" => self.vcodec_framerate = qt_to_double(val),
                "vcodec_scale" => self.vcodec_scale = val.to_owned(),
                "vcodec_width" => self.vcodec_width = qt_to_int(val),
                "vcodec_height" => self.vcodec_height = qt_to_int(val),
                "video_filters" => {
                    let decoded = percent_decode(val);
                    let active: Vec<&str> = decoded.split(';').collect();
                    for item in &mut self.video_filters {
                        item.checked = active.contains(&item.object_name.as_str());
                    }
                }
                "audio_enable" => self.audio_enable = !val.is_empty(),
                "audio_copy" => self.audio_copy = !val.is_empty(),
                "audio_codec" => self.audio_codec = val.to_owned(),
                "acodec_bitrate" => self.acodec_bitrate = qt_to_int(val),
                "acodec_channels" => self.acodec_channels = qt_to_int(val),
                "acodec_samplerate" => self.acodec_samplerate = qt_to_int(val),
                "acodec_gain" => self.acodec_gain = qt_to_double(val),
                "audio_filters" => {
                    let decoded = percent_decode(val);
                    let active: Vec<&str> = decoded.split(';').collect();
                    for item in &mut self.audio_filters {
                        item.checked = active.contains(&item.object_name.as_str());
                    }
                }
                "subtitles_enable" => self.subtitles_enable = !val.is_empty(),
                "subtitles_overlay" => self.subtitles_overlay = !val.is_empty(),
                "subtitles_codec" => self.subtitles_codec = val.to_owned(),
                _ => {}
            }
        }
        self.activate_panels();
    }

    /// Populates editor fields from a legacy 16+-field profile string (`fillProfileOldFormat`).
    pub fn fill_profile_old_format(&mut self, qs: &str) {
        let options: Vec<&str> = qs.split(';').collect();
        if options.len() < 16 {
            return;
        }

        let mux = options[0];
        if MUXER_SPECS.iter().any(|m| m.sout == mux) {
            self.mux_value = mux.to_owned();
        }

        self.video_copy = qt_to_int(options[1]) == 0;
        self.video_enable = options[4] != "none";
        self.audio_copy = qt_to_int(options[2]) == 0;
        self.audio_enable = options[10] != "none";
        self.subtitles_enable = qt_to_int(options[3]) != 0;

        self.video_codec = options[4].to_owned();
        self.vcodec_bitrate = qt_to_int(options[5]);
        if qt_to_int(options[6]) > 0 {
            self.vcodec_scale = options[6].to_owned();
        } else {
            self.vcodec_scale = SCALING_FACTORS[0].to_owned();
        }
        self.vcodec_framerate = qt_to_double(options[7]);
        self.vcodec_width = qt_to_int(options[8]);
        self.vcodec_height = qt_to_int(options[9]);

        self.audio_codec = options[10].to_owned();
        self.acodec_bitrate = qt_to_int(options[11]);
        self.acodec_channels = qt_to_int(options[12]);

        let sr = qt_to_int(options[13]);
        self.acodec_samplerate = if AUDIO_SAMPLE_RATES.iter().any(|&(_, v)| v == sr) {
            sr
        } else {
            44100
        };

        self.subtitles_codec = options[14].to_owned();
        self.subtitles_overlay = qt_to_int(options[15]) != 0;

        self.activate_panels();
    }

    /// Validates editor submission (`accept`).
    pub fn accept(&self) -> VlcResult<()> {
        if self.name.is_empty() {
            return Err(VlcError::InvalidArg(
                "You must set a name for the profile.".to_owned(),
            ));
        }
        Ok(())
    }

    /// Serializes all enabled editor properties into `categ_prop=value;...`
    /// (`VLCProfileEditor::transcodeValue`).
    pub fn transcode_value(&self) -> String {
        let mut configuration: Vec<String> = Vec::new();
        let mut push_pair = |categ: &str, prop: &str, val: String| {
            if !val.is_empty() {
                configuration.push(format!("{categ}_{prop}={val}"));
            }
        };

        push_pair("muxer", "mux", self.mux_value.clone());

        if self.video_enable {
            push_pair("video", "enable", "yes".to_owned());
            if self.video_copy {
                push_pair("video", "copy", "yes".to_owned());
            } else {
                push_pair("video", "codec", self.video_codec.clone());
                push_pair("vcodec", "bitrate", self.vcodec_bitrate.to_string());
                if self.vcodec_qp_enabled {
                    push_pair("vcodec", "qp", self.vcodec_qp.to_string());
                }
                if !self.vcodec_custom.is_empty() {
                    push_pair(
                        "vcodec",
                        "custom",
                        percent_encode(&self.vcodec_custom, "", "_;"),
                    );
                }
                push_pair("vcodec", "framerate", format_qt_double(self.vcodec_framerate));
                if !self.vcodec_scale.is_empty() {
                    push_pair("vcodec", "scale", self.vcodec_scale.clone());
                }
                push_pair("vcodec", "width", self.vcodec_width.to_string());
                push_pair("vcodec", "height", self.vcodec_height.to_string());

                let checked_vfilters: Vec<&str> = self
                    .video_filters
                    .iter()
                    .filter(|f| f.checked)
                    .map(|f| f.object_name.as_str())
                    .collect();
                if !checked_vfilters.is_empty() {
                    push_pair(
                        "video",
                        "filters",
                        percent_encode(&checked_vfilters.join(";"), "", "_;"),
                    );
                }
            }
        }

        if self.audio_enable {
            push_pair("audio", "enable", "yes".to_owned());
            if self.audio_copy {
                push_pair("audio", "copy", "yes".to_owned());
            } else {
                push_pair("audio", "codec", self.audio_codec.clone());
                push_pair("acodec", "bitrate", self.acodec_bitrate.to_string());
                push_pair("acodec", "channels", self.acodec_channels.to_string());
                push_pair("acodec", "samplerate", self.acodec_samplerate.to_string());
                push_pair("acodec", "gain", format_qt_double(self.acodec_gain));

                let checked_afilters: Vec<&str> = self
                    .audio_filters
                    .iter()
                    .filter(|f| f.checked)
                    .map(|f| f.object_name.as_str())
                    .collect();
                if !checked_afilters.is_empty() {
                    push_pair(
                        "audio",
                        "filters",
                        percent_encode(&checked_afilters.join(";"), "", "_;"),
                    );
                }
            }
        }

        if self.subtitles_enable {
            push_pair("subtitles", "enable", "yes".to_owned());
            if self.subtitles_overlay {
                push_pair("subtitles", "overlay", "yes".to_owned());
            } else {
                push_pair("subtitles", "codec", self.subtitles_codec.clone());
            }
        }

        configuration.join(";")
    }
}

fn format_qt_double(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_profiles_and_h264_mp3_mp4_chain() {
        let selector = VlcProfileSelector::new();
        assert_eq!(selector.profiles().len(), 25);
        assert_eq!(selector.get_mux(), "mp4");
        assert_eq!(selector.options_changed_count(), 1);

        let mrl = selector.get_transcode().to_mrl_string();
        assert_eq!(
            mrl,
            "transcode{vcodec=h264,acodec=mpga,ab=128,channels=2,samplerate=44100,scodec=tx3g}"
        );
    }

    #[test]
    fn old_format_detection_and_parsing() {
        assert!(is_old_format(
            "mp4;1;1;1;h264;1500;1;25;1280;720;mp3;192;2;44100;tx3g;1"
        ));
        assert!(!is_old_format("muxer_mux=mp4;video_enable=yes"));

        let mut selector = VlcProfileSelector::new();
        selector.fill_profiles_combo(
            &[ProfileEntry::new(
                "Legacy",
                "ts;1;1;1;h264;800;1;30;1280;720;mpga;128;2;48000;dvbs;1",
            )],
            Some("Legacy"),
        );
        assert_eq!(selector.get_mux(), "ts");
        assert_eq!(
            selector.get_transcode().to_mrl_string(),
            "transcode{vcodec=h264,vb=800,fps=30,scale=1,width=1280,height=720,acodec=mpga,ab=128,channels=2,samplerate=48000,scodec=dvbs,soverlay}"
        );
    }

    #[test]
    fn filters_x264_options_and_audio_gain_normvol() {
        let mut selector = VlcProfileSelector::new();
        let encoded_vfilters = percent_encode("deinterlace;croppadd", "", "_;");
        let encoded_afilters = percent_encode("equalizer;compressor", "", "_;");
        let encoded_custom = percent_encode("profile=baseline;level=3.1", "", "_;");
        let profile = format!(
            "muxer_mux=mkv;video_enable=yes;video_codec=h264;vcodec_bitrate=1200;vcodec_qp=22;vcodec_custom={encoded_custom};video_filters={encoded_vfilters};audio_enable=yes;audio_codec=opus;acodec_bitrate=160;acodec_channels=2;acodec_samplerate=48000;acodec_gain=200;audio_filters={encoded_afilters}"
        );
        selector.fill_profiles_combo(&[ProfileEntry::new("Custom", profile)], Some("Custom"));

        assert_eq!(selector.get_mux(), "mkv");
        let mrl = selector.get_transcode().to_mrl_string();
        assert!(mrl.contains("vcodec=h264"));
        assert!(mrl.contains("vb=1200"));
        assert!(mrl.contains("vfilter=deinterlace:croppadd"));
        assert!(mrl.contains("venc='x264{qp=22,profile=baseline;level=3.1}'"));
        assert!(mrl.contains("afilter='normvol{max-level=2.00}:equalizer:compressor'"));
        assert!(mrl.contains("scodec=none"));
    }

    #[test]
    fn editor_state_machine_and_warnings() {
        let mut muxers = BTreeSet::new();
        muxers.insert("mp4".to_owned());
        muxers.insert("mux_ts".to_owned());

        let filters = [
            ("video filter", "deinterlace", "Deinterlace", "Deinterlace video"),
            ("audio filter", "normvol", "Volume normalizer", "Normalize volume"),
        ];
        let mut editor = VlcProfileEditor::new("", "", muxers, &filters);

        assert!(editor.accept().is_err());
        editor.name = "My Profile".to_owned();
        assert!(editor.accept().is_ok());

        editor.select_muxer("ts").unwrap();
        assert_eq!(editor.muxer_warning, MuxerWarning::None);
        assert!(editor.muxer_capabilities.stream);

        editor.select_muxer("mkv").unwrap();
        assert!(matches!(
            editor.muxer_warning,
            MuxerWarning::AvformatExternal(_)
        ));

        editor.select_muxer("ogg").unwrap();
        assert!(matches!(editor.muxer_warning, MuxerWarning::MissingMuxer(_)));

        editor.select_video_codec("h264");
        assert!(editor.vcodec_qp_enabled);
        editor.vcodec_qp = 21;
        editor.fix_qp_state();
        assert_eq!(editor.vcodec_bitrate, 0);
        editor.vcodec_bitrate = 1500;
        editor.fix_bitrate_state();
        assert_eq!(editor.vcodec_qp, 0);

        editor.video_copy = true;
        editor.subtitles_overlay = true;
        editor.activate_panels();
        assert!(!editor.transcode_video_enabled);
        assert!(!editor.subtitles_codec_enabled);
    }

    #[test]
    fn editor_fill_and_serialize_roundtrip() {
        let mut muxers = BTreeSet::new();
        muxers.insert("mp4".to_owned());
        let filters = [("video filter", "sharpen", "Sharpen", "Sharpen video")];

        let input = "muxer_mux=mp4;video_enable=yes;video_codec=h264;vcodec_bitrate=1500;vcodec_custom=profile%3Dhigh;video_filters=sharpen;audio_enable=yes;audio_codec=mp4a;acodec_bitrate=192;acodec_channels=2;acodec_samplerate=48000;subtitles_enable=yes;subtitles_codec=tx3g";
        let editor = VlcProfileEditor::new("HD", input, muxers, &filters);
        assert!(editor.name_read_only);
        assert_eq!(editor.vcodec_custom, "profile=high");
        assert!(editor.video_filters[0].checked);

        let serialized = editor.transcode_value();
        assert!(serialized.contains("muxer_mux=mp4"));
        assert!(serialized.contains("vcodec_custom=profile%3Dhigh"));
        assert!(serialized.contains("video_filters=sharpen"));
        assert!(serialized.contains("acodec_samplerate=48000"));
        assert!(serialized.contains("subtitles_codec=tx3g"));
    }
}
