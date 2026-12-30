//! Pure-Rust port of `videolan/vlc` `modules/access/dvdread_vr.c`.
//!
//! DVD-VideoRecording (DVD-VR) support for the dvdread input module.
//!
//! Upstream provenance:
//! - Source file: `modules/access/dvdread_vr.c`
//! - Copyright (C) 2024-2025 VLC authors and VideoLAN
//! - Author: Saifelden Mohamed Ismail <saifeldenmi@gmail.com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Window (in VOBUs from program start) within which sparse `time_infos`
/// entries are snapped to directly during seek/chapter operations.
pub const DVDVR_EARLY_SNAP_VOBU_WINDOW: u32 = 4;

/// Sector size mask for DVD-VR VOBU entries (low 10 bits; upper 6 bits unknown).
pub const DVDVR_VOBU_SIZE_MASK: u32 = 0x3ff;

/// `PS_SOURCE_UNKNOWN` from `modules/demux/mpeg/ps.h`.
pub const PS_SOURCE_UNKNOWN: i32 = 0;
/// `PS_SOURCE_VOB` from `modules/demux/mpeg/ps.h`.
pub const PS_SOURCE_VOB: i32 = 1;
/// `PS_SOURCE_AOB` from `modules/demux/mpeg/ps.h`.
pub const PS_SOURCE_AOB: i32 = 2;

/// `INPUT_UPDATE_TITLE` from `include/vlc_demux.h`.
pub const INPUT_UPDATE_TITLE: u32 = 0x0010;
/// `INPUT_UPDATE_SEEKPOINT` from `include/vlc_demux.h`.
pub const INPUT_UPDATE_SEEKPOINT: u32 = 0x0020;

/// `PS_TK_COUNT` from `modules/demux/mpeg/ps.h`:
/// 256 - 0xC0 normal + 256 VOB + 256 EVOB + 8 AOB.
pub const PS_TK_COUNT: usize = 256 + 256 + 256 + 8 - 0xc0;

/// Convert a 90 kHz MPEG presentation timestamp delta to `VlcTick` (`FROM_SCALE_NZ`).
pub const fn from_scale_nz(ptm: i64) -> VlcTick {
    (ptm * 100) / 9
}

/// Disc format type (`dvd_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DvdType {
    #[default]
    DvdV = 0,
    DvdA = 1,
    DvdVr = 2,
}

/// Program stream source kind (`enum ps_source`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PsSource {
    #[default]
    Unknown = 0,
    Vob = 1,
    Aob = 2,
}

/// 90 kHz presentation timestamp wrapper (`ptm_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Ptm {
    pub ptm: u32,
}

/// Per-VOBU metadata entry (`vobu_info_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VobuInfo {
    pub vobu_size: u32,
}

/// Sparse time-map entry (`time_info_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TimeInfo {
    pub vobu_entn: u32,
    pub vobu_adr: u32,
}

/// DVD-VR VOBU map (`vobu_map_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VobuMap {
    pub vob_offset: u32,
    pub vobu_infos: Vec<VobuInfo>,
    pub time_infos: Vec<TimeInfo>,
}

/// Program general information header (`pgi_t::header`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PgiHeader {
    pub vob_v_s_ptm: Ptm,
    pub vob_v_e_ptm: Ptm,
}

/// Recorded VOB program entry (`pgi_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Pgi {
    pub header: PgiHeader,
    pub map: VobuMap,
}

/// Program chain general information table (`pgc_gi_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PgcGi {
    pub pgi: Vec<Pgi>,
}

/// Cell entry point (`m_c_epi_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct CellEntryPoint {
    pub ep_ptm: Ptm,
}

/// Movie cell general information (`m_c_gi_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct McGi {
    pub m_vobi_srpn: u16,
    pub c_epi_n: u16,
    pub c_v_s_ptm: Ptm,
    pub m_c_epi: Vec<CellEntryPoint>,
}

/// User-defined program chain item (`ud_pgci_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UdPgci {
    pub nr_of_programs: u16,
    pub title: Vec<u8>,
    pub label: Vec<u8>,
}

/// User-defined program chain information table (`ud_pgcit_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UdPgcit {
    pub ud_pgci_items: Vec<UdPgci>,
    pub m_c_gi: Vec<McGi>,
}

/// Real-Time Audio/Video Video Manager Information (`rtav_vmgi_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct RtavVmgi {
    pub txt_encoding: u8,
}

/// Video Manager IFO handle (`ifo_handle_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VmgFile {
    pub rtav_vmgi: Option<RtavVmgi>,
}

/// PS/DVD anchor pair for rebasing PS SCR/PTS onto the disc timeline.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CellTs {
    pub dvd: VlcTick,
    pub ps: VlcTick,
}

impl Default for CellTs {
    fn default() -> Self {
        Self {
            dvd: VLC_TICK_INVALID,
            ps: VLC_TICK_INVALID,
        }
    }
}

/// Elementary stream track state (`ps_track_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PsTrack {
    pub b_configured: bool,
    pub es_id: Option<usize>,
    pub category: EsCategory,
    pub codec: VlcFourcc,
}

/// Seekpoint within a title (`seekpoint_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Seekpoint {
    pub time_offset: VlcTick,
}

/// Title descriptor (`input_title_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputTitle {
    pub name: Option<String>,
    pub length: VlcTick,
    pub seekpoints: Vec<Seekpoint>,
}

/// Demuxer state (`demux_sys_t`) for DVDRead / DVD-VR.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DvdDemuxSys {
    pub dvd_type: DvdType,
    pub title_open: bool,
    pub p_vmg_file: Option<VmgFile>,
    pub updates: u32,
    pub i_title: i32,
    pub cur_title: i32,
    pub i_chapter: i32,
    pub i_chapters: i32,
    pub cur_chapter: i32,
    pub pgc_gi: Option<PgcGi>,
    pub ud_pgcit: Option<UdPgcit>,
    pub cur_pgi_index: Option<usize>,
    pub i_pack_len: i32,
    pub i_cur_block: u32,
    pub i_title_blocks: u32,
    pub i_title_offset: u32,
    pub i_title_start_cell: i32,
    pub i_title_end_cell: i32,
    pub i_cur_cell: i32,
    pub i_next_cell: i32,
    pub cell_ts: CellTs,
    pub b_vobu_e_ptm: bool,
    pub tk: Vec<PsTrack>,
    pub titles: Vec<InputTitle>,
}

