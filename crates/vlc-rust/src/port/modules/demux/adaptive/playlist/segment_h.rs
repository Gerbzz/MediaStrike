//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/Segment.h`.
//!
//! Upstream provenance:
//! - Original file: `modules/demux/adaptive/playlist/Segment.h`
//!   (with behavioral contract from `modules/demux/adaptive/playlist/Segment.cpp`)
//! - Upstream copyright: (C) 2010 - 2011 Klagenfurt University
//!   Authors: Christopher Mueller, Christian Timmerer
//! - Upstream license: GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GPL-2.0-or-later
//!
//! This module provides a 100% safe, self-contained pure-Rust implementation of
//! adaptive playlist segment types (`ISegment`, `Segment`, `InitSegment`,
//! `IndexSegment`, `SubSegment`) and the supporting URL, byte-range, chunk,
//! and encryption primitives referenced by `Segment.h`.

use std::fmt;

use crate::prelude::*;

/// Scaled playlist time (`adaptive::stime_t`).
pub type Stime = i64;

/// Sentinel value for an unset discontinuity sequence number
/// (`std::numeric_limits<uint64_t>::max()`).
pub const DISCONTINUITY_SEQ_UNSET: u64 = u64::MAX;

/// HTTP byte range (`adaptive::http::BytesRange`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct BytesRange {
    bytes_start: usize,
    bytes_end: usize,
}

impl BytesRange {
    /// Creates an empty/invalid byte range (`0..0`).
    pub const fn new() -> Self {
        Self {
            bytes_start: 0,
            bytes_end: 0,
        }
    }

    /// Creates a byte range covering `[start, end]`.
    pub const fn from_bounds(start: usize, end: usize) -> Self {
        Self {
            bytes_start: start,
            bytes_end: end,
        }
    }

    /// Returns `true` when `bytes_start != bytes_end`.
    pub const fn is_valid(self) -> bool {
        self.bytes_start != self.bytes_end
    }

    /// Returns the inclusive start byte offset.
    pub const fn start_byte(self) -> usize {
        self.bytes_start
    }

    /// Returns the inclusive end byte offset (`0` means open-ended when `start > 0`).
    pub const fn end_byte(self) -> usize {
        self.bytes_end
    }
}

/// Adaptive HTTP chunk classification (`adaptive::http::ChunkType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ChunkType {
    #[default]
    Segment,
    Init,
    Index,
    Playlist,
    Key,
}

/// Segment encryption algorithm (`adaptive::encryption::CommonEncryption::Method`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CommonEncryptionMethod {
    #[default]
    None,
    Aes128,
    AesSample,
}

/// Encryption parameters attached to a segment or inherited from a representation
/// (`adaptive::encryption::CommonEncryption`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CommonEncryption {
    pub method: CommonEncryptionMethod,
    pub uri: String,
    pub iv: Vec<u8>,
}

impl CommonEncryption {
    /// Creates an unencrypted descriptor (`CommonEncryptionMethod::None`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Fills any missing fields in `self` from `other` (`CommonEncryption::mergeWith`).
    pub fn merge_with(&mut self, other: &CommonEncryption) {
        if self.method == CommonEncryptionMethod::None
            && other.method != CommonEncryptionMethod::None
        {
            self.method = other.method;
        }
        if self.uri.is_empty() && !other.uri.is_empty() {
            self.uri = other.uri.clone();
        }
        if self.iv.is_empty() && !other.iv.is_empty() {
            self.iv = other.iv.clone();
        }
    }
}

/// Active encryption session attached to a downloaded `SegmentChunk`
/// (`adaptive::encryption::CommonEncryptionSession`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CommonEncryptionSession {
    pub encryption: CommonEncryption,
    pub key: Vec<u8>,
    pub active: bool,
}

impl CommonEncryptionSession {
    /// Creates an inactive encryption session.
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts the encryption session against `resources` for the given `enc` parameters.
    ///
    /// Returns `false` if AES-128 is requested without a valid 16-byte key in `resources`
    /// or without a valid 16-byte IV.
    pub fn start(&mut self, resources: Option<&SharedResources>, enc: &CommonEncryption) -> bool {
        self.encryption = enc.clone();
        self.key.clear();
        self.active = false;

        if enc.method == CommonEncryptionMethod::Aes128 {
            if let Some(res) = resources {
                if let Some(k) = res.key_for_uri(&enc.uri) {
                    if k.len() == 16 && enc.iv.len() == 16 {
                        self.key = k.to_vec();
                        self.active = true;
                        return true;
                    }
                }
            }
            return false;
        }

        true
    }

    /// Closes the encryption session.
    pub fn close(&mut self) {
        self.active = false;
    }
}

