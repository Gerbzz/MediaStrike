//! Pure-Rust port of `videolan/vlc` `modules/codec/opus_header.c`
//! (Ogg Opus identification and comment header parsing/serialization).
//!
//! Ported from upstream `videolan/vlc` (`modules/codec/opus_header.c` and
//! companion `modules/codec/opus_header.h` / `modules/demux/xiph.h` helpers).
//! Original file copyright (C) 2012 Xiph.Org Foundation (BSD-3-Clause) within
//! `videolan/vlc` (licensed under LGPL-2.1-or-later / GPL-2.0-or-later).

use crate::prelude::*;

/// Magic bytes identifying an Opus identification header (`"OpusHead"`).
pub const OPUS_HEAD_MAGIC: &[u8; 8] = b"OpusHead";

/// Magic bytes identifying an Opus comment header (`"OpusTags"`).
pub const OPUS_TAGS_MAGIC: &[u8; 8] = b"OpusTags";

/// Minimum byte length of an `OpusHead` packet.
pub const OPUS_HEADER_MIN_SIZE: usize = 19;

/// Default pre-skip in 48 kHz samples (80 ms = 3840 samples).
pub const OPUS_DEFAULT_PRESKIP: i32 = 3840;

/// Default comment padding size in bytes (matches `opus-tools` / VLC).
pub const OPUS_COMMENT_PADDING: usize = 512;

/// Maximum number of packets in a Xiph laced extradata blob (`XIPH_MAX_HEADER_COUNT`).
pub const XIPH_MAX_HEADER_COUNT: usize = 256;

/// Parsed or constructed Ogg Opus identification header (`OpusHeader`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpusHeader {
    /// Opus encapsulation version (0 or 1; major version nibble must be 0).
    pub version: i32,
    /// Number of output channels (`1..=255`).
    pub channels: i32,
    /// Number of 48 kHz samples to discard from decoder output at stream start.
    pub preskip: i32,
    /// Original input sample rate in Hz (`0` if unspecified).
    pub input_sample_rate: u32,
    /// Output gain in dB as signed Q7.8 fixed-point (`S7.8`), zero whenever possible.
    pub gain: i32,
    /// Channel mapping family (`0`, `1`, `2`, `3`, or `255`).
    pub channel_mapping: u8,
    /// Total number of Opus elementary streams (`N`), used when `channel_mapping != 0`.
    pub nb_streams: i32,
    /// Number of coupled (stereo) streams (`M`), used when `channel_mapping != 0`.
    pub nb_coupled: i32,
    /// Channel-to-stream mapping table (`255` entries).
    pub stream_map: [u8; 255],
    /// Ambisonics decoding matrix bytes (used when `channel_mapping == 3`).
    pub dmatrix: Vec<u8>,
}

impl Default for OpusHeader {
    fn default() -> Self {
        Self {
            version: 0,
            channels: 0,
            preskip: OPUS_DEFAULT_PRESKIP,
            input_sample_rate: 0,
            gain: 0,
            channel_mapping: 255,
            nb_streams: 0,
            nb_coupled: 0,
            stream_map: [0u8; 255],
            dmatrix: Vec::new(),
        }
    }
}

impl OpusHeader {
    /// Creates a newly initialized `OpusHeader` matching `opus_header_init`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets all header fields to `opus_header_init` defaults.
    pub fn init(&mut self) {
        opus_header_init(self);
    }

    /// Releases the decoding matrix buffer, matching `opus_header_clean`.
    pub fn clean(&mut self) {
        opus_header_clean(self);
    }

    /// Returns the byte length of the decoding matrix (`dmatrix_size`).
    pub fn dmatrix_size(&self) -> usize {
        self.dmatrix.len()
    }
}

/// Mutable byte-buffer cursor mirroring upstream `Packet`.
struct Packet<'a> {
    data: &'a mut [u8],
    pos: usize,
}

