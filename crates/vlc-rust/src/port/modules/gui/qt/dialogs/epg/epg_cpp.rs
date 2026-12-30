//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/epg/epg.cpp`.
//!
//! Original provenance:
//! - Upstream file: `modules/gui/qt/dialogs/epg/epg.cpp` (~191 LOC)
//! - Copyright (C) 2010 VideoLAN and AUTHORS (Jean-Baptiste Kempf <jb@videolan.org>)
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later tree)
//!
//! Provides the Electronic Program Guide (EPG) viewer dialog controller (`EpgDialog`),
//! update throttling timer (`EPG_UPDATE_INTERVAL_MS = 5000`), visibility-gated refresh
//! state machine, player media hold/release lifecycle, and event detail formatting.

use crate::prelude::*;

/// Window title for the EPG dialog (`qtr("Program Guide")`).
pub const EPG_DIALOG_TITLE: &str = "Program Guide";
/// Group box title for the event description pane (`qtr("Description")`).
pub const EPG_DESCRIPTION_GROUP_TITLE: &str = "Description";
/// Initial label text before an event is selected (`qtr("Title")`).
pub const EPG_DEFAULT_EVENT_TITLE: &str = "Title";
/// Reject-role button label (`qtr("&Close")`).
pub const EPG_CLOSE_BUTTON_LABEL: &str = "&Close";
/// Settings key used to restore/save the dialog geometry (`"EPGDialog"`).
pub const EPG_GEOMETRY_SETTINGS_KEY: &str = "EPGDialog";
/// Default dialog width in pixels (`QSize(650, 450)`).
pub const EPG_DIALOG_DEFAULT_WIDTH: u32 = 650;
/// Default dialog height in pixels (`QSize(650, 450)`).
pub const EPG_DIALOG_DEFAULT_HEIGHT: u32 = 450;
/// Fixed pixel height of the description `QTextEdit` (`setFixedHeight(100)`).
pub const EPG_DESCRIPTION_FIXED_HEIGHT: u32 = 100;
/// Layout stretch factor of the `EPGWidget` (`layout->addWidget(epg, 10)`).
pub const EPG_WIDGET_STRETCH: u32 = 10;
/// Single-shot debounce interval before refreshing EPG data (`5000` ms).
pub const EPG_UPDATE_INTERVAL_MS: u32 = 5_000;
/// Equivalent VLC tick duration for `EPG_UPDATE_INTERVAL_MS`.
pub const EPG_UPDATE_INTERVAL_TICK: VlcTick = vlc_tick_from_ms(EPG_UPDATE_INTERVAL_MS as i64);

/// Civil date-time representation mirroring Qt's `QDateTime` operations used in `epg.cpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct EpgDateTime {
    /// Seconds since the Unix epoch (1970-01-01T00:00:00Z) in local display wall time.
    pub unix_secs: i64,
}

impl EpgDateTime {
    /// Constructs an `EpgDateTime` from Unix epoch seconds.
    pub const fn from_unix_secs(unix_secs: i64) -> Self {
        Self { unix_secs }
    }

    /// Constructs an `EpgDateTime` from a `VlcTick` (microseconds since epoch).
    pub const fn from_vlc_tick(tick: VlcTick) -> Option<Self> {
        if tick == VLC_TICK_INVALID {
            None
        } else {
            Some(Self {
                unix_secs: sec_from_vlc_tick(tick),
            })
        }
    }

    /// Converts this timestamp into a `VlcTick`.
    pub const fn to_vlc_tick(self) -> VlcTick {
        vlc_tick_from_sec(self.unix_secs)
    }

