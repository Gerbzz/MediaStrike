//! Pure-Rust port of `videolan/vlc`:
//! `modules/gui/macosx/tests/VLCLibraryHistorySectionTest.m`
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Upstream authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU General Public License for more details.
//!
//! You should have received a copy of the GNU General Public License
//! along with this program; if not, write to the Free Software
//! Foundation, Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use crate::prelude::*;

/// English weekday names matching `NSDateFormatter.weekdaySymbols` (1 = Sunday .. 7 = Saturday).
pub const GREGORIAN_WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

/// English month names matching `NSDateFormatterFullStyle` month formatting.
pub const GREGORIAN_MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Seconds per standard 24-hour day.
pub const SECS_PER_DAY: i64 = 86_400;

/// Default `NSCalendar.firstWeekday` (1 = Sunday).
pub const DEFAULT_FIRST_WEEKDAY: u8 = 1;

/// Default `NSCalendar.minimumDaysInFirstWeek`.
pub const DEFAULT_MIN_DAYS_IN_FIRST_WEEK: u8 = 1;

/// Interface mirroring `VLCMediaLibraryMediaItem` selectors used by history sectioning.
pub trait HistoryMediaItem: Clone {
    fn last_played_date(&self) -> i64;
    fn library_id(&self) -> i64;

    fn last_played_tick(&self) -> VlcTick {
        let date = self.last_played_date();
        if date <= 0 {
            VLC_TICK_INVALID
        } else {
            vlc_tick_from_sec(date)
        }
    }
}

/// Test media item mirroring `VLCLibraryHistoryTestMediaItem`.
#[derive(Debug, Clone, Copy, Default, Eq, PartialEq)]
pub struct VlcLibraryHistoryTestMediaItem {
    pub played_date: i64,
    pub identifier: i64,
}

impl VlcLibraryHistoryTestMediaItem {
    pub const fn new(identifier: i64, played_date: i64) -> Self {
        Self {
            played_date,
            identifier,
        }
    }
}

impl HistoryMediaItem for VlcLibraryHistoryTestMediaItem {
    fn last_played_date(&self) -> i64 {
        self.played_date
    }

    fn library_id(&self) -> i64 {
        self.identifier
    }
}

/// Time zone definitions exercised by `VLCLibraryHistorySectionTest`.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum VlcTimeZone {
    Utc,
    Fixed {
        name: &'static str,
        offset_secs: i32,
    },
    AmericaLosAngeles,
}

impl VlcTimeZone {
    /// Resolves a time zone by IANA identifier or fixed name.
    pub fn from_name(name: &str) -> VlcResult<Self> {
        match name {
            "UTC" | "GMT" | "Etc/UTC" | "Etc/GMT" => Ok(Self::Utc),
            "Asia/Hong_Kong" => Ok(Self::Fixed {
                name: "Asia/Hong_Kong",
                offset_secs: 8 * 3_600,
            }),
            "America/Los_Angeles" => Ok(Self::AmericaLosAngeles),
            _ => Err(VlcError::NotFound(format!("unknown time zone: {name}"))),
        }
    }

    pub const fn name(&self) -> &'static str {
        match self {
            Self::Utc => "UTC",
            Self::Fixed { name, .. } => name,
            Self::AmericaLosAngeles => "America/Los_Angeles",
        }
    }

    /// Returns the UTC offset in seconds at the given Unix timestamp (`utc_secs`).
    pub const fn offset_secs_at_utc(&self, utc_secs: i64) -> i32 {
        match self {
            Self::Utc => 0,
            Self::Fixed { offset_secs, .. } => *offset_secs,
            Self::AmericaLosAngeles => {
                let day = utc_secs.div_euclid(SECS_PER_DAY);
                let (year, _, _) = civil_from_days(day);
                let (dst_start_utc, dst_end_utc) = us_pacific_dst_bounds_utc(year);
                if utc_secs >= dst_start_utc && utc_secs < dst_end_utc {
                    -7 * 3_600
                } else {
                    -8 * 3_600
                }
            }
        }
    }

    /// Converts a local `(year, month, day, hour, minute, second)` to Unix UTC seconds.
    ///
    /// For ambiguous repeated hours during DST fall-back, returns the earlier (DST) occurrence,
    /// matching standard local-midnight and calendar resolution semantics.
    pub const fn utc_from_local(
        &self,
        year: i32,
        month: u8,
        day: u8,
        hour: u8,
        minute: u8,
        second: u8,
    ) -> i64 {
        let day_num = days_from_civil(year, month, day);
        let local_secs = day_num * SECS_PER_DAY
            + (hour as i64) * 3_600
            + (minute as i64) * 60
            + (second as i64);

        match self {
            Self::Utc => local_secs,
            Self::Fixed { offset_secs, .. } => local_secs - (*offset_secs as i64),
            Self::AmericaLosAngeles => {
                let (dst_start_utc, dst_end_utc) = us_pacific_dst_bounds_utc(year);
                let candidate_dst = local_secs + 7 * 3_600;
                if candidate_dst >= dst_start_utc && candidate_dst < dst_end_utc {
                    candidate_dst
                } else {
                    local_secs + 8 * 3_600
                }
            }
        }
    }
}

