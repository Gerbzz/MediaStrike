//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/demux.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/demux/mkv/demux.cpp` (with supporting `demux_sys_t` types from `demux.hpp`)
//! - Copyright (C) 2003-2004 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>, Steve Lhomme <steve.lhomme@free.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements Matroska (`demux_sys_t`) segment discovery/analysis, linked-segment
//! edition & title publishing, unused stream/segment pruning, playback preparation,
//! chapter jumping, codec-private command browsing, chapter UID lookup, and SPU
//! highlight forwarding.

use std::io::{Cursor, Read, Seek, SeekFrom};

use crate::prelude::*;

/// Maximum byte window scanned for the initial `EbmlHead` element.
pub const EBML_HEAD_MAX_SEARCH: u64 = 1024;

/// Maximum supported Matroska `DocTypeReadVersion` (upstream checks `> 5`).
pub const MKV_MAX_DOC_READ_VERSION: u64 = 5;

/// Default Matroska timestamp scale in nanoseconds (1 ms).
pub const MKVD_TIMECODESCALE: u64 = 1_000_000;

/// EBML IDs used during header and segment discovery.
pub const EBML_ID_HEADER: u32 = 0x1A45_DFA3;
pub const EBML_ID_DOCTYPE: u32 = 0x4282;
pub const EBML_ID_DOCTYPE_VERSION: u32 = 0x4287;
pub const EBML_ID_DOCTYPE_READ_VERSION: u32 = 0x4285;
pub const EBML_ID_SEGMENT: u32 = 0x1853_8067;
pub const EBML_ID_INFO: u32 = 0x1549_A966;
pub const EBML_ID_SEGMENT_UID: u32 = 0x73A4;
pub const EBML_ID_SEGMENT_FAMILY: u32 = 0x4444;
pub const EBML_ID_VOID: u32 = 0xEC;
pub const EBML_ID_CRC32: u32 = 0xBF;

/// Diagnostic log severity mirroring VLC `msg_Dbg` / `msg_Warn` / `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxLogLevel {
    Debug,
    Warn,
    Error,
}

/// Captured diagnostic message on `DemuxContext`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DemuxLogEntry {
    pub level: DemuxLogLevel,
    pub message: String,
}

/// Lightweight demuxer host state (`demux_t`) for logging and seek tracing.
#[derive(Debug, Clone, Default)]
pub struct DemuxContext {
    pub logs: Vec<DemuxLogEntry>,
    pub seek_history: Vec<VlcTick>,
}

impl DemuxContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn msg_dbg(&mut self, msg: impl Into<String>) {
        self.logs.push(DemuxLogEntry {
            level: DemuxLogLevel::Debug,
            message: msg.into(),
        });
    }

    pub fn msg_warn(&mut self, msg: impl Into<String>) {
        self.logs.push(DemuxLogEntry {
            level: DemuxLogLevel::Warn,
            message: msg.into(),
        });
    }

    pub fn msg_err(&mut self, msg: impl Into<String>) {
        self.logs.push(DemuxLogEntry {
            level: DemuxLogLevel::Error,
            message: msg.into(),
        });
    }
}

/// Binary EBML payload (`EbmlBinary`), e.g. SegmentUID / SegmentFamily.
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct EbmlBinary(pub Vec<u8>);

impl EbmlBinary {
    pub fn new(bytes: impl Into<Vec<u8>>) -> Self {
        Self(bytes.into())
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// Parsed `EbmlHead` header fields.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EbmlHead {
    pub doc_type: String,
    pub doc_type_version: u64,
    pub doc_type_read_version: u64,
}

impl Default for EbmlHead {
    fn default() -> Self {
        Self {
            doc_type: String::from("matroska"),
            doc_type_version: 1,
            doc_type_read_version: 1,
        }
    }
}

/// Discovered EBML element header in a stream.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EbmlElement {
    pub id: u32,
    pub offset: u64,
    pub data_offset: u64,
    /// `None` represents an unknown/infinite EBML element size.
    pub size: Option<u64>,
    pub is_dummy: bool,
}

impl EbmlElement {
    pub fn is_finite_size(&self) -> bool {
        self.size.is_some()
    }

    pub fn is_id(&self, expected_id: u32) -> bool {
        !self.is_dummy && self.id == expected_id
    }

    pub fn end_offset(&self) -> Option<u64> {
        self.size.and_then(|s| self.data_offset.checked_add(s))
    }

    /// Reads the `EbmlHead` payload (`EDocType`, `EDocTypeVersion`, `EDocTypeReadVersion`).
    pub fn read_ebml_head(&self, estream: &mut EbmlStream) -> VlcResult<EbmlHead> {
        if self.id != EBML_ID_HEADER || self.is_dummy {
            return Err(VlcError::InvalidArg("element is not EbmlHead".into()));
        }
        let end = self
            .end_offset()
            .ok_or_else(|| VlcError::InvalidArg("EbmlHead cannot have unknown size".into()))?;
        estream.seek(self.data_offset)?;

        let mut head = EbmlHead {
            doc_type: String::new(),
            doc_type_version: 1,
            doc_type_read_version: 1,
        };

        while estream.position()? < end {
            let child = match estream.read_element_header(end)? {
                Some(el) => el,
                None => break,
            };
            let child_size = child
                .size
                .ok_or_else(|| VlcError::Io("EBML header child has unknown size".into()))?;
            let child_end = child
                .data_offset
                .checked_add(child_size)
                .ok_or_else(|| VlcError::Io("EBML header child size overflow".into()))?;
            if child_end > end {
                return Err(VlcError::Io("EBML header child exceeds parent size".into()));
            }

            match child.id {
                EBML_ID_DOCTYPE => {
                    head.doc_type = estream.read_string(child_size)?;
                }
                EBML_ID_DOCTYPE_VERSION => {
                    head.doc_type_version = estream.read_uint(child_size)?;
                }
                EBML_ID_DOCTYPE_READ_VERSION => {
                    head.doc_type_read_version = estream.read_uint(child_size)?;
                }
                _ => {
                    estream.seek(child_end)?;
                }
            }
        }

        estream.seek(end)?;
        Ok(head)
    }

