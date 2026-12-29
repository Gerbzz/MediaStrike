//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/Segment.cpp`
//! (and its companion interface in `modules/demux/adaptive/playlist/Segment.h`).
//!
//! Upstream provenance:
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller <christopher.mueller@itec.uni-klu.ac.at>
//!            Christian Timmerer  <christian.timmerer@itec.uni-klu.ac.at>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;

use crate::prelude::*;

/// Adaptive playlist scaled time (`adaptive::stime_t`).
pub type StimeT = i64;

/// Sentinel value indicating an unset discontinuity sequence number
/// (`std::numeric_limits<uint64_t>::max()` in upstream `ISegment`).
pub const DISCONTINUITY_SEQUENCE_UNSET: u64 = u64::MAX;

/// Common encryption method (`adaptive::encryption::CommonEncryption::Method`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CommonEncryptionMethod {
    #[default]
    None,
    Aes128,
    AesSample,
}

/// Segment/representation encryption descriptor (`adaptive::encryption::CommonEncryption`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CommonEncryption {
    pub method: CommonEncryptionMethod,
    pub uri: String,
    pub iv: Vec<u8>,
}

impl CommonEncryption {
    pub fn new() -> Self {
        Self::default()
    }

    /// Merges missing fields from `other` (`CommonEncryption::mergeWith`).
    pub fn merge_with(&mut self, other: &Self) {
        if self.method == CommonEncryptionMethod::None && other.method != CommonEncryptionMethod::None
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

/// Active encryption session attached to a [`SegmentChunk`]
/// (`adaptive::encryption::CommonEncryptionSession`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CommonEncryptionSession {
    key: Vec<u8>,
    encryption: CommonEncryption,
    active: bool,
}

impl CommonEncryptionSession {
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts the decryption session against `res` for `enc`.
    ///
    /// Returns `false` if an AES-128 key URI cannot be resolved to a 16-byte key.
    pub fn start(&mut self, res: &SharedResources, enc: &CommonEncryption) -> bool {
        self.close();
        self.encryption = enc.clone();
        if self.encryption.method == CommonEncryptionMethod::Aes128 && self.key.is_empty() {
            if !self.encryption.uri.is_empty() {
                if let Some(fetched) = res.get_key(&self.encryption.uri) {
                    self.key = fetched;
                }
            }
            if self.key.len() != 16 || self.encryption.iv.len() != 16 {
                return false;
            }
        }
        self.active = true;
        true
    }

    pub fn close(&mut self) {
        self.active = false;
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn encryption(&self) -> &CommonEncryption {
        &self.encryption
    }
}

/// HTTP byte range (`adaptive::http::BytesRange`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct BytesRange {
    bytes_start: usize,
    bytes_end: usize,
}

impl Default for BytesRange {
    /// Upstream `BytesRange::BytesRange()` initializes `(2, 1)` so `isValid()` is `false`.
    fn default() -> Self {
        Self {
            bytes_start: 2,
            bytes_end: 1,
        }
    }
}

impl BytesRange {
    pub const fn new(start: usize, end: usize) -> Self {
        Self {
            bytes_start: start,
            bytes_end: end,
        }
    }

    pub const fn is_valid(&self) -> bool {
        if self.bytes_end < self.bytes_start {
            self.bytes_end == 0
        } else {
            true
        }
    }

    pub const fn get_start_byte(&self) -> usize {
        self.bytes_start
    }

    pub const fn get_end_byte(&self) -> usize {
        self.bytes_end
    }
}

/// Kind of HTTP chunk requested (`adaptive::http::ChunkType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ChunkType {
    Segment,
    Init,
    Index,
    Playlist,
    Key,
}

/// A single component within a composable [`Url`] (`adaptive::playlist::Url::Component`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct UrlComponent {
    pub component: String,
    pub has_template: bool,
    b_scheme: bool,
    b_dir: bool,
    b_absolute: bool,
}

impl UrlComponent {
    pub fn new(component: impl Into<String>) -> Self {
        Self::with_template(component, false)
    }

