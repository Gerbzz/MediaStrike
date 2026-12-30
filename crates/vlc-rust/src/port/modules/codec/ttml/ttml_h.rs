//! Pure-Rust port of `videolan/vlc` `modules/codec/ttml/ttml.h` — TTML helpers.
//!
//! Upstream source: `modules/codec/ttml/ttml.h` (Copyright (C) 2017 VLC authors and VideoLAN).
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::prelude::*;

/// Module entry-point contract for the TTML demuxer (`tt_OpenDemux`, `tt_CloseDemux`).
pub trait TtmlDemuxModule {
    /// Opens the TTML demuxer (`tt_OpenDemux`).
    fn open_demux(&mut self) -> VlcResult<()>;
    /// Closes the TTML demuxer (`tt_CloseDemux`).
    fn close_demux(&mut self);
}

/// Module entry-point contract for the TTML SPU decoder (`tt_OpenDecoder`).
pub trait TtmlDecoderModule {
    /// Opens the TTML subtitle decoder (`tt_OpenDecoder`).
    fn open_decoder(&mut self) -> VlcResult<()>;
}

/// Module entry-point contract for the TTML SPU encoder (`tt_OpenEncoder`).
pub trait TtmlEncoderModule {
    /// Opens the TTML subtitle encoder (`tt_OpenEncoder`).
    fn open_encoder(&mut self) -> VlcResult<()>;
}

/// Unspecified TTML `timeContainer` mode (`TT_TIMINGS_UNSPEC`).
pub const TT_TIMINGS_UNSPEC: u8 = 0;
/// Parallel TTML `timeContainer` mode (`TT_TIMINGS_PARALLEL`).
pub const TT_TIMINGS_PARALLEL: u8 = 1;
/// Sequential TTML `timeContainer` mode (`TT_TIMINGS_SEQUENTIAL`).
pub const TT_TIMINGS_SEQUENTIAL: u8 = 2;

/// Default TTML frame rate used for frame-based time expressions (`TT_FRAME_RATE`).
pub const TT_FRAME_RATE: u32 = 30;

/// TTML container timing mode.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum TtTimingsType {
    #[default]
    Unspecified = TT_TIMINGS_UNSPEC,
    Parallel = TT_TIMINGS_PARALLEL,
    Sequential = TT_TIMINGS_SEQUENTIAL,
}

impl TtTimingsType {
    /// Converts a raw `u8` timing container tag into [`TtTimingsType`].
    pub const fn from_u8(val: u8) -> Self {
        match val {
            TT_TIMINGS_PARALLEL => Self::Parallel,
            TT_TIMINGS_SEQUENTIAL => Self::Sequential,
            _ => Self::Unspecified,
        }
    }
}

/// Converts a sample/frame count at `samp_rate` Hz into `VlcTick` (`vlc_tick_from_samples`).
#[inline]
pub const fn vlc_tick_from_samples(samples: i64, samp_rate: u32) -> VlcTick {
    if samp_rate == 0 {
        0
    } else {
        (CLOCK_FREQ * samples) / (samp_rate as i64)
    }
}

/// TTML timestamp split into base tick and sub-second frame count (`tt_time_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct TtTime {
    pub base: VlcTick,
    pub frames: u32,
}

/// C-compatible alias for [`TtTime`].
pub type tt_time_t = TtTime;

impl Default for TtTime {
    fn default() -> Self {
        Self::init()
    }
}

impl TtTime {
    /// Returns an uninitialized/invalid `TtTime` (`base = -1, frames = 0`).
    #[inline]
    pub const fn init() -> Self {
        Self { base: -1, frames: 0 }
    }

    /// Resets this timestamp to the invalid sentinel (`tt_time_Init`).
    #[inline]
    pub fn reset(&mut self) {
        self.base = -1;
        self.frames = 0;
    }

    /// Creates a valid `TtTime` from a base tick (`tt_time_Create`).
    #[inline]
    pub const fn create(base: VlcTick) -> Self {
        Self { base, frames: 0 }
    }

    /// Returns `true` if the timestamp has a valid base (`tt_time_Valid`).
    #[inline]
    pub const fn is_valid(&self) -> bool {
        self.base != -1
    }

    /// Converts this `TtTime` into a `VlcTick` using [`TT_FRAME_RATE`] (`tt_time_Convert`).
    #[inline]
    pub const fn convert(&self) -> VlcTick {
        if !self.is_valid() {
            VLC_TICK_INVALID
        } else {
            self.base + vlc_tick_from_samples(self.frames as i64, TT_FRAME_RATE)
        }
    }

    /// Compares two `TtTime` values by their converted `VlcTick` (`tt_time_Compare`).
    #[inline]
    pub fn compare(&self, other: &Self) -> Ordering {
        self.convert().cmp(&other.convert())
    }

    /// Adds two `TtTime` values, normalizing frames modulo [`TT_FRAME_RATE`] (`tt_time_Add`).
    ///
    /// Preserves the exact arithmetic sequence of upstream `tt_time_Add`.
    #[inline]
    pub const fn add_time(mut self, other: Self) -> Self {
        self.base += other.base;
        self.frames += other.frames;
        self.base += vlc_tick_from_samples(self.frames as i64, TT_FRAME_RATE);
        self.frames %= TT_FRAME_RATE;
        self
    }

