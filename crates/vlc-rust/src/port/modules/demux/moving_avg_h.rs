//! Pure-Rust port of `videolan/vlc` `modules/demux/moving_avg.h` (moving average helper).
//!
//! Upstream provenance:
//! - Source: `modules/demux/moving_avg.h`
//! - Copyright © 2018 VideoLabs, VideoLAN, VLC authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;

/// Number of packet slots retained in the moving-average ring buffer (`MVA_PACKETS`).
pub const MVA_PACKETS: usize = 6;

/// Single packet timing entry in [`MovingAverage`] (`struct mva_packet_s`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct MvaPacket {
    pub duration: VlcTick,
    pub dts: VlcTick,
    pub diff: VlcTick,
}

/// Fixed-window trimmed moving average over packet durations/DTS deltas (`struct moving_average_s`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MovingAverage {
    pub packets: [MvaPacket; MVA_PACKETS],
    pub i_packet: usize,
}

impl Default for MovingAverage {
    fn default() -> Self {
        Self::new()
    }
}

impl MovingAverage {
    /// Creates a new zero-initialized moving average tracker.
    pub const fn new() -> Self {
        Self {
            packets: [MvaPacket {
                duration: 0,
                dts: 0,
                diff: 0,
            }; MVA_PACKETS],
            i_packet: 0,
        }
    }

    /// Resets the moving average state (`mva_init`).
    pub fn init(&mut self) {
        self.i_packet = 0;
    }

    /// Appends a packet with `dts` and `duration` into the ring buffer (`mva_add`).
    ///
    /// Initializes `diff` to `duration`; callers may later update the previous packet's `diff`
    /// via [`Self::last_packet_mut`] when the next DTS arrives.
    pub fn add(&mut self, dts: VlcTick, duration: VlcTick) {
        let idx = self.i_packet % MVA_PACKETS;
        self.packets[idx].dts = dts;
        self.packets[idx].duration = duration;
        self.packets[idx].diff = duration;
        self.i_packet += 1;
    }

    /// Computes the moving average of `diff` across the active window (`mva_get`).
    ///
    /// When at least `MVA_PACKETS` samples have been recorded, the single minimum and single
    /// maximum `diff` entries in the window are excluded before averaging. The most recent packet
    /// is also ignored if its `diff` is `0`.
    pub fn get(&self) -> VlcTick {
        let start;
        let mut min_idx: Option<usize> = None;
        let mut max_idx: Option<usize> = None;

        if self.i_packet >= MVA_PACKETS {
            start = self.i_packet - MVA_PACKETS;
            for i in start..self.i_packet {
                let idx = i % MVA_PACKETS;
                let diff = self.packets[idx].diff;

                if min_idx.is_none_or(|m| diff < self.packets[m].diff) {
                    min_idx = Some(idx);
                }
                if max_idx.is_none_or(|m| diff > self.packets[m].diff) {
                    max_idx = Some(idx);
                }
            }
        } else {
            start = 0;
        }

        let mut count: i128 = 0;
        let mut avgdiff: i128 = 0;
        for i in start..self.i_packet {
            let idx = i % MVA_PACKETS;
            if Some(idx) == min_idx || Some(idx) == max_idx {
                continue;
            }
            let diff = self.packets[idx].diff;
            if diff != 0 || (i + 1) < self.i_packet {
                avgdiff += i128::from(diff);
                count += 1;
            }
        }

        if count > 0 {
            (avgdiff / count) as VlcTick
        } else {
            0
        }
    }

    /// Returns a shared reference to the most recently added packet, if any.
    pub fn last_packet(&self) -> Option<&MvaPacket> {
        if self.i_packet > 0 {
            Some(&self.packets[(self.i_packet - 1) % MVA_PACKETS])
        } else {
            None
        }
    }

    /// Returns a mutable reference to the most recently added packet, if any (`mva_getLastPacket`).
    pub fn last_packet_mut(&mut self) -> Option<&mut MvaPacket> {
        if self.i_packet > 0 {
            Some(&mut self.packets[(self.i_packet - 1) % MVA_PACKETS])
        } else {
            None
        }
    }

