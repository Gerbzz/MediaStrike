//! Pure-Rust port of `videolan/vlc` `modules/demux/vobsub.c` (with supporting inline helpers
//! from `modules/demux/vobsub.h`, `modules/demux/mpeg/pes.h`, `modules/demux/mpeg/ps.h`, and
//! `modules/demux/subtitle_helper.h`).
//!
//! Copyright (C) 1999-2004, 2009, 2015 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use std::fs::File;
use std::io::{BufRead, BufReader, Cursor, Read, Seek, SeekFrom};

use crate::prelude::*;

/// Number of entries in a VobSub CLUT palette (`VIDEO_PALETTE_CLUT_COUNT`).
pub const VIDEO_PALETTE_CLUT_COUNT: usize = 16;

/// FourCC for DVD SPU subtitles (`VLC_CODEC_SPU`).
pub const VLC_CODEC_SPU: VlcFourcc = VlcFourcc::from_bytes(*b"spu ");

/// Header signature required at the start of a VobSub `.idx` file.
pub const VOBSUB_IDX_HEADER_MAGIC: &str = "# VobSub index file";

/// Fallback SPU read size when a subtitle entry is the last one or has non-positive delta.
pub const VOBSUB_MAX_SPU_BLOCK_SIZE: usize = 65_535;

/// MPEG-PS stream IDs (`mpeg/ps.h` & `mpeg/pes.h`).
pub const PS_STREAM_ID_END_STREAM: u8 = 0xB9;
pub const PS_STREAM_ID_PACK_HEADER: u8 = 0xBA;
pub const PS_STREAM_ID_SYSTEM_HEADER: u8 = 0xBB;
pub const STREAM_ID_PROGRAM_STREAM_MAP: u8 = 0xBC;
pub const STREAM_ID_PRIVATE_STREAM_1: u8 = 0xBD;
pub const STREAM_ID_PADDING: u8 = 0xBE;
pub const STREAM_ID_PRIVATE_STREAM_2: u8 = 0xBF;
pub const STREAM_ID_ECM: u8 = 0xF0;
pub const STREAM_ID_EMM: u8 = 0xF1;
pub const STREAM_ID_DSM_CC: u8 = 0xF2;
pub const STREAM_ID_H222_1_TYPE_E: u8 = 0xF8;
pub const STREAM_ID_EXTENDED_STREAM_ID: u8 = 0xFD;
pub const STREAM_ID_PROGRAM_STREAM_DIRECTORY: u8 = 0xFF;

pub const PS_PACKET_ID_MASK_VOB: u16 = 0xBD00;
pub const PS_PACKET_ID_MASK_AOB: u16 = 0xA000;
pub const PS_PACKET_ID_MASK_EXTENDED: u16 = 0xFD00;
pub const PS_SPU_ID_OFFSET: u16 = PS_PACKET_ID_MASK_VOB | 0x20;
pub const PS_AOB_PACKET_ID_LPCM: u16 = PS_PACKET_ID_MASK_AOB | 0x00;
pub const PS_AOB_PACKET_ID_MLP: u16 = PS_PACKET_ID_MASK_AOB | 0x01;
pub const PS_VOB_PACKET_ID_MLP: u16 = PS_PACKET_ID_MASK_VOB | 0xA1;

/// Block flag for scrambled PES packets (`BLOCK_FLAG_SCRAMBLED`).
pub const BLOCK_FLAG_SCRAMBLED: u32 = 0x0100;

/// Sentinel invalid 90 kHz timestamp (`TS_90KHZ_INVALID`).
pub const TS_90KHZ_INVALID: i64 = -1;

/// Program Stream source context (`enum ps_source`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PsSource {
    Unknown,
    Vob,
    Aob,
}

/// Line buffer for `.idx` text parsing (`text_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextLines {
    lines: Vec<String>,
    cursor: usize,
}

impl TextLines {
    /// Creates an empty line buffer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Loads all lines from a buffered reader (`TextLoad`).
    pub fn load_from_reader<R: BufRead>(&mut self, reader: R) -> VlcResult<()> {
        self.lines.clear();
        self.cursor = 0;
        for line_res in reader.lines() {
            let line = line_res.map_err(|e| VlcError::Io(e.to_string()))?;
            self.lines.push(line);
        }
        Ok(())
    }

    /// Loads all lines from an in-memory UTF-8/lossy string.
    pub fn load_from_str(&mut self, text: &str) {
        self.lines = text
            .lines()
            .map(|line| line.trim_end_matches('\r').to_string())
            .collect();
        self.cursor = 0;
    }

    /// Releases stored lines (`TextUnload`).
    pub fn unload(&mut self) {
        self.lines.clear();
        self.cursor = 0;
    }

    /// Returns the next line and advances the cursor (`TextGetLine`).
    pub fn get_line(&mut self) -> Option<&str> {
        if self.cursor >= self.lines.len() {
            return None;
        }
        let line = &self.lines[self.cursor];
        self.cursor += 1;
        Some(line.as_str())
    }

    /// Returns total number of loaded lines.
    pub fn len(&self) -> usize {
        self.lines.len()
    }

    /// Returns whether no lines are loaded.
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}

/// Single subtitle timestamp and byte offset inside the `.sub` file (`subtitle_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SubtitleEntry {
    pub start: VlcTick,
    pub vobsub_location: i64,
}

/// Per-track VobSub index state (`vobsub_track_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VobSubTrack {
    pub es_id: Option<usize>,
    pub track_id: i32,
    pub language: String,
    pub current_subtitle: usize,
    pub subtitles: Vec<SubtitleEntry>,
    pub delay: VlcTick,
}

impl VobSubTrack {
    /// Creates a new track for the given VobSub track index and language.
    pub fn new(track_id: i32, language: impl Into<String>) -> Self {
        Self {
            es_id: None,
            track_id,
            language: language.into(),
            current_subtitle: 0,
            subtitles: Vec::new(),
            delay: 0,
        }
    }
}

/// Elementary stream initialization descriptor produced when registering a VobSub track.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VobSubEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub language: String,
    pub original_frame_width: u32,
    pub original_frame_height: u32,
    pub has_palette: bool,
    pub palette: [u32; VIDEO_PALETTE_CLUT_COUNT],
}

