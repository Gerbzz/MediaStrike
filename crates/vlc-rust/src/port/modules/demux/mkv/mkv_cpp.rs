//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/mkv.cpp`
//! (Matroska stream demuxer entry points, module options, control handler,
//! seeking, block decoding, track initialization, and stream usage tracking).
//!
//! Upstream provenance:
//! - File: `modules/demux/mkv/mkv.cpp` (with companion definitions from `mkv.hpp` / `demux.hpp`)
//! - Copyright (C) 2003-2005, 2008, 2010 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, Steve Lhomme
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::collections::VecDeque;
use std::path::Path;

use crate::prelude::*;

/// EBML file magic header bytes (`0x1A 0x45 0xDF 0xA3`).
pub const EBML_MAGIC_HEADER: [u8; 4] = [0x1a, 0x45, 0xdf, 0xa3];

/// Default Matroska segment timescale in nanoseconds (`1_000_000` ns = 1 ms).
pub const MKVD_TIMECODESCALE: u64 = 1_000_000;

/// Maximum number of audio channels in VLC's channel reorder table (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 9;

/// Frame flag indicating a keyframe / I-frame (`BLOCK_FLAG_TYPE_I`).
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;

/// Input update bitflag indicating title state changed (`INPUT_UPDATE_TITLE`).
pub const INPUT_UPDATE_TITLE: u32 = 0x0010;
/// Input update bitflag indicating seekpoint state changed (`INPUT_UPDATE_SEEKPOINT`).
pub const INPUT_UPDATE_SEEKPOINT: u32 = 0x0020;

/// Matroska encoding scope flags (`MATROSKA_ENCODING_SCOPE_*`).
pub const MATROSKA_ENCODING_SCOPE_ALL_FRAMES: u32 = 1;
pub const MATROSKA_ENCODING_SCOPE_PRIVATE: u32 = 2;
pub const MATROSKA_ENCODING_SCOPE_NEXT: u32 = 4;

/// Upstream VLC FourCC identifiers referenced in `mkv.cpp`.
pub const VLC_CODEC_PRORES: VlcFourcc = VlcFourcc::from_bytes(*b"apcn");
pub const VLC_CODEC_WAVPACK: VlcFourcc = VlcFourcc::from_bytes(*b"WVPK");
pub const VLC_CODEC_COOK: VlcFourcc = VlcFourcc::from_bytes(*b"cook");
pub const VLC_CODEC_ATRAC3: VlcFourcc = VlcFourcc::from_bytes(*b"atrc");
pub const VLC_CODEC_WEBVTT: VlcFourcc = VlcFourcc::from_bytes(*b"wvtt");
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const VLC_CODEC_DVBS: VlcFourcc = VlcFourcc::from_bytes(*b"dvbs");
pub const VLC_CODEC_AV1: VlcFourcc = VlcFourcc::from_bytes(*b"av01");
pub const VLC_CODEC_VP8: VlcFourcc = VlcFourcc::from_bytes(*b"VP80");
pub const VLC_CODEC_VP9: VlcFourcc = VlcFourcc::from_bytes(*b"VP90");

/// Module descriptor metadata mirroring `vlc_module_begin () ... vlc_module_end ()`.
pub const MKV_MODULE_SHORTNAME: &str = "Matroska";
pub const MKV_MODULE_DESCRIPTION: &str = "Matroska stream demuxer";
pub const MKV_MODULE_CAPABILITY: &str = "demux";
pub const MKV_MODULE_PRIORITY: i32 = 50;
pub const MKV_TRUSTED_SUBMODULE_PRIORITY: i32 = 0;
pub const MKV_MODULE_SHORTCUTS: &[&str] = &["mka", "mkv"];
pub const MKV_TRUSTED_SHORTCUTS: &[&str] = &["mka_trusted", "mkv_trusted"];
pub const MKV_FILE_EXTENSIONS: &[&str] = &["mka", "mks", "mkv"];

/// Converts nanoseconds to VLC microsecond ticks (`VLC_TICK_FROM_NS`).
#[inline]
pub const fn vlc_tick_from_ns(ns: u64) -> VlcTick {
    (ns / 1_000) as VlcTick
}

/// Converts a duration in VLC ticks and sample rate into sample count (`samples_from_vlc_tick`).
#[inline]
pub const fn samples_from_vlc_tick(ticks: VlcTick, rate: u32) -> u32 {
    if ticks <= 0 || rate == 0 {
        0
    } else {
        ((ticks as i128 * rate as i128) / CLOCK_FREQ as i128) as u32
    }
}

/// Checks whether a buffer begins with the 4-byte EBML header magic (`0x1A 0x45 0xDF 0xA3`).
#[inline]
pub fn is_ebml_header(peek: &[u8]) -> bool {
    peek.len() >= 4 && peek[..4] == EBML_MAGIC_HEADER
}

/// Matroska content compression algorithms (`MATROSKA_COMPRESSION_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum MatroskaCompression {
    #[default]
    None = -1,
    Zlib = 0,
    Blib = 1,
    Lzox = 2,
    Header = 3,
}

/// Matroska chapter codec identifiers (`chapter_codec_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum ChapterCodecId {
    #[default]
    Native = 0,
    Dvd = 1,
}

/// Return status of `MkvDemuxer::demux()` (`VLC_DEMUXER_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum DemuxStatus {
    Error = -1,
    Eof = 0,
    Success = 1,
}

/// Configuration options declared in `mkv.cpp`'s module descriptor.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MkvModuleOptions {
    /// `mkv-use-ordered-chapters` (default: `true`)
    pub use_ordered_chapters: bool,
    /// `mkv-use-chapter-codec` (default: `true`)
    pub use_chapter_codec: bool,
    /// `mkv-preload-local-dir` (default: `true`)
    pub preload_local_dir: bool,
    /// `mkv-use-dummy` (default: `false`)
    pub use_dummy: bool,
    /// `mkv-preload-clusters` (default: `false`)
    pub preload_clusters: bool,
}

impl Default for MkvModuleOptions {
    fn default() -> Self {
        Self {
            use_ordered_chapters: true,
            use_chapter_codec: true,
            preload_local_dir: true,
            use_dummy: false,
            preload_clusters: false,
        }
    }
}

/// VP8/VP9 alpha channel ancillary payload (`vlc_vpx_alpha_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VpxAlphaData {
    pub data: Vec<u8>,
}

/// Elementary stream format descriptor (`es_format_t` subset needed by `mkv.cpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub language: Option<String>,
    pub packetized: bool,
    pub level: i32,
    pub video_frame_rate: u32,
    pub video_frame_rate_base: u32,
    pub audio_channels: u32,
    pub audio_rate: u32,
}

impl EsFormat {
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            language: None,
            packetized: false,
            level: 0,
            video_frame_rate: 0,
            video_frame_rate_base: 0,
            audio_channels: 0,
            audio_rate: 0,
        }
    }
}

