//! Pure-Rust port of `videolan/vlc` `modules/codec/ttml/ttml.c` (and accompanying
//! helper definitions from `modules/codec/ttml/ttml.h`).
//!
//! Copyright (C) 2017 VLC authors and VideoLAN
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

use std::cmp::Ordering;
use std::collections::HashMap;

use crate::prelude::*;

pub const ALIGN_TEXT: &str = "Subtitle justification";
pub const ALIGN_LONGTEXT: &str = "Set the justification of subtitles";

pub const TT_FRAME_RATE: u32 = 30;

/* Namespaces */
pub const TT_NS: &str = "http://www.w3.org/ns/ttml";
pub const TT_NS_PARAMETER: &str = "http://www.w3.org/ns/ttml#parameter";
pub const TT_NS_STYLING: &str = "http://www.w3.org/ns/ttml#styling";
pub const TT_NS_METADATA: &str = "http://www.w3.org/ns/ttml#metadata";
pub const TT_NS_PROFILE: &str = "http://www.w3.org/ns/ttml/profile/";
pub const TT_NS_FEATURE: &str = "http://www.w3.org/ns/ttml/feature/";
pub const TT_NS_EXTENSION: &str = "http://www.w3.org/ns/ttml/extension/";
pub const TT_NS_XML: &str = "http://www.w3.org/XML/1998/namespace";
pub const TT_NS_SMPTE_TT_EXT: &str = "http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt";

/* Module descriptor metadata */
pub const TTML_DECODER_SHORTNAME: &str = "TTML decoder";
pub const TTML_DECODER_DESCRIPTION: &str = "TTML subtitles decoder";
pub const TTML_DECODER_CAPABILITY: &str = "spu decoder";
pub const TTML_DECODER_SCORE: i32 = 10;

pub const TTML_DEMUX_SHORTNAME: &str = "TTML";
pub const TTML_DEMUX_DESCRIPTION: &str = "TTML demuxer";
pub const TTML_DEMUX_CAPABILITY: &str = "demux";
pub const TTML_DEMUX_SCORE: i32 = 11;

pub const TTML_ENCODER_SHORTNAME: &str = "TTML";
pub const TTML_ENCODER_DESCRIPTION: &str = "TTML encoder";
pub const TTML_ENCODER_CAPABILITY: &str = "spu encoder";
pub const TTML_ENCODER_SCORE: i32 = 101;

/// Timing container mode (`TT_TIMINGS_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum TtTimingsType {
    #[default]
    Unspec = 0,
    Parallel = 1,
    Sequential = 2,
}

/// Node discriminator (`TT_NODE_TYPE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum TtNodeType {
    Element = 0,
    Text = 1,
}

/// Convert `samples` at sample rate `rate` Hz to `VlcTick`.
#[inline]
pub const fn vlc_tick_from_samples(samples: u64, rate: u64) -> VlcTick {
    if rate == 0 {
        return 0;
    }
    ((samples as i128 * CLOCK_FREQ as i128) / rate as i128) as VlcTick
}

/// TTML time value (`tt_time_t`).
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
    pub const INVALID: Self = Self {
        base: -1,
        frames: 0,
    };

    #[inline]
    pub fn init(&mut self) {
        self.base = -1;
        self.frames = 0;
    }

    #[inline]
    pub const fn create(base: VlcTick) -> Self {
        Self { base, frames: 0 }
    }

    #[inline]
    pub const fn is_valid(&self) -> bool {
        self.base != -1
    }

    #[inline]
    pub const fn convert(&self) -> VlcTick {
        if !self.is_valid() {
            VLC_TICK_INVALID
        } else {
            self.base + vlc_tick_from_samples(self.frames as u64, TT_FRAME_RATE as u64)
        }
    }

    #[inline]
    pub fn compare(&self, other: &Self) -> i32 {
        let t1 = self.convert();
        let t2 = other.convert();
        if t1 < t2 {
            -1
        } else if t1 > t2 {
            1
        } else {
            0
        }
    }

    #[inline]
    pub const fn add(mut self, other: Self) -> Self {
        self.base += other.base;
        self.frames += other.frames;
        // Carry whole seconds so convert(t1 + t2) stays consistent with convert(t1) + convert(t2).
        let carry_secs = self.frames / TT_FRAME_RATE;
        self.base += vlc_tick_from_sec(carry_secs as i64);
        self.frames %= TT_FRAME_RATE;
        self
    }

    #[inline]
    pub const fn sub(mut self, other: Self) -> Self {
        if other.frames > self.frames {
            let diff = 1 + (other.frames - self.frames) / TT_FRAME_RATE;
            self.base -= vlc_tick_from_sec(diff as i64);
            self.frames += diff * TT_FRAME_RATE;
        }
        self.frames -= other.frames;
        self.base -= other.base;
        self
    }
}

impl Ord for TtTime {
    fn cmp(&self, other: &Self) -> Ordering {
        self.convert().cmp(&other.convert())
    }
}