    /// Subtracts `other` from `self`, borrowing whole seconds when `other.frames > self.frames` (`tt_time_Sub`).
    #[inline]
    pub const fn sub_time(mut self, other: Self) -> Self {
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

/// Initializes a `TtTime` to invalid (`tt_time_Init`).
#[inline]
pub fn tt_time_Init(t: &mut TtTime) {
    t.reset();
}

/// Creates a `TtTime` with the given base tick (`tt_time_Create`).
#[inline]
pub const fn tt_time_Create(i: VlcTick) -> TtTime {
    TtTime::create(i)
}

/// Checks whether a `TtTime` is valid (`tt_time_Valid`).
#[inline]
pub const fn tt_time_Valid(t: &TtTime) -> bool {
    t.is_valid()
}

/// Converts a `TtTime` to a `VlcTick` (`tt_time_Convert`).
#[inline]
pub const fn tt_time_Convert(t: &TtTime) -> VlcTick {
    t.convert()
}

/// Compares two `TtTime` values (`tt_time_Compare`), returning `-1`, `0`, or `1`.
#[inline]
pub fn tt_time_Compare(t1: &TtTime, t2: &TtTime) -> i32 {
    match t1.compare(t2) {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}

/// Adds two `TtTime` values (`tt_time_Add`).
#[inline]
pub const fn tt_time_Add(t1: TtTime, t2: TtTime) -> TtTime {
    t1.add_time(t2)
}

/// Subtracts `t2` from `t1` (`tt_time_Sub`).
#[inline]
pub const fn tt_time_Sub(t1: TtTime, t2: TtTime) -> TtTime {
    t1.sub_time(t2)
}

/// Resolved or raw TTML element timing bounds (`tt_timings_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct TtTimings {
    pub i_type: u8,
    pub begin: TtTime,
    pub end: TtTime,
    pub dur: TtTime,
}

/// C-compatible alias for [`TtTimings`].
pub type tt_timings_t = TtTimings;

impl Default for TtTimings {
    fn default() -> Self {
        Self::new()
    }
}

impl TtTimings {
    /// Creates an unspecified timing range with invalid `begin`, `end`, and `dur`.
    pub const fn new() -> Self {
        Self {
            i_type: TT_TIMINGS_UNSPEC,
            begin: TtTime::init(),
            end: TtTime::init(),
            dur: TtTime::init(),
        }
    }

    /// Returns the typed container mode.
    pub const fn timings_type(&self) -> TtTimingsType {
        TtTimingsType::from_u8(self.i_type)
    }

    /// Returns `true` if `time` falls within `[begin, end)` (`tt_timings_Contains`).
    pub fn contains(&self, time: &TtTime) -> bool {
        if self.end.is_valid() && self.end.compare(time) != Ordering::Greater {
            return false;
        }
        if self.begin.is_valid() && self.begin.compare(time) == Ordering::Greater {
            return false;
        }
        true
    }
}

/// Search key used during lower-bound lookup in sorted timing arrays (`struct tt_searchkey`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TtSearchKey<'a> {
    pub time: TtTime,
    pub p_last: Option<&'a TtTime>,
}

/* TTML XML namespaces */
pub const TT_NS: &str = "http://www.w3.org/ns/ttml";
pub const TT_NS_PARAMETER: &str = "http://www.w3.org/ns/ttml#parameter";
pub const TT_NS_STYLING: &str = "http://www.w3.org/ns/ttml#styling";
pub const TT_NS_METADATA: &str = "http://www.w3.org/ns/ttml#metadata";
pub const TT_NS_PROFILE: &str = "http://www.w3.org/ns/ttml/profile/";
pub const TT_NS_FEATURE: &str = "http://www.w3.org/ns/ttml/feature/";
pub const TT_NS_EXTENSION: &str = "http://www.w3.org/ns/ttml/extension/";
pub const TT_NS_XML: &str = "http://www.w3.org/XML/1998/namespace";
pub const TT_NS_SMPTE_TT_EXT: &str = "http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt";

/// Registered XML prefix-to-URI mapping entry.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct TtNamespaceEntry {
    pub prefix: String,
    pub uri: String,
}

/// Registry of XML namespaces discovered in a TTML document (`tt_namespaces_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct TtNamespaces {
    pub nodes: Vec<TtNamespaceEntry>,
}

/// C-compatible alias for [`TtNamespaces`].
pub type tt_namespaces_t = TtNamespaces;

impl TtNamespaces {
    /// Creates an empty namespace registry (`tt_namespaces_Init`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets the namespace registry (`tt_namespaces_Init`).
    pub fn init(&mut self) {
        self.nodes.clear();
    }

    /// Clears all registered namespaces (`tt_namespaces_Clean`).
    pub fn clean(&mut self) {
        self.nodes.clear();
    }

    /// Registers a prefix (extracted from a QName or raw prefix) for `uri` if `uri` is not yet registered (`tt_namespaces_Register`).
    pub fn register(&mut self, prefix_or_qname: &str, uri: &str) {
        if uri.is_empty() || self.get_prefix(uri).is_some() {
            return;
        }
        let prefix = match prefix_or_qname.split_once(':') {
            Some((p, _)) => p.to_string(),
            None => String::new(),
        };
        self.nodes.push(TtNamespaceEntry {
            prefix,
            uri: uri.to_string(),
        });
    }

    /// Looks up the URI for a QName (`prefix:local`) or bare prefix (`tt_namespaces_GetURI`).
    pub fn get_uri(&self, qname_or_prefix: &str) -> Option<&str> {
        let query_prefix = match qname_or_prefix.split_once(':') {
            Some((p, _)) => p,
            None => qname_or_prefix,
        };
        self.nodes
            .iter()
            .find(|ns| ns.prefix == query_prefix)
            .map(|ns| ns.uri.as_str())
    }

