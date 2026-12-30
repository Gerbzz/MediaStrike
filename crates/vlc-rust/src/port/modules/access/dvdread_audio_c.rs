//! Pure-Rust port of `videolan/vlc` `modules/access/dvdread_audio.c`.
//!
//! DVD-Audio support for the `dvdread` input/demux module.
//!
//! Upstream provenance:
//! - Source: `modules/access/dvdread_audio.c` (and shared types from `modules/access/dvdread.h`,
//!   `modules/demux/mpeg/ps.h`, `modules/demux/mpeg/timestamps.h`, `include/vlc_demux.h`)
//! - Copyright (C) 2024-2025 VLC authors and VideoLAN
//! - Authors: Saifelden Mohamed Ismail <saifeldenmi@gmail.com>
//! - License: LGPL-2.1-or-later

use crate::prelude::*;

/// Program stream source identifier (`enum ps_source` in `modules/demux/mpeg/ps.h`).
pub const PS_SOURCE_UNKNOWN: i32 = 0;
pub const PS_SOURCE_VOB: i32 = 1;
pub const PS_SOURCE_AOB: i32 = 2;

/// Number of elementary stream slots tracked by the PS helper (`PS_TK_COUNT`).
///
/// 256 - 0xC0 normal streams + 256 VOB + 256 EVOB + 8 AOB = 584.
pub const PS_TK_COUNT: usize = 256 + 256 + 256 + 8 - 0xC0;

/// Demuxer update notification flags (`DEMUX_TEST_AND_CLEAR_FLAGS`).
pub const INPUT_UPDATE_TITLE: u32 = 0x0010;
pub const INPUT_UPDATE_SEEKPOINT: u32 = 0x0020;

/// Convert a 90 kHz MPEG PTS/SCR timestamp delta to `VlcTick` (microseconds).
///
/// Mirrors `FROM_SCALE_NZ(x)` (`((vlc_tick_t)(x) * 100 / 9)`).
#[inline]
pub const fn from_scale_nz(pts_90khz: i64) -> VlcTick {
    ((pts_90khz as i128 * 100) / 9) as VlcTick
}

/// Disc variant opened by `OpenCommonDvdread` (`dvd_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum DvdType {
    Video = 0,
    Audio = 1,
    VideoRecording = 2,
}

/// Program Stream source kind (`enum ps_source`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum PsSource {
    Unknown = PS_SOURCE_UNKNOWN,
    Vob = PS_SOURCE_VOB,
    Aob = PS_SOURCE_AOB,
}

/// DVD read domain passed to `DVDOpenFile` (`dvd_read_domain_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DvdReadDomain {
    IfoHeader,
    IfoBackup,
    MenuVobs,
    TitleVobs,
}

/// Track pointer entry inside an ATS title record (`atsi_track_pointer_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AtsiTrackPointer {
    pub start_sector: u32,
    pub end_sector: u32,
}

/// ATS title record (`atsi_title_record_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AtsiTitleRecord {
    pub nr_pointer_records: u8,
    pub length_pts: u64,
    pub atsi_track_pointer_rows: Vec<AtsiTrackPointer>,
}

/// ATS title table (`atsi_title_table_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AtsiTitleTable {
    pub nr_titles: usize,
    pub atsi_title_row_tables: Vec<AtsiTitleRecord>,
}

/// Audio Manager (`AMG`) per-title track info (`track_info_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TrackInfo {
    pub group_property: i32,
    pub title_property: usize,
    pub nr_chapters_in_title: u8,
    pub len_audio_zone_pts: u64,
}

/// Second sector of the Audio Manager IFO (`info_table_second_sector`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InfoTableSecondSector {
    pub nr_of_titles: i32,
    pub tracks_info: Vec<TrackInfo>,
}

/// Subset of `ifo_handle_t` fields accessed by `dvdread_audio.c`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct IfoHandle {
    pub info_table_second_sector: Option<InfoTableSecondSector>,
    pub atsi_title_table: Option<AtsiTitleTable>,
}