/// Gregorian calendar configuration mirroring `NSCalendar`.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct VlcCalendar {
    pub time_zone: VlcTimeZone,
    /// 1 = Sunday, 2 = Monday, ..., 7 = Saturday.
    pub first_weekday: u8,
    /// Minimum number of days required in the first week of a calendar year (1..=7).
    pub minimum_days_in_first_week: u8,
}

impl VlcCalendar {
    pub const fn gregorian(time_zone: VlcTimeZone) -> Self {
        Self {
            time_zone,
            first_weekday: DEFAULT_FIRST_WEEKDAY,
            minimum_days_in_first_week: DEFAULT_MIN_DAYS_IN_FIRST_WEEK,
        }
    }

    pub const fn local_date_time(&self, utc_secs: i64) -> (i32, u8, u8, u8, u8, u8) {
        let offset = self.time_zone.offset_secs_at_utc(utc_secs) as i64;
        let local_secs = utc_secs + offset;
        let local_day = local_secs.div_euclid(SECS_PER_DAY);
        let rem = local_secs.rem_euclid(SECS_PER_DAY);
        let (year, month, day) = civil_from_days(local_day);
        let hour = (rem / 3_600) as u8;
        let minute = ((rem % 3_600) / 60) as u8;
        let second = (rem % 60) as u8;
        (year, month, day, hour, minute, second)
    }

    pub const fn local_civil_date(&self, utc_secs: i64) -> (i32, u8, u8) {
        let (year, month, day, _, _, _) = self.local_date_time(utc_secs);
        (year, month, day)
    }

    /// Mirrors `-[NSCalendar startOfDayForDate:]`.
    pub const fn start_of_day(&self, utc_secs: i64) -> i64 {
        let (year, month, day) = self.local_civil_date(utc_secs);
        self.time_zone.utc_from_local(year, month, day, 0, 0, 0)
    }

    /// Mirrors `-[NSCalendar isDate:inSameDayAsDate:]`.
    pub const fn is_same_day(&self, lhs_utc: i64, rhs_utc: i64) -> bool {
        let (y1, m1, d1) = self.local_civil_date(lhs_utc);
        let (y2, m2, d2) = self.local_civil_date(rhs_utc);
        y1 == y2 && m1 == m2 && d1 == d2
    }

    /// Mirrors `-[NSCalendar dateByAddingUnit:NSCalendarUnitDay value:deltaDays toDate:date options:0]`.
    pub const fn date_by_adding_days(&self, utc_secs: i64, delta_days: i64) -> i64 {
        let (year, month, day, hour, minute, second) = self.local_date_time(utc_secs);
        let shifted_day_num = days_from_civil(year, month, day) + delta_days;
        let (ny, nm, nd) = civil_from_days(shifted_day_num);
        self.time_zone
            .utc_from_local(ny, nm, nd, hour, minute, second)
    }

    /// Returns weekday in `1..=7` (`1 = Sunday .. 7 = Saturday`).
    pub const fn weekday(&self, utc_secs: i64) -> u8 {
        let (year, month, day) = self.local_civil_date(utc_secs);
        weekday_from_days(days_from_civil(year, month, day))
    }