    /// Skips past the element's payload (`SkipData`), returning whether the cursor advanced.
    pub fn skip_data(&self, estream: &mut EbmlStream) -> VlcResult<bool> {
        if let Some(end) = self.end_offset() {
            estream.seek(end)?;
            Ok(true)
        } else {
            Ok(false)
        }
    }
}

/// Pure-Rust EBML stream reader (`matroska_iostream_c` / `EbmlStream`).
#[derive(Debug, Clone)]
pub struct EbmlStream {
    cursor: Cursor<Vec<u8>>,
    len: u64,
}

impl EbmlStream {
    pub fn from_bytes(data: Vec<u8>) -> Self {
        let len = data.len() as u64;
        Self {
            cursor: Cursor::new(data),
            len,
        }
    }

    pub fn len(&self) -> u64 {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn position(&mut self) -> VlcResult<u64> {
        self.cursor
            .stream_position()
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    pub fn seek(&mut self, pos: u64) -> VlcResult<u64> {
        self.cursor
            .seek(SeekFrom::Start(pos))
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    fn read_exact_bytes(&mut self, len: usize) -> VlcResult<Vec<u8>> {
        let mut buf = vec![0u8; len];
        self.cursor
            .read_exact(&mut buf)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        Ok(buf)
    }

    fn read_u8(&mut self) -> VlcResult<Option<u8>> {
        let mut b = [0u8; 1];
        match self.cursor.read(&mut b) {
            Ok(0) => Ok(None),
            Ok(_) => Ok(Some(b[0])),
            Err(e) => Err(VlcError::Io(e.to_string())),
        }
    }

    /// Reads an EBML VINT Element ID (retaining the leading width marker bit).
    pub fn read_ebml_id(&mut self) -> VlcResult<Option<u32>> {
        let first = match self.read_u8()? {
            Some(b) => b,
            None => return Ok(None),
        };
        if first == 0 {
            return Err(VlcError::Io("invalid zero-prefixed EBML ID".into()));
        }
        let lz = first.leading_zeros() as usize;
        if lz > 3 {
            return Err(VlcError::Io("EBML ID exceeds 4 bytes".into()));
        }
        let mut val = first as u32;
        for _ in 0..lz {
            let next = self.read_u8()?.ok_or(VlcError::Eof)?;
            val = (val << 8) | (next as u32);
        }
        Ok(Some(val))
    }

    /// Reads an EBML VINT data size (`None` indicates unknown/infinite size).
    pub fn read_ebml_size(&mut self) -> VlcResult<Option<u64>> {
        let first = self.read_u8()?.ok_or(VlcError::Eof)?;
        if first == 0 {
            return Err(VlcError::Io("invalid zero-prefixed EBML size".into()));
        }
        let lz = first.leading_zeros() as usize;
        let width = 1 + lz;
        let mask = (1u8 << (7 - lz)) - 1;
        let mut val = (first & mask) as u64;
        for _ in 0..lz {
            let next = self.read_u8()?.ok_or(VlcError::Eof)?;
            val = (val << 8) | (next as u64);
        }
        let all_ones = if width == 8 {
            (1u64 << 56) - 1
        } else {
            (1u64 << (7 * width)) - 1
        };
        if val == all_ones {
            Ok(None)
        } else {
            Ok(Some(val))
        }
    }

    pub fn read_element_header(&mut self, limit: u64) -> VlcResult<Option<EbmlElement>> {
        let offset = self.position()?;
        if offset >= limit || offset >= self.len {
            return Ok(None);
        }
        let id = match self.read_ebml_id()? {
            Some(id) => id,
            None => return Ok(None),
        };
        let size = self.read_ebml_size()?;
        let data_offset = self.position()?;
        Ok(Some(EbmlElement {
            id,
            offset,
            data_offset,
            size,
            is_dummy: false,
        }))
    }

    pub fn read_uint(&mut self, size: u64) -> VlcResult<u64> {
        if size > 8 {
            return Err(VlcError::InvalidArg("EBML uint larger than 8 bytes".into()));
        }
        let bytes = self.read_exact_bytes(size as usize)?;
        let mut val = 0u64;
        for b in bytes {
            val = (val << 8) | (b as u64);
        }
        Ok(val)
    }

    pub fn read_string(&mut self, size: u64) -> VlcResult<String> {
        if size > 64 * 1024 {
            return Err(VlcError::InvalidArg("EBML string exceeds safety limit".into()));
        }
        let mut bytes = self.read_exact_bytes(size as usize)?;
        while bytes.last() == Some(&0) {
            bytes.pop();
        }
        String::from_utf8(bytes).map_err(|e| VlcError::Io(e.to_string()))
    }

    pub fn read_binary(&mut self, size: u64) -> VlcResult<EbmlBinary> {
        if size > 1024 * 1024 {
            return Err(VlcError::InvalidArg("EBML binary exceeds safety limit".into()));
        }
        let bytes = self.read_exact_bytes(size as usize)?;
        Ok(EbmlBinary(bytes))
    }

    /// Scans forward up to `max_data_size` bytes for the next element matching `target_id`.
    pub fn find_next_id(&mut self, target_id: u32, max_data_size: u64) -> Option<EbmlElement> {
        let start = self.position().ok()?;
        let limit = start.saturating_add(max_data_size).min(self.len);

        while self.position().ok()? < limit {
            let el = match self.read_element_header(limit) {
                Ok(Some(el)) => el,
                _ => return None,
            };
            if el.id == target_id {
                return Some(el);
            }
            match el.end_offset() {
                Some(next_pos) if next_pos <= self.len => {
                    if self.seek(next_pos).is_err() {
                        return None;
                    }
                }
                _ => return None,
            }
        }
        None
    }
}

/// Chapter codec identifier (`chapter_codec_id` in `mkv.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum ChapterCodecId {
    Native = 0,
    Dvd = 1,
}

pub type ChapterUid = u64;

/// Chapter codec command entry attached to a `ChapterItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ChapterCodecCmd {
    pub codec_id: ChapterCodecId,
    pub payload: Vec<u8>,
    pub command: String,
}

/// Chapter item (`chapter_item_c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ChapterItem {
    pub uid: ChapterUid,
    pub name: String,
    pub codec_cmds: Vec<ChapterCodecCmd>,
    /// If true, `enter()` handles playback jump itself and returns `true`.
    pub handle_enter_internally: bool,
    pub entered: bool,
}

