//! Pure-Rust port of `videolan/vlc` `modules/access/mms/mmstu.c` (~1627 LOC).
//!
//! MMS over TCP (`mmst://`) and UDP (`mmsu://`) access plug-in.
//!
//! Upstream provenance:
//! - Original file: `modules/access/mms/mmstu.c` (and accompanying `mmstu.h`, `mms.h`, `asf.h`, `buffer.h`)
//! - Copyright (C) 2001, 2002 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;
use std::fmt;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// ---------------------------------------------------------------------------
// Protocol & Packet Constants (`mms.h` / `mmstu.h` / `mmstu.c`)
// ---------------------------------------------------------------------------

pub const MMS_PROTO_AUTO: i32 = 0;
pub const MMS_PROTO_TCP: i32 = 1;
pub const MMS_PROTO_UDP: i32 = 2;
pub const MMS_PROTO_HTTP: i32 = 3;

pub const MMS_PACKET_ANY: i32 = 0;
pub const MMS_PACKET_CMD: i32 = 1;
pub const MMS_PACKET_HEADER: i32 = 2;
pub const MMS_PACKET_MEDIA: i32 = 3;
pub const MMS_PACKET_UDP_TIMING: i32 = 4;

pub const MMS_CMD_HEADERSIZE: usize = 48;
pub const MMS_BUFFER_SIZE: usize = 100_000;
pub const MMS_RETRY_MAX: usize = 10;

pub const MMS_DEFAULT_PORT: u16 = 1755;
pub const MMS_UDP_DEFAULT_PORT: u16 = 7000;
pub const MMS_CMD_SIGNATURE: u32 = 0xb00b_face;
pub const MMS_PROTOCOL_MMS_TAG: u32 = 0x2053_4d4d; // "MMS " in LE
pub const MMS_KEEPALIVE_INTERVAL_SEC: u64 = 10;

pub const ASF_CODEC_TYPE_VIDEO: i32 = 0x0001;
pub const ASF_CODEC_TYPE_AUDIO: i32 = 0x0002;
pub const ASF_CODEC_TYPE_UNKNOWN: i32 = 0xffff;
pub const ASF_MAX_STREAMS: usize = 128;
pub const ES_CATEGORY_COUNT: i32 = 5;

// ---------------------------------------------------------------------------
// Little-Endian Readers (`GetWLE`, `GetDWLE`)
// ---------------------------------------------------------------------------

#[inline]
pub fn get_w_le(buf: &[u8], offset: usize) -> u16 {
    if offset + 2 > buf.len() {
        return 0;
    }
    u16::from_le_bytes([buf[offset], buf[offset + 1]])
}

#[inline]
pub fn get_dw_le(buf: &[u8], offset: usize) -> u32 {
    if offset + 4 > buf.len() {
        return 0;
    }
    u32::from_le_bytes([
        buf[offset],
        buf[offset + 1],
        buf[offset + 2],
        buf[offset + 3],
    ])
}

#[inline]
pub fn get_qw_le(buf: &[u8], offset: usize) -> u64 {
    if offset + 8 > buf.len() {
        return 0;
    }
    u64::from_le_bytes([
        buf[offset],
        buf[offset + 1],
        buf[offset + 2],
        buf[offset + 3],
        buf[offset + 4],
        buf[offset + 5],
        buf[offset + 6],
        buf[offset + 7],
    ])
}

// ---------------------------------------------------------------------------
// GUID Support (`vlc_guid_t`, `GenerateGuid`, `GUID_FMT`)
// ---------------------------------------------------------------------------

static GUID_COUNTER: AtomicU32 = AtomicU32::new(1);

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

    pub fn from_le_bytes(b: &[u8]) -> Option<Self> {
        if b.len() < 16 {
            return None;
        }
        Some(Self {
            data1: get_dw_le(b, 0),
            data2: get_w_le(b, 4),
            data3: get_w_le(b, 6),
            data4: [b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]],
        })
    }

    /// Mirrors `GenerateGuid` in `modules/access/mms/asf.c`.
    pub fn generate() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x5eed_cafe_1234_5678);
        let seq = GUID_COUNTER.fetch_add(1, Ordering::Relaxed) as u64;
        let mut s = nanos ^ (seq.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let mut next_u64 = || -> u64 {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s
        };
        let r1 = next_u64();
        let r2 = next_u64();
        Self {
            data1: 0xbaba_c001,
            data2: (r1 & 0xffff) as u16,
            data3: ((r1 >> 16) & 0xffff) as u16,
            data4: r2.to_le_bytes(),
        }
    }
}

impl fmt::Display for VlcGuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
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

// Standard ASF GUIDs used by `asf_HeaderParse`
const ASF_OBJECT_HEADER_GUID: VlcGuid =
    VlcGuid::new(0x75B2_2630, 0x668E, 0x11CF, [0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE, 0x6C]);
