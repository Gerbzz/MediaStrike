//! Pure-Rust port of `modules/gui/macosx/imported/AppleRemote/AppleRemote.m`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - Original `AppleRemote` wrapper created by Martin Kahr (2006) under an MIT-style license.
//! - VideoLAN modifications licensed under GPL-2.0-or-later (and project-wide VLC
//!   LGPL-2.1-or-later / GPL-2.0-or-later provenance), Copyright (C) 2006-2009
//!   VLC authors and VideoLAN (Eric Petit, Felix Kühne).
//!
//! This module provides a 100% safe, self-contained pure-Rust implementation of
//! the Apple IR Remote HID cookie decoder, event backlog processor, plus/minus
//! hold recognizer, multi-click counter, HID backend abstraction, and
//! application-activation delegate wrapper.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Mutex, OnceLock};

use crate::prelude::*;

/// IOKit HID service class name for the Apple IR receiver (`AppleRemoteDeviceName`).
pub const APPLE_REMOTE_DEVICE_NAME: &str = "AppleIRController";

/// Element cookie emitted when the paired remote ID changes (`REMOTE_SWITCH_COOKIE`).
pub const REMOTE_SWITCH_COOKIE: u32 = 19;

/// Element cookie ignored when accumulating HID queue events (`AppleRemote.m` line 452).
pub const IGNORED_ELEMENT_COOKIE: u32 = 5;

/// Default maximum time difference (in seconds) between clicks to form a multi-click.
pub const DEFAULT_MAXIMUM_CLICK_TIME_DIFFERENCE: f64 = 0.35;

/// Default maximum click-count window expressed in `VlcTick` (350 ms).
pub const DEFAULT_MAXIMUM_CLICK_TIME_DIFFERENCE_TICKS: VlcTick = vlc_tick_from_ms(350);

/// Hold recognition delay (in seconds) for volume plus/minus hold simulation.
pub const HOLD_RECOGNITION_TIME_INTERVAL: f64 = 0.4;

/// Hold recognition delay expressed in `VlcTick` (400 ms).
pub const HOLD_RECOGNITION_TIME_INTERVAL_TICKS: VlcTick = vlc_tick_from_ms(400);

/// Delay (in ticks) before emitting a synthetic release event for +/- clicks
/// when `simulates_plus_minus_hold` is disabled (0.1 s = 100 ms).
pub const SYNTHETIC_RELEASE_DELAY_TICKS: VlcTick = vlc_tick_from_ms(100);

/// Default HID event queue depth passed to `(*queue)->create(queue, 0, 12)`.
pub const APPLE_REMOTE_QUEUE_DEPTH: u32 = 12;

/// Button identifiers corresponding to `enum AppleRemoteEventIdentifier` in `AppleRemote.h`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AppleRemoteEventIdentifier {
    VolumePlus = 1 << 1,
    VolumeMinus = 1 << 2,
    Menu = 1 << 3,
    Play = 1 << 4,
    Right = 1 << 5,
    Left = 1 << 6,
    RightHold = 1 << 7,
    LeftHold = 1 << 8,
    MenuHold = 1 << 9,
    PlaySleep = 1 << 10,
    RemoteControlSwitched = 1 << 11,
    VolumePlusHold = 1 << 12,
    VolumeMinusHold = 1 << 13,
    Play2009 = 1 << 14,
    Fullscreen2009 = 1 << 15,
}

impl AppleRemoteEventIdentifier {
    /// Returns the raw bitmask value for this button identifier.
    pub const fn bit(self) -> u32 {
        self as u32
    }

    /// Converts a raw bit value into an `AppleRemoteEventIdentifier` if valid.
    pub const fn from_bit(bit: u32) -> Option<Self> {
        match bit {
            x if x == Self::VolumePlus as u32 => Some(Self::VolumePlus),
            x if x == Self::VolumeMinus as u32 => Some(Self::VolumeMinus),
            x if x == Self::Menu as u32 => Some(Self::Menu),
            x if x == Self::Play as u32 => Some(Self::Play),
            x if x == Self::Right as u32 => Some(Self::Right),
            x if x == Self::Left as u32 => Some(Self::Left),
            x if x == Self::RightHold as u32 => Some(Self::RightHold),
            x if x == Self::LeftHold as u32 => Some(Self::LeftHold),
            x if x == Self::MenuHold as u32 => Some(Self::MenuHold),
            x if x == Self::PlaySleep as u32 => Some(Self::PlaySleep),
            x if x == Self::RemoteControlSwitched as u32 => Some(Self::RemoteControlSwitched),
            x if x == Self::VolumePlusHold as u32 => Some(Self::VolumePlusHold),
            x if x == Self::VolumeMinusHold as u32 => Some(Self::VolumeMinusHold),
            x if x == Self::Play2009 as u32 => Some(Self::Play2009),
            x if x == Self::Fullscreen2009 as u32 => Some(Self::Fullscreen2009),
            _ => None,
        }
    }

    /// Returns `true` if this event is `VolumePlus` or `VolumeMinus`.
    pub const fn is_volume_plus_or_minus(self) -> bool {
        matches!(self, Self::VolumePlus | Self::VolumeMinus)
    }

    /// Maps `VolumePlus`/`VolumeMinus` to their corresponding hold events.
    pub const fn to_hold_variant(self) -> Option<Self> {
        match self {
            Self::VolumePlus => Some(Self::VolumePlusHold),
            Self::VolumeMinus => Some(Self::VolumeMinusHold),
            _ => None,
        }
    }
}

/// Bitmask of buttons enabled when `set_click_counting_enabled(true)` is called.
pub const DEFAULT_CLICK_COUNT_ENABLED_BUTTONS: u32 = AppleRemoteEventIdentifier::VolumePlus.bit()
    | AppleRemoteEventIdentifier::VolumeMinus.bit()
    | AppleRemoteEventIdentifier::Play.bit()
    | AppleRemoteEventIdentifier::Left.bit()
    | AppleRemoteEventIdentifier::Right.bit()
    | AppleRemoteEventIdentifier::Menu.bit()
    | AppleRemoteEventIdentifier::Play2009.bit()
    | AppleRemoteEventIdentifier::Fullscreen2009.bit();

