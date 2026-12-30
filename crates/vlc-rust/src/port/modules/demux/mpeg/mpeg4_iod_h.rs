//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/mpeg4_iod.h`.
//!
//! ISO/IEC 14496-1 (MPEG-4 Systems) Initial Object Descriptor (IOD),
//! Object Descriptor (OD) commands, and Sync Layer (SL) packet header
//! descriptors and parsers.
//!
//! Upstream provenance:
//! - Source: `modules/demux/mpeg/mpeg4_iod.h` (with parser semantics from `mpeg4_iod.c`)
//! - Copyright (C) 2004-2015 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`) /
//!   compatible with GNU General Public License v2.0 or later (`GPL-2.0-or-later`).

use crate::prelude::*;

/// Maximum number of elementary stream descriptors carried by an [`OdDescriptor`]
/// (`ES_DESCRIPTOR_COUNT`).
pub const ES_DESCRIPTOR_COUNT: usize = 255;

/// `sl_config_flags` bit: packet carries `accessUnitStartFlag`.
pub const USE_ACCESS_UNIT_START_FLAG: u8 = 1 << 7;
/// `sl_config_flags` bit: packet carries `accessUnitEndFlag`.
pub const USE_ACCESS_UNIT_END_FLAG: u8 = 1 << 6;
/// `sl_config_flags` bit: packet carries `randomAccessPointFlag`.
pub const USE_RANDOM_ACCESS_POINT_FLAG: u8 = 1 << 5;
/// `sl_config_flags` bit: every access unit is a random access point.
pub const HAS_RANDOM_ACCESS_UNITS_ONLY_FLAG: u8 = 1 << 4;
/// `sl_config_flags` bit: packet carries `paddingFlag` and `paddingBits`.
pub const USE_PADDING_FLAG: u8 = 1 << 3;
/// `sl_config_flags` bit: packet carries decoding/composition timestamps.
pub const USE_TIMESTAMPS_FLAG: u8 = 1 << 2;
/// `sl_config_flags` bit: packet carries `idleFlag`.
pub const USE_IDLE_FLAG: u8 = 1 << 1;
/// `sl_config_flags` bit: SL config descriptor carries timescale and AU/CU durations.
pub const USE_DURATION_FLAG: u8 = 1;

const OD_TAG_OBJECT_DESCR: u8 = 0x01;
const OD_TAG_INITIAL_OBJECT_DESCR: u8 = 0x02;
const OD_TAG_ES_DESCR: u8 = 0x03;
const OD_TAG_DEC_CONFIG_DESCR: u8 = 0x04;
const OD_TAG_DEC_SPECIFIC_DESCR: u8 = 0x05;
const OD_TAG_SL_DESCR: u8 = 0x06;

const OD_TAG_OBJECT_DESCR_UPDATE: u8 = 0x01;
const OD_TAG_OBJECT_DESCR_REMOVE: u8 = 0x02;

const SL_PREDEFINED_CUSTOM: u8 = 0x00;
const SL_PREDEFINED_NULL: u8 = 0x01;
const SL_PREDEFINED_MP4: u8 = 0x02;

/// Sync Layer configuration flags (`sl_config_flags`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum SlConfigFlag {
    UseAccessUnitStart = USE_ACCESS_UNIT_START_FLAG,
    UseAccessUnitEnd = USE_ACCESS_UNIT_END_FLAG,
    UseRandomAccessPoint = USE_RANDOM_ACCESS_POINT_FLAG,
    HasRandomAccessUnitsOnly = HAS_RANDOM_ACCESS_UNITS_ONLY_FLAG,
    UsePadding = USE_PADDING_FLAG,
    UseTimestamps = USE_TIMESTAMPS_FLAG,
    UseIdle = USE_IDLE_FLAG,
    UseDuration = USE_DURATION_FLAG,
}

/// C-compatible alias for [`SlConfigFlag`].
pub type sl_config_flags = SlConfigFlag;

/// Bitmask wrapper over [`SlConfigFlag`] values.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct SlConfigFlags(pub u8);

impl SlConfigFlags {
    pub const EMPTY: Self = Self(0);

    pub const fn from_bits(bits: u8) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u8 {
        self.0
    }

    pub const fn contains(self, flag: SlConfigFlag) -> bool {
        (self.0 & (flag as u8)) != 0
    }

    pub const fn with(self, flag: SlConfigFlag) -> Self {
        Self(self.0 | (flag as u8))
    }
}

