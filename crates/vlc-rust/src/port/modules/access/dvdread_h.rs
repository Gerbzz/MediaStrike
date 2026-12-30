//! Pure-Rust port of `videolan/vlc` `modules/access/dvdread.h`.
//!
//! DvdRead input module for VLC — shared types, state structures, and
//! operation dispatch interfaces for DVD-Video (`DVD_V`), DVD-Audio (`DVD_A`),
//! and DVD-Video Recording (`DVD_VR`).
//!
//! Upstream provenance:
//! - File: `modules/access/dvdread.h`
//! - Copyright (C) 2001-2025 VLC authors and VideoLAN
//! - Authors: Stéphane Borel <stef@via.ecp.fr>,
//!            Gildas Bazin <gbazin@videolan.org>,
//!            Saifelden Mohamed Ismail <saifeldenmi@gmail.com>
//! - License: GNU Lesser General Public License v2.1 or later
//!            (LGPL-2.1-or-later).

use crate::prelude::*;

/// Compile-time capability flag mirroring `DVDREAD_HAS_DVDVIDEORECORDING`
/// (`DVDREAD_VERSION > DVDREAD_VERSION_CODE(7, 0, 1)`).
pub const DVDREAD_HAS_DVDVIDEORECORDING: bool = true;

/// Compile-time capability flag mirroring `DVDREAD_HAS_DVDAUDIO`
/// (`DVDREAD_VERSION >= DVDREAD_VERSION_CODE(7, 0, 0)`).
pub const DVDREAD_HAS_DVDAUDIO: bool = true;

/// MPEG Program Stream end-of-stream code (`PS_STREAM_ID_END_STREAM`).
pub const PS_STREAM_ID_END_STREAM: u16 = 0xB9;
/// MPEG Program Stream pack header code (`PS_STREAM_ID_PACK_HEADER`).
pub const PS_STREAM_ID_PACK_HEADER: u16 = 0xBA;
/// MPEG Program Stream system header code (`PS_STREAM_ID_SYSTEM_HEADER`).
pub const PS_STREAM_ID_SYSTEM_HEADER: u16 = 0xBB;

/// Mask for VOB private stream 1 sub-IDs (`PS_PACKET_ID_MASK_VOB`).
pub const PS_PACKET_ID_MASK_VOB: u16 = 0xBD00;
/// Mask for DVD-Audio AOB private stream sub-IDs (`PS_PACKET_ID_MASK_AOB`).
pub const PS_PACKET_ID_MASK_AOB: u16 = 0xA000;
/// Mask for extended stream sub-IDs (`PS_PACKET_ID_MASK_EXTENDED`).
pub const PS_PACKET_ID_MASK_EXTENDED: u16 = 0xFD00;

/// Subpicture unit offset within VOB private stream 1 (`PS_SPU_ID_OFFSET`).
pub const PS_SPU_ID_OFFSET: u16 = PS_PACKET_ID_MASK_VOB | 0x20;
/// DVD-Audio AOB LPCM packet ID (`PS_AOB_PACKET_ID_LPCM`).
pub const PS_AOB_PACKET_ID_LPCM: u16 = PS_PACKET_ID_MASK_AOB | 0x00;
/// DVD-Audio AOB MLP packet ID (`PS_AOB_PACKET_ID_MLP`).
pub const PS_AOB_PACKET_ID_MLP: u16 = PS_PACKET_ID_MASK_AOB | 0x01;
/// DVD-Video VOB MLP packet ID (`PS_VOB_PACKET_ID_MLP`).
pub const PS_VOB_PACKET_ID_MLP: u16 = PS_PACKET_ID_MASK_VOB | 0xA1;

/// Number of track slots in `ps_track_t tk[PS_TK_COUNT]` from `modules/demux/mpeg/ps.h`:
/// `256 - 0xC0` normal streams + `256` VOB + `256` EVOB + `8` AOB = 584.
pub const PS_TK_COUNT: usize = 256 + 256 + 256 + 8 - 0xC0;

