//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/Ebml_parser.cpp`
//! (and its paired declaration in `modules/demux/mkv/Ebml_parser.hpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/demux/mkv/Ebml_parser.cpp`
//! - Copyright (C) 2003-2004 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, Steve Lhomme
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Provides [`EbmlParser`], the bounded hierarchical EBML element navigator
//! used by the Matroska (`mkv`) demuxer, together with self-contained EBML
//! semantic context definitions (`EbmlNoGlobal_Context`, `KaxSegmentVLC`),
//! element metadata, and a safe in-memory EBML stream implementation.

use std::collections::HashMap;
use std::sync::Arc;

use crate::prelude::*;

/// Maximum element nesting depth supported by `EbmlParser` (`EbmlParser::M_EL_MAXSIZE`).
pub const M_EL_MAXSIZE: usize = 10;

/// Standard EBML / Matroska element IDs (with VINT marker bit preserved, matching libebml).
pub const EBML_ID_HEADER: u32 = 0x1A45_DFA3;
pub const EBML_ID_VERSION: u32 = 0x4286;
pub const EBML_ID_VOID: u32 = 0xEC;
pub const EBML_ID_CRC32: u32 = 0xBF;
pub const MATROSKA_ID_SEGMENT: u32 = 0x1853_8067;
pub const MATROSKA_ID_SEEKHEAD: u32 = 0x114D_9B74;
pub const MATROSKA_ID_INFO: u32 = 0x1549_A966;
pub const MATROSKA_ID_TIMECODESCALE: u32 = 0x2AD7_B1;
pub const MATROSKA_ID_TRACKS: u32 = 0x1654_AE6B;
pub const MATROSKA_ID_CLUSTER: u32 = 0x1F43_B675;
pub const MATROSKA_ID_CUES: u32 = 0x1C53_BB6B;
pub const MATROSKA_ID_CHAPTERS: u32 = 0x1043_A770;
pub const MATROSKA_ID_TAGS: u32 = 0x1254_C367;
pub const MATROSKA_ID_ATTACHMENTS: u32 = 0x1941_A469;

/// Semantic entry inside an [`EbmlSemanticContext`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EbmlSemanticItem {
    pub mandatory: bool,
    pub unique: bool,
    pub id: u32,
    pub name: &'static str,
    pub is_master: bool,
}

/// EBML semantic context controlling recognized child elements and global Void/CRC32 rules.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EbmlSemanticContext {
    pub size: usize,
    pub master_id: u32,
    pub name: &'static str,
    pub items: &'static [EbmlSemanticItem],
    pub allow_global: bool,
    pub parent: Option<&'static EbmlSemanticContext>,
}

static EBML_NO_GLOBAL_CONTEXT: EbmlSemanticContext = EbmlSemanticContext {
    size: 0,
    master_id: 0,
    name: "EbmlNoGlobal_Context",
    items: &[],
    allow_global: false,
    parent: None,
};

static KAX_SEGMENT_VLC_ITEMS: [EbmlSemanticItem; 2] = [
    EbmlSemanticItem {
        mandatory: true,
        unique: true,
        id: EBML_ID_HEADER,
        name: "EBMLHead",
        is_master: true,
    },
    EbmlSemanticItem {
        mandatory: false,
        unique: false,
        id: MATROSKA_ID_SEGMENT,
        name: "Segment",
        is_master: true,
    },
];

/// Segment context excluding global Void/CRC32 lookup to avoid false alarms (`KaxSegmentVLC`).
static CONTEXT_KAX_SEGMENT_VLC: EbmlSemanticContext = EbmlSemanticContext {
    size: KAX_SEGMENT_VLC_ITEMS.len(),
    master_id: MATROSKA_ID_SEGMENT,
    name: "KaxSegmentVLC",
    items: &KAX_SEGMENT_VLC_ITEMS,
    allow_global: false,
    parent: Some(&EBML_NO_GLOBAL_CONTEXT),
};

static MATROSKA_SEGMENT_CHILDREN: [EbmlSemanticItem; 8] = [
    EbmlSemanticItem {
        mandatory: false,
        unique: false,
        id: MATROSKA_ID_SEEKHEAD,
        name: "SeekHead",
        is_master: true,
    },
    EbmlSemanticItem {
        mandatory: true,
        unique: false,
        id: MATROSKA_ID_INFO,
        name: "Info",
        is_master: true,
    },
    EbmlSemanticItem {
        mandatory: false,
        unique: false,
        id: MATROSKA_ID_TRACKS,
        name: "Tracks",
        is_master: true,
    },
    EbmlSemanticItem {
        mandatory: false,
        unique: false,
        id: MATROSKA_ID_CLUSTER,
        name: "Cluster",
        is_master: true,
    },
    EbmlSemanticItem {
        mandatory: false,
        unique: true,
        id: MATROSKA_ID_CUES,
        name: "Cues",
        is_master: true,
    },
    EbmlSemanticItem {
        mandatory: false,
        unique: true,
        id: MATROSKA_ID_CHAPTERS,
        name: "Chapters",
        is_master: true,
    },
    EbmlSemanticItem {
        mandatory: false,
        unique: false,
        id: MATROSKA_ID_TAGS,
        name: "Tags",
        is_master: true,
    },
    EbmlSemanticItem {
        mandatory: false,
        unique: true,
        id: MATROSKA_ID_ATTACHMENTS,
        name: "Attachments",
        is_master: true,
    },
];