/// Component of a hierarchical adaptive `Url` (`adaptive::playlist::Url::Component`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct UrlComponent {
    pub component: String,
    pub has_template: bool,
    b_scheme: bool,
    b_dir: bool,
    b_absolute: bool,
}

impl UrlComponent {
    /// Constructs a new `UrlComponent`, classifying scheme, trailing directory slash,
    /// and leading root slash exactly as upstream `Url::Component` does.
    pub fn new(raw: impl Into<String>, has_template: bool) -> Self {
        let component = raw.into();
        let mut b_scheme = false;
        let mut b_dir = false;
        let mut b_absolute = false;

        if !component.is_empty() {
            b_dir = component.ends_with('/');
            if let Some(scheme_sep) = component.find("://") {
                if let Some(first_slash) = component.find('/') {
                    b_scheme = first_slash == scheme_sep + 1;
                }
            }
            b_absolute = component.starts_with('/');
        }

        Self {
            component,
            has_template,
            b_scheme,
            b_dir,
            b_absolute,
        }
    }
}

/// Composable playlist URL (`adaptive::playlist::Url`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Url {
    components: Vec<UrlComponent>,
}

impl Url {
    /// Creates an empty `Url`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a `Url` from a single `UrlComponent`.
    pub fn from_component(comp: UrlComponent) -> Self {
        Self {
            components: vec![comp],
        }
    }

    /// Creates a `Url` from a raw string (`explicit Url(const std::string &)`).
    pub fn parse(raw: impl Into<String>) -> Self {
        let s = raw.into();
        if s.is_empty() {
            Self::new()
        } else {
            Self::from_component(UrlComponent::new(s, false))
        }
    }

    /// Returns `true` if the first component begins with a URI scheme (`scheme://`).
    pub fn has_scheme(&self) -> bool {
        self.components.first().is_some_and(|c| c.b_scheme)
    }

    /// Returns `true` when no components are stored.
    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
    }

    /// Prepends a single component.
    pub fn prepend_component(&mut self, comp: UrlComponent) -> &mut Self {
        self.components.insert(0, comp);
        self
    }

    /// Appends a single component, replacing a trailing non-directory leaf component.
    pub fn append_component(&mut self, comp: UrlComponent) -> &mut Self {
        if let Some(last) = self.components.last() {
            if !last.b_dir {
                self.components.pop();
            }
        }
        self.components.push(comp);
        self
    }

    /// Prepends all components from `other`.
    pub fn prepend(&mut self, other: &Url) -> &mut Self {
        let mut combined = Vec::with_capacity(other.components.len() + self.components.len());
        combined.extend(other.components.iter().cloned());
        combined.append(&mut self.components);
        self.components = combined;
        self
    }

    /// Appends all components from `other` (`Url::append(const Url &)`).
    pub fn append(&mut self, other: &Url) -> &mut Self {
        if other.components.is_empty() {
            return self;
        }

        if !self.components.is_empty() && other.components[0].b_absolute {
            if self.components[0].b_scheme {
                self.components.truncate(1);
                let scheme = &self.components[0].component;
                if let Some(scheme_pos) = scheme.find("://") {
                    if let Some(rel_slash) = scheme[scheme_pos + 3..].find('/') {
                        let path_pos = scheme_pos + 3 + rel_slash;
                        self.components[0].component.truncate(path_pos);
                        self.components[0].b_dir = false;
                    }
                }
            }
        }

        if let Some(last) = self.components.last() {
            if !last.b_dir {
                self.components.pop();
            }
        }

        self.components.extend(other.components.iter().cloned());
        self
    }

    /// Resolves the URL components into a flat string (`Url::toString()`).
    pub fn to_string_plain(&self) -> String {
        self.to_string_with_context(0, None)
    }

    /// Resolves the URL components with optional segment index & representation context
    /// (`Url::toString(size_t, const BaseRepresentation *)`).
    pub fn to_string_with_context(
        &self,
        index: usize,
        rep: Option<&BaseRepresentation>,
    ) -> String {
        let mut ret = String::new();
        for comp in &self.components {
            let part = match rep {
                Some(r) => r.contextualize(index, &comp.component, comp.has_template),
                None => comp.component.clone(),
            };
            if ret.is_empty() {
                ret = part;
            } else {
                ret = resolve_uri(&ret, &part);
            }
        }
        ret
    }
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_string_plain())
    }
}

/// Pure-Rust relative URI resolution approximating `vlc_uri_resolve`.
fn resolve_uri(base: &str, rel: &str) -> String {
    if rel.is_empty() {
        return base.to_owned();
    }
    if rel.contains("://") {
        return rel.to_owned();
    }
    if rel.starts_with('/') {
        if let Some(scheme_pos) = base.find("://") {
            let auth_start = scheme_pos + 3;
            let host_end = base[auth_start..]
                .find('/')
                .map_or(base.len(), |i| auth_start + i);
            return format!("{}{}", &base[..host_end], rel);
        }
        return rel.to_owned();
    }
    if base.ends_with('/') {
        format!("{base}{rel}")
    } else if let Some(last_slash) = base.rfind('/') {
        format!("{}{rel}", &base[..=last_slash])
    } else {
        rel.to_owned()
    }
}

