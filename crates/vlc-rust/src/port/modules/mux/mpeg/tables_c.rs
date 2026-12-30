//! Pure-Rust port of `videolan/vlc` `modules/mux/mpeg/tables.c`.
//!
//! Upstream provenance: `modules/mux/mpeg/tables.c` (and accompanying module
//! definitions in `tables.h`, `streams.h`, `bits.h`, `pes.h`, `tsutil.h`,
//! `modules/codec/jpeg2000.h`, and `modules/packetizer/dts_header.h`).
//! Copyright (C) 2001-2005, 2015, 2017 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later.

use crate::prelude::*;

/// Maximum number of SDT service descriptors per table (`MAX_SDT_DESC`).
pub const MAX_SDT_DESC: usize = 64;

/// Extended PES stream ID (`PES_EXTENDED_STREAM_ID`).
pub const PES_EXTENDED_STREAM_ID: i32 = 0xfd;

/// DTS HD profile constant (`PROFILE_DTS_HD`).
pub const PROFILE_DTS_HD: i32 = 1;

// Codec FOURCC constants referenced by `modules/mux/mpeg/tables.c`.
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_MP1V: VlcFourcc = VlcFourcc::from_bytes(*b"mp1v");
pub const VLC_CODEC_MP2V: VlcFourcc = VlcFourcc::from_bytes(*b"mp2v");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_VVC: VlcFourcc = VlcFourcc::from_bytes(*b"h266");
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_H263I: VlcFourcc = VlcFourcc::from_bytes(*b"I263");
pub const VLC_CODEC_H263: VlcFourcc = VlcFourcc::from_bytes(*b"h263");
pub const VLC_CODEC_WMV3: VlcFourcc = VlcFourcc::from_bytes(*b"WMV3");
pub const VLC_CODEC_WMV2: VlcFourcc = VlcFourcc::from_bytes(*b"WMV2");
pub const VLC_CODEC_WMV1: VlcFourcc = VlcFourcc::from_bytes(*b"WMV1");
pub const VLC_CODEC_DIV3: VlcFourcc = VlcFourcc::from_bytes(*b"DIV3");
pub const VLC_CODEC_DIV2: VlcFourcc = VlcFourcc::from_bytes(*b"DIV2");
pub const VLC_CODEC_DIV1: VlcFourcc = VlcFourcc::from_bytes(*b"DIV1");
pub const VLC_CODEC_MJPG: VlcFourcc = VlcFourcc::from_bytes(*b"MJPG");
pub const VLC_CODEC_DIRAC: VlcFourcc = VlcFourcc::from_bytes(*b"drac");
pub const VLC_CODEC_JPEG2000: VlcFourcc = VlcFourcc::from_bytes(*b"JP2K");

pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_MP2: VlcFourcc = VlcFourcc::from_bytes(*b"mp2 ");
pub const VLC_CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_DVD_LPCM: VlcFourcc = VlcFourcc::from_bytes(*b"lpcm");
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");

pub const VLC_CODEC_SPU: VlcFourcc = VlcFourcc::from_bytes(*b"spu ");
pub const VLC_CODEC_SUBT: VlcFourcc = VlcFourcc::from_bytes(*b"subt");
pub const VLC_CODEC_DVBS: VlcFourcc = VlcFourcc::from_bytes(*b"dvbs");
pub const VLC_CODEC_TELETEXT: VlcFourcc = VlcFourcc::from_bytes(*b"telx");

/// MPEG-TS mux standard (`ts_mux_standard`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TsMuxStandard {
    #[default]
    Dvb = 0,
    Atsc = 1,
}

/// Transport stream elementary/table stream state (`tsmux_stream_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TsMuxStream {
    pub pid: u16,
    pub stream_type: u8,
    pub continuity_counter: u8,
    pub discontinuity: bool,
    pub scramble: bool,
}

/// PES stream state (`pesmux_stream_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PesMuxStream {
    /// PES stream ID (kept as `i32` for extended stream IDs such as Dirac).
    pub stream_id: i32,
    /// Elementary stream ID (MPEG-4 in MPEG-2 TS, or DVB subtitle IDs).
    pub es_id: i32,
    /// Number of ISO 639-2T language entries (`i_langs`).
    pub i_langs: usize,
    /// Packed 4-byte language descriptors (`4 * i_langs` bytes).
    pub lang: Vec<u8>,
}

/// Video color primaries (`video_color_primaries_t`).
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

/// Video transfer function (`video_transfer_func_t`).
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

/// Video color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// JPEG 2000 profile (`enum j2k_profiles_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum J2kProfile {
    Sd = 0,
    Hd = 1,
    G3 = 2,
    S3dHd = 3,
    S3d3g = 4,
}

/// JPEG 2000 color specification (`enum j2k_color_specs_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum J2kColorSpec {
    Unknown = 0,
    Srgb = 1,
    Rec601 = 2,
    Rec709 = 3,
    CieLuv = 4,
    CieXyz = 5,
    Rec2020 = 6,
    Smpte2084 = 7,
}

/// Video format subset required by `tables.c` (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormatInfo {
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
}

/// Audio format subset required by `tables.c` (`audio_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AudioFormatInfo {
    pub rate: u32,
    pub channels: u8,
    pub frame_length: u32,
}

/// DVB subtitle format subset (`subs_format_t::dvb`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SubsDvbInfo {
    pub id: i32,
}

/// Subtitle format subset required by `tables.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SubsFormatInfo {
    pub dvb: SubsDvbInfo,
}

/// Elementary stream format subset required by `tables.c` (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub codec: VlcFourcc,
    pub profile: i32,
    pub extra: Vec<u8>,
    pub video: VideoFormatInfo,
    pub audio: AudioFormatInfo,
    pub subs: SubsFormatInfo,
}

/// Mapped stream entry passed to `build_pmt` (`pes_mapped_stream_t`).
#[derive(Debug, Copy, Clone)]
pub struct PesMappedStream<'a> {
    pub pes: &'a PesMuxStream,
    pub ts: &'a TsMuxStream,
    pub fmt: &'a EsFormat,
    pub mapped_prog: usize,
}

/// SDT service description entry (`psz_provider` / `psz_service_name`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SdtServiceDesc {
    pub provider: Option<String>,
    pub service_name: Option<String>,
}

/// SDT PSI descriptor state (`sdt_psi_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SdtPsi {
    pub ts: TsMuxStream,
    pub netid: u16,
    pub desc: Vec<SdtServiceDesc>,
}

/// Internal per-program SDT service type accumulator (`struct service_info`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct ServiceInfo {
    cat: EsCategory,
    service_type: u8,
    scrambled: bool,
}

impl Default for ServiceInfo {
    fn default() -> Self {
        Self {
            cat: EsCategory::Unknown,
            service_type: 0,
            scrambled: false,
        }
    }
}

/// Serialized PSI table section (`dvbpsi_psi_section_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PsiSection {
    /// Complete section bytes (including 4-byte CRC-32 when `syntax_indicator` is true).
    pub data: Vec<u8>,
    /// Indicates whether long-form syntax (and trailing 4-byte CRC-32) is present.
    pub syntax_indicator: bool,
}