    /// Returns `(year_for_week_of_year, week_of_year)` respecting `first_weekday` and
    /// `minimum_days_in_first_week`.
    pub const fn week_of_year(&self, utc_secs: i64) -> (i32, u8) {
        let (year, month, day) = self.local_civil_date(utc_secs);
        let day_num = days_from_civil(year, month, day);
        let first_wd = clamp_u8(self.first_weekday, 1, 7);
        let min_days = clamp_u8(self.minimum_days_in_first_week, 1, 7);

        let wd = weekday_from_days(day_num);
        let offset = (wd as i64 - first_wd as i64 + 7) % 7;
        let week_start = day_num - offset;
        let week_end = week_start + 6;

        let (start_year, _, _) = civil_from_days(week_start);
        let (end_year, _, _) = civil_from_days(week_end);

        let owner_year = if start_year == end_year {
            start_year
        } else {
            let jan1_end = days_from_civil(end_year, 1, 1);
            let days_in_end_year = week_end - jan1_end + 1;
            if days_in_end_year >= min_days as i64 {
                end_year
            } else {
                start_year
            }
        };

        let week1_start = first_week_start_of_year(owner_year, first_wd, min_days);
        let week_num = ((week_start - week1_start) / 7) + 1;
        (owner_year, week_num as u8)
    }

    /// Mirrors `-[NSCalendar isDate:equalToDate:toUnitGranularity:NSCalendarUnitWeekOfYear]`.
    pub const fn is_same_week_of_year(&self, lhs_utc: i64, rhs_utc: i64) -> bool {
        let (y1, w1) = self.week_of_year(lhs_utc);
        let (y2, w2) = self.week_of_year(rhs_utc);
        y1 == y2 && w1 == w2
    }
}

/// Date formatter mirroring `NSDateFormatter` with `NSDateFormatterFullStyle` date format.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct VlcDateFormatter {
    pub calendar: VlcCalendar,
}

impl VlcDateFormatter {
    pub const fn new(calendar: VlcCalendar) -> Self {
        Self { calendar }
    }

    pub const fn weekday_symbols(&self) -> &'static [&'static str; 7] {
        &GREGORIAN_WEEKDAYS
    }

    pub fn string_from_date(&self, utc_secs: i64) -> String {
        let (year, month, day) = self.calendar.local_civil_date(utc_secs);
        let wd = self.calendar.weekday(utc_secs);
        let weekday_name = GREGORIAN_WEEKDAYS[(wd - 1) as usize];
        let month_name = GREGORIAN_MONTHS[(month - 1) as usize];
        format!("{weekday_name}, {month_name} {day}, {year}")
    }
}

/// History section grouping media items by local calendar day (`VLCLibraryHistorySection`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryHistorySection<T> {
    pub date: i64,
    pub media_items: Vec<T>,
}

impl<T: HistoryMediaItem> VlcLibraryHistorySection<T> {
    pub fn new(date: i64, media_items: Vec<T>) -> Self {
        Self { date, media_items }
    }

    /// Groups played media items by local calendar day, ordered newest-first while preserving
    /// input order for timestamp ties (`NSSortStable`).
    pub fn sections_for_media_items(media_items: &[T], calendar: &VlcCalendar) -> Vec<Self> {
        let mut sorted_items: Vec<T> = media_items.to_vec();
        sorted_items.sort_by(|left, right| right.last_played_date().cmp(&left.last_played_date()));

        let mut sections = Vec::new();
        let mut day_items: Vec<T> = Vec::new();
        let mut current_day: Option<i64> = None;

        for item in sorted_items {
            let played_ts = item.last_played_date();
            if played_ts <= 0 {
                continue;
            }
            let item_day = calendar.start_of_day(played_ts);
            if let Some(day) = current_day {
                if day != item_day {
                    sections.push(Self::new(day, core::mem::take(&mut day_items)));
                }
            }
            current_day = Some(item_day);
            day_items.push(item);
        }

        if let Some(day) = current_day {
            if !day_items.is_empty() {
                sections.push(Self::new(day, day_items));
            }
        }

        sections
    }