/// Output sink abstraction mirroring `es_out_t` (`es_out_Add`, `es_out_Control`, `es_out_Send`).
pub trait VobSubOutput {
    fn add_es(&mut self, fmt: &VobSubEsFormat) -> usize;
    fn is_es_selected(&self, es_id: usize) -> bool;
    fn send_packet(&mut self, es_id: usize, frame: VlcFrame);
}

/// Simple in-memory `VobSubOutput` implementation for standalone demuxing and testing.
#[derive(Debug, Default, Clone)]
pub struct MemoryVobSubOutput {
    pub tracks: Vec<VobSubEsFormat>,
    pub selected: Vec<bool>,
    pub packets: Vec<(usize, VlcFrame)>,
}

impl MemoryVobSubOutput {
    /// Creates a new empty in-memory output collector.
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks whether an elementary stream ID is currently selected.
    pub fn set_selected(&mut self, es_id: usize, is_selected: bool) {
        if let Some(flag) = self.selected.get_mut(es_id) {
            *flag = is_selected;
        }
    }
}

impl VobSubOutput for MemoryVobSubOutput {
    fn add_es(&mut self, fmt: &VobSubEsFormat) -> usize {
        let id = self.tracks.len();
        self.tracks.push(fmt.clone());
        self.selected.push(true);
        id
    }

    fn is_es_selected(&self, es_id: usize) -> bool {
        self.selected.get(es_id).copied().unwrap_or(false)
    }

    fn send_packet(&mut self, es_id: usize, frame: VlcFrame) {
        self.packets.push((es_id, frame));
    }
}

/// Demuxer control queries (`DEMUX_*`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxQuery {
    CanSeek,
    GetLength,
    GetTime,
    SetTime(VlcTick),
    GetPosition,
    SetPosition(f64),
    SetNextDemuxTime(VlcTick),
    CanPause,
    SetPauseState(bool),
    CanControlPace,
    GetPtsDelay,
    GetFps,
    GetMeta,
    GetTitleInfo,
    HasUnsupportedMeta,
    GetAttachments,
    CanRecord,
}

/// Demuxer control responses.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlReply {
    Ack,
    Bool(bool),
    Tick(VlcTick),
    Position(f64),
}

/// Demux step return state matching VLC `VLC_DEMUXER_*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    Success,
    Eof,
}

/// Trait combining `Read` and `Seek` for trait-object `.sub` streams.
pub trait ReadSeek: Read + Seek {}
impl<T: Read + Seek> ReadSeek for T {}

/// Parsed PES header fields (`ts_pes_header_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TsPesHeader {
    pub dts: i64,
    pub pts: i64,
    pub stream_id: u8,
    pub scrambling: bool,
    pub size: usize,
}

impl Default for TsPesHeader {
    fn default() -> Self {
        Self {
            dts: TS_90KHZ_INVALID,
            pts: TS_90KHZ_INVALID,
            stream_id: 0,
            scrambling: false,
            size: 0,
        }
    }
}

/// Converts 90 kHz MPEG timestamp to VLC ticks (`FROM_SCALE`).
#[inline]
pub const fn from_scale_90khz(ts_90khz: i64) -> VlcTick {
    VLC_TICK_0 + ((ts_90khz * 100) / 9)
}

/// Extracts a 33-bit MPEG-2 PES PTS/DTS timestamp (`GetPESTimestamp`).
#[inline]
pub fn get_pes_timestamp(data: &[u8]) -> Option<i64> {
    if data.len() < 5 {
        return None;
    }
    let ts = (((data[0] & 0x0e) as i64) << 29)
        | ((data[1] as i64) << 22)
        | (((data[2] & 0xfe) as i64) << 14)
        | ((data[3] as i64) << 7)
        | ((data[4] as i64) >> 1);
    Some(ts)
}

/// Validates marker bits/flags and extracts a 33-bit PES timestamp (`ExtractPESTimestamp`).
#[inline]
pub fn extract_pes_timestamp(data: &[u8], flags: u8) -> Option<i64> {
    if data.len() < 5 {
        return None;
    }
    if (data[0] & 0xC1) != 0x01
        || (data[2] & 0x01) != 0x01
        || (data[4] & 0x01) != 0x01
        || (data[0] & 0x30) == 0
        || (data[0] >> 5) > flags
    {
        return None;
    }
    get_pes_timestamp(data)
}

/// Parses a PES header (`ParsePESHeader` from `mpeg/pes.h`).
pub fn parse_pes_header(header: &[u8]) -> VlcResult<TsPesHeader> {
    if header.len() < 9 {
        return Err(VlcError::Generic("PES header shorter than 9 bytes".into()));
    }
    if header[0] != 0 || header[1] != 0 || header[2] != 1 {
        return Err(VlcError::Generic("invalid PES start code".into()));
    }

    let mut h = TsPesHeader {
        stream_id: header[3],
        ..TsPesHeader::default()
    };

    let skip: usize = match header[3] {
        STREAM_ID_PROGRAM_STREAM_MAP
        | STREAM_ID_PADDING
        | STREAM_ID_PRIVATE_STREAM_2
        | STREAM_ID_ECM
        | STREAM_ID_EMM
        | STREAM_ID_PROGRAM_STREAM_DIRECTORY
        | STREAM_ID_DSM_CC
        | STREAM_ID_H222_1_TYPE_E => {
            h.scrambling = false;
            6
        }
        _ => {
            if (header[6] & 0xC0) == 0x80 {
                // MPEG-2 PES
                let skip_len = header[8] as usize + 9;
                h.scrambling = (header[6] & 0x30) != 0;

                if (header[7] & 0x80) != 0 {
                    if header.len() >= 9 + 5 {
                        if let Some(pts) = extract_pes_timestamp(&header[9..], header[7] >> 6) {
                            h.pts = pts;
                        }
                    }
                    if (header[7] & 0x40) != 0 && header.len() >= 14 + 5 {
                        if let Some(dts) = extract_pes_timestamp(&header[14..], 0x01) {
                            h.dts = dts;
                        }
                    }
                }
                skip_len
            } else {
                // MPEG-1 PES
                let mut skip_len = 6usize;
                h.scrambling = false;

                while skip_len < 23 && header[skip_len] == 0xff {
                    skip_len += 1;
                    if header.len() < skip_len + 1 {
                        return Err(VlcError::Generic("truncated MPEG-1 PES stuffing".into()));
                    }
                }
                if skip_len == 23 {
                    return Err(VlcError::Generic("too much MPEG-1 stuffing".into()));
                }
                if (header[skip_len] & 0xC0) == 0x40 {
                    skip_len += 2;
                }
                if header.len() < skip_len + 1 {
                    return Err(VlcError::Generic("truncated MPEG-1 PES header".into()));
                }
                if (header[skip_len] & 0x20) != 0 {
                    if header.len() >= skip_len + 5 {
                        if let Some(pts) =
                            extract_pes_timestamp(&header[skip_len..], header[skip_len] >> 4)
                        {
                            h.pts = pts;
                        }
                    }
                    if (header[skip_len] & 0x10) != 0 && header.len() >= skip_len + 10 {
                        if let Some(dts) = extract_pes_timestamp(&header[skip_len + 5..], 0x01) {
                            h.dts = dts;
                        }
                        skip_len += 10;
                    } else {
                        skip_len += 5;
                    }
                } else {
                    if header[skip_len] != 0x0F {
                        return Err(VlcError::Generic("invalid MPEG-1 PES marker".into()));
                    }
                    skip_len += 1;
                }
                skip_len
            }
        }
    };

    h.size = skip;
    Ok(h)
}

