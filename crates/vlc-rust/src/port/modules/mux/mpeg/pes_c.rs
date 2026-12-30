//! Pure-Rust port of `videolan/vlc` `modules/mux/mpeg/pes.c` (and `modules/mux/mpeg/pes.h`).
//!
//! Upstream provenance:
//! - File: `modules/mux/mpeg/pes.c` — PES packetizer used by the MPEG multiplexers
//! - Copyright (C) 2001, 2002 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>, Eric Petit <titer@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// PES stream_id constants from `modules/mux/mpeg/pes.h`.
pub const PES_PROGRAM_STREAM_MAP: u8 = 0xbc;
pub const PES_PRIVATE_STREAM_1: u8 = 0xbd;
pub const PES_PADDING: u8 = 0xbe;
pub const PES_PRIVATE_STREAM_2: u8 = 0xbf;
pub const PES_ECM: u8 = 0xb0;
pub const PES_EMM: u8 = 0xb1;
pub const PES_PROGRAM_STREAM_DIRECTORY: u8 = 0xff;
pub const PES_DSMCC_STREAM: u8 = 0xf2;
pub const PES_ITU_T_H222_1_TYPE_E_STREAM: u8 = 0xf8;
pub const PES_EXTENDED_STREAM_ID: u8 = 0xfd;

/// Maximum bounded PES payload size in bytes (`PES_PAYLOAD_SIZE_MAX`).
pub const PES_PAYLOAD_SIZE_MAX: usize = 65500;

/// Keyframe / I-frame block flag (`BLOCK_FLAG_TYPE_I` / `VLC_FRAME_FLAG_TYPE_I`).
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;

/// Relevant video codec FourCC codes checked by `PESHeader` and `PES_Repack`.
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_MP1V: VlcFourcc = VlcFourcc::from_bytes(*b"mp1v");
pub const VLC_CODEC_MP2V: VlcFourcc = VlcFourcc::from_bytes(*b"mp2v");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const VLC_CODEC_VVC: VlcFourcc = VlcFourcc::from_bytes(*b"h266");

/// 90 kHz MPEG TS/PS timestamp (`ts_90khz_t` from `timestamps.h`).
pub type Ts90Khz = i64;
pub const TS_90KHZ_INVALID: Ts90Khz = -1;

/// Convert a `VlcTick` (1 MHz) delta to 90 kHz units (`TO_SCALE_NZ`).
pub const fn to_scale_nz(tick: VlcTick) -> Ts90Khz {
    ((tick as i128 * 9) / 100) as Ts90Khz
}

/// Convert a 90 kHz timestamp delta to `VlcTick` (1 MHz) (`FROM_SCALE_NZ`).
pub const fn from_scale_nz(ts: Ts90Khz) -> VlcTick {
    ((ts as i128 * 100) / 9) as VlcTick
}

/// Minimal elementary stream format descriptor required by PES packetization (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PesEsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub extra: Vec<u8>,
}

impl PesEsFormat {
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            extra: Vec::new(),
        }
    }

    pub fn with_extra(cat: EsCategory, codec: VlcFourcc, extra: Vec<u8>) -> Self {
        Self { cat, codec, extra }
    }
}

/// MSB-first bit buffer writer mirroring `modules/mux/mpeg/bits.h`.
#[derive(Debug, Clone)]
pub struct BitsBuffer {
    data: Vec<u8>,
    i_data: usize,
    i_mask: u8,
}

impl BitsBuffer {
    pub fn new(size: usize) -> Self {
        let cap = size.max(1);
        Self {
            data: vec![0u8; cap],
            i_data: 0,
            i_mask: 0x80,
        }
    }

    fn will_overflow(&self, count: usize) -> bool {
        if count == 0 {
            return false;
        }
        if self.i_data >= self.data.len() {
            return true;
        }
        let bits_left_in_byte = self.i_mask.trailing_zeros() as isize + 1;
        let leftover = count as isize - bits_left_in_byte;
        let byte_shift = if leftover <= 0 {
            0
        } else {
            ((leftover + 7) / 8) as usize
        };
        self.i_data + byte_shift >= self.data.len()
    }