const ASF_OBJECT_FILE_PROPERTIES_GUID: VlcGuid =
    VlcGuid::new(0x8CAB_DCA1, 0xA947, 0x11CF, [0x8E, 0xE4, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);
const ASF_OBJECT_HEADER_EXTENSION_GUID: VlcGuid =
    VlcGuid::new(0x5FBF_03B5, 0xA92E, 0x11CF, [0x8E, 0xE3, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);
const ASF_OBJECT_EXTENDED_STREAM_PROPERTIES_GUID: VlcGuid =
    VlcGuid::new(0x14E6_A5CB, 0xC672, 0x4332, [0x83, 0x99, 0xA9, 0x69, 0x52, 0x06, 0x5B, 0x5A]);
const ASF_OBJECT_STREAM_PROPERTIES_GUID: VlcGuid =
    VlcGuid::new(0xB7DC_0791, 0xA9B7, 0x11CF, [0x8E, 0xE6, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);
const ASF_OBJECT_STREAM_BITRATE_PROPERTIES: VlcGuid =
    VlcGuid::new(0x7BF8_75CE, 0x468D, 0x11D1, [0x8D, 0x82, 0x00, 0x60, 0x97, 0xC9, 0xA2, 0xB2]);
const ASF_OBJECT_STREAM_TYPE_AUDIO: VlcGuid =
    VlcGuid::new(0xF869_9E40, 0x5B4D, 0x11CF, [0xA8, 0xFD, 0x00, 0x80, 0x5F, 0x5C, 0x44, 0x2B]);
const ASF_OBJECT_STREAM_TYPE_VIDEO: VlcGuid =
    VlcGuid::new(0xBC19_EFC0, 0x5B4D, 0x11CF, [0xA8, 0xFD, 0x00, 0x80, 0x5F, 0x5C, 0x44, 0x2B]);

// ---------------------------------------------------------------------------
// Variable-Length Little-Endian Buffer (`var_buffer_t`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct VarBuffer {
    pub data: Vec<u8>,
    read_pos: usize,
}

impl VarBuffer {
    pub fn init_write(default_capacity: usize) -> Self {
        Self {
            data: Vec::with_capacity(if default_capacity > 0 { default_capacity } else { 2048 }),
            read_pos: 0,
        }
    }

    pub fn reinit_write(&mut self, default_capacity: usize) {
        self.data.clear();
        if self.data.capacity() < default_capacity {
            self.data.reserve(default_capacity - self.data.capacity());
        }
        self.read_pos = 0;
    }

    pub fn add8(&mut self, val: u8) {
        self.data.push(val);
    }

    pub fn add16(&mut self, val: u16) {
        self.data.extend_from_slice(&val.to_le_bytes());
    }

    pub fn add32(&mut self, val: u32) {
        self.data.extend_from_slice(&val.to_le_bytes());
    }

    pub fn add64(&mut self, val: u64) {
        self.data.extend_from_slice(&val.to_le_bytes());
    }

    pub fn add_memory(&mut self, mem: &[u8]) {
        self.data.extend_from_slice(mem);
    }

    /// Encodes `s` as UTF-16LE followed by a 16-bit NUL terminator (`var_buffer_addUTF16`).
    pub fn add_utf16(&mut self, s: Option<&str>) {
        if let Some(text) = s {
            for unit in text.encode_utf16() {
                self.add16(unit);
            }
        }
        self.add16(0);
    }

    pub fn init_read(slice: &[u8]) -> Self {
        Self {
            data: slice.to_vec(),
            read_pos: 0,
        }
    }

    pub fn remain(&self) -> usize {
        self.data.len().saturating_sub(self.read_pos)
    }

    pub fn read_empty(&self) -> bool {
        self.read_pos >= self.data.len()
    }

    pub fn get8(&mut self) -> u8 {
        if self.read_pos >= self.data.len() {
            return 0;
        }
        let v = self.data[self.read_pos];
        self.read_pos += 1;
        v
    }

    pub fn get16(&mut self) -> u16 {
        let lo = self.get8() as u16;
        let hi = self.get8() as u16;
        lo | (hi << 8)
    }

    pub fn get32(&mut self) -> u32 {
        let a = self.get16() as u32;
        let b = self.get16() as u32;
        a | (b << 16)
    }

    pub fn get64(&mut self) -> u64 {
        let a = self.get32() as u64;
        let b = self.get32() as u64;
        a | (b << 32)
    }

    pub fn get_guid(&mut self) -> VlcGuid {
        let data1 = self.get32();
        let data2 = self.get16();
        let data3 = self.get16();
        let mut data4 = [0u8; 8];
        for b in &mut data4 {
            *b = self.get8();
        }
        VlcGuid {
            data1,
            data2,
            data3,
            data4,
        }
    }

    pub fn skip(&mut self, len: usize) {
        let avail = self.remain();
        self.read_pos += len.min(avail);
    }
}

// ---------------------------------------------------------------------------
// ASF Header Parsing & Stream Selection (`asf_header_t`, `asf.c`)
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AsfStream {
    pub i_cat: i32,
    pub i_bitrate: i32,
    pub i_selected: i32,
}

impl Default for AsfStream {
    fn default() -> Self {
        Self {
            i_cat: ASF_CODEC_TYPE_UNKNOWN,
            i_bitrate: -1,
            i_selected: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AsfHeader {
    pub i_file_size: i64,
    pub i_data_packets_count: i64,
    pub i_min_data_packet_size: i32,
    pub stream: [AsfStream; ASF_MAX_STREAMS],
}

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

impl AsfHeader {
    /// Mirrors `asf_HeaderParse` from `modules/access/mms/asf.c`.
    pub fn parse(&mut self, header_bytes: &[u8]) {
        self.i_file_size = 0;
        self.i_data_packets_count = 0;
        self.i_min_data_packet_size = 0;
        for s in &mut self.stream {
            *s = AsfStream::default();
        }

        let mut buffer = VarBuffer::init_read(header_bytes);
        if buffer.remain() < 30 {
            return;
        }
        let header_guid = buffer.get_guid();
        if header_guid != ASF_OBJECT_HEADER_GUID {
            // Upstream logs/ignores and continues parsing object headers
        }
        buffer.skip(30 - 16);

        loop {
            if buffer.remain() < 24 {
                return;
            }
            let guid = buffer.get_guid();
            let i_size = buffer.get64();
            if i_size < 24 || (buffer.remain() as u64) < i_size - 24 {
                return;
            }

            if guid == ASF_OBJECT_FILE_PROPERTIES_GUID {
                const OBJECT_SIZE: u64 = 24 + 16 + 8 + 8 + 8 + 8 + 8 + 8 + 4 + 4;
                if i_size < OBJECT_SIZE {
                    return;
                }
                buffer.skip(16);
                self.i_file_size = buffer.get64() as i64;
                buffer.skip(8);
                self.i_data_packets_count = buffer.get64() as i64;
                buffer.skip(8 + 8 + 8 + 4);
                self.i_min_data_packet_size = buffer.get32() as i32;
                buffer.skip((i_size - OBJECT_SIZE) as usize);
            } else if guid == ASF_OBJECT_HEADER_EXTENSION_GUID {
                if i_size < 46 {
                    return;
                }
                buffer.skip(46 - 24);
            } else if guid == ASF_OBJECT_EXTENDED_STREAM_PROPERTIES_GUID {
                if i_size < 88 {
                    return;
                }
                buffer.skip(84 - 24);
                let count1 = buffer.get16();
                let count2 = buffer.get16();
                let mut subsize: u64 = 88;
                for _ in 0..count1 {
                    if i_size - subsize < 4 {
                        return;
                    }
                    let _ = buffer.get16();
                    let len = buffer.get16() as u64;
                    if i_size - subsize < 4 + len {
                        return;
                    }
                    buffer.skip(len as usize);
                    subsize += 4 + len;
                }
                for _ in 0..count2 {
                    if i_size - subsize < 16 + 2 + 4 {
                        return;
                    }
                    buffer.skip(16 + 2);
                    let len = buffer.get32() as u64;
                    if i_size - subsize < len + 16 + 2 + 4 {
                        return;
                    }
                    buffer.skip(len as usize);
                    subsize += 16 + 2 + 4 + len;
                }
                if i_size - subsize <= 24 {
                    buffer.skip((i_size - subsize) as usize);
                }
            } else if guid == ASF_OBJECT_STREAM_PROPERTIES_GUID {
                const OBJECT_SIZE: u64 = 24 + 32 + 16 + 1;
                if i_size < OBJECT_SIZE {
                    return;
                }
                let stream_type = buffer.get_guid();
                buffer.skip(32);
                let stream_id = (buffer.get8() & 0x7f) as usize;
                buffer.skip((i_size - OBJECT_SIZE) as usize);

                if stream_type == ASF_OBJECT_STREAM_TYPE_VIDEO {
                    self.stream[stream_id].i_cat = ASF_CODEC_TYPE_VIDEO;
                } else if stream_type == ASF_OBJECT_STREAM_TYPE_AUDIO {
                    self.stream[stream_id].i_cat = ASF_CODEC_TYPE_AUDIO;
                } else {
                    self.stream[stream_id].i_cat = ASF_CODEC_TYPE_UNKNOWN;
                }
            } else if guid == ASF_OBJECT_STREAM_BITRATE_PROPERTIES {
                if i_size < 24 + 2 + 6 {
                    return;
                }
                let mut count = buffer.get16();
                let mut rem = i_size - 2;
                while count > 0 && rem >= 24 + 6 {
                    let stream_id = (buffer.get16() & 0x7f) as usize;
                    self.stream[stream_id].i_bitrate = buffer.get32() as i32;
                    count -= 1;
                    rem -= 6;
                }
                buffer.skip((rem - 24) as usize);
            } else {
                buffer.skip((i_size - 24) as usize);
            }

            if buffer.read_empty() {
                return;
            }
        }
    }

    /// Mirrors `asf_StreamSelect` from `modules/access/mms/asf.c`.
    pub fn stream_select(&mut self, i_bitrate_max: i32, b_all: bool, b_audio: bool, b_video: bool) {
        if b_all {
            for i in 1..ASF_MAX_STREAMS {
                if self.stream[i].i_cat != ASF_CODEC_TYPE_UNKNOWN {
                    self.stream[i].i_selected = 1;
                }
            }
            return;
        }

        for s in &mut self.stream {
            s.i_selected = 0;
        }

        let mut i_audio: usize = 0;
        let mut i_video: usize = 0;
        let mut i_bitrate_total: i32 = 0;

        for i in 1..ASF_MAX_STREAMS {
            let cat = self.stream[i].i_cat;
            if cat == ASF_CODEC_TYPE_UNKNOWN {
                continue;
            } else if cat == ASF_CODEC_TYPE_AUDIO && b_audio {
                let select = i_audio == 0
                    || (self.stream[i].i_bitrate > self.stream[i_audio].i_bitrate
                        && (i_bitrate_total + self.stream[i].i_bitrate
                            - self.stream[i_audio].i_bitrate
                            < i_bitrate_max
                            || i_bitrate_max == 0))
                    || (self.stream[i].i_bitrate < self.stream[i_audio].i_bitrate
                        && i_bitrate_max != 0
                        && i_bitrate_total > i_bitrate_max);
                if select {
                    if i_audio > 0 {
                        self.stream[i_audio].i_selected = 0;
                        if self.stream[i_audio].i_bitrate > 0 {
                            i_bitrate_total -= self.stream[i_audio].i_bitrate;
                        }
                    }
                    self.stream[i].i_selected = 1;
                    if self.stream[i].i_bitrate > 0 {
                        i_bitrate_total += self.stream[i].i_bitrate;
                    }
                    i_audio = i;
                }
            } else if cat == ASF_CODEC_TYPE_VIDEO && b_video {
                let select = i_video == 0
                    || (self.stream[i].i_bitrate > self.stream[i_video].i_bitrate
                        && (i_bitrate_total + self.stream[i].i_bitrate
                            - self.stream[i_video].i_bitrate
                            < i_bitrate_max
                            || i_bitrate_max == 0))
                    || (self.stream[i].i_bitrate < self.stream[i_video].i_bitrate
                        && i_bitrate_max != 0
                        && i_bitrate_total > i_bitrate_max);
                if select {
                    if i_video > 0 {
                        self.stream[i_video].i_selected = 0;
                        if self.stream[i_video].i_bitrate > 0 {
                            i_bitrate_total -= self.stream[i_video].i_bitrate;
                        }
                    }
                    self.stream[i].i_selected = 1;
                    if self.stream[i].i_bitrate > 0 {
                        i_bitrate_total += self.stream[i].i_bitrate;
                    }
                    i_video = i;
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// URL Parsing (`vlc_url_t` equivalent for `mmst://`, `mmsu://`, `mms://`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MmsUrl {
    pub protocol: String,
    pub host: String,
    pub port: u16,
    pub path: String,
}

impl MmsUrl {
    pub fn parse(raw: &str) -> VlcResult<Self> {
        let trimmed = raw.trim();
        let (protocol, rest) = match trimmed.split_once("://") {
            Some((scheme, after)) => (scheme.to_ascii_lowercase(), after),
            None => (String::new(), trimmed),
        };

        let (authority, path) = match rest.find('/') {
            Some(idx) => (&rest[..idx], &rest[idx..]),
            None => (rest, ""),
        };

        // Strip optional `user:pass@`
        let hostport = match authority.rsplit_once('@') {
            Some((_, hp)) => hp,
            None => authority,
        };

        let (host, port) = if hostport.starts_with('[') {
            // IPv6 literal `[::1]:1755`
            if let Some(end_bracket) = hostport.find(']') {
                let h = &hostport[1..end_bracket];
                let after = &hostport[end_bracket + 1..];
                let p = if let Some(port_str) = after.strip_prefix(':') {
                    port_str.parse::<u16>().unwrap_or(0)
                } else {
                    0
                };
                (h.to_string(), p)
            } else {
                return Err(VlcError::Generic("invalid IPv6 host in URL".into()));
            }
        } else if let Some((h, port_str)) = hostport.rsplit_once(':') {
            let p = port_str.parse::<u16>().unwrap_or(0);
            (h.to_string(), p)
        } else {
            (hostport.to_string(), 0)
        };

        if host.is_empty() {
            return Err(VlcError::Generic("invalid server name".into()));
        }

        Ok(Self {
            protocol,
            host,
            port: if port == 0 { MMS_DEFAULT_PORT } else { port },
            path: path.to_string(),
        })
    }
}

// ---------------------------------------------------------------------------
// Configuration & Stream Control Types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct MmsConfig {
    /// `mms-timeout` (ms)
    pub timeout_ms: u32,
    /// `network-caching` (ms)
    pub network_caching_ms: i64,
    /// `mms-maxbitrate` (bits/s, 0 = unlimited)
    pub max_bitrate: i32,
    /// `mms-all`
    pub select_all: bool,
    /// `audio`
    pub enable_audio: bool,
    /// `video`
    pub enable_video: bool,
}

impl Default for MmsConfig {
    fn default() -> Self {
        Self {
            timeout_ms: 5_000,
            network_caching_ms: 1_000,
            max_bitrate: 0,
            select_all: false,
            enable_audio: true,
            enable_video: true,
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum StreamQuery {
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

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum StreamControlReply {
    Bool(bool),
    Size(u64),
    PtsDelay(VlcTick),
    Ack,
}

// ---------------------------------------------------------------------------
// Network Transport Abstraction (`net_Connect`, `net_ListenUDP1`, `recv`, `net_Write`)
// ---------------------------------------------------------------------------

pub trait MmsTransport: Send + Sync {
    fn connect_tcp(&self, host: &str, port: u16, timeout_ms: u32) -> VlcResult<()>;
    fn bind_udp(&self, port: u16) -> VlcResult<String>;
    fn local_bind_addr(&self) -> String;
    fn write_tcp(&self, data: &[u8]) -> VlcResult<usize>;
    fn read_tcp(&self, buf: &mut [u8], timeout_ms: u32) -> VlcResult<usize>;
    fn read_udp(&self, buf: &mut [u8], timeout_ms: u32) -> VlcResult<usize>;
    fn close(&self);
    fn is_killed(&self) -> bool {
        false
    }
}

#[derive(Debug, Default)]
struct StdSockets {
    tcp: Option<TcpStream>,
    udp: Option<UdpSocket>,
    bind_addr: String,
}

/// Safe pure-Rust `std::net` implementation of `MmsTransport`.
#[derive(Debug, Default)]
pub struct StdNetTransport {
    sockets: Mutex<StdSockets>,
    killed: AtomicBool,
}

impl StdNetTransport {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_killed(&self, killed: bool) {
        self.killed.store(killed, Ordering::SeqCst);
    }
}

impl MmsTransport for StdNetTransport {
    fn connect_tcp(&self, host: &str, port: u16, timeout_ms: u32) -> VlcResult<()> {
        let addr_str = format!("{host}:{port}");
        let addrs: Vec<_> = addr_str
            .to_socket_addrs()
            .map_err(|e| VlcError::Io(format!("DNS resolve failed: {e}")))?
            .collect();
        if addrs.is_empty() {
            return Err(VlcError::Io("no resolved addresses".into()));
        }
        let timeout = Duration::from_millis(timeout_ms.max(100) as u64);
        let mut last_err = None;
        let mut connected = None;
        for addr in addrs {
            match TcpStream::connect_timeout(&addr, timeout) {
                Ok(s) => {
                    connected = Some(s);
                    break;
                }
                Err(e) => last_err = Some(e),
            }
        }
        let stream = connected.ok_or_else(|| {
            VlcError::Io(format!(
                "failed to open TCP connection: {}",
                last_err
                    .map(|e| e.to_string())
                    .unwrap_or_else(|| "unknown error".into())
            ))
        })?;
        let local_ip = stream
            .local_addr()
            .map(|a| a.ip().to_string())
            .unwrap_or_else(|_| "0.0.0.0".to_string());
        let mut guard = self
            .sockets
            .lock()
            .map_err(|_| VlcError::Generic("socket mutex poisoned".into()))?;
        guard.bind_addr = local_ip;
        guard.tcp = Some(stream);
        Ok(())
    }

    fn bind_udp(&self, port: u16) -> VlcResult<String> {
        let mut guard = self
            .sockets
            .lock()
            .map_err(|_| VlcError::Generic("socket mutex poisoned".into()))?;
        let bind_ip = if guard.bind_addr.is_empty() {
            "0.0.0.0".to_string()
        } else {
            guard.bind_addr.clone()
        };
        let sock = UdpSocket::bind((bind_ip.as_str(), port))
            .map_err(|e| VlcError::Io(format!("failed to bind UDP {bind_ip}:{port}: {e}")))?;
        guard.udp = Some(sock);
        Ok(bind_ip)
    }

    fn local_bind_addr(&self) -> String {
        self.sockets
            .lock()
            .map(|g| g.bind_addr.clone())
            .unwrap_or_default()
    }

    fn write_tcp(&self, data: &[u8]) -> VlcResult<usize> {
        let stream = {
            let guard = self
                .sockets
                .lock()
                .map_err(|_| VlcError::Generic("socket mutex poisoned".into()))?;
            guard
                .tcp
                .as_ref()
                .ok_or_else(|| VlcError::Io("TCP socket not connected".into()))?
                .try_clone()
                .map_err(|e| VlcError::Io(format!("TCP clone failed: {e}")))?
        };
        let mut writer = stream;
        writer
            .write_all(data)
            .map_err(|e| VlcError::Io(format!("TCP write error: {e}")))?;
        Ok(data.len())
    }

    fn read_tcp(&self, buf: &mut [u8], timeout_ms: u32) -> VlcResult<usize> {
        let mut stream = {
            let guard = self
                .sockets
                .lock()
                .map_err(|_| VlcError::Generic("socket mutex poisoned".into()))?;
            guard
                .tcp
                .as_ref()
                .ok_or_else(|| VlcError::Io("TCP socket not connected".into()))?
                .try_clone()
                .map_err(|e| VlcError::Io(format!("TCP clone failed: {e}")))?
        };
        let _ = stream.set_read_timeout(Some(Duration::from_millis(timeout_ms.max(1) as u64)));
        match stream.read(buf) {
            Ok(n) => Ok(n),
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                Err(VlcError::Timeout)
            }
            Err(e) => Err(VlcError::Io(format!("TCP read error: {e}"))),
        }
    }

    fn read_udp(&self, buf: &mut [u8], timeout_ms: u32) -> VlcResult<usize> {
        let sock = {
            let guard = self
                .sockets
                .lock()
                .map_err(|_| VlcError::Generic("socket mutex poisoned".into()))?;
            guard
                .udp
                .as_ref()
                .ok_or_else(|| VlcError::Io("UDP socket not bound".into()))?
                .try_clone()
                .map_err(|e| VlcError::Io(format!("UDP clone failed: {e}")))?
        };
        let _ = sock.set_read_timeout(Some(Duration::from_millis(timeout_ms.max(1) as u64)));
        match sock.recv(buf) {
            Ok(n) => Ok(n),
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                Err(VlcError::Timeout)
            }
            Err(e) => Err(VlcError::Io(format!("UDP recv error: {e}"))),
        }
    }

    fn close(&self) {
        if let Ok(mut guard) = self.sockets.lock() {
            if let Some(ref tcp) = guard.tcp {
                let _ = tcp.shutdown(std::net::Shutdown::Both);
            }
            guard.tcp = None;
            guard.udp = None;
        }
    }

    fn is_killed(&self) -> bool {
        self.killed.load(Ordering::SeqCst)
    }
}

// ---------------------------------------------------------------------------
// MMS Access State (`access_sys_t` from `mmstu.h`)
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct MmsAccessSys {
    pub i_proto: i32,
    pub tcp_open: bool,
    pub udp_open: bool,
    pub sz_bind_addr: String,

    pub url: MmsUrl,
    pub i_position: u64,
    pub i_size: u64,

    pub asfh: AsfHeader,

    pub i_timeout: u32,

    pub buffer_tcp: Vec<u8>,
    pub buffer_udp: Vec<u8>,

    pub guid: VlcGuid,
    pub i_command_level: u32,
    pub i_seq_num: Arc<AtomicU32>,
    pub i_header_packet_id_type: u32,
    pub i_media_packet_id_type: u32,

    pub i_packet_seq_num: i32,

    pub p_cmd: Vec<u8>,
    pub p_header: Vec<u8>,
    pub p_media: Vec<u8>,
    pub i_media_used: usize,

    pub i_command: i32,

    pub i_flags_broadcast: u32,
    pub i_media_length: u32,
    pub i_packet_length: usize,
    pub i_packet_count: u32,
    pub i_max_bit_rate: u32,
    pub i_header_size: usize,

    pub server_version: String,
    pub tool_version: String,
    pub update_player_url: String,
    pub encryption_type: String,

    pub b_seekable: bool,
    pub b_eof: bool,

    pub lock_netwrite: Arc<Mutex<()>>,
    pub b_keep_alive: bool,
}

impl Default for MmsAccessSys {
    fn default() -> Self {
        Self {
            i_proto: MMS_PROTO_AUTO,
            tcp_open: false,
            udp_open: false,
            sz_bind_addr: String::new(),
            url: MmsUrl::default(),
            i_position: 0,
            i_size: 0,
            asfh: AsfHeader::default(),
            i_timeout: 5_000,
            buffer_tcp: Vec::with_capacity(MMS_BUFFER_SIZE),
            buffer_udp: Vec::with_capacity(MMS_BUFFER_SIZE),
            guid: VlcGuid::default(),
            i_command_level: 1,
            i_seq_num: Arc::new(AtomicU32::new(0)),
            i_header_packet_id_type: 0x02,
            i_media_packet_id_type: 0x04,
            i_packet_seq_num: 0,
            p_cmd: Vec::new(),
            p_header: Vec::new(),
            p_media: Vec::new(),
            i_media_used: 0,
            i_command: 0,
            i_flags_broadcast: 0,
            i_media_length: 0,
            i_packet_length: 0,
            i_packet_count: 0,
            i_max_bit_rate: 0,
            i_header_size: 0,
            server_version: String::new(),
            tool_version: String::new(),
            update_player_url: String::new(),
            encryption_type: String::new(),
            b_seekable: false,
            b_eof: false,
            lock_netwrite: Arc::new(Mutex::new(())),
            b_keep_alive: false,
        }
    }
}

struct KeepAliveHandle {
    stop_signal: Arc<(Mutex<bool>, Condvar)>,
    join_handle: Option<JoinHandle<()>>,
}

/// Pure-Rust MMS TCP/UDP stream access instance mirroring `stream_t` + `MMSTUOpen`/`Close`.
pub struct MmsTuAccess {
    pub sys: MmsAccessSys,
    pub config: MmsConfig,
    transport: Arc<dyn MmsTransport>,
    keep_alive: Option<KeepAliveHandle>,
}

impl MmsTuAccess {
    /// Creates an unopened `MmsTuAccess` bound to a custom `MmsTransport` (for testing or custom I/O).
    pub fn with_transport(config: MmsConfig, transport: Arc<dyn MmsTransport>) -> Self {
        let mut sys = MmsAccessSys::default();
        sys.i_timeout = config.timeout_ms;
        Self {
            sys,
            config,
            transport,
            keep_alive: None,
        }
    }

    /// Mirrors `MMSTUOpen(stream_t *p_access)` in `modules/access/mms/mmstu.c`.
    pub fn open(
        access_name: &str,
        raw_url: &str,
        config: MmsConfig,
        transport: Arc<dyn MmsTransport>,
    ) -> VlcResult<Self> {
        let mut access = Self::with_transport(config, transport);
        access.sys.url = MmsUrl::parse(raw_url)?;

        let mut proto = MMS_PROTO_AUTO;
        if access_name.starts_with("mmsu") || access.sys.url.protocol == "mmsu" {
            proto = MMS_PROTO_UDP;
        } else if access_name.starts_with("mmst") || access.sys.url.protocol == "mmst" {
            proto = MMS_PROTO_TCP;
        }

        let open_res = if proto == MMS_PROTO_AUTO {
            match access.mms_open(MMS_PROTO_TCP) {
                Ok(()) => Ok(()),
                Err(_) => access.mms_open(MMS_PROTO_UDP),
            }
        } else {
            access.mms_open(proto)
        };

        if let Err(err) = open_res {
            return Err(VlcError::Generic(format!("cannot connect to server: {err}")));
        }

        // i_flags_broadcast:
        //  broadcast:    yy=0x02, xx=0x00
        //  pre-recorded: yy=0x01, xx=0x80 if video, 0x00 no video
        if access.sys.i_packet_count == 0 && access.sys.asfh.i_data_packets_count > 0 {
            access.sys.i_packet_count = access.sys.asfh.i_data_packets_count as u32;
        }
        if access.sys.i_packet_count == 0 || (access.sys.i_flags_broadcast >> 24) == 0x02 {
            access.sys.b_seekable = false;
        } else {
            access.sys.b_seekable = true;
            access.sys.i_size = (access.sys.p_header.len() as u64)
                + (access.sys.i_packet_count as u64) * (access.sys.i_packet_length as u64);
        }
        access.sys.b_keep_alive = false;

        if let Err(err) = access.mms_start(0xffff_ffff) {
            access.close();
            return Err(VlcError::Generic(format!("cannot start stream: {err}")));
        }

        Ok(access)
    }

    /// Convenience opener using `StdNetTransport`.
    pub fn open_std(access_name: &str, raw_url: &str, config: MmsConfig) -> VlcResult<Self> {
        let transport: Arc<dyn MmsTransport> = Arc::new(StdNetTransport::new());
        Self::open(access_name, raw_url, config, transport)
    }

    /// Mirrors `MMSTUClose(stream_t *p_access)` in `modules/access/mms/mmstu.c`.
    pub fn close(&mut self) {
        self.keep_alive_stop();
        self.mms_close();
    }

    /// Mirrors `Control(stream_t *p_access, int i_query, va_list args)`.
    pub fn control(&mut self, query: StreamQuery) -> VlcResult<StreamControlReply> {
        match query {
            StreamQuery::CanSeek => Ok(StreamControlReply::Bool(self.sys.b_seekable)),
            StreamQuery::CanFastSeek => Ok(StreamControlReply::Bool(false)),
            StreamQuery::CanPause => Ok(StreamControlReply::Bool(true)),
            StreamQuery::CanControlPace => Ok(StreamControlReply::Bool(true)),
            StreamQuery::GetSize => {
                if !self.sys.b_seekable {
                    return Err(VlcError::Generic("stream is not seekable".into()));
                }
                Ok(StreamControlReply::Size(self.sys.i_size))
            }
            StreamQuery::GetPtsDelay => Ok(StreamControlReply::PtsDelay(vlc_tick_from_ms(
                self.config.network_caching_ms,
            ))),
            StreamQuery::GetPrivateIdState(id) => {
                if !(0..=127).contains(&id) {
                    return Err(VlcError::Generic("invalid private stream id".into()));
                }
                Ok(StreamControlReply::Bool(
                    self.sys.asfh.stream[id as usize].i_selected != 0,
                ))
            }
            StreamQuery::SetPrivateIdState { id, selected } => {
                if id > 127 {
                    return Err(VlcError::Generic("invalid stream id".into()));
                }
                let cat = if id < 0 {
                    if selected {
                        return Err(VlcError::InvalidArg(
                            "negative id only valid for deselecting category".into(),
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
                            "non-negative id expects selected=true".into(),
                        ));
                    }
                    self.sys.asfh.stream[id as usize].i_cat
                };

                for s in &mut self.sys.asfh.stream {
                    if s.i_cat == cat {
                        s.i_selected = 0;
                    }
                }
                if id > 0 {
                    self.sys.asfh.stream[id as usize].i_selected = 1;
                }

                self.mms_stop();
                let pos = self.sys.i_position;
                self.seek(pos)?;
                Ok(StreamControlReply::Ack)
            }
            StreamQuery::SetPauseState(pause) => {
                if pause {
                    self.mms_stop();
                    self.keep_alive_start();
                } else {
                    self.keep_alive_stop();
                    let pos = self.sys.i_position;
                    self.seek(pos)?;
                }
                Ok(StreamControlReply::Ack)
            }
        }
    }

    /// Mirrors `Seek(stream_t *p_access, uint64_t i_pos)`.
    pub fn seek(&mut self, i_pos: u64) -> VlcResult<()> {
        let header_len = self.sys.p_header.len() as u64;
        let i_packet: u32;
        let i_offset: usize;

        if i_pos < header_len {
            if self.sys.i_position < header_len {
                self.sys.i_position = i_pos;
                return Ok(());
            } else {
                i_packet = 0xffff_ffff;
                i_offset = 0;
            }
        } else {
            if self.sys.i_packet_length == 0 {
                return Err(VlcError::Generic("zero packet length".into()));
            }
            let delta = i_pos - header_len;
            i_packet = (delta / self.sys.i_packet_length as u64) as u32;
            i_offset = (delta % self.sys.i_packet_length as u64) as usize;
        }

        if self.sys.b_seekable && i_packet >= self.sys.i_packet_count {
            return Err(VlcError::Generic("seek past end of stream".into()));
        }

        self.mms_stop();

        // Restart stream at requested packet
        let mut buffer = VarBuffer::init_write(0);
        buffer.add64(0); // seek point in second
        buffer.add32(0xffff_ffff);
        buffer.add32(i_packet);
        buffer.add8(0xff); // stream time limit (3 bytes)
        buffer.add8(0xff);
        buffer.add8(0xff);
        buffer.add8(0x00); // don't use limit
        buffer.add32(self.sys.i_media_packet_id_type);

        self.mms_command_send(0x07, self.sys.i_command_level, 0x0001_ffff, &buffer.data)?;

        loop {
            if self.mms_header_media_read(MMS_PACKET_CMD).is_err() {
                self.sys.b_eof = true;
                return Err(VlcError::Generic("failed reading 0x1e on seek".into()));
            }
            if self.sys.i_command == 0x1e {
                break;
            }
        }

        loop {
            if self.mms_header_media_read(MMS_PACKET_CMD).is_err() {
                self.sys.b_eof = true;
                return Err(VlcError::Generic("failed reading 0x05 on seek".into()));
            }
            if self.sys.i_command == 0x05 {
                break;
            }
        }

        if self.mms_header_media_read(MMS_PACKET_MEDIA).is_err() {
            self.sys.b_eof = true;
            return Err(VlcError::Generic("failed reading media packet on seek".into()));
        }

        self.sys.i_media_used = self.sys.i_media_used.saturating_add(i_offset);
        self.sys.i_position = i_pos;

        Ok(())
    }

    /// Mirrors `Block(stream_t *p_access, bool *restrict eof)`.
    pub fn block(&mut self, eof: &mut bool) -> Option<VlcFrame> {
        if self.sys.b_eof {
            *eof = true;
            return None;
        }

        let header_len = self.sys.p_header.len() as u64;
        if self.sys.i_position < header_len {
            let pos = self.sys.i_position as usize;
            let copy_len = self.sys.p_header.len() - pos;
            let data = self.sys.p_header[pos..pos + copy_len].to_vec();
            self.sys.i_position += copy_len as u64;
            return Some(VlcFrame::new(data));
        }

        let media_len = self.sys.p_media.len();
        let packet_len = self.sys.i_packet_length;
        let max_media_or_packet = media_len.max(packet_len);

        if !self.sys.p_media.is_empty() && self.sys.i_media_used < max_media_or_packet {
            let i_copy = if self.sys.i_media_used < media_len {
                media_len - self.sys.i_media_used
            } else {
                0
            };
            let used_or_media = media_len.max(self.sys.i_media_used);
            let i_padding = if used_or_media < packet_len {
                packet_len - used_or_media
            } else {
                0
            };

            let mut out = Vec::with_capacity(i_copy + i_padding);
            if i_copy > 0 {
                out.extend_from_slice(&self.sys.p_media[self.sys.i_media_used..self.sys.i_media_used + i_copy]);
            }
            if i_padding > 0 {
                out.resize(i_copy + i_padding, 0);
            }

            self.sys.i_media_used += i_copy + i_padding;
            self.sys.i_position += (i_copy + i_padding) as u64;
            return Some(VlcFrame::new(out));
        }

        let _ = self.mms_header_media_read(MMS_PACKET_MEDIA);
        None
    }

    // -----------------------------------------------------------------------
    // MMS Session Handshake & Lifecycle (`MMSOpen`, `MMSStart`, `MMSStop`, `MMSClose`)
    // -----------------------------------------------------------------------

    fn mms_open(&mut self, i_proto: i32) -> VlcResult<()> {
        let b_udp = i_proto == MMS_PROTO_UDP;

        self.transport
            .connect_tcp(&self.sys.url.host, self.sys.url.port, self.sys.i_timeout)?;
        self.sys.tcp_open = true;

        if b_udp {
            match self.transport.bind_udp(MMS_UDP_DEFAULT_PORT) {
                Ok(addr) => {
                    self.sys.sz_bind_addr = addr;
                    self.sys.udp_open = true;
                }
                Err(e) => {
                    self.transport.close();
                    self.sys.tcp_open = false;
                    return Err(e);
                }
            }
        }

        // Init context
        self.sys.guid = VlcGuid::generate();
        self.sys.i_command_level = 1;
        self.sys.i_seq_num.store(0, Ordering::SeqCst);
        self.sys.i_media_packet_id_type = 0x04;
        self.sys.i_header_packet_id_type = 0x02;
        self.sys.i_proto = i_proto;
        self.sys.i_packet_seq_num = 0;
        self.sys.p_header.clear();
        self.sys.p_media.clear();
        self.sys.i_media_used = 0;
        self.sys.i_position = 0;
        self.sys.buffer_tcp.clear();
        self.sys.buffer_udp.clear();
        self.sys.p_cmd.clear();
        self.sys.b_eof = false;

        // Command 0x01: connection request
        let mut buffer = VarBuffer::init_write(0);
        buffer.add16(0x001c);
        buffer.add16(0x0003);
        let client_info = format!(
            "NSPlayer/7.0.0.1956; {{{}}}; Host: {}",
            self.sys.guid, self.sys.url.host
        );
        buffer.add_utf16(Some(&client_info));

        let _ = self.mms_command_send(0x01, 0x0000_0000, 0x0004_000b, &buffer.data);

        if self.mms_command_read(0x01, 0).is_err() || self.sys.p_cmd.len() < MMS_CMD_HEADERSIZE + 48
        {
            self.mms_close();
            return Err(VlcError::Generic("invalid 0x01 response".into()));
        }

        let server_ver_len = get_dw_le(&self.sys.p_cmd, MMS_CMD_HEADERSIZE + 32) as usize;
        let tool_ver_len = get_dw_le(&self.sys.p_cmd, MMS_CMD_HEADERSIZE + 36) as usize;
        let update_url_len = get_dw_le(&self.sys.p_cmd, MMS_CMD_HEADERSIZE + 40) as usize;
        let enc_type_len = get_dw_le(&self.sys.p_cmd, MMS_CMD_HEADERSIZE + 44) as usize;

        let mut cursor = MMS_CMD_HEADERSIZE + 48;

        self.sys.server_version = match read_utf16_field(&self.sys.p_cmd, &mut cursor, server_ver_len) {
            Ok(s) => s,
            Err(e) => {
                self.mms_close();
                return Err(e);
            }
        };
        self.sys.tool_version = match read_utf16_field(&self.sys.p_cmd, &mut cursor, tool_ver_len) {
            Ok(s) => s,
            Err(e) => {
                self.mms_close();
                return Err(e);
            }
        };
        self.sys.update_player_url = match read_utf16_field(&self.sys.p_cmd, &mut cursor, update_url_len) {
            Ok(s) => s,
            Err(e) => {
                self.mms_close();
                return Err(e);
            }
        };
        self.sys.encryption_type = match read_utf16_field(&self.sys.p_cmd, &mut cursor, enc_type_len) {
            Ok(s) => s,
            Err(e) => {
                self.mms_close();
                return Err(e);
            }
        };

        // Command 0x02: transport protocol selection
        buffer.reinit_write(0);
        buffer.add32(0x0000_0000);
        buffer.add32(0x000a_0000);
        buffer.add32(0x0000_0002);
        let transport_str = if b_udp {
            format!("\\\\{}\\UDP\\{}", self.sys.sz_bind_addr, MMS_UDP_DEFAULT_PORT)
        } else {
            "\\\\192.168.0.1\\TCP\\1242".to_string()
        };
        buffer.add_utf16(Some(&transport_str));
        buffer.add16(b'0' as u16);

        let _ = self.mms_command_send(0x02, 0x0000_0000, 0xffff_ffff, &buffer.data);
        let _ = self.mms_command_read(0x02, 0x03);
        if self.sys.i_command == 0x03 {
            self.mms_close();
            return Err(VlcError::Generic("protocol selection failed".into()));
        }

        // Command 0x05: media file name/path requested
        buffer.reinit_write(0);
        buffer.add64(0);
        let mediapath = self
            .sys
            .url
            .path
            .strip_prefix('/')
            .unwrap_or(&self.sys.url.path)
            .to_string();
        buffer.add_utf16(Some(&mediapath));

        let _ = self.mms_command_send(0x05, self.sys.i_command_level, 0xffff_ffff, &buffer.data);
        let _ = self.mms_command_read(0x1a, 0x06);

        if self.sys.i_command == 0x1a {
            self.mms_close();
            return Err(VlcError::Unsupported(
                "id/password requested (not yet supported)".into(),
            ));
        }
        if self.sys.i_command != 0x06 {
            let cmd = self.sys.i_command;
            self.mms_close();
            return Err(VlcError::Generic(format!(
                "unknown answer (0x{cmd:x} instead of 0x06)"
            )));
        }
        if self.sys.p_cmd.len() < MMS_CMD_HEADERSIZE + 64 {
            self.mms_close();
            return Err(VlcError::InvalidArg("0x06 command too short".into()));
        }

        let open_status = get_dw_le(&self.sys.p_cmd, MMS_CMD_HEADERSIZE);
        if open_status != 0x0001 && open_status != 0x0002 {
            self.mms_close();
            return Err(VlcError::Generic(format!(
                "error while asking for file ({open_status})"
            )));
        }

        self.sys.i_flags_broadcast = get_dw_le(&self.sys.p_cmd, MMS_CMD_HEADERSIZE + 12);
        self.sys.i_media_length = get_dw_le(&self.sys.p_cmd, MMS_CMD_HEADERSIZE + 24);
        self.sys.i_packet_length = get_dw_le(&self.sys.p_cmd, MMS_CMD_HEADERSIZE + 44) as usize;
        self.sys.i_packet_count = get_dw_le(&self.sys.p_cmd, MMS_CMD_HEADERSIZE + 48);
        self.sys.i_max_bit_rate = get_dw_le(&self.sys.p_cmd, MMS_CMD_HEADERSIZE + 56);
        self.sys.i_header_size = get_dw_le(&self.sys.p_cmd, MMS_CMD_HEADERSIZE + 60) as usize;

        if self.sys.i_packet_length == 0 || self.sys.i_header_size == 0 {
            self.mms_close();
            return Err(VlcError::Generic("invalid packet_length or header_size".into()));
        }

        // Command 0x15: request ASF header
        buffer.reinit_write(0);
        buffer.add32(0);
        buffer.add32(0x8000);
        buffer.add32(0xffff_ffff);
        buffer.add32(0x00);
        buffer.add32(0x00);
        buffer.add32(0x00);
        buffer.add64(0x40ac_2000u64 << 32);
        buffer.add32(self.sys.i_header_packet_id_type);
        buffer.add32(0x00);
        let _ = self.mms_command_send(0x15, self.sys.i_command_level, 0x00, &buffer.data);

        // Read header (potentially split across multiple packets)
        loop {
            if self.mms_header_media_read(MMS_PACKET_HEADER).is_err() {
                self.mms_close();
                return Err(VlcError::Generic("cannot receive header".into()));
            }
            if self.sys.p_header.len() >= self.sys.i_header_size {
                break;
            }
        }

        // Parse ASF header & select streams
        let hdr_copy = self.sys.p_header.clone();
        self.sys.asfh.parse(&hdr_copy);
        self.sys.asfh.stream_select(
            self.config.max_bitrate,
            self.config.select_all,
            self.config.enable_audio,
            self.config.enable_video,
        );

        // Command 0x33: select streams to receive
        let mut i_streams: u32 = 0;
        let mut i_first: i32 = -1;
        buffer.reinit_write(0);
        for i in 1..ASF_MAX_STREAMS {
            if self.sys.asfh.stream[i].i_cat != ASF_CODEC_TYPE_UNKNOWN {
                i_streams += 1;
                if i_first != -1 {
                    buffer.add16(0xffff);
                    buffer.add16(i as u16);
                } else {
                    i_first = i as i32;
                }
                if self.sys.asfh.stream[i].i_selected != 0 {
                    buffer.add16(0x0000);
                } else {
                    buffer.add16(0x0002);
                }
            }
        }

        if i_streams == 0 {
            self.mms_close();
            return Err(VlcError::Generic("cannot find any stream".into()));
        }

        let _ = self.mms_command_send(
            0x33,
            i_streams,
            0xffff | ((i_first as u32) << 16),
            &buffer.data,
        );

        let _ = self.mms_command_read(0x21, 0);
        if self.sys.i_command != 0x21 {
            let cmd = self.sys.i_command;
            self.mms_close();
            return Err(VlcError::Generic(format!(
                "unknown answer (0x{cmd:x} instead of 0x21)"
            )));
        }

        Ok(())
    }

    fn mms_start(&mut self, i_packet: u32) -> VlcResult<()> {
        let mut buffer = VarBuffer::init_write(0);
        buffer.add64(0);
        buffer.add32(0xffff_ffff);
        buffer.add32(i_packet);
        buffer.add8(0xff);
        buffer.add8(0xff);
        buffer.add8(0xff);
        buffer.add8(0x00);
        buffer.add32(self.sys.i_media_packet_id_type);

        self.mms_command_send(0x07, self.sys.i_command_level, 0x0001_ffff, &buffer.data)?;
        let _ = self.mms_command_read(0x05, 0);
        if self.sys.i_command != 0x05 {
            return Err(VlcError::Generic(format!(
                "unknown answer (0x{:x} instead of 0x05)",
                self.sys.i_command
            )));
        }

        self.mms_header_media_read(MMS_PACKET_MEDIA)?;
        Ok(())
    }

    fn mms_stop(&mut self) {
        let _ = self.mms_command_send(0x09, self.sys.i_command_level, 0x001f_ffff, &[]);
    }

    fn mms_close(&mut self) {
        if self.sys.tcp_open {
            let _ = self.mms_command_send(0x0d, self.sys.i_command_level, 0x0000_0001, &[]);
        }
        self.transport.close();
        self.sys.tcp_open = false;
        self.sys.udp_open = false;
        self.sys.p_cmd.clear();
        self.sys.p_media.clear();
        self.sys.p_header.clear();
        self.sys.i_media_used = 0;
    }

    // -----------------------------------------------------------------------
    // Low-Level MMS Command & Packet Codec
    // -----------------------------------------------------------------------

    /// Builds and sends an MMS command frame over TCP (`mms_CommandSend`).
    pub fn mms_command_send(
        &mut self,
        i_command: i32,
        i_prefix1: u32,
        i_prefix2: u32,
        p_data: &[u8],
    ) -> VlcResult<()> {
        build_and_send_command(
            &*self.transport,
            &self.sys.lock_netwrite,
            &self.sys.i_seq_num,
            i_command,
            i_prefix1,
            i_prefix2,
            p_data,
        )
    }

    fn net_fill_buffer(&mut self) -> VlcResult<usize> {
        let read_tcp = self.sys.buffer_tcp.len() < MMS_BUFFER_SIZE / 2;
        let read_udp =
            self.sys.i_proto == MMS_PROTO_UDP && self.sys.buffer_udp.len() < MMS_BUFFER_SIZE / 2;

        if !read_tcp && !read_udp {
            return Ok(0);
        }

        if self.transport.is_killed() {
            return Err(VlcError::Io("stream killed".into()));
        }

        let timeout = if !self.sys.buffer_tcp.is_empty() || !self.sys.buffer_udp.is_empty() {
            2_000
        } else {
            self.sys.i_timeout
        };

        let mut total_read = 0usize;
        let mut tmp = vec![0u8; MMS_BUFFER_SIZE];

        if read_tcp && !read_udp {
            let max_read = MMS_BUFFER_SIZE - self.sys.buffer_tcp.len();
            let n = self.transport.read_tcp(&mut tmp[..max_read], timeout)?;
            if n == 0 {
                return Err(VlcError::Eof);
            }
            self.sys.buffer_tcp.extend_from_slice(&tmp[..n]);
            total_read += n;
        } else if !read_tcp && read_udp {
            let max_read = MMS_BUFFER_SIZE - self.sys.buffer_udp.len();
            let n = self.transport.read_udp(&mut tmp[..max_read], timeout)?;
            if n == 0 {
                return Err(VlcError::Eof);
            }
            self.sys.buffer_udp.extend_from_slice(&tmp[..n]);
            total_read += n;
        } else {
            // Both TCP and UDP need filling: poll sequentially in short slices until timeout expires
            let deadline = Instant::now() + Duration::from_millis(timeout.max(1) as u64);
            let slice_ms = 50u32.min(timeout.max(1));
            loop {
                if self.transport.is_killed() {
                    return Err(VlcError::Io("stream killed".into()));
                }
                let max_tcp = MMS_BUFFER_SIZE - self.sys.buffer_tcp.len();
                match self.transport.read_tcp(&mut tmp[..max_tcp], slice_ms) {
                    Ok(n) if n > 0 => {
                        self.sys.buffer_tcp.extend_from_slice(&tmp[..n]);
                        total_read += n;
                    }
                    Ok(_) => return Err(VlcError::Eof),
                    Err(VlcError::Timeout) => {}
                    Err(e) => return Err(e),
                }

                let max_udp = MMS_BUFFER_SIZE - self.sys.buffer_udp.len();
                match self.transport.read_udp(&mut tmp[..max_udp], slice_ms) {
                    Ok(n) if n > 0 => {
                        self.sys.buffer_udp.extend_from_slice(&tmp[..n]);
                        total_read += n;
                    }
                    Ok(_) => {}
                    Err(VlcError::Timeout) => {}
                    Err(e) => return Err(e),
                }

                if total_read > 0 {
                    break;
                }
                if Instant::now() >= deadline {
                    return Err(VlcError::Timeout);
                }
            }
        }

        Ok(total_read)
    }

    /// Mirrors `mms_ParseCommand`. Returns `Ok((MMS_PACKET_CMD, used_bytes))` on success.
    pub fn mms_parse_command(&mut self, data: &[u8]) -> VlcResult<(i32, usize)> {
        self.sys.p_cmd.clear();
        self.sys.i_command = 0;

        if data.len() < MMS_CMD_HEADERSIZE {
            return Err(VlcError::Generic("truncated command (header incomplete)".into()));
        }

        let i_id = get_dw_le(data, 4);
        let raw_len = get_dw_le(data, 8) as usize;
        let i_length = raw_len
            .checked_add(16)
            .ok_or_else(|| VlcError::Generic("command length overflow".into()))?;

        if i_id != MMS_CMD_SIGNATURE || i_length < 16 {
            return Err(VlcError::Generic(format!(
                "incorrect command header (0x{i_id:x})"
            )));
        }

        if i_length > data.len() {
            return Err(VlcError::Generic(format!(
                "truncated command (missing {} bytes)",
                i_length - data.len()
            )));
        }

        self.sys.p_cmd = data[..i_length].to_vec();
        self.sys.i_command = (get_dw_le(&self.sys.p_cmd, 36) & 0xffff) as i32;

        Ok((MMS_PACKET_CMD, i_length))
    }

    /// Mirrors `mms_ParsePacket`. Returns `Ok((packet_type, used_bytes))` or `Err((err, used_bytes))`.
    pub fn mms_parse_packet(&mut self, data: &[u8]) -> Result<(i32, usize), (VlcError, usize)> {
        let mut used = data.len();
        if data.len() <= 8 {
            return Err((
                VlcError::Generic("truncated packet (header incomplete)".into()),
                used,
            ));
        }

        let i_packet_id = data[4] as u32;
        let i_packet_seq_num = get_dw_le(data, 0) as i32;
        let i_packet_length = get_w_le(data, 6) as usize;

        if i_packet_length > data.len() || i_packet_length <= 8 {
            used = 0;
            return Err((
                VlcError::Generic("truncated or invalid packet length".into()),
                used,
            ));
        } else if i_packet_length < data.len() {
            used = i_packet_length;
        }

        if i_packet_id == 0xff {
            return Ok((MMS_PACKET_UDP_TIMING, used));
        }

        if i_packet_id != self.sys.i_header_packet_id_type
            && i_packet_id != self.sys.i_media_packet_id_type
        {
            return Err((
                VlcError::Generic(format!("incorrect Packet Id Type (0x{i_packet_id:x})")),
                used,
            ));
        }

        self.sys.i_packet_seq_num = i_packet_seq_num.wrapping_add(1);
        let payload_len = i_packet_length - 8;

        if i_packet_id == self.sys.i_header_packet_id_type {
            self.sys.p_header.extend_from_slice(&data[8..8 + payload_len]);
            Ok((MMS_PACKET_HEADER, used))
        } else {
            self.sys.p_media = data[8..8 + payload_len].to_vec();
            self.sys.i_media_used = 0;
            Ok((MMS_PACKET_MEDIA, used))
        }
    }

    /// Mirrors `mms_ReceivePacket`.
    pub fn mms_receive_packet(&mut self) -> VlcResult<i32> {
        loop {
            let mut b_refill = true;

            if self.sys.buffer_tcp.len() >= MMS_CMD_HEADERSIZE {
                if get_dw_le(&self.sys.buffer_tcp, 4) == MMS_CMD_SIGNATURE {
                    let cmd_len = (get_dw_le(&self.sys.buffer_tcp, 8) as usize).saturating_add(16);
                    if cmd_len <= self.sys.buffer_tcp.len() {
                        b_refill = false;
                    }
                } else if (get_w_le(&self.sys.buffer_tcp, 6) as usize) <= self.sys.buffer_tcp.len()
                {
                    b_refill = false;
                }
            }
            if self.sys.i_proto == MMS_PROTO_UDP
                && self.sys.buffer_udp.len() >= 8
                && (get_w_le(&self.sys.buffer_udp, 6) as usize) <= self.sys.buffer_udp.len()
            {
                b_refill = false;
            }

            if b_refill {
                self.net_fill_buffer()?;
            }

            let mut tcp_type: i32 = -1;
            let mut udp_type: i32 = -1;

            if !self.sys.buffer_tcp.is_empty() {
                let buf = self.sys.buffer_tcp.clone();
                let (parsed_type, used) = if get_dw_le(&buf, 4) == MMS_CMD_SIGNATURE {
                    match self.mms_parse_command(&buf) {
                        Ok((t, u)) => (t, u),
                        Err(_) => (-1, 0),
                    }
                } else {
                    match self.mms_parse_packet(&buf) {
                        Ok((t, u)) => (t, u),
                        Err((_, u)) => (-1, u),
                    }
                };
                tcp_type = parsed_type;
                let drain_len = used.min(self.sys.buffer_tcp.len());
                if drain_len > 0 {
                    self.sys.buffer_tcp.drain(..drain_len);
                }
            } else if !self.sys.buffer_udp.is_empty() {
                let buf = self.sys.buffer_udp.clone();
                let (parsed_type, used) = match self.mms_parse_packet(&buf) {
                    Ok((t, u)) => (t, u),
                    Err((_, u)) => (-1, u),
                };
                udp_type = parsed_type;
                let drain_len = used.min(self.sys.buffer_udp.len());
                if drain_len > 0 {
                    self.sys.buffer_udp.drain(..drain_len);
                }
            }

            if tcp_type == MMS_PACKET_CMD && self.sys.i_command == 0x1b {
                let _ = self.mms_command_send(0x1b, 0, 0, &[]);
                tcp_type = -1;
            }

            if tcp_type != -1 {
                return Ok(tcp_type);
            } else if udp_type != -1 {
                return Ok(udp_type);
            }
        }
    }

    /// Mirrors `mms_ReceiveCommand`.
    fn mms_receive_command(&mut self) -> VlcResult<()> {
        loop {
            self.net_fill_buffer()?;
            if self.sys.buffer_tcp.is_empty() {
                return Err(VlcError::Generic("empty TCP buffer".into()));
            }
            let buf = self.sys.buffer_tcp.clone();
            let parsed = self.mms_parse_command(&buf);
            let used = match &parsed {
                Ok((_, u)) => *u,
                Err(_) => 0,
            };
            let drain_len = used.min(self.sys.buffer_tcp.len());
            if drain_len > 0 {
                self.sys.buffer_tcp.drain(..drain_len);
            }
            parsed?;

            if self.sys.i_command == 0x1b {
                let _ = self.mms_command_send(0x1b, 0, 0, &[]);
            } else {
                break;
            }
        }
        Ok(())
    }

    /// Mirrors `mms_CommandRead`.
    fn mms_command_read(&mut self, i_command1: i32, i_command2: i32) -> VlcResult<()> {
        let mut i_count = 0usize;
        while i_count < MMS_RETRY_MAX {
            let status = self.mms_receive_command();
            if status.is_err() || self.sys.i_command == 0 {
                i_count += 1;
            } else if i_command1 == 0 && i_command2 == 0 {
                return Ok(());
            } else if self.sys.i_command == i_command1 || self.sys.i_command == i_command2 {
                return Ok(());
            } else {
                match self.sys.i_command {
                    0x03 => {
                        self.sys.b_eof = true;
                        return Err(VlcError::Generic("socket closed by server".into()));
                    }
                    0x1e => {
                        self.sys.b_eof = true;
                        return Err(VlcError::Eof);
                    }
                    _ => {}
                }
            }
        }
        self.sys.b_eof = true;
        Err(VlcError::Generic("failed to receive command (aborting)".into()))
    }

    /// Mirrors `mms_HeaderMediaRead`.
    fn mms_header_media_read(&mut self, i_type: i32) -> VlcResult<i32> {
        let mut i_count = 0usize;
        while i_count < MMS_RETRY_MAX {
            match self.mms_receive_packet() {
                Err(_) => {
                    i_count += 1;
                }
                Ok(status) => {
                    if status == i_type || i_type == MMS_PACKET_ANY {
                        return Ok(i_type);
                    } else if status == MMS_PACKET_CMD {
                        match self.sys.i_command {
                            0x03 => {
                                self.sys.b_eof = true;
                                return Err(VlcError::Generic("socket closed by server".into()));
                            }
                            0x1e => {
                                self.sys.b_eof = true;
                                return Err(VlcError::Eof);
                            }
                            0x20 => {
                                self.sys.b_eof = true;
                                return Err(VlcError::Unsupported(
                                    "reinitialization needed (unsupported)".into(),
                                ));
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        self.sys.b_eof = true;
        Err(VlcError::Generic("cannot receive header/media (aborting)".into()))
    }

    // -----------------------------------------------------------------------
    // Keep-Alive Thread (`KeepAliveStart`, `KeepAliveStop`, `KeepAliveThread`)
    // -----------------------------------------------------------------------

    /// Mirrors `KeepAliveStart`.
    pub fn keep_alive_start(&mut self) {
        if self.sys.b_keep_alive {
            return;
        }
        let stop_signal = Arc::new((Mutex::new(false), Condvar::new()));
        let stop_clone = Arc::clone(&stop_signal);
        let transport = Arc::clone(&self.transport);
        let lock_netwrite = Arc::clone(&self.sys.lock_netwrite);
        let seq_num = Arc::clone(&self.sys.i_seq_num);

        let handle = thread::Builder::new()
            .name("vlc-mms-keep".to_string())
            .spawn(move || {
                let (lock, cvar) = &*stop_clone;
                let timeout = Duration::from_secs(MMS_KEEPALIVE_INTERVAL_SEC);
                loop {
                    let _ = build_and_send_command(
                        &*transport,
                        &lock_netwrite,
                        &seq_num,
                        0x1b,
                        0,
                        0,
                        &[],
                    );
                    let guard = match lock.lock() {
                        Ok(g) => g,
                        Err(_) => break,
                    };
                    if *guard {
                        break;
                    }
                    let (guard_after, res) = match cvar.wait_timeout(guard, timeout) {
                        Ok(pair) => pair,
                        Err(_) => break,
                    };
                    if *guard_after || !res.timed_out() {
                        if *guard_after {
                            break;
                        }
                    }
                }
            });

        if let Ok(join_handle) = handle {
            self.keep_alive = Some(KeepAliveHandle {
                stop_signal,
                join_handle: Some(join_handle),
            });
            self.sys.b_keep_alive = true;
        }
    }

    /// Mirrors `KeepAliveStop`.
    pub fn keep_alive_stop(&mut self) {
        if !self.sys.b_keep_alive {
            return;
        }
        if let Some(mut handle) = self.keep_alive.take() {
            let (lock, cvar) = &*handle.stop_signal;
            if let Ok(mut stop) = lock.lock() {
                *stop = true;
                cvar.notify_all();
            }
            if let Some(jh) = handle.join_handle.take() {
                let _ = jh.join();
            }
        }
        self.sys.b_keep_alive = false;
    }
}

impl Drop for MmsTuAccess {
    fn drop(&mut self) {
        self.keep_alive_stop();
    }
}

// ---------------------------------------------------------------------------
// Shared Command Serializer & Helpers
// ---------------------------------------------------------------------------

/// Encodes an MMS command packet (48-byte header + 8-byte aligned payload) and writes it over TCP.
pub fn encode_mms_command(
    seq_num: u32,
    i_command: i32,
    i_prefix1: u32,
    i_prefix2: u32,
    p_data: &[u8],
) -> Vec<u8> {
    let i_data_old = p_data.len();
    let mut i_data = i_data_old;
    while (i_data & 0x7) != 0 {
        i_data += 1;
    }
    let i_data_by8 = (i_data >> 3) as u32;

    let mut buffer = VarBuffer::init_write(MMS_CMD_HEADERSIZE + i_data + 8);
    buffer.add32(0x0000_0001); // start sequence
    buffer.add32(MMS_CMD_SIGNATURE);
    buffer.add32((i_data + MMS_CMD_HEADERSIZE - 16) as u32);
    buffer.add32(MMS_PROTOCOL_MMS_TAG); // "MMS "
    buffer.add32(i_data_by8 + 4);
    buffer.add32(seq_num);
    buffer.add64(0);
    buffer.add32(i_data_by8 + 2);
    buffer.add32(0x0003_0000 | (i_command as u32));
    buffer.add32(i_prefix1);
    buffer.add32(i_prefix2);

    if !p_data.is_empty() && i_data > 0 {
        buffer.add_memory(p_data);
    }
    buffer.add64(0);

    let trim = 8 - (i_data - i_data_old);
    let final_len = buffer.data.len().saturating_sub(trim);
    buffer.data.truncate(final_len);
    buffer.data
}

fn build_and_send_command(
    transport: &dyn MmsTransport,
    lock_netwrite: &Mutex<()>,
    seq_num_counter: &AtomicU32,
    i_command: i32,
    i_prefix1: u32,
    i_prefix2: u32,
    p_data: &[u8],
) -> VlcResult<()> {
    let seq = seq_num_counter.fetch_add(1, Ordering::SeqCst);
    let frame = encode_mms_command(seq, i_command, i_prefix1, i_prefix2, p_data);

    let _guard = lock_netwrite
        .lock()
        .map_err(|_| VlcError::Generic("netwrite mutex poisoned".into()))?;
    let written = transport.write_tcp(&frame)?;
    if written != frame.len() {
        return Err(VlcError::Generic("failed to send command".into()));
    }
    Ok(())
}

fn read_utf16_field(cmd: &[u8], cursor: &mut usize, units: usize) -> VlcResult<String> {
    let avail_units = cmd.len().saturating_sub(*cursor) / 2;
    if avail_units < units {
        return Err(VlcError::InvalidArg(
            "truncated UTF-16LE field in 0x01".into(),
        ));
    }
    let byte_len = units
        .checked_mul(2)
        .ok_or_else(|| VlcError::InvalidArg("UTF-16LE length overflow".into()))?;
    let s = decode_utf16_le(&cmd[*cursor..*cursor + byte_len]);
    *cursor += byte_len;
    Ok(s)
}

fn decode_utf16_le(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let s = String::from_utf16_lossy(&units);
    s.trim_end_matches('\0').to_string()
}

// ---------------------------------------------------------------------------
// Fast Deterministic Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct MockTransport {
        rx_tcp: Mutex<VecDeque<Vec<u8>>>,
        rx_udp: Mutex<VecDeque<Vec<u8>>>,
        tx_tcp: Mutex<Vec<Vec<u8>>>,
        closed: AtomicBool,
    }

    impl MockTransport {
        fn new(tcp_chunks: Vec<Vec<u8>>) -> Self {
            Self {
                rx_tcp: Mutex::new(tcp_chunks.into()),
                rx_udp: Mutex::new(VecDeque::new()),
                tx_tcp: Mutex::new(Vec::new()),
                closed: AtomicBool::new(false),
            }
        }
    }

    impl MmsTransport for MockTransport {
        fn connect_tcp(&self, _host: &str, _port: u16, _timeout_ms: u32) -> VlcResult<()> {
            Ok(())
        }
        fn bind_udp(&self, _port: u16) -> VlcResult<String> {
            Ok("127.0.0.1".to_string())
        }
        fn local_bind_addr(&self) -> String {
            "127.0.0.1".to_string()
        }
        fn write_tcp(&self, data: &[u8]) -> VlcResult<usize> {
            self.tx_tcp.lock().unwrap().push(data.to_vec());
            Ok(data.len())
        }
        fn read_tcp(&self, buf: &mut [u8], _timeout_ms: u32) -> VlcResult<usize> {
            let mut q = self.rx_tcp.lock().unwrap();
            let front = match q.front_mut() {
                Some(v) => v,
                None => return Ok(0),
            };
            let n = front.len().min(buf.len());
            buf[..n].copy_from_slice(&front[..n]);
            front.drain(..n);
            if front.is_empty() {
                q.pop_front();
            }
            Ok(n)
        }
        fn read_udp(&self, buf: &mut [u8], _timeout_ms: u32) -> VlcResult<usize> {
            let mut q = self.rx_udp.lock().unwrap();
            let front = match q.front_mut() {
                Some(v) => v,
                None => return Err(VlcError::Timeout),
            };
            let n = front.len().min(buf.len());
            buf[..n].copy_from_slice(&front[..n]);
            front.drain(..n);
            if front.is_empty() {
                q.pop_front();
            }
            Ok(n)
        }
        fn close(&self) {
            self.closed.store(true, Ordering::SeqCst);
        }
    }

    fn make_server_cmd(cmd: u16, payload: &[u8]) -> Vec<u8> {
        let mut padded = payload.to_vec();
        while padded.len() % 8 != 0 {
            padded.push(0);
        }
        let len8 = (padded.len() / 8) as u32;
        let mut b = VarBuffer::init_write(MMS_CMD_HEADERSIZE + padded.len());
        b.add32(0x0000_0001);
        b.add32(MMS_CMD_SIGNATURE);
        b.add32((MMS_CMD_HEADERSIZE - 16 + padded.len()) as u32);
        b.add32(MMS_PROTOCOL_MMS_TAG);
        b.add32(len8 + 4);
        b.add32(0);
        b.add64(0);
        b.add32(len8 + 2);
        b.add32(0x0004_0000 | (cmd as u32));
        b.add32(0);
        b.add32(0);
        b.add_memory(&padded);
        b.data
    }

    fn make_data_packet(seq: u32, id_type: u8, payload: &[u8]) -> Vec<u8> {
        let total_len = (8 + payload.len()) as u16;
        let mut b = VarBuffer::init_write(total_len as usize);
        b.add32(seq);
        b.add8(id_type);
        b.add8(0);
        b.add16(total_len);
        b.add_memory(payload);
        b.data
    }

    fn make_minimal_asf_header(packet_count: u64, packet_size: u32) -> Vec<u8> {
        let mut file_prop = VarBuffer::init_write(104);
        let write_guid = |buf: &mut VarBuffer, g: VlcGuid| {
            buf.add32(g.data1);
            buf.add16(g.data2);
            buf.add16(g.data3);
            buf.add_memory(&g.data4);
        };
        write_guid(&mut file_prop, ASF_OBJECT_FILE_PROPERTIES_GUID);
        file_prop.add64(104);
        file_prop.add_memory(&[0u8; 16]); // file_id
        file_prop.add64(1024); // file_size
        file_prop.add_memory(&[0u8; 8]); // creation_date
        file_prop.add64(packet_count);
        file_prop.add_memory(&[0u8; 28]); // play/send/preroll/flags
        file_prop.add32(packet_size); // min_data_packet_size
        file_prop.add32(packet_size); // max_data_packet_size
        file_prop.add32(128_000); // max_bitrate

        let mut stream_prop = VarBuffer::init_write(78);
        write_guid(&mut stream_prop, ASF_OBJECT_STREAM_PROPERTIES_GUID);
        stream_prop.add64(78);
        write_guid(&mut stream_prop, ASF_OBJECT_STREAM_TYPE_AUDIO);
        stream_prop.add_memory(&[0u8; 32]);
        stream_prop.add8(1); // stream_id = 1
        stream_prop.add_memory(&[0u8; 5]);

        let total_size = 30 + file_prop.data.len() + stream_prop.data.len();
        let mut hdr = VarBuffer::init_write(total_size);
        write_guid(&mut hdr, ASF_OBJECT_HEADER_GUID);
        hdr.add64(total_size as u64);
        hdr.add32(2); // object count
        hdr.add8(1);
        hdr.add8(2);
        hdr.add_memory(&file_prop.data);
        hdr.add_memory(&stream_prop.data);
        hdr.data
    }

    #[test]
    fn url_parse_and_guid_format() {
        let u1 = MmsUrl::parse("mmst://media.example.org/live/stream").unwrap();
        assert_eq!(u1.protocol, "mmst");
        assert_eq!(u1.host, "media.example.org");
        assert_eq!(u1.port, MMS_DEFAULT_PORT);
        assert_eq!(u1.path, "/live/stream");

        let u2 = MmsUrl::parse("mmsu://[::1]:1800/test.wmv").unwrap();
        assert_eq!(u2.protocol, "mmsu");
        assert_eq!(u2.host, "::1");
        assert_eq!(u2.port, 1800);

        assert!(MmsUrl::parse("mmst:///nohost").is_err());

        let g = VlcGuid::generate();
        assert_eq!(g.data1, 0xbaba_c001);
        let formatted = g.to_string();
        assert!(formatted.starts_with("babac001-"));
        assert_eq!(formatted.len(), 36);
    }

    #[test]
    fn command_encode_and_parse_roundtrip() {
        let payload = [1u8, 2, 3, 4, 5]; // 5 bytes -> padded to 8
        let encoded = encode_mms_command(7, 0x05, 0x1122_3344, 0x5566_7788, &payload);
        assert_eq!(encoded.len(), MMS_CMD_HEADERSIZE + 8);
        assert_eq!(get_dw_le(&encoded, 4), MMS_CMD_SIGNATURE);
        assert_eq!(get_dw_le(&encoded, 12), MMS_PROTOCOL_MMS_TAG);
        assert_eq!(get_dw_le(&encoded, 20), 7);
        assert_eq!(get_dw_le(&encoded, 36), 0x0003_0005);

        let transport = Arc::new(MockTransport::new(vec![]));
        let mut access = MmsTuAccess::with_transport(MmsConfig::default(), transport);
        let (pkt_type, used) = access.mms_parse_command(&encoded).unwrap();
        assert_eq!(pkt_type, MMS_PACKET_CMD);
        assert_eq!(used, encoded.len());
        assert_eq!(access.sys.i_command, 0x05);

        // Bad signature rejected
        let mut corrupt = encoded.clone();
        corrupt[4] = 0x00;
        assert!(access.mms_parse_command(&corrupt).is_err());
    }

    #[test]
    fn packet_parse_and_block_padding() {
        let transport = Arc::new(MockTransport::new(vec![]));
        let mut access = MmsTuAccess::with_transport(MmsConfig::default(), transport);
        access.sys.i_packet_length = 10;

        // UDP timing packet
        let timing = make_data_packet(0, 0xff, &[0u8; 4]);
        let (t, used) = access.mms_parse_packet(&timing).unwrap();
        assert_eq!(t, MMS_PACKET_UDP_TIMING);
        assert_eq!(used, timing.len());

        // Header fragment + media fragment
        let hdr_pkt = make_data_packet(1, 0x02, b"HDR!");
        assert_eq!(access.mms_parse_packet(&hdr_pkt).unwrap().0, MMS_PACKET_HEADER);
        let media_pkt = make_data_packet(2, 0x04, b"ABCDE"); // 5 bytes < 10 packet_length
        assert_eq!(access.mms_parse_packet(&media_pkt).unwrap().0, MMS_PACKET_MEDIA);

        let mut eof = false;
        let b1 = access.block(&mut eof).unwrap();
        assert_eq!(b1.data, b"HDR!");
        assert!(!eof);

        let b2 = access.block(&mut eof).unwrap();
        assert_eq!(b2.data.len(), 10);
        assert_eq!(&b2.data[..5], b"ABCDE");
        assert_eq!(&b2.data[5..], &[0u8; 5]);
        assert_eq!(access.sys.i_position, 14);
    }

    #[test]
    fn full_handshake_control_and_seek() {
        let asf_hdr = make_minimal_asf_header(10, 16);

        // 0x01 response (48 bytes empty UTF16 counts)
        let cmd01 = make_server_cmd(0x01, &[0u8; 48]);
        // 0x02 response
        let cmd02 = make_server_cmd(0x02, &[]);
        // 0x06 response (64 bytes): status=1, flags=0x0100_0000 (pre-recorded), pkt_len=16, pkt_cnt=10, hdr_size
        let mut p06 = vec![0u8; 64];
        p06[0..4].copy_from_slice(&1u32.to_le_bytes());
        p06[12..16].copy_from_slice(&0x0100_0000u32.to_le_bytes());
        p06[44..48].copy_from_slice(&16u32.to_le_bytes());
        p06[48..52].copy_from_slice(&10u32.to_le_bytes());
        p06[60..64].copy_from_slice(&(asf_hdr.len() as u32).to_le_bytes());
        let cmd06 = make_server_cmd(0x06, &p06);

        let pkt_hdr = make_data_packet(0, 0x02, &asf_hdr);
        let cmd21 = make_server_cmd(0x21, &[]);
        let cmd05_start = make_server_cmd(0x05, &[]);
        let pkt_media_0 = make_data_packet(1, 0x04, &[0xAAu8; 16]);

        // Seek responses: 0x1e, 0x05, media packet
        let cmd1e_seek = make_server_cmd(0x1e, &[]);
        let cmd05_seek = make_server_cmd(0x05, &[]);
        let pkt_media_2 = make_data_packet(2, 0x04, &[0xBBu8; 16]);

        let mock = Arc::new(MockTransport::new(vec![
            cmd01,
            cmd02,
            cmd06,
            pkt_hdr,
            cmd21,
            cmd05_start,
            pkt_media_0,
            cmd1e_seek,
            cmd05_seek,
            pkt_media_2,
        ]));

        let mut access = MmsTuAccess::open(
            "mmst",
            "mmst://example.local:1755/video.wmv",
            MmsConfig::default(),
            mock.clone(),
        )
        .unwrap();

        assert_eq!(
            access.control(StreamQuery::CanSeek).unwrap(),
            StreamControlReply::Bool(true)
        );
        assert_eq!(
            access.control(StreamQuery::GetSize).unwrap(),
            StreamControlReply::Size((asf_hdr.len() as u64) + 10 * 16)
        );
        assert_eq!(
            access.control(StreamQuery::GetPtsDelay).unwrap(),
            StreamControlReply::PtsDelay(vlc_tick_from_ms(1_000))
        );
        assert_eq!(
            access.control(StreamQuery::GetPrivateIdState(1)).unwrap(),
            StreamControlReply::Bool(true)
        );

        let mut eof = false;
        let hdr_block = access.block(&mut eof).unwrap();
        assert_eq!(hdr_block.data, asf_hdr);

        let m0 = access.block(&mut eof).unwrap();
        assert_eq!(m0.data, vec![0xAAu8; 16]);

        // Seek into packet 2 with offset 4 -> emits remaining 12 bytes of packet 2
        let target = (asf_hdr.len() as u64) + 2 * 16 + 4;
        access.seek(target).unwrap();
        let m2 = access.block(&mut eof).unwrap();
        assert_eq!(m2.data, vec![0xBBu8; 12]);

        access.close();
        assert!(mock.closed.load(Ordering::SeqCst));
    }
}
