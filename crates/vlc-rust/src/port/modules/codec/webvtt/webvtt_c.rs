//! Pure-Rust port of `videolan/vlc` `modules/codec/webvtt/webvtt.c`.
//!
//! Upstream source: `modules/codec/webvtt/webvtt.c` (~292 LOC).
//! Copyright (C) 2017 VideoLabs, VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use crate::prelude::*;

/// Header section kinds emitted by [`WebvttTextParser`], matching `enum webvtt_header_line_e`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum WebvttHeaderLine {
    Style = 1,
    Region = 2,
}

/// Active parser section state inside `webvtt_text_parser_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum WebvttSection {
    Undefined = 0,
    Style = 1,
    Region = 2,
    Note = 3,
    Cues = 4,
}

/// Metadata descriptor mirroring `vlc_module_begin () ... vlc_module_end ()` in `webvtt.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct WebvttModuleDescriptor {
    pub capability: &'static str,
    pub score: i32,
    pub shortname: Option<&'static str>,
    pub description: &'static str,
    pub subcategory: &'static str,
    pub shortcuts: &'static [&'static str],
    pub sout_only: bool,
}

/// Module/submodule descriptors declared by `modules/codec/webvtt/webvtt.c`.
pub const WEBVTT_MODULE_DESCRIPTORS: &[WebvttModuleDescriptor] = &[
    WebvttModuleDescriptor {
        capability: "spu decoder",
        score: 10,
        shortname: Some("WEBVTT decoder"),
        description: "WEBVTT subtitles decoder",
        subcategory: "SUBCAT_INPUT_SCODEC",
        shortcuts: &[],
        sout_only: false,
    },
    WebvttModuleDescriptor {
        capability: "demux",
        score: 11,
        shortname: Some("WEBVTT"),
        description: "WEBVTT subtitles parser",
        subcategory: "SUBCAT_INPUT_DEMUX",
        shortcuts: &["webvtt"],
        sout_only: false,
    },
    WebvttModuleDescriptor {
        capability: "demux",
        score: 0,
        shortname: Some("WEBVTT"),
        description: "WEBVTT subtitles parser",
        subcategory: "SUBCAT_INPUT_DEMUX",
        shortcuts: &["webvttstream"],
        sout_only: false,
    },
    WebvttModuleDescriptor {
        capability: "spu encoder",
        score: 101,
        shortname: None,
        description: "WEBVTT text encoder",
        subcategory: "SUBCAT_INPUT_SCODEC",
        shortcuts: &[],
        sout_only: true,
    },
    WebvttModuleDescriptor {
        capability: "sout mux",
        score: 0,
        shortname: None,
        description: "Raw WebVTT muxer",
        subcategory: "SUBCAT_SOUT_MUX",
        shortcuts: &["webvtt", "rawvtt"],
        sout_only: true,
    },
];

/// Parsed WebVTT cue (`webvtt_cue_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WebvttCue {
    pub i_start: VlcTick,
    pub i_stop: VlcTick,
    pub psz_id: Option<String>,
    pub psz_text: Option<String>,
    pub psz_attrs: Option<String>,
}

impl Default for WebvttCue {
    fn default() -> Self {
        Self {
            i_start: VLC_TICK_INVALID,
            i_stop: VLC_TICK_INVALID,
            psz_id: None,
            psz_text: None,
            psz_attrs: None,
        }
    }
}

impl WebvttCue {
    /// Initializes an empty cue (`webvtt_cue_Init`).
    pub fn init() -> Self {
        Self::default()
    }

    /// Resets cue fields and releases strings (`webvtt_cue_Clean`).
    pub fn clean(&mut self) {
        self.i_start = VLC_TICK_INVALID;
        self.i_stop = VLC_TICK_INVALID;
        self.psz_attrs = None;
        self.psz_text = None;
        self.psz_id = None;
    }
}

