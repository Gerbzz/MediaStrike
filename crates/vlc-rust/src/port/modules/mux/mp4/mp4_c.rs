//! Pure-Rust port of `videolan/vlc` `modules/mux/mp4/mp4.c` (MP4/MOV & fragmented MP4 muxer).
//!
//! Upstream source: `modules/mux/mp4/mp4.c` (~1629 LOC)
//! Copyright (C) 2001, 2002, 2003, 2006 VLC authors and VideoLAN
//! Authors: Laurent Aimar, Gildas Bazin
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later, matching upstream VideoLAN VLC.

use std::collections::VecDeque;
use std::io::Cursor;

use crate::prelude::*;

// ============================================================================
// Module Descriptor & Option Constants
// ============================================================================

/// Configuration prefix for MP4 muxer options (`SOUT_CFG_PREFIX`).
pub const SOUT_CFG_PREFIX: &str = "sout-mp4-";

/// Option name for Fast Start (`moov` before `mdat`).
pub const SOUT_CFG_FASTSTART: &str = "faststart";

/// Short UI label for Fast Start (`FASTSTART_TEXT`).
pub const FASTSTART_TEXT: &str = "Create \"Fast Start\" files";

/// Long UI description for Fast Start (`FASTSTART_LONGTEXT`).
pub const FASTSTART_LONGTEXT: &str = "Create \"Fast Start\" files. \"Fast Start\" files are optimized for downloads and allow the user to start previewing the file while it is downloading.";

/// Supported sout options (`ppsz_sout_options`).
pub const SOUT_OPTIONS: &[&str] = &[SOUT_CFG_FASTSTART];

/// Default fragment duration (`FRAGMENT_LENGTH = VLC_TICK_FROM_MS(1500)`).
pub const FRAGMENT_LENGTH: VlcTick = vlc_tick_from_ms(1500);

/// Chunk size used when shifting `mdat` data for Fast Start (32 KiB).
pub const FASTSTART_MOVE_CHUNK_SIZE: usize = 32768;

/// Minimum interval between `mfra`/`tfra` keyframe index entries (2 seconds).
pub const KEYFRAME_INDEX_MIN_INTERVAL: VlcTick = vlc_tick_from_sec(2);

/// Initial/increment capacity for keyframe index entry growth.
pub const INDEX_ENTRIES_GROW_STEP: usize = 256;

/// Size of an `mfro` box in bytes (`MP4_MFRO_BOXSIZE`).
pub const MP4_MFRO_BOXSIZE: u32 = 16;

/// TTML primary namespace (`TT_NS`).
pub const TT_NS: &str = "http://www.w3.org/ns/ttml";
/// TTML styling namespace (`TT_NS_STYLING`).
pub const TT_NS_STYLING: &str = "http://www.w3.org/ns/ttml#styling";

// ============================================================================
// FourCC Brands, Codecs & Block/Box Flags
// ============================================================================

pub const BRAND_3GP4: VlcFourcc = VlcFourcc::from_bytes(*b"3gp4");
pub const BRAND_3GP6: VlcFourcc = VlcFourcc::from_bytes(*b"3gp6");
pub const BRAND_ISOM: VlcFourcc = VlcFourcc::from_bytes(*b"isom");
pub const BRAND_ISO2: VlcFourcc = VlcFourcc::from_bytes(*b"iso2");
pub const BRAND_QT: VlcFourcc = VlcFourcc::from_bytes(*b"qt  ");

pub const VLC_CODEC_AV1: VlcFourcc = VlcFourcc::from_bytes(*b"av01");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const VLC_CODEC_VVC: VlcFourcc = VlcFourcc::from_bytes(*b"vvc1");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const VLC_CODEC_SUBT: VlcFourcc = VlcFourcc::from_bytes(*b"subt");
pub const VLC_CODEC_QTXT: VlcFourcc = VlcFourcc::from_bytes(*b"qtxt");
pub const VLC_CODEC_TX3G: VlcFourcc = VlcFourcc::from_bytes(*b"tx3g");
pub const VLC_CODEC_TTML: VlcFourcc = VlcFourcc::from_bytes(*b"ttml");
pub const VLC_CODEC_WEBVTT: VlcFourcc = VlcFourcc::from_bytes(*b"wvtt");

// Block/frame flags matching `include/vlc_frame.h` and `include/vlc_block.h`.
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
pub const BLOCK_FLAG_TYPE_P: u32 = 0x0004;
pub const BLOCK_FLAG_TYPE_B: u32 = 0x0008;
pub const BLOCK_FLAG_TYPE_PB: u32 = 0x0010;
pub const BLOCK_FLAG_HEADER: u32 = 0x0020;
pub const BLOCK_FLAG_TOP_FIELD_FIRST: u32 = 0x1000;
pub const BLOCK_FLAG_BOTTOM_FIELD_FIRST: u32 = 0x2000;
pub const BLOCK_FLAG_SINGLE_FIELD: u32 = 0x4000;
pub const BLOCK_FLAG_INTERLACED_MASK: u32 =
    BLOCK_FLAG_TOP_FIELD_FIRST | BLOCK_FLAG_BOTTOM_FIELD_FIRST | BLOCK_FLAG_SINGLE_FIELD;
pub const BLOCK_FLAG_PRIVATE_SHIFT: u32 = 24;

// MP4 mux private frame flags (`libmp4mux.h`).
pub const MP4_MUX_BLOCK_FLAG_BOUNDARY: u32 = 0x1 << BLOCK_FLAG_PRIVATE_SHIFT;
pub const MP4_MUX_BLOCK_FLAG_SYNC: u32 = 0x2 << BLOCK_FLAG_PRIVATE_SHIFT;

// `tfhd` flags (`libmp4.h`).
pub const MP4_TFHD_BASE_DATA_OFFSET: u32 = 1 << 0;
pub const MP4_TFHD_SAMPLE_DESC_INDEX: u32 = 1 << 1;
pub const MP4_TFHD_DFLT_SAMPLE_DURATION: u32 = 1 << 3;
pub const MP4_TFHD_DFLT_SAMPLE_SIZE: u32 = 1 << 4;
pub const MP4_TFHD_DFLT_SAMPLE_FLAGS: u32 = 1 << 5;
pub const MP4_TFHD_DURATION_IS_EMPTY: u32 = 1 << 16;
pub const MP4_TFHD_DEFAULT_BASE_IS_MOOF: u32 = 1 << 17;

// `trun` flags (`libmp4.h`).
pub const MP4_TRUN_DATA_OFFSET: u32 = 1 << 0;
pub const MP4_TRUN_FIRST_FLAGS: u32 = 1 << 2;
pub const MP4_TRUN_SAMPLE_DURATION: u32 = 1 << 8;
pub const MP4_TRUN_SAMPLE_SIZE: u32 = 1 << 9;
pub const MP4_TRUN_SAMPLE_FLAGS: u32 = 1 << 10;
pub const MP4_TRUN_SAMPLE_TIME_OFFSET: u32 = 1 << 11;

// ============================================================================
// Tick / Sample Conversion Helpers
// ============================================================================

/// Converts a sample count at `samp_rate` Hz into `VlcTick` (`vlc_tick_from_samples`).
#[inline]
pub fn vlc_tick_from_samples(samples: i64, samp_rate: u32) -> VlcTick {
    if samp_rate == 0 {
        return 0;
    }
    ((CLOCK_FREQ as i128 * samples as i128) / samp_rate as i128) as VlcTick
}

/// Converts a `VlcTick` duration into sample units at `samp_rate` Hz (`samples_from_vlc_tick`).
#[inline]
pub fn samples_from_vlc_tick(tick: VlcTick, samp_rate: u32) -> i64 {
    ((tick as i128 * samp_rate as i128) / CLOCK_FREQ as i128) as i64
}

/// Returns `dts` if valid (`!= VLC_TICK_INVALID`), falling back to `pts` (`dts_fb_pts`).
#[inline]
pub const fn dts_fb_pts(frame: &VlcFrame) -> VlcTick {
    if frame.dts != VLC_TICK_INVALID {
        frame.dts
    } else {
        frame.pts
    }
}

// ============================================================================
// Muxer Options, Formats & Supporting Types
// ============================================================================

/// Bitflags mirroring `enum mp4mux_options`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Mp4MuxOptions(pub u32);

impl Mp4MuxOptions {
    pub const NONE: Self = Self(0);
    pub const FRAGMENTED: Self = Self(1 << 0);
    pub const QUICKTIME: Self = Self(1 << 1);
    pub const USE64BITEXT: Self = Self(1 << 2);

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    #[inline]
    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }
}

/// Track interlacing mode (`enum mp4mux_interlacing`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum Mp4MuxInterlacing {
    #[default]
    None = 0,
    SingleField = 1,
    TopBottom = 2,
    BottomTop = 3,
}

/// Edit list entry (`mp4mux_edit_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Mp4MuxEdit {
    pub duration: VlcTick,
    pub start_time: VlcTick,
    pub start_offset: VlcTick,
}

/// Recorded sample entry (`mp4mux_sample_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Mp4MuxSample {
    pub pos: u64,
    pub size: usize,
    pub pts_dts: VlcTick,
    pub length: VlcTick,
    pub flags: u32,
}

/// Audio format subset used by the MP4 muxer.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EsAudioFormat {
    pub rate: u32,
    pub channels: u16,
}

/// Video format subset used by the MP4 muxer.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EsVideoFormat {
    pub width: u32,
    pub height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

impl Default for EsVideoFormat {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            frame_rate: 0,
            frame_rate_base: 1,
        }
    }
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub audio: EsAudioFormat,
    pub video: EsVideoFormat,
    pub extra: Vec<u8>,
}

impl EsFormat {
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            audio: EsAudioFormat::default(),
            video: EsVideoFormat::default(),
            extra: Vec::new(),
        }
    }
}

/// Muxer control queries (`Control`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MuxControlQuery {
    CanAddStreamWhileMuxing,
    GetMime,
}

/// Muxer variant shortcut passed during `Open`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum Mp4MuxMode {
    #[default]
    Mp4,
    Mov,
    ThreeGp,
    Mp4Frag,
    Mp4Stream,
}

impl Mp4MuxMode {
    pub fn parse(name: Option<&str>) -> Self {
        match name {
            Some("mov") => Self::Mov,
            Some("3gp") => Self::ThreeGp,
            Some("mp4frag") => Self::Mp4Frag,
            Some("mp4stream") => Self::Mp4Stream,
            _ => Self::Mp4,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Mp4 => "mp4",
            Self::Mov => "mov",
            Self::ThreeGp => "3gp",
            Self::Mp4Frag => "mp4frag",
            Self::Mp4Stream => "mp4stream",
        }
    }
}