/// ISO/IEC 14496-1 Sync Layer configuration descriptor (`sl_config_descriptor_t`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SlConfigDescriptor {
    pub i_timestamp_resolution: u32,
    pub i_ocr_resolution: u32,
    pub i_flags: u8,
    pub i_timestamp_length: u8,
    pub i_ocr_length: u8,
    pub i_au_length: u8,
    pub i_instant_bitrate_length: u8,
    pub i_degradation_priority_length: u8,
    pub i_au_seqnum_length: u8,
    pub i_packet_seqnum_length: u8,

    pub i_timescale: u32,
    pub i_accessunit_duration: u16,
    pub i_compositionunit_duration: u16,

    pub i_startdecoding_timestamp: u64,
    pub i_startcomposition_timestamp: u64,
}

/// C-compatible alias for [`SlConfigDescriptor`].
pub type sl_config_descriptor_t = SlConfigDescriptor;

impl SlConfigDescriptor {
    /// Returns the `i_flags` bitfield as a typed [`SlConfigFlags`] mask.
    pub const fn flags(&self) -> SlConfigFlags {
        SlConfigFlags(self.i_flags)
    }

    /// Returns `true` if `flag` is set in `i_flags`.
    pub const fn has_flag(&self, flag: SlConfigFlag) -> bool {
        (self.i_flags & (flag as u8)) != 0
    }
}

/// Decoded Sync Layer packet header (`sl_header_data`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlHeaderData {
    pub i_size: usize,
    pub b_au_start: bool,
    pub b_au_end: bool,
    pub i_dts: VlcTick,
    pub i_pts: VlcTick,
}

/// C-compatible alias for [`SlHeaderData`].
pub type sl_header_data = SlHeaderData;

impl Default for SlHeaderData {
    fn default() -> Self {
        Self {
            i_size: 0,
            b_au_start: false,
            b_au_end: false,
            i_dts: VLC_TICK_INVALID,
            i_pts: VLC_TICK_INVALID,
        }
    }
}

/// Decoder configuration descriptor (`decoder_config_descriptor_t`).
///
/// Mirrors `i_objectTypeIndication`, `i_streamType`, and `i_extra`/`p_extra`
/// using an owned `Vec<u8>`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DecoderConfigDescriptor {
    pub i_object_type_indication: u8,
    pub i_stream_type: u8,
    pub p_extra: Vec<u8>,
}

/// C-compatible alias for [`DecoderConfigDescriptor`].
pub type decoder_config_descriptor_t = DecoderConfigDescriptor;

impl DecoderConfigDescriptor {
    /// Returns the length of decoder-specific configuration bytes (`i_extra`).
    pub fn extra_len(&self) -> usize {
        self.p_extra.len()
    }
}

/// MPEG-4 Elementary Stream descriptor (`es_mpeg4_descriptor_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EsMpeg4Descriptor {
    pub b_ok: bool,
    pub i_es_id: u16,
    pub psz_url: Option<String>,
    pub dec_descr: DecoderConfigDescriptor,
    pub sl_descr: SlConfigDescriptor,
}

/// C-compatible alias for [`EsMpeg4Descriptor`].
pub type es_mpeg4_descriptor_t = EsMpeg4Descriptor;

/// Object Descriptor / Initial Object Descriptor (`od_descriptor_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OdDescriptor {
    pub i_id: u16,
    pub psz_url: Option<String>,
    pub es_descr: [EsMpeg4Descriptor; ES_DESCRIPTOR_COUNT],
}

/// C-compatible alias for [`OdDescriptor`].
pub type od_descriptor_t = OdDescriptor;

impl Default for OdDescriptor {
    fn default() -> Self {
        Self {
            i_id: 0,
            psz_url: None,
            es_descr: std::array::from_fn(|_| EsMpeg4Descriptor::default()),
        }
    }
}

/// Collection of active Object Descriptors sorted by `i_id` (`od_descriptors_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OdDescriptors {
    pub i_version: i32,
    pub objects: Vec<Box<OdDescriptor>>,
}

/// C-compatible alias for [`OdDescriptors`].
pub type od_descriptors_t = OdDescriptors;

