//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/demux.hpp` (and its
//! companion state methods in `modules/demux/mkv/demux.cpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/demux/mkv/demux.hpp` (~154 LOC)
//! - Copyright (C) 2003-2004 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>, Steve Lhomme <steve.lhomme@free.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::sync::Mutex;

use crate::prelude::*;

/// Maximum Matroska `DocTypeReadVersion` supported by the MKV demuxer.
pub const MKV_MAX_DOC_READ_VERSION: u64 = 5;

/// Matroska tag target type value representing an `EDITION_UID`.
pub const MKV_EDITION_TAG_TYPE: u32 = 50;

/// Number of DVD virtual machine parameter registers (`p_PRMs[256]`).
pub const DVD_PRM_COUNT: usize = 256;

/// Number of SPU palette rows and RGBA channels (`palette[4][4]`).
pub const DVD_PALETTE_DIM: usize = 4;

/// Unique Matroska chapter identifier (`chapter_uid`).
pub type ChapterUid = u64;

/// Raw EBML binary identifier/payload (`EbmlBinary`).
pub type EbmlBinary = Vec<u8>;

/// Matroska chapter codec identifier (`mkv::chapter_codec_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum ChapterCodecId {
    #[default]
    Native = 0,
    Dvd = 1,
}

/// Chapter codec command entry (`chapter_codec_cmds_c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ChapterCodecCmds {
    pub codec_id: ChapterCodecId,
    pub private_data: Option<Vec<u8>>,
    pub title_number: i16,
}

impl ChapterCodecCmds {
    pub fn new(codec_id: ChapterCodecId) -> Self {
        Self {
            codec_id,
            private_data: None,
            title_number: -1,
        }
    }
}

/// SPU menu highlight state (`vlc_spu_highlight_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SpuHighlight {
    pub x_start: i32,
    pub y_start: i32,
    pub x_end: i32,
    pub y_end: i32,
    pub button: i32,
    pub palette: [[u8; DVD_PALETTE_DIM]; DVD_PALETTE_DIM],
}

/// Seekpoint within an `InputTitle` (`seekpoint_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputSeekpoint {
    pub time_offset: VlcTick,
    pub name: String,
}

impl InputSeekpoint {
    pub fn new(time_offset: VlcTick, name: impl Into<String>) -> Self {
        Self {
            time_offset,
            name: name.into(),
        }
    }
}

/// Title / edition published by the demuxer (`input_title_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputTitle {
    pub name: Option<String>,
    pub length: VlcTick,
    pub seekpoints: Vec<InputSeekpoint>,
}

/// Embedded Matroska attachment (`input_attachment_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: Option<String>,
    pub data: Vec<u8>,
}

/// Simple tag key/value pair (`SimpleTag`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SimpleTag {
    pub tag_name: String,
    pub value: String,
}

/// Matroska tag entry (`Tag`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MatroskaTag {
    pub tag_type: u32,
    pub uid: u64,
    pub simple_tags: Vec<SimpleTag>,
}

/// Parsed EBML header metadata for segment stream validation.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EbmlHeaderInfo {
    pub doc_type: String,
    pub doc_read_version: u64,
}

impl EbmlHeaderInfo {
    /// Validates that the EBML header describes a supported Matroska/WebM stream.
    pub fn validate(&self) -> VlcResult<()> {
        if self.doc_type != "matroska" && self.doc_type != "webm" {
            return Err(VlcError::Unsupported(format!(
                "Not a Matroska file: DocType = {}",
                self.doc_type
            )));
        }
        if self.doc_read_version > MKV_MAX_DOC_READ_VERSION {
            return Err(VlcError::Unsupported(format!(
                "matroska file needs version {} but only versions 1 to {} supported",
                self.doc_read_version, MKV_MAX_DOC_READ_VERSION
            )));
        }
        Ok(())
    }
}

/// Virtual chapter in the Matroska playback timeline (`virtual_chapter_c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VirtualChapter {
    pub uid: ChapterUid,
    pub i_mk_virtual_start_time: VlcTick,
    pub i_mk_virtual_stop_time: VlcTick,
    pub codec_cmds: Vec<ChapterCodecCmds>,
    pub enter_handled: bool,
}

impl VirtualChapter {
    pub fn new(uid: ChapterUid, start_time: VlcTick, stop_time: VlcTick) -> Self {
        Self {
            uid,
            i_mk_virtual_start_time: start_time,
            i_mk_virtual_stop_time: stop_time,
            codec_cmds: Vec::new(),
            enter_handled: false,
        }
    }
}

