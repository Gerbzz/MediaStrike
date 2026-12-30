//! Pure-Rust port of `videolan/vlc` header `modules/access/mms/mmsh.h`
//! (MMS-over-HTTP chunk and access state structures).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/access/mms/mmsh.h`
//! - Copyright (C) 2001, 2002 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   also compatible with GPL-2.0-or-later in MediaStrike.

use std::fmt;

use crate::prelude::*;

/// Internal read buffer size (`BUFFER_SIZE` in `modules/access/mms/mmsh.h`).
pub const BUFFER_SIZE: usize = 65536;

/// Total backing buffer capacity including the trailing NUL guard byte
/// (`BUFFER_SIZE + 1` in `access_sys_t::buffer`).
pub const MMSH_BUFFER_CAPACITY: usize = BUFFER_SIZE + 1;

/// Minimum MMSH chunk prefix size in bytes (`i_type` + `i_size`).
pub const MMSH_CHUNK_PREFIX_SIZE: usize = 4;

/// Full MMSH chunk header size in bytes (`i_type`, `i_size`, `i_sequence`,
/// `i_unknown`, `i_size2`).
pub const MMSH_CHUNK_HEADER_SIZE: usize = 12;

/// Maximum MMSH chunk payload bytes that fit inside [`BUFFER_SIZE`] after the
/// 12-byte header (`BUFFER_SIZE - 12`).
pub const MMSH_CHUNK_MAX_DATA_SIZE: usize = BUFFER_SIZE - MMSH_CHUNK_HEADER_SIZE;

/// MMS protocol identifiers matching `modules/access/mms/mms.h`.
pub const MMS_PROTO_AUTO: i32 = 0;
pub const MMS_PROTO_TCP: i32 = 1;
pub const MMS_PROTO_UDP: i32 = 2;
pub const MMS_PROTO_HTTP: i32 = 3;

/// ASF stream codec category constants matching `modules/access/mms/asf.h`.
pub const ASF_CODEC_TYPE_VIDEO: i32 = 0x0001;
pub const ASF_CODEC_TYPE_AUDIO: i32 = 0x0002;
pub const ASF_CODEC_TYPE_UNKNOWN: i32 = 0xffff;

/// Maximum number of ASF streams tracked in [`AsfHeader`].
pub const ASF_MAX_STREAMS: usize = 128;

/// MMSH wire chunk type identifiers (`chunk_t::i_type`, little-endian `$X`).
pub const MMSH_CHUNK_TYPE_RESET: u16 = 0x4324; // "$C" Stream Change Notification
pub const MMSH_CHUNK_TYPE_DATA: u16 = 0x4424; // "$D" ASF Data Packet
pub const MMSH_CHUNK_TYPE_END: u16 = 0x4524; // "$E" End-of-Stream Notification
pub const MMSH_CHUNK_TYPE_HEADER: u16 = 0x4824; // "$H" ASF Header Packet
pub const MMSH_CHUNK_TYPE_METADATA: u16 = 0x4D24; // "$M" Metadata Packet
pub const MMSH_CHUNK_TYPE_PACKET_PAIR: u16 = 0x5024; // "$P" Packet-Pair Packet
pub const MMSH_CHUNK_TYPE_TEST: u16 = 0x5424; // "$T" Test Data Notification

/// Typed representation of MMSH chunk framing types (`chunk_t::i_type`).
#[repr(u16)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MmshChunkType {
    Reset = MMSH_CHUNK_TYPE_RESET,
    Data = MMSH_CHUNK_TYPE_DATA,
    End = MMSH_CHUNK_TYPE_END,
    Header = MMSH_CHUNK_TYPE_HEADER,
    Metadata = MMSH_CHUNK_TYPE_METADATA,
    PacketPair = MMSH_CHUNK_TYPE_PACKET_PAIR,
    Test = MMSH_CHUNK_TYPE_TEST,
}

impl MmshChunkType {
    /// Returns the raw 16-bit wire identifier.
    pub const fn as_u16(self) -> u16 {
        self as u16
    }

