//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/history-library/VLCLibraryHistorySection.h`.
//!
//! Upstream file: `modules/gui/macosx/library/history-library/VLCLibraryHistorySection.h`
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//! License: GNU General Public License v2.0 or later (GPL-2.0-or-later),
//! matching the upstream VLC macOS interface header.
//!
//! Represents a day-grouped section of played media items in the macOS library
//! history view, along with self-contained calendar/date types mirroring the
//! `NSDate` / `NSCalendar` / `VLCMediaLibraryMediaItem` contracts declared in the
//! upstream Objective-C header.

use std::fmt;

use crate::prelude::*;

/// Number of seconds in one standard 24-hour calendar day.
pub const SECONDS_PER_DAY: i64 = 86_400;

/// Weekday representation aligned with `NSCalendar` (`1 = Sunday` .. `7 = Saturday`)
/// and zero-based arithmetic helpers.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum VlcWeekday {
    Sunday = 0,
    Monday = 1,
    Tuesday = 2,
    Wednesday = 3,
    Thursday = 4,
    Friday = 5,
    Saturday = 6,
}

impl VlcWeekday {
    /// Converts a zero-based weekday index (`0 = Sunday` .. `6 = Saturday`).
    pub const fn from_zero_based(index: u8) -> Option<Self> {
        match index % 7 {
            0 => Some(Self::Sunday),
            1 => Some(Self::Monday),
            2 => Some(Self::Tuesday),
            3 => Some(Self::Wednesday),
            4 => Some(Self::Thursday),
            5 => Some(Self::Friday),
            6 => Some(Self::Saturday),
            _ => None,
        }
    }

    /// Returns the full English weekday name (matching `NSDateFormatter` `"EEEE"` template).
    pub const fn full_name(self) -> &'static str {
        match self {
            Self::Sunday => "Sunday",
            Self::Monday => "Monday",
            Self::Tuesday => "Tuesday",
            Self::Wednesday => "Wednesday",
            Self::Thursday => "Thursday",
            Self::Friday => "Friday",
            Self::Saturday => "Saturday",
        }
    }
}

/// Point in time represented as Unix epoch seconds (mirroring `NSDate` constructed
/// via `dateWithTimeIntervalSince1970:`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct VlcDate {
    pub timestamp_secs: i64,
}

impl VlcDate {
    /// Creates a `VlcDate` from seconds since `1970-01-01T00:00:00Z`.
    pub const fn from_unix_timestamp(timestamp_secs: i64) -> Self {
        Self { timestamp_secs }
    }

    /// Creates a `VlcDate` from a `VlcTick` timestamp (truncating sub-second ticks).
    pub const fn from_vlc_tick(tick: VlcTick) -> Self {
        Self {
            timestamp_secs: sec_from_vlc_tick(tick),
        }
    }

    /// Converts this timestamp into `VlcTick` microseconds.
    pub const fn to_vlc_tick(self) -> VlcTick {
        vlc_tick_from_sec(self.timestamp_secs)
    }

    /// Returns the underlying Unix epoch seconds.
    pub const fn as_unix_timestamp(self) -> i64 {
        self.timestamp_secs
    }
}

/// Civil calendar components `(year, month, day)` in the proleptic Gregorian calendar.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct VlcCivilDate {
    pub year: i64,
    pub month: u8,
    pub day: u8,
}

impl VlcCivilDate {
    /// Converts days since `1970-01-01` into a proleptic Gregorian `VlcCivilDate`.
    pub const fn from_epoch_days(days: i64) -> Self {
        let z = days + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = (z - era * 146_097) as u64;
        let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
        let y = (yoe as i64) + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = y + if m <= 2 { 1 } else { 0 };
        Self {
            year,
            month: m as u8,
            day: d as u8,
        }
    }

    /// Converts this Gregorian date into days since `1970-01-01`.
    pub const fn to_epoch_days(self) -> i64 {
        let y = self.year - if self.month <= 2 { 1 } else { 0 };
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = (y - era * 400) as u64;
        let m_adj = if self.month > 2 {
            (self.month - 3) as u64
        } else {
            (self.month + 9) as u64
        };
        let doy = (153 * m_adj + 2) / 5 + (self.day as u64) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + (doe as i64) - 719_468
    }

    /// Returns the full English month name for `1..=12`.
    pub const fn month_name(self) -> &'static str {
        match self.month {
            1 => "January",
            2 => "February",
            3 => "March",
            4 => "April",
            5 => "May",
            6 => "June",
            7 => "July",
            8 => "August",
            9 => "September",
            10 => "October",
            11 => "November",
            12 => "December",
            _ => "Unknown",
        }
    }
}