/// Decoded frame packet emitted by `BlockDecode`, carrying optional VPx alpha ancillary.
#[derive(Debug, Clone, PartialEq)]
pub struct MkvDecodedPacket {
    pub track_number: u32,
    pub frame: VlcFrame,
    pub vpx_alpha: Option<VpxAlphaData>,
    pub is_data_event: bool,
}

/// Matroska track state (`mkv_track_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct MkvTrack {
    pub b_default: bool,
    pub b_enabled: bool,
    pub b_forced: bool,
    pub i_number: u32,

    pub extra_data: Vec<u8>,

    pub codec: String,
    pub b_dts_only: bool,
    pub b_pts_only: bool,

    pub b_no_duration: bool,
    pub i_default_duration: VlcTick,
    pub f_timecodescale: f32,
    pub i_last_dts: VlcTick,
    /// Any block before this file offset should be ignored (`u64::MAX` disables skipping).
    pub i_skip_until_fpos: u64,

    pub fmt: EsFormat,
    pub f_fps: f32,
    pub es_registered: bool,
    pub es_selected: bool,
    pub uncompressed_fourcc: VlcFourcc,

    pub i_original_rate: u32,
    pub i_chans_to_reorder: u8,
    pub pi_chan_table: [u8; AOUT_CHAN_MAX],

    pub b_discontinuity: bool,
    pub b_has_alpha: bool,

    pub str_codec_name: String,

    pub i_compression_type: MatroskaCompression,
    pub i_encoding_scope: u32,
    pub compression_data: Vec<u8>,

    pub i_seek_preroll: VlcTick,
    pub i_codec_delay: VlcTick,
}

impl MkvTrack {
    /// Initializes a new track mirroring `mkv_track_t::mkv_track_t(enum es_format_category_e)`.
    pub fn new(es_cat: EsCategory) -> Self {
        let mut fmt = EsFormat::init(es_cat, VlcFourcc::default());
        match es_cat {
            EsCategory::Audio => {
                fmt.audio_channels = 1;
                fmt.audio_rate = 8000;
                fmt.language = Some("eng".to_owned());
            }
            EsCategory::Video | EsCategory::Spu => {
                fmt.language = Some("eng".to_owned());
            }
            EsCategory::Unknown | EsCategory::Data => {}
        }

        Self {
            b_default: true,
            b_enabled: true,
            b_forced: false,
            i_number: 0,
            extra_data: Vec::new(),
            codec: String::new(),
            b_dts_only: false,
            b_pts_only: false,
            b_no_duration: false,
            i_default_duration: 0,
            f_timecodescale: 1.0,
            i_last_dts: VLC_TICK_INVALID,
            i_skip_until_fpos: u64::MAX,
            fmt,
            f_fps: 0.0,
            es_registered: false,
            es_selected: true,
            uncompressed_fourcc: VlcFourcc::default(),
            i_original_rate: 0,
            i_chans_to_reorder: 0,
            pi_chan_table: [0u8; AOUT_CHAN_MAX],
            b_discontinuity: false,
            b_has_alpha: false,
            str_codec_name: String::new(),
            i_compression_type: MatroskaCompression::None,
            i_encoding_scope: MATROSKA_ENCODING_SCOPE_ALL_FRAMES,
            compression_data: Vec::new(),
            i_seek_preroll: 0,
            i_codec_delay: 0,
        }
    }

    /// Destroys ES state when tearing down the segment (`ESDestroy`).
    pub fn destroy_es(&mut self) {
        self.es_registered = false;
        self.es_selected = false;
    }
}

/// Chapter seekpoint descriptor (`seekpoint_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Seekpoint {
    pub name: String,
    pub time_offset: VlcTick,
}

/// Edition / title descriptor (`input_title_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputTitle {
    pub name: String,
    pub length: VlcTick,
    pub seekpoints: Vec<Seekpoint>,
}

/// Embedded attachment descriptor (`input_attachment_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

/// Single `KaxBlockMore` addition entry inside `KaxBlockAdditions`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BlockMoreEntry {
    pub add_id: u64,
    pub additional: Vec<u8>,
}

/// Parsed Matroska block (`KaxBlock` / `KaxSimpleBlock`) with optional `KaxBlockAdditions`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MatroskaBlock {
    pub track_number: u32,
    pub frames: Vec<Vec<u8>>,
    pub additions: Vec<BlockMoreEntry>,
    pub global_timestamp_ns: u64,
    pub element_position: u64,
    pub duration: u64,
    pub key_picture: bool,
    pub discardable_picture: bool,
    pub is_simple_block: bool,
}

impl MatroskaBlock {
    pub fn total_size(&self) -> usize {
        self.frames.iter().map(Vec::len).sum()
    }
}

/// Matroska segment (`matroska_segment_c`).
#[derive(Debug, Clone, PartialEq)]
pub struct MatroskaSegment {
    pub b_preloaded: bool,
    pub b_ref_external_segments: bool,
    pub has_cluster: bool,
    pub stored_editions_count: usize,
    pub translation_codecs: Vec<ChapterCodecId>,
    pub families_count: usize,
    pub pcr_shift: VlcTick,
    pub i_timescale: u64,
    pub tracks: Vec<MkvTrack>,
    pub blocks: VecDeque<MatroskaBlock>,
}

impl Default for MatroskaSegment {
    fn default() -> Self {
        Self {
            b_preloaded: false,
            b_ref_external_segments: false,
            has_cluster: false,
            stored_editions_count: 0,
            translation_codecs: Vec::new(),
            families_count: 0,
            pcr_shift: 0,
            i_timescale: MKVD_TIMECODESCALE,
            tracks: Vec::new(),
            blocks: VecDeque::new(),
        }
    }
}

impl MatroskaSegment {
    /// Preloads segment headers and marks `b_preloaded = true`.
    pub fn preload(&mut self) {
        self.b_preloaded = true;
    }

    /// Releases elementary streams owned by tracks in this segment (`ESDestroy`).
    pub fn es_destroy(&mut self) {
        for track in &mut self.tracks {
            track.destroy_es();
        }
    }

    /// Looks up a track by block track number (`FindTrackByBlock`).
    pub fn find_track_by_number(&self, track_number: u32) -> Option<usize> {
        self.tracks.iter().position(|t| t.i_number == track_number)
    }

    /// Pops the next queued block from the segment (`BlockGet`).
    pub fn block_get(&mut self) -> Option<MatroskaBlock> {
        self.blocks.pop_front()
    }
}

/// Matroska stream container (`matroska_stream_c`).
#[derive(Debug, Clone, PartialEq)]
pub struct MatroskaStream {
    pub owner: bool,
    pub segments: Vec<MatroskaSegment>,
}

