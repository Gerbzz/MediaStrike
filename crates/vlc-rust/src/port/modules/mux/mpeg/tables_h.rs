//! Pure-Rust port of `videolan/vlc` `modules/mux/mpeg/tables.h`
//! (and its PSI table construction / elementary-stream parameter mapping contract).
//!
//! Upstream provenance:
//! - Source: `modules/mux/mpeg/tables.h` (~71 LOC)
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later (VideoLAN and VLC authors)

use crate::prelude::*;

/// Maximum number of SDT service descriptors carried by [`SdtPsi`].
pub const MAX_SDT_DESC: usize = 64;

/// Standard MPEG-TS packet length in bytes.
pub const TS_PACKET_SIZE: usize = 188;

/// Extended PES stream ID prefix used by Dirac (`PES_EXTENDED_STREAM_ID`).
pub const PES_EXTENDED_STREAM_ID: i32 = 0xfd;

/// DTS-HD profile constant matching `PROFILE_DTS_HD`.
pub const PROFILE_DTS_HD: i32 = 1;

// Codec FourCC constants referenced by `FillPMTESParams` and `BuildPMT`.
const CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
const CODEC_MP2V: VlcFourcc = VlcFourcc::from_bytes(*b"mp2v");
const CODEC_MP1V: VlcFourcc = VlcFourcc::from_bytes(*b"mp1v");
const CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
const CODEC_VVC: VlcFourcc = VlcFourcc::from_bytes(*b"h266");
const CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
const CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
const CODEC_H263I: VlcFourcc = VlcFourcc::from_bytes(*b"I263");
const CODEC_H263: VlcFourcc = VlcFourcc::from_bytes(*b"h263");
const CODEC_WMV3: VlcFourcc = VlcFourcc::from_bytes(*b"WMV3");
const CODEC_WMV2: VlcFourcc = VlcFourcc::from_bytes(*b"WMV2");
const CODEC_WMV1: VlcFourcc = VlcFourcc::from_bytes(*b"WMV1");
const CODEC_DIV3: VlcFourcc = VlcFourcc::from_bytes(*b"DIV3");
const CODEC_DIV2: VlcFourcc = VlcFourcc::from_bytes(*b"DIV2");
const CODEC_DIV1: VlcFourcc = VlcFourcc::from_bytes(*b"DIV1");
const CODEC_MJPG: VlcFourcc = VlcFourcc::from_bytes(*b"MJPG");
const CODEC_DIRAC: VlcFourcc = VlcFourcc::from_bytes(*b"drac");
const CODEC_JPEG2000: VlcFourcc = VlcFourcc::from_bytes(*b"JP2K");
const CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
const CODEC_MP2: VlcFourcc = VlcFourcc::from_bytes(*b"mp2 ");
const CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");
const CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
const CODEC_DVD_LPCM: VlcFourcc = VlcFourcc::from_bytes(*b"lpcm");
const CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
const CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
const CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
const CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
const CODEC_SPU: VlcFourcc = VlcFourcc::from_bytes(*b"spu ");
const CODEC_SUBT: VlcFourcc = VlcFourcc::from_bytes(*b"subt");
const CODEC_DVBS: VlcFourcc = VlcFourcc::from_bytes(*b"dvbs");
const CODEC_TELETEXT: VlcFourcc = VlcFourcc::from_bytes(*b"telx");

/// Transport stream multiplexing standard (`enum ts_mux_standard`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TsMuxStandard {
    #[default]
    Dvb = 0,
    Atsc = 1,
}

/// Transport stream multiplex state (`tsmux_stream_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TsMuxStream {
    pub pid: u16,
    pub stream_type: u8,
    pub continuity_counter: u8,
    pub discontinuity: bool,
    pub scramble: bool,
}

/// PES multiplex state (`pesmux_stream_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PesMuxStream {
    /// PES stream ID (kept as `i32` for extended stream IDs such as Dirac).
    pub stream_id: i32,
    /// Specific to MPEG-4 in MPEG-2 TS / DVB subtitling page IDs.
    pub es_id: i32,
    /// ISO 639-2T language entries (4 bytes per entry: 3-byte code + audio type).
    pub langs: Vec<[u8; 4]>,
}

