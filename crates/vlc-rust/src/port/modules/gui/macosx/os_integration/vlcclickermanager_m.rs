//! Pure-Rust port of `modules/gui/macosx/os-integration/VLCClickerManager.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/os-integration/VLCClickerManager.m` (and `VLCClickerManager.h`)
//! - Copyright (C) 2011-2019 Felix Paul Kühne
//! - License: GPL-2.0-or-later
//!
//! Manages macOS hardware media key taps (`SPMediaKeyTap`) and Apple Remote
//! input events (`AppleRemote`), translating them into player, play-queue,
//! system volume, and system sleep actions.

use std::collections::HashMap;

use crate::prelude::*;

/// Configuration key enabling macOS hardware media key support.
pub const CONF_MACOSX_MEDIAKEYS: &str = "macosx-mediakeys";
/// Configuration key enabling Apple Remote support.
pub const CONF_MACOSX_APPLEREMOTE: &str = "macosx-appleremote";
/// Configuration key selecting system volume vs VLC volume for Apple Remote +/-.
pub const CONF_MACOSX_APPLEREMOTE_SYSVOL: &str = "macosx-appleremote-sysvol";
/// Configuration key selecting short jump vs prev/next item for Apple Remote left/right.
pub const CONF_MACOSX_APPLEREMOTE_PREVNEXT: &str = "macosx-appleremote-prevnext";

/// VLC notification emitted when core configuration changes.
pub const NOTIFICATION_VLC_CONFIG_CHANGED: &str = "VLCConfigurationChangedNotification";
/// VLC notification emitted when items are added to the play queue.
pub const NOTIFICATION_PLAY_QUEUE_ITEMS_ADDED: &str = "VLCPlayQueueItemsAdded";
/// VLC notification emitted when items are removed from the play queue.
pub const NOTIFICATION_PLAY_QUEUE_ITEMS_REMOVED: &str = "VLCPlayQueueItemsRemoved";
/// AppKit notification emitted when the application becomes active.
pub const NOTIFICATION_APP_DID_BECOME_ACTIVE: &str = "NSApplicationDidBecomeActiveNotification";
/// AppKit notification emitted when the application resigns active status.
pub const NOTIFICATION_APP_DID_RESIGN_ACTIVE: &str = "NSApplicationDidResignActiveNotification";

/// Cooldown after a media-key repeat jump (`0.25` seconds in `VLCClickerManager.m`).
pub const MEDIA_KEY_JUMP_COOLDOWN_TICK: VlcTick = vlc_tick_from_ms(250);
/// Repeat interval while holding an Apple Remote directional or volume button (`0.25` seconds).
pub const REMOTE_HOLD_REPEAT_INTERVAL_TICK: VlcTick = vlc_tick_from_ms(250);

/// Default system volume step up (`1/16`, matching `kVLCSystemVolumeIncreaseDefault`).
pub const VLC_SYSTEM_VOLUME_INCREASE_DEFAULT: f32 = 0.0625;
/// Default system volume step down (`-1/16`, matching `kVLCSystemVolumeDecreaseDefault`).
pub const VLC_SYSTEM_VOLUME_DECREASE_DEFAULT: f32 = -0.0625;

/// AppleScript command executed for `kRemoteButtonPlay_Sleep`.
pub const APPLE_SLEEP_SCRIPT: &str = "tell application \"System Events\" to sleep";

/// `NSEventTypeSystemDefined` value on macOS.
pub const NS_EVENT_TYPE_SYSTEM_DEFINED: u32 = 14;
/// `SPSystemDefinedEventMediaKeys` subtype from `SPMediaKeyTap.h`.
pub const SP_SYSTEM_DEFINED_EVENT_MEDIA_KEYS: i16 = 8;

/// `NX_KEYTYPE_PLAY` from `<IOKit/hidsystem/ev_keymap.h>`.
pub const NX_KEYTYPE_PLAY: i32 = 16;
/// `NX_KEYTYPE_NEXT` from `<IOKit/hidsystem/ev_keymap.h>`.
pub const NX_KEYTYPE_NEXT: i32 = 17;
/// `NX_KEYTYPE_PREVIOUS` from `<IOKit/hidsystem/ev_keymap.h>`.
pub const NX_KEYTYPE_PREVIOUS: i32 = 18;
/// `NX_KEYTYPE_FAST` from `<IOKit/hidsystem/ev_keymap.h>`.
pub const NX_KEYTYPE_FAST: i32 = 19;
/// `NX_KEYTYPE_REWIND` from `<IOKit/hidsystem/ev_keymap.h>`.
pub const NX_KEYTYPE_REWIND: i32 = 20;

/// Key-down state byte (`0x0A`) in `NSEvent.data1` key flags (`((keyFlags & 0xFF00) >> 8) == 0xA`).
pub const MEDIA_KEY_STATE_DOWN_BYTE: u32 = 0x0A;

