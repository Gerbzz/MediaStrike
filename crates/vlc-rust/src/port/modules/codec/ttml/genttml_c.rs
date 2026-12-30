//! Pure-Rust port of `videolan/vlc` `modules/codec/ttml/genttml.c` (TTML formatter).
//!
//! Upstream provenance:
//! - File: `modules/codec/ttml/genttml.c` (with supporting TTML node/timing definitions from
//!   `modules/codec/ttml/ttml.h`, `modules/codec/ttml/ttml.c`, and XML escaping from
//!   `src/text/strings.c`).
//! - Copyright (C) 2015-2018 VLC authors and VideoLAN
//! - Copyright (C) 2017-2018 VideoLabs
//! - License: LGPL-2.1-or-later

use std::cmp::Ordering;
use std::fmt::Write as _;

use crate::prelude::*;

/// Default TTML frame rate used when converting frames to ticks (`TT_FRAME_RATE`).
pub const TT_FRAME_RATE: u32 = 30;

/// TTML timing representation (`tt_time_t`).
///
/// A `base` of `-1` indicates an invalid/unset time (matching `tt_time_Init` /
/// `tt_time_Valid` in `ttml.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct TtTime {
    pub base: VlcTick,
    pub frames: u32,
}

impl Default for TtTime {
    fn default() -> Self {
        Self::INVALID
    }
}

impl TtTime {
    /// Unset / invalid TTML time (`tt_time_Init`).
    pub const INVALID: Self = Self {
        base: -1,
        frames: 0,
    };

    /// Creates a `TtTime` from a tick base with zero frames (`tt_time_Create`).
    pub const fn from_ticks(base: VlcTick) -> Self {
        Self { base, frames: 0 }
    }

    /// Creates a `TtTime` from a tick base and frame offset.
    pub const fn new(base: VlcTick, frames: u32) -> Self {
        Self { base, frames }
    }

    /// Returns `true` if this time is valid (`tt_time_Valid`).
    pub const fn is_valid(&self) -> bool {
        self.base != -1
    }

    /// Converts this `TtTime` to `VlcTick` (`tt_time_Convert`).
    pub const fn to_vlc_tick(&self) -> VlcTick {
        if !self.is_valid() {
            VLC_TICK_INVALID
        } else {
            self.base + (self.frames as i64).saturating_mul(CLOCK_FREQ) / (TT_FRAME_RATE as i64)
        }
    }

    /// Compares two `TtTime` values via their converted tick values (`tt_time_Compare`).
    pub fn compare(&self, other: &Self) -> Ordering {
        self.to_vlc_tick().cmp(&other.to_vlc_tick())
    }
}

/// Initializes a `TtTime` to the invalid sentinel (`tt_time_Init`).
pub fn tt_time_init(t: &mut TtTime) {
    *t = TtTime::INVALID;
}

/// Creates a `TtTime` from a tick count (`tt_time_Create`).
pub const fn tt_time_create(ticks: VlcTick) -> TtTime {
    TtTime::from_ticks(ticks)
}

/// Returns `true` if `t` is valid (`tt_time_Valid`).
pub const fn tt_time_valid(t: &TtTime) -> bool {
    t.is_valid()
}

/// Converts `TtTime` to `VlcTick` (`tt_time_Convert`).
pub const fn tt_time_convert(t: &TtTime) -> VlcTick {
    t.to_vlc_tick()
}

/// Compares two `TtTime` values, returning `-1`, `0`, or `1` (`tt_time_Compare`).
pub fn tt_time_compare(t1: &TtTime, t2: &TtTime) -> i32 {
    match t1.compare(t2) {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}

/// Adds two `TtTime` values with frame-rate carry (`tt_time_Add`).
pub fn tt_time_add(mut t1: TtTime, t2: TtTime) -> TtTime {
    t1.base += t2.base;
    t1.frames += t2.frames;
    t1.base += vlc_tick_from_sec((t1.frames / TT_FRAME_RATE) as i64);
    t1.frames %= TT_FRAME_RATE;
    t1
}

/// Subtracts `t2` from `t1` with frame-rate borrow (`tt_time_Sub`).
pub fn tt_time_sub(mut t1: TtTime, t2: TtTime) -> TtTime {
    if t2.frames > t1.frames {
        let diff = 1 + (t2.frames - t1.frames) / TT_FRAME_RATE;
        t1.base -= vlc_tick_from_sec(diff as i64);
        t1.frames += diff * TT_FRAME_RATE;
    }
    t1.frames -= t2.frames;
    t1.base -= t2.base;
    t1
}

/// Container timing mode (`TT_TIMINGS_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TtTimingsType {
    #[default]
    Unspecified = 0,
    Parallel = 1,
    Sequential = 2,
}