/// Selects which macOS cookie-to-button mapping table to populate.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CookieMappingProfile {
    /// Mapping used on macOS 10.15 Catalina and later (`@available(macOS 10.15, *)`).
    #[default]
    MacOs10_15OrLater,
    /// Mapping used on macOS prior to 10.15.
    LegacyPre10_15,
}

/// Ordered entries for `@available(macOS 10.15, *)` from `AppleRemote.m` lines 76-88.
///
/// Note: upstream inserts both `MenuHold` (line 84) and `Fullscreen2009` (line 87)
/// under `"35_23_22_4_3_35_23_22_4_3_"`; inserting into a `HashMap` in this order
/// matches `NSMutableDictionary` overwrite semantics (`Fullscreen2009` wins).
pub const COOKIE_MAPPINGS_MACOS_10_15: &[(&str, AppleRemoteEventIdentifier)] = &[
    (
        "35_23_22_17_14_4_3_35_23_22_4_3_",
        AppleRemoteEventIdentifier::VolumePlus,
    ),
    (
        "35_23_22_18_14_4_3_35_23_22_4_3_",
        AppleRemoteEventIdentifier::VolumeMinus,
    ),
    (
        "35_24_23_22_4_3_35_24_23_22_4_3_",
        AppleRemoteEventIdentifier::Menu,
    ),
    (
        "35_25_23_22_4_3_35_25_23_22_4_3_",
        AppleRemoteEventIdentifier::Play,
    ),
    (
        "35_26_23_22_4_3_35_26_23_22_4_3_",
        AppleRemoteEventIdentifier::Right,
    ),
    (
        "35_27_23_22_4_3_35_27_23_22_4_3_",
        AppleRemoteEventIdentifier::Left,
    ),
    (
        "35_23_22_16_14_4_3_",
        AppleRemoteEventIdentifier::RightHold,
    ),
    (
        "35_23_22_15_14_4_3_",
        AppleRemoteEventIdentifier::LeftHold,
    ),
    (
        "35_23_22_4_3_35_23_22_4_3_",
        AppleRemoteEventIdentifier::MenuHold,
    ),
    (
        "39_35_23_22_4_3_39_35_23_22_4_3_",
        AppleRemoteEventIdentifier::PlaySleep,
    ),
    (
        "35_23_22_10_4_3_35_23_22_10_4_3_",
        AppleRemoteEventIdentifier::Play2009,
    ),
    (
        "35_23_22_4_3_35_23_22_4_3_",
        AppleRemoteEventIdentifier::Fullscreen2009,
    ),
    (
        "44_35_23_22_4_3_35_23_22_4_3_",
        AppleRemoteEventIdentifier::RemoteControlSwitched,
    ),
];

/// Ordered entries for pre-macOS 10.15 from `AppleRemote.m` lines 90-105.
pub const COOKIE_MAPPINGS_LEGACY: &[(&str, AppleRemoteEventIdentifier)] = &[
    ("33_31_30_21_20_2_", AppleRemoteEventIdentifier::VolumePlus),
    ("33_32_30_21_20_2_", AppleRemoteEventIdentifier::VolumeMinus),
    (
        "33_22_21_20_2_33_22_21_20_2_",
        AppleRemoteEventIdentifier::Menu,
    ),
    (
        "33_23_21_20_2_33_23_21_20_2_",
        AppleRemoteEventIdentifier::Play,
    ),
    (
        "33_24_21_20_2_33_24_21_20_2_",
        AppleRemoteEventIdentifier::Right,
    ),
    (
        "33_25_21_20_2_33_25_21_20_2_",
        AppleRemoteEventIdentifier::Left,
    ),
    ("33_21_20_14_12_2_", AppleRemoteEventIdentifier::RightHold),
    ("33_21_20_13_12_2_", AppleRemoteEventIdentifier::LeftHold),
    (
        "33_21_20_2_33_21_20_2_",
        AppleRemoteEventIdentifier::MenuHold,
    ),
    (
        "37_33_21_20_2_37_33_21_20_2_",
        AppleRemoteEventIdentifier::PlaySleep,
    ),
    (
        "33_21_20_8_2_33_21_20_8_2_",
        AppleRemoteEventIdentifier::Play2009,
    ),
    (
        "33_21_20_3_2_33_21_20_3_2_",
        AppleRemoteEventIdentifier::Fullscreen2009,
    ),
    (
        "42_33_23_21_20_2_33_23_21_20_2_",
        AppleRemoteEventIdentifier::RemoteControlSwitched,
    ),
    ("33_21_20_15_12_2_", AppleRemoteEventIdentifier::VolumePlus),
    ("33_21_20_16_12_2_", AppleRemoteEventIdentifier::VolumeMinus),
];

/// Delegate receiving decoded Apple Remote button events (`NSAppleRemoteDelegate`).
pub trait AppleRemoteDelegate: Send {
    fn apple_remote_button(
        &mut self,
        button_identifier: AppleRemoteEventIdentifier,
        pressed_down: bool,
        click_count: u32,
    );
}

/// Raw HID queue event mirroring `IOHIDEventStruct`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct HidEvent {
    pub element_cookie: u32,
    pub value: i32,
    pub long_value: i32,
}

/// Pure-Rust abstraction over IOKit HID discovery, cookies, and event queue lifecycle.
pub trait HidDeviceBackend: Send {
    /// Returns `true` if a device matching `device_name` (`AppleIRController`) is available.
    fn find_device(&self, device_name: &str) -> bool;

    /// Discovers element cookies for the matched HID device (`initializeCookies`).
    fn initialize_cookies(&mut self, device_name: &str) -> VlcResult<Vec<u32>>;

    /// Opens the HID device (`openDevice`), optionally exclusively (`open_in_exclusive_mode`),
    /// creates a queue of `queue_depth`, subscribes `cookies`, and starts delivery.
    fn open_device(
        &mut self,
        device_name: &str,
        exclusive: bool,
        cookies: &[u32],
        queue_depth: u32,
    ) -> VlcResult<()>;

