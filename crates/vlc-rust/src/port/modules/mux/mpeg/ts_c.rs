//! Pure-Rust port of `videolan/vlc` `modules/mux/mpeg/ts.c` (MPEG-II TS Muxer).
//!
//! Upstream provenance:
//! - Source file: `modules/mux/mpeg/ts.c`
//! - Original authors: Laurent Aimar, Eric Petit, Jean-Paul Saman, Wallace Wadge
//! - License: LGPL-2.1-or-later (compatible with GPL-2.0-or-later)
//!
//! This module provides a self-contained, safe pure-Rust implementation of the
//! VLC MPEG-2 Transport Stream muxer: configuration parsing (`muxpmt`,
//! `program-pmt`, `sdtdesc`, `shaping`, `pcr`, `dts-delay`), PID allocation,
//! PCR stream selection, PES packetization & fixed-size MPEG audio repacking,
//! ADTS/Opus/JPEG-2000 encapsulation, PAT/PMT PSI table generation, TS packet
//! construction with 90 kHz PCR encoding, bitrate shaping/scheduling, and CSA
//! control-word key management.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

// ============================================================================
// Module Constants & Configuration Defaults
// ============================================================================

/// Supported digital TV standard identifiers (`ts_standards_list`).
pub const TS_STANDARDS_LIST: &[&str] = &["dvb", "atsc"];

/// Human-readable labels for digital TV standards (`ts_standards_list_text`).
pub const TS_STANDARDS_LIST_TEXT: &[&str] = &["DVB", "ATSC"];

/// Configuration prefix for sout TS options (`SOUT_CFG_PREFIX`).
pub const SOUT_CFG_PREFIX: &str = "sout-ts-";

/// Recognized sout option names (`ppsz_sout_options`).
pub const SOUT_OPTIONS: &[&str] = &[
    "standard",
    "pid-video",
    "pid-audio",
    "pid-spu",
    "pid-pmt",
    "tsid",
    "netid",
    "sdtdesc",
    "es-id-pid",
    "shaping",
    "pcr",
    "use-key-frames",
    "dts-delay",
    "csa-ck",
    "csa2-ck",
    "csa-use",
    "csa-pkt",
    "crypt-audio",
    "crypt-video",
    "muxpmt",
    "program-pmt",
    "alignment",
];

/// Maximum number of PMT programs (`MAX_PMT`).
pub const MAX_PMT: usize = 64;

/// Maximum number of PID mappings across PMTs (`MAX_PMT_PID`).
pub const MAX_PMT_PID: usize = 64;

/// Maximum number of SDT descriptors (`MAX_SDT_DESC`).
pub const MAX_SDT_DESC: usize = 64;

const _: () = assert!(MAX_SDT_DESC >= MAX_PMT);

/// Minimum dynamic PID (`32`).
pub const MIN_PID: u16 = 32;

/// Maximum dynamic PID (`8190`).
pub const MAX_PID: u16 = 8190;

/// Fixed PID for DVB Service Description Table (`SDT`).
pub const SDT_PID: u16 = 0x11;

/// Fixed PID for Program Association Table (`PAT`).
pub const PAT_PID: u16 = 0x00;

/// Fixed MPEG-TS packet length in bytes.
pub const TS_PACKET_SIZE: usize = 188;

/// MPEG-TS sync byte (`0x47`).
pub const TS_SYNC_BYTE: u8 = 0x47;

/// Maximum TS payload bytes without adaptation field.
pub const TS_PAYLOAD_MAX: usize = 184;

/// Standard MPEG audio PES payload chunk size (`STD_PES_PAYLOAD`).
pub const STD_PES_PAYLOAD: usize = 170;

/// ADTS fixed + variable header length (`ADTS_HEADER_SIZE`).
pub const ADTS_HEADER_SIZE: usize = 7;

/// Maximum standard bounded PES payload size (`PES_PAYLOAD_SIZE_MAX`).
pub const PES_PAYLOAD_SIZE_MAX: usize = 65500;

pub const DEFAULT_PID_VIDEO: u16 = 100;
pub const DEFAULT_PID_AUDIO: u16 = 200;
pub const DEFAULT_PID_SPU: u16 = 300;
pub const DEFAULT_PID_PMT: u16 = 32;
pub const DEFAULT_SHAPING_MS: i64 = 200;
pub const DEFAULT_PCR_MS: i64 = 70;
pub const DEFAULT_DTS_DELAY_MS: i64 = 400;
pub const DEFAULT_CSA_PKT_SIZE: usize = 188;
pub const MIN_CSA_PKT_SIZE: usize = 12;
pub const MAX_CSA_PKT_SIZE: usize = 188;

// Frame / block flags matching `include/vlc_frame.h` and `modules/mux/mpeg/ts.c`.
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
pub const BLOCK_FLAG_TYPE_P: u32 = 0x0004;
pub const BLOCK_FLAG_TYPE_B: u32 = 0x0008;
pub const BLOCK_FLAG_TYPE_PB: u32 = 0x0010;
pub const BLOCK_FLAG_HEADER: u32 = 0x0020;
pub const BLOCK_FLAG_END_OF_SEQUENCE: u32 = 0x0040;
pub const BLOCK_FLAG_SCRAMBLED: u32 = 0x0100;
pub const BLOCK_FLAG_PREROLL: u32 = 0x0200;
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;
pub const BLOCK_FLAG_AU_END: u32 = 0x0800;
pub const BLOCK_FLAG_TOP_FIELD_FIRST: u32 = 0x1000;
pub const BLOCK_FLAG_BOTTOM_FIELD_FIRST: u32 = 0x2000;
pub const BLOCK_FLAG_SINGLE_FIELD: u32 = 0x4000;
pub const BLOCK_FLAG_INTERLACED_MASK: u32 =
    BLOCK_FLAG_TOP_FIELD_FIRST | BLOCK_FLAG_BOTTOM_FIELD_FIRST | BLOCK_FLAG_SINGLE_FIELD;

pub const BLOCK_FLAG_PRIVATE_SHIFT: u32 = 24;
/// This is not a key frame for bitrate shaping (`BLOCK_FLAG_NO_KEYFRAME`).
pub const BLOCK_FLAG_NO_KEYFRAME: u32 = 1 << BLOCK_FLAG_PRIVATE_SHIFT;
/// Marks a TS packet whose adaptation field carries a PCR (`BLOCK_FLAG_FOR_PCR`).
pub const BLOCK_FLAG_FOR_PCR: u32 = 1 << (BLOCK_FLAG_PRIVATE_SHIFT + 1);

// Codec FourCC constants referenced by `ts.c`.
pub const CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const CODEC_MP2: VlcFourcc = VlcFourcc::from_bytes(*b"mp2 ");
pub const CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");
pub const CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const CODEC_SUBT: VlcFourcc = VlcFourcc::from_bytes(*b"subt");
pub const CODEC_TELETEXT: VlcFourcc = VlcFourcc::from_bytes(*b"telx");
pub const CODEC_DVBS: VlcFourcc = VlcFourcc::from_bytes(*b"dvbs");
pub const CODEC_JPEG2000: VlcFourcc = VlcFourcc::from_bytes(*b"JP2K");
pub const CODEC_DIRAC: VlcFourcc = VlcFourcc::from_bytes(*b"drac");
pub const CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const CODEC_VVC: VlcFourcc = VlcFourcc::from_bytes(*b"vvc ");
pub const CODEC_MP2V: VlcFourcc = VlcFourcc::from_bytes(*b"mp2v");
pub const CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");

pub const J2K_BOX_JP2C: VlcFourcc = VlcFourcc::from_bytes(*b"jp2c");

// PES stream IDs (`pes.h`).
pub const PES_PROGRAM_STREAM_MAP: i32 = 0xbc;
pub const PES_PRIVATE_STREAM_1: i32 = 0xbd;
pub const PES_PADDING: i32 = 0xbe;
pub const PES_PRIVATE_STREAM_2: i32 = 0xbf;
pub const PES_ECM: i32 = 0xb0;
pub const PES_EMM: i32 = 0xb1;
pub const PES_PROGRAM_STREAM_DIRECTORY: i32 = 0xff;
pub const PES_DSMCC_STREAM: i32 = 0xf2;
pub const PES_ITU_T_H222_1_TYPE_E_STREAM: i32 = 0xf8;
pub const PES_EXTENDED_STREAM_ID: i32 = 0xfd;

// ============================================================================
// Timestamp & J2K Helpers (from `timestamps.h` and `codec/jpeg2000.h`)
// ============================================================================

/// Converts a `VlcTick` (1 MHz) into a 90 kHz MPEG-TS timestamp (`TO_SCALE_NZ`).
#[inline]
pub const fn to_scale_nz(x: VlcTick) -> i64 {
    x.saturating_mul(9) / 100
}

/// Converts a 90 kHz MPEG-TS timestamp into a `VlcTick` (`FROM_SCALE_NZ`).
#[inline]
pub const fn from_scale_nz(x: i64) -> VlcTick {
    x.saturating_mul(100) / 9
}

/// Converts sample count and sample rate into `VlcTick` (`vlc_tick_from_samples`).
#[inline]
pub const fn vlc_tick_from_samples(samples: i64, samp_rate: u32) -> VlcTick {
    if samp_rate == 0 {
        return 0;
    }
    samples.saturating_mul(CLOCK_FREQ) / (samp_rate as i64)
}

/// JPEG-2000 broadcast profile (`enum j2k_profiles_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum J2kProfile {
    Sd = 0,
    Hd = 1,
    ThreeG = 2,
    S3dHd = 3,
    S3d3G = 4,
}

impl J2kProfile {
    /// Min/max bitrate in Mbps for this profile (`j2k_profiles_rates`).
    pub const fn rates_mbps(self) -> (u32, u32) {
        match self {
            Self::Sd => (25, 200),
            Self::Hd => (75, 200),
            Self::ThreeG => (100, 400),
            Self::S3dHd => (150, 200),
            Self::S3d3G => (200, 400),
        }
    }
}

/// Determines the JPEG-2000 profile (`j2k_get_profile`).
pub const fn j2k_get_profile(w: u32, h: u32, num: u32, den: u32, progressive: bool) -> J2kProfile {
    let s = (w as u64) * (h as u64);
    let f = if den == 0 { 0 } else { (num / den) as u64 };
    if s <= 720 * 576 && f < 50 {
        J2kProfile::Sd
    } else if s <= 1280 * 720 && f < 60 && progressive {
        J2kProfile::Hd
    } else if s <= 1920 * 1080 && f < 60 && !progressive {
        J2kProfile::Hd
    } else {
        J2kProfile::ThreeG
    }
}

/// JPEG-2000 color specification (`enum j2k_color_specs_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(u8)]
pub enum J2kColorSpec {
    #[default]
    Unknown = 0,
    Srgb = 1,
    Rec601 = 2,
    Rec709 = 3,
    CieLuv = 4,
    CieXyz = 5,
    Rec2020 = 6,
    Smpte2084 = 7,
}

/// Colorimetry triplet used by `MuxEsFormat` for J2K `bcol` box matching.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoColorimetry {
    pub primaries: u32,
    pub transfer: u32,
    pub space: u32,
}

/// Maps VLC colorimetry identifiers to `J2kColorSpec` (`j2k_get_color_spec`).
pub const fn j2k_get_color_spec(color: VideoColorimetry) -> J2kColorSpec {
    // Standard VLC enum indices (see `vlc_es.h`):
    // Primaries: 0=undef, 1=BT601_525, 2=BT601_625, 3=BT709, 4=BT2020, 5=DCI_P3, 6=SRGB (or matched)
    // Exact table lookup mirrors `j2k_color_specifications` when using matching constants.
    match (color.primaries, color.transfer, color.space) {
        (0, 0, 0) => J2kColorSpec::Unknown,
        (6, 4, 4) => J2kColorSpec::Srgb,
        (2, 2, 1) => J2kColorSpec::Rec601,
        (3, 3, 2) => J2kColorSpec::Rec709,
        (4, 5, 3) => J2kColorSpec::Rec2020,
        (1, 6, 3) => J2kColorSpec::Smpte2084,
        _ => J2kColorSpec::Unknown,
    }
}

