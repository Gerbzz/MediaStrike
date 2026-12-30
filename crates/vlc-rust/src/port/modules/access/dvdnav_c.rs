//! Pure-Rust port of `videolan/vlc` `modules/access/dvdnav.c` (DVDnav input & demuxer).
//!
//! Upstream file: `modules/access/dvdnav.c`
//! Copyright (C) 2004-2009 VLC authors and VideoLAN
//! Authors: Laurent Aimar <fenrir@via.ecp.fr>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later), and subject to GNU General Public License v2.0 or later
//! (GPL-2.0-or-later) when linked with libdvdnav-compatible backends.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use crate::prelude::*;

/// Module option descriptions.
pub const ANGLE_TEXT: &str = "DVD angle";
pub const ANGLE_LONGTEXT: &str = "Default DVD angle.";
pub const MENU_TEXT: &str = "Start directly in menu";
pub const MENU_LONGTEXT: &str = "Start the DVD directly in the main menu. This will try to skip all the useless warning introductions.";
pub const LANGUAGE_DEFAULT: &str = "en";

/// Bit set by `dvdnav_get_active_spu_stream` when subtitles are hidden and only
/// forced captions should show.
pub const DVDNAV_SPU_HIDDEN: i32 = 0x80;

/// Two seamless VOBUs abut: one's `vobu_s_ptm` is the previous one's `vobu_e_ptm`,
/// give or take authoring rounding (90 ticks in 90 kHz = 1 ms).
pub const VOBU_PTM_SLACK: i64 = 90;

/// Tolerance before a new cell timestamp anchor is considered a jump backwards.
pub const PLAYTIME_TOLERANCE: VlcTick = vlc_tick_from_ms(100);

/// Whether libdvdnav's read-ahead cache is enabled by default.
pub const DVD_READ_CACHE: bool = !cfg!(target_os = "os2");

/// Private block flag marking cell discontinuity awaiting a valid DTS.
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 1 << 0;
pub const BLOCK_FLAG_CELL_DISCONTINUITY: u32 = 1 << 17;

/// Maximum time to wait for `es_out` to drain before resuming demux anyway.
pub const WAIT_EMPTY_TIMEOUT: VlcTick = vlc_tick_from_sec(2);

/// Standard DVD logical block size in bytes.
pub const DVD_VIDEO_LB_LEN: usize = 2048;

/// Number of entries in a DVD SPU color lookup table.
pub const VIDEO_PALETTE_CLUT_COUNT: usize = 16;

/// Number of MPEG-PS track slots (`0x00..0xff` + `0xbd00..0xbdff`).
pub const PS_TK_COUNT: usize = 512;

/// Base stream ID for DVD subpicture streams (`0xbd20`).
pub const PS_SPU_ID_OFFSET: u16 = 0xbd20;

/// DVD audio application mode for karaoke.
pub const DVD_AUDIO_APP_MODE_KARAOKE: u8 = 1;

/// DVD subpicture code extension for forced subtitles.
pub const DVD_SUBP_CODE_EXT_FORCED: u8 = 4;

/// Input title flags.
pub const INPUT_TITLE_MENU: u32 = 0x01;
pub const INPUT_TITLE_INTERACTIVE: u32 = 0x02;

/// Demux update flags.
pub const INPUT_UPDATE_TITLE: u32 = 0x01;
pub const INPUT_UPDATE_SEEKPOINT: u32 = 0x02;

/// Mouse left button mask.
pub const MOUSE_BUTTON_LEFT: u32 = 0;

/// DVD 90 kHz clock frequency.
pub const DVD_CLOCK_FREQ: i64 = 90_000;

/// Known audio code extension descriptions (ETSI / DVD spec).
pub const DVD_AUDIO_CODE_EXT: [&str; 5] = [
    "",
    "Normal",
    "Visually impaired",
    "Director's comments",
    "Alternate director's comments",
];

/// Known subpicture code extension descriptions.
pub const DVD_SPU_CODE_EXT: [&str; 10] = [
    "",
    "Normal",
    "Large",
    "Children",
    "",
    "Closed captions",
    "Large closed captions",
    "Children closed captions",
    "",
    "Forced",
];

/// Converts a 90 kHz DVD timestamp into a `VlcTick` anchored at `VLC_TICK_0`.
#[inline]
pub const fn from_scale(ts_90k: i64) -> VlcTick {
    VLC_TICK_0 + from_scale_nz(ts_90k)
}

/// Converts a 90 kHz duration or relative timestamp into a `VlcTick` duration.
#[inline]
pub const fn from_scale_nz(ts_90k: i64) -> VlcTick {
    (ts_90k.saturating_mul(CLOCK_FREQ)) / DVD_CLOCK_FREQ
}

/// Converts a `VlcTick` duration into 90 kHz DVD ticks.
#[inline]
pub const fn to_scale_nz(tick: VlcTick) -> i64 {
    (tick.saturating_mul(DVD_CLOCK_FREQ)) / CLOCK_FREQ
}

/// DVD menu domain identifiers matching `DVDMenuID_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DvdMenuId {
    Escape,
    Root,
    Title,
    Part,
    Subpicture,
    Audio,
    Angle,
}

/// Mapping between `DvdMenuId` and VLC seekpoint names.
pub const MENUS_ID_MAPPING: [(DvdMenuId, &str); 7] = [
    (DvdMenuId::Escape, "Resume"),
    (DvdMenuId::Root, "Root"),
    (DvdMenuId::Title, "Title"),
    (DvdMenuId::Part, "Chapter"),
    (DvdMenuId::Subpicture, "Subtitle"),
    (DvdMenuId::Audio, "Audio"),
    (DvdMenuId::Angle, "Angle"),
];

/// Maps a `DvdMenuId` to its seekpoint index in title 0.
pub fn menu_id_to_seekpoint(menuid: DvdMenuId) -> VlcResult<usize> {
    MENUS_ID_MAPPING
        .iter()
        .position(|&(id, _)| id == menuid)
        .ok_or_else(|| VlcError::Generic("unknown DVD menu id".to_string()))
}

/// Maps a raw integer menu id from libdvdnav cell change events to `DvdMenuId`.
pub fn menu_id_from_i32(raw: i32) -> Option<DvdMenuId> {
    match raw {
        0 => Some(DvdMenuId::Escape),
        2 => Some(DvdMenuId::Title),
        3 => Some(DvdMenuId::Root),
        4 => Some(DvdMenuId::Subpicture),
        5 => Some(DvdMenuId::Audio),
        6 => Some(DvdMenuId::Angle),
        7 => Some(DvdMenuId::Part),
        _ => None,
    }
}

/// Maps a seekpoint index in title 0 to a `DvdMenuId`.
pub fn seekpoint_to_menu_id(seekpoint: usize) -> VlcResult<DvdMenuId> {
    MENUS_ID_MAPPING
        .get(seekpoint)
        .map(|&(id, _)| id)
        .ok_or_else(|| VlcError::Generic("seekpoint out of menu bounds".to_string()))
}

/// Disc/item type reported by `DEMUX_GET_TYPE`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ItemType {
    Disc,
}

/// Demuxer step status mirroring `VLC_DEMUXER_*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStepStatus {
    Success,
    Eof,
    Error,
}

/// Seekpoint metadata within a DVD title.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Seekpoint {
    pub name: Option<String>,
    pub time_offset: VlcTick,
}

/// Title metadata returned by `DEMUX_GET_TITLE_INFO`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputTitle {
    pub flags: u32,
    pub name: Option<String>,
    pub length: VlcTick,
    pub seekpoints: Vec<Seekpoint>,
}

/// Elementary stream descriptor created by `ESNew`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub language: Option<String>,
    pub description: Option<String>,
    pub sar: VlcRational,
    pub spu_has_palette: bool,
    pub spu_palette: [u32; VIDEO_PALETTE_CLUT_COUNT],
    pub spu_forced: bool,
}

/// Track state slot (`ps_track_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PsTrack {
    pub configured: bool,
    pub fmt: EsFormat,
    pub es_id: Option<usize>,
    pub skip: usize,
    pub next_block_flags: u32,
}

/// SPU highlight overlay sent via `ES_OUT_SPU_SET_HIGHLIGHT`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct SpuHighlight {
    pub x_start: u16,
    pub x_end: u16,
    pub y_start: u16,
    pub y_end: u16,
    /// `[entry][0=Y, 1=U/Cr?, 2=V/Cb?, 3=Alpha]` mirroring `vlc_spu_highlight_t`.
    pub palette: [[u8; 4]; 4],
}

/// DVD PCI general info (`pci_gi_t`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct PciGi {
    pub vobu_s_ptm: u32,
    pub vobu_e_ptm: u32,
    pub vobu_se_e_ptm: u32,
}

/// DVD PCI highlight general info (`hl_gi_t`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct PciHlGi {
    pub btn_ns: u16,
}

/// DVD PCI highlight container (`hli_t`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct PciHli {
    pub hl_gi: PciHlGi,
}

/// DVD Presentation Control Information (`pci_t`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct PciInfo {
    pub pci_gi: PciGi,
    pub hli: PciHli,
}

/// DVD DSI general info (`dsi_gi_t`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct DsiGi {
    pub vobu_ea: u32,
    pub vobu_1stref_ea: u32,
    pub vobu_2ndref_ea: u32,
    pub vobu_3rdref_ea: u32,
}

/// DVD Data Search Information (`dsi_t`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct DsiInfo {
    pub dsi_gi: DsiGi,
}

/// Button highlight area from `dvdnav_get_highlight_area`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct DvdHighlightArea {
    pub sx: u16,
    pub ex: u16,
    pub sy: u16,
    pub ey: u16,
    pub palette: u32,
}

/// Audio stream attributes (`audio_attr_t`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct AudioAttr {
    pub application_mode: u8,
    pub code_extension: u8,
    pub karaoke_channel_assignment: u8,
    pub karaoke_version: u8,
    pub karaoke_mode: u8,
}

/// Subpicture stream attributes (`subp_attr_t`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct SubpAttr {
    pub code_extension: u8,
}

