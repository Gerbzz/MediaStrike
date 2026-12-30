//! Pure-Rust port of `videolan/vlc` `modules/mux/dummy.c` (Dummy/Raw muxer).
//!
//! Upstream provenance:
//! - Source: `modules/mux/dummy.c`
//! - Copyright (C) 2001, 2002 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, Eric Petit
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::collections::VecDeque;
use std::sync::Mutex;

use crate::prelude::*;

/// Module description string from `vlc_module_begin()`.
pub const MODULE_DESCRIPTION: &str = "Dummy/Raw muxer";

/// Module capability string (`"sout mux"`).
pub const MODULE_CAPABILITY: &str = "sout mux";

/// Module capability priority (`5`).
pub const MODULE_PRIORITY: i32 = 5;

/// Module shortcuts (`"dummy"`, `"raw"`, `"es"`).
pub const MODULE_SHORTCUTS: [&str; 3] = ["dummy", "raw", "es"];

/// Frame/block header flag (`BLOCK_FLAG_HEADER` / `VLC_FRAME_FLAG_HEADER` = `0x0020`).
pub const BLOCK_FLAG_HEADER: u32 = 0x0020;

/// Muxer control queries (`enum sout_mux_query_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MuxQuery {
    /// Query whether streams can be added while muxing (`MUX_CAN_ADD_STREAM_WHILE_MUXING`).
    CanAddStreamWhileMuxing,
    /// Query MIME type of the muxed output (`MUX_GET_MIME`).
    GetMime,
}

/// Result returned by [`DummyMux::control`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MuxControlResult {
    /// Boolean response (e.g., for `MUX_CAN_ADD_STREAM_WHILE_MUXING`).
    Bool(bool),
    /// String response (e.g., for `MUX_GET_MIME`).
    Mime(String),
}

/// Elementary stream descriptor for a muxer input (`es_format_t` subset used by `dummy.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MuxInputFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    /// Codec-specific initialization data (`p_extra` / `i_extra`).
    pub extra_data: Vec<u8>,
}

impl MuxInputFormat {
    pub fn new(category: EsCategory, codec: VlcFourcc, extra_data: Vec<u8>) -> Self {
        Self {
            category,
            codec,
            extra_data,
        }
    }
}

/// Thread-safe FIFO queue of frames (`block_fifo_t`).
#[derive(Debug, Default)]
pub struct BlockFifo {
    queue: Mutex<VecDeque<VlcFrame>>,
}

impl BlockFifo {
    pub fn new() -> Self {
        Self {
            queue: Mutex::new(VecDeque::new()),
        }
    }

    pub fn push(&self, frame: VlcFrame) -> VlcResult<()> {
        let mut guard = self
            .queue
            .lock()
            .map_err(|_| VlcError::Generic("FIFO mutex poisoned".into()))?;
        guard.push_back(frame);
        Ok(())
    }

    /// Atomically lock, drain all queued frames in FIFO order, and unlock
    /// (mirrors `vlc_fifo_Lock` + `vlc_fifo_DequeueAllUnlocked` + `vlc_fifo_Unlock`).
    pub fn dequeue_all(&self) -> VlcResult<Vec<VlcFrame>> {
        let mut guard = self
            .queue
            .lock()
            .map_err(|_| VlcError::Generic("FIFO mutex poisoned".into()))?;
        Ok(guard.drain(..).collect())
    }

    pub fn len(&self) -> VlcResult<usize> {
        let guard = self
            .queue
            .lock()
            .map_err(|_| VlcError::Generic("FIFO mutex poisoned".into()))?;
        Ok(guard.len())
    }

    pub fn is_empty(&self) -> VlcResult<bool> {
        Ok(self.len()? == 0)
    }
}

/// A single muxer input stream (`sout_input_t`).
#[derive(Debug)]
pub struct MuxInput {
    pub id: usize,
    pub fmt: MuxInputFormat,
    pub fifo: BlockFifo,
}

impl MuxInput {
    pub fn new(id: usize, fmt: MuxInputFormat) -> Self {
        Self {
            id,
            fmt,
            fifo: BlockFifo::new(),
        }
    }
}