    /// Looks up the registered prefix for a namespace URI (`tt_namespaces_GetPrefix`).
    pub fn get_prefix(&self, uri: &str) -> Option<&str> {
        self.nodes
            .iter()
            .find(|ns| ns.uri == uri)
            .map(|ns| ns.prefix.as_str())
    }
}

/// Initializes a [`TtNamespaces`] registry (`tt_namespaces_Init`).
pub fn tt_namespaces_Init(nss: &mut TtNamespaces) {
    nss.init();
}

/// Cleans a [`TtNamespaces`] registry (`tt_namespaces_Clean`).
pub fn tt_namespaces_Clean(nss: &mut TtNamespaces) {
    nss.clean();
}

/// Registers a namespace prefix/URI pair (`tt_namespaces_Register`).
pub fn tt_namespaces_Register(nss: &mut TtNamespaces, prefix: &str, uri: Option<&str>) {
    if let Some(u) = uri {
        nss.register(prefix, u);
    }
}

/// Returns the URI associated with a QName or prefix (`tt_namespaces_GetURI`).
pub fn tt_namespaces_GetURI<'a>(nss: &'a TtNamespaces, qn: &str) -> Option<&'a str> {
    nss.get_uri(qn)
}

/// Returns the prefix associated with a namespace URI (`tt_namespaces_GetPrefix`).
pub fn tt_namespaces_GetPrefix<'a>(nss: &'a TtNamespaces, uri: &str) -> Option<&'a str> {
    nss.get_prefix(uri)
}

/// TTML DOM element node tag (`TT_NODE_TYPE_ELEMENT`).
pub const TT_NODE_TYPE_ELEMENT: u8 = 0;
/// TTML DOM text node tag (`TT_NODE_TYPE_TEXT`).
pub const TT_NODE_TYPE_TEXT: u8 = 1;

/// TTML DOM node kind.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum TtNodeType {
    Element = TT_NODE_TYPE_ELEMENT,
    Text = TT_NODE_TYPE_TEXT,
}

/// Common base header shared by TTML element and text nodes (`tt_basenode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TtBaseNode {
    pub i_type: u8,
}

/// C-compatible alias for [`TtBaseNode`].
pub type tt_basenode_t = TtBaseNode;

/// Owned child node in a TTML DOM tree (replaces intrusive `tt_basenode_t` linked lists).
#[derive(Debug, Clone, PartialEq)]
pub enum TtNodeChild {
    Element(TtNode),
    Text(TtTextNode),
}

impl TtNodeChild {
    /// Returns the numeric node type tag (`TT_NODE_TYPE_ELEMENT` or `TT_NODE_TYPE_TEXT`).
    pub const fn node_type(&self) -> u8 {
        match self {
            Self::Element(n) => n.i_type,
            Self::Text(t) => t.i_type,
        }
    }

    /// Returns a reference to the element node if this child is an element.
    pub const fn as_element(&self) -> Option<&TtNode> {
        match self {
            Self::Element(n) => Some(n),
            Self::Text(_) => None,
        }
    }

    /// Returns a mutable reference to the element node if this child is an element.
    pub fn as_element_mut(&mut self) -> Option<&mut TtNode> {
        match self {
            Self::Element(n) => Some(n),
            Self::Text(_) => None,
        }
    }

    /// Returns a reference to the text node if this child is text.
    pub const fn as_text(&self) -> Option<&TtTextNode> {
        match self {
            Self::Element(_) => None,
            Self::Text(t) => Some(t),
        }
    }
}

/// TTML element node (`tt_node_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct TtNode {
    pub i_type: u8,
    pub children: Vec<TtNodeChild>,
    pub psz_node_name: String,
    pub timings: TtTimings,
    pub attr_dict: BTreeMap<String, String>,
    pub psz_namespace: Option<String>,
}

/// C-compatible alias for [`TtNode`].
pub type tt_node_t = TtNode;

/// TTML character data node (`tt_textnode_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TtTextNode {
    pub i_type: u8,
    pub psz_text: String,
}

/// C-compatible alias for [`TtTextNode`].
pub type tt_textnode_t = TtTextNode;

/// Extracts the local name from an XML QName (`tt_LocalName`).
#[inline]
pub fn tt_LocalName(qname: &str) -> &str {
    match qname.split_once(':') {
        Some((_, local)) => local,
        None => qname,
    }
}

/// Alias for [`tt_LocalName`].
#[inline]
pub fn tt_local_name(qname: &str) -> &str {
    tt_LocalName(qname)
}

impl TtTextNode {
    /// Creates a new text node (`tt_textnode_New`).
    pub fn new(text: &str) -> Self {
        Self {
            i_type: TT_NODE_TYPE_TEXT,
            psz_text: text.to_string(),
        }
    }

    /// Creates a new text node from at most `len` bytes of `text`, respecting UTF-8 boundaries (`tt_subtextnode_New`).
    pub fn from_len(text: &str, len: usize) -> Self {
        let clamped = len.min(text.len());
        let mut end = clamped;
        while end > 0 && !text.is_char_boundary(end) {
            end -= 1;
        }
        Self {
            i_type: TT_NODE_TYPE_TEXT,
            psz_text: text[..end].to_string(),
        }
    }
}

impl TtNode {
    /// Creates a new TTML element node (`tt_node_New`).
    pub fn new(node_name: &str, namespace: Option<&str>) -> Self {
        Self::new_with_parent_ns(None, node_name, namespace)
    }