impl Default for DvdDemuxSys {
    fn default() -> Self {
        Self {
            dvd_type: DvdType::DvdVr,
            title_open: false,
            p_vmg_file: None,
            updates: 0,
            i_title: -1,
            cur_title: -1,
            i_chapter: 0,
            i_chapters: 0,
            cur_chapter: 0,
            pgc_gi: None,
            ud_pgcit: None,
            cur_pgi_index: None,
            i_pack_len: 0,
            i_cur_block: 0,
            i_title_blocks: 0,
            i_title_offset: 0,
            i_title_start_cell: -1,
            i_title_end_cell: -1,
            i_cur_cell: -1,
            i_next_cell: -1,
            cell_ts: CellTs::default(),
            b_vobu_e_ptm: false,
            tk: vec![PsTrack::default(); PS_TK_COUNT],
            titles: Vec::new(),
        }
    }
}

impl DvdDemuxSys {
    /// `DvdReadResetCellTs`: clear cell timestamp anchors and VOBU end PTM flag.
    pub fn reset_cell_ts(&mut self) {
        self.cell_ts.dvd = VLC_TICK_INVALID;
        self.cell_ts.ps = VLC_TICK_INVALID;
        self.b_vobu_e_ptm = false;
    }
}

/// Host environment callbacks for DVDRead / ES output operations.
pub trait DvdVrEnv {
    /// Close the currently open `VR_MOVIE.VRO` title file (`DVDCloseFile`).
    fn close_title(&mut self, sys: &mut DvdDemuxSys) {
        sys.title_open = false;
    }

    /// Open `VR_MOVIE.VRO` (`DVDOpenFile(..., DVD_READ_TITLE_VOBS)`).
    fn open_title_vobs(&mut self, sys: &mut DvdDemuxSys) -> VlcResult<()> {
        sys.title_open = true;
        Ok(())
    }

    /// Delete an elementary stream from `es_out` (`es_out_Del`).
    fn es_out_del(&mut self, _es_id: usize) {}

    /// Reset PCR on `es_out` (`es_out_Control(out, ES_OUT_RESET_PCR)`).
    fn es_out_reset_pcr(&mut self) {}

    /// Convert raw disc bytes from `charset` to UTF-8 (`FromCharset`).
    fn from_charset(&self, charset: &str, data: &[u8]) -> Option<String> {
        decode_charset_bytes(charset, data)
    }

    /// Open common dvdread demuxer (`OpenCommonDvdread`).
    fn open_common_dvdread(
        &mut self,
        sys: &mut DvdDemuxSys,
        dvd_type: DvdType,
        _ops: Option<&DvdReadOps>,
    ) -> VlcResult<()> {
        sys.dvd_type = dvd_type;
        Ok(())
    }
}

/// Default pure-Rust host environment implementation.
#[derive(Debug, Default)]
pub struct DefaultDvdVrEnv {
    pub pcr_resets: u64,
    pub deleted_es: Vec<usize>,
}

impl DvdVrEnv for DefaultDvdVrEnv {
    fn es_out_del(&mut self, es_id: usize) {
        self.deleted_es.push(es_id);
    }

    fn es_out_reset_pcr(&mut self) {
        self.pcr_resets += 1;
    }
}

/// Format-specific operations table (`dvdread_ops_t`).
#[derive(Copy, Clone)]
pub struct DvdReadOps {
    pub set_area: fn(&mut DvdDemuxSys, &mut dyn DvdVrEnv, i32, i32, i32) -> VlcResult<()>,
    pub seek: fn(&mut DvdDemuxSys, &mut dyn DvdVrEnv, u32) -> VlcResult<()>,
    pub find_cell: fn(&mut DvdDemuxSys),
    pub title_length: fn(&DvdDemuxSys) -> VlcTick,
    pub demux_titles: fn(&mut DvdDemuxSys, &dyn DvdVrEnv, Option<&mut i32>),
    pub timeline_base: fn(&DvdDemuxSys) -> Option<VlcTick>,
    pub time_to_seek_offset: fn(&DvdDemuxSys, VlcTick, u32) -> u32,
    pub ps_source: fn() -> i32,
    pub adjust_anchor: fn(&mut DvdDemuxSys, &VlcFrame),
    pub requires_vts: bool,
}

/// Sum the sector sizes of the first `vobu` VOBUs in `map`.
///
/// Mirrors `DvdVRVobuSector`.
pub fn dvd_vr_vobu_sector(map: &VobuMap, vobu: u32) -> u32 {
    let limit = (vobu as usize).min(map.vobu_infos.len());
    map.vobu_infos[..limit]
        .iter()
        .fold(0u32, |sector, info| {
            sector.saturating_add(info.vobu_size & DVDVR_VOBU_SIZE_MASK)
        })
}

/// Return the total sector span of a VR program's VOBU map.
///
/// DVD-VR has no flat VOBU address map like `VOBU_ADMAP` in DVD-Video, so the
/// span is the sum of the VOBU sizes. Returns 0 when the map has no VOBUs.
///
/// Mirrors `DvdVRGetProgramSectorSpan`.
pub fn dvd_vr_get_program_sector_span(_sys: &DvdDemuxSys, map: &VobuMap) -> u32 {
    dvd_vr_vobu_sector(map, map.vobu_infos.len() as u32)
}

/// Compute the starting cell index of `i_title` inside `ud_pgcit`.
///
/// Mirrors `DvdVRTitleFirstCell`.
pub fn dvd_vr_title_first_cell(ud_pgcit: &UdPgcit, i_title: i32) -> Option<u16> {
    if i_title < 0 {
        return None;
    }
    let idx = i_title as usize;
    if idx >= ud_pgcit.ud_pgci_items.len() {
        return None;
    }

    let mut cell: u32 = 0;
    for item in &ud_pgcit.ud_pgci_items[..idx] {
        cell = cell.checked_add(u32::from(item.nr_of_programs))?;
    }

    let title_progs = u32::from(ud_pgcit.ud_pgci_items[idx].nr_of_programs);
    if title_progs == 0 || (cell as usize).saturating_add(title_progs as usize) > ud_pgcit.m_c_gi.len()
    {
        return None;
    }

    u16::try_from(cell).ok()
}