/// Canonical URL interface (`adaptive::playlist::ICanonicalUrl`).
pub trait ICanonicalUrl {
    /// Returns the resolved canonical URL for this node.
    fn get_url_segment(&self) -> Url;
}

/// Lightweight shared resources & keyring context (`adaptive::SharedResources`).
#[derive(Debug, Clone, Default)]
pub struct SharedResources {
    keys: Vec<(String, Vec<u8>)>,
    pub recycled_sources: usize,
    pub started_sources: usize,
}

impl SharedResources {
    /// Creates an empty `SharedResources` store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an AES-128 key for a given key URI.
    pub fn insert_key(&mut self, uri: impl Into<String>, key: Vec<u8>) {
        let uri = uri.into();
        if let Some((_, existing)) = self.keys.iter_mut().find(|(u, _)| u == &uri) {
            *existing = key;
        } else {
            self.keys.push((uri, key));
        }
    }

    /// Looks up a registered key by URI.
    pub fn key_for_uri(&self, uri: &str) -> Option<&[u8]> {
        self.keys
            .iter()
            .find(|(u, _)| u == uri)
            .map(|(_, k)| k.as_slice())
    }
}

/// Minimal representation context (`adaptive::playlist::BaseRepresentation`)
/// used by `ISegment::to_chunk` and `ISegment::prepare_chunk`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BaseRepresentation {
    pub id: String,
    pub adaptation_set_id: String,
    pub inherited_encryption: CommonEncryption,
}

impl BaseRepresentation {
    /// Creates a new `BaseRepresentation` descriptor.
    pub fn new(id: impl Into<String>, adaptation_set_id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            adaptation_set_id: adaptation_set_id.into(),
            inherited_encryption: CommonEncryption::new(),
        }
    }

    /// Substitutes basic `$Number$` / `$RepresentationID$` tokens when contextualizing URLs.
    pub fn contextualize(&self, index: usize, template: &str, has_template: bool) -> String {
        if !has_template && !template.contains('$') {
            return template.to_owned();
        }
        template
            .replace("$Number$", &index.to_string())
            .replace("$RepresentationID$", &self.id)
    }

    /// Returns the inherited encryption settings (`BaseRepresentation::intheritEncryption`).
    pub fn inherit_encryption(&self) -> &CommonEncryption {
        &self.inherited_encryption
    }
}

/// Abstract chunk source (`adaptive::http::AbstractChunkSource`) passed to `createChunk`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AbstractChunkSource {
    pub url: String,
    pub source_id: String,
    pub chunk_type: ChunkType,
    pub bytes_range: BytesRange,
    pub started: bool,
}

impl AbstractChunkSource {
    /// Constructs a new `AbstractChunkSource`.
    pub fn new(
        url: impl Into<String>,
        source_id: impl Into<String>,
        chunk_type: ChunkType,
        bytes_range: BytesRange,
    ) -> Self {
        Self {
            url: url.into(),
            source_id: source_id.into(),
            chunk_type,
            bytes_range,
            started: false,
        }
    }
}

/// Materialized segment download chunk (`adaptive::playlist::SegmentChunk`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SegmentChunk {
    pub source: AbstractChunkSource,
    pub representation_id: String,
    pub sequence: u64,
    pub discontinuity: bool,
    pub discontinuity_sequence_number: u64,
    pub encryption_session: Option<CommonEncryptionSession>,
}

impl SegmentChunk {
    /// Creates a `SegmentChunk` bound to `source` and `rep`.
    pub fn new(source: AbstractChunkSource, rep: Option<&BaseRepresentation>) -> Self {
        Self {
            source,
            representation_id: rep.map(|r| r.id.clone()).unwrap_or_default(),
            sequence: 0,
            discontinuity: false,
            discontinuity_sequence_number: DISCONTINUITY_SEQ_UNSET,
            encryption_session: None,
        }
    }

    /// Attaches an initialized encryption session (`SegmentChunk::setEncryptionSession`).
    pub fn set_encryption_session(&mut self, session: CommonEncryptionSession) {
        self.encryption_session = Some(session);
    }
}

/// Base state and behavior shared by all `ISegment` implementations
/// (`adaptive::playlist::ISegment`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SegmentBase {
    pub start_time: Stime,
    pub duration: Stime,
    pub discontinuity: bool,
    encryption: CommonEncryption,
    start_byte: usize,
    end_byte: usize,
    debug_name: String,
    templated: bool,
    sequence: u64,
    discontinuity_sequence_number: u64,
    display_time: VlcTick,
    parent_url: Option<Url>,
}