    /// Constructs an `EpgDateTime` from Gregorian calendar fields.
    pub fn from_ymdhms(
        year: i64,
        month: u8,
        day: u8,
        hour: u8,
        minute: u8,
        second: u8,
    ) -> VlcResult<Self> {
        if !(1..=12).contains(&month)
            || !(1..=31).contains(&day)
            || hour >= 24
            || minute >= 60
            || second >= 60
        {
            return Err(VlcError::InvalidArg("invalid EPG date/time component".into()));
        }
        let days = days_from_civil(year, month, day);
        let secs = days
            .saturating_mul(86_400)
            .saturating_add((hour as i64) * 3_600)
            .saturating_add((minute as i64) * 60)
            .saturating_add(second as i64);
        Ok(Self { unix_secs: secs })
    }

    /// Returns a new timestamp shifted forward by `secs` seconds (`QDateTime::addSecs`).
    pub const fn add_secs(self, secs: u32) -> Self {
        Self {
            unix_secs: self.unix_secs.saturating_add(secs as i64),
        }
    }

    /// Returns the number of whole calendar days from `self` to `other` (`QDateTime::daysTo`).
    pub const fn days_to(self, other: Self) -> i64 {
        let self_day = self.unix_secs.div_euclid(86_400);
        let other_day = other.unix_secs.div_euclid(86_400);
        other_day - self_day
    }

    /// Extracts `(year, month, day, hour, minute, second)`.
    pub fn components(self) -> (i64, u8, u8, u8, u8, u8) {
        let days = self.unix_secs.div_euclid(86_400);
        let sod = self.unix_secs.rem_euclid(86_400) as u32;
        let (year, month, day) = civil_from_days(days);
        let hour = (sod / 3_600) as u8;
        let minute = ((sod % 3_600) / 60) as u8;
        let second = (sod % 60) as u8;
        (year, month, day, hour, minute, second)
    }

    /// Formats time in short locale-neutral form (`HH:MM`, mirroring `QLocale::ShortFormat` time).
    pub fn format_short_time(self) -> String {
        let (_, _, _, hour, minute, _) = self.components();
        format!("{hour:02}:{minute:02}")
    }

    /// Formats full date and short time (`YYYY-MM-DD HH:MM`, mirroring `QLocale::toString(QDateTime)`).
    pub fn format_date_time(self) -> String {
        let (year, month, day, hour, minute, _) = self.components();
        format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}")
    }
}

/// Converts Gregorian `(year, month, day)` to days since 1970-01-01.
const fn days_from_civil(year: i64, month: u8, day: u8) -> i64 {
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = month as u64;
    let d = day as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + (doe as i64) - 719_468
}

/// Converts days since 1970-01-01 to Gregorian `(year, month, day)`.
const fn civil_from_days(z: i64) -> (i64, u8, u8) {
    let z = z + 719_468;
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

/// Represents a single EPG event item (`EPGItem`) displayed in the guide and detail pane.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EpgEventItem {
    pub event_id: u16,
    pub start: EpgDateTime,
    pub duration_secs: u32,
    pub name: String,
    pub description: String,
    pub description_items: Vec<(String, String)>,
    pub rating: u8,
}

impl EpgEventItem {
    /// Creates a new `EpgEventItem`.
    pub fn new(
        event_id: u16,
        start: EpgDateTime,
        duration_secs: u32,
        name: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        Self {
            event_id,
            start,
            duration_secs,
            name: name.into(),
            description: description.into(),
            description_items: Vec::new(),
            rating: 0,
        }
    }

    /// Returns the event start time (`EPGItem::start()`).
    pub const fn start(&self) -> EpgDateTime {
        self.start
    }

    /// Returns the event end time (`start.addSecs(duration)`).
    pub const fn end(&self) -> EpgDateTime {
        self.start.add_secs(self.duration_secs)
    }

    /// Returns the event duration in seconds (`EPGItem::duration()`).
    pub const fn duration(&self) -> u32 {
        self.duration_secs
    }

    /// Returns the event title (`EPGItem::name()`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the primary event description (`EPGItem::description()`).
    pub fn description(&self) -> &str {
        &self.description
    }