/// Begin/end/duration timing span for a TTML element (`tt_timings_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct TtTimings {
    pub timing_type: TtTimingsType,
    pub begin: TtTime,
    pub end: TtTime,
    pub dur: TtTime,
}

/// Returns `true` if `time` falls inside `[range.begin, range.end)` (`tt_timings_Contains`).
pub fn tt_timings_contains(range: &TtTimings, time: &TtTime) -> bool {
    if tt_time_valid(&range.end) && tt_time_compare(&range.end, time) <= 0 {
        return false;
    }
    if tt_time_valid(&range.begin) && tt_time_compare(&range.begin, time) > 0 {
        return false;
    }
    true
}

/// TTML node discriminant (`TT_NODE_TYPE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TtNodeType {
    Element,
    Text,
}

/// TTML text leaf node (`tt_textnode_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TtTextNode {
    pub text: String,
}

impl TtTextNode {
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }
}

/// TTML element node (`tt_node_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TtNode {
    pub node_name: String,
    pub namespace: Option<String>,
    pub timings: TtTimings,
    pub attr_dict: Vec<(String, String)>,
    pub children: Vec<TtBaseNode>,
}

impl TtNode {
    pub fn new(node_name: impl Into<String>, namespace: Option<String>) -> Self {
        Self {
            node_name: node_name.into(),
            namespace,
            timings: TtTimings::default(),
            attr_dict: Vec::new(),
            children: Vec::new(),
        }
    }

    pub fn add_attribute(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.attr_dict.push((key.into(), value.into()));
    }

    pub fn remove_attribute(&mut self, key: &str) {
        self.attr_dict.retain(|(k, _)| k != key);
    }

    pub fn add_child(&mut self, child: TtBaseNode) {
        self.children.push(child);
    }

    pub fn has_child(&self) -> bool {
        !self.children.is_empty()
    }
}

/// Tagged union representing `tt_basenode_t` (`tt_node_t` or `tt_textnode_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum TtBaseNode {
    Element(TtNode),
    Text(TtTextNode),
}

impl TtBaseNode {
    pub const fn node_type(&self) -> TtNodeType {
        match self {
            Self::Element(_) => TtNodeType::Element,
            Self::Text(_) => TtNodeType::Text,
        }
    }
}

/// Returns `true` if `node` has at least one child node (`tt_node_HasChild`).
pub fn tt_node_has_child(node: &TtNode) -> bool {
    node.has_child()
}

/// Formats a `TtTime` into a TTML clock/frame timestamp (`tt_genTiming`).
///
/// Formats as:
/// - `HH:MM:SS.fff` when fractional sub-second ticks are non-zero (trailing zeroes stripped,
///   leading zeroes preserved up to 6 fractional digits)
/// - `HH:MM:SS:FF` when fractional ticks are zero and `t.frames` is non-zero
/// - `HH:MM:SS` otherwise
pub fn tt_gen_timing(mut t: TtTime) -> String {
    if !tt_time_valid(&t) || t.base < 0 {
        t.base = 0;
    }

    let base = t.base as u64;
    let clock_freq = CLOCK_FREQ as u64;
    let mut f = (base % clock_freq) as u32;
    let secs_total = base / clock_freq;
    let h = secs_total / 3600;
    let m = (secs_total % 3600) / 60;
    let s = secs_total % 60;

    if f != 0 {
        const LZ: &str = "000000";
        let mut lz_count = 0usize;
        let mut i = 10u64 * (f as u64);
        while i < clock_freq && lz_count < LZ.len() {
            lz_count += 1;
            i *= 10;
        }
        while f > 0 && (f % 10) == 0 {
            f /= 10;
        }
        let psz_lz = &LZ[LZ.len() - lz_count..];
        format!("{h:02}:{m:02}:{s:02}.{psz_lz}{f}")
    } else if t.frames != 0 {
        format!("{h:02}:{m:02}:{s:02}:{:02}", t.frames)
    } else {
        format!("{h:02}:{m:02}:{s:02}")
    }
}

