//! Pure-Rust port of `videolan/vlc` `src/stream_output/sap.c` (SAP announce handler).
//!
//! Upstream provenance:
//! - Source: `src/stream_output/sap.c`
//! - Copyright (C) 2002-2008 VLC authors and VideoLAN
//! - Authors: Clément Stenac <zorglub@videolan.org>, Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// SAP is always transmitted on UDP port 9875 (`IPPORT_SAP`).
pub const IPPORT_SAP: u16 = 9875;

/// Maximum SAP packet buffer size (`SAP_MAX_BUFFER`).
pub const SAP_MAX_BUFFER: usize = 65534;

/// Minimum SAP announce interval in seconds (`MIN_INTERVAL`).
pub const MIN_INTERVAL: u32 = 2;

/// Maximum SAP announce interval in seconds (`MAX_INTERVAL`).
pub const MAX_INTERVAL: u32 = 300;

/// Default SAP announce interval in seconds (mirrors `sap-interval` default).
pub const DEFAULT_SAP_INTERVAL: u32 = 5;

/// SAPv1 header flags: version 1 (`0x20`), announce (`T=0`), unencrypted (`E=0`), uncompressed (`C=0`).
pub const SAP_HEADER_V1_IPV4: u8 = 0x20;

/// SAPv1 IPv6 address flag (`A=1` bit `0x10`).
pub const SAP_HEADER_ADDR_IPV6: u8 = 0x10;

/// MIME payload type written into SAP packets before the SDP payload.
pub const SAP_PAYLOAD_TYPE_SDP: &str = "application/sdp";

/// Suffix bytes `[2..16]` for IPv6 SAP multicast addresses (`::2:7ffe`, RFC 3513 / RFC 2974).
const SAP_IPV6_SUFFIX: [u8; 14] = [
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0x7f, 0xfe,
];

/// Computes the per-session announce delay in VLC ticks (`vlc_tick_from_samples`).
///
/// Mirrors `vlc_tick_from_samples(addr->interval, addr->session_count)` in `RunThread`.
pub fn vlc_tick_from_samples(interval_sec: u32, session_count: usize) -> VlcTick {
    if session_count == 0 {
        return 0;
    }
    let total_ticks = vlc_tick_from_sec(i64::from(interval_sec));
    let count = i64::try_from(session_count).unwrap_or(i64::MAX);
    total_ticks / count
}

/// Clamps a configured SAP interval into `[MIN_INTERVAL, MAX_INTERVAL]`.
pub const fn clamp_sap_interval(interval_sec: u32) -> u32 {
    if interval_sec < MIN_INTERVAL {
        MIN_INTERVAL
    } else if interval_sec > MAX_INTERVAL {
        MAX_INTERVAL
    } else {
        interval_sec
    }
}

/// Resolves a destination string (IPv4/IPv6 literal, `host:port`, `[ipv6]:port`, or hostname)
/// into an [`IpAddr`], mirroring `vlc_getaddrinfo(dst, 0, NULL, &res)`.
pub fn resolve_dst_ip(dst: &str) -> VlcResult<IpAddr> {
    let trimmed = dst.trim();
    if trimmed.is_empty() {
        return Err(VlcError::InvalidArg(
            "No/invalid address specified for SAP announce".to_owned(),
        ));
    }

    if let Ok(ip) = trimmed.parse::<IpAddr>() {
        return Ok(ip);
    }

    if let Some(inner) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        if let Ok(ip6) = inner.parse::<Ipv6Addr>() {
            return Ok(IpAddr::V6(ip6));
        }
    }

    if let Ok(sock_addr) = trimmed.parse::<SocketAddr>() {
        return Ok(sock_addr.ip());
    }

    // Strip optional `%zone_id` for IPv6 literals if present.
    if let Some((host_part, _zone)) = trimmed.split_once('%') {
        if let Ok(ip6) = host_part.parse::<Ipv6Addr>() {
            return Ok(IpAddr::V6(ip6));
        }
    }

    let mut addrs = (trimmed, 0u16)
        .to_socket_addrs()
        .map_err(|e| VlcError::InvalidArg(format!("Failed to resolve SAP destination {trimmed:?}: {e}")))?;

    addrs
        .next()
        .map(|sa| sa.ip())
        .ok_or_else(|| VlcError::InvalidArg("No/invalid address specified for SAP announce".to_owned()))
}