impl ChapterItem {
    pub fn new(uid: ChapterUid, name: impl Into<String>) -> Self {
        Self {
            uid,
            name: name.into(),
            codec_cmds: Vec::new(),
            handle_enter_internally: false,
            entered: false,
        }
    }

    pub fn enter(&mut self, _do_subs: bool) -> bool {
        self.entered = true;
        self.handle_enter_internally
    }
}

/// Tag target scope (`tag_target_type` in `matroska_segment.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TagTargetType {
    WholeSegment,
    TrackUid,
    EditionUid,
    ChapterUid,
    AttachmentUid,
}

/// Simple tag key-value entry (`SimpleTag`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SimpleTag {
    pub tag_name: String,
    pub lang: String,
    pub value: String,
    pub sub_tags: Vec<SimpleTag>,
}

/// Matroska tag block (`Tag`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Tag {
    pub tag_type: TagTargetType,
    pub target_type: u64,
    pub uid: u64,
    pub simple_tags: Vec<SimpleTag>,
}

impl Default for Tag {
    fn default() -> Self {
        Self {
            tag_type: TagTargetType::WholeSegment,
            target_type: 50,
            uid: 0,
            simple_tags: Vec::new(),
        }
    }
}

/// Chapter edition metadata (`chapter_edition_c`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ChapterEdition {
    pub uid: u64,
    pub name: String,
    pub ordered: bool,
    pub chapters: Vec<(ChapterItem, VlcTick, VlcTick)>,
}

/// Published chapter seekpoint inside an `InputTitle`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Seekpoint {
    pub time_offset: VlcTick,
    pub name: String,
}

/// Playlist / edition title (`input_title_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputTitle {
    pub name: Option<String>,
    pub length: VlcTick,
    pub seekpoints: Vec<Seekpoint>,
}

impl InputTitle {
    pub fn new() -> Self {
        Self::default()
    }
}

/// SPU highlight rectangle (`vlc_spu_highlight_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcSpuHighlight {
    pub x_start: u16,
    pub y_start: u16,
    pub x_end: u16,
    pub y_end: u16,
    pub palette: [u8; 4],
}

/// Event helper (`event_thread_t`).
#[derive(Debug, Clone, Default)]
pub struct EventThread {
    pub last_highlight: Option<VlcSpuHighlight>,
    pub highlight_updates: usize,
}

impl EventThread {
    pub fn set_highlight(&mut self, spu_hl: VlcSpuHighlight) {
        self.last_highlight = Some(spu_hl);
        self.highlight_updates += 1;
    }
}

/// Matroska stream container (`matroska_stream_c`).
#[derive(Debug, Clone)]
pub struct MatroskaStream {
    pub estream: EbmlStream,
    /// IDs of segments discovered on this stream.
    pub segment_ids: Vec<u64>,
    pub used: bool,
}

impl MatroskaStream {
    pub fn new(estream: EbmlStream) -> Self {
        Self {
            estream,
            segment_ids: Vec::new(),
            used: false,
        }
    }

    pub fn is_used(&self) -> bool {
        self.used
    }
}

/// Concrete Matroska segment (`matroska_segment_c`).
#[derive(Debug, Clone)]
pub struct MatroskaSegment {
    pub id: u64,
    pub segment_element: Option<EbmlElement>,
    pub i_timescale: u64,
    pub i_duration: VlcTick,
    pub i_mk_start_time: VlcTick,
    pub pcr_shift: VlcTick,
    pub p_segment_uid: Option<EbmlBinary>,
    pub p_prev_segment_uid: Option<EbmlBinary>,
    pub p_next_segment_uid: Option<EbmlBinary>,
    pub families: Vec<EbmlBinary>,
    pub b_cues: bool,
    pub b_preloaded: bool,
    pub b_ref_external_segments: bool,
    pub b_es_created: bool,
    pub b_information_created: bool,
    pub psz_muxing_application: Option<String>,
    pub psz_writing_application: Option<String>,
    pub psz_title: Option<String>,
    pub stored_editions: Vec<ChapterEdition>,
    pub i_default_edition: usize,
    pub tags: Vec<Tag>,
}

impl MatroskaSegment {
    pub fn new(id: u64, segment_element: Option<EbmlElement>) -> Self {
        Self {
            id,
            segment_element,
            i_timescale: MKVD_TIMECODESCALE,
            i_duration: 0,
            i_mk_start_time: 0,
            pcr_shift: 0,
            p_segment_uid: None,
            p_prev_segment_uid: None,
            p_next_segment_uid: None,
            families: Vec::new(),
            b_cues: false,
            b_preloaded: false,
            b_ref_external_segments: false,
            b_es_created: false,
            b_information_created: false,
            psz_muxing_application: None,
            psz_writing_application: None,
            psz_title: None,
            stored_editions: Vec::new(),
            i_default_edition: 0,
            tags: Vec::new(),
        }
    }

    /// Preloads top-level segment metadata (`SegmentUID`, `SegmentFamily`) if present in `estream`.
    pub fn preload(&mut self, estream: &mut EbmlStream) -> bool {
        if self.b_preloaded {
            return true;
        }
        let saved_pos = estream.position().ok();
        if let Some(ref seg_el) = self.segment_element {
            let scan_limit = seg_el
                .end_offset()
                .unwrap_or_else(|| estream.len())
                .min(estream.len());
            if estream.seek(seg_el.data_offset).is_ok() {
                // Bounded top-level scan for `Info` (`0x1549A966`) to extract SegmentUID/Family.
                let mut steps = 0usize;
                while steps < 64 {
                    steps += 1;
                    let pos = match estream.position() {
                        Ok(p) if p < scan_limit => p,
                        _ => break,
                    };
                    let child = match estream.read_element_header(scan_limit) {
                        Ok(Some(c)) => c,
                        _ => break,
                    };
                    if child.id == EBML_ID_INFO {
                        if let Some(info_end) = child.end_offset() {
                            let info_end = info_end.min(scan_limit);
                            while estream.position().unwrap_or(info_end) < info_end {
                                let sub = match estream.read_element_header(info_end) {
                                    Ok(Some(s)) => s,
                                    _ => break,
                                };
                                match (sub.id, sub.size) {
                                    (EBML_ID_SEGMENT_UID, Some(sz)) => {
                                        if let Ok(uid) = estream.read_binary(sz) {
                                            self.p_segment_uid = Some(uid);
                                        }
                                    }
                                    (EBML_ID_SEGMENT_FAMILY, Some(sz)) => {
                                        if let Ok(fam) = estream.read_binary(sz) {
                                            self.families.push(fam);
                                        }
                                    }
                                    (_, Some(_)) => {
                                        let _ = sub.skip_data(estream);
                                    }
                                    (_, None) => break,
                                }
                            }
                        }
                        break;
                    }
                    let _ = pos;
                    match child.end_offset() {
                        Some(next) if next > child.offset && next <= scan_limit => {
                            if estream.seek(next).is_err() {
                                break;
                            }
                        }
                        _ => break,
                    }
                }
            }
        }
        if let Some(pos) = saved_pos {
            let _ = estream.seek(pos);
        }
        self.b_preloaded = true;
        true
    }

