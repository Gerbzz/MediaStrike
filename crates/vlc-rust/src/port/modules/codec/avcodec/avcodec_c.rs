//! Pure-Rust port of `videolan/vlc` `modules/codec/avcodec/avcodec.c`.
//!
//! Upstream file: `modules/codec/avcodec/avcodec.c`
//! Copyright (C) 1999-2008 VLC authors and VideoLAN
//! Authors: Laurent Aimar <fenrir@via.ecp.fr>, Gildas Bazin <gbazin@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`), or (where applicable) GNU General Public License
//! v2.0 or later (`GPL-2.0-or-later`).
//!
//! This module implements the FFmpeg/libavcodec plugin descriptor tables,
//! decoder/encoder option specifications, hardware-capable decoder discovery,
//! `AVCodecContext` allocation (`ffmpeg_alloc_context`), and codec opening with
//! `AVDictionary` option parsing (`ffmpeg_open_codec`).

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use crate::prelude::*;

/// Short name of the VLC avcodec module.
pub const MODULE_SHORTNAME: &str = "FFmpeg";

/// Subcategory constant matching VLC's `SUBCAT_INPUT_VCODEC`.
pub const SUBCAT_INPUT_VCODEC: u32 = 301;

/// Prefix for all sout avcodec encoder options (`ENC_CFG_PREFIX`).
pub const ENC_CFG_PREFIX: &str = "sout-avcodec-";

/// Default `LIBAVCODEC_IDENT` string reported when initializing contexts.
pub const DEFAULT_LIBAVCODEC_IDENT: &str = "Lavc60.31.102-rust";

/// Long module description (`MODULE_DESCRIPTION`).
pub const MODULE_DESCRIPTION: &str =
    "Various audio and video decoders/encoders delivered by the FFmpeg library. \
     This includes (MS)MPEG4, DivX, SV1,H261, H263, H264, WMV, WMA, AAC, AMR, DV, \
     MJPEG and other codecs";

/// Frame skip integer values (`frame_skip_list`).
pub const FRAME_SKIP_LIST: &[i64] = &[-1, 0, 1, 2, 3, 4];

/// Frame skip human-readable labels (`frame_skip_list_text`).
pub const FRAME_SKIP_LIST_TEXT: &[&str] =
    &["None", "Default", "Non-ref", "Bidir", "Non-key", "All"];

/// IDCT skip integer values (`idct_skip_list`).
pub const IDCT_SKIP_LIST: &[i64] = &[-1, 0, 1, 2, 3, 4];

/// IDCT skip human-readable labels (`idct_skip_list_text`).
pub const IDCT_SKIP_LIST_TEXT: &[&str] =
    &["None", "Default", "Non-ref", "Bidir", "Non-key", "All"];

/// Loop filter skip integer values (`nloopf_list`).
pub const NLOOPF_LIST: &[i64] = &[0, 1, 2, 3, 4];

/// Loop filter skip human-readable labels (`nloopf_list_text`).
pub const NLOOPF_LIST_TEXT: &[&str] = &["None", "Non-ref", "Bidir", "Non-key", "All"];

/// Encoder HQ mode string values (`enc_hq_list`).
pub const ENC_HQ_LIST: &[&str] = &["rd", "bits", "simple"];

/// Encoder HQ mode labels (`enc_hq_list_text`).
pub const ENC_HQ_LIST_TEXT: &[&str] = &["rd", "bits", "simple"];

/// Paired integer choice list for `avcodec-skip-frame`.
pub const FRAME_SKIP_CHOICES: &[(i64, &str)] = &[
    (-1, "None"),
    (0, "Default"),
    (1, "Non-ref"),
    (2, "Bidir"),
    (3, "Non-key"),
    (4, "All"),
];

/// Paired integer choice list for `avcodec-skip-idct`.
pub const IDCT_SKIP_CHOICES: &[(i64, &str)] = &[
    (-1, "None"),
    (0, "Default"),
    (1, "Non-ref"),
    (2, "Bidir"),
    (3, "Non-key"),
    (4, "All"),
];

/// Paired integer choice list for `avcodec-skiploopfilter`.
pub const NLOOPF_CHOICES: &[(i64, &str)] = &[
    (0, "None"),
    (1, "Non-ref"),
    (2, "Bidir"),
    (3, "Non-key"),
    (4, "All"),
];

/// Paired string choice list for `sout-avcodec-hq`.
pub const ENC_HQ_CHOICES: &[(&str, &str)] =
    &[("rd", "rd"), ("bits", "bits"), ("simple", "simple")];

/// Callback identifiers registered in the VLC module descriptor.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AvcodecCallback {
    InitVideoDec,
    InitVideoHwDec,
    EndVideoDec,
    InitAudioDec,
    EndAudioDec,
    InitSubtitleDec,
    EndSubtitleDec,
    InitVideoEnc,
    AvformatMerge,
    AvioModule,
    AvparserModule,
    SwresamplerModule,
}

/// Submodule registration entry from `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AvcodecSubmodule {
    pub shortcut: Option<&'static str>,
    pub capability: &'static str,
    pub score: i32,
    pub section: Option<&'static str>,
    pub description: &'static str,
    pub open_cb: AvcodecCallback,
    pub close_cb: Option<AvcodecCallback>,
}

/// Validated value constraints attached to an option descriptor.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum OptionConstraint {
    IntList(&'static [(i64, &'static str)]),
    StringList(&'static [(&'static str, &'static str)]),
    IntRange { min: i64, max: i64 },
}

