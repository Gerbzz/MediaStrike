//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/mpeg4_iod.c`
//! (with public types from `modules/demux/mpeg/mpeg4_iod.h`).
//!
//! ISO/IEC 14496-1 Initial Object Descriptor (IOD), Object Descriptor (OD),
//! SL (Sync Layer) packet header, and OD command parsers.
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2004-2015 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later as part of VideoLAN / VLC.

use crate::prelude::*;

/// Maximum number of Elementary Stream descriptors per Object Descriptor.
pub const ES_DESCRIPTOR_COUNT: usize = 255;

/// Sync Layer configuration flags (`sl_config_flags` in `mpeg4_iod.h`).
pub const USE_ACCESS_UNIT_START_FLAG: u8 = 1 << 7;
pub const USE_ACCESS_UNIT_END_FLAG: u8 = 1 << 6;
pub const USE_RANDOM_ACCESS_POINT_FLAG: u8 = 1 << 5;
pub const HAS_RANDOM_ACCESS_UNITS_ONLY_FLAG: u8 = 1 << 4;
pub const USE_PADDING_FLAG: u8 = 1 << 3;
pub const USE_TIMESTAMPS_FLAG: u8 = 1 << 2;
pub const USE_IDLE_FLAG: u8 = 1 << 1;
pub const USE_DURATION_FLAG: u8 = 1;

/// MPEG-4 Systems descriptor tags (`ODTag_*` in `mpeg4_iod.c`).
pub const OD_TAG_OBJECT_DESCR: u8 = 0x01;
pub const OD_TAG_INITIAL_OBJECT_DESCR: u8 = 0x02;
pub const OD_TAG_ES_DESCR: u8 = 0x03;
pub const OD_TAG_DEC_CONFIG_DESCR: u8 = 0x04;
pub const OD_TAG_DEC_SPECIFIC_DESCR: u8 = 0x05;
pub const OD_TAG_SL_DESCR: u8 = 0x06;

/// MPEG-4 Systems OD command tags.
pub const OD_TAG_OBJECT_DESCR_UPDATE: u8 = 0x01;
pub const OD_TAG_OBJECT_DESCR_REMOVE: u8 = 0x02;

/// SLConfigDescriptor predefined values (`SL_Predefined_*`).
pub const SL_PREDEFINED_CUSTOM: u8 = 0x00;
pub const SL_PREDEFINED_NULL: u8 = 0x01;
pub const SL_PREDEFINED_MP4: u8 = 0x02;

/// Sync Layer configuration flags enum (`sl_config_flags`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SlConfigFlags {
    UseAccessUnitStart = USE_ACCESS_UNIT_START_FLAG,
    UseAccessUnitEnd = USE_ACCESS_UNIT_END_FLAG,
    UseRandomAccessPoint = USE_RANDOM_ACCESS_POINT_FLAG,
    HasRandomAccessUnitsOnly = HAS_RANDOM_ACCESS_UNITS_ONLY_FLAG,
    UsePadding = USE_PADDING_FLAG,
    UseTimestamps = USE_TIMESTAMPS_FLAG,
    UseIdle = USE_IDLE_FLAG,
    UseDuration = USE_DURATION_FLAG,
}

/// Sync Layer configuration descriptor (`sl_config_descriptor_t`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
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

/// Decoded Sync Layer packet header (`sl_header_data`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlHeaderData {
    pub size: usize,
    pub au_start: bool,
    pub au_end: bool,
    pub dts: VlcTick,
    pub pts: VlcTick,
}

impl Default for SlHeaderData {
    fn default() -> Self {
        Self {
            size: 0,
            au_start: false,
            au_end: false,
            dts: VLC_TICK_INVALID,
            pts: VLC_TICK_INVALID,
        }
    }
}

/// Decoder configuration descriptor (`decoder_config_descriptor_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DecoderConfigDescriptor {
    pub object_type_indication: u8,
    pub stream_type: u8,
    pub extra: Vec<u8>,
}

