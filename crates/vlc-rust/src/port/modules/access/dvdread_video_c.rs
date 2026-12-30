//! Pure-Rust port of `videolan/vlc` `modules/access/dvdread_video.c` (DVD-Video support for dvdread).
//!
//! Upstream provenance:
//! - Source file: `modules/access/dvdread_video.c` (with shared declarations from `modules/access/dvdread.h`
//!   and `modules/access/dvd_description.h`)
//! - Copyright (C) 2001-2025 VLC authors and VideoLAN
//! - Authors: Stéphane Borel, Gildas Bazin, Saifelden Mohamed Ismail
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later (when linked with libdvdread)

use crate::prelude::{
    CLOCK_FREQ, EsCategory, VLC_TICK_0, VLC_TICK_INVALID, VlcError, VlcFrame, VlcResult, VlcTick,
    vlc_tick_from_sec,
};

/// Byte offset of PCI payload inside a 2048-byte DVD NAV pack sector.
pub const DVDREAD_PCI_START_BYTE: usize = 45;
/// Byte offset of DSI payload inside a 2048-byte DVD NAV pack sector (`nav_types.h`).
pub const DSI_START_BYTE: usize = 1031;

/// Minimum serialized size of a PCI block parsed by `nav_read_pci`.
pub const PCI_MIN_BYTES: usize = 28;
/// Minimum serialized size of a DSI block parsed by `nav_read_dsi`.
pub const DSI_MIN_BYTES: usize = 402;

/// Sentinel value in `vobu_sri.next_vobu` marking the last VOBU in a cell.
pub const SRI_END_OF_CELL: u32 = 0x3fff_ffff;
/// Base byte size of `vobu_admap_t` header (`ifo_types.h`).
pub const VOBU_ADMAP_SIZE: u32 = 4;

/// `cell_playback_t.block_type` value for multi-angle blocks.
pub const BLOCK_TYPE_ANGLE_BLOCK: u8 = 1;
/// `cell_playback_t.block_mode` value for the first cell in a block.
pub const BLOCK_MODE_FIRST_CELL: u8 = 1;
/// `cell_playback_t.block_mode` value for the last cell in a block.
pub const BLOCK_MODE_LAST_CELL: u8 = 3;

/// MPEG-PS track count (`256 + 256 + 256 + 8 - 0xc0`).
pub const PS_TK_COUNT: usize = 256 + 256 + 256 + 8 - 0xc0;
/// Substream mask for DVD-Video private stream 1 packets (`0xBD00`).
pub const PS_PACKET_ID_MASK_VOB: u16 = 0xBD00;
/// Number of entries in a DVD PGC sub-picture palette (`VIDEO_PALETTE_CLUT_COUNT`).
pub const VIDEO_PALETTE_CLUT_COUNT: usize = 16;

/// Title update notification flag (`INPUT_UPDATE_TITLE`).
pub const INPUT_UPDATE_TITLE: u32 = 0x0010;
/// Seekpoint update notification flag (`INPUT_UPDATE_SEEKPOINT`).
pub const INPUT_UPDATE_SEEKPOINT: u32 = 0x0020;

/// Application type stored in the low 4 bits of `vtsi_mat.vts_category` indicating karaoke.
pub const DVD_VTS_APP_KARAOKE: u32 = 1;
/// `subp_attr.code_extension` value for forced captions.
pub const DVD_SUBP_CODE_EXT_FORCED: u8 = 9;

/// `audio_attr.application_mode` values.
pub const DVD_AUDIO_APP_MODE_UNSPECIFIED: u8 = 0;
pub const DVD_AUDIO_APP_MODE_KARAOKE: u8 = 1;
pub const DVD_AUDIO_APP_MODE_SURROUND: u8 = 2;

/// 7-byte header preceding PCI data in a DVD NAV pack.
pub const PCI_HEADER: [u8; 7] = [0x00, 0x00, 0x01, 0xbf, 0x03, 0xd4, 0x00];
/// 7-byte header preceding DSI data in a DVD NAV pack.
pub const DSI_HEADER: [u8; 7] = [0x00, 0x00, 0x01, 0xbf, 0x03, 0xfa, 0x01];

/// DVD audio track `code_extension` descriptions (`dvd_description.h`).
pub const DVD_AUDIO_CODE_EXT: [Option<&str>; 5] = [
    None,
    None,
    Some("Audio for visually impaired"),
    Some("Director's comments"),
    Some("Alternate director's comments"),
];

/// DVD subtitle track `code_extension` descriptions (`dvd_description.h`).
pub const DVD_SPU_CODE_EXT: [Option<&str>; 16] = [
    None,
    None,
    Some("Large"),
    Some("For children"),
    None,
    Some("Closed caption"),
    Some("Closed caption (large)"),
    Some("Closed caption (children)"),
    None,
    Some("Forced caption"),
    None,
    None,
    None,
    Some("Director's comments"),
    Some("Director's comments (large)"),
    Some("Director's comments (children)"),
];

/// Song section labels indexed by `cell_playback_t.cell_type` in karaoke titles.
pub const DVD_KARAOKE_CELL_TYPE: [Option<&str>; 14] = [
    None,
    Some("Title picture"),
    Some("Intro"),
    Some("Song"),
    Some("First climax"),
    Some("Second climax"),
    Some("Male vocal"),
    Some("Female vocal"),
    Some("Mixed vocals"),
    Some("Interlude"),
    Some("Interlude fade-in"),
    Some("Interlude fade-out"),
    Some("First ending"),
    Some("Second ending"),
];

/// Channel layouts of a karaoke audio stream indexed by `channel_assignment`.
pub const DVD_KARAOKE_LAYOUT: [Option<&str>; 8] = [
    None,
    None,
    Some("Karaoke without guide vocal"),
    Some("Karaoke with separate guide melody"),
    Some("Karaoke with separate guide vocal"),
    Some("Karaoke with separate guide melody and vocal"),
    Some("Karaoke with separate guide vocals"),
    Some("Karaoke with separate guide melody and vocals"),
];

/// MPEG-PS source kind (`enum ps_source`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PsSource {
    Unknown,
    Vob,
    Aob,
}

/// DVD disc type (`dvd_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DvdType {
    #[default]
    Video,
    Audio,
    VideoRecording,
}

/// BCD-encoded DVD timestamp (`dvd_time_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DvdTime {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub frame_u: u8,
}

/// Playback metadata for a single PGC cell (`cell_playback_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct CellPlayback {
    pub block_mode: u8,
    pub block_type: u8,
    pub seamless_play: bool,
    pub interleaved: bool,
    pub stc_discontinuity: bool,
    pub seamless_angle: bool,
    pub cell_type: u8,
    pub playback_time: DvdTime,
    pub first_sector: u32,
    pub first_ilvu_end_sector: u32,
    pub last_vobu_start_sector: u32,
    pub last_sector: u32,
}

/// Program chain table (`pgc_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Pgc {
    pub nr_of_programs: u8,
    pub nr_of_cells: u8,
    pub playback_time: DvdTime,
    pub audio_control: [u16; 8],
    pub subp_control: [u32; 32],
    pub palette: [u32; VIDEO_PALETTE_CLUT_COUNT],
    pub program_map: Vec<u8>,
    pub cell_playback: Vec<CellPlayback>,
}

/// Entry in `vts_pgcit_t` (`pgci_srp_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PgciSrp {
    pub pgc: Pgc,
}

/// PGC information table (`pgcit_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Pgcit {
    pub pgci_srp: Vec<PgciSrp>,
}

/// Part-of-title entry (`ptt_info_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PttInfo {
    pub pgcn: u16,
    pub pgn: u16,
}

/// Title chapter table (`ttu_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Ttu {
    pub ptt: Vec<PttInfo>,
}

/// VTS part-of-title search pointer table (`vts_ptt_srpt_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VtsPttSrpt {
    pub title: Vec<Ttu>,
}

/// Time map for a single PGC (`vts_tmap_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VtsTmap {
    pub tmu: u8,
    pub map_ent: Vec<u32>,
}

/// VTS time map table (`vts_tmapt_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VtsTmapt {
    pub tmap: Vec<VtsTmap>,
}

/// VOBU address map (`vobu_admap_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VobuAdmap {
    pub last_byte: u32,
    pub vobu_start_sectors: Vec<u32>,
}

/// Cell address entry (`cell_adr_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct CellAdr {
    pub vob_id: u16,
    pub cell_id: u8,
    pub start_sector: u32,
    pub last_sector: u32,
}

/// VTS cell address table (`c_adt_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CellAdt {
    pub nr_of_vobs: u16,
    pub cell_adr_table: Vec<CellAdr>,
}

/// Video attributes (`video_attr_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoAttr {
    pub video_format: u8,
    pub display_aspect_ratio: u8,
    pub permitted_df: u8,
    pub picture_size: u8,
}

/// Karaoke audio application metadata (`audio_attr_t::app_info.karaoke`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct KaraokeAudioInfo {
    pub channel_assignment: u8,
    pub version: u8,
    pub mc_intro: bool,
    pub mode: bool,
}

/// Audio attributes (`audio_attr_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioAttr {
    pub audio_format: u8,
    pub application_mode: u8,
    pub channels: u8,
    pub lang_code: u16,
    pub code_extension: u8,
    pub karaoke: KaraokeAudioInfo,
}

/// Sub-picture attributes (`subp_attr_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SubpAttr {
    pub lang_code: u16,
    pub code_extension: u8,
}

/// VTS information management table (`vtsi_mat_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VtsiMat {
    pub vts_category: u32,
    pub vts_video_attr: VideoAttr,
    pub nr_of_vts_audio_streams: u16,
    pub vts_audio_attr: [AudioAttr; 8],
    pub nr_of_vts_subp_streams: u16,
    pub vts_subp_attr: [SubpAttr; 32],
}

