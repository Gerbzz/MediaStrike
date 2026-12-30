//! Pure-Rust port of `videolan/vlc` `modules/demux/webvtt.c`.
//!
//! WEBVTT text demuxer (packing cues into ISO/IEC 14496-30 `vttc`/`vttx` boxes).
//!
//! Upstream provenance:
//! - Source file: `modules/demux/webvtt.c` (~749 LOC), with shared parser
//!   contract from `modules/codec/webvtt/webvtt.h` / `modules/codec/webvtt/webvtt.c`.
//! - Copyright (C) 2017 VideoLabs, VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GPL-2.0-or-later.

use crate::prelude::*;
use std::cmp::Ordering;

/// Preallocation chunk size (`WEBVTT_PREALLOC`).
pub const WEBVTT_PREALLOC: usize = 64;

/// WEBVTT SPU codec FourCC (`VLC_CODEC_WEBVTT`).
pub const VLC_CODEC_WEBVTT: VlcFourcc = VlcFourcc::from_bytes(*b"wvtt");

/// ISO/IEC 14496-30 WebVTT box FourCC atoms.
pub const ATOM_IDEN: VlcFourcc = VlcFourcc::from_bytes(*b"iden");
pub const ATOM_PAYL: VlcFourcc = VlcFourcc::from_bytes(*b"payl");
pub const ATOM_STTG: VlcFourcc = VlcFourcc::from_bytes(*b"sttg");
pub const ATOM_VTTC: VlcFourcc = VlcFourcc::from_bytes(*b"vttc");
pub const ATOM_VTTE: VlcFourcc = VlcFourcc::from_bytes(*b"vtte");
pub const ATOM_VTTX: VlcFourcc = VlcFourcc::from_bytes(*b"vttx");

/// Discontinuity frame flag (`BLOCK_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 1 << 0;

/// Demuxer step status (`VLC_DEMUXER_SUCCESS` / `VLC_DEMUXER_EOF`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    Success,
    Eof,
}

/// WebVTT header block type (`enum webvtt_header_line_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
#[repr(u8)]
pub enum WebVttHeaderLine {
    Style = 1,
    Region = 2,
}

/// Parsed WebVTT cue (`webvtt_cue_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct WebVttCue {
    pub start: VlcTick,
    pub stop: VlcTick,
    pub id: Option<String>,
    pub text: Option<String>,
    pub attrs: Option<String>,
}

impl WebVttCue {
    /// Initializes an empty cue (`webvtt_cue_Init`).
    pub fn init(&mut self) {
        *self = Self::default();
    }

    /// Clears all string fields (`webvtt_cue_Clean`).
    pub fn clean(&mut self) {
        self.attrs = None;
        self.text = None;
        self.id = None;
    }
}

/// Timeline index entry (`struct index_entry_s`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct IndexEntry {
    pub time: VlcTick,
    pub active: u32,
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub extra: Vec<u8>,
}

impl EsFormat {
    /// Initializes an elementary stream format (`es_format_Init`).
    pub fn new(category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            category,
            codec,
            id: -1,
            extra: Vec::new(),
        }
    }
}

/// Output sink abstraction replacing VLC's `es_out_t`.
pub trait EsOut {
    /// Registers an elementary stream (`es_out_Add`) and returns its handle ID.
    fn add_es(&mut self, fmt: &EsFormat) -> Option<usize>;
    /// Sets the Program Clock Reference (`es_out_SetPCR`).
    fn set_pcr(&mut self, pcr: VlcTick);
    /// Sends a demuxed frame to an elementary stream (`es_out_Send`).
    fn send(&mut self, es_id: usize, frame: VlcFrame);
}

/// In-memory `EsOut` recorder useful for callers and tests.
#[derive(Debug, Default, Clone)]
pub struct RecordingEsOut {
    pub streams: Vec<EsFormat>,
    pub pcrs: Vec<VlcTick>,
    pub packets: Vec<(usize, VlcFrame)>,
}

impl EsOut for RecordingEsOut {
    fn add_es(&mut self, fmt: &EsFormat) -> Option<usize> {
        let id = self.streams.len();
        self.streams.push(fmt.clone());
        Some(id)
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }

    fn send(&mut self, es_id: usize, frame: VlcFrame) {
        self.packets.push((es_id, frame));
    }
}

/// Byte/line stream abstraction replacing `stream_t` (`vlc_stream_Peek` / `vlc_stream_ReadLine`).
pub trait ByteLineStream {
    /// Peeks up to `len` bytes without advancing the read cursor.
    fn peek(&mut self, len: usize) -> &[u8];
    /// Reads the next text line (stripped of trailing `\r\n` or `\n`), or `None` at EOF.
    fn read_line(&mut self) -> Option<String>;
}

