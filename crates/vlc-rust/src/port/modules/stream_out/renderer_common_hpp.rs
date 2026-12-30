//! Pure-Rust port of `videolan/vlc` `modules/stream_out/renderer_common.hpp`.
//!
//! Copyright © 2014-2018 VideoLAN (upstream authors: Adrien Maglo,
//! Jean-Baptiste Kempf, Steve Lhomme, Shaleen Jain).
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later), matching upstream `modules/stream_out/renderer_common.hpp`.

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Option label for performance warning (`PERF_TEXT`).
pub const PERF_TEXT: &str = "Performance warning";
/// Option long description for performance warning (`PERF_LONGTEXT`).
pub const PERF_LONGTEXT: &str = "Display a performance warning when transcoding";
/// Option label for audio passthrough (`AUDIO_PASSTHROUGH_TEXT`).
pub const AUDIO_PASSTHROUGH_TEXT: &str = "Enable Audio passthrough";
/// Option long description for audio passthrough (`AUDIO_PASSTHROUGH_LONGTEXT`).
pub const AUDIO_PASSTHROUGH_LONGTEXT: &str =
    "Disable if your receiver does not support Dolby®.";
/// Option label for conversion quality (`CONVERSION_QUALITY_TEXT`).
pub const CONVERSION_QUALITY_TEXT: &str = "Conversion quality";
/// Option long description for conversion quality (`CONVERSION_QUALITY_LONGTEXT`).
pub const CONVERSION_QUALITY_LONGTEXT: &str = "Change conversion speed or quality.";

/// Configuration key prefix shared across renderer stream-out modules (`RENDERER_CFG_PREFIX`).
pub const RENDERER_CFG_PREFIX: &str = "sout-renderer-";

/// High quality and high bandwidth conversion preset (`CONVERSION_QUALITY_HIGH`).
pub const CONVERSION_QUALITY_HIGH: i32 = 0;
/// Medium quality and medium bandwidth conversion preset (`CONVERSION_QUALITY_MEDIUM`).
pub const CONVERSION_QUALITY_MEDIUM: i32 = 1;
/// Low quality and low bandwidth conversion preset (`CONVERSION_QUALITY_LOW`).
pub const CONVERSION_QUALITY_LOW: i32 = 2;
/// Low CPU usage, low quality, high bandwidth conversion preset (`CONVERSION_QUALITY_LOWCPU`).
pub const CONVERSION_QUALITY_LOWCPU: i32 = 3;

/// Platform-dependent default conversion quality (`CONVERSION_QUALITY_DEFAULT`).
#[cfg(any(target_os = "android", target_arch = "arm", target_os = "ios"))]
pub const CONVERSION_QUALITY_DEFAULT: i32 = CONVERSION_QUALITY_LOW;

/// Platform-dependent default conversion quality (`CONVERSION_QUALITY_DEFAULT`).
#[cfg(not(any(target_os = "android", target_arch = "arm", target_os = "ios")))]
pub const CONVERSION_QUALITY_DEFAULT: i32 = CONVERSION_QUALITY_MEDIUM;

/// Ordered list of conversion quality integer identifiers (`conversion_quality_list`).
pub const CONVERSION_QUALITY_LIST: [i32; 4] = [
    CONVERSION_QUALITY_HIGH,
    CONVERSION_QUALITY_MEDIUM,
    CONVERSION_QUALITY_LOW,
    CONVERSION_QUALITY_LOWCPU,
];

/// Human-readable descriptions aligned with [`CONVERSION_QUALITY_LIST`] (`conversion_quality_list_text`).
pub const CONVERSION_QUALITY_LIST_TEXT: [&str; 4] = [
    "High (high quality and high bandwidth)",
    "Medium (medium quality and medium bandwidth)",
    "Low (low quality and low bandwidth)",
    "Low CPU (low quality but high bandwidth)",
];

/// FourCC constants referenced by renderer video codec selection.
const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
const VLC_CODEC_VP8: VlcFourcc = VlcFourcc::from_bytes(*b"VP80");
const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");

/// Typed enum mirroring the anonymous conversion quality enum in `renderer_common.hpp`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum ConversionQuality {
    High = CONVERSION_QUALITY_HIGH,
    Medium = CONVERSION_QUALITY_MEDIUM,
    Low = CONVERSION_QUALITY_LOW,
    LowCpu = CONVERSION_QUALITY_LOWCPU,
}

