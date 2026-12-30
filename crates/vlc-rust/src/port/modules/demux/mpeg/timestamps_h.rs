//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/timestamps.h`:
//! MPEG TS/PS 90 kHz timestamp scaling and 33-bit PCR wrap-around helpers.
//!
//! Upstream provenance: `modules/demux/mpeg/timestamps.h`
//! Copyright (C) 2004-2016 VLC authors and VideoLAN
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later (per upstream VLC headers).

use crate::prelude::*;

// Upstream `_Static_assert(CLOCK_FREQ == 1000000, "FROM|TO_SCALE_NZ not matching CLOCK_FREQ");`
const _: () = assert!(
    CLOCK_FREQ == 1_000_000,
    "FROM|TO_SCALE_NZ not matching CLOCK_FREQ"
);

/// 90 kHz MPEG-TS/PS timestamp type (`ts_90khz_t`).
pub type Ts90Khz = i64;

/// C-compatible alias for [`Ts90Khz`] (`ts_90khz_t`).
pub type ts_90khz_t = Ts90Khz;

/// Sentinel indicating an invalid 90 kHz timestamp (`TS_90KHZ_INVALID`).
pub const TS_90KHZ_INVALID: Ts90Khz = -1;

/// Full 33-bit 90 kHz rollover span in `VlcTick` (non-zero-anchored, `TS_33BITS_ROLL_NZ`).
pub const TS_33BITS_ROLL_NZ: VlcTick = from_scale_nz(0x1_FFFF_FFFF);

/// Half of the 33-bit 90 kHz rollover span in `VlcTick` (non-zero-anchored, `TS_33BITS_HALF_ROLL_NZ`).
pub const TS_33BITS_HALF_ROLL_NZ: VlcTick = from_scale_nz(0x0_FFFF_FFFF);

/// Converts a 90 kHz value to `VlcTick` without `VLC_TICK_0` offset (`FROM_SCALE_NZ`).
#[inline]
pub const fn from_scale_nz(x: Ts90Khz) -> VlcTick {
    ((x as i128 * 100) / 9) as VlcTick
}

/// Converts a `VlcTick` duration to 90 kHz units without `VLC_TICK_0` offset (`TO_SCALE_NZ`).
#[inline]
pub const fn to_scale_nz(x: VlcTick) -> Ts90Khz {
    ((x as i128 * 9) / 100) as Ts90Khz
}

/// Converts a 90 kHz timestamp to `VlcTick` anchored at `VLC_TICK_0` (`FROM_SCALE`).
#[inline]
pub const fn from_scale(x: Ts90Khz) -> VlcTick {
    VLC_TICK_0.saturating_add(from_scale_nz(x))
}

/// Converts a `VlcTick` timestamp anchored at `VLC_TICK_0` to 90 kHz units (`TO_SCALE`).
#[inline]
pub const fn to_scale(x: VlcTick) -> Ts90Khz {
    to_scale_nz(x.saturating_sub(VLC_TICK_0))
}

/// C-compatible alias for [`from_scale_nz`] (`FROM_SCALE_NZ`).
#[inline]
pub const fn FROM_SCALE_NZ(x: Ts90Khz) -> VlcTick {
    from_scale_nz(x)
}

/// C-compatible alias for [`to_scale_nz`] (`TO_SCALE_NZ`).
#[inline]
pub const fn TO_SCALE_NZ(x: VlcTick) -> Ts90Khz {
    to_scale_nz(x)
}

/// C-compatible alias for [`from_scale`] (`FROM_SCALE`).
#[inline]
pub const fn FROM_SCALE(x: Ts90Khz) -> VlcTick {
    from_scale(x)
}

/// C-compatible alias for [`to_scale`] (`TO_SCALE`).
#[inline]
pub const fn TO_SCALE(x: VlcTick) -> Ts90Khz {
    to_scale(x)
}

