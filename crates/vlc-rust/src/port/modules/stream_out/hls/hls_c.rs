//! Pure-Rust port of `videolan/vlc` `modules/stream_out/hls/hls.c`.
//!
//! Upstream source: `modules/stream_out/hls/hls.c` (~1708 LOC).
//! Copyright (C) 2023 VLC authors and VideoLAN.
//! Licensed under LGPL-2.1-or-later (compatible with GPL-2.0-or-later).

use std::collections::VecDeque;
use std::fmt::Write as _;

use crate::prelude::*;

/// Module configuration prefix matching `SOUT_CFG_PREFIX`.
pub const SOUT_CFG_PREFIX: &str = "sout-hls-";

/// Frame flag indicating a header/keyframe boundary (`VLC_FRAME_FLAG_HEADER` / `BLOCK_FLAG_HEADER`).
pub const BLOCK_FLAG_HEADER: u32 = 0x0020;

/// Private frame flag shift (`VLC_FRAME_FLAG_PRIVATE_SHIFT` / `BLOCK_FLAG_PRIVATE_SHIFT`).
pub const BLOCK_FLAG_PRIVATE_SHIFT: u32 = 24;

/// MP4 muxer block flag marking a fragment boundary (`moof`).
pub const MP4_MUX_BLOCK_FLAG_BOUNDARY: u32 = 0x1 << BLOCK_FLAG_PRIVATE_SHIFT;

/// MP4 muxer block flag marking a synchronization (keyframe / IDR) boundary.
pub const MP4_MUX_BLOCK_FLAG_SYNC: u32 = 0x2 << BLOCK_FLAG_PRIVATE_SHIFT;

/// Size of the CMAF `styp` box in bytes (`HLS_STYP_SIZE`).
pub const HLS_STYP_SIZE: usize = 24;

/// Size of the CMAF `sidx` box in bytes (`HLS_SIDX_SIZE`).
pub const HLS_SIDX_SIZE: usize = 52;

/// Arbitrary segment size maximum (1 GiB) (`HLS_SEGMENT_MAX_SIZE`).
pub const HLS_SEGMENT_MAX_SIZE: usize = 1usize << 30;

/// Supported user-configurable segment container identifiers (`SEGMENT_TYPE_LIST`).
pub const SEGMENT_TYPE_LIST: [&str; 2] = ["ts", "fmp4"];

/// Human-readable descriptions for `SEGMENT_TYPE_LIST` (`SEGMENT_TYPE_TEXT`).
pub const SEGMENT_TYPE_TEXT: [&str; 2] = ["MPEG TS", "Fragmented MP4"];

/// String mappings for all `HlsPlaylistType` variants (`HLS_PLAYLIST_TYPE_STRINGS`).
pub const HLS_PLAYLIST_TYPE_STRINGS: [&str; 3] = ["ts", "fmp4", "webvtt"];

/// Default module option values from `vlc_module_begin()` in `hls.c`.
pub const DEFAULT_BASE_URL: &str = "";
pub const DEFAULT_HOST_HTTP: bool = false;
pub const DEFAULT_MAX_MEMORY_KB: i64 = 20_000;
pub const DEFAULT_NUM_SEG: u32 = 0;
pub const DEFAULT_PACE: bool = false;
pub const DEFAULT_LEGACY_CODECS: bool = false;
pub const DEFAULT_SEG_LEN_SEC: i64 = 4;
pub const DEFAULT_MAX_SEG_LEN_SEC: i64 = 0;
pub const DEFAULT_SEG_TYPE: &str = "ts";

/// Convert kilobytes (SI, 1000-byte units as in `hls.h` `BYTES_FROM_KB`) to bytes.
pub const fn bytes_from_kb(kb: i64) -> usize {
    if kb <= 0 {
        0
    } else {
        (kb as usize).saturating_mul(1000)
    }
}

/// Convert bytes to kilobytes (SI, 1000-byte units as in `hls.h` `BYTES_TO_KB`).
pub const fn bytes_to_kb(bytes: usize) -> usize {
    bytes / 1000
}

/// Convert `VlcTick` to floating-point seconds (`secf_from_vlc_tick`).
pub fn secf_from_vlc_tick(tick: VlcTick) -> f64 {
    tick as f64 / CLOCK_FREQ as f64
}

/// HLS playlist container/format type (`enum hls_playlist_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum HlsPlaylistType {
    Ts = 0,
    Mp4 = 1,
    WebVtt = 2,
}

impl HlsPlaylistType {
    /// Parse a playlist type string (`hls_playlist_type_FromString`).
    pub fn parse(s: &str) -> VlcResult<Self> {
        match s {
            "ts" => Ok(Self::Ts),
            "fmp4" => Ok(Self::Mp4),
            "webvtt" => Ok(Self::WebVtt),
            _ => Err(VlcError::NotFound(format!("unknown HLS playlist type: {s}"))),
        }
    }

    pub const fn as_str(self) -> &'static str {
        HLS_PLAYLIST_TYPE_STRINGS[self as usize]
    }

    pub const fn segment_extension(self) -> &'static str {
        match self {
            Self::Ts => "ts",
            Self::Mp4 => "m4s",
            Self::WebVtt => "vtt",
        }
    }

    pub const fn segment_mime(self) -> &'static str {
        match self {
            Self::Ts => "video/MP2T",
            Self::Mp4 => "video/mp4",
            Self::WebVtt => "text/vtt",
        }
    }

    /// Block flag marking a position the playlist can be cut on (`PlaylistCutFlag`).
    pub const fn cut_flag(self) -> Option<u32> {
        match self {
            Self::Ts => Some(BLOCK_FLAG_HEADER),
            // Audio-only MP4 muxes have no iframe to align on, but the mp4 muxer
            // already flags every moof as SYNC in that case.
            Self::Mp4 => Some(MP4_MUX_BLOCK_FLAG_SYNC),
            Self::WebVtt => None,
        }
    }
}

/// Global HLS module configuration (`struct hls_config`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HlsConfig {
    pub base_url: String,
    pub outdir: Option<String>,
    pub max_segments: u32,
    pub pace: bool,
    pub segment_length: VlcTick,
    pub max_segment_length: VlcTick,
    pub max_memory: usize,
    pub preferred_type: HlsPlaylistType,
    pub legacy_codecs: bool,
}

impl HlsConfig {
    /// Whether segments and manifests are stored in memory (`hls_config_IsMemStorageEnabled`).
    pub fn is_mem_storage_enabled(&self) -> bool {
        self.outdir.is_none()
    }
}

/// Startup options corresponding to `sout-hls-*` VLC configuration variables.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HlsStreamOptions {
    pub base_url: String,
    pub host_http: bool,
    pub max_memory_kb: i64,
    pub legacy_codecs: bool,
    pub num_seg: u32,
    pub out_dir: Option<String>,
    pub pace: bool,
    pub seg_len_sec: i64,
    pub max_seg_len_sec: i64,
    pub variants: Option<String>,
    pub seg_type: String,
}

impl Default for HlsStreamOptions {
    fn default() -> Self {
        Self {
            base_url: DEFAULT_BASE_URL.to_string(),
            host_http: DEFAULT_HOST_HTTP,
            max_memory_kb: DEFAULT_MAX_MEMORY_KB,
            legacy_codecs: DEFAULT_LEGACY_CODECS,
            num_seg: DEFAULT_NUM_SEG,
            out_dir: None,
            pace: DEFAULT_PACE,
            seg_len_sec: DEFAULT_SEG_LEN_SEC,
            max_seg_len_sec: DEFAULT_MAX_SEG_LEN_SEC,
            variants: None,
            seg_type: DEFAULT_SEG_TYPE.to_string(),
        }
    }
}

/// Elementary stream descriptor fields consumed by HLS playlist/codec logic (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HlsEsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub bitrate: u32,
    pub profile: i32,
    pub language: Option<String>,
    pub extra: Vec<u8>,
}

impl HlsEsFormat {
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            bitrate: 0,
            profile: -1,
            language: None,
            extra: Vec::new(),
        }
    }

    /// Equivalence check matching `es_format_IsSimilar` semantics for codec deduplication.
    pub fn is_similar(&self, other: &Self) -> bool {
        self.cat == other.cat
            && self.codec == other.codec
            && self.profile == other.profile
            && self.extra == other.extra
    }
}

/// Well-known FourCC constants used by `hls_codec_IsSupported` / `hls_codec_Format`.
pub mod codecs {
    use crate::prelude::VlcFourcc;

    pub const CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
    pub const CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
    pub const CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
    pub const CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
    pub const CODEC_FLAC: VlcFourcc = VlcFourcc::from_bytes(*b"flac");
    pub const CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
    pub const CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
    pub const CODEC_TEXT: VlcFourcc = VlcFourcc::from_bytes(*b"subt");
    pub const CODEC_WEBVTT: VlcFourcc = VlcFourcc::from_bytes(*b"wvtt");
}