/// Output sink abstraction mirroring `sout_AccessOutWrite`.
pub trait SoutAccessOut {
    /// Write a frame/block to the underlying access output, returning bytes written.
    fn write(&mut self, frame: VlcFrame) -> VlcResult<usize>;
}

/// In-memory `SoutAccessOut` sink collecting written frames and raw concatenated bytes.
#[derive(Debug, Default, Clone)]
pub struct BufferAccessOut {
    pub frames: Vec<VlcFrame>,
}

impl BufferAccessOut {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn total_bytes(&self) -> usize {
        self.frames.iter().map(|f| f.data.len()).sum()
    }
}

impl SoutAccessOut for BufferAccessOut {
    fn write(&mut self, frame: VlcFrame) -> VlcResult<usize> {
        let len = frame.data.len();
        self.frames.push(frame);
        Ok(len)
    }
}

/// Private state of the dummy muxer (`sout_mux_sys_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SoutMuxSys {
    /// Whether initialization header data should be emitted on the next `mux()` pass (`b_header`).
    pub b_header: bool,
}

impl Default for SoutMuxSys {
    fn default() -> Self {
        Self { b_header: true }
    }
}

/// Dummy/Raw muxer instance (`sout_mux_t` + `sout_mux_sys_t`).
#[derive(Debug)]
pub struct DummyMux {
    sys: SoutMuxSys,
    inputs: Vec<MuxInput>,
    next_input_id: usize,
}

impl DummyMux {
    /// Open and initialize the Dummy/Raw muxer (mirrors `Open`).
    pub fn open() -> VlcResult<Self> {
        Ok(Self {
            sys: SoutMuxSys { b_header: true },
            inputs: Vec::new(),
            next_input_id: 1,
        })
    }

    /// Close and release the Dummy/Raw muxer (mirrors `Close`).
    pub fn close(self) {
        drop(self);
    }

    /// Handle muxer control queries (mirrors `Control`).
    pub fn control(&self, query: MuxQuery) -> VlcResult<MuxControlResult> {
        match query {
            MuxQuery::CanAddStreamWhileMuxing => Ok(MuxControlResult::Bool(true)),
            MuxQuery::GetMime => Err(VlcError::Generic("MUX_GET_MIME unknown for dummy muxer".into())),
        }
    }

    /// Register a new elementary stream input (mirrors `AddStream`).
    pub fn add_stream(&mut self, fmt: MuxInputFormat) -> VlcResult<usize> {
        let id = self.next_input_id;
        self.next_input_id = self
            .next_input_id
            .checked_add(1)
            .ok_or(VlcError::Generic("input id overflow".into()))?;
        self.inputs.push(MuxInput::new(id, fmt));
        Ok(id)
    }

    /// Remove an elementary stream input by ID (mirrors `DelStream`).
    pub fn del_stream(&mut self, input_id: usize) -> VlcResult<()> {
        let pos = self
            .inputs
            .iter()
            .position(|input| input.id == input_id)
            .ok_or_else(|| VlcError::NotFound(format!("mux input {input_id}")))?;
        self.inputs.remove(pos);
        Ok(())
    }

    /// Enqueue a frame onto a registered input stream's FIFO.
    pub fn push_frame(&self, input_id: usize, frame: VlcFrame) -> VlcResult<()> {
        let input = self
            .inputs
            .iter()
            .find(|input| input.id == input_id)
            .ok_or_else(|| VlcError::NotFound(format!("mux input {input_id}")))?;
        input.fifo.push(frame)
    }

    /// Multiplex queued input frames—and any initial stream headers—into `access` (mirrors `Mux`).
    pub fn mux<A: SoutAccessOut>(&mut self, access: &mut A) -> VlcResult<()> {
        for input in &self.inputs {
            if self.sys.b_header && !input.fmt.extra_data.is_empty() {
                let mut header = VlcFrame::new(input.fmt.extra_data.clone());
                header.flags |= BLOCK_FLAG_HEADER;
                access.write(header)?;
            }

            let frames = input.fifo.dequeue_all()?;
            for frame in frames {
                access.write(frame)?;
            }
        }
        self.sys.b_header = false;
        Ok(())
    }