/// Virtual edition grouping ordered virtual chapters (`virtual_edition_c`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VirtualEdition {
    pub uid: u64,
    pub main_name: String,
    pub i_duration: VlcTick,
    pub chapters: Vec<VirtualChapter>,
}

impl VirtualEdition {
    /// Publishes chapter seekpoints into `title`, returning the total count added.
    pub fn publish_chapters(&self, title: &mut InputTitle) -> usize {
        for ch in &self.chapters {
            title.seekpoints.push(InputSeekpoint::new(
                ch.i_mk_virtual_start_time,
                format!("Chapter {}", ch.uid),
            ));
        }
        self.chapters.len()
    }
}

/// Physical Matroska segment (`matroska_segment_c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MatroskaSegment {
    pub segment_uid: Option<EbmlBinary>,
    pub family_uids: Vec<EbmlBinary>,
    pub b_preloaded: bool,
    pub b_cues: bool,
    pub duration: VlcTick,
    pub editions: Vec<VirtualEdition>,
    pub tags: Vec<MatroskaTag>,
}

impl Default for MatroskaSegment {
    fn default() -> Self {
        Self {
            segment_uid: None,
            family_uids: Vec::new(),
            b_preloaded: false,
            b_cues: false,
            duration: -1,
            editions: Vec::new(),
            tags: Vec::new(),
        }
    }
}

impl MatroskaSegment {
    /// Returns `true` when `other` belongs to the same Matroska segment family.
    pub fn same_family(&self, other: &Self) -> bool {
        if self.family_uids.is_empty() || other.family_uids.is_empty() {
            return false;
        }
        self.family_uids
            .iter()
            .any(|uid| other.family_uids.iter().any(|other_uid| uid == other_uid))
    }
}

/// Underlying Matroska I/O stream and its discovered segments (`matroska_stream_c`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MatroskaStream {
    pub ebml_header: Option<EbmlHeaderInfo>,
    pub segments: Vec<MatroskaSegment>,
    pub used: bool,
}

impl MatroskaStream {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `matroska_stream_c::isUsed()`.
    pub fn is_used(&self) -> bool {
        self.used || !self.segments.is_empty()
    }
}

/// Ordered virtual playback timeline built from linked segments (`virtual_segment_c`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VirtualSegment {
    pub segment_uids: Vec<EbmlBinary>,
    pub editions: Vec<VirtualEdition>,
    pub i_current_edition: usize,
    pub i_sys_title: usize,
    pub b_cues: bool,
    pub es_created: bool,
    pub info_created: bool,
    pub current_seek_time: VlcTick,
    pub current_chapter_idx: Option<usize>,
}

impl VirtualSegment {
    pub fn from_segment(segment: &MatroskaSegment) -> Self {
        let mut segment_uids = Vec::new();
        if let Some(uid) = &segment.segment_uid {
            segment_uids.push(uid.clone());
        }
        let editions = if segment.editions.is_empty() {
            Vec::new()
        } else {
            segment.editions.clone()
        };
        let current_chapter_idx = editions
            .first()
            .and_then(|ed| if ed.chapters.is_empty() { None } else { Some(0) });
        Self {
            segment_uids,
            editions,
            i_current_edition: 0,
            i_sys_title: 0,
            b_cues: segment.b_cues,
            es_created: false,
            info_created: false,
            current_seek_time: 0,
            current_chapter_idx,
        }
    }

    pub fn current_edition(&self) -> Option<&VirtualEdition> {
        self.editions.get(self.i_current_edition)
    }

    pub fn current_chapter(&self) -> Option<&VirtualChapter> {
        let ed = self.current_edition()?;
        self.current_chapter_idx.and_then(|idx| ed.chapters.get(idx))
    }

    pub fn duration(&self) -> VlcTick {
        self.current_edition()
            .map(|ed| ed.i_duration)
            .unwrap_or(-1)
    }

    pub fn find_chapter(&self, find_uid: ChapterUid) -> Option<usize> {
        let ed = self.current_edition()?;
        ed.chapters.iter().position(|ch| ch.uid == find_uid)
    }

