//! Pure-Rust port of `videolan/vlc` `modules/access/mms/asf.c`
//! (and accompanying definitions from `modules/access/mms/asf.h`,
//! `modules/access/mms/buffer.c`, and `modules/demux/asf/libasf_guid.h`).
//!
//! Copyright (C) 2001-2004 VLC authors and VideoLAN
//! Authors: Laurent Aimar <fenrir@via.ecp.fr>
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

#[allow(unused_imports)]
use crate::prelude::*;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

/// Maximum number of ASF streams indexed by 7-bit stream ID (`0..128`).
pub const ASF_MAX_STREAMS: usize = 128;

/// Codec category for ASF video streams (`ASF_CODEC_TYPE_VIDEO`).
pub const ASF_CODEC_TYPE_VIDEO: i32 = 0x0001;
/// Codec category for ASF audio streams (`ASF_CODEC_TYPE_AUDIO`).
pub const ASF_CODEC_TYPE_AUDIO: i32 = 0x0002;
/// Codec category for unknown/other ASF streams (`ASF_CODEC_TYPE_UNKNOWN`).
pub const ASF_CODEC_TYPE_UNKNOWN: i32 = 0xffff;

/// Microsoft/VLC GUID structure (`vlc_guid_t` / `GUID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcGuid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl VlcGuid {
    /// Construct a GUID from its canonical fields.
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }

    /// Serialize this GUID in standard mixed-endian ASF wire order.
    pub fn to_wire_bytes(self) -> [u8; 16] {
        let mut out = [0u8; 16];
        out[0..4].copy_from_slice(&self.data1.to_le_bytes());
        out[4..6].copy_from_slice(&self.data2.to_le_bytes());
        out[6..8].copy_from_slice(&self.data3.to_le_bytes());
        out[8..16].copy_from_slice(&self.data4);
        out
    }
}

/// Compare two GUIDs for equality (`guidcmp`).
pub fn guidcmp(a: &VlcGuid, b: &VlcGuid) -> bool {
    a == b
}

/// ASF top-level Header Object GUID (`asf_object_header_guid`).
pub const ASF_OBJECT_HEADER_GUID: VlcGuid = VlcGuid::new(
    0x75B22630,
    0x668E,
    0x11CF,
    [0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE, 0x6C],
);

/// ASF File Properties Object GUID (`asf_object_file_properties_guid`).
pub const ASF_OBJECT_FILE_PROPERTIES_GUID: VlcGuid = VlcGuid::new(
    0x8cabdca1,
    0xa947,
    0x11cf,
    [0x8e, 0xe4, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65],
);

/// ASF Stream Properties Object GUID (`asf_object_stream_properties_guid`).
pub const ASF_OBJECT_STREAM_PROPERTIES_GUID: VlcGuid = VlcGuid::new(
    0xB7DC0791,
    0xA9B7,
    0x11CF,
    [0x8E, 0xE6, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65],
);

/// ASF Header Extension Object GUID (`asf_object_header_extension_guid`).
pub const ASF_OBJECT_HEADER_EXTENSION_GUID: VlcGuid = VlcGuid::new(
    0x5FBF03B5,
    0xA92E,
    0x11CF,
    [0x8E, 0xE3, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65],
);

/// ASF Extended Stream Properties Object GUID (`asf_object_extended_stream_properties_guid`).
pub const ASF_OBJECT_EXTENDED_STREAM_PROPERTIES_GUID: VlcGuid = VlcGuid::new(
    0x14E6A5CB,
    0xC672,
    0x4332,
    [0x83, 0x99, 0xA9, 0x69, 0x52, 0x06, 0x5B, 0x5A],
);

/// ASF Audio Media Stream Type GUID (`asf_object_stream_type_audio`).
pub const ASF_OBJECT_STREAM_TYPE_AUDIO: VlcGuid = VlcGuid::new(
    0xF8699E40,
    0x5B4D,
    0x11CF,
    [0xA8, 0xFD, 0x00, 0x80, 0x5F, 0x5C, 0x44, 0x2B],
);

