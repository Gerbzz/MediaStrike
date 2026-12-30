//! Pure-Rust port of `videolan/vlc` `modules/access/mms/mmsh.c` (MMS over HTTP access module).
//!
//! Copyright (C) 2001, 2002 VLC authors and VideoLAN
//! Upstream authors: Laurent Aimar <fenrir@via.ecp.fr>
//!
//! License: GNU Lesser General Public License as published by the Free Software
//! Foundation; either version 2.1 of the License, or (at your option) any later
//! version (LGPL-2.1-or-later / GPL-2.0-or-later).

use crate::prelude::*;
use std::collections::VecDeque;
use std::fmt;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Default MMSH User-Agent header (`MMSH_USER_AGENT` in `modules/access/mms/mmsh.c`).
pub const MMSH_USER_AGENT: &str = "NSPlayer/7.10.0.3059";

/// Receive scratch buffer size (`BUFFER_SIZE` in `modules/access/mms/mmsh.h`).
pub const BUFFER_SIZE: usize = 65536;

/// Maximum number of ASF elementary streams (`asf_header_t::stream[128]`).
pub const MAX_ASF_STREAMS: usize = 128;

/// VLC ES category count used by `STREAM_SET_PRIVATE_ID_STATE` validation.
pub const ES_CATEGORY_COUNT: i32 = 5;

/// MMS protocol identifiers from `modules/access/mms/mms.h`.
pub const MMS_PROTO_AUTO: i32 = 0;
pub const MMS_PROTO_TCP: i32 = 1;
pub const MMS_PROTO_UDP: i32 = 2;
pub const MMS_PROTO_HTTP: i32 = 3;

/// ASF codec type constants from `modules/access/mms/asf.h`.
pub const ASF_CODEC_TYPE_VIDEO: i32 = 0x0001;
pub const ASF_CODEC_TYPE_AUDIO: i32 = 0x0002;
pub const ASF_CODEC_TYPE_UNKNOWN: i32 = 0xffff;

/// MMSH chunk framing types (`$H`, `$D`, `$E`, `$C`, `$M`, `$P`, `$T`).
pub const CHUNK_TYPE_HEADER: u16 = 0x4824;
pub const CHUNK_TYPE_DATA: u16 = 0x4424;
pub const CHUNK_TYPE_END: u16 = 0x4524;
pub const CHUNK_TYPE_RESET: u16 = 0x4324;
pub const CHUNK_TYPE_METADATA: u16 = 0x4D24;
pub const CHUNK_TYPE_PACKET_PAIR: u16 = 0x5024;
pub const CHUNK_TYPE_TEST: u16 = 0x5424;

static GUID_COUNTER: AtomicU64 = AtomicU64::new(1);

/// 128-bit Microsoft/ASF GUID (`vlc_guid_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcGuid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl VlcGuid {
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }

    /// Parses a GUID stored in little-endian ASF wire order (16 bytes).
    pub fn from_le_bytes(b: &[u8]) -> Option<Self> {
        if b.len() < 16 {
            return None;
        }
        let data1 = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        let data2 = u16::from_le_bytes([b[4], b[5]]);
        let data3 = u16::from_le_bytes([b[6], b[7]]);
        let mut data4 = [0u8; 8];
        data4.copy_from_slice(&b[8..16]);
        Some(Self {
            data1,
            data2,
            data3,
            data4,
        })
    }

    /// Generates a client GUID matching `GenerateGuid()` in `modules/access/mms/asf.c`.
    pub fn generate_client_guid() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9e37_79b9_7f4a_7c15);
        let seq = GUID_COUNTER.fetch_add(1, Ordering::Relaxed);
        let mut state = nanos ^ seq.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (std::process::id() as u64);
        let next_u64 = |s: &mut u64| -> u64 {
            *s = s.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = *s;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^ (z >> 31)
        };
        let r1 = next_u64(&mut state);
        let r2 = next_u64(&mut state);
        Self {
            data1: 0xbaba_c001,
            data2: (r1 & 0xffff) as u16,
            data3: ((r1 >> 16) & 0xffff) as u16,
            data4: r2.to_le_bytes(),
        }
    }

    /// Uppercase brace-free GUID formatting matching VLC's `GUID_FMT` / `GUID_PRINT`.
    pub fn format_upper(&self) -> String {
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

impl fmt::Display for VlcGuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_upper())
    }
}

const ASF_OBJECT_HEADER_GUID: VlcGuid =
    VlcGuid::new(0x75B22630, 0x668E, 0x11CF, [0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE, 0x6C]);