    pub fn browse_codec_private<F>(&self, codec_id: ChapterCodecId, match_fn: F) -> Option<usize>
    where
        F: Fn(&ChapterCodecCmds) -> bool,
    {
        let ed = self.current_edition()?;
        ed.chapters.iter().position(|ch| {
            ch.codec_cmds
                .iter()
                .any(|cmd| cmd.codec_id == codec_id && match_fn(cmd))
        })
    }

    pub fn seek(&mut self, mk_time: VlcTick, chapter_idx: Option<usize>) {
        self.current_seek_time = mk_time;
        if chapter_idx.is_some() {
            self.current_chapter_idx = chapter_idx;
        }
    }
}

/// Location of a resolved virtual chapter inside `DemuxSys::used_vsegments`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VChapterLocation {
    pub vsegment_idx: usize,
    pub vchapter_idx: usize,
}

/// Chapter codec VM interface (`mkv::chapter_codec_vm`).
pub trait ChapterCodecVm {
    fn browse_codec_private(
        &self,
        codec_id: ChapterCodecId,
        match_fn: &dyn Fn(&ChapterCodecCmds) -> bool,
    ) -> Option<VChapterLocation>;

    fn jump_to(&mut self, vsegment_idx: usize, vchapter_idx: usize) -> VlcResult<()>;

    fn current_vsegment(&self) -> Option<&VirtualSegment>;

    fn find_vchapter(&self, find_uid: ChapterUid) -> Option<VChapterLocation>;

    fn set_highlight(&mut self, highlight: SpuHighlight);
}

/// DVD chapter command VM interpreter (`dvd_command_interpretor_c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvdCommandInterpreter {
    p_prms: [u16; DVD_PRM_COUNT],
}

impl Default for DvdCommandInterpreter {
    fn default() -> Self {
        Self::new()
    }
}

impl DvdCommandInterpreter {
    /// Initializes the 256 DVD parameter registers identically to upstream
    /// `dvd_command_interpretor_c`.
    pub fn new() -> Self {
        let mut p_prms = [0u16; DVD_PRM_COUNT];
        p_prms[0x80 + 1] = 15;
        p_prms[0x80 + 2] = 62;
        p_prms[0x80 + 3] = 1;
        p_prms[0x80 + 4] = 1;
        p_prms[0x80 + 7] = 1;
        p_prms[0x80 + 8] = 1;
        p_prms[0x80 + 16] = 0xFFFF;
        p_prms[0x80 + 18] = 0xFFFF;
        Self { p_prms }
    }

    pub fn get_prm(&self, index: usize) -> u16 {
        self.p_prms.get(index).copied().unwrap_or(0)
    }

    pub fn get_gprm(&self, index: usize) -> u16 {
        if index < 16 {
            self.p_prms[index]
        } else {
            0
        }
    }

    pub fn get_sprm(&self, index: usize) -> u16 {
        if (0x80..0x95).contains(&index) {
            self.p_prms[index]
        } else {
            0
        }
    }

    pub fn set_gprm(&mut self, index: usize, value: u16) -> bool {
        if index < 16 {
            self.p_prms[index] = value;
            true
        } else {
            false
        }
    }

    pub fn set_sprm(&mut self, index: usize, value: u16) -> bool {
        if index > 0x80 && index <= 0x8D && index != 0x8C {
            self.p_prms[index] = value;
            true
        } else {
            false
        }
    }
}

/// MatroskaScript chapter command interpreter (`matroska_script_interpretor_c`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MatroskaScriptInterpreter {
    pub executed_commands: Vec<String>,
}

impl MatroskaScriptInterpreter {
    pub const CMD_MS_GOTO_AND_PLAY: &'static str = "GotoAndPlay(";

    pub fn new() -> Self {
        Self::default()
    }
}

/// Matroska navigation/mouse event dispatcher state (`event_thread_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EventThread {
    pub is_running: bool,
    pub b_abort: bool,
    pub last_highlight: Option<SpuHighlight>,
}

impl EventThread {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_highlight(&mut self, spu_hl: SpuHighlight) {
        self.last_highlight = Some(spu_hl);
    }

    pub fn abort_thread(&mut self) {
        self.b_abort = true;
        self.is_running = false;
    }
}

/// Lightweight host demuxer diagnostics context representing `demux_t &demuxer`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DemuxerContext {
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

impl DemuxerContext {
    pub fn msg_warn(&mut self, msg: impl Into<String>) {
        self.warnings.push(msg.into());
    }

    pub fn msg_err(&mut self, msg: impl Into<String>) {
        self.errors.push(msg.into());
    }
}

