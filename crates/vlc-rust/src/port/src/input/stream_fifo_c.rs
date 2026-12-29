//! Pure-Rust port of `videolan/vlc` `src/input/stream_fifo.c`.
//!
//! Copyright (C) 2016 Rémi Denis-Courmont (upstream VLC implementation)
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), preserving upstream `videolan/vlc` provenance.
//!
//! Implements an in-memory anonymous pipe / FIFO stream (`vlc_stream_fifo_t`)
//! connecting a producer (`VlcStreamFifo`) and a non-seekable consumer stream
//! (`VlcStreamFifoReader`) via a thread-safe killable block queue.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use crate::prelude::*;

/// Default PTS delay from upstream `include/vlc_config.h`:
/// `#define DEFAULT_PTS_DELAY VLC_TICK_FROM_MS(300)`
pub const DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

/// Stream control queries mirroring `enum stream_query_e` in `include/vlc_stream.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum StreamQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    CanDownload,
    GetSize,
    GetMtime,
    GetPtsDelay,
    GetTitleInfo,
    GetTitle,
    GetSeekpoint,
    GetMeta,
    GetContentType,
    GetSignal,
    GetTags,
    GetType,
    SetPauseState,
    SetTitle,
    SetSeekpoint,
    SetRecordState,
    SetPrivateIdState,
    SetPrivateIdCa,
    GetPrivateIdState,
}

/// Typed reply returned by [`VlcStreamFifoReader::control`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamControlValue {
    Bool(bool),
    Tick(VlcTick),
}

#[derive(Debug)]
struct FifoQueueState {
    queue: VecDeque<VlcFrame>,
    eof: bool,
}

#[derive(Debug)]
struct FifoShared {
    state: Mutex<FifoQueueState>,
    wait: Condvar,
}

impl FifoShared {
    fn new() -> Self {
        Self {
            state: Mutex::new(FifoQueueState {
                queue: VecDeque::new(),
                eof: false,
            }),
            wait: Condvar::new(),
        }
    }

    fn lock_state(&self) -> MutexGuard<'_, FifoQueueState> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Write end of an in-memory FIFO stream (`vlc_stream_fifo_t`).
///
/// Dropping this handle automatically terminates the FIFO stream (equivalent to
/// calling [`vlc_stream_fifo_close`]), waking any blocked reader after all
/// previously queued frames have been consumed.
#[derive(Debug)]
pub struct VlcStreamFifo {
    shared: Arc<FifoShared>,
    closed: bool,
}

/// Read end of an in-memory FIFO stream (`stream_t` created by `vlc_stream_fifo_New`).
///
/// Dropping this handle drains any remaining queued frames and marks the FIFO
/// closed so subsequent writer pushes fail with an `Io` broken-pipe error
/// (equivalent to `vlc_stream_fifo_Destroy`).
#[derive(Debug)]
pub struct VlcStreamFifoReader {
    shared: Arc<FifoShared>,
    destroyed: bool,
    eof_reached: bool,
}

impl VlcStreamFifo {
    /// Creates a new FIFO stream pair `(writer, reader)` mirroring `vlc_stream_fifo_New`.
    pub fn new() -> (Self, VlcStreamFifoReader) {
        let shared = Arc::new(FifoShared::new());
        let writer = Self {
            shared: Arc::clone(&shared),
            closed: false,
        };
        let reader = VlcStreamFifoReader {
            shared,
            destroyed: false,
            eof_reached: false,
        };
        (writer, reader)
    }

    /// Queues a [`VlcFrame`] (`block_t`) into the FIFO stream, mirroring
    /// `vlc_stream_fifo_Queue`.
    ///
    /// Returns `Err(VlcError::Io(_))` (equivalent to `EPIPE` / `-1`) if the
    /// reader end has already been closed.
    pub fn queue(&self, block: VlcFrame) -> VlcResult<()> {
        if self.closed {
            return Err(VlcError::Io("broken pipe: FIFO writer closed".to_string()));
        }

        let mut state = self.shared.lock_state();
        if !state.eof {
            state.queue.push_back(block);
            self.shared.wait.notify_one();
            Ok(())
        } else {
            drop(state);
            drop(block);
            Err(VlcError::Io("broken pipe: FIFO reader closed".to_string()))
        }
    }

    /// Queues a chain of [`VlcFrame`]s atomically under the queue lock,
    /// matching `vlc_queue_EnqueueUnlocked` linked-list behavior.
    pub fn queue_chain<I>(&self, blocks: I) -> VlcResult<()>
    where
        I: IntoIterator<Item = VlcFrame>,
    {
        if self.closed {
            return Err(VlcError::Io("broken pipe: FIFO writer closed".to_string()));
        }

        let mut iter = blocks.into_iter().peekable();
        if iter.peek().is_none() {
            return Ok(());
        }

        let mut state = self.shared.lock_state();
        if !state.eof {
            state.queue.extend(iter);
            self.shared.wait.notify_one();
            Ok(())
        } else {
            drop(state);
            drop(iter);
            Err(VlcError::Io("broken pipe: FIFO reader closed".to_string()))
        }
    }