/// Events produced by `dvdnav_get_next_block` / `dvdnav_get_next_cache_block`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DvdNavEvent {
    BlockOk(Vec<u8>),
    Nop,
    StillFrame { length: u8 },
    SpuClutChange([u32; VIDEO_PALETTE_CLUT_COUNT]),
    SpuStreamChange {
        physical_wide: i32,
        physical_letterbox: i32,
        physical_pan_scan: i32,
    },
    AudioStreamChange {
        physical: i32,
    },
    VtsChange {
        new_vts_n: i32,
        new_domain: i32,
    },
    CellChange {
        cell_n: i32,
        pg_n: i32,
        cell_length: i64,
        pg_length: i64,
        pgc_length: i64,
        cell_start: i64,
        pg_start: i64,
    },
    NavPacket(Vec<u8>),
    Stop,
    Highlight {
        display: i32,
        button_n: i32,
    },
    HopChannel,
    Wait,
    Unknown(i32),
}

/// Mouse pointer state (`vlc_mouse_t`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct MouseState {
    pub x: i32,
    pub y: i32,
    pub pressed_mask: u32,
}

impl MouseState {
    pub fn has_moved(&self, new_state: &Self) -> bool {
        self.x != new_state.x || self.y != new_state.y
    }

    pub fn has_pressed(&self, new_state: &Self, button: u32) -> bool {
        let bit = 1u32 << button;
        (self.pressed_mask & bit) == 0 && (new_state.pressed_mask & bit) != 0
    }
}

/// Configuration options for opening the DVDnav demuxer.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvdNavConfig {
    pub angle: i32,
    pub start_in_menu: bool,
    pub readahead: bool,
    pub menu_language: String,
    pub audio_language: String,
    pub sub_language: String,
    pub disc_caching_ms: i64,
}

impl Default for DvdNavConfig {
    fn default() -> Self {
        Self {
            angle: 1,
            start_in_menu: true,
            readahead: DVD_READ_CACHE,
            menu_language: LANGUAGE_DEFAULT.to_string(),
            audio_language: LANGUAGE_DEFAULT.to_string(),
            sub_language: LANGUAGE_DEFAULT.to_string(),
            disc_caching_ms: 300,
        }
    }
}

/// Abstract DVDnav library backend (decoupled from C FFI).
pub trait DvdNavBackend {
    fn set_readahead_flag(&mut self, enabled: bool) -> VlcResult<()>;
    fn set_pgc_positioning_flag(&mut self, enabled: bool) -> VlcResult<()>;
    fn menu_language_select(&mut self, code: &str) -> VlcResult<()>;
    fn audio_language_select(&mut self, code: &str) -> VlcResult<()>;
    fn spu_language_select(&mut self, code: &str) -> VlcResult<()>;
    fn title_play(&mut self, title: i32) -> VlcResult<()>;
    fn part_play(&mut self, title: i32, part: i32) -> VlcResult<()>;
    fn menu_call(&mut self, menu: DvdMenuId) -> VlcResult<()>;
    fn get_next_block(&mut self, readahead: bool) -> VlcResult<DvdNavEvent>;
    fn get_current_nav_pci(&self) -> Option<PciInfo>;
    fn get_current_nav_dsi(&self) -> Option<DsiInfo>;
    fn get_position(&self) -> VlcResult<(u32, u32)>;
    fn sector_search(&mut self, offset: u32) -> VlcResult<()>;
    fn jump_to_sector_by_time(&mut self, time_90k: u64) -> VlcResult<()>;
    fn get_current_time(&self) -> i64;
    fn get_title_string(&self) -> Option<String>;
    fn button_activate(&mut self, pci: &PciInfo) -> VlcResult<()>;
    fn upper_button_select(&mut self, pci: &PciInfo) -> VlcResult<()>;
    fn lower_button_select(&mut self, pci: &PciInfo) -> VlcResult<()>;
    fn left_button_select(&mut self, pci: &PciInfo) -> VlcResult<()>;
    fn right_button_select(&mut self, pci: &PciInfo) -> VlcResult<()>;
    fn mouse_select(&mut self, pci: Option<&PciInfo>, x: i32, y: i32);
    fn mouse_activate(&mut self, pci: Option<&PciInfo>, x: i32, y: i32);
    fn still_skip(&mut self);
    fn wait_skip(&mut self);
    fn get_number_of_titles(&self) -> i32;
    fn describe_title_chapters(&self, title: i32) -> (Vec<u64>, u64);
    fn current_title_info(&self) -> VlcResult<(i32, i32)>;
    fn get_current_highlight(&self) -> VlcResult<i32>;
    fn get_highlight_area(
        &self,
        pci: &PciInfo,
        button: i32,
        mode: bool,
    ) -> VlcResult<DvdHighlightArea>;
    fn get_active_spu_stream(&self) -> i32;
    fn get_active_audio_stream(&self) -> i32;
    fn spu_stream_to_lang(&self, stream: i32) -> u16;
    fn audio_stream_to_lang(&self, stream: i32) -> u16;
    fn get_audio_logical_stream(&self, audio_num: u8) -> i32;
    fn get_audio_attr(&self, audio_num: i32) -> VlcResult<AudioAttr>;
    fn get_spu_attr(&self, spu_num: i32) -> VlcResult<SubpAttr>;
    fn get_video_resolution(&self) -> VlcResult<(u32, u32)>;
    fn get_video_aspect(&self) -> i32;
    fn err_to_string(&self) -> &str;
}

/// Abstract ES output sink mirroring `es_out_t` + `timestamps_filter_es_out`.
pub trait EsOutSink {
    fn add(&mut self, fmt: &EsFormat) -> Option<usize>;
    fn del(&mut self, es_id: usize);
    fn send(&mut self, es_id: usize, frame: VlcFrame);
    fn set_pcr(&mut self, pcr: VlcTick);
    fn reset_pcr(&mut self);
    fn drain(&mut self) -> VlcResult<()>;
    fn is_empty(&self) -> bool;
    fn set_es(&mut self, es_id: usize);
    fn set_es_state(&mut self, es_id: usize, enabled: bool);
    fn set_spu_highlight(&mut self, es_id: usize, hl: Option<&SpuHighlight>) -> VlcResult<()>;
}

/// Control queries mirroring `demux_query_e` handled in `Control()`.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxQuery {
    SetPosition(f64),
    GetPosition,
    GetLength,
    GetTime,
    SetTime(VlcTick),
    CanPause,
    CanSeek,
    CanControlPace,
    SetPauseState(bool),
    GetTitleInfo,
    SetTitle(i32),
    SetSeekpoint(i32),
    TestAndClearFlags(u32),
    GetTitle,
    GetSeekpoint,
    GetPtsDelay,
    GetMeta,
    NavActivate,
    NavUp,
    NavDown,
    NavLeft,
    NavRight,
    NavMenu,
    GetType,
}

/// Responses from `DvdNavDemuxer::control()`.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxReply {
    Ack,
    Position(f64),
    Tick(VlcTick),
    Bool(bool),
    TitleInfo {
        titles: Vec<InputTitle>,
        title_offset: i32,
        chapter_offset: i32,
    },
    Flags(u32),
    Index(i32),
    Meta(VlcMeta),
    ItemType(ItemType),
}

/// Still-frame state (`demux_sys_t::still`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct StillState {
    pub created: bool,
    pub enabled: bool,
    pub infinite: bool,
    pub scheduled_deadline: Option<VlcTick>,
}

/// Highlight pending state (`demux_sys_t::highlight`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct HighlightState {
    pub pending: bool,
    pub from_user: bool,
}

/// Reference timestamps of the current cell (`demux_sys_t::cell_ts`).
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct CellTimestamps {
    pub dvd: VlcTick,
    pub ps: VlcTick,
}

impl Default for CellTimestamps {
    fn default() -> Self {
        Self {
            dvd: VLC_TICK_INVALID,
            ps: VLC_TICK_INVALID,
        }
    }
}

/// Pure-Rust state machine for VLC's `dvdnav` access_demux/demux module.
pub struct DvdNavDemuxer<B: DvdNavBackend, E: EsOutSink> {
    pub dvdnav: B,
    pub es_out: E,
    pub config: DvdNavConfig,

    pub reset_pcr: bool,
    pub readahead: bool,
    pub wait_empty: bool,
    pub wait_start: VlcTick,
    pub es_drained: bool,

    pub still_show: bool,
    pub show_title: i32,
    pub show_done: bool,
    pub step_part: i32,
    pub cell_length: VlcTick,

    pub still: StillState,
    pub tk: Vec<PsTrack>,
    pub mux_rate: i32,
    pub spu_es: Option<usize>,

    pub clut: [u32; VIDEO_PALETTE_CLUT_COUNT],
    pub spu_change: bool,
    pub highlight: HighlightState,
    pub sar: VlcRational,

    pub titles: Vec<InputTitle>,
    pub cur_title: i32,
    pub cur_seekpoint: i32,
    pub updates: u32,

    pub pgc_length: VlcTick,
    pub vobu_index: i32,
    pub vobu_flush: i32,

    pub cell_ts: CellTimestamps,
    pub vobu_e_ptm: u32,
    pub has_vobu_e_ptm: bool,
    pub last_pcr: VlcTick,

    pub old_mouse: Option<MouseState>,
    pub warnings: Vec<String>,
}

