//! Pure-Rust port of `videolan/vlc` `modules/access/mms/mmstu.h`.
//!
//! Upstream source: `modules/access/mms/mmstu.h`
//! Copyright (C) 2001, 2002 VLC authors and VideoLAN
//! Authors: Laurent Aimar <fenrir@via.ecp.fr>
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use crate::prelude::*;

/// Match any MMS packet type (`MMS_PACKET_ANY`).
pub const MMS_PACKET_ANY: i32 = 0;
/// MMS command packet (`MMS_PACKET_CMD`).
pub const MMS_PACKET_CMD: i32 = 1;
/// MMS ASF header packet (`MMS_PACKET_HEADER`).
pub const MMS_PACKET_HEADER: i32 = 2;
/// MMS media data packet (`MMS_PACKET_MEDIA`).
pub const MMS_PACKET_MEDIA: i32 = 3;
/// MMS UDP timing packet (`MMS_PACKET_UDP_TIMING`).
pub const MMS_PACKET_UDP_TIMING: i32 = 4;

/// Size in bytes of the MMS command header (`MMS_CMD_HEADERSIZE`).
pub const MMS_CMD_HEADERSIZE: usize = 48;

/// Size in bytes of the internal TCP/UDP receive buffers (`MMS_BUFFER_SIZE`).
pub const MMS_BUFFER_SIZE: usize = 100_000;

/// Maximum numeric host string length (`NI_MAXNUMERICHOST` fallback bound).
pub const NI_MAXNUMERICHOST: usize = 32;

/// MMS packet kind corresponding to `MMS_PACKET_*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum MmsPacketType {
    #[default]
    Any = MMS_PACKET_ANY,
    Cmd = MMS_PACKET_CMD,
    Header = MMS_PACKET_HEADER,
    Media = MMS_PACKET_MEDIA,
    UdpTiming = MMS_PACKET_UDP_TIMING,
}

impl MmsPacketType {
    /// Convert a raw `MMS_PACKET_*` integer constant into [`MmsPacketType`].
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            MMS_PACKET_ANY => Some(Self::Any),
            MMS_PACKET_CMD => Some(Self::Cmd),
            MMS_PACKET_HEADER => Some(Self::Header),
            MMS_PACKET_MEDIA => Some(Self::Media),
            MMS_PACKET_UDP_TIMING => Some(Self::UdpTiming),
            _ => None,
        }
    }

    /// Return the raw `i32` constant for this packet type.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }
}

impl TryFrom<i32> for MmsPacketType {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        Self::from_raw(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown MMS packet type: {value}")))
    }
}

/// Transport protocol used by MMSTU (`i_proto`: `MMS_PROTO_TCP` / `MMS_PROTO_UDP`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum MmsProto {
    #[default]
    Auto = 0,
    Tcp = 1,
    Udp = 2,
}

impl MmsProto {
    /// Convert a raw protocol integer into [`MmsProto`].
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::Auto),
            1 => Some(Self::Tcp),
            2 => Some(Self::Udp),
            _ => None,
        }
    }
}

/// Pure-Rust representation of `vlc_guid_t` used for MMS client identification.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcGuid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl VlcGuid {
    /// Construct a GUID from raw fields.
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self { data1, data2, data3, data4 }
    }

    /// Encode the GUID in standard little-endian mixed-endian wire layout (16 bytes).
    pub fn to_le_bytes(self) -> [u8; 16] {
        let mut out = [0u8; 16];
        out[0..4].copy_from_slice(&self.data1.to_le_bytes());
        out[4..6].copy_from_slice(&self.data2.to_le_bytes());
        out[6..8].copy_from_slice(&self.data3.to_le_bytes());
        out[8..16].copy_from_slice(&self.data4);
        out
    }

    /// Decode a GUID from 16 wire bytes.
    pub fn from_le_bytes(bytes: [u8; 16]) -> Self {
        Self {
            data1: u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            data2: u16::from_le_bytes([bytes[4], bytes[5]]),
            data3: u16::from_le_bytes([bytes[6], bytes[7]]),
            data4: [
                bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14],
                bytes[15],
            ],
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

/// Pure-Rust representation of `vlc_url_t` for MMS stream URLs.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcUrl {
    pub psz_protocol: Option<String>,
    pub psz_username: Option<String>,
    pub psz_password: Option<String>,
    pub psz_host: Option<String>,
    pub i_port: u16,
    pub psz_path: Option<String>,
    pub psz_option: Option<String>,
    pub psz_buffer: Option<String>,
}

