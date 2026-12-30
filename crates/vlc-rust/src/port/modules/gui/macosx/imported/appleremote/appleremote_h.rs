//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/imported/AppleRemote/AppleRemote.h`.
//!
//! Upstream provenance:
//! - Original AppleRemote header: MIT-style license, Copyright (c) 2006 Martin Kahr
//! - VideoLAN changes: GNU General Public License version 2 or later (GPL-2.0-or-later) /
//!   GNU Lesser General Public License version 2.1 or later (LGPL-2.1-or-later),
//!   Copyright (C) 2006-2007 VLC authors and VideoLAN
//!   (Eric Petit <titer@m0k.org>, Felix Kühne <fkuehne at videolan dot org>).
//!
//! This module provides a 100% safe, self-contained Rust representation of the
//! `AppleRemoteEventIdentifier` bitmask enum, `AppleRemote` state and event-dispatch
//! interface, `AppleRemoteDelegate` trait, singleton accessor, and
//! `AppleRemoteApplicationDelegate` wrapper.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Default maximum time difference (seconds) within which consecutive clicks are
/// grouped into a multi-click event.
pub const DEFAULT_MAX_CLICK_COUNT_TIME_DIFFERENCE: f64 = 0.35;

/// Default hold threshold (seconds) when simulating plus/minus hold events.
pub const DEFAULT_PLUS_MINUS_HOLD_THRESHOLD: f64 = 0.35;

/// Event identifiers emitted by the Apple Remote HID interface (`AppleRemoteEventIdentifier`).
///
/// Each variant uses a distinct bit position (`1 << 1` through `1 << 15`) so
/// combinations can be stored in `click_count_enabled_buttons: u32`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u32)]
pub enum AppleRemoteEventIdentifier {
    /// `kRemoteButtonVolume_Plus = 1 << 1`
    VolumePlus = 1 << 1,
    /// `kRemoteButtonVolume_Minus = 1 << 2`
    VolumeMinus = 1 << 2,
    /// `kRemoteButtonMenu = 1 << 3`
    Menu = 1 << 3,
    /// `kRemoteButtonPlay = 1 << 4`
    Play = 1 << 4,
    /// `kRemoteButtonRight = 1 << 5`
    Right = 1 << 5,
    /// `kRemoteButtonLeft = 1 << 6`
    Left = 1 << 6,
    /// `kRemoteButtonRight_Hold = 1 << 7`
    RightHold = 1 << 7,
    /// `kRemoteButtonLeft_Hold = 1 << 8`
    LeftHold = 1 << 8,
    /// `kRemoteButtonMenu_Hold = 1 << 9`
    MenuHold = 1 << 9,
    /// `kRemoteButtonPlay_Sleep = 1 << 10`
    PlaySleep = 1 << 10,
    /// `kRemoteControl_Switched = 1 << 11`
    ControlSwitched = 1 << 11,
    /// `kRemoteButtonVolume_Plus_Hold = 1 << 12`
    VolumePlusHold = 1 << 12,
    /// `kRemoteButtonVolume_Minus_Hold = 1 << 13`
    VolumeMinusHold = 1 << 13,
    /// `k2009RemoteButtonPlay = 1 << 14`
    Remote2009Play = 1 << 14,
    /// `k2009RemoteButtonFullscreen = 1 << 15`
    Remote2009Fullscreen = 1 << 15,
}