impl ConversionQuality {
    /// Converts a raw integer quality value into [`ConversionQuality`].
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            CONVERSION_QUALITY_HIGH => Some(Self::High),
            CONVERSION_QUALITY_MEDIUM => Some(Self::Medium),
            CONVERSION_QUALITY_LOW => Some(Self::Low),
            CONVERSION_QUALITY_LOWCPU => Some(Self::LowCpu),
            _ => None,
        }
    }

    /// Returns the raw integer identifier used by VLC module configuration.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Returns the human-readable description from [`CONVERSION_QUALITY_LIST_TEXT`].
    pub const fn description(self) -> &'static str {
        CONVERSION_QUALITY_LIST_TEXT[self as usize]
    }
}

impl Default for ConversionQuality {
    fn default() -> Self {
        Self::from_i32(CONVERSION_QUALITY_DEFAULT).unwrap_or(Self::Medium)
    }
}

impl TryFrom<i32> for ConversionQuality {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        Self::from_i32(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown conversion quality value: {value}"))
        })
    }
}

impl From<ConversionQuality> for i32 {
    fn from(value: ConversionQuality) -> Self {
        value.as_i32()
    }
}

impl fmt::Display for ConversionQuality {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.description())
    }
}

/// Option storage type declared by `add_renderer_opts(prefix)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RendererOptionKind {
    Integer,
    Bool,
}

/// One discrete integer choice in a module configuration option list.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct RendererOptionChoice {
    pub value: i32,
    pub label: &'static str,
}

/// Declarative descriptor equivalent to a VLC module option entry from `add_renderer_opts`.
#[derive(Debug, Clone, PartialEq)]
pub struct RendererOptionSpec {
    pub name: String,
    pub kind: RendererOptionKind,
    pub default_value: VlcValue,
    pub short_text: &'static str,
    pub long_text: &'static str,
    pub is_private: bool,
    pub integer_choices: Vec<RendererOptionChoice>,
}

/// Builds the module option descriptors corresponding to the C++ `add_renderer_opts(prefix)` macro.
pub fn add_renderer_opts(prefix: &str) -> Vec<RendererOptionSpec> {
    let quality_choices = CONVERSION_QUALITY_LIST
        .iter()
        .zip(CONVERSION_QUALITY_LIST_TEXT.iter())
        .map(|(&value, &label)| RendererOptionChoice { value, label })
        .collect();

    vec![
        RendererOptionSpec {
            name: format!("{RENDERER_CFG_PREFIX}show-perf-warning"),
            kind: RendererOptionKind::Integer,
            default_value: VlcValue::Int(1),
            short_text: PERF_TEXT,
            long_text: PERF_LONGTEXT,
            is_private: true,
            integer_choices: Vec::new(),
        },
        RendererOptionSpec {
            name: format!("{prefix}audio-passthrough"),
            kind: RendererOptionKind::Bool,
            default_value: VlcValue::Bool(false),
            short_text: AUDIO_PASSTHROUGH_TEXT,
            long_text: AUDIO_PASSTHROUGH_LONGTEXT,
            is_private: false,
            integer_choices: Vec::new(),
        },
        RendererOptionSpec {
            name: format!("{prefix}conversion-quality"),
            kind: RendererOptionKind::Integer,
            default_value: VlcValue::Int(CONVERSION_QUALITY_DEFAULT as i64),
            short_text: CONVERSION_QUALITY_TEXT,
            long_text: CONVERSION_QUALITY_LONGTEXT,
            is_private: false,
            integer_choices: quality_choices,
        },
    ]
}

/// Parsed runtime values for the options registered by [`add_renderer_opts`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct RendererOptions {
    pub show_perf_warning: i32,
    pub audio_passthrough: bool,
    pub conversion_quality: ConversionQuality,
}

impl Default for RendererOptions {
    fn default() -> Self {
        Self {
            show_perf_warning: 1,
            audio_passthrough: false,
            conversion_quality: ConversionQuality::default(),
        }
    }
}

