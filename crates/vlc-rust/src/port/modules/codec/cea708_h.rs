//! Pure-Rust port of `videolan/vlc` header `modules/codec/cea708.h`.
//!
//! CEA-708 DTVCC demuxer and decoder interface definitions.
//!
//! Upstream provenance:
//! - Source: `modules/codec/cea708.h` (videolan/vlc)
//! - Copyright © 2017 Videolabs, VideoLAN and VLC authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::{VlcError, VlcResult, VlcTick};

/// Maximum DTVCC packet size in bytes (`CEA708_DTVCC_MAX_PKT_SIZE`).
pub const CEA708_DTVCC_MAX_PKT_SIZE: usize = 128;

/// Size in bytes of a single CEA-708 closed-caption data triplet (`data[3]`).
pub const CEA708_CC_TRIPLET_SIZE: usize = 3;

/// Fixed-size 3-byte CEA-708 closed-caption triplet passed to the DTVCC demuxer.
pub type CcTriplet = [u8; CEA708_CC_TRIPLET_SIZE];

/// Boxed callback type corresponding to C `service_data_hdlr_t`.
pub type ServiceDataHdlr<'a> = Box<dyn FnMut(u8, VlcTick, &[u8]) + 'a>;

/// Callback interface corresponding to `service_data_hdlr_t`.
///
/// Invoked by a DTVCC demuxer whenever a complete service data block is extracted
/// for service identifier `sid` at presentation timestamp `pts`.
pub trait ServiceDataHandler {
    /// Handles a demuxed CEA-708 service data payload.
    fn handle(&mut self, sid: u8, pts: VlcTick, data: &[u8]);
}

impl<F> ServiceDataHandler for F
where
    F: FnMut(u8, VlcTick, &[u8]),
{
    fn handle(&mut self, sid: u8, pts: VlcTick, data: &[u8]) {
        self(sid, pts, data);
    }
}

/// Owned CEA-708 service data payload bounded by [`CEA708_DTVCC_MAX_PKT_SIZE`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceDataPacket {
    /// Service identifier (`i_sid`).
    pub sid: u8,
    /// Presentation timestamp (`vlc_tick_t`).
    pub pts: VlcTick,
    /// Service payload bytes (at most `CEA708_DTVCC_MAX_PKT_SIZE` bytes).
    pub data: Vec<u8>,
}

impl ServiceDataPacket {
    /// Constructs a validated service data packet, rejecting payloads exceeding
    /// [`CEA708_DTVCC_MAX_PKT_SIZE`].
    pub fn new(sid: u8, pts: VlcTick, data: Vec<u8>) -> VlcResult<Self> {
        if data.len() > CEA708_DTVCC_MAX_PKT_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "CEA-708 DTVCC packet size {} exceeds maximum {}",
                data.len(),
                CEA708_DTVCC_MAX_PKT_SIZE
            )));
        }
        Ok(Self { sid, pts, data })
    }
}

/// Interface contract for the CEA-708 DTVCC services demuxer (`cea708_demux_t`).
///
/// Corresponds to `CEA708_DTVCC_Demuxer_Push` and `CEA708_DTVCC_Demuxer_Flush`;
/// resource cleanup (`CEA708_DTVCC_Demuxer_Release`) is handled via `Drop`.
pub trait Cea708DtvccDemux {
    /// Pushes a 3-byte closed-caption data triplet at timestamp `pts`.
    fn push(&mut self, pts: VlcTick, data: CcTriplet);

    /// Flushes any buffered partial DTVCC packet state.
    fn flush(&mut self);
}

/// Interface contract for the CEA-708 DTVCC services decoder (`cea708_t`).
///
/// Corresponds to `CEA708_Decoder_Push` and `CEA708_Decoder_Flush`;
/// resource cleanup (`CEA708_Decoder_Release`) is handled via `Drop`.
pub trait Cea708Decoder {
    /// Pushes a CEA-708 service data block at timestamp `pts`.
    fn push(&mut self, pts: VlcTick, data: &[u8]);

    /// Flushes decoder state and any pending subtitle output.
    fn flush(&mut self);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prelude::{VLC_TICK_0, VLC_TICK_INVALID, vlc_tick_from_ms};

    #[test]
    fn constants_match_upstream_header() {
        assert_eq!(CEA708_DTVCC_MAX_PKT_SIZE, 128);
        assert_eq!(CEA708_CC_TRIPLET_SIZE, 3);
    }