    pub fn with_template(component: impl Into<String>, has_template: bool) -> Self {
        let component = component.into();
        let b_dir = component.ends_with('/');
        let b_absolute = component.starts_with('/');
        let b_scheme = has_url_scheme(&component);
        Self {
            component,
            has_template,
            b_scheme,
            b_dir,
            b_absolute,
        }
    }

    pub fn is_scheme(&self) -> bool {
        self.b_scheme
    }

    pub fn is_dir(&self) -> bool {
        self.b_dir
    }

    pub fn is_absolute(&self) -> bool {
        self.b_absolute
    }
}

fn has_url_scheme(s: &str) -> bool {
    if let Some(scheme_sep) = s.find("://") {
        if scheme_sep == 0 {
            return false;
        }
        return !s[..scheme_sep].contains('/');
    }
    false
}

/// Composable adaptive playlist URL (`adaptive::playlist::Url`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Url {
    components: Vec<UrlComponent>,
}

impl Url {
    pub fn new() -> Self {
        Self {
            components: Vec::new(),
        }
    }

    pub fn from_component(comp: UrlComponent) -> Self {
        let mut url = Self::new();
        url.prepend_component(comp);
        url
    }

    pub fn from_str_raw(s: &str) -> Self {
        Self::from_component(UrlComponent::new(s))
    }

