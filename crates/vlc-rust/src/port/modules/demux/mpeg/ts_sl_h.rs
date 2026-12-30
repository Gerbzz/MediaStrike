//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_sl.h` —
//! MPEG-4 SL (Sync Layer) / FMC handling for the MPEG-TS demuxer.
//!
//! Upstream source: `videolan/vlc` (`modules/demux/mpeg/ts_sl.h`, Copyright (C) 2014-2016 VideoLAN Authors).
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later (matching upstream VLC provenance).

use crate::prelude::*;

/// Maximum number of ES descriptors carried per IOD/OD descriptor (`ES_DESCRIPTOR_COUNT`).
pub const ES_DESCRIPTOR_COUNT: usize = 255;

/// ISO/IEC 14496-1 SL config descriptor flags (`sl_config_flags`).
pub const USE_ACCESS_UNIT_START_FLAG: u8 = 1 << 7;
pub const USE_ACCESS_UNIT_END_FLAG: u8 = 1 << 6;
pub const USE_RANDOM_ACCESS_POINT_FLAG: u8 = 1 << 5;
pub const HAS_RANDOM_ACCESS_UNITS_ONLY_FLAG: u8 = 1 << 4;
pub const USE_PADDING_FLAG: u8 = 1 << 3;
pub const USE_TIMESTAMPS_FLAG: u8 = 1 << 2;
pub const USE_IDLE_FLAG: u8 = 1 << 1;
pub const USE_DURATION_FLAG: u8 = 1;

/// ISO/IEC 14496-1 stream types handled by `SetupISO14496LogicalStream`.
pub const ISO14496_STREAM_TYPE_OBJECT: u8 = 0x01;
pub const ISO14496_STREAM_TYPE_VISUAL: u8 = 0x04;
pub const ISO14496_STREAM_TYPE_AUDIO: u8 = 0x05;

/// ISO/IEC 14496-1 object type indications.
pub const ISO14496_OBJECT_TYPE_SYSTEM_A: u8 = 0x01;
pub const ISO14496_OBJECT_TYPE_SUBTITLE: u8 = 0x0B;
pub const ISO14496_OBJECT_TYPE_MPEG4_VISUAL: u8 = 0x20;
pub const ISO14496_OBJECT_TYPE_H264: u8 = 0x21;
pub const ISO14496_OBJECT_TYPE_MPEG4_AUDIO: u8 = 0x40;
pub const ISO14496_OBJECT_TYPE_MPEG2_VIDEO_MIN: u8 = 0x60;
pub const ISO14496_OBJECT_TYPE_MPEG2_VIDEO_MAX: u8 = 0x65;
pub const ISO14496_OBJECT_TYPE_MPEG2_AAC_MAIN: u8 = 0x66;
pub const ISO14496_OBJECT_TYPE_MPEG2_AAC_LC: u8 = 0x67;
pub const ISO14496_OBJECT_TYPE_MPEG2_AAC_SSR: u8 = 0x68;
pub const ISO14496_OBJECT_TYPE_MPEG2_AUDIO: u8 = 0x69;
pub const ISO14496_OBJECT_TYPE_MPEG1_VIDEO: u8 = 0x6A;
pub const ISO14496_OBJECT_TYPE_MPEG1_AUDIO: u8 = 0x6B;
pub const ISO14496_OBJECT_TYPE_JPEG: u8 = 0x6C;

/// SL packetized PES stream IDs (`0xFA` and `0xFB`, matching `(stream_id & 0xFE) == 0xFA`).
pub const SL_PES_STREAM_ID_MASK: u8 = 0xFE;
pub const SL_PES_STREAM_ID_BASE: u8 = 0xFA;

/// VLC FourCC codecs mapped by `SetupISO14496LogicalStream`.
pub const VLC_CODEC_SUBT: VlcFourcc = VlcFourcc::from_bytes(*b"subt");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_JPEG: VlcFourcc = VlcFourcc::from_bytes(*b"JPEG");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");

const OD_TAG_OBJECT_DESCR: u8 = 0x01;
const OD_TAG_ES_DESCR: u8 = 0x03;
const OD_TAG_DEC_CONFIG_DESCR: u8 = 0x04;
const OD_TAG_DEC_SPECIFIC_DESCR: u8 = 0x05;
const OD_TAG_SL_DESCR: u8 = 0x06;

const OD_CMD_OBJECT_DESCR_UPDATE: u8 = 0x01;
const OD_CMD_OBJECT_DESCR_REMOVE: u8 = 0x02;

const SL_PREDEFINED_CUSTOM: u8 = 0x00;
const SL_PREDEFINED_NULL: u8 = 0x01;
const SL_PREDEFINED_MP4: u8 = 0x02;

/// Decoder configuration descriptor (`decoder_config_descriptor_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct decoder_config_descriptor_t {
    pub i_objectTypeIndication: u8,
    pub i_streamType: u8,
    pub extra: Vec<u8>,
}

