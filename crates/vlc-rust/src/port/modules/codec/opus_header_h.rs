//! Pure-Rust port of `videolan/vlc` `modules/codec/opus_header.h` (Opus header
//! descriptor and identification/comment header codec helpers).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/codec/opus_header.h` (paired with `modules/codec/opus_header.c`)
//! - Copyright (C) 2012 Xiph.Org Foundation
//! - License: BSD-3-Clause (upstream Xiph header), distributed in MediaStrike under
//!   LGPL-2.1-or-later / GPL-2.0-or-later compatibility.

use crate::prelude::{VlcError, VlcResult};

/// Maximum number of channels / entries in [`OpusHeader::stream_map`].
pub const OPUS_HEADER_MAX_CHANNELS: usize = 255;

/// Default pre-skip in 48 kHz samples (`3840` = 80 ms, matching `opus_header_init`).
pub const OPUS_DEFAULT_PRESKIP: i32 = 3840;

/// Channel mapping code indicating multistream without explicit channel mapping.
pub const OPUS_CHANNEL_MAPPING_UNKNOWN: u8 = 255;

/// Minimum size in bytes of a valid `OpusHead` identification packet.
pub const OPUS_HEAD_MIN_LEN: usize = 19;

/// Magic signature for the Opus identification header (`OpusHead`).
pub const OPUS_HEAD_MAGIC: &[u8; 8] = b"OpusHead";

/// Magic signature for the Opus comment header (`OpusTags`).
pub const OPUS_TAGS_MAGIC: &[u8; 8] = b"OpusTags";

/// Opus identification header state (`OpusHeader` from `modules/codec/opus_header.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpusHeader {
    pub version: i32,
    /// Number of channels: `1..=255`.
    pub channels: i32,
    pub preskip: i32,
    pub input_sample_rate: u32,
    /// Output gain in dB (S7.8 fixed-point); should be zero whenever possible.
    pub gain: i32,
    pub channel_mapping: u8,
    /* The rest is only used if channel_mapping != 0 */
    pub nb_streams: i32,
    pub nb_coupled: i32,
    pub stream_map: [u8; OPUS_HEADER_MAX_CHANNELS],
    pub dmatrix_size: usize,
    pub dmatrix: Vec<u8>,
}

impl Default for OpusHeader {
    fn default() -> Self {
        Self::new()
    }
}

impl OpusHeader {
    /// Creates a new [`OpusHeader`] initialized with upstream defaults (`opus_header_init`).
    pub fn new() -> Self {
        Self {
            version: 0,
            channels: 0,
            preskip: OPUS_DEFAULT_PRESKIP,
            input_sample_rate: 0,
            gain: 0,
            channel_mapping: OPUS_CHANNEL_MAPPING_UNKNOWN,
            nb_streams: 0,
            nb_coupled: 0,
            stream_map: [0; OPUS_HEADER_MAX_CHANNELS],
            dmatrix_size: 0,
            dmatrix: Vec::new(),
        }
    }

    /// Resets all header fields to upstream `opus_header_init` defaults.
    pub fn init(&mut self) {
        *self = Self::new();
    }

    /// Releases any allocated decoding matrix buffer (`opus_header_clean`).
    pub fn clean(&mut self) {
        self.dmatrix.clear();
        self.dmatrix.shrink_to_fit();
        self.dmatrix_size = 0;
    }

    /// Parses an `OpusHead` packet into a newly initialized [`OpusHeader`].
    pub fn parse(packet: &[u8]) -> VlcResult<Self> {
        let mut header = Self::new();
        header.parse_into(packet)?;
        Ok(header)
    }