    pub fn has_scheme(&self) -> bool {
        self.components.first().is_some_and(|c| c.b_scheme)
    }

    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
    }

    pub fn prepend_component(&mut self, comp: UrlComponent) -> &mut Self {
        self.components.insert(0, comp);
        self
    }

    pub fn append_component(&mut self, comp: UrlComponent) -> &mut Self {
        if let Some(last) = self.components.last() {
            if !last.b_dir {
                self.components.pop();
            }
        }
        self.components.push(comp);
        self
    }

    pub fn prepend(&mut self, other: &Self) -> &mut Self {
        let mut merged = other.components.clone();
        merged.extend(self.components.drain(..));
        self.components = merged;
        self
    }

    /// Appends `other` onto `self`, matching `Url::append(const Url &)`.
    pub fn append(&mut self, other: &Self) -> &mut Self {
        if other.components.is_empty() {
            return self;
        }
        if !self.components.is_empty() && other.components[0].b_absolute && self.components[0].b_scheme
        {
            self.components.truncate(1);
            let scheme = &self.components[0].component;
            if let Some(schemepos) = scheme.find("://") {
                if let Some(rel_pathpos) = scheme[schemepos + 3..].find('/') {
                    let pathpos = schemepos + 3 + rel_pathpos;
                    self.components[0].component.truncate(pathpos);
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

    /// Resolves this URL without representation contextualization (`Url::toString()`).
    pub fn resolve_string(&self) -> String {
        self.to_string_for(0, None)
    }

    /// Resolves this URL for segment `index` and optional representation `rep`
    /// (`Url::toString(size_t, const BaseRepresentation *)`).
    pub fn to_string_for(&self, index: usize, rep: Option<&BaseRepresentation>) -> String {
        let mut ret = String::new();
        for comp in &self.components {
            let part = if let Some(rep) = rep {
                rep.contextualize(index, &comp.component, comp.has_template)
            } else {
                comp.component.clone()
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
        f.write_str(&self.resolve_string())
    }
}

fn resolve_uri(base: &str, rel: &str) -> String {
    if rel.is_empty() {
        return base.to_string();
    }
    if has_url_scheme(rel) {
        return rel.to_string();
    }
    if let Some(scheme_pos) = base.find("://") {
        let authority_start = scheme_pos + 3;
        let authority_end = base[authority_start..]
            .find('/')
            .map(|p| authority_start + p)
            .unwrap_or(base.len());
        if rel.starts_with('/') {
            return format!("{}{}", &base[..authority_end], rel);
        }
        let dir_end = base[authority_start..]
            .rfind('/')
            .map(|p| authority_start + p + 1)
            .unwrap_or(authority_end);
        if dir_end == authority_end && !base.ends_with('/') {
            return format!("{}/{}", &base[..authority_end], rel);
        }
        return format!("{}{}", &base[..dir_end], rel);
    }
    if rel.starts_with('/') {
        return rel.to_string();
    }
    if let Some(last_slash) = base.rfind('/') {
        format!("{}{}", &base[..=last_slash], rel)
    } else {
        rel.to_string()
    }
}

/// Trait implemented by playlist items that expose a canonical URL (`ICanonicalUrl`).
pub trait CanonicalUrl {
    fn get_url_segment(&self) -> Url;
}

/// Minimal representation context needed by `ISegment::prepare_chunk` and `ISegment::to_chunk`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BaseRepresentation {
    pub adaptation_set_id: String,
    pub inherited_encryption: CommonEncryption,
    pub url: Url,
}

impl BaseRepresentation {
    pub fn new(adaptation_set_id: impl Into<String>) -> Self {
        Self {
            adaptation_set_id: adaptation_set_id.into(),
            inherited_encryption: CommonEncryption::default(),
            url: Url::new(),
        }
    }

    pub fn get_adaptation_set_id(&self) -> &str {
        &self.adaptation_set_id
    }

    pub fn inherit_encryption(&self) -> CommonEncryption {
        self.inherited_encryption.clone()
    }

    pub fn contextualize(&self, index: usize, component: &str, has_template: bool) -> String {
        if has_template {
            component.replace("$Number$", &index.to_string())
        } else {
            component.to_string()
        }
    }
}

impl CanonicalUrl for BaseRepresentation {
    fn get_url_segment(&self) -> Url {
        self.url.clone()
    }
}

/// Opaque source created by [`ConnectionManager::make_source`] (`AbstractChunkSource`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ChunkSource {
    pub id: u64,
    pub url: String,
    pub adaptation_set_id: String,
    pub chunk_type: ChunkType,
    pub range: BytesRange,
    pub started: bool,
    pub recycled: bool,
}

/// Connection manager abstraction used by `ISegment::to_chunk` (`HTTPConnectionManager`).
#[derive(Debug, Default)]
pub struct ConnectionManager {
    next_source_id: u64,
    pub fail_make_source: bool,
    pub active_sources: Vec<ChunkSource>,
    pub recycled_source_ids: Vec<u64>,
}

impl ConnectionManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn make_source(
        &mut self,
        url: &str,
        adaptation_set_id: &str,
        chunk_type: ChunkType,
        range: BytesRange,
    ) -> Option<ChunkSource> {
        if self.fail_make_source {
            return None;
        }
        self.next_source_id += 1;
        let src = ChunkSource {
            id: self.next_source_id,
            url: url.to_string(),
            adaptation_set_id: adaptation_set_id.to_string(),
            chunk_type,
            range,
            started: false,
            recycled: false,
        };
        self.active_sources.push(src.clone());
        Some(src)
    }

    pub fn start(&mut self, source_id: u64) {
        if let Some(src) = self.active_sources.iter_mut().find(|s| s.id == source_id) {
            src.started = true;
        }
    }

    pub fn recycle_source(&mut self, source_id: u64) {
        if let Some(src) = self.active_sources.iter_mut().find(|s| s.id == source_id) {
            src.recycled = true;
        }
        self.recycled_source_ids.push(source_id);
    }
}

/// Shared adaptive streaming resources (`adaptive::SharedResources`).
#[derive(Debug, Default)]
pub struct SharedResources {
    pub conn_manager: ConnectionManager,
    pub keys: Vec<(String, Vec<u8>)>,
}

impl SharedResources {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_key(&mut self, uri: impl Into<String>, key: Vec<u8>) {
        self.keys.push((uri.into(), key));
    }

    pub fn get_key(&self, uri: &str) -> Option<Vec<u8>> {
        self.keys
            .iter()
            .find(|(u, _)| u == uri)
            .map(|(_, k)| k.clone())
    }
}

/// Downloadable chunk produced by [`ISegment::to_chunk`] (`adaptive::playlist::SegmentChunk`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SegmentChunk {
    pub source: ChunkSource,
    pub adaptation_set_id: String,
    pub discontinuity: bool,
    pub discontinuity_sequence_number: u64,
    pub sequence: u64,
    pub encryption_session: Option<CommonEncryptionSession>,
}

impl SegmentChunk {
    pub fn new(source: ChunkSource, rep: &BaseRepresentation) -> Self {
        Self {
            source,
            adaptation_set_id: rep.adaptation_set_id.clone(),
            discontinuity: false,
            discontinuity_sequence_number: DISCONTINUITY_SEQUENCE_UNSET,
            sequence: 0,
            encryption_session: None,
        }
    }

    pub fn set_encryption_session(&mut self, session: Option<CommonEncryptionSession>) {
        self.encryption_session = session;
    }
}

/// Discriminator mirroring the C++ `ISegment` / `Segment` subclass hierarchy
/// used by `ISegment::toChunk` (`dynamic_cast<InitSegment *>`, `dynamic_cast<IndexSegment *>`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SegmentKind {
    #[default]
    Generic,
    Init,
    Index,
    Sub,
}