impl<B: DvdNavBackend, E: EsOutSink> DvdNavDemuxer<B, E> {
    /// Opens and initializes a `DvdNavDemuxer` matching `CommonOpen()`.
    pub fn open(mut dvdnav: B, es_out: E, mut config: DvdNavConfig) -> VlcResult<Self> {
        let _ = dvdnav.set_readahead_flag(config.readahead);
        let _ = dvdnav.set_pgc_positioning_flag(true);

        let menu_code = extract_language_code(Some(&config.menu_language));
        if dvdnav.menu_language_select(&menu_code).is_err() && menu_code != LANGUAGE_DEFAULT {
            let _ = dvdnav.menu_language_select(LANGUAGE_DEFAULT);
        }

        let audio_code = extract_language_code(Some(&config.audio_language));
        if dvdnav.audio_language_select(&audio_code).is_err() && audio_code != LANGUAGE_DEFAULT {
            let _ = dvdnav.audio_language_select(LANGUAGE_DEFAULT);
        }

        let sub_code = extract_language_code(Some(&config.sub_language));
        if dvdnav.spu_language_select(&sub_code).is_err() && sub_code != LANGUAGE_DEFAULT {
            let _ = dvdnav.spu_language_select(LANGUAGE_DEFAULT);
        }

        if config.angle <= 0 {
            config.angle = 1;
        }

        let mut demuxer = Self {
            dvdnav,
            es_out,
            readahead: config.readahead,
            config,
            reset_pcr: false,
            wait_empty: false,
            wait_start: VLC_TICK_INVALID,
            es_drained: false,
            still_show: false,
            show_title: -1,
            show_done: false,
            step_part: 0,
            cell_length: 0,
            still: StillState {
                created: true,
                enabled: false,
                infinite: false,
                scheduled_deadline: None,
            },
            tk: vec![PsTrack::default(); PS_TK_COUNT],
            mux_rate: 0,
            spu_es: None,
            clut: [0; VIDEO_PALETTE_CLUT_COUNT],
            spu_change: false,
            highlight: HighlightState::default(),
            sar: VlcRational { num: 0, den: 0 },
            titles: Vec::new(),
            cur_title: 0,
            cur_seekpoint: 0,
            updates: 0,
            pgc_length: 0,
            vobu_index: 0,
            vobu_flush: 0,
            cell_ts: CellTimestamps::default(),
            vobu_e_ptm: 0,
            has_vobu_e_ptm: false,
            last_pcr: VLC_TICK_INVALID,
            old_mouse: None,
            warnings: Vec::new(),
        };

        demuxer.demux_titles();

        if demuxer.config.start_in_menu {
            if demuxer.dvdnav.title_play(1).is_err() {
                return Err(VlcError::Generic(
                    "VLC cannot set the DVD's title. It possibly cannot decrypt the entire disc."
                        .to_string(),
                ));
            }
            if let Ok((title, sp)) = call_root_title_menu(&mut demuxer.dvdnav) {
                demuxer.cur_title = title;
                demuxer.cur_seekpoint = sp as i32;
            } else {
                demuxer.warnings.push("cannot go to dvd menu".to_string());
            }
        }

        Ok(demuxer)
    }

    /// Closes the demuxer and cleans up registered elementary streams.
    pub fn close(mut self) {
        self.still.scheduled_deadline = None;
        for tk in &mut self.tk {
            if tk.configured {
                if let Some(es_id) = tk.es_id.take() {
                    self.es_out.del(es_id);
                }
                tk.configured = false;
            }
        }
        self.titles.clear();
    }

    /// Returns true if waiting for `es_out` drain has timed out.
    pub fn wait_empty_timeout(&mut self, now: VlcTick) -> bool {
        if self.wait_start == VLC_TICK_INVALID {
            self.wait_start = now;
        }
        now.saturating_sub(self.wait_start) > WAIT_EMPTY_TIMEOUT
    }

    /// Drains `es_out` at most once before new data arrives.
    pub fn es_out_drain_once(&mut self) -> VlcResult<()> {
        if self.es_drained {
            return Ok(());
        }
        self.es_out.drain()?;
        self.es_drained = true;
        Ok(())
    }

    /// Resets cell reference timestamps and previous VOBU anchor.
    pub fn cell_ts_reset(&mut self) {
        self.cell_ts = CellTimestamps::default();
        self.has_vobu_e_ptm = false;
        self.last_pcr = VLC_TICK_INVALID;
    }

    /// Resets PCR and cell timestamp anchors.
    pub fn reset_pcr_now(&mut self) {
        self.cell_ts_reset();
        self.es_out.reset_pcr();
    }

    /// Cancels still timer without skipping the still on libdvdnav.
    pub fn still_reset(&mut self) {
        self.still.scheduled_deadline = None;
        self.still.enabled = false;
        self.wait_empty = false;
        self.wait_start = VLC_TICK_INVALID;
    }

    /// Ends an active still and calls `dvdnav_still_skip`.
    pub fn still_end(&mut self) {
        if self.still.enabled {
            self.still.scheduled_deadline = None;
            self.still.enabled = false;
            self.dvdnav.still_skip();
            self.wait_empty = false;
            self.wait_start = VLC_TICK_INVALID;
        }
    }

    /// Fires a scheduled still timer if `now >= deadline`.
    pub fn poll_still_timer(&mut self, now: VlcTick) {
        if let Some(deadline) = self.still.scheduled_deadline {
            if now >= deadline {
                self.still.scheduled_deadline = None;
                if self.still.enabled {
                    self.still.enabled = false;
                    self.dvdnav.still_skip();
                }
            }
        }
    }

    /// Skips an endless still when no menu buttons exist.
    pub fn still_skip_if_no_buttons(&mut self) -> bool {
        let pci = self.dvdnav.get_current_nav_pci();
        let no_buttons = pci.map_or(true, |p| p.hli.hl_gi.btn_ns == 0);
        let skip = self.still.enabled && self.still.infinite && no_buttons;
        if skip {
            self.still.scheduled_deadline = None;
            self.still.enabled = false;
            self.dvdnav.still_skip();
            self.wait_empty = false;
            self.wait_start = VLC_TICK_INVALID;
        }
        skip
    }

    /// Steps between slides of a still show (`dir > 0` forward, `dir < 0` back).
    pub fn still_step(&mut self, dir: i32) -> bool {
        let pci = self.dvdnav.get_current_nav_pci();
        if self.cur_title <= 0 || self.cur_title != self.show_title {
            return false;
        }
        if pci.is_some_and(|p| p.hli.hl_gi.btn_ns > 0) {
            return false;
        }

        let shown = self.cur_seekpoint + 1;
        if dir > 0 && self.still.enabled {
            self.still_end();
            self.step_part = shown + 1;
            return true;
        }

        let mut base = if self.step_part > 0 {
            self.step_part
        } else {
            shown
        };
        if dir < 0 && base > shown {
            base = shown;
        }
        let part = (base + if dir > 0 { 1 } else { -1 }).max(1);

        let in_still = self.still.enabled;
        self.still_reset();
        if self.dvdnav.part_play(self.cur_title, part).is_err() {
            if !in_still {
                self.still_show = false;
                self.show_done = true;
                self.step_part = 0;
            }
        } else {
            self.show_done = false;
            self.step_part = part;
        }
        true
    }

    /// Clears transient state on random-access seek/jump.
    pub fn random_access_cleanup(&mut self) {
        self.highlight.pending = false;
    }

    /// Forces still images to display by draining `es_out`.
    pub fn demux_force_still(&mut self) {
        if self.es_out_drain_once().is_ok() {
            self.wait_empty = true;
        }
    }