// ============================================================================
// Core Muxer Types
// ============================================================================

/// Digital TV standard (`ts_mux_standard`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum TsMuxStandard {
    #[default]
    Dvb = 0,
    Atsc = 1,
}

impl TsMuxStandard {
    pub fn from_option_str(s: &str) -> Self {
        if s.eq_ignore_ascii_case("atsc") {
            Self::Atsc
        } else {
            Self::Dvb
        }
    }
}

/// Mapping between a stream/ES ID or PID and its PMT program index (`pmt_map_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PmtMap {
    pub pid: i32,
    pub prog: usize,
}

/// FIFO-backed chain of `VlcFrame` blocks (`sout_buffer_chain_t`).
#[derive(Debug, Clone, Default)]
pub struct BufferChain {
    frames: VecDeque<VlcFrame>,
}

impl BufferChain {
    pub fn new() -> Self {
        Self {
            frames: VecDeque::new(),
        }
    }

    pub fn init(&mut self) {
        self.frames.clear();
    }

    pub fn depth(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    pub fn append(&mut self, frame: VlcFrame) {
        self.frames.push_back(frame);
    }

    pub fn append_many<I: IntoIterator<Item = VlcFrame>>(&mut self, frames: I) {
        self.frames.extend(frames);
    }

    pub fn get(&mut self) -> Option<VlcFrame> {
        self.frames.pop_front()
    }

    pub fn peek(&self) -> Option<&VlcFrame> {
        self.frames.front()
    }

    pub fn peek_mut(&mut self) -> Option<&mut VlcFrame> {
        self.frames.front_mut()
    }

    pub fn clean(&mut self) {
        self.frames.clear();
    }

    pub fn iter(&self) -> impl Iterator<Item = &VlcFrame> {
        self.frames.iter()
    }

    /// Sets `BLOCK_FLAG_HEADER` on the packet at `depth` (`SetHeader`).
    pub fn set_header(&mut self, depth: usize) {
        if let Some(frame) = self.frames.get_mut(depth) {
            frame.flags |= BLOCK_FLAG_HEADER;
        }
    }

    pub fn into_vec(self) -> Vec<VlcFrame> {
        self.frames.into_iter().collect()
    }
}

/// Per-stream TS state (`tsmux_stream_t`).
#[derive(Debug, Clone, Default)]
pub struct TsMuxStream {
    pub pid: u16,
    pub stream_type: u8,
    pub continuity_counter: u8,
    pub discontinuity: bool,
    pub scramble: bool,
}

/// Per-stream PES metadata (`pesmux_stream_t`).
#[derive(Debug, Clone, Default)]
pub struct PesMuxStream {
    pub stream_id: i32,
    pub es_id: i32,
    /// Packed ISO 639-2T descriptors (3-byte language code + 1-byte audio type `0x00`).
    pub langs: Vec<[u8; 4]>,
}

/// Per-stream PES accumulation state (`pes_state_t`).
#[derive(Debug, Clone, Default)]
pub struct PesState {
    pub chain_pes: BufferChain,
    pub pes_dts: VlcTick,
    pub pes_length: VlcTick,
    pub pes_used: usize,
    pub key_frame: bool,
}

/// SDT service description entry.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SdtDesc {
    pub provider: Option<String>,
    pub service_name: Option<String>,
}

/// SDT PSI descriptor state (`sdt_psi_t`).
#[derive(Debug, Clone, Default)]
pub struct SdtPsi {
    pub ts: TsMuxStream,
    pub netid: i32,
    pub desc: Vec<SdtDesc>,
}

/// Elementary stream format fields consumed by `ts.c`.
#[derive(Debug, Clone)]
pub struct MuxEsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub extra: Vec<u8>,
    pub language: Option<String>,
    pub extra_languages: Vec<String>,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub color: VideoColorimetry,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
}

impl Default for MuxEsFormat {
    fn default() -> Self {
        Self {
            cat: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            id: 0,
            extra: Vec::new(),
            language: None,
            extra_languages: Vec::new(),
            frame_rate: 0,
            frame_rate_base: 1,
            visible_width: 0,
            visible_height: 0,
            color: VideoColorimetry::default(),
            bytes_per_frame: 0,
            frame_length: 0,
        }
    }
}

/// Muxer input stream (`sout_input_t` + `sout_input_sys_t`).
#[derive(Debug, Clone)]
pub struct MuxInput {
    pub input_id: usize,
    pub fmt: MuxEsFormat,
    pub fifo: VecDeque<VlcFrame>,
    pub ts: TsMuxStream,
    pub pes: PesMuxStream,
    pub state: PesState,
}

/// Control queries handled by `Control()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MuxControlQuery {
    CanAddStreamWhileMuxing,
    GetMime,
}

/// Control responses returned by `Control()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MuxControlResponse {
    Bool(bool),
    Mime(String),
}

// ============================================================================
// CSA Control Word & Scrambling State
// ============================================================================

/// Active CSA control word slot (`csa-use`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum CsaActiveKey {
    #[default]
    Odd,
    Even,
}

impl CsaActiveKey {
    /// Parses `"odd"` / `"first"` / `"1"` or `"even"` / `"second"` / `"2"`.
    pub fn parse(s: &str) -> VlcResult<Self> {
        match s {
            "odd" | "first" | "1" => Ok(Self::Odd),
            "even" | "second" | "2" => Ok(Self::Even),
            _ => Err(VlcError::InvalidArg(format!("invalid csa-use value: {s}"))),
        }
    }
}

/// Parses a 16-hex-character CSA control word (with optional `0x` / `0X` prefix).
pub fn parse_csa_cw(ck: &str) -> VlcResult<[u8; 8]> {
    let hex = ck
        .strip_prefix("0x")
        .or_else(|| ck.strip_prefix("0X"))
        .unwrap_or(ck);
    if hex.len() != 16 {
        return Err(VlcError::InvalidArg(
            "invalid csa ck (it must be 16 chars long)".to_string(),
        ));
    }
    let val = u64::from_str_radix(hex, 16)
        .map_err(|_| VlcError::InvalidArg("invalid hex in csa ck".to_string()))?;
    Ok(val.to_be_bytes())
}

/// Pluggable CSA packet scrambler trait mirroring `csa.h`.
pub trait CsaCipher: Send {
    fn set_cw(&mut self, ck: [u8; 8], odd: bool);
    fn use_key(&mut self, active: CsaActiveKey);
    fn encrypt_packet(&self, pkt: &mut [u8], pkt_size: usize);
}

/// Built-in CSA key holder & transport-scrambling-control marker.
#[derive(Debug, Clone, Default)]
pub struct CsaState {
    pub odd_cw: [u8; 8],
    pub even_cw: [u8; 8],
    pub active_key: CsaActiveKey,
}

impl CsaCipher for CsaState {
    fn set_cw(&mut self, ck: [u8; 8], odd: bool) {
        if odd {
            self.odd_cw = ck;
        } else {
            self.even_cw = ck;
        }
    }

    fn use_key(&mut self, active: CsaActiveKey) {
        self.active_key = active;
    }

    fn encrypt_packet(&self, pkt: &mut [u8], pkt_size: usize) {
        if pkt.len() < 4 {
            return;
        }
        // Set MPEG-TS transport_scrambling_control bits in byte 3:
        // 10 (0x80) = scrambled with even key, 11 (0xc0) = scrambled with odd key.
        let tsc = match self.active_key {
            CsaActiveKey::Even => 0x80,
            CsaActiveKey::Odd => 0xc0,
        };
        pkt[3] = (pkt[3] & 0x3f) | tsc;

        // Determine TS header + adaptation field offset before scrambling payload.
        let has_adaptation = (pkt[3] & 0x20) != 0;
        let mut hdr_len = 4usize;
        if has_adaptation && pkt.len() > 4 {
            hdr_len = hdr_len.saturating_add(1).saturating_add(pkt[4] as usize);
        }
        let end = pkt_size.min(pkt.len());
        if hdr_len >= end {
            return;
        }
        let cw = match self.active_key {
            CsaActiveKey::Odd => &self.odd_cw,
            CsaActiveKey::Even => &self.even_cw,
        };
        for (idx, byte) in pkt[hdr_len..end].iter_mut().enumerate() {
            *byte ^= cw[idx % 8];
        }
    }
}

// ============================================================================
// Muxer Configuration
// ============================================================================

/// Configuration parameters matching `ts.c` module options.
#[derive(Debug, Clone)]
pub struct TsMuxConfig {
    pub standard: TsMuxStandard,
    pub pid_video: u16,
    pub pid_audio: u16,
    pub pid_spu: u16,
    pub pid_pmt: u16,
    pub tsid: Option<u16>,
    pub netid: Option<u16>,
    pub program_pmt: Option<String>,
    pub es_id_pid: bool,
    pub muxpmt: Option<String>,
    pub sdtdesc: Option<String>,
    pub data_alignment: bool,
    pub shaping_ms: i64,
    pub use_key_frames: bool,
    pub pcr_ms: i64,
    pub dts_delay_ms: i64,
    pub crypt_audio: bool,
    pub crypt_video: bool,
    pub csa_ck: Option<String>,
    pub csa2_ck: Option<String>,
    pub csa_use: String,
    pub csa_pkt: usize,
    /// Deterministic seed fallback when `tsid`/`netid`/versions are auto-generated.
    pub entropy_seed: u64,
}

impl Default for TsMuxConfig {
    fn default() -> Self {
        Self {
            standard: TsMuxStandard::Dvb,
            pid_video: DEFAULT_PID_VIDEO,
            pid_audio: DEFAULT_PID_AUDIO,
            pid_spu: DEFAULT_PID_SPU,
            pid_pmt: DEFAULT_PID_PMT,
            tsid: None,
            netid: None,
            program_pmt: None,
            es_id_pid: false,
            muxpmt: None,
            sdtdesc: None,
            data_alignment: true,
            shaping_ms: DEFAULT_SHAPING_MS,
            use_key_frames: false,
            pcr_ms: DEFAULT_PCR_MS,
            dts_delay_ms: DEFAULT_DTS_DELAY_MS,
            crypt_audio: true,
            crypt_video: true,
            csa_ck: None,
            csa2_ck: None,
            csa_use: "1".to_string(),
            csa_pkt: DEFAULT_CSA_PKT_SIZE,
            entropy_seed: 0x564c_4354_534d_5558,
        }
    }
}

/// Output sink abstraction for `TSDate` (`sout_AccessOutWrite`).
pub trait TsOutputSink {
    fn write_packets(&mut self, packets: Vec<VlcFrame>) -> VlcResult<usize>;
}

/// Simple in-memory collector sink useful for callers and tests.
#[derive(Debug, Default, Clone)]
pub struct VecTsSink {
    pub packets: Vec<VlcFrame>,
}

impl TsOutputSink for VecTsSink {
    fn write_packets(&mut self, packets: Vec<VlcFrame>) -> VlcResult<usize> {
        let count = packets.len();
        self.packets.extend(packets);
        Ok(count)
    }
}

// ============================================================================
// Pure-Rust Helpers for PES / TS / PSI / ISO-639
// ============================================================================