    /// Stops, disposes, and closes the HID queue and device interface (`stopListening`).
    fn close_device(&mut self);

    /// Pops the next queued HID event (`(*queue)->getNextEvent`), or `None` when empty.
    fn next_event(&mut self) -> Option<HidEvent>;
}

/// Internal delayed callback scheduled by `performSelector:withObject:afterDelay:`
/// or the synthetic release delay in `executeClickCountEvent:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum ScheduledActionKind {
    SimulatedPlusMinusHold {
        scheduled_time: VlcTick,
    },
    ExecuteClickCount {
        event: AppleRemoteEventIdentifier,
        event_time_point: VlcTick,
    },
    SyntheticButtonRelease {
        event: AppleRemoteEventIdentifier,
        click_count: u32,
    },
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct ScheduledAction {
    due_tick: VlcTick,
    kind: ScheduledActionKind,
}

/// Diagnostic / log entry emitted during cookie handling or HID setup.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum AppleRemoteLogLevel {
    Warn,
    Error,
}

/// Diagnostic log record produced by `AppleRemote`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AppleRemoteLogMessage {
    pub level: AppleRemoteLogLevel,
    pub message: String,
}

/// Converts seconds (`NSTimeInterval`) to `VlcTick`, preserving positive precision.
pub fn ticks_from_seconds(seconds: f64) -> VlcTick {
    if !seconds.is_finite() || seconds <= 0.0 {
        return 0;
    }
    (seconds * CLOCK_FREQ as f64).round() as VlcTick
}

/// Converts `VlcTick` to seconds (`NSTimeInterval`).
pub fn seconds_from_ticks(ticks: VlcTick) -> f64 {
    ticks as f64 / CLOCK_FREQ as f64
}

/// Builds the cookie-to-button dictionary for the specified `CookieMappingProfile`.
pub fn build_cookie_to_button_mapping(
    profile: CookieMappingProfile,
) -> HashMap<String, AppleRemoteEventIdentifier> {
    let entries = match profile {
        CookieMappingProfile::MacOs10_15OrLater => COOKIE_MAPPINGS_MACOS_10_15,
        CookieMappingProfile::LegacyPre10_15 => COOKIE_MAPPINGS_LEGACY,
    };
    let mut map = HashMap::with_capacity(entries.len());
    for &(cookie, button) in entries {
        map.insert(cookie.to_string(), button);
    }
    map
}

/// Pure-Rust controller mirroring `@interface AppleRemote` in `AppleRemote.h` / `AppleRemote.m`.
pub struct AppleRemote {
    all_cookies: Option<Vec<u32>>,
    cookie_to_button_mapping: HashMap<String, AppleRemoteEventIdentifier>,
    ordered_cookie_keys: Vec<String>,
    device_open: bool,

    // State for simulating plus/minus hold
    last_event_simulated_hold: bool,
    last_plus_minus_event: Option<AppleRemoteEventIdentifier>,
    last_plus_minus_event_time: VlcTick,

    remote_id: i32,
    last_click_count_event_time: VlcTick,
    last_click_count_event: Option<AppleRemoteEventIdentifier>,
    event_click_count: u32,

    // Public configuration properties
    open_in_exclusive_mode: bool,
    click_count_enabled_buttons: u32,
    maximum_click_count_time_difference: f64,
    processes_backlog: bool,
    listening_on_app_activate: bool,
    simulates_plus_minus_hold: bool,

    // Virtual/monotonic clock & scheduled actions for deterministic execution
    current_tick: VlcTick,
    pending_actions: Vec<ScheduledAction>,
    logs: Vec<AppleRemoteLogMessage>,

    delegate: Option<Box<dyn AppleRemoteDelegate>>,
    backend: Option<Box<dyn HidDeviceBackend>>,
}

impl fmt::Debug for AppleRemote {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppleRemote")
            .field("remote_id", &self.remote_id)
            .field("listening_to_remote", &self.listening_to_remote())
            .field("open_in_exclusive_mode", &self.open_in_exclusive_mode)
            .field(
                "click_count_enabled_buttons",
                &self.click_count_enabled_buttons,
            )
            .field(
                "maximum_click_count_time_difference",
                &self.maximum_click_count_time_difference,
            )
            .field("processes_backlog", &self.processes_backlog)
            .field("listening_on_app_activate", &self.listening_on_app_activate)
            .field("simulates_plus_minus_hold", &self.simulates_plus_minus_hold)
            .field("current_tick", &self.current_tick)
            .finish()
    }
}

impl Default for AppleRemote {
    fn default() -> Self {
        Self::new()
    }
}

impl AppleRemote {
    /// Initializes a new `AppleRemote` with macOS 10.15+ cookie mappings and upstream defaults.
    pub fn new() -> Self {
        Self::with_profile(CookieMappingProfile::MacOs10_15OrLater)
    }

    /// Initializes a new `AppleRemote` with the requested `CookieMappingProfile`.
    pub fn with_profile(profile: CookieMappingProfile) -> Self {
        let entries = match profile {
            CookieMappingProfile::MacOs10_15OrLater => COOKIE_MAPPINGS_MACOS_10_15,
            CookieMappingProfile::LegacyPre10_15 => COOKIE_MAPPINGS_LEGACY,
        };
        let cookie_to_button_mapping = build_cookie_to_button_mapping(profile);
        let mut ordered_cookie_keys = Vec::with_capacity(entries.len());
        for &(cookie, _) in entries {
            let key = cookie.to_string();
            if !ordered_cookie_keys.contains(&key) {
                ordered_cookie_keys.push(key);
            }
        }

        Self {
            all_cookies: None,
            cookie_to_button_mapping,
            ordered_cookie_keys,
            device_open: false,
            last_event_simulated_hold: false,
            last_plus_minus_event: None,
            last_plus_minus_event_time: VLC_TICK_0,
            remote_id: 0,
            last_click_count_event_time: VLC_TICK_0,
            last_click_count_event: None,
            event_click_count: 0,
            open_in_exclusive_mode: true,
            click_count_enabled_buttons: 0,
            maximum_click_count_time_difference: DEFAULT_MAXIMUM_CLICK_TIME_DIFFERENCE,
            processes_backlog: false,
            listening_on_app_activate: false,
            simulates_plus_minus_hold: true,
            current_tick: VLC_TICK_0,
            pending_actions: Vec::new(),
            logs: Vec::new(),
            delegate: None,
            backend: None,
        }
    }