// ============================================================================
// Binary Box Output Buffer (`bo_t`)
// ============================================================================

/// Safe Rust equivalent of VLC's ISO-BMFF box builder `bo_t`.
#[derive(Debug, Clone, Default)]
pub struct Mp4BoxBuffer {
    pub data: Vec<u8>,
    pub flags: u32,
}

impl Mp4BoxBuffer {
    /// Creates an empty buffer with preallocated capacity (`bo_init`).
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            data: Vec::with_capacity(cap),
            flags: 0,
        }
    }

    /// Creates a standard 8-byte ISO-BMFF box header (`box_new`).
    pub fn new_box(fcc: &[u8; 4]) -> Self {
        let mut bo = Self::with_capacity(32);
        bo.add_32be(0);
        bo.add_fourcc_bytes(fcc);
        bo
    }

    /// Creates a full ISO-BMFF box header with version and 24-bit flags (`box_full_new`).
    pub fn new_full_box(fcc: &[u8; 4], version: u8, flags: u32) -> Self {
        let mut bo = Self::new_box(fcc);
        bo.add_8(version);
        bo.add_24be(flags);
        bo
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.data.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    #[inline]
    pub fn add_8(&mut self, v: u8) {
        self.data.push(v);
    }

    #[inline]
    pub fn add_16be(&mut self, v: u16) {
        self.data.extend_from_slice(&v.to_be_bytes());
    }

    #[inline]
    pub fn add_24be(&mut self, v: u32) {
        let bytes = v.to_be_bytes();
        self.data.extend_from_slice(&bytes[1..4]);
    }

    #[inline]
    pub fn add_32be(&mut self, v: u32) {
        self.data.extend_from_slice(&v.to_be_bytes());
    }

    #[inline]
    pub fn add_64be(&mut self, v: u64) {
        self.data.extend_from_slice(&v.to_be_bytes());
    }

    #[inline]
    pub fn add_fourcc_bytes(&mut self, fcc: &[u8; 4]) {
        self.data.extend_from_slice(fcc);
    }

    #[inline]
    pub fn add_fourcc(&mut self, fcc: VlcFourcc) {
        self.data.extend_from_slice(&fcc.to_bytes());
    }

    #[inline]
    pub fn add_mem(&mut self, slice: &[u8]) {
        self.data.extend_from_slice(slice);
    }

    /// Overwrites a big-endian `u32` at `offset` (`bo_set_32be`).
    pub fn set_32be(&mut self, offset: usize, v: u32) {
        if offset + 4 <= self.data.len() {
            self.data[offset..offset + 4].copy_from_slice(&v.to_be_bytes());
        }
    }

    /// Patches the box's 32-bit size header (`box_fix`).
    pub fn fix(&mut self, size: u32) {
        self.set_32be(0, size);
    }

    /// Fixes `child`'s size and appends its bytes into `self` (`box_gather`).
    pub fn gather(&mut self, mut child: Mp4BoxBuffer) {
        let child_len = child.len() as u32;
        child.fix(child_len);
        self.data.extend_from_slice(&child.data);
    }

    /// Converts the box buffer into a `VlcFrame` for writing via `Mp4AccessOut`.
    pub fn into_frame(self) -> VlcFrame {
        let mut frame = VlcFrame::new(self.data);
        frame.flags = self.flags;
        frame
    }
}

// ============================================================================
// Extradata Builder & Bitstream Sample Converters
// ============================================================================

/// Incremental extradata accumulator for Annex-B H.264/HEVC/VVC or AV1 streams.
#[derive(Debug, Clone, Default)]
pub struct MuxExtradataBuilder {
    pub codec: VlcFourcc,
    pub extra: Vec<u8>,
}

impl MuxExtradataBuilder {
    pub fn new(codec: VlcFourcc) -> Option<Self> {
        if codec == VLC_CODEC_H264
            || codec == VLC_CODEC_HEVC
            || codec == VLC_CODEC_VVC
            || codec == VLC_CODEC_AV1
        {
            Some(Self {
                codec,
                extra: Vec::new(),
            })
        } else {
            None
        }
    }

    /// Scans an Annex-B packet for parameter-set NAL units (SPS/PPS/VPS) when `extra` is empty.
    pub fn feed(&mut self, buf: &[u8]) {
        if !self.extra.is_empty() || buf.is_empty() {
            return;
        }
        if self.codec == VLC_CODEC_H264 || self.codec == VLC_CODEC_HEVC || self.codec == VLC_CODEC_VVC
        {
            let mut nals = Vec::new();
            for nal in split_annexb_nals(buf) {
                if nal.is_empty() {
                    continue;
                }
                let is_param_set = if self.codec == VLC_CODEC_H264 {
                    let nal_type = nal[0] & 0x1f;
                    nal_type == 7 || nal_type == 8
                } else if self.codec == VLC_CODEC_HEVC {
                    let nal_type = (nal[0] >> 1) & 0x3f;
                    (32..=34).contains(&nal_type)
                } else {
                    let nal_type = if nal.len() >= 2 { (nal[1] >> 3) & 0x1f } else { 0 };
                    (14..=16).contains(&nal_type)
                };
                if is_param_set {
                    nals.extend_from_slice(&(nal.len() as u32).to_be_bytes());
                    nals.extend_from_slice(nal);
                }
            }
            if !nals.is_empty() {
                self.extra = nals;
            }
        }
    }

    pub fn get(&self) -> &[u8] {
        &self.extra
    }
}

/// Splits an Annex-B byte stream on 3-byte (`00 00 01`) or 4-byte (`00 00 00 01`) start codes.
pub fn split_annexb_nals(buf: &[u8]) -> Vec<&[u8]> {
    let mut nals = Vec::new();
    let mut i = 0usize;
    let mut current_start: Option<usize> = None;

    while i < buf.len() {
        let start_code_len = if i + 4 <= buf.len()
            && buf[i] == 0
            && buf[i + 1] == 0
            && buf[i + 2] == 0
            && buf[i + 3] == 1
        {
            4
        } else if i + 3 <= buf.len() && buf[i] == 0 && buf[i + 1] == 0 && buf[i + 2] == 1 {
            3
        } else {
            0
        };

        if start_code_len > 0 {
            if let Some(start) = current_start {
                if i > start {
                    nals.push(&buf[start..i]);
                }
            }
            i += start_code_len;
            current_start = Some(i);
        } else {
            i += 1;
        }
    }

    if let Some(start) = current_start {
        if start < buf.len() {
            nals.push(&buf[start..]);
        }
    }
    nals
}

/// Converts Annex-B NAL units into length-prefixed xVC sample format (`hxxx_AnnexB_to_xVC`).
pub fn hxxx_annexb_to_xvc(mut frame: VlcFrame, length_size: usize) -> Option<VlcFrame> {
    if length_size != 4 {
        return Some(frame);
    }
    let nals = split_annexb_nals(&frame.data);
    if nals.is_empty() {
        return Some(frame);
    }
    let total_len: usize = nals.iter().map(|n| 4 + n.len()).sum();
    let mut out = Vec::with_capacity(total_len);
    for nal in nals {
        out.extend_from_slice(&(nal.len() as u32).to_be_bytes());
        out.extend_from_slice(nal);
    }
    frame.data = out;
    Some(frame)
}

/// Packs an AV1 sample (`AV1_Pack_Sample`), stripping temporal delimiter OBUs if present.
pub fn av1_pack_sample(mut frame: VlcFrame) -> Option<VlcFrame> {
    // Strip leading 2-byte Temporal Delimiter OBU (0x12 0x00) if present.
    if frame.data.len() >= 2 && (frame.data[0] & 0x78) >> 3 == 2 && frame.data[1] == 0x00 {
        frame.data.drain(..2);
    }
    Some(frame)
}

/// Converts a subtitle `VlcFrame` into 16-bit big-endian length-prefixed tx3g/subt payload (`ConvertSUBT`).
pub fn convert_subt(mut frame: VlcFrame) -> Option<VlcFrame> {
    // Strip trailing NUL terminator if present.
    if frame.data.last() == Some(&0) {
        frame.data.pop();
    }
    let payload_len = frame.data.len().min(u16::MAX as usize);
    let mut out = Vec::with_capacity(2 + payload_len);
    out.push(((payload_len >> 8) & 0xff) as u8);
    out.push((payload_len & 0xff) as u8);
    out.extend_from_slice(&frame.data[..payload_len]);
    frame.data = out;
    Some(frame)
}

// ============================================================================
// Track Info & MP4 Mux Handle (`libmp4mux` state)
// ============================================================================

/// Per-track ISO-BMFF mux state (`mp4mux_trackinfo_t`).
#[derive(Debug, Clone)]
pub struct Mp4MuxTrackInfo {
    pub id: u32,
    pub timescale: u32,
    pub duration: VlcTick,
    pub has_b_frames: bool,
    pub interlacing: Mp4MuxInterlacing,
    pub fmt: EsFormat,
    pub sample_priv: Vec<u8>,
    pub default_sample_duration: VlcTick,
    pub default_sample_size: u32,
    pub edits: Vec<Mp4MuxEdit>,
    pub samples: Vec<Mp4MuxSample>,
}

impl Mp4MuxTrackInfo {
    pub fn new(id: u32, fmt: EsFormat, timescale: u32) -> Self {
        Self {
            id,
            timescale,
            duration: 0,
            has_b_frames: false,
            interlacing: Mp4MuxInterlacing::None,
            fmt,
            sample_priv: Vec::new(),
            default_sample_duration: 0,
            default_sample_size: 0,
            edits: Vec::new(),
            samples: Vec::new(),
        }
    }

    pub fn add_sample(&mut self, sample: Mp4MuxSample) -> bool {
        self.duration += sample.length.max(0);
        self.samples.push(sample);
        true
    }

    pub fn last_sample(&self) -> Option<&Mp4MuxSample> {
        self.samples.last()
    }

    pub fn update_last_sample(&mut self, updated: Mp4MuxSample) {
        if let Some(last) = self.samples.last_mut() {
            let old_len = last.length.max(0);
            let new_len = updated.length.max(0);
            self.duration = self.duration.saturating_sub(old_len).saturating_add(new_len);
            *last = updated;
        }
    }

    pub fn add_edit(&mut self, edit: Mp4MuxEdit) -> bool {
        self.edits.push(edit);
        true
    }

    pub fn last_edit(&self) -> Option<&Mp4MuxEdit> {
        self.edits.last()
    }
}