/// Handle representing an opened AOB/VOB file (`dvd_file_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvdFileHandle {
    pub title: i32,
    pub domain: DvdReadDomain,
}

/// Seekpoint metadata (`seekpoint_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Seekpoint {
    pub time_offset: VlcTick,
}

/// Title metadata populated by `demux_titles` (`input_title_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputTitle {
    pub length: VlcTick,
    pub seekpoints: Vec<Seekpoint>,
}

/// Program stream track slot (`ps_track_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PsTrack {
    pub configured: bool,
    pub updated: bool,
    pub skip: i32,
    pub id: i32,
    pub next_block_flags: u32,
    pub es_id: Option<u64>,
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub first_pts: VlcTick,
    pub last_pts: VlcTick,
}

impl Default for PsTrack {
    fn default() -> Self {
        Self {
            configured: false,
            updated: false,
            skip: 0,
            id: 0,
            next_block_flags: 0,
            es_id: None,
            category: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            first_pts: VLC_TICK_INVALID,
            last_pts: VLC_TICK_INVALID,
        }
    }
}

impl PsTrack {
    /// Mirrors `es_format_Clean(&tk->fmt)` for an active track slot.
    pub fn clean_format(&mut self) {
        self.category = EsCategory::Unknown;
        self.codec = VlcFourcc::default();
        self.first_pts = VLC_TICK_INVALID;
        self.last_pts = VLC_TICK_INVALID;
        self.skip = 0;
        self.id = 0;
        self.next_block_flags = 0;
        self.updated = false;
    }
}

/// Anchor timestamp pair (`cell_ts` in `demux_sys_t`).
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

/// Abstract `libdvdread` disc IFO/AOB provider for safe pure-Rust execution.
pub trait DvdAudioReader {
    fn ifo_open(&mut self, title: i32) -> Option<IfoHandle>;
    fn dvd_open_file(&mut self, title: i32, domain: DvdReadDomain) -> Option<DvdFileHandle>;
}

/// Abstract VLC elementary stream output (`es_out_t`) sink.
pub trait DvdEsOut {
    fn del(&mut self, es_id: u64);
    fn reset_pcr(&mut self);
}

/// State corresponding to `demux_sys_t` for DVD-Audio demuxing.
#[derive(Debug, Clone)]
pub struct DvdAudioDemuxSys {
    pub title_file: Option<DvdFileHandle>,
    pub vmg_file: Option<IfoHandle>,
    pub vts_file: Option<IfoHandle>,
    pub title_table: Option<AtsiTitleRecord>,

    pub updates: u32,
    pub i_title: i32,
    pub cur_title: i32,
    pub i_chapter: i32,
    pub i_chapters: i32,
    pub cur_chapter: i32,
    pub i_angle: i32,
    pub i_angles: i32,

    pub dvd_type: DvdType,
    pub i_ttn: usize,
    pub i_pack_len: i32,
    pub i_cur_block: i32,

    pub i_title_start_block: i32,
    pub i_title_end_block: i32,
    pub i_title_blocks: u32,
    pub i_title_offset: i32,

    pub cell_ts: CellTs,
    pub b_vobu_e_ptm: bool,

    pub tk: Vec<PsTrack>,
    pub i_titles: i32,
    pub titles: Vec<InputTitle>,
}

impl Default for DvdAudioDemuxSys {
    fn default() -> Self {
        Self {
            title_file: None,
            vmg_file: None,
            vts_file: None,
            title_table: None,
            updates: 0,
            i_title: -1,
            cur_title: -1,
            i_chapter: 0,
            i_chapters: 0,
            cur_chapter: -1,
            i_angle: 0,
            i_angles: 0,
            dvd_type: DvdType::Audio,
            i_ttn: 0,
            i_pack_len: 0,
            i_cur_block: 0,
            i_title_start_block: 0,
            i_title_end_block: 0,
            i_title_blocks: 0,
            i_title_offset: 0,
            cell_ts: CellTs::default(),
            b_vobu_e_ptm: false,
            tk: vec![PsTrack::default(); PS_TK_COUNT],
            i_titles: 0,
            titles: Vec::new(),
        }
    }
}