    pub fn write(&mut self, mut count: usize, bits: u64) {
        if self.will_overflow(count) {
            return;
        }
        while count > 0 {
            count -= 1;
            if ((bits >> count) & 0x01) != 0 {
                self.data[self.i_data] |= self.i_mask;
            } else {
                self.data[self.i_data] &= !self.i_mask;
            }
            self.i_mask >>= 1;
            if self.i_mask == 0 {
                self.i_data += 1;
                self.i_mask = 0x80;
            }
        }
    }

    pub fn align(&mut self) {
        if self.i_mask != 0x80 && self.i_data < self.data.len() {
            self.i_mask = 0x80;
            self.i_data += 1;
            if self.i_data < self.data.len() {
                self.data[self.i_data] = 0x00;
            }
        }
    }

    pub fn len(&self) -> usize {
        self.i_data
    }

    pub fn is_empty(&self) -> bool {
        self.i_data == 0
    }

    pub fn into_bytes(mut self) -> Vec<u8> {
        self.data.truncate(self.i_data);
        self.data
    }
}

/// Write a PES header (`PESHeader` from `modules/mux/mpeg/pes.c`).
///
/// `stream_id` encoding matches upstream VLC:
/// - `0x00..=0xff`: normal `stream_id` per ISO/IEC 13818-1 Table 2-18
/// - `0xfd00..=0xfd7f`: `stream_id_extension = low 7 bits` (`stream_id = PES_EXTENDED_STREAM_ID`)
/// - `0xbd00..=0xbdff`: `private_id = low 8 bits` (`stream_id = PES_PRIVATE_STREAM_1`)
#[allow(clippy::too_many_arguments)]
pub fn pes_header(
    pts: Ts90Khz,
    dts: Ts90Khz,
    es_size: usize,
    fmt: &PesEsFormat,
    stream_id: i32,
    mpeg2: bool,
    data_alignment: bool,
    mut header_size: usize,
) -> VlcResult<Vec<u8>> {
    let mut extra: usize = 0;
    let mut private_id: Option<u8> = None;
    let mut stream_id_extension: u8 = 0;
    let stream_id_byte: u8;

    // HACK for private stream 1 in PS
    if (stream_id >> 8) == PES_PRIVATE_STREAM_1 as i32 {
        let priv_id = (stream_id & 0xff) as u8;
        private_id = Some(priv_id);
        stream_id_byte = PES_PRIVATE_STREAM_1;
        // For PES_PRIVATE_STREAM_1 there is an extra header after the PES header
        // when private_id is present (TS uses 0xbd without private_id).
        extra = 1;
        if (priv_id & 0xf0) == 0x80 {
            extra += 3;
        }
    } else if (stream_id >> 8) == PES_EXTENDED_STREAM_ID as i32 {
        // Extended stream_id per ISO/IEC 13818-1:2000/Amd.2:2003 (7 bits)
        stream_id_extension = (stream_id & 0x7f) as u8;
        stream_id_byte = PES_EXTENDED_STREAM_ID;
    } else {
        stream_id_byte = (stream_id & 0xff) as u8;
    }

    let mut bits = BitsBuffer::new(50usize.max(header_size.saturating_add(24)));

    // Add start code prefix + stream_id
    bits.write(24, 0x01);
    bits.write(8, stream_id_byte as u64);

    match stream_id_byte {
        PES_PROGRAM_STREAM_MAP
        | PES_PADDING
        | PES_PRIVATE_STREAM_2
        | PES_ECM
        | PES_EMM
        | PES_PROGRAM_STREAM_DIRECTORY
        | PES_DSMCC_STREAM
        | PES_ITU_T_H222_1_TYPE_E_STREAM => {
            bits.write(16, es_size as u64);
            bits.align();
            return Ok(bits.into_bytes());
        }
        _ => {}
    }

    if mpeg2 {
        let pts_dts: u8;
        let mut pes_extension_flag = false;

        // Note: upstream VLC checks `pts != dts && (pts != dts || (cat == VIDEO_ES && ...))`,
        // which simplifies identically to `pts > 0 && dts > 0 && pts != dts`.
        if pts > 0 && dts > 0 && pts != dts {
            pts_dts = 0x03;
            if header_size == 0 {
                header_size = 0x0a;
            }
        } else if pts > 0 {
            pts_dts = 0x02;
            if header_size == 0 {
                header_size = 0x05;
            }
        } else {
            pts_dts = 0x00;
        }

        if stream_id_byte == PES_EXTENDED_STREAM_ID {
            pes_extension_flag = true;
            header_size += 2;
        }
        if pes_extension_flag {
            header_size += 1;
        }

        // Unbounded streams are only allowed in TS (not PS) and only for some ES.
        if es_size > PES_PAYLOAD_SIZE_MAX {
            bits.write(16, 0); // size unbounded
        } else {
            bits.write(16, (es_size + extra + 3 + header_size) as u64);
        }

        bits.write(2, 0x02); // mpeg2 id ('10')
        bits.write(2, 0x00); // pes scrambling control
        bits.write(1, 0x00); // pes priority
        bits.write(1, u64::from(data_alignment)); // data alignment indicator
        bits.write(1, 0x00); // copyright
        bits.write(1, 0x00); // original or copy

        bits.write(2, pts_dts as u64); // pts_dts flags
        bits.write(1, 0x00); // escr flag
        bits.write(1, 0x00); // es rate flag
        bits.write(1, 0x00); // dsm trick mode flag
        bits.write(1, 0x00); // additional copy info flag
        bits.write(1, 0x00); // pes crc flag
        bits.write(1, u64::from(pes_extension_flag));
        bits.write(8, header_size as u64);

        // Write PTS (33 bits + marker bits)
        if (pts_dts & 0x02) != 0 {
            let pts_u = pts as u64;
            bits.write(4, pts_dts as u64); // '0010' or '0011'
            bits.write(3, pts_u >> 30);
            bits.write(1, 0x01); // marker
            bits.write(15, pts_u >> 15);
            bits.write(1, 0x01); // marker
            bits.write(15, pts_u);
            bits.write(1, 0x01); // marker
            header_size = header_size.saturating_sub(0x05);
        }

        // Write DTS (33 bits + marker bits)
        if (pts_dts & 0x01) != 0 {
            let dts_u = dts as u64;
            bits.write(4, 0x01); // '0001'
            bits.write(3, dts_u >> 30);
            bits.write(1, 0x01); // marker
            bits.write(15, dts_u >> 15);
            bits.write(1, 0x01); // marker
            bits.write(15, dts_u);
            bits.write(1, 0x01); // marker
            header_size = header_size.saturating_sub(0x05);
        }

        if pes_extension_flag {
            bits.write(1, 0x00); // PES_private_data_flag
            bits.write(1, 0x00); // pack_header_field_flag
            bits.write(1, 0x00); // program_packet_sequence_counter_flag
            bits.write(1, 0x00); // P-STD_buffer_flag
            bits.write(3, 0x07); // reserved
            bits.write(1, 0x01); // PES_extension_flag_2
            if stream_id_byte == PES_EXTENDED_STREAM_ID {
                bits.write(1, 0x01); // marker
                bits.write(7, 0x01); // PES_extension_field_length
                bits.write(1, 0x01); // stream_id_extension_flag
                bits.write(7, stream_id_extension as u64);
                header_size = header_size.saturating_sub(0x02);
            }
            header_size = header_size.saturating_sub(0x01);
        }

        while header_size > 0 {
            bits.write(8, 0xff);
            header_size -= 1;
        }
    } else {
        // MPEG-1 PES header
        let pts_dts: u8;
        if pts > 0 && dts > 0 && (pts != dts || fmt.cat == EsCategory::Video) {
            bits.write(16, (es_size + extra + 10) as u64);
            pts_dts = 0x03;
        } else if pts > 0 {
            bits.write(16, (es_size + extra + 5) as u64);
            pts_dts = 0x02;
        } else {
            bits.write(16, (es_size + extra + 1) as u64);
            pts_dts = 0x00;
        }

        if (pts_dts & 0x02) != 0 {
            let pts_u = pts as u64;
            bits.write(4, pts_dts as u64); // '0010' or '0011'
            bits.write(3, pts_u >> 30);
            bits.write(1, 0x01);
            bits.write(15, pts_u >> 15);
            bits.write(1, 0x01);
            bits.write(15, pts_u);
            bits.write(1, 0x01);
        }
        if (pts_dts & 0x01) != 0 {
            let dts_u = dts as u64;
            bits.write(4, 0x01); // '0001'
            bits.write(3, dts_u >> 30);
            bits.write(1, 0x01);
            bits.write(15, dts_u >> 15);
            bits.write(1, 0x01);
            bits.write(15, dts_u);
            bits.write(1, 0x01);
        }
        if pts_dts == 0 {
            bits.write(8, 0x0f);
        }
    }

    bits.align();
    if stream_id_byte == PES_PRIVATE_STREAM_1 {
        if let Some(priv_id) = private_id {
            bits.write(8, priv_id as u64);
            if (priv_id & 0xf0) == 0x80 {
                bits.write(24, 0); // AC-3 / DTS / LPCM private subheader padding
            }
        }
    }
    bits.align();

    Ok(bits.into_bytes())
}