/// Number of entries in the DVD SPU color look-up table (`VIDEO_PALETTE_CLUT_COUNT`).
pub const VIDEO_PALETTE_CLUT_COUNT: usize = 16;

/// DVD media flavor (`dvd_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum DvdType {
    /// DVD-Video (`DVD_V = 0`).
    #[default]
    DvdV = 0,
    /// DVD-Audio (`DVD_A = 1`).
    DvdA = 1,
    /// DVD-Video Recording (`DVD_VR = 2`).
    DvdVr = 2,
}

/// Upstream C alias for [`DvdType`].
pub type dvd_type_t = DvdType;

/// Program Stream source classification (`enum ps_source` from `ps.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum PsSource {
    /// Generic PS/PES source (`PS_SOURCE_UNKNOWN`).
    #[default]
    Unknown = 0,
    /// DVD-Video VOB stream (`PS_SOURCE_VOB`).
    Vob = 1,
    /// DVD-Audio AOB stream (`PS_SOURCE_AOB`).
    Aob = 2,
}

/// Maps a MPEG Program Stream packet/substream ID (`>= 0xC0`) to its `tk` slot index.
///
/// Mirrors `ps_id_to_tk` in `modules/demux/mpeg/ps.h`. Returns `None` if `id`
/// does not map to a valid track slot.
pub const fn ps_id_to_tk(id: u32) -> Option<usize> {
    if id < 0xC0 {
        return None;
    }
    if id <= 0xFF {
        return Some((id - 0xC0) as usize);
    }
    let masked = (id & 0xFF00) as u16;
    if masked == PS_PACKET_ID_MASK_VOB {
        return Some(256 - 0xC0 + (id & 0xFF) as usize);
    }
    if masked == PS_PACKET_ID_MASK_EXTENDED {
        return Some(512 - 0xC0 + (id & 0xFF) as usize);
    }
    if masked == PS_PACKET_ID_MASK_AOB {
        return Some(768 - 0xC0 + (id & 0x07) as usize);
    }
    None
}

/// Per-elementary-stream Program Stream track state (`ps_track_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PsTrack {
    pub b_configured: bool,
    pub b_updated: bool,
    pub i_skip: i32,
    pub i_id: i32,
    pub i_next_block_flags: i32,
    /// Opaque ES output track identifier (`es_out_id_t *`).
    pub es_id: Option<u32>,
    /// Elementary stream category (`es_format_t::i_cat`).
    pub category: EsCategory,
    /// Elementary stream codec FourCC (`es_format_t::i_codec`).
    pub codec: VlcFourcc,
    pub i_first_pts: VlcTick,
    pub i_last_pts: VlcTick,
}

impl Default for PsTrack {
    fn default() -> Self {
        Self {
            b_configured: false,
            b_updated: false,
            i_skip: 0,
            i_id: 0,
            i_next_block_flags: 0,
            es_id: None,
            category: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            i_first_pts: VLC_TICK_INVALID,
            i_last_pts: VLC_TICK_INVALID,
        }
    }
}

/// Upstream C alias for [`PsTrack`].
pub type ps_track_t = PsTrack;

/// Resets an array/slice of [`PsTrack`] entries (`ps_track_init`).
pub fn ps_track_init(tracks: &mut [PsTrack]) {
    for tk in tracks.iter_mut() {
        *tk = PsTrack::default();
    }
}

/// Seekpoint within a DVD title (`seekpoint_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputSeekpoint {
    pub name: String,
    pub time_offset: VlcTick,
}

/// Title descriptor (`input_title_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputTitle {
    pub name: String,
    pub length: VlcTick,
    pub flags: u32,
    pub seekpoints: Vec<InputSeekpoint>,
}

/// Upstream C alias for [`InputTitle`].
pub type input_title_t = InputTitle;

/// Opaque handle representing an opened `dvd_reader_t` disc/image session.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DvdReaderHandle {
    pub path: String,
    pub id: u64,
}