    /// Creates a new TTML element node, omitting redundant namespace storage if identical to `parent_ns`.
    pub fn new_with_parent_ns(
        parent_ns: Option<&str>,
        node_name: &str,
        namespace: Option<&str>,
    ) -> Self {
        let stored_ns = match (namespace, parent_ns) {
            (Some(ns), Some(pns)) if ns == pns => None,
            (Some(ns), _) => Some(ns.to_string()),
            (None, _) => None,
        };
        Self {
            i_type: TT_NODE_TYPE_ELEMENT,
            children: Vec::new(),
            psz_node_name: node_name.to_string(),
            timings: TtTimings::new(),
            attr_dict: BTreeMap::new(),
            psz_namespace: stored_ns,
        }
    }

    /// Appends a child element node, preserving inherited namespace compression, and returns it mutably.
    pub fn append_element(&mut self, node_name: &str, namespace: Option<&str>) -> &mut TtNode {
        let child = TtNode::new_with_parent_ns(self.psz_namespace.as_deref(), node_name, namespace);
        self.children.push(TtNodeChild::Element(child));
        match self.children.last_mut() {
            Some(TtNodeChild::Element(node)) => node,
            _ => unreachable!(),
        }
    }

    /// Appends a text node child and returns a mutable reference to it.
    pub fn append_text(&mut self, text: &str) -> &mut TtTextNode {
        self.children.push(TtNodeChild::Text(TtTextNode::new(text)));
        match self.children.last_mut() {
            Some(TtNodeChild::Text(node)) => node,
            _ => unreachable!(),
        }
    }

    /// Returns `true` if the node contains at least one child (`tt_node_HasChild`).
    pub fn has_child(&self) -> bool {
        !self.children.is_empty()
    }

    /// Inserts or updates an attribute (`tt_node_AddAttribute`).
    pub fn add_attribute(&mut self, key: &str, value: &str) {
        self.attr_dict.insert(key.to_string(), value.to_string());
    }

    /// Removes an attribute by key (`tt_node_RemoveAttribute`).
    pub fn remove_attribute(&mut self, key: &str) {
        self.attr_dict.remove(key);
    }

    /// Clears all descendants (`tt_node_RecursiveDelete`).
    pub fn recursive_delete(&mut self) {
        self.children.clear();
    }

    /// Checks whether this node matches `name` (local-name comparison) and `namespace`,
    /// falling back to `inherited_ns` if this node inherits its parent's namespace (`tt_node_Match`).
    pub fn match_node(
        &self,
        inherited_ns: Option<&str>,
        name: &str,
        namespace: Option<&str>,
    ) -> bool {
        if tt_LocalName(&self.psz_node_name) != tt_LocalName(name) {
            return false;
        }
        let node_ns = self.psz_namespace.as_deref().or(inherited_ns);
        match (namespace, node_ns) {
            (Some(a), Some(b)) => a == b,
            (None, None) => true,
            _ => false,
        }
    }

    /// Retrieves an attribute value by local name and optional namespace URI (`tt_node_GetAttribute`).
    pub fn get_attribute(
        &self,
        nss: &TtNamespaces,
        name: &str,
        namespace: Option<&str>,
    ) -> Option<&str> {
        if let Some(ns) = namespace {
            let prefix = nss.get_prefix(ns)?;
            let qualified = format!("{prefix}:{name}");
            self.attr_dict.get(&qualified).map(String::as_str)
        } else {
            self.attr_dict.get(name).map(String::as_str)
        }
    }
}

/// Creates a text node (`tt_textnode_New`), optionally attaching it to `parent`.
pub fn tt_textnode_New(parent: Option<&mut TtNode>, text: &str) -> TtTextNode {
    let node = TtTextNode::new(text);
    if let Some(p) = parent {
        p.children.push(TtNodeChild::Text(node.clone()));
    }
    node
}

/// Creates a sub-string text node (`tt_subtextnode_New`), optionally attaching it to `parent`.
pub fn tt_subtextnode_New(parent: Option<&mut TtNode>, text: &str, len: usize) -> TtTextNode {
    let node = TtTextNode::from_len(text, len);
    if let Some(p) = parent {
        p.children.push(TtNodeChild::Text(node.clone()));
    }
    node
}

/// Creates an element node (`tt_node_New`).
pub fn tt_node_New(
    parent_ns: Option<&str>,
    node_name: &str,
    namespace: Option<&str>,
) -> TtNode {
    TtNode::new_with_parent_ns(parent_ns, node_name, namespace)
}

/// Checks whether a node matches a name and namespace (`tt_node_Match`).
pub fn tt_node_Match(
    node: &TtNode,
    inherited_ns: Option<&str>,
    name: &str,
    namespace: Option<&str>,
) -> bool {
    node.match_node(inherited_ns, name, namespace)
}

/// Retrieves a node attribute (`tt_node_GetAttribute`).
pub fn tt_node_GetAttribute<'a>(
    nss: &TtNamespaces,
    node: &'a TtNode,
    name: &str,
    namespace: Option<&str>,
) -> Option<&'a str> {
    node.get_attribute(nss, name, namespace)
}

/// Returns `true` if `node` has child nodes (`tt_node_HasChild`).
pub fn tt_node_HasChild(node: &TtNode) -> bool {
    node.has_child()
}

/// Adds an attribute to `node` (`tt_node_AddAttribute`).
pub fn tt_node_AddAttribute(node: &mut TtNode, key: &str, value: &str) -> VlcResult<()> {
    node.add_attribute(key, value);
    Ok(())
}

/// Removes an attribute from `node` (`tt_node_RemoveAttribute`).
pub fn tt_node_RemoveAttribute(node: &mut TtNode, key: &str) {
    node.remove_attribute(key);
}