// --- Self-contained Annex-B repack helpers (mirroring `repack.c` for `EStoPES`) ---

const ANNEXB_STARTCODE4: [u8; 4] = [0x00, 0x00, 0x00, 0x01];

fn find_annexb_startcode(data: &[u8], start: usize) -> Option<usize> {
    if data.len().saturating_sub(start) < 3 {
        return None;
    }
    (start..=data.len() - 3).find(|&i| data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1)
}

struct AnnexBIterator<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> AnnexBIterator<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    /// Returns `(nal_start_offset_in_data, nal_slice)` with startcode stripped.
    fn next_nal(&mut self) -> Option<(usize, &'a [u8])> {
        let sc_pos = find_annexb_startcode(self.data, self.pos)?;
        let mut end = find_annexb_startcode(self.data, sc_pos + 3).unwrap_or(self.data.len());
        while end > sc_pos && self.data[end - 1] == 0 {
            end -= 1;
        }
        self.pos = end;

        // Strip [0] 0 0 1 prefix
        let mut bitflow: u32 = 0;
        let mut cur = sc_pos;
        while cur < end && self.data[cur] <= 1 {
            bitflow = (bitflow << 1) | u32::from(self.data[cur] == 0);
            cur += 1;
            if (bitflow & 0x01) == 0 {
                if (bitflow & 0x06) == 0x06 {
                    return Some((cur, &self.data[cur..end]));
                }
                return None;
            }
        }
        None
    }
}