/// Compute a recorded program's duration in `VlcTick` from its 90 kHz start/end PTM.
///
/// Mirrors `DvdVRProgramDuration`.
pub fn dvd_vr_program_duration(pgi: &Pgi) -> VlcTick {
    if pgi.header.vob_v_e_ptm.ptm <= pgi.header.vob_v_s_ptm.ptm {
        return 0;
    }
    let delta_ptm = pgi.header.vob_v_e_ptm.ptm - pgi.header.vob_v_s_ptm.ptm;
    from_scale_nz(i64::from(delta_ptm))
}

/// Verify that `time_infos` in `map` are non-empty, within `total_sectors`, and monotone.
///
/// Mirrors `DvdVRTimeInfosSane`.
pub fn dvd_vr_time_infos_sane(map: &VobuMap, total_sectors: u32) -> bool {
    if map.time_infos.is_empty() || total_sectors == 0 {
        return false;
    }

    let mut prev: u32 = 0;
    for ti in &map.time_infos {
        let adr = ti.vobu_adr;
        if adr >= total_sectors || adr < prev {
            return false;
        }
        prev = adr;
    }
    true
}

/// Map a timestamp `t` within the active title to a VOBU offset.
///
/// Mirrors `DvdVRReadTimeToVobuOffset`.
pub fn dvd_vr_read_time_to_vobu_offset(sys: &DvdDemuxSys, t: VlcTick) -> u32 {
    if sys.dvd_type != DvdType::DvdVr
        || sys.i_title_start_cell < 0
        || sys.i_title_end_cell <= sys.i_title_start_cell
    {
        return 0;
    }
    let (Some(pgc_gi), Some(ud_pgcit)) = (&sys.pgc_gi, &sys.ud_pgcit) else {
        return 0;
    };

    let mut acc: VlcTick = 0;
    let mut vobu_acc: u32 = 0;
    let end_cell = (sys.i_title_end_cell as usize).min(ud_pgcit.m_c_gi.len());
    let start_cell = (sys.i_title_start_cell as usize).min(end_cell);

    for cell in &ud_pgcit.m_c_gi[start_cell..end_cell] {
        let srpn = cell.m_vobi_srpn;
        if srpn == 0 || (srpn as usize) > pgc_gi.pgi.len() {
            return vobu_acc;
        }

        let pgi = &pgc_gi.pgi[(srpn - 1) as usize];
        let vobus = pgi.map.vobu_infos.len() as u32;
        if vobus == 0 {
            continue;
        }

        let dur = dvd_vr_program_duration(pgi);
        if dur <= 0 {
            continue;
        }

        if acc.saturating_add(dur) >= t {
            let within = (t - acc).max(0);
            let within_vobu =
                ((i128::from(within) * i128::from(vobus)) / i128::from(dur)) as u32;
            return vobu_acc.saturating_add(within_vobu);
        }

        acc = acc.saturating_add(dur);
        vobu_acc = vobu_acc.saturating_add(vobus);
    }

    if sys.i_title_blocks > 0 {
        sys.i_title_blocks - 1
    } else {
        0
    }
}