    /// Returns `true` if this chunk carries ASF header or data payload bytes.
    pub const fn carries_asf_payload(self) -> bool {
        matches!(self, Self::Header | Self::Data)
    }
}

impl TryFrom<u16> for MmshChunkType {
    type Error = VlcError;

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        match value {
            MMSH_CHUNK_TYPE_RESET => Ok(Self::Reset),
            MMSH_CHUNK_TYPE_DATA => Ok(Self::Data),
            MMSH_CHUNK_TYPE_END => Ok(Self::End),
            MMSH_CHUNK_TYPE_HEADER => Ok(Self::Header),
            MMSH_CHUNK_TYPE_METADATA => Ok(Self::Metadata),
            MMSH_CHUNK_TYPE_PACKET_PAIR => Ok(Self::PacketPair),
            MMSH_CHUNK_TYPE_TEST => Ok(Self::Test),
            _ => Err(VlcError::Unsupported(format!(
                "unrecognized MMSH chunk type: 0x{value:04x}"
            ))),
        }
    }
}

/// MMS transport protocol selection (`access_sys_t::i_proto`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MmshProto {
    Auto = MMS_PROTO_AUTO,
    Tcp = MMS_PROTO_TCP,
    Udp = MMS_PROTO_UDP,
    #[default]
    Http = MMS_PROTO_HTTP,
}

impl TryFrom<i32> for MmshProto {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            MMS_PROTO_AUTO => Ok(Self::Auto),
            MMS_PROTO_TCP => Ok(Self::Tcp),
            MMS_PROTO_UDP => Ok(Self::Udp),
            MMS_PROTO_HTTP => Ok(Self::Http),
            _ => Err(VlcError::InvalidArg(format!("unknown MMS protocol: {value}"))),
        }
    }
}

/// Parsed URL descriptor mirroring `vlc_url_t` fields used by `mmsh`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MmshUrl {
    pub protocol: String,
    pub username: String,
    pub password: String,
    pub host: String,
    pub port: u16,
    pub path: String,
    pub option: String,
}

#[allow(non_camel_case_types)]
pub type vlc_url_t = MmshUrl;

impl MmshUrl {
    /// Parses a URL string into an [`MmshUrl`] without allocating raw C strings.
    pub fn parse(raw: &str) -> VlcResult<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(VlcError::InvalidArg("empty URL".to_string()));
        }

        let (protocol, after_scheme) = if let Some(idx) = trimmed.find("://") {
            (&trimmed[..idx], &trimmed[idx + 3..])
        } else {
            ("", trimmed)
        };

        let (authority, path_and_query) = match after_scheme.find('/') {
            Some(idx) => (&after_scheme[..idx], &after_scheme[idx..]),
            None => (after_scheme, ""),
        };

        let (path, option) = match path_and_query.find('?') {
            Some(idx) => (&path_and_query[..idx], &path_and_query[idx + 1..]),
            None => (path_and_query, ""),
        };

        let (userinfo, hostport) = match authority.rfind('@') {
            Some(idx) => (&authority[..idx], &authority[idx + 1..]),
            None => ("", authority),
        };

        let (username, password) = if userinfo.is_empty() {
            ("", "")
        } else if let Some(idx) = userinfo.find(':') {
            (&userinfo[..idx], &userinfo[idx + 1..])
        } else {
            (userinfo, "")
        };

        let (host, port) = if hostport.starts_with('[') {
            if let Some(end_bracket) = hostport.find(']') {
                let h = &hostport[1..end_bracket];
                let rest = &hostport[end_bracket + 1..];
                let p = if let Some(port_str) = rest.strip_prefix(':') {
                    port_str.parse::<u16>().map_err(|_| {
                        VlcError::InvalidArg(format!("invalid port in URL: {raw}"))
                    })?
                } else {
                    0
                };
                (h, p)
            } else {
                return Err(VlcError::InvalidArg(format!(
                    "unclosed IPv6 host bracket in URL: {raw}"
                )));
            }
        } else if let Some(colon) = hostport.rfind(':') {
            let port_str = &hostport[colon + 1..];
            let p = if port_str.is_empty() {
                0
            } else {
                port_str.parse::<u16>().map_err(|_| {
                    VlcError::InvalidArg(format!("invalid port in URL: {raw}"))
                })?
            };
            (&hostport[..colon], p)
        } else {
            (hostport, 0)
        };

        Ok(Self {
            protocol: protocol.to_string(),
            username: username.to_string(),
            password: password.to_string(),
            host: host.to_string(),
            port,
            path: path.to_string(),
            option: option.to_string(),
        })
    }

    /// Returns the effective TCP port, defaulting to `80` when unset (`0`).
    pub const fn effective_port(&self) -> u16 {
        if self.port == 0 { 80 } else { self.port }
    }
}