fn annexb_inject(frame: &mut VlcFrame, extra: &[u8], au: &[u8]) {
    if extra.is_empty() && au.is_empty() {
        return;
    }
    let mut new_data = Vec::with_capacity(au.len() + extra.len() + frame.data.len());
    new_data.extend_from_slice(au);
    new_data.extend_from_slice(extra);
    new_data.extend_from_slice(&frame.data);
    frame.data = new_data;
}

fn pes_repack_vvc(frame: &mut VlcFrame, mut extra: &[u8]) {
    let mut audata: [u8; 7] = [0x00, 0x00, 0x00, 0x01, 0x00, 0xa1, 0x28];
    let mut use_au = true;
    let mut au_current: usize = 0;
    let mut au_payload_byte: u8 = 0;

    let mut iter = AnnexBIterator::new(&frame.data);
    while let Some((nal_off, nal)) = iter.next_nal() {
        if nal.len() < 2 {
            return;
        }
        let nal_type = nal[1] >> 3;
        match nal_type {
            7 | 8 | 9 | 10 | 11 => {
                // IDR_W_RADL, IDR_N_LP, CRA, GDR, RSV_IRAP_11
                if au_payload_byte == 0 {
                    au_payload_byte = 0x80 | 0x08;
                }
                break;
            }
            20 => {
                // H266_NAL_AUD
                use_au = false;
                au_current = nal_off + nal.len();
                if nal.len() >= 3 {
                    au_payload_byte = nal[2];
                }
            }
            14..=16 => {
                // VPS, SPS, PPS
                extra = &[];
            }
            _ => {
                if nal_type < 12 {
                    break;
                }
            }
        }
    }

    if au_payload_byte != 0 {
        audata[6] = au_payload_byte;
    }

    if au_current > 0 && !extra.is_empty() {
        frame.data.drain(..au_current);
        use_au = true;
    }

    let au = if use_au { &audata[..] } else { &[] };
    annexb_inject(frame, extra, au);
}

fn pes_repack_hevc(frame: &mut VlcFrame, mut extra: &[u8]) {
    const AUDATA: [u8; 6] = [0x00, 0x00, 0x00, 0x01, 0x46, 0x01];
    let mut use_au = true;
    let mut au_current: usize = 0;

    let mut iter = AnnexBIterator::new(&frame.data);
    while let Some((nal_off, nal)) = iter.next_nal() {
        if nal.len() < 2 {
            return;
        }
        let nal_type = (nal[0] & 0x7e) >> 1;
        if nal_type < 32 {
            // < HEVC_NAL_VPS
            break;
        }
        match nal_type {
            35 => {
                // HEVC_NAL_AUD
                use_au = false;
                au_current = nal_off + nal.len();
            }
            32..=34 => {
                // VPS, SPS, PPS
                extra = &[];
            }
            _ => {}
        }
    }

    if !extra.is_empty() && au_current > 0 {
        frame.data.drain(..au_current);
        use_au = true;
    }

    let au = if use_au { &AUDATA[..] } else { &[] };
    annexb_inject(frame, extra, au);
}