/// Log severity emitted by `VLCClickerManager`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ClickerLogLevel {
    Debug,
    Warn,
}

/// Apple Remote button event identifiers from `AppleRemote.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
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
    ControlSwitched = 1 << 11,
    VolumePlusHold = 1 << 12,
    VolumeMinusHold = 1 << 13,
    Play2009 = 1 << 14,
    Fullscreen2009 = 1 << 15,
}

impl AppleRemoteEventIdentifier {
    /// Converts a raw bitmask value into an `AppleRemoteEventIdentifier`.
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
            x if x == Self::Play2009 as u32 => Some(Self::Play2009),
            x if x == Self::Fullscreen2009 as u32 => Some(Self::Fullscreen2009),
            _ => None,
        }
    }

    /// Returns the underlying bitflag integer.
    pub const fn as_u32(self) -> u32 {
        self as u32
    }
}

/// System-defined `NSEvent` payload delivered by `SPMediaKeyTap`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MediaKeyEvent {
    pub event_type: u32,
    pub subtype: i16,
    pub data1: i64,
}

impl MediaKeyEvent {
    /// Creates a standard media key `NSEvent` from type, subtype, and raw `data1`.
    pub const fn new(event_type: u32, subtype: i16, data1: i64) -> Self {
        Self {
            event_type,
            subtype,
            data1,
        }
    }

    /// Builds an `NSEvent` with `NS_EVENT_TYPE_SYSTEM_DEFINED` and `SP_SYSTEM_DEFINED_EVENT_MEDIA_KEYS`
    /// from `(key_code, key_down, key_repeat)`.
    pub const fn from_media_key(key_code: i32, key_down: bool, key_repeat: bool) -> Self {
        let state_byte: u32 = if key_down {
            MEDIA_KEY_STATE_DOWN_BYTE
        } else {
            0x0B
        };
        let repeat_bit: u32 = if key_repeat { 1 } else { 0 };
        let key_flags: u32 = (state_byte << 8) | repeat_bit;
        let raw_data1: u32 = (((key_code as u32) & 0xFFFF) << 16) | (key_flags & 0xFFFF);
        Self {
            event_type: NS_EVENT_TYPE_SYSTEM_DEFINED,
            subtype: SP_SYSTEM_DEFINED_EVENT_MEDIA_KEYS,
            data1: raw_data1 as i64,
        }
    }

    /// Validates event type/subtype and decodes `keyCode`, `keyFlags`, `keyState`, and `keyRepeat`.
    pub fn decode(&self) -> VlcResult<DecodedMediaKeyEvent> {
        if self.event_type != NS_EVENT_TYPE_SYSTEM_DEFINED
            || self.subtype != SP_SYSTEM_DEFINED_EVENT_MEDIA_KEYS
        {
            return Err(VlcError::InvalidArg(format!(
                "expected system-defined media key event (type={}, subtype={}), got (type={}, subtype={})",
                NS_EVENT_TYPE_SYSTEM_DEFINED,
                SP_SYSTEM_DEFINED_EVENT_MEDIA_KEYS,
                self.event_type,
                self.subtype
            )));
        }

        let raw = self.data1 as u32;
        let key_code = ((raw & 0xFFFF_0000) >> 16) as i32;
        let key_flags = raw & 0x0000_FFFF;
        let key_state = if ((key_flags & 0xFF00) >> 8) == MEDIA_KEY_STATE_DOWN_BYTE {
            1
        } else {
            0
        };
        let key_repeat = (key_flags & 0x1) as i32;

        Ok(DecodedMediaKeyEvent {
            key_code,
            key_flags,
            key_state,
            key_repeat,
        })
    }
}

/// Decoded bitfields from `MediaKeyEvent::data1`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DecodedMediaKeyEvent {
    pub key_code: i32,
    pub key_flags: u32,
    /// `1` when key-down (`0xA`), `0` when key-up.
    pub key_state: i32,
    /// `1` when auto-repeating, `0` otherwise.
    pub key_repeat: i32,
}

/// Tracked state of the `SPMediaKeyTap` controller.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MediaKeyTapState {
    pub watching: bool,
}

/// Tracked state of the `AppleRemote` controller.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AppleRemoteState {
    pub click_count_enabled_buttons: u32,
    pub listening: bool,
}

/// Delayed selector scheduled via `performSelector:withObject:afterDelay:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ScheduledSelector {
    ResetMediaKeyJump,
    ExecuteHoldAction(AppleRemoteEventIdentifier),
}

/// Pending scheduled callback with its target trigger tick.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ScheduledTask {
    pub fire_at: VlcTick,
    pub selector: ScheduledSelector,
}

