//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_streamwrapper.h`.
//!
//! Upstream copyright & license provenance:
//! - Source: `modules/demux/mpeg/ts_streamwrapper.h` (`ts_streamwrapper.c`: Stream filter source wrapper)
//! - Copyright (C) 2020 VideoLabs, VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! In VLC's MPEG-TS demuxer, `ts_stream_wrapper_New(demuxstream)` creates a non-owning
//! `stream_t` facade around the demuxer's underlying input stream so that stream filters
//! (such as `aribcam`) can be stacked on top of it without taking ownership of or
//! destroying `demuxstream` when the wrapper/filter chain is torn down.

use crate::prelude::{VlcError, VlcFrame, VlcResult, VlcTick, VlcValue};

/// Capability mask mirroring which function pointers (`pf_read`, `pf_control`,
/// `pf_seek`, `pf_block`) are non-NULL on the wrapped `demuxstream`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct StreamCapabilities {
    pub has_read: bool,
    pub has_control: bool,
    pub has_seek: bool,
    pub has_block: bool,
}

impl StreamCapabilities {
    /// Returns a capability set with all stream callbacks enabled.
    pub const fn all() -> Self {
        Self {
            has_read: true,
            has_control: true,
            has_seek: true,
            has_block: true,
        }
    }

    /// Returns a capability set with no stream callbacks enabled.
    pub const fn none() -> Self {
        Self {
            has_read: false,
            has_control: false,
            has_seek: false,
            has_block: false,
        }
    }
}

/// Safe representation of variadic `va_list` arguments passed to `pf_control`.
#[derive(Debug, Clone, PartialEq)]
pub enum StreamControlArg {
    None,
    Bool(bool),
    U64(u64),
    I64(i64),
    Tick(VlcTick),
    Value(VlcValue),
    Bytes(Vec<u8>),
}

/// Abstract stream interface mirroring VLC's `stream_t` operations wrapped by
/// `modules/demux/mpeg/ts_streamwrapper.h`.
pub trait TsStreamSource {
    /// Reports which callbacks are available on this stream (`pf_read`, `pf_control`,
    /// `pf_seek`, `pf_block`).
    fn capabilities(&self) -> StreamCapabilities {
        StreamCapabilities::all()
    }

    /// Mirrors `pf_read(stream_t *s, void *buf, size_t len) -> ssize_t`.
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Mirrors `pf_block(stream_t *s, bool *restrict eof) -> block_t *`.
    fn read_block(&mut self, eof: &mut bool) -> VlcResult<Option<VlcFrame>>;

    /// Mirrors `pf_seek(stream_t *s, uint64_t pos) -> int`.
    fn seek(&mut self, pos: u64) -> VlcResult<()>;

    /// Mirrors `pf_control(stream_t *s, int i_query, va_list va) -> int`.
    fn control(&mut self, query: i32, arg: &mut StreamControlArg) -> VlcResult<()>;
}

/// Non-owning stream wrapper mirroring `stream_t` returned by `ts_stream_wrapper_New`.
///
/// Mirrors VLC invariants:
/// - `p_sys` borrows `demuxstream` without owning or destroying it on teardown.
/// - `s->s = s` (self-sourced wrapper marker, exposed via [`Self::is_self_sourced`]).
/// - Only callbacks present on `demuxstream` at creation time are wired/enabled.
pub struct TsStreamWrapper<'a, S: TsStreamSource + ?Sized> {
    demuxstream: &'a mut S,
    caps: StreamCapabilities,
    self_sourced: bool,
}

impl<'a, S: TsStreamSource + ?Sized> TsStreamWrapper<'a, S> {
    /// Creates a new non-owning wrapper around `demuxstream` (`ts_stream_wrapper_New`).
    pub fn new(demuxstream: &'a mut S) -> Self {
        let caps = demuxstream.capabilities();
        Self {
            demuxstream,
            caps,
            self_sourced: true,
        }
    }