    /// Computes the localized section header title relative to `now` in `calendar`.
    pub fn title_with_calendar(&self, calendar: &VlcCalendar, now: i64) -> String {
        if calendar.is_same_day(self.date, now) {
            return "Today".to_string();
        }
        let yesterday = calendar.date_by_adding_days(now, -1);
        if calendar.is_same_day(self.date, yesterday) {
            return "Yesterday".to_string();
        }

        let formatter = VlcDateFormatter::new(*calendar);
        if calendar.is_same_week_of_year(self.date, now) {
            let wd = calendar.weekday(self.date);
            formatter.weekday_symbols()[(wd - 1) as usize].to_string()
        } else {
            formatter.string_from_date(self.date)
        }
    }
}

/// Parses an ISO-8601 timestamp (`YYYY-MM-DDTHH:MM:SS(Z|+HH:MM|-HH:MM)`) into Unix seconds.
pub fn parse_iso8601(iso_date: &str) -> VlcResult<i64> {
    let bytes = iso_date.as_bytes();
    if bytes.len() < 20 {
        return Err(VlcError::InvalidArg(format!(
            "ISO-8601 timestamp too short: {iso_date}"
        )));
    }
    if bytes[4] != b'-' || bytes[7] != b'-' || bytes[10] != b'T' || bytes[13] != b':' || bytes[16] != b':' {
        return Err(VlcError::InvalidArg(format!(
            "invalid ISO-8601 separators: {iso_date}"
        )));
    }

    let year = parse_u32(&bytes[0..4], iso_date)? as i32;
    let month = parse_u32(&bytes[5..7], iso_date)? as u8;
    let day = parse_u32(&bytes[8..10], iso_date)? as u8;
    let hour = parse_u32(&bytes[11..13], iso_date)? as u8;
    let minute = parse_u32(&bytes[14..16], iso_date)? as u8;
    let second = parse_u32(&bytes[17..19], iso_date)? as u8;

    if !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
        return Err(VlcError::InvalidArg(format!(
            "invalid ISO-8601 calendar date: {iso_date}"
        )));
    }
    if hour > 23 || minute > 59 || second > 59 {
        return Err(VlcError::InvalidArg(format!(
            "invalid ISO-8601 time of day: {iso_date}"
        )));
    }

    let tz_offset_secs: i64 = match &bytes[19..] {
        [b'Z'] => 0,
        [sign @ (b'+' | b'-'), h1, h2, b':', m1, m2] => {
            let off_h = parse_u32(&[*h1, *h2], iso_date)? as i64;
            let off_m = parse_u32(&[*m1, *m2], iso_date)? as i64;
            if off_h > 23 || off_m > 59 {
                return Err(VlcError::InvalidArg(format!(
                    "invalid ISO-8601 timezone offset: {iso_date}"
                )));
            }
            let abs_off = off_h * 3_600 + off_m * 60;
            if *sign == b'-' { -abs_off } else { abs_off }
        }
        _ => {
            return Err(VlcError::InvalidArg(format!(
                "invalid ISO-8601 timezone suffix: {iso_date}"
            )));
        }
    };

    let day_num = days_from_civil(year, month, day);
    let local_secs = day_num * SECS_PER_DAY
        + (hour as i64) * 3_600
        + (minute as i64) * 60
        + (second as i64);
    Ok(local_secs - tz_offset_secs)
}

/// Test fixture helper mirroring `VLCLibraryHistorySectionTest`.
pub struct VlcLibraryHistorySectionTest;

impl VlcLibraryHistorySectionTest {
    pub fn calendar_with_time_zone(name: &str) -> VlcResult<VlcCalendar> {
        Ok(VlcCalendar::gregorian(VlcTimeZone::from_name(name)?))
    }

    pub fn date(iso_date: &str) -> VlcResult<i64> {
        parse_iso8601(iso_date)
    }

    pub fn item_with_id(
        identifier: i64,
        iso_date: &str,
    ) -> VlcResult<VlcLibraryHistoryTestMediaItem> {
        Ok(VlcLibraryHistoryTestMediaItem::new(
            identifier,
            Self::date(iso_date)?,
        ))
    }

