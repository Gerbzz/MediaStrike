//! Pure-Rust port of `videolan/vlc` `modules/demux/subtitle.c`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/subtitle.c` (~2765 LOC)
//! - Copyright (C) 1999-2007 VLC authors and VideoLAN, (C) 2023 Videolabs
//! - Authors: Laurent Aimar, Derk-Jan Hartman, Jean-Baptiste Kempf, Alexandre Janniaux
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Text subtitle file demuxer supporting MicroDVD, SubRip (SRT), SubViewer v1/v2,
//! SSA-1 / SSA-2/3/4 / ASS, VPlayer, SAMI, DVDSubtitle, MPL2, AQTitle, PhoenixSub (PJS),
//! MPSub, JacoSub (JSS), PowerDivX (PSB), RealText, DKS, SBV, and Scenarist Closed
//! Caption (SCC -> CEA-608).

use crate::prelude::*;

/// Module descriptor longtext for `sub-type`.
pub const SUB_TYPE_LONGTEXT: &str =
    "Force the subtitles format. Selecting \"auto\" means autodetection and should always work.";

/// Module descriptor longtext for `sub-description`.
pub const SUB_DESCRIPTION_LONGTEXT: &str = "Override the default track description.";

/// Supported `sub-type` configuration names from `ppsz_sub_type`.
pub const SUB_TYPE_NAMES: &[&str] = &[
    "auto",
    "microdvd",
    "subrip",
    "subviewer",
    "ssa1",
    "ssa2-4",
    "ass",
    "vplayer",
    "sami",
    "dvdsubtitle",
    "mpl2",
    "aqt",
    "pjs",
    "mpsub",
    "jacosub",
    "psb",
    "realtext",
    "dks",
    "subviewer1",
    "sbv",
];

/// FourCC for SSA/ASS subtitles (`VLC_CODEC_SSA`).
pub const VLC_CODEC_SSA: VlcFourcc = VlcFourcc::from_bytes(*b"ssa ");
/// FourCC for CEA-608 closed captions (`VLC_CODEC_CEA608`).
pub const VLC_CODEC_CEA608: VlcFourcc = VlcFourcc::from_bytes(*b"c608");
/// FourCC for plain text subtitles (`VLC_CODEC_SUBT`).
pub const VLC_CODEC_SUBT: VlcFourcc = VlcFourcc::from_bytes(*b"subt");

/// Minimum tick sentinel (`VLC_TICK_MIN`), used by RealText timing parsing.
pub const VLC_TICK_MIN: VlcTick = i64::MIN;

/// Demuxer step result mirroring `VLC_DEMUXER_SUCCESS` / `VLC_DEMUXER_EOF`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    Success = 1,
    Eof = 0,
}

/// Subtitle container / format type (`enum subtitle_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum SubtitleType {
    Unknown = -1,
    MicroDvd = 0,
    SubRip = 1,
    Ssa1 = 2,
    Ssa2_4 = 3,
    Ass = 4,
    VPlayer = 5,
    Sami = 6,
    SubViewer = 7,
    DvdSubtitle = 8,
    Mpl2 = 9,
    Aqt = 10,
    Pjs = 11,
    MpSub = 12,
    JacoSub = 13,
    Psb = 14,
    Rt = 15,
    Dks = 16,
    SubView1 = 17,
    Sbv = 18,
    Scc = 19,
}

/// Byte-order-mark classification detected at stream start.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum BomKind {
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    NoBom,
}

impl BomKind {
    /// Human-readable encoding name matching `psz_bom` in `Open`.
    pub const fn charset_name(self) -> Option<&'static str> {
        match self {
            Self::Utf8Bom => Some("UTF-8"),
            Self::Utf16Le => Some("UTF-16LE"),
            Self::Utf16Be => Some("UTF-16BE"),
            Self::NoBom => None,
        }
    }
}

/// Line buffer (`text_t`) holding all lines of a subtitle file.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct TextLines {
    pub lines: Vec<String>,
    pub cursor: usize,
}

impl TextLines {
    /// Creates an empty `TextLines`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Loads lines from a decoded UTF-8 string, stripping `\r` and `\n` line terminators
    /// just like `vlc_stream_ReadLine`.
    pub fn from_str(text: &str) -> VlcResult<Self> {
        let mut lines = Vec::new();
        let bytes = text.as_bytes();
        let mut start = 0usize;
        let mut i = 0usize;
        while i < bytes.len() {
            if bytes[i] == b'\n' {
                let mut end = i;
                if end > start && bytes[end - 1] == b'\r' {
                    end -= 1;
                }
                lines.push(text[start..end].to_string());
                start = i + 1;
            } else if bytes[i] == b'\r' {
                let end = i;
                lines.push(text[start..end].to_string());
                if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                    i += 1;
                }
                start = i + 1;
            }
            i += 1;
        }
        if start < bytes.len() {
            lines.push(text[start..].to_string());
        }
        if lines.is_empty() {
            return Err(VlcError::Generic("empty subtitle text".to_string()));
        }
        Ok(Self { lines, cursor: 0 })
    }

    /// Loads lines from raw stream bytes, handling optional BOM and UTF-16LE/BE decoding.
    pub fn load(data: &[u8]) -> VlcResult<Self> {
        let (bom, decoded) = decode_stream_bytes(data)?;
        let _ = bom;
        Self::from_str(&decoded)
    }

    /// Clears all stored lines (`TextUnload`).
    pub fn unload(&mut self) {
        self.lines.clear();
        self.cursor = 0;
    }

    /// Returns the next line and advances the cursor (`TextGetLine`).
    pub fn get_line(&mut self) -> Option<&str> {
        if self.cursor >= self.lines.len() {
            return None;
        }
        let line = self.lines[self.cursor].as_str();
        self.cursor += 1;
        Some(line)
    }

    /// Moves the cursor back by one line (`TextPreviousLine`).
    pub fn previous_line(&mut self) {
        if self.cursor > 0 {
            self.cursor -= 1;
        }
    }

    /// Peeks the current unread line without advancing.
    pub fn peek_line(&self) -> Option<&str> {
        self.lines.get(self.cursor).map(String::as_str)
    }

    /// Returns `true` when all lines have been consumed.
    pub fn at_end(&self) -> bool {
        self.cursor >= self.lines.len()
    }
}

/// A single parsed subtitle cue (`subtitle_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Subtitle {
    pub start: VlcTick,
    pub stop: VlcTick,
    pub text: Option<String>,
}

impl Default for Subtitle {
    fn default() -> Self {
        Self {
            start: VLC_TICK_INVALID,
            stop: VLC_TICK_INVALID,
            text: None,
        }
    }
}

/// JacoSub parser state (`subs_properties_t::jss`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct JssState {
    pub inited: bool,
    pub comment: i32,
    pub time_resolution: i32,
    pub time_shift: i32,
}

/// MPSub parser state (`subs_properties_t::mpsub`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MpSubState {
    pub inited: bool,
    pub total: f32,
    pub factor: i32,
}

/// SAMI parser state (`subs_properties_t::sami`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SamiState {
    pub start_remainder: Option<String>,
}

/// Shared properties and per-format parser state (`subs_properties_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct SubsProperties {
    pub sub_type: SubtitleType,
    pub microsec_per_frame: VlcTick,
    pub header: Option<String>,
    pub lang: Option<String>,
    pub jss: JssState,
    pub mpsub: MpSubState,
    pub sami: SamiState,
}

impl Default for SubsProperties {
    fn default() -> Self {
        Self {
            sub_type: SubtitleType::Unknown,
            microsec_per_frame: vlc_tick_from_ms(40),
            header: None,
            lang: None,
            jss: JssState::default(),
            mpsub: MpSubState::default(),
            sami: SamiState::default(),
        }
    }
}

/// Elementary stream descriptor produced by `Open`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubtitleEsFormat {
    pub id: i32,
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub language: Option<String>,
    pub description: Option<String>,
    pub extra: Option<Vec<u8>>,
    pub cc_reorder_depth: Option<i32>,
}

/// Options corresponding to VLC's demuxer variables and URL metadata.
#[derive(Debug, Clone, Default)]
pub struct SubtitleOpenOptions {
    pub force: bool,
    pub sub_type: Option<String>,
    pub sub_original_fps: f32,
    pub sub_description: Option<String>,
    pub url: Option<String>,
}

/// Demuxer control request (`DEMUX_*` queries handled by `Control`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControl {
    CanSeek,
    GetLength,
    GetTime,
    SetTime(VlcTick),
    GetPosition,
    SetPosition(f64),
    CanControlRate,
    SetRate(f32),
    SetNextDemuxTime(VlcTick),
}

/// Response from `SubtitleDemuxer::control`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlResult {
    Bool(bool),
    Tick(VlcTick),
    Position(f64),
    Ack,
}

/// Output produced by one `SubtitleDemuxer::demux` call.
#[derive(Debug, Clone, PartialEq)]
pub struct DemuxStepOutput {
    pub status: DemuxStatus,
    pub pcr_updates: Vec<VlcTick>,
    pub frames: Vec<VlcFrame>,
}

type ParseFn =
    fn(&mut f32, &mut SubsProperties, &mut TextLines, usize) -> VlcResult<Subtitle>;

/// Entry in `sub_read_subtitle_function` table.
#[derive(Copy, Clone)]
pub struct SubtitleFormatEntry {
    pub type_name: &'static str,
    pub sub_type: SubtitleType,
    pub name: &'static str,
    parse: ParseFn,
}

/// Format registry matching `sub_read_subtitle_function[]`.
pub const SUB_READ_SUBTITLE_FUNCTIONS: &[SubtitleFormatEntry] = &[
    SubtitleFormatEntry {
        type_name: "microdvd",
        sub_type: SubtitleType::MicroDvd,
        name: "MicroDVD",
        parse: parse_microdvd,
    },
    SubtitleFormatEntry {
        type_name: "subrip",
        sub_type: SubtitleType::SubRip,
        name: "SubRIP",
        parse: parse_subrip,
    },
    SubtitleFormatEntry {
        type_name: "subviewer",
        sub_type: SubtitleType::SubViewer,
        name: "SubViewer",
        parse: parse_subviewer,
    },
    SubtitleFormatEntry {
        type_name: "ssa1",
        sub_type: SubtitleType::Ssa1,
        name: "SSA-1",
        parse: parse_ssa,
    },
    SubtitleFormatEntry {
        type_name: "ssa2-4",
        sub_type: SubtitleType::Ssa2_4,
        name: "SSA-2/3/4",
        parse: parse_ssa,
    },
    SubtitleFormatEntry {
        type_name: "ass",
        sub_type: SubtitleType::Ass,
        name: "SSA/ASS",
        parse: parse_ssa,
    },
    SubtitleFormatEntry {
        type_name: "vplayer",
        sub_type: SubtitleType::VPlayer,
        name: "VPlayer",
        parse: parse_vplayer,
    },
    SubtitleFormatEntry {
        type_name: "sami",
        sub_type: SubtitleType::Sami,
        name: "SAMI",
        parse: parse_sami,
    },
    SubtitleFormatEntry {
        type_name: "dvdsubtitle",
        sub_type: SubtitleType::DvdSubtitle,
        name: "DVDSubtitle",
        parse: parse_dvdsubtitle,
    },
    SubtitleFormatEntry {
        type_name: "mpl2",
        sub_type: SubtitleType::Mpl2,
        name: "MPL2",
        parse: parse_mpl2,
    },
    SubtitleFormatEntry {
        type_name: "aqt",
        sub_type: SubtitleType::Aqt,
        name: "AQTitle",
        parse: parse_aqt,
    },
    SubtitleFormatEntry {
        type_name: "pjs",
        sub_type: SubtitleType::Pjs,
        name: "PhoenixSub",
        parse: parse_pjs,
    },
    SubtitleFormatEntry {
        type_name: "mpsub",
        sub_type: SubtitleType::MpSub,
        name: "MPSub",
        parse: parse_mpsub,
    },
    SubtitleFormatEntry {
        type_name: "jacosub",
        sub_type: SubtitleType::JacoSub,
        name: "JacoSub",
        parse: parse_jss,
    },
    SubtitleFormatEntry {
        type_name: "psb",
        sub_type: SubtitleType::Psb,
        name: "PowerDivx",
        parse: parse_psb,
    },
    SubtitleFormatEntry {
        type_name: "realtext",
        sub_type: SubtitleType::Rt,
        name: "RealText",
        parse: parse_realtext,
    },
    SubtitleFormatEntry {
        type_name: "dks",
        sub_type: SubtitleType::Dks,
        name: "DKS",
        parse: parse_dks,
    },
    SubtitleFormatEntry {
        type_name: "subviewer1",
        sub_type: SubtitleType::SubView1,
        name: "Subviewer 1",
        parse: parse_subviewer1,
    },
    SubtitleFormatEntry {
        type_name: "sbv",
        sub_type: SubtitleType::Sbv,
        name: "SBV",
        parse: parse_common_sbv,
    },
    SubtitleFormatEntry {
        type_name: "scc",
        sub_type: SubtitleType::Scc,
        name: "SCC",
        parse: parse_scc,
    },
];