const ASF_OBJECT_FILE_PROPERTIES_GUID: VlcGuid =
    VlcGuid::new(0x8cabdca1, 0xa947, 0x11cf, [0x8e, 0xe4, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);
const ASF_OBJECT_STREAM_PROPERTIES_GUID: VlcGuid =
    VlcGuid::new(0xB7DC0791, 0xA9B7, 0x11CF, [0x8E, 0xE6, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);
const ASF_OBJECT_HEADER_EXTENSION_GUID: VlcGuid =
    VlcGuid::new(0x5FBF03B5, 0xA92E, 0x11CF, [0x8E, 0xE3, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);
const ASF_OBJECT_EXTENDED_STREAM_PROPERTIES_GUID: VlcGuid =
    VlcGuid::new(0x14E6A5CB, 0xC672, 0x4332, [0x83, 0x99, 0xA9, 0x69, 0x52, 0x06, 0x5B, 0x5A]);
const ASF_OBJECT_STREAM_BITRATE_PROPERTIES: VlcGuid =
    VlcGuid::new(0x7BF875CE, 0x468D, 0x11D1, [0x8D, 0x82, 0x00, 0x60, 0x97, 0xC9, 0xA2, 0xB2]);
const ASF_OBJECT_STREAM_TYPE_AUDIO: VlcGuid =
    VlcGuid::new(0xF8699E40, 0x5B4D, 0x11CF, [0xA8, 0xFD, 0x00, 0x80, 0x5F, 0x5C, 0x44, 0x2B]);
const ASF_OBJECT_STREAM_TYPE_VIDEO: VlcGuid =
    VlcGuid::new(0xbc19efc0, 0x5B4D, 0x11CF, [0xA8, 0xFD, 0x00, 0x80, 0x5F, 0x5C, 0x44, 0x2B]);

/// Parsed URL representation mirroring `vlc_url_t`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcUrl {
    pub protocol: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub host: Option<String>,
    pub port: u16,
    pub path: Option<String>,
    pub option: Option<String>,
}

impl VlcUrl {
    /// Parses a URL string into protocol, authority, port, path, and query option.
    pub fn parse(raw: &str) -> Self {
        let mut out = Self::default();
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return out;
        }

        let rest = if let Some(idx) = trimmed.find("://") {
            out.protocol = Some(trimmed[..idx].to_string());
            &trimmed[idx + 3..]
        } else {
            trimmed
        };

        let (before_frag, _) = rest.split_once('#').unwrap_or((rest, ""));
        let (before_query, query) = match before_frag.split_once('?') {
            Some((a, q)) => (a, Some(q.to_string())),
            None => (before_frag, None),
        };
        out.option = query;

        let (authority, path_part) = match before_query.find('/') {
            Some(idx) => (&before_query[..idx], Some(before_query[idx..].to_string())),
            None => (before_query, None),
        };
        out.path = path_part;

        let host_port = if let Some((userinfo, hp)) = authority.rsplit_once('@') {
            if let Some((user, pass)) = userinfo.split_once(':') {
                out.username = Some(user.to_string());
                out.password = Some(pass.to_string());
            } else if !userinfo.is_empty() {
                out.username = Some(userinfo.to_string());
            }
            hp
        } else {
            authority
        };

        if host_port.starts_with('[') {
            if let Some(end_bracket) = host_port.find(']') {
                let host = &host_port[1..end_bracket];
                if !host.is_empty() {
                    out.host = Some(host.to_string());
                }
                let after = &host_port[end_bracket + 1..];
                if let Some(port_str) = after.strip_prefix(':') {
                    out.port = port_str.parse::<u16>().unwrap_or(0);
                }
            }
        } else if let Some((host, port_str)) = host_port.rsplit_once(':') {
            if !host.is_empty() {
                out.host = Some(host.to_string());
            }
            out.port = port_str.parse::<u16>().unwrap_or(0);
        } else if !host_port.is_empty() {
            out.host = Some(host_port.to_string());
        }

        out
    }
}

/// Resolves a `Location` redirect target against `base` (mirroring `vlc_uri_resolve`).
pub fn resolve_uri(base: &str, location: &str) -> String {
    let loc = location.trim();
    if loc.contains("://") {
        return loc.to_string();
    }
    let parsed = VlcUrl::parse(base);
    let scheme = parsed.protocol.as_deref().unwrap_or("http");
    if let Some(stripped) = loc.strip_prefix("//") {
        return format!("{scheme}://{stripped}");
    }
    let host = parsed.host.as_deref().unwrap_or("");
    let authority = if parsed.port > 0 {
        format!("{host}:{}", parsed.port)
    } else {
        host.to_string()
    };
    if loc.starts_with('/') {
        return format!("{scheme}://{authority}{loc}");
    }
    let base_path = parsed.path.as_deref().unwrap_or("/");
    let dir = match base_path.rfind('/') {
        Some(pos) => &base_path[..=pos],
        None => "/",
    };
    format!("{scheme}://{authority}{dir}{loc}")
}

/// Encodes arbitrary bytes as standard RFC 4648 Base64 (matching `vlc_b64_encode`).
pub fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// ASF elementary stream descriptor (`asf_stream_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AsfStream {
    pub cat: i32,
    pub bitrate: i32,
    pub selected: bool,
}

impl Default for AsfStream {
    fn default() -> Self {
        Self {
            cat: ASF_CODEC_TYPE_UNKNOWN,
            bitrate: -1,
            selected: false,
        }
    }
}

/// Parsed ASF header properties (`asf_header_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AsfHeader {
    pub file_size: i64,
    pub data_packets_count: i64,
    pub min_data_packet_size: i32,
    pub stream: [AsfStream; MAX_ASF_STREAMS],
}

impl Default for AsfHeader {
    fn default() -> Self {
        Self {
            file_size: 0,
            data_packets_count: 0,
            min_data_packet_size: 0,
            stream: [AsfStream::default(); MAX_ASF_STREAMS],
        }
    }
}

struct ByteCursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> ByteCursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn remain(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    fn is_empty(&self) -> bool {
        self.remain() == 0
    }

    fn skip(&mut self, n: usize) -> bool {
        if self.remain() < n {
            self.pos = self.data.len();
            return false;
        }
        self.pos += n;
        true
    }

    fn get_u8(&mut self) -> Option<u8> {
        let v = *self.data.get(self.pos)?;
        self.pos += 1;
        Some(v)
    }

    fn get_u16_le(&mut self) -> Option<u16> {
        if self.remain() < 2 {
            return None;
        }
        let v = u16::from_le_bytes([self.data[self.pos], self.data[self.pos + 1]]);
        self.pos += 2;
        Some(v)
    }

    fn get_u32_le(&mut self) -> Option<u32> {
        if self.remain() < 4 {
            return None;
        }
        let v = u32::from_le_bytes([
            self.data[self.pos],
            self.data[self.pos + 1],
            self.data[self.pos + 2],
            self.data[self.pos + 3],
        ]);
        self.pos += 4;
        Some(v)
    }

    fn get_u64_le(&mut self) -> Option<u64> {
        if self.remain() < 8 {
            return None;
        }
        let mut buf = [0u8; 8];
        buf.copy_from_slice(&self.data[self.pos..self.pos + 8]);
        self.pos += 8;
        Some(u64::from_le_bytes(buf))
    }

    fn get_guid(&mut self) -> Option<VlcGuid> {
        if self.remain() < 16 {
            return None;
        }
        let g = VlcGuid::from_le_bytes(&self.data[self.pos..self.pos + 16])?;
        self.pos += 16;
        Some(g)
    }
}