impl Default for SegmentBase {
    fn default() -> Self {
        Self::new(None)
    }
}

impl SegmentBase {
    /// Constructs an `ISegment` state matching `ISegment::ISegment(const ICanonicalUrl *)`.
    pub fn new(parent_url: Option<Url>) -> Self {
        Self {
            start_time: 0,
            duration: 0,
            discontinuity: false,
            encryption: CommonEncryption::new(),
            start_byte: 0,
            end_byte: 0,
            debug_name: "Segment".to_owned(),
            templated: false,
            sequence: 0,
            discontinuity_sequence_number: DISCONTINUITY_SEQ_UNSET,
            display_time: VLC_TICK_INVALID,
            parent_url,
        }
    }

    /// Returns the parent's canonical URL (`ICanonicalUrl::getParentUrlSegment`).
    pub fn parent_url_segment(&self) -> Url {
        self.parent_url.clone().unwrap_or_default()
    }

    /// Updates the cached parent canonical URL (`ICanonicalUrl::setParent`).
    pub fn set_parent_url(&mut self, parent_url: Option<Url>) {
        self.parent_url = parent_url;
    }

    /// Sets the inclusive byte range (`ISegment::setByteRange`).
    pub fn set_byte_range(&mut self, start: usize, end: usize) {
        self.start_byte = start;
        self.end_byte = end;
    }

    /// Returns the inclusive start byte (`ISegment::getOffset`).
    pub const fn offset(&self) -> usize {
        self.start_byte
    }

    /// Returns the configured byte range end (`endByte`).
    pub const fn end_byte(&self) -> usize {
        self.end_byte
    }

    /// Returns the configured `BytesRange` if `start_byte != end_byte`.
    pub const fn bytes_range(&self) -> BytesRange {
        if self.start_byte != self.end_byte {
            BytesRange::from_bounds(self.start_byte, self.end_byte)
        } else {
            BytesRange::new()
        }
    }

    /// Sets the segment sequence number (`ISegment::setSequenceNumber`).
    pub fn set_sequence_number(&mut self, seq: u64) {
        self.sequence = seq;
    }

    /// Returns the segment sequence number (`ISegment::getSequenceNumber`).
    pub const fn sequence_number(&self) -> u64 {
        self.sequence
    }

    /// Sets the discontinuity sequence number (`ISegment::setDiscontinuitySequenceNumber`).
    pub fn set_discontinuity_sequence_number(&mut self, seq: u64) {
        self.discontinuity_sequence_number = seq;
    }

    /// Returns the discontinuity sequence number (`ISegment::getDiscontinuitySequenceNumber`).
    pub const fn discontinuity_sequence_number(&self) -> u64 {
        self.discontinuity_sequence_number
    }

    /// Returns whether this segment uses URL templating (`ISegment::isTemplate`).
    pub const fn is_template(&self) -> bool {
        self.templated
    }

    /// Marks this segment as templated or non-templated.
    pub fn set_templated(&mut self, templated: bool) {
        self.templated = templated;
    }

    /// Returns `true` if `byte` falls within `[start_byte, end_byte]` (`ISegment::contains`).
    ///
    /// Matches upstream VLC: returns `false` when `start_byte == end_byte`, and treats
    /// `end_byte == 0` as open-ended when `start_byte > 0`.
    pub const fn contains(&self, byte: usize) -> bool {
        if self.start_byte == self.end_byte {
            return false;
        }
        byte >= self.start_byte && (self.end_byte == 0 || byte <= self.end_byte)
    }

    /// Sets the segment encryption metadata (`ISegment::setEncryption`).
    pub fn set_encryption(&mut self, enc: CommonEncryption) {
        self.encryption = enc;
    }

    /// Returns the segment encryption metadata.
    pub const fn encryption(&self) -> &CommonEncryption {
        &self.encryption
    }

    /// Sets the display timestamp (`ISegment::setDisplayTime`).
    pub fn set_display_time(&mut self, display_time: VlcTick) {
        self.display_time = display_time;
    }

    /// Returns the display timestamp (`ISegment::getDisplayTime`).
    pub const fn display_time(&self) -> VlcTick {
        self.display_time
    }

    /// Returns the debug label for this segment (`debugName`).
    pub fn debug_name(&self) -> &str {
        &self.debug_name
    }

    /// Sets the debug label for this segment.
    pub fn set_debug_name(&mut self, name: impl Into<String>) {
        self.debug_name = name.into();
    }