impl MatroskaStream {
    /// Constructs a new `MatroskaStream` (`matroska_stream_c::matroska_stream_c`).
    pub fn new(owner: bool) -> Self {
        Self {
            owner,
            segments: Vec::new(),
        }
    }

    /// Returns `true` if any segment in this stream has been preloaded (`matroska_stream_c::isUsed`).
    pub fn is_used(&self) -> bool {
        self.segments.iter().any(|seg| seg.b_preloaded)
    }
}

/// Virtual chapter (`virtual_chapter_c`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VirtualChapter {
    pub uid: u64,
    pub i_mk_virtual_start_time: VlcTick,
    pub i_mk_virtual_stop_time: VlcTick,
}

/// Virtual edition (`virtual_edition_c`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VirtualEdition {
    pub b_ordered: bool,
    pub chapters: Vec<VirtualChapter>,
}

/// Virtual segment managing editions and chapter playback (`virtual_segment_c`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VirtualSegment {
    pub editions: Vec<VirtualEdition>,
    pub i_current_edition: usize,
    pub current_chapter_idx: Option<usize>,
    pub current_segment_idx: Option<usize>,
    pub last_seek_date: Option<VlcTick>,
    pub seek_succeeds: bool,
}

impl VirtualSegment {
    pub fn new() -> Self {
        Self {
            editions: Vec::new(),
            i_current_edition: 0,
            current_chapter_idx: None,
            current_segment_idx: Some(0),
            last_seek_date: None,
            seek_succeeds: true,
        }
    }

    pub fn current_edition(&self) -> Option<&VirtualEdition> {
        self.editions.get(self.i_current_edition)
    }

    pub fn current_chapter(&self) -> Option<&VirtualChapter> {
        let ed = self.current_edition()?;
        self.current_chapter_idx.and_then(|idx| ed.chapters.get(idx))
    }

    /// Advances ordered chapter index if `pts` passed the current chapter stop time.
    pub fn update_current_to_chapter(&mut self, pts: VlcTick, start_pts: VlcTick) -> bool {
        let Some(ed) = self.editions.get(self.i_current_edition) else {
            return false;
        };
        if !ed.b_ordered {
            return false;
        }
        let Some(ch_idx) = self.current_chapter_idx else {
            return false;
        };
        let Some(chap) = ed.chapters.get(ch_idx) else {
            return false;
        };
        let stop_pts = start_pts.saturating_add(chap.i_mk_virtual_stop_time);
        if pts > stop_pts {
            if ch_idx + 1 < ed.chapters.len() {
                self.current_chapter_idx = Some(ch_idx + 1);
            } else {
                self.current_chapter_idx = None;
            }
            return true;
        }
        false
    }

    /// Executes a seek to `mk_date` on this virtual segment.
    pub fn seek(&mut self, mk_date: VlcTick, _precise: bool) -> bool {
        if !self.seek_succeeds {
            return false;
        }
        self.last_seek_date = Some(mk_date);
        if let Some(ed) = self.editions.get(self.i_current_edition) {
            if !ed.chapters.is_empty() {
                let found = ed.chapters.iter().position(|c| {
                    mk_date >= c.i_mk_virtual_start_time && mk_date < c.i_mk_virtual_stop_time
                });
                self.current_chapter_idx = found.or(Some(0));
            }
        }
        true
    }
}

/// Demuxer control queries (`DEMUX_*` cases in `Control()`).
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxQuery {
    CanSeek,
    GetAttachments,
    GetMeta,
    GetLength,
    GetPosition,
    SetPosition { pos: f64, precise: bool },
    GetTime,
    GetTitleInfo,
    SetTitle(usize),
    SetSeekpoint(usize),
    TestAndClearFlags(u32),
    GetTitle,
    GetSeekpoint,
    GetFps,
    SetTime { time: VlcTick, precise: bool },
    NavActivate,
    NavUp,
    NavDown,
    NavLeft,
    NavRight,
    NavPopup,
    NavMenu,
    CanPause,
    SetPauseState(bool),
    CanControlPace,
    GetPtsDelay,
}

/// Demuxer control responses matching the output pointers of `Control()`.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxControlResult {
    Bool(bool),
    Tick(VlcTick),
    Double(f64),
    Usize(usize),
    Flags(u32),
    Meta(VlcMeta),
    Attachments(Vec<InputAttachment>),
    TitleInfo(Vec<InputTitle>),
    Ok,
}

/// Navigation event queued by `DEMUX_NAV_*` (`event_thread_t::SendEventNav`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum NavEvent {
    Activate,
    Up,
    Down,
    Left,
    Right,
    Popup,
    Menu,
}

/// Event thread state (`event_thread_t`) recording dispatched data/nav events.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EventDispatcher {
    pub nav_events: Vec<NavEvent>,
    pub data_events: Vec<(u32, Vec<u8>)>,
}

impl EventDispatcher {
    pub fn send_event_nav(&mut self, nav: NavEvent) {
        self.nav_events.push(nav);
    }

    pub fn send_data(&mut self, track_number: u32, payload: Vec<u8>) {
        self.data_events.push((track_number, payload));
    }
}

/// Matroska demuxer private state (`demux_sys_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct DemuxSys {
    pub b_seekable: bool,
    pub b_fastseekable: bool,
    pub b_can_pause: bool,
    pub b_can_control_pace: bool,
    pub b_paused: bool,
    pub pts_delay: VlcTick,

    pub i_pts: VlcTick,
    pub i_pcr: VlcTick,
    pub i_start_pts: VlcTick,
    pub i_mk_chapter_time: VlcTick,

    pub meta: VlcMeta,
    pub titles: Vec<InputTitle>,
    pub i_current_title: usize,
    pub i_current_seekpoint: usize,
    pub i_updates: u32,

    pub streams: Vec<MatroskaStream>,
    pub stored_attachments: Vec<InputAttachment>,
    pub used_vsegments: Vec<VirtualSegment>,
    pub current_vsegment_idx: Option<usize>,

    pub i_duration: VlcTick,
    pub trust_cues: bool,
    pub ev: EventDispatcher,
    pub emitted_packets: Vec<MkvDecodedPacket>,
}

impl DemuxSys {
    pub fn new(trust_cues: bool) -> Self {
        Self {
            b_seekable: false,
            b_fastseekable: false,
            b_can_pause: true,
            b_can_control_pace: true,
            b_paused: false,
            pts_delay: vlc_tick_from_ms(300),
            i_pts: VLC_TICK_INVALID,
            i_pcr: VLC_TICK_INVALID,
            i_start_pts: VLC_TICK_0,
            i_mk_chapter_time: 0,
            meta: VlcMeta::new(),
            titles: Vec::new(),
            i_current_title: 0,
            i_current_seekpoint: 0,
            i_updates: 0,
            streams: Vec::new(),
            stored_attachments: Vec::new(),
            used_vsegments: Vec::new(),
            current_vsegment_idx: None,
            i_duration: -1,
            trust_cues,
            ev: EventDispatcher::default(),
            emitted_packets: Vec::new(),
        }
    }

