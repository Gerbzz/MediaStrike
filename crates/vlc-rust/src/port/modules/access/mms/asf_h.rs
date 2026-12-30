//! Pure-Rust port of `videolan/vlc` `modules/access/mms/asf.h`.
//!
//! Upstream provenance:
//! - File: `modules/access/mms/asf.h`
//! - Copyright (C) 2001-2004 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Defines the MMS-independent ASF stream and header structures, codec type
//! constants, GUID representation (`VlcGuid` / `vlc_guid_t`), and header
//! parsing / stream selection functions (`GenerateGuid`, `asf_HeaderParse`,
//! `asf_StreamSelect`).

use std::collections::hash_map::RandomState;
use std::fmt;
use std::hash::{BuildHasher, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// ASF codec type for video streams (`ASF_CODEC_TYPE_VIDEO`).
pub const ASF_CODEC_TYPE_VIDEO: i32 = 0x0001;

/// ASF codec type for audio streams (`ASF_CODEC_TYPE_AUDIO`).
pub const ASF_CODEC_TYPE_AUDIO: i32 = 0x0002;

/// ASF codec type for unknown or non-AV streams (`ASF_CODEC_TYPE_UNKNOWN`).
pub const ASF_CODEC_TYPE_UNKNOWN: i32 = 0xffff;

/// Maximum number of ASF stream entries in [`AsfHeader::stream`] (`stream[128]`).
pub const ASF_MAX_STREAMS: usize = 128;

/// Fixed `Data1` prefix used by VLC's MMS client GUID generator (`0xbabac001`).
pub const MMS_GUID_DATA1_PREFIX: u32 = 0xbabac001;

const ASF_OBJECT_HEADER_GUID: VlcGuid = VlcGuid::new(
    0x75B2_2630,
    0x668E,
    0x11CF,
    [0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE, 0x6C],
);

const ASF_OBJECT_FILE_PROPERTIES_GUID: VlcGuid = VlcGuid::new(
    0x8CAB_DCA1,
    0xA947,
    0x11CF,
    [0x8E, 0xE4, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65],
);

const ASF_OBJECT_STREAM_PROPERTIES_GUID: VlcGuid = VlcGuid::new(
    0xB7DC_0791,
    0xA9B7,
    0x11CF,
    [0x8E, 0xE6, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65],
);

const ASF_OBJECT_HEADER_EXTENSION_GUID: VlcGuid = VlcGuid::new(
    0x5FBF_03B5,
    0xA92E,
    0x11CF,
    [0x8E, 0xE3, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65],
);

const ASF_OBJECT_EXTENDED_STREAM_PROPERTIES_GUID: VlcGuid = VlcGuid::new(
    0x14E6_A5CB,
    0xC672,
    0x4332,
    [0x83, 0x99, 0xA9, 0x69, 0x52, 0x06, 0x5B, 0x5A],
);

const ASF_OBJECT_STREAM_BITRATE_PROPERTIES_GUID: VlcGuid = VlcGuid::new(
    0x7BF8_75CE,
    0x468D,
    0x11D1,
    [0x8D, 0x82, 0x00, 0x60, 0x97, 0xC9, 0xA2, 0xB2],
);

const ASF_OBJECT_STREAM_TYPE_AUDIO: VlcGuid = VlcGuid::new(
    0xF869_9E40,
    0x5B4D,
    0x11CF,
    [0xA8, 0xFD, 0x00, 0x80, 0x5F, 0x5C, 0x44, 0x2B],
);

const ASF_OBJECT_STREAM_TYPE_VIDEO: VlcGuid = VlcGuid::new(
    0xBC19_EFC0,
    0x5B4D,
    0x11CF,
    [0xA8, 0xFD, 0x00, 0x80, 0x5F, 0x5C, 0x44, 0x2B],
);

/// Microsoft/ASF GUID representation (`GUID` / `vlc_guid_t` from `<vlc_codecs.h>`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[allow(non_snake_case)]
pub struct VlcGuid {
    pub Data1: u32,
    pub Data2: u16,
    pub Data3: u16,
    pub Data4: [u8; 8],
}

/// C compatibility type alias for [`VlcGuid`].
#[allow(non_camel_case_types)]
pub type vlc_guid_t = VlcGuid;

impl VlcGuid {
    /// Constructs a `VlcGuid` from explicit field values.
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            Data1: data1,
            Data2: data2,
            Data3: data3,
            Data4: data4,
        }
    }

    /// Decodes an ASF little-endian GUID from a 16-byte buffer (`ASF_GetGUID`).
    pub const fn from_le_bytes(bytes: [u8; 16]) -> Self {
        Self {
            Data1: u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            Data2: u16::from_le_bytes([bytes[4], bytes[5]]),
            Data3: u16::from_le_bytes([bytes[6], bytes[7]]),
            Data4: [
                bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14],
                bytes[15],
            ],
        }
    }

    /// Encodes this GUID into a 16-byte ASF little-endian representation.
    pub const fn to_le_bytes(self) -> [u8; 16] {
        let d1 = self.Data1.to_le_bytes();
        let d2 = self.Data2.to_le_bytes();
        let d3 = self.Data3.to_le_bytes();
        [
            d1[0],
            d1[1],
            d1[2],
            d1[3],
            d2[0],
            d2[1],
            d3[0],
            d3[1],
            self.Data4[0],
            self.Data4[1],
            self.Data4[2],
            self.Data4[3],
            self.Data4[4],
            self.Data4[5],
            self.Data4[6],
            self.Data4[7],
        ]
    }
}