    /// Prepares encryption on a newly created `SegmentChunk` (`ISegment::prepareChunk`).
    pub fn prepare_chunk(
        &self,
        resources: Option<&SharedResources>,
        chunk: &mut SegmentChunk,
        rep: Option<&BaseRepresentation>,
    ) -> VlcResult<()> {
        let mut enc = self.encryption.clone();
        if let Some(r) = rep {
            enc.merge_with(r.inherit_encryption());
        }

        if enc.method != CommonEncryptionMethod::None {
            let mut session = CommonEncryptionSession::new();
            if !session.start(resources, &enc) {
                return Err(VlcError::Generic(
                    "failed to start segment encryption session".to_owned(),
                ));
            }
            chunk.set_encryption_session(session);
        }
        Ok(())
    }

    /// Formats the upstream `ISegment::debug` line for a resolved segment URL.
    pub fn format_debug_line(&self, indent: usize, url: &Url) -> String {
        let mut out = format!(
            "{}{} #{} url={}",
            " ".repeat(indent),
            self.debug_name,
            self.sequence,
            url.to_string_plain()
        );
        if self.start_byte != self.end_byte {
            out.push_str(&format!(" @{}..{}", self.start_byte, self.end_byte));
        }
        if self.start_time > 0 {
            out.push_str(&format!(" stime {}", self.start_time));
        }
        out.push_str(&format!(" duration {}", self.duration));
        if self.discontinuity {
            out.push_str(" dty");
            if self.discontinuity_sequence_number != DISCONTINUITY_SEQ_UNSET {
                out.push_str(&format!("#{}", self.discontinuity_sequence_number));
            }
        }
        out
    }
}

/// Abstract adaptive segment interface (`adaptive::playlist::ISegment`).
pub trait ISegment: ICanonicalUrl {
    /// Provides shared access to the underlying `SegmentBase`.
    fn base(&self) -> &SegmentBase;

    /// Provides mutable access to the underlying `SegmentBase`.
    fn base_mut(&mut self) -> &mut SegmentBase;

    /// Returns the chunk classification produced by this segment.
    fn chunk_type(&self) -> ChunkType {
        ChunkType::Segment
    }

    /// Creates a `SegmentChunk` from a prepared source (`ISegment::createChunk`).
    fn create_chunk(
        &self,
        source: AbstractChunkSource,
        rep: Option<&BaseRepresentation>,
    ) -> VlcResult<SegmentChunk>;

    /// Builds and prepares a `SegmentChunk` for download (`ISegment::toChunk`).
    fn to_chunk(
        &self,
        resources: Option<&mut SharedResources>,
        index: usize,
        rep: Option<&BaseRepresentation>,
    ) -> VlcResult<SegmentChunk> {
        let base = self.base();
        let url = self.get_url_segment().to_string_with_context(index, rep);
        let range = base.bytes_range();
        let source_id = rep
            .map(|r| r.adaptation_set_id.clone())
            .unwrap_or_default();

        let mut source = AbstractChunkSource::new(url, source_id, self.chunk_type(), range);
        source.started = true;

        let mut chunk = match self.create_chunk(source, rep) {
            Ok(c) => c,
            Err(e) => {
                if let Some(res) = resources {
                    res.recycled_sources += 1;
                }
                return Err(e);
            }
        };

        chunk.sequence = index as u64;
        chunk.discontinuity = base.discontinuity;
        chunk.discontinuity_sequence_number = base.discontinuity_sequence_number();

        let res_ref = resources.as_deref();
        if let Err(e) = base.prepare_chunk(res_ref, &mut chunk, rep) {
            return Err(e);
        }

        if let Some(res) = resources {
            res.started_sources += 1;
        }
        Ok(chunk)
    }

    /// Sets the inclusive byte range (`ISegment::setByteRange`).
    fn set_byte_range(&mut self, start: usize, end: usize) {
        self.base_mut().set_byte_range(start, end);
    }

    /// Sets the segment sequence number (`ISegment::setSequenceNumber`).
    fn set_sequence_number(&mut self, seq: u64) {
        self.base_mut().set_sequence_number(seq);
    }

    /// Returns the segment sequence number (`ISegment::getSequenceNumber`).
    fn get_sequence_number(&self) -> u64 {
        self.base().sequence_number()
    }

    /// Sets the discontinuity sequence number (`ISegment::setDiscontinuitySequenceNumber`).
    fn set_discontinuity_sequence_number(&mut self, seq: u64) {
        self.base_mut().set_discontinuity_sequence_number(seq);
    }

    /// Returns the discontinuity sequence number (`ISegment::getDiscontinuitySequenceNumber`).
    fn get_discontinuity_sequence_number(&self) -> u64 {
        self.base().discontinuity_sequence_number()
    }

    /// Returns whether the segment uses URL templating (`ISegment::isTemplate`).
    fn is_template(&self) -> bool {
        self.base().is_template()
    }