    /// Executes a `DEMUX_*` control query mirroring `Control()`.
    pub fn control(&mut self, query: DemuxQuery) -> VlcResult<DemuxReply> {
        match query {
            DemuxQuery::GetPosition => {
                let (pos, len) = self.dvdnav.get_position()?;
                if len == 0 {
                    return Err(VlcError::Generic("zero dvdnav length".to_string()));
                }
                let f = if self.still_show {
                    1.0
                } else {
                    pos as f64 / len as f64
                };
                Ok(DemuxReply::Position(f))
            }
            DemuxQuery::SetPosition(f) => {
                let (_, len) = self.dvdnav.get_position()?;
                if len == 0 {
                    return Err(VlcError::Generic("zero dvdnav length".to_string()));
                }
                if self.still_show {
                    return Ok(DemuxReply::Ack);
                }
                self.still_reset();
                if self.pgc_length > 0 {
                    let target_tick = (f * self.pgc_length as f64) as VlcTick;
                    let target_90k = to_scale_nz(target_tick).max(0) as u64;
                    if self.dvdnav.jump_to_sector_by_time(target_90k).is_ok() {
                        return Ok(DemuxReply::Ack);
                    }
                }
                let pos = (f * len as f64) as u32;
                if self.dvdnav.sector_search(pos).is_ok() {
                    return Ok(DemuxReply::Ack);
                }
                self.random_access_cleanup();
                Err(VlcError::Generic("set position failed".to_string()))
            }
            DemuxQuery::GetLength => {
                let (_, len) = self.dvdnav.get_position()?;
                if len == 0 {
                    return Err(VlcError::Generic("zero dvdnav length".to_string()));
                }
                if self.still_show && self.cell_length > 0 {
                    return Ok(DemuxReply::Tick(self.cell_length));
                }
                if self.pgc_length > 0 {
                    return Ok(DemuxReply::Tick(self.pgc_length));
                }
                Err(VlcError::Generic("unknown length".to_string()))
            }
            DemuxQuery::GetTime => {
                if self.still_show && self.cell_length > 0 {
                    return Ok(DemuxReply::Tick(self.cell_length));
                }
                if self.pgc_length > 0 {
                    let cur = from_scale_nz(self.dvdnav.get_current_time());
                    return Ok(DemuxReply::Tick(cur));
                }
                Err(VlcError::Generic("unknown time".to_string()))
            }
            DemuxQuery::SetTime(time) => {
                if self.still_show {
                    return Ok(DemuxReply::Ack);
                }
                self.still_reset();
                let target_90k = to_scale_nz(time).max(0) as u64;
                self.dvdnav.jump_to_sector_by_time(target_90k)?;
                Ok(DemuxReply::Ack)
            }
            DemuxQuery::CanPause | DemuxQuery::CanSeek | DemuxQuery::CanControlPace => {
                Ok(DemuxReply::Bool(true))
            }
            DemuxQuery::SetPauseState(pause) => {
                if pause && self.still_show && self.still_step(1) {
                    return Err(VlcError::Generic("stepped still show".to_string()));
                }
                if self.still_skip_if_no_buttons() && pause {
                    return Err(VlcError::Generic("skipped button-less still".to_string()));
                }
                Ok(DemuxReply::Ack)
            }
            DemuxQuery::GetTitleInfo => Ok(DemuxReply::TitleInfo {
                titles: self.titles.clone(),
                title_offset: 0,
                chapter_offset: 1,
            }),
            DemuxQuery::SetTitle(title) => {
                if title == 0 {
                    self.dvdnav.menu_call(DvdMenuId::Root)?;
                } else {
                    self.still_reset();
                    self.dvdnav.title_play(title)?;
                }
                self.updates |= INPUT_UPDATE_TITLE | INPUT_UPDATE_SEEKPOINT;
                self.cur_title = title;
                if title != 0 {
                    self.cur_seekpoint = 0;
                } else if let Ok(sp) = menu_id_to_seekpoint(DvdMenuId::Root) {
                    self.cur_seekpoint = sp as i32;
                }
                self.random_access_cleanup();
                Ok(DemuxReply::Ack)
            }
            DemuxQuery::SetSeekpoint(sp) => {
                if self.cur_title == 0 {
                    let menuid = seekpoint_to_menu_id(sp.max(0) as usize)?;
                    self.dvdnav.menu_call(menuid)?;
                } else {
                    self.still_reset();
                    self.dvdnav.part_play(self.cur_title, sp + 1)?;
                }
                self.updates |= INPUT_UPDATE_SEEKPOINT;
                self.cur_seekpoint = sp;
                self.random_access_cleanup();
                Ok(DemuxReply::Ack)
            }
            DemuxQuery::TestAndClearFlags(mask) => {
                let out = mask & self.updates;
                self.updates &= !out;
                Ok(DemuxReply::Flags(out))
            }
            DemuxQuery::GetTitle => Ok(DemuxReply::Index(self.cur_title)),
            DemuxQuery::GetSeekpoint => Ok(DemuxReply::Index(self.cur_seekpoint)),
            DemuxQuery::GetPtsDelay => {
                Ok(DemuxReply::Tick(vlc_tick_from_ms(self.config.disc_caching_ms)))
            }
            DemuxQuery::GetMeta => {
                if let Some(title_name) = self.dvdnav.get_title_string() {
                    if !title_name.is_empty() {
                        let mut meta = VlcMeta::new();
                        meta.set("title", title_name);
                        return Ok(DemuxReply::Meta(meta));
                    }
                }
                Err(VlcError::Generic("no valid title string".to_string()))
            }
            DemuxQuery::NavActivate => {
                if self.still_step(1) || self.still_skip_if_no_buttons() {
                    return Ok(DemuxReply::Ack);
                }
                let pci = self
                    .dvdnav
                    .get_current_nav_pci()
                    .ok_or_else(|| VlcError::Generic("missing nav PCI".to_string()))?;
                self.dvdnav.button_activate(&pci)?;
                self.button_update(true);
                Ok(DemuxReply::Ack)
            }
            DemuxQuery::NavUp => {
                let pci = self
                    .dvdnav
                    .get_current_nav_pci()
                    .ok_or_else(|| VlcError::Generic("missing nav PCI".to_string()))?;
                self.dvdnav.upper_button_select(&pci)?;
                Ok(DemuxReply::Ack)
            }
            DemuxQuery::NavDown => {
                let pci = self
                    .dvdnav
                    .get_current_nav_pci()
                    .ok_or_else(|| VlcError::Generic("missing nav PCI".to_string()))?;
                self.dvdnav.lower_button_select(&pci)?;
                Ok(DemuxReply::Ack)
            }
            DemuxQuery::NavLeft => {
                if self.still_step(-1) {
                    return Ok(DemuxReply::Ack);
                }
                let pci = self
                    .dvdnav
                    .get_current_nav_pci()
                    .ok_or_else(|| VlcError::Generic("missing nav PCI".to_string()))?;
                self.dvdnav.left_button_select(&pci)?;
                Ok(DemuxReply::Ack)
            }
            DemuxQuery::NavRight => {
                if self.still_step(1) {
                    return Ok(DemuxReply::Ack);
                }
                let pci = self
                    .dvdnav
                    .get_current_nav_pci()
                    .ok_or_else(|| VlcError::Generic("missing nav PCI".to_string()))?;
                self.dvdnav.right_button_select(&pci)?;
                Ok(DemuxReply::Ack)
            }
            DemuxQuery::NavMenu => {
                let (title, sp) = call_root_title_menu(&mut self.dvdnav)?;
                self.cur_title = title;
                self.cur_seekpoint = sp as i32;
                self.updates |= INPUT_UPDATE_TITLE | INPUT_UPDATE_SEEKPOINT;
                Ok(DemuxReply::Ack)
            }
            DemuxQuery::GetType => Ok(DemuxReply::ItemType(ItemType::Disc)),
        }
    }

    /// Processes a single DVDnav step mirroring `Demux()`.
    pub fn demux_step(&mut self, now: VlcTick) -> DemuxStepStatus {
        self.poll_still_timer(now);

        if self.wait_empty {
            let empty = self.es_out.is_empty();
            if !empty && !self.wait_empty_timeout(now) {
                return DemuxStepStatus::Success;
            }
            if !empty {
                self.warnings
                    .push("es_out not drained, resuming demux".to_string());
            }
            self.wait_start = VLC_TICK_INVALID;
            self.wait_empty = false;
            self.reset_pcr = true;
        }

        let event = match self.dvdnav.get_next_block(self.readahead) {
            Ok(ev) => ev,
            Err(_) => {
                if self.cur_title == 0 {
                    return if self.control(DemuxQuery::SetTitle(1)).is_ok() {
                        DemuxStepStatus::Success
                    } else {
                        DemuxStepStatus::Error
                    };
                }
                return DemuxStepStatus::Error;
            }
        };

        if self.highlight.pending {
            self.button_update(self.highlight.from_user);
        }

        match event {
            DvdNavEvent::BlockOk(packet) => {
                self.still_reset();
                if self.reset_pcr {
                    self.reset_pcr_now();
                    self.reset_pcr = false;
                }
                let _ = self.demux_block(&packet);
                if self.vobu_index > 0 {
                    if self.vobu_flush == self.vobu_index {
                        self.demux_force_still();
                    }
                    self.vobu_index += 1;
                }
            }
            DvdNavEvent::Nop => {}
            DvdNavEvent::StillFrame { length } => {
                let mut still_init = false;
                if !self.still.enabled {
                    let pci = self.dvdnav.get_current_nav_pci();
                    self.still.infinite = length == 0xff;
                    if self.still.infinite
                        && self.cur_title > 0
                        && pci.is_none_or(|p| p.hli.hl_gi.btn_ns == 0)
                    {
                        self.still_show = true;
                        self.show_title = self.cur_title;
                        self.show_done = false;
                    }
                    self.still.enabled = true;
                    if length != 0xff && self.still.created {
                        self.still.scheduled_deadline =
                            Some(now.saturating_add(vlc_tick_from_sec(length as i64)));
                    }
                    still_init = true;
                }
                if still_init {
                    self.demux_force_still();
                }
            }
            DvdNavEvent::SpuClutChange(clut) => {
                self.clut = clut;
                for i in 0..0x1f {
                    if self.dvdnav.spu_stream_to_lang(i) != 0xffff {
                        self.es_new(PS_SPU_ID_OFFSET + i as u16);
                    }
                }
            }
            DvdNavEvent::SpuStreamChange { .. } => {
                self.es_subtitle_update();
                self.spu_change = true;
                for i in 0..0x1f {
                    if self.dvdnav.spu_stream_to_lang(i) != 0xffff {
                        self.es_new(PS_SPU_ID_OFFSET + i as u16);
                    }
                }
            }
            DvdNavEvent::AudioStreamChange { .. } => {}
            DvdNavEvent::VtsChange { .. } => {
                self.still_show = false;
                self.show_done = false;
                self.step_part = 0;

                for tk in &mut self.tk {
                    if tk.configured {
                        if let Some(es_id) = tk.es_id.take() {
                            if Some(es_id) == self.spu_es {
                                self.spu_es = None;
                                self.highlight.pending = false;
                            }
                            self.es_out.del(es_id);
                        }
                        tk.configured = false;
                    }
                }

                self.reset_pcr_now();

                let (width, height) = self.dvdnav.get_video_resolution().unwrap_or((0, 0));
                self.sar = match self.dvdnav.get_video_aspect() {
                    0 => VlcRational::new(4 * height, 3 * width),
                    3 => VlcRational::new(16 * height, 9 * width),
                    _ => VlcRational::new(0, 0),
                };

                if let Ok((title, _part)) = self.dvdnav.current_title_info() {
                    if title >= 0 && (title as usize) < self.titles.len() && self.cur_title != title
                    {
                        self.updates |= INPUT_UPDATE_TITLE;
                        self.cur_title = title;
                    }
                }
            }
            DvdNavEvent::CellChange {
                cell_length,
                pgc_length,
                ..
            } => {
                self.pgc_length = from_scale_nz(pgc_length);
                self.cell_length = from_scale_nz(cell_length);
                self.vobu_index = 0;
                self.vobu_flush = 0;

                if let Ok((nav_title, nav_part)) = self.dvdnav.current_title_info() {
                    let prev_title = self.cur_title;
                    let prev_sp = self.cur_seekpoint;
                    if nav_title > 0 && (nav_title as usize) < self.titles.len() {
                        self.cur_title = nav_title;
                        let max_sp = self.titles[nav_title as usize].seekpoints.len() as i32;
                        if nav_part > 0 && nav_part <= max_sp {
                            self.cur_seekpoint = nav_part - 1;
                        } else {
                            self.cur_seekpoint = 0;
                        }
                        if self.cur_title == self.show_title && !self.show_done {
                            self.still_show = true;
                        }
                        self.step_part = 0;
                    } else if nav_title == 0 {
                        self.still_show = false;
                        self.show_done = false;
                        self.step_part = 0;
                        let mapped_sp = menu_id_from_i32(nav_part)
                            .and_then(|menuid| menu_id_to_seekpoint(menuid).ok());
                        if let Some(sp) = mapped_sp {
                            self.cur_title = 0;
                            self.cur_seekpoint = sp as i32;
                        } else {
                            self.cur_seekpoint = 0;
                        }
                    }
                    if prev_title != self.cur_title {
                        self.updates |= INPUT_UPDATE_TITLE;
                    }
                    if prev_sp != self.cur_seekpoint {
                        self.updates |= INPUT_UPDATE_SEEKPOINT;
                    }
                }
            }
            DvdNavEvent::NavPacket(packet) => {
                self.vobu_index = 1;
                self.vobu_flush = 0;
                if let Some(pci) = self.dvdnav.get_current_nav_pci() {
                    let gi = pci.pci_gi;
                    let has_ptm = gi.vobu_s_ptm != 0 || gi.vobu_e_ptm != 0;
                    if has_ptm {
                        let continuous = self.has_vobu_e_ptm
                            && (gi.vobu_s_ptm as i64 - self.vobu_e_ptm as i64).abs()
                                <= VOBU_PTM_SLACK;
                        if !continuous {
                            self.cell_ts = CellTimestamps::default();
                            for tk in &mut self.tk {
                                tk.next_block_flags |= BLOCK_FLAG_CELL_DISCONTINUITY;
                            }
                        }
                    }
                    self.vobu_e_ptm = gi.vobu_e_ptm;
                    self.has_vobu_e_ptm = has_ptm;

                    if gi.vobu_se_e_ptm != 0 && gi.vobu_se_e_ptm < gi.vobu_e_ptm {
                        if let Some(dsi) = self.dvdnav.get_current_nav_dsi() {
                            let dgi = dsi.dsi_gi;
                            if dgi.vobu_ea != 0 {
                                self.vobu_flush = dgi.vobu_ea as i32;
                            } else if dgi.vobu_3rdref_ea != 0 {
                                self.vobu_flush = dgi.vobu_3rdref_ea as i32;
                            } else if dgi.vobu_2ndref_ea != 0 {
                                self.vobu_flush = dgi.vobu_2ndref_ea as i32;
                            } else if dgi.vobu_1stref_ea != 0 {
                                self.vobu_flush = dgi.vobu_1stref_ea as i32;
                            }
                        }
                    }

                    let _ = self.demux_block(&packet);
                    if self.spu_change {
                        self.button_update(false);
                        self.spu_change = false;
                    }
                }
            }
            DvdNavEvent::Stop => return DemuxStepStatus::Eof,
            DvdNavEvent::Highlight { .. } => {
                self.button_update(false);
            }
            DvdNavEvent::HopChannel => {
                self.vobu_index = 0;
                self.vobu_flush = 0;
                self.still_reset();
                self.wait_start = VLC_TICK_INVALID;
                self.reset_pcr_now();
            }
            DvdNavEvent::Wait => {
                let mut empty = true;
                if self.es_out_drain_once().is_ok() {
                    empty = self.es_out.is_empty();
                }
                if empty || self.wait_empty_timeout(now) {
                    if !empty {
                        self.warnings
                            .push("es_out not drained, skipping wait".to_string());
                    }
                    self.wait_start = VLC_TICK_INVALID;
                    self.dvdnav.wait_skip();
                    self.reset_pcr = true;
                }
            }
            DvdNavEvent::Unknown(_) => {}
        }

        DemuxStepStatus::Success
    }