/// Check whether an elementary stream codec is supported by the HLS module (`hls_codec_IsSupported`).
pub fn hls_codec_is_supported(fmt: &HlsEsFormat) -> bool {
    matches!(
        fmt.codec,
        codecs::CODEC_H264
            | codecs::CODEC_HEVC
            | codecs::CODEC_MP4A
            | codecs::CODEC_OPUS
            | codecs::CODEC_FLAC
            | codecs::CODEC_A52
            | codecs::CODEC_EAC3
            | codecs::CODEC_TEXT
            | codecs::CODEC_WEBVTT
    )
}

/// Locate the first Annex-B NAL unit inside `extra`.
fn find_first_annexb_nal(extra: &[u8]) -> Option<&[u8]> {
    let mut i = 0;
    let mut start = None;
    while i + 2 < extra.len() {
        let sc_len = if i + 3 < extra.len()
            && extra[i] == 0
            && extra[i + 1] == 0
            && extra[i + 2] == 0
            && extra[i + 3] == 1
        {
            4
        } else if extra[i] == 0 && extra[i + 1] == 0 && extra[i + 2] == 1 {
            3
        } else {
            i += 1;
            continue;
        };

        if let Some(s) = start {
            return Some(&extra[s..i]);
        }
        start = Some(i + sc_len);
        i += sc_len;
    }
    start.map(|s| &extra[s..])
}

/// Format an RFC 6381 codec identifier string (`hls_codec_Format`).
pub fn hls_codec_format(fmt: &HlsEsFormat, legacy_codecs: bool) -> VlcResult<String> {
    match fmt.codec {
        codecs::CODEC_H264 => {
            if let Some(nal) = find_first_annexb_nal(&fmt.extra) {
                let nal_type = nal.first().map(|b| b & 0x1F).unwrap_or(0);
                // H264_NAL_SPS == 7
                if nal_type == 7 && nal.len() >= 4 {
                    return Ok(format!("avc1.{:02X}{:02X}{:02X}", nal[1], nal[2], nal[3]));
                }
            }
            // NAL units aren't provisioned. Codec description will be minimal.
            Ok(String::new())
        }
        codecs::CODEC_HEVC => {
            // Minimal or parsed HEVC identifier (`hvc1` prefix).
            if let Some(nal) = find_first_annexb_nal(&fmt.extra) {
                let nal_type = nal.first().map(|b| (b >> 1) & 0x3F).unwrap_or(0);
                // HEVC_NAL_SPS == 33
                if nal_type == 33 && nal.len() >= 15 {
                    let ptl = &nal[3..];
                    if ptl.len() >= 12 {
                        let space = ["", "A", "B", "C"][(ptl[0] >> 6) as usize];
                        let tier = if (ptl[0] & 0x20) != 0 { 'H' } else { 'L' };
                        let profile_idc = ptl[0] & 0x1F;
                        let compat = u32::from_be_bytes([ptl[1], ptl[2], ptl[3], ptl[4]]).reverse_bits();
                        let constraints = &ptl[5..11];
                        let level_idc = ptl[11];
                        let mut out = format!(
                            "hvc1{space}.{profile_idc}.{compat:X}.{tier}{level_idc}"
                        );
                        for &c in constraints {
                            if c != 0 {
                                let _ = write!(out, ".{c:02x}");
                            }
                        }
                        return Ok(out);
                    }
                }
            }
            Ok("hvc1".to_string())
        }
        codecs::CODEC_MP4A => {
            let aot = if fmt.profile == -1 {
                2u32
            } else {
                (fmt.profile as u32).saturating_add(1)
            };
            Ok(format!("mp4a.40.{aot:02x}"))
        }
        codecs::CODEC_OPUS => Ok(if legacy_codecs { "opus" } else { "Opus" }.to_string()),
        codecs::CODEC_FLAC => Ok(if legacy_codecs { "flac" } else { "fLaC" }.to_string()),
        codecs::CODEC_A52 => Ok("ac-3".to_string()),
        codecs::CODEC_EAC3 => Ok("ec-3".to_string()),
        codecs::CODEC_TEXT | codecs::CODEC_WEBVTT => Ok("wvtt".to_string()),
        _ => Err(VlcError::Unsupported(format!(
            "unsupported HLS codec: {}",
            fmt.codec
        ))),
    }
}

/// ISO 639 language entry returned by `find_iso639`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Iso639Lang {
    pub eng_name: &'static str,
    pub iso639_1: &'static str,
    pub iso639_2t: &'static str,
    pub iso639_2b: &'static str,
}

const ISO639_TABLE: &[Iso639Lang] = &[
    Iso639Lang { eng_name: "English", iso639_1: "en", iso639_2t: "eng", iso639_2b: "eng" },
    Iso639Lang { eng_name: "French", iso639_1: "fr", iso639_2t: "fra", iso639_2b: "fre" },
    Iso639Lang { eng_name: "German", iso639_1: "de", iso639_2t: "deu", iso639_2b: "ger" },
    Iso639Lang { eng_name: "Spanish", iso639_1: "es", iso639_2t: "spa", iso639_2b: "spa" },
    Iso639Lang { eng_name: "Italian", iso639_1: "it", iso639_2t: "ita", iso639_2b: "ita" },
    Iso639Lang { eng_name: "Portuguese", iso639_1: "pt", iso639_2t: "por", iso639_2b: "por" },
    Iso639Lang { eng_name: "Russian", iso639_1: "ru", iso639_2t: "rus", iso639_2b: "rus" },
    Iso639Lang { eng_name: "Japanese", iso639_1: "ja", iso639_2t: "jpn", iso639_2b: "jpn" },
    Iso639Lang { eng_name: "Chinese", iso639_1: "zh", iso639_2t: "zho", iso639_2b: "chi" },
    Iso639Lang { eng_name: "Korean", iso639_1: "ko", iso639_2t: "kor", iso639_2b: "kor" },
    Iso639Lang { eng_name: "Arabic", iso639_1: "ar", iso639_2t: "ara", iso639_2b: "ara" },
    Iso639Lang { eng_name: "Dutch", iso639_1: "nl", iso639_2t: "nld", iso639_2b: "dut" },
    Iso639Lang { eng_name: "Polish", iso639_1: "pl", iso639_2t: "pol", iso639_2b: "pol" },
    Iso639Lang { eng_name: "Swedish", iso639_1: "sv", iso639_2t: "swe", iso639_2b: "swe" },
    Iso639Lang { eng_name: "Turkish", iso639_1: "tr", iso639_2t: "tur", iso639_2b: "tur" },
    Iso639Lang { eng_name: "Undetermined", iso639_1: "", iso639_2t: "und", iso639_2b: "und" },
];

/// Look up an ISO 639-1 or ISO 639-2 language code (`vlc_find_iso639`).
pub fn find_iso639(code: &str) -> Option<&'static Iso639Lang> {
    let lower = code.trim().to_ascii_lowercase();
    ISO639_TABLE.iter().find(|lang| {
        (!lang.iso639_1.is_empty() && lang.iso639_1 == lower)
            || lang.iso639_2t == lower
            || lang.iso639_2b == lower
            || lang.eng_name.eq_ignore_ascii_case(&lower)
    })
}

/// Chain of muxed frames (`hls_block_chain_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HlsBlockChain {
    pub blocks: Vec<VlcFrame>,
    pub length: VlcTick,
    pub last_header_idx: Option<usize>,
}

impl HlsBlockChain {
    pub fn new() -> Self {
        Self::default()
    }

    /// Reset the chain (`hls_block_chain_Reset`).
    pub fn reset(&mut self) {
        self.blocks.clear();
        self.length = 0;
        self.last_header_idx = None;
    }

    /// Total byte size of all blocks in the chain (`block_ChainProperties`).
    pub fn total_bytes(&self) -> usize {
        self.blocks.iter().map(|b| b.data.len()).sum()
    }

    /// Total duration of all blocks in the chain.
    pub fn total_length(&self) -> VlcTick {
        self.blocks.iter().map(|b| b.length).sum()
    }

    /// Append a sequence of blocks and update `length` and `last_header_idx`.
    pub fn append_blocks(&mut self, blocks: Vec<VlcFrame>, duration: VlcTick) {
        let base = self.blocks.len();
        for (offset, blk) in blocks.iter().enumerate() {
            if (blk.flags & BLOCK_FLAG_HEADER) != 0 {
                self.last_header_idx = Some(base + offset);
            }
        }
        self.blocks.extend(blocks);
        self.length += duration;
    }
}

/// Point where an A/V segment can legally end (`hls_cut_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct HlsCut {
    /// Inclusive index of the last frame to include in the extracted segment.
    pub last: Option<usize>,
    pub length: VlcTick,
}

