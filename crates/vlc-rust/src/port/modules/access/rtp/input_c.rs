//! Pure-Rust port of `videolan/vlc` `modules/access/rtp/input.c` (and shared
//! input declarations from `modules/access/rtp/input.h` / `rtp.h`).
//!
//! Upstream provenance:
//! - File: `modules/access/rtp/input.c`
//! - Copyright (C) 2008 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::io::{self, ErrorKind};
use std::time::Duration;

use crate::prelude::*;

/// Default Maximum Receive Unit for RTP over IPv4/UDP (`1500 - (20 + 8)`).
pub const DEFAULT_MRU: usize = 1500 - (20 + 8);

/// Frame/block flag marking truncated or otherwise corrupted packet data
/// (`BLOCK_FLAG_CORRUPTED` / `VLC_FRAME_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Inclusive lower bound of RTP payload types colliding with muxed RTCP
/// (`PT 200..=204` masked with `0x7F`).
pub const MUXED_RTCP_PT_MIN: u8 = 72;

/// Inclusive upper bound of RTP payload types colliding with muxed RTCP.
pub const MUXED_RTCP_PT_MAX: u8 = 76;

/// Extracts the 7-bit RTP payload type (`PT`) from the second byte of a packet.
///
/// Returns `None` if `block.data.len() < 2`.
pub fn rtp_ptype(block: &VlcFrame) -> Option<u8> {
    block.data.get(1).map(|&b| b & 0x7F)
}

/// Returns `true` when `ptype` falls into the muxed RTCP range (`72..=76`).
pub const fn is_muxed_rtcp(ptype: u8) -> bool {
    ptype >= MUXED_RTCP_PT_MIN && ptype <= MUXED_RTCP_PT_MAX
}

/// Computes the `poll`-style timeout in milliseconds until `deadline` given `now`.
///
/// - Returns `-1` when `deadline == VLC_TICK_INVALID` (infinite wait).
/// - Returns `0` when `now >= deadline`.
/// - Clamps values exceeding `i32::MAX` milliseconds to `i32::MAX`.
pub fn rtp_timeout(deadline: VlcTick, now: VlcTick) -> i32 {
    if deadline == VLC_TICK_INVALID {
        return -1;
    }
    if now >= deadline {
        return 0;
    }

    let ms = deadline.saturating_sub(now) / (CLOCK_FREQ / 1_000);
    if ms > i32::MAX as i64 {
        i32::MAX
    } else {
        ms as i32
    }
}

/// Returns the timeout as an optional `Duration` (`None` for infinite wait).
pub fn rtp_timeout_duration(deadline: VlcTick, now: VlcTick) -> Option<Duration> {
    let ms = rtp_timeout(deadline, now);
    if ms < 0 {
        None
    } else {
        Some(Duration::from_millis(ms as u64))
    }
}

/// Logging sink abstraction mirroring `struct vlc_logger *`.
pub trait RtpLogger {
    fn debug(&self, msg: &str);
    fn warning(&self, msg: &str);
    fn error(&self, msg: &str);
}

/// No-op logger implementation.
#[derive(Debug, Default, Copy, Clone)]
pub struct NoopLogger;

impl RtpLogger for NoopLogger {
    fn debug(&self, _msg: &str) {}
    fn warning(&self, _msg: &str) {}
    fn error(&self, _msg: &str) {}
}

/// SRTP decryption/authentication context abstraction (`struct srtp_session_t`).
pub trait SrtpSession {
    /// Authenticates and decrypts `packet` in place, truncating trailing auth tags.
    fn recv(&mut self, packet: &mut Vec<u8>) -> VlcResult<()>;
}

/// Disabled SRTP placeholder type when SRTP is not configured.
#[derive(Debug, Default, Copy, Clone)]
pub struct NoSrtp;

impl SrtpSession for NoSrtp {
    fn recv(&mut self, _packet: &mut Vec<u8>) -> VlcResult<()> {
        Ok(())
    }
}