/// Callback interface matching `pf_get_cue`, `pf_cue_done`, and `pf_header` in `webvtt_text_parser_New`.
pub trait WebvttParserCallbacks {
    /// Requests a new cue to populate (`pf_get_cue`). Return `None` when cue data is not needed.
    fn get_cue(&mut self) -> Option<WebvttCue>;

    /// Invoked when the current cue is complete (`pf_cue_done`).
    fn cue_done(&mut self, cue: WebvttCue);

    /// Invoked for `STYLE` and `REGION` header lines (`pf_header`).
    fn header(&mut self, kind: WebvttHeaderLine, is_new: bool, line: &str);
}

/// Default collecting callback implementation for convenient pure-Rust parsing.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct WebvttCollector {
    pub cues: Vec<WebvttCue>,
    pub headers: Vec<(WebvttHeaderLine, bool, String)>,
}

impl WebvttParserCallbacks for WebvttCollector {
    fn get_cue(&mut self) -> Option<WebvttCue> {
        Some(WebvttCue::init())
    }

    fn cue_done(&mut self, cue: WebvttCue) {
        self.cues.push(cue);
    }

    fn header(&mut self, kind: WebvttHeaderLine, is_new: bool, line: &str) {
        self.headers.push((kind, is_new, line.to_owned()));
    }
}

/// Closure-based callback adapter mirroring `webvtt_text_parser_New` optional function pointers.
pub struct WebvttFnCallbacks<G, D, H> {
    pub on_get_cue: Option<G>,
    pub on_cue_done: Option<D>,
    pub on_header: Option<H>,
}

impl<G, D, H> WebvttParserCallbacks for WebvttFnCallbacks<G, D, H>
where
    G: FnMut() -> Option<WebvttCue>,
    D: FnMut(WebvttCue),
    H: FnMut(WebvttHeaderLine, bool, &str),
{
    fn get_cue(&mut self) -> Option<WebvttCue> {
        self.on_get_cue.as_mut().and_then(|f| f())
    }

    fn cue_done(&mut self, cue: WebvttCue) {
        if let Some(f) = self.on_cue_done.as_mut() {
            f(cue);
        }
    }

    fn header(&mut self, kind: WebvttHeaderLine, is_new: bool, line: &str) {
        if let Some(f) = self.on_header.as_mut() {
            f(kind, is_new, line);
        }
    }
}

/// Streaming line-by-line WebVTT text parser (`webvtt_text_parser_t`).
#[derive(Debug)]
pub struct WebvttTextParser<C: WebvttParserCallbacks> {
    section: WebvttSection,
    reads: [Option<String>; 3],
    callbacks: C,
    p_cue: Option<WebvttCue>,
}

impl<C: WebvttParserCallbacks> WebvttTextParser<C> {
    /// Creates a new WebVTT line parser (`webvtt_text_parser_New`).
    pub fn new(callbacks: C) -> Self {
        Self {
            section: WebvttSection::Undefined,
            reads: [None, None, None],
            callbacks,
            p_cue: None,
        }
    }

    /// Returns the active parser section.
    pub fn section(&self) -> WebvttSection {
        self.section
    }

    /// Returns an immutable reference to the parser callbacks.
    pub fn callbacks(&self) -> &C {
        &self.callbacks
    }

    /// Returns a mutable reference to the parser callbacks.
    pub fn callbacks_mut(&mut self) -> &mut C {
        &mut self.callbacks
    }

    /// Consumes the parser and returns its callbacks (`webvtt_text_parser_Delete` + ownership return).
    pub fn into_callbacks(self) -> C {
        self.callbacks
    }

    fn forward_line(&mut self, line: &str, is_new: bool) {
        let kind = match self.section {
            WebvttSection::Style => WebvttHeaderLine::Style,
            WebvttSection::Region => WebvttHeaderLine::Region,
            _ => return,
        };
        self.callbacks.header(kind, is_new, line);
    }

    fn flush_cue(&mut self) {
        if let Some(cue) = self.p_cue.take() {
            self.callbacks.cue_done(cue);
        }
    }