/// Kind and default value (or deprecation metadata) of a module option.
#[derive(Debug, Clone, PartialEq)]
pub enum AvcodecOptionKind {
    Bool { default: bool },
    Integer { default: i64 },
    Float { default: f64 },
    String { default: Option<&'static str> },
    ObsoleteInteger { removed_since: &'static str },
    ObsoleteBool { removed_since: &'static str },
    ObsoleteString { removed_since: &'static str },
}

/// Declarative specification of a single VLC `add_*` module configuration option.
#[derive(Debug, Clone, PartialEq)]
pub struct AvcodecOptionSpec {
    pub name: &'static str,
    pub kind: AvcodecOptionKind,
    pub text: Option<&'static str>,
    pub longtext: Option<&'static str>,
    pub safe: bool,
    pub constraint: Option<OptionConstraint>,
}

/// Complete module descriptor equivalent to the `vlc_module_begin()` block in `avcodec.c`.
#[derive(Debug, Clone, PartialEq)]
pub struct AvcodecModuleDescriptor {
    pub shortname: &'static str,
    pub subcategory: u32,
    pub description: &'static str,
    pub help: &'static str,
    pub submodules: Vec<AvcodecSubmodule>,
    pub decoder_options: Vec<AvcodecOptionSpec>,
    pub encoder_options: Vec<AvcodecOptionSpec>,
}

/// Returns the complete module descriptor mirroring `avcodec.c`.
pub fn avcodec_module_descriptor() -> AvcodecModuleDescriptor {
    let submodules = vec![
        AvcodecSubmodule {
            shortcut: Some("ffmpeg"),
            capability: "video decoder",
            score: 70,
            section: Some("Decoding"),
            description: "FFmpeg audio/video decoder",
            open_cb: AvcodecCallback::InitVideoDec,
            close_cb: Some(AvcodecCallback::EndVideoDec),
        },
        AvcodecSubmodule {
            shortcut: Some("ffmpeghw"),
            capability: "video decoder",
            score: 10001,
            section: None,
            description: "FFmpeg audio/video decoder",
            open_cb: AvcodecCallback::InitVideoHwDec,
            close_cb: Some(AvcodecCallback::EndVideoDec),
        },
        AvcodecSubmodule {
            shortcut: Some("ffmpeg"),
            capability: "audio decoder",
            score: 70,
            section: None,
            description: "FFmpeg audio/video decoder",
            open_cb: AvcodecCallback::InitAudioDec,
            close_cb: Some(AvcodecCallback::EndAudioDec),
        },
        AvcodecSubmodule {
            shortcut: Some("ffmpeg"),
            capability: "spu decoder",
            score: 70,
            section: None,
            description: "FFmpeg audio/video decoder",
            open_cb: AvcodecCallback::InitSubtitleDec,
            close_cb: Some(AvcodecCallback::EndSubtitleDec),
        },
        // ENABLE_SOUT encoder submodules
        AvcodecSubmodule {
            shortcut: Some("ffmpeg"),
            capability: "video encoder",
            score: 100,
            section: Some("Encoding"),
            description: "FFmpeg video encoder",
            open_cb: AvcodecCallback::InitVideoEnc,
            close_cb: None,
        },
        AvcodecSubmodule {
            shortcut: None,
            capability: "image encoder",
            score: 100,
            section: None,
            description: "FFmpeg video encoder",
            open_cb: AvcodecCallback::InitVideoEnc,
            close_cb: None,
        },
        AvcodecSubmodule {
            shortcut: Some("ffmpeg"),
            capability: "audio encoder",
            score: 100,
            section: Some("Encoding"),
            description: "FFmpeg audio encoder",
            open_cb: AvcodecCallback::InitVideoEnc,
            close_cb: None,
        },
    ];

    let decoder_options = vec![
        AvcodecOptionSpec {
            name: "avcodec-dr",
            kind: AvcodecOptionKind::Bool { default: true },
            text: Some("Direct rendering"),
            longtext: None,
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "avcodec-corrupted",
            kind: AvcodecOptionKind::Bool { default: true },
            text: Some("Show corrupted frames"),
            longtext: Some("Prefer visual artifacts instead of missing frames"),
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "avcodec-error-resilience",
            kind: AvcodecOptionKind::ObsoleteInteger {
                removed_since: "4.0.0",
            },
            text: None,
            longtext: None,
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "avcodec-workaround-bugs",
            kind: AvcodecOptionKind::ObsoleteInteger {
                removed_since: "4.0.0",
            },
            text: None,
            longtext: None,
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "avcodec-hurry-up",
            kind: AvcodecOptionKind::Bool { default: true },
            text: Some("Hurry up"),
            longtext: Some(
                "The decoder can partially decode or skip frame(s) when there is not enough time. \
                 It's useful with low CPU power but it can produce distorted pictures.",
            ),
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "avcodec-skip-frame",
            kind: AvcodecOptionKind::Integer { default: 0 },
            text: Some("Skip frame (default=0)"),
            longtext: Some(
                "Force skipping of frames to speed up decoding \
                 (-1=None, 0=Default, 1=B-frames, 2=P-frames, 3=B+P frames, 4=all frames).",
            ),
            safe: false,
            constraint: Some(OptionConstraint::IntList(FRAME_SKIP_CHOICES)),
        },
        AvcodecOptionSpec {
            name: "avcodec-skip-idct",
            kind: AvcodecOptionKind::Integer { default: 0 },
            text: Some("Skip idct (default=0)"),
            longtext: Some("Force skipping of idct to speed up decoding for frame types."),
            safe: false,
            constraint: Some(OptionConstraint::IntList(IDCT_SKIP_CHOICES)),
        },
        AvcodecOptionSpec {
            name: "avcodec-vismv",
            kind: AvcodecOptionKind::ObsoleteInteger {
                removed_since: "3.0.0",
            },
            text: None,
            longtext: None,
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "avcodec-fast",
            kind: AvcodecOptionKind::ObsoleteBool {
                removed_since: "4.0.0",
            },
            text: None,
            longtext: None,
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "avcodec-skiploopfilter",
            kind: AvcodecOptionKind::Integer { default: 0 },
            text: Some("Skip the loop filter for H.264 decoding"),
            longtext: Some(
                "Skipping the loop filter (aka deblocking) usually has a detrimental effect on quality. \
                 However it provides a big speedup for high definition streams.",
            ),
            safe: true,
            constraint: Some(OptionConstraint::IntList(NLOOPF_CHOICES)),
        },
        AvcodecOptionSpec {
            name: "avcodec-debug",
            kind: AvcodecOptionKind::Integer { default: 0 },
            text: Some("Debug mask"),
            longtext: None,
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "avcodec-codec",
            kind: AvcodecOptionKind::String { default: None },
            text: Some("Codec name"),
            longtext: Some("Internal libavcodec codec name"),
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "avcodec-hw",
            kind: AvcodecOptionKind::ObsoleteString {
                removed_since: "4.0.0",
            },
            text: None,
            longtext: None,
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "avcodec-threads",
            kind: AvcodecOptionKind::Integer { default: 0 },
            text: Some("Threads"),
            longtext: Some("Number of threads used for decoding, 0 meaning auto"),
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "avcodec-options",
            kind: AvcodecOptionKind::String { default: None },
            text: Some("Advanced options"),
            longtext: Some("Advanced options, in the form {opt=val,opt2=val2}."),
            safe: false,
            constraint: None,
        },
    ];

    let encoder_options = vec![
        AvcodecOptionSpec {
            name: "sout-avcodec-codec",
            kind: AvcodecOptionKind::String { default: None },
            text: Some("Codec name"),
            longtext: Some("Internal libavcodec codec name"),
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "sout-avcodec-hq",
            kind: AvcodecOptionKind::String {
                default: Some("rd"),
            },
            text: Some("Quality level"),
            longtext: Some(
                "Quality level for the encoding of motions vectors \
                 (this can slow down the encoding very much).",
            ),
            safe: false,
            constraint: Some(OptionConstraint::StringList(ENC_HQ_CHOICES)),
        },
        AvcodecOptionSpec {
            name: "sout-avcodec-keyint",
            kind: AvcodecOptionKind::Integer { default: 0 },
            text: Some("Ratio of key frames"),
            longtext: Some("Number of frames that will be coded for one key frame."),
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "sout-avcodec-bframes",
            kind: AvcodecOptionKind::Integer { default: 0 },
            text: Some("Ratio of B frames"),
            longtext: Some("Number of B frames that will be coded between two reference frames."),
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "sout-avcodec-hurry-up",
            kind: AvcodecOptionKind::Bool { default: false },
            text: Some("Hurry up"),
            longtext: Some(
                "The encoder can make on-the-fly quality tradeoffs if your CPU can't keep up with \
                 the encoding rate. It will disable trellis quantization, then the rate distortion \
                 of motion vectors (hq), and raise the noise reduction threshold to ease the encoder's task.",
            ),
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "sout-avcodec-interlace",
            kind: AvcodecOptionKind::Bool { default: false },
            text: Some("Interlaced encoding"),
            longtext: Some("Enable dedicated algorithms for interlaced frames."),
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "sout-avcodec-interlace-me",
            kind: AvcodecOptionKind::Bool { default: true },
            text: Some("Interlaced motion estimation"),
            longtext: Some("Enable interlaced motion estimation algorithms. This requires more CPU."),
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "sout-avcodec-vt",
            kind: AvcodecOptionKind::Integer { default: 0 },
            text: Some("Video bitrate tolerance"),
            longtext: Some("Video bitrate tolerance in kbit/s."),
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "sout-avcodec-pre-me",
            kind: AvcodecOptionKind::Bool { default: false },
            text: Some("Pre-motion estimation"),
            longtext: None,
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "sout-avcodec-rc-buffer-size",
            kind: AvcodecOptionKind::Integer { default: 0 },
            text: Some("Rate control buffer size"),
            longtext: Some(
                "Rate control buffer size (in kbytes). A bigger buffer will allow for better \
                 rate control, but will cause a delay in the stream.",
            ),
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "sout-avcodec-rc-buffer-aggressivity",
            kind: AvcodecOptionKind::Float { default: 1.0 },
            text: Some("Rate control buffer aggressiveness"),
            longtext: None,
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "sout-avcodec-i-quant-factor",
            kind: AvcodecOptionKind::Float { default: 0.0 },
            text: Some("I quantization factor"),
            longtext: Some(
                "Quantization factor of I frames, compared with P frames \
                 (for instance 1.0 => same qscale for I and P frames).",
            ),
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "sout-avcodec-noise-reduction",
            kind: AvcodecOptionKind::Integer { default: 0 },
            text: Some("Noise reduction"),
            longtext: Some(
                "Enable a simple noise reduction algorithm to lower the encoding length \
                 and bitrate, at the expense of lower quality frames.",
            ),
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "sout-avcodec-mpeg4-matrix",
            kind: AvcodecOptionKind::Bool { default: false },
            text: Some("MPEG4 quantization matrix"),
            longtext: Some(
                "Use the MPEG4 quantization matrix for MPEG2 encoding. This generally yields a \
                 better looking picture, while still retaining the compatibility with standard MPEG2 decoders.",
            ),
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "sout-avcodec-qmin",
            kind: AvcodecOptionKind::Integer { default: 0 },
            text: Some("Minimum video quantizer scale"),
            longtext: None,
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "sout-avcodec-qmax",
            kind: AvcodecOptionKind::Integer { default: 0 },
            text: Some("Maximum video quantizer scale"),
            longtext: None,
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "sout-avcodec-trellis",
            kind: AvcodecOptionKind::Bool { default: false },
            text: Some("Trellis quantization"),
            longtext: Some("Enable trellis quantization (rate distortion for block coefficients)."),
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "sout-avcodec-qscale",
            kind: AvcodecOptionKind::Float { default: 3.0 },
            text: Some("Fixed quantizer scale"),
            longtext: Some("A fixed video quantizer scale for VBR encoding (accepted values: 0.01 to 255.0)."),
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "sout-avcodec-strict",
            kind: AvcodecOptionKind::Integer { default: 0 },
            text: Some("Strict standard compliance"),
            longtext: Some("Force a strict standard compliance when encoding (accepted values: -2 to 2)."),
            safe: false,
            constraint: Some(OptionConstraint::IntRange { min: -2, max: 2 }),
        },
        AvcodecOptionSpec {
            name: "sout-avcodec-lumi-masking",
            kind: AvcodecOptionKind::Float { default: 0.0 },
            text: Some("Luminance masking"),
            longtext: Some("Raise the quantizer for very bright macroblocks (default: 0.0)."),
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "sout-avcodec-dark-masking",
            kind: AvcodecOptionKind::Float { default: 0.0 },
            text: Some("Darkness masking"),
            longtext: Some("Raise the quantizer for very dark macroblocks (default: 0.0)."),
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "sout-avcodec-p-masking",
            kind: AvcodecOptionKind::Float { default: 0.0 },
            text: Some("Motion masking"),
            longtext: Some("Raise the quantizer for macroblocks with a high temporal complexity (default: 0.0)."),
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "sout-avcodec-border-masking",
            kind: AvcodecOptionKind::Float { default: 0.0 },
            text: Some("Border masking"),
            longtext: Some("Raise the quantizer for macroblocks at the border of the frame (default: 0.0)."),
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "sout-avcodec-luma-elim-threshold",
            kind: AvcodecOptionKind::Integer { default: 0 },
            text: Some("Luminance elimination"),
            longtext: Some(
                "Eliminates luminance blocks when the PSNR isn't much changed (default: 0.0). \
                 The H264 specification recommends -4.",
            ),
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "sout-avcodec-chroma-elim-threshold",
            kind: AvcodecOptionKind::Integer { default: 0 },
            text: Some("Chrominance elimination"),
            longtext: Some(
                "Eliminates chrominance blocks when the PSNR isn't much changed (default: 0.0). \
                 The H264 specification recommends 7.",
            ),
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "sout-avcodec-aac-profile",
            kind: AvcodecOptionKind::String {
                default: Some("low"),
            },
            text: Some("Specify AAC audio profile to use"),
            longtext: Some(
                "Specify the AAC audio profile to use for encoding the audio bitstream. \
                 It takes the following options: main, low, ssr (not supported),ltp, hev1, hev2 (default: low). \
                 hev1 and hev2 are currently supported only with libfdk-aac enabled libavcodec",
            ),
            safe: false,
            constraint: None,
        },
        AvcodecOptionSpec {
            name: "sout-avcodec-options",
            kind: AvcodecOptionKind::String { default: None },
            text: Some("Advanced options"),
            longtext: Some("Advanced options, in the form {opt=val,opt2=val2}."),
            safe: false,
            constraint: None,
        },
    ];

    AvcodecModuleDescriptor {
        shortname: MODULE_SHORTNAME,
        subcategory: SUBCAT_INPUT_VCODEC,
        description: "FFmpeg audio/video decoder",
        help: MODULE_DESCRIPTION,
        submodules,
        decoder_options,
        encoder_options,
    }
}

/// Validates a `VlcValue` against an `AvcodecOptionSpec`'s constraint and type.
pub fn validate_option_value(spec: &AvcodecOptionSpec, val: &VlcValue) -> VlcResult<()> {
    match (&spec.kind, val) {
        (AvcodecOptionKind::ObsoleteInteger { removed_since }, _)
        | (AvcodecOptionKind::ObsoleteBool { removed_since }, _)
        | (AvcodecOptionKind::ObsoleteString { removed_since }, _) => Err(VlcError::Unsupported(
            format!("option '{}' was removed since {}", spec.name, removed_since),
        )),
        (AvcodecOptionKind::Bool { .. }, VlcValue::Bool(_)) => Ok(()),
        (AvcodecOptionKind::Integer { .. }, VlcValue::Int(v)) => {
            if let Some(constraint) = &spec.constraint {
                match constraint {
                    OptionConstraint::IntList(list) => {
                        if !list.iter().any(|(allowed, _)| allowed == v) {
                            return Err(VlcError::InvalidArg(format!(
                                "option '{}' value {} not in allowed list",
                                spec.name, v
                            )));
                        }
                    }
                    OptionConstraint::IntRange { min, max } => {
                        if v < min || v > max {
                            return Err(VlcError::InvalidArg(format!(
                                "option '{}' value {} outside [{}, {}]",
                                spec.name, v, min, max
                            )));
                        }
                    }
                    OptionConstraint::StringList(_) => {}
                }
            }
            Ok(())
        }
        (AvcodecOptionKind::Float { .. }, VlcValue::Float(_)) => Ok(()),
        (AvcodecOptionKind::String { .. }, VlcValue::String(s)) => {
            if let Some(OptionConstraint::StringList(list)) = &spec.constraint
                && !list.iter().any(|(allowed, _)| *allowed == s.as_str())
            {
                return Err(VlcError::InvalidArg(format!(
                    "option '{}' value '{}' not in allowed list",
                    spec.name, s
                )));
            }
            Ok(())
        }
        _ => Err(VlcError::BadVar),
    }
}

/// Subset of `enum AVCodecID` relevant to VLC's avcodec bridge.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AvCodecId {
    None,
    RawVideo,
    Mpeg2Video,
    Mpeg4,
    H263,
    H264,
    Hevc,
    Vp8,
    Vp9,
    Av1,
    Mjpeg,
    Wmv3,
    Vc1,
    DvVideo,
    Aac,
    Mp3,
    Ac3,
    Eac3,
    Flac,
    Opus,
    Vorbis,
    WmaV2,
    AmrNb,
    DvbSubtitle,
    DvdSubtitle,
    Ass,
    Custom(u32),
}

impl AvCodecId {
    pub const fn is_raw_video(self) -> bool {
        matches!(self, Self::RawVideo)
    }
}

/// Hardware acceleration descriptor returned by `avcodec_get_hw_config`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AvHwConfig {
    pub device_type: &'static str,
    pub pix_fmt: VlcFourcc,
}

/// Pure-Rust representation of `AVCodec`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AvCodec {
    pub id: AvCodecId,
    pub name: String,
    pub long_name: String,
    pub category: EsCategory,
    pub is_decoder: bool,
    pub is_encoder: bool,
    pub hw_configs: Vec<AvHwConfig>,
    /// Recognized `AVOption` names accepted during `avcodec_open2`.
    pub supported_options: Vec<String>,
}

impl AvCodec {
    pub fn decoder(id: AvCodecId, name: impl Into<String>, category: EsCategory) -> Self {
        let name = name.into();
        Self {
            id,
            long_name: name.clone(),
            name,
            category,
            is_decoder: true,
            is_encoder: false,
            hw_configs: Vec::new(),
            supported_options: Vec::new(),
        }
    }

