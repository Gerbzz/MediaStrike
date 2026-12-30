//! Pure-Rust port of `videolan/vlc` `modules/codec/webvtt/webvtt.h` (WebVTT shared
//! atom constants, header/cue types, timestamp scanner, and text parser state machine).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/codec/webvtt/webvtt.h`
//! - Copyright (C) 2017 VideoLabs, VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`) /
//!   GNU General Public License v2.0 or later (`GPL-2.0-or-later`).

#[allow(unused_imports)]
use crate::prelude::*;

/// ISOBMFF WebVTT cue identifier box (`'iden'`).
pub const ATOM_IDEN: VlcFourcc = VlcFourcc::from_bytes(*b"iden");
/// ISOBMFF WebVTT cue payload box (`'payl'`).
pub const ATOM_PAYL: VlcFourcc = VlcFourcc::from_bytes(*b"payl");
/// ISOBMFF WebVTT cue settings box (`'sttg'`).
pub const ATOM_STTG: VlcFourcc = VlcFourcc::from_bytes(*b"sttg");
/// ISOBMFF WebVTT cue container box (`'vttc'`).
pub const ATOM_VTTC: VlcFourcc = VlcFourcc::from_bytes(*b"vttc");
/// ISOBMFF WebVTT empty cue box (`'vtte'`).
pub const ATOM_VTTE: VlcFourcc = VlcFourcc::from_bytes(*b"vtte");
/// ISOBMFF WebVTT additional text box (`'vttx'`).
pub const ATOM_VTTX: VlcFourcc = VlcFourcc::from_bytes(*b"vttx");

/// C-compatible alias for [`ATOM_IDEN`].
#[allow(non_upper_case_globals)]
pub const ATOM_iden: VlcFourcc = ATOM_IDEN;
/// C-compatible alias for [`ATOM_PAYL`].
#[allow(non_upper_case_globals)]
pub const ATOM_payl: VlcFourcc = ATOM_PAYL;
/// C-compatible alias for [`ATOM_STTG`].
#[allow(non_upper_case_globals)]
pub const ATOM_sttg: VlcFourcc = ATOM_STTG;
/// C-compatible alias for [`ATOM_VTTC`].
#[allow(non_upper_case_globals)]
pub const ATOM_vttc: VlcFourcc = ATOM_VTTC;
/// C-compatible alias for [`ATOM_VTTE`].
#[allow(non_upper_case_globals)]
pub const ATOM_vtte: VlcFourcc = ATOM_VTTE;
/// C-compatible alias for [`ATOM_VTTX`].
#[allow(non_upper_case_globals)]
pub const ATOM_vttx: VlcFourcc = ATOM_VTTX;

/// WebVTT module roles declared in `modules/codec/webvtt/webvtt.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WebvttModuleRole {
    /// SPU decoder (`webvtt_OpenDecoder` / `webvtt_CloseDecoder`).
    Decoder,
    /// File demuxer (`webvtt_OpenDemux` / `webvtt_CloseDemux`).
    Demux,
    /// Stream demuxer (`webvtt_OpenDemuxStream` / `webvtt_CloseDemux`).
    DemuxStream,
    /// SPU encoder (`webvtt_OpenEncoder`, gated on `ENABLE_SOUT` upstream).
    Encoder,
    /// Raw WebVTT stream-output muxer (`webvtt_OpenMuxer` / `webvtt_CloseMuxer`).
    Muxer,
}

impl WebvttModuleRole {
    /// Returns the VLC capability string associated with this WebVTT submodule.
    pub const fn capability(self) -> &'static str {
        match self {
            Self::Decoder => "spu decoder",
            Self::Demux | Self::DemuxStream => "demux",
            Self::Encoder => "spu encoder",
            Self::Muxer => "sout mux",
        }
    }

    /// Returns the VLC priority score associated with this WebVTT submodule.
    pub const fn priority(self) -> i32 {
        match self {
            Self::Decoder => 10,
            Self::Demux => 11,
            Self::DemuxStream => 0,
            Self::Encoder => 101,
            Self::Muxer => 0,
        }
    }
}

