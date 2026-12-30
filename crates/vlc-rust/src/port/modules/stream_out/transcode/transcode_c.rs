//! Pure-Rust port of `videolan/vlc` `modules/stream_out/transcode/transcode.c`
//! (with companion structures from `transcode.h` and `encoder/encoder.h`).
//!
//! Upstream provenance:
//! - Source: `modules/stream_out/transcode/transcode.c`
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//! - Original authors: Laurent Aimar, Gildas Bazin, Jean-Paul Saman,
//!   Antoine Cellerier, Ilkka Ollakka, VideoLAN and VLC authors.
//!
//! This module implements the `transcode` stream output (`sout filter`) module
//! configuration parsing, codec/filter setup, ES track addition/removal,
//! audio/video/SPU dispatch, master drift validation, SPU-to-video callbacks,
//! stream flushing, control queries, and PCR forwarding state machine.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use crate::prelude::*;

/// Configuration option prefix (`SOUT_CFG_PREFIX`).
pub const SOUT_CFG_PREFIX: &str = "sout-transcode-";

/// Maximum allowed master sync drift before resetting sync (`MASTER_SYNC_MAX_DRIFT`).
/// 100 ms is around the limit where lipsync issues become noticeable.
pub const MASTER_SYNC_MAX_DRIFT: VlcTick = vlc_tick_from_ms(100);

/// Default maximum processing delay passed to the track PCR helper (`VLC_TICK_FROM_SEC(4)`).
pub const DEFAULT_PCR_HELPER_MAX_DELAY: VlcTick = vlc_tick_from_sec(4);

/// Default SPU render dimensions when video output width/height are unspecified.
pub const DEFAULT_SPU_WIDTH: u32 = 1280;
pub const DEFAULT_SPU_HEIGHT: u32 = 720;

/// Bitrate scaling thresholds matching upstream `SetAudioEncoderConfig` / `SetVideoEncoderConfig`:
/// values below threshold are interpreted as kb/s and multiplied by 1000.
pub const AUDIO_BITRATE_KBPS_THRESHOLD: u32 = 4_000;
pub const VIDEO_BITRATE_KBPS_THRESHOLD: u32 = 16_000;

/// Default option values from `vlc_module_begin()`.
pub const DEFAULT_AUDIO_BITRATE_KBPS: i64 = 96;
pub const DEFAULT_POOL_SIZE: i64 = 10;
pub const MIN_POOL_SIZE: i64 = 1;
pub const MAX_POOL_SIZE: i64 = 1000;
pub const MIN_THREADS: i64 = 0;
pub const MAX_THREADS: i64 = 32;
pub const MIN_SAMPLERATE: i64 = 0;
pub const MAX_SAMPLERATE: i64 = 48_000;

/// Upstream FourCC constants used directly by `transcode.c`.
pub const VLC_CODEC_NONE: VlcFourcc = VlcFourcc(0);
pub const VLC_CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");
pub const VLC_CODEC_MP2: VlcFourcc = VlcFourcc::from_bytes(*b"mp2 ");
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");

/// Supported deinterlace modules (`ppsz_deinterlace_type`).
pub const DEINTERLACE_TYPES: &[&str] = &["deinterlace", "ffmpeg-deinterlace"];

/// Audio channel layout integer values (`channel_layout_values`).
pub const CHANNEL_LAYOUT_VALUES: &[i64] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9];

/// Audio channel layout display texts (`channel_layout_texts`).
pub const CHANNEL_LAYOUT_TEXTS: &[&str] = &[
    "default", "mono", "stereo", "2.1", "4.0", "5.0", "5.1", "7.0", "7.1", "8.1",
];

/// Accepted `sout-transcode-*` option names (`ppsz_sout_options`).
pub const SOUT_OPTIONS: &[&str] = &[
    "venc",
    "vcodec",
    "vb",
    "scale",
    "fps",
    "width",
    "height",
    "vfilter",
    "deinterlace",
    "deinterlace-module",
    "threads",
    "aenc",
    "acodec",
    "ab",
    "alang",
    "afilter",
    "samplerate",
    "channels",
    "senc",
    "scodec",
    "soverlay",
    "sfilter",
    "high-priority",
    "maxwidth",
    "maxheight",
    "pool-size",
    "forward-pcr",
];