/// In-memory byte slice implementation of `ByteLineStream`.
#[derive(Debug, Clone)]
pub struct SliceStream<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> SliceStream<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }
}

impl ByteLineStream for SliceStream<'_> {
    fn peek(&mut self, len: usize) -> &[u8] {
        let end = self.pos.saturating_add(len).min(self.data.len());
        &self.data[self.pos..end]
    }

    fn read_line(&mut self) -> Option<String> {
        if self.pos >= self.data.len() {
            return None;
        }
        let rest = &self.data[self.pos..];
        let (line_bytes, consumed) = match rest.iter().position(|&b| b == b'\n') {
            Some(idx) => {
                let end = if idx > 0 && rest[idx - 1] == b'\r' {
                    idx - 1
                } else {
                    idx
                };
                (&rest[..end], idx + 1)
            }
            None => {
                let end = if rest.ends_with(b"\r") {
                    rest.len() - 1
                } else {
                    rest.len()
                };
                (&rest[..end], rest.len())
            }
        };
        self.pos += consumed;
        Some(String::from_utf8_lossy(line_bytes).into_owned())
    }
}

/// Demuxer control query (`DEMUX_*`).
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
    GetAttachments,
    GetTitleInfo,
    HasUnsupportedMeta,
    CanRecord,
}

/// Demuxer control query response.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlValue {
    Bool(bool),
    Tick(VlcTick),
    Position(f64),
    Ack,
}

/// Compares two cues for sorting (`cue_Compare`).
///
/// Orders by `start` ascending, then by `stop` descending (longest duration first).
pub fn cue_compare(a: &WebVttCue, b: &WebVttCue) -> Ordering {
    match a.start.cmp(&b.start) {
        Ordering::Equal => b.stop.cmp(&a.stop),
        ord => ord,
    }
}

/// Compares two index entries for sorting (`index_Compare`).
///
/// Orders by `time` ascending, with start entries (`active > 0`) before stop entries (`active == 0`).
pub fn index_compare(a: &IndexEntry, b: &IndexEntry) -> Ordering {
    match a.time.cmp(&b.time) {
        Ordering::Equal => b.active.cmp(&a.active),
        ord => ord,
    }
}

fn write_mp4_box(out: &mut Vec<u8>, tag: [u8; 4], payload: &[u8]) -> VlcResult<()> {
    let total = 8usize
        .checked_add(payload.len())
        .ok_or(VlcError::NoMem)?;
    let total_u32 = u32::try_from(total)
        .map_err(|_| VlcError::InvalidArg("WebVTT box exceeds 4 GiB".into()))?;
    out.extend_from_slice(&total_u32.to_be_bytes());
    out.extend_from_slice(&tag);
    out.extend_from_slice(payload);
    Ok(())
}

/// Encodes a single `WebVttCue` into an ISO/IEC 14496-30 `vttc` or `vttx` box (`ConvertWEBVTT`).
///
/// Returns `None` if the cue has no text payload (`psz_text == NULL`).
pub fn convert_webvtt(cue: &WebVttCue, continued: bool) -> Option<VlcFrame> {
    let text = cue.text.as_deref()?;
    let payl_size = 8usize.checked_add(text.len())?;
    let iden_size = cue
        .id
        .as_deref()
        .and_then(|s| 8usize.checked_add(s.len()))
        .unwrap_or(0);
    let attr_size = cue
        .attrs
        .as_deref()
        .and_then(|s| 8usize.checked_add(s.len()))
        .unwrap_or(0);
    let vttc_size = 8usize
        .checked_add(payl_size)?
        .checked_add(attr_size)?
        .checked_add(iden_size)?;
    let vttc_u32 = u32::try_from(vttc_size).ok()?;

    let mut data = Vec::with_capacity(vttc_size);
    let vttc_tag = if continued { *b"vttx" } else { *b"vttc" };
    data.extend_from_slice(&vttc_u32.to_be_bytes());
    data.extend_from_slice(&vttc_tag);

    if let Some(id) = cue.id.as_deref() {
        write_mp4_box(&mut data, *b"iden", id.as_bytes()).ok()?;
    }
    if let Some(attrs) = cue.attrs.as_deref() {
        write_mp4_box(&mut data, *b"sttg", attrs.as_bytes()).ok()?;
    }
    write_mp4_box(&mut data, *b"payl", text.as_bytes()).ok()?;

    Some(VlcFrame::new(data))
}

#[derive(Debug, Clone)]
struct MemstreamWrap {
    buf: Vec<u8>,
    opened: bool,
}

impl Default for MemstreamWrap {
    fn default() -> Self {
        Self {
            buf: Vec::new(),
            opened: true,
        }
    }
}

