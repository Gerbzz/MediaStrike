//! Pure-Rust port of `videolan/vlc` `modules/access/dvdread.c`
//! (DvdRead input and demux module without menu support).
//!
//! Upstream provenance:
//! - Source file: `modules/access/dvdread.c` (and companion headers `dvdread.h`,
//!   `dvd_description.h`, and MPEG-PS helpers `modules/demux/mpeg/ps.h`, `pes.h`).
//! - Copyright (C) 2001-2025 VLC authors and VideoLAN.
//! - Authors: Stéphane Borel, Gildas Bazin, Saifelden Mohamed Ismail.
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later);
//!   linking against libdvdread-compatible implementations is subject to GPL-2.0-or-later.

use crate::prelude::*;

/// How many 2048-byte DVD blocks `Demux` reads per iteration.
pub const DVD_BLOCK_READ_ONCE: usize = 4;

/// Size of a single DVD logical block (sector) in bytes.
pub const DVD_VIDEO_LB_LEN: usize = 2048;

/// Subpicture `code_extension` value denoting forced captions.
pub const DVD_SUBP_CODE_EXT_FORCED: usize = 9;

/// Number of entries in the DVD SPU color look-up table (CLUT).
pub const VIDEO_PALETTE_CLUT_COUNT: usize = 16;

/// Total number of MPEG-PS track slots (`256 + 256 + 256 + 8 - 0xc0`).
pub const PS_TK_COUNT: usize = 256 + 256 + 256 + 8 - 0xc0;

/// MPEG Program Stream / PES stream IDs.
pub const PS_STREAM_ID_END_STREAM: u8 = 0xB9;
pub const PS_STREAM_ID_PACK_HEADER: u8 = 0xBA;
pub const PS_STREAM_ID_SYSTEM_HEADER: u8 = 0xBB;
pub const STREAM_ID_PROGRAM_STREAM_MAP: u8 = 0xBC;
pub const STREAM_ID_PRIVATE_STREAM_1: u8 = 0xBD;
pub const STREAM_ID_PADDING: u8 = 0xBE;
pub const STREAM_ID_PRIVATE_STREAM_2: u8 = 0xBF;
pub const STREAM_ID_ECM: u8 = 0xF0;
pub const STREAM_ID_EMM: u8 = 0xF1;
pub const STREAM_ID_DSM_CC: u8 = 0xF2;
pub const STREAM_ID_H222_1_TYPE_E: u8 = 0xF8;
pub const STREAM_ID_EXTENDED_STREAM_ID: u8 = 0xFD;
pub const STREAM_ID_PROGRAM_STREAM_DIRECTORY: u8 = 0xFF;

/// Masked extended stream ID prefixes used in `ps_id_to_tk` and `ps_pkt_id`.
pub const PS_PACKET_ID_MASK_VOB: u32 = 0xBD00;
pub const PS_PACKET_ID_MASK_AOB: u32 = 0xA000;
pub const PS_PACKET_ID_MASK_EXTENDED: u32 = 0xFD00;

pub const PS_AOB_PACKET_ID_LPCM: u32 = PS_PACKET_ID_MASK_AOB | 0x00;
pub const PS_AOB_PACKET_ID_MLP: u32 = PS_PACKET_ID_MASK_AOB | 0x01;
pub const PS_VOB_PACKET_ID_MLP: u32 = PS_PACKET_ID_MASK_VOB | 0xA1;

/// Input update flags signaled through `Control(DEMUX_TEST_AND_CLEAR_FLAGS)`.
pub const INPUT_UPDATE_TITLE: u32 = 0x0010;
pub const INPUT_UPDATE_SEEKPOINT: u32 = 0x0020;

/// Disc item type returned by `Control(DEMUX_GET_TYPE)`.
pub const ITEM_TYPE_DISC: i32 = 4;

/// Block flag marking scrambled PES payloads.
pub const BLOCK_FLAG_SCRAMBLED: u32 = 0x0100;

/// 90 kHz invalid timestamp sentinel (`TS_90KHZ_INVALID`).
pub const TS_90KHZ_INVALID: i64 = -1;

/// Codec FOURCC constants used by `ps_track_fill`.
pub const CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const CODEC_MP1V: VlcFourcc = VlcFourcc::from_bytes(*b"mp1v");
pub const CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"VC-1");
pub const CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const CODEC_MPEGH: VlcFourcc = VlcFourcc::from_bytes(*b"MHA1");
pub const CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const CODEC_TRUEHD: VlcFourcc = VlcFourcc::from_bytes(*b"trhd");
pub const CODEC_DVD_LPCM: VlcFourcc = VlcFourcc::from_bytes(*b"lpcm");
pub const CODEC_DVDA_LPCM: VlcFourcc = VlcFourcc::from_bytes(*b"apcm");
pub const CODEC_MLP: VlcFourcc = VlcFourcc::from_bytes(*b"mlp ");
pub const CODEC_SPU: VlcFourcc = VlcFourcc::from_bytes(*b"spu ");
pub const CODEC_CVD: VlcFourcc = VlcFourcc::from_bytes(*b"cvd ");
pub const CODEC_OGT: VlcFourcc = VlcFourcc::from_bytes(*b"ogt ");
pub const CODEC_TELETEXT: VlcFourcc = VlcFourcc::from_bytes(*b"telx");

/// DVD audio `code_extension` descriptions from `dvd_description.h`.
pub const DVD_AUDIO_CODE_EXT: [Option<&'static str>; 5] = [
    None,
    None,
    Some("Audio for visually impaired"),
    Some("Director's comments"),
    Some("Alternate director's comments"),
];

/// DVD subtitle `code_extension` descriptions from `dvd_description.h`.
pub const DVD_SPU_CODE_EXT: [Option<&'static str>; 16] = [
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

/// Supported DVD disc formats (`dvd_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum DvdType {
    Video = 0,
    Audio = 1,
    VideoRecording = 2,
}

impl DvdType {
    /// Human-readable info table name matching upstream log messages.
    pub const fn info_name(self) -> &'static str {
        match self {
            Self::Video => "VMG",
            Self::VideoRecording => "RTAV_VMGI",
            Self::Audio => "AMG",
        }
    }
}

/// Detected IFO container format (`ifo_format`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum IfoFormat {
    Video,
    Audio,
    VideoRecording,
}

/// Program stream container flavor (`enum ps_source`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PsSource {
    Unknown,
    Vob,
    Aob,
}

/// Mapping override policy passed to `ps_track_fill`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PsMappingOverride {
    None,
    Mpeg2Only,
    Psmf,
}

/// Title metadata (`input_title_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DvdTitle {
    pub name: String,
    pub length: VlcTick,
    pub seekpoints: Vec<VlcTick>,
}

impl DvdTitle {
    pub fn new(name: impl Into<String>, length: VlcTick) -> Self {
        Self {
            name: name.into(),
            length,
            seekpoints: Vec::new(),
        }
    }
}

/// PS/DVD anchor pair used to rebase PS SCR/PTS onto the disc timeline.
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

/// Video format fields populated by `DvdReadESNew`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoEsFormat {
    pub sar_num: u32,
    pub sar_den: u32,
}

/// Subtitle/SPU format fields populated by `DvdReadESNew`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SpuEsFormat {
    pub b_palette: bool,
    pub palette: [u32; VIDEO_PALETTE_CLUT_COUNT],
    pub b_forced: bool,
}

impl Default for SpuEsFormat {
    fn default() -> Self {
        Self {
            b_palette: false,
            palette: [0; VIDEO_PALETTE_CLUT_COUNT],
            b_forced: false,
        }
    }
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub id: i32,
    pub priority: i32,
    pub packetized: bool,
    pub language: Option<String>,
    pub description: Option<String>,
    pub video: VideoEsFormat,
    pub spu: SpuEsFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self::new(EsCategory::Unknown, VlcFourcc::default())
    }
}

impl EsFormat {
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            original_fourcc: VlcFourcc::default(),
            id: 0,
            priority: 0,
            packetized: false,
            language: None,
            description: None,
            video: VideoEsFormat::default(),
            spu: SpuEsFormat::default(),
        }
    }

    pub fn change(&mut self, cat: EsCategory, codec: VlcFourcc) {
        self.cat = cat;
        self.codec = codec;
        self.original_fourcc = VlcFourcc::default();
        self.language = None;
        self.description = None;
        self.video = VideoEsFormat::default();
        self.spu = SpuEsFormat::default();
    }
}

/// Elementary stream track state (`ps_track_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PsTrack {
    pub configured: bool,
    pub updated: bool,
    pub skip: i32,
    pub id: i32,
    pub next_block_flags: u32,
    pub es_id: Option<usize>,
    pub fmt: EsFormat,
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
            fmt: EsFormat::default(),
            first_pts: VLC_TICK_INVALID,
            last_pts: VLC_TICK_INVALID,
        }
    }
}

/// Initialize the full array of PS track slots (`ps_track_init`).
pub fn ps_track_init() -> Vec<PsTrack> {
    vec![PsTrack::default(); PS_TK_COUNT]
}

/// DVD-VR VOBU address map entry (`vobu_map_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DvdVrVobuMap {
    pub vob_offset: u32,
    pub nr_of_vobu_info: u32,
    pub sector_span: u32,
}

/// DVD-VR cell general info (`m_c_gi` entry).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DvdVrCellGi {
    pub m_vobi_srpn: u16,
}