/// Subtitle demuxer state (`demux_sys_t`).
#[derive(Debug, Clone)]
pub struct SubtitleDemuxer {
    pub slave: bool,
    pub first_time: bool,
    pub sorted: bool,
    pub rate: f64,
    pub next_demux_date: VlcTick,
    pub subtitles: Vec<Subtitle>,
    pub current: usize,
    pub length: VlcTick,
    pub props: SubsProperties,
    pub es_format: SubtitleEsFormat,
    pub original_fps: f32,
}

impl SubtitleDemuxer {
    /// Opens and parses a subtitle stream from raw bytes (`Open`).
    pub fn open(data: &[u8], opts: &SubtitleOpenOptions) -> VlcResult<Self> {
        if !opts.force {
            return Err(VlcError::Generic("subtitle demux discarded".to_string()));
        }
        if data.len() < 16 {
            return Err(VlcError::Generic("stream too short (< 16 bytes)".to_string()));
        }

        let mut props = SubsProperties::default();
        let mut original_fps = opts.sub_original_fps;
        if original_fps >= 1.0 {
            props.microsec_per_frame = (CLOCK_FREQ as f32 / original_fps).round() as VlcTick;
        }

        if let Some(ref st) = opts.sub_type {
            if !st.is_empty() {
                for entry in SUB_READ_SUBTITLE_FUNCTIONS {
                    if entry.type_name == st {
                        props.sub_type = entry.sub_type;
                        break;
                    }
                }
            }
        }

        let bom = detect_bom(data);
        let probe_limit = match bom {
            BomKind::Utf16Le | BomKind::Utf16Be => 4096 * 2,
            BomKind::Utf8Bom | BomKind::NoBom => 4096,
        };
        let probe_slice = &data[..data.len().min(probe_limit)];
        let (_, probe_text) = decode_stream_bytes(probe_slice)?;

        if props.sub_type == SubtitleType::Unknown {
            if let Ok(probe_lines) = TextLines::from_str(&probe_text) {
                props.sub_type = detect_subtitle_type(&probe_lines);
            }
        }

        if props.sub_type == SubtitleType::Unknown {
            return Err(VlcError::Generic(
                "failed to recognize subtitle type".to_string(),
            ));
        }

        let format_entry = SUB_READ_SUBTITLE_FUNCTIONS
            .iter()
            .find(|e| e.sub_type == props.sub_type)
            .ok_or_else(|| VlcError::Generic("unknown subtitle parser".to_string()))?;

        let mut txtlines = TextLines::load(data).unwrap_or_default();
        let mut subtitles = Vec::new();
        while let Ok(sub) = (format_entry.parse)(
            &mut original_fps,
            &mut props,
            &mut txtlines,
            subtitles.len(),
        ) {
            subtitles.push(sub);
        }
        txtlines.unload();

        let mut sorted = false;
        let codec = match props.sub_type {
            SubtitleType::Ssa1 | SubtitleType::Ssa2_4 | SubtitleType::Ass => {
                sort_subtitles(&mut subtitles);
                sorted = true;
                VLC_CODEC_SSA
            }
            SubtitleType::Scc => VLC_CODEC_CEA608,
            _ => VLC_CODEC_SUBT,
        };

        let length = subtitles.last().map(|s| s.stop).unwrap_or(0);

        let language = if let Some(lang) = props.lang.take() {
            Some(lang)
        } else if let Some(ref url) = opts.url {
            get_language_from_url(url)
        } else {
            None
        };

        let description = opts
            .sub_description
            .as_ref()
            .filter(|d| !d.is_empty())
            .cloned();

        let extra = props.header.as_ref().map(|h| {
            let mut v = h.as_bytes().to_vec();
            v.push(0);
            v
        });

        let cc_reorder_depth = if props.sub_type == SubtitleType::Scc {
            Some(-1)
        } else {
            None
        };

        let es_format = SubtitleEsFormat {
            id: 0,
            category: EsCategory::Spu,
            codec,
            language,
            description,
            extra,
            cc_reorder_depth,
        };

        Ok(Self {
            slave: false,
            first_time: true,
            sorted,
            rate: 1.0,
            next_demux_date: 0,
            subtitles,
            current: 0,
            length,
            props,
            es_format,
            original_fps,
        })
    }

    /// Sorts cues by `start` if not already sorted (`Fix`).
    pub fn fix(&mut self) {
        if self.sorted {
            return;
        }
        sort_subtitles(&mut self.subtitles);
        self.sorted = true;
    }

    /// Recomputes `current` after seek or rate change (`ResetCurrentIndex`).
    pub fn reset_current_index(&mut self) {
        for (i, sub) in self.subtitles.iter().enumerate() {
            if (sub.start as f64) * self.rate > (self.next_demux_date as f64) && i > 0 {
                break;
            }
            self.current = i;
        }
    }

    /// Emits due subtitle blocks up to `next_demux_date` (`Demux`).
    pub fn demux(&mut self) -> DemuxStepOutput {
        if !self.slave {
            self.fix();
        }

        let barrier = self.next_demux_date;
        let mut pcr_updates = Vec::new();
        let mut frames = Vec::new();

        while self.current < self.subtitles.len()
            && ((self.subtitles[self.current].start as f64) * self.rate) <= (barrier as f64)
        {
            let sub = &self.subtitles[self.current];

            if !self.slave && self.first_time {
                pcr_updates.push(VLC_TICK_0 + barrier);
                self.first_time = false;
            }

            if sub.start >= 0 {
                let block_opt = if self.props.sub_type == SubtitleType::Scc {
                    to_eia608_block(sub)
                } else {
                    to_text_block(sub)
                };
                if let Some(mut block) = block_opt {
                    let pts = VLC_TICK_0 + ((sub.start as f64) * self.rate) as VlcTick;
                    block.dts = pts;
                    block.pts = pts;
                    if sub.stop != VLC_TICK_INVALID && sub.stop >= sub.start {
                        block.length = (((sub.stop - sub.start) as f64) * self.rate) as VlcTick;
                    }
                    frames.push(block);
                }
            }

            self.current += 1;
        }

        if !self.slave {
            pcr_updates.push(VLC_TICK_0 + barrier);
            self.next_demux_date += vlc_tick_from_ms(125);
        }

        let status = if self.current >= self.subtitles.len() {
            DemuxStatus::Eof
        } else {
            DemuxStatus::Success
        };

        DemuxStepOutput {
            status,
            pcr_updates,
            frames,
        }
    }

    /// Handles demuxer control queries (`Control`).
    pub fn control(&mut self, query: DemuxControl) -> VlcResult<DemuxControlResult> {
        match query {
            DemuxControl::CanSeek => Ok(DemuxControlResult::Bool(true)),
            DemuxControl::GetLength => Ok(DemuxControlResult::Tick(self.length)),
            DemuxControl::GetTime => Ok(DemuxControlResult::Tick(self.next_demux_date)),
            DemuxControl::SetTime(t) => {
                self.first_time = true;
                self.next_demux_date = t;
                self.reset_current_index();
                Ok(DemuxControlResult::Ack)
            }
            DemuxControl::GetPosition => {
                let pos = if self.current >= self.subtitles.len() {
                    1.0
                } else if !self.subtitles.is_empty() && self.length != 0 {
                    (self.next_demux_date as f64) / (self.length as f64)
                } else {
                    0.0
                };
                Ok(DemuxControlResult::Position(pos))
            }
            DemuxControl::SetPosition(f) => {
                if !self.subtitles.is_empty() && self.length != 0 {
                    let tick = VLC_TICK_0 + (f * (self.length as f64)) as VlcTick;
                    self.control(DemuxControl::SetTime(tick))
                } else {
                    Err(VlcError::Generic(
                        "cannot set position on empty/zero-length subtitles".to_string(),
                    ))
                }
            }
            DemuxControl::CanControlRate => Ok(DemuxControlResult::Bool(true)),
            DemuxControl::SetRate(r) => {
                self.rate = r as f64;
                self.reset_current_index();
                Ok(DemuxControlResult::Ack)
            }
            DemuxControl::SetNextDemuxTime(t) => {
                self.slave = true;
                self.next_demux_date = t - VLC_TICK_0;
                Ok(DemuxControlResult::Ack)
            }
        }
    }
}

/// Converts hours/minutes/seconds into a `VlcTick` duration (`vlc_tick_from_HMS`).
pub const fn vlc_tick_from_hms(h: i32, m: i32, s: i32) -> VlcTick {
    vlc_tick_from_sec((h as i64) * 3600 + (m as i64) * 60 + (s as i64))
}

/// Converts a plain-text subtitle cue into a NUL-terminated `VlcFrame` (`ToTextBlock`).
pub fn to_text_block(sub: &Subtitle) -> Option<VlcFrame> {
    let text = sub.text.as_deref()?;
    if text.is_empty() {
        return None;
    }
    let mut data = Vec::with_capacity(text.len() + 1);
    data.extend_from_slice(text.as_bytes());
    data.push(0);
    Some(VlcFrame::new(data))
}

/// Converts an SCC hex-pair subtitle cue into CEA-608 3-byte packets (`ToEIA608Block`).
pub fn to_eia608_block(sub: &Subtitle) -> Option<VlcFrame> {
    let text = sub.text.as_deref()?;
    let len = text.len();
    if len < 4 {
        return None;
    }
    let max_bytes = (1 + len / 5) * 3;
    let mut data = Vec::with_capacity(max_bytes);

    for tok in text.split(' ').filter(|t| !t.is_empty()) {
        if max_bytes - data.len() < 3 {
            break;
        }
        let mut sc = Scanner::new(tok);
        let Some(a) = sc.parse_hex_u8_max2() else {
            break;
        };
        let Some(b) = sc.parse_hex_u8_max2() else {
            break;
        };
        data.push(0xFC);
        data.push(a);
        data.push(b);
    }

    Some(VlcFrame::new(data))
}

/// Detects Unicode BOM at the start of raw subtitle bytes.
pub fn detect_bom(data: &[u8]) -> BomKind {
    if data.starts_with(&[0xEF, 0xBB, 0xBF]) {
        BomKind::Utf8Bom
    } else if data.starts_with(&[0xFF, 0xFE]) {
        BomKind::Utf16Le
    } else if data.starts_with(&[0xFE, 0xFF]) {
        BomKind::Utf16Be
    } else {
        BomKind::NoBom
    }
}

/// Decodes raw subtitle bytes (UTF-8 with/without BOM, UTF-16LE/BE, or Latin-1 fallback).
pub fn decode_stream_bytes(data: &[u8]) -> VlcResult<(BomKind, String)> {
    let bom = detect_bom(data);
    match bom {
        BomKind::Utf8Bom => {
            let body = &data[3..];
            Ok((bom, decode_utf8_or_latin1(body)))
        }
        BomKind::NoBom => Ok((bom, decode_utf8_or_latin1(data))),
        BomKind::Utf16Le | BomKind::Utf16Be => {
            if data.len() <= 2 {
                return Ok((bom, String::new()));
            }
            let body = &data[2..];
            let units: Vec<u16> = body
                .chunks_exact(2)
                .map(|c| {
                    if bom == BomKind::Utf16Le {
                        u16::from_le_bytes([c[0], c[1]])
                    } else {
                        u16::from_be_bytes([c[0], c[1]])
                    }
                })
                .collect();
            let mut out = String::new();
            for ch in char::decode_utf16(units) {
                match ch {
                    Ok(c) => out.push(c),
                    Err(_) => out.push(char::REPLACEMENT_CHARACTER),
                }
            }
            Ok((bom, out))
        }
    }
}

