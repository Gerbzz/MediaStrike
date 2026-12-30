//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/imported/SPMediaKeyTap/SPMediaKeyTap.h`
//!
//! Upstream provenance:
//! - Imported into `videolan/vlc` under LGPL-2.1-or-later / GPL-2.0-or-later
//!   project licensing.
//! - Original `SPMediaKeyTap.h` notice:
//!   Copyright (c) 2011, Joachim Bengtsson. All rights reserved.
//!   Redistribution and use in source and binary forms, with or without
//!   modification, are permitted under the BSD 2-Clause conditions preserved
//!   in the upstream header.

use std::fmt;

use crate::prelude::*;

/// System-defined `NSEvent` subtype used by macOS for media key events
/// (`#define SPSystemDefinedEventMediaKeys 8`).
pub const SP_SYSTEM_DEFINED_EVENT_MEDIA_KEYS: i32 = 8;

/// User defaults key controlling whether global media key tapping is ignored
/// (`extern NSString *kIgnoreMediaKeysDefaultsKey;`).
pub const K_IGNORE_MEDIA_KEYS_DEFAULTS_KEY: &str = "kIgnoreMediaKeysDefaultsKey";

/// High-level `NSEventType` classification relevant to `SPMediaKeyTap`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MediaKeyEventType {
    /// Cocoa `NSSystemDefined` event type carrying media-key `data1`/`data2`.
    #[default]
    SystemDefined,
    /// Any other `NSEvent` type that is not a system-defined event.
    Other(u32),
}

/// Pure-Rust representation of a Cocoa `NSEvent` routed through `SPMediaKeyTap`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaKeyEvent {
    /// Event kind (`NSSystemDefined` vs other event types).
    pub event_type: MediaKeyEventType,
    /// Event subtype (`SP_SYSTEM_DEFINED_EVENT_MEDIA_KEYS == 8` for media keys).
    pub subtype: i32,
    /// Cocoa `NSEvent.data1` packed payload (upper 16 bits: key code, lower 16 bits: flags).
    pub data1: i64,
    /// Cocoa `NSEvent.data2` payload.
    pub data2: i64,
    /// Event timestamp in VLC ticks (`VLC_TICK_INVALID` when unset).
    pub timestamp: VlcTick,
}

impl Default for MediaKeyEvent {
    fn default() -> Self {
        Self {
            event_type: MediaKeyEventType::SystemDefined,
            subtype: 0,
            data1: 0,
            data2: 0,
            timestamp: VLC_TICK_INVALID,
        }
    }
}

impl MediaKeyEvent {
    /// Constructs a system-defined media-key event from raw `subtype`, `data1`, and `data2`.
    pub const fn system_defined(subtype: i32, data1: i64, data2: i64) -> Self {
        Self {
            event_type: MediaKeyEventType::SystemDefined,
            subtype,
            data1,
            data2,
            timestamp: VLC_TICK_INVALID,
        }
    }

    /// Constructs a `SPSystemDefinedEventMediaKeys` event from key code, key-down state, and repeat flag.
    pub const fn from_media_key(key_code: u16, key_down: bool, is_repeat: bool) -> Self {
        let state: i64 = if key_down { 0x0A } else { 0x0B };
        let repeat_bit: i64 = if is_repeat { 0x01 } else { 0x00 };
        let flags: i64 = (state << 8) | repeat_bit;
        let data1: i64 = ((key_code as i64) << 16) | flags;
        Self::system_defined(SP_SYSTEM_DEFINED_EVENT_MEDIA_KEYS, data1, 0)
    }

    /// Attaches a `VlcTick` timestamp to this event.
    pub const fn with_timestamp(mut self, timestamp: VlcTick) -> Self {
        self.timestamp = timestamp;
        self
    }

    /// Returns `true` when this event is `NSSystemDefined` with subtype `SPSystemDefinedEventMediaKeys`.
    pub const fn is_media_key_event(&self) -> bool {
        matches!(self.event_type, MediaKeyEventType::SystemDefined)
            && self.subtype == SP_SYSTEM_DEFINED_EVENT_MEDIA_KEYS
    }

