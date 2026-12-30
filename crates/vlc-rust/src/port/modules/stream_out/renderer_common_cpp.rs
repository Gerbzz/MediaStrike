//! Pure-Rust port of `videolan/vlc` `modules/stream_out/renderer_common.cpp`
//! (with companion option definitions from `modules/stream_out/renderer_common.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/stream_out/renderer_common.cpp`
//! - Copyright (C) 2014-2018 VideoLAN
//! - Authors: Adrien Maglo, Jean-Baptiste Kempf, Steve Lhomme, Shaleen Jain
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// FourCC for H.264 / MPEG-4 AVC video (`VLC_CODEC_H264`).
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
/// FourCC for VP8 video (`VLC_CODEC_VP8`).
pub const VLC_CODEC_VP8: VlcFourcc = VlcFourcc::from_bytes(*b"VP80");
/// FourCC for planar YUV 4:2:0 video (`VLC_CODEC_I420`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");

/// Prefix for renderer sout configuration options (`RENDERER_CFG_PREFIX`).
pub const RENDERER_CFG_PREFIX: &str = "sout-renderer-";
pub const PERF_TEXT: &str = "Performance warning";
pub const PERF_LONGTEXT: &str = "Display a performance warning when transcoding";
pub const AUDIO_PASSTHROUGH_TEXT: &str = "Enable Audio passthrough";
pub const AUDIO_PASSTHROUGH_LONGTEXT: &str = "Disable if your receiver does not support Dolby®.";
pub const CONVERSION_QUALITY_TEXT: &str = "Conversion quality";
pub const CONVERSION_QUALITY_LONGTEXT: &str = "Change conversion speed or quality.";

/// Conversion quality levels matching upstream `CONVERSION_QUALITY_*`.
pub const CONVERSION_QUALITY_HIGH: i32 = 0;
pub const CONVERSION_QUALITY_MEDIUM: i32 = 1;
pub const CONVERSION_QUALITY_LOW: i32 = 2;
pub const CONVERSION_QUALITY_LOWCPU: i32 = 3;

#[cfg(any(target_os = "android", target_arch = "arm", target_os = "ios"))]
pub const CONVERSION_QUALITY_DEFAULT: i32 = CONVERSION_QUALITY_LOW;
#[cfg(not(any(target_os = "android", target_arch = "arm", target_os = "ios")))]
pub const CONVERSION_QUALITY_DEFAULT: i32 = CONVERSION_QUALITY_MEDIUM;

/// Integer option list matching `conversion_quality_list`.
pub const CONVERSION_QUALITY_LIST: [i32; 4] = [
    CONVERSION_QUALITY_HIGH,
    CONVERSION_QUALITY_MEDIUM,
    CONVERSION_QUALITY_LOW,
    CONVERSION_QUALITY_LOWCPU,
];

/// Human-readable labels matching `conversion_quality_list_text`.
pub const CONVERSION_QUALITY_LIST_TEXT: [&str; 4] = [
    "High (high quality and high bandwidth)",
    "Medium (medium quality and medium bandwidth)",
    "Low (low quality and low bandwidth)",
    "Low CPU (low quality but high bandwidth)",
];

/// Typed representation of the renderer transcoding quality preset.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum ConversionQuality {
    High = CONVERSION_QUALITY_HIGH,
    #[default]
    Medium = CONVERSION_QUALITY_MEDIUM,
    Low = CONVERSION_QUALITY_LOW,
    LowCpu = CONVERSION_QUALITY_LOWCPU,
}

impl ConversionQuality {
    /// Converts a raw integer quality value using the upstream `switch` default (`LowCpu`).
    pub const fn from_i32_lossy(value: i32) -> Self {
        match value {
            CONVERSION_QUALITY_HIGH => Self::High,
            CONVERSION_QUALITY_MEDIUM => Self::Medium,
            CONVERSION_QUALITY_LOW => Self::Low,
            _ => Self::LowCpu,
        }
    }
}

impl TryFrom<i32> for ConversionQuality {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            CONVERSION_QUALITY_HIGH => Ok(Self::High),
            CONVERSION_QUALITY_MEDIUM => Ok(Self::Medium),
            CONVERSION_QUALITY_LOW => Ok(Self::Low),
            CONVERSION_QUALITY_LOWCPU => Ok(Self::LowCpu),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid conversion quality: {value}"
            ))),
        }
    }
}

