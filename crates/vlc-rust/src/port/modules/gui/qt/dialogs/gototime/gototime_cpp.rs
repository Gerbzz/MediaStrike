//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/gototime/gototime.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/dialogs/gototime/gototime.cpp` (and `gototime.hpp`)
//! - Copyright (C) 2007 the VideoLAN team (Jean-Baptiste Kempf)
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later core)
//!
//! Implements the "Go to Time" dialog state machine, `HH'H':mm'm':ss's'` time
//! formatting/parsing, availability synchronization with `PlayerController`
//! (`THEMIM`), visibility toggling, accept/reject/reset slots, and widget
//! position persistence (`"gototimedialog"`).

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Upstream window title (`qtr("Go to Time")`).
pub const GOTOTIME_WINDOW_TITLE: &str = "Go to Time";

/// Upstream Qt window role (`setWindowRole("vlc-goto-time")`).
pub const GOTOTIME_WINDOW_ROLE: &str = "vlc-goto-time";

/// Settings group key used with `QVLCTools::restoreWidgetPosition` / `saveWidgetPosition`.
pub const GOTOTIME_SETTINGS_KEY: &str = "gototimedialog";

/// Upstream `QTimeEdit` display format (`"HH'H':mm'm':ss's'"`).
pub const GOTOTIME_DISPLAY_FORMAT: &str = "HH'H':mm'm':ss's'";

/// Upstream reset button icon resource path (`":/menu/update.svg"`).
pub const GOTOTIME_RESET_ICON: &str = ":/menu/update.svg";

/// Upstream accept button text (`qtr("&Go")`).
pub const GOTOTIME_GOTO_LABEL: &str = "&Go";

/// Upstream reject button text (`qtr("&Cancel")`).
pub const GOTOTIME_CANCEL_LABEL: &str = "&Cancel";

/// Upstream intro label text (`qtr("Go to time") + ":"`).
pub const GOTOTIME_INTRO_LABEL: &str = "Go to time:";

/// Upstream reset button tooltip (`qtr("Reset")`).
pub const GOTOTIME_RESET_TOOLTIP: &str = "Reset";

/// Number of seconds in a 24-hour `QTime` cycle.
pub const SECS_PER_DAY: i64 = 86_400;

/// Number of milliseconds in a 24-hour `QTime` cycle.
pub const MSECS_PER_DAY: i64 = 86_400_000;

/// Qt window flag subset used by `GotoTimeDialog`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowFlag {
    #[default]
    Tool,
}

/// Qt layout size constraint used by `GotoTimeDialog`'s `QGridLayout`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LayoutSizeConstraint {
    #[default]
    SetFixedSize,
}

/// Qt alignment flags used by `QLabel` and `QTimeEdit`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Alignment {
    Center,
    Right,
}

/// Qt size policy values used by `QTimeEdit`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SizePolicy {
    Expanding,
    Minimum,
}

/// Qt `QDialogButtonBox::ButtonRole` values used by the dialog buttons.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ButtonRole {
    AcceptRole,
    RejectRole,
}

/// Grid cell coordinates inside the dialog's `QGridLayout`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct GridPlacement {
    pub row: usize,
    pub col: usize,
    pub row_span: usize,
    pub col_span: usize,
}

/// Structural descriptor of the widgets created in `GotoTimeDialog::GotoTimeDialog`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GotoTimeUiSpec {
    pub window_title: &'static str,
    pub window_role: &'static str,
    pub window_flag: WindowFlag,
    pub size_constraint: LayoutSizeConstraint,
    pub intro_label: &'static str,
    pub intro_word_wrap: bool,
    pub intro_alignment: Alignment,
    pub intro_grid: GridPlacement,
    pub time_display_format: &'static str,
    pub time_alignment: Alignment,
    pub time_h_policy: SizePolicy,
    pub time_v_policy: SizePolicy,
    pub time_grid: GridPlacement,
    pub reset_icon: &'static str,
    pub reset_tooltip: &'static str,
    pub reset_grid: GridPlacement,
    pub goto_label: &'static str,
    pub goto_role: ButtonRole,
    pub goto_is_default: bool,
    pub cancel_label: &'static str,
    pub cancel_role: ButtonRole,
    pub button_box_grid: GridPlacement,
}