/// ASF Video Media Stream Type GUID (`asf_object_stream_type_video`).
pub const ASF_OBJECT_STREAM_TYPE_VIDEO: VlcGuid = VlcGuid::new(
    0xbc19efc0,
    0x5B4D,
    0x11CF,
    [0xA8, 0xFD, 0x00, 0x80, 0x5F, 0x5C, 0x44, 0x2B],
);

/// ASF Stream Bitrate Properties Object GUID (`asf_object_stream_bitrate_properties`).
pub const ASF_OBJECT_STREAM_BITRATE_PROPERTIES: VlcGuid = VlcGuid::new(
    0x7BF875CE,
    0x468D,
    0x11D1,
    [0x8D, 0x82, 0x00, 0x60, 0x97, 0xC9, 0xA2, 0xB2],
);

/// Per-stream metadata parsed from an ASF header (`asf_stream_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AsfStream {
    /// `ASF_CODEC_TYPE_VIDEO`, `ASF_CODEC_TYPE_AUDIO`, or `ASF_CODEC_TYPE_UNKNOWN`.
    pub cat: i32,
    /// Stream bitrate in bits/s, or `-1` if unknown.
    pub bitrate: i32,
    /// Non-zero (`1`) when selected by `asf_stream_select`, `0` otherwise.
    pub selected: i32,
}

impl Default for AsfStream {
    fn default() -> Self {
        Self {
            cat: ASF_CODEC_TYPE_UNKNOWN,
            bitrate: -1,
            selected: 0,
        }
    }
}

impl AsfStream {
    /// Map the ASF codec category integer into `EsCategory`.
    pub const fn es_category(self) -> EsCategory {
        match self.cat {
            ASF_CODEC_TYPE_VIDEO => EsCategory::Video,
            ASF_CODEC_TYPE_AUDIO => EsCategory::Audio,
            _ => EsCategory::Unknown,
        }
    }
}

/// Parsed ASF header summary (`asf_header_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AsfHeader {
    pub file_size: i64,
    pub data_packets_count: i64,
    pub min_data_packet_size: i32,
    pub stream: [AsfStream; ASF_MAX_STREAMS],
}

impl Default for AsfHeader {
    fn default() -> Self {
        Self {
            file_size: 0,
            data_packets_count: 0,
            min_data_packet_size: 0,
            stream: [AsfStream::default(); ASF_MAX_STREAMS],
        }
    }
}

/// Read-only cursor mirroring `var_buffer_t` read operations from `buffer.c`.
struct VarBufferReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> VarBufferReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn remain(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    fn read_empty(&self) -> bool {
        self.pos >= self.data.len()
    }

    fn get8(&mut self) -> u8 {
        if self.pos >= self.data.len() {
            return 0;
        }
        let b = self.data[self.pos];
        self.pos += 1;
        b
    }

    fn get16(&mut self) -> u16 {
        let b1 = self.get8() as u16;
        let b2 = self.get8() as u16;
        b1 | (b2 << 8)
    }

    fn get32(&mut self) -> u32 {
        let w1 = self.get16() as u32;
        let w2 = self.get16() as u32;
        w1 | (w2 << 16)
    }

    fn get64(&mut self) -> u64 {
        let dw1 = self.get32() as u64;
        let dw2 = self.get32() as u64;
        dw1 | (dw2 << 32)
    }

    fn skip(&mut self, count: u64) {
        let step = count.min(self.remain() as u64) as usize;
        self.pos += step;
    }

    fn get_guid(&mut self) -> VlcGuid {
        let data1 = self.get32();
        let data2 = self.get16();
        let data3 = self.get16();
        let mut data4 = [0u8; 8];
        for slot in &mut data4 {
            *slot = self.get8();
        }
        VlcGuid {
            data1,
            data2,
            data3,
            data4,
        }
    }
}

static GUID_SEQ: AtomicU64 = AtomicU64::new(0);

fn next_pseudo_random_u64() -> u64 {
    let seq = GUID_SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let state = RandomState::new();
    let mut hasher = state.build_hasher();
    hasher.write_u64(seq);
    hasher.write_u64(nanos);
    hasher.finish()
}