/// Core ISO-BMFF container builder state (`mp4mux_handle_t`).
#[derive(Debug, Clone)]
pub struct Mp4MuxHandle {
    pub options: Mp4MuxOptions,
    pub major_brand: VlcFourcc,
    pub minor_version: u32,
    pub extra_brands: Vec<VlcFourcc>,
    pub tracks: Vec<Mp4MuxTrackInfo>,
}

impl Mp4MuxHandle {
    pub fn new(options: Mp4MuxOptions) -> Self {
        Self {
            options,
            major_brand: BRAND_ISOM,
            minor_version: 0,
            extra_brands: Vec::new(),
            tracks: Vec::new(),
        }
    }

    #[inline]
    pub const fn is_option(&self, opt: Mp4MuxOptions) -> bool {
        self.options.contains(opt)
    }

    #[inline]
    pub fn set_64bit_ext(&mut self) {
        self.options.insert(Mp4MuxOptions::USE64BITEXT);
    }

    pub fn set_brand(&mut self, brand: VlcFourcc, minor: u32) {
        self.major_brand = brand;
        self.minor_version = minor;
    }

    pub fn add_extra_brand(&mut self, brand: VlcFourcc) {
        if !self.extra_brands.contains(&brand) {
            self.extra_brands.push(brand);
        }
    }

    /// Validates whether `fmt` can be muxed in the target brand/mode (`mp4mux_CanMux`).
    pub fn can_mux(fmt: &EsFormat, _brand: VlcFourcc, _fragmented: bool) -> bool {
        match fmt.cat {
            EsCategory::Video | EsCategory::Audio | EsCategory::Spu => fmt.codec.0 != 0,
            EsCategory::Data => false,
            EsCategory::Unknown => false,
        }
    }

    pub fn add_track(&mut self, id: u32, fmt: EsFormat, timescale: u32) -> usize {
        let idx = self.tracks.len();
        self.tracks.push(Mp4MuxTrackInfo::new(id, fmt, timescale));
        idx
    }

    /// Shifts all recorded sample chunk offsets by `offset` (`mp4mux_ShiftSamples`).
    pub fn shift_samples(&mut self, offset: i64) {
        for track in &mut self.tracks {
            for sample in &mut track.samples {
                if offset >= 0 {
                    sample.pos = sample.pos.saturating_add(offset as u64);
                } else {
                    sample.pos = sample.pos.saturating_sub(offset.unsigned_abs());
                }
            }
        }
    }

    /// Builds the `ftyp` box (`mp4mux_GetFtyp`).
    pub fn get_ftyp(&self) -> Mp4BoxBuffer {
        let mut ftyp = Mp4BoxBuffer::new_box(b"ftyp");
        ftyp.add_fourcc(self.major_brand);
        ftyp.add_32be(self.minor_version);
        ftyp.add_fourcc(self.major_brand);
        for &b in &self.extra_brands {
            ftyp.add_fourcc(b);
        }
        let len = ftyp.len() as u32;
        ftyp.fix(len);
        ftyp
    }

    /// Builds a valid ISO-BMFF `moov` box with `mvhd`, per-track `trak`/`tkhd`/`mdia`/`stbl`,
    /// and `mvex`/`trex` when fragmented (`mp4mux_GetMoov`).
    pub fn get_moov(&self, movie_duration: VlcTick) -> Mp4BoxBuffer {
        let mut moov = Mp4BoxBuffer::new_box(b"moov");
        let movie_timescale: u32 = 1000;
        let max_track_dur = self
            .tracks
            .iter()
            .map(|t| t.duration)
            .max()
            .unwrap_or(0)
            .max(movie_duration);
        let scaled_movie_dur = samples_from_vlc_tick(max_track_dur, movie_timescale).max(0) as u64;
        let use64 = self.is_option(Mp4MuxOptions::USE64BITEXT) || scaled_movie_dur > u32::MAX as u64;

        // mvhd
        let mut mvhd = Mp4BoxBuffer::new_full_box(b"mvhd", if use64 { 1 } else { 0 }, 0);
        if use64 {
            mvhd.add_64be(0);
            mvhd.add_64be(0);
            mvhd.add_32be(movie_timescale);
            mvhd.add_64be(scaled_movie_dur);
        } else {
            mvhd.add_32be(0);
            mvhd.add_32be(0);
            mvhd.add_32be(movie_timescale);
            mvhd.add_32be(scaled_movie_dur as u32);
        }
        mvhd.add_32be(0x0001_0000); // rate 1.0
        mvhd.add_16be(0x0100); // volume 1.0
        mvhd.add_16be(0);
        mvhd.add_32be(0);
        mvhd.add_32be(0);
        // unity matrix
        for val in [0x0001_0000u32, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000] {
            mvhd.add_32be(val);
        }
        for _ in 0..6 {
            mvhd.add_32be(0);
        }
        let next_track_id = self.tracks.iter().map(|t| t.id).max().unwrap_or(0) + 1;
        mvhd.add_32be(next_track_id);
        moov.gather(mvhd);

        for track in &self.tracks {
            let mut trak = Mp4BoxBuffer::new_box(b"trak");
            let track_dur_movie = samples_from_vlc_tick(track.duration, movie_timescale).max(0) as u64;
            let tkhd_ver = if use64 || track_dur_movie > u32::MAX as u64 { 1 } else { 0 };
            let mut tkhd = Mp4BoxBuffer::new_full_box(b"tkhd", tkhd_ver, 0x7);
            if tkhd_ver == 1 {
                tkhd.add_64be(0);
                tkhd.add_64be(0);
                tkhd.add_32be(track.id);
                tkhd.add_32be(0);
                tkhd.add_64be(track_dur_movie);
            } else {
                tkhd.add_32be(0);
                tkhd.add_32be(0);
                tkhd.add_32be(track.id);
                tkhd.add_32be(0);
                tkhd.add_32be(track_dur_movie as u32);
            }
            tkhd.add_32be(0);
            tkhd.add_32be(0);
            tkhd.add_16be(0);
            tkhd.add_16be(0);
            tkhd.add_16be(if track.fmt.cat == EsCategory::Audio { 0x0100 } else { 0 });
            tkhd.add_16be(0);
            for val in [0x0001_0000u32, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000] {
                tkhd.add_32be(val);
            }
            tkhd.add_32be(track.fmt.video.width << 16);
            tkhd.add_32be(track.fmt.video.height << 16);
            trak.gather(tkhd);

            // edts / elst if edits exist
            if !track.edits.is_empty() {
                let mut edts = Mp4BoxBuffer::new_box(b"edts");
                let mut elst = Mp4BoxBuffer::new_full_box(b"elst", if use64 { 1 } else { 0 }, 0);
                elst.add_32be(track.edits.len() as u32);
                for edit in &track.edits {
                    let seg_dur = samples_from_vlc_tick(edit.duration, movie_timescale).max(0) as u64;
                    let media_time = samples_from_vlc_tick(edit.start_offset, track.timescale);
                    if use64 {
                        elst.add_64be(seg_dur);
                        elst.add_64be(media_time as u64);
                    } else {
                        elst.add_32be(seg_dur as u32);
                        elst.add_32be(media_time as i32 as u32);
                    }
                    elst.add_16be(1);
                    elst.add_16be(0);
                }
                edts.gather(elst);
                trak.gather(edts);
            }

            // mdia
            let mut mdia = Mp4BoxBuffer::new_box(b"mdia");
            let track_dur_media = samples_from_vlc_tick(track.duration, track.timescale).max(0) as u64;
            let mdhd_ver = if use64 || track_dur_media > u32::MAX as u64 { 1 } else { 0 };
            let mut mdhd = Mp4BoxBuffer::new_full_box(b"mdhd", mdhd_ver, 0);
            if mdhd_ver == 1 {
                mdhd.add_64be(0);
                mdhd.add_64be(0);
                mdhd.add_32be(track.timescale);
                mdhd.add_64be(track_dur_media);
            } else {
                mdhd.add_32be(0);
                mdhd.add_32be(0);
                mdhd.add_32be(track.timescale);
                mdhd.add_32be(track_dur_media as u32);
            }
            mdhd.add_16be(0x55c4); // "und"
            mdhd.add_16be(0);
            mdia.gather(mdhd);

            let mut hdlr = Mp4BoxBuffer::new_full_box(b"hdlr", 0, 0);
            hdlr.add_32be(0);
            let handler = match track.fmt.cat {
                EsCategory::Video => b"vide",
                EsCategory::Audio => b"soun",
                EsCategory::Spu => b"sbtl",
                _ => b"meta",
            };
            hdlr.add_fourcc_bytes(handler);
            hdlr.add_32be(0);
            hdlr.add_32be(0);
            hdlr.add_32be(0);
            hdlr.add_8(0);
            mdia.gather(hdlr);

            // minf / stbl
            let mut minf = Mp4BoxBuffer::new_box(b"minf");
            let mut stbl = Mp4BoxBuffer::new_box(b"stbl");

            let mut stsd = Mp4BoxBuffer::new_full_box(b"stsd", 0, 0);
            stsd.add_32be(1);
            let mut sample_entry = Mp4BoxBuffer::new_box(&track.fmt.codec.to_bytes());
            sample_entry.add_32be(0);
            sample_entry.add_16be(0);
            sample_entry.add_16be(1);
            if !track.sample_priv.is_empty() {
                sample_entry.add_mem(&track.sample_priv);
            }
            stsd.gather(sample_entry);
            stbl.gather(stsd);

            // stts
            let mut stts = Mp4BoxBuffer::new_full_box(b"stts", 0, 0);
            stts.add_32be(track.samples.len() as u32);
            for s in &track.samples {
                stts.add_32be(1);
                stts.add_32be(samples_from_vlc_tick(s.length, track.timescale).max(0) as u32);
            }
            stbl.gather(stts);

            // stsc
            let mut stsc = Mp4BoxBuffer::new_full_box(b"stsc", 0, 0);
            if track.samples.is_empty() {
                stsc.add_32be(0);
            } else {
                stsc.add_32be(1);
                stsc.add_32be(1);
                stsc.add_32be(1);
                stsc.add_32be(1);
            }
            stbl.gather(stsc);

            // stsz
            let mut stsz = Mp4BoxBuffer::new_full_box(b"stsz", 0, 0);
            stsz.add_32be(0);
            stsz.add_32be(track.samples.len() as u32);
            for s in &track.samples {
                stsz.add_32be(s.size as u32);
            }
            stbl.gather(stsz);

            // stco / co64 — always keep constant byte size per sample when `use64` is set
            if use64 {
                let mut co64 = Mp4BoxBuffer::new_full_box(b"co64", 0, 0);
                co64.add_32be(track.samples.len() as u32);
                for s in &track.samples {
                    co64.add_64be(s.pos);
                }
                stbl.gather(co64);
            } else {
                let mut stco = Mp4BoxBuffer::new_full_box(b"stco", 0, 0);
                stco.add_32be(track.samples.len() as u32);
                for s in &track.samples {
                    stco.add_32be(s.pos as u32);
                }
                stbl.gather(stco);
            }

            minf.gather(stbl);
            mdia.gather(minf);
            trak.gather(mdia);
            moov.gather(trak);
        }

        if self.is_option(Mp4MuxOptions::FRAGMENTED) {
            let mut mvex = Mp4BoxBuffer::new_box(b"mvex");
            for track in &self.tracks {
                let mut trex = Mp4BoxBuffer::new_full_box(b"trex", 0, 0);
                trex.add_32be(track.id);
                trex.add_32be(1);
                trex.add_32be(
                    samples_from_vlc_tick(track.default_sample_duration, track.timescale) as u32,
                );
                trex.add_32be(track.default_sample_size);
                trex.add_32be(0);
                mvex.gather(trex);
            }
            moov.gather(mvex);
        }

        let total = moov.len() as u32;
        moov.fix(total);
        moov
    }
}