/// Host environment abstraction replacing Objective-C singletons and C core globals.
pub trait ClickerHost {
    /// Returns whether `getIntf()` is non-null.
    fn has_intf(&self) -> bool;
    /// Mirrors `var_InheritBool(getIntf(), key)`.
    fn var_inherit_bool(&self, key: &str) -> bool;
    /// Mirrors `config_GetInt(key)`.
    fn config_get_int(&self, key: &str) -> i64;
    /// Mirrors `VLCMain.sharedInstance.playQueueController.playQueueModel.numberOfPlayQueueItems`.
    fn number_of_play_queue_items(&self) -> usize;

    /// Mirrors `[_mediaKeyController startWatchingMediaKeys]`.
    fn start_watching_media_keys(&mut self) -> bool;
    /// Mirrors `[_mediaKeyController stopWatchingMediaKeys]`.
    fn stop_watching_media_keys(&mut self);

    /// Mirrors `[_remote startListening:self]`.
    fn apple_remote_start_listening(&mut self);
    /// Mirrors `[_remote stopListening:self]`.
    fn apple_remote_stop_listening(&mut self);

    /// Mirrors `[_playerController togglePlayPause]`.
    fn toggle_play_pause(&mut self);
    /// Mirrors `[_playerController toggleFullscreen]`.
    fn toggle_fullscreen(&mut self);
    /// Mirrors `[_playerController jumpForwardShort]`.
    fn jump_forward_short(&mut self);
    /// Mirrors `[_playerController jumpBackwardShort]`.
    fn jump_backward_short(&mut self);
    /// Mirrors `[_playerController incrementVolume]`.
    fn increment_volume(&mut self);
    /// Mirrors `[_playerController decrementVolume]`.
    fn decrement_volume(&mut self);
    /// Mirrors `[_playerController displayPosition]`.
    fn display_position(&mut self);

    /// Mirrors `[_playQueueController playNextItem]`.
    fn play_next_item(&mut self);
    /// Mirrors `[_playQueueController playPreviousItem]`.
    fn play_previous_item(&mut self);

    /// Mirrors `[VLCSystemVolume changeSystemVolume:amount]`.
    fn change_system_volume(&mut self, amount: f32) -> bool;
    /// Mirrors `[[NSAppleScript alloc] initWithSource:source]` + `executeAndReturnError:`.
    fn execute_apple_script(&mut self, source: &str) -> bool;

    /// Mirrors `msg_Dbg` / `msg_Warn`.
    fn log(&mut self, level: ClickerLogLevel, message: &str);
}

/// Actions recorded by [`RecordingClickerHost`] for verification and testing.
#[derive(Debug, Clone, PartialEq)]
pub enum RecordedAction {
    StartWatchingMediaKeys(bool),
    StopWatchingMediaKeys,
    AppleRemoteStartListening,
    AppleRemoteStopListening,
    TogglePlayPause,
    ToggleFullscreen,
    JumpForwardShort,
    JumpBackwardShort,
    IncrementVolume,
    DecrementVolume,
    DisplayPosition,
    PlayNextItem,
    PlayPreviousItem,
    ChangeSystemVolume(f32),
    ExecuteAppleScript(String),
    Log(ClickerLogLevel, String),
}

/// Deterministic in-memory [`ClickerHost`] implementation.
#[derive(Debug, Clone)]
pub struct RecordingClickerHost {
    pub intf_present: bool,
    pub bool_vars: HashMap<String, bool>,
    pub int_configs: HashMap<String, i64>,
    pub play_queue_items: usize,
    pub media_key_tap_allow_start: bool,
    pub system_volume_ok: bool,
    pub apple_script_ok: bool,
    pub actions: Vec<RecordedAction>,
}

impl Default for RecordingClickerHost {
    fn default() -> Self {
        Self {
            intf_present: true,
            bool_vars: HashMap::new(),
            int_configs: HashMap::new(),
            play_queue_items: 0,
            media_key_tap_allow_start: true,
            system_volume_ok: true,
            apple_script_ok: true,
            actions: Vec::new(),
        }
    }
}

impl ClickerHost for RecordingClickerHost {
    fn has_intf(&self) -> bool {
        self.intf_present
    }

    fn var_inherit_bool(&self, key: &str) -> bool {
        self.bool_vars.get(key).copied().unwrap_or(false)
    }

    fn config_get_int(&self, key: &str) -> i64 {
        self.int_configs.get(key).copied().unwrap_or(0)
    }

    fn number_of_play_queue_items(&self) -> usize {
        self.play_queue_items
    }

    fn start_watching_media_keys(&mut self) -> bool {
        let ok = self.media_key_tap_allow_start;
        self.actions.push(RecordedAction::StartWatchingMediaKeys(ok));
        ok
    }