    pub fn with_hw_config(mut self, device_type: &'static str, pix_fmt: VlcFourcc) -> Self {
        self.hw_configs.push(AvHwConfig {
            device_type,
            pix_fmt,
        });
        self
    }

    pub fn with_supported_options<I, S>(mut self, opts: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.supported_options = opts.into_iter().map(Into::into).collect();
        self
    }
}

/// Ordered key-value option map mirroring FFmpeg's `AVDictionary`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AvDictionary {
    entries: Vec<(String, String)>,
}

impl AvDictionary {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets or replaces `key` with `value` (like `av_dict_set(..., 0)`).
    pub fn set(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key = key.into();
        let value = value.into();
        if let Some((_, existing)) = self.entries.iter_mut().find(|(k, _)| k == &key) {
            *existing = value;
        } else {
            self.entries.push((key, value));
        }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    pub fn remove(&mut self, key: &str) -> Option<String> {
        if let Some(pos) = self.entries.iter().position(|(k, _)| k == key) {
            Some(self.entries.remove(pos).1)
        } else {
            None
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

/// Parses VLC `{opt=val,opt2=val2}` option chains into an `AvDictionary`
/// (equivalent to `vlc_av_get_options` in `avcommon.h`).
pub fn vlc_av_get_options(opts: &str) -> AvDictionary {
    let mut dict = AvDictionary::new();
    let trimmed = opts.trim();
    if trimmed.is_empty() {
        return dict;
    }

    let inner = if trimmed.starts_with('{') && trimmed.ends_with('}') && trimmed.len() >= 2 {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    };

    // Split on top-level commas while respecting single/double quotes and backslash escapes.
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;

    for ch in inner.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            } else {
                current.push(ch);
            }
            continue;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            ',' => {
                tokens.push(std::mem::take(&mut current));
            }
            _ => current.push(ch),
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }

    for token in tokens {
        let item = token.trim();
        if item.is_empty() {
            continue;
        }
        if let Some((k, v)) = item.split_once('=') {
            let key = k.trim();
            if !key.is_empty() {
                dict.set(key, v.trim());
            }
        } else {
            dict.set(item, "");
        }
    }

    dict
}

/// FFmpeg log verbosity level set by `vlc_init_avutil` / `vlc_init_avcodec`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum AvLogLevel {
    Quiet,
    Error,
    Warning,
    Info,
    Verbose,
    Debug,
}

/// Message severity emitted by `msg_Dbg` / `msg_Err` on a VLC object.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcLogLevel {
    Err,
    Warn,
    Info,
    Dbg,
}