    /// Returns the process-wide singleton `AppleRemote` (`+[AppleRemote sharedRemote]`).
    pub fn shared_remote() -> &'static Mutex<AppleRemote> {
        static SHARED_INSTANCE: OnceLock<Mutex<AppleRemote>> = OnceLock::new();
        SHARED_INSTANCE.get_or_init(|| Mutex::new(AppleRemote::new()))
    }

    /// Attaches a HID device backend implementation.
    pub fn set_backend(&mut self, backend: Box<dyn HidDeviceBackend>) {
        self.stop_listening();
        self.backend = Some(backend);
    }

    /// Removes and returns the attached HID device backend, stopping listening first.
    pub fn take_backend(&mut self) -> Option<Box<dyn HidDeviceBackend>> {
        self.stop_listening();
        self.backend.take()
    }

    /// Sets the event delegate (`setDelegate:`).
    pub fn set_delegate(&mut self, delegate: Option<Box<dyn AppleRemoteDelegate>>) {
        self.delegate = delegate;
    }

    /// Returns a reference to the current delegate, if set.
    pub fn delegate(&self) -> Option<&dyn AppleRemoteDelegate> {
        self.delegate.as_deref()
    }

    /// Returns a mutable reference to the current delegate, if set.
    pub fn delegate_mut(&mut self) -> Option<&mut (dyn AppleRemoteDelegate + 'static)> {
        self.delegate.as_deref_mut()
    }

    /// Returns the active paired remote ID (`remoteId`).
    pub fn remote_id(&self) -> i32 {
        self.remote_id
    }

    /// Sets the active paired remote ID (`setRemoteId:`).
    pub fn set_remote_id(&mut self, value: i32) {
        self.remote_id = value;
    }

    /// Checks whether an `AppleIRController` HID device is available (`remoteAvailable`).
    pub fn remote_available(&self) -> bool {
        self.backend
            .as_ref()
            .is_some_and(|b| b.find_device(APPLE_REMOTE_DEVICE_NAME))
    }

    /// Returns `true` when cookies are initialized and the HID queue is active (`listeningToRemote`).
    pub fn listening_to_remote(&self) -> bool {
        self.backend.is_some() && self.all_cookies.is_some() && self.device_open
    }

    /// Starts or stops listening (`setListeningToRemote:`).
    pub fn set_listening_to_remote(&mut self, value: bool) -> VlcResult<()> {
        if value {
            self.start_listening()
        } else {
            self.stop_listening();
            Ok(())
        }
    }

    pub fn open_in_exclusive_mode(&self) -> bool {
        self.open_in_exclusive_mode
    }

    pub fn set_open_in_exclusive_mode(&mut self, value: bool) {
        self.open_in_exclusive_mode = value;
    }

    pub fn click_counting_enabled(&self) -> bool {
        self.click_count_enabled_buttons != 0
    }

    pub fn set_click_counting_enabled(&mut self, value: bool) {
        if value {
            self.click_count_enabled_buttons = DEFAULT_CLICK_COUNT_ENABLED_BUTTONS;
        } else {
            self.click_count_enabled_buttons = 0;
        }
    }

    pub fn click_count_enabled_buttons(&self) -> u32 {
        self.click_count_enabled_buttons
    }

    pub fn set_click_count_enabled_buttons(&mut self, mask: u32) {
        self.click_count_enabled_buttons = mask;
    }

    pub fn maximum_click_count_time_difference(&self) -> f64 {
        self.maximum_click_count_time_difference
    }

    pub fn set_maximum_click_count_time_difference(&mut self, seconds: f64) {
        self.maximum_click_count_time_difference = if seconds.is_finite() && seconds >= 0.0 {
            seconds
        } else {
            DEFAULT_MAXIMUM_CLICK_TIME_DIFFERENCE
        };
    }

    pub fn processes_backlog(&self) -> bool {
        self.processes_backlog
    }

    pub fn set_processes_backlog(&mut self, value: bool) {
        self.processes_backlog = value;
    }

    pub fn listening_on_app_activate(&self) -> bool {
        self.listening_on_app_activate
    }

    pub fn set_listening_on_app_activate(&mut self, value: bool) {
        self.listening_on_app_activate = value;
    }

    pub fn simulates_plus_minus_hold(&self) -> bool {
        self.simulates_plus_minus_hold
    }

    pub fn set_simulates_plus_minus_hold(&mut self, value: bool) {
        self.simulates_plus_minus_hold = value;
    }

    /// Returns the read-only cookie-to-button mapping (`cookieToButtonMapping`).
    pub fn cookie_to_button_mapping(&self) -> &HashMap<String, AppleRemoteEventIdentifier> {
        &self.cookie_to_button_mapping
    }

    /// Returns the current clock tick used for hold and multi-click timing.
    pub fn current_tick(&self) -> VlcTick {
        self.current_tick
    }

    /// Sets the current clock tick and fires any timers due up to `tick`.
    pub fn advance_to_tick(&mut self, tick: VlcTick) {
        if tick > self.current_tick {
            self.current_tick = tick;
        }
        self.flush_due_actions();
    }

    /// Advances the clock by `delta_ticks` and fires any due delayed actions.
    pub fn advance_by_ticks(&mut self, delta_ticks: VlcTick) {
        let next = self.current_tick.saturating_add(delta_ticks.max(0));
        self.advance_to_tick(next);
    }

    /// Advances the clock by `delta_seconds` and fires any due delayed actions.
    pub fn advance_by_seconds(&mut self, delta_seconds: f64) {
        self.advance_by_ticks(ticks_from_seconds(delta_seconds));
    }

    /// Returns recorded warning/error messages.
    pub fn logs(&self) -> &[AppleRemoteLogMessage] {
        &self.logs
    }

    /// Clears recorded warning/error messages.
    pub fn clear_logs(&mut self) {
        self.logs.clear();
    }

    /// Opens the Apple Remote HID device and starts queue delivery (`startListening:`).
    pub fn start_listening(&mut self) -> VlcResult<()> {
        if self.listening_to_remote() {
            return Ok(());
        }

        let Some(backend) = self.backend.as_mut() else {
            return Err(VlcError::NoObj);
        };

        if !backend.find_device(APPLE_REMOTE_DEVICE_NAME) {
            return Err(VlcError::NotFound(APPLE_REMOTE_DEVICE_NAME.to_string()));
        }

        let cookies = match backend.initialize_cookies(APPLE_REMOTE_DEVICE_NAME) {
            Ok(c) => c,
            Err(err) => {
                self.logs.push(AppleRemoteLogMessage {
                    level: AppleRemoteLogLevel::Error,
                    message: format!("Failed to initialize Apple Remote cookies: {err}"),
                });
                self.stop_listening();
                return Err(err);
            }
        };

        if let Err(err) = backend.open_device(
            APPLE_REMOTE_DEVICE_NAME,
            self.open_in_exclusive_mode,
            &cookies,
            APPLE_REMOTE_QUEUE_DEPTH,
        ) {
            self.logs.push(AppleRemoteLogMessage {
                level: AppleRemoteLogLevel::Error,
                message: format!("Error when opening HID device: {err}"),
            });
            self.stop_listening();
            return Err(err);
        }

        self.all_cookies = Some(cookies);
        self.device_open = true;
        Ok(())
    }

    /// Stops queue delivery and releases HID resources (`stopListening:`).
    pub fn stop_listening(&mut self) {
        if self.device_open || self.all_cookies.is_some() {
            if let Some(backend) = self.backend.as_mut() {
                backend.close_device();
            }
        }
        self.all_cookies = None;
        self.device_open = false;
    }

    /// Drains pending events from the attached HID queue (`QueueCallbackFunction`).
    pub fn poll_queue_events(&mut self) {
        let mut events = Vec::new();
        if let Some(backend) = self.backend.as_mut() {
            while let Some(ev) = backend.next_event() {
                events.push(ev);
            }
        }
        if !events.is_empty() {
            self.process_queue_events(&events);
        }
    }

    /// Processes a batch of HID queue events exactly as `QueueCallbackFunction` does.
    pub fn process_queue_events(&mut self, events: &[HidEvent]) {
        let mut cookie_string = String::new();
        let mut sum_of_values: i32 = 0;

        for event in events {
            if event.element_cookie == REMOTE_SWITCH_COOKIE {
                self.set_remote_id(event.value);
                self.handle_event_with_cookie_string("19_", 0);
            } else if event.element_cookie != IGNORED_ELEMENT_COOKIE {
                sum_of_values = sum_of_values.saturating_add(event.value);
                cookie_string.push_str(&format!("{}_", event.element_cookie));
            }
        }

        self.handle_event_with_cookie_string(&cookie_string, sum_of_values);
    }

    /// Finds the leading valid cookie key matching `cookie_string` (`validCookieSubstring:`).
    pub fn valid_cookie_substring<'a>(&self, cookie_string: &'a str) -> Option<&'a str> {
        if cookie_string.is_empty() {
            return None;
        }
        for key in &self.ordered_cookie_keys {
            if cookie_string.starts_with(key.as_str()) {
                return Some(&cookie_string[..key.len()]);
            }
        }
        None
    }

    /// Decodes a cookie string (and any concatenated backlog events) and dispatches
    /// button events (`handleEventWithCookieString:sumOfValues:`).
    pub fn handle_event_with_cookie_string(&mut self, cookie_string: &str, sum_of_values: i32) {
        if cookie_string.is_empty() {
            return;
        }

        if let Some(&button_id) = self.cookie_to_button_mapping.get(cookie_string) {
            self.send_remote_button_event(button_id, sum_of_values > 0);
            return;
        }

        let mut remaining = cookie_string;
        let mut last_sub_cookie: Option<String> = None;

        while let Some(sub_cookie) = self.valid_cookie_substring(remaining) {
            let sub_owned = sub_cookie.to_string();
            remaining = &remaining[sub_cookie.len()..];
            if self.processes_backlog {
                self.handle_event_with_cookie_string(&sub_owned, sum_of_values);
            }
            last_sub_cookie = Some(sub_owned);
        }

        if !self.processes_backlog {
            if let Some(last_sub) = last_sub_cookie {
                self.handle_event_with_cookie_string(&last_sub, 0);
            }
        }

        if !remaining.is_empty() {
            self.logs.push(AppleRemoteLogMessage {
                level: AppleRemoteLogLevel::Warn,
                message: format!("Unknown AR button for cookiestring {remaining}"),
            });
        }
    }

    /// Processes a decoded remote button transition (`sendRemoteButtonEvent:pressedDown:`).
    pub fn send_remote_button_event(
        &mut self,
        mut event: AppleRemoteEventIdentifier,
        mut pressed_down: bool,
    ) {
        if self.delegate.is_none() {
            return;
        }

        if self.simulates_plus_minus_hold && event.is_volume_plus_or_minus() {
            if pressed_down {
                self.last_plus_minus_event = Some(event);
                self.last_plus_minus_event_time = self.current_tick;
                let due_tick = self
                    .current_tick
                    .saturating_add(HOLD_RECOGNITION_TIME_INTERVAL_TICKS);
                self.pending_actions.push(ScheduledAction {
                    due_tick,
                    kind: ScheduledActionKind::SimulatedPlusMinusHold {
                        scheduled_time: self.last_plus_minus_event_time,
                    },
                });
                return;
            } else if self.last_event_simulated_hold {
                if let Some(hold) = event.to_hold_variant() {
                    event = hold;
                }
                self.last_plus_minus_event = None;
                self.last_event_simulated_hold = false;
            } else {
                self.last_plus_minus_event = None;
                pressed_down = true;
            }
        }

        if (self.click_count_enabled_buttons & event.bit()) == event.bit() {
            if !pressed_down && event.is_volume_plus_or_minus() {
                return;
            }
            self.last_click_count_event_time = self.current_tick;
            if self.last_click_count_event == Some(event) {
                self.event_click_count = self.event_click_count.saturating_add(1);
            } else {
                self.event_click_count = 1;
            }
            self.last_click_count_event = Some(event);
            let delay_ticks = ticks_from_seconds(self.maximum_click_count_time_difference);
            self.pending_actions.push(ScheduledAction {
                due_tick: self.current_tick.saturating_add(delay_ticks),
                kind: ScheduledActionKind::ExecuteClickCount {
                    event,
                    event_time_point: self.last_click_count_event_time,
                },
            });
        } else if let Some(delegate) = self.delegate.as_mut() {
            delegate.apple_remote_button(event, pressed_down, 1);
        }
    }

    fn send_simulated_plus_minus_event(&mut self, scheduled_time: VlcTick) {
        let Some(event) = self.last_plus_minus_event else {
            return;
        };
        if self.last_plus_minus_event_time != scheduled_time {
            return;
        }
        self.last_event_simulated_hold = true;
        let hold_event = event.to_hold_variant().unwrap_or(event);
        if let Some(delegate) = self.delegate.as_mut() {
            delegate.apple_remote_button(hold_event, true, 1);
        }
    }

    fn execute_click_count_event(
        &mut self,
        event: AppleRemoteEventIdentifier,
        event_time_point: VlcTick,
    ) {
        let final_click_count = self.event_click_count;
        let finished_clicking = self.last_click_count_event != Some(event)
            || event_time_point == self.last_click_count_event_time;
        if finished_clicking {
            self.event_click_count = 0;
            if let Some(delegate) = self.delegate.as_mut() {
                delegate.apple_remote_button(event, true, final_click_count);
            }
            if !self.simulates_plus_minus_hold && event.is_volume_plus_or_minus() {
                self.pending_actions.push(ScheduledAction {
                    due_tick: self
                        .current_tick
                        .saturating_add(SYNTHETIC_RELEASE_DELAY_TICKS),
                    kind: ScheduledActionKind::SyntheticButtonRelease {
                        event,
                        click_count: final_click_count,
                    },
                });
            }
        }
    }

    /// Executes all scheduled actions whose `due_tick <= self.current_tick`.
    pub fn flush_due_actions(&mut self) {
        loop {
            let next_idx = self
                .pending_actions
                .iter()
                .enumerate()
                .filter(|(_, a)| a.due_tick <= self.current_tick)
                .min_by_key(|(_, a)| a.due_tick)
                .map(|(i, _)| i);

            let Some(idx) = next_idx else {
                break;
            };
            let action = self.pending_actions.remove(idx);
            match action.kind {
                ScheduledActionKind::SimulatedPlusMinusHold { scheduled_time } => {
                    self.send_simulated_plus_minus_event(scheduled_time);
                }
                ScheduledActionKind::ExecuteClickCount {
                    event,
                    event_time_point,
                } => {
                    self.execute_click_count_event(event, event_time_point);
                }
                ScheduledActionKind::SyntheticButtonRelease { event, click_count } => {
                    if let Some(delegate) = self.delegate.as_mut() {
                        delegate.apple_remote_button(event, false, click_count);
                    }
                }
            }
        }
    }

    /// Returns the number of currently pending delayed actions.
    pub fn pending_action_count(&self) -> usize {
        self.pending_actions.len()
    }
}