/// Determine where to cut an MPEG-TS segment (`CutTsSegment`).
pub fn cut_ts_segment(
    muxed_output: &HlsBlockChain,
    min_length: VlcTick,
    max_length: VlcTick,
) -> HlsCut {
    let mut iframe_cut = HlsCut::default();
    let mut prev: Option<usize> = None;
    let mut total: VlcTick = 0;

    for (idx, it) in muxed_output.blocks.iter().enumerate() {
        if prev.is_some() && (it.flags & BLOCK_FLAG_HEADER) != 0 {
            if total >= min_length {
                return HlsCut {
                    last: prev,
                    length: total,
                };
            }
            iframe_cut = HlsCut {
                last: prev,
                length: total,
            };
        }

        if total + it.length > max_length {
            break;
        }

        total += it.length;
        prev = Some(idx);
    }

    if iframe_cut.last.is_some() {
        iframe_cut
    } else {
        HlsCut {
            last: prev,
            length: total,
        }
    }
}

/// Determine where to cut a fragmented MP4 segment (`CutMP4Segment`).
pub fn cut_mp4_segment(
    muxed_output: &HlsBlockChain,
    min_length: VlcTick,
    max_length: VlcTick,
) -> HlsCut {
    let mut aligned_cut = HlsCut::default();
    let mut moof_cut = HlsCut::default();
    let mut prev: Option<usize> = None;
    let mut total: VlcTick = 0;

    for (idx, it) in muxed_output.blocks.iter().enumerate() {
        if prev.is_some() && (it.flags & MP4_MUX_BLOCK_FLAG_SYNC) != 0 {
            if total >= min_length {
                return HlsCut {
                    last: prev,
                    length: total,
                };
            }
            aligned_cut = HlsCut {
                last: prev,
                length: total,
            };
        }
        if prev.is_some() && (it.flags & MP4_MUX_BLOCK_FLAG_BOUNDARY) != 0 {
            moof_cut = HlsCut {
                last: prev,
                length: total,
            };
        }

        if total + it.length > max_length {
            break;
        }

        total += it.length;
        prev = Some(idx);
    }

    // Prioritize aligned cuts, align on the MP4 MOOF box otherwise, and cut
    // anywhere worst case.
    if aligned_cut.last.is_some() {
        aligned_cut
    } else if moof_cut.last.is_some() {
        moof_cut
    } else {
        HlsCut {
            last: prev,
            length: total,
        }
    }
}

/// Extract an audio/video segment from `muxed_output` (`ExtractAVSegment`).
pub fn extract_av_segment(
    playlist_type: HlsPlaylistType,
    muxed_output: &mut HlsBlockChain,
    min_length: VlcTick,
    max_length: VlcTick,
) -> HlsBlockChain {
    let cut = match playlist_type {
        HlsPlaylistType::Ts => cut_ts_segment(muxed_output, min_length, max_length),
        HlsPlaylistType::Mp4 => cut_mp4_segment(muxed_output, min_length, max_length),
        HlsPlaylistType::WebVtt => {
            // Unreachable for A/V extraction; return empty chain safely.
            return HlsBlockChain::new();
        }
    };

    if let Some(last_idx) = cut.last {
        let split_at = last_idx + 1;
        let remaining = muxed_output.blocks.split_off(split_at);
        let extracted_blocks = std::mem::replace(&mut muxed_output.blocks, remaining);
        muxed_output.length -= cut.length;
        if muxed_output.blocks.is_empty() {
            muxed_output.last_header_idx = None;
        } else {
            muxed_output.last_header_idx = muxed_output
                .blocks
                .iter()
                .rposition(|b| (b.flags & BLOCK_FLAG_HEADER) != 0);
        }

        HlsBlockChain {
            blocks: extracted_blocks,
            length: cut.length,
            last_header_idx: None,
        }
    } else {
        // Nothing usable to cut on: emit whatever we hold as a single segment.
        let extracted_blocks = std::mem::take(&mut muxed_output.blocks);
        muxed_output.reset();
        HlsBlockChain {
            blocks: extracted_blocks,
            length: cut.length,
            last_header_idx: None,
        }
    }
}

/// Extract a WebVTT subtitle segment from `muxed_output` (`ExtractSubtitleSegment`).
pub fn extract_subtitle_segment(
    muxed_output: &mut HlsBlockChain,
    segment_length: VlcTick,
) -> HlsBlockChain {
    let mut split_at: Option<usize> = None;
    for idx in 0..muxed_output.blocks.len() {
        if idx + 1 < muxed_output.blocks.len()
            && (muxed_output.blocks[idx + 1].flags & BLOCK_FLAG_HEADER) != 0
        {
            split_at = Some(idx + 1);
            break;
        }
        muxed_output.length -= muxed_output.blocks[idx].length;
    }

    if let Some(split) = split_at {
        let remaining = muxed_output.blocks.split_off(split);
        let extracted = std::mem::replace(&mut muxed_output.blocks, remaining);
        muxed_output.last_header_idx = Some(0);
        HlsBlockChain {
            blocks: extracted,
            length: segment_length,
            last_header_idx: None,
        }
    } else {
        let extracted = std::mem::take(&mut muxed_output.blocks);
        muxed_output.reset();
        HlsBlockChain {
            blocks: extracted,
            length: segment_length,
            last_header_idx: None,
        }
    }
}

/// Prepend CMAF `styp` (24 bytes) and `sidx` (52 bytes) boxes to an MP4 segment (`PrependSegmentBoxes`).
pub fn prepend_segment_boxes(
    segment: &mut HlsBlockChain,
    earliest_pts: VlcTick,
    referenced_size: usize,
) {
    if segment.blocks.is_empty() {
        return;
    }

    debug_assert!(referenced_size <= 0x7FFF_FFFF);
    debug_assert!(segment.length >= 0 && segment.length <= u32::MAX as i64);

    let mut styp_data = Vec::with_capacity(HLS_STYP_SIZE);
    styp_data.extend_from_slice(&(HLS_STYP_SIZE as u32).to_be_bytes());
    styp_data.extend_from_slice(b"styp");
    styp_data.extend_from_slice(b"msdh"); // major brand
    styp_data.extend_from_slice(&0u32.to_be_bytes()); // minor version
    styp_data.extend_from_slice(b"msdh"); // compatible brand
    styp_data.extend_from_slice(b"msix"); // compatible brand

    let mut sidx_data = Vec::with_capacity(HLS_SIDX_SIZE);
    sidx_data.extend_from_slice(&(HLS_SIDX_SIZE as u32).to_be_bytes());
    sidx_data.extend_from_slice(b"sidx");
    sidx_data.extend_from_slice(&(1u32 << 24).to_be_bytes()); // version 1, flags 0
    sidx_data.extend_from_slice(&1u32.to_be_bytes()); // reference_id (first track)
    sidx_data.extend_from_slice(&(CLOCK_FREQ as u32).to_be_bytes()); // timescale
    sidx_data.extend_from_slice(&(earliest_pts.max(0) as u64).to_be_bytes()); // earliest_presentation_time
    sidx_data.extend_from_slice(&0u64.to_be_bytes()); // first_offset
    sidx_data.extend_from_slice(&0u16.to_be_bytes()); // reserved
    sidx_data.extend_from_slice(&1u16.to_be_bytes()); // reference_count
    sidx_data.extend_from_slice(&(referenced_size as u32).to_be_bytes()); // reference_type(0) | referenced_size
    sidx_data.extend_from_slice(&(segment.length.max(0) as u32).to_be_bytes()); // subsegment_duration
    sidx_data.extend_from_slice(&0x8000_0000u32.to_be_bytes()); // starts_with_SAP=1, SAP_type=0

    let inherited_flags =
        segment.blocks[0].flags & (MP4_MUX_BLOCK_FLAG_SYNC | MP4_MUX_BLOCK_FLAG_BOUNDARY);

    let mut styp_frame = VlcFrame::new(styp_data);
    styp_frame.flags |= inherited_flags;
    let sidx_frame = VlcFrame::new(sidx_data);

    let mut prefixed = Vec::with_capacity(segment.blocks.len() + 2);
    prefixed.push(styp_frame);
    prefixed.push(sidx_frame);
    prefixed.append(&mut segment.blocks);
    segment.blocks = prefixed;
}

/// Extract leading `BLOCK_FLAG_HEADER` frames as an initialization section (`block_ChainExtractInitSection`).
pub fn block_chain_extract_init_section(chain: Vec<VlcFrame>) -> (Vec<VlcFrame>, Vec<VlcFrame>) {
    let split_idx = chain
        .iter()
        .position(|b| (b.flags & BLOCK_FLAG_HEADER) == 0)
        .unwrap_or(chain.len());

    let mut rest = chain;
    let remainder = rest.split_off(split_idx);
    (rest, remainder)
}

/// Storage unit holding manifest, init-section, or segment bytes (`struct hls_storage`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HlsStorage {
    pub name: String,
    pub mime: String,
    pub data: Vec<u8>,
}