/// XML reader event kind used by [`TtXmlReader`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum TtXmlEvent {
    None,
    StartElem {
        name: String,
        namespace: Option<String>,
        empty: bool,
    },
    EndElem {
        name: String,
        namespace: Option<String>,
    },
    Text(String),
}

/// Pure-Rust XML stream abstraction mirroring VLC's `xml_reader_t` for TTML DOM parsing.
pub trait TtXmlReader {
    /// Reads the next XML node event (`xml_ReaderNextNodeNS` + `xml_ReaderIsEmptyElement`).
    fn next_node_ns(&mut self) -> VlcResult<TtXmlEvent>;
    /// Reads the next attribute `(key, value, namespace)` of the current start element (`xml_ReaderNextAttrNS`).
    fn next_attr_ns(&mut self) -> Option<(String, String, Option<String>)>;
}

/// Parses a TTML clock-time or offset-time string (`tt_ParseTime`).
pub fn tt_parse_time(s: &str) -> TtTime {
    let trimmed = s.trim();
    let mut t = TtTime::init();

    // Clock time: H:MM:SS[.frac | :frames]
    let parts: Vec<&str> = trimmed.split(':').collect();
    if parts.len() == 3 || parts.len() == 4 {
        if let (Ok(h1), Ok(m1)) = (parts[0].parse::<u64>(), parts[1].parse::<u64>()) {
            if parts[1].len() <= 2 && m1 < 60 {
                if parts.len() == 4 {
                    if let (Ok(s1), Ok(frames)) =
                        (parts[2].parse::<u64>(), parts[3].parse::<u32>())
                    {
                        if parts[2].len() <= 2 && s1 < 60 {
                            t.base = vlc_tick_from_sec((h1 * 3600 + m1 * 60 + s1) as i64);
                            t.frames = frames;
                            return t;
                        }
                    }
                } else if let Some((sec_part, frac_part)) = parts[2].split_once('.') {
                    if frac_part.is_ascii() {
                        let frac_digits = &frac_part[..frac_part.len().min(9)];
                        if let (Ok(s1), Ok(d1)) = (sec_part.parse::<u64>(), frac_digits.parse::<u64>())
                        {
                            if sec_part.len() <= 2 && s1 < 60 {
                                t.base = vlc_tick_from_sec((h1 * 3600 + m1 * 60 + s1) as i64);
                                if d1 > 0 && !frac_digits.is_empty() {
                                    let den = 10u64.pow(frac_digits.len() as u32);
                                    t.base += (CLOCK_FREQ * (d1 as i64)) / (den as i64);
                                }
                                return t;
                            }
                        }
                    }
                } else if let Ok(s1) = parts[2].parse::<u64>() {
                    if parts[2].len() <= 2 && s1 < 60 {
                        t.base = vlc_tick_from_sec((h1 * 3600 + m1 * 60 + s1) as i64);
                        return t;
                    }
                }
            }
        }
    }

    // Offset time: `<float>(ms|m|s|h|f)`
    let num_end = trimmed
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '+' || c == '-' || c == 'e' || c == 'E'))
        .unwrap_or(trimmed.len());
    if num_end > 0 && num_end < trimmed.len() {
        if let Ok(v) = trimmed[..num_end].parse::<f64>() {
            let unit = &trimmed[num_end..];
            if unit.starts_with("ms") {
                t.base = (v * ((CLOCK_FREQ / 1_000) as f64)) as VlcTick;
            } else if unit.starts_with('m') {
                t.base = (60.0 * v * (CLOCK_FREQ as f64)) as VlcTick;
            } else if unit.starts_with('s') {
                t.base = (v * (CLOCK_FREQ as f64)) as VlcTick;
            } else if unit.starts_with('h') {
                t.base = (3600.0 * v * (CLOCK_FREQ as f64)) as VlcTick;
            } else if unit.starts_with('f') {
                t.base = 0;
                t.frames = if v >= 0.0 { v as u32 } else { 0 };
            }
        }
    }

    t
}

/// Reads attributes from `reader` into a newly created [`TtNode`] (`tt_node_NewRead`).
pub fn tt_node_NewRead<R: TtXmlReader>(
    reader: &mut R,
    nss: &mut TtNamespaces,
    parent_ns: Option<&str>,
    node_name: &str,
    namespace: Option<&str>,
) -> TtNode {
    let mut node = TtNode::new_with_parent_ns(parent_ns, node_name, namespace);
    while let Some((key, val, attr_ns)) = reader.next_attr_ns() {
        if let Some(ns) = attr_ns.as_deref() {
            nss.register(&key, ns);
        }
        if key.eq_ignore_ascii_case("begin") {
            node.timings.begin = tt_parse_time(&val);
        } else if key.eq_ignore_ascii_case("end") {
            node.timings.end = tt_parse_time(&val);
        } else if key.eq_ignore_ascii_case("dur") {
            node.timings.dur = tt_parse_time(&val);
        } else if key.eq_ignore_ascii_case("timeContainer") {
            node.timings.i_type = if val == "seq" {
                TT_TIMINGS_SEQUENTIAL
            } else {
                TT_TIMINGS_PARALLEL
            };
        }
        node.attr_dict.insert(key, val);
    }
    node
}

fn append_node_at_path(root: &mut TtNode, path: &[usize], child: TtNodeChild) -> Option<usize> {
    let mut cur = root;
    for &idx in path {
        cur = cur.children.get_mut(idx)?.as_element_mut()?;
    }
    let new_idx = cur.children.len();
    cur.children.push(child);
    Some(new_idx)
}