impl AppleRemoteEventIdentifier {
    #[allow(non_upper_case_globals)]
    pub const kRemoteButtonVolume_Plus: Self = Self::VolumePlus;
    #[allow(non_upper_case_globals)]
    pub const kRemoteButtonVolume_Minus: Self = Self::VolumeMinus;
    #[allow(non_upper_case_globals)]
    pub const kRemoteButtonMenu: Self = Self::Menu;
    #[allow(non_upper_case_globals)]
    pub const kRemoteButtonPlay: Self = Self::Play;
    #[allow(non_upper_case_globals)]
    pub const kRemoteButtonRight: Self = Self::Right;
    #[allow(non_upper_case_globals)]
    pub const kRemoteButtonLeft: Self = Self::Left;
    #[allow(non_upper_case_globals)]
    pub const kRemoteButtonRight_Hold: Self = Self::RightHold;
    #[allow(non_upper_case_globals)]
    pub const kRemoteButtonLeft_Hold: Self = Self::LeftHold;
    #[allow(non_upper_case_globals)]
    pub const kRemoteButtonMenu_Hold: Self = Self::MenuHold;
    #[allow(non_upper_case_globals)]
    pub const kRemoteButtonPlay_Sleep: Self = Self::PlaySleep;
    #[allow(non_upper_case_globals)]
    pub const kRemoteControl_Switched: Self = Self::ControlSwitched;
    #[allow(non_upper_case_globals)]
    pub const kRemoteButtonVolume_Plus_Hold: Self = Self::VolumePlusHold;
    #[allow(non_upper_case_globals)]
    pub const kRemoteButtonVolume_Minus_Hold: Self = Self::VolumeMinusHold;
    #[allow(non_upper_case_globals)]
    pub const k2009RemoteButtonPlay: Self = Self::Remote2009Play;
    #[allow(non_upper_case_globals)]
    pub const k2009RemoteButtonFullscreen: Self = Self::Remote2009Fullscreen;

    /// All defined `AppleRemoteEventIdentifier` variants in ascending bit order.
    pub const ALL: [Self; 15] = [
        Self::VolumePlus,
        Self::VolumeMinus,
        Self::Menu,
        Self::Play,
        Self::Right,
        Self::Left,
        Self::RightHold,
        Self::LeftHold,
        Self::MenuHold,
        Self::PlaySleep,
        Self::ControlSwitched,
        Self::VolumePlusHold,
        Self::VolumeMinusHold,
        Self::Remote2009Play,
        Self::Remote2009Fullscreen,
    ];

    /// Returns the raw single-bit flag value (`u32`).
    pub const fn bit(self) -> u32 {
        self as u32
    }

    /// Converts a raw single-bit value back into an [`AppleRemoteEventIdentifier`].
    pub const fn from_bits(bits: u32) -> Option<Self> {
        match bits {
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
            x if x == Self::ControlSwitched as u32 => Some(Self::ControlSwitched),
            x if x == Self::VolumePlusHold as u32 => Some(Self::VolumePlusHold),
            x if x == Self::VolumeMinusHold as u32 => Some(Self::VolumeMinusHold),
            x if x == Self::Remote2009Play as u32 => Some(Self::Remote2009Play),
            x if x == Self::Remote2009Fullscreen as u32 => Some(Self::Remote2009Fullscreen),
            _ => None,
        }
    }

    /// Returns the upstream C constant name for this identifier.
    pub const fn as_c_name(self) -> &'static str {
        match self {
            Self::VolumePlus => "kRemoteButtonVolume_Plus",
            Self::VolumeMinus => "kRemoteButtonVolume_Minus",
            Self::Menu => "kRemoteButtonMenu",
            Self::Play => "kRemoteButtonPlay",
            Self::Right => "kRemoteButtonRight",
            Self::Left => "kRemoteButtonLeft",
            Self::RightHold => "kRemoteButtonRight_Hold",
            Self::LeftHold => "kRemoteButtonLeft_Hold",
            Self::MenuHold => "kRemoteButtonMenu_Hold",
            Self::PlaySleep => "kRemoteButtonPlay_Sleep",
            Self::ControlSwitched => "kRemoteControl_Switched",
            Self::VolumePlusHold => "kRemoteButtonVolume_Plus_Hold",
            Self::VolumeMinusHold => "kRemoteButtonVolume_Minus_Hold",
            Self::Remote2009Play => "k2009RemoteButtonPlay",
            Self::Remote2009Fullscreen => "k2009RemoteButtonFullscreen",
        }
    }

    /// Returns `true` if this identifier represents a hold or sleep button event.
    pub const fn is_hold_event(self) -> bool {
        matches!(
            self,
            Self::RightHold
                | Self::LeftHold
                | Self::MenuHold
                | Self::PlaySleep
                | Self::VolumePlusHold
                | Self::VolumeMinusHold
        )
    }

    /// Returns `true` if this identifier corresponds to a 2009 aluminum Apple Remote button.
    pub const fn is_2009_button(self) -> bool {
        matches!(self, Self::Remote2009Play | Self::Remote2009Fullscreen)
    }
}

impl fmt::Display for AppleRemoteEventIdentifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_c_name())
    }
}