    fn stop_watching_media_keys(&mut self) {
        self.actions.push(RecordedAction::StopWatchingMediaKeys);
    }

    fn apple_remote_start_listening(&mut self) {
        self.actions.push(RecordedAction::AppleRemoteStartListening);
    }

    fn apple_remote_stop_listening(&mut self) {
        self.actions.push(RecordedAction::AppleRemoteStopListening);
    }

    fn toggle_play_pause(&mut self) {
        self.actions.push(RecordedAction::TogglePlayPause);
    }

    fn toggle_fullscreen(&mut self) {
        self.actions.push(RecordedAction::ToggleFullscreen);
    }

    fn jump_forward_short(&mut self) {
        self.actions.push(RecordedAction::JumpForwardShort);
    }

    fn jump_backward_short(&mut self) {
        self.actions.push(RecordedAction::JumpBackwardShort);
    }

    fn increment_volume(&mut self) {
        self.actions.push(RecordedAction::IncrementVolume);
    }

    fn decrement_volume(&mut self) {
        self.actions.push(RecordedAction::DecrementVolume);
    }

    fn display_position(&mut self) {
        self.actions.push(RecordedAction::DisplayPosition);
    }

    fn play_next_item(&mut self) {
        self.actions.push(RecordedAction::PlayNextItem);
    }

    fn play_previous_item(&mut self) {
        self.actions.push(RecordedAction::PlayPreviousItem);
    }

    fn change_system_volume(&mut self, amount: f32) -> bool {
        self.actions.push(RecordedAction::ChangeSystemVolume(amount));
        self.system_volume_ok
    }

    fn execute_apple_script(&mut self, source: &str) -> bool {
        self.actions
            .push(RecordedAction::ExecuteAppleScript(source.to_string()));
        self.apple_script_ok
    }

    fn log(&mut self, level: ClickerLogLevel, message: &str) {
        self.actions
            .push(RecordedAction::Log(level, message.to_string()));
    }
}

/// Pure-Rust port of `VLCClickerManager`.
#[derive(Debug, Clone)]
pub struct VlcClickerManager {
    media_key_support: bool,
    mediakey_just_jumped: bool,
    media_key_controller: Option<MediaKeyTapState>,
    media_key_trap_enabled: bool,
    remote: Option<AppleRemoteState>,
    remote_button_hold: bool,
    registered_notifications: Vec<&'static str>,
    pending_tasks: Vec<ScheduledTask>,
}

impl VlcClickerManager {
    /// Mirrors `-[VLCClickerManager init]`.
    pub fn new(host: &dyn ClickerHost) -> Self {
        let media_key_support = host.var_inherit_bool(CONF_MACOSX_MEDIAKEYS);
        let media_key_controller = if media_key_support {
            Some(MediaKeyTapState::default())
        } else {
            None
        };

        let remote = Some(AppleRemoteState {
            click_count_enabled_buttons: AppleRemoteEventIdentifier::Play.as_u32(),
            listening: false,
        });

        let registered_notifications = vec![
            NOTIFICATION_VLC_CONFIG_CHANGED,
            NOTIFICATION_PLAY_QUEUE_ITEMS_ADDED,
            NOTIFICATION_PLAY_QUEUE_ITEMS_REMOVED,
            NOTIFICATION_APP_DID_BECOME_ACTIVE,
            NOTIFICATION_APP_DID_RESIGN_ACTIVE,
        ];

        Self {
            media_key_support,
            mediakey_just_jumped: false,
            media_key_controller,
            media_key_trap_enabled: false,
            remote,
            remote_button_hold: false,
            registered_notifications,
            pending_tasks: Vec::new(),
        }
    }

    /// Mirrors `-[VLCClickerManager dealloc]`.
    pub fn dealloc(&mut self) {
        self.media_key_controller = None;
        self.remote = None;
        self.registered_notifications.clear();
        self.pending_tasks.clear();
        self.remote_button_hold = false;
        self.media_key_trap_enabled = false;
    }

    /// Returns whether media key support is currently enabled in configuration.
    pub const fn media_key_support(&self) -> bool {
        self.media_key_support
    }

    /// Returns whether the media key jump cooldown flag is currently set.
    pub const fn media_key_just_jumped(&self) -> bool {
        self.mediakey_just_jumped
    }

    /// Returns whether the media key tap is currently active.
    pub const fn media_key_trap_enabled(&self) -> bool {
        self.media_key_trap_enabled
    }

    /// Returns the current `SPMediaKeyTap` state, if instantiated.
    pub const fn media_key_controller(&self) -> Option<MediaKeyTapState> {
        self.media_key_controller
    }

    /// Returns the current `AppleRemote` state, if instantiated.
    pub const fn remote(&self) -> Option<AppleRemoteState> {
        self.remote
    }