impl Drop for AppleRemote {
    fn drop(&mut self) {
        self.stop_listening();
    }
}

/// Application lifecycle delegate trait forwarded by `AppleRemoteApplicationDelegate`.
pub trait ApplicationDelegate: Send {
    fn application_will_become_active(&mut self) {}
    fn application_did_become_active(&mut self) {}
    fn application_will_resign_active(&mut self) {}
    fn application_did_resign_active(&mut self) {}
}

/// Wrapper mirroring `AppleRemoteApplicationDelegate` in `AppleRemote.m` lines 611-666.
///
/// Automatically activates `AppleRemote::shared_remote()` listening when the
/// application becomes active and pauses listening when it resigns active, while
/// forwarding all lifecycle notifications to the wrapped `application_delegate`.
pub struct AppleRemoteApplicationDelegate<D: ApplicationDelegate> {
    application_delegate: Option<D>,
}

impl<D: ApplicationDelegate> AppleRemoteApplicationDelegate<D> {
    /// Creates a new wrapper around an optional original application delegate.
    pub fn new(application_delegate: Option<D>) -> Self {
        Self {
            application_delegate,
        }
    }

    /// Returns a reference to the wrapped original application delegate.
    pub fn application_delegate(&self) -> Option<&D> {
        self.application_delegate.as_ref()
    }

