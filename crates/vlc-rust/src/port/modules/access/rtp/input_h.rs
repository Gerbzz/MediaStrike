//! Pure-Rust port of `videolan/vlc` `modules/access/rtp/input.h`.
//!
//! Upstream provenance:
//! - File: `modules/access/rtp/input.h` ("RTP demux input shared declarations")
//! - Copyright © 2008 Rémi Denis-Courmont
//! - Copyright © 2023 VideoLabs, VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!
//! Defines the shared input state (`RtpInputSys` / `rtp_input_sys_t`) and
//! demux session state (`RtpSys` / `rtp_sys_t`) used across the RTP access
//! demux module, including optional SRTP state, RTP/RTCP DTLS socket handles,
//! logger handle, RTP session handle, and worker thread handle.

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::prelude::*;

/// Opaque handle to an SRTP session (`struct srtp_session_t *` when `HAVE_SRTP` is enabled).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SrtpSessionHandle {
    /// Logical identifier or key-context tag for the SRTP session.
    pub id: u64,
    /// Security policy / cipher suite tag if known.
    pub policy_tag: String,
    /// Whether replay protection and authentication are active.
    pub active: bool,
}

impl SrtpSessionHandle {
    /// Creates a new SRTP session handle.
    pub fn new(id: u64, policy_tag: impl Into<String>) -> Self {
        Self {
            id,
            policy_tag: policy_tag.into(),
            active: true,
        }
    }
}

/// Transport mode of a VLC DTLS/datagram socket (`struct vlc_dtls *`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum DtlsTransportKind {
    /// Plain UDP datagram socket without DTLS encryption.
    #[default]
    PlainDatagram,
    /// DTLS-protected datagram socket (e.g., DTLS-SRTP or RTP/RTCP over DTLS).
    DtlsProtected,
}

/// Opaque descriptor/handle for a VLC DTLS socket (`struct vlc_dtls *`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcDtlsHandle {
    /// Descriptor/socket identifier.
    pub fd: i64,
    /// Whether this socket uses DTLS or plain datagrams.
    pub kind: DtlsTransportKind,
    /// Optional local/remote endpoint label for diagnostics.
    pub endpoint: String,
    /// Whether the socket is currently open.
    pub open: bool,
}

impl VlcDtlsHandle {
    /// Creates a new open socket handle.
    pub fn new(fd: i64, kind: DtlsTransportKind, endpoint: impl Into<String>) -> VlcResult<Self> {
        if fd < 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid socket descriptor: {fd}"
            )));
        }
        Ok(Self {
            fd,
            kind,
            endpoint: endpoint.into(),
            open: true,
        })
    }

    /// Marks the socket handle as closed.
    pub fn close(&mut self) {
        self.open = false;
    }
}

/// Opaque handle to a VLC logger (`struct vlc_logger *`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLoggerHandle {
    /// Module or stream prefix associated with this logger.
    pub name: String,
    /// Minimum verbosity level (0 = error, higher = more verbose).
    pub verbosity: u8,
}

impl VlcLoggerHandle {
    /// Creates a named logger handle.
    pub fn new(name: impl Into<String>, verbosity: u8) -> Self {
        Self {
            name: name.into(),
            verbosity,
        }
    }
}

/// Opaque handle to an RTP session (`rtp_session_t *`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtpSessionHandle {
    /// Unique session identifier.
    pub session_id: u64,
    /// Timestamp (`vlc_tick_t`) when the session was initialized.
    pub created_tick: VlcTick,
    /// Maximum receive unit in bytes (VLC RTP default is `1500 - 28 = 1472`).
    pub mru: usize,
}

impl Default for RtpSessionHandle {
    fn default() -> Self {
        Self {
            session_id: 0,
            created_tick: VLC_TICK_INVALID,
            mru: 1500 - (20 + 8),
        }
    }
}

impl RtpSessionHandle {
    /// Creates a new RTP session handle with the default IPv4/UDP MRU.
    pub fn new(session_id: u64, created_tick: VlcTick) -> Self {
        Self {
            session_id,
            created_tick,
            mru: 1500 - (20 + 8),
        }
    }
}

/// Opaque handle to the RTP worker thread (`vlc_thread_t`).
#[derive(Debug)]
pub struct VlcThreadHandle {
    /// Thread name (upstream uses `"vlc-rtp"`).
    pub name: String,
    /// Logical thread identifier.
    pub thread_id: u64,
    /// Indicates whether the thread is currently marked active.
    pub running: AtomicBool,
}