/// 128-bit GUID matching `vlc_guid_t` (`xClientGUID` in MMSH requests).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct MmshGuid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

#[allow(non_camel_case_types)]
pub type vlc_guid_t = MmshGuid;

impl MmshGuid {
    /// Constructs a GUID from its four standard Microsoft/ASF components.
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }

    /// Formats the GUID in standard uppercase hyphenated notation without braces.
    pub fn to_hyphenated_string(self) -> String {
        format!(
            "{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
            self.data1,
            self.data2,
            self.data3,
            self.data4[0],
            self.data4[1],
            self.data4[2],
            self.data4[3],
            self.data4[4],
            self.data4[5],
            self.data4[6],
            self.data4[7],
        )
    }
}

impl fmt::Display for MmshGuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_hyphenated_string())
    }
}

/// Per-stream ASF selection entry (`asf_stream_t` in `modules/access/mms/asf.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AsfStream {
    pub i_cat: i32,
    pub i_bitrate: i32,
    pub i_selected: i32,
}

#[allow(non_camel_case_types)]
pub type asf_stream_t = AsfStream;

impl Default for AsfStream {
    fn default() -> Self {
        Self {
            i_cat: ASF_CODEC_TYPE_UNKNOWN,
            i_bitrate: -1,
            i_selected: 0,
        }
    }
}

/// Parsed ASF header summary (`asf_header_t` in `modules/access/mms/asf.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AsfHeader {
    pub i_file_size: i64,
    pub i_data_packets_count: i64,
    pub i_min_data_packet_size: i32,
    pub stream: [AsfStream; ASF_MAX_STREAMS],
}

#[allow(non_camel_case_types)]
pub type asf_header_t = AsfHeader;

impl Default for AsfHeader {
    fn default() -> Self {
        Self {
            i_file_size: 0,
            i_data_packets_count: 0,
            i_min_data_packet_size: 0,
            stream: [AsfStream::default(); ASF_MAX_STREAMS],
        }
    }
}

/// Connection metadata representing an open `struct vlc_tls *` stream handle.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MmshTlsSession {
    pub host: String,
    pub port: u16,
    pub is_tls: bool,
    pub bytes_read: u64,
    pub bytes_written: u64,
}

/// MMSH framed packet chunk (`chunk_t` in `modules/access/mms/mmsh.h`).
///
/// Wire layout (little-endian):
/// - bytes `0..2`: `i_type` (`u16`)
/// - bytes `2..4`: `i_size` (`u16`)
/// - bytes `4..8`: `i_sequence` (`u32`, present if `i_size >= 4`)
/// - bytes `8..10`: `i_unknown` (`u16`, present if `i_size >= 6`)
/// - bytes `10..12`: `i_size2` (`u16`, present if `i_size >= 8`; forced to `8` for short headers)
/// - bytes `12..12 + i_data`: `p_data` (`i_data = i_size2 - 8` bytes)
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Chunk {
    pub i_type: u16,
    pub i_size: u16,

    pub i_sequence: u32,
    pub i_unknown: u16,

    pub i_size2: u16,

    pub i_data: i32,
    pub p_data: Vec<u8>,
}

#[allow(non_camel_case_types)]
pub type chunk_t = Chunk;