    /// Populates `self.titles` from DVDnav title/chapter descriptors.
    pub fn demux_titles(&mut self) {
        self.titles.clear();

        let menu_seekpoints = MENUS_ID_MAPPING
            .iter()
            .map(|&(_, name)| Seekpoint {
                name: Some(name.to_string()),
                time_offset: 0,
            })
            .collect();
        self.titles.push(InputTitle {
            flags: INPUT_TITLE_MENU | INPUT_TITLE_INTERACTIVE,
            name: Some("DVD Menu".to_string()),
            length: 0,
            seekpoints: menu_seekpoints,
        });

        let nb_titles = self.dvdnav.get_number_of_titles();
        if nb_titles > 90 {
            self.warnings.push(
                "This is probably an Arccos Protected DVD. This could take time...".to_string(),
            );
        }

        for i in 1..=nb_titles {
            let (chapters_time, title_length) = self.dvdnav.describe_title_chapters(i);
            let nb_chapters = chapters_time.len().max(1);
            let mut seekpoints = Vec::with_capacity(nb_chapters);
            for j in 0..nb_chapters {
                let time_offset = if j > 0 && j - 1 < chapters_time.len() {
                    from_scale_nz(chapters_time[j - 1] as i64)
                } else {
                    0
                };
                seekpoints.push(Seekpoint {
                    name: None,
                    time_offset,
                });
            }
            self.titles.push(InputTitle {
                flags: 0,
                name: None,
                length: from_scale_nz(title_length as i64),
                seekpoints,
            });
        }
    }

    /// Updates menu button highlight on the active SPU track.
    pub fn button_update(&mut self, from_user: bool) {
        self.highlight.pending = true;
        self.highlight.from_user = from_user;

        let Some(spu_es) = self.spu_es else {
            return;
        };

        let Ok((title, _part)) = self.dvdnav.current_title_info() else {
            return;
        };
        let Ok(button) = self.dvdnav.get_current_highlight() else {
            return;
        };

        let mut spu_hl = None;
        if button > 0 && title == 0 {
            if let Some(pci) = self.dvdnav.get_current_nav_pci() {
                if let Ok(hl) = self.dvdnav.get_highlight_area(&pci, button, from_user) {
                    spu_hl = Some(clut_to_spu_palette(&self.clut, &hl));
                }
            }
        }

        if self
            .es_out
            .set_spu_highlight(spu_es, spu_hl.as_ref())
            .is_ok()
        {
            self.highlight.pending = false;
        }
    }

    /// Updates subtitle ES selection on SPU stream change.
    pub fn es_subtitle_update(&mut self) {
        let spu = self.dvdnav.get_active_spu_stream();
        self.button_update(false);

        let Ok((title, _)) = self.dvdnav.current_title_info() else {
            return;
        };
        if title > 0 {
            return;
        }

        if (0..=0x1f).contains(&spu) {
            let id = PS_SPU_ID_OFFSET + spu as u16;
            self.es_new(id);
            let tk_idx = ps_id_to_tk(id);
            if let Some(es_id) = self.tk[tk_idx].es_id {
                self.es_out.set_es_state(es_id, false);
                self.es_out.set_es(es_id);
                self.spu_es = Some(es_id);
                self.button_update(false);
            }
        } else {
            for s in 0..=0x1f {
                let tk_idx = ps_id_to_tk(PS_SPU_ID_OFFSET + s as u16);
                if let Some(es_id) = self.tk[tk_idx].es_id {
                    self.es_out.set_es_state(es_id, false);
                }
            }
        }
    }

    /// Demuxes an MPEG-PS buffer mirroring `DemuxBlock()`.
    pub fn demux_block(&mut self, mut buf: &[u8]) -> VlcResult<()> {
        self.es_drained = false;

        while !buf.is_empty() {
            let size = ps_pkt_size(buf);
            if size == 0 || size > buf.len() {
                break;
            }
            let pkt_slice = &buf[..size];

            match 0x100u16 | pkt_slice[3] as u16 {
                0x1b9 | 0x1bb | 0x1bc => {}
                0x1ba => {
                    if let Some((scr, mux_rate)) = ps_pkt_parse_pack(pkt_slice) {
                        if self.cell_ts.dvd == VLC_TICK_INVALID
                            || self.cell_ts.ps == VLC_TICK_INVALID
                        {
                            self.cell_ts.dvd = from_scale(self.dvdnav.get_current_time());
                            self.cell_ts.ps = scr;
                            if self.last_pcr != VLC_TICK_INVALID
                                && self.cell_ts.dvd
                                    < self.last_pcr.saturating_sub(PLAYTIME_TOLERANCE)
                            {
                                self.es_out.reset_pcr();
                            }
                        }

                        let pcr = self
                            .cell_ts
                            .dvd
                            .saturating_add(scr.saturating_sub(self.cell_ts.ps));
                        self.es_out.set_pcr(pcr);
                        self.last_pcr = pcr;
                        if mux_rate > 0 {
                            self.mux_rate = mux_rate;
                        }
                    }
                }
                _ => {
                    if let Some(id) = ps_pkt_id(pkt_slice) {
                        if id >= 0xc0 {
                            self.es_new(id);
                            let tk_idx = ps_id_to_tk(id);
                            let es_id = self.tk[tk_idx].es_id;
                            let skip = self.tk[tk_idx].skip;

                            let mut frame = VlcFrame::new(pkt_slice.to_vec());
                            if let Some(es_id) = es_id {
                                if ps_pkt_parse_pes(&mut frame, skip).is_ok() {
                                    let mut next_flags = self.tk[tk_idx].next_block_flags;
                                    self.tk[tk_idx].next_block_flags = 0;
                                    if (next_flags & BLOCK_FLAG_CELL_DISCONTINUITY) != 0 {
                                        if frame.dts != VLC_TICK_INVALID {
                                            next_flags &= !BLOCK_FLAG_CELL_DISCONTINUITY;
                                            next_flags |= BLOCK_FLAG_DISCONTINUITY;
                                        } else {
                                            self.tk[tk_idx].next_block_flags =
                                                BLOCK_FLAG_CELL_DISCONTINUITY;
                                        }
                                    }
                                    frame.flags |= next_flags;

                                    let shift = self.cell_ts.dvd.saturating_sub(self.cell_ts.ps);
                                    if frame.dts != VLC_TICK_INVALID {
                                        frame.dts = frame.dts.saturating_add(shift);
                                    }
                                    if frame.pts != VLC_TICK_INVALID {
                                        frame.pts = frame.pts.saturating_add(shift);
                                    }
                                    self.es_out.send(es_id, frame);
                                } else {
                                    self.tk[tk_idx].next_block_flags = 0;
                                }
                            } else {
                                self.tk[tk_idx].next_block_flags = 0;
                            }
                        }
                    }
                }
            }

            buf = &buf[size..];
        }

        Ok(())
    }