    /// Returns the forwarded callback capabilities captured from `demuxstream`.
    pub const fn capabilities(&self) -> StreamCapabilities {
        self.caps
    }

    /// Mirrors `s->s = s` in `ts_stream_wrapper_New`, marking this wrapper as
    /// self-sourced so downstream filter teardown does not destroy `demuxstream`.
    pub const fn is_self_sourced(&self) -> bool {
        self.self_sourced
    }

    /// Returns an immutable reference to the wrapped `demuxstream` (`s->p_sys`).
    pub fn inner(&self) -> &S {
        self.demuxstream
    }

    /// Returns a mutable reference to the wrapped `demuxstream` (`s->p_sys`).
    pub fn inner_mut(&mut self) -> &mut S {
        self.demuxstream
    }

    /// Non-owning destroy (`ts_stream_wrapper_Destroy`), leaving `demuxstream` intact.
    pub fn destroy(self) {
        // Intentional no-op on `demuxstream`, matching `VLC_UNUSED(s)`.
    }
}

impl<S: TsStreamSource + ?Sized> TsStreamSource for TsStreamWrapper<'_, S> {
    fn capabilities(&self) -> StreamCapabilities {
        self.caps
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        ts_stream_wrapper_read(self, buf)
    }

    fn read_block(&mut self, eof: &mut bool) -> VlcResult<Option<VlcFrame>> {
        ts_stream_wrapper_read_block(self, eof)
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        ts_stream_wrapper_seek(self, pos)
    }

    fn control(&mut self, query: i32, arg: &mut StreamControlArg) -> VlcResult<()> {
        ts_stream_wrapper_control(self, query, arg)
    }
}

/// Forwards a stream control query to the wrapped `demuxstream` (`ts_stream_wrapper_Control`).
///
/// Returns `VlcError::Unsupported` if `demuxstream` did not expose `pf_control`
/// when the wrapper was created.
pub fn ts_stream_wrapper_control<S: TsStreamSource + ?Sized>(
    s: &mut TsStreamWrapper<'_, S>,
    query: i32,
    arg: &mut StreamControlArg,
) -> VlcResult<()> {
    if !s.caps.has_control {
        return Err(VlcError::Unsupported(
            "ts_stream_wrapper: control callback not available".to_string(),
        ));
    }
    s.demuxstream.control(query, arg)
}

/// Forwards a byte read to the wrapped `demuxstream` (`ts_stream_wrapper_Read`).
///
/// Returns `VlcError::Unsupported` if `demuxstream` did not expose `pf_read`
/// when the wrapper was created.
pub fn ts_stream_wrapper_read<S: TsStreamSource + ?Sized>(
    s: &mut TsStreamWrapper<'_, S>,
    buf: &mut [u8],
) -> VlcResult<usize> {
    if !s.caps.has_read {
        return Err(VlcError::Unsupported(
            "ts_stream_wrapper: read callback not available".to_string(),
        ));
    }
    s.demuxstream.read(buf)
}

/// Forwards a block read to the wrapped `demuxstream` (`ts_stream_wrapper_ReadBlock`).
///
/// Returns `VlcError::Unsupported` if `demuxstream` did not expose `pf_block`
/// when the wrapper was created.
pub fn ts_stream_wrapper_read_block<S: TsStreamSource + ?Sized>(
    s: &mut TsStreamWrapper<'_, S>,
    eof: &mut bool,
) -> VlcResult<Option<VlcFrame>> {
    if !s.caps.has_block {
        return Err(VlcError::Unsupported(
            "ts_stream_wrapper: block callback not available".to_string(),
        ));
    }
    s.demuxstream.read_block(eof)
}

