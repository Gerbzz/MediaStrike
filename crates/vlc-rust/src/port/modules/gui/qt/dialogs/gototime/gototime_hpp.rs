//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/gototime/gototime.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/dialogs/gototime/gototime.hpp`
//! - Copyright (C) 2007 the VideoLAN team
//! - Authors: Jean-Baptiste Kempf <jb (at) videolan.org>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   MediaStrike `vlc-rust` crate license (LGPL-2.1-or-later).

use std::fmt;

use crate::prelude::*;

/// Upstream C++ header guard (`QVLC_GOTOTIME_DIALOG_H_`).
pub const QVLC_GOTOTIME_DIALOG_H_: i32 = 1;

/// Default display format used by `QTimeEdit` in `GotoTimeDialog`.
pub const GOTOTIME_DISPLAY_FORMAT: &str = "HH'H':mm'm':ss's'";

/// Window role identifier for the Go-to-Time dialog.
pub const GOTOTIME_WINDOW_ROLE: &str = "vlc-goto-time";

/// Persistent widget-geometry settings key for `GotoTimeDialog`.
pub const GOTOTIME_SETTINGS_KEY: &str = "gototimedialog";

/// Number of seconds in a 24-hour clock day.
pub const SECONDS_PER_DAY: i64 = 86_400;

/// Number of milliseconds in a 24-hour clock day.
pub const MSECS_PER_DAY: i32 = 86_400_000;

/// Saved position and size of a floating Qt dialog (`QVLCTools`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WidgetPosition {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Minimal pure-Rust model of VLC's Qt interface handle (`qt_intf_t`) and
/// player controller state (`THEMIM`) needed by `GotoTimeDialog`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QtIntf {
    pub has_input: bool,
    pub is_started: bool,
    pub is_seekable: bool,
    pub current_time: VlcTick,
    pub last_seek_time: Option<VlcTick>,
    pub saved_position: Option<WidgetPosition>,
}

/// Upstream C-style alias matching `qt_intf_t *` in `gototime.hpp`.
#[allow(non_camel_case_types)]
pub type qt_intf_t = QtIntf;

impl QtIntf {
    /// Creates a new Qt interface state with no active input.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` when playback is started and the current media is seekable.
    pub fn is_seek_available(&self) -> bool {
        self.is_started && self.is_seekable
    }

    /// Records a seek request issued by `GotoTimeDialog::accept`.
    pub fn set_time(&mut self, time: VlcTick) {
        self.current_time = time;
        self.last_seek_time = Some(time);
    }
}

/// Pure-Rust representation of `QTime` (24-hour wall/media time without date).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct QTime {
    hour: u8,
    minute: u8,
    second: u8,
    msec: u16,
}

impl QTime {
    /// Midnight / zero media offset (`00:00:00.000`).
    pub const ZERO: Self = Self {
        hour: 0,
        minute: 0,
        second: 0,
        msec: 0,
    };

    /// Constructs a validated `QTime` from `(hour, minute, second, msec)`.
    pub const fn new(hour: u8, minute: u8, second: u8, msec: u16) -> Option<Self> {
        if hour < 24 && minute < 60 && second < 60 && msec < 1_000 {
            Some(Self {
                hour,
                minute,
                second,
                msec,
            })
        } else {
            None
        }
    }

    /// Constructs a validated `QTime` from `(hour, minute, second)` with zero milliseconds.
    pub const fn from_hms(hour: u8, minute: u8, second: u8) -> Option<Self> {
        Self::new(hour, minute, second, 0)
    }

    pub const fn hour(self) -> u8 {
        self.hour
    }

    pub const fn minute(self) -> u8 {
        self.minute
    }

    pub const fn second(self) -> u8 {
        self.second
    }

    pub const fn msec(self) -> u16 {
        self.msec
    }

    pub const fn is_valid(self) -> bool {
        self.hour < 24 && self.minute < 60 && self.second < 60 && self.msec < 1_000
    }

    /// Milliseconds elapsed since `00:00:00.000`.
    pub const fn msecs_since_start_of_day(self) -> i32 {
        ((self.hour as i32) * 3_600 + (self.minute as i32) * 60 + (self.second as i32)) * 1_000
            + (self.msec as i32)
    }

    /// Signed millisecond difference from `self` to `other` (`QTime::msecsTo`).
    pub const fn msecs_to(self, other: Self) -> i32 {
        other.msecs_since_start_of_day() - self.msecs_since_start_of_day()
    }

    /// Returns a `QTime` shifted by `secs` seconds, wrapping modulo 24 hours.
    pub fn add_secs(self, secs: i64) -> Self {
        let base_secs =
            (self.hour as i64) * 3_600 + (self.minute as i64) * 60 + (self.second as i64);
        let secs_mod = secs.rem_euclid(SECONDS_PER_DAY);
        let wrapped = (base_secs + secs_mod).rem_euclid(SECONDS_PER_DAY);
        Self {
            hour: (wrapped / 3_600) as u8,
            minute: ((wrapped % 3_600) / 60) as u8,
            second: (wrapped % 60) as u8,
            msec: self.msec,
        }
    }