/// Sync Layer configuration descriptor (`sl_config_descriptor_t`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct sl_config_descriptor_t {
    pub i_timestamp_resolution: u32,
    pub i_OCR_resolution: u32,
    pub i_flags: u8,
    pub i_timestamp_length: u8,
    pub i_OCR_length: u8,
    pub i_AU_length: u8,
    pub i_instant_bitrate_length: u8,
    pub i_degradation_priority_length: u8,
    pub i_AU_seqnum_length: u8,
    pub i_packet_seqnum_length: u8,
    pub i_timescale: u32,
    pub i_accessunit_duration: u16,
    pub i_compositionunit_duration: u16,
    pub i_startdecoding_timestamp: u64,
    pub i_startcomposition_timestamp: u64,
}

/// MPEG-4 elementary stream descriptor (`es_mpeg4_descriptor_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct es_mpeg4_descriptor_t {
    pub b_ok: bool,
    pub i_es_id: u16,
    pub psz_url: Option<String>,
    pub dec_descr: decoder_config_descriptor_t,
    pub sl_descr: sl_config_descriptor_t,
}

/// Parsed SL packet header (`sl_header_data`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct sl_header_data {
    pub i_size: usize,
    pub b_au_start: bool,
    pub b_au_end: bool,
    pub i_dts: VlcTick,
    pub i_pts: VlcTick,
}

/// Object Descriptor carrying up to `ES_DESCRIPTOR_COUNT` ES descriptors (`od_descriptor_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct od_descriptor_t {
    pub i_ID: u16,
    pub psz_url: Option<String>,
    pub es_descr: Vec<es_mpeg4_descriptor_t>,
}

/// Collection of active Object Descriptors for a PMT (`od_descriptors_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct od_descriptors_t {
    pub i_version: i32,
    pub objects: Vec<od_descriptor_t>,
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct es_format_t {
    pub i_cat: EsCategory,
    pub i_codec: VlcFourcc,
    pub i_id: i32,
    pub i_group: i32,
    pub b_packetized: bool,
    pub extra: Vec<u8>,
}

impl es_format_t {
    /// Initializes an `es_format_t` (`es_format_Init`).
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            i_cat: cat,
            i_codec: codec,
            i_id: -1,
            i_group: 0,
            b_packetized: false,
            extra: Vec::new(),
        }
    }

    /// Updates category and codec while preserving stream identifiers (`es_format_Change`).
    pub fn change(&mut self, cat: EsCategory, codec: VlcFourcc) {
        self.i_cat = cat;
        self.i_codec = codec;
    }

    /// Resets format state (`es_format_Clean`).
    pub fn clean(&mut self) {
        *self = Self::default();
    }

    /// Compares whether two elementary stream formats are compatible (`es_format_IsSimilar`).
    pub fn is_similar(&self, other: &Self) -> bool {
        self.i_cat == other.i_cat
            && self.i_codec == other.i_codec
            && self.extra == other.extra
    }
}

/// Elementary stream node within a TS PMT (`ts_es_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ts_es_t {
    pub fmt: es_format_t,
    pub id: Option<usize>,
    pub i_sl_es_id: u16,
}

/// Program Map Table context (`ts_pmt_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ts_pmt_t {
    pub i_version: i32,
    pub i_number: i32,
    pub iod: Option<od_descriptor_t>,
    pub od: od_descriptors_t,
    pub e_streams: Vec<ts_es_t>,
}

/// Transport stream elementary stream wrapper (`ts_stream_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ts_stream_t {
    pub es: ts_es_t,
    pub i_stream_type: u8,
}

/// Demuxer state visible to SL section/stream handlers (`demux_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct demux_t {
    pub i_pmt_es: usize,
    pub program_all: bool,
    pub filters_updated: bool,
    pub active_es_ids: Vec<usize>,
    pub next_es_id: usize,
    pub logs: Vec<String>,
}

impl Default for demux_t {
    fn default() -> Self {
        Self {
            i_pmt_es: 0,
            program_all: false,
            filters_updated: false,
            active_es_ids: Vec::new(),
            next_es_id: 1,
            logs: Vec::new(),
        }
    }
}

impl demux_t {
    fn es_out_add(&mut self) -> usize {
        let id = self.next_es_id;
        self.next_es_id = self.next_es_id.saturating_add(1);
        self.active_es_ids.push(id);
        id
    }

    fn es_out_del(&mut self, id: usize) -> bool {
        if let Some(pos) = self.active_es_ids.iter().position(|&x| x == id) {
            self.active_es_ids.swap_remove(pos);
            true
        } else {
            false
        }
    }
}

/// Looks up an MPEG-4 ES descriptor by `i_es_id` across the PMT's IOD and OD tables
/// (`GetMPEG4DescByEsId`).
pub fn GetMPEG4DescByEsId(pmt: &ts_pmt_t, i_es_id: u16) -> Option<&es_mpeg4_descriptor_t> {
    if let Some(iod) = &pmt.iod {
        for es_descr in iod.es_descr.iter().take(ES_DESCRIPTOR_COUNT) {
            if es_descr.i_es_id == i_es_id && es_descr.b_ok {
                return Some(es_descr);
            }
        }
    }
    for od in &pmt.od.objects {
        for es_descr in od.es_descr.iter().take(ES_DESCRIPTOR_COUNT) {
            if es_descr.i_es_id == i_es_id && es_descr.b_ok {
                return Some(es_descr);
            }
        }
    }
    None
}