/// Recorded log message on a `Decoder` object.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLogEntry {
    pub level: VlcLogLevel,
    pub message: String,
}

/// Input elementary stream format metadata (`es_format_t` subset).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DecoderInputFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
}

impl DecoderInputFormat {
    pub const fn new(category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            category,
            codec,
            original_fourcc: codec,
        }
    }
}

/// Pure-Rust representation of `decoder_t` used by `ffmpeg_AllocContext` and `ffmpeg_OpenCodec`.
#[derive(Debug, Clone)]
pub struct Decoder {
    pub id: u64,
    pub fmt_in: DecoderInputFormat,
    pub vars: HashMap<String, VlcValue>,
    pub logs: Vec<VlcLogEntry>,
    pub av_log_level: AvLogLevel,
}

impl Decoder {
    pub fn new(id: u64, fmt_in: DecoderInputFormat) -> Self {
        Self {
            id,
            fmt_in,
            vars: HashMap::new(),
            logs: Vec::new(),
            av_log_level: AvLogLevel::Quiet,
        }
    }

    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    pub fn var_inherit_string(&self, name: &str) -> Option<String> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) if !s.is_empty() => Some(s.clone()),
            _ => None,
        }
    }

    pub fn var_inherit_integer(&self, name: &str) -> i64 {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) => *v,
            Some(VlcValue::Bool(b)) => i64::from(*b),
            _ => 0,
        }
    }

    pub fn msg_dbg(&mut self, msg: impl Into<String>) {
        self.logs.push(VlcLogEntry {
            level: VlcLogLevel::Dbg,
            message: msg.into(),
        });
    }

    pub fn msg_err(&mut self, msg: impl Into<String>) {
        self.logs.push(VlcLogEntry {
            level: VlcLogLevel::Err,
            message: msg.into(),
        });
    }
}