/// Delegate trait mirroring `@interface NSObject(NSAppleRemoteDelegate)`.
pub trait AppleRemoteDelegate: Send {
    /// Invoked when an Apple Remote button is pressed or released.
    fn apple_remote_button(
        &mut self,
        button_identifier: AppleRemoteEventIdentifier,
        pressed_down: bool,
        click_count: u32,
    );
}

/// Safe descriptor representing the HID device / queue connection state in place of
/// raw IOKit `IOHIDDeviceInterface**` / `IOHIDQueueInterface**` / `CFRunLoopSourceRef` pointers.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AppleRemoteHidState {
    pub device_id: Option<u32>,
    pub interface_created: bool,
    pub device_open: bool,
    pub queue_active: bool,
    pub run_loop_attached: bool,
}

/// Encapsulates usage of the Apple Remote control (`@interface AppleRemote`).
///
/// Mirrors all properties, private helpers, IOKit lifecycle methods, click-counting
/// logic, and plus/minus hold simulation declared in `AppleRemote.h`.
pub struct AppleRemote {
    hid_state: AppleRemoteHidState,
    all_cookies: Vec<String>,
    cookie_to_button_mapping: HashMap<String, AppleRemoteEventIdentifier>,

    // State for simulating plus/minus hold
    last_event_simulated_hold: bool,
    last_plus_minus_event: Option<AppleRemoteEventIdentifier>,
    last_plus_minus_event_time: f64,

    remote_id: i32,
    last_click_count_event_time: f64,
    last_click_count_event: Option<AppleRemoteEventIdentifier>,
    event_click_count: u32,

    // Public @property fields from AppleRemote.h
    open_in_exclusive_mode: bool,
    click_counting_enabled: bool,
    click_count_enabled_buttons: u32,
    maximum_click_count_time_difference: f64,
    processes_backlog: bool,
    listening_on_app_activate: bool,
    simulates_plus_minus_hold: bool,

    // Optional hardware availability flag for pure-Rust environments
    hardware_present: bool,

    delegate: Option<Box<dyn AppleRemoteDelegate>>,
}

impl fmt::Debug for AppleRemote {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppleRemote")
            .field("remote_id", &self.remote_id)
            .field("remote_available", &self.remote_available())
            .field("listening_to_remote", &self.listening_to_remote())
            .field("open_in_exclusive_mode", &self.open_in_exclusive_mode)
            .field("click_counting_enabled", &self.click_counting_enabled)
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
            .field("has_delegate", &self.delegate.is_some())
            .finish()
    }
}

impl Default for AppleRemote {
    fn default() -> Self {
        Self::new()
    }
}

impl AppleRemote {
    /// Creates a new `AppleRemote` instance with default configuration.
    pub fn new() -> Self {
        Self {
            hid_state: AppleRemoteHidState::default(),
            all_cookies: Vec::new(),
            cookie_to_button_mapping: HashMap::new(),
            last_event_simulated_hold: false,
            last_plus_minus_event: None,
            last_plus_minus_event_time: 0.0,
            remote_id: -1,
            last_click_count_event_time: 0.0,
            last_click_count_event: None,
            event_click_count: 0,
            open_in_exclusive_mode: true,
            click_counting_enabled: false,
            click_count_enabled_buttons: 0,
            maximum_click_count_time_difference: DEFAULT_MAX_CLICK_COUNT_TIME_DIFFERENCE,
            processes_backlog: false,
            listening_on_app_activate: false,
            simulates_plus_minus_hold: false,
            hardware_present: false,
            delegate: None,
        }
    }

