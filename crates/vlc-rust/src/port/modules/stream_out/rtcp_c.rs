//! Pure-Rust port of `videolan/vlc` `modules/stream_out/rtcp.c`.
//!
//! Original upstream file: `modules/stream_out/rtcp.c` (RTCP stream output support).
//! Copyright © 2007 Rémi Denis-Courmont, VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), consistent with upstream `videolan/vlc`.

use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// RTCP protocol version (RFC 3550).
pub const RTCP_VERSION: u8 = 2;

/// RTCP Sender Report (SR) payload type (`200`).
pub const RTCP_PT_SR: u8 = 200;

/// RTCP Source Description (SDES) payload type (`202`).
pub const RTCP_PT_SDES: u8 = 202;

/// RTCP Goodbye (BYE) payload type (`203`).
pub const RTCP_PT_BYE: u8 = 203;

/// RTCP SDES CNAME item type (`1`).
pub const RTCP_SDES_CNAME: u8 = 1;

/// RTCP SDES TOOL item type (`6`).
pub const RTCP_SDES_TOOL: u8 = 6;

/// Size of an RTCP Sender Report packet without reception report blocks (28 bytes).
pub const RTCP_SR_LEN: usize = 28;

/// Size of an RTCP BYE packet with one SSRC (8 bytes).
pub const RTCP_BYE_LEN: usize = 8;

/// Minimum valid RTP header length required to extract timestamp and SSRC (12 bytes).
pub const RTP_MIN_HEADER_LEN: usize = 12;

/// Maximum RTCP compound packet buffer size matching upstream `28 + 8 + (2 * 257) + 8`.
pub const RTCP_MAX_PAYLOAD_SIZE: usize = 28 + 8 + (2 * 257) + 8;

/// Bandwidth rate-limit divisor corresponding to 1.25% (`1 / 80`) of RTP bytes sent.
pub const RTCP_RATE_LIMIT_DIVISOR: usize = 80;

/// Minimum interval between consecutive RTCP Sender Reports in seconds.
pub const RTCP_MIN_INTERVAL_SECS: u64 = 5;

/// Seconds between the NTP epoch (1900-01-01) and the Unix epoch (1970-01-01).
pub const NTP_UNIX_EPOCH_OFFSET: u64 = 2_208_988_800;

/// Default SDES `TOOL` identification string (parallels `PACKAGE_STRING`).
pub const DEFAULT_TOOL_STRING: &str = concat!("MediaStrike-VLC/", env!("CARGO_PKG_VERSION"));

/// Transport abstraction for sending assembled RTCP compound packets.
pub trait RtcpTransport {
    /// Sends `data` as a single RTCP datagram and returns the number of bytes sent.
    fn send_packet(&mut self, data: &[u8]) -> VlcResult<usize>;
}

impl RtcpTransport for UdpSocket {
    fn send_packet(&mut self, data: &[u8]) -> VlcResult<usize> {
        self.send(data).map_err(|e| VlcError::Io(e.to_string()))
    }
}

/// Converts a Unix timestamp `(secs, nanos)` into a 64-bit NTP timestamp in host byte order.
pub const fn ntp_time_from_unix(secs: u64, nanos: u32) -> u64 {
    let ntp_secs = secs.saturating_add(NTP_UNIX_EPOCH_OFFSET);
    let ntp_frac = ((nanos as u64) << 32) / 1_000_000_000;
    (ntp_secs << 32) | ntp_frac
}

/// Returns the current wall-clock time as a 64-bit NTP timestamp (`vlc_ntp_time`).
pub fn vlc_ntp_time() -> u64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => ntp_time_from_unix(d.as_secs(), d.subsec_nanos()),
        Err(_) => ntp_time_from_unix(0, 0),
    }
}

/// Strips a trailing IPv6 zone/scope suffix (`%...`) from a numeric host string.
pub fn strip_ipv6_scope_id(addr: &str) -> &str {
    addr.split('%').next().unwrap_or(addr)
}

/// RTCP compound packet sender (`rtcp_sender_t`).
///
/// Mirrors the upstream `modules/stream_out/rtcp.c` single-sender design:
/// - Always sends compound `SR + SDES` packets while active (and `SR + SDES + BYE` on close).
/// - Enforces both a 1.25% byte-rate cap (`counter / 80 >= length`) and a 5-second minimum interval.
#[derive(Debug)]
pub struct RtcpSender<T: RtcpTransport = UdpSocket> {
    length: usize,
    payload: [u8; RTCP_MAX_PAYLOAD_SIZE],
    transport: T,
    packets: u32,
    bytes: u32,
    counter: usize,
}