    /// Returns structured `(label, value)` metadata pairs (`EPGItem::descriptionItems()`).
    pub fn description_items(&self) -> &[(String, String)] {
        &self.description_items
    }

    /// Returns the parental rating age threshold (`0` if unrated, `EPGItem::rating()`).
    pub const fn rating(&self) -> u8 {
        self.rating
    }
}

/// Represents a held input media item (`input_item_t *`) containing EPG events.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EpgInputMedia {
    pub id: u64,
    pub title: String,
    pub events: Vec<EpgEventItem>,
}

/// Mockable/deterministic player interface mirroring `qt_intf_t::p_player` and `PlayerController`.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct EpgPlayerContext {
    pub current_media: Option<EpgInputMedia>,
    pub active_program: Option<i32>,
    pub lock_count: u64,
    pub hold_count: u64,
    pub release_count: u64,
}

impl EpgPlayerContext {
    /// Creates an empty player context with no active media.
    pub fn new() -> Self {
        Self::default()
    }

    /// Acquires a player lock and holds the current media (`vlc_player_HoldCurrentMedia`).
    pub fn hold_current_media(&mut self) -> Option<EpgInputMedia> {
        self.lock_count += 1;
        if let Some(media) = &self.current_media {
            self.hold_count += 1;
            Some(media.clone())
        } else {
            None
        }
    }

    /// Releases a previously held media reference (`input_item_Release`).
    pub fn release_media(&mut self, _media: EpgInputMedia) {
        self.release_count += 1;
    }

    /// Switches to the selected broadcast program (`PlayerController::changeProgram`).
    pub fn change_program(&mut self, program_id: i32) {
        self.active_program = Some(program_id);
    }
}

/// State of the embedded `EPGWidget` controlled by `EpgDialog`.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct EpgWidgetState {
    pub loaded_media_id: Option<u64>,
    pub events: Vec<EpgEventItem>,
    pub reset_count: u64,
    pub update_count: u64,
}

impl EpgWidgetState {
    /// Resets the widget contents (`EPGWidget::reset()`).
    pub fn reset(&mut self) {
        self.loaded_media_id = None;
        self.events.clear();
        self.reset_count += 1;
    }

    /// Populates the EPG widget from a held `input_item_t` (`EPGWidget::updateEPG`).
    pub fn update_epg(&mut self, media: &EpgInputMedia) {
        self.loaded_media_id = Some(media.id);
        self.events = media.events.clone();
        self.update_count += 1;
    }
}

/// Single-shot timer mirroring `QTimer` configured with `setSingleShot(true)` and `5000` ms.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EpgUpdateTimer {
    pub single_shot: bool,
    pub interval_ms: u32,
    pub active: bool,
    pub remaining_ms: u32,
}

impl Default for EpgUpdateTimer {
    fn default() -> Self {
        Self {
            single_shot: true,
            interval_ms: EPG_UPDATE_INTERVAL_MS,
            active: false,
            remaining_ms: 0,
        }
    }
}

impl EpgUpdateTimer {
    /// Returns whether the timer is currently counting down (`QTimer::isActive()`).
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// Starts or restarts the timer with `interval_ms` (`QTimer::start(int)`).
    pub fn start(&mut self, interval_ms: u32) {
        self.interval_ms = interval_ms;
        self.remaining_ms = interval_ms;
        self.active = true;
    }

    /// Advances simulated elapsed time in milliseconds; returns `true` when the timer fires.
    pub fn advance(&mut self, elapsed_ms: u32) -> bool {
        if !self.active {
            return false;
        }
        if elapsed_ms >= self.remaining_ms {
            self.remaining_ms = 0;
            if self.single_shot {
                self.active = false;
            } else {
                self.remaining_ms = self.interval_ms;
            }
            true
        } else {
            self.remaining_ms -= elapsed_ms;
            false
        }
    }
}