/// Base adaptive media segment metadata and chunk factory (`adaptive::playlist::ISegment`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ISegment {
    pub start_time: StimeT,
    pub duration: StimeT,
    pub discontinuity: bool,
    parent_url: Option<Url>,
    encryption: CommonEncryption,
    start_byte: usize,
    end_byte: usize,
    debug_name: String,
    templated: bool,
    sequence: u64,
    discontinuity_sequence_number: u64,
    display_time: VlcTick,
    kind: SegmentKind,
}

impl Default for ISegment {
    fn default() -> Self {
        Self::new(None)
    }
}

impl ISegment {
    /// Constructs a new `ISegment` (`ISegment::ISegment(const ICanonicalUrl *parent)`).
    pub fn new(parent_url: Option<Url>) -> Self {
        Self {
            start_time: 0,
            duration: 0,
            discontinuity: false,
            parent_url,
            encryption: CommonEncryption::default(),
            start_byte: 0,
            end_byte: 0,
            debug_name: String::from("Segment"),
            templated: false,
            sequence: 0,
            discontinuity_sequence_number: DISCONTINUITY_SEQUENCE_UNSET,
            display_time: VLC_TICK_INVALID,
            kind: SegmentKind::Generic,
        }
    }

    pub fn set_parent_url(&mut self, parent_url: Option<Url>) {
        self.parent_url = parent_url;
    }

    pub fn get_parent_url_segment(&self) -> Url {
        self.parent_url.clone().unwrap_or_default()
    }

    pub fn kind(&self) -> SegmentKind {
        self.kind
    }

    pub fn set_kind(&mut self, kind: SegmentKind) {
        self.kind = kind;
    }

    pub fn set_debug_name(&mut self, name: impl Into<String>) {
        self.debug_name = name.into();
    }

    pub fn debug_name(&self) -> &str {
        &self.debug_name
    }

    pub fn is_template(&self) -> bool {
        self.templated
    }

    pub fn set_templated(&mut self, templated: bool) {
        self.templated = templated;
    }

    pub fn set_byte_range(&mut self, start: usize, end: usize) {
        self.start_byte = start;
        self.end_byte = end;
    }

    pub fn get_end_byte(&self) -> usize {
        self.end_byte
    }

    pub fn set_sequence_number(&mut self, seq: u64) {
        self.sequence = seq;
    }

    pub fn get_sequence_number(&self) -> u64 {
        self.sequence
    }

    pub fn set_discontinuity_sequence_number(&mut self, seq: u64) {
        self.discontinuity_sequence_number = seq;
    }

    pub fn get_discontinuity_sequence_number(&self) -> u64 {
        self.discontinuity_sequence_number
    }

    pub fn get_offset(&self) -> usize {
        self.start_byte
    }

    /// Checks whether `byte` lies within `[start_byte, end_byte]`
    /// (open-ended when `end_byte == 0` and `start_byte != 0`).
    pub fn contains(&self, byte: usize) -> bool {
        if self.start_byte == self.end_byte {
            return false;
        }
        byte >= self.start_byte && (self.end_byte == 0 || byte <= self.end_byte)
    }

    pub fn set_encryption(&mut self, enc: CommonEncryption) {
        self.encryption = enc;
    }

    pub fn encryption(&self) -> &CommonEncryption {
        &self.encryption
    }

    pub fn set_display_time(&mut self, t: VlcTick) {
        self.display_time = t;
    }