/// Unwraps a 33-bit-derived timestamp relative to `past_pcr` (`TimeStampWrapAround`).
///
/// If `past_pcr` is `VLC_TICK_INVALID` or `time >= past_pcr`, returns `time` unchanged.
/// Otherwise, if `past_pcr - time >= TS_33BITS_HALF_ROLL_NZ`, advances `time` by the
/// minimum multiple of `TS_33BITS_ROLL_NZ` required to catch up past the wrap boundary.
#[inline]
pub const fn time_stamp_wrap_around(past_pcr: VlcTick, mut time: VlcTick) -> VlcTick {
    if past_pcr == VLC_TICK_INVALID || time >= past_pcr {
        return time;
    }

    let delta = (past_pcr as i128) - (time as i128);
    let half_roll = TS_33BITS_HALF_ROLL_NZ as i128;
    let roll = TS_33BITS_ROLL_NZ as i128;
    if delta >= half_roll {
        let rolls = (delta + roll - 1) / roll;
        time = ((time as i128) + rolls * roll) as VlcTick;
    }

    time
}

/// C-compatible alias for [`time_stamp_wrap_around`] (`TimeStampWrapAround`).
#[inline]
pub const fn TimeStampWrapAround(i_past_pcr: VlcTick, i_time: VlcTick) -> VlcTick {
    time_stamp_wrap_around(i_past_pcr, i_time)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_constants_and_conversions() {
        assert_eq!(TS_90KHZ_INVALID, -1);
        assert_eq!(from_scale_nz(90_000), CLOCK_FREQ);
        assert_eq!(to_scale_nz(CLOCK_FREQ), 90_000);
        assert_eq!(from_scale(0), VLC_TICK_0);
        assert_eq!(to_scale(VLC_TICK_0), 0);
        assert_eq!(from_scale(90_000), VLC_TICK_0 + CLOCK_FREQ);
        assert_eq!(to_scale(VLC_TICK_0 + CLOCK_FREQ), 90_000);
        assert_eq!(TS_33BITS_ROLL_NZ, 95_443_717_677);
        assert_eq!(TS_33BITS_HALF_ROLL_NZ, 47_721_858_833);
    }

    #[test]
    fn wrap_around_invalid_and_monotonic() {
        let t = from_scale(180_000);
        assert_eq!(time_stamp_wrap_around(VLC_TICK_INVALID, t), t);
        assert_eq!(time_stamp_wrap_around(t, t), t);
        assert_eq!(time_stamp_wrap_around(t, t + 1000), t + 1000);
    }

    #[test]
    fn wrap_around_small_backward_delta_does_not_roll() {
        let pcr = from_scale(1_000_000);
        let earlier = pcr - (TS_33BITS_HALF_ROLL_NZ - 1);
        assert_eq!(time_stamp_wrap_around(pcr, earlier), earlier);
    }

    #[test]
    fn wrap_around_single_and_multi_roll() {
        // Single 33-bit wrap: past PCR is near 2^33 - 1, new timestamp wrapped past 0.
        let past_pcr = from_scale(0x1_FFFF_FF00);
        let wrapped = from_scale(0x0000_0100);
        let unwrapped = TimeStampWrapAround(past_pcr, wrapped);
        assert_eq!(unwrapped, wrapped + TS_33BITS_ROLL_NZ);
        assert!(unwrapped >= past_pcr);

        // Exactly at half-roll threshold triggers 1 roll.
        let threshold_time = past_pcr - TS_33BITS_HALF_ROLL_NZ;
        assert_eq!(
            time_stamp_wrap_around(past_pcr, threshold_time),
            threshold_time + TS_33BITS_ROLL_NZ
        );

        // Multi-roll catch-up across 2 full 33-bit wrap periods.
        let multi_past = VLC_TICK_0 + 2 * TS_33BITS_ROLL_NZ + 1_000;
        let base = VLC_TICK_0 + 500;
        assert_eq!(
            time_stamp_wrap_around(multi_past, base),
            base + 3 * TS_33BITS_ROLL_NZ
        );
    }
}