impl RendererOptions {
    /// Reads renderer options from a variable map using `RENDERER_CFG_PREFIX` and `prefix`.
    pub fn from_vars(prefix: &str, vars: &HashMap<String, VlcValue>) -> VlcResult<Self> {
        let mut opts = Self::default();

        let perf_key = format!("{RENDERER_CFG_PREFIX}show-perf-warning");
        if let Some(val) = vars.get(&perf_key) {
            match val {
                VlcValue::Int(v) => {
                    opts.show_perf_warning = i32::try_from(*v).map_err(|_| {
                        VlcError::BadVar
                    })?;
                }
                _ => return Err(VlcError::BadVar),
            }
        }

        let passthrough_key = format!("{prefix}audio-passthrough");
        if let Some(val) = vars.get(&passthrough_key) {
            match val {
                VlcValue::Bool(v) => opts.audio_passthrough = *v,
                _ => return Err(VlcError::BadVar),
            }
        }

        let quality_key = format!("{prefix}conversion-quality");
        if let Some(val) = vars.get(&quality_key) {
            match val {
                VlcValue::Int(v) => {
                    let q = i32::try_from(*v).map_err(|_| VlcError::BadVar)?;
                    opts.conversion_quality = ConversionQuality::try_from(q)?;
                }
                _ => return Err(VlcError::BadVar),
            }
        }

        Ok(opts)
    }
}

/// Minimal pure-Rust view of `video_format_t` fields required by renderer codec selection.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub chroma: VlcFourcc,
}

/// Probing interface mirroring `sout_StreamChainNew` + `sout_StreamIdAdd` on `sout_stream_t`.
pub trait SoutEncoderProber {
    /// Returns `true` if a stream-out chain (e.g. `"transcode{...}:dummy"`) accepts `test_fmt`.
    fn can_encode(&mut self, sout_chain: &str, test_fmt: &VideoFormat) -> bool;

    /// Optional warning hook invoked when frame rate exceeds 30fps or is unknown.
    fn on_warning(&mut self, _message: &str) {}
}

type VencOptionFn = fn(&VideoFormat, i32) -> String;

fn venc_vpx_option(_vid: &VideoFormat, _quality: i32) -> String {
    "venc=vpx{quality-mode=1}".to_string()
}

fn venc_qsv_h264_option(_vid: &VideoFormat, quality: i32) -> String {
    let (target_usage, bitrate) = match quality {
        CONVERSION_QUALITY_HIGH => ("quality", "vb=8000000"),
        CONVERSION_QUALITY_MEDIUM => ("balanced", "vb=8000000"),
        CONVERSION_QUALITY_LOW => ("balanced", "vb=3000000"),
        _ => ("speed", "vb=3000000"),
    };
    format!("venc=qsv{{target-usage={target_usage}}},{bitrate}")
}

fn venc_x264_option(vid: &VideoFormat, quality: i32) -> String {
    let (crf_hd, crf_720p, preset) = match quality {
        CONVERSION_QUALITY_HIGH => (21u32, 21u32, "veryfast"),
        CONVERSION_QUALITY_MEDIUM => (23u32, 21u32, "veryfast"),
        CONVERSION_QUALITY_LOW => (23u32, 23u32, "veryfast"),
        _ => (23u32, 23u32, "ultrafast"),
    };
    let hd_res = vid.height == 0 || vid.height >= 800;
    let crf = if hd_res { crf_hd } else { crf_720p };
    format!("venc=x264{{preset={preset},crf={crf}}}")
}

#[cfg(target_vendor = "apple")]
fn venc_avcodec_vt_option(_vid: &VideoFormat, quality: i32) -> String {
    let mut out = String::from("venc=avcodec{codec=h264_videotoolbox,options{realtime=1}}");
    match quality {
        CONVERSION_QUALITY_HIGH => {}
        CONVERSION_QUALITY_MEDIUM => out.push_str(",vb=8000000"),
        _ => out.push_str(",vb=3000000"),
    }
    out
}

