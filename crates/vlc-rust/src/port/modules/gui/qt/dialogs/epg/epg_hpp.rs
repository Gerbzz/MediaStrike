//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/epg/epg.hpp`.
//!
//! Upstream file: `modules/gui/qt/dialogs/epg/epg.hpp` (EPG Viewer dialog).
//! Original copyright © 2010 VideoLAN and AUTHORS (Jean-Baptiste Kempf).
//! Licensed under the GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option)
//! any later version (GPL-2.0-or-later / compatible LGPL-2.1-or-later MediaStrike
//! port provenance).

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Header guard constant mirroring `#define QVLC_EPG_DIALOG_H_ 1`.
pub const QVLC_EPG_DIALOG_H_: i32 = 1;

/// Default EPG refresh debounce timer interval in milliseconds (`5000` ms).
pub const EPG_UPDATE_INTERVAL_MS: i64 = 5_000;

/// Default EPG refresh debounce timer interval in VLC ticks.
pub const EPG_UPDATE_INTERVAL_TICKS: VlcTick = vlc_tick_from_ms(EPG_UPDATE_INTERVAL_MS);

/// Settings key used by `QVLCFrame` to persist the EPG dialog geometry.
pub const EPG_DIALOG_CONFIG_NAME: &str = "EPGDialog";

/// Default window width in pixels for `EpgDialog`.
pub const EPG_DIALOG_DEFAULT_WIDTH: u32 = 650;

/// Default window height in pixels for `EpgDialog`.
pub const EPG_DIALOG_DEFAULT_HEIGHT: u32 = 450;

/// Fixed height in pixels for the EPG event description `QTextEdit`.
pub const EPG_DESCRIPTION_FIXED_HEIGHT: u32 = 100;

/// Stacked page indices matching `EPGWidget` view selection.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum EpgViewPage {
    #[default]
    EpgViewWidget = 0,
    NoEpgWidget = 1,
}

/// Minimal pure-Rust representation of `qt_intf_t *` state relevant to `EpgDialog`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QtIntf {
    /// Whether an active player/media item is currently held.
    pub has_player: bool,
    /// Optional identifier for the currently held `input_item_t`.
    pub current_media_id: Option<String>,
    /// EPG events associated with the current media item, if any.
    pub media_epg_items: Vec<EpgItem>,
    /// Persisted widget positions keyed by config name (`"EPGDialog"`, etc.).
    pub saved_positions: HashMap<String, WidgetGeometry>,
}

impl QtIntf {
    /// Creates a new detached `QtIntf` context.
    pub fn new() -> Self {
        Self::default()
    }

    /// Attaches a media item with EPG items to the simulated player context.
    pub fn set_current_media(&mut self, media_id: impl Into<String>, items: Vec<EpgItem>) {
        self.has_player = true;
        self.current_media_id = Some(media_id.into());
        self.media_epg_items = items;
    }

    /// Clears the active media item (simulating `vlc_player_HoldCurrentMedia` returning `NULL`).
    pub fn clear_current_media(&mut self) {
        self.current_media_id = None;
        self.media_epg_items.clear();
    }
}

/// Window size and screen position tracked by `QVLCFrame`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WidgetGeometry {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Default for WidgetGeometry {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        }
    }
}

impl WidgetGeometry {
    pub const fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Pure-Rust representation of `QShowEvent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct QShowEvent {
    pub spontaneous: bool,
    pub accepted: bool,
}

impl QShowEvent {
    pub const fn new(spontaneous: bool) -> Self {
        Self {
            spontaneous,
            accepted: false,
        }
    }

    pub fn accept(&mut self) {
        self.accepted = true;
    }

    pub fn ignore(&mut self) {
        self.accepted = false;
    }
}

/// Pure-Rust representation of `QLabel` used for `EpgDialog::title`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QLabel {
    pub text: String,
    pub word_wrap: bool,
}

impl QLabel {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            word_wrap: false,
        }
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    pub fn set_word_wrap(&mut self, wrap: bool) {
        self.word_wrap = wrap;
    }

    pub fn clear(&mut self) {
        self.text.clear();
    }

    pub fn text(&self) -> &str {
        &self.text
    }
}

/// Pure-Rust representation of `QTextEdit` used for `EpgDialog::description`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QTextEdit {
    pub text: String,
    pub read_only: bool,
    pub auto_fill_background: bool,
    pub fixed_height: Option<u32>,
    pub scroll_value: i32,
}

impl QTextEdit {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_read_only(&mut self, read_only: bool) {
        self.read_only = read_only;
    }

    pub fn set_auto_fill_background(&mut self, enabled: bool) {
        self.auto_fill_background = enabled;
    }

    pub fn set_fixed_height(&mut self, height: u32) {
        self.fixed_height = Some(height);
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    pub fn append(&mut self, fragment: &str) {
        self.text.push_str(fragment);
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.scroll_value = 0;
    }

    pub fn set_vertical_scroll(&mut self, value: i32) {
        self.scroll_value = value;
    }

    pub fn text(&self) -> &str {
        &self.text
    }
}

/// Deterministic pure-Rust timer modeling `QTimer` for `EpgDialog::timer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QTimer {
    pub single_shot: bool,
    pub interval_ms: i64,
    pub active: bool,
    pub elapsed_ms: i64,
}

impl Default for QTimer {
    fn default() -> Self {
        Self {
            single_shot: false,
            interval_ms: 0,
            active: false,
            elapsed_ms: 0,
        }
    }
}

impl QTimer {
    pub const fn new() -> Self {
        Self {
            single_shot: false,
            interval_ms: 0,
            active: false,
            elapsed_ms: 0,
        }
    }