/// Maps common ISO 639-1 / 639-2 language names/codes to 3-byte ISO 639-2T codes.
pub fn find_iso639_2t(lang: &str) -> Option<[u8; 3]> {
    let trimmed = lang.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    let base = lower.split(['-', '_']).next().unwrap_or(&lower);
    let code: Option<&[u8; 3]> = match base {
        "en" | "eng" | "english" => Some(b"eng"),
        "fr" | "fre" | "fra" | "french" => Some(b"fra"),
        "de" | "ger" | "deu" | "german" => Some(b"deu"),
        "es" | "spa" | "spanish" => Some(b"spa"),
        "it" | "ita" | "italian" => Some(b"ita"),
        "pt" | "por" | "portuguese" => Some(b"por"),
        "ru" | "rus" | "russian" => Some(b"rus"),
        "ja" | "jpn" | "japanese" => Some(b"jpn"),
        "zh" | "chi" | "zho" | "chinese" => Some(b"zho"),
        "ko" | "kor" | "korean" => Some(b"kor"),
        "ar" | "ara" | "arabic" => Some(b"ara"),
        "nl" | "dut" | "nld" | "dutch" => Some(b"nld"),
        "pl" | "pol" | "polish" => Some(b"pol"),
        "sv" | "swe" | "swedish" => Some(b"swe"),
        "und" => Some(b"und"),
        _ if base.len() == 3 && base.bytes().all(|b| b.is_ascii_lowercase()) => {
            let bytes = base.as_bytes();
            return Some([bytes[0], bytes[1], bytes[2]]);
        }
        _ => None,
    };
    code.copied()
}

/// Populates MPEG-TS stream_type and PES stream_id (`FillPMTESParams`).
pub fn fill_pmt_es_params(
    standard: TsMuxStandard,
    fmt: &MuxEsFormat,
    ts: &mut TsMuxStream,
    pes: &mut PesMuxStream,
) -> VlcResult<()> {
    pes.es_id = fmt.id;
    let c = fmt.codec;
    match fmt.cat {
        EsCategory::Video => {
            pes.stream_id = 0xe0;
            if c == CODEC_MP2V || c == CODEC_MPGV {
                ts.stream_type = 0x02;
            } else if c == CODEC_MP4V {
                ts.stream_type = 0x10;
            } else if c == CODEC_H264 {
                ts.stream_type = 0x1b;
            } else if c == CODEC_HEVC {
                ts.stream_type = 0x24;
            } else if c == CODEC_VVC {
                ts.stream_type = 0x33;
            } else if c == CODEC_JPEG2000 {
                ts.stream_type = 0x21;
            } else if c == CODEC_DIRAC {
                ts.stream_type = 0xd1;
            } else {
                return Err(VlcError::Unsupported(format!(
                    "unsupported video codec {c}"
                )));
            }
        }
        EsCategory::Audio => {
            if c == CODEC_MPGA || c == CODEC_MP2 || c == CODEC_MP3 {
                ts.stream_type = 0x04;
                pes.stream_id = 0xc0;
            } else if c == CODEC_MP4A {
                ts.stream_type = 0x0f;
                pes.stream_id = 0xc0;
            } else if c == CODEC_A52 {
                ts.stream_type = match standard {
                    TsMuxStandard::Atsc => 0x81,
                    TsMuxStandard::Dvb => 0x06,
                };
                pes.stream_id = PES_PRIVATE_STREAM_1;
            } else if c == CODEC_EAC3 {
                ts.stream_type = match standard {
                    TsMuxStandard::Atsc => 0x87,
                    TsMuxStandard::Dvb => 0x06,
                };
                pes.stream_id = PES_PRIVATE_STREAM_1;
            } else if c == CODEC_DTS {
                ts.stream_type = 0x06;
                pes.stream_id = PES_PRIVATE_STREAM_1;
            } else if c == CODEC_OPUS {
                ts.stream_type = 0x06;
                pes.stream_id = PES_PRIVATE_STREAM_1;
            } else {
                return Err(VlcError::Unsupported(format!(
                    "unsupported audio codec {c}"
                )));
            }
        }
        EsCategory::Spu => {
            pes.stream_id = PES_PRIVATE_STREAM_1;
            if c == CODEC_DVBS || c == CODEC_TELETEXT || c == CODEC_SUBT {
                ts.stream_type = 0x06;
            } else {
                return Err(VlcError::Unsupported(format!("unsupported spu codec {c}")));
            }
        }
        _ => {
            return Err(VlcError::Unsupported(format!(
                "unsupported ES category {:?}",
                fmt.cat
            )));
        }
    }
    Ok(())
}