    /// Returns the `dts` of the most recently added packet, or `0` if empty (`mva_getLastDTS`).
    pub fn last_dts(&self) -> VlcTick {
        self.last_packet().map_or(0, |p| p.dts)
    }
}

/// Resets `m` (`mva_init`).
pub fn mva_init(m: &mut MovingAverage) {
    m.init();
}

/// Appends a packet `(dts, duration)` to `m` (`mva_add`).
pub fn mva_add(m: &mut MovingAverage, dts: VlcTick, duration: VlcTick) {
    m.add(dts, duration);
}

/// Computes the trimmed moving average from `m` (`mva_get`).
pub fn mva_get(m: &MovingAverage) -> VlcTick {
    m.get()
}

/// Returns a mutable reference to the most recently added packet in `m` (`mva_getLastPacket`).
pub fn mva_get_last_packet(m: &mut MovingAverage) -> Option<&mut MvaPacket> {
    m.last_packet_mut()
}

/// Returns the last packet's DTS in `m`, or `0` if none (`mva_getLastDTS`).
pub fn mva_get_last_dts(m: &MovingAverage) -> VlcTick {
    m.last_dts()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_last_packet_queries() {
        let mut m = MovingAverage::new();
        assert_eq!(mva_get(&m), 0);
        assert_eq!(mva_get_last_dts(&m), 0);
        assert!(mva_get_last_packet(&mut m).is_none());

        mva_add(&mut m, vlc_tick_from_ms(100), 0);
        // Single packet with diff == 0 is ignored because it is the last packet.
        assert_eq!(mva_get(&m), 0);
        assert_eq!(mva_get_last_dts(&m), vlc_tick_from_ms(100));

        if let Some(pkt) = mva_get_last_packet(&mut m) {
            pkt.diff = vlc_tick_from_ms(40);
        }
        assert_eq!(mva_get(&m), vlc_tick_from_ms(40));

        mva_init(&mut m);
        assert_eq!(m.i_packet, 0);
        assert_eq!(mva_get(&m), 0);
        assert_eq!(mva_get_last_dts(&m), 0);
    }

    #[test]
    fn trimmed_average_excludes_single_min_and_max_after_full_window() {
        let mut m = MovingAverage::new();
        let durations_ms = [10, 100, 100, 100, 100, 500];
        for (i, &dur) in durations_ms.iter().enumerate() {
            mva_add(&mut m, vlc_tick_from_ms(i as i64 * 100), vlc_tick_from_ms(dur));
        }
        assert_eq!(mva_get(&m), vlc_tick_from_ms(100));

        // Wrap around the 6-slot ring buffer, replacing the 10ms and 100ms entries.
        mva_add(&mut m, vlc_tick_from_ms(600), vlc_tick_from_ms(200));
        mva_add(&mut m, vlc_tick_from_ms(700), vlc_tick_from_ms(200));
        // Active window: [100, 100, 100, 500, 200, 200] -> drops 100 and 500 -> (100+100+200+200)/4 = 150ms.
        assert_eq!(mva_get(&m), vlc_tick_from_ms(150));
    }

    #[test]
    fn uniform_full_window_and_partial_zero_last_packet() {
        let mut m = MovingAverage::new();
        for i in 0..MVA_PACKETS {
            mva_add(&mut m, vlc_tick_from_ms(i as i64 * 33), vlc_tick_from_ms(33));
        }
        // When all entries are equal, min and max alias the same slot; remaining 5 entries average to 33ms.
        assert_eq!(mva_get(&m), vlc_tick_from_ms(33));

        // Partial window with a trailing zero-duration packet: earlier zero packets count, trailing one does not.
        mva_init(&mut m);
        mva_add(&mut m, 10, 0);
        mva_add(&mut m, 20, 0);
        assert_eq!(mva_get(&m), 0);

        mva_init(&mut m);
        mva_add(&mut m, 10, 100);
        mva_add(&mut m, 20, 0);
        assert_eq!(mva_get(&m), 100);
    }
}