    pub fn ids_in_section<T: HistoryMediaItem>(section: &VlcLibraryHistorySection<T>) -> Vec<i64> {
        section
            .media_items
            .iter()
            .map(HistoryMediaItem::library_id)
            .collect()
    }
}

const fn clamp_u8(val: u8, min: u8, max: u8) -> u8 {
    if val < min {
        min
    } else if val > max {
        max
    } else {
        val
    }
}

const fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

const fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Howard Hinnant's proleptic Gregorian civil-to-days conversion (`1970-01-01 == 0`).
pub const fn days_from_civil(y: i32, m: u8, d: u8) -> i64 {
    let y = y as i64 - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = m as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Howard Hinnant's days-to-civil conversion (`0 == 1970-01-01`).
pub const fn civil_from_days(z: i64) -> (i32, u8, u8) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year as i32, m as u8, d as u8)
}

/// Returns `1 = Sunday .. 7 = Saturday` from Unix day count.
pub const fn weekday_from_days(z: i64) -> u8 {
    ((z + 4).rem_euclid(7) + 1) as u8
}

const fn first_week_start_of_year(year: i32, first_weekday: u8, min_days_in_first_week: u8) -> i64 {
    let jan1 = days_from_civil(year, 1, 1);
    let wd = weekday_from_days(jan1);
    let offset = (wd as i64 - first_weekday as i64 + 7) % 7;
    let w_jan1 = jan1 - offset;
    let days_in_year = 7 - offset;
    if days_in_year >= min_days_in_first_week as i64 {
        w_jan1
    } else {
        w_jan1 + 7
    }
}

/// Returns `(dst_start_utc, dst_end_utc)` for `America/Los_Angeles` in `year`.
///
/// Follows US DST rules (2nd Sunday of March 02:00 PST -> 10:00Z;
/// 1st Sunday of November 02:00 PDT -> 09:00Z).
const fn us_pacific_dst_bounds_utc(year: i32) -> (i64, i64) {
    let mar1 = days_from_civil(year, 3, 1);
    let wd_mar1 = weekday_from_days(mar1);
    let first_sun_mar = mar1 + ((1 - wd_mar1 as i64 + 7) % 7);
    let second_sun_mar = first_sun_mar + 7;
    let dst_start_utc = second_sun_mar * SECS_PER_DAY + 10 * 3_600;

    let nov1 = days_from_civil(year, 11, 1);
    let wd_nov1 = weekday_from_days(nov1);
    let first_sun_nov = nov1 + ((1 - wd_nov1 as i64 + 7) % 7);
    let dst_end_utc = first_sun_nov * SECS_PER_DAY + 9 * 3_600;

    (dst_start_utc, dst_end_utc)
}