    /// Extracts the 16-bit IOKit key code from `data1` (`(data1 & 0xFFFF0000) >> 16`).
    pub const fn key_code(&self) -> u16 {
        ((self.data1 >> 16) & 0xFFFF) as u16
    }

    /// Extracts the 16-bit key flags from `data1` (`data1 & 0x0000FFFF`).
    pub const fn key_flags(&self) -> u16 {
        (self.data1 & 0xFFFF) as u16
    }

    /// Extracts the key state byte from `key_flags()` (`0x0A` = down, `0x0B` = up).
    pub const fn key_state(&self) -> u8 {
        ((self.key_flags() & 0xFF00) >> 8) as u8
    }

    /// Returns `true` if `key_state()` indicates a key-down transition (`0x0A`).
    pub const fn is_key_down(&self) -> bool {
        self.key_state() == 0x0A
    }

    /// Returns `true` if `key_state()` indicates a key-up transition (`0x0B`).
    pub const fn is_key_up(&self) -> bool {
        self.key_state() == 0x0B
    }

    /// Returns `true` if the repeat flag bit (`0x01`) is set in `key_flags()`.
    pub const fn is_repeat(&self) -> bool {
        (self.key_flags() & 0x0001) != 0
    }
}

/// Snapshot of `SPMediaKeyTap` state passed to `SPMediaKeyTapDelegate` callbacks.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MediaKeyTapInfo {
    /// Whether the tap is currently watching media key events.
    pub watching: bool,
    /// Whether the tap is configured to ignore media keys via defaults.
    pub ignore_media_keys: bool,
    /// Total number of media key events handled and dispatched to the delegate.
    pub events_handled: u64,
    /// Total number of events released without delegate handling.
    pub events_released: u64,
}

/// Outcome of `SPMediaKeyTap::handle_and_release_media_key_event`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MediaKeyHandleOutcome {
    /// Event matched `SP_SYSTEM_DEFINED_EVENT_MEDIA_KEYS` while active and was dispatched to the delegate.
    DispatchedToDelegate,
    /// Event matched `SP_SYSTEM_DEFINED_EVENT_MEDIA_KEYS` while active, but no delegate was attached.
    HandledWithoutDelegate,
    /// Event was not handled (tap inactive, ignored, or non-media event) and was released.
    Released,
}

/// Rust counterpart of `@interface NSObject (SPMediaKeyTapDelegate)`.
pub trait SPMediaKeyTapDelegate {
    /// Corresponds to `- (void)mediaKeyTap:(SPMediaKeyTap*)keyTap receivedMediaKeyEvent:(NSEvent*)event;`.
    fn media_key_tap_received_media_key_event(
        &mut self,
        key_tap: &MediaKeyTapInfo,
        event: &MediaKeyEvent,
    );
}

/// Rust counterpart of `@interface SPMediaKeyTap : NSObject`.
pub struct SPMediaKeyTap {
    state: MediaKeyTapInfo,
    platform_supported: bool,
    delegate: Option<Box<dyn SPMediaKeyTapDelegate + Send>>,
}

impl fmt::Debug for SPMediaKeyTap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SPMediaKeyTap")
            .field("state", &self.state)
            .field("platform_supported", &self.platform_supported)
            .field("has_delegate", &self.delegate.is_some())
            .finish()
    }
}

impl Default for SPMediaKeyTap {
    fn default() -> Self {
        Self::new()
    }
}

impl SPMediaKeyTap {
    /// Creates an `SPMediaKeyTap` without a delegate.
    pub fn new() -> Self {
        Self {
            state: MediaKeyTapInfo::default(),
            platform_supported: Self::uses_global_media_key_tap(),
            delegate: None,
        }
    }

    /// Corresponds to `- (id)initWithDelegate:(id)delegate;`.
    pub fn with_delegate(delegate: Box<dyn SPMediaKeyTapDelegate + Send>) -> Self {
        Self {
            state: MediaKeyTapInfo::default(),
            platform_supported: Self::uses_global_media_key_tap(),
            delegate: Some(delegate),
        }
    }