/// Pure-Rust representation of `AVCodecContext`.
#[derive(Debug, Clone, PartialEq)]
pub struct AvCodecContext {
    pub codec_id: AvCodecId,
    pub codec_name: String,
    pub debug: i64,
    pub opaque_decoder_id: u64,
    pub opened: bool,
    pub applied_options: AvDictionary,
}

/// Global serialization lock matching `vlc_avcodec_lock()` / `vlc_avcodec_unlock()`.
static AVCODEC_GLOBAL_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

fn avcodec_global_mutex() -> &'static Mutex<()> {
    AVCODEC_GLOBAL_LOCK.get_or_init(|| Mutex::new(()))
}

/// Acquires the global avcodec initialization/open mutex and runs `f`.
pub fn with_avcodec_lock<R>(f: impl FnOnce() -> R) -> R {
    let _guard = avcodec_global_mutex()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    f()
}

/// Initializes libavutil logging and CPU flags under `vlc_avcodec_lock`
/// (equivalent to `vlc_init_avcodec` in `avcommon.h`).
pub fn vlc_init_avcodec(dec: &mut Decoder, cpu_flags: u32) {
    with_avcodec_lock(|| {
        let verbose = dec.var_inherit_integer("verbose");
        let level = if verbose < 0 {
            AvLogLevel::Quiet
        } else {
            match verbose {
                0 => AvLogLevel::Error,
                1 => AvLogLevel::Warning,
                2 => AvLogLevel::Info,
                3 => AvLogLevel::Verbose,
                _ => AvLogLevel::Debug,
            }
        };
        dec.av_log_level = level;
        dec.msg_dbg(format!("CPU flags: 0x{:08x}", cpu_flags));
    });
}