impl Clone for VlcThreadHandle {
    fn clone(&self) -> Self {
        Self {
            name: self.name.clone(),
            thread_id: self.thread_id,
            running: AtomicBool::new(self.running.load(Ordering::Acquire)),
        }
    }
}

impl PartialEq for VlcThreadHandle {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.thread_id == other.thread_id
            && self.running.load(Ordering::Acquire) == other.running.load(Ordering::Acquire)
    }
}

impl Eq for VlcThreadHandle {}

impl VlcThreadHandle {
    /// Creates a new thread handle.
    pub fn new(thread_id: u64, name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            thread_id,
            running: AtomicBool::new(true),
        }
    }

    /// Returns whether the worker thread is currently marked as running.
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Acquire)
    }

    /// Marks the worker thread as stopped/joined.
    pub fn mark_joined(&self) {
        self.running.store(false, Ordering::Release);
    }
}

/// Per-input socket and SRTP state (`rtp_input_sys_t` in `modules/access/rtp/input.h`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RtpInputSys {
    /// Optional SRTP session (`#ifdef HAVE_SRTP struct srtp_session_t *srtp; #endif`).
    pub srtp: Option<SrtpSessionHandle>,
    /// RTP packet socket (`struct vlc_dtls *rtp_sock`).
    pub rtp_sock: Option<VlcDtlsHandle>,
    /// RTCP control socket (`struct vlc_dtls *rtcp_sock`).
    pub rtcp_sock: Option<VlcDtlsHandle>,
}

impl RtpInputSys {
    /// Creates a new `RtpInputSys` from optional RTP and RTCP socket handles.
    pub fn new(rtp_sock: Option<VlcDtlsHandle>, rtcp_sock: Option<VlcDtlsHandle>) -> Self {
        Self {
            srtp: None,
            rtp_sock,
            rtcp_sock,
        }
    }

    /// Attaches an SRTP session handle (`srtp`).
    pub fn with_srtp(mut self, srtp: SrtpSessionHandle) -> Self {
        self.srtp = Some(srtp);
        self
    }

    /// Returns `true` if SRTP decryption/authentication is configured and active.
    pub fn has_active_srtp(&self) -> bool {
        self.srtp.as_ref().is_some_and(|s| s.active)
    }

    /// Returns `true` if an RTCP socket is attached and open.
    pub fn has_rtcp(&self) -> bool {
        self.rtcp_sock.as_ref().is_some_and(|s| s.open)
    }

    /// Validates that the primary RTP socket is attached and open.
    pub fn validate(&self) -> VlcResult<()> {
        match &self.rtp_sock {
            Some(sock) if sock.open => Ok(()),
            Some(_) => Err(VlcError::Io("RTP socket is closed".to_owned())),
            None => Err(VlcError::InvalidArg("missing RTP socket".to_owned())),
        }
    }

    /// Closes any attached RTP/RTCP socket handles and deactivates SRTP state.
    pub fn close_all(&mut self) {
        if let Some(sock) = self.rtp_sock.as_mut() {
            sock.close();
        }
        if let Some(sock) = self.rtcp_sock.as_mut() {
            sock.close();
        }
        if let Some(srtp) = self.srtp.as_mut() {
            srtp.active = false;
        }
    }
}

/// Global RTP demux module state (`rtp_sys_t` in `modules/access/rtp/input.h`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RtpSys {
    /// Logger handle (`struct vlc_logger *logger`).
    pub logger: Option<VlcLoggerHandle>,
    /// Active RTP demux session (`rtp_session_t *session`).
    pub session: Option<RtpSessionHandle>,
    /// Input worker thread (`vlc_thread_t thread`).
    pub thread: Option<VlcThreadHandle>,
    /// Socket and optional SRTP input state (`rtp_input_sys_t input_sys`).
    pub input_sys: RtpInputSys,
}

impl RtpSys {
    /// Creates a new `RtpSys` container.
    pub fn new(
        logger: Option<VlcLoggerHandle>,
        session: Option<RtpSessionHandle>,
        input_sys: RtpInputSys,
    ) -> Self {
        Self {
            logger,
            session,
            thread: None,
            input_sys,
        }
    }

    /// Attaches a running worker thread handle.
    pub fn attach_thread(&mut self, thread: VlcThreadHandle) -> VlcResult<()> {
        if self.is_thread_running() {
            return Err(VlcError::Generic(
                "RTP worker thread is already attached and running".to_owned(),
            ));
        }
        self.thread = Some(thread);
        Ok(())
    }