impl MemstreamWrap {
    fn append(&mut self, line: &str) {
        if self.opened {
            self.buf.extend_from_slice(line.as_bytes());
            self.buf.push(b'\n');
        }
    }

    fn grab(&mut self) -> Vec<u8> {
        if self.opened {
            self.opened = false;
            std::mem::take(&mut self.buf)
        } else {
            Vec::new()
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum ParserSection {
    Undefined,
    Style,
    Region,
    Note,
    Cues,
}

/// Parses a WebVTT timestamp (`MM:SS.mmm` or `HH:MM:SS.mmm`) into `VlcTick` (`webvtt_scan_time`).
pub fn webvtt_scan_time(input: &str) -> Option<VlcTick> {
    let bytes = input.as_bytes();
    let (h, m, s, ms) = parse_hms_ms(bytes)?;
    let secs = (h as i64)
        .checked_mul(3600)?
        .checked_add((m as i64) * 60)?
        .checked_add(s as i64)?;
    Some(vlc_tick_from_sec(secs) + vlc_tick_from_ms(ms as i64))
}

fn parse_uint_prefix(bytes: &[u8], max_digits: Option<usize>) -> Option<(i32, usize)> {
    let mut val: i32 = 0;
    let mut count = 0usize;
    let limit = max_digits.unwrap_or(bytes.len());
    while count < bytes.len() && count < limit && bytes[count].is_ascii_digit() {
        val = val.checked_mul(10)?.checked_add((bytes[count] - b'0') as i32)?;
        count += 1;
    }
    if count == 0 {
        None
    } else {
        Some((val, count))
    }
}

fn parse_hms_ms(bytes: &[u8]) -> Option<(i32, i32, i32, i32)> {
    // Try MM:SS.mmm (2-digit first field) or HH:MM:SS.mmm (arbitrary-digit hours).
    let (first, idx1) = parse_uint_prefix(bytes, None)?;
    if bytes.get(idx1).copied() != Some(b':') {
        return None;
    }
    let after_c1 = &bytes[idx1 + 1..];
    let (second, idx2) = parse_uint_prefix(after_c1, Some(2))?;
    match after_c1.get(idx2).copied() {
        Some(b'.') if idx1 <= 2 => {
            let after_dot = &after_c1[idx2 + 1..];
            let (ms, _) = parse_uint_prefix(after_dot, Some(3))?;
            Some((0, first, second, ms))
        }
        Some(b':') => {
            let after_c2 = &after_c1[idx2 + 1..];
            let (third, idx3) = parse_uint_prefix(after_c2, Some(2))?;
            if after_c2.get(idx3).copied() != Some(b'.') {
                return None;
            }
            let after_dot = &after_c2[idx3 + 1..];
            let (ms, _) = parse_uint_prefix(after_dot, Some(3))?;
            Some((first, second, third, ms))
        }
        _ => None,
    }
}

fn keyword_match(line: &str, keyword: &str) -> bool {
    if let Some(rest) = line.strip_prefix(keyword) {
        rest.is_empty() || rest.as_bytes()[0].is_ascii_whitespace()
    } else {
        false
    }
}

/// Callback receiver for `WebVttTextParser`.
trait ParserCallbacks {
    fn get_cue(&mut self) -> Option<WebVttCue>;
    fn cue_done(&mut self, cue: WebVttCue);
    fn header(&mut self, kind: WebVttHeaderLine, is_new: bool, line: &str);
}

/// Line-by-line WebVTT text parser state machine (`webvtt_text_parser_t`).
#[derive(Debug, Clone)]
struct WebVttTextParser {
    section: ParserSection,
    reads: [Option<String>; 3],
    current_cue: Option<WebVttCue>,
}

impl WebVttTextParser {
    fn new() -> Self {
        Self {
            section: ParserSection::Undefined,
            reads: [None, None, None],
            current_cue: None,
        }
    }

    fn feed(&mut self, line: Option<String>, cb: &mut impl ParserCallbacks) {
        let Some(line) = line else {
            if let Some(cue) = self.current_cue.take() {
                cb.cue_done(cue);
            }
            return;
        };

        self.reads[0] = self.reads[1].take();
        self.reads[1] = self.reads[2].take();
        self.reads[2] = Some(line);

        let cur_line = self.reads[2].as_deref().unwrap_or("");

        if self.section == ParserSection::Undefined {
            if keyword_match(cur_line, "\u{FEFF}WEBVTT") || keyword_match(cur_line, "WEBVTT") {
                self.section = ParserSection::Undefined;
                if let Some(cue) = self.current_cue.take() {
                    cb.cue_done(cue);
                }
                return;
            } else if keyword_match(cur_line, "STYLE") {
                self.section = ParserSection::Style;
                cb.header(WebVttHeaderLine::Style, true, cur_line);
                return;
            } else if keyword_match(cur_line, "REGION") {
                self.section = ParserSection::Region;
                cb.header(WebVttHeaderLine::Region, true, cur_line);
                return;
            } else if keyword_match(cur_line, "NOTE") {
                self.section = ParserSection::Note;
                return;
            } else if !cur_line.is_empty() {
                self.section = ParserSection::Cues;
            }
        }

        match self.section {
            ParserSection::Cues => {
                if let Some(mut cue) = self.current_cue.take() {
                    if cur_line.is_empty() {
                        cb.cue_done(cue);
                    } else {
                        if let Some(text) = cue.text.as_mut() {
                            text.push('\n');
                            text.push_str(cur_line);
                        } else {
                            cue.text = Some(cur_line.to_string());
                        }
                        self.current_cue = Some(cue);
                        return;
                    }
                }

                let Some(timing_line) = self.reads[1].as_deref() else {
                    return;
                };
                if let Some(split_pos) = timing_line.find(" --> ") {
                    let stop_part = &timing_line[split_pos + 5..];
                    if let (Some(start), Some(stop)) =
                        (webvtt_scan_time(timing_line), webvtt_scan_time(stop_part))
                    {
                        if start <= stop {
                            let attrs = stop_part
                                .get(5..)
                                .and_then(|s| s.find(' ').map(|i| s[i..].to_string()));
                            if let Some(mut cue) = cb.get_cue() {
                                cue.attrs = attrs;
                                cue.id = self.reads[0].take();
                                cue.text = self.reads[2].take();
                                cue.start = start;
                                cue.stop = stop;
                                self.current_cue = Some(cue);
                            }
                        }
                    }
                }
            }
            ParserSection::Style => {
                cb.header(WebVttHeaderLine::Style, false, cur_line);
                if cur_line.is_empty() {
                    self.section = ParserSection::Undefined;
                }
            }
            ParserSection::Region => {
                cb.header(WebVttHeaderLine::Region, false, cur_line);
                if cur_line.is_empty() {
                    self.section = ParserSection::Undefined;
                }
            }
            ParserSection::Note => {
                if cur_line.is_empty() {
                    self.section = ParserSection::Undefined;
                }
            }
            ParserSection::Undefined => {}
        }
    }
}

/// Core state shared by seekable and streaming WebVTT demuxers (`demux_sys_t`).
#[derive(Debug, Default)]
pub struct WebVttDemuxSys {
    pub es_id: Option<usize>,
    pub slave: bool,
    pub first_time: bool,
    pub next_block_flags: u32,
    pub next_demux_time: VlcTick,
    pub length: VlcTick,
    pub regions_headers: Vec<u8>,
    pub styles_headers: Vec<u8>,
    pub cues: Vec<WebVttCue>,
    pub index: Vec<IndexEntry>,
    pub index_current: usize,
}

impl WebVttDemuxSys {
    /// Finds the first index entry at or after `time` (`getIndexByTime`).
    pub fn get_index_by_time(&self, time: VlcTick) -> usize {
        for (i, entry) in self.index.iter().enumerate() {
            if entry.time >= time {
                return i;
            }
        }
        0
    }

    /// Sorts `index` and computes active overlap counts (`BuildIndex`).
    pub fn build_index(&mut self) {
        if self.index.is_empty() {
            return;
        }
        self.index.sort_by(index_compare);

        let mut overlaps: u32 = 0;
        for entry in &mut self.index {
            if entry.active != 0 {
                overlaps = overlaps.saturating_add(1);
                entry.active = overlaps;
            } else {
                overlaps = overlaps.saturating_sub(1);
                entry.active = overlaps;
            }
        }
    }

    /// Gathers all cues active at `start` into a single `VlcFrame` (`demux_From`).
    pub fn demux_from(&self, start: VlcTick) -> Option<VlcFrame> {
        let mut combined = Vec::new();
        let continued = self.index_current > 0;
        for cue in &self.cues {
            if cue.start > start {
                break;
            } else if cue.start <= start && cue.stop > start {
                if let Some(frame) = convert_webvtt(cue, continued) {
                    combined.extend_from_slice(&frame.data);
                }
            }
        }
        if combined.is_empty() {
            None
        } else {
            Some(VlcFrame::new(combined))
        }
    }

    /// Builds codec extradata containing `WEBVTT\n\n` plus region and style headers (`MakeExtradata`).
    pub fn make_extradata(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(
            8 + self.regions_headers.len() + self.styles_headers.len(),
        );
        out.extend_from_slice(b"WEBVTT\n\n");
        out.extend_from_slice(&self.regions_headers);
        out.extend_from_slice(&self.styles_headers);
        out
    }
}

struct SeekableCallbackCtx<'a> {
    sys: &'a mut WebVttDemuxSys,
    regions: MemstreamWrap,
    styles: MemstreamWrap,
    ordered: bool,
}

impl ParserCallbacks for SeekableCallbackCtx<'_> {
    fn get_cue(&mut self) -> Option<WebVttCue> {
        if self.sys.cues.capacity() == 0 {
            self.sys.cues.reserve(WEBVTT_PREALLOC);
        }
        Some(WebVttCue::default())
    }

    fn cue_done(&mut self, mut cue: WebVttCue) {
        if cue.text.is_none() {
            cue.clean();
            cue.init();
            return;
        }
        if cue.stop > self.sys.length {
            self.sys.length = cue.stop;
        }
        if let Some(prev) = self.sys.cues.last() {
            if prev.start > cue.start {
                self.ordered = false;
            }
        }
        self.sys.index.push(IndexEntry {
            time: cue.start,
            active: 1,
        });
        self.sys.index.push(IndexEntry {
            time: cue.stop,
            active: 0,
        });
        self.sys.cues.push(cue);
    }

    fn header(&mut self, kind: WebVttHeaderLine, _is_new: bool, line: &str) {
        match kind {
            WebVttHeaderLine::Style => self.styles.append(line),
            WebVttHeaderLine::Region => self.regions.append(line),
        }
    }
}

struct StreamCallbackCtx<'a, O: EsOut> {
    sys: &'a mut WebVttDemuxSys,
    out: &'a mut O,
}