impl DvdAudioDemuxSys {
    /// Resets cell/PS anchor timestamps (`DvdReadResetCellTs` in `dvdread.h`).
    pub fn reset_cell_ts(&mut self) {
        self.cell_ts.dvd = VLC_TICK_INVALID;
        self.cell_ts.ps = VLC_TICK_INVALID;
        self.b_vobu_e_ptm = false;
    }
}

/// Format-specific operations table (`dvdread_ops_t`).
#[derive(Copy, Clone)]
pub struct DvdReadOps {
    pub set_area: fn(
        &mut DvdAudioDemuxSys,
        &mut dyn DvdAudioReader,
        &mut dyn DvdEsOut,
        i32,
        i32,
        i32,
    ) -> VlcResult<()>,
    pub seek: fn(&mut DvdAudioDemuxSys, u32) -> VlcResult<()>,
    pub find_cell: fn(&mut DvdAudioDemuxSys),
    pub title_length: fn(&DvdAudioDemuxSys) -> VlcTick,
    pub demux_titles: fn(&mut DvdAudioDemuxSys, &mut dyn DvdAudioReader, &mut i32),
    pub timeline_base: fn(&DvdAudioDemuxSys) -> Option<VlcTick>,
    pub time_to_seek_offset: fn(&DvdAudioDemuxSys, VlcTick, u32) -> u32,
    pub ps_source: fn() -> PsSource,
    pub adjust_anchor: fn(&mut DvdAudioDemuxSys, &mut VlcFrame),
    pub requires_vts: bool,
}