    pub fn set_single_shot(&mut self, single_shot: bool) {
        self.single_shot = single_shot;
    }

    pub fn set_interval(&mut self, msec: i64) {
        self.interval_ms = msec.max(0);
    }

    pub const fn interval_ticks(&self) -> VlcTick {
        vlc_tick_from_ms(self.interval_ms)
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn start(&mut self, msec: i64) {
        self.interval_ms = msec.max(0);
        self.elapsed_ms = 0;
        self.active = true;
    }

    pub fn stop(&mut self) {
        self.active = false;
        self.elapsed_ms = 0;
    }

    /// Advances the timer deterministically by `delta_ms` and returns `true` if it fired.
    pub fn advance_ms(&mut self, delta_ms: i64) -> bool {
        if !self.active || delta_ms <= 0 {
            return false;
        }
        self.elapsed_ms = self.elapsed_ms.saturating_add(delta_ms);
        if self.elapsed_ms >= self.interval_ms {
            if self.single_shot {
                self.active = false;
                self.elapsed_ms = 0;
            } else if self.interval_ms > 0 {
                self.elapsed_ms %= self.interval_ms;
            } else {
                self.elapsed_ms = 0;
            }
            true
        } else {
            false
        }
    }
}

/// Pure-Rust representation of `EPGItem` forward-declared in `epg.hpp`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EpgItem {
    pub event_id: u16,
    pub start_sec: i64,
    pub duration_sec: u32,
    pub name: String,
    pub description: String,
    pub short_description: String,
    pub description_items: Vec<(String, String)>,
    pub rating: u8,
}

impl EpgItem {
    pub fn new(
        event_id: u16,
        start_sec: i64,
        duration_sec: u32,
        name: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        Self {
            event_id,
            start_sec,
            duration_sec,
            name: name.into(),
            description: description.into(),
            short_description: String::new(),
            description_items: Vec::new(),
            rating: 0,
        }
    }

    pub const fn end_sec(&self) -> i64 {
        self.start_sec.saturating_add(self.duration_sec as i64)
    }

    pub const fn duration_ticks(&self) -> VlcTick {
        vlc_tick_from_sec(self.duration_sec as i64)
    }

    pub const fn ends_before(&self, timestamp_sec: i64) -> bool {
        self.end_sec() < timestamp_sec
    }

    pub const fn plays_at(&self, timestamp_sec: i64) -> bool {
        self.start_sec <= timestamp_sec && timestamp_sec <= self.end_sec()
    }
}

/// Pure-Rust representation of `EPGWidget` forward-declared in `epg.hpp`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EpgWidget {
    pub items: Vec<EpgItem>,
    pub selected_index: Option<usize>,
    pub active_program: Option<i32>,
    pub zoom_level: i32,
    pub current_page: EpgViewPage,
    pub input_type_known: bool,
}