/// DVD-VR program entry (`pgi_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DvdVrProgram {
    pub map: DvdVrVobuMap,
}

/// DVD-VR program chain general info (`pgc_gi_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DvdVrPgcGi {
    pub pgi: Vec<DvdVrProgram>,
}

/// DVD-VR user-defined PGC info table (`ud_pgcit_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DvdVrUdPgcit {
    pub m_c_gi: Vec<DvdVrCellGi>,
}

/// DVD-Video current PGC summary (`pgc_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DvdVideoPgc {
    pub nr_of_cells: i32,
}

/// Opened IFO handle metadata (`ifo_handle_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IfoInfo {
    pub format: IfoFormat,
    pub ud_pgcit: Option<DvdVrUdPgcit>,
    pub pgc_gi: Option<DvdVrPgcGi>,
}

impl Default for IfoInfo {
    fn default() -> Self {
        Self {
            format: IfoFormat::Video,
            ud_pgcit: None,
            pgc_gi: None,
        }
    }
}

/// Opaque disc / title handle managed by [`DvdBackend`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DvdDiscHandle {
    pub id: u64,
    pub source_label: String,
    pub has_title_file: bool,
}

/// Format-specific operations table (`dvdread_ops_t`).
pub trait DvdReadOps {
    fn set_area(&self, sys: &mut DvdReadSys, title: i32, chapter: i32, angle: i32) -> VlcResult<()>;
    fn seek(&self, sys: &mut DvdReadSys, block_offset: u32) -> VlcResult<()>;
    fn find_cell(&self, sys: &mut DvdReadSys);
    fn title_length(&self, sys: &DvdReadSys) -> VlcTick;
    fn demux_titles(&self, sys: &mut DvdReadSys, angle: &mut i32);
    fn timeline_base(&self, sys: &DvdReadSys) -> Option<VlcTick>;
    fn time_to_seek_offset(&self, sys: &DvdReadSys, time: VlcTick, block_offset: u32) -> u32;
    fn ps_source(&self) -> PsSource;
    fn adjust_anchor(&self, sys: &mut DvdReadSys, pkt: &mut VlcFrame);
    fn requires_vts(&self) -> bool;

    /// Optional DSI/NAV packet handler invoked before demuxing a DVD-Video NAV pack.
    fn handle_dsi(&self, _sys: &mut DvdReadSys, _nav_block: &[u8]) {}

    /// Optional DVD-VR sector span lookup (`DvdVRGetProgramSectorSpan`).
    fn vr_program_sector_span(&self, _sys: &DvdReadSys, map: &DvdVrVobuMap) -> u32 {
        map.sector_span
    }
}

/// Storage / libdvdread backend interface.
pub trait DvdBackend {
    fn open_path(&mut self, path: &str, dvd_type: DvdType) -> VlcResult<DvdDiscHandle>;
    fn open_stream(&mut self, dvd_type: DvdType, demux_name: Option<&str>) -> VlcResult<DvdDiscHandle>;
    fn ifo_open(&mut self, disc: &mut DvdDiscHandle, title_set: u32) -> VlcResult<IfoInfo>;
    fn udf_volume_info(&mut self, disc: &DvdDiscHandle) -> Option<String>;
    fn iso_volume_info(&mut self, disc: &DvdDiscHandle) -> Option<String>;
    fn read_blocks(
        &mut self,
        disc: &mut DvdDiscHandle,
        block: i32,
        count: usize,
        out: &mut [u8],
    ) -> VlcResult<usize>;
    fn close_title(&mut self, _disc: &mut DvdDiscHandle) {}
    fn close_ifo(&mut self, _ifo: IfoInfo) {}
    fn close_disc(&mut self, _disc: DvdDiscHandle) {}
}

/// Elementary stream output sink (`es_out_t`).
pub trait EsOutput {
    fn add(&mut self, fmt: &EsFormat) -> usize;
    fn del(&mut self, es_id: usize);
    fn set_pcr(&mut self, pcr: VlcTick);
    fn send(&mut self, es_id: usize, pkt: VlcFrame);
}

/// Control queries corresponding to `Control()` in `dvdread.c`.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxControl {
    GetPosition,
    SetPosition(f64),
    GetTime,
    SetTime(VlcTick),
    GetLength,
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
    GetType,
}

/// Typed reply produced by [`DvdReadDemuxer::control`].
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxControlReply {
    Ok,
    Position(f64),
    Time(VlcTick),
    Length(VlcTick),
    Bool(bool),
    TitleInfo {
        titles: Vec<DvdTitle>,
        title_offset: i32,
        chapter_offset: i32,
    },
    Flags(u32),
    Int(i32),
}

/// Result of one [`DvdReadDemuxer::demux`] iteration.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DemuxStep {
    Continue,
    Eof,
}

/// Demuxer state corresponding to `demux_sys_t` in `dvdread.h` / `dvdread.c`.
#[derive(Debug, Clone)]
pub struct DvdReadSys {
    pub disc: DvdDiscHandle,
    pub vmg_file: IfoInfo,
    pub has_vts_file: bool,

    pub updates: u32,
    pub i_title: i32,
    pub cur_title: i32,
    pub i_chapter: i32,
    pub i_chapters: i32,
    pub cur_chapter: i32,
    pub i_angle: i32,
    pub i_angles: i32,

    pub dvd_type: DvdType,
    pub cur_pgc: DvdVideoPgc,
    pub pgc_gi: Option<DvdVrPgcGi>,
    pub ud_pgcit: Option<DvdVrUdPgcit>,

    pub i_ttn: i32,
    pub i_pack_len: i32,
    pub i_cur_block: i32,
    pub i_next_vobu: i32,
    pub i_mux_rate: i32,

    pub i_title_start_block: i32,
    pub i_title_end_block: i32,
    pub i_title_blocks: u32,
    pub i_title_offset: i32,

    pub i_title_start_cell: i32,
    pub i_title_end_cell: i32,
    pub i_cur_cell: i32,
    pub i_next_cell: i32,

    pub cell_ts: CellTimestampAnchor,
    pub i_vobu_e_ptm: u32,
    pub b_vobu_e_ptm: bool,

    pub tk: Vec<PsTrack>,
    pub titles: Vec<DvdTitle>,

    pub sar_num: u32,
    pub sar_den: u32,
    pub clut: [u32; VIDEO_PALETTE_CLUT_COUNT],

    pub disc_caching_ms: i64,
}

impl DvdReadSys {
    pub fn new(disc: DvdDiscHandle, vmg_file: IfoInfo, dvd_type: DvdType, angle: i32) -> Self {
        let mut sys = Self {
            disc,
            vmg_file,
            has_vts_file: false,
            updates: 0,
            i_title: -1,
            cur_title: 0,
            i_chapter: -1,
            i_chapters: 0,
            cur_chapter: 0,
            i_angle: if angle <= 0 { 1 } else { angle },
            i_angles: 0,
            dvd_type,
            cur_pgc: DvdVideoPgc::default(),
            pgc_gi: None,
            ud_pgcit: None,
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
            cell_ts: CellTimestampAnchor::default(),
            i_vobu_e_ptm: 0,
            b_vobu_e_ptm: false,
            tk: ps_track_init(),
            titles: Vec::new(),
            sar_num: 0,
            sar_den: 0,
            clut: [0; VIDEO_PALETTE_CLUT_COUNT],
            disc_caching_ms: 300,
        };
        sys.reset_cell_ts();
        sys
    }

    /// Reset anchors so the next cell captures fresh timestamps (`DvdReadResetCellTs`).
    pub fn reset_cell_ts(&mut self) {
        self.cell_ts.dvd = VLC_TICK_INVALID;
        self.cell_ts.ps = VLC_TICK_INVALID;
        self.b_vobu_e_ptm = false;
    }

    /// Compute `(dvd - ps)` shift when both cell anchors are initialized (`DvdReadCellTsShift`).
    pub fn cell_ts_shift(&self) -> Option<VlcTick> {
        if self.cell_ts.dvd == VLC_TICK_INVALID || self.cell_ts.ps == VLC_TICK_INVALID {
            None
        } else {
            Some(self.cell_ts.dvd.saturating_sub(self.cell_ts.ps))
        }
    }
}

/// Configuration for opening a `DvdReadDemuxer`.
#[derive(Debug, Clone, Default)]
pub struct DvdOpenConfig {
    pub filepath: Option<String>,
    pub default_dvd_device: Option<String>,
    pub demux_name: Option<String>,
    pub has_stream: bool,
    pub stream_can_seek: bool,
    pub is_fifo: bool,
    pub angle: i32,
    pub disc_caching_ms: i64,
}

/// Strip trailing backslash on Windows/OS2 style paths (`DvdReadOpenPath`).
pub fn normalize_dvd_path(filepath: Option<&str>, default_device: Option<&str>, strip_trailing_backslash: bool) -> String {
    let mut path = match filepath {
        Some(p) if !p.is_empty() => p.to_owned(),
        _ => default_device.unwrap_or("").to_owned(),
    };
    if strip_trailing_backslash && path.ends_with('\\') {
        path.pop();
    }
    path
}

/// Safe, self-contained DVDRead demuxer instance.
pub struct DvdReadDemuxer<'a, B: DvdBackend, E: EsOutput, O: DvdReadOps> {
    pub sys: DvdReadSys,
    pub backend: &'a mut B,
    pub es_out: &'a mut E,
    pub ops: &'a O,
    pub logs: Vec<String>,
}

