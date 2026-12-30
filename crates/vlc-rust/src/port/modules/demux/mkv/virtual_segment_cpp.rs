// SPDX-License-Identifier: LGPL-2.1-or-later
//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/virtual_segment.cpp`
//! (and its paired class declarations in `modules/demux/mkv/virtual_segment.hpp`).
//!
//! Original upstream file: `modules/demux/mkv/virtual_segment.cpp`
//! Copyright © 2003-2011 VideoLAN and VLC authors
//! Authors: Laurent Aimar, Steve Lhomme, Denis Charmet
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (also distributable under GPL-2.0-or-later within VLC/MediaStrike).

use std::collections::{BTreeMap, HashMap};

use crate::prelude::*;

/// Input update flag: title changed (`INPUT_UPDATE_TITLE`).
pub const INPUT_UPDATE_TITLE: u32 = 0x0010;
/// Input update flag: seekpoint changed (`INPUT_UPDATE_SEEKPOINT`).
pub const INPUT_UPDATE_SEEKPOINT: u32 = 0x0020;

/// Track priority bit forced by previous segment language selection (`0x10`).
pub const TRACK_PRIORITY_FORCED_FLAG: i32 = 0x10;

/// Maximum number of prev/next hard-linked segments traversed per direction.
pub const MAX_LINKED_SEGMENTS: usize = 10;

/// Unique chapter identifier (`mkv::chapter_uid`).
pub type ChapterUid = u64;

/// Track identifier (`mkv_track_t::track_id_t`).
pub type TrackId = u32;

/// Elementary stream handle identifier (`es_out_id_t *`).
pub type EsOutId = u64;

/// Index identifying a [`MatroskaSegment`] in an opened segment slice.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct SegmentId(pub usize);

/// Path of child indices locating a [`VirtualChapter`] inside a [`VirtualEdition`].
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct ChapterPath(pub Vec<usize>);

/// Chapter codec identifier (`mkv::chapter_codec_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum ChapterCodecId {
    MatroskaChapterCodecNative = 0,
    MatroskaChapterCodecDvd = 1,
}

/// Chapter codec command entry (`chapter_codec_cmds_c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterCodecCmds {
    pub codec_id: ChapterCodecId,
    pub private_data: Vec<u8>,
    pub enter_result: bool,
    pub leave_result: bool,
}

impl ChapterCodecCmds {
    pub fn new(codec_id: ChapterCodecId) -> Self {
        Self {
            codec_id,
            private_data: Vec::new(),
            enter_result: false,
            leave_result: false,
        }
    }
}

/// Predicate matching a [`ChapterCodecCmds`] entry (`chapter_cmd_match`).
pub type ChapterCmdMatch<'a> = &'a dyn Fn(&ChapterCodecCmds) -> bool;

/// Matroska chapter atom (`chapter_item_c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterItem {
    pub i_start_time: VlcTick,
    pub i_end_time: Option<VlcTick>,
    pub sub_chapters: Vec<ChapterItem>,
    pub p_segment_uid: Option<Vec<u8>>,
    pub p_segment_edition_uid: Option<Vec<u8>>,
    pub i_uid: ChapterUid,
    pub b_display_seekpoint: bool,
    pub b_user_display: bool,
    pub str_name: String,
    pub codec_name: String,
    pub b_is_leaving: bool,
    pub codecs: Vec<ChapterCodecCmds>,
}

impl Default for ChapterItem {
    fn default() -> Self {
        Self {
            i_start_time: 0,
            i_end_time: None,
            sub_chapters: Vec::new(),
            p_segment_uid: None,
            p_segment_edition_uid: None,
            i_uid: 0,
            b_display_seekpoint: true,
            b_user_display: true,
            str_name: String::new(),
            codec_name: String::new(),
            b_is_leaving: false,
            codecs: Vec::new(),
        }
    }
}

impl ChapterItem {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the codec-derived chapter display name (`GetCodecName`).
    pub fn get_codec_name(&self) -> &str {
        &self.codec_name
    }

    /// Checks whether this chapter or any descendant matches `codec_id` and `match_fn`.
    pub fn browse_codec_private(
        &self,
        codec_id: ChapterCodecId,
        match_fn: ChapterCmdMatch<'_>,
    ) -> bool {
        for cmd in &self.codecs {
            if cmd.codec_id == codec_id && match_fn(cmd) {
                return true;
            }
        }
        for sub in &self.sub_chapters {
            if sub.browse_codec_private(codec_id, match_fn) {
                return true;
            }
        }
        false
    }

    /// Executes enter commands on this chapter (and optionally sub-chapters).
    pub fn enter(&mut self, b_do_subchapters: bool) -> bool {
        let mut handled = false;
        for cmd in &self.codecs {
            if cmd.enter_result {
                handled = true;
            }
        }
        if b_do_subchapters {
            for sub in &mut self.sub_chapters {
                if sub.enter(true) {
                    handled = true;
                }
            }
        }
        handled
    }

    /// Executes leave commands on this chapter (and optionally sub-chapters).
    pub fn leave(&mut self, b_do_subchapters: bool) -> bool {
        let mut handled = false;
        for cmd in &self.codecs {
            if cmd.leave_result {
                handled = true;
            }
        }
        if b_do_subchapters {
            for sub in &mut self.sub_chapters {
                if sub.leave(true) {
                    handled = true;
                }
            }
        }
        handled
    }

    /// Handles leaving `leaving_chapter` and entering `self`.
    pub fn enter_and_leave(
        &mut self,
        leaving_chapter: Option<&mut ChapterItem>,
        b_enter: bool,
    ) -> bool {
        let mut handled = false;
        if let Some(leaving) = leaving_chapter {
            if leaving.leave(true) {
                handled = true;
            }
        }
        if b_enter && self.enter(true) {
            handled = true;
        }
        handled
    }
}

/// Matroska edition (`chapter_edition_c`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChapterEdition {
    pub item: ChapterItem,
    pub b_ordered: bool,
    pub b_default: bool,
    pub b_hidden: bool,
}

impl ChapterEdition {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the edition's main display name (`GetMainName`).
    pub fn get_main_name(&self) -> String {
        if !self.item.str_name.is_empty() {
            return self.item.str_name.clone();
        }
        self.item.get_codec_name().to_string()
    }
}

/// Chapter translation metadata (`chapter_translation_c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterTranslation {
    pub translated_id: Option<Vec<u8>>,
    pub codec_id: u32,
    pub editions: Vec<u64>,
}

impl Default for ChapterTranslation {
    fn default() -> Self {
        Self {
            translated_id: None,
            codec_id: u32::MAX,
            editions: Vec::new(),
        }
    }
}

impl ChapterTranslation {
    pub fn is_valid(&self) -> bool {
        self.translated_id.is_some() && self.codec_id != u32::MAX
    }
}

/// Audio stream parameters (`audio_format_t` subset compared in `KeepTrackSelection`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioFormat {
    pub i_format: VlcFourcc,
    pub i_rate: u32,
    pub i_physical_channels: u16,
    pub i_chan_mode: u16,
    pub i_bytes_per_frame: u32,
    pub i_frame_length: u32,
    pub i_bitspersample: u32,
    pub i_channels: u8,
}

/// Video stream parameters (`video_format_t` subset compared in `KeepTrackSelection`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub i_frame_rate: u32,
    pub i_frame_rate_base: u32,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub i_cat: EsCategory,
    pub i_codec: VlcFourcc,
    pub i_priority: i32,
    pub i_bitrate: u32,
    pub extra: Vec<u8>,
    pub psz_language: Option<String>,
    pub audio: AudioFormat,
    pub video: VideoFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            i_cat: EsCategory::Unknown,
            i_codec: VlcFourcc(0),
            i_priority: 0,
            i_bitrate: 0,
            extra: Vec::new(),
            psz_language: None,
            audio: AudioFormat::default(),
            video: VideoFormat::default(),
        }
    }
}

