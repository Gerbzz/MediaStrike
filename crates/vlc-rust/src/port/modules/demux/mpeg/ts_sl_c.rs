//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_sl.c` —
//! MPEG-4 SL (Sync Layer) / FMC handling for the MPEG-TS demuxer.
//!
//! Upstream source: `modules/demux/mpeg/ts_sl.c` (and accompanying declarations
//! in `ts_sl.h`, `ts_streams.h`, `ts_streams_private.h`, and `mpeg4_iod.h`).
//! Copyright (C) 2014-2016 VideoLAN Authors.
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later.

use crate::prelude::*;

/// Maximum number of ES descriptors carried inside an OD/IOD descriptor
/// (`ES_DESCRIPTOR_COUNT` in `mpeg4_iod.h`).
pub const ES_DESCRIPTOR_COUNT: usize = 255;

/// MPEG-4 Systems Object Descriptor stream type (`streamType == 0x01`).
pub const ISO14496_STREAM_TYPE_OBJECT: u8 = 0x01;
/// MPEG-4 Visual stream type (`streamType == 0x04`).
pub const ISO14496_STREAM_TYPE_VISUAL: u8 = 0x04;
/// MPEG-4 Audio stream type (`streamType == 0x05`).
pub const ISO14496_STREAM_TYPE_AUDIO: u8 = 0x05;

/// MPEG-4 Systems Object Descriptor `objectTypeIndication` (`0x01`).
pub const ISO14496_OTI_SYSTEMS_OD: u8 = 0x01;

/// PES stream_id base for ISO 14496-1 SL-packetized (`0xFA`) and FlexMux (`0xFB`) streams.
pub const PES_STREAM_ID_SL_MASK: u8 = 0xFE;
pub const PES_STREAM_ID_SL_BASE: u8 = 0xFA;

/// VLC FourCC codec constants used by `setup_iso14496_logical_stream`.
pub const VLC_CODEC_UNKNOWN: VlcFourcc = VlcFourcc::from_bytes(*b"undf");
pub const VLC_CODEC_SUBT: VlcFourcc = VlcFourcc::from_bytes(*b"subt");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_JPEG: VlcFourcc = VlcFourcc::from_bytes(*b"jpeg");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");

/// ISO 14496-1 SLConfigDescriptor flags (`sl_config_flags`).
pub mod sl_config_flags {
    pub const USE_ACCESS_UNIT_START_FLAG: u8 = 1 << 7;
    pub const USE_ACCESS_UNIT_END_FLAG: u8 = 1 << 6;
    pub const USE_RANDOM_ACCESS_POINT_FLAG: u8 = 1 << 5;
    pub const HAS_RANDOM_ACCESS_UNITS_ONLY_FLAG: u8 = 1 << 4;
    pub const USE_PADDING_FLAG: u8 = 1 << 3;
    pub const USE_TIMESTAMPS_FLAG: u8 = 1 << 2;
    pub const USE_IDLE_FLAG: u8 = 1 << 1;
    pub const USE_DURATION_FLAG: u8 = 1;
}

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

/// SL packet configuration descriptor (`sl_config_descriptor_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SlConfigDescriptor {
    pub timestamp_resolution: u32,
    pub ocr_resolution: u32,
    pub flags: u8,
    pub timestamp_length: u8,
    pub ocr_length: u8,
    pub au_length: u8,
    pub instant_bitrate_length: u8,
    pub degradation_priority_length: u8,
    pub au_seqnum_length: u8,
    pub packet_seqnum_length: u8,
    pub timescale: u32,
    pub accessunit_duration: u16,
    pub compositionunit_duration: u16,
    pub startdecoding_timestamp: u64,
    pub startcomposition_timestamp: u64,
}

/// Decoded SL packet header (`sl_header_data`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SlHeaderData {
    pub size: usize,
    pub au_start: bool,
    pub au_end: bool,
    pub dts: VlcTick,
    pub pts: VlcTick,
}

/// ISO 14496-1 DecoderConfigDescriptor (`decoder_config_descriptor_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DecoderConfigDescriptor {
    pub object_type_indication: u8,
    pub stream_type: u8,
    pub extra: Vec<u8>,
}

/// MPEG-4 ES Descriptor (`es_mpeg4_descriptor_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EsMpeg4Descriptor {
    pub ok: bool,
    pub es_id: u16,
    pub url: Option<String>,
    pub dec_descr: DecoderConfigDescriptor,
    pub sl_descr: SlConfigDescriptor,
}

/// MPEG-4 Object Descriptor / Initial Object Descriptor (`od_descriptor_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OdDescriptor {
    pub id: u16,
    pub url: Option<String>,
    pub es_descr: Vec<EsMpeg4Descriptor>,
}

/// Collection of active Object Descriptors for a PMT (`od_descriptors_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OdDescriptors {
    pub version: i32,
    pub objects: Vec<OdDescriptor>,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub packetized: bool,
    pub extra: Vec<u8>,
}