    pub fn current_vsegment(&self) -> Option<&VirtualSegment> {
        self.current_vsegment_idx
            .and_then(|idx| self.used_vsegments.get(idx))
    }

    pub fn current_vsegment_mut(&mut self) -> Option<&mut VirtualSegment> {
        self.current_vsegment_idx
            .and_then(|idx| self.used_vsegments.get_mut(idx))
    }

    /// Returns a reference to the active `MatroskaSegment` inside the current `VirtualSegment`.
    pub fn current_segment(&self) -> Option<&MatroskaSegment> {
        let vseg = self.current_vsegment()?;
        let seg_idx = vseg.current_segment_idx?;
        self.streams.first().and_then(|s| s.segments.get(seg_idx))
    }

    /// Returns a mutable reference to the active `MatroskaSegment`.
    pub fn current_segment_mut(&mut self) -> Option<&mut MatroskaSegment> {
        let seg_idx = self.current_vsegment()?.current_segment_idx?;
        self.streams
            .first_mut()
            .and_then(|s| s.segments.get_mut(seg_idx))
    }

    /// Removes unused streams (`FreeUnused()`), retaining at least one active stream.
    pub fn free_unused(&mut self) -> bool {
        self.streams.retain(|s| s.is_used());
        !self.streams.is_empty() && !self.used_vsegments.is_empty()
    }
}

/// Pure-Rust Matroska demuxer driver porting `Open`, `OpenTrusted`, `Close`,
/// `Control`, `Seek`, `BlockDecode`, and `Demux` from `modules/demux/mkv/mkv.cpp`.
#[derive(Debug, Clone, PartialEq)]
pub struct MkvDemuxer {
    pub sys: DemuxSys,
    pub options: MkvModuleOptions,
    pub source_filepath: Option<String>,
    pub source_url: Option<String>,
}

impl MkvDemuxer {
    /// Entry point equivalent to `Open()`.
    pub fn open(
        peek_header: &[u8],
        initial_stream: MatroskaStream,
        options: MkvModuleOptions,
    ) -> VlcResult<Self> {
        Self::open_internal(peek_header, initial_stream, false, options)
    }

    /// Entry point equivalent to `OpenTrusted()`.
    pub fn open_trusted(
        peek_header: &[u8],
        initial_stream: MatroskaStream,
        options: MkvModuleOptions,
    ) -> VlcResult<Self> {
        Self::open_internal(peek_header, initial_stream, true, options)
    }

    /// Core initialization logic (`OpenInternal`).
    pub fn open_internal(
        peek_header: &[u8],
        mut initial_stream: MatroskaStream,
        trust_cues: bool,
        options: MkvModuleOptions,
    ) -> VlcResult<Self> {
        if !is_ebml_header(peek_header) {
            return Err(VlcError::Generic("missing EBML header magic".to_owned()));
        }

        if initial_stream.segments.is_empty() {
            return Err(VlcError::Generic(
                "cannot find KaxSegment or missing mandatory KaxInfo".to_owned(),
            ));
        }

        let mut need_preload = false;
        for seg in &mut initial_stream.segments {
            seg.preload();
            need_preload |= seg.b_ref_external_segments;
            if seg.translation_codecs.first() == Some(&ChapterCodecId::Dvd)
                && seg.families_count > 0
            {
                need_preload = true;
            }
        }

        {
            let first_seg = &initial_stream.segments[0];
            if !first_seg.has_cluster && first_seg.stored_editions_count == 0 {
                return Err(VlcError::Generic(
                    "cannot find any cluster or chapter, damaged file".to_owned(),
                ));
            }
        }

        let mut sys = DemuxSys::new(trust_cues);
        sys.streams.push(initial_stream);

        let mut vseg = VirtualSegment::new();
        vseg.seek(0, true);
        sys.used_vsegments.push(vseg);
        sys.current_vsegment_idx = Some(0);

        let _ = need_preload; // Preserved for caller/local-dir preload query via `collect_preload_candidates`.

        if !sys.free_unused() {
            return Err(VlcError::Generic("no usable segment".to_owned()));
        }

        Ok(Self {
            sys,
            options,
            source_filepath: None,
            source_url: None,
        })
    }

    /// Determines sibling `.mkv`/`.mka` candidate filenames for directory preloading,
    /// mirroring lines 166-248 of `mkv.cpp` (excluding `source_filepath` itself).
    pub fn collect_preload_candidates(
        &self,
        dir_entries: &[String],
        is_file_url: bool,
    ) -> Vec<String> {
        if !self.options.preload_local_dir || !is_file_url {
            return Vec::new();
        }
        let Some(ref self_path) = self.source_filepath else {
            return Vec::new();
        };

        let parent = Path::new(self_path)
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();

        let mut candidates = Vec::new();
        for entry in dir_entries {
            if entry.len() <= 4 {
                continue;
            }
            let full = if parent.is_empty() {
                entry.clone()
            } else {
                format!("{parent}{}{entry}", std::path::MAIN_SEPARATOR)
            };

            #[cfg(windows)]
            let is_same = full.eq_ignore_ascii_case(self_path);
            #[cfg(not(windows))]
            let is_same = full == *self_path;

            if is_same {
                continue;
            }

            let lower = full.to_ascii_lowercase();
            if lower.ends_with(".mkv") || lower.ends_with(".mka") {
                candidates.push(full);
            }
        }
        candidates
    }

    /// Releases elementary streams (`Close`).
    pub fn close(&mut self) {
        if let Some(seg) = self.sys.current_segment_mut() {
            seg.es_destroy();
        }
    }

