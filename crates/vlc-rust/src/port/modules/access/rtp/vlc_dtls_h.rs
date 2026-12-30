//! Pure-Rust port of `videolan/vlc` `modules/access/rtp/vlc_dtls.h`.
//!
//! Upstream provenance:
//! - File: `modules/access/rtp/vlc_dtls.h` (`VLC_DATAGRAM_SOCKET_H`)
//! - Copyright (C) 2020 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Defines the datagram / DTLS socket abstraction (`vlc_dtls` and
//! `vlc_dtls_operations`) along with its inline helper operations
//! (`vlc_dtls_Close`, `vlc_dtls_GetPollFD`, `vlc_dtls_Recv`, `vlc_dtls_Send`)
//! and FD-backed factory interface (`vlc_datagram_CreateFD`,
//! `vlc_dccp_CreateFD`).

use std::fmt;
use std::io::{IoSlice, IoSliceMut};

use crate::prelude::*;

/// Transport kind for FD-backed datagram sockets declared in `vlc_dtls.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcDtlsTransportKind {
    /// Connectionless datagram socket (`vlc_datagram_CreateFD`).
    Datagram,
    /// Datagram Congestion Control Protocol socket (`vlc_dccp_CreateFD`).
    Dccp,
}

/// Operations table for a datagram / DTLS socket (`struct vlc_dtls_operations`).
pub trait VlcDtlsOperations: Send {
    /// Closes the datagram socket and releases underlying resources (`close`).
    fn close(&mut self);

    /// Returns the underlying pollable file descriptor and updates `events`
    /// with the poll event mask (`get_fd`).
    fn get_fd(&mut self, events: &mut i16) -> VlcResult<i32>;