/// Option metadata type corresponding to VLC `vlc_module_begin()` declarations.
#[derive(Debug, Clone, PartialEq)]
pub enum TranscodeOptionKind {
    Module { capability: &'static str, default: &'static str },
    ModuleList { capability: &'static str },
    String { default: Option<&'static str> },
    Integer { default: i64, min: Option<i64>, max: Option<i64> },
    Float { default: f32 },
    Bool { default: bool },
    ObsoleteBool,
}

/// Descriptor for a single `sout-transcode-*` module option.
#[derive(Debug, Clone, PartialEq)]
pub struct TranscodeOptionDescriptor {
    pub section: &'static str,
    pub key: &'static str,
    pub short_text: &'static str,
    pub long_text: &'static str,
    pub kind: TranscodeOptionKind,
}

/// Complete module option descriptors mirroring `vlc_module_begin()`.
pub const MODULE_CAPABILITY: &str = "sout filter";
pub const MODULE_CAPABILITY_SCORE: i32 = 50;
pub const MODULE_SHORTCUT: &str = "transcode";
pub const MODULE_SHORTNAME: &str = "Transcode";
pub const MODULE_DESCRIPTION: &str = "Transcode stream output";

/// Returns the static list of module option descriptors defined in `transcode.c`.
pub fn transcode_option_descriptors() -> Vec<TranscodeOptionDescriptor> {
    vec![
        TranscodeOptionDescriptor {
            section: "Video",
            key: "sout-transcode-venc",
            short_text: "Video encoder",
            long_text: "This is the video encoder module that will be used (and its associated options).",
            kind: TranscodeOptionKind::Module { capability: "video encoder", default: "none" },
        },
        TranscodeOptionDescriptor {
            section: "Video",
            key: "sout-transcode-vcodec",
            short_text: "Destination video codec",
            long_text: "This is the video codec that will be used.",
            kind: TranscodeOptionKind::String { default: None },
        },
        TranscodeOptionDescriptor {
            section: "Video",
            key: "sout-transcode-vb",
            short_text: "Video bitrate",
            long_text: "Target bitrate of the transcoded video stream.",
            kind: TranscodeOptionKind::Integer { default: 0, min: None, max: None },
        },
        TranscodeOptionDescriptor {
            section: "Video",
            key: "sout-transcode-scale",
            short_text: "Video scaling",
            long_text: "Scale factor to apply to the video while transcoding (eg: 0.25)",
            kind: TranscodeOptionKind::Float { default: 0.0 },
        },
        TranscodeOptionDescriptor {
            section: "Video",
            key: "sout-transcode-fps",
            short_text: "Video frame-rate",
            long_text: "Target output frame rate for the video stream.",
            kind: TranscodeOptionKind::String { default: None },
        },
        TranscodeOptionDescriptor {
            section: "Video",
            key: "sout-transcode-deinterlace",
            short_text: "Deinterlace video",
            long_text: "Deinterlace the video before encoding.",
            kind: TranscodeOptionKind::Bool { default: false },
        },
        TranscodeOptionDescriptor {
            section: "Video",
            key: "sout-transcode-deinterlace-module",
            short_text: "Deinterlace module",
            long_text: "Specify the deinterlace module to use.",
            kind: TranscodeOptionKind::String { default: Some("deinterlace") },
        },
        TranscodeOptionDescriptor {
            section: "Video",
            key: "sout-transcode-width",
            short_text: "Video width",
            long_text: "Output video width.",
            kind: TranscodeOptionKind::Integer { default: 0, min: None, max: None },
        },
        TranscodeOptionDescriptor {
            section: "Video",
            key: "sout-transcode-height",
            short_text: "Video height",
            long_text: "Output video height.",
            kind: TranscodeOptionKind::Integer { default: 0, min: None, max: None },
        },
        TranscodeOptionDescriptor {
            section: "Video",
            key: "sout-transcode-maxwidth",
            short_text: "Maximum video width",
            long_text: "Maximum output video width.",
            kind: TranscodeOptionKind::Integer { default: 0, min: None, max: None },
        },
        TranscodeOptionDescriptor {
            section: "Video",
            key: "sout-transcode-maxheight",
            short_text: "Maximum video height",
            long_text: "Maximum output video height.",
            kind: TranscodeOptionKind::Integer { default: 0, min: None, max: None },
        },
        TranscodeOptionDescriptor {
            section: "Video",
            key: "sout-transcode-vfilter",
            short_text: "Video filter",
            long_text: "Video filters will be applied to the video streams (after overlays are applied). You can enter a colon-separated list of filters.",
            kind: TranscodeOptionKind::ModuleList { capability: "video filter" },
        },
        TranscodeOptionDescriptor {
            section: "Audio",
            key: "sout-transcode-aenc",
            short_text: "Audio encoder",
            long_text: "This is the audio encoder module that will be used (and its associated options).",
            kind: TranscodeOptionKind::Module { capability: "audio encoder", default: "none" },
        },
        TranscodeOptionDescriptor {
            section: "Audio",
            key: "sout-transcode-acodec",
            short_text: "Destination audio codec",
            long_text: "This is the audio codec that will be used.",
            kind: TranscodeOptionKind::String { default: None },
        },
        TranscodeOptionDescriptor {
            section: "Audio",
            key: "sout-transcode-ab",
            short_text: "Audio bitrate",
            long_text: "Target bitrate of the transcoded audio stream.",
            kind: TranscodeOptionKind::Integer { default: DEFAULT_AUDIO_BITRATE_KBPS, min: None, max: None },
        },
        TranscodeOptionDescriptor {
            section: "Audio",
            key: "sout-transcode-alang",
            short_text: "Audio language",
            long_text: "This is the language of the audio stream.",
            kind: TranscodeOptionKind::String { default: None },
        },
        TranscodeOptionDescriptor {
            section: "Audio",
            key: "sout-transcode-channels",
            short_text: "Audio channels",
            long_text: "Number of audio channels in the transcoded streams.",
            kind: TranscodeOptionKind::Integer { default: 0, min: Some(0), max: Some(9) },
        },
        TranscodeOptionDescriptor {
            section: "Audio",
            key: "sout-transcode-samplerate",
            short_text: "Audio sample rate",
            long_text: "Sample rate of the transcoded audio stream (11025, 22050, 44100 or 48000).",
            kind: TranscodeOptionKind::Integer {
                default: 0,
                min: Some(MIN_SAMPLERATE),
                max: Some(MAX_SAMPLERATE),
            },
        },
        TranscodeOptionDescriptor {
            section: "Audio",
            key: "sout-transcode-afilter",
            short_text: "Audio filter",
            long_text: "Audio filters will be applied to the audio streams (after conversion filters are applied). You can enter a colon-separated list of filters.",
            kind: TranscodeOptionKind::ModuleList { capability: "audio filter" },
        },
        TranscodeOptionDescriptor {
            section: "Overlays/Subtitles",
            key: "sout-transcode-senc",
            short_text: "Subtitle encoder",
            long_text: "This is the subtitle encoder module that will be used (and its associated options).",
            kind: TranscodeOptionKind::Module { capability: "spu encoder", default: "none" },
        },
        TranscodeOptionDescriptor {
            section: "Overlays/Subtitles",
            key: "sout-transcode-scodec",
            short_text: "Destination subtitle codec",
            long_text: "This is the subtitle codec that will be used.",
            kind: TranscodeOptionKind::String { default: None },
        },
        TranscodeOptionDescriptor {
            section: "Overlays/Subtitles",
            key: "sout-transcode-soverlay",
            short_text: "Subtitle overlay",
            long_text: "",
            kind: TranscodeOptionKind::Bool { default: false },
        },
        TranscodeOptionDescriptor {
            section: "Overlays/Subtitles",
            key: "sout-transcode-sfilter",
            short_text: "Overlays",
            long_text: "This allows you to add overlays (also known as \"subpictures\") on the transcoded video stream. The subpictures produced by the filters will be overlaid directly onto the video. You can specify a colon-separated list of subpicture modules.",
            kind: TranscodeOptionKind::ModuleList { capability: "sub source" },
        },
        TranscodeOptionDescriptor {
            section: "Miscellaneous",
            key: "sout-transcode-threads",
            short_text: "Number of threads",
            long_text: "Number of threads used for the transcoding.",
            kind: TranscodeOptionKind::Integer {
                default: 0,
                min: Some(MIN_THREADS),
                max: Some(MAX_THREADS),
            },
        },
        TranscodeOptionDescriptor {
            section: "Miscellaneous",
            key: "sout-transcode-pool-size",
            short_text: "Picture pool size",
            long_text: "Defines how many pictures we allow to be in pool between decoder/encoder threads when threads > 0",
            kind: TranscodeOptionKind::Integer {
                default: DEFAULT_POOL_SIZE,
                min: Some(MIN_POOL_SIZE),
                max: Some(MAX_POOL_SIZE),
            },
        },
        TranscodeOptionDescriptor {
            section: "Miscellaneous",
            key: "sout-transcode-high-priority",
            short_text: "High priority",
            long_text: "Runs the optional encoder thread at the OUTPUT priority instead of VIDEO.",
            kind: TranscodeOptionKind::ObsoleteBool,
        },
        TranscodeOptionDescriptor {
            section: "Miscellaneous",
            key: "sout-transcode-forward-pcr",
            short_text: "Forward PCR",
            long_text: "Enable PCR events forwarding to the next stream.",
            kind: TranscodeOptionKind::Bool { default: true },
        },
    ]
}

/// Key-value item from VLC `config_chain_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigChainItem {
    pub name: String,
    pub value: Option<String>,
}

/// Parses a VLC module chain specification like `"x264{preset=fast,crf=23}:next"`
/// into `(module_name, config_chain, remainder)`.
pub fn parse_config_chain(spec: &str) -> (Option<String>, Vec<ConfigChainItem>, Option<String>) {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return (None, Vec::new(), None);
    }

    let mut brace_open = None;
    let mut colon_outside = None;
    let mut in_quotes = false;
    let mut depth = 0usize;

    for (idx, ch) in trimmed.char_indices() {
        match ch {
            '"' | '\'' => in_quotes = !in_quotes,
            '{' if !in_quotes => {
                if depth == 0 && brace_open.is_none() {
                    brace_open = Some(idx);
                }
                depth += 1;
            }
            '}' if !in_quotes && depth > 0 => {
                depth -= 1;
            }
            ':' if !in_quotes && depth == 0 => {
                colon_outside = Some(idx);
                break;
            }
            _ => {}
        }
    }

    let (head, rest) = match colon_outside {
        Some(idx) => (&trimmed[..idx], Some(trimmed[idx + 1..].trim().to_string())),
        None => (trimmed, None),
    };

    let (name_part, opts_part) = match brace_open {
        Some(open_idx) if open_idx < head.len() => {
            let after = &head[open_idx + 1..];
            let close_rel = after.rfind('}');
            let opts = match close_rel {
                Some(close_idx) => &after[..close_idx],
                None => after,
            };
            (&head[..open_idx], Some(opts))
        }
        _ => (head, None),
    };

    let mod_name = name_part.trim();
    let name = if mod_name.is_empty() {
        None
    } else {
        Some(mod_name.to_string())
    };

    let mut chain = Vec::new();
    if let Some(opts) = opts_part {
        for raw_entry in split_unquoted(opts, ',') {
            let entry = raw_entry.trim();
            if entry.is_empty() {
                continue;
            }
            if let Some((k, v)) = entry.split_once('=') {
                let key = k.trim().to_string();
                let val = unquote(v.trim()).to_string();
                chain.push(ConfigChainItem {
                    name: key,
                    value: Some(val),
                });
            } else {
                chain.push(ConfigChainItem {
                    name: entry.to_string(),
                    value: None,
                });
            }
        }
    }

    (name, chain, rest.filter(|r| !r.is_empty()))
}