impl fmt::Display for VlcGuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
            self.Data1,
            self.Data2,
            self.Data3,
            self.Data4[0],
            self.Data4[1],
            self.Data4[2],
            self.Data4[3],
            self.Data4[4],
            self.Data4[5],
            self.Data4[6],
            self.Data4[7]
        )
    }
}

/// Typed representation of the ASF stream codec category constants.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AsfCodecType {
    Video,
    Audio,
    #[default]
    Unknown,
}

impl AsfCodecType {
    /// Converts a raw `i_cat` constant into [`AsfCodecType`].
    pub const fn from_raw(raw: i32) -> Self {
        match raw {
            ASF_CODEC_TYPE_VIDEO => Self::Video,
            ASF_CODEC_TYPE_AUDIO => Self::Audio,
            _ => Self::Unknown,
        }
    }

    /// Converts this codec type back into its raw C constant (`ASF_CODEC_TYPE_*`).
    pub const fn to_raw(self) -> i32 {
        match self {
            Self::Video => ASF_CODEC_TYPE_VIDEO,
            Self::Audio => ASF_CODEC_TYPE_AUDIO,
            Self::Unknown => ASF_CODEC_TYPE_UNKNOWN,
        }
    }

    /// Maps this ASF codec type to the shared [`EsCategory`] primitive.
    pub const fn to_es_category(self) -> EsCategory {
        match self {
            Self::Video => EsCategory::Video,
            Self::Audio => EsCategory::Audio,
            Self::Unknown => EsCategory::Unknown,
        }
    }
}

/// Per-stream metadata and selection state (`asf_stream_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct AsfStream {
    /// Stream category (`ASF_CODEC_TYPE_VIDEO`, `ASF_CODEC_TYPE_AUDIO`, or `ASF_CODEC_TYPE_UNKNOWN`).
    pub i_cat: i32,
    /// Reported stream bitrate in bits/sec, or `-1` if unknown.
    pub i_bitrate: i32,
    /// Non-zero when selected for MMS streaming (`0` or `1`).
    pub i_selected: i32,
}

/// C compatibility type alias for [`AsfStream`].
#[allow(non_camel_case_types)]
pub type asf_stream_t = AsfStream;

impl AsfStream {
    /// Creates an unselected stream entry with unknown category and unknown bitrate (`-1`).
    pub const fn new() -> Self {
        Self {
            i_cat: ASF_CODEC_TYPE_UNKNOWN,
            i_bitrate: -1,
            i_selected: 0,
        }
    }

    /// Returns `true` if this stream is currently marked selected.
    pub const fn is_selected(&self) -> bool {
        self.i_selected != 0
    }

    /// Returns the typed [`AsfCodecType`] corresponding to `i_cat`.
    pub const fn codec_type(&self) -> AsfCodecType {
        AsfCodecType::from_raw(self.i_cat)
    }

    /// Returns the corresponding [`EsCategory`].
    pub const fn es_category(&self) -> EsCategory {
        self.codec_type().to_es_category()
    }
}