/// Determines the SAP multicast group address automatically from a session destination IP.
///
/// Mirrors the `switch (addr.sa.sa_family)` block in `sout_AnnounceRegisterSDP`:
/// - IPv6 (RFC 3513): keeps scope (with flags zeroed) for multicast or uses global scope `ff0e::`,
///   and sets lower 112 bits to `::2:7ffe`.
/// - IPv4 (RFC 2365):
///   - `224.0.0.0/24`   -> `224.0.0.255`
///   - `239.255.0.0/16` -> `239.255.255.255`
///   - `239.192.0.0/14` -> `239.195.255.255`
///   - `239.0.0.0/8`    -> error (out-of-scope multicast address not supported by SAP)
///   - all other IPv4   -> `224.2.127.254`
pub fn sap_multicast_ip(dst_ip: IpAddr) -> VlcResult<IpAddr> {
    match dst_ip {
        IpAddr::V6(v6) => {
            let orig = v6.octets();
            let mut out = [0u8; 16];
            out[2..16].copy_from_slice(&SAP_IPV6_SUFFIX);
            if v6.is_multicast() {
                // Force flags to zero, preserve scope.
                out[0] = orig[0];
                out[1] = orig[1] & 0x0f;
            } else {
                // Unicast IPv6 - assume global scope.
                out[0] = 0xff;
                out[1] = 0x0e;
            }
            Ok(IpAddr::V6(Ipv6Addr::from(out)))
        }
        IpAddr::V4(v4) => {
            let ipv4 = u32::from(v4);
            let mapped = if (ipv4 & 0xffff_ff00) == 0xe000_0000 {
                // 224.0.0.0/24 => 224.0.0.255
                0xe000_00ff
            } else if (ipv4 & 0xffff_0000) == 0xefff_0000 {
                // 239.255.0.0/16 => 239.255.255.255
                0xefff_ffff
            } else if (ipv4 & 0xfffc_0000) == 0xefc0_0000 {
                // 239.192.0.0/14 => 239.195.255.255
                0xefc3_ffff
            } else if (ipv4 & 0xff00_0000) == 0xef00_0000 {
                return Err(VlcError::Unsupported(
                    "Out-of-scope multicast address not supported by SAP".to_owned(),
                ));
            } else {
                // Other addresses => 224.2.127.254
                0xe002_7ffe
            };
            Ok(IpAddr::V4(Ipv4Addr::from(mapped)))
        }
    }
}

/// Resolves a destination string and returns both its SAP multicast [`IpAddr`] and
/// numeric host string (equivalent to `vlc_getnameinfo(..., NI_NUMERICHOST)`).
pub fn sap_multicast_address(dst: &str) -> VlcResult<(IpAddr, String)> {
    let dst_ip = resolve_dst_ip(dst)?;
    let mcast_ip = sap_multicast_ip(dst_ip)?;
    let numeric = mcast_ip.to_string();
    Ok((mcast_ip, numeric))
}

/// Generates a 16-bit SAP message ID hash from the current clock (mirrors `(uint16_t)vlc_tick_now()`).
pub fn current_msg_id_hash() -> u16 {
    let micros = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_micros())
        .unwrap_or(0);
    (micros & 0xffff) as u16
}