    pub fn preload_family(&mut self, of_segment: &MatroskaSegment) -> bool {
        if self.same_family(of_segment) {
            self.b_preloaded = true;
            true
        } else {
            false
        }
    }

    pub fn same_family(&self, other: &MatroskaSegment) -> bool {
        self.families
            .iter()
            .any(|f| other.families.iter().any(|o| o == f))
    }

    pub fn es_create(&mut self) -> bool {
        self.b_es_created = true;
        true
    }

    pub fn es_destroy(&mut self) {
        self.b_es_created = false;
    }

    pub fn information_create(&mut self, meta: &mut Option<VlcMeta>) {
        self.b_information_created = true;
        let m = meta.get_or_insert_with(VlcMeta::new);
        if let Some(ref title) = self.psz_title {
            m.set("title", title.clone());
        }
        if let Some(ref muxing) = self.psz_muxing_application {
            m.set("encoded_by", muxing.clone());
        }
        if let Some(ref writing) = self.psz_writing_application {
            m.set("writing_application", writing.clone());
        }
    }
}

/// Virtual chapter (`virtual_chapter_c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VirtualChapter {
    pub segment_idx: usize,
    pub chapter: Option<ChapterItem>,
    pub i_mk_virtual_start_time: VlcTick,
    pub i_mk_virtual_stop_time: VlcTick,
    pub i_seekpoint_num: usize,
    pub sub_vchapters: Vec<VirtualChapter>,
}

impl VirtualChapter {
    pub fn new(
        segment_idx: usize,
        chapter: Option<ChapterItem>,
        start: VlcTick,
        stop: VlcTick,
    ) -> Self {
        Self {
            segment_idx,
            chapter,
            i_mk_virtual_start_time: start,
            i_mk_virtual_stop_time: stop,
            i_seekpoint_num: 0,
            sub_vchapters: Vec::new(),
        }
    }

    pub fn find_chapter(&self, find_uid: ChapterUid) -> Option<&VirtualChapter> {
        if let Some(ref ch) = self.chapter {
            if ch.uid == find_uid {
                return Some(self);
            }
        }
        for sub in &self.sub_vchapters {
            if let Some(found) = sub.find_chapter(find_uid) {
                return Some(found);
            }
        }
        None
    }

    pub fn find_chapter_mut(&mut self, find_uid: ChapterUid) -> Option<&mut VirtualChapter> {
        if let Some(ref ch) = self.chapter {
            if ch.uid == find_uid {
                return Some(self);
            }
        }
        for sub in &mut self.sub_vchapters {
            if let Some(found) = sub.find_chapter_mut(find_uid) {
                return Some(found);
            }
        }
        None
    }

    pub fn browse_codec_private<F>(
        &self,
        codec_id: ChapterCodecId,
        matcher: &F,
    ) -> Option<&VirtualChapter>
    where
        F: Fn(&ChapterCodecCmd) -> bool,
    {
        if let Some(ref ch) = self.chapter {
            if ch
                .codec_cmds
                .iter()
                .any(|cmd| cmd.codec_id == codec_id && matcher(cmd))
            {
                return Some(self);
            }
        }
        for sub in &self.sub_vchapters {
            if let Some(found) = sub.browse_codec_private(codec_id, matcher) {
                return Some(found);
            }
        }
        None
    }

    pub fn publish_chapters(
        &mut self,
        title: &mut InputTitle,
        i_user_chapters: &mut usize,
        _level: usize,
        allow_no_name: bool,
    ) {
        let name = self
            .chapter
            .as_ref()
            .map(|c| c.name.clone())
            .unwrap_or_default();
        if !name.is_empty() || allow_no_name {
            *i_user_chapters += 1;
            self.i_seekpoint_num = title.seekpoints.len();
            title.seekpoints.push(Seekpoint {
                time_offset: self.i_mk_virtual_start_time,
                name,
            });
        }
        for sub in &mut self.sub_vchapters {
            sub.publish_chapters(title, i_user_chapters, _level + 1, allow_no_name);
        }
    }
}

/// Virtual edition (`virtual_edition_c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VirtualEdition {
    pub vchapters: Vec<VirtualChapter>,
    pub b_ordered: bool,
    pub i_duration: VlcTick,
    pub p_edition: Option<ChapterEdition>,
}

impl VirtualEdition {
    pub fn from_segment(segment_idx: usize, segment: &MatroskaSegment) -> Self {
        Self {
            vchapters: vec![VirtualChapter::new(
                segment_idx,
                None,
                0,
                segment.i_duration,
            )],
            b_ordered: false,
            i_duration: segment.i_duration,
            p_edition: None,
        }
    }

    pub fn from_edition(segment_idx: usize, edition: &ChapterEdition, fallback_dur: VlcTick) -> Self {
        let mut vchapters = Vec::with_capacity(edition.chapters.len());
        let mut total_dur: VlcTick = 0;
        for (item, start, stop) in &edition.chapters {
            vchapters.push(VirtualChapter::new(
                segment_idx,
                Some(item.clone()),
                *start,
                *stop,
            ));
            if *stop > total_dur {
                total_dur = *stop;
            }
        }
        if vchapters.is_empty() {
            vchapters.push(VirtualChapter::new(segment_idx, None, 0, fallback_dur));
            total_dur = fallback_dur;
        }
        Self {
            vchapters,
            b_ordered: edition.ordered,
            i_duration: if total_dur > 0 { total_dur } else { fallback_dur },
            p_edition: Some(edition.clone()),
        }
    }