/// Maps an ISO/IEC 14496-1 `decoder_config_descriptor_t` onto a VLC `es_format_t`
/// (`SetupISO14496LogicalStream`).
pub fn SetupISO14496LogicalStream(
    demux: &mut demux_t,
    dcd: &decoder_config_descriptor_t,
    fmt: &mut es_format_t,
) -> bool {
    demux.logs.push(format!(
        "     - IOD objecttype: {:x} streamtype:{:x}",
        dcd.i_objectTypeIndication, dcd.i_streamType
    ));

    match dcd.i_streamType {
        ISO14496_STREAM_TYPE_VISUAL => match dcd.i_objectTypeIndication {
            ISO14496_OBJECT_TYPE_SUBTITLE => fmt.change(EsCategory::Spu, VLC_CODEC_SUBT),
            ISO14496_OBJECT_TYPE_MPEG4_VISUAL => fmt.change(EsCategory::Video, VLC_CODEC_MP4V),
            ISO14496_OBJECT_TYPE_H264 => fmt.change(EsCategory::Video, VLC_CODEC_H264),
            ISO14496_OBJECT_TYPE_MPEG2_VIDEO_MIN..=ISO14496_OBJECT_TYPE_MPEG2_VIDEO_MAX
            | ISO14496_OBJECT_TYPE_MPEG1_VIDEO => fmt.change(EsCategory::Video, VLC_CODEC_MPGV),
            ISO14496_OBJECT_TYPE_JPEG => fmt.change(EsCategory::Video, VLC_CODEC_JPEG),
            _ => {}
        },
        ISO14496_STREAM_TYPE_AUDIO => match dcd.i_objectTypeIndication {
            ISO14496_OBJECT_TYPE_MPEG4_AUDIO
            | ISO14496_OBJECT_TYPE_MPEG2_AAC_MAIN
            | ISO14496_OBJECT_TYPE_MPEG2_AAC_LC
            | ISO14496_OBJECT_TYPE_MPEG2_AAC_SSR => fmt.change(EsCategory::Audio, VLC_CODEC_MP4A),
            ISO14496_OBJECT_TYPE_MPEG2_AUDIO | ISO14496_OBJECT_TYPE_MPEG1_AUDIO => {
                fmt.change(EsCategory::Audio, VLC_CODEC_MPGA)
            }
            _ => {}
        },
        _ => {}
    }

    if fmt.i_cat != EsCategory::Unknown {
        let extra_len = dcd.extra.len().min(i32::MAX as usize);
        if extra_len > 0 {
            fmt.extra = dcd.extra[..extra_len].to_vec();
        } else {
            fmt.extra.clear();
        }
    }

    true
}

/// Processes Object Descriptor SL sections carried in MPEG-TS table sections
/// (`SLPackets_Section_Handler`).
pub fn SLPackets_Section_Handler(
    demux: &mut demux_t,
    _section_data: &[u8],
    payload_data: &[u8],
    pmt: &mut ts_pmt_t,
    sl_es_id: u16,
) {
    let sl_descr = match GetMPEG4DescByEsId(pmt, sl_es_id) {
        Some(desc)
            if desc.dec_descr.i_objectTypeIndication == ISO14496_OBJECT_TYPE_SYSTEM_A
                && desc.dec_descr.i_streamType == ISO14496_STREAM_TYPE_OBJECT =>
        {
            desc.sl_descr
        }
        _ => return,
    };

    let header = decode_sl_header(payload_data, &sl_descr);
    let cmd_slice = payload_data.get(header.i_size..).unwrap_or(&[]);
    decode_od_command(&mut pmt.od, cmd_slice);

    let mut changed = false;
    for od in &pmt.od.objects {
        for mpeg4_desc in od.es_descr.iter().take(ES_DESCRIPTOR_COUNT) {
            if !mpeg4_desc.b_ok {
                continue;
            }
            let Some(es) = pmt
                .e_streams
                .iter_mut()
                .find(|e| e.i_sl_es_id == mpeg4_desc.i_es_id)
            else {
                continue;
            };

            let mut fmt = es_format_t::init(EsCategory::Unknown, VlcFourcc::default());
            if SetupISO14496LogicalStream(demux, &mpeg4_desc.dec_descr, &mut fmt)
                && !fmt.is_similar(&es.fmt)
            {
                fmt.i_id = es.fmt.i_id;
                fmt.i_group = es.fmt.i_group;
                fmt.b_packetized = true;
                es.fmt = fmt;

                if let Some(old_id) = es.id.take() {
                    if demux.es_out_del(old_id) && demux.i_pmt_es > 0 {
                        demux.i_pmt_es -= 1;
                    }
                }
                let new_id = demux.es_out_add();
                es.id = Some(new_id);
                demux.i_pmt_es += 1;
                changed = true;
            } else {
                fmt.clean();
            }
        }
    }

    if changed {
        demux.filters_updated = true;
    }
}