/// Select a DVD-Audio title (group/title) and/or track/trackpoint (`DvdAudioReadSetArea`).
pub fn dvd_audio_read_set_area(
    sys: &mut DvdAudioDemuxSys,
    reader: &mut dyn DvdAudioReader,
    es_out: &mut dyn DvdEsOut,
    i_title: i32,
    i_track: i32,
    _i_angle: i32,
) -> VlcResult<()> {
    if i_title >= 0 && i_title < sys.i_titles && i_title != sys.i_title {
        sys.title_file = None;
        sys.i_title = i_title;
        sys.reset_cell_ts();

        let track_info = sys
            .vmg_file
            .as_ref()
            .and_then(|vmg| vmg.info_table_second_sector.as_ref())
            .and_then(|info| info.tracks_info.get(i_title as usize))
            .copied()
            .ok_or_else(|| {
                VlcError::Generic(format!("missing AMG track info for title {i_title}"))
            })?;

        // Reusing vts_file slot for ATS IFO.
        sys.vts_file = None;
        let vts = reader
            .ifo_open(track_info.group_property)
            .ok_or_else(|| VlcError::Generic("fatal error in ats ifo".to_string()))?;

        // Title position inside the selected ATS; i_title is the overall title index.
        sys.i_ttn = track_info.title_property;
        let atsi_table = vts.atsi_title_table.as_ref().ok_or_else(|| {
            VlcError::Generic(format!("invalid ats title {i_title}"))
        })?;
        if sys.i_ttn == 0
            || sys.i_ttn > atsi_table.nr_titles
            || sys.i_ttn > atsi_table.atsi_title_row_tables.len()
        {
            sys.vts_file = Some(vts);
            return Err(VlcError::Generic(format!("invalid ats title {i_title}")));
        }

        let title_rec = atsi_table.atsi_title_row_tables[sys.i_ttn - 1].clone();
        sys.i_chapter = 0;
        sys.i_chapters = title_rec.nr_pointer_records as i32;
        if sys.i_chapters <= 0
            || (sys.i_chapters as usize) > title_rec.atsi_track_pointer_rows.len()
        {
            sys.title_table = Some(title_rec);
            sys.vts_file = Some(vts);
            return Err(VlcError::Generic(format!(
                "invalid chapter count for title {i_title}"
            )));
        }

        // DVD-Audio has no cells; compute title bounds from first and last track pointers.
        let start_sector = title_rec.atsi_track_pointer_rows[0].start_sector;
        let end_sector =
            title_rec.atsi_track_pointer_rows[(sys.i_chapters - 1) as usize].end_sector;
        sys.i_title_start_block = start_sector as i32;
        sys.i_title_end_block = end_sector as i32;
        sys.i_title_blocks = if end_sector >= start_sector {
            end_sector - start_sector + 1
        } else {
            0
        };
        sys.title_table = Some(title_rec);
        sys.vts_file = Some(vts);

        let aob = reader
            .dvd_open_file(track_info.group_property, DvdReadDomain::TitleVobs)
            .ok_or_else(|| {
                VlcError::Generic(format!(
                    "cannot open title (ATS_{:02}_1.AOB)",
                    track_info.group_property
                ))
            })?;
        sys.title_file = Some(aob);

        // Destroy obsolete elementary streams before starting the new title.
        for tk in sys.tk.iter_mut() {
            if tk.configured {
                tk.clean_format();
                if let Some(es_id) = tk.es_id.take() {
                    es_out.del(es_id);
                }
            }
            tk.configured = false;
        }
        es_out.reset_pcr();

        if sys.cur_title != i_title {
            sys.updates |= INPUT_UPDATE_TITLE | INPUT_UPDATE_SEEKPOINT;
            sys.cur_title = i_title;
            sys.cur_chapter = 0;
        }
    } else if i_title != -1 && i_title != sys.i_title {
        return Err(VlcError::Generic("Couldn't set title".to_string()));
    }

    // Chapter / trackpoint selection.
    if i_track >= 0 && i_track < sys.i_chapters {
        let rows = sys
            .title_table
            .as_ref()
            .map(|t| &t.atsi_track_pointer_rows)
            .ok_or_else(|| VlcError::Generic("missing ATS title table".to_string()))?;
        let track_row = rows
            .get(i_track as usize)
            .ok_or_else(|| VlcError::Generic("Couldn't set chapter".to_string()))?;
        let first_row = rows
            .first()
            .ok_or_else(|| VlcError::Generic("Couldn't set chapter".to_string()))?;

        sys.i_chapter = i_track;
        sys.i_title_offset = track_row.start_sector.saturating_sub(first_row.start_sector) as i32;
        sys.i_pack_len = 0;
        sys.i_cur_block = track_row.start_sector as i32;
        sys.reset_cell_ts();

        if sys.cur_chapter != i_track {
            sys.updates |= INPUT_UPDATE_SEEKPOINT;
            sys.cur_chapter = i_track;
        }
    } else if i_track != -1 {
        return Err(VlcError::Generic("Couldn't set chapter".to_string()));
    }

    Ok(())
}

/// Seek to a title-relative block offset within the current DVD-Audio title (`DvdAudioReadSeek`).
pub fn dvd_audio_read_seek(sys: &mut DvdAudioDemuxSys, i_block_offset: u32) -> VlcResult<()> {
    let rows = sys
        .title_table
        .as_ref()
        .map(|t| t.atsi_track_pointer_rows.as_slice())
        .ok_or_else(|| VlcError::Generic("missing ATS title table".to_string()))?;

    let mut i_seek_blocks: u64 = 0;
    let mut found_chapter: Option<i32> = None;

    for i_chapter in 0..sys.i_chapters {
        let Some(row) = rows.get(i_chapter as usize) else {
            break;
        };
        let chapter_len: u64 = if row.end_sector >= row.start_sector {
            (row.end_sector as u64) - (row.start_sector as u64) + 1
        } else {
            0
        };

        if (i_block_offset as u64) < i_seek_blocks + chapter_len {
            found_chapter = Some(i_chapter);
            break;
        }

        i_seek_blocks += chapter_len;
    }

    let i_chapter =
        found_chapter.ok_or_else(|| VlcError::Generic("invalid seek block offset".to_string()))?;

    if sys.cur_chapter != i_chapter {
        sys.updates |= INPUT_UPDATE_SEEKPOINT;
        sys.cur_chapter = i_chapter;
    }

    let start_sector = rows[i_chapter as usize].start_sector;
    let within_chapter = (i_block_offset as u64 - i_seek_blocks) as u32;
    sys.i_cur_block = start_sector.saturating_add(within_chapter) as i32;

    if sys.i_cur_block <= sys.i_title_end_block {
        sys.i_pack_len = sys.i_title_end_block - sys.i_cur_block + 1;
    } else {
        sys.i_pack_len = 0;
    }
    sys.i_title_offset = i_block_offset as i32;
    sys.i_chapter = i_chapter;
    sys.reset_cell_ts();

    Ok(())
}