    pub fn get_main_name(&self) -> String {
        self.p_edition
            .as_ref()
            .map(|e| e.name.clone())
            .unwrap_or_default()
    }

    pub fn publish_chapters(&mut self, title: &mut InputTitle, i_user_chapters: &mut usize, level: usize) {
        for vchap in &mut self.vchapters {
            vchap.publish_chapters(title, i_user_chapters, level, false);
        }
    }

    pub fn browse_codec_private<F>(
        &self,
        codec_id: ChapterCodecId,
        matcher: &F,
    ) -> Option<&VirtualChapter>
    where
        F: Fn(&ChapterCodecCmd) -> bool,
    {
        for vchap in &self.vchapters {
            if let Some(found) = vchap.browse_codec_private(codec_id, matcher) {
                return Some(found);
            }
        }
        None
    }

    pub fn find_chapter(&self, find_uid: ChapterUid) -> Option<&VirtualChapter> {
        for vchap in &self.vchapters {
            if let Some(found) = vchap.find_chapter(find_uid) {
                return Some(found);
            }
        }
        None
    }
}

/// Virtual segment (`virtual_segment_c`) spanning hard-linked Matroska segments.
#[derive(Debug, Clone)]
pub struct VirtualSegment {
    pub veditions: Vec<VirtualEdition>,
    pub i_current_edition: usize,
    pub b_current_vchapter_entered: bool,
    pub i_sys_title: usize,
    current_vchapter_idx: Option<usize>,
}

impl VirtualSegment {
    pub fn new(segment_idx: usize, opened_segments: &[MatroskaSegment]) -> Self {
        let seg = &opened_segments[segment_idx];
        let mut veditions = Vec::new();
        if seg.stored_editions.is_empty() {
            veditions.push(VirtualEdition::from_segment(segment_idx, seg));
        } else {
            for ed in &seg.stored_editions {
                veditions.push(VirtualEdition::from_edition(segment_idx, ed, seg.i_duration));
            }
        }
        let i_current_edition = if seg.i_default_edition < veditions.len() {
            seg.i_default_edition
        } else {
            0
        };
        let current_vchapter_idx = veditions
            .get(i_current_edition)
            .and_then(|ed| if ed.vchapters.is_empty() { None } else { Some(0) });

        Self {
            veditions,
            i_current_edition,
            b_current_vchapter_entered: false,
            i_sys_title: 0,
            current_vchapter_idx,
        }
    }

    pub fn current_edition(&self) -> Option<&VirtualEdition> {
        self.veditions.get(self.i_current_edition)
    }

    pub fn current_edition_mut(&mut self) -> Option<&mut VirtualEdition> {
        self.veditions.get_mut(self.i_current_edition)
    }

    pub fn current_chapter(&self) -> Option<&VirtualChapter> {
        let idx = self.current_vchapter_idx?;
        self.current_edition()?.vchapters.get(idx)
    }

    pub fn current_segment_idx(&self) -> Option<usize> {
        self.current_chapter().map(|c| c.segment_idx)
    }

    pub fn duration(&self) -> VlcTick {
        self.current_edition().map(|e| e.i_duration).unwrap_or(0)
    }

    pub fn editions(&self) -> &[VirtualEdition] {
        &self.veditions
    }

    pub fn editions_mut(&mut self) -> &mut [VirtualEdition] {
        &mut self.veditions
    }

    pub fn browse_codec_private<F>(
        &self,
        codec_id: ChapterCodecId,
        matcher: &F,
    ) -> Option<&VirtualChapter>
    where
        F: Fn(&ChapterCodecCmd) -> bool,
    {
        self.current_edition()?
            .browse_codec_private(codec_id, matcher)
    }

    pub fn find_chapter(&self, find_uid: ChapterUid) -> Option<&VirtualChapter> {
        for ed in &self.veditions {
            if let Some(found) = ed.find_chapter(find_uid) {
                return Some(found);
            }
        }
        None
    }

    pub fn seek(
        &mut self,
        demuxer: &mut DemuxContext,
        mk_date: VlcTick,
        vchapter: Option<&VirtualChapter>,
        _precise: bool,
    ) -> bool {
        demuxer.seek_history.push(mk_date);
        if let Some(target) = vchapter {
            if let Some(ed) = self.veditions.get(self.i_current_edition) {
                if let Some(pos) = ed.vchapters.iter().position(|c| {
                    c.i_mk_virtual_start_time == target.i_mk_virtual_start_time
                        && c.segment_idx == target.segment_idx
                }) {
                    self.current_vchapter_idx = Some(pos);
                }
            }
        }
        true
    }
}

/// Top-level Matroska demuxer state (`demux_sys_t` in `demux.hpp` / `demux.cpp`).
#[derive(Debug, Clone)]
pub struct DemuxSys {
    pub demuxer: DemuxContext,
    pub b_seekable: bool,
    pub b_fastseekable: bool,
    pub i_pts: VlcTick,
    pub i_pcr: VlcTick,
    pub i_start_pts: VlcTick,
    pub i_mk_chapter_time: VlcTick,
    pub meta: Option<VlcMeta>,
    pub titles: Vec<InputTitle>,
    pub i_current_title: usize,
    pub i_current_seekpoint: usize,
    pub i_updates: u32,
    pub streams: Vec<MatroskaStream>,
    pub opened_segments: Vec<MatroskaSegment>,
    pub used_vsegments: Vec<VirtualSegment>,
    pub i_duration: VlcTick,
    pub trust_cues: bool,
    pub palette: [[u8; 4]; 4],
    pub ev: EventThread,
    current_vsegment_idx: Option<usize>,
    next_segment_id: u64,
}