impl AsfHeader {
    /// Parses a binary ASF header object (`asf_HeaderParse` in `modules/access/mms/asf.c`).
    pub fn parse(&mut self, header_bytes: &[u8]) {
        *self = Self::default();
        let mut cur = ByteCursor::new(header_bytes);
        if cur.remain() < 30 {
            return;
        }
        let Some(_root_guid) = cur.get_guid() else {
            return;
        };
        let _ = ASF_OBJECT_HEADER_GUID;
        if !cur.skip(30 - 16) {
            return;
        }

        loop {
            if cur.remain() < 24 {
                return;
            }
            let Some(guid) = cur.get_guid() else {
                return;
            };
            let Some(mut size) = cur.get_u64_le() else {
                return;
            };
            if size < 24 || (cur.remain() as u64) < (size - 24) {
                return;
            }

            if guid == ASF_OBJECT_FILE_PROPERTIES_GUID {
                const OBJECT_SIZE: u64 = 24 + 16 + 8 + 8 + 8 + 8 + 8 + 8 + 4 + 4;
                if size < OBJECT_SIZE {
                    return;
                }
                cur.skip(16);
                self.file_size = cur.get_u64_le().unwrap_or(0) as i64;
                cur.skip(8);
                self.data_packets_count = cur.get_u64_le().unwrap_or(0) as i64;
                cur.skip(8 + 8 + 8 + 4);
                self.min_data_packet_size = cur.get_u32_le().unwrap_or(0) as i32;
                cur.skip((size - OBJECT_SIZE) as usize);
            } else if guid == ASF_OBJECT_HEADER_EXTENSION_GUID {
                if size < 46 {
                    return;
                }
                cur.skip(46 - 24);
            } else if guid == ASF_OBJECT_EXTENDED_STREAM_PROPERTIES_GUID {
                if size < 88 {
                    return;
                }
                cur.skip(84 - 24);
                let count1 = cur.get_u16_le().unwrap_or(0);
                let count2 = cur.get_u16_le().unwrap_or(0);
                let mut subsize: u64 = 88;
                for _ in 0..count1 {
                    if size - subsize < 4 {
                        return;
                    }
                    let _ = cur.get_u16_le();
                    let len = cur.get_u16_le().unwrap_or(0) as u64;
                    if size - subsize < 4 + len {
                        return;
                    }
                    cur.skip(len as usize);
                    subsize += 4 + len;
                }
                for _ in 0..count2 {
                    if size - subsize < 16 + 2 + 4 {
                        return;
                    }
                    cur.skip(16 + 2);
                    let len = cur.get_u32_le().unwrap_or(0) as u64;
                    if size - subsize < len + 16 + 2 + 4 {
                        return;
                    }
                    cur.skip(len as usize);
                    subsize += 16 + 2 + 4 + len;
                }
                if size - subsize <= 24 {
                    cur.skip((size - subsize) as usize);
                }
            } else if guid == ASF_OBJECT_STREAM_PROPERTIES_GUID {
                const OBJECT_SIZE: u64 = 24 + 32 + 16 + 1;
                if size < OBJECT_SIZE {
                    return;
                }
                let Some(stream_type) = cur.get_guid() else {
                    return;
                };
                cur.skip(32);
                let stream_id = (cur.get_u8().unwrap_or(0) & 0x7f) as usize;
                cur.skip((size - OBJECT_SIZE) as usize);
                if stream_type == ASF_OBJECT_STREAM_TYPE_VIDEO {
                    self.stream[stream_id].cat = ASF_CODEC_TYPE_VIDEO;
                } else if stream_type == ASF_OBJECT_STREAM_TYPE_AUDIO {
                    self.stream[stream_id].cat = ASF_CODEC_TYPE_AUDIO;
                } else {
                    self.stream[stream_id].cat = ASF_CODEC_TYPE_UNKNOWN;
                }
            } else if guid == ASF_OBJECT_STREAM_BITRATE_PROPERTIES {
                if size < 24 + 2 + 6 {
                    return;
                }
                let mut count = cur.get_u16_le().unwrap_or(0) as i32;
                size -= 2;
                while count > 0 && size >= 24 + 6 {
                    let stream_id = (cur.get_u16_le().unwrap_or(0) & 0x7f) as usize;
                    self.stream[stream_id].bitrate = cur.get_u32_le().unwrap_or(0) as i32;
                    count -= 1;
                    size -= 6;
                }
                cur.skip((size - 24) as usize);
            } else {
                cur.skip((size - 24) as usize);
            }

            if cur.is_empty() {
                return;
            }
        }
    }

    /// Selects ASF streams according to bitrate and media-type preferences (`asf_StreamSelect`).
    pub fn stream_select(&mut self, bitrate_max: i32, all: bool, audio: bool, video: bool) {
        if all {
            for s in &mut self.stream[1..MAX_ASF_STREAMS] {
                if s.cat != ASF_CODEC_TYPE_UNKNOWN {
                    s.selected = true;
                }
            }
            return;
        }
        for s in &mut self.stream {
            s.selected = false;
        }

        let mut selected_audio: usize = 0;
        let mut selected_video: usize = 0;
        let mut bitrate_total: i32 = 0;

        for i in 1..MAX_ASF_STREAMS {
            let cat = self.stream[i].cat;
            let bitrate = self.stream[i].bitrate;
            if cat == ASF_CODEC_TYPE_UNKNOWN {
                continue;
            }

            let target_slot = if cat == ASF_CODEC_TYPE_AUDIO && audio {
                Some(&mut selected_audio)
            } else if cat == ASF_CODEC_TYPE_VIDEO && video {
                Some(&mut selected_video)
            } else {
                None
            };

            if let Some(prev_idx) = target_slot {
                let take = if *prev_idx == 0 {
                    true
                } else {
                    let prev_br = self.stream[*prev_idx].bitrate;
                    let higher_fits = bitrate > prev_br
                        && (bitrate_total.saturating_add(bitrate).saturating_sub(prev_br)
                            < bitrate_max
                            || bitrate_max == 0);
                    let lower_under_cap =
                        bitrate < prev_br && bitrate_max != 0 && bitrate_total > bitrate_max;
                    higher_fits || lower_under_cap
                };
                if take {
                    if *prev_idx > 0 {
                        self.stream[*prev_idx].selected = false;
                        if self.stream[*prev_idx].bitrate > 0 {
                            bitrate_total -= self.stream[*prev_idx].bitrate;
                        }
                    }
                    self.stream[i].selected = true;
                    if bitrate > 0 {
                        bitrate_total += bitrate;
                    }
                    *prev_idx = i;
                }
            }
        }
    }
}

/// Decoded MMSH chunk (`chunk_t` in `modules/access/mms/mmsh.h`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Chunk {
    pub chunk_type: u16,
    pub size: u16,
    pub sequence: u32,
    pub unknown: u16,
    pub size2: u16,
    pub data_len: usize,
}

/// Configuration options inherited from VLC variables in `mmsh.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MmshConfig {
    pub network_caching_ms: i64,
    pub mms_maxbitrate: i32,
    pub mms_all: bool,
    pub audio: bool,
    pub video: bool,
    pub proxy_url: Option<String>,
}

impl Default for MmshConfig {
    fn default() -> Self {
        Self {
            network_caching_ms: 1000,
            mms_maxbitrate: 0,
            mms_all: false,
            audio: true,
            video: true,
            proxy_url: None,
        }
    }
}

/// Synchronous byte/line stream abstraction mirroring `vlc_tls_t`.
pub trait MmshTransport {
    fn read_exact_bytes(&mut self, buf: &mut [u8]) -> VlcResult<()>;
    fn read_line(&mut self) -> VlcResult<String>;
    fn write_all_bytes(&mut self, buf: &[u8]) -> VlcResult<()>;
}

/// Factory opening a connection to `(host, port)` (`vlc_tls_SocketOpenTCP`).
pub trait MmshTransportFactory {
    fn connect(&self, host: &str, port: u16) -> VlcResult<Box<dyn MmshTransport>>;
}

/// Default `std::net::TcpStream` transport for live MMSH connections.
pub struct TcpMmshTransport {
    reader: BufReader<TcpStream>,
}

impl TcpMmshTransport {
    pub fn connect(host: &str, port: u16) -> VlcResult<Self> {
        let stream = TcpStream::connect((host, port))
            .map_err(|e| VlcError::Io(format!("TCP connect {host}:{port}: {e}")))?;
        Ok(Self {
            reader: BufReader::new(stream),
        })
    }
}

impl MmshTransport for TcpMmshTransport {
    fn read_exact_bytes(&mut self, buf: &mut [u8]) -> VlcResult<()> {
        self.reader
            .read_exact(buf)
            .map_err(|e| VlcError::Io(format!("TCP read_exact: {e}")))
    }