// ============================================================================
// Output Access Trait (`sout_access_out_t`)
// ============================================================================

/// Output sink abstraction mirroring `sout_AccessOutSeek` / `sout_AccessOutRead` / `sout_AccessOutWrite`.
pub trait Mp4AccessOut {
    fn seek(&mut self, offset: u64) -> VlcResult<()>;
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
    fn write(&mut self, frame: VlcFrame) -> VlcResult<()>;
}

/// In-memory seekable `Mp4AccessOut` implementation useful for buffering and unit tests.
#[derive(Debug, Default, Clone)]
pub struct MemoryAccessOut {
    pub cursor: Cursor<Vec<u8>>,
    pub emitted_flags: Vec<u32>,
    pub allow_read: bool,
}

impl MemoryAccessOut {
    pub fn new() -> Self {
        Self {
            cursor: Cursor::new(Vec::new()),
            emitted_flags: Vec::new(),
            allow_read: true,
        }
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.cursor.into_inner()
    }

    pub fn bytes(&self) -> &[u8] {
        self.cursor.get_ref()
    }
}

impl Mp4AccessOut for MemoryAccessOut {
    fn seek(&mut self, offset: u64) -> VlcResult<()> {
        self.cursor.set_position(offset);
        Ok(())
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        if !self.allow_read {
            return Err(VlcError::Unsupported("read not supported".into()));
        }
        let pos = self.cursor.position() as usize;
        let data = self.cursor.get_ref();
        if pos >= data.len() {
            return Ok(0);
        }
        let n = (data.len() - pos).min(buf.len());
        buf[..n].copy_from_slice(&data[pos..pos + n]);
        self.cursor.set_position((pos + n) as u64);
        Ok(n)
    }

    fn write(&mut self, frame: VlcFrame) -> VlcResult<()> {
        self.emitted_flags.push(frame.flags);
        let pos = self.cursor.position() as usize;
        let end = pos + frame.data.len();
        let vec = self.cursor.get_mut();
        if end > vec.len() {
            vec.resize(end, 0);
        }
        vec[pos..end].copy_from_slice(&frame.data);
        self.cursor.set_position(end as u64);
        Ok(())
    }
}

// ============================================================================
// Fragment Queues, Index Entries & Per-Stream State
// ============================================================================

/// Fragment queue entry (`mp4_fragentry_t`).
#[derive(Debug, Clone)]
pub struct Mp4FragEntry {
    pub block: VlcFrame,
    pub run: u32,
}

/// Fragment keyframe index entry (`mp4_fragindex_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Mp4FragIndex {
    pub moof_offset: u64,
    pub time: VlcTick,
    pub traf: u8,
    pub trun: u8,
    pub sample: u32,
}

/// FIFO queue of fragment entries (`mp4_fragqueue_t`).
#[derive(Debug, Clone, Default)]
pub struct Mp4FragQueue {
    pub entries: VecDeque<Mp4FragEntry>,
}

impl Mp4FragQueue {
    #[inline]
    pub fn enqueue(&mut self, entry: Mp4FragEntry) {
        self.entries.push_back(entry);
    }

    #[inline]
    pub fn dequeue(&mut self) -> Option<Mp4FragEntry> {
        self.entries.pop_front()
    }