impl PartialOrd for TtTime {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// TTML timing interval and container metadata (`tt_timings_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TtTimings {
    pub timing_type: TtTimingsType,
    pub begin: TtTime,
    pub end: TtTime,
    pub dur: TtTime,
}

impl TtTimings {
    /// Returns true if `time` falls within `[begin, end)` (open when invalid).
    pub fn contains(&self, time: &TtTime) -> bool {
        tt_timings_contains(self, time)
    }
}

/// Namespace prefix/URI mapping entry (`struct tt_namespace_s`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TtNamespaceEntry {
    pub prefix: String,
    pub uri: String,
}

/// Registry of XML namespace prefixes and URIs (`tt_namespaces_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct TtNamespaces {
    pub nodes: Vec<TtNamespaceEntry>,
}

impl TtNamespaces {
    pub fn new() -> Self {
        Self { nodes: Vec::new() }
    }

    pub fn init(&mut self) {
        self.nodes.clear();
    }

    pub fn clean(&mut self) {
        self.nodes.clear();
    }

    pub fn get_uri(&self, qn: &str) -> Option<&str> {
        for ns in &self.nodes {
            if qn == ns.prefix
                || (qn.starts_with(&ns.prefix)
                    && qn.as_bytes().get(ns.prefix.len()) == Some(&b':'))
            {
                return Some(ns.uri.as_str());
            }
        }
        None
    }

    pub fn get_prefix(&self, uri: &str) -> Option<&str> {
        self.nodes
            .iter()
            .find(|ns| ns.uri == uri)
            .map(|ns| ns.prefix.as_str())
    }

    pub fn register(&mut self, prefix: &str, uri: Option<&str>) {
        let Some(uri) = uri else {
            return;
        };
        if self.get_prefix(uri).is_some() {
            return;
        }
        let ns_prefix = match prefix.find(':') {
            Some(idx) => prefix[..idx].to_string(),
            None => String::new(),
        };
        self.nodes.push(TtNamespaceEntry {
            prefix: ns_prefix,
            uri: uri.to_string(),
        });
    }
}

/// Extracts the local name portion of a qualified XML name (`tt_LocalName`).
#[inline]
pub fn tt_local_name(qname: &str) -> &str {
    match qname.find(':') {
        Some(idx) => &qname[idx + 1..],
        None => qname,
    }
}

/// Handle to a node stored inside `TtNodeTree`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct TtNodeId(pub usize);

/// Element node (`tt_node_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TtElementNode {
    pub parent: Option<TtNodeId>,
    pub first_child: Option<TtNodeId>,
    pub next_sibling: Option<TtNodeId>,
    pub node_name: String,
    pub timings: TtTimings,
    pub attr_dict: HashMap<String, String>,
    pub namespace: Option<String>,
}

/// Text node (`tt_textnode_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TtTextNode {
    pub parent: Option<TtNodeId>,
    pub next_sibling: Option<TtNodeId>,
    pub text: String,
}

/// Base node variant (`tt_basenode_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum TtBaseNode {
    Element(TtElementNode),
    Text(TtTextNode),
}

impl TtBaseNode {
    pub fn node_type(&self) -> TtNodeType {
        match self {
            Self::Element(_) => TtNodeType::Element,
            Self::Text(_) => TtNodeType::Text,
        }
    }

    pub fn parent(&self) -> Option<TtNodeId> {
        match self {
            Self::Element(e) => e.parent,
            Self::Text(t) => t.parent,
        }
    }

    pub fn next_sibling(&self) -> Option<TtNodeId> {
        match self {
            Self::Element(e) => e.next_sibling,
            Self::Text(t) => t.next_sibling,
        }
    }

    fn set_next_sibling(&mut self, next: Option<TtNodeId>) {
        match self {
            Self::Element(e) => e.next_sibling = next,
            Self::Text(t) => t.next_sibling = next,
        }
    }
}

/// XML reader event type mirroring VLC's `XML_READER_*` constants.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum XmlNodeType {
    Error,
    None,
    StartElem,
    EndElem,
    Text,
}

/// Abstract XML pull-reader interface mirroring `xml_reader_t`.
pub trait TtXmlReader {
    fn next_node_ns(&mut self) -> (XmlNodeType, Option<(String, Option<String>)>);
    fn is_empty_element(&self) -> bool;
    fn next_attr_ns(&mut self) -> Option<(String, String, Option<String>)>;
}