impl EsFormat {
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            id: -1,
            group: -1,
            packetized: false,
            extra: Vec::new(),
        }
    }

    pub fn change(&mut self, cat: EsCategory, codec: VlcFourcc) {
        self.cat = cat;
        self.codec = codec;
        self.extra.clear();
    }

    pub fn is_similar(&self, other: &Self) -> bool {
        self.cat == other.cat && self.codec == other.codec && self.extra == other.extra
    }
}

/// MPEG-TS elementary stream descriptor (`ts_es_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TsEs {
    pub fmt: EsFormat,
    pub es_out_id: Option<u64>,
    pub sl_es_id: u16,
}

/// Program selection policy (`demux_sys_t::seltype`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TsProgramSelType {
    #[default]
    AutoDefault,
    List,
    All,
}

/// MPEG-TS Program Map Table state (`ts_pmt_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TsPmt {
    pub iod: Option<OdDescriptor>,
    pub od: OdDescriptors,
    pub es_streams: Vec<TsEs>,
}

/// Registered ES output entry tracked by `TsDemuxContext`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsOutEntry {
    pub id: u64,
    pub fmt: EsFormat,
}

/// Demuxer state needed by `sl_packets_section_handler` (`demux_t` / `demux_sys_t`).
#[derive(Debug, Clone, Default)]
pub struct TsDemuxContext {
    pub pmt_es_count: usize,
    pub seltype: TsProgramSelType,
    pub pes_filters_updated: bool,
    pub pes_filters_all: bool,
    next_es_out_id: u64,
    pub active_es_out: Vec<EsOutEntry>,
}

impl TsDemuxContext {
    pub fn new(seltype: TsProgramSelType) -> Self {
        Self {
            pmt_es_count: 0,
            seltype,
            pes_filters_updated: false,
            pes_filters_all: false,
            next_es_out_id: 1,
            active_es_out: Vec::new(),
        }
    }

    pub fn es_out_add(&mut self, fmt: &EsFormat) -> Option<u64> {
        let id = self.next_es_out_id;
        self.next_es_out_id = self.next_es_out_id.saturating_add(1);
        self.active_es_out.push(EsOutEntry {
            id,
            fmt: fmt.clone(),
        });
        Some(id)
    }

    pub fn es_out_del(&mut self, id: u64) {
        self.active_es_out.retain(|entry| entry.id != id);
    }

    pub fn update_pes_filters(&mut self, all: bool) {
        self.pes_filters_updated = true;
        self.pes_filters_all = all;
    }
}

/// Safe MSB-first bit reader mirroring VLC `bs_t`.
struct BitReader<'a> {
    data: &'a [u8],
    bit_pos: usize,
    overread: bool,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            bit_pos: 0,
            overread: false,
        }
    }

    fn total_bits(&self) -> usize {
        self.data.len().saturating_mul(8)
    }

    fn read1(&mut self) -> u8 {
        if self.bit_pos >= self.total_bits() {
            self.overread = true;
            return 0;
        }
        let byte = self.data[self.bit_pos / 8];
        let shift = 7 - (self.bit_pos % 8);
        self.bit_pos += 1;
        (byte >> shift) & 1
    }

    fn read(&mut self, count: u8) -> u64 {
        let mut val = 0u64;
        for _ in 0..count {
            val = (val << 1) | u64::from(self.read1());
        }
        val
    }

    fn skip(&mut self, count: u8) {
        if count == 0 {
            return;
        }
        self.bit_pos = self.bit_pos.saturating_add(usize::from(count));
        if self.bit_pos > self.total_bits() {
            self.overread = true;
        }
    }

    fn pos(&self) -> usize {
        self.bit_pos
    }

    fn error(&self) -> bool {
        self.overread
    }
}

/// Look up an active MPEG-4 ES descriptor by `es_id` in the PMT's IOD or OD table
/// (`GetMPEG4DescByEsId` in `ts_sl.c`).
pub fn get_mpeg4_desc_by_es_id(pmt: &TsPmt, es_id: u16) -> Option<&EsMpeg4Descriptor> {
    if let Some(iod) = &pmt.iod {
        for es_descr in iod.es_descr.iter().take(ES_DESCRIPTOR_COUNT) {
            if es_descr.es_id == es_id && es_descr.ok {
                return Some(es_descr);
            }
        }
    }
    for od in &pmt.od.objects {
        for es_descr in od.es_descr.iter().take(ES_DESCRIPTOR_COUNT) {
            if es_descr.es_id == es_id && es_descr.ok {
                return Some(es_descr);
            }
        }
    }
    None
}

fn get_pmt_es_by_sl_es_id_mut(pmt: &mut TsPmt, sl_es_id: u16) -> Option<&mut TsEs> {
    pmt.es_streams
        .iter_mut()
        .find(|es| es.sl_es_id == sl_es_id)
}