/// Generate a client GUID for MMS negotiation (`GenerateGuid`).
///
/// Matches upstream VLC behavior: `Data1` is fixed to `0xbabac001`, and
/// `Data2`, `Data3`, and `Data4` are filled with pseudo-random bytes.
pub fn generate_guid(guid: &mut VlcGuid) {
    let r1 = next_pseudo_random_u64();
    let r2 = next_pseudo_random_u64();
    guid.data1 = 0xbabac001;
    guid.data2 = (r1 & 0xffff) as u16;
    guid.data3 = ((r1 >> 16) & 0xffff) as u16;
    guid.data4 = r2.to_le_bytes();
}

/// Parse an ASF header byte slice into `hdr` (`asf_HeaderParse`).
pub fn asf_header_parse(hdr: &mut AsfHeader, header: &[u8]) {
    hdr.file_size = 0;
    hdr.data_packets_count = 0;
    hdr.min_data_packet_size = 0;
    for stream in &mut hdr.stream {
        stream.cat = ASF_CODEC_TYPE_UNKNOWN;
        stream.selected = 0;
        stream.bitrate = -1;
    }

    let mut buffer = VarBufferReader::new(header);
    if buffer.remain() < 30 {
        return;
    }
    let root_guid = buffer.get_guid();
    if !guidcmp(&root_guid, &ASF_OBJECT_HEADER_GUID) {
        // Matches upstream VLC: logs nothing and proceeds past the 30-byte header preamble.
    }
    buffer.skip(30 - 16);

    loop {
        if buffer.remain() < 24 {
            return;
        }

        let guid = buffer.get_guid();
        let mut size = buffer.get64();
        if size < 24 || (buffer.remain() as u64) < size - 24 {
            return;
        }

        if guidcmp(&guid, &ASF_OBJECT_FILE_PROPERTIES_GUID) {
            const OBJECT_SIZE: u64 = 24 + 16 + 8 + 8 + 8 + 8 + 8 + 8 + 4 + 4;
            if size < OBJECT_SIZE {
                return;
            }
            buffer.skip(16);
            hdr.file_size = buffer.get64() as i64;
            buffer.skip(8);
            hdr.data_packets_count = buffer.get64() as i64;
            buffer.skip(8 + 8 + 8 + 4);
            hdr.min_data_packet_size = buffer.get32() as i32;

            buffer.skip(size - OBJECT_SIZE);
        } else if guidcmp(&guid, &ASF_OBJECT_HEADER_EXTENSION_GUID) {
            if size < 46 {
                return;
            }
            // Enter the header extension payload so embedded objects are parsed next.
            buffer.skip(46 - 24);
        } else if guidcmp(&guid, &ASF_OBJECT_EXTENDED_STREAM_PROPERTIES_GUID) {
            if size < 88 {
                return;
            }
            buffer.skip(84 - 24);

            let count1 = buffer.get16();
            let count2 = buffer.get16();
            let mut subsize: u64 = 88;

            for _ in 0..count1 {
                if size - subsize < 2 + 2 {
                    return;
                }
                let _ = buffer.get16();
                let len = buffer.get16() as u64;
                if size - subsize < 2 + 2 + len {
                    return;
                }
                buffer.skip(len);
                subsize += 4 + len;
            }

            for _ in 0..count2 {
                if size - subsize < 16 + 2 + 4 {
                    return;
                }
                buffer.skip(16 + 2);
                let len = buffer.get32() as u64;
                if size - subsize < len + 16 + 2 + 4 {
                    return;
                }
                buffer.skip(len);
                subsize += 16 + 2 + 4 + len;
            }

            // Skip trailing padding only if no embedded Stream Properties object follows.
            if size - subsize <= 24 {
                buffer.skip(size - subsize);
            }
        } else if guidcmp(&guid, &ASF_OBJECT_STREAM_PROPERTIES_GUID) {
            const OBJECT_SIZE: u64 = 24 + 32 + 16 + 1;
            if size < OBJECT_SIZE {
                return;
            }

            let stream_type = buffer.get_guid();
            buffer.skip(32);

            let stream_id = (buffer.get8() & 0x7f) as usize;
            buffer.skip(size - OBJECT_SIZE);

            if guidcmp(&stream_type, &ASF_OBJECT_STREAM_TYPE_VIDEO) {
                hdr.stream[stream_id].cat = ASF_CODEC_TYPE_VIDEO;
            } else if guidcmp(&stream_type, &ASF_OBJECT_STREAM_TYPE_AUDIO) {
                hdr.stream[stream_id].cat = ASF_CODEC_TYPE_AUDIO;
            } else {
                hdr.stream[stream_id].cat = ASF_CODEC_TYPE_UNKNOWN;
            }
        } else if guidcmp(&guid, &ASF_OBJECT_STREAM_BITRATE_PROPERTIES) {
            if size < 24 + 2 + 6 {
                return;
            }

            let mut count = buffer.get16();
            size -= 2;
            while count > 0 && size >= (24 + 6) {
                let stream_id = (buffer.get16() & 0x7f) as usize;
                hdr.stream[stream_id].bitrate = buffer.get32() as i32;
                count -= 1;
                size -= 6;
            }
            buffer.skip(size - 24);
        } else {
            // Skip unknown GUID object.
            buffer.skip(size - 24);
        }

        if buffer.read_empty() {
            return;
        }
    }
}