    /// Returns whether an Apple Remote hold button is currently held down.
    pub const fn remote_button_hold(&self) -> bool {
        self.remote_button_hold
    }

    /// Returns currently registered `NSNotificationCenter` observer names.
    pub fn registered_notifications(&self) -> &[&'static str] {
        &self.registered_notifications
    }

    /// Returns pending scheduled delayed selectors.
    pub fn pending_tasks(&self) -> &[ScheduledTask] {
        &self.pending_tasks
    }

    /// Mirrors `-[VLCClickerManager resetMediaKeyJump]`.
    pub fn reset_media_key_jump(&mut self) {
        self.mediakey_just_jumped = false;
    }

    /// Mirrors `-[VLCClickerManager coreChangedMediaKeySupportSetting:]`.
    pub fn core_changed_media_key_support_setting(&mut self, host: &mut dyn ClickerHost) {
        if !host.has_intf() {
            return;
        }

        self.media_key_support = host.var_inherit_bool(CONF_MACOSX_MEDIAKEYS);
        if self.media_key_support && self.media_key_controller.is_none() {
            self.media_key_controller = Some(MediaKeyTapState::default());
        }

        if self.media_key_support && host.number_of_play_queue_items() > 0 {
            if !self.media_key_trap_enabled {
                self.enable_media_key_support(host);
            }
        } else {
            if self.media_key_trap_enabled {
                self.disable_media_key_support(host);
            }
            self.media_key_controller = None;
        }
    }

    /// Mirrors `-[VLCClickerManager enableMediaKeySupport]`.
    pub fn enable_media_key_support(&mut self, host: &mut dyn ClickerHost) {
        host.log(ClickerLogLevel::Debug, "Enabling media key support");
        if host.start_watching_media_keys() {
            if let Some(controller) = self.media_key_controller.as_mut() {
                controller.watching = true;
            }
            self.media_key_trap_enabled = true;
        } else {
            host.log(
                ClickerLogLevel::Warn,
                "Failed to enable media key support, likely app needs to be whitelisted in Security Settings.",
            );
        }
    }

    /// Mirrors `-[VLCClickerManager disableMediaKeySupport]`.
    pub fn disable_media_key_support(&mut self, host: &mut dyn ClickerHost) {
        self.media_key_trap_enabled = false;
        host.log(ClickerLogLevel::Debug, "Disabling media key support");
        if let Some(controller) = self.media_key_controller.as_mut() {
            controller.watching = false;
        }
        host.stop_watching_media_keys();
    }

    /// Mirrors `-[VLCClickerManager playQueueUpdated:]`.
    pub fn play_queue_updated(&mut self, host: &mut dyn ClickerHost) {
        if self.media_key_controller.is_none() {
            return;
        }

        let number_of_media_larger_than_zero = host.number_of_play_queue_items() > 0;

        if self.media_key_trap_enabled && !number_of_media_larger_than_zero {
            self.disable_media_key_support(host);
        } else if !self.media_key_trap_enabled && number_of_media_larger_than_zero {
            self.enable_media_key_support(host);
        }
    }

    /// Mirrors `-[VLCClickerManager mediaKeyTap:receivedMediaKeyEvent:]`.
    pub fn media_key_tap_received_event(
        &mut self,
        event: &MediaKeyEvent,
        now: VlcTick,
        host: &mut dyn ClickerHost,
    ) -> VlcResult<()> {
        if !self.media_key_support {
            return Ok(());
        }

        let decoded = event.decode()?;

        if decoded.key_code == NX_KEYTYPE_PLAY && decoded.key_state == 0 {
            host.toggle_play_pause();
        }

        if (decoded.key_code == NX_KEYTYPE_FAST || decoded.key_code == NX_KEYTYPE_NEXT)
            && !self.mediakey_just_jumped
        {
            if decoded.key_state == 0 && decoded.key_repeat == 0 {
                host.play_next_item();
            } else if decoded.key_repeat == 1 {
                host.jump_forward_short();
                self.mediakey_just_jumped = true;
                self.schedule_task(
                    now.saturating_add(MEDIA_KEY_JUMP_COOLDOWN_TICK),
                    ScheduledSelector::ResetMediaKeyJump,
                );
            }
        }

        if (decoded.key_code == NX_KEYTYPE_REWIND || decoded.key_code == NX_KEYTYPE_PREVIOUS)
            && !self.mediakey_just_jumped
        {
            if decoded.key_state == 0 && decoded.key_repeat == 0 {
                host.play_previous_item();
            } else if decoded.key_repeat == 1 {
                host.jump_backward_short();
                self.mediakey_just_jumped = true;
                self.schedule_task(
                    now.saturating_add(MEDIA_KEY_JUMP_COOLDOWN_TICK),
                    ScheduledSelector::ResetMediaKeyJump,
                );
            }
        }

        Ok(())
    }