/// Internal context for SL stream access-unit reassembly (`SL_stream_processor_context_t`).
#[derive(Debug, Clone, Default)]
pub struct SL_stream_processor_context_t {
    pub au_fragments: Vec<VlcFrame>,
    pub sl_es_id: u16,
}

/// Stream processor assembling Sync Layer packets into complete Access Units (`ts_stream_processor_t`).
#[derive(Debug, Clone)]
pub struct ts_stream_processor_t {
    ctx: SL_stream_processor_context_t,
}

impl ts_stream_processor_t {
    /// Pushes an SL PES payload block and returns a reassembled Access Unit when complete
    /// (`SL_stream_processor_Push`).
    pub fn push(
        &mut self,
        i_stream_id: u8,
        mut block: VlcFrame,
        pmt: &ts_pmt_t,
    ) -> Option<VlcFrame> {
        if (i_stream_id & SL_PES_STREAM_ID_MASK) != SL_PES_STREAM_ID_BASE {
            return None;
        }

        let desc = GetMPEG4DescByEsId(pmt, self.ctx.sl_es_id)?;
        let header = decode_sl_header(&block.data, &desc.sl_descr);
        let strip = header.i_size.min(block.data.len());
        block.data.drain(..strip);

        if header.i_dts != VLC_TICK_INVALID {
            block.dts = header.i_dts;
        }
        if header.i_pts != VLC_TICK_INVALID {
            block.pts = header.i_pts;
        }

        if header.b_au_start && !self.ctx.au_fragments.is_empty() {
            self.ctx.au_fragments.clear();
        }
        self.ctx.au_fragments.push(block);

        if header.b_au_end && !self.ctx.au_fragments.is_empty() {
            Some(gather_frames(&mut self.ctx.au_fragments))
        } else {
            None
        }
    }

    /// Discards buffered incomplete access-unit fragments (`SL_stream_processor_Reset`).
    pub fn reset(&mut self) {
        self.ctx.au_fragments.clear();
    }

    /// Releases the stream processor and any buffered fragments (`SL_stream_processor_Delete`).
    pub fn delete(mut self) {
        self.ctx.au_fragments.clear();
    }

    /// Returns the number of currently buffered AU fragments.
    pub fn buffered_fragment_count(&self) -> usize {
        self.ctx.au_fragments.len()
    }
}

/// Creates a new SL stream processor for `stream` (`SL_stream_processor_New`).
pub fn SL_stream_processor_New(stream: &ts_stream_t) -> ts_stream_processor_t {
    ts_stream_processor_t {
        ctx: SL_stream_processor_context_t {
            au_fragments: Vec::new(),
            sl_es_id: stream.es.i_sl_es_id,
        },
    }
}

fn gather_frames(fragments: &mut Vec<VlcFrame>) -> VlcFrame {
    let total_len: usize = fragments.iter().map(|f| f.data.len()).sum();
    let first = &fragments[0];
    let mut gathered = VlcFrame::new(Vec::with_capacity(total_len));
    gathered.pts = first.pts;
    gathered.dts = first.dts;
    gathered.length = fragments.iter().map(|f| f.length).sum();
    gathered.flags = first.flags;
    gathered.nb_samples = fragments.iter().map(|f| f.nb_samples).sum();

    for frag in fragments.drain(..) {
        gathered.data.extend_from_slice(&frag.data);
    }
    gathered
}

struct BitReader<'a> {
    data: &'a [u8],
    bit_pos: usize,
    error: bool,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            bit_pos: 0,
            error: false,
        }
    }

    fn total_bits(&self) -> usize {
        self.data.len().saturating_mul(8)
    }

    fn read1(&mut self) -> bool {
        self.read(1) != 0
    }

    fn skip(&mut self, bits: u8) {
        let bits = bits as usize;
        if self.bit_pos.saturating_add(bits) > self.total_bits() {
            self.bit_pos = self.total_bits();
            self.error = true;
        } else {
            self.bit_pos += bits;
        }
    }

    fn read(&mut self, bits: u8) -> u64 {
        let count = bits as usize;
        if count == 0 {
            return 0;
        }
        if count > 64 || self.bit_pos.saturating_add(count) > self.total_bits() {
            self.bit_pos = self.total_bits();
            self.error = true;
            return 0;
        }

        let mut val = 0u64;
        for _ in 0..count {
            let byte = self.data[self.bit_pos >> 3];
            let shift = 7 - (self.bit_pos & 7);
            let bit = ((byte >> shift) & 1) as u64;
            val = (val << 1) | bit;
            self.bit_pos += 1;
        }
        val
    }
}