/// Computes MPEG-2 PSI CRC-32 (polynomial `0x04C11DB7`, MSB-first, init `0xFFFFFFFF`).
pub fn mpeg2_crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xffff_ffff;
    for &byte in data {
        crc ^= (byte as u32) << 24;
        for _ in 0..8 {
            if (crc & 0x8000_0000) != 0 {
                crc = (crc << 1) ^ 0x04c1_1db7;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

/// Encodes a 33-bit 90 kHz timestamp into a 5-byte PES PTS/DTS field.
fn write_pes_timestamp(out: &mut [u8], prefix_4bits: u8, ts_90khz: i64) {
    let v = (ts_90khz as u64) & 0x1_ffff_ffff;
    out[0] = (prefix_4bits << 4) | (((v >> 30) & 0x07) as u8) << 1 | 0x01;
    out[1] = ((v >> 22) & 0xff) as u8;
    out[2] = (((v >> 15) & 0x7f) as u8) << 1 | 0x01;
    out[3] = ((v >> 7) & 0xff) as u8;
    out[4] = ((v & 0x7f) as u8) << 1 | 0x01;
}

/// Encapsulates elementary stream frame(s) into PES packet(s) (`EStoPES`).
#[allow(clippy::too_many_arguments)]
pub fn es_to_pes(
    frames: Vec<VlcFrame>,
    stream_id: i32,
    mpeg2: bool,
    data_alignment: bool,
    header_size: usize,
    max_pes_size: usize,
    ts_offset: VlcTick,
) -> Vec<VlcFrame> {
    let mut out = Vec::with_capacity(frames.len());
    for frame in frames {
        let pts_90 = if frame.pts != VLC_TICK_INVALID {
            Some(to_scale_nz(frame.pts.saturating_sub(ts_offset)).max(0))
        } else {
            None
        };
        let dts_90 = if frame.dts != VLC_TICK_INVALID && frame.dts != frame.pts {
            Some(to_scale_nz(frame.dts.saturating_sub(ts_offset)).max(0))
        } else {
            None
        };

        let effective_max = if max_pes_size == 0 {
            PES_PAYLOAD_SIZE_MAX
        } else {
            max_pes_size
        };

        let total_len = frame.data.len();
        let mut offset = 0usize;
        let mut first = true;

        loop {
            let chunk_len = (total_len - offset).min(effective_max);
            let mut hdr = Vec::with_capacity(32 + header_size);

            // Start code prefix 0x000001 + stream_id
            hdr.extend_from_slice(&[0x00, 0x00, 0x01, (stream_id & 0xff) as u8]);

            if first && mpeg2 {
                let (pts_dts_flags, ts_len) = match (pts_90, dts_90) {
                    (Some(_), Some(_)) => (0x03u8, 10usize),
                    (Some(_), None) => (0x02u8, 5usize),
                    _ => (0x00u8, 0usize),
                };
                let opt_hdr_len = 3 + ts_len + header_size;
                let pes_pkt_len = if total_len > PES_PAYLOAD_SIZE_MAX
                    && max_pes_size > PES_PAYLOAD_SIZE_MAX
                {
                    0u16
                } else {
                    (opt_hdr_len + chunk_len).min(u16::MAX as usize) as u16
                };
                hdr.extend_from_slice(&pes_pkt_len.to_be_bytes());
                let align_bit = if data_alignment { 0x04 } else { 0x00 };
                hdr.push(0x80 | align_bit);
                hdr.push(pts_dts_flags << 6);
                hdr.push((ts_len + header_size) as u8);
                if let Some(pts) = pts_90 {
                    let mut ts_buf = [0u8; 5];
                    let prefix = if dts_90.is_some() { 0x03 } else { 0x02 };
                    write_pes_timestamp(&mut ts_buf, prefix, pts);
                    hdr.extend_from_slice(&ts_buf);
                }
                if let Some(dts) = dts_90 {
                    let mut ts_buf = [0u8; 5];
                    write_pes_timestamp(&mut ts_buf, 0x01, dts);
                    hdr.extend_from_slice(&ts_buf);
                }
                if header_size > 0 {
                    hdr.resize(hdr.len() + header_size, 0xff);
                }
            } else {
                let pes_pkt_len = chunk_len.min(u16::MAX as usize) as u16;
                hdr.extend_from_slice(&pes_pkt_len.to_be_bytes());
            }

            let mut pkt_data = Vec::with_capacity(hdr.len() + chunk_len);
            pkt_data.extend_from_slice(&hdr);
            pkt_data.extend_from_slice(&frame.data[offset..offset + chunk_len]);

            let mut pes_frame = VlcFrame::new(pkt_data);
            pes_frame.pts = frame.pts;
            pes_frame.dts = frame.dts;
            pes_frame.length = if total_len == 0 {
                frame.length
            } else {
                ((frame.length as i128) * (chunk_len as i128) / (total_len as i128)) as VlcTick
            };
            pes_frame.flags = if first {
                frame.flags
            } else {
                frame.flags | BLOCK_FLAG_NO_KEYFRAME
            };
            out.push(pes_frame);

            offset += chunk_len;
            first = false;
            if offset >= total_len {
                break;
            }
        }
    }
    out
}

/// Packetizes a PSI section (with leading pointer_field `0x00`) into 188-byte TS packets (`PEStoTS`).
pub fn psi_section_to_ts(
    section: &[u8],
    stream: &mut TsMuxStream,
    chain: &mut BufferChain,
) {
    let mut payload = Vec::with_capacity(1 + section.len());
    payload.push(0x00); // pointer_field
    payload.extend_from_slice(section);

    let mut offset = 0usize;
    let mut first = true;
    while offset < payload.len() {
        let copy_len = (payload.len() - offset).min(TS_PAYLOAD_MAX);
        let mut pkt = vec![0xffu8; TS_PACKET_SIZE];
        pkt[0] = TS_SYNC_BYTE;
        pkt[1] = (if first { 0x40 } else { 0x00 }) | (((stream.pid >> 8) & 0x1f) as u8);
        pkt[2] = (stream.pid & 0xff) as u8;
        pkt[3] = 0x10 | (stream.continuity_counter & 0x0f);
        stream.continuity_counter = (stream.continuity_counter + 1) % 16;

        pkt[4..4 + copy_len].copy_from_slice(&payload[offset..offset + copy_len]);
        // Unused trailing bytes in a PSI TS packet are already 0xff stuffed.
        let mut frame = VlcFrame::new(pkt);
        frame.pts = 0;
        frame.dts = 0;
        frame.length = 0;
        chain.append(frame);

        offset += copy_len;
        first = false;
    }
}

/// Builds a PAT PSI section and emits its TS packet(s) into `chain` (`BuildPAT`).
pub fn build_pat(
    tsid: u16,
    pat_version: u8,
    pat_stream: &mut TsMuxStream,
    pmts: &[TsMuxStream],
    program_numbers: &[u16],
    chain: &mut BufferChain,
) {
    let count = pmts.len().min(program_numbers.len());
    let section_len = 5 + count * 4 + 4; // transport_stream_id..last_section + programs + CRC32
    let mut sec = Vec::with_capacity(3 + section_len);
    sec.push(0x00); // table_id = PAT
    let len_hi = 0x80 | 0x30 | (((section_len >> 8) & 0x0f) as u8);
    sec.push(len_hi);
    sec.push((section_len & 0xff) as u8);
    sec.extend_from_slice(&tsid.to_be_bytes());
    sec.push(0xc0 | ((pat_version & 0x1f) << 1) | 0x01); // current_next = 1
    sec.push(0x00); // section_number
    sec.push(0x00); // last_section_number
    for i in 0..count {
        sec.extend_from_slice(&program_numbers[i].to_be_bytes());
        let pid = pmts[i].pid;
        sec.push(0xe0 | (((pid >> 8) & 0x1f) as u8));
        sec.push((pid & 0xff) as u8);
    }
    let crc = mpeg2_crc32(&sec);
    sec.extend_from_slice(&crc.to_be_bytes());

    pat_stream.pid = PAT_PID;
    psi_section_to_ts(&sec, pat_stream, chain);
}

/// Mapped stream entry passed to `build_pmt` (`pes_mapped_stream_t`).
pub struct MappedStreamRef<'a> {
    pub mapped_prog: usize,
    pub stream_type: u8,
    pub pid: u16,
    pub langs: &'a [[u8; 4]],
}

/// Builds PMT PSI section(s) for each configured program and emits TS packet(s) (`BuildPMT`).
#[allow(clippy::too_many_arguments)]
pub fn build_pmt(
    pmt_version: u8,
    pcr_pid: u16,
    pmts: &mut [TsMuxStream],
    program_numbers: &[u16],
    mapped: &[MappedStreamRef<'_>],
    chain: &mut BufferChain,
) {
    let count = pmts.len().min(program_numbers.len());
    for prog_idx in 0..count {
        let mut es_bytes = Vec::new();
        for s in mapped {
            if s.mapped_prog != prog_idx {
                continue;
            }
            es_bytes.push(s.stream_type);
            es_bytes.push(0xe0 | (((s.pid >> 8) & 0x1f) as u8));
            es_bytes.push((s.pid & 0xff) as u8);

            // ISO 639 language descriptor (tag 0x0a) when languages are present
            let valid_langs: Vec<&[u8; 4]> =
                s.langs.iter().filter(|l| l[0] != 0).collect();
            if valid_langs.is_empty() {
                es_bytes.push(0xf0);
                es_bytes.push(0x00);
            } else {
                let desc_payload_len = valid_langs.len() * 4;
                let es_info_len = 2 + desc_payload_len;
                es_bytes.push(0xf0 | (((es_info_len >> 8) & 0x0f) as u8));
                es_bytes.push((es_info_len & 0xff) as u8);
                es_bytes.push(0x0a); // ISO_639_language_descriptor
                es_bytes.push(desc_payload_len as u8);
                for l in valid_langs {
                    es_bytes.extend_from_slice(l);
                }
            }
        }

        let section_len = 9 + es_bytes.len() + 4;
        let mut sec = Vec::with_capacity(3 + section_len);
        sec.push(0x02); // table_id = PMT
        sec.push(0x80 | 0x30 | (((section_len >> 8) & 0x0f) as u8));
        sec.push((section_len & 0xff) as u8);
        sec.extend_from_slice(&program_numbers[prog_idx].to_be_bytes());
        sec.push(0xc0 | ((pmt_version & 0x1f) << 1) | 0x01);
        sec.push(0x00); // section_number
        sec.push(0x00); // last_section_number
        sec.push(0xe0 | (((pcr_pid >> 8) & 0x1f) as u8));
        sec.push((pcr_pid & 0xff) as u8);
        sec.push(0xf0); // program_info_length hi
        sec.push(0x00); // program_info_length lo
        sec.extend_from_slice(&es_bytes);
        let crc = mpeg2_crc32(&sec);
        sec.extend_from_slice(&crc.to_be_bytes());

        psi_section_to_ts(&sec, &mut pmts[prog_idx], chain);
    }
}

// ============================================================================
// Standalone Frame / Packet Helper Functions Ported From `ts.c`
// ============================================================================

/// Prepends Opus-in-MPEG-TS access unit header (`Pack_Opus`).
pub fn pack_opus(mut data: VlcFrame) -> VlcFrame {
    let payload_len = data.data.len();
    let quot = payload_len / 255;
    let rem = (payload_len % 255) as u8;
    let hdr_len = 2 + quot + 1;
    let mut out = Vec::with_capacity(hdr_len + payload_len);
    out.push(0x7f);
    out.push(0xe0);
    out.resize(2 + quot, 0xff);
    out.push(rem);
    out.extend_from_slice(&data.data);
    data.data = out;
    data
}

/// Prepends a 7-byte ADTS header to raw AAC frame (`Add_ADTS`).
pub fn add_adts(mut data: VlcFrame, fmt: &MuxEsFormat) -> VlcFrame {
    if fmt.extra.len() < 2 {
        return data;
    }
    let frame_length = data.data.len() + ADTS_HEADER_SIZE;
    let index = (((fmt.extra[0] as usize) << 1) | ((fmt.extra[1] as usize) >> 7)) & 0x0f;
    let profile = ((fmt.extra[0] >> 3) as usize).saturating_sub(1);

    if index == 0x0f && fmt.extra.len() < 5 {
        return data;
    }
    let channels = (fmt.extra[if index == 0x0f { 4 } else { 1 }] >> 3) & 0x0f;

    let mut hdr = [0u8; ADTS_HEADER_SIZE];
    hdr[0] = 0xff;
    hdr[1] = 0xf1;
    hdr[2] = (((profile & 0x03) << 6) | ((index & 0x0f) << 2) | (((channels as usize) >> 2) & 0x01))
        as u8;
    hdr[3] = ((channels << 6) | (((frame_length >> 11) & 0x03) as u8)) as u8;
    let fullness: usize = 0x7ff;
    hdr[4] = ((frame_length >> 3) & 0xff) as u8;
    hdr[5] = (((frame_length & 0x07) << 5) | ((fullness >> 6) & 0x1f)) as u8;
    hdr[6] = ((fullness & 0x3f) << 2) as u8;

    let mut out = Vec::with_capacity(frame_length);
    out.extend_from_slice(&hdr);
    out.extend_from_slice(&data.data);
    data.data = out;
    data
}

/// Encapsulates JPEG-2000 codestream in `elsm` PES header (`Encap_J2K`).
pub fn encap_j2k(mut data: VlcFrame, fmt: &MuxEsFormat) -> Option<VlcFrame> {
    let mut offset = 0usize;
    let mut found_jp2c = false;
    while data.data.len() > 8 && data.data.len() - offset > 8 {
        let size = u32::from_be_bytes([
            data.data[offset],
            data.data[offset + 1],
            data.data[offset + 2],
            data.data[offset + 3],
        ]) as usize;
        let box_fcc = VlcFourcc::from_bytes([
            data.data[offset + 4],
            data.data[offset + 5],
            data.data[offset + 6],
            data.data[offset + 7],
        ]);
        if data.data.len() - offset < size || size < 8 {
            found_jp2c = false;
            break;
        } else if box_fcc == J2K_BOX_JP2C {
            found_jp2c = true;
            break;
        }
        offset += size;
    }

    if !found_jp2c {
        return None;
    }

    if offset < 38 {
        let prepend = 38 - offset;
        let mut buf = Vec::with_capacity(prepend + data.data.len());
        buf.resize(prepend, 0);
        buf.extend_from_slice(&data.data);
        data.data = buf;
    } else if offset > 38 {
        data.data.drain(..(offset - 38));
    }

    let profile = j2k_get_profile(
        fmt.visible_width,
        fmt.visible_height,
        fmt.frame_rate,
        fmt.frame_rate_base,
        true,
    );
    let (min_mbps, max_mbps) = profile.rates_mbps();
    let min_rate = min_mbps.saturating_mul(1_000_000);
    let max_rate = max_mbps.saturating_mul(1_000_000);

    let s = sec_from_vlc_tick(data.pts.max(0)) as u64;
    let m = s / 60;
    let h = m / 60;
    let l = if fmt.frame_rate == 0 {
        CLOCK_FREQ as u64
    } else {
        ((fmt.frame_rate_base as u64) * (CLOCK_FREQ as u64) / (fmt.frame_rate as u64)).max(1)
    };
    let f = ((data.pts.max(0) as u64) % (CLOCK_FREQ as u64)) / l;

    let buf = &mut data.data;
    buf[0..8].copy_from_slice(b"elsmfrat");
    buf[8..10].copy_from_slice(&(fmt.frame_rate_base as u16).to_be_bytes());
    buf[10..12].copy_from_slice(&(fmt.frame_rate as u16).to_be_bytes());
    buf[12..16].copy_from_slice(b"brat");
    buf[16..20].copy_from_slice(&max_rate.to_be_bytes());
    buf[20..24].copy_from_slice(&min_rate.to_be_bytes());
    buf[24..28].copy_from_slice(b"tcod");
    buf[28] = h as u8;
    buf[29] = (m % 60) as u8;
    buf[30] = (s % 60) as u8;
    buf[31] = f as u8;
    buf[32..36].copy_from_slice(b"bcol");
    buf[36] = j2k_get_color_spec(fmt.color) as u8;
    buf[37] = 0;

    Some(data)
}

/// Repacks MPEG audio FIFO packets into fixed 170-byte payloads (`FixPES`).
pub fn fix_pes(fifo: &mut VecDeque<VlcFrame>) -> Option<VlcFrame> {
    let front_len = fifo.front()?.data.len();
    if front_len == STD_PES_PAYLOAD {
        return fifo.pop_front();
    }
    if front_len > STD_PES_PAYLOAD {
        let front = fifo.front_mut()?;
        let mut new_frame = VlcFrame::new(front.data[..STD_PES_PAYLOAD].to_vec());
        new_frame.pts = front.pts;
        new_frame.dts = front.dts;
        new_frame.length =
            ((front.length as i128) * (STD_PES_PAYLOAD as i128) / (front_len as i128)) as VlcTick;
        front.data.drain(..STD_PES_PAYLOAD);
        front.pts += new_frame.length;
        front.dts += new_frame.length;
        front.length -= new_frame.length;
        front.flags |= BLOCK_FLAG_NO_KEYFRAME;
        return Some(new_frame);
    }

    let mut data = fifo.pop_front()?;
    let orig_size = data.data.len();
    if let Some(next) = fifo.front_mut() {
        if (data.flags & BLOCK_FLAG_NO_KEYFRAME) != 0 {
            data.flags &= !BLOCK_FLAG_NO_KEYFRAME;
            data.pts = next.pts;
            data.dts = next.dts;
        }
        let copy_len = (STD_PES_PAYLOAD - orig_size).min(next.data.len());
        data.data.extend_from_slice(&next.data[..copy_len]);
        let next_len = next.data.len().max(1);
        let offset = ((next.length as i128) * (copy_len as i128) / (next_len as i128)) as VlcTick;
        if next.pts != 0 {
            next.pts += offset;
        }
        if next.dts != 0 {
            next.dts += offset;
        }
        next.length -= offset;
        next.data.drain(..copy_len);
        next.flags |= BLOCK_FLAG_NO_KEYFRAME;
        if next.data.is_empty() {
            fifo.pop_front();
        }
    }
    Some(data)
}

/// Encodes a 90 kHz PCR timestamp into the adaptation field of a TS packet (`TSSetPCR`).
pub fn ts_set_pcr(ts_packet: &mut [u8], dts: VlcTick) {
    if ts_packet.len() < 12 {
        return;
    }
    let pcr = to_scale_nz(dts) as u64;
    ts_packet[6] = ((pcr >> 25) & 0xff) as u8;
    ts_packet[7] = ((pcr >> 17) & 0xff) as u8;
    ts_packet[8] = ((pcr >> 9) & 0xff) as u8;
    ts_packet[9] = ((pcr >> 1) & 0xff) as u8;
    ts_packet[10] = (((pcr << 7) & 0x80) as u8) | 0x7e;
    ts_packet[11] = 0; // PCR extension = 0
}

// ============================================================================
// Option Parsing Helpers (`muxpmt`, `program-pmt`, `sdtdesc`)
// ============================================================================

/// Parses a C `strtoul(..., 0)`-style integer prefix (decimal or `0x`/`0X` hex).
fn parse_c_uint_token(s: &str) -> (u16, &str) {
    let trimmed = s.trim_start();
    if trimmed.is_empty() {
        return (0, "");
    }
    let (radix, digits_str, prefix_len) =
        if let Some(rest) = trimmed.strip_prefix("0x").or_else(|| trimmed.strip_prefix("0X")) {
            (16u32, rest, 2usize)
        } else {
            (10u32, trimmed, 0usize)
        };
    let end = digits_str
        .find(|c: char| !c.is_digit(radix))
        .unwrap_or(digits_str.len());
    if end == 0 {
        return (0, trimmed);
    }
    let val = u32::from_str_radix(&digits_str[..end], radix).unwrap_or(0) as u16;
    (val, &trimmed[prefix_len + end..])
}

/// Parses `--sout-ts-muxpmt` into `(num_pmt, sorted_pmtmap)`.
pub fn parse_muxpmt(spec: &str) -> (usize, Vec<PmtMap>) {
    let mut num_pmt = 1usize;
    let mut map = Vec::new();
    let mut rest = Some(spec);

    while let Some(cur) = rest {
        let (pid, tail) = parse_c_uint_token(cur);
        rest = tail.chars().next().map(|c| &tail[c.len_utf8()..]);

        if pid == 0 {
            if num_pmt < MAX_PMT {
                num_pmt += 1;
            }
        } else if map.len() < MAX_PMT_PID {
            map.push(PmtMap {
                pid: pid as i32,
                prog: num_pmt - 1,
            });
        }
    }

    map.sort_by_key(|m| m.pid);
    (num_pmt, map)
}

/// Parses `--sout-ts-program-pmt` into program numbers per PMT.
pub fn parse_program_pmt(spec: Option<&str>, num_pmt: usize) -> [u16; MAX_PMT] {
    let mut programs = [0u16; MAX_PMT];
    if let Some(s) = spec.filter(|s| !s.is_empty()) {
        let mut rest = Some(s);
        let mut idx = 0usize;
        while let Some(cur) = rest {
            let (prog, tail) = parse_c_uint_token(cur);
            rest = tail.chars().next().map(|c| &tail[c.len_utf8()..]);
            if prog != 0 && idx < MAX_PMT {
                programs[idx] = prog;
                idx += 1;
            }
        }
    } else {
        for (i, slot) in programs.iter_mut().take(num_pmt).enumerate() {
            *slot = (i + 1) as u16;
        }
    }
    programs
}

/// Parses `--sout-ts-sdtdesc` (`provider1,service1,provider2,service2,...`).
pub fn parse_sdt_descs(spec: &str) -> Vec<SdtDesc> {
    let mut descs = Vec::new();
    for (i, tok) in spec.split(',').take(MAX_SDT_DESC * 2).enumerate() {
        let pair_idx = i / 2;
        if descs.len() <= pair_idx {
            descs.push(SdtDesc::default());
        }
        if i % 2 == 1 {
            descs[pair_idx].service_name = Some(tok.to_string());
        } else {
            descs[pair_idx].provider = Some(tok.to_string());
        }
    }
    descs
}

// ============================================================================
// TsMuxer State Machine (`sout_mux_sys_t`)
// ============================================================================

/// Pure-Rust MPEG-II Transport Stream muxer (`modules/mux/mpeg/ts.c`).
pub struct TsMuxer {
    pub standard: TsMuxStandard,
    pub es_id_pid: bool,
    pub pid_video: u16,
    pub pid_audio: u16,
    pub pid_spu: u16,

    pub tsid: u16,
    pub num_pmt: usize,
    pub pat_version_number: u8,
    pub pat: TsMuxStream,

    pub pmt_version_number: u8,
    pub pmt: [TsMuxStream; MAX_PMT],
    pub pmtmap: Vec<PmtMap>,
    pub pmt_program_number: [u16; MAX_PMT],
    pub data_alignment: bool,

    pub sdt: SdtPsi,

    pub shaping_delay: VlcTick,
    pub pcr_delay: VlcTick,
    pub dts_delay: VlcTick,
    pub first_dts: VlcTick,
    pub use_key_frames: bool,
    pub pcr: VlcTick,

    pub inputs: Vec<MuxInput>,
    pub pcr_input_idx: Option<usize>,
    next_input_id: usize,

    pub csa: Option<Arc<Mutex<Box<dyn CsaCipher>>>>,
    pub csa_pkt_size: usize,
    pub crypt_audio: bool,
    pub crypt_video: bool,

    configured_pid_video: u16,
    configured_pid_audio: u16,
    configured_pid_spu: u16,
}

impl TsMuxer {
    /// Initializes a new MPEG-TS muxer (`Open`).
    pub fn open(cfg: &TsMuxConfig) -> VlcResult<Self> {
        let (num_pmt, pmtmap) = match cfg.muxpmt.as_deref().filter(|s| !s.is_empty()) {
            Some(spec) => parse_muxpmt(spec),
            None => (1, Vec::new()),
        };

        let r0 = cfg.entropy_seed;
        let r1 = r0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let r2 = r1.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let r3 = r2.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);

        let pat_version_number = (r0 & 0x1f) as u8;
        let tsid = cfg.tsid.filter(|&v| v != 0).unwrap_or((r1 & 0xffff) as u16);
        let netid = cfg
            .netid
            .filter(|&v| v != 0)
            .map(|v| v as i32)
            .unwrap_or_else(|| (0xff00 | (r2 & 0xfa)) as i32);
        let pmt_version_number = (r3 & 0x1f) as u8;

        let mut sdt = SdtPsi {
            ts: TsMuxStream {
                pid: SDT_PID,
                ..TsMuxStream::default()
            },
            netid,
            desc: Vec::new(),
        };
        if let Some(desc) = cfg.sdtdesc.as_deref().filter(|s| !s.is_empty()) {
            sdt.desc = parse_sdt_descs(desc);
        }

        let pmt_program_number = parse_program_pmt(cfg.program_pmt.as_deref(), num_pmt);
        let mut pmt: [TsMuxStream; MAX_PMT] = std::array::from_fn(|_| TsMuxStream::default());
        for (i, slot) in pmt.iter_mut().take(num_pmt).enumerate() {
            slot.pid = cfg.pid_pmt.saturating_add(i as u16);
        }

        let shaping_ms = if cfg.shaping_ms <= 0 {
            DEFAULT_SHAPING_MS
        } else {
            cfg.shaping_ms
        };
        let pcr_ms = if cfg.pcr_ms <= 0 || cfg.pcr_ms >= shaping_ms {
            DEFAULT_PCR_MS
        } else {
            cfg.pcr_ms
        };

        let mut muxer = Self {
            standard: cfg.standard,
            es_id_pid: cfg.es_id_pid,
            pid_video: cfg.pid_video,
            pid_audio: cfg.pid_audio,
            pid_spu: cfg.pid_spu,
            tsid,
            num_pmt,
            pat_version_number,
            pat: TsMuxStream {
                pid: PAT_PID,
                ..TsMuxStream::default()
            },
            pmt_version_number,
            pmt,
            pmtmap,
            pmt_program_number,
            data_alignment: cfg.data_alignment,
            sdt,
            shaping_delay: vlc_tick_from_ms(shaping_ms),
            pcr_delay: vlc_tick_from_ms(pcr_ms),
            dts_delay: vlc_tick_from_ms(cfg.dts_delay_ms),
            first_dts: 0,
            use_key_frames: cfg.use_key_frames,
            pcr: 0,
            inputs: Vec::new(),
            pcr_input_idx: None,
            next_input_id: 1,
            csa: None,
            csa_pkt_size: DEFAULT_CSA_PKT_SIZE,
            crypt_audio: cfg.crypt_audio,
            crypt_video: cfg.crypt_video,
            configured_pid_video: cfg.pid_video,
            configured_pid_audio: cfg.pid_audio,
            configured_pid_spu: cfg.pid_spu,
        };

        muxer.setup_csa(cfg);
        Ok(muxer)
    }

    /// Initializes CSA state if `csa_ck` is configured (`csaSetup`).
    fn setup_csa(&mut self, cfg: &TsMuxConfig) {
        let Some(ck_str) = cfg.csa_ck.as_deref().filter(|s| !s.is_empty()) else {
            return;
        };
        let Ok(odd_cw) = parse_csa_cw(ck_str) else {
            return;
        };
        let even_cw = cfg
            .csa2_ck
            .as_deref()
            .filter(|s| !s.is_empty())
            .and_then(|s| parse_csa_cw(s).ok())
            .unwrap_or(odd_cw);
        let active_key = CsaActiveKey::parse(&cfg.csa_use).unwrap_or(CsaActiveKey::Odd);

        let backend: Box<dyn CsaCipher> = Box::new(CsaState {
            odd_cw,
            even_cw,
            active_key,
        });
        self.csa = Some(Arc::new(Mutex::new(backend)));
        self.crypt_audio = cfg.crypt_audio;
        self.crypt_video = cfg.crypt_video;
        self.csa_pkt_size = if cfg.csa_pkt < MIN_CSA_PKT_SIZE || cfg.csa_pkt > MAX_CSA_PKT_SIZE {
            DEFAULT_CSA_PKT_SIZE
        } else {
            cfg.csa_pkt
        };
    }

    /// Updates CSA odd or even key at runtime (`ChangeKeyCallback`).
    pub fn change_csa_key(&self, ck: &str, odd: bool) -> VlcResult<()> {
        let parsed = parse_csa_cw(ck)?;
        let Some(csa) = &self.csa else {
            return Err(VlcError::InvalidArg("CSA is not configured".to_string()));
        };
        let mut guard = csa
            .lock()
            .map_err(|_| VlcError::Generic("CSA mutex poisoned".to_string()))?;
        guard.set_cw(parsed, odd);
        Ok(())
    }

    /// Switches active CSA key at runtime (`ActiveKeyCallback`).
    pub fn set_active_csa_key(&self, use_val: &str) -> VlcResult<()> {
        let key = CsaActiveKey::parse(use_val)?;
        let Some(csa) = &self.csa else {
            return Err(VlcError::InvalidArg("CSA is not configured".to_string()));
        };
        let mut guard = csa
            .lock()
            .map_err(|_| VlcError::Generic("CSA mutex poisoned".to_string()))?;
        guard.use_key(key);
        Ok(())
    }

    /// Handles muxer control queries (`Control`).
    pub fn control(&self, query: MuxControlQuery) -> MuxControlResponse {
        match query {
            MuxControlQuery::CanAddStreamWhileMuxing => MuxControlResponse::Bool(true),
            MuxControlQuery::GetMime => MuxControlResponse::Mime("video/mp2t".to_string()),
        }
    }

    /// Finds the next unallocated PID starting at `pid_start` (`GetNextFreePID`).
    fn get_next_free_pid(&self, mut pid_start: u16) -> u16 {
        let span = (MAX_PID - MIN_PID + 1) as usize;
        for _ in 0..span {
            if pid_start > MAX_PID || pid_start < MIN_PID {
                pid_start = MIN_PID;
            }
            let used_by_pmt = self.pmt[..self.num_pmt].iter().any(|p| p.pid == pid_start);
            let used_by_input = self.inputs.iter().any(|s| s.ts.pid == pid_start);
            if !used_by_pmt && !used_by_input {
                return pid_start;
            }
            pid_start = pid_start.saturating_add(1);
        }
        pid_start
    }

    /// Allocates and advances the PID cursor for an ES category (`AllocatePID`).
    fn allocate_pid(&mut self, cat: EsCategory) -> u16 {
        let start = match cat {
            EsCategory::Video => self.pid_video,
            EsCategory::Audio => self.pid_audio,
            EsCategory::Spu | EsCategory::Unknown | EsCategory::Data => self.pid_spu,
        };
        let pid = self.get_next_free_pid(start);
        let next = pid.saturating_add(1);
        match cat {
            EsCategory::Video => self.pid_video = next,
            EsCategory::Audio => self.pid_audio = next,
            EsCategory::Spu | EsCategory::Unknown | EsCategory::Data => self.pid_spu = next,
        }
        pid
    }

    /// Selects the PCR reference input stream, preferring `EsCategory::Video` (`SelectPCRStream`).
    fn select_pcr_stream(&mut self, removed_idx: Option<usize>) {
        if removed_idx.is_some() {
            self.pcr_input_idx = None;
        }
        for (i, input) in self.inputs.iter().enumerate() {
            if Some(i) == removed_idx {
                continue;
            }
            let current_is_video = self
                .pcr_input_idx
                .and_then(|idx| self.inputs.get(idx))
                .is_some_and(|inp| inp.fmt.cat == EsCategory::Video);

            if input.fmt.cat == EsCategory::Video && !current_is_video {
                self.pcr_input_idx = Some(i);
                break;
            } else if input.fmt.cat != EsCategory::Spu && self.pcr_input_idx.is_none() {
                self.pcr_input_idx = Some(i);
            }
        }
    }

    /// Adds an elementary stream input and returns its `input_id` (`AddStream`).
    pub fn add_stream(&mut self, fmt: MuxEsFormat) -> VlcResult<usize> {
        let pid = if self.es_id_pid {
            (fmt.id as u16) & 0x1fff
        } else {
            self.allocate_pid(fmt.cat)
        };

        let mut ts = TsMuxStream {
            pid,
            ..TsMuxStream::default()
        };
        let mut pes = PesMuxStream::default();
        fill_pmt_es_params(self.standard, &fmt, &mut ts, &mut pes)?;

        let total_langs = 1 + fmt.extra_languages.len();
        pes.langs = Vec::with_capacity(total_langs);
        for i in 0..total_langs {
            let lang_opt = if i == 0 {
                fmt.language.as_deref()
            } else {
                Some(fmt.extra_languages[i - 1].as_str())
            };
            if let Some(code) = lang_opt.and_then(find_iso639_2t) {
                pes.langs.push([code[0], code[1], code[2], 0x00]);
            } else {
                pes.langs.push([0, 0, 0, 0]);
            }
        }

        ts.scramble = match fmt.cat {
            EsCategory::Video => self.crypt_video && self.csa.is_some(),
            EsCategory::Audio => self.crypt_audio && self.csa.is_some(),
            _ => false,
        };

        let input_id = self.next_input_id;
        self.next_input_id += 1;

        self.inputs.push(MuxInput {
            input_id,
            fmt,
            fifo: VecDeque::new(),
            ts,
            pes,
            state: PesState::default(),
        });

        self.pmt_version_number = (self.pmt_version_number + 1) % 32;
        self.select_pcr_stream(None);

        Ok(input_id)
    }

    /// Removes an input stream by `input_id` (`DelStream`).
    pub fn del_stream(&mut self, input_id: usize) -> bool {
        let Some(pos) = self.inputs.iter().position(|inp| inp.input_id == input_id) else {
            return false;
        };
        let removed_pid = self.inputs[pos].ts.pid;
        if self.pcr_input_idx == Some(pos) {
            self.select_pcr_stream(Some(pos));
        }

        self.inputs.remove(pos);
        // Re-adjust pcr_input_idx if it shifted left after Vec::remove.
        if let Some(pcr_idx) = self.pcr_input_idx {
            if pcr_idx > pos {
                self.pcr_input_idx = Some(pcr_idx - 1);
            }
        }

        if self.configured_pid_video > 0 && self.configured_pid_video == removed_pid {
            self.pid_video = self.configured_pid_video;
        }
        if self.configured_pid_audio > 0 && self.configured_pid_audio == removed_pid {
            self.pid_audio = self.configured_pid_audio;
        }
        if self.configured_pid_spu > 0 && self.configured_pid_spu == removed_pid {
            self.pid_spu = self.configured_pid_spu;
        }

        self.pmt_version_number = (self.pmt_version_number + 1) % 32;
        true
    }

    /// Pushes an access unit frame into the specified input stream's FIFO.
    pub fn send_frame(&mut self, input_id: usize, frame: VlcFrame) -> VlcResult<()> {
        let input = self
            .inputs
            .iter_mut()
            .find(|inp| inp.input_id == input_id)
            .ok_or_else(|| VlcError::NotFound(format!("unknown input_id {input_id}")))?;
        input.fifo.push_back(frame);
        Ok(())
    }

    /// Computes frame duration from the input's FIFO or format parameters (`SetBlockDuration`).
    fn set_block_duration(input: &MuxInput, data: &mut VlcFrame) {
        if input.fmt.cat != EsCategory::Spu && !input.fifo.is_empty() {
            let next = &input.fifo[0];
            let diff = next.dts - data.dts;
            if diff > 0 && (next.flags & BLOCK_FLAG_DISCONTINUITY) == 0 {
                data.length = diff;
            } else if data.length == 0 {
                if input.fmt.cat == EsCategory::Video
                    && input.fmt.frame_rate > 0
                    && input.fmt.frame_rate_base > 0
                {
                    data.length = vlc_tick_from_samples(
                        input.fmt.frame_rate as i64,
                        input.fmt.frame_rate_base,
                    );
                } else if input.fmt.cat == EsCategory::Audio
                    && input.fmt.bytes_per_frame > 0
                    && input.fmt.frame_length > 0
                {
                    data.length = (data.data.len() as i64) * (input.fmt.frame_length as i64)
                        / (input.fmt.bytes_per_frame as i64);
                } else if let Some(first_pes) = input.state.chain_pes.peek() {
                    data.length = first_pes.length;
                } else if next.length > 0 {
                    data.length = next.length;
                } else {
                    data.length = vlc_tick_from_ms(1);
                }
            }
        } else if input.fmt.codec != CODEC_SUBT {
            data.length = vlc_tick_from_ms(1);
        }
    }

    /// Emits PAT packets into `chain` (`GetPAT`).
    pub fn get_pat(&mut self, chain: &mut BufferChain) {
        build_pat(
            self.tsid,
            self.pat_version_number,
            &mut self.pat,
            &self.pmt[..self.num_pmt],
            &self.pmt_program_number[..self.num_pmt],
            chain,
        );
    }

    /// Emits PMT packets into `chain` (`GetPMT`).
    pub fn get_pmt(&mut self, chain: &mut BufferChain) {
        let pcr_pid = self
            .pcr_input_idx
            .and_then(|idx| self.inputs.get(idx))
            .map(|inp| inp.ts.pid)
            .unwrap_or(0x1fff);

        let pmtmap = &self.pmtmap;
        let mapped: Vec<MappedStreamRef<'_>> = self
            .inputs
            .iter()
            .map(|input| {
                let id = input.fmt.id;
                let prog = pmtmap
                    .binary_search_by_key(&id, |m| m.pid)
                    .ok()
                    .map(|idx| pmtmap[idx].prog)
                    .unwrap_or(0);
                MappedStreamRef {
                    mapped_prog: prog,
                    stream_type: input.ts.stream_type,
                    pid: input.ts.pid,
                    langs: &input.pes.langs,
                }
            })
            .collect();

        build_pmt(
            self.pmt_version_number,
            pcr_pid,
            &mut self.pmt[..self.num_pmt],
            &self.pmt_program_number[..self.num_pmt],
            &mapped,
            chain,
        );
    }

    /// Constructs one 188-byte TS packet from the head PES block of `stream_idx` (`TSNew`).
    fn ts_new(&mut self, stream_idx: usize, emit_pcr: bool) -> VlcFrame {
        let stream = &mut self.inputs[stream_idx];
        let pes_buf_len;
        let pes_dts;
        let pes_length;
        let pes_flags;
        {
            let pes = stream
                .state
                .chain_pes
                .peek()
                .expect("ts_new called on empty chain_pes");
            pes_buf_len = pes.data.len();
            pes_dts = pes.dts;
            pes_length = pes.length;
            pes_flags = pes.flags;
        }

        let new_pes = stream.state.pes_used == 0;
        let payload_max = TS_PAYLOAD_MAX - if emit_pcr { 8 } else { 0 };
        let remaining = pes_buf_len.saturating_sub(stream.state.pes_used);
        let payload_len = remaining.min(payload_max);
        let adaptation_field = emit_pcr || payload_len < payload_max;

        let mut pkt = vec![0xffu8; TS_PACKET_SIZE];
        let mut ts_flags = 0u32;

        if new_pes
            && (pes_flags & BLOCK_FLAG_NO_KEYFRAME) == 0
            && (pes_flags & BLOCK_FLAG_TYPE_I) != 0
        {
            ts_flags |= BLOCK_FLAG_TYPE_I;
        }

        pkt[0] = TS_SYNC_BYTE;
        pkt[1] = (if new_pes { 0x40 } else { 0x00 }) | (((stream.ts.pid >> 8) & 0x1f) as u8);
        pkt[2] = (stream.ts.pid & 0xff) as u8;
        pkt[3] = (if adaptation_field { 0x30 } else { 0x10 }) | (stream.ts.continuity_counter & 0x0f);

        stream.ts.continuity_counter = (stream.ts.continuity_counter + 1) % 16;
        stream.ts.discontinuity = (pes_flags & BLOCK_FLAG_DISCONTINUITY) != 0;

        if adaptation_field {
            let mut stuffing = payload_max - payload_len;
            if emit_pcr {
                ts_flags |= BLOCK_FLAG_FOR_PCR;
                pkt[4] = (7 + stuffing) as u8;
                pkt[5] = 1 << 4; // PCR_flag
                if stream.ts.discontinuity {
                    pkt[5] |= 0x80;
                    stream.ts.discontinuity = false;
                }
                // Bytes [12..12+stuffing] are already 0xff.
            } else {
                stuffing -= 1;
                pkt[4] = stuffing as u8;
                if stuffing > 0 {
                    pkt[5] = 0;
                    // Bytes [6..6+stuffing-1] are already 0xff.
                }
            }
        }

        // Copy payload
        let start = stream.state.pes_used;
        let end = start + payload_len;
        let pes = stream
            .state
            .chain_pes
            .peek()
            .expect("chain_pes must still have head");
        pkt[TS_PACKET_SIZE - payload_len..TS_PACKET_SIZE].copy_from_slice(&pes.data[start..end]);

        stream.state.pes_used += payload_len;
        if pes_buf_len > 0 {
            stream.state.pes_dts = pes_dts
                + ((pes_length as i128) * (stream.state.pes_used as i128) / (pes_buf_len as i128))
                    as VlcTick;
            stream.state.pes_length -=
                ((pes_length as i128) * (payload_len as i128) / (pes_buf_len as i128)) as VlcTick;
        }

        if stream.state.pes_used >= pes_buf_len {
            stream.state.chain_pes.get();
            if let Some(next_head) = stream.state.chain_pes.peek() {
                stream.state.pes_dts = next_head.dts;
                stream.state.pes_length = stream.state.chain_pes.iter().map(|b| b.length).sum();
            } else {
                stream.state.pes_dts = 0;
                stream.state.pes_length = 0;
            }
            stream.state.pes_used = 0;
        }

        let mut ts_frame = VlcFrame::new(pkt);
        ts_frame.dts = pes_dts;
        ts_frame.flags = ts_flags;
        ts_frame
    }

    /// Assigns timestamps, encodes PCRs, encrypts if scrambled, and writes to `sink` (`TSDate`).
    fn ts_date(
        &self,
        chain_ts: &mut BufferChain,
        mut pcr_length: VlcTick,
        pcr_dts: VlcTick,
        sink: &mut dyn TsOutputSink,
    ) -> VlcResult<()> {
        let packet_count = chain_ts.depth();
        if packet_count == 0 {
            return Ok(());
        }
        if pcr_length / 1000 <= 0 {
            pcr_length = packet_count as VlcTick;
        }

        let mut out_list = Vec::with_capacity(packet_count);
        for i in 0..packet_count {
            let mut ts = chain_ts.get().expect("packet_count matches depth");
            let new_dts = pcr_dts
                + ((pcr_length as i128) * (i as i128) / (packet_count as i128)) as VlcTick;
            ts.dts = new_dts;
            ts.length = pcr_length / (packet_count as VlcTick);

            if (ts.flags & BLOCK_FLAG_FOR_PCR) != 0 {
                let pcr_val = ts.dts - self.first_dts;
                ts_set_pcr(&mut ts.data, pcr_val);
            }
            if (ts.flags & BLOCK_FLAG_SCRAMBLED) != 0 {
                if let Some(csa) = &self.csa {
                    if let Ok(guard) = csa.lock() {
                        guard.encrypt_packet(&mut ts.data, self.csa_pkt_size);
                    }
                }
            }

            // Shaping latency
            ts.dts += self.shaping_delay * 3 / 2;
            out_list.push(ts);
        }

        sink.write_packets(out_list)?;
        Ok(())
    }

    /// Schedules and rate-shapes TS packets before dating (`TSSchedule`).
    fn ts_schedule(
        &self,
        chain_ts: &mut BufferChain,
        mut pcr_length: VlcTick,
        pcr_dts: VlcTick,
        sink: &mut dyn TsOutputSink,
    ) -> VlcResult<()> {
        let mut new_chain = BufferChain::new();
        let packet_count = chain_ts.depth();
        if packet_count == 0 {
            return Ok(());
        }

        if pcr_length <= 0 {
            pcr_length = packet_count as VlcTick;
        }

        let mut i = 0usize;
        while i < packet_count {
            let Some(ts) = chain_ts.get() else {
                break;
            };
            let ts_dts = ts.dts;
            let new_dts = pcr_dts
                + ((pcr_length as i128) * (i as i128) / (packet_count as i128)) as VlcTick;
            i += 1;
            new_chain.append(ts);

            if ts_dts == 0 || ts_dts + self.dts_delay * 2 / 3 >= new_dts {
                continue;
            }

            let mut max_diff = new_dts - ts_dts;
            let mut cut_dts = ts_dts;

            while let Some(peek) = chain_ts.peek() {
                let step_dts = pcr_dts
                    + ((pcr_length as i128) * (i as i128) / (packet_count as i128)) as VlcTick;
                i += 1;
                if peek.dts >= pcr_dts && step_dts - peek.dts >= max_diff {
                    break;
                }
                let next_ts = chain_ts.get().expect("peek succeeded");
                max_diff = step_dts - next_ts.dts;
                cut_dts = next_ts.dts;
                new_chain.append(next_ts);
            }

            if !new_chain.is_empty() {
                self.ts_date(&mut new_chain, cut_dts - pcr_dts, pcr_dts, sink)?;
            }
            if !chain_ts.is_empty() {
                return self.ts_schedule(
                    chain_ts,
                    pcr_dts + pcr_length - cut_dts,
                    cut_dts,
                    sink,
                );
            }
            return Ok(());
        }

        if !new_chain.is_empty() {
            self.ts_date(&mut new_chain, pcr_length, pcr_dts, sink)?;
        }
        Ok(())
    }

    /// Attempts one shaping window of TS muxing (`MuxStreams`).
    /// Returns `Ok(true)` if a window was muxed, `Ok(false)` when waiting for more data (`-EAGAIN`).
    fn mux_streams(&mut self, sink: &mut dyn TsOutputSink) -> VlcResult<bool> {
        let pcr_idx = match self.pcr_input_idx {
            Some(idx) if idx < self.inputs.len() => idx,
            _ => return Ok(false),
        };

        let mut shaping_delay = if self.inputs[pcr_idx].state.key_frame {
            self.inputs[pcr_idx].state.pes_length
        } else {
            self.shaping_delay
        };

        // 1: Accumulate enough PES packets across all streams.
        let mut ok = true;
        let mut idx_cursor: isize = -1;
        while !ok || idx_cursor < (self.inputs.len() as isize) {
            if idx_cursor == (self.inputs.len() as isize) {
                ok = true;
                idx_cursor = -1;
            }

            let cur_idx = if idx_cursor == -1 {
                pcr_idx
            } else if (idx_cursor as usize) != pcr_idx {
                idx_cursor as usize
            } else {
                idx_cursor += 1;
                continue;
            };
            idx_cursor += 1;

            let pcr_end =
                self.inputs[pcr_idx].state.pes_dts + self.inputs[pcr_idx].state.pes_length;
            let cur_end =
                self.inputs[cur_idx].state.pes_dts + self.inputs[cur_idx].state.pes_length;

            if (cur_idx != pcr_idx || self.inputs[cur_idx].state.pes_length >= shaping_delay)
                && cur_end >= pcr_end
            {
                continue;
            }

            let fifo_len = self.inputs[cur_idx].fifo.len();
            let cat = self.inputs[cur_idx].fmt.cat;
            if fifo_len <= 1 {
                if cat == EsCategory::Audio || cat == EsCategory::Video {
                    return Ok(false); // -EAGAIN
                } else if fifo_len == 0 {
                    continue;
                } else if cat == EsCategory::Spu {
                    let spu_dts = self.inputs[cur_idx].fifo[0].dts;
                    let pcr_dts = self.inputs[pcr_idx].state.pes_dts;
                    let spu_delay = spu_dts - pcr_dts;
                    if spu_delay > shaping_delay && spu_delay < vlc_tick_from_sec(100) {
                        continue;
                    }
                    if spu_delay >= vlc_tick_from_sec(100) || spu_delay < vlc_tick_from_ms(10) {
                        let st = &mut self.inputs[cur_idx].state;
                        st.chain_pes.clean();
                        st.pes_dts = 0;
                        st.pes_used = 0;
                        st.pes_length = 0;
                        continue;
                    }
                }
            }

            ok = false;

            let codec = self.inputs[cur_idx].fmt.codec;
            let mut data_opt = if cur_idx == pcr_idx
                || self.data_alignment
                || (codec != CODEC_MPGA && codec != CODEC_MP2 && codec != CODEC_MP3)
            {
                let mut d = match self.inputs[cur_idx].fifo.pop_front() {
                    Some(f) => f,
                    None => continue,
                };
                if d.dts == VLC_TICK_INVALID {
                    d.dts = d.pts;
                } else if d.pts == VLC_TICK_INVALID {
                    d.pts = d.dts;
                }
                if codec == CODEC_MP4A {
                    d = add_adts(d, &self.inputs[cur_idx].fmt);
                } else if codec == CODEC_OPUS {
                    d = pack_opus(d);
                }
                Some(d)
            } else {
                fix_pes(&mut self.inputs[cur_idx].fifo)
            };

            let Some(mut data) = data_opt.take() else {
                continue;
            };

            Self::set_block_duration(&self.inputs[cur_idx], &mut data);

            if data.dts == VLC_TICK_INVALID {
                continue;
            }

            if self.first_dts == 0 {
                let mut earliest = data.dts;
                for (j, inp) in self.inputs.iter().enumerate() {
                    if j != cur_idx {
                        if let Some(front) = inp.fifo.front() {
                            if front.dts != VLC_TICK_INVALID && front.dts < earliest {
                                earliest = front.dts;
                            }
                        }
                    }
                }
                self.first_dts = earliest;
            }

            let pcr_dts_now = self.inputs[pcr_idx].state.pes_dts;
            let pcr_len_now = self.inputs[pcr_idx].state.pes_length;
            let cur_dts_now = self.inputs[cur_idx].state.pes_dts;
            let cur_len_now = self.inputs[cur_idx].state.pes_length;

            if (pcr_dts_now > 0
                && data.dts.saturating_sub(vlc_tick_from_sec(10)) > pcr_dts_now + pcr_len_now)
                || data.dts.saturating_add(shaping_delay) < cur_dts_now
                || (cur_dts_now > 0
                    && cat != EsCategory::Spu
                    && data.dts.saturating_sub(vlc_tick_from_sec(10)) > cur_dts_now + cur_len_now)
            {
                let st = &mut self.inputs[cur_idx].state;
                st.chain_pes.clean();
                st.pes_dts = 0;
                st.pes_used = 0;
                st.pes_length = 0;
                if cat != EsCategory::Spu {
                    let pcr_st = &mut self.inputs[pcr_idx].state;
                    pcr_st.chain_pes.clean();
                    pcr_st.pes_dts = 0;
                    pcr_st.pes_used = 0;
                    pcr_st.pes_length = 0;
                }
                continue;
            }

            let mut header_size = 0usize;
            let mut max_pes_size = 0usize;
            let mut data_alignment = false;
            let mut extra_frames: Vec<VlcFrame> = Vec::new();

            if cat == EsCategory::Spu {
                if codec == CODEC_SUBT {
                    let orig_len = data.data.len();
                    let mut buf = Vec::with_capacity(orig_len + 2);
                    buf.push(((orig_len >> 8) & 0xff) as u8);
                    buf.push((orig_len & 0xff) as u8);
                    buf.extend_from_slice(&data.data);
                    if buf.len() > 2 && *buf.last().unwrap_or(&1) == 0 {
                        buf.pop();
                    }
                    data.data = buf;

                    if data.length > 0 && (data.data.len() != 1 || data.data[0] != b' ') {
                        let mut spu = VlcFrame::new(vec![0, 1, b' ']);
                        spu.dts = data.dts + data.length;
                        spu.pts = spu.dts;
                        spu.length = vlc_tick_from_ms(1);
                        let pes_spu = es_to_pes(
                            vec![spu],
                            self.inputs[cur_idx].pes.stream_id,
                            true,
                            false,
                            0,
                            0,
                            self.first_dts - self.dts_delay,
                        );
                        extra_frames.extend(pes_spu);
                    }
                } else if codec == CODEC_TELETEXT {
                    header_size = 0x24;
                    data_alignment = true;
                } else if codec == CODEC_DVBS {
                    data_alignment = true;
                }
            } else if cat == EsCategory::Video {
                if codec == CODEC_JPEG2000 {
                    let Some(encap) = encap_j2k(data, &self.inputs[cur_idx].fmt) else {
                        return Err(VlcError::Generic("invalid J2K codestream".to_string()));
                    };
                    data = encap;
                }
            } else if data.length < 0 || data.length > vlc_tick_from_sec(2) {
                data.length = vlc_tick_from_ms(1);
            }

            self.inputs[cur_idx].state.pes_length += data.length;
            if self.inputs[cur_idx].state.pes_dts == 0 {
                self.inputs[cur_idx].state.pes_dts = data.dts;
            }

            if self.inputs[cur_idx].pes.stream_id == 0xa0 && data.pts <= 0 {
                data.pts = data.dts;
            }

            if codec == CODEC_DIRAC
                || codec == CODEC_H264
                || codec == CODEC_HEVC
                || codec == CODEC_VVC
                || codec == CODEC_MP2V
            {
                data_alignment = true;
                max_pes_size = usize::MAX;
            }

            let data_flags = data.flags;
            let mut pes_frames = es_to_pes(
                vec![data],
                self.inputs[cur_idx].pes.stream_id,
                true,
                data_alignment,
                header_size,
                max_pes_size,
                self.first_dts - self.dts_delay,
            );
            pes_frames.extend(extra_frames);
            self.inputs[cur_idx].state.chain_pes.append_many(pes_frames);

            if self.use_key_frames
                && cur_idx == pcr_idx
                && (data_flags & BLOCK_FLAG_TYPE_I) != 0
                && (data_flags & BLOCK_FLAG_NO_KEYFRAME) == 0
                && self.inputs[cur_idx].state.pes_length > vlc_tick_from_ms(400)
            {
                shaping_delay = self.inputs[cur_idx].state.pes_length;
                self.inputs[cur_idx].state.key_frame = true;
            }
        }

        let pcr_length = self.inputs[pcr_idx].state.pes_length;
        self.inputs[pcr_idx].state.key_frame = false;

        // 2: Estimate total TS packet count.
        let pcr_end_target =
            self.inputs[pcr_idx].state.pes_dts + self.inputs[pcr_idx].state.pes_length;
        let mut packet_count: usize = 0;
        for inp in &self.inputs {
            for pes in inp.state.chain_pes.iter() {
                let mut size = pes.data.len();
                let frag = pcr_end_target - pes.dts;
                if pes.length > frag {
                    if frag < 0 {
                        break;
                    }
                    if pes.length > 0 {
                        size = ((size as i128) * (frag as i128) / (pes.length as i128)) as usize;
                    }
                }
                packet_count += (size + 183) / 184;
            }
        }
        if self.pcr_delay > 0 {
            packet_count += ((8 * pcr_length / self.pcr_delay + 175) / 176).max(0) as usize;
        }

        // 3: Mux PES into TS packets.
        let mut chain_ts = BufferChain::new();
        let mut pat_was_previous = true;
        self.get_pat(&mut chain_ts);
        self.get_pmt(&mut chain_ts);
        let mut packet_pos: usize = 0;
        packet_count += chain_ts.depth();
        if packet_count == 0 {
            packet_count = 1;
        }

        let pcr_dts = self.inputs[pcr_idx].state.pes_dts;
        loop {
            let mut selected_idx: Option<usize> = None;
            let mut selected_dts: VlcTick = 0;
            for (i, inp) in self.inputs.iter().enumerate() {
                if inp.state.pes_dts == 0 {
                    continue;
                }
                if selected_idx.is_none() || inp.state.pes_dts < selected_dts {
                    selected_idx = Some(i);
                    selected_dts = inp.state.pes_dts;
                }
            }
            let Some(stream_idx) = selected_idx else {
                break;
            };
            if selected_dts > pcr_dts + pcr_length {
                break;
            }

            let packet_length =
                ((pcr_length as i128) * (packet_pos as i128) / (packet_count as i128)) as VlcTick;
            let mut emit_pcr = false;
            if stream_idx == pcr_idx && pcr_dts + packet_length >= self.pcr + self.pcr_delay {
                emit_pcr = true;
                self.pcr = pcr_dts + packet_length;
            }

            let mut ts = self.ts_new(stream_idx, emit_pcr);
            if self.inputs[stream_idx].ts.scramble {
                ts.flags |= BLOCK_FLAG_SCRAMBLED;
            }
            packet_pos += 1;

            if self.use_key_frames
                && self.inputs[stream_idx].fmt.cat == EsCategory::Video
                && (ts.flags & BLOCK_FLAG_TYPE_I) != 0
            {
                if !pat_was_previous {
                    let start_count = chain_ts.depth();
                    self.get_pat(&mut chain_ts);
                    self.get_pmt(&mut chain_ts);
                    chain_ts.set_header(start_count);
                    packet_count += chain_ts.depth() - start_count;
                } else {
                    chain_ts.set_header(0);
                }
            }
            pat_was_previous = false;
            chain_ts.append(ts);
        }

        // 4: Schedule, date, and emit packets.
        self.ts_schedule(&mut chain_ts, pcr_length, pcr_dts, sink)?;
        Ok(true)
    }

    /// Runs the muxer loop until more input data is required (`Mux`).
    pub fn mux(&mut self, sink: &mut dyn TsOutputSink) -> VlcResult<()> {
        if self.pcr_input_idx.is_none() {
            for inp in &mut self.inputs {
                inp.fifo.clear();
            }
            return Ok(());
        }
        while self.mux_streams(sink)? {}
        Ok(())
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_parsing_and_pcr_encoding() {
        let (num_pmt, map) = parse_muxpmt("0x451,0x200,,0x450,0x201");
        assert_eq!(num_pmt, 2);
        assert_eq!(
            map,
            vec![
                PmtMap { pid: 0x200, prog: 0 },
                PmtMap { pid: 0x201, prog: 1 },
                PmtMap { pid: 0x450, prog: 1 },
                PmtMap { pid: 0x451, prog: 0 },
            ]
        );

        let progs = parse_program_pmt(Some("101,102"), num_pmt);
        assert_eq!(progs[0], 101);
        assert_eq!(progs[1], 102);

        let descs = parse_sdt_descs("ProvA,SvcA,ProvB,SvcB");
        assert_eq!(descs.len(), 2);
        assert_eq!(descs[0].provider.as_deref(), Some("ProvA"));
        assert_eq!(descs[0].service_name.as_deref(), Some("SvcA"));
        assert_eq!(descs[1].provider.as_deref(), Some("ProvB"));
        assert_eq!(descs[1].service_name.as_deref(), Some("SvcB"));

        // Invalid shaping / pcr values fall back to 200ms / 70ms
        let mux = TsMuxer::open(&TsMuxConfig {
            shaping_ms: -5,
            pcr_ms: 500,
            ..TsMuxConfig::default()
        })
        .expect("open succeeds");
        assert_eq!(mux.shaping_delay, vlc_tick_from_ms(200));
        assert_eq!(mux.pcr_delay, vlc_tick_from_ms(70));
        assert_eq!(
            mux.control(MuxControlQuery::GetMime),
            MuxControlResponse::Mime("video/mp2t".to_string())
        );

        // TSSetPCR 90kHz encoding check: 1 second = 90000 ticks
        let mut pkt = [0u8; 188];
        ts_set_pcr(&mut pkt, vlc_tick_from_sec(1));
        let pcr_33 = ((pkt[6] as u64) << 25)
            | ((pkt[7] as u64) << 17)
            | ((pkt[8] as u64) << 9)
            | ((pkt[9] as u64) << 1)
            | (((pkt[10] as u64) & 0x80) >> 7);
        assert_eq!(pcr_33, 90_000);
        assert_eq!(pkt[10] & 0x7e, 0x7e);
        assert_eq!(pkt[11], 0);
    }

    #[test]
    fn test_adts_opus_and_fix_pes() {
        let fmt = MuxEsFormat {
            cat: EsCategory::Audio,
            codec: CODEC_MP4A,
            // AAC-LC (objectType=2), 48kHz (index=3), stereo (channels=2): 0x11 0x90
            extra: vec![0x11, 0x90],
            ..MuxEsFormat::default()
        };
        let aac = VlcFrame::new(vec![0xaa; 100]);
        let adts = add_adts(aac, &fmt);
        assert_eq!(adts.data.len(), 100 + ADTS_HEADER_SIZE);
        assert_eq!(adts.data[0], 0xff);
        assert_eq!(adts.data[1], 0xf1);

        let opus = pack_opus(VlcFrame::new(vec![0x55; 300]));
        assert_eq!(&opus.data[..4], &[0x7f, 0xe0, 0xff, 45]);
        assert_eq!(opus.data.len(), 304);

        let mut fifo = VecDeque::new();
        let mut big = VlcFrame::new(vec![0x11; 200]);
        big.pts = vlc_tick_from_ms(100);
        big.dts = vlc_tick_from_ms(100);
        big.length = vlc_tick_from_ms(20);
        fifo.push_back(big);

        let c1 = fix_pes(&mut fifo).expect("first fixed PES");
        assert_eq!(c1.data.len(), STD_PES_PAYLOAD);
        assert_eq!(fifo.front().map(|f| f.data.len()), Some(30));
    }

    #[test]
    fn test_csa_key_validation_and_scrambling() {
        assert!(parse_csa_cw("short").is_err());
        assert_eq!(
            parse_csa_cw("0x0123456789abcdef").unwrap(),
            [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef]
        );

        let mux = TsMuxer::open(&TsMuxConfig {
            csa_ck: Some("0123456789abcdef".to_string()),
            csa_use: "even".to_string(),
            csa_pkt: 10, // invalid (<12), resets to 188
            ..TsMuxConfig::default()
        })
        .unwrap();
        assert_eq!(mux.csa_pkt_size, 188);
        assert!(mux.set_active_csa_key("bad").is_err());
        assert!(mux.set_active_csa_key("odd").is_ok());
        assert!(mux.change_csa_key("fedcba9876543210", true).is_ok());
    }

    #[test]
    fn test_end_to_end_muxing_emits_pat_pmt_pcr_and_pes() {
        let mut mux = TsMuxer::open(&TsMuxConfig {
            shaping_ms: 40,
            pcr_ms: 20,
            dts_delay_ms: 100,
            ..TsMuxConfig::default()
        })
        .unwrap();

        let vid_id = mux
            .add_stream(MuxEsFormat {
                cat: EsCategory::Video,
                codec: CODEC_H264,
                id: 1,
                frame_rate: 25,
                frame_rate_base: 1,
                ..MuxEsFormat::default()
            })
            .unwrap();
        let aud_id = mux
            .add_stream(MuxEsFormat {
                cat: EsCategory::Audio,
                codec: CODEC_MP4A,
                id: 2,
                language: Some("en".to_string()),
                extra: vec![0x11, 0x90],
                ..MuxEsFormat::default()
            })
            .unwrap();

        assert_eq!(mux.inputs[1].pes.langs[0], *b"eng\0");

        // Feed 3 video frames (0ms, 30ms, 60ms) and 3 audio frames so shaping window completes.
        for i in 0..3 {
            let mut vf = VlcFrame::new(vec![0x00, 0x00, 0x00, 0x01, 0x65, 0xaa, 0xbb]);
            vf.dts = vlc_tick_from_ms(1000 + i * 30);
            vf.pts = vf.dts;
            if i == 0 {
                vf.flags |= BLOCK_FLAG_TYPE_I;
            }
            mux.send_frame(vid_id, vf).unwrap();

            let mut af = VlcFrame::new(vec![0x21; 64]);
            af.dts = vlc_tick_from_ms(1000 + i * 30);
            af.pts = af.dts;
            mux.send_frame(aud_id, af).unwrap();
        }

        let mut sink = VecTsSink::default();
        mux.mux(&mut sink).unwrap();

        assert!(!sink.packets.is_empty());
        let mut saw_pat = false;
        let mut saw_pmt = false;
        let mut saw_video = false;
        let mut saw_audio = false;
        let mut saw_pcr = false;

        for pkt in &sink.packets {
            assert_eq!(pkt.data.len(), TS_PACKET_SIZE);
            assert_eq!(pkt.data[0], TS_SYNC_BYTE);
            let pid = (((pkt.data[1] & 0x1f) as u16) << 8) | (pkt.data[2] as u16);
            match pid {
                0 => saw_pat = true,
                32 => saw_pmt = true,
                100 => saw_video = true,
                200 => saw_audio = true,
                _ => {}
            }
            if (pkt.flags & BLOCK_FLAG_FOR_PCR) != 0 {
                saw_pcr = true;
            }
        }

        assert!(saw_pat && saw_pmt && saw_video && saw_audio && saw_pcr);
        assert!(mux.del_stream(aud_id));
        assert!(mux.del_stream(vid_id));
    }
}