    #[inline]
    pub fn front(&self) -> Option<&Mp4FragEntry> {
        self.entries.front()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Per-input-stream state (`mp4_stream_t`).
#[derive(Debug, Clone)]
pub struct Mp4Stream {
    /// Index into `Mp4MuxHandle::tracks`.
    pub track_idx: usize,
    pub extrabuilder: Option<MuxExtradataBuilder>,

    /* index */
    pub length_neg: VlcTick,

    /* applies to current segment only */
    pub first_dts: VlcTick,
    pub last_dts: VlcTick,
    pub last_pts: VlcTick,

    /* mp4frag */
    pub has_iframes: bool,
    pub current_run: u32,
    pub held_entry: Option<Mp4FragEntry>,
    pub read: Mp4FragQueue,
    pub towrite: Mp4FragQueue,
    pub last_iframe_time: VlcTick,
    pub written_duration: VlcTick,
    pub index_entries: Vec<Mp4FragIndex>,
}

impl Mp4Stream {
    /// Allocates and initializes a new `Mp4Stream` (`mp4_stream_New`).
    pub fn new(track_idx: usize) -> Self {
        Self {
            track_idx,
            extrabuilder: None,
            length_neg: 0,
            first_dts: VLC_TICK_INVALID,
            last_dts: VLC_TICK_INVALID,
            last_pts: VLC_TICK_INVALID,
            has_iframes: false,
            current_run: 0,
            held_entry: None,
            read: Mp4FragQueue::default(),
            towrite: Mp4FragQueue::default(),
            last_iframe_time: 0,
            written_duration: 0,
            index_entries: Vec::new(),
        }
    }

    /// Appends a `tfra` keyframe index entry if `>= 2s` since the previous entry (`AddKeyframeEntry`).
    pub fn add_keyframe_entry(
        &mut self,
        moof_pos: u64,
        traf: u8,
        sample: u32,
        time: VlcTick,
    ) {
        let last_entry_time = self.index_entries.last().map_or(0, |e| e.time);
        if time - last_entry_time >= KEYFRAME_INDEX_MIN_INTERVAL {
            self.index_entries.push(Mp4FragIndex {
                moof_offset: moof_pos,
                time,
                traf,
                trun: 1,
                sample,
            });
        }
    }
}

/// Input stream FIFO & format (`sout_input_t`).
#[derive(Debug, Clone)]
pub struct Mp4InputStream {
    pub fmt: EsFormat,
    pub fifo: VecDeque<VlcFrame>,
    pub stream_idx: Option<usize>,
}

impl Mp4InputStream {
    pub fn new(fmt: EsFormat) -> Self {
        Self {
            fmt,
            fifo: VecDeque::new(),
            stream_idx: None,
        }
    }

    pub fn push_frame(&mut self, frame: VlcFrame) {
        self.fifo.push_back(frame);
    }
}

// ============================================================================
// Core Muxer (`sout_mux_sys_t` + `sout_mux_t` methods)
// ============================================================================

/// Complete pure-Rust state of the MP4/MOV & fragmented MP4 muxer (`sout_mux_sys_t`).
#[derive(Debug, Clone)]
pub struct Mp4Muxer {
    pub mode: Mp4MuxMode,
    pub muxh: Mp4MuxHandle,
    pub is_3gp: bool,
    pub fast_start: bool,

    /* global */
    pub header_sent: bool,
    pub mdat_pos: u64,
    pub pos: u64,
    pub read_duration: VlcTick,
    pub start_dts: VlcTick,

    pub streams: Vec<Mp4Stream>,

    /* mp4frag */
    pub written_duration: VlcTick,
    pub mfhd_sequence: u32,
}

impl Mp4Muxer {
    /// Opens and configures the MP4 muxer (`Open`).
    pub fn open(mode: Mp4MuxMode, fast_start: bool) -> Self {
        let mut options = Mp4MuxOptions::NONE;
        match mode {
            Mp4MuxMode::Mov => options.insert(Mp4MuxOptions::QUICKTIME),
            Mp4MuxMode::Mp4Frag | Mp4MuxMode::Mp4Stream => {
                options.insert(Mp4MuxOptions::FRAGMENTED)
            }
            Mp4MuxMode::Mp4 | Mp4MuxMode::ThreeGp => {}
        }

        let is_3gp = mode == Mp4MuxMode::ThreeGp;
        let mut muxh = Mp4MuxHandle::new(options);
        if is_3gp {
            muxh.set_brand(BRAND_3GP6, 0);
            muxh.add_extra_brand(BRAND_3GP4);
        } else {
            muxh.set_brand(BRAND_ISOM, 0);
        }

        Self {
            mode,
            muxh,
            is_3gp,
            fast_start,
            header_sent: false,
            mdat_pos: 0,
            pos: 0,
            read_duration: 0,
            start_dts: VLC_TICK_INVALID,
            streams: Vec::new(),
            written_duration: 0,
            mfhd_sequence: 1,
        }
    }

    /// Returns true if the muxer is configured in fragmented mode.
    #[inline]
    pub const fn is_fragmented(&self) -> bool {
        self.muxh.is_option(Mp4MuxOptions::FRAGMENTED)
    }

    /// Handles muxer control queries (`Control`).
    pub fn control(&self, query: MuxControlQuery) -> VlcResult<bool> {
        match query {
            MuxControlQuery::CanAddStreamWhileMuxing => Ok(true),
            MuxControlQuery::GetMime => Err(VlcError::Unsupported(
                "MUX_GET_MIME not supported".into(),
            )),
        }
    }

    /// Adds an elementary stream input to the muxer (`AddStream`).
    pub fn add_stream(&mut self, input: &mut Mp4InputStream) -> VlcResult<usize> {
        let brand = if self.muxh.is_option(Mp4MuxOptions::QUICKTIME) {
            BRAND_QT
        } else {
            BRAND_ISOM
        };
        if !Mp4MuxHandle::can_mux(&input.fmt, brand, self.is_fragmented()) {
            return Err(VlcError::Generic(format!(
                "unsupported codec {} in mp4",
                input.fmt.codec
            )));
        }

        let mut track_timescale: u32 = CLOCK_FREQ as u32;
        let mut track_fmt = input.fmt.clone();

        match track_fmt.cat {
            EsCategory::Audio => {
                if track_fmt.audio.rate == 0 {
                    track_fmt.audio.rate = 48000;
                }
                if track_fmt.codec == VLC_CODEC_OPUS {
                    self.muxh.add_extra_brand(BRAND_ISO2);
                }
                track_timescale = track_fmt.audio.rate;
            }
            EsCategory::Video => {
                if track_fmt.video.frame_rate == 0 || track_fmt.video.frame_rate_base == 0 {
                    track_fmt.video.frame_rate = 25;
                    track_fmt.video.frame_rate_base = 1;
                }
                let scaled = (track_fmt.video.frame_rate as u64)
                    .saturating_mul(track_fmt.video.frame_rate_base as u64);
                track_timescale = if scaled > CLOCK_FREQ as u64 {
                    CLOCK_FREQ as u32
                } else if scaled < 90000 {
                    90000
                } else {
                    scaled as u32
                };
            }
            _ => {}
        }

        let next_id = (self.streams.len() + 1) as u32;
        let track_idx = self.muxh.add_track(next_id, track_fmt, track_timescale);
        let mut stream = Mp4Stream::new(track_idx);
        stream.extrabuilder = MuxExtradataBuilder::new(input.fmt.codec);

        let stream_idx = self.streams.len();
        self.streams.push(stream);
        input.stream_idx = Some(stream_idx);
        Ok(stream_idx)
    }

    /// Flushes and removes an input stream (`DelStream`).
    pub fn del_stream<O: Mp4AccessOut>(
        &mut self,
        input: &mut Mp4InputStream,
        out: &mut O,
    ) -> VlcResult<()> {
        let Some(stream_idx) = input.stream_idx else {
            return Ok(());
        };
        let fragmented = self.is_fragmented();
        while let Some(frame) = input.fifo.pop_front() {
            if fragmented {
                self.mux_frag_block(stream_idx, frame, out)?;
            } else {
                self.mux_stream(stream_idx, &mut input.fifo, frame, out)?;
            }
        }
        if !fragmented {
            let start_dts = self.start_dts;
            let stream = &self.streams[stream_idx];
            let track = &mut self.muxh.tracks[stream.track_idx];
            let _ = create_current_edit(stream, track, start_dts, false);
        }
        Ok(())
    }

    /// Reorders tracks (`Video > Audio > SPU > Data > Unknown`) and reassigns 1-based IDs (`ReorderStreams`).
    pub fn reorder_streams(&mut self) {
        fn category_rank(cat: EsCategory) -> u8 {
            match cat {
                EsCategory::Video => 4,
                EsCategory::Audio => 3,
                EsCategory::Spu => 2,
                EsCategory::Data => 1,
                EsCategory::Unknown => 0,
            }
        }

        let tracks = &self.muxh.tracks;
        self.streams.sort_by(|a, b| {
            let rank_a = category_rank(tracks[a.track_idx].fmt.cat);
            let rank_b = category_rank(tracks[b.track_idx].fmt.cat);
            rank_b.cmp(&rank_a)
        });

        for (i, stream) in self.streams.iter().enumerate() {
            self.muxh.tracks[stream.track_idx].id = (i + 1) as u32;
        }
    }

    /// Writes `ftyp` (unless QuickTime) + 16-byte extended `mdat` header (`WriteSlowStartHeader`).
    fn write_slow_start_header<O: Mp4AccessOut>(&mut self, out: &mut O) -> VlcResult<()> {
        if !self.muxh.is_option(Mp4MuxOptions::QUICKTIME) {
            let ftyp = self.muxh.get_ftyp();
            self.pos += ftyp.len() as u64;
            self.mdat_pos = self.pos;
            out.write(ftyp.into_frame())?;
        }

        let mut mdat = Mp4BoxBuffer::new_box(b"mdat");
        mdat.add_64be(0); // space for extended size
        self.pos += mdat.len() as u64;
        out.write(mdat.into_frame())?;
        Ok(())
    }

    /// Processes queued frames across `inputs` in non-fragmented mode (`Mux`).
    pub fn mux<O: Mp4AccessOut>(
        &mut self,
        inputs: &mut [Mp4InputStream],
        out: &mut O,
    ) -> VlcResult<()> {
        if !self.header_sent {
            self.write_slow_start_header(out)?;
            self.header_sent = true;
        }

        loop {
            let selected = select_next_input(inputs);
            let Some(i_stream) = selected else {
                break;
            };
            let input = &mut inputs[i_stream];
            let Some(stream_idx) = input.stream_idx else {
                let _ = input.fifo.pop_front();
                continue;
            };
            let Some(frame) = input.fifo.pop_front() else {
                continue;
            };
            let converted = block_convert(&mut self.streams[stream_idx], &mut self.muxh.tracks, frame)?;
            if let Some(pkt) = converted {
                self.mux_stream(stream_idx, &mut input.fifo, pkt, out)?;
            }
        }
        Ok(())
    }

    /// Muxes one frame in non-fragmented mode (`MuxStream`).
    pub fn mux_stream<O: Mp4AccessOut>(
        &mut self,
        stream_idx: usize,
        fifo: &mut VecDeque<VlcFrame>,
        mut data: VlcFrame,
        out: &mut O,
    ) -> VlcResult<()> {
        let track_idx = self.streams[stream_idx].track_idx;

        if (data.flags & BLOCK_FLAG_DISCONTINUITY) != 0
            && self.muxh.tracks[track_idx].last_sample().is_some()
        {
            if self.streams[stream_idx].first_dts != VLC_TICK_INVALID {
                let frag = self.is_fragmented();
                let start_dts = self.start_dts;
                let ok = create_current_edit(
                    &self.streams[stream_idx],
                    &mut self.muxh.tracks[track_idx],
                    start_dts,
                    frag,
                );
                if !ok {
                    return Err(VlcError::NoMem);
                }
            }
            let stream = &mut self.streams[stream_idx];
            stream.length_neg = 0;
            stream.first_dts = VLC_TICK_INVALID;
            stream.last_dts = VLC_TICK_INVALID;
            stream.last_pts = VLC_TICK_INVALID;
        }

        if self.streams[stream_idx].first_dts == VLC_TICK_INVALID {
            let first = dts_fb_pts(&data);
            self.streams[stream_idx].first_dts = first;
            if self.start_dts == VLC_TICK_INVALID {
                self.start_dts = first;
            }
        }

        let cat = self.muxh.tracks[track_idx].fmt.cat;
        if cat != EsCategory::Spu {
            if let Some(next) = fifo.front() {
                if (next.flags & BLOCK_FLAG_DISCONTINUITY) != 0 {
                    let track = &self.muxh.tracks[track_idx];
                    if track.fmt.cat == EsCategory::Video {
                        data.length = vlc_tick_from_samples(
                            track.fmt.video.frame_rate_base as i64,
                            track.fmt.video.frame_rate,
                        );
                        if (data.flags & BLOCK_FLAG_SINGLE_FIELD) != 0 {
                            data.length >>= 1;
                        }
                    } else if track.fmt.cat == EsCategory::Audio
                        && track.fmt.audio.rate != 0
                        && data.nb_samples != 0
                    {
                        data.length =
                            vlc_tick_from_samples(data.nb_samples as i64, track.fmt.audio.rate);
                    } else if data.length <= 0 {
                        data.length = 1;
                    }
                } else {
                    let diff = dts_fb_pts(next) - dts_fb_pts(&data);
                    if diff < vlc_tick_from_sec(1) {
                        data.length = diff;
                    }
                }
            }

            let stream = &mut self.streams[stream_idx];
            if data.length <= 0 {
                stream.length_neg += data.length - 1;
                data.length = 1;
            } else if stream.length_neg < 0 {
                let recover = (data.length / 4).min(-stream.length_neg);
                data.length -= recover;
                stream.length_neg += recover;
            }
        } else {
            // SPU_ES: back-fill previous empty SPU clearer duration
            if let Some(last_sample) = self.muxh.tracks[track_idx].last_sample().copied() {
                if last_sample.length == 0 {
                    let mut updated = last_sample;
                    let len = (dts_fb_pts(&data) - self.streams[stream_idx].last_dts).max(0);
                    updated.length = len;
                    self.muxh.tracks[track_idx].update_last_sample(updated);
                }
            }
        }

        // Flag interlacing on first interlaced video block
        if cat == EsCategory::Video
            && (data.flags & BLOCK_FLAG_INTERLACED_MASK) != 0
            && self.muxh.tracks[track_idx].interlacing == Mp4MuxInterlacing::None
        {
            self.muxh.tracks[track_idx].interlacing = if (data.flags & BLOCK_FLAG_SINGLE_FIELD) != 0
            {
                Mp4MuxInterlacing::SingleField
            } else if (data.flags & BLOCK_FLAG_TOP_FIELD_FIRST) != 0 {
                Mp4MuxInterlacing::TopBottom
            } else {
                Mp4MuxInterlacing::BottomTop
            };
        }

        let stream = &mut self.streams[stream_idx];
        stream.last_dts = dts_fb_pts(&data);
        if data.pts > stream.last_pts {
            stream.last_pts = data.pts;
        }

        let pts_dts = if data.dts != VLC_TICK_INVALID && data.pts > data.dts {
            data.pts - data.dts
        } else {
            0
        };

        let sample = Mp4MuxSample {
            pos: self.pos,
            size: data.data.len(),
            pts_dts,
            length: data.length,
            flags: data.flags,
        };

        stream.last_dts = dts_fb_pts(&data);

        let data_len = data.data.len() as u64;
        if self.muxh.tracks[track_idx].add_sample(sample) {
            self.pos += data_len;
            out.write(data)?;
        }

        // Add SPU clearing tag when sample has positive duration
        if cat == EsCategory::Spu && sample.length > 0 {
            let codec = self.muxh.tracks[track_idx].fmt.codec;
            let empty_bytes: Option<Vec<u8>> =
                if codec == VLC_CODEC_SUBT || codec == VLC_CODEC_QTXT || codec == VLC_CODEC_TX3G {
                    Some(vec![0, 1, b' '])
                } else if codec == VLC_CODEC_TTML {
                    Some(format!("<tt xmlns=\"{TT_NS} {TT_NS_STYLING}\"/>").into_bytes())
                } else if codec == VLC_CODEC_WEBVTT {
                    Some(b"\x00\x00\x00\x08vtte".to_vec())
                } else {
                    None
                };

            self.streams[stream_idx].last_dts += sample.length;

            if let Some(bytes) = empty_bytes {
                let closer_size = bytes.len();
                let closer = Mp4MuxSample {
                    pos: self.pos,
                    size: closer_size,
                    pts_dts: 0,
                    length: 0,
                    flags: 0,
                };
                if self.muxh.tracks[track_idx].add_sample(closer) {
                    self.pos += closer_size as u64;
                    out.write(VlcFrame::new(bytes))?;
                }
            }
        }

        let track_dur = self.muxh.tracks[track_idx].duration;
        if track_dur > self.read_duration {
            self.read_duration = track_dur;
        }
        Ok(())
    }

    /// Finalizes non-fragmented MP4/MOV/3GP output (`Close`).
    pub fn close<O: Mp4AccessOut>(&mut self, out: &mut O) -> VlcResult<()> {
        self.reorder_streams();

        let mdat_total = self.pos.saturating_sub(self.mdat_pos);
        let mut bo = Mp4BoxBuffer::with_capacity(16);
        if mdat_total >= (1u64 << 32) {
            bo.add_32be(1);
            bo.add_fourcc_bytes(b"mdat");
            bo.add_64be(mdat_total);
        } else {
            bo.add_32be(8);
            bo.add_fourcc_bytes(b"wide");
            bo.add_32be(mdat_total.saturating_sub(8) as u32);
            bo.add_fourcc_bytes(b"mdat");
        }

        out.seek(self.mdat_pos)?;
        out.write(bo.into_frame())?;

        let mut is_64bit_ext = self.pos > u32::MAX as u64;
        if is_64bit_ext {
            self.muxh.set_64bit_ext();
        }

        let mut moov_pos = self.pos;
        let mut moov = self.muxh.get_moov(0);

        while self.fast_start && !moov.is_empty() {
            let mut mdat_size = self.pos.saturating_sub(self.mdat_pos);

            if !is_64bit_ext && self.pos + (moov.len() as u64) > u32::MAX as u64 {
                self.muxh.set_64bit_ext();
                is_64bit_ext = true;
                moov = self.muxh.get_moov(0);
            }

            let moov_len = moov.len();
            self.muxh.shift_samples(moov_len as i64);
            let shifted = self.muxh.get_moov(0);
            debug_assert_eq!(shifted.len(), moov_len);
            moov = shifted;

            let mut buf = vec![0u8; FASTSTART_MOVE_CHUNK_SIZE];
            while mdat_size > 0 {
                let chunk = (FASTSTART_MOVE_CHUNK_SIZE as u64).min(mdat_size) as usize;
                let src_off = self.mdat_pos + mdat_size - chunk as u64;
                out.seek(src_off)?;
                let n = match out.read(&mut buf[..chunk]) {
                    Ok(n) => n,
                    Err(_) => {
                        self.fast_start = false;
                        break;
                    }
                };
                if n < chunk {
                    self.fast_start = false;
                    break;
                }
                let dst_off = self.mdat_pos + mdat_size + moov_len as u64 - chunk as u64;
                out.seek(dst_off)?;
                out.write(VlcFrame::new(buf[..chunk].to_vec()))?;
                mdat_size -= chunk as u64;
            }

            if !self.fast_start {
                continue;
            }

            moov_pos = self.mdat_pos;
            self.mdat_pos += moov_len as u64;
            self.fast_start = false;
        }

        out.seek(moov_pos)?;
        if !moov.is_empty() {
            out.write(moov.into_frame())?;
        }
        Ok(())
    }

    // ========================================================================
    // Fragmented MP4 (`mp4frag` / `mp4stream`) Submodule
    // ========================================================================

    /// Builds a `moof` box and transfers queued frames into `towrite` (`GetMoofBox`).
    fn get_moof_box(
        &mut self,
        barrier_time: VlcTick,
        write_pos: u64,
    ) -> Option<(Mp4BoxBuffer, usize)> {
        let mut mdat_total_size: usize = 0;
        let mut fixup_offset: Option<usize> = None;

        let mut moof = Mp4BoxBuffer::new_box(b"moof");
        let mut mfhd = Mp4BoxBuffer::new_full_box(b"mfhd", 0, 0);
        mfhd.add_32be(self.mfhd_sequence);
        self.mfhd_sequence = self.mfhd_sequence.wrapping_add(1);
        moof.gather(mfhd);

        for (trak_idx, stream) in self.streams.iter_mut().enumerate() {
            let track = &self.muxh.tracks[stream.track_idx];
            let mut traf = Mp4BoxBuffer::new_box(b"traf");
            let mut sample_idx: u32 = 0;
            let mut time = stream.written_duration;
            let mut all_same_size = true;
            let mut all_same_length = true;

            if let Some(first) = stream.read.front() {
                for entry in stream.read.entries.iter().skip(1) {
                    if !all_same_length && !all_same_size {
                        break;
                    }
                    all_same_length &= entry.block.length == first.block.length;
                    all_same_size &= entry.block.data.len() == first.block.data.len();
                }
            }

            let mut tfhd_flags: u32 = 0;
            if let Some(first) = stream.read.front() {
                if all_same_length
                    && first.block.length != track.default_sample_duration
                    && first.block.length != 0
                {
                    tfhd_flags |= MP4_TFHD_DFLT_SAMPLE_DURATION;
                }
                if all_same_size
                    && first.block.data.len() as u32 != track.default_sample_size
                    && !first.block.data.is_empty()
                {
                    tfhd_flags |= MP4_TFHD_DFLT_SAMPLE_SIZE;
                }
            } else {
                tfhd_flags |= MP4_TFHD_DURATION_IS_EMPTY;
            }

            // tfhd
            let mut tfhd = Mp4BoxBuffer::new_full_box(b"tfhd", 0, tfhd_flags);
            tfhd.add_32be(track.id);
            if let Some(first) = stream.read.front() {
                if (tfhd_flags & MP4_TFHD_DFLT_SAMPLE_DURATION) != 0 {
                    tfhd.add_32be(samples_from_vlc_tick(first.block.length, track.timescale) as u32);
                }
                if (tfhd_flags & MP4_TFHD_DFLT_SAMPLE_SIZE) != 0 {
                    tfhd.add_32be(first.block.data.len() as u32);
                }
            }
            traf.gather(tfhd);

            // tfdt (version 1, 64-bit base media decode time)
            let mut tfdt = Mp4BoxBuffer::new_full_box(b"tfdt", 1, 0);
            tfdt.add_64be(samples_from_vlc_tick(stream.written_duration, track.timescale) as u64);
            traf.gather(tfdt);

            // trun
            if let Some(first) = stream.read.front() {
                let mut trun_flags: u32 = 0;
                if stream.has_iframes && (first.block.flags & BLOCK_FLAG_TYPE_I) == 0 {
                    trun_flags |= MP4_TRUN_FIRST_FLAGS;
                }
                if !all_same_length
                    || ((tfhd_flags & MP4_TFHD_DFLT_SAMPLE_DURATION) == 0
                        && track.default_sample_duration == 0)
                {
                    trun_flags |= MP4_TRUN_SAMPLE_DURATION;
                }
                if !all_same_size
                    || ((tfhd_flags & MP4_TFHD_DFLT_SAMPLE_SIZE) == 0
                        && track.default_sample_size == 0)
                {
                    trun_flags |= MP4_TRUN_SAMPLE_SIZE;
                }
                if track.has_b_frames {
                    trun_flags |= MP4_TRUN_SAMPLE_TIME_OFFSET;
                }
                if fixup_offset.is_none() {
                    trun_flags |= MP4_TRUN_DATA_OFFSET;
                }

                let mut trun = Mp4BoxBuffer::new_full_box(b"trun", 0, trun_flags);

                // Count entries up to barrier_time
                let mut entry_count: u32 = 0;
                let mut run_time = stream.written_duration;
                for entry in &stream.read.entries {
                    if barrier_time != 0 && run_time + entry.block.length > barrier_time {
                        break;
                    }
                    entry_count += 1;
                    run_time += entry.block.length;
                }
                trun.add_32be(entry_count);

                if (trun_flags & MP4_TRUN_DATA_OFFSET) != 0 {
                    fixup_offset = Some(moof.len() + traf.len() + trun.len());
                    trun.add_32be(0xdead_beef);
                }

                if (trun_flags & MP4_TRUN_FIRST_FLAGS) != 0 {
                    trun.add_32be(1 << 16); // non-keyframe
                }

                while entry_count > 0 {
                    let Some(entry) = stream.read.dequeue() else {
                        break;
                    };

                    if (trun_flags & MP4_TRUN_SAMPLE_DURATION) != 0 {
                        trun.add_32be(
                            samples_from_vlc_tick(entry.block.length, track.timescale) as u32,
                        );
                    }
                    if (trun_flags & MP4_TRUN_SAMPLE_SIZE) != 0 {
                        trun.add_32be(entry.block.data.len() as u32);
                    }
                    if (trun_flags & MP4_TRUN_SAMPLE_TIME_OFFSET) != 0 {
                        let diff = if entry.block.dts != VLC_TICK_INVALID
                            && entry.block.pts > entry.block.dts
                        {
                            entry.block.pts - entry.block.dts
                        } else {
                            0
                        };
                        trun.add_32be(samples_from_vlc_tick(diff, track.timescale) as u32);
                    }

                    mdat_total_size += entry.block.data.len();
                    let entry_flags = entry.block.flags;
                    let entry_len = entry.block.length;

                    stream.towrite.enqueue(entry);
                    entry_count -= 1;
                    sample_idx += 1;

                    if stream.has_iframes
                        && (entry_flags & BLOCK_FLAG_TYPE_I) != 0
                        && (track.fmt.cat == EsCategory::Video
                            || track.fmt.cat == EsCategory::Audio)
                    {
                        stream.add_keyframe_entry(write_pos, trak_idx as u8, sample_idx, time);
                    }
                    time += entry_len;
                }

                traf.gather(trun);
            }

            moof.gather(traf);
        }

        let moof_len = moof.len() as u32;
        moof.fix(moof_len);

        if let Some(off) = fixup_offset {
            moof.set_32be(off, moof_len + 8);
        }

        moof.flags |= BLOCK_FLAG_TYPE_I;
        Some((moof, mdat_total_size))
    }

    /// Writes fragment `mdat` box header followed by queued `towrite` payloads (`WriteFragmentMDAT`).
    fn write_fragment_mdat<O: Mp4AccessOut>(
        &mut self,
        total_size: usize,
        out: &mut O,
    ) -> VlcResult<()> {
        let mut mdat = Mp4BoxBuffer::new_box(b"mdat");
        debug_assert_eq!(mdat.len(), 8);
        let box_size = (mdat.len() + total_size) as u32;
        mdat.fix(box_size);
        self.pos += mdat.len() as u64;
        out.write(mdat.into_frame())?;

        for stream in &mut self.streams {
            while let Some(mut entry) = stream.towrite.dequeue() {
                self.pos += entry.block.data.len() as u64;
                stream.written_duration += entry.block.length;
                entry.block.flags &= !BLOCK_FLAG_TYPE_I;
                out.write(entry.block)?;
            }
        }
        Ok(())
    }

    /// Builds `mfra` box containing `tfra` entries for indexed streams (`GetMfraBox`).
    fn get_mfra_box(&self) -> Option<Mp4BoxBuffer> {
        let mut mfra: Option<Mp4BoxBuffer> = None;
        for stream in &self.streams {
            if !stream.index_entries.is_empty() {
                let mut tfra = Mp4BoxBuffer::new_full_box(b"tfra", 0, 0);
                tfra.add_32be(self.muxh.tracks[stream.track_idx].id);
                tfra.add_32be(0x3); // reserved + field length sizes (1, 1, 4) -> (0, 0, 3)
                tfra.add_32be(stream.index_entries.len() as u32);
                for idx in &stream.index_entries {
                    tfra.add_32be(idx.time as u32);
                    tfra.add_32be(idx.moof_offset as u32);
                    tfra.add_8(idx.traf);
                    tfra.add_8(idx.trun);
                    tfra.add_32be(idx.sample);
                }

                let box_mfra = mfra.get_or_insert_with(|| Mp4BoxBuffer::new_box(b"mfra"));
                box_mfra.gather(tfra);
            }
        }
        mfra
    }

    /// Emits `ftyp` + `moov` initialization segment with `BLOCK_FLAG_HEADER` (`FlushHeader`).
    fn flush_header<O: Mp4AccessOut>(&mut self, out: &mut O) -> VlcResult<()> {
        if self.pos >= (1u64 << 32) {
            self.muxh.set_64bit_ext();
        }
        let mut ftyp = self.muxh.get_ftyp();
        let moov = self.muxh.get_moov(0);
        ftyp.gather(moov);
        ftyp.flags |= BLOCK_FLAG_HEADER;
        self.pos += ftyp.len() as u64;
        out.write(ftyp.into_frame())?;
        self.header_sent = true;
        Ok(())
    }

    /// Flushes buffered fragment data into `moof` + `mdat` boxes (`WriteFragments`).
    pub fn write_fragments<O: Mp4AccessOut>(&mut self, flush: bool, out: &mut O) -> VlcResult<()> {
        let mut barrier_time = self.written_duration + FRAGMENT_LENGTH;
        let mut has_samples = false;
        let mut iframe_first = true;

        if !self.header_sent {
            for stream in &self.streams {
                let track = &mut self.muxh.tracks[stream.track_idx];
                let _ = create_current_edit(stream, track, self.start_dts, true);
            }
        }

        for stream in &self.streams {
            if let Some(first) = stream.read.front() {
                let cat = self.muxh.tracks[stream.track_idx].fmt.cat;
                has_samples = true;
                if (first.block.flags & BLOCK_FLAG_TYPE_I) == 0 && cat == EsCategory::Video {
                    iframe_first = false;
                }
                if stream.has_iframes
                    && stream.last_iframe_time > stream.written_duration
                    && (cat == EsCategory::Video || cat == EsCategory::Audio)
                {
                    barrier_time = barrier_time.min(stream.last_iframe_time);
                }
            }
        }

        if !self.header_sent {
            self.reorder_streams();
            self.flush_header(out)?;
        }

        if has_samples {
            let eff_barrier = if flush { 0 } else { barrier_time };
            if let Some((mut moof, mdat_size)) = self.get_moof_box(eff_barrier, self.pos) {
                if mdat_size > 0 {
                    if iframe_first {
                        moof.flags |= MP4_MUX_BLOCK_FLAG_SYNC;
                    }
                    moof.flags |= MP4_MUX_BLOCK_FLAG_BOUNDARY;
                    self.pos += moof.len() as u64;
                    debug_assert!((moof.flags & BLOCK_FLAG_TYPE_I) != 0);
                    out.write(moof.into_frame())?;
                    self.write_fragment_mdat(mdat_size, out)?;

                    for stream in &mut self.streams {
                        stream.last_iframe_time = 0;
                    }
                }
            }
        }
        Ok(())
    }

    /// Processes queued frames across `inputs` in fragmented mode (`MuxFrag`).
    pub fn mux_frag<O: Mp4AccessOut>(
        &mut self,
        inputs: &mut [Mp4InputStream],
        out: &mut O,
    ) -> VlcResult<()> {
        let Some(i_stream) = select_next_input_min(inputs, 1) else {
            return Ok(());
        };
        let input = &mut inputs[i_stream];
        let Some(stream_idx) = input.stream_idx else {
            return Err(VlcError::Generic("missing stream".into()));
        };
        let Some(block) = input.fifo.pop_front() else {
            return Err(VlcError::Generic("empty fifo".into()));
        };
        self.mux_frag_block(stream_idx, block, out)
    }

    /// Muxes one frame in fragmented mode (`MuxFragBlock`).
    pub fn mux_frag_block<O: Mp4AccessOut>(
        &mut self,
        stream_idx: usize,
        current_block: VlcFrame,
        out: &mut O,
    ) -> VlcResult<()> {
        let converted =
            block_convert(&mut self.streams[stream_idx], &mut self.muxh.tracks, current_block)?;
        let Some(current_block) = converted else {
            return Ok(());
        };

        if self.streams[stream_idx].first_dts == VLC_TICK_INVALID {
            self.streams[stream_idx].first_dts = current_block.dts;
            if self.start_dts == VLC_TICK_INVALID {
                self.start_dts = current_block.dts;
            }
        }

        let track_idx = self.streams[stream_idx].track_idx;
        if let Some(mut held) = self.streams[stream_idx].held_entry.take() {
            if held.block.length < 1 {
                if (current_block.flags & BLOCK_FLAG_DISCONTINUITY) == 0 {
                    held.block.length = current_block.dts - held.block.dts;
                }
                if held.block.length < 1 {
                    length_local_fixup(&self.muxh.tracks[track_idx], &mut held.block);
                }
            }

            let held_flags = held.block.flags;
            let held_length = held.block.length;
            self.streams[stream_idx].read.enqueue(held);

            let cur_dur = self.muxh.tracks[track_idx].duration;
            if self.streams[stream_idx].has_iframes
                && (held_flags & BLOCK_FLAG_TYPE_I) != 0
                && cur_dur - self.written_duration < FRAGMENT_LENGTH
            {
                self.streams[stream_idx].last_iframe_time = cur_dur;
            }

            self.muxh.tracks[track_idx].duration = cur_dur + held_length.max(0);
        }

        let cur_flags = current_block.flags;
        let cur_dts = current_block.dts;
        let cur_pts = current_block.pts;
        let run = self.streams[stream_idx].current_run;
        self.streams[stream_idx].held_entry = Some(Mp4FragEntry {
            block: current_block,
            run,
        });

        if self.muxh.tracks[track_idx].fmt.cat == EsCategory::Video {
            if !self.streams[stream_idx].has_iframes && (cur_flags & BLOCK_FLAG_TYPE_I) != 0 {
                self.streams[stream_idx].has_iframes = true;
            }
            if !self.muxh.tracks[track_idx].has_b_frames
                && cur_dts != VLC_TICK_INVALID
                && cur_pts > cur_dts
            {
                self.muxh.tracks[track_idx].has_b_frames = true;
            }
        }

        // Update global fragment read/written durations
        let mut min_read_duration = self.muxh.tracks[track_idx].duration;
        let mut min_written_duration = self.streams[stream_idx].written_duration;
        for s in &self.streams {
            let t = &self.muxh.tracks[s.track_idx];
            if t.fmt.cat != EsCategory::Video && t.fmt.cat != EsCategory::Audio {
                continue;
            }
            if t.duration < min_read_duration {
                min_read_duration = t.duration;
            }
            if s.written_duration < min_written_duration {
                min_written_duration = s.written_duration;
            }
        }
        self.read_duration = min_read_duration;
        self.written_duration = min_written_duration;

        if !self.streams[stream_idx].read.is_empty()
            && self.read_duration - self.written_duration >= FRAGMENT_LENGTH
        {
            self.write_fragments(false, out)?;
        }
        Ok(())
    }

    /// Finalizes fragmented MP4 output and emits `mfra`/`mfro` index for `mp4frag` (`CloseFrag`).
    pub fn close_frag<O: Mp4AccessOut>(&mut self, out: &mut O) -> VlcResult<()> {
        for stream in &mut self.streams {
            if let Some(mut held) = stream.held_entry.take() {
                if held.block.length < 1 {
                    length_local_fixup(&self.muxh.tracks[stream.track_idx], &mut held.block);
                }
                stream.read.enqueue(held);
            }
        }

        self.write_fragments(true, out)?;

        if self.mode == Mp4MuxMode::Mp4Frag {
            if let Some(mut mfra) = self.get_mfra_box() {
                let mut mfro = Mp4BoxBuffer::new_full_box(b"mfro", 0, 0);
                let mfra_len = mfra.len() as u32;
                mfra.fix(mfra_len);
                mfro.add_32be(mfra_len + MP4_MFRO_BOXSIZE);
                mfra.gather(mfro);
                let total = mfra.len() as u32;
                mfra.fix(total);
                out.write(mfra.into_frame())?;
            }
        }
        Ok(())
    }
}

// ============================================================================
// Private Helpers Matching C Module Static Functions
// ============================================================================

/// Creates an edit entry for `stream` on `track` (`CreateCurrentEdit`).
pub fn create_current_edit(
    stream: &Mp4Stream,
    track: &mut Mp4MuxTrackInfo,
    mux_start_dts: VlcTick,
    fragmented: bool,
) -> bool {
    let last_edit = track.last_edit().copied();
    if last_edit.is_some() && fragmented {
        return true;
    }
    let Some(last_sample) = track.last_sample().copied() else {
        return true;
    };

    let (start_time, start_offset) = match last_edit {
        None => (0, (stream.first_dts - mux_start_dts).max(0)),
        Some(prev) => ((prev.start_time + prev.duration).max(0), 0),
    };

    let duration = if fragmented {
        0
    } else {
        let span = if stream.last_pts != VLC_TICK_INVALID {
            stream.last_pts - stream.first_dts
        } else {
            stream.last_dts - stream.first_dts
        };
        span + last_sample.length
    };

    track.add_edit(Mp4MuxEdit {
        duration,
        start_time,
        start_offset,
    })
}

/// Feeds `extrabuilder` and converts codec bitstream formats (`BlockConvert`).
pub fn block_convert(
    stream: &mut Mp4Stream,
    tracks: &mut [Mp4MuxTrackInfo],
    frame: VlcFrame,
) -> VlcResult<Option<VlcFrame>> {
    let track = &mut tracks[stream.track_idx];
    if let Some(ref mut builder) = stream.extrabuilder {
        if track.sample_priv.is_empty() {
            builder.feed(&frame.data);
            let extra = builder.get();
            if !extra.is_empty() {
                track.sample_priv = extra.to_vec();
            }
        }
    }

    let converted = if track.fmt.codec == VLC_CODEC_AV1 {
        av1_pack_sample(frame)
    } else if track.fmt.codec == VLC_CODEC_H264
        || track.fmt.codec == VLC_CODEC_HEVC
        || track.fmt.codec == VLC_CODEC_VVC
    {
        hxxx_annexb_to_xvc(frame, 4)
    } else if track.fmt.codec == VLC_CODEC_SUBT {
        convert_subt(frame)
    } else {
        Some(frame)
    };
    Ok(converted)
}

/// Estimates frame duration for end-boundary samples (`LengthLocalFixup`).
pub fn length_local_fixup(track: &Mp4MuxTrackInfo, entry_data: &mut VlcFrame) {
    if track.fmt.cat == EsCategory::Video && track.fmt.video.frame_rate != 0 {
        entry_data.length = vlc_tick_from_samples(
            track.fmt.video.frame_rate_base as i64,
            track.fmt.video.frame_rate,
        );
    } else if track.fmt.cat == EsCategory::Audio
        && track.fmt.audio.rate != 0
        && entry_data.nb_samples != 0
    {
        entry_data.length =
            vlc_tick_from_samples(entry_data.nb_samples as i64, track.fmt.audio.rate);
    } else {
        entry_data.length = 1;
    }
}

/// Mirrors `sout_MuxGetStream(p_mux, 2, NULL)` selecting the earliest-DTS input with `>= 2` frames.
fn select_next_input(inputs: &[Mp4InputStream]) -> Option<usize> {
    select_next_input_min(inputs, 2)
}

/// Mirrors `sout_MuxGetStream(p_mux, min_count, NULL)`.
fn select_next_input_min(inputs: &[Mp4InputStream], min_count: usize) -> Option<usize> {
    let mut best: Option<(usize, VlcTick)> = None;
    for (idx, input) in inputs.iter().enumerate() {
        if input.fifo.len() < min_count {
            continue;
        }
        let front = &input.fifo[0];
        let ts = dts_fb_pts(front);
        match best {
            None => best = Some((idx, ts)),
            Some((_, best_ts)) if ts < best_ts => best = Some((idx, ts)),
            _ => {}
        }
    }
    best.map(|(idx, _)| idx)
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn find_box<'a>(mut data: &'a [u8], target: &[u8; 4]) -> Option<&'a [u8]> {
        while data.len() >= 8 {
            let size = u32::from_be_bytes([data[0], data[1], data[2], data[3]]) as usize;
            let fcc = &data[4..8];
            let actual_size = if size == 1 && data.len() >= 16 {
                u64::from_be_bytes(data[8..16].try_into().unwrap()) as usize
            } else {
                size
            };
            if actual_size < 8 || actual_size > data.len() {
                break;
            }
            if fcc == target {
                return Some(&data[..actual_size]);
            }
            data = &data[actual_size..];
        }
        None
    }