/// Select a DVD-VR title and/or chapter.
///
/// Mirrors `DvdVRReadSetArea`.
pub fn dvd_vr_read_set_area(
    sys: &mut DvdDemuxSys,
    env: &mut dyn DvdVrEnv,
    i_title: i32,
    i_chapter: i32,
    _i_angle: i32,
) -> VlcResult<()> {
    let nr_of_pgci = sys
        .ud_pgcit
        .as_ref()
        .map(|u| u.ud_pgci_items.len())
        .ok_or_else(|| VlcError::Generic("missing ud_pgcit".to_owned()))?;

    if i_title >= 0 && (i_title as usize) >= nr_of_pgci {
        return Err(VlcError::Generic("title index out of range".to_owned()));
    }

    let i_titles = sys.titles.len() as i32;
    if i_title >= 0 && i_title < i_titles && i_title != sys.i_title {
        if sys.title_open {
            env.close_title(sys);
        }
        env.open_title_vobs(sys)?;

        let (pgc_gi, ud_pgcit) = match (&sys.pgc_gi, &sys.ud_pgcit) {
            (Some(p), Some(u)) => (p, u),
            _ => return Err(VlcError::Generic("missing DVD-VR tables".to_owned())),
        };

        let first_cell = dvd_vr_title_first_cell(ud_pgcit, i_title)
            .ok_or_else(|| VlcError::Generic(format!("invalid cells for title {i_title}")))?;

        let i_start_cell = i32::from(first_cell);
        sys.i_title_start_cell = i_start_cell;
        sys.i_cur_cell = i_start_cell;

        let i_end_cell = i_start_cell + i32::from(ud_pgcit.ud_pgci_items[i_title as usize].nr_of_programs);
        sys.i_title_end_cell = i_end_cell;

        if (i_end_cell as usize) > pgc_gi.pgi.len() || (i_end_cell as usize) > ud_pgcit.m_c_gi.len() {
            return Err(VlcError::Generic(format!(
                "invalid end cell {i_end_cell} for title {i_title}"
            )));
        }

        let start = i_start_cell as usize;
        let end = i_end_cell as usize;

        sys.i_chapters = 0;
        for cell in &ud_pgcit.m_c_gi[start..end] {
            sys.i_chapters += if cell.c_epi_n != 0 {
                i32::from(cell.c_epi_n)
            } else {
                1
            };
        }

        let m_vobi_srpn = ud_pgcit.m_c_gi[start].m_vobi_srpn;
        if m_vobi_srpn == 0 || (m_vobi_srpn as usize) > pgc_gi.pgi.len() {
            return Err(VlcError::Generic(format!(
                "invalid m_vobi_srpn {m_vobi_srpn} for cell {i_start_cell}"
            )));
        }

        let cur_pgi_idx = (m_vobi_srpn - 1) as usize;
        sys.cur_pgi_index = Some(cur_pgi_idx);
        sys.i_cur_block = pgc_gi.pgi[cur_pgi_idx].map.vob_offset;

        let mut title_blocks: u32 = 0;
        for cell in &ud_pgcit.m_c_gi[start..end] {
            let srpn = cell.m_vobi_srpn;
            if srpn == 0 || (srpn as usize) > pgc_gi.pgi.len() {
                return Err(VlcError::Generic(format!(
                    "invalid m_vobi_srpn {srpn} in title {i_title}"
                )));
            }
            title_blocks = title_blocks
                .saturating_add(pgc_gi.pgi[(srpn - 1) as usize].map.vobu_infos.len() as u32);
        }

        sys.i_title_blocks = title_blocks;
        sys.i_title_offset = 0;
        sys.i_pack_len = 0;
        sys.reset_cell_ts();
        sys.i_title = i_title;

        for tk in &mut sys.tk {
            if tk.b_configured {
                if let Some(es_id) = tk.es_id.take() {
                    env.es_out_del(es_id);
                }
                tk.category = EsCategory::Unknown;
                tk.codec = VlcFourcc::default();
            }
            tk.b_configured = false;
        }

        env.es_out_reset_pcr();

        if sys.cur_title != i_title {
            sys.updates |= INPUT_UPDATE_TITLE | INPUT_UPDATE_SEEKPOINT;
            sys.cur_title = i_title;
            sys.cur_chapter = 0;
        }
    } else if i_title != -1 && i_title != sys.i_title {
        return Err(VlcError::Generic("couldn't set title".to_owned()));
    }

    if i_chapter >= 0 && i_chapter < sys.i_chapters {
        let (pgc_gi, ud_pgcit) = match (&sys.pgc_gi, &sys.ud_pgcit) {
            (Some(p), Some(u)) => (p, u),
            _ => return Err(VlcError::Generic("missing DVD-VR tables".to_owned())),
        };

        if sys.i_title_start_cell < 0
            || sys.i_title_end_cell < sys.i_title_start_cell
            || (sys.i_title_end_cell as usize) > ud_pgcit.m_c_gi.len()
        {
            return Err(VlcError::Generic("invalid title cell range".to_owned()));
        }

        let start = sys.i_title_start_cell as usize;
        let end = sys.i_title_end_cell as usize;
        let mut accum_chapter: i32 = 0;
        let mut found: Option<(u32, u16)> = None;

        'search: for cell in &ud_pgcit.m_c_gi[start..end] {
            let n_ep = cell.c_epi_n;
            if n_ep == 0 {
                if accum_chapter == i_chapter {
                    found = Some((cell.c_v_s_ptm.ptm, cell.m_vobi_srpn));
                    break 'search;
                }
                accum_chapter += 1;
            } else {
                let ep_count = usize::from(n_ep).min(cell.m_c_epi.len());
                for ep in &cell.m_c_epi[..ep_count] {
                    if accum_chapter == i_chapter {
                        found = Some((ep.ep_ptm.ptm, cell.m_vobi_srpn));
                        break 'search;
                    }
                    accum_chapter += 1;
                }
            }
        }

        let (chapter_ptm, chapter_program) =
            found.ok_or_else(|| VlcError::Generic("chapter entry point not found".to_owned()))?;

        if chapter_program == 0 || (chapter_program as usize) > pgc_gi.pgi.len() {
            return Err(VlcError::Generic("invalid chapter program".to_owned()));
        }

        let chapter_pgi = &pgc_gi.pgi[(chapter_program - 1) as usize];
        let map = &chapter_pgi.map;

        let relative_ptm =
            i64::from(chapter_ptm) - i64::from(chapter_pgi.header.vob_v_s_ptm.ptm);
        let total_pts = i64::from(chapter_pgi.header.vob_v_e_ptm.ptm)
            - i64::from(chapter_pgi.header.vob_v_s_ptm.ptm);
        let total_sectors = dvd_vr_get_program_sector_span(sys, map);
        let nr_vobu = map.vobu_infos.len() as u32;

        let mut within_vobu: u32 = 0;
        if total_pts > 0 && relative_ptm >= 0 && total_sectors > 0 && nr_vobu > 0 {
            within_vobu =
                ((i128::from(relative_ptm) * i128::from(nr_vobu)) / i128::from(total_pts)) as u32;
        }
        if nr_vobu > 0 && within_vobu >= nr_vobu {
            within_vobu = nr_vobu - 1;
        }

        let mut snap_sector = dvd_vr_vobu_sector(map, within_vobu);
        if within_vobu < DVDVR_EARLY_SNAP_VOBU_WINDOW
            && dvd_vr_time_infos_sane(map, total_sectors)
        {
            let mut idx = 0usize;
            while idx + 1 < map.time_infos.len()
                && map.time_infos[idx + 1].vobu_entn <= within_vobu
            {
                idx += 1;
            }
            snap_sector = map.time_infos[idx].vobu_adr;
        }

        let chapter_offset = map.vob_offset.saturating_add(snap_sector);
        sys.i_cur_block = chapter_offset;
        sys.i_pack_len = if total_sectors > snap_sector {
            (total_sectors - snap_sector) as i32
        } else {
            1
        };
        sys.i_chapter = i_chapter;
        sys.cur_chapter = i_chapter;

        let mut found_cell: i32 = -1;
        for (offset, cell) in ud_pgcit.m_c_gi[start..end].iter().enumerate() {
            if cell.m_vobi_srpn == chapter_program {
                found_cell = sys.i_title_start_cell + offset as i32;
                break;
            }
        }
        if found_cell < sys.i_title_start_cell {
            return Err(VlcError::Generic("chapter cell not found".to_owned()));
        }

        let mut title_offset: u32 = 0;
        for cell in &ud_pgcit.m_c_gi[start..(found_cell as usize)] {
            let s = cell.m_vobi_srpn;
            if s == 0 || (s as usize) > pgc_gi.pgi.len() {
                return Err(VlcError::Generic("invalid m_vobi_srpn".to_owned()));
            }
            title_offset =
                title_offset.saturating_add(pgc_gi.pgi[(s - 1) as usize].map.vobu_infos.len() as u32);
        }
        title_offset = title_offset.saturating_add(within_vobu);

        sys.i_cur_cell = found_cell;
        sys.i_title_offset = title_offset;
        sys.reset_cell_ts();
        env.es_out_reset_pcr();

        return Ok(());
    } else if i_chapter != -1 {
        return Err(VlcError::Generic("couldn't set chapter".to_owned()));
    }

    Ok(())
}