    /// Whether the muxer will still emit `extra_data` headers on the next `mux()` call.
    pub fn header_pending(&self) -> bool {
        self.sys.b_header
    }

    /// Read-only view of currently attached input streams.
    pub fn inputs(&self) -> &[MuxInput] {
        &self.inputs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_open_and_control_queries() {
        let mux = DummyMux::open().expect("open must succeed");
        assert!(mux.header_pending());
        assert_eq!(
            mux.control(MuxQuery::CanAddStreamWhileMuxing).unwrap(),
            MuxControlResult::Bool(true)
        );
        assert!(matches!(mux.control(MuxQuery::GetMime), Err(VlcError::Generic(_))));
        mux.close();
    }

    #[test]
    fn test_mux_emits_headers_once_and_drains_fifos() {
        let mut mux = DummyMux::open().unwrap();
        let h264 = VlcFourcc::from_bytes(*b"h264");
        let mp4a = VlcFourcc::from_bytes(*b"mp4a");

        let s1 = mux
            .add_stream(MuxInputFormat::new(
                EsCategory::Video,
                h264,
                vec![0x00, 0x00, 0x00, 0x01, 0x67],
            ))
            .unwrap();
        let s2 = mux
            .add_stream(MuxInputFormat::new(EsCategory::Audio, mp4a, Vec::new()))
            .unwrap();

        mux.push_frame(s1, VlcFrame::new(vec![1, 2, 3])).unwrap();
        mux.push_frame(s2, VlcFrame::new(vec![4, 5])).unwrap();

        let mut out = BufferAccessOut::new();
        mux.mux(&mut out).unwrap();

        assert!(!mux.header_pending());
        assert_eq!(out.frames.len(), 3);
        assert_eq!(out.frames[0].data, vec![0x00, 0x00, 0x00, 0x01, 0x67]);
        assert_ne!(out.frames[0].flags & BLOCK_FLAG_HEADER, 0);
        assert_eq!(out.frames[1].data, vec![1, 2, 3]);
        assert_eq!(out.frames[1].flags & BLOCK_FLAG_HEADER, 0);
        assert_eq!(out.frames[2].data, vec![4, 5]);

        // Subsequent mux pass must not emit headers again.
        mux.push_frame(s1, VlcFrame::new(vec![6])).unwrap();
        let mut out2 = BufferAccessOut::new();
        mux.mux(&mut out2).unwrap();
        assert_eq!(out2.frames.len(), 1);
        assert_eq!(out2.frames[0].data, vec![6]);
    }

    #[test]
    fn test_add_and_delete_stream() {
        let mut mux = DummyMux::open().unwrap();
        let id = mux
            .add_stream(MuxInputFormat::new(
                EsCategory::Data,
                VlcFourcc::from_bytes(*b"raw "),
                vec![],
            ))
            .unwrap();
        assert_eq!(mux.inputs().len(), 1);

        mux.del_stream(id).unwrap();
        assert!(mux.inputs().is_empty());

        assert!(matches!(mux.del_stream(id), Err(VlcError::NotFound(_))));
        assert!(matches!(
            mux.push_frame(id, VlcFrame::new(vec![9])),
            Err(VlcError::NotFound(_))
        ));
    }

    #[test]
    fn test_block_fifo_preserves_order() {
        let fifo = BlockFifo::new();
        assert!(fifo.is_empty().unwrap());
        fifo.push(VlcFrame::new(vec![10])).unwrap();
        fifo.push(VlcFrame::new(vec![20])).unwrap();
        assert_eq!(fifo.len().unwrap(), 2);

        let drained = fifo.dequeue_all().unwrap();
        assert_eq!(drained.len(), 2);
        assert_eq!(drained[0].data, vec![10]);
        assert_eq!(drained[1].data, vec![20]);
        assert!(fifo.is_empty().unwrap());
    }
}