/// Configure a VLC `EsFormat` from an ISO 14496-1 `DecoderConfigDescriptor`
/// (`SetupISO14496LogicalStream` in `ts_sl.c`).
pub fn setup_iso14496_logical_stream(
    dcd: &DecoderConfigDescriptor,
    fmt: &mut EsFormat,
) -> bool {
    if dcd.stream_type == ISO14496_STREAM_TYPE_VISUAL {
        match dcd.object_type_indication {
            0x0B => fmt.change(EsCategory::Spu, VLC_CODEC_SUBT),
            0x20 => fmt.change(EsCategory::Video, VLC_CODEC_MP4V),
            0x21 => fmt.change(EsCategory::Video, VLC_CODEC_H264),
            0x60..=0x65 | 0x6A => fmt.change(EsCategory::Video, VLC_CODEC_MPGV),
            0x6C => fmt.change(EsCategory::Video, VLC_CODEC_JPEG),
            _ => {}
        }
    } else if dcd.stream_type == ISO14496_STREAM_TYPE_AUDIO {
        match dcd.object_type_indication {
            0x40 | 0x66..=0x68 => fmt.change(EsCategory::Audio, VLC_CODEC_MP4A),
            0x69 | 0x6B => fmt.change(EsCategory::Audio, VLC_CODEC_MPGA),
            _ => {}
        }
    }

    if fmt.cat != EsCategory::Unknown {
        let extra_len = dcd.extra.len().min(i32::MAX as usize);
        if extra_len > 0 {
            fmt.extra = dcd.extra[..extra_len].to_vec();
        }
    }

    true
}

/// Parse an MPEG-4 Sync Layer (SL) packet header according to `sl_config_descriptor_t`
/// (`DecodeSLHeader` in `mpeg4_iod.c`, invoked by `ts_sl.c`).
pub fn decode_sl_header(data: &[u8], sl: &SlConfigDescriptor) -> SlHeaderData {
    let mut ret = SlHeaderData::default();
    let mut s = BitReader::new(data);

    let mut has_ocr = false;
    let mut is_idle = false;
    let mut has_padding = false;
    let mut padding: u8 = 0;

    if (sl.flags & sl_config_flags::USE_ACCESS_UNIT_START_FLAG) != 0 {
        ret.au_start = s.read1() != 0;
    }
    if (sl.flags & sl_config_flags::USE_ACCESS_UNIT_END_FLAG) != 0 {
        ret.au_end = s.read1() != 0;
    }
    if sl.ocr_length > 0 {
        has_ocr = s.read1() != 0;
    }
    if (sl.flags & sl_config_flags::USE_IDLE_FLAG) != 0 {
        is_idle = s.read1() != 0;
    }
    if (sl.flags & sl_config_flags::USE_PADDING_FLAG) != 0 {
        has_padding = s.read1() != 0;
    }

    if !ret.au_end && !ret.au_start {
        ret.au_end = true;
        ret.au_start = true;
    }

    if has_padding {
        padding = s.read(3) as u8;
    }

    if !is_idle && (!has_padding || padding == 0) {
        let mut has_dts = false;
        let mut has_cts = false;
        let mut has_instant_bitrate = false;

        s.skip(sl.packet_seqnum_length);

        if sl.degradation_priority_length > 0 && s.read1() != 0 {
            s.skip(sl.degradation_priority_length);
        }

        if has_ocr {
            s.skip(sl.ocr_length);
        }

        if ret.au_start {
            if (sl.flags & sl_config_flags::USE_RANDOM_ACCESS_POINT_FLAG) != 0 {
                let _ = s.read1();
            }

            s.skip(sl.au_seqnum_length);

            if (sl.flags & sl_config_flags::USE_TIMESTAMPS_FLAG) != 0 {
                has_dts = s.read1() != 0;
                has_cts = s.read1() != 0;
            }

            if sl.instant_bitrate_length > 0 {
                has_instant_bitrate = s.read1() != 0;
            }

            for (present, target) in [(has_dts, &mut ret.dts), (has_cts, &mut ret.pts)] {
                if !present {
                    continue;
                }
                let first_bits = sl.timestamp_length.min(32);
                let mut raw = s.read(first_bits);
                if sl.timestamp_length > 32 {
                    let rem_bits = (sl.timestamp_length - 32).max(1);
                    raw = (raw << rem_bits) | s.read(rem_bits);
                }
                if sl.timestamp_resolution > 0 {
                    let ticks = (i128::from(raw) * i128::from(CLOCK_FREQ))
                        / i128::from(sl.timestamp_resolution);
                    *target = VLC_TICK_0.saturating_add(ticks as VlcTick);
                }
            }

            s.skip(sl.au_length);

            if has_instant_bitrate {
                s.skip(sl.instant_bitrate_length);
            }
        }
    }

    if (has_padding && padding == 0) || s.error() {
        ret.size = data.len();
    } else {
        ret.size = s.pos().div_ceil(8);
    }

    ret
}

fn od_descriptor_length(data: &mut &[u8]) -> usize {
    let mut b = 0x80u8;
    let mut len = 0usize;
    let max_bytes = data.len().min(4);
    for _ in 0..max_bytes {
        if (b & 0x80) == 0 {
            break;
        }
        b = data[0];
        *data = &data[1..];
        len = (len << 7) + usize::from(b & 0x7F);
    }
    len.min(data.len())
}