impl<O: EsOut> ParserCallbacks for StreamCallbackCtx<'_, O> {
    fn get_cue(&mut self) -> Option<WebVttCue> {
        Some(WebVttCue::default())
    }

    fn cue_done(&mut self, mut cue: WebVttCue) {
        if cue.text.is_some() {
            if let Some(mut frame) = convert_webvtt(&cue, true) {
                if self.sys.first_time {
                    self.out.set_pcr(cue.start + VLC_TICK_0);
                    self.sys.first_time = false;
                }
                self.sys.next_demux_time = cue.start;
                frame.pts = VLC_TICK_0 + cue.start;
                frame.dts = frame.pts;
                if cue.stop >= 0 && cue.stop >= cue.start {
                    frame.length = cue.stop - cue.start;
                }
                if let Some(es_id) = self.sys.es_id {
                    self.out.send(es_id, frame);
                }
                self.out.set_pcr(cue.start + VLC_TICK_0);
            }
        }
        cue.clean();
    }

    fn header(&mut self, _kind: WebVttHeaderLine, _is_new: bool, _line: &str) {}
}

/// Probes whether the stream begins with a valid WebVTT header (`ProbeWEBVTT`).
pub fn probe_webvtt(stream: &mut impl ByteLineStream, force: bool) -> VlcResult<()> {
    let peek = stream.peek(16);
    if peek.len() < 16 {
        return Err(VlcError::Generic("WebVTT probe peek < 16 bytes".into()));
    }
    let slice = if peek.starts_with(b"\xEF\xBB\xBF") {
        &peek[3..]
    } else {
        peek
    };

    let valid_magic = slice.starts_with(b"WEBVTT")
        && slice.len() > 6
        && (slice[6] == b'\n'
            || slice[6] == b' '
            || slice[6] == b'\t'
            || (slice[6] == b'\r' && slice.get(7).copied() == Some(b'\n')));

    if !valid_magic && !force {
        return Err(VlcError::Generic("subtitle demux discarded".into()));
    }
    Ok(())
}