impl EpgWidget {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            selected_index: None,
            active_program: None,
            zoom_level: 1,
            current_page: EpgViewPage::NoEpgWidget,
            input_type_known: false,
        }
    }

    /// Clears displayed EPG items and resets view state (`EPGWidget::reset`).
    pub fn reset(&mut self) {
        self.items.clear();
        self.selected_index = None;
        self.current_page = EpgViewPage::NoEpgWidget;
        self.input_type_known = false;
    }

    /// Sets zoom level (`EPGWidget::setZoom`).
    pub fn set_zoom(&mut self, level: i32) {
        self.zoom_level = level.max(1);
    }

    /// Updates widget contents from media EPG items (`EPGWidget::updateEPG`).
    pub fn update_epg(&mut self, items: &[EpgItem]) {
        self.items = items.to_vec();
        self.selected_index = None;
        self.input_type_known = true;
        self.current_page = if self.items.is_empty() {
            EpgViewPage::NoEpgWidget
        } else {
            EpgViewPage::EpgViewWidget
        };
    }

    /// Selects an item by index, returning a reference if valid.
    pub fn select_item(&mut self, index: Option<usize>) -> Option<&EpgItem> {
        match index {
            Some(idx) if idx < self.items.len() => {
                self.selected_index = Some(idx);
                self.items.get(idx)
            }
            _ => {
                self.selected_index = None;
                None
            }
        }
    }

    /// Returns the currently selected `EpgItem`, if any.
    pub fn selected_item(&self) -> Option<&EpgItem> {
        self.selected_index.and_then(|idx| self.items.get(idx))
    }

    /// Emits program activation (`EPGWidget::programActivated`).
    pub fn activate_program(&mut self, program_id: i32) {
        self.active_program = Some(program_id);
    }
}

/// Base `QVLCFrame` state inherited by `EpgDialog`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QvlcFrame {
    pub window_title: String,
    pub visible: bool,
    pub geometry: WidgetGeometry,
}

impl QvlcFrame {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_window_title(&mut self, title: impl Into<String>) {
        self.window_title = title.into();
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn show(&mut self) {
        self.visible = true;
    }

    pub fn hide(&mut self) {
        self.visible = false;
    }

    pub fn close(&mut self) {
        self.hide();
    }

    pub fn cancel(&mut self) {
        self.hide();
    }

    pub fn toggle_visible(&mut self) {
        if self.visible {
            self.hide();
        } else {
            self.show();
        }
    }

    pub fn restore_widget_position(
        &mut self,
        intf: &QtIntf,
        name: &str,
        default_size: (u32, u32),
        default_pos: (i32, i32),
    ) -> bool {
        if let Some(saved) = intf.saved_positions.get(name) {
            self.geometry = *saved;
            true
        } else {
            self.geometry =
                WidgetGeometry::new(default_pos.0, default_pos.1, default_size.0, default_size.1);
            false
        }
    }

    pub fn save_widget_position(&self, intf: &mut QtIntf, name: &str) {
        intf.saved_positions.insert(name.to_string(), self.geometry);
    }
}

/// Pure-Rust port of `class EpgDialog : public QVLCFrame`.
///
/// Mirrors the protected widget members (`epg`, `description`, `title`, `timer`)
/// and lifecycle/slot methods declared in `modules/gui/qt/dialogs/epg/epg.hpp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpgDialog {
    /// Inherited `QVLCFrame` window state.
    pub frame: QvlcFrame,
    /// Borrowed/owned interface context (`qt_intf_t *p_intf`).
    pub intf: QtIntf,
    /// Protected `EPGWidget *epg` member.
    pub epg: EpgWidget,
    /// Protected `QTextEdit *description` member.
    pub description: QTextEdit,
    /// Protected `QLabel *title` member.
    pub title: QLabel,
    /// Protected `QTimer *timer` member.
    pub timer: QTimer,
    /// Count of completed `update_infos()` refreshes (for deterministic telemetry).
    pub update_count: u64,
}

impl EpgDialog {
    /// Constructs a new `EpgDialog` mirroring `EpgDialog::EpgDialog(qt_intf_t *)`.
    pub fn new(intf: QtIntf) -> Self {
        let mut frame = QvlcFrame::new();
        frame.set_window_title("Program Guide");
        frame.restore_widget_position(
            &intf,
            EPG_DIALOG_CONFIG_NAME,
            (EPG_DIALOG_DEFAULT_WIDTH, EPG_DIALOG_DEFAULT_HEIGHT),
            (0, 0),
        );

        let mut description = QTextEdit::new();
        description.set_read_only(true);
        description.set_auto_fill_background(true);
        description.set_fixed_height(EPG_DESCRIPTION_FIXED_HEIGHT);

        let mut title = QLabel::new("Title");
        title.set_word_wrap(true);

        let mut timer = QTimer::new();
        timer.set_single_shot(true);
        timer.set_interval(EPG_UPDATE_INTERVAL_MS);

        let mut dialog = Self {
            frame,
            intf,
            epg: EpgWidget::new(),
            description,
            title,
            timer,
            update_count: 0,
        };
        dialog.update_infos();
        dialog
    }