    /// Feeds one line (or `None` at EOF) into the parser (`webvtt_text_parser_Feed`).
    pub fn feed(&mut self, line: Option<String>) {
        let Some(psz_line) = line else {
            self.flush_cue();
            return;
        };

        self.reads[0] = self.reads[1].take();
        self.reads[1] = self.reads[2].take();
        self.reads[2] = Some(psz_line);

        if self.section == WebvttSection::Undefined {
            let cur = self.reads[2].as_deref().unwrap_or("");
            if keyword_match(cur, "\u{feff}WEBVTT") || keyword_match(cur, "WEBVTT") {
                self.section = WebvttSection::Undefined;
                self.flush_cue();
                return;
            } else if keyword_match(cur, "STYLE") {
                self.section = WebvttSection::Style;
                let line_copy = cur.to_owned();
                self.forward_line(&line_copy, true);
                return;
            } else if keyword_match(cur, "REGION") {
                self.section = WebvttSection::Region;
                let line_copy = cur.to_owned();
                self.forward_line(&line_copy, true);
                return;
            } else if keyword_match(cur, "NOTE") {
                self.section = WebvttSection::Note;
                return;
            } else if !cur.is_empty() {
                self.section = WebvttSection::Cues;
            }
        }

        if self.section == WebvttSection::Cues {
            let cur_is_empty = self.reads[2].as_deref().is_none_or(str::is_empty);
            if self.p_cue.is_some() {
                if cur_is_empty {
                    self.flush_cue();
                } else {
                    if let (Some(cue), Some(cur)) = (self.p_cue.as_mut(), self.reads[2].as_deref()) {
                        match cue.psz_text.as_mut() {
                            Some(existing) => {
                                existing.push('\n');
                                existing.push_str(cur);
                            }
                            None => cue.psz_text = Some(cur.to_owned()),
                        }
                    }
                    return;
                }
            }

            let Some(timing_line) = self.reads[1].as_deref() else {
                return;
            };

            if let Some(arrow_pos) = timing_line.find(" --> ") {
                let after_arrow = &timing_line[arrow_pos + 5..];
                if let (Some(i_start), Some(i_stop)) =
                    (webvtt_scan_time(timing_line), webvtt_scan_time(after_arrow))
                {
                    if i_start <= i_stop {
                        let psz_attrs = after_arrow
                            .get(5..)
                            .and_then(|s| s.find(' ').map(|idx| s[idx..].to_owned()));
                        self.p_cue = self.callbacks.get_cue();
                        if let Some(cue) = self.p_cue.as_mut() {
                            cue.psz_attrs = psz_attrs;
                            cue.psz_id = self.reads[0].take();
                            cue.psz_text = self.reads[2].take();
                            cue.i_start = i_start;
                            cue.i_stop = i_stop;
                        }
                    }
                }
            }
        } else if self.section == WebvttSection::Style {
            let cur = self.reads[2].as_deref().unwrap_or("").to_owned();
            self.forward_line(&cur, false);
            if cur.is_empty() {
                self.section = WebvttSection::Undefined;
            }
        } else if self.section == WebvttSection::Region {
            let cur = self.reads[2].as_deref().unwrap_or("").to_owned();
            self.forward_line(&cur, false);
            if cur.is_empty() {
                self.section = WebvttSection::Undefined;
            }
        } else if self.section == WebvttSection::Note {
            if self.reads[2].as_deref().is_none_or(str::is_empty) {
                self.section = WebvttSection::Undefined;
            }
        }
    }
}

#[inline]
fn make_time(t: [i32; 4]) -> VlcTick {
    let secs = (t[0] as i64)
        .saturating_mul(3600)
        .saturating_add((t[1] as i64).saturating_mul(60))
        .saturating_add(t[2] as i64);
    vlc_tick_from_sec(secs).saturating_add(vlc_tick_from_ms(t[3] as i64))
}