/// Encodes XML entities matching `vlc_xml_encode` in `src/text/strings.c`
/// and appends the result to `stream` (`tt_MemstreamPutEntities`).
pub fn tt_memstream_put_entities(stream: &mut String, input: &str) {
    for ch in input.chars() {
        let cp = ch as u32;
        match ch {
            '"' => stream.push_str("&quot;"),
            '&' => stream.push_str("&amp;"),
            '\'' => stream.push_str("&#39;"),
            '<' => stream.push_str("&lt;"),
            '>' => stream.push_str("&gt;"),
            '\t' | '\n' | '\r' | '\u{0085}' => stream.push(ch),
            _ if cp < 32 => {
                // C0 control characters other than 9, 10, 13 are omitted in XML.
            }
            _ if (128..160).contains(&cp) => {
                let _ = write!(stream, "&#{cp};");
            }
            _ => stream.push(ch),
        }
    }
}

/// Encodes a string with XML character entities (`vlc_xml_encode`).
pub fn tt_xml_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    tt_memstream_put_entities(&mut out, input);
    out
}

/// Serializes the attributes of `node` into `stream` (`tt_node_AttributesToText`).
///
/// Strips `dur` and `timeContainer` attributes and, if any timing attribute (`begin`,
/// `end`, or `dur`) was present, emits the resolved absolute `begin` and `end`
/// timestamps formatted with [`tt_gen_timing`].
pub fn tt_node_attributes_to_text(stream: &mut String, node: &TtNode) {
    let mut timed_node = false;

    for (key, value) in &node.attr_dict {
        if key == "begin" || key == "end" || key == "dur" {
            timed_node = true;
            // Will replace with resolved begin/end and remove duration.
            continue;
        } else if key == "timeContainer" {
            // Also remove sequential timings info (all absolute now).
            continue;
        }

        let _ = write!(stream, " {key}=\"");
        tt_memstream_put_entities(stream, value);
        stream.push('"');
    }

    if timed_node {
        if tt_time_valid(&node.timings.begin) {
            let timing = tt_gen_timing(node.timings.begin);
            let _ = write!(stream, " begin=\"{timing}\"");
        }
        if tt_time_valid(&node.timings.end) {
            let timing = tt_gen_timing(node.timings.end);
            let _ = write!(stream, " end=\"{timing}\"");
        }
    }
}