fn candidate_encoders_for_codec(codec: VlcFourcc) -> Option<&'static [Option<VencOptionFn>]> {
    #[cfg(target_vendor = "apple")]
    const H264_ENCODERS: &[Option<VencOptionFn>] = &[
        Some(venc_avcodec_vt_option),
        Some(venc_qsv_h264_option),
        Some(venc_x264_option),
        None,
    ];
    #[cfg(not(target_vendor = "apple"))]
    const H264_ENCODERS: &[Option<VencOptionFn>] = &[
        Some(venc_qsv_h264_option),
        Some(venc_x264_option),
        None,
    ];
    const VP8_ENCODERS: &[Option<VencOptionFn>] = &[Some(venc_vpx_option)];

    if codec == VLC_CODEC_H264 {
        Some(H264_ENCODERS)
    } else if codec == VLC_CODEC_VP8 {
        Some(VP8_ENCODERS)
    } else {
        None
    }
}

fn get_venc_option<P: SoutEncoderProber>(
    prober: &mut P,
    codecs: &[VlcFourcc],
    out_codec: &mut VlcFourcc,
    vid: &VideoFormat,
    quality: i32,
) -> VlcResult<String> {
    for &codec in codecs {
        let Some(encoders) = candidate_encoders_for_codec(codec) else {
            break;
        };
        let fourcc_bytes = codec.to_bytes();
        let fourcc_str = String::from_utf8_lossy(&fourcc_bytes);

        for maybe_opt_fn in encoders {
            let mut venc = format!("vcodec={fourcc_str},");
            if let Some(opt_fn) = maybe_opt_fn {
                venc.push_str(&opt_fn(vid, quality));
                venc.push(',');
            }

            let sout_chain = format!("transcode{{{venc}}}:dummy");
            let test_fmt = VideoFormat {
                width: 1920,
                height: 1080,
                visible_width: 1920,
                visible_height: 1080,
                frame_rate: 30,
                frame_rate_base: 1,
                chroma: VLC_CODEC_I420,
            };

            if prober.can_encode(&sout_chain, &test_fmt) {
                *out_codec = codec;
                return Ok(venc);
            }
        }
    }

    Err(VlcError::NotFound("No configured encoder found".to_string()))
}