    /// Returns a mutable reference to the wrapped original application delegate.
    pub fn application_delegate_mut(&mut self) -> Option<&mut D> {
        self.application_delegate.as_mut()
    }

    /// Unwraps and returns the original application delegate.
    pub fn into_inner(self) -> Option<D> {
        self.application_delegate
    }

    /// Forwards `applicationWillBecomeActive:`.
    pub fn application_will_become_active(&mut self) {
        if let Some(delegate) = self.application_delegate.as_mut() {
            delegate.application_will_become_active();
        }
    }

    /// Enables listening on `AppleRemote::shared_remote()` and forwards `applicationDidBecomeActive:`.
    pub fn application_did_become_active(&mut self) {
        if let Ok(mut shared) = AppleRemote::shared_remote().lock() {
            let _ = shared.set_listening_to_remote(true);
        }
        if let Some(delegate) = self.application_delegate.as_mut() {
            delegate.application_did_become_active();
        }
    }

    /// Disables listening on `AppleRemote::shared_remote()` and forwards `applicationWillResignActive:`.
    pub fn application_will_resign_active(&mut self) {
        if let Ok(mut shared) = AppleRemote::shared_remote().lock() {
            let _ = shared.set_listening_to_remote(false);
        }
        if let Some(delegate) = self.application_delegate.as_mut() {
            delegate.application_will_resign_active();
        }
    }