fn decode_utf8_or_latin1(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    }
}

/// Probes up to 256 lines to identify the subtitle format (`Open` probe loop).
pub fn detect_subtitle_type(lines: &TextLines) -> SubtitleType {
    for s in lines.lines.iter().take(256) {
        if contains_ascii_ci(s, "<SAMI>") {
            return SubtitleType::Sami;
        }
        if is_microdvd_probe_line(s) {
            return SubtitleType::MicroDvd;
        }
        if is_subrip_probe_line(s) {
            return SubtitleType::SubRip;
        }
        if starts_with_ascii_ci(s, "!: This is a Sub Station Alpha v1") {
            return SubtitleType::Ssa1;
        }
        if starts_with_ascii_ci(s, "ScriptType: v4.00+") {
            return SubtitleType::Ass;
        }
        if starts_with_ascii_ci(s, "ScriptType: v4.00") {
            return SubtitleType::Ssa2_4;
        }
        if starts_with_ascii_ci(s, "Dialogue: Marked") {
            return SubtitleType::Ssa2_4;
        }
        if starts_with_ascii_ci(s, "Dialogue:") {
            return SubtitleType::Ass;
        }
        if contains_ascii_ci(s, "[INFORMATION]") {
            return SubtitleType::SubViewer;
        }
        if is_jacosub_probe_line(s) {
            return SubtitleType::JacoSub;
        }
        if is_sbv_probe_line(s) {
            return SubtitleType::Sbv;
        }
        if is_vplayer_probe_line(s) {
            return SubtitleType::VPlayer;
        }
        if is_dvdsubtitle_probe_line(s) {
            return SubtitleType::DvdSubtitle;
        }
        if is_dks_probe_line(s) {
            return SubtitleType::Dks;
        }
        if s.contains("*** START SCRIPT") {
            return SubtitleType::SubView1;
        }
        if is_mpl2_probe_line(s) {
            return SubtitleType::Mpl2;
        }
        if is_mpsub_probe_line(s) {
            return SubtitleType::MpSub;
        }
        if is_aqt_probe_line(s) {
            return SubtitleType::Aqt;
        }
        if is_pjs_probe_line(s) {
            return SubtitleType::Pjs;
        }
        if is_psb_probe_line(s) {
            return SubtitleType::Psb;
        }
        if contains_ascii_ci(s, "<time") {
            return SubtitleType::Rt;
        }
        if starts_with_ascii_ci(s, "WEBVTT") {
            return SubtitleType::Unknown;
        }
        if starts_with_ascii_ci(s, "Scenarist_SCC V1.0") {
            return SubtitleType::Scc;
        }
    }
    SubtitleType::Unknown
}

fn sort_subtitles(subtitles: &mut [Subtitle]) {
    subtitles.sort_by(|a, b| a.start.cmp(&b.start));
}

fn contains_ascii_ci(haystack: &str, needle: &str) -> bool {
    find_ascii_ci(haystack, needle).is_some()
}

fn find_ascii_ci(haystack: &str, needle: &str) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.len() > h.len() {
        return None;
    }
    h.windows(n.len())
        .position(|w| w.eq_ignore_ascii_case(n))
}

fn starts_with_ascii_ci(s: &str, prefix: &str) -> bool {
    s.as_bytes()
        .get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix.as_bytes()))
}

// ============================================================================
// Minimal C-sscanf-compatible ASCII scanner for subtitle lines
// ============================================================================

struct Scanner<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> Scanner<'a> {
    fn new(src: &'a str) -> Self {
        Self { src, pos: 0 }
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn bytes(&self) -> &'a [u8] {
        self.src.as_bytes()
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes().len() && is_c_space(self.bytes()[self.pos]) {
            self.pos += 1;
        }
    }

    fn lit(&mut self, expected: &str) -> bool {
        if self.rest().starts_with(expected) {
            self.pos += expected.len();
            true
        } else {
            false
        }
    }

    fn any_char(&mut self) -> Option<u8> {
        if self.pos < self.bytes().len() {
            let b = self.bytes()[self.pos];
            self.pos += 1;
            Some(b)
        } else {
            None
        }
    }

    fn parse_i32(&mut self) -> Option<i32> {
        self.skip_ws();
        let b = self.bytes();
        let start = self.pos;
        if start >= b.len() {
            return None;
        }
        let mut idx = start;
        if b[idx] == b'+' || b[idx] == b'-' {
            idx += 1;
        }
        let dig_start = idx;
        while idx < b.len() && b[idx].is_ascii_digit() {
            idx += 1;
        }
        if idx == dig_start {
            return None;
        }
        self.pos = idx;
        // C sscanf("%d") overflows UB on huge values; clamp/parse cleanly via i64.
        self.src[start..idx]
            .parse::<i64>()
            .ok()
            .map(|v| v.clamp(i32::MIN as i64, i32::MAX as i64) as i32)
    }

    fn parse_u32(&mut self) -> Option<u32> {
        self.skip_ws();
        let b = self.bytes();
        let start = self.pos;
        if start >= b.len() {
            return None;
        }
        let mut idx = start;
        if b[idx] == b'+' {
            idx += 1;
        }
        let dig_start = idx;
        while idx < b.len() && b[idx].is_ascii_digit() {
            idx += 1;
        }
        if idx == dig_start {
            return None;
        }
        self.pos = idx;
        self.src[start..idx].parse::<u32>().ok()
    }

    fn parse_f32(&mut self) -> Option<f32> {
        self.skip_ws();
        let b = self.bytes();
        let start = self.pos;
        if start >= b.len() {
            return None;
        }
        let mut idx = start;
        if b[idx] == b'+' || b[idx] == b'-' {
            idx += 1;
        }
        let mut has_digits = false;
        while idx < b.len() && b[idx].is_ascii_digit() {
            has_digits = true;
            idx += 1;
        }
        if idx < b.len() && b[idx] == b'.' {
            idx += 1;
            while idx < b.len() && b[idx].is_ascii_digit() {
                has_digits = true;
                idx += 1;
            }
        }
        if !has_digits {
            return None;
        }
        if idx < b.len() && (b[idx] == b'e' || b[idx] == b'E') {
            let exp_start = idx;
            idx += 1;
            if idx < b.len() && (b[idx] == b'+' || b[idx] == b'-') {
                idx += 1;
            }
            let exp_dig = idx;
            while idx < b.len() && b[idx].is_ascii_digit() {
                idx += 1;
            }
            if idx == exp_dig {
                idx = exp_start;
            }
        }
        self.pos = idx;
        self.src[start..idx].parse::<f32>().ok()
    }

    fn parse_hex_u8_max2(&mut self) -> Option<u8> {
        let b = self.bytes();
        let start = self.pos;
        let mut idx = start;
        while idx < b.len() && idx - start < 2 && b[idx].is_ascii_hexdigit() {
            idx += 1;
        }
        if idx == start {
            return None;
        }
        self.pos = idx;
        u8::from_str_radix(&self.src[start..idx], 16).ok()
    }

    fn read_until_not(&mut self, excluded: &[u8], max_bytes: Option<usize>) -> Option<&'a str> {
        let b = self.bytes();
        let start = self.pos;
        let mut idx = start;
        while idx < b.len() {
            if let Some(limit) = max_bytes {
                if idx - start >= limit {
                    break;
                }
            }
            if excluded.contains(&b[idx]) {
                break;
            }
            idx += 1;
        }
        if idx == start {
            return None;
        }
        self.pos = idx;
        Some(&self.src[start..idx])
    }

    fn skip_until_not(&mut self, excluded: &[u8]) {
        let b = self.bytes();
        while self.pos < b.len() && !excluded.contains(&b[self.pos]) {
            self.pos += 1;
        }
    }
}

const fn is_c_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

fn parse_c_atoi(s: &str) -> i32 {
    Scanner::new(s).parse_i32().unwrap_or(0)
}

fn parse_c_strtof(s: &str) -> f32 {
    Scanner::new(s).parse_f32().unwrap_or(0.0)
}

fn parse_c_strtol_auto(s: &str) -> (i64, &str) {
    let b = s.as_bytes();
    let mut i = 0usize;
    while i < b.len() && is_c_space(b[i]) {
        i += 1;
    }
    if i >= b.len() {
        return (0, s);
    }
    let mut neg = false;
    if b[i] == b'+' {
        i += 1;
    } else if b[i] == b'-' {
        neg = true;
        i += 1;
    }
    let radix: u32;
    if i + 2 <= b.len()
        && b[i] == b'0'
        && (b[i + 1] == b'x' || b[i + 1] == b'X')
        && b.get(i + 2).is_some_and(u8::is_ascii_hexdigit)
    {
        radix = 16;
        i += 2;
    } else if i < b.len() && b[i] == b'0' {
        radix = 8;
    } else {
        radix = 10;
    }

    let start = i;
    while i < b.len() {
        let ok = match radix {
            8 => (b'0'..=b'7').contains(&b[i]),
            10 => b[i].is_ascii_digit(),
            16 => b[i].is_ascii_hexdigit(),
            _ => false,
        };
        if !ok {
            break;
        }
        i += 1;
    }
    if i == start {
        return (0, s);
    }
    let mag = i64::from_str_radix(&s[start..i], radix).unwrap_or(0);
    let val = if neg { mag.wrapping_neg() } else { mag };
    (val, &s[i..])
}

// ============================================================================
// Probe predicates matching Open()'s autodetection loop
// ============================================================================

fn is_microdvd_probe_line(s: &str) -> bool {
    let mut sc = Scanner::new(s);
    if !sc.lit("{") || sc.parse_i32().is_none() || !sc.lit("}{") {
        return false;
    }
    if sc.lit("}") {
        return true;
    }
    sc.parse_i32().is_some() && sc.lit("}")
}

fn is_subrip_probe_line(s: &str) -> bool {
    let mut sc = Scanner::new(s);
    if sc.parse_i32().is_none()
        || !sc.lit(":")
        || sc.parse_i32().is_none()
        || !sc.lit(":")
        || sc.parse_i32().is_none()
    {
        return false;
    }
    if sc.lit(",") || sc.lit(".") {
        if sc.parse_i32().is_none() {
            return false;
        }
    }
    sc.skip_ws();
    if !sc.lit("-->") {
        return false;
    }
    sc.skip_ws();
    if sc.parse_i32().is_none()
        || !sc.lit(":")
        || sc.parse_i32().is_none()
        || !sc.lit(":")
        || sc.parse_i32().is_none()
    {
        return false;
    }
    if sc.lit(",") || sc.lit(".") {
        return sc.parse_i32().is_some();
    }
    true
}

fn is_jacosub_probe_line(s: &str) -> bool {
    {
        let mut sc = Scanner::new(s);
        if sc.parse_i32().is_some()
            && sc.lit(":")
            && sc.parse_i32().is_some()
            && sc.lit(":")
            && sc.parse_i32().is_some()
            && sc.lit(".")
            && sc.parse_i32().is_some()
            && {
                sc.skip_ws();
                sc.parse_i32().is_some()
            }
            && sc.lit(":")
            && sc.parse_i32().is_some()
            && sc.lit(":")
            && sc.parse_i32().is_some()
        {
            return true;
        }
    }
    let mut sc = Scanner::new(s);
    sc.lit("@") && sc.parse_i32().is_some() && {
        sc.skip_ws();
        sc.lit("@") && sc.parse_i32().is_some()
    }
}

fn is_sbv_probe_line(s: &str) -> bool {
    let mut sc = Scanner::new(s);
    sc.parse_i32().is_some()
        && sc.lit(":")
        && sc.parse_i32().is_some()
        && sc.lit(":")
        && sc.parse_i32().is_some()
        && sc.lit(".")
        && sc.parse_i32().is_some()
        && sc.lit(",")
        && sc.parse_i32().is_some()
        && sc.lit(":")
        && sc.parse_i32().is_some()
        && sc.lit(":")
        && sc.parse_i32().is_some()
        && sc.lit(".")
        && sc.parse_i32().is_some()
}

fn is_vplayer_probe_line(s: &str) -> bool {
    let mut sc = Scanner::new(s);
    if sc.parse_i32().is_none()
        || !sc.lit(":")
        || sc.parse_i32().is_none()
        || !sc.lit(":")
        || sc.parse_i32().is_none()
    {
        return false;
    }
    sc.lit(":") || sc.rest().as_bytes().first().is_some_and(|&b| is_c_space(b))
}