/// Title entry in VMG `tt_srpt_t` (`title_info_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TitleInfo {
    pub nr_of_angles: u8,
    pub nr_of_ptts: u16,
    pub title_set_nr: u8,
    pub vts_ttn: u8,
}

/// VMG title search pointer table (`tt_srpt_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TtSrpt {
    pub title: Vec<TitleInfo>,
}

/// Parsed IFO file handle (`ifo_handle_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct IfoHandle {
    pub tt_srpt: Option<TtSrpt>,
    pub vtsi_mat: Option<VtsiMat>,
    pub vts_ptt_srpt: Option<VtsPttSrpt>,
    pub vts_pgcit: Option<Pgcit>,
    pub vts_tmapt: Option<VtsTmapt>,
    pub vts_c_adt: Option<CellAdt>,
    pub vts_vobu_admap: Option<VobuAdmap>,
}

/// Opaque handle representing an opened title VOBS file (`dvd_file_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DvdFileHandle(pub u64);

/// PCI general information (`pci_gi_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PciGi {
    pub nv_pck_lbn: u32,
    pub vobu_cat: u16,
    pub vobu_uop_ctl: u32,
    pub vobu_s_ptm: u32,
    pub vobu_e_ptm: u32,
    pub vobu_se_e_ptm: u32,
    pub e_eltm: DvdTime,
}

/// Presentation Control Information packet (`pci_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Pci {
    pub pci_gi: PciGi,
}

/// DSI general information (`dsi_gi_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DsiGi {
    pub nv_pck_scr: u32,
    pub nv_pck_lbn: u32,
    pub vobu_ea: u32,
    pub vobu_1stref_ea: u32,
    pub vobu_2ndref_ea: u32,
    pub vobu_3rdref_ea: u32,
    pub vobu_vob_idn: u16,
    pub vobu_c_idn: u8,
    pub c_eltm: DvdTime,
}

/// Seamless playback information (`sml_pbi_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SmlPbi {
    pub category: u16,
    pub ilvu_ea: u32,
    pub ilvu_sa: u32,
    pub size: u16,
    pub vob_v_s_s_ptm: u32,
    pub vob_v_e_e_ptm: u32,
}

/// Seamless angle address/size pair (`sml_agl_data_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SmlAglData {
    pub address: u32,
    pub size: u16,
}

/// Seamless angle information (`sml_agli_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SmlAgli {
    pub data: [SmlAglData; 9],
}

/// VOBU search information (`vobu_sri_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VobuSri {
    pub next_video: u32,
    pub fwda: [u32; 19],
    pub next_vobu: u32,
    pub prev_vobu: u32,
    pub bwda: [u32; 19],
    pub prev_video: u32,
}

/// Data Search Information packet (`dsi_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Dsi {
    pub dsi_gi: DsiGi,
    pub sml_pbi: SmlPbi,
    pub sml_agli: SmlAgli,
    pub vobu_sri: VobuSri,
}

/// Chapter seekpoint (`seekpoint_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Seekpoint {
    pub time_offset: VlcTick,
    pub name: Option<String>,
}

impl Seekpoint {
    pub fn new() -> Self {
        Self {
            time_offset: -1,
            name: None,
        }
    }
}

/// Input title descriptor (`input_title_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputTitle {
    pub name: Option<String>,
    pub length: VlcTick,
    pub flags: u32,
    pub seekpoint: Vec<Seekpoint>,
}

/// Elementary stream state in `ps_track_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PsTrack {
    pub configured: bool,
    pub updated: bool,
    pub skip: i32,
    pub id: i32,
    pub next_block_flags: i32,
    pub es_id: Option<usize>,
    pub category: EsCategory,
    pub first_pts: VlcTick,
    pub last_pts: VlcTick,
}

/// Anchored PS/DVD timestamp pair (`cell_ts`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct CellTs {
    pub dvd: VlcTick,
    pub ps: VlcTick,
}

/// DVD-Video demuxer state (`demux_sys_t` fields used by `dvdread_video.c`).
#[derive(Debug, Clone)]
pub struct DvdReadState {
    pub title_file: Option<DvdFileHandle>,
    pub vmg_file: Option<IfoHandle>,
    pub vts_file: Option<IfoHandle>,

    pub updates: u32,
    pub i_title: i32,
    pub cur_title: i32,
    pub i_chapter: i32,
    pub i_chapters: i32,
    pub cur_chapter: i32,
    pub i_angle: i32,
    pub i_angles: i32,

    pub dvd_type: DvdType,
    pub cur_pgc: Option<Pgc>,
    pub cur_pgc_idx: Option<usize>,

    pub dsi_pack: Dsi,
    pub i_ttn: i32,

    pub i_pack_len: i32,
    pub i_cur_block: i32,
    pub i_next_vobu: i32,

    pub i_title_start_block: i32,
    pub i_title_end_block: i32,
    pub i_title_blocks: u32,
    pub i_title_offset: i32,

    pub i_title_start_cell: i32,
    pub i_title_end_cell: i32,
    pub i_cur_cell: i32,
    pub i_next_cell: i32,

    pub cell_ts: CellTs,
    pub i_vobu_e_ptm: u32,
    pub b_vobu_e_ptm: bool,

    pub tk: Vec<PsTrack>,
    pub titles: Vec<InputTitle>,

    pub i_sar_num: i32,
    pub i_sar_den: i32,

    pub clut: [u32; VIDEO_PALETTE_CLUT_COUNT],
}

impl Default for DvdReadState {
    fn default() -> Self {
        Self {
            title_file: None,
            vmg_file: None,
            vts_file: None,
            updates: 0,
            i_title: -1,
            cur_title: -1,
            i_chapter: 0,
            i_chapters: 0,
            cur_chapter: -1,
            i_angle: 1,
            i_angles: 1,
            dvd_type: DvdType::Video,
            cur_pgc: None,
            cur_pgc_idx: None,
            dsi_pack: Dsi::default(),
            i_ttn: 0,
            i_pack_len: 0,
            i_cur_block: 0,
            i_next_vobu: 0,
            i_title_start_block: 0,
            i_title_end_block: 0,
            i_title_blocks: 0,
            i_title_offset: 0,
            i_title_start_cell: 0,
            i_title_end_cell: 0,
            i_cur_cell: 0,
            i_next_cell: 0,
            cell_ts: CellTs::default(),
            i_vobu_e_ptm: 0,
            b_vobu_e_ptm: false,
            tk: vec![PsTrack::default(); PS_TK_COUNT],
            titles: Vec::new(),
            i_sar_num: 0,
            i_sar_den: 0,
            clut: [0; VIDEO_PALETTE_CLUT_COUNT],
        }
    }
}

impl DvdReadState {
    /// Returns the total number of discovered titles (`i_titles`).
    pub fn i_titles(&self) -> i32 {
        self.titles.len() as i32
    }

    /// Resets the anchored cell timestamps (`DvdReadResetCellTs`).
    pub fn reset_cell_ts(&mut self) {
        self.cell_ts.dvd = VLC_TICK_INVALID;
        self.cell_ts.ps = VLC_TICK_INVALID;
        self.b_vobu_e_ptm = false;
    }

    fn resolve_pgc_index(&self, vts: &IfoHandle, p_pgc: &Pgc) -> Option<usize> {
        let pgcit = vts.vts_pgcit.as_ref()?;
        if let Some(idx) = self.cur_pgc_idx {
            if pgcit.pgci_srp.get(idx).is_some_and(|srp| &srp.pgc == p_pgc) {
                return Some(idx);
            }
        }
        pgcit.pgci_srp.iter().position(|srp| &srp.pgc == p_pgc)
    }
}

/// Abstract host/media backend invoked by DVD-Video navigation and ES setup.
pub trait DvdReadBackend {
    fn ifo_open(&mut self, title_set_nr: u8) -> VlcResult<IfoHandle>;
    fn open_title_vobs(&mut self, title_set_nr: u8) -> VlcResult<DvdFileHandle>;
    fn close_title_vobs(&mut self, _handle: DvdFileHandle) {}
    fn es_new(&mut self, id: i32, lang: u16, code_ext: u8, description: Option<&str>);
    fn es_del(&mut self, _es_id: usize) {}
    fn es_reset_pcr(&mut self) {}
    fn log_dbg(&mut self, _msg: &str) {}
    fn log_warn(&mut self, _msg: &str) {}
    fn log_err(&mut self, _msg: &str) {}
}

/// Operations descriptor mirroring `DvdReadVideoOps`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DvdReadVideoOps {
    pub requires_vts: bool,
}

/// Static video ops descriptor matching `const dvdread_ops_t DvdReadVideoOps`.
pub const DVD_READ_VIDEO_OPS: DvdReadVideoOps = DvdReadVideoOps { requires_vts: true };

/// Convert a 90 kHz MPEG-PS clock value into a `VlcTick` (`FROM_SCALE`).
#[inline]
pub const fn from_scale(x: i64) -> VlcTick {
    VLC_TICK_0 + (x * 100 / 9)
}

#[inline]
const fn bcd2d(x: u8) -> u8 {
    ((x & 0xf0) >> 4) * 10 + (x & 0x0f)
}

#[inline]
fn read_be_u16(buf: &[u8], offset: usize) -> u16 {
    u16::from_be_bytes([buf[offset], buf[offset + 1]])
}

#[inline]
fn read_be_u32(buf: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes([
        buf[offset],
        buf[offset + 1],
        buf[offset + 2],
        buf[offset + 3],
    ])
}

#[inline]
fn read_dvd_time(buf: &[u8], offset: usize) -> DvdTime {
    DvdTime {
        hour: buf[offset],
        minute: buf[offset + 1],
        second: buf[offset + 2],
        frame_u: buf[offset + 3],
    }
}