fn node_and_inherited_ns<'a>(root: &'a TtNode, path: &[usize]) -> Option<(&'a TtNode, Option<&'a str>)> {
    let mut cur = root;
    let mut inherited = cur.psz_namespace.as_deref();
    for &idx in path {
        cur = cur.children.get(idx)?.as_element()?;
        if cur.psz_namespace.is_some() {
            inherited = cur.psz_namespace.as_deref();
        }
    }
    Some((cur, inherited))
}

/// Parses an XML stream into `root_node` (`tt_nodes_Read`).
pub fn tt_nodes_Read<R: TtXmlReader>(
    reader: &mut R,
    nss: &mut TtNamespaces,
    root_node: &mut TtNode,
) -> VlcResult<()> {
    let mut path: Vec<usize> = Vec::new();

    loop {
        match reader.next_node_ns()? {
            TtXmlEvent::None => break,
            TtXmlEvent::StartElem {
                name,
                namespace,
                empty,
            } => {
                if let Some(ns) = namespace.as_deref() {
                    nss.register(&name, ns);
                }
                let parent_ns = node_and_inherited_ns(root_node, &path)
                    .and_then(|(_, ns)| ns)
                    .map(str::to_string);
                let new_node = tt_node_NewRead(
                    reader,
                    nss,
                    parent_ns.as_deref(),
                    &name,
                    namespace.as_deref(),
                );
                let idx = append_node_at_path(root_node, &path, TtNodeChild::Element(new_node))
                    .ok_or_else(|| VlcError::Generic("invalid TTML node path".into()))?;
                if !empty {
                    path.push(idx);
                }
            }
            TtXmlEvent::Text(text) => {
                let _ = append_node_at_path(root_node, &path, TtNodeChild::Text(TtTextNode::new(&text)))
                    .ok_or_else(|| VlcError::Generic("invalid TTML node path".into()))?;
            }
            TtXmlEvent::EndElem { name, namespace } => {
                let (cur, inherited) = node_and_inherited_ns(root_node, &path)
                    .ok_or_else(|| VlcError::Generic("invalid TTML node stack".into()))?;
                if !cur.match_node(inherited, &name, namespace.as_deref()) {
                    return Err(VlcError::Generic(format!(
                        "mismatched closing TTML element: {name}"
                    )));
                }
                if path.is_empty() {
                    break;
                }
                path.pop();
            }
        }
    }

    Ok(())
}

/// Checks if `time` is within `range` (`tt_timings_Contains`).
pub fn tt_timings_Contains(range: &TtTimings, time: &TtTime) -> bool {
    range.contains(time)
}

/// Finds the lower-bound index of `time` in a sorted `times` slice (`tt_timings_FindLowerIndex`).
///
/// Returns `(index, found)`. If `found` is `false`, `index` is the insertion index.
pub fn tt_timings_FindLowerIndex(times: &[TtTime], time: TtTime) -> (usize, bool) {
    if times.is_empty() {
        return (0, false);
    }
    let target = time.convert();
    match times.binary_search_by(|t| t.convert().cmp(&target)) {
        Ok(idx) => (idx, true),
        Err(idx) => (idx, false),
    }
}

fn insert_unique_sorted_time(times: &mut Vec<TtTime>, time: TtTime) {
    let (idx, exists) = tt_timings_FindLowerIndex(times, time);
    if !exists {
        times.insert(idx, time);
    }
}

fn merge_parallel(ref_timings: &TtTimings, local: &mut TtTimings) {
    if local.begin.is_valid() {
        local.begin = local.begin.add_time(ref_timings.begin);
    } else {
        local.begin = ref_timings.begin;
    }

    if local.end.is_valid() {
        local.end = local.end.add_time(ref_timings.begin);
    } else if local.dur.is_valid() && local.begin.is_valid() {
        local.end = local.begin.add_time(local.dur);
    } else {
        local.end = ref_timings.end;
    }

    if ref_timings.end.is_valid() && local.end.compare(&ref_timings.end) == Ordering::Greater {
        local.end = ref_timings.end;
    }

    if local.begin.is_valid() && local.end.is_valid() {
        local.dur = local.end.sub_time(local.begin);
    }
}

fn merge_sequential(
    restrict_timings: &TtTimings,
    prev_timings: &TtTimings,
    local: &mut TtTimings,
) {
    if local.begin.is_valid() {
        local.begin = local.begin.add_time(prev_timings.end);
    } else {
        local.begin = prev_timings.end;
    }

    if local.end.is_valid() {
        local.end = local.end.add_time(prev_timings.end);
    } else if local.dur.is_valid() && local.begin.is_valid() {
        local.end = local.begin.add_time(local.dur);
    }

    if restrict_timings.end.is_valid()
        && local.end.compare(&restrict_timings.end) == Ordering::Greater
    {
        local.end = restrict_timings.end;
    }

    if local.begin.is_valid() && local.end.is_valid() {
        local.dur = local.end.sub_time(local.begin);
    }
}

