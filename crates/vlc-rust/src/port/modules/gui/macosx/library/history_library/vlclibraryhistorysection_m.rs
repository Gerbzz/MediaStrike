//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/history-library/VLCLibraryHistorySection.m`
//! (with declarations from `VLCLibraryHistorySection.h`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Author: Claudio Cambra <developer@claudiocambra.com>
//! Licensed under the GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option)
//! any later version (GPL-2.0-or-later; see also project LGPL-2.1-or-later
//! compatibility terms).

#[allow(unused_imports)]
use crate::prelude::*;

/// Number of seconds in a standard calendar day (`NSCalendarUnitDay` in fixed-offset UTC).
pub const SECONDS_PER_DAY: i64 = 86_400;

const WEEKDAY_NAMES: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

const MONTH_NAMES: [&str; 12] = [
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

/// Pure-Rust representation of `VLCMediaLibraryMediaItem` fields consumed by
/// `VLCLibraryHistorySection`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub title: String,
    /// Unix epoch timestamp in seconds (`time_t lastPlayedDate`).
    /// Values `<= 0` indicate unplayed items and are excluded from history sections.
    pub last_played_date: i64,
    /// Media duration in milliseconds (`int64_t duration`).
    pub duration_ms: i64,
    /// Play count (`uint32_t playCount`).
    pub play_count: u32,
    /// Optional metadata map.
    pub meta: VlcMeta,
}

impl VlcMediaLibraryMediaItem {
    /// Creates a media library item with the given library ID, title, and `lastPlayedDate`.
    pub fn new(library_id: i64, title: impl Into<String>, last_played_date: i64) -> Self {
        Self {
            library_id,
            title: title.into(),
            last_played_date,
            duration_ms: 0,
            play_count: 0,
            meta: VlcMeta::new(),
        }
    }

    /// Converts `last_played_date` to a `VlcTick`, or `VLC_TICK_INVALID` when `<= 0`.
    pub const fn last_played_tick(&self) -> VlcTick {
        if self.last_played_date <= 0 {
            VLC_TICK_INVALID
        } else {
            vlc_tick_from_sec(self.last_played_date)
        }
    }
}

/// Pure-Rust proleptic Gregorian calendar model mirroring the `NSCalendar`
/// operations used by `VLCLibraryHistorySection`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct VlcHistoryCalendar {
    /// Fixed UTC offset in seconds (e.g., `0` for UTC, `-18000` for UTC-5).
    pub utc_offset_seconds: i64,
    /// First day of the week (`1` = Sunday .. `7` = Saturday, matching `NSCalendar.firstWeekday`).
    pub first_weekday: u8,
}

impl Default for VlcHistoryCalendar {
    fn default() -> Self {
        Self::utc()
    }
}

impl VlcHistoryCalendar {
    /// Returns a UTC Gregorian calendar with Sunday (`1`) as the first weekday.
    pub const fn utc() -> Self {
        Self {
            utc_offset_seconds: 0,
            first_weekday: 1,
        }
    }

    /// Returns a Gregorian calendar with the given fixed UTC offset in seconds.
    pub const fn with_utc_offset(utc_offset_seconds: i64) -> Self {
        Self {
            utc_offset_seconds,
            first_weekday: 1,
        }
    }

    /// Returns a copy of this calendar with `first_weekday` clamped to `1..=7`
    /// (`1` = Sunday, `2` = Monday, ..., `7` = Saturday).
    pub const fn with_first_weekday(mut self, first_weekday: u8) -> Self {
        self.first_weekday = if first_weekday >= 1 && first_weekday <= 7 {
            first_weekday
        } else {
            1
        };
        self
    }

    /// Converts a Unix timestamp (seconds) into local days since `1970-01-01`.
    const fn local_day_index(&self, unix_seconds: i64) -> i64 {
        unix_seconds
            .saturating_add(self.utc_offset_seconds)
            .div_euclid(SECONDS_PER_DAY)
    }

    /// Equivalent to `[calendar startOfDayForDate:date]`, returning the Unix
    /// timestamp (seconds) for midnight `00:00:00` of the local calendar day.
    pub const fn start_of_day(&self, unix_seconds: i64) -> i64 {
        self.local_day_index(unix_seconds)
            .saturating_mul(SECONDS_PER_DAY)
            .saturating_sub(self.utc_offset_seconds)
    }

    /// Equivalent to `[calendar isDate:lhs inSameDayAsDate:rhs]`.
    pub const fn is_same_day(&self, lhs_unix_seconds: i64, rhs_unix_seconds: i64) -> bool {
        self.local_day_index(lhs_unix_seconds) == self.local_day_index(rhs_unix_seconds)
    }