/// Parse a serialized PCI packet from `&data[DVDREAD_PCI_START_BYTE..]` (`navRead_PCI`).
pub fn nav_read_pci(data: &[u8]) -> VlcResult<Pci> {
    if data.len() < PCI_MIN_BYTES {
        return Err(VlcError::InvalidArg("PCI buffer too short".to_owned()));
    }
    Ok(Pci {
        pci_gi: PciGi {
            nv_pck_lbn: read_be_u32(data, 0),
            vobu_cat: read_be_u16(data, 4),
            vobu_uop_ctl: read_be_u32(data, 8),
            vobu_s_ptm: read_be_u32(data, 12),
            vobu_e_ptm: read_be_u32(data, 16),
            vobu_se_e_ptm: read_be_u32(data, 20),
            e_eltm: read_dvd_time(data, 24),
        },
    })
}

/// Parse a serialized DSI packet from `&data[DSI_START_BYTE..]` (`navRead_DSI`).
pub fn nav_read_dsi(data: &[u8]) -> VlcResult<Dsi> {
    if data.len() < DSI_MIN_BYTES {
        return Err(VlcError::InvalidArg("DSI buffer too short".to_owned()));
    }
    let mut agli_data = [SmlAglData::default(); 9];
    for (idx, slot) in agli_data.iter_mut().enumerate() {
        let base = 180 + idx * 6;
        slot.address = read_be_u32(data, base);
        slot.size = read_be_u16(data, base + 4);
    }

    let mut fwda = [0u32; 19];
    for (idx, slot) in fwda.iter_mut().enumerate() {
        *slot = read_be_u32(data, 238 + idx * 4);
    }

    let mut bwda = [0u32; 19];
    for (idx, slot) in bwda.iter_mut().enumerate() {
        *slot = read_be_u32(data, 322 + idx * 4);
    }

    Ok(Dsi {
        dsi_gi: DsiGi {
            nv_pck_scr: read_be_u32(data, 0),
            nv_pck_lbn: read_be_u32(data, 4),
            vobu_ea: read_be_u32(data, 8),
            vobu_1stref_ea: read_be_u32(data, 12),
            vobu_2ndref_ea: read_be_u32(data, 16),
            vobu_3rdref_ea: read_be_u32(data, 20),
            vobu_vob_idn: read_be_u16(data, 24),
            vobu_c_idn: data[27],
            c_eltm: read_dvd_time(data, 28),
        },
        sml_pbi: SmlPbi {
            category: read_be_u16(data, 32),
            ilvu_ea: read_be_u32(data, 34),
            ilvu_sa: read_be_u32(data, 38),
            size: read_be_u16(data, 42),
            vob_v_s_s_ptm: read_be_u32(data, 44),
            vob_v_e_e_ptm: read_be_u32(data, 48),
        },
        sml_agli: SmlAgli { data: agli_data },
        vobu_sri: VobuSri {
            next_video: read_be_u32(data, 234),
            fwda,
            next_vobu: read_be_u32(data, 314),
            prev_vobu: read_be_u32(data, 318),
            bwda,
            prev_video: read_be_u32(data, 398),
        },
    })
}

/// Convert a BCD-encoded `DvdTime` into a `VlcTick` (`dvdtime_to_time`).
pub fn dvdtime_to_time(dtime: &DvdTime) -> VlcTick {
    let mut sec = (bcd2d(dtime.hour) as i64) * 60 * 60;
    sec += (bcd2d(dtime.minute) as i64) * 60;
    sec += bcd2d(dtime.second) as i64;

    let fps = match (dtime.frame_u & 0xc0) >> 6 {
        1 => 25.0,
        3 => 29.97,
        _ => 2500.0,
    };
    let f_ms = (bcd2d(dtime.frame_u & 0x3f) as f64) * 1000.0 / fps;
    let sub_sec_ticks = (f_ms * (CLOCK_FREQ as f64 / 1000.0)) as VlcTick;
    vlc_tick_from_sec(sec) + sub_sec_ticks
}

/// Returns `true` if `cell` counts toward the title timeline (`DvdReadCellTimed`).
///
/// The cells of an angle block represent the same stretch of time across angles, so
/// the block is counted once via its first cell.
#[inline]
pub fn dvd_read_cell_timed(cell: &CellPlayback) -> bool {
    cell.block_type != BLOCK_TYPE_ANGLE_BLOCK || cell.block_mode == BLOCK_MODE_FIRST_CELL
}

#[inline]
fn cell_sector_count(cell: &CellPlayback) -> u32 {
    if cell.last_sector >= cell.first_sector {
        cell.last_sector - cell.first_sector + 1
    } else {
        0
    }
}

/// Total playback duration of the active title (`DvdReadVideoTitleDuration`).
pub fn dvd_read_video_title_duration(state: &DvdReadState) -> VlcTick {
    let Some(pgc) = state.cur_pgc.as_ref() else {
        return 0;
    };
    if !pgc.cell_playback.is_empty()
        && state.i_title_start_cell >= 0
        && state.i_title_start_cell < state.i_title_end_cell
    {
        let start = state.i_title_start_cell as usize;
        let end = (state.i_title_end_cell as usize).min(pgc.cell_playback.len().saturating_sub(1));
        if start <= end {
            let mut dur = 0;
            for cell in &pgc.cell_playback[start..=end] {
                if dvd_read_cell_timed(cell) {
                    dur += dvdtime_to_time(&cell.playback_time);
                }
            }
            return dur;
        }
    }
    dvdtime_to_time(&pgc.playback_time)
}

/// Title duration callback (`DvdReadTitleLength`).
pub fn dvd_read_title_length(state: &DvdReadState) -> VlcTick {
    dvd_read_video_title_duration(state)
}

/// Start timestamp of `i_cell` on the title timeline (`DvdReadCellStart`).
pub fn dvd_read_cell_start(state: &DvdReadState, i_cell: i32) -> VlcTick {
    let Some(pgc) = state.cur_pgc.as_ref() else {
        return 0;
    };
    let cells = &pgc.cell_playback;
    if cells.is_empty() || i_cell < 0 || state.i_title_start_cell < 0 {
        return 0;
    }

    let start_idx = state.i_title_start_cell as usize;
    let mut end_idx = (i_cell as usize).min(cells.len().saturating_sub(1));
    while end_idx > start_idx && !dvd_read_cell_timed(&cells[end_idx]) {
        end_idx -= 1;
    }

    let mut t = 0;
    for cell in &cells[start_idx..end_idx] {
        if dvd_read_cell_timed(cell) {
            t += dvdtime_to_time(&cell.playback_time);
        }
    }
    t
}

/// Compute the timeline base at the current block/VOBU (`DvdReadTimelineBase`).
pub fn dvd_read_timeline_base(state: &DvdReadState) -> Option<VlcTick> {
    let pgc = state.cur_pgc.as_ref()?;
    if pgc.cell_playback.is_empty() || state.i_title_start_cell < 0 || state.i_cur_cell < 0 {
        return None;
    }
    let nr_cells = pgc.cell_playback.len() as i32;
    if state.i_title_start_cell >= nr_cells
        || state.i_cur_cell >= nr_cells
        || state.i_title_start_cell > state.i_cur_cell
    {
        return None;
    }

    let mut cell_dvd_time = dvd_read_cell_start(state, state.i_cur_cell);
    let cell = &pgc.cell_playback[state.i_cur_cell as usize];
    let cell_duration = dvdtime_to_time(&cell.playback_time);
    let cell_sectors = cell_sector_count(cell);

    let dsi = &state.dsi_pack.dsi_gi;
    if dsi.nv_pck_lbn >= cell.first_sector
        && dsi.nv_pck_lbn <= cell.last_sector
        && state.i_cur_block as i64 >= dsi.nv_pck_lbn as i64
        && state.i_cur_block as i64 <= dsi.nv_pck_lbn as i64 + dsi.vobu_ea as i64 + 1
    {
        return Some(cell_dvd_time + dvdtime_to_time(&dsi.c_eltm));
    }

    if cell_duration > 0 && cell_sectors > 0 {
        let mut within_sectors = state.i_cur_block as i64 - cell.first_sector as i64;
        if within_sectors < 0 {
            within_sectors = 0;
        } else if within_sectors >= cell_sectors as i64 {
            within_sectors = cell_sectors as i64 - 1;
        }

        if let Some(scaled) = within_sectors.checked_mul(cell_duration) {
            cell_dvd_time += scaled / cell_sectors as i64;
        }
    }

    Some(cell_dvd_time)
}

/// Convert a linear title block offset into a cell-aware block offset (`DvdReadCellAwareBlock`).
pub fn dvd_read_cell_aware_block(state: &DvdReadState, i_block_offset: u32) -> u32 {
    let Some(pgc) = state.cur_pgc.as_ref() else {
        return i_block_offset;
    };
    if pgc.cell_playback.is_empty()
        || state.i_title_start_cell < 0
        || state.i_title_start_cell > state.i_title_end_cell
        || state.i_title_blocks == 0
    {
        return i_block_offset;
    }

    let length = dvd_read_video_title_duration(state);
    let Some(product) = (i_block_offset as i64).checked_mul(length) else {
        return i_block_offset;
    };
    let t = product / state.i_title_blocks as i64;

    let mut acc: VlcTick = 0;
    let mut block_acc: u32 = 0;
    let start = state.i_title_start_cell as usize;
    let end = (state.i_title_end_cell as usize).min(pgc.cell_playback.len().saturating_sub(1));

    for cell in &pgc.cell_playback[start..=end] {
        let blocks = cell_sector_count(cell);
        if !dvd_read_cell_timed(cell) {
            let Some(next_blocks) = block_acc.checked_add(blocks) else {
                return i_block_offset;
            };
            block_acc = next_blocks;
            continue;
        }

        let dur = dvdtime_to_time(&cell.playback_time);
        if dur == 0 {
            continue;
        }

        let (Some(next_acc), Some(next_block_acc)) =
            (acc.checked_add(dur), block_acc.checked_add(blocks))
        else {
            return i_block_offset;
        };

        if next_acc > t {
            if let Some(scaled) = (t - acc).checked_mul(blocks as i64) {
                return block_acc + (scaled / dur) as u32;
            }
            return i_block_offset;
        }
        acc = next_acc;
        block_acc = next_block_acc;
    }
    i_block_offset
}

