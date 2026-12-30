//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/vars/time.cpp`
//! (with its companion interface `modules/gui/skins2/vars/time.hpp` and
//! `VarPercent` semantics from `modules/gui/skins2/utils/var_percent.cpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/skins2/vars/time.cpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)

use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Variable type name for `VarPercent` (`VarPercent::m_type = "percent"`).
pub const VAR_PERCENT_TYPE: &str = "percent";

/// Default scrolling step for `VarPercent` (`0.05f`).
pub const DEFAULT_PERCENT_STEP: f32 = 0.05;

/// Maximum buffer size for formatted stream time strings (`MSTRTIME_MAX_SIZE` in `vlc_tick.h`).
pub const MSTRTIME_MAX_SIZE: usize = 22;

/// Placeholder returned when no player is active or player position is `0.0`.
pub const UNSET_TIME_DISPLAY: &str = "-:--:--";

/// Observer callback invoked when a `VarPercent` value changes.
pub type PercentObserver = Box<dyn FnMut(f32) + Send>;

/// Percentage variable (`VarPercent` in `modules/gui/skins2/utils/var_percent.hpp`).
///
/// Stores a normalized float in `[0.0, 1.0]` with a preferred step and notifies
/// registered observers whenever the stored value changes.
pub struct VarPercent {
    value: f32,
    step: f32,
    observers: Vec<PercentObserver>,
    notify_count: u64,
}

impl Default for VarPercent {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for VarPercent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VarPercent")
            .field("value", &self.value)
            .field("step", &self.step)
            .field("observers_len", &self.observers.len())
            .field("notify_count", &self.notify_count)
            .finish()
    }
}

impl VarPercent {
    /// Creates a new `VarPercent` initialized to `0.0` with step `0.05`.
    pub fn new() -> Self {
        Self {
            value: 0.0,
            step: DEFAULT_PERCENT_STEP,
            observers: Vec::new(),
            notify_count: 0,
        }
    }

    /// Returns the variable type identifier (`"percent"`).
    pub fn get_type(&self) -> &'static str {
        VAR_PERCENT_TYPE
    }

    /// Sets the internal value, clamping to `[0.0, 1.0]`, and notifies observers if changed.
    pub fn set(&mut self, mut percentage: f32) {
        if percentage < 0.0 {
            percentage = 0.0;
        }
        if percentage > 1.0 {
            percentage = 1.0;
        }

        // If the value has changed, notify the observers.
        if self.value != percentage {
            self.value = percentage;
            self.notify_count = self.notify_count.saturating_add(1);
            for observer in &mut self.observers {
                observer(self.value);
            }
        }
    }

    /// Returns the current percentage in `[0.0, 1.0]`.
    pub fn get(&self) -> f32 {
        self.value
    }

    /// Returns the preferred step size.
    pub fn get_step(&self) -> f32 {
        self.step
    }

    /// Updates the preferred step size.
    pub fn set_step(&mut self, val: f32) {
        self.step = val;
    }

    /// Increments or decrements the variable by `num * step`.
    pub fn increment(&mut self, num: i32) {
        self.set(self.value + (num as f32) * self.step);
    }

    /// Registers an observer callback invoked whenever `value` changes.
    pub fn add_observer(&mut self, observer: PercentObserver) {
        self.observers.push(observer);
    }

    /// Returns the total number of change notifications emitted.
    pub fn notify_count(&self) -> u64 {
        self.notify_count
    }
}

/// Locked operations exposed by an active `vlc_player_t` instance.
pub trait LockedPlayerOps {
    /// Returns the normalized playback position (`vlc_player_GetPosition`).
    fn get_position(&self) -> f32;
    /// Sets the normalized playback position (`vlc_player_SetPosition`).
    fn set_position(&mut self, position: f32);
    /// Returns the current playback time (`vlc_player_GetTime`).
    fn get_time(&self) -> VlcTick;
    /// Returns the total media duration (`vlc_player_GetLength`).
    fn get_length(&self) -> VlcTick;
}

/// Abstraction over `vlc_playlist_GetPlayer` + `vlc_playlist_Lock` / `Unlock`.
pub trait PlaylistPlayer {
    /// Locks the playlist/player and invokes `f` if a player is currently available.
    fn with_player<R>(&self, f: impl FnOnce(&mut dyn LockedPlayerOps) -> R) -> Option<R>;
}

/// Snapshot state for a player instance (`vlc_player_t`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerTimeState {
    pub position: f32,
    pub time: VlcTick,
    pub length: VlcTick,
}

impl Default for PlayerTimeState {
    fn default() -> Self {
        Self {
            position: 0.0,
            time: VLC_TICK_INVALID,
            length: VLC_TICK_INVALID,
        }
    }
}

impl LockedPlayerOps for PlayerTimeState {
    fn get_position(&self) -> f32 {
        self.position
    }