    /// Returns the start byte offset (`ISegment::getOffset`).
    fn get_offset(&self) -> usize {
        self.base().offset()
    }

    /// Checks whether `byte` lies within this segment's byte range (`ISegment::contains`).
    fn contains(&self, byte: usize) -> bool {
        self.base().contains(byte)
    }

    /// Sets segment encryption (`ISegment::setEncryption`).
    fn set_encryption(&mut self, enc: CommonEncryption) {
        self.base_mut().set_encryption(enc);
    }

    /// Sets segment display time (`ISegment::setDisplayTime`).
    fn set_display_time(&mut self, display_time: VlcTick) {
        self.base_mut().set_display_time(display_time);
    }

    /// Returns segment display time (`ISegment::getDisplayTime`).
    fn get_display_time(&self) -> VlcTick {
        self.base().display_time()
    }

    /// Produces human-readable debug lines (`ISegment::debug`).
    fn debug_lines(&self, indent: usize) -> Vec<String> {
        let url = self.get_url_segment();
        vec![self.base().format_debug_line(indent, &url)]
    }
}

/// Media segment (`adaptive::playlist::Segment`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Segment {
    base: SegmentBase,
    subsegments: Vec<SubSegment>,
    source_url: Url,
}

impl Segment {
    /// Creates a new `Segment` with an optional parent canonical URL.
    pub fn new(parent: Option<&dyn ICanonicalUrl>) -> Self {
        Self {
            base: SegmentBase::new(parent.map(ICanonicalUrl::get_url_segment)),
            subsegments: Vec::new(),
            source_url: Url::new(),
        }
    }

    /// Sets the relative or absolute source URL if `url` is non-empty
    /// (`Segment::setSourceUrl`).
    pub fn set_source_url(&mut self, url: &str) {
        if !url.is_empty() {
            self.source_url = Url::parse(url);
        }
    }

    /// Returns the stored source URL.
    pub fn source_url(&self) -> &Url {
        &self.source_url
    }

    /// Appends a `SubSegment` (`Segment::addSubSegment`).
    ///
    /// Preserves upstream VLC behavior: if `subsegments` is already non-empty,
    /// assigns `subsegments.len() as u64` as the subsegment's sequence number
    /// before pushing it.
    pub fn add_sub_segment(&mut self, mut subsegment: SubSegment) {
        if !self.subsegments.is_empty() {
            subsegment.set_sequence_number(self.subsegments.len() as u64);
        }
        self.subsegments.push(subsegment);
    }

    /// Returns the list of child subsegments (`Segment::subSegments`).
    pub fn sub_segments(&self) -> &[SubSegment] {
        &self.subsegments
    }

    /// Provides mutable access to child subsegments.
    pub fn sub_segments_mut(&mut self) -> &mut [SubSegment] {
        &mut self.subsegments
    }
}

impl ICanonicalUrl for Segment {
    fn get_url_segment(&self) -> Url {
        if self.source_url.has_scheme() {
            self.source_url.clone()
        } else {
            let mut ret = self.base.parent_url_segment();
            if !self.source_url.is_empty() {
                ret.append(&self.source_url);
            }
            ret
        }
    }
}

impl ISegment for Segment {
    fn base(&self) -> &SegmentBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut SegmentBase {
        &mut self.base
    }

    fn create_chunk(
        &self,
        source: AbstractChunkSource,
        rep: Option<&BaseRepresentation>,
    ) -> VlcResult<SegmentChunk> {
        Ok(SegmentChunk::new(source, rep))
    }

    fn debug_lines(&self, indent: usize) -> Vec<String> {
        if self.subsegments.is_empty() {
            let url = self.get_url_segment();
            vec![self.base.format_debug_line(indent, &url)]
        } else {
            let mut lines = Vec::with_capacity(1 + self.subsegments.len());
            lines.push(format!("{}Segment", " ".repeat(indent)));
            for sub in &self.subsegments {
                lines.extend(sub.debug_lines(indent + 1));
            }
            lines
        }
    }
}

/// Initialization segment (`adaptive::playlist::InitSegment`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InitSegment {
    inner: Segment,
}

impl InitSegment {
    /// Creates a new `InitSegment` with `debugName = "InitSegment"`.
    pub fn new(parent: Option<&dyn ICanonicalUrl>) -> Self {
        let mut inner = Segment::new(parent);
        inner.base_mut().set_debug_name("InitSegment");
        Self { inner }
    }

    /// Sets the relative or absolute source URL.
    pub fn set_source_url(&mut self, url: &str) {
        self.inner.set_source_url(url);
    }

    /// Returns a shared reference to the underlying `Segment`.
    pub fn as_segment(&self) -> &Segment {
        &self.inner
    }

    /// Returns a mutable reference to the underlying `Segment`.
    pub fn as_segment_mut(&mut self) -> &mut Segment {
        &mut self.inner
    }
}