/// Title block offset of `i_sector`, if owned by a non-angle cell (`DvdReadSectorOffset`).
pub fn dvd_read_sector_offset(state: &DvdReadState, i_sector: u32) -> Option<u32> {
    let pgc = state.cur_pgc.as_ref()?;
    if state.i_title_start_cell < 0 || state.i_title_start_cell > state.i_title_end_cell {
        return None;
    }
    let start = state.i_title_start_cell as usize;
    let end = (state.i_title_end_cell as usize).min(pgc.cell_playback.len().saturating_sub(1));
    let mut i_offset = 0u32;

    for cell in &pgc.cell_playback[start..=end] {
        if i_sector >= cell.first_sector
            && i_sector <= cell.last_sector
            && cell.block_type != BLOCK_TYPE_ANGLE_BLOCK
        {
            return Some(i_offset + (i_sector - cell.first_sector));
        }
        i_offset = i_offset.saturating_add(cell_sector_count(cell));
    }
    None
}

/// Index of the cell in the current title containing `i_sector` (`DvdReadSectorCell`).
pub fn dvd_read_sector_cell(state: &DvdReadState, i_sector: u32) -> Option<usize> {
    let pgc = state.cur_pgc.as_ref()?;
    if state.i_title_start_cell < 0 || state.i_title_start_cell > state.i_title_end_cell {
        return None;
    }
    let start = state.i_title_start_cell as usize;
    let end = (state.i_title_end_cell as usize).min(pgc.cell_playback.len().saturating_sub(1));

    (start..=end).find(|&ci| {
        let cell = &pgc.cell_playback[ci];
        i_sector >= cell.first_sector && i_sector <= cell.last_sector
    })
}

/// Look up the seek block offset for `time` using the VTS time map (`DvdReadTimeMapOffset`).
pub fn dvd_read_time_map_offset(state: &DvdReadState, time: VlcTick) -> Option<u32> {
    let vts = state.vts_file.as_ref()?;
    let tmapt = vts.vts_tmapt.as_ref()?;
    let pgc = state.cur_pgc.as_ref()?;
    if pgc.cell_playback.is_empty() {
        return None;
    }

    let i_pgc = state.resolve_pgc_index(vts, pgc)?;
    let tmap = tmapt.tmap.get(i_pgc)?;
    if tmap.tmu == 0 || tmap.map_ent.is_empty() {
        return None;
    }

    let mut pgc_time = time;
    let pre_end = (state.i_title_start_cell.max(0) as usize).min(pgc.cell_playback.len());
    for cell in &pgc.cell_playback[..pre_end] {
        if dvd_read_cell_timed(cell) {
            pgc_time += dvdtime_to_time(&cell.playback_time);
        }
    }

    let unit = vlc_tick_from_sec(tmap.tmu as i64);
    let entry_time = pgc_time - unit;
    if entry_time < 0 {
        return None;
    }

    let i_index = ((entry_time / unit) as usize).min(tmap.map_ent.len() - 1);
    let i_sector = tmap.map_ent[i_index] & 0x7fff_ffff;
    let mut i_offset = dvd_read_sector_offset(state, i_sector)?;

    if i_index + 1 < tmap.map_ent.len() {
        let i_next = tmap.map_ent[i_index + 1] & 0x7fff_ffff;
        if i_next > i_sector {
            if let Some(ci) = dvd_read_sector_cell(state, i_sector) {
                if dvd_read_sector_cell(state, i_next) == Some(ci)
                    && !pgc.cell_playback[ci].interleaved
                {
                    let within = entry_time - (i_index as i64) * unit;
                    if let Some(scaled) = within.checked_mul((i_next - i_sector) as i64) {
                        i_offset = i_offset.saturating_add((scaled / unit) as u32);
                    }
                }
            }
        }
    }

    Some(i_offset)
}

/// Resolve a seek timestamp to a title block offset (`DvdReadTimeToSeekOffset`).
pub fn dvd_read_time_to_seek_offset(
    state: &DvdReadState,
    time: VlcTick,
    i_block_offset: u32,
) -> u32 {
    dvd_read_time_map_offset(state, time)
        .unwrap_or_else(|| dvd_read_cell_aware_block(state, i_block_offset))
}

/// Return the MPEG-PS source kind for DVD-Video (`DvdReadPsSource`).
#[inline]
pub const fn dvd_read_ps_source() -> PsSource {
    PsSource::Vob
}

/// DVD-Video anchor adjustment hook (`DvdReadAdjustAnchor`, intentionally a no-op).
#[inline]
pub fn dvd_read_adjust_anchor(_state: &mut DvdReadState, _pkt: &mut VlcFrame) {}

/// Format the descriptive label for a karaoke audio track (`dvd_karaoke_description`).
pub fn dvd_karaoke_description(attr: &AudioAttr, karaoke_vts: bool) -> Option<String> {
    let layout = attr.karaoke.channel_assignment as usize;
    let base = if attr.application_mode == DVD_AUDIO_APP_MODE_KARAOKE {
        if attr.channels == 1 {
            "Karaoke without guide vocal"
        } else if attr.channels > 1 {
            match DVD_KARAOKE_LAYOUT.get(layout) {
                Some(Some(desc)) => desc,
                _ => "Karaoke",
            }
        } else {
            "Karaoke"
        }
    } else if karaoke_vts
        && attr.application_mode == DVD_AUDIO_APP_MODE_UNSPECIFIED
        && attr.channels == 1
        && DVD_AUDIO_CODE_EXT
            .get(attr.code_extension as usize)
            .copied()
            .flatten()
            .is_none()
    {
        "Karaoke with guide vocal"
    } else {
        return None;
    };

    let mut out = String::from(base);
    if attr.karaoke.mode {
        out.push_str(", duet");
    }
    if attr.karaoke.mc_intro {
        out.push_str(", MC intro");
    }
    if attr.karaoke.version != 0 {
        out.push_str(&format!(", performance {}", attr.karaoke.version as u32 + 1));
    }
    Some(out)
}

/// Advance angle-block cell boundaries and chapter index (`DvdReadFindCell`).
pub fn dvd_read_find_cell(state: &mut DvdReadState) {
    let Some(cur_pgc) = state.cur_pgc.as_ref() else {
        return;
    };
    let cell = &cur_pgc.cell_playback;
    if state.i_cur_cell < 0 || (state.i_cur_cell as usize) >= cell.len() {
        return;
    }

    if cell[state.i_cur_cell as usize].block_type == BLOCK_TYPE_ANGLE_BLOCK {
        state.i_cur_cell += state.i_angle - 1;
        let mut i = 0usize;
        let cur_idx = state.i_cur_cell.max(0) as usize;
        while let Some(c) = cell.get(cur_idx + i) {
            if c.block_mode == BLOCK_MODE_LAST_CELL {
                break;
            }
            i += 1;
        }
        state.i_next_cell = state.i_cur_cell + i as i32 + 1;
    } else {
        state.i_next_cell = state.i_cur_cell + 1;
    }

    if state.i_chapter + 1 >= state.i_chapters {
        return;
    }

    let Some(vts) = state.vts_file.as_ref() else {
        return;
    };
    let (Some(ptt_srpt), Some(pgcit)) = (vts.vts_ptt_srpt.as_ref(), vts.vts_pgcit.as_ref()) else {
        return;
    };

    let ttn_idx = (state.i_ttn - 1) as usize;
    let next_ch = (state.i_chapter + 1) as usize;
    let Some(ptt) = ptt_srpt
        .title
        .get(ttn_idx)
        .and_then(|t| t.ptt.get(next_ch))
    else {
        return;
    };
    let pgc_idx = (ptt.pgcn as usize).saturating_sub(1);
    let pgn_idx = (ptt.pgn as usize).saturating_sub(1);
    let Some(pgc) = pgcit.pgci_srp.get(pgc_idx).map(|s| &s.pgc) else {
        return;
    };
    let Some(&prog_cell) = pgc.program_map.get(pgn_idx) else {
        return;
    };

    if state.i_cur_cell >= prog_cell as i32 - 1 {
        state.i_chapter += 1;
        if state.i_chapter < state.i_chapters && state.cur_chapter != state.i_chapter {
            state.updates |= INPUT_UPDATE_SEEKPOINT;
            state.cur_chapter = state.i_chapter;
        }
    }
}

/// Anchor VOBU timestamps from the PCI/DSI NAV pack (`DvdReadAnchorVobu`).
pub fn dvd_read_anchor_vobu(state: &mut DvdReadState, data: &[u8]) {
    let nr_cells = state
        .cur_pgc
        .as_ref()
        .map_or(0, |p| p.cell_playback.len() as i32);
    let b_in_title = state.i_cur_cell >= state.i_title_start_cell && state.i_cur_cell < nr_cells;

    let p_cell = if b_in_title {
        state
            .cur_pgc
            .as_ref()
            .and_then(|p| p.cell_playback.get(state.i_cur_cell as usize))
    } else {
        None
    };

    let b_restart = p_cell.is_some_and(|cell| {
        cell.stc_discontinuity && state.dsi_pack.dsi_gi.nv_pck_lbn == cell.first_sector
    });

    let mut s_ptm = 0u32;
    let mut e_ptm = 0u32;
    if data.len() >= DVDREAD_PCI_START_BYTE + PCI_MIN_BYTES
        && data[DVDREAD_PCI_START_BYTE - 7..DVDREAD_PCI_START_BYTE] == PCI_HEADER
    {
        if let Ok(pci) = nav_read_pci(&data[DVDREAD_PCI_START_BYTE..]) {
            s_ptm = pci.pci_gi.vobu_s_ptm;
            e_ptm = pci.pci_gi.vobu_e_ptm;
        }
    }
    let b_ptm = s_ptm != 0 || e_ptm != 0;

    let b_continuous = !b_restart
        && b_ptm
        && state.cell_ts.dvd != VLC_TICK_INVALID
        && state.cell_ts.ps != VLC_TICK_INVALID
        && state.b_vobu_e_ptm
        && (s_ptm as i64 - state.i_vobu_e_ptm as i64).abs() <= 90;

    state.i_vobu_e_ptm = e_ptm;
    state.b_vobu_e_ptm = b_ptm;

    if b_continuous || !b_in_title {
        return;
    }
    if !b_ptm && !b_restart {
        return;
    }

    let c_eltm_ticks = dvdtime_to_time(&state.dsi_pack.dsi_gi.c_eltm);
    state.cell_ts.dvd =
        VLC_TICK_0 + dvd_read_cell_start(state, state.i_cur_cell) + c_eltm_ticks;
    state.cell_ts.ps = from_scale(state.dsi_pack.dsi_gi.nv_pck_scr as i64);
}