impl Default for AsfStream {
    fn default() -> Self {
        Self::new()
    }
}

/// Parsed ASF header properties and stream table (`asf_header_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AsfHeader {
    pub i_file_size: i64,
    pub i_data_packets_count: i64,
    pub i_min_data_packet_size: i32,
    pub stream: [AsfStream; ASF_MAX_STREAMS],
}

/// C compatibility type alias for [`AsfHeader`].
#[allow(non_camel_case_types)]
pub type asf_header_t = AsfHeader;

impl AsfHeader {
    /// Creates a zeroed `AsfHeader` with all 128 stream slots initialized to unknown/unselected.
    pub const fn new() -> Self {
        Self {
            i_file_size: 0,
            i_data_packets_count: 0,
            i_min_data_packet_size: 0,
            stream: [AsfStream::new(); ASF_MAX_STREAMS],
        }
    }

    /// Resets all header fields and stream slots to their initial defaults.
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Parses an ASF header buffer, returning an error if the buffer is too short
    /// or lacks the root ASF header object GUID.
    pub fn parse_checked(&mut self, header: &[u8]) -> VlcResult<()> {
        if header.len() < 30 {
            self.reset();
            return Err(VlcError::InvalidArg(
                "ASF header must be at least 30 bytes".into(),
            ));
        }
        let root_guid = VlcGuid::from_le_bytes(
            header[..16]
                .try_into()
                .map_err(|_| VlcError::InvalidArg("invalid ASF root GUID".into()))?,
        );
        asf_HeaderParse(self, header);
        if root_guid != ASF_OBJECT_HEADER_GUID {
            return Err(VlcError::InvalidArg(
                "missing ASF root header object GUID".into(),
            ));
        }
        Ok(())
    }
}

impl Default for AsfHeader {
    fn default() -> Self {
        Self::new()
    }
}

/// Generates a client GUID with `Data1 = 0xbabac001` and randomized `Data2`,
/// `Data3`, and `Data4` fields (`GenerateGuid`).
#[allow(non_snake_case)]
pub fn GenerateGuid(p_guid: &mut VlcGuid) {
    static COUNTER: AtomicU64 = AtomicU64::new(1);

    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0_u64, |d| d.as_nanos() as u64);

    let mut h1 = RandomState::new().build_hasher();
    h1.write_u64(seq);
    h1.write_u64(nanos);
    let w1 = h1.finish().to_le_bytes();

    let mut h2 = RandomState::new().build_hasher();
    h2.write_u64(seq.rotate_left(17) ^ nanos);
    let w2 = h2.finish().to_le_bytes();

    let random_bytes = [
        w1[0], w1[1], w1[2], w1[3], w2[0], w2[1], w2[2], w2[3], w2[4], w2[5], w2[6], w2[7],
    ];
    *p_guid = generate_guid_from_bytes(random_bytes);
}

/// Idiomatic alias for [`GenerateGuid`] returning a newly generated [`VlcGuid`].
pub fn generate_guid() -> VlcGuid {
    let mut guid = VlcGuid::default();
    GenerateGuid(&mut guid);
    guid
}

/// Deterministic helper constructing an MMS client GUID from 12 caller-supplied random bytes.
pub const fn generate_guid_from_bytes(random_bytes: [u8; 12]) -> VlcGuid {
    VlcGuid {
        Data1: MMS_GUID_DATA1_PREFIX,
        Data2: u16::from_le_bytes([random_bytes[0], random_bytes[1]]),
        Data3: u16::from_le_bytes([random_bytes[2], random_bytes[3]]),
        Data4: [
            random_bytes[4],
            random_bytes[5],
            random_bytes[6],
            random_bytes[7],
            random_bytes[8],
            random_bytes[9],
            random_bytes[10],
            random_bytes[11],
        ],
    }
}