/// Update `i_next_cell` and active chapter based on `i_cur_cell`.
///
/// Mirrors `DvdVRFindCell`.
pub fn dvd_vr_find_cell(sys: &mut DvdDemuxSys) {
    sys.i_next_cell = sys.i_cur_cell + 1;

    if sys.i_cur_cell >= sys.i_title_end_cell || sys.i_title < 0 || sys.i_title_start_cell < 0 {
        return;
    }
    let Some(ud_pgcit) = &sys.ud_pgcit else {
        return;
    };
    let title_idx = sys.i_title as usize;
    if title_idx >= ud_pgcit.ud_pgci_items.len() {
        return;
    }

    let mut chapter: i32 = 0;
    let nr = usize::from(ud_pgcit.ud_pgci_items[title_idx].nr_of_programs);
    let cell_base = sys.i_title_start_cell;

    for i in 0..nr {
        let cell_idx = cell_base + i as i32;
        if cell_idx == sys.i_cur_cell {
            break;
        }
        let Some(cell) = ud_pgcit.m_c_gi.get(cell_idx as usize) else {
            break;
        };
        chapter += if cell.c_epi_n != 0 {
            i32::from(cell.c_epi_n)
        } else {
            1
        };
    }

    if chapter >= sys.i_chapters {
        chapter = if sys.i_chapters > 0 {
            sys.i_chapters - 1
        } else {
            0
        };
    }

    if chapter != sys.i_chapter {
        sys.i_chapter = chapter;
        if sys.cur_chapter != chapter {
            sys.updates |= INPUT_UPDATE_SEEKPOINT;
            sys.cur_chapter = chapter;
        }
    }
}

/// Compute the total length of `program` (title index) in `VlcTick`.
///
/// Mirrors `DVDVRGetTitleLength`.
pub fn dvd_vr_get_title_length(pgc_gi: &PgcGi, ud_pgcit: &UdPgcit, program: i32) -> VlcTick {
    if program < 0 || (program as usize) >= ud_pgcit.ud_pgci_items.len() {
        return 0;
    }

    let nr_of_programs = usize::from(ud_pgcit.ud_pgci_items[program as usize].nr_of_programs);
    let Some(first_cell) = dvd_vr_title_first_cell(ud_pgcit, program) else {
        return 0;
    };
    let first = usize::from(first_cell);
    if first.saturating_add(nr_of_programs) > pgc_gi.pgi.len() {
        return 0;
    }

    let mut length_ptm: u64 = 0;
    for pgi in &pgc_gi.pgi[first..(first + nr_of_programs)] {
        let delta = pgi
            .header
            .vob_v_e_ptm
            .ptm
            .wrapping_sub(pgi.header.vob_v_s_ptm.ptm);
        length_ptm = length_ptm.saturating_add(u64::from(delta));
    }

    from_scale_nz(length_ptm as i64)
}

/// Seek to `i_block_offset` (VOBU offset from title start) in the active title.
///
/// Mirrors `DvdVRReadSeek`.
pub fn dvd_vr_read_seek(
    sys: &mut DvdDemuxSys,
    env: &mut dyn DvdVrEnv,
    i_block_offset: u32,
) -> VlcResult<()> {
    let (pgc_gi, ud_pgcit) = match (&sys.pgc_gi, &sys.ud_pgcit) {
        (Some(p), Some(u)) => (p, u),
        _ => return Err(VlcError::Generic("missing DVD-VR tables".to_owned())),
    };

    if sys.i_title < 0
        || (sys.i_title as usize) >= ud_pgcit.ud_pgci_items.len()
        || sys.i_title_start_cell < 0
    {
        return Err(VlcError::Generic("invalid active title".to_owned()));
    }

    let cell_base = sys.i_title_start_cell;
    let nr = i32::from(ud_pgcit.ud_pgci_items[sys.i_title as usize].nr_of_programs);
    if (cell_base as usize).saturating_add(nr as usize) > ud_pgcit.m_c_gi.len() {
        return Err(VlcError::Generic("invalid cell range".to_owned()));
    }

    let mut i_chapter: i32 = 0;
    let mut vobu_accum: u32 = 0;
    let mut found_cell = false;

    for c in 0..nr {
        let cell_idx = cell_base + c;
        let cell = &ud_pgcit.m_c_gi[cell_idx as usize];
        let srpn = cell.m_vobi_srpn;
        if srpn == 0 || (srpn as usize) > pgc_gi.pgi.len() {
            return Err(VlcError::Generic("invalid m_vobi_srpn".to_owned()));
        }
        let cell_vobus = pgc_gi.pgi[(srpn - 1) as usize].map.vobu_infos.len() as u32;

        if i_block_offset < vobu_accum.saturating_add(cell_vobus) {
            sys.i_cur_cell = cell_idx;
            found_cell = true;
            break;
        }
        vobu_accum = vobu_accum.saturating_add(cell_vobus);
        i_chapter += if cell.c_epi_n != 0 {
            i32::from(cell.c_epi_n)
        } else {
            1
        };
    }

    if !found_cell {
        sys.i_cur_cell = sys.i_title_end_cell;
        sys.i_pack_len = 0;
        sys.i_title_offset = sys.i_title_blocks;
        sys.reset_cell_ts();
        env.es_out_reset_pcr();
        return Ok(());
    }

    if i_chapter < sys.i_chapters && sys.cur_chapter != i_chapter {
        sys.updates |= INPUT_UPDATE_SEEKPOINT;
        sys.cur_chapter = i_chapter;
    }

    if sys.i_cur_cell < cell_base || sys.i_cur_cell >= cell_base + nr {
        return Err(VlcError::Generic("cur_cell out of range".to_owned()));
    }

    let cur_srpn = ud_pgcit.m_c_gi[sys.i_cur_cell as usize].m_vobi_srpn;
    if cur_srpn == 0 || (cur_srpn as usize) > pgc_gi.pgi.len() {
        return Err(VlcError::Generic("invalid cur_srpn".to_owned()));
    }

    let map = &pgc_gi.pgi[(cur_srpn - 1) as usize].map;
    let mut within_program = i_block_offset - vobu_accum;
    let total_sectors = dvd_vr_get_program_sector_span(sys, map);
    let nr_vobu = map.vobu_infos.len() as u32;
    if nr_vobu > 0 && within_program >= nr_vobu {
        within_program = nr_vobu - 1;
    }

    let raw_sector = dvd_vr_vobu_sector(map, within_program);
    let mut sector = raw_sector;
    if within_program < DVDVR_EARLY_SNAP_VOBU_WINDOW && dvd_vr_time_infos_sane(map, total_sectors)
    {
        let mut idx = 0usize;
        while idx + 1 < map.time_infos.len() && map.time_infos[idx + 1].vobu_adr <= raw_sector {
            idx += 1;
        }
        sector = map.time_infos[idx].vobu_adr;
    }

    if sector >= total_sectors {
        sector = if total_sectors > 0 {
            total_sectors - 1
        } else {
            0
        };
    }

    sys.i_cur_block = map.vob_offset.saturating_add(sector);
    sys.i_pack_len = if total_sectors > sector {
        (total_sectors - sector) as i32
    } else {
        1
    };
    sys.i_title_offset = i_block_offset;
    sys.i_chapter = i_chapter;
    sys.reset_cell_ts();
    env.es_out_reset_pcr();

    Ok(())
}