/// Forwards a byte-offset seek to the wrapped `demuxstream` (`ts_stream_wrapper_Seek`).
///
/// Returns `VlcError::Unsupported` if `demuxstream` did not expose `pf_seek`
/// when the wrapper was created.
pub fn ts_stream_wrapper_seek<S: TsStreamSource + ?Sized>(
    s: &mut TsStreamWrapper<'_, S>,
    pos: u64,
) -> VlcResult<()> {
    if !s.caps.has_seek {
        return Err(VlcError::Unsupported(
            "ts_stream_wrapper: seek callback not available".to_string(),
        ));
    }
    s.demuxstream.seek(pos)
}

/// Destroys the stream wrapper without destroying the underlying `demuxstream`
/// (`ts_stream_wrapper_Destroy`).
pub fn ts_stream_wrapper_destroy<S: TsStreamSource + ?Sized>(s: TsStreamWrapper<'_, S>) {
    s.destroy();
}

/// Creates a new stream wrapper around `demuxstream` (`ts_stream_wrapper_New`).
pub fn ts_stream_wrapper_new<S: TsStreamSource + ?Sized>(
    demuxstream: &mut S,
) -> TsStreamWrapper<'_, S> {
    TsStreamWrapper::new(demuxstream)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct MockDemuxStream {
        caps: StreamCapabilities,
        data: Vec<u8>,
        pos: usize,
        blocks: VecDeque<VlcFrame>,
        seek_calls: usize,
        control_calls: usize,
        read_calls: usize,
        block_calls: usize,
        can_seek: bool,
        fail_next_read: bool,
    }

    impl MockDemuxStream {
        fn new(caps: StreamCapabilities, data: Vec<u8>) -> Self {
            Self {
                caps,
                data,
                pos: 0,
                blocks: VecDeque::new(),
                seek_calls: 0,
                control_calls: 0,
                read_calls: 0,
                block_calls: 0,
                can_seek: caps.has_seek,
                fail_next_read: false,
            }
        }
    }

    impl TsStreamSource for MockDemuxStream {
        fn capabilities(&self) -> StreamCapabilities {
            self.caps
        }

        fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
            self.read_calls += 1;
            if self.fail_next_read {
                self.fail_next_read = false;
                return Err(VlcError::Io("simulated read error".to_string()));
            }
            let remaining = self.data.len().saturating_sub(self.pos);
            let n = remaining.min(buf.len());
            buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
            self.pos += n;
            Ok(n)
        }

        fn read_block(&mut self, eof: &mut bool) -> VlcResult<Option<VlcFrame>> {
            self.block_calls += 1;
            if let Some(frame) = self.blocks.pop_front() {
                *eof = false;
                Ok(Some(frame))
            } else {
                *eof = true;
                Ok(None)
            }
        }

        fn seek(&mut self, pos: u64) -> VlcResult<()> {
            self.seek_calls += 1;
            let pos_usize = usize::try_from(pos)
                .map_err(|_| VlcError::InvalidArg("seek overflow".to_string()))?;
            if pos_usize > self.data.len() {
                return Err(VlcError::InvalidArg("seek past end".to_string()));
            }
            self.pos = pos_usize;
            Ok(())
        }

        fn control(&mut self, query: i32, arg: &mut StreamControlArg) -> VlcResult<()> {
            self.control_calls += 1;
            match query {
                0 => {
                    *arg = StreamControlArg::Bool(self.can_seek);
                    Ok(())
                }
                1 => {
                    *arg = StreamControlArg::U64(self.data.len() as u64);
                    Ok(())
                }
                _ => Err(VlcError::Unsupported(format!("unknown query {query}"))),
            }
        }
    }

    #[test]
    fn wrapper_forwards_operations_and_destroy_is_non_owning() {
        let mut demux = MockDemuxStream::new(StreamCapabilities::all(), b"TS_STREAM_DATA".to_vec());
        {
            let mut wrapper = ts_stream_wrapper_new(&mut demux);
            assert!(wrapper.is_self_sourced());
            assert_eq!(wrapper.capabilities(), StreamCapabilities::all());

            let mut buf = [0u8; 2];
            assert_eq!(ts_stream_wrapper_read(&mut wrapper, &mut buf).unwrap(), 2);
            assert_eq!(&buf, b"TS");

            ts_stream_wrapper_seek(&mut wrapper, 3).unwrap();
            let mut rest = [0u8; 6];
            assert_eq!(ts_stream_wrapper_read(&mut wrapper, &mut rest).unwrap(), 6);
            assert_eq!(&rest, b"STREAM");

            let mut arg = StreamControlArg::None;
            ts_stream_wrapper_control(&mut wrapper, 1, &mut arg).unwrap();
            assert_eq!(arg, StreamControlArg::U64(14));

            ts_stream_wrapper_destroy(wrapper);
        }

        // Underlying stream remains intact after wrapper destruction.
        assert_eq!(demux.pos, 9);
        assert_eq!(demux.read_calls, 2);
        assert_eq!(demux.seek_calls, 1);
        assert_eq!(demux.control_calls, 1);
    }

    #[test]
    fn wrapper_respects_disabled_capabilities() {
        let caps = StreamCapabilities {
            has_read: true,
            has_control: false,
            has_seek: false,
            has_block: false,
        };
        let mut demux = MockDemuxStream::new(caps, vec![0x47, 0x00, 0x00, 0x10]);
        let mut wrapper = ts_stream_wrapper_new(&mut demux);
        assert_eq!(wrapper.capabilities(), caps);

        let mut buf = [0u8; 4];
        assert_eq!(wrapper.read(&mut buf).unwrap(), 4);
        assert_eq!(buf, [0x47, 0x00, 0x00, 0x10]);

        let mut eof = false;
        assert!(matches!(wrapper.read_block(&mut eof), Err(VlcError::Unsupported(_))));
        assert!(matches!(wrapper.seek(0), Err(VlcError::Unsupported(_))));
        let mut arg = StreamControlArg::None;
        assert!(matches!(wrapper.control(0, &mut arg), Err(VlcError::Unsupported(_))));

        // Disabled callbacks must never be dispatched to the underlying stream.
        assert_eq!(demux.read_calls, 1);
        assert_eq!(demux.block_calls, 0);
        assert_eq!(demux.seek_calls, 0);
        assert_eq!(demux.control_calls, 0);
    }

    #[test]
    fn wrapper_block_mode_tracks_eof() {
        let caps = StreamCapabilities {
            has_read: false,
            has_control: true,
            has_seek: false,
            has_block: true,
        };
        let mut demux = MockDemuxStream::new(caps, Vec::new());
        let mut pkt = VlcFrame::new(vec![0x47; 188]);
        pkt.pts = 90_000;
        demux.blocks.push_back(pkt.clone());

        let mut wrapper = ts_stream_wrapper_new(&mut demux);
        let mut eof = true;
        let out = ts_stream_wrapper_read_block(&mut wrapper, &mut eof).unwrap();
        assert!(!eof);
        assert_eq!(out, Some(pkt));

        let out_end = ts_stream_wrapper_read_block(&mut wrapper, &mut eof).unwrap();
        assert!(eof);
        assert_eq!(out_end, None);
    }

    #[test]
    fn wrapper_propagates_errors_and_composes() {
        let mut demux = MockDemuxStream::new(StreamCapabilities::all(), vec![1, 2, 3, 4]);
        demux.fail_next_read = true;

        let mut outer_inner = ts_stream_wrapper_new(&mut demux);
        let mut nested = ts_stream_wrapper_new(&mut outer_inner);

        let mut buf = [0u8; 4];
        assert!(matches!(nested.read(&mut buf), Err(VlcError::Io(_))));
        assert_eq!(nested.read(&mut buf).unwrap(), 4);
        assert_eq!(buf, [1, 2, 3, 4]);
        assert!(matches!(nested.seek(99), Err(VlcError::InvalidArg(_))));
    }
}