fn od_get_bytes(data: &mut &[u8], count: usize) -> u64 {
    let take = count.min(data.len());
    let mut res = 0u64;
    for &byte in &data[..take] {
        res = (res << 8) | u64::from(byte);
    }
    *data = &data[take..];
    res
}

fn od_get_url(data: &mut &[u8]) -> String {
    let len = (od_get_bytes(data, 1) as usize).min(data.len());
    let url = String::from_utf8_lossy(&data[..len]).into_owned();
    *data = &data[len..];
    url
}

fn od_read_sl_desc(mut data: &[u8], sl_descr: &mut SlConfigDescriptor) -> bool {
    let mut sl = sl_descr.clone();
    let predefined = od_get_bytes(&mut data, 1) as u8;
    match predefined {
        SL_PREDEFINED_CUSTOM => {
            if data.len() < 15 {
                return false;
            }
            sl.flags = od_get_bytes(&mut data, 1) as u8;
            sl.timestamp_resolution = od_get_bytes(&mut data, 4) as u32;
            sl.ocr_resolution = od_get_bytes(&mut data, 4) as u32;
            sl.timestamp_length = od_get_bytes(&mut data, 1) as u8;
            if sl.timestamp_length > 64 {
                return false;
            }
            sl.ocr_length = od_get_bytes(&mut data, 1) as u8;
            if sl.ocr_length > 64 {
                return false;
            }
            sl.au_length = od_get_bytes(&mut data, 1) as u8;
            if sl.au_length > 32 {
                return false;
            }
            sl.instant_bitrate_length = od_get_bytes(&mut data, 1) as u8;
            if sl.instant_bitrate_length > 64 {
                return false;
            }
            let i16_val = od_get_bytes(&mut data, 2) as u16;
            sl.degradation_priority_length = (i16_val >> 12) as u8;
            sl.au_seqnum_length = ((i16_val >> 7) & 0x1F) as u8;
            if sl.au_seqnum_length > 16 {
                return false;
            }
            sl.packet_seqnum_length = ((i16_val >> 2) & 0x1F) as u8;
            if sl.packet_seqnum_length > 16 {
                return false;
            }
        }
        SL_PREDEFINED_NULL => {
            sl = SlConfigDescriptor {
                timestamp_resolution: 1000,
                timestamp_length: 32,
                ..SlConfigDescriptor::default()
            };
        }
        SL_PREDEFINED_MP4 => {
            sl = SlConfigDescriptor {
                flags: sl_config_flags::USE_TIMESTAMPS_FLAG,
                ..SlConfigDescriptor::default()
            };
        }
        _ => return false,
    }

    if (sl.flags & sl_config_flags::USE_DURATION_FLAG) != 0 {
        if data.len() < 8 {
            return false;
        }
        sl.timescale = od_get_bytes(&mut data, 4) as u32;
        sl.accessunit_duration = od_get_bytes(&mut data, 2) as u16;
        sl.compositionunit_duration = od_get_bytes(&mut data, 2) as u16;
    }

    if (sl.flags & sl_config_flags::USE_TIMESTAMPS_FLAG) == 0 {
        let mut s = BitReader::new(data);
        sl.startdecoding_timestamp = s.read(sl.timestamp_length);
        sl.startcomposition_timestamp = s.read(sl.timestamp_length);
    }

    *sl_descr = sl;
    true
}

fn od_read_desc_slice<'a>(data: &mut &'a [u8], target_tag: u8) -> Option<&'a [u8]> {
    if data.len() <= 2 {
        return None;
    }
    let mut cursor = *data;
    let tag = od_get_bytes(&mut cursor, 1) as u8;
    let len = od_descriptor_length(&mut cursor);
    if tag != target_tag || len > cursor.len() {
        return None;
    }
    let payload = &cursor[..len];
    *data = &cursor[len..];
    Some(payload)
}

fn od_read_dec_config_desc(mut data: &[u8], dec_config: &mut DecoderConfigDescriptor) -> bool {
    if data.len() < 13 {
        return false;
    }
    dec_config.object_type_indication = od_get_bytes(&mut data, 1) as u8;
    let flags = od_get_bytes(&mut data, 1) as u8;
    dec_config.stream_type = flags >> 2;

    let _ = od_get_bytes(&mut data, 3); // bufferSizeDB
    let _ = od_get_bytes(&mut data, 4); // maxBitrate
    let _ = od_get_bytes(&mut data, 4); // avgBitrate

    if let Some(specific) = od_read_desc_slice(&mut data, OD_TAG_DEC_SPECIFIC_DESCR) {
        dec_config.extra = specific.to_vec();
    }

    true
}