impl ICanonicalUrl for InitSegment {
    fn get_url_segment(&self) -> Url {
        self.inner.get_url_segment()
    }
}

impl ISegment for InitSegment {
    fn base(&self) -> &SegmentBase {
        self.inner.base()
    }

    fn base_mut(&mut self) -> &mut SegmentBase {
        self.inner.base_mut()
    }

    fn chunk_type(&self) -> ChunkType {
        ChunkType::Init
    }

    fn create_chunk(
        &self,
        source: AbstractChunkSource,
        rep: Option<&BaseRepresentation>,
    ) -> VlcResult<SegmentChunk> {
        self.inner.create_chunk(source, rep)
    }

    fn debug_lines(&self, indent: usize) -> Vec<String> {
        self.inner.debug_lines(indent)
    }
}

/// Segment index (`adaptive::playlist::IndexSegment`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct IndexSegment {
    inner: Segment,
}

impl IndexSegment {
    /// Creates a new `IndexSegment` with `debugName = "IndexSegment"`.
    pub fn new(parent: Option<&dyn ICanonicalUrl>) -> Self {
        let mut inner = Segment::new(parent);
        inner.base_mut().set_debug_name("IndexSegment");
        Self { inner }
    }

    /// Sets the relative or absolute source URL.
    pub fn set_source_url(&mut self, url: &str) {
        self.inner.set_source_url(url);
    }

    /// Returns a shared reference to the underlying `Segment`.
    pub fn as_segment(&self) -> &Segment {
        &self.inner
    }

    /// Returns a mutable reference to the underlying `Segment`.
    pub fn as_segment_mut(&mut self) -> &mut Segment {
        &mut self.inner
    }
}

impl ICanonicalUrl for IndexSegment {
    fn get_url_segment(&self) -> Url {
        self.inner.get_url_segment()
    }
}

impl ISegment for IndexSegment {
    fn base(&self) -> &SegmentBase {
        self.inner.base()
    }

    fn base_mut(&mut self) -> &mut SegmentBase {
        self.inner.base_mut()
    }

    fn chunk_type(&self) -> ChunkType {
        ChunkType::Index
    }

    fn create_chunk(
        &self,
        source: AbstractChunkSource,
        rep: Option<&BaseRepresentation>,
    ) -> VlcResult<SegmentChunk> {
        self.inner.create_chunk(source, rep)
    }

    fn debug_lines(&self, indent: usize) -> Vec<String> {
        self.inner.debug_lines(indent)
    }
}

/// Byte-ranged subsegment belonging to a parent `Segment`
/// (`adaptive::playlist::SubSegment`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SubSegment {
    inner: Segment,
}

impl SubSegment {
    /// Creates a `SubSegment` referencing `main` over byte range `[start, end]`.
    pub fn new(main: Option<&Segment>, start: usize, end: usize) -> Self {
        let parent_url = main.map(ICanonicalUrl::get_url_segment);
        let mut base = SegmentBase::new(parent_url);
        base.set_byte_range(start, end);
        base.set_debug_name("SubSegment");
        Self {
            inner: Segment {
                base,
                subsegments: Vec::new(),
                source_url: Url::new(),
            },
        }
    }

    /// Sets the relative or absolute source URL.
    pub fn set_source_url(&mut self, url: &str) {
        self.inner.set_source_url(url);
    }

    /// Returns a shared reference to the underlying `Segment`.
    pub fn as_segment(&self) -> &Segment {
        &self.inner
    }

    /// Returns a mutable reference to the underlying `Segment`.
    pub fn as_segment_mut(&mut self) -> &mut Segment {
        &mut self.inner
    }
}

impl ICanonicalUrl for SubSegment {
    fn get_url_segment(&self) -> Url {
        self.inner.get_url_segment()
    }
}

impl ISegment for SubSegment {
    fn base(&self) -> &SegmentBase {
        self.inner.base()
    }

    fn base_mut(&mut self) -> &mut SegmentBase {
        self.inner.base_mut()
    }

    fn create_chunk(
        &self,
        source: AbstractChunkSource,
        rep: Option<&BaseRepresentation>,
    ) -> VlcResult<SegmentChunk> {
        self.inner.create_chunk(source, rep)
    }