/// Opaque handle representing an opened `dvd_file_t` title/menu VOB/AOB file.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DvdFileHandle {
    pub title_set: i32,
    pub size_blocks: u32,
}

/// Opaque handle representing an opened `ifo_handle_t` (VMG/VTS/AMG/ATS/VR IFO).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct IfoHandle {
    pub title_set: i32,
    pub is_vmg: bool,
}

/// Video Title Set Title Search Pointer Table (`tt_srpt_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TtSrpt {
    pub nr_of_srpts: u16,
}

/// Program Chain (`pgc_t`) metadata snapshot.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Pgc {
    pub nr_of_programs: u8,
    pub nr_of_cells: u8,
    pub playback_time_ticks: VlcTick,
}

/// DVD-Audio Title Record (`atsi_title_record_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AtsiTitleRecord {
    pub title_nr: u16,
    pub nr_of_tracks: u8,
    pub first_sector: u32,
    pub last_sector: u32,
}

/// DVD-VR Program Chain General Information (`pgc_gi_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PgcGi {
    pub nr_of_programs: u16,
}

/// DVD-VR User-Defined PGC Information Table (`ud_pgcit_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct UdPgcit {
    pub nr_of_pgcs: u16,
}

/// DVD-VR Program Information (`pgi_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Pgi {
    pub program_number: u16,
    pub nr_of_cells: u16,
}

/// DVD-VR VOBU address map (`vobu_map_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VobuMap {
    pub start_sector: u32,
    pub end_sector: u32,
    pub vobu_offsets: Vec<u32>,
}

/// Data Search Information (`dsi_t`) parsed from a DVD navigation pack.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DsiPack {
    /// Logical block number of this NV/DSI pack (`dsi_gi.nv_pck_lbn`).
    pub nv_pck_lbn: u32,
    /// Presentation start time of VOBU (`vobu_s_ptm`, 90 kHz).
    pub vobu_s_ptm: u32,
    /// Presentation end time of VOBU (`vobu_e_ptm`, 90 kHz).
    pub vobu_e_ptm: u32,
    /// Current VOB ID (`vobu_vob_idn`).
    pub vobu_vob_idn: u16,
    /// Current Cell ID (`vobu_c_idn`).
    pub vobu_c_idn: u8,
    /// Next VOBU relative offset (`sri.next_vobu`).
    pub next_vobu: u32,
}

/// DVD-Video domain tables (`DVD_V`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DvdVideoTables {
    pub p_tt_srpt: Option<TtSrpt>,
    pub p_cur_pgc: Option<Pgc>,
}

/// DVD-Audio domain tables (`DVD_A`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DvdAudioTables {
    pub p_title_table: Option<Vec<AtsiTitleRecord>>,
}

/// DVD-Video Recording domain tables (`DVD_VR`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DvdVrTables {
    pub pgc_gi: Option<PgcGi>,
    pub ud_pgcit: Option<UdPgcit>,
    pub p_cur_pgi: Option<Pgi>,
}

/// Safe Rust tagged union replacing the `union` inside `demux_sys_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DvdDomainTables {
    Video(DvdVideoTables),
    Audio(DvdAudioTables),
    VideoRecording(DvdVrTables),
}

impl DvdDomainTables {
    /// Creates the default domain table variant for a [`DvdType`].
    pub fn for_type(dvd_type: DvdType) -> Self {
        match dvd_type {
            DvdType::DvdV => Self::Video(DvdVideoTables::default()),
            DvdType::DvdA => Self::Audio(DvdAudioTables::default()),
            DvdType::DvdVr => Self::VideoRecording(DvdVrTables::default()),
        }
    }

    /// Returns the corresponding [`DvdType`] discriminant.
    pub fn dvd_type(&self) -> DvdType {
        match self {
            Self::Video(_) => DvdType::DvdV,
            Self::Audio(_) => DvdType::DvdA,
            Self::VideoRecording(_) => DvdType::DvdVr,
        }
    }
}