/// Backend interface abstracting `libavcodec` codec lookup and opening.
pub trait AvCodecBackend {
    fn libavcodec_ident(&self) -> &str {
        DEFAULT_LIBAVCODEC_IDENT
    }

    fn cpu_flags(&self) -> u32 {
        0
    }

    /// Maps a VLC `es_format_t` to `(AVCodecID, codec_name)` (`GetFfmpegCodec`).
    fn get_ffmpeg_codec(&self, fmt_in: &DecoderInputFormat) -> Option<(AvCodecId, &'static str)>;

    /// Iterates all registered `AVCodec` descriptors (`av_codec_iterate`).
    fn codecs(&self) -> &[AvCodec];

    /// Looks up a decoder by explicit FFmpeg codec name (`avcodec_find_decoder_by_name`).
    fn find_decoder_by_name(&self, name: &str) -> Option<&AvCodec> {
        self.codecs()
            .iter()
            .find(|c| c.is_decoder && c.name == name)
    }

    /// Looks up the default decoder for `codec_id` (`avcodec_find_decoder`).
    fn find_decoder(&self, codec_id: AvCodecId) -> Option<&AvCodec> {
        self.codecs()
            .iter()
            .find(|c| c.is_decoder && c.id == codec_id)
    }

    /// Returns hardware configuration at `index` (`avcodec_get_hw_config`).
    fn get_hw_config<'a>(&self, codec: &'a AvCodec, index: usize) -> Option<&'a AvHwConfig> {
        codec.hw_configs.get(index)
    }

    /// Opens the codec on `ctx` consuming recognized entries from `options` (`avcodec_open2`).
    /// Any unrecognized entries must remain in `options` so `ffmpeg_open_codec` can report them.
    fn open_codec(
        &self,
        ctx: &mut AvCodecContext,
        codec: &AvCodec,
        options: &mut AvDictionary,
    ) -> Result<(), i32>;
}

/// In-memory pure-Rust `AvCodecBackend` with standard FourCC -> `AvCodecId` mappings.
#[derive(Debug, Clone, Default)]
pub struct InMemoryAvCodecBackend {
    pub codecs: Vec<AvCodec>,
    pub fail_open_for: Vec<String>,
    pub cpu_flags_val: u32,
}

impl InMemoryAvCodecBackend {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, codec: AvCodec) {
        self.codecs.push(codec);
    }

    /// Default FourCC mapping matching common VLC `fourcc.c` -> FFmpeg codecs.
    pub fn standard_fourcc_to_codec(fmt_in: &DecoderInputFormat) -> Option<(AvCodecId, &'static str)> {
        let bytes = fmt_in.codec.to_bytes();
        match &bytes {
            b"RV16" | b"RV24" | b"RV32" | b"I420" | b"YV12" | b"NV12" => {
                Some((AvCodecId::RawVideo, "Raw video"))
            }
            b"mp4v" | b"MP4V" | b"DIVX" | b"DX50" | b"XVID" => {
                Some((AvCodecId::Mpeg4, "MPEG-4 Video"))
            }
            b"mpgv" | b"mp2v" => Some((AvCodecId::Mpeg2Video, "MPEG-1/2 Video")),
            b"h263" | b"H263" => Some((AvCodecId::H263, "H.263")),
            b"h264" | b"H264" | b"avc1" => Some((AvCodecId::H264, "H264 - MPEG-4 AVC")),
            b"hevc" | b"HEVC" | b"hvc1" | b"hev1" => Some((AvCodecId::Hevc, "MPEG-H Part2/HEVC")),
            b"VP80" => Some((AvCodecId::Vp8, "Google/On2's VP8 Video")),
            b"VP90" => Some((AvCodecId::Vp9, "Google/On2's VP9 Video")),
            b"av01" => Some((AvCodecId::Av1, "AOMedia's AV1 Video")),
            b"MJPG" | b"mjpg" => Some((AvCodecId::Mjpeg, "Motion JPEG Video")),
            b"WMV3" => Some((AvCodecId::Wmv3, "Windows Media Video 9")),
            b"WVC1" | b"VC-1" => Some((AvCodecId::Vc1, "Windows Media Video VC1")),
            b"dv  " | b"dvsd" => Some((AvCodecId::DvVideo, "DV Video")),
            b"mp4a" => Some((AvCodecId::Aac, "MPEG AAC Audio")),
            b"mp3 " | b"mpga" => Some((AvCodecId::Mp3, "MPEG Audio layer 1/2/3")),
            b"a52 " => Some((AvCodecId::Ac3, "A52 Audio (aka AC3)")),
            b"eac3" => Some((AvCodecId::Eac3, "A/52 B Audio (aka E-AC3)")),
            b"flac" => Some((AvCodecId::Flac, "FLAC (Free Lossless Audio Codec)")),
            b"Opus" => Some((AvCodecId::Opus, "Opus Audio")),
            b"vorb" => Some((AvCodecId::Vorbis, "Vorbis Audio")),
            b"WMA2" => Some((AvCodecId::WmaV2, "Windows Media Audio 2")),
            b"samr" => Some((AvCodecId::AmrNb, "AMR narrow band")),
            b"dvbs" => Some((AvCodecId::DvbSubtitle, "DVB Subtitles")),
            b"spu " => Some((AvCodecId::DvdSubtitle, "DVD Subtitles")),
            b"ssa " => Some((AvCodecId::Ass, "SubStation Alpha subtitles")),
            _ => None,
        }
    }
}

