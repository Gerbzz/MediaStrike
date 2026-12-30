//! Pure-Rust port of `videolan/vlc` `modules/access/rtp/datagram.c`.
//!
//! Upstream provenance:
//! - Source: `modules/access/rtp/datagram.c` (and `modules/access/rtp/vlc_dtls.h` interface)
//! - Copyright (C) 2020 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements the `vlc_dtls` datagram socket operations for connectionless
//! datagram sockets (`vlc_datagram_CreateFD`) and connection-oriented DCCP
//! datagram sockets (`vlc_dccp_CreateFD`), including scatter-gather I/O,
//! `MSG_TRUNC` truncation reporting, and post-zero-read `POLLHUP` hangup
//! detection mapped to `EPIPE`.

#[allow(unused_imports)]
use crate::prelude::*;
use std::io::{IoSlice, IoSliceMut};
use std::net::UdpSocket;

/// Message truncation flag (`MSG_TRUNC`), defaulting to `0` where unsupported.
pub const MSG_TRUNC: u32 = 0x0020;

/// Poll hangup event bit (`POLLHUP`).
pub const POLLHUP: i16 = 0x0010;

/// POSIX `EPIPE` error number returned when a DCCP peer hangs up.
pub const EPIPE_ERRNO: i32 = 32;

/// Transport flavor corresponding to `vlc_datagram_ops` vs `vlc_dccp_ops`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DatagramMode {
    /// Connectionless datagram socket (`vlc_datagram_CreateFD`).
    Datagram,
    /// Connection-oriented DCCP datagram socket (`vlc_dccp_CreateFD`).
    Dccp,
}

/// Result of a vectored datagram receive (`recvmsg` equivalent).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct RecvMsgResult {
    /// Number of payload bytes written into the caller's `IoSliceMut` buffers.
    pub bytes_read: usize,
    /// Message flags returned by the socket layer (e.g., `MSG_TRUNC`).
    pub msg_flags: u32,
}