/// Returns the MPEG-PS packet size (`ps_pkt_size` from `mpeg/ps.h`).
pub fn ps_pkt_size(data: &[u8]) -> Option<usize> {
    if data.len() < 4 {
        return None;
    }

    match data[3] {
        PS_STREAM_ID_END_STREAM => Some(4),
        PS_STREAM_ID_PACK_HEADER => {
            if data.len() > 4 {
                if data.len() >= 14 && (data[4] >> 6) == 0x01 {
                    return Some(14 + (data[13] & 0x07) as usize);
                }
                if data.len() >= 12 && (data[4] >> 4) == 0x02 {
                    return Some(12);
                }
            }
            None
        }
        _ => {
            if data.len() >= 6 {
                Some(6 + (((data[4] as usize) << 8) | (data[5] as usize)))
            } else {
                None
            }
        }
    }
}

/// Returns the logical stream/sub-stream ID of a PES packet (`ps_pkt_id` from `mpeg/ps.h`).
pub fn ps_pkt_id(pkt: &[u8], source: PsSource) -> u16 {
    if pkt.len() < 4 {
        return 0;
    }
    if pkt[3] == STREAM_ID_PRIVATE_STREAM_1 {
        let mut sub_id: u8 = 0;
        if pkt.len() >= 9 {
            let start = 9 + pkt[8] as usize;
            if pkt.len() > start {
                sub_id = pkt[start];

                if sub_id == 0xa0 && pkt.len() >= start + 7 && pkt[start + 6] != 0x80 {
                    return PS_PACKET_ID_MASK_AOB | ((sub_id & 0x01) as u16);
                }
                if sub_id == 0xa1 && source == PsSource::Aob {
                    return PS_PACKET_ID_MASK_AOB | ((sub_id & 0x01) as u16);
                }
            }
        }
        return PS_PACKET_ID_MASK_VOB | (sub_id as u16);
    }

    if pkt.len() >= 9
        && pkt[3] == STREAM_ID_EXTENDED_STREAM_ID
        && (pkt[6] & 0xC0) == 0x80
        && (pkt[7] & 0x01) == 0x01
    {
        let flags = pkt[7];
        let mut skip = 9usize;
        if (flags & 0x80) != 0 {
            skip += 5;
            if (flags & 0x40) != 0 {
                skip += 5;
            }
        }
        if (flags & 0x20) != 0 {
            skip += 6;
        }
        if (flags & 0x10) != 0 {
            skip += 3;
        }
        if (flags & 0x08) != 0 {
            skip += 1;
        }
        if (flags & 0x04) != 0 {
            skip += 1;
        }
        if (flags & 0x02) != 0 {
            skip += 2;
        }

        if skip < pkt.len() && (pkt[skip] & 0x01) != 0 {
            let flags2 = pkt[skip];
            skip += 1;
            if (flags2 & 0x80) != 0 {
                skip += 16;
            }
            if (flags2 & 0x40) != 0 && skip < pkt.len() {
                skip += 1 + pkt[skip] as usize;
            }
            if (flags2 & 0x20) != 0 {
                skip += 2;
            }
            if (flags2 & 0x10) != 0 {
                skip += 2;
            }

            if skip + 1 < pkt.len() {
                let ext_field_len = pkt[skip] & 0x7f;
                if ext_field_len >= 1 {
                    let ext_flag = (pkt[skip + 1] >> 7) & 0x1;
                    if ext_flag == 0 {
                        return PS_PACKET_ID_MASK_EXTENDED | ((pkt[skip + 1] & 0x7f) as u16);
                    }
                }
            }
        }
    }

    pkt[3] as u16
}

/// Parses a PES packet in place, stripping PES header + `skip_extra` bytes and updating PTS/DTS
/// (`ps_pkt_parse_pes` from `mpeg/ps.h`).
pub fn ps_pkt_parse_pes(pkt: &mut VlcFrame, skip_extra: i32) -> VlcResult<()> {
    let pesh = parse_pes_header(&pkt.data)?;
    let mut skip = pesh.size;

    if pesh.scrambling {
        pkt.flags |= BLOCK_FLAG_SCRAMBLED;
    }

    if skip_extra >= 0 {
        skip += skip_extra as usize;
    } else if pkt.data.len() > skip + 3
        && (ps_pkt_id(&pkt.data, PsSource::Aob) == PS_AOB_PACKET_ID_MLP
            || ps_pkt_id(&pkt.data, PsSource::Vob) == PS_VOB_PACKET_ID_MLP)
    {
        skip += 4 + pkt.data[skip + 3] as usize;
    }

    if pkt.data.len() <= skip {
        return Err(VlcError::Generic("PES packet has no payload after header".into()));
    }

    pkt.data.drain(..skip);

    if pesh.pts != TS_90KHZ_INVALID {
        pkt.pts = from_scale_90khz(pesh.pts);
        if pesh.dts != TS_90KHZ_INVALID {
            pkt.dts = from_scale_90khz(pesh.dts);
        } else {
            pkt.dts = pkt.pts;
        }
    }

    Ok(())
}