    /// Receives a single datagram into scatter buffers `iov`, setting
    /// `*truncated = true` if the datagram exceeded total buffer capacity (`readv`).
    fn readv(&mut self, iov: &mut [IoSliceMut<'_>], truncated: &mut bool) -> VlcResult<usize>;

    /// Sends a single datagram gathered from `iov` (`writev`).
    fn writev(&mut self, iov: &[IoSlice<'_>]) -> VlcResult<usize>;
}

/// Factory trait corresponding to the `vlc_datagram_CreateFD` and
/// `vlc_dccp_CreateFD` declarations in `vlc_dtls.h`.
pub trait VlcDtlsFdFactory {
    /// Wraps an existing datagram file descriptor (`vlc_datagram_CreateFD`).
    fn datagram_create_fd(&self, fd: i32) -> VlcResult<VlcDtls>;

    /// Wraps an existing DCCP file descriptor (`vlc_dccp_CreateFD`).
    fn dccp_create_fd(&self, fd: i32) -> VlcResult<VlcDtls>;
}

/// Datagram / DTLS socket handle (`struct vlc_dtls`).
pub struct VlcDtls {
    ops: Option<Box<dyn VlcDtlsOperations>>,
}

impl VlcDtls {
    /// Creates a new `VlcDtls` handle from a boxed operations implementation.
    pub fn new(ops: Box<dyn VlcDtlsOperations>) -> Self {
        Self { ops: Some(ops) }
    }

    /// Creates a new `VlcDtls` handle from any concrete `VlcDtlsOperations` type.
    pub fn from_ops<O: VlcDtlsOperations + 'static>(ops: O) -> Self {
        Self::new(Box::new(ops))
    }

    /// Returns `true` if the socket has been closed.
    pub fn is_closed(&self) -> bool {
        self.ops.is_none()
    }

    /// Closes the socket if still open (`vlc_dtls_Close`).
    pub fn close(&mut self) {
        if let Some(mut ops) = self.ops.take() {
            ops.close();
        }
    }

    /// Queries the pollable file descriptor and event mask (`vlc_dtls_GetPollFD`).
    pub fn get_poll_fd(&mut self, events: &mut i16) -> VlcResult<i32> {
        let ops = self
            .ops
            .as_mut()
            .ok_or_else(|| VlcError::Io("datagram socket is closed".to_string()))?;
        ops.get_fd(events)
    }

    /// Receives a datagram into scatter buffers (`ops->readv`).
    pub fn readv(&mut self, iov: &mut [IoSliceMut<'_>], truncated: &mut bool) -> VlcResult<usize> {
        let ops = self
            .ops
            .as_mut()
            .ok_or_else(|| VlcError::Io("datagram socket is closed".to_string()))?;
        ops.readv(iov, truncated)
    }

    /// Sends a datagram from gather buffers (`ops->writev`).
    pub fn writev(&mut self, iov: &[IoSlice<'_>]) -> VlcResult<usize> {
        let ops = self
            .ops
            .as_mut()
            .ok_or_else(|| VlcError::Io("datagram socket is closed".to_string()))?;
        ops.writev(iov)
    }

    /// Receives a single datagram into a contiguous buffer (`vlc_dtls_Recv`).
    pub fn recv(&mut self, buf: &mut [u8], truncated: &mut bool) -> VlcResult<usize> {
        let mut iov = [IoSliceMut::new(buf)];
        self.readv(&mut iov, truncated)
    }

    /// Sends a single datagram from a contiguous buffer (`vlc_dtls_Send`).
    pub fn send(&mut self, buf: &[u8]) -> VlcResult<usize> {
        let iov = [IoSlice::new(buf)];
        self.writev(&iov)
    }
}

impl Drop for VlcDtls {
    fn drop(&mut self) {
        self.close();
    }
}

impl fmt::Debug for VlcDtls {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcDtls")
            .field("closed", &self.is_closed())
            .finish()
    }
}

/// Closes a datagram socket (`vlc_dtls_Close`).
pub fn vlc_dtls_close(dgs: &mut VlcDtls) {
    dgs.close();
}

/// Retrieves the poll file descriptor and requested event mask (`vlc_dtls_GetPollFD`).
pub fn vlc_dtls_get_poll_fd(dgs: &mut VlcDtls, events: &mut i16) -> VlcResult<i32> {
    dgs.get_poll_fd(events)
}

/// Receives a datagram into `buf`, reporting truncation via `truncated` (`vlc_dtls_Recv`).
pub fn vlc_dtls_recv(dgs: &mut VlcDtls, buf: &mut [u8], truncated: &mut bool) -> VlcResult<usize> {
    dgs.recv(buf, truncated)
}

/// Sends `buf` as a single datagram (`vlc_dtls_Send`).
pub fn vlc_dtls_send(dgs: &mut VlcDtls, buf: &[u8]) -> VlcResult<usize> {
    dgs.send(buf)
}

/// Creates an FD-backed datagram socket using the provided factory (`vlc_datagram_CreateFD`).
pub fn vlc_datagram_create_fd<F: VlcDtlsFdFactory>(factory: &F, fd: i32) -> VlcResult<VlcDtls> {
    factory.datagram_create_fd(fd)
}

/// Creates an FD-backed DCCP socket using the provided factory (`vlc_dccp_CreateFD`).
pub fn vlc_dccp_create_fd<F: VlcDtlsFdFactory>(factory: &F, fd: i32) -> VlcResult<VlcDtls> {
    factory.dccp_create_fd(fd)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const POLL_IN: i16 = 0x0001;
    const POLL_OUT: i16 = 0x0004;

    struct LoopbackDatagram {
        fd: i32,
        queue: VecDeque<Vec<u8>>,
        close_count: Arc<AtomicUsize>,
    }

    impl LoopbackDatagram {
        fn new(fd: i32, close_count: Arc<AtomicUsize>) -> Self {
            Self {
                fd,
                queue: VecDeque::new(),
                close_count,
            }
        }
    }

    impl VlcDtlsOperations for LoopbackDatagram {
        fn close(&mut self) {
            self.close_count.fetch_add(1, Ordering::SeqCst);
            self.queue.clear();
        }

        fn get_fd(&mut self, events: &mut i16) -> VlcResult<i32> {
            *events = POLL_OUT | if self.queue.is_empty() { 0 } else { POLL_IN };
            Ok(self.fd)
        }

        fn readv(&mut self, iov: &mut [IoSliceMut<'_>], truncated: &mut bool) -> VlcResult<usize> {
            let pkt = self
                .queue
                .pop_front()
                .ok_or_else(|| VlcError::Io("would block".to_string()))?;
            let mut offset = 0usize;
            for slice in iov.iter_mut() {
                if offset >= pkt.len() {
                    break;
                }
                let take = (pkt.len() - offset).min(slice.len());
                slice[..take].copy_from_slice(&pkt[offset..offset + take]);
                offset += take;
            }
            *truncated = offset < pkt.len();
            Ok(offset)
        }

        fn writev(&mut self, iov: &[IoSlice<'_>]) -> VlcResult<usize> {
            let total: usize = iov.iter().map(|s| s.len()).sum();
            let mut pkt = Vec::with_capacity(total);
            for slice in iov {
                pkt.extend_from_slice(slice);
            }
            self.queue.push_back(pkt);
            Ok(total)
        }
    }

    #[test]
    fn test_send_and_recv_single_datagram() {
        let closes = Arc::new(AtomicUsize::new(0));
        let mut dtls = VlcDtls::from_ops(LoopbackDatagram::new(42, Arc::clone(&closes)));

        let sent = vlc_dtls_send(&mut dtls, b"hello-dtls").expect("send should succeed");
        assert_eq!(sent, 10);

        let mut buf = [0u8; 32];
        let mut truncated = true;
        let recvd = vlc_dtls_recv(&mut dtls, &mut buf, &mut truncated).expect("recv should succeed");
        assert_eq!(recvd, 10);
        assert!(!truncated);
        assert_eq!(&buf[..recvd], b"hello-dtls");
    }

    #[test]
    fn test_recv_reports_truncation() {
        let closes = Arc::new(AtomicUsize::new(0));
        let mut dtls = VlcDtls::from_ops(LoopbackDatagram::new(7, Arc::clone(&closes)));

        vlc_dtls_send(&mut dtls, b"0123456789").expect("send should succeed");

        let mut small = [0u8; 4];
        let mut truncated = false;
        let n = vlc_dtls_recv(&mut dtls, &mut small, &mut truncated).expect("recv should succeed");
        assert_eq!(n, 4);
        assert!(truncated);
        assert_eq!(&small, b"0123");
    }

    #[test]
    fn test_vectored_readv_and_writev() {
        let closes = Arc::new(AtomicUsize::new(0));
        let mut dtls = VlcDtls::from_ops(LoopbackDatagram::new(9, Arc::clone(&closes)));

        let hdr = b"RTP:";
        let body = b"payload";
        let iov_out = [IoSlice::new(hdr), IoSlice::new(body)];
        let written = dtls.writev(&iov_out).expect("writev should succeed");
        assert_eq!(written, hdr.len() + body.len());

        let mut p1 = [0u8; 4];
        let mut p2 = [0u8; 16];
        let mut iov_in = [IoSliceMut::new(&mut p1), IoSliceMut::new(&mut p2)];
        let mut truncated = true;
        let read = dtls.readv(&mut iov_in, &mut truncated).expect("readv should succeed");
        assert_eq!(read, 11);
        assert!(!truncated);
        assert_eq!(&p1, b"RTP:");
        assert_eq!(&p2[..7], b"payload");
    }

    #[test]
    fn test_poll_fd_close_and_drop_idempotency() {
        let closes = Arc::new(AtomicUsize::new(0));
        {
            let mut dtls = VlcDtls::from_ops(LoopbackDatagram::new(15, Arc::clone(&closes)));
            let mut events = 0;
            assert_eq!(vlc_dtls_get_poll_fd(&mut dtls, &mut events).unwrap(), 15);
            assert_eq!(events, POLL_OUT);

            vlc_dtls_send(&mut dtls, b"ping").unwrap();
            assert_eq!(vlc_dtls_get_poll_fd(&mut dtls, &mut events).unwrap(), 15);
            assert_eq!(events, POLL_OUT | POLL_IN);

            vlc_dtls_close(&mut dtls);
            assert!(dtls.is_closed());
            assert_eq!(closes.load(Ordering::SeqCst), 1);

            let mut dummy = [0u8; 4];
            let mut trunc = false;
            assert!(matches!(
                vlc_dtls_recv(&mut dtls, &mut dummy, &mut trunc),
                Err(VlcError::Io(_))
            ));
            assert!(matches!(vlc_dtls_send(&mut dtls, b"x"), Err(VlcError::Io(_))));
        }
        // Drop after explicit close must not call ops.close() a second time.
        assert_eq!(closes.load(Ordering::SeqCst), 1);
    }
}