impl<'a, B: DvdBackend, E: EsOutput, O: DvdReadOps> DvdReadDemuxer<'a, B, E, O> {
    fn open_common_state(
        cfg: &DvdOpenConfig,
        dvd_type: DvdType,
        backend: &mut B,
        es_out: &mut E,
        ops: &O,
    ) -> VlcResult<(DvdReadSys, Vec<String>)> {
        let mut logs = Vec::new();
        let use_stream = cfg.has_stream
            && cfg.filepath.as_deref().map_or(true, |p| p.is_empty());

        let mut disc = if use_stream {
            if !cfg.stream_can_seek {
                return Err(VlcError::Generic("stream is not seekable".into()));
            }
            backend.open_stream(dvd_type, cfg.demux_name.as_deref())?
        } else {
            let path = normalize_dvd_path(
                cfg.filepath.as_deref(),
                cfg.default_dvd_device.as_deref(),
                cfg!(windows),
            );
            backend.open_path(&path, dvd_type)?
        };

        let vmg_file = match backend.ifo_open(&mut disc, 0) {
            Ok(ifo) => ifo,
            Err(err) => {
                if backend.udf_volume_info(&disc).is_none() {
                    if let Some(volid) = backend.iso_volume_info(&disc) {
                        logs.push(format!("Invalid UDF DVD. (Found ISO9660 '{volid}')"));
                    }
                }
                logs.push(format!("cannot open {} info", dvd_type.info_name()));
                backend.close_disc(disc);
                return Err(err);
            }
        };

        let detected_type = match vmg_file.format {
            IfoFormat::VideoRecording => DvdType::VideoRecording,
            IfoFormat::Audio => DvdType::Audio,
            IfoFormat::Video => dvd_type,
        };

        let mut sys = DvdReadSys::new(disc, vmg_file.clone(), detected_type, cfg.angle);
        sys.disc_caching_ms = cfg.disc_caching_ms;
        if detected_type == DvdType::VideoRecording {
            sys.ud_pgcit = vmg_file.ud_pgcit;
            sys.pgc_gi = vmg_file.pgc_gi;
        }
        logs.push(format!("{} opened", sys.dvd_type.info_name()));

        let mut angle = sys.i_angle;
        ops.demux_titles(&mut sys, &mut angle);
        sys.i_angle = angle;

        if let Err(err) = ops.set_area(&mut sys, 0, 0, angle) {
            logs.push(format!(
                "DvdReadSetArea(0,0,{}) failed (can't decrypt DVD?)",
                sys.i_angle
            ));
            let demuxer = DvdReadDemuxer {
                sys,
                backend,
                es_out,
                ops,
                logs,
            };
            demuxer.close();
            return Err(err);
        }

        Ok((sys, logs))
    }

    /// Open a DVD source of a specific `dvd_type` (`OpenCommonDvdread`).
    pub fn open_common(
        cfg: &DvdOpenConfig,
        dvd_type: DvdType,
        backend: &'a mut B,
        es_out: &'a mut E,
        ops: &'a O,
    ) -> VlcResult<Self> {
        let (sys, logs) = Self::open_common_state(cfg, dvd_type, backend, es_out, ops)?;
        Ok(Self {
            sys,
            backend,
            es_out,
            ops,
            logs,
        })
    }

    /// Open using the `Open()` fallback order: Video -> VideoRecording -> Audio.
    pub fn open(
        cfg: &DvdOpenConfig,
        backend: &'a mut B,
        es_out: &'a mut E,
        video_ops: &'a O,
        vr_ops: &'a O,
        audio_ops: &'a O,
    ) -> VlcResult<Self> {
        if cfg.has_stream && cfg.filepath.is_some() && !cfg.stream_can_seek && cfg.is_fifo {
            return Err(VlcError::Generic("cannot read DVD from non-seekable FIFO".into()));
        }

        if let Ok((sys, logs)) =
            Self::open_common_state(cfg, DvdType::Video, backend, es_out, video_ops)
        {
            return Ok(Self {
                sys,
                backend,
                es_out,
                ops: video_ops,
                logs,
            });
        }
        if let Ok((sys, logs)) =
            Self::open_common_state(cfg, DvdType::VideoRecording, backend, es_out, vr_ops)
        {
            return Ok(Self {
                sys,
                backend,
                es_out,
                ops: vr_ops,
                logs,
            });
        }
        Self::open_common(cfg, DvdType::Audio, backend, es_out, audio_ops)
    }

    fn close_internal(&mut self) {
        for tk in &mut self.sys.tk {
            if tk.configured {
                if let Some(es_id) = tk.es_id.take() {
                    self.es_out.del(es_id);
                }
                tk.configured = false;
            }
        }
        self.sys.titles.clear();
        if self.sys.disc.has_title_file {
            self.backend.close_title(&mut self.sys.disc);
            self.sys.disc.has_title_file = false;
        }
        let vmg = std::mem::take(&mut self.sys.vmg_file);
        self.backend.close_ifo(vmg);
    }

    /// Close and release all ES tracks, titles, and backend handles (`Close`).
    pub fn close(mut self) {
        self.close_internal();
        let disc = self.sys.disc;
        self.backend.close_disc(disc);
    }

    /// Seek to a timestamp within the current title (`DvdReadSeekTime`).
    pub fn seek_time(&mut self, i_time: VlcTick) -> VlcResult<()> {
        if self.sys.cur_title < 0
            || (self.sys.cur_title as usize) >= self.sys.titles.len()
            || self.sys.i_title_blocks == 0
        {
            return Err(VlcError::Generic("invalid title state for time seek".into()));
        }

        let length = self.ops.title_length(&self.sys);
        if length <= 0 {
            return Err(VlcError::Generic("title length unavailable for time seek".into()));
        }

        let t = i_time.clamp(0, length);
        let raw_block_offset =
            (t as i128 * self.sys.i_title_blocks as i128) / (length as i128);
        let block_offset = raw_block_offset.clamp(0, u32::MAX as i128) as u32;
        let seek_offset = self.ops.time_to_seek_offset(&self.sys, t, block_offset);
        self.ops.seek(&mut self.sys, seek_offset)
    }

    /// Handle demuxer control queries (`Control`).
    pub fn control(&mut self, query: DemuxControl) -> VlcResult<DemuxControlReply> {
        if !self.sys.has_vts_file && self.ops.requires_vts() {
            return Err(VlcError::Generic("missing VTS file".into()));
        }

        match query {
            DemuxControl::GetPosition => {
                if matches!(self.sys.dvd_type, DvdType::Video | DvdType::VideoRecording)
                    && self.sys.cur_title >= 0
                    && (self.sys.cur_title as usize) < self.sys.titles.len()
                {
                    let length = self.sys.titles[self.sys.cur_title as usize].length;
                    if length > 0 {
                        if let Some(time) = self.ops.timeline_base(&self.sys) {
                            let clamped = time.clamp(0, length);
                            return Ok(DemuxControlReply::Position(clamped as f64 / length as f64));
                        }
                    }
                }
                let pos = if self.sys.i_title_blocks > 0 {
                    self.sys.i_title_offset as f64 / self.sys.i_title_blocks as f64
                } else {
                    0.0
                };
                Ok(DemuxControlReply::Position(pos))
            }
            DemuxControl::SetPosition(f) => {
                if self.sys.dvd_type == DvdType::Video {
                    let length = self.ops.title_length(&self.sys);
                    if length > 0 {
                        let target = (f * length as f64) as VlcTick;
                        self.seek_time(target)?;
                        return Ok(DemuxControlReply::Ok);
                    }
                }
                let block = (f * self.sys.i_title_blocks as f64).max(0.0) as u32;
                self.ops.seek(&mut self.sys, block)?;
                Ok(DemuxControlReply::Ok)
            }
            DemuxControl::GetTime => {
                if self.sys.cur_title < 0 || (self.sys.cur_title as usize) >= self.sys.titles.len() {
                    return Err(VlcError::Generic("invalid current title".into()));
                }
                if self.sys.i_title_blocks == 0 {
                    return Err(VlcError::Generic("zero title blocks".into()));
                }
                let length = self.ops.title_length(&self.sys);
                if matches!(self.sys.dvd_type, DvdType::Video | DvdType::VideoRecording) && length > 0 {
                    if let Some(time) = self.ops.timeline_base(&self.sys) {
                        return Ok(DemuxControlReply::Time(time.clamp(0, length)));
                    }
                }
                let approx = (self.sys.i_title_offset as i128 * length as i128)
                    / (self.sys.i_title_blocks as i128);
                Ok(DemuxControlReply::Time(approx as VlcTick))
            }
            DemuxControl::SetTime(t) => {
                self.seek_time(t)?;
                Ok(DemuxControlReply::Ok)
            }
            DemuxControl::GetLength => {
                if self.sys.cur_title >= 0 && (self.sys.cur_title as usize) < self.sys.titles.len() {
                    Ok(DemuxControlReply::Length(self.ops.title_length(&self.sys)))
                } else {
                    Err(VlcError::Generic("invalid current title".into()))
                }
            }
            DemuxControl::CanPause | DemuxControl::CanSeek | DemuxControl::CanControlPace => {
                Ok(DemuxControlReply::Bool(true))
            }
            DemuxControl::SetPauseState(_) => Ok(DemuxControlReply::Ok),
            DemuxControl::GetTitleInfo => Ok(DemuxControlReply::TitleInfo {
                titles: self.sys.titles.clone(),
                title_offset: 1,
                chapter_offset: 1,
            }),
            DemuxControl::SetTitle(title) => {
                self.ops.set_area(&mut self.sys, title, 0, -1).map_err(|_| {
                    self.logs.push("cannot set title/chapter".into());
                    VlcError::Generic("cannot set title/chapter".into())
                })?;
                self.sys.updates |= INPUT_UPDATE_TITLE | INPUT_UPDATE_SEEKPOINT;
                self.sys.cur_title = title;
                self.sys.cur_chapter = 0;
                Ok(DemuxControlReply::Ok)
            }
            DemuxControl::SetSeekpoint(chapter) => {
                self.ops.set_area(&mut self.sys, -1, chapter, -1).map_err(|_| {
                    self.logs.push("cannot set title/chapter".into());
                    VlcError::Generic("cannot set title/chapter".into())
                })?;
                self.sys.updates |= INPUT_UPDATE_SEEKPOINT;
                self.sys.cur_chapter = chapter;
                Ok(DemuxControlReply::Ok)
            }
            DemuxControl::TestAndClearFlags(mask) => {
                let matched = mask & self.sys.updates;
                self.sys.updates &= !matched;
                Ok(DemuxControlReply::Flags(matched))
            }
            DemuxControl::GetTitle => Ok(DemuxControlReply::Int(self.sys.cur_title)),
            DemuxControl::GetSeekpoint => Ok(DemuxControlReply::Int(self.sys.cur_chapter)),
            DemuxControl::GetPtsDelay => {
                Ok(DemuxControlReply::Length(vlc_tick_from_ms(self.sys.disc_caching_ms)))
            }
            DemuxControl::GetType => Ok(DemuxControlReply::Int(ITEM_TYPE_DISC)),
        }
    }