/// Builds a complete SAPv1 announcement packet for `orig`, `msg_id_hash`, and `sdp`.
///
/// Packet layout (RFC 2974 / `sout_AnnounceRegisterSDP`):
/// - Byte 0: flags (`0x20` for IPv4, `0x30` for IPv6)
/// - Byte 1: authentication length (`0x00`)
/// - Bytes 2..4: 16-bit message ID hash
/// - Bytes 4..8 (IPv4) or 4..20 (IPv6): originating IP address
/// - `"application/sdp\0"`
/// - Raw SDP UTF-8 payload (without trailing NUL)
pub fn build_sap_packet(orig: IpAddr, msg_id_hash: u16, sdp: &str) -> VlcResult<Vec<u8>> {
    let addr_len = match orig {
        IpAddr::V4(_) => 4usize,
        IpAddr::V6(_) => 16usize,
    };
    let total_len = 4 + addr_len + SAP_PAYLOAD_TYPE_SDP.len() + 1 + sdp.len();
    if total_len > SAP_MAX_BUFFER {
        return Err(VlcError::InvalidArg(format!(
            "SAP packet size ({total_len} bytes) exceeds SAP_MAX_BUFFER ({SAP_MAX_BUFFER})"
        )));
    }

    let mut packet = Vec::with_capacity(total_len);
    let mut flags = SAP_HEADER_V1_IPV4;
    if matches!(orig, IpAddr::V6(_)) {
        flags |= SAP_HEADER_ADDR_IPV6;
    }

    packet.push(flags);
    packet.push(0x00); // No authentication length
    packet.extend_from_slice(&msg_id_hash.to_be_bytes());

    match orig {
        IpAddr::V4(v4) => packet.extend_from_slice(&v4.octets()),
        IpAddr::V6(v6) => packet.extend_from_slice(&v6.octets()),
    }

    packet.extend_from_slice(SAP_PAYLOAD_TYPE_SDP.as_bytes());
    packet.push(0x00);
    packet.extend_from_slice(sdp.as_bytes());

    Ok(packet)
}

/// Borrowed view over a parsed SAPv1 packet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SapPacketView<'a> {
    pub flags: u8,
    pub auth_len: u8,
    pub msg_id_hash: u16,
    pub orig: IpAddr,
    pub payload_type: &'a str,
    pub sdp: &'a str,
}

/// Parses an unencrypted, uncompressed SAPv1 packet produced by [`build_sap_packet`].
pub fn parse_sap_packet(packet: &[u8]) -> VlcResult<SapPacketView<'_>> {
    if packet.len() < 8 {
        return Err(VlcError::InvalidArg("SAP packet shorter than minimum header".to_owned()));
    }

    let flags = packet[0];
    let version = (flags >> 5) & 0x07;
    if version != 1 {
        return Err(VlcError::Unsupported(format!("Unsupported SAP version {version}")));
    }

    let is_ipv6 = (flags & SAP_HEADER_ADDR_IPV6) != 0;
    let auth_len = packet[1];
    let msg_id_hash = u16::from_be_bytes([packet[2], packet[3]]);

    let addr_len = if is_ipv6 { 16 } else { 4 };
    let auth_bytes = usize::from(auth_len) * 4;
    let header_end = 4 + addr_len + auth_bytes;
    if packet.len() < header_end {
        return Err(VlcError::InvalidArg("Truncated SAP origin/auth header".to_owned()));
    }

    let orig = if is_ipv6 {
        let mut octets = [0u8; 16];
        octets.copy_from_slice(&packet[4..20]);
        IpAddr::V6(Ipv6Addr::from(octets))
    } else {
        let mut octets = [0u8; 4];
        octets.copy_from_slice(&packet[4..8]);
        IpAddr::V4(Ipv4Addr::from(octets))
    };

    let rest = &packet[header_end..];
    let (payload_type, sdp_bytes) = if let Some(nul_pos) = rest.iter().position(|&b| b == 0) {
        let mime = std::str::from_utf8(&rest[..nul_pos])
            .map_err(|e| VlcError::InvalidArg(format!("Invalid SAP payload type UTF-8: {e}")))?;
        (mime, &rest[nul_pos + 1..])
    } else {
        // RFC 2974 allows omitting payload type when MIME defaults to application/sdp,
        // though sap.c always writes "application/sdp\0".
        (SAP_PAYLOAD_TYPE_SDP, rest)
    };

    let sdp = std::str::from_utf8(sdp_bytes)
        .map_err(|e| VlcError::InvalidArg(format!("Invalid SAP SDP UTF-8: {e}")))?;

    Ok(SapPacketView {
        flags,
        auth_len,
        msg_id_hash,
        orig,
        payload_type,
        sdp,
    })
}

/// Abstract datagram transport used by a SAP address announcer (`net_ConnectUDP` / `send`).
pub trait SapTransport: Send + Sync {
    /// Local originating IP address bound for this SAP group (`getsockname`).
    fn local_ip(&self) -> IpAddr;

    /// Sends a serialized SAP announcement datagram.
    fn send_packet(&self, data: &[u8]) -> VlcResult<usize>;
}