/// PS/DVD anchor pair for rebasing PS SCR/PTS onto the disc timeline.
///
/// - `dvd`: accumulated cell playback time from title start.
/// - `ps`: matching SCR from the first PS pack of that cell.
/// Both are [`VLC_TICK_INVALID`] until the first pack of a cell is seen.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CellTimestampAnchor {
    pub dvd: VlcTick,
    pub ps: VlcTick,
}

impl Default for CellTimestampAnchor {
    fn default() -> Self {
        Self {
            dvd: VLC_TICK_INVALID,
            ps: VLC_TICK_INVALID,
        }
    }
}

impl CellTimestampAnchor {
    /// Creates an invalidated cell timestamp anchor.
    pub const fn new() -> Self {
        Self {
            dvd: VLC_TICK_INVALID,
            ps: VLC_TICK_INVALID,
        }
    }

    /// Resets both `dvd` and `ps` anchors to [`VLC_TICK_INVALID`].
    pub fn reset(&mut self) {
        self.dvd = VLC_TICK_INVALID;
        self.ps = VLC_TICK_INVALID;
    }

    /// Returns `true` when both `dvd` and `ps` anchors are valid.
    pub const fn is_valid(&self) -> bool {
        self.dvd != VLC_TICK_INVALID && self.ps != VLC_TICK_INVALID
    }
}

/// Format-specific hooks used by shared `Control()` / `Demux()` paths (`dvdread_ops_t`).
pub trait DvdReadOps: Send + Sync {
    /// Selects the active title, chapter, and angle (`set_area`).
    fn set_area(
        &self,
        sys: &mut DvdReadDemuxSys,
        title: i32,
        chapter: i32,
        angle: i32,
    ) -> VlcResult<()>;

    /// Seeks to the requested logical sector (`seek`).
    fn seek(&self, sys: &mut DvdReadDemuxSys, sector: u32) -> VlcResult<()>;

    /// Locates the cell containing the current block (`find_cell`).
    fn find_cell(&self, sys: &mut DvdReadDemuxSys);

    /// Returns the total playback length of the current title (`title_length`).
    fn title_length(&self, sys: &DvdReadDemuxSys) -> VlcTick;

    /// Populates title/chapter metadata into `sys.titles` (`demux_titles`).
    fn demux_titles(&self, sys: &mut DvdReadDemuxSys, default_angle: &mut i32);

    /// Computes the timeline base tick if available (`timeline_base`).
    fn timeline_base(&self, sys: &DvdReadDemuxSys) -> Option<VlcTick>;

    /// Converts a target playback timestamp and base block into a seek sector offset.
    fn time_to_seek_offset(&self, sys: &DvdReadDemuxSys, time: VlcTick, block: u32) -> u32;

    /// Returns the MPEG Program Stream source kind (`ps_source`).
    fn ps_source(&self) -> PsSource;

    /// Adjusts timestamp anchoring using a demuxed PS pack/block (`adjust_anchor`).
    fn adjust_anchor(&self, sys: &mut DvdReadDemuxSys, block: &mut VlcFrame);

    /// Whether opening this media type requires a VTS/ATS IFO (`requires_vts`).
    fn requires_vts(&self) -> bool;
}

/// Function-pointer table mirroring `dvdread_ops_t` in `modules/access/dvdread.h`.
#[derive(Copy, Clone)]
pub struct DvdReadOpsTable {
    pub set_area: fn(&mut DvdReadDemuxSys, i32, i32, i32) -> VlcResult<()>,
    pub seek: fn(&mut DvdReadDemuxSys, u32) -> VlcResult<()>,
    pub find_cell: fn(&mut DvdReadDemuxSys),
    pub title_length: fn(&DvdReadDemuxSys) -> VlcTick,
    pub demux_titles: fn(&mut DvdReadDemuxSys, &mut i32),
    pub timeline_base: fn(&DvdReadDemuxSys) -> Option<VlcTick>,
    pub time_to_seek_offset: fn(&DvdReadDemuxSys, VlcTick, u32) -> u32,
    pub ps_source: fn() -> PsSource,
    pub adjust_anchor: fn(&mut DvdReadDemuxSys, &mut VlcFrame),
    pub requires_vts: bool,
}