/// Read-only description text box state (`QTextEdit *description`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EpgDescriptionView {
    pub text: String,
    pub read_only: bool,
    pub auto_fill_background: bool,
    pub fixed_height: u32,
    pub vertical_scroll: i32,
}

impl Default for EpgDescriptionView {
    fn default() -> Self {
        Self {
            text: String::new(),
            read_only: true,
            auto_fill_background: true,
            fixed_height: EPG_DESCRIPTION_FIXED_HEIGHT,
            vertical_scroll: 0,
        }
    }
}

impl EpgDescriptionView {
    /// Clears the description text (`description->clear()`).
    pub fn clear(&mut self) {
        self.text.clear();
    }

    /// Replaces the description text (`description->setText(...)`).
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    /// Appends a formatted line or HTML block (`description->append(...)`).
    pub fn append(&mut self, chunk: &str) {
        self.text.push_str(chunk);
    }

    /// Sets the vertical scrollbar position (`description->verticalScrollBar()->setValue(v)`).
    pub fn set_vertical_scroll(&mut self, value: i32) {
        self.vertical_scroll = value;
    }
}

/// Pure-Rust representation of VLC Qt `EpgDialog`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EpgDialog {
    pub window_title: String,
    pub description_group_title: String,
    pub close_button_label: String,
    pub geometry_key: String,
    pub size: (u32, u32),
    pub saved_size: Option<(u32, u32)>,
    pub visible: bool,
    pub closed: bool,
    pub epg_stretch: u32,
    pub epg: EpgWidgetState,
    pub title: String,
    pub title_word_wrap: bool,
    pub description: EpgDescriptionView,
    pub timer: EpgUpdateTimer,
}

impl EpgDialog {
    /// Constructs a new `EpgDialog`, initializing widgets, connecting update timer,
    /// running `update_infos`, and restoring widget geometry (`EpgDialog::EpgDialog`).
    pub fn new(player: &mut EpgPlayerContext) -> Self {
        Self::new_with_saved_size(player, None)
    }

    /// Constructs a new `EpgDialog` with optional persisted geometry for `"EPGDialog"`.
    pub fn new_with_saved_size(
        player: &mut EpgPlayerContext,
        saved_size: Option<(u32, u32)>,
    ) -> Self {
        let restored = saved_size.unwrap_or((EPG_DIALOG_DEFAULT_WIDTH, EPG_DIALOG_DEFAULT_HEIGHT));
        let mut dialog = Self {
            window_title: EPG_DIALOG_TITLE.to_owned(),
            description_group_title: EPG_DESCRIPTION_GROUP_TITLE.to_owned(),
            close_button_label: EPG_CLOSE_BUTTON_LABEL.to_owned(),
            geometry_key: EPG_GEOMETRY_SETTINGS_KEY.to_owned(),
            size: restored,
            saved_size,
            visible: false,
            closed: false,
            epg_stretch: EPG_WIDGET_STRETCH,
            epg: EpgWidgetState::default(),
            title: EPG_DEFAULT_EVENT_TITLE.to_owned(),
            title_word_wrap: true,
            description: EpgDescriptionView::default(),
            timer: EpgUpdateTimer::default(),
        };
        dialog.update_infos(player);
        dialog
    }

    /// Saves the current dialog geometry (`~EpgDialog`: `saveWidgetPosition("EPGDialog")`).
    pub fn save_widget_position(&mut self) {
        self.saved_size = Some(self.size);
    }

    /// Closes the dialog (`buttonsBox::rejected -> close()`) and saves widget position.
    pub fn close(&mut self) {
        self.visible = false;
        self.closed = true;
        self.save_widget_position();
    }

    /// Handles Qt `showEvent`: marks the dialog visible and schedules an EPG refresh.
    pub fn show_event(&mut self) {
        self.visible = true;
        self.closed = false;
        self.schedule_update();
    }

    /// Marks the dialog hidden without closing it permanently.
    pub fn hide(&mut self) {
        self.visible = false;
    }