impl<'a> Packet<'a> {
    fn new(data: &'a mut [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn write_uint32(&mut self, val: u32) -> bool {
        let Some(end) = self.pos.checked_add(4) else {
            return false;
        };
        if end > self.data.len() {
            return false;
        }
        self.data[self.pos..end].copy_from_slice(&val.to_le_bytes());
        self.pos = end;
        true
    }

    fn write_uint16(&mut self, val: u16) -> bool {
        let Some(end) = self.pos.checked_add(2) else {
            return false;
        };
        if end > self.data.len() {
            return false;
        }
        self.data[self.pos..end].copy_from_slice(&val.to_le_bytes());
        self.pos = end;
        true
    }

    fn write_chars(&mut self, bytes: &[u8]) -> bool {
        let Some(end) = self.pos.checked_add(bytes.len()) else {
            return false;
        };
        if end > self.data.len() {
            return false;
        }
        self.data[self.pos..end].copy_from_slice(bytes);
        self.pos = end;
        true
    }
}

/// Read-only byte-buffer cursor mirroring upstream `ROPacket`.
struct ROPacket<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> ROPacket<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn read_uint32(&mut self) -> Option<u32> {
        let end = self.pos.checked_add(4)?;
        if end > self.data.len() {
            return None;
        }
        let val = u32::from_le_bytes([
            self.data[self.pos],
            self.data[self.pos + 1],
            self.data[self.pos + 2],
            self.data[self.pos + 3],
        ]);
        self.pos = end;
        Some(val)
    }

    fn read_uint16(&mut self) -> Option<u16> {
        let end = self.pos.checked_add(2)?;
        if end > self.data.len() {
            return None;
        }
        let val = u16::from_le_bytes([self.data[self.pos], self.data[self.pos + 1]]);
        self.pos = end;
        Some(val)
    }

    fn read_u8(&mut self) -> Option<u8> {
        if self.pos >= self.data.len() {
            return None;
        }
        let val = self.data[self.pos];
        self.pos += 1;
        Some(val)
    }

    fn read_chars(&mut self, dst: &mut [u8]) -> bool {
        let Some(end) = self.pos.checked_add(dst.len()) else {
            return false;
        };
        if end > self.data.len() {
            return false;
        }
        dst.copy_from_slice(&self.data[self.pos..end]);
        self.pos = end;
        true
    }
}

/// Initializes an `OpusHeader` with default values (`opus_header_init`).
pub fn opus_header_init(h: &mut OpusHeader) {
    h.version = 0;
    h.channels = 0;
    h.preskip = OPUS_DEFAULT_PRESKIP;
    h.input_sample_rate = 0;
    h.gain = 0;
    h.channel_mapping = 255;
    h.nb_streams = 0;
    h.nb_coupled = 0;
    h.stream_map.fill(0);
    h.dmatrix.clear();
}

/// Cleans up an `OpusHeader` by releasing its decoding matrix (`opus_header_clean`).
pub fn opus_header_clean(h: &mut OpusHeader) {
    h.dmatrix = Vec::new();
}

