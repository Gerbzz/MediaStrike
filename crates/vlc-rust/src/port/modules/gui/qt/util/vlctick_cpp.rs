//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/vlctick.cpp`
//! (with companion interface from `modules/gui/qt/util/vlctick.hpp`).
//!
//! Upstream provenance: Copyright (C) 2019 VLC authors and VideoLAN.
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//! LGPL-2.1-or-later, matching `videolan/vlc` `modules/gui/qt/util/vlctick.cpp`.

use std::fmt;
use std::ops::{Add, AddAssign, Mul, Sub, SubAssign};

use crate::prelude::*;

/// Formatting flags mirroring `VLCTick::FormatFlag`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FormatFlag {
    SubSecondFormattedAsMS = 1,
}

/// Legacy default flag value for sub-second formatting in milliseconds.
pub const SUB_SECOND_FORMATTED_AS_MS: i32 = FormatFlag::SubSecondFormattedAsMS as i32;

/// Round `number` to the nearest multiple of `multiple`, matching the anonymous
/// `roundNearestMultiple` helper in `vlctick.cpp`.
pub fn round_nearest_multiple(number: i64, multiple: i64) -> i64 {
    if multiple == 0 {
        return number;
    }
    let mut result = number.saturating_add(multiple / 2);
    result -= result % multiple;
    result
}

/// Convert a `VlcTick` interval to floating-point seconds (`secf_from_vlc_tick`).
pub fn secf_from_vlc_tick(tick: VlcTick) -> f64 {
    tick as f64 / CLOCK_FREQ as f64
}

/// Shared behavior corresponding to the abstract `VLCTick` base class.
pub trait VlcTickBase {
    fn valid(&self) -> bool;
    fn to_vlc_tick(&self) -> VlcTick;
    fn as_milliseconds(&self) -> i64;
    fn as_seconds(&self) -> i64;

    fn is_sub_second(&self) -> bool {
        self.valid() && self.as_milliseconds() < 1000
    }

    fn is_sub_hour(&self) -> bool {
        self.valid() && self.as_seconds() < 3600
    }

    /// Format as `MM:SS`, `HH:MM:SS`, or `<ms> ms` when sub-second and
    /// `SubSecondFormattedAsMS` is set (truncating milliseconds toward 0).
    fn format_hms(&self, format_flags: i32) -> String {
        if !self.valid() {
            return "--:--".to_string();
        }

        if !self.is_sub_second() || (format_flags & SUB_SECOND_FORMATTED_AS_MS) == 0 {
            let t_sec = self.as_seconds();
            let sec = t_sec % 60;
            let min = (t_sec / 60) % 60;
            let hour = t_sec / 3600;

            if hour == 0 {
                format!("{min:02}:{sec:02}")
            } else {
                format!("{hour:02}:{min:02}:{sec:02}")
            }
        } else {
            format!("{} ms", self.as_milliseconds())
        }
    }

    /// Format in long literal form (`"%1 h %2 min"`, `"%1 min %2 s"`, `"%1 sec"`, or `"%1 ms"`).
    fn format_long(&self, format_flags: i32) -> String {
        if !self.valid() {
            return "--:--".to_string();
        }

        let mut t_ms = self.as_milliseconds();
        if t_ms >= 60 * 60 * 1000 {
            t_ms = round_nearest_multiple(t_ms, 60 * 1000);
            let t_sec = t_ms / 1000;
            let min = (t_sec / 60) % 60;
            let hour = t_sec / 3600;
            format!("{hour} h {min} min")
        } else if !self.is_sub_second() || (format_flags & SUB_SECOND_FORMATTED_AS_MS) == 0 {
            t_ms = round_nearest_multiple(t_ms, 1000);
            let t_sec = t_ms / 1000;
            let sec = t_sec % 60;
            let min = (t_sec / 60) % 60;
            if min > 0 {
                format!("{min} min {sec} s")
            } else {
                format!("{sec} sec")
            }
        } else {
            format!("{t_ms} ms")
        }
    }

    /// Format in compact form (`"%1h%2"`, `"MM:SS"`, or `"%1ms"`).
    fn format_short(&self, format_flags: i32) -> String {
        if !self.valid() {
            return "--:--".to_string();
        }

        let mut t_ms = self.as_milliseconds();
        if t_ms >= 60 * 60 * 1000 {
            t_ms = round_nearest_multiple(t_ms, 60 * 1000);
            let t_sec = t_ms / 1000;
            let min = (t_sec / 60) % 60;
            let hour = t_sec / 3600;
            format!("{hour}h{min:02}")
        } else if !self.is_sub_second() || (format_flags & SUB_SECOND_FORMATTED_AS_MS) == 0 {
            t_ms = round_nearest_multiple(t_ms, 1000);
            let t_sec = t_ms / 1000;
            let sec = t_sec % 60;
            let min = (t_sec / 60) % 60;
            format!("{min:02}:{sec:02}")
        } else {
            format!("{t_ms}ms")
        }
    }

