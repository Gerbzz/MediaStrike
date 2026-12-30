//! Pure-Rust port of `videolan/vlc` `modules/access/live555_dtsgen.h`
//! (DTS rebuilder for PTS-only RTP/RTSP streams).
//!
//! Upstream provenance:
//! - File: `modules/access/live555_dtsgen.h`
//! - Copyright (C) 2018 VideoLabs, VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Maximum supported frame reordering depth (`DTSGEN_REORDER_MAX`).
pub const DTSGEN_REORDER_MAX: usize = 4;

/// History buffer capacity (`DTSGEN_HISTORY_COUNT = DTSGEN_REORDER_MAX + 2`).
pub const DTSGEN_HISTORY_COUNT: usize = DTSGEN_REORDER_MAX + 2;

/// DTS generator state for PTS-only streams (`struct dtsgen_t`).
///
/// RTSP delivers frames in decode order while often providing only PTS timestamps.
/// This state machine dynamically detects the stream's reorder depth over the first
/// `DTSGEN_HISTORY_COUNT` packets, produces a gently incrementing startup DTS to
/// guarantee monotonicity while reorder depth is still being learned, and thereafter
/// emits the `reorderdepth`-th previous ordered PTS as the current DTS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DtsGen {
    pub history: [VlcTick; DTSGEN_HISTORY_COUNT],
    pub ordereddts: [VlcTick; DTSGEN_HISTORY_COUNT],
    pub i_startingdts: VlcTick,
    pub i_startingdiff: VlcTick,
    pub reorderdepth: usize,
    pub count: usize,
}

/// Upstream C struct name alias (`dtsgen_t`).
#[allow(non_camel_case_types)]
pub type dtsgen_t = DtsGen;

impl Default for DtsGen {
    fn default() -> Self {
        Self::new()
    }
}

impl DtsGen {
    /// Creates and initializes a new `DtsGen` instance (`dtsgen_Init`).
    pub const fn new() -> Self {
        Self {
            history: [VLC_TICK_INVALID; DTSGEN_HISTORY_COUNT],
            ordereddts: [VLC_TICK_INVALID; DTSGEN_HISTORY_COUNT],
            i_startingdts: VLC_TICK_INVALID,
            i_startingdiff: 0,
            reorderdepth: 0,
            count: 0,
        }
    }

    /// Initializes the DTS generator state (`dtsgen_Init`).
    pub fn init(&mut self) {
        self.count = 0;
        self.reorderdepth = 0;
    }

    /// Resets the DTS generator state on stream resynchronization (`dtsgen_Resync`).
    pub fn resync(&mut self) {
        self.count = 0;
        self.reorderdepth = 0;
    }

    /// Releases any resources held by the generator (`dtsgen_Clean`, no-op).
    pub fn clean(&mut self) {}

    /// Feeds the next presentation timestamp (PTS) in reception/decode order (`dtsgen_AddNextPTS`).
    pub fn add_next_pts(&mut self, i_pts: VlcTick) {
        // Check saved PTS in reception order to detect reordering depth.
        // Note: upstream checks the single computed index `i` and breaks immediately.
        if self.count > 0 && self.count < DTSGEN_HISTORY_COUNT {
            let i = if self.count > 1 + self.reorderdepth {
                self.count - (1 + self.reorderdepth)
            } else {
                0
            };

            if i < self.count && self.history[i] > i_pts && self.reorderdepth < DTSGEN_REORDER_MAX {
                self.reorderdepth += 1;
            }
        }

        // Insert current PTS into history and ordereddts buffers.
        if self.count == DTSGEN_HISTORY_COUNT {
            self.ordereddts[0] = i_pts; // replace lowest
            self.history.copy_within(1..self.count, 0);
        } else {
            self.history[self.count] = i_pts;
            self.ordereddts[self.count] = i_pts;
            self.count += 1;
        }

        // Order PTS values in `ordereddts` to derive monotonic DTS values.
        self.ordereddts[..self.count].sort_unstable();
    }

    /// Computes and returns the next DTS based on observed PTS history (`dtsgen_GetDTS`).
    ///
    /// Returns [`VLC_TICK_INVALID`] when no PTS has been fed yet (`count == 0`).
    pub fn get_dts(&mut self) -> VlcTick {
        let mut i_dts = VLC_TICK_INVALID;

        // When we have inspected enough packets, use the reorderdepth-th packet as DTS.
        if self.count > DTSGEN_REORDER_MAX {
            i_dts = self.ordereddts[self.count - self.reorderdepth - 1];
        }
        // When starting, craft a slowly incrementing DTS so we cannot go backward
        // if reordering is later detected.
        else if self.count == 1 {
            i_dts = self.history[0]
                .saturating_sub(vlc_tick_from_ms(150))
                .max(VLC_TICK_0);
            self.i_startingdts = i_dts;
            self.i_startingdiff = self.history[0].saturating_sub(i_dts);
        } else if self.count > 1 {
            let mut i_diff = self.ordereddts[self.count - 1].saturating_sub(self.ordereddts[0]);
            i_diff = self.i_startingdiff.min(i_diff);
            self.i_startingdts = self
                .i_startingdts
                .saturating_add(i_diff / (DTSGEN_REORDER_MAX as VlcTick));
            i_dts = self.i_startingdts;
        }

        i_dts
    }