/// Parses an Ogg Opus `OpusHead` packet into `h` (`opus_header_parse`).
///
/// Returns `true` on success and `false` if the header is malformed or unsupported.
pub fn opus_header_parse(packet: &[u8], h: &mut OpusHeader) -> bool {
    if packet.len() < OPUS_HEADER_MIN_SIZE {
        return false;
    }

    let mut p = ROPacket::new(packet);
    let mut magic = [0u8; 8];
    if !p.read_chars(&mut magic) || &magic != OPUS_HEAD_MAGIC {
        return false;
    }

    let Some(ver) = p.read_u8() else {
        return false;
    };
    h.version = ver as i32;
    if (h.version & 240) != 0 {
        // Only major version 0 supported.
        return false;
    }

    let Some(ch) = p.read_u8() else {
        return false;
    };
    h.channels = ch as i32;
    if h.channels == 0 {
        return false;
    }

    let Some(preskip) = p.read_uint16() else {
        return false;
    };
    h.preskip = preskip as i32;

    let Some(sample_rate) = p.read_uint32() else {
        return false;
    };
    h.input_sample_rate = sample_rate;

    let Some(raw_gain) = p.read_uint16() else {
        return false;
    };
    h.gain = (raw_gain as i16) as i32;

    let Some(mapping) = p.read_u8() else {
        return false;
    };
    h.channel_mapping = mapping;

    if h.channel_mapping == 0 {
        if h.channels > 2 {
            return false;
        }
        h.nb_streams = 1;
        h.nb_coupled = if h.channels > 1 { 1 } else { 0 };
        h.stream_map[0] = 0;
        h.stream_map[1] = 1;
        h.dmatrix.clear();
    } else if h.channel_mapping < 4 {
        let Some(streams) = p.read_u8() else {
            return false;
        };
        if streams < 1 {
            return false;
        }
        h.nb_streams = streams as i32;

        let Some(coupled) = p.read_u8() else {
            return false;
        };
        if (coupled as i32) > h.nb_streams {
            return false;
        }
        h.nb_coupled = coupled as i32;

        if h.channel_mapping <= 2 {
            // Multi-stream support
            if h.nb_coupled + h.nb_streams > 255 {
                return false;
            }
            for i in 0..(h.channels as usize) {
                let Some(map_entry) = p.read_u8() else {
                    return false;
                };
                h.stream_map[i] = map_entry;
                if (map_entry as i32) > (h.nb_streams + h.nb_coupled) && map_entry != 255 {
                    return false;
                }
            }
            h.dmatrix.clear();
        } else {
            // Decoding matrix (channel_mapping == 3)
            if h.nb_coupled + h.nb_streams > 255 {
                return false;
            }
            let matrix_entries = (h.channels as usize) * ((h.nb_streams + h.nb_coupled) as usize);
            let matrix_size = packet.len() - p.pos;
            if matrix_size < matrix_entries * 2 {
                return false;
            }
            let mut matrix = vec![0u8; matrix_size];
            if !p.read_chars(&mut matrix) {
                return false;
            }
            h.dmatrix = matrix;
        }
    } else {
        h.dmatrix.clear();
    }

    // For version 0/1 we know there won't be any more data,
    // so reject any packets that have data past the end.
    if (h.version == 0 || h.version == 1) && p.pos != packet.len() {
        return false;
    }

    true
}

/// Initializes a Vorbis-style `OpusTags` comment packet buffer (`comment_init`).
fn comment_init(vendor: Option<&str>) -> Vec<u8> {
    let vendor_bytes = vendor.unwrap_or("unknown").as_bytes();
    let vendor_length = vendor_bytes.len();
    let mut buf = Vec::with_capacity(8 + 4 + vendor_length + 4);
    buf.extend_from_slice(OPUS_TAGS_MAGIC);
    buf.extend_from_slice(&(vendor_length as u32).to_le_bytes());
    buf.extend_from_slice(vendor_bytes);
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf
}

/// Appends a `"TAG=value"` comment entry to an `OpusTags` buffer (`comment_add`).
fn comment_add(comments: &mut Vec<u8>, tag: Option<&str>, val: &str) -> VlcResult<()> {
    if comments.len() < 16 {
        return Err(VlcError::InvalidArg("OpusTags buffer too short".into()));
    }
    let vendor_length = u32::from_le_bytes([comments[8], comments[9], comments[10], comments[11]]) as usize;
    let count_offset = 12usize
        .checked_add(vendor_length)
        .ok_or(VlcError::NoMem)?;
    let count_end = count_offset.checked_add(4).ok_or(VlcError::NoMem)?;
    if count_end > comments.len() {
        return Err(VlcError::InvalidArg("OpusTags vendor length out of bounds".into()));
    }

    let user_comment_list_length = u32::from_le_bytes([
        comments[count_offset],
        comments[count_offset + 1],
        comments[count_offset + 2],
        comments[count_offset + 3],
    ]);

    let tag_bytes = tag.map(str::as_bytes).unwrap_or(&[]);
    let val_bytes = val.as_bytes();
    let comment_len = tag_bytes
        .len()
        .checked_add(val_bytes.len())
        .ok_or(VlcError::NoMem)?;
    let comment_len_u32 = u32::try_from(comment_len)
        .map_err(|_| VlcError::InvalidArg("Opus comment exceeds u32 length".into()))?;

    comments.reserve(4 + comment_len);
    comments.extend_from_slice(&comment_len_u32.to_le_bytes());
    comments.extend_from_slice(tag_bytes);
    comments.extend_from_slice(val_bytes);

    let updated_count = user_comment_list_length.wrapping_add(1).to_le_bytes();
    comments[count_offset..count_end].copy_from_slice(&updated_count);
    Ok(())
}