fn is_dvdsubtitle_probe_line(s: &str) -> bool {
    let mut sc = Scanner::new(s);
    if !sc.lit("{T") {
        return false;
    }
    sc.skip_ws();
    sc.parse_i32().is_some()
        && sc.lit(":")
        && sc.parse_i32().is_some()
        && sc.lit(":")
        && sc.parse_i32().is_some()
        && sc.lit(":")
        && sc.parse_i32().is_some()
}

fn is_dks_probe_line(s: &str) -> bool {
    let mut sc = Scanner::new(s);
    sc.lit("[")
        && sc.parse_i32().is_some()
        && sc.lit(":")
        && sc.parse_i32().is_some()
        && sc.lit(":")
        && sc.parse_i32().is_some()
        && sc.lit("]")
        && sc.any_char().is_some()
}

fn is_mpl2_probe_line(s: &str) -> bool {
    let mut sc = Scanner::new(s);
    if !sc.lit("[") || sc.parse_i32().is_none() || !sc.lit("][") {
        return false;
    }
    if sc.lit("]") {
        return true;
    }
    sc.parse_i32().is_some() && sc.lit("]")
}

fn is_mpsub_probe_line(s: &str) -> bool {
    let mut sc = Scanner::new(s);
    if !sc.lit("FORMAT=") {
        return false;
    }
    let save = sc.pos;
    if sc.parse_i32().is_some() {
        return true;
    }
    sc.pos = save;
    sc.lit("TIME")
}

fn is_aqt_probe_line(s: &str) -> bool {
    let mut sc = Scanner::new(s);
    if !sc.lit("-->>") {
        return false;
    }
    sc.skip_ws();
    sc.parse_i32().is_some()
}

fn is_pjs_probe_line(s: &str) -> bool {
    let mut sc = Scanner::new(s);
    sc.parse_i32().is_some() && sc.lit(",") && sc.parse_i32().is_some() && sc.lit(",")
}

fn is_psb_probe_line(s: &str) -> bool {
    let mut sc = Scanner::new(s);
    sc.lit("{")
        && sc.parse_i32().is_some()
        && sc.lit(":")
        && sc.parse_i32().is_some()
        && sc.lit(":")
        && sc.parse_i32().is_some()
        && sc.lit("}")
}

// ============================================================================
// Format-specific parsers
// ============================================================================

/// Parses a MicroDVD cue (`ParseMicroDvd`): `{n1}{n2}Line1|Line2`.
pub fn parse_microdvd(
    original_fps: &mut f32,
    props: &mut SubsProperties,
    txt: &mut TextLines,
    _idx: usize,
) -> VlcResult<Subtitle> {
    loop {
        let s = txt
            .get_line()
            .ok_or_else(|| VlcError::Generic("eof".to_string()))?;

        let mut sc = Scanner::new(s);
        let mut i_start = 0i32;
        let mut i_stop = -1i32;
        let mut parsed_text: Option<&str> = None;

        if sc.lit("{") {
            if let Some(st) = sc.parse_i32() {
                i_start = st;
                if sc.lit("}{}") {
                    parsed_text = sc.read_until_not(b"\r\n", None);
                } else if sc.lit("}{") {
                    if let Some(sp) = sc.parse_i32() {
                        i_stop = sp;
                        if sc.lit("}") {
                            parsed_text = sc.read_until_not(b"\r\n", None);
                        }
                    }
                }
            }
        }

        if let Some(raw_text) = parsed_text {
            if i_start != 1 || i_stop != 1 {
                let text = raw_text.replace('|', "\n");
                let start = VLC_TICK_0 + (i_start as i64) * props.microsec_per_frame;
                let stop = if i_stop >= 0 {
                    VLC_TICK_0 + (i_stop as i64) * props.microsec_per_frame
                } else {
                    VLC_TICK_INVALID
                };
                return Ok(Subtitle {
                    start,
                    stop,
                    text: Some(text),
                });
            }
            let f_fps = parse_c_strtof(raw_text);
            if f_fps > 0.0 && *original_fps <= 0.0 {
                props.microsec_per_frame = (CLOCK_FREQ as f32 / f_fps).round() as VlcTick;
            }
        }
    }
}

fn text_at_next_cue(
    txt: &TextLines,
    line: &str,
    parse_timing: fn(&str) -> VlcResult<(VlcTick, VlcTick)>,
) -> bool {
    if parse_timing(line).is_ok() {
        return true;
    }
    txt.peek_line()
        .is_some_and(|next| parse_timing(next).is_ok())
}

fn parse_subrip_subviewer(
    txt: &mut TextLines,
    parse_timing: fn(&str) -> VlcResult<(VlcTick, VlcTick)>,
    replace_br: bool,
) -> VlcResult<Subtitle> {
    let (start, stop) = loop {
        let s = txt
            .get_line()
            .ok_or_else(|| VlcError::Generic("eof".to_string()))?;
        if let Ok((st, sp)) = parse_timing(s) {
            if st < sp {
                break (st, sp);
            }
        }
    };

    let mut buf = String::new();
    let mut first_line = true;

    loop {
        let mut blank_count = 0usize;
        let line_idx = loop {
            match txt.get_line() {
                None => break None,
                Some("") => blank_count += 1,
                Some(_) => break Some(txt.cursor - 1),
            }
        };

        let is_next = match line_idx {
            None => true,
            Some(idx) => {
                let line = txt.lines[idx].as_str();
                blank_count > 0 && text_at_next_cue(txt, line, parse_timing)
            }
        };

        if is_next {
            if line_idx.is_some() {
                txt.previous_line();
            }
            let text = if buf.is_empty() { None } else { Some(buf) };
            return Ok(Subtitle { start, stop, text });
        }

        let line = line_idx.map(|idx| txt.lines[idx].as_str()).unwrap_or("");
        for _ in 0..blank_count {
            if !first_line {
                buf.push('\n');
            }
            first_line = false;
        }
        if !first_line {
            buf.push('\n');
        }
        first_line = false;

        if replace_br {
            let mut rem = line;
            while let Some(pos) = rem.find("[br]") {
                buf.push_str(&rem[..pos]);
                buf.push('\n');
                rem = &rem[pos + 4..];
            }
            buf.push_str(rem);
        } else {
            buf.push_str(line);
        }
    }
}

/// Parses a single SubRip timing token bounded to `length` bytes (`subtitle_ParseSubRipTimingValue`).
pub fn subtitle_parse_subrip_timing_value(s: &str, length: usize) -> VlcResult<VlcTick> {
    let mut bounded_len = length.min(s.len());
    while bounded_len > 0 && !s.is_char_boundary(bounded_len) {
        bounded_len -= 1;
    }
    let slice = &s[..bounded_len];

    // Variant 1: %d:%d:%d,%d
    {
        let mut sc = Scanner::new(slice);
        if let (Some(h), true, Some(m), true, Some(sec), true, Some(ms)) = (
            sc.parse_i32(),
            sc.lit(":"),
            sc.parse_i32(),
            sc.lit(":"),
            sc.parse_i32(),
            sc.lit(","),
            sc.parse_i32(),
        ) {
            return Ok(VLC_TICK_0 + vlc_tick_from_hms(h, m, sec) + vlc_tick_from_ms(ms as i64));
        }
    }

    // Variant 2: %d:%d:%d.%d
    {
        let mut sc = Scanner::new(slice);
        if let (Some(h), true, Some(m), true, Some(sec), true, Some(ms)) = (
            sc.parse_i32(),
            sc.lit(":"),
            sc.parse_i32(),
            sc.lit(":"),
            sc.parse_i32(),
            sc.lit("."),
            sc.parse_i32(),
        ) {
            return Ok(VLC_TICK_0 + vlc_tick_from_hms(h, m, sec) + vlc_tick_from_ms(ms as i64));
        }
    }

    // Variant 3: %d:%d:%d
    {
        let mut sc = Scanner::new(slice);
        if let (Some(h), true, Some(m), true, Some(sec)) = (
            sc.parse_i32(),
            sc.lit(":"),
            sc.parse_i32(),
            sc.lit(":"),
            sc.parse_i32(),
        ) {
            return Ok(VLC_TICK_0 + vlc_tick_from_hms(h, m, sec));
        }
    }

    Err(VlcError::Generic("invalid SubRip timing value".to_string()))
}

/// Parses a `start --> stop` SubRip timing line (`subtitle_ParseSubRipTiming`).
pub fn subtitle_parse_subrip_timing(s: &str) -> VlcResult<(VlcTick, VlcTick)> {
    let delim = s
        .find("-->")
        .ok_or_else(|| VlcError::Generic("missing -->".to_string()))?;
    if delim == 0 {
        return Err(VlcError::Generic("empty start time".to_string()));
    }
    let start = subtitle_parse_subrip_timing_value(s, delim)?;
    let right = &s[delim + 3..];
    let stop = subtitle_parse_subrip_timing_value(right, right.len())?;
    Ok((start, stop))
}

/// Parses a SubRip cue (`ParseSubRip`).
pub fn parse_subrip(
    _original_fps: &mut f32,
    _props: &mut SubsProperties,
    txt: &mut TextLines,
    _idx: usize,
) -> VlcResult<Subtitle> {
    parse_subrip_subviewer(txt, subtitle_parse_subrip_timing, false)
}

/// Parses a SubViewer v1/v2 timing line (`subtitle_ParseSubViewerTiming`).
pub fn subtitle_parse_subviewer_timing(s: &str) -> VlcResult<(VlcTick, VlcTick)> {
    let mut sc = Scanner::new(s);
    let h1 = sc.parse_i32().ok_or_else(|| VlcError::Generic("bad timing".to_string()))?;
    if !sc.lit(":") {
        return Err(VlcError::Generic("bad timing".to_string()));
    }
    let m1 = sc.parse_i32().ok_or_else(|| VlcError::Generic("bad timing".to_string()))?;
    if !sc.lit(":") {
        return Err(VlcError::Generic("bad timing".to_string()));
    }
    let s1 = sc.parse_i32().ok_or_else(|| VlcError::Generic("bad timing".to_string()))?;
    if !sc.lit(".") {
        return Err(VlcError::Generic("bad timing".to_string()));
    }
    let d1 = sc.parse_i32().ok_or_else(|| VlcError::Generic("bad timing".to_string()))?;
    if !sc.lit(",") {
        return Err(VlcError::Generic("bad timing".to_string()));
    }
    let h2 = sc.parse_i32().ok_or_else(|| VlcError::Generic("bad timing".to_string()))?;
    if !sc.lit(":") {
        return Err(VlcError::Generic("bad timing".to_string()));
    }
    let m2 = sc.parse_i32().ok_or_else(|| VlcError::Generic("bad timing".to_string()))?;
    if !sc.lit(":") {
        return Err(VlcError::Generic("bad timing".to_string()));
    }
    let s2 = sc.parse_i32().ok_or_else(|| VlcError::Generic("bad timing".to_string()))?;
    if !sc.lit(".") {
        return Err(VlcError::Generic("bad timing".to_string()));
    }
    let d2 = sc.parse_i32().ok_or_else(|| VlcError::Generic("bad timing".to_string()))?;

    let start = vlc_tick_from_hms(h1, m1, s1) + vlc_tick_from_ms(d1 as i64) + VLC_TICK_0;
    let stop = vlc_tick_from_hms(h2, m2, s2) + vlc_tick_from_ms(d2 as i64) + VLC_TICK_0;
    Ok((start, stop))
}

/// Parses a SubViewer cue (`ParseSubViewer`).
pub fn parse_subviewer(
    _original_fps: &mut f32,
    _props: &mut SubsProperties,
    txt: &mut TextLines,
    _idx: usize,
) -> VlcResult<Subtitle> {
    parse_subrip_subviewer(txt, subtitle_parse_subviewer_timing, true)
}

