//! Pure-Rust port of `videolan/vlc` `modules/mux/mpjpeg.c` (Multipart JPEG muxer).
//!
//! Upstream provenance:
//! - Source: `modules/mux/mpjpeg.c`
//! - Copyright (C) 2001, 2002, 2006 VLC authors and VideoLAN
//! - Authors: Sigmund Augdal Helberg <dnumgis@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::collections::VecDeque;
use std::sync::Mutex;

use crate::prelude::*;

/// Module configuration prefix (`SOUT_CFG_PREFIX`).
pub const SOUT_CFG_PREFIX: &str = "sout-mpjpeg-";

/// Module short name from `vlc_module_begin()`.
pub const MODULE_SHORTNAME: &str = "MPJPEG";

/// Module description string from `vlc_module_begin()`.
pub const MODULE_DESCRIPTION: &str = "Multipart JPEG muxer";

/// Module capability string (`"sout mux"`).
pub const MODULE_CAPABILITY: &str = "sout mux";

/// Module capability priority (`5`).
pub const MODULE_PRIORITY: i32 = 5;

/// Module shortcuts (`"mpjpeg"`).
pub const MODULE_SHORTCUTS: [&str; 1] = ["mpjpeg"];

/// Pseudo-random multipart boundary (`BOUNDARY`).
///
/// Matches the boundary used by `src/network/httpd.c`.
pub const BOUNDARY: &str = "7b3cc56e5f51db803f790dad720ed50a";

/// MIME type returned for `MUX_GET_MIME`.
pub const MIME_TYPE: &str =
    "multipart/x-mixed-replace; boundary=7b3cc56e5f51db803f790dad720ed50a";

/// MJPEG codec FourCC (`VLC_CODEC_MJPG`).
pub const VLC_CODEC_MJPG: VlcFourcc = VlcFourcc::from_bytes(*b"MJPG");

/// Frame/block header flag (`BLOCK_FLAG_HEADER` / `VLC_FRAME_FLAG_HEADER` = `0x0020`).
pub const BLOCK_FLAG_HEADER: u32 = 0x0020;

/// Muxer control queries (`enum sout_mux_query_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MuxQuery {
    /// Query whether streams can be added while muxing (`MUX_CAN_ADD_STREAM_WHILE_MUXING`).
    CanAddStreamWhileMuxing,
    /// Query MIME type of the muxed output (`MUX_GET_MIME`).
    GetMime,
    /// Any other unsupported control query ID.
    Other(i32),
}

/// Result returned by [`MpjpegMux::control`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MuxControlResult {
    /// Boolean response (e.g., for `MUX_CAN_ADD_STREAM_WHILE_MUXING`).
    Bool(bool),
    /// String response (e.g., for `MUX_GET_MIME`).
    Mime(String),
}

/// Elementary stream descriptor for a muxer input (`es_format_t` subset used by `mpjpeg.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MuxInputFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
}

impl MuxInputFormat {
    pub const fn new(category: EsCategory, codec: VlcFourcc) -> Self {
        Self { category, codec }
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

    /// Lock the FIFO, dequeue a single frame if available, and unlock
    /// (mirrors `block_FifoTryGet`: `vlc_fifo_Lock` + `vlc_fifo_DequeueUnlocked` + `vlc_fifo_Unlock`).
    pub fn try_get(&self) -> VlcResult<Option<VlcFrame>> {
        let mut guard = self
            .queue
            .lock()
            .map_err(|_| VlcError::Generic("FIFO mutex poisoned".into()))?;
        Ok(guard.pop_front())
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

/// In-memory `SoutAccessOut` sink collecting written frames.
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

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.total_bytes());
        for frame in &self.frames {
            out.extend_from_slice(&frame.data);
        }
        out
    }
}

impl SoutAccessOut for BufferAccessOut {
    fn write(&mut self, frame: VlcFrame) -> VlcResult<usize> {
        let len = frame.data.len();
        self.frames.push(frame);
        Ok(len)
    }
}

/// Format the HTTP multipart boundary header preceding each JPEG frame
/// (`psz_hfmt` in `Mux()`).
pub fn format_part_header(content_length: usize) -> Vec<u8> {
    format!(
        "\r\n--{BOUNDARY}\r\nContent-Type: image/jpeg\r\nContent-Length: {content_length}\r\n\r\n"
    )
    .into_bytes()
}

/// Multipart JPEG muxer instance (`sout_mux_t` for `modules/mux/mpjpeg.c`).
#[derive(Debug)]
pub struct MpjpegMux {
    inputs: Vec<MuxInput>,
    next_input_id: usize,
}

impl MpjpegMux {
    /// Open and initialize the Multipart JPEG muxer (mirrors `Open`).
    pub fn open() -> VlcResult<Self> {
        Ok(Self {
            inputs: Vec::new(),
            next_input_id: 1,
        })
    }

    /// Close and release the Multipart JPEG muxer (mirrors `Close`).
    ///
    /// Upstream note: `Close` does not emit a trailing `"\r\n--" BOUNDARY "--\r\n"`
    /// boundary because the underlying `access_output` may no longer be usable.
    pub fn close(self) {
        drop(self);
    }

    /// Handle muxer control queries (mirrors `Control`).
    pub fn control(&self, query: MuxQuery) -> VlcResult<MuxControlResult> {
        match query {
            MuxQuery::CanAddStreamWhileMuxing => Ok(MuxControlResult::Bool(false)),
            MuxQuery::GetMime => Ok(MuxControlResult::Mime(MIME_TYPE.to_string())),
            MuxQuery::Other(q) => Err(VlcError::Generic(format!(
                "unsupported mpjpeg mux control query: {q}"
            ))),
        }
    }