    /// Handles timer expiration (`EpgDialog::timeout`):
    /// reschedules if not visible, otherwise refreshes EPG data immediately.
    pub fn timeout(&mut self, player: &mut EpgPlayerContext) {
        if !self.visible {
            self.schedule_update();
        } else {
            self.update_infos(player);
        }
    }

    /// Handles input change signal (`EpgDialog::inputChanged`):
    /// resets the EPG widget and invokes `timeout` immediately.
    pub fn input_changed(&mut self, player: &mut EpgPlayerContext) {
        self.epg.reset();
        self.timeout(player);
    }

    /// Starts the single-shot 5-second update timer if not already active (`EpgDialog::scheduleUpdate`).
    pub fn schedule_update(&mut self) {
        if !self.timer.is_active() {
            self.timer.start(EPG_UPDATE_INTERVAL_MS);
        }
    }

    /// Advances the dialog's internal timer by `elapsed_ms`, firing `timeout` if triggered.
    pub fn tick(&mut self, elapsed_ms: u32, player: &mut EpgPlayerContext) {
        if self.timer.advance(elapsed_ms) {
            self.timeout(player);
        }
    }

    /// Formats and displays the selected `EPGItem` (`EpgDialog::displayEvent`).
    ///
    /// Passing `None` clears both `title` and `description`.
    pub fn display_event(&mut self, epg_item: Option<&EpgEventItem>, now: EpgDateTime) {
        let Some(item) = epg_item else {
            self.title.clear();
            self.description.clear();
            return;
        };

        let end_date = item.start().add_secs(item.duration());
        let start = if item.start().days_to(now) != 0 {
            item.start().format_date_time()
        } else {
            item.start().format_short_time()
        };
        let end = end_date.format_short_time();

        let rating_suffix = if item.rating() != 0 {
            format!(" ({}+ rated)", item.rating())
        } else {
            String::new()
        };

        self.title = format!("{start} - {end} : {}{rating_suffix}", item.name());
        self.description.set_text(item.description());
        for (key, value) in item.description_items() {
            self.description.append(&format!("\n<b>{key}:</b> {value}"));
        }
        self.description.set_vertical_scroll(0);
    }

    /// Holds the current player media under player lock, updates `EPGWidget`, and releases
    /// the media item (`EpgDialog::updateInfos`). Resets `EPGWidget` if no media is active.
    pub fn update_infos(&mut self, player: &mut EpgPlayerContext) {
        let media = player.hold_current_media();
        if let Some(media) = media {
            self.epg.update_epg(&media);
            player.release_media(media);
        } else {
            self.epg.reset();
        }
    }