    /// Forwards `applicationDidResignActive:`.
    pub fn application_did_resign_active(&mut self) {
        if let Some(delegate) = self.application_delegate.as_mut() {
            delegate.application_did_resign_active();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex as StdMutex};

    #[derive(Clone, Default)]
    struct RecordingDelegate {
        events: Arc<StdMutex<Vec<(AppleRemoteEventIdentifier, bool, u32)>>>,
    }

    impl RecordingDelegate {
        fn snapshot(&self) -> Vec<(AppleRemoteEventIdentifier, bool, u32)> {
            self.events.lock().expect("lock").clone()
        }
    }

    impl AppleRemoteDelegate for RecordingDelegate {
        fn apple_remote_button(
            &mut self,
            button_identifier: AppleRemoteEventIdentifier,
            pressed_down: bool,
            click_count: u32,
        ) {
            self.events
                .lock()
                .expect("lock")
                .push((button_identifier, pressed_down, click_count));
        }
    }

    #[derive(Default)]
    struct MockBackendState {
        opened_exclusive: Option<bool>,
        queue_depth: Option<u32>,
        closed: bool,
    }

    struct MockHidBackend {
        available: bool,
        cookies: Vec<u32>,
        events: VecDeque<HidEvent>,
        state: Arc<StdMutex<MockBackendState>>,
    }

    impl MockHidBackend {
        fn new(
            cookies: Vec<u32>,
            events: Vec<HidEvent>,
            state: Arc<StdMutex<MockBackendState>>,
        ) -> Self {
            Self {
                available: true,
                cookies,
                events: events.into(),
                state,
            }
        }
    }

    impl HidDeviceBackend for MockHidBackend {
        fn find_device(&self, device_name: &str) -> bool {
            self.available && device_name == APPLE_REMOTE_DEVICE_NAME
        }

        fn initialize_cookies(&mut self, device_name: &str) -> VlcResult<Vec<u32>> {
            if !self.find_device(device_name) {
                return Err(VlcError::NotFound(device_name.to_string()));
            }
            Ok(self.cookies.clone())
        }

        fn open_device(
            &mut self,
            _device_name: &str,
            exclusive: bool,
            _cookies: &[u32],
            queue_depth: u32,
        ) -> VlcResult<()> {
            let mut st = self.state.lock().expect("lock");
            st.opened_exclusive = Some(exclusive);
            st.queue_depth = Some(queue_depth);
            st.closed = false;
            Ok(())
        }

        fn close_device(&mut self) {
            self.state.lock().expect("lock").closed = true;
        }

        fn next_event(&mut self) -> Option<HidEvent> {
            self.events.pop_front()
        }
    }

    #[test]
    fn cookie_mappings_and_queue_processing_decode_buttons_and_remote_switch() {
        let recorder = RecordingDelegate::default();
        let backend_state = Arc::new(StdMutex::new(MockBackendState::default()));
        let backend = MockHidBackend::new(
            vec![35, 25, 23, 22, 4, 3, 19, 5],
            vec![
                HidEvent {
                    element_cookie: 19,
                    value: 142,
                    long_value: 0,
                },
                HidEvent {
                    element_cookie: 5,
                    value: 99,
                    long_value: 0,
                },
                HidEvent {
                    element_cookie: 35,
                    value: 1,
                    long_value: 0,
                },
                HidEvent {
                    element_cookie: 25,
                    value: 0,
                    long_value: 0,
                },
                HidEvent {
                    element_cookie: 23,
                    value: 0,
                    long_value: 0,
                },
                HidEvent {
                    element_cookie: 22,
                    value: 0,
                    long_value: 0,
                },
                HidEvent {
                    element_cookie: 4,
                    value: 0,
                    long_value: 0,
                },
                HidEvent {
                    element_cookie: 3,
                    value: 0,
                    long_value: 0,
                },
                HidEvent {
                    element_cookie: 35,
                    value: 0,
                    long_value: 0,
                },
                HidEvent {
                    element_cookie: 25,
                    value: 0,
                    long_value: 0,
                },
                HidEvent {
                    element_cookie: 23,
                    value: 0,
                    long_value: 0,
                },
                HidEvent {
                    element_cookie: 22,
                    value: 0,
                    long_value: 0,
                },
                HidEvent {
                    element_cookie: 4,
                    value: 0,
                    long_value: 0,
                },
                HidEvent {
                    element_cookie: 3,
                    value: 0,
                    long_value: 0,
                },
            ],
            Arc::clone(&backend_state),
        );

        let mut remote = AppleRemote::new();
        remote.set_delegate(Some(Box::new(recorder.clone())));
        remote.set_backend(Box::new(backend));
        remote.start_listening().expect("start_listening");
        assert!(remote.listening_to_remote());
        {
            let st = backend_state.lock().expect("lock");
            assert_eq!(st.opened_exclusive, Some(true));
            assert_eq!(st.queue_depth, Some(APPLE_REMOTE_QUEUE_DEPTH));
            assert!(!st.closed);
        }

        remote.poll_queue_events();

        assert_eq!(remote.remote_id(), 142);
        assert_eq!(
            recorder.snapshot(),
            vec![(AppleRemoteEventIdentifier::Play, true, 1)]
        );
        // "19_" emitted by REMOTE_SWITCH_COOKIE produces an unknown cookie warning
        assert_eq!(remote.logs().len(), 1);
        assert_eq!(remote.logs()[0].level, AppleRemoteLogLevel::Warn);
        remote.stop_listening();
        assert!(!remote.listening_to_remote());
        assert!(backend_state.lock().expect("lock").closed);
    }

    #[test]
    fn backlog_decoding_respects_processes_backlog_flag() {
        let recorder = RecordingDelegate::default();
        let mut remote = AppleRemote::with_profile(CookieMappingProfile::LegacyPre10_15);
        remote.set_delegate(Some(Box::new(recorder.clone())));

        let combined = "33_24_21_20_2_33_24_21_20_2_33_25_21_20_2_33_25_21_20_2_";

        // Default: processes_backlog = false -> only last event emitted with pressed_down = false
        remote.handle_event_with_cookie_string(combined, 1);
        assert_eq!(
            recorder.snapshot(),
            vec![(AppleRemoteEventIdentifier::Left, false, 1)]
        );

        // Enabled: processes_backlog = true -> both events emitted with sum_of_values
        remote.set_processes_backlog(true);
        remote.handle_event_with_cookie_string(combined, 1);
        assert_eq!(
            recorder.snapshot(),
            vec![
                (AppleRemoteEventIdentifier::Left, false, 1),
                (AppleRemoteEventIdentifier::Right, true, 1),
                (AppleRemoteEventIdentifier::Left, true, 1),
            ]
        );
    }

    #[test]
    fn plus_minus_hold_simulation_distinguishes_tap_and_hold() {
        let recorder = RecordingDelegate::default();
        let mut remote = AppleRemote::new();
        remote.set_delegate(Some(Box::new(recorder.clone())));
        assert!(remote.simulates_plus_minus_hold());

        // Short tap: release before 0.4s emits VolumePlus pressed_down = true
        remote.send_remote_button_event(AppleRemoteEventIdentifier::VolumePlus, true);
        assert!(recorder.snapshot().is_empty());
        remote.advance_by_ticks(vlc_tick_from_ms(100));
        remote.send_remote_button_event(AppleRemoteEventIdentifier::VolumePlus, false);
        assert_eq!(
            recorder.snapshot(),
            vec![(AppleRemoteEventIdentifier::VolumePlus, true, 1)]
        );

        // Advancing past 0.4s after release must not trigger a hold
        remote.advance_by_ticks(HOLD_RECOGNITION_TIME_INTERVAL_TICKS);
        assert_eq!(recorder.snapshot().len(), 1);

        // Long hold: pressing VolumeMinus for >= 0.4s emits VolumeMinusHold(true), then (false)
        remote.send_remote_button_event(AppleRemoteEventIdentifier::VolumeMinus, true);
        remote.advance_by_ticks(HOLD_RECOGNITION_TIME_INTERVAL_TICKS);
        remote.send_remote_button_event(AppleRemoteEventIdentifier::VolumeMinus, false);
        assert_eq!(
            recorder.snapshot(),
            vec![
                (AppleRemoteEventIdentifier::VolumePlus, true, 1),
                (AppleRemoteEventIdentifier::VolumeMinusHold, true, 1),
                (AppleRemoteEventIdentifier::VolumeMinusHold, false, 1),
            ]
        );
    }

    #[test]
    fn click_counting_aggregates_rapid_clicks_and_synthesizes_plus_minus_release() {
        let recorder = RecordingDelegate::default();
        let mut remote = AppleRemote::new();
        remote.set_delegate(Some(Box::new(recorder.clone())));
        remote.set_click_counting_enabled(true);
        remote.set_simulates_plus_minus_hold(false);
        assert!(remote.click_counting_enabled());

        // Two rapid Play presses within 0.35s
        remote.send_remote_button_event(AppleRemoteEventIdentifier::Play, true);
        remote.advance_by_ticks(vlc_tick_from_ms(100));
        remote.send_remote_button_event(AppleRemoteEventIdentifier::Play, true);
        assert!(recorder.snapshot().is_empty());

        // Advance past the click-count window (350 ms)
        remote.advance_by_ticks(DEFAULT_MAXIMUM_CLICK_TIME_DIFFERENCE_TICKS);
        assert_eq!(
            recorder.snapshot(),
            vec![(AppleRemoteEventIdentifier::Play, true, 2)]
        );

        // VolumePlus with simulates_plus_minus_hold=false and click counting enabled
        // emits pressed_down=true then synthetic pressed_down=false after 100 ms.
        remote.send_remote_button_event(AppleRemoteEventIdentifier::VolumePlus, true);
        remote.advance_by_ticks(DEFAULT_MAXIMUM_CLICK_TIME_DIFFERENCE_TICKS);
        assert_eq!(
            recorder.snapshot(),
            vec![
                (AppleRemoteEventIdentifier::Play, true, 2),
                (AppleRemoteEventIdentifier::VolumePlus, true, 1),
            ]
        );
        remote.advance_by_ticks(SYNTHETIC_RELEASE_DELAY_TICKS);
        assert_eq!(
            recorder.snapshot(),
            vec![
                (AppleRemoteEventIdentifier::Play, true, 2),
                (AppleRemoteEventIdentifier::VolumePlus, true, 1),
                (AppleRemoteEventIdentifier::VolumePlus, false, 1),
            ]
        );
    }

    #[test]
    fn application_delegate_forwards_lifecycle_calls() {
        #[derive(Default)]
        struct AppState {
            calls: Vec<&'static str>,
        }

        impl ApplicationDelegate for AppState {
            fn application_will_become_active(&mut self) {
                self.calls.push("will_become_active");
            }
            fn application_did_become_active(&mut self) {
                self.calls.push("did_become_active");
            }
            fn application_will_resign_active(&mut self) {
                self.calls.push("will_resign_active");
            }
            fn application_did_resign_active(&mut self) {
                self.calls.push("did_resign_active");
            }
        }

        let mut app_delegate = AppleRemoteApplicationDelegate::new(Some(AppState::default()));
        app_delegate.application_will_become_active();
        app_delegate.application_did_become_active();
        app_delegate.application_will_resign_active();
        app_delegate.application_did_resign_active();

        let inner = app_delegate.into_inner().expect("inner delegate");
        assert_eq!(
            inner.calls,
            vec![
                "will_become_active",
                "did_become_active",
                "will_resign_active",
                "did_resign_active",
            ]
        );
    }
}
