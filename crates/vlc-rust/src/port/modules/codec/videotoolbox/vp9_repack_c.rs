//! Port of `videolan/vlc` `modules/codec/videotoolbox/vp9_repack.c` (and `vp9_repack.h`).
//!
//! VP9 superframe repacker for VideoToolbox.
//!
//! Upstream provenance:
//! - Source: `modules/codec/videotoolbox/vp9_repack.c`
//! - Copyright (C) 2023-2026 VideoLabs, VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Bit shift to extract the 3-bit VP9 superframe marker (`0b110` = `0x06`).
pub const VP9_SUPERFRAME_MARKER_SHIFT: u8 = 5;

/// Expected 3-bit superframe marker value (`0b110`).
pub const VP9_SUPERFRAME_MARKER_VALUE: u8 = 0x06;

/// Superframe header prefix (`0xC0` = `0b110_00_000`).
pub const VP9_SUPERFRAME_HEADER_MASK: u8 = 0xC0;

/// Maximum number of frames in a single VP9 superframe index (3-bit count minus 1).
pub const VP9_SUPERFRAME_MAX_FRAMES: u8 = 8;

/// Repacker state for aggregating VP9 invisible frames with a following shown frame
/// into a VP9 Annex B.2 superframe.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Vp9Repacker {
    /// Queued frames awaiting a `show_frame`.
    pub frames: Vec<VlcFrame>,
    /// Number of queued frames (`0..=8`).
    pub count: u8,
    /// Largest frame payload size in bytes among queued frames.
    pub maxsize: usize,
    /// Total queued payload size in bytes.
    pub total: usize,
}

impl Vp9Repacker {
    /// Creates and initializes a new empty `Vp9Repacker`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Initializes (or resets) the repacker state (`vp9_repacker_Init`).
    pub fn init(&mut self) {
        self.frames.clear();
        self.count = 0;
        self.maxsize = 0;
        self.total = 0;
    }

    /// Releases any queued frames and resets the repacker (`vp9_repacker_Clean`).
    pub fn clean(&mut self) {
        self.init();
    }

    /// Pushes a VP9 frame into the repacker (`vp9_repacker_Push`).
    ///
    /// - If `block` is already a VP9 superframe (trailing marker `(last_byte >> 5) == 0x06`),
    ///   any previously aggregated frames are discarded and `Some(block)` is returned.
    /// - If `show_frame` is `true` and no frames are queued, `Some(block)` is returned as-is.
    /// - Otherwise, `block` is appended to the queue. When `show_frame` is `true`, all
    ///   queued frames are gathered into a single VP9 Annex B.2 superframe and returned.
    /// - When `show_frame` is `false`, `None` is returned.
    pub fn push(&mut self, block: VlcFrame, show_frame: bool) -> Option<VlcFrame> {
        if block
            .data
            .last()
            .is_some_and(|&b| (b >> VP9_SUPERFRAME_MARKER_SHIFT) == VP9_SUPERFRAME_MARKER_VALUE)
        {
            /* discard aggregated */
            self.clean();
            self.init();
            return Some(block);
        }

        if show_frame && self.frames.is_empty() {
            return Some(block);
        }

        if self.count == VP9_SUPERFRAME_MAX_FRAMES || usize::MAX - self.total < block.data.len() {
            self.clean();
            self.init();
        }

        self.count += 1;
        self.total += block.data.len();
        if block.data.len() > self.maxsize {
            self.maxsize = block.data.len();
        }
        self.frames.push(block);

        if show_frame {
            /* make superframe from aggregated content B.2 */
            let mut bpf: u8 = 1;
            let mut maxsize = self.maxsize >> 8;
            while maxsize != 0 {
                bpf += 1;
                maxsize >>= 8;
            }

            let idx_len = 1usize
                .saturating_add((self.count as usize).saturating_mul(bpf as usize))
                .saturating_add(1);
            let total_len = match self.total.checked_add(idx_len) {
                Some(len) => len,
                None => {
                    self.clean();
                    self.init();
                    return None;
                }
            };

            /* create index B.2.1 & set superframe headers B.2.2 */
            let header = VP9_SUPERFRAME_HEADER_MASK | ((bpf - 1) << 3) | (self.count - 1);

            let (first_flags, first_pts, first_dts) = match self.frames.first() {
                Some(first) => (first.flags, first.pts, first.dts),
                None => (0, VLC_TICK_INVALID, VLC_TICK_INVALID),
            };

            let mut out_data = Vec::with_capacity(total_len);
            let mut total_length: VlcTick = 0;

            for frame in &self.frames {
                out_data.extend_from_slice(&frame.data);
                total_length = total_length.saturating_add(frame.length);
            }

            out_data.push(header);
            let bpf_usize = bpf as usize;
            for frame in &self.frames {
                let size_le = (frame.data.len() as u64).to_le_bytes();
                out_data.extend_from_slice(&size_le[..bpf_usize]);
            }
            out_data.push(header);

            let mut out = VlcFrame::new(out_data);
            out.flags = first_flags;
            out.pts = first_pts;
            out.dts = first_dts;
            out.length = total_length;

            self.init();
            return Some(out);
        }

        None
    }
}

/// Initializes a `Vp9Repacker` (`vp9_repacker_Init`).
pub fn vp9_repacker_init(repacker: &mut Vp9Repacker) {
    repacker.init();
}

/// Releases queued frames in a `Vp9Repacker` (`vp9_repacker_Clean`).
pub fn vp9_repacker_clean(repacker: &mut Vp9Repacker) {
    repacker.clean();
}