    /// Returns `true` if a worker thread handle is present and running.
    pub fn is_thread_running(&self) -> bool {
        self.thread.as_ref().is_some_and(VlcThreadHandle::is_running)
    }

    /// Marks the worker thread as joined and clears the handle.
    pub fn detach_thread(&mut self) -> Option<VlcThreadHandle> {
        if let Some(ref thread) = self.thread {
            thread.mark_joined();
        }
        self.thread.take()
    }

    /// Validates that both the RTP session and primary RTP input socket are ready.
    pub fn validate_ready(&self) -> VlcResult<()> {
        if self.session.is_none() {
            return Err(VlcError::NoObj);
        }
        self.input_sys.validate()
    }
}

impl fmt::Display for RtpSys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "RtpSys(session={:?}, rtp_open={}, rtcp_open={}, srtp={}, running={})",
            self.session.as_ref().map(|s| s.session_id),
            self.input_sys.rtp_sock.as_ref().is_some_and(|s| s.open),
            self.input_sys.has_rtcp(),
            self.input_sys.has_active_srtp(),
            self.is_thread_running(),
        )
    }
}

/// Upstream C typedef alias for [`RtpInputSys`].
#[allow(non_camel_case_types)]
pub type rtp_input_sys_t = RtpInputSys;

/// Upstream C typedef alias for [`RtpSys`].
#[allow(non_camel_case_types)]
pub type rtp_sys_t = RtpSys;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rtp_input_sys_validation_and_close() {
        let missing = RtpInputSys::default();
        assert_eq!(
            missing.validate(),
            Err(VlcError::InvalidArg("missing RTP socket".to_owned()))
        );

        let rtp = VlcDtlsHandle::new(10, DtlsTransportKind::PlainDatagram, "0.0.0.0:5004")
            .expect("valid fd");
        let rtcp = VlcDtlsHandle::new(11, DtlsTransportKind::DtlsProtected, "0.0.0.0:5005")
            .expect("valid fd");
        let srtp = SrtpSessionHandle::new(42, "AES_CM_128_HMAC_SHA1_80");

        let mut input = RtpInputSys::new(Some(rtp), Some(rtcp)).with_srtp(srtp);
        assert!(input.validate().is_ok());
        assert!(input.has_rtcp());
        assert!(input.has_active_srtp());

        input.close_all();
        assert!(!input.has_rtcp());
        assert!(!input.has_active_srtp());
        assert_eq!(
            input.validate(),
            Err(VlcError::Io("RTP socket is closed".to_owned()))
        );
    }

    #[test]
    fn rtp_sys_thread_lifecycle_and_ready_check() {
        let rtp = VlcDtlsHandle::new(3, DtlsTransportKind::PlainDatagram, "127.0.0.1:5004")
            .expect("valid fd");
        let input = RtpInputSys::new(Some(rtp), None);
        let mut sys = RtpSys::new(Some(VlcLoggerHandle::new("rtp", 2)), None, input);

        assert_eq!(sys.validate_ready(), Err(VlcError::NoObj));

        sys.session = Some(RtpSessionHandle::new(7, VLC_TICK_0 + vlc_tick_from_ms(100)));
        assert!(sys.validate_ready().is_ok());
        assert_eq!(sys.session.as_ref().map(|s| s.mru), Some(1472));

        let thread = VlcThreadHandle::new(1, "vlc-rtp");
        assert!(sys.attach_thread(thread).is_ok());
        assert!(sys.is_thread_running());

        let dup = VlcThreadHandle::new(2, "vlc-rtp");
        assert!(sys.attach_thread(dup).is_err());

        let detached = sys.detach_thread().expect("thread was attached");
        assert!(!detached.is_running());
        assert!(!sys.is_thread_running());
    }

    #[test]
    fn invalid_dtls_fd_and_aliases() {
        assert_eq!(
            VlcDtlsHandle::new(-1, DtlsTransportKind::PlainDatagram, "bad"),
            Err(VlcError::InvalidArg(
                "invalid socket descriptor: -1".to_owned()
            ))
        );

        let sys: rtp_sys_t = RtpSys::default();
        let input: rtp_input_sys_t = sys.input_sys.clone();
        assert_eq!(input, RtpInputSys::default());
        assert!(sys.to_string().contains("RtpSys("));
    }
}