/// Parse an unsigned decimal integer prefix, returning `(value, rest)` if at least one digit was read.
fn parse_uint_prefix(s: &str, max_digits: Option<usize>) -> Option<(u32, &str)> {
    let trimmed = s.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let bytes = trimmed.as_bytes();
    let mut idx = 0usize;
    let mut has_sign = false;
    if bytes.first() == Some(&b'+') {
        idx += 1;
        has_sign = true;
    }
    let digit_start = idx;
    let limit = max_digits.unwrap_or(usize::MAX);
    let mut count = 0usize;
    while idx < bytes.len() && bytes[idx].is_ascii_digit() && count < limit {
        idx += 1;
        count += 1;
    }
    if idx == digit_start {
        let _ = has_sign;
        return None;
    }
    let val = trimmed[digit_start..idx].parse::<u32>().ok()?;
    Some((val, &trimmed[idx..]))
}

/// Parse a C-locale floating-point prefix (`vlc_strtod_c`), returning `(value, rest)`.
fn strtod_c_prefix(s: &str) -> Option<(f64, &str)> {
    let trimmed = s.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let bytes = trimmed.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let mut i = 0usize;
    if bytes[i] == b'+' || bytes[i] == b'-' {
        i += 1;
    }
    let mut saw_digit = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        saw_digit = true;
        i += 1;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            saw_digit = true;
            i += 1;
        }
    }
    if !saw_digit {
        return None;
    }
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let exp_start = i;
        i += 1;
        if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
        }
        let exp_digits = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == exp_digits {
            i = exp_start;
        }
    }
    let val = trimmed[..i].parse::<f64>().ok()?;
    Some((val, &trimmed[i..]))
}

/// Parses a TTML clock or offset time expression (`tt_ParseTime`).
pub fn tt_parse_time(s: &str) -> TtTime {
    let mut t = TtTime::INVALID;

    /* Clock time: "%u:%2u:%2u%c%u" or "%u:%2u:%2u" */
    let clock = (|| -> Option<(u32, u32, u32, Option<(char, u32)>)> {
        let (h1, rest) = parse_uint_prefix(s, None)?;
        let rest = rest.strip_prefix(':')?;
        let (m1, rest) = parse_uint_prefix(rest, Some(2))?;
        let rest = rest.strip_prefix(':')?;
        let (s1, rest) = parse_uint_prefix(rest, Some(2))?;
        let mut chars = rest.chars();
        if let Some(c) = chars.next() {
            if let Some((d1, _)) = parse_uint_prefix(chars.as_str(), None) {
                return Some((h1, m1, s1, Some((c, d1))));
            }
        }
        Some((h1, m1, s1, None))
    })();

    if let Some((h1, m1, s1, tail)) = clock {
        let secs = (h1 as i64) * 3600 + (m1 as i64) * 60 + (s1 as i64);
        t.base = vlc_tick_from_sec(secs);
        if let Some((c, d1)) = tail {
            if c == '.' && d1 > 0 {
                if let Some(dot_idx) = s.find('.') {
                    let mut den: u32 = 1;
                    for _ in s.as_bytes()[dot_idx + 1..].iter() {
                        if den < u32::MAX / 10 {
                            den *= 10;
                        } else {
                            break;
                        }
                    }
                    t.base += vlc_tick_from_samples(d1 as u64, den as u64);
                }
            } else if c == ':' {
                t.frames = d1;
            }
        }
        return t;
    }

    /* Offset time */
    if let Some((v, end_str)) = strtod_c_prefix(s) {
        let end_bytes = end_str.as_bytes();
        if !end_bytes.is_empty() {
            match end_bytes[0] {
                b'm' => {
                    if end_bytes.get(1) == Some(&b's') {
                        t.base = (v * (CLOCK_FREQ as f64 / 1000.0)) as VlcTick;
                    } else {
                        t.base = (60.0 * v * CLOCK_FREQ as f64) as VlcTick;
                    }
                }
                b's' => {
                    t.base = (v * CLOCK_FREQ as f64) as VlcTick;
                }
                b'h' => {
                    t.base = (v * 3600.0 * CLOCK_FREQ as f64) as VlcTick;
                }
                b'f' => {
                    t.base = 0;
                    t.frames = if v >= 0.0 { v as u32 } else { 0 };
                }
                _ => {}
            }
        }
    }

    t
}

/// Checks if `time` is within `[range.begin, range.end)` (`tt_timings_Contains`).
pub fn tt_timings_contains(range: &TtTimings, time: &TtTime) -> bool {
    if range.end.is_valid() && range.end.compare(time) <= 0 {
        return false;
    }
    if range.begin.is_valid() && range.begin.compare(time) > 0 {
        return false;
    }
    true
}

/// Finds the lower-bound index of `time` in sorted slice `times` (`tt_timings_FindLowerIndex`).
/// Returns `(index, found)`.
pub fn tt_timings_find_lower_index(times: &[TtTime], time: TtTime) -> (usize, bool) {
    if times.is_empty() {
        return (0, false);
    }
    match times.binary_search_by(|probe| probe.cmp(&time)) {
        Ok(idx) => (idx, true),
        Err(idx) => (idx, false),
    }
}