/// Core Matroska demuxer runtime state (`mkv::demux_sys_t`).
///
/// Implements `ChapterCodecVm`, holds active streams, opened/virtual segments,
/// edition titles, attachments, palette, synchronization mutex, event thread,
/// and lazy chapter-command interpreters.
pub struct DemuxSys {
    pub demuxer: DemuxerContext,
    pub b_seekable: bool,
    pub b_fastseekable: bool,

    pub i_pts: VlcTick,
    pub i_pcr: VlcTick,
    pub i_start_pts: VlcTick,
    pub i_mk_chapter_time: VlcTick,

    pub meta: Option<VlcMeta>,

    /// Matroska editions exposed as input titles (`titles`).
    pub titles: Vec<InputTitle>,
    pub i_current_title: usize,
    pub i_current_seekpoint: usize,
    pub i_updates: u32,

    pub streams: Vec<MatroskaStream>,
    pub stored_attachments: Vec<InputAttachment>,
    pub opened_segments: Vec<MatroskaSegment>,
    pub used_vsegments: Vec<VirtualSegment>,

    /// Duration of the active virtual segment (`i_duration`, initialized to `-1`).
    pub i_duration: VlcTick,

    pub trust_cues: bool,

    pub palette: [[u8; DVD_PALETTE_DIM]; DVD_PALETTE_DIM],
    pub lock_demuxer: Mutex<()>,

    /// Event dispatcher (`ev`).
    pub ev: EventThread,

    current_vsegment_idx: Option<usize>,
    dvd_interpretor: Option<DvdCommandInterpreter>,
    ms_interpreter: Option<MatroskaScriptInterpreter>,
}

impl DemuxSys {
    /// Constructs a new `DemuxSys` matching `demux_sys_t::demux_sys_t`.
    pub fn new(trust_cues: bool) -> Self {
        Self::with_demuxer(DemuxerContext::default(), trust_cues)
    }

    /// Constructs a `DemuxSys` bound to an existing `DemuxerContext`.
    pub fn with_demuxer(demuxer: DemuxerContext, trust_cues: bool) -> Self {
        Self {
            demuxer,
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
            stored_attachments: Vec::new(),
            opened_segments: Vec::new(),
            used_vsegments: Vec::new(),
            i_duration: -1,
            trust_cues,
            palette: [[0; DVD_PALETTE_DIM]; DVD_PALETTE_DIM],
            lock_demuxer: Mutex::new(()),
            ev: EventThread::new(),
            current_vsegment_idx: None,
            dvd_interpretor: None,
            ms_interpreter: None,
        }
    }

    /// Checks whether a segment with `uid` is already present in `opened_segments`
    /// (`SegmentIsOpened`).
    pub fn segment_is_opened(&self, uid: &[u8]) -> bool {
        self.opened_segments
            .iter()
            .any(|seg| seg.segment_uid.as_deref() == Some(uid))
    }

    /// Marks segments belonging to the same family as `of_segment` as preloaded
    /// (`PreloadFamily`).
    pub fn preload_family(&mut self, of_segment: &MatroskaSegment) {
        for seg in &mut self.opened_segments {
            if seg.same_family(of_segment) {
                seg.b_preloaded = true;
            }
        }
    }

    /// Preloads all linked virtual segments and publishes edition titles
    /// (`PreloadLinked`).
    pub fn preload_linked(&mut self) -> bool {
        if self.opened_segments.is_empty() {
            return false;
        }

        let primary_vseg = VirtualSegment::from_segment(&self.opened_segments[0]);
        if primary_vseg.current_edition().is_none() {
            return false;
        }

        self.used_vsegments.push(primary_vseg);
        self.current_vsegment_idx = Some(0);

        for i in 1..self.opened_segments.len() {
            if self.opened_segments[0].same_family(&self.opened_segments[i]) {
                let vseg = VirtualSegment::from_segment(&self.opened_segments[i]);
                self.used_vsegments.push(vseg);
            }
        }

        let first_tags = &self.opened_segments[0].tags;
        let mut segment_counter: usize = 0;

        for vseg in &mut self.used_vsegments {
            for ved in &vseg.editions {
                let mut title = InputTitle::default();
                if !ved.main_name.is_empty() {
                    title.name = Some(ved.main_name.clone());
                } else {
                    for tag in first_tags {
                        if tag.tag_type == MKV_EDITION_TAG_TYPE && tag.uid == ved.uid {
                            if let Some(st) = tag
                                .simple_tags
                                .iter()
                                .find(|st| st.tag_name == "TITLE")
                            {
                                title.name = Some(st.value.clone());
                                break;
                            }
                        }
                    }
                    if title.name.is_none() {
                        title.name = Some(format!("Segment {segment_counter}"));
                    }
                }

                segment_counter += 1;
                ved.publish_chapters(&mut title);
                title.length = ved.i_duration;
                self.titles.push(title);
            }
            vseg.i_sys_title = vseg.i_current_edition;
        }

        true
    }