/// Process a DSI navigation pack and advance `i_next_vobu` / cell state (`DvdReadHandleDSI`).
pub fn dvd_read_handle_dsi<B: DvdReadBackend>(
    state: &mut DvdReadState,
    backend: &mut B,
    data: &[u8],
) {
    let valid_dsi = data.len() >= DSI_START_BYTE + DSI_MIN_BYTES
        && data[DSI_START_BYTE - 7..DSI_START_BYTE] == DSI_HEADER;

    let parsed_dsi = if valid_dsi {
        nav_read_dsi(&data[DSI_START_BYTE..]).ok()
    } else {
        None
    };

    if let Some(dsi) = parsed_dsi {
        state.dsi_pack = dsi;
        dvd_read_anchor_vobu(state, data);

        state.i_cur_block = state.dsi_pack.dsi_gi.nv_pck_lbn as i32;
        state.i_pack_len = state.dsi_pack.dsi_gi.vobu_ea as i32;
        state.i_next_vobu =
            state.i_cur_block + (state.dsi_pack.vobu_sri.next_vobu & 0x7fff_ffff) as i32;
    } else {
        backend.log_warn(&format!(
            "Invalid DSI packet in VOBU {} found, skipping Cell {} / {}",
            state.i_next_vobu, state.i_cur_cell, state.i_title_end_cell
        ));
        state.dsi_pack.vobu_sri.next_vobu = SRI_END_OF_CELL;
    }

    if state.dsi_pack.vobu_sri.next_vobu != SRI_END_OF_CELL && state.i_angle > 1 {
        let cat = (state.dsi_pack.sml_pbi.category & 0xf000) >> 12;
        match cat {
            0x4 => {
                if state.dsi_pack.sml_pbi.ilvu_sa != 0 {
                    state.i_next_vobu =
                        state.i_cur_block + state.dsi_pack.sml_pbi.ilvu_sa as i32;
                    state.i_pack_len = state.dsi_pack.sml_pbi.ilvu_ea as i32;
                } else {
                    state.i_next_vobu =
                        state.i_cur_block + state.dsi_pack.dsi_gi.vobu_ea as i32 + 1;
                }
            }
            0x5 => {
                let agl_idx = (state.i_angle - 1) as usize;
                let addr = state
                    .dsi_pack
                    .sml_agli
                    .data
                    .get(agl_idx)
                    .map_or(0, |d| d.address);
                if addr != 0 {
                    state.i_next_vobu = state.i_cur_block + addr as i32;
                    state.i_pack_len = state.dsi_pack.sml_pbi.ilvu_ea as i32;
                } else {
                    state.i_next_vobu = state.i_cur_block
                        + (state.dsi_pack.vobu_sri.next_vobu & 0x7fff_ffff) as i32;
                }
            }
            // Cases 0x6, 0x8, 0x9, 0xa and default all follow vobu_sri.next_vobu.
            _ => {
                state.i_next_vobu = state.i_cur_block
                    + (state.dsi_pack.vobu_sri.next_vobu & 0x7fff_ffff) as i32;
            }
        }
    } else if state.dsi_pack.vobu_sri.next_vobu == SRI_END_OF_CELL {
        state.i_cur_cell = state.i_next_cell;

        let Some(pgc) = state.cur_pgc.as_ref() else {
            return;
        };
        if state.i_cur_cell >= pgc.nr_of_cells as i32 {
            return;
        }

        dvd_read_find_cell(state);

        if let Some(cell) = state
            .cur_pgc
            .as_ref()
            .and_then(|p| p.cell_playback.get(state.i_cur_cell as usize))
        {
            state.i_next_vobu = cell.first_sector as i32;
        }
    }
}

/// Seek to `i_block_offset` inside the active title (`DvdReadSeek`).
pub fn dvd_read_seek<B: DvdReadBackend>(
    state: &mut DvdReadState,
    backend: &mut B,
    i_block_offset: u32,
) -> VlcResult<()> {
    let pgc = state
        .cur_pgc
        .as_ref()
        .ok_or_else(|| VlcError::Generic("no active PGC".to_owned()))?;
    let vts = state
        .vts_file
        .as_ref()
        .ok_or_else(|| VlcError::Generic("no active VTS".to_owned()))?;

    let mut i_block = i_block_offset;
    let mut i_cell = state.i_title_start_cell;
    while i_cell <= state.i_title_end_cell {
        let cell = pgc
            .cell_playback
            .get(i_cell as usize)
            .ok_or_else(|| VlcError::Generic("cell index out of range".to_owned()))?;
        let count = cell_sector_count(cell);
        if i_block < count {
            break;
        }
        i_block -= count;
        i_cell += 1;
    }

    if i_cell > state.i_title_end_cell {
        backend.log_err(&format!("couldn't find cell for block {i_block_offset}"));
        return Err(VlcError::Generic(format!(
            "couldn't find cell for block {i_block_offset}"
        )));
    }

    i_block += pgc.cell_playback[i_cell as usize].first_sector;
    state.i_title_offset = i_block_offset as i32;

    let mut i_chapter = 0i32;
    if let (Some(ptt_srpt), Some(pgcit)) = (vts.vts_ptt_srpt.as_ref(), vts.vts_pgcit.as_ref()) {
        while i_chapter < state.i_chapters {
            let ttn_idx = (state.i_ttn - 1) as usize;
            let Some(ptt) = ptt_srpt
                .title
                .get(ttn_idx)
                .and_then(|t| t.ptt.get(i_chapter as usize))
            else {
                break;
            };
            let pgc_idx = (ptt.pgcn as usize).saturating_sub(1);
            let pgn_idx = (ptt.pgn as usize).saturating_sub(1);
            let Some(ch_pgc) = pgcit.pgci_srp.get(pgc_idx).map(|s| &s.pgc) else {
                break;
            };
            let Some(&i_tmp) = ch_pgc.program_map.get(pgn_idx) else {
                break;
            };
            if (i_tmp as i32) > i_cell {
                break;
            }
            i_chapter += 1;
        }
    }

    if i_chapter < state.i_chapters && state.cur_chapter != i_chapter {
        state.updates |= INPUT_UPDATE_SEEKPOINT;
        state.cur_chapter = i_chapter;
    }

    let Some(admap) = vts.vts_vobu_admap.as_ref() else {
        return Err(VlcError::Generic("missing vts_vobu_admap".to_owned()));
    };
    if admap.last_byte < VOBU_ADMAP_SIZE {
        return Err(VlcError::Generic("invalid vts_vobu_admap size".to_owned()));
    }

    let i_vobu_sect_index_count = ((admap.last_byte + 1 - VOBU_ADMAP_SIZE) as usize / 4)
        .min(admap.vobu_start_sectors.len());
    if i_vobu_sect_index_count == 0 {
        return Err(VlcError::Generic("empty vts_vobu_admap".to_owned()));
    }

    let mut i_vobu = 1usize;
    for (i, &sect) in admap.vobu_start_sectors[..i_vobu_sect_index_count]
        .iter()
        .enumerate()
    {
        if sect > i_block {
            break;
        }
        i_vobu = i + 1;
    }

    let vobu_start_sector_snap = admap.vobu_start_sectors[i_vobu - 1];
    if let Some(c_adt) = vts.vts_c_adt.as_ref() {
        let mut i_sub_cell = 1usize;
        let limit = (c_adt.nr_of_vobs as usize)
            .saturating_sub(1)
            .min(c_adt.cell_adr_table.len());
        for (i, c) in c_adt.cell_adr_table[..limit].iter().enumerate() {
            if c.start_sector <= vobu_start_sector_snap {
                i_sub_cell = i + 1;
            }
        }
        let dbg_next = if i_vobu < i_vobu_sect_index_count {
            i_vobu
        } else {
            i_vobu_sect_index_count - 1
        };
        let sub_cell_sector = c_adt
            .cell_adr_table
            .get(i_sub_cell - 1)
            .map_or(0, |c| c.start_sector);
        backend.log_dbg(&format!(
            "cell {i_cell} i_sub_cell {i_sub_cell} chapter {i_chapter} vobu {i_vobu} \
             cell_sector {} vobu_sector {} sub_cell_sector {sub_cell_sector}",
            pgc.cell_playback[i_cell as usize].first_sector,
            admap.vobu_start_sectors[dbg_next]
        ));
    }

    state.i_cur_block = vobu_start_sector_snap as i32;
    state.i_next_vobu = vobu_start_sector_snap as i32;
    state.i_pack_len = 0;
    state.i_cur_cell = i_cell;
    state.i_chapter = i_chapter;
    dvd_read_find_cell(state);

    state.reset_cell_ts();
    backend.es_reset_pcr();
    Ok(())
}