impl Default for GotoTimeUiSpec {
    fn default() -> Self {
        Self {
            window_title: GOTOTIME_WINDOW_TITLE,
            window_role: GOTOTIME_WINDOW_ROLE,
            window_flag: WindowFlag::Tool,
            size_constraint: LayoutSizeConstraint::SetFixedSize,
            intro_label: GOTOTIME_INTRO_LABEL,
            intro_word_wrap: true,
            intro_alignment: Alignment::Center,
            intro_grid: GridPlacement {
                row: 0,
                col: 0,
                row_span: 1,
                col_span: 1,
            },
            time_display_format: GOTOTIME_DISPLAY_FORMAT,
            time_alignment: Alignment::Right,
            time_h_policy: SizePolicy::Expanding,
            time_v_policy: SizePolicy::Minimum,
            time_grid: GridPlacement {
                row: 0,
                col: 1,
                row_span: 1,
                col_span: 1,
            },
            reset_icon: GOTOTIME_RESET_ICON,
            reset_tooltip: GOTOTIME_RESET_TOOLTIP,
            reset_grid: GridPlacement {
                row: 0,
                col: 2,
                row_span: 1,
                col_span: 1,
            },
            goto_label: GOTOTIME_GOTO_LABEL,
            goto_role: ButtonRole::AcceptRole,
            goto_is_default: true,
            cancel_label: GOTOTIME_CANCEL_LABEL,
            cancel_role: ButtonRole::RejectRole,
            button_box_grid: GridPlacement {
                row: 1,
                col: 0,
                row_span: 1,
                col_span: 3,
            },
        }
    }
}

/// 24-hour wall-clock time mirroring `QTime` semantics used by `QTimeEdit`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct DialogTime {
    hour: u8,
    minute: u8,
    second: u8,
    msec: u16,
}

impl DialogTime {
    /// `QTime(0, 0, 0)`.
    pub const ZERO: Self = Self {
        hour: 0,
        minute: 0,
        second: 0,
        msec: 0,
    };

    /// Constructs a validated `DialogTime` with hour (`0..=23`), minute (`0..=59`),
    /// second (`0..=59`), and millisecond (`0..=999`).
    pub fn new(hour: u8, minute: u8, second: u8, msec: u16) -> VlcResult<Self> {
        if hour > 23 {
            return Err(VlcError::InvalidArg(format!("hour out of range: {hour}")));
        }
        if minute > 59 {
            return Err(VlcError::InvalidArg(format!(
                "minute out of range: {minute}"
            )));
        }
        if second > 59 {
            return Err(VlcError::InvalidArg(format!(
                "second out of range: {second}"
            )));
        }
        if msec > 999 {
            return Err(VlcError::InvalidArg(format!("msec out of range: {msec}")));
        }
        Ok(Self {
            hour,
            minute,
            second,
            msec,
        })
    }

    /// Constructs a validated `DialogTime` with zero milliseconds.
    pub fn from_hms(hour: u8, minute: u8, second: u8) -> VlcResult<Self> {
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

    /// Returns milliseconds since `00:00:00.000`.
    pub const fn to_msecs_since_start_of_day(self) -> i64 {
        (self.hour as i64) * 3_600_000
            + (self.minute as i64) * 60_000
            + (self.second as i64) * 1_000
            + (self.msec as i64)
    }

    /// Mirrors `QTime::msecsTo(other)` (`other - self` in milliseconds).
    pub const fn msecs_to(self, other: Self) -> i64 {
        other.to_msecs_since_start_of_day() - self.to_msecs_since_start_of_day()
    }

    /// Mirrors `QTime::addSecs(secs)` wrapping modulo 24 hours (`SECS_PER_DAY`).
    pub fn add_secs(self, secs: i64) -> Self {
        let delta_ms = (secs.rem_euclid(SECS_PER_DAY)) * 1_000;
        self.add_msecs(delta_ms)
    }

    /// Mirrors `QTime::addMSecs(ms)` wrapping modulo 24 hours (`MSECS_PER_DAY`).
    pub fn add_msecs(self, msecs: i64) -> Self {
        let total = (self.to_msecs_since_start_of_day() + msecs).rem_euclid(MSECS_PER_DAY);
        let hour = (total / 3_600_000) as u8;
        let minute = ((total / 60_000) % 60) as u8;
        let second = ((total / 1_000) % 60) as u8;
        let msec = (total % 1_000) as u16;
        Self {
            hour,
            minute,
            second,
            msec,
        }
    }

    /// Formats the time according to `GOTOTIME_DISPLAY_FORMAT` (`"HH'H':mm'm':ss's'"`).
    pub fn format_vlc_hms(self) -> String {
        format!("{:02}H:{:02}m:{:02}s", self.hour, self.minute, self.second)
    }

    /// Parses a string formatted as `"HH'H':mm'm':ss's'"` (or `"HH:mm:ss"`).
    pub fn parse_vlc_hms(input: &str) -> VlcResult<Self> {
        let trimmed = input.trim();
        let parts: Vec<&str> = trimmed.split(':').collect();
        if parts.len() != 3 {
            return Err(VlcError::InvalidArg(format!(
                "expected HH'H':mm'm':ss's' or HH:mm:ss, got {trimmed:?}"
            )));
        }

        let parse_unit = |part: &str, suffix: char| -> VlcResult<u8> {
            let digits = part.strip_suffix(suffix).unwrap_or(part);
            digits
                .parse::<u8>()
                .map_err(|_| VlcError::InvalidArg(format!("invalid time component: {part:?}")))
        };

        let hour = parse_unit(parts[0], 'H')?;
        let minute = parse_unit(parts[1], 'm')?;
        let second = parse_unit(parts[2], 's')?;
        Self::from_hms(hour, minute, second)
    }
}

impl fmt::Display for DialogTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.format_vlc_hms())
    }
}