impl From<ConversionQuality> for i32 {
    fn from(value: ConversionQuality) -> Self {
        value as i32
    }
}

/// Minimal `video_format_t` subset used by renderer transcode option selection.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_frame_rate: u32,
    pub i_frame_rate_base: u32,
}

/// Minimal `es_format_t` subset used when probing `transcode{...}:dummy` chains.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub category: EsCategory,
    pub i_codec: VlcFourcc,
    pub video: VideoFormat,
}

impl EsFormat {
    /// Mirrors `es_format_InitFromVideo(&fmt, p_vid)`.
    pub fn init_from_video(video: &VideoFormat) -> Self {
        Self {
            category: EsCategory::Video,
            i_codec: video.i_chroma,
            video: video.clone(),
        }
    }
}

/// Abstraction over `sout_StreamChainNew` / `sout_StreamIdAdd` / logging on `sout_stream_t`.
pub trait SoutStreamProbe {
    /// Tests whether a temporary stream chain (`"transcode{...}:dummy"`) can be created
    /// and accepts a video elementary stream (`fmt`) with identifier `es_id` (e.g. `"video/1"`).
    fn test_chain(&mut self, chain: &str, fmt: &EsFormat, es_id: &str) -> bool;

    /// Optional `msg_Dbg` hook.
    fn msg_dbg(&mut self, _msg: &str) {}

    /// Optional `msg_Warn` hook.
    fn msg_warn(&mut self, _msg: &str) {}
}

/// Adapter wrapping any closure `FnMut(&str, &EsFormat, &str) -> bool` as a [`SoutStreamProbe`].
pub struct FnSoutProbe<F>(pub F);

impl<F> SoutStreamProbe for FnSoutProbe<F>
where
    F: FnMut(&str, &EsFormat, &str) -> bool,
{
    fn test_chain(&mut self, chain: &str, fmt: &EsFormat, es_id: &str) -> bool {
        (self.0)(chain, fmt, es_id)
    }
}

/// Function pointer type matching `venc_options::get_opt`.
pub type VencOptionFn = fn(&VideoFormat, i32) -> String;

/// Entry in the per-codec video encoder candidate list (`struct venc_options`).
#[derive(Copy, Clone)]
pub struct VencOptions {
    pub get_opt: Option<VencOptionFn>,
}

const H264_VENC_OPTIONS: &[VencOptions] = &[
    #[cfg(target_vendor = "apple")]
    VencOptions {
        get_opt: Some(get_venc_avcodec_vt_option),
    },
    VencOptions {
        get_opt: Some(get_venc_qsv_h264_option),
    },
    VencOptions {
        get_opt: Some(get_venc_x264_option),
    },
    VencOptions { get_opt: None },
];

const VP8_VENC_OPTIONS: &[VencOptions] = &[VencOptions {
    get_opt: Some(get_venc_vpx_option),
}];

/// Looks up the candidate encoder options list for `codec` (matching `opts` in `renderer_common.cpp`).
pub fn venc_options_for_codec(codec: VlcFourcc) -> Option<&'static [VencOptions]> {
    if codec == VLC_CODEC_H264 {
        Some(H264_VENC_OPTIONS)
    } else if codec == VLC_CODEC_VP8 {
        Some(VP8_VENC_OPTIONS)
    } else {
        None
    }
}