    pub fn get_display_time(&self) -> VlcTick {
        self.display_time
    }

    /// Prepares encryption state on `chunk` (`ISegment::prepareChunk`).
    pub fn prepare_chunk(
        &self,
        res: &SharedResources,
        chunk: &mut SegmentChunk,
        rep: &BaseRepresentation,
    ) -> bool {
        let mut enc = self.encryption.clone();
        enc.merge_with(&rep.inherit_encryption());

        if enc.method != CommonEncryptionMethod::None {
            let mut encryption_session = CommonEncryptionSession::new();
            if !encryption_session.start(res, &enc) {
                return false;
            }
            chunk.set_encryption_session(Some(encryption_session));
        }
        true
    }

    /// Formats the single-line debug trace for this segment (`ISegment::debug`).
    pub fn format_debug(&self, url: &Url, indent: usize) -> String {
        let mut out = format!(
            "{}{} #{} url={}",
            " ".repeat(indent),
            self.debug_name,
            self.get_sequence_number(),
            url.resolve_string()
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
            if self.discontinuity_sequence_number != DISCONTINUITY_SEQUENCE_UNSET {
                out.push_str(&format!("#{}", self.discontinuity_sequence_number));
            }
        }
        out
    }

    /// Materializes a [`SegmentChunk`] from `resolved_url` (`ISegment::toChunk`).
    pub fn to_chunk_with_url(
        &self,
        res: &mut SharedResources,
        index: usize,
        rep: &BaseRepresentation,
        resolved_url: &Url,
        create_chunk: impl FnOnce(ChunkSource, &BaseRepresentation) -> Option<SegmentChunk>,
    ) -> VlcResult<SegmentChunk> {
        let url = resolved_url.to_string_for(index, Some(rep));
        let range = if self.start_byte != self.end_byte {
            BytesRange::new(self.start_byte, self.end_byte)
        } else {
            BytesRange::default()
        };
        let chunk_type = match self.kind {
            SegmentKind::Init => ChunkType::Init,
            SegmentKind::Index => ChunkType::Index,
            SegmentKind::Generic | SegmentKind::Sub => ChunkType::Segment,
        };
        let source = res
            .conn_manager
            .make_source(&url, rep.get_adaptation_set_id(), chunk_type, range)
            .ok_or_else(|| VlcError::Generic(format!("failed to create chunk source for {url}")))?;
        let source_id = source.id;
        let Some(mut chunk) = create_chunk(source, rep) else {
            res.conn_manager.recycle_source(source_id);
            return Err(VlcError::NoMem);
        };
        chunk.sequence = index as u64;
        chunk.discontinuity = self.discontinuity;
        chunk.discontinuity_sequence_number = self.get_discontinuity_sequence_number();
        if !self.prepare_chunk(res, &mut chunk, rep) {
            return Err(VlcError::Generic(
                "failed to initialize segment encryption session".to_string(),
            ));
        }
        res.conn_manager.start(source_id);
        Ok(chunk)
    }
}

/// Concrete media segment that may contain sub-segments (`adaptive::playlist::Segment`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Segment {
    pub base: ISegment,
    subsegments: Vec<SubSegment>,
    source_url: Url,
}

impl Segment {
    pub fn new(parent_url: Option<Url>) -> Self {
        Self {
            base: ISegment::new(parent_url),
            subsegments: Vec::new(),
            source_url: Url::new(),
        }
    }

    /// Factory method (`Segment::createChunk`).
    pub fn create_chunk(source: ChunkSource, rep: &BaseRepresentation) -> Option<SegmentChunk> {
        Some(SegmentChunk::new(source, rep))
    }

    /// Creates and starts a [`SegmentChunk`] for this segment (`ISegment::toChunk`).
    pub fn to_chunk(
        &self,
        res: &mut SharedResources,
        index: usize,
        rep: &BaseRepresentation,
    ) -> VlcResult<SegmentChunk> {
        let url = self.get_url_segment();
        self.base
            .to_chunk_with_url(res, index, rep, &url, Self::create_chunk)
    }