/// Serializes a TTML node subtree to XML text into `stream` (`tt_node_ToText`).
///
/// When `playbacktime` is `Some(t)` with a valid `TtTime`, element nodes whose
/// `[begin, end)` span does not contain `t` are skipped.
pub fn tt_node_to_text(stream: &mut String, basenode: &TtBaseNode, playbacktime: Option<&TtTime>) {
    match basenode {
        TtBaseNode::Element(node) => {
            if let Some(pt) = playbacktime {
                if tt_time_valid(pt) && !tt_timings_contains(&node.timings, pt) {
                    return;
                }
            }

            stream.push('<');
            tt_memstream_put_entities(stream, &node.node_name);
            tt_node_attributes_to_text(stream, node);

            if tt_node_has_child(node) {
                stream.push('>');
                for child in &node.children {
                    tt_node_to_text(stream, child, playbacktime);
                }
                stream.push_str("</");
                tt_memstream_put_entities(stream, &node.node_name);
                stream.push('>');
            } else {
                stream.push_str("/>");
            }
        }
        TtBaseNode::Text(textnode) => {
            tt_memstream_put_entities(stream, &textnode.text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gen_timing_formats_hms_fractions_and_frames() {
        assert_eq!(tt_gen_timing(TtTime::INVALID), "00:00:00");
        assert_eq!(
            tt_gen_timing(TtTime::from_ticks(3661 * CLOCK_FREQ)),
            "01:01:01"
        );
        assert_eq!(tt_gen_timing(TtTime::from_ticks(500_000)), "00:00:00.5");
        assert_eq!(tt_gen_timing(TtTime::from_ticks(50_000)), "00:00:00.05");
        assert_eq!(tt_gen_timing(TtTime::from_ticks(1)), "00:00:00.000001");
        assert_eq!(
            tt_gen_timing(TtTime::from_ticks(123_400)),
            "00:00:00.1234"
        );
        assert_eq!(
            tt_gen_timing(TtTime::new(10 * CLOCK_FREQ, 5)),
            "00:00:10:05"
        );
        assert_eq!(
            tt_gen_timing(TtTime::new(10 * CLOCK_FREQ, 24)),
            "00:00:10:24"
        );
    }

    #[test]
    fn attributes_to_text_resolves_timings_and_escapes_entities() {
        let mut node = TtNode::new("p", None);
        node.add_attribute("xml:id", "sub1");
        node.add_attribute("begin", "1s");
        node.add_attribute("dur", "2s");
        node.add_attribute("timeContainer", "seq");
        node.add_attribute("style", "a&b<c>\"d\"'e'");
        node.timings.begin = TtTime::from_ticks(CLOCK_FREQ);
        node.timings.end = TtTime::from_ticks(3 * CLOCK_FREQ + 500_000);

        let mut out = String::new();
        tt_node_attributes_to_text(&mut out, &node);

        assert_eq!(
            out,
            " xml:id=\"sub1\" style=\"a&amp;b&lt;c&gt;&quot;d&quot;&#39;e&#39;\" begin=\"00:00:01\" end=\"00:00:03.5\""
        );
    }

    #[test]
    fn node_to_text_renders_tree_and_filters_by_playback_time() {
        let mut span = TtNode::new("span", None);
        span.add_child(TtBaseNode::Text(TtTextNode::new("world")));

        let br = TtBaseNode::Element(TtNode::new("br", None));

        let mut p = TtNode::new("p", None);
        p.add_attribute("begin", "1s");
        p.add_attribute("end", "3s");
        p.timings.begin = TtTime::from_ticks(CLOCK_FREQ);
        p.timings.end = TtTime::from_ticks(3 * CLOCK_FREQ);
        p.add_child(TtBaseNode::Text(TtTextNode::new("Hello & ")));
        p.add_child(br);
        p.add_child(TtBaseNode::Element(span));

        let root = TtBaseNode::Element(p);

        let mut active = String::new();
        let t_inside = TtTime::from_ticks(2 * CLOCK_FREQ);
        tt_node_to_text(&mut active, &root, Some(&t_inside));
        assert_eq!(
            active,
            "<p begin=\"00:00:01\" end=\"00:00:03\">Hello &amp; <br/><span>world</span></p>"
        );

        let mut at_end = String::new();
        let t_end = TtTime::from_ticks(3 * CLOCK_FREQ);
        tt_node_to_text(&mut at_end, &root, Some(&t_end));
        assert!(at_end.is_empty());

        let mut unfiltered = String::new();
        tt_node_to_text(&mut unfiltered, &root, None);
        assert_eq!(unfiltered, active);
    }

    #[test]
    fn timings_contains_and_time_arithmetic() {
        let range = TtTimings {
            timing_type: TtTimingsType::Parallel,
            begin: TtTime::from_ticks(CLOCK_FREQ),
            end: TtTime::from_ticks(2 * CLOCK_FREQ),
            dur: TtTime::INVALID,
        };

        assert!(!tt_timings_contains(&range, &TtTime::from_ticks(CLOCK_FREQ - 1)));
        assert!(tt_timings_contains(&range, &TtTime::from_ticks(CLOCK_FREQ)));
        assert!(!tt_timings_contains(&range, &TtTime::from_ticks(2 * CLOCK_FREQ)));

        let sum = tt_time_add(TtTime::new(CLOCK_FREQ, 20), TtTime::new(0, 15));
        assert_eq!(sum, TtTime::new(2 * CLOCK_FREQ, 5));

        let diff = tt_time_sub(TtTime::new(2 * CLOCK_FREQ, 5), TtTime::new(0, 15));
        assert_eq!(diff, TtTime::new(CLOCK_FREQ, 20));
    }

    #[test]
    fn xml_encode_handles_control_characters() {
        let input = "A\x01\t\n\r\u{0085}\u{0080}Z";
        assert_eq!(tt_xml_encode(input), "A\t\n\r\u{0085}&#128;Z");
    }
}