    /// Formats diagnostic output matching upstream `dtsgen_Debug` when `pts` is valid.
    pub fn debug_info(&self, dts: VlcTick, pts: VlcTick) -> Option<String> {
        if pts == VLC_TICK_INVALID {
            return None;
        }
        let modulus = 10 * CLOCK_FREQ;
        Some(format!(
            "dtsgen {} / pts {} diff {}, pkt count {}, reorder {}",
            dts % modulus,
            pts % modulus,
            pts.saturating_sub(dts) % modulus,
            self.count,
            self.reorderdepth,
        ))
    }
}

/// Initializes a `DtsGen` instance (`dtsgen_Init`).
#[allow(non_snake_case)]
pub fn dtsgen_Init(d: &mut DtsGen) {
    d.init();
}

/// Resets a `DtsGen` instance (`dtsgen_Resync`).
#[allow(non_snake_case)]
pub fn dtsgen_Resync(d: &mut DtsGen) {
    d.resync();
}

/// Feeds the next PTS into a `DtsGen` instance (`dtsgen_AddNextPTS`).
#[allow(non_snake_case)]
pub fn dtsgen_AddNextPTS(d: &mut DtsGen, i_pts: VlcTick) {
    d.add_next_pts(i_pts);
}

/// Computes the next DTS from a `DtsGen` instance (`dtsgen_GetDTS`).
#[allow(non_snake_case)]
pub fn dtsgen_GetDTS(d: &mut DtsGen) -> VlcTick {
    d.get_dts()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_empty_state() {
        assert_eq!(DTSGEN_REORDER_MAX, 4);
        assert_eq!(DTSGEN_HISTORY_COUNT, 6);

        let mut d = DtsGen::new();
        assert_eq!(d.count, 0);
        assert_eq!(d.reorderdepth, 0);
        assert_eq!(d.get_dts(), VLC_TICK_INVALID);
        assert_eq!(d.debug_info(VLC_TICK_INVALID, VLC_TICK_INVALID), None);
    }

    #[test]
    fn monotonic_no_reorder_stream() {
        let mut d = DtsGen::new();
        // 30 fps stream (~33.333 ms per frame), no B-frame reordering: P0, P1, P2, ...
        let base = vlc_tick_from_sec(10);
        let step = vlc_tick_from_ms(33);
        let mut prev_dts = VLC_TICK_INVALID;

        for k in 0..10 {
            let pts = base + k * step;
            d.add_next_pts(pts);
            let dts = d.get_dts();
            assert_ne!(dts, VLC_TICK_INVALID);
            assert!(dts <= pts, "DTS ({dts}) must not exceed PTS ({pts})");
            if prev_dts != VLC_TICK_INVALID {
                assert!(dts > prev_dts, "DTS must be strictly increasing: {prev_dts} -> {dts}");
            }
            prev_dts = dts;
        }

        assert_eq!(d.reorderdepth, 0);
        assert_eq!(d.count, DTSGEN_HISTORY_COUNT);
    }

    #[test]
    fn reordered_b_frame_stream_detects_depth_and_stays_monotonic() {
        let mut d = DtsGen::new();
        // Decode-order PTS sequence with reorder depth 1: P0, P2, P1, P4, P3, P6, P5, P8, P7
        let base = vlc_tick_from_sec(1);
        let step = vlc_tick_from_ms(40);
        let pts_seq = [0, 2, 1, 4, 3, 6, 5, 8, 7];

        let mut dts_out = Vec::new();
        for idx in pts_seq {
            let pts = base + idx * step;
            d.add_next_pts(pts);
            let dts = d.get_dts();
            assert!(dts <= pts, "DTS ({dts}) exceeded PTS ({pts})");
            dts_out.push(dts);
        }

        assert!(d.reorderdepth >= 1);
        for w in dts_out.windows(2) {
            assert!(w[0] < w[1], "DTS sequence not strictly monotonic: {:?}", dts_out);
        }
    }

    #[test]
    fn startup_clamp_and_resync() {
        let mut d = DtsGen::new();
        // Very early PTS near VLC_TICK_0 clamps starting DTS to VLC_TICK_0.
        d.add_next_pts(VLC_TICK_0 + vlc_tick_from_ms(10));
        let first_dts = d.get_dts();
        assert_eq!(first_dts, VLC_TICK_0);
        assert_eq!(d.i_startingdiff, vlc_tick_from_ms(10));

        assert!(d.debug_info(first_dts, VLC_TICK_0 + vlc_tick_from_ms(10)).is_some());

        d.resync();
        assert_eq!(d.count, 0);
        assert_eq!(d.reorderdepth, 0);
        assert_eq!(d.get_dts(), VLC_TICK_INVALID);
    }
}