impl<T: RtcpTransport> RtcpSender<T> {
    /// Initializes an `RtcpSender` with an already-configured transport, CNAME, tool string,
    /// and initial 64-bit NTP timestamp.
    pub fn open_with_transport(
        transport: T,
        cname_raw: &str,
        tool_raw: &str,
        now_ntp: u64,
    ) -> VlcResult<Self> {
        let mut payload = [0u8; RTCP_MAX_PAYLOAD_SIZE];
        let cname = strip_ipv6_scope_id(cname_raw).as_bytes();

        // Sender Report (28 bytes).
        payload[0] = RTCP_VERSION << 6; // V = 2, P = 0, RC = 0
        payload[1] = RTCP_PT_SR;
        payload[2..4].copy_from_slice(&6u16.to_be_bytes()); // length = 6 (7 32-bit words)
        // [4..8] SSRC unknown yet (zeroed).
        payload[8..16].copy_from_slice(&now_ntp.to_be_bytes());
        // [16..28] RTP timestamp and counters (zeroed).

        // Source Description (SDES).
        let sdes_start = RTCP_SR_LEN;
        payload[sdes_start] = (RTCP_VERSION << 6) | 1; // V = 2, P = 0, SC = 1
        payload[sdes_start + 1] = RTCP_PT_SDES;
        // [sdes_start + 2..sdes_start + 4] length filled after padding.
        // [sdes_start + 4..sdes_start + 8] SSRC unknown yet (zeroed).
        let mut pos = sdes_start + 8;

        // Reserve room for trailing BYE packet (8 bytes) on CloseRTCP.
        let max_sdes_end = RTCP_MAX_PAYLOAD_SIZE - RTCP_BYE_LEN;

        // SDES CNAME (mandatory).
        let cname_len = cname.len().min(u8::MAX as usize);
        if pos + 2 + cname_len > max_sdes_end {
            return Err(VlcError::InvalidArg(
                "RTCP SDES CNAME exceeds compound payload capacity".into(),
            ));
        }
        payload[pos] = RTCP_SDES_CNAME;
        payload[pos + 1] = cname_len as u8;
        payload[pos + 2..pos + 2 + cname_len].copy_from_slice(&cname[..cname_len]);
        pos += 2 + cname_len;

        // SDES TOOL.
        let tool_bytes = tool_raw.as_bytes();
        let tool_len = tool_bytes.len().min(u8::MAX as usize);
        if pos + 2 + tool_len > max_sdes_end {
            return Err(VlcError::InvalidArg(
                "RTCP SDES TOOL exceeds compound payload capacity".into(),
            ));
        }
        payload[pos] = RTCP_SDES_TOOL;
        payload[pos + 1] = tool_len as u8;
        payload[pos + 2..pos + 2 + tool_len].copy_from_slice(&tool_bytes[..tool_len]);
        pos += 2 + tool_len;

        // 32-bit alignment padding.
        while (pos - sdes_start) & 3 != 0 {
            if pos >= max_sdes_end {
                return Err(VlcError::InvalidArg(
                    "RTCP SDES padding exceeds compound payload capacity".into(),
                ));
            }
            payload[pos] = 0;
            pos += 1;
        }

        let sdes_len_words = ((pos - sdes_start - 1) >> 2) as u16;
        payload[sdes_start + 2..sdes_start + 4].copy_from_slice(&sdes_len_words.to_be_bytes());

        Ok(Self {
            length: pos,
            payload,
            transport,
            packets: 0,
            bytes: 0,
            counter: 0,
        })
    }

    /// Returns the assembled active RTCP `SR + SDES` packet length in bytes.
    pub fn length(&self) -> usize {
        self.length
    }

    /// Returns a read-only view of the current RTCP compound packet buffer.
    pub fn payload(&self) -> &[u8] {
        &self.payload[..self.length]
    }

    /// Returns total RTP packets accounted for since creation.
    pub fn packets(&self) -> u32 {
        self.packets
    }

    /// Returns total RTP bytes accounted for since creation (32-bit wrapping per RFC 3550).
    pub fn bytes(&self) -> u32 {
        self.bytes
    }

    /// Returns RTP bytes accumulated since the last successfully transmitted RTCP packet.
    pub fn counter(&self) -> usize {
        self.counter
    }

    /// Returns a shared reference to the underlying transport.
    pub fn transport(&self) -> &T {
        &self.transport
    }