/// Per-stream entry inside [`AsfHeader`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AsfStreamInfo {
    pub i_cat: EsCategory,
    pub i_bitrate: u32,
    pub i_selected: i32,
}

/// Pure-Rust representation of `asf_header_t` referenced by `access_sys_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AsfHeader {
    pub i_file_size: u64,
    pub i_data_packets_count: u64,
    pub i_min_data_packet_size: u32,
    pub stream: [AsfStreamInfo; 128],
}

impl Default for AsfHeader {
    fn default() -> Self {
        Self {
            i_file_size: 0,
            i_data_packets_count: 0,
            i_min_data_packet_size: 0,
            stream: [AsfStreamInfo::default(); 128],
        }
    }
}

/// Keep-alive background state corresponding to `keep_alive` in `access_sys_t`.
#[derive(Default)]
pub struct KeepAliveState {
    pub thread: Option<JoinHandle<()>>,
    pub stop_signal: Arc<AtomicBool>,
}

impl KeepAliveState {
    /// Create a fresh inactive keep-alive state.
    pub fn new() -> Self {
        Self {
            thread: None,
            stop_signal: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Signal the keep-alive worker to stop.
    pub fn request_stop(&self) {
        self.stop_signal.store(true, Ordering::Release);
    }

    /// Check whether a stop has been requested.
    pub fn is_stop_requested(&self) -> bool {
        self.stop_signal.load(Ordering::Acquire)
    }
}

impl fmt::Debug for KeepAliveState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KeepAliveState")
            .field("has_thread", &self.thread.is_some())
            .field("stop_requested", &self.is_stop_requested())
            .finish()
    }
}

/// Pure-Rust port of `access_sys_t` from `modules/access/mms/mmstu.h`.
pub struct AccessSys {
    /// Transport protocol (`MMS_PROTO_TCP`, `MMS_PROTO_UDP`).
    pub i_proto: i32,
    /// TCP socket descriptor for communication with server (`-1` when closed).
    pub i_handle_tcp: i32,
    /// Optional UDP socket descriptor for server data (`-1` when closed).
    pub i_handle_udp: i32,
    /// Local bind address used by UDP (`sz_bind_addr[NI_MAXNUMERICHOST]`).
    pub sz_bind_addr: String,

    pub url: VlcUrl,
    pub i_position: u64,
    pub i_size: u64,

    pub asfh: AsfHeader,

    pub i_timeout: u32,

    /// Internal TCP receive staging buffer (`MMS_BUFFER_SIZE`).
    pub buffer_tcp: Vec<u8>,
    pub i_buffer_tcp: usize,

    /// Internal UDP receive staging buffer (`MMS_BUFFER_SIZE`).
    pub buffer_udp: Vec<u8>,
    pub i_buffer_udp: usize,

    /// Data necessary to send commands to the MMS server.
    pub guid: VlcGuid,
    pub i_command_level: i32,
    pub i_seq_num: i32,
    pub i_header_packet_id_type: u32,
    pub i_media_packet_id_type: u32,

    pub i_packet_seq_num: i32,

    /// Latest command read.
    pub p_cmd: Vec<u8>,
    pub i_cmd: usize,

    /// ASF header buffer allocated/populated by `mms_ReadPacket`.
    pub p_header: Vec<u8>,
    pub i_header: usize,