    #[test]
    fn test_stream_reorder_and_timescale_rules() {
        let mut mux = Mp4Muxer::open(Mp4MuxMode::Mp4, false);

        let mut spu = Mp4InputStream::new(EsFormat::new(EsCategory::Spu, VLC_CODEC_SUBT));
        let mut aud = Mp4InputStream::new(EsFormat::new(EsCategory::Audio, VLC_CODEC_OPUS));
        let mut vid_fmt = EsFormat::new(EsCategory::Video, VLC_CODEC_H264);
        vid_fmt.video = EsVideoFormat {
            width: 1920,
            height: 1080,
            frame_rate: 30,
            frame_rate_base: 1,
        };
        let mut vid = Mp4InputStream::new(vid_fmt);

        let spu_idx = mux.add_stream(&mut spu).unwrap();
        let aud_idx = mux.add_stream(&mut aud).unwrap();
        let vid_idx = mux.add_stream(&mut vid).unwrap();

        // Audio without rate defaults to 48000 and Opus adds iso2 extra brand.
        assert_eq!(mux.muxh.tracks[mux.streams[aud_idx].track_idx].timescale, 48000);
        assert!(mux.muxh.extra_brands.contains(&BRAND_ISO2));
        // Video 30fps clamps up to 90000 timescale.
        assert_eq!(mux.muxh.tracks[mux.streams[vid_idx].track_idx].timescale, 90000);
        // SPU keeps CLOCK_FREQ.
        assert_eq!(mux.muxh.tracks[mux.streams[spu_idx].track_idx].timescale, CLOCK_FREQ as u32);

        mux.reorder_streams();
        assert_eq!(mux.muxh.tracks[mux.streams[0].track_idx].fmt.cat, EsCategory::Video);
        assert_eq!(mux.muxh.tracks[mux.streams[0].track_idx].id, 1);
        assert_eq!(mux.muxh.tracks[mux.streams[1].track_idx].fmt.cat, EsCategory::Audio);
        assert_eq!(mux.muxh.tracks[mux.streams[1].track_idx].id, 2);
        assert_eq!(mux.muxh.tracks[mux.streams[2].track_idx].fmt.cat, EsCategory::Spu);
        assert_eq!(mux.muxh.tracks[mux.streams[2].track_idx].id, 3);
    }