fn split_unquoted(input: &str, delimiter: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut quote: Option<char> = None;

    for (idx, ch) in input.char_indices() {
        match quote {
            Some(q) if ch == q => quote = None,
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch == delimiter => {
                parts.push(&input[start..idx]);
                start = idx + ch.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(&input[start..]);
    parts
}

fn unquote(s: &str) -> &str {
    if s.len() >= 2
        && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')))
    {
        &s[1..s.len() - 1]
    } else {
        s
    }
}

/// Maps VLC codec short names / FourCC strings to `VlcFourcc` (`vlc_fourcc_GetCodecFromString`).
pub fn fourcc_from_string(cat: EsCategory, codec: &str) -> VlcFourcc {
    let trimmed = codec.trim();
    if trimmed.is_empty() {
        return VLC_CODEC_NONE;
    }

    let lower = trimmed.to_ascii_lowercase();
    match (cat, lower.as_str()) {
        (EsCategory::Audio, "mp3") => VLC_CODEC_MP3,
        (EsCategory::Audio, "mp2") | (EsCategory::Audio, "mp2a") => VLC_CODEC_MP2,
        (EsCategory::Audio, "mpga") | (EsCategory::Audio, "mp1") => VLC_CODEC_MPGA,
        (EsCategory::Audio, "aac") | (EsCategory::Audio, "mp4a") => {
            VlcFourcc::from_bytes(*b"mp4a")
        }
        (EsCategory::Audio, "a52") | (EsCategory::Audio, "ac3") => VlcFourcc::from_bytes(*b"a52 "),
        (EsCategory::Audio, "eac3") => VlcFourcc::from_bytes(*b"eac3"),
        (EsCategory::Audio, "dts") => VlcFourcc::from_bytes(*b"dts "),
        (EsCategory::Audio, "vorb") | (EsCategory::Audio, "vorbis") => {
            VlcFourcc::from_bytes(*b"vorb")
        }
        (EsCategory::Audio, "opus") => VlcFourcc::from_bytes(*b"Opus"),
        (EsCategory::Audio, "flac") => VlcFourcc::from_bytes(*b"flac"),
        (EsCategory::Audio, "s16l") | (EsCategory::Audio, "pcm") => {
            VlcFourcc::from_bytes(*b"s16l")
        }

        (EsCategory::Video, "h264") | (EsCategory::Video, "avc1") | (EsCategory::Video, "x264") => {
            VlcFourcc::from_bytes(*b"h264")
        }
        (EsCategory::Video, "hevc") | (EsCategory::Video, "h265") | (EsCategory::Video, "x265") => {
            VlcFourcc::from_bytes(*b"hevc")
        }
        (EsCategory::Video, "mp4v") | (EsCategory::Video, "mpeg4") => {
            VlcFourcc::from_bytes(*b"mp4v")
        }
        (EsCategory::Video, "mp2v") | (EsCategory::Video, "mpeg2") => {
            VlcFourcc::from_bytes(*b"mp2v")
        }
        (EsCategory::Video, "mp1v") => VlcFourcc::from_bytes(*b"mp1v"),
        (EsCategory::Video, "vp8") | (EsCategory::Video, "vp80") => VlcFourcc::from_bytes(*b"VP80"),
        (EsCategory::Video, "vp9") | (EsCategory::Video, "vp90") => VlcFourcc::from_bytes(*b"VP90"),
        (EsCategory::Video, "av1") | (EsCategory::Video, "av01") => VlcFourcc::from_bytes(*b"av01"),
        (EsCategory::Video, "theo") | (EsCategory::Video, "theora") => {
            VlcFourcc::from_bytes(*b"theo")
        }
        (EsCategory::Video, "mjpg") | (EsCategory::Video, "jpeg") => {
            VlcFourcc::from_bytes(*b"MJPG")
        }

        (EsCategory::Spu, "subt") => VlcFourcc::from_bytes(*b"subt"),
        (EsCategory::Spu, "t140") => VlcFourcc::from_bytes(*b"t140"),
        (EsCategory::Spu, "spu") | (EsCategory::Spu, "dvds") => VlcFourcc::from_bytes(*b"spu "),
        (EsCategory::Spu, "dvbs") | (EsCategory::Spu, "dvbsub") => {
            VlcFourcc::from_bytes(*b"dvbs")
        }
        (EsCategory::Spu, "ssa") | (EsCategory::Spu, "ass") => VlcFourcc::from_bytes(*b"ssa "),
        (EsCategory::Spu, "webvtt") | (EsCategory::Spu, "wvtt") => {
            VlcFourcc::from_bytes(*b"wvtt")
        }

        _ => {
            let bytes = trimmed.as_bytes();
            if bytes.len() <= 4 && !bytes.is_empty() {
                let mut raw = [b' '; 4];
                raw[..bytes.len()].copy_from_slice(bytes);
                VlcFourcc::from_bytes(raw)
            } else {
                VLC_CODEC_NONE
            }
        }
    }
}

/// Parses an unsigned rational string (`var_InheritURational` equivalent).
/// Supports `"num/den"`, `"num:den"`, integer `"30"`, or decimal `"29.97"`.
pub fn parse_urational(spec: &str) -> Option<VlcRational> {
    let s = spec.trim();
    if s.is_empty() {
        return None;
    }

    if let Some((num_s, den_s)) = s.split_once('/').or_else(|| s.split_once(':')) {
        let num: u32 = num_s.trim().parse().ok()?;
        let den: u32 = den_s.trim().parse().ok()?;
        if den == 0 {
            return None;
        }
        let g = gcd_u32(num, den);
        return Some(VlcRational::new(num / g, den / g));
    }

    if let Some((int_part, frac_part)) = s.split_once('.') {
        let scale = 10u32.checked_pow(frac_part.len() as u32)?;
        let whole: u32 = if int_part.is_empty() {
            0
        } else {
            int_part.parse().ok()?
        };
        let frac: u32 = if frac_part.is_empty() {
            0
        } else {
            frac_part.parse().ok()?
        };
        let num = whole.checked_mul(scale)?.checked_add(frac)?;
        let g = gcd_u32(num, scale);
        return Some(VlcRational::new(num / g, scale / g));
    }

    let num: u32 = s.parse().ok()?;
    Some(VlcRational::new(num, 1))
}

const fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    if a == 0 { 1 } else { a }
}

/// Option bag representing VLC object variables / `sout-transcode-*` chain config.
#[derive(Debug, Clone, Default)]
pub struct TranscodeOptions {
    values: HashMap<String, VlcValue>,
}

impl TranscodeOptions {
    /// Creates an option bag populated with VLC module defaults.
    pub fn with_defaults() -> Self {
        let mut opts = Self::default();
        for desc in transcode_option_descriptors() {
            let short_key = desc.key.strip_prefix(SOUT_CFG_PREFIX).unwrap_or(desc.key);
            let val = match desc.kind {
                TranscodeOptionKind::Module { default, .. } => {
                    VlcValue::String(default.to_string())
                }
                TranscodeOptionKind::ModuleList { .. } => VlcValue::String(String::new()),
                TranscodeOptionKind::String { default } => {
                    VlcValue::String(default.unwrap_or("").to_string())
                }
                TranscodeOptionKind::Integer { default, .. } => VlcValue::Int(default),
                TranscodeOptionKind::Float { default } => VlcValue::Float(default),
                TranscodeOptionKind::Bool { default } => VlcValue::Bool(default),
                TranscodeOptionKind::ObsoleteBool => continue,
            };
            opts.values.insert(short_key.to_string(), val);
        }
        opts
    }

    /// Sets an option (accepting either `"vcodec"` or `"sout-transcode-vcodec"`).
    pub fn set(&mut self, key: &str, value: VlcValue) {
        let normalized = key.strip_prefix(SOUT_CFG_PREFIX).unwrap_or(key);
        self.values.insert(normalized.to_string(), value);
    }

    /// Parses a `sout` config chain list into option values (only accepting `SOUT_OPTIONS`).
    pub fn apply_config_chain(&mut self, items: &[ConfigChainItem]) -> VlcResult<()> {
        for item in items {
            let key = item.name.strip_prefix(SOUT_CFG_PREFIX).unwrap_or(&item.name);
            if !SOUT_OPTIONS.contains(&key) {
                return Err(VlcError::InvalidArg(format!(
                    "unknown transcode option: {}",
                    item.name
                )));
            }
            let val = match item.value.as_deref() {
                None => VlcValue::Bool(true),
                Some(s) => match key {
                    "deinterlace" | "soverlay" | "forward-pcr" | "high-priority" => {
                        let b = matches!(
                            s.to_ascii_lowercase().as_str(),
                            "1" | "true" | "yes" | "on"
                        );
                        VlcValue::Bool(b)
                    }
                    "vb" | "width" | "height" | "maxwidth" | "maxheight" | "threads"
                    | "pool-size" | "ab" | "samplerate" | "channels" => {
                        let i = s.parse::<i64>().map_err(|_| {
                            VlcError::InvalidArg(format!("invalid integer for {key}: {s}"))
                        })?;
                        VlcValue::Int(i)
                    }
                    "scale" => {
                        let f = s.parse::<f32>().map_err(|_| {
                            VlcError::InvalidArg(format!("invalid float for {key}: {s}"))
                        })?;
                        VlcValue::Float(f)
                    }
                    _ => VlcValue::String(s.to_string()),
                },
            };
            self.set(key, val);
        }
        Ok(())
    }

    pub fn get_string(&self, key: &str) -> Option<String> {
        let k = key.strip_prefix(SOUT_CFG_PREFIX).unwrap_or(key);
        match self.values.get(k) {
            Some(VlcValue::String(s)) => Some(s.clone()),
            _ => None,
        }
    }

    pub fn get_non_empty_string(&self, key: &str) -> Option<String> {
        self.get_string(key).filter(|s| !s.is_empty())
    }

    pub fn get_int(&self, key: &str) -> i64 {
        let k = key.strip_prefix(SOUT_CFG_PREFIX).unwrap_or(key);
        match self.values.get(k) {
            Some(VlcValue::Int(v)) => *v,
            _ => 0,
        }
    }

    pub fn get_float(&self, key: &str) -> f32 {
        let k = key.strip_prefix(SOUT_CFG_PREFIX).unwrap_or(key);
        match self.values.get(k) {
            Some(VlcValue::Float(v)) => *v,
            Some(VlcValue::Int(v)) => *v as f32,
            _ => 0.0,
        }
    }

    pub fn get_bool(&self, key: &str) -> bool {
        let k = key.strip_prefix(SOUT_CFG_PREFIX).unwrap_or(key);
        match self.values.get(k) {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(v)) => *v != 0,
            _ => false,
        }
    }
}

/// Audio encoder configuration (`transcode_encoder_config_t::audio`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AudioEncoderConfig {
    pub bitrate: u32,
    pub sample_rate: u32,
    pub channels: u32,
}