/// Converts a VLC media timestamp (`VLCTime` tick) to truncated integer seconds,
/// matching `VLCTime::toSeconds()` in `modules/gui/qt/util/vlctick.cpp`.
pub const fn vlc_time_to_seconds(tick: VlcTick) -> i64 {
    if tick == VLC_TICK_INVALID {
        0
    } else {
        sec_from_vlc_tick(tick.saturating_sub(VLC_TICK_0))
    }
}

/// Result status produced by `accept()` / `reject()` (`QDialog::DialogCode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DialogCode {
    Rejected,
    Accepted,
}

/// Saved window geometry used by `QVLCTools::restoreWidgetPosition` / `saveWidgetPosition`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WidgetGeometry {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Persistence interface for `QVLCTools::restoreWidgetPosition` / `saveWidgetPosition`.
pub trait WidgetPositionStore {
    fn restore_widget_position(&self, key: &str) -> Option<WidgetGeometry>;
    fn save_widget_position(&mut self, key: &str, geometry: WidgetGeometry);
}

/// In-memory `WidgetPositionStore` implementation suitable for headless/UI tests.
#[derive(Debug, Clone, Default)]
pub struct InMemoryWidgetPositionStore {
    entries: HashMap<String, WidgetGeometry>,
}

impl InMemoryWidgetPositionStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl WidgetPositionStore for InMemoryWidgetPositionStore {
    fn restore_widget_position(&self, key: &str) -> Option<WidgetGeometry> {
        self.entries.get(key).copied()
    }

    fn save_widget_position(&mut self, key: &str, geometry: WidgetGeometry) {
        self.entries.insert(key.to_string(), geometry);
    }
}

/// Abstraction over `PlayerController` (`THEMIM`) methods used by `GotoTimeDialog`.
pub trait GotoTimePlayer {
    /// `THEMIM->isStarted()`
    fn is_started(&self) -> bool;

    /// `THEMIM->isSeekable()`
    fn is_seekable(&self) -> bool;

    /// `THEMIM->hasInput()`
    fn has_input(&self) -> bool;

    /// `THEMIM->getTime()`
    fn get_time(&self) -> VlcTick;

    /// `THEMIM->setTime(VLC_TICK_FROM_MS(i_time))`
    fn set_time(&mut self, time: VlcTick);
}

/// Pure-Rust state machine porting `GotoTimeDialog` from
/// `modules/gui/qt/dialogs/gototime/gototime.cpp`.
#[derive(Debug, Clone, PartialEq)]
pub struct GotoTimeDialog {
    ui_spec: GotoTimeUiSpec,
    time_edit: DialogTime,
    goto_enabled: bool,
    visible: bool,
    active: bool,
    last_code: Option<DialogCode>,
    geometry: Option<WidgetGeometry>,
}

impl GotoTimeDialog {
    /// Constructs a `GotoTimeDialog`, mirroring `GotoTimeDialog::GotoTimeDialog`:
    /// initializes layout metadata, evaluates `gotoButton` availability, and
    /// restores widget geometry under `GOTOTIME_SETTINGS_KEY` (`"gototimedialog"`).
    pub fn new(
        player: &dyn GotoTimePlayer,
        position_store: Option<&dyn WidgetPositionStore>,
    ) -> Self {
        let geometry = position_store.and_then(|s| s.restore_widget_position(GOTOTIME_SETTINGS_KEY));
        let mut dialog = Self {
            ui_spec: GotoTimeUiSpec::default(),
            time_edit: DialogTime::ZERO,
            goto_enabled: false,
            visible: false,
            active: false,
            last_code: None,
            geometry,
        };
        dialog.update_availability(player);
        dialog
    }