impl DemuxSys {
    pub fn new(trust_cues: bool) -> Self {
        Self {
            demuxer: DemuxContext::new(),
            b_seekable: false,
            b_fastseekable: false,
            i_pts: VLC_TICK_INVALID,
            i_pcr: VLC_TICK_INVALID,
            i_start_pts: VLC_TICK_0,
            i_mk_chapter_time: 0,
            meta: None,
            titles: Vec::new(),
            i_current_title: 0,
            i_current_seekpoint: 0,
            i_updates: 0,
            streams: Vec::new(),
            opened_segments: Vec::new(),
            used_vsegments: Vec::new(),
            i_duration: -1,
            trust_cues,
            palette: [[0; 4]; 4],
            ev: EventThread::default(),
            current_vsegment_idx: None,
            next_segment_id: 1,
        }
    }

    pub fn current_vsegment(&self) -> Option<&VirtualSegment> {
        let idx = self.current_vsegment_idx?;
        self.used_vsegments.get(idx)
    }

    pub fn current_vsegment_mut(&mut self) -> Option<&mut VirtualSegment> {
        let idx = self.current_vsegment_idx?;
        self.used_vsegments.get_mut(idx)
    }

    /// Ports `demux_sys_t::AnalyseAllSegmentsFound`.
    ///
    /// Verifies the EBML header (`DocType` is `"matroska"` or `"webm"`, `DocTypeReadVersion <= 5`),
    /// scans for all top-level `KaxSegment` elements (if `b_seekable`), preloads each segment,
    /// deduplicates by `SegmentUID`, and records retained segments on `stream`.
    pub fn analyse_all_segments_found(&mut self, stream: &mut MatroskaStream) -> bool {
        let mut b_keep_stream = false;

        // Verify the EBML Header... it shouldn't be bigger than 1kB.
        let p_l0 = match stream.estream.find_next_id(EBML_ID_HEADER, EBML_HEAD_MAX_SEARCH) {
            Some(el) if !el.is_dummy => el,
            _ => {
                self.demuxer.msg_err("No EBML header found");
                return false;
            }
        };

        let head = match p_l0.read_ebml_head(&mut stream.estream) {
            Ok(h) => h,
            Err(_) => {
                self.demuxer.msg_err("EBML Header Read failed");
                return false;
            }
        };

        if head.doc_type != "matroska" && head.doc_type != "webm" {
            self.demuxer.msg_err(format!(
                "Not a Matroska file : DocType = {} ",
                head.doc_type
            ));
            return false;
        }

        if head.doc_type_read_version > MKV_MAX_DOC_READ_VERSION {
            self.demuxer.msg_err(format!(
                "matroska file needs version {} but only versions 1 to 4 supported",
                head.doc_type_read_version
            ));
            return false;
        }

        // Find all segments in this file.
        let mut p_l0 = match stream.estream.find_next_id(EBML_ID_SEGMENT, u64::MAX) {
            Some(el) if !el.is_dummy => Some(el),
            _ => {
                self.demuxer.msg_err("No segment found");
                return false;
            }
        };

        while let Some(el) = p_l0 {
            if el.is_id(EBML_ID_SEGMENT) {
                let seg_id = self.next_segment_id;
                self.next_segment_id += 1;
                let mut segment1 = MatroskaSegment::new(seg_id, Some(el.clone()));
                segment1.preload(&mut stream.estream);

                let already_opened = segment1
                    .p_segment_uid
                    .as_ref()
                    .is_some_and(|uid| self.segment_is_opened(uid));

                if !already_opened {
                    stream.segment_ids.push(seg_id);
                    stream.used = true;
                    self.opened_segments.push(segment1);
                    b_keep_stream = true;
                }
            }

            if !self.b_seekable {
                break;
            }

            if el.is_finite_size() {
                if el.skip_data(&mut stream.estream).unwrap_or(false) {
                    p_l0 = stream
                        .estream
                        .find_next_id(EBML_ID_SEGMENT, u64::MAX)
                        .filter(|next| !next.is_dummy);
                } else {
                    p_l0 = None;
                }
            } else {
                p_l0 = None;
            }
        }

        b_keep_stream
    }

    /// Ports `demux_sys_t::PreloadFamily`.
    pub fn preload_family(&mut self, of_segment: &MatroskaSegment) {
        for seg in &mut self.opened_segments {
            seg.preload_family(of_segment);
        }
    }

    /// Ports `demux_sys_t::PreloadLinked`.
    pub fn preload_linked(&mut self) -> bool {
        if self.opened_segments.is_empty() {
            return false;
        }

        let current_vseg = VirtualSegment::new(0, &self.opened_segments);
        if current_vseg.current_edition().is_none() {
            return false;
        }

        let start_uid = current_vseg
            .current_chapter()
            .and_then(|vc| vc.chapter.as_ref())
            .map(|c| c.uid)
            .unwrap_or(0);
        self.demuxer
            .msg_dbg(format!("NEW START CHAPTER uid={start_uid}"));

        self.used_vsegments.push(current_vseg);
        self.current_vsegment_idx = Some(0);

        for i in 1..self.opened_segments.len() {
            if self.opened_segments[0].same_family(&self.opened_segments[i]) {
                let vseg = VirtualSegment::new(i, &self.opened_segments);
                self.used_vsegments.push(vseg);
            }
        }

        // Publish all editions of all usable segments.
        let mut ij: usize = 0;
        let first_seg_tags = self.opened_segments[0].tags.clone();

        for vseg in &mut self.used_vsegments {
            for ved in vseg.editions_mut() {
                let mut title = InputTitle::new();

                if title.name.is_none() {
                    let edition_name = ved.get_main_name();
                    if !edition_name.is_empty() {
                        title.name = Some(edition_name);
                    } else {
                        let ed_uid = ved.p_edition.as_ref().map(|e| e.uid).unwrap_or(0);
                        for tag in &first_seg_tags {
                            if tag.tag_type == TagTargetType::EditionUid && tag.uid == ed_uid {
                                for st in &tag.simple_tags {
                                    if st.tag_name == "TITLE" {
                                        self.demuxer.msg_dbg(format!(
                                            "Using title \"{}\" from tag for edition {}",
                                            st.value, ed_uid
                                        ));
                                        title.name = Some(st.value.clone());
                                        break;
                                    }
                                }
                            }
                        }

                        if title.name.is_none() {
                            title.name = Some(format!("Segment {ij}"));
                        }
                    }
                }

                ij += 1;
                let mut i_chapters = 0usize;
                ved.publish_chapters(&mut title, &mut i_chapters, 0);
                title.length = ved.i_duration;
                self.titles.push(title);
            }
            vseg.i_sys_title = vseg.i_current_edition;
        }

        true
    }