/// Evaluate whether candidate stream `idx` should replace the currently selected stream
/// for a given category, and update selection/total bitrate when it does.
fn try_select_category_stream(
    hdr: &mut AsfHeader,
    idx: usize,
    current_idx: &mut usize,
    bitrate_total: &mut i32,
    bitrate_max: i32,
) {
    let candidate_bitrate = hdr.stream[idx].bitrate;
    let should_select = if *current_idx == 0 {
        true
    } else {
        let current_bitrate = hdr.stream[*current_idx].bitrate;
        let projected_total =
            (*bitrate_total as i64) + (candidate_bitrate as i64) - (current_bitrate as i64);
        let upgrade_within_budget = candidate_bitrate > current_bitrate
            && (projected_total < (bitrate_max as i64) || bitrate_max == 0);
        let downgrade_to_fit =
            candidate_bitrate < current_bitrate && bitrate_max != 0 && *bitrate_total > bitrate_max;
        upgrade_within_budget || downgrade_to_fit
    };

    if !should_select {
        return;
    }

    if *current_idx > 0 {
        hdr.stream[*current_idx].selected = 0;
        if hdr.stream[*current_idx].bitrate > 0 {
            *bitrate_total = bitrate_total.saturating_sub(hdr.stream[*current_idx].bitrate);
        }
    }

    hdr.stream[idx].selected = 1;
    if candidate_bitrate > 0 {
        *bitrate_total = bitrate_total.saturating_add(candidate_bitrate);
    }
    *current_idx = idx;
}