/// Generic PSI/SI descriptor (`tag`, `data`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PsiDescriptor {
    pub tag: u8,
    pub data: Vec<u8>,
}

/// Program Association Table (`dvbpsi_pat_t`) builder.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PatTable {
    pub ts_id: u16,
    pub version: u8,
    pub current_next: bool,
    pub programs: Vec<(u16, u16)>,
}

/// Elementary stream entry inside a PMT (`dvbpsi_pmt_es_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PmtEs {
    pub stream_type: u8,
    pub pid: u16,
    pub descriptors: Vec<PsiDescriptor>,
}

/// Program Map Table (`dvbpsi_pmt_t`) builder.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PmtTable {
    pub program_number: u16,
    pub version: u8,
    pub current_next: bool,
    pub pcr_pid: u16,
    pub descriptors: Vec<PsiDescriptor>,
    pub es_list: Vec<PmtEs>,
}

/// Service entry inside an SDT (`dvbpsi_sdt_service_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SdtService {
    pub service_id: u16,
    pub eit_schedule: bool,
    pub eit_present: bool,
    pub running_status: u8,
    pub free_ca: bool,
    pub descriptors: Vec<PsiDescriptor>,
}

/// Service Description Table (`dvbpsi_sdt_t`) builder.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SdtTable {
    pub table_id: u8,
    pub ts_id: u16,
    pub version: u8,
    pub current_next: bool,
    pub network_id: u16,
    pub services: Vec<SdtService>,
}

/// Saved write position in [`BitsBuffer`] for deferred descriptor-length patching.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct BitsMark {
    pub data_pos: usize,
    pub mask: u8,
}

/// Bit-level writer matching `modules/mux/mpeg/bits.h` (`bits_buffer_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BitsBuffer {
    pub size: usize,
    pub data_len: usize,
    pub mask: u8,
    pub data: Vec<u8>,
}

impl BitsBuffer {
    /// Initializes a zeroed bit buffer of `size` bytes (`bits_initwrite`).
    pub fn new(size: usize) -> Self {
        Self {
            size,
            data_len: 0,
            mask: 0x80,
            data: vec![0u8; size],
        }
    }

    /// Saves the current bit cursor so a fixed-width field can be patched later.
    pub fn save_mark(&self) -> BitsMark {
        BitsMark {
            data_pos: self.data_len,
            mask: self.mask,
        }
    }

    /// Aligns the cursor to the next byte boundary (`bits_align`).
    pub fn align(&mut self) {
        if self.mask != 0x80 && self.data_len < self.size {
            self.mask = 0x80;
            self.data_len += 1;
            if self.data_len < self.size {
                self.data[self.data_len] = 0x00;
            }
        }
    }

    /// Checks whether writing `count` bits from `mark` would exceed `size` (`bits_will_overflow`).
    fn will_overflow_at(&self, data_pos: usize, mask: u8, count: usize) -> bool {
        if mask == 0 {
            return true;
        }
        let available_in_byte = mask.trailing_zeros() as isize + 1;
        let leftover = count as isize - available_in_byte;
        let byte_shift = (leftover + 7) / 8;
        (data_pos as isize + byte_shift) >= self.size as isize
    }

    /// Returns true if writing `count` bits at the current cursor overflows (`bits_will_overflow`).
    pub fn will_overflow(&self, count: usize) -> bool {
        self.will_overflow_at(self.data_len, self.mask, count)
    }

    /// Writes `count` MSB-first bits from `bits` at the current cursor (`bits_write`).
    pub fn write(&mut self, count: usize, bits: u64) {
        if self.will_overflow(count) {
            return;
        }
        let mut remaining = count;
        while remaining > 0 {
            remaining -= 1;
            if ((bits >> remaining) & 0x01) != 0 {
                self.data[self.data_len] |= self.mask;
            } else {
                self.data[self.data_len] &= !self.mask;
            }
            self.mask >>= 1;
            if self.mask == 0 {
                self.data_len += 1;
                self.mask = 0x80;
            }
        }
    }

    /// Overwrites `count` bits starting at a previously saved [`BitsMark`] without advancing `self.data_len`.
    pub fn write_at(&mut self, mark: BitsMark, count: usize, bits: u64) {
        if self.will_overflow_at(mark.data_pos, mark.mask, count) {
            return;
        }
        let mut pos = mark.data_pos;
        let mut mask = mark.mask;
        let mut remaining = count;
        while remaining > 0 {
            remaining -= 1;
            if ((bits >> remaining) & 0x01) != 0 {
                self.data[pos] |= mask;
            } else {
                self.data[pos] &= !mask;
            }
            mask >>= 1;
            if mask == 0 {
                pos += 1;
                mask = 0x80;
            }
        }
    }

    /// Returns the currently written byte slice (`bits.p_data[..bits.i_data]`).
    pub fn as_bytes(&self) -> &[u8] {
        &self.data[..self.data_len.min(self.size)]
    }
}