/// Matroska elementary track (`mkv_track_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct MkvTrack {
    pub b_default: bool,
    pub b_enabled: bool,
    pub b_forced: bool,
    pub i_number: TrackId,
    pub fmt: EsFormat,
    pub p_es: Option<EsOutId>,
}

impl MkvTrack {
    pub fn new(i_number: TrackId, cat: EsCategory) -> Self {
        let mut fmt = EsFormat::default();
        fmt.i_cat = cat;
        Self {
            b_default: false,
            b_enabled: true,
            b_forced: false,
            i_number,
            fmt,
            p_es: None,
        }
    }
}

/// Published chapter seekpoint (`seekpoint_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seekpoint {
    pub i_time_offset: VlcTick,
    pub psz_name: Option<String>,
}

/// Input title holding published seekpoints (`input_title_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputTitle {
    pub name: String,
    pub seekpoints: Vec<Seekpoint>,
}

/// Elementary stream output sink (`es_out_t` controls used by `virtual_segment.cpp`).
#[derive(Debug, Default, Clone)]
pub struct EsOut {
    pub es_states: HashMap<EsOutId, bool>,
    pub reset_pcr_count: usize,
}

impl EsOut {
    pub fn set_es_state(&mut self, id: EsOutId, active: bool) {
        self.es_states.insert(id, active);
    }

    pub fn get_es_state(&self, id: EsOutId) -> bool {
        self.es_states.get(&id).copied().unwrap_or(false)
    }

    pub fn control_reset_pcr(&mut self) {
        self.reset_pcr_count += 1;
    }
}

/// Recorded seek call on a [`MatroskaSegment`].
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct SegmentSeekRecord {
    pub i_mk_date: VlcTick,
    pub i_mk_time_offset: VlcTick,
    pub b_precise: bool,
}

/// Matroska segment (`matroska_segment_c`).
#[derive(Debug, Clone)]
pub struct MatroskaSegment {
    pub i_duration: VlcTick,
    pub i_mk_start_time: VlcTick,
    pub tracks: BTreeMap<TrackId, MkvTrack>,
    pub p_segment_uid: Option<Vec<u8>>,
    pub p_prev_segment_uid: Option<Vec<u8>>,
    pub p_next_segment_uid: Option<Vec<u8>>,
    pub stored_editions: Vec<ChapterEdition>,
    pub i_default_edition: usize,
    pub translations: Vec<ChapterTranslation>,
    pub b_preloaded: bool,
    pub es_created: bool,
    pub seek_result: bool,
    pub last_seek: Option<SegmentSeekRecord>,
    pub warnings: Vec<String>,
}

impl Default for MatroskaSegment {
    fn default() -> Self {
        Self {
            i_duration: 0,
            i_mk_start_time: 0,
            tracks: BTreeMap::new(),
            p_segment_uid: None,
            p_prev_segment_uid: None,
            p_next_segment_uid: None,
            stored_editions: Vec::new(),
            i_default_edition: 0,
            translations: Vec::new(),
            b_preloaded: false,
            es_created: false,
            seek_result: true,
            last_seek: None,
            warnings: Vec::new(),
        }
    }
}

impl MatroskaSegment {
    pub fn new() -> Self {
        Self::default()
    }

    /// Preloads segment metadata (`Preload`).
    pub fn preload(&mut self) -> bool {
        self.b_preloaded = true;
        true
    }

    /// Destroys elementary stream outputs for this segment (`ESDestroy`).
    pub fn es_destroy(&mut self) {
        for track in self.tracks.values_mut() {
            track.p_es = None;
        }
        self.es_created = false;
    }

    /// Seeks within this segment (`Seek`).
    pub fn seek(
        &mut self,
        _demux: &mut Demuxer,
        i_mk_date: VlcTick,
        i_mk_time_offset: VlcTick,
        b_precise: bool,
    ) -> bool {
        self.last_seek = Some(SegmentSeekRecord {
            i_mk_date,
            i_mk_time_offset,
            b_precise,
        });
        self.seek_result
    }
}

/// Demuxer private state (`demux_sys_t`).
#[derive(Debug, Clone)]
pub struct DemuxSys {
    pub i_pts: VlcTick,
    pub i_pcr: VlcTick,
    pub i_start_pts: VlcTick,
    pub i_mk_chapter_time: VlcTick,
    pub i_current_title: usize,
    pub i_current_seekpoint: usize,
    pub i_updates: u32,
    pub prepare_playback_count: usize,
    pub logs: Vec<String>,
}

impl Default for DemuxSys {
    fn default() -> Self {
        Self {
            i_pts: VLC_TICK_INVALID,
            i_pcr: VLC_TICK_INVALID,
            i_start_pts: VLC_TICK_0,
            i_mk_chapter_time: 0,
            i_current_title: 0,
            i_current_seekpoint: 0,
            i_updates: 0,
            prepare_playback_count: 0,
            logs: Vec::new(),
        }
    }
}

/// Demuxer handle (`demux_t` + `demux_sys_t` + `es_out_t`).
#[derive(Debug, Clone, Default)]
pub struct Demuxer {
    pub sys: DemuxSys,
    pub out: EsOut,
}

impl Demuxer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn prepare_playback(&mut self) -> bool {
        self.sys.prepare_playback_count += 1;
        true
    }
}

/// Finds the first opened segment matching `uid` (`getSegmentbyUID`).
pub fn get_segment_by_uid(
    uid: &[u8],
    opened_segments: &[SegmentId],
    segments: &[MatroskaSegment],
) -> Option<SegmentId> {
    for &seg_id in opened_segments {
        if let Some(seg) = segments.get(seg_id.0) {
            if let Some(ref seg_uid) = seg.p_segment_uid {
                if seg_uid.as_slice() == uid {
                    return Some(seg_id);
                }
            }
        }
    }
    None
}

fn format_uid_prefix(uid: &[u8]) -> u32 {
    let mut bytes = [0u8; 4];
    for (dst, &src) in bytes.iter_mut().zip(uid.iter()) {
        *dst = src;
    }
    u32::from_le_bytes(bytes)
}

fn str_eq_ignore_case(a: Option<&str>, b: Option<&str>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => x.eq_ignore_ascii_case(y),
        (None, None) => true,
        _ => false,
    }
}

/// Virtual chapter node mapping a chapter atom onto a playback timeline (`virtual_chapter_c`).
#[derive(Debug, Clone)]
pub struct VirtualChapter {
    pub segment_id: SegmentId,
    pub p_chapter: Option<ChapterItem>,
    pub i_mk_virtual_start_time: VlcTick,
    pub i_mk_virtual_stop_time: VlcTick,
    pub i_seekpoint_num: i32,
    pub sub_vchapters: Vec<VirtualChapter>,
}

impl VirtualChapter {
    pub fn new(
        segment_id: SegmentId,
        p_chapter: Option<ChapterItem>,
        i_mk_virtual_start_time: VlcTick,
        i_mk_virtual_stop_time: VlcTick,
        sub_vchapters: Vec<VirtualChapter>,
    ) -> Self {
        Self {
            segment_id,
            p_chapter,
            i_mk_virtual_start_time,
            i_mk_virtual_stop_time,
            i_seekpoint_num: 0,
            sub_vchapters,
        }
    }