fn pes_repack_h264(frame: &mut VlcFrame, mut extra: &[u8]) {
    const AUDATA: [u8; 6] = [0x00, 0x00, 0x00, 0x01, 0x09, 0xf0];
    let mut use_au = true;
    let mut au_current: usize = 0;

    let mut iter = AnnexBIterator::new(&frame.data);
    while let Some((nal_off, nal)) = iter.next_nal() {
        if nal.len() < 2 {
            return;
        }
        let nal_type = nal[0] & 0x1f;
        if nal_type < 6 {
            // < H264_NAL_SEI
            break;
        }
        match nal_type {
            9 => {
                // H264_NAL_AU_DELIMITER
                use_au = false;
                au_current = nal_off + nal.len();
            }
            7 | 8 => {
                // H264_NAL_SPS, H264_NAL_PPS
                extra = &[];
            }
            _ => {}
        }
    }

    if !extra.is_empty() && au_current > 0 {
        frame.data.drain(..au_current);
        use_au = true;
    }

    let au = if use_au { &AUDATA[..] } else { &[] };
    annexb_inject(frame, extra, au);
}

fn pes_repack_mp4v(frame: &mut VlcFrame, mut extra: &[u8]) {
    let mut iter = AnnexBIterator::new(&frame.data);
    while let Some((_nal_off, nal)) = iter.next_nal() {
        if nal.len() < 2 {
            return;
        }
        if nal[0] >= 0x30 {
            break;
        }
        if nal[0] >= 0x20 && extra.len() >= 4 && nal[0] == extra[3] {
            extra = &[];
        }
    }
    annexb_inject(frame, extra, &[]);
}

/// Codec-specific Annex-B AUD / parameter-set / VOL repacking (`PES_Repack`).
pub fn pes_repack(codec: VlcFourcc, extra: &[u8], mut frame: VlcFrame) -> VlcFrame {
    let valid_annexb_extra = extra.len() >= 4
        && (extra[..4] == ANNEXB_STARTCODE4 || extra[1..4] == ANNEXB_STARTCODE4[1..]);
    let extra = if valid_annexb_extra { extra } else { &[] };

    if codec == VLC_CODEC_VVC {
        pes_repack_vvc(&mut frame, extra);
    } else if codec == VLC_CODEC_HEVC {
        pes_repack_hevc(&mut frame, extra);
    } else if codec == VLC_CODEC_H264 {
        pes_repack_h264(&mut frame, extra);
    } else if codec == VLC_CODEC_MP4V {
        pes_repack_mp4v(&mut frame, extra);
    }

    frame
}