#[inline]
fn is_c_space(b: u8) -> bool {
    b == b' ' || (0x09..=0x0d).contains(&b)
}

fn parse_scnd32(bytes: &[u8], pos: &mut usize, max_width: Option<usize>) -> Option<i32> {
    let mut i = *pos;
    while i < bytes.len() && is_c_space(bytes[i]) {
        i += 1;
    }
    let limit = max_width
        .map(|w| i.saturating_add(w))
        .unwrap_or(bytes.len())
        .min(bytes.len());
    if i >= limit {
        return None;
    }

    let mut neg = false;
    if bytes[i] == b'-' {
        neg = true;
        i += 1;
    } else if bytes[i] == b'+' {
        i += 1;
    }

    let digit_start = i;
    let mut val: i64 = 0;
    while i < limit && bytes[i].is_ascii_digit() {
        val = val
            .saturating_mul(10)
            .saturating_add((bytes[i] - b'0') as i64);
        i += 1;
    }
    if i == digit_start {
        return None;
    }

    let signed = if neg { -val } else { val };
    let res = i32::try_from(signed).ok()?;
    *pos = i;
    Some(res)
}

#[inline]
fn match_byte(bytes: &[u8], pos: &mut usize, expected: u8) -> bool {
    if bytes.get(*pos) == Some(&expected) {
        *pos += 1;
        true
    } else {
        false
    }
}

/// Parses a WebVTT timestamp (`MM:SS.mmm` or `H+:MM:SS.mmm`) into a `VlcTick`.
///
/// Mirrors `webvtt_scan_time` in `modules/codec/webvtt/webvtt.c`.
pub fn webvtt_scan_time(s: &str) -> Option<VlcTick> {
    let bytes = s.as_bytes();

    // Try "%2d:%2d.%3d"
    let mut pos = 0;
    if let Some(m) = parse_scnd32(bytes, &mut pos, Some(2)) {
        if match_byte(bytes, &mut pos, b':') {
            if let Some(sec) = parse_scnd32(bytes, &mut pos, Some(2)) {
                if match_byte(bytes, &mut pos, b'.') {
                    if let Some(ms) = parse_scnd32(bytes, &mut pos, Some(3)) {
                        if m < 0 || sec < 0 || ms < 0 {
                            return None;
                        }
                        return Some(make_time([0, m, sec, ms]));
                    }
                }
            }
        }
    }

    // Fallback "%d:%2d:%2d.%3d"
    let mut pos = 0;
    if let Some(h) = parse_scnd32(bytes, &mut pos, None) {
        if match_byte(bytes, &mut pos, b':') {
            if let Some(m) = parse_scnd32(bytes, &mut pos, Some(2)) {
                if match_byte(bytes, &mut pos, b':') {
                    if let Some(sec) = parse_scnd32(bytes, &mut pos, Some(2)) {
                        if match_byte(bytes, &mut pos, b'.') {
                            if let Some(ms) = parse_scnd32(bytes, &mut pos, Some(3)) {
                                if h < 0 || m < 0 || sec < 0 || ms < 0 {
                                    return None;
                                }
                                return Some(make_time([h, m, sec, ms]));
                            }
                        }
                    }
                }
            }
        }
    }

    None
}

/// Out-parameter wrapper matching the C signature `bool webvtt_scan_time(const char *, vlc_tick_t *)`.
pub fn webvtt_scan_time_into(s: &str, out: &mut VlcTick) -> bool {
    if let Some(t) = webvtt_scan_time(s) {
        *out = t;
        true
    } else {
        false
    }
}