    fn read_line(&mut self) -> VlcResult<String> {
        let mut line = String::new();
        let n = self
            .reader
            .read_line(&mut line)
            .map_err(|e| VlcError::Io(format!("TCP read_line: {e}")))?;
        if n == 0 {
            return Err(VlcError::Eof);
        }
        while line.ends_with('\n') || line.ends_with('\r') {
            line.pop();
        }
        Ok(line)
    }

    fn write_all_bytes(&mut self, buf: &[u8]) -> VlcResult<()> {
        self.reader
            .get_mut()
            .write_all(buf)
            .map_err(|e| VlcError::Io(format!("TCP write: {e}")))
    }
}

/// Default production transport factory backed by `std::net::TcpStream`.
#[derive(Debug, Default, Copy, Clone)]
pub struct TcpTransportFactory;

impl MmshTransportFactory for TcpTransportFactory {
    fn connect(&self, host: &str, port: u16) -> VlcResult<Box<dyn MmshTransport>> {
        Ok(Box::new(TcpMmshTransport::connect(host, port)?))
    }
}

/// In-memory transport for deterministic testing without sockets.
#[derive(Debug, Default)]
pub struct MemoryTransport {
    incoming: VecDeque<u8>,
    pub sent: Vec<u8>,
}

impl MemoryTransport {
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        Self {
            incoming: VecDeque::from(bytes),
            sent: Vec::new(),
        }
    }
}

impl MmshTransport for MemoryTransport {
    fn read_exact_bytes(&mut self, buf: &mut [u8]) -> VlcResult<()> {
        if self.incoming.len() < buf.len() {
            return Err(VlcError::Eof);
        }
        for slot in buf.iter_mut() {
            *slot = self.incoming.pop_front().ok_or(VlcError::Eof)?;
        }
        Ok(())
    }

    fn read_line(&mut self) -> VlcResult<String> {
        let mut raw = Vec::new();
        loop {
            let Some(b) = self.incoming.pop_front() else {
                if raw.is_empty() {
                    return Err(VlcError::Eof);
                }
                break;
            };
            if b == b'\n' {
                break;
            }
            if b != b'\r' {
                raw.push(b);
            }
        }
        Ok(String::from_utf8_lossy(&raw).into_owned())
    }

    fn write_all_bytes(&mut self, buf: &[u8]) -> VlcResult<()> {
        self.sent.extend_from_slice(buf);
        Ok(())
    }
}

/// Stream control requests matching `Control()` in `modules/access/mms/mmsh.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamControl {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetSize,
    GetPtsDelay,
    GetPrivateIdState(i32),
    SetPrivateIdState { id: i32, selected: bool },
    SetPauseState(bool),
}

/// Result returned by `MmshAccess::control`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ControlResult {
    Bool(bool),
    Size(u64),
    PtsDelay(VlcTick),
    Ack,
}

/// Outcome of `MmshAccess::open` (`VLC_SUCCESS` vs `VLC_ACCESS_REDIRECT`).
pub enum MmshOpenOutcome {
    Opened(MmshAccess),
    Redirect(String),
}

/// Outcome of a single `Block()` poll.
#[derive(Debug, Clone, PartialEq)]
pub enum BlockOutcome {
    Frame(VlcFrame),
    Again,
    Eof,
}

/// Stateful MMS-over-HTTP access instance (`access_sys_t` + `stream_t` state).
pub struct MmshAccess {
    pub proto: i32,
    pub url_raw: String,
    pub url: VlcUrl,
    pub b_proxy: bool,
    pub proxy: VlcUrl,
    pub request_context: i32,
    pub buffer: Vec<u8>,
    pub b_broadcast: bool,
    pub header: Vec<u8>,
    pub packet_sequence: u32,
    pub packet_used: usize,
    pub packet_length: usize,
    pub start_pos: u64,
    pub position: u64,
    pub asfh: AsfHeader,
    pub guid: VlcGuid,
    pub config: MmshConfig,
    stream: Option<Box<dyn MmshTransport>>,
    factory: Box<dyn MmshTransportFactory>,
}

impl MmshAccess {
    /// Opens an MMSH stream (`MMSHOpen` in `modules/access/mms/mmsh.c`).
    pub fn open(
        url_str: &str,
        config: MmshConfig,
        factory: Box<dyn MmshTransportFactory>,
    ) -> VlcResult<MmshOpenOutcome> {
        let mut b_proxy = false;
        let mut proxy = VlcUrl::default();
        if let Some(proxy_str) = config.proxy_url.as_deref() {
            b_proxy = true;
            proxy = VlcUrl::parse(proxy_str);
            if proxy.host.as_deref().is_none_or(|h| h.is_empty()) {
                return Err(VlcError::Generic("invalid proxy host".into()));
            }
            if proxy.port == 0 {
                proxy.port = 80;
            }
        }

        let mut url = VlcUrl::parse(url_str);
        if url.host.as_deref().is_none_or(|h| h.is_empty()) {
            return Err(VlcError::Generic("invalid host".into()));
        }
        if url.port == 0 {
            url.port = 80;
        }

        let mut access = Self {
            proto: MMS_PROTO_HTTP,
            url_raw: url_str.to_string(),
            url,
            b_proxy,
            proxy,
            request_context: 1,
            buffer: vec![0u8; BUFFER_SIZE + 1],
            b_broadcast: true,
            header: Vec::new(),
            packet_sequence: 0,
            packet_used: 0,
            packet_length: 0,
            start_pos: 0,
            position: 0,
            asfh: AsfHeader::default(),
            guid: VlcGuid::default(),
            config,
            stream: None,
            factory,
        };

        if let Some(location) = access.describe()? {
            return Ok(MmshOpenOutcome::Redirect(location));
        }

        access.start(0)?;
        Ok(MmshOpenOutcome::Opened(access))
    }

    /// Stops and cleans up the active MMSH stream (`MMSHClose`).
    pub fn close(mut self) {
        self.stop();
        self.header.clear();
    }