impl HlsStorage {
    /// Construct storage from raw bytes (`hls_storage_FromBytes`).
    pub fn from_bytes(
        data: Vec<u8>,
        name: impl Into<String>,
        mime: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            mime: mime.into(),
            data,
        }
    }

    /// Construct storage by concatenating a chain of frames (`hls_storage_FromBlocks`).
    pub fn from_blocks(
        blocks: &[VlcFrame],
        name: impl Into<String>,
        mime: impl Into<String>,
    ) -> Self {
        let total: usize = blocks.iter().map(|b| b.data.len()).sum();
        let mut data = Vec::with_capacity(total);
        for b in blocks {
            data.extend_from_slice(&b.data);
        }
        Self {
            name: name.into(),
            mime: mime.into(),
            data,
        }
    }

    pub fn size(&self) -> usize {
        self.data.len()
    }

    pub fn get_content(&self) -> &[u8] {
        &self.data
    }
}

/// HTTP response produced by `http_callback` (`HTTPCallback`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HttpAnswer {
    pub status: u16,
    pub content_type: String,
    pub cache_control: String,
    pub connection_close: bool,
    pub content_length: usize,
    pub body: Vec<u8>,
}

/// Serve an `HlsStorage` asset over HTTP (`HTTPCallback`).
pub fn http_callback(storage: Option<&HlsStorage>, request_has_connection: bool) -> HttpAnswer {
    match storage {
        Some(st) => HttpAnswer {
            status: 200,
            content_type: st.mime.clone(),
            cache_control: "no-cache".to_string(),
            connection_close: request_has_connection,
            content_length: st.data.len(),
            body: st.data.clone(),
        },
        None => HttpAnswer {
            status: 500,
            content_type: "application/octet-stream".to_string(),
            cache_control: "no-cache".to_string(),
            connection_close: request_has_connection,
            content_length: 0,
            body: Vec::new(),
        },
    }
}

/// Completed media segment (`hls_segment_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HlsSegment {
    pub url: String,
    pub id: u32,
    pub length: VlcTick,
    pub storage: HlsStorage,
}

/// Bounded or unbounded queue of completed segments (`hls_segment_queue_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HlsSegmentQueue {
    pub playlist_id: u32,
    pub total_segments: u32,
    pub file_extension: &'static str,
    pub mime: &'static str,
    pub segments: VecDeque<HlsSegment>,
}

impl HlsSegmentQueue {
    pub fn new(playlist_id: u32, playlist_type: HlsPlaylistType) -> Self {
        Self {
            playlist_id,
            total_segments: 0,
            file_extension: playlist_type.segment_extension(),
            mime: playlist_type.segment_mime(),
            segments: VecDeque::new(),
        }
    }

    pub fn first(&self) -> Option<&HlsSegment> {
        self.segments.front()
    }

    pub fn is_at_max_capacity(&self, config: &HlsConfig) -> bool {
        config.max_segments != 0 && config.max_segments <= self.total_segments
    }

    /// Push a new segment, popping the oldest one if at max capacity (`hls_segment_queue_NewSegment`).
    pub fn new_segment(
        &mut self,
        content: &[VlcFrame],
        length: VlcTick,
        config: &HlsConfig,
    ) -> VlcResult<Option<usize>> {
        let id = self.total_segments;
        let url = format!(
            "{}/playlist-{}-{}.{}",
            config.base_url, self.playlist_id, id, self.file_extension
        );
        let rel_name = url
            .get(config.base_url.len().saturating_add(1)..)
            .unwrap_or(&url)
            .to_string();
        let storage = HlsStorage::from_blocks(content, rel_name, self.mime);

        let mut evicted_bytes = None;
        if self.is_at_max_capacity(config) {
            if let Some(old) = self.segments.pop_front() {
                evicted_bytes = Some(old.storage.size());
            }
        }

        self.total_segments = self.total_segments.saturating_add(1);
        self.segments.push_back(HlsSegment {
            url,
            id,
            length,
            storage,
        });
        Ok(evicted_bytes)
    }
}

/// Elementary stream track bound to an HLS playlist (`hls_track_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HlsTrack {
    pub id: usize,
    pub es_id: String,
    pub fmt: HlsEsFormat,
}

/// Single HLS playlist (`hls_playlist_t` in RFC 8216 section 4).
#[derive(Debug, Clone, PartialEq)]
pub struct HlsPlaylist {
    pub id: u32,
    pub playlist_type: HlsPlaylistType,
    pub tracks: Vec<HlsTrack>,
    pub video_track_count: u32,
    pub muxed_output: HlsBlockChain,
    pub segments: HlsSegmentQueue,
    pub url: String,
    pub name: String,
    pub manifest: Option<HlsStorage>,
    pub init_section: Option<HlsStorage>,
    pub init_section_url: String,
    pub init_buff: Vec<VlcFrame>,
    pub ended: bool,
    pub ended_at: VlcTick,
    pub muxed_duration: VlcTick,
    pub last_sub_stream_update: VlcTick,
}

impl HlsPlaylist {
    fn format_playlist_url(base_url: &str, id: u32, file_type: &str) -> String {
        format!("{base_url}/playlist-{id}-{file_type}")
    }

    /// Create a new playlist (`CreatePlaylist`).
    pub fn new(id: u32, playlist_type: HlsPlaylistType, config: &HlsConfig) -> VlcResult<Self> {
        let url = Self::format_playlist_url(&config.base_url, id, "manifest.m3u8");
        let init_section_url = Self::format_playlist_url(&config.base_url, id, "init.mp4");
        let name = url
            .get(config.base_url.len().saturating_add(1)..)
            .unwrap_or(&url)
            .to_string();

        let mut playlist = Self {
            id,
            playlist_type,
            tracks: Vec::new(),
            video_track_count: 0,
            muxed_output: HlsBlockChain::new(),
            segments: HlsSegmentQueue::new(id, playlist_type),
            url,
            name,
            manifest: None,
            init_section: None,
            init_section_url,
            init_buff: Vec::new(),
            ended: false,
            ended_at: VLC_TICK_INVALID,
            muxed_duration: 0,
            last_sub_stream_update: VLC_TICK_INVALID,
        };
        playlist.update_manifest(config)?;
        Ok(playlist)
    }

    /// Generate the playlist media manifest (`GeneratePlaylistManifest`).
    pub fn generate_manifest(&self, config: &HlsConfig) -> HlsStorage {
        let mut out = String::new();
        out.push_str("#EXTM3U\n");

        let seg_duration = secf_from_vlc_tick(config.max_segment_length);
        let _ = writeln!(out, "#EXT-X-TARGETDURATION:{seg_duration:.0}");
        // First version adding CMAF fragments support.
        out.push_str("#EXT-X-VERSION:7\n");

        let will_destroy_segments = config.max_segments != 0;
        if self.ended {
            out.push_str("#EXT-X-PLAYLIST-TYPE:VOD\n");
        } else if !will_destroy_segments {
            out.push_str("#EXT-X-PLAYLIST-TYPE:EVENT\n");
        }

        let first_seq = self.segments.first().map(|s| s.id).unwrap_or(0);
        let _ = writeln!(out, "#EXT-X-MEDIA-SEQUENCE:{first_seq}");

        if self.init_section.is_some() {
            let _ = writeln!(out, "#EXT-X-MAP:URI=\"{}\"", self.init_section_url);
        }

        for segment in &self.segments.segments {
            let _ = writeln!(out, "#EXTINF:{:.2},", secf_from_vlc_tick(segment.length));
            let _ = writeln!(out, "{}", segment.url);
        }

        if self.ended {
            out.push_str("#EXT-X-ENDLIST\n");
        }

        HlsStorage::from_bytes(
            out.into_bytes(),
            self.name.clone(),
            "application/vnd.apple.mpegurl",
        )
    }

    /// Refresh the stored manifest (`UpdatePlaylistManifest`).
    pub fn update_manifest(&mut self, config: &HlsConfig) -> VlcResult<()> {
        let manifest = self.generate_manifest(config);
        self.manifest = Some(manifest);
        Ok(())
    }

    /// Check whether at least one full segment is ready to be cut (`IsSegmentReady`).
    pub fn is_segment_ready(&self, min_length: VlcTick, max_length: VlcTick) -> bool {
        let buf = &self.muxed_output;

        // The subtitle header outputs one header per segment. Wait until we
        // receive the next header before considering the current segment finished.
        if self.playlist_type == HlsPlaylistType::WebVtt {
            return match buf.last_header_idx {
                Some(idx) => idx != 0,
                None => !buf.blocks.is_empty(),
            };
        }

        if max_length == min_length {
            return buf.length >= min_length;
        }

        if buf.length >= max_length {
            return true;
        }

        let Some(cut_flag) = self.playlist_type.cut_flag() else {
            return false;
        };

        let mut total: VlcTick = 0;
        for blk in &buf.blocks {
            if total >= min_length && (blk.flags & cut_flag) != 0 {
                return true;
            }
            total += blk.length;
        }
        false
    }