    /// Ports `demux_sys_t::FreeUnused`.
    pub fn free_unused(&mut self) -> bool {
        self.streams.retain(|s| s.is_used());
        self.opened_segments.retain(|sg| sg.b_preloaded);
        !self.streams.is_empty() && !self.opened_segments.is_empty()
    }

    /// Ports `demux_sys_t::PreparePlayback`.
    pub fn prepare_playback(&mut self, new_vsegment_idx: usize) -> bool {
        let Some(new_seg_idx) = self
            .used_vsegments
            .get(new_vsegment_idx)
            .and_then(|vs| vs.current_segment_idx())
        else {
            return false;
        };

        if self.current_vsegment_idx != Some(new_vsegment_idx) {
            if let Some(old_vseg_idx) = self.current_vsegment_idx {
                if let Some(old_seg_idx) = self
                    .used_vsegments
                    .get(old_vseg_idx)
                    .and_then(|vs| vs.current_segment_idx())
                {
                    if let Some(old_seg) = self.opened_segments.get_mut(old_seg_idx) {
                        old_seg.es_destroy();
                    }
                }
            }

            self.current_vsegment_idx = Some(new_vsegment_idx);
            if let Some(seg) = self.opened_segments.get_mut(new_seg_idx) {
                seg.es_create();
            }
            self.i_current_title = self.used_vsegments[new_vsegment_idx].i_sys_title;
        }

        if let Some(seg) = self.opened_segments.get(new_seg_idx) {
            if !seg.b_cues {
                self.demuxer
                    .msg_warn("no cues/empty cues found->seek won't be precise");
            }
        }

        self.i_duration = self.used_vsegments[new_vsegment_idx].duration();

        if let Some(seg) = self.opened_segments.get_mut(new_seg_idx) {
            seg.information_create(&mut self.meta);
            seg.es_create();
        }

        true
    }

    /// Ports `demux_sys_t::JumpTo`.
    pub fn jump_to(&mut self, vsegment_idx: usize, vchapter: &mut VirtualChapter) {
        let handled = vchapter
            .chapter
            .as_mut()
            .is_some_and(|ch| ch.enter(true));
        if !handled {
            if let Some(vseg) = self.used_vsegments.get_mut(vsegment_idx) {
                vseg.seek(
                    &mut self.demuxer,
                    vchapter.i_mk_virtual_start_time,
                    Some(vchapter),
                    true,
                );
            }
        }
    }

    /// Ports `demux_sys_t::SegmentIsOpened`.
    pub fn segment_is_opened(&self, uid: &EbmlBinary) -> bool {
        self.opened_segments
            .iter()
            .any(|seg| seg.p_segment_uid.as_ref() == Some(uid))
    }

    /// Ports `demux_sys_t::BrowseCodecPrivate`.
    pub fn browse_codec_private<F>(
        &self,
        codec_id: ChapterCodecId,
        matcher: F,
    ) -> Option<(usize, &VirtualChapter)>
    where
        F: Fn(&ChapterCodecCmd) -> bool,
    {
        for (idx, vseg) in self.used_vsegments.iter().enumerate() {
            if let Some(found) = vseg.browse_codec_private(codec_id, &matcher) {
                return Some((idx, found));
            }
        }
        None
    }

    /// Ports `demux_sys_t::FindVChapter`.
    pub fn find_vchapter(&self, find_uid: ChapterUid) -> Option<(usize, &VirtualChapter)> {
        for (idx, vseg) in self.used_vsegments.iter().enumerate() {
            if let Some(found) = vseg.find_chapter(find_uid) {
                return Some((idx, found));
            }
        }
        None
    }