fn keyword_match(line: &str, keyword: &str) -> bool {
    if let Some(rest) = line.strip_prefix(keyword) {
        rest.as_bytes().first().is_none_or(|&b| is_c_space(b))
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_time_parses_mm_ss_and_hh_mm_ss() {
        assert_eq!(webvtt_scan_time("00:00.000"), Some(0));
        assert_eq!(
            webvtt_scan_time("01:02.345"),
            Some(vlc_tick_from_sec(62) + vlc_tick_from_ms(345))
        );
        assert_eq!(
            webvtt_scan_time("01:02:03.456 align:start"),
            Some(vlc_tick_from_sec(3723) + vlc_tick_from_ms(456))
        );
        assert_eq!(
            webvtt_scan_time("100:00:05.010"),
            Some(vlc_tick_from_sec(360_005) + vlc_tick_from_ms(10))
        );
    }

    #[test]
    fn scan_time_rejects_invalid_and_negative() {
        assert_eq!(webvtt_scan_time("-1:00.000"), None);
        assert_eq!(webvtt_scan_time("00:-5.000"), None);
        assert_eq!(webvtt_scan_time("00:05.-10"), None);
        assert_eq!(webvtt_scan_time("00:05"), None);
        assert_eq!(webvtt_scan_time("not a timestamp"), None);

        let mut tick = VLC_TICK_INVALID;
        assert!(!webvtt_scan_time_into("bad", &mut tick));
        assert_eq!(tick, VLC_TICK_INVALID);
    }

    #[test]
    fn parser_handles_bom_headers_notes_and_multiline_cues() {
        let lines = [
            "\u{feff}WEBVTT - Title",
            "",
            "STYLE",
            "::cue { color: yellow; }",
            "",
            "REGION",
            "id:fred width:40%",
            "",
            "NOTE This is a comment",
            "still in note",
            "",
            "cue-1",
            "00:01.000 --> 00:03.500 align:start line:0",
            "First line",
            "Second line",
            "",
            "00:04.000 --> 00:05.000",
            "Lone cue",
        ];

        let mut parser = WebvttTextParser::new(WebvttCollector::default());
        for line in lines {
            parser.feed(Some(line.to_owned()));
        }
        parser.feed(None);

        let collected = parser.into_callbacks();
        assert_eq!(
            collected.headers,
            vec![
                (WebvttHeaderLine::Style, true, "STYLE".to_owned()),
                (
                    WebvttHeaderLine::Style,
                    false,
                    "::cue { color: yellow; }".to_owned()
                ),
                (WebvttHeaderLine::Style, false, "".to_owned()),
                (WebvttHeaderLine::Region, true, "REGION".to_owned()),
                (
                    WebvttHeaderLine::Region,
                    false,
                    "id:fred width:40%".to_owned()
                ),
                (WebvttHeaderLine::Region, false, "".to_owned()),
            ]
        );

        assert_eq!(collected.cues.len(), 2);
        assert_eq!(collected.cues[0].psz_id.as_deref(), Some("cue-1"));
        assert_eq!(collected.cues[0].i_start, vlc_tick_from_sec(1));
        assert_eq!(
            collected.cues[0].i_stop,
            vlc_tick_from_sec(3) + vlc_tick_from_ms(500)
        );
        assert_eq!(
            collected.cues[0].psz_attrs.as_deref(),
            Some(" align:start line:0")
        );
        assert_eq!(
            collected.cues[0].psz_text.as_deref(),
            Some("First line\nSecond line")
        );

        assert_eq!(collected.cues[1].psz_id.as_deref(), Some(""));
        assert_eq!(collected.cues[1].i_start, vlc_tick_from_sec(4));
        assert_eq!(collected.cues[1].i_stop, vlc_tick_from_sec(5));
        assert_eq!(collected.cues[1].psz_attrs, None);
        assert_eq!(collected.cues[1].psz_text.as_deref(), Some("Lone cue"));
    }

    #[test]
    fn parser_skips_cue_with_reversed_timestamps() {
        let mut parser = WebvttTextParser::new(WebvttCollector::default());
        for line in ["WEBVTT", "", "00:10.000 --> 00:05.000", "Invalid range"] {
            parser.feed(Some(line.to_owned()));
        }
        parser.feed(None);
        assert!(parser.into_callbacks().cues.is_empty());
    }
}