/// Video threading parameters (`transcode_encoder_config_t::video.threads`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VideoThreadsConfig {
    pub count: u32,
    pub pool_size: u32,
}

/// Video encoder configuration (`transcode_encoder_config_t::video`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VideoEncoderConfig {
    pub bitrate: u32,
    pub scale: f32,
    pub width: u32,
    pub max_width: u32,
    pub height: u32,
    pub max_height: u32,
    pub hurry_up: bool,
    pub fps: VlcRational,
    pub threads: VideoThreadsConfig,
}

/// SPU encoder configuration (`transcode_encoder_config_t::spu`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SpuEncoderConfig {
    pub width: u32,
    pub height: u32,
}

/// Category-specific encoder parameters.
#[derive(Debug, Clone, PartialEq)]
pub enum EncoderSpecificConfig {
    Audio(AudioEncoderConfig),
    Video(VideoEncoderConfig),
    Spu(SpuEncoderConfig),
}

/// Transcode encoder configuration (`transcode_encoder_config_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct TranscodeEncoderConfig {
    pub codec: VlcFourcc,
    pub name: Option<String>,
    pub lang: Option<String>,
    pub config_chain: Vec<ConfigChainItem>,
    pub specific: EncoderSpecificConfig,
}

impl TranscodeEncoderConfig {
    pub fn new_audio() -> Self {
        Self {
            codec: VLC_CODEC_NONE,
            name: None,
            lang: None,
            config_chain: Vec::new(),
            specific: EncoderSpecificConfig::Audio(AudioEncoderConfig::default()),
        }
    }

    pub fn new_video() -> Self {
        Self {
            codec: VLC_CODEC_NONE,
            name: None,
            lang: None,
            config_chain: Vec::new(),
            specific: EncoderSpecificConfig::Video(VideoEncoderConfig::default()),
        }
    }

    pub fn new_spu() -> Self {
        Self {
            codec: VLC_CODEC_NONE,
            name: None,
            lang: None,
            config_chain: Vec::new(),
            specific: EncoderSpecificConfig::Spu(SpuEncoderConfig::default()),
        }
    }

    pub fn audio(&self) -> Option<&AudioEncoderConfig> {
        match &self.specific {
            EncoderSpecificConfig::Audio(a) => Some(a),
            _ => None,
        }
    }

    pub fn audio_mut(&mut self) -> Option<&mut AudioEncoderConfig> {
        match &mut self.specific {
            EncoderSpecificConfig::Audio(a) => Some(a),
            _ => None,
        }
    }

    pub fn video(&self) -> Option<&VideoEncoderConfig> {
        match &self.specific {
            EncoderSpecificConfig::Video(v) => Some(v),
            _ => None,
        }
    }

    pub fn video_mut(&mut self) -> Option<&mut VideoEncoderConfig> {
        match &mut self.specific {
            EncoderSpecificConfig::Video(v) => Some(v),
            _ => None,
        }
    }

    pub fn spu(&self) -> Option<&SpuEncoderConfig> {
        match &self.specific {
            EncoderSpecificConfig::Spu(s) => Some(s),
            _ => None,
        }
    }

    pub fn spu_mut(&mut self) -> Option<&mut SpuEncoderConfig> {
        match &mut self.specific {
            EncoderSpecificConfig::Spu(s) => Some(s),
            _ => None,
        }
    }
}

/// Video filter configuration (`sout_filters_config_t::video`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VideoFiltersConfig {
    pub deinterlace: Option<String>,
    pub deinterlace_cfg: Vec<ConfigChainItem>,
    pub spu_sources: Option<String>,
    pub reorient: bool,
}

/// Stream output filter chain configuration (`sout_filters_config_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SoutFiltersConfig {
    pub filters: Option<String>,
    pub video: VideoFiltersConfig,
}

/// Builds audio encoder configuration matching `SetAudioEncoderConfig`.
pub fn set_audio_encoder_config(
    opts: &TranscodeOptions,
    warnings: &mut Vec<String>,
) -> TranscodeEncoderConfig {
    let mut cfg = TranscodeEncoderConfig::new_audio();

    if let Some(aenc) = opts.get_string("aenc") {
        if aenc != "none" && !aenc.is_empty() {
            let (name, chain, _) = parse_config_chain(&aenc);
            cfg.name = name;
            cfg.config_chain = chain;
        }
    }

    if let Some(acodec) = opts.get_non_empty_string("acodec") {
        cfg.codec = fourcc_from_string(EsCategory::Audio, &acodec);
    }

    let mut bitrate = opts.get_int("ab").max(0) as u32;
    if bitrate < AUDIO_BITRATE_KBPS_THRESHOLD {
        bitrate = bitrate.saturating_mul(1000);
    }

    let sample_rate = opts
        .get_int("samplerate")
        .clamp(MIN_SAMPLERATE, MAX_SAMPLERATE) as u32;
    let mut channels = opts.get_int("channels").max(0) as u32;

    if cfg.codec != VLC_CODEC_NONE {
        if (cfg.codec == VLC_CODEC_MP3
            || cfg.codec == VLC_CODEC_MP2
            || cfg.codec == VLC_CODEC_MPGA)
            && channels > 2
        {
            warnings.push(format!(
                "{channels} channels invalid for mp2/mp3, forcing to 2"
            ));
            channels = 2;
        }
    }

    cfg.lang = opts.get_non_empty_string("alang");
    if let Some(audio) = cfg.audio_mut() {
        audio.bitrate = bitrate;
        audio.sample_rate = sample_rate;
        audio.channels = channels;
    }
    cfg
}

/// Builds video encoder configuration matching `SetVideoEncoderConfig`.
pub fn set_video_encoder_config(opts: &TranscodeOptions) -> TranscodeEncoderConfig {
    let mut cfg = TranscodeEncoderConfig::new_video();

    if let Some(venc) = opts.get_string("venc") {
        if venc != "none" && !venc.is_empty() {
            let (name, chain, _) = parse_config_chain(&venc);
            cfg.name = name;
            cfg.config_chain = chain;
        }
    }

    if let Some(vcodec) = opts.get_non_empty_string("vcodec") {
        cfg.codec = fourcc_from_string(EsCategory::Video, &vcodec);
    }

    let mut bitrate = opts.get_int("vb").max(0) as u32;
    if bitrate < VIDEO_BITRATE_KBPS_THRESHOLD {
        bitrate = bitrate.saturating_mul(1000);
    }

    let scale = opts.get_float("scale");
    let fps = opts
        .get_non_empty_string("fps")
        .and_then(|s| parse_urational(&s))
        .unwrap_or(VlcRational::new(0, 1));

    let width = opts.get_int("width").max(0) as u32;
    let height = opts.get_int("height").max(0) as u32;
    let max_width = opts.get_int("maxwidth").max(0) as u32;
    let max_height = opts.get_int("maxheight").max(0) as u32;

    let threads_count = opts.get_int("threads").clamp(MIN_THREADS, MAX_THREADS) as u32;
    let pool_size = opts.get_int("pool-size").clamp(MIN_POOL_SIZE, MAX_POOL_SIZE) as u32;

    if let Some(video) = cfg.video_mut() {
        video.bitrate = bitrate;
        video.scale = scale;
        video.fps = fps;
        video.width = width;
        video.height = height;
        video.max_width = max_width;
        video.max_height = max_height;
        video.threads = VideoThreadsConfig {
            count: threads_count,
            pool_size,
        };
    }
    cfg
}

/// Builds SPU encoder configuration matching `SetSPUEncoderConfig`.
pub fn set_spu_encoder_config(opts: &TranscodeOptions) -> TranscodeEncoderConfig {
    let mut cfg = TranscodeEncoderConfig::new_spu();

    if let Some(senc) = opts.get_string("senc") {
        if senc != "none" && !senc.is_empty() {
            let (name, chain, _) = parse_config_chain(&senc);
            cfg.name = name;
            cfg.config_chain = chain;
        }
    }

    if let Some(scodec) = opts.get_non_empty_string("scodec") {
        cfg.codec = fourcc_from_string(EsCategory::Spu, &scodec);
    }

    cfg
}

/// Elementary stream format descriptor (`es_format_t` subset needed by `transcode.c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub language: Option<String>,
    pub description: Option<String>,
    pub extra: VlcMeta,
}

impl EsFormat {
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            id: -1,
            group: -1,
            language: None,
            description: None,
            extra: VlcMeta::new(),
        }
    }

    /// Mirrors `es_format_SetMeta` from `transcode.h`.
    pub fn set_meta(&mut self, src: &EsFormat) {
        self.group = src.group;
        self.id = src.id;
        if let Some(ref lang) = src.language {
            self.language = Some(lang.clone());
        }
        if let Some(ref desc) = src.description {
            self.description = Some(desc.clone());
        }
    }
}