static CONTEXT_MATROSKA_SEGMENT_CHILDREN: EbmlSemanticContext = EbmlSemanticContext {
    size: MATROSKA_SEGMENT_CHILDREN.len(),
    master_id: MATROSKA_ID_INFO,
    name: "MatroskaSegmentChildren",
    items: &MATROSKA_SEGMENT_CHILDREN,
    allow_global: true,
    parent: Some(&CONTEXT_KAX_SEGMENT_VLC),
};

static MATROSKA_INFO_CHILDREN: [EbmlSemanticItem; 1] = [EbmlSemanticItem {
    mandatory: true,
    unique: true,
    id: MATROSKA_ID_TIMECODESCALE,
    name: "TimecodeScale",
    is_master: false,
}];

static CONTEXT_MATROSKA_INFO_CHILDREN: EbmlSemanticContext = EbmlSemanticContext {
    size: MATROSKA_INFO_CHILDREN.len(),
    master_id: MATROSKA_ID_TIMECODESCALE,
    name: "MatroskaInfoChildren",
    items: &MATROSKA_INFO_CHILDREN,
    allow_global: true,
    parent: Some(&CONTEXT_MATROSKA_SEGMENT_CHILDREN),
};

static EBML_HEAD_CHILDREN: [EbmlSemanticItem; 1] = [EbmlSemanticItem {
    mandatory: true,
    unique: true,
    id: EBML_ID_VERSION,
    name: "EBMLVersion",
    is_master: false,
}];

static CONTEXT_EBML_HEAD_CHILDREN: EbmlSemanticContext = EbmlSemanticContext {
    size: EBML_HEAD_CHILDREN.len(),
    master_id: EBML_ID_VERSION,
    name: "EbmlHeadChildren",
    items: &EBML_HEAD_CHILDREN,
    allow_global: true,
    parent: Some(&CONTEXT_KAX_SEGMENT_VLC),
};

/// Returns the empty no-global EBML context (`GetEbmlNoGlobal_Context`).
pub const fn ebml_no_global_context() -> &'static EbmlSemanticContext {
    &EBML_NO_GLOBAL_CONTEXT
}

/// Returns the VLC Matroska segment root context (`Context_KaxSegmentVLC`).
pub const fn kax_segment_vlc_context() -> &'static EbmlSemanticContext {
    &CONTEXT_KAX_SEGMENT_VLC
}

/// Returns a standard Matroska Segment child semantic context (SeekHead/Info/Tracks/Cluster/etc.).
pub const fn matroska_segment_children_context() -> &'static EbmlSemanticContext {
    &CONTEXT_MATROSKA_SEGMENT_CHILDREN
}

/// Returns the Matroska `Info` child semantic context.
pub const fn matroska_info_children_context() -> &'static EbmlSemanticContext {
    &CONTEXT_MATROSKA_INFO_CHILDREN
}

/// Diagnostic severity level corresponding to VLC's `msg_Err`, `msg_Warn`, and `msg_Dbg`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxLogLevel {
    Error,
    Warning,
    Debug,
}

/// Recorded diagnostic message emitted by `EbmlParser`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DemuxLogEntry {
    pub level: DemuxLogLevel,
    pub message: String,
}

/// Lightweight demuxer configuration and diagnostic context (`demux_t`).
#[derive(Debug, Clone, Default)]
pub struct DemuxContext {
    pub vars: HashMap<String, VlcValue>,
    pub logs: Vec<DemuxLogEntry>,
}

impl DemuxContext {
    /// Creates an empty demuxer context with default VLC variable settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets a typed VLC configuration variable on this demuxer context.
    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    /// Reads a boolean configuration variable (`var_InheritBool`), defaulting to `false`.
    pub fn var_inherit_bool(&self, name: &str) -> bool {
        match self.vars.get(name) {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(i)) => *i != 0,
            _ => false,
        }
    }

    pub fn msg_err(&mut self, msg: impl Into<String>) {
        self.logs.push(DemuxLogEntry {
            level: DemuxLogLevel::Error,
            message: msg.into(),
        });
    }

    pub fn msg_warn(&mut self, msg: impl Into<String>) {
        self.logs.push(DemuxLogEntry {
            level: DemuxLogLevel::Warning,
            message: msg.into(),
        });
    }

    pub fn msg_dbg(&mut self, msg: impl Into<String>) {
        self.logs.push(DemuxLogEntry {
            level: DemuxLogLevel::Debug,
            message: msg.into(),
        });
    }
}

/// Parsed EBML element descriptor mirroring `libebml::EbmlElement`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EbmlElement {
    pub id: u32,
    pub name: String,
    pub element_position: u64,
    pub data_start: u64,
    pub size: u64,
    pub finite_size: bool,
    pub dummy: bool,
    pub context: &'static EbmlSemanticContext,
}