    /// Parses an `OpusHead` packet into `self` (`opus_header_parse`).
    pub fn parse_into(&mut self, packet: &[u8]) -> VlcResult<()> {
        if packet.len() < OPUS_HEAD_MIN_LEN {
            return Err(VlcError::InvalidArg("OpusHead packet shorter than 19 bytes".into()));
        }
        if &packet[..8] != OPUS_HEAD_MAGIC {
            return Err(VlcError::InvalidArg("missing OpusHead magic signature".into()));
        }

        let mut pos = 8;

        let version = packet[pos] as i32;
        pos += 1;
        if (version & 240) != 0 {
            return Err(VlcError::Unsupported(format!("unsupported Opus major version: {version}")));
        }
        self.version = version;

        let channels = packet[pos] as i32;
        pos += 1;
        if channels == 0 {
            return Err(VlcError::InvalidArg("Opus channel count cannot be 0".into()));
        }
        self.channels = channels;

        self.preskip = u16::from_le_bytes([packet[pos], packet[pos + 1]]) as i32;
        pos += 2;

        self.input_sample_rate = u32::from_le_bytes([
            packet[pos],
            packet[pos + 1],
            packet[pos + 2],
            packet[pos + 3],
        ]);
        pos += 4;

        self.gain = i16::from_le_bytes([packet[pos], packet[pos + 1]]) as i32;
        pos += 2;

        self.channel_mapping = packet[pos];
        pos += 1;

        self.clean();

        if self.channel_mapping == 0 {
            if self.channels > 2 {
                return Err(VlcError::InvalidArg(
                    "channel_mapping 0 supports at most 2 channels".into(),
                ));
            }
            self.nb_streams = 1;
            self.nb_coupled = if self.channels > 1 { 1 } else { 0 };
            self.stream_map[0] = 0;
            self.stream_map[1] = 1;
        } else if self.channel_mapping < 4 {
            if pos + 2 > packet.len() {
                return Err(VlcError::InvalidArg("truncated Opus stream counts".into()));
            }
            let nb_streams = packet[pos] as i32;
            pos += 1;
            if nb_streams < 1 {
                return Err(VlcError::InvalidArg("Opus stream count must be >= 1".into()));
            }
            self.nb_streams = nb_streams;

            let nb_coupled = packet[pos] as i32;
            pos += 1;
            if nb_coupled > self.nb_streams {
                return Err(VlcError::InvalidArg(
                    "coupled stream count exceeds total stream count".into(),
                ));
            }
            self.nb_coupled = nb_coupled;

            if self.nb_coupled + self.nb_streams > 255 {
                return Err(VlcError::InvalidArg("total Opus streams + coupled > 255".into()));
            }

            if self.channel_mapping <= 2 {
                let ch_count = self.channels as usize;
                if pos + ch_count > packet.len() {
                    return Err(VlcError::InvalidArg("truncated Opus channel stream map".into()));
                }
                let max_idx = self.nb_streams + self.nb_coupled;
                for i in 0..ch_count {
                    let mapped = packet[pos];
                    pos += 1;
                    if (mapped as i32) > max_idx && mapped != 255 {
                        return Err(VlcError::InvalidArg("invalid Opus stream_map entry".into()));
                    }
                    self.stream_map[i] = mapped;
                }
            } else {
                // Decoding matrix (channel_mapping == 3)
                let matrix_entries = (self.channels as usize)
                    .checked_mul((self.nb_streams + self.nb_coupled) as usize)
                    .ok_or_else(|| VlcError::InvalidArg("Opus decoding matrix size overflow".into()))?;
                let min_matrix_bytes = matrix_entries
                    .checked_mul(2)
                    .ok_or_else(|| VlcError::InvalidArg("Opus decoding matrix byte overflow".into()))?;
                let matrix_size = packet.len() - pos;
                if matrix_size < min_matrix_bytes {
                    return Err(VlcError::InvalidArg("truncated Opus decoding matrix".into()));
                }
                self.dmatrix = packet[pos..].to_vec();
                self.dmatrix_size = matrix_size;
                pos = packet.len();
            }
        }

        if (self.version == 0 || self.version == 1) && pos != packet.len() {
            return Err(VlcError::InvalidArg(
                "trailing bytes after Opus v0/v1 identification header".into(),
            ));
        }

        Ok(())
    }

    /// Populates header fields for encoding (`opus_prepare_header`).
    pub fn prepare(&mut self, channels: u32, rate: u32) {
        self.version = 1;
        self.channels = channels as i32;
        self.nb_streams = self.channels;
        self.nb_coupled = 0;
        self.input_sample_rate = rate;
        self.gain = 0; // 0 dB
        self.channel_mapping = if self.channels > 8 {
            255
        } else if self.channels > 2 {
            1
        } else {
            0
        };
    }

    /// Serializes this [`OpusHeader`] into an `OpusHead` packet (`opus_header_to_packet`).
    pub fn to_packet(&self) -> VlcResult<Vec<u8>> {
        if self.channels < 0 || self.channels > OPUS_HEADER_MAX_CHANNELS as i32 {
            return Err(VlcError::InvalidArg("Opus channels out of range 0..=255".into()));
        }

        let mut pkt = Vec::with_capacity(OPUS_HEAD_MIN_LEN + self.channels as usize + 2);
        pkt.extend_from_slice(OPUS_HEAD_MAGIC);
        pkt.push(1); // Version is 1
        pkt.push(self.channels as u8);
        pkt.extend_from_slice(&(self.preskip as u16).to_le_bytes());
        pkt.extend_from_slice(&self.input_sample_rate.to_le_bytes());
        pkt.extend_from_slice(&(self.gain as i16 as u16).to_le_bytes());
        pkt.push(self.channel_mapping);

        if self.channel_mapping == 1 {
            pkt.push(self.nb_streams as u8);
            pkt.push(self.nb_coupled as u8);
            let ch_count = self.channels as usize;
            pkt.extend_from_slice(&self.stream_map[..ch_count]);
        }

        Ok(pkt)
    }