    fn to_seconds(&self) -> i32 {
        if self.valid() {
            self.as_seconds() as i32
        } else {
            0
        }
    }

    fn to_minutes(&self) -> i32 {
        (self.as_seconds() / 60) as i32
    }

    fn to_hours(&self) -> i32 {
        (self.as_seconds() / 3600) as i32
    }

    fn to_milliseconds(&self) -> i32 {
        if self.valid() {
            self.as_milliseconds() as i32
        } else {
            0
        }
    }
}

/// Relative time span (`VLCDuration` in `vlctick.cpp`).
#[derive(Debug, Copy, Clone)]
pub struct VlcDuration {
    m_ticks: VlcTick,
    m_valid: bool,
}

impl Default for VlcDuration {
    fn default() -> Self {
        Self {
            m_ticks: 0,
            m_valid: false,
        }
    }
}

impl VlcDuration {
    pub fn new(ticks: VlcTick) -> Self {
        Self {
            m_ticks: ticks,
            m_valid: true,
        }
    }

    pub fn invalid() -> Self {
        Self::default()
    }

    pub fn from_ms(ms: i64) -> Self {
        Self::new(vlc_tick_from_ms(ms))
    }

    /// Reduce a slice of durations with `VlcDuration::default()` as the identity.
    pub fn sum(durations: &[VlcDuration]) -> Self {
        durations
            .iter()
            .copied()
            .fold(Self::default(), |acc, d| acc + d)
    }

    pub fn to_secf(&self) -> f64 {
        secf_from_vlc_tick(self.m_ticks)
    }

    pub fn scale(&self, scalar: f32) -> Self {
        if self.m_valid {
            Self::new((self.m_ticks as f32 * scalar) as VlcTick)
        } else {
            Self::default()
        }
    }

    pub fn valid(&self) -> bool {
        <Self as VlcTickBase>::valid(self)
    }

    pub fn to_vlc_tick(&self) -> VlcTick {
        <Self as VlcTickBase>::to_vlc_tick(self)
    }

    pub fn as_milliseconds(&self) -> i64 {
        <Self as VlcTickBase>::as_milliseconds(self)
    }

    pub fn as_seconds(&self) -> i64 {
        <Self as VlcTickBase>::as_seconds(self)
    }

    pub fn is_sub_second(&self) -> bool {
        <Self as VlcTickBase>::is_sub_second(self)
    }

    pub fn is_sub_hour(&self) -> bool {
        <Self as VlcTickBase>::is_sub_hour(self)
    }

    pub fn format_hms(&self, format_flags: i32) -> String {
        <Self as VlcTickBase>::format_hms(self, format_flags)
    }

    pub fn format_long(&self, format_flags: i32) -> String {
        <Self as VlcTickBase>::format_long(self, format_flags)
    }

    pub fn format_short(&self, format_flags: i32) -> String {
        <Self as VlcTickBase>::format_short(self, format_flags)
    }

    pub fn to_seconds(&self) -> i32 {
        <Self as VlcTickBase>::to_seconds(self)
    }

    pub fn to_minutes(&self) -> i32 {
        <Self as VlcTickBase>::to_minutes(self)
    }

    pub fn to_hours(&self) -> i32 {
        <Self as VlcTickBase>::to_hours(self)
    }

    pub fn to_milliseconds(&self) -> i32 {
        <Self as VlcTickBase>::to_milliseconds(self)
    }
}

impl VlcTickBase for VlcDuration {
    fn valid(&self) -> bool {
        self.m_valid
    }

    fn to_vlc_tick(&self) -> VlcTick {
        self.m_ticks
    }

    fn as_milliseconds(&self) -> i64 {
        ms_from_vlc_tick(self.m_ticks)
    }

    fn as_seconds(&self) -> i64 {
        sec_from_vlc_tick(self.m_ticks)
    }
}

impl PartialEq for VlcDuration {
    fn eq(&self, other: &Self) -> bool {
        self.m_valid == other.m_valid && self.m_ticks == other.m_ticks
    }
}

impl Eq for VlcDuration {}

impl PartialOrd for VlcDuration {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        match self.m_ticks.cmp(&other.m_ticks) {
            std::cmp::Ordering::Equal if self.m_valid != other.m_valid => None,
            ord => Some(ord),
        }
    }
}

impl Mul<f64> for VlcDuration {
    type Output = Self;

    fn mul(self, f: f64) -> Self::Output {
        if self.m_valid {
            Self::new((self.m_ticks as f64 * f) as VlcTick)
        } else {
            Self::default()
        }
    }
}