/// Resolves relative child timings against `container_timings` and collects all unique sorted boundary timestamps (`tt_timings_Resolve`).
pub fn tt_timings_Resolve(
    children: &mut [TtNodeChild],
    container_timings: &TtTimings,
    out_times: &mut Vec<TtTime>,
) {
    let mut prev_timings: Option<TtTimings> = None;

    for child in children.iter_mut() {
        let Some(child_node) = child.as_element_mut() else {
            continue;
        };

        if container_timings.i_type == TT_TIMINGS_SEQUENTIAL {
            if let Some(ref prev) = prev_timings {
                merge_sequential(container_timings, prev, &mut child_node.timings);
            } else {
                merge_parallel(container_timings, &mut child_node.timings);
            }
        } else {
            merge_parallel(container_timings, &mut child_node.timings);
        }

        if child_node.timings.begin.is_valid() {
            insert_unique_sorted_time(out_times, child_node.timings.begin);
        }
        if child_node.timings.end.is_valid() {
            insert_unique_sorted_time(out_times, child_node.timings.end);
        }

        prev_timings = Some(child_node.timings);
        tt_timings_Resolve(&mut child_node.children, &child_node.timings, out_times);
    }
}

/* Encoding */

/// Formats a `TtTime` as a TTML timing expression (`tt_genTiming`).
pub fn tt_genTiming(mut t: TtTime) -> String {
    if !t.is_valid() {
        t.base = 0;
    }
    let base_nonneg = t.base.max(0) as u64;
    let frac = (base_nonneg % (CLOCK_FREQ as u64)) as u32;
    let secs = base_nonneg / (CLOCK_FREQ as u64);
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;

    if frac > 0 {
        let padded = format!("{frac:06}");
        let trimmed = padded.trim_end_matches('0');
        format!("{h:02}:{m:02}:{s:02}.{trimmed}")
    } else if t.frames > 0 {
        format!("{h:02}:{m:02}:{s:02}:{:02}", t.frames)
    } else {
        format!("{h:02}:{m:02}:{s:02}")
    }
}

fn put_xml_entities(stream: &mut String, s: &str) {
    for ch in s.chars() {
        match ch {
            '&' => stream.push_str("&amp;"),
            '<' => stream.push_str("&lt;"),
            '>' => stream.push_str("&gt;"),
            '"' => stream.push_str("&quot;"),
            '\'' => stream.push_str("&#39;"),
            _ => stream.push(ch),
        }
    }
}

/// Serializes a TTML node's attributes (and resolved `begin`/`end` when timed) into `stream` (`tt_node_AttributesToText`).
pub fn tt_node_AttributesToText(stream: &mut String, node: &TtNode) {
    let mut timed_node = false;

    for (key, value) in &node.attr_dict {
        if key == "begin" || key == "end" || key == "dur" {
            timed_node = true;
            continue;
        }
        if key == "timeContainer" {
            continue;
        }
        let _ = write!(stream, " {key}=\"");
        put_xml_entities(stream, value);
        stream.push('"');
    }

    if timed_node {
        if node.timings.begin.is_valid() {
            let formatted = tt_genTiming(node.timings.begin);
            let _ = write!(stream, " begin=\"{formatted}\"");
        }
        if node.timings.end.is_valid() {
            let formatted = tt_genTiming(node.timings.end);
            let _ = write!(stream, " end=\"{formatted}\"");
        }
    }
}