struct AsfReader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> AsfReader<'a> {
    const fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    const fn remain(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    const fn is_empty(&self) -> bool {
        self.remain() == 0
    }

    fn skip(&mut self, len: usize) -> Option<()> {
        if self.remain() < len {
            return None;
        }
        self.pos += len;
        Some(())
    }

    fn read_u8(&mut self) -> Option<u8> {
        let b = *self.buf.get(self.pos)?;
        self.pos += 1;
        Some(b)
    }

    fn read_u16_le(&mut self) -> Option<u16> {
        let slice = self.buf.get(self.pos..self.pos + 2)?;
        self.pos += 2;
        Some(u16::from_le_bytes([slice[0], slice[1]]))
    }

    fn read_u32_le(&mut self) -> Option<u32> {
        let slice = self.buf.get(self.pos..self.pos + 4)?;
        self.pos += 4;
        Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
    }

    fn read_u64_le(&mut self) -> Option<u64> {
        let slice = self.buf.get(self.pos..self.pos + 8)?;
        self.pos += 8;
        Some(u64::from_le_bytes([
            slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
        ]))
    }

    fn read_guid(&mut self) -> Option<VlcGuid> {
        let slice = self.buf.get(self.pos..self.pos + 16)?;
        self.pos += 16;
        let bytes: [u8; 16] = slice.try_into().ok()?;
        Some(VlcGuid::from_le_bytes(bytes))
    }
}

/// Parses an ASF header byte slice into `hdr` (`asf_HeaderParse`).
#[allow(non_snake_case)]
pub fn asf_HeaderParse(hdr: &mut AsfHeader, p_header: &[u8]) {
    hdr.reset();

    let mut reader = AsfReader::new(p_header);
    if reader.remain() < 30 {
        return;
    }

    let Some(_root_guid) = reader.read_guid() else {
        return;
    };
    if reader.skip(30 - 16).is_none() {
        return;
    }

    loop {
        if reader.remain() < 24 {
            return;
        }

        let Some(guid) = reader.read_guid() else {
            return;
        };
        let Some(mut i_size) = reader.read_u64_le() else {
            return;
        };
        if i_size < 24 || (reader.remain() as u64) < i_size - 24 {
            return;
        }

        if guid == ASF_OBJECT_FILE_PROPERTIES_GUID {
            const OBJECT_SIZE: u64 = 24 + 16 + 8 + 8 + 8 + 8 + 8 + 8 + 4 + 4;
            if i_size < OBJECT_SIZE {
                return;
            }
            if reader.skip(16).is_none() {
                return;
            }
            let Some(file_size) = reader.read_u64_le() else {
                return;
            };
            hdr.i_file_size = file_size as i64;
            if reader.skip(8).is_none() {
                return;
            }
            let Some(packets_count) = reader.read_u64_le() else {
                return;
            };
            hdr.i_data_packets_count = packets_count as i64;
            if reader.skip(8 + 8 + 8 + 4).is_none() {
                return;
            }
            let Some(min_pkt_size) = reader.read_u32_le() else {
                return;
            };
            hdr.i_min_data_packet_size = min_pkt_size as i32;

            let Ok(tail) = usize::try_from(i_size - OBJECT_SIZE) else {
                return;
            };
            if reader.skip(tail).is_none() {
                return;
            }
        } else if guid == ASF_OBJECT_HEADER_EXTENSION_GUID {
            if i_size < 46 {
                return;
            }
            if reader.skip(46 - 24).is_none() {
                return;
            }
        } else if guid == ASF_OBJECT_EXTENDED_STREAM_PROPERTIES_GUID {
            if i_size < 88 {
                return;
            }
            if reader.skip(84 - 24).is_none() {
                return;
            }
            let Some(i_count1) = reader.read_u16_le() else {
                return;
            };
            let Some(i_count2) = reader.read_u16_le() else {
                return;
            };

            let mut i_subsize = 88_u64;

            for _ in 0..i_count1 {
                if i_size - i_subsize < 4 {
                    return;
                }
                if reader.skip(2).is_none() {
                    return;
                }
                let Some(len16) = reader.read_u16_le() else {
                    return;
                };
                let len = u64::from(len16);
                if i_size - i_subsize < 4 + len {
                    return;
                }
                if reader.skip(len as usize).is_none() {
                    return;
                }
                i_subsize += 4 + len;
            }

            for _ in 0..i_count2 {
                if i_size - i_subsize < 16 + 2 + 4 {
                    return;
                }
                if reader.skip(16 + 2).is_none() {
                    return;
                }
                let Some(len32) = reader.read_u32_le() else {
                    return;
                };
                let len = u64::from(len32);
                if i_size - i_subsize < len + 16 + 2 + 4 {
                    return;
                }
                let Ok(skip_len) = usize::try_from(len) else {
                    return;
                };
                if reader.skip(skip_len).is_none() {
                    return;
                }
                i_subsize += 16 + 2 + 4 + len;
            }

            if i_size - i_subsize <= 24 {
                if reader.skip((i_size - i_subsize) as usize).is_none() {
                    return;
                }
            }
        } else if guid == ASF_OBJECT_STREAM_PROPERTIES_GUID {
            const OBJECT_SIZE: u64 = 24 + 32 + 16 + 1;
            if i_size < OBJECT_SIZE {
                return;
            }
            let Some(stream_type) = reader.read_guid() else {
                return;
            };
            if reader.skip(32).is_none() {
                return;
            }
            let Some(raw_id) = reader.read_u8() else {
                return;
            };
            let stream_id = usize::from(raw_id & 0x7f);
            let Ok(tail) = usize::try_from(i_size - OBJECT_SIZE) else {
                return;
            };
            if reader.skip(tail).is_none() {
                return;
            }

            hdr.stream[stream_id].i_cat = if stream_type == ASF_OBJECT_STREAM_TYPE_VIDEO {
                ASF_CODEC_TYPE_VIDEO
            } else if stream_type == ASF_OBJECT_STREAM_TYPE_AUDIO {
                ASF_CODEC_TYPE_AUDIO
            } else {
                ASF_CODEC_TYPE_UNKNOWN
            };
        } else if guid == ASF_OBJECT_STREAM_BITRATE_PROPERTIES_GUID {
            if i_size < 24 + 2 + 6 {
                return;
            }
            let Some(mut i_count) = reader.read_u16_le() else {
                return;
            };
            i_size -= 2;
            while i_count > 0 && i_size >= 24 + 6 {
                let Some(raw_id) = reader.read_u16_le() else {
                    return;
                };
                let stream_id = usize::from((raw_id & 0x7f) as u8);
                let Some(bitrate) = reader.read_u32_le() else {
                    return;
                };
                hdr.stream[stream_id].i_bitrate = bitrate as i32;
                i_count -= 1;
                i_size -= 6;
            }
            let Ok(tail) = usize::try_from(i_size - 24) else {
                return;
            };
            if reader.skip(tail).is_none() {
                return;
            }
        } else {
            let Ok(skip_len) = usize::try_from(i_size - 24) else {
                return;
            };
            if reader.skip(skip_len).is_none() {
                return;
            }
        }

        if reader.is_empty() {
            return;
        }
    }
}