/// Select streams in `hdr` according to bitrate budget and media flags (`asf_StreamSelect`).
pub fn asf_stream_select(
    hdr: &mut AsfHeader,
    bitrate_max: i32,
    all: bool,
    audio: bool,
    video: bool,
) {
    let mut i_audio: usize = 0;
    let mut i_video: usize = 0;
    let mut i_bitrate_total: i32 = 0;

    if all {
        for i in 1..ASF_MAX_STREAMS {
            if hdr.stream[i].cat != ASF_CODEC_TYPE_UNKNOWN {
                hdr.stream[i].selected = 1;
            }
        }
        return;
    }

    for stream in &mut hdr.stream {
        stream.selected = 0;
    }

    for i in 1..ASF_MAX_STREAMS {
        let cat = hdr.stream[i].cat;
        if cat == ASF_CODEC_TYPE_UNKNOWN {
            continue;
        } else if cat == ASF_CODEC_TYPE_AUDIO && audio {
            try_select_category_stream(
                hdr,
                i,
                &mut i_audio,
                &mut i_bitrate_total,
                bitrate_max,
            );
        } else if cat == ASF_CODEC_TYPE_VIDEO && video {
            try_select_category_stream(
                hdr,
                i,
                &mut i_video,
                &mut i_bitrate_total,
                bitrate_max,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push_object(buf: &mut Vec<u8>, guid: VlcGuid, payload: &[u8]) {
        let total_size = (24 + payload.len()) as u64;
        buf.extend_from_slice(&guid.to_wire_bytes());
        buf.extend_from_slice(&total_size.to_le_bytes());
        buf.extend_from_slice(payload);
    }

    fn make_stream_properties_payload(stream_type: VlcGuid, stream_id: u8) -> Vec<u8> {
        let mut p = Vec::new();
        p.extend_from_slice(&stream_type.to_wire_bytes());
        p.extend_from_slice(&[0u8; 32]);
        p.push(stream_id & 0x7f);
        p.extend_from_slice(&[0u8; 5]);
        p
    }

    #[test]
    fn test_generate_guid_has_vlc_prefix() {
        let mut g1 = VlcGuid::default();
        let mut g2 = VlcGuid::default();
        generate_guid(&mut g1);
        generate_guid(&mut g2);
        assert_eq!(g1.data1, 0xbabac001);
        assert_eq!(g2.data1, 0xbabac001);
        assert_ne!(g1, g2);
    }

    #[test]
    fn test_asf_header_parse_objects_and_extension() {
        let mut sub_objects = Vec::new();

        // File properties object (total size >= 96 -> payload >= 72)
        let mut file_prop = vec![0u8; 16];
        file_prop.extend_from_slice(&123_456u64.to_le_bytes()); // file_size
        file_prop.extend_from_slice(&[0u8; 8]);
        file_prop.extend_from_slice(&789u64.to_le_bytes()); // data_packets_count
        file_prop.extend_from_slice(&[0u8; 8 + 8 + 8 + 4]);
        file_prop.extend_from_slice(&4096u32.to_le_bytes()); // min_data_packet_size
        push_object(&mut sub_objects, ASF_OBJECT_FILE_PROPERTIES_GUID, &file_prop);

        // Stream 1 (video), Stream 2 (audio)
        push_object(
            &mut sub_objects,
            ASF_OBJECT_STREAM_PROPERTIES_GUID,
            &make_stream_properties_payload(ASF_OBJECT_STREAM_TYPE_VIDEO, 1),
        );
        push_object(
            &mut sub_objects,
            ASF_OBJECT_STREAM_PROPERTIES_GUID,
            &make_stream_properties_payload(ASF_OBJECT_STREAM_TYPE_AUDIO, 2),
        );

        // Bitrate properties for streams 1 and 2
        let mut bitrate_prop = Vec::new();
        bitrate_prop.extend_from_slice(&2u16.to_le_bytes());
        bitrate_prop.extend_from_slice(&1u16.to_le_bytes());
        bitrate_prop.extend_from_slice(&500_000u32.to_le_bytes());
        bitrate_prop.extend_from_slice(&2u16.to_le_bytes());
        bitrate_prop.extend_from_slice(&64_000u32.to_le_bytes());
        push_object(
            &mut sub_objects,
            ASF_OBJECT_STREAM_BITRATE_PROPERTIES,
            &bitrate_prop,
        );

        // Header extension containing an extended stream properties with embedded stream 3 (audio)
        let mut embedded_stream = Vec::new();
        push_object(
            &mut embedded_stream,
            ASF_OBJECT_STREAM_PROPERTIES_GUID,
            &make_stream_properties_payload(ASF_OBJECT_STREAM_TYPE_AUDIO, 3),
        );
        let mut ext_stream_payload = vec![0u8; 84 - 24];
        ext_stream_payload.extend_from_slice(&1u16.to_le_bytes()); // count1
        ext_stream_payload.extend_from_slice(&1u16.to_le_bytes()); // count2
        // count1 entry: u16 + u16 len + bytes
        ext_stream_payload.extend_from_slice(&0u16.to_le_bytes());
        ext_stream_payload.extend_from_slice(&2u16.to_le_bytes());
        ext_stream_payload.extend_from_slice(&[0xAA, 0xBB]);
        // count2 entry: 16 + 2 + u32 len + bytes
        ext_stream_payload.extend_from_slice(&[0u8; 18]);
        ext_stream_payload.extend_from_slice(&3u32.to_le_bytes());
        ext_stream_payload.extend_from_slice(&[1, 2, 3]);
        ext_stream_payload.extend_from_slice(&embedded_stream);

        let mut ext_payload = vec![0u8; 46 - 24];
        push_object(
            &mut ext_payload,
            ASF_OBJECT_EXTENDED_STREAM_PROPERTIES_GUID,
            &ext_stream_payload,
        );
        push_object(&mut sub_objects, ASF_OBJECT_HEADER_EXTENSION_GUID, &ext_payload);

        // Top-level header object (30-byte preamble + sub-objects)
        let mut full = Vec::new();
        full.extend_from_slice(&ASF_OBJECT_HEADER_GUID.to_wire_bytes());
        full.extend_from_slice(&((30 + sub_objects.len()) as u64).to_le_bytes());
        full.extend_from_slice(&5u32.to_le_bytes());
        full.extend_from_slice(&[0x01, 0x02]);
        full.extend_from_slice(&sub_objects);

        let mut hdr = AsfHeader::default();
        asf_header_parse(&mut hdr, &full);

        assert_eq!(hdr.file_size, 123_456);
        assert_eq!(hdr.data_packets_count, 789);
        assert_eq!(hdr.min_data_packet_size, 4096);
        assert_eq!(hdr.stream[1].cat, ASF_CODEC_TYPE_VIDEO);
        assert_eq!(hdr.stream[1].bitrate, 500_000);
        assert_eq!(hdr.stream[1].es_category(), EsCategory::Video);
        assert_eq!(hdr.stream[2].cat, ASF_CODEC_TYPE_AUDIO);
        assert_eq!(hdr.stream[2].bitrate, 64_000);
        assert_eq!(hdr.stream[2].es_category(), EsCategory::Audio);
        assert_eq!(hdr.stream[3].cat, ASF_CODEC_TYPE_AUDIO);
    }

    #[test]
    fn test_asf_header_parse_truncated_is_safe() {
        let mut hdr = AsfHeader {
            file_size: 999,
            data_packets_count: 10,
            min_data_packet_size: 512,
            ..AsfHeader::default()
        };
        asf_header_parse(&mut hdr, &[0u8; 10]);
        assert_eq!(hdr.file_size, 0);
        assert_eq!(hdr.data_packets_count, 0);
        assert_eq!(hdr.min_data_packet_size, 0);
        assert_eq!(hdr.stream[1].cat, ASF_CODEC_TYPE_UNKNOWN);
        assert_eq!(hdr.stream[1].bitrate, -1);
    }

    #[test]
    fn test_asf_stream_select_all_and_budget() {
        let mut hdr = AsfHeader::default();
        hdr.stream[1] = AsfStream {
            cat: ASF_CODEC_TYPE_AUDIO,
            bitrate: 64_000,
            selected: 0,
        };
        hdr.stream[2] = AsfStream {
            cat: ASF_CODEC_TYPE_AUDIO,
            bitrate: 192_000,
            selected: 0,
        };
        hdr.stream[3] = AsfStream {
            cat: ASF_CODEC_TYPE_VIDEO,
            bitrate: 300_000,
            selected: 0,
        };
        hdr.stream[4] = AsfStream {
            cat: ASF_CODEC_TYPE_VIDEO,
            bitrate: 1_000_000,
            selected: 0,
        };

        // Select all known streams.
        asf_stream_select(&mut hdr, 0, true, false, false);
        assert_eq!(hdr.stream[0].selected, 0);
        assert_eq!(hdr.stream[1].selected, 1);
        assert_eq!(hdr.stream[2].selected, 1);
        assert_eq!(hdr.stream[3].selected, 1);
        assert_eq!(hdr.stream[4].selected, 1);

        // Unlimited bitrate: picks highest audio (stream 2) and highest video (stream 4).
        asf_stream_select(&mut hdr, 0, false, true, true);
        assert_eq!(hdr.stream[1].selected, 0);
        assert_eq!(hdr.stream[2].selected, 1);
        assert_eq!(hdr.stream[3].selected, 0);
        assert_eq!(hdr.stream[4].selected, 1);

        // Constrained budget (500_000): keeps stream 2 (192k) + stream 3 (300k) = 492k < 500k.
        asf_stream_select(&mut hdr, 500_000, false, true, true);
        assert_eq!(hdr.stream[1].selected, 0);
        assert_eq!(hdr.stream[2].selected, 1);
        assert_eq!(hdr.stream[3].selected, 1);
        assert_eq!(hdr.stream[4].selected, 0);
    }
}