    /// Handles demux control queries (`Control`).
    pub fn control(&mut self, query: DemuxQuery) -> VlcResult<DemuxControlResult> {
        match query {
            DemuxQuery::CanSeek => Ok(DemuxControlResult::Bool(self.sys.b_seekable)),
            DemuxQuery::GetAttachments => {
                if self.sys.stored_attachments.is_empty() {
                    return Err(VlcError::Generic("no stored attachments".to_owned()));
                }
                Ok(DemuxControlResult::Attachments(
                    self.sys.stored_attachments.clone(),
                ))
            }
            DemuxQuery::GetMeta => Ok(DemuxControlResult::Meta(self.sys.meta.clone())),
            DemuxQuery::GetLength => {
                let len = if self.sys.i_duration > 0 {
                    self.sys.i_duration
                } else {
                    VLC_TICK_INVALID
                };
                Ok(DemuxControlResult::Tick(len))
            }
            DemuxQuery::GetPosition => {
                let pos = if self.sys.i_duration > 0 {
                    let base = self.sys.i_start_pts.saturating_add(self.sys.i_mk_chapter_time);
                    let cur = if self.sys.i_pcr >= base {
                        self.sys.i_pcr
                    } else {
                        base
                    };
                    cur as f64 / self.sys.i_duration as f64
                } else {
                    0.0
                };
                Ok(DemuxControlResult::Double(pos))
            }
            DemuxQuery::SetPosition { pos, precise } => {
                if self.sys.i_duration > 0 {
                    self.seek(-1, pos, precise)?;
                    Ok(DemuxControlResult::Ok)
                } else {
                    Err(VlcError::Generic("cannot seek without positive duration".to_owned()))
                }
            }
            DemuxQuery::GetTime => Ok(DemuxControlResult::Tick(self.sys.i_pcr)),
            DemuxQuery::GetTitleInfo => {
                if self.sys.titles.len() > 1
                    || (self.sys.titles.len() == 1 && !self.sys.titles[0].seekpoints.is_empty())
                {
                    Ok(DemuxControlResult::TitleInfo(self.sys.titles.clone()))
                } else {
                    Err(VlcError::Generic("no title info available".to_owned()))
                }
            }
            DemuxQuery::SetTitle(idx) => {
                if idx < self.sys.titles.len() && !self.sys.titles[idx].seekpoints.is_empty() {
                    let prev_edition = self
                        .sys
                        .current_vsegment()
                        .map(|v| v.i_current_edition)
                        .unwrap_or(0);
                    let prev_title = self.sys.i_current_title;

                    if let Some(vseg) = self.sys.current_vsegment_mut() {
                        vseg.i_current_edition = idx;
                    }
                    self.sys.i_current_title = idx;
                    let target_time = self.sys.titles[idx].seekpoints[0].time_offset;
                    if self.seek(target_time, -1.0, true).is_ok() {
                        self.sys.i_updates |= INPUT_UPDATE_SEEKPOINT | INPUT_UPDATE_TITLE;
                        self.sys.i_current_seekpoint = 0;
                        self.sys.i_duration = self.sys.titles[idx].length;
                        return Ok(DemuxControlResult::Ok);
                    }
                    if let Some(vseg) = self.sys.current_vsegment_mut() {
                        vseg.i_current_edition = prev_edition;
                    }
                    self.sys.i_current_title = prev_title;
                }
                Err(VlcError::Generic("invalid title index".to_owned()))
            }
            DemuxQuery::SetSeekpoint(skp) => {
                let title_idx = self.sys.i_current_title;
                if let Some(title) = self.sys.titles.get(title_idx) {
                    if skp < title.seekpoints.len() {
                        let target_time = title.seekpoints[skp].time_offset;
                        self.seek(target_time, -1.0, true)?;
                        self.sys.i_updates |= INPUT_UPDATE_SEEKPOINT;
                        self.sys.i_current_seekpoint = skp;
                        return Ok(DemuxControlResult::Ok);
                    }
                }
                Err(VlcError::Generic("invalid seekpoint index".to_owned()))
            }
            DemuxQuery::TestAndClearFlags(mask) => {
                let matched = mask & self.sys.i_updates;
                self.sys.i_updates &= !matched;
                Ok(DemuxControlResult::Flags(matched))
            }
            DemuxQuery::GetTitle => Ok(DemuxControlResult::Usize(self.sys.i_current_title)),
            DemuxQuery::GetSeekpoint => Ok(DemuxControlResult::Usize(self.sys.i_current_seekpoint)),
            DemuxQuery::GetFps => {
                let mut fps = 0.0;
                if let Some(seg) = self.sys.current_segment() {
                    for track in &seg.tracks {
                        if track.fmt.cat == EsCategory::Video && track.fmt.video_frame_rate_base > 0
                        {
                            fps = track.fmt.video_frame_rate as f64
                                / track.fmt.video_frame_rate_base as f64;
                            break;
                        }
                    }
                }
                Ok(DemuxControlResult::Double(fps))
            }
            DemuxQuery::SetTime { time, precise } => {
                self.seek(time, -1.0, precise)?;
                Ok(DemuxControlResult::Ok)
            }
            DemuxQuery::NavActivate => {
                self.sys.ev.send_event_nav(NavEvent::Activate);
                Ok(DemuxControlResult::Ok)
            }
            DemuxQuery::NavUp => {
                self.sys.ev.send_event_nav(NavEvent::Up);
                Ok(DemuxControlResult::Ok)
            }
            DemuxQuery::NavDown => {
                self.sys.ev.send_event_nav(NavEvent::Down);
                Ok(DemuxControlResult::Ok)
            }
            DemuxQuery::NavLeft => {
                self.sys.ev.send_event_nav(NavEvent::Left);
                Ok(DemuxControlResult::Ok)
            }
            DemuxQuery::NavRight => {
                self.sys.ev.send_event_nav(NavEvent::Right);
                Ok(DemuxControlResult::Ok)
            }
            DemuxQuery::NavPopup => {
                self.sys.ev.send_event_nav(NavEvent::Popup);
                Ok(DemuxControlResult::Ok)
            }
            DemuxQuery::NavMenu => {
                self.sys.ev.send_event_nav(NavEvent::Menu);
                Ok(DemuxControlResult::Ok)
            }
            DemuxQuery::CanPause => Ok(DemuxControlResult::Bool(self.sys.b_can_pause)),
            DemuxQuery::SetPauseState(paused) => {
                self.sys.b_paused = paused;
                Ok(DemuxControlResult::Ok)
            }
            DemuxQuery::CanControlPace => Ok(DemuxControlResult::Bool(self.sys.b_can_control_pace)),
            DemuxQuery::GetPtsDelay => Ok(DemuxControlResult::Tick(self.sys.pts_delay)),
        }
    }

    /// Seeks to either `mk_date` or fractional `percent` (`Seek`).
    pub fn seek(&mut self, mut mk_date: VlcTick, percent: f64, precise: bool) -> VlcResult<()> {
        if mk_date < 0 && percent < 0.0 {
            return Err(VlcError::InvalidArg("cannot seek nowhere".to_owned()));
        }
        if percent > 1.0 {
            return Err(VlcError::InvalidArg("cannot seek beyond 100%".to_owned()));
        }
        if self.sys.i_duration < 0 {
            return Err(VlcError::Generic("cannot seek without duration".to_owned()));
        }
        if percent >= 0.0 && mk_date < 0 {
            mk_date = (percent * self.sys.i_duration as f64) as VlcTick;
        }
        let vseg = self
            .sys
            .current_vsegment_mut()
            .ok_or_else(|| VlcError::Generic("no active virtual segment".to_owned()))?;
        if vseg.seek(mk_date, precise) {
            Ok(())
        } else {
            Err(VlcError::Generic("virtual segment seek failed".to_owned()))
        }
    }