/// Pure-Rust port of `vlc_sout_renderer_GetVcodecOption`.
///
/// Probes available video encoders in `codecs` order using `prober`, sets
/// `*out_codec` to the selected codec FourCC, and returns the transcode option
/// fragment including resolution caps and frame-rate normalization.
pub fn vlc_sout_renderer_get_vcodec_option<P: SoutEncoderProber>(
    prober: &mut P,
    codecs: &[VlcFourcc],
    out_codec: &mut VlcFourcc,
    vid: &VideoFormat,
    quality: i32,
) -> VlcResult<String> {
    const VIDEO_MAXRES_HD: &str = "maxwidth=1920,maxheight=1080";
    const VIDEO_MAXRES_720P: &str = "maxwidth=1280,maxheight=720";

    let mut out = get_venc_option(prober, codecs, out_codec, vid, quality)?;

    match quality {
        CONVERSION_QUALITY_HIGH | CONVERSION_QUALITY_MEDIUM => {
            if vid.width > 1920 {
                out.push_str("width=1920,");
            }
            out.push_str(VIDEO_MAXRES_HD);
            out.push(',');
        }
        _ => {
            if vid.width > 1280 {
                out.push_str("width=1280,");
            }
            out.push_str(VIDEO_MAXRES_720P);
            out.push(',');
        }
    }

    if vid.frame_rate == 0
        || vid.frame_rate_base == 0
        || (vid.frame_rate / vid.frame_rate_base) > 30
    {
        prober.on_warning("lowering frame rate to 24fps");
        out.push_str("fps=24,");
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockProber {
        accept_substring: &'static str,
        warnings: Vec<String>,
    }

    impl SoutEncoderProber for MockProber {
        fn can_encode(&mut self, sout_chain: &str, test_fmt: &VideoFormat) -> bool {
            assert_eq!(test_fmt.width, 1920);
            assert_eq!(test_fmt.height, 1080);
            assert_eq!(test_fmt.frame_rate, 30);
            assert_eq!(test_fmt.chroma, VLC_CODEC_I420);
            sout_chain.contains(self.accept_substring)
        }

        fn on_warning(&mut self, message: &str) {
            self.warnings.push(message.to_string());
        }
    }

    #[test]
    fn conversion_quality_constants_and_list_align() {
        assert_eq!(CONVERSION_QUALITY_LIST.len(), CONVERSION_QUALITY_LIST_TEXT.len());
        assert_eq!(CONVERSION_QUALITY_LIST, [0, 1, 2, 3]);
        assert_eq!(
            ConversionQuality::try_from(CONVERSION_QUALITY_HIGH),
            Ok(ConversionQuality::High)
        );
        assert_eq!(
            ConversionQuality::LowCpu.description(),
            "Low CPU (low quality but high bandwidth)"
        );
        assert!(ConversionQuality::try_from(99).is_err());
    }

    #[test]
    fn add_renderer_opts_builds_expected_specs_and_parses_vars() {
        let specs = add_renderer_opts("sout-chromecast-");
        assert_eq!(specs.len(), 3);
        assert_eq!(specs[0].name, "sout-renderer-show-perf-warning");
        assert!(specs[0].is_private);
        assert_eq!(specs[1].name, "sout-chromecast-audio-passthrough");
        assert_eq!(specs[2].name, "sout-chromecast-conversion-quality");
        assert_eq!(specs[2].integer_choices.len(), 4);

        let mut vars = HashMap::new();
        vars.insert(
            "sout-renderer-show-perf-warning".to_string(),
            VlcValue::Int(0),
        );
        vars.insert(
            "sout-chromecast-audio-passthrough".to_string(),
            VlcValue::Bool(true),
        );
        vars.insert(
            "sout-chromecast-conversion-quality".to_string(),
            VlcValue::Int(CONVERSION_QUALITY_HIGH as i64),
        );

        let parsed = RendererOptions::from_vars("sout-chromecast-", &vars).unwrap();
        assert_eq!(parsed.show_perf_warning, 0);
        assert!(parsed.audio_passthrough);
        assert_eq!(parsed.conversion_quality, ConversionQuality::High);
    }

    #[test]
    fn get_vcodec_option_formats_x264_hd_and_caps_high_fps() {
        let mut prober = MockProber {
            accept_substring: "venc=x264",
            warnings: Vec::new(),
        };
        let mut out_codec = VlcFourcc::default();
        let vid = VideoFormat {
            width: 3840,
            height: 2160,
            visible_width: 3840,
            visible_height: 2160,
            frame_rate: 60,
            frame_rate_base: 1,
            chroma: VLC_CODEC_I420,
        };

        let opt = vlc_sout_renderer_get_vcodec_option(
            &mut prober,
            &[VLC_CODEC_H264, VLC_CODEC_VP8],
            &mut out_codec,
            &vid,
            CONVERSION_QUALITY_MEDIUM,
        )
        .unwrap();

        assert_eq!(out_codec, VLC_CODEC_H264);
        assert_eq!(
            opt,
            "vcodec=h264,venc=x264{preset=veryfast,crf=23},width=1920,maxwidth=1920,maxheight=1080,fps=24,"
        );
        assert_eq!(prober.warnings, vec!["lowering frame rate to 24fps"]);
    }

    #[test]
    fn get_vcodec_option_falls_back_to_vp8_and_errors_when_unmatched() {
        let mut vp8_prober = MockProber {
            accept_substring: "venc=vpx",
            warnings: Vec::new(),
        };
        let mut out_codec = VlcFourcc::default();
        let vid = VideoFormat {
            width: 1920,
            height: 720,
            visible_width: 1920,
            visible_height: 720,
            frame_rate: 30,
            frame_rate_base: 1,
            chroma: VLC_CODEC_I420,
        };

        let opt = vlc_sout_renderer_get_vcodec_option(
            &mut vp8_prober,
            &[VLC_CODEC_H264, VLC_CODEC_VP8],
            &mut out_codec,
            &vid,
            CONVERSION_QUALITY_LOW,
        )
        .unwrap();

        assert_eq!(out_codec, VLC_CODEC_VP8);
        assert_eq!(
            opt,
            "vcodec=VP80,venc=vpx{quality-mode=1},width=1280,maxwidth=1280,maxheight=720,"
        );
        assert!(vp8_prober.warnings.is_empty());

        let mut none_prober = MockProber {
            accept_substring: "nonexistent",
            warnings: Vec::new(),
        };
        let err = vlc_sout_renderer_get_vcodec_option(
            &mut none_prober,
            &[VLC_CODEC_H264],
            &mut out_codec,
            &vid,
            CONVERSION_QUALITY_HIGH,
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::NotFound(_)));
    }
}
