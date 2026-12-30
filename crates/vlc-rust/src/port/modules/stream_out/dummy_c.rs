//! Pure-Rust port of `videolan/vlc` `modules/stream_out/dummy.c` — dummy stream output module.
//!
//! Upstream provenance:
//! - Source: `modules/stream_out/dummy.c`
//! - Copyright (C) 2003-2004 VLC authors and VideoLAN
//! - Author: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashSet;

use crate::prelude::*;

/// Module description (`set_description(N_("Dummy stream output"))`).
pub const MODULE_DESCRIPTION: &str = "Dummy stream output";
/// Module capability (`set_capability("sout output", 50)`).
pub const MODULE_CAPABILITY: &str = "sout output";
/// Module capability score/priority (`50`).
pub const MODULE_PRIORITY: i32 = 50;
/// Module CLI/chain shortcuts (`add_shortcut("dummy", "drop")`).
pub const MODULE_SHORTCUTS: &[&str] = &["dummy", "drop"];

/// Static module descriptor matching the `vlc_module_begin()` block in `dummy.c`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DummyModuleDescriptor {
    pub description: &'static str,
    pub capability: &'static str,
    pub priority: i32,
    pub shortcuts: &'static [&'static str],
}

/// Returns the static module descriptor for the dummy stream output module.
pub const fn module_descriptor() -> DummyModuleDescriptor {
    DummyModuleDescriptor {
        description: MODULE_DESCRIPTION,
        capability: MODULE_CAPABILITY,
        priority: MODULE_PRIORITY,
        shortcuts: MODULE_SHORTCUTS,
    }
}

/// Lightweight elementary stream format descriptor (`es_format_t`) passed to `Add`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SoutEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub id: i32,
    pub bitrate: u32,
    pub language: Option<String>,
}

impl SoutEsFormat {
    /// Creates a new elementary stream format with the given category and fourcc codec.
    pub fn new(category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            category,
            codec,
            ..Self::default()
        }
    }
}

/// Opaque elementary stream handle returned by `DummySoutStream::add`
/// (replaces `malloc(1)` pointer token in `dummy.c`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DummyEsId(u64);

impl DummyEsId {
    /// Returns the numeric token value of this dummy elementary stream handle.
    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// Stream output operations contract (`struct sout_stream_operations`).
pub trait SoutStreamOps {
    /// Opaque handle type identifying an added elementary stream.
    type EsId;

    /// Adds an elementary stream (`sout_stream_operations.add`).
    fn add(&mut self, fmt: &SoutEsFormat, es_id: Option<&str>) -> VlcResult<Self::EsId>;

    /// Removes an elementary stream (`sout_stream_operations.del`).
    fn del(&mut self, id: Self::EsId);

    /// Sends and consumes a chain of media blocks (`sout_stream_operations.send`).
    fn send(&mut self, id: &Self::EsId, blocks: Vec<VlcFrame>) -> VlcResult<()>;
}

/// Dummy stream output instance (`sout_stream_t` bound to `dummy.c` `ops`).
///
/// Accepts elementary streams and drops every incoming `VlcFrame` chain,
/// mirroring `Add`, `Del`, `Send`, and `Open` in `modules/stream_out/dummy.c`.
#[derive(Debug, Clone)]
pub struct DummySoutStream {
    next_id: u64,
    active_ids: HashSet<u64>,
    dropped_frames: u64,
    dropped_bytes: u64,
}

impl Default for DummySoutStream {
    fn default() -> Self {
        Self {
            next_id: 1,
            active_ids: HashSet::new(),
            dropped_frames: 0,
            dropped_bytes: 0,
        }
    }
}

impl DummySoutStream {
    /// Opens a dummy stream output instance (`Open` callback in `dummy.c`).
    pub fn open() -> VlcResult<Self> {
        Ok(Self::default())
    }

    /// Returns the number of currently registered elementary stream handles.
    pub fn active_stream_count(&self) -> usize {
        self.active_ids.len()
    }

    /// Returns whether the given handle is currently registered.
    pub fn contains_stream(&self, id: DummyEsId) -> bool {
        self.active_ids.contains(&id.0)
    }