/// Factory for creating [`SapTransport`] instances (`AddressCreate`).
pub trait SapTransportFactory: Send + Sync {
    fn create(&self, group: IpAddr) -> VlcResult<Box<dyn SapTransport>>;
}

/// Production UDP datagram transport mirroring `net_ConnectUDP(obj, group, IPPORT_SAP, 255)`.
pub struct UdpSapTransport {
    socket: UdpSocket,
    orig: IpAddr,
}

impl UdpSapTransport {
    /// Opens and connects a UDP socket to `(group, IPPORT_SAP)` with multicast TTL/hops = 255.
    pub fn connect(group: IpAddr) -> VlcResult<Self> {
        let bind_addr: SocketAddr = match group {
            IpAddr::V4(_) => SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0),
            IpAddr::V6(_) => SocketAddr::new(IpAddr::V6(Ipv6Addr::UNSPECIFIED), 0),
        };
        let socket = UdpSocket::bind(bind_addr)
            .map_err(|e| VlcError::Io(format!("Unable to bind SAP UDP socket: {e}")))?;

        match group {
            IpAddr::V4(_) => {
                let _ = socket.set_multicast_ttl_v4(255);
            }
            IpAddr::V6(_) => {
                // `std::net::UdpSocket` does not expose `IPV6_MULTICAST_HOPS` directly in safe
                // `std`; fall back to `set_ttl(255)` (matching `udp_c.rs`).
                let _ = socket.set_ttl(255);
            }
        }

        socket
            .connect(SocketAddr::new(group, IPPORT_SAP))
            .map_err(|e| VlcError::Io(format!("Unable to connect SAP UDP socket to {group}: {e}")))?;

        let orig = socket
            .local_addr()
            .map(|sa| sa.ip())
            .unwrap_or_else(|_| match group {
                IpAddr::V4(_) => IpAddr::V4(Ipv4Addr::LOCALHOST),
                IpAddr::V6(_) => IpAddr::V6(Ipv6Addr::LOCALHOST),
            });

        Ok(Self { socket, orig })
    }
}

impl SapTransport for UdpSapTransport {
    fn local_ip(&self) -> IpAddr {
        self.orig
    }

    fn send_packet(&self, data: &[u8]) -> VlcResult<usize> {
        self.socket
            .send(data)
            .map_err(|e| VlcError::Io(format!("SAP UDP send failed: {e}")))
    }
}

/// Default [`SapTransportFactory`] using OS UDP sockets.
#[derive(Debug, Default, Copy, Clone)]
pub struct UdpSapTransportFactory;

impl SapTransportFactory for UdpSapTransportFactory {
    fn create(&self, group: IpAddr) -> VlcResult<Box<dyn SapTransport>> {
        Ok(Box::new(UdpSapTransport::connect(group)?))
    }
}

/// Descriptor returned by [`SapHandler::sout_announce_register_sdp`] and passed to
/// [`SapHandler::sout_announce_unregister`] (mirrors `session_descriptor_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionDescriptor {
    pub id: u64,
    pub group: String,
    pub data: Vec<u8>,
}

impl SessionDescriptor {
    /// Returns the length in bytes of the serialized SAP announcement packet.
    pub fn length(&self) -> usize {
        self.data.len()
    }
}

#[derive(Debug, Clone)]
struct SessionEntry {
    id: u64,
    data: Vec<u8>,
}

struct SapAddressInner {
    interval: u32,
    session_count: usize,
    sessions: Vec<SessionEntry>,
    generation: u64,
}

/// Per-multicast-group SAP announcer state (`sap_address_t`).
struct SapAddress {
    group: String,
    orig: IpAddr,
    state: Arc<(Mutex<SapAddressInner>, Condvar)>,
    transport: Arc<dyn SapTransport>,
    thread: Option<JoinHandle<()>>,
}

impl SapAddress {
    fn create(
        group: String,
        group_ip: IpAddr,
        interval: u32,
        factory: &dyn SapTransportFactory,
    ) -> VlcResult<Self> {
        let transport: Arc<dyn SapTransport> = Arc::from(factory.create(group_ip)?);
        let orig = transport.local_ip();
        let state = Arc::new((
            Mutex::new(SapAddressInner {
                interval: clamp_sap_interval(interval),
                session_count: 0,
                sessions: Vec::new(),
                generation: 0,
            }),
            Condvar::new(),
        ));

        Ok(Self {
            group,
            orig,
            state,
            transport,
            thread: None,
        })
    }
}