/// Inserts `time` into sorted `times` if not already present (`tt_bsearch_Insert`).
pub fn tt_bsearch_insert(times: &mut Vec<TtTime>, time: TtTime) {
    let (index, exists) = tt_timings_find_lower_index(times, time);
    if exists {
        return;
    }
    times.insert(index, time);
}

/// Resolves parallel child timings against parent `reference` (`tt_timings_MergeParallel`).
pub fn tt_timings_merge_parallel(reference: &TtTimings, local: &mut TtTimings) {
    if local.begin.is_valid() {
        local.begin = local.begin.add(reference.begin);
    } else {
        local.begin = reference.begin;
    }

    if local.end.is_valid() {
        local.end = local.end.add(reference.begin);
    } else if local.dur.is_valid() && local.begin.is_valid() {
        local.end = local.begin.add(local.dur);
    } else {
        local.end = reference.end;
    }

    /* Enforce contained duration */
    if reference.end.is_valid() && local.end.compare(&reference.end) > 0 {
        local.end = reference.end;
    }

    /* Just for consistency */
    if local.begin.is_valid() && local.end.is_valid() {
        local.dur = local.end.sub(local.begin);
    }
}

/// Resolves sequential child timings against `restrict` and `prev_ref` (`tt_timings_MergeSequential`).
pub fn tt_timings_merge_sequential(
    restrict: &TtTimings,
    prev_ref: &TtTimings,
    local: &mut TtTimings,
) {
    if local.begin.is_valid() {
        local.begin = local.begin.add(prev_ref.end);
    } else {
        local.begin = prev_ref.end;
    }

    if local.end.is_valid() {
        local.end = local.end.add(prev_ref.end);
    } else if local.dur.is_valid() && local.begin.is_valid() {
        local.end = local.begin.add(local.dur);
    }

    /* Enforce contained duration */
    if restrict.end.is_valid() && local.end.compare(&restrict.end) > 0 {
        local.end = restrict.end;
    }

    /* Just for consistency */
    if local.begin.is_valid() && local.end.is_valid() {
        local.dur = local.end.sub(local.begin);
    }
}

/// Safe arena owning all TTML element and text nodes.
#[derive(Debug, Clone, Default)]
pub struct TtNodeTree {
    nodes: Vec<Option<TtBaseNode>>,
}

impl TtNodeTree {
    pub fn new() -> Self {
        Self { nodes: Vec::new() }
    }

    pub fn get(&self, id: TtNodeId) -> Option<&TtBaseNode> {
        self.nodes.get(id.0).and_then(|slot| slot.as_ref())
    }

    pub fn get_element(&self, id: TtNodeId) -> Option<&TtElementNode> {
        match self.get(id) {
            Some(TtBaseNode::Element(el)) => Some(el),
            _ => None,
        }
    }

    pub fn get_element_mut(&mut self, id: TtNodeId) -> Option<&mut TtElementNode> {
        match self.nodes.get_mut(id.0).and_then(|slot| slot.as_mut()) {
            Some(TtBaseNode::Element(el)) => Some(el),
            _ => None,
        }
    }

    pub fn get_text(&self, id: TtNodeId) -> Option<&TtTextNode> {
        match self.get(id) {
            Some(TtBaseNode::Text(t)) => Some(t),
            _ => None,
        }
    }

    fn alloc_node(&mut self, node: TtBaseNode) -> TtNodeId {
        let id = TtNodeId(self.nodes.len());
        self.nodes.push(Some(node));
        id
    }

    fn parent_add_child(&mut self, parent: TtNodeId, child: TtNodeId) {
        let Some(parent_el) = self.get_element_mut(parent) else {
            return;
        };
        if parent_el.first_child.is_none() {
            parent_el.first_child = Some(child);
            return;
        }
        let mut cur = parent_el.first_child;
        let mut last = None;
        while let Some(cid) = cur {
            last = Some(cid);
            cur = self.get(cid).and_then(|n| n.next_sibling());
        }
        if let Some(last_id) = last {
            if let Some(Some(slot)) = self.nodes.get_mut(last_id.0) {
                slot.set_next_sibling(Some(child));
            }
        }
    }

    /// Walks up parent chain to inherit the nearest explicit namespace (`tt_node_InheritNS`).
    pub fn inherit_ns(&self, mut node: Option<TtNodeId>) -> Option<&str> {
        while let Some(nid) = node {
            let el = self.get_element(nid)?;
            if let Some(ref ns) = el.namespace {
                return Some(ns.as_str());
            }
            node = el.parent;
        }
        None
    }

    /// Matches element local name and inherited/explicit namespace (`tt_node_Match`).
    pub fn node_match(&self, node: TtNodeId, name: &str, namespace: Option<&str>) -> bool {
        let Some(el) = self.get_element(node) else {
            return false;
        };
        let node_local = tt_local_name(&el.node_name);
        let name_local = tt_local_name(name);
        if name_local != node_local {
            return false;
        }

        let node_ns = match el.namespace.as_deref() {
            Some(ns) => Some(ns),
            None => self.inherit_ns(el.parent),
        };
        match (namespace, node_ns) {
            (Some(a), Some(b)) => a == b,
            (None, None) => true,
            _ => false,
        }
    }