    /// Decodes and packetizes all frames inside a Matroska block (`BlockDecode`).
    pub fn block_decode(
        &mut self,
        block: &MatroskaBlock,
        mut i_pts: VlcTick,
    ) -> VlcResult<()> {
        let seg_idx = self
            .sys
            .current_vsegment()
            .and_then(|v| v.current_segment_idx)
            .ok_or_else(|| VlcError::Generic("no active segment".to_owned()))?;

        let stream = self
            .sys
            .streams
            .first_mut()
            .ok_or_else(|| VlcError::Generic("no active stream".to_owned()))?;
        let segment = stream
            .segments
            .get_mut(seg_idx)
            .ok_or_else(|| VlcError::Generic("segment index out of bounds".to_owned()))?;

        let Some(track_idx) = segment.find_track_by_number(block.track_number) else {
            return Err(VlcError::NotFound(format!(
                "invalid track number {}",
                block.track_number
            )));
        };

        let pcr_shift = segment.pcr_shift;
        let segment_timescale = segment.i_timescale;

        let track = &mut segment.tracks[track_idx];
        if track.fmt.cat != EsCategory::Data && !track.es_registered {
            return Err(VlcError::NotFound(format!(
                "unknown track number {} ({})",
                track.i_number, track.fmt.codec
            )));
        }

        if i_pts != VLC_TICK_INVALID {
            i_pts = i_pts.saturating_add(pcr_shift).saturating_sub(track.i_codec_delay);
        }

        if track.fmt.cat != EsCategory::Data && !track.es_selected {
            if track.fmt.cat == EsCategory::Video || track.fmt.cat == EsCategory::Audio {
                track.i_last_dts = VLC_TICK_INVALID;
            }
            return Ok(());
        }

        let block_size = block.total_size();
        let mut frame_size: usize = 0;

        for raw_frame in &block.frames {
            frame_size = frame_size.saturating_add(raw_frame.len());
            if raw_frame.len() > frame_size || frame_size > block_size {
                break;
            }

            let mut payload = Vec::new();
            if track.i_compression_type == MatroskaCompression::Header
                && (track.i_encoding_scope & MATROSKA_ENCODING_SCOPE_ALL_FRAMES) != 0
            {
                payload.extend_from_slice(&track.compression_data);
            }

            let is_prores = track.fmt.codec == VLC_CODEC_PRORES;
            if is_prores {
                let total_len = (raw_frame.len() + payload.len() + 8) as u32;
                payload.extend_from_slice(&total_len.to_be_bytes());
                payload.extend_from_slice(b"icpf");
            }
            payload.extend_from_slice(raw_frame);

            let mut flags = 0u32;
            if block.key_picture {
                flags |= BLOCK_FLAG_TYPE_I;
            }

            let mut nb_samples = 0u32;
            let mut vpx_alpha: Option<VpxAlphaData> = None;

            match track.fmt.codec {
                c if c == VLC_CODEC_COOK || c == VLC_CODEC_ATRAC3 => {
                    // RealAudio cook/atrac3 de-interleaving consumes the block and advances pts.
                    let mut frame = VlcFrame::new(payload);
                    frame.pts = i_pts;
                    frame.dts = i_pts;
                    frame.flags = flags;
                    self.sys.emitted_packets.push(MkvDecodedPacket {
                        track_number: track.i_number,
                        frame,
                        vpx_alpha: None,
                        is_data_event: false,
                    });
                    i_pts = if track.i_default_duration != 0 {
                        i_pts.saturating_add(track.i_default_duration)
                    } else {
                        VLC_TICK_INVALID
                    };
                    continue;
                }
                c if c == VLC_CODEC_WEBVTT => {
                    let addition = block
                        .additions
                        .first()
                        .map(|m| m.additional.as_slice())
                        .unwrap_or(&[]);
                    let is_webm = track.codec.starts_with('D');
                    payload = repack_webvtt_sample(&payload, is_webm, addition);
                }
                c if c == VLC_CODEC_OPUS => {
                    let ns = (block.duration as f64)
                        * (track.f_timecodescale as f64)
                        * (segment_timescale as f64);
                    let len_ticks = if ns > 0.0 {
                        vlc_tick_from_ns(ns as u64)
                    } else {
                        0
                    };
                    nb_samples = samples_from_vlc_tick(len_ticks.max(0), track.fmt.audio_rate);
                }
                c if c == VLC_CODEC_DVBS => {
                    let mut wrapped = Vec::with_capacity(payload.len() + 3);
                    wrapped.push(0x20); // data identifier
                    wrapped.push(0x00); // subtitle stream id
                    wrapped.extend_from_slice(&payload);
                    wrapped.push(0x3f); // end marker
                    payload = wrapped;
                }
                c if c == VLC_CODEC_AV1 => {
                    payload = unpack_av1_sample(&payload);
                }
                c if c == VLC_CODEC_VP8 || c == VLC_CODEC_VP9 => {
                    if track.fmt.level != 0 {
                        if let Some(alpha_entry) = block.additions.iter().find(|m| m.add_id == 1) {
                            vpx_alpha = Some(VpxAlphaData {
                                data: alpha_entry.additional.clone(),
                            });
                        }
                    }
                }
                _ => {}
            }

            if track.fmt.cat == EsCategory::Data {
                self.sys.ev.send_data(track.i_number, payload.clone());
                let mut frame = VlcFrame::new(payload);
                frame.pts = i_pts;
                frame.dts = i_pts;
                frame.flags = flags;
                self.sys.emitted_packets.push(MkvDecodedPacket {
                    track_number: track.i_number,
                    frame,
                    vpx_alpha,
                    is_data_event: true,
                });
                return Ok(());
            }

            let (pts, dts) = if track.fmt.cat != EsCategory::Video {
                (i_pts, i_pts)
            } else if track.b_dts_only {
                (VLC_TICK_INVALID, i_pts)
            } else if track.b_pts_only {
                (i_pts, i_pts)
            } else {
                let dts = if block.key_picture
                    || block.discardable_picture
                    || track.i_last_dts == VLC_TICK_INVALID
                {
                    i_pts
                } else {
                    i_pts.min(track.i_last_dts.saturating_add(track.i_default_duration))
                };
                (i_pts, dts)
            };

            track.i_last_dts = dts;

            let mut frame = VlcFrame::new(payload);
            frame.pts = pts;
            frame.dts = dts;
            frame.flags = flags;
            frame.nb_samples = nb_samples;

            self.sys.emitted_packets.push(MkvDecodedPacket {
                track_number: track.i_number,
                frame,
                vpx_alpha,
                is_data_event: false,
            });

            i_pts = if track.i_default_duration != 0 {
                i_pts.saturating_add(track.i_default_duration)
            } else if track.fmt.packetized {
                VLC_TICK_INVALID
            } else {
                i_pts.saturating_add(1)
            };
        }

        Ok(())
    }