/// Pure-Rust Gregorian calendar abstraction mirroring `NSCalendar` operations
/// required by `VLCLibraryHistorySection`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcCalendar {
    /// Fixed UTC timezone offset in seconds (e.g. `0` for UTC, `-18000` for EST).
    pub utc_offset_secs: i64,
    /// First day of the week used for week-granularity grouping.
    pub first_weekday: VlcWeekday,
}

impl Default for VlcCalendar {
    fn default() -> Self {
        Self::utc()
    }
}

impl VlcCalendar {
    /// Creates a UTC Gregorian calendar starting weeks on Sunday.
    pub const fn utc() -> Self {
        Self {
            utc_offset_secs: 0,
            first_weekday: VlcWeekday::Sunday,
        }
    }

    /// Creates a calendar with a fixed UTC offset in seconds and custom first weekday.
    pub const fn with_offset_secs(utc_offset_secs: i64, first_weekday: VlcWeekday) -> Self {
        Self {
            utc_offset_secs,
            first_weekday,
        }
    }

    /// Returns the local day index (days since `1970-01-01` in this calendar's timezone).
    pub const fn local_day_index(&self, date: VlcDate) -> i64 {
        date.timestamp_secs
            .saturating_add(self.utc_offset_secs)
            .div_euclid(SECONDS_PER_DAY)
    }

    /// Mirrors `-[NSCalendar startOfDayForDate:]`.
    pub const fn start_of_day(&self, date: VlcDate) -> VlcDate {
        let day = self.local_day_index(date);
        let local_start = day.saturating_mul(SECONDS_PER_DAY);
        VlcDate::from_unix_timestamp(local_start.saturating_sub(self.utc_offset_secs))
    }

    /// Mirrors `-[NSCalendar isDate:inSameDayAsDate:]`.
    pub const fn is_same_day(&self, lhs: VlcDate, rhs: VlcDate) -> bool {
        self.local_day_index(lhs) == self.local_day_index(rhs)
    }

    /// Mirrors `-[NSCalendar dateByAddingUnit:NSCalendarUnitDay value:days toDate:date options:0]`.
    pub const fn date_by_adding_days(&self, days: i64, date: VlcDate) -> VlcDate {
        let delta_secs = days.saturating_mul(SECONDS_PER_DAY);
        VlcDate::from_unix_timestamp(date.timestamp_secs.saturating_add(delta_secs))
    }

    /// Returns the weekday of `date` in this calendar's timezone.
    pub const fn weekday(&self, date: VlcDate) -> VlcWeekday {
        // 1970-01-01 (day 0) was a Thursday (4).
        let idx = (self.local_day_index(date) + 4).rem_euclid(7) as u8;
        match VlcWeekday::from_zero_based(idx) {
            Some(day) => day,
            None => VlcWeekday::Sunday,
        }
    }

    /// Mirrors `-[NSCalendar isDate:equalToDate:toUnitGranularity:NSCalendarUnitWeekOfYear]`.
    pub const fn is_same_week(&self, lhs: VlcDate, rhs: VlcDate) -> bool {
        self.week_start_day_index(lhs) == self.week_start_day_index(rhs)
    }

    /// Returns the local civil `(year, month, day)` for `date`.
    pub const fn civil_date(&self, date: VlcDate) -> VlcCivilDate {
        VlcCivilDate::from_epoch_days(self.local_day_index(date))
    }

    /// Formats `date` in full style (`"Weekday, Month Day, Year"`).
    pub fn format_full_date(&self, date: VlcDate) -> String {
        let weekday = self.weekday(date).full_name();
        let civil = self.civil_date(date);
        format!(
            "{weekday}, {} {}, {}",
            civil.month_name(),
            civil.day,
            civil.year
        )
    }

    const fn week_start_day_index(&self, date: VlcDate) -> i64 {
        let day = self.local_day_index(date);
        let wd = (day + 4).rem_euclid(7);
        let first = self.first_weekday as i64;
        let offset_in_week = (wd - first).rem_euclid(7);
        day - offset_in_week
    }
}