/// Initialize input state for `i_title` and `i_chapter` (`DvdReadSetArea`).
pub fn dvd_read_set_area<B: DvdReadBackend>(
    state: &mut DvdReadState,
    backend: &mut B,
    i_title: i32,
    i_chapter: i32,
    _i_angle: i32,
) -> VlcResult<()> {
    let i_titles = state.i_titles();
    if i_title >= 0 && i_title < i_titles && i_title != state.i_title {
        if let Some(handle) = state.title_file.take() {
            backend.close_title_vobs(handle);
        }
        state.i_title = i_title;

        let tinfo = state
            .vmg_file
            .as_ref()
            .and_then(|vmg| vmg.tt_srpt.as_ref())
            .and_then(|tt| tt.title.get(i_title as usize))
            .copied()
            .ok_or_else(|| VlcError::Generic("missing VMG title entry".to_owned()))?;

        backend.log_dbg(&format!(
            "open VTS {}, for title {}",
            tinfo.title_set_nr,
            i_title + 1
        ));

        state.vts_file = None;
        let vts = backend.ifo_open(tinfo.title_set_nr).map_err(|_| {
            backend.log_err("fatal error in vts ifo");
            VlcError::Generic("fatal error in vts ifo".to_owned())
        })?;

        state.i_ttn = tinfo.vts_ttn as i32;

        let (pgc_id, pgn, nr_of_ptts) = {
            let ptt_srpt = vts
                .vts_ptt_srpt
                .as_ref()
                .ok_or_else(|| VlcError::Generic("missing vts_ptt_srpt".to_owned()))?;
            let ttu = ptt_srpt
                .title
                .get((state.i_ttn - 1) as usize)
                .ok_or_else(|| VlcError::Generic("invalid title track number".to_owned()))?;
            let first = ttu
                .ptt
                .first()
                .ok_or_else(|| VlcError::Generic("empty ptt table".to_owned()))?;
            (first.pgcn, first.pgn, ttu.ptt.len() as i32)
        };

        let pgc_idx = (pgc_id as usize).saturating_sub(1);
        let p_pgc = vts
            .vts_pgcit
            .as_ref()
            .and_then(|pgcit| pgcit.pgci_srp.get(pgc_idx))
            .map(|srp| srp.pgc.clone())
            .ok_or_else(|| VlcError::Generic("invalid pgc_id".to_owned()))?;

        if p_pgc.cell_playback.is_empty() {
            backend.log_err("Invalid PGC (cell_playback_offset)");
            return Err(VlcError::Generic(
                "Invalid PGC (cell_playback_offset)".to_owned(),
            ));
        }

        let i_start_cell = *p_pgc
            .program_map
            .get((pgn as usize).saturating_sub(1))
            .ok_or_else(|| VlcError::Generic("invalid pgn".to_owned()))? as i32
            - 1;
        let i_end_cell = p_pgc.nr_of_cells as i32 - 1;
        if i_start_cell < 0
            || i_end_cell < i_start_cell
            || (i_end_cell as usize) >= p_pgc.cell_playback.len()
        {
            return Err(VlcError::Generic("invalid cell range".to_owned()));
        }

        state.i_title_start_cell = i_start_cell;
        state.i_title_start_block = p_pgc.cell_playback[i_start_cell as usize].first_sector as i32;
        state.i_title_end_cell = i_end_cell;
        state.i_title_end_block = p_pgc.cell_playback[i_end_cell as usize].last_sector as i32;
        state.i_title_offset = 0;

        state.i_title_blocks = 0;
        for cell in &p_pgc.cell_playback[i_start_cell as usize..=i_end_cell as usize] {
            let cell_blocks = cell_sector_count(cell);
            if cell_blocks == 0
                || cell_blocks > i32::MAX as u32
                || (i32::MAX as u32).saturating_sub(state.i_title_blocks) < cell_blocks
            {
                return Err(VlcError::Generic("invalid title block count".to_owned()));
            }
            state.i_title_blocks += cell_blocks;
        }

        backend.log_dbg(&format!(
            "title {} vts_title {} pgc {} pgn {} start {} end {} blocks: {}",
            i_title + 1,
            state.i_ttn,
            pgc_id,
            pgn,
            state.i_title_start_block,
            state.i_title_end_block,
            state.i_title_blocks
        ));

        state.i_chapter = 0;
        state.i_chapters = nr_of_ptts;
        state.i_pack_len = 0;
        state.i_cur_cell = i_start_cell;
        state.i_next_cell = i_start_cell;
        state.cur_pgc = Some(p_pgc.clone());
        state.cur_pgc_idx = Some(pgc_idx);
        state.vts_file = Some(vts);

        dvd_read_find_cell(state);
        state.reset_cell_ts();

        let start_sector = p_pgc.cell_playback[state.i_cur_cell as usize].first_sector as i32;
        state.i_next_vobu = start_sector;
        state.i_cur_block = start_sector;

        state.i_angles = tinfo.nr_of_angles as i32;
        if state.i_angle > state.i_angles {
            state.i_angle = 1;
        }

        let title_handle = backend.open_title_vobs(tinfo.title_set_nr).map_err(|_| {
            backend.log_err(&format!(
                "cannot open title (VTS_{:02}_1.VOB)",
                tinfo.title_set_nr
            ));
            VlcError::Generic("cannot open title VOBs".to_owned())
        })?;
        state.title_file = Some(title_handle);

        for tk in &mut state.tk {
            if tk.configured {
                if let Some(es_id) = tk.es_id.take() {
                    backend.es_del(es_id);
                }
            }
            tk.configured = false;
        }

        backend.es_reset_pcr();

        if state.cur_title != i_title {
            state.updates |= INPUT_UPDATE_TITLE | INPUT_UPDATE_SEEKPOINT;
            state.cur_title = i_title;
            state.cur_chapter = 0;
        }

        backend.es_new(0xe0, 0, 0, None);

        if let Some(vtsi_mat) = state
            .vts_file
            .as_ref()
            .and_then(|v| v.vtsi_mat.as_ref())
        {
            let attr = &vtsi_mat.vts_video_attr;
            let mut i_video_height = if attr.video_format != 0 { 576 } else { 480 };
            let i_video_width = match attr.picture_size {
                0 => 720,
                1 => 704,
                2 => 352,
                _ => {
                    i_video_height /= 2;
                    352
                }
            };
            match attr.display_aspect_ratio {
                0 => {
                    state.i_sar_num = 4 * i_video_height;
                    state.i_sar_den = 3 * i_video_width;
                }
                3 => {
                    state.i_sar_num = 16 * i_video_height;
                    state.i_sar_den = 9 * i_video_width;
                }
                _ => {
                    state.i_sar_num = 0;
                    state.i_sar_den = 0;
                }
            }

            let nr_audio =
                (vtsi_mat.nr_of_vts_audio_streams as usize).min(vtsi_mat.vts_audio_attr.len());
            let b_karaoke_vts = vtsi_mat.vts_audio_attr[..nr_audio]
                .iter()
                .any(|a| a.application_mode == DVD_AUDIO_APP_MODE_KARAOKE);

            let audio_limit = nr_audio.min(p_pgc.audio_control.len());
            for idx in 0..audio_limit {
                let i_audio_control = p_pgc.audio_control[idx];
                if (i_audio_control & 0x8000) != 0 {
                    let i_position = ((i_audio_control & 0x7F00) >> 8) as i32;
                    backend.log_dbg(&format!("audio position  {i_position}"));
                    let p_audio = &vtsi_mat.vts_audio_attr[idx];
                    let i_id = match p_audio.audio_format {
                        0x00 => ((0x80 + i_position) as u16 | PS_PACKET_ID_MASK_VOB) as i32,
                        0x02 | 0x03 => 0xc000 + i_position,
                        0x04 => ((0xa0 + i_position) as u16 | PS_PACKET_ID_MASK_VOB) as i32,
                        0x06 => ((0x88 + i_position) as u16 | PS_PACKET_ID_MASK_VOB) as i32,
                        other => {
                            backend.log_err(&format!("unknown audio type {other:02x}"));
                            0
                        }
                    };
                    let desc = dvd_karaoke_description(p_audio, b_karaoke_vts);
                    backend.es_new(
                        i_id,
                        p_audio.lang_code,
                        p_audio.code_extension,
                        desc.as_deref(),
                    );
                }
            }

            state.clut.copy_from_slice(&p_pgc.palette);

            let spu_limit = (vtsi_mat.nr_of_vts_subp_streams as usize)
                .min(p_pgc.subp_control.len())
                .min(vtsi_mat.vts_subp_attr.len());
            for idx in 0..spu_limit {
                let i_spu_control = p_pgc.subp_control[idx];
                backend.log_dbg(&format!("spu {} 0x{:02x}", idx + 1, i_spu_control));

                if (i_spu_control & 0x8000_0000) != 0 {
                    let i_position = if attr.display_aspect_ratio != 0 {
                        match attr.permitted_df {
                            1 => i_spu_control & 0xff,
                            2 => (i_spu_control >> 8) & 0xff,
                            _ => (i_spu_control >> 16) & 0xff,
                        }
                    } else {
                        (i_spu_control >> 24) & 0x7f
                    };
                    let i_id = ((0x20 + i_position) as u16 | PS_PACKET_ID_MASK_VOB) as i32;
                    let subp = &vtsi_mat.vts_subp_attr[idx];
                    backend.es_new(i_id, subp.lang_code, subp.code_extension, None);
                }
            }
        }
    } else if i_title != -1 && i_title != state.i_title {
        return Err(VlcError::Generic("Couldn't set title".to_owned()));
    }

    if i_chapter >= 0 && i_chapter < state.i_chapters {
        let vts = state
            .vts_file
            .as_ref()
            .ok_or_else(|| VlcError::Generic("missing VTS".to_owned()))?;
        let ptt_srpt = vts
            .vts_ptt_srpt
            .as_ref()
            .ok_or_else(|| VlcError::Generic("missing vts_ptt_srpt".to_owned()))?;
        let ptt = ptt_srpt
            .title
            .get((state.i_ttn - 1) as usize)
            .and_then(|t| t.ptt.get(i_chapter as usize))
            .ok_or_else(|| VlcError::Generic("invalid chapter".to_owned()))?;

        let pgc_idx = (ptt.pgcn as usize).saturating_sub(1);
        let p_pgc = vts
            .vts_pgcit
            .as_ref()
            .and_then(|pgcit| pgcit.pgci_srp.get(pgc_idx))
            .map(|srp| srp.pgc.clone())
            .ok_or_else(|| VlcError::Generic("Couldn't set chapter".to_owned()))?;
        if p_pgc.cell_playback.is_empty() {
            return Err(VlcError::Generic("Couldn't set chapter".to_owned()));
        }

        let cur_cell = *p_pgc
            .program_map
            .get((ptt.pgn as usize).saturating_sub(1))
            .ok_or_else(|| VlcError::Generic("Couldn't set chapter".to_owned()))?
            as i32
            - 1;

        state.cur_pgc = Some(p_pgc.clone());
        state.cur_pgc_idx = Some(pgc_idx);
        state.i_cur_cell = cur_cell;
        state.i_chapter = i_chapter;
        dvd_read_find_cell(state);

        state.i_title_offset = 0;
        let start = state.i_title_start_cell.max(0) as usize;
        let end = (state.i_cur_cell.max(0) as usize).min(p_pgc.cell_playback.len());
        if start < end {
            for cell in &p_pgc.cell_playback[start..end] {
                state.i_title_offset += cell_sector_count(cell) as i32;
            }
        }

        state.i_pack_len = 0;
        let first_sect = p_pgc
            .cell_playback
            .get(state.i_cur_cell as usize)
            .map_or(0, |c| c.first_sector as i32);
        state.i_next_vobu = first_sect;
        state.i_cur_block = first_sect;

        if state.cur_chapter != i_chapter {
            state.updates |= INPUT_UPDATE_SEEKPOINT;
            state.cur_chapter = i_chapter;
        }
    } else if i_chapter != -1 {
        return Err(VlcError::Generic("Couldn't set chapter".to_owned()));
    }

    Ok(())
}