    /// Drops unused streams and non-preloaded segments (`FreeUnused`).
    /// Returns `true` if both `streams` and `opened_segments` remain non-empty.
    pub fn free_unused(&mut self) -> bool {
        self.streams.retain(|s| s.is_used());
        self.opened_segments.retain(|seg| seg.b_preloaded);
        !self.streams.is_empty() && !self.opened_segments.is_empty()
    }

    /// Switches active playback to `new_vsegment_idx` (`PreparePlayback`).
    pub fn prepare_playback(&mut self, new_vsegment_idx: usize) -> bool {
        if new_vsegment_idx >= self.used_vsegments.len() {
            return false;
        }
        if self.used_vsegments[new_vsegment_idx].editions.is_empty() {
            return false;
        }

        if self.current_vsegment_idx != Some(new_vsegment_idx) {
            if let Some(prev_idx) = self.current_vsegment_idx {
                if let Some(prev) = self.used_vsegments.get_mut(prev_idx) {
                    prev.es_created = false;
                }
            }
            self.current_vsegment_idx = Some(new_vsegment_idx);
            self.i_current_title = self.used_vsegments[new_vsegment_idx].i_sys_title;
        }

        if !self.used_vsegments[new_vsegment_idx].b_cues {
            self.demuxer
                .msg_warn("no cues/empty cues found->seek won't be precise");
        }

        self.i_duration = self.used_vsegments[new_vsegment_idx].duration();
        let vseg = &mut self.used_vsegments[new_vsegment_idx];
        vseg.info_created = true;
        vseg.es_created = true;

        true
    }

    /// Validates the EBML header and registers unique segments found in `stream`
    /// (`AnalyseAllSegmentsFound`).
    pub fn analyse_all_segments_found(&mut self, mut stream: MatroskaStream) -> bool {
        let Some(header) = &stream.ebml_header else {
            self.demuxer.msg_err("No EBML header found");
            return false;
        };

        if let Err(err) = header.validate() {
            self.demuxer.msg_err(err.to_string());
            return false;
        }

        if stream.segments.is_empty() {
            self.demuxer.msg_err("No segment found");
            return false;
        }

        let mut kept_segments = Vec::new();
        let mut keep_stream = false;

        for mut seg in stream.segments.drain(..) {
            seg.b_preloaded = true;
            let already_opened = seg
                .segment_uid
                .as_deref()
                .is_some_and(|uid| self.segment_is_opened(uid));
            if !already_opened {
                self.opened_segments.push(seg.clone());
                kept_segments.push(seg);
                keep_stream = true;
            }
            if !self.b_seekable {
                break;
            }
        }

        if !keep_stream {
            return false;
        }

        stream.segments = kept_segments;
        stream.used = true;
        self.streams.push(stream);
        true
    }

    /// Lazily creates and returns the DVD chapter-command interpreter
    /// (`GetDVDInterpretor`).
    pub fn get_dvd_interpretor(&mut self) -> &mut DvdCommandInterpreter {
        self.dvd_interpretor
            .get_or_insert_with(DvdCommandInterpreter::new)
    }

    /// Lazily creates and returns the MatroskaScript interpreter
    /// (`GetMatroskaScriptInterpreter`).
    pub fn get_matroska_script_interpreter(&mut self) -> &mut MatroskaScriptInterpreter {
        self.ms_interpreter
            .get_or_insert_with(MatroskaScriptInterpreter::new)
    }
}

impl ChapterCodecVm for DemuxSys {
    fn browse_codec_private(
        &self,
        codec_id: ChapterCodecId,
        match_fn: &dyn Fn(&ChapterCodecCmds) -> bool,
    ) -> Option<VChapterLocation> {
        for (vsegment_idx, vseg) in self.used_vsegments.iter().enumerate() {
            if let Some(vchapter_idx) = vseg.browse_codec_private(codec_id, match_fn) {
                return Some(VChapterLocation {
                    vsegment_idx,
                    vchapter_idx,
                });
            }
        }
        None
    }