/// Minimal MSB-first bit reader matching `vlc_bits.h` (`bs_t`) behavior.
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

    fn pos(&self) -> usize {
        self.bit_pos
    }

    fn has_error(&self) -> bool {
        self.error
    }

    fn read_bit(&mut self) -> bool {
        if self.bit_pos >= self.total_bits() {
            self.error = true;
            return false;
        }
        let byte_idx = self.bit_pos / 8;
        let bit_shift = 7 - (self.bit_pos % 8);
        self.bit_pos += 1;
        ((self.data[byte_idx] >> bit_shift) & 1) != 0
    }

    fn read(&mut self, count: usize) -> u64 {
        if count == 0 {
            return 0;
        }
        let mut val = 0u64;
        for _ in 0..count {
            let bit = u64::from(self.read_bit());
            val = (val << 1) | bit;
        }
        val
    }

    fn skip(&mut self, count: usize) {
        if count == 0 {
            return;
        }
        let total = self.total_bits();
        let next = self.bit_pos.saturating_add(count);
        if next > total {
            self.error = true;
            self.bit_pos = total;
        } else {
            self.bit_pos = next;
        }
    }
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
        len = (len << 7) + usize::from(b & 0x7f);
    }
    len.min(data.len())
}

fn od_get_bytes(data: &mut &[u8], bytes: usize) -> u32 {
    let count = bytes.min(data.len());
    let mut res = 0u32;
    for &byte in &data[..count] {
        res = (res << 8) | u32::from(byte);
    }
    *data = &data[count..];
    res
}

fn od_get_url(data: &mut &[u8]) -> Option<String> {
    let len = (od_get_bytes(data, 1) as usize).min(data.len());
    let url = String::from_utf8_lossy(&data[..len]).into_owned();
    *data = &data[len..];
    Some(url)
}

fn vlc_tick_from_samples_u64(samples: u64, resolution: u32) -> VlcTick {
    if resolution == 0 {
        return VLC_TICK_INVALID;
    }
    let ticks = u128::from(samples).saturating_mul(CLOCK_FREQ as u128) / u128::from(resolution);
    let clamped = i64::try_from(ticks).unwrap_or(i64::MAX);
    VLC_TICK_0.saturating_add(clamped)
}

fn od_sl_desc_read(mut data: &[u8], target: &mut SlConfigDescriptor) -> bool {
    let mut sl = *target;
    let predefined = od_get_bytes(&mut data, 1) as u8;

    match predefined {
        SL_PREDEFINED_CUSTOM => {
            if data.len() < 15 {
                return false;
            }
            sl.i_flags = od_get_bytes(&mut data, 1) as u8;
            sl.i_timestamp_resolution = od_get_bytes(&mut data, 4);
            sl.i_ocr_resolution = od_get_bytes(&mut data, 4);
            sl.i_timestamp_length = od_get_bytes(&mut data, 1) as u8;
            if sl.i_timestamp_length > 64 {
                return false;
            }
            sl.i_ocr_length = od_get_bytes(&mut data, 1) as u8;
            if sl.i_ocr_length > 64 {
                return false;
            }
            sl.i_au_length = od_get_bytes(&mut data, 1) as u8;
            if sl.i_au_length > 32 {
                return false;
            }
            sl.i_instant_bitrate_length = od_get_bytes(&mut data, 1) as u8;
            if sl.i_instant_bitrate_length > 64 {
                return false;
            }
            let i16_val = od_get_bytes(&mut data, 2) as u16;
            sl.i_degradation_priority_length = (i16_val >> 12) as u8;
            sl.i_au_seqnum_length = ((i16_val >> 7) & 0x1f) as u8;
            if sl.i_au_seqnum_length > 16 {
                return false;
            }
            sl.i_packet_seqnum_length = ((i16_val >> 2) & 0x1f) as u8;
            if sl.i_packet_seqnum_length > 16 {
                return false;
            }
        }
        SL_PREDEFINED_NULL => {
            sl = SlConfigDescriptor {
                i_timestamp_resolution: 1000,
                i_timestamp_length: 32,
                ..SlConfigDescriptor::default()
            };
        }
        SL_PREDEFINED_MP4 => {
            sl = SlConfigDescriptor {
                i_flags: USE_TIMESTAMPS_FLAG,
                ..SlConfigDescriptor::default()
            };
        }
        _ => return false,
    }

    if (sl.i_flags & USE_DURATION_FLAG) != 0 {
        if data.len() < 8 {
            return false;
        }
        sl.i_timescale = od_get_bytes(&mut data, 4);
        sl.i_accessunit_duration = od_get_bytes(&mut data, 2) as u16;
        sl.i_compositionunit_duration = od_get_bytes(&mut data, 2) as u16;
    }

    if (sl.i_flags & USE_TIMESTAMPS_FLAG) == 0 {
        let mut bs = BitReader::new(data);
        sl.i_startdecoding_timestamp = bs.read(usize::from(sl.i_timestamp_length));
        sl.i_startcomposition_timestamp = bs.read(usize::from(sl.i_timestamp_length));
    }

    *target = sl;
    true
}