/// Safe abstraction over OS datagram socket operations used by `VlcDgramSock`.
pub trait DatagramBackend: Send + Sync {
    /// Receives a single datagram across `iov` scatter buffers.
    fn recv_vectored(&mut self, iov: &mut [IoSliceMut<'_>]) -> VlcResult<RecvMsgResult>;

    /// Sends a single datagram gathered from `iov` buffers.
    fn send_vectored(&self, iov: &[IoSlice<'_>]) -> VlcResult<usize>;

    /// Polls the underlying descriptor with `events` and `timeout_ms`, returning `revents`.
    ///
    /// Mirrors `poll(&ufd, 1, timeout_ms)` with `ufd.events = events`.
    fn poll_revents(&self, events: i16, timeout_ms: i32) -> i16;

    /// Closes the underlying descriptor/socket.
    fn close(&mut self);
}

/// Pure-Rust `std::net::UdpSocket` backend for connectionless datagrams.
#[derive(Debug)]
pub struct UdpDatagramBackend {
    socket: Option<UdpSocket>,
}

impl UdpDatagramBackend {
    /// Wraps an already-bound or connected `std::net::UdpSocket`.
    pub fn new(socket: UdpSocket) -> Self {
        Self {
            socket: Some(socket),
        }
    }

    fn socket_ref(&self) -> VlcResult<&UdpSocket> {
        self.socket
            .as_ref()
            .ok_or_else(|| VlcError::Io("datagram socket is closed".to_string()))
    }
}

impl DatagramBackend for UdpDatagramBackend {
    fn recv_vectored(&mut self, iov: &mut [IoSliceMut<'_>]) -> VlcResult<RecvMsgResult> {
        let sock = self.socket_ref()?;
        let total_cap: usize = iov.iter().map(|s| s.len()).sum();

        // Allocate one extra byte so we can detect datagrams larger than the
        // caller's total scatter capacity without `unsafe` `recvmsg` calls.
        let mut scratch = vec![0u8; total_cap.saturating_add(1)];
        let n = sock
            .recv(&mut scratch)
            .map_err(|e| VlcError::Io(e.to_string()))?;

        let truncated = n > total_cap;
        let to_copy = n.min(total_cap);
        let mut offset = 0usize;

        for slice in iov.iter_mut() {
            if offset >= to_copy {
                break;
            }
            let take = slice.len().min(to_copy - offset);
            slice[..take].copy_from_slice(&scratch[offset..offset + take]);
            offset += take;
        }

        Ok(RecvMsgResult {
            bytes_read: to_copy,
            msg_flags: if truncated { MSG_TRUNC } else { 0 },
        })
    }

    fn send_vectored(&self, iov: &[IoSlice<'_>]) -> VlcResult<usize> {
        let sock = self.socket_ref()?;
        if iov.len() == 1 {
            return sock
                .send(&iov[0])
                .map_err(|e| VlcError::Io(e.to_string()));
        }

        let total_len: usize = iov.iter().map(|s| s.len()).sum();
        let mut packet = Vec::with_capacity(total_len);
        for slice in iov {
            packet.extend_from_slice(slice);
        }

        sock.send(&packet).map_err(|e| VlcError::Io(e.to_string()))
    }

    fn poll_revents(&self, _events: i16, _timeout_ms: i32) -> i16 {
        0
    }

    fn close(&mut self) {
        self.socket = None;
    }
}

/// Placeholder backend created by `vlc_datagram_create_fd` / `vlc_dccp_create_fd`
/// when only a numeric file descriptor is provided without an OS socket handle.
#[derive(Debug, Default)]
struct FdOnlyBackend {
    closed: bool,
}

impl DatagramBackend for FdOnlyBackend {
    fn recv_vectored(&mut self, _iov: &mut [IoSliceMut<'_>]) -> VlcResult<RecvMsgResult> {
        if self.closed {
            return Err(VlcError::Io("datagram socket is closed".to_string()));
        }
        Err(VlcError::Unsupported(
            "raw fd I/O requires an attached DatagramBackend or UdpSocket in safe Rust"
                .to_string(),
        ))
    }

    fn send_vectored(&self, _iov: &[IoSlice<'_>]) -> VlcResult<usize> {
        if self.closed {
            return Err(VlcError::Io("datagram socket is closed".to_string()));
        }
        Err(VlcError::Unsupported(
            "raw fd I/O requires an attached DatagramBackend or UdpSocket in safe Rust"
                .to_string(),
        ))
    }

    fn poll_revents(&self, _events: i16, _timeout_ms: i32) -> i16 {
        0
    }

    fn close(&mut self) {
        self.closed = true;
    }
}

/// Operations table matching `struct vlc_dtls_operations` in `vlc_dtls.h`.
pub trait VlcDtlsOperations: Send + Sync {
    /// Closes and releases resources associated with the datagram socket.
    fn close(&mut self);

    /// Returns the underlying poll descriptor without altering `events`.
    ///
    /// Note: must not be a cancellation point.
    fn get_fd(&self, events: &mut i16) -> i32;

    /// Receives a datagram into `iov` and sets `*truncated` if `MSG_TRUNC` was flagged.
    fn readv(&mut self, iov: &mut [IoSliceMut<'_>], truncated: &mut bool) -> VlcResult<usize>;

    /// Sends a datagram gathered from `iov`.
    fn writev(&self, iov: &[IoSlice<'_>]) -> VlcResult<usize>;
}

/// Datagram socket state matching `struct vlc_dgram_sock` in `datagram.c`.
pub struct VlcDgramSock {
    fd: i32,
    mode: DatagramMode,
    closed: bool,
    backend: Box<dyn DatagramBackend>,
}

impl VlcDgramSock {
    /// Constructs a new `VlcDgramSock` with the given file descriptor, mode, and backend.
    pub fn new(fd: i32, mode: DatagramMode, backend: Box<dyn DatagramBackend>) -> Self {
        Self {
            fd,
            mode,
            closed: false,
            backend,
        }
    }

    /// Returns the configured file descriptor.
    pub fn fd(&self) -> i32 {
        self.fd
    }

    /// Returns whether this socket uses plain `Datagram` or `Dccp` semantics.
    pub fn mode(&self) -> DatagramMode {
        self.mode
    }

    /// Returns `true` if `close` has already been called.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// `vlc_datagram_Close`: closes the underlying socket and marks it closed.
    fn datagram_close(&mut self) {
        if !self.closed {
            self.backend.close();
            self.closed = true;
        }
    }

    /// `vlc_datagram_GetPollFD`: returns `fd` without modifying `ev`.
    fn datagram_get_poll_fd(&self, ev: &mut i16) -> i32 {
        let _ = ev; // no changes there
        self.fd
    }

    /// `vlc_datagram_Recv`: receives into `iov` and sets `*truncated` from `MSG_TRUNC`.
    fn datagram_recv(
        &mut self,
        iov: &mut [IoSliceMut<'_>],
        truncated: &mut bool,
    ) -> VlcResult<usize> {
        if self.closed {
            return Err(VlcError::Io("datagram socket is closed".to_string()));
        }

        let res = self.backend.recv_vectored(iov)?;
        *truncated = (res.msg_flags & MSG_TRUNC) != 0;
        Ok(res.bytes_read)
    }

    /// `vlc_datagram_Send`: sends a datagram gathered from `iov`.
    fn datagram_send(&self, iov: &[IoSlice<'_>]) -> VlcResult<usize> {
        if self.closed {
            return Err(VlcError::Io("datagram socket is closed".to_string()));
        }

        self.backend.send_vectored(iov)
    }

    /// `vlc_dccp_Recv`: distinguishes a 0-byte packet from peer hangup (`POLLHUP` -> `EPIPE`).
    fn dccp_recv(
        &mut self,
        iov: &mut [IoSliceMut<'_>],
        truncated: &mut bool,
    ) -> VlcResult<usize> {
        let ret = self.datagram_recv(iov, truncated)?;

        if ret == 0 {
            // On a connection-oriented datagram socket, recv() can return zero
            // when a zero-bytes packet was received or when the other end closed
            // the connection. Check if the socket is hung up *after* the zero read.
            let revents = self.backend.poll_revents(0, 0);
            if (revents & POLLHUP) != 0 {
                // Distinct error code matching C `errno = EPIPE; ret = -1;`.
                return Err(VlcError::Io(format!(
                    "EPIPE ({EPIPE_ERRNO}): DCCP peer closed connection"
                )));
            }
        }

        Ok(ret)
    }
}

impl VlcDtlsOperations for VlcDgramSock {
    fn close(&mut self) {
        self.datagram_close();
    }

    fn get_fd(&self, events: &mut i16) -> i32 {
        self.datagram_get_poll_fd(events)
    }

    fn readv(&mut self, iov: &mut [IoSliceMut<'_>], truncated: &mut bool) -> VlcResult<usize> {
        match self.mode {
            DatagramMode::Datagram => self.datagram_recv(iov, truncated),
            DatagramMode::Dccp => self.dccp_recv(iov, truncated),
        }
    }

    fn writev(&self, iov: &[IoSlice<'_>]) -> VlcResult<usize> {
        self.datagram_send(iov)
    }
}

impl Drop for VlcDgramSock {
    fn drop(&mut self) {
        self.datagram_close();
    }
}

/// Handle matching `struct vlc_dtls` in `vlc_dtls.h`.
pub struct VlcDtls {
    ops: Box<dyn VlcDtlsOperations>,
}

impl VlcDtls {
    /// Wraps any `VlcDtlsOperations` implementation in a `VlcDtls` handle.
    pub fn from_ops(ops: Box<dyn VlcDtlsOperations>) -> Self {
        Self { ops }
    }

    /// Mirrors `vlc_dtls_Close`.
    pub fn close(mut self) {
        self.ops.close();
    }

    /// Mirrors `vlc_dtls_GetPollFD`.
    pub fn get_poll_fd(&self, ev: &mut i16) -> i32 {
        self.ops.get_fd(ev)
    }

    /// Mirrors `vlc_dtls_Recv` for a single contiguous buffer.
    pub fn recv(&mut self, buf: &mut [u8], truncated: &mut bool) -> VlcResult<usize> {
        let mut iov = [IoSliceMut::new(buf)];
        self.ops.readv(&mut iov, truncated)
    }

    /// Vectored receive matching `dgs->ops->readv`.
    pub fn recv_iov(
        &mut self,
        iov: &mut [IoSliceMut<'_>],
        truncated: &mut bool,
    ) -> VlcResult<usize> {
        self.ops.readv(iov, truncated)
    }

    /// Mirrors `vlc_dtls_Send` for a single contiguous buffer.
    pub fn send(&self, buf: &[u8]) -> VlcResult<usize> {
        let iov = [IoSlice::new(buf)];
        self.ops.writev(&iov)
    }

    /// Vectored send matching `dgs->ops->writev`.
    pub fn send_iov(&self, iov: &[IoSlice<'_>]) -> VlcResult<usize> {
        self.ops.writev(iov)
    }
}

/// Creates a connectionless datagram `VlcDtls` handle for `fd` (`vlc_datagram_CreateFD`).
pub fn vlc_datagram_create_fd(fd: i32) -> VlcResult<VlcDtls> {
    if fd < 0 {
        return Err(VlcError::InvalidArg(format!("invalid file descriptor: {fd}")));
    }
    Ok(VlcDtls::from_ops(Box::new(VlcDgramSock::new(
        fd,
        DatagramMode::Datagram,
        Box::new(FdOnlyBackend::default()),
    ))))
}

/// Creates a connectionless datagram `VlcDtls` handle backed by a `std::net::UdpSocket`.
pub fn vlc_datagram_create_udp(fd: i32, socket: UdpSocket) -> VlcDtls {
    VlcDtls::from_ops(Box::new(VlcDgramSock::new(
        fd,
        DatagramMode::Datagram,
        Box::new(UdpDatagramBackend::new(socket)),
    )))
}

/// Creates a connectionless datagram `VlcDtls` handle with a custom `DatagramBackend`.
pub fn vlc_datagram_create_with_backend(
    fd: i32,
    backend: Box<dyn DatagramBackend>,
) -> VlcResult<VlcDtls> {
    if fd < 0 {
        return Err(VlcError::InvalidArg(format!("invalid file descriptor: {fd}")));
    }
    Ok(VlcDtls::from_ops(Box::new(VlcDgramSock::new(
        fd,
        DatagramMode::Datagram,
        backend,
    ))))
}

/// Creates a DCCP datagram `VlcDtls` handle for `fd` (`vlc_dccp_CreateFD`).
pub fn vlc_dccp_create_fd(fd: i32) -> VlcResult<VlcDtls> {
    if fd < 0 {
        return Err(VlcError::InvalidArg(format!("invalid file descriptor: {fd}")));
    }
    Ok(VlcDtls::from_ops(Box::new(VlcDgramSock::new(
        fd,
        DatagramMode::Dccp,
        Box::new(FdOnlyBackend::default()),
    ))))
}

/// Creates a DCCP datagram `VlcDtls` handle with a custom `DatagramBackend`.
pub fn vlc_dccp_create_with_backend(
    fd: i32,
    backend: Box<dyn DatagramBackend>,
) -> VlcResult<VlcDtls> {
    if fd < 0 {
        return Err(VlcError::InvalidArg(format!("invalid file descriptor: {fd}")));
    }
    Ok(VlcDtls::from_ops(Box::new(VlcDgramSock::new(
        fd,
        DatagramMode::Dccp,
        backend,
    ))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct MockState {
        rx_queue: VecDeque<(Vec<u8>, u32)>,
        tx_packets: Vec<Vec<u8>>,
        revents: i16,
        closed: bool,
    }

    struct MockBackend {
        state: Arc<Mutex<MockState>>,
    }

    impl MockBackend {
        fn new(state: Arc<Mutex<MockState>>) -> Self {
            Self { state }
        }
    }

    impl DatagramBackend for MockBackend {
        fn recv_vectored(&mut self, iov: &mut [IoSliceMut<'_>]) -> VlcResult<RecvMsgResult> {
            let mut st = self.state.lock().expect("mock lock poisoned");
            if st.closed {
                return Err(VlcError::Io("closed".to_string()));
            }
            let (pkt, flags) = st
                .rx_queue
                .pop_front()
                .ok_or_else(|| VlcError::Io("EAGAIN".to_string()))?;

            let mut offset = 0usize;
            for slice in iov.iter_mut() {
                if offset >= pkt.len() {
                    break;
                }
                let n = slice.len().min(pkt.len() - offset);
                slice[..n].copy_from_slice(&pkt[offset..offset + n]);
                offset += n;
            }
            let msg_flags = if offset < pkt.len() {
                flags | MSG_TRUNC
            } else {
                flags
            };
            Ok(RecvMsgResult {
                bytes_read: offset,
                msg_flags,
            })
        }

        fn send_vectored(&self, iov: &[IoSlice<'_>]) -> VlcResult<usize> {
            let mut st = self.state.lock().expect("mock lock poisoned");
            if st.closed {
                return Err(VlcError::Io("closed".to_string()));
            }
            let mut pkt = Vec::new();
            for s in iov {
                pkt.extend_from_slice(s);
            }
            let len = pkt.len();
            st.tx_packets.push(pkt);
            Ok(len)
        }

        fn poll_revents(&self, _events: i16, _timeout_ms: i32) -> i16 {
            self.state.lock().expect("mock lock poisoned").revents
        }

        fn close(&mut self) {
            self.state.lock().expect("mock lock poisoned").closed = true;
        }
    }

    #[test]
    fn datagram_get_poll_fd_preserves_events_and_close_updates_backend() {
        let state = Arc::new(Mutex::new(MockState::default()));
        let dgs = vlc_datagram_create_with_backend(42, Box::new(MockBackend::new(state.clone())))
            .expect("valid fd");

        let mut events = 0x0005;
        assert_eq!(dgs.get_poll_fd(&mut events), 42);
        assert_eq!(events, 0x0005);

        assert_eq!(dgs.send(b"rtp-hello").expect("send"), 9);
        assert_eq!(state.lock().unwrap().tx_packets, vec![b"rtp-hello".to_vec()]);

        dgs.close();
        assert!(state.lock().unwrap().closed);
        assert!(vlc_datagram_create_fd(-1).is_err());
    }

    #[test]
    fn datagram_recv_vectored_sets_truncated_flag_on_msg_trunc() {
        let state = Arc::new(Mutex::new(MockState::default()));
        {
            let mut st = state.lock().unwrap();
            st.rx_queue.push_back((b"ABCDEF".to_vec(), 0));
            st.rx_queue.push_back((b"1234567890".to_vec(), 0));
        }

        let mut dgs = vlc_datagram_create_with_backend(7, Box::new(MockBackend::new(state)))
            .expect("valid fd");

        let mut a = [0u8; 3];
        let mut b = [0u8; 3];
        let mut truncated = true;
        let n = dgs
            .recv_iov(&mut [IoSliceMut::new(&mut a), IoSliceMut::new(&mut b)], &mut truncated)
            .expect("exact scatter read");
        assert_eq!(n, 6);
        assert!(!truncated);
        assert_eq!(&a, b"ABC");
        assert_eq!(&b, b"DEF");

        let mut small = [0u8; 4];
        let n2 = dgs.recv(&mut small, &mut truncated).expect("truncated read");
        assert_eq!(n2, 4);
        assert!(truncated);
        assert_eq!(&small, b"1234");
    }

    #[test]
    fn dccp_recv_distinguishes_zero_byte_packet_from_pollhup_epipe() {
        let state = Arc::new(Mutex::new(MockState::default()));
        {
            let mut st = state.lock().unwrap();
            // First: genuine 0-byte packet without POLLHUP
            st.rx_queue.push_back((Vec::new(), 0));
            // Second: 0-byte read representing peer close when POLLHUP is set
            st.rx_queue.push_back((Vec::new(), 0));
        }

        let mut dgs = vlc_dccp_create_with_backend(9, Box::new(MockBackend::new(state.clone())))
            .expect("valid fd");

        let mut buf = [0u8; 16];
        let mut truncated = true;

        // Genuine 0-byte datagram succeeds with Ok(0)
        let n = dgs.recv(&mut buf, &mut truncated).expect("0-byte packet");
        assert_eq!(n, 0);
        assert!(!truncated);

        // Now simulate POLLHUP on the socket after the zero read
        state.lock().unwrap().revents = POLLHUP;
        let err = dgs
            .recv(&mut buf, &mut truncated)
            .expect_err("POLLHUP must map to EPIPE error");
        match err {
            VlcError::Io(msg) => assert!(msg.contains("EPIPE"), "unexpected msg: {msg}"),
            other => panic!("unexpected error variant: {other:?}"),
        }
    }

    #[test]
    fn fd_only_constructors_and_send_iov_behave_cleanly() {
        let mut dgs = vlc_dccp_create_fd(11).expect("valid fd");
        let mut ev = 0x0001;
        assert_eq!(dgs.get_poll_fd(&mut ev), 11);
        assert_eq!(ev, 0x0001);

        let mut buf = [0u8; 8];
        let mut truncated = false;
        assert!(matches!(dgs.recv(&mut buf, &mut truncated), Err(VlcError::Unsupported(_))));
        assert!(matches!(
            dgs.send_iov(&[IoSlice::new(b"hi"), IoSlice::new(b"!")]),
            Err(VlcError::Unsupported(_))
        ));
    }
}