    fn jump_to(&mut self, vsegment_idx: usize, vchapter_idx: usize) -> VlcResult<()> {
        let vseg = self
            .used_vsegments
            .get_mut(vsegment_idx)
            .ok_or_else(|| VlcError::NotFound("virtual segment index out of range".into()))?;
        let (start_time, enter_handled) = {
            let ed = vseg
                .current_edition()
                .ok_or_else(|| VlcError::NotFound("virtual segment has no active edition".into()))?;
            let ch = ed
                .chapters
                .get(vchapter_idx)
                .ok_or_else(|| VlcError::NotFound("virtual chapter index out of range".into()))?;
            (ch.i_mk_virtual_start_time, ch.enter_handled)
        };

        if !enter_handled {
            vseg.seek(start_time, Some(vchapter_idx));
            self.i_mk_chapter_time = start_time;
        }
        self.current_vsegment_idx = Some(vsegment_idx);
        Ok(())
    }

    fn current_vsegment(&self) -> Option<&VirtualSegment> {
        self.current_vsegment_idx
            .and_then(|idx| self.used_vsegments.get(idx))
    }

    fn find_vchapter(&self, find_uid: ChapterUid) -> Option<VChapterLocation> {
        for (vsegment_idx, vseg) in self.used_vsegments.iter().enumerate() {
            if let Some(vchapter_idx) = vseg.find_chapter(find_uid) {
                return Some(VChapterLocation {
                    vsegment_idx,
                    vchapter_idx,
                });
            }
        }
        None
    }