/// Idiomatic alias for [`asf_HeaderParse`].
pub fn asf_header_parse(hdr: &mut AsfHeader, header: &[u8]) {
    asf_HeaderParse(hdr, header);
}

fn should_replace_stream(
    candidate_bitrate: i32,
    current_idx: usize,
    current_bitrate: i32,
    bitrate_max: i32,
    bitrate_total: i32,
) -> bool {
    if current_idx == 0 {
        return true;
    }

    let cand = i64::from(candidate_bitrate);
    let cur = i64::from(current_bitrate);
    let total = i64::from(bitrate_total);
    let max_br = i64::from(bitrate_max);

    (cand > cur && (total + cand - cur < max_br || bitrate_max == 0))
        || (cand < cur && bitrate_max != 0 && total > max_br)
}

fn select_stream_in_category(
    hdr: &mut AsfHeader,
    candidate_idx: usize,
    current_idx: &mut usize,
    bitrate_max: i32,
    bitrate_total: &mut i32,
) {
    let cand_bitrate = hdr.stream[candidate_idx].i_bitrate;
    let cur_bitrate = hdr.stream[*current_idx].i_bitrate;

    if !should_replace_stream(
        cand_bitrate,
        *current_idx,
        cur_bitrate,
        bitrate_max,
        *bitrate_total,
    ) {
        return;
    }

    if *current_idx > 0 {
        hdr.stream[*current_idx].i_selected = 0;
        if cur_bitrate > 0 {
            *bitrate_total = bitrate_total.saturating_sub(cur_bitrate);
        }
    }

    hdr.stream[candidate_idx].i_selected = 1;
    if cand_bitrate > 0 {
        *bitrate_total = bitrate_total.saturating_add(cand_bitrate);
    }
    *current_idx = candidate_idx;
}