/// Result of polling the RTP DTLS/datagram socket.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PollEvent {
    /// Poll timed out (`n == 0`).
    Timeout,
    /// Socket is ready for reading (`revents != 0`).
    Readable,
    /// Poll interrupted or transient error (`n == -1`).
    SignalError,
}

/// Result of a `vlc_dtls_Recv` read operation.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DtlsRecvOutcome {
    /// Number of valid bytes written into the receive buffer.
    pub len: usize,
    /// Whether the incoming datagram exceeded the buffer and was truncated.
    pub truncated: bool,
}

/// Datagram / DTLS socket abstraction (`struct vlc_dtls *`).
pub trait RtpDtlsSocket {
    fn poll_read(&mut self, timeout_ms: i32) -> PollEvent;
    fn recv(&mut self, buf: &mut [u8]) -> io::Result<DtlsRecvOutcome>;
}

/// RTP session abstraction (`rtp_session_t`) for packet queuing and dequeuing.
pub trait RtpSession {
    fn queue(&mut self, logger: &dyn RtpLogger, block: VlcFrame);
    /// Dequeues ready packets and returns the next wakeup deadline, or `None`
    /// if no future deadline is scheduled (`VLC_TICK_INVALID`).
    fn dequeue(&mut self, logger: &dyn RtpLogger, now: VlcTick) -> Option<VlcTick>;
}

/// Monotonic tick source mirroring `vlc_tick_now()`.
pub trait RtpClock {
    fn now(&self) -> VlcTick;
}

/// Input-side socket and optional SRTP state (`rtp_input_sys_t`).
pub struct RtpInputSys<Sock, Srtp = NoSrtp> {
    pub srtp: Option<Srtp>,
    pub rtp_sock: Sock,
    pub rtcp_sock: Option<Sock>,
}

/// Top-level RTP datagram receiver state (`rtp_sys_t`).
pub struct RtpSys<L, Sess, Sock, Srtp = NoSrtp> {
    pub logger: L,
    pub session: Sess,
    pub input_sys: RtpInputSys<Sock, Srtp>,
}

/// Control decision returned by a single iteration of the RTP datagram loop.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum RtpLoopControl {
    Continue,
    Break,
}

/// Processes a single packet received from the RTP socket (`rtp_process`).
///
/// Drops packets shorter than 2 bytes, muxed RTCP packets (`PT 72..=76`), or
/// packets failing SRTP authentication/decryption. Valid packets are queued into
/// `session`. Returns `true` if queued, `false` if dropped.
pub fn rtp_process<L, Sess, Sock, Srtp>(
    logger: &L,
    sys: &mut RtpInputSys<Sock, Srtp>,
    session: &mut Sess,
    mut block: VlcFrame,
) -> bool
where
    L: RtpLogger,
    Sess: RtpSession,
    Srtp: SrtpSession,
{
    let Some(ptype) = rtp_ptype(&block) else {
        return false;
    };
    if is_muxed_rtcp(ptype) {
        // Muxed RTCP, ignore for now FIXME (matches upstream input.c).
        return false;
    }

    if let Some(srtp) = sys.srtp.as_mut() {
        if srtp.recv(&mut block.data).is_err() {
            logger.debug("SRTP authentication/decryption failed");
            return false;
        }
    }

    session.queue(logger, block);
    true
}