impl AvCodecBackend for InMemoryAvCodecBackend {
    fn cpu_flags(&self) -> u32 {
        self.cpu_flags_val
    }

    fn get_ffmpeg_codec(&self, fmt_in: &DecoderInputFormat) -> Option<(AvCodecId, &'static str)> {
        Self::standard_fourcc_to_codec(fmt_in)
    }

    fn codecs(&self) -> &[AvCodec] {
        &self.codecs
    }

    fn open_codec(
        &self,
        ctx: &mut AvCodecContext,
        codec: &AvCodec,
        options: &mut AvDictionary,
    ) -> Result<(), i32> {
        if self.fail_open_for.iter().any(|name| name == &codec.name) {
            return Err(-1);
        }

        let mut remaining = AvDictionary::new();
        for (k, v) in options.iter() {
            if codec.supported_options.iter().any(|opt| opt == k) {
                ctx.applied_options.set(k, v);
            } else {
                remaining.set(k, v);
            }
        }
        *options = remaining;
        ctx.opened = true;
        Ok(())
    }
}

/// Faithful port of `FindHwCapableDecoder(enum AVCodecID codec_id)`.
///
/// Iterates registered codecs and returns the first decoder matching `codec_id`
/// that exposes at least one hardware configuration at index 0.
pub fn find_hw_capable_decoder<'a>(
    backend: &'a dyn AvCodecBackend,
    codec_id: AvCodecId,
) -> Option<&'a AvCodec> {
    for codec in backend.codecs() {
        if codec.id == codec_id && codec.is_decoder && backend.get_hw_config(codec, 0).is_some() {
            return Some(codec);
        }
    }
    None
}

/// Faithful port of `ffmpeg_AllocContext(decoder_t *p_dec, const AVCodec **restrict codecp, bool b_require_hw_codec)`.
///
/// Resolves the FFmpeg codec ID from `dec.fmt_in`, rejects `AV_CODEC_ID_RAWVIDEO`,
/// initializes avcodec logging, checks `"avcodec-codec"` overrides, selects either a
/// hardware-capable decoder (`require_hw_codec == true`) or standard decoder, and
/// constructs an `AvCodecContext` populated with `avcodec-debug` and `dec.id`.
pub fn ffmpeg_alloc_context<'a>(
    dec: &mut Decoder,
    backend: &'a dyn AvCodecBackend,
    require_hw_codec: bool,
) -> Option<(AvCodecContext, &'a AvCodec)> {
    // *** determine codec type ***
    let (i_codec_id, psz_namecodec) = backend.get_ffmpeg_codec(&dec.fmt_in)?;
    if i_codec_id.is_raw_video() {
        return None;
    }

    dec.msg_dbg(format!("using {}", backend.libavcodec_ident()));

    // Initialization must be done before avcodec_find_decoder()
    vlc_init_avcodec(dec, backend.cpu_flags());

    // *** ask ffmpeg for a decoder ***
    let mut p_codec: Option<&'a AvCodec> = None;
    if let Some(psz_decoder) = dec.var_inherit_string("avcodec-codec") {
        match backend.find_decoder_by_name(&psz_decoder) {
            None => {
                dec.msg_err(format!("Decoder `{}' not found", psz_decoder));
            }
            Some(found) if found.id != i_codec_id => {
                dec.msg_err(format!(
                    "Decoder `{}' can't handle {}",
                    psz_decoder, dec.fmt_in.codec
                ));
            }
            Some(found) => {
                p_codec = Some(found);
            }
        }
    }

    if p_codec.is_none() && require_hw_codec {
        p_codec = find_hw_capable_decoder(backend, i_codec_id);
    } else if p_codec.is_none() {
        p_codec = backend.find_decoder(i_codec_id);
    }

    let codec = match p_codec {
        Some(c) => c,
        None => {
            dec.msg_dbg(format!("codec not found ({})", psz_namecodec));
            return None;
        }
    };

    // *** get a p_context ***
    let avctx = AvCodecContext {
        codec_id: codec.id,
        codec_name: codec.name.clone(),
        debug: dec.var_inherit_integer("avcodec-debug"),
        opaque_decoder_id: dec.id,
        opened: false,
        applied_options: AvDictionary::new(),
    };

    Some((avctx, codec))
}