    /// Registers a new elementary stream slot for `id` mirroring `ESNew()`.
    pub fn es_new(&mut self, id: u16) {
        let tk_idx = ps_id_to_tk(id);
        if self.tk[tk_idx].configured {
            return;
        }

        let Some((mut fmt, skip)) = ps_track_fill(id) else {
            return;
        };

        let mut select = false;
        let mut lang: u16 = 0xffff;

        match fmt.cat {
            EsCategory::Video => {
                fmt.sar = self.sar;
                select = true;
            }
            EsCategory::Audio => {
                if let Some(audio_idx) = audio_stream_index_from_id(id) {
                    lang = self.dvdnav.audio_stream_to_lang(audio_idx);
                    if self.dvdnav.get_active_audio_stream() == audio_idx {
                        select = true;
                    }
                    if let Ok(attr) = self.dvdnav.get_audio_attr(audio_idx) {
                        let mut karaoke_vts = false;
                        for i in 0..8u8 {
                            if self.dvdnav.get_audio_logical_stream(i) >= 0 {
                                if let Ok(other) = self.dvdnav.get_audio_attr(i as i32) {
                                    if other.application_mode == DVD_AUDIO_APP_MODE_KARAOKE {
                                        karaoke_vts = true;
                                        break;
                                    }
                                }
                            }
                        }
                        fmt.description = dvd_karaoke_description(&attr, karaoke_vts);
                        if fmt.description.is_none()
                            && (attr.code_extension as usize) < DVD_AUDIO_CODE_EXT.len()
                        {
                            let ext = DVD_AUDIO_CODE_EXT[attr.code_extension as usize];
                            if !ext.is_empty() {
                                fmt.description = Some(ext.to_string());
                            }
                        }
                    }
                }
            }
            EsCategory::Spu => {
                let spu_idx = (id & 0x1f) as i32;
                lang = self.dvdnav.spu_stream_to_lang(spu_idx);
                if let Ok(attr) = self.dvdnav.get_spu_attr(spu_idx) {
                    if (attr.code_extension as usize) < DVD_SPU_CODE_EXT.len() {
                        let ext = DVD_SPU_CODE_EXT[attr.code_extension as usize];
                        if !ext.is_empty() {
                            fmt.description = Some(ext.to_string());
                        }
                    }
                    if attr.code_extension == DVD_SUBP_CODE_EXT_FORCED {
                        fmt.spu_forced = true;
                    }
                }
                fmt.spu_has_palette = true;
                fmt.spu_palette = self.clut;

                let active_spu = self.dvdnav.get_active_spu_stream();
                if let Ok((title, _)) = self.dvdnav.current_title_info() {
                    if title > 0 && active_spu != -1 && (active_spu & 0x1f) == spu_idx {
                        select = true;
                        if (active_spu & DVDNAV_SPU_HIDDEN) != 0 {
                            fmt.spu_forced = true;
                        }
                    }
                }
            }
            _ => {}
        }

        if lang != 0xffff {
            let b = lang.to_be_bytes();
            if let Ok(s) = std::str::from_utf8(&b) {
                fmt.language = Some(s.to_string());
            }
        }

        fmt.id = id as i32;
        let es_id = self.es_out.add(&fmt);
        if select {
            if let Some(eid) = es_id {
                self.es_out.set_es(eid);
                if fmt.cat == EsCategory::Video {
                    self.button_update(false);
                }
            }
        }

        self.tk[tk_idx] = PsTrack {
            configured: true,
            fmt,
            es_id,
            skip,
            next_block_flags: 0,
        };
    }

    /// Handles a mouse event mirroring `EventMouse()`.
    pub fn handle_mouse_event(&mut self, new_mouse: Option<MouseState>) {
        let Some(nm) = new_mouse else {
            self.old_mouse = None;
            return;
        };

        let prev = self.old_mouse.unwrap_or_default();
        let pci = self.dvdnav.get_current_nav_pci();
        if prev.has_moved(&nm) {
            self.dvdnav.mouse_select(pci.as_ref(), nm.x, nm.y);
        }
        if prev.has_pressed(&nm, MOUSE_BUTTON_LEFT) {
            self.button_update(true);
            self.dvdnav.mouse_activate(pci.as_ref(), nm.x, nm.y);
        }
        self.old_mouse = Some(nm);
    }
}

/// Calls `DVD_MENU_Title` then `DVD_MENU_Root` mirroring `CallRootTitleMenu()`.
pub fn call_root_title_menu<B: DvdNavBackend>(dvdnav: &mut B) -> VlcResult<(i32, usize)> {
    for &menu in &[DvdMenuId::Title, DvdMenuId::Root] {
        if dvdnav.menu_call(menu).is_ok() {
            let sp = menu_id_to_seekpoint(menu).unwrap_or(0);
            return Ok((0, sp));
        }
    }
    Err(VlcError::Generic(
        "cannot select Title/Root menu".to_string(),
    ))
}

/// Converts a DVDnav `DvdHighlightArea` and 16-entry YUV CLUT to `SpuHighlight`.
pub fn clut_to_spu_palette(
    clut: &[u32; VIDEO_PALETTE_CLUT_COUNT],
    hl: &DvdHighlightArea,
) -> SpuHighlight {
    let mut palette = [[0u8; 4]; 4];
    for (i, slot) in palette.iter_mut().enumerate() {
        let clut_idx = ((hl.palette >> (16 + i * 4)) & 0x0f) as usize;
        let yuv = clut[clut_idx];
        let alpha = (((hl.palette >> (i * 4)) & 0x0f) * 0xff / 0xf) as u8;
        slot[0] = ((yuv >> 16) & 0xff) as u8;
        slot[1] = (yuv & 0xff) as u8;
        slot[2] = ((yuv >> 8) & 0xff) as u8;
        slot[3] = alpha;
    }

    SpuHighlight {
        x_start: hl.sx,
        x_end: hl.ex,
        y_start: hl.sy,
        y_end: hl.ey,
        palette,
    }
}

/// Extracts the first 2-letter ISO-639-1 code from a comma-separated preference.
pub fn extract_language_code(value: Option<&str>) -> String {
    let Some(raw) = value else {
        return LANGUAGE_DEFAULT.to_string();
    };
    let first = raw.split(',').next().unwrap_or("").trim().to_ascii_lowercase();
    if first.is_empty() {
        return LANGUAGE_DEFAULT.to_string();
    }
    let iso_map: BTreeMap<&str, &str> = BTreeMap::from([
        ("eng", "en"),
        ("fra", "fr"),
        ("fre", "fr"),
        ("deu", "de"),
        ("ger", "de"),
        ("spa", "es"),
        ("ita", "it"),
        ("jpn", "ja"),
        ("zho", "zh"),
        ("chi", "zh"),
        ("por", "pt"),
        ("rus", "ru"),
        ("kor", "ko"),
        ("nld", "nl"),
        ("dut", "nl"),
    ]);
    if let Some(&mapped) = iso_map.get(first.as_str()) {
        return mapped.to_string();
    }
    if first.len() == 2 && first.chars().all(|c| c.is_ascii_alphabetic()) {
        return first;
    }
    LANGUAGE_DEFAULT.to_string()
}

/// Generates a karaoke track description when appropriate.
pub fn dvd_karaoke_description(attr: &AudioAttr, karaoke_vts: bool) -> Option<String> {
    if !karaoke_vts || attr.application_mode != DVD_AUDIO_APP_MODE_KARAOKE {
        return None;
    }
    Some(format!(
        "Karaoke (mode {}, v{})",
        attr.karaoke_mode, attr.karaoke_version
    ))
}

/// Maps a DVD MPEG-PS stream ID to its track table index.
#[inline]
pub const fn ps_id_to_tk(id: u16) -> usize {
    if id <= 0xff {
        id as usize
    } else {
        0x100 + ((id & 0xff) as usize)
    }
}

/// Extracts DVD audio stream index `0..7` from a PS stream ID.
pub const fn audio_stream_index_from_id(id: u16) -> Option<i32> {
    if (id & 0xbdf8) == 0xbd88 {
        Some((id & 0x07) as i32)
    } else if (id & 0xbdf0) == 0xbd80 {
        Some((id & 0x0f) as i32)
    } else if (id & 0xbdf0) == 0xbda0 {
        Some((id & 0x1f) as i32)
    } else if (id & 0xe0) == 0xc0 {
        Some((id & 0x1f) as i32)
    } else {
        None
    }
}

/// Returns the MPEG-PS packet byte length at the start of `data`, or 0 on invalid/short input.
pub fn ps_pkt_size(data: &[u8]) -> usize {
    if data.len() < 4 || data[0] != 0x00 || data[1] != 0x00 || data[2] != 0x01 {
        return 0;
    }
    match data[3] {
        0xb9 => 4,
        0xba => {
            if data.len() >= 14 && (data[4] & 0xc0) == 0x40 {
                let stuffing = (data[13] & 0x07) as usize;
                let total = 14 + stuffing;
                if total <= data.len() { total } else { 0 }
            } else if data.len() >= 12 && (data[4] & 0xf0) == 0x20 {
                12
            } else {
                0
            }
        }
        _ => {
            if data.len() < 6 {
                return 0;
            }
            let len = u16::from_be_bytes([data[4], data[5]]) as usize;
            let total = 6 + len;
            if total <= data.len() { total } else { 0 }
        }
    }
}

/// Parses an MPEG-1 or MPEG-2 pack header (`0x1ba`) into `(scr_tick, mux_rate)`.
pub fn ps_pkt_parse_pack(data: &[u8]) -> Option<(VlcTick, i32)> {
    if data.len() < 12 || data[0] != 0x00 || data[1] != 0x00 || data[2] != 0x01 || data[3] != 0xba
    {
        return None;
    }
    if data.len() >= 14 && (data[4] & 0xc4) == 0x44 {
        let scr_32_30 = ((data[4] >> 3) & 0x07) as i64;
        let scr_29_15 = ((((data[4] & 0x03) as i64) << 13)
            | ((data[5] as i64) << 5)
            | ((data[6] >> 3) as i64))
            & 0x7fff;
        let scr_14_0 = ((((data[6] & 0x03) as i64) << 13)
            | ((data[7] as i64) << 5)
            | ((data[8] >> 3) as i64))
            & 0x7fff;
        let scr_90k = (scr_32_30 << 30) | (scr_29_15 << 15) | scr_14_0;
        let mux_rate = (((data[10] as i32) << 14)
            | ((data[11] as i32) << 6)
            | ((data[12] >> 2) as i32))
            * 50;
        Some((from_scale(scr_90k), mux_rate))
    } else if (data[4] & 0xf1) == 0x21 {
        let scr_32_30 = ((data[4] >> 1) & 0x07) as i64;
        let scr_29_15 = (((data[5] as i64) << 7) | ((data[6] >> 1) as i64)) & 0x7fff;
        let scr_14_0 = (((data[7] as i64) << 7) | ((data[8] >> 1) as i64)) & 0x7fff;
        let scr_90k = (scr_32_30 << 30) | (scr_29_15 << 15) | scr_14_0;
        let mux_rate = ((((data[9] & 0x7f) as i32) << 15)
            | ((data[10] as i32) << 7)
            | ((data[11] >> 1) as i32))
            * 50;
        Some((from_scale(scr_90k), mux_rate))
    } else {
        None
    }
}