/// Converts a 16-entry ARGB palette to AYVU (`vobsub_palette_argb2ayvu` from `vobsub.h`).
pub fn vobsub_palette_argb2ayvu(src: &[u32; VIDEO_PALETTE_CLUT_COUNT]) -> [u32; VIDEO_PALETTE_CLUT_COUNT] {
    let mut dst = [0u32; VIDEO_PALETTE_CLUT_COUNT];
    for i in 0..VIDEO_PALETTE_CLUT_COUNT {
        let r = ((src[i] >> 16) & 0xff) as i32;
        let g = ((src[i] >> 8) & 0xff) as i32;
        let b = (src[i] & 0xff) as i32;

        let y = ((r * 2104 + g * 4130 + b * 802 + 4096 + 131_072).abs() >> 13).min(235) as u32;
        let u = ((r * -1214 + g * -2384 + b * 3598 + 4096 + 1_048_576).abs() >> 13).min(240) as u32;
        let v = ((r * 3598 + g * -3013 + b * -585 + 4096 + 1_048_576).abs() >> 13).min(240) as u32;
        dst[i] = ((y & 0xff) << 16) | ((v & 0xff) << 8) | (u & 0xff);
    }
    dst
}

/// Parses a `palette: ...` line of 16 hex colors into AYVU format (`vobsub_palette_parse`).
pub fn vobsub_palette_parse(line: &str) -> VlcResult<[u32; VIDEO_PALETTE_CLUT_COUNT]> {
    let rest = line
        .strip_prefix("palette:")
        .ok_or_else(|| VlcError::InvalidArg("missing 'palette:' prefix".into()))?;

    let mut palette = [0u32; VIDEO_PALETTE_CLUT_COUNT];
    let mut count = 0usize;
    for part in rest.split(',') {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            return Err(VlcError::InvalidArg("empty palette entry".into()));
        }
        let hex = trimmed
            .strip_prefix("0x")
            .or_else(|| trimmed.strip_prefix("0X"))
            .unwrap_or(trimmed);
        if count >= VIDEO_PALETTE_CLUT_COUNT {
            break;
        }
        palette[count] = u32::from_str_radix(hex, 16)
            .map_err(|_| VlcError::InvalidArg("invalid hex palette entry".into()))?;
        count += 1;
    }

    if count != VIDEO_PALETTE_CLUT_COUNT {
        return Err(VlcError::InvalidArg(format!(
            "expected {VIDEO_PALETTE_CLUT_COUNT} palette entries, found {count}"
        )));
    }

    Ok(vobsub_palette_argb2ayvu(&palette))
}

/// Parses a `size: WxH` line (`vobsub_size_parse`).
pub fn vobsub_size_parse(line: &str) -> VlcResult<(u32, u32)> {
    let rest = line
        .strip_prefix("size:")
        .ok_or_else(|| VlcError::InvalidArg("missing 'size:' prefix".into()))?
        .trim_start();

    let (w_str, h_str) = rest
        .split_once('x')
        .ok_or_else(|| VlcError::InvalidArg("missing 'x' separator in size".into()))?;

    let w_digits: String = w_str.chars().take_while(|c| c.is_ascii_digit()).collect();
    let h_digits: String = h_str.chars().take_while(|c| c.is_ascii_digit()).collect();
    if w_digits.is_empty() || h_digits.is_empty() {
        return Err(VlcError::InvalidArg("missing dimension digits".into()));
    }
    let w = w_digits
        .parse::<u32>()
        .map_err(|_| VlcError::InvalidArg("invalid width".into()))?;
    let h = h_digits
        .parse::<u32>()
        .map_err(|_| VlcError::InvalidArg("invalid height".into()))?;
    Ok((w, h))
}

/// Case-insensitive substring check matching `strcasestr(first_line, "# VobSub index file")`.
pub fn is_vobsub_idx_header(first_line: &str) -> bool {
    first_line
        .to_ascii_lowercase()
        .contains(&VOBSUB_IDX_HEADER_MAGIC.to_ascii_lowercase())
}

/// Derives the `.sub` path/URL from an `.idx` path/URL (`Open` lines 178-183).
pub fn derive_sub_url(idx_url: &str) -> String {
    if idx_url.len() >= 4 {
        let mut s = idx_url.to_string();
        if let Some((idx, _)) = s.char_indices().rev().nth(3) {
            // Mirror byte-level replacement when ASCII; safe char-boundary fallback otherwise.
            if s.len() - idx == 4 {
                s.replace_range(idx.., ".sub");
                return s;
            }
        }
        let prefix_len = idx_url.len() - 4;
        if idx_url.is_char_boundary(prefix_len) {
            return format!("{}.sub", &idx_url[..prefix_len]);
        }
    }
    idx_url.to_string()
}

/// Parses a C `SCNi64`-style integer (optional sign, `0x` hex, `0` octal, or decimal).
fn parse_c_scni64(input: &str) -> Option<i64> {
    let s = input.trim_start();
    if s.is_empty() {
        return None;
    }
    let (neg, rest) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };

    let (radix, digits_src) = if let Some(r) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
        (16, r)
    } else if rest.starts_with('0') && rest.len() > 1 {
        (8, &rest[1..])
    } else {
        (10, rest)
    };

    let digits: String = digits_src
        .chars()
        .take_while(|c| c.is_digit(radix))
        .collect();
    if digits.is_empty() {
        // Handle bare "0"
        if rest.starts_with('0') && radix == 8 {
            return Some(0);
        }
        return None;
    }

    let val = i64::from_str_radix(&digits, radix).ok()?;
    Some(if neg { -val } else { val })
}