fn parse_u32(digits: &[u8], full: &str) -> VlcResult<u32> {
    let mut acc: u32 = 0;
    for &b in digits {
        if !b.is_ascii_digit() {
            return Err(VlcError::InvalidArg(format!(
                "expected ASCII digit in ISO-8601 timestamp: {full}"
            )));
        }
        acc = acc * 10 + (b - b'0') as u32;
    }
    Ok(acc)
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestFixture = VlcLibraryHistorySectionTest;

    #[test]
    fn test_empty_and_unplayed_items_have_no_sections() {
        let calendar = TestFixture::calendar_with_time_zone("Asia/Hong_Kong").unwrap();
        let empty: [VlcLibraryHistoryTestMediaItem; 0] = [];
        assert_eq!(
            VlcLibraryHistorySection::sections_for_media_items(&empty, &calendar).len(),
            0
        );

        let unplayed = VlcLibraryHistoryTestMediaItem::default();
        assert_eq!(unplayed.last_played_tick(), VLC_TICK_INVALID);
        assert_eq!(
            VlcLibraryHistorySection::sections_for_media_items(&[unplayed], &calendar).len(),
            0
        );
    }

    #[test]
    fn test_groups_at_local_midnight_and_orders_newest_first() {
        let mut calendar = TestFixture::calendar_with_time_zone("Asia/Hong_Kong").unwrap();
        calendar.first_weekday = 2;
        let items = vec![
            TestFixture::item_with_id(1, "2026-11-02T23:59:59+08:00").unwrap(),
            TestFixture::item_with_id(2, "2026-11-03T00:01:00+08:00").unwrap(),
            TestFixture::item_with_id(3, "2026-11-03T12:00:00+08:00").unwrap(),
            TestFixture::item_with_id(4, "2026-11-01T12:00:00+08:00").unwrap(),
        ];

        let sections = VlcLibraryHistorySection::sections_for_media_items(&items, &calendar);
        assert_eq!(sections.len(), 3);
        assert_eq!(TestFixture::ids_in_section(&sections[0]), vec![3, 2]);
        assert_eq!(TestFixture::ids_in_section(&sections[1]), vec![1]);
        assert_eq!(TestFixture::ids_in_section(&sections[2]), vec![4]);
        assert_eq!(
            sections[0].date,
            TestFixture::date("2026-11-03T00:00:00+08:00").unwrap()
        );

        let now = TestFixture::date("2026-11-03T18:00:00+08:00").unwrap();
        assert_eq!(sections[0].title_with_calendar(&calendar, now), "Today");
        assert_eq!(sections[1].title_with_calendar(&calendar, now), "Yesterday");
        let formatter = VlcDateFormatter::new(calendar);
        assert_eq!(
            sections[2].title_with_calendar(&calendar, now),
            formatter.string_from_date(sections[2].date)
        );
    }

    #[test]
    fn test_timestamp_ties_preserve_query_order() {
        let calendar = TestFixture::calendar_with_time_zone("UTC").unwrap();
        let items = vec![
            TestFixture::item_with_id(3, "2026-11-03T00:00:00Z").unwrap(),
            TestFixture::item_with_id(1, "2026-11-03T00:00:00Z").unwrap(),
            TestFixture::item_with_id(2, "2026-11-03T00:00:00Z").unwrap(),
        ];
        let sections = VlcLibraryHistorySection::sections_for_media_items(&items, &calendar);
        assert_eq!(TestFixture::ids_in_section(&sections[0]), vec![3, 1, 2]);
    }

    #[test]
    fn test_weekday_titles_respect_calendar_week_start() {
        let mut calendar = TestFixture::calendar_with_time_zone("Asia/Hong_Kong").unwrap();
        let items = vec![
            TestFixture::item_with_id(1, "2026-11-02T12:00:00+08:00").unwrap(),
            TestFixture::item_with_id(2, "2026-11-01T12:00:00+08:00").unwrap(),
        ];
        let sections = VlcLibraryHistorySection::sections_for_media_items(&items, &calendar);
        let now = TestFixture::date("2026-11-04T12:00:00+08:00").unwrap();

        calendar.first_weekday = 1;
        let formatter_sun = VlcDateFormatter::new(calendar);
        assert_eq!(
            sections[0].title_with_calendar(&calendar, now),
            formatter_sun.weekday_symbols()[1]
        );
        assert_eq!(
            sections[1].title_with_calendar(&calendar, now),
            formatter_sun.weekday_symbols()[0]
        );

        calendar.first_weekday = 2;
        let formatter_mon = VlcDateFormatter::new(calendar);
        assert_eq!(
            sections[0].title_with_calendar(&calendar, now),
            formatter_mon.weekday_symbols()[1]
        );
        assert_eq!(
            sections[1].title_with_calendar(&calendar, now),
            formatter_mon.string_from_date(sections[1].date)
        );
    }

    #[test]
    fn test_weekday_titles_span_the_calendar_year_boundary() {
        let mut calendar = TestFixture::calendar_with_time_zone("Asia/Hong_Kong").unwrap();
        calendar.first_weekday = 2;
        calendar.minimum_days_in_first_week = 4;
        let items = vec![
            TestFixture::item_with_id(1, "2026-12-28T12:00:00+08:00").unwrap(),
            TestFixture::item_with_id(2, "2020-12-28T12:00:00+08:00").unwrap(),
        ];
        let sections = VlcLibraryHistorySection::sections_for_media_items(&items, &calendar);
        let now = TestFixture::date("2027-01-01T12:00:00+08:00").unwrap();
        let formatter = VlcDateFormatter::new(calendar);

        assert_eq!(
            sections[0].title_with_calendar(&calendar, now),
            formatter.weekday_symbols()[1]
        );
        assert_eq!(
            sections[1].title_with_calendar(&calendar, now),
            formatter.string_from_date(sections[1].date)
        );
    }

    #[test]
    fn test_time_zone_changes_regroup_existing_items() {
        let items = vec![
            TestFixture::item_with_id(1, "2026-11-02T23:30:00Z").unwrap(),
            TestFixture::item_with_id(2, "2026-11-03T00:30:00Z").unwrap(),
        ];
        let utc_cal = TestFixture::calendar_with_time_zone("UTC").unwrap();
        let hk_cal = TestFixture::calendar_with_time_zone("Asia/Hong_Kong").unwrap();
        let utc_sections = VlcLibraryHistorySection::sections_for_media_items(&items, &utc_cal);
        let hk_sections = VlcLibraryHistorySection::sections_for_media_items(&items, &hk_cal);

        assert_eq!(utc_sections.len(), 2);
        assert_eq!(hk_sections.len(), 1);
        assert_eq!(TestFixture::ids_in_section(&hk_sections[0]), vec![2, 1]);
    }

    #[test]
    fn test_repeated_hour_at_end_of_daylight_saving_belongs_to_one_day() {
        let calendar = TestFixture::calendar_with_time_zone("America/Los_Angeles").unwrap();
        let items = vec![
            TestFixture::item_with_id(1, "2026-11-01T01:30:00-07:00").unwrap(),
            TestFixture::item_with_id(2, "2026-11-01T01:30:00-08:00").unwrap(),
        ];
        let sections = VlcLibraryHistorySection::sections_for_media_items(&items, &calendar);

        assert_eq!(sections.len(), 1);
        assert_eq!(TestFixture::ids_in_section(&sections[0]), vec![2, 1]);
        assert_eq!(
            sections[0].date,
            TestFixture::date("2026-11-01T00:00:00-07:00").unwrap()
        );
    }

    #[test]
    fn test_yesterday_uses_calendar_days_across_daylight_saving_changes() {
        let calendar = TestFixture::calendar_with_time_zone("America/Los_Angeles").unwrap();
        let pairs = [
            ("2026-03-08T00:15:00-08:00", "2026-03-09T00:30:00-07:00"),
            ("2026-11-01T00:15:00-07:00", "2026-11-02T00:30:00-08:00"),
        ];

        for (played, now_iso) in pairs {
            let item = TestFixture::item_with_id(1, played).unwrap();
            let sections = VlcLibraryHistorySection::sections_for_media_items(&[item], &calendar);
            let now = TestFixture::date(now_iso).unwrap();
            assert_eq!(sections[0].title_with_calendar(&calendar, now), "Yesterday");
        }
    }

    #[test]
    fn test_relative_headers_advance_at_midnight_without_playback_changes() {
        let mut calendar = TestFixture::calendar_with_time_zone("Asia/Hong_Kong").unwrap();
        calendar.first_weekday = 2;
        let item = TestFixture::item_with_id(1, "2026-11-03T18:00:00+08:00").unwrap();
        let sections = VlcLibraryHistorySection::sections_for_media_items(&[item], &calendar);
        let section = &sections[0];

        assert_eq!(
            section.title_with_calendar(
                &calendar,
                TestFixture::date("2026-11-03T23:59:59+08:00").unwrap()
            ),
            "Today"
        );
        assert_eq!(
            section.title_with_calendar(
                &calendar,
                TestFixture::date("2026-11-04T00:00:00+08:00").unwrap()
            ),
            "Yesterday"
        );
        assert_eq!(
            section.title_with_calendar(
                &calendar,
                TestFixture::date("2026-11-05T00:00:00+08:00").unwrap()
            ),
            GREGORIAN_WEEKDAYS[2]
        );
        let formatter = VlcDateFormatter::new(calendar);
        assert_eq!(
            section.title_with_calendar(
                &calendar,
                TestFixture::date("2026-11-09T00:00:00+08:00").unwrap()
            ),
            formatter.string_from_date(section.date)
        );
    }
}