    /// Builds Xiph-laced codec extradata containing `OpusHead` and `OpusTags`
    /// (`opus_write_header`).
    pub fn write_header(&self, vendor: Option<&str>) -> VlcResult<Vec<u8>> {
        let header_packet = self.to_packet()?;
        let comments_packet = build_opus_comments(vendor)?;
        pack_xiph_headers(&[&header_packet, &comments_packet])
    }
}

/// Initializes an [`OpusHeader`] (`opus_header_init`).
pub fn opus_header_init(h: &mut OpusHeader) {
    h.init();
}

/// Cleans/frees dynamic buffers owned by an [`OpusHeader`] (`opus_header_clean`).
pub fn opus_header_clean(h: &mut OpusHeader) {
    h.clean();
}

/// Parses a raw `OpusHead` byte slice into `h` (`opus_header_parse`).
///
/// Returns `1` on success and `0` on invalid/unsupported header data, matching
/// the upstream C return contract.
pub fn opus_header_parse(header: &[u8], h: &mut OpusHeader) -> i32 {
    if h.parse_into(header).is_ok() {
        1
    } else {
        0
    }
}

/// Prepares an [`OpusHeader`] for the given channel count and input sample rate
/// (`opus_prepare_header`).
pub fn opus_prepare_header(channels: u32, rate: u32, header: &mut OpusHeader) {
    header.prepare(channels, rate);
}

/// Writes Xiph-packed `OpusHead` + `OpusTags` extradata into `p_extra`
/// (`opus_write_header`).
///
/// Returns `0` on success and `1` on failure, matching the upstream C return contract.
pub fn opus_write_header(
    p_extra: &mut Vec<u8>,
    header: &OpusHeader,
    vendor: Option<&str>,
) -> i32 {
    match header.write_header(vendor) {
        Ok(extra) => {
            *p_extra = extra;
            0
        }
        Err(_) => {
            p_extra.clear();
            1
        }
    }
}

fn build_opus_comments(vendor: Option<&str>) -> VlcResult<Vec<u8>> {
    let vendor_bytes = vendor.unwrap_or("unknown").as_bytes();
    let vendor_len = u32::try_from(vendor_bytes.len())
        .map_err(|_| VlcError::InvalidArg("Opus vendor string exceeds u32 length".into()))?;

    let encoder_comment = b"ENCODER=VLC media player";
    let comment_len = encoder_comment.len() as u32;

    let base_len = 8 + 4 + vendor_bytes.len() + 4 + 4 + encoder_comment.len();
    let padding: usize = 512;
    let padded_len = base_len
        .checked_add(padding)
        .and_then(|v| (v / 255).checked_add(1))
        .and_then(|seg| seg.checked_mul(255))
        .map(|total| total - 1)
        .ok_or(VlcError::NoMem)?;

    let mut out = Vec::with_capacity(padded_len);
    out.extend_from_slice(OPUS_TAGS_MAGIC);
    out.extend_from_slice(&vendor_len.to_le_bytes());
    out.extend_from_slice(vendor_bytes);
    out.extend_from_slice(&1u32.to_le_bytes()); // user_comment_list_length
    out.extend_from_slice(&comment_len.to_le_bytes());
    out.extend_from_slice(encoder_comment);
    out.resize(padded_len, 0);

    Ok(out)
}