/// Encapsulate an elementary stream frame into one or more PES packets (`EStoPES`).
///
/// Mirrors `EStoPES` in `modules/mux/mpeg/pes.c`:
/// - If `max_pes_size == 0`, or `fmt.cat != EsCategory::Video` with `max_pes_size > PES_PAYLOAD_SIZE_MAX`,
///   clamps `max_pes_size` to `PES_PAYLOAD_SIZE_MAX`.
/// - Runs Annex-B AUD/xPS/VOL repacking (`pes_repack`), injecting `fmt.extra` on keyframes (`BLOCK_FLAG_TYPE_I`).
/// - Splits payload into packets of up to `max_pes_size` bytes; only the first PES carries PTS/DTS in its header.
/// - Redates all output PES packets by distributing `length / count` across their `dts` and `length` fields.
#[allow(clippy::too_many_arguments)]
pub fn es_to_pes(
    es_frame: VlcFrame,
    fmt: &PesEsFormat,
    stream_id: i32,
    mpeg2: bool,
    data_alignment: bool,
    header_size: usize,
    max_pes_size: usize,
    ts_offset: VlcTick,
) -> VlcResult<Vec<VlcFrame>> {
    // Only video ES may have unbounded length
    let effective_max_pes_size = if max_pes_size == 0
        || (fmt.cat != EsCategory::Video && max_pes_size > PES_PAYLOAD_SIZE_MAX)
    {
        PES_PAYLOAD_SIZE_MAX
    } else {
        max_pes_size
    };

    // AUD Fixing: for MPEG4 video add VOL before I-frames; for H264/HEVC/VVC add AUD/xPS before keyframes.
    let extra_slice = if (es_frame.flags & BLOCK_FLAG_TYPE_I) != 0 {
        fmt.extra.as_slice()
    } else {
        &[]
    };
    let repacked = pes_repack(fmt.codec, extra_slice, es_frame);

    let mut pts: Ts90Khz = if repacked.pts != VLC_TICK_INVALID {
        to_scale_nz(repacked.pts - ts_offset)
    } else {
        0
    };
    let mut dts: Ts90Khz = if repacked.dts != VLC_TICK_INVALID {
        to_scale_nz(repacked.dts - ts_offset)
    } else {
        0
    };

    let orig_pts = repacked.pts;
    let orig_dts = repacked.dts;
    let orig_length = repacked.length;
    let orig_flags = repacked.flags;
    let orig_nb_samples = repacked.nb_samples;
    let payload_all = repacked.data;

    let mut packets = Vec::new();
    let mut offset = 0usize;
    let mut remaining = payload_all.len();

    loop {
        let pes_payload = remaining.min(effective_max_pes_size);
        let hdr = pes_header(
            pts,
            dts,
            pes_payload,
            fmt,
            stream_id,
            mpeg2,
            data_alignment,
            header_size,
        )?;
        // Only the first PES packet carries PTS/DTS in the PES header
        dts = 0;
        pts = 0;

        let mut pkt_data = Vec::with_capacity(hdr.len() + pes_payload);
        pkt_data.extend_from_slice(&hdr);
        if pes_payload > 0 {
            pkt_data.extend_from_slice(&payload_all[offset..offset + pes_payload]);
        }

        let is_first = packets.is_empty();
        let pkt = if is_first {
            VlcFrame {
                data: pkt_data,
                pts: orig_pts,
                dts: orig_dts,
                length: orig_length,
                flags: orig_flags,
                nb_samples: orig_nb_samples,
            }
        } else {
            VlcFrame {
                data: pkt_data,
                pts: 0,
                dts: 0,
                length: 0,
                flags: 0,
                nb_samples: 0,
            }
        };
        packets.push(pkt);

        offset += pes_payload;
        remaining -= pes_payload;
        if remaining == 0 {
            break;
        }
    }

    // Now redate all PES packets
    let pes_count = packets.len() as i64;
    let mut block_dts = packets[0].dts;
    let per_pes_length = packets[0].length / pes_count;
    for pkt in &mut packets {
        pkt.dts = block_dts;
        pkt.length = per_pes_length;
        block_dts += per_pes_length;
    }

    Ok(packets)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pes_header_mpeg2_pts_dts_and_special_stream() {
        let fmt = PesEsFormat::new(EsCategory::Video, VLC_CODEC_MPGV);

        // Special stream without optional PES header (program stream map)
        let psm = pes_header(0, 0, 12, &fmt, PES_PROGRAM_STREAM_MAP as i32, true, false, 0)
            .expect("psm header");
        assert_eq!(psm, vec![0x00, 0x00, 0x01, 0xbc, 0x00, 12]);

        // MPEG-2 video PES with distinct PTS and DTS (90 kHz)
        let pts = 90_000;
        let dts = 87_000;
        let hdr = pes_header(pts, dts, 100, &fmt, 0xe0, true, true, 0).expect("mpeg2 header");
        // Start code 00 00 01 e0, packet_length = 100 + 3 + 10 = 113 (0x0071)
        assert_eq!(&hdr[0..6], &[0x00, 0x00, 0x01, 0xe0, 0x00, 113]);
        // Flags: 0x84 (mpeg2=10, data_alignment=1), pts_dts=11 (0xc0), header_data_length=10
        assert_eq!(hdr[6], 0x84);
        assert_eq!(hdr[7], 0xc0);
        assert_eq!(hdr[8], 0x0a);
        assert_eq!(hdr.len(), 19);
        // Check PTS/DTS marker prefixes ('0011' and '0001')
        assert_eq!(hdr[9] >> 4, 0x03);
        assert_eq!(hdr[14] >> 4, 0x01);
    }

    #[test]
    fn pes_header_private_stream_1_and_extended_stream() {
        let fmt = PesEsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"a52 "));

        // Private stream 1 with AC-3 sub-stream ID 0x80 => 4 extra bytes after PES header
        let hdr = pes_header(90_000, 0, 200, &fmt, 0xbd80, true, false, 0).expect("priv1");
        assert_eq!(&hdr[0..4], &[0x00, 0x00, 0x01, 0xbd]);
        // Length = 200 + 4 (extra) + 3 + 5 (pts) = 212
        assert_eq!(u16::from_be_bytes([hdr[4], hdr[5]]), 212);
        // Last 4 bytes are private_id 0x80 + 3 zero bytes
        assert_eq!(&hdr[hdr.len() - 4..], &[0x80, 0x00, 0x00, 0x00]);

        // Extended stream ID (0xfd01 -> stream_id 0xfd, stream_id_extension 0x01)
        let ext = pes_header(0, 0, 10, &fmt, 0xfd01, true, false, 0).expect("ext");
        assert_eq!(&ext[0..4], &[0x00, 0x00, 0x01, 0xfd]);
        // header_size = 3 (extension byte + 2-byte extension_2)
        assert_eq!(ext[8], 3);
        assert_eq!(ext[ext.len() - 1], 0x81);
    }

    #[test]
    fn es_to_pes_splits_and_redates_packets() {
        let fmt = PesEsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mpga"));
        let mut frame = VlcFrame::new(vec![0xaa; 250]);
        frame.pts = vlc_tick_from_ms(1_000);
        frame.dts = vlc_tick_from_ms(1_000);
        frame.length = vlc_tick_from_ms(30);

        // Split into 100-byte max PES payloads => 3 packets (100, 100, 50)
        let pkts = es_to_pes(frame, &fmt, 0xc0, true, true, 0, 100, 0).expect("es_to_pes");
        assert_eq!(pkts.len(), 3);

        // First packet has PTS header (14 bytes) + 100 payload; subsequent have 9-byte header + payload
        assert_eq!(pkts[0].data.len(), 14 + 100);
        assert_eq!(pkts[1].data.len(), 9 + 100);
        assert_eq!(pkts[2].data.len(), 9 + 50);

        // Redated timestamps: 30ms / 3 = 10ms per packet
        let step = vlc_tick_from_ms(10);
        assert_eq!(pkts[0].dts, vlc_tick_from_ms(1_000));
        assert_eq!(pkts[0].length, step);
        assert_eq!(pkts[1].dts, vlc_tick_from_ms(1_000) + step);
        assert_eq!(pkts[1].length, step);
        assert_eq!(pkts[2].dts, vlc_tick_from_ms(1_000) + 2 * step);
        assert_eq!(pkts[2].length, step);
    }

    #[test]
    fn es_to_pes_unbounded_video_and_h264_repack() {
        let sps_pps = vec![0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0x00, 0x1e];
        let fmt = PesEsFormat::with_extra(EsCategory::Video, VLC_CODEC_H264, sps_pps.clone());

        // Keyframe with a single IDR slice NAL and length > PES_PAYLOAD_SIZE_MAX
        let mut payload = vec![0x00, 0x00, 0x00, 0x01, 0x65, 0x88];
        payload.resize(PES_PAYLOAD_SIZE_MAX + 64, 0x55);
        let mut frame = VlcFrame::new(payload);
        frame.flags = BLOCK_FLAG_TYPE_I;
        frame.pts = vlc_tick_from_ms(500);

        let pkts = es_to_pes(frame, &fmt, 0xe0, true, false, 0, usize::MAX, 0).expect("unbounded");
        assert_eq!(pkts.len(), 1);
        // Unbounded PES writes packet_length == 0
        assert_eq!(&pkts[0].data[4..6], &[0x00, 0x00]);
        // Repacked payload begins with H.264 AUD (00 00 00 01 09 f0) then injected SPS/PPS
        let hdr_len = 14;
        assert_eq!(&pkts[0].data[hdr_len..hdr_len + 6], &[0x00, 0x00, 0x00, 0x01, 0x09, 0xf0]);
        assert_eq!(
            &pkts[0].data[hdr_len + 6..hdr_len + 6 + sps_pps.len()],
            sps_pps.as_slice()
        );
    }
}