    /// Equivalent to `[calendar dateByAddingUnit:NSCalendarUnitDay value:days toDate:date options:0]`.
    pub const fn add_days(&self, unix_seconds: i64, days: i64) -> i64 {
        unix_seconds.saturating_add(days.saturating_mul(SECONDS_PER_DAY))
    }

    /// Equivalent to `[calendar isDate:lhs equalToDate:rhs toUnitGranularity:NSCalendarUnitWeekOfYear]`.
    pub const fn is_same_week_of_year(&self, lhs_unix_seconds: i64, rhs_unix_seconds: i64) -> bool {
        let lhs_day = self.local_day_index(lhs_unix_seconds);
        let rhs_day = self.local_day_index(rhs_unix_seconds);
        self.week_start_day(lhs_day) == self.week_start_day(rhs_day)
    }

    const fn week_start_day(&self, local_day: i64) -> i64 {
        let weekday_0 = (local_day + 4).rem_euclid(7); // 0=Sun .. 6=Sat (1970-01-01 is Thu=4)
        let first_0 = ((self.first_weekday.saturating_sub(1)) % 7) as i64;
        let offset = (weekday_0 - first_0).rem_euclid(7);
        local_day - offset
    }

    /// Converts local `(year, month, day)` (`month` in `1..=12`, `day` in `1..=31`)
    /// at `00:00:00` local time into a Unix timestamp in seconds.
    pub const fn unix_seconds_from_ymd(&self, year: i64, month: u8, day: u8) -> i64 {
        let days = days_from_civil(year, month, day);
        days.saturating_mul(SECONDS_PER_DAY)
            .saturating_sub(self.utc_offset_seconds)
    }

    /// Formats the weekday name (`"EEEE"` template, e.g. `"Thursday"`).
    pub const fn format_weekday(&self, unix_seconds: i64) -> &'static str {
        let idx = (self.local_day_index(unix_seconds) + 4).rem_euclid(7) as usize;
        WEEKDAY_NAMES[idx]
    }

    /// Formats the full date (`NSDateFormatterFullStyle` with `NSDateFormatterNoStyle` time,
    /// e.g. `"Thursday, January 1, 1970"`).
    pub fn format_full_date(&self, unix_seconds: i64) -> String {
        let day_index = self.local_day_index(unix_seconds);
        let weekday = WEEKDAY_NAMES[(day_index + 4).rem_euclid(7) as usize];
        let (year, month, day) = civil_from_days(day_index);
        let month_name = MONTH_NAMES[(month as usize).saturating_sub(1).min(11)];
        format!("{weekday}, {month_name} {day}, {year}")
    }
}

/// Converts days since `1970-01-01` into proleptic Gregorian `(year, month, day)`.
const fn civil_from_days(days_since_epoch: i64) -> (i64, u8, u8) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u8, d as u8)
}

/// Converts proleptic Gregorian `(year, month, day)` into days since `1970-01-01`.
const fn days_from_civil(year: i64, month: u8, day: u8) -> i64 {
    let m_clamped = if month < 1 {
        1
    } else if month > 12 {
        12
    } else {
        month
    } as u64;
    let d_clamped = if day < 1 {
        1
    } else if day > 31 {
        31
    } else {
        day
    } as u64;
    let y = year - if m_clamped <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let doy = (153 * (if m_clamped > 2 { m_clamped - 3 } else { m_clamped + 9 }) + 2) / 5
        + d_clamped
        - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + (doe as i64) - 719_468
}

/// Pure-Rust port of `VLCLibraryHistorySection` grouping played media library items
/// by calendar day in descending `lastPlayedDate` order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryHistorySection {
    /// Start-of-day Unix timestamp (seconds) for this history section (`NSDate *date`).
    pub date: i64,
    /// Media items played on `date`, sorted descending by `last_played_date`.
    pub media_items: Vec<VlcMediaLibraryMediaItem>,
}

/// Compatibility alias matching the Objective-C class identifier `VLCLibraryHistorySection`.
pub type VLCLibraryHistorySection = VlcLibraryHistorySection;

impl VlcLibraryHistorySection {
    /// Equivalent to `-[VLCLibraryHistorySection initWithDate:mediaItems:]`.
    pub fn new(date: i64, media_items: Vec<VlcMediaLibraryMediaItem>) -> Self {
        Self { date, media_items }
    }

    /// Returns the section's start-of-day timestamp.
    pub const fn date(&self) -> i64 {
        self.date
    }