/// Decodes an ISO/IEC 14496-1 Sync Layer packet header (`DecodeSLHeader`).
pub fn decode_sl_header(data: &[u8], sl: &sl_config_descriptor_t) -> sl_header_data {
    let mut ret = sl_header_data::default();
    let mut reader = BitReader::new(data);

    let mut b_has_ocr = false;
    let mut b_is_idle = false;
    let mut b_has_padding = false;
    let mut i_padding = 0u8;

    if (sl.i_flags & USE_ACCESS_UNIT_START_FLAG) != 0 {
        ret.b_au_start = reader.read1();
    }
    if (sl.i_flags & USE_ACCESS_UNIT_END_FLAG) != 0 {
        ret.b_au_end = reader.read1();
    }
    if sl.i_OCR_length > 0 {
        b_has_ocr = reader.read1();
    }
    if (sl.i_flags & USE_IDLE_FLAG) != 0 {
        b_is_idle = reader.read1();
    }
    if (sl.i_flags & USE_PADDING_FLAG) != 0 {
        b_has_padding = reader.read1();
    }

    if !ret.b_au_start && !ret.b_au_end {
        ret.b_au_start = true;
        ret.b_au_end = true;
    }

    if b_has_padding {
        i_padding = reader.read(3) as u8;
    }

    if !b_is_idle && (!b_has_padding || i_padding == 0) {
        reader.skip(sl.i_packet_seqnum_length);

        if sl.i_degradation_priority_length > 0 && reader.read1() {
            reader.skip(sl.i_degradation_priority_length);
        }

        if b_has_ocr {
            reader.skip(sl.i_OCR_length);
        }

        if ret.b_au_start {
            if (sl.i_flags & USE_RANDOM_ACCESS_POINT_FLAG) != 0 {
                let _ = reader.read1();
            }

            reader.skip(sl.i_AU_seqnum_length);

            let (has_dts, has_cts) = if (sl.i_flags & USE_TIMESTAMPS_FLAG) != 0 {
                (reader.read1(), reader.read1())
            } else {
                (false, false)
            };

            let has_instant_bitrate = if sl.i_instant_bitrate_length > 0 {
                reader.read1()
            } else {
                false
            };

            for (present, target) in [
                (has_dts, &mut ret.i_dts),
                (has_cts, &mut ret.i_pts),
            ] {
                if !present {
                    continue;
                }
                let raw = reader.read(sl.i_timestamp_length);
                if sl.i_timestamp_resolution > 0 {
                    let ticks = (raw as i128 * CLOCK_FREQ as i128)
                        / sl.i_timestamp_resolution as i128;
                    *target = VLC_TICK_0.saturating_add(ticks as VlcTick);
                }
            }

            reader.skip(sl.i_AU_length);

            if has_instant_bitrate {
                reader.skip(sl.i_instant_bitrate_length);
            }
        }
    }

    if (b_has_padding && i_padding == 0) || reader.error {
        ret.i_size = data.len();
    } else {
        ret.i_size = reader.bit_pos.div_ceil(8).min(data.len());
    }

    ret
}

fn od_descriptor_length(cursor: &mut &[u8]) -> usize {
    let mut len = 0usize;
    let max_bytes = cursor.len().min(4);
    for _ in 0..max_bytes {
        let b = cursor[0];
        *cursor = &cursor[1..];
        len = (len << 7) | (b & 0x7F) as usize;
        if (b & 0x80) == 0 {
            break;
        }
    }
    len.min(cursor.len())
}

fn od_get_bytes(cursor: &mut &[u8], count: usize) -> Option<u32> {
    if cursor.len() < count {
        return None;
    }
    let mut val = 0u32;
    for &b in &cursor[..count] {
        val = (val << 8) | b as u32;
    }
    *cursor = &cursor[count..];
    Some(val)
}

fn od_get_url(cursor: &mut &[u8]) -> Option<String> {
    let len = od_get_bytes(cursor, 1)? as usize;
    let actual = len.min(cursor.len());
    let s = String::from_utf8_lossy(&cursor[..actual]).into_owned();
    *cursor = &cursor[actual..];
    Some(s)
}

