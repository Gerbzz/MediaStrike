//! Pure-Rust port of `videolan/vlc` `modules/demux/mp4/heif.c`
//! (ISO/IEC 23008-12 HEIF still picture demuxer).
//!
//! Upstream provenance:
//! - Original file: `modules/demux/mp4/heif.c` (with constants/tables from
//!   `modules/demux/mp4/heif.h`, `modules/demux/mp4/libmp4.h`, and
//!   `modules/packetizer/iso_color_tables.h`).
//! - Copyright (C) 2018 Videolabs, VLC authors and VideoLAN.
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later).

use crate::prelude::*;

/// Default display duration per HEIF still image in seconds (`HEIF_DEFAULT_DURATION`).
pub const HEIF_DEFAULT_DURATION: f64 = 10.0;

/// Maximum `iloc` construction_method == 2 indirection depth (`MAX_ILOC_INDIRECTION`).
pub const MAX_ILOC_INDIRECTION: usize = 2;

/// Block/frame flag marking end of sequence (`BLOCK_FLAG_END_OF_SEQUENCE`).
pub const BLOCK_FLAG_END_OF_SEQUENCE: u32 = 1 << 9;

/// Demuxer flag indicating seekpoint changed (`INPUT_UPDATE_SEEKPOINT`).
pub const INPUT_UPDATE_SEEKPOINT: u32 = 0x0002;

// ---------------------------------------------------------------------------
// FourCC constants (brands, atoms, codecs)
// ---------------------------------------------------------------------------

pub const BRAND_MIF1: VlcFourcc = VlcFourcc::from_bytes(*b"mif1");
pub const BRAND_MSF1: VlcFourcc = VlcFourcc::from_bytes(*b"msf1");
pub const BRAND_HEIC: VlcFourcc = VlcFourcc::from_bytes(*b"heic");
pub const BRAND_HEIX: VlcFourcc = VlcFourcc::from_bytes(*b"heix");
pub const BRAND_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const BRAND_HEVX: VlcFourcc = VlcFourcc::from_bytes(*b"hevx");
pub const BRAND_JPEG: VlcFourcc = VlcFourcc::from_bytes(*b"jpeg");
pub const BRAND_AVCI: VlcFourcc = VlcFourcc::from_bytes(*b"avci");
pub const BRAND_AVCS: VlcFourcc = VlcFourcc::from_bytes(*b"avcs");
pub const BRAND_AVIF: VlcFourcc = VlcFourcc::from_bytes(*b"avif");
pub const BRAND_AVIS: VlcFourcc = VlcFourcc::from_bytes(*b"avis");

pub const ATOM_ROOT: VlcFourcc = VlcFourcc::from_bytes(*b"root");
pub const ATOM_UUID: VlcFourcc = VlcFourcc::from_bytes(*b"uuid");
pub const ATOM_FTYP: VlcFourcc = VlcFourcc::from_bytes(*b"ftyp");
pub const ATOM_META: VlcFourcc = VlcFourcc::from_bytes(*b"meta");
pub const ATOM_IDAT: VlcFourcc = VlcFourcc::from_bytes(*b"idat");
pub const ATOM_ILOC: VlcFourcc = VlcFourcc::from_bytes(*b"iloc");
pub const ATOM_IINF: VlcFourcc = VlcFourcc::from_bytes(*b"iinf");
pub const ATOM_INFE: VlcFourcc = VlcFourcc::from_bytes(*b"infe");
pub const ATOM_IREF: VlcFourcc = VlcFourcc::from_bytes(*b"iref");
pub const ATOM_PITM: VlcFourcc = VlcFourcc::from_bytes(*b"pitm");
pub const ATOM_IPRP: VlcFourcc = VlcFourcc::from_bytes(*b"iprp");
pub const ATOM_IPCO: VlcFourcc = VlcFourcc::from_bytes(*b"ipco");
pub const ATOM_IPMA: VlcFourcc = VlcFourcc::from_bytes(*b"ipma");
pub const ATOM_ISPE: VlcFourcc = VlcFourcc::from_bytes(*b"ispe");
pub const ATOM_CLAP: VlcFourcc = VlcFourcc::from_bytes(*b"clap");
pub const ATOM_PASP: VlcFourcc = VlcFourcc::from_bytes(*b"pasp");
pub const ATOM_IROT: VlcFourcc = VlcFourcc::from_bytes(*b"irot");
pub const ATOM_COLR: VlcFourcc = VlcFourcc::from_bytes(*b"colr");
pub const ATOM_CLLI: VlcFourcc = VlcFourcc::from_bytes(*b"clli");
pub const ATOM_MDCV: VlcFourcc = VlcFourcc::from_bytes(*b"mdcv");
pub const ATOM_HVCC: VlcFourcc = VlcFourcc::from_bytes(*b"hvcC");
pub const ATOM_AVCC: VlcFourcc = VlcFourcc::from_bytes(*b"avcC");
pub const ATOM_AV1C: VlcFourcc = VlcFourcc::from_bytes(*b"av1C");
pub const ATOM_JPEC: VlcFourcc = VlcFourcc::from_bytes(*b"jpeC");
pub const ATOM_AV01: VlcFourcc = VlcFourcc::from_bytes(*b"av01");
pub const ATOM_AVC1: VlcFourcc = VlcFourcc::from_bytes(*b"avc1");
pub const ATOM_HVC1: VlcFourcc = VlcFourcc::from_bytes(*b"hvc1");
pub const ATOM_JPEG: VlcFourcc = VlcFourcc::from_bytes(*b"jpeg");
pub const ATOM_DIMG: VlcFourcc = VlcFourcc::from_bytes(*b"dimg");
pub const ATOM_GRID: VlcFourcc = VlcFourcc::from_bytes(*b"grid");

pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_AV1: VlcFourcc = VlcFourcc::from_bytes(*b"av01");
pub const VLC_CODEC_JPEG: VlcFourcc = VlcFourcc::from_bytes(*b"jpeg");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");

// ---------------------------------------------------------------------------
// Video color & orientation types + ISO/IEC 23001-8 color tables
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal = 0,
    HFlipped = 1,
    VFlipped = 2,
    Rotated180 = 3,
    Transposed = 4,
    Rotated270 = 5,
    Rotated90 = 6,
    AntiTransposed = 7,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt2020,
    DciP3,
    Fcc1953,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef,
    Linear,
    Srgb,
    Bt470Bg,
    Bt470M,
    Bt709,
    SmpteSt2084,
    Smpte240,
    Hlg,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

pub fn iso_23001_8_cp_to_vlc_primaries(v: u8) -> VideoColorPrimaries {
    match v {
        1 => VideoColorPrimaries::Bt709,
        4 => VideoColorPrimaries::Fcc1953,
        5 | 22 => VideoColorPrimaries::Bt601_625,
        6 | 7 => VideoColorPrimaries::Bt601_525,
        9 => VideoColorPrimaries::Bt2020,
        12 => VideoColorPrimaries::DciP3,
        _ => VideoColorPrimaries::Undef,
    }
}

pub fn iso_23001_8_tc_to_vlc_xfer(v: u8) -> VideoTransferFunc {
    match v {
        1 | 6 | 14 | 15 => VideoTransferFunc::Bt709,
        4 => VideoTransferFunc::Bt470M,
        5 => VideoTransferFunc::Bt470Bg,
        7 => VideoTransferFunc::Smpte240,
        8 => VideoTransferFunc::Linear,
        13 => VideoTransferFunc::Srgb,
        16 => VideoTransferFunc::SmpteSt2084,
        18 => VideoTransferFunc::Hlg,
        _ => VideoTransferFunc::Undef,
    }
}

pub fn iso_23001_8_mc_to_vlc_coeffs(v: u8) -> VideoColorSpace {
    match v {
        1 => VideoColorSpace::Bt709,
        5 | 6 => VideoColorSpace::Bt601,
        9 | 10 => VideoColorSpace::Bt2020,
        _ => VideoColorSpace::Undef,
    }
}

// ---------------------------------------------------------------------------
// ES / Video format structures
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoLighting {
    pub max_cll: u16,
    pub max_fall: u16,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoMastering {
    pub primaries: [u16; 6],
    pub white_point: [u16; 2],
    pub max_luminance: u32,
    pub min_luminance: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub orientation: VideoOrientation,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
    pub lighting: VideoLighting,
    pub mastering: VideoMastering,
    pub i_frame_rate: u32,
    pub i_frame_rate_base: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub i_cat: EsCategory,
    pub i_codec: VlcFourcc,
    pub extra: Vec<u8>,
    pub video: VideoFormat,
}

impl EsFormat {
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            i_cat: cat,
            i_codec: codec,
            extra: Vec::new(),
            video: VideoFormat::default(),
        }
    }

    pub fn clean(&mut self) {
        *self = Self::default();
    }
}