    /// Saves the dialog position into `intf` mirroring `EpgDialog::~EpgDialog()`.
    pub fn save_position(&mut self) {
        self.frame
            .save_widget_position(&mut self.intf, EPG_DIALOG_CONFIG_NAME);
    }

    /// Handles `void showEvent(QShowEvent *event) override`.
    pub fn show_event(&mut self, event: &mut QShowEvent) {
        self.frame.show();
        event.accept();
        self.schedule_update();
    }

    /// Slot `void scheduleUpdate()`: starts the 5-second single-shot timer if idle.
    pub fn schedule_update(&mut self) {
        if !self.timer.is_active() {
            self.timer.start(EPG_UPDATE_INTERVAL_MS);
        }
    }

    /// Slot `void inputChanged()`: resets EPG display and triggers `timeout()`.
    pub fn input_changed(&mut self) {
        self.epg.reset();
        self.title.clear();
        self.description.clear();
        self.timeout();
    }

    /// Slot `void updateInfos()`: pulls current media EPG from `intf` or resets on `NULL`.
    pub fn update_infos(&mut self) {
        let _ = self.update_infos_checked();
    }

    /// Checked variant of `update_infos()` returning `VlcError::NoObj` when no media is held.
    pub fn update_infos_checked(&mut self) -> VlcResult<usize> {
        self.update_count = self.update_count.saturating_add(1);
        if self.intf.current_media_id.is_some() {
            let items = self.intf.media_epg_items.clone();
            let count = items.len();
            self.epg.update_epg(&items);
            Ok(count)
        } else {
            self.epg.reset();
            Err(VlcError::NoObj)
        }
    }

    /// Slot `void timeout()`: defers if hidden, otherwise refreshes infos.
    pub fn timeout(&mut self) {
        if !self.frame.is_visible() {
            self.schedule_update();
        } else {
            self.update_infos();
        }
    }

    /// Advances the internal `QTimer` deterministically and dispatches `timeout()` if fired.
    pub fn advance_timer(&mut self, delta_ms: i64) -> bool {
        if self.timer.advance_ms(delta_ms) {
            self.timeout();
            true
        } else {
            false
        }
    }

    /// Advances the internal `QTimer` using `VlcTick` units.
    pub fn advance_timer_ticks(&mut self, delta_ticks: VlcTick) -> bool {
        self.advance_timer(ms_from_vlc_tick(delta_ticks))
    }

    /// Slot `void displayEvent(EPGItem *)`: renders title and description for an EPG event.
    pub fn display_event(&mut self, epg_item: Option<&EpgItem>) {
        let Some(item) = epg_item else {
            self.title.clear();
            self.description.clear();
            return;
        };

        let start_str = format_utc_hh_mm(item.start_sec);
        let end_str = format_utc_hh_mm(item.end_sec());
        let rating_suffix = if item.rating > 0 {
            format!(" ({}+ rated)", item.rating)
        } else {
            String::new()
        };

        self.title.set_text(format!(
            "{start_str} - {end_str} : {}{rating_suffix}",
            item.name
        ));

        self.description.set_text(&item.description);
        for (key, value) in &item.description_items {
            self.description
                .append(&format!("\n<b>{key}:</b> {value}"));
        }
        self.description.set_vertical_scroll(0);
    }

    /// Selects an item by index in `epg` and updates the displayed event details.
    pub fn select_and_display(&mut self, index: Option<usize>) {
        let selected = self.epg.select_item(index).cloned();
        self.display_event(selected.as_ref());
    }
}

impl Drop for EpgDialog {
    fn drop(&mut self) {
        self.save_position();
    }
}

impl fmt::Display for EpgDialog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "EpgDialog(title={:?}, visible={}, items={})",
            self.frame.window_title,
            self.frame.is_visible(),
            self.epg.items.len()
        )
    }
}