/// Upstream C alias for [`DvdReadOpsTable`].
pub type dvdread_ops_t = DvdReadOpsTable;

impl DvdReadOps for DvdReadOpsTable {
    fn set_area(
        &self,
        sys: &mut DvdReadDemuxSys,
        title: i32,
        chapter: i32,
        angle: i32,
    ) -> VlcResult<()> {
        (self.set_area)(sys, title, chapter, angle)
    }

    fn seek(&self, sys: &mut DvdReadDemuxSys, sector: u32) -> VlcResult<()> {
        (self.seek)(sys, sector)
    }

    fn find_cell(&self, sys: &mut DvdReadDemuxSys) {
        (self.find_cell)(sys);
    }

    fn title_length(&self, sys: &DvdReadDemuxSys) -> VlcTick {
        (self.title_length)(sys)
    }

    fn demux_titles(&self, sys: &mut DvdReadDemuxSys, default_angle: &mut i32) {
        (self.demux_titles)(sys, default_angle);
    }

    fn timeline_base(&self, sys: &DvdReadDemuxSys) -> Option<VlcTick> {
        (self.timeline_base)(sys)
    }

    fn time_to_seek_offset(&self, sys: &DvdReadDemuxSys, time: VlcTick, block: u32) -> u32 {
        (self.time_to_seek_offset)(sys, time, block)
    }

    fn ps_source(&self) -> PsSource {
        (self.ps_source)()
    }

    fn adjust_anchor(&self, sys: &mut DvdReadDemuxSys, block: &mut VlcFrame) {
        (self.adjust_anchor)(sys, block);
    }

    fn requires_vts(&self) -> bool {
        self.requires_vts
    }
}

/// Shared DVDRead demuxer state (`struct demux_sys_t`).
#[derive(Clone)]
pub struct DvdReadDemuxSys {
    /* DVDRead state */
    pub p_dvdread: Option<DvdReaderHandle>,
    pub p_title: Option<DvdFileHandle>,

    pub p_vmg_file: Option<IfoHandle>,
    pub p_vts_file: Option<IfoHandle>,

    pub updates: u32,
    pub i_title: i32,
    pub cur_title: i32,
    pub i_chapter: i32,
    pub i_chapters: i32,
    pub cur_chapter: i32,
    pub i_angle: i32,
    pub i_angles: i32,

    pub dvd_type: DvdType,
    pub tables: DvdDomainTables,

    pub dsi_pack: DsiPack,
    pub i_ttn: i32,

    pub i_pack_len: i32,
    pub i_cur_block: i32,
    pub i_next_vobu: i32,

    pub i_mux_rate: i32,

    /* Current title start/end blocks */
    pub i_title_start_block: i32,
    pub i_title_end_block: i32,
    pub i_title_blocks: u32,
    pub i_title_offset: i32,

    pub i_title_start_cell: i32,
    pub i_title_end_cell: i32,
    pub i_cur_cell: i32,
    pub i_next_cell: i32,

    /// PS/DVD anchor pair for rebasing PS SCR/PTS onto the disc timeline.
    pub cell_ts: CellTimestampAnchor,

    /// DVD-Video: presentation end of the last VOBU, 90 kHz, for the
    /// continuity test of `DvdReadAnchorVobu`; `b_vobu_e_ptm` is `false` when unknown.
    pub i_vobu_e_ptm: u32,
    pub b_vobu_e_ptm: bool,

    /* Track */
    pub tk: Vec<PsTrack>,

    pub i_titles: i32,
    pub titles: Vec<InputTitle>,

    /* Video */
    pub i_sar_num: i32,
    pub i_sar_den: i32,