    /// Recursively constructs a [`VirtualChapter`] tree (`CreateVirtualChapter`).
    pub fn create_virtual_chapter(
        p_chap: Option<&ChapterItem>,
        main_segment_id: SegmentId,
        opened_segments: &[SegmentId],
        segments: &mut [MatroskaSegment],
        usertime_offset: &mut VlcTick,
        b_ordered: bool,
        logs: &mut Vec<String>,
    ) -> Option<Self> {
        let Some(chap) = p_chap else {
            // Dummy chapter uses the whole segment.
            let duration = segments.get(main_segment_id.0)?.i_duration;
            return Some(Self::new(main_segment_id, None, 0, duration, Vec::new()));
        };

        if b_ordered && chap.i_end_time.is_none() {
            logs.push(format!(
                "Missing end time in ordered chapter - ignoring chapter {}",
                chap.str_name
            ));
            return None;
        }

        let mut segment_id = main_segment_id;
        if let Some(ref seg_uid) = chap.p_segment_uid {
            let found = get_segment_by_uid(seg_uid, opened_segments, segments);
            if found.is_none() || !b_ordered {
                logs.push(format!(
                    "Couldn't find segment 0x{:x} or not ordered... - ignoring chapter {}",
                    format_uid_prefix(seg_uid),
                    chap.str_name
                ));
                return None;
            }
            segment_id = found?;
        }

        segments.get_mut(segment_id.0)?.preload();

        let start = if b_ordered {
            *usertime_offset
        } else {
            chap.i_start_time
        };
        let mut tmp = *usertime_offset;

        let mut sub_chapters = Vec::with_capacity(chap.sub_chapters.len());
        for sub in &chap.sub_chapters {
            if let Some(vsubchap) = Self::create_virtual_chapter(
                Some(sub),
                segment_id,
                opened_segments,
                segments,
                &mut tmp,
                b_ordered,
                logs,
            ) {
                sub_chapters.push(vsubchap);
            }
        }

        let stop = if b_ordered {
            match chap.i_end_time {
                None => tmp,
                Some(end_t) if (end_t - chap.i_start_time) < (tmp - *usertime_offset) => tmp,
                Some(end_t) => end_t - chap.i_start_time + *usertime_offset,
            }
        } else {
            chap.i_end_time.unwrap_or(-1)
        };

        if let Some(end_t) = chap.i_end_time {
            if end_t >= chap.i_start_time {
                *usertime_offset += end_t - chap.i_start_time;
            } else {
                *usertime_offset = tmp;
            }
        } else {
            *usertime_offset = tmp;
        }

        logs.push(format!(
            "Virtual chapter {} from {} to {}",
            chap.str_name, start, stop
        ));

        Some(Self::new(
            segment_id,
            Some(chap.clone()),
            start,
            stop,
            sub_chapters,
        ))
    }

    /// Timecode comparison predicate (`CompareTimecode`).
    pub fn compare_timecode(item_a: &Self, item_b: &Self) -> bool {
        item_a.i_mk_virtual_start_time < item_b.i_mk_virtual_start_time
    }

    /// Returns `true` if `time` falls within `[i_mk_virtual_start_time, i_mk_virtual_stop_time)`.
    pub fn contains_timestamp(&self, time: VlcTick) -> bool {
        time >= self.i_mk_virtual_start_time && time < self.i_mk_virtual_stop_time
    }

    /// Recursively finds the deepest sub-chapter containing `time` (`getSubChapterbyTimecode`).
    pub fn get_sub_chapter_by_timecode(&self, time: VlcTick) -> &Self {
        for sub in &self.sub_vchapters {
            if sub.contains_timestamp(time) {
                return sub.get_sub_chapter_by_timecode(time);
            }
        }
        self
    }

    fn collect_sub_chapter_path_by_timecode(&self, time: VlcTick, path: &mut Vec<usize>) {
        for (idx, sub) in self.sub_vchapters.iter().enumerate() {
            if sub.contains_timestamp(time) {
                path.push(idx);
                sub.collect_sub_chapter_path_by_timecode(time, path);
                return;
            }
        }
    }

    /// Finds a chapter in this subtree matching `uid` (`FindChapter`).
    pub fn find_chapter(&self, find_uid: ChapterUid) -> Option<&Self> {
        if let Some(ref chap) = self.p_chapter {
            if chap.i_uid == find_uid {
                return Some(self);
            }
        }
        for sub in &self.sub_vchapters {
            if let Some(res) = sub.find_chapter(find_uid) {
                return Some(res);
            }
        }
        None
    }

    fn find_chapter_path(&self, find_uid: ChapterUid, path: &mut Vec<usize>) -> bool {
        if let Some(ref chap) = self.p_chapter {
            if chap.i_uid == find_uid {
                return true;
            }
        }
        for (idx, sub) in self.sub_vchapters.iter().enumerate() {
            path.push(idx);
            if sub.find_chapter_path(find_uid, path) {
                return true;
            }
            path.pop();
        }
        false
    }

    /// Searches this chapter and its sub-chapters for a matching codec private command.
    pub fn browse_codec_private(
        &self,
        codec_id: ChapterCodecId,
        match_fn: ChapterCmdMatch<'_>,
    ) -> Option<&Self> {
        let chap = self.p_chapter.as_ref()?;
        if chap.browse_codec_private(codec_id, match_fn) {
            return Some(self);
        }
        for sub in &self.sub_vchapters {
            if let Some(res) = sub.browse_codec_private(codec_id, match_fn) {
                return Some(res);
            }
        }
        None
    }

    fn browse_codec_private_path(
        &self,
        codec_id: ChapterCodecId,
        match_fn: ChapterCmdMatch<'_>,
        path: &mut Vec<usize>,
    ) -> bool {
        let Some(ref chap) = self.p_chapter else {
            return false;
        };
        if chap.browse_codec_private(codec_id, match_fn) {
            return true;
        }
        for (idx, sub) in self.sub_vchapters.iter().enumerate() {
            path.push(idx);
            if sub.browse_codec_private_path(codec_id, match_fn, path) {
                return true;
            }
            path.pop();
        }
        false
    }

    /// Publishes this chapter and its sub-chapters as seekpoints on `title` (`PublishChapters`).
    pub fn publish_chapters(
        &mut self,
        title: &mut InputTitle,
        i_user_chapters: &mut i32,
        i_level: i32,
        allow_no_name: bool,
    ) -> i32 {
        if let Some(ref chap) = self.p_chapter {
            if chap.b_display_seekpoint {
                let mut chap_name = if chap.b_user_display {
                    chap.str_name.clone()
                } else {
                    String::new()
                };
                if chap_name.is_empty() {
                    chap_name = chap.get_codec_name().to_string();
                }

                if allow_no_name || !chap_name.is_empty() {
                    let sk = Seekpoint {
                        i_time_offset: self.i_mk_virtual_start_time,
                        psz_name: if chap_name.is_empty() {
                            None
                        } else {
                            Some(chap_name)
                        },
                    };
                    title.seekpoints.push(sk);
                    *i_user_chapters += 1;
                }
            }
        }
        self.i_seekpoint_num = *i_user_chapters;

        for sub in &mut self.sub_vchapters {
            sub.publish_chapters(title, i_user_chapters, i_level + 1, true);
        }

        *i_user_chapters
    }

    /// Enters this virtual chapter (`Enter`).
    pub fn enter(&mut self, b_do_subs: bool) -> bool {
        match self.p_chapter.as_mut() {
            Some(chap) => chap.enter(b_do_subs),
            None => false,
        }
    }

    /// Leaves this virtual chapter (`Leave(bool)`).
    pub fn leave(&mut self, b_do_subs: bool) -> bool {
        match self.p_chapter.as_mut() {
            Some(chap) => chap.leave(b_do_subs),
            None => false,
        }
    }

    /// Leaves this virtual chapter including sub-chapters (`Leave()`).
    pub fn leave_all(&mut self) -> bool {
        match self.p_chapter.as_mut() {
            Some(chap) => chap.leave(true),
            None => false,
        }
    }

    /// Handles transitioning from `leaving_vchapter` into `self` (`EnterAndLeave`).
    pub fn enter_and_leave(
        &mut self,
        leaving_vchapter: Option<&mut VirtualChapter>,
        b_enter: bool,
    ) -> bool {
        let Some(ref mut chap) = self.p_chapter else {
            return false;
        };
        let leaving_chap = leaving_vchapter.and_then(|v| v.p_chapter.as_mut());
        chap.enter_and_leave(leaving_chap, b_enter)
    }

    /// Formats debug lines corresponding to `virtual_chapter_c::print()`.
    pub fn format_debug(&self, out: &mut Vec<String>) {
        out.push(format!(
            "*** chapter {} - {} ({})",
            self.i_mk_virtual_start_time,
            self.i_mk_virtual_stop_time,
            self.sub_vchapters.len()
        ));
        for sub in &self.sub_vchapters {
            sub.format_debug(out);
        }
    }
}