/// WebVTT header block kind (`enum webvtt_header_line_e`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WebvttHeaderLine {
    /// `STYLE` header block (`WEBVTT_HEADER_STYLE = 1`).
    Style = 1,
    /// `REGION` header block (`WEBVTT_HEADER_REGION = 2`).
    Region = 2,
}

/// C-compatible alias for [`WebvttHeaderLine`].
#[allow(non_camel_case_types)]
pub type webvtt_header_line_e = WebvttHeaderLine;

/// C-compatible constant for [`WebvttHeaderLine::Style`].
pub const WEBVTT_HEADER_STYLE: WebvttHeaderLine = WebvttHeaderLine::Style;
/// C-compatible constant for [`WebvttHeaderLine::Region`].
pub const WEBVTT_HEADER_REGION: WebvttHeaderLine = WebvttHeaderLine::Region;

impl WebvttHeaderLine {
    /// Returns the numeric discriminant matching `enum webvtt_header_line_e`.
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Converts a raw discriminant into [`WebvttHeaderLine`], returning `None` if unknown.
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            1 => Some(Self::Style),
            2 => Some(Self::Region),
            _ => None,
        }
    }
}

impl TryFrom<u8> for WebvttHeaderLine {
    type Error = VlcError;

    fn try_from(value: u8) -> VlcResult<Self> {
        Self::from_u8(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown WebVTT header line discriminant: {value}"))
        })
    }
}

/// Parsed WebVTT cue descriptor (`webvtt_cue_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WebvttCue {
    /// Cue start timestamp in VLC ticks (`i_start`).
    pub i_start: VlcTick,
    /// Cue stop timestamp in VLC ticks (`i_stop`).
    pub i_stop: VlcTick,
    /// Optional cue identifier line (`psz_id`).
    pub psz_id: Option<String>,
    /// Cue payload text (`psz_text`).
    pub psz_text: Option<String>,
    /// Optional raw cue settings/attributes string (`psz_attrs`).
    pub psz_attrs: Option<String>,
}

/// C-compatible alias for [`WebvttCue`].
#[allow(non_camel_case_types)]
pub type webvtt_cue_t = WebvttCue;

impl Default for WebvttCue {
    fn default() -> Self {
        Self::new()
    }
}

impl WebvttCue {
    /// Creates a zero-initialized [`WebvttCue`] matching `webvtt_cue_Init`.
    pub const fn new() -> Self {
        Self {
            i_start: VLC_TICK_INVALID,
            i_stop: VLC_TICK_INVALID,
            psz_id: None,
            psz_text: None,
            psz_attrs: None,
        }
    }

    /// Resets all cue fields to zero/empty (`webvtt_cue_Init`).
    pub fn init(&mut self) {
        *self = Self::new();
    }

    /// Releases owned cue strings and resets timings (`webvtt_cue_Clean`).
    pub fn clean(&mut self) {
        self.psz_attrs = None;
        self.psz_text = None;
        self.psz_id = None;
        self.i_start = VLC_TICK_INVALID;
        self.i_stop = VLC_TICK_INVALID;
    }

    /// Returns the cue duration in ticks when `i_stop >= i_start`.
    pub fn duration(&self) -> Option<VlcTick> {
        (self.i_stop >= self.i_start).then(|| self.i_stop - self.i_start)
    }
}

/// Initializes a [`WebvttCue`] (`webvtt_cue_Init`).
#[inline]
pub fn webvtt_cue_init(cue: &mut WebvttCue) {
    cue.init();
}

/// Cleans a [`WebvttCue`] (`webvtt_cue_Clean`).
#[inline]
pub fn webvtt_cue_clean(cue: &mut WebvttCue) {
    cue.clean();
}

/// Callback interface used by [`WebvttTextParser`] (`webvtt_text_parser_New` callbacks).
pub trait WebvttTextParserCallbacks {
    /// Called when the parser begins a new cue (`pf_get_cue`).
    ///
    /// Returning `None` matches passing `NULL` for `pf_get_cue` in C (cues are ignored).
    fn get_cue(&mut self) -> Option<WebvttCue> {
        None
    }