/// Background SAP announcer loop mirroring `RunThread` in `src/stream_output/sap.c`.
fn run_thread(state: Arc<(Mutex<SapAddressInner>, Condvar)>, transport: Arc<dyn SapTransport>) {
    let (lock, cvar) = &*state;
    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());

    while !guard.sessions.is_empty() {
        let iter_generation = guard.generation;
        let mut deadline = Instant::now();
        let mut idx = 0usize;

        while idx < guard.sessions.len() {
            if guard.generation != iter_generation || guard.sessions.is_empty() {
                break;
            }

            let session_count = guard.session_count.max(1);
            let interval = guard.interval.max(1);
            let packet = guard.sessions[idx].data.clone();
            idx += 1;

            let _ = transport.send_packet(&packet);

            let step_ticks = vlc_tick_from_samples(interval, session_count);
            let step_duration = Duration::from_micros(u64::try_from(step_ticks.max(0)).unwrap_or(0));
            deadline += step_duration;

            loop {
                if guard.generation != iter_generation || guard.sessions.is_empty() {
                    break;
                }
                let now = Instant::now();
                if now >= deadline {
                    break;
                }
                let remaining = deadline.saturating_duration_since(now);
                let (next_guard, wait_res) = cvar
                    .wait_timeout(guard, remaining)
                    .unwrap_or_else(|e| e.into_inner());
                guard = next_guard;
                if guard.generation != iter_generation || guard.sessions.is_empty() {
                    break;
                }
                if wait_res.timed_out() {
                    break;
                }
            }
        }
    }
}

/// Thread-safe SAP announce handler managing `sap_addrs` and background announce threads.
pub struct SapHandler {
    addrs: Mutex<Vec<SapAddress>>,
    factory: Arc<dyn SapTransportFactory>,
    interval: u32,
    next_id: AtomicU64,
}

impl Default for SapHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl SapHandler {
    /// Creates a new SAP handler using OS UDP sockets and `DEFAULT_SAP_INTERVAL`.
    pub fn new() -> Self {
        Self::with_factory(Arc::new(UdpSapTransportFactory), DEFAULT_SAP_INTERVAL)
    }

    /// Creates a SAP handler with a custom transport factory and announce interval (seconds).
    pub fn with_factory(factory: Arc<dyn SapTransportFactory>, interval: u32) -> Self {
        Self {
            addrs: Mutex::new(Vec::new()),
            factory,
            interval: clamp_sap_interval(interval),
            next_id: AtomicU64::new(1),
        }
    }

    /// Registers a new session with the announce handler using a pregenerated SDP.
    ///
    /// Mirrors `sout_AnnounceRegisterSDP(vlc_object_t *obj, const char *sdp, const char *dst)`.
    pub fn sout_announce_register_sdp(
        &self,
        sdp: &str,
        dst: &str,
    ) -> VlcResult<SessionDescriptor> {
        let (mcast_ip, group) = sap_multicast_address(dst)?;
        let mut addrs = self.addrs.lock().unwrap_or_else(|e| e.into_inner());

        let addr_idx = if let Some(idx) = addrs.iter().position(|a| a.group == group) {
            idx
        } else {
            let created = SapAddress::create(group.clone(), mcast_ip, self.interval, &*self.factory)?;
            addrs.push(created);
            addrs.len() - 1
        };

        let orig = addrs[addr_idx].orig;
        let msg_id_hash = current_msg_id_hash();
        let packet = build_sap_packet(orig, msg_id_hash, sdp)?;
        let session_id = self.next_id.fetch_add(1, Ordering::Relaxed);

        let session = SessionDescriptor {
            id: session_id,
            group,
            data: packet.clone(),
        };

        let was_first;
        {
            let addr = &addrs[addr_idx];
            let (lock, cvar) = &*addr.state;
            let mut inner = lock.lock().unwrap_or_else(|e| e.into_inner());
            was_first = inner.session_count == 0;
            inner.sessions.push(SessionEntry {
                id: session_id,
                data: packet,
            });
            inner.session_count += 1;
            inner.generation = inner.generation.wrapping_add(1);
            if !was_first {
                cvar.notify_all();
            }
        }

        if was_first {
            let state_clone = Arc::clone(&addrs[addr_idx].state);
            let transport_clone = Arc::clone(&addrs[addr_idx].transport);
            match thread::Builder::new()
                .name("vlc-sap".to_owned())
                .spawn(move || run_thread(state_clone, transport_clone))
            {
                Ok(handle) => {
                    addrs[addr_idx].thread = Some(handle);
                }
                Err(e) => {
                    // Roll back newly created address & session on spawn failure.
                    addrs.remove(addr_idx);
                    return Err(VlcError::Io(format!("Unable to spawn SAP announce thread: {e}")));
                }
            }
        }

        Ok(session)
    }