    fn debug_lines(&self, indent: usize) -> Vec<String> {
        self.inner.debug_lines(indent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct ParentBase(Url);
    impl ICanonicalUrl for ParentBase {
        fn get_url_segment(&self) -> Url {
            self.0.clone()
        }
    }

    #[test]
    fn test_segment_defaults_and_byte_range_contains() {
        let mut seg = Segment::new(None);
        assert_eq!(seg.get_sequence_number(), 0);
        assert_eq!(
            seg.get_discontinuity_sequence_number(),
            DISCONTINUITY_SEQ_UNSET
        );
        assert!(!seg.is_template());
        assert_eq!(seg.get_display_time(), VLC_TICK_INVALID);
        assert!(!seg.contains(0));
        assert!(!seg.contains(100));

        seg.set_byte_range(1024, 2047);
        assert_eq!(seg.get_offset(), 1024);
        assert!(!seg.contains(1023));
        assert!(seg.contains(1024));
        assert!(seg.contains(2047));
        assert!(!seg.contains(2048));

        // Open-ended range (end == 0, start > 0)
        seg.set_byte_range(512, 0);
        assert!(!seg.contains(511));
        assert!(seg.contains(512));
        assert!(seg.contains(1_000_000));
    }

    #[test]
    fn test_url_resolution_and_subsegments() {
        let parent = ParentBase(Url::parse("https://cdn.example.com/live/stream/"));
        let mut seg = Segment::new(Some(&parent));
        seg.set_source_url("media/seg_$Number$.m4s");
        assert_eq!(
            seg.get_url_segment().to_string_plain(),
            "https://cdn.example.com/live/stream/media/seg_$Number$.m4s"
        );

        let sub0 = SubSegment::new(Some(&seg), 0, 999);
        let sub1 = SubSegment::new(Some(&seg), 1000, 1999);
        seg.add_sub_segment(sub0);
        seg.add_sub_segment(sub1);

        assert_eq!(seg.sub_segments().len(), 2);
        assert_eq!(seg.sub_segments()[0].get_sequence_number(), 0);
        assert_eq!(seg.sub_segments()[1].get_sequence_number(), 1);
        assert_eq!(
            seg.sub_segments()[1].get_url_segment().to_string_plain(),
            "https://cdn.example.com/live/stream/media/seg_$Number$.m4s"
        );

        let dbg = seg.debug_lines(2);
        assert_eq!(dbg.len(), 3);
        assert_eq!(dbg[0], "  Segment");
        assert!(dbg[1].starts_with("   SubSegment #0 "));
        assert!(dbg[2].contains("@1000..1999"));
    }

    #[test]
    fn test_to_chunk_init_index_and_encryption() {
        let parent = ParentBase(Url::parse("https://cdn.example.com/vod/"));
        let mut init = InitSegment::new(Some(&parent));
        init.set_source_url("init.mp4");
        assert_eq!(init.chunk_type(), ChunkType::Init);

        let mut index = IndexSegment::new(Some(&parent));
        index.set_source_url("index.sidx");
        assert_eq!(index.chunk_type(), ChunkType::Index);

        let mut rep = BaseRepresentation::new("720p", "video");
        rep.inherited_encryption = CommonEncryption {
            method: CommonEncryptionMethod::Aes128,
            uri: "https://cdn.example.com/key.bin".to_owned(),
            iv: vec![0xAB; 16],
        };

        let mut resources = SharedResources::new();
        // Missing key should fail prepare_chunk
        assert!(init.to_chunk(Some(&mut resources), 3, Some(&rep)).is_err());

        resources.insert_key("https://cdn.example.com/key.bin", vec![0x11; 16]);
        let mut seg = Segment::new(Some(&parent));
        seg.set_source_url("seg-$Number$.m4s");
        seg.base_mut().discontinuity = true;
        seg.set_discontinuity_sequence_number(7);

        let chunk = seg
            .to_chunk(Some(&mut resources), 42, Some(&rep))
            .expect("chunk creation with valid key should succeed");
        assert_eq!(
            chunk.source.url,
            "https://cdn.example.com/vod/seg-42.m4s"
        );
        assert_eq!(chunk.source.chunk_type, ChunkType::Segment);
        assert_eq!(chunk.sequence, 42);
        assert!(chunk.discontinuity);
        assert_eq!(chunk.discontinuity_sequence_number, 7);
        assert!(chunk.encryption_session.as_ref().is_some_and(|s| s.active));
        assert_eq!(resources.started_sources, 1);
    }

    #[test]
    fn test_debug_formatting_and_display_time() {
        let mut seg = Segment::new(None);
        seg.set_source_url("https://example.org/chunk.ts");
        seg.set_sequence_number(5);
        seg.set_byte_range(100, 499);
        seg.base_mut().start_time = 90_000;
        seg.base_mut().duration = 180_000;
        seg.base_mut().discontinuity = true;
        seg.set_discontinuity_sequence_number(2);
        seg.set_display_time(vlc_tick_from_sec(10));

        assert_eq!(seg.get_display_time(), vlc_tick_from_sec(10));
        let line = &seg.debug_lines(0)[0];
        assert_eq!(
            line,
            "Segment #5 url=https://example.org/chunk.ts @100..499 stime 90000 duration 180000 dty#2"
        );
    }
}