    /// Appends a [`SubSegment`] (`Segment::addSubSegment`).
    ///
    /// Preserves the first subsegment's sequence number and numbers subsequent
    /// subsegments with the previous `subsegments.len()`.
    pub fn add_sub_segment(&mut self, mut subsegment: SubSegment) {
        if !self.subsegments.is_empty() {
            subsegment.set_sequence_number(self.subsegments.len() as u64);
        }
        if subsegment.segment.base.parent_url.is_none() {
            subsegment
                .segment
                .base
                .set_parent_url(Some(self.get_url_segment()));
        }
        self.subsegments.push(subsegment);
    }

    /// Sets the relative or absolute source URL when `url` is non-empty (`Segment::setSourceUrl`).
    pub fn set_source_url(&mut self, url: &str) {
        if !url.is_empty() {
            self.source_url = Url::from_str_raw(url);
        }
    }

    pub fn sub_segments(&self) -> &[SubSegment] {
        &self.subsegments
    }

    /// Produces debug log lines for this segment and any subsegments (`Segment::debug`).
    pub fn debug_lines(&self, indent: usize) -> Vec<String> {
        if self.subsegments.is_empty() {
            vec![self.base.format_debug(&self.get_url_segment(), indent)]
        } else {
            let mut lines = Vec::with_capacity(1 + self.subsegments.len());
            lines.push(format!("{}Segment", " ".repeat(indent)));
            for sub in &self.subsegments {
                lines.extend(sub.debug_lines(indent + 1));
            }
            lines
        }
    }

    pub fn set_byte_range(&mut self, start: usize, end: usize) {
        self.base.set_byte_range(start, end);
    }

    pub fn set_sequence_number(&mut self, seq: u64) {
        self.base.set_sequence_number(seq);
    }

    pub fn get_sequence_number(&self) -> u64 {
        self.base.get_sequence_number()
    }

    pub fn set_discontinuity_sequence_number(&mut self, seq: u64) {
        self.base.set_discontinuity_sequence_number(seq);
    }

    pub fn get_discontinuity_sequence_number(&self) -> u64 {
        self.base.get_discontinuity_sequence_number()
    }

    pub fn is_template(&self) -> bool {
        self.base.is_template()
    }

    pub fn get_offset(&self) -> usize {
        self.base.get_offset()
    }

    pub fn contains(&self, byte: usize) -> bool {
        self.base.contains(byte)
    }

    pub fn set_encryption(&mut self, enc: CommonEncryption) {
        self.base.set_encryption(enc);
    }

    pub fn set_display_time(&mut self, t: VlcTick) {
        self.base.set_display_time(t);
    }

    pub fn get_display_time(&self) -> VlcTick {
        self.base.get_display_time()
    }
}

impl CanonicalUrl for Segment {
    /// Resolves this segment's URL against its parent URL (`Segment::getUrlSegment`).
    fn get_url_segment(&self) -> Url {
        if self.source_url.has_scheme() {
            self.source_url.clone()
        } else {
            let mut ret = self.base.get_parent_url_segment();
            if !self.source_url.is_empty() {
                ret.append(&self.source_url);
            }
            ret
        }
    }
}

/// Initialization segment (`adaptive::playlist::InitSegment`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InitSegment {
    pub segment: Segment,
}

impl InitSegment {
    pub fn new(parent_url: Option<Url>) -> Self {
        let mut segment = Segment::new(parent_url);
        segment.base.set_debug_name("InitSegment");
        segment.base.set_kind(SegmentKind::Init);
        Self { segment }
    }

    pub fn to_chunk(
        &self,
        res: &mut SharedResources,
        index: usize,
        rep: &BaseRepresentation,
    ) -> VlcResult<SegmentChunk> {
        self.segment.to_chunk(res, index, rep)
    }
}

impl CanonicalUrl for InitSegment {
    fn get_url_segment(&self) -> Url {
        self.segment.get_url_segment()
    }
}

/// Index segment (`adaptive::playlist::IndexSegment`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct IndexSegment {
    pub segment: Segment,
}

impl IndexSegment {
    pub fn new(parent_url: Option<Url>) -> Self {
        let mut segment = Segment::new(parent_url);
        segment.base.set_debug_name("IndexSegment");
        segment.base.set_kind(SegmentKind::Index);
        Self { segment }
    }