    /// Returns a mutable reference to the underlying transport.
    pub fn transport_mut(&mut self) -> &mut T {
        &mut self.transport
    }

    /// Updates sender statistics for an outgoing RTP frame and transmits an RTCP `SR + SDES`
    /// packet when both bandwidth (1.25%) and 5-second interval thresholds are satisfied.
    ///
    /// Returns `Ok(true)` if an RTCP packet was transmitted, `Ok(false)` if suppressed.
    pub fn send_frame_at(&mut self, rtp: &VlcFrame, now_ntp: u64) -> VlcResult<bool> {
        self.send_packet_at(&rtp.data, now_ntp)
    }

    /// Updates sender statistics for an outgoing raw RTP packet slice and transmits an RTCP
    /// `SR + SDES` packet at timestamp `now_ntp` when rate limits allow.
    pub fn send_packet_at(&mut self, rtp_data: &[u8], now_ntp: u64) -> VlcResult<bool> {
        if rtp_data.len() < RTP_MIN_HEADER_LEN {
            return Ok(false);
        }

        // Update statistics.
        self.packets = self.packets.wrapping_add(1);
        self.bytes = self.bytes.wrapping_add(rtp_data.len() as u32);
        self.counter = self.counter.saturating_add(rtp_data.len());

        // 1.25% rate limit.
        if (self.counter / RTCP_RATE_LIMIT_DIVISOR) < self.length {
            return Ok(false);
        }

        // Last RTCP SR send time (upper 32-bit integer seconds of NTP timestamp).
        let last_secs =
            u32::from_be_bytes([self.payload[8], self.payload[9], self.payload[10], self.payload[11]])
                as u64;
        let now_secs = now_ntp >> 32;
        if now_secs < last_secs.saturating_add(RTCP_MIN_INTERVAL_SECS) {
            return Ok(false);
        }

        // Populate SR SSRC, NTP time, RTP timestamp, packet/octet counters, and SDES SSRC.
        self.payload[4..8].copy_from_slice(&rtp_data[8..12]);
        self.payload[8..16].copy_from_slice(&now_ntp.to_be_bytes());
        self.payload[16..20].copy_from_slice(&rtp_data[4..8]);
        self.payload[20..24].copy_from_slice(&self.packets.to_be_bytes());
        self.payload[24..28].copy_from_slice(&self.bytes.to_be_bytes());
        self.payload[RTCP_SR_LEN + 4..RTCP_SR_LEN + 8].copy_from_slice(&rtp_data[8..12]);

        let sent = self.transport.send_packet(&self.payload[..self.length])?;
        if sent == self.length {
            self.counter = 0;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Equivalent to `SendRTCP(rtcp, rtp)` using the live wall-clock NTP timestamp.
    pub fn send_frame(&mut self, rtp: &VlcFrame) -> VlcResult<bool> {
        self.send_frame_at(rtp, vlc_ntp_time())
    }

    /// Appends an RTCP BYE packet with the current SSRC, updates the SR NTP timestamp to
    /// `now_ntp`, and transmits the final compound `SR + SDES + BYE` packet.
    pub fn close_at(mut self, now_ntp: u64) -> VlcResult<()> {
        if self.length + RTCP_BYE_LEN > RTCP_MAX_PAYLOAD_SIZE {
            return Err(VlcError::InvalidArg(
                "RTCP compound payload overflow appending BYE packet".into(),
            ));
        }

        // Update the Sender Report NTP timestamp.
        self.payload[8..16].copy_from_slice(&now_ntp.to_be_bytes());

        // Append BYE packet.
        let bye_start = self.length;
        self.payload[bye_start] = (RTCP_VERSION << 6) | 1; // V = 2, P = 0, SC = 1
        self.payload[bye_start + 1] = RTCP_PT_BYE;
        self.payload[bye_start + 2..bye_start + 4].copy_from_slice(&1u16.to_be_bytes());
        let ssrc = [
            self.payload[4],
            self.payload[5],
            self.payload[6],
            self.payload[7],
        ];
        self.payload[bye_start + 4..bye_start + 8].copy_from_slice(&ssrc);
        self.length += RTCP_BYE_LEN;

        // Send immediately without bandwidth throttling.
        let _ = self.transport.send_packet(&self.payload[..self.length])?;
        Ok(())
    }

    /// Equivalent to `CloseRTCP(rtcp)` using the live wall-clock NTP timestamp.
    pub fn close(self) -> VlcResult<()> {
        self.close_at(vlc_ntp_time())
    }
}

/// Opens an RTCP sender bound to `rtp_socket` (`OpenRTCP`).
///
/// - When `mux` is `true`, duplicates `rtp_socket` via `try_clone()` for RTP/RTCP multiplexing.
/// - When `mux` is `false`, opens a datagram socket on `(local_port + 1)` connected to
///   `(peer_port + 1)` and copies IPv4 multicast TTL when applicable.
pub fn open_rtcp(rtp_socket: &UdpSocket, mux: bool) -> VlcResult<RtcpSender<UdpSocket>> {
    let local_addr = rtp_socket
        .local_addr()
        .map_err(|e| VlcError::Io(format!("failed to query RTP local address: {e}")))?;

    let rtcp_socket = if mux {
        rtp_socket
            .try_clone()
            .map_err(|e| VlcError::Io(format!("failed to duplicate RTP socket for RTCP mux: {e}")))?
    } else {
        let peer_addr = rtp_socket
            .peer_addr()
            .map_err(|e| VlcError::Io(format!("failed to query RTP peer address: {e}")))?;

        let sport = local_addr
            .port()
            .checked_add(1)
            .ok_or_else(|| VlcError::InvalidArg("RTP local port overflow for RTCP".into()))?;
        let dport = peer_addr
            .port()
            .checked_add(1)
            .ok_or_else(|| VlcError::InvalidArg("RTP peer port overflow for RTCP".into()))?;

        let bind_addr = SocketAddr::new(local_addr.ip(), sport);
        let target_addr = SocketAddr::new(peer_addr.ip(), dport);

        let sock = UdpSocket::bind(bind_addr)
            .map_err(|e| VlcError::Io(format!("failed to bind RTCP socket {bind_addr}: {e}")))?;
        sock.connect(target_addr)
            .map_err(|e| VlcError::Io(format!("failed to connect RTCP socket {target_addr}: {e}")))?;

        if matches!(local_addr.ip(), IpAddr::V4(_)) {
            if let Ok(ttl) = rtp_socket.multicast_ttl_v4() {
                let _ = sock.set_multicast_ttl_v4(ttl);
            }
        }
        sock
    };

    let cname = local_addr.ip().to_string();
    RtcpSender::open_with_transport(rtcp_socket, &cname, DEFAULT_TOOL_STRING, vlc_ntp_time())
}

/// Closes an optional RTCP sender, sending the final BYE packet (`CloseRTCP`).
pub fn close_rtcp<T: RtcpTransport>(rtcp: Option<RtcpSender<T>>) {
    if let Some(sender) = rtcp {
        let _ = sender.close();
    }
}

/// Feeds an outgoing RTP frame to an optional RTCP sender (`SendRTCP`).
pub fn send_rtcp<T: RtcpTransport>(rtcp: Option<&mut RtcpSender<T>>, rtp: &VlcFrame) {
    if let Some(sender) = rtcp {
        let _ = sender.send_frame(rtp);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    #[derive(Default)]
    struct MockTransport {
        sent: Vec<Vec<u8>>,
    }

    impl RtcpTransport for MockTransport {
        fn send_packet(&mut self, data: &[u8]) -> VlcResult<usize> {
            self.sent.push(data.to_vec());
            Ok(data.len())
        }
    }

    struct SharedTransport(Rc<RefCell<Vec<Vec<u8>>>>);

    impl RtcpTransport for SharedTransport {
        fn send_packet(&mut self, data: &[u8]) -> VlcResult<usize> {
            self.0.borrow_mut().push(data.to_vec());
            Ok(data.len())
        }
    }

    fn make_rtp_frame(len: usize, ts: u32, ssrc: u32) -> VlcFrame {
        let mut data = vec![0u8; len];
        if len >= 12 {
            data[0] = 0x80;
            data[1] = 96;
            data[4..8].copy_from_slice(&ts.to_be_bytes());
            data[8..12].copy_from_slice(&ssrc.to_be_bytes());
        }
        VlcFrame::new(data)
    }

    #[test]
    fn open_builds_aligned_sr_and_sdes_and_strips_ipv6_scope() {
        let t0 = ntp_time_from_unix(1_000, 0);
        let sender = RtcpSender::open_with_transport(
            MockTransport::default(),
            "fe80::1%eth0",
            "MediaStrike-Test",
            t0,
        )
        .expect("open_with_transport should succeed");

        let pkt = sender.payload();
        assert_eq!(pkt.len() % 4, 0);
        assert_eq!(pkt[0], 0x80);
        assert_eq!(pkt[1], RTCP_PT_SR);
        assert_eq!(u16::from_be_bytes([pkt[2], pkt[3]]), 6);
        assert_eq!(u64::from_be_bytes(pkt[8..16].try_into().unwrap()), t0);

        assert_eq!(pkt[28], 0x81);
        assert_eq!(pkt[29], RTCP_PT_SDES);
        let sdes_words_minus_one = u16::from_be_bytes([pkt[30], pkt[31]]) as usize;
        assert_eq!((sdes_words_minus_one + 1) * 4, pkt.len() - RTCP_SR_LEN);

        assert_eq!(pkt[36], RTCP_SDES_CNAME);
        let cname_len = pkt[37] as usize;
        assert_eq!(&pkt[38..38 + cname_len], b"fe80::1");
    }

    #[test]
    fn rate_limit_and_five_second_interval_are_enforced() {
        let t0 = ntp_time_from_unix(10_000, 0);
        let mut sender = RtcpSender::open_with_transport(
            MockTransport::default(),
            "127.0.0.1",
            "TestTool",
            t0,
        )
        .unwrap();

        let short = make_rtp_frame(8, 100, 0xDEAD_BEEF);
        assert!(!sender.send_frame_at(&short, t0 + (10 << 32)).unwrap());
        assert_eq!(sender.packets(), 0);
        assert_eq!(sender.bytes(), 0);

        let big_rtp = make_rtp_frame(8_000, 0x1122_3344, 0xCAFE_BABE);
        assert!(!sender.send_frame_at(&big_rtp, t0 + (4 << 32)).unwrap());
        assert_eq!(sender.packets(), 1);
        assert_eq!(sender.bytes(), 8_000);
        assert!(sender.transport().sent.is_empty());

        let rtp2 = make_rtp_frame(1_000, 0x5566_7788, 0xCAFE_BABE);
        let t1 = t0 + (5 << 32);
        assert!(sender.send_frame_at(&rtp2, t1).unwrap());
        assert_eq!(sender.counter(), 0);
        assert_eq!(sender.packets(), 2);
        assert_eq!(sender.bytes(), 9_000);
        assert_eq!(sender.transport().sent.len(), 1);

        let sent = &sender.transport().sent[0];
        assert_eq!(&sent[4..8], &0xCAFE_BABEu32.to_be_bytes());
        assert_eq!(&sent[16..20], &0x5566_7788u32.to_be_bytes());
        assert_eq!(&sent[20..24], &2u32.to_be_bytes());
        assert_eq!(&sent[24..28], &9_000u32.to_be_bytes());
        assert_eq!(&sent[32..36], &0xCAFE_BABEu32.to_be_bytes());
    }

    #[test]
    fn close_transmits_bye_packet_unthrottled() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let t0 = ntp_time_from_unix(500, 0);
        let mut sender = RtcpSender::open_with_transport(
            SharedTransport(Rc::clone(&log)),
            "192.0.2.5",
            "MediaStrike",
            t0,
        )
        .unwrap();
        let base_len = sender.length();

        let rtp = make_rtp_frame(10_000, 99, 0x0A0B_0C0D);
        assert!(sender.send_frame_at(&rtp, t0 + (5 << 32)).unwrap());

        let t_close = t0 + (6 << 32);
        sender.close_at(t_close).unwrap();

        let packets = log.borrow();
        assert_eq!(packets.len(), 2);
        let bye_compound = &packets[1];
        assert_eq!(bye_compound.len(), base_len + RTCP_BYE_LEN);
        assert_eq!(
            u64::from_be_bytes(bye_compound[8..16].try_into().unwrap()),
            t_close
        );

        let bye = &bye_compound[base_len..];
        assert_eq!(bye[0], 0x81);
        assert_eq!(bye[1], RTCP_PT_BYE);
        assert_eq!(u16::from_be_bytes([bye[2], bye[3]]), 1);
        assert_eq!(&bye[4..8], &0x0A0B_0C0Du32.to_be_bytes());
    }

    #[test]
    fn ntp_conversion_matches_rfc_epoch_offset() {
        let ntp0 = ntp_time_from_unix(0, 0);
        assert_eq!(ntp0 >> 32, NTP_UNIX_EPOCH_OFFSET);
        assert_eq!(ntp0 & 0xFFFF_FFFF, 0);

        let ntp_half = ntp_time_from_unix(1, 500_000_000);
        assert_eq!(ntp_half >> 32, NTP_UNIX_EPOCH_OFFSET + 1);
        assert_eq!(ntp_half & 0xFFFF_FFFF, 1u64 << 31);
    }
}