/// Parses an SSA / ASS cue while accumulating script header lines (`ParseSSA`).
pub fn parse_ssa(
    _original_fps: &mut f32,
    props: &mut SubsProperties,
    txt: &mut TextLines,
    idx: usize,
) -> VlcResult<Subtitle> {
    loop {
        let s = txt
            .get_line()
            .ok_or_else(|| VlcError::Generic("eof".to_string()))?;

        if s.starts_with('L') {
            let mut sc = Scanner::new(s);
            if sc.lit("Language:") {
                sc.skip_ws();
                if let Some(lang) = sc.read_until_not(b"\r\n", None) {
                    props.lang = Some(lang.to_string());
                    continue;
                }
            }
        } else if s.starts_with('D') {
            if let Some((temp, h1, m1, s1, c1, h2, m2, s2, c2, rest_text)) = parse_ssa_dialogue(s) {
                let text = if props.sub_type == SubtitleType::Ssa1 {
                    format!(",{rest_text}")
                } else {
                    let layer = if props.sub_type == SubtitleType::Ass {
                        parse_c_atoi(temp)
                    } else {
                        0
                    };
                    format!("{idx},{layer},{rest_text}")
                };

                let start =
                    vlc_tick_from_hms(h1, m1, s1) + vlc_tick_from_ms((c1 as i64) * 10) + VLC_TICK_0;
                let stop =
                    vlc_tick_from_hms(h2, m2, s2) + vlc_tick_from_ms((c2 as i64) * 10) + VLC_TICK_0;
                return Ok(Subtitle {
                    start,
                    stop,
                    text: Some(text),
                });
            }
        }

        let header = props.header.get_or_insert_with(String::new);
        header.push_str(s);
        header.push('\n');
    }
}

#[allow(clippy::type_complexity)]
fn parse_ssa_dialogue(
    s: &str,
) -> Option<(&str, i32, i32, i32, i32, i32, i32, i32, i32, &str)> {
    let mut sc = Scanner::new(s);
    if !sc.lit("Dialogue:") {
        return None;
    }
    sc.skip_ws();
    let temp = sc.read_until_not(b",", Some(15))?;
    if !sc.lit(",") {
        return None;
    }
    let h1 = sc.parse_i32()?;
    if !sc.lit(":") {
        return None;
    }
    let m1 = sc.parse_i32()?;
    if !sc.lit(":") {
        return None;
    }
    let s1 = sc.parse_i32()?;
    if !sc.lit(".") {
        return None;
    }
    let c1 = sc.parse_i32()?;
    if !sc.lit(",") {
        return None;
    }
    let h2 = sc.parse_i32()?;
    if !sc.lit(":") {
        return None;
    }
    let m2 = sc.parse_i32()?;
    if !sc.lit(":") {
        return None;
    }
    let s2 = sc.parse_i32()?;
    if !sc.lit(".") {
        return None;
    }
    let c2 = sc.parse_i32()?;
    if !sc.lit(",") {
        return None;
    }
    let rest = sc.read_until_not(b"\r\n", None)?;
    Some((temp, h1, m1, s1, c1, h2, m2, s2, c2, rest))
}

/// Parses a VPlayer cue (`ParseVplayer`): `h:m:s:Line1|Line2` or `h:m:s Line1|Line2`.
pub fn parse_vplayer(
    _original_fps: &mut f32,
    _props: &mut SubsProperties,
    txt: &mut TextLines,
    _idx: usize,
) -> VlcResult<Subtitle> {
    loop {
        let s = txt
            .get_line()
            .ok_or_else(|| VlcError::Generic("eof".to_string()))?;
        let mut sc = Scanner::new(s);
        if let (Some(h1), true, Some(m1), true, Some(s1), Some(_sep), Some(raw)) = (
            sc.parse_i32(),
            sc.lit(":"),
            sc.parse_i32(),
            sc.lit(":"),
            sc.parse_i32(),
            sc.any_char(),
            sc.read_until_not(b"\r\n", None),
        ) {
            return Ok(Subtitle {
                start: VLC_TICK_0 + vlc_tick_from_hms(h1, m1, s1),
                stop: -1,
                text: Some(raw.replace('|', "\n")),
            });
        }
    }
}

fn parse_sami_search(txt: &mut TextLines, start_str: Option<String>, needle: &str) -> Option<String> {
    if let Some(st) = start_str {
        if let Some(idx) = find_ascii_ci(&st, needle) {
            return Some(st[idx + needle.len()..].to_string());
        }
    }
    while let Some(line) = txt.get_line() {
        if let Some(idx) = find_ascii_ci(line, needle) {
            return Some(line[idx + needle.len()..].to_string());
        }
    }
    None
}

/// Parses a SAMI cue (`ParseSami`).
pub fn parse_sami(
    _original_fps: &mut f32,
    props: &mut SubsProperties,
    txt: &mut TextLines,
    _idx: usize,
) -> VlcResult<Subtitle> {
    let start_rem = props.sami.start_remainder.take();
    let s = parse_sami_search(txt, start_rem, "Start=")
        .ok_or_else(|| VlcError::Generic("eof".to_string()))?;

    let (i_start, after_num) = parse_c_strtol_auto(&s);
    let s = parse_sami_search(txt, Some(after_num.to_string()), "<P")
        .ok_or_else(|| VlcError::Generic("missing <P".to_string()))?;
    let mut current = parse_sami_search(txt, Some(s), ">")
        .ok_or_else(|| VlcError::Generic("missing >".to_string()))?;

    let mut text = String::new();
    const MAX_SAMI_LEN: usize = 8191;

    loop {
        while current.is_empty() {
            match txt.get_line() {
                Some(line) => current = line.to_string(),
                None => {
                    return Ok(Subtitle {
                        start: VLC_TICK_0 + vlc_tick_from_ms(i_start),
                        stop: -1,
                        text: Some(text),
                    });
                }
            }
        }

        let mut ch_opt: Option<char> = None;
        if current.starts_with('<') {
            if starts_with_ascii_ci(&current, "<br") {
                ch_opt = Some('\n');
            } else if contains_ascii_ci(&current, "Start=") {
                props.sami.start_remainder = Some(current);
                break;
            }
            match parse_sami_search(txt, Some(current), ">") {
                Some(next) => current = next,
                None => break,
            }
        } else if current.starts_with("&nbsp;") {
            ch_opt = Some(' ');
            current = current[6..].to_string();
        } else if current.starts_with('\t') {
            ch_opt = Some(' ');
            current = current[1..].to_string();
        } else {
            let mut chars = current.chars();
            if let Some(c) = chars.next() {
                ch_opt = Some(c);
                current = chars.as_str().to_string();
            }
        }

        if let Some(c) = ch_opt {
            if text.len() + c.len_utf8() <= MAX_SAMI_LEN {
                text.push(c);
            }
        }
    }

    Ok(Subtitle {
        start: VLC_TICK_0 + vlc_tick_from_ms(i_start),
        stop: -1,
        text: Some(text),
    })
}

/// Parses a DVDSubtitle cue (`ParseDVDSubtitle`): `{T h:m:s:c ... }`.
pub fn parse_dvdsubtitle(
    _original_fps: &mut f32,
    _props: &mut SubsProperties,
    txt: &mut TextLines,
    _idx: usize,
) -> VlcResult<Subtitle> {
    let start = loop {
        let s = txt
            .get_line()
            .ok_or_else(|| VlcError::Generic("eof".to_string()))?;
        let mut sc = Scanner::new(s);
        if sc.lit("{T") {
            sc.skip_ws();
            if let (Some(h1), true, Some(m1), true, Some(s1), true, Some(c1)) = (
                sc.parse_i32(),
                sc.lit(":"),
                sc.parse_i32(),
                sc.lit(":"),
                sc.parse_i32(),
                sc.lit(":"),
                sc.parse_i32(),
            ) {
                break vlc_tick_from_hms(h1, m1, s1)
                    + vlc_tick_from_ms((c1 as i64) * 10)
                    + VLC_TICK_0;
            }
        }
    };

    let mut text: Option<String> = None;
    loop {
        let s = txt
            .get_line()
            .ok_or_else(|| VlcError::Generic("unterminated DVDSubtitle cue".to_string()))?;
        if s == "}" {
            return Ok(Subtitle {
                start,
                stop: -1,
                text,
            });
        }
        let buf = text.get_or_insert_with(String::new);
        buf.push_str(s);
        buf.push('\n');
    }
}

/// Parses an MPL2 cue (`ParseMPL2`): `[n1][n2]Line1|Line2` (100ms units, leading `/` italic).
pub fn parse_mpl2(
    _original_fps: &mut f32,
    _props: &mut SubsProperties,
    txt: &mut TextLines,
    _idx: usize,
) -> VlcResult<Subtitle> {
    loop {
        let s = txt
            .get_line()
            .ok_or_else(|| VlcError::Generic("eof".to_string()))?;
        let mut sc = Scanner::new(s);
        let mut i_start = 0i32;
        let mut i_stop = -1i32;
        let mut raw_text: Option<&str> = None;

        if sc.lit("[") {
            if let Some(st) = sc.parse_i32() {
                i_start = st;
                if sc.lit("][]") {
                    sc.skip_ws();
                    raw_text = sc.read_until_not(b"\r\n", None);
                } else if sc.lit("][") {
                    if let Some(sp) = sc.parse_i32() {
                        i_stop = sp;
                        if sc.lit("]") {
                            sc.skip_ws();
                            raw_text = sc.read_until_not(b"\r\n", None);
                        }
                    }
                }
            }
        }

        if let Some(raw) = raw_text {
            let replaced = raw.replace('|', "\n");
            let mut cleaned = String::with_capacity(replaced.len());
            let mut at_line_start = true;
            for ch in replaced.chars() {
                if ch == '/' && at_line_start {
                    continue;
                }
                at_line_start = ch == '\n';
                cleaned.push(ch);
            }
            let start = VLC_TICK_0 + vlc_tick_from_ms(i_start as i64 * 100);
            let stop = if i_stop >= 0 {
                VLC_TICK_0 + vlc_tick_from_ms(i_stop as i64 * 100)
            } else {
                VLC_TICK_INVALID
            };
            return Ok(Subtitle {
                start,
                stop,
                text: Some(cleaned),
            });
        }
    }
}

/// Parses an AQTitle cue (`ParseAQT`).
pub fn parse_aqt(
    _original_fps: &mut f32,
    props: &mut SubsProperties,
    txt: &mut TextLines,
    _idx: usize,
) -> VlcResult<Subtitle> {
    let mut start = VLC_TICK_INVALID;
    let mut stop = VLC_TICK_INVALID;
    let mut first_line = true;
    let mut text: Option<String> = None;

    loop {
        let s = txt
            .get_line()
            .ok_or_else(|| VlcError::Generic("eof".to_string()))?;

        let mut sc = Scanner::new(s);
        let parsed_t = if sc.lit("-->>") {
            sc.skip_ws();
            sc.parse_i32()
        } else {
            None
        };

        if let Some(t) = parsed_t {
            if first_line {
                start = VLC_TICK_0 + (t as i64) * props.microsec_per_frame;
                first_line = false;
            } else {
                stop = VLC_TICK_0 + (t as i64) * props.microsec_per_frame;
                break;
            }
        } else {
            let buf = text.get_or_insert_with(String::new);
            buf.push_str(s);
            buf.push('\n');
            if txt.at_end() {
                break;
            }
        }
    }

    Ok(Subtitle { start, stop, text })
}

/// Parses a PhoenixSub cue (`ParsePJS`): `t1,t2,"text"`.
pub fn parse_pjs(
    _original_fps: &mut f32,
    _props: &mut SubsProperties,
    txt: &mut TextLines,
    _idx: usize,
) -> VlcResult<Subtitle> {
    loop {
        let s = txt
            .get_line()
            .ok_or_else(|| VlcError::Generic("eof".to_string()))?;
        let mut sc = Scanner::new(s);
        if let (Some(t1), true, Some(t2), true, Some(raw)) = (
            sc.parse_i32(),
            sc.lit(","),
            sc.parse_i32(),
            sc.lit(",\""),
            sc.read_until_not(b"\r\n", None),
        ) {
            let trimmed = if !raw.is_empty() {
                &raw[..raw.len() - 1]
            } else {
                raw
            };
            return Ok(Subtitle {
                start: VLC_TICK_0 + 10 * (t1 as i64),
                stop: VLC_TICK_0 + 10 * (t2 as i64),
                text: Some(trimmed.replace('|', "\n")),
            });
        }
    }
}