/// Virtual edition assembling chapters and linked segments (`virtual_edition_c`).
#[derive(Debug, Clone)]
pub struct VirtualEdition {
    pub vchapters: Vec<VirtualChapter>,
    pub b_ordered: bool,
    pub i_duration: VlcTick,
    pub p_edition: Option<ChapterEdition>,
}

impl VirtualEdition {
    /// Builds a virtual edition from `p_edit` and `main_segment_id` (`virtual_edition_c::virtual_edition_c`).
    pub fn new(
        p_edit: Option<ChapterEdition>,
        main_segment_id: SegmentId,
        opened_segments: &[SegmentId],
        segments: &mut [MatroskaSegment],
        logs: &mut Vec<String>,
    ) -> Self {
        let mut b_fake_ordered = false;
        let mut b_ordered = false;
        let mut usertime_offset: VlcTick = 0;
        let mut vchapters = Vec::new();
        let mut i_duration: VlcTick = 0;

        if let Some(ref edition) = p_edit {
            if edition.b_ordered {
                b_ordered = true;
                for sub in &edition.item.sub_chapters {
                    if let Some(vchap) = VirtualChapter::create_virtual_chapter(
                        Some(sub),
                        main_segment_id,
                        opened_segments,
                        segments,
                        &mut usertime_offset,
                        b_ordered,
                        logs,
                    ) {
                        vchapters.push(vchap);
                    }
                }
                i_duration = vchapters
                    .last()
                    .map(|c| c.i_mk_virtual_stop_time)
                    .unwrap_or(0);
            }
        }

        if !b_ordered {
            let mut cur_id = main_segment_id;

            // Check for prev linked segments (capped at MAX_LINKED_SEGMENTS).
            for _ in 0..MAX_LINKED_SEGMENTS {
                let prev_uid = segments
                    .get(cur_id.0)
                    .and_then(|s| s.p_prev_segment_uid.clone());
                let Some(uid) = prev_uid else {
                    break;
                };
                let Some(prev_id) = get_segment_by_uid(&uid, opened_segments, segments) else {
                    break;
                };

                let mut tmp: VlcTick = 0;
                logs.push(format!(
                    "Prev segment 0x{:x} found",
                    format_uid_prefix(&uid)
                ));
                segments[prev_id.0].preload();

                let chap_opt = segments[prev_id.0]
                    .stored_editions
                    .first()
                    .map(|ed| ed.item.clone());
                if let Some(vchap) = VirtualChapter::create_virtual_chapter(
                    chap_opt.as_ref(),
                    prev_id,
                    opened_segments,
                    segments,
                    &mut tmp,
                    b_ordered,
                    logs,
                ) {
                    vchapters.insert(0, vchap);
                }

                cur_id = prev_id;
                b_fake_ordered = true;
            }

            let mut tmp: VlcTick = 0;
            let main_chap = p_edit.as_ref().map(|ed| ed.item.clone());
            if let Some(vchap) = VirtualChapter::create_virtual_chapter(
                main_chap.as_ref(),
                main_segment_id,
                opened_segments,
                segments,
                &mut tmp,
                b_ordered,
                logs,
            ) {
                vchapters.push(vchap);
            }

            // Append next linked segments starting from `main_segment_id`.
            cur_id = main_segment_id;
            for _ in 0..MAX_LINKED_SEGMENTS {
                let next_uid = segments
                    .get(cur_id.0)
                    .and_then(|s| s.p_next_segment_uid.clone());
                let Some(uid) = next_uid else {
                    break;
                };
                let Some(next_id) = get_segment_by_uid(&uid, opened_segments, segments) else {
                    break;
                };

                let mut tmp: VlcTick = 0;
                logs.push(format!(
                    "Next segment 0x{:x} found",
                    format_uid_prefix(&uid)
                ));
                segments[next_id.0].preload();

                let chap_opt = segments[next_id.0]
                    .stored_editions
                    .first()
                    .map(|ed| ed.item.clone());
                if let Some(vchap) = VirtualChapter::create_virtual_chapter(
                    chap_opt.as_ref(),
                    next_id,
                    opened_segments,
                    segments,
                    &mut tmp,
                    b_ordered,
                    logs,
                ) {
                    vchapters.push(vchap);
                }

                cur_id = next_id;
                b_fake_ordered = true;
            }
        }

        let mut edition = Self {
            vchapters,
            b_ordered,
            i_duration,
            p_edition: p_edit,
        };

        if !edition.b_ordered {
            edition.retime_chapters(segments);
            if b_fake_ordered {
                edition.b_ordered = true;
            }
        }

        edition
    }

    fn retime_sub_chapters(vchap: &mut VirtualChapter) {
        let mut i_mk_stop_time = vchap.i_mk_virtual_stop_time;
        for vsubchap in vchap.sub_vchapters.iter_mut().rev() {
            vsubchap.i_mk_virtual_stop_time = i_mk_stop_time;
            i_mk_stop_time = vsubchap.i_mk_virtual_start_time;
            Self::retime_sub_chapters(vsubchap);
        }
    }

    /// Computes contiguous timestamps across unordered chapters (`retimeChapters`).
    pub fn retime_chapters(&mut self, segments: &[MatroskaSegment]) {
        if self.b_ordered {
            return;
        }

        self.i_duration = 0;
        for vchap in &mut self.vchapters {
            vchap.i_mk_virtual_start_time = self.i_duration;
            let seg_dur = segments.get(vchap.segment_id.0).map(|s| s.i_duration).unwrap_or(0);
            self.i_duration += seg_dur;
            vchap.i_mk_virtual_stop_time = self.i_duration;
            Self::retime_sub_chapters(vchap);
        }
    }

    /// Resolves the active chapter reference at timestamp `time` (`getChapterbyTimecode`).
    pub fn get_chapter_by_timecode(&self, time: VlcTick) -> Option<&VirtualChapter> {
        for vchap in &self.vchapters {
            if vchap.contains_timestamp(time) {
                return Some(vchap.get_sub_chapter_by_timecode(time));
            }
        }

        if let Some(last_chapter) = self.vchapters.last() {
            if last_chapter.i_mk_virtual_start_time <= time
                && last_chapter.i_mk_virtual_stop_time < 0
            {
                return Some(last_chapter);
            }
        }

        None
    }

    /// Resolves the [`ChapterPath`] at timestamp `time`.
    pub fn get_chapter_path_by_timecode(&self, time: VlcTick) -> Option<ChapterPath> {
        for (idx, vchap) in self.vchapters.iter().enumerate() {
            if vchap.contains_timestamp(time) {
                let mut path = vec![idx];
                vchap.collect_sub_chapter_path_by_timecode(time, &mut path);
                return Some(ChapterPath(path));
            }
        }

        if let Some(last_chapter) = self.vchapters.last() {
            if last_chapter.i_mk_virtual_start_time <= time
                && last_chapter.i_mk_virtual_stop_time < 0
            {
                return Some(ChapterPath(vec![self.vchapters.len() - 1]));
            }
        }

        None
    }

    /// Returns a reference to the chapter located at `path`.
    pub fn get_chapter(&self, path: &ChapterPath) -> Option<&VirtualChapter> {
        let (&first, rest) = path.0.split_first()?;
        let mut cur = self.vchapters.get(first)?;
        for &idx in rest {
            cur = cur.sub_vchapters.get(idx)?;
        }
        Some(cur)
    }

    /// Returns a mutable reference to the chapter located at `path`.
    pub fn get_chapter_mut(&mut self, path: &ChapterPath) -> Option<&mut VirtualChapter> {
        let (&first, rest) = path.0.split_first()?;
        let mut cur = self.vchapters.get_mut(first)?;
        for &idx in rest {
            cur = cur.sub_vchapters.get_mut(idx)?;
        }
        Some(cur)
    }

    /// Returns the edition's main display name (`GetMainName`).
    pub fn get_main_name(&self) -> String {
        match &self.p_edition {
            Some(ed) => ed.get_main_name(),
            None => String::new(),
        }
    }