/// Parses a decimal integer from a colon-delimited segment, allowing optional leading sign.
fn parse_signed_decimal_prefix(s: &str) -> Option<(i32, bool, &str)> {
    let s = s.trim_start();
    let (neg, rest) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };
    let digit_len = rest
        .bytes()
        .take_while(|b| b.is_ascii_digit())
        .count();
    if digit_len == 0 {
        return None;
    }
    let val = rest[..digit_len].parse::<i32>().ok()?;
    Some((val, neg, &rest[digit_len..]))
}

fn parse_unsigned_decimal_prefix(s: &str) -> Option<(i32, &str)> {
    let s = s.trim_start();
    let digit_len = s.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digit_len == 0 {
        return None;
    }
    let val = s[..digit_len].parse::<i32>().ok()?;
    Some((val, &s[digit_len..]))
}

/// Parses `id: <lang>, index: <n>` or `id: , index: <n>` (`ParseVobSubIDX`).
pub fn parse_id_line(line: &str) -> Option<(String, i32)> {
    let rest = line.strip_prefix("id:")?;
    let trimmed = rest.trim_start();
    if let Some(after_comma) = trimmed.strip_prefix(',') {
        let idx_part = after_comma.trim_start().strip_prefix("index:")?;
        let (track_id, neg, _) = parse_signed_decimal_prefix(idx_part)?;
        let track_id = if neg { -track_id } else { track_id };
        return Some((String::new(), track_id));
    }

    let (lang_part, after_comma) = trimmed.split_once(',')?;
    let lang: String = lang_part
        .chars()
        .take_while(|&c| c != ' ' && c != ',')
        .take(32)
        .collect();
    if lang.is_empty() {
        return None;
    }
    let idx_part = after_comma.trim_start().strip_prefix("index:")?;
    let (track_id, neg, _) = parse_signed_decimal_prefix(idx_part)?;
    let track_id = if neg { -track_id } else { track_id };
    Some((lang, track_id))
}

/// Parses `timestamp: hh:mm:ss:mss, filepos: <loc>` (`ParseVobSubIDX`).
pub fn parse_timestamp_line(line: &str) -> Option<(VlcTick, i64)> {
    let rest = line.strip_prefix("timestamp:")?;
    let (h, _, after_h) = parse_signed_decimal_prefix(rest)?;
    let after_h = after_h.strip_prefix(':')?;
    let (m, _, after_m) = parse_signed_decimal_prefix(after_h)?;
    let after_m = after_m.strip_prefix(':')?;
    let (s, _, after_s) = parse_signed_decimal_prefix(after_m)?;
    let after_s = after_s.strip_prefix(':')?;
    let (ms, _, after_ms) = parse_signed_decimal_prefix(after_s)?;

    let filepos_part = after_ms.trim_start().strip_prefix(',')?.trim_start();
    let loc_str = filepos_part.strip_prefix("filepos:")?;
    let loc = parse_c_scni64(loc_str)?;

    let start = vlc_tick_from_sec((h as i64) * 3600 + (m as i64) * 60 + (s as i64))
        + vlc_tick_from_ms(ms as i64);
    Some((start, loc))
}

/// Parses `delay: [sign]hh:mm:ss:mss` (`ParseVobSubIDX`, case-insensitive `delay:`).
pub fn parse_delay_line(line: &str) -> Option<VlcTick> {
    if line.len() < 6 || !line[..6].eq_ignore_ascii_case("delay:") {
        return None;
    }
    let rest = &line[6..];
    let (h, neg, after_h) = parse_signed_decimal_prefix(rest)?;
    let after_h = after_h.strip_prefix(':')?;
    let (m, after_m) = parse_unsigned_decimal_prefix(after_h)?;
    let after_m = after_m.strip_prefix(':')?;
    let (s, after_s) = parse_unsigned_decimal_prefix(after_m)?;

    let ms = if let Some(after_colon) = after_s.strip_prefix(':') {
        parse_unsigned_decimal_prefix(after_colon).map(|(v, _)| v).unwrap_or(0)
    } else {
        0
    };

    let sign: i64 = if neg { -1 } else { 1 };
    let gap = vlc_tick_from_sec((h as i64) * 3600 + (m as i64) * 60 + (s as i64))
        + vlc_tick_from_ms(ms as i64);
    Some(gap * sign)
}

/// Pure-Rust VobSub `.idx`/`.sub` demuxer (`demux_sys_t` + `Open`/`Close`/`Demux`/`Control`).
pub struct VobSubDemuxer {
    pub next_demux_date: VlcTick,
    pub length: VlcTick,
    pub tracks: Vec<VobSubTrack>,
    pub original_frame_width: u32,
    pub original_frame_height: u32,
    pub has_palette: bool,
    pub palette: [u32; VIDEO_PALETTE_CLUT_COUNT],
    sub_stream: Box<dyn ReadSeek>,
}

impl VobSubDemuxer {
    /// Opens a VobSub `.idx` file on disk and automatically opens its companion `.sub` file (`Open`).
    pub fn open_idx_path<O: VobSubOutput>(idx_path: &str, out: &mut O) -> VlcResult<Self> {
        let idx_file = File::open(idx_path).map_err(|e| VlcError::Io(e.to_string()))?;
        let sub_path = derive_sub_url(idx_path);
        let sub_file = File::open(&sub_path).map_err(|_| {
            VlcError::NotFound(format!("couldn't open .sub Vobsub file: {sub_path}"))
        })?;
        Self::open_with_streams(BufReader::new(idx_file), Box::new(sub_file), out)
    }

    /// Opens a VobSub demuxer from an in-memory `.idx` string and `.sub` byte buffer.
    pub fn open_from_memory<O: VobSubOutput>(
        idx_text: &str,
        sub_bytes: Vec<u8>,
        out: &mut O,
    ) -> VlcResult<Self> {
        Self::open_with_streams(
            BufReader::new(Cursor::new(idx_text.as_bytes())),
            Box::new(Cursor::new(sub_bytes)),
            out,
        )
    }