    /// Check whether a segment starts with a synchronization frame (`IsSegmentSelfDecodable`).
    pub fn is_segment_self_decodable(&self, segment: &HlsBlockChain) -> bool {
        let Some(first) = segment.blocks.first() else {
            return false;
        };

        if self.video_track_count == 0 {
            return true;
        }

        match self.playlist_type {
            HlsPlaylistType::Ts => (first.flags & BLOCK_FLAG_HEADER) != 0,
            HlsPlaylistType::Mp4 => (first.flags & MP4_MUX_BLOCK_FLAG_SYNC) != 0,
            HlsPlaylistType::WebVtt => true,
        }
    }

    /// Extract the next segment according to playlist type and draining state (`ExtractSegment`).
    pub fn extract_segment(&mut self, config: &HlsConfig) -> HlsBlockChain {
        let min_length = config.segment_length;
        let max_length = config.max_segment_length;
        match self.playlist_type {
            HlsPlaylistType::WebVtt => {
                extract_subtitle_segment(&mut self.muxed_output, min_length)
            }
            HlsPlaylistType::Mp4 | HlsPlaylistType::Ts => {
                // Draining: the last segment does not need to take care of the
                // next one being I-frame padded.
                if self.ended && self.muxed_output.length <= max_length {
                    let seg = HlsBlockChain {
                        blocks: std::mem::take(&mut self.muxed_output.blocks),
                        length: self.muxed_output.length,
                        last_header_idx: None,
                    };
                    self.muxed_output.reset();
                    seg
                } else {
                    extract_av_segment(
                        self.playlist_type,
                        &mut self.muxed_output,
                        min_length,
                        max_length,
                    )
                }
            }
        }
    }

    /// Replace the CMAF MP4 initialization section (`ReplaceInitSection`).
    pub fn replace_init_section(&mut self, content: Vec<VlcFrame>, config: &HlsConfig) {
        let section_name = self
            .init_section_url
            .get(config.base_url.len().saturating_add(1)..)
            .unwrap_or(&self.init_section_url)
            .to_string();
        let storage = HlsStorage::from_blocks(&content, section_name, "video/mp4");
        self.init_section = Some(storage);
    }

    /// Accumulate leading MP4 init header frames until non-header data arrives (`PlaylistExtractInitSection`).
    pub fn extract_init_section(
        &mut self,
        blocks: Vec<VlcFrame>,
        config: &HlsConfig,
    ) -> Vec<VlcFrame> {
        let (init, remaining) = block_chain_extract_init_section(blocks);
        if !init.is_empty() {
            self.init_buff.extend(init);
        } else if !self.init_buff.is_empty() {
            let init_frames = std::mem::take(&mut self.init_buff);
            self.replace_init_section(init_frames, config);
        }
        remaining
    }

    /// Write muxed blocks into the playlist buffer (`PlaylistWriteMuxedOutput`).
    pub fn write_muxed_output(
        &mut self,
        mut blocks: Vec<VlcFrame>,
        output_duration: VlcTick,
        config: &HlsConfig,
    ) {
        if self.playlist_type == HlsPlaylistType::Mp4 {
            blocks = self.extract_init_section(blocks, config);
        }

        if blocks.is_empty() {
            return;
        }

        self.muxed_output.append_blocks(blocks, output_duration);
    }
}

/// Variant stream mapping (`struct hls_variant_stream_map`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HlsVariantStreamMap {
    pub es_list: Vec<String>,
    pub playlist_id: Option<u32>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum MapParserState {
    MapBegin,
    NewEsId,
    BuildEsId,
    MapEnd,
}

fn is_valid_esid_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '/'
}

/// Parse `"{id1,id2},{id3,id4},..."` into variant stream maps (`hls_variant_maps_Parse`).
pub fn hls_variant_maps_parse(input: &str) -> VlcResult<Vec<HlsVariantStreamMap>> {
    let mut maps = Vec::new();
    let mut current_es_list: Vec<String> = Vec::new();
    let mut current_esid = String::new();
    let mut state = MapParserState::MapBegin;

    for c in input.chars() {
        if c == ' ' || c == '\t' {
            continue;
        }

        match state {
            MapParserState::MapBegin => {
                if c != '{' {
                    return Err(VlcError::InvalidArg(format!(
                        "expected '{{' in variant map, found '{c}'"
                    )));
                }
                current_es_list.clear();
                state = MapParserState::NewEsId;
            }
            MapParserState::NewEsId => {
                if !is_valid_esid_char(c) {
                    return Err(VlcError::InvalidArg(format!(
                        "invalid ES ID start char '{c}' in variant map"
                    )));
                }
                current_esid.clear();
                current_esid.push(c);
                state = MapParserState::BuildEsId;
            }
            MapParserState::BuildEsId => {
                if c == ',' {
                    current_es_list.push(std::mem::take(&mut current_esid));
                    state = MapParserState::NewEsId;
                } else if c == '}' {
                    current_es_list.push(std::mem::take(&mut current_esid));
                    maps.push(HlsVariantStreamMap {
                        es_list: std::mem::take(&mut current_es_list),
                        playlist_id: None,
                    });
                    state = MapParserState::MapEnd;
                } else if is_valid_esid_char(c) {
                    current_esid.push(c);
                } else {
                    return Err(VlcError::InvalidArg(format!(
                        "invalid ES ID char '{c}' in variant map"
                    )));
                }
            }
            MapParserState::MapEnd => {
                if c == ',' {
                    state = MapParserState::MapBegin;
                } else {
                    return Err(VlcError::InvalidArg(format!(
                        "expected ',' after '}}' in variant map, found '{c}'"
                    )));
                }
            }
        }
    }

    if state == MapParserState::MapEnd {
        Ok(maps)
    } else {
        Err(VlcError::InvalidArg(
            "incomplete variant stream map syntax".to_string(),
        ))
    }
}

/// Control query enum (`SOUT_STREAM_IS_SYNCHRONOUS`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SoutStreamQuery {
    IsSynchronous,
}

/// HLS stream output state machine (`sout_stream_sys_t`).
#[derive(Debug, Clone)]
pub struct HlsSoutStream {
    pub config: HlsConfig,
    pub variant_stream_maps: Vec<HlsVariantStreamMap>,
    pub http_enabled: bool,
    pub main_manifest_url: Option<String>,
    pub variant_playlists: Vec<HlsPlaylist>,
    pub media_playlists: Vec<HlsPlaylist>,
    pub playlist_created_count: u32,
    pub manifest: Option<HlsStorage>,
    pub elapsed_stream_time: VlcTick,
    pub first_pcr: VlcTick,
    pub current_memory_cached: usize,
    next_track_id: usize,
    pub last_warnings: Vec<String>,
}