    /// Allocates a [`VlcFrame`] containing a copy of `buf` and queues it into
    /// the FIFO stream, mirroring `vlc_stream_fifo_Write`.
    ///
    /// Returns the number of bytes written (`buf.len()`) on success, or
    /// `Err(VlcError::Io(_))` if the reader end has already been closed.
    pub fn write(&self, buf: &[u8]) -> VlcResult<usize> {
        let len = buf.len();
        let block = VlcFrame::new(buf.to_vec());
        self.queue(block)?;
        Ok(len)
    }

    /// Marks the end of the FIFO stream and wakes any waiting reader, mirroring
    /// `vlc_stream_fifo_Close`.
    ///
    /// Returns `true` if the reader end was already closed prior to this call.
    pub fn close(mut self) -> bool {
        self.close_inner()
    }

    fn close_inner(&mut self) -> bool {
        if self.closed {
            return false;
        }
        self.closed = true;

        let mut state = self.shared.lock_state();
        let was_closed = state.eof;
        state.eof = true;
        self.shared.wait.notify_all();
        was_closed
    }
}

impl Drop for VlcStreamFifo {
    fn drop(&mut self) {
        let _ = self.close_inner();
    }
}

impl VlcStreamFifoReader {
    /// Dequeues the next [`VlcFrame`] from the FIFO stream, blocking until a
    /// frame is available or the writer closes the stream (`vlc_stream_fifo_Block`
    /// + `vlc_queue_DequeueKillable`).
    ///
    /// Sets `*eof = true` and returns `None` when the queue is empty and the
    /// stream has ended. Frames queued prior to writer close are still yielded
    /// before EOF is reported.
    pub fn block(&mut self, eof: &mut bool) -> Option<VlcFrame> {
        if self.destroyed {
            *eof = true;
            self.eof_reached = true;
            return None;
        }

        let mut state = self.shared.lock_state();
        while state.queue.is_empty() && !state.eof {
            state = self
                .shared
                .wait
                .wait(state)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }

        let block = state.queue.pop_front();
        if block.is_none() {
            *eof = true;
            self.eof_reached = true;
        }
        block
    }

    /// Non-blocking variant of [`Self::block`] that checks whether a frame is
    /// immediately available without waiting.
    pub fn try_block(&mut self, eof: &mut bool) -> Option<VlcFrame> {
        if self.destroyed {
            *eof = true;
            self.eof_reached = true;
            return None;
        }

        let mut state = self.shared.lock_state();
        let block = state.queue.pop_front();
        if block.is_none() && state.eof {
            *eof = true;
            self.eof_reached = true;
        }
        block
    }

    /// Handles stream control queries, mirroring `vlc_stream_fifo_Control`.
    pub fn control(&self, query: StreamQuery) -> VlcResult<StreamControlValue> {
        match query {
            StreamQuery::CanSeek
            | StreamQuery::CanFastSeek
            | StreamQuery::CanPause
            | StreamQuery::CanControlPace => Ok(StreamControlValue::Bool(false)),
            StreamQuery::GetPtsDelay => Ok(StreamControlValue::Tick(DEFAULT_PTS_DELAY)),
            _ => Err(VlcError::Generic(format!(
                "unsupported stream FIFO control query: {query:?}"
            ))),
        }
    }

    /// Returns `true` if the reader has observed end-of-stream.
    pub fn is_eof(&self) -> bool {
        self.eof_reached
    }

    /// Destroys the reader end, draining all queued frames outside the lock and
    /// marking the shared FIFO closed, mirroring `vlc_stream_fifo_Destroy`.
    ///
    /// Returns `true` if the writer end was already closed prior to this call.
    pub fn destroy(mut self) -> bool {
        self.destroy_inner()
    }