/// Extracts the stream/substream ID for a VOB PS packet.
pub fn ps_pkt_id(data: &[u8]) -> Option<u16> {
    if data.len() < 9 || data[0] != 0x00 || data[1] != 0x00 || data[2] != 0x01 {
        return None;
    }
    let stream_id = data[3];
    if stream_id == 0xbd {
        if (data[6] & 0xc0) == 0x80 {
            let hdr_len = data[8] as usize;
            let sub_idx = 9 + hdr_len;
            if sub_idx < data.len() {
                return Some(0xbd00 | data[sub_idx] as u16);
            }
        }
        return Some(0xbd);
    }
    Some(stream_id as u16)
}

/// Parses a 33-bit PES timestamp (PTS or DTS) from 5 bytes.
fn parse_pes_ts(b: &[u8]) -> Option<VlcTick> {
    if b.len() < 5 {
        return None;
    }
    let ts_90k = ((((b[0] >> 1) & 0x07) as i64) << 30)
        | ((b[1] as i64) << 22)
        | ((((b[2] >> 1) & 0x7f) as i64) << 15)
        | ((b[3] as i64) << 7)
        | (((b[4] >> 1) & 0x7f) as i64);
    Some(from_scale(ts_90k))
}

/// Parses PES header timestamps and strips PES framing + `skip` bytes from `frame`.
pub fn ps_pkt_parse_pes(frame: &mut VlcFrame, skip: usize) -> VlcResult<()> {
    let data = &frame.data;
    if data.len() < 9 || (data[6] & 0xc0) != 0x80 {
        return Err(VlcError::Generic("invalid MPEG-2 PES header".to_string()));
    }
    let flags = data[7];
    let hdr_len = data[8] as usize;
    let payload_start = 9 + hdr_len + skip;
    if payload_start > data.len() {
        return Err(VlcError::Generic("truncated PES payload".to_string()));
    }
    if (flags & 0x80) != 0 && hdr_len >= 5 {
        frame.pts = parse_pes_ts(&data[9..14]).unwrap_or(VLC_TICK_INVALID);
    }
    if (flags & 0xc0) == 0xc0 && hdr_len >= 10 {
        frame.dts = parse_pes_ts(&data[14..19]).unwrap_or(VLC_TICK_INVALID);
    }
    frame.data.drain(..payload_start);
    Ok(())
}

/// Creates an `EsFormat` and substream skip count for a DVD MPEG-PS stream ID.
pub fn ps_track_fill(id: u16) -> Option<(EsFormat, usize)> {
    if (id & 0xf0) == 0xe0 {
        Some((
            EsFormat {
                cat: EsCategory::Video,
                codec: VlcFourcc::from_bytes(*b"mpgv"),
                ..Default::default()
            },
            0,
        ))
    } else if (id & 0xe0) == 0xc0 {
        Some((
            EsFormat {
                cat: EsCategory::Audio,
                codec: VlcFourcc::from_bytes(*b"mpga"),
                ..Default::default()
            },
            0,
        ))
    } else if (id & 0xbdf8) == 0xbd88 {
        Some((
            EsFormat {
                cat: EsCategory::Audio,
                codec: VlcFourcc::from_bytes(*b"dts "),
                ..Default::default()
            },
            4,
        ))
    } else if (id & 0xbdf0) == 0xbd80 {
        Some((
            EsFormat {
                cat: EsCategory::Audio,
                codec: VlcFourcc::from_bytes(*b"a52 "),
                ..Default::default()
            },
            4,
        ))
    } else if (id & 0xbdf0) == 0xbda0 {
        Some((
            EsFormat {
                cat: EsCategory::Audio,
                codec: VlcFourcc::from_bytes(*b"lpcm"),
                ..Default::default()
            },
            7,
        ))
    } else if (id & 0xbde0) == 0xbd20 {
        Some((
            EsFormat {
                cat: EsCategory::Spu,
                codec: VlcFourcc::from_bytes(*b"spu "),
                ..Default::default()
            },
            1,
        ))
    } else {
        None
    }
}

/// Checks an ISO image/buffer for DVD ISO-9660 volume descriptor and UDF anchor.
pub fn probe_dvd_reader<R: Read + Seek>(reader: &mut R) -> VlcResult<()> {
    reader
        .seek(SeekFrom::Start(0x8000 + 1))
        .map_err(|e| VlcError::Io(e.to_string()))?;
    let mut iso_dsc = [0u8; 6];
    reader
        .read_exact(&mut iso_dsc)
        .map_err(|e| VlcError::Io(e.to_string()))?;
    if &iso_dsc != b"CD001\x01" {
        return Err(VlcError::Generic("missing ISO9660 CD001 descriptor".to_string()));
    }

    reader
        .seek(SeekFrom::Start((256 * DVD_VIDEO_LB_LEN) as u64))
        .map_err(|e| VlcError::Io(e.to_string()))?;
    let mut anchor = [0u8; 2];
    reader
        .read_exact(&mut anchor)
        .map_err(|e| VlcError::Io(e.to_string()))?;
    if u16::from_le_bytes(anchor) != 2 {
        return Err(VlcError::Generic("missing UDF anchor tag 2".to_string()));
    }
    Ok(())
}