    /// Execute one demux iteration (`Demux`).
    pub fn demux(&mut self) -> VlcResult<DemuxStep> {
        if !self.sys.has_vts_file && self.ops.requires_vts() {
            return Ok(DemuxStep::Eof);
        }

        let dvd_type = self.sys.dvd_type;
        let mut buffer = [0u8; DVD_VIDEO_LB_LEN * DVD_BLOCK_READ_ONCE];

        let mut at_end_of_title = (dvd_type == DvdType::VideoRecording
            && self.sys.i_cur_cell >= self.sys.i_title_end_cell
            && self.sys.i_pack_len == 0)
            || (dvd_type == DvdType::Audio
                && self.sys.i_pack_len == 0
                && self.sys.i_cur_block > self.sys.i_title_end_block)
            || (dvd_type == DvdType::Video
                && self.sys.i_cur_cell >= self.sys.cur_pgc.nr_of_cells);

        if self.sys.i_pack_len == 0
            && dvd_type == DvdType::VideoRecording
            && self.sys.i_cur_cell < self.sys.i_title_end_cell
        {
            self.advance_vr_program()?;
            at_end_of_title |=
                self.sys.i_cur_cell >= self.sys.i_title_end_cell && self.sys.i_pack_len == 0;
        } else if self.sys.i_pack_len == 0 && dvd_type == DvdType::Audio {
            if self.sys.i_cur_block <= self.sys.i_title_end_block {
                self.sys.i_pack_len = self.sys.i_title_end_block - self.sys.i_cur_block + 1;
            }
        } else if self.sys.i_pack_len == 0 && dvd_type == DvdType::Video {
            let read = self.backend.read_blocks(
                &mut self.sys.disc,
                self.sys.i_next_vobu,
                1,
                &mut buffer[..DVD_VIDEO_LB_LEN],
            )?;
            if read != 1 {
                return Err(VlcError::Io(format!(
                    "read failed for block {}",
                    self.sys.i_next_vobu
                )));
            }

            self.ops
                .handle_dsi(&mut self.sys, &buffer[..DVD_VIDEO_LB_LEN]);
            self.demux_block(&buffer[..DVD_VIDEO_LB_LEN]);

            if self.sys.i_pack_len >= 1024 {
                self.logs.push(format!(
                    "i_pack_len >= 1024 ({}). This shouldn't happen!",
                    self.sys.i_pack_len
                ));
                return Ok(DemuxStep::Eof);
            }

            self.sys.i_cur_block += 1;
            self.sys.i_title_offset += 1;
        }

        if at_end_of_title {
            let mut k = self.sys.i_title;
            loop {
                k += 1;
                if k >= self.sys.titles.len() as i32 {
                    return Ok(DemuxStep::Eof);
                }
                if self.ops.set_area(&mut self.sys, k, 0, -1).is_ok() {
                    break;
                }
                self.logs
                    .push(format!("Failed next title, trying another: {k}"));
            }
        }

        let blocks_once = (self.sys.i_pack_len.max(0) as usize).min(DVD_BLOCK_READ_ONCE);
        self.sys.i_pack_len -= blocks_once as i32;

        if blocks_once > 0 {
            let byte_len = blocks_once * DVD_VIDEO_LB_LEN;
            let read = self.backend.read_blocks(
                &mut self.sys.disc,
                self.sys.i_cur_block,
                blocks_once,
                &mut buffer[..byte_len],
            )?;
            if read != blocks_once {
                return Err(VlcError::Io(format!(
                    "read failed for {read}/{blocks_once} blocks at 0x{:02x}",
                    self.sys.i_cur_block
                )));
            }

            let block_start = self.sys.i_cur_block;
            let title_offset_start = self.sys.i_title_offset;

            for i in 0..read {
                self.sys.i_cur_block = block_start + i as i32;
                let off = i * DVD_VIDEO_LB_LEN;
                self.demux_block(&buffer[off..off + DVD_VIDEO_LB_LEN]);
            }

            self.sys.i_cur_block = block_start + read as i32;
            if dvd_type != DvdType::VideoRecording {
                self.sys.i_title_offset = title_offset_start + read as i32;
            }
        }

        Ok(DemuxStep::Continue)
    }

    fn advance_vr_program(&mut self) -> VlcResult<()> {
        let mut advanced = false;
        let cur_cell = self.sys.i_cur_cell;
        let (srpn, nr_of_programs, mut map) = {
            let ud = self
                .sys
                .ud_pgcit
                .as_ref()
                .ok_or_else(|| VlcError::Generic("missing DVD-VR ud_pgcit".into()))?;
            let pgc_gi = self
                .sys
                .pgc_gi
                .as_ref()
                .ok_or_else(|| VlcError::Generic("missing DVD-VR pgc_gi".into()))?;
            let srpn = ud
                .m_c_gi
                .get(cur_cell as usize)
                .ok_or_else(|| VlcError::Generic("DVD-VR cell index out of range".into()))?
                .m_vobi_srpn;
            let nr = pgc_gi.pgi.len();
            if srpn == 0 || srpn as usize > nr {
                return Err(VlcError::Generic(format!("invalid m_vobi_srpn {srpn}")));
            }
            (srpn, nr, pgc_gi.pgi[srpn as usize - 1].map)
        };

        let total_sectors = self.ops.vr_program_sector_span(&self.sys, &map);
        let block_end = map.vob_offset.saturating_add(total_sectors);

        if total_sectors > 0
            && self.sys.i_cur_block >= 0
            && (self.sys.i_cur_block as u32) >= block_end
        {
            let mut cell_offset = 0u32;
            {
                let ud = self
                    .sys
                    .ud_pgcit
                    .as_ref()
                    .ok_or_else(|| VlcError::Generic("missing DVD-VR ud_pgcit".into()))?;
                let pgc_gi = self
                    .sys
                    .pgc_gi
                    .as_ref()
                    .ok_or_else(|| VlcError::Generic("missing DVD-VR pgc_gi".into()))?;
                for c in self.sys.i_title_start_cell..self.sys.i_cur_cell {
                    let cell_srpn = ud
                        .m_c_gi
                        .get(c as usize)
                        .ok_or_else(|| VlcError::Generic("DVD-VR cell index out of range".into()))?
                        .m_vobi_srpn;
                    if cell_srpn == 0 || cell_srpn as usize > nr_of_programs {
                        return Err(VlcError::Generic(format!(
                            "invalid m_vobi_srpn {cell_srpn}"
                        )));
                    }
                    cell_offset = cell_offset
                        .saturating_add(pgc_gi.pgi[cell_srpn as usize - 1].map.nr_of_vobu_info);
                }
            }

            self.sys.i_title_offset =
                cell_offset.saturating_add(map.nr_of_vobu_info) as i32;
            self.sys.i_cur_cell += 1;
            self.sys.reset_cell_ts();
            advanced = true;

            if self.sys.i_cur_cell < self.sys.i_title_end_cell {
                let ud = self
                    .sys
                    .ud_pgcit
                    .as_ref()
                    .ok_or_else(|| VlcError::Generic("missing DVD-VR ud_pgcit".into()))?;
                let pgc_gi = self
                    .sys
                    .pgc_gi
                    .as_ref()
                    .ok_or_else(|| VlcError::Generic("missing DVD-VR pgc_gi".into()))?;
                let next_srpn = ud
                    .m_c_gi
                    .get(self.sys.i_cur_cell as usize)
                    .ok_or_else(|| VlcError::Generic("DVD-VR cell index out of range".into()))?
                    .m_vobi_srpn;
                if next_srpn == 0 || next_srpn as usize > nr_of_programs {
                    return Err(VlcError::Generic(format!(
                        "invalid m_vobi_srpn {next_srpn}"
                    )));
                }
                map = pgc_gi.pgi[next_srpn as usize - 1].map;
            }
        } else {
            let _ = srpn;
        }

        if advanced && self.sys.i_cur_cell < self.sys.i_title_end_cell {
            self.sys.i_cur_block = map.vob_offset as i32;
            self.sys.i_pack_len = self.ops.vr_program_sector_span(&self.sys, &map) as i32;
            self.ops.find_cell(&mut self.sys);
        }
        Ok(())
    }