    /// Handles VLC stream control queries (`Control` in `modules/access/mms/mmsh.c`).
    pub fn control(&mut self, query: StreamControl) -> VlcResult<ControlResult> {
        match query {
            StreamControl::CanSeek => Ok(ControlResult::Bool(!self.b_broadcast)),
            StreamControl::CanFastSeek => Ok(ControlResult::Bool(false)),
            StreamControl::CanPause | StreamControl::CanControlPace => Ok(ControlResult::Bool(true)),
            StreamControl::GetSize => {
                if self.b_broadcast {
                    return Err(VlcError::Generic("size unavailable for broadcast stream".into()));
                }
                Ok(ControlResult::Size(self.asfh.file_size.max(0) as u64))
            }
            StreamControl::GetPtsDelay => Ok(ControlResult::PtsDelay(vlc_tick_from_ms(
                self.config.network_caching_ms,
            ))),
            StreamControl::GetPrivateIdState(id) => {
                if !(0..=127).contains(&id) {
                    return Err(VlcError::Generic("invalid private stream id".into()));
                }
                Ok(ControlResult::Bool(self.asfh.stream[id as usize].selected))
            }
            StreamControl::SetPrivateIdState { id, selected } => {
                if id > 127 {
                    return Err(VlcError::Generic("stream id > 127".into()));
                }
                let cat = if id < 0 {
                    if selected {
                        return Err(VlcError::InvalidArg(
                            "negative stream id requires selected=false".into(),
                        ));
                    }
                    let c = -id;
                    if c > ES_CATEGORY_COUNT {
                        return Err(VlcError::Generic("category out of range".into()));
                    }
                    c
                } else {
                    if !selected {
                        return Err(VlcError::InvalidArg(
                            "non-negative stream id requires selected=true".into(),
                        ));
                    }
                    self.asfh.stream[id as usize].cat
                };

                for s in &mut self.asfh.stream {
                    if s.cat == cat {
                        s.selected = false;
                    }
                }
                if id > 0 {
                    self.asfh.stream[id as usize].selected = true;
                }

                self.stop();
                self.seek(self.position)?;
                Ok(ControlResult::Ack)
            }
            StreamControl::SetPauseState(paused) => {
                if paused {
                    self.stop();
                } else {
                    self.seek(self.position)?;
                }
                Ok(ControlResult::Ack)
            }
        }
    }

    /// Seeks to byte offset `pos` (`Seek` in `modules/access/mms/mmsh.c`).
    pub fn seek(&mut self, pos: u64) -> VlcResult<()> {
        let pkt_min = self.asfh.min_data_packet_size;
        if pkt_min <= 0 {
            return Err(VlcError::Generic("invalid min_data_packet_size".into()));
        }
        let pkt_min_u64 = pkt_min as u64;
        let rel = pos.saturating_sub(self.header.len() as u64);
        let packet_idx = rel / pkt_min_u64;
        let offset = (rel % pkt_min_u64) as usize;

        self.stop();
        self.start(packet_idx * pkt_min_u64)?;

        loop {
            let mut ck = Chunk::default();
            if self.get_packet(&mut ck).is_err() {
                break;
            }
            if ck.chunk_type != CHUNK_TYPE_HEADER {
                break;
            }
        }

        self.position = pos;
        self.packet_used += offset;
        Ok(())
    }

    /// Reads the next header or data block (`Block` in `modules/access/mms/mmsh.c`).
    pub fn block(&mut self) -> BlockOutcome {
        let packet_min = self.asfh.min_data_packet_size.max(0) as usize;
        let header_end = self.start_pos.saturating_add(self.header.len() as u64);

        if self.position < header_end {
            let offset = (self.position - self.start_pos) as usize;
            let copy = self.header.len() - offset;
            let data = self.header[offset..offset + copy].to_vec();
            self.position += copy as u64;
            return BlockOutcome::Frame(VlcFrame::new(data));
        }

        let target_len = self.packet_length.max(packet_min);
        if self.packet_length > 0 && self.packet_used < target_len {
            let copy = self.packet_length.saturating_sub(self.packet_used);
            let filled = self.packet_used.max(self.packet_length);
            let padding = packet_min.saturating_sub(filled);

            let mut data = Vec::with_capacity(copy + padding);
            if copy > 0 {
                let start = 12 + self.packet_used;
                data.extend_from_slice(&self.buffer[start..start + copy]);
            }
            if padding > 0 {
                data.resize(copy + padding, 0);
            }

            self.packet_used += copy + padding;
            self.position += (copy + padding) as u64;
            return BlockOutcome::Frame(VlcFrame::new(data));
        }

        let mut ck = Chunk::default();
        if self.get_packet(&mut ck).is_err() {
            let mut ret_err = true;
            if self.b_broadcast {
                if ck.chunk_type == CHUNK_TYPE_END && ck.sequence != 0 {
                    ret_err = self.restart().is_err();
                } else if ck.chunk_type == CHUNK_TYPE_RESET {
                    ret_err = self.reset().is_err();
                }
            }
            if ret_err {
                return BlockOutcome::Eof;
            }
        }

        if ck.chunk_type != CHUNK_TYPE_DATA {
            self.packet_used = 0;
            self.packet_length = 0;
        }

        BlockOutcome::Again
    }

    fn restart(&mut self) -> VlcResult<()> {
        self.start_pos = self.position;
        self.stop();
        let _location = self.describe()?;
        self.start(0)?;
        Ok(())
    }

    fn reset(&mut self) -> VlcResult<()> {
        let old_asfh = self.asfh.clone();
        self.start_pos = self.position;
        self.packet_sequence = 0;
        self.packet_used = 0;
        self.packet_length = 0;

        self.get_header(-1);
        if self.header.is_empty() {
            return Err(VlcError::Generic("empty header on reset".into()));
        }

        self.asfh.parse(&self.header);
        self.asfh.stream_select(
            self.config.mms_maxbitrate,
            self.config.mms_all,
            self.config.audio,
            self.config.video,
        );

        let compatible = (1..MAX_ASF_STREAMS).all(|i| {
            old_asfh.stream[i].cat == self.asfh.stream[i].cat
                && old_asfh.stream[i].selected == self.asfh.stream[i].selected
        });
        if !compatible {
            return self.restart();
        }

        self.packet_used = 0;
        self.packet_length = 0;
        Ok(())
    }

    /// Formats the common HTTP request line and headers (`WriteRequestLine`).
    pub fn write_request_line(&self) -> String {
        let mut req = String::new();
        let host = self.url.host.as_deref().unwrap_or("");
        req.push_str("GET ");
        if self.b_proxy {
            req.push_str(&format!("http://{host}:{}", self.url.port));
        }
        match self.url.path.as_deref() {
            None | Some("") => req.push('/'),
            Some(path) => req.push_str(path),
        }
        if let Some(opt) = self.url.option.as_deref() {
            req.push('?');
            req.push_str(opt);
        }
        req.push_str(" HTTP/1.0\r\n");
        req.push_str(&format!("Host: {host}:{}\r\n", self.url.port));

        if self.b_proxy {
            if let Some(user) = self.proxy.username.as_deref() {
                let pw = self.proxy.password.as_deref().unwrap_or("");
                let creds = format!("{user}:{pw}");
                let b64 = base64_encode(creds.as_bytes());
                req.push_str(&format!("Proxy-Authorization: Basic {b64}\r\n"));
            }
        }

        req.push_str("Accept: */*\r\n");
        req.push_str(&format!("User-Agent: {MMSH_USER_AGENT}\r\n"));
        req
    }

    fn open_connection(&mut self, mut req: String) -> VlcResult<()> {
        req.push_str("Connection: Close\r\n\r\n");
        let srv = if self.b_proxy { &self.proxy } else { &self.url };
        let host = srv
            .host
            .as_deref()
            .ok_or_else(|| VlcError::Generic("missing server host".into()))?;
        let mut sock = self.factory.connect(host, srv.port)?;
        sock.write_all_bytes(req.as_bytes())?;
        self.stream = Some(sock);
        Ok(())
    }