/// Executes one iteration of `rtp_dgram_thread`: polls `rtp_sock`, reads and
/// processes an incoming datagram if readable, and runs `rtp_dequeue`.
pub fn rtp_dgram_step<L, Sess, Sock, Srtp, C>(
    sys: &mut RtpSys<L, Sess, Sock, Srtp>,
    clock: &C,
    deadline: &mut VlcTick,
) -> RtpLoopControl
where
    L: RtpLogger,
    Sess: RtpSession,
    Sock: RtpDtlsSocket,
    Srtp: SrtpSession,
    C: RtpClock,
{
    let timeout_ms = rtp_timeout(*deadline, clock.now());
    match sys.input_sys.rtp_sock.poll_read(timeout_ms) {
        PollEvent::SignalError => return RtpLoopControl::Continue,
        PollEvent::Timeout => {}
        PollEvent::Readable => {
            let mut buf = vec![0u8; DEFAULT_MRU];
            match sys.input_sys.rtp_sock.recv(&mut buf) {
                Ok(outcome) => {
                    let mut block = VlcFrame::new(buf);
                    if outcome.truncated {
                        sys.logger
                            .error(&format!("packet truncated (MRU was {})", block.data.len()));
                        block.flags |= BLOCK_FLAG_CORRUPTED;
                    } else {
                        let actual_len = outcome.len.min(block.data.len());
                        block.data.truncate(actual_len);
                    }
                    rtp_process(&sys.logger, &mut sys.input_sys, &mut sys.session, block);
                }
                Err(err) => {
                    if err.kind() == ErrorKind::BrokenPipe {
                        return RtpLoopControl::Break;
                    }
                    sys.logger
                        .warning(&format!("RTP network error: {err}"));
                }
            }
        }
    }

    *deadline = sys
        .session
        .dequeue(&sys.logger, clock.now())
        .unwrap_or(VLC_TICK_INVALID);
    RtpLoopControl::Continue
}