    /// Demux a single PS block (`DemuxBlock`).
    pub fn demux_block(&mut self, mut slice: &[u8]) {
        while !slice.is_empty() {
            let pkt_size = ps_pkt_size(slice);
            if pkt_size <= 0 || (pkt_size as usize) > slice.len() {
                break;
            }
            let size = pkt_size as usize;
            let raw = &slice[..size];

            match 0x100u32 | u32::from(raw[3]) {
                0x1b9 | 0x1bb | 0x1bc => {}
                0x1ba => {
                    if let Some((scr, mux_rate)) = ps_pkt_parse_pack(raw) {
                        if self.sys.cell_ts.dvd == VLC_TICK_INVALID
                            || self.sys.cell_ts.ps == VLC_TICK_INVALID
                        {
                            if let Some(base) = self.ops.timeline_base(&self.sys) {
                                self.sys.cell_ts.dvd = VLC_TICK_0 + base;
                                self.sys.cell_ts.ps = scr;
                            }
                        }

                        if let Some(shift) = self.sys.cell_ts_shift() {
                            let pcr = (scr + shift).max(VLC_TICK_0);
                            self.es_out.set_pcr(pcr);
                        } else {
                            if self.sys.cell_ts.dvd != VLC_TICK_INVALID {
                                self.logs
                                    .push("segment timestamp anchor not initialized yet".into());
                            }
                            self.es_out.set_pcr(scr);
                        }
                        if mux_rate > 0 {
                            self.sys.i_mux_rate = mux_rate;
                        }
                    }
                }
                _ => {
                    let id = ps_pkt_id(raw, self.ops.ps_source());
                    if id >= 0xc0 {
                        let tk_idx = ps_id_to_tk(id as u32);
                        if !self.sys.tk[tk_idx].configured {
                            self.es_new(id, 0, 0, None);
                        }
                        let es_id = self.sys.tk[tk_idx].es_id;
                        let skip = self.sys.tk[tk_idx].skip;
                        if let Some(es_id) = es_id {
                            if let Some(mut pkt) = ps_pkt_parse_pes(raw, skip) {
                                self.ops.adjust_anchor(&mut self.sys, &mut pkt);
                                if let Some(shift) = self.sys.cell_ts_shift() {
                                    let mut lift: VlcTick = 0;
                                    if pkt.dts != VLC_TICK_INVALID {
                                        let need = VLC_TICK_0
                                            .saturating_sub(pkt.dts.saturating_add(shift));
                                        if need > lift {
                                            lift = need;
                                        }
                                    }
                                    if pkt.pts != VLC_TICK_INVALID {
                                        let need = VLC_TICK_0
                                            .saturating_sub(pkt.pts.saturating_add(shift));
                                        if need > lift {
                                            lift = need;
                                        }
                                    }
                                    if pkt.dts != VLC_TICK_INVALID {
                                        pkt.dts = pkt.dts.saturating_add(shift).saturating_add(lift);
                                    }
                                    if pkt.pts != VLC_TICK_INVALID {
                                        pkt.pts = pkt.pts.saturating_add(shift).saturating_add(lift);
                                    }
                                }
                                self.es_out.send(es_id, pkt);
                            }
                        }
                    }
                }
            }

            slice = &slice[size..];
        }
    }

    /// Register a new elementary stream (`DvdReadESNew`).
    pub fn es_new(
        &mut self,
        i_id: i32,
        i_lang: i32,
        i_code_ext: i32,
        description: Option<&str>,
    ) {
        let tk_idx = ps_id_to_tk(i_id.max(0) as u32);
        if self.sys.tk[tk_idx].configured {
            return;
        }

        if ps_track_fill(
            &mut self.sys.tk[tk_idx],
            i_id,
            None,
            PsMappingOverride::Mpeg2Only,
        )
        .is_err()
        {
            self.logs
                .push(format!("unknown codec for id=0x{:x}", i_id));
            return;
        }

        let language = if i_lang != 0 && i_lang != 0xffff {
            let b0 = ((i_lang >> 8) & 0xff) as u8;
            let b1 = (i_lang & 0xff) as u8;
            if b0 != 0 {
                let bytes: &[u8] = if b1 != 0 { &[b0, b1] } else { &[b0] };
                Some(String::from_utf8_lossy(bytes).into_owned())
            } else {
                None
            }
        } else {
            None
        };

        let sar_num = self.sys.sar_num;
        let sar_den = self.sys.sar_den;
        let clut = self.sys.clut;
        let tk = &mut self.sys.tk[tk_idx];

        match tk.fmt.cat {
            EsCategory::Video => {
                tk.fmt.video.sar_num = sar_num;
                tk.fmt.video.sar_den = sar_den;
            }
            EsCategory::Audio => {
                tk.fmt.language = language;
                if let Some(desc) = description {
                    tk.fmt.description = Some(desc.to_owned());
                } else if i_code_ext >= 0 {
                    if let Some(Some(desc)) = DVD_AUDIO_CODE_EXT.get(i_code_ext as usize) {
                        tk.fmt.description = Some((*desc).to_owned());
                    }
                }
            }
            EsCategory::Spu => {
                tk.fmt.spu.b_palette = true;
                tk.fmt.spu.palette = clut;
                tk.fmt.language = language;
                if i_code_ext >= 0 {
                    if let Some(Some(desc)) = DVD_SPU_CODE_EXT.get(i_code_ext as usize) {
                        tk.fmt.description = Some((*desc).to_owned());
                    }
                    if i_code_ext as usize == DVD_SUBP_CODE_EXT_FORCED {
                        tk.fmt.spu.b_forced = true;
                    }
                }
            }
            EsCategory::Unknown | EsCategory::Data => {}
        }

        let es_id = self.es_out.add(&tk.fmt);
        tk.es_id = Some(es_id);
        tk.configured = true;
    }
}

/// Map a PS stream ID (`>= 0xc0`) to its `PsTrack` index (`ps_id_to_tk`).
pub fn ps_id_to_tk(i_id: u32) -> usize {
    if i_id < 0xc0 {
        return 0;
    }
    if i_id <= 0xff {
        return (i_id - 0xc0) as usize;
    }
    if (i_id & 0xff00) == PS_PACKET_ID_MASK_VOB {
        return (256 - 0xc0 + (i_id & 0xff)) as usize;
    }
    if (i_id & 0xff00) == PS_PACKET_ID_MASK_EXTENDED {
        return (512 - 0xc0 + (i_id & 0xff)) as usize;
    }
    if (i_id & 0xff00) == PS_PACKET_ID_MASK_AOB {
        return (768 - 0xc0 + (i_id & 0x07)) as usize;
    }
    0
}

/// Convert a 90 kHz clock value to `VlcTick` (`FROM_SCALE`).
pub const fn from_scale_90khz(ts_90khz: i64) -> VlcTick {
    VLC_TICK_0 + (ts_90khz * 100 / 9)
}

/// Extract a 33-bit 90 kHz PES PTS/DTS timestamp (`ExtractPESTimestamp`).
pub fn extract_pes_timestamp(data: &[u8], flags: u8) -> Option<i64> {
    if data.len() < 5 {
        return None;
    }
    if (data[0] & 0xC1) != 0x01
        || (data[2] & 0x01) != 0x01
        || (data[4] & 0x01) != 0x01
        || (data[0] & 0x30) == 0
        || (data[0] >> 5) > flags
    {
        return None;
    }
    let ts = (i64::from(data[0] & 0x0e) << 29)
        | (i64::from(data[1]) << 22)
        | (i64::from(data[2] & 0xfe) << 14)
        | (i64::from(data[3]) << 7)
        | (i64::from(data[4]) >> 1);
    Some(ts)
}

/// Extract a 33-bit 90 kHz PS pack header SCR timestamp (`ExtractPackHeaderTimestamp`).
pub fn extract_pack_header_timestamp(data: &[u8]) -> Option<i64> {
    if data.len() < 5 {
        return None;
    }
    let ts = (i64::from(data[0] & 0x38) << 27)
        | (i64::from(data[0] & 0x03) << 28)
        | (i64::from(data[1]) << 20)
        | (i64::from(data[2] & 0xf8) << 12)
        | (i64::from(data[2] & 0x03) << 13)
        | (i64::from(data[3]) << 5)
        | (i64::from(data[4]) >> 3);
    Some(ts)
}

/// Compute the size of the next PS packet in `p` (`ps_pkt_size`).
pub fn ps_pkt_size(p: &[u8]) -> i32 {
    if p.len() < 4 {
        return -1;
    }
    match p[3] {
        PS_STREAM_ID_END_STREAM => 4,
        PS_STREAM_ID_PACK_HEADER => {
            if p.len() >= 14 && (p[4] >> 6) == 0x01 {
                14 + i32::from(p[13] & 0x07)
            } else if p.len() >= 12 && (p[4] >> 4) == 0x02 {
                12
            } else {
                -1
            }
        }
        _ => {
            if p.len() >= 6 {
                6 + ((i32::from(p[4]) << 8) | i32::from(p[5]))
            } else {
                -1
            }
        }
    }
}