fn pack_xiph_headers(packets: &[&[u8]]) -> VlcResult<Vec<u8>> {
    if packets.is_empty() || packets.len() > 256 {
        return Err(VlcError::InvalidArg("invalid Xiph header packet count".into()));
    }

    let count = packets.len();
    let mut header_size: usize = 1;
    let mut payload_size: usize = 0;

    for (idx, pkt) in packets.iter().enumerate() {
        payload_size = payload_size.checked_add(pkt.len()).ok_or(VlcError::NoMem)?;
        if idx < count - 1 {
            header_size = header_size
                .checked_add(1 + pkt.len() / 255)
                .ok_or(VlcError::NoMem)?;
        }
    }

    let total_size = header_size.checked_add(payload_size).ok_or(VlcError::NoMem)?;
    let mut extra = Vec::with_capacity(total_size);
    extra.push((count - 1) as u8);

    for pkt in &packets[..count - 1] {
        let mut remaining = pkt.len();
        while remaining >= 255 {
            extra.push(255);
            remaining -= 255;
        }
        extra.push(remaining as u8);
    }

    for pkt in packets {
        extra.extend_from_slice(pkt);
    }

    Ok(extra)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_and_clean_defaults() {
        let mut h = OpusHeader::default();
        assert_eq!(h.version, 0);
        assert_eq!(h.channels, 0);
        assert_eq!(h.preskip, OPUS_DEFAULT_PRESKIP);
        assert_eq!(h.input_sample_rate, 0);
        assert_eq!(h.gain, 0);
        assert_eq!(h.channel_mapping, OPUS_CHANNEL_MAPPING_UNKNOWN);
        assert_eq!(h.dmatrix_size, 0);

        h.dmatrix = vec![1, 2, 3, 4];
        h.dmatrix_size = 4;
        opus_header_clean(&mut h);
        assert!(h.dmatrix.is_empty());
        assert_eq!(h.dmatrix_size, 0);

        opus_header_init(&mut h);
        assert_eq!(h.preskip, 3840);
        assert_eq!(h.channel_mapping, 255);
    }

    #[test]
    fn prepare_and_roundtrip_stereo_and_multichannel() {
        let mut stereo = OpusHeader::new();
        opus_prepare_header(2, 48_000, &mut stereo);
        assert_eq!(stereo.version, 1);
        assert_eq!(stereo.channels, 2);
        assert_eq!(stereo.channel_mapping, 0);
        assert_eq!(stereo.input_sample_rate, 48_000);

        let pkt = stereo.to_packet().expect("serialize stereo OpusHead");
        assert_eq!(pkt.len(), OPUS_HEAD_MIN_LEN);

        let mut parsed = OpusHeader::new();
        assert_eq!(opus_header_parse(&pkt, &mut parsed), 1);
        assert_eq!(parsed.version, 1);
        assert_eq!(parsed.channels, 2);
        assert_eq!(parsed.preskip, 3840);
        assert_eq!(parsed.input_sample_rate, 48_000);
        assert_eq!(parsed.gain, 0);
        assert_eq!(parsed.channel_mapping, 0);
        assert_eq!(parsed.nb_streams, 1);
        assert_eq!(parsed.nb_coupled, 1);

        let mut surround = OpusHeader::new();
        opus_prepare_header(6, 44_100, &mut surround);
        assert_eq!(surround.channel_mapping, 1);
        surround.nb_streams = 4;
        surround.nb_coupled = 2;
        surround.stream_map[..6].copy_from_slice(&[0, 4, 1, 2, 3, 5]);
        surround.gain = -256; // -1.0 dB in S7.8

        let pkt6 = surround.to_packet().expect("serialize 5.1 OpusHead");
        let parsed6 = OpusHeader::parse(&pkt6).expect("parse 5.1 OpusHead");
        assert_eq!(parsed6.channels, 6);
        assert_eq!(parsed6.channel_mapping, 1);
        assert_eq!(parsed6.nb_streams, 4);
        assert_eq!(parsed6.nb_coupled, 2);
        assert_eq!(parsed6.gain, -256);
        assert_eq!(&parsed6.stream_map[..6], &[0, 4, 1, 2, 3, 5]);
    }

    #[test]
    fn parse_rejects_invalid_headers() {
        let mut h = OpusHeader::new();
        assert_eq!(opus_header_parse(b"OpusHead", &mut h), 0);

        let mut bad_magic = vec![0u8; 19];
        bad_magic[..8].copy_from_slice(b"NotOpus!");
        assert_eq!(opus_header_parse(&bad_magic, &mut h), 0);

        let mut bad_version = vec![0u8; 19];
        bad_version[..8].copy_from_slice(b"OpusHead");
        bad_version[8] = 16; // major version 1 != 0
        bad_version[9] = 2;
        assert_eq!(opus_header_parse(&bad_version, &mut h), 0);

        let mut bad_channels = vec![0u8; 19];
        bad_channels[..8].copy_from_slice(b"OpusHead");
        bad_channels[8] = 1;
        bad_channels[9] = 3; // > 2 with channel_mapping == 0
        assert_eq!(opus_header_parse(&bad_channels, &mut h), 0);
    }

    #[test]
    fn write_header_packs_xiph_extradata() {
        let mut header = OpusHeader::new();
        opus_prepare_header(2, 48_000, &mut header);

        let mut extra = Vec::new();
        assert_eq!(opus_write_header(&mut extra, &header, Some("libopus 1.4")), 0);

        // Xiph lacing: count-1 = 1 (2 packets), packet 0 size = 19 (< 255)
        assert!(extra.len() > 2 + 19 + 8);
        assert_eq!(extra[0], 1);
        assert_eq!(extra[1], 19);
        assert_eq!(&extra[2..10], b"OpusHead");
        assert_eq!(&extra[21..29], b"OpusTags");
        assert_eq!(u32::from_le_bytes(extra[29..33].try_into().unwrap()), 11);
        assert_eq!(&extra[33..44], b"libopus 1.4");
    }
}