/// Forward-declared media item model mirroring `@class VLCMediaLibraryMediaItem`
/// in `VLCLibraryHistorySection.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryMediaItem {
    /// Unique media-library identifier (`libraryID`).
    pub library_id: i64,
    /// Display title of the media item.
    pub title: String,
    /// Unix epoch timestamp (seconds) when the item was last played (`lastPlayedDate`).
    /// Non-positive values indicate the item has not been played and are excluded from history.
    pub last_played_date: i64,
    /// Media duration in VLC microsecond ticks.
    pub duration: VlcTick,
    /// Additional metadata associated with the media item.
    pub meta: VlcMeta,
}

impl Default for VlcMediaLibraryMediaItem {
    fn default() -> Self {
        Self {
            library_id: 0,
            title: String::new(),
            last_played_date: 0,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

impl VlcMediaLibraryMediaItem {
    /// Constructs a media item with an ID, title, and `last_played_date` Unix timestamp.
    pub fn new(library_id: i64, title: impl Into<String>, last_played_date: i64) -> Self {
        Self {
            library_id,
            title: title.into(),
            last_played_date,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Pure-Rust equivalent of `@interface VLCLibraryHistorySection : NSObject`.
///
/// Groups played `VlcMediaLibraryMediaItem` entries by calendar day in descending
/// chronological order and produces localized-style section titles (`Today`,
/// `Yesterday`, weekday within the current week, or full date).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryHistorySection {
    date: VlcDate,
    media_items: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcLibraryHistorySection {
    /// Initializes a history section for `date` containing `media_items`.
    pub fn new(date: VlcDate, media_items: Vec<VlcMediaLibraryMediaItem>) -> Self {
        Self { date, media_items }
    }

    /// `@property (readonly, copy) NSDate *date;`
    pub const fn date(&self) -> VlcDate {
        self.date
    }

    /// `@property (readonly, copy) NSArray<VLCMediaLibraryMediaItem *> *mediaItems;`
    pub fn media_items(&self) -> &[VlcMediaLibraryMediaItem] {
        &self.media_items
    }

    /// Consumes the section and returns the owned media items vector.
    pub fn into_media_items(self) -> Vec<VlcMediaLibraryMediaItem> {
        self.media_items
    }

    /// `+ (NSArray<VLCLibraryHistorySection *> *)sectionsForMediaItems:calendar:`
    ///
    /// Stably sorts items in descending order of `last_played_date`, skips any item
    /// with `last_played_date <= 0`, and partitions contiguous items sharing the
    /// same calendar day (`start_of_day`) into sections.
    pub fn sections_for_media_items(
        media_items: &[VlcMediaLibraryMediaItem],
        calendar: &VlcCalendar,
    ) -> Vec<VlcLibraryHistorySection> {
        let mut sorted_items = media_items.to_vec();
        sorted_items.sort_by(|left, right| right.last_played_date.cmp(&left.last_played_date));

        let mut sections = Vec::new();
        let mut day_items: Vec<VlcMediaLibraryMediaItem> = Vec::new();
        let mut current_day: Option<VlcDate> = None;

        for item in sorted_items {
            if item.last_played_date <= 0 {
                continue;
            }
            let played_date = VlcDate::from_unix_timestamp(item.last_played_date);
            let item_day = calendar.start_of_day(played_date);
            if let Some(day) = current_day {
                if day != item_day {
                    sections.push(Self::new(day, std::mem::take(&mut day_items)));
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

    /// `- (NSString *)titleWithCalendar:(NSCalendar *)calendar now:(NSDate *)now;`
    ///
    /// Returns `"Today"` if `date` is the same day as `now`, `"Yesterday"` if it
    /// is the previous day, the weekday name (e.g. `"Monday"`) if within the same
    /// calendar week as `now`, or the full date string otherwise.
    pub fn title_with_calendar(&self, calendar: &VlcCalendar, now: VlcDate) -> String {
        if calendar.is_same_day(self.date, now) {
            return String::from("Today");
        }
        let yesterday = calendar.date_by_adding_days(-1, now);
        if calendar.is_same_day(self.date, yesterday) {
            return String::from("Yesterday");
        }
        if calendar.is_same_week(self.date, now) {
            return String::from(calendar.weekday(self.date).full_name());
        }
        calendar.format_full_date(self.date)
    }
}

impl fmt::Display for VlcLibraryHistorySection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VlcLibraryHistorySection(date={}, items={})",
            self.date.timestamp_secs,
            self.media_items.len()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ts_utc(year: i64, month: u8, day: u8, hour: i64, min: i64, sec: i64) -> i64 {
        let days = VlcCivilDate { year, month, day }.to_epoch_days();
        days * SECONDS_PER_DAY + hour * 3_600 + min * 60 + sec
    }

    #[test]
    fn groups_and_sorts_items_by_day_skipping_unplayed() {
        let cal = VlcCalendar::utc();
        let items = vec![
            VlcMediaLibraryMediaItem::new(1, "Unplayed", 0),
            VlcMediaLibraryMediaItem::new(2, "Invalid", -10),
            VlcMediaLibraryMediaItem::new(3, "Day1-Early", ts_utc(2026, 12, 29, 9, 0, 0)),
            VlcMediaLibraryMediaItem::new(4, "Day2-First", ts_utc(2026, 12, 30, 14, 0, 0)),
            VlcMediaLibraryMediaItem::new(5, "Day1-Late", ts_utc(2026, 12, 29, 21, 30, 0)),
            VlcMediaLibraryMediaItem::new(6, "Day2-Second", ts_utc(2026, 12, 30, 14, 0, 0)),
        ];

        let sections = VlcLibraryHistorySection::sections_for_media_items(&items, &cal);
        assert_eq!(sections.len(), 2);

        assert_eq!(
            sections[0].date(),
            VlcDate::from_unix_timestamp(ts_utc(2026, 12, 30, 0, 0, 0))
        );
        let day2_ids: Vec<i64> = sections[0]
            .media_items()
            .iter()
            .map(|i| i.library_id)
            .collect();
        // Equal timestamps preserve original relative order (stable sort).
        assert_eq!(day2_ids, vec![4, 6]);

        assert_eq!(
            sections[1].date(),
            VlcDate::from_unix_timestamp(ts_utc(2026, 12, 29, 0, 0, 0))
        );
        let day1_ids: Vec<i64> = sections[1]
            .media_items()
            .iter()
            .map(|i| i.library_id)
            .collect();
        assert_eq!(day1_ids, vec![5, 3]);
    }

    #[test]
    fn title_with_calendar_formats_today_yesterday_weekday_and_full() {
        let cal = VlcCalendar::utc();
        // 2026-12-30 is a Wednesday.
        let now = VlcDate::from_unix_timestamp(ts_utc(2026, 12, 30, 18, 0, 0));

        let today = VlcLibraryHistorySection::new(
            VlcDate::from_unix_timestamp(ts_utc(2026, 12, 30, 0, 0, 0)),
            vec![],
        );
        assert_eq!(today.title_with_calendar(&cal, now), "Today");

        let yesterday = VlcLibraryHistorySection::new(
            VlcDate::from_unix_timestamp(ts_utc(2026, 12, 29, 0, 0, 0)),
            vec![],
        );
        assert_eq!(yesterday.title_with_calendar(&cal, now), "Yesterday");

        // 2026-12-27 is Sunday of the same Sunday-first week.
        let same_week = VlcLibraryHistorySection::new(
            VlcDate::from_unix_timestamp(ts_utc(2026, 12, 27, 0, 0, 0)),
            vec![],
        );
        assert_eq!(same_week.title_with_calendar(&cal, now), "Sunday");

        // 2026-12-26 is Saturday of the prior week -> full date string.
        let older = VlcLibraryHistorySection::new(
            VlcDate::from_unix_timestamp(ts_utc(2026, 12, 26, 0, 0, 0)),
            vec![],
        );
        assert_eq!(
            older.title_with_calendar(&cal, now),
            "Saturday, December 26, 2026"
        );
    }

    #[test]
    fn timezone_offset_splits_days_at_local_midnight() {
        // UTC-5 (EST = -18_000s)
        let est = VlcCalendar::with_offset_secs(-5 * 3_600, VlcWeekday::Sunday);
        // 2026-12-30 03:00:00 UTC is 2026-12-29 22:00:00 EST.
        let item_utc_early =
            VlcMediaLibraryMediaItem::new(1, "Late EST", ts_utc(2026, 12, 30, 3, 0, 0));
        // 2026-12-30 06:00:00 UTC is 2026-12-30 01:00:00 EST.
        let item_est_morning =
            VlcMediaLibraryMediaItem::new(2, "Morning EST", ts_utc(2026, 12, 30, 6, 0, 0));

        let sections =
            VlcLibraryHistorySection::sections_for_media_items(&[item_utc_early, item_est_morning], &est);
        assert_eq!(sections.len(), 2);
        assert_eq!(est.civil_date(sections[0].date()), VlcCivilDate { year: 2026, month: 12, day: 30 });
        assert_eq!(est.civil_date(sections[1].date()), VlcCivilDate { year: 2026, month: 12, day: 29 });
    }
}