/// Formats a Unix timestamp in seconds as `HH:MM` (UTC time-of-day).
fn format_utc_hh_mm(unix_sec: i64) -> String {
    let sec_of_day = unix_sec.rem_euclid(86_400);
    let hours = sec_of_day / 3_600;
    let minutes = (sec_of_day % 3_600) / 60;
    format!("{hours:02}:{minutes:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_initial_construction() {
        assert_eq!(QVLC_EPG_DIALOG_H_, 1);
        assert_eq!(EPG_UPDATE_INTERVAL_MS, 5_000);
        assert_eq!(EPG_UPDATE_INTERVAL_TICKS, vlc_tick_from_ms(5_000));

        let intf = QtIntf::new();
        let dialog = EpgDialog::new(intf);

        assert_eq!(dialog.frame.window_title, "Program Guide");
        assert_eq!(dialog.frame.geometry.width, EPG_DIALOG_DEFAULT_WIDTH);
        assert_eq!(dialog.frame.geometry.height, EPG_DIALOG_DEFAULT_HEIGHT);
        assert!(dialog.description.read_only);
        assert_eq!(
            dialog.description.fixed_height,
            Some(EPG_DESCRIPTION_FIXED_HEIGHT)
        );
        assert!(dialog.title.word_wrap);
        assert_eq!(dialog.title.text(), "Title");
        assert!(dialog.timer.single_shot);
        assert_eq!(dialog.timer.interval_ms, 5_000);
        assert_eq!(dialog.timer.interval_ticks(), EPG_UPDATE_INTERVAL_TICKS);
        assert!(!dialog.timer.is_active());
        assert_eq!(dialog.update_count, 1);
    }

    #[test]
    fn show_schedule_timeout_and_input_changed_transitions() {
        let mut intf = QtIntf::new();
        intf.set_current_media(
            "dvb://channel-1",
            vec![EpgItem::new(101, 3_600, 1_800, "News", "Evening bulletin")],
        );

        let mut dialog = EpgDialog::new(intf);
        assert_eq!(dialog.epg.items.len(), 1);
        assert_eq!(dialog.epg.current_page, EpgViewPage::EpgViewWidget);

        // When hidden, timeout() reschedules the single-shot timer instead of refreshing.
        let prev_updates = dialog.update_count;
        dialog.timeout();
        assert_eq!(dialog.update_count, prev_updates);
        assert!(dialog.timer.is_active());

        // Advancing before 5000ms does not fire.
        assert!(!dialog.advance_timer(4_999));
        assert!(dialog.timer.is_active());

        // Show dialog via showEvent; scheduleUpdate keeps active timer running.
        let mut ev = QShowEvent::new(false);
        dialog.show_event(&mut ev);
        assert!(ev.accepted);
        assert!(dialog.frame.is_visible());

        // Advancing remaining 1ms while visible fires timeout() -> update_infos().
        assert!(dialog.advance_timer(1));
        assert!(!dialog.timer.is_active());
        assert_eq!(dialog.update_count, prev_updates + 1);

        // inputChanged() resets EPG and immediately runs timeout() -> update_infos().
        dialog.epg.select_item(Some(0));
        dialog.input_changed();
        assert_eq!(dialog.epg.selected_index, None);
        assert_eq!(dialog.update_count, prev_updates + 2);
    }

    #[test]
    fn display_event_formats_and_clears() {
        let mut dialog = EpgDialog::new(QtIntf::new());
        let mut item = EpgItem::new(
            42,
            9 * 3_600 + 30 * 60,
            2_700,
            "Documentary",
            "Deep sea exploration.",
        );
        item.rating = 12;
        item.description_items
            .push(("Genre".to_string(), "Science".to_string()));

        dialog.description.set_vertical_scroll(120);
        dialog.display_event(Some(&item));

        assert_eq!(
            dialog.title.text(),
            "09:30 - 10:15 : Documentary (12+ rated)"
        );
        assert_eq!(
            dialog.description.text(),
            "Deep sea exploration.\n<b>Genre:</b> Science"
        );
        assert_eq!(dialog.description.scroll_value, 0);

        dialog.display_event(None);
        assert_eq!(dialog.title.text(), "");
        assert_eq!(dialog.description.text(), "");
    }

    #[test]
    fn position_save_and_restore_and_checked_error() {
        let mut intf = QtIntf::new();
        intf.saved_positions.insert(
            EPG_DIALOG_CONFIG_NAME.to_string(),
            WidgetGeometry::new(120, 80, 800, 600),
        );

        let mut dialog = EpgDialog::new(intf);
        assert_eq!(
            dialog.frame.geometry,
            WidgetGeometry::new(120, 80, 800, 600)
        );
        assert_eq!(dialog.update_infos_checked(), Err(VlcError::NoObj));

        dialog.frame.geometry = WidgetGeometry::new(200, 150, 900, 700);
        dialog.save_position();
        assert_eq!(
            dialog.intf.saved_positions.get(EPG_DIALOG_CONFIG_NAME),
            Some(&WidgetGeometry::new(200, 150, 900, 700))
        );
    }
}