    /// Saves the dialog's current widget geometry under `GOTOTIME_SETTINGS_KEY`
    /// (`"gototimedialog"`), mirroring `GotoTimeDialog::~GotoTimeDialog`.
    pub fn save_position(&self, position_store: &mut dyn WidgetPositionStore) {
        if let Some(geometry) = self.geometry {
            position_store.save_widget_position(GOTOTIME_SETTINGS_KEY, geometry);
        }
    }

    /// Updates `gotoButton->setEnabled(THEMIM->isStarted() && THEMIM->isSeekable())`.
    pub fn update_availability(&mut self, player: &dyn GotoTimePlayer) {
        self.goto_enabled = player.is_started() && player.is_seekable();
    }

    /// Slot handler for `PlayerController::playingStateChanged`.
    pub fn on_playing_state_changed(&mut self, player: &dyn GotoTimePlayer) {
        self.update_availability(player);
    }

    /// Slot handler for `PlayerController::seekableChanged`.
    pub fn on_seekable_changed(&mut self, player: &dyn GotoTimePlayer) {
        self.update_availability(player);
    }

    /// Mirrors `GotoTimeDialog::toggleVisible()`.
    ///
    /// Resets `timeEdit`, populates it from `THEMIM->getTime()` when opening with
    /// an active input, toggles visibility, and activates the window if visible.
    pub fn toggle_visible(&mut self, player: &dyn GotoTimePlayer) {
        self.reset();
        if !self.visible && player.has_input() {
            let secs = vlc_time_to_seconds(player.get_time());
            self.time_edit = self.time_edit.add_secs(secs);
        }
        self.visible = !self.visible;
        if self.visible {
            self.active = true;
            self.last_code = None;
        } else {
            self.active = false;
        }
    }

    /// Mirrors `GotoTimeDialog::reject()`.
    pub fn reject(&mut self) {
        self.reset();
        self.visible = false;
        self.active = false;
        self.last_code = Some(DialogCode::Rejected);
    }

    /// Mirrors `GotoTimeDialog::accept()`.
    ///
    /// If the player is not started or not seekable, returns `false` without
    /// seeking or closing the dialog (matching the early `return;` in C++).
    /// Otherwise seeks the player to `VLC_TICK_FROM_MS(i_time)` and accepts.
    pub fn accept(&mut self, player: &mut dyn GotoTimePlayer) -> bool {
        if !player.is_started() || !player.is_seekable() {
            return false;
        }

        let i_time = DialogTime::ZERO.msecs_to(self.time_edit);
        player.set_time(vlc_tick_from_ms(i_time));

        self.visible = false;
        self.active = false;
        self.last_code = Some(DialogCode::Accepted);
        true
    }

    /// Mirrors `GotoTimeDialog::reset()`.
    pub fn reset(&mut self) {
        self.time_edit = DialogTime::ZERO;
    }

    /// Returns the dialog's static UI layout specification.
    pub const fn ui_spec(&self) -> &GotoTimeUiSpec {
        &self.ui_spec
    }

    /// Returns the current time in the `QTimeEdit` widget.
    pub const fn time(&self) -> DialogTime {
        self.time_edit
    }

    /// Sets the current time in the `QTimeEdit` widget.
    pub fn set_time(&mut self, time: DialogTime) {
        self.time_edit = time;
    }

    /// Parses and sets the `QTimeEdit` value from `"HH'H':mm'm':ss's'"` or `"HH:mm:ss"`.
    pub fn set_time_str(&mut self, formatted: &str) -> VlcResult<()> {
        self.time_edit = DialogTime::parse_vlc_hms(formatted)?;
        Ok(())
    }

    /// Returns whether `gotoButton` is enabled.
    pub const fn is_goto_enabled(&self) -> bool {
        self.goto_enabled
    }

    /// Returns whether the dialog is currently visible.
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Returns whether the dialog window is currently active (`activateWindow()`).
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// Returns the most recent `DialogCode` (`Accepted` or `Rejected`).
    pub const fn last_code(&self) -> Option<DialogCode> {
        self.last_code
    }

    /// Returns the current tracked widget geometry.
    pub const fn geometry(&self) -> Option<WidgetGeometry> {
        self.geometry
    }