    fn read_http_line(&mut self) -> VlcResult<String> {
        let sock = self
            .stream
            .as_mut()
            .ok_or_else(|| VlcError::Generic("no active socket".into()))?;
        sock.read_line()
    }

    fn read_exact_from_stream(&mut self, start: usize, len: usize) -> VlcResult<()> {
        let sock = self
            .stream
            .as_mut()
            .ok_or_else(|| VlcError::Generic("no active socket".into()))?;
        sock.read_exact_bytes(&mut self.buffer[start..start + len])
    }

    /// Sends the initial DESCRIBE HTTP request and parses response + ASF header (`Describe`).
    pub fn describe(&mut self) -> VlcResult<Option<String>> {
        self.b_broadcast = true;
        self.request_context = 1;
        self.packet_sequence = 0;
        self.packet_used = 0;
        self.packet_length = 0;
        self.guid = VlcGuid::generate_client_guid();

        let mut req = self.write_request_line();
        req.push_str(&format!(
            "Pragma: no-cache,rate=1.000000,stream-time=0,stream-offset=0:0,request-context={},max-duration=0\r\n",
            self.request_context
        ));
        self.request_context += 1;
        req.push_str(&format!(
            "Pragma: xClientGUID={{{}}}\r\n",
            self.guid.format_upper()
        ));

        self.open_connection(req)?;

        let result = (|| -> VlcResult<Option<String>> {
            let status_line = self.read_http_line()?;
            if !status_line.starts_with("HTTP/1.") {
                return Err(VlcError::Generic(format!(
                    "invalid HTTP reply '{status_line}'"
                )));
            }
            let code = parse_http_status_code(&status_line);
            if code >= 400 {
                return Err(VlcError::Generic(format!("HTTP error: {status_line}")));
            }

            let mut location: Option<String> = None;
            let mut content_length: i32 = -1;
            let mut keepalive = false;

            loop {
                let line = self.read_http_line()?;
                if line.is_empty() {
                    break;
                }
                let Some((name, val_raw)) = line.split_once(':') else {
                    return Err(VlcError::Generic(format!("malformed header line: {line}")));
                };
                let val = val_raw.trim_start_matches(' ');

                if name.eq_ignore_ascii_case("Pragma") {
                    if val.contains("features") {
                        if val.contains("broadcast") {
                            self.b_broadcast = true;
                        } else if val.contains("seekable") {
                            self.b_broadcast = false;
                        } else {
                            self.b_broadcast = false;
                        }
                    }
                } else if name.eq_ignore_ascii_case("Location") {
                    let host = self.url.host.as_deref().unwrap_or("");
                    let path = self.url.path.as_deref().unwrap_or("");
                    let host_fmt = if host.contains(':') && !host.starts_with('[') {
                        format!("[{host}]")
                    } else {
                        host.to_string()
                    };
                    let base = format!("http://{}:{}{}", host_fmt, self.url.port, path);
                    location = Some(resolve_uri(&base, val));
                } else if name.eq_ignore_ascii_case("Content-Length") {
                    content_length = parse_c_atoi(val);
                } else if name.eq_ignore_ascii_case("Connection")
                    && contains_ascii_ignore_case(val, "Keep-Alive")
                {
                    keepalive = true;
                }
            }

            if matches!(code, 301 | 302 | 303 | 307) {
                if let Some(loc) = location {
                    self.stop();
                    return Ok(Some(loc));
                }
            }

            self.get_header(if keepalive { content_length } else { -1 });
            if self.header.is_empty() {
                return Err(VlcError::Generic("header size == 0".into()));
            }
            self.stop();

            self.asfh.parse(&self.header);
            if self.asfh.min_data_packet_size <= 0 {
                return Err(VlcError::Generic("invalid min_data_packet_size".into()));
            }
            self.asfh.stream_select(
                self.config.mms_maxbitrate,
                self.config.mms_all,
                self.config.audio,
                self.config.video,
            );
            Ok(None)
        })();

        if result.is_err() {
            self.stop();
        }
        result
    }

    /// Reads consecutive `$H` header chunks up to `content_length` (`GetHeader`).
    fn get_header(&mut self, content_length: i32) {
        let mut read_content: i32 = 0;
        self.header.clear();

        loop {
            if content_length >= 0 && read_content >= content_length {
                break;
            }
            let mut ck = Chunk::default();
            if self.get_packet(&mut ck).is_err() || ck.chunk_type != CHUNK_TYPE_HEADER {
                break;
            }
            read_content = read_content.saturating_add(4 + ck.size as i32);
            if ck.data_len > 0 {
                self.header
                    .extend_from_slice(&self.buffer[12..12 + ck.data_len]);
            }
        }
    }

    /// Sends the streaming GET request starting at byte offset `pos` (`Start`).
    pub fn start(&mut self, pos: u64) -> VlcResult<()> {
        let mut i_streams = 0;
        let mut i_streams_selected = 0;
        for i in 1..MAX_ASF_STREAMS {
            if self.asfh.stream[i].cat == ASF_CODEC_TYPE_UNKNOWN {
                continue;
            }
            i_streams += 1;
            if self.asfh.stream[i].selected {
                i_streams_selected += 1;
            }
        }
        if i_streams_selected <= 0 {
            return Err(VlcError::Generic("no stream selected".into()));
        }

        let mut req = self.write_request_line();
        req.push_str("Pragma: no-cache,rate=1.000000");
        if !self.b_broadcast {
            req.push_str(&format!(
                ",stream-time=0,stream-offset={}:{}",
                (pos >> 32) as u32,
                pos as u32
            ));
        }
        req.push_str(&format!(",request-context={}", self.request_context));
        self.request_context += 1;
        if !self.b_broadcast {
            req.push_str(",max-duration=0");
        }
        req.push_str("\r\n");

        req.push_str("Pragma: xPlayStrm=1\r\n");
        req.push_str(&format!(
            "Pragma: xClientGUID={{{}}}\r\n",
            self.guid.format_upper()
        ));
        req.push_str(&format!("Pragma: stream-switch-count={i_streams}\r\n"));
        req.push_str("Pragma: stream-switch-entry=");
        for i in 1..MAX_ASF_STREAMS {
            if self.asfh.stream[i].cat != ASF_CODEC_TYPE_UNKNOWN {
                let select_flag = if self.asfh.stream[i].selected { 0 } else { 2 };
                req.push_str(&format!("ffff:{i:x}:{select_flag} "));
            }
        }
        req.push_str("\r\n");

        self.open_connection(req)?;

        let status_line = self.read_http_line()?;
        if parse_http_status_code(&status_line) >= 400 {
            return Err(VlcError::Generic(format!("HTTP error: {status_line}")));
        }

        loop {
            let line = self.read_http_line()?;
            if line.is_empty() {
                break;
            }
        }

        self.packet_used = 0;
        self.packet_length = 0;
        Ok(())
    }

    /// Closes the underlying transport socket (`Stop`).
    pub fn stop(&mut self) {
        self.stream = None;
    }