    /// Media packet buffer allocated/populated by `mms_ReadPacket`.
    pub p_media: Vec<u8>,
    pub i_media: usize,
    pub i_media_used: usize,

    /// Extracted command code from the latest server message.
    pub i_command: i32,

    /// Fields extracted from `0x06` command answer.
    pub i_flags_broadcast: u32,
    pub i_media_length: u32,
    pub i_packet_length: usize,
    pub i_packet_count: u32,
    pub i_max_bit_rate: u32,
    pub i_header_size: usize,

    /// Stream state flags.
    pub b_seekable: bool,
    pub b_eof: bool,

    pub lock_netwrite: Arc<Mutex<()>>,
    pub b_keep_alive: bool,
    pub keep_alive: KeepAliveState,
}

/// Alias matching the upstream C typedef name `access_sys_t`.
pub type AccessSysT = AccessSys;

impl Default for AccessSys {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for AccessSys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccessSys")
            .field("i_proto", &self.i_proto)
            .field("i_handle_tcp", &self.i_handle_tcp)
            .field("i_handle_udp", &self.i_handle_udp)
            .field("sz_bind_addr", &self.sz_bind_addr)
            .field("url", &self.url)
            .field("i_position", &self.i_position)
            .field("i_size", &self.i_size)
            .field("i_timeout", &self.i_timeout)
            .field("i_buffer_tcp", &self.i_buffer_tcp)
            .field("i_buffer_udp", &self.i_buffer_udp)
            .field("guid", &self.guid)
            .field("i_command_level", &self.i_command_level)
            .field("i_seq_num", &self.i_seq_num)
            .field("i_header_packet_id_type", &self.i_header_packet_id_type)
            .field("i_media_packet_id_type", &self.i_media_packet_id_type)
            .field("i_packet_seq_num", &self.i_packet_seq_num)
            .field("i_cmd", &self.i_cmd)
            .field("i_header", &self.i_header)
            .field("i_media", &self.i_media)
            .field("i_media_used", &self.i_media_used)
            .field("i_command", &self.i_command)
            .field("i_flags_broadcast", &self.i_flags_broadcast)
            .field("i_media_length", &self.i_media_length)
            .field("i_packet_length", &self.i_packet_length)
            .field("i_packet_count", &self.i_packet_count)
            .field("i_max_bit_rate", &self.i_max_bit_rate)
            .field("i_header_size", &self.i_header_size)
            .field("b_seekable", &self.b_seekable)
            .field("b_eof", &self.b_eof)
            .field("b_keep_alive", &self.b_keep_alive)
            .field("keep_alive", &self.keep_alive)
            .finish()
    }
}

impl AccessSys {
    /// Allocate and initialize an `AccessSys` state with closed sockets and
    /// `MMS_BUFFER_SIZE` TCP/UDP staging buffers.
    pub fn new() -> Self {
        Self {
            i_proto: MmsProto::Auto as i32,
            i_handle_tcp: -1,
            i_handle_udp: -1,
            sz_bind_addr: String::new(),
            url: VlcUrl::default(),
            i_position: 0,
            i_size: 0,
            asfh: AsfHeader::default(),
            i_timeout: 0,
            buffer_tcp: vec![0u8; MMS_BUFFER_SIZE],
            i_buffer_tcp: 0,
            buffer_udp: vec![0u8; MMS_BUFFER_SIZE],
            i_buffer_udp: 0,
            guid: VlcGuid::default(),
            i_command_level: 0,
            i_seq_num: 0,
            i_header_packet_id_type: 0,
            i_media_packet_id_type: 0,
            i_packet_seq_num: 0,
            p_cmd: Vec::new(),
            i_cmd: 0,
            p_header: Vec::new(),
            i_header: 0,
            p_media: Vec::new(),
            i_media: 0,
            i_media_used: 0,
            i_command: 0,
            i_flags_broadcast: 0,
            i_media_length: 0,
            i_packet_length: 0,
            i_packet_count: 0,
            i_max_bit_rate: 0,
            i_header_size: 0,
            b_seekable: false,
            b_eof: false,
            lock_netwrite: Arc::new(Mutex::new(())),
            b_keep_alive: false,
            keep_alive: KeepAliveState::new(),
        }
    }