    /// Returns the shared singleton `AppleRemote` (`+ (AppleRemote *)sharedRemote`).
    pub fn shared_remote() -> &'static Mutex<AppleRemote> {
        static SHARED_REMOTE: OnceLock<Mutex<AppleRemote>> = OnceLock::new();
        SHARED_REMOTE.get_or_init(|| Mutex::new(AppleRemote::new()))
    }

    /// `@property (readonly) int remoteId;`
    pub fn remote_id(&self) -> i32 {
        self.remote_id
    }

    /// `- (void) setRemoteId: (int) aValue;`
    pub fn set_remote_id(&mut self, value: i32) {
        self.remote_id = value;
    }

    /// Configures whether a simulated/detected Apple Remote HID device is available.
    pub fn set_hardware_present(&mut self, present: bool) {
        self.hardware_present = present;
        if !present {
            self.stop_listening();
        }
    }

    /// `@property (readonly) BOOL remoteAvailable;`
    pub fn remote_available(&self) -> bool {
        self.hardware_present || self.find_apple_remote_device().is_some()
    }

    /// `@property (readwrite) BOOL listeningToRemote;`
    pub fn listening_to_remote(&self) -> bool {
        self.hid_state.device_open && self.hid_state.queue_active
    }

    /// Sets `listeningToRemote`, starting or stopping listening accordingly.
    pub fn set_listening_to_remote(&mut self, value: bool) -> VlcResult<()> {
        if value == self.listening_to_remote() {
            return Ok(());
        }
        if value {
            self.start_listening()
        } else {
            self.stop_listening();
            Ok(())
        }
    }

    /// `@property (readwrite) BOOL openInExclusiveMode;`
    pub fn open_in_exclusive_mode(&self) -> bool {
        self.open_in_exclusive_mode
    }

    pub fn set_open_in_exclusive_mode(&mut self, value: bool) {
        self.open_in_exclusive_mode = value;
    }

    /// `@property (readwrite) BOOL clickCountingEnabled;`
    pub fn click_counting_enabled(&self) -> bool {
        self.click_counting_enabled
    }

    pub fn set_click_counting_enabled(&mut self, value: bool) {
        self.click_counting_enabled = value;
    }

    /// `@property (readwrite) unsigned int clickCountEnabledButtons;`
    pub fn click_count_enabled_buttons(&self) -> u32 {
        self.click_count_enabled_buttons
    }

    pub fn set_click_count_enabled_buttons(&mut self, buttons: u32) {
        self.click_count_enabled_buttons = buttons;
    }

    /// `@property (readwrite) NSTimeInterval maximumClickCountTimeDifference;`
    pub fn maximum_click_count_time_difference(&self) -> f64 {
        self.maximum_click_count_time_difference
    }

    pub fn set_maximum_click_count_time_difference(&mut self, seconds: f64) {
        self.maximum_click_count_time_difference = if seconds.is_finite() && seconds >= 0.0 {
            seconds
        } else {
            0.0
        };
    }

    /// Returns `maximum_click_count_time_difference` converted to [`VlcTick`].
    pub fn maximum_click_count_tick(&self) -> VlcTick {
        let ticks = (self.maximum_click_count_time_difference * (CLOCK_FREQ as f64)).round();
        if ticks.is_finite() && ticks >= 0.0 {
            ticks as VlcTick
        } else {
            0
        }
    }

    /// `@property (readwrite) BOOL processesBacklog;`
    pub fn processes_backlog(&self) -> bool {
        self.processes_backlog
    }

    pub fn set_processes_backlog(&mut self, value: bool) {
        self.processes_backlog = value;
    }

    /// `@property (readwrite) BOOL listeningOnAppActivate;`
    pub fn listening_on_app_activate(&self) -> bool {
        self.listening_on_app_activate
    }

    pub fn set_listening_on_app_activate(&mut self, value: bool) {
        self.listening_on_app_activate = value;
    }

    /// `@property (readwrite) BOOL simulatesPlusMinusHold;`
    pub fn simulates_plus_minus_hold(&self) -> bool {
        self.simulates_plus_minus_hold
    }

    pub fn set_simulates_plus_minus_hold(&mut self, value: bool) {
        self.simulates_plus_minus_hold = value;
    }

    /// Sets the button-event delegate (`@property (readwrite, assign) id delegate;`).
    pub fn set_delegate(&mut self, delegate: Option<Box<dyn AppleRemoteDelegate>>) {
        self.delegate = delegate;
    }

    /// Removes and returns the currently installed delegate, if any.
    pub fn take_delegate(&mut self) -> Option<Box<dyn AppleRemoteDelegate>> {
        self.delegate.take()
    }

    /// Returns a read-only view of the internal HID state.
    pub fn hid_state(&self) -> &AppleRemoteHidState {
        &self.hid_state
    }

    /// Returns all initialized HID cookie strings.
    pub fn all_cookies(&self) -> &[String] {
        &self.all_cookies
    }

    /// `@property (readonly) NSDictionary * cookieToButtonMapping;`
    pub fn cookie_to_button_mapping(&self) -> &HashMap<String, AppleRemoteEventIdentifier> {
        &self.cookie_to_button_mapping
    }

    /// Replaces the cookie-to-button mapping table.
    pub fn set_cookie_to_button_mapping(
        &mut self,
        mapping: HashMap<String, AppleRemoteEventIdentifier>,
    ) {
        self.all_cookies = mapping.keys().cloned().collect();
        self.all_cookies.sort();
        self.cookie_to_button_mapping = mapping;
    }

    /// `- (IBAction) startListening: (id) sender;`
    ///
    /// Opens the HID device, initializes cookies, and activates the event queue.
    pub fn start_listening(&mut self) -> VlcResult<()> {
        if self.listening_to_remote() {
            return Ok(());
        }

        let Some(device_id) = self.find_apple_remote_device() else {
            return Err(VlcError::NotFound(
                "no Apple Remote HID device available".to_string(),
            ));
        };

        if !self.create_interface_for_device(device_id) {
            return Err(VlcError::Generic(
                "failed to create Apple Remote HID interface".to_string(),
            ));
        }

        if !self.initialize_cookies() {
            self.stop_listening();
            return Err(VlcError::Generic(
                "failed to initialize Apple Remote HID cookies".to_string(),
            ));
        }

        if !self.open_device() {
            self.stop_listening();
            return Err(VlcError::Io(
                "failed to open Apple Remote HID device".to_string(),
            ));
        }

        Ok(())
    }

    /// `- (IBAction) stopListening: (id) sender;`
    pub fn stop_listening(&mut self) {
        self.hid_state.run_loop_attached = false;
        self.hid_state.queue_active = false;
        self.hid_state.device_open = false;
        self.hid_state.interface_created = false;
        self.hid_state.device_id = None;
        self.last_event_simulated_hold = false;
        self.last_plus_minus_event = None;
        self.last_click_count_event = None;
        self.event_click_count = 0;
    }

    /// `- (io_object_t) findAppleRemoteDevice;`
    pub fn find_apple_remote_device(&self) -> Option<u32> {
        if self.hardware_present {
            Some(self.hid_state.device_id.unwrap_or(1))
        } else {
            None
        }
    }

    /// `- (IOHIDDeviceInterface**) createInterfaceForDevice: (io_object_t) hidDevice;`
    pub fn create_interface_for_device(&mut self, hid_device: u32) -> bool {
        if !self.hardware_present || hid_device == 0 {
            return false;
        }
        self.hid_state.device_id = Some(hid_device);
        self.hid_state.interface_created = true;
        true
    }

    /// `- (BOOL) initializeCookies;`
    ///
    /// Populates the default cookie-to-button mapping when empty and records
    /// sorted cookie identifiers in `all_cookies`.
    pub fn initialize_cookies(&mut self) -> bool {
        if !self.hid_state.interface_created {
            return false;
        }

        if self.cookie_to_button_mapping.is_empty() {
            let defaults = [
                ("31_29_28_18_", AppleRemoteEventIdentifier::VolumePlus),
                ("31_30_28_18_", AppleRemoteEventIdentifier::VolumeMinus),
                ("31_20_18_31_20_18_", AppleRemoteEventIdentifier::Menu),
                ("31_21_18_31_21_18_", AppleRemoteEventIdentifier::Play),
                ("31_22_18_31_22_18_", AppleRemoteEventIdentifier::Right),
                ("31_23_18_31_23_18_", AppleRemoteEventIdentifier::Left),
                ("31_19_18_4_2_", AppleRemoteEventIdentifier::RightHold),
                ("31_19_18_3_2_", AppleRemoteEventIdentifier::LeftHold),
                ("31_19_18_31_19_18_", AppleRemoteEventIdentifier::MenuHold),
                ("35_31_19_18_35_31_19_18_", AppleRemoteEventIdentifier::PlaySleep),
                ("19_", AppleRemoteEventIdentifier::ControlSwitched),
                (
                    "33_21_20_15_12_2_",
                    AppleRemoteEventIdentifier::Remote2009Play,
                ),
                (
                    "33_21_20_16_12_2_",
                    AppleRemoteEventIdentifier::Remote2009Fullscreen,
                ),
            ];
            for (cookie, event) in defaults {
                self.cookie_to_button_mapping
                    .insert(cookie.to_string(), event);
            }
        }

        self.all_cookies = self.cookie_to_button_mapping.keys().cloned().collect();
        self.all_cookies.sort();
        !self.all_cookies.is_empty()
    }

    /// `- (BOOL) openDevice;`
    pub fn open_device(&mut self) -> bool {
        if !self.hid_state.interface_created || self.all_cookies.is_empty() {
            return false;
        }
        self.hid_state.device_open = true;
        self.hid_state.queue_active = true;
        self.hid_state.run_loop_attached = true;
        true
    }

    /// `- (void) handleEventWithCookieString: (NSString*) cookieString sumOfValues: (SInt32) sumOfValues;`
    pub fn handle_event_with_cookie_string(&mut self, cookie_string: &str, sum_of_values: i32) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        self.handle_event_with_cookie_string_at(cookie_string, sum_of_values, now);
    }

    /// Deterministic timestamped variant of [`Self::handle_event_with_cookie_string`].
    pub fn handle_event_with_cookie_string_at(
        &mut self,
        cookie_string: &str,
        sum_of_values: i32,
        event_time_sec: f64,
    ) {
        if cookie_string.is_empty() {
            return;
        }

        let Some(&button_id) = self.cookie_to_button_mapping.get(cookie_string) else {
            return;
        };

        // Remote ID switch events carry the paired remote ID in `sum_of_values`.
        if button_id == AppleRemoteEventIdentifier::ControlSwitched {
            self.set_remote_id(sum_of_values);
        }

        let pressed_down = sum_of_values > 0;
        let dispatched_button = self.resolve_plus_minus_hold(button_id, pressed_down, event_time_sec);
        let Some(effective_button) = dispatched_button else {
            return;
        };

        let click_count = self.compute_click_count(effective_button, pressed_down, event_time_sec);

        if let Some(delegate) = self.delegate.as_mut() {
            delegate.apple_remote_button(effective_button, pressed_down, click_count);
        }
    }

    fn resolve_plus_minus_hold(
        &mut self,
        button_id: AppleRemoteEventIdentifier,
        pressed_down: bool,
        event_time_sec: f64,
    ) -> Option<AppleRemoteEventIdentifier> {
        if !self.simulates_plus_minus_hold {
            return Some(button_id);
        }

        let is_plus_or_minus = matches!(
            button_id,
            AppleRemoteEventIdentifier::VolumePlus | AppleRemoteEventIdentifier::VolumeMinus
        );
        if !is_plus_or_minus {
            return Some(button_id);
        }

        if pressed_down {
            if self.last_plus_minus_event == Some(button_id)
                && (event_time_sec - self.last_plus_minus_event_time)
                    >= DEFAULT_PLUS_MINUS_HOLD_THRESHOLD
            {
                self.last_event_simulated_hold = true;
                return Some(match button_id {
                    AppleRemoteEventIdentifier::VolumePlus => {
                        AppleRemoteEventIdentifier::VolumePlusHold
                    }
                    AppleRemoteEventIdentifier::VolumeMinus => {
                        AppleRemoteEventIdentifier::VolumeMinusHold
                    }
                    other => other,
                });
            }
            self.last_plus_minus_event = Some(button_id);
            self.last_plus_minus_event_time = event_time_sec;
            self.last_event_simulated_hold = false;
            Some(button_id)
        } else if self.last_event_simulated_hold {
            self.last_event_simulated_hold = false;
            self.last_plus_minus_event = None;
            Some(match button_id {
                AppleRemoteEventIdentifier::VolumePlus => {
                    AppleRemoteEventIdentifier::VolumePlusHold
                }
                AppleRemoteEventIdentifier::VolumeMinus => {
                    AppleRemoteEventIdentifier::VolumeMinusHold
                }
                other => other,
            })
        } else {
            self.last_plus_minus_event = None;
            Some(button_id)
        }
    }

    fn compute_click_count(
        &mut self,
        button_id: AppleRemoteEventIdentifier,
        pressed_down: bool,
        event_time_sec: f64,
    ) -> u32 {
        let button_enabled = (self.click_count_enabled_buttons & button_id.bit()) != 0;
        if !self.click_counting_enabled || !button_enabled {
            self.last_click_count_event = None;
            self.event_click_count = 0;
            return 1;
        }

        if !pressed_down {
            return self.event_click_count.max(1);
        }

        let within_window = self.last_click_count_event == Some(button_id)
            && (event_time_sec - self.last_click_count_event_time)
                <= self.maximum_click_count_time_difference;

        if within_window {
            self.event_click_count = self.event_click_count.saturating_add(1);
        } else {
            self.event_click_count = 1;
        }

        self.last_click_count_event = Some(button_id);
        self.last_click_count_event_time = event_time_sec;
        self.event_click_count
    }
}