    #[test]
    fn test_convert_subt_and_annexb_to_xvc() {
        let mut sub_frame = VlcFrame::new(b"Hello\0".to_vec());
        sub_frame.pts = vlc_tick_from_sec(1);
        let converted_sub = convert_subt(sub_frame).unwrap();
        assert_eq!(converted_sub.data, b"\x00\x05Hello");

        let annexb = VlcFrame::new(vec![
            0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0x00, 0x1e,
            0x00, 0x00, 0x01, 0x65, 0x88, 0x84,
        ]);
        let xvc = hxxx_annexb_to_xvc(annexb, 4).unwrap();
        assert_eq!(
            xvc.data,
            vec![
                0x00, 0x00, 0x00, 0x04, 0x67, 0x42, 0x00, 0x1e,
                0x00, 0x00, 0x00, 0x03, 0x65, 0x88, 0x84,
            ]
        );
    }

    #[test]
    fn test_faststart_moves_moov_before_mdat() {
        let mut mux = Mp4Muxer::open(Mp4MuxMode::Mp4, true);
        let mut vid_fmt = EsFormat::new(EsCategory::Video, VLC_CODEC_H264);
        vid_fmt.video = EsVideoFormat {
            width: 1280,
            height: 720,
            frame_rate: 25,
            frame_rate_base: 1,
        };
        let mut input = Mp4InputStream::new(vid_fmt);
        mux.add_stream(&mut input).unwrap();

        for i in 0..3 {
            let mut f = VlcFrame::new(vec![0x00, 0x00, 0x00, 0x01, 0x65, i as u8, 0xaa, 0xbb]);
            f.dts = VLC_TICK_0 + vlc_tick_from_ms(40 * i);
            f.pts = f.dts;
            f.length = vlc_tick_from_ms(40);
            f.flags = if i == 0 { BLOCK_FLAG_TYPE_I } else { BLOCK_FLAG_TYPE_P };
            input.push_frame(f);
        }

        let mut out = MemoryAccessOut::new();
        let mut inputs = [input];
        mux.mux(&mut inputs, &mut out).unwrap();
        mux.del_stream(&mut inputs[0], &mut out).unwrap();
        mux.close(&mut out).unwrap();

        let bytes = out.into_bytes();
        // Top-level boxes must be ftyp -> moov -> wide -> mdat in faststart mode.
        let ftyp = find_box(&bytes, b"ftyp").expect("ftyp box");
        let after_ftyp = &bytes[ftyp.len()..];
        assert_eq!(&after_ftyp[4..8], b"moov");
        let moov = find_box(after_ftyp, b"moov").expect("moov box");
        let after_moov = &after_ftyp[moov.len()..];
        assert_eq!(&after_moov[4..8], b"wide");
        assert_eq!(&after_moov[12..16], b"mdat");
    }