/// Parses an MPSub cue (`ParseMPSub`).
pub fn parse_mpsub(
    original_fps: &mut f32,
    props: &mut SubsProperties,
    txt: &mut TextLines,
    _idx: usize,
) -> VlcResult<Subtitle> {
    if !props.mpsub.inited {
        props.mpsub.total = 0.0;
        props.mpsub.factor = 0;
        props.mpsub.inited = true;
    }

    let (start, stop) = loop {
        let s = txt
            .get_line()
            .ok_or_else(|| VlcError::Generic("eof".to_string()))?;
        if s.starts_with('#') || s.is_empty() {
            continue;
        }

        let mut sc = Scanner::new(s);
        if let (Some(wait), Some(duration)) = (sc.parse_f32(), sc.parse_f32()) {
            props.mpsub.total += wait * (props.mpsub.factor as f32);
            let st = VLC_TICK_0 + (10000.0_f32 * props.mpsub.total).round() as VlcTick;
            props.mpsub.total += duration * (props.mpsub.factor as f32);
            let sp = VLC_TICK_0 + (10000.0_f32 * props.mpsub.total).round() as VlcTick;
            break (st, sp);
        }

        if let Some(fmt) = s.strip_prefix("FORMAT=") {
            if let Some(rest) = fmt.strip_prefix("TIME") {
                if rest.is_empty() || rest.starts_with(' ') {
                    props.mpsub.factor = 100;
                }
            } else if let Some(f_fps) = Scanner::new(fmt).parse_f32() {
                if f_fps > 0.0 && *original_fps <= 0.0 {
                    *original_fps = f_fps;
                }
                props.mpsub.factor = 1;
            }
        }
    };

    let mut text: Option<String> = None;
    loop {
        let s = txt
            .get_line()
            .ok_or_else(|| VlcError::Generic("eof inside mpsub cue".to_string()))?;
        if s.is_empty() {
            return Ok(Subtitle { start, stop, text });
        }
        let buf = text.get_or_insert_with(String::new);
        buf.push_str(s);
        buf.push('\n');
    }
}

/// Parses a JacoSub cue (`ParseJSS`).
pub fn parse_jss(
    _original_fps: &mut f32,
    props: &mut SubsProperties,
    txt: &mut TextLines,
    _idx: usize,
) -> VlcResult<Subtitle> {
    if !props.jss.inited {
        props.jss.comment = 0;
        props.jss.time_resolution = 30;
        props.jss.time_shift = 0;
        props.jss.inited = true;
    }

    let (start, stop, mut line_buf) = loop {
        let s = txt
            .get_line()
            .ok_or_else(|| VlcError::Generic("eof".to_string()))?;

        // Complete time lines: h1:m1:s1.f1 h2:m2:s2.f2 text
        if let Some((h1, m1, s1, f1, h2, m2, s2, f2, rest)) = parse_jss_full_time(s) {
            let res = props.jss.time_resolution;
            let shift = props.jss.time_shift;
            let st = VLC_TICK_0
                + vlc_tick_from_hms(h1, m1, s1)
                + vlc_tick_from_sec(((f1 + shift) / res) as i64);
            let sp = VLC_TICK_0
                + vlc_tick_from_hms(h2, m2, s2)
                + vlc_tick_from_sec(((f2 + shift) / res) as i64);
            break (st, sp, rest.to_string());
        }

        // Short time lines: @f1 @f2 text
        if let Some((f1, f2, rest)) = parse_jss_short_time(s) {
            let res = props.jss.time_resolution;
            let shift = props.jss.time_shift;
            let st = VLC_TICK_0 + vlc_tick_from_sec(((f1 + shift) / res) as i64);
            let sp = VLC_TICK_0 + vlc_tick_from_sec(((f2 + shift) / res) as i64);
            break (st, sp, rest.to_string());
        }

        // General Directive lines (#S / #T)
        if s.starts_with('#') {
            parse_jss_directive(s, &mut props.jss);
        }
    };

    while line_buf.ends_with('\\') {
        let s2 = txt
            .get_line()
            .ok_or_else(|| VlcError::Generic("eof on jss continuation".to_string()))?;
        if s2.is_empty() {
            break;
        }
        line_buf.push_str(s2);
    }

    let mut slice = line_buf.as_str();
    slice = slice.trim_start_matches([' ', '\t']);

    if slice
        .as_bytes()
        .first()
        .is_some_and(|&b| b.is_ascii_alphabetic() || b == b'[')
    {
        while let Some(&b) = slice.as_bytes().first() {
            if b == b' ' {
                break;
            }
            let ch_len = slice.chars().next().map(char::len_utf8).unwrap_or(1);
            slice = &slice[ch_len..];
        }
    }

    slice = slice.trim_start_matches([' ', '\t']);

    let bytes = slice.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() && bytes[i] != b'\n' && bytes[i] != b'\r' {
        match bytes[i] {
            b'{' => props.jss.comment += 1,
            b'}' => {
                if props.jss.comment != 0 {
                    props.jss.comment = 0;
                    if bytes.get(i + 1) == Some(&b' ') {
                        i += 1;
                    }
                }
            }
            b'~' => {
                if props.jss.comment == 0 {
                    out.push(b' ');
                }
            }
            b' ' | b'\t' => {
                let next = bytes.get(i + 1).copied();
                if next != Some(b' ') && next != Some(b'\t') && props.jss.comment == 0 {
                    out.push(b' ');
                }
            }
            b'\\' => {
                let next = bytes.get(i + 1).copied();
                match next {
                    Some(b'n') => {
                        out.push(b'\n');
                        i += 1;
                    }
                    Some(b'C' | b'c' | b'F' | b'f' | b'B' | b'b' | b'I' | b'i' | b'U' | b'u'
                    | b'D' | b'N') => {
                        i += 1;
                    }
                    Some(b'~' | b'{' | b'\\') => {
                        i += 1;
                    }
                    Some(b'\r' | b'\n') => {
                        i += 1;
                    }
                    _ => {}
                }
            }
            b => {
                if props.jss.comment == 0 {
                    out.push(b);
                }
            }
        }
        i += 1;
    }

    let cleaned = decode_utf8_or_latin1(&out);
    Ok(Subtitle {
        start,
        stop,
        text: Some(cleaned),
    })
}

#[allow(clippy::type_complexity)]
fn parse_jss_full_time(s: &str) -> Option<(i32, i32, i32, i32, i32, i32, i32, i32, &str)> {
    let mut sc = Scanner::new(s);
    let h1 = sc.parse_i32()?;
    if !sc.lit(":") {
        return None;
    }
    let m1 = sc.parse_i32()?;
    if !sc.lit(":") {
        return None;
    }
    let s1 = sc.parse_i32()?;
    if !sc.lit(".") {
        return None;
    }
    let f1 = sc.parse_i32()?;
    sc.skip_ws();
    let h2 = sc.parse_i32()?;
    if !sc.lit(":") {
        return None;
    }
    let m2 = sc.parse_i32()?;
    if !sc.lit(":") {
        return None;
    }
    let s2 = sc.parse_i32()?;
    if !sc.lit(".") {
        return None;
    }
    let f2 = sc.parse_i32()?;
    sc.skip_ws();
    let rest = sc.read_until_not(b"\n\r", None)?;
    Some((h1, m1, s1, f1, h2, m2, s2, f2, rest))
}

fn parse_jss_short_time(s: &str) -> Option<(i32, i32, &str)> {
    let mut sc = Scanner::new(s);
    if !sc.lit("@") {
        return None;
    }
    let f1 = sc.parse_i32()?;
    sc.skip_ws();
    if !sc.lit("@") {
        return None;
    }
    let f2 = sc.parse_i32()?;
    sc.skip_ws();
    let rest = sc.read_until_not(b"\n\r", None)?;
    Some((f1, f2, rest))
}

fn parse_jss_directive(s: &str, jss: &mut JssState) {
    let bytes = s.as_bytes();
    let Some(&kind) = bytes.get(1) else {
        return;
    };
    match kind.to_ascii_uppercase() {
        b'S' => {
            let shift = if bytes.get(2).is_some_and(u8::is_ascii_alphabetic) {
                6
            } else {
                2
            };
            if shift > bytes.len() {
                return;
            }
            let arg = &s[shift..];
            if let Some(mut h) = Scanner::new(arg).parse_i32() {
                let mut inv = 1i32;
                if h < 0 {
                    h = -h;
                    inv = -1;
                }
                let mut m;
                let mut sec = 1i32;
                let mut f = 1i32;

                let mut sc_hm = Scanner::new(arg);
                let has_hm = sc_hm.parse_i32().is_some() && sc_hm.lit(":");
                let parsed_m = if has_hm { sc_hm.parse_i32() } else { None };

                if let Some(mv) = parsed_m {
                    m = mv;
                    let mut sc_hms = Scanner::new(arg);
                    let has_hms = sc_hms.parse_i32().is_some()
                        && sc_hms.lit(":")
                        && sc_hms.parse_i32().is_some()
                        && sc_hms.lit(":");
                    let parsed_s = if has_hms { sc_hms.parse_i32() } else { None };

                    if let Some(sv) = parsed_s {
                        sec = sv;
                        let mut sc_f = Scanner::new(arg);
                        if sc_f.parse_i32().is_some()
                            && sc_f.lit(":")
                            && sc_f.parse_i32().is_some()
                            && sc_f.lit(":")
                            && sc_f.parse_i32().is_some()
                            && sc_f.lit(".")
                        {
                            if let Some(fv) = sc_f.parse_i32() {
                                f = fv;
                            }
                        }
                    } else {
                        h = 0;
                        let mut sc_msf = Scanner::new(arg);
                        if let (Some(mv2), true, Some(sv2), true, Some(fv2)) = (
                            sc_msf.parse_i32(),
                            sc_msf.lit(":"),
                            sc_msf.parse_i32(),
                            sc_msf.lit("."),
                            sc_msf.parse_i32(),
                        ) {
                            m = mv2 * inv;
                            sec = sv2;
                            f = fv2;
                        }
                    }
                } else {
                    h = 0;
                    m = 0;
                    let mut sc_sf = Scanner::new(arg);
                    if let (Some(sv2), true, Some(fv2)) =
                        (sc_sf.parse_i32(), sc_sf.lit("."), sc_sf.parse_i32())
                    {
                        sec = sv2 * inv;
                        f = fv2;
                    }
                }

                let total = ((h as i64) * 3600 + (m as i64) * 60 + (sec as i64))
                    * (jss.time_resolution as i64)
                    + (f as i64);
                jss.time_shift = (total * (inv as i64)) as i32;
            }
        }
        b'T' => {
            let shift = if bytes.get(2).is_some_and(u8::is_ascii_alphabetic) {
                8
            } else {
                2
            };
            if shift > bytes.len() {
                return;
            }
            if let Some(res) = Scanner::new(&s[shift..]).parse_i32() {
                jss.time_resolution = res;
            }
            if jss.time_resolution <= 0 {
                jss.time_resolution = 30;
            }
        }
        _ => {}
    }
}

/// Parses a PowerDivX (PSB) cue (`ParsePSB`): `{h1:m1:s1}{h2:m2:s2}Line1|Line2`.
pub fn parse_psb(
    _original_fps: &mut f32,
    _props: &mut SubsProperties,
    txt: &mut TextLines,
    _idx: usize,
) -> VlcResult<Subtitle> {
    loop {
        let s = txt
            .get_line()
            .ok_or_else(|| VlcError::Generic("eof".to_string()))?;
        let mut sc = Scanner::new(s);
        if sc.lit("{") {
            if let (
                Some(h1),
                true,
                Some(m1),
                true,
                Some(s1),
                true,
                Some(h2),
                true,
                Some(m2),
                true,
                Some(s2),
                true,
                Some(raw),
            ) = (
                sc.parse_i32(),
                sc.lit(":"),
                sc.parse_i32(),
                sc.lit(":"),
                sc.parse_i32(),
                sc.lit("}{"),
                sc.parse_i32(),
                sc.lit(":"),
                sc.parse_i32(),
                sc.lit(":"),
                sc.parse_i32(),
                sc.lit("}"),
                sc.read_until_not(b"\r\n", None),
            ) {
                return Ok(Subtitle {
                    start: VLC_TICK_0 + vlc_tick_from_hms(h1, m1, s1),
                    stop: VLC_TICK_0 + vlc_tick_from_hms(h2, m2, s2),
                    text: Some(raw.replace('|', "\n")),
                });
            }
        }
    }
}