/// Forwarding trait mirroring `id<NSApplicationDelegate>` wrapped by
/// `AppleRemoteApplicationDelegate`.
pub trait ApplicationDelegate: Send {
    fn application_did_become_active(&mut self) {}
    fn application_will_resign_active(&mut self) {}
}

/// Application delegate wrapper (`@interface AppleRemoteApplicationDelegate`)
/// that starts and stops `AppleRemote` listening on application focus transitions
/// and forwards events to the wrapped application delegate.
pub struct AppleRemoteApplicationDelegate {
    application_delegate: Option<Box<dyn ApplicationDelegate>>,
}

impl Default for AppleRemoteApplicationDelegate {
    fn default() -> Self {
        Self::init_with_application_delegate(None)
    }
}

impl AppleRemoteApplicationDelegate {
    /// `- (id) initWithApplicationDelegate: (id) delegate;`
    pub fn init_with_application_delegate(
        delegate: Option<Box<dyn ApplicationDelegate>>,
    ) -> Self {
        Self {
            application_delegate: delegate,
        }
    }

    /// `- (id) applicationDelegate;`
    pub fn application_delegate(&self) -> Option<&dyn ApplicationDelegate> {
        self.application_delegate.as_deref()
    }

    /// Mutable access to the wrapped application delegate.
    pub fn application_delegate_mut(&mut self) -> Option<&mut (dyn ApplicationDelegate + 'static)> {
        self.application_delegate.as_deref_mut()
    }