    /// Called when a cue is completed (`pf_cue_done`).
    fn cue_done(&mut self, _cue: WebvttCue) {}

    /// Called for `STYLE` and `REGION` header lines (`pf_header`).
    ///
    /// `is_new` is `true` for the opening keyword line and `false` for subsequent lines
    /// in the block until the terminating blank line.
    fn header(&mut self, _kind: WebvttHeaderLine, _is_new: bool, _line: &str) {}
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum WebvttSection {
    Undefined,
    Style,
    Region,
    Note,
    Cues,
}

/// Incremental line-oriented WebVTT text parser (`webvtt_text_parser_t`).
#[derive(Debug, Clone)]
pub struct WebvttTextParser<C: WebvttTextParserCallbacks> {
    section: WebvttSection,
    reads: [Option<String>; 3],
    cue: Option<WebvttCue>,
    callbacks: C,
}

/// C-compatible alias for [`WebvttTextParser`].
#[allow(non_camel_case_types)]
pub type webvtt_text_parser_t<C> = WebvttTextParser<C>;

impl<C: WebvttTextParserCallbacks> WebvttTextParser<C> {
    /// Creates a new parser with the supplied callback handler (`webvtt_text_parser_New`).
    pub fn new(callbacks: C) -> Self {
        Self {
            section: WebvttSection::Undefined,
            reads: [None, None, None],
            cue: None,
            callbacks,
        }
    }

    /// Feeds one line (without trailing `\r`/`\n`), or `None` at EOF to flush any active cue
    /// (`webvtt_text_parser_Feed`).
    pub fn feed(&mut self, line: Option<&str>) {
        let Some(line) = line else {
            if let Some(cue) = self.cue.take() {
                self.callbacks.cue_done(cue);
            }
            return;
        };

        self.reads[0] = self.reads[1].take();
        self.reads[1] = self.reads[2].take();
        self.reads[2] = Some(line.to_owned());

        if self.section == WebvttSection::Undefined {
            if keyword_match(line, "\u{FEFF}WEBVTT") || keyword_match(line, "WEBVTT") {
                self.section = WebvttSection::Undefined;
                if let Some(cue) = self.cue.take() {
                    self.callbacks.cue_done(cue);
                }
                return;
            } else if keyword_match(line, "STYLE") {
                self.section = WebvttSection::Style;
                self.callbacks.header(WebvttHeaderLine::Style, true, line);
                return;
            } else if keyword_match(line, "REGION") {
                self.section = WebvttSection::Region;
                self.callbacks.header(WebvttHeaderLine::Region, true, line);
                return;
            } else if keyword_match(line, "NOTE") {
                self.section = WebvttSection::Note;
                return;
            } else if !line.is_empty() {
                self.section = WebvttSection::Cues;
            }
        }

        match self.section {
            WebvttSection::Cues => {
                if let Some(cue) = self.cue.as_mut() {
                    if line.is_empty() {
                        if let Some(done) = self.cue.take() {
                            self.callbacks.cue_done(done);
                        }
                    } else {
                        match cue.psz_text.as_mut() {
                            Some(text) => {
                                text.push('\n');
                                text.push_str(line);
                            }
                            None => {
                                cue.psz_text = Some(line.to_owned());
                            }
                        }
                        return;
                    }
                }

                let Some(timing_line) = self.reads[1].as_deref() else {
                    return;
                };

                if let Some(split_idx) = timing_line.find(" --> ") {
                    let after_arrow = &timing_line[split_idx + 5..];
                    if let (Some(i_start), Some(i_stop)) =
                        (webvtt_scan_time(timing_line), webvtt_scan_time(after_arrow))
                    {
                        if i_start <= i_stop {
                            let attrs = after_arrow
                                .get(5..)
                                .and_then(|s| s.find(' ').map(|idx| s[idx..].to_owned()));
                            if let Some(mut cue) = self.callbacks.get_cue() {
                                cue.psz_attrs = attrs;
                                cue.psz_id = self.reads[0].take();
                                cue.psz_text = self.reads[2].take();
                                cue.i_start = i_start;
                                cue.i_stop = i_stop;
                                self.cue = Some(cue);
                            }
                        }
                    }
                }
            }
            WebvttSection::Style => {
                self.callbacks.header(WebvttHeaderLine::Style, false, line);
                if line.is_empty() {
                    self.section = WebvttSection::Undefined;
                }
            }
            WebvttSection::Region => {
                self.callbacks.header(WebvttHeaderLine::Region, false, line);
                if line.is_empty() {
                    self.section = WebvttSection::Undefined;
                }
            }
            WebvttSection::Note => {
                if line.is_empty() {
                    self.section = WebvttSection::Undefined;
                }
            }
            WebvttSection::Undefined => {}
        }
    }