/// Parses a RealText timestamp (`ParseRealTime`).
pub fn parse_real_time(psz: &str) -> VlcTick {
    if psz.is_empty() {
        return VLC_TICK_0;
    }
    {
        let mut sc = Scanner::new(psz);
        if let (Some(h), true, Some(m), true, Some(s), true, Some(f)) = (
            sc.parse_i32(),
            sc.lit(":"),
            sc.parse_i32(),
            sc.lit(":"),
            sc.parse_i32(),
            sc.lit("."),
            sc.parse_i32(),
        ) {
            return vlc_tick_from_hms(h, m, s) + vlc_tick_from_ms((f as i64) * 10) + VLC_TICK_0;
        }
    }
    {
        let mut sc = Scanner::new(psz);
        if let (Some(m), true, Some(s), true, Some(f)) = (
            sc.parse_i32(),
            sc.lit(":"),
            sc.parse_i32(),
            sc.lit("."),
            sc.parse_i32(),
        ) {
            return vlc_tick_from_hms(0, m, s) + vlc_tick_from_ms((f as i64) * 10) + VLC_TICK_0;
        }
    }
    {
        let mut sc = Scanner::new(psz);
        if let (Some(s), true, Some(f)) = (sc.parse_i32(), sc.lit("."), sc.parse_i32()) {
            return vlc_tick_from_sec(s as i64) + vlc_tick_from_ms((f as i64) * 10) + VLC_TICK_0;
        }
    }
    {
        let mut sc = Scanner::new(psz);
        if let (Some(m), true, Some(s)) = (sc.parse_i32(), sc.lit(":"), sc.parse_i32()) {
            return vlc_tick_from_hms(0, m, s) + VLC_TICK_0;
        }
    }
    {
        let mut sc = Scanner::new(psz);
        if let Some(s) = sc.parse_i32() {
            return vlc_tick_from_sec(s as i64) + VLC_TICK_0;
        }
    }
    VLC_TICK_MIN
}

/// Parses a RealText cue (`ParseRealText`).
pub fn parse_realtext(
    _original_fps: &mut f32,
    _props: &mut SubsProperties,
    txt: &mut TextLines,
    _idx: usize,
) -> VlcResult<Subtitle> {
    let (start, stop, mut text) = loop {
        let s = txt
            .get_line()
            .ok_or_else(|| VlcError::Generic("eof".to_string()))?;

        let Some(tag_pos) = find_ascii_ci(s, "<time") else {
            continue;
        };
        let tag_slice = &s[tag_pos..];
        if let Some((begin_str, end_opt, rest)) = parse_realtext_time_tag(tag_slice) {
            let end_tick = end_opt.map(parse_real_time).unwrap_or(VLC_TICK_MIN);
            let begin_tick = parse_real_time(begin_str);
            let st = if begin_tick != VLC_TICK_MIN {
                begin_tick
            } else {
                -1
            };
            let sp = if end_tick != VLC_TICK_MIN {
                end_tick
            } else {
                -1
            };
            break (st, sp, rest.to_string());
        }
    };

    loop {
        let s = txt
            .get_line()
            .ok_or_else(|| VlcError::Generic("eof inside RealText cue".to_string()))?;
        if s.is_empty() {
            break;
        }
        if contains_ascii_ci(s, "<time") || contains_ascii_ci(s, "<clear/") {
            txt.previous_line();
            break;
        }
        text.push_str(s);
        text.push('\n');
    }

    if text.starts_with('>') {
        text.remove(0);
    }

    Ok(Subtitle {
        start,
        stop,
        text: Some(text),
    })
}

fn parse_realtext_time_tag(s: &str) -> Option<(&str, Option<&str>, &str)> {
    let mut sc = Scanner::new(s);
    if !sc.lit("<") {
        return None;
    }
    if !starts_with_ascii_ci(sc.rest(), "time") {
        return None;
    }
    sc.pos += 4;
    if sc.pos == s.len() || !is_c_space(sc.bytes()[sc.pos]) {
        return None;
    }
    sc.skip_ws();
    if !starts_with_ascii_ci(sc.rest(), "begin=\"") {
        return None;
    }
    sc.pos += 7;
    let begin_str = sc.read_until_not(b"\"", Some(11))?;
    if !sc.lit("\"") {
        return None;
    }

    let save_pos = sc.pos;
    let mut end_opt = None;
    sc.skip_ws();
    if starts_with_ascii_ci(sc.rest(), "end=\"") {
        sc.pos += 5;
        if let Some(e) = sc.read_until_not(b"\"", Some(11)) {
            if sc.lit("\"") {
                end_opt = Some(e);
            } else {
                sc.pos = save_pos;
            }
        } else {
            sc.pos = save_pos;
        }
    } else {
        sc.pos = save_pos;
    }

    sc.skip_until_not(b">");
    let rest = sc.read_until_not(b"\n\r", None)?;
    Some((begin_str, end_opt, rest))
}

/// Parses a DKS cue (`ParseDKS`): `[h1:m1:s1]Text` followed by `[h2:m2:s2]`.
pub fn parse_dks(
    _original_fps: &mut f32,
    _props: &mut SubsProperties,
    txt: &mut TextLines,
    _idx: usize,
) -> VlcResult<Subtitle> {
    let (start, stop, raw) = loop {
        let s = txt
            .get_line()
            .ok_or_else(|| VlcError::Generic("eof".to_string()))?;
        let mut sc = Scanner::new(s);
        if sc.lit("[") {
            if let (Some(h1), true, Some(m1), true, Some(s1), true, Some(text_part)) = (
                sc.parse_i32(),
                sc.lit(":"),
                sc.parse_i32(),
                sc.lit(":"),
                sc.parse_i32(),
                sc.lit("]"),
                sc.read_until_not(b"\r\n", None),
            ) {
                let text_owned = text_part.to_string();
                let st = VLC_TICK_0 + vlc_tick_from_hms(h1, m1, s1);

                let next = txt
                    .get_line()
                    .ok_or_else(|| VlcError::Generic("eof on DKS stop".to_string()))?;
                let mut sc2 = Scanner::new(next);
                let sp = if sc2.lit("[") {
                    if let (Some(h2), true, Some(m2), true, Some(s2), true) = (
                        sc2.parse_i32(),
                        sc2.lit(":"),
                        sc2.parse_i32(),
                        sc2.lit(":"),
                        sc2.parse_i32(),
                        sc2.lit("]"),
                    ) {
                        vlc_tick_from_hms(h2, m2, s2)
                    } else {
                        -1
                    }
                } else {
                    -1
                };
                break (st, sp, text_owned);
            }
        }
    };

    Ok(Subtitle {
        start,
        stop,
        text: Some(raw.replace("[br]", "\n")),
    })
}

/// Parses a SubViewer 1.0 cue (`ParseSubViewer1`).
pub fn parse_subviewer1(
    _original_fps: &mut f32,
    _props: &mut SubsProperties,
    txt: &mut TextLines,
    _idx: usize,
) -> VlcResult<Subtitle> {
    loop {
        let s = txt
            .get_line()
            .ok_or_else(|| VlcError::Generic("eof".to_string()))?;
        let mut sc = Scanner::new(s);
        if sc.lit("[") {
            if let (Some(h1), true, Some(m1), true, Some(s1), true) = (
                sc.parse_i32(),
                sc.lit(":"),
                sc.parse_i32(),
                sc.lit(":"),
                sc.parse_i32(),
                sc.lit("]"),
            ) {
                let start = VLC_TICK_0 + vlc_tick_from_hms(h1, m1, s1);
                let text = txt
                    .get_line()
                    .ok_or_else(|| VlcError::Generic("eof on SubViewer1 text".to_string()))?
                    .to_string();
                let stop_line = txt
                    .get_line()
                    .ok_or_else(|| VlcError::Generic("eof on SubViewer1 stop".to_string()))?;
                let mut sc2 = Scanner::new(stop_line);
                let stop = if sc2.lit("[") {
                    if let (Some(h2), true, Some(m2), true, Some(s2), true) = (
                        sc2.parse_i32(),
                        sc2.lit(":"),
                        sc2.parse_i32(),
                        sc2.lit(":"),
                        sc2.parse_i32(),
                        sc2.lit("]"),
                    ) {
                        vlc_tick_from_hms(h2, m2, s2)
                    } else {
                        -1
                    }
                } else {
                    -1
                };
                return Ok(Subtitle {
                    start,
                    stop,
                    text: Some(text),
                });
            }
        }
    }
}

/// Parses an SBV cue (`ParseCommonSBV`).
pub fn parse_common_sbv(
    _original_fps: &mut f32,
    _props: &mut SubsProperties,
    txt: &mut TextLines,
    _idx: usize,
) -> VlcResult<Subtitle> {
    let (start, stop) = loop {
        let s = txt
            .get_line()
            .ok_or_else(|| VlcError::Generic("eof".to_string()))?;
        if let Ok((st, sp)) = subtitle_parse_subviewer_timing(s) {
            if st < sp {
                break (st, sp);
            }
        }
    };

    let mut text: Option<String> = None;
    loop {
        let s = txt.get_line();
        match s {
            None | Some("") => {
                return Ok(Subtitle { start, stop, text });
            }
            Some(line) => {
                let buf = text.get_or_insert_with(String::new);
                buf.push_str(line);
                buf.push('\n');
            }
        }
    }
}

struct SccRate {
    val: u32,
    rate: VlcRational,
    drop_allowed: bool,
}

const SCC_FRAMERATES: &[SccRate] = &[
    SccRate {
        val: 2398,
        rate: VlcRational::new(24000, 1001),
        drop_allowed: false,
    },
    SccRate {
        val: 2400,
        rate: VlcRational::new(24, 1),
        drop_allowed: false,
    },
    SccRate {
        val: 2500,
        rate: VlcRational::new(25, 1),
        drop_allowed: false,
    },
    SccRate {
        val: 2997,
        rate: VlcRational::new(30000, 1001),
        drop_allowed: true,
    },
    SccRate {
        val: 3000,
        rate: VlcRational::new(30, 1),
        drop_allowed: false,
    },
    SccRate {
        val: 5000,
        rate: VlcRational::new(50, 1),
        drop_allowed: false,
    },
    SccRate {
        val: 5994,
        rate: VlcRational::new(60000, 1001),
        drop_allowed: true,
    },
    SccRate {
        val: 6000,
        rate: VlcRational::new(60, 1),
        drop_allowed: false,
    },
];

/// Parses a Scenarist Closed Caption (SCC) cue (`ParseSCC`).
pub fn parse_scc(
    original_fps: &mut f32,
    _props: &mut SubsProperties,
    txt: &mut TextLines,
    _idx: usize,
) -> VlcResult<Subtitle> {
    let mut rate_idx = 3usize;
    if *original_fps > 1.0 {
        let target = (*original_fps * 100.0) as u32;
        if let Some(i) = SCC_FRAMERATES.iter().position(|r| r.val == target) {
            rate_idx = i;
        }
    }
    let p_rate = &SCC_FRAMERATES[rate_idx];

    loop {
        let line = txt
            .get_line()
            .ok_or_else(|| VlcError::Generic("eof".to_string()))?;

        let mut sc = Scanner::new(line);
        let (Some(h), true, Some(m), true, Some(s), Some(c), Some(f)) = (
            sc.parse_u32(),
            sc.lit(":"),
            sc.parse_u32(),
            sc.lit(":"),
            sc.parse_u32(),
            sc.any_char(),
            sc.parse_u32(),
        ) else {
            continue;
        };
        if c != b':' && c != b';' {
            continue;
        }

        let mut i_frames = (h as i64) * 3600 + (m as i64) * 60 + (s as i64);
        if c == b';' && p_rate.drop_allowed {
            let i_mins = h * 60 + m;
            let next_rate = &SCC_FRAMERATES[rate_idx + 1];
            i_frames = i_frames * (next_rate.rate.num as i64) + (f as i64)
                - ((next_rate.rate.den as i64) * 2 * ((i_mins - i_mins % 10) as i64));
        } else {
            i_frames = i_frames * (SCC_FRAMERATES[3].rate.num as i64)
                / (SCC_FRAMERATES[3].rate.den as i64)
                + (f as i64);
        }

        let start = VLC_TICK_0
            + vlc_tick_from_sec(i_frames) * (p_rate.rate.den as i64) / (p_rate.rate.num as i64);

        let delim_pos = line.find('\t').or_else(|| line.find(' '));
        let Some(pos) = delim_pos else {
            continue;
        };
        let payload = &line[pos + 1..];
        if payload.is_empty() {
            continue;
        }

        return Ok(Subtitle {
            start,
            stop: -1,
            text: Some(payload.to_string()),
        });
    }
}