    #[test]
    fn service_data_handler_closure_and_boxed_alias() {
        let mut received: Vec<(u8, VlcTick, Vec<u8>)> = Vec::new();
        {
            let mut handler = |sid: u8, pts: VlcTick, data: &[u8]| {
                received.push((sid, pts, data.to_vec()));
            };
            handler.handle(1, VLC_TICK_0, &[0xAA, 0xBB]);
        }
        assert_eq!(received, vec![(1, VLC_TICK_0, vec![0xAA, 0xBB])]);

        let mut boxed_calls = 0usize;
        {
            let mut boxed: ServiceDataHdlr<'_> = Box::new(|sid, pts, data| {
                assert_eq!(sid, 2);
                assert_eq!(pts, vlc_tick_from_ms(40));
                assert_eq!(data, &[0x01, 0x02, 0x03]);
                boxed_calls += 1;
            });
            boxed(2, vlc_tick_from_ms(40), &[0x01, 0x02, 0x03]);
        }
        assert_eq!(boxed_calls, 1);
    }

    #[test]
    fn service_data_packet_enforces_max_pkt_size() {
        let empty = ServiceDataPacket::new(0, VLC_TICK_INVALID, Vec::new())
            .expect("empty packet should be valid");
        assert!(empty.data.is_empty());

        let max_payload = vec![0x5Au8; CEA708_DTVCC_MAX_PKT_SIZE];
        let max_pkt = ServiceDataPacket::new(3, vlc_tick_from_ms(100), max_payload)
            .expect("128-byte packet should be accepted");
        assert_eq!(max_pkt.sid, 3);
        assert_eq!(max_pkt.data.len(), CEA708_DTVCC_MAX_PKT_SIZE);

        let oversized = vec![0xFFu8; CEA708_DTVCC_MAX_PKT_SIZE + 1];
        let err = ServiceDataPacket::new(3, vlc_tick_from_ms(100), oversized)
            .expect_err("129-byte packet must be rejected");
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn demux_and_decoder_traits_push_and_flush() {
        use std::cell::RefCell;

        struct MockDemux<H> {
            handler: H,
            pending: Vec<u8>,
            last_pts: VlcTick,
            flushed: bool,
        }

        impl<H: ServiceDataHandler> Cea708DtvccDemux for MockDemux<H> {
            fn push(&mut self, pts: VlcTick, data: CcTriplet) {
                self.flushed = false;
                self.last_pts = pts;
                self.pending.extend_from_slice(&data[1..]);
                if self.pending.len() >= 4 {
                    self.handler.handle(1, pts, &self.pending);
                    self.pending.clear();
                }
            }

            fn flush(&mut self) {
                self.pending.clear();
                self.last_pts = VLC_TICK_INVALID;
                self.flushed = true;
            }
        }

        struct MockDecoder {
            bytes_seen: usize,
            flush_count: usize,
        }

        impl Cea708Decoder for MockDecoder {
            fn push(&mut self, _pts: VlcTick, data: &[u8]) {
                self.bytes_seen += data.len();
            }

            fn flush(&mut self) {
                self.flush_count += 1;
            }
        }

        let decoder = RefCell::new(MockDecoder {
            bytes_seen: 0,
            flush_count: 0,
        });
        let mut demux = MockDemux {
            handler: |_sid: u8, pts: VlcTick, data: &[u8]| {
                decoder.borrow_mut().push(pts, data);
            },
            pending: Vec::new(),
            last_pts: VLC_TICK_INVALID,
            flushed: false,
        };

        let pts = vlc_tick_from_ms(33);
        demux.push(pts, [0xFF, 0x10, 0x20]);
        assert_eq!(decoder.borrow().bytes_seen, 0);
        demux.push(pts, [0xFE, 0x30, 0x40]);
        assert_eq!(demux.last_pts, pts);
        assert_eq!(decoder.borrow().bytes_seen, 4);

        demux.push(pts, [0xFE, 0x50, 0x60]);
        demux.flush();
        assert!(demux.flushed);
        assert_eq!(demux.last_pts, VLC_TICK_INVALID);
        assert!(demux.pending.is_empty());

        decoder.borrow_mut().flush();
        assert_eq!(decoder.borrow().flush_count, 1);
    }
}