    /// Return whether the TCP socket descriptor is open (`>= 0`).
    pub const fn is_tcp_open(&self) -> bool {
        self.i_handle_tcp >= 0
    }

    /// Return whether the UDP socket descriptor is open (`>= 0`).
    pub const fn is_udp_open(&self) -> bool {
        self.i_handle_udp >= 0
    }

    /// Increment and return the MMS command sequence number.
    pub fn next_seq_num(&mut self) -> i32 {
        let current = self.i_seq_num;
        self.i_seq_num = self.i_seq_num.wrapping_add(1);
        current
    }

    /// Set the UDP bind address, rejecting values exceeding `NI_MAXNUMERICHOST - 1`.
    pub fn set_bind_addr(&mut self, addr: &str) -> VlcResult<()> {
        if addr.len() >= NI_MAXNUMERICHOST {
            return Err(VlcError::InvalidArg(format!(
                "bind address exceeds NI_MAXNUMERICHOST ({NI_MAXNUMERICHOST}): {}",
                addr.len()
            )));
        }
        self.sz_bind_addr.clear();
        self.sz_bind_addr.push_str(addr);
        Ok(())
    }

    /// Append bytes into the TCP staging buffer, failing if capacity (`MMS_BUFFER_SIZE`)
    /// would be exceeded.
    pub fn push_tcp_bytes(&mut self, data: &[u8]) -> VlcResult<()> {
        let end = self
            .i_buffer_tcp
            .checked_add(data.len())
            .ok_or_else(|| VlcError::InvalidArg("tcp buffer length overflow".into()))?;
        if end > self.buffer_tcp.len() {
            return Err(VlcError::Io(format!(
                "tcp buffer overflow: {end} > {}",
                self.buffer_tcp.len()
            )));
        }
        self.buffer_tcp[self.i_buffer_tcp..end].copy_from_slice(data);
        self.i_buffer_tcp = end;
        Ok(())
    }

    /// Consume `count` leading bytes from the TCP staging buffer, shifting any
    /// remaining buffered bytes to index 0.
    pub fn consume_tcp_bytes(&mut self, count: usize) -> VlcResult<()> {
        if count > self.i_buffer_tcp {
            return Err(VlcError::InvalidArg(format!(
                "cannot consume {count} TCP bytes when only {} buffered",
                self.i_buffer_tcp
            )));
        }
        let rem = self.i_buffer_tcp - count;
        if rem > 0 && count > 0 {
            self.buffer_tcp.copy_within(count..self.i_buffer_tcp, 0);
        }
        self.i_buffer_tcp = rem;
        Ok(())
    }

    /// Consume `count` leading bytes from the UDP staging buffer, shifting any
    /// remaining buffered bytes to index 0.
    pub fn consume_udp_bytes(&mut self, count: usize) -> VlcResult<()> {
        if count > self.i_buffer_udp {
            return Err(VlcError::InvalidArg(format!(
                "cannot consume {count} UDP bytes when only {} buffered",
                self.i_buffer_udp
            )));
        }
        let rem = self.i_buffer_udp - count;
        if rem > 0 && count > 0 {
            self.buffer_udp.copy_within(count..self.i_buffer_udp, 0);
        }
        self.i_buffer_udp = rem;
        Ok(())
    }

    /// Slice of unread media bytes currently staged in `p_media`.
    pub fn remaining_media(&self) -> &[u8] {
        let valid_end = self.i_media.min(self.p_media.len());
        let start = self.i_media_used.min(valid_end);
        &self.p_media[start..valid_end]
    }