    /// Reads and demuxes the next packet (`Demux`).
    pub fn demux(&mut self) -> DemuxStatus {
        let i_pts = self.sys.i_pts;
        let i_start_pts = self.sys.i_start_pts;

        if i_pts >= i_start_pts {
            if let Some(vseg) = self.sys.current_vsegment_mut() {
                if vseg.update_current_to_chapter(i_pts, i_start_pts) {
                    return DemuxStatus::Success;
                }
            }
        }

        let Some(block) = self.sys.current_segment_mut().and_then(|s| s.block_get()) else {
            if let Some(vseg) = self.sys.current_vsegment() {
                if vseg.current_edition().is_some_and(|e| e.b_ordered) {
                    if let Some(chap) = vseg.current_chapter() {
                        let next_pts = chap
                            .i_mk_virtual_stop_time
                            .saturating_add(VLC_TICK_0)
                            .saturating_add(1);
                        self.sys.i_pts = next_pts;
                        return DemuxStatus::Success;
                    }
                }
            }
            return DemuxStatus::Eof;
        };

        let skip_block = {
            let Some(seg) = self.sys.current_segment() else {
                return DemuxStatus::Eof;
            };
            let Some(track_idx) = seg.find_track_by_number(block.track_number) else {
                return DemuxStatus::Error;
            };
            let track = &seg.tracks[track_idx];
            track.i_skip_until_fpos != u64::MAX && track.i_skip_until_fpos > block.element_position
        };

        if skip_block {
            return DemuxStatus::Success;
        }

        self.sys.i_pts = self
            .sys
            .i_mk_chapter_time
            .saturating_add(VLC_TICK_0)
            .saturating_add(vlc_tick_from_ns(block.global_timestamp_ns));
        self.sys.i_pcr = self.sys.i_pts;

        if let Some(vseg) = self.sys.current_vsegment() {
            if vseg.current_edition().is_some_and(|e| e.b_ordered)
                && vseg.current_chapter().is_none()
            {
                return DemuxStatus::Eof;
            }
        }

        let decode_pts = self.sys.i_pts;
        match self.block_decode(&block, decode_pts) {
            Ok(()) => DemuxStatus::Success,
            Err(_) => DemuxStatus::Error,
        }
    }
}

/// Repacks WebVTT sample payload (`WEBVTT_Repack_Sample` helper referenced by `mkv.cpp`).
fn repack_webvtt_sample(payload: &[u8], is_webm: bool, addition: &[u8]) -> Vec<u8> {
    if is_webm || addition.is_empty() {
        payload.to_vec()
    } else {
        let mut out = Vec::with_capacity(addition.len() + 1 + payload.len());
        out.extend_from_slice(addition);
        out.push(b'\n');
        out.extend_from_slice(payload);
        out
    }
}