    fn destroy_inner(&mut self) -> bool {
        if self.destroyed {
            return false;
        }
        self.destroyed = true;

        let (drained, was_closed) = {
            let mut state = self.shared.lock_state();
            let drained = std::mem::take(&mut state.queue);
            let was_closed = state.eof;
            state.eof = true;
            self.shared.wait.notify_all();
            (drained, was_closed)
        };

        // Release drained blocks outside the queue lock (mirrors block_ChainRelease).
        drop(drained);
        self.eof_reached = true;
        was_closed
    }
}

impl Drop for VlcStreamFifoReader {
    fn drop(&mut self) {
        let _ = self.destroy_inner();
    }
}

/// Creates a FIFO stream pair `(writer, reader)`, mirroring `vlc_stream_fifo_New`.
pub fn vlc_stream_fifo_new() -> (VlcStreamFifo, VlcStreamFifoReader) {
    VlcStreamFifo::new()
}

/// Queues a frame into a FIFO stream, mirroring `vlc_stream_fifo_Queue`.
pub fn vlc_stream_fifo_queue(writer: &VlcStreamFifo, block: VlcFrame) -> VlcResult<()> {
    writer.queue(block)
}

/// Writes a byte slice into a FIFO stream, mirroring `vlc_stream_fifo_Write`.
pub fn vlc_stream_fifo_write(writer: &VlcStreamFifo, buf: &[u8]) -> VlcResult<usize> {
    writer.write(buf)
}

/// Closes a FIFO stream writer, mirroring `vlc_stream_fifo_Close`.
pub fn vlc_stream_fifo_close(writer: VlcStreamFifo) -> bool {
    writer.close()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_write_queue_and_read_fifo_order() {
        let (writer, mut reader) = vlc_stream_fifo_new();

        assert_eq!(vlc_stream_fifo_write(&writer, b"hello ").unwrap(), 6);

        let mut frame = VlcFrame::new(b"world".to_vec());
        frame.pts = vlc_tick_from_ms(42);
        frame.flags = 0x01;
        vlc_stream_fifo_queue(&writer, frame).unwrap();

        let writer_saw_reader_closed = vlc_stream_fifo_close(writer);
        assert!(!writer_saw_reader_closed);

        let mut eof = false;
        let first = reader.block(&mut eof).expect("first frame expected");
        assert!(!eof);
        assert_eq!(first.data, b"hello ");

        let second = reader.block(&mut eof).expect("second frame expected");
        assert!(!eof);
        assert_eq!(second.data, b"world");
        assert_eq!(second.pts, vlc_tick_from_ms(42));
        assert_eq!(second.flags, 0x01);

        assert!(reader.block(&mut eof).is_none());
        assert!(eof);
        assert!(reader.is_eof());
    }

    #[test]
    fn test_reader_destroy_causes_writer_epipe() {
        let (writer, reader) = vlc_stream_fifo_new();
        vlc_stream_fifo_write(&writer, b"queued-before-close").unwrap();

        let reader_saw_writer_closed = reader.destroy();
        assert!(!reader_saw_writer_closed);

        let err = vlc_stream_fifo_write(&writer, b"after-close").unwrap_err();
        assert!(matches!(err, VlcError::Io(_)));

        let err2 = vlc_stream_fifo_queue(&writer, VlcFrame::new(vec![1, 2, 3])).unwrap_err();
        assert!(matches!(err2, VlcError::Io(_)));

        // Closing the writer after the reader was already destroyed observes `closed == true`.
        assert!(vlc_stream_fifo_close(writer));
    }

    #[test]
    fn test_control_queries_and_default_pts_delay() {
        let (_writer, reader) = vlc_stream_fifo_new();

        assert_eq!(DEFAULT_PTS_DELAY, 300_000);
        assert_eq!(
            reader.control(StreamQuery::CanSeek),
            Ok(StreamControlValue::Bool(false))
        );
        assert_eq!(
            reader.control(StreamQuery::CanFastSeek),
            Ok(StreamControlValue::Bool(false))
        );
        assert_eq!(
            reader.control(StreamQuery::CanPause),
            Ok(StreamControlValue::Bool(false))
        );
        assert_eq!(
            reader.control(StreamQuery::CanControlPace),
            Ok(StreamControlValue::Bool(false))
        );
        assert_eq!(
            reader.control(StreamQuery::GetPtsDelay),
            Ok(StreamControlValue::Tick(DEFAULT_PTS_DELAY))
        );

        let unsupported = reader.control(StreamQuery::GetSize);
        assert!(matches!(unsupported, Err(VlcError::Generic(_))));
    }

    #[test]
    fn test_threaded_producer_consumer_blocking_dequeue() {
        let (writer, mut reader) = vlc_stream_fifo_new();

        std::thread::scope(|s| {
            let producer = s.spawn(move || {
                for i in 0u8..8 {
                    vlc_stream_fifo_write(&writer, &[i, i.wrapping_mul(2)]).unwrap();
                    std::thread::yield_now();
                }
                assert!(!vlc_stream_fifo_close(writer));
            });

            let consumer = s.spawn(move || {
                let mut collected = Vec::new();
                let mut eof = false;
                while let Some(frame) = reader.block(&mut eof) {
                    assert!(!eof);
                    collected.push(frame.data);
                }
                assert!(eof);
                assert!(reader.destroy());
                collected
            });

            producer.join().unwrap();
            let collected = consumer.join().unwrap();
            assert_eq!(collected.len(), 8);
            for (idx, chunk) in collected.iter().enumerate() {
                let i = idx as u8;
                assert_eq!(chunk.as_slice(), &[i, i.wrapping_mul(2)]);
            }
        });
    }

    #[test]
    fn test_queue_chain_and_try_block() {
        let (writer, mut reader) = vlc_stream_fifo_new();

        let mut eof = false;
        assert!(reader.try_block(&mut eof).is_none());
        assert!(!eof);

        writer
            .queue_chain([
                VlcFrame::new(b"chunk-1".to_vec()),
                VlcFrame::new(b"chunk-2".to_vec()),
            ])
            .unwrap();
        assert!(!writer.close());

        assert_eq!(reader.try_block(&mut eof).unwrap().data, b"chunk-1");
        assert!(!eof);
        assert_eq!(reader.try_block(&mut eof).unwrap().data, b"chunk-2");
        assert!(!eof);
        assert!(reader.try_block(&mut eof).is_none());
        assert!(eof);
    }
}