/// Elementary Stream descriptor (`es_mpeg4_descriptor_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EsMpeg4Descriptor {
    pub ok: bool,
    pub es_id: u16,
    pub url: Option<String>,
    pub dec_descr: DecoderConfigDescriptor,
    pub sl_descr: SlConfigDescriptor,
}

/// Object Descriptor / Initial Object Descriptor (`od_descriptor_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OdDescriptor {
    pub id: u16,
    pub url: Option<String>,
    pub es_descr: Vec<EsMpeg4Descriptor>,
}

/// Collection of active Object Descriptors sorted by `id` (`od_descriptors_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OdDescriptors {
    pub version: i32,
    pub objects: Vec<OdDescriptor>,
}

impl OdDescriptors {
    /// Create an empty descriptor table.
    pub fn new() -> Self {
        Self::default()
    }

    /// Look up an Object Descriptor by its 10-bit `id`.
    pub fn find(&self, id: u16) -> Option<&OdDescriptor> {
        self.objects
            .binary_search_by_key(&id, |d| d.id)
            .ok()
            .map(|idx| &self.objects[idx])
    }
}

/// Bitstream reader mirroring `vlc_bits.h` (`bs_t`).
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

    fn error(&self) -> bool {
        self.error
    }

    fn pos(&self) -> usize {
        self.bit_pos
    }

    fn skip(&mut self, count: usize) {
        if count == 0 {
            return;
        }
        let total_bits = self.data.len().saturating_mul(8);
        match self.bit_pos.checked_add(count) {
            Some(next) if next <= total_bits => {
                self.bit_pos = next;
            }
            _ => {
                self.bit_pos = total_bits;
                self.error = true;
            }
        }
    }

    fn read(&mut self, mut count: u8) -> u32 {
        let mut drop_bits = 0u8;
        if count > 32 {
            drop_bits = count - 32;
            count = 32;
        }
        let total_bits = self.data.len().saturating_mul(8);
        let mut result = 0u32;
        while count > 0 {
            if self.bit_pos >= total_bits {
                self.error = true;
                break;
            }
            let byte_idx = self.bit_pos / 8;
            let bit_offset = (self.bit_pos % 8) as u8;
            let avail = 8 - bit_offset;
            let take = count.min(avail);
            let shift = avail - take;
            let mask = ((1u16 << take) - 1) as u8;
            let bits = (self.data[byte_idx] >> shift) & mask;
            result = (result << take) | u32::from(bits);
            self.bit_pos += usize::from(take);
            count -= take;
        }
        if drop_bits > 0 {
            self.skip(usize::from(drop_bits));
        }
        result
    }

    fn read1(&mut self) -> u32 {
        self.read(1)
    }
}

/// Convert `samples` at `samp_rate` to `VlcTick` (`vlc_tick_from_samples`).
fn vlc_tick_from_samples(samples: u64, samp_rate: u32) -> VlcTick {
    if samp_rate == 0 {
        return 0;
    }
    let num = (samples as i64 as i128).saturating_mul(i128::from(CLOCK_FREQ));
    (num / i128::from(samp_rate)) as VlcTick
}

/// Decode expandable ISO 14496-1 descriptor size (up to 4 continuation bytes, 7 bits each).
fn od_descriptor_length(data: &mut &[u8]) -> usize {
    let mut b: u8 = 0x80;
    let mut len: usize = 0;

    let bytes = data.len().min(4);
    for _ in 0..bytes {
        if (b & 0x80) == 0 {
            break;
        }
        b = data[0];
        *data = &data[1..];
        len = (len << 7) + usize::from(b & 0x7f);
    }

    len.min(data.len())
}

/// Read up to `bytes` big-endian bytes from `data`, advancing the slice.
fn od_get_bytes(data: &mut &[u8], bytes: usize) -> u32 {
    let count = data.len().min(bytes);
    let mut res = 0u32;
    for &b in &data[..count] {
        res = (res << 8) | u32::from(b);
    }
    *data = &data[count..];
    res
}

/// Read a 1-byte length-prefixed URL string (`strndup` semantics).
fn od_get_url(data: &mut &[u8]) -> String {
    let len = (od_get_bytes(data, 1) as usize).min(data.len());
    let raw = &data[..len];
    *data = &data[len..];
    let nul_terminated = raw.split(|&b| b == 0).next().unwrap_or(&[]);
    String::from_utf8_lossy(nul_terminated).into_owned()
}