    /// Returns the total number of frames released/dropped via `send`.
    pub const fn dropped_frames(&self) -> u64 {
        self.dropped_frames
    }

    /// Returns the total number of payload bytes released/dropped via `send`.
    pub const fn dropped_bytes(&self) -> u64 {
        self.dropped_bytes
    }

    /// Convenience helper to send and release a single `VlcFrame`.
    pub fn send_frame(&mut self, id: &DummyEsId, frame: VlcFrame) -> VlcResult<()> {
        self.send(id, vec![frame])
    }
}

impl SoutStreamOps for DummySoutStream {
    type EsId = DummyEsId;

    fn add(&mut self, fmt: &SoutEsFormat, es_id: Option<&str>) -> VlcResult<Self::EsId> {
        let _ = (fmt, es_id);
        let id = self.next_id;
        self.next_id = self.next_id.checked_add(1).ok_or(VlcError::NoMem)?;
        self.active_ids.insert(id);
        Ok(DummyEsId(id))
    }

    fn del(&mut self, id: Self::EsId) {
        self.active_ids.remove(&id.0);
    }

    fn send(&mut self, id: &Self::EsId, blocks: Vec<VlcFrame>) -> VlcResult<()> {
        let _ = id;
        for frame in blocks {
            self.dropped_frames = self.dropped_frames.saturating_add(1);
            self.dropped_bytes = self.dropped_bytes.saturating_add(frame.data.len() as u64);
            drop(frame);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_descriptor_matches_upstream() {
        let desc = module_descriptor();
        assert_eq!(desc.description, "Dummy stream output");
        assert_eq!(desc.capability, "sout output");
        assert_eq!(desc.priority, 50);
        assert_eq!(desc.shortcuts, &["dummy", "drop"]);
    }

    #[test]
    fn add_and_del_manage_stream_handles() {
        let mut sout = DummySoutStream::open().expect("open succeeds");
        assert_eq!(sout.active_stream_count(), 0);

        let video_fmt = SoutEsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        let audio_fmt = SoutEsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));

        let id1 = sout.add(&video_fmt, Some("video/0")).expect("add video");
        let id2 = sout.add(&audio_fmt, None).expect("add audio");
        assert_ne!(id1, id2);
        assert_eq!(sout.active_stream_count(), 2);
        assert!(sout.contains_stream(id1));
        assert!(sout.contains_stream(id2));

        sout.del(id1);
        assert_eq!(sout.active_stream_count(), 1);
        assert!(!sout.contains_stream(id1));
        assert!(sout.contains_stream(id2));

        // Removing an already-deleted handle is a safe no-op.
        sout.del(id1);
        assert_eq!(sout.active_stream_count(), 1);
    }

    #[test]
    fn send_releases_block_chains_and_returns_ok() {
        let mut sout = DummySoutStream::open().expect("open succeeds");
        let fmt = SoutEsFormat::new(EsCategory::Data, VlcFourcc::from_bytes(*b"t140"));
        let id = sout.add(&fmt, Some("data/0")).expect("add stream");

        let mut f1 = VlcFrame::new(vec![1, 2, 3, 4]);
        f1.pts = VLC_TICK_0 + vlc_tick_from_ms(10);
        let mut f2 = VlcFrame::new(vec![5, 6, 7]);
        f2.pts = VLC_TICK_0 + vlc_tick_from_ms(20);

        sout.send(&id, vec![f1, f2]).expect("send chain succeeds");
        sout.send_frame(&id, VlcFrame::new(vec![8, 9]))
            .expect("send single frame succeeds");

        assert_eq!(sout.dropped_frames(), 3);
        assert_eq!(sout.dropped_bytes(), 9);

        // Sending after Del still drops blocks and succeeds cleanly, matching dummy.c.
        sout.del(id);
        sout.send(&id, vec![VlcFrame::new(vec![10])])
            .expect("send after del still succeeds");
        assert_eq!(sout.dropped_frames(), 4);
        assert_eq!(sout.dropped_bytes(), 10);
    }
}