/// Elementary stream format subset needed by PSI table generation and ES mapping (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub profile: i32,
    pub video_visible_width: u32,
    pub video_visible_height: u32,
    pub video_frame_rate: u32,
    pub video_frame_rate_base: u32,
    pub audio_rate: u32,
    pub audio_channels: u8,
    pub audio_frame_length: u32,
    pub dvb_sub_id: i32,
    pub extra: Vec<u8>,
}

/// Provider/service name pair for a single program in [`SdtPsi`].
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SdtServiceDesc {
    /// Provider name in UTF-8 (`psz_provider`).
    pub provider: Option<String>,
    /// Program/service name in UTF-8 (`psz_service_name`).
    pub service_name: Option<String>,
}

/// Service Description Table (SDT) PSI configuration (`sdt_psi_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SdtPsi {
    pub ts: TsMuxStream,
    pub net_id: i32,
    pub desc: [SdtServiceDesc; MAX_SDT_DESC],
}

impl Default for SdtPsi {
    fn default() -> Self {
        Self {
            ts: TsMuxStream::default(),
            net_id: 0,
            desc: std::array::from_fn(|_| SdtServiceDesc::default()),
        }
    }
}

/// Stream mapping entry pairing PES, TS, format, and program index (`pes_mapped_stream_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PesMappedStream<'a> {
    pub pes: &'a PesMuxStream,
    pub ts: &'a TsMuxStream,
    pub fmt: &'a EsFormat,
    pub mapped_prog: i32,
}

/// Callback signature equivalent to `PEStoTSCallback`.
pub type PesToTsCallback<'a> = &'a mut dyn FnMut(VlcFrame);

/// Representation of a PSI section (`dvbpsi_psi_section_t`) ready for serialization.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PsiSection {
    pub table_id: u8,
    pub syntax_indicator: bool,
    pub private_indicator: bool,
    pub table_id_extension: u16,
    pub version_number: u8,
    pub current_next: bool,
    pub section_number: u8,
    pub last_section_number: u8,
    pub payload: Vec<u8>,
}

impl PsiSection {
    /// Creates a new PSI section with standard syntax indicator enabled.
    pub fn new(
        table_id: u8,
        table_id_extension: u16,
        version_number: u8,
        current_next: bool,
        payload: Vec<u8>,
    ) -> Self {
        Self {
            table_id,
            syntax_indicator: true,
            private_indicator: false,
            table_id_extension,
            version_number,
            current_next,
            section_number: 0,
            last_section_number: 0,
            payload,
        }
    }

    /// Encodes the PSI section header, payload, and trailing MPEG-2 CRC-32 (if `syntax_indicator` is set).
    pub fn encode(&self) -> VlcResult<Vec<u8>> {
        let header_ext_len = if self.syntax_indicator { 5 } else { 0 };
        let crc_len = if self.syntax_indicator { 4 } else { 0 };
        let section_length = header_ext_len + self.payload.len() + crc_len;
        if section_length > 4093 {
            return Err(VlcError::InvalidArg(format!(
                "PSI section length {section_length} exceeds 4093-byte limit"
            )));
        }

        let mut buf = Vec::with_capacity(3 + section_length);
        buf.push(self.table_id);
        let len_u16 = section_length as u16;
        let flags_hi = (u16::from(self.syntax_indicator) << 15)
            | (u16::from(self.private_indicator) << 14)
            | 0x3000
            | (len_u16 & 0x0fff);
        buf.extend_from_slice(&flags_hi.to_be_bytes());

        if self.syntax_indicator {
            buf.extend_from_slice(&self.table_id_extension.to_be_bytes());
            let ver_cur = 0xc0 | ((self.version_number & 0x1f) << 1) | u8::from(self.current_next);
            buf.push(ver_cur);
            buf.push(self.section_number);
            buf.push(self.last_section_number);
        }

        buf.extend_from_slice(&self.payload);

        if self.syntax_indicator {
            let crc = mpeg2_crc32(&buf);
            buf.extend_from_slice(&crc.to_be_bytes());
        }

        Ok(buf)
    }
}