    pub fn to_chunk(
        &self,
        res: &mut SharedResources,
        index: usize,
        rep: &BaseRepresentation,
    ) -> VlcResult<SegmentChunk> {
        self.segment.to_chunk(res, index, rep)
    }
}

impl CanonicalUrl for IndexSegment {
    fn get_url_segment(&self) -> Url {
        self.segment.get_url_segment()
    }
}

/// Byte-ranged sub-segment belonging to a parent [`Segment`] (`adaptive::playlist::SubSegment`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SubSegment {
    pub segment: Segment,
}

impl SubSegment {
    pub fn new(parent_url: Option<Url>, start: usize, end: usize) -> Self {
        let mut segment = Segment::new(parent_url);
        segment.set_byte_range(start, end);
        segment.base.set_debug_name("SubSegment");
        segment.base.set_kind(SegmentKind::Sub);
        Self { segment }
    }

    pub fn set_sequence_number(&mut self, seq: u64) {
        self.segment.set_sequence_number(seq);
    }

    pub fn get_sequence_number(&self) -> u64 {
        self.segment.get_sequence_number()
    }

    pub fn debug_lines(&self, indent: usize) -> Vec<String> {
        self.segment.debug_lines(indent)
    }
}

impl CanonicalUrl for SubSegment {
    fn get_url_segment(&self) -> Url {
        self.segment.get_url_segment()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segment_defaults_and_subclasses() {
        let seg = Segment::new(None);
        assert_eq!(seg.base.debug_name(), "Segment");
        assert_eq!(seg.base.start_time, 0);
        assert_eq!(seg.base.duration, 0);
        assert_eq!(seg.get_sequence_number(), 0);
        assert_eq!(
            seg.get_discontinuity_sequence_number(),
            DISCONTINUITY_SEQUENCE_UNSET
        );
        assert!(!seg.is_template());
        assert!(!seg.base.discontinuity);
        assert_eq!(seg.get_display_time(), VLC_TICK_INVALID);
        assert_eq!(seg.get_offset(), 0);

        let init = InitSegment::new(None);
        assert_eq!(init.segment.base.debug_name(), "InitSegment");
        assert_eq!(init.segment.base.kind(), SegmentKind::Init);

        let index = IndexSegment::new(None);
        assert_eq!(index.segment.base.debug_name(), "IndexSegment");
        assert_eq!(index.segment.base.kind(), SegmentKind::Index);

        let sub = SubSegment::new(None, 100, 299);
        assert_eq!(sub.segment.base.debug_name(), "SubSegment");
        assert_eq!(sub.segment.get_offset(), 100);
        assert_eq!(sub.segment.base.get_end_byte(), 299);
    }

    #[test]
    fn byte_range_and_contains_semantics() {
        let mut seg = Segment::new(None);
        assert!(!seg.contains(0));
        assert!(!seg.contains(50));

        seg.set_byte_range(10, 10);
        assert!(!seg.contains(10));

        seg.set_byte_range(10, 20);
        assert!(!seg.contains(9));
        assert!(seg.contains(10));
        assert!(seg.contains(20));
        assert!(!seg.contains(21));

        // Open-ended range when end == 0 and start != 0
        seg.set_byte_range(100, 0);
        assert!(!seg.contains(99));
        assert!(seg.contains(100));
        assert!(seg.contains(999_999));

        let invalid = BytesRange::default();
        assert!(!invalid.is_valid());
        assert!(BytesRange::new(0, 100).is_valid());
        assert!(BytesRange::new(100, 0).is_valid());
    }

    #[test]
    fn url_resolution_and_inheritance() {
        let parent = Url::from_str_raw("https://cdn.example.com/live/");
        let mut seg = Segment::new(Some(parent));
        assert_eq!(
            seg.get_url_segment().resolve_string(),
            "https://cdn.example.com/live/"
        );

        // Empty source URL does not overwrite
        seg.set_source_url("");
        assert_eq!(
            seg.get_url_segment().resolve_string(),
            "https://cdn.example.com/live/"
        );

        // Relative URL appends onto parent directory
        seg.set_source_url("seg_001.m4s");
        assert_eq!(
            seg.get_url_segment().resolve_string(),
            "https://cdn.example.com/live/seg_001.m4s"
        );

        // Scheme URL overrides parent entirely
        seg.set_source_url("https://other.example.net/chunk.m4s");
        assert_eq!(
            seg.get_url_segment().resolve_string(),
            "https://other.example.net/chunk.m4s"
        );
    }

    #[test]
    fn subsegments_sequence_and_debug_formatting() {
        let mut seg = Segment::new(Some(Url::from_str_raw("https://example.com/media/")));
        seg.set_source_url("track.mp4");
        seg.set_sequence_number(7);
        seg.base.start_time = 500;
        seg.base.duration = 1000;
        seg.base.discontinuity = true;
        seg.set_discontinuity_sequence_number(3);

        let lines = seg.debug_lines(2);
        assert_eq!(
            lines,
            vec![
                "  Segment #7 url=https://example.com/media/track.mp4 stime 500 duration 1000 dty#3"
            ]
        );

        let mut sub0 = SubSegment::new(None, 0, 99);
        sub0.set_sequence_number(42);
        let sub1 = SubSegment::new(None, 100, 199);
        let sub2 = SubSegment::new(None, 200, 299);

        seg.add_sub_segment(sub0);
        seg.add_sub_segment(sub1);
        seg.add_sub_segment(sub2);

        assert_eq!(seg.sub_segments()[0].get_sequence_number(), 42);
        assert_eq!(seg.sub_segments()[1].get_sequence_number(), 1);
        assert_eq!(seg.sub_segments()[2].get_sequence_number(), 2);

        let nested = seg.debug_lines(1);
        assert_eq!(nested[0], " Segment");
        assert!(nested[1].starts_with("  SubSegment #42 url=https://example.com/media/track.mp4 @0..99"));
        assert!(nested[2].starts_with("  SubSegment #1 url=https://example.com/media/track.mp4 @100..199"));
    }

    #[test]
    fn to_chunk_and_encryption_preparation() {
        let mut res = SharedResources::new();
        res.register_key("https://keys.example.com/k1", vec![0xAA; 16]);

        let mut rep = BaseRepresentation::new("video-1");
        rep.inherited_encryption = CommonEncryption {
            method: CommonEncryptionMethod::Aes128,
            uri: "https://keys.example.com/k1".to_string(),
            iv: vec![0x01; 16],
        };

        let mut init = InitSegment::new(Some(Url::from_str_raw("https://example.com/")));
        init.segment.set_source_url("init.mp4");
        init.segment.set_byte_range(0, 511);
        init.segment.base.discontinuity = true;
        init.segment.set_discontinuity_sequence_number(9);

        let chunk = init
            .to_chunk(&mut res, 4, &rep)
            .expect("init chunk should succeed");
        assert_eq!(chunk.source.chunk_type, ChunkType::Init);
        assert_eq!(chunk.source.url, "https://example.com/init.mp4");
        assert_eq!(chunk.source.range, BytesRange::new(0, 511));
        assert_eq!(chunk.sequence, 4);
        assert!(chunk.discontinuity);
        assert_eq!(chunk.discontinuity_sequence_number, 9);
        assert!(chunk.encryption_session.as_ref().is_some_and(|s| s.is_active()));
        assert!(res.conn_manager.active_sources[0].started);

        // Missing encryption key fails prepare_chunk
        rep.inherited_encryption.uri = "https://keys.example.com/missing".to_string();
        assert!(init.to_chunk(&mut res, 5, &rep).is_err());

        // Source factory returning None recycles source
        rep.inherited_encryption = CommonEncryption::default();
        let seg = IndexSegment::new(Some(Url::from_str_raw("https://example.com/idx.mp4")));
        let res_err = seg.segment.base.to_chunk_with_url(
            &mut res,
            0,
            &rep,
            &seg.get_url_segment(),
            |_, _| None,
        );
        assert_eq!(res_err, Err(VlcError::NoMem));
        assert_eq!(res.conn_manager.recycled_source_ids.len(), 1);
    }
}