    #[test]
    fn test_fragmented_muxer_emits_moof_mdat_and_mfra() {
        let mut mux = Mp4Muxer::open(Mp4MuxMode::Mp4Frag, false);
        let mut vid_fmt = EsFormat::new(EsCategory::Video, VLC_CODEC_H264);
        vid_fmt.video = EsVideoFormat {
            width: 640,
            height: 360,
            frame_rate: 25,
            frame_rate_base: 1,
        };
        let mut input = Mp4InputStream::new(vid_fmt);
        mux.add_stream(&mut input).unwrap();

        for i in 0..6 {
            let mut f = VlcFrame::new(vec![0x00, 0x00, 0x01, 0x65, i as u8, 0x11]);
            f.dts = VLC_TICK_0 + vlc_tick_from_ms(600 * i);
            f.pts = f.dts;
            f.flags = if i % 2 == 0 { BLOCK_FLAG_TYPE_I } else { BLOCK_FLAG_TYPE_P };
            input.push_frame(f);
        }

        let mut out = MemoryAccessOut::new();
        let mut inputs = [input];
        while !inputs[0].fifo.is_empty() {
            mux.mux_frag(&mut inputs, &mut out).unwrap();
        }
        mux.close_frag(&mut out).unwrap();

        let bytes = out.into_bytes();
        assert!(find_box(&bytes, b"ftyp").is_some());
        let ftyp = find_box(&bytes, b"ftyp").unwrap();
        assert_eq!(&bytes[ftyp.len() + 4..ftyp.len() + 8], b"moov");
        assert!(bytes.windows(4).any(|w| w == b"moof"));
        assert!(bytes.windows(4).any(|w| w == b"mdat"));
        assert!(bytes.windows(4).any(|w| w == b"mfra"));
        assert!(bytes.windows(4).any(|w| w == b"mfro"));
    }
}