impl Chunk {
    /// Creates a zeroed [`Chunk`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Parses the 4-byte chunk prefix (`i_type`, `i_size`) and returns `(i_type, i_size)`.
    pub fn parse_prefix(prefix: &[u8]) -> VlcResult<(u16, u16)> {
        if prefix.len() < MMSH_CHUNK_PREFIX_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "MMSH chunk prefix requires {} bytes, got {}",
                MMSH_CHUNK_PREFIX_SIZE,
                prefix.len()
            )));
        }
        let i_type = u16::from_le_bytes([prefix[0], prefix[1]]);
        let i_size = u16::from_le_bytes([prefix[2], prefix[3]]);
        Ok((i_type, i_size))
    }

    /// Parses an MMSH chunk header and payload from a complete chunk byte slice,
    /// enforcing the exact `mmsh.c` bounds guards against integer underflow and
    /// buffer overflow.
    ///
    /// Returns `(chunk, bytes_consumed)`.
    pub fn parse_from_slice(raw: &[u8]) -> VlcResult<(Self, usize)> {
        let (i_type, i_size) = Self::parse_prefix(raw)?;
        let rest_size = usize::from(i_size.min(8));
        let header_end = MMSH_CHUNK_PREFIX_SIZE + rest_size;

        if raw.len() < header_end {
            return Err(VlcError::Io(format!(
                "truncated MMSH chunk header: need {header_end} bytes, got {}",
                raw.len()
            )));
        }

        let i_sequence = if rest_size >= 4 {
            u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]])
        } else {
            let mut tmp = [0u8; 4];
            tmp[..rest_size].copy_from_slice(&raw[4..header_end]);
            u32::from_le_bytes(tmp)
        };

        let i_unknown = if rest_size >= 6 {
            u16::from_le_bytes([raw[8], raw[9]])
        } else {
            0
        };

        let i_size2 = if rest_size < 8 {
            8
        } else {
            let size2 = u16::from_le_bytes([raw[10], raw[11]]);
            if size2 < 8 || usize::from(size2 - 8) > MMSH_CHUNK_MAX_DATA_SIZE {
                return Err(VlcError::InvalidArg(format!(
                    "invalid MMSH chunk size2: {size2}"
                )));
            }
            size2
        };

        let data_len = usize::from(i_size2 - 8);
        let total_len = header_end + data_len;
        if raw.len() < total_len {
            return Err(VlcError::Io(format!(
                "truncated MMSH chunk payload: need {total_len} bytes, got {}",
                raw.len()
            )));
        }

        let p_data = raw[header_end..total_len].to_vec();
        let chunk = Self {
            i_type,
            i_size,
            i_sequence,
            i_unknown,
            i_size2,
            i_data: data_len as i32,
            p_data,
        };
        Ok((chunk, total_len))
    }

    /// Returns the typed [`MmshChunkType`] if `i_type` matches a known MMSH chunk tag.
    pub fn chunk_type(&self) -> VlcResult<MmshChunkType> {
        MmshChunkType::try_from(self.i_type)
    }

    /// Returns the chunk payload slice.
    pub fn payload(&self) -> &[u8] {
        &self.p_data
    }

    /// Validates that `i_size2`, `i_data`, and `p_data.len()` satisfy MMSH invariants.
    pub fn validate(&self) -> VlcResult<()> {
        if self.i_size2 < 8 {
            return Err(VlcError::InvalidArg(format!(
                "invalid MMSH chunk size2: {}",
                self.i_size2
            )));
        }
        let expected_len = usize::from(self.i_size2 - 8);
        if expected_len > MMSH_CHUNK_MAX_DATA_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "MMSH chunk payload exceeds max buffer size: {expected_len} > {MMSH_CHUNK_MAX_DATA_SIZE}"
            )));
        }
        if self.i_data < 0 || self.i_data as usize != expected_len || self.p_data.len() != expected_len
        {
            return Err(VlcError::InvalidArg(format!(
                "inconsistent MMSH chunk length: i_data={}, p_data.len()={}, expected={expected_len}",
                self.i_data,
                self.p_data.len()
            )));
        }
        Ok(())
    }
}