    /// Publishes edition and chapter seekpoints onto `title` (`PublishChapters`).
    pub fn publish_chapters(
        &mut self,
        title: &mut InputTitle,
        i_user_chapters: &mut i32,
        mut i_level: i32,
    ) -> i32 {
        if let Some(first) = self.vchapters.first() {
            if first.i_mk_virtual_start_time != 0 {
                if let Some(ref edition) = self.p_edition {
                    if !edition.b_hidden {
                        let sk = Seekpoint {
                            i_time_offset: 0,
                            psz_name: Some(edition.item.str_name.clone()),
                        };
                        title.seekpoints.push(sk);
                        i_level += 1;
                        *i_user_chapters += 1;
                    }
                }
            }
        }

        for vchap in &mut self.vchapters {
            vchap.publish_chapters(title, i_user_chapters, i_level, false);
        }

        *i_user_chapters
    }

    /// Searches all chapters in this edition for matching codec private commands.
    pub fn browse_codec_private(
        &self,
        codec_id: ChapterCodecId,
        match_fn: ChapterCmdMatch<'_>,
    ) -> Option<&VirtualChapter> {
        self.p_edition.as_ref()?;
        for vchap in &self.vchapters {
            if let Some(res) = vchap.browse_codec_private(codec_id, match_fn) {
                return Some(res);
            }
        }
        None
    }

    /// Path-returning variant of [`Self::browse_codec_private`].
    pub fn browse_codec_private_path(
        &self,
        codec_id: ChapterCodecId,
        match_fn: ChapterCmdMatch<'_>,
    ) -> Option<ChapterPath> {
        self.p_edition.as_ref()?;
        for (idx, vchap) in self.vchapters.iter().enumerate() {
            let mut path = vec![idx];
            if vchap.browse_codec_private_path(codec_id, match_fn, &mut path) {
                return Some(ChapterPath(path));
            }
        }
        None
    }
}

/// Virtual segment holding hard-linked segments in playback order (`virtual_segment_c`).
#[derive(Debug, Clone)]
pub struct VirtualSegment {
    pub veditions: Vec<VirtualEdition>,
    pub i_current_edition: usize,
    pub b_current_vchapter_entered: bool,
    pub i_sys_title: i32,
    p_current_vchapter: Option<ChapterPath>,
}

impl VirtualSegment {
    /// Creates a [`VirtualSegment`] for `main_segment_id` and `opened_segments` (`virtual_segment_c::virtual_segment_c`).
    pub fn new(
        main_segment_id: SegmentId,
        opened_segments: &[SegmentId],
        segments: &mut [MatroskaSegment],
    ) -> Self {
        let mut logs = Vec::new();
        let mut i_current_edition = segments
            .get(main_segment_id.0)
            .map(|s| s.i_default_edition)
            .unwrap_or(0);
        let stored_editions = segments
            .get(main_segment_id.0)
            .map(|s| s.stored_editions.clone())
            .unwrap_or_default();

        let mut veditions = Vec::new();

        for (i, edition) in stored_editions.iter().enumerate() {
            let vedition = VirtualEdition::new(
                Some(edition.clone()),
                main_segment_id,
                opened_segments,
                segments,
                &mut logs,
            );

            let b_has_translate = vedition.vchapters.iter().any(|vc| {
                segments
                    .get(vc.segment_id.0)
                    .map(|s| !s.translations.is_empty())
                    .unwrap_or(false)
            });

            if vedition.b_ordered && vedition.i_duration == 0 && !b_has_translate {
                if let Some(main_seg) = segments.get_mut(main_segment_id.0) {
                    main_seg.warnings.push(format!(
                        "Edition {} ({}) links to other segments not found and is empty... ignoring it",
                        vedition.get_main_name(),
                        i
                    ));
                    if i_current_edition == i {
                        main_seg
                            .warnings
                            .push("Empty edition was the default... defaulting to 0".to_string());
                        i_current_edition = 0;
                    }
                }
            } else {
                veditions.push(vedition);
            }
        }

        if stored_editions.is_empty() {
            let vedition = VirtualEdition::new(
                None,
                main_segment_id,
                opened_segments,
                segments,
                &mut logs,
            );
            veditions.push(vedition);
        }

        for (i, ved) in veditions.iter().enumerate() {
            if let Some(ref ed) = ved.p_edition {
                if ed.b_default {
                    i_current_edition = i;
                    break;
                }
            }
        }

        let p_current_vchapter = veditions
            .get(i_current_edition)
            .and_then(|ed| ed.get_chapter_path_by_timecode(0));

        Self {
            veditions,
            i_current_edition,
            b_current_vchapter_entered: false,
            i_sys_title: 0,
            p_current_vchapter,
        }
    }

    /// Returns the currently selected edition (`CurrentEdition`).
    pub fn current_edition(&self) -> Option<&VirtualEdition> {
        self.veditions.get(self.i_current_edition)
    }

    /// Returns a mutable reference to the currently selected edition.
    pub fn current_edition_mut(&mut self) -> Option<&mut VirtualEdition> {
        self.veditions.get_mut(self.i_current_edition)
    }

    /// Returns the currently active virtual chapter (`CurrentChapter`).
    pub fn current_chapter(&self) -> Option<&VirtualChapter> {
        let path = self.p_current_vchapter.as_ref()?;
        self.current_edition()?.get_chapter(path)
    }

    /// Returns the [`ChapterPath`] of the currently active virtual chapter.
    pub fn current_chapter_path(&self) -> Option<&ChapterPath> {
        self.p_current_vchapter.as_ref()
    }