/// Target destination for `od_desc_read` (safe replacement for `od_read_params_t` union).
enum OdReadTarget<'a> {
    OdList(&'a mut Vec<OdDescriptor>),
    EsList(&'a mut Vec<EsMpeg4Descriptor>),
    DecConfig(&'a mut DecoderConfigDescriptor),
    SlConfig(&'a mut SlConfigDescriptor),
}

fn od_sl_desc_read(mut data: &[u8], sl_descr: &mut SlConfigDescriptor) -> bool {
    /* Only stored when it is valid: the ES is kept without it */
    let mut sl = *sl_descr;

    let predefined = od_get_bytes(&mut data, 1) as u8;
    match predefined {
        SL_PREDEFINED_CUSTOM => {
            if data.len() < 15 {
                return false;
            }
            sl.flags = od_get_bytes(&mut data, 1) as u8;
            sl.timestamp_resolution = od_get_bytes(&mut data, 4);
            sl.ocr_resolution = od_get_bytes(&mut data, 4);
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
            sl.au_seqnum_length = ((i16_val >> 7) & 0x1f) as u8;
            if sl.au_seqnum_length > 16 {
                return false;
            }
            sl.packet_seqnum_length = ((i16_val >> 2) & 0x1f) as u8;
            if sl.packet_seqnum_length > 16 {
                return false;
            }
        }
        SL_PREDEFINED_NULL => {
            sl = SlConfigDescriptor::default();
            sl.timestamp_resolution = 1000;
            sl.timestamp_length = 32;
        }
        SL_PREDEFINED_MP4 => {
            sl = SlConfigDescriptor::default();
            sl.flags = USE_TIMESTAMPS_FLAG;
        }
        _ => return false,
    }

    if (sl.flags & USE_DURATION_FLAG) != 0 {
        if data.len() < 8 {
            return false;
        }
        sl.timescale = od_get_bytes(&mut data, 4);
        sl.accessunit_duration = od_get_bytes(&mut data, 2) as u16;
        sl.compositionunit_duration = od_get_bytes(&mut data, 2) as u16;
    }

    if (sl.flags & USE_TIMESTAMPS_FLAG) == 0 {
        let mut s = BitReader::new(data);
        sl.startdecoding_timestamp = u64::from(s.read(sl.timestamp_length));
        sl.startcomposition_timestamp = u64::from(s.read(sl.timestamp_length));
    }

    *sl_descr = sl;
    true
}

fn od_dec_specific_desc_read(data: &[u8], dec_config: &mut DecoderConfigDescriptor) -> bool {
    if data.is_empty() {
        dec_config.extra.clear();
        return false;
    }
    dec_config.extra = data.to_vec();
    true
}

fn od_dec_config_desc_read(mut data: &[u8], dec_config: &mut DecoderConfigDescriptor) -> bool {
    if data.len() < 13 {
        return false;
    }

    dec_config.object_type_indication = od_get_bytes(&mut data, 1) as u8;
    let flags = od_get_bytes(&mut data, 1) as u8;
    dec_config.stream_type = flags >> 2;

    od_get_bytes(&mut data, 3); // bufferSizeDB
    od_get_bytes(&mut data, 4); // maxBitrate
    od_get_bytes(&mut data, 4); // avgBitrate

    // Optional DecoderSpecificDescr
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

    es_descr.es_id = od_get_bytes(&mut data, 2) as u16;
    let flags = od_get_bytes(&mut data, 1) as u8;

    if ((flags >> 7) & 0x01) != 0 {
        if data.len() < 2 {
            return false;
        }
        od_get_bytes(&mut data, 2); // dependOn_es_id
    }

    if ((flags >> 6) & 0x01) != 0 {
        es_descr.url = Some(od_get_url(&mut data));
    }

    if ((flags >> 5) & 0x01) != 0 {
        if data.len() < 2 {
            return false;
        }
        od_get_bytes(&mut data, 2); // OCR_es_id
    }

    // DecoderConfigDescr (required)
    if od_desc_read(
        &mut data,
        OD_TAG_DEC_CONFIG_DESCR,
        1,
        OdReadTarget::DecConfig(&mut es_descr.dec_descr),
    ) != 1
    {
        return false;
    }

    // SLDescr (optional)
    let _ = od_desc_read(
        &mut data,
        OD_TAG_SL_DESCR,
        1,
        OdReadTarget::SlConfig(&mut es_descr.sl_descr),
    );

    es_descr.ok = true;
    true
}

fn od_initial_object_desc_read(mut data: &[u8], iod: &mut OdDescriptor) -> bool {
    if data.len() < 3 + 5 + 2 {
        return false;
    }

    let id_hi = od_get_bytes(&mut data, 1) as u16;
    let flags = od_get_bytes(&mut data, 1) as u8;
    iod.id = (id_hi << 2) | (u16::from(flags) >> 6);

    if ((flags >> 5) & 0x01) != 0 {
        iod.url = Some(od_get_url(&mut data));
        return true; // leaves out unparsed remaining extdescr
    }

    if data.len() < 5 + 2 {
        return false;
    }

    // Profile Level Indication: OD, scene, audio, visual, graphics
    for _ in 0..5 {
        od_get_bytes(&mut data, 1);
    }

    // 1..255 ESdescr
    let desc_count = od_desc_read(
        &mut data,
        OD_TAG_ES_DESCR,
        ES_DESCRIPTOR_COUNT,
        OdReadTarget::EsList(&mut iod.es_descr),
    );
    desc_count > 0
}

fn od_object_descriptor_read(mut data: &[u8], od: &mut OdDescriptor) -> bool {
    if data.len() < 3 + 2 {
        return false;
    }

    let id_hi = od_get_bytes(&mut data, 1) as u16;
    let flags = od_get_bytes(&mut data, 1) as u8;
    od.id = (id_hi << 2) | (u16::from(flags) >> 6);

    if ((flags >> 5) & 0x01) != 0 {
        od.url = Some(od_get_url(&mut data));
        return true;
    }

    if data.len() < 2 {
        return false;
    }

    // 1..255 ESdescr
    let desc_count = od_desc_read(
        &mut data,
        OD_TAG_ES_DESCR,
        ES_DESCRIPTOR_COUNT,
        OdReadTarget::EsList(&mut od.es_descr),
    );
    desc_count > 0
}

fn od_desc_read(
    data: &mut &[u8],
    target_tag: u8,
    max_desc: usize,
    mut target: OdReadTarget<'_>,
) -> usize {
    let mut read_count = 0usize;

    for _ in 0..max_desc {
        if data.len() <= 2 {
            break;
        }
        let tag = od_get_bytes(data, 1) as u8;
        let length = od_descriptor_length(data);
        if target_tag != tag || length > data.len() {
            break;
        }

        let descriptor_data = &data[..length];
        let ok = match (tag, &mut target) {
            (OD_TAG_OBJECT_DESCR, OdReadTarget::OdList(list)) => {
                let mut od = OdDescriptor::default();
                if od_object_descriptor_read(descriptor_data, &mut od) {
                    list.push(od);
                    true
                } else {
                    false
                }
            }
            (OD_TAG_INITIAL_OBJECT_DESCR, OdReadTarget::OdList(list)) => {
                let mut iod = OdDescriptor::default();
                if od_initial_object_desc_read(descriptor_data, &mut iod) {
                    list.push(iod);
                    true
                } else {
                    false
                }
            }
            (OD_TAG_ES_DESCR, OdReadTarget::EsList(list)) => {
                let mut es = EsMpeg4Descriptor::default();
                if od_es_desc_read(descriptor_data, &mut es) {
                    list.push(es);
                    true
                } else {
                    false
                }
            }
            (OD_TAG_DEC_CONFIG_DESCR, OdReadTarget::DecConfig(dec_cfg)) => {
                od_dec_config_desc_read(descriptor_data, dec_cfg)
            }
            (OD_TAG_DEC_SPECIFIC_DESCR, OdReadTarget::DecConfig(dec_cfg)) => {
                od_dec_specific_desc_read(descriptor_data, dec_cfg)
            }
            (OD_TAG_SL_DESCR, OdReadTarget::SlConfig(sl_cfg)) => {
                od_sl_desc_read(descriptor_data, sl_cfg)
            }
            _ => return 0,
        };

        if !ok {
            return read_count;
        }

        *data = &data[length..];
        read_count += 1;
    }

    read_count
}

fn od_init(mut data: &[u8], start_tag: u8, min: usize, max: usize) -> Option<Vec<OdDescriptor>> {
    let mut ods = Vec::new();
    let read = od_desc_read(&mut data, start_tag, max, OdReadTarget::OdList(&mut ods));
    if read < min {
        return None;
    }
    Some(ods)
}

/// Parse an MPEG-4 Initial Object Descriptor (IOD) payload (`IODNew`).
///
/// Handles the 2-byte IOD header (`iod_scope` + `iod_label`), including
/// compatibility with legacy VLC streams missing the leading `iod_scope` byte.
pub fn iod_new(data: &[u8]) -> Option<OdDescriptor> {
    if data.len() < 4 {
        return None;
    }

    let mut rest = data;
    let mut iod_scope = od_get_bytes(&mut rest, 1) as u8;
    let after_first = rest;
    let iod_label = od_get_bytes(&mut rest, 1) as u8;
    if iod_label == 0x02 {
        // Old VLC's buggy implementation of the OD_descriptor: missing front iod scope byte.
        iod_scope = 0x10;
        rest = after_first; // next byte must be tag 0x02
    }

    if iod_scope != 0x10 && iod_scope != 0x11 {
        // Only program-unique (0x10) or transport-unique (0x11) scopes are valid.
        return None;
    }

    let mut ods = od_init(rest, OD_TAG_INITIAL_OBJECT_DESCR, 1, 1)?;
    ods.pop()
}

/// Release an `OdDescriptor` (`ODFree` compatibility helper; Rust drops automatically).
pub fn od_free(_iod: OdDescriptor) {}

/// Decode an ISO 14496-1 Sync Layer (SL) packet header (`DecodeSLHeader`).
pub fn decode_sl_header(data: &[u8], sl: &SlConfigDescriptor) -> SlHeaderData {
    let mut ret = SlHeaderData::default();
    let mut s = BitReader::new(data);

    let mut has_ocr = false;
    let mut is_idle = false;
    let mut has_padding = false;
    let mut padding: u8 = 0;

    if (sl.flags & USE_ACCESS_UNIT_START_FLAG) != 0 {
        ret.au_start = s.read1() != 0;
    }
    if (sl.flags & USE_ACCESS_UNIT_END_FLAG) != 0 {
        ret.au_end = s.read1() != 0;
    }
    if sl.ocr_length > 0 {
        has_ocr = s.read1() != 0;
    }
    if (sl.flags & USE_IDLE_FLAG) != 0 {
        is_idle = s.read1() != 0;
    }
    if (sl.flags & USE_PADDING_FLAG) != 0 {
        has_padding = s.read1() != 0;
    }

    if !ret.au_end && !ret.au_start {
        ret.au_end = true;
        ret.au_start = true;
    }

    if has_padding {
        padding = s.read(3) as u8;
    }

    // Optional fields: when not idle and not only padding
    if !is_idle && (!has_padding || padding == 0) {
        let mut has_dts = false;
        let mut has_cts = false;
        let mut has_instant_bitrate = false;

        s.skip(usize::from(sl.packet_seqnum_length));

        if sl.degradation_priority_length != 0 && s.read1() != 0 {
            s.skip(usize::from(sl.degradation_priority_length));
        }

        if has_ocr {
            s.skip(usize::from(sl.ocr_length));
        }

        if ret.au_start {
            if (sl.flags & USE_RANDOM_ACCESS_POINT_FLAG) != 0 {
                let _ = s.read1();
            }

            s.skip(usize::from(sl.au_seqnum_length));

            if (sl.flags & USE_TIMESTAMPS_FLAG) != 0 {
                has_dts = s.read1() != 0;
                has_cts = s.read1() != 0;
            }

            if sl.instant_bitrate_length != 0 {
                has_instant_bitrate = s.read1() != 0;
            }

            for (has_ts, target) in [(has_dts, &mut ret.dts), (has_cts, &mut ret.pts)] {
                if !has_ts {
                    continue;
                }
                let mut val = u64::from(s.read(sl.timestamp_length.min(32)));
                if sl.timestamp_length > 32 {
                    let bits = (sl.timestamp_length - 32).clamp(1, 32);
                    val <<= bits;
                    val |= u64::from(s.read(bits));
                }
                if sl.timestamp_resolution != 0 {
                    *target = VLC_TICK_0 + vlc_tick_from_samples(val, sl.timestamp_resolution);
                }
            }

            s.skip(usize::from(sl.au_length));

            if has_instant_bitrate {
                s.skip(usize::from(sl.instant_bitrate_length));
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

fn object_descr_update_command_read(ods: &mut OdDescriptors, data: &[u8]) {
    let Some(ods_read) = od_init(data, OD_TAG_OBJECT_DESCR, 1, 255) else {
        return;
    };
    for od in ods_read {
        match ods.objects.binary_search_by_key(&od.id, |d| d.id) {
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
    let mut s = BitReader::new(data);
    let count = (data.len() * 8) / 10;
    for _ in 0..count {
        let id = s.read(10) as u16;
        if let Ok(pos) = ods.objects.binary_search_by_key(&id, |d| d.id) {
            ods.objects.remove(pos);
        }
    }
}

/// Decode one or more MPEG-4 Object Descriptor commands (`DecodeODCommand`).
pub fn decode_od_command(ods: &mut OdDescriptors, mut data: &[u8]) {
    while !data.is_empty() {
        let tag = od_get_bytes(&mut data, 1) as u8;
        let length = od_descriptor_length(&mut data);
        if length == 0 || length > data.len() {
            break;
        }
        let cmd_data = &data[..length];
        match tag {
            OD_TAG_OBJECT_DESCR_UPDATE => {
                object_descr_update_command_read(ods, cmd_data);
            }
            OD_TAG_OBJECT_DESCR_REMOVE => {
                object_descr_remove_command_read(ods, cmd_data);
            }
            _ => {}
        }
        data = &data[length..];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_es_descr(es_id: u16, object_type: u8, stream_type: u8, extra: &[u8]) -> Vec<u8> {
        let mut dec_spec = Vec::new();
        if !extra.is_empty() {
            dec_spec.push(OD_TAG_DEC_SPECIFIC_DESCR);
            dec_spec.push(extra.len() as u8);
            dec_spec.extend_from_slice(extra);
        }

        let mut dec_cfg = Vec::new();
        dec_cfg.push(OD_TAG_DEC_CONFIG_DESCR);
        dec_cfg.push((13 + dec_spec.len()) as u8);
        dec_cfg.push(object_type);
        dec_cfg.push((stream_type << 2) | 0x01);
        dec_cfg.extend_from_slice(&[0x00, 0x10, 0x00]); // bufferSizeDB
        dec_cfg.extend_from_slice(&0x0001_0000u32.to_be_bytes()); // maxBitrate
        dec_cfg.extend_from_slice(&0x0000_8000u32.to_be_bytes()); // avgBitrate
        dec_cfg.extend_from_slice(&dec_spec);

        let sl_cfg = [OD_TAG_SL_DESCR, 1, SL_PREDEFINED_MP4];

        let mut es = Vec::new();
        es.push(OD_TAG_ES_DESCR);
        es.push((3 + dec_cfg.len() + sl_cfg.len()) as u8);
        es.extend_from_slice(&es_id.to_be_bytes());
        es.push(0x00); // flags
        es.extend_from_slice(&dec_cfg);
        es.extend_from_slice(&sl_cfg);
        es
    }

    #[test]
    fn test_iod_new_standard_and_legacy_scope() {
        let es = build_es_descr(0x0042, 0x40, 0x05, &[0x12, 0x10]);

        let mut iod_body = Vec::new();
        // ObjectDescriptorID = 1 (10 bits: 0x00, 0x40 | reserved 0x1f -> 0x5f)
        iod_body.push(0x00);
        iod_body.push(0x5f);
        // 5 profile level indication bytes
        iod_body.extend_from_slice(&[0xff, 0xff, 0xfe, 0xfe, 0xff]);
        iod_body.extend_from_slice(&es);

        // Standard IOD: scope 0x10, label 0x00, tag 0x02, length, body
        let mut standard = vec![0x10, 0x00, OD_TAG_INITIAL_OBJECT_DESCR, iod_body.len() as u8];
        standard.extend_from_slice(&iod_body);

        let parsed = iod_new(&standard).expect("standard IOD must parse");
        assert_eq!(parsed.id, 1);
        assert_eq!(parsed.url, None);
        assert_eq!(parsed.es_descr.len(), 1);
        assert!(parsed.es_descr[0].ok);
        assert_eq!(parsed.es_descr[0].es_id, 0x0042);
        assert_eq!(parsed.es_descr[0].dec_descr.object_type_indication, 0x40);
        assert_eq!(parsed.es_descr[0].dec_descr.stream_type, 0x05);
        assert_eq!(parsed.es_descr[0].dec_descr.extra, vec![0x12, 0x10]);
        assert_eq!(parsed.es_descr[0].sl_descr.flags, USE_TIMESTAMPS_FLAG);

        // Legacy VLC IOD: missing scope byte (label=0x00 followed directly by tag 0x02)
        let mut legacy = vec![0x00, OD_TAG_INITIAL_OBJECT_DESCR, iod_body.len() as u8];
        legacy.extend_from_slice(&iod_body);
        let legacy_parsed = iod_new(&legacy).expect("legacy IOD must parse");
        assert_eq!(legacy_parsed, parsed);

        // Reserved scope 0x00 (when not followed by 0x02) must be rejected
        let mut bad_scope = vec![0x00, 0x01, OD_TAG_INITIAL_OBJECT_DESCR, iod_body.len() as u8];
        bad_scope.extend_from_slice(&iod_body);
        assert!(iod_new(&bad_scope).is_none());
    }

    #[test]
    fn test_decode_sl_header_timestamps_and_padding() {
        let sl = SlConfigDescriptor {
            flags: USE_ACCESS_UNIT_START_FLAG
                | USE_ACCESS_UNIT_END_FLAG
                | USE_TIMESTAMPS_FLAG
                | USE_PADDING_FLAG,
            timestamp_resolution: 90_000,
            timestamp_length: 33,
            ..Default::default()
        };

        // Build SL header bits:
        // au_start=1, au_end=0, has_padding=0,
        // has_dts=1, has_cts=1,
        // dts=90_000 (1s in 90kHz, 33 bits), cts=180_000 (2s in 90kHz, 33 bits)
        // Total bits = 1 + 1 + 1 + 1 + 1 + 33 + 33 = 71 bits -> 9 bytes
        let mut bits: Vec<u8> = vec![0u8; 9];
        let mut write_bit = |pos: usize, val: u8| {
            if val != 0 {
                bits[pos / 8] |= 1 << (7 - (pos % 8));
            }
        };
        write_bit(0, 1); // au_start
        write_bit(1, 0); // au_end
        write_bit(2, 0); // has_padding
        write_bit(3, 1); // has_dts
        write_bit(4, 1); // has_cts
        let dts_val: u64 = 90_000;
        let cts_val: u64 = 180_000;
        for i in 0..33 {
            write_bit(5 + i, ((dts_val >> (32 - i)) & 1) as u8);
            write_bit(5 + 33 + i, ((cts_val >> (32 - i)) & 1) as u8);
        }

        let hdr = decode_sl_header(&bits, &sl);
        assert!(hdr.au_start);
        assert!(!hdr.au_end);
        assert_eq!(hdr.size, 9);
        assert_eq!(hdr.dts, VLC_TICK_0 + CLOCK_FREQ);
        assert_eq!(hdr.pts, VLC_TICK_0 + 2 * CLOCK_FREQ);

        // Truncated buffer triggers bs_error -> size == data.len()
        let truncated = decode_sl_header(&bits[..4], &sl);
        assert_eq!(truncated.size, 4);

        // All-padding packet (has_padding=1, padding=0) -> size == data.len()
        let all_pad = [0b1110_0000, 0xAA, 0xBB];
        let pad_hdr = decode_sl_header(&all_pad, &sl);
        assert_eq!(pad_hdr.size, all_pad.len());
    }

    #[test]
    fn test_decode_od_command_update_and_remove() {
        let es1 = build_es_descr(10, 0x20, 0x04, &[0x01, 0x02]);
        let es2 = build_es_descr(20, 0x40, 0x05, &[0x11, 0x90]);

        let make_od = |id: u16, es: &[u8]| -> Vec<u8> {
            let mut body = Vec::new();
            body.push((id >> 2) as u8);
            body.push(((id & 0x03) << 6) as u8);
            body.extend_from_slice(es);
            let mut out = vec![OD_TAG_OBJECT_DESCR, body.len() as u8];
            out.extend_from_slice(&body);
            out
        };

        // Insert ID 30 and ID 10 in one Update command -> should be sorted [10, 30]
        let od30 = make_od(30, &es2);
        let od10 = make_od(10, &es1);
        let mut update_cmd = vec![OD_TAG_OBJECT_DESCR_UPDATE, (od30.len() + od10.len()) as u8];
        update_cmd.extend_from_slice(&od30);
        update_cmd.extend_from_slice(&od10);

        let mut table = OdDescriptors::new();
        decode_od_command(&mut table, &update_cmd);
        assert_eq!(table.objects.len(), 2);
        assert_eq!(table.objects[0].id, 10);
        assert_eq!(table.objects[1].id, 30);
        assert_eq!(table.find(10).unwrap().es_descr[0].es_id, 10);

        // Update ID 10 in place with es2
        let od10_new = make_od(10, &es2);
        let mut update_10 = vec![OD_TAG_OBJECT_DESCR_UPDATE, od10_new.len() as u8];
        update_10.extend_from_slice(&od10_new);
        decode_od_command(&mut table, &update_10);
        assert_eq!(table.objects.len(), 2);
        assert_eq!(table.find(10).unwrap().es_descr[0].es_id, 20);

        // Remove ID 10 (10-bit ID in 2 bytes: 10 << 6 = 0x0280)
        let remove_payload = (10u16 << 6).to_be_bytes();
        let mut remove_cmd = vec![OD_TAG_OBJECT_DESCR_REMOVE, 2];
        remove_cmd.extend_from_slice(&remove_payload);
        decode_od_command(&mut table, &remove_cmd);
        assert_eq!(table.objects.len(), 1);
        assert!(table.find(10).is_none());
        assert_eq!(table.objects[0].id, 30);
    }

    #[test]
    fn test_multibyte_descriptor_length_and_url() {
        // Test expandable 2-byte length (0x81, 0x05 => 133 bytes) via od_descriptor_length
        let mut buf = [0u8; 135];
        buf[0] = 0x81;
        buf[1] = 0x05;
        let mut slice: &[u8] = &buf;
        let len = od_descriptor_length(&mut slice);
        assert_eq!(len, 133);
        assert_eq!(slice.len(), 133);

        // Test URL-carrying ObjectDescriptor (url flag = bit 5 => 0x20)
        let url = b"https://example.org/stream";
        let mut od_body = vec![0x01, 0x20, url.len() as u8]; // id = 4, url flag = 1
        od_body.extend_from_slice(url);
        let mut cmd = vec![OD_TAG_OBJECT_DESCR_UPDATE, (2 + od_body.len()) as u8];
        cmd.push(OD_TAG_OBJECT_DESCR);
        cmd.push(od_body.len() as u8);
        cmd.extend_from_slice(&od_body);

        let mut table = OdDescriptors::new();
        decode_od_command(&mut table, &cmd);
        let od = table.find(4).expect("URL OD must be present");
        assert_eq!(od.url.as_deref(), Some("https://example.org/stream"));
    }
}
