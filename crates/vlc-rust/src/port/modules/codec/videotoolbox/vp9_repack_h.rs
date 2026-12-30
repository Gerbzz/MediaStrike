//! Pure-Rust port of `videolan/vlc` `modules/codec/videotoolbox/vp9_repack.h`.
//!
//! VP9 superframe repacker (`struct vp9_repacker`, `vp9_repacker_Init`,
//! `vp9_repacker_Clean`, `vp9_repacker_Push`).
//!
//! Preserves upstream `videolan/vlc` LGPL-2.1-or-later provenance:
//! Copyright (C) 2023-2026 VideoLabs, VLC authors and VideoLAN.

use crate::prelude::*;

/// VP9 superframe marker bits (`0b110` in the upper 3 bits of the marker byte).
pub const VP9_SUPERFRAME_MARKER_BITS: u8 = 0x06;

/// VP9 superframe marker byte prefix (`0xC0 = 0b110_00_000`, VP9 spec Annex B.2).
pub const VP9_SUPERFRAME_MARKER: u8 = VP9_SUPERFRAME_MARKER_BITS << 5;

/// Maximum number of frames that can be packed into a single VP9 superframe.
pub const VP9_SUPERFRAME_MAX_FRAMES: u8 = 8;

/// Returns `true` when `data` ends with a VP9 superframe index marker byte.
#[inline]
pub fn is_vp9_superframe(data: &[u8]) -> bool {
    data.last()
        .is_some_and(|&last| (last >> 5) == VP9_SUPERFRAME_MARKER_BITS)
}

/// Aggregates hidden (`show_frame = false`) VP9 frames until a visible frame
/// arrives, then emits a VP9 superframe with an Annex B.2 frame-size index.
///
/// Mirrors `struct vp9_repacker` from `modules/codec/videotoolbox/vp9_repack.h`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Vp9Repacker {
    frames: Vec<VlcFrame>,
    count: u8,
    maxsize: usize,
    total: usize,
}

impl Vp9Repacker {
    /// Creates an initialized, empty `Vp9Repacker`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Initializes/resets the repacker state (`vp9_repacker_Init`).
    pub fn init(&mut self) {
        self.frames.clear();
        self.count = 0;
        self.maxsize = 0;
        self.total = 0;
    }

    /// Releases any buffered frames (`vp9_repacker_Clean`).
    pub fn clean(&mut self) {
        self.frames.clear();
        self.count = 0;
        self.maxsize = 0;
        self.total = 0;
    }

    /// Returns the number of currently buffered frames.
    pub fn pending_count(&self) -> u8 {
        self.count
    }

    /// Returns the cumulative byte size of currently buffered frames.
    pub fn total_bytes(&self) -> usize {
        self.total
    }

    /// Returns the largest buffered frame size in bytes.
    pub fn max_frame_size(&self) -> usize {
        self.maxsize
    }

    /// Returns `true` if no frames are currently buffered.
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    /// Pushes a VP9 frame into the repacker (`vp9_repacker_Push`).
    ///
    /// - If `block` is already a VP9 superframe, any buffered frames are
    ///   discarded and `Some(block)` is returned directly.
    /// - If `show_frame` is `true` and no frames are buffered, `Some(block)` is
    ///   returned directly without superframe wrapping.
    /// - Otherwise `block` is buffered; if `show_frame` is `true`, all buffered
    ///   frames are gathered into a VP9 superframe and returned, resetting the
    ///   repacker for the next sequence.
    pub fn push(&mut self, block: VlcFrame, show_frame: bool) -> Option<VlcFrame> {
        if is_vp9_superframe(&block.data) {
            self.clean();
            self.init();
            return Some(block);
        }

        if show_frame && self.frames.is_empty() {
            return Some(block);
        }

        let block_len = block.data.len();
        if self.count == VP9_SUPERFRAME_MAX_FRAMES || usize::MAX - self.total < block_len {
            self.clean();
            self.init();
        }

        self.count += 1;
        self.total += block_len;
        if block_len > self.maxsize {
            self.maxsize = block_len;
        }
        self.frames.push(block);

        if show_frame {
            // Compute bytes-per-framesize (1..=4) per VP9 Annex B.2.
            let mut bpf: u8 = 1;
            let mut maxsize = self.maxsize >> 8;
            while maxsize > 0 {
                bpf += 1;
                maxsize >>= 8;
            }
            if bpf > 4 {
                self.clean();
                self.init();
                return None;
            }

            let header_byte =
                VP9_SUPERFRAME_MARKER | ((bpf - 1) << 3) | (self.count - 1);
            let index_len = 1 + (self.count as usize) * (bpf as usize) + 1;
            let mut out_data = Vec::with_capacity(self.total + index_len);

            let first = &self.frames[0];
            let pts = first.pts;
            let dts = first.dts;
            let flags = first.flags;
            let nb_samples = first.nb_samples;
            let mut length: VlcTick = 0;

            for frame in &self.frames {
                length = length.saturating_add(frame.length);
                out_data.extend_from_slice(&frame.data);
            }

            // Superframe index header, little-endian frame sizes, and trailing header.
            out_data.push(header_byte);
            for frame in &self.frames {
                let le = (frame.data.len() as u64).to_le_bytes();
                out_data.extend_from_slice(&le[..bpf as usize]);
            }
            out_data.push(header_byte);

            self.init();

            let mut gathered = VlcFrame::new(out_data);
            gathered.pts = pts;
            gathered.dts = dts;
            gathered.length = length;
            gathered.flags = flags;
            gathered.nb_samples = nb_samples;
            return Some(gathered);
        }

        None
    }
}