/// Subpicture unit passed from SPU tracks to video overlay (`subpicture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subpicture {
    pub pts: VlcTick,
    pub payload: Vec<u8>,
}

/// SPU highlight payload for `SOUT_STREAM_ID_SPU_HIGHLIGHT`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpuHighlight {
    pub x_start: i32,
    pub y_start: i32,
    pub x_end: i32,
    pub y_end: i32,
}

/// `Control` queries handled by `transcode.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoutStreamControlQuery {
    SpuHighlight {
        track_id: usize,
        highlight: SpuHighlight,
    },
    IsSynchronous,
}

/// Replies returned by `Control`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoutStreamControlReply {
    Handled,
    IsSynchronous(bool),
}

/// Result of signaling an incoming PCR to `VlcPcrSync`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PcrSyncStatus {
    ForwardPcr,
    DropPcr,
}

/// Pure-Rust PCR synchronization state machine (`vlc_pcr_sync_t` contract used by `transcode.c`).
#[derive(Debug, Default)]
pub struct PcrSync {
    pending_pcrs: VecDeque<VlcTick>,
    track_count: usize,
}

impl PcrSync {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_track(&mut self) {
        self.track_count += 1;
    }

    pub fn unregister_track(&mut self) {
        self.track_count = self.track_count.saturating_sub(1);
        if self.track_count == 0 {
            self.pending_pcrs.clear();
        }
    }

    /// Signals a PCR (`vlc_pcr_sync_SignalPCR`).
    /// When no tracks are registered or no frames are queued ahead, forwards immediately;
    /// otherwise queues the PCR for release when matching frames leave the encoder.
    pub fn signal_pcr(&mut self, pcr: VlcTick, has_pending_frames: bool) -> PcrSyncStatus {
        if self.track_count == 0 || !has_pending_frames {
            PcrSyncStatus::ForwardPcr
        } else {
            self.pending_pcrs.push_back(pcr);
            PcrSyncStatus::DropPcr
        }
    }

    pub fn pop_pcr_up_to(&mut self, frame_ts: VlcTick) -> VlcTick {
        let mut ready = VLC_TICK_INVALID;
        while let Some(&front) = self.pending_pcrs.front() {
            if frame_ts == VLC_TICK_INVALID || front <= frame_ts {
                ready = front;
                self.pending_pcrs.pop_front();
            } else {
                break;
            }
        }
        ready
    }
}

/// Per-track PCR helper (`transcode_track_pcr_helper_t` contract from `pcr_helper.h`).
#[derive(Debug)]
pub struct TrackPcrHelper {
    max_delay: VlcTick,
    in_flight_timestamps: VecDeque<VlcTick>,
}

impl TrackPcrHelper {
    pub fn new(max_delay: VlcTick) -> Self {
        Self {
            max_delay,
            in_flight_timestamps: VecDeque::new(),
        }
    }

    /// Signals a frame entering the transcode pipeline (`SignalEnteringFrame`).
    /// Returns an optional synthesized PCR if an older frame exceeded `max_delay`.
    pub fn signal_entering_frame(&mut self, frame: &VlcFrame) -> VlcTick {
        let ts = if frame.dts != VLC_TICK_INVALID {
            frame.dts
        } else {
            frame.pts
        };
        let mut dropped_pcr = VLC_TICK_INVALID;

        if ts != VLC_TICK_INVALID {
            while let Some(&oldest) = self.in_flight_timestamps.front() {
                if oldest != VLC_TICK_INVALID && ts.saturating_sub(oldest) > self.max_delay {
                    dropped_pcr = oldest;
                    self.in_flight_timestamps.pop_front();
                } else {
                    break;
                }
            }
        }

        self.in_flight_timestamps.push_back(ts);
        dropped_pcr
    }

    /// Signals a frame leaving the encoder (`SignalLeavingFrame`).
    /// Pops the matching input frame and pops any queued PCR from `pcr_sync`.
    pub fn signal_leaving_frame(
        &mut self,
        frame: &VlcFrame,
        pcr_sync: &mut PcrSync,
    ) -> VlcResult<VlcTick> {
        if self.in_flight_timestamps.is_empty() {
            return Err(VlcError::Generic(
                "transcode output frame has no matching input frame".to_string(),
            ));
        }

        let _entered = self.in_flight_timestamps.pop_front();
        let leave_ts = if frame.dts != VLC_TICK_INVALID {
            frame.dts
        } else {
            frame.pts
        };
        Ok(pcr_sync.pop_pcr_up_to(leave_ts))
    }

    pub fn has_pending_frames(&self) -> bool {
        !self.in_flight_timestamps.is_empty()
    }
}

/// Callback interface abstracting downstream `sout_stream_t *p_next` and the
/// category-specific transcode processors (`audio.c`, `video.c`, `spu.c`).
pub trait TranscodeBackend {
    fn downstream_add(&mut self, fmt: &EsFormat, es_id: Option<&str>) -> VlcResult<usize>;
    fn downstream_del(&mut self, downstream_id: usize);
    fn downstream_send(&mut self, downstream_id: usize, frame: VlcFrame) -> VlcResult<()>;
    fn downstream_set_pcr(&mut self, pcr: VlcTick);
    fn downstream_control(&mut self, query: SoutStreamControlQuery) -> VlcResult<SoutStreamControlReply>;

    fn audio_init(
        &mut self,
        track_id: usize,
        fmt: &EsFormat,
        enc_cfg: &TranscodeEncoderConfig,
        filters_cfg: &SoutFiltersConfig,
    ) -> VlcResult<EsFormat>;
    fn audio_process(
        &mut self,
        track_id: usize,
        input: Option<VlcFrame>,
    ) -> VlcResult<Vec<VlcFrame>>;
    fn audio_clean(&mut self, track_id: usize);

    fn video_init(
        &mut self,
        track_id: usize,
        fmt: &EsFormat,
        enc_cfg: &TranscodeEncoderConfig,
        filters_cfg: &SoutFiltersConfig,
    ) -> VlcResult<EsFormat>;
    fn video_process(
        &mut self,
        track_id: usize,
        input: Option<VlcFrame>,
    ) -> VlcResult<Vec<VlcFrame>>;
    fn video_flush(&mut self, track_id: usize);
    fn video_clean(&mut self, track_id: usize);
    fn video_get_output_dimensions(&self, track_id: usize) -> VlcResult<(u32, u32)>;
    fn video_push_spu(&mut self, track_id: usize, spu: Subpicture);

    fn spu_init(
        &mut self,
        track_id: usize,
        fmt: &EsFormat,
        enc_cfg: &TranscodeEncoderConfig,
        soverlay: bool,
    ) -> VlcResult<Option<EsFormat>>;
    fn spu_process(
        &mut self,
        track_id: usize,
        input: Option<VlcFrame>,
    ) -> VlcResult<Vec<VlcFrame>>;
    fn spu_clean(&mut self, track_id: usize);
}

/// Per-track state corresponding to `sout_stream_id_sys_t`.
#[derive(Debug)]
pub struct SoutStreamIdSys {
    pub track_id: usize,
    pub b_transcode: bool,
    pub b_error: AtomicBool,
    pub downstream_id: Option<usize>,
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub es_id: Option<String>,
    pub drift: VlcTick,
    pub pcr_helper: Option<TrackPcrHelper>,
}

impl SoutStreamIdSys {
    pub fn cat(&self) -> EsCategory {
        self.fmt_in.cat
    }

    pub fn has_error(&self) -> bool {
        self.b_error.load(Ordering::Acquire)
    }

    pub fn set_error(&self) {
        self.b_error.store(true, Ordering::Release);
    }
}

/// Shared synchronization & track registry protected by `sout_stream_sys_t::lock`.
#[derive(Debug, Default)]
pub struct TranscodeSharedState {
    pub id_master_sync: Option<usize>,
    pub id_video: Option<usize>,
    pub tracks: HashMap<usize, SoutStreamIdSys>,
    pub next_track_id: usize,
    pub pcr_sync: Option<PcrSync>,
    pub pcr_forwarding_enabled: bool,
    pub first_pcr_sent: bool,
    pub pcr_sync_has_input: bool,
    pub transcoded_stream_nb: u32,
}

/// Main `transcode` module state (`sout_stream_sys_t`).
#[derive(Debug)]
pub struct TranscodeStream {
    pub b_soverlay: bool,
    pub b_master_sync: bool,
    pub aenc_cfg: TranscodeEncoderConfig,
    pub afilters_cfg: SoutFiltersConfig,
    pub venc_cfg: TranscodeEncoderConfig,
    pub vfilters_cfg: SoutFiltersConfig,
    pub senc_cfg: TranscodeEncoderConfig,
    pub warnings: Vec<String>,
    pub shared: Mutex<TranscodeSharedState>,
}