    /// Mirrors `-[VLCClickerManager startListeningWithAppleRemote]`.
    pub fn start_listening_with_apple_remote(&mut self, host: &mut dyn ClickerHost) {
        if host.var_inherit_bool(CONF_MACOSX_APPLEREMOTE) {
            if let Some(remote) = self.remote.as_mut() {
                remote.listening = true;
            }
            host.apple_remote_start_listening();
        }
    }

    /// Mirrors `-[VLCClickerManager stopListeningWithAppleRemote]`.
    pub fn stop_listening_with_apple_remote(&mut self, host: &mut dyn ClickerHost) {
        if let Some(remote) = self.remote.as_mut() {
            remote.listening = false;
        }
        host.apple_remote_stop_listening();
    }

    /// Mirrors `-[VLCClickerManager executeHoldActionForRemoteButton:]`.
    pub fn execute_hold_action_for_remote_button(
        &mut self,
        button_identifier: AppleRemoteEventIdentifier,
        now: VlcTick,
        host: &mut dyn ClickerHost,
    ) {
        if self.remote_button_hold {
            match button_identifier {
                AppleRemoteEventIdentifier::RightHold => host.jump_forward_short(),
                AppleRemoteEventIdentifier::LeftHold => host.jump_backward_short(),
                AppleRemoteEventIdentifier::VolumePlusHold => host.increment_volume(),
                AppleRemoteEventIdentifier::VolumeMinusHold => host.decrement_volume(),
                _ => {}
            }
            if self.remote_button_hold {
                self.schedule_task(
                    now.saturating_add(REMOTE_HOLD_REPEAT_INTERVAL_TICK),
                    ScheduledSelector::ExecuteHoldAction(button_identifier),
                );
            }
        }
    }

    /// Mirrors `-[VLCClickerManager appleRemoteButton:pressedDown:clickCount:]`.
    pub fn apple_remote_button(
        &mut self,
        button_identifier: AppleRemoteEventIdentifier,
        pressed_down: bool,
        click_count: u32,
        now: VlcTick,
        host: &mut dyn ClickerHost,
    ) {
        match button_identifier {
            AppleRemoteEventIdentifier::Fullscreen2009 => {
                host.toggle_fullscreen();
            }
            AppleRemoteEventIdentifier::Play2009 => {
                host.toggle_play_pause();
            }
            AppleRemoteEventIdentifier::Play => {
                if click_count >= 2 {
                    host.toggle_fullscreen();
                } else {
                    host.toggle_play_pause();
                }
            }
            AppleRemoteEventIdentifier::VolumePlus => {
                if host.config_get_int(CONF_MACOSX_APPLEREMOTE_SYSVOL) != 0 {
                    let _ = host.change_system_volume(VLC_SYSTEM_VOLUME_INCREASE_DEFAULT);
                } else {
                    host.increment_volume();
                }
            }
            AppleRemoteEventIdentifier::VolumeMinus => {
                if host.config_get_int(CONF_MACOSX_APPLEREMOTE_SYSVOL) != 0 {
                    let _ = host.change_system_volume(VLC_SYSTEM_VOLUME_DECREASE_DEFAULT);
                } else {
                    host.decrement_volume();
                }
            }
            AppleRemoteEventIdentifier::Right => {
                if host.config_get_int(CONF_MACOSX_APPLEREMOTE_PREVNEXT) != 0 {
                    host.jump_forward_short();
                } else {
                    host.play_next_item();
                }
            }
            AppleRemoteEventIdentifier::Left => {
                if host.config_get_int(CONF_MACOSX_APPLEREMOTE_PREVNEXT) != 0 {
                    host.jump_backward_short();
                } else {
                    host.play_previous_item();
                }
            }
            AppleRemoteEventIdentifier::RightHold
            | AppleRemoteEventIdentifier::LeftHold
            | AppleRemoteEventIdentifier::VolumePlusHold
            | AppleRemoteEventIdentifier::VolumeMinusHold => {
                self.remote_button_hold = pressed_down;
                if pressed_down {
                    self.execute_hold_action_for_remote_button(button_identifier, now, host);
                } else {
                    self.pending_tasks.retain(|task| {
                        !matches!(task.selector, ScheduledSelector::ExecuteHoldAction(_))
                    });
                }
            }
            AppleRemoteEventIdentifier::Menu => {
                host.display_position();
            }
            AppleRemoteEventIdentifier::PlaySleep => {
                let _ = host.execute_apple_script(APPLE_SLEEP_SCRIPT);
            }
            AppleRemoteEventIdentifier::MenuHold | AppleRemoteEventIdentifier::ControlSwitched => {}
        }
    }