    /// Flushes any pending cue (`feed(None)`).
    pub fn finish(&mut self) {
        self.feed(None);
    }

    /// Returns a shared reference to the callback handler.
    pub fn callbacks(&self) -> &C {
        &self.callbacks
    }

    /// Returns a mutable reference to the callback handler.
    pub fn callbacks_mut(&mut self) -> &mut C {
        &mut self.callbacks
    }

    /// Consumes the parser and returns its callback handler (`webvtt_text_parser_Delete` + unwrap).
    pub fn into_inner(self) -> C {
        self.callbacks
    }
}

/// Parses a WebVTT timestamp (`MM:SS.mmm` or `H+:MM:SS.mmm`) at the start of `input`
/// into a [`VlcTick`] (`webvtt_scan_time`).
///
/// Matches VLC's `webvtt_scan_time` semantics by stopping after the millisecond digits so
/// trailing `" --> ..."` or cue settings on the same slice are permitted.
pub fn webvtt_scan_time(input: &str) -> Option<VlcTick> {
    let s = input.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let bytes = s.as_bytes();
    let (first_val, first_len) = parse_uint_digits(bytes, usize::MAX)?;
    if bytes.get(first_len) != Some(&b':') {
        return None;
    }

    let rest1 = &bytes[first_len + 1..];
    let (second_val, second_len) = parse_uint_digits(rest1, 2)?;
    let after_second = &rest1[second_len..];

    match after_second.first().copied() {
        Some(b'.') if first_len <= 2 => {
            let (ms, _) = parse_uint_digits(&after_second[1..], 3)?;
            make_time(0, first_val, second_val, ms)
        }
        Some(b':') => {
            let rest2 = &after_second[1..];
            let (third_val, third_len) = parse_uint_digits(rest2, 2)?;
            if rest2.get(third_len) != Some(&b'.') {
                return None;
            }
            let (ms, _) = parse_uint_digits(&rest2[third_len + 1..], 3)?;
            make_time(first_val, second_val, third_val, ms)
        }
        _ => None,
    }
}

fn keyword_match(line: &str, keyword: &str) -> bool {
    match line.strip_prefix(keyword) {
        Some(rest) => rest.is_empty() || rest.as_bytes()[0].is_ascii_whitespace(),
        None => false,
    }
}

fn parse_uint_digits(bytes: &[u8], max_digits: usize) -> Option<(i64, usize)> {
    let mut val: i64 = 0;
    let mut len: usize = 0;
    let limit = max_digits.min(bytes.len());
    while len < limit {
        let b = bytes[len];
        if !b.is_ascii_digit() {
            break;
        }
        val = val.checked_mul(10)?.checked_add((b - b'0') as i64)?;
        len += 1;
    }
    (len > 0).then_some((val, len))
}

fn make_time(hours: i64, minutes: i64, seconds: i64, millis: i64) -> Option<VlcTick> {
    let total_secs = hours
        .checked_mul(3600)?
        .checked_add(minutes.checked_mul(60)?)?
        .checked_add(seconds)?;
    let sec_ticks = total_secs.checked_mul(CLOCK_FREQ)?;
    let ms_ticks = millis.checked_mul(CLOCK_FREQ / 1_000)?;
    sec_ticks.checked_add(ms_ticks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct TestCollector {
        cues: Vec<WebvttCue>,
        headers: Vec<(WebvttHeaderLine, bool, String)>,
    }

    impl WebvttTextParserCallbacks for TestCollector {
        fn get_cue(&mut self) -> Option<WebvttCue> {
            Some(WebvttCue::new())
        }

        fn cue_done(&mut self, cue: WebvttCue) {
            self.cues.push(cue);
        }

        fn header(&mut self, kind: WebvttHeaderLine, is_new: bool, line: &str) {
            self.headers.push((kind, is_new, line.to_owned()));
        }
    }

    #[test]
    fn atom_fourccs_and_header_enum() {
        assert_eq!(ATOM_IDEN.to_bytes(), *b"iden");
        assert_eq!(ATOM_PAYL.to_bytes(), *b"payl");
        assert_eq!(ATOM_STTG.to_bytes(), *b"sttg");
        assert_eq!(ATOM_VTTC.to_bytes(), *b"vttc");
        assert_eq!(ATOM_VTTE.to_bytes(), *b"vtte");
        assert_eq!(ATOM_VTTX.to_bytes(), *b"vttx");

        assert_eq!(WebvttHeaderLine::try_from(1), Ok(WEBVTT_HEADER_STYLE));
        assert_eq!(WebvttHeaderLine::try_from(2), Ok(WEBVTT_HEADER_REGION));
        assert!(WebvttHeaderLine::try_from(0).is_err());
    }

    #[test]
    fn scan_time_mm_ss_and_hh_mm_ss() {
        assert_eq!(
            webvtt_scan_time("01:02.345 --> 01:05.000"),
            Some(vlc_tick_from_sec(62) + vlc_tick_from_ms(345))
        );
        assert_eq!(
            webvtt_scan_time("  100:02:03.004 align:start"),
            Some(vlc_tick_from_sec(100 * 3600 + 2 * 60 + 3) + vlc_tick_from_ms(4))
        );
        assert_eq!(webvtt_scan_time("100:02.345"), None);
        assert_eq!(webvtt_scan_time("-01:02.345"), None);
        assert_eq!(webvtt_scan_time("invalid"), None);
    }

    #[test]
    fn cue_init_clean_and_duration() {
        let mut cue = WebvttCue {
            i_start: vlc_tick_from_sec(10),
            i_stop: vlc_tick_from_sec(15),
            psz_id: Some("cue-1".into()),
            psz_text: Some("hello".into()),
            psz_attrs: Some(" align:start".into()),
        };
        assert_eq!(cue.duration(), Some(vlc_tick_from_sec(5)));
        webvtt_cue_clean(&mut cue);
        assert_eq!(cue, WebvttCue::new());
        webvtt_cue_init(&mut cue);
        assert_eq!(cue.i_start, VLC_TICK_INVALID);
    }

    #[test]
    fn text_parser_headers_notes_and_cues() {
        let mut parser = WebvttTextParser::new(TestCollector::default());
        let lines = [
            "\u{FEFF}WEBVTT",
            "",
            "REGION",
            "id:r1",
            "",
            "STYLE",
            "::cue { color: white; }",
            "",
            "NOTE ignored comment",
            "still ignored",
            "",
            "cue-1",
            "00:01.000 --> 00:04.500 align:start",
            "Line one",
            "Line two",
        ];
        for line in lines {
            parser.feed(Some(line));
        }
        parser.finish();

        let collector = parser.into_inner();
        assert_eq!(collector.headers.len(), 6);
        assert_eq!(
            collector.headers[0],
            (WEBVTT_HEADER_REGION, true, "REGION".into())
        );
        assert_eq!(
            collector.headers[3],
            (WEBVTT_HEADER_STYLE, true, "STYLE".into())
        );
        assert_eq!(collector.cues.len(), 1);
        let cue = &collector.cues[0];
        assert_eq!(cue.i_start, vlc_tick_from_sec(1));
        assert_eq!(cue.i_stop, vlc_tick_from_sec(4) + vlc_tick_from_ms(500));
        assert_eq!(cue.psz_id.as_deref(), Some("cue-1"));
        assert_eq!(cue.psz_text.as_deref(), Some("Line one\nLine two"));
        assert_eq!(cue.psz_attrs.as_deref(), Some(" align:start"));
    }
}