    /// Mark `count` bytes of staged media data as consumed.
    pub fn advance_media_used(&mut self, count: usize) -> VlcResult<()> {
        let valid_end = self.i_media.min(self.p_media.len());
        let next = self
            .i_media_used
            .checked_add(count)
            .ok_or_else(|| VlcError::InvalidArg("media offset overflow".into()))?;
        if next > valid_end {
            return Err(VlcError::InvalidArg(format!(
                "media read past end: {next} > {valid_end}"
            )));
        }
        self.i_media_used = next;
        Ok(())
    }

    /// Reset the media packet cursors without freeing the underlying allocation.
    pub fn reset_media(&mut self) {
        self.i_media = 0;
        self.i_media_used = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_packet_type_mapping() {
        assert_eq!(MMS_PACKET_ANY, 0);
        assert_eq!(MMS_PACKET_CMD, 1);
        assert_eq!(MMS_PACKET_HEADER, 2);
        assert_eq!(MMS_PACKET_MEDIA, 3);
        assert_eq!(MMS_PACKET_UDP_TIMING, 4);
        assert_eq!(MMS_CMD_HEADERSIZE, 48);
        assert_eq!(MMS_BUFFER_SIZE, 100_000);

        assert_eq!(MmsPacketType::try_from(0), Ok(MmsPacketType::Any));
        assert_eq!(MmsPacketType::try_from(4), Ok(MmsPacketType::UdpTiming));
        assert!(MmsPacketType::try_from(99).is_err());
    }

    #[test]
    fn guid_roundtrip_and_formatting() {
        let guid = VlcGuid::new(
            0x7c01_2345,
            0xabcd,
            0xef01,
            [0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde, 0xf0],
        );
        let wire = guid.to_le_bytes();
        assert_eq!(VlcGuid::from_le_bytes(wire), guid);
        assert_eq!(
            guid.to_string(),
            "7c012345-abcd-ef01-1234-56789abcdef0"
        );
    }

    #[test]
    fn access_sys_tcp_buffer_and_bind_addr() {
        let mut sys = AccessSys::new();
        assert!(!sys.is_tcp_open());
        assert!(!sys.is_udp_open());
        assert_eq!(sys.buffer_tcp.len(), MMS_BUFFER_SIZE);
        assert_eq!(sys.buffer_udp.len(), MMS_BUFFER_SIZE);

        sys.set_bind_addr("127.0.0.1").expect("valid IPv4 bind addr");
        assert_eq!(sys.sz_bind_addr, "127.0.0.1");
        assert!(sys.set_bind_addr(&"x".repeat(NI_MAXNUMERICHOST)).is_err());

        sys.push_tcp_bytes(b"hello-mms").expect("push fits");
        assert_eq!(sys.i_buffer_tcp, 9);
        sys.consume_tcp_bytes(6).expect("consume prefix");
        assert_eq!(sys.i_buffer_tcp, 3);
        assert_eq!(&sys.buffer_tcp[..sys.i_buffer_tcp], b"mms");
        assert!(sys.consume_tcp_bytes(4).is_err());
    }

    #[test]
    fn access_sys_media_cursor_and_keep_alive() {
        let mut sys = AccessSys::new();
        sys.p_media = vec![10, 20, 30, 40];
        sys.i_media = 4;
        assert_eq!(sys.remaining_media(), &[10, 20, 30, 40]);

        sys.advance_media_used(2).expect("advance within bounds");
        assert_eq!(sys.remaining_media(), &[30, 40]);
        assert!(sys.advance_media_used(3).is_err());

        sys.reset_media();
        assert!(sys.remaining_media().is_empty());

        assert_eq!(sys.next_seq_num(), 0);
        assert_eq!(sys.next_seq_num(), 1);
        assert!(!sys.keep_alive.is_stop_requested());
        sys.keep_alive.request_stop();
        assert!(sys.keep_alive.is_stop_requested());
    }
}