impl EbmlElement {
    /// Constructs a finite-size EBML element.
    pub fn new_finite(
        id: u32,
        name: impl Into<String>,
        element_position: u64,
        data_start: u64,
        size: u64,
        dummy: bool,
        context: &'static EbmlSemanticContext,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            element_position,
            data_start,
            size,
            finite_size: true,
            dummy,
            context,
        }
    }

    /// Constructs an unknown/infinite-size EBML element.
    pub fn new_infinite(
        id: u32,
        name: impl Into<String>,
        element_position: u64,
        data_start: u64,
        dummy: bool,
        context: &'static EbmlSemanticContext,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            element_position,
            data_start,
            size: u64::MAX,
            finite_size: false,
            dummy,
            context,
        }
    }

    /// Returns `true` if the element has a known finite byte length (`IsFiniteSize`).
    pub fn is_finite_size(&self) -> bool {
        self.finite_size
    }

    /// Returns `true` if this element is an unknown/dummy or Void/CRC element (`IsDummy`).
    pub fn is_dummy(&self) -> bool {
        self.dummy
    }

    /// Byte offset where the element ID begins (`GetElementPosition`).
    pub fn element_position(&self) -> u64 {
        self.element_position
    }

    /// Byte offset where the element payload begins (`GetDataStart`).
    pub fn data_start(&self) -> u64 {
        self.data_start
    }

    /// Payload size in bytes (`GetSize`).
    pub fn size(&self) -> u64 {
        self.size
    }

    /// End byte offset (`GetEndPosition`) for finite elements, or `u64::MAX` for infinite ones.
    pub fn end_position(&self) -> u64 {
        if self.finite_size {
            self.data_start.saturating_add(self.size)
        } else {
            u64::MAX
        }
    }

    /// Semantic context associated with this element (`EBML_CONTEXT`).
    pub fn context(&self) -> &'static EbmlSemanticContext {
        self.context
    }

    /// Human-readable element name (`EBML_NAME`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Advances the stream pointer past this finite element's payload (`SkipData`).
    pub fn skip_data<S: MatroskaIoStream + ?Sized>(&self, stream: &mut S) {
        if self.finite_size {
            stream.set_file_pointer(self.end_position());
        }
    }
}

/// Abstract stream interface corresponding to `matroska_iostream_c` + `EbmlStream::FindNextElement`.
pub trait MatroskaIoStream {
    /// Moves the underlying I/O read cursor (`I_O().setFilePointer`).
    fn set_file_pointer(&mut self, pos: u64);

    /// Returns the current underlying I/O read cursor.
    fn file_pointer(&self) -> u64;

    /// Reads and constructs the next EBML element matching `context` (`FindNextElement`).
    ///
    /// Sets `upper_level` if reading stepped up into an enclosing context.
    fn find_next_element(
        &mut self,
        context: &'static EbmlSemanticContext,
        upper_level: &mut i32,
        max_read: u64,
        allow_dummy: bool,
        low_pass: i32,
    ) -> Option<Arc<EbmlElement>>;
}

/// Decodes a 1-to-4-byte EBML VINT Element ID from `bytes` starting at `offset`.
/// Returns `Some((id, byte_len))` or `None` if truncated/invalid.
pub fn decode_ebml_id(bytes: &[u8], offset: usize) -> Option<(u32, usize)> {
    let first = *bytes.get(offset)?;
    let lz = first.leading_zeros() as usize;
    if lz > 3 {
        return None;
    }
    let len = lz + 1;
    if offset + len > bytes.len() {
        return None;
    }
    let mut id: u32 = 0;
    for &b in &bytes[offset..offset + len] {
        id = (id << 8) | u32::from(b);
    }
    Some((id, len))
}

/// Decodes a 1-to-8-byte EBML VINT data size from `bytes` starting at `offset`.
/// Returns `Some((Some(size), byte_len))` for finite sizes or `Some((None, byte_len))`
/// when all value bits are 1 (unknown/infinite EBML size).
pub fn decode_ebml_size(bytes: &[u8], offset: usize) -> Option<(Option<u64>, usize)> {
    let first = *bytes.get(offset)?;
    let lz = first.leading_zeros() as usize;
    if lz > 7 {
        return None;
    }
    let len = lz + 1;
    if offset + len > bytes.len() {
        return None;
    }
    let mut raw: u64 = 0;
    for &b in &bytes[offset..offset + len] {
        raw = (raw << 8) | u64::from(b);
    }
    let mask_bit = 1u64 << (7 * len);
    let value_mask = mask_bit - 1;
    let value = raw & value_mask;
    if value == value_mask {
        Some((None, len))
    } else {
        Some((Some(value), len))
    }
}

/// Encodes an EBML Element ID and size header (for tests and stream construction).
pub fn encode_ebml_header(id: u32, size: Option<u64>) -> VlcResult<Vec<u8>> {
    let mut out = Vec::with_capacity(12);
    let id_bytes = id.to_be_bytes();
    let first_nz = id_bytes.iter().position(|&b| b != 0).ok_or_else(|| {
        VlcError::InvalidArg("EBML element ID cannot be zero".to_string())
    })?;
    out.extend_from_slice(&id_bytes[first_nz..]);

    match size {
        None => {
            out.push(0xFF);
        }
        Some(val) => {
            let mut chosen_len = None;
            for len in 1..=8usize {
                let value_mask = (1u64 << (7 * len)) - 1;
                if val < value_mask {
                    chosen_len = Some(len);
                    break;
                }
            }
            let len = chosen_len.ok_or_else(|| {
                VlcError::InvalidArg(format!("EBML size {val} exceeds 56-bit VINT range"))
            })?;
            let marker = 1u64 << (7 * len);
            let encoded = marker | val;
            let raw = encoded.to_be_bytes();
            out.extend_from_slice(&raw[8 - len..]);
        }
    }
    Ok(out)
}

/// Encodes a complete EBML element (ID + finite VINT size + payload).
pub fn encode_ebml_element(id: u32, payload: &[u8]) -> VlcResult<Vec<u8>> {
    let mut out = encode_ebml_header(id, Some(payload.len() as u64))?;
    out.extend_from_slice(payload);
    Ok(out)
}