fn parse_sl_config_descriptor(mut data: &[u8], sl_out: &mut sl_config_descriptor_t) -> bool {
    let mut sl = *sl_out;
    let Some(predefined) = od_get_bytes(&mut data, 1) else {
        return false;
    };

    match predefined as u8 {
        SL_PREDEFINED_CUSTOM => {
            if data.len() < 15 {
                return false;
            }
            sl.i_flags = od_get_bytes(&mut data, 1).unwrap_or(0) as u8;
            sl.i_timestamp_resolution = od_get_bytes(&mut data, 4).unwrap_or(0);
            sl.i_OCR_resolution = od_get_bytes(&mut data, 4).unwrap_or(0);
            sl.i_timestamp_length = od_get_bytes(&mut data, 1).unwrap_or(0) as u8;
            if sl.i_timestamp_length > 64 {
                return false;
            }
            sl.i_OCR_length = od_get_bytes(&mut data, 1).unwrap_or(0) as u8;
            if sl.i_OCR_length > 64 {
                return false;
            }
            sl.i_AU_length = od_get_bytes(&mut data, 1).unwrap_or(0) as u8;
            if sl.i_AU_length > 32 {
                return false;
            }
            sl.i_instant_bitrate_length = od_get_bytes(&mut data, 1).unwrap_or(0) as u8;
            if sl.i_instant_bitrate_length > 64 {
                return false;
            }
            let i16_val = od_get_bytes(&mut data, 2).unwrap_or(0) as u16;
            sl.i_degradation_priority_length = (i16_val >> 12) as u8;
            sl.i_AU_seqnum_length = ((i16_val >> 7) & 0x1F) as u8;
            if sl.i_AU_seqnum_length > 16 {
                return false;
            }
            sl.i_packet_seqnum_length = ((i16_val >> 2) & 0x1F) as u8;
            if sl.i_packet_seqnum_length > 16 {
                return false;
            }
        }
        SL_PREDEFINED_NULL => {
            sl = sl_config_descriptor_t {
                i_timestamp_resolution: 1000,
                i_timestamp_length: 32,
                ..Default::default()
            };
        }
        SL_PREDEFINED_MP4 => {
            sl = sl_config_descriptor_t {
                i_flags: USE_TIMESTAMPS_FLAG,
                ..Default::default()
            };
        }
        _ => return false,
    }

    if (sl.i_flags & USE_DURATION_FLAG) != 0 {
        if data.len() < 8 {
            return false;
        }
        sl.i_timescale = od_get_bytes(&mut data, 4).unwrap_or(0);
        sl.i_accessunit_duration = od_get_bytes(&mut data, 2).unwrap_or(0) as u16;
        sl.i_compositionunit_duration = od_get_bytes(&mut data, 2).unwrap_or(0) as u16;
    }

    if (sl.i_flags & USE_TIMESTAMPS_FLAG) == 0 {
        let mut reader = BitReader::new(data);
        sl.i_startdecoding_timestamp = reader.read(sl.i_timestamp_length);
        sl.i_startcomposition_timestamp = reader.read(sl.i_timestamp_length);
    }

    *sl_out = sl;
    true
}

fn parse_decoder_config_descriptor(
    mut data: &[u8],
    dec_out: &mut decoder_config_descriptor_t,
) -> bool {
    if data.len() < 13 {
        return false;
    }
    dec_out.i_objectTypeIndication = od_get_bytes(&mut data, 1).unwrap_or(0) as u8;
    let flags = od_get_bytes(&mut data, 1).unwrap_or(0) as u8;
    dec_out.i_streamType = flags >> 2;
    let _ = od_get_bytes(&mut data, 3); // bufferSizeDB
    let _ = od_get_bytes(&mut data, 4); // maxBitrate
    let _ = od_get_bytes(&mut data, 4); // avgBitrate

    while !data.is_empty() {
        let Some(tag) = od_get_bytes(&mut data, 1).map(|v| v as u8) else {
            break;
        };
        let len = od_descriptor_length(&mut data);
        if data.len() < len {
            break;
        }
        let body = &data[..len];
        data = &data[len..];
        if tag == OD_TAG_DEC_SPECIFIC_DESCR {
            dec_out.extra = body.to_vec();
            break;
        }
    }
    true
}

fn parse_es_descriptor(mut data: &[u8], es_out: &mut es_mpeg4_descriptor_t) -> bool {
    if data.len() < 3 {
        return false;
    }
    es_out.i_es_id = od_get_bytes(&mut data, 2).unwrap_or(0) as u16;
    let flags = od_get_bytes(&mut data, 1).unwrap_or(0) as u8;

    if ((flags >> 7) & 0x01) != 0 {
        if od_get_bytes(&mut data, 2).is_none() {
            return false;
        }
    }
    if ((flags >> 6) & 0x01) != 0 {
        es_out.psz_url = od_get_url(&mut data);
    }
    if ((flags >> 5) & 0x01) != 0 {
        if od_get_bytes(&mut data, 2).is_none() {
            return false;
        }
    }

    let mut has_dec = false;
    while !data.is_empty() {
        let Some(tag) = od_get_bytes(&mut data, 1).map(|v| v as u8) else {
            break;
        };
        let len = od_descriptor_length(&mut data);
        if data.len() < len {
            break;
        }
        let body = &data[..len];
        data = &data[len..];
        match tag {
            OD_TAG_DEC_CONFIG_DESCR => {
                has_dec = parse_decoder_config_descriptor(body, &mut es_out.dec_descr);
            }
            OD_TAG_SL_DESCR => {
                let _ = parse_sl_config_descriptor(body, &mut es_out.sl_descr);
            }
            _ => {}
        }
    }

    es_out.b_ok = has_dec || es_out.psz_url.is_some();
    es_out.b_ok
}