/// Zero-pads an `OpusTags` comment packet to at least `OPUS_COMMENT_PADDING` bytes
/// aligned to Ogg page segment boundaries (`comment_pad`).
fn comment_pad(comments: &mut Vec<u8>) -> VlcResult<()> {
    if usize::MAX - comments.len() < OPUS_COMMENT_PADDING + 255 {
        return Err(VlcError::NoMem);
    }
    let newlen = ((comments.len() + OPUS_COMMENT_PADDING) / 255 + 1) * 255 - 1;
    comments.resize(newlen, 0);
    Ok(())
}

/// Populates an `OpusHeader` for encoding with the given channel count and rate
/// (`opus_prepare_header`).
pub fn opus_prepare_header(channels: u32, rate: u32, header: &mut OpusHeader) {
    header.version = 1;
    header.channels = channels as i32;
    header.nb_streams = header.channels;
    header.nb_coupled = 0;
    header.input_sample_rate = rate;
    header.gain = 0; // 0 dB
    header.channel_mapping = if header.channels > 8 {
        255
    } else if header.channels > 2 {
        1
    } else {
        0
    };
}

/// Serializes an `OpusHeader` into an `OpusHead` packet (`opus_header_to_packet`).
///
/// Returns the number of bytes written, or `0` if `packet` is too small or the
/// header cannot fit.
pub fn opus_header_to_packet(h: &OpusHeader, packet: &mut [u8]) -> usize {
    if packet.len() < OPUS_HEADER_MIN_SIZE {
        return 0;
    }

    let mut p = Packet::new(packet);
    if !p.write_chars(OPUS_HEAD_MAGIC) {
        return 0;
    }
    // Version is 1
    if !p.write_chars(&[1]) {
        return 0;
    }
    if !p.write_chars(&[h.channels as u8]) {
        return 0;
    }
    if !p.write_uint16(h.preskip as u16) {
        return 0;
    }
    if !p.write_uint32(h.input_sample_rate) {
        return 0;
    }
    if !p.write_uint16(h.gain as u16) {
        return 0;
    }
    if !p.write_chars(&[h.channel_mapping]) {
        return 0;
    }

    if h.channel_mapping == 1 {
        if !p.write_chars(&[h.nb_streams as u8]) {
            return 0;
        }
        if !p.write_chars(&[h.nb_coupled as u8]) {
            return 0;
        }
        if h.channels < 0 || (h.channels as usize) > h.stream_map.len() {
            return 0;
        }
        for i in 0..(h.channels as usize) {
            if !p.write_chars(&[h.stream_map[i]]) {
                return 0;
            }
        }
    }

    p.pos
}