impl HlsSoutStream {
    /// Open and validate an HLS stream output instance (`Open`).
    pub fn open(opts: &HlsStreamOptions) -> VlcResult<Self> {
        let mut segment_length = vlc_tick_from_sec(opts.seg_len_sec);
        let mut max_segment_length = vlc_tick_from_sec(opts.max_seg_len_sec);
        let mut warnings = Vec::new();

        if segment_length <= 0 {
            segment_length = vlc_tick_from_sec(DEFAULT_SEG_LEN_SEC);
        }
        if max_segment_length < segment_length {
            if max_segment_length != 0 {
                warnings.push(format!(
                    "\"{}max-seg-len\" is smaller than \"{}seg-len\"; using the target as the cap",
                    SOUT_CFG_PREFIX, SOUT_CFG_PREFIX
                ));
            }
            max_segment_length = segment_length;
        }

        let preferred_type = HlsPlaylistType::parse(&opts.seg_type)
            .map_err(|_| VlcError::NotFound("Invalid segment type".to_string()))?;
        if preferred_type == HlsPlaylistType::WebVtt {
            return Err(VlcError::NotFound("Invalid segment type".to_string()));
        }

        let variants_raw = opts.variants.as_deref().filter(|s| !s.is_empty()).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "At least one variant mapping needs to be specified with the \"{}variants\" option",
                SOUT_CFG_PREFIX
            ))
        })?;
        let variant_stream_maps = hls_variant_maps_parse(variants_raw)?;

        let outdir = opts.out_dir.as_ref().filter(|s| !s.is_empty()).cloned();
        if !opts.host_http && outdir.is_none() {
            return Err(VlcError::InvalidArg(format!(
                "No output directory specified. See \"{}out-dir\"",
                SOUT_CFG_PREFIX
            )));
        }

        let main_manifest_url = if opts.host_http {
            Some(format!("{}/stream.m3u8", opts.base_url))
        } else {
            None
        };

        let config = HlsConfig {
            base_url: opts.base_url.clone(),
            outdir,
            max_segments: opts.num_seg,
            pace: opts.pace,
            segment_length,
            max_segment_length,
            max_memory: bytes_from_kb(opts.max_memory_kb),
            preferred_type,
            legacy_codecs: opts.legacy_codecs,
        };

        Ok(Self {
            config,
            variant_stream_maps,
            http_enabled: opts.host_http,
            main_manifest_url,
            variant_playlists: Vec::new(),
            media_playlists: Vec::new(),
            playlist_created_count: 0,
            manifest: None,
            elapsed_stream_time: 0,
            first_pcr: VLC_TICK_INVALID,
            current_memory_cached: 0,
            next_track_id: 1,
            last_warnings: warnings,
        })
    }

    fn find_playlist_by_id(&self, id: u32) -> Option<&HlsPlaylist> {
        self.variant_playlists
            .iter()
            .chain(self.media_playlists.iter())
            .find(|p| p.id == id)
    }

    fn find_playlist_by_id_mut(&mut self, id: u32) -> Option<&mut HlsPlaylist> {
        if let Some(p) = self.variant_playlists.iter_mut().find(|p| p.id == id) {
            return Some(p);
        }
        self.media_playlists.iter_mut().find(|p| p.id == id)
    }

    fn category_track_type(cat: EsCategory) -> Option<&'static str> {
        match cat {
            EsCategory::Video => Some("VIDEO"),
            EsCategory::Audio => Some("AUDIO"),
            EsCategory::Spu => Some("SUBTITLES"),
            _ => None,
        }
    }

    fn category_group_id(cat: EsCategory) -> Option<&'static str> {
        match cat {
            EsCategory::Video => Some("video"),
            EsCategory::Audio => Some("audio"),
            EsCategory::Spu => Some("subtitles"),
            _ => None,
        }
    }

    fn has_media_rendition(&self, cat: EsCategory) -> bool {
        self.media_playlists
            .iter()
            .filter(|p| !p.ended)
            .any(|p| p.tracks.first().is_some_and(|t| t.fmt.cat == cat))
    }

    /// Generate comma-separated `CODECS` list for a variant playlist (`GeneratePlaylistCodecInfo`).
    pub fn generate_playlist_codec_info(&self, playlist: &HlsPlaylist) -> VlcResult<String> {
        let mut described: Vec<&HlsEsFormat> = Vec::new();
        let mut out = String::new();

        for track in &playlist.tracks {
            if described.iter().any(|d| d.is_similar(&track.fmt)) {
                continue;
            }
            let codec_str = hls_codec_format(&track.fmt, self.config.legacy_codecs)?;
            if !out.is_empty() {
                out.push(',');
            }
            out.push_str(&codec_str);
            described.push(&track.fmt);
        }

        for media in self.media_playlists.iter().filter(|m| !m.ended) {
            let Some(track) = media.tracks.first() else {
                continue;
            };
            if described.iter().any(|d| d.is_similar(&track.fmt)) {
                continue;
            }
            let codec_str = hls_codec_format(&track.fmt, self.config.legacy_codecs)?;
            if !out.is_empty() {
                out.push(',');
            }
            out.push_str(&codec_str);
            described.push(&track.fmt);
        }

        Ok(out)
    }

    /// Generate the master/main multivariant playlist manifest (`GenerateMainManifest`).
    pub fn generate_main_manifest(&self) -> VlcResult<HlsStorage> {
        let mut out = String::new();
        out.push_str("#EXTM3U\n");

        // At most one rendition per group may be DEFAULT (RFC 8216 4.3.4.1).
        let mut audio_default_set = false;
        let mut spu_default_set = false;

        for playlist in self.media_playlists.iter().filter(|p| !p.ended) {
            let Some(track) = playlist.tracks.first() else {
                continue;
            };
            let fmt = &track.fmt;
            let track_type = Self::category_track_type(fmt.cat).ok_or_else(|| {
                VlcError::InvalidArg("media rendition has unsupported ES category".to_string())
            })?;
            let group_id = Self::category_group_id(fmt.cat).ok_or_else(|| {
                VlcError::InvalidArg("media rendition has unsupported ES category".to_string())
            })?;

            out.push_str("#EXT-X-MEDIA");
            let mut first = true;
            let mut add_attr = |attr: &str| {
                out.push(if first { ':' } else { ',' });
                out.push_str(attr);
                first = false;
            };

            add_attr(&format!("TYPE={track_type}"));
            add_attr(&format!("GROUP-ID=\"{group_id}\""));

            if fmt.cat == EsCategory::Audio {
                if !audio_default_set {
                    add_attr("DEFAULT=YES");
                    audio_default_set = true;
                }
                add_attr("AUTOSELECT=YES");
            } else if fmt.cat == EsCategory::Spu {
                if !spu_default_set {
                    add_attr("DEFAULT=YES");
                    spu_default_set = true;
                }
                add_attr("AUTOSELECT=YES");
            }

            if let Some(lang) = fmt.language.as_deref().and_then(find_iso639) {
                add_attr(&format!("NAME=\"{}\"", lang.eng_name));
                let code3: String = lang.iso639_2t.chars().take(3).collect();
                add_attr(&format!("LANGUAGE=\"{code3}\""));
            } else {
                add_attr(&format!("NAME=\"{}\"", track.es_id));
            }

            add_attr(&format!("URI=\"{}\"", playlist.url));
            out.push('\n');
        }

        for playlist in self.variant_playlists.iter().filter(|p| !p.ended) {
            let bandwidth: u32 = playlist
                .tracks
                .iter()
                .map(|t| t.fmt.bitrate)
                .fold(0u32, u32::saturating_add);
            let codecs = self.generate_playlist_codec_info(playlist)?;

            out.push_str("#EXT-X-STREAM-INF");
            let mut first = true;
            let mut add_attr = |attr: &str| {
                out.push(if first { ':' } else { ',' });
                out.push_str(attr);
                first = false;
            };

            add_attr(&format!("BANDWIDTH={bandwidth}"));
            add_attr(&format!("CODECS=\"{codecs}\""));

            if self.has_media_rendition(EsCategory::Video) {
                add_attr("VIDEO=\"video\"");
            }
            if self.has_media_rendition(EsCategory::Audio) {
                add_attr("AUDIO=\"audio\"");
            }
            if self.has_media_rendition(EsCategory::Spu) {
                add_attr("SUBTITLES=\"subtitles\"");
            }
            out.push('\n');

            let _ = writeln!(out, "{}", playlist.url);
        }

        Ok(HlsStorage::from_bytes(
            out.into_bytes(),
            "index.m3u8",
            "application/vnd.apple.mpegurl",
        ))
    }

    /// Regenerate and store the master manifest (`UpdateMainManifest`).
    pub fn update_main_manifest(&mut self) -> VlcResult<()> {
        let new_manifest = self.generate_main_manifest()?;
        self.manifest = Some(new_manifest);
        Ok(())
    }

    /// Add an elementary stream to the appropriate variant or media playlist (`Add`).
    pub fn add(&mut self, fmt: HlsEsFormat, es_id: &str) -> VlcResult<usize> {
        if !hls_codec_is_supported(&fmt) {
            return Err(VlcError::Unsupported(format!(
                "codec {} is not supported by HLS",
                fmt.codec
            )));
        }

        let map_idx = self
            .variant_stream_maps
            .iter()
            .position(|m| m.es_list.iter().any(|id| id == es_id));

        let (is_variant, playlist_id) = match map_idx {
            Some(idx) => {
                if let Some(existing_id) = self.variant_stream_maps[idx].playlist_id {
                    (true, existing_id)
                } else {
                    let id = self.playlist_created_count;
                    let pl = HlsPlaylist::new(id, self.config.preferred_type, &self.config)?;
                    self.variant_playlists.push(pl);
                    self.playlist_created_count += 1;
                    (true, id)
                }
            }
            None => {
                let ptype = if fmt.cat == EsCategory::Spu {
                    HlsPlaylistType::WebVtt
                } else {
                    self.config.preferred_type
                };
                let id = self.playlist_created_count;
                let pl = HlsPlaylist::new(id, ptype, &self.config)?;
                self.media_playlists.push(pl);
                self.playlist_created_count += 1;
                (false, id)
            }
        };

        let track_id = self.next_track_id;
        self.next_track_id += 1;

        let track = HlsTrack {
            id: track_id,
            es_id: es_id.to_string(),
            fmt: fmt.clone(),
        };

        if let Some(pl) = self.find_playlist_by_id_mut(playlist_id) {
            if fmt.cat == EsCategory::Video {
                pl.video_track_count += 1;
            }
            pl.tracks.push(track);
        }

        if let Err(err) = self.update_main_manifest() {
            if let Some(pl) = self.find_playlist_by_id_mut(playlist_id) {
                if fmt.cat == EsCategory::Video && pl.video_track_count > 0 {
                    pl.video_track_count -= 1;
                }
                pl.tracks.retain(|t| t.id != track_id);
            }
            if is_variant {
                self.variant_playlists
                    .retain(|p| !(p.id == playlist_id && p.tracks.is_empty()));
            } else {
                self.media_playlists
                    .retain(|p| !(p.id == playlist_id && p.tracks.is_empty()));
            }
            return Err(err);
        }

        if let Some(idx) = map_idx {
            if self.variant_stream_maps[idx].playlist_id.is_none() {
                self.variant_stream_maps[idx].playlist_id = Some(playlist_id);
            }
        }

        Ok(track_id)
    }

    /// Extract and enqueue one segment for the given playlist (`ExtractAndAddSegment`).
    fn extract_and_add_segment_for_playlist(
        playlist: &mut HlsPlaylist,
        config: &HlsConfig,
        current_memory_cached: &mut usize,
        warnings: &mut Vec<String>,
    ) -> VlcResult<()> {
        let mut segment = playlist.extract_segment(config);
        let segment_size = segment.total_bytes();
        if segment_size > HLS_SEGMENT_MAX_SIZE {
            return Err(VlcError::Generic(format!(
                "Segment too large ({segment_size} bytes): the input bitrate is too high for the configured segment length"
            )));
        }

        if playlist.playlist_type == HlsPlaylistType::Mp4 {
            prepend_segment_boxes(&mut segment, playlist.muxed_duration, segment_size);
        }

        let self_decodable = playlist.is_segment_self_decodable(&segment);
        let length = segment.length;
        let evicted = playlist
            .segments
            .new_segment(&segment.blocks, length, config)?;
        if config.is_mem_storage_enabled() {
            if let Some(evicted_bytes) = evicted {
                *current_memory_cached = current_memory_cached.saturating_sub(evicted_bytes);
            }
        }

        playlist.muxed_duration += length;

        if !self_decodable {
            warnings.push(format!(
                "Segment '{}' does not start with a synchronization frame. It will not be decodable on its own and will likely fail as a seek point.",
                playlist.segments.total_segments
            ));
            if playlist.playlist_type != HlsPlaylistType::WebVtt {
                warnings.push(format!(
                    "It is probably due to a GOP being too large to fit in {}s segments.",
                    sec_from_vlc_tick(config.segment_length)
                ));
            }
        }

        playlist.update_manifest(config)
    }

    /// Remove an elementary stream track and finalize its playlist if empty (`Del`).
    pub fn del(&mut self, track_id: usize, now: VlcTick) -> VlcResult<()> {
        let mut target_playlist_id: Option<u32> = None;

        for pl in self
            .variant_playlists
            .iter_mut()
            .chain(self.media_playlists.iter_mut())
        {
            if let Some(pos) = pl.tracks.iter().position(|t| t.id == track_id) {
                let removed = pl.tracks.remove(pos);
                if removed.fmt.cat == EsCategory::Video && pl.video_track_count > 0 {
                    pl.video_track_count -= 1;
                }
                target_playlist_id = Some(pl.id);
                break;
            }
        }

        let playlist_id = target_playlist_id
            .ok_or_else(|| VlcError::NotFound(format!("unknown track id {track_id}")))?;

        let is_empty = self
            .find_playlist_by_id(playlist_id)
            .is_some_and(|p| p.tracks.is_empty());

        if is_empty {
            for map in &mut self.variant_stream_maps {
                if map.playlist_id == Some(playlist_id) {
                    map.playlist_id = None;
                }
            }

            let config = self.config.clone();
            let mut mem_cached = self.current_memory_cached;
            let mut warnings = Vec::new();

            if let Some(pl) = self.find_playlist_by_id_mut(playlist_id) {
                pl.ended = true;
                pl.ended_at = now;

                while !pl.muxed_output.blocks.is_empty() {
                    if Self::extract_and_add_segment_for_playlist(
                        pl,
                        &config,
                        &mut mem_cached,
                        &mut warnings,
                    )
                    .is_err()
                    {
                        break;
                    }
                }
                let _ = pl.update_manifest(&config);
            }

            self.current_memory_cached = mem_cached;
            self.last_warnings.extend(warnings);
        }

        Ok(())
    }

    /// Receive muxed blocks from a playlist's muxer (`AccessOutWrite`).
    pub fn access_out_write(
        &mut self,
        playlist_id: u32,
        blocks: Vec<VlcFrame>,
    ) -> VlcResult<usize> {
        let size: usize = blocks.iter().map(|b| b.data.len()).sum();
        let length: VlcTick = blocks.iter().map(|b| b.length).sum();

        if self.config.is_mem_storage_enabled() {
            self.current_memory_cached = self.current_memory_cached.saturating_add(size);
            if self.current_memory_cached >= self.config.max_memory {
                return Err(VlcError::Generic(format!(
                    "Maximum memory capacity ({}Kb) for segment storage was reached",
                    bytes_to_kb(self.config.max_memory)
                )));
            }
        }

        let config = self.config.clone();
        let mut segments_ready = true;
        let mut blocks_opt = Some(blocks);

        for pl in self
            .variant_playlists
            .iter_mut()
            .chain(self.media_playlists.iter_mut())
        {
            if pl.id == playlist_id {
                if let Some(b) = blocks_opt.take() {
                    pl.write_muxed_output(b, length, &config);
                }
            }

            if pl.ended {
                continue;
            }

            if !pl.is_segment_ready(config.segment_length, config.max_segment_length) {
                segments_ready = false;
            }
        }

        if segments_ready {
            let elapsed = self.elapsed_stream_time;
            let mut mem_cached = self.current_memory_cached;
            let mut warnings = Vec::new();

            for pl in self
                .variant_playlists
                .iter_mut()
                .chain(self.media_playlists.iter_mut())
            {
                if pl.ended {
                    continue;
                }
                while pl.is_segment_ready(config.segment_length, config.max_segment_length)
                    && pl.muxed_duration < elapsed
                {
                    Self::extract_and_add_segment_for_playlist(
                        pl,
                        &config,
                        &mut mem_cached,
                        &mut warnings,
                    )?;
                }
            }

            self.current_memory_cached = mem_cached;
            self.last_warnings.extend(warnings);
        }

        Ok(size)
    }

    /// Forward PCR timeline progress and prune expired finalized playlists (`SetPCR`).
    pub fn set_pcr(&mut self, pcr: VlcTick, now: VlcTick) {
        if self.first_pcr == VLC_TICK_INVALID {
            self.first_pcr = pcr;
            return;
        }

        self.elapsed_stream_time = pcr - self.first_pcr;

        for pl in &mut self.media_playlists {
            if pl.playlist_type == HlsPlaylistType::WebVtt && !pl.ended {
                pl.last_sub_stream_update = self.elapsed_stream_time;
            }
        }

        // Prune finalized playlists once the wall-clock time exceeds the window a
        // client could still be playing them for.
        if self.config.max_segments != 0 {
            let keep_window = (self.config.max_segments as i64)
                .saturating_mul(self.config.max_segment_length)
                .saturating_add(self.config.segment_length);

            let before = self.variant_playlists.len() + self.media_playlists.len();
            self.variant_playlists
                .retain(|pl| !(pl.ended && now.saturating_sub(pl.ended_at) > keep_window));
            self.media_playlists
                .retain(|pl| !(pl.ended && now.saturating_sub(pl.ended_at) > keep_window));
            let after = self.variant_playlists.len() + self.media_playlists.len();

            if after < before {
                let _ = self.update_main_manifest();
            }
        }
    }

    /// Handle stream output control queries (`Control`).
    pub fn control(&self, query: SoutStreamQuery) -> VlcResult<bool> {
        match query {
            SoutStreamQuery::IsSynchronous => Ok(self.config.pace),
        }
    }

    /// Lookup a hosted HTTP resource by URL path via `http_callback` (`HTTPCallback`).
    pub fn serve_http(&self, url: &str, request_has_connection: bool) -> Option<HttpAnswer> {
        if self.main_manifest_url.as_deref() == Some(url) {
            return Some(http_callback(self.manifest.as_ref(), request_has_connection));
        }
        for pl in self.variant_playlists.iter().chain(self.media_playlists.iter()) {
            if pl.url == url {
                return Some(http_callback(pl.manifest.as_ref(), request_has_connection));
            }
            if pl.init_section_url == url {
                return Some(http_callback(pl.init_section.as_ref(), request_has_connection));
            }
            for seg in &pl.segments.segments {
                if seg.url == url {
                    return Some(http_callback(Some(&seg.storage), request_has_connection));
                }
            }
        }
        None
    }

    /// Cleanly release playlists, manifests, and variant maps (`Close`).
    pub fn close(mut self) {
        self.variant_playlists.clear();
        self.media_playlists.clear();
        self.manifest = None;
        self.variant_stream_maps.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_frame(data: &[u8], length: VlcTick, flags: u32) -> VlcFrame {
        let mut f = VlcFrame::new(data.to_vec());
        f.length = length;
        f.flags = flags;
        f
    }

    #[test]
    fn variant_maps_parse_and_playlist_type() {
        assert_eq!(HlsPlaylistType::parse("ts").unwrap(), HlsPlaylistType::Ts);
        assert_eq!(HlsPlaylistType::parse("fmp4").unwrap(), HlsPlaylistType::Mp4);
        assert_eq!(HlsPlaylistType::parse("webvtt").unwrap(), HlsPlaylistType::WebVtt);
        assert!(HlsPlaylistType::parse("unknown").is_err());

        let maps = hls_variant_maps_parse("{video/1, audio/2}, {video/3,audio/4}").unwrap();
        assert_eq!(maps.len(), 2);
        assert_eq!(maps[0].es_list, vec!["video/1", "audio/2"]);
        assert_eq!(maps[1].es_list, vec!["video/3", "audio/4"]);
        assert!(hls_variant_maps_parse("{video/1,}").is_err());
        assert!(hls_variant_maps_parse("video/1").is_err());
    }

    #[test]
    fn cut_ts_and_mp4_segment_alignment() {
        let min_len = vlc_tick_from_sec(2);
        let max_len = vlc_tick_from_sec(4);

        let mut ts_chain = HlsBlockChain::new();
        ts_chain.append_blocks(
            vec![
                make_frame(b"a", vlc_tick_from_sec(1), BLOCK_FLAG_HEADER),
                make_frame(b"b", vlc_tick_from_sec(1), 0),
                make_frame(b"c", vlc_tick_from_sec(1), BLOCK_FLAG_HEADER),
                make_frame(b"d", vlc_tick_from_sec(2), 0),
            ],
            vlc_tick_from_sec(5),
        );
        let cut = cut_ts_segment(&ts_chain, min_len, max_len);
        assert_eq!(cut.last, Some(1));
        assert_eq!(cut.length, vlc_tick_from_sec(2));

        let mut mp4_chain = HlsBlockChain::new();
        mp4_chain.append_blocks(
            vec![
                make_frame(b"m0", vlc_tick_from_sec(1), MP4_MUX_BLOCK_FLAG_SYNC),
                make_frame(b"m1", vlc_tick_from_sec(2), MP4_MUX_BLOCK_FLAG_BOUNDARY),
                make_frame(b"m2", vlc_tick_from_sec(2), 0),
            ],
            vlc_tick_from_sec(5),
        );
        let mut extracted =
            extract_av_segment(HlsPlaylistType::Mp4, &mut mp4_chain, min_len, max_len);
        assert_eq!(extracted.blocks.len(), 1);
        assert_eq!(extracted.length, vlc_tick_from_sec(1));
        assert_eq!(mp4_chain.blocks.len(), 2);

        let body_len = extracted.total_bytes();
        prepend_segment_boxes(&mut extracted, vlc_tick_from_sec(1), body_len);
        assert_eq!(extracted.blocks.len(), 3);
        assert_eq!(extracted.blocks[0].data.len(), HLS_STYP_SIZE);
        assert_eq!(&extracted.blocks[0].data[4..8], b"styp");
        assert_eq!(extracted.blocks[1].data.len(), HLS_SIDX_SIZE);
        assert_eq!(&extracted.blocks[1].data[4..8], b"sidx");
    }

    #[test]
    fn open_add_write_pcr_and_manifests() {
        let opts = HlsStreamOptions {
            base_url: "/hls".to_string(),
            host_http: true,
            variants: Some("{video/1,audio/2}".to_string()),
            seg_type: "fmp4".to_string(),
            seg_len_sec: 2,
            max_seg_len_sec: 4,
            num_seg: 3,
            ..HlsStreamOptions::default()
        };
        let mut stream = HlsSoutStream::open(&opts).unwrap();
        assert!(!stream.control(SoutStreamQuery::IsSynchronous).unwrap());

        let mut vfmt = HlsEsFormat::new(EsCategory::Video, codecs::CODEC_H264);
        vfmt.bitrate = 1_500_000;
        vfmt.extra = vec![0, 0, 0, 1, 0x67, 0x64, 0x00, 0x1F];
        let v_track = stream.add(vfmt, "video/1").unwrap();

        let mut afmt = HlsEsFormat::new(EsCategory::Audio, codecs::CODEC_MP4A);
        afmt.bitrate = 128_000;
        let a_track = stream.add(afmt, "audio/2").unwrap();

        let mut sub_fmt = HlsEsFormat::new(EsCategory::Audio, codecs::CODEC_OPUS);
        sub_fmt.bitrate = 64_000;
        sub_fmt.language = Some("fr".to_string());
        let alt_track = stream.add(sub_fmt, "audio/9").unwrap();

        let master = std::str::from_utf8(stream.manifest.as_ref().unwrap().get_content()).unwrap();
        assert!(master.contains("#EXTM3U"));
        assert!(master.contains("#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"audio\",DEFAULT=YES,AUTOSELECT=YES,NAME=\"French\",LANGUAGE=\"fra\""));
        assert!(master.contains("BANDWIDTH=1628000"));
        assert!(master.contains("avc1.64001F"));
        assert!(master.contains("mp4a.40.02"));
        assert!(master.contains("Opus"));

        // Advance PCR past segment threshold.
        stream.set_pcr(VLC_TICK_0, VLC_TICK_0);
        stream.set_pcr(VLC_TICK_0 + vlc_tick_from_sec(5), VLC_TICK_0);

        // Feed MP4 init header, then media fragments to both active playlists.
        let init_written = stream
            .access_out_write(0, vec![make_frame(b"ftypmoov", 0, BLOCK_FLAG_HEADER)])
            .unwrap();
        assert!(init_written > 0);
        let written = stream
            .access_out_write(
                0,
                vec![
                    make_frame(b"moofmdat1", vlc_tick_from_sec(2), MP4_MUX_BLOCK_FLAG_SYNC),
                    make_frame(b"moofmdat2", vlc_tick_from_sec(2), MP4_MUX_BLOCK_FLAG_SYNC),
                ],
            )
            .unwrap();
        assert!(written > 0);

        stream
            .access_out_write(1, vec![make_frame(b"ftypmoov_a", 0, BLOCK_FLAG_HEADER)])
            .unwrap();
        stream
            .access_out_write(
                1,
                vec![
                    make_frame(b"moof_a1", vlc_tick_from_sec(2), MP4_MUX_BLOCK_FLAG_SYNC),
                    make_frame(b"moof_a2", vlc_tick_from_sec(2), MP4_MUX_BLOCK_FLAG_SYNC),
                ],
            )
            .unwrap();

        let ans = stream.serve_http("/hls/stream.m3u8", true).unwrap();
        assert_eq!(ans.status, 200);
        assert!(ans.connection_close);

        let pl0_ans = stream
            .serve_http("/hls/playlist-0-manifest.m3u8", false)
            .unwrap();
        let pl0_text = std::str::from_utf8(&pl0_ans.body).unwrap();
        assert!(pl0_text.contains("#EXT-X-MAP:URI=\"/hls/playlist-0-init.mp4\""));
        assert!(pl0_text.contains("#EXTINF:2.00,"));

        // Close tracks cleanly and verify VOD ENDLIST.
        stream.del(v_track, VLC_TICK_0 + vlc_tick_from_sec(5)).unwrap();
        stream.del(a_track, VLC_TICK_0 + vlc_tick_from_sec(5)).unwrap();
        stream.del(alt_track, VLC_TICK_0 + vlc_tick_from_sec(5)).unwrap();
        let pl0_vod = stream
            .serve_http("/hls/playlist-0-manifest.m3u8", false)
            .unwrap();
        assert!(std::str::from_utf8(&pl0_vod.body)
            .unwrap()
            .contains("#EXT-X-ENDLIST"));

        stream.close();
    }

    #[test]
    fn memory_limit_and_subtitle_extraction() {
        let mut sub_chain = HlsBlockChain::new();
        sub_chain.append_blocks(
            vec![
                make_frame(b"WEBVTT\n", 0, BLOCK_FLAG_HEADER),
                make_frame(b"00:00.000 --> 00:01.000\nHi\n", vlc_tick_from_sec(2), 0),
                make_frame(b"WEBVTT\n", 0, BLOCK_FLAG_HEADER),
            ],
            vlc_tick_from_sec(2),
        );
        let seg = extract_subtitle_segment(&mut sub_chain, vlc_tick_from_sec(2));
        assert_eq!(seg.blocks.len(), 2);
        assert_eq!(sub_chain.blocks.len(), 1);

        let opts = HlsStreamOptions {
            max_memory_kb: 1, // 1000 bytes
            variants: Some("{video/1}".to_string()),
            host_http: true,
            ..HlsStreamOptions::default()
        };
        let mut stream = HlsSoutStream::open(&opts).unwrap();
        stream
            .add(
                HlsEsFormat::new(EsCategory::Video, codecs::CODEC_H264),
                "video/1",
            )
            .unwrap();
        let oversized = vec![make_frame(&[0u8; 1024], vlc_tick_from_sec(1), 0)];
        assert!(stream.access_out_write(0, oversized).is_err());
    }
}