/// Parse an MPEG-1/MPEG-2 Pack Header (`ps_pkt_parse_pack`), returning `(scr, mux_rate)`.
pub fn ps_pkt_parse_pack(pkt: &[u8]) -> Option<(VlcTick, i32)> {
    if pkt.len() >= 14 && (pkt[4] >> 6) == 0x01 {
        let scr_90khz = extract_pack_header_timestamp(&pkt[4..])?;
        let mux_rate =
            (i32::from(pkt[10]) << 14) | (i32::from(pkt[11]) << 6) | (i32::from(pkt[12]) >> 2);
        Some((from_scale_90khz(scr_90khz), mux_rate))
    } else if pkt.len() >= 12 && (pkt[4] >> 4) == 0x02 {
        let scr_90khz = extract_pes_timestamp(&pkt[4..], 0x02)?;
        let mux_rate = (i32::from(pkt[9] & 0x7f) << 15)
            | (i32::from(pkt[10]) << 7)
            | (i32::from(pkt[11]) >> 1);
        Some((from_scale_90khz(scr_90khz), mux_rate))
    } else {
        None
    }
}

/// Return the normalized stream ID of a PES packet (`ps_pkt_id`).
pub fn ps_pkt_id(pkt: &[u8], source: PsSource) -> i32 {
    if pkt.len() < 4 {
        return 0;
    }
    if pkt[3] == STREAM_ID_PRIVATE_STREAM_1 {
        let mut sub_id: u32 = 0;
        if pkt.len() >= 9 && pkt.len() > 9 + usize::from(pkt[8]) {
            let start = 9 + usize::from(pkt[8]);
            sub_id = u32::from(pkt[start]);

            if sub_id == 0xa0 && pkt.len() >= start + 7 && pkt[start + 6] != 0x80 {
                return (PS_PACKET_ID_MASK_AOB | (sub_id & 0x01)) as i32;
            }
            if sub_id == 0xa1 && source == PsSource::Aob {
                return (PS_PACKET_ID_MASK_AOB | (sub_id & 0x01)) as i32;
            }
        }
        return (PS_PACKET_ID_MASK_VOB | sub_id) as i32;
    }

    if pkt.len() >= 9
        && pkt[3] == STREAM_ID_EXTENDED_STREAM_ID
        && (pkt[6] & 0xC0) == 0x80
        && (pkt[7] & 0x01) == 0x01
    {
        let flags = pkt[7];
        let mut skip = 9usize;
        if (flags & 0x80) != 0 {
            skip += 5;
            if (flags & 0x40) != 0 {
                skip += 5;
            }
        }
        if (flags & 0x20) != 0 {
            skip += 6;
        }
        if (flags & 0x10) != 0 {
            skip += 3;
        }
        if (flags & 0x08) != 0 {
            skip += 1;
        }
        if (flags & 0x04) != 0 {
            skip += 1;
        }
        if (flags & 0x02) != 0 {
            skip += 2;
        }

        if skip < pkt.len() && (pkt[skip] & 0x01) != 0 {
            let flags2 = pkt[skip];
            skip += 1;
            if (flags2 & 0x80) != 0 {
                skip += 16;
            }
            if (flags2 & 0x40) != 0 && skip < pkt.len() {
                skip += 1 + usize::from(pkt[skip]);
            }
            if (flags2 & 0x20) != 0 {
                skip += 2;
            }
            if (flags2 & 0x10) != 0 {
                skip += 2;
            }
            if skip + 1 < pkt.len() {
                let ext_len = pkt[skip] & 0x7f;
                if ext_len >= 1 && ((pkt[skip + 1] >> 7) & 0x1) == 0 {
                    return (PS_PACKET_ID_MASK_EXTENDED | u32::from(pkt[skip + 1] & 0x7f)) as i32;
                }
            }
        }
    }

    i32::from(pkt[3])
}

/// Parse a PES packet header and strip `skip_extra` bytes (`ps_pkt_parse_pes`).
pub fn ps_pkt_parse_pes(pes: &[u8], skip_extra: i32) -> Option<VlcFrame> {
    if pes.len() < 9 || pes[0] != 0 || pes[1] != 0 || pes[2] != 1 {
        return None;
    }

    let mut i_dts = TS_90KHZ_INVALID;
    let mut i_pts = TS_90KHZ_INVALID;
    let mut scrambling = false;
    let mut skip: usize = match pes[3] {
        STREAM_ID_PROGRAM_STREAM_MAP
        | STREAM_ID_PADDING
        | STREAM_ID_PRIVATE_STREAM_2
        | STREAM_ID_ECM
        | STREAM_ID_EMM
        | STREAM_ID_PROGRAM_STREAM_DIRECTORY
        | STREAM_ID_DSM_CC
        | STREAM_ID_H222_1_TYPE_E => 6,
        _ => {
            if (pes[6] & 0xC0) == 0x80 {
                scrambling = (pes[6] & 0x30) != 0;
                if (pes[7] & 0x80) != 0 {
                    if pes.len() >= 14 {
                        if let Some(ts) = extract_pes_timestamp(&pes[9..], pes[7] >> 6) {
                            i_pts = ts;
                        }
                    }
                    if (pes[7] & 0x40) != 0 && pes.len() >= 19 {
                        if let Some(ts) = extract_pes_timestamp(&pes[14..], 0x01) {
                            i_dts = ts;
                        }
                    }
                }
                usize::from(pes[8]) + 9
            } else {
                let mut s = 6usize;
                while s < 23 && pes[s] == 0xff {
                    s += 1;
                    if pes.len() < s + 1 {
                        return None;
                    }
                }
                if s == 23 {
                    return None;
                }
                if (pes[s] & 0xC0) == 0x40 {
                    s += 2;
                }
                if pes.len() < s + 1 {
                    return None;
                }
                if (pes[s] & 0x20) != 0 {
                    if pes.len() >= s + 5 {
                        if let Some(ts) = extract_pes_timestamp(&pes[s..], pes[s] >> 4) {
                            i_pts = ts;
                        }
                    }
                    if (pes[s] & 0x10) != 0 && pes.len() >= s + 10 {
                        if let Some(ts) = extract_pes_timestamp(&pes[s + 5..], 0x01) {
                            i_dts = ts;
                        }
                        s += 10;
                    } else {
                        s += 5;
                    }
                } else {
                    if pes[s] != 0x0F {
                        return None;
                    }
                    s += 1;
                }
                s
            }
        }
    };

    if skip_extra >= 0 {
        skip = skip.saturating_add(skip_extra as usize);
    } else if pes.len() > skip + 3 {
        let aob_id = ps_pkt_id(pes, PsSource::Aob) as u32;
        let vob_id = ps_pkt_id(pes, PsSource::Vob) as u32;
        if aob_id == PS_AOB_PACKET_ID_MLP || vob_id == PS_VOB_PACKET_ID_MLP {
            skip = skip.saturating_add(4 + usize::from(pes[skip + 3]));
        }
    }

    if pes.len() <= skip {
        return None;
    }

    let mut frame = VlcFrame::new(pes[skip..].to_vec());
    if scrambling {
        frame.flags |= BLOCK_FLAG_SCRAMBLED;
    }
    if i_pts != TS_90KHZ_INVALID {
        frame.pts = from_scale_90khz(i_pts);
        frame.dts = if i_dts != TS_90KHZ_INVALID {
            from_scale_90khz(i_dts)
        } else {
            frame.pts
        };
    }

    Some(frame)
}

fn ps_is_eac3(data: &[u8]) -> bool {
    if data.len() < 8 || data[0] != 0x0b || data[1] != 0x77 {
        return false;
    }
    let bsid = data[5] >> 3;
    bsid > 10 && bsid <= 16
}