impl Add for VlcDuration {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        if self.m_valid || rhs.m_valid {
            Self::new(self.m_ticks + rhs.m_ticks)
        } else {
            Self::default()
        }
    }
}

impl AddAssign for VlcDuration {
    fn add_assign(&mut self, rhs: Self) {
        self.m_valid |= rhs.m_valid;
        self.m_ticks += rhs.m_ticks;
    }
}

impl Sub for VlcDuration {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self::Output {
        // Upstream `vlctick.cpp:217` had a `+` typo in `operator-` while `operator-=`
        // on line 224 uses `-=`; preserve consistent subtraction semantics.
        if self.m_valid || rhs.m_valid {
            Self::new(self.m_ticks - rhs.m_ticks)
        } else {
            Self::default()
        }
    }
}

impl SubAssign for VlcDuration {
    fn sub_assign(&mut self, rhs: Self) {
        self.m_valid |= rhs.m_valid;
        self.m_ticks -= rhs.m_ticks;
    }
}

impl From<VlcTick> for VlcDuration {
    fn from(ticks: VlcTick) -> Self {
        Self::new(ticks)
    }
}

impl fmt::Display for VlcDuration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_hms(SUB_SECOND_FORMATTED_AS_MS))
    }
}

/// Absolute timestamp relative to `VLC_TICK_0` (`VLCTime` in `vlctick.cpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct VlcTime {
    m_ticks: VlcTick,
}

impl Default for VlcTime {
    fn default() -> Self {
        Self {
            m_ticks: VLC_TICK_INVALID,
        }
    }
}

impl VlcTime {
    pub fn new(ticks: VlcTick) -> Self {
        Self { m_ticks: ticks }
    }

    pub fn invalid() -> Self {
        Self::default()
    }

    pub fn from_duration(d: VlcDuration) -> Self {
        Self::new(VLC_TICK_0 + d.to_vlc_tick())
    }

    pub fn scale(&self, scalar: f32) -> Self {
        if !self.valid() {
            return Self::new(VLC_TICK_INVALID);
        }
        let scaled = ((self.m_ticks - VLC_TICK_0) as f32 * scalar) as VlcTick;
        Self::new(VLC_TICK_0 + scaled)
    }

    pub fn valid(&self) -> bool {
        <Self as VlcTickBase>::valid(self)
    }

    pub fn to_vlc_tick(&self) -> VlcTick {
        <Self as VlcTickBase>::to_vlc_tick(self)
    }

    pub fn as_milliseconds(&self) -> i64 {
        <Self as VlcTickBase>::as_milliseconds(self)
    }

    pub fn as_seconds(&self) -> i64 {
        <Self as VlcTickBase>::as_seconds(self)
    }

    pub fn is_sub_second(&self) -> bool {
        <Self as VlcTickBase>::is_sub_second(self)
    }

    pub fn is_sub_hour(&self) -> bool {
        <Self as VlcTickBase>::is_sub_hour(self)
    }

    pub fn format_hms(&self, format_flags: i32) -> String {
        <Self as VlcTickBase>::format_hms(self, format_flags)
    }

    pub fn format_long(&self, format_flags: i32) -> String {
        <Self as VlcTickBase>::format_long(self, format_flags)
    }

    pub fn format_short(&self, format_flags: i32) -> String {
        <Self as VlcTickBase>::format_short(self, format_flags)
    }

    pub fn to_seconds(&self) -> i32 {
        <Self as VlcTickBase>::to_seconds(self)
    }

    pub fn to_minutes(&self) -> i32 {
        <Self as VlcTickBase>::to_minutes(self)
    }

    pub fn to_hours(&self) -> i32 {
        <Self as VlcTickBase>::to_hours(self)
    }

    pub fn to_milliseconds(&self) -> i32 {
        <Self as VlcTickBase>::to_milliseconds(self)
    }
}

impl VlcTickBase for VlcTime {
    fn valid(&self) -> bool {
        self.m_ticks != VLC_TICK_INVALID
    }

    fn to_vlc_tick(&self) -> VlcTick {
        self.m_ticks
    }

    fn as_milliseconds(&self) -> i64 {
        ms_from_vlc_tick(self.m_ticks - VLC_TICK_0)
    }

    fn as_seconds(&self) -> i64 {
        sec_from_vlc_tick(self.m_ticks - VLC_TICK_0)
    }
}

impl Sub for VlcTime {
    type Output = VlcDuration;

    fn sub(self, rhs: Self) -> Self::Output {
        VlcDuration::new(self.m_ticks - rhs.m_ticks)
    }
}

impl From<VlcTick> for VlcTime {
    fn from(ticks: VlcTick) -> Self {
        Self::new(ticks)
    }
}