    /// Opens a VobSub demuxer from a buffered `.idx` reader and a seekable `.sub` stream (`Open`).
    pub fn open_with_streams<R: BufRead, O: VobSubOutput>(
        mut idx_reader: R,
        sub_stream: Box<dyn ReadSeek>,
        out: &mut O,
    ) -> VlcResult<Self> {
        let mut first_line = String::new();
        let bytes_read = idx_reader
            .read_line(&mut first_line)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        if bytes_read == 0 {
            return Err(VlcError::Generic("could not read vobsub IDX file".into()));
        }
        if !is_vobsub_idx_header(&first_line) {
            return Err(VlcError::Generic(
                "this doesn't seem to be a vobsub file".into(),
            ));
        }

        let mut txt = TextLines::new();
        txt.lines.push(first_line.trim_end_matches(['\r', '\n']).to_string());
        for line_res in idx_reader.lines() {
            let line = line_res.map_err(|e| VlcError::Io(e.to_string()))?;
            txt.lines.push(line);
        }

        let mut demuxer = Self {
            next_demux_date: 0,
            length: 0,
            tracks: Vec::new(),
            original_frame_width: 0,
            original_frame_height: 0,
            has_palette: false,
            palette: [0u32; VIDEO_PALETTE_CLUT_COUNT],
            sub_stream,
        };

        demuxer.parse_vobsub_idx(&mut txt, out);
        txt.unload();

        // Find the total length of the vobsubs.
        let mut max_len: VlcTick = 0;
        for track in &demuxer.tracks {
            if let Some(last) = track.subtitles.last() {
                if last.start > max_len {
                    max_len = last.start;
                }
            }
        }
        if max_len != 0 {
            max_len += vlc_tick_from_sec(1);
        }
        demuxer.length = max_len;

        Ok(demuxer)
    }

    /// Parses loaded `.idx` lines and registers tracks with `out` (`ParseVobSubIDX`).
    fn parse_vobsub_idx<O: VobSubOutput>(&mut self, txt: &mut TextLines, out: &mut O) {
        while let Some(line_ref) = txt.get_line() {
            let line = line_ref.to_string();
            if line.is_empty() || line.starts_with('\r') || line.starts_with('\n') || line.starts_with('#') {
                continue;
            }

            if line.starts_with("size:") {
                if let Ok((w, h)) = vobsub_size_parse(&line) {
                    self.original_frame_width = w;
                    self.original_frame_height = h;
                }
            } else if line.starts_with("palette:") {
                if let Ok(pal) = vobsub_palette_parse(&line) {
                    self.palette = pal;
                    self.has_palette = true;
                }
            } else if line.starts_with("id:") {
                if let Some((language, track_id)) = parse_id_line(&line) {
                    let mut tk = VobSubTrack::new(track_id, language.clone());
                    let fmt = VobSubEsFormat {
                        category: EsCategory::Spu,
                        codec: VLC_CODEC_SPU,
                        id: track_id,
                        language,
                        original_frame_width: self.original_frame_width,
                        original_frame_height: self.original_frame_height,
                        has_palette: self.has_palette,
                        palette: self.palette,
                    };
                    tk.es_id = Some(out.add_es(&fmt));
                    self.tracks.push(tk);
                }
            } else if line.starts_with("timestamp:") {
                if let Some(current_tk) = self.tracks.last_mut() {
                    if let Some((start, location)) = parse_timestamp_line(&line) {
                        current_tk.subtitles.push(SubtitleEntry {
                            start: start + current_tk.delay,
                            vobsub_location: location,
                        });
                    }
                }
            } else if line.len() >= 6 && line[..6].eq_ignore_ascii_case("delay:") {
                if let Some(current_tk) = self.tracks.last_mut() {
                    if let Some(delta) = parse_delay_line(&line) {
                        current_tk.delay += delta;
                    }
                }
            }
        }
    }

    /// Reads and demuxes subtitle blocks up to `next_demux_date` (`Demux`).
    pub fn demux<O: VobSubOutput>(&mut self, out: &mut O) -> VlcResult<DemuxStatus> {
        for i in 0..self.tracks.len() {
            if self.tracks[i].current_subtitle >= self.tracks[i].subtitles.len() {
                continue;
            }

            let mut max_date = self.next_demux_date;
            if max_date <= 0 && self.tracks[i].current_subtitle < self.tracks[i].subtitles.len() {
                let cur = self.tracks[i].current_subtitle;
                max_date = self.tracks[i].subtitles[cur].start + 1;
            }

            while self.tracks[i].current_subtitle < self.tracks[i].subtitles.len()
                && self.tracks[i].subtitles[self.tracks[i].current_subtitle].start < max_date
            {
                let cur = self.tracks[i].current_subtitle;
                let sub_start = self.tracks[i].subtitles[cur].start;
                let pos = self.tracks[i].subtitles[cur].vobsub_location;
                let mut size: i64 = 0;
                if cur + 1 < self.tracks[i].subtitles.len() {
                    size = self.tracks[i].subtitles[cur + 1].vobsub_location - pos;
                }
                if size <= 0 {
                    size = VOBSUB_MAX_SPU_BLOCK_SIZE as i64;
                }

                if pos < 0
                    || self
                        .sub_stream
                        .seek(SeekFrom::Start(pos as u64))
                        .is_err()
                {
                    self.tracks[i].current_subtitle += 1;
                    continue;
                }

                let read_len = size as usize;
                let mut buf = vec![0u8; read_len];
                let mut total_read = 0usize;
                while total_read < read_len {
                    match self.sub_stream.read(&mut buf[total_read..]) {
                        Ok(0) => break,
                        Ok(n) => total_read += n,
                        Err(_) => break,
                    }
                }
                buf.truncate(total_read);

                if buf.len() > 6 {
                    let mut frame = VlcFrame::new(buf);
                    frame.pts = VLC_TICK_0 + sub_start;
                    Self::demux_vobsub_packet(&self.tracks, &mut frame, out)?;
                }

                self.tracks[i].current_subtitle += 1;
            }
        }

        self.next_demux_date = 0;
        Ok(DemuxStatus::Success)
    }