/// Computes ISO/IEC 13818-1 MPEG-2 PSI CRC-32 (`0x04C11DB7`, init `0xFFFFFFFF`, no reflection/xorout).
pub fn mpeg2_crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xffff_ffff;
    for &byte in data {
        crc ^= (byte as u32) << 24;
        for _ in 0..8 {
            if (crc & 0x8000_0000) != 0 {
                crc = (crc << 1) ^ 0x04c1_1db7;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

/// Finalizes a long-form PSI section by setting `section_length` and appending the 4-byte CRC-32.
fn finalize_psi_section(
    table_id: u8,
    private_indicator: bool,
    syntax_indicator: bool,
    body_after_len: &[u8],
) -> PsiSection {
    let section_length = body_after_len.len() + if syntax_indicator { 4 } else { 0 };
    let mut buf = Vec::with_capacity(3 + section_length);
    buf.push(table_id);
    let flags: u16 = (if syntax_indicator { 0x8000 } else { 0 })
        | (if private_indicator { 0x4000 } else { 0 })
        | 0x3000
        | ((section_length as u16) & 0x0fff);
    buf.extend_from_slice(&flags.to_be_bytes());
    buf.extend_from_slice(body_after_len);
    if syntax_indicator {
        let crc = mpeg2_crc32(&buf);
        buf.extend_from_slice(&crc.to_be_bytes());
    }
    PsiSection {
        data: buf,
        syntax_indicator,
    }
}

impl PatTable {
    pub fn new(ts_id: u16, version: u8, current_next: bool) -> Self {
        Self {
            ts_id,
            version,
            current_next,
            programs: Vec::new(),
        }
    }

    pub fn add_program(&mut self, program_number: u16, pid: u16) {
        self.programs.push((program_number, pid));
    }

    /// Generates PAT PSI section(s) (`dvbpsi_pat_sections_generate`).
    pub fn generate_sections(&self, max_programs_per_section: usize) -> Vec<PsiSection> {
        // Max PAT section payload after section_length is 1021 bytes: 5 header + 4 CRC + 4*N.
        // So at most 253 programs fit in a single 1024-byte section.
        let chunk_limit = if max_programs_per_section == 0 {
            253
        } else {
            max_programs_per_section.min(253)
        };

        let chunks: Vec<&[(u16, u16)]> = if self.programs.is_empty() {
            vec![&[][..]]
        } else {
            self.programs.chunks(chunk_limit).collect()
        };

        let last_section = (chunks.len().saturating_sub(1)) as u8;
        chunks
            .into_iter()
            .enumerate()
            .map(|(sec_idx, chunk)| {
                let mut body = Vec::with_capacity(5 + chunk.len() * 4);
                body.extend_from_slice(&self.ts_id.to_be_bytes());
                body.push(0xc0 | ((self.version & 0x1f) << 1) | u8::from(self.current_next));
                body.push(sec_idx as u8);
                body.push(last_section);
                for &(prog_num, pid) in chunk {
                    body.extend_from_slice(&prog_num.to_be_bytes());
                    body.extend_from_slice(&(0xe000 | (pid & 0x1fff)).to_be_bytes());
                }
                finalize_psi_section(0x00, false, true, &body)
            })
            .collect()
    }
}

impl PmtTable {
    pub fn new(program_number: u16, version: u8, current_next: bool, pcr_pid: u16) -> Self {
        Self {
            program_number,
            version,
            current_next,
            pcr_pid,
            descriptors: Vec::new(),
            es_list: Vec::new(),
        }
    }

    pub fn add_descriptor(&mut self, tag: u8, data: Vec<u8>) {
        self.descriptors.push(PsiDescriptor { tag, data });
    }

    pub fn add_es(&mut self, stream_type: u8, pid: u16) -> usize {
        self.es_list.push(PmtEs {
            stream_type,
            pid,
            descriptors: Vec::new(),
        });
        self.es_list.len() - 1
    }

    pub fn add_es_descriptor(&mut self, es_index: usize, tag: u8, data: Vec<u8>) {
        if let Some(es) = self.es_list.get_mut(es_index) {
            es.descriptors.push(PsiDescriptor { tag, data });
        }
    }

    /// Generates PMT PSI section(s) (`dvbpsi_pmt_sections_generate`).
    pub fn generate_sections(&self) -> Vec<PsiSection> {
        let prog_info_len: usize = self
            .descriptors
            .iter()
            .map(|d| 2 + d.data.len().min(255))
            .sum();

        let mut body = Vec::with_capacity(9 + prog_info_len + self.es_list.len() * 16);
        body.extend_from_slice(&self.program_number.to_be_bytes());
        body.push(0xc0 | ((self.version & 0x1f) << 1) | u8::from(self.current_next));
        body.push(0); // section_number
        body.push(0); // last_section_number
        body.extend_from_slice(&(0xe000 | (self.pcr_pid & 0x1fff)).to_be_bytes());
        body.extend_from_slice(&(0xf000 | ((prog_info_len as u16) & 0x0fff)).to_be_bytes());

        for desc in &self.descriptors {
            let len = desc.data.len().min(255);
            body.push(desc.tag);
            body.push(len as u8);
            body.extend_from_slice(&desc.data[..len]);
        }

        for es in &self.es_list {
            let es_info_len: usize = es
                .descriptors
                .iter()
                .map(|d| 2 + d.data.len().min(255))
                .sum();
            body.push(es.stream_type);
            body.extend_from_slice(&(0xe000 | (es.pid & 0x1fff)).to_be_bytes());
            body.extend_from_slice(&(0xf000 | ((es_info_len as u16) & 0x0fff)).to_be_bytes());
            for desc in &es.descriptors {
                let len = desc.data.len().min(255);
                body.push(desc.tag);
                body.push(len as u8);
                body.extend_from_slice(&desc.data[..len]);
            }
        }

        vec![finalize_psi_section(0x02, false, true, &body)]
    }
}

impl SdtTable {
    pub fn new(
        table_id: u8,
        ts_id: u16,
        version: u8,
        current_next: bool,
        network_id: u16,
    ) -> Self {
        Self {
            table_id,
            ts_id,
            version,
            current_next,
            network_id,
            services: Vec::new(),
        }
    }

    pub fn add_service(
        &mut self,
        service_id: u16,
        eit_schedule: bool,
        eit_present: bool,
        running_status: u8,
        free_ca: bool,
    ) -> usize {
        self.services.push(SdtService {
            service_id,
            eit_schedule,
            eit_present,
            running_status,
            free_ca,
            descriptors: Vec::new(),
        });
        self.services.len() - 1
    }

    pub fn add_service_descriptor(&mut self, service_index: usize, tag: u8, data: Vec<u8>) {
        if let Some(svc) = self.services.get_mut(service_index) {
            svc.descriptors.push(PsiDescriptor { tag, data });
        }
    }

    /// Generates SDT PSI section(s) (`dvbpsi_sdt_sections_generate`).
    pub fn generate_sections(&self) -> Vec<PsiSection> {
        let mut body = Vec::with_capacity(8 + self.services.len() * 32);
        body.extend_from_slice(&self.ts_id.to_be_bytes());
        body.push(0xc0 | ((self.version & 0x1f) << 1) | u8::from(self.current_next));
        body.push(0); // section_number
        body.push(0); // last_section_number
        body.extend_from_slice(&self.network_id.to_be_bytes());
        body.push(0xff); // reserved_future_use

        for svc in &self.services {
            let desc_loop_len: usize = svc
                .descriptors
                .iter()
                .map(|d| 2 + d.data.len().min(255))
                .sum();
            body.extend_from_slice(&svc.service_id.to_be_bytes());
            body.push(
                0xfc | (u8::from(svc.eit_schedule) << 1) | u8::from(svc.eit_present),
            );
            let status_and_len: u16 = ((u16::from(svc.running_status & 0x07)) << 13)
                | (u16::from(svc.free_ca) << 12)
                | ((desc_loop_len as u16) & 0x0fff);
            body.extend_from_slice(&status_and_len.to_be_bytes());

            for desc in &svc.descriptors {
                let len = desc.data.len().min(255);
                body.push(desc.tag);
                body.push(len as u8);
                body.extend_from_slice(&desc.data[..len]);
            }
        }

        vec![finalize_psi_section(self.table_id, true, true, &body)]
    }
}

/// Validates JPEG 2000 frame rates against ISO/IEC 13818-1 Table 2-99 (`j2k_is_valid_framerate`).
pub fn j2k_is_valid_framerate(num: u32, den: u32) -> bool {
    const NUMDENS: [(u32, u32); 8] = [
        (24000, 1001),
        (24, 1),
        (25, 1),
        (30000, 1001),
        (30, 1),
        (50, 1),
        (60000, 1001),
        (60, 1),
    ];
    NUMDENS.iter().any(|&(n, d)| d == den && n == num)
}

/// Computes JPEG 2000 profile from frame dimensions and cadence (`j2k_get_profile`).
pub fn j2k_get_profile(w: u32, h: u32, num: u32, den: u32, progressive: bool) -> J2kProfile {
    let s = (w as u64) * (h as u64);
    let f = if den == 0 { 0 } else { (num as u64) / (den as u64) };
    if s <= 720 * 576 && f < 50 {
        J2kProfile::Sd
    } else if s <= 1280 * 720 && f < 60 && progressive {
        J2kProfile::Hd
    } else if s <= 1920 * 1080 && f < 60 && !progressive {
        J2kProfile::Hd
    } else {
        J2kProfile::G3
    }
}

/// Maps VLC color attributes to JPEG 2000 color specification (`j2k_get_color_spec`).
pub fn j2k_get_color_spec(
    primaries: VideoColorPrimaries,
    transfer: VideoTransferFunc,
    space: VideoColorSpace,
) -> J2kColorSpec {
    const SPECS: [(
        J2kColorSpec,
        VideoColorPrimaries,
        VideoTransferFunc,
        VideoColorSpace,
    ); 8] = [
        (
            J2kColorSpec::Unknown,
            VideoColorPrimaries::Undef,
            VideoTransferFunc::Undef,
            VideoColorSpace::Undef,
        ),
        (
            J2kColorSpec::Srgb,
            VideoColorPrimaries::Bt709, // COLOR_PRIMARIES_SRGB
            VideoTransferFunc::Srgb,
            VideoColorSpace::Bt709, // COLOR_SPACE_SRGB
        ),
        (
            J2kColorSpec::Rec601,
            VideoColorPrimaries::Bt601_625,
            VideoTransferFunc::Bt709, // TRANSFER_FUNC_SMPTE_170
            VideoColorSpace::Bt601,
        ),
        (
            J2kColorSpec::Rec709,
            VideoColorPrimaries::Bt709,
            VideoTransferFunc::Bt709,
            VideoColorSpace::Bt709,
        ),
        (
            J2kColorSpec::CieLuv,
            VideoColorPrimaries::Undef,
            VideoTransferFunc::Undef,
            VideoColorSpace::Undef,
        ),
        (
            J2kColorSpec::CieXyz,
            VideoColorPrimaries::Undef,
            VideoTransferFunc::Undef,
            VideoColorSpace::Undef,
        ),
        (
            J2kColorSpec::Rec2020,
            VideoColorPrimaries::Bt2020,
            VideoTransferFunc::Bt709, // TRANSFER_FUNC_BT2020
            VideoColorSpace::Bt2020,
        ),
        (
            J2kColorSpec::Smpte2084,
            VideoColorPrimaries::Bt601_525, // COLOR_PRIMARIES_SMTPE_170
            VideoTransferFunc::SmpteSt2084,
            VideoColorSpace::Bt2020,
        ),
    ];

    for &(spec, p, t, s) in &SPECS {
        if primaries == p && transfer == t && space == s {
            return spec;
        }
    }
    J2kColorSpec::Unknown
}

/// Converts a slice of [`PsiSection`]s into `VlcFrame` blocks prefixed with a `0x00`
/// PSI `pointer_field` (`WritePSISection`).
pub fn write_psi_section(sections: &[PsiSection]) -> Vec<VlcFrame> {
    let mut frames = Vec::with_capacity(sections.len());
    for section in sections {
        let mut buf = Vec::with_capacity(section.data.len() + 1);
        buf.push(0x00); // pointer_field
        buf.extend_from_slice(&section.data);
        let mut frame = VlcFrame::new(buf);
        frame.pts = VLC_TICK_INVALID;
        frame.dts = VLC_TICK_INVALID;
        frame.length = 0;
        frames.push(frame);
    }
    frames
}

/// Builds and emits PAT PSI sections through `pes_to_ts` (`BuildPAT`).
pub fn build_pat<F>(
    ts_id: u16,
    pat_version_number: u8,
    pat: &mut TsMuxStream,
    pmt: &[TsMuxStream],
    programs_number: &[u16],
    mut pes_to_ts: F,
) where
    F: FnMut(&mut TsMuxStream, VlcFrame),
{
    let mut pat_psi = PatTable::new(ts_id, pat_version_number, true);
    let count = pmt.len().min(programs_number.len());
    for i in 0..count {
        pat_psi.add_program(programs_number[i], pmt[i].pid);
    }

    let sections = pat_psi.generate_sections(0);
    for frame in write_psi_section(&sections) {
        pes_to_ts(pat, frame);
    }
}

/// Encodes a 24-bit MPEG-4 expandable descriptor length (`GetDescriptorLength24b`).
pub fn get_descriptor_length_24b(length: usize) -> u32 {
    let l1 = (length & 0x7f) as u32;
    let l2 = ((length >> 7) & 0x7f) as u32;
    let l3 = ((length >> 14) & 0x7f) as u32;
    0x80_8000 | (l3 << 16) | (l2 << 8) | l1
}

/// Writes the 55-byte 3GPP TS 26.245 subtitle `DecoderSpecificInfo` (`Mpeg4SUBTDecoderSpecific_55`).
fn mpeg4_subt_decoder_specific_55(b: &mut BitsBuffer) {
    b.write(8, 0x10); // textFormat, 0x10 for 3GPP TS 26.245
    b.write(8, 0x00); // flags
    b.write(8, 52); // remaining size

    b.write(32, 0x00); // display flags

    b.write(8, 0x00); // horizontal justification (0: center)
    b.write(8, 0x01); // vertical justification (1: bottom)

    b.write(24, 0x00); // background rgb
    b.write(8, 0xff); // background alpha

    b.write(16, 0x00); // text box top
    b.write(16, 0x00); // text box left
    b.write(16, 0x00); // text box bottom
    b.write(16, 0x00); // text box right

    b.write(16, 0x00); // start char
    b.write(16, 0x00); // end char
    b.write(16, 0x00); // default font id

    b.write(8, 0x00); // font style flags
    b.write(8, 12); // font size

    b.write(24, 0x00); // foreground rgb
    b.write(8, 0x00); // foreground alpha

    b.write(24, 0x00);
    b.write(8, 22); // atom size

    b.write(8, b'f' as u64); // atom id
    b.write(8, b't' as u64);
    b.write(8, b'a' as u64);
    b.write(8, b'b' as u64);

    b.write(8, 0x00);
    b.write(8, 0x01); // entry count

    b.write(16, 0x00); // font id
    b.write(8, 9); // font name length
    for &ch in b"Helvetica" {
        b.write(8, ch as u64);
    }
}

/// Generates the MPEG-4 InitialObjectDescriptor (tag `0x1d`) payload (`GetPMTmpeg4`).
///
/// Returns the serialized descriptor payload bytes and any diagnostic warning
/// if an unsupported MPEG-4 `stream_type` is encountered.
pub fn build_pmt_mpeg4_iod(mapped_streams: &[PesMappedStream<'_>]) -> (Vec<u8>, Option<&'static str>) {
    let mut bits = BitsBuffer::new(4096);
    let mut err_msg = None;

    // IOD_label_scope + IOD_label
    bits.write(8, 0x11);
    bits.write(8, 0x01);

    // InitialObjectDescriptor
    bits.align();
    bits.write(8, 0x02); // tag
    let fix_iod = bits.save_mark();
    bits.write(24, get_descriptor_length_24b(0) as u64);
    bits.write(10, 0x01); // ObjectDescriptorID
    bits.write(1, 0x00); // URL Flag
    bits.write(1, 0x00); // includeInlineProfileLevelFlag
    bits.write(4, 0x0f); // reserved
    bits.write(8, 0xff); // ODProfile
    bits.write(8, 0xff); // sceneProfile
    bits.write(8, 0xfe); // audioProfile (unspecified)
    bits.write(8, 0xfe); // visualProfile (unspecified)
    bits.write(8, 0xff); // graphicProfile (none)

    for stream in mapped_streams {
        if stream.pes.stream_id != 0xfa
            && stream.pes.stream_id != 0xfb
            && stream.pes.stream_id != 0xfe
        {
            continue;
        }

        // ES descriptor
        bits.align();
        bits.write(8, 0x03); // ES_DescrTag
        let fix_es_descr = bits.save_mark();
        bits.write(24, get_descriptor_length_24b(0) as u64);
        bits.write(16, stream.pes.es_id as u64);
        bits.write(1, 0x00); // streamDependency
        bits.write(1, 0x00); // URL Flag
        bits.write(1, 0x00); // OCRStreamFlag
        bits.write(5, 0x1f); // streamPriority

        // DecoderConfigDescriptor
        bits.align();
        bits.write(8, 0x04); // DecoderConfigDescrTag
        let fix_decoder = bits.save_mark();
        bits.write(24, get_descriptor_length_24b(0) as u64);
        if stream.ts.stream_type == 0x10 {
            bits.write(8, 0x20); // Visual 14496-2
            bits.write(6, 0x04); // VisualStream
        } else if stream.ts.stream_type == 0x1b {
            bits.write(8, 0x21); // Visual 14496-10 / AVC
            bits.write(6, 0x04); // VisualStream
        } else if stream.ts.stream_type == 0x11 || stream.ts.stream_type == 0x0f {
            bits.write(8, 0x40); // Audio 14496-3
            bits.write(6, 0x05); // AudioStream
        } else if stream.ts.stream_type == 0x12 && stream.fmt.codec == VLC_CODEC_SUBT {
            bits.write(8, 0x0b); // Text Stream
            bits.write(6, 0x04); // VisualStream
        } else {
            bits.write(8, 0x00);
            bits.write(6, 0x00);
            err_msg = Some("Unsupported stream_type => broken IOD");
        }
        bits.write(1, 0x00); // UpStream
        bits.write(1, 0x01); // reserved
        bits.write(24, 1024 * 1024); // bufferSizeDB
        bits.write(32, 0x7fff_ffff); // maxBitrate
        bits.write(32, 0); // avgBitrate

        // DecoderSpecificInfo
        if stream.fmt.codec == VLC_CODEC_SUBT {
            bits.align();
            bits.write(8, 0x05); // tag
            bits.write(24, 55);
            mpeg4_subt_decoder_specific_55(&mut bits);
        } else if !stream.fmt.extra.is_empty() {
            bits.align();
            bits.write(8, 0x05); // tag
            bits.write(24, get_descriptor_length_24b(stream.fmt.extra.len()) as u64);
            for &b in &stream.fmt.extra {
                bits.write(8, b as u64);
            }
        }

        // Fix DecoderConfigDescriptor length
        let dec_len = bits.data_len.saturating_sub(fix_decoder.data_pos + 3);
        bits.write_at(fix_decoder, 24, get_descriptor_length_24b(dec_len) as u64);

        // SLConfigDescriptor: predefined (0x01)
        bits.align();
        bits.write(8, 0x06); // tag
        bits.write(24, get_descriptor_length_24b(8) as u64);
        bits.write(8, 0x01); // predefined
        bits.write(1, 0); // durationFlag
        bits.write(32, 0); // OCRResolution
        bits.write(8, 0); // OCRLength
        bits.write(8, 0); // InstantBitrateLength
        bits.align();

        // Fix ES_Descriptor length
        let es_len = bits.data_len.saturating_sub(fix_es_descr.data_pos + 3);
        bits.write_at(fix_es_descr, 24, get_descriptor_length_24b(es_len) as u64);
    }

    bits.align();
    let iod_len = bits.data_len.saturating_sub(fix_iod.data_pos + 3);
    bits.write_at(fix_iod, 24, get_descriptor_length_24b(iod_len) as u64);

    (bits.as_bytes().to_vec(), err_msg)
}

fn get_pmt_mpeg4(pmt: &mut [PmtTable], mapped_streams: &[PesMappedStream<'_>]) {
    if pmt.is_empty() {
        return;
    }
    let (iod_data, _) = build_pmt_mpeg4_iod(mapped_streams);
    pmt[0].add_descriptor(0x1d, iod_data);
}

/// Updates the DVB SDT service type and scrambling flag for a program (`UpdateServiceType`).
fn update_service_type(info: &mut ServiceInfo, ts: &TsMuxStream, fmt: &EsFormat) {
    let mut service_type: u8 = 0x00;

    info.scrambled |= ts.scramble;

    match ts.stream_type {
        0x01 | 0x02 | 0x80 => {
            service_type = 0x01;
        }
        0x33 | 0x24 | 0x10 | 0x1b | 0xa0 | 0xd1 => {
            service_type = 0x16;
        }
        _ => {}
    }

    if service_type == 0x01 && fmt.video.visible_height > 468 && fmt.video.visible_width > 720 {
        service_type = 0x11; // MPEG2 SD -> HD
    } else if service_type == 0x16
        && fmt.video.visible_height > 468
        && fmt.video.visible_width > 720
    {
        service_type = 0x19; // Advanced codec SD -> HD
    }

    if service_type != 0x00 {
        if info.cat != EsCategory::Video || service_type > info.service_type {
            info.service_type = service_type;
            info.cat = EsCategory::Video;
        }
        return;
    }

    if info.cat != EsCategory::Video {
        match ts.stream_type {
            0x03 | 0x04 => {
                service_type = 0x02;
            }
            0x06 | 0x0f | 0x81 | 0x83 => {
                service_type = 0x0a; // Advanced codec digital radio
            }
            _ => {}
        }

        if service_type > info.service_type {
            info.service_type = service_type;
        }
    }
}

/// Encodes a DVB EN 300 468 Annex A string with length prefix (`Write_AnnexA_String`).
///
/// Pure ASCII strings with first byte > `0x20` are emitted directly; otherwise
/// a `0x15` UTF-8 character table selector prefix is prepended.
pub fn write_annex_a_string(src: Option<&str>) -> Vec<u8> {
    let bytes = match src {
        Some(s) if !s.is_empty() => s.as_bytes(),
        _ => return vec![0u8],
    };

    let is_latin = bytes[0] > 0x20 && bytes.iter().all(|&b| (b & 0x80) == 0);
    if is_latin {
        let len = bytes.len().min(u8::MAX as usize);
        let mut out = Vec::with_capacity(1 + len);
        out.push(len as u8);
        out.extend_from_slice(&bytes[..len]);
        out
    } else {
        let len = bytes.len().min((u8::MAX as usize) - 1);
        let mut out = Vec::with_capacity(2 + len);
        out.push((1 + len) as u8);
        out.push(0x15); // UTF-8 encoding
        out.extend_from_slice(&bytes[..len]);
        out
    }
}

/// Builds and emits PMT (and optional DVB SDT) PSI sections through `pes_to_ts` (`BuildPMT`).
#[allow(clippy::too_many_arguments)]
pub fn build_pmt<F>(
    standard: TsMuxStandard,
    ts_id: u16,
    pmt_version_number: u8,
    pcr_pid: u16,
    sdt: Option<&mut SdtPsi>,
    pmt: &mut [TsMuxStream],
    programs_number: &[u16],
    mapped_streams: &[PesMappedStream<'_>],
    mut pes_to_ts: F,
) where
    F: FnMut(&mut TsMuxStream, VlcFrame),
{
    let programs_count = pmt.len().min(programs_number.len());
    if programs_count == 0 {
        return;
    }

    let mut dvbpmt: Vec<PmtTable> = (0..programs_count)
        .map(|i| PmtTable::new(programs_number[i], pmt_version_number, true, pcr_pid))
        .collect();

    let mut service_infos = sdt.as_ref().map(|_| vec![ServiceInfo::default(); programs_count]);

    if mapped_streams
        .iter()
        .any(|s| s.pes.stream_id == 0xfa || s.pes.stream_id == 0xfb || s.pes.stream_id == 0xfe)
    {
        // Has at least 1 MPEG4 stream
        get_pmt_mpeg4(&mut dvbpmt, mapped_streams);
    }

    for stream in mapped_streams {
        if stream.mapped_prog >= programs_count {
            continue;
        }
        let prog_idx = stream.mapped_prog;
        let es_idx = dvbpmt[prog_idx].add_es(stream.ts.stream_type, stream.ts.pid);

        if stream.pes.stream_id == 0xfa || stream.pes.stream_id == 0xfb {
            // SL descriptor
            let es_id = [
                ((stream.pes.es_id >> 8) & 0xff) as u8,
                (stream.pes.es_id & 0xff) as u8,
            ];
            dvbpmt[prog_idx].add_es_descriptor(es_idx, 0x1f, es_id.to_vec());
        } else if stream.ts.stream_type == 0xa0 {
            let extra_len = stream.fmt.extra.len().min(502);
            let mut data = Vec::with_capacity(10 + extra_len);
            // Private DIV3 descriptor
            data.extend_from_slice(&stream.fmt.codec.to_bytes());
            data.push(((stream.fmt.video.visible_width >> 8) & 0xff) as u8);
            data.push((stream.fmt.video.visible_width & 0xff) as u8);
            data.push(((stream.fmt.video.visible_height >> 8) & 0xff) as u8);
            data.push((stream.fmt.video.visible_height & 0xff) as u8);
            data.push(((extra_len >> 8) & 0xff) as u8);
            data.push((extra_len & 0xff) as u8);
            if extra_len > 0 {
                data.extend_from_slice(&stream.fmt.extra[..extra_len]);
            }
            dvbpmt[prog_idx].add_es_descriptor(es_idx, 0xa0, data);
        } else if stream.fmt.codec == VLC_CODEC_JPEG2000 {
            let mut data = vec![0u8; 24 + stream.fmt.extra.len()];
            let profile = j2k_get_profile(
                stream.fmt.video.visible_width,
                stream.fmt.video.visible_height,
                stream.fmt.video.frame_rate,
                stream.fmt.video.frame_rate_base,
                true,
            );
            data[0] = 0x01;
            data[1] = if profile < J2kProfile::Hd {
                0x01 // 0x0101
            } else if profile < J2kProfile::G3 {
                0x02 // 0x0102
            } else {
                0x04 // 0x0104
            };
            data[2..6].copy_from_slice(&stream.fmt.video.visible_width.to_be_bytes());
            data[6..10].copy_from_slice(&stream.fmt.video.visible_height.to_be_bytes());
            data[18..20].copy_from_slice(&(stream.fmt.video.frame_rate_base as u16).to_be_bytes());
            // Matches upstream `tables.c` lines 538-541 (byte 21 written after frame_rate).
            data[20..22].copy_from_slice(&(stream.fmt.video.frame_rate as u16).to_be_bytes());
            data[21] = j2k_get_color_spec(
                stream.fmt.video.primaries,
                stream.fmt.video.transfer,
                stream.fmt.video.space,
            ) as u8;
            data[24..].copy_from_slice(&stream.fmt.extra);
            dvbpmt[prog_idx].add_es_descriptor(es_idx, 0x32, data);
        } else if stream.fmt.codec == VLC_CODEC_DIRAC {
            // Dirac registration descriptor
            dvbpmt[prog_idx].add_es_descriptor(es_idx, 0x05, b"drac".to_vec());
        } else if stream.fmt.codec == VLC_CODEC_DTS {
            // DTS registration descriptor (ETSI TS 101 154 Annex F)
            let ver = if stream.fmt.profile == PROFILE_DTS_HD {
                b'H'
            } else if stream.fmt.audio.frame_length.is_power_of_two() {
                let tz = (stream.fmt.audio.frame_length >> 8).trailing_zeros();
                let v = if tz == 0 || tz > 3 { 1 } else { tz as u8 };
                b'0' + v
            } else {
                b'0'
            };
            dvbpmt[prog_idx].add_es_descriptor(es_idx, 0x05, vec![b'D', b'T', b'S', ver]);
        } else if stream.fmt.codec == VLC_CODEC_A52 {
            // "registration" descriptor: "AC-3"
            dvbpmt[prog_idx].add_es_descriptor(es_idx, 0x05, b"AC-3".to_vec());
            if standard == TsMuxStandard::Atsc {
                debug_assert_eq!(stream.ts.stream_type, 0x81);
                dvbpmt[prog_idx].add_es_descriptor(es_idx, 0x81, vec![0x00]);
            } else {
                dvbpmt[prog_idx].add_es_descriptor(es_idx, 0x6a, vec![0x00]);
            }
        } else if stream.fmt.codec == VLC_CODEC_EAC3 {
            // "registration" descriptor: "EAC3"
            dvbpmt[prog_idx].add_es_descriptor(es_idx, 0x05, b"EAC3".to_vec());
            if standard == TsMuxStandard::Atsc {
                debug_assert_eq!(stream.ts.stream_type, 0x87);
                dvbpmt[prog_idx].add_es_descriptor(es_idx, 0xcc, vec![0x00]);
            } else {
                dvbpmt[prog_idx].add_es_descriptor(es_idx, 0x7a, vec![0x00]);
            }
        } else if stream.fmt.codec == VLC_CODEC_OPUS {
            dvbpmt[prog_idx].add_es_descriptor(
                es_idx,
                0x7f,
                vec![0x80, stream.fmt.audio.channels],
            );
            dvbpmt[prog_idx].add_es_descriptor(es_idx, 0x05, b"Opus".to_vec());
        } else if stream.fmt.codec == VLC_CODEC_TELETEXT {
            if !stream.fmt.extra.is_empty() {
                dvbpmt[prog_idx].add_es_descriptor(es_idx, 0x56, stream.fmt.extra.clone());
            }
            continue;
        } else if stream.fmt.codec == VLC_CODEC_DVBS {
            // DVB subtitles
            if !stream.fmt.extra.is_empty() {
                // Pass-through from TS demux
                dvbpmt[prog_idx].add_es_descriptor(es_idx, 0x59, stream.fmt.extra.clone());
            } else {
                // From the dvbsub transcoder (8-byte subtitling descriptor)
                let mut descr = Vec::with_capacity(8);
                for i in 0..3 {
                    descr.push(stream.pes.lang.get(i).copied().unwrap_or(0));
                }
                descr.push(0x10); // subtitling_type: no aspect-ratio criticality
                let comp_page_id = (stream.pes.es_id & 0xff) as u16;
                let anc_page_id = ((stream.pes.es_id >> 16) & 0xffff) as u16;
                descr.extend_from_slice(&comp_page_id.to_be_bytes());
                descr.extend_from_slice(&anc_page_id.to_be_bytes());
                dvbpmt[prog_idx].add_es_descriptor(es_idx, 0x59, descr);
            }
            continue;
        }

        if stream.pes.i_langs > 0 {
            let lang_bytes = (4 * stream.pes.i_langs).min(stream.pes.lang.len());
            dvbpmt[prog_idx].add_es_descriptor(
                es_idx,
                0x0a,
                stream.pes.lang[..lang_bytes].to_vec(),
            );
        }

        if stream.ts.scramble && standard == TsMuxStandard::Dvb {
            // scrambling_descriptor(): CSA1
            dvbpmt[prog_idx].add_es_descriptor(es_idx, 0x65, vec![0x01]);
        }

        if let Some(ref mut infos) = service_infos {
            update_service_type(&mut infos[prog_idx], stream.ts, stream.fmt);
        }
    }

    for (i, table) in dvbpmt.iter().enumerate() {
        let sections = table.generate_sections();
        for frame in write_psi_section(&sections) {
            pes_to_ts(&mut pmt[i], frame);
        }
    }

    if let (Some(sdt_psi), Some(infos)) = (sdt, service_infos) {
        let mut sdt_table = SdtTable::new(0x42, ts_id, 1, true, sdt_psi.netid);
        for i in 0..programs_count {
            let svc_idx = sdt_table.add_service(
                programs_number[i],
                false,
                false,
                4, // running status ("4=RUNNING")
                infos[i].scrambled,
            );
            let prov = sdt_psi.desc.get(i).and_then(|d| d.provider.as_deref());
            let serv = sdt_psi.desc.get(i).and_then(|d| d.service_name.as_deref());

            let mut sdt_desc = Vec::with_capacity(4 + 255 * 2);
            sdt_desc.push(infos[i].service_type);
            sdt_desc.extend_from_slice(&write_annex_a_string(prov));
            sdt_desc.extend_from_slice(&write_annex_a_string(serv));

            sdt_table.add_service_descriptor(svc_idx, 0x48, sdt_desc);
        }

        let sections = sdt_table.generate_sections();
        for frame in write_psi_section(&sections) {
            pes_to_ts(&mut sdt_psi.ts, frame);
        }
    }
}

/// Populates MPEG-TS `stream_type` and PES `stream_id` / `es_id` parameters (`FillPMTESParams`).
pub fn fill_pmt_es_params(
    standard: TsMuxStandard,
    fmt: &EsFormat,
    ts: &mut TsMuxStream,
    pes: &mut PesMuxStream,
) -> VlcResult<()> {
    match fmt.codec {
        // VIDEO
        VLC_CODEC_MPGV | VLC_CODEC_MP2V | VLC_CODEC_MP1V => {
            ts.stream_type = 0x02;
            pes.stream_id = 0xe0;
        }
        VLC_CODEC_MP4V => {
            ts.stream_type = 0x10;
            pes.stream_id = 0xe0;
            pes.es_id = ts.pid as i32;
        }
        VLC_CODEC_VVC => {
            ts.stream_type = 0x33;
            pes.stream_id = 0xe0;
        }
        VLC_CODEC_HEVC => {
            ts.stream_type = 0x24;
            pes.stream_id = 0xe0;
        }
        VLC_CODEC_H264 => {
            ts.stream_type = 0x1b;
            pes.stream_id = 0xe0;
        }
        VLC_CODEC_H263I
        | VLC_CODEC_H263
        | VLC_CODEC_WMV3
        | VLC_CODEC_WMV2
        | VLC_CODEC_WMV1
        | VLC_CODEC_DIV3
        | VLC_CODEC_DIV2
        | VLC_CODEC_DIV1
        | VLC_CODEC_MJPG => {
            ts.stream_type = 0xa0; // private
            pes.stream_id = 0xa0;
        }
        VLC_CODEC_DIRAC => {
            // stream_id makes use of stream_id_extension
            pes.stream_id = (PES_EXTENDED_STREAM_ID << 8) | 0x60;
            ts.stream_type = 0xd1;
        }
        VLC_CODEC_JPEG2000 => {
            if !j2k_is_valid_framerate(fmt.video.frame_rate, fmt.video.frame_rate_base) {
                return Err(VlcError::Generic(
                    "invalid JPEG 2000 frame rate for MPEG-TS".into(),
                ));
            }
            ts.stream_type = 0x21;
            pes.stream_id = 0xbd;
        }

        // AUDIO
        VLC_CODEC_MPGA | VLC_CODEC_MP2 | VLC_CODEC_MP3 => {
            ts.stream_type = if fmt.audio.rate >= 32000 { 0x03 } else { 0x04 };
            pes.stream_id = 0xc0;
        }
        VLC_CODEC_A52 => {
            pes.stream_id = 0xbd;
            ts.stream_type = if standard == TsMuxStandard::Atsc {
                0x81
            } else {
                0x06
            };
        }
        VLC_CODEC_DVD_LPCM => {
            ts.stream_type = 0x83;
            pes.stream_id = 0xbd;
        }
        VLC_CODEC_OPUS => {
            if fmt.audio.channels > 8 {
                return Err(VlcError::Generic(
                    "Opus channel count exceeds 8 for MPEG-TS".into(),
                ));
            }
            ts.stream_type = 0x06;
            pes.stream_id = 0xbd;
        }
        VLC_CODEC_EAC3 => {
            pes.stream_id = 0xbd;
            ts.stream_type = if standard == TsMuxStandard::Atsc {
                0x87
            } else {
                0x06
            };
        }
        VLC_CODEC_DTS => {
            if standard == TsMuxStandard::Atsc {
                return Err(VlcError::Generic(
                    "DTS is not supported in ATSC MPEG-TS".into(),
                ));
            }
            ts.stream_type = 0x06;
            pes.stream_id = 0xbd;
        }
        VLC_CODEC_MP4A => {
            ts.stream_type = 0x0f; // ADTS
            pes.stream_id = 0xc0;
            pes.es_id = ts.pid as i32;
        }

        // TEXT / SUBTITLES
        VLC_CODEC_SPU => {
            ts.stream_type = 0x82;
            pes.stream_id = 0xbd;
        }
        VLC_CODEC_SUBT => {
            ts.stream_type = 0x12;
            pes.stream_id = 0xfa;
            pes.es_id = ts.pid as i32;
        }
        VLC_CODEC_DVBS => {
            ts.stream_type = 0x06;
            pes.es_id = fmt.subs.dvb.id;
            pes.stream_id = 0xbd;
        }
        VLC_CODEC_TELETEXT => {
            ts.stream_type = 0x06;
            pes.stream_id = 0xbd;
        }

        _ => {
            return Err(VlcError::Generic(format!(
                "unsupported codec {} for MPEG-TS PMT",
                fmt.codec
            )));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_pmt_es_params_codecs_and_errors() {
        let mut ts = TsMuxStream {
            pid: 0x101,
            ..Default::default()
        };
        let mut pes = PesMuxStream::default();

        let h264 = EsFormat {
            codec: VLC_CODEC_H264,
            ..Default::default()
        };
        assert_eq!(
            fill_pmt_es_params(TsMuxStandard::Dvb, &h264, &mut ts, &mut pes),
            Ok(())
        );
        assert_eq!(ts.stream_type, 0x1b);
        assert_eq!(pes.stream_id, 0xe0);

        let a52 = EsFormat {
            codec: VLC_CODEC_A52,
            ..Default::default()
        };
        fill_pmt_es_params(TsMuxStandard::Atsc, &a52, &mut ts, &mut pes).unwrap();
        assert_eq!(ts.stream_type, 0x81);
        fill_pmt_es_params(TsMuxStandard::Dvb, &a52, &mut ts, &mut pes).unwrap();
        assert_eq!(ts.stream_type, 0x06);

        let dts = EsFormat {
            codec: VLC_CODEC_DTS,
            ..Default::default()
        };
        assert!(fill_pmt_es_params(TsMuxStandard::Atsc, &dts, &mut ts, &mut pes).is_err());

        let bad_opus = EsFormat {
            codec: VLC_CODEC_OPUS,
            audio: AudioFormatInfo {
                channels: 10,
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(fill_pmt_es_params(TsMuxStandard::Dvb, &bad_opus, &mut ts, &mut pes).is_err());
    }

    #[test]
    fn build_pat_emits_valid_psi_crc_and_pointer_field() {
        let mut pat = TsMuxStream {
            pid: 0x0000,
            ..Default::default()
        };
        let pmt = [TsMuxStream {
            pid: 0x0100,
            ..Default::default()
        }];
        let mut emitted = Vec::new();
        build_pat(0x1234, 3, &mut pat, &pmt, &[1], |_, frame| {
            emitted.push(frame);
        });

        assert_eq!(emitted.len(), 1);
        let data = &emitted[0].data;
        assert_eq!(data[0], 0x00); // pointer_field
        let section = &data[1..];
        assert_eq!(section[0], 0x00); // PAT table_id
        assert_eq!(u16::from_be_bytes([section[3], section[4]]), 0x1234);
        // CRC over entire section including 4-byte CRC must be 0.
        assert_eq!(mpeg2_crc32(section), 0);
        // Program 1 -> PMT PID 0x0100
        assert_eq!(u16::from_be_bytes([section[8], section[9]]), 1);
        assert_eq!(u16::from_be_bytes([section[10], section[11]]) & 0x1fff, 0x0100);
    }

    #[test]
    fn annex_a_string_and_descriptor_length_encoding() {
        assert_eq!(write_annex_a_string(None), vec![0]);
        assert_eq!(write_annex_a_string(Some("")), vec![0]);
        assert_eq!(write_annex_a_string(Some("BBC")), vec![3, b'B', b'B', b'C']);
        // Leading space (<= 0x20) triggers UTF-8 0x15 prefix per tables.c
        assert_eq!(
            write_annex_a_string(Some(" TV")),
            vec![4, 0x15, b' ', b'T', b'V']
        );
        // Non-ASCII triggers UTF-8 0x15 prefix
        assert_eq!(
            write_annex_a_string(Some("Café")),
            vec![6, 0x15, b'C', b'a', b'f', 0xc3, 0xa9]
        );

        assert_eq!(get_descriptor_length_24b(0), 0x80_8000);
        assert_eq!(get_descriptor_length_24b(0x123), 0x80_8223);
    }

    #[test]
    fn build_pmt_with_mpeg4_iod_and_sdt() {
        let mut ts_aac = TsMuxStream {
            pid: 0x0101,
            ..Default::default()
        };
        let mut pes_aac = PesMuxStream {
            i_langs: 1,
            lang: vec![b'e', b'n', b'g', 0x00],
            ..Default::default()
        };
        let fmt_aac = EsFormat {
            codec: VLC_CODEC_MP4A,
            extra: vec![0x12, 0x10],
            ..Default::default()
        };
        fill_pmt_es_params(TsMuxStandard::Dvb, &fmt_aac, &mut ts_aac, &mut pes_aac).unwrap();
        // Force MPEG-4 SL/IOD path (stream_id 0xfa)
        pes_aac.stream_id = 0xfa;

        let mut pmt_streams = [TsMuxStream {
            pid: 0x0100,
            ..Default::default()
        }];
        let mut sdt = SdtPsi {
            ts: TsMuxStream {
                pid: 0x0011,
                ..Default::default()
            },
            netid: 0x0001,
            desc: vec![SdtServiceDesc {
                provider: Some("MediaStrike".to_string()),
                service_name: Some("TestCh".to_string()),
            }],
        };

        let mapped = [PesMappedStream {
            pes: &pes_aac,
            ts: &ts_aac,
            fmt: &fmt_aac,
            mapped_prog: 0,
        }];

        let mut out_pids = Vec::new();
        let mut out_sections = Vec::new();
        build_pmt(
            TsMuxStandard::Dvb,
            1,
            0,
            0x0101,
            Some(&mut sdt),
            &mut pmt_streams,
            &[1],
            &mapped,
            |stream, frame| {
                out_pids.push(stream.pid);
                assert_eq!(mpeg2_crc32(&frame.data[1..]), 0);
                out_sections.push(frame.data);
            },
        );

        assert_eq!(out_pids, vec![0x0100, 0x0011]);
        assert_eq!(out_sections[0][1], 0x02); // PMT table_id
        assert_eq!(out_sections[1][1], 0x42); // SDT actual table_id
    }
}