/// In-memory EBML byte stream implementing [`MatroskaIoStream`].
#[derive(Debug, Clone)]
pub struct MemoryEbmlStream {
    data: Vec<u8>,
    pos: u64,
}

impl MemoryEbmlStream {
    /// Creates a new `MemoryEbmlStream` positioned at byte 0.
    pub fn new(data: Vec<u8>) -> Self {
        Self { data, pos: 0 }
    }

    /// Returns a slice of the underlying stream buffer.
    pub fn as_slice(&self) -> &[u8] {
        &self.data
    }

    fn default_child_context(
        id: u32,
        fallback: &'static EbmlSemanticContext,
    ) -> &'static EbmlSemanticContext {
        match id {
            MATROSKA_ID_SEGMENT => &CONTEXT_MATROSKA_SEGMENT_CHILDREN,
            MATROSKA_ID_INFO => &CONTEXT_MATROSKA_INFO_CHILDREN,
            EBML_ID_HEADER => &CONTEXT_EBML_HEAD_CHILDREN,
            _ => fallback,
        }
    }

    fn find_in_ancestors(
        mut ctx: &'static EbmlSemanticContext,
        id: u32,
    ) -> Option<(i32, &'static EbmlSemanticItem, &'static EbmlSemanticContext)> {
        let mut depth = 0i32;
        while let Some(parent) = ctx.parent {
            depth += 1;
            if let Some(item) = parent.items.iter().find(|item| item.id == id) {
                return Some((depth, item, parent));
            }
            ctx = parent;
        }
        None
    }
}

impl MatroskaIoStream for MemoryEbmlStream {
    fn set_file_pointer(&mut self, pos: u64) {
        self.pos = pos;
    }

    fn file_pointer(&self) -> u64 {
        self.pos
    }

    fn find_next_element(
        &mut self,
        context: &'static EbmlSemanticContext,
        upper_level: &mut i32,
        max_read: u64,
        allow_dummy: bool,
        _low_pass: i32,
    ) -> Option<Arc<EbmlElement>> {
        let mut cursor = usize::try_from(self.pos).ok()?;
        let limit = if max_read == u64::MAX {
            self.data.len()
        } else {
            self.pos
                .saturating_add(max_read)
                .min(self.data.len() as u64) as usize
        };

        while cursor < limit {
            let slice = &self.data[..limit];
            let (id, id_len) = decode_ebml_id(slice, cursor)?;
            let (maybe_size, size_len) = decode_ebml_size(slice, cursor + id_len)?;

            let elem_pos = cursor as u64;
            let data_start = (cursor + id_len + size_len) as u64;
            self.pos = data_start;

            if let Some(item) = context.items.iter().find(|item| item.id == id) {
                let child_ctx = Self::default_child_context(id, context);
                let el = match maybe_size {
                    Some(sz) => EbmlElement::new_finite(
                        id,
                        item.name,
                        elem_pos,
                        data_start,
                        sz,
                        false,
                        child_ctx,
                    ),
                    None => EbmlElement::new_infinite(
                        id,
                        item.name,
                        elem_pos,
                        data_start,
                        false,
                        child_ctx,
                    ),
                };
                return Some(Arc::new(el));
            }

            if id == EBML_ID_VOID || id == EBML_ID_CRC32 {
                if context.allow_global {
                    let name = if id == EBML_ID_VOID { "EbmlVoid" } else { "EbmlCrc32" };
                    let el = match maybe_size {
                        Some(sz) => EbmlElement::new_finite(
                            id,
                            name,
                            elem_pos,
                            data_start,
                            sz,
                            true,
                            context,
                        ),
                        None => EbmlElement::new_infinite(
                            id,
                            name,
                            elem_pos,
                            data_start,
                            true,
                            context,
                        ),
                    };
                    return Some(Arc::new(el));
                } else if !allow_dummy {
                    match maybe_size {
                        Some(sz) => {
                            let next = data_start.saturating_add(sz);
                            if next > limit as u64 {
                                return None;
                            }
                            cursor = next as usize;
                            self.pos = next;
                            continue;
                        }
                        None => return None,
                    }
                }
            }

            if let Some((levels_up, item, parent_ctx)) = Self::find_in_ancestors(context, id) {
                *upper_level += levels_up;
                let child_ctx = Self::default_child_context(id, parent_ctx);
                let el = match maybe_size {
                    Some(sz) => EbmlElement::new_finite(
                        id,
                        item.name,
                        elem_pos,
                        data_start,
                        sz,
                        false,
                        child_ctx,
                    ),
                    None => EbmlElement::new_infinite(
                        id,
                        item.name,
                        elem_pos,
                        data_start,
                        false,
                        child_ctx,
                    ),
                };
                return Some(Arc::new(el));
            }

            if allow_dummy {
                let el = match maybe_size {
                    Some(sz) => EbmlElement::new_finite(
                        id,
                        format!("Dummy(0x{id:X})"),
                        elem_pos,
                        data_start,
                        sz,
                        true,
                        context,
                    ),
                    None => EbmlElement::new_infinite(
                        id,
                        format!("Dummy(0x{id:X})"),
                        elem_pos,
                        data_start,
                        true,
                        context,
                    ),
                };
                return Some(Arc::new(el));
            }

            // Unknown element when allow_dummy == false: skip if finite.
            match maybe_size {
                Some(sz) => {
                    let next = data_start.saturating_add(sz);
                    if next > limit as u64 {
                        return None;
                    }
                    cursor = next as usize;
                    self.pos = next;
                }
                None => return None,
            }
        }

        None
    }
}