    /// Returns the segment of the currently active virtual chapter (`CurrentSegment`).
    pub fn current_segment<'a>(
        &self,
        segments: &'a [MatroskaSegment],
    ) -> Option<&'a MatroskaSegment> {
        let chap = self.current_chapter()?;
        segments.get(chap.segment_id.0)
    }

    /// Returns the duration of the current edition (`Duration`).
    pub fn duration(&self) -> VlcTick {
        self.current_edition().map(|e| e.i_duration).unwrap_or(0)
    }

    /// Returns all virtual editions (`Editions`).
    pub fn editions(&self) -> &[VirtualEdition] {
        &self.veditions
    }

    /// Searches the current edition for a matching chapter codec private entry (`BrowseCodecPrivate`).
    pub fn browse_codec_private(
        &self,
        codec_id: ChapterCodecId,
        match_fn: ChapterCmdMatch<'_>,
    ) -> Option<&VirtualChapter> {
        self.current_edition()?
            .browse_codec_private(codec_id, match_fn)
    }

    /// Path-returning variant of [`Self::browse_codec_private`].
    pub fn browse_codec_private_path(
        &self,
        codec_id: ChapterCodecId,
        match_fn: ChapterCmdMatch<'_>,
    ) -> Option<ChapterPath> {
        self.current_edition()?
            .browse_codec_private_path(codec_id, match_fn)
    }

    /// Finds a chapter by UID in the current edition (`FindChapter`).
    pub fn find_chapter(&self, find_uid: ChapterUid) -> Option<&VirtualChapter> {
        let edition = self.current_edition()?;
        for vchap in &edition.vchapters {
            if let Some(found) = vchap.find_chapter(find_uid) {
                return Some(found);
            }
        }
        None
    }

    /// Path-returning variant of [`Self::find_chapter`].
    pub fn find_chapter_path(&self, find_uid: ChapterUid) -> Option<ChapterPath> {
        let edition = self.current_edition()?;
        for (idx, vchap) in edition.vchapters.iter().enumerate() {
            let mut path = vec![idx];
            if vchap.find_chapter_path(find_uid, &mut path) {
                return Some(ChapterPath(path));
            }
        }
        None
    }

    /// Synchronizes current chapter state with `demux.sys.i_pts` (`UpdateCurrentToChapter`).
    pub fn update_current_to_chapter(
        &mut self,
        demux: &mut Demuxer,
        segments: &mut [MatroskaSegment],
    ) -> bool {
        let mut b_has_seeked = false;

        if !self.b_current_vchapter_entered {
            if let Some(cur_path) = self.p_current_vchapter.clone() {
                self.b_current_vchapter_entered = true;
                if let Some(ed) = self.current_edition_mut() {
                    if let Some(vchap) = ed.get_chapter_mut(&cur_path) {
                        if vchap.enter(true) {
                            return true;
                        }
                    }
                }
            }
        }

        let cur_vchapter_path: Option<ChapterPath> = if demux.sys.i_pts != VLC_TICK_INVALID {
            let pts_offset = demux.sys.i_pts - VLC_TICK_0;
            if self
                .current_chapter()
                .map(|c| c.contains_timestamp(pts_offset))
                .unwrap_or(false)
            {
                self.p_current_vchapter.clone()
            } else {
                self.current_edition()
                    .and_then(|ed| ed.get_chapter_path_by_timecode(pts_offset))
            }
        } else {
            None
        };

        if let Some(cur_path) = cur_vchapter_path {
            if self.p_current_vchapter.as_ref() != Some(&cur_path) {
                let (cur_seg_id, cur_vstart, cur_chap_start, cur_seekpoint_num, cur_uid) = {
                    let Some(ed) = self.current_edition() else {
                        return false;
                    };
                    let Some(cur_vchap) = ed.get_chapter(&cur_path) else {
                        return false;
                    };
                    let chap_start = cur_vchap
                        .p_chapter
                        .as_ref()
                        .map(|c| c.i_start_time)
                        .unwrap_or(0);
                    let uid = cur_vchap.p_chapter.as_ref().map(|c| c.i_uid).unwrap_or(0);
                    (
                        cur_vchap.segment_id,
                        cur_vchap.i_mk_virtual_start_time,
                        chap_start,
                        cur_vchap.i_seekpoint_num,
                        uid,
                    )
                };

                demux.sys.logs.push(format!(
                    "New Chapter {} uid={}",
                    demux.sys.i_pts - VLC_TICK_0,
                    cur_uid
                ));

                let is_ordered = self
                    .current_edition()
                    .map(|e| e.b_ordered)
                    .unwrap_or(false);

                if is_ordered {
                    let prev_path = self.p_current_vchapter.clone();
                    if let Some(ed) = self.current_edition_mut() {
                        b_has_seeked = Self::run_enter_and_leave(ed, &cur_path, prev_path.as_ref());
                    }

                    if !b_has_seeked {
                        let need_physical_seek = match self.current_chapter() {
                            None => true,
                            Some(prev_vchap) => {
                                let diff_seg = prev_vchap.segment_id != cur_seg_id;
                                let prev_end =
                                    prev_vchap.p_chapter.as_ref().and_then(|c| c.i_end_time);
                                diff_seg || prev_end != Some(cur_chap_start)
                            }
                        };

                        if need_physical_seek {
                            demux.out.control_reset_pcr();
                            self.seek(demux, segments, cur_vstart, Some(&cur_path), true);
                            return true;
                        }

                        demux.sys.i_start_pts = cur_vstart + VLC_TICK_0;
                        let seg_mk_start = segments
                            .get(cur_seg_id.0)
                            .map(|s| s.i_mk_start_time)
                            .unwrap_or(0);
                        demux.sys.i_mk_chapter_time = cur_vstart - seg_mk_start - cur_chap_start;
                    }
                }

                self.p_current_vchapter = Some(cur_path);
                if cur_seekpoint_num > 0 {
                    demux.sys.i_updates |= INPUT_UPDATE_TITLE | INPUT_UPDATE_SEEKPOINT;
                    demux.sys.i_current_title = self.i_sys_title.max(0) as usize;
                    demux.sys.i_current_seekpoint = (cur_seekpoint_num - 1) as usize;
                }

                return b_has_seeked;
            }
        } else if let Some(prev_path) = self.p_current_vchapter.clone() {
            let outcome = self.current_edition_mut().and_then(|ed| {
                if !ed.b_ordered {
                    return None;
                }
                let left = ed
                    .get_chapter_mut(&prev_path)
                    .map(|c| c.leave_all())
                    .unwrap_or(false);
                let seg_id = if left {
                    None
                } else {
                    ed.get_chapter(&prev_path).map(|c| c.segment_id)
                };
                Some((left, seg_id))
            });
            if let Some((left, seg_id)) = outcome {
                if !left {
                    if let Some(seg_id) = seg_id {
                        if let Some(seg) = segments.get_mut(seg_id.0) {
                            seg.es_destroy();
                        }
                    }
                    self.p_current_vchapter = None;
                    self.b_current_vchapter_entered = false;
                } else {
                    return true;
                }
            }
        }

        false
    }

    fn run_enter_and_leave(
        ed: &mut VirtualEdition,
        cur_path: &ChapterPath,
        prev_path: Option<&ChapterPath>,
    ) -> bool {
        let mut leaving_chap = prev_path
            .and_then(|p| ed.get_chapter(p))
            .and_then(|v| v.p_chapter.clone());
        let entered = if let Some(cur_vchap) = ed.get_chapter_mut(cur_path) {
            if let Some(ref mut chap) = cur_vchap.p_chapter {
                chap.enter_and_leave(leaving_chap.as_mut(), true)
            } else {
                false
            }
        } else {
            false
        };
        if let (Some(p), Some(updated_leaving)) = (prev_path, leaving_chap) {
            if let Some(prev_vchap) = ed.get_chapter_mut(p) {
                prev_vchap.p_chapter = Some(updated_leaving);
            }
        }
        entered
    }

    /// Seeks to `i_mk_date` (or explicitly to `p_vchapter`) (`Seek`).
    pub fn seek(
        &mut self,
        demuxer: &mut Demuxer,
        segments: &mut [MatroskaSegment],
        i_mk_date: VlcTick,
        p_vchapter: Option<&ChapterPath>,
        b_precise: bool,
    ) -> bool {
        let target_path = match p_vchapter {
            Some(p) => Some(p.clone()),
            None => self
                .current_edition()
                .and_then(|ed| ed.get_chapter_path_by_timecode(i_mk_date)),
        };

        let Some(target_path) = target_path else {
            return false;
        };

        let Some(ed) = self.current_edition() else {
            return false;
        };
        let is_ordered = ed.b_ordered;
        let Some(target_vchap) = ed.get_chapter(&target_path) else {
            return false;
        };

        let target_vstart = target_vchap.i_mk_virtual_start_time;
        let target_chap_start = target_vchap
            .p_chapter
            .as_ref()
            .map(|c| c.i_start_time)
            .unwrap_or(0);
        let has_chapter = target_vchap.p_chapter.is_some();
        let seekpoint_num = target_vchap.i_seekpoint_num;
        let target_seg_id = target_vchap.segment_id;
        let target_uid = target_vchap
            .p_chapter
            .as_ref()
            .map(|c| c.i_uid)
            .unwrap_or(0);

        let i_mk_time_offset = target_vstart - target_chap_start;
        if is_ordered {
            let seg_mk_start = segments
                .get(target_seg_id.0)
                .map(|s| s.i_mk_start_time)
                .unwrap_or(0);
            demuxer.sys.i_mk_chapter_time = target_vstart - seg_mk_start - target_chap_start;
        }

        if has_chapter && seekpoint_num > 0 {
            demuxer.sys.i_updates |= INPUT_UPDATE_TITLE | INPUT_UPDATE_SEEKPOINT;
            demuxer.sys.i_current_title = self.i_sys_title.max(0) as usize;
            demuxer.sys.i_current_seekpoint = (seekpoint_num - 1) as usize;
        }

        let prev_seg_id = self.current_chapter().map(|c| c.segment_id);
        if prev_seg_id != Some(target_seg_id) {
            if let Some(old_seg_id) = prev_seg_id {
                Self::keep_track_selection_in_slice(
                    segments,
                    old_seg_id,
                    target_seg_id,
                    &demuxer.out,
                );
                if let Some(old_seg) = segments.get_mut(old_seg_id.0) {
                    old_seg.es_destroy();
                }
            }
            demuxer
                .sys
                .logs
                .push(format!("SWITCH CHAPTER uid={}", target_uid));
            self.p_current_vchapter = Some(target_path);

            demuxer.out.control_reset_pcr();
            demuxer.prepare_playback();
        } else {
            self.p_current_vchapter = Some(target_path);
        }

        match segments.get_mut(target_seg_id.0) {
            Some(seg) => seg.seek(demuxer, i_mk_date, i_mk_time_offset, b_precise),
            None => false,
        }
    }

    fn keep_track_selection_in_slice(
        segments: &mut [MatroskaSegment],
        old_id: SegmentId,
        next_id: SegmentId,
        out: &EsOut,
    ) {
        if old_id == next_id || old_id.0 >= segments.len() || next_id.0 >= segments.len() {
            return;
        }
        if old_id.0 < next_id.0 {
            let (left, right) = segments.split_at_mut(next_id.0);
            Self::keep_track_selection(&mut left[old_id.0], &mut right[0], out);
        } else {
            let (left, right) = segments.split_at_mut(old_id.0);
            Self::keep_track_selection(&mut right[0], &mut left[next_id.0], out);
        }
    }

    /// Reuses compatible elementary streams and preserves selected audio/subtitle languages
    /// across segment switches (`KeepTrackSelection`).
    pub fn keep_track_selection(
        old: &mut MatroskaSegment,
        next: &mut MatroskaSegment,
        out: &EsOut,
    ) {
        let mut sub_lang: Option<String> = None;
        let mut aud_lang: Option<String> = None;

        for track in old.tracks.values() {
            if let Some(es_id) = track.p_es {
                if out.get_es_state(es_id) {
                    if track.fmt.i_cat == EsCategory::Audio {
                        aud_lang = track.fmt.psz_language.clone();
                    } else if track.fmt.i_cat == EsCategory::Spu {
                        sub_lang = track.fmt.psz_language.clone();
                    }
                }
            }
        }

        for new_track in next.tracks.values_mut() {
            if new_track.fmt.i_cat == EsCategory::Audio || new_track.fmt.i_cat == EsCategory::Video
            {
                for old_track in old.tracks.values_mut() {
                    if old_track.p_es.is_none() {
                        continue;
                    }

                    let same_cat_format = match new_track.fmt.i_cat {
                        EsCategory::Audio => new_track.fmt.audio == old_track.fmt.audio,
                        EsCategory::Video => new_track.fmt.video == old_track.fmt.video,
                        _ => false,
                    };

                    if new_track.fmt.i_cat == old_track.fmt.i_cat
                        && new_track.fmt.i_codec == old_track.fmt.i_codec
                        && new_track.fmt.i_priority == old_track.fmt.i_priority
                        && new_track.fmt.i_bitrate == old_track.fmt.i_bitrate
                        && new_track.fmt.extra == old_track.fmt.extra
                        && str_eq_ignore_case(
                            new_track.fmt.psz_language.as_deref(),
                            old_track.fmt.psz_language.as_deref(),
                        )
                        && same_cat_format
                    {
                        old.warnings.push(format!(
                            "Reusing decoder of old track {} for track {}",
                            old_track.i_number, new_track.i_number
                        ));
                        new_track.p_es = old_track.p_es.take();
                        break;
                    }
                }
            }

            new_track.fmt.i_priority &= !TRACK_PRIORITY_FORCED_FLAG;
            let force_sub = new_track.fmt.i_cat == EsCategory::Spu
                && sub_lang.is_some()
                && str_eq_ignore_case(
                    sub_lang.as_deref(),
                    new_track.fmt.psz_language.as_deref(),
                );
            let force_aud = new_track.fmt.i_cat == EsCategory::Audio
                && aud_lang.is_some()
                && str_eq_ignore_case(
                    aud_lang.as_deref(),
                    new_track.fmt.psz_language.as_deref(),
                );

            if force_sub || force_aud {
                old.warnings.push(format!(
                    "Since previous segment used lang {:?} forcing track {}",
                    new_track.fmt.psz_language, new_track.i_number
                ));
                new_track.fmt.i_priority |= TRACK_PRIORITY_FORCED_FLAG;
                new_track.b_forced = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linked_unordered_segments_retime_correctly() {
        let mut prev_seg = MatroskaSegment::new();
        prev_seg.p_segment_uid = Some(vec![1, 2, 3, 4]);
        prev_seg.p_next_segment_uid = Some(vec![5, 6, 7, 8]);
        prev_seg.i_duration = vlc_tick_from_sec(10);

        let mut main_seg = MatroskaSegment::new();
        main_seg.p_segment_uid = Some(vec![5, 6, 7, 8]);
        main_seg.p_prev_segment_uid = Some(vec![1, 2, 3, 4]);
        main_seg.p_next_segment_uid = Some(vec![9, 10, 11, 12]);
        main_seg.i_duration = vlc_tick_from_sec(20);

        let mut next_seg = MatroskaSegment::new();
        next_seg.p_segment_uid = Some(vec![9, 10, 11, 12]);
        next_seg.i_duration = vlc_tick_from_sec(15);

        let mut segments = vec![main_seg, prev_seg, next_seg];
        let opened = [SegmentId(0), SegmentId(1), SegmentId(2)];

        let vseg = VirtualSegment::new(SegmentId(0), &opened, &mut segments);
        let ed = vseg.current_edition().expect("dummy edition created");

        assert!(ed.b_ordered);
        assert_eq!(ed.vchapters.len(), 3);
        assert_eq!(ed.vchapters[0].segment_id, SegmentId(1));
        assert_eq!(ed.vchapters[0].i_mk_virtual_start_time, 0);
        assert_eq!(ed.vchapters[0].i_mk_virtual_stop_time, vlc_tick_from_sec(10));
        assert_eq!(ed.vchapters[1].segment_id, SegmentId(0));
        assert_eq!(ed.vchapters[1].i_mk_virtual_start_time, vlc_tick_from_sec(10));
        assert_eq!(ed.vchapters[1].i_mk_virtual_stop_time, vlc_tick_from_sec(30));
        assert_eq!(ed.vchapters[2].segment_id, SegmentId(2));
        assert_eq!(ed.vchapters[2].i_mk_virtual_start_time, vlc_tick_from_sec(30));
        assert_eq!(ed.vchapters[2].i_mk_virtual_stop_time, vlc_tick_from_sec(45));
        assert_eq!(vseg.duration(), vlc_tick_from_sec(45));
        assert!(segments[1].b_preloaded);
        assert!(segments[2].b_preloaded);
    }

    #[test]
    fn ordered_edition_missing_end_time_or_segment_and_lookup() {
        let mut sub_chap = ChapterItem::new();
        sub_chap.i_uid = 42;
        sub_chap.str_name = "Sub".to_string();
        sub_chap.i_start_time = vlc_tick_from_sec(2);
        sub_chap.i_end_time = Some(vlc_tick_from_sec(5));

        let mut valid_chap = ChapterItem::new();
        valid_chap.i_uid = 10;
        valid_chap.str_name = "Valid".to_string();
        valid_chap.i_start_time = vlc_tick_from_sec(1);
        valid_chap.i_end_time = Some(vlc_tick_from_sec(11));
        valid_chap.sub_chapters.push(sub_chap);

        let mut missing_end_chap = ChapterItem::new();
        missing_end_chap.i_uid = 99;
        missing_end_chap.str_name = "BrokenOrdered".to_string();

        let mut ed = ChapterEdition::new();
        ed.b_ordered = true;
        ed.b_default = true;
        ed.item.str_name = "MainEdition".to_string();
        ed.item.sub_chapters = vec![missing_end_chap, valid_chap];

        let mut seg = MatroskaSegment::new();
        seg.i_duration = vlc_tick_from_sec(20);
        seg.stored_editions.push(ed);

        let mut segments = vec![seg];
        let opened = [SegmentId(0)];
        let mut vseg = VirtualSegment::new(SegmentId(0), &opened, &mut segments);

        assert_eq!(vseg.editions().len(), 1);
        assert_eq!(vseg.duration(), vlc_tick_from_sec(10));
        assert!(vseg.find_chapter(99).is_none());
        let found_sub = vseg.find_chapter(42).expect("sub-chapter found");
        assert_eq!(found_sub.i_mk_virtual_start_time, 0);
        assert_eq!(found_sub.i_mk_virtual_stop_time, vlc_tick_from_sec(3));

        let mut title = InputTitle::default();
        let mut count = 0;
        vseg.current_edition_mut()
            .unwrap()
            .publish_chapters(&mut title, &mut count, 0);
        assert_eq!(count, 2);
        assert_eq!(title.seekpoints.len(), 2);
        assert_eq!(title.seekpoints[0].psz_name.as_deref(), Some("Valid"));
        assert_eq!(title.seekpoints[1].psz_name.as_deref(), Some("Sub"));
    }

    #[test]
    fn keep_track_selection_reuses_es_and_forces_language() {
        let mut old_seg = MatroskaSegment::new();
        let mut old_vid = MkvTrack::new(1, EsCategory::Video);
        old_vid.fmt.i_codec = VlcFourcc::from_bytes(*b"H264");
        old_vid.fmt.video.i_width = 1920;
        old_vid.fmt.video.i_height = 1080;
        old_vid.p_es = Some(101);
        old_seg.tracks.insert(1, old_vid);

        let mut old_aud = MkvTrack::new(2, EsCategory::Audio);
        old_aud.fmt.i_codec = VlcFourcc::from_bytes(*b"mp4a");
        old_aud.fmt.psz_language = Some("jpn".to_string());
        old_aud.p_es = Some(102);
        old_seg.tracks.insert(2, old_aud);

        let mut next_seg = MatroskaSegment::new();
        let mut new_vid = MkvTrack::new(1, EsCategory::Video);
        new_vid.fmt.i_codec = VlcFourcc::from_bytes(*b"H264");
        new_vid.fmt.video.i_width = 1920;
        new_vid.fmt.video.i_height = 1080;
        next_seg.tracks.insert(1, new_vid);

        let mut new_aud = MkvTrack::new(2, EsCategory::Audio);
        new_aud.fmt.i_codec = VlcFourcc::from_bytes(*b"opus");
        new_aud.fmt.psz_language = Some("JPN".to_string());
        next_seg.tracks.insert(2, new_aud);

        let mut out = EsOut::default();
        out.set_es_state(101, true);
        out.set_es_state(102, true);

        VirtualSegment::keep_track_selection(&mut old_seg, &mut next_seg, &out);

        assert_eq!(next_seg.tracks.get(&1).unwrap().p_es, Some(101));
        assert_eq!(old_seg.tracks.get(&1).unwrap().p_es, None);

        let aud = next_seg.tracks.get(&2).unwrap();
        assert!(aud.b_forced);
        assert_ne!(aud.fmt.i_priority & TRACK_PRIORITY_FORCED_FLAG, 0);
    }

    #[test]
    fn update_current_to_chapter_and_seek_transition_segments() {
        let mut chap1 = ChapterItem::new();
        chap1.i_uid = 1;
        chap1.i_start_time = 0;
        chap1.i_end_time = Some(vlc_tick_from_sec(5));
        chap1.p_segment_uid = Some(vec![0xAA]);

        let mut chap2 = ChapterItem::new();
        chap2.i_uid = 2;
        chap2.i_start_time = vlc_tick_from_sec(1);
        chap2.i_end_time = Some(vlc_tick_from_sec(6));
        chap2.p_segment_uid = Some(vec![0xBB]);

        let mut ed = ChapterEdition::new();
        ed.b_ordered = true;
        ed.b_default = true;
        ed.item.sub_chapters = vec![chap1, chap2];

        let mut seg_a = MatroskaSegment::new();
        seg_a.p_segment_uid = Some(vec![0xAA]);
        seg_a.i_duration = vlc_tick_from_sec(10);
        seg_a.stored_editions.push(ed);

        let mut seg_b = MatroskaSegment::new();
        seg_b.p_segment_uid = Some(vec![0xBB]);
        seg_b.i_duration = vlc_tick_from_sec(10);

        let mut segments = vec![seg_a, seg_b];
        let opened = [SegmentId(0), SegmentId(1)];
        let mut vseg = VirtualSegment::new(SegmentId(0), &opened, &mut segments);

        let mut demux = Demuxer::new();
        assert_eq!(
            vseg.current_segment(&segments).and_then(|s| s.p_segment_uid.as_deref()),
            Some([0xAA].as_slice())
        );

        demux.sys.i_pts = VLC_TICK_0 + vlc_tick_from_sec(7);
        let switched = vseg.update_current_to_chapter(&mut demux, &mut segments);
        assert!(switched);
        assert_eq!(
            vseg.current_segment(&segments).and_then(|s| s.p_segment_uid.as_deref()),
            Some([0xBB].as_slice())
        );
        assert_eq!(demux.out.reset_pcr_count, 2);
        assert_eq!(demux.sys.prepare_playback_count, 1);
        assert_eq!(
            segments[1].last_seek,
            Some(SegmentSeekRecord {
                i_mk_date: vlc_tick_from_sec(5),
                i_mk_time_offset: vlc_tick_from_sec(4),
                b_precise: true,
            })
        );
    }

    #[test]
    fn update_current_to_chapter_leaves_ordered_chapter_past_end() {
        let mut chap_no_cmd = ChapterItem::new();
        chap_no_cmd.i_uid = 1;
        chap_no_cmd.i_start_time = 0;
        chap_no_cmd.i_end_time = Some(vlc_tick_from_sec(5));

        let mut ed = ChapterEdition::new();
        ed.b_ordered = true;
        ed.b_default = true;
        ed.item.sub_chapters = vec![chap_no_cmd];

        let mut seg = MatroskaSegment::new();
        seg.i_duration = vlc_tick_from_sec(5);
        seg.es_created = true;
        let mut track = MkvTrack::new(1, EsCategory::Video);
        track.p_es = Some(77);
        seg.tracks.insert(1, track);
        seg.stored_editions.push(ed);

        let mut segments = vec![seg];
        let opened = [SegmentId(0)];
        let mut vseg = VirtualSegment::new(SegmentId(0), &opened, &mut segments);
        let mut demux = Demuxer::new();
        demux.sys.i_pts = VLC_TICK_0 + vlc_tick_from_sec(10);

        assert!(!vseg.update_current_to_chapter(&mut demux, &mut segments));
        assert!(vseg.current_chapter().is_none());
        assert!(!vseg.b_current_vchapter_entered);
        assert!(!segments[0].es_created);
        assert_eq!(segments[0].tracks.get(&1).unwrap().p_es, None);

        // When a leave command handles the transition, return true without clearing state.
        let mut leave_cmd = ChapterCodecCmds::new(ChapterCodecId::MatroskaChapterCodecDvd);
        leave_cmd.leave_result = true;
        let mut chap_with_cmd = ChapterItem::new();
        chap_with_cmd.i_uid = 2;
        chap_with_cmd.i_start_time = 0;
        chap_with_cmd.i_end_time = Some(vlc_tick_from_sec(5));
        chap_with_cmd.codecs.push(leave_cmd);

        let mut ed2 = ChapterEdition::new();
        ed2.b_ordered = true;
        ed2.b_default = true;
        ed2.item.sub_chapters = vec![chap_with_cmd];

        let mut seg2 = MatroskaSegment::new();
        seg2.i_duration = vlc_tick_from_sec(5);
        seg2.es_created = true;
        seg2.stored_editions.push(ed2);

        let mut segments2 = vec![seg2];
        let mut vseg2 = VirtualSegment::new(SegmentId(0), &opened, &mut segments2);
        let mut demux2 = Demuxer::new();
        demux2.sys.i_pts = VLC_TICK_0 + vlc_tick_from_sec(10);

        assert!(vseg2.update_current_to_chapter(&mut demux2, &mut segments2));
        assert!(vseg2.current_chapter().is_some());
        assert!(segments2[0].es_created);
    }
}