    /// Returns the section's start-of-day timestamp as a `VlcTick`.
    pub const fn date_tick(&self) -> VlcTick {
        if self.date <= 0 {
            VLC_TICK_INVALID
        } else {
            vlc_tick_from_sec(self.date)
        }
    }

    /// Returns the media items belonging to this section.
    pub fn media_items(&self) -> &[VlcMediaLibraryMediaItem] {
        &self.media_items
    }

    /// Equivalent to `+[VLCLibraryHistorySection sectionsForMediaItems:calendar:]`.
    ///
    /// Stably sorts `media_items` in descending order of `last_played_date`,
    /// skips items with `last_played_date <= 0`, and groups consecutive items
    /// sharing the same `calendar.start_of_day(...)` into sections.
    pub fn sections_for_media_items(
        media_items: &[VlcMediaLibraryMediaItem],
        calendar: &VlcHistoryCalendar,
    ) -> Vec<Self> {
        let mut sorted_items = media_items.to_vec();
        sorted_items.sort_by(|left, right| right.last_played_date.cmp(&left.last_played_date));

        let mut sections = Vec::new();
        let mut day_items: Vec<VlcMediaLibraryMediaItem> = Vec::new();
        let mut day: Option<i64> = None;

        for item in sorted_items {
            if item.last_played_date <= 0 {
                continue;
            }
            let item_day = calendar.start_of_day(item.last_played_date);
            if let Some(current_day) = day {
                if current_day != item_day {
                    sections.push(Self::new(current_day, std::mem::take(&mut day_items)));
                }
            }
            day = Some(item_day);
            day_items.push(item);
        }

        if !day_items.is_empty() {
            if let Some(current_day) = day {
                sections.push(Self::new(current_day, day_items));
            }
        }

        sections
    }