impl TranscodeStream {
    /// Opens and configures the transcode module (`Open`).
    pub fn open(opts: &TranscodeOptions) -> VlcResult<Self> {
        let mut warnings = Vec::new();
        let pcr_forwarding_enabled = opts.get_bool("forward-pcr");

        let aenc_cfg = set_audio_encoder_config(opts, &mut warnings);
        let mut afilters_cfg = SoutFiltersConfig::default();
        afilters_cfg.filters = opts.get_non_empty_string("afilter");

        let venc_cfg = set_video_encoder_config(opts);
        let b_master_sync = venc_cfg
            .video()
            .is_some_and(|v| v.fps.num > 0);

        let mut vfilters_cfg = SoutFiltersConfig::default();
        vfilters_cfg.filters = opts.get_non_empty_string("vfilter");
        if opts.get_bool("deinterlace") {
            if let Some(deint) = opts.get_non_empty_string("deinterlace-module") {
                let (name, chain, _) = parse_config_chain(&deint);
                vfilters_cfg.video.deinterlace = name;
                vfilters_cfg.video.deinterlace_cfg = chain;
            }
        }
        vfilters_cfg.video.spu_sources = opts.get_non_empty_string("sfilter");

        let mut senc_cfg = set_spu_encoder_config(opts);
        let b_soverlay = opts.get_bool("soverlay");

        let (vid_w, vid_h) = venc_cfg
            .video()
            .map(|v| (v.width, v.height))
            .unwrap_or((0, 0));
        if let Some(spu) = senc_cfg.spu_mut() {
            spu.width = if vid_w > 0 { vid_w } else { DEFAULT_SPU_WIDTH };
            spu.height = if vid_h > 0 { vid_h } else { DEFAULT_SPU_HEIGHT };
        }

        // Blending can't work outside of normal orientation.
        vfilters_cfg.video.reorient = b_soverlay || vfilters_cfg.video.spu_sources.is_some();

        let shared = TranscodeSharedState {
            id_master_sync: None,
            id_video: None,
            tracks: HashMap::new(),
            next_track_id: 1,
            pcr_sync: if pcr_forwarding_enabled {
                Some(PcrSync::new())
            } else {
                None
            },
            pcr_forwarding_enabled,
            first_pcr_sent: false,
            pcr_sync_has_input: false,
            transcoded_stream_nb: 0,
        };

        Ok(Self {
            b_soverlay,
            b_master_sync,
            aenc_cfg,
            afilters_cfg,
            venc_cfg,
            vfilters_cfg,
            senc_cfg,
            warnings,
            shared: Mutex::new(shared),
        })
    }

    /// Implements `transcode_downstream_Add` metadata/language preservation.
    pub fn downstream_add<B: TranscodeBackend>(
        &self,
        backend: &mut B,
        fmt_orig: &EsFormat,
        fmt: &EsFormat,
        es_id: Option<&str>,
    ) -> VlcResult<usize> {
        let mut tmp = fmt.clone();
        if tmp.language.is_none() {
            if let Some(ref lang) = self.aenc_cfg.lang {
                tmp.language = Some(lang.clone());
            } else if let Some(ref orig_lang) = fmt_orig.language {
                tmp.language = Some(orig_lang.clone());
            }
        }
        if tmp.id != fmt_orig.id {
            tmp.id = fmt_orig.id;
        }
        if tmp.group != fmt_orig.group {
            tmp.group = fmt_orig.group;
        }
        backend.downstream_add(&tmp, es_id)
    }

    /// Adds an elementary stream (`Add`), returning its `track_id`.
    pub fn add<B: TranscodeBackend>(
        &self,
        backend: &mut B,
        fmt: &EsFormat,
        es_id: Option<&str>,
    ) -> VlcResult<usize> {
        let track_id = {
            let mut guard = self.shared.lock().map_err(|_| {
                VlcError::Generic("transcode shared state poisoned".to_string())
            })?;
            let id = guard.next_track_id;
            guard.next_track_id += 1;
            id
        };

        let mut fmt_out = fmt.clone();
        fmt_out.set_meta(fmt);

        let mut b_transcode = true;
        let mut downstream_id = None;
        let mut set_master_sync = false;
        let mut set_video_id = false;

        match fmt.cat {
            EsCategory::Audio if self.aenc_cfg.codec != VLC_CODEC_NONE => {
                let out_fmt =
                    backend.audio_init(track_id, fmt, &self.aenc_cfg, &self.afilters_cfg)?;
                match self.downstream_add(backend, fmt, &out_fmt, es_id) {
                    Ok(ds_id) => downstream_id = Some(ds_id),
                    Err(e) => {
                        backend.audio_clean(track_id);
                        return Err(e);
                    }
                }
                fmt_out = out_fmt;
                set_master_sync = self.b_master_sync;
            }
            EsCategory::Video if self.venc_cfg.codec != VLC_CODEC_NONE => {
                let out_fmt =
                    backend.video_init(track_id, fmt, &self.venc_cfg, &self.vfilters_cfg)?;
                match self.downstream_add(backend, fmt, &out_fmt, es_id) {
                    Ok(ds_id) => downstream_id = Some(ds_id),
                    Err(e) => {
                        backend.video_clean(track_id);
                        return Err(e);
                    }
                }
                fmt_out = out_fmt;
                set_video_id = true;
            }
            EsCategory::Spu if self.senc_cfg.codec != VLC_CODEC_NONE || self.b_soverlay => {
                if let Some(out_fmt) =
                    backend.spu_init(track_id, fmt, &self.senc_cfg, self.b_soverlay)?
                {
                    match self.downstream_add(backend, fmt, &out_fmt, es_id) {
                        Ok(ds_id) => downstream_id = Some(ds_id),
                        Err(e) => {
                            backend.spu_clean(track_id);
                            return Err(e);
                        }
                    }
                    fmt_out = out_fmt;
                }
            }
            _ => {
                b_transcode = false;
                downstream_id = Some(self.downstream_add(backend, fmt, fmt, es_id)?);
            }
        }

        let mut guard = self.shared.lock().map_err(|_| {
            VlcError::Generic("transcode shared state poisoned".to_string())
        })?;

        if set_master_sync && guard.id_master_sync.is_none() {
            guard.id_master_sync = Some(track_id);
        }
        if set_video_id && guard.id_video.is_none() {
            guard.id_video = Some(track_id);
        }

        let pcr_helper = if b_transcode {
            guard.transcoded_stream_nb += 1;
            if guard.pcr_forwarding_enabled {
                if let Some(ref mut sync) = guard.pcr_sync {
                    sync.register_track();
                }
                Some(TrackPcrHelper::new(DEFAULT_PCR_HELPER_MAX_DELAY))
            } else {
                None
            }
        } else {
            None
        };

        guard.tracks.insert(
            track_id,
            SoutStreamIdSys {
                track_id,
                b_transcode,
                b_error: AtomicBool::new(false),
                downstream_id,
                fmt_in: fmt.clone(),
                fmt_out,
                es_id: es_id.map(str::to_string),
                drift: 0,
                pcr_helper,
            },
        );

        Ok(track_id)
    }

    /// Removes and cleans up a stream (`Del`).
    pub fn del<B: TranscodeBackend>(&self, backend: &mut B, track_id: usize) {
        let track_info = {
            let guard = self.shared.lock();
            let Ok(guard) = guard else { return };
            guard.tracks.get(&track_id).map(|t| {
                (
                    t.b_transcode,
                    t.cat(),
                    t.has_error(),
                    t.downstream_id,
                )
            })
        };

        let Some((b_transcode, cat, has_error, downstream_id)) = track_info else {
            return;
        };

        if b_transcode {
            match cat {
                EsCategory::Audio => {
                    let _ = self.send(backend, track_id, None);
                    if let Ok(mut guard) = self.shared.lock() {
                        if guard.id_master_sync == Some(track_id) {
                            guard.id_master_sync = None;
                        }
                    }
                    backend.audio_clean(track_id);
                }
                EsCategory::Video => {
                    if !has_error {
                        let _ = self.send(backend, track_id, None);
                    }
                    if let Ok(mut guard) = self.shared.lock() {
                        if guard.id_video == Some(track_id) {
                            guard.id_video = None;
                        }
                    }
                    backend.video_clean(track_id);
                }
                EsCategory::Spu => {
                    backend.spu_clean(track_id);
                }
                _ => {}
            }

            if let Ok(mut guard) = self.shared.lock() {
                if let Some(ref mut sync) = guard.pcr_sync {
                    sync.unregister_track();
                }
                guard.transcoded_stream_nb = guard.transcoded_stream_nb.saturating_sub(1);
            }
        }

        if let Some(ds_id) = downstream_id {
            backend.downstream_del(ds_id);
        }

        if let Ok(mut guard) = self.shared.lock() {
            guard.tracks.remove(&track_id);
        }
    }