/// Probes candidate codecs and encoder options in order until one succeeds in
/// `"transcode{...}:dummy"` at 1920x1080@30fps I420.
///
/// Mirrors `GetVencOption` in `renderer_common.cpp`.
pub fn get_venc_option(
    probe: &mut impl SoutStreamProbe,
    codecs: &[VlcFourcc],
    out_codec: &mut VlcFourcc,
    vid: &VideoFormat,
    quality: i32,
) -> VlcResult<String> {
    for &codec in codecs {
        // Upstream stops iterating `codecs` when encountering an unconfigured codec (`if (opt == opts.end()) break;`).
        let Some(candidates) = venc_options_for_codec(codec) else {
            break;
        };

        for venc_opt in candidates {
            let mut ssvenc = format!("vcodec={codec},");
            if let Some(get_opt) = venc_opt.get_opt {
                ssvenc.push_str(&get_opt(vid, quality));
                ssvenc.push(',');
            }

            // Test if a module can encode with the specified options / fmt_video.
            let ssout = format!("transcode{{{ssvenc}}}:dummy");

            let mut fmt = EsFormat::init_from_video(vid);
            fmt.i_codec = VLC_CODEC_I420;
            fmt.video.i_chroma = VLC_CODEC_I420;

            // Test the maximum size/fps we will encode
            fmt.video.i_visible_width = 1920;
            fmt.video.i_width = 1920;
            fmt.video.i_visible_height = 1080;
            fmt.video.i_height = 1080;
            fmt.video.i_frame_rate = 30;
            fmt.video.i_frame_rate_base = 1;

            if probe.test_chain(&ssout, &fmt, "video/1") {
                probe.msg_dbg(&format!("Converting video to {codec}"));
                *out_codec = codec;
                return Ok(ssvenc);
            }
        }
    }

    Err(VlcError::NotFound("No configured encoder found".to_string()))
}

/// Builds the full transcode video codec, max-resolution, and frame-rate option string.
///
/// Mirrors `vlc_sout_renderer_GetVcodecOption` in `renderer_common.cpp`.
pub fn vlc_sout_renderer_get_vcodec_option(
    probe: &mut impl SoutStreamProbe,
    codecs: &[VlcFourcc],
    out_codec: &mut VlcFourcc,
    vid: &VideoFormat,
    quality: i32,
) -> VlcResult<String> {
    const VIDEO_MAXRES_HD: &str = "maxwidth=1920,maxheight=1080";
    const VIDEO_MAXRES_720P: &str = "maxwidth=1280,maxheight=720";

    let mut ssout = get_venc_option(probe, codecs, out_codec, vid, quality)?;

    match quality {
        CONVERSION_QUALITY_HIGH | CONVERSION_QUALITY_MEDIUM => {
            if vid.i_width > 1920 {
                ssout.push_str("width=1920,");
            }
            ssout.push_str(VIDEO_MAXRES_HD);
            ssout.push(',');
        }
        _ => {
            if vid.i_width > 1280 {
                ssout.push_str("width=1280,");
            }
            ssout.push_str(VIDEO_MAXRES_720P);
            ssout.push(',');
        }
    }

    if vid.i_frame_rate == 0
        || vid.i_frame_rate_base == 0
        || (vid.i_frame_rate / vid.i_frame_rate_base) > 30
    {
        // Even force 24fps if the frame rate is unknown
        probe.msg_warn("lowering frame rate to 24fps");
        ssout.push_str("fps=24,");
    }

    Ok(ssout)
}

/// Convenience wrapper returning `(selected_codec, vcodec_options)`.
pub fn select_vcodec_option(
    probe: &mut impl SoutStreamProbe,
    codecs: &[VlcFourcc],
    vid: &VideoFormat,
    quality: i32,
) -> VlcResult<(VlcFourcc, String)> {
    let mut out_codec = VlcFourcc::default();
    let opts = vlc_sout_renderer_get_vcodec_option(probe, codecs, &mut out_codec, vid, quality)?;
    Ok((out_codec, opts))
}

/// VP8 (`vpx`) encoder option builder (`GetVencVPXOption`).
pub fn get_venc_vpx_option(_vid: &VideoFormat, _quality: i32) -> String {
    "venc=vpx{quality-mode=1}".to_string()
}

/// Intel QuickSync H.264 (`qsv`) encoder option builder (`GetVencQSVH264Option`).
pub fn get_venc_qsv_h264_option(_vid: &VideoFormat, quality: i32) -> String {
    const TARGET_USAGE_QUALITY: &str = "quality";
    const TARGET_USAGE_BALANCED: &str = "balanced";
    const TARGET_USAGE_SPEED: &str = "speed";
    const BITRATE_HIGH: &str = "vb=8000000";
    const BITRATE_LOW: &str = "vb=3000000";

    let (target_usage, bitrate) = match quality {
        CONVERSION_QUALITY_HIGH => (TARGET_USAGE_QUALITY, BITRATE_HIGH),
        CONVERSION_QUALITY_MEDIUM => (TARGET_USAGE_BALANCED, BITRATE_HIGH),
        CONVERSION_QUALITY_LOW => (TARGET_USAGE_BALANCED, BITRATE_LOW),
        _ => (TARGET_USAGE_SPEED, BITRATE_LOW),
    };

    format!("venc=qsv{{target-usage={target_usage}}},{bitrate}")
}

