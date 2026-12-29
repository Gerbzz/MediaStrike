//! Pure-Rust port of `videolan/vlc` `src/video_output/statistic.h`.
//!
//! Upstream provenance:
//! - File: `src/video_output/statistic.h` (vout statistic)
//! - Copyright (C) 2009 Laurent Aimar <fenrir _AT_ videolan _DOT_ org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#[allow(unused_imports)]
use crate::prelude::*;
use std::sync::atomic::{AtomicU32, Ordering};

/// Snapshot of video output frame statistics returned by [`VoutStatistic::get_reset`]
/// or [`VoutStatistic::snapshot`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VoutStatisticSnapshot {
    pub displayed: u32,
    pub lost: u32,
    pub late: u32,
}

/// Atomic video output frame counters (`vout_statistic_t`).
///
/// NOTE (from upstream): Each statistic counter is atomic on its own, so one
/// counter might be slightly older than another if read concurrently while
/// multiple counters are updated simultaneously.
#[derive(Debug, Default)]
pub struct VoutStatistic {
    pub displayed: AtomicU32,
    pub lost: AtomicU32,
    pub late: AtomicU32,
}

impl VoutStatistic {
    /// Creates a new zero-initialized `VoutStatistic`.
    pub const fn new() -> Self {
        Self {
            displayed: AtomicU32::new(0),
            lost: AtomicU32::new(0),
            late: AtomicU32::new(0),
        }
    }

    /// Initializes (resets) all counters to `0` (`vout_statistic_Init`).
    pub fn init(&self) {
        self.displayed.store(0, Ordering::Relaxed);
        self.lost.store(0, Ordering::Relaxed);
        self.late.store(0, Ordering::Relaxed);
    }

    /// Cleans up the statistic state (`vout_statistic_Clean`, no-op).
    pub fn clean(&self) {}

    /// Atomically reads and resets all counters to `0` (`vout_statistic_GetReset`).
    pub fn get_reset(&self) -> VoutStatisticSnapshot {
        VoutStatisticSnapshot {
            displayed: self.displayed.swap(0, Ordering::Relaxed),
            lost: self.lost.swap(0, Ordering::Relaxed),
            late: self.late.swap(0, Ordering::Relaxed),
        }
    }

    /// Atomically reads and resets all counters into out-parameters
    /// (`vout_statistic_GetReset`).
    pub fn get_reset_into(&self, displayed: &mut u32, lost: &mut u32, late: &mut u32) {
        *displayed = self.displayed.swap(0, Ordering::Relaxed);
        *lost = self.lost.swap(0, Ordering::Relaxed);
        *late = self.late.swap(0, Ordering::Relaxed);
    }

    /// Non-destructive atomic read of the current counters.
    pub fn snapshot(&self) -> VoutStatisticSnapshot {
        VoutStatisticSnapshot {
            displayed: self.displayed.load(Ordering::Relaxed),
            lost: self.lost.load(Ordering::Relaxed),
            late: self.late.load(Ordering::Relaxed),
        }
    }

    /// Adds `displayed` to the displayed-frame counter (`vout_statistic_AddDisplayed`).
    ///
    /// Uses wrapping two's-complement conversion matching C `atomic_fetch_add_explicit`
    /// on `atomic_uint` with an `int` argument.
    pub fn add_displayed(&self, displayed: i32) {
        self.displayed
            .fetch_add(displayed as u32, Ordering::Relaxed);
    }

    /// Adds `lost` to the lost-frame counter (`vout_statistic_AddLost`).
    pub fn add_lost(&self, lost: i32) {
        self.lost.fetch_add(lost as u32, Ordering::Relaxed);
    }

    /// Adds `late` to the late-frame counter (`vout_statistic_AddLate`).
    pub fn add_late(&self, late: i32) {
        self.late.fetch_add(late as u32, Ordering::Relaxed);
    }
}

/// Free-function wrapper matching `vout_statistic_Init`.
pub fn vout_statistic_init(stat: &VoutStatistic) {
    stat.init();
}

/// Free-function wrapper matching `vout_statistic_Clean`.
pub fn vout_statistic_clean(stat: &VoutStatistic) {
    stat.clean();
}

/// Free-function wrapper matching `vout_statistic_GetReset`.
pub fn vout_statistic_get_reset(
    stat: &VoutStatistic,
    displayed: &mut u32,
    lost: &mut u32,
    late: &mut u32,
) {
    stat.get_reset_into(displayed, lost, late);
}

/// Free-function wrapper matching `vout_statistic_AddDisplayed`.
pub fn vout_statistic_add_displayed(stat: &VoutStatistic, displayed: i32) {
    stat.add_displayed(displayed);
}

/// Free-function wrapper matching `vout_statistic_AddLost`.
pub fn vout_statistic_add_lost(stat: &VoutStatistic, lost: i32) {
    stat.add_lost(lost);
}

/// Free-function wrapper matching `vout_statistic_AddLate`.
pub fn vout_statistic_add_late(stat: &VoutStatistic, late: i32) {
    stat.add_late(late);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_and_default_start_at_zero() {
        let stat_new = VoutStatistic::new();
        let stat_def = VoutStatistic::default();

        assert_eq!(stat_new.snapshot(), VoutStatisticSnapshot::default());
        assert_eq!(stat_def.get_reset(), VoutStatisticSnapshot { displayed: 0, lost: 0, late: 0 });

        stat_new.add_displayed(3);
        stat_new.add_lost(2);
        stat_new.add_late(1);
        vout_statistic_init(&stat_new);
        assert_eq!(stat_new.snapshot(), VoutStatisticSnapshot { displayed: 0, lost: 0, late: 0 });
        vout_statistic_clean(&stat_new);
    }

    #[test]
    fn add_and_get_reset_accumulates_and_clears() {
        let stat = VoutStatistic::new();
        vout_statistic_add_displayed(&stat, 10);
        vout_statistic_add_displayed(&stat, 5);
        vout_statistic_add_lost(&stat, 2);
        vout_statistic_add_late(&stat, 4);

        let first = stat.get_reset();
        assert_eq!(
            first,
            VoutStatisticSnapshot {
                displayed: 15,
                lost: 2,
                late: 4,
            }
        );

        let second = stat.get_reset();
        assert_eq!(
            second,
            VoutStatisticSnapshot {
                displayed: 0,
                lost: 0,
                late: 0,
            }
        );
    }

    #[test]
    fn get_reset_into_updates_out_params_and_resets() {
        let stat = VoutStatistic::new();
        stat.add_displayed(7);
        stat.add_lost(1);
        stat.add_late(3);

        let mut displayed = 99;
        let mut lost = 99;
        let mut late = 99;
        vout_statistic_get_reset(&stat, &mut displayed, &mut lost, &mut late);

        assert_eq!((displayed, lost, late), (7, 1, 3));
        assert_eq!(
            stat.snapshot(),
            VoutStatisticSnapshot {
                displayed: 0,
                lost: 0,
                late: 0,
            }
        );
    }

    #[test]
    fn wrapping_negative_deltas_and_concurrent_updates() {
        let stat = VoutStatistic::new();
        stat.add_displayed(5);
        stat.add_displayed(-2);
        assert_eq!(stat.get_reset().displayed, 3);

        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    for _ in 0..250 {
                        stat.add_displayed(1);
                        stat.add_lost(2);
                        stat.add_late(3);
                    }
                });
            }
        });

        let snap = stat.get_reset();
        assert_eq!(
            snap,
            VoutStatisticSnapshot {
                displayed: 1_000,
                lost: 2_000,
                late: 3_000,
            }
        );
    }
}