/// Populate `PsTrack.skip` and `PsTrack.fmt` from a PS stream ID (`ps_track_fill`).
pub fn ps_track_fill(
    tk: &mut PsTrack,
    i_id: i32,
    pkt: Option<&[u8]>,
    map_opt: PsMappingOverride,
) -> VlcResult<()> {
    let b_mpeg2only = map_opt == PsMappingOverride::Mpeg2Only;
    tk.skip = 0;
    tk.id = i_id;

    if map_opt == PsMappingOverride::Psmf {
        tk.fmt.change(EsCategory::Unknown, VlcFourcc::default());
        tk.fmt.id = i_id;
        return Ok(());
    }

    let id_u32 = i_id.max(0) as u32;
    if (id_u32 & 0xff00) == PS_PACKET_ID_MASK_VOB {
        if (id_u32 & 0xf8) == 0x88 || (id_u32 & 0xf8) == 0x98 {
            tk.fmt.change(EsCategory::Audio, CODEC_DTS);
            tk.skip = 4;
        } else if (id_u32 & 0xf8) == 0x80 || (id_u32 & 0xf0) == 0xc0 {
            let mut eac3 = false;
            if (id_u32 & 0xf0) == 0xc0 {
                let p = pkt.ok_or_else(|| VlcError::Generic("missing packet for AC-3 probe".into()))?;
                if p.len() < 9 {
                    return Err(VlcError::Generic("short packet for AC-3 probe".into()));
                }
                let start = 9 + usize::from(p[8]);
                if start + 9 < p.len() {
                    eac3 = ps_is_eac3(&p[start + 4..]);
                }
            }
            tk.fmt.change(
                EsCategory::Audio,
                if eac3 { CODEC_EAC3 } else { CODEC_A52 },
            );
            tk.skip = 4;
        } else if (id_u32 & 0xfc) == 0x00 {
            tk.fmt.change(EsCategory::Spu, CODEC_CVD);
        } else if (id_u32 & 0xff) == 0x0b {
            let eac3 = pkt.is_some_and(|p| p.len() > 9 && ps_is_eac3(&p[9..]));
            tk.fmt.change(
                EsCategory::Audio,
                if eac3 { CODEC_EAC3 } else { CODEC_A52 },
            );
        } else if (id_u32 & 0xff) == 0x10 {
            tk.fmt.change(EsCategory::Spu, CODEC_TELETEXT);
        } else if (id_u32 & 0xe0) == 0x20 {
            tk.fmt.change(EsCategory::Spu, CODEC_SPU);
            tk.skip = 1;
        } else if (id_u32 & 0xff) == 0x70 {
            tk.fmt.change(EsCategory::Spu, CODEC_OGT);
        } else if (id_u32 & 0xf0) == 0xa0 {
            tk.fmt.change(EsCategory::Audio, CODEC_DVD_LPCM);
            tk.skip = 1;
        } else if (id_u32 & 0xf0) == 0xb0 {
            tk.fmt.change(EsCategory::Audio, CODEC_TRUEHD);
            tk.skip = 5;
        } else {
            tk.fmt.change(EsCategory::Unknown, VlcFourcc::default());
            return Err(VlcError::Unsupported(format!("unknown VOB stream id 0x{id_u32:x}")));
        }
    } else if (id_u32 & 0xff00) == PS_PACKET_ID_MASK_EXTENDED {
        let sub_id = (id_u32 & 0xff) as u8;
        if (0x55..=0x5f).contains(&sub_id) || (0x75..=0x7f).contains(&sub_id) {
            tk.fmt.change(EsCategory::Video, CODEC_VC1);
        } else {
            tk.fmt.change(EsCategory::Unknown, VlcFourcc::default());
            return Err(VlcError::Unsupported(format!("unknown extended stream id 0x{id_u32:x}")));
        }
    } else if (id_u32 & 0xff00) == PS_PACKET_ID_MASK_AOB {
        let sub_id = id_u32 & 0x07;
        if sub_id == 0 {
            tk.fmt.change(EsCategory::Audio, CODEC_DVDA_LPCM);
            tk.skip = 1;
        } else if sub_id == 1 {
            tk.fmt.change(EsCategory::Audio, CODEC_MLP);
            tk.skip = -1;
        } else {
            tk.fmt.change(EsCategory::Unknown, VlcFourcc::default());
            return Err(VlcError::Unsupported(format!("unknown AOB stream id 0x{id_u32:x}")));
        }
    } else {
        tk.fmt.change(EsCategory::Unknown, VlcFourcc::default());
        if (id_u32 & 0xf0) == 0xe0 {
            if id_u32 == 0xe2 || id_u32 == 0xe3 {
                tk.fmt.change(EsCategory::Video, CODEC_H264);
            } else if pkt.is_some() || b_mpeg2only {
                tk.fmt.change(EsCategory::Video, CODEC_MPGV);
            }
        } else if (id_u32 & 0xe0) == 0xc0 {
            tk.fmt.change(EsCategory::Audio, CODEC_MPGA);
        } else {
            return Err(VlcError::Unsupported(format!("unknown PS stream id 0x{id_u32:x}")));
        }
    }

    tk.fmt.packetized = false;
    tk.fmt.priority = !i_id & 0x0F;

    if tk.fmt.cat != EsCategory::Unknown || pkt.is_some() {
        Ok(())
    } else {
        Err(VlcError::Generic("unconfigured ES format without packet".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockBackend {
        blocks: Vec<[u8; DVD_VIDEO_LB_LEN]>,
        ifo_format: IfoFormat,
    }

    impl DvdBackend for MockBackend {
        fn open_path(&mut self, path: &str, _dvd_type: DvdType) -> VlcResult<DvdDiscHandle> {
            Ok(DvdDiscHandle {
                id: 1,
                source_label: path.to_owned(),
                has_title_file: true,
            })
        }

        fn open_stream(
            &mut self,
            _dvd_type: DvdType,
            demux_name: Option<&str>,
        ) -> VlcResult<DvdDiscHandle> {
            Ok(DvdDiscHandle {
                id: 2,
                source_label: demux_name.unwrap_or("stream").to_owned(),
                has_title_file: true,
            })
        }

        fn ifo_open(&mut self, _disc: &mut DvdDiscHandle, _title_set: u32) -> VlcResult<IfoInfo> {
            Ok(IfoInfo {
                format: self.ifo_format,
                ud_pgcit: None,
                pgc_gi: None,
            })
        }

        fn udf_volume_info(&mut self, _disc: &DvdDiscHandle) -> Option<String> {
            Some("MOCK_DVD".into())
        }

        fn iso_volume_info(&mut self, _disc: &DvdDiscHandle) -> Option<String> {
            None
        }

        fn read_blocks(
            &mut self,
            _disc: &mut DvdDiscHandle,
            block: i32,
            count: usize,
            out: &mut [u8],
        ) -> VlcResult<usize> {
            let start = usize::try_from(block).map_err(|_| VlcError::InvalidArg("neg block".into()))?;
            let avail = self.blocks.len().saturating_sub(start).min(count);
            for i in 0..avail {
                let off = i * DVD_VIDEO_LB_LEN;
                out[off..off + DVD_VIDEO_LB_LEN].copy_from_slice(&self.blocks[start + i]);
            }
            Ok(avail)
        }
    }

    struct MockEsOut {
        formats: Vec<EsFormat>,
        pcrs: Vec<VlcTick>,
        sent: Vec<(usize, VlcFrame)>,
    }

    impl MockEsOut {
        fn new() -> Self {
            Self {
                formats: Vec::new(),
                pcrs: Vec::new(),
                sent: Vec::new(),
            }
        }
    }

    impl EsOutput for MockEsOut {
        fn add(&mut self, fmt: &EsFormat) -> usize {
            self.formats.push(fmt.clone());
            self.formats.len() - 1
        }

        fn del(&mut self, _es_id: usize) {}

        fn set_pcr(&mut self, pcr: VlcTick) {
            self.pcrs.push(pcr);
        }

        fn send(&mut self, es_id: usize, pkt: VlcFrame) {
            self.sent.push((es_id, pkt));
        }
    }

    struct MockVideoOps;

    impl DvdReadOps for MockVideoOps {
        fn set_area(
            &self,
            sys: &mut DvdReadSys,
            title: i32,
            chapter: i32,
            angle: i32,
        ) -> VlcResult<()> {
            if title >= 0 {
                if (title as usize) >= sys.titles.len() {
                    return Err(VlcError::InvalidArg("title out of range".into()));
                }
                sys.i_title = title;
                sys.has_vts_file = true;
                sys.cur_pgc.nr_of_cells = 1;
                sys.i_cur_cell = 0;
                sys.i_title_blocks = 100;
                sys.i_title_offset = 0;
                sys.i_next_vobu = 0;
            } else if title != -1 || sys.i_title < 0 {
                return Err(VlcError::InvalidArg("title out of range".into()));
            }
            if chapter >= 0 {
                sys.i_chapter = chapter;
            }
            if angle >= 0 {
                sys.i_angle = angle;
            }
            Ok(())
        }

        fn seek(&self, sys: &mut DvdReadSys, block_offset: u32) -> VlcResult<()> {
            sys.i_title_offset = block_offset as i32;
            sys.i_cur_block = block_offset as i32;
            Ok(())
        }

        fn find_cell(&self, _sys: &mut DvdReadSys) {}

        fn title_length(&self, sys: &DvdReadSys) -> VlcTick {
            sys.titles
                .get(sys.cur_title.max(0) as usize)
                .map_or(0, |t| t.length)
        }

        fn demux_titles(&self, sys: &mut DvdReadSys, _angle: &mut i32) {
            sys.titles.push(DvdTitle::new("Title 1", vlc_tick_from_sec(120)));
        }

        fn timeline_base(&self, sys: &DvdReadSys) -> Option<VlcTick> {
            Some(vlc_tick_from_sec(i64::from(sys.i_title_offset)))
        }

        fn time_to_seek_offset(&self, _sys: &DvdReadSys, _time: VlcTick, block_offset: u32) -> u32 {
            block_offset
        }

        fn ps_source(&self) -> PsSource {
            PsSource::Vob
        }

        fn adjust_anchor(&self, _sys: &mut DvdReadSys, _pkt: &mut VlcFrame) {}

        fn requires_vts(&self) -> bool {
            true
        }

        fn handle_dsi(&self, sys: &mut DvdReadSys, _nav_block: &[u8]) {
            sys.i_pack_len = 1;
        }
    }

    #[test]
    fn path_normalization_and_ps_id_mapping() {
        assert_eq!(
            normalize_dvd_path(Some("D:\\VIDEO_TS\\"), None, true),
            "D:\\VIDEO_TS"
        );
        assert_eq!(
            normalize_dvd_path(None, Some("/dev/dvd"), false),
            "/dev/dvd"
        );

        assert_eq!(ps_id_to_tk(0xc0), 0);
        assert_eq!(ps_id_to_tk(0xe0), 0xe0 - 0xc0);
        assert_eq!(ps_id_to_tk(PS_PACKET_ID_MASK_VOB | 0x80), 256 - 0xc0 + 0x80);
        assert_eq!(ps_id_to_tk(PS_PACKET_ID_MASK_AOB | 0x01), 768 - 0xc0 + 1);
        assert!(ps_id_to_tk(PS_PACKET_ID_MASK_AOB | 0x07) < PS_TK_COUNT);
    }

    #[test]
    fn es_new_configures_language_and_forced_spu_palette() {
        let mut backend = MockBackend {
            blocks: Vec::new(),
            ifo_format: IfoFormat::Video,
        };
        let mut es_out = MockEsOut::new();
        let ops = MockVideoOps;
        let cfg = DvdOpenConfig {
            filepath: Some("/disc.iso".into()),
            angle: 1,
            disc_caching_ms: 450,
            ..Default::default()
        };

        let mut demuxer =
            DvdReadDemuxer::open_common(&cfg, DvdType::Video, &mut backend, &mut es_out, &ops)
                .expect("open_common should succeed");
        demuxer.sys.clut[0] = 0x00FF_8080;
        demuxer.sys.sar_num = 16;
        demuxer.sys.sar_den = 9;

        demuxer.es_new(0xe0, 0, 0, None);
        demuxer.es_new(
            (PS_PACKET_ID_MASK_VOB | 0x20) as i32,
            ((b'e' as i32) << 8) | (b'n' as i32),
            DVD_SUBP_CODE_EXT_FORCED as i32,
            None,
        );

        assert_eq!(demuxer.es_out.formats.len(), 2);
        assert_eq!(demuxer.es_out.formats[0].cat, EsCategory::Video);
        assert_eq!(demuxer.es_out.formats[0].video.sar_num, 16);
        assert_eq!(demuxer.es_out.formats[0].video.sar_den, 9);

        assert_eq!(demuxer.es_out.formats[1].cat, EsCategory::Spu);
        assert_eq!(demuxer.es_out.formats[1].language.as_deref(), Some("en"));
        assert_eq!(
            demuxer.es_out.formats[1].description.as_deref(),
            Some("Forced caption")
        );
        assert!(demuxer.es_out.formats[1].spu.b_forced);
        assert!(demuxer.es_out.formats[1].spu.b_palette);
        assert_eq!(demuxer.es_out.formats[1].spu.palette[0], 0x00FF_8080);

        demuxer.close();
    }

    #[test]
    fn demux_block_rebases_scr_and_pes_timestamps_preserving_delta() {
        let mut backend = MockBackend {
            blocks: Vec::new(),
            ifo_format: IfoFormat::Video,
        };
        let mut es_out = MockEsOut::new();
        let ops = MockVideoOps;
        let cfg = DvdOpenConfig {
            filepath: Some("/disc.iso".into()),
            angle: 1,
            disc_caching_ms: 300,
            ..Default::default()
        };

        let mut demuxer =
            DvdReadDemuxer::open_common(&cfg, DvdType::Video, &mut backend, &mut es_out, &ops)
                .expect("open_common should succeed");
        demuxer.sys.i_title_offset = 10; // timeline_base = 10s

        // MPEG-2 Pack Header (14 bytes, SCR = 90000 ticks = 1s, mux_rate = 1)
        let pack: [u8; 14] = [
            0x00, 0x00, 0x01, 0xBA,
            0x44, 0x00, 0x16, 0xFC, 0x84, 0x01, // SCR = 90000 (0x15F90)
            0x00, 0x00, 0x04, 0xF8,
        ];
        // MPEG-2 PES Video Packet (stream 0xE0, length 14, PTS = 180000 = 2s, 4-byte payload)
        let pes: [u8; 20] = [
            0x00, 0x00, 0x01, 0xE0,
            0x00, 0x0E,
            0x80, 0x80, 0x05,
            0x21, 0x00, 0x0B, 0x7E, 0x41, // PTS = 180000 (2s)
            0xAA, 0xBB, 0xCC, 0xDD, 0x11, 0x22,
        ];
        let mut block = Vec::new();
        block.extend_from_slice(&pack);
        block.extend_from_slice(&pes);

        demuxer.demux_block(&block);

        assert_eq!(es_out.pcrs.len(), 1);
        assert_eq!(es_out.pcrs[0], VLC_TICK_0 + vlc_tick_from_sec(10));
        assert_eq!(es_out.sent.len(), 1);
        let (_, frame) = &es_out.sent[0];
        assert_eq!(frame.data, vec![0xAA, 0xBB, 0xCC, 0xDD, 0x11, 0x22]);
        // PS SCR=1s anchored to DVD=10s => shift=+9s => PTS=2s becomes 11s + VLC_TICK_0.
        assert_eq!(frame.pts, VLC_TICK_0 + vlc_tick_from_sec(11));
        assert_eq!(frame.dts, frame.pts);
    }

    #[test]
    fn control_queries_position_time_flags_and_seek() {
        let mut backend = MockBackend {
            blocks: Vec::new(),
            ifo_format: IfoFormat::Video,
        };
        let mut es_out = MockEsOut::new();
        let ops = MockVideoOps;
        let cfg = DvdOpenConfig {
            filepath: Some("/disc.iso".into()),
            angle: 1,
            disc_caching_ms: 250,
            ..Default::default()
        };

        let mut demuxer =
            DvdReadDemuxer::open_common(&cfg, DvdType::Video, &mut backend, &mut es_out, &ops)
                .expect("open_common should succeed");

        assert_eq!(
            demuxer.control(DemuxControl::GetLength).unwrap(),
            DemuxControlReply::Length(vlc_tick_from_sec(120))
        );
        assert_eq!(
            demuxer.control(DemuxControl::GetPtsDelay).unwrap(),
            DemuxControlReply::Length(vlc_tick_from_ms(250))
        );
        assert_eq!(
            demuxer.control(DemuxControl::SetPosition(0.5)).unwrap(),
            DemuxControlReply::Ok
        );
        assert_eq!(demuxer.sys.i_title_offset, 50);

        assert_eq!(
            demuxer.control(DemuxControl::SetSeekpoint(0)).unwrap(),
            DemuxControlReply::Ok
        );
        assert_eq!(
            demuxer
                .control(DemuxControl::TestAndClearFlags(INPUT_UPDATE_SEEKPOINT))
                .unwrap(),
            DemuxControlReply::Flags(INPUT_UPDATE_SEEKPOINT)
        );
        assert_eq!(
            demuxer
                .control(DemuxControl::TestAndClearFlags(INPUT_UPDATE_SEEKPOINT))
                .unwrap(),
            DemuxControlReply::Flags(0)
        );
    }

    #[test]
    fn open_falls_back_through_video_vr_and_audio_order() {
        struct FallbackBackend {
            attempts: Vec<DvdType>,
            closed_discs: usize,
        }

        impl DvdBackend for FallbackBackend {
            fn open_path(&mut self, path: &str, dvd_type: DvdType) -> VlcResult<DvdDiscHandle> {
                self.attempts.push(dvd_type);
                if dvd_type == DvdType::VideoRecording {
                    return Err(VlcError::NotFound("no VR".into()));
                }
                Ok(DvdDiscHandle {
                    id: dvd_type as u64 + 1,
                    source_label: path.to_owned(),
                    has_title_file: true,
                })
            }

            fn open_stream(
                &mut self,
                dvd_type: DvdType,
                demux_name: Option<&str>,
            ) -> VlcResult<DvdDiscHandle> {
                self.open_path(demux_name.unwrap_or("stream"), dvd_type)
            }

            fn ifo_open(&mut self, disc: &mut DvdDiscHandle, _title_set: u32) -> VlcResult<IfoInfo> {
                if disc.id == (DvdType::Video as u64 + 1) {
                    return Err(VlcError::Generic("missing VMG".into()));
                }
                Ok(IfoInfo {
                    format: IfoFormat::Audio,
                    ud_pgcit: None,
                    pgc_gi: None,
                })
            }

            fn udf_volume_info(&mut self, _disc: &DvdDiscHandle) -> Option<String> {
                None
            }

            fn iso_volume_info(&mut self, _disc: &DvdDiscHandle) -> Option<String> {
                Some("AUDIO_DVD".into())
            }

            fn read_blocks(
                &mut self,
                _disc: &mut DvdDiscHandle,
                _block: i32,
                _count: usize,
                _out: &mut [u8],
            ) -> VlcResult<usize> {
                Ok(0)
            }

            fn close_disc(&mut self, _disc: DvdDiscHandle) {
                self.closed_discs += 1;
            }
        }

        let mut backend = FallbackBackend {
            attempts: Vec::new(),
            closed_discs: 0,
        };
        let mut es_out = MockEsOut::new();
        let ops = MockVideoOps;
        let cfg = DvdOpenConfig {
            filepath: Some("/audio_disc.iso".into()),
            angle: 1,
            disc_caching_ms: 300,
            ..Default::default()
        };

        let demuxer =
            DvdReadDemuxer::open(&cfg, &mut backend, &mut es_out, &ops, &ops, &ops)
                .expect("fallback open should succeed on Audio");
        assert_eq!(demuxer.sys.dvd_type, DvdType::Audio);
        demuxer.close();

        assert_eq!(
            backend.attempts,
            vec![DvdType::Video, DvdType::VideoRecording, DvdType::Audio]
        );
        assert_eq!(backend.closed_discs, 2);
    }
}