/// Hierarchical EBML stream parser (`mkv::EbmlParser`).
pub struct EbmlParser<S: MatroskaIoStream> {
    p_demux: DemuxContext,
    m_es: S,
    mi_level: usize,
    m_el: [Option<Arc<EbmlElement>>; M_EL_MAXSIZE],
    return_previous_parent: bool,
    mi_user_level: usize,
    mb_keep: bool,
    mb_dummy: bool,
}

impl<S: MatroskaIoStream> EbmlParser<S> {
    /// Constructs a new `EbmlParser` starting with `el_start` at level 0 (`EbmlParser::EbmlParser`).
    pub fn new(es: S, el_start: Arc<EbmlElement>, p_demux: DemuxContext) -> Self {
        let mb_dummy = p_demux.var_inherit_bool("mkv-use-dummy");
        let mut m_el: [Option<Arc<EbmlElement>>; M_EL_MAXSIZE] = Default::default();
        m_el[0] = Some(el_start);
        Self {
            p_demux,
            m_es: es,
            mi_level: 1,
            m_el,
            return_previous_parent: false,
            mi_user_level: 1,
            mb_keep: false,
            mb_dummy,
        }
    }

    /// Reconstructs the parser in place with a new stream, root element, and demuxer context
    /// (`EbmlParser::reconstruct`).
    pub fn reconstruct(&mut self, es: S, el_start: Arc<EbmlElement>, p_demux: DemuxContext) {
        *self = Self::new(es, el_start, p_demux);
    }

    /// Moves one logical level up in the EBML hierarchy (`EbmlParser::Up`).
    pub fn up(&mut self) {
        if self.mi_user_level == self.mi_level && self.m_el[self.mi_level].is_some() {
            self.p_demux
                .msg_warn("MKV/Ebml Parser: Up cannot escape itself");
        }
        assert!(self.mi_user_level != 0, "EbmlParser::Up called at user level 0");
        self.mi_user_level -= 1;
    }

    /// Fallible variant of [`EbmlParser::up`].
    pub fn try_up(&mut self) -> VlcResult<()> {
        if self.mi_user_level == self.mi_level && self.m_el[self.mi_level].is_some() {
            self.p_demux
                .msg_warn("MKV/Ebml Parser: Up cannot escape itself");
        }
        if self.mi_user_level == 0 {
            return Err(VlcError::InvalidArg(
                "EbmlParser::up called at user level 0".to_string(),
            ));
        }
        self.mi_user_level -= 1;
        Ok(())
    }

    /// Descends one level into the current element (`EbmlParser::Down`).
    pub fn down(&mut self) {
        assert!(
            self.m_el[self.mi_level].is_some(),
            "EbmlParser::Down called with no current element at level {}",
            self.mi_level
        );
        assert!(
            self.mi_level + 1 < M_EL_MAXSIZE,
            "EbmlParser::Down exceeded M_EL_MAXSIZE ({M_EL_MAXSIZE})"
        );
        self.mi_user_level += 1;
        self.mi_level += 1;
    }

    /// Fallible variant of [`EbmlParser::down`].
    pub fn try_down(&mut self) -> VlcResult<()> {
        if self.m_el[self.mi_level].is_none() {
            return Err(VlcError::InvalidArg(format!(
                "EbmlParser::down called with no element at level {}",
                self.mi_level
            )));
        }
        if self.mi_level + 1 >= M_EL_MAXSIZE {
            return Err(VlcError::InvalidArg(format!(
                "EbmlParser::down exceeded M_EL_MAXSIZE ({M_EL_MAXSIZE})"
            )));
        }
        self.mi_user_level += 1;
        self.mi_level += 1;
        Ok(())
    }

    /// Marks the current element to be retained across the next advance (`EbmlParser::Keep`).
    pub fn keep(&mut self) {
        self.mb_keep = true;
    }

    /// Clears the keep flag on the current element (`EbmlParser::Unkeep`).
    pub fn unkeep(&mut self) {
        self.mb_keep = false;
    }

    /// Returns whether the keep flag is currently set.
    pub fn is_kept(&self) -> bool {
        self.mb_keep
    }

    /// Returns the current user nesting level (`EbmlParser::GetLevel`).
    pub fn get_level(&self) -> usize {
        self.mi_user_level
    }

    /// Resets the parser to the start of the root element `m_el[0]` (`EbmlParser::Reset`).
    pub fn reset(&mut self, p_demux: DemuxContext) {
        while self.mi_level > 0 {
            self.m_el[self.mi_level] = None;
            self.mi_level -= 1;
        }
        self.p_demux = p_demux;
        self.mi_user_level = 1;
        self.mi_level = 1;
        self.return_previous_parent = false;
        if let Some(ref root) = self.m_el[0] {
            self.m_es.set_file_pointer(root.data_start());
        }
    }