    /* SPU */
    pub clut: [u32; VIDEO_PALETTE_CLUT_COUNT],
    pub ops: Option<&'static dyn DvdReadOps>,
}

/// Upstream C alias for [`DvdReadDemuxSys`].
pub type demux_sys_t = DvdReadDemuxSys;

impl DvdReadDemuxSys {
    /// Initializes a new [`DvdReadDemuxSys`] for the given [`DvdType`].
    pub fn new(dvd_type: DvdType) -> Self {
        Self {
            p_dvdread: None,
            p_title: None,
            p_vmg_file: None,
            p_vts_file: None,
            updates: 0,
            i_title: 0,
            cur_title: 0,
            i_chapter: 0,
            i_chapters: 0,
            cur_chapter: 0,
            i_angle: 0,
            i_angles: 0,
            dvd_type,
            tables: DvdDomainTables::for_type(dvd_type),
            dsi_pack: DsiPack::default(),
            i_ttn: 0,
            i_pack_len: 0,
            i_cur_block: 0,
            i_next_vobu: 0,
            i_mux_rate: 0,
            i_title_start_block: 0,
            i_title_end_block: 0,
            i_title_blocks: 0,
            i_title_offset: 0,
            i_title_start_cell: 0,
            i_title_end_cell: 0,
            i_cur_cell: 0,
            i_next_cell: 0,
            cell_ts: CellTimestampAnchor::new(),
            i_vobu_e_ptm: 0,
            b_vobu_e_ptm: false,
            tk: vec![PsTrack::default(); PS_TK_COUNT],
            i_titles: 0,
            titles: Vec::new(),
            i_sar_num: 0,
            i_sar_den: 0,
            clut: [0; VIDEO_PALETTE_CLUT_COUNT],
            ops: None,
        }
    }

    /// Resets cell timestamp anchor state (`DvdReadResetCellTs`).
    pub fn reset_cell_ts(&mut self) {
        dvd_read_reset_cell_ts(self);
    }

    /// Re-initializes all Program Stream tracks (`ps_track_init`).
    pub fn init_tracks(&mut self) {
        ps_track_init(&mut self.tk);
    }
}

impl Default for DvdReadDemuxSys {
    fn default() -> Self {
        Self::new(DvdType::DvdV)
    }
}

/// Resets the cell timestamp anchor and VOBU end-PTM continuity state.
///
/// Exact port of `static inline void DvdReadResetCellTs( demux_sys_t *p_sys )`
/// from `modules/access/dvdread.h`.
pub fn dvd_read_reset_cell_ts(p_sys: &mut DvdReadDemuxSys) {
    p_sys.cell_ts.dvd = VLC_TICK_INVALID;
    p_sys.cell_ts.ps = VLC_TICK_INVALID;
    p_sys.b_vobu_e_ptm = false;
}

/// Upstream C name alias for [`dvd_read_reset_cell_ts`].
#[inline]
pub fn DvdReadResetCellTs(p_sys: &mut DvdReadDemuxSys) {
    dvd_read_reset_cell_ts(p_sys);
}

/// Module-level entry points and shared helper contract declared in `modules/access/dvdread.h`:
/// - `OpenCommonDvdread`
/// - `OpenVideoRecording`
/// - `OpenAudio`
/// - `DvdVRGetProgramSectorSpan`
/// - `DvdReadESNew`
/// - `DvdReadHandleDSI`
pub trait DvdReadModule {
    /// Opens a DVDRead demuxer for a given [`DvdType`] and [`DvdReadOps`] implementation.
    fn open_common_dvdread(
        &self,
        dvd_type: DvdType,
        ops: &'static dyn DvdReadOps,
    ) -> VlcResult<DvdReadDemuxSys>;

    /// Opens a DVD-Video Recording (`DVD_VR`) demuxer instance.
    fn open_video_recording(&self) -> VlcResult<DvdReadDemuxSys>;

    /// Opens a DVD-Audio (`DVD_A`) demuxer instance.
    fn open_audio(&self) -> VlcResult<DvdReadDemuxSys>;