    /// Unregisters an existing SAP session and stops/joins the group thread if it was the last one.
    ///
    /// Mirrors `sout_AnnounceUnRegister(vlc_object_t *obj, session_descriptor_t *session)`.
    pub fn sout_announce_unregister(&self, session: SessionDescriptor) -> VlcResult<()> {
        let mut removed_addr: Option<SapAddress> = None;

        {
            let mut addrs = self.addrs.lock().unwrap_or_else(|e| e.into_inner());
            let addr_idx = addrs
                .iter()
                .position(|a| a.group == session.group)
                .ok_or_else(|| {
                    VlcError::NotFound(format!("SAP group {:?} not registered", session.group))
                })?;

            let is_empty = {
                let addr = &addrs[addr_idx];
                let (lock, cvar) = &*addr.state;
                let mut inner = lock.lock().unwrap_or_else(|e| e.into_inner());
                let pos = inner
                    .sessions
                    .iter()
                    .position(|s| s.id == session.id)
                    .ok_or_else(|| {
                        VlcError::NotFound(format!("SAP session {} not found", session.id))
                    })?;
                inner.sessions.remove(pos);
                inner.session_count = inner.session_count.saturating_sub(1);
                inner.generation = inner.generation.wrapping_add(1);
                cvar.notify_all();
                inner.sessions.is_empty()
            };

            if is_empty {
                removed_addr = Some(addrs.remove(addr_idx));
            }
        }

        if let Some(mut addr) = removed_addr {
            if let Some(handle) = addr.thread.take() {
                let _ = handle.join();
            }
        }

        Ok(())
    }

    /// Returns the number of active SAP multicast address groups currently tracked.
    pub fn active_group_count(&self) -> usize {
        self.addrs.lock().unwrap_or_else(|e| e.into_inner()).len()
    }
}

impl Drop for SapHandler {
    fn drop(&mut self) {
        let drained: Vec<SapAddress> = {
            let mut addrs = self.addrs.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *addrs)
        };