/// MMSH access module internal state (`access_sys_t` in `modules/access/mms/mmsh.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AccessSys {
    pub i_proto: i32,

    pub stream: Option<MmshTlsSession>,
    pub url: MmshUrl,

    pub b_proxy: bool,
    pub proxy: MmshUrl,

    pub i_request_context: i32,

    pub buffer: Vec<u8>,

    pub b_broadcast: bool,

    pub p_header: Vec<u8>,
    pub i_header: i32,

    pub p_packet: Vec<u8>,
    pub i_packet_sequence: u32,
    pub i_packet_used: u32,
    pub i_packet_length: u32,

    pub i_start: u64,
    pub i_position: u64,

    pub asfh: AsfHeader,
    pub guid: MmshGuid,
}

#[allow(non_camel_case_types)]
pub type access_sys_t = AccessSys;

impl Default for AccessSys {
    fn default() -> Self {
        Self {
            i_proto: MMS_PROTO_HTTP,
            stream: None,
            url: MmshUrl::default(),
            b_proxy: false,
            proxy: MmshUrl::default(),
            i_request_context: 0,
            buffer: vec![0u8; MMSH_BUFFER_CAPACITY],
            b_broadcast: false,
            p_header: Vec::new(),
            i_header: 0,
            p_packet: Vec::new(),
            i_packet_sequence: 0,
            i_packet_used: 0,
            i_packet_length: 0,
            i_start: 0,
            i_position: 0,
            asfh: AsfHeader::default(),
            guid: MmshGuid::default(),
        }
    }
}

impl AccessSys {
    /// Creates a new zero-initialized [`AccessSys`] configured for `MMS_PROTO_HTTP`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the typed protocol enum for `i_proto`.
    pub fn proto(&self) -> VlcResult<MmshProto> {
        MmshProto::try_from(self.i_proto)
    }

    /// Stores the accumulated ASF header bytes and synchronizes `i_header`.
    pub fn set_header(&mut self, header: Vec<u8>) {
        self.i_header = i32::try_from(header.len()).unwrap_or(i32::MAX);
        self.p_header = header;
    }

    /// Appends an ASF header chunk payload into `p_header` and updates `i_header`.
    pub fn append_header_bytes(&mut self, data: &[u8]) {
        self.p_header.extend_from_slice(data);
        self.i_header = i32::try_from(self.p_header.len()).unwrap_or(i32::MAX);
    }

    /// Loads a validated [`Chunk`] payload into the active packet buffer and
    /// advances `i_packet_sequence` (`chunk.i_sequence + 1`), mirroring `GetPacket`.
    pub fn load_chunk_into_packet(&mut self, chunk: &Chunk) -> VlcResult<()> {
        chunk.validate()?;
        let data_len = chunk.p_data.len();

        // Mirror C layout: header occupies buffer[..12], payload buffer[12..12+data_len].
        if self.buffer.len() < MMSH_BUFFER_CAPACITY {
            self.buffer.resize(MMSH_BUFFER_CAPACITY, 0);
        }
        let end = MMSH_CHUNK_HEADER_SIZE + data_len;
        self.buffer[MMSH_CHUNK_HEADER_SIZE..end].copy_from_slice(&chunk.p_data);

        self.p_packet = chunk.p_data.clone();
        self.i_packet_sequence = chunk.i_sequence.wrapping_add(1);
        self.i_packet_used = 0;
        self.i_packet_length = data_len as u32;
        Ok(())
    }

    /// Returns the number of unread bytes remaining in the active packet.
    pub fn packet_remaining(&self) -> usize {
        let len = usize::min(self.i_packet_length as usize, self.p_packet.len());
        len.saturating_sub(self.i_packet_used as usize)
    }