fn od_dec_specific_desc_read(data: &[u8], dec_config: &mut DecoderConfigDescriptor) -> bool {
    dec_config.p_extra = data.to_vec();
    !dec_config.p_extra.is_empty()
}

fn od_dec_config_desc_read(mut data: &[u8], dec_config: &mut DecoderConfigDescriptor) -> bool {
    if data.len() < 13 {
        return false;
    }

    dec_config.i_object_type_indication = od_get_bytes(&mut data, 1) as u8;
    let flags = od_get_bytes(&mut data, 1) as u8;
    dec_config.i_stream_type = flags >> 2;

    let _buffer_size_db = od_get_bytes(&mut data, 3);
    let _max_bitrate = od_get_bytes(&mut data, 4);
    let _avg_bitrate = od_get_bytes(&mut data, 4);

    let _ = od_desc_read(
        &mut data,
        OD_TAG_DEC_SPECIFIC_DESCR,
        1,
        OdReadTarget::DecConfig(dec_config),
    );

    true
}

fn od_es_desc_read(mut data: &[u8], es_descr: &mut EsMpeg4Descriptor) -> bool {
    if data.len() < 3 {
        return false;
    }

    es_descr.i_es_id = od_get_bytes(&mut data, 2) as u16;
    let flags = od_get_bytes(&mut data, 1) as u8;

    if ((flags >> 7) & 0x01) != 0 {
        if data.len() < 2 {
            return false;
        }
        let _depend_on_es_id = od_get_bytes(&mut data, 2);
    }

    if ((flags >> 6) & 0x01) != 0 {
        es_descr.psz_url = od_get_url(&mut data);
    }

    if ((flags >> 5) & 0x01) != 0 {
        if data.len() < 2 {
            return false;
        }
        let _ocr_es_id = od_get_bytes(&mut data, 2);
    }

    if od_desc_read(
        &mut data,
        OD_TAG_DEC_CONFIG_DESCR,
        1,
        OdReadTarget::DecConfig(&mut es_descr.dec_descr),
    ) != 1
    {
        return false;
    }

    let _ = od_desc_read(
        &mut data,
        OD_TAG_SL_DESCR,
        1,
        OdReadTarget::Sl(&mut es_descr.sl_descr),
    );

    es_descr.b_ok = true;
    true
}

fn od_initial_object_desc_read(mut data: &[u8], iod: &mut OdDescriptor) -> bool {
    if data.len() < 3 + 5 + 2 {
        return false;
    }

    let id_hi = (od_get_bytes(&mut data, 1) as u16) << 2;
    let flags = od_get_bytes(&mut data, 1) as u8;
    iod.i_id = id_hi | u16::from(flags >> 6);

    if ((flags >> 5) & 0x01) != 0 {
        iod.psz_url = od_get_url(&mut data);
        return true;
    }

    if data.len() < 5 + 2 {
        return false;
    }

    // Profile Level Indication: OD, scene, audio, visual, graphics
    let _ = od_get_bytes(&mut data, 1);
    let _ = od_get_bytes(&mut data, 1);
    let _ = od_get_bytes(&mut data, 1);
    let _ = od_get_bytes(&mut data, 1);
    let _ = od_get_bytes(&mut data, 1);

    let desc_count = od_desc_read(
        &mut data,
        OD_TAG_ES_DESCR,
        ES_DESCRIPTOR_COUNT,
        OdReadTarget::EsArray(&mut iod.es_descr),
    );

    desc_count > 0
}

fn od_object_descriptor_read(mut data: &[u8], od: &mut OdDescriptor) -> bool {
    if data.len() < 3 + 2 {
        return false;
    }

    let id_hi = (od_get_bytes(&mut data, 1) as u16) << 2;
    let flags = od_get_bytes(&mut data, 1) as u8;
    od.i_id = id_hi | u16::from(flags >> 6);

    if ((flags >> 5) & 0x01) != 0 {
        od.psz_url = od_get_url(&mut data);
        return true;
    }

    if data.len() < 2 {
        return false;
    }

    let desc_count = od_desc_read(
        &mut data,
        OD_TAG_ES_DESCR,
        ES_DESCRIPTOR_COUNT,
        OdReadTarget::EsArray(&mut od.es_descr),
    );

    desc_count > 0
}