    /// Demuxes an MPEG-PS chunk containing SPU PES packets (`DemuxVobSub`).
    pub fn demux_vobsub_packet<O: VobSubOutput>(
        tracks: &[VobSubTrack],
        bk: &mut VlcFrame,
        out: &mut O,
    ) -> VlcResult<()> {
        let mut offset = 0usize;
        let len = bk.data.len();

        while offset + 6 < len {
            let slice = &bk.data[offset..];
            let Some(pkt_size) = ps_pkt_size(slice) else {
                break;
            };
            if pkt_size == 0 || pkt_size > slice.len() {
                break;
            }
            if slice[0] != 0 || slice[1] != 0 || slice[2] != 0x01 {
                break;
            }

            let id = ps_pkt_id(&slice[..pkt_size], PsSource::Vob);
            if (id & 0xffe0) != PS_SPU_ID_OFFSET {
                offset += pkt_size;
                continue;
            }

            let mut pkt = VlcFrame::new(slice[..pkt_size].to_vec());
            offset += pkt_size;

            if ps_pkt_parse_pes(&mut pkt, 1).is_err() {
                continue;
            }

            let spu_id = (id & !PS_SPU_ID_OFFSET) as i32;
            for tk in tracks {
                pkt.dts = bk.pts;
                pkt.pts = bk.pts;
                pkt.length = 0;

                if let Some(es_id) = tk.es_id {
                    if tk.track_id == spu_id {
                        out.send_packet(es_id, pkt);
                        bk.pts = VLC_TICK_INVALID; // only first packet has a pts
                        break;
                    }
                }
            }
        }

        Ok(())
    }

    /// Handles demuxer control queries (`Control`).
    pub fn control<O: VobSubOutput>(
        &mut self,
        query: DemuxQuery,
        out: &O,
    ) -> VlcResult<DemuxControlReply> {
        match query {
            DemuxQuery::CanSeek => Ok(DemuxControlReply::Bool(true)),
            DemuxQuery::GetLength => Ok(DemuxControlReply::Tick(self.length)),
            DemuxQuery::GetTime => {
                let selected_idx = self.first_selected_track(out);
                if let Some(idx) = selected_idx {
                    let tk = &self.tracks[idx];
                    if tk.current_subtitle < tk.subtitles.len() {
                        return Ok(DemuxControlReply::Tick(
                            tk.subtitles[tk.current_subtitle].start,
                        ));
                    }
                }
                Err(VlcError::Generic("no active subtitle timestamp".into()))
            }
            DemuxQuery::SetTime(target) => {
                for tk in &mut self.tracks {
                    tk.current_subtitle = 0;
                    while tk.current_subtitle < tk.subtitles.len()
                        && tk.subtitles[tk.current_subtitle].start < target
                    {
                        tk.current_subtitle += 1;
                    }
                    if tk.current_subtitle >= tk.subtitles.len() {
                        return Err(VlcError::Generic("seek time past end of track".into()));
                    }
                }
                Ok(DemuxControlReply::Ack)
            }
            DemuxQuery::GetPosition => {
                let Some(idx) = self.first_selected_track(out) else {
                    return Err(VlcError::Generic("no selected ES found".into()));
                };
                let tk = &self.tracks[idx];
                let pos = if tk.current_subtitle >= tk.subtitles.len() {
                    1.0
                } else if !tk.subtitles.is_empty() && self.length > 0 {
                    (tk.subtitles[tk.current_subtitle].start as f64) / (self.length as f64)
                } else {
                    0.0
                };
                Ok(DemuxControlReply::Position(pos))
            }
            DemuxQuery::SetPosition(f) => {
                let target = (f * (self.length as f64)) as VlcTick;
                self.control(DemuxQuery::SetTime(target), out)
            }
            DemuxQuery::SetNextDemuxTime(t) => {
                self.next_demux_date = t;
                Ok(DemuxControlReply::Ack)
            }
            DemuxQuery::CanPause | DemuxQuery::CanControlPace => Ok(DemuxControlReply::Bool(false)),
            DemuxQuery::SetPauseState(_) => Ok(DemuxControlReply::Ack),
            DemuxQuery::GetPtsDelay
            | DemuxQuery::GetFps
            | DemuxQuery::GetMeta
            | DemuxQuery::GetTitleInfo
            | DemuxQuery::HasUnsupportedMeta
            | DemuxQuery::GetAttachments
            | DemuxQuery::CanRecord => Err(VlcError::Unsupported("unsupported demux control".into())),
        }
    }