/// Packs multiple header packets into Xiph laced extradata (`xiph_PackHeaders`).
pub fn xiph_pack_headers(packets: &[&[u8]]) -> VlcResult<Vec<u8>> {
    let packet_count = packets.len();
    if packet_count == 0 || packet_count > XIPH_MAX_HEADER_COUNT {
        return Err(VlcError::InvalidArg("invalid Xiph header packet count".into()));
    }

    let mut payload_size: usize = 0;
    let mut header_size: usize = 1;
    for (i, pkt) in packets.iter().enumerate() {
        payload_size = payload_size
            .checked_add(pkt.len())
            .ok_or(VlcError::NoMem)?;
        if i < packet_count - 1 {
            header_size = header_size
                .checked_add(1 + pkt.len() / 255)
                .ok_or(VlcError::NoMem)?;
        }
    }

    let total_size = header_size
        .checked_add(payload_size)
        .ok_or(VlcError::NoMem)?;
    let mut extra = Vec::with_capacity(total_size);
    extra.push((packet_count - 1) as u8);

    for pkt in &packets[..packet_count - 1] {
        let mut t = pkt.len();
        loop {
            if t >= 255 {
                extra.push(255);
                t -= 255;
            } else {
                extra.push(t as u8);
                break;
            }
        }
    }

    for pkt in packets {
        extra.extend_from_slice(pkt);
    }

    debug_assert_eq!(extra.len(), total_size);
    Ok(extra)
}

/// Splits Xiph laced extradata into individual packet slices (`xiph_SplitHeaders`).
pub fn xiph_split_headers(extra: &[u8]) -> VlcResult<Vec<&[u8]>> {
    if extra.is_empty() {
        return Err(VlcError::Generic("empty Xiph extradata".into()));
    }
    let count = (extra[0] as usize) + 1;
    if count > extra.len() || count > XIPH_MAX_HEADER_COUNT {
        return Err(VlcError::Generic("invalid Xiph header count".into()));
    }

    let mut pos = 1usize;
    let mut sizes = Vec::with_capacity(count);
    let mut total_payload_minus_last: usize = 0;

    for _ in 0..(count - 1) {
        let mut pkt_size: usize = 0;
        loop {
            if pos >= extra.len() {
                return Err(VlcError::Generic("truncated Xiph header size table".into()));
            }
            let b = extra[pos];
            pos += 1;
            pkt_size = pkt_size
                .checked_add(b as usize)
                .ok_or_else(|| VlcError::Generic("Xiph packet size overflow".into()))?;
            if b != 255 {
                break;
            }
        }
        total_payload_minus_last = total_payload_minus_last
            .checked_add(pkt_size)
            .ok_or_else(|| VlcError::Generic("Xiph total payload overflow".into()))?;
        sizes.push(pkt_size);
    }

    if pos.checked_add(total_payload_minus_last).is_none_or(|end| end > extra.len()) {
        return Err(VlcError::Generic("Xiph extradata payload truncated".into()));
    }

    let mut packets = Vec::with_capacity(count);
    for pkt_size in sizes {
        packets.push(&extra[pos..pos + pkt_size]);
        pos += pkt_size;
    }
    packets.push(&extra[pos..]);
    Ok(packets)
}

/// Appends a packet to an existing Xiph laced extradata buffer (`xiph_AppendHeaders`).
pub fn xiph_append_headers(extra: &mut Vec<u8>, data: &[u8]) -> VlcResult<()> {
    let packed = if !extra.is_empty() {
        let existing = xiph_split_headers(extra)?;
        if existing.len() >= XIPH_MAX_HEADER_COUNT {
            return Err(VlcError::Generic("Xiph header count limit reached".into()));
        }
        let mut all = existing;
        all.push(data);
        xiph_pack_headers(&all)?
    } else {
        xiph_pack_headers(&[data])?
    };

    *extra = packed;
    Ok(())
}