    /// Dispatches one of the observed notifications if still registered.
    pub fn handle_notification(&mut self, notification_name: &str, host: &mut dyn ClickerHost) {
        if !self.registered_notifications.contains(&notification_name) {
            return;
        }
        match notification_name {
            NOTIFICATION_VLC_CONFIG_CHANGED => {
                self.core_changed_media_key_support_setting(host);
            }
            NOTIFICATION_PLAY_QUEUE_ITEMS_ADDED | NOTIFICATION_PLAY_QUEUE_ITEMS_REMOVED => {
                self.play_queue_updated(host);
            }
            NOTIFICATION_APP_DID_BECOME_ACTIVE => {
                self.start_listening_with_apple_remote(host);
            }
            NOTIFICATION_APP_DID_RESIGN_ACTIVE => {
                self.stop_listening_with_apple_remote(host);
            }
            _ => {}
        }
    }

    /// Advances the deterministic timer queue up to `now`, firing due scheduled selectors.
    pub fn advance_time(&mut self, now: VlcTick, host: &mut dyn ClickerHost) {
        loop {
            let next_idx = self
                .pending_tasks
                .iter()
                .enumerate()
                .filter(|(_, task)| task.fire_at <= now)
                .min_by_key(|(_, task)| task.fire_at)
                .map(|(idx, _)| idx);

            let Some(idx) = next_idx else {
                break;
            };

            let task = self.pending_tasks.remove(idx);
            match task.selector {
                ScheduledSelector::ResetMediaKeyJump => {
                    self.reset_media_key_jump();
                }
                ScheduledSelector::ExecuteHoldAction(button) => {
                    self.execute_hold_action_for_remote_button(button, task.fire_at, host);
                }
            }
        }
    }