    /// Corresponds to `@property (class, readonly) BOOL usesGlobalMediaKeyTap;`.
    ///
    /// Returns `true` only on macOS where Cocoa / IOKit global media key taps exist.
    pub const fn uses_global_media_key_tap() -> bool {
        cfg!(target_os = "macos")
    }

    /// Evaluates whether global media key tapping should be active given the
    /// `K_IGNORE_MEDIA_KEYS_DEFAULTS_KEY` preference.
    pub const fn uses_global_media_key_tap_with_defaults(ignore_media_keys: bool) -> bool {
        Self::uses_global_media_key_tap() && !ignore_media_keys
    }

    /// Overrides platform capability for deterministic testing or host simulation.
    pub fn set_platform_supported(&mut self, supported: bool) {
        self.platform_supported = supported;
        if !supported {
            self.state.watching = false;
        }
    }

    /// Sets the `K_IGNORE_MEDIA_KEYS_DEFAULTS_KEY` state on this tap instance.
    pub fn set_ignore_media_keys(&mut self, ignore: bool) {
        self.state.ignore_media_keys = ignore;
        if ignore {
            self.state.watching = false;
        }
    }

    /// Replaces or clears the delegate.
    pub fn set_delegate(&mut self, delegate: Option<Box<dyn SPMediaKeyTapDelegate + Send>>) {
        self.delegate = delegate;
    }

    /// Returns a read-only snapshot of the current tap state.
    pub const fn info(&self) -> MediaKeyTapInfo {
        self.state
    }

    /// Returns `true` while the tap is actively watching media key events.
    pub const fn is_watching(&self) -> bool {
        self.state.watching
    }

    /// Corresponds to `- (BOOL)startWatchingMediaKeys;`.
    pub fn start_watching_media_keys(&mut self) -> bool {
        if !self.platform_supported || self.state.ignore_media_keys {
            self.state.watching = false;
            return false;
        }
        self.state.watching = true;
        true
    }

    /// Checked variant of [`Self::start_watching_media_keys`] returning a [`VlcResult`].
    pub fn try_start_watching_media_keys(&mut self) -> VlcResult<()> {
        if self.state.ignore_media_keys {
            return Err(VlcError::Unsupported(format!(
                "media key tap disabled by {K_IGNORE_MEDIA_KEYS_DEFAULTS_KEY}"
            )));
        }
        if !self.platform_supported {
            return Err(VlcError::Unsupported(
                "global media key tap is only supported on macOS".to_string(),
            ));
        }
        self.state.watching = true;
        Ok(())
    }

    /// Corresponds to `- (void)stopWatchingMediaKeys;`.
    pub fn stop_watching_media_keys(&mut self) {
        self.state.watching = false;
    }