/// DVD-Audio does not use VOB cells (`DvdAudioReadFindCell`).
pub fn dvd_audio_read_find_cell(_sys: &mut DvdAudioDemuxSys) {}

/// Return the duration of the active DVD-Audio title (`DvdAudioReadTitleLength`).
pub fn dvd_audio_read_title_length(sys: &DvdAudioDemuxSys) -> VlcTick {
    match sys.title_table.as_ref() {
        Some(table) => from_scale_nz(table.length_pts as i64),
        None => VLC_TICK_INVALID,
    }
}

/// Estimate linear timeline position from current sector offset (`DvdAudioReadTimelineBase`).
pub fn dvd_audio_read_timeline_base(sys: &DvdAudioDemuxSys) -> Option<VlcTick> {
    let table = sys.title_table.as_ref()?;
    if sys.i_title_blocks == 0 {
        return None;
    }
    let first_row = table.atsi_track_pointer_rows.first()?;

    let first_sector = first_row.start_sector;
    let current_sector = if sys.i_cur_block > 0 {
        sys.i_cur_block as u32
    } else {
        0
    };
    let current_offset = current_sector.saturating_sub(first_sector);
    let title_length = from_scale_nz(table.length_pts as i64);

    let base = (current_offset as i128 * title_length as i128 / sys.i_title_blocks as i128) as VlcTick;
    Some(base)
}

/// Convert requested seek time/offset to block offset (`DvdAudioReadTimeToSeekOffset`).
pub fn dvd_audio_read_time_to_seek_offset(
    _sys: &DvdAudioDemuxSys,
    _time: VlcTick,
    i_block_offset: u32,
) -> u32 {
    i_block_offset
}

/// Program stream source identifier for DVD-Audio (`DvdAudioReadPsSource`).
pub const fn dvd_audio_read_ps_source() -> PsSource {
    PsSource::Aob
}

/// Anchor adjustment hook (`DvdAudioReadAdjustAnchor`, no-op for DVD-Audio).
pub fn dvd_audio_read_adjust_anchor(_sys: &mut DvdAudioDemuxSys, _pkt: &mut VlcFrame) {}

/// Populate `titles` and seekpoints from the AMG and per-group ATS IFOs (`DvdAudioReadDemuxTitles`).
pub fn dvd_audio_read_demux_titles(
    sys: &mut DvdAudioDemuxSys,
    reader: &mut dyn DvdAudioReader,
    _pi_angle: &mut i32,
) {
    let Some(info_table) = sys
        .vmg_file
        .as_ref()
        .and_then(|vmg| vmg.info_table_second_sector.clone())
    else {
        return;
    };

    let i_titles = info_table.nr_of_titles.max(0) as usize;
    for i in 0..i_titles {
        let Some(track_info) = info_table.tracks_info.get(i) else {
            break;
        };

        let mut i_chapters = track_info.nr_chapters_in_title as usize;
        let mut title = InputTitle {
            length: from_scale_nz(track_info.len_audio_zone_pts as i64),
            seekpoints: Vec::new(),
        };

        let ats_ifo = reader.ifo_open(track_info.group_property);
        let title_rec = ats_ifo.as_ref().and_then(|ifo| {
            let atsi_table = ifo.atsi_title_table.as_ref()?;
            if track_info.title_property > 0
                && track_info.title_property <= atsi_table.nr_titles
            {
                atsi_table
                    .atsi_title_row_tables
                    .get(track_info.title_property - 1)
            } else {
                None
            }
        });

        if let Some(rec) = title_rec {
            i_chapters = rec.nr_pointer_records as usize;
            title.length = from_scale_nz(rec.length_pts as i64);
        }

        let mut first_sector: u32 = 0;
        let mut blocks: u32 = 0;
        let ptr_records = title_rec.map(|r| r.nr_pointer_records as usize).unwrap_or(0);
        if let Some(rec) = title_rec {
            if ptr_records > 0 && rec.atsi_track_pointer_rows.len() >= ptr_records {
                first_sector = rec.atsi_track_pointer_rows[0].start_sector;
                let end_sector = rec.atsi_track_pointer_rows[ptr_records - 1].end_sector;
                if end_sector >= first_sector {
                    blocks = end_sector - first_sector + 1;
                }
            }
        }

        let count = i_chapters.max(1);
        for j in 0..count {
            let mut seekpoint = Seekpoint::default();
            if blocks > 0 && j < ptr_records {
                if let Some(rec) = title_rec {
                    if let Some(row) = rec.atsi_track_pointer_rows.get(j) {
                        let offset = row.start_sector.saturating_sub(first_sector);
                        seekpoint.time_offset =
                            (offset as i128 * title.length as i128 / blocks as i128) as VlcTick;
                    }
                }
            }
            title.seekpoints.push(seekpoint);
        }

        sys.titles.push(title);
        sys.i_titles = sys.titles.len() as i32;
    }
}