/// Serializes a TTML node subtree into `stream`, filtering elements by `playbacktime` when valid (`tt_node_ToText`).
pub fn tt_node_ToText(
    stream: &mut String,
    basenode: &TtNodeChild,
    playbacktime: Option<&TtTime>,
) {
    match basenode {
        TtNodeChild::Element(node) => {
            if let Some(pt) = playbacktime {
                if pt.is_valid() && !node.timings.contains(pt) {
                    return;
                }
            }

            stream.push('<');
            put_xml_entities(stream, &node.psz_node_name);
            tt_node_AttributesToText(stream, node);

            if node.has_child() {
                stream.push('>');
                for child in &node.children {
                    tt_node_ToText(stream, child, playbacktime);
                }
                stream.push_str("</");
                put_xml_entities(stream, &node.psz_node_name);
                stream.push('>');
            } else {
                stream.push_str("/>");
            }
        }
        TtNodeChild::Text(textnode) => {
            put_xml_entities(stream, &textnode.psz_text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockXmlReader {
        events: Vec<(TtXmlEvent, Vec<(String, String, Option<String>)>)>,
        pos: usize,
        cur_attrs: Vec<(String, String, Option<String>)>,
        attr_pos: usize,
    }

    impl MockXmlReader {
        fn new(events: Vec<(TtXmlEvent, Vec<(String, String, Option<String>)>)>) -> Self {
            Self {
                events,
                pos: 0,
                cur_attrs: Vec::new(),
                attr_pos: 0,
            }
        }
    }

    impl TtXmlReader for MockXmlReader {
        fn next_node_ns(&mut self) -> VlcResult<TtXmlEvent> {
            if self.pos >= self.events.len() {
                return Ok(TtXmlEvent::None);
            }
            let (ev, attrs) = self.events[self.pos].clone();
            self.pos += 1;
            self.cur_attrs = attrs;
            self.attr_pos = 0;
            Ok(ev)
        }

        fn next_attr_ns(&mut self) -> Option<(String, String, Option<String>)> {
            if self.attr_pos >= self.cur_attrs.len() {
                return None;
            }
            let item = self.cur_attrs[self.attr_pos].clone();
            self.attr_pos += 1;
            Some(item)
        }
    }

    #[test]
    fn constants_and_local_name() {
        assert_eq!(TT_TIMINGS_UNSPEC, 0);
        assert_eq!(TT_TIMINGS_PARALLEL, 1);
        assert_eq!(TT_TIMINGS_SEQUENTIAL, 2);
        assert_eq!(TT_FRAME_RATE, 30);
        assert_eq!(TT_NS_PARAMETER, "http://www.w3.org/ns/ttml#parameter");
        assert_eq!(TT_NS_STYLING, "http://www.w3.org/ns/ttml#styling");
        assert_eq!(tt_LocalName("tt:body"), "body");
        assert_eq!(tt_LocalName("span"), "span");
    }

    #[test]
    fn time_operations_and_conversions() {
        let invalid = TtTime::init();
        assert!(!tt_time_Valid(&invalid));
        assert_eq!(tt_time_Convert(&invalid), VLC_TICK_INVALID);

        let t1 = TtTime {
            base: vlc_tick_from_sec(2),
            frames: 15,
        };
        assert!(tt_time_Valid(&t1));
        assert_eq!(tt_time_Convert(&t1), 2_500_000);

        let t2 = TtTime {
            base: vlc_tick_from_sec(1),
            frames: 20,
        };
        let diff = tt_time_Sub(t1, t2);
        // 2s + 15f - (1s + 20f) = 0s + 25f
        assert_eq!(diff.base, 0);
        assert_eq!(diff.frames, 25);

        let sum = tt_time_Add(
            TtTime::create(vlc_tick_from_sec(3)),
            TtTime::create(vlc_tick_from_ms(500)),
        );
        assert_eq!(tt_time_Convert(&sum), 3_500_000);
        assert_eq!(tt_time_Compare(&sum, &t1), 1);
    }

    #[test]
    fn namespaces_register_and_lookup() {
        let mut nss = TtNamespaces::new();
        tt_namespaces_Register(&mut nss, "tt:p", Some(TT_NS));
        tt_namespaces_Register(&mut nss, "tts:color", Some(TT_NS_STYLING));
        // Duplicate URI ignored
        tt_namespaces_Register(&mut nss, "other:p", Some(TT_NS));

        assert_eq!(tt_namespaces_GetPrefix(&nss, TT_NS), Some("tt"));
        assert_eq!(tt_namespaces_GetURI(&nss, "tt:span"), Some(TT_NS));
        assert_eq!(tt_namespaces_GetURI(&nss, "tts"), Some(TT_NS_STYLING));
        assert_eq!(tt_namespaces_GetURI(&nss, "unknown:tag"), None);
    }

    #[test]
    fn timings_resolve_parallel_and_sequential() {
        let container = TtTimings {
            i_type: TT_TIMINGS_SEQUENTIAL,
            begin: TtTime::create(vlc_tick_from_sec(10)),
            end: TtTime::create(vlc_tick_from_sec(20)),
            dur: TtTime::init(),
        };

        let mut c1 = TtNode::new("p", Some(TT_NS));
        c1.timings.dur = TtTime::create(vlc_tick_from_sec(3));

        let mut c2 = TtNode::new("p", Some(TT_NS));
        c2.timings.begin = TtTime::create(vlc_tick_from_sec(1));
        c2.timings.dur = TtTime::create(vlc_tick_from_sec(4));

        let mut children = vec![TtNodeChild::Element(c1), TtNodeChild::Element(c2)];
        let mut times = Vec::new();
        tt_timings_Resolve(&mut children, &container, &mut times);

        assert_eq!(
            times,
            vec![
                TtTime::create(vlc_tick_from_sec(10)),
                TtTime::create(vlc_tick_from_sec(13)),
                TtTime::create(vlc_tick_from_sec(14)),
                TtTime::create(vlc_tick_from_sec(18)),
            ]
        );
        let (idx, found) = tt_timings_FindLowerIndex(&times, TtTime::create(vlc_tick_from_sec(13)));
        assert_eq!((idx, found), (1, true));
        let (idx2, found2) =
            tt_timings_FindLowerIndex(&times, TtTime::create(vlc_tick_from_sec(15)));
        assert_eq!((idx2, found2), (3, false));
    }

    #[test]
    fn xml_read_and_text_serialization() {
        let mut reader = MockXmlReader::new(vec![
            (
                TtXmlEvent::StartElem {
                    name: "tt:p".into(),
                    namespace: Some(TT_NS.into()),
                    empty: false,
                },
                vec![
                    ("begin".into(), "00:00:01.500".into(), None),
                    ("dur".into(), "2s".into(), None),
                    ("xml:id".into(), "sub1".into(), Some(TT_NS_XML.into())),
                ],
            ),
            (TtXmlEvent::Text("Hello & <world>".into()), vec![]),
            (
                TtXmlEvent::EndElem {
                    name: "tt:p".into(),
                    namespace: Some(TT_NS.into()),
                },
                vec![],
            ),
        ]);

        let mut nss = TtNamespaces::new();
        let mut root = TtNode::new("tt:div", Some(TT_NS));
        tt_nodes_Read(&mut reader, &mut nss, &mut root).expect("parse should succeed");

        let mut times = Vec::new();
        let container = TtTimings {
            i_type: TT_TIMINGS_PARALLEL,
            begin: TtTime::create(0),
            end: TtTime::create(vlc_tick_from_sec(10)),
            dur: TtTime::init(),
        };
        tt_timings_Resolve(&mut root.children, &container, &mut times);

        let p_node = root.children[0].as_element().expect("expected p element");
        assert_eq!(
            tt_node_GetAttribute(&nss, p_node, "id", Some(TT_NS_XML)),
            Some("sub1")
        );

        let mut out = String::new();
        let playback = TtTime::create(vlc_tick_from_sec(2));
        tt_node_ToText(&mut out, &root.children[0], Some(&playback));
        assert_eq!(
            out,
            "<tt:p xml:id=\"sub1\" begin=\"00:00:01.5\" end=\"00:00:03.5\">Hello &amp; &lt;world&gt;</tt:p>"
        );
    }
}