    /// Handles `applicationDidBecomeActive:` by starting remote listening if enabled
    /// and forwarding to the wrapped delegate.
    pub fn application_did_become_active(&mut self, remote: &mut AppleRemote) -> VlcResult<()> {
        if let Some(delegate) = self.application_delegate.as_mut() {
            delegate.application_did_become_active();
        }
        if remote.listening_on_app_activate() {
            remote.start_listening()?;
        }
        Ok(())
    }

    /// Handles `applicationWillResignActive:` by stopping remote listening if enabled
    /// and forwarding to the wrapped delegate.
    pub fn application_will_resign_active(&mut self, remote: &mut AppleRemote) {
        if let Some(delegate) = self.application_delegate.as_mut() {
            delegate.application_will_resign_active();
        }
        if remote.listening_on_app_activate() {
            remote.stop_listening();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::{Arc, Mutex as StdMutex};

    #[derive(Clone, Default)]
    struct RecordingDelegate {
        events: Arc<StdMutex<Vec<(AppleRemoteEventIdentifier, bool, u32)>>>,
    }

    impl AppleRemoteDelegate for RecordingDelegate {
        fn apple_remote_button(
            &mut self,
            button_identifier: AppleRemoteEventIdentifier,
            pressed_down: bool,
            click_count: u32,
        ) {
            if let Ok(mut guard) = self.events.lock() {
                guard.push((button_identifier, pressed_down, click_count));
            }
        }
    }

    #[derive(Default)]
    struct DummyAppDelegate {
        active_calls: Arc<AtomicU32>,
        resign_calls: Arc<AtomicU32>,
    }

    impl ApplicationDelegate for DummyAppDelegate {
        fn application_did_become_active(&mut self) {
            self.active_calls.fetch_add(1, Ordering::SeqCst);
        }
        fn application_will_resign_active(&mut self) {
            self.resign_calls.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn test_event_identifier_bits_and_roundtrip() {
        let mut mask = 0u32;
        for &ident in &AppleRemoteEventIdentifier::ALL {
            let bit = ident.bit();
            assert_eq!(bit.count_ones(), 1);
            assert_eq!(mask & bit, 0, "duplicate bit for {ident}");
            mask |= bit;
            assert_eq!(AppleRemoteEventIdentifier::from_bits(bit), Some(ident));
        }
        assert_eq!(AppleRemoteEventIdentifier::kRemoteButtonVolume_Plus.bit(), 1 << 1);
        assert_eq!(AppleRemoteEventIdentifier::k2009RemoteButtonFullscreen.bit(), 1 << 15);
        assert_eq!(AppleRemoteEventIdentifier::from_bits(0), None);
        assert_eq!(AppleRemoteEventIdentifier::from_bits(1), None);
        assert!(AppleRemoteEventIdentifier::RightHold.is_hold_event());
        assert!(!AppleRemoteEventIdentifier::Play.is_hold_event());
        assert!(AppleRemoteEventIdentifier::Remote2009Play.is_2009_button());
    }

    #[test]
    fn test_listening_lifecycle_and_remote_id() {
        let mut remote = AppleRemote::new();
        assert!(!remote.remote_available());
        assert!(remote.start_listening().is_err());

        remote.set_hardware_present(true);
        assert!(remote.remote_available());
        assert!(remote.start_listening().is_ok());
        assert!(remote.listening_to_remote());
        assert!(!remote.cookie_to_button_mapping().is_empty());

        remote.handle_event_with_cookie_string_at("19_", 42, 1.0);
        assert_eq!(remote.remote_id(), 42);

        remote.stop_listening();
        assert!(!remote.listening_to_remote());
    }

    #[test]
    fn test_click_counting_and_plus_minus_hold() {
        let events = Arc::new(StdMutex::new(Vec::new()));
        let mut remote = AppleRemote::new();
        remote.set_hardware_present(true);
        remote.start_listening().unwrap();
        remote.set_click_counting_enabled(true);
        remote.set_click_count_enabled_buttons(AppleRemoteEventIdentifier::Play.bit());
        remote.set_maximum_click_count_time_difference(0.4);
        remote.set_simulates_plus_minus_hold(true);
        remote.set_delegate(Some(Box::new(RecordingDelegate {
            events: Arc::clone(&events),
        })));

        // Double click on Play within 0.4s window
        remote.handle_event_with_cookie_string_at("31_21_18_31_21_18_", 1, 10.0);
        remote.handle_event_with_cookie_string_at("31_21_18_31_21_18_", 0, 10.05);
        remote.handle_event_with_cookie_string_at("31_21_18_31_21_18_", 1, 10.2);

        // Simulated VolumePlus hold across >= 0.35s
        remote.handle_event_with_cookie_string_at("31_29_28_18_", 1, 11.0);
        remote.handle_event_with_cookie_string_at("31_29_28_18_", 1, 11.5);
        remote.handle_event_with_cookie_string_at("31_29_28_18_", 0, 11.6);

        let recorded = events.lock().unwrap().clone();
        assert_eq!(
            recorded,
            vec![
                (AppleRemoteEventIdentifier::Play, true, 1),
                (AppleRemoteEventIdentifier::Play, false, 1),
                (AppleRemoteEventIdentifier::Play, true, 2),
                (AppleRemoteEventIdentifier::VolumePlus, true, 1),
                (AppleRemoteEventIdentifier::VolumePlusHold, true, 1),
                (AppleRemoteEventIdentifier::VolumePlusHold, false, 1),
            ]
        );
    }

    #[test]
    fn test_application_delegate_forwarding_and_singleton() {
        let mut remote = AppleRemote::new();
        remote.set_hardware_present(true);
        remote.set_listening_on_app_activate(true);

        let active_calls = Arc::new(AtomicU32::new(0));
        let resign_calls = Arc::new(AtomicU32::new(0));
        let mut app_delegate =
            AppleRemoteApplicationDelegate::init_with_application_delegate(Some(Box::new(
                DummyAppDelegate {
                    active_calls: Arc::clone(&active_calls),
                    resign_calls: Arc::clone(&resign_calls),
                },
            )));
        assert!(app_delegate.application_delegate().is_some());
        assert!(app_delegate.application_delegate_mut().is_some());

        app_delegate.application_did_become_active(&mut remote).unwrap();
        assert!(remote.listening_to_remote());
        assert_eq!(active_calls.load(Ordering::SeqCst), 1);

        app_delegate.application_will_resign_active(&mut remote);
        assert!(!remote.listening_to_remote());
        assert_eq!(resign_calls.load(Ordering::SeqCst), 1);

        let shared = AppleRemote::shared_remote();
        assert_eq!(shared.lock().unwrap().remote_id(), -1);
    }
}