    /// Register a new elementary stream input (mirrors `AddStream`).
    ///
    /// Mirrors VLC's `sout_MuxAddStream` + `AddStream` contract: only 1 input
    /// is permitted (`i_nb_inputs > 1` fails), and its codec must be `VLC_CODEC_MJPG`.
    pub fn add_stream(&mut self, fmt: MuxInputFormat) -> VlcResult<usize> {
        if !self.inputs.is_empty() {
            return Err(VlcError::Generic("only 1 input allowed".into()));
        }
        if fmt.codec != VLC_CODEC_MJPG {
            return Err(VlcError::Unsupported(format!(
                "mpjpeg muxer requires MJPG codec, got {}",
                fmt.codec
            )));
        }

        let id = self.next_input_id;
        self.next_input_id = self
            .next_input_id
            .checked_add(1)
            .ok_or_else(|| VlcError::Generic("input id overflow".into()))?;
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

    /// Enqueue a JPEG frame onto a registered input stream's FIFO.
    pub fn push_frame(&self, input_id: usize, frame: VlcFrame) -> VlcResult<()> {
        let input = self
            .inputs
            .iter()
            .find(|input| input.id == input_id)
            .ok_or_else(|| VlcError::NotFound(format!("mux input {input_id}")))?;
        input.fifo.push(frame)
    }

    /// Multiplex all queued frames from the active MJPG input into `access` (mirrors `Mux`).
    pub fn mux<A: SoutAccessOut>(&mut self, access: &mut A) -> VlcResult<()> {
        let Some(input) = self.inputs.first() else {
            return Ok(());
        };

        while let Some(data) = input.fifo.try_get()? {
            let mut header = VlcFrame::new(format_part_header(data.data.len()));
            header.flags |= BLOCK_FLAG_HEADER;
            access.write(header)?;
            access.write(data)?;
        }

        Ok(())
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
    fn control_queries_match_upstream() {
        let mux = MpjpegMux::open().unwrap();
        assert_eq!(
            mux.control(MuxQuery::CanAddStreamWhileMuxing).unwrap(),
            MuxControlResult::Bool(false)
        );
        assert_eq!(
            mux.control(MuxQuery::GetMime).unwrap(),
            MuxControlResult::Mime(format!("multipart/x-mixed-replace; boundary={BOUNDARY}"))
        );
        assert!(mux.control(MuxQuery::Other(999)).is_err());
        mux.close();
    }

    #[test]
    fn add_and_delete_stream_enforces_single_mjpg_input() {
        let mut mux = MpjpegMux::open().unwrap();

        let h264 = MuxInputFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        assert!(mux.add_stream(h264).is_err());
        assert!(mux.inputs().is_empty());

        let mjpg = MuxInputFormat::new(EsCategory::Video, VLC_CODEC_MJPG);
        let id1 = mux.add_stream(mjpg.clone()).unwrap();
        assert_eq!(mux.inputs().len(), 1);

        // Second stream must be rejected while first is attached.
        assert!(mux.add_stream(mjpg.clone()).is_err());
        assert_eq!(mux.inputs().len(), 1);

        // Removing the stream allows attaching a new MJPG stream.
        mux.del_stream(id1).unwrap();
        assert!(mux.inputs().is_empty());
        let id2 = mux.add_stream(mjpg).unwrap();
        assert_ne!(id1, id2);
    }

    #[test]
    fn mux_writes_multipart_headers_and_jpeg_frames() {
        let mut mux = MpjpegMux::open().unwrap();
        let mut access = BufferAccessOut::new();

        // Muxing with zero inputs succeeds as a no-op.
        mux.mux(&mut access).unwrap();
        assert!(access.frames.is_empty());

        let id = mux
            .add_stream(MuxInputFormat::new(EsCategory::Video, VLC_CODEC_MJPG))
            .unwrap();

        let jpeg1 = vec![0xFF, 0xD8, 0xFF, 0xE0, 0xFF, 0xD9];
        let jpeg2 = vec![0xFF, 0xD8, 0x01, 0x02, 0x03, 0xFF, 0xD9];
        mux.push_frame(id, VlcFrame::new(jpeg1.clone())).unwrap();
        mux.push_frame(id, VlcFrame::new(jpeg2.clone())).unwrap();

        mux.mux(&mut access).unwrap();

        assert_eq!(access.frames.len(), 4);
        assert_ne!(access.frames[0].flags & BLOCK_FLAG_HEADER, 0);
        assert_eq!(access.frames[0].data, format_part_header(jpeg1.len()));
        assert_eq!(access.frames[1].flags & BLOCK_FLAG_HEADER, 0);
        assert_eq!(access.frames[1].data, jpeg1);

        assert_ne!(access.frames[2].flags & BLOCK_FLAG_HEADER, 0);
        assert_eq!(access.frames[2].data, format_part_header(jpeg2.len()));
        assert_eq!(access.frames[3].data, jpeg2);

        let expected_prefix = format!(
            "\r\n--{BOUNDARY}\r\nContent-Type: image/jpeg\r\nContent-Length: 6\r\n\r\n"
        );
        assert!(access.to_bytes().starts_with(expected_prefix.as_bytes()));
    }
}