/// Populate title length and chapter seekpoint offsets (`DvdReadFillTitleTimes`).
pub fn dvd_read_fill_title_times(
    vts: &IfoHandle,
    i_ttn: i32,
    b_karaoke: bool,
    t: &mut InputTitle,
) {
    let (Some(ptt_srpt), Some(pgcit)) = (vts.vts_ptt_srpt.as_ref(), vts.vts_pgcit.as_ref()) else {
        return;
    };
    if i_ttn <= 0 || i_ttn as usize > ptt_srpt.title.len() {
        return;
    }

    let ptt = &ptt_srpt.title[(i_ttn - 1) as usize];
    if ptt.ptt.is_empty() {
        return;
    }

    let pgc_id = ptt.ptt[0].pgcn;
    if pgc_id == 0 || pgc_id as usize > pgcit.pgci_srp.len() {
        return;
    }

    let p_pgc = &pgcit.pgci_srp[(pgc_id - 1) as usize].pgc;
    if p_pgc.cell_playback.is_empty() || p_pgc.program_map.is_empty() {
        return;
    }

    let pgn = ptt.ptt[0].pgn;
    if pgn == 0 || pgn as usize > p_pgc.nr_of_programs as usize {
        return;
    }

    let start_cell = p_pgc.program_map[(pgn - 1) as usize] as i32 - 1;
    let end_cell = p_pgc.nr_of_cells as i32 - 1;
    if start_cell < 0 || start_cell > end_cell || (end_cell as usize) >= p_pgc.cell_playback.len() {
        return;
    }

    let mut length = 0;
    for cell in &p_pgc.cell_playback[start_cell as usize..=end_cell as usize] {
        if dvd_read_cell_timed(cell) {
            length += dvdtime_to_time(&cell.playback_time);
        }
    }
    t.length = length;

    let max_sp = t.seekpoint.len().min(ptt.ptt.len());
    let mut cell = start_cell;
    let mut offset = 0;
    for sj in 0..max_sp {
        let sj_pgn = ptt.ptt[sj].pgn;
        if ptt.ptt[sj].pgcn != pgc_id || sj_pgn == 0 || sj_pgn as usize > p_pgc.nr_of_programs as usize
        {
            break;
        }
        let chapter_cell = p_pgc.program_map[(sj_pgn - 1) as usize] as i32 - 1;
        while cell < chapter_cell && cell <= end_cell {
            if dvd_read_cell_timed(&p_pgc.cell_playback[cell as usize]) {
                offset += dvdtime_to_time(&p_pgc.cell_playback[cell as usize].playback_time);
            }
            cell += 1;
        }
        t.seekpoint[sj].time_offset = offset;

        if b_karaoke && chapter_cell >= 0 && chapter_cell <= end_cell {
            let cell_type = p_pgc.cell_playback[chapter_cell as usize].cell_type as usize;
            if let Some(Some(label)) = DVD_KARAOKE_CELL_TYPE.get(cell_type) {
                t.seekpoint[sj].name = Some(format!("Chapter {}: {label}", sj + 1));
            }
        }
    }
}