    /// Reads and validates a single MMSH chunk frame (`GetPacket` in `modules/access/mms/mmsh.c`).
    pub fn get_packet(&mut self, ck: &mut Chunk) -> VlcResult<()> {
        *ck = Chunk::default();

        self.read_exact_from_stream(0, 4)?;
        ck.chunk_type = u16::from_le_bytes([self.buffer[0], self.buffer[1]]);
        ck.size = u16::from_le_bytes([self.buffer[2], self.buffer[3]]);

        let restsize = (ck.size as usize).min(8);
        self.buffer[4..12].fill(0);
        if restsize > 0 {
            self.read_exact_from_stream(4, restsize)?;
        }

        ck.sequence = u32::from_le_bytes([
            self.buffer[4],
            self.buffer[5],
            self.buffer[6],
            self.buffer[7],
        ]);
        ck.unknown = u16::from_le_bytes([self.buffer[8], self.buffer[9]]);

        if restsize < 8 {
            ck.size2 = 8;
        } else {
            ck.size2 = u16::from_le_bytes([self.buffer[10], self.buffer[11]]);
            if ck.size2 < 8 || (ck.size2 as usize - 8) > BUFFER_SIZE - 12 {
                return Err(VlcError::Generic(format!("invalid size2: {}", ck.size2)));
            }
        }

        ck.data_len = (ck.size2 - 8) as usize;

        if ck.chunk_type == CHUNK_TYPE_END || ck.chunk_type == CHUNK_TYPE_RESET {
            return Err(VlcError::Generic(format!(
                "stream control chunk 0x{:04x} seq={}",
                ck.chunk_type, ck.sequence
            )));
        }
        if ck.chunk_type != CHUNK_TYPE_HEADER && ck.chunk_type != CHUNK_TYPE_DATA {
            return Err(VlcError::Generic(format!(
                "unrecognized chunk FATAL (0x{:04x})",
                ck.chunk_type
            )));
        }

        if ck.data_len > 0 {
            self.read_exact_from_stream(12, ck.data_len)?;
        }

        self.packet_sequence = ck.sequence.wrapping_add(1);
        self.packet_used = 0;
        self.packet_length = ck.data_len;
        Ok(())
    }
}

fn parse_http_status_code(line: &str) -> i32 {
    line.get(9..).map(parse_c_atoi).unwrap_or(0)
}

fn parse_c_atoi(s: &str) -> i32 {
    let s = s.trim_start();
    let mut sign = 1i64;
    let mut chars = s.bytes().peekable();
    match chars.peek().copied() {
        Some(b'-') => {
            sign = -1;
            chars.next();
        }
        Some(b'+') => {
            chars.next();
        }
        _ => {}
    }
    let mut acc = 0i64;
    for b in chars {
        if !b.is_ascii_digit() {
            break;
        }
        acc = acc.saturating_mul(10).saturating_add((b - b'0') as i64);
    }
    (sign * acc) as i32
}