// ---------------------------------------------------------------------------
// MP4 / HEIF Box Tree Structures
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mp4IlocExtent {
    pub i_extent_index: u64,
    pub i_extent_offset: u64,
    pub i_extent_length: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mp4IlocItem {
    pub i_item_id: u32,
    pub i_construction_method: u8,
    pub i_data_reference_index: u16,
    pub i_base_offset: u64,
    pub extents: Vec<Mp4IlocExtent>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Mp4IlocData {
    pub i_offset_size: u8,
    pub i_length_size: u8,
    pub i_base_offset_size: u8,
    pub i_index_size: u8,
    pub items: Vec<Mp4IlocItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Mp4InfeData {
    pub i_flags: u32,
    pub i_item_id: u32,
    pub i_item_protection_index: u16,
    pub item_type: VlcFourcc,
    pub psz_item_name: Option<String>,
    pub psz_content_type: Option<String>,
    pub psz_content_encoding: Option<String>,
    pub psz_item_uri_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Mp4RefBoxData {
    pub i_from_item_id: u32,
    pub references: Vec<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mp4PitmData {
    pub i_item_id: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mp4IpmaAssoc {
    pub b_essential: bool,
    pub i_property_index: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Mp4IpmaEntry {
    pub i_item_id: u32,
    pub assocs: Vec<Mp4IpmaAssoc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Mp4IpmaData {
    pub entries: Vec<Mp4IpmaEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mp4IspeData {
    pub i_width: u32,
    pub i_height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mp4ClapData {
    pub i_width: u32,
    pub i_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mp4PaspData {
    pub i_horizontal_spacing: u32,
    pub i_vertical_spacing: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mp4IrotData {
    pub i_ccw_degrees: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mp4ColrNclc {
    pub i_primary_idx: u16,
    pub i_transfer_function_idx: u16,
    pub i_matrix_idx: u16,
    pub i_full_range: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mp4ColrData {
    pub i_type: u32,
    pub nclc: Mp4ColrNclc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mp4CoLLData {
    pub i_max_cll: u16,
    pub i_max_fall: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mp4SmDmData {
    pub primaries: [u16; 6],
    pub white_point: [u16; 2],
    pub i_luminance_max: u32,
    pub i_luminance_min: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Mp4Av1CData {
    pub i_profile: u8,
    pub i_level: u8,
    pub i_presentation_delay: u8,
    pub av1c: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Mp4BoxData {
    #[default]
    None,
    Container,
    Binary(Vec<u8>),
    Iloc(Mp4IlocData),
    Infe(Mp4InfeData),
    RefBox(Mp4RefBoxData),
    Pitm(Mp4PitmData),
    Ipma(Mp4IpmaData),
    Ispe(Mp4IspeData),
    Clap(Mp4ClapData),
    Pasp(Mp4PaspData),
    Irot(Mp4IrotData),
    Colr(Mp4ColrData),
    CoLL(Mp4CoLLData),
    SmDm(Mp4SmDmData),
    Av1C(Mp4Av1CData),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mp4Box {
    pub i_pos: u64,
    pub i_type: VlcFourcc,
    pub i_shortsize: u32,
    pub i_size: u64,
    pub data: Mp4BoxData,
    pub children: Vec<Mp4Box>,
}

impl Mp4Box {
    pub fn new(i_type: VlcFourcc) -> Self {
        Self {
            i_pos: 0,
            i_type,
            i_shortsize: 8,
            i_size: 8,
            data: Mp4BoxData::None,
            children: Vec::new(),
        }
    }

    pub fn header_size(&self) -> usize {
        8 + if self.i_shortsize == 1 { 8 } else { 0 }
            + if self.i_type == ATOM_UUID { 16 } else { 0 }
    }
}

/// Computes MP4 box header size (`mp4_box_headersize`).
pub fn mp4_box_headersize(p_box: &Mp4Box) -> usize {
    p_box.header_size()
}

/// Navigates a `/` separated path in an `Mp4Box` tree (`MP4_BoxGet`),
/// supporting `[index]` child-index segments (e.g. `"meta/iprp/ipco/[0]"`).
pub fn mp4_box_get<'a>(root: &'a Mp4Box, path: &str) -> Option<&'a Mp4Box> {
    let mut cur = root;
    for seg in path.split('/').filter(|s| !s.is_empty()) {
        if let Some(inner) = seg.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let idx: usize = inner.parse().ok()?;
            cur = cur.children.get(idx)?;
        } else {
            let bytes: [u8; 4] = seg.as_bytes().try_into().ok()?;
            let target = VlcFourcc::from_bytes(bytes);
            cur = cur.children.iter().find(|c| c.i_type == target)?;
        }
    }
    Some(cur)
}

/// Returns the parent box and starting index to iterate sibling atoms matching `path`.
fn resolve_atom_siblings<'a>(
    root: &'a Mp4Box,
    path: &str,
) -> Option<(VlcFourcc, &'a [Mp4Box])> {
    let mut parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    let last = parts.pop()?;
    let bytes: [u8; 4] = last.as_bytes().try_into().ok()?;
    let target_type = VlcFourcc::from_bytes(bytes);
    let mut cur = root;
    for seg in parts {
        let seg_bytes: [u8; 4] = seg.as_bytes().try_into().ok()?;
        let seg_fourcc = VlcFourcc::from_bytes(seg_bytes);
        cur = cur.children.iter().find(|c| c.i_type == seg_fourcc)?;
    }
    Some((target_type, &cur.children))
}

/// Port of `NextAtom`: returns the index of the next sibling matching `i_type`
/// at `psz_path` after `prev_idx` (or from 0 when `prev_idx` is `None`).
pub fn next_atom_idx(
    root: &Mp4Box,
    i_type: VlcFourcc,
    psz_path: &str,
    prev_idx: Option<usize>,
) -> Option<usize> {
    let (_, siblings) = resolve_atom_siblings(root, psz_path)?;
    let start = match prev_idx {
        None => 0,
        Some(idx) => idx.checked_add(1)?,
    };
    for (offset, child) in siblings.get(start..)?.iter().enumerate() {
        if child.i_type == i_type {
            return Some(start + offset);
        }
    }
    None
}

/// Port of `GetAtom`: returns the index of the next atom matching `i_type`,
/// `psz_path`, and predicate `pf_match`.
pub fn get_atom_idx<F>(
    root: &Mp4Box,
    prev_idx: Option<usize>,
    i_type: VlcFourcc,
    psz_path: &str,
    mut pf_match: F,
) -> Option<usize>
where
    F: FnMut(&Mp4Box) -> bool,
{
    let (_, siblings) = resolve_atom_siblings(root, psz_path)?;
    let mut cur = prev_idx;
    while let Some(idx) = next_atom_idx(root, i_type, psz_path, cur) {
        if pf_match(&siblings[idx]) {
            return Some(idx);
        }
        cur = Some(idx);
    }
    None
}

/// Port of `MatchInfeID`.
pub fn match_infe_id(p_infe: &Mp4Box, item_id: u32) -> bool {
    matches!(&p_infe.data, Mp4BoxData::Infe(d) if d.i_item_id == item_id)
}

/// Port of `MatchPureImage`: returns `true` if `p_infe` has no outgoing `iref` references.
pub fn match_pure_image(p_infe: &Mp4Box, p_root: &Mp4Box) -> bool {
    let item_id = match &p_infe.data {
        Mp4BoxData::Infe(d) => d.i_item_id,
        _ => return false,
    };
    let Some(p_iref) = mp4_box_get(p_root, "meta/iref") else {
        return true;
    };
    for p_refbox in &p_iref.children {
        if let Mp4BoxData::RefBox(rb) = &p_refbox.data {
            if rb.i_from_item_id == item_id {
                return false;
            }
        }
    }
    true
}

// ---------------------------------------------------------------------------
// Stream, ImageDecoder, and EsOut Abstractions
// ---------------------------------------------------------------------------

/// Random-access byte stream abstraction matching `stream_t` operations used by `heif.c`.
pub trait HeifStream {
    fn size(&self) -> VlcResult<u64>;
    fn peek(&self, offset: u64, len: usize) -> VlcResult<Vec<u8>>;
    fn read_at(&mut self, offset: u64, len: usize) -> VlcResult<Vec<u8>>;
}

/// In-memory byte slice implementation of `HeifStream`.
#[derive(Debug, Clone)]
pub struct SliceStream<'a>(pub &'a [u8]);

impl<'a> HeifStream for SliceStream<'a> {
    fn size(&self) -> VlcResult<u64> {
        Ok(self.0.len() as u64)
    }

    fn peek(&self, offset: u64, len: usize) -> VlcResult<Vec<u8>> {
        let start = usize::try_from(offset).map_err(|_| VlcError::InvalidArg("offset".into()))?;
        if start >= self.0.len() {
            return Ok(Vec::new());
        }
        let end = start.saturating_add(len).min(self.0.len());
        Ok(self.0[start..end].to_vec())
    }

    fn read_at(&mut self, offset: u64, len: usize) -> VlcResult<Vec<u8>> {
        self.peek(offset, len)
    }
}

/// Decoded RGBA tile picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedPicture {
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub pitch: usize,
    pub visible_lines: u32,
    pub pixels: Vec<u8>,
}

/// Image tile decoder abstraction (`image_handler_t` / `image_Read`).
pub trait HeifImageDecoder {
    fn decode_rgba(&mut self, encoded: &[u8], fmt: &EsFormat) -> Option<DecodedPicture>;
}

/// Elementary stream output abstraction (`es_out_t`).
pub trait HeifEsOut {
    fn add_es(&mut self, fmt: &EsFormat) -> Option<u64>;
    fn del_es(&mut self, id: u64);
    fn send(&mut self, id: u64, frame: VlcFrame) -> VlcResult<()>;
    fn set_pcr(&mut self, pcr: VlcTick);
    fn drain(&mut self) -> VlcResult<()>;
    fn is_empty(&self) -> bool;
}

/// In-memory `HeifEsOut` recorder for deterministic testing and pipeline integration.
#[derive(Debug, Default)]
pub struct RecordingEsOut {
    next_id: u64,
    pub active_es: Vec<(u64, EsFormat)>,
    pub sent_frames: Vec<(u64, VlcFrame)>,
    pub pcr_history: Vec<VlcTick>,
    pub empty: bool,
}

impl RecordingEsOut {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            active_es: Vec::new(),
            sent_frames: Vec::new(),
            pcr_history: Vec::new(),
            empty: true,
        }
    }
}

impl HeifEsOut for RecordingEsOut {
    fn add_es(&mut self, fmt: &EsFormat) -> Option<u64> {
        let id = self.next_id;
        self.next_id += 1;
        self.active_es.push((id, fmt.clone()));
        Some(id)
    }

    fn del_es(&mut self, id: u64) {
        self.active_es.retain(|(eid, _)| *eid != id);
    }

    fn send(&mut self, id: u64, frame: VlcFrame) -> VlcResult<()> {
        self.sent_frames.push((id, frame));
        Ok(())
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcr_history.push(pcr);
    }

    fn drain(&mut self) -> VlcResult<()> {
        Ok(())
    }

    fn is_empty(&self) -> bool {
        self.empty
    }
}

// ---------------------------------------------------------------------------
// Seekpoint, Title, Derivation Data, Control Queries
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HeifSeekpoint {
    pub i_time_offset: VlcTick,
    pub psz_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HeifInputTitle {
    pub seekpoints: Vec<HeifSeekpoint>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeifDerivationData {
    ImageGrid {
        rows_minus_one: u8,
        columns_minus_one: u8,
        output_width: u32,
        output_height: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemuxStatus {
    Success,
    Eof,
}

#[derive(Debug)]
pub enum DemuxControl<'a> {
    CanSeek(&'a mut bool),
    GetTitleInfo {
        title: &'a mut Option<HeifInputTitle>,
        title_offset: &'a mut i32,
        seekpoint_offset: &'a mut i32,
    },
    SetTitle(i32),
    GetSeekpoint(&'a mut u32),
    SetSeekpoint(usize),
    TestAndClearFlags(&'a mut u32),
    GetLength(&'a mut VlcTick),
    GetTime(&'a mut VlcTick),
    SetTime(VlcTick),
    GetPosition(&'a mut f64),
    SetPosition(f64),
    CanPause(&'a mut bool),
    SetPauseState(bool),
    CanControlPace(&'a mut bool),
    GetPtsDelay(&'a mut VlcTick),
}

// ---------------------------------------------------------------------------
// Brand Probing & Box Tree Parser (ISO 14496-12 / ISO 23008-12 subset)
// ---------------------------------------------------------------------------

/// Checks the 12-byte file header (`ftyp` + major brand) matching `OpenHEIF`.
pub fn probe_heif_header(header: &[u8]) -> bool {
    if header.len() < 12 {
        return false;
    }
    let box_type = VlcFourcc::from_bytes([header[4], header[5], header[6], header[7]]);
    if box_type != ATOM_FTYP {
        return false;
    }
    let brand = VlcFourcc::from_bytes([header[8], header[9], header[10], header[11]]);
    matches!(
        brand,
        BRAND_MIF1 | BRAND_HEIC | BRAND_HEIX | BRAND_JPEG | BRAND_AVCI | BRAND_AVIF
    )
}

fn read_u16_be(b: &[u8]) -> Option<u16> {
    let arr: [u8; 2] = b.get(..2)?.try_into().ok()?;
    Some(u16::from_be_bytes(arr))
}

fn read_u32_be(b: &[u8]) -> Option<u32> {
    let arr: [u8; 4] = b.get(..4)?.try_into().ok()?;
    Some(u32::from_be_bytes(arr))
}

fn read_u64_be(b: &[u8]) -> Option<u64> {
    let arr: [u8; 8] = b.get(..8)?.try_into().ok()?;
    Some(u64::from_be_bytes(arr))
}

fn read_uint_be_sized(b: &[u8], offset: &mut usize, size: u8) -> Option<u64> {
    let sz = size as usize;
    let slice = b.get(*offset..(*offset).checked_add(sz)?)?;
    *offset += sz;
    let mut val = 0u64;
    for &byte in slice {
        val = (val << 8) | (byte as u64);
    }
    Some(val)
}

fn read_cstr(b: &[u8], offset: &mut usize) -> Option<String> {
    let rest = b.get(*offset..)?;
    if let Some(nul) = rest.iter().position(|&c| c == 0) {
        let s = String::from_utf8_lossy(&rest[..nul]).into_owned();
        *offset += nul + 1;
        Some(s)
    } else {
        None
    }
}

fn parse_infe(payload: &[u8]) -> Mp4BoxData {
    if payload.len() < 4 {
        return Mp4BoxData::None;
    }
    let version = payload[0];
    let flags = ((payload[1] as u32) << 16) | ((payload[2] as u32) << 8) | (payload[3] as u32);
    let mut off = 4usize;

    let mut d = Mp4InfeData {
        i_flags: flags,
        ..Mp4InfeData::default()
    };

    if version == 0 || version == 1 {
        let Some(id) = payload.get(off..off + 2).and_then(read_u16_be) else {
            return Mp4BoxData::None;
        };
        off += 2;
        let Some(prot) = payload.get(off..off + 2).and_then(read_u16_be) else {
            return Mp4BoxData::None;
        };
        off += 2;
        d.i_item_id = id as u32;
        d.i_item_protection_index = prot;
        d.psz_item_name = read_cstr(payload, &mut off);
        d.psz_content_type = read_cstr(payload, &mut off);
        d.psz_content_encoding = read_cstr(payload, &mut off);
    } else {
        if version == 2 {
            let Some(id) = payload.get(off..off + 2).and_then(read_u16_be) else {
                return Mp4BoxData::None;
            };
            off += 2;
            d.i_item_id = id as u32;
        } else if version == 3 {
            let Some(id) = payload.get(off..off + 4).and_then(read_u32_be) else {
                return Mp4BoxData::None;
            };
            off += 4;
            d.i_item_id = id;
        } else {
            return Mp4BoxData::None;
        }
        let Some(prot) = payload.get(off..off + 2).and_then(read_u16_be) else {
            return Mp4BoxData::None;
        };
        off += 2;
        d.i_item_protection_index = prot;
        let Some(t_bytes) = payload.get(off..off + 4) else {
            return Mp4BoxData::None;
        };
        off += 4;
        d.item_type = VlcFourcc::from_bytes([t_bytes[0], t_bytes[1], t_bytes[2], t_bytes[3]]);
        d.psz_item_name = read_cstr(payload, &mut off);
        if d.item_type == VlcFourcc::from_bytes(*b"mime") {
            d.psz_content_type = read_cstr(payload, &mut off);
            d.psz_content_encoding = read_cstr(payload, &mut off);
        } else if d.item_type == VlcFourcc::from_bytes(*b"uri ") {
            d.psz_item_uri_type = read_cstr(payload, &mut off);
        }
    }

    Mp4BoxData::Infe(d)
}

fn parse_iloc(payload: &[u8]) -> Mp4BoxData {
    if payload.len() < 8 {
        return Mp4BoxData::None;
    }
    let version = payload[0];
    let offset_size = (payload[4] >> 4) & 0x0f;
    let length_size = payload[4] & 0x0f;
    let base_offset_size = (payload[5] >> 4) & 0x0f;
    let index_size = if version == 1 || version == 2 {
        payload[5] & 0x0f
    } else {
        0
    };
    let mut off = 6usize;
    let item_count = if version < 2 {
        let Some(c) = payload.get(off..off + 2).and_then(read_u16_be) else {
            return Mp4BoxData::None;
        };
        off += 2;
        c as u32
    } else if version == 2 {
        let Some(c) = payload.get(off..off + 4).and_then(read_u32_be) else {
            return Mp4BoxData::None;
        };
        off += 4;
        c
    } else {
        return Mp4BoxData::None;
    };

    let mut items = Vec::with_capacity((item_count as usize).min(4096));
    for _ in 0..item_count {
        let item_id = if version < 2 {
            let Some(v) = payload.get(off..off + 2).and_then(read_u16_be) else {
                break;
            };
            off += 2;
            v as u32
        } else {
            let Some(v) = payload.get(off..off + 4).and_then(read_u32_be) else {
                break;
            };
            off += 4;
            v
        };
        let construction_method = if version == 1 || version == 2 {
            let Some(v) = payload.get(off..off + 2).and_then(read_u16_be) else {
                break;
            };
            off += 2;
            (v & 0x0f) as u8
        } else {
            0
        };
        let Some(data_ref_idx) = payload.get(off..off + 2).and_then(read_u16_be) else {
            break;
        };
        off += 2;
        let Some(base_offset) = read_uint_be_sized(payload, &mut off, base_offset_size) else {
            break;
        };
        let Some(extent_count) = payload.get(off..off + 2).and_then(read_u16_be) else {
            break;
        };
        off += 2;

        let mut extents = Vec::with_capacity((extent_count as usize).min(4096));
        for _ in 0..extent_count {
            let extent_index = if (version == 1 || version == 2) && index_size > 0 {
                let Some(v) = read_uint_be_sized(payload, &mut off, index_size) else {
                    break;
                };
                v
            } else {
                0
            };
            let Some(extent_offset) = read_uint_be_sized(payload, &mut off, offset_size) else {
                break;
            };
            let Some(extent_length) = read_uint_be_sized(payload, &mut off, length_size) else {
                break;
            };
            extents.push(Mp4IlocExtent {
                i_extent_index: extent_index,
                i_extent_offset: extent_offset,
                i_extent_length: extent_length,
            });
        }
        items.push(Mp4IlocItem {
            i_item_id: item_id,
            i_construction_method: construction_method,
            i_data_reference_index: data_ref_idx,
            i_base_offset: base_offset,
            extents,
        });
    }

    Mp4BoxData::Iloc(Mp4IlocData {
        i_offset_size: offset_size,
        i_length_size: length_size,
        i_base_offset_size: base_offset_size,
        i_index_size: index_size,
        items,
    })
}

fn parse_iref_children(payload: &[u8], version: u8) -> Vec<Mp4Box> {
    let mut children = Vec::new();
    let mut off = 0usize;
    let id_size = if version == 0 { 2 } else { 4 };
    while off + 8 <= payload.len() {
        let Some(sz) = read_u32_be(&payload[off..]) else {
            break;
        };
        let box_sz = sz as usize;
        if box_sz < 8 || off + box_sz > payload.len() {
            break;
        }
        let rtype = VlcFourcc::from_bytes([
            payload[off + 4],
            payload[off + 5],
            payload[off + 6],
            payload[off + 7],
        ]);
        let body = &payload[off + 8..off + box_sz];
        let mut boff = 0usize;
        let Some(from_id) = read_uint_be_sized(body, &mut boff, id_size) else {
            off += box_sz;
            continue;
        };
        let Some(ref_count) = body.get(boff..boff + 2).and_then(read_u16_be) else {
            off += box_sz;
            continue;
        };
        boff += 2;
        let mut references = Vec::with_capacity((ref_count as usize).min(4096));
        for _ in 0..ref_count {
            let Some(to_id) = read_uint_be_sized(body, &mut boff, id_size) else {
                break;
            };
            references.push(to_id as u32);
        }
        let mut child = Mp4Box::new(rtype);
        child.i_size = box_sz as u64;
        child.data = Mp4BoxData::RefBox(Mp4RefBoxData {
            i_from_item_id: from_id as u32,
            references,
        });
        children.push(child);
        off += box_sz;
    }
    children
}

fn parse_ipma(payload: &[u8]) -> Mp4BoxData {
    if payload.len() < 8 {
        return Mp4BoxData::None;
    }
    let version = payload[0];
    let flags = ((payload[1] as u32) << 16) | ((payload[2] as u32) << 8) | (payload[3] as u32);
    let Some(entry_count) = read_u32_be(&payload[4..8]) else {
        return Mp4BoxData::None;
    };
    let mut off = 8usize;
    let mut entries = Vec::with_capacity((entry_count as usize).min(4096));
    for _ in 0..entry_count {
        let item_id = if version < 1 {
            let Some(v) = payload.get(off..off + 2).and_then(read_u16_be) else {
                break;
            };
            off += 2;
            v as u32
        } else {
            let Some(v) = payload.get(off..off + 4).and_then(read_u32_be) else {
                break;
            };
            off += 4;
            v
        };
        let Some(&assoc_count) = payload.get(off) else {
            break;
        };
        off += 1;
        let mut assocs = Vec::with_capacity(assoc_count as usize);
        for _ in 0..assoc_count {
            if (flags & 0x01) != 0 {
                let Some(v) = payload.get(off..off + 2).and_then(read_u16_be) else {
                    break;
                };
                off += 2;
                assocs.push(Mp4IpmaAssoc {
                    b_essential: (v & 0x8000) != 0,
                    i_property_index: v & 0x7fff,
                });
            } else {
                let Some(&v) = payload.get(off) else {
                    break;
                };
                off += 1;
                assocs.push(Mp4IpmaAssoc {
                    b_essential: (v & 0x80) != 0,
                    i_property_index: (v & 0x7f) as u16,
                });
            }
        }
        entries.push(Mp4IpmaEntry { i_item_id: item_id, assocs });
    }
    Mp4BoxData::Ipma(Mp4IpmaData { entries })
}

fn parse_box_list(data: &[u8], base_pos: u64) -> Vec<Mp4Box> {
    let mut boxes = Vec::new();
    let mut off = 0usize;
    while off + 8 <= data.len() {
        let Some(shortsize) = read_u32_be(&data[off..]) else {
            break;
        };
        let btype = VlcFourcc::from_bytes([
            data[off + 4],
            data[off + 5],
            data[off + 6],
            data[off + 7],
        ]);
        let (hdr_len, box_size) = if shortsize == 1 {
            let Some(ext) = data.get(off + 8..off + 16).and_then(read_u64_be) else {
                break;
            };
            (16usize, ext)
        } else if shortsize == 0 {
            (8usize, (data.len() - off) as u64)
        } else {
            (8usize, shortsize as u64)
        };
        if box_size < hdr_len as u64 {
            break;
        }
        let Ok(box_len) = usize::try_from(box_size) else {
            break;
        };
        if off + box_len > data.len() {
            break;
        }
        let payload = &data[off + hdr_len..off + box_len];
        let abs_pos = base_pos + off as u64;
        let mut bx = Mp4Box {
            i_pos: abs_pos,
            i_type: btype,
            i_shortsize: shortsize,
            i_size: box_size,
            data: Mp4BoxData::None,
            children: Vec::new(),
        };

        if btype == ATOM_META {
            if payload.len() >= 4 {
                bx.data = Mp4BoxData::Container;
                bx.children = parse_box_list(&payload[4..], abs_pos + hdr_len as u64 + 4);
            }
        } else if btype == ATOM_IPRP || btype == ATOM_IPCO {
            bx.data = Mp4BoxData::Container;
            bx.children = parse_box_list(payload, abs_pos + hdr_len as u64);
        } else if btype == ATOM_IINF {
            if payload.len() >= 6 {
                let version = payload[0];
                let child_off = if version == 0 { 6 } else { 8 };
                if payload.len() >= child_off {
                    bx.data = Mp4BoxData::Container;
                    bx.children = parse_box_list(
                        &payload[child_off..],
                        abs_pos + hdr_len as u64 + child_off as u64,
                    );
                }
            }
        } else if btype == ATOM_IREF {
            if payload.len() >= 4 {
                bx.data = Mp4BoxData::Container;
                bx.children = parse_iref_children(&payload[4..], payload[0]);
            }
        } else if btype == ATOM_INFE {
            bx.data = parse_infe(payload);
        } else if btype == ATOM_ILOC {
            bx.data = parse_iloc(payload);
        } else if btype == ATOM_PITM {
            if payload.len() >= 6 {
                let version = payload[0];
                let item_id = if version == 0 {
                    read_u16_be(&payload[4..6]).unwrap_or(0) as u32
                } else if payload.len() >= 8 {
                    read_u32_be(&payload[4..8]).unwrap_or(0)
                } else {
                    0
                };
                bx.data = Mp4BoxData::Pitm(Mp4PitmData { i_item_id: item_id });
            }
        } else if btype == ATOM_IPMA {
            bx.data = parse_ipma(payload);
        } else if btype == ATOM_ISPE {
            if payload.len() >= 12 {
                bx.data = Mp4BoxData::Ispe(Mp4IspeData {
                    i_width: read_u32_be(&payload[4..8]).unwrap_or(0),
                    i_height: read_u32_be(&payload[8..12]).unwrap_or(0),
                });
            }
        } else if btype == ATOM_PASP {
            if payload.len() >= 8 {
                bx.data = Mp4BoxData::Pasp(Mp4PaspData {
                    i_horizontal_spacing: read_u32_be(&payload[0..4]).unwrap_or(0),
                    i_vertical_spacing: read_u32_be(&payload[4..8]).unwrap_or(0),
                });
            }
        } else if btype == ATOM_IROT {
            if !payload.is_empty() {
                bx.data = Mp4BoxData::Irot(Mp4IrotData {
                    i_ccw_degrees: ((payload[0] & 0x03) as u16) * 90,
                });
            }
        } else if btype == ATOM_COLR {
            if payload.len() >= 10 {
                let ctype = read_u32_be(&payload[0..4]).unwrap_or(0);
                let p_idx = read_u16_be(&payload[4..6]).unwrap_or(0);
                let t_idx = read_u16_be(&payload[6..8]).unwrap_or(0);
                let m_idx = read_u16_be(&payload[8..10]).unwrap_or(0);
                let full_range = payload.get(10).map(|b| (b & 0x80) != 0).unwrap_or(false);
                bx.data = Mp4BoxData::Colr(Mp4ColrData {
                    i_type: ctype,
                    nclc: Mp4ColrNclc {
                        i_primary_idx: p_idx,
                        i_transfer_function_idx: t_idx,
                        i_matrix_idx: m_idx,
                        i_full_range: full_range,
                    },
                });
            }
        } else if btype == ATOM_CLLI {
            if payload.len() >= 4 {
                bx.data = Mp4BoxData::CoLL(Mp4CoLLData {
                    i_max_cll: read_u16_be(&payload[0..2]).unwrap_or(0),
                    i_max_fall: read_u16_be(&payload[2..4]).unwrap_or(0),
                });
            }
        } else if btype == ATOM_MDCV {
            if payload.len() >= 24 {
                let mut primaries = [0u16; 6];
                for (i, p) in primaries.iter_mut().enumerate() {
                    *p = read_u16_be(&payload[i * 2..i * 2 + 2]).unwrap_or(0);
                }
                let white_point = [
                    read_u16_be(&payload[12..14]).unwrap_or(0),
                    read_u16_be(&payload[14..16]).unwrap_or(0),
                ];
                bx.data = Mp4BoxData::SmDm(Mp4SmDmData {
                    primaries,
                    white_point,
                    i_luminance_max: read_u32_be(&payload[16..20]).unwrap_or(0),
                    i_luminance_min: read_u32_be(&payload[20..24]).unwrap_or(0),
                });
            }
        } else if btype == ATOM_AV1C {
            if payload.len() >= 4 {
                bx.data = Mp4BoxData::Av1C(Mp4Av1CData {
                    i_profile: (payload[1] >> 5) & 0x07,
                    i_level: payload[1] & 0x1f,
                    i_presentation_delay: payload[2] & 0x0f,
                    av1c: payload.to_vec(),
                });
            }
        } else if btype == ATOM_HVCC || btype == ATOM_AVCC || btype == ATOM_JPEC {
            bx.data = Mp4BoxData::Binary(payload.to_vec());
        } else if btype == ATOM_IDAT {
            bx.data = Mp4BoxData::Binary(payload.to_vec());
        }

        boxes.push(bx);
        off += box_len;
    }
    boxes
}

/// Parses a complete HEIF ISO-BMFF byte stream into an `ATOM_ROOT` `Mp4Box` tree.
pub fn parse_heif_root(stream: &mut dyn HeifStream) -> VlcResult<Mp4Box> {
    let total_size = stream.size()?;
    let len = usize::try_from(total_size).map_err(|_| VlcError::NoMem)?;
    let data = stream.read_at(0, len)?;
    let children = parse_box_list(&data, 0);
    Ok(Mp4Box {
        i_pos: 0,
        i_type: ATOM_ROOT,
        i_shortsize: 8,
        i_size: total_size,
        data: Mp4BoxData::Container,
        children,
    })
}

// ---------------------------------------------------------------------------
// HEIF Demuxer State Machine (`struct heif_private_t`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct HeifDemuxer {
    pub p_root: Mp4Box,
    pub id: Option<u64>,
    pub i_pcr: VlcTick,
    pub i_end_display_time: VlcTick,
    pub i_image_duration: VlcTick,
    pub b_seekpoint_changed: bool,
    pub i_seekpoint: u32,
    pub p_title: HeifInputTitle,
    /// Index of the active `infe` box inside `meta/iinf`.
    pub current_infe_idx: Option<usize>,
    pub current_fmt: EsFormat,
    pub current_shared_header: Option<Vec<u8>>,
}

impl HeifDemuxer {
    /// Port of `OpenHEIF`: probes `ftyp` header, parses box tree, and builds seekpoints.
    pub fn open(stream: &mut dyn HeifStream, image_duration_sec: Option<f64>) -> VlcResult<Self> {
        let header = stream.peek(0, 12)?;
        if !probe_heif_header(&header) {
            return Err(VlcError::Generic("not a supported still HEIF stream".into()));
        }
        let root = parse_heif_root(stream)?;
        Self::open_with_root(root, image_duration_sec)
    }

    /// Opens a `HeifDemuxer` from an already-parsed `Mp4Box` root tree.
    pub fn open_with_root(p_root: Mp4Box, image_duration_sec: Option<f64>) -> VlcResult<Self> {
        let dur_sec = image_duration_sec.unwrap_or(HEIF_DEFAULT_DURATION);
        let mut i_image_duration = if dur_sec > 0.0 {
            (dur_sec * CLOCK_FREQ as f64) as VlcTick
        } else {
            0
        };
        if i_image_duration <= 0 {
            i_image_duration = vlc_tick_from_sec(HEIF_DEFAULT_DURATION as i64);
        }

        let mut p_title = HeifInputTitle::default();
        let mut cur_idx = None;
        while let Some(idx) = next_atom_idx(&p_root, ATOM_INFE, "meta/iinf/infe", cur_idx) {
            cur_idx = Some(idx);
            let Some(p_iinf) = mp4_box_get(&p_root, "meta/iinf") else {
                break;
            };
            let p_infe = &p_iinf.children[idx];
            let flags = match &p_infe.data {
                Mp4BoxData::Infe(d) => d.i_flags,
                _ => continue,
            };
            if (flags & 0x01) != 0x00 || !match_pure_image(p_infe, &p_root) {
                continue;
            }
            let item_name = match &p_infe.data {
                Mp4BoxData::Infe(d) => d.psz_item_name.clone(),
                _ => None,
            };
            let time_offset = (p_title.seekpoints.len() as i64) * i_image_duration;
            p_title.seekpoints.push(HeifSeekpoint {
                i_time_offset: time_offset,
                psz_name: item_name,
            });
        }

        Ok(Self {
            p_root,
            id: None,
            i_pcr: VLC_TICK_INVALID,
            i_end_display_time: 0,
            i_image_duration,
            b_seekpoint_changed: false,
            i_seekpoint: 0,
            p_title,
            current_infe_idx: None,
            current_fmt: EsFormat::init(EsCategory::Unknown, VlcFourcc(0)),
            current_shared_header: None,
        })
    }

    /// Port of `CloseHEIF`.
    pub fn close(mut self, es_out: &mut dyn HeifEsOut) {
        if let Some(id) = self.id.take() {
            es_out.del_es(id);
        }
        self.current_fmt.clean();
    }

    /// Port of `SeekToPrevImageEnd`.
    pub fn seek_to_prev_image_end(&mut self, i_picture: usize) {
        let mut i = 0usize;
        let mut p_infe_idx: Option<usize> = None;
        let mut cur_scan: Option<usize> = None;

        while i < i_picture {
            let Some(next_idx) = next_atom_idx(&self.p_root, ATOM_INFE, "meta/iinf/infe", cur_scan)
            else {
                p_infe_idx = None;
                break;
            };
            cur_scan = Some(next_idx);
            p_infe_idx = Some(next_idx);

            let Some(p_iinf) = mp4_box_get(&self.p_root, "meta/iinf") else {
                p_infe_idx = None;
                break;
            };
            let p_infe = &p_iinf.children[next_idx];
            let flags = match &p_infe.data {
                Mp4BoxData::Infe(d) => d.i_flags,
                _ => continue,
            };
            if (flags & 0x01) != 0x00 || !match_pure_image(p_infe, &self.p_root) {
                continue;
            }
            i += 1;
        }

        self.current_infe_idx = p_infe_idx;
        self.i_end_display_time = 0;
        self.i_pcr = (i as i64) * self.i_image_duration;
    }

    /// Port of `ControlHEIF`.
    pub fn control(&mut self, query: DemuxControl<'_>) -> VlcResult<()> {
        match query {
            DemuxControl::CanSeek(out) => {
                *out = true;
                Ok(())
            }
            DemuxControl::GetTitleInfo {
                title,
                title_offset,
                seekpoint_offset,
            } => {
                *title = Some(self.p_title.clone());
                *title_offset = 0;
                *seekpoint_offset = 0;
                Ok(())
            }
            DemuxControl::SetTitle(i_title) => {
                if i_title != 0 {
                    return Err(VlcError::Generic("invalid title index".into()));
                }
                Ok(())
            }
            DemuxControl::GetSeekpoint(out) => {
                *out = self.i_seekpoint;
                Ok(())
            }
            DemuxControl::SetSeekpoint(i_seekpoint) => {
                self.seek_to_prev_image_end(i_seekpoint);
                Ok(())
            }
            DemuxControl::TestAndClearFlags(flags) => {
                if (*flags & INPUT_UPDATE_SEEKPOINT) != 0 && self.b_seekpoint_changed {
                    *flags = INPUT_UPDATE_SEEKPOINT;
                    self.b_seekpoint_changed = false;
                } else {
                    *flags = 0;
                }
                Ok(())
            }
            DemuxControl::GetLength(out) => {
                *out = (self.p_title.seekpoints.len() as i64) * self.i_image_duration;
                Ok(())
            }
            DemuxControl::GetTime(out) => {
                *out = self.i_pcr;
                Ok(())
            }
            DemuxControl::SetTime(t) => {
                let pic = if self.i_image_duration > 0 && t > 0 {
                    (t / self.i_image_duration) as usize
                } else {
                    0
                };
                self.seek_to_prev_image_end(pic);
                Ok(())
            }
            DemuxControl::GetPosition(out) => {
                if self.p_title.seekpoints.is_empty() {
                    return Err(VlcError::Generic("no seekpoints".into()));
                }
                let total = (self.p_title.seekpoints.len() as f64) * (self.i_image_duration as f64);
                *out = if total > 0.0 {
                    (self.i_pcr as f64) / total
                } else {
                    0.0
                };
                Ok(())
            }
            DemuxControl::SetPosition(pos) => {
                let idx = if pos > 0.0 {
                    (pos * (self.p_title.seekpoints.len() as f64)) as usize
                } else {
                    0
                };
                self.seek_to_prev_image_end(idx);
                Ok(())
            }
            DemuxControl::CanPause(out) => {
                *out = true;
                Ok(())
            }
            DemuxControl::SetPauseState(_) => Ok(()),
            DemuxControl::CanControlPace(out) => {
                *out = true;
                Ok(())
            }
            DemuxControl::GetPtsDelay(out) => {
                *out = 0;
                Ok(())
            }
        }
    }

    /// Port of `ReadItemExtents`.
    pub fn read_item_extents(
        &self,
        stream: &mut dyn HeifStream,
        i_item_id: u32,
        shared_header: Option<&[u8]>,
        depth: usize,
    ) -> Option<Vec<u8>> {
        let p_iloc = mp4_box_get(&self.p_root, "meta/iloc")?;
        let Mp4BoxData::Iloc(iloc) = &p_iloc.data else {
            return None;
        };

        let item = iloc.items.iter().find(|it| it.i_item_id == i_item_id)?;
        let mut out = Vec::new();
        let mut allocated = false;

        if let Some(hdr) = shared_header {
            out.extend_from_slice(hdr);
            allocated = true;
        }

        for ext in &item.extents {
            let mut i_offset = item.i_base_offset.saturating_add(ext.i_extent_offset);
            let mut i_length = ext.i_extent_length;

            if item.i_construction_method < 2 {
                if item.i_construction_method == 1 {
                    let Some(idat) = mp4_box_get(&self.p_root, "meta/idat") else {
                        break;
                    };
                    let hdr_sz = mp4_box_headersize(idat) as u64;
                    i_offset = i_offset.saturating_add(idat.i_pos).saturating_add(hdr_sz);
                    if i_length == 0 {
                        i_length = idat.i_size.saturating_sub(hdr_sz);
                    }
                } else if i_length == 0 {
                    if let Ok(stream_sz) = stream.size() {
                        if stream_sz > i_offset {
                            i_length = stream_sz - i_offset;
                        } else {
                            i_length = 0;
                        }
                    } else {
                        i_length = 0;
                    }
                }

                let Ok(read_len) = usize::try_from(i_length) else {
                    break;
                };
                match stream.read_at(i_offset, read_len) {
                    Ok(chunk) if !chunk.is_empty() || read_len == 0 => {
                        out.extend_from_slice(&chunk);
                        allocated = true;
                    }
                    _ => break,
                }
            } else if item.i_construction_method == 2 && depth <= MAX_ILOC_INDIRECTION {
                let mut i_extent_index = if ext.i_extent_index == 0 {
                    1
                } else {
                    ext.i_extent_index
                };
                let Some(p_iref) = mp4_box_get(&self.p_root, "meta/iref") else {
                    break;
                };
                for p_refbox in &p_iref.children {
                    if p_refbox.i_type != ATOM_ILOC {
                        continue;
                    }
                    let Mp4BoxData::RefBox(rb) = &p_refbox.data else {
                        continue;
                    };
                    if rb.i_from_item_id == i_item_id {
                        continue;
                    }
                    for &to_id in &rb.references {
                        i_extent_index -= 1;
                        if i_extent_index > 0 {
                            continue;
                        }
                        if to_id != i_item_id {
                            if let Some(sub) = self.read_item_extents(stream, to_id, None, depth + 1)
                            {
                                out.extend_from_slice(&sub);
                                allocated = true;
                            }
                        }
                        break;
                    }
                    break;
                }
            }
        }

        if allocated {
            Some(out)
        } else {
            None
        }
    }

    /// Port of `SetPictureProperties`. Returns optional shared header bytes (e.g. `jpeC`).
    pub fn set_picture_properties(
        &self,
        i_item_id: u32,
        fmt: &mut EsFormat,
    ) -> VlcResult<Option<Vec<u8>>> {
        let p_ipma = mp4_box_get(&self.p_root, "meta/iprp/ipma")
            .ok_or_else(|| VlcError::Generic("missing meta/iprp/ipma".into()))?;
        let Mp4BoxData::Ipma(ipma) = &p_ipma.data else {
            return Err(VlcError::Generic("invalid ipma box".into()));
        };
        let p_ipco = mp4_box_get(&self.p_root, "meta/iprp/ipco");

        let mut shared_header: Option<Vec<u8>> = None;

        for entry in &ipma.entries {
            if entry.i_item_id != i_item_id {
                continue;
            }
            for assoc in &entry.assocs {
                if assoc.i_property_index == 0 {
                    continue;
                }
                let Some(ipco) = p_ipco else {
                    continue;
                };
                let Some(p_prop) = ipco.children.get((assoc.i_property_index - 1) as usize) else {
                    continue;
                };

                match p_prop.i_type {
                    t if t == ATOM_HVCC || t == ATOM_AVCC => {
                        if fmt.extra.is_empty() {
                            if let Mp4BoxData::Binary(blob) = &p_prop.data {
                                if (fmt.i_codec == VLC_CODEC_HEVC && t == ATOM_HVCC)
                                    || (fmt.i_codec == VLC_CODEC_H264 && t == ATOM_AVCC)
                                {
                                    fmt.extra = blob.clone();
                                }
                            }
                        }
                    }
                    t if t == ATOM_AV1C => {
                        if fmt.i_codec == VLC_CODEC_AV1 && fmt.extra.is_empty() {
                            if let Mp4BoxData::Av1C(av1c) = &p_prop.data {
                                if av1c.av1c.len() >= 4 {
                                    fmt.extra = av1c.av1c.clone();
                                }
                            }
                        }
                    }
                    t if t == ATOM_JPEC => {
                        if fmt.i_codec == VLC_CODEC_JPEG {
                            if let Mp4BoxData::Binary(blob) = &p_prop.data {
                                shared_header = Some(blob.clone());
                            }
                        }
                    }
                    t if t == ATOM_ISPE => {
                        if let Mp4BoxData::Ispe(ispe) = &p_prop.data {
                            if ispe.i_width <= fmt.video.i_width
                                && ispe.i_height <= fmt.video.i_height
                            {
                                fmt.video.i_visible_width = ispe.i_width;
                                fmt.video.i_visible_height = ispe.i_height;
                            }
                        }
                    }
                    t if t == ATOM_CLAP => {
                        if let Mp4BoxData::Clap(clap) = &p_prop.data {
                            let w_end = clap.i_width.saturating_add(clap.i_x_offset);
                            let h_end = clap.i_height.saturating_add(clap.i_y_offset);
                            if w_end <= fmt.video.i_width && h_end <= fmt.video.i_height {
                                fmt.video.i_visible_width = clap.i_width;
                                fmt.video.i_visible_height = clap.i_height;
                                fmt.video.i_x_offset = clap.i_x_offset;
                                fmt.video.i_y_offset = clap.i_y_offset;
                            }
                        }
                    }
                    t if t == ATOM_PASP => {
                        if let Mp4BoxData::Pasp(pasp) = &p_prop.data {
                            if pasp.i_horizontal_spacing != 0 && pasp.i_vertical_spacing != 0 {
                                fmt.video.i_sar_num = pasp.i_horizontal_spacing;
                                fmt.video.i_sar_den = pasp.i_vertical_spacing;
                            }
                        }
                    }
                    t if t == ATOM_IROT => {
                        if let Mp4BoxData::Irot(irot) = &p_prop.data {
                            fmt.video.orientation = match irot.i_ccw_degrees % 360 {
                                90 => VideoOrientation::Rotated270,
                                180 => VideoOrientation::Rotated180,
                                270 => VideoOrientation::Rotated90,
                                _ => VideoOrientation::Normal,
                            };
                        }
                    }
                    t if t == ATOM_COLR => {
                        if let Mp4BoxData::Colr(colr) = &p_prop.data {
                            fmt.video.primaries =
                                iso_23001_8_cp_to_vlc_primaries(colr.nclc.i_primary_idx as u8);
                            fmt.video.transfer = iso_23001_8_tc_to_vlc_xfer(
                                colr.nclc.i_transfer_function_idx as u8,
                            );
                            fmt.video.space =
                                iso_23001_8_mc_to_vlc_coeffs(colr.nclc.i_matrix_idx as u8);
                            fmt.video.color_range = if colr.nclc.i_full_range {
                                VideoColorRange::Full
                            } else {
                                VideoColorRange::Limited
                            };
                        }
                    }
                    t if t == ATOM_CLLI => {
                        if let Mp4BoxData::CoLL(coll) = &p_prop.data {
                            fmt.video.lighting.max_cll = coll.i_max_cll;
                            fmt.video.lighting.max_fall = coll.i_max_fall;
                        }
                    }
                    t if t == ATOM_MDCV => {
                        if let Mp4BoxData::SmDm(smdm) = &p_prop.data {
                            fmt.video.mastering.primaries = smdm.primaries;
                            fmt.video.mastering.white_point = smdm.white_point;
                            fmt.video.mastering.max_luminance = smdm.i_luminance_max;
                            fmt.video.mastering.min_luminance = smdm.i_luminance_min;
                        }
                    }
                    _ => {}
                }
            }
        }

        fmt.video.i_frame_rate = 1000;
        fmt.video.i_frame_rate_base = (self.i_image_duration / 1000) as u32;

        Ok(shared_header)
    }

    /// Port of `SetupPicture`. Returns optional shared header bytes (e.g. `jpeC`).
    pub fn setup_picture(
        &self,
        p_infe: &Mp4Box,
        fmt: &mut EsFormat,
    ) -> VlcResult<Option<Vec<u8>>> {
        fmt.i_codec = VlcFourcc(0);

        let Mp4BoxData::Infe(infe) = &p_infe.data else {
            return Err(VlcError::Generic("invalid infe box".into()));
        };

        if infe.item_type == ATOM_HVC1 {
            *fmt = EsFormat::init(EsCategory::Video, VLC_CODEC_HEVC);
        } else if infe.item_type == ATOM_AVC1 {
            *fmt = EsFormat::init(EsCategory::Video, VLC_CODEC_H264);
        } else if infe.item_type == ATOM_AV01 {
            *fmt = EsFormat::init(EsCategory::Video, VLC_CODEC_AV1);
        } else if infe.item_type == ATOM_JPEG {
            *fmt = EsFormat::init(EsCategory::Video, VLC_CODEC_JPEG);
        } else if let Some(mime) = &infe.psz_content_type {
            if mime.eq_ignore_ascii_case("image/jpeg") {
                *fmt = EsFormat::init(EsCategory::Video, VLC_CODEC_JPEG);
            } else if mime.eq_ignore_ascii_case("image/avif") {
                *fmt = EsFormat::init(EsCategory::Video, VLC_CODEC_AV1);
            }
        }

        if fmt.i_codec == VlcFourcc(0) {
            return Err(VlcError::Unsupported("unsupported HEIF item codec".into()));
        }

        self.set_picture_properties(infe.i_item_id, fmt)
    }

    /// Port of `ReadDerivationData_Grid`.
    pub fn read_derivation_data_grid(data: &[u8]) -> VlcResult<HeifDerivationData> {
        if data.len() < 8 || data[0] != 0x00 {
            return Err(VlcError::Generic("invalid grid derivation header".into()));
        }
        let field_length = ((data[1] & 0x01) + 1) << 1;
        let rows_minus_one = data[2];
        let columns_minus_one = data[3];
        let (output_width, output_height) = if field_length == 2 {
            (
                read_u16_be(&data[4..6]).unwrap_or(0) as u32,
                read_u16_be(&data[6..8]).unwrap_or(0) as u32,
            )
        } else {
            if data.len() < 12 {
                return Err(VlcError::Generic("truncated 32-bit grid derivation data".into()));
            }
            (
                read_u32_be(&data[4..8]).unwrap_or(0),
                read_u32_be(&data[8..12]).unwrap_or(0),
            )
        };
        Ok(HeifDerivationData::ImageGrid {
            rows_minus_one,
            columns_minus_one,
            output_width,
            output_height,
        })
    }

    /// Port of `ReadDerivationData`.
    pub fn read_derivation_data(
        &self,
        stream: &mut dyn HeifStream,
        deriv_type: VlcFourcc,
        i_item_id: u32,
    ) -> VlcResult<HeifDerivationData> {
        let data = self
            .read_item_extents(stream, i_item_id, None, 0)
            .ok_or_else(|| VlcError::Generic("missing derivation data extents".into()))?;
        if deriv_type == ATOM_GRID {
            Self::read_derivation_data_grid(&data)
        } else {
            Err(VlcError::Unsupported("unsupported derivation item type".into()))
        }
    }

    /// Port of `LoadGridImage`.
    #[allow(clippy::too_many_arguments)]
    pub fn load_grid_image(
        &self,
        stream: &mut dyn HeifStream,
        decoder: &mut dyn HeifImageDecoder,
        i_pic_item_id: u32,
        buffer: &mut [u8],
        tile: usize,
        gridcols: usize,
        imagewidth: usize,
        imageheight: usize,
    ) -> VlcResult<()> {
        if gridcols == 0 {
            return Err(VlcError::InvalidArg("gridcols must be > 0".into()));
        }
        let infe_idx = get_atom_idx(&self.p_root, None, ATOM_INFE, "meta/iinf/infe", |b| {
            match_infe_id(b, i_pic_item_id)
        })
        .ok_or_else(|| VlcError::NotFound("tile infe not found".into()))?;

        let p_iinf = mp4_box_get(&self.p_root, "meta/iinf")
            .ok_or_else(|| VlcError::NotFound("meta/iinf".into()))?;
        let p_infe = &p_iinf.children[infe_idx];

        let mut fmt = EsFormat::init(EsCategory::Unknown, VlcFourcc(0));
        let shared_header = self.setup_picture(p_infe, &mut fmt)?;
        let sample = self
            .read_item_extents(stream, i_pic_item_id, shared_header.as_deref(), 0)
            .ok_or_else(|| VlcError::Generic("missing tile extents".into()))?;

        fmt.video.i_chroma = fmt.i_codec;
        let pic = decoder
            .decode_rgba(&sample, &fmt)
            .ok_or_else(|| VlcError::Generic("failed to decode tile".into()))?;

        let tilewidth = pic.visible_width as usize;
        let tileheight = pic.visible_height as usize;
        let offsetpxw = (tile % gridcols) * tilewidth;
        let offsetpxh = (tile / gridcols) * tileheight;

        let offset_len = offsetpxh
            .checked_mul(imagewidth)
            .and_then(|v| v.checked_mul(4))
            .ok_or_else(|| VlcError::InvalidArg("grid offset overflow".into()))?;
        if buffer.len() < offset_len {
            return Err(VlcError::InvalidArg("grid buffer smaller than offset".into()));
        }

        if offsetpxw <= imagewidth {
            let src_start = (pic.y_offset as usize)
                .saturating_mul(pic.pitch)
                .saturating_add((pic.x_offset as usize).saturating_mul(4));
            let mut tocopylines = pic.visible_lines as usize;
            if offsetpxh <= imageheight && offsetpxh + tocopylines >= imageheight {
                tocopylines = imageheight - offsetpxh;
            }
            let row_stride = imagewidth * 4;
            let mut dst_off = offset_len;
            let mut src_off = src_start;
            for _ in 0..tocopylines {
                let mut tocopypx = tilewidth;
                if offsetpxw + tilewidth > imagewidth {
                    tocopypx = imagewidth - offsetpxw;
                }
                let copy_bytes = tocopypx * 4;
                let dst_x = dst_off + offsetpxw * 4;
                if dst_x + copy_bytes > buffer.len() || src_off + copy_bytes > pic.pixels.len() {
                    break;
                }
                buffer[dst_x..dst_x + copy_bytes]
                    .copy_from_slice(&pic.pixels[src_off..src_off + copy_bytes]);
                dst_off += row_stride;
                src_off += pic.pitch;
            }
        }

        Ok(())
    }

    /// Port of `DerivedImageAssembleGrid`.
    pub fn derived_image_assemble_grid(
        &self,
        stream: &mut dyn HeifStream,
        decoder: &mut dyn HeifImageDecoder,
        i_grid_item_id: u32,
        fmt: &mut EsFormat,
    ) -> VlcResult<VlcFrame> {
        let p_iref = mp4_box_get(&self.p_root, "meta/iref")
            .ok_or_else(|| VlcError::Generic("missing meta/iref".into()))?;
        let refbox = p_iref
            .children
            .iter()
            .find_map(|b| {
                if b.i_type == ATOM_DIMG {
                    if let Mp4BoxData::RefBox(rb) = &b.data {
                        if rb.i_from_item_id == i_grid_item_id {
                            return Some(rb);
                        }
                    }
                }
                None
            })
            .ok_or_else(|| VlcError::Generic("missing dimg reference box".into()))?;

        let current_item_type = self
            .current_infe()
            .and_then(|b| match &b.data {
                Mp4BoxData::Infe(d) => Some(d.item_type),
                _ => None,
            })
            .unwrap_or(ATOM_GRID);

        let HeifDerivationData::ImageGrid {
            rows_minus_one,
            columns_minus_one,
            output_width,
            output_height,
        } = self.read_derivation_data(stream, current_item_type, i_grid_item_id)?;

        let alloc_size = (output_width as usize)
            .checked_mul(output_height as usize)
            .and_then(|v| v.checked_mul(4))
            .ok_or(VlcError::NoMem)?;

        let mut buffer = vec![0u8; alloc_size];

        *fmt = EsFormat::init(EsCategory::Video, VLC_CODEC_RGBA);
        fmt.video.i_width = output_width;
        fmt.video.i_visible_width = output_width;
        fmt.video.i_height = output_height;
        fmt.video.i_visible_height = output_height;

        let cols = columns_minus_one as usize + 1;
        let rows = rows_minus_one as usize + 1;
        let total_tiles = rows * cols;

        for (i, &to_item_id) in refbox.references.iter().take(total_tiles).enumerate() {
            let _ = self.load_grid_image(
                stream,
                decoder,
                to_item_id,
                &mut buffer,
                i,
                cols,
                output_width as usize,
                output_height as usize,
            );
        }

        let _ = self.set_picture_properties(i_grid_item_id, fmt);

        Ok(VlcFrame::new(buffer))
    }

    fn current_infe(&self) -> Option<&Mp4Box> {
        let idx = self.current_infe_idx?;
        let p_iinf = mp4_box_get(&self.p_root, "meta/iinf")?;
        p_iinf.children.get(idx)
    }

    /// Port of `DemuxHEIF`.
    pub fn demux(
        &mut self,
        stream: &mut dyn HeifStream,
        es_out: &mut dyn HeifEsOut,
        mut decoder: Option<&mut dyn HeifImageDecoder>,
        now: VlcTick,
    ) -> DemuxStatus {
        if self.i_end_display_time > 0 {
            let b_empty = if es_out.drain().is_ok() {
                es_out.is_empty()
            } else {
                true
            };
            if !b_empty || now <= self.i_end_display_time {
                return DemuxStatus::Success;
            }
            self.i_end_display_time = 0;
        }

        self.current_shared_header = None;

        if self.current_infe_idx.is_none() {
            let Some(p_pitm) = mp4_box_get(&self.p_root, "meta/pitm") else {
                return DemuxStatus::Eof;
            };
            let Mp4BoxData::Pitm(pitm) = &p_pitm.data else {
                return DemuxStatus::Eof;
            };
            let pitm_id = pitm.i_item_id;
            self.current_infe_idx =
                get_atom_idx(&self.p_root, None, ATOM_INFE, "meta/iinf/infe", |b| {
                    match_infe_id(b, pitm_id)
                });
        } else {
            self.current_infe_idx = get_atom_idx(
                &self.p_root,
                self.current_infe_idx,
                ATOM_INFE,
                "meta/iinf/infe",
                |b| match_pure_image(b, &self.p_root),
            );
        }

        let Some(infe_box) = self.current_infe().cloned() else {
            return DemuxStatus::Eof;
        };
        let Mp4BoxData::Infe(infe) = &infe_box.data else {
            return DemuxStatus::Eof;
        };
        let i_current_item_id = infe.i_item_id;

        if mp4_box_get(&self.p_root, "meta/iprp/ipco").is_none() {
            return DemuxStatus::Eof;
        }

        let mut fmt = EsFormat::init(EsCategory::Unknown, VlcFourcc(0));
        let mut frame = if infe.item_type == ATOM_GRID {
            let Some(dec) = decoder.as_deref_mut() else {
                return DemuxStatus::Success;
            };
            match self.derived_image_assemble_grid(stream, dec, i_current_item_id, &mut fmt) {
                Ok(f) => f,
                Err(_) => return DemuxStatus::Success,
            }
        } else {
            let Ok(shared_hdr) = self.setup_picture(&infe_box, &mut fmt) else {
                return DemuxStatus::Success;
            };
            self.current_shared_header = shared_hdr;
            let Some(bytes) = self.read_item_extents(
                stream,
                i_current_item_id,
                self.current_shared_header.as_deref(),
                0,
            ) else {
                return DemuxStatus::Success;
            };
            VlcFrame::new(bytes)
        };

        self.current_fmt = fmt;
        if let Some(old_id) = self.id.take() {
            es_out.del_es(old_id);
        }
        self.id = es_out.add_es(&self.current_fmt);

        let Some(es_id) = self.id else {
            self.current_infe_idx = None;
            return DemuxStatus::Success;
        };

        if self.i_pcr == VLC_TICK_INVALID {
            self.i_pcr = VLC_TICK_0;
            es_out.set_pcr(self.i_pcr);
        }

        frame.dts = self.i_pcr;
        frame.pts = self.i_pcr;
        frame.length = self.i_image_duration;
        frame.flags |= BLOCK_FLAG_END_OF_SEQUENCE;

        self.i_end_display_time = now + frame.length;
        self.b_seekpoint_changed = true;
        self.i_pcr = frame.dts + frame.length;

        let _ = es_out.send(es_id, frame);
        es_out.set_pcr(self.i_pcr);

        DemuxStatus::Success
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestGridDecoder;
    impl HeifImageDecoder for TestGridDecoder {
        fn decode_rgba(&mut self, encoded: &[u8], _fmt: &EsFormat) -> Option<DecodedPicture> {
            let fill = *encoded.first().unwrap_or(&0xAA);
            Some(DecodedPicture {
                visible_width: 2,
                visible_height: 2,
                x_offset: 0,
                y_offset: 0,
                pitch: 8,
                visible_lines: 2,
                pixels: vec![fill; 16],
            })
        }
    }

    fn push_box(out: &mut Vec<u8>, btype: [u8; 4], body: &[u8]) {
        let len = (8 + body.len()) as u32;
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(&btype);
        out.extend_from_slice(body);
    }

    fn push_fullbox(out: &mut Vec<u8>, btype: [u8; 4], version: u8, flags: u32, body: &[u8]) {
        let mut fb = Vec::with_capacity(4 + body.len());
        fb.push(version);
        fb.push(((flags >> 16) & 0xff) as u8);
        fb.push(((flags >> 8) & 0xff) as u8);
        fb.push((flags & 0xff) as u8);
        fb.extend_from_slice(body);
        push_box(out, btype, &fb);
    }

    fn build_minimal_heif_bytes() -> Vec<u8> {
        let mut file = Vec::new();
        push_box(&mut file, *b"ftyp", b"heic\0\0\0\0heic");

        // Primary item payload placed inside idat
        let item_payload = b"\x00\x00\x00\x01HEVC";

        // Build meta children
        let mut meta_children = Vec::new();
        push_fullbox(&mut meta_children, *b"pitm", 0, 0, &1u16.to_be_bytes());

        // iinf with 1 infe (id=1, type=hvc1, name="img0")
        let mut infe_body = Vec::new();
        infe_body.extend_from_slice(&1u16.to_be_bytes()); // item_id
        infe_body.extend_from_slice(&0u16.to_be_bytes()); // protection_index
        infe_body.extend_from_slice(b"hvc1");
        infe_body.extend_from_slice(b"img0\0");
        let mut infe_box = Vec::new();
        push_fullbox(&mut infe_box, *b"infe", 2, 0, &infe_body);
        let mut iinf_body = Vec::new();
        iinf_body.extend_from_slice(&1u16.to_be_bytes());
        iinf_body.extend_from_slice(&infe_box);
        push_fullbox(&mut meta_children, *b"iinf", 0, 0, &iinf_body);

        // iloc v1: item 1, construction_method=1 (idat), offset=0, length=item_payload.len()
        let mut iloc_body = Vec::new();
        iloc_body.push(0x44); // offset_size=4, length_size=4
        iloc_body.push(0x00); // base_offset_size=0, index_size=0
        iloc_body.extend_from_slice(&1u16.to_be_bytes()); // item_count
        iloc_body.extend_from_slice(&1u16.to_be_bytes()); // item_id
        iloc_body.extend_from_slice(&1u16.to_be_bytes()); // construction_method = 1 (idat)
        iloc_body.extend_from_slice(&0u16.to_be_bytes()); // data_reference_index
        iloc_body.extend_from_slice(&1u16.to_be_bytes()); // extent_count
        iloc_body.extend_from_slice(&0u32.to_be_bytes()); // extent_offset
        iloc_body.extend_from_slice(&(item_payload.len() as u32).to_be_bytes()); // extent_length
        push_fullbox(&mut meta_children, *b"iloc", 1, 0, &iloc_body);

        // iprp -> ipco (hvcC, irot, colr) + ipma
        let mut ipco_children = Vec::new();
        push_box(&mut ipco_children, *b"hvcC", b"\x01\x02\x03\x04");
        push_box(&mut ipco_children, *b"irot", &[1]); // 90 deg CCW -> Rotated270
        let mut colr_body = Vec::new();
        colr_body.extend_from_slice(b"nclx");
        colr_body.extend_from_slice(&9u16.to_be_bytes()); // BT.2020 primaries
        colr_body.extend_from_slice(&16u16.to_be_bytes()); // SMPTE ST 2084 transfer
        colr_body.extend_from_slice(&9u16.to_be_bytes()); // BT.2020 NCL space
        colr_body.push(0x80); // full range
        push_box(&mut ipco_children, *b"colr", &colr_body);

        let mut iprp_children = Vec::new();
        push_box(&mut iprp_children, *b"ipco", &ipco_children);

        let mut ipma_body = Vec::new();
        ipma_body.extend_from_slice(&1u32.to_be_bytes()); // entry_count
        ipma_body.extend_from_slice(&1u16.to_be_bytes()); // item_id
        ipma_body.push(3); // association_count
        ipma_body.push(1); // property 1
        ipma_body.push(2); // property 2
        ipma_body.push(3); // property 3
        push_fullbox(&mut iprp_children, *b"ipma", 0, 0, &ipma_body);

        push_box(&mut meta_children, *b"iprp", &iprp_children);
        push_box(&mut meta_children, *b"idat", item_payload);

        push_fullbox(&mut file, *b"meta", 0, 0, &meta_children);
        file
    }

    #[test]
    fn probe_brands_and_color_tables() {
        assert!(probe_heif_header(b"\x00\x00\x00\x14ftypheic"));
        assert!(probe_heif_header(b"\x00\x00\x00\x14ftypavif"));
        assert!(!probe_heif_header(b"\x00\x00\x00\x14ftyphevc"));
        assert!(!probe_heif_header(b"\x00\x00\x00\x14ftypavis"));
        assert!(!probe_heif_header(b"short"));

        assert_eq!(iso_23001_8_cp_to_vlc_primaries(1), VideoColorPrimaries::Bt709);
        assert_eq!(iso_23001_8_cp_to_vlc_primaries(22), VideoColorPrimaries::Bt601_625);
        assert_eq!(iso_23001_8_tc_to_vlc_xfer(16), VideoTransferFunc::SmpteSt2084);
        assert_eq!(iso_23001_8_mc_to_vlc_coeffs(9), VideoColorSpace::Bt2020);
    }

    #[test]
    fn open_demux_and_control_minimal_heif() {
        let bytes = build_minimal_heif_bytes();
        let mut stream = SliceStream(&bytes);
        let mut demuxer = HeifDemuxer::open(&mut stream, Some(5.0)).expect("open heif");
        assert_eq!(demuxer.p_title.seekpoints.len(), 1);
        assert_eq!(demuxer.p_title.seekpoints[0].psz_name.as_deref(), Some("img0"));

        let mut es_out = RecordingEsOut::new();
        let status = demuxer.demux(&mut stream, &mut es_out, None, 100);
        assert_eq!(status, DemuxStatus::Success);
        assert_eq!(es_out.sent_frames.len(), 1);

        let (_, frame) = &es_out.sent_frames[0];
        assert_eq!(frame.data.as_slice(), b"\x00\x00\x00\x01HEVC");
        assert_eq!(frame.length, vlc_tick_from_sec(5));
        assert_ne!(frame.flags & BLOCK_FLAG_END_OF_SEQUENCE, 0);

        let (_, fmt) = &es_out.active_es[0];
        assert_eq!(fmt.i_codec, VLC_CODEC_HEVC);
        assert_eq!(fmt.extra, b"\x01\x02\x03\x04");
        assert_eq!(fmt.video.orientation, VideoOrientation::Rotated270);
        assert_eq!(fmt.video.primaries, VideoColorPrimaries::Bt2020);
        assert_eq!(fmt.video.transfer, VideoTransferFunc::SmpteSt2084);
        assert_eq!(fmt.video.color_range, VideoColorRange::Full);

        let mut len = 0;
        demuxer.control(DemuxControl::GetLength(&mut len)).unwrap();
        assert_eq!(len, vlc_tick_from_sec(5));

        let mut flags = INPUT_UPDATE_SEEKPOINT;
        demuxer.control(DemuxControl::TestAndClearFlags(&mut flags)).unwrap();
        assert_eq!(flags, INPUT_UPDATE_SEEKPOINT);
        demuxer.control(DemuxControl::TestAndClearFlags(&mut flags)).unwrap();
        assert_eq!(flags, 0);

        demuxer.close(&mut es_out);
        assert!(es_out.active_es.is_empty());
    }

    #[test]
    fn grid_derivation_and_tile_assembly() {
        // 16-bit and 32-bit grid derivation boxes
        let grid16 = [0x00, 0x00, 1, 1, 0x00, 0x04, 0x00, 0x04];
        let parsed16 = HeifDemuxer::read_derivation_data_grid(&grid16).unwrap();
        assert_eq!(
            parsed16,
            HeifDerivationData::ImageGrid {
                rows_minus_one: 1,
                columns_minus_one: 1,
                output_width: 4,
                output_height: 4,
            }
        );

        let grid32 = [0x00, 0x01, 0, 1, 0, 0, 0, 4, 0, 0, 0, 2];
        let parsed32 = HeifDemuxer::read_derivation_data_grid(&grid32).unwrap();
        assert_eq!(
            parsed32,
            HeifDerivationData::ImageGrid {
                rows_minus_one: 0,
                columns_minus_one: 1,
                output_width: 4,
                output_height: 2,
            }
        );

        // Assemble 2x1 grid of 2x2 RGBA tiles into a 4x2 frame
        let tile0_data = [0x11u8];
        let tile1_data = [0x22u8];
        let mut blob = Vec::new();
        blob.extend_from_slice(&grid32); // offset 0, len 12
        blob.extend_from_slice(&tile0_data); // offset 12, len 1
        blob.extend_from_slice(&tile1_data); // offset 13, len 1

        let mut root = Mp4Box::new(ATOM_ROOT);
        let mut meta = Mp4Box::new(ATOM_META);
        let mut pitm = Mp4Box::new(ATOM_PITM);
        pitm.data = Mp4BoxData::Pitm(Mp4PitmData { i_item_id: 1 });
        meta.children.push(pitm);

        let mut iinf = Mp4Box::new(ATOM_IINF);
        let mut infe_grid = Mp4Box::new(ATOM_INFE);
        infe_grid.data = Mp4BoxData::Infe(Mp4InfeData {
            i_item_id: 1,
            item_type: ATOM_GRID,
            ..Mp4InfeData::default()
        });
        let mut infe_t0 = Mp4Box::new(ATOM_INFE);
        infe_t0.data = Mp4BoxData::Infe(Mp4InfeData {
            i_item_id: 2,
            item_type: ATOM_HVC1,
            ..Mp4InfeData::default()
        });
        let mut infe_t1 = Mp4Box::new(ATOM_INFE);
        infe_t1.data = Mp4BoxData::Infe(Mp4InfeData {
            i_item_id: 3,
            item_type: ATOM_HVC1,
            ..Mp4InfeData::default()
        });
        iinf.children = vec![infe_grid, infe_t0, infe_t1];
        meta.children.push(iinf);

        let mut iref = Mp4Box::new(ATOM_IREF);
        let mut dimg = Mp4Box::new(ATOM_DIMG);
        dimg.data = Mp4BoxData::RefBox(Mp4RefBoxData {
            i_from_item_id: 1,
            references: vec![2, 3],
        });
        iref.children.push(dimg);
        meta.children.push(iref);

        let mut iloc = Mp4Box::new(ATOM_ILOC);
        iloc.data = Mp4BoxData::Iloc(Mp4IlocData {
            items: vec![
                Mp4IlocItem {
                    i_item_id: 1,
                    i_construction_method: 0,
                    i_data_reference_index: 0,
                    i_base_offset: 0,
                    extents: vec![Mp4IlocExtent {
                        i_extent_index: 0,
                        i_extent_offset: 0,
                        i_extent_length: 12,
                    }],
                },
                Mp4IlocItem {
                    i_item_id: 2,
                    i_construction_method: 0,
                    i_data_reference_index: 0,
                    i_base_offset: 0,
                    extents: vec![Mp4IlocExtent {
                        i_extent_index: 0,
                        i_extent_offset: 12,
                        i_extent_length: 1,
                    }],
                },
                Mp4IlocItem {
                    i_item_id: 3,
                    i_construction_method: 0,
                    i_data_reference_index: 0,
                    i_base_offset: 0,
                    extents: vec![Mp4IlocExtent {
                        i_extent_index: 0,
                        i_extent_offset: 13,
                        i_extent_length: 1,
                    }],
                },
            ],
            ..Mp4IlocData::default()
        });
        meta.children.push(iloc);

        let mut iprp = Mp4Box::new(ATOM_IPRP);
        iprp.children.push(Mp4Box::new(ATOM_IPCO));
        let mut ipma = Mp4Box::new(ATOM_IPMA);
        ipma.data = Mp4BoxData::Ipma(Mp4IpmaData {
            entries: vec![
                Mp4IpmaEntry { i_item_id: 1, assocs: Vec::new() },
                Mp4IpmaEntry { i_item_id: 2, assocs: Vec::new() },
                Mp4IpmaEntry { i_item_id: 3, assocs: Vec::new() },
            ],
        });
        iprp.children.push(ipma);
        meta.children.push(iprp);
        root.children.push(meta);

        let mut demuxer = HeifDemuxer::open_with_root(root, None).unwrap();
        let mut stream = SliceStream(&blob);
        let mut es_out = RecordingEsOut::new();
        let mut decoder = TestGridDecoder;

        let st = demuxer.demux(&mut stream, &mut es_out, Some(&mut decoder), 10);
        assert_eq!(st, DemuxStatus::Success);
        assert_eq!(es_out.sent_frames.len(), 1);
        let frame = &es_out.sent_frames[0].1;
        assert_eq!(frame.data.len(), 4 * 2 * 4);
        // Row 0: 2 pixels of 0x11, 2 pixels of 0x22
        assert_eq!(&frame.data[0..8], &[0x11; 8]);
        assert_eq!(&frame.data[8..16], &[0x22; 8]);
        // Row 1: 2 pixels of 0x11, 2 pixels of 0x22
        assert_eq!(&frame.data[16..24], &[0x11; 8]);
        assert_eq!(&frame.data[24..32], &[0x22; 8]);
    }

    #[test]
    fn multi_image_seek_and_eof() {
        let mut root = Mp4Box::new(ATOM_ROOT);
        let mut meta = Mp4Box::new(ATOM_META);

        let mut pitm = Mp4Box::new(ATOM_PITM);
        pitm.data = Mp4BoxData::Pitm(Mp4PitmData { i_item_id: 1 });
        meta.children.push(pitm);

        let mut iinf = Mp4Box::new(ATOM_IINF);
        for (id, name) in [(1u32, "first"), (2u32, "second")] {
            let mut infe = Mp4Box::new(ATOM_INFE);
            infe.data = Mp4BoxData::Infe(Mp4InfeData {
                i_item_id: id,
                item_type: ATOM_JPEG,
                psz_item_name: Some(name.into()),
                ..Mp4InfeData::default()
            });
            iinf.children.push(infe);
        }
        meta.children.push(iinf);

        let mut iloc = Mp4Box::new(ATOM_ILOC);
        iloc.data = Mp4BoxData::Iloc(Mp4IlocData {
            items: vec![
                Mp4IlocItem {
                    i_item_id: 1,
                    i_construction_method: 0,
                    i_data_reference_index: 0,
                    i_base_offset: 0,
                    extents: vec![Mp4IlocExtent {
                        i_extent_index: 0,
                        i_extent_offset: 0,
                        i_extent_length: 2,
                    }],
                },
                Mp4IlocItem {
                    i_item_id: 2,
                    i_construction_method: 0,
                    i_data_reference_index: 0,
                    i_base_offset: 0,
                    extents: vec![Mp4IlocExtent {
                        i_extent_index: 0,
                        i_extent_offset: 2,
                        i_extent_length: 2,
                    }],
                },
            ],
            ..Mp4IlocData::default()
        });
        meta.children.push(iloc);

        let mut iprp = Mp4Box::new(ATOM_IPRP);
        iprp.children.push(Mp4Box::new(ATOM_IPCO));
        let mut ipma = Mp4Box::new(ATOM_IPMA);
        ipma.data = Mp4BoxData::Ipma(Mp4IpmaData {
            entries: vec![
                Mp4IpmaEntry { i_item_id: 1, assocs: Vec::new() },
                Mp4IpmaEntry { i_item_id: 2, assocs: Vec::new() },
            ],
        });
        iprp.children.push(ipma);
        meta.children.push(iprp);
        root.children.push(meta);

        let blob = [0xFFu8, 0xD8, 0xAA, 0xBB];
        let mut stream = SliceStream(&blob);
        let mut demuxer = HeifDemuxer::open_with_root(root, Some(2.0)).unwrap();
        assert_eq!(demuxer.p_title.seekpoints.len(), 2);

        // Seek to end of 1st image -> next demux yields 2nd image
        demuxer.control(DemuxControl::SetSeekpoint(1)).unwrap();
        let mut t = 0;
        demuxer.control(DemuxControl::GetTime(&mut t)).unwrap();
        assert_eq!(t, vlc_tick_from_sec(2));

        let mut es_out = RecordingEsOut::new();
        assert_eq!(demuxer.demux(&mut stream, &mut es_out, None, 10), DemuxStatus::Success);
        assert_eq!(es_out.sent_frames.len(), 1);
        assert_eq!(es_out.sent_frames[0].1.data.as_slice(), &[0xAA, 0xBB]);

        // After display duration elapses, next demux reaches EOF
        let after = 10 + vlc_tick_from_sec(2) + 1;
        assert_eq!(demuxer.demux(&mut stream, &mut es_out, None, after), DemuxStatus::Eof);
    }
}