/// Pushes a frame into a `Vp9Repacker` (`vp9_repacker_Push`).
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

    fn make_frame(data: Vec<u8>, pts_ms: i64, dts_ms: i64, length_ms: i64, flags: u32) -> VlcFrame {
        let mut f = VlcFrame::new(data);
        f.pts = vlc_tick_from_ms(pts_ms);
        f.dts = vlc_tick_from_ms(dts_ms);
        f.length = vlc_tick_from_ms(length_ms);
        f.flags = flags;
        f
    }

    #[test]
    fn passthrough_single_shown_frame() {
        let mut repacker = Vp9Repacker::new();
        let frame = make_frame(vec![0x82, 0x49, 0x83, 0x42, 0x00], 100, 90, 33, 0x01);

        let out = vp9_repacker_push(&mut repacker, frame.clone(), true);
        assert_eq!(out, Some(frame));
        assert_eq!(repacker.count, 0);
        assert!(repacker.frames.is_empty());
    }

    #[test]
    fn repack_invisible_and_shown_frames_into_superframe() {
        let mut repacker = Vp9Repacker::new();
        vp9_repacker_init(&mut repacker);

        // 1-byte frame sizes (both <= 255) -> bpf = 1, header = 0xC0 | (0 << 3) | 1 = 0xC1
        let f1 = make_frame(vec![0x10, 0x11, 0x12], 1000, 990, 10, 0x02);
        let f2 = make_frame(vec![0x20, 0x21, 0x22, 0x23, 0x24], 1033, 1023, 23, 0x04);

        assert!(vp9_repacker_push(&mut repacker, f1, false).is_none());
        assert_eq!(repacker.count, 1);
        assert_eq!(repacker.maxsize, 3);
        assert_eq!(repacker.total, 3);

        let out = vp9_repacker_push(&mut repacker, f2, true).expect("superframe emitted");
        assert_eq!(out.pts, vlc_tick_from_ms(1000));
        assert_eq!(out.dts, vlc_tick_from_ms(990));
        assert_eq!(out.length, vlc_tick_from_ms(33));
        assert_eq!(out.flags, 0x02);
        assert_eq!(
            out.data,
            vec![
                0x10, 0x11, 0x12, // frame 1
                0x20, 0x21, 0x22, 0x23, 0x24, // frame 2
                0xC1, 3, 5, 0xC1, // Annex B.2 superframe index (bpf=1, count=2)
            ]
        );
        assert_eq!(repacker.count, 0);
        assert_eq!(repacker.total, 0);
        assert_eq!(repacker.maxsize, 0);
    }

    #[test]
    fn repack_multi_byte_frame_size_index() {
        let mut repacker = Vp9Repacker::new();
        // 300 bytes (> 255) -> bpf = 2, header = 0xC0 | (1 << 3) | 1 = 0xC9
        let big = vec![0xAA; 300];
        let small = vec![0xBB; 4];

        assert!(repacker.push(VlcFrame::new(big.clone()), false).is_none());
        let out = repacker
            .push(VlcFrame::new(small.clone()), true)
            .expect("superframe emitted");

        // Total = 300 + 4 + (1 + 2 * 2 + 1) = 310
        assert_eq!(out.data.len(), 310);
        let idx = &out.data[304..];
        // 300 = 0x012C -> [0x2C, 0x01]; 4 -> [0x04, 0x00]
        assert_eq!(idx, &[0xC9, 0x2C, 0x01, 0x04, 0x00, 0xC9]);
    }

    #[test]
    fn existing_superframe_discards_aggregated() {
        let mut repacker = Vp9Repacker::new();
        assert!(repacker.push(VlcFrame::new(vec![0x01, 0x02]), false).is_none());
        assert_eq!(repacker.count, 1);

        // Trailing byte 0xC0 has (0xC0 >> 5) == 0x06 -> already a superframe
        let existing_sf = VlcFrame::new(vec![0x99, 0xC0, 0x01, 0xC0]);
        let out = repacker.push(existing_sf.clone(), false);
        assert_eq!(out, Some(existing_sf));
        assert_eq!(repacker.count, 0);
        assert_eq!(repacker.total, 0);
        assert_eq!(repacker.maxsize, 0);
        assert!(repacker.frames.is_empty());
    }

    #[test]
    fn max_eight_frames_overflow_resets_queue_and_clean_works() {
        let mut repacker = Vp9Repacker::new();
        for i in 0..8u8 {
            assert!(repacker.push(VlcFrame::new(vec![i]), false).is_none());
        }
        assert_eq!(repacker.count, 8);

        // 9th frame triggers reset of the previous 8 frames, then queues frame 9.
        assert!(repacker.push(VlcFrame::new(vec![0x55, 0x56]), false).is_none());
        assert_eq!(repacker.count, 1);
        assert_eq!(repacker.total, 2);
        assert_eq!(repacker.maxsize, 2);

        let out = repacker
            .push(VlcFrame::new(vec![0x77]), true)
            .expect("2-frame superframe emitted");
        assert_eq!(out.data, vec![0x55, 0x56, 0x77, 0xC1, 2, 1, 0xC1]);

        assert!(repacker.push(VlcFrame::new(vec![0x11]), false).is_none());
        vp9_repacker_clean(&mut repacker);
        assert_eq!(repacker.count, 0);
        assert!(repacker.frames.is_empty());
    }
}