/// Map a DVD-VR `txt_encoding` code byte to an IANA/iconv charset name.
///
/// Mirrors `ParseTxtEncoding`.
pub const fn parse_txt_encoding(txt_encoding: u8) -> &'static str {
    match txt_encoding {
        0x00 => "ASCII",
        0x01 => "ISO646-JP",
        0x10 => "JIS_C6220-1969-RO",
        0x11 => "ISO_8859-1",
        0x12 => "SHIFT_JIS",
        _ => "ISO_8859-15",
    }
}

/// Return the duration of the active title.
///
/// Mirrors `DvdVRReadTitleLength`.
pub fn dvd_vr_read_title_length(sys: &DvdDemuxSys) -> VlcTick {
    if sys.cur_title < 0 || (sys.cur_title as usize) >= sys.titles.len() {
        return 0;
    }
    sys.titles[sys.cur_title as usize].length
}

/// Compute the accumulated DVD playback time base for the current block position.
///
/// Mirrors `DvdVRReadTimelineBase`.
pub fn dvd_vr_read_timeline_base(sys: &DvdDemuxSys) -> Option<VlcTick> {
    if sys.i_title_start_cell < 0
        || sys.i_cur_cell < 0
        || sys.i_title_start_cell > sys.i_cur_cell
        || sys.i_cur_cell >= sys.i_title_end_cell
    {
        return None;
    }

    let (pgc_gi, ud_pgcit) = match (&sys.pgc_gi, &sys.ud_pgcit) {
        (Some(p), Some(u)) => (p, u),
        _ => return None,
    };

    if (sys.i_title_end_cell as usize) > ud_pgcit.m_c_gi.len() {
        return None;
    }

    let mut cell_dvd_time: VlcTick = 0;
    let start = sys.i_title_start_cell as usize;
    let cur = sys.i_cur_cell as usize;

    for cell in &ud_pgcit.m_c_gi[start..cur] {
        let srpn = cell.m_vobi_srpn;
        if srpn == 0 || (srpn as usize) > pgc_gi.pgi.len() {
            return None;
        }
        let scan_pgi = &pgc_gi.pgi[(srpn - 1) as usize];
        let scan_dur = dvd_vr_program_duration(scan_pgi);
        if scan_dur <= 0 {
            return None;
        }
        cell_dvd_time = cell_dvd_time.saturating_add(scan_dur);
    }

    let srpn = ud_pgcit.m_c_gi[cur].m_vobi_srpn;
    if srpn == 0 || (srpn as usize) > pgc_gi.pgi.len() {
        return None;
    }

    let pgi = &pgc_gi.pgi[(srpn - 1) as usize];
    let program_duration = dvd_vr_program_duration(pgi);
    if program_duration <= 0 {
        return None;
    }

    let total_sectors = dvd_vr_get_program_sector_span(sys, &pgi.map);
    if total_sectors > 0 && !pgi.map.vobu_infos.is_empty() {
        let within_sectors = (i64::from(sys.i_cur_block) - i64::from(pgi.map.vob_offset))
            .clamp(0, i64::from(total_sectors) - 1);

        let mut vobu: usize = 0;
        let mut sector: i64 = 0;
        while vobu + 1 < pgi.map.vobu_infos.len() {
            sector += i64::from(pgi.map.vobu_infos[vobu].vobu_size & DVDVR_VOBU_SIZE_MASK);
            if sector > within_sectors {
                break;
            }
            vobu += 1;
        }

        let frac = (i128::from(program_duration) * i128::from(vobu as u64))
            / i128::from(pgi.map.vobu_infos.len() as u64);
        cell_dvd_time = cell_dvd_time.saturating_add(frac as VlcTick);
    }

    Some(cell_dvd_time)
}

/// Convert a target playback timestamp to a VOBU seek offset.
///
/// Mirrors `DvdVRReadTimeToSeekOffset`.
pub fn dvd_vr_read_time_to_seek_offset(
    sys: &DvdDemuxSys,
    time: VlcTick,
    _i_block_offset: u32,
) -> u32 {
    dvd_vr_read_time_to_vobu_offset(sys, time)
}

/// Return the MPEG-PS source kind for DVD-VR (`PS_SOURCE_VOB`).
///
/// Mirrors `DvdVRReadPsSource`.
pub const fn dvd_vr_read_ps_source() -> i32 {
    PS_SOURCE_VOB
}

/// Pull the PS cell timestamp anchor back to the earliest DTS/PTS seen on `pkt`.
///
/// Mirrors `DvdVRReadAdjustAnchor`.
pub fn dvd_vr_read_adjust_anchor(sys: &mut DvdDemuxSys, pkt: &VlcFrame) {
    if sys.cell_ts.dvd == VLC_TICK_INVALID || sys.cell_ts.ps == VLC_TICK_INVALID {
        return;
    }

    let mut anchor = sys.cell_ts.ps;
    if pkt.dts != VLC_TICK_INVALID && pkt.dts < anchor {
        anchor = pkt.dts;
    }
    if pkt.pts != VLC_TICK_INVALID && pkt.pts < anchor {
        anchor = pkt.pts;
    }
    if anchor < sys.cell_ts.ps {
        sys.cell_ts.ps = anchor;
    }
}