fn contains_ascii_ignore_case(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    haystack
        .as_bytes()
        .windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    struct MockFactory {
        queues: Rc<RefCell<VecDeque<Vec<u8>>>>,
        sent_logs: Rc<RefCell<Vec<String>>>,
    }

    struct MockTransport {
        inner: MemoryTransport,
        sent_logs: Rc<RefCell<Vec<String>>>,
    }

    impl MmshTransport for MockTransport {
        fn read_exact_bytes(&mut self, buf: &mut [u8]) -> VlcResult<()> {
            self.inner.read_exact_bytes(buf)
        }
        fn read_line(&mut self) -> VlcResult<String> {
            self.inner.read_line()
        }
        fn write_all_bytes(&mut self, buf: &[u8]) -> VlcResult<()> {
            self.inner.write_all_bytes(buf)?;
            self.sent_logs
                .borrow_mut()
                .push(String::from_utf8_lossy(buf).into_owned());
            Ok(())
        }
    }

    impl MmshTransportFactory for MockFactory {
        fn connect(&self, _host: &str, _port: u16) -> VlcResult<Box<dyn MmshTransport>> {
            let bytes = self
                .queues
                .borrow_mut()
                .pop_front()
                .ok_or_else(|| VlcError::Io("no mock response".into()))?;
            Ok(Box::new(MockTransport {
                inner: MemoryTransport::from_bytes(bytes),
                sent_logs: Rc::clone(&self.sent_logs),
            }))
        }
    }

    fn build_asf_header(file_size: u64, packet_count: u64, packet_size: u32) -> Vec<u8> {
        let push_guid = |out: &mut Vec<u8>, g: VlcGuid| {
            out.extend_from_slice(&g.data1.to_le_bytes());
            out.extend_from_slice(&g.data2.to_le_bytes());
            out.extend_from_slice(&g.data3.to_le_bytes());
            out.extend_from_slice(&g.data4);
        };

        // File properties object (104 bytes)
        let mut file_prop = Vec::new();
        push_guid(&mut file_prop, ASF_OBJECT_FILE_PROPERTIES_GUID);
        file_prop.extend_from_slice(&104u64.to_le_bytes());
        file_prop.extend_from_slice(&[0u8; 16]); // file id
        file_prop.extend_from_slice(&file_size.to_le_bytes());
        file_prop.extend_from_slice(&0u64.to_le_bytes()); // creation date
        file_prop.extend_from_slice(&packet_count.to_le_bytes());
        file_prop.extend_from_slice(&[0u8; 28]); // play/send/preroll/flags
        file_prop.extend_from_slice(&packet_size.to_le_bytes());
        file_prop.extend_from_slice(&packet_size.to_le_bytes());
        file_prop.extend_from_slice(&0u32.to_le_bytes());

        // Stream properties object for stream 1 (audio) -> 78 bytes
        let mut stream_prop = Vec::new();
        push_guid(&mut stream_prop, ASF_OBJECT_STREAM_PROPERTIES_GUID);
        stream_prop.extend_from_slice(&78u64.to_le_bytes());
        push_guid(&mut stream_prop, ASF_OBJECT_STREAM_TYPE_AUDIO);
        stream_prop.extend_from_slice(&[0u8; 32]);
        stream_prop.push(1u8); // stream id 1
        stream_prop.extend_from_slice(&[0u8; 5]);

        let total_size = 30 + file_prop.len() + stream_prop.len();
        let mut hdr = Vec::new();
        push_guid(&mut hdr, ASF_OBJECT_HEADER_GUID);
        hdr.extend_from_slice(&(total_size as u64).to_le_bytes());
        hdr.extend_from_slice(&2u32.to_le_bytes());
        hdr.extend_from_slice(&[1, 2]);
        hdr.extend_from_slice(&file_prop);
        hdr.extend_from_slice(&stream_prop);
        hdr
    }

    fn build_chunk(chunk_type: u16, seq: u32, payload: &[u8]) -> Vec<u8> {
        let size2 = (8 + payload.len()) as u16;
        let size = (8 + payload.len()) as u16;
        let mut out = Vec::new();
        out.extend_from_slice(&chunk_type.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&seq.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&size2.to_le_bytes());
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn url_proxy_request_and_base64() {
        assert_eq!(base64_encode(b"user:pass"), "dXNlcjpwYXNz");
        assert_eq!(
            resolve_uri("http://example.com:8080/live/stream.asf", "/other/2.asf"),
            "http://example.com:8080/other/2.asf"
        );
        let url = VlcUrl::parse("mmsh://media.example.com/live/ch1?fmt=asf");
        let proxy = VlcUrl::parse("http://alice:secret@proxy.local:3128");
        let access = MmshAccess {
            proto: MMS_PROTO_HTTP,
            url_raw: "mmsh://media.example.com/live/ch1?fmt=asf".into(),
            url: VlcUrl { port: 80, ..url },
            b_proxy: true,
            proxy,
            request_context: 1,
            buffer: vec![0u8; BUFFER_SIZE + 1],
            b_broadcast: true,
            header: Vec::new(),
            packet_sequence: 0,
            packet_used: 0,
            packet_length: 0,
            start_pos: 0,
            position: 0,
            asfh: AsfHeader::default(),
            guid: VlcGuid::new(0xbabac001, 0x1234, 0x5678, [1, 2, 3, 4, 5, 6, 7, 8]),
            config: MmshConfig::default(),
            stream: None,
            factory: Box::new(TcpTransportFactory),
        };
        let req = access.write_request_line();
        assert!(req.starts_with("GET http://media.example.com:80/live/ch1?fmt=asf HTTP/1.0\r\n"));
        assert!(req.contains("Host: media.example.com:80\r\n"));
        assert!(req.contains("Proxy-Authorization: Basic YWxpY2U6c2VjcmV0\r\n"));
        assert!(req.contains("User-Agent: NSPlayer/7.10.0.3059\r\n"));
    }

    #[test]
    fn describe_redirect_returns_resolved_location() {
        let resp = b"HTTP/1.0 302 Found\r\nLocation: /redirected/stream.asf\r\n\r\n".to_vec();
        let factory = Box::new(MockFactory {
            queues: Rc::new(RefCell::new(VecDeque::from([resp]))),
            sent_logs: Rc::new(RefCell::new(Vec::new())),
        });
        let outcome = MmshAccess::open(
            "http://stream.example.org/orig.asf",
            MmshConfig::default(),
            factory,
        )
        .expect("redirect should succeed");
        match outcome {
            MmshOpenOutcome::Redirect(loc) => {
                assert_eq!(loc, "http://stream.example.org:80/redirected/stream.asf");
            }
            MmshOpenOutcome::Opened(_) => panic!("expected redirect"),
        }
    }

    #[test]
    fn open_block_padding_and_control() {
        let asf_hdr = build_asf_header(4096, 10, 8);
        let hdr_chunk = build_chunk(CHUNK_TYPE_HEADER, 0, &asf_hdr);
        let mut describe_resp = format!(
            "HTTP/1.0 200 OK\r\nPragma: features=\"seekable\"\r\nContent-Length: {}\r\nConnection: Keep-Alive\r\n\r\n",
            hdr_chunk.len()
        )
        .into_bytes();
        describe_resp.extend_from_slice(&hdr_chunk);

        let mut start_resp = b"HTTP/1.0 200 OK\r\n\r\n".to_vec();
        // Data packet shorter than min_data_packet_size=8 -> must be zero-padded to 8 bytes.
        start_resp.extend_from_slice(&build_chunk(CHUNK_TYPE_DATA, 1, b"ABCD"));
        // Short EOF chunk (size=4 -> restsize=4)
        start_resp.extend_from_slice(&CHUNK_TYPE_END.to_le_bytes());
        start_resp.extend_from_slice(&4u16.to_le_bytes());
        start_resp.extend_from_slice(&0u32.to_le_bytes());

        let sent_logs = Rc::new(RefCell::new(Vec::new()));
        let factory = Box::new(MockFactory {
            queues: Rc::new(RefCell::new(VecDeque::from([describe_resp, start_resp]))),
            sent_logs: Rc::clone(&sent_logs),
        });

        let mut access = match MmshAccess::open(
            "http://vod.example.org/movie.wmv",
            MmshConfig::default(),
            factory,
        )
        .expect("open must succeed")
        {
            MmshOpenOutcome::Opened(a) => a,
            MmshOpenOutcome::Redirect(_) => panic!("unexpected redirect"),
        };

        assert_eq!(access.control(StreamControl::CanSeek).unwrap(), ControlResult::Bool(true));
        assert_eq!(access.control(StreamControl::GetSize).unwrap(), ControlResult::Size(4096));
        assert_eq!(
            access.control(StreamControl::GetPrivateIdState(1)).unwrap(),
            ControlResult::Bool(true)
        );

        // First block returns the ASF header
        let BlockOutcome::Frame(f_hdr) = access.block() else {
            panic!("expected header frame");
        };
        assert_eq!(f_hdr.data, asf_hdr);

        // Next call reads the $D chunk (Again), then yields padded data frame
        assert_eq!(access.block(), BlockOutcome::Again);
        let BlockOutcome::Frame(f_data) = access.block() else {
            panic!("expected data frame");
        };
        assert_eq!(f_data.data, b"ABCD\0\0\0\0");

        // Next call hits $E seq=0 -> Eof
        assert_eq!(access.block(), BlockOutcome::Eof);
        assert!(sent_logs.borrow()[1].contains("stream-switch-entry=ffff:1:0 "));
        access.close();
    }

    #[test]
    fn get_packet_rejects_invalid_size2() {
        // size=8 so restsize=8, size2=4 (< 8) -> must reject without underflow
        let mut bad = Vec::new();
        bad.extend_from_slice(&CHUNK_TYPE_DATA.to_le_bytes());
        bad.extend_from_slice(&8u16.to_le_bytes());
        bad.extend_from_slice(&1u32.to_le_bytes());
        bad.extend_from_slice(&0u16.to_le_bytes());
        bad.extend_from_slice(&4u16.to_le_bytes());

        let mut access = MmshAccess {
            proto: MMS_PROTO_HTTP,
            url_raw: "http://example.org/a.asf".into(),
            url: VlcUrl::parse("http://example.org/a.asf"),
            b_proxy: false,
            proxy: VlcUrl::default(),
            request_context: 1,
            buffer: vec![0u8; BUFFER_SIZE + 1],
            b_broadcast: true,
            header: Vec::new(),
            packet_sequence: 0,
            packet_used: 0,
            packet_length: 0,
            start_pos: 0,
            position: 0,
            asfh: AsfHeader::default(),
            guid: VlcGuid::default(),
            config: MmshConfig::default(),
            stream: Some(Box::new(MemoryTransport::from_bytes(bad))),
            factory: Box::new(TcpTransportFactory),
        };
        let mut ck = Chunk::default();
        assert!(access.get_packet(&mut ck).is_err());
    }
}