impl From<VlcDuration> for VlcTime {
    fn from(d: VlcDuration) -> Self {
        Self::from_duration(d)
    }
}

impl fmt::Display for VlcTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_hms(SUB_SECOND_FORMATTED_AS_MS))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_and_basic_conversions() {
        let inv_dur = VlcDuration::default();
        assert!(!inv_dur.valid());
        assert_eq!(inv_dur.format_hms(SUB_SECOND_FORMATTED_AS_MS), "--:--");
        assert_eq!(inv_dur.format_long(SUB_SECOND_FORMATTED_AS_MS), "--:--");
        assert_eq!(inv_dur.format_short(SUB_SECOND_FORMATTED_AS_MS), "--:--");
        assert_eq!(inv_dur.to_seconds(), 0);
        assert_eq!(inv_dur.to_milliseconds(), 0);

        let inv_time = VlcTime::default();
        assert!(!inv_time.valid());
        assert_eq!(inv_time.to_vlc_tick(), VLC_TICK_INVALID);
        assert_eq!(inv_time.scale(2.0).to_vlc_tick(), VLC_TICK_INVALID);

        let d = VlcDuration::from_ms(3_725_400);
        assert!(d.valid());
        assert!(!d.is_sub_second());
        assert!(!d.is_sub_hour());
        assert_eq!(d.to_hours(), 1);
        assert_eq!(d.to_minutes(), 62);
        assert_eq!(d.to_seconds(), 3725);
        assert_eq!(d.to_milliseconds(), 3_725_400);
        assert!((d.to_secf() - 3725.4).abs() < 1e-6);
    }

    #[test]
    fn formatting_hms_long_short() {
        let sub = VlcDuration::from_ms(450);
        assert!(sub.is_sub_second());
        assert!(sub.is_sub_hour());
        assert_eq!(sub.format_hms(SUB_SECOND_FORMATTED_AS_MS), "450 ms");
        assert_eq!(sub.format_hms(0), "00:00");
        assert_eq!(sub.format_long(SUB_SECOND_FORMATTED_AS_MS), "450 ms");
        assert_eq!(sub.format_long(0), "0 sec");
        assert_eq!(sub.format_short(SUB_SECOND_FORMATTED_AS_MS), "450ms");
        assert_eq!(sub.format_short(0), "00:00");

        let min_sec = VlcDuration::from_ms(125_600);
        assert_eq!(min_sec.format_hms(0), "02:05");
        assert_eq!(min_sec.format_long(0), "2 min 6 s");
        assert_eq!(min_sec.format_short(0), "02:06");

        let hour_min = VlcDuration::from_ms(3_720_000);
        assert_eq!(hour_min.format_hms(0), "01:02:00");
        assert_eq!(hour_min.format_long(0), "1 h 2 min");
        assert_eq!(hour_min.format_short(0), "1h02");
    }

    #[test]
    fn duration_arithmetic_and_time_ops() {
        let d1 = VlcDuration::from_ms(1500);
        let d2 = VlcDuration::from_ms(500);
        let inv = VlcDuration::invalid();

        assert_eq!(d1 + d2, VlcDuration::from_ms(2000));
        assert_eq!(d1 - d2, VlcDuration::from_ms(1000));
        assert_eq!(inv + inv, inv);
        assert_eq!(inv + d2, d2);
        assert!(d1 > d2);
        assert_eq!(d1 * 2.0, VlcDuration::from_ms(3000));
        assert_eq!(d1.scale(0.5), VlcDuration::from_ms(750));
        assert_eq!(VlcDuration::sum(&[d1, d2]), VlcDuration::from_ms(2000));
        assert_eq!(VlcDuration::sum(&[]), inv);

        let mut acc = d1;
        acc += d2;
        acc -= VlcDuration::from_ms(250);
        assert_eq!(acc, VlcDuration::from_ms(1750));

        let t1 = VlcTime::from_duration(VlcDuration::from_ms(1000));
        let t2 = VlcTime::from_duration(VlcDuration::from_ms(2500));
        assert!(t1 <= t2);
        assert_eq!(t2 - t1, VlcDuration::from_ms(1500));
        assert_eq!(t2.scale(2.0).as_milliseconds(), 5000);
        assert_eq!(t2.format_hms(0), "00:02");
    }

    #[test]
    fn round_nearest_multiple_behavior() {
        assert_eq!(round_nearest_multiple(1499, 1000), 1000);
        assert_eq!(round_nearest_multiple(1500, 1000), 2000);
        assert_eq!(round_nearest_multiple(89_999, 60_000), 60_000);
        assert_eq!(round_nearest_multiple(90_000, 60_000), 120_000);
        assert_eq!(round_nearest_multiple(42, 0), 42);
    }
}