/// Selects streams in `hdr` according to bitrate cap and media-type flags (`asf_StreamSelect`).
#[allow(non_snake_case)]
pub fn asf_StreamSelect(
    hdr: &mut AsfHeader,
    i_bitrate_max: i32,
    b_all: bool,
    b_audio: bool,
    b_video: bool,
) {
    let mut i_audio = 0_usize;
    let mut i_video = 0_usize;
    let mut i_bitrate_total = 0_i32;

    if b_all {
        for i in 1..ASF_MAX_STREAMS {
            if hdr.stream[i].i_cat != ASF_CODEC_TYPE_UNKNOWN {
                hdr.stream[i].i_selected = 1;
            }
        }
        return;
    }

    for stream in &mut hdr.stream {
        stream.i_selected = 0;
    }

    for i in 1..ASF_MAX_STREAMS {
        let cat = hdr.stream[i].i_cat;
        if cat == ASF_CODEC_TYPE_UNKNOWN {
            continue;
        } else if cat == ASF_CODEC_TYPE_AUDIO && b_audio {
            select_stream_in_category(
                hdr,
                i,
                &mut i_audio,
                i_bitrate_max,
                &mut i_bitrate_total,
            );
        } else if cat == ASF_CODEC_TYPE_VIDEO && b_video {
            select_stream_in_category(
                hdr,
                i,
                &mut i_video,
                i_bitrate_max,
                &mut i_bitrate_total,
            );
        }
    }
}