    /// Computes the sector span of the active DVD-VR program within a VOBU map.
    fn dvd_vr_get_program_sector_span(&self, sys: &DvdReadDemuxSys, vobu_map: &VobuMap) -> u32;

    /// Registers/updates an elementary stream in `sys.tk` (`DvdReadESNew`).
    fn dvd_read_es_new(
        &self,
        sys: &mut DvdReadDemuxSys,
        id: i32,
        lang: i32,
        code_ext: i32,
        description: Option<&str>,
    );

    /// Parses and applies a DVD DSI navigation packet (`DvdReadHandleDSI`).
    fn dvd_read_handle_dsi(&self, sys: &mut DvdReadDemuxSys, data: &[u8]);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_set_area(
        sys: &mut DvdReadDemuxSys,
        title: i32,
        chapter: i32,
        angle: i32,
    ) -> VlcResult<()> {
        if title < 0 || chapter < 0 || angle < 0 {
            return Err(VlcError::InvalidArg("negative DVD area coordinate".into()));
        }
        sys.cur_title = title;
        sys.cur_chapter = chapter;
        sys.i_angle = angle;
        Ok(())
    }

    fn dummy_seek(sys: &mut DvdReadDemuxSys, sector: u32) -> VlcResult<()> {
        sys.i_cur_block = sector as i32;
        Ok(())
    }

    fn dummy_find_cell(sys: &mut DvdReadDemuxSys) {
        sys.i_cur_cell = sys.i_title_start_cell;
    }

    fn dummy_title_length(_sys: &DvdReadDemuxSys) -> VlcTick {
        vlc_tick_from_sec(120)
    }

    fn dummy_demux_titles(sys: &mut DvdReadDemuxSys, default_angle: &mut i32) {
        *default_angle = 1;
        sys.i_titles = sys.titles.len() as i32;
    }

    fn dummy_timeline_base(sys: &DvdReadDemuxSys) -> Option<VlcTick> {
        if sys.cell_ts.is_valid() {
            Some(sys.cell_ts.dvd)
        } else {
            None
        }
    }

    fn dummy_time_to_seek_offset(_sys: &DvdReadDemuxSys, time: VlcTick, block: u32) -> u32 {
        let secs = sec_from_vlc_tick(time).max(0) as u32;
        block.saturating_add(secs)
    }

    fn dummy_ps_source() -> PsSource {
        PsSource::Vob
    }

    fn dummy_adjust_anchor(sys: &mut DvdReadDemuxSys, block: &mut VlcFrame) {
        if sys.cell_ts.is_valid() && block.pts != VLC_TICK_INVALID {
            block.pts = block.pts.saturating_sub(sys.cell_ts.ps).saturating_add(sys.cell_ts.dvd);
        }
    }

    static TEST_VIDEO_OPS: DvdReadOpsTable = DvdReadOpsTable {
        set_area: dummy_set_area,
        seek: dummy_seek,
        find_cell: dummy_find_cell,
        title_length: dummy_title_length,
        demux_titles: dummy_demux_titles,
        timeline_base: dummy_timeline_base,
        time_to_seek_offset: dummy_time_to_seek_offset,
        ps_source: dummy_ps_source,
        adjust_anchor: dummy_adjust_anchor,
        requires_vts: true,
    };

    #[test]
    fn dvd_types_and_domain_tables_match_c_enum() {
        assert_eq!(DvdType::DvdV as u8, 0);
        assert_eq!(DvdType::DvdA as u8, 1);
        assert_eq!(DvdType::DvdVr as u8, 2);
        assert!(DVDREAD_HAS_DVDAUDIO);
        assert!(DVDREAD_HAS_DVDVIDEORECORDING);

        assert_eq!(DvdDomainTables::for_type(DvdType::DvdV).dvd_type(), DvdType::DvdV);
        assert_eq!(DvdDomainTables::for_type(DvdType::DvdA).dvd_type(), DvdType::DvdA);
        assert_eq!(DvdDomainTables::for_type(DvdType::DvdVr).dvd_type(), DvdType::DvdVr);
    }