fn od_read_es_desc(mut data: &[u8]) -> Option<EsMpeg4Descriptor> {
    if data.len() < 3 {
        return None;
    }
    let mut es_descr = EsMpeg4Descriptor {
        es_id: od_get_bytes(&mut data, 2) as u16,
        ..EsMpeg4Descriptor::default()
    };
    let flags = od_get_bytes(&mut data, 1) as u8;

    if ((flags >> 7) & 0x01) != 0 {
        if data.len() < 2 {
            return None;
        }
        let _ = od_get_bytes(&mut data, 2); // dependOn_es_id
    }

    if ((flags >> 6) & 0x01) != 0 {
        es_descr.url = Some(od_get_url(&mut data));
    }

    if ((flags >> 5) & 0x01) != 0 {
        if data.len() < 2 {
            return None;
        }
        let _ = od_get_bytes(&mut data, 2); // OCR_es_id
    }

    let dec_slice = od_read_desc_slice(&mut data, OD_TAG_DEC_CONFIG_DESCR)?;
    if !od_read_dec_config_desc(dec_slice, &mut es_descr.dec_descr) {
        return None;
    }

    if let Some(sl_slice) = od_read_desc_slice(&mut data, OD_TAG_SL_DESCR) {
        let _ = od_read_sl_desc(sl_slice, &mut es_descr.sl_descr);
    }

    es_descr.ok = true;
    Some(es_descr)
}

fn od_read_object_descriptor(mut data: &[u8]) -> Option<OdDescriptor> {
    if data.len() < 5 {
        return None;
    }
    let mut od = OdDescriptor {
        id: (od_get_bytes(&mut data, 1) as u16) << 2,
        ..OdDescriptor::default()
    };
    let flags = od_get_bytes(&mut data, 1) as u8;
    od.id |= u16::from(flags >> 6);

    if ((flags >> 5) & 0x01) != 0 {
        od.url = Some(od_get_url(&mut data));
        return Some(od);
    }

    if data.len() < 2 {
        return None;
    }

    for _ in 0..ES_DESCRIPTOR_COUNT {
        let Some(es_slice) = od_read_desc_slice(&mut data, OD_TAG_ES_DESCR) else {
            break;
        };
        let Some(es_descr) = od_read_es_desc(es_slice) else {
            break;
        };
        od.es_descr.push(es_descr);
    }

    if od.es_descr.is_empty() {
        return None;
    }
    Some(od)
}

fn object_descr_update_command_read(ods: &mut OdDescriptors, mut data: &[u8]) {
    for _ in 0..ES_DESCRIPTOR_COUNT {
        let Some(od_slice) = od_read_desc_slice(&mut data, OD_TAG_OBJECT_DESCR) else {
            break;
        };
        let Some(od) = od_read_object_descriptor(od_slice) else {
            break;
        };
        match ods.objects.binary_search_by_key(&od.id, |item| item.id) {
            Ok(pos) => ods.objects[pos] = od,
            Err(pos) => ods.objects.insert(pos, od),
        }
    }
}

fn object_descr_remove_command_read(ods: &mut OdDescriptors, data: &[u8]) {
    let mut s = BitReader::new(data);
    let count = (data.len() * 8) / 10;
    for _ in 0..count {
        let id = s.read(10) as u16;
        if let Ok(pos) = ods.objects.binary_search_by_key(&id, |item| item.id) {
            ods.objects.remove(pos);
        }
    }
}

/// Decode an MPEG-4 Object Descriptor command stream (`DecodeODCommand` in `mpeg4_iod.c`).
pub fn decode_od_command(ods: &mut OdDescriptors, mut data: &[u8]) {
    while !data.is_empty() {
        let tag = od_get_bytes(&mut data, 1) as u8;
        let len = od_descriptor_length(&mut data);
        if len == 0 || len > data.len() {
            break;
        }
        let payload = &data[..len];
        match tag {
            OD_CMD_OBJECT_DESCR_UPDATE => object_descr_update_command_read(ods, payload),
            OD_CMD_OBJECT_DESCR_REMOVE => object_descr_remove_command_read(ods, payload),
            _ => {}
        }
        data = &data[len..];
    }
}