/// Faithful port of `ffmpeg_OpenCodec(decoder_t *p_dec, AVCodecContext *ctx, const AVCodec *codec)`.
///
/// Parses `"avcodec-options"` into an `AvDictionary`, calls `backend.open_codec` under
/// `vlc_avcodec_lock`, logs any unconsumed options as errors, and returns `Ok(())` or
/// `Err(VlcError::Generic(...))`.
pub fn ffmpeg_open_codec(
    dec: &mut Decoder,
    backend: &dyn AvCodecBackend,
    ctx: &mut AvCodecContext,
    codec: &AvCodec,
) -> VlcResult<()> {
    let mut options = match dec.var_inherit_string("avcodec-options") {
        Some(psz_opts) => vlc_av_get_options(&psz_opts),
        None => AvDictionary::new(),
    };

    let ret = with_avcodec_lock(|| backend.open_codec(ctx, codec, &mut options));

    for (key, _) in options.iter() {
        dec.msg_err(format!("Unknown option \"{}\"", key));
    }
    options.clear();

    if ret.is_err() {
        let msg = format!("cannot start codec ({})", codec.name);
        dec.msg_err(msg.clone());
        return Err(VlcError::Generic(msg));
    }

    dec.msg_dbg(format!("codec ({}) started", codec.name));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_backend() -> InMemoryAvCodecBackend {
        let mut backend = InMemoryAvCodecBackend::new();
        backend.cpu_flags_val = 0x1337;
        backend.register(
            AvCodec::decoder(AvCodecId::H264, "h264", EsCategory::Video)
                .with_supported_options(["threads", "skip_loop_filter"]),
        );
        backend.register(
            AvCodec::decoder(AvCodecId::H264, "h264_cuvid", EsCategory::Video)
                .with_hw_config("cuda", VlcFourcc::from_bytes(*b"CUDA"))
                .with_supported_options(["gpu", "surfaces"]),
        );
        backend.register(
            AvCodec::decoder(AvCodecId::Aac, "aac", EsCategory::Audio)
                .with_supported_options(["strict"]),
        );
        backend
    }

    #[test]
    fn module_descriptor_and_option_constraints_match_upstream() {
        let desc = avcodec_module_descriptor();
        assert_eq!(desc.shortname, "FFmpeg");
        assert_eq!(desc.subcategory, SUBCAT_INPUT_VCODEC);
        assert_eq!(desc.submodules.len(), 7);
        assert_eq!(desc.submodules[1].shortcut, Some("ffmpeghw"));
        assert_eq!(desc.submodules[1].score, 10001);

        assert_eq!(FRAME_SKIP_LIST, &[-1, 0, 1, 2, 3, 4]);
        assert_eq!(NLOOPF_LIST, &[0, 1, 2, 3, 4]);
        assert_eq!(ENC_HQ_LIST, &["rd", "bits", "simple"]);

        let strict = desc
            .encoder_options
            .iter()
            .find(|o| o.name == "sout-avcodec-strict")
            .expect("sout-avcodec-strict present");
        assert!(validate_option_value(strict, &VlcValue::Int(-2)).is_ok());
        assert!(validate_option_value(strict, &VlcValue::Int(3)).is_err());

        let obsolete = desc
            .decoder_options
            .iter()
            .find(|o| o.name == "avcodec-fast")
            .expect("avcodec-fast present");
        assert!(validate_option_value(obsolete, &VlcValue::Bool(true)).is_err());
    }

    #[test]
    fn alloc_context_rejects_rawvideo_and_selects_hw_or_sw_decoder() {
        let backend = test_backend();

        let mut raw_dec = Decoder::new(
            1,
            DecoderInputFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"I420")),
        );
        assert!(ffmpeg_alloc_context(&mut raw_dec, &backend, false).is_none());

        let mut h264_dec = Decoder::new(
            42,
            DecoderInputFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"H264")),
        );
        h264_dec.set_var("avcodec-debug", VlcValue::Int(7));
        h264_dec.set_var("verbose", VlcValue::Int(2));

        let (ctx_hw, codec_hw) =
            ffmpeg_alloc_context(&mut h264_dec, &backend, true).expect("hw decoder found");
        assert_eq!(codec_hw.name, "h264_cuvid");
        assert_eq!(ctx_hw.debug, 7);
        assert_eq!(ctx_hw.opaque_decoder_id, 42);
        assert_eq!(h264_dec.av_log_level, AvLogLevel::Info);

        // Require HW for AAC (which only has SW decoder): must NOT fall back to SW.
        let mut aac_dec = Decoder::new(
            99,
            DecoderInputFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a")),
        );
        assert!(ffmpeg_alloc_context(&mut aac_dec, &backend, true).is_none());
        assert!(aac_dec
            .logs
            .iter()
            .any(|l| l.level == VlcLogLevel::Dbg && l.message.contains("codec not found")));
    }

    #[test]
    fn alloc_context_validates_explicit_codec_override() {
        let backend = test_backend();
        let mut dec = Decoder::new(
            10,
            DecoderInputFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"H264")),
        );

        // Explicit codec that handles a different CodecID should log mismatch and fall back.
        dec.set_var("avcodec-codec", VlcValue::String("aac".into()));
        let (_, codec) =
            ffmpeg_alloc_context(&mut dec, &backend, false).expect("fallback to h264");
        assert_eq!(codec.name, "h264");
        assert!(dec.logs.iter().any(|l| {
            l.level == VlcLogLevel::Err && l.message.contains("Decoder `aac' can't handle H264")
        }));
    }

    #[test]
    fn open_codec_parses_options_reports_unknown_and_handles_failure() {
        let mut backend = test_backend();
        let mut dec = Decoder::new(
            7,
            DecoderInputFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"H264")),
        );
        dec.set_var(
            "avcodec-options",
            VlcValue::String("{threads=4,bogus_opt='abc,def'}".into()),
        );

        let (mut ctx, codec) =
            ffmpeg_alloc_context(&mut dec, &backend, false).expect("alloc h264");
        let codec_owned = codec.clone();

        ffmpeg_open_codec(&mut dec, &backend, &mut ctx, &codec_owned).expect("open succeeds");
        assert!(ctx.opened);
        assert_eq!(ctx.applied_options.get("threads"), Some("4"));
        assert!(dec.logs.iter().any(|l| {
            l.level == VlcLogLevel::Err && l.message == "Unknown option \"bogus_opt\""
        }));
        assert!(dec.logs.iter().any(|l| {
            l.level == VlcLogLevel::Dbg && l.message == "codec (h264) started"
        }));

        // Simulate open failure
        backend.fail_open_for.push("h264".into());
        let mut ctx2 = AvCodecContext {
            codec_id: AvCodecId::H264,
            codec_name: "h264".into(),
            debug: 0,
            opaque_decoder_id: 7,
            opened: false,
            applied_options: AvDictionary::new(),
        };
        let err = ffmpeg_open_codec(&mut dec, &backend, &mut ctx2, &codec_owned)
            .expect_err("open fails");
        assert!(matches!(err, VlcError::Generic(ref m) if m == "cannot start codec (h264)"));
    }
}