    /// Retrieves the next EBML element at the current level (`EbmlParser::Get`).
    ///
    /// When `allow_overshoot` is `false`, refuses to read beyond the end of an
    /// enclosing finite parent element.
    pub fn get(&mut self, allow_overshoot: bool) -> Option<Arc<EbmlElement>> {
        let mut n_call: usize = 0;

        if self.mi_user_level != self.mi_level {
            return None;
        }

        if self.return_previous_parent {
            let ret = self.m_el[self.mi_level].clone();
            self.return_previous_parent = false;

            if let Some(ref ret_el) = ret {
                if self.mi_level > 0 {
                    if let Some(ref parent) = self.m_el[self.mi_level - 1] {
                        if parent.is_finite_size() {
                            if ret_el.is_finite_size()
                                && ret_el.end_position() > parent.end_position()
                            {
                                self.p_demux.msg_err(format!(
                                    "EBML element at {} extends beyond parent boundary ({} beyond {})",
                                    ret_el.element_position(),
                                    ret_el.end_position(),
                                    parent.end_position()
                                ));
                                self.m_el[self.mi_level] = None;
                                return None;
                            }
                            if !ret_el.is_finite_size() {
                                self.p_demux.msg_dbg(format!(
                                    "Infinite EBML element {} at {} inside finite parent",
                                    ret_el.name(),
                                    ret_el.element_position()
                                ));
                            }
                        }
                    }
                }
            }
            return ret;
        }

        loop {
            let mut i_ulev: i32 = 0;
            let mut do_read = true;
            let mut p_prev = self.m_el[self.mi_level].clone();
            if let Some(ref prev) = p_prev {
                if prev.is_finite_size() {
                    prev.skip_data(&mut self.m_es);
                }
            }

            let i_max_read: u64;
            if self.mi_level == 0 {
                i_max_read = u64::MAX;
            } else if !self.m_el[self.mi_level - 1]
                .as_ref()
                .is_some_and(|p| p.is_finite_size())
            {
                i_max_read = u64::MAX;
            } else if p_prev.is_none() {
                let parent = self.m_el[self.mi_level - 1].as_ref().unwrap();
                let mut max_r = parent.size();
                if max_r == 0 && self.mi_level > 1 {
                    // Check if the parent still has data to read within its finite grandparent.
                    if let Some(ref grandparent) = self.m_el[self.mi_level - 2] {
                        if grandparent.is_finite_size()
                            && parent.end_position() < grandparent.end_position()
                        {
                            let top = grandparent.end_position();
                            let bom = parent.end_position();
                            max_r = top - bom;
                        }
                    }
                }
                i_max_read = max_r;
            } else {
                let mut size_lvl = self.mi_level;
                while size_lvl > 0 {
                    let upper_finite = self.m_el[size_lvl - 1]
                        .as_ref()
                        .is_some_and(|e| e.is_finite_size());
                    let cur_finite = self.m_el[size_lvl]
                        .as_ref()
                        .is_some_and(|e| e.is_finite_size());
                    if upper_finite
                        && cur_finite
                        && self.m_el[size_lvl - 1].as_ref().unwrap().end_position()
                            == self.m_el[size_lvl].as_ref().unwrap().end_position()
                    {
                        size_lvl -= 1;
                    } else {
                        break;
                    }
                }
                if size_lvl == 0 && !allow_overshoot {
                    i_ulev = self.mi_level as i32; // trick to go all the way up
                    self.m_el[self.mi_level] = None;
                    do_read = false;
                    i_max_read = 0;
                } else if size_lvl == 0
                    || !self.m_el[size_lvl - 1]
                        .as_ref()
                        .is_some_and(|e| e.is_finite_size())
                    || !self.m_el[size_lvl]
                        .as_ref()
                        .is_some_and(|e| e.is_finite_size())
                {
                    i_max_read = u64::MAX;
                } else {
                    let top = self.m_el[size_lvl - 1].as_ref().unwrap().end_position();
                    let bom = self.m_el[self.mi_level].as_ref().unwrap().end_position();
                    i_max_read = top.saturating_sub(bom);
                }
            }

            if do_read {
                if self.m_el[self.mi_level].is_some() && !self.mb_keep {
                    self.m_el[self.mi_level] = None;
                    p_prev = None;
                }

                // If the parent is a segment, use the segment context when creating children,
                // otherwise continue with the parent's semantic context.
                let seg_ctx = kax_segment_vlc_context();
                let e_context = if self.mi_level == 0 {
                    seg_ctx
                } else {
                    let parent_ctx = self.m_el[self.mi_level - 1]
                        .as_ref()
                        .map(|e| e.context())
                        .unwrap_or(seg_ctx);
                    if parent_ctx.master_id == seg_ctx.master_id {
                        seg_ctx
                    } else {
                        parent_ctx
                    }
                };

                self.m_el[self.mi_level] = if i_max_read == 0 {
                    None
                } else {
                    self.m_es.find_next_element(
                        e_context,
                        &mut i_ulev,
                        i_max_read,
                        self.mb_dummy || (self.mi_level > 1),
                        1,
                    )
                };

                if self.m_el[self.mi_level].is_none() && i_max_read != u64::MAX {
                    self.p_demux.msg_dbg("found nothing, go up");
                    i_ulev = 1;
                }
            }

            if i_ulev > 0 {
                if p_prev.is_some() {
                    self.mb_keep = false;
                }
                while i_ulev > 0 {
                    if self.mi_level == 1 {
                        self.mi_level = 0;
                        return None;
                    }

                    self.m_el[self.mi_level - 1] = self.m_el[self.mi_level].take();
                    self.return_previous_parent = self.m_el[self.mi_level - 1].is_some();

                    self.mi_level -= 1;
                    i_ulev -= 1;
                }
                return None;
            }

            if self.m_el[self.mi_level].is_none() {
                self.p_demux
                    .msg_dbg("MKV/Ebml Parser: m_el[mi_level] == NULL");
                if let Some(ref prev) = p_prev {
                    if prev.is_finite_size() {
                        prev.skip_data(&mut self.m_es);
                    }
                }
            } else if self.m_el[self.mi_level]
                .as_ref()
                .is_some_and(|e| e.is_dummy())
                && !self.mb_dummy
            {
                let mut b_bad_position = false;
                if self.mi_level == 0 {
                    self.p_demux
                        .msg_err("Got invalid lvl 0 element... Aborting");
                    return None;
                }

                let cur_el = self.m_el[self.mi_level].as_ref().unwrap().clone();
                if self.mi_level > 1 {
                    if let Some(ref prev) = p_prev {
                        if prev.is_finite_size()
                            && prev.end_position() != cur_el.element_position()
                        {
                            self.p_demux.msg_err(format!(
                                "Dummy Element at unexpected position ({} instead of {})... corrupted file?",
                                cur_el.element_position(),
                                prev.end_position()
                            ));
                            b_bad_position = true;
                        }
                    }
                }

                if p_prev.is_some() {
                    self.mb_keep = false;
                }

                let parent_finite = self.m_el[self.mi_level - 1]
                    .as_ref()
                    .is_some_and(|p| p.is_finite_size());
                let parent_end = self.m_el[self.mi_level - 1]
                    .as_ref()
                    .map(|p| p.end_position())
                    .unwrap_or(u64::MAX);

                if n_call < M_EL_MAXSIZE
                    && !b_bad_position
                    && cur_el.is_finite_size()
                    && (!parent_finite || cur_el.end_position() <= parent_end)
                {
                    self.p_demux.msg_warn(format!(
                        "Dummy element found {}... skipping it",
                        cur_el.element_position()
                    ));
                    n_call += 1;
                } else {
                    self.p_demux.msg_err(format!(
                        "Dummy element too large or misplaced at {}... skipping to next upper element",
                        cur_el.element_position()
                    ));

                    if cur_el.is_finite_size()
                        && parent_finite
                        && cur_el.element_position() >= parent_end
                    {
                        self.p_demux
                            .msg_err("This element is outside its known parent... upping level");
                        self.m_el[self.mi_level - 1] = self.m_el[self.mi_level].take();
                        self.return_previous_parent = self.m_el[self.mi_level - 1].is_some();
                        self.mi_level -= 1;
                        return None;
                    }
                }

                continue;
            }

            if p_prev.is_some() {
                self.mb_keep = false;
            }
            return self.m_el[self.mi_level].clone();
        }
    }