/// Idiomatic alias for [`asf_StreamSelect`].
pub fn asf_stream_select(
    hdr: &mut AsfHeader,
    bitrate_max: i32,
    select_all: bool,
    audio: bool,
    video: bool,
) {
    asf_StreamSelect(hdr, bitrate_max, select_all, audio, video);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push_object(buf: &mut Vec<u8>, guid: VlcGuid, payload: &[u8]) {
        buf.extend_from_slice(&guid.to_le_bytes());
        buf.extend_from_slice(&(24_u64 + payload.len() as u64).to_le_bytes());
        buf.extend_from_slice(payload);
    }

    #[test]
    fn generate_guid_sets_vlc_mms_prefix_and_roundtrips_bytes() {
        let mut guid = VlcGuid::default();
        GenerateGuid(&mut guid);
        assert_eq!(guid.Data1, MMS_GUID_DATA1_PREFIX);

        let raw = guid.to_le_bytes();
        assert_eq!(VlcGuid::from_le_bytes(raw), guid);

        let deterministic =
            generate_guid_from_bytes([0x12, 0x34, 0x56, 0x78, 1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(deterministic.Data1, 0xbabac001);
        assert_eq!(deterministic.Data2, 0x3412);
        assert_eq!(deterministic.Data3, 0x7856);
        assert_eq!(deterministic.Data4, [1, 2, 3, 4, 5, 6, 7, 8]);
    }

    #[test]
    fn header_parse_extracts_file_properties_streams_and_bitrates() {
        let mut file_props = Vec::new();
        file_props.extend_from_slice(&[0_u8; 16]); // File ID
        file_props.extend_from_slice(&123_456_u64.to_le_bytes()); // File size
        file_props.extend_from_slice(&[0_u8; 8]); // Creation date
        file_props.extend_from_slice(&42_u64.to_le_bytes()); // Data packets count
        file_props.extend_from_slice(&[0_u8; 28]); // Play/send/preroll/flags
        file_props.extend_from_slice(&2048_u32.to_le_bytes()); // Min packet size
        file_props.extend_from_slice(&2048_u32.to_le_bytes()); // Max packet size

        let mut audio_stream = Vec::new();
        audio_stream.extend_from_slice(&ASF_OBJECT_STREAM_TYPE_AUDIO.to_le_bytes());
        audio_stream.extend_from_slice(&[0_u8; 32]);
        audio_stream.push(1); // stream_id = 1

        let mut video_stream = Vec::new();
        video_stream.extend_from_slice(&ASF_OBJECT_STREAM_TYPE_VIDEO.to_le_bytes());
        video_stream.extend_from_slice(&[0_u8; 32]);
        video_stream.push(2 | 0x80); // stream_id = 2 with encrypted flag masked by 0x7f

        let mut bitrates = Vec::new();
        bitrates.extend_from_slice(&2_u16.to_le_bytes());
        bitrates.extend_from_slice(&1_u16.to_le_bytes());
        bitrates.extend_from_slice(&128_000_u32.to_le_bytes());
        bitrates.extend_from_slice(&2_u16.to_le_bytes());
        bitrates.extend_from_slice(&750_000_u32.to_le_bytes());

        let mut body = Vec::new();
        push_object(&mut body, ASF_OBJECT_FILE_PROPERTIES_GUID, &file_props);
        push_object(&mut body, ASF_OBJECT_STREAM_PROPERTIES_GUID, &audio_stream);
        push_object(&mut body, ASF_OBJECT_STREAM_PROPERTIES_GUID, &video_stream);
        push_object(
            &mut body,
            ASF_OBJECT_STREAM_BITRATE_PROPERTIES_GUID,
            &bitrates,
        );

        let mut header_bytes = Vec::new();
        header_bytes.extend_from_slice(&ASF_OBJECT_HEADER_GUID.to_le_bytes());
        header_bytes.extend_from_slice(&(30_u64 + body.len() as u64).to_le_bytes());
        header_bytes.extend_from_slice(&4_u32.to_le_bytes());
        header_bytes.extend_from_slice(&[0x01, 0x02]);
        header_bytes.extend_from_slice(&body);

        let mut hdr = AsfHeader::new();
        hdr.parse_checked(&header_bytes)
            .expect("valid ASF header should parse");

        assert_eq!(hdr.i_file_size, 123_456);
        assert_eq!(hdr.i_data_packets_count, 42);
        assert_eq!(hdr.i_min_data_packet_size, 2048);

        assert_eq!(hdr.stream[1].i_cat, ASF_CODEC_TYPE_AUDIO);
        assert_eq!(hdr.stream[1].i_bitrate, 128_000);
        assert_eq!(hdr.stream[1].es_category(), EsCategory::Audio);

        assert_eq!(hdr.stream[2].i_cat, ASF_CODEC_TYPE_VIDEO);
        assert_eq!(hdr.stream[2].i_bitrate, 750_000);
        assert_eq!(hdr.stream[2].es_category(), EsCategory::Video);

        assert_eq!(hdr.stream[3].i_cat, ASF_CODEC_TYPE_UNKNOWN);
        assert_eq!(hdr.stream[3].i_bitrate, -1);
    }

    #[test]
    fn stream_select_respects_all_flag_and_bitrate_cap() {
        let mut hdr = AsfHeader::new();
        hdr.stream[1] = AsfStream {
            i_cat: ASF_CODEC_TYPE_AUDIO,
            i_bitrate: 64_000,
            i_selected: 0,
        };
        hdr.stream[2] = AsfStream {
            i_cat: ASF_CODEC_TYPE_AUDIO,
            i_bitrate: 192_000,
            i_selected: 0,
        };
        hdr.stream[3] = AsfStream {
            i_cat: ASF_CODEC_TYPE_VIDEO,
            i_bitrate: 400_000,
            i_selected: 0,
        };
        hdr.stream[4] = AsfStream {
            i_cat: ASF_CODEC_TYPE_VIDEO,
            i_bitrate: 1_200_000,
            i_selected: 0,
        };

        // Unrestricted (i_bitrate_max = 0): pick highest audio and highest video.
        asf_StreamSelect(&mut hdr, 0, false, true, true);
        assert!(!hdr.stream[1].is_selected());
        assert!(hdr.stream[2].is_selected());
        assert!(!hdr.stream[3].is_selected());
        assert!(hdr.stream[4].is_selected());

        // Capped at 700 kbps: stream 2 (192k) + stream 3 (400k) = 592k < 700k,
        // while upgrading video to 1.2M would exceed 700k.
        asf_StreamSelect(&mut hdr, 700_000, false, true, true);
        assert!(hdr.stream[2].is_selected());
        assert!(hdr.stream[3].is_selected());
        assert!(!hdr.stream[4].is_selected());

        // b_all selects every known stream (1..128).
        asf_StreamSelect(&mut hdr, 0, true, false, false);
        assert!(hdr.stream[1].is_selected());
        assert!(hdr.stream[2].is_selected());
        assert!(hdr.stream[3].is_selected());
        assert!(hdr.stream[4].is_selected());
        assert!(!hdr.stream[0].is_selected());
    }
}