/// Process an MPEG-4 Object Descriptor SL section packet (`SLPackets_Section_Handler` in `ts_sl.c`).
pub fn sl_packets_section_handler(
    demux: &mut TsDemuxContext,
    pmt: &mut TsPmt,
    pes_sl_es_id: u16,
    _section_data: &[u8],
    payload_data: &[u8],
) {
    let Some(mpeg4_desc) = get_mpeg4_desc_by_es_id(pmt, pes_sl_es_id).cloned() else {
        return;
    };

    if mpeg4_desc.dec_descr.object_type_indication == ISO14496_OTI_SYSTEMS_OD
        && mpeg4_desc.dec_descr.stream_type == ISO14496_STREAM_TYPE_OBJECT
    {
        let header = decode_sl_header(payload_data, &mpeg4_desc.sl_descr);
        let od_offset = header.size.min(payload_data.len());
        decode_od_command(&mut pmt.od, &payload_data[od_offset..]);

        let mut changed = false;
        let object_count = pmt.od.objects.len();
        for od_idx in 0..object_count {
            let es_count = pmt.od.objects[od_idx]
                .es_descr
                .len()
                .min(ES_DESCRIPTOR_COUNT);
            for es_idx in 0..es_count {
                let es_descr = pmt.od.objects[od_idx].es_descr[es_idx].clone();
                if !es_descr.ok {
                    break;
                }

                let mut fmt = EsFormat::new(EsCategory::Unknown, VlcFourcc(0));
                if let Some(es) = get_pmt_es_by_sl_es_id_mut(pmt, es_descr.es_id) {
                    if setup_iso14496_logical_stream(&es_descr.dec_descr, &mut fmt)
                        && !fmt.is_similar(&es.fmt)
                    {
                        fmt.id = es.fmt.id;
                        fmt.group = es.fmt.group;
                        fmt.packetized = true;
                        es.fmt = fmt;

                        if let Some(old_id) = es.es_out_id.take() {
                            demux.es_out_del(old_id);
                            demux.pmt_es_count = demux.pmt_es_count.saturating_sub(1);
                        }

                        es.es_out_id = demux.es_out_add(&es.fmt);
                        if es.es_out_id.is_some() {
                            demux.pmt_es_count = demux.pmt_es_count.saturating_add(1);
                        }
                        changed = true;
                    }
                }
            }
        }

        if changed {
            demux.update_pes_filters(demux.seltype == TsProgramSelType::All);
        }
    }
}

/// Stream processor trait matching `ts_stream_processor_t`.
pub trait TsStreamProcessor {
    fn reset(&mut self);
    fn push(&mut self, stream_id: u8, block: VlcFrame, pmt: &TsPmt) -> Option<VlcFrame>;
}

/// MPEG-4 Sync Layer access-unit reassembly processor (`SL_stream_processor_context_t` in `ts_sl.c`).
#[derive(Debug, Clone, Default)]
pub struct SlStreamProcessor {
    au_fragments: Vec<VlcFrame>,
    sl_es_id: u16,
}

impl SlStreamProcessor {
    /// Create a new SL stream processor bound to `sl_es_id` (`SL_stream_processor_New` in `ts_sl.c`).
    pub fn new(sl_es_id: u16) -> Self {
        Self {
            au_fragments: Vec::new(),
            sl_es_id,
        }
    }

    pub fn sl_es_id(&self) -> u16 {
        self.sl_es_id
    }

    pub fn buffered_fragments(&self) -> usize {
        self.au_fragments.len()
    }

    fn gather_au(&mut self) -> Option<VlcFrame> {
        if self.au_fragments.is_empty() {
            return None;
        }
        if self.au_fragments.len() == 1 {
            return self.au_fragments.pop();
        }
        let total_bytes: usize = self.au_fragments.iter().map(|f| f.data.len()).sum();
        let total_length: VlcTick = self.au_fragments.iter().map(|f| f.length).sum();
        let total_samples: u32 = self.au_fragments.iter().map(|f| f.nb_samples).sum();

        let first = &self.au_fragments[0];
        let mut gathered = VlcFrame {
            data: Vec::with_capacity(total_bytes),
            pts: first.pts,
            dts: first.dts,
            length: total_length,
            flags: first.flags,
            nb_samples: total_samples,
        };
        for frag in self.au_fragments.drain(..) {
            gathered.data.extend_from_slice(&frag.data);
        }
        Some(gathered)
    }
}

impl TsStreamProcessor for SlStreamProcessor {
    /// Reset buffered access-unit fragments (`SL_stream_processor_Reset` in `ts_sl.c`).
    fn reset(&mut self) {
        self.au_fragments.clear();
    }