    fn set_position(&mut self, position: f32) {
        self.position = position;
    }

    fn get_time(&self) -> VlcTick {
        self.time
    }

    fn get_length(&self) -> VlcTick {
        self.length
    }
}

/// Thread-safe, lock-guarded player backend mirroring `vlc_playlist_t` + `vlc_player_t`.
#[derive(Debug, Clone, Default)]
pub struct SharedPlayerBackend {
    inner: Arc<Mutex<Option<PlayerTimeState>>>,
}

impl SharedPlayerBackend {
    /// Creates a backend with no active player (`vlc_playlist_GetPlayer == NULL`).
    pub fn empty() -> Self {
        Self {
            inner: Arc::new(Mutex::new(None)),
        }
    }

    /// Creates a backend attached to the given initial player state.
    pub fn with_state(state: PlayerTimeState) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Some(state))),
        }
    }

    /// Replaces or clears the active player state.
    pub fn set_state(&self, state: Option<PlayerTimeState>) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        *guard = state;
    }

    /// Returns a copy of the current player state, if any.
    pub fn snapshot(&self) -> Option<PlayerTimeState> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        *guard
    }
}

impl PlaylistPlayer for SharedPlayerBackend {
    fn with_player<R>(&self, f: impl FnOnce(&mut dyn LockedPlayerOps) -> R) -> Option<R> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.as_mut().map(|state| f(state))
    }
}

/// Variable for VLC stream time (`StreamTime` in `modules/gui/skins2/vars/time.cpp`).
#[derive(Debug)]
pub struct StreamTime<B = SharedPlayerBackend> {
    var: VarPercent,
    backend: B,
}

impl<B: PlaylistPlayer> StreamTime<B> {
    /// Creates a new `StreamTime` bound to the given playlist/player backend.
    pub fn new(backend: B) -> Self {
        Self {
            var: VarPercent::new(),
            backend,
        }
    }

    /// Returns a shared reference to the underlying `VarPercent`.
    pub fn var_percent(&self) -> &VarPercent {
        &self.var
    }

    /// Returns a mutable reference to the underlying `VarPercent`.
    pub fn var_percent_mut(&mut self) -> &mut VarPercent {
        &mut self.var
    }

    /// Returns a reference to the playlist/player backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Returns the current normalized percentage value in `[0.0, 1.0]`.
    pub fn get(&self) -> f32 {
        self.var.get()
    }

    /// Returns `true` when a player exists and its position is not `0.0`.
    pub fn have_position(&self) -> bool {
        self.backend
            .with_player(|player| player.get_position() != 0.0)
            .unwrap_or(false)
    }

    /// Sets the normalized stream position and optionally pushes it back to the VLC player.
    pub fn set(&mut self, percentage: f32, update_vlc: bool) {
        self.var.set(percentage);

        // Avoid looping forever...
        if update_vlc {
            let _ = self.backend.with_player(|player| {
                player.set_position(percentage);
            });
        }
    }

    /// Sets the normalized stream position and updates the VLC player (`update_vlc = true`).
    pub fn set_and_update(&mut self, percentage: f32) {
        self.set(percentage, true);
    }

    /// Returns a string containing an integer percentage from `0` to `100`.
    pub fn get_as_string_percent(&self) -> String {
        let value = (100.0_f64 * f64::from(self.var.get())) as i32;
        format!("{value}")
    }

    /// Formats a number of seconds as `"mm:ss"` (when `short_format` and `< 1h`) or `"h:mm:ss"`.
    pub fn format_time(&self, seconds: i64, short_format: bool) -> String {
        Self::format_time_seconds(seconds, short_format)
    }

    /// Pure helper converting `seconds` into `"mm:ss"` or `"h:mm:ss"`.
    pub fn format_time_seconds(seconds: i64, short_format: bool) -> String {
        if short_format && seconds < 60 * 60 {
            format!("{:02}:{:02}", (seconds / 60) % 60, seconds % 60)
        } else {
            format!(
                "{}:{:02}:{:02}",
                seconds / (60 * 60),
                (seconds / 60) % 60,
                seconds % 60
            )
        }
    }

    /// Returns the current playback time formatted as `"h:mm:ss"` (or `"-:--:--"` if unset).
    pub fn get_as_string_curr_time(&self, short_format: bool) -> String {
        if !self.have_position() {
            return UNSET_TIME_DISPLAY.to_string();
        }

        let Some(time) = self.backend.with_player(|player| player.get_time()) else {
            return UNSET_TIME_DISPLAY.to_string();
        };
        self.format_time(sec_from_vlc_tick(time), short_format)
    }