        for mut addr in drained {
            {
                let (lock, cvar) = &*addr.state;
                let mut inner = lock.lock().unwrap_or_else(|e| e.into_inner());
                inner.sessions.clear();
                inner.session_count = 0;
                inner.generation = inner.generation.wrapping_add(1);
                cvar.notify_all();
            }
            if let Some(handle) = addr.thread.take() {
                let _ = handle.join();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockSapTransport {
        orig: IpAddr,
        sent: Arc<Mutex<Vec<Vec<u8>>>>,
    }

    impl SapTransport for MockSapTransport {
        fn local_ip(&self) -> IpAddr {
            self.orig
        }

        fn send_packet(&self, data: &[u8]) -> VlcResult<usize> {
            self.sent
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(data.to_vec());
            Ok(data.len())
        }
    }

    struct MockSapFactory {
        orig: IpAddr,
        sent: Arc<Mutex<Vec<Vec<u8>>>>,
    }

    impl SapTransportFactory for MockSapFactory {
        fn create(&self, _group: IpAddr) -> VlcResult<Box<dyn SapTransport>> {
            Ok(Box::new(MockSapTransport {
                orig: self.orig,
                sent: Arc::clone(&self.sent),
            }))
        }
    }

    #[test]
    fn test_sap_multicast_ipv4_and_ipv6_scopes() {
        // IPv4 RFC 2365 mappings
        assert_eq!(
            sap_multicast_address("224.0.0.5").unwrap().1,
            "224.0.0.255"
        );
        assert_eq!(
            sap_multicast_address("239.255.1.2").unwrap().1,
            "239.255.255.255"
        );
        assert_eq!(
            sap_multicast_address("239.193.0.1").unwrap().1,
            "239.195.255.255"
        );
        assert!(sap_multicast_address("239.1.2.3").is_err());
        assert_eq!(
            sap_multicast_address("192.168.1.50").unwrap().1,
            "224.2.127.254"
        );

        // IPv6 RFC 3513 mappings: unicast -> global ff0e::2:7ffe; multicast clears flags & keeps scope
        assert_eq!(
            sap_multicast_address("2001:db8::1").unwrap().1,
            "ff0e::2:7ffe"
        );
        assert_eq!(
            sap_multicast_address("ff15::1234").unwrap().1,
            "ff05::2:7ffe"
        );
    }

    #[test]
    fn test_build_and_parse_sap_packet_v4_and_v6() {
        let sdp = "v=0\r\no=- 1 1 IN IP4 127.0.0.1\r\ns=Test\r\n";

        let orig_v4 = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 42));
        let pkt_v4 = build_sap_packet(orig_v4, 0x1234, sdp).unwrap();
        assert_eq!(pkt_v4[0], SAP_HEADER_V1_IPV4);
        assert_eq!(pkt_v4[1], 0);
        assert_eq!(&pkt_v4[2..4], &[0x12, 0x34]);
        assert_eq!(&pkt_v4[4..8], &[10, 0, 0, 42]);

        let parsed_v4 = parse_sap_packet(&pkt_v4).unwrap();
        assert_eq!(parsed_v4.orig, orig_v4);
        assert_eq!(parsed_v4.msg_id_hash, 0x1234);
        assert_eq!(parsed_v4.payload_type, SAP_PAYLOAD_TYPE_SDP);
        assert_eq!(parsed_v4.sdp, sdp);

        let orig_v6 = IpAddr::V6("2001:db8::99".parse().unwrap());
        let pkt_v6 = build_sap_packet(orig_v6, 0xabcd, sdp).unwrap();
        assert_eq!(pkt_v6[0], SAP_HEADER_V1_IPV4 | SAP_HEADER_ADDR_IPV6);

        let parsed_v6 = parse_sap_packet(&pkt_v6).unwrap();
        assert_eq!(parsed_v6.orig, orig_v6);
        assert_eq!(parsed_v6.msg_id_hash, 0xabcd);
        assert_eq!(parsed_v6.sdp, sdp);
    }

    #[test]
    fn test_sap_constants_and_sample_interval_ticks() {
        assert_eq!(IPPORT_SAP, 9875);
        assert_eq!(SAP_MAX_BUFFER, 65534);
        assert_eq!(MIN_INTERVAL, 2);
        assert_eq!(MAX_INTERVAL, 300);

        assert_eq!(vlc_tick_from_samples(10, 0), 0);
        assert_eq!(vlc_tick_from_samples(10, 2), 5 * CLOCK_FREQ);
        assert_eq!(clamp_sap_interval(0), MIN_INTERVAL);
        assert_eq!(clamp_sap_interval(600), MAX_INTERVAL);
        assert_eq!(clamp_sap_interval(15), 15);
    }

    #[test]
    fn test_register_and_unregister_lifecycle_fast() {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let factory = Arc::new(MockSapFactory {
            orig: IpAddr::V4(Ipv4Addr::new(192, 168, 1, 10)),
            sent: Arc::clone(&sent),
        });
        let handler = SapHandler::with_factory(factory, MIN_INTERVAL);

        let s1 = handler
            .sout_announce_register_sdp("v=0\r\ns=Stream1\r\n", "192.168.1.100")
            .unwrap();
        let s2 = handler
            .sout_announce_register_sdp("v=0\r\ns=Stream2\r\n", "192.168.1.101")
            .unwrap();
        assert_eq!(s1.group, "224.2.127.254");
        assert_eq!(s2.group, "224.2.127.254");
        assert_eq!(handler.active_group_count(), 1);

        handler.sout_announce_unregister(s1).unwrap();
        assert_eq!(handler.active_group_count(), 1);

        handler.sout_announce_unregister(s2).unwrap();
        assert_eq!(handler.active_group_count(), 0);
    }
}