/// Build the title and seekpoint table from `ud_pgcit` and `pgc_gi`.
///
/// Mirrors `DvdVRReadDemuxTitles`.
pub fn dvd_vr_read_demux_titles(
    sys: &mut DvdDemuxSys,
    env: &dyn DvdVrEnv,
    _pi_angle: Option<&mut i32>,
) {
    let (Some(pgc_gi), Some(ud_pgcit)) = (&sys.pgc_gi, &sys.ud_pgcit) else {
        return;
    };

    let txt_encoding = sys
        .p_vmg_file
        .and_then(|vmg| vmg.rtav_vmgi)
        .map(|rtav| rtav.txt_encoding)
        .unwrap_or(0xff);
    let disc_charset = parse_txt_encoding(txt_encoding);

    let mut new_titles = Vec::with_capacity(ud_pgcit.ud_pgci_items.len());

    for (i, item) in ud_pgcit.ud_pgci_items.iter().enumerate() {
        let Some(first_cell) = dvd_vr_title_first_cell(ud_pgcit, i as i32) else {
            continue;
        };

        let cell_base = usize::from(first_cell);
        let nr = usize::from(item.nr_of_programs);
        let title_bytes = trim_nul_bytes(&item.title);
        let converted_title = env.from_charset(disc_charset, title_bytes);

        let name = match converted_title {
            Some(s) if !s.is_empty() => Some(s),
            _ => {
                let label_bytes = trim_nul_bytes(&item.label);
                Some(String::from_utf8_lossy(label_bytes).into_owned())
            }
        };

        let length = dvd_vr_get_title_length(pgc_gi, ud_pgcit, i as i32);
        let mut seekpoints = Vec::new();
        let mut cell_start: VlcTick = 0;

        for cell in &ud_pgcit.m_c_gi[cell_base..(cell_base + nr)] {
            if cell.m_vobi_srpn == 0 || usize::from(cell.m_vobi_srpn) > pgc_gi.pgi.len() {
                break;
            }
            let pgi = &pgc_gi.pgi[usize::from(cell.m_vobi_srpn - 1)];
            let title_base = from_scale_nz(i64::from(pgi.header.vob_v_s_ptm.ptm)) - cell_start;
            cell_start = cell_start.saturating_add(dvd_vr_program_duration(pgi));

            if cell.c_epi_n > 0 {
                let ep_count = usize::from(cell.c_epi_n).min(cell.m_c_epi.len());
                for ep in &cell.m_c_epi[..ep_count] {
                    let ep_time = from_scale_nz(i64::from(ep.ep_ptm.ptm)) - title_base;
                    seekpoints.push(Seekpoint {
                        time_offset: ep_time.max(0),
                    });
                }
            } else {
                let cell_time = from_scale_nz(i64::from(cell.c_v_s_ptm.ptm)) - title_base;
                seekpoints.push(Seekpoint {
                    time_offset: cell_time.max(0),
                });
            }
        }

        new_titles.push(InputTitle {
            name,
            length,
            seekpoints,
        });
    }

    sys.titles.extend(new_titles);
}

/// Static operations table for DVD-VR (`DvdVRReadOps`).
pub const DVD_VR_READ_OPS: DvdReadOps = DvdReadOps {
    set_area: dvd_vr_read_set_area,
    seek: dvd_vr_read_seek,
    find_cell: dvd_vr_find_cell,
    title_length: dvd_vr_read_title_length,
    demux_titles: dvd_vr_read_demux_titles,
    timeline_base: dvd_vr_read_timeline_base,
    time_to_seek_offset: dvd_vr_read_time_to_seek_offset,
    ps_source: dvd_vr_read_ps_source,
    adjust_anchor: dvd_vr_read_adjust_anchor,
    requires_vts: false,
};

/// Entry point for opening a DVD-VR demuxer (`OpenVideoRecording`).
pub fn open_video_recording(sys: &mut DvdDemuxSys, env: &mut dyn DvdVrEnv) -> VlcResult<()> {
    env.open_common_dvdread(sys, DvdType::DvdVr, None)
}

fn trim_nul_bytes(bytes: &[u8]) -> &[u8] {
    match bytes.iter().position(|&b| b == 0) {
        Some(pos) => &bytes[..pos],
        None => bytes,
    }
}