    #[test]
    fn ps_constants_and_track_mapping_work() {
        assert_eq!(PS_TK_COUNT, 584);
        assert_eq!(VIDEO_PALETTE_CLUT_COUNT, 16);

        assert_eq!(ps_id_to_tk(0xBF), None);
        assert_eq!(ps_id_to_tk(0xC0), Some(0));
        assert_eq!(ps_id_to_tk(0xE0), Some(0x20));
        assert_eq!(ps_id_to_tk(0xBD80), Some(256 - 0xC0 + 0x80));
        assert_eq!(ps_id_to_tk(0xFD55), Some(512 - 0xC0 + 0x55));
        assert_eq!(ps_id_to_tk(PS_AOB_PACKET_ID_MLP as u32), Some(768 - 0xC0 + 1));
    }

    #[test]
    fn reset_cell_ts_clears_anchors_and_vobu_flag() {
        let mut sys = DvdReadDemuxSys::new(DvdType::DvdV);
        assert_eq!(sys.tk.len(), PS_TK_COUNT);
        assert_eq!(sys.clut.len(), VIDEO_PALETTE_CLUT_COUNT);
        assert!(!sys.cell_ts.is_valid());
        assert!(!sys.b_vobu_e_ptm);

        sys.cell_ts.dvd = vlc_tick_from_sec(10);
        sys.cell_ts.ps = vlc_tick_from_sec(2);
        sys.i_vobu_e_ptm = 90_000;
        sys.b_vobu_e_ptm = true;
        sys.i_cur_block = 42;
        assert!(sys.cell_ts.is_valid());

        DvdReadResetCellTs(&mut sys);
        assert_eq!(sys.cell_ts.dvd, VLC_TICK_INVALID);
        assert_eq!(sys.cell_ts.ps, VLC_TICK_INVALID);
        assert!(!sys.cell_ts.is_valid());
        assert!(!sys.b_vobu_e_ptm);
        // Unrelated demuxer state remains untouched.
        assert_eq!(sys.i_vobu_e_ptm, 90_000);
        assert_eq!(sys.i_cur_block, 42);
    }

    #[test]
    fn ops_vtable_dispatch_updates_state() {
        let mut sys = DvdReadDemuxSys::new(DvdType::DvdV);
        sys.ops = Some(&TEST_VIDEO_OPS);
        sys.i_title_start_cell = 3;

        let ops = sys.ops.expect("ops vtable installed");
        assert!(ops.requires_vts());
        assert_eq!(ops.ps_source(), PsSource::Vob);
        assert_eq!(ops.title_length(&sys), vlc_tick_from_sec(120));
        assert_eq!(ops.timeline_base(&sys), None);

        ops.set_area(&mut sys, 1, 2, 1).unwrap();
        assert_eq!((sys.cur_title, sys.cur_chapter, sys.i_angle), (1, 2, 1));
        assert!(ops.set_area(&mut sys, -1, 0, 0).is_err());

        ops.seek(&mut sys, 1024).unwrap();
        assert_eq!(sys.i_cur_block, 1024);

        ops.find_cell(&mut sys);
        assert_eq!(sys.i_cur_cell, 3);

        sys.cell_ts.dvd = vlc_tick_from_sec(30);
        sys.cell_ts.ps = vlc_tick_from_sec(5);
        assert_eq!(ops.timeline_base(&sys), Some(vlc_tick_from_sec(30)));
        assert_eq!(ops.time_to_seek_offset(&sys, vlc_tick_from_sec(15), 100), 115);

        let mut frame = VlcFrame::new(vec![0x00, 0x00, 0x01, 0xBA]);
        frame.pts = vlc_tick_from_sec(7);
        ops.adjust_anchor(&mut sys, &mut frame);
        assert_eq!(frame.pts, vlc_tick_from_sec(32));
    }
}