    /// Forwards `EPGWidget::programActivated` to `PlayerController::changeProgram`.
    pub fn activate_program(&self, player: &mut EpgPlayerContext, program_id: i32) {
        player.change_program(program_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_restores_defaults_and_updates_media_safely() {
        let mut player = EpgPlayerContext::new();
        let event = EpgEventItem::new(
            7,
            EpgDateTime::from_ymdhms(2026, 6, 15, 20, 0, 0).unwrap(),
            3_600,
            "Evening News",
            "Daily broadcast",
        );
        player.current_media = Some(EpgInputMedia {
            id: 42,
            title: "DVB-T Mux".into(),
            events: vec![event],
        });

        let dialog = EpgDialog::new(&mut player);
        assert_eq!(dialog.window_title, "Program Guide");
        assert_eq!(dialog.size, (650, 450));
        assert_eq!(dialog.title, "Title");
        assert!(dialog.description.read_only);
        assert_eq!(dialog.description.fixed_height, 100);
        assert_eq!(dialog.epg.loaded_media_id, Some(42));
        assert_eq!(dialog.epg.events.len(), 1);
        assert_eq!(player.lock_count, 1);
        assert_eq!(player.hold_count, 1);
        assert_eq!(player.release_count, 1);
    }

    #[test]
    fn display_event_formats_same_day_cross_day_rating_and_clear() {
        let mut player = EpgPlayerContext::new();
        let mut dialog = EpgDialog::new(&mut player);

        let now = EpgDateTime::from_ymdhms(2026, 6, 15, 19, 30, 0).unwrap();
        let mut same_day = EpgEventItem::new(
            1,
            EpgDateTime::from_ymdhms(2026, 6, 15, 20, 0, 0).unwrap(),
            5_400,
            "Feature Film",
            "Sci-fi classic",
        );
        same_day.rating = 12;
        same_day
            .description_items
            .push(("Genre".into(), "Science Fiction".into()));
        same_day
            .description_items
            .push(("Director".into(), "A. Director".into()));

        dialog.description.set_vertical_scroll(55);
        dialog.display_event(Some(&same_day), now);
        assert_eq!(dialog.title, "20:00 - 21:30 : Feature Film (12+ rated)");
        assert_eq!(
            dialog.description.text,
            "Sci-fi classic\n<b>Genre:</b> Science Fiction\n<b>Director:</b> A. Director"
        );
        assert_eq!(dialog.description.vertical_scroll, 0);

        let next_day = EpgEventItem::new(
            2,
            EpgDateTime::from_ymdhms(2026, 6, 16, 8, 15, 0).unwrap(),
            1_800,
            "Morning Show",
            "Live studio",
        );
        dialog.display_event(Some(&next_day), now);
        assert_eq!(dialog.title, "2026-06-16 08:15 - 08:45 : Morning Show");
        assert_eq!(dialog.description.text, "Live studio");

        dialog.display_event(None, now);
        assert!(dialog.title.is_empty());
        assert!(dialog.description.text.is_empty());
    }

    #[test]
    fn visibility_timer_and_input_changed_state_machine() {
        let mut player = EpgPlayerContext::new();
        let mut dialog = EpgDialog::new(&mut player);
        assert_eq!(dialog.epg.reset_count, 1);

        // Calling schedule_update twice does not restart an already active timer.
        dialog.schedule_update();
        assert!(dialog.timer.is_active());
        dialog.tick(2_000, &mut player);
        assert_eq!(dialog.timer.remaining_ms, 3_000);
        dialog.schedule_update();
        assert_eq!(dialog.timer.remaining_ms, 3_000);

        // Firing while hidden reschedules instead of querying player media.
        dialog.tick(3_000, &mut player);
        assert!(dialog.timer.is_active());
        assert_eq!(dialog.timer.remaining_ms, 5_000);
        assert_eq!(player.lock_count, 1);

        // input_changed resets EPG and runs timeout() -> still hidden -> reschedules.
        dialog.input_changed(&mut player);
        assert_eq!(dialog.epg.reset_count, 2);
        assert!(dialog.timer.is_active());

        // Show dialog, attach media, and let the 5000ms timer fire to update EPG.
        player.current_media = Some(EpgInputMedia {
            id: 99,
            title: "Stream".into(),
            events: Vec::new(),
        });
        dialog.show_event();
        assert!(dialog.visible);
        dialog.tick(5_000, &mut player);
        assert!(!dialog.timer.is_active());
        assert_eq!(dialog.epg.loaded_media_id, Some(99));
        assert_eq!(dialog.epg.update_count, 1);
    }

    #[test]
    fn close_persists_geometry_and_program_activation_updates_player() {
        let mut player = EpgPlayerContext::new();
        let mut dialog = EpgDialog::new_with_saved_size(&mut player, Some((800, 600)));
        assert_eq!(dialog.size, (800, 600));

        dialog.activate_program(&mut player, 104);
        assert_eq!(player.active_program, Some(104));

        dialog.size = (900, 700);
        dialog.close();
        assert!(dialog.closed);
        assert!(!dialog.visible);
        assert_eq!(dialog.saved_size, Some((900, 700)));
    }
}