    /// Updates the tracked widget geometry (e.g., on move/resize).
    pub fn set_geometry(&mut self, geometry: WidgetGeometry) {
        self.geometry = Some(geometry);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockPlayer {
        started: bool,
        seekable: bool,
        has_input: bool,
        current_time: VlcTick,
        seek_requests: Vec<VlcTick>,
    }

    impl GotoTimePlayer for MockPlayer {
        fn is_started(&self) -> bool {
            self.started
        }

        fn is_seekable(&self) -> bool {
            self.seekable
        }

        fn has_input(&self) -> bool {
            self.has_input
        }

        fn get_time(&self) -> VlcTick {
            self.current_time
        }

        fn set_time(&mut self, time: VlcTick) {
            self.seek_requests.push(time);
            self.current_time = time;
        }
    }

    #[test]
    fn constructor_availability_and_geometry_roundtrip() {
        let mut store = InMemoryWidgetPositionStore::new();
        let saved_geom = WidgetGeometry {
            x: 120,
            y: 240,
            width: 320,
            height: 110,
        };
        store.save_widget_position(GOTOTIME_SETTINGS_KEY, saved_geom);

        let mut player = MockPlayer {
            started: true,
            seekable: false,
            ..Default::default()
        };

        let mut dialog = GotoTimeDialog::new(&player, Some(&store));
        assert_eq!(dialog.ui_spec().window_title, "Go to Time");
        assert_eq!(dialog.ui_spec().window_role, "vlc-goto-time");
        assert_eq!(dialog.ui_spec().time_display_format, "HH'H':mm'm':ss's'");
        assert_eq!(dialog.geometry(), Some(saved_geom));
        assert!(!dialog.is_goto_enabled());

        player.seekable = true;
        dialog.on_seekable_changed(&player);
        assert!(dialog.is_goto_enabled());

        let moved = WidgetGeometry {
            x: 400,
            y: 300,
            width: 340,
            height: 120,
        };
        dialog.set_geometry(moved);
        dialog.save_position(&mut store);
        assert_eq!(
            store.restore_widget_position(GOTOTIME_SETTINGS_KEY),
            Some(moved)
        );
    }

    #[test]
    fn toggle_visible_populates_current_player_time_and_activates() {
        let player = MockPlayer {
            started: true,
            seekable: true,
            has_input: true,
            current_time: VLC_TICK_0 + vlc_tick_from_sec(3665),
            ..Default::default()
        };
        let mut dialog = GotoTimeDialog::new(&player, None);
        assert!(!dialog.is_visible());
        assert!(!dialog.is_active());

        dialog.toggle_visible(&player);
        assert!(dialog.is_visible());
        assert!(dialog.is_active());
        assert_eq!(dialog.time().format_vlc_hms(), "01H:01m:05s");

        // Toggling off resets timeEdit and hides/deactivates window.
        dialog.toggle_visible(&player);
        assert!(!dialog.is_visible());
        assert!(!dialog.is_active());
        assert_eq!(dialog.time(), DialogTime::ZERO);
    }

    #[test]
    fn accept_seeks_only_when_started_and_seekable() {
        let mut player = MockPlayer {
            started: false,
            seekable: true,
            ..Default::default()
        };
        let mut dialog = GotoTimeDialog::new(&player, None);
        dialog.toggle_visible(&player);
        dialog.set_time(DialogTime::from_hms(0, 2, 30).unwrap());

        // Not started -> early return, remains visible and does not seek.
        assert!(!dialog.accept(&mut player));
        assert!(player.seek_requests.is_empty());
        assert!(dialog.is_visible());

        player.started = true;
        dialog.on_playing_state_changed(&player);
        assert!(dialog.is_goto_enabled());
        assert!(dialog.accept(&mut player));
        assert_eq!(player.seek_requests, vec![vlc_tick_from_ms(150_000)]);
        assert!(!dialog.is_visible());
        assert_eq!(dialog.last_code(), Some(DialogCode::Accepted));
    }

    #[test]
    fn reject_and_reset_clear_time_and_format_parse() {
        let player = MockPlayer::default();
        let mut dialog = GotoTimeDialog::new(&player, None);
        dialog.set_time_str("12H:34m:56s").unwrap();
        assert_eq!(dialog.time().hour(), 12);
        assert_eq!(dialog.time().minute(), 34);
        assert_eq!(dialog.time().second(), 56);

        dialog.reject();
        assert_eq!(dialog.time(), DialogTime::ZERO);
        assert!(!dialog.is_visible());
        assert_eq!(dialog.last_code(), Some(DialogCode::Rejected));

        let wrapped = DialogTime::from_hms(23, 59, 50).unwrap().add_secs(15);
        assert_eq!(wrapped, DialogTime::from_hms(0, 0, 5).unwrap());
        assert!(DialogTime::from_hms(24, 0, 0).is_err());
    }
}