    /// Processes and forwards a frame (`Send`). `frame = None` drains the pipeline.
    pub fn send<B: TranscodeBackend>(
        &self,
        backend: &mut B,
        track_id: usize,
        frame: Option<VlcFrame>,
    ) -> VlcResult<()> {
        let (has_error, b_transcode, downstream_id, cat) = {
            let guard = self.shared.lock().map_err(|_| {
                VlcError::Generic("transcode shared state poisoned".to_string())
            })?;
            let track = guard.tracks.get(&track_id).ok_or_else(|| {
                VlcError::NotFound(format!("unknown transcode track {track_id}"))
            })?;
            (
                track.has_error(),
                track.b_transcode,
                track.downstream_id,
                track.cat(),
            )
        };

        if has_error {
            return Err(VlcError::Generic("track is in error state".to_string()));
        }

        if !b_transcode {
            let ds_id = downstream_id.ok_or_else(|| {
                VlcError::Generic("passthrough track missing downstream_id".to_string())
            })?;
            return match frame {
                Some(f) => backend.downstream_send(ds_id, f),
                None => Ok(()),
            };
        }

        let mut dropped_frame_ts = VLC_TICK_INVALID;
        if let Some(ref entering) = frame {
            let mut guard = self.shared.lock().map_err(|_| {
                VlcError::Generic("transcode shared state poisoned".to_string())
            })?;
            if guard.pcr_forwarding_enabled {
                if !guard.pcr_sync_has_input {
                    guard.pcr_sync_has_input = true;
                }
                if let Some(track) = guard.tracks.get_mut(&track_id) {
                    if let Some(ref mut helper) = track.pcr_helper {
                        dropped_frame_ts = helper.signal_entering_frame(entering);
                    }
                }
            }
        }
        if dropped_frame_ts != VLC_TICK_INVALID {
            backend.downstream_set_pcr(dropped_frame_ts);
        }

        let process_res = match cat {
            EsCategory::Audio => backend.audio_process(track_id, frame),
            EsCategory::Video => backend.video_process(track_id, frame),
            EsCategory::Spu => backend.spu_process(track_id, frame),
            _ => Err(VlcError::Unsupported(format!(
                "unsupported ES category {cat:?}"
            ))),
        };

        let out_frames = match process_res {
            Ok(frames) => frames,
            Err(err) => {
                if let Ok(guard) = self.shared.lock() {
                    if let Some(track) = guard.tracks.get(&track_id) {
                        track.set_error();
                    }
                }
                return Err(err);
            }
        };

        for out_frame in out_frames {
            let mut pcr = VLC_TICK_INVALID;
            {
                let mut guard = self.shared.lock().map_err(|_| {
                    VlcError::Generic("transcode shared state poisoned".to_string())
                })?;
                if guard.pcr_forwarding_enabled {
                    let mut pcr_sync_opt = guard.pcr_sync.take();
                    let status = if let (Some(track), Some(sync)) =
                        (guard.tracks.get_mut(&track_id), pcr_sync_opt.as_mut())
                    {
                        if let Some(ref mut helper) = track.pcr_helper {
                            helper.signal_leaving_frame(&out_frame, sync)
                        } else {
                            Ok(VLC_TICK_INVALID)
                        }
                    } else {
                        Ok(VLC_TICK_INVALID)
                    };
                    guard.pcr_sync = pcr_sync_opt;

                    match status {
                        Ok(v) => pcr = v,
                        Err(_) => {
                            self.disable_pcr_forwarding_locked(&mut guard);
                        }
                    }
                }
            }

            let ds_id = downstream_id.ok_or_else(|| {
                VlcError::Generic("transcode track missing downstream_id".to_string())
            })?;
            backend.downstream_send(ds_id, out_frame)?;

            if pcr != VLC_TICK_INVALID {
                backend.downstream_set_pcr(pcr);
            }
        }

        Ok(())
    }

    fn disable_pcr_forwarding_locked(&self, guard: &mut TranscodeSharedState) {
        guard.pcr_forwarding_enabled = false;
    }

    /// Handles `SetPCR` forwarding and synchronization.
    pub fn set_pcr<B: TranscodeBackend>(&self, backend: &mut B, pcr: VlcTick) {
        let mut to_send = None;

        if let Ok(mut guard) = self.shared.lock() {
            if !guard.pcr_forwarding_enabled {
                return;
            }
            if guard.transcoded_stream_nb == 0 {
                to_send = Some(pcr);
            } else {
                let has_pending = guard
                    .tracks
                    .values()
                    .any(|t| t.pcr_helper.as_ref().is_some_and(|h| h.has_pending_frames()));
                let status = guard
                    .pcr_sync
                    .as_mut()
                    .map(|s| s.signal_pcr(pcr, has_pending))
                    .unwrap_or(PcrSyncStatus::DropPcr);

                if status == PcrSyncStatus::ForwardPcr {
                    // Note: upstream `transcode.c` line 903 writes `if (sys->first_pcr_sent)`
                    // contrary to its block comment ("force the first PCR to `VLC_TICK_0`");
                    // `!guard.first_pcr_sent` implements the documented behavior.
                    if !guard.first_pcr_sent {
                        guard.first_pcr_sent = true;
                        to_send = Some(VLC_TICK_0);
                    } else if guard.pcr_sync_has_input {
                        to_send = Some(pcr);
                    }
                }
            }
        }

        if let Some(pcr_val) = to_send {
            backend.downstream_set_pcr(pcr_val);
        }
    }

    /// Flushes a track (`Flush`). Currently flushes video tracks.
    pub fn flush<B: TranscodeBackend>(&self, backend: &mut B, track_id: usize) {
        let is_video = self
            .shared
            .lock()
            .ok()
            .and_then(|g| g.tracks.get(&track_id).map(|t| t.b_transcode && t.cat() == EsCategory::Video))
            .unwrap_or(false);
        if is_video {
            backend.video_flush(track_id);
        }
    }

    /// Handles `Control` queries.
    pub fn control<B: TranscodeBackend>(
        &self,
        backend: &mut B,
        query: SoutStreamControlQuery,
    ) -> VlcResult<SoutStreamControlReply> {
        match query {
            SoutStreamControlQuery::SpuHighlight { track_id, highlight } => {
                let downstream_id = self
                    .shared
                    .lock()
                    .ok()
                    .and_then(|g| g.tracks.get(&track_id).and_then(|t| t.downstream_id));
                if let Some(ds_id) = downstream_id {
                    return backend.downstream_control(SoutStreamControlQuery::SpuHighlight {
                        track_id: ds_id,
                        highlight,
                    });
                }
                Err(VlcError::Generic("missing downstream id for SPU highlight".to_string()))
            }
            SoutStreamControlQuery::IsSynchronous => {
                backend.downstream_control(SoutStreamControlQuery::IsSynchronous)
            }
        }
    }

    /// Callback corresponding to `SendSpuToVideoCallback`.
    pub fn send_spu_to_video<B: TranscodeBackend>(&self, backend: &mut B, spu: Subpicture) {
        let video_id = self.shared.lock().ok().and_then(|g| g.id_video);
        if let Some(vid) = video_id {
            backend.video_push_spu(vid, spu);
        }
    }

    /// Callback corresponding to `GetVideoDimensions`.
    pub fn get_video_dimensions<B: TranscodeBackend>(&self, backend: &B) -> VlcResult<(u32, u32)> {
        let video_id = self
            .shared
            .lock()
            .ok()
            .and_then(|g| g.id_video)
            .ok_or_else(|| VlcError::Generic("no active video transcode track".to_string()))?;
        backend.video_get_output_dimensions(video_id)
    }

    /// Updates the measured audio drift on a track.
    pub fn set_track_drift(&self, track_id: usize, drift: VlcTick) {
        if let Ok(mut guard) = self.shared.lock() {
            if let Some(track) = guard.tracks.get_mut(&track_id) {
                track.drift = drift;
            }
        }
    }

    /// Callback corresponding to `GetMasterDrift`.
    pub fn get_master_drift(&self) -> VlcTick {
        let Ok(guard) = self.shared.lock() else {
            return 0;
        };
        guard
            .id_master_sync
            .and_then(|id| guard.tracks.get(&id))
            .map(|t| t.drift)
            .unwrap_or(0)
    }

    /// Callback corresponding to `ValidateDrift`.
    pub fn validate_drift(drift: VlcTick) -> VlcResult<()> {
        if drift > MASTER_SYNC_MAX_DRIFT || drift < -MASTER_SYNC_MAX_DRIFT {
            Err(VlcError::Generic(format!(
                "drift is too high ({drift}), resetting master sync"
            )))
        } else {
            Ok(())
        }
    }