    /// Corresponds to `- (void)handleAndReleaseMediaKeyEvent:(NSEvent *)event;`.
    pub fn handle_and_release_media_key_event(
        &mut self,
        event: &MediaKeyEvent,
    ) -> MediaKeyHandleOutcome {
        if !self.state.watching || self.state.ignore_media_keys || !event.is_media_key_event() {
            self.state.events_released = self.state.events_released.saturating_add(1);
            return MediaKeyHandleOutcome::Released;
        }

        self.state.events_handled = self.state.events_handled.saturating_add(1);
        let snapshot = self.state;
        if let Some(delegate) = self.delegate.as_mut() {
            delegate.media_key_tap_received_media_key_event(&snapshot, event);
            MediaKeyHandleOutcome::DispatchedToDelegate
        } else {
            MediaKeyHandleOutcome::HandledWithoutDelegate
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[derive(Clone, Default)]
    struct RecordingDelegate {
        received: Arc<Mutex<Vec<(MediaKeyTapInfo, MediaKeyEvent)>>>,
    }

    impl SPMediaKeyTapDelegate for RecordingDelegate {
        fn media_key_tap_received_media_key_event(
            &mut self,
            key_tap: &MediaKeyTapInfo,
            event: &MediaKeyEvent,
        ) {
            self.received
                .lock()
                .expect("mutex poisoned")
                .push((*key_tap, event.clone()));
        }
    }

    #[test]
    fn test_constants_match_upstream_header() {
        assert_eq!(SP_SYSTEM_DEFINED_EVENT_MEDIA_KEYS, 8);
        assert_eq!(K_IGNORE_MEDIA_KEYS_DEFAULTS_KEY, "kIgnoreMediaKeysDefaultsKey");
        assert_eq!(
            SPMediaKeyTap::uses_global_media_key_tap(),
            cfg!(target_os = "macos")
        );
        assert!(!SPMediaKeyTap::uses_global_media_key_tap_with_defaults(true));
    }

    #[test]
    fn test_media_key_event_decoding_and_timestamps() {
        let play_down = MediaKeyEvent::from_media_key(16, true, false)
            .with_timestamp(vlc_tick_from_ms(250));
        assert!(play_down.is_media_key_event());
        assert_eq!(play_down.subtype, SP_SYSTEM_DEFINED_EVENT_MEDIA_KEYS);
        assert_eq!(play_down.key_code(), 16);
        assert!(play_down.is_key_down());
        assert!(!play_down.is_key_up());
        assert!(!play_down.is_repeat());
        assert_eq!(ms_from_vlc_tick(play_down.timestamp), 250);

        let next_repeat_up = MediaKeyEvent::from_media_key(17, false, true);
        assert_eq!(next_repeat_up.key_code(), 17);
        assert!(!next_repeat_up.is_key_down());
        assert!(next_repeat_up.is_key_up());
        assert!(next_repeat_up.is_repeat());

        let non_media = MediaKeyEvent::system_defined(7, 0, 0);
        assert!(!non_media.is_media_key_event());
    }

    #[test]
    fn test_tap_lifecycle_and_delegate_dispatch() {
        let delegate = RecordingDelegate::default();
        let recorded = Arc::clone(&delegate.received);
        let mut tap = SPMediaKeyTap::with_delegate(Box::new(delegate));
        tap.set_platform_supported(true);

        // Before startWatchingMediaKeys, events are released.
        let play = MediaKeyEvent::from_media_key(16, true, false);
        assert_eq!(
            tap.handle_and_release_media_key_event(&play),
            MediaKeyHandleOutcome::Released
        );
        assert_eq!(tap.info().events_released, 1);

        // Start watching and dispatch a valid media key event.
        assert!(tap.start_watching_media_keys());
        assert!(tap.is_watching());
        assert_eq!(
            tap.handle_and_release_media_key_event(&play),
            MediaKeyHandleOutcome::DispatchedToDelegate
        );
        assert_eq!(tap.info().events_handled, 1);
        {
            let guard = recorded.lock().expect("mutex poisoned");
            assert_eq!(guard.len(), 1);
            assert!(guard[0].0.watching);
            assert_eq!(guard[0].1, play);
        }

        // Non-media-key event is released even while watching.
        let other = MediaKeyEvent {
            event_type: MediaKeyEventType::Other(1),
            subtype: SP_SYSTEM_DEFINED_EVENT_MEDIA_KEYS,
            ..MediaKeyEvent::default()
        };
        assert_eq!(
            tap.handle_and_release_media_key_event(&other),
            MediaKeyHandleOutcome::Released
        );
        assert_eq!(tap.info().events_released, 2);

        tap.stop_watching_media_keys();
        assert!(!tap.is_watching());
    }

    #[test]
    fn test_ignore_media_keys_default_blocks_start() {
        let mut tap = SPMediaKeyTap::new();
        tap.set_platform_supported(true);
        tap.set_ignore_media_keys(true);

        assert!(!tap.start_watching_media_keys());
        assert!(!tap.is_watching());
        assert!(matches!(
            tap.try_start_watching_media_keys(),
            Err(VlcError::Unsupported(_))
        ));

        let play = MediaKeyEvent::from_media_key(16, true, false);
        assert_eq!(
            tap.handle_and_release_media_key_event(&play),
            MediaKeyHandleOutcome::Released
        );
    }
}