    /// Converts this `QTime` offset into a `VlcTick` (microseconds).
    pub const fn to_vlc_tick(self) -> VlcTick {
        vlc_tick_from_ms(self.msecs_since_start_of_day() as i64)
    }
}

impl fmt::Display for QTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:02}H:{:02}m:{:02}s",
            self.hour, self.minute, self.second
        )
    }
}

/// Pure-Rust representation of Qt's `QTimeEdit` widget referenced in `gototime.hpp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QTimeEdit {
    time: QTime,
    display_format: String,
}

impl Default for QTimeEdit {
    fn default() -> Self {
        Self::new()
    }
}

impl QTimeEdit {
    /// Creates a `QTimeEdit` initialized to `00H:00m:00s`.
    pub fn new() -> Self {
        Self {
            time: QTime::ZERO,
            display_format: GOTOTIME_DISPLAY_FORMAT.to_string(),
        }
    }

    /// Returns the currently displayed `QTime`.
    pub fn time(&self) -> QTime {
        self.time
    }

    /// Updates the displayed `QTime`.
    pub fn set_time(&mut self, time: QTime) {
        self.time = time;
    }

    /// Returns the configured Qt time display format string.
    pub fn display_format(&self) -> &str {
        &self.display_format
    }

    /// Updates the Qt time display format string.
    pub fn set_display_format(&mut self, format: impl Into<String>) {
        self.display_format = format.into();
    }
}

/// Dialog completion status corresponding to `QDialog::DialogCode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DialogResult {
    #[default]
    Pending,
    Accepted,
    Rejected,
}

/// Pure-Rust port of `GotoTimeDialog` (`QVLCDialog` subclass in `gototime.hpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GotoTimeDialog {
    p_intf: QtIntf,
    visible: bool,
    active: bool,
    result: DialogResult,
    window_title: String,
    window_role: String,
    position: WidgetPosition,
    time_edit: Option<QTimeEdit>,
}

impl GotoTimeDialog {
    /// Constructs a new `GotoTimeDialog` bound to `p_intf` (`GotoTimeDialog(qt_intf_t *)`).
    pub fn new(p_intf: QtIntf) -> Self {
        let restored_pos = p_intf.saved_position.unwrap_or_default();
        Self {
            p_intf,
            visible: false,
            active: false,
            result: DialogResult::Pending,
            window_title: "Go to Time".to_string(),
            window_role: GOTOTIME_WINDOW_ROLE.to_string(),
            position: restored_pos,
            time_edit: Some(QTimeEdit::new()),
        }
    }

    /// Returns whether the dialog is currently visible (`QWidget::isVisible`).
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Returns whether the dialog window is currently active (`activateWindow`).
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Returns the current `DialogResult`.
    pub fn result(&self) -> DialogResult {
        self.result
    }

    /// Returns whether the "Go" button is enabled (`isStarted() && isSeekable()`).
    pub fn is_goto_enabled(&self) -> bool {
        self.p_intf.is_seek_available()
    }

    /// Returns a reference to the underlying `QtIntf` state.
    pub fn intf(&self) -> &QtIntf {
        &self.p_intf
    }

    /// Returns a mutable reference to the underlying `QtIntf` state.
    pub fn intf_mut(&mut self) -> &mut QtIntf {
        &mut self.p_intf
    }

    /// Returns a reference to the inner `QTimeEdit` if initialized.
    pub fn time_edit(&self) -> Option<&QTimeEdit> {
        self.time_edit.as_ref()
    }

    /// Returns a mutable reference to the inner `QTimeEdit` if initialized.
    pub fn time_edit_mut(&mut self) -> Option<&mut QTimeEdit> {
        self.time_edit.as_mut()
    }

    /// Returns the dialog's window title.
    pub fn window_title(&self) -> &str {
        &self.window_title
    }

    /// Returns the dialog's window role.
    pub fn window_role(&self) -> &str {
        &self.window_role
    }

    /// Returns the current dialog widget position/geometry.
    pub fn position(&self) -> WidgetPosition {
        self.position
    }

    /// Sets the dialog widget position/geometry.
    pub fn set_position(&mut self, position: WidgetPosition) {
        self.position = position;
    }

    /// Toggles visibility of the Go-to-Time dialog (`GotoTimeDialog::toggleVisible`).
    ///
    /// Resets the time editor to `00:00:00`; when opening with an active input,
    /// populates the editor with the current playback time in whole seconds,
    /// then toggles visibility and activates the window if now visible.
    pub fn toggle_visible(&mut self) {
        self.reset();
        if !self.is_visible() && self.p_intf.has_input {
            let secs = sec_from_vlc_tick(self.p_intf.current_time);
            if let Some(edit) = self.time_edit.as_mut() {
                let updated = edit.time().add_secs(secs);
                edit.set_time(updated);
            }
        }
        self.visible = !self.visible;
        self.active = self.visible;
    }