/// RTP/RTCP session loop for datagram sockets (`rtp_dgram_thread`).
///
/// Runs until the underlying socket terminates with `ErrorKind::BrokenPipe` (`EPIPE`).
pub fn rtp_dgram_thread<L, Sess, Sock, Srtp, C>(
    sys: &mut RtpSys<L, Sess, Sock, Srtp>,
    clock: &C,
) where
    L: RtpLogger,
    Sess: RtpSession,
    Sock: RtpDtlsSocket,
    Srtp: SrtpSession,
    C: RtpClock,
{
    let mut deadline = VLC_TICK_INVALID;
    loop {
        if rtp_dgram_step(sys, clock, &mut deadline) == RtpLoopControl::Break {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::collections::VecDeque;

    #[derive(Default)]
    struct MockLogger {
        debugs: RefCell<Vec<String>>,
        warnings: RefCell<Vec<String>>,
        errors: RefCell<Vec<String>>,
    }

    impl RtpLogger for MockLogger {
        fn debug(&self, msg: &str) {
            self.debugs.borrow_mut().push(msg.to_string());
        }
        fn warning(&self, msg: &str) {
            self.warnings.borrow_mut().push(msg.to_string());
        }
        fn error(&self, msg: &str) {
            self.errors.borrow_mut().push(msg.to_string());
        }
    }

    struct MockClock(Cell<VlcTick>);

    impl MockClock {
        fn new(initial: VlcTick) -> Self {
            Self(Cell::new(initial))
        }
        fn advance(&self, delta: VlcTick) {
            self.0.set(self.0.get() + delta);
        }
    }

    impl RtpClock for MockClock {
        fn now(&self) -> VlcTick {
            self.0.get()
        }
    }

    struct MockSrtp {
        fail_next: bool,
        tag_len: usize,
    }

    impl SrtpSession for MockSrtp {
        fn recv(&mut self, packet: &mut Vec<u8>) -> VlcResult<()> {
            if self.fail_next {
                return Err(VlcError::Generic("auth failed".into()));
            }
            let new_len = packet.len().saturating_sub(self.tag_len);
            packet.truncate(new_len);
            Ok(())
        }
    }

    #[derive(Default)]
    struct MockSession {
        queued: Vec<VlcFrame>,
        dequeue_calls: usize,
        next_deadlines: VecDeque<Option<VlcTick>>,
    }

    impl RtpSession for MockSession {
        fn queue(&mut self, _logger: &dyn RtpLogger, block: VlcFrame) {
            self.queued.push(block);
        }

        fn dequeue(&mut self, _logger: &dyn RtpLogger, _now: VlcTick) -> Option<VlcTick> {
            self.dequeue_calls += 1;
            self.next_deadlines.pop_front().flatten()
        }
    }

    enum SocketAction {
        Timeout,
        SignalError,
        Packet { payload: Vec<u8>, truncated: bool },
        IoError(ErrorKind),
    }

    struct MockSocket {
        actions: VecDeque<SocketAction>,
        observed_timeouts: Vec<i32>,
        pending_packet: Option<(Vec<u8>, bool)>,
    }

    impl MockSocket {
        fn new(actions: Vec<SocketAction>) -> Self {
            Self {
                actions: actions.into(),
                observed_timeouts: Vec::new(),
                pending_packet: None,
            }
        }
    }

    impl RtpDtlsSocket for MockSocket {
        fn poll_read(&mut self, timeout_ms: i32) -> PollEvent {
            self.observed_timeouts.push(timeout_ms);
            match self.actions.pop_front() {
                Some(SocketAction::Timeout) => PollEvent::Timeout,
                Some(SocketAction::SignalError) => PollEvent::SignalError,
                Some(SocketAction::Packet { payload, truncated }) => {
                    self.pending_packet = Some((payload, truncated));
                    PollEvent::Readable
                }
                Some(SocketAction::IoError(kind)) => {
                    self.actions.push_front(SocketAction::IoError(kind));
                    PollEvent::Readable
                }
                None => {
                    self.actions.push_front(SocketAction::IoError(ErrorKind::BrokenPipe));
                    PollEvent::Readable
                }
            }
        }

        fn recv(&mut self, buf: &mut [u8]) -> io::Result<DtlsRecvOutcome> {
            if let Some((payload, truncated)) = self.pending_packet.take() {
                let copy_len = payload.len().min(buf.len());
                buf[..copy_len].copy_from_slice(&payload[..copy_len]);
                return Ok(DtlsRecvOutcome {
                    len: copy_len,
                    truncated,
                });
            }
            match self.actions.pop_front() {
                Some(SocketAction::IoError(kind)) => Err(io::Error::from(kind)),
                _ => Err(io::Error::from(ErrorKind::BrokenPipe)),
            }
        }
    }

    #[test]
    fn constants_and_rtp_ptype_parsing() {
        assert_eq!(DEFAULT_MRU, 1472);
        assert_eq!(BLOCK_FLAG_CORRUPTED, 0x0400);

        let too_short = VlcFrame::new(vec![0x80]);
        assert_eq!(rtp_ptype(&too_short), None);

        // Marker bit set (0x80) with PT=96 -> 0xE0
        let rtp_pkt = VlcFrame::new(vec![0x80, 0x80 | 96, 0x00, 0x01]);
        assert_eq!(rtp_ptype(&rtp_pkt), Some(96));
        assert!(!is_muxed_rtcp(96));

        for pt in 72..=76 {
            assert!(is_muxed_rtcp(pt));
        }
        assert!(!is_muxed_rtcp(71));
        assert!(!is_muxed_rtcp(77));
    }

    #[test]
    fn rtp_timeout_conversions_and_clamping() {
        assert_eq!(rtp_timeout(VLC_TICK_INVALID, 1_000_000), -1);
        assert_eq!(rtp_timeout_duration(VLC_TICK_INVALID, 1_000_000), None);

        assert_eq!(rtp_timeout(500_000, 500_000), 0);
        assert_eq!(rtp_timeout(400_000, 500_000), 0);
        assert_eq!(rtp_timeout(1_250_000, 1_000_000), 250);
        assert_eq!(
            rtp_timeout_duration(1_250_000, 1_000_000),
            Some(Duration::from_millis(250))
        );

        let huge_deadline = i64::MAX;
        assert_eq!(rtp_timeout(huge_deadline, VLC_TICK_0), i32::MAX);
    }

    #[test]
    fn rtp_process_filtering_and_srtp() {
        let logger = MockLogger::default();
        let mut session = MockSession::default();
        let mut input_sys = RtpInputSys {
            srtp: Some(MockSrtp {
                fail_next: false,
                tag_len: 4,
            }),
            rtp_sock: MockSocket::new(Vec::new()),
            rtcp_sock: None,
        };

        // 1. Short packet (< 2 bytes) dropped.
        assert!(!rtp_process(
            &logger,
            &mut input_sys,
            &mut session,
            VlcFrame::new(vec![0x80]),
        ));

        // 2. Muxed RTCP packet (PT 72..=76) dropped.
        assert!(!rtp_process(
            &logger,
            &mut input_sys,
            &mut session,
            VlcFrame::new(vec![0x80, 72, 0x00, 0x01]),
        ));
        assert!(!rtp_process(
            &logger,
            &mut input_sys,
            &mut session,
            VlcFrame::new(vec![0x80, 0x80 | 76, 0x00, 0x01]),
        ));

        // 3. SRTP authentication failure logs debug and drops packet.
        input_sys.srtp.as_mut().unwrap().fail_next = true;
        assert!(!rtp_process(
            &logger,
            &mut input_sys,
            &mut session,
            VlcFrame::new(vec![0x80, 96, 0x00, 0x01, 0xAA, 0xBB, 0xCC, 0xDD]),
        ));
        assert_eq!(logger.debugs.borrow().len(), 1);
        assert!(session.queued.is_empty());

        // 4. Valid SRTP packet strips auth tag and queues frame.
        input_sys.srtp.as_mut().unwrap().fail_next = false;
        assert!(rtp_process(
            &logger,
            &mut input_sys,
            &mut session,
            VlcFrame::new(vec![0x80, 96, 0x00, 0x01, 0xDE, 0xAD, 0xBE, 0xEF]),
        ));
        assert_eq!(session.queued.len(), 1);
        assert_eq!(session.queued[0].data, vec![0x80, 96, 0x00, 0x01]);
    }

    #[test]
    fn rtp_dgram_thread_handles_packets_timeouts_errors_and_epipe() {
        let clock = MockClock::new(1_000_000);
        let mut session = MockSession::default();
        session.next_deadlines.push_back(Some(1_150_000)); // after packet 1 -> 150 ms timeout
        session.next_deadlines.push_back(None); // after timeout -> back to infinite (-1)
        session.next_deadlines.push_back(None); // after EAGAIN warning

        let socket = MockSocket::new(vec![
            SocketAction::Packet {
                payload: vec![0x80, 96, 0x00, 0x01, 0x01, 0x02],
                truncated: true,
            },
            SocketAction::Timeout,
            SocketAction::SignalError,
            SocketAction::IoError(ErrorKind::WouldBlock),
            SocketAction::IoError(ErrorKind::BrokenPipe),
        ]);

        let mut sys: RtpSys<MockLogger, MockSession, MockSocket> = RtpSys {
            logger: MockLogger::default(),
            session,
            input_sys: RtpInputSys {
                srtp: None,
                rtp_sock: socket,
                rtcp_sock: None,
            },
        };

        rtp_dgram_thread(&mut sys, &clock);
        clock.advance(10_000);

        // Poll timeouts observed: initial -1, then 150 ms, then -1, then -1, then -1.
        assert_eq!(sys.input_sys.rtp_sock.observed_timeouts, vec![-1, 150, -1, -1, -1]);

        // Truncated packet kept full DEFAULT_MRU buffer and BLOCK_FLAG_CORRUPTED.
        assert_eq!(sys.session.queued.len(), 1);
        assert_eq!(sys.session.queued[0].data.len(), DEFAULT_MRU);
        assert_ne!(sys.session.queued[0].flags & BLOCK_FLAG_CORRUPTED, 0);
        assert_eq!(sys.logger.errors.borrow().len(), 1);

        // SignalError skipped dequeue; BrokenPipe exited before dequeue; 3 calls total.
        assert_eq!(sys.session.dequeue_calls, 3);
        assert_eq!(sys.logger.warnings.borrow().len(), 1);
    }
}