/// Reads and indexes an entire WebVTT stream (`ReadWEBVTT`).
pub fn read_webvtt(sys: &mut WebVttDemuxSys, stream: &mut impl ByteLineStream) {
    let mut parser = WebVttTextParser::new();
    let mut ctx = SeekableCallbackCtx {
        sys,
        regions: MemstreamWrap::default(),
        styles: MemstreamWrap::default(),
        ordered: true,
    };

    while let Some(line) = stream.read_line() {
        parser.feed(Some(line), &mut ctx);
    }
    parser.feed(None, &mut ctx);

    let ordered = ctx.ordered;
    let regions_headers = ctx.regions.grab();
    let styles_headers = ctx.styles.grab();

    if !ordered {
        sys.cues.sort_by(cue_compare);
    }
    sys.build_index();
    sys.regions_headers = regions_headers;
    sys.styles_headers = styles_headers;
}

/// Seekable WebVTT demuxer (`webvtt_OpenDemux`, `Demux`, `Control`, `webvtt_CloseDemux`).
#[derive(Debug)]
pub struct WebVttDemuxer {
    pub sys: WebVttDemuxSys,
}

impl WebVttDemuxer {
    /// Opens and indexes a seekable WebVTT stream (`webvtt_OpenDemux`).
    pub fn open(
        stream: &mut impl ByteLineStream,
        out: &mut impl EsOut,
        force: bool,
    ) -> VlcResult<Self> {
        probe_webvtt(stream, force)?;

        let mut sys = WebVttDemuxSys::default();
        read_webvtt(&mut sys, stream);

        let mut fmt = EsFormat::new(EsCategory::Spu, VLC_CODEC_WEBVTT);
        fmt.extra = sys.make_extradata();
        fmt.id = 0;

        let es_id = out
            .add_es(&fmt)
            .ok_or_else(|| VlcError::Generic("failed to add WebVTT ES".into()))?;
        sys.es_id = Some(es_id);

        Ok(Self { sys })
    }