enum OdReadTarget<'a> {
    Ods(&'a mut Vec<Box<OdDescriptor>>),
    EsArray(&'a mut [EsMpeg4Descriptor; ES_DESCRIPTOR_COUNT]),
    DecConfig(&'a mut DecoderConfigDescriptor),
    Sl(&'a mut SlConfigDescriptor),
}

fn od_desc_read(
    data: &mut &[u8],
    target_tag: u8,
    max_desc: usize,
    mut target: OdReadTarget<'_>,
) -> usize {
    let mut read_count = 0usize;

    while data.len() > 2 && read_count < max_desc {
        let tag = od_get_bytes(data, 1) as u8;
        let length = od_descriptor_length(data);
        if target_tag != tag || length > data.len() {
            break;
        }

        let desc_data = &data[..length];
        match tag {
            OD_TAG_OBJECT_DESCR => {
                let mut od = Box::new(OdDescriptor::default());
                if !od_object_descriptor_read(desc_data, &mut od) {
                    return read_count;
                }
                if let OdReadTarget::Ods(ref mut list) = target {
                    list.push(od);
                } else {
                    return read_count;
                }
            }
            OD_TAG_INITIAL_OBJECT_DESCR => {
                let mut iod = Box::new(OdDescriptor::default());
                if !od_initial_object_desc_read(desc_data, &mut iod) {
                    return read_count;
                }
                if let OdReadTarget::Ods(ref mut list) = target {
                    list.push(iod);
                } else {
                    return read_count;
                }
            }
            OD_TAG_ES_DESCR => {
                if let OdReadTarget::EsArray(ref mut es_arr) = target {
                    if !od_es_desc_read(desc_data, &mut es_arr[read_count]) {
                        return read_count;
                    }
                } else {
                    return read_count;
                }
            }
            OD_TAG_DEC_CONFIG_DESCR => {
                if let OdReadTarget::DecConfig(ref mut dec_config) = target {
                    if !od_dec_config_desc_read(desc_data, dec_config) {
                        return read_count;
                    }
                } else {
                    return read_count;
                }
            }
            OD_TAG_DEC_SPECIFIC_DESCR => {
                if let OdReadTarget::DecConfig(ref mut dec_config) = target {
                    if !od_dec_specific_desc_read(desc_data, dec_config) {
                        return read_count;
                    }
                } else {
                    return read_count;
                }
            }
            OD_TAG_SL_DESCR => {
                if let OdReadTarget::Sl(ref mut sl_descr) = target {
                    if !od_sl_desc_read(desc_data, sl_descr) {
                        return read_count;
                    }
                } else {
                    return read_count;
                }
            }
            _ => return 0,
        }

        *data = &data[length..];
        read_count += 1;
    }

    read_count
}

fn od_init(
    mut data: &[u8],
    start_tag: u8,
    min_desc: usize,
    max_desc: usize,
) -> Vec<Box<OdDescriptor>> {
    let mut ods = Vec::new();
    let count = od_desc_read(&mut data, start_tag, max_desc, OdReadTarget::Ods(&mut ods));
    if count < min_desc {
        ods.clear();
    }
    ods
}

/// Parses an ISO/IEC 14496-1 Initial Object Descriptor from `data` (`IODNew`).
///
/// Returns `None` if the payload is truncated, uses a reserved scope other than
/// `0x10` or `0x11`, or fails descriptor validation.
pub fn iod_new(mut data: &[u8]) -> Option<Box<OdDescriptor>> {
    if data.len() < 4 {
        return None;
    }

    let iod_scope = od_get_bytes(&mut data, 1) as u8;
    let iod_label = od_get_bytes(&mut data, 1) as u8;
    if iod_label == 0x02 {
        // Compatibility workaround for legacy VLC OD_descriptor streams missing the scope byte
        // (implies scope 0x10 and re-reads the `0x02` byte as `OD_TAG_INITIAL_OBJECT_DESCR`).
        let full = prepend_byte(iod_label, data);
        let mut ods = od_init(&full, OD_TAG_INITIAL_OBJECT_DESCR, 1, 1);
        return ods.pop();
    }

    if iod_scope != 0x10 && iod_scope != 0x11 {
        return None;
    }

    let mut ods = od_init(data, OD_TAG_INITIAL_OBJECT_DESCR, 1, 1);
    ods.pop()
}

fn prepend_byte(first_byte: u8, rest: &[u8]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(1 + rest.len());
    buf.push(first_byte);
    buf.extend_from_slice(rest);
    buf
}

/// Releases an [`OdDescriptor`] allocated by [`iod_new`] (`ODFree`).
pub fn od_free(od: Box<OdDescriptor>) {
    drop(od);
}

/// Decodes a Sync Layer (SL) packet header according to `sl` (`DecodeSLHeader`).
pub fn decode_sl_header(data: &[u8], sl: &SlConfigDescriptor) -> SlHeaderData {
    let mut ret = SlHeaderData::default();
    let mut bs = BitReader::new(data);

    let mut b_has_ocr = false;
    let mut b_is_idle = false;
    let mut b_has_padding = false;
    let mut i_padding: u8 = 0;

    if (sl.i_flags & USE_ACCESS_UNIT_START_FLAG) != 0 {
        ret.b_au_start = bs.read_bit();
    }
    if (sl.i_flags & USE_ACCESS_UNIT_END_FLAG) != 0 {
        ret.b_au_end = bs.read_bit();
    }
    if sl.i_ocr_length > 0 {
        b_has_ocr = bs.read_bit();
    }
    if (sl.i_flags & USE_IDLE_FLAG) != 0 {
        b_is_idle = bs.read_bit();
    }
    if (sl.i_flags & USE_PADDING_FLAG) != 0 {
        b_has_padding = bs.read_bit();
    }

    if !ret.b_au_end && !ret.b_au_start {
        ret.b_au_end = true;
        ret.b_au_start = true;
    }

    if b_has_padding {
        i_padding = bs.read(3) as u8;
    }

    if !b_is_idle && (!b_has_padding || i_padding == 0) {
        let mut b_has_dts = false;
        let mut b_has_cts = false;
        let mut b_has_instant_bitrate = false;

        bs.skip(usize::from(sl.i_packet_seqnum_length));

        if sl.i_degradation_priority_length > 0 && bs.read_bit() {
            bs.skip(usize::from(sl.i_degradation_priority_length));
        }

        if b_has_ocr {
            bs.skip(usize::from(sl.i_ocr_length));
        }

        if ret.b_au_start {
            if (sl.i_flags & USE_RANDOM_ACCESS_POINT_FLAG) != 0 {
                let _ = bs.read_bit();
            }

            bs.skip(usize::from(sl.i_au_seqnum_length));

            if (sl.i_flags & USE_TIMESTAMPS_FLAG) != 0 {
                b_has_dts = bs.read_bit();
                b_has_cts = bs.read_bit();
            }

            if sl.i_instant_bitrate_length > 0 {
                b_has_instant_bitrate = bs.read_bit();
            }

            for (has_ts, dst_tick) in [(b_has_dts, &mut ret.i_dts), (b_has_cts, &mut ret.i_pts)] {
                if !has_ts {
                    continue;
                }
                let first_bits = usize::from(sl.i_timestamp_length.min(32));
                let mut ts = bs.read(first_bits);
                if sl.i_timestamp_length > 32 {
                    let rem_bits = usize::from((sl.i_timestamp_length - 32).min(32));
                    ts = (ts << rem_bits) | bs.read(rem_bits);
                }
                if sl.i_timestamp_resolution > 0 {
                    *dst_tick = vlc_tick_from_samples_u64(ts, sl.i_timestamp_resolution);
                }
            }

            bs.skip(usize::from(sl.i_au_length));

            if b_has_instant_bitrate {
                bs.skip(usize::from(sl.i_instant_bitrate_length));
            }
        }
    }

    if (b_has_padding && i_padding == 0) || bs.has_error() {
        ret.i_size = data.len();
    } else {
        ret.i_size = bs.pos().div_ceil(8);
    }

    ret
}

fn object_descr_update_command_read(ods: &mut OdDescriptors, data: &[u8]) {
    let parsed = od_init(data, OD_TAG_OBJECT_DESCR, 1, ES_DESCRIPTOR_COUNT);
    for od in parsed {
        match ods.objects.binary_search_by_key(&od.i_id, |d| d.i_id) {
            Ok(pos) => {
                ods.objects[pos] = od;
            }
            Err(pos) => {
                ods.objects.insert(pos, od);
            }
        }
    }
}

fn object_descr_remove_command_read(ods: &mut OdDescriptors, data: &[u8]) {
    let mut bs = BitReader::new(data);
    let count = (data.len() * 8) / 10;
    for _ in 0..count {
        let id = bs.read(10) as u16;
        if let Ok(pos) = ods.objects.binary_search_by_key(&id, |d| d.i_id) {
            ods.objects.remove(pos);
        }
    }
}

/// Decodes Object Descriptor update/remove commands into `ods` (`DecodeODCommand`).
pub fn decode_od_command(ods: &mut OdDescriptors, mut data: &[u8]) {
    while !data.is_empty() {
        let tag = od_get_bytes(&mut data, 1) as u8;
        let length = od_descriptor_length(&mut data);
        if length == 0 || length > data.len() {
            break;
        }
        let cmd_data = &data[..length];
        match tag {
            OD_TAG_OBJECT_DESCR_UPDATE => object_descr_update_command_read(ods, cmd_data),
            OD_TAG_OBJECT_DESCR_REMOVE => object_descr_remove_command_read(ods, cmd_data),
            _ => {}
        }
        data = &data[length..];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_es_descriptor(es_id: u16, object_type: u8, stream_type: u8, extra: &[u8]) -> Vec<u8> {
        let mut dec_specific = Vec::new();
        if !extra.is_empty() {
            dec_specific.push(OD_TAG_DEC_SPECIFIC_DESCR);
            dec_specific.push(extra.len() as u8);
            dec_specific.extend_from_slice(extra);
        }

        let mut dec_cfg = vec![
            OD_TAG_DEC_CONFIG_DESCR,
            (13 + dec_specific.len()) as u8,
            object_type,
            stream_type << 2,
            0,
            0,
            0, // bufferSizeDB
            0,
            0,
            0,
            0, // maxBitrate
            0,
            0,
            0,
            0, // avgBitrate
        ];
        dec_cfg.extend_from_slice(&dec_specific);

        let sl_cfg = [OD_TAG_SL_DESCR, 1, SL_PREDEFINED_MP4];

        let es_payload_len = 3 + dec_cfg.len() + sl_cfg.len();
        let mut out = vec![
            OD_TAG_ES_DESCR,
            es_payload_len as u8,
            (es_id >> 8) as u8,
            (es_id & 0xff) as u8,
            0x00, // flags
        ];
        out.extend_from_slice(&dec_cfg);
        out.extend_from_slice(&sl_cfg);
        out
    }

    #[test]
    fn test_sl_config_flags_and_defaults() {
        assert_eq!(ES_DESCRIPTOR_COUNT, 255);
        assert_eq!(USE_ACCESS_UNIT_START_FLAG, 0x80);
        assert_eq!(USE_ACCESS_UNIT_END_FLAG, 0x40);
        assert_eq!(USE_RANDOM_ACCESS_POINT_FLAG, 0x20);
        assert_eq!(HAS_RANDOM_ACCESS_UNITS_ONLY_FLAG, 0x10);
        assert_eq!(USE_PADDING_FLAG, 0x08);
        assert_eq!(USE_TIMESTAMPS_FLAG, 0x04);
        assert_eq!(USE_IDLE_FLAG, 0x02);
        assert_eq!(USE_DURATION_FLAG, 0x01);

        let flags = SlConfigFlags::EMPTY
            .with(SlConfigFlag::UseAccessUnitStart)
            .with(SlConfigFlag::UseTimestamps);
        assert!(flags.contains(SlConfigFlag::UseAccessUnitStart));
        assert!(flags.contains(SlConfigFlag::UseTimestamps));
        assert!(!flags.contains(SlConfigFlag::UsePadding));

        let hdr = SlHeaderData::default();
        assert_eq!(hdr.i_size, 0);
        assert!(!hdr.b_au_start);
        assert!(!hdr.b_au_end);
        assert_eq!(hdr.i_dts, VLC_TICK_INVALID);
        assert_eq!(hdr.i_pts, VLC_TICK_INVALID);
    }

    #[test]
    fn test_iod_new_valid_legacy_and_invalid_scope() {
        let es = build_es_descriptor(0x0010, 0x40, 0x05, &[0x12, 0x10]);
        let iod_payload_len = 2 + 5 + es.len();
        let mut raw = vec![
            0x10, // scope
            0x00, // label
            OD_TAG_INITIAL_OBJECT_DESCR,
            iod_payload_len as u8,
            0x00,
            0x40, // i_id = 1, url_flag = 0
            0xff,
            0xff,
            0xff,
            0xff,
            0xff, // profile level indications
        ];
        raw.extend_from_slice(&es);

        let od = iod_new(&raw).expect("valid IOD must parse");
        assert_eq!(od.i_id, 1);
        assert!(od.psz_url.is_none());
        assert!(od.es_descr[0].b_ok);
        assert_eq!(od.es_descr[0].i_es_id, 0x0010);
        assert_eq!(od.es_descr[0].dec_descr.i_object_type_indication, 0x40);
        assert_eq!(od.es_descr[0].dec_descr.i_stream_type, 0x05);
        assert_eq!(od.es_descr[0].dec_descr.p_extra, vec![0x12, 0x10]);
        assert_eq!(od.es_descr[0].sl_descr.i_flags, USE_TIMESTAMPS_FLAG);
        od_free(od);

        // Legacy VLC streams omit scope byte and put ODTag_InitialObjectDescr (0x02) in byte 1.
        let legacy = &raw[1..];
        let legacy_od = iod_new(legacy).expect("legacy IOD without scope byte must parse");
        assert_eq!(legacy_od.i_id, 1);

        // Reserved scope (not 0x10 or 0x11) must be rejected.
        let mut bad_scope = raw.clone();
        bad_scope[0] = 0x12;
        assert!(iod_new(&bad_scope).is_none());
    }

    #[test]
    fn test_decode_sl_header_timestamps_and_padding() {
        let sl = SlConfigDescriptor {
            i_flags: USE_ACCESS_UNIT_START_FLAG | USE_ACCESS_UNIT_END_FLAG | USE_TIMESTAMPS_FLAG,
            i_timestamp_resolution: 90_000,
            i_timestamp_length: 33,
            ..SlConfigDescriptor::default()
        };

        // Bits (70 bits = 9 bytes):
        // au_start=1, au_end=1, has_dts=1, has_cts=1 (4 bits: 1111)
        // DTS (33 bits) = 90_000 (0x000015F90)
        // CTS (33 bits) = 180_000 (0x00002BF20)
        let mut bits: u128 = 0;
        bits |= 0b1111u128 << (128 - 4);
        bits |= 90_000u128 << (128 - 4 - 33);
        bits |= 180_000u128 << (128 - 4 - 33 - 33);
        let bytes = bits.to_be_bytes();
        let pkt = &bytes[..9];

        let hdr = decode_sl_header(pkt, &sl);
        assert!(hdr.b_au_start);
        assert!(hdr.b_au_end);
        assert_eq!(hdr.i_dts, VLC_TICK_0 + CLOCK_FREQ);
        assert_eq!(hdr.i_pts, VLC_TICK_0 + 2 * CLOCK_FREQ);
        assert_eq!(hdr.i_size, 9);

        // All-padding header (paddingFlag=1, paddingBits=0) returns entire buffer size.
        let sl_pad = SlConfigDescriptor {
            i_flags: USE_PADDING_FLAG,
            ..SlConfigDescriptor::default()
        };
        let pad_hdr = decode_sl_header(&[0x80, 0x00, 0x00, 0x00], &sl_pad);
        assert!(pad_hdr.b_au_start);
        assert!(pad_hdr.b_au_end);
        assert_eq!(pad_hdr.i_size, 4);
    }

    #[test]
    fn test_decode_od_command_update_and_remove() {
        let make_od = |id: u16, es_id: u16| -> Vec<u8> {
            let es = build_es_descriptor(es_id, 0x40, 0x05, &[0x11, 0x90]);
            let od_len = 2 + es.len();
            let id_hi = (id >> 2) as u8;
            let id_lo = ((id & 0x03) << 6) as u8;
            let mut out = vec![OD_TAG_OBJECT_DESCR, od_len as u8, id_hi, id_lo];
            out.extend_from_slice(&es);
            out
        };

        let od20 = make_od(20, 0x0020);
        let od5 = make_od(5, 0x0005);
        let mut update_cmd = vec![
            OD_TAG_OBJECT_DESCR_UPDATE,
            (od20.len() + od5.len()) as u8,
        ];
        update_cmd.extend_from_slice(&od20);
        update_cmd.extend_from_slice(&od5);

        let mut ods = OdDescriptors::default();
        decode_od_command(&mut ods, &update_cmd);
        assert_eq!(ods.objects.len(), 2);
        assert_eq!(ods.objects[0].i_id, 5);
        assert_eq!(ods.objects[1].i_id, 20);

        // Update ID 5 with a new ES ID.
        let od5_updated = make_od(5, 0x0055);
        let mut update_5 = vec![OD_TAG_OBJECT_DESCR_UPDATE, od5_updated.len() as u8];
        update_5.extend_from_slice(&od5_updated);
        decode_od_command(&mut ods, &update_5);
        assert_eq!(ods.objects.len(), 2);
        assert_eq!(ods.objects[0].es_descr[0].i_es_id, 0x0055);

        // Remove ID 5 using 10-bit packed ID (5 = 0b0000_0001_01 -> [0x01, 0x40]).
        let remove_cmd = [OD_TAG_OBJECT_DESCR_REMOVE, 2, 0x01, 0x40];
        decode_od_command(&mut ods, &remove_cmd);
        assert_eq!(ods.objects.len(), 1);
        assert_eq!(ods.objects[0].i_id, 20);
    }
}