    /// Accepts the dialog and seeks to the entered time (`GotoTimeDialog::accept`).
    ///
    /// Returns `Err(VlcError::Unsupported(_))` if playback is not started or
    /// not seekable (matching the early return in upstream `gototime.cpp`).
    pub fn accept(&mut self) -> VlcResult<VlcTick> {
        if !self.p_intf.is_started || !self.p_intf.is_seekable {
            return Err(VlcError::Unsupported(
                "cannot seek: playback is not started or not seekable".to_string(),
            ));
        }

        let msecs = self
            .time_edit
            .as_ref()
            .map_or(0, |edit| QTime::ZERO.msecs_to(edit.time()));
        let target_tick = vlc_tick_from_ms(msecs as i64);
        self.p_intf.set_time(target_tick);

        self.result = DialogResult::Accepted;
        self.visible = false;
        self.active = false;
        Ok(target_tick)
    }

    /// Rejects and closes the dialog after resetting the time editor (`GotoTimeDialog::reject`).
    pub fn reject(&mut self) {
        self.reset();
        self.result = DialogResult::Rejected;
        self.visible = false;
        self.active = false;
    }

    /// Resets the `QTimeEdit` back to `00:00:00` (`private slots: void reset()`).
    fn reset(&mut self) {
        if let Some(edit) = self.time_edit.as_mut() {
            edit.set_time(QTime::ZERO);
        }
    }
}

impl Drop for GotoTimeDialog {
    fn drop(&mut self) {
        self.p_intf.saved_position = Some(self.position);
        self.time_edit = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_visible_populates_current_time_and_hides_on_second_toggle() {
        let mut intf = QtIntf::new();
        intf.has_input = true;
        intf.current_time = vlc_tick_from_sec(3_665); // 01:01:05

        let mut dialog = GotoTimeDialog::new(intf);
        assert!(!dialog.is_visible());
        assert_eq!(dialog.time_edit().unwrap().time(), QTime::ZERO);

        dialog.toggle_visible();
        assert!(dialog.is_visible());
        assert!(dialog.is_active());
        assert_eq!(
            dialog.time_edit().unwrap().time(),
            QTime::from_hms(1, 1, 5).unwrap()
        );

        dialog.toggle_visible();
        assert!(!dialog.is_visible());
        assert!(!dialog.is_active());
        assert_eq!(dialog.time_edit().unwrap().time(), QTime::ZERO);
    }

    #[test]
    fn accept_seeks_when_started_and_seekable() {
        let mut intf = QtIntf::new();
        intf.is_started = true;
        intf.is_seekable = true;

        let mut dialog = GotoTimeDialog::new(intf);
        dialog.toggle_visible();
        dialog
            .time_edit_mut()
            .unwrap()
            .set_time(QTime::from_hms(0, 2, 30).unwrap());

        let target = dialog.accept().expect("seek should succeed");
        assert_eq!(target, vlc_tick_from_ms(150_000));
        assert_eq!(dialog.intf().last_seek_time, Some(vlc_tick_from_ms(150_000)));
        assert_eq!(dialog.result(), DialogResult::Accepted);
        assert!(!dialog.is_visible());
    }

    #[test]
    fn accept_fails_when_not_seekable_or_not_started() {
        let mut intf = QtIntf::new();
        intf.is_started = true;
        intf.is_seekable = false;

        let mut dialog = GotoTimeDialog::new(intf);
        dialog.toggle_visible();
        let err = dialog.accept().unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
        assert_eq!(dialog.intf().last_seek_time, None);
        assert!(dialog.is_visible());
    }

    #[test]
    fn reject_resets_time_edit_and_closes_dialog() {
        let mut intf = QtIntf::new();
        intf.has_input = true;
        intf.current_time = vlc_tick_from_sec(120);

        let mut dialog = GotoTimeDialog::new(intf);
        dialog.toggle_visible();
        assert_eq!(
            dialog.time_edit().unwrap().time(),
            QTime::from_hms(0, 2, 0).unwrap()
        );

        dialog.reject();
        assert_eq!(dialog.time_edit().unwrap().time(), QTime::ZERO);
        assert_eq!(dialog.result(), DialogResult::Rejected);
        assert!(!dialog.is_visible());
        assert!(!dialog.is_active());
    }

    #[test]
    fn qtime_wraps_day_bounds_and_displays_expected_format() {
        let t = QTime::from_hms(23, 59, 50).unwrap().add_secs(20);
        assert_eq!(t, QTime::from_hms(0, 0, 10).unwrap());
        assert_eq!(t.to_string(), "00H:00m:10s");
        assert_eq!(QTime::ZERO.add_secs(-5), QTime::from_hms(23, 59, 55).unwrap());
    }
}