/// x264 encoder option builder (`GetVencX264Option`).
pub fn get_venc_x264_option(vid: &VideoFormat, quality: i32) -> String {
    const PRESET_VERYFAST: &str = "veryfast";
    const PRESET_ULTRAFAST: &str = "ultrafast";

    let (crf_hd, crf_720p, preset) = match quality {
        CONVERSION_QUALITY_HIGH => (21u32, 21u32, PRESET_VERYFAST),
        CONVERSION_QUALITY_MEDIUM => (23u32, 21u32, PRESET_VERYFAST),
        CONVERSION_QUALITY_LOW => (23u32, 23u32, PRESET_VERYFAST),
        _ => (23u32, 23u32, PRESET_ULTRAFAST),
    };

    let b_hdres = vid.i_height == 0 || vid.i_height >= 800;
    let crf = if b_hdres { crf_hd } else { crf_720p };

    format!("venc=x264{{preset={preset},crf={crf}}}")
}

/// Apple VideoToolbox (`avcodec`) H.264 encoder option builder (`GetVencAvcodecVTOption`).
pub fn get_venc_avcodec_vt_option(_vid: &VideoFormat, quality: i32) -> String {
    let mut ssout = String::from("venc=avcodec{codec=h264_videotoolbox,options{realtime=1}}");
    match quality {
        // Performances issues won't come from videotoolbox but from some old chromecast devices.
        CONVERSION_QUALITY_HIGH => {}
        CONVERSION_QUALITY_MEDIUM => ssout.push_str(",vb=8000000"),
        CONVERSION_QUALITY_LOW | CONVERSION_QUALITY_LOWCPU => ssout.push_str(",vb=3000000"),
        _ => {}
    }
    ssout
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockProbe {
        accept_substring: String,
        chains_tried: Vec<String>,
        last_fmt: Option<EsFormat>,
        last_es_id: Option<String>,
        dbg_logs: Vec<String>,
        warn_logs: Vec<String>,
    }

    impl SoutStreamProbe for MockProbe {
        fn test_chain(&mut self, chain: &str, fmt: &EsFormat, es_id: &str) -> bool {
            self.chains_tried.push(chain.to_string());
            self.last_fmt = Some(fmt.clone());
            self.last_es_id = Some(es_id.to_string());
            chain.contains(&self.accept_substring)
        }

        fn msg_dbg(&mut self, msg: &str) {
            self.dbg_logs.push(msg.to_string());
        }

        fn msg_warn(&mut self, msg: &str) {
            self.warn_logs.push(msg.to_string());
        }
    }

    #[test]
    fn test_individual_encoder_option_builders() {
        let hd_vid = VideoFormat {
            i_width: 1920,
            i_height: 1080,
            ..Default::default()
        };
        let sd_vid = VideoFormat {
            i_width: 1280,
            i_height: 720,
            ..Default::default()
        };

        assert_eq!(
            get_venc_vpx_option(&hd_vid, CONVERSION_QUALITY_MEDIUM),
            "venc=vpx{quality-mode=1}"
        );
        assert_eq!(
            get_venc_qsv_h264_option(&hd_vid, CONVERSION_QUALITY_HIGH),
            "venc=qsv{target-usage=quality},vb=8000000"
        );
        assert_eq!(
            get_venc_qsv_h264_option(&hd_vid, CONVERSION_QUALITY_LOWCPU),
            "venc=qsv{target-usage=speed},vb=3000000"
        );
        assert_eq!(
            get_venc_x264_option(&hd_vid, CONVERSION_QUALITY_MEDIUM),
            "venc=x264{preset=veryfast,crf=23}"
        );
        assert_eq!(
            get_venc_x264_option(&sd_vid, CONVERSION_QUALITY_MEDIUM),
            "venc=x264{preset=veryfast,crf=21}"
        );
        assert_eq!(
            get_venc_x264_option(&sd_vid, CONVERSION_QUALITY_LOWCPU),
            "venc=x264{preset=ultrafast,crf=23}"
        );
        assert_eq!(
            get_venc_avcodec_vt_option(&hd_vid, CONVERSION_QUALITY_HIGH),
            "venc=avcodec{codec=h264_videotoolbox,options{realtime=1}}"
        );
        assert_eq!(
            get_venc_avcodec_vt_option(&hd_vid, CONVERSION_QUALITY_LOW),
            "venc=avcodec{codec=h264_videotoolbox,options{realtime=1}},vb=3000000"
        );
    }

    #[test]
    fn test_vcodec_option_selection_and_scaling_fps_clamping() {
        let mut probe = MockProbe {
            accept_substring: "venc=x264".to_string(),
            ..Default::default()
        };
        let vid_4k_60 = VideoFormat {
            i_chroma: VlcFourcc::from_bytes(*b"NV12"),
            i_width: 3840,
            i_height: 2160,
            i_visible_width: 3840,
            i_visible_height: 2160,
            i_frame_rate: 60,
            i_frame_rate_base: 1,
        };

        let (codec, opts) = select_vcodec_option(
            &mut probe,
            &[VLC_CODEC_H264, VLC_CODEC_VP8],
            &vid_4k_60,
            CONVERSION_QUALITY_MEDIUM,
        )
        .expect("x264 candidate should succeed");

        assert_eq!(codec, VLC_CODEC_H264);
        assert_eq!(
            opts,
            "vcodec=h264,venc=x264{preset=veryfast,crf=23},width=1920,maxwidth=1920,maxheight=1080,fps=24,"
        );
        assert_eq!(probe.dbg_logs, vec!["Converting video to h264"]);
        assert_eq!(probe.warn_logs, vec!["lowering frame rate to 24fps"]);
        assert_eq!(probe.last_es_id.as_deref(), Some("video/1"));

        let probed_fmt = probe.last_fmt.as_ref().expect("format passed to probe");
        assert_eq!(probed_fmt.i_codec, VLC_CODEC_I420);
        assert_eq!(probed_fmt.video.i_chroma, VLC_CODEC_I420);
        assert_eq!(probed_fmt.video.i_width, 1920);
        assert_eq!(probed_fmt.video.i_height, 1080);
        assert_eq!(probed_fmt.video.i_frame_rate, 30);
        assert_eq!(probed_fmt.video.i_frame_rate_base, 1);
    }

    #[test]
    fn test_fallback_to_vp8_and_720p_low_quality() {
        let mut probe = MockProbe {
            accept_substring: "vcodec=VP80".to_string(),
            ..Default::default()
        };
        let vid_1080_30 = VideoFormat {
            i_width: 1920,
            i_height: 1080,
            i_frame_rate: 30000,
            i_frame_rate_base: 1001,
            ..Default::default()
        };

        let (codec, opts) = select_vcodec_option(
            &mut probe,
            &[VLC_CODEC_H264, VLC_CODEC_VP8],
            &vid_1080_30,
            CONVERSION_QUALITY_LOW,
        )
        .expect("vp8 fallback should succeed");

        assert_eq!(codec, VLC_CODEC_VP8);
        assert_eq!(
            opts,
            "vcodec=VP80,venc=vpx{quality-mode=1},width=1280,maxwidth=1280,maxheight=720,"
        );
        assert!(probe.warn_logs.is_empty());
        assert!(probe
            .chains_tried
            .iter()
            .any(|c| c == "transcode{vcodec=h264,}:dummy"));
    }

    #[test]
    fn test_unconfigured_codec_stops_search() {
        let mut probe = MockProbe {
            accept_substring: "VP80".to_string(),
            ..Default::default()
        };
        let vid = VideoFormat::default();
        let unknown = VlcFourcc::from_bytes(*b"XXXX");

        let err = select_vcodec_option(&mut probe, &[unknown, VLC_CODEC_VP8], &vid, CONVERSION_QUALITY_MEDIUM)
            .expect_err("unconfigured codec should break loop and return error");

        assert!(matches!(err, VlcError::NotFound(_)));
        assert!(probe.chains_tried.is_empty());
    }
}