    /// Retrieves an attribute value by name and optional namespace URI (`tt_node_GetAttribute`).
    pub fn node_get_attribute<'a>(
        &'a self,
        nss: &TtNamespaces,
        node: TtNodeId,
        name: &str,
        namespace: Option<&str>,
    ) -> Option<&'a str> {
        let el = self.get_element(node)?;
        if let Some(ns_uri) = namespace {
            let prefix = nss.get_prefix(ns_uri)?;
            let qualified = format!("{prefix}:{name}");
            el.attr_dict.get(&qualified).map(|s| s.as_str())
        } else {
            el.attr_dict.get(name).map(|s| s.as_str())
        }
    }

    /// Returns true if the element node has at least one child (`tt_node_HasChild`).
    pub fn node_has_child(&self, node: TtNodeId) -> bool {
        self.get_element(node)
            .is_some_and(|el| el.first_child.is_some())
    }

    /// Adds or replaces an attribute on an element node (`tt_node_AddAttribute`).
    pub fn node_add_attribute(
        &mut self,
        node: TtNodeId,
        key: &str,
        value: &str,
    ) -> VlcResult<()> {
        let el = self
            .get_element_mut(node)
            .ok_or_else(|| VlcError::InvalidArg("node is not an element".to_string()))?;
        el.attr_dict.insert(key.to_string(), value.to_string());
        Ok(())
    }

    /// Removes an attribute from an element node (`tt_node_RemoveAttribute`).
    pub fn node_remove_attribute(&mut self, node: TtNodeId, key: &str) {
        if let Some(el) = self.get_element_mut(node) {
            el.attr_dict.remove(key);
        }
    }

    /// Creates a new element node (`tt_node_New`).
    pub fn node_new(
        &mut self,
        parent: Option<TtNodeId>,
        node_name: &str,
        namespace: Option<&str>,
    ) -> TtNodeId {
        let parent_ns = self.inherit_ns(parent).map(str::to_string);
        let stored_ns = match (namespace, parent_ns.as_deref()) {
            (Some(ns), Some(pns)) if ns == pns => None,
            (Some(ns), _) => Some(ns.to_string()),
            (None, _) => None,
        };
        let node = TtBaseNode::Element(TtElementNode {
            parent,
            first_child: None,
            next_sibling: None,
            node_name: node_name.to_string(),
            timings: TtTimings::default(),
            attr_dict: HashMap::new(),
            namespace: stored_ns,
        });
        let id = self.alloc_node(node);
        if let Some(pid) = parent {
            self.parent_add_child(pid, id);
        }
        id
    }

    /// Creates a new text node (`tt_textnode_New`).
    pub fn textnode_new(&mut self, parent: Option<TtNodeId>, text: &str) -> TtNodeId {
        let node = TtBaseNode::Text(TtTextNode {
            parent,
            next_sibling: None,
            text: text.to_string(),
        });
        let id = self.alloc_node(node);
        if let Some(pid) = parent {
            self.parent_add_child(pid, id);
        }
        id
    }

    /// Creates a new text node from at most `len` bytes of `text` (`tt_subtextnode_New`).
    pub fn subtextnode_new(
        &mut self,
        parent: Option<TtNodeId>,
        text: &str,
        len: usize,
    ) -> TtNodeId {
        let mut end = len.min(text.len());
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        self.textnode_new(parent, &text[..end])
    }

    fn detach_from_parent(&mut self, target: TtNodeId) {
        let Some(parent_id) = self.get(target).and_then(|n| n.parent()) else {
            return;
        };
        let target_next = self.get(target).and_then(|n| n.next_sibling());
        let first = self.get_element(parent_id).and_then(|p| p.first_child);
        if first == Some(target) {
            if let Some(p) = self.get_element_mut(parent_id) {
                p.first_child = target_next;
            }
            return;
        }
        let mut cur = first;
        while let Some(cid) = cur {
            let next = self.get(cid).and_then(|n| n.next_sibling());
            if next == Some(target) {
                if let Some(Some(slot)) = self.nodes.get_mut(cid.0) {
                    slot.set_next_sibling(target_next);
                }
                break;
            }
            cur = next;
        }
    }

    /// Recursively deletes a node and all its descendants (`tt_node_RecursiveDelete`).
    pub fn node_recursive_delete(&mut self, node: TtNodeId) {
        self.detach_from_parent(node);
        self.delete_subtree(node);
    }

    fn delete_subtree(&mut self, node: TtNodeId) {
        let mut cur_child = self.get_element(node).and_then(|el| el.first_child);
        while let Some(child_id) = cur_child {
            let next = self.get(child_id).and_then(|n| n.next_sibling());
            match self.get(child_id).map(|n| n.node_type()) {
                Some(TtNodeType::Text) => {
                    if let Some(slot) = self.nodes.get_mut(child_id.0) {
                        *slot = None;
                    }
                }
                Some(TtNodeType::Element) => {
                    self.delete_subtree(child_id);
                }
                None => {}
            }
            cur_child = next;
        }
        if let Some(slot) = self.nodes.get_mut(node.0) {
            *slot = None;
        }
    }

    /// Creates an element node and populates attributes and timings from `reader` (`tt_node_NewRead`).
    pub fn node_new_read<R: TtXmlReader>(
        &mut self,
        reader: &mut R,
        nss: &mut TtNamespaces,
        parent: Option<TtNodeId>,
        node_name: &str,
        namespace: Option<&str>,
    ) -> VlcResult<TtNodeId> {
        let node = self.node_new(parent, node_name, namespace);

        while let Some((key, val, ns)) = reader.next_attr_ns() {
            if let Some(ns_uri) = ns.as_deref() {
                nss.register(&key, Some(ns_uri));
            }
            if let Some(el) = self.get_element_mut(node) {
                el.attr_dict.insert(key.clone(), val.clone());
                if key.eq_ignore_ascii_case("begin") {
                    el.timings.begin = tt_parse_time(&val);
                } else if key.eq_ignore_ascii_case("end") {
                    el.timings.end = tt_parse_time(&val);
                } else if key.eq_ignore_ascii_case("dur") {
                    el.timings.dur = tt_parse_time(&val);
                } else if key.eq_ignore_ascii_case("timeContainer") {
                    el.timings.timing_type = if val == "seq" {
                        TtTimingsType::Sequential
                    } else {
                        TtTimingsType::Parallel
                    };
                }
            }
        }

        Ok(node)
    }

    /// Reads an XML subtree into `root_node` using `reader` (`tt_nodes_Read`).
    pub fn nodes_read<R: TtXmlReader>(
        &mut self,
        reader: &mut R,
        nss: &mut TtNamespaces,
        root_node: TtNodeId,
    ) -> VlcResult<()> {
        let mut depth: usize = 0;
        let mut current = root_node;

        loop {
            let (node_type, info) = reader.next_node_ns();
            /* Read empty state before reading attributes, matching upstream warning. */
            let is_empty = reader.is_empty_element();

            match node_type {
                XmlNodeType::Error | XmlNodeType::None => break,
                XmlNodeType::StartElem => {
                    let Some((node_name, node_ns)) = info else {
                        return Err(VlcError::Generic("missing element name".to_string()));
                    };
                    nss.register(&node_name, node_ns.as_deref());
                    let new_node = self.node_new_read(
                        reader,
                        nss,
                        Some(current),
                        &node_name,
                        node_ns.as_deref(),
                    )?;
                    if !is_empty {
                        current = new_node;
                        depth += 1;
                    }
                }
                XmlNodeType::Text => {
                    if let Some((text, _)) = info {
                        let _ = self.textnode_new(Some(current), &text);
                    }
                }
                XmlNodeType::EndElem => {
                    let Some((node_name, node_ns)) = info else {
                        return Err(VlcError::Generic("missing end element name".to_string()));
                    };
                    if !self.node_match(current, &node_name, node_ns.as_deref()) {
                        return Err(VlcError::Generic("mismatched end element".to_string()));
                    }
                    if depth == 0 {
                        if current != root_node {
                            return Err(VlcError::Generic("unexpected root mismatch".to_string()));
                        }
                        continue;
                    }
                    depth -= 1;
                    current = self
                        .get(current)
                        .and_then(|n| n.parent())
                        .ok_or_else(|| VlcError::Generic("missing parent node".to_string()))?;
                }
            }
        }

        Ok(())
    }

    /// Recursively resolves child node timings and collects unique sorted timepoints (`tt_timings_Resolve`).
    pub fn timings_resolve(
        &mut self,
        mut child: Option<TtNodeId>,
        container_timings: &TtTimings,
        times: &mut Vec<TtTime>,
    ) {
        let mut prev_timings: Option<TtTimings> = None;

        while let Some(cid) = child {
            let next = self.get(cid).and_then(|n| n.next_sibling());
            if self.get(cid).map(|n| n.node_type()) != Some(TtNodeType::Element) {
                child = next;
                continue;
            }

            let resolved_timings = {
                let Some(el) = self.get_element_mut(cid) else {
                    child = next;
                    continue;
                };
                if container_timings.timing_type == TtTimingsType::Sequential {
                    if let Some(ref prev) = prev_timings {
                        tt_timings_merge_sequential(container_timings, prev, &mut el.timings);
                    } else {
                        tt_timings_merge_parallel(container_timings, &mut el.timings);
                    }
                } else {
                    tt_timings_merge_parallel(container_timings, &mut el.timings);
                }
                el.timings
            };

            if resolved_timings.begin.is_valid() {
                tt_bsearch_insert(times, resolved_timings.begin);
            }
            if resolved_timings.end.is_valid() {
                tt_bsearch_insert(times, resolved_timings.end);
            }

            prev_timings = Some(resolved_timings);

            let grand_child = self.get_element(cid).and_then(|el| el.first_child);
            self.timings_resolve(grand_child, &resolved_timings, times);

            child = next;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone)]
    struct MockEvent {
        kind: XmlNodeType,
        name_or_text: Option<String>,
        ns: Option<String>,
        empty: bool,
        attrs: Vec<(String, String, Option<String>)>,
    }

    struct MockXmlReader {
        events: Vec<MockEvent>,
        idx: usize,
        cur_empty: bool,
        cur_attrs: Vec<(String, String, Option<String>)>,
        attr_idx: usize,
    }

    impl MockXmlReader {
        fn new(events: Vec<MockEvent>) -> Self {
            Self {
                events,
                idx: 0,
                cur_empty: false,
                cur_attrs: Vec::new(),
                attr_idx: 0,
            }
        }
    }

    impl TtXmlReader for MockXmlReader {
        fn next_node_ns(&mut self) -> (XmlNodeType, Option<(String, Option<String>)>) {
            if self.idx >= self.events.len() {
                self.cur_empty = false;
                self.cur_attrs.clear();
                self.attr_idx = 0;
                return (XmlNodeType::None, None);
            }
            let ev = &self.events[self.idx];
            self.idx += 1;
            self.cur_empty = ev.empty;
            self.cur_attrs = ev.attrs.clone();
            self.attr_idx = 0;
            let info = ev
                .name_or_text
                .as_ref()
                .map(|s| (s.clone(), ev.ns.clone()));
            (ev.kind, info)
        }

        fn is_empty_element(&self) -> bool {
            self.cur_empty
        }

        fn next_attr_ns(&mut self) -> Option<(String, String, Option<String>)> {
            if self.attr_idx >= self.cur_attrs.len() {
                return None;
            }
            let attr = self.cur_attrs[self.attr_idx].clone();
            self.attr_idx += 1;
            Some(attr)
        }
    }

    #[test]
    fn namespaces_register_and_lookup() {
        let mut nss = TtNamespaces::new();
        nss.register("tt:p", Some(TT_NS));
        nss.register("tts:color", Some(TT_NS_STYLING));
        nss.register("tt:span", Some(TT_NS)); // duplicate URI ignored
        nss.register("root", Some("urn:default"));

        assert_eq!(nss.get_prefix(TT_NS), Some("tt"));
        assert_eq!(nss.get_prefix(TT_NS_STYLING), Some("tts"));
        assert_eq!(nss.get_prefix("urn:default"), Some(""));

        assert_eq!(nss.get_uri("tt:body"), Some(TT_NS));
        assert_eq!(nss.get_uri("tt"), Some(TT_NS));
        assert_eq!(nss.get_uri("tts:fontSize"), Some(TT_NS_STYLING));
        assert_eq!(nss.get_uri("unknown:tag"), None);
        assert_eq!(nss.get_uri(""), Some("urn:default"));

        nss.clean();
        assert!(nss.nodes.is_empty());
    }

    #[test]
    fn parse_time_clock_and_offset_variants() {
        let t_hms = tt_parse_time("01:02:03");
        assert!(t_hms.is_valid());
        assert_eq!(t_hms.convert(), vlc_tick_from_sec(3723));

        let t_frac = tt_parse_time("00:00:01.25");
        assert_eq!(t_frac.convert(), vlc_tick_from_sec(1) + 250_000);

        let t_frames = tt_parse_time("00:00:02:15");
        assert_eq!(t_frames.base, vlc_tick_from_sec(2));
        assert_eq!(t_frames.frames, 15);
        assert_eq!(t_frames.convert(), vlc_tick_from_sec(2) + 500_000);

        assert_eq!(tt_parse_time("1500ms").convert(), vlc_tick_from_ms(1500));
        assert_eq!(tt_parse_time("2.5s").convert(), 2_500_000);
        assert_eq!(tt_parse_time("1.5m").convert(), vlc_tick_from_sec(90));
        assert_eq!(tt_parse_time("0.5h").convert(), vlc_tick_from_sec(1800));

        let t_f = tt_parse_time("15f");
        assert_eq!(t_f.base, 0);
        assert_eq!(t_f.frames, 15);
        assert_eq!(t_f.convert(), 500_000);

        assert!(!tt_parse_time("not_a_time").is_valid());
    }

    #[test]
    fn timings_contains_and_bsearch_insert() {
        let range = TtTimings {
            timing_type: TtTimingsType::Parallel,
            begin: TtTime::create(vlc_tick_from_sec(1)),
            end: TtTime::create(vlc_tick_from_sec(5)),
            dur: TtTime::INVALID,
        };
        assert!(!tt_timings_contains(&range, &TtTime::create(500_000)));
        assert!(tt_timings_contains(&range, &TtTime::create(1_000_000)));
        assert!(tt_timings_contains(&range, &TtTime::create(3_000_000)));
        assert!(!tt_timings_contains(&range, &TtTime::create(5_000_000)));

        let mut times = Vec::new();
        tt_bsearch_insert(&mut times, TtTime::create(3_000_000));
        tt_bsearch_insert(&mut times, TtTime::create(1_000_000));
        tt_bsearch_insert(&mut times, TtTime::create(3_000_000));
        tt_bsearch_insert(&mut times, TtTime::create(2_000_000));
        assert_eq!(
            times,
            vec![
                TtTime::create(1_000_000),
                TtTime::create(2_000_000),
                TtTime::create(3_000_000),
            ]
        );
    }

    #[test]
    fn node_tree_attributes_inheritance_and_delete() {
        let mut nss = TtNamespaces::new();
        nss.register("tts:color", Some(TT_NS_STYLING));

        let mut tree = TtNodeTree::new();
        let root = tree.node_new(None, "tt", Some(TT_NS));
        let body = tree.node_new(Some(root), "body", Some(TT_NS));
        let p = tree.node_new(Some(body), "tt:p", Some(TT_NS));
        let txt = tree.subtextnode_new(Some(p), "Hello world", 5);

        assert!(tree.node_has_child(root));
        assert!(tree.node_match(p, "p", Some(TT_NS)));
        assert!(!tree.node_match(p, "span", Some(TT_NS)));
        assert_eq!(tree.get_text(txt).map(|t| t.text.as_str()), Some("Hello"));

        tree.node_add_attribute(p, "tts:color", "yellow").unwrap();
        assert_eq!(
            tree.node_get_attribute(&nss, p, "color", Some(TT_NS_STYLING)),
            Some("yellow")
        );
        tree.node_remove_attribute(p, "tts:color");
        assert_eq!(
            tree.node_get_attribute(&nss, p, "color", Some(TT_NS_STYLING)),
            None
        );

        tree.node_recursive_delete(body);
        assert!(!tree.node_has_child(root));
        assert!(tree.get(p).is_none());
        assert!(tree.get(txt).is_none());
    }

    #[test]
    fn nodes_read_and_timings_resolve_seq_and_par() {
        let mut tree = TtNodeTree::new();
        let mut nss = TtNamespaces::new();
        let root = tree.node_new(None, "tt", Some(TT_NS));

        let mut reader = MockXmlReader::new(vec![
            MockEvent {
                kind: XmlNodeType::StartElem,
                name_or_text: Some("body".to_string()),
                ns: Some(TT_NS.to_string()),
                empty: false,
                attrs: vec![
                    ("begin".to_string(), "1s".to_string(), None),
                    ("timeContainer".to_string(), "seq".to_string(), None),
                ],
            },
            MockEvent {
                kind: XmlNodeType::StartElem,
                name_or_text: Some("p".to_string()),
                ns: Some(TT_NS.to_string()),
                empty: false,
                attrs: vec![("dur".to_string(), "2s".to_string(), None)],
            },
            MockEvent {
                kind: XmlNodeType::Text,
                name_or_text: Some("Line 1".to_string()),
                ns: None,
                empty: false,
                attrs: vec![],
            },
            MockEvent {
                kind: XmlNodeType::EndElem,
                name_or_text: Some("p".to_string()),
                ns: Some(TT_NS.to_string()),
                empty: false,
                attrs: vec![],
            },
            MockEvent {
                kind: XmlNodeType::StartElem,
                name_or_text: Some("p".to_string()),
                ns: Some(TT_NS.to_string()),
                empty: true,
                attrs: vec![("dur".to_string(), "3s".to_string(), None)],
            },
            MockEvent {
                kind: XmlNodeType::EndElem,
                name_or_text: Some("body".to_string()),
                ns: Some(TT_NS.to_string()),
                empty: false,
                attrs: vec![],
            },
            MockEvent {
                kind: XmlNodeType::EndElem,
                name_or_text: Some("tt".to_string()),
                ns: Some(TT_NS.to_string()),
                empty: false,
                attrs: vec![],
            },
        ]);

        tree.nodes_read(&mut reader, &mut nss, root).unwrap();

        let container = TtTimings {
            timing_type: TtTimingsType::Parallel,
            begin: TtTime::create(0),
            end: TtTime::INVALID,
            dur: TtTime::INVALID,
        };
        let first = tree.get_element(root).and_then(|el| el.first_child);
        let mut times = Vec::new();
        tree.timings_resolve(first, &container, &mut times);

        assert_eq!(
            times,
            vec![
                TtTime::create(vlc_tick_from_sec(1)),
                TtTime::create(vlc_tick_from_sec(3)),
                TtTime::create(vlc_tick_from_sec(6)),
            ]
        );
    }
}