    /// Push a PES SL packet and emit a complete reassembled access unit once `au_end` is seen
    /// (`SL_stream_processor_Push` in `ts_sl.c`).
    fn push(&mut self, stream_id: u8, mut block: VlcFrame, pmt: &TsPmt) -> Option<VlcFrame> {
        if (stream_id & PES_STREAM_ID_SL_MASK) != PES_STREAM_ID_SL_BASE {
            return None;
        }

        let desc = get_mpeg4_desc_by_es_id(pmt, self.sl_es_id)?;
        let header = decode_sl_header(&block.data, &desc.sl_descr);
        let strip = header.size.min(block.data.len());
        block.data.drain(..strip);

        if header.dts != VLC_TICK_INVALID {
            block.dts = header.dts;
        }
        if header.pts != VLC_TICK_INVALID {
            block.pts = header.pts;
        }

        if header.au_start && !self.au_fragments.is_empty() {
            self.au_fragments.clear();
        }
        self.au_fragments.push(block);

        if header.au_end {
            return self.gather_au();
        }

        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_iso14496_logical_stream_maps_codecs_and_extra() {
        let cases = [
            (0x04, 0x0B, EsCategory::Spu, VLC_CODEC_SUBT),
            (0x04, 0x20, EsCategory::Video, VLC_CODEC_MP4V),
            (0x04, 0x21, EsCategory::Video, VLC_CODEC_H264),
            (0x04, 0x61, EsCategory::Video, VLC_CODEC_MPGV),
            (0x04, 0x6A, EsCategory::Video, VLC_CODEC_MPGV),
            (0x04, 0x6C, EsCategory::Video, VLC_CODEC_JPEG),
            (0x05, 0x40, EsCategory::Audio, VLC_CODEC_MP4A),
            (0x05, 0x67, EsCategory::Audio, VLC_CODEC_MP4A),
            (0x05, 0x69, EsCategory::Audio, VLC_CODEC_MPGA),
            (0x05, 0x6B, EsCategory::Audio, VLC_CODEC_MPGA),
        ];

        for (stream_type, oti, expected_cat, expected_codec) in cases {
            let dcd = DecoderConfigDescriptor {
                object_type_indication: oti,
                stream_type,
                extra: vec![0x11, 0x90],
            };
            let mut fmt = EsFormat::new(EsCategory::Unknown, VlcFourcc(0));
            assert!(setup_iso14496_logical_stream(&dcd, &mut fmt));
            assert_eq!(fmt.cat, expected_cat);
            assert_eq!(fmt.codec, expected_codec);
            assert_eq!(fmt.extra, vec![0x11, 0x90]);
        }

        let unknown_dcd = DecoderConfigDescriptor {
            object_type_indication: 0xFF,
            stream_type: 0x04,
            extra: vec![0xAA],
        };
        let mut unknown_fmt = EsFormat::new(EsCategory::Unknown, VlcFourcc(0));
        assert!(setup_iso14496_logical_stream(&unknown_dcd, &mut unknown_fmt));
        assert_eq!(unknown_fmt.cat, EsCategory::Unknown);
        assert!(unknown_fmt.extra.is_empty());
    }

    #[test]
    fn sl_stream_processor_assembles_au_and_rejects_non_sl_stream_id() {
        let sl_cfg = SlConfigDescriptor {
            flags: sl_config_flags::USE_ACCESS_UNIT_START_FLAG
                | sl_config_flags::USE_ACCESS_UNIT_END_FLAG
                | sl_config_flags::USE_TIMESTAMPS_FLAG,
            timestamp_resolution: 90_000,
            timestamp_length: 32,
            ..SlConfigDescriptor::default()
        };

        let pmt = TsPmt {
            iod: Some(OdDescriptor {
                id: 1,
                url: None,
                es_descr: vec![EsMpeg4Descriptor {
                    ok: true,
                    es_id: 0x0101,
                    url: None,
                    dec_descr: DecoderConfigDescriptor::default(),
                    sl_descr: sl_cfg,
                }],
            }),
            od: OdDescriptors::default(),
            es_streams: Vec::new(),
        };

        let mut proc = SlStreamProcessor::new(0x0101);

        // Non-SL stream_id (0xE0) must be dropped.
        let non_sl = VlcFrame::new(vec![0xDE, 0xAD]);
        assert!(proc.push(0xE0, non_sl, &pmt).is_none());
        assert_eq!(proc.buffered_fragments(), 0);

        // Fragment 1: au_start=1, au_end=0, has_dts=0, has_cts=1 -> 0b10_10_0000 = 0xA0?
        // Bit layout: [au_start(1)=1, au_end(1)=0, dts_flag(1)=0, cts_flag(1)=1, pts(32)=90_000]
        // First 4 bits = 1010 -> followed by 32-bit CTS 90_000 (0x0001_5F90), padded to 5 bytes (36 bits -> 5 bytes).
        // Bits: 1010_0000 0000_0000 0001_0101 1111_1001 0000_0000
        let val_shifted: u64 = (0b1001u64 << 32) | 90_000u64;
        // Wait: au_start=1, au_end=0, has_dts=0, has_cts=1 -> nibble 0b1001 at bits 35..32, CTS at 31..0 (total 36 bits -> align to 40 bits).
        let hdr1 = (val_shifted << 4).to_be_bytes();
        let mut frag1_bytes = hdr1[3..8].to_vec();
        frag1_bytes.extend_from_slice(&[0x01, 0x02]);
        let frag1 = VlcFrame::new(frag1_bytes);
        assert!(proc.push(0xFA, frag1, &pmt).is_none());
        assert_eq!(proc.buffered_fragments(), 1);

        // Fragment 2: au_start=0, au_end=1 -> bits 01 -> 0x40 (1 byte header)
        let frag2 = VlcFrame::new(vec![0x40, 0x03, 0x04]);
        let au = proc.push(0xFB, frag2, &pmt).expect("AU must complete on au_end");
        assert_eq!(au.data, vec![0x01, 0x02, 0x03, 0x04]);
        assert_eq!(au.pts, VLC_TICK_0 + CLOCK_FREQ);
        assert_eq!(au.dts, VLC_TICK_INVALID);
        assert_eq!(proc.buffered_fragments(), 0);

        proc.reset();
        assert_eq!(proc.buffered_fragments(), 0);
    }

    #[test]
    fn sl_packets_section_handler_updates_es_from_od_command() {
        // Build an ObjectDescrUpdate command carrying ObjectDescriptor(id=7) with ESDescriptor(es_id=0x0042, H.264 Visual).
        let dec_specific = [OD_TAG_DEC_SPECIFIC_DESCR, 2, 0x67, 0x42];
        let mut dec_cfg = vec![OD_TAG_DEC_CONFIG_DESCR, 13 + dec_specific.len() as u8];
        dec_cfg.push(0x21); // OTI: H264
        dec_cfg.push(0x04 << 2); // streamType: Visual
        dec_cfg.extend_from_slice(&[0; 11]); // bufferSizeDB(3) + maxBitrate(4) + avgBitrate(4)
        dec_cfg.extend_from_slice(&dec_specific);

        let mut es_desc = vec![OD_TAG_ES_DESCR, 3 + dec_cfg.len() as u8];
        es_desc.extend_from_slice(&0x0042u16.to_be_bytes());
        es_desc.push(0x00); // flags
        es_desc.extend_from_slice(&dec_cfg);

        let mut obj_desc = vec![OD_TAG_OBJECT_DESCR, 2 + es_desc.len() as u8];
        obj_desc.push(0x00); // id[9:2]
        obj_desc.push((7 << 6) & 0xC0); // id[1:0] + flags
        // Wait: id is 10 bits: (b0 << 2) | (b1 >> 6). Let's set id = 7 -> b0 = 1, b1 = 3 << 6 = 0xC0.
        obj_desc[2] = 1;
        obj_desc[3] = 0xC0;
        obj_desc.extend_from_slice(&es_desc);

        let mut od_cmd = vec![OD_CMD_OBJECT_DESCR_UPDATE, obj_desc.len() as u8];
        od_cmd.extend_from_slice(&obj_desc);

        // SL header with flags=0 -> au_start=1, au_end=1, 0-byte header!
        let mut pmt = TsPmt {
            iod: Some(OdDescriptor {
                id: 1,
                url: None,
                es_descr: vec![EsMpeg4Descriptor {
                    ok: true,
                    es_id: 0x0010,
                    url: None,
                    dec_descr: DecoderConfigDescriptor {
                        object_type_indication: ISO14496_OTI_SYSTEMS_OD,
                        stream_type: ISO14496_STREAM_TYPE_OBJECT,
                        extra: Vec::new(),
                    },
                    sl_descr: SlConfigDescriptor::default(),
                }],
            }),
            od: OdDescriptors::default(),
            es_streams: vec![TsEs {
                fmt: EsFormat {
                    cat: EsCategory::Unknown,
                    codec: VlcFourcc(0),
                    id: 99,
                    group: 1,
                    packetized: false,
                    extra: Vec::new(),
                },
                es_out_id: None,
                sl_es_id: 0x0042,
            }],
        };

        let mut demux = TsDemuxContext::new(TsProgramSelType::All);
        sl_packets_section_handler(&mut demux, &mut pmt, 0x0010, &[], &od_cmd);

        assert_eq!(pmt.od.objects.len(), 1);
        assert_eq!(pmt.od.objects[0].id, 7);
        assert_eq!(pmt.es_streams[0].fmt.cat, EsCategory::Video);
        assert_eq!(pmt.es_streams[0].fmt.codec, VLC_CODEC_H264);
        assert_eq!(pmt.es_streams[0].fmt.extra, vec![0x67, 0x42]);
        assert!(pmt.es_streams[0].fmt.packetized);
        assert_eq!(pmt.es_streams[0].fmt.id, 99);
        assert_eq!(pmt.es_streams[0].fmt.group, 1);
        assert_eq!(demux.pmt_es_count, 1);
        assert!(demux.pes_filters_updated);
        assert!(demux.pes_filters_all);
    }

    #[test]
    fn decode_sl_header_padding_and_od_remove_command() {
        let sl_pad = SlConfigDescriptor {
            flags: sl_config_flags::USE_PADDING_FLAG,
            ..SlConfigDescriptor::default()
        };
        // has_padding=1, padding=0 (all padding) -> size equals entire packet length.
        let hdr = decode_sl_header(&[0x80, 0xFF, 0xFF], &sl_pad);
        assert!(hdr.au_start);
        assert!(hdr.au_end);
        assert_eq!(hdr.size, 3);

        // Remove ObjectDescriptor id=7 via ObjectDescrRemove command (10-bit ID).
        let mut ods = OdDescriptors {
            version: 1,
            objects: vec![
                OdDescriptor {
                    id: 7,
                    url: None,
                    es_descr: Vec::new(),
                },
                OdDescriptor {
                    id: 12,
                    url: None,
                    es_descr: Vec::new(),
                },
            ],
        };
        // 10-bit ID 7 in top 10 bits of 2 bytes: 0b0000_0001_11_00_0000 -> [0x01, 0xC0]
        let remove_cmd = [OD_CMD_OBJECT_DESCR_REMOVE, 2, 0x01, 0xC0];
        decode_od_command(&mut ods, &remove_cmd);
        assert_eq!(ods.objects.len(), 1);
        assert_eq!(ods.objects[0].id, 12);
    }
}