fn parse_object_descriptor(mut data: &[u8]) -> Option<od_descriptor_t> {
    if data.len() < 2 {
        return None;
    }
    let raw_id = od_get_bytes(&mut data, 2)? as u16;
    let mut od = od_descriptor_t {
        i_ID: raw_id >> 6,
        psz_url: None,
        es_descr: Vec::new(),
    };
    let url_flag = ((raw_id >> 5) & 0x01) != 0;
    if url_flag {
        od.psz_url = od_get_url(&mut data);
        return Some(od);
    }

    while !data.is_empty() && od.es_descr.len() < ES_DESCRIPTOR_COUNT {
        let Some(tag) = od_get_bytes(&mut data, 1).map(|v| v as u8) else {
            break;
        };
        let len = od_descriptor_length(&mut data);
        if data.len() < len {
            break;
        }
        let body = &data[..len];
        data = &data[len..];
        if tag == OD_TAG_ES_DESCR {
            let mut es_descr = es_mpeg4_descriptor_t::default();
            if parse_es_descriptor(body, &mut es_descr) {
                od.es_descr.push(es_descr);
            }
        }
    }
    Some(od)
}

/// Decodes ISO/IEC 14496-1 Object Descriptor commands (`DecodeODCommand`).
pub fn decode_od_command(ods: &mut od_descriptors_t, mut data: &[u8]) {
    while !data.is_empty() {
        let Some(tag) = od_get_bytes(&mut data, 1).map(|v| v as u8) else {
            break;
        };
        let len = od_descriptor_length(&mut data);
        if len == 0 || len > data.len() {
            break;
        }
        let mut cmd_data = &data[..len];
        data = &data[len..];

        match tag {
            OD_CMD_OBJECT_DESCR_UPDATE => {
                while !cmd_data.is_empty() {
                    let Some(sub_tag) = od_get_bytes(&mut cmd_data, 1).map(|v| v as u8) else {
                        break;
                    };
                    let sub_len = od_descriptor_length(&mut cmd_data);
                    if sub_len > cmd_data.len() {
                        break;
                    }
                    let sub_body = &cmd_data[..sub_len];
                    cmd_data = &cmd_data[sub_len..];
                    if sub_tag == OD_TAG_OBJECT_DESCR {
                        if let Some(od) = parse_object_descriptor(sub_body) {
                            match ods.objects.binary_search_by_key(&od.i_ID, |o| o.i_ID) {
                                Ok(idx) => ods.objects[idx] = od,
                                Err(idx) => ods.objects.insert(idx, od),
                            }
                        }
                    }
                }
            }
            OD_CMD_OBJECT_DESCR_REMOVE => {
                let mut reader = BitReader::new(cmd_data);
                let count = (cmd_data.len() * 8) / 10;
                for _ in 0..count {
                    let id = reader.read(10) as u16;
                    if let Ok(idx) = ods.objects.binary_search_by_key(&id, |o| o.i_ID) {
                        ods.objects.remove(idx);
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_mpeg4_desc_searches_iod_then_od() {
        let mut pmt = ts_pmt_t::default();
        pmt.iod = Some(od_descriptor_t {
            i_ID: 1,
            psz_url: None,
            es_descr: vec![
                es_mpeg4_descriptor_t {
                    b_ok: false,
                    i_es_id: 10,
                    ..Default::default()
                },
                es_mpeg4_descriptor_t {
                    b_ok: true,
                    i_es_id: 11,
                    ..Default::default()
                },
            ],
        });
        pmt.od.objects.push(od_descriptor_t {
            i_ID: 2,
            psz_url: None,
            es_descr: vec![es_mpeg4_descriptor_t {
                b_ok: true,
                i_es_id: 42,
                ..Default::default()
            }],
        });

        assert!(GetMPEG4DescByEsId(&pmt, 10).is_none());
        assert_eq!(GetMPEG4DescByEsId(&pmt, 11).unwrap().i_es_id, 11);
        assert_eq!(GetMPEG4DescByEsId(&pmt, 42).unwrap().i_es_id, 42);
    }

    #[test]
    fn setup_iso14496_logical_stream_maps_codecs_and_extra() {
        let mut demux = demux_t::default();
        let mut fmt = es_format_t::default();
        let dcd = decoder_config_descriptor_t {
            i_objectTypeIndication: ISO14496_OBJECT_TYPE_H264,
            i_streamType: ISO14496_STREAM_TYPE_VISUAL,
            extra: vec![0x01, 0x64, 0x00, 0x1F],
        };

        assert!(SetupISO14496LogicalStream(&mut demux, &dcd, &mut fmt));
        assert_eq!(fmt.i_cat, EsCategory::Video);
        assert_eq!(fmt.i_codec, VLC_CODEC_H264);
        assert_eq!(fmt.extra, vec![0x01, 0x64, 0x00, 0x1F]);

        let mut audio_fmt = es_format_t::default();
        let audio_dcd = decoder_config_descriptor_t {
            i_objectTypeIndication: ISO14496_OBJECT_TYPE_MPEG4_AUDIO,
            i_streamType: ISO14496_STREAM_TYPE_AUDIO,
            extra: vec![0x12, 0x10],
        };
        assert!(SetupISO14496LogicalStream(&mut demux, &audio_dcd, &mut audio_fmt));
        assert_eq!(audio_fmt.i_cat, EsCategory::Audio);
        assert_eq!(audio_fmt.i_codec, VLC_CODEC_MP4A);
        assert_eq!(audio_fmt.extra, vec![0x12, 0x10]);
    }

    #[test]
    fn sl_stream_processor_assembles_au_and_strips_header() {
        let mut pmt = ts_pmt_t::default();
        pmt.iod = Some(od_descriptor_t {
            i_ID: 1,
            psz_url: None,
            es_descr: vec![es_mpeg4_descriptor_t {
                b_ok: true,
                i_es_id: 7,
                dec_descr: decoder_config_descriptor_t::default(),
                sl_descr: sl_config_descriptor_t {
                    i_flags: USE_ACCESS_UNIT_START_FLAG
                        | USE_ACCESS_UNIT_END_FLAG
                        | USE_TIMESTAMPS_FLAG,
                    i_timestamp_resolution: 90_000,
                    i_timestamp_length: 8,
                    ..Default::default()
                },
                psz_url: None,
            }],
        });

        let stream = ts_stream_t {
            es: ts_es_t {
                i_sl_es_id: 7,
                ..Default::default()
            },
            i_stream_type: 0x12,
        };

        let mut proc = SL_stream_processor_New(&stream);

        // Wrong stream ID is dropped.
        assert!(proc.push(0xE0, VlcFrame::new(vec![0xAA]), &pmt).is_none());

        // Packet 1: AU start=1, end=0, has_dts=0, has_cts=1, CTS=90 (1ms at 90kHz -> 1000 ticks + VLC_TICK_0)
        // Bits (4 + 8 = 12 bits -> 2 bytes): 1 (start), 0 (end), 0 (dts), 1 (cts), 0101_1010 (90) = 0x95, 0xA0
        let pkt1 = VlcFrame::new(vec![0x95, 0xA0, 0xDE, 0xAD]);
        assert!(proc.push(0xFA, pkt1, &pmt).is_none());
        assert_eq!(proc.buffered_fragment_count(), 1);

        // Packet 2: AU start=0, end=1 -> bits: 0, 1 -> 0100_0000 = 0x40 (1 byte header)
        let pkt2 = VlcFrame::new(vec![0x40, 0xBE, 0xEF]);
        let assembled = proc.push(0xFB, pkt2, &pmt).expect("complete AU");
        assert_eq!(proc.buffered_fragment_count(), 0);
        assert_eq!(assembled.data, vec![0xDE, 0xAD, 0xBE, 0xEF]);
        assert_eq!(assembled.pts, VLC_TICK_0 + 1_000);
        proc.delete();
    }

    #[test]
    fn sl_section_handler_updates_od_and_reconfigures_es() {
        let mut demux = demux_t::default();
        let mut pmt = ts_pmt_t::default();
        pmt.iod = Some(od_descriptor_t {
            i_ID: 1,
            psz_url: None,
            es_descr: vec![es_mpeg4_descriptor_t {
                b_ok: true,
                i_es_id: 1,
                dec_descr: decoder_config_descriptor_t {
                    i_objectTypeIndication: ISO14496_OBJECT_TYPE_SYSTEM_A,
                    i_streamType: ISO14496_STREAM_TYPE_OBJECT,
                    extra: Vec::new(),
                },
                sl_descr: sl_config_descriptor_t::default(),
                psz_url: None,
            }],
        });
        pmt.e_streams.push(ts_es_t {
            fmt: es_format_t::init(EsCategory::Unknown, VlcFourcc::default()),
            id: None,
            i_sl_es_id: 3,
        });

        // Build SL header (0 flags => 0 bytes) + OD Update Command containing:
        // ObjectDescr(tag=0x01, len=22): id=2 (0x0080), ESDescr(tag=0x03, len=18): es_id=3, flags=0,
        // DecConfigDescr(tag=0x04, len=13): obj=0x21 (H264), streamType=(0x04<<2)|1=0x11, 11 zero bytes.
        let payload = [
            0x01, 24, // OD Update Command, len 24
            0x01, 22, // ObjectDescr, len 22
            0x00, 0x80, // OD_ID = 2 (<< 6), url_flag = 0
            0x03, 18, // ESDescr, len 18
            0x00, 0x03, 0x00, // es_id = 3, flags = 0
            0x04, 13, // DecConfigDescr, len 13
            0x21, 0x11, // H264, VisualStream (0x04 << 2)
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ];

        SLPackets_Section_Handler(&mut demux, &[], &payload, &mut pmt, 1);

        assert!(demux.filters_updated);
        assert_eq!(demux.i_pmt_es, 1);
        assert_eq!(pmt.e_streams[0].fmt.i_cat, EsCategory::Video);
        assert_eq!(pmt.e_streams[0].fmt.i_codec, VLC_CODEC_H264);
        assert!(pmt.e_streams[0].fmt.b_packetized);
        assert!(pmt.e_streams[0].id.is_some());
    }
}