/// Weak DVD probe mirroring `ProbeDVD()`.
pub fn probe_dvd_path(path: &str) -> VlcResult<()> {
    if path.is_empty() {
        return Ok(());
    }
    let p = Path::new(path);
    let meta = std::fs::metadata(p).map_err(|e| VlcError::Io(e.to_string()))?;
    if meta.is_dir() {
        let ifo = p.join("VIDEO_TS").join("VIDEO_TS.IFO");
        File::open(ifo).map_err(|e| VlcError::Io(e.to_string()))?;
        return Ok(());
    }
    let mut file = File::open(p).map_err(|e| VlcError::Io(e.to_string()))?;
    probe_dvd_reader(&mut file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[allow(dead_code)]
    struct MockBackend {
        events: Vec<DvdNavEvent>,
        cursor: usize,
        pci: Option<PciInfo>,
        dsi: Option<DsiInfo>,
        current_time_90k: i64,
        cur_title: i32,
        cur_part: i32,
        position: (u32, u32),
        active_spu: i32,
        active_audio: i32,
        skipped_still: bool,
        skipped_wait: bool,
        menu_calls: Vec<DvdMenuId>,
        title_plays: Vec<i32>,
        part_plays: Vec<(i32, i32)>,
        hl_area: DvdHighlightArea,
        current_hl: i32,
    }

    impl MockBackend {
        fn new(events: Vec<DvdNavEvent>) -> Self {
            Self {
                events,
                cursor: 0,
                pci: Some(PciInfo::default()),
                dsi: Some(DsiInfo::default()),
                current_time_90k: 90_000,
                cur_title: 1,
                cur_part: 1,
                position: (50, 100),
                active_spu: 0,
                active_audio: 0,
                skipped_still: false,
                skipped_wait: false,
                menu_calls: Vec::new(),
                title_plays: Vec::new(),
                part_plays: Vec::new(),
                hl_area: DvdHighlightArea {
                    sx: 10,
                    ex: 100,
                    sy: 20,
                    ey: 60,
                    palette: 0x1020_3210,
                },
                current_hl: 1,
            }
        }
    }

    impl DvdNavBackend for MockBackend {
        fn set_readahead_flag(&mut self, _: bool) -> VlcResult<()> {
            Ok(())
        }
        fn set_pgc_positioning_flag(&mut self, _: bool) -> VlcResult<()> {
            Ok(())
        }
        fn menu_language_select(&mut self, _: &str) -> VlcResult<()> {
            Ok(())
        }
        fn audio_language_select(&mut self, _: &str) -> VlcResult<()> {
            Ok(())
        }
        fn spu_language_select(&mut self, _: &str) -> VlcResult<()> {
            Ok(())
        }
        fn title_play(&mut self, title: i32) -> VlcResult<()> {
            self.cur_title = title;
            self.title_plays.push(title);
            Ok(())
        }
        fn part_play(&mut self, title: i32, part: i32) -> VlcResult<()> {
            if part > 3 {
                return Err(VlcError::Generic("no such part".to_string()));
            }
            self.cur_title = title;
            self.cur_part = part;
            self.part_plays.push((title, part));
            Ok(())
        }
        fn menu_call(&mut self, menu: DvdMenuId) -> VlcResult<()> {
            self.cur_title = 0;
            self.menu_calls.push(menu);
            Ok(())
        }
        fn get_next_block(&mut self, _readahead: bool) -> VlcResult<DvdNavEvent> {
            if self.cursor < self.events.len() {
                let ev = self.events[self.cursor].clone();
                self.cursor += 1;
                Ok(ev)
            } else {
                Ok(DvdNavEvent::Stop)
            }
        }
        fn get_current_nav_pci(&self) -> Option<PciInfo> {
            self.pci
        }
        fn get_current_nav_dsi(&self) -> Option<DsiInfo> {
            self.dsi
        }
        fn get_position(&self) -> VlcResult<(u32, u32)> {
            Ok(self.position)
        }
        fn sector_search(&mut self, _offset: u32) -> VlcResult<()> {
            Ok(())
        }
        fn jump_to_sector_by_time(&mut self, _time_90k: u64) -> VlcResult<()> {
            Ok(())
        }
        fn get_current_time(&self) -> i64 {
            self.current_time_90k
        }
        fn get_title_string(&self) -> Option<String> {
            Some("MEDIASTRIKE_DVD".to_string())
        }
        fn button_activate(&mut self, _: &PciInfo) -> VlcResult<()> {
            Ok(())
        }
        fn upper_button_select(&mut self, _: &PciInfo) -> VlcResult<()> {
            Ok(())
        }
        fn lower_button_select(&mut self, _: &PciInfo) -> VlcResult<()> {
            Ok(())
        }
        fn left_button_select(&mut self, _: &PciInfo) -> VlcResult<()> {
            Ok(())
        }
        fn right_button_select(&mut self, _: &PciInfo) -> VlcResult<()> {
            Ok(())
        }
        fn mouse_select(&mut self, _: Option<&PciInfo>, _: i32, _: i32) {}
        fn mouse_activate(&mut self, _: Option<&PciInfo>, _: i32, _: i32) {}
        fn still_skip(&mut self) {
            self.skipped_still = true;
        }
        fn wait_skip(&mut self) {
            self.skipped_wait = true;
        }
        fn get_number_of_titles(&self) -> i32 {
            1
        }
        fn describe_title_chapters(&self, _title: i32) -> (Vec<u64>, u64) {
            (vec![0, 90_000, 180_000], 270_000)
        }
        fn current_title_info(&self) -> VlcResult<(i32, i32)> {
            Ok((self.cur_title, self.cur_part))
        }
        fn get_current_highlight(&self) -> VlcResult<i32> {
            Ok(self.current_hl)
        }
        fn get_highlight_area(
            &self,
            _: &PciInfo,
            _button: i32,
            _mode: bool,
        ) -> VlcResult<DvdHighlightArea> {
            Ok(self.hl_area)
        }
        fn get_active_spu_stream(&self) -> i32 {
            self.active_spu
        }
        fn get_active_audio_stream(&self) -> i32 {
            self.active_audio
        }
        fn spu_stream_to_lang(&self, stream: i32) -> u16 {
            if stream == 0 { 0x656e } else { 0xffff }
        }
        fn audio_stream_to_lang(&self, _stream: i32) -> u16 {
            0x656e
        }
        fn get_audio_logical_stream(&self, audio_num: u8) -> i32 {
            if audio_num == 0 { 0 } else { -1 }
        }
        fn get_audio_attr(&self, _: i32) -> VlcResult<AudioAttr> {
            Ok(AudioAttr {
                application_mode: 0,
                code_extension: 1,
                ..Default::default()
            })
        }
        fn get_spu_attr(&self, _: i32) -> VlcResult<SubpAttr> {
            Ok(SubpAttr { code_extension: 1 })
        }
        fn get_video_resolution(&self) -> VlcResult<(u32, u32)> {
            Ok((720, 480))
        }
        fn get_video_aspect(&self) -> i32 {
            3 // 16:9
        }
        fn err_to_string(&self) -> &str {
            "ok"
        }
    }

    #[derive(Default)]
    #[allow(dead_code)]
    struct MockEsOut {
        formats: Vec<EsFormat>,
        sent: Vec<(usize, VlcFrame)>,
        pcrs: Vec<VlcTick>,
        resets: usize,
        drains: usize,
        empty: bool,
        highlights: Vec<(usize, Option<SpuHighlight>)>,
    }

    impl EsOutSink for MockEsOut {
        fn add(&mut self, fmt: &EsFormat) -> Option<usize> {
            let idx = self.formats.len();
            self.formats.push(fmt.clone());
            Some(idx)
        }
        fn del(&mut self, _es_id: usize) {}
        fn send(&mut self, es_id: usize, frame: VlcFrame) {
            self.sent.push((es_id, frame));
        }
        fn set_pcr(&mut self, pcr: VlcTick) {
            self.pcrs.push(pcr);
        }
        fn reset_pcr(&mut self) {
            self.resets += 1;
        }
        fn drain(&mut self) -> VlcResult<()> {
            self.drains += 1;
            Ok(())
        }
        fn is_empty(&self) -> bool {
            self.empty
        }
        fn set_es(&mut self, _es_id: usize) {}
        fn set_es_state(&mut self, _es_id: usize, _enabled: bool) {}
        fn set_spu_highlight(&mut self, es_id: usize, hl: Option<&SpuHighlight>) -> VlcResult<()> {
            self.highlights.push((es_id, hl.copied()));
            Ok(())
        }
    }

    #[test]
    fn menu_mapping_and_language_code_helpers() {
        assert_eq!(menu_id_to_seekpoint(DvdMenuId::Escape).unwrap(), 0);
        assert_eq!(menu_id_to_seekpoint(DvdMenuId::Root).unwrap(), 1);
        assert_eq!(seekpoint_to_menu_id(2).unwrap(), DvdMenuId::Title);
        assert!(seekpoint_to_menu_id(99).is_err());

        assert_eq!(extract_language_code(Some("fra,eng")), "fr");
        assert_eq!(extract_language_code(Some("de")), "de");
        assert_eq!(extract_language_code(None), "en");
    }

    #[test]
    fn probe_dvd_reader_validates_iso_and_udf_anchor() {
        let mut image = vec![0u8; 257 * DVD_VIDEO_LB_LEN];
        image[0x8001..0x8007].copy_from_slice(b"CD001\x01");
        let anchor_off = 256 * DVD_VIDEO_LB_LEN;
        image[anchor_off..anchor_off + 2].copy_from_slice(&2u16.to_le_bytes());

        let mut cursor = Cursor::new(&image);
        assert!(probe_dvd_reader(&mut cursor).is_ok());

        image[anchor_off] = 0;
        let mut bad_cursor = Cursor::new(&image);
        assert!(probe_dvd_reader(&mut bad_cursor).is_err());
    }

    #[test]
    fn ps_packet_parsing_and_clut_palette() {
        let mut pack = vec![0u8; 14];
        pack[0..4].copy_from_slice(&[0x00, 0x00, 0x01, 0xba]);
        pack[4] = 0x44; // MPEG-2 marker bits
        pack[13] = 0x00;
        assert_eq!(ps_pkt_size(&pack), 14);
        assert!(ps_pkt_parse_pack(&pack).is_some());

        // PES packet: video stream 0xe0 with PTS = 90_000 (1 sec)
        let pes = vec![
            0x00, 0x00, 0x01, 0xe0, 0x00, 0x0a, 0x80, 0x80, 0x05, 0x21, 0x00, 0x05, 0xbe, 0x81,
            0xaa, 0xbb,
        ];
        assert_eq!(ps_pkt_size(&pes), pes.len());
        assert_eq!(ps_pkt_id(&pes), Some(0xe0));
        let mut frame = VlcFrame::new(pes);
        ps_pkt_parse_pes(&mut frame, 0).unwrap();
        assert_eq!(frame.data, vec![0xaa, 0xbb]);
        assert!(frame.pts > VLC_TICK_0);

        let mut clut = [0u32; VIDEO_PALETTE_CLUT_COUNT];
        clut[2] = 0x00_eb_80_80;
        let hl = DvdHighlightArea {
            sx: 1,
            ex: 10,
            sy: 2,
            ey: 20,
            palette: 0x0002_000f,
        };
        let spu_hl = clut_to_spu_palette(&clut, &hl);
        assert_eq!(spu_hl.palette[0], [0xeb, 0x80, 0x80, 0xff]);
    }

    #[test]
    fn demux_state_machine_vts_still_show_and_control() {
        let mut pack_and_video = vec![
            0x00, 0x00, 0x01, 0xba, 0x44, 0x00, 0x04, 0x00, 0x04, 0x01, 0x00, 0x01, 0x00, 0x00,
        ];
        pack_and_video.extend_from_slice(&[
            0x00, 0x00, 0x01, 0xe0, 0x00, 0x0a, 0x80, 0x80, 0x05, 0x21, 0x00, 0x05, 0xbe, 0x81,
            0x11, 0x22,
        ]);

        let events = vec![
            DvdNavEvent::VtsChange {
                new_vts_n: 1,
                new_domain: 2,
            },
            DvdNavEvent::CellChange {
                cell_n: 1,
                pg_n: 1,
                cell_length: 90_000,
                pg_length: 90_000,
                pgc_length: 270_000,
                cell_start: 0,
                pg_start: 0,
            },
            DvdNavEvent::BlockOk(pack_and_video),
            DvdNavEvent::StillFrame { length: 0xff },
            DvdNavEvent::Stop,
        ];

        let backend = MockBackend::new(events);
        let es_out = MockEsOut {
            empty: true,
            ..Default::default()
        };
        let mut demux = DvdNavDemuxer::open(backend, es_out, DvdNavConfig::default()).unwrap();
        assert_eq!(demux.titles.len(), 2);
        demux.control(DemuxQuery::SetTitle(1)).unwrap();

        // Process VtsChange -> SAR = (16*480)/(9*720)
        assert_eq!(demux.demux_step(1_000), DemuxStepStatus::Success);
        assert_eq!(demux.sar, VlcRational::new(16 * 480, 9 * 720));

        // CellChange -> PGC length = 3s
        assert_eq!(demux.demux_step(2_000), DemuxStepStatus::Success);
        assert_eq!(demux.pgc_length, vlc_tick_from_sec(3));

        // BlockOk -> demuxes pack & video frame
        assert_eq!(demux.demux_step(3_000), DemuxStepStatus::Success);
        assert_eq!(demux.es_out.pcrs.len(), 1);
        assert_eq!(demux.es_out.sent.len(), 1);

        // StillFrame (0xff) -> enters still_show and drains es_out
        assert_eq!(demux.demux_step(4_000), DemuxStepStatus::Success);
        assert!(demux.still.enabled);
        assert!(demux.still_show);
        assert_eq!(demux.es_out.drains, 1);

        // Still show position reports 1.0, and pause steps forward
        assert_eq!(
            demux.control(DemuxQuery::GetPosition).unwrap(),
            DemuxReply::Position(1.0)
        );
        assert!(demux.control(DemuxQuery::SetPauseState(true)).is_err());
        assert!(demux.dvdnav.skipped_still);

        // Stop -> EOF
        assert_eq!(demux.demux_step(5_000), DemuxStepStatus::Eof);
        demux.close();
    }
}