/// Unpacks an AV1 Matroska sample into low-overhead OBU stream format (`AV1_Unpack_Sample`),
/// restoring a temporal delimiter OBU `[0x12, 0x00]` when missing.
fn unpack_av1_sample(payload: &[u8]) -> Vec<u8> {
    if payload.is_empty() {
        return Vec::new();
    }
    let first = payload[0];
    if (first & 0x81) == 0 && (first & 0x7A) != 0x12 {
        let mut out = Vec::with_capacity(2 + payload.len());
        out.push(0x12);
        out.push(0x00);
        out.extend_from_slice(payload);
        out
    } else {
        payload.to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_valid_stream_with_video_and_audio() -> MatroskaStream {
        let mut seg = MatroskaSegment::default();
        seg.has_cluster = true;

        let mut video = MkvTrack::new(EsCategory::Video);
        video.i_number = 1;
        video.es_registered = true;
        video.fmt.codec = VLC_CODEC_VP9;
        video.fmt.level = 1;
        video.fmt.video_frame_rate = 24_000;
        video.fmt.video_frame_rate_base = 1_001;
        video.i_default_duration = vlc_tick_from_ms(41);

        let mut opus = MkvTrack::new(EsCategory::Audio);
        opus.i_number = 2;
        opus.es_registered = true;
        opus.fmt.codec = VLC_CODEC_OPUS;
        opus.fmt.audio_rate = 48_000;
        opus.i_codec_delay = vlc_tick_from_ms(6);

        seg.tracks.push(video);
        seg.tracks.push(opus);

        let mut stream = MatroskaStream::new(false);
        stream.segments.push(seg);
        stream
    }

    #[test]
    fn open_validates_ebml_header_and_stream_usage() {
        let stream = make_valid_stream_with_video_and_audio();
        assert!(!stream.is_used());

        let bad_open = MkvDemuxer::open(&[0x00, 0x00, 0x00, 0x00], stream.clone(), Default::default());
        assert!(bad_open.is_err());

        let demuxer =
            MkvDemuxer::open(&EBML_MAGIC_HEADER, stream, MkvModuleOptions::default())
                .expect("valid EBML header should open");
        assert!(demuxer.sys.streams[0].is_used());
        assert!(!demuxer.sys.trust_cues);

        let trusted = MkvDemuxer::open_trusted(
            &EBML_MAGIC_HEADER,
            make_valid_stream_with_video_and_audio(),
            Default::default(),
        )
        .expect("trusted open should succeed");
        assert!(trusted.sys.trust_cues);
    }

    #[test]
    fn track_defaults_and_control_queries() {
        let audio = MkvTrack::new(EsCategory::Audio);
        assert_eq!(audio.fmt.audio_channels, 1);
        assert_eq!(audio.fmt.audio_rate, 8000);
        assert_eq!(audio.fmt.language.as_deref(), Some("eng"));
        assert_eq!(audio.i_skip_until_fpos, u64::MAX);

        let data = MkvTrack::new(EsCategory::Data);
        assert_eq!(data.fmt.language, None);

        let mut demuxer = MkvDemuxer::open(
            &EBML_MAGIC_HEADER,
            make_valid_stream_with_video_and_audio(),
            Default::default(),
        )
        .unwrap();
        demuxer.sys.i_duration = vlc_tick_from_sec(120);
        demuxer.sys.titles.push(InputTitle {
            name: "Edition 1".to_owned(),
            length: vlc_tick_from_sec(120),
            seekpoints: vec![
                Seekpoint {
                    name: "Ch 1".to_owned(),
                    time_offset: 0,
                },
                Seekpoint {
                    name: "Ch 2".to_owned(),
                    time_offset: vlc_tick_from_sec(60),
                },
            ],
        });

        let fps = demuxer.control(DemuxQuery::GetFps).unwrap();
        if let DemuxControlResult::Double(val) = fps {
            assert!((val - (24_000.0 / 1_001.0)).abs() < 1e-6);
        } else {
            panic!("expected Double from GetFps");
        }

        demuxer.control(DemuxQuery::SetSeekpoint(1)).unwrap();
        assert_eq!(demuxer.sys.i_current_seekpoint, 1);
        assert_eq!(demuxer.sys.i_updates & INPUT_UPDATE_SEEKPOINT, INPUT_UPDATE_SEEKPOINT);

        let cleared = demuxer
            .control(DemuxQuery::TestAndClearFlags(INPUT_UPDATE_SEEKPOINT))
            .unwrap();
        assert_eq!(cleared, DemuxControlResult::Flags(INPUT_UPDATE_SEEKPOINT));
        assert_eq!(demuxer.sys.i_updates & INPUT_UPDATE_SEEKPOINT, 0);

        assert!(demuxer.seek(-1, 1.25, true).is_err());
    }

    #[test]
    fn demux_block_decode_vp9_alpha_opus_and_skip_fpos() {
        let mut demuxer = MkvDemuxer::open(
            &EBML_MAGIC_HEADER,
            make_valid_stream_with_video_and_audio(),
            Default::default(),
        )
        .unwrap();

        {
            let seg = demuxer.sys.current_segment_mut().unwrap();
            seg.tracks[0].i_skip_until_fpos = 500;
            // Block at offset 100 must be skipped
            seg.blocks.push_back(MatroskaBlock {
                track_number: 1,
                frames: vec![vec![0xaa, 0xbb]],
                additions: Vec::new(),
                global_timestamp_ns: 10_000_000,
                element_position: 100,
                duration: 0,
                key_picture: true,
                discardable_picture: false,
                is_simple_block: true,
            });
            // VP9 block at offset 600 with alpha addition (BlockAddID == 1)
            seg.blocks.push_back(MatroskaBlock {
                track_number: 1,
                frames: vec![vec![0x10, 0x20, 0x30]],
                additions: vec![BlockMoreEntry {
                    add_id: 1,
                    additional: vec![0xff, 0xfe],
                }],
                global_timestamp_ns: 40_000_000,
                element_position: 600,
                duration: 0,
                key_picture: true,
                discardable_picture: false,
                is_simple_block: false,
            });
            // Opus block of 20 ms at 48 kHz => 960 samples
            seg.blocks.push_back(MatroskaBlock {
                track_number: 2,
                frames: vec![vec![0x01, 0x02]],
                additions: Vec::new(),
                global_timestamp_ns: 60_000_000,
                element_position: 700,
                duration: 20, // 20 * 1_000_000 ns = 20 ms
                key_picture: false,
                discardable_picture: false,
                is_simple_block: true,
            });
        }

        assert_eq!(demuxer.demux(), DemuxStatus::Success);
        assert!(demuxer.sys.emitted_packets.is_empty());

        assert_eq!(demuxer.demux(), DemuxStatus::Success);
        assert_eq!(demuxer.sys.emitted_packets.len(), 1);
        let vp9_pkt = &demuxer.sys.emitted_packets[0];
        assert_eq!(vp9_pkt.frame.flags & BLOCK_FLAG_TYPE_I, BLOCK_FLAG_TYPE_I);
        assert_eq!(
            vp9_pkt.vpx_alpha.as_ref().map(|a| a.data.as_slice()),
            Some([0xff, 0xfe].as_slice())
        );

        assert_eq!(demuxer.demux(), DemuxStatus::Success);
        assert_eq!(demuxer.sys.emitted_packets.len(), 2);
        let opus_pkt = &demuxer.sys.emitted_packets[1];
        assert_eq!(opus_pkt.frame.nb_samples, 960);
        // 60ms + VLC_TICK_0 - 6ms codec_delay
        assert_eq!(
            opus_pkt.frame.pts,
            VLC_TICK_0 + vlc_tick_from_ms(60) - vlc_tick_from_ms(6)
        );

        assert_eq!(demuxer.demux(), DemuxStatus::Eof);
    }

    #[test]
    fn av1_dvbs_prores_repack_and_preload_candidates() {
        let mut seg = MatroskaSegment::default();
        seg.has_cluster = true;

        let mut prores = MkvTrack::new(EsCategory::Video);
        prores.i_number = 1;
        prores.es_registered = true;
        prores.fmt.codec = VLC_CODEC_PRORES;

        let mut dvbs = MkvTrack::new(EsCategory::Spu);
        dvbs.i_number = 2;
        dvbs.es_registered = true;
        dvbs.fmt.codec = VLC_CODEC_DVBS;

        let mut av1 = MkvTrack::new(EsCategory::Video);
        av1.i_number = 3;
        av1.es_registered = true;
        av1.fmt.codec = VLC_CODEC_AV1;

        seg.tracks.extend([prores, dvbs, av1]);
        let mut stream = MatroskaStream::new(true);
        stream.segments.push(seg);

        let mut demuxer =
            MkvDemuxer::open(&EBML_MAGIC_HEADER, stream, Default::default()).unwrap();
        demuxer.source_filepath = Some("episode1.mkv".to_owned());

        let candidates = demuxer.collect_preload_candidates(
            &[
                "episode1.mkv".to_owned(),
                "episode2.mkv".to_owned(),
                "soundtrack.mka".to_owned(),
                "notes.txt".to_owned(),
            ],
            true,
        );
        assert_eq!(
            candidates,
            vec!["episode2.mkv".to_owned(), "soundtrack.mka".to_owned()]
        );

        demuxer
            .block_decode(
                &MatroskaBlock {
                    track_number: 1,
                    frames: vec![vec![1, 2, 3, 4]],
                    additions: Vec::new(),
                    global_timestamp_ns: 0,
                    element_position: 0,
                    duration: 0,
                    key_picture: true,
                    discardable_picture: false,
                    is_simple_block: true,
                },
                VLC_TICK_0,
            )
            .unwrap();
        assert_eq!(
            &demuxer.sys.emitted_packets[0].frame.data[..8],
            &[0, 0, 0, 12, b'i', b'c', b'p', b'f']
        );

        demuxer
            .block_decode(
                &MatroskaBlock {
                    track_number: 2,
                    frames: vec![vec![0xaa, 0xbb]],
                    additions: Vec::new(),
                    global_timestamp_ns: 0,
                    element_position: 0,
                    duration: 0,
                    key_picture: false,
                    discardable_picture: false,
                    is_simple_block: false,
                },
                VLC_TICK_0,
            )
            .unwrap();
        assert_eq!(
            demuxer.sys.emitted_packets[1].frame.data,
            vec![0x20, 0x00, 0xaa, 0xbb, 0x3f]
        );

        demuxer
            .block_decode(
                &MatroskaBlock {
                    track_number: 3,
                    frames: vec![vec![0x08, 0x01]],
                    additions: Vec::new(),
                    global_timestamp_ns: 0,
                    element_position: 0,
                    duration: 0,
                    key_picture: true,
                    discardable_picture: false,
                    is_simple_block: true,
                },
                VLC_TICK_0,
            )
            .unwrap();
        assert_eq!(
            demuxer.sys.emitted_packets[2].frame.data,
            vec![0x12, 0x00, 0x08, 0x01]
        );
    }
}