fn decode_charset_bytes(charset: &str, data: &[u8]) -> Option<String> {
    if data.is_empty() {
        return Some(String::new());
    }
    match charset {
        "ASCII" | "ISO646-JP" | "JIS_C6220-1969-RO" => {
            if data.iter().all(|&b| b.is_ascii()) {
                Some(String::from_utf8_lossy(data).into_owned())
            } else {
                None
            }
        }
        "ISO_8859-1" => Some(data.iter().map(|&b| char::from(b)).collect()),
        "ISO_8859-15" => Some(
            data.iter()
                .map(|&b| match b {
                    0xA4 => '€',
                    0xA6 => 'Š',
                    0xA8 => 'š',
                    0xB4 => 'Ž',
                    0xB8 => 'ž',
                    0xBC => 'Œ',
                    0xBD => 'œ',
                    0xBE => 'Ÿ',
                    _ => char::from(b),
                })
                .collect(),
        ),
        "SHIFT_JIS" => Some(String::from_utf8_lossy(data).into_owned()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_sample_sys() -> DvdDemuxSys {
        // Two recorded VOB programs:
        // Program 1 (srpn 1): 4 VOBUs of sectors [2, 3, 5, 10] = 20 sectors, duration 900_000 (10s)
        // Program 2 (srpn 2): 2 VOBUs of sectors [4, 6] = 10 sectors, duration 450_000 (5s)
        let pgi1 = Pgi {
            header: PgiHeader {
                vob_v_s_ptm: Ptm { ptm: 90_000 },
                vob_v_e_ptm: Ptm { ptm: 990_000 },
            },
            map: VobuMap {
                vob_offset: 100,
                vobu_infos: vec![
                    VobuInfo { vobu_size: 2 | 0x8000 },
                    VobuInfo { vobu_size: 3 },
                    VobuInfo { vobu_size: 5 },
                    VobuInfo { vobu_size: 10 },
                ],
                time_infos: vec![
                    TimeInfo { vobu_entn: 0, vobu_adr: 0 },
                    TimeInfo { vobu_entn: 2, vobu_adr: 5 },
                ],
            },
        };
        let pgi2 = Pgi {
            header: PgiHeader {
                vob_v_s_ptm: Ptm { ptm: 0 },
                vob_v_e_ptm: Ptm { ptm: 450_000 },
            },
            map: VobuMap {
                vob_offset: 200,
                vobu_infos: vec![VobuInfo { vobu_size: 4 }, VobuInfo { vobu_size: 6 }],
                time_infos: vec![TimeInfo { vobu_entn: 0, vobu_adr: 0 }],
            },
        };

        let ud_pgcit = UdPgcit {
            ud_pgci_items: vec![UdPgci {
                nr_of_programs: 2,
                title: b"Rec Title 1\0".to_vec(),
                label: b"LBL1\0".to_vec(),
            }],
            m_c_gi: vec![
                McGi {
                    m_vobi_srpn: 1,
                    c_epi_n: 2,
                    c_v_s_ptm: Ptm { ptm: 90_000 },
                    m_c_epi: vec![
                        CellEntryPoint { ep_ptm: Ptm { ptm: 90_000 } },
                        CellEntryPoint { ep_ptm: Ptm { ptm: 540_000 } },
                    ],
                },
                McGi {
                    m_vobi_srpn: 2,
                    c_epi_n: 0,
                    c_v_s_ptm: Ptm { ptm: 0 },
                    m_c_epi: Vec::new(),
                },
            ],
        };

        DvdDemuxSys {
            dvd_type: DvdType::DvdVr,
            p_vmg_file: Some(VmgFile {
                rtav_vmgi: Some(RtavVmgi { txt_encoding: 0x11 }),
            }),
            pgc_gi: Some(PgcGi {
                pgi: vec![pgi1, pgi2],
            }),
            ud_pgcit: Some(ud_pgcit),
            ..DvdDemuxSys::default()
        }
    }

    #[test]
    fn test_vobu_sector_span_and_time_info_sanity() {
        let sys = make_sample_sys();
        let map = &sys.pgc_gi.as_ref().unwrap().pgi[0].map;

        assert_eq!(dvd_vr_vobu_sector(map, 0), 0);
        assert_eq!(dvd_vr_vobu_sector(map, 2), 5);
        assert_eq!(dvd_vr_get_program_sector_span(&sys, map), 20);
        assert!(dvd_vr_time_infos_sane(map, 20));

        let mut bad_map = map.clone();
        bad_map.time_infos[1].vobu_adr = 20;
        assert!(!dvd_vr_time_infos_sane(&bad_map, 20));

        let mut non_monotone = map.clone();
        non_monotone.time_infos = vec![
            TimeInfo { vobu_entn: 0, vobu_adr: 8 },
            TimeInfo { vobu_entn: 2, vobu_adr: 4 },
        ];
        assert!(!dvd_vr_time_infos_sane(&non_monotone, 20));
    }

    #[test]
    fn test_demux_titles_set_area_and_seek() {
        let mut sys = make_sample_sys();
        let mut env = DefaultDvdVrEnv::default();

        dvd_vr_read_demux_titles(&mut sys, &env, None);
        assert_eq!(sys.titles.len(), 1);
        assert_eq!(sys.titles[0].name.as_deref(), Some("Rec Title 1"));
        assert_eq!(sys.titles[0].length, vlc_tick_from_sec(15));
        assert_eq!(sys.titles[0].seekpoints.len(), 3);
        assert_eq!(sys.titles[0].seekpoints[0].time_offset, 0);
        assert_eq!(sys.titles[0].seekpoints[1].time_offset, vlc_tick_from_sec(5));
        assert_eq!(sys.titles[0].seekpoints[2].time_offset, vlc_tick_from_sec(10));

        dvd_vr_read_set_area(&mut sys, &mut env, 0, 1, 0).expect("set_area failed");
        assert!(sys.title_open);
        assert_eq!(sys.i_title, 0);
        assert_eq!(sys.i_chapters, 3);
        assert_eq!(sys.i_chapter, 1);
        assert_eq!(sys.i_cur_cell, 0);
        assert_eq!(sys.i_title_blocks, 6);
        assert_eq!(sys.i_cur_block, 105);

        // Seek into second cell (VOBU 4 -> 0th VOBU of program 2 at vob_offset 200)
        dvd_vr_read_seek(&mut sys, &mut env, 4).expect("seek failed");
        assert_eq!(sys.i_cur_cell, 1);
        assert_eq!(sys.i_chapter, 2);
        assert_eq!(sys.i_cur_block, 200);
        assert_eq!(sys.i_pack_len, 10);

        // Timeline base at start of cell 1 equals duration of cell 0 (10s)
        assert_eq!(dvd_vr_read_timeline_base(&sys), Some(vlc_tick_from_sec(10)));
    }

    #[test]
    fn test_time_to_vobu_and_adjust_anchor() {
        let mut sys = make_sample_sys();
        let mut env = DefaultDvdVrEnv::default();
        dvd_vr_read_demux_titles(&mut sys, &env, None);
        dvd_vr_read_set_area(&mut sys, &mut env, 0, 0, 0).unwrap();

        // 5s into a 10s program with 4 VOBUs -> VOBU 2
        assert_eq!(dvd_vr_read_time_to_vobu_offset(&sys, vlc_tick_from_sec(5)), 2);
        // 12.5s -> 2.5s into second program (5s, 2 VOBUs) -> 4 + 1 = 5
        assert_eq!(dvd_vr_read_time_to_seek_offset(&sys, vlc_tick_from_ms(12_500), 0), 5);

        sys.cell_ts = CellTs {
            dvd: vlc_tick_from_sec(1),
            ps: vlc_tick_from_sec(10),
        };
        let mut pkt = VlcFrame::new(Vec::new());
        pkt.dts = vlc_tick_from_sec(9);
        pkt.pts = vlc_tick_from_sec(8);
        dvd_vr_read_adjust_anchor(&mut sys, &pkt);
        assert_eq!(sys.cell_ts.ps, vlc_tick_from_sec(8));
    }

    #[test]
    fn test_encoding_and_ops_table() {
        assert_eq!(parse_txt_encoding(0x00), "ASCII");
        assert_eq!(parse_txt_encoding(0x01), "ISO646-JP");
        assert_eq!(parse_txt_encoding(0x10), "JIS_C6220-1969-RO");
        assert_eq!(parse_txt_encoding(0x11), "ISO_8859-1");
        assert_eq!(parse_txt_encoding(0x12), "SHIFT_JIS");
        assert_eq!(parse_txt_encoding(0x99), "ISO_8859-15");
        assert_eq!((DVD_VR_READ_OPS.ps_source)(), PS_SOURCE_VOB);
        assert!(!DVD_VR_READ_OPS.requires_vts);
    }
}