    /// Equivalent to `-[VLCLibraryHistorySection titleWithCalendar:now:]`.
    ///
    /// Returns `"Today"`, `"Yesterday"`, the weekday name (`"EEEE"`) when in the
    /// same week of the year as `now_unix_seconds`, or the full formatted date.
    pub fn title_with_calendar(
        &self,
        calendar: &VlcHistoryCalendar,
        now_unix_seconds: i64,
    ) -> String {
        if calendar.is_same_day(self.date, now_unix_seconds) {
            return "Today".to_string();
        }
        let yesterday = calendar.add_days(now_unix_seconds, -1);
        if calendar.is_same_day(self.date, yesterday) {
            return "Yesterday".to_string();
        }
        if calendar.is_same_week_of_year(self.date, now_unix_seconds) {
            return calendar.format_weekday(self.date).to_string();
        }
        calendar.format_full_date(self.date)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_sort_descending_stably_and_skip_unplayed() {
        let cal = VlcHistoryCalendar::utc();
        let day1_morning = cal.unix_seconds_from_ymd(2026, 3, 10) + 9 * 3600;
        let day2_first = cal.unix_seconds_from_ymd(2026, 3, 12) + 10 * 3600;
        let day2_second = day2_first;
        let day2_later = cal.unix_seconds_from_ymd(2026, 3, 12) + 21 * 3600;

        let items = vec![
            VlcMediaLibraryMediaItem::new(1, "Unplayed Zero", 0),
            VlcMediaLibraryMediaItem::new(2, "Unplayed Negative", -42),
            VlcMediaLibraryMediaItem::new(3, "Day 2 Tie A", day2_first),
            VlcMediaLibraryMediaItem::new(4, "Day 1 Morning", day1_morning),
            VlcMediaLibraryMediaItem::new(5, "Day 2 Tie B", day2_second),
            VlcMediaLibraryMediaItem::new(6, "Day 2 Evening", day2_later),
        ];

        let sections = VlcLibraryHistorySection::sections_for_media_items(&items, &cal);
        assert_eq!(sections.len(), 2);

        assert_eq!(sections[0].date(), cal.unix_seconds_from_ymd(2026, 3, 12));
        let titles_day2: Vec<&str> = sections[0]
            .media_items()
            .iter()
            .map(|m| m.title.as_str())
            .collect();
        assert_eq!(titles_day2, vec!["Day 2 Evening", "Day 2 Tie A", "Day 2 Tie B"]);

        assert_eq!(sections[1].date(), cal.unix_seconds_from_ymd(2026, 3, 10));
        assert_eq!(sections[1].media_items().len(), 1);
        assert_eq!(sections[1].media_items()[0].title, "Day 1 Morning");
    }

    #[test]
    fn sections_group_respects_timezone_offset() {
        let cal_utc = VlcHistoryCalendar::utc();
        let cal_minus_5 = VlcHistoryCalendar::with_utc_offset(-5 * 3600);

        // 2026-03-15 02:00:00 UTC is 2026-03-14 21:00:00 in UTC-5.
        let t_early_utc = cal_utc.unix_seconds_from_ymd(2026, 3, 15) + 2 * 3600;
        // 2026-03-14 20:00:00 UTC is 2026-03-14 15:00:00 in UTC-5.
        let t_prev_utc = cal_utc.unix_seconds_from_ymd(2026, 3, 14) + 20 * 3600;

        let items = vec![
            VlcMediaLibraryMediaItem::new(10, "Late Night", t_early_utc),
            VlcMediaLibraryMediaItem::new(11, "Afternoon", t_prev_utc),
        ];

        assert_eq!(
            VlcLibraryHistorySection::sections_for_media_items(&items, &cal_utc).len(),
            2
        );
        let grouped_minus_5 =
            VlcLibraryHistorySection::sections_for_media_items(&items, &cal_minus_5);
        assert_eq!(grouped_minus_5.len(), 1);
        assert_eq!(
            grouped_minus_5[0].date(),
            cal_minus_5.unix_seconds_from_ymd(2026, 3, 14)
        );
    }

    #[test]
    fn title_today_yesterday_weekday_and_full_date() {
        let cal = VlcHistoryCalendar::utc();
        // 2026-03-12 is a Thursday (same Sun-Sat week: Sun 2026-03-08 .. Sat 2026-03-14).
        let now = cal.unix_seconds_from_ymd(2026, 3, 12) + 18 * 3600;

        let today_sec = VlcLibraryHistorySection::new(cal.unix_seconds_from_ymd(2026, 3, 12), vec![]);
        let yesterday_sec =
            VlcLibraryHistorySection::new(cal.unix_seconds_from_ymd(2026, 3, 11), vec![]);
        let same_week_sec =
            VlcLibraryHistorySection::new(cal.unix_seconds_from_ymd(2026, 3, 9), vec![]);
        let older_sec = VlcLibraryHistorySection::new(cal.unix_seconds_from_ymd(2026, 3, 7), vec![]);

        assert_eq!(today_sec.title_with_calendar(&cal, now), "Today");
        assert_eq!(yesterday_sec.title_with_calendar(&cal, now), "Yesterday");
        assert_eq!(same_week_sec.title_with_calendar(&cal, now), "Monday");
        assert_eq!(
            older_sec.title_with_calendar(&cal, now),
            "Saturday, March 7, 2026"
        );
    }

    #[test]
    fn title_week_boundary_respects_first_weekday() {
        // 2026-03-08 is Sunday; 2026-03-07 is Saturday.
        // With Sunday-first (1), Sunday 03-08 and Saturday 03-07 are in different weeks.
        // With Monday-first (2), Saturday 03-07 and Sunday 03-08 are in the same Mon-Sun week.
        let cal_sun = VlcHistoryCalendar::utc().with_first_weekday(1);
        let cal_mon = VlcHistoryCalendar::utc().with_first_weekday(2);

        let now_sunday = cal_sun.unix_seconds_from_ymd(2026, 3, 8) + 12 * 3600;
        let friday_sec =
            VlcLibraryHistorySection::new(cal_sun.unix_seconds_from_ymd(2026, 3, 6), vec![]);

        assert_eq!(
            friday_sec.title_with_calendar(&cal_sun, now_sunday),
            "Friday, March 6, 2026"
        );
        assert_eq!(
            friday_sec.title_with_calendar(&cal_mon, now_sunday),
            "Friday"
        );
    }

    #[test]
    fn empty_and_tick_conversions() {
        let cal = VlcHistoryCalendar::utc();
        let unplayed = vec![VlcMediaLibraryMediaItem::new(1, "None", 0)];
        assert!(VlcLibraryHistorySection::sections_for_media_items(&[], &cal).is_empty());
        assert!(VlcLibraryHistorySection::sections_for_media_items(&unplayed, &cal).is_empty());

        let leap_ts = cal.unix_seconds_from_ymd(2024, 2, 29);
        assert_eq!(cal.format_full_date(leap_ts), "Thursday, February 29, 2024");
        assert_eq!(cal.format_full_date(0), "Thursday, January 1, 1970");

        let item = VlcMediaLibraryMediaItem::new(7, "Played", leap_ts);
        assert_eq!(sec_from_vlc_tick(item.last_played_tick()), leap_ts);
        assert_eq!(unplayed[0].last_played_tick(), VLC_TICK_INVALID);
    }
}