/// Extracts language substring from `PATH/filename.LANG.ext` or `PATH/Subs/x_LANG.ext`
/// (`get_language_from_url`).
pub fn get_language_from_url(urlstr: &str) -> Option<String> {
    let path = extract_url_path(urlstr)?;
    let slash_pos = path.rfind('/')?;
    let raw_filename = &path[slash_pos + 1..];
    let decoded_filename = uri_decode_duplicate(raw_filename)?;
    let ext_pos = decoded_filename.rfind('.')?;
    let prefix = &decoded_filename[..ext_pos];
    let lang_sep = prefix.rfind('.').or_else(|| prefix.rfind('_'))?;
    Some(prefix[lang_sep + 1..].to_string())
}

fn extract_url_path(urlstr: &str) -> Option<&str> {
    let no_frag = urlstr.split('#').next().unwrap_or(urlstr);
    let no_query = no_frag.split('?').next().unwrap_or(no_frag);
    if let Some(scheme_end) = no_query.find("://") {
        let after_scheme = &no_query[scheme_end + 3..];
        if let Some(slash) = after_scheme.find('/') {
            Some(&after_scheme[slash..])
        } else {
            None
        }
    } else {
        Some(no_query)
    }
}

fn uri_decode_duplicate(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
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
    String::from_utf8(out).ok()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_subtitle_parse_subrip_timing_value() {
        let success_cases = [
            ("0:0:0,0", VLC_TICK_0),
            ("0:0:0.0", VLC_TICK_0),
            ("0:0:0", VLC_TICK_0),
        ];
        for (input, expected) in success_cases {
            let val = subtitle_parse_subrip_timing_value(input, input.len())
                .expect("expected valid SubRip timing");
            assert_eq!(val, expected);
        }

        let sized_cases = [
            ("0:0:0,1", VLC_TICK_0, "0:0:0".len()),
            ("0:0:0.1", VLC_TICK_0, "0:0:0".len()),
        ];
        for (input, expected, len) in sized_cases {
            let val = subtitle_parse_subrip_timing_value(input, len)
                .expect("expected valid sized SubRip timing");
            assert_eq!(val, expected);
        }

        for fail in ["0:0", "0"] {
            assert!(subtitle_parse_subrip_timing_value(fail, fail.len()).is_err());
        }
    }

    #[test]
    fn test_subtitle_parse_subrip_timing() {
        let success_cases = [
            ("0:0:0,0 --> 0:0:0,0", VLC_TICK_0, VLC_TICK_0),
            ("0:0:0.0 --> 0:0:0.0", VLC_TICK_0, VLC_TICK_0),
            ("0:0:0   --> 0:0:0", VLC_TICK_0, VLC_TICK_0),
            ("0:0:0.0\t-->\t0:0:0", VLC_TICK_0, VLC_TICK_0),
        ];
        for (input, exp_l, exp_r) in success_cases {
            let (l, r) =
                subtitle_parse_subrip_timing(input).expect("expected valid timing range");
            assert_eq!(l, exp_l);
            assert_eq!(r, exp_r);
        }

        for fail in [
            "0:0 --> 0:0",
            "0:0 --> 0:0:0,0",
            "0:0:0,0 --> 0:0",
            "0 -> 0",
        ] {
            assert!(subtitle_parse_subrip_timing(fail).is_err());
        }
    }

    #[test]
    fn test_subtitle_get_language_from_url() {
        let language = get_language_from_url("file:///tmp/Example_%5BSubtitle%5D.srt");
        assert_eq!(language.as_deref(), Some("[Subtitle]"));
        assert_eq!(
            get_language_from_url("file:///movies/film.en.srt").as_deref(),
            Some("en")
        );
    }

    #[test]
    fn test_demuxer_open_srt_with_bom_and_control() {
        let srt = "\u{FEFF}1\n00:00:01,000 --> 00:00:02,500\nHello\nWorld\n\n2\n00:00:03,000 --> 00:00:04,000\nSecond\n";
        let opts = SubtitleOpenOptions {
            force: true,
            url: Some("file:///subs/movie.fr.srt".to_string()),
            ..Default::default()
        };
        let mut demux = SubtitleDemuxer::open(srt.as_bytes(), &opts).expect("open SRT");
        assert_eq!(demux.props.sub_type, SubtitleType::SubRip);
        assert_eq!(demux.es_format.codec, VLC_CODEC_SUBT);
        assert_eq!(demux.es_format.language.as_deref(), Some("fr"));
        assert_eq!(demux.subtitles.len(), 2);
        assert_eq!(demux.subtitles[0].text.as_deref(), Some("Hello\nWorld"));

        demux.control(DemuxControl::SetTime(VLC_TICK_0 + vlc_tick_from_sec(1)))
            .expect("seek");
        let step = demux.demux();
        assert_eq!(step.status, DemuxStatus::Success);
        assert_eq!(step.frames.len(), 1);
        assert_eq!(step.frames[0].data, b"Hello\nWorld\0");
        assert_eq!(step.frames[0].length, vlc_tick_from_ms(1500));
    }

    #[test]
    fn test_microdvd_fps_override_and_scc_eia608() {
        let mdvd = "{1}{1}25.000\n{25}{50}Line1|Line2\n";
        let demux = SubtitleDemuxer::open(
            mdvd.as_bytes(),
            &SubtitleOpenOptions {
                force: true,
                ..Default::default()
            },
        )
        .expect("open MicroDVD");
        assert_eq!(demux.props.sub_type, SubtitleType::MicroDvd);
        assert_eq!(demux.props.microsec_per_frame, vlc_tick_from_ms(40));
        assert_eq!(demux.subtitles.len(), 1);
        assert_eq!(demux.subtitles[0].text.as_deref(), Some("Line1\nLine2"));
        assert_eq!(demux.subtitles[0].start, VLC_TICK_0 + vlc_tick_from_sec(1));

        let scc = "Scenarist_SCC V1.0\n\n00:00:01;00\t9420 94ae\n";
        let mut scc_demux = SubtitleDemuxer::open(
            scc.as_bytes(),
            &SubtitleOpenOptions {
                force: true,
                ..Default::default()
            },
        )
        .expect("open SCC");
        assert_eq!(scc_demux.props.sub_type, SubtitleType::Scc);
        assert_eq!(scc_demux.es_format.codec, VLC_CODEC_CEA608);
        assert_eq!(scc_demux.es_format.cc_reorder_depth, Some(-1));
        scc_demux
            .control(DemuxControl::SetTime(vlc_tick_from_sec(2)))
            .expect("seek");
        let out = scc_demux.demux();
        assert_eq!(out.status, DemuxStatus::Eof);
        assert_eq!(out.frames.len(), 1);
        assert_eq!(out.frames[0].data, vec![0xFC, 0x94, 0x20, 0xFC, 0x94, 0xAE]);
    }

    #[test]
    fn test_subrip_blank_lines_and_fixed_timing_parsers() {
        // SubRip with internal blank line inside cue 1 and trailing blank lines before EOF.
        let srt = "1\n00:00:01,250 --> 00:00:03,750\nLine A\n\nStill cue 1\n\n2\n00:00:05.500 --> 00:00:06.000\nCue 2\n\n\n";
        let demux = SubtitleDemuxer::open(
            srt.as_bytes(),
            &SubtitleOpenOptions {
                force: true,
                ..Default::default()
            },
        )
        .expect("open SRT with internal blank line");
        assert_eq!(demux.subtitles.len(), 2);
        assert_eq!(
            demux.subtitles[0].start,
            VLC_TICK_0 + vlc_tick_from_sec(1) + vlc_tick_from_ms(250)
        );
        assert_eq!(
            demux.subtitles[0].stop,
            VLC_TICK_0 + vlc_tick_from_sec(3) + vlc_tick_from_ms(750)
        );
        assert_eq!(
            demux.subtitles[0].text.as_deref(),
            Some("Line A\n\nStill cue 1")
        );
        assert_eq!(
            demux.subtitles[1].start,
            VLC_TICK_0 + vlc_tick_from_sec(5) + vlc_tick_from_ms(500)
        );
        assert_eq!(demux.subtitles[1].text.as_deref(), Some("Cue 2"));

        // SubViewer timing and [br] replacement.
        let subviewer =
            "[INFORMATION]\n00:00:01.250,00:00:02.750\nFirst[br]Second\n\n00:00:04.000,00:00:05.000\nThird\n";
        let sv_demux = SubtitleDemuxer::open(
            subviewer.as_bytes(),
            &SubtitleOpenOptions {
                force: true,
                ..Default::default()
            },
        )
        .expect("open SubViewer");
        assert_eq!(sv_demux.props.sub_type, SubtitleType::SubViewer);
        assert_eq!(sv_demux.subtitles.len(), 2);
        assert_eq!(
            sv_demux.subtitles[0].start,
            VLC_TICK_0 + vlc_tick_from_sec(1) + vlc_tick_from_ms(250)
        );
        assert_eq!(
            sv_demux.subtitles[0].stop,
            VLC_TICK_0 + vlc_tick_from_sec(2) + vlc_tick_from_ms(750)
        );
        assert_eq!(sv_demux.subtitles[0].text.as_deref(), Some("First\nSecond"));

        // ASS dialogue centiseconds and language extraction.
        let ass = "[Script Info]\nScriptType: v4.00+\nLanguage: en\n[Events]\nDialogue: 2,0:00:01.25,0:00:03.50,Default,,0,0,0,,Hello ASS\n";
        let ass_demux = SubtitleDemuxer::open(
            ass.as_bytes(),
            &SubtitleOpenOptions {
                force: true,
                ..Default::default()
            },
        )
        .expect("open ASS");
        assert_eq!(ass_demux.props.sub_type, SubtitleType::Ass);
        assert_eq!(ass_demux.es_format.codec, VLC_CODEC_SSA);
        assert_eq!(ass_demux.es_format.language.as_deref(), Some("en"));
        assert_eq!(ass_demux.subtitles.len(), 1);
        assert_eq!(
            ass_demux.subtitles[0].start,
            VLC_TICK_0 + vlc_tick_from_sec(1) + vlc_tick_from_ms(250)
        );
        assert_eq!(
            ass_demux.subtitles[0].stop,
            VLC_TICK_0 + vlc_tick_from_sec(3) + vlc_tick_from_ms(500)
        );

        // DVDSubtitle centiseconds.
        let dvd = "{T 00:00:02:50\nHello DVD\n}\n";
        let dvd_demux = SubtitleDemuxer::open(
            dvd.as_bytes(),
            &SubtitleOpenOptions {
                force: true,
                ..Default::default()
            },
        )
        .expect("open DVDSubtitle");
        assert_eq!(dvd_demux.props.sub_type, SubtitleType::DvdSubtitle);
        assert_eq!(dvd_demux.subtitles.len(), 1);
        assert_eq!(
            dvd_demux.subtitles[0].start,
            VLC_TICK_0 + vlc_tick_from_sec(2) + vlc_tick_from_ms(500)
        );

        // RealText timestamp formats.
        assert_eq!(
            parse_real_time("1:02:03.45"),
            VLC_TICK_0 + vlc_tick_from_hms(1, 2, 3) + vlc_tick_from_ms(450)
        );
        assert_eq!(
            parse_real_time("02:03.45"),
            VLC_TICK_0 + vlc_tick_from_hms(0, 2, 3) + vlc_tick_from_ms(450)
        );
        assert_eq!(
            parse_real_time("03.45"),
            VLC_TICK_0 + vlc_tick_from_sec(3) + vlc_tick_from_ms(450)
        );
        assert_eq!(
            parse_real_time("02:03"),
            VLC_TICK_0 + vlc_tick_from_hms(0, 2, 3)
        );
        assert_eq!(parse_real_time("12"), VLC_TICK_0 + vlc_tick_from_sec(12));
        assert_eq!(parse_real_time(""), VLC_TICK_0);
        assert_eq!(parse_real_time("invalid"), VLC_TICK_MIN);
    }
}