    /// Returns the remaining playback time formatted as `"h:mm:ss"` (or `"-:--:--"` if unset).
    pub fn get_as_string_time_left(&self, short_format: bool) -> String {
        if !self.have_position() {
            return UNSET_TIME_DISPLAY.to_string();
        }

        let Some((time, duration)) = self
            .backend
            .with_player(|player| (player.get_time(), player.get_length()))
        else {
            return UNSET_TIME_DISPLAY.to_string();
        };
        self.format_time(sec_from_vlc_tick(duration.saturating_sub(time)), short_format)
    }

    /// Returns the total duration formatted as `"h:mm:ss"` (or `"-:--:--"` if unset).
    pub fn get_as_string_duration(&self, short_format: bool) -> String {
        if !self.have_position() {
            return UNSET_TIME_DISPLAY.to_string();
        }

        let Some(duration) = self.backend.with_player(|player| player.get_length()) else {
            return UNSET_TIME_DISPLAY.to_string();
        };
        self.format_time(sec_from_vlc_tick(duration), short_format)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn test_var_percent_clamping_and_string_percent() {
        let notifications = Arc::new(AtomicUsize::new(0));
        let notifications_cb = Arc::clone(&notifications);

        let backend = SharedPlayerBackend::empty();
        let mut st = StreamTime::new(backend);
        st.var_percent_mut().add_observer(Box::new(move |_| {
            notifications_cb.fetch_add(1, Ordering::Relaxed);
        }));

        assert_eq!(st.var_percent().get_type(), "percent");
        assert_eq!(st.get_as_string_percent(), "0");

        st.set(-0.5, false);
        assert_eq!(st.get(), 0.0);
        assert_eq!(notifications.load(Ordering::Relaxed), 0);

        st.set(0.5, false);
        assert_eq!(st.get(), 0.5);
        assert_eq!(st.get_as_string_percent(), "50");
        assert_eq!(notifications.load(Ordering::Relaxed), 1);

        // Setting the same value does not re-notify.
        st.set(0.5, false);
        assert_eq!(notifications.load(Ordering::Relaxed), 1);

        st.set(1.75, false);
        assert_eq!(st.get(), 1.0);
        assert_eq!(st.get_as_string_percent(), "100");
        assert_eq!(notifications.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn test_format_time_short_and_long() {
        assert_eq!(StreamTime::<SharedPlayerBackend>::format_time_seconds(0, false), "0:00:00");
        assert_eq!(StreamTime::<SharedPlayerBackend>::format_time_seconds(0, true), "00:00");
        assert_eq!(StreamTime::<SharedPlayerBackend>::format_time_seconds(309, true), "05:09");
        assert_eq!(StreamTime::<SharedPlayerBackend>::format_time_seconds(309, false), "0:05:09");
        assert_eq!(StreamTime::<SharedPlayerBackend>::format_time_seconds(3599, true), "59:59");
        assert_eq!(StreamTime::<SharedPlayerBackend>::format_time_seconds(3600, true), "1:00:00");
        assert_eq!(StreamTime::<SharedPlayerBackend>::format_time_seconds(45296, false), "12:34:56");
    }

    #[test]
    fn test_stream_time_no_player_and_zero_position() {
        let backend = SharedPlayerBackend::empty();
        let st = StreamTime::new(backend.clone());
        assert!(!st.have_position());
        assert_eq!(st.get_as_string_curr_time(false), "-:--:--");
        assert_eq!(st.get_as_string_time_left(true), "-:--:--");
        assert_eq!(st.get_as_string_duration(false), "-:--:--");

        // Player present, but position == 0.0 -> still treated as no position.
        backend.set_state(Some(PlayerTimeState {
            position: 0.0,
            time: vlc_tick_from_sec(10),
            length: vlc_tick_from_sec(100),
        }));
        assert!(!st.have_position());
        assert_eq!(st.get_as_string_curr_time(false), "-:--:--");
        assert_eq!(st.get_as_string_time_left(false), "-:--:--");
        assert_eq!(st.get_as_string_duration(false), "-:--:--");
    }

    #[test]
    fn test_stream_time_player_displays_and_update_vlc_flag() {
        let backend = SharedPlayerBackend::with_state(PlayerTimeState {
            position: 0.25,
            time: vlc_tick_from_sec(90),
            length: vlc_tick_from_sec(3690),
        });
        let mut st = StreamTime::new(backend.clone());

        assert!(st.have_position());
        assert_eq!(st.get_as_string_curr_time(true), "01:30");
        assert_eq!(st.get_as_string_curr_time(false), "0:01:30");
        assert_eq!(st.get_as_string_time_left(true), "1:00:00");
        assert_eq!(st.get_as_string_duration(false), "1:01:30");

        // update_vlc = false must not mutate the player's position.
        st.set(0.75, false);
        assert_eq!(st.get(), 0.75);
        assert_eq!(backend.snapshot().unwrap().position, 0.25);

        // update_vlc = true updates the player's position.
        st.set_and_update(0.75);
        assert_eq!(backend.snapshot().unwrap().position, 0.75);
    }
}