    fn schedule_task(&mut self, fire_at: VlcTick, selector: ScheduledSelector) {
        self.pending_tasks.push(ScheduledTask { fire_at, selector });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_and_play_queue_toggle_media_key_tap() {
        let mut host = RecordingClickerHost::default();
        host.bool_vars
            .insert(CONF_MACOSX_MEDIAKEYS.to_string(), true);

        let mut mgr = VlcClickerManager::new(&host);
        assert!(mgr.media_key_support());
        assert!(mgr.media_key_controller().is_some());
        assert!(!mgr.media_key_trap_enabled());
        assert_eq!(
            mgr.remote().map(|r| r.click_count_enabled_buttons),
            Some(AppleRemoteEventIdentifier::Play.as_u32())
        );

        // Adding play queue item enables the tap.
        host.play_queue_items = 2;
        mgr.handle_notification(NOTIFICATION_PLAY_QUEUE_ITEMS_ADDED, &mut host);
        assert!(mgr.media_key_trap_enabled());
        assert_eq!(mgr.media_key_controller().map(|c| c.watching), Some(true));

        // Removing all items disables the tap.
        host.play_queue_items = 0;
        mgr.handle_notification(NOTIFICATION_PLAY_QUEUE_ITEMS_REMOVED, &mut host);
        assert!(!mgr.media_key_trap_enabled());
        assert_eq!(mgr.media_key_controller().map(|c| c.watching), Some(false));
    }

    #[test]
    fn media_key_events_and_repeat_cooldown() {
        let mut host = RecordingClickerHost::default();
        host.bool_vars
            .insert(CONF_MACOSX_MEDIAKEYS.to_string(), true);
        let mut mgr = VlcClickerManager::new(&host);

        // Play key-up toggles play/pause; key-down is ignored.
        let play_down = MediaKeyEvent::from_media_key(NX_KEYTYPE_PLAY, true, false);
        let play_up = MediaKeyEvent::from_media_key(NX_KEYTYPE_PLAY, false, false);
        mgr.media_key_tap_received_event(&play_down, VLC_TICK_0, &mut host)
            .unwrap();
        assert!(host.actions.is_empty());
        mgr.media_key_tap_received_event(&play_up, VLC_TICK_0, &mut host)
            .unwrap();
        assert_eq!(host.actions, vec![RecordedAction::TogglePlayPause]);
        host.actions.clear();

        // Fast-forward repeat triggers jumpForwardShort and arms 250ms cooldown.
        let ff_repeat = MediaKeyEvent::from_media_key(NX_KEYTYPE_FAST, true, true);
        mgr.media_key_tap_received_event(&ff_repeat, 1_000, &mut host)
            .unwrap();
        assert!(mgr.media_key_just_jumped());
        assert_eq!(host.actions, vec![RecordedAction::JumpForwardShort]);

        // Second repeat before 250ms is suppressed.
        mgr.media_key_tap_received_event(&ff_repeat, 100_000, &mut host)
            .unwrap();
        assert_eq!(host.actions.len(), 1);

        // Advancing past 250ms resets the cooldown.
        mgr.advance_time(1_000 + MEDIA_KEY_JUMP_COOLDOWN_TICK, &mut host);
        assert!(!mgr.media_key_just_jumped());

        // Non-media-key NSEvent returns InvalidArg error.
        let invalid = MediaKeyEvent::new(1, 0, 0);
        assert!(
            mgr.media_key_tap_received_event(&invalid, 300_000, &mut host)
                .is_err()
        );
    }

    #[test]
    fn apple_remote_buttons_configs_and_hold_repeat() {
        let mut host = RecordingClickerHost::default();
        host.bool_vars
            .insert(CONF_MACOSX_APPLEREMOTE.to_string(), true);
        host.int_configs
            .insert(CONF_MACOSX_APPLEREMOTE_SYSVOL.to_string(), 1);
        host.int_configs
            .insert(CONF_MACOSX_APPLEREMOTE_PREVNEXT.to_string(), 0);

        let mut mgr = VlcClickerManager::new(&host);
        mgr.handle_notification(NOTIFICATION_APP_DID_BECOME_ACTIVE, &mut host);
        assert_eq!(mgr.remote().map(|r| r.listening), Some(true));

        // Play click count 1 vs >=2.
        mgr.apple_remote_button(AppleRemoteEventIdentifier::Play, true, 1, 0, &mut host);
        mgr.apple_remote_button(AppleRemoteEventIdentifier::Play, true, 2, 0, &mut host);
        // Volume+ with sysvol=1 changes system volume.
        mgr.apple_remote_button(
            AppleRemoteEventIdentifier::VolumePlus,
            true,
            1,
            0,
            &mut host,
        );
        // Right with prevnext=0 plays next item; Menu displays position; PlaySleep sleeps.
        mgr.apple_remote_button(AppleRemoteEventIdentifier::Right, true, 1, 0, &mut host);
        mgr.apple_remote_button(AppleRemoteEventIdentifier::Menu, true, 1, 0, &mut host);
        mgr.apple_remote_button(AppleRemoteEventIdentifier::PlaySleep, true, 1, 0, &mut host);

        assert!(host.actions.contains(&RecordedAction::TogglePlayPause));
        assert!(host.actions.contains(&RecordedAction::ToggleFullscreen));
        assert!(
            host.actions
                .contains(&RecordedAction::ChangeSystemVolume(VLC_SYSTEM_VOLUME_INCREASE_DEFAULT))
        );
        assert!(host.actions.contains(&RecordedAction::PlayNextItem));
        assert!(host.actions.contains(&RecordedAction::DisplayPosition));
        assert!(
            host.actions
                .contains(&RecordedAction::ExecuteAppleScript(APPLE_SLEEP_SCRIPT.to_string()))
        );
        host.actions.clear();

        // Hold button repeats every 250ms until released.
        mgr.apple_remote_button(
            AppleRemoteEventIdentifier::VolumeMinusHold,
            true,
            1,
            1_000,
            &mut host,
        );
        mgr.advance_time(1_000 + REMOTE_HOLD_REPEAT_INTERVAL_TICK * 2, &mut host);
        assert_eq!(
            host.actions,
            vec![
                RecordedAction::DecrementVolume,
                RecordedAction::DecrementVolume,
                RecordedAction::DecrementVolume,
            ]
        );

        mgr.apple_remote_button(
            AppleRemoteEventIdentifier::VolumeMinusHold,
            false,
            1,
            1_000 + REMOTE_HOLD_REPEAT_INTERVAL_TICK * 2,
            &mut host,
        );
        assert!(!mgr.remote_button_hold());
        assert!(mgr.pending_tasks().is_empty());
    }

    #[test]
    fn config_change_and_dealloc_cleanup() {
        let mut host = RecordingClickerHost::default();
        host.bool_vars
            .insert(CONF_MACOSX_MEDIAKEYS.to_string(), false);
        host.play_queue_items = 1;
        host.media_key_tap_allow_start = false;

        let mut mgr = VlcClickerManager::new(&host);
        assert!(mgr.media_key_controller().is_none());

        // Enable media keys via config change when tap permission fails -> logs warning, trap stays false.
        host.bool_vars
            .insert(CONF_MACOSX_MEDIAKEYS.to_string(), true);
        mgr.handle_notification(NOTIFICATION_VLC_CONFIG_CHANGED, &mut host);
        assert!(mgr.media_key_controller().is_some());
        assert!(!mgr.media_key_trap_enabled());
        assert!(host.actions.iter().any(|a| matches!(
            a,
            RecordedAction::Log(ClickerLogLevel::Warn, _)
        )));

        // Dealloc clears controllers, observers, and pending tasks.
        mgr.dealloc();
        assert!(mgr.media_key_controller().is_none());
        assert!(mgr.remote().is_none());
        assert!(mgr.registered_notifications().is_empty());
    }
}