    /// Ports `demux_sys_t::SetHighlight`.
    pub fn set_highlight(&mut self, spu_hl: VlcSpuHighlight) {
        self.ev.set_highlight(spu_hl);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_vint_size(len: u64) -> Vec<u8> {
        // Encode small sizes (< 127) as 1-byte EBML VINT.
        assert!(len < 0x7F);
        vec![0x80 | (len as u8)]
    }

    fn make_ebml_element(id: &[u8], payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(id);
        out.extend_from_slice(&encode_vint_size(payload.len() as u64));
        out.extend_from_slice(payload);
        out
    }

    fn make_mkv_bytes(doc_type: &str, read_version: u8, segment_uids: &[&[u8]]) -> Vec<u8> {
        let mut head_body = Vec::new();
        head_body.extend_from_slice(&make_ebml_element(&[0x42, 0x82], doc_type.as_bytes()));
        head_body.extend_from_slice(&make_ebml_element(&[0x42, 0x85], &[read_version]));

        let mut file = make_ebml_element(&[0x1A, 0x45, 0xDF, 0xA3], &head_body);

        for uid in segment_uids {
            let uid_el = make_ebml_element(&[0x73, 0xA4], uid);
            let info_el = make_ebml_element(&[0x15, 0x49, 0xA9, 0x66], &uid_el);
            let seg_el = make_ebml_element(&[0x18, 0x53, 0x80, 0x67], &info_el);
            file.extend_from_slice(&seg_el);
        }

        file
    }

    #[test]
    fn analyse_segments_valid_dedup_and_reject_bad_header() {
        let uid1 = b"0123456789abcdef";
        let uid2 = b"fedcba9876543210";
        // Two segments with uid1 (duplicate) and one with uid2 -> should keep 2 opened segments.
        let bytes = make_mkv_bytes("matroska", 4, &[uid1, uid1, uid2]);
        let mut sys = DemuxSys::new(true);
        sys.b_seekable = true;
        let mut stream = MatroskaStream::new(EbmlStream::from_bytes(bytes));

        assert!(sys.analyse_all_segments_found(&mut stream));
        assert_eq!(sys.opened_segments.len(), 2);
        assert!(sys.segment_is_opened(&EbmlBinary::new(uid1.to_vec())));
        assert!(sys.segment_is_opened(&EbmlBinary::new(uid2.to_vec())));

        // Reject unsupported DocType and version > 5.
        let bad_doc = make_mkv_bytes("avi", 2, &[uid1]);
        let mut sys_bad = DemuxSys::new(true);
        let mut stream_bad = MatroskaStream::new(EbmlStream::from_bytes(bad_doc));
        assert!(!sys_bad.analyse_all_segments_found(&mut stream_bad));
        assert!(sys_bad
            .demuxer
            .logs
            .iter()
            .any(|l| l.message.contains("Not a Matroska file")));

        let bad_ver = make_mkv_bytes("webm", 6, &[uid1]);
        let mut sys_ver = DemuxSys::new(true);
        let mut stream_ver = MatroskaStream::new(EbmlStream::from_bytes(bad_ver));
        assert!(!sys_ver.analyse_all_segments_found(&mut stream_ver));
        assert!(sys_ver
            .demuxer
            .logs
            .iter()
            .any(|l| l.message.contains("needs version 6")));
    }

    #[test]
    fn preload_linked_publishes_titles_tags_and_prepare_playback() {
        let mut sys = DemuxSys::new(false);
        let fam = EbmlBinary::new(vec![0xAA, 0xBB, 0xCC, 0xDD]);

        let mut seg0 = MatroskaSegment::new(1, None);
        seg0.b_preloaded = true;
        seg0.i_duration = vlc_tick_from_sec(120);
        seg0.families.push(fam.clone());
        seg0.psz_title = Some("Main Movie".into());
        seg0.stored_editions.push(ChapterEdition {
            uid: 42,
            name: String::new(),
            ordered: true,
            chapters: vec![(
                ChapterItem::new(1001, "Intro"),
                0,
                vlc_tick_from_sec(30),
            )],
        });
        seg0.tags.push(Tag {
            tag_type: TagTargetType::EditionUid,
            target_type: 50,
            uid: 42,
            simple_tags: vec![SimpleTag {
                tag_name: "TITLE".into(),
                lang: "eng".into(),
                value: "Director Cut".into(),
                sub_tags: Vec::new(),
            }],
        });

        let mut seg1 = MatroskaSegment::new(2, None);
        seg1.b_preloaded = true;
        seg1.i_duration = vlc_tick_from_sec(45);
        seg1.families.push(fam);
        seg1.b_cues = true;
        seg1.stored_editions.push(ChapterEdition {
            uid: 99,
            name: String::new(),
            ordered: false,
            chapters: vec![(
                ChapterItem::new(2002, "Epilogue"),
                0,
                vlc_tick_from_sec(45),
            )],
        });

        sys.opened_segments.push(seg0);
        sys.opened_segments.push(seg1);

        assert!(sys.preload_linked());
        assert_eq!(sys.used_vsegments.len(), 2);
        assert_eq!(sys.titles.len(), 2);
        assert_eq!(sys.titles[0].name.as_deref(), Some("Director Cut"));
        assert_eq!(sys.titles[0].seekpoints.len(), 1);
        assert_eq!(sys.titles[1].name.as_deref(), Some("Segment 1"));

        // Switch playback from vsegment 0 to vsegment 1.
        assert!(sys.prepare_playback(0));
        assert!(sys.opened_segments[0].b_es_created);
        assert!(sys
            .demuxer
            .logs
            .iter()
            .any(|l| l.message.contains("no cues/empty cues found")));

        assert!(sys.prepare_playback(1));
        assert!(!sys.opened_segments[0].b_es_created);
        assert!(sys.opened_segments[1].b_es_created);
        assert_eq!(sys.i_duration, vlc_tick_from_sec(45));
    }

    #[test]
    fn free_unused_chapter_lookup_jump_and_highlight() {
        let mut sys = DemuxSys::new(true);

        let mut s_used = MatroskaStream::new(EbmlStream::from_bytes(Vec::new()));
        s_used.used = true;
        let s_unused = MatroskaStream::new(EbmlStream::from_bytes(Vec::new()));
        sys.streams.push(s_unused);
        sys.streams.push(s_used);

        let mut seg_drop = MatroskaSegment::new(1, None);
        seg_drop.b_preloaded = false;
        let mut seg_keep = MatroskaSegment::new(2, None);
        seg_keep.b_preloaded = true;
        seg_keep.i_duration = vlc_tick_from_sec(60);

        let mut ch = ChapterItem::new(777, "DVD Menu");
        ch.codec_cmds.push(ChapterCodecCmd {
            codec_id: ChapterCodecId::Dvd,
            payload: vec![0x71, 0x00],
            command: "JumpTT 2".into(),
        });
        seg_keep.stored_editions.push(ChapterEdition {
            uid: 1,
            name: "Ed1".into(),
            ordered: false,
            chapters: vec![(ch, vlc_tick_from_sec(10), vlc_tick_from_sec(60))],
        });

        sys.opened_segments.push(seg_drop);
        sys.opened_segments.push(seg_keep);

        assert!(sys.free_unused());
        assert_eq!(sys.streams.len(), 1);
        assert_eq!(sys.opened_segments.len(), 1);
        assert!(sys.preload_linked());

        let (vseg_idx, found) = sys.find_vchapter(777).expect("chapter 777 should be found");
        assert_eq!(vseg_idx, 0);
        assert_eq!(found.i_mk_virtual_start_time, vlc_tick_from_sec(10));

        let (_, codec_found) = sys
            .browse_codec_private(ChapterCodecId::Dvd, |cmd| cmd.command == "JumpTT 2")
            .expect("DVD codec command should match");
        assert_eq!(codec_found.chapter.as_ref().unwrap().uid, 777);

        let mut target = codec_found.clone();
        sys.jump_to(0, &mut target);
        assert_eq!(sys.demuxer.seek_history, vec![vlc_tick_from_sec(10)]);

        let hl = VlcSpuHighlight {
            x_start: 10,
            y_start: 20,
            x_end: 110,
            y_end: 60,
            palette: [1, 2, 3, 4],
        };
        sys.set_highlight(hl);
        assert_eq!(sys.ev.last_highlight, Some(hl));
        assert_eq!(sys.ev.highlight_updates, 1);
    }
}