/// Discover all DVD-Video titles and chapters (`DvdReadDemuxTitles`).
pub fn dvd_read_demux_titles<B: DvdReadBackend>(
    state: &mut DvdReadState,
    backend: &mut B,
    _pi_angle: Option<&mut i32>,
) {
    let Some(tt_srpt) = state
        .vmg_file
        .as_ref()
        .and_then(|vmg| vmg.tt_srpt.clone())
    else {
        return;
    };

    let i_titles = tt_srpt.title.len();
    backend.log_dbg(&format!("number of titles: {i_titles}"));

    for (i, tinfo) in tt_srpt.title.iter().enumerate() {
        let i_chapters = tinfo.nr_of_ptts as usize;
        backend.log_dbg(&format!("title {i} has {i_chapters} chapters"));

        let sp_count = i_chapters.max(1);
        let mut t = InputTitle {
            name: None,
            length: 0,
            flags: 0,
            seekpoint: (0..sp_count).map(|_| Seekpoint::new()).collect(),
        };

        if let Ok(p_vts) = backend.ifo_open(tinfo.title_set_nr) {
            let b_karaoke = p_vts
                .vtsi_mat
                .as_ref()
                .is_some_and(|m| (m.vts_category & 0xf) == DVD_VTS_APP_KARAOKE);
            dvd_read_fill_title_times(&p_vts, tinfo.vts_ttn as i32, b_karaoke, &mut t);
            if b_karaoke {
                t.name = Some(format!("Karaoke song {}", i + 1));
            }
        }

        state.titles.push(t);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockBackend {
        vts_map: std::collections::HashMap<u8, IfoHandle>,
        es_events: Vec<(i32, u16, u8, Option<String>)>,
        reset_pcr_calls: usize,
        warnings: Vec<String>,
    }

    impl DvdReadBackend for MockBackend {
        fn ifo_open(&mut self, title_set_nr: u8) -> VlcResult<IfoHandle> {
            self.vts_map
                .get(&title_set_nr)
                .cloned()
                .ok_or_else(|| VlcError::NotFound(format!("VTS {title_set_nr}")))
        }

        fn open_title_vobs(&mut self, title_set_nr: u8) -> VlcResult<DvdFileHandle> {
            Ok(DvdFileHandle(title_set_nr as u64))
        }

        fn es_new(&mut self, id: i32, lang: u16, code_ext: u8, description: Option<&str>) {
            self.es_events
                .push((id, lang, code_ext, description.map(str::to_owned)));
        }

        fn es_reset_pcr(&mut self) {
            self.reset_pcr_calls += 1;
        }

        fn log_warn(&mut self, msg: &str) {
            self.warnings.push(msg.to_owned());
        }
    }

    fn bcd_time(h: u8, m: u8, s: u8, f_bcd: u8, fps_bits: u8) -> DvdTime {
        let to_bcd = |v: u8| ((v / 10) << 4) | (v % 10);
        DvdTime {
            hour: to_bcd(h),
            minute: to_bcd(m),
            second: to_bcd(s),
            frame_u: (fps_bits << 6) | (f_bcd & 0x3f),
        }
    }

    #[test]
    fn test_dvdtime_to_time_and_angle_cell_duration() {
        // 01:02:03 + 10 frames @ 25 fps (fps_bits=1 -> 25 fps => 400 ms)
        let dt = bcd_time(1, 2, 3, 0x10, 1);
        let ticks = dvdtime_to_time(&dt);
        assert_eq!(ticks, vlc_tick_from_sec(3723) + 400_000);

        let pgc = Pgc {
            nr_of_programs: 1,
            nr_of_cells: 3,
            playback_time: bcd_time(0, 0, 20, 0, 1),
            program_map: vec![1],
            cell_playback: vec![
                CellPlayback {
                    block_type: BLOCK_TYPE_ANGLE_BLOCK,
                    block_mode: BLOCK_MODE_FIRST_CELL,
                    playback_time: bcd_time(0, 0, 10, 0, 1),
                    first_sector: 0,
                    last_sector: 99,
                    ..CellPlayback::default()
                },
                CellPlayback {
                    block_type: BLOCK_TYPE_ANGLE_BLOCK,
                    block_mode: BLOCK_MODE_LAST_CELL,
                    playback_time: bcd_time(0, 0, 10, 0, 1),
                    first_sector: 100,
                    last_sector: 199,
                    ..CellPlayback::default()
                },
                CellPlayback {
                    block_type: 0,
                    block_mode: 0,
                    playback_time: bcd_time(0, 0, 5, 0, 1),
                    first_sector: 200,
                    last_sector: 249,
                    ..CellPlayback::default()
                },
            ],
            ..Pgc::default()
        };

        let state = DvdReadState {
            cur_pgc: Some(pgc),
            i_title_start_cell: 0,
            i_title_end_cell: 2,
            i_title_blocks: 250,
            ..DvdReadState::default()
        };

        // Second angle cell is ignored in timed duration => 10s + 5s = 15s
        assert_eq!(dvd_read_title_length(&state), vlc_tick_from_sec(15));
        assert_eq!(dvd_read_cell_start(&state, 2), vlc_tick_from_sec(10));
        // Seeking halfway through time (7.5s) hits 75% into cell 0 (75 blocks)
        assert_eq!(dvd_read_cell_aware_block(&state, 125), 75);
    }

    #[test]
    fn test_nav_pack_parsing_and_dsi_handling() {
        let mut sector = [0u8; 2048];
        sector[DVDREAD_PCI_START_BYTE - 7..DVDREAD_PCI_START_BYTE].copy_from_slice(&PCI_HEADER);
        // vobu_s_ptm = 90_000, vobu_e_ptm = 135_000
        sector[DVDREAD_PCI_START_BYTE + 12..DVDREAD_PCI_START_BYTE + 16]
            .copy_from_slice(&90_000u32.to_be_bytes());
        sector[DVDREAD_PCI_START_BYTE + 16..DVDREAD_PCI_START_BYTE + 20]
            .copy_from_slice(&135_000u32.to_be_bytes());

        sector[DSI_START_BYTE - 7..DSI_START_BYTE].copy_from_slice(&DSI_HEADER);
        // nv_pck_scr = 90_000
        sector[DSI_START_BYTE..DSI_START_BYTE + 4].copy_from_slice(&90_000u32.to_be_bytes());
        // nv_pck_lbn = 100
        sector[DSI_START_BYTE + 4..DSI_START_BYTE + 8].copy_from_slice(&100u32.to_be_bytes());
        // vobu_ea = 15
        sector[DSI_START_BYTE + 8..DSI_START_BYTE + 12].copy_from_slice(&15u32.to_be_bytes());
        // c_eltm = 00:00:02 @ 25 fps
        sector[DSI_START_BYTE + 28..DSI_START_BYTE + 32].copy_from_slice(&[0x00, 0x00, 0x02, 0x40]);
        // next_vobu = 16
        sector[DSI_START_BYTE + 314..DSI_START_BYTE + 318].copy_from_slice(&16u32.to_be_bytes());

        let mut state = DvdReadState {
            cur_pgc: Some(Pgc {
                nr_of_programs: 1,
                nr_of_cells: 1,
                cell_playback: vec![CellPlayback {
                    first_sector: 100,
                    last_sector: 300,
                    stc_discontinuity: true,
                    playback_time: bcd_time(0, 0, 10, 0, 1),
                    ..CellPlayback::default()
                }],
                ..Pgc::default()
            }),
            i_title_start_cell: 0,
            i_title_end_cell: 0,
            i_cur_cell: 0,
            i_angle: 1,
            ..DvdReadState::default()
        };
        let mut backend = MockBackend::default();

        dvd_read_handle_dsi(&mut state, &mut backend, &sector);
        assert_eq!(state.i_cur_block, 100);
        assert_eq!(state.i_pack_len, 15);
        assert_eq!(state.i_next_vobu, 116);
        assert_eq!(state.cell_ts.dvd, VLC_TICK_0 + vlc_tick_from_sec(2));
        assert_eq!(state.cell_ts.ps, from_scale(90_000));
        assert_eq!(
            dvd_read_timeline_base(&state),
            Some(vlc_tick_from_sec(2))
        );
    }

    #[test]
    fn test_time_map_offset_and_karaoke_descriptions() {
        let pgc = Pgc {
            nr_of_programs: 1,
            nr_of_cells: 1,
            playback_time: bcd_time(0, 0, 10, 0, 1),
            program_map: vec![1],
            cell_playback: vec![CellPlayback {
                first_sector: 500,
                last_sector: 699,
                playback_time: bcd_time(0, 0, 10, 0, 1),
                ..CellPlayback::default()
            }],
            ..Pgc::default()
        };
        let vts = IfoHandle {
            vts_pgcit: Some(Pgcit {
                pgci_srp: vec![PgciSrp { pgc: pgc.clone() }],
            }),
            vts_tmapt: Some(VtsTmapt {
                tmap: vec![VtsTmap {
                    tmu: 2,
                    map_ent: vec![520, 560 | 0x8000_0000],
                }],
            }),
            ..IfoHandle::default()
        };
        let state = DvdReadState {
            vts_file: Some(vts),
            cur_pgc: Some(pgc),
            cur_pgc_idx: Some(0),
            i_title_start_cell: 0,
            i_title_end_cell: 0,
            ..DvdReadState::default()
        };

        // At t = 3s with tmu = 2s: entry_time = 1s -> index 0 (sector 520 => offset 20)
        // Interpolates halfway between 520 and 560 => +20 => offset 40.
        assert_eq!(
            dvd_read_time_to_seek_offset(&state, vlc_tick_from_sec(3), 999),
            40
        );

        let attr = AudioAttr {
            application_mode: DVD_AUDIO_APP_MODE_KARAOKE,
            channels: 4,
            karaoke: KaraokeAudioInfo {
                channel_assignment: 5,
                version: 1,
                mc_intro: true,
                mode: true,
            },
            ..AudioAttr::default()
        };
        assert_eq!(
            dvd_karaoke_description(&attr, true).as_deref(),
            Some("Karaoke with separate guide melody and vocal, duet, MC intro, performance 2")
        );
    }

    #[test]
    fn test_demux_titles_set_area_and_seek() {
        let pgc = Pgc {
            nr_of_programs: 2,
            nr_of_cells: 2,
            playback_time: bcd_time(0, 0, 20, 0, 1),
            audio_control: [0x8100, 0, 0, 0, 0, 0, 0, 0],
            subp_control: {
                let mut arr = [0u32; 32];
                arr[0] = 0x8200_0000;
                arr
            },
            program_map: vec![1, 2],
            cell_playback: vec![
                CellPlayback {
                    cell_type: 2,
                    first_sector: 100,
                    last_sector: 199,
                    playback_time: bcd_time(0, 0, 10, 0, 1),
                    ..CellPlayback::default()
                },
                CellPlayback {
                    cell_type: 3,
                    first_sector: 200,
                    last_sector: 299,
                    playback_time: bcd_time(0, 0, 10, 0, 1),
                    ..CellPlayback::default()
                },
            ],
            ..Pgc::default()
        };

        let vts = IfoHandle {
            vtsi_mat: Some(VtsiMat {
                vts_category: DVD_VTS_APP_KARAOKE,
                vts_video_attr: VideoAttr {
                    video_format: 1, // PAL 576
                    display_aspect_ratio: 3, // 16:9
                    permitted_df: 0,
                    picture_size: 0, // 720
                },
                nr_of_vts_audio_streams: 1,
                vts_audio_attr: {
                    let mut arr = [AudioAttr::default(); 8];
                    arr[0] = AudioAttr {
                        audio_format: 0x00, // AC-3
                        application_mode: DVD_AUDIO_APP_MODE_KARAOKE,
                        channels: 1,
                        lang_code: 0x656e,
                        code_extension: 0,
                        karaoke: KaraokeAudioInfo::default(),
                    };
                    arr
                },
                nr_of_vts_subp_streams: 1,
                vts_subp_attr: {
                    let mut arr = [SubpAttr::default(); 32];
                    arr[0] = SubpAttr {
                        lang_code: 0x656e,
                        code_extension: DVD_SUBP_CODE_EXT_FORCED,
                    };
                    arr
                },
            }),
            vts_ptt_srpt: Some(VtsPttSrpt {
                title: vec![Ttu {
                    ptt: vec![
                        PttInfo { pgcn: 1, pgn: 1 },
                        PttInfo { pgcn: 1, pgn: 2 },
                    ],
                }],
            }),
            vts_pgcit: Some(Pgcit {
                pgci_srp: vec![PgciSrp { pgc }],
            }),
            vts_vobu_admap: Some(VobuAdmap {
                last_byte: VOBU_ADMAP_SIZE + 11,
                vobu_start_sectors: vec![100, 150, 200],
            }),
            ..IfoHandle::default()
        };

        let mut backend = MockBackend::default();
        backend.vts_map.insert(1, vts);

        let mut state = DvdReadState {
            vmg_file: Some(IfoHandle {
                tt_srpt: Some(TtSrpt {
                    title: vec![TitleInfo {
                        nr_of_angles: 1,
                        nr_of_ptts: 2,
                        title_set_nr: 1,
                        vts_ttn: 1,
                    }],
                }),
                ..IfoHandle::default()
            }),
            ..DvdReadState::default()
        };

        dvd_read_demux_titles(&mut state, &mut backend, None);
        assert_eq!(state.titles.len(), 1);
        assert_eq!(state.titles[0].name.as_deref(), Some("Karaoke song 1"));
        assert_eq!(state.titles[0].length, vlc_tick_from_sec(20));
        assert_eq!(
            state.titles[0].seekpoint[1].name.as_deref(),
            Some("Chapter 2: Song")
        );

        dvd_read_set_area(&mut state, &mut backend, 0, 0, 1).unwrap();
        assert_eq!(state.i_sar_num, 16 * 576);
        assert_eq!(state.i_sar_den, 9 * 720);
        assert_eq!(backend.es_events.len(), 3); // video + AC-3 audio + SPU

        dvd_read_seek(&mut state, &mut backend, 120).unwrap();
        assert_eq!(state.i_cur_cell, 1);
        assert_eq!(state.i_cur_block, 200);
        assert_eq!(state.i_chapter, 1);
        assert!(backend.reset_pcr_calls >= 2);
    }
}