    /// Demuxes subtitle cues up to `next_demux_time` (`Demux`).
    pub fn demux(&mut self, out: &mut impl EsOut) -> DemuxStatus {
        let barrier = self.sys.next_demux_time;

        while self.sys.index_current < self.sys.index.len()
            && self.sys.index[self.sys.index_current].time <= barrier
        {
            let start_time = self.sys.index[self.sys.index_current].time;
            let mut end_time = start_time;

            loop {
                self.sys.index_current += 1;
                if self.sys.index_current >= self.sys.index.len() {
                    break;
                }
                if self.sys.index[self.sys.index_current].time != start_time {
                    end_time = self.sys.index[self.sys.index_current].time;
                    break;
                }
            }

            if let Some(mut frame) = self.sys.demux_from(start_time) {
                frame.length = end_time - start_time;
                frame.pts = VLC_TICK_0 + start_time;
                frame.dts = frame.pts;

                if self.sys.next_block_flags != 0 {
                    frame.flags = self.sys.next_block_flags;
                    self.sys.next_block_flags = 0;
                }

                if !self.sys.slave && self.sys.first_time {
                    out.set_pcr(frame.dts);
                    self.sys.first_time = false;
                }

                if let Some(es_id) = self.sys.es_id {
                    out.send(es_id, frame);
                }
            }

            if self.sys.index_current < self.sys.index.len()
                && self.sys.index[self.sys.index_current].active > 1
            {
                self.sys.next_block_flags |= BLOCK_FLAG_DISCONTINUITY;
            }
        }

        if !self.sys.slave {
            out.set_pcr(VLC_TICK_0 + barrier);
            self.sys.next_demux_time += vlc_tick_from_sec(1);
        }

        if self.sys.index_current >= self.sys.index.len() {
            DemuxStatus::Eof
        } else {
            DemuxStatus::Success
        }
    }

    /// Handles demuxer control queries (`Control`).
    pub fn control(&mut self, query: DemuxQuery) -> VlcResult<DemuxControlValue> {
        match query {
            DemuxQuery::CanSeek => Ok(DemuxControlValue::Bool(true)),
            DemuxQuery::GetLength => Ok(DemuxControlValue::Tick(self.sys.length)),
            DemuxQuery::GetTime => Ok(DemuxControlValue::Tick(self.sys.next_demux_time)),
            DemuxQuery::SetTime(time) => {
                if !self.sys.cues.is_empty() && !self.sys.index.is_empty() {
                    self.sys.index_current = self.sys.get_index_by_time(time);
                    self.sys.first_time = true;
                    self.sys.next_demux_time = self.sys.index[self.sys.index_current].time;
                    self.sys.next_block_flags |= BLOCK_FLAG_DISCONTINUITY;
                    Ok(DemuxControlValue::Ack)
                } else {
                    Err(VlcError::Generic("no cues loaded".into()))
                }
            }
            DemuxQuery::GetPosition => {
                let pos = if self.sys.index_current >= self.sys.index.len() {
                    1.0
                } else if !self.sys.index.is_empty() {
                    (self.sys.next_demux_time as f64)
                        / ((self.sys.length + vlc_tick_from_ms(500)) as f64)
                } else {
                    0.0
                };
                Ok(DemuxControlValue::Position(pos))
            }
            DemuxQuery::SetPosition(pos) => {
                if !self.sys.cues.is_empty() && !self.sys.index.is_empty() {
                    let target = ((self.sys.length as f64) * pos) as VlcTick;
                    self.sys.index_current = self.sys.get_index_by_time(target);
                    self.sys.first_time = true;
                    self.sys.next_demux_time = self.sys.index[self.sys.index_current].time;
                    self.sys.next_block_flags |= BLOCK_FLAG_DISCONTINUITY;
                    Ok(DemuxControlValue::Ack)
                } else {
                    Err(VlcError::Generic("no cues loaded".into()))
                }
            }
            DemuxQuery::SetNextDemuxTime(time) => {
                self.sys.slave = true;
                self.sys.next_demux_time = time - VLC_TICK_0;
                Ok(DemuxControlValue::Ack)
            }
            DemuxQuery::CanPause | DemuxQuery::CanControlPace => {
                Ok(DemuxControlValue::Bool(true))
            }
            DemuxQuery::SetPauseState(_) => Ok(DemuxControlValue::Ack),
            DemuxQuery::GetPtsDelay
            | DemuxQuery::GetFps
            | DemuxQuery::GetMeta
            | DemuxQuery::GetAttachments
            | DemuxQuery::GetTitleInfo
            | DemuxQuery::HasUnsupportedMeta
            | DemuxQuery::CanRecord => Err(VlcError::Unsupported("unsupported demux query".into())),
        }
    }