/// Static operations table mirroring `DvdAudioReadOps`.
pub static DVD_AUDIO_READ_OPS: DvdReadOps = DvdReadOps {
    set_area: dvd_audio_read_set_area,
    seek: dvd_audio_read_seek,
    find_cell: dvd_audio_read_find_cell,
    title_length: dvd_audio_read_title_length,
    demux_titles: dvd_audio_read_demux_titles,
    timeline_base: dvd_audio_read_timeline_base,
    time_to_seek_offset: dvd_audio_read_time_to_seek_offset,
    ps_source: dvd_audio_read_ps_source,
    adjust_anchor: dvd_audio_read_adjust_anchor,
    requires_vts: true,
};

/// Module open entry point (`OpenAudio`).
pub fn open_audio<F>(has_dvdaudio: bool, open_common_dvdread: F) -> VlcResult<()>
where
    F: FnOnce(DvdType, Option<&'static DvdReadOps>) -> VlcResult<()>,
{
    if !has_dvdaudio {
        return Err(VlcError::Unsupported(
            "DVD-Audio support is disabled".to_string(),
        ));
    }
    open_common_dvdread(DvdType::Audio, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockDisc {
        ats_ifos: Vec<(i32, IfoHandle)>,
        aob_available: bool,
    }

    impl DvdAudioReader for MockDisc {
        fn ifo_open(&mut self, title: i32) -> Option<IfoHandle> {
            self.ats_ifos
                .iter()
                .find(|(id, _)| *id == title)
                .map(|(_, h)| h.clone())
        }

        fn dvd_open_file(&mut self, title: i32, domain: DvdReadDomain) -> Option<DvdFileHandle> {
            if self.aob_available {
                Some(DvdFileHandle { title, domain })
            } else {
                None
            }
        }
    }

    #[derive(Default)]
    struct MockEsOut {
        deleted: Vec<u64>,
        pcr_resets: usize,
    }

    impl DvdEsOut for MockEsOut {
        fn del(&mut self, es_id: u64) {
            self.deleted.push(es_id);
        }

        fn reset_pcr(&mut self) {
            self.pcr_resets += 1;
        }
    }

    fn make_sample_sys_and_disc() -> (DvdAudioDemuxSys, MockDisc) {
        let mut sys = DvdAudioDemuxSys::default();
        sys.vmg_file = Some(IfoHandle {
            info_table_second_sector: Some(InfoTableSecondSector {
                nr_of_titles: 1,
                tracks_info: vec![TrackInfo {
                    group_property: 1,
                    title_property: 1,
                    nr_chapters_in_title: 2,
                    len_audio_zone_pts: 90_000 * 60,
                }],
            }),
            atsi_title_table: None,
        });

        let ats1 = IfoHandle {
            info_table_second_sector: None,
            atsi_title_table: Some(AtsiTitleTable {
                nr_titles: 1,
                atsi_title_row_tables: vec![AtsiTitleRecord {
                    nr_pointer_records: 2,
                    length_pts: 90_000 * 100, // 100 seconds
                    atsi_track_pointer_rows: vec![
                        AtsiTrackPointer {
                            start_sector: 100,
                            end_sector: 199, // 100 blocks
                        },
                        AtsiTrackPointer {
                            start_sector: 200,
                            end_sector: 299, // 100 blocks
                        },
                    ],
                }],
            }),
        };

        let disc = MockDisc {
            ats_ifos: vec![(1, ats1)],
            aob_available: true,
        };
        (sys, disc)
    }

    #[test]
    fn constants_and_scale_conversion() {
        assert_eq!(PS_TK_COUNT, 584);
        assert_eq!(dvd_audio_read_ps_source(), PsSource::Aob);
        assert_eq!(dvd_audio_read_ps_source() as i32, PS_SOURCE_AOB);
        assert!(DVD_AUDIO_READ_OPS.requires_vts);
        assert_eq!(from_scale_nz(90_000), CLOCK_FREQ);
    }

    #[test]
    fn demux_titles_populates_seekpoints_from_ats() {
        let (mut sys, mut disc) = make_sample_sys_and_disc();
        let mut angle = 0;
        dvd_audio_read_demux_titles(&mut sys, &mut disc, &mut angle);

        assert_eq!(sys.i_titles, 1);
        assert_eq!(sys.titles.len(), 1);
        assert_eq!(sys.titles[0].length, vlc_tick_from_sec(100));
        assert_eq!(sys.titles[0].seekpoints.len(), 2);
        assert_eq!(sys.titles[0].seekpoints[0].time_offset, 0);
        assert_eq!(sys.titles[0].seekpoints[1].time_offset, vlc_tick_from_sec(50));
    }

    #[test]
    fn set_area_seek_and_timeline_base() {
        let (mut sys, mut disc) = make_sample_sys_and_disc();
        let mut es_out = MockEsOut::default();
        let mut angle = 0;
        dvd_audio_read_demux_titles(&mut sys, &mut disc, &mut angle);

        sys.tk[0].configured = true;
        sys.tk[0].es_id = Some(42);

        dvd_audio_read_set_area(&mut sys, &mut disc, &mut es_out, 0, 1, 0)
            .expect("set_area should succeed");

        assert_eq!(es_out.deleted, vec![42]);
        assert_eq!(es_out.pcr_resets, 1);
        assert!(!sys.tk[0].configured);
        assert_eq!(sys.i_title_start_block, 100);
        assert_eq!(sys.i_title_end_block, 299);
        assert_eq!(sys.i_title_blocks, 200);
        assert_eq!(sys.i_cur_block, 200);
        assert_eq!(sys.i_chapter, 1);
        assert_eq!(
            dvd_audio_read_timeline_base(&sys),
            Some(vlc_tick_from_sec(50))
        );

        dvd_audio_read_seek(&mut sys, 150).expect("seek into chapter 1 should succeed");
        assert_eq!(sys.i_chapter, 1);
        assert_eq!(sys.i_cur_block, 250);
        assert_eq!(sys.i_pack_len, 50);
        assert_eq!(sys.i_title_offset, 150);
        assert_eq!(
            dvd_audio_read_timeline_base(&sys),
            Some(vlc_tick_from_sec(75))
        );
        assert!(dvd_audio_read_seek(&mut sys, 200).is_err());
    }

    #[test]
    fn open_audio_respects_feature_flag() {
        let res_disabled = open_audio(false, |_, _| Ok(()));
        assert!(matches!(res_disabled, Err(VlcError::Unsupported(_))));

        let mut called_with = None;
        open_audio(true, |kind, ops| {
            called_with = Some((kind, ops.is_none()));
            Ok(())
        })
        .expect("open_audio should dispatch when enabled");
        assert_eq!(called_with, Some((DvdType::Audio, true)));
    }
}