    /// Returns `true` if `el` is identical (`Arc::ptr_eq`) to any ancestor element
    /// strictly above `mi_level` (`EbmlParser::IsTopPresent`).
    pub fn is_top_present(&self, el: &Arc<EbmlElement>) -> bool {
        for i in 0..self.mi_level {
            if let Some(ref ancestor) = self.m_el[i] {
                if Arc::ptr_eq(ancestor, el) {
                    return true;
                }
            }
        }
        false
    }

    /// Returns a reference to the demuxer context.
    pub fn demux(&self) -> &DemuxContext {
        &self.p_demux
    }

    /// Returns a mutable reference to the demuxer context.
    pub fn demux_mut(&mut self) -> &mut DemuxContext {
        &mut self.p_demux
    }

    /// Returns a reference to the underlying EBML stream.
    pub fn stream(&self) -> &S {
        &self.m_es
    }

    /// Returns a mutable reference to the underlying EBML stream.
    pub fn stream_mut(&mut self) -> &mut S {
        &mut self.m_es
    }
}

impl<S: MatroskaIoStream> Drop for EbmlParser<S> {
    fn drop(&mut self) {
        if self.mi_level == 0 {
            self.m_el[1] = None;
            return;
        }
        for i in 1..=self.mi_level {
            if !self.mb_keep {
                self.m_el[i] = None;
            }
            self.mb_keep = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_segment_hierarchy_down_up_and_reset() {
        let ts_scale_bytes = encode_ebml_element(MATROSKA_ID_TIMECODESCALE, &[0x0F, 0x42, 0x40]).unwrap();
        let info_bytes = encode_ebml_element(MATROSKA_ID_INFO, &ts_scale_bytes).unwrap();
        let tracks_bytes = encode_ebml_element(MATROSKA_ID_TRACKS, &[0xAA, 0xBB]).unwrap();
        let mut seg_body = Vec::new();
        seg_body.extend_from_slice(&info_bytes);
        seg_body.extend_from_slice(&tracks_bytes);

        let segment_bytes = encode_ebml_element(MATROSKA_ID_SEGMENT, &seg_body).unwrap();
        let header_size = segment_bytes.len() - seg_body.len();

        let root = Arc::new(EbmlElement::new_finite(
            MATROSKA_ID_SEGMENT,
            "Segment",
            0,
            header_size as u64,
            seg_body.len() as u64,
            false,
            matroska_segment_children_context(),
        ));

        let mut stream = MemoryEbmlStream::new(segment_bytes);
        stream.set_file_pointer(root.data_start());

        let mut parser = EbmlParser::new(stream, root.clone(), DemuxContext::new());
        assert_eq!(parser.get_level(), 1);
        assert!(parser.is_top_present(&root));

        let first = parser.get(true).expect("expected Info element");
        assert_eq!(first.id, MATROSKA_ID_INFO);
        assert_eq!(first.size(), ts_scale_bytes.len() as u64);
        assert!(!parser.is_top_present(&first));

        parser.down();
        assert_eq!(parser.get_level(), 2);
        assert!(parser.is_top_present(&first));

        let ts_scale = parser.get(true).expect("expected TimecodeScale inside Info");
        assert_eq!(ts_scale.id, MATROSKA_ID_TIMECODESCALE);

        // Next read hits end of Info and steps up to Segment, caching Tracks via return_previous_parent.
        assert!(parser.get(true).is_none());
        parser.up();
        assert_eq!(parser.get_level(), 1);

        let second = parser.get(false).expect("expected Tracks element");
        assert_eq!(second.id, MATROSKA_ID_TRACKS);
        assert_eq!(second.size(), 2);

        // End of finite segment with allow_overshoot = false returns None.
        assert!(parser.get(false).is_none());

        // Reset seeks back to segment data_start and yields Info again.
        parser.reset(DemuxContext::new());
        assert_eq!(parser.get_level(), 1);
        let re_first = parser.get(true).expect("expected Info after Reset");
        assert_eq!(re_first.id, MATROSKA_ID_INFO);
    }

    #[test]
    fn skips_dummy_elements_when_disabled_and_exposes_when_enabled() {
        let dummy_id = 0x4286;
        let dummy_bytes = encode_ebml_element(dummy_id, &[1, 2, 3, 4]).unwrap();
        let info_bytes = encode_ebml_element(MATROSKA_ID_INFO, &[9, 8]).unwrap();

        let mut seg_body = Vec::new();
        seg_body.extend_from_slice(&dummy_bytes);
        seg_body.extend_from_slice(&info_bytes);

        let segment_bytes = encode_ebml_element(MATROSKA_ID_SEGMENT, &seg_body).unwrap();
        let header_size = segment_bytes.len() - seg_body.len();
        let seg_ctx = matroska_segment_children_context();

        // Build a level-1 parent inside a root so mi_level == 2 (where allow_dummy is true).
        let outer = Arc::new(EbmlElement::new_finite(
            MATROSKA_ID_SEGMENT,
            "Root",
            0,
            0,
            segment_bytes.len() as u64,
            false,
            seg_ctx,
        ));
        let inner = Arc::new(EbmlElement::new_finite(
            MATROSKA_ID_SEGMENT,
            "Segment",
            0,
            header_size as u64,
            seg_body.len() as u64,
            false,
            seg_ctx,
        ));

        // 1. Default mkv-use-dummy = false skips dummy and returns Info.
        let mut s1 = MemoryEbmlStream::new(segment_bytes.clone());
        s1.set_file_pointer(inner.data_start());
        let mut p1 = EbmlParser::new(s1, outer.clone(), DemuxContext::new());
        p1.m_el[1] = Some(inner.clone());
        p1.down();
        let got = p1.get(true).expect("Info should follow skipped dummy");
        assert_eq!(got.id, MATROSKA_ID_INFO);
        assert!(
            p1.demux()
                .logs
                .iter()
                .any(|l| l.level == DemuxLogLevel::Warning && l.message.contains("Dummy element found"))
        );

        // 2. With mkv-use-dummy = true, dummy is returned directly.
        let mut demux_dummy = DemuxContext::new();
        demux_dummy.set_var("mkv-use-dummy", VlcValue::Bool(true));
        let mut s2 = MemoryEbmlStream::new(segment_bytes);
        s2.set_file_pointer(inner.data_start());
        let mut p2 = EbmlParser::new(s2, outer, demux_dummy);
        p2.m_el[1] = Some(inner);
        p2.down();
        let got_dummy = p2.get(true).expect("Dummy should be returned when mkv-use-dummy=true");
        assert!(got_dummy.is_dummy());
        assert_eq!(got_dummy.id, dummy_id);
    }

    #[test]
    fn keep_unkeep_and_vint_decoding_edge_cases() {
        let header = encode_ebml_header(EBML_ID_HEADER, None).unwrap();
        let (id, id_len) = decode_ebml_id(&header, 0).expect("valid 4-byte ID");
        assert_eq!(id, EBML_ID_HEADER);
        assert_eq!(id_len, 4);
        let (sz, sz_len) = decode_ebml_size(&header, id_len).expect("valid infinite VINT size");
        assert_eq!(sz, None);
        assert_eq!(sz_len, 1);

        let root = Arc::new(EbmlElement::new_infinite(
            MATROSKA_ID_SEGMENT,
            "Segment",
            0,
            0,
            false,
            kax_segment_vlc_context(),
        ));
        let seg_data = encode_ebml_element(EBML_ID_HEADER, &[0x42]).unwrap();
        let mut parser = EbmlParser::new(
            MemoryEbmlStream::new(seg_data),
            root,
            DemuxContext::new(),
        );
        let head = parser.get(true).expect("expected EBMLHead");
        assert_eq!(head.id, EBML_ID_HEADER);
        parser.keep();
        assert!(parser.is_kept());
        parser.unkeep();
        assert!(!parser.is_kept());

        // Calling up at user_level 1 drops to 0; try_up at 0 returns InvalidArg error.
        parser.up();
        assert_eq!(parser.get_level(), 0);
        assert!(matches!(parser.try_up(), Err(VlcError::InvalidArg(_))));
        assert!(
            parser
                .demux()
                .logs
                .iter()
                .any(|l| l.level == DemuxLogLevel::Warning && l.message.contains("Up cannot escape itself"))
        );
    }
}