    /// Releases resources held by the demuxer (`webvtt_CloseDemux`).
    pub fn close(mut self) {
        for cue in &mut self.sys.cues {
            cue.clean();
        }
        self.sys.cues.clear();
        self.sys.index.clear();
        self.sys.regions_headers.clear();
        self.sys.styles_headers.clear();
    }
}

/// Streaming WebVTT demuxer (`webvtt_OpenDemuxStream`, `DemuxStream`, `ControlStream`).
#[derive(Debug)]
pub struct WebVttStreamDemuxer {
    pub sys: WebVttDemuxSys,
    parser: WebVttTextParser,
}

impl WebVttStreamDemuxer {
    /// Opens a live/unseekable WebVTT stream (`webvtt_OpenDemuxStream`).
    pub fn open(
        stream: &mut impl ByteLineStream,
        out: &mut impl EsOut,
        force: bool,
    ) -> VlcResult<Self> {
        probe_webvtt(stream, force)?;

        let mut sys = WebVttDemuxSys::default();
        let fmt = EsFormat::new(EsCategory::Spu, VLC_CODEC_WEBVTT);
        let es_id = out
            .add_es(&fmt)
            .ok_or_else(|| VlcError::Generic("failed to add WebVTT stream ES".into()))?;
        sys.es_id = Some(es_id);

        Ok(Self {
            sys,
            parser: WebVttTextParser::new(),
        })
    }

    /// Reads and feeds a single line from the stream (`DemuxStream`).
    pub fn demux(&mut self, stream: &mut impl ByteLineStream, out: &mut impl EsOut) -> DemuxStatus {
        let line = stream.read_line();
        let is_eof = line.is_none();
        let mut ctx = StreamCallbackCtx {
            sys: &mut self.sys,
            out,
        };
        self.parser.feed(line, &mut ctx);
        if is_eof {
            DemuxStatus::Eof
        } else {
            DemuxStatus::Success
        }
    }

    /// Handles control queries on a streaming demuxer (`ControlStream`).
    pub fn control(&self, query: DemuxQuery) -> VlcResult<DemuxControlValue> {
        match query {
            DemuxQuery::GetTime if self.sys.next_demux_time != VLC_TICK_INVALID => {
                Ok(DemuxControlValue::Tick(self.sys.next_demux_time))
            }
            _ => Err(VlcError::Generic("unsupported stream control query".into())),
        }
    }