/// Initializes `repacker` (`vp9_repacker_Init`).
pub fn vp9_repacker_init(repacker: &mut Vp9Repacker) {
    repacker.init();
}

/// Cleans/releases `repacker` (`vp9_repacker_Clean`).
pub fn vp9_repacker_clean(repacker: &mut Vp9Repacker) {
    repacker.clean();
}

/// Pushes a frame into `repacker` (`vp9_repacker_Push`).
pub fn vp9_repacker_push(
    repacker: &mut Vp9Repacker,
    block: VlcFrame,
    show_frame: bool,
) -> Option<VlcFrame> {
    repacker.push(block, show_frame)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_frame(data: Vec<u8>, pts: VlcTick, length: VlcTick) -> VlcFrame {
        let mut frame = VlcFrame::new(data);
        frame.pts = pts;
        frame.dts = pts;
        frame.length = length;
        frame
    }

    #[test]
    fn single_shown_frame_passthrough() {
        let mut repacker = Vp9Repacker::new();
        vp9_repacker_init(&mut repacker);

        let frame = make_frame(vec![0x82, 0x49, 0x83, 0x42], 1_000, 33_333);
        let out = vp9_repacker_push(&mut repacker, frame.clone(), true)
            .expect("single visible frame should pass through");

        assert_eq!(out, frame);
        assert!(repacker.is_empty());
        assert_eq!(repacker.pending_count(), 0);
        assert_eq!(repacker.total_bytes(), 0);
    }

    #[test]
    fn repack_invisible_and_shown_into_superframe() {
        let mut repacker = Vp9Repacker::new();

        let hidden = make_frame(vec![0x11, 0x22, 0x33], 2_000, 10_000);
        assert!(repacker.push(hidden, false).is_none());
        assert_eq!(repacker.pending_count(), 1);
        assert_eq!(repacker.total_bytes(), 3);
        assert_eq!(repacker.max_frame_size(), 3);

        let shown = make_frame(vec![0x44, 0x55], 3_000, 20_000);
        let superframe = repacker
            .push(shown, true)
            .expect("visible frame should emit repacked superframe");

        // Header: 0xC0 | ((1 - 1) << 3) | (2 - 1) = 0xC1
        assert_eq!(
            superframe.data,
            vec![0x11, 0x22, 0x33, 0x44, 0x55, 0xC1, 0x03, 0x02, 0xC1]
        );
        assert!(is_vp9_superframe(&superframe.data));
        assert_eq!(superframe.pts, 2_000);
        assert_eq!(superframe.length, 30_000);
        assert!(repacker.is_empty());
    }

    #[test]
    fn multi_byte_frame_size_index() {
        let mut repacker = Vp9Repacker::new();

        let large_hidden = make_frame(vec![0xAA; 300], 5_000, 0);
        assert!(repacker.push(large_hidden, false).is_none());

        let small_shown = make_frame(vec![0xBB; 10], 5_000, 0);
        let superframe = repacker
            .push(small_shown, true)
            .expect("should produce 2-byte-index superframe");

        // Header: 0xC0 | ((2 - 1) << 3) | (2 - 1) = 0xC9
        assert_eq!(superframe.data.len(), 300 + 10 + 1 + 2 * 2 + 1);
        let idx = &superframe.data[310..];
        assert_eq!(idx, &[0xC9, 0x2C, 0x01, 0x0A, 0x00, 0xC9]);
    }

    #[test]
    fn existing_superframe_and_max_frames_reset() {
        let mut repacker = Vp9Repacker::new();

        // Buffer a hidden frame, then push an already-packed superframe.
        assert!(repacker.push(make_frame(vec![0x01], 100, 0), false).is_none());
        let prepacked = make_frame(vec![0x02, 0xC0, 0x01, 0xC0], 200, 0);
        let out = repacker
            .push(prepacked.clone(), false)
            .expect("existing superframe should discard buffered state and pass through");
        assert_eq!(out, prepacked);
        assert!(repacker.is_empty());

        // Fill up to VP9_SUPERFRAME_MAX_FRAMES (8) non-shown frames, then push a 9th.
        for i in 0..VP9_SUPERFRAME_MAX_FRAMES {
            assert!(repacker.push(make_frame(vec![i], 0, 0), false).is_none());
        }
        assert_eq!(repacker.pending_count(), VP9_SUPERFRAME_MAX_FRAMES);

        assert!(repacker.push(make_frame(vec![0x99], 0, 0), false).is_none());
        assert_eq!(repacker.pending_count(), 1);
        assert_eq!(repacker.total_bytes(), 1);

        vp9_repacker_clean(&mut repacker);
        assert!(repacker.is_empty());
        assert_eq!(repacker.pending_count(), 0);
    }
}