    fn set_highlight(&mut self, highlight: SpuHighlight) {
        self.ev.set_highlight(highlight);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demux_sys_defaults_match_upstream_constructor() {
        let mut sys = DemuxSys::new(true);
        assert!(!sys.b_seekable);
        assert!(!sys.b_fastseekable);
        assert_eq!(sys.i_pts, VLC_TICK_INVALID);
        assert_eq!(sys.i_pcr, VLC_TICK_INVALID);
        assert_eq!(sys.i_start_pts, VLC_TICK_0);
        assert_eq!(sys.i_mk_chapter_time, 0);
        assert!(sys.meta.is_none());
        assert_eq!(sys.i_current_title, 0);
        assert_eq!(sys.i_current_seekpoint, 0);
        assert_eq!(sys.i_updates, 0);
        assert_eq!(sys.i_duration, -1);
        assert!(sys.trust_cues);
        assert!(sys.current_vsegment().is_none());

        let dvd = sys.get_dvd_interpretor();
        assert_eq!(dvd.get_sprm(0x80 + 1), 15);
        assert_eq!(dvd.get_sprm(0x80 + 2), 62);
        assert_eq!(dvd.get_sprm(0x80 + 16), 0xFFFF);

        let ms = sys.get_matroska_script_interpreter();
        assert!(ms.executed_commands.is_empty());
    }

    #[test]
    fn analyse_preload_and_prepare_playback_lifecycle() {
        let mut sys = DemuxSys::new(false);
        sys.b_seekable = true;

        let seg_uid = vec![1, 2, 3, 4];
        let mut edition = VirtualEdition {
            uid: 42,
            main_name: String::new(),
            i_duration: vlc_tick_from_sec(120),
            chapters: vec![
                VirtualChapter::new(1001, 0, vlc_tick_from_sec(60)),
                VirtualChapter::new(1002, vlc_tick_from_sec(60), vlc_tick_from_sec(120)),
            ],
        };
        edition.chapters[1].codec_cmds.push(ChapterCodecCmds {
            codec_id: ChapterCodecId::Dvd,
            private_data: Some(vec![0xAA]),
            title_number: 2,
        });

        let seg = MatroskaSegment {
            segment_uid: Some(seg_uid.clone()),
            family_uids: vec![vec![9, 9]],
            b_preloaded: false,
            b_cues: false,
            duration: vlc_tick_from_sec(120),
            editions: vec![edition],
            tags: vec![MatroskaTag {
                tag_type: MKV_EDITION_TAG_TYPE,
                uid: 42,
                simple_tags: vec![SimpleTag {
                    tag_name: "TITLE".into(),
                    value: "Director Cut".into(),
                }],
            }],
        };

        let stream = MatroskaStream {
            ebml_header: Some(EbmlHeaderInfo {
                doc_type: "matroska".into(),
                doc_read_version: 4,
            }),
            segments: vec![seg],
            used: false,
        };

        assert!(sys.analyse_all_segments_found(stream));
        assert!(sys.segment_is_opened(&seg_uid));
        assert!(sys.preload_linked());
        assert_eq!(sys.titles.len(), 1);
        assert_eq!(sys.titles[0].name.as_deref(), Some("Director Cut"));
        assert_eq!(sys.titles[0].seekpoints.len(), 2);

        assert!(sys.prepare_playback(0));
        assert_eq!(sys.i_duration, vlc_tick_from_sec(120));
        assert_eq!(sys.demuxer.warnings.len(), 1);
        assert!(sys.free_unused());
    }

    #[test]
    fn chapter_codec_vm_navigation_and_highlight() {
        let mut sys = DemuxSys::new(true);
        let mut ch1 = VirtualChapter::new(10, 0, vlc_tick_from_ms(5_000));
        ch1.codec_cmds.push(ChapterCodecCmds::new(ChapterCodecId::Native));
        let mut ch2 = VirtualChapter::new(20, vlc_tick_from_ms(5_000), vlc_tick_from_ms(10_000));
        ch2.codec_cmds.push(ChapterCodecCmds {
            codec_id: ChapterCodecId::Dvd,
            private_data: Some(vec![1, 2]),
            title_number: 3,
        });

        let seg = MatroskaSegment {
            editions: vec![VirtualEdition {
                uid: 1,
                main_name: "Main".into(),
                i_duration: vlc_tick_from_ms(10_000),
                chapters: vec![ch1, ch2],
            }],
            b_preloaded: true,
            b_cues: true,
            ..Default::default()
        };
        sys.opened_segments.push(seg);
        assert!(sys.preload_linked());

        let found_uid = sys.find_vchapter(20).expect("chapter 20 should exist");
        assert_eq!(
            found_uid,
            VChapterLocation {
                vsegment_idx: 0,
                vchapter_idx: 1,
            }
        );

        let found_codec = sys
            .browse_codec_private(ChapterCodecId::Dvd, &|cmd| cmd.title_number == 3)
            .expect("DVD title 3 should match");
        assert_eq!(found_codec, found_uid);

        sys.jump_to(found_codec.vsegment_idx, found_codec.vchapter_idx)
            .expect("jump_to should succeed");
        assert_eq!(sys.i_mk_chapter_time, vlc_tick_from_ms(5_000));
        assert_eq!(
            sys.current_vsegment().and_then(|v| v.current_chapter()).map(|c| c.uid),
            Some(20)
        );

        let hl = SpuHighlight {
            x_start: 10,
            y_start: 20,
            x_end: 100,
            y_end: 60,
            button: 1,
            palette: [[255; 4]; 4],
        };
        sys.set_highlight(hl);
        assert_eq!(sys.ev.last_highlight, Some(hl));
    }

    #[test]
    fn reject_invalid_ebml_header_and_duplicate_segments() {
        let mut sys = DemuxSys::new(false);
        let bad_stream = MatroskaStream {
            ebml_header: Some(EbmlHeaderInfo {
                doc_type: "avi".into(),
                doc_read_version: 2,
            }),
            segments: vec![MatroskaSegment::default()],
            used: false,
        };
        assert!(!sys.analyse_all_segments_found(bad_stream));
        assert_eq!(sys.demuxer.errors.len(), 1);
        assert!(sys.opened_segments.is_empty());

        let uid = vec![0xDE, 0xAD, 0xBE, 0xEF];
        let seg = MatroskaSegment {
            segment_uid: Some(uid.clone()),
            ..Default::default()
        };
        let s1 = MatroskaStream {
            ebml_header: Some(EbmlHeaderInfo {
                doc_type: "webm".into(),
                doc_read_version: 5,
            }),
            segments: vec![seg.clone()],
            used: false,
        };
        let s2 = MatroskaStream {
            ebml_header: Some(EbmlHeaderInfo {
                doc_type: "webm".into(),
                doc_read_version: 5,
            }),
            segments: vec![seg],
            used: false,
        };
        assert!(sys.analyse_all_segments_found(s1));
        assert!(!sys.analyse_all_segments_found(s2));
        assert_eq!(sys.opened_segments.len(), 1);
    }
}