    /// Flushes any pending cue and releases resources (`webvtt_CloseDemux`).
    pub fn close(mut self, out: &mut impl EsOut) {
        let mut ctx = StreamCallbackCtx {
            sys: &mut self.sys,
            out,
        };
        self.parser.feed(None, &mut ctx);
        self.sys.cues.clear();
        self.sys.index.clear();
        self.sys.regions_headers.clear();
        self.sys.styles_headers.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_u32_be(slice: &[u8]) -> u32 {
        u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]])
    }

    #[test]
    fn probe_accepts_bom_and_rejects_invalid() {
        let mut valid_bom = SliceStream::new(b"\xEF\xBB\xBFWEBVTT\n\n00:00.000 --> 00:01.000\nhi\n");
        assert!(probe_webvtt(&mut valid_bom, false).is_ok());

        let mut invalid = SliceStream::new(b"NOTVTT\n\n00:00.000 --> 00:01.000\nhi\n");
        assert!(probe_webvtt(&mut invalid, false).is_err());
        assert!(probe_webvtt(&mut invalid, true).is_ok());

        let mut too_short = SliceStream::new(b"WEBVTT\n");
        assert!(probe_webvtt(&mut too_short, true).is_err());
    }

    #[test]
    fn convert_webvtt_encodes_vttc_and_vttx_boxes() {
        let cue = WebVttCue {
            start: vlc_tick_from_sec(1),
            stop: vlc_tick_from_sec(3),
            id: Some("c1".into()),
            text: Some("Hello".into()),
            attrs: Some("align:middle".into()),
        };

        let frame = convert_webvtt(&cue, false).expect("cue has text");
        let b = &frame.data;
        assert_eq!(read_u32_be(&b[0..4]) as usize, b.len());
        assert_eq!(&b[4..8], b"vttc");

        // Sub-boxes: iden (8+2), sttg (8+12), payl (8+5)
        assert_eq!(read_u32_be(&b[8..12]), 10);
        assert_eq!(&b[12..16], b"iden");
        assert_eq!(&b[16..18], b"c1");

        assert_eq!(read_u32_be(&b[18..22]), 20);
        assert_eq!(&b[22..26], b"sttg");
        assert_eq!(&b[26..38], b"align:middle");

        assert_eq!(read_u32_be(&b[38..42]), 13);
        assert_eq!(&b[42..46], b"payl");
        assert_eq!(&b[46..51], b"Hello");

        let cont = convert_webvtt(&cue, true).expect("continued cue");
        assert_eq!(&cont.data[4..8], b"vttx");
    }

    #[test]
    fn seekable_demux_handles_overlaps_extradata_and_seek() {
        let vtt = concat!(
            "WEBVTT\n\n",
            "STYLE\n::cue { color: white; }\n\n",
            "REGION\nid:r1\n\n",
            "1\n00:00.500 --> 00:02.000 align:start\nFirst\n\n",
            "2\n00:01.000 --> 00:03.000\nSecond\n"
        );
        let mut stream = SliceStream::new(vtt.as_bytes());
        let mut out = RecordingEsOut::default();

        let mut demuxer = WebVttDemuxer::open(&mut stream, &mut out, false).expect("open");
        assert_eq!(out.streams.len(), 1);
        assert_eq!(out.streams[0].codec, VLC_CODEC_WEBVTT);
        let extra_str = String::from_utf8_lossy(&out.streams[0].extra);
        assert!(extra_str.starts_with("WEBVTT\n\n"));
        assert!(extra_str.contains("REGION\nid:r1\n"));
        assert!(extra_str.contains("STYLE\n::cue { color: white; }\n"));

        assert_eq!(demuxer.sys.length, vlc_tick_from_sec(3));
        assert_eq!(demuxer.sys.cues.len(), 2);

        // First demux call: barrier = 0s, advances next_demux_time to 1s.
        assert_eq!(demuxer.demux(&mut out), DemuxStatus::Success);
        assert_eq!(out.packets.len(), 0);

        // Second demux call: barrier = 1s -> emits [0.5s..1.0s) and [1.0s..2.0s) (2 overlapping cues).
        assert_eq!(demuxer.demux(&mut out), DemuxStatus::Success);
        assert_eq!(out.packets.len(), 2);
        assert_eq!(out.packets[0].1.pts, VLC_TICK_0 + vlc_tick_from_ms(500));
        assert_eq!(out.packets[0].1.length, vlc_tick_from_ms(500));
        assert_eq!(out.packets[1].1.pts, VLC_TICK_0 + vlc_tick_from_sec(1));
        assert_eq!(out.packets[1].1.length, vlc_tick_from_sec(1));
        assert_ne!(out.packets[1].1.flags & BLOCK_FLAG_DISCONTINUITY, 0);

        // Seek back to 1s and verify discontinuity flag + updated time.
        assert!(demuxer.control(DemuxQuery::SetTime(vlc_tick_from_sec(1))).is_ok());
        assert_ne!(demuxer.sys.next_block_flags & BLOCK_FLAG_DISCONTINUITY, 0);
        assert_eq!(
            demuxer.control(DemuxQuery::GetTime).unwrap(),
            DemuxControlValue::Tick(vlc_tick_from_sec(1))
        );
        demuxer.close();
    }

    #[test]
    fn stream_demux_emits_cues_incrementally() {
        let vtt = "WEBVTT\n\n00:01.000 --> 00:02.500\nLive line\n";
        let mut stream = SliceStream::new(vtt.as_bytes());
        let mut out = RecordingEsOut::default();

        let mut demuxer = WebVttStreamDemuxer::open(&mut stream, &mut out, false).expect("open");
        assert!(demuxer.control(DemuxQuery::GetTime).is_err());

        while demuxer.demux(&mut stream, &mut out) == DemuxStatus::Success {}

        assert_eq!(out.packets.len(), 1);
        let (_, pkt) = &out.packets[0];
        assert_eq!(&pkt.data[4..8], b"vttx");
        assert_eq!(pkt.pts, VLC_TICK_0 + vlc_tick_from_sec(1));
        assert_eq!(pkt.length, vlc_tick_from_ms(1500));
        assert_eq!(
            demuxer.control(DemuxQuery::GetTime).unwrap(),
            DemuxControlValue::Tick(vlc_tick_from_sec(1))
        );

        demuxer.close(&mut out);
    }
}