    fn first_selected_track<O: VobSubOutput>(&self, out: &O) -> Option<usize> {
        self.tracks.iter().position(|tk| {
            tk.es_id
                .map(|id| out.is_es_selected(id))
                .unwrap_or(false)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_vobsub_pes_packet(spu_sub_id: u8, payload: &[u8]) -> Vec<u8> {
        // MPEG-2 PES packet: start_code(3) + stream_id(0xBD) + len(2) + flags(2) + hdr_len(1=0) + sub_id(1) + payload
        let pes_body_len = 3 + 1 + payload.len();
        let mut pkt = Vec::with_capacity(6 + pes_body_len);
        pkt.extend_from_slice(&[0x00, 0x00, 0x01, STREAM_ID_PRIVATE_STREAM_1]);
        pkt.push(((pes_body_len >> 8) & 0xff) as u8);
        pkt.push((pes_body_len & 0xff) as u8);
        pkt.extend_from_slice(&[0x80, 0x00, 0x00]); // MPEG-2 PES, no PTS/DTS, 0 header data bytes
        pkt.push(spu_sub_id);
        pkt.extend_from_slice(payload);
        pkt
    }

    #[test]
    fn test_idx_header_size_palette_and_sub_url() {
        assert!(is_vobsub_idx_header("# VobSub index file, v7 (do not modify this line!)"));
        assert!(is_vobsub_idx_header("# vobsub INDEX FILE, v7"));
        assert!(!is_vobsub_idx_header("1\n00:00:01,000 --> 00:00:02,000\n"));

        assert_eq!(derive_sub_url("movie.idx"), "movie.sub");
        assert_eq!(derive_sub_url("/tmp/test.IDX"), "/tmp/test.sub");

        assert_eq!(vobsub_size_parse("size: 720x480"), Ok((720, 480)));
        assert!(vobsub_size_parse("size: invalid").is_err());

        let pal = vobsub_palette_parse(
            "palette: 000000, ffffff, 808080, ff0000, 00ff00, 0000ff, ffff00, ff00ff, \
             00ffff, 112233, 445566, 778899, aabbcc, ddeeff, 102030, 405060",
        )
        .expect("palette should parse");
        assert_eq!(pal.len(), VIDEO_PALETTE_CLUT_COUNT);
        // Black (0x000000) -> Y=16, V=128, U=128 => 0x00108080
        assert_eq!(pal[0], 0x0010_8080);
        // White (0xffffff) -> Y=235, V=128, U=128 => 0x00eb8080
        assert_eq!(pal[1], 0x00eb_8080);
    }

    #[test]
    fn test_id_timestamp_and_delay_parsing() {
        assert_eq!(parse_id_line("id: en, index: 0"), Some(("en".to_string(), 0)));
        assert_eq!(parse_id_line("id: , index: 3"), Some((String::new(), 3)));

        let (ts, loc) =
            parse_timestamp_line("timestamp: 01:02:03:450, filepos: 0x001a80").expect("ts");
        assert_eq!(ts, vlc_tick_from_sec(3723) + vlc_tick_from_ms(450));
        assert_eq!(loc, 0x001a80);

        assert_eq!(
            parse_delay_line("delay: -00:00:02:500"),
            Some(-(vlc_tick_from_sec(2) + vlc_tick_from_ms(500)))
        );
        assert_eq!(
            parse_delay_line("DELAY: 00:01:00:000"),
            Some(vlc_tick_from_sec(60))
        );
    }

    #[test]
    fn test_demux_vobsub_packets_and_seek_controls() {
        let spu0 = build_vobsub_pes_packet(0x20, &[0xaa, 0xbb, 0xcc, 0xdd]);
        let spu1 = build_vobsub_pes_packet(0x20, &[0x11, 0x22, 0x33, 0x44]);
        let non_spu = build_vobsub_pes_packet(0x80, &[0x99, 0x88, 0x77]);

        let pos0 = 0usize;
        let pos1 = spu0.len() + non_spu.len();
        let mut sub_bytes = Vec::new();
        sub_bytes.extend_from_slice(&spu0);
        sub_bytes.extend_from_slice(&non_spu);
        sub_bytes.extend_from_slice(&spu1);

        let idx_text = format!(
            "# VobSub index file, v7\n\
             size: 720x576\n\
             palette: 000000, ffffff, 808080, ff0000, 00ff00, 0000ff, ffff00, ff00ff, \
             00ffff, 112233, 445566, 778899, aabbcc, ddeeff, 102030, 405060\n\
             id: en, index: 0\n\
             delay: 00:00:01:000\n\
             timestamp: 00:00:02:000, filepos: 0x{pos0:x}\n\
             timestamp: 00:00:05:000, filepos: 0x{pos1:x}\n"
        );

        let mut out = MemoryVobSubOutput::new();
        let mut demuxer =
            VobSubDemuxer::open_from_memory(&idx_text, sub_bytes, &mut out).expect("open");

        assert_eq!(demuxer.tracks.len(), 1);
        assert_eq!(demuxer.original_frame_width, 720);
        assert_eq!(demuxer.original_frame_height, 576);
        assert!(demuxer.has_palette);
        // Last subtitle start = 5s + 1s delay = 6s; total length = 6s + 1s = 7s.
        assert_eq!(demuxer.length, vlc_tick_from_sec(7));

        // Demux first subtitle (at 3s with delay)
        assert_eq!(demuxer.control(DemuxQuery::GetTime, &out), Ok(DemuxControlReply::Tick(vlc_tick_from_sec(3))));
        demuxer
            .control(DemuxQuery::SetNextDemuxTime(vlc_tick_from_sec(4)), &out)
            .unwrap();
        assert_eq!(demuxer.demux(&mut out), Ok(DemuxStatus::Success));
        assert_eq!(out.packets.len(), 1);
        assert_eq!(out.packets[0].0, 0);
        assert_eq!(out.packets[0].1.pts, VLC_TICK_0 + vlc_tick_from_sec(3));
        assert_eq!(out.packets[0].1.data, vec![0xaa, 0xbb, 0xcc, 0xdd]);

        // Seek back to start and demux both
        demuxer
            .control(DemuxQuery::SetTime(vlc_tick_from_sec(0)), &out)
            .unwrap();
        assert_eq!(demuxer.tracks[0].current_subtitle, 0);
        demuxer
            .control(DemuxQuery::SetNextDemuxTime(vlc_tick_from_sec(10)), &out)
            .unwrap();
        assert_eq!(demuxer.demux(&mut out), Ok(DemuxStatus::Success));
        assert_eq!(out.packets.len(), 3);
        assert_eq!(out.packets[2].1.pts, VLC_TICK_0 + vlc_tick_from_sec(6));
        assert_eq!(out.packets[2].1.data, vec![0x11, 0x22, 0x33, 0x44]);
        assert_eq!(
            demuxer.control(DemuxQuery::GetPosition, &out),
            Ok(DemuxControlReply::Position(1.0))
        );
    }

    #[test]
    fn test_demux_vobsub_only_first_packet_gets_pts() {
        let mut combined = build_vobsub_pes_packet(0x21, &[0x01, 0x02]);
        combined.extend_from_slice(&build_vobsub_pes_packet(0x21, &[0x03, 0x04]));

        let mut tk = VobSubTrack::new(1, "fr");
        let mut out = MemoryVobSubOutput::new();
        let es_id = out.add_es(&VobSubEsFormat {
            category: EsCategory::Spu,
            codec: VLC_CODEC_SPU,
            id: 1,
            language: "fr".to_string(),
            original_frame_width: 720,
            original_frame_height: 480,
            has_palette: false,
            palette: [0; VIDEO_PALETTE_CLUT_COUNT],
        });
        tk.es_id = Some(es_id);

        let mut frame = VlcFrame::new(combined);
        frame.pts = VLC_TICK_0 + vlc_tick_from_sec(12);
        VobSubDemuxer::demux_vobsub_packet(&[tk], &mut frame, &mut out).unwrap();

        assert_eq!(out.packets.len(), 2);
        assert_eq!(out.packets[0].1.pts, VLC_TICK_0 + vlc_tick_from_sec(12));
        assert_eq!(out.packets[1].1.pts, VLC_TICK_INVALID);
    }
}