/// Computes the ISO/IEC 13818-1 MPEG-2 CRC-32 (polynomial `0x04C11DB7`, init `0xFFFFFFFF`).
pub fn mpeg2_crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xffff_ffff;
    for &byte in data {
        crc ^= u32::from(byte) << 24;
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

/// Serializes PSI sections into `VlcFrame` blocks prefixed with a `0x00` pointer field (`WritePSISection`).
pub fn write_psi_section(sections: &[PsiSection]) -> VlcResult<Vec<VlcFrame>> {
    let mut frames = Vec::with_capacity(sections.len());
    for section in sections {
        let encoded = section.encode()?;
        let mut buf = Vec::with_capacity(1 + encoded.len());
        buf.push(0x00);
        buf.extend_from_slice(&encoded);
        let mut frame = VlcFrame::new(buf);
        frame.pts = VLC_TICK_INVALID;
        frame.dts = VLC_TICK_INVALID;
        frame.length = 0;
        frames.push(frame);
    }
    Ok(frames)
}

/// Packetizes PSI section frames into 188-byte MPEG-TS packets and delivers them via `callback` (`PEStoTS`).
fn psi_frames_to_ts<F>(frames: Vec<VlcFrame>, stream: &mut TsMuxStream, callback: &mut F)
where
    F: FnMut(VlcFrame),
{
    let pid = stream.pid & 0x1fff;
    for frame in frames {
        let mut offset = 0usize;
        let mut first = true;
        while offset < frame.data.len() {
            let mut pkt = vec![0xffu8; TS_PACKET_SIZE];
            pkt[0] = 0x47;
            pkt[1] = ((pid >> 8) as u8 & 0x1f) | if first { 0x40 } else { 0x00 };
            pkt[2] = (pid & 0xff) as u8;
            pkt[3] = 0x10 | (stream.continuity_counter & 0x0f);
            stream.continuity_counter = (stream.continuity_counter + 1) & 0x0f;
            if first {
                stream.discontinuity = false;
                first = false;
            }

            let avail = TS_PACKET_SIZE - 4;
            let chunk = (frame.data.len() - offset).min(avail);
            pkt[4..4 + chunk].copy_from_slice(&frame.data[offset..offset + chunk]);
            offset += chunk;

            let mut out = VlcFrame::new(pkt);
            out.pts = frame.pts;
            out.dts = frame.dts;
            callback(out);
        }
    }
}

/// Builds and emits a Program Association Table (PAT) into MPEG-TS packets (`BuildPAT`).
pub fn build_pat<F>(
    ts_id: i32,
    pat_version_number: i32,
    pat: &mut TsMuxStream,
    pmt_streams: &[TsMuxStream],
    program_numbers: &[i32],
    mut callback: F,
) -> VlcResult<()>
where
    F: FnMut(VlcFrame),
{
    if pmt_streams.len() != program_numbers.len() {
        return Err(VlcError::InvalidArg(
            "pmt_streams and program_numbers lengths must match".to_string(),
        ));
    }

    let mut payload = Vec::with_capacity(pmt_streams.len() * 4);
    for (pmt, &prog_num) in pmt_streams.iter().zip(program_numbers.iter()) {
        payload.extend_from_slice(&(prog_num as u16).to_be_bytes());
        let pid_field = 0xe000u16 | (pmt.pid & 0x1fff);
        payload.extend_from_slice(&pid_field.to_be_bytes());
    }

    let section = PsiSection::new(
        0x00,
        ts_id as u16,
        (pat_version_number & 0x1f) as u8,
        true,
        payload,
    );
    let frames = write_psi_section(&[section])?;
    psi_frames_to_ts(frames, pat, &mut callback);
    Ok(())
}

#[derive(Debug, Clone, Copy, Default)]
struct ServiceInfo {
    service_type: u8,
    cat: EsCategory,
    scrambled: bool,
}

fn update_service_type(info: &mut ServiceInfo, ts: &TsMuxStream, fmt: &EsFormat) {
    if ts.scramble {
        info.scrambled = true;
    }

    let mut stype: u8 = 0x00;
    match ts.stream_type {
        0x02 | 0x10 | 0xd1 => stype = 0x01, // Digital television service
        0x1b | 0x24 | 0x33 => stype = 0x16, // Advanced codec SD/HD digital television
        _ => {}
    }

    if stype == 0x01 && fmt.video_visible_height > 468 && fmt.video_visible_width > 720 {
        stype = 0x11;
    } else if stype == 0x16 && fmt.video_visible_height > 468 && fmt.video_visible_width > 720 {
        stype = 0x19;
    }

    if stype != 0x00 {
        if info.cat != EsCategory::Video || stype > info.service_type {
            info.service_type = stype;
            info.cat = EsCategory::Video;
        }
        return;
    }

    if info.cat != EsCategory::Video {
        let audio_type = match ts.stream_type {
            0x03 | 0x04 => 0x02,
            0x06 | 0x0f | 0x81 | 0x83 => 0x0a,
            _ => 0x00,
        };
        if audio_type > info.service_type {
            info.service_type = audio_type;
        }
    }
}

fn write_annex_a_string(out: &mut Vec<u8>, src: Option<&str>) {
    let Some(s) = src.filter(|s| !s.is_empty()) else {
        out.push(0);
        return;
    };
    let bytes = s.as_bytes();
    let is_latin = bytes[0] > 0x20 && bytes.iter().all(|&b| (b & 0x80) == 0);
    if is_latin {
        let len = bytes.len().min(u8::MAX as usize);
        out.push(len as u8);
        out.extend_from_slice(&bytes[..len]);
    } else {
        let len = bytes.len().min((u8::MAX as usize) - 1);
        out.push((1 + len) as u8);
        out.push(0x15); // UTF-8 encoding
        out.extend_from_slice(&bytes[..len]);
    }
}

fn push_descriptor(buf: &mut Vec<u8>, tag: u8, data: &[u8]) {
    let len = data.len().min(u8::MAX as usize);
    buf.push(tag);
    buf.push(len as u8);
    buf.extend_from_slice(&data[..len]);
}

/// Builds and emits Program Map Tables (PMT) and optional SDT into MPEG-TS packets (`BuildPMT`).
#[allow(clippy::too_many_arguments)]
pub fn build_pmt<F>(
    standard: TsMuxStandard,
    ts_id: i32,
    pmt_version_number: i32,
    pcr_pid: i32,
    mut sdt: Option<&mut SdtPsi>,
    pmt_streams: &mut [TsMuxStream],
    program_numbers: &[i32],
    mapped_streams: &[PesMappedStream<'_>],
    mut callback: F,
) -> VlcResult<()>
where
    F: FnMut(VlcFrame),
{
    if pmt_streams.len() != program_numbers.len() {
        return Err(VlcError::InvalidArg(
            "pmt_streams and program_numbers lengths must match".to_string(),
        ));
    }
    if sdt.is_some() && program_numbers.len() > MAX_SDT_DESC {
        return Err(VlcError::InvalidArg(format!(
            "program count {} exceeds MAX_SDT_DESC ({MAX_SDT_DESC})",
            program_numbers.len()
        )));
    }
    for stream in mapped_streams {
        if stream.mapped_prog < 0 || (stream.mapped_prog as usize) >= program_numbers.len() {
            return Err(VlcError::InvalidArg(format!(
                "mapped_prog {} out of bounds for {} programs",
                stream.mapped_prog,
                program_numbers.len()
            )));
        }
    }

    let mut service_infos = vec![ServiceInfo::default(); program_numbers.len()];

    for (prog_idx, (&prog_num, pmt_stream)) in
        program_numbers.iter().zip(pmt_streams.iter_mut()).enumerate()
    {
        let mut payload = Vec::new();
        let pcr_field = 0xe000u16 | ((pcr_pid as u16) & 0x1fff);
        payload.extend_from_slice(&pcr_field.to_be_bytes());
        // program_info_length = 0
        payload.extend_from_slice(&0xf000u16.to_be_bytes());

        for stream in mapped_streams
            .iter()
            .filter(|s| s.mapped_prog as usize == prog_idx)
        {
            let mut es_info = Vec::new();

            if stream.pes.stream_id == 0xfa || stream.pes.stream_id == 0xfb {
                let es_id = stream.pes.es_id as u16;
                push_descriptor(&mut es_info, 0x1f, &es_id.to_be_bytes());
            } else if stream.ts.stream_type == 0xa0 {
                let extra_len = stream.fmt.extra.len().min(502);
                let mut data = Vec::with_capacity(10 + extra_len);
                data.extend_from_slice(&stream.fmt.codec.to_bytes());
                data.extend_from_slice(&(stream.fmt.video_visible_width as u16).to_be_bytes());
                data.extend_from_slice(&(stream.fmt.video_visible_height as u16).to_be_bytes());
                data.extend_from_slice(&(extra_len as u16).to_be_bytes());
                data.extend_from_slice(&stream.fmt.extra[..extra_len]);
                push_descriptor(&mut es_info, 0xa0, &data);
            } else if stream.fmt.codec == CODEC_DIRAC {
                push_descriptor(&mut es_info, 0x05, b"drac");
            } else if stream.fmt.codec == CODEC_DTS {
                let ver = if stream.fmt.profile == PROFILE_DTS_HD {
                    b'H'
                } else if stream.fmt.audio_frame_length.is_power_of_two() {
                    let tz = (stream.fmt.audio_frame_length >> 8).trailing_zeros();
                    let digit = if tz == 0 || tz > 3 { 1 } else { tz };
                    b'0' + (digit as u8)
                } else {
                    b'0'
                };
                push_descriptor(&mut es_info, 0x05, &[b'D', b'T', b'S', ver]);
            } else if stream.fmt.codec == CODEC_A52 {
                push_descriptor(&mut es_info, 0x05, b"AC-3");
                if standard == TsMuxStandard::Atsc {
                    push_descriptor(&mut es_info, 0x81, &[0x00]);
                } else {
                    push_descriptor(&mut es_info, 0x6a, &[0x00]);
                }
            } else if stream.fmt.codec == CODEC_EAC3 {
                push_descriptor(&mut es_info, 0x05, b"EAC3");
                if standard == TsMuxStandard::Atsc {
                    push_descriptor(&mut es_info, 0xcc, &[0x00]);
                } else {
                    push_descriptor(&mut es_info, 0x7a, &[0x00]);
                }
            } else if stream.fmt.codec == CODEC_OPUS {
                push_descriptor(&mut es_info, 0x7f, &[0x80, stream.fmt.audio_channels]);
                push_descriptor(&mut es_info, 0x05, b"Opus");
            } else if stream.fmt.codec == CODEC_TELETEXT {
                if !stream.fmt.extra.is_empty() {
                    push_descriptor(&mut es_info, 0x56, &stream.fmt.extra);
                }
                emit_es_entry(&mut payload, stream.ts.stream_type, stream.ts.pid, &es_info);
                continue;
            } else if stream.fmt.codec == CODEC_DVBS {
                if !stream.fmt.extra.is_empty() {
                    push_descriptor(&mut es_info, 0x59, &stream.fmt.extra);
                } else {
                    let mut sub = [0u8; 8];
                    if let Some(lang) = stream.pes.langs.first() {
                        sub[0..3].copy_from_slice(&lang[0..3]);
                    }
                    sub[3] = 0x10;
                    let comp = (stream.pes.es_id & 0xff) as u16;
                    let anc = ((stream.pes.es_id >> 16) & 0xffff) as u16;
                    sub[4..6].copy_from_slice(&comp.to_be_bytes());
                    sub[6..8].copy_from_slice(&anc.to_be_bytes());
                    push_descriptor(&mut es_info, 0x59, &sub);
                }
                emit_es_entry(&mut payload, stream.ts.stream_type, stream.ts.pid, &es_info);
                continue;
            }

            if !stream.pes.langs.is_empty() {
                let mut lang_bytes = Vec::with_capacity(stream.pes.langs.len() * 4);
                for entry in &stream.pes.langs {
                    lang_bytes.extend_from_slice(entry);
                }
                push_descriptor(&mut es_info, 0x0a, &lang_bytes);
            }

            if stream.ts.scramble && standard == TsMuxStandard::Dvb {
                push_descriptor(&mut es_info, 0x65, &[0x01]);
            }

            if sdt.is_some() {
                update_service_type(&mut service_infos[prog_idx], stream.ts, stream.fmt);
            }

            emit_es_entry(&mut payload, stream.ts.stream_type, stream.ts.pid, &es_info);
        }

        let section = PsiSection::new(
            0x02,
            prog_num as u16,
            (pmt_version_number & 0x1f) as u8,
            true,
            payload,
        );
        let frames = write_psi_section(&[section])?;
        psi_frames_to_ts(frames, pmt_stream, &mut callback);
    }

    if let Some(ref mut sdt_psi) = sdt {
        let mut payload = Vec::new();
        payload.extend_from_slice(&(sdt_psi.net_id as u16).to_be_bytes());
        payload.push(0xff); // reserved_future_use

        for (i, &prog_num) in program_numbers.iter().enumerate() {
            let mut desc_data = Vec::new();
            desc_data.push(service_infos[i].service_type);
            write_annex_a_string(&mut desc_data, sdt_psi.desc[i].provider.as_deref());
            write_annex_a_string(&mut desc_data, sdt_psi.desc[i].service_name.as_deref());

            let mut descriptors_loop = Vec::new();
            push_descriptor(&mut descriptors_loop, 0x48, &desc_data);

            payload.extend_from_slice(&(prog_num as u16).to_be_bytes());
            payload.push(0xfc); // EIT schedule=0, present=0
            let loop_len = (descriptors_loop.len() as u16) & 0x0fff;
            let status_and_len = (4u16 << 13)
                | (u16::from(service_infos[i].scrambled) << 12)
                | loop_len;
            payload.extend_from_slice(&status_and_len.to_be_bytes());
            payload.extend_from_slice(&descriptors_loop);
        }

        let section = PsiSection::new(0x42, ts_id as u16, 1, true, payload);
        let frames = write_psi_section(&[section])?;
        psi_frames_to_ts(frames, &mut sdt_psi.ts, &mut callback);
    }

    Ok(())
}

fn emit_es_entry(payload: &mut Vec<u8>, stream_type: u8, pid: u16, es_info: &[u8]) {
    payload.push(stream_type);
    payload.extend_from_slice(&(0xe000u16 | (pid & 0x1fff)).to_be_bytes());
    let len = (es_info.len() as u16) & 0x0fff;
    payload.extend_from_slice(&(0xf000u16 | len).to_be_bytes());
    payload.extend_from_slice(es_info);
}

fn j2k_is_valid_framerate(num: u32, den: u32) -> bool {
    const VALID: [(u32, u32); 8] = [
        (24000, 1001),
        (24, 1),
        (25, 1),
        (30000, 1001),
        (30, 1),
        (50, 1),
        (60000, 1001),
        (60, 1),
    ];
    VALID.contains(&(num, den))
}

/// Populates MPEG-TS `stream_type` and PES `stream_id`/`es_id` parameters for an elementary stream (`FillPMTESParams`).
pub fn fill_pmt_es_params(
    standard: TsMuxStandard,
    fmt: &EsFormat,
    ts: &mut TsMuxStream,
    pes: &mut PesMuxStream,
) -> VlcResult<()> {
    match fmt.codec {
        // VIDEO
        CODEC_MPGV | CODEC_MP2V | CODEC_MP1V => {
            ts.stream_type = 0x02;
            pes.stream_id = 0xe0;
        }
        CODEC_MP4V => {
            ts.stream_type = 0x10;
            pes.stream_id = 0xe0;
            pes.es_id = i32::from(ts.pid);
        }
        CODEC_VVC => {
            ts.stream_type = 0x33;
            pes.stream_id = 0xe0;
        }
        CODEC_HEVC => {
            ts.stream_type = 0x24;
            pes.stream_id = 0xe0;
        }
        CODEC_H264 => {
            ts.stream_type = 0x1b;
            pes.stream_id = 0xe0;
        }
        CODEC_H263I | CODEC_H263 | CODEC_WMV3 | CODEC_WMV2 | CODEC_WMV1 | CODEC_DIV3
        | CODEC_DIV2 | CODEC_DIV1 | CODEC_MJPG => {
            ts.stream_type = 0xa0;
            pes.stream_id = 0xa0;
        }
        CODEC_DIRAC => {
            pes.stream_id = (PES_EXTENDED_STREAM_ID << 8) | 0x60;
            ts.stream_type = 0xd1;
        }
        CODEC_JPEG2000 => {
            if !j2k_is_valid_framerate(fmt.video_frame_rate, fmt.video_frame_rate_base) {
                return Err(VlcError::InvalidArg(format!(
                    "unsupported JPEG2000 framerate {}/{}",
                    fmt.video_frame_rate, fmt.video_frame_rate_base
                )));
            }
            ts.stream_type = 0x21;
            pes.stream_id = 0xbd;
        }

        // AUDIO
        CODEC_MPGA | CODEC_MP2 | CODEC_MP3 => {
            ts.stream_type = if fmt.audio_rate >= 32_000 { 0x03 } else { 0x04 };
            pes.stream_id = 0xc0;
        }
        CODEC_A52 => {
            pes.stream_id = 0xbd;
            ts.stream_type = match standard {
                TsMuxStandard::Atsc => 0x81,
                TsMuxStandard::Dvb => 0x06,
            };
        }
        CODEC_DVD_LPCM => {
            ts.stream_type = 0x83;
            pes.stream_id = 0xbd;
        }
        CODEC_OPUS => {
            if fmt.audio_channels > 8 {
                return Err(VlcError::InvalidArg(format!(
                    "Opus channel count {} exceeds MPEG-TS limit of 8",
                    fmt.audio_channels
                )));
            }
            ts.stream_type = 0x06;
            pes.stream_id = 0xbd;
        }
        CODEC_EAC3 => {
            pes.stream_id = 0xbd;
            ts.stream_type = match standard {
                TsMuxStandard::Atsc => 0x87,
                TsMuxStandard::Dvb => 0x06,
            };
        }
        CODEC_DTS => {
            if standard == TsMuxStandard::Atsc {
                return Err(VlcError::Unsupported(
                    "DTS is not supported in ATSC TS muxing".to_string(),
                ));
            }
            ts.stream_type = 0x06;
            pes.stream_id = 0xbd;
        }
        CODEC_MP4A => {
            ts.stream_type = 0x0f; // ADTS
            pes.stream_id = 0xc0;
            pes.es_id = i32::from(ts.pid);
        }

        // TEXT / SUBTITLES
        CODEC_SPU => {
            ts.stream_type = 0x82;
            pes.stream_id = 0xbd;
        }
        CODEC_SUBT => {
            ts.stream_type = 0x12;
            pes.stream_id = 0xfa;
            pes.es_id = i32::from(ts.pid);
        }
        CODEC_DVBS => {
            ts.stream_type = 0x06;
            pes.es_id = fmt.dvb_sub_id;
            pes.stream_id = 0xbd;
        }
        CODEC_TELETEXT => {
            ts.stream_type = 0x06;
            pes.stream_id = 0xbd;
        }

        other => {
            return Err(VlcError::Unsupported(format!(
                "unsupported codec {other} for MPEG-TS PMT mapping"
            )));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_sdt_defaults() {
        assert_eq!(MAX_SDT_DESC, 64);
        assert_eq!(TsMuxStandard::Dvb as u32, 0);
        assert_eq!(TsMuxStandard::Atsc as u32, 1);

        let sdt = SdtPsi::default();
        assert_eq!(sdt.desc.len(), MAX_SDT_DESC);
        assert_eq!(sdt.net_id, 0);
        assert!(sdt.desc[0].provider.is_none());
    }

    #[test]
    fn fill_pmt_es_params_mappings_and_errors() {
        let mut ts = TsMuxStream {
            pid: 0x0100,
            ..Default::default()
        };
        let mut pes = PesMuxStream::default();

        let h264 = EsFormat {
            category: EsCategory::Video,
            codec: CODEC_H264,
            ..Default::default()
        };
        fill_pmt_es_params(TsMuxStandard::Dvb, &h264, &mut ts, &mut pes).unwrap();
        assert_eq!(ts.stream_type, 0x1b);
        assert_eq!(pes.stream_id, 0xe0);

        let ac3 = EsFormat {
            category: EsCategory::Audio,
            codec: CODEC_A52,
            ..Default::default()
        };
        fill_pmt_es_params(TsMuxStandard::Atsc, &ac3, &mut ts, &mut pes).unwrap();
        assert_eq!(ts.stream_type, 0x81);
        assert_eq!(pes.stream_id, 0xbd);

        fill_pmt_es_params(TsMuxStandard::Dvb, &ac3, &mut ts, &mut pes).unwrap();
        assert_eq!(ts.stream_type, 0x06);

        let dts = EsFormat {
            category: EsCategory::Audio,
            codec: CODEC_DTS,
            ..Default::default()
        };
        assert!(fill_pmt_es_params(TsMuxStandard::Atsc, &dts, &mut ts, &mut pes).is_err());

        let j2k_bad = EsFormat {
            category: EsCategory::Video,
            codec: CODEC_JPEG2000,
            video_frame_rate: 15,
            video_frame_rate_base: 1,
            ..Default::default()
        };
        assert!(fill_pmt_es_params(TsMuxStandard::Dvb, &j2k_bad, &mut ts, &mut pes).is_err());
    }

    #[test]
    fn build_pat_and_write_psi_section_emit_valid_ts_packet() {
        let mut pat = TsMuxStream {
            pid: 0x0000,
            discontinuity: true,
            ..Default::default()
        };
        let pmt = [TsMuxStream {
            pid: 0x0042,
            ..Default::default()
        }];
        let mut packets = Vec::new();
        build_pat(1, 3, &mut pat, &pmt, &[1], |frame| packets.push(frame)).unwrap();

        assert_eq!(packets.len(), 1);
        let pkt = &packets[0].data;
        assert_eq!(pkt.len(), TS_PACKET_SIZE);
        assert_eq!(pkt[0], 0x47);
        assert_eq!(pkt[1], 0x40); // PUSI set, PID = 0
        assert_eq!(pkt[2], 0x00);
        assert_eq!(pkt[4], 0x00); // PSI pointer field
        assert_eq!(pkt[5], 0x00); // PAT table_id
        assert_eq!(pat.continuity_counter, 1);
        assert!(!pat.discontinuity);
    }

    #[test]
    fn build_pmt_with_sdt_emits_pmt_and_sdt_packets() {
        let mut pmt_streams = [TsMuxStream {
            pid: 0x1000,
            ..Default::default()
        }];
        let mut es_ts = TsMuxStream {
            pid: 0x0101,
            ..Default::default()
        };
        let mut es_pes = PesMuxStream {
            langs: vec![*b"eng\0"],
            ..Default::default()
        };
        let es_fmt = EsFormat {
            category: EsCategory::Video,
            codec: CODEC_HEVC,
            video_visible_width: 1920,
            video_visible_height: 1080,
            ..Default::default()
        };
        fill_pmt_es_params(TsMuxStandard::Dvb, &es_fmt, &mut es_ts, &mut es_pes).unwrap();

        let mapped = [PesMappedStream {
            pes: &es_pes,
            ts: &es_ts,
            fmt: &es_fmt,
            mapped_prog: 0,
        }];
        let mut sdt = SdtPsi {
            ts: TsMuxStream {
                pid: 0x0011,
                ..Default::default()
            },
            net_id: 1,
            ..Default::default()
        };
        sdt.desc[0] = SdtServiceDesc {
            provider: Some("MediaStrike".to_string()),
            service_name: Some("Program 1".to_string()),
        };

        let mut packets = Vec::new();
        build_pmt(
            TsMuxStandard::Dvb,
            1,
            0,
            0x0101,
            Some(&mut sdt),
            &mut pmt_streams,
            &[1],
            &mapped,
            |frame| packets.push(frame),
        )
        .unwrap();

        assert_eq!(packets.len(), 2);
        assert_eq!(packets[0].data[5], 0x02); // PMT table_id
        assert_eq!(packets[1].data[5], 0x42); // SDT table_id
        assert_eq!(pmt_streams[0].continuity_counter, 1);
        assert_eq!(sdt.ts.continuity_counter, 1);
    }
}