/// Builds Xiph-laced Ogg Opus extradata containing `OpusHead` and padded `OpusTags`
/// (`opus_write_header`).
pub fn opus_write_header(header: &OpusHeader, vendor: Option<&str>) -> VlcResult<Vec<u8>> {
    let mut header_data = [0u8; 100];
    let packet_size = opus_header_to_packet(header, &mut header_data);

    let mut comments = comment_init(vendor);
    comment_add(&mut comments, Some("ENCODER="), "VLC media player")?;
    comment_pad(&mut comments)?;

    let mut extra = Vec::new();
    for pkt in [&header_data[..packet_size], comments.as_slice()] {
        if xiph_append_headers(&mut extra, pkt).is_err() {
            extra.clear();
        }
    }

    Ok(extra)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_init_and_prepare_header() {
        let mut h = OpusHeader::new();
        assert_eq!(h.version, 0);
        assert_eq!(h.channels, 0);
        assert_eq!(h.preskip, 3840);
        assert_eq!(h.input_sample_rate, 0);
        assert_eq!(h.gain, 0);
        assert_eq!(h.channel_mapping, 255);
        assert!(h.dmatrix.is_empty());

        opus_prepare_header(2, 48_000, &mut h);
        assert_eq!(h.version, 1);
        assert_eq!(h.channels, 2);
        assert_eq!(h.nb_streams, 2);
        assert_eq!(h.nb_coupled, 0);
        assert_eq!(h.input_sample_rate, 48_000);
        assert_eq!(h.channel_mapping, 0);

        opus_prepare_header(6, 44_100, &mut h);
        assert_eq!(h.channel_mapping, 1);

        opus_prepare_header(10, 48_000, &mut h);
        assert_eq!(h.channel_mapping, 255);
    }

    #[test]
    fn test_parse_stereo_and_negative_gain_plus_rejections() {
        // OpusHead, v1, 2ch, preskip=312, rate=48000, gain=-256 (0xFF00), mapping=0
        let mut pkt = Vec::new();
        pkt.extend_from_slice(OPUS_HEAD_MAGIC);
        pkt.push(1); // version
        pkt.push(2); // channels
        pkt.extend_from_slice(&312u16.to_le_bytes());
        pkt.extend_from_slice(&48_000u32.to_le_bytes());
        pkt.extend_from_slice(&(-256i16 as u16).to_le_bytes());
        pkt.push(0); // channel_mapping

        let mut h = OpusHeader::new();
        assert!(opus_header_parse(&pkt, &mut h));
        assert_eq!(h.version, 1);
        assert_eq!(h.channels, 2);
        assert_eq!(h.preskip, 312);
        assert_eq!(h.input_sample_rate, 48_000);
        assert_eq!(h.gain, -256);
        assert_eq!(h.channel_mapping, 0);
        assert_eq!(h.nb_streams, 1);
        assert_eq!(h.nb_coupled, 1);
        assert_eq!(h.stream_map[0], 0);
        assert_eq!(h.stream_map[1], 1);

        // Too short
        assert!(!opus_header_parse(&pkt[..18], &mut h));
        // Trailing byte for version 1
        let mut with_extra = pkt.clone();
        with_extra.push(0);
        assert!(!opus_header_parse(&with_extra, &mut h));
        // Major version != 0
        let mut bad_ver = pkt.clone();
        bad_ver[8] = 16;
        assert!(!opus_header_parse(&bad_ver, &mut h));
        // Mapping 0 with 3 channels
        let mut bad_ch = pkt.clone();
        bad_ch[9] = 3;
        assert!(!opus_header_parse(&bad_ch, &mut h));
    }

    #[test]
    fn test_parse_multistream_and_dmatrix() {
        // Mapping 1: 5.1 (6ch, 4 streams, 2 coupled)
        let mut pkt = Vec::new();
        pkt.extend_from_slice(OPUS_HEAD_MAGIC);
        pkt.push(1);
        pkt.push(6);
        pkt.extend_from_slice(&312u16.to_le_bytes());
        pkt.extend_from_slice(&48_000u32.to_le_bytes());
        pkt.extend_from_slice(&0u16.to_le_bytes());
        pkt.push(1); // mapping 1
        pkt.push(4); // nb_streams
        pkt.push(2); // nb_coupled
        pkt.extend_from_slice(&[0, 4, 1, 2, 3, 5]);

        let mut h = OpusHeader::new();
        assert!(opus_header_parse(&pkt, &mut h));
        assert_eq!(h.nb_streams, 4);
        assert_eq!(h.nb_coupled, 2);
        assert_eq!(&h.stream_map[..6], &[0, 4, 1, 2, 3, 5]);
        assert!(h.dmatrix.is_empty());

        // Mapping 3: ambisonics decoding matrix (2ch, 2 streams, 0 coupled => 4 entries * 2 = 8 bytes)
        let mut matrix_pkt = Vec::new();
        matrix_pkt.extend_from_slice(OPUS_HEAD_MAGIC);
        matrix_pkt.push(1);
        matrix_pkt.push(2);
        matrix_pkt.extend_from_slice(&312u16.to_le_bytes());
        matrix_pkt.extend_from_slice(&48_000u32.to_le_bytes());
        matrix_pkt.extend_from_slice(&0u16.to_le_bytes());
        matrix_pkt.push(3); // mapping 3
        matrix_pkt.push(2); // nb_streams
        matrix_pkt.push(0); // nb_coupled
        let matrix_bytes = [1u8, 2, 3, 4, 5, 6, 7, 8];
        matrix_pkt.extend_from_slice(&matrix_bytes);

        assert!(opus_header_parse(&matrix_pkt, &mut h));
        assert_eq!(h.dmatrix.as_slice(), &matrix_bytes);
        assert_eq!(h.dmatrix_size(), 8);

        opus_header_clean(&mut h);
        assert!(h.dmatrix.is_empty());

        // Truncated matrix must fail
        assert!(!opus_header_parse(&matrix_pkt[..matrix_pkt.len() - 1], &mut h));
    }

    #[test]
    fn test_write_header_and_xiph_roundtrip() {
        let mut h = OpusHeader::new();
        opus_prepare_header(6, 48_000, &mut h);
        h.preskip = 312;
        h.nb_streams = 4;
        h.nb_coupled = 2;
        h.stream_map[..6].copy_from_slice(&[0, 4, 1, 2, 3, 5]);

        let extra = opus_write_header(&h, Some("libopus 1.4")).expect("write header");
        let packets = xiph_split_headers(&extra).expect("split xiph headers");
        assert_eq!(packets.len(), 2);

        let mut parsed = OpusHeader::new();
        assert!(opus_header_parse(packets[0], &mut parsed));
        assert_eq!(parsed.version, 1);
        assert_eq!(parsed.channels, 6);
        assert_eq!(parsed.preskip, 312);
        assert_eq!(parsed.input_sample_rate, 48_000);
        assert_eq!(parsed.channel_mapping, 1);
        assert_eq!(parsed.nb_streams, 4);
        assert_eq!(parsed.nb_coupled, 2);
        assert_eq!(&parsed.stream_map[..6], &[0, 4, 1, 2, 3, 5]);

        let tags = packets[1];
        assert!(tags.starts_with(OPUS_TAGS_MAGIC));
        assert_eq!((tags.len() + 1) % 255, 0);
        assert!(tags.len() > OPUS_COMMENT_PADDING);
        let vendor_len = u32::from_le_bytes([tags[8], tags[9], tags[10], tags[11]]) as usize;
        assert_eq!(&tags[12..12 + vendor_len], b"libopus 1.4");
        let comment_count = u32::from_le_bytes([
            tags[12 + vendor_len],
            tags[13 + vendor_len],
            tags[14 + vendor_len],
            tags[15 + vendor_len],
        ]);
        assert_eq!(comment_count, 1);
        let c0_offset = 16 + vendor_len;
        let c0_len = u32::from_le_bytes([
            tags[c0_offset],
            tags[c0_offset + 1],
            tags[c0_offset + 2],
            tags[c0_offset + 3],
        ]) as usize;
        assert_eq!(
            &tags[c0_offset + 4..c0_offset + 4 + c0_len],
            b"ENCODER=VLC media player"
        );
    }
}