    /// Copies up to `dst.len()` unread bytes from `p_packet`, advancing
    /// `i_packet_used` and `i_position`, and returns the number of bytes read.
    pub fn read_packet_bytes(&mut self, dst: &mut [u8]) -> usize {
        let available = self.packet_remaining();
        let to_copy = available.min(dst.len());
        if to_copy == 0 {
            return 0;
        }
        let start = self.i_packet_used as usize;
        let end = start + to_copy;
        dst[..to_copy].copy_from_slice(&self.p_packet[start..end]);
        self.i_packet_used += to_copy as u32;
        self.i_position = self.i_position.saturating_add(to_copy as u64);
        to_copy
    }

    /// Resets active packet cursors while preserving URL, proxy, and header metadata.
    pub fn reset_packet_state(&mut self) {
        self.p_packet.clear();
        self.i_packet_used = 0;
        self.i_packet_length = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constants_and_defaults() {
        assert_eq!(BUFFER_SIZE, 65536);
        assert_eq!(MMSH_BUFFER_CAPACITY, 65537);
        assert_eq!(MMSH_CHUNK_HEADER_SIZE, 12);
        assert_eq!(MMSH_CHUNK_MAX_DATA_SIZE, 65524);
        assert_eq!(MMS_PROTO_HTTP, 3);
        assert_eq!(ASF_CODEC_TYPE_UNKNOWN, 0xffff);

        let sys = AccessSys::new();
        assert_eq!(sys.i_proto, MMS_PROTO_HTTP);
        assert_eq!(sys.proto().unwrap(), MmshProto::Http);
        assert_eq!(sys.buffer.len(), BUFFER_SIZE + 1);
        assert_eq!(sys.asfh.stream.len(), 128);
        assert_eq!(sys.asfh.stream[0].i_cat, ASF_CODEC_TYPE_UNKNOWN);
        assert_eq!(sys.asfh.stream[0].i_bitrate, -1);
    }

    #[test]
    fn test_chunk_parse_valid_header_and_short_reset() {
        // $H (0x4824), i_size = 12, seq = 7, unknown = 0, i_size2 = 12 (4 payload bytes)
        let mut raw = Vec::new();
        raw.extend_from_slice(&MMSH_CHUNK_TYPE_HEADER.to_le_bytes());
        raw.extend_from_slice(&12u16.to_le_bytes());
        raw.extend_from_slice(&7u32.to_le_bytes());
        raw.extend_from_slice(&0u16.to_le_bytes());
        raw.extend_from_slice(&12u16.to_le_bytes());
        raw.extend_from_slice(&[0xAA, 0xBB, 0xCC, 0xDD]);

        let (chunk, consumed) = Chunk::parse_from_slice(&raw).unwrap();
        assert_eq!(consumed, 16);
        assert_eq!(chunk.chunk_type().unwrap(), MmshChunkType::Header);
        assert!(chunk.chunk_type().unwrap().carries_asf_payload());
        assert_eq!(chunk.i_sequence, 7);
        assert_eq!(chunk.i_size2, 12);
        assert_eq!(chunk.i_data, 4);
        assert_eq!(chunk.payload(), &[0xAA, 0xBB, 0xCC, 0xDD]);
        assert!(chunk.validate().is_ok());

        // Short $C reset chunk: i_size = 4 (< 8), so i_size2 defaults to 8 and i_data = 0.
        let mut short_raw = Vec::new();
        short_raw.extend_from_slice(&MMSH_CHUNK_TYPE_RESET.to_le_bytes());
        short_raw.extend_from_slice(&4u16.to_le_bytes());
        short_raw.extend_from_slice(&42u32.to_le_bytes());

        let (reset_chunk, short_consumed) = Chunk::parse_from_slice(&short_raw).unwrap();
        assert_eq!(short_consumed, 8);
        assert_eq!(reset_chunk.chunk_type().unwrap(), MmshChunkType::Reset);
        assert!(!reset_chunk.chunk_type().unwrap().carries_asf_payload());
        assert_eq!(reset_chunk.i_sequence, 42);
        assert_eq!(reset_chunk.i_size2, 8);
        assert_eq!(reset_chunk.i_data, 0);
        assert!(reset_chunk.payload().is_empty());
    }

    #[test]
    fn test_chunk_parse_rejects_invalid_size2_and_truncation() {
        // Underflow guard: i_size2 = 7 < 8
        let mut bad_underflow = Vec::new();
        bad_underflow.extend_from_slice(&MMSH_CHUNK_TYPE_DATA.to_le_bytes());
        bad_underflow.extend_from_slice(&8u16.to_le_bytes());
        bad_underflow.extend_from_slice(&1u32.to_le_bytes());
        bad_underflow.extend_from_slice(&0u16.to_le_bytes());
        bad_underflow.extend_from_slice(&7u16.to_le_bytes());
        assert!(Chunk::parse_from_slice(&bad_underflow).is_err());

        // Overflow guard: i_size2 - 8 > BUFFER_SIZE - 12 (i.e. i_size2 = 65533 -> 65525 > 65524)
        let mut bad_overflow = Vec::new();
        bad_overflow.extend_from_slice(&MMSH_CHUNK_TYPE_DATA.to_le_bytes());
        bad_overflow.extend_from_slice(&65533u16.to_le_bytes());
        bad_overflow.extend_from_slice(&1u32.to_le_bytes());
        bad_overflow.extend_from_slice(&0u16.to_le_bytes());
        bad_overflow.extend_from_slice(&65533u16.to_le_bytes());
        assert!(Chunk::parse_from_slice(&bad_overflow).is_err());

        // Prefix truncation
        assert!(Chunk::parse_from_slice(&[0x24, 0x44, 0x08]).is_err());
    }

    #[test]
    fn test_access_sys_packet_consumption_and_header_state() {
        let mut sys = AccessSys::new();
        sys.append_header_bytes(&[1, 2, 3, 4]);
        assert_eq!(sys.i_header, 4);
        assert_eq!(sys.p_header, vec![1, 2, 3, 4]);

        let chunk = Chunk {
            i_type: MMSH_CHUNK_TYPE_DATA,
            i_size: 13,
            i_sequence: 10,
            i_unknown: 0,
            i_size2: 13,
            i_data: 5,
            p_data: vec![10, 20, 30, 40, 50],
        };

        sys.load_chunk_into_packet(&chunk).unwrap();
        assert_eq!(sys.i_packet_sequence, 11);
        assert_eq!(sys.i_packet_length, 5);
        assert_eq!(sys.packet_remaining(), 5);
        assert_eq!(&sys.buffer[12..17], &[10, 20, 30, 40, 50]);

        let mut out = [0u8; 3];
        assert_eq!(sys.read_packet_bytes(&mut out), 3);
        assert_eq!(out, [10, 20, 30]);
        assert_eq!(sys.packet_remaining(), 2);
        assert_eq!(sys.i_position, 3);

        let mut out2 = [0u8; 4];
        assert_eq!(sys.read_packet_bytes(&mut out2), 2);
        assert_eq!(&out2[..2], &[40, 50]);
        assert_eq!(sys.packet_remaining(), 0);
        assert_eq!(sys.i_position, 5);

        sys.reset_packet_state();
        assert_eq!(sys.i_packet_length, 0);
        assert_eq!(sys.i_packet_used, 0);
    }

    #[test]
    fn test_url_parse_and_guid_formatting() {
        let url = MmshUrl::parse("mmsh://user:pass@example.com:1755/live/stream?wm=1").unwrap();
        assert_eq!(url.protocol, "mmsh");
        assert_eq!(url.username, "user");
        assert_eq!(url.password, "pass");
        assert_eq!(url.host, "example.com");
        assert_eq!(url.port, 1755);
        assert_eq!(url.effective_port(), 1755);
        assert_eq!(url.path, "/live/stream");
        assert_eq!(url.option, "wm=1");

        let default_port = MmshUrl::parse("http://[::1]/test").unwrap();
        assert_eq!(default_port.host, "::1");
        assert_eq!(default_port.port, 0);
        assert_eq!(default_port.effective_port(), 80);

        let guid = MmshGuid::new(0x12345678, 0x9ABC, 0xDEF0, [1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(
            guid.to_string(),
            "12345678-9ABC-DEF0-0102-030405060708"
        );
    }
}