    /// Closes the stream (`Close`), clearing all tracked state.
    pub fn close(&self) {
        if let Ok(mut guard) = self.shared.lock() {
            guard.tracks.clear();
            guard.id_master_sync = None;
            guard.id_video = None;
            guard.pcr_sync = None;
            guard.transcoded_stream_nb = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockBackend {
        next_downstream: usize,
        sent: Vec<(usize, VlcFrame)>,
        pcrs: Vec<VlcTick>,
        flushed: Vec<usize>,
        pushed_spus: Vec<(usize, Subpicture)>,
        synchronous: bool,
    }

    impl Default for MockBackend {
        fn default() -> Self {
            Self {
                next_downstream: 100,
                sent: Vec::new(),
                pcrs: Vec::new(),
                flushed: Vec::new(),
                pushed_spus: Vec::new(),
                synchronous: false,
            }
        }
    }

    impl TranscodeBackend for MockBackend {
        fn downstream_add(&mut self, _fmt: &EsFormat, _es_id: Option<&str>) -> VlcResult<usize> {
            let id = self.next_downstream;
            self.next_downstream += 1;
            Ok(id)
        }

        fn downstream_del(&mut self, _downstream_id: usize) {}

        fn downstream_send(&mut self, downstream_id: usize, frame: VlcFrame) -> VlcResult<()> {
            self.sent.push((downstream_id, frame));
            Ok(())
        }

        fn downstream_set_pcr(&mut self, pcr: VlcTick) {
            self.pcrs.push(pcr);
        }

        fn downstream_control(
            &mut self,
            query: SoutStreamControlQuery,
        ) -> VlcResult<SoutStreamControlReply> {
            match query {
                SoutStreamControlQuery::IsSynchronous => {
                    Ok(SoutStreamControlReply::IsSynchronous(self.synchronous))
                }
                SoutStreamControlQuery::SpuHighlight { .. } => {
                    Ok(SoutStreamControlReply::Handled)
                }
            }
        }

        fn audio_init(
            &mut self,
            _track_id: usize,
            fmt: &EsFormat,
            enc_cfg: &TranscodeEncoderConfig,
            _filters_cfg: &SoutFiltersConfig,
        ) -> VlcResult<EsFormat> {
            Ok(EsFormat::new(fmt.cat, enc_cfg.codec))
        }

        fn audio_process(
            &mut self,
            _track_id: usize,
            input: Option<VlcFrame>,
        ) -> VlcResult<Vec<VlcFrame>> {
            Ok(input.into_iter().collect())
        }

        fn audio_clean(&mut self, _track_id: usize) {}

        fn video_init(
            &mut self,
            _track_id: usize,
            fmt: &EsFormat,
            enc_cfg: &TranscodeEncoderConfig,
            _filters_cfg: &SoutFiltersConfig,
        ) -> VlcResult<EsFormat> {
            Ok(EsFormat::new(fmt.cat, enc_cfg.codec))
        }

        fn video_process(
            &mut self,
            _track_id: usize,
            input: Option<VlcFrame>,
        ) -> VlcResult<Vec<VlcFrame>> {
            Ok(input.into_iter().collect())
        }

        fn video_flush(&mut self, track_id: usize) {
            self.flushed.push(track_id);
        }

        fn video_clean(&mut self, _track_id: usize) {}

        fn video_get_output_dimensions(&self, _track_id: usize) -> VlcResult<(u32, u32)> {
            Ok((1920, 1080))
        }

        fn video_push_spu(&mut self, track_id: usize, spu: Subpicture) {
            self.pushed_spus.push((track_id, spu));
        }

        fn spu_init(
            &mut self,
            _track_id: usize,
            fmt: &EsFormat,
            enc_cfg: &TranscodeEncoderConfig,
            soverlay: bool,
        ) -> VlcResult<Option<EsFormat>> {
            if soverlay && enc_cfg.codec == VLC_CODEC_NONE {
                Ok(None)
            } else {
                Ok(Some(EsFormat::new(fmt.cat, enc_cfg.codec)))
            }
        }

        fn spu_process(
            &mut self,
            _track_id: usize,
            input: Option<VlcFrame>,
        ) -> VlcResult<Vec<VlcFrame>> {
            Ok(input.into_iter().collect())
        }

        fn spu_clean(&mut self, _track_id: usize) {}
    }

    #[test]
    fn encoder_config_scaling_and_mp3_channel_clamp() {
        let mut opts = TranscodeOptions::with_defaults();
        opts.set("aenc", VlcValue::String("twolame{quality=2}".to_string()));
        opts.set("acodec", VlcValue::String("mp3".to_string()));
        opts.set("ab", VlcValue::Int(192));
        opts.set("channels", VlcValue::Int(6));
        opts.set("vcodec", VlcValue::String("h264".to_string()));
        opts.set("vb", VlcValue::Int(2500));
        opts.set("fps", VlcValue::String("30000/1001".to_string()));
        opts.set("deinterlace", VlcValue::Bool(true));

        let stream = TranscodeStream::open(&opts).expect("open succeeds");
        assert_eq!(stream.aenc_cfg.name.as_deref(), Some("twolame"));
        assert_eq!(stream.aenc_cfg.config_chain.len(), 1);
        assert_eq!(stream.aenc_cfg.codec, VLC_CODEC_MP3);
        let audio = stream.aenc_cfg.audio().unwrap();
        assert_eq!(audio.bitrate, 192_000);
        assert_eq!(audio.channels, 2);
        assert_eq!(stream.warnings.len(), 1);

        let video = stream.venc_cfg.video().unwrap();
        assert_eq!(video.bitrate, 2_500_000);
        assert_eq!(video.fps, VlcRational::new(30000, 1001));
        assert!(stream.b_master_sync);
        assert_eq!(stream.vfilters_cfg.video.deinterlace.as_deref(), Some("deinterlace"));
        assert_eq!(stream.senc_cfg.spu().unwrap().width, DEFAULT_SPU_WIDTH);
    }

    #[test]
    fn stream_lifecycle_pcr_forwarding_and_sync_drift() {
        let mut opts = TranscodeOptions::with_defaults();
        opts.set("acodec", VlcValue::String("aac".to_string()));
        opts.set("vcodec", VlcValue::String("h264".to_string()));
        opts.set("fps", VlcValue::String("25".to_string()));

        let stream = TranscodeStream::open(&opts).unwrap();
        let mut backend = MockBackend {
            synchronous: true,
            ..Default::default()
        };

        let mut a_fmt = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"s16l"));
        a_fmt.language = Some("eng".to_string());
        let a_id = stream.add(&mut backend, &a_fmt, Some("a0")).unwrap();

        let v_fmt = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"I420"));
        let v_id = stream.add(&mut backend, &v_fmt, Some("v0")).unwrap();

        // First PCR forces VLC_TICK_0; second is dropped until input arrives.
        stream.set_pcr(&mut backend, vlc_tick_from_ms(500));
        stream.set_pcr(&mut backend, vlc_tick_from_ms(600));
        assert_eq!(backend.pcrs, vec![VLC_TICK_0]);

        let mut frame = VlcFrame::new(vec![1, 2, 3, 4]);
        frame.pts = vlc_tick_from_ms(700);
        frame.dts = vlc_tick_from_ms(700);
        stream.send(&mut backend, v_id, Some(frame)).unwrap();
        assert_eq!(backend.sent.len(), 1);

        // Master drift tracking & validation
        stream.set_track_drift(a_id, vlc_tick_from_ms(40));
        assert_eq!(stream.get_master_drift(), vlc_tick_from_ms(40));
        assert!(TranscodeStream::validate_drift(vlc_tick_from_ms(40)).is_ok());
        assert!(TranscodeStream::validate_drift(vlc_tick_from_ms(150)).is_err());

        // Control, flush, SPU callback, dimensions
        assert_eq!(
            stream.control(&mut backend, SoutStreamControlQuery::IsSynchronous).unwrap(),
            SoutStreamControlReply::IsSynchronous(true)
        );
        stream.flush(&mut backend, v_id);
        assert_eq!(backend.flushed, vec![v_id]);
        assert_eq!(stream.get_video_dimensions(&backend).unwrap(), (1920, 1080));

        stream.send_spu_to_video(&mut backend, Subpicture { pts: 100, payload: vec![9] });
        assert_eq!(backend.pushed_spus.len(), 1);

        stream.del(&mut backend, a_id);
        stream.del(&mut backend, v_id);
        stream.close();
    }

    #[test]
    fn parse_chain_and_urational_edge_cases() {
        let (name, chain, rest) =
            parse_config_chain("x264{preset=\"veryfast\",crf=20,fast-pskip}:dummy");
        assert_eq!(name.as_deref(), Some("x264"));
        assert_eq!(
            chain,
            vec![
                ConfigChainItem { name: "preset".into(), value: Some("veryfast".into()) },
                ConfigChainItem { name: "crf".into(), value: Some("20".into()) },
                ConfigChainItem { name: "fast-pskip".into(), value: None },
            ]
        );
        assert_eq!(rest.as_deref(), Some("dummy"));

        assert_eq!(parse_urational("29.97"), Some(VlcRational::new(2997, 100)));
        assert_eq!(parse_urational("60000/2002"), Some(VlcRational::new(30000, 1001)));
        assert_eq!(parse_urational("30/0"), None);
    }
}
