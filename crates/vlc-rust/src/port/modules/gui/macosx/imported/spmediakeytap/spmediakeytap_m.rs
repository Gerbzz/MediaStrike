//! Pure-Rust port of `modules/gui/macosx/imported/SPMediaKeyTap/SPMediaKeyTap.m`.
//!
//! Upstream provenance: `videolan/vlc` (`modules/gui/macosx/imported/SPMediaKeyTap/SPMediaKeyTap.m`),
//! licensed under LGPL-2.1-or-later / GPL-2.0-or-later, incorporating upstream `SPMediaKeyTap`
//! (Copyright (c) 2011 Joachim Bengtsson, BSD-3-Clause; Copyright (c) 2010 Spotify AB).

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::sync::Mutex;

use crate::prelude::*;

/// User defaults key disabling global media key interception (`kIgnoreMediaKeysDefaultsKey`).
pub const K_IGNORE_MEDIA_KEYS_DEFAULTS_KEY: &str = "SPIgnoreMediaKeys";

/// `NSEvent` subtype identifying system-defined media key events (`SPSystemDefinedEventMediaKeys`).
pub const SP_SYSTEM_DEFINED_EVENT_MEDIA_KEYS: i16 = 8;

/// Minimum macOS AppKit version (`NSAppKitVersionNumber10_5`) required for global media key taps.
pub const NS_APP_KIT_VERSION_NUMBER_10_5: f64 = 949.0;

/// Fallback bundle identifier used when the main bundle identifier is unavailable.
pub const DEFAULT_BUNDLE_IDENTIFIER: &str = "org.videolan.vlc";

/// System-defined event type (`NX_SYSDEFINED` / `NSEventTypeSystemDefined`).
pub const NX_SYSDEFINED: u32 = 14;

/// CoreGraphics event type indicating the event tap was disabled due to timeout (`kCGEventTapDisabledByTimeout`).
pub const CG_EVENT_TAP_DISABLED_BY_TIMEOUT: u32 = 0xFFFF_FFFE;

/// CoreGraphics event type indicating the event tap was disabled by user input (`kCGEventTapDisabledByUserInput`).
pub const CG_EVENT_TAP_DISABLED_BY_USER_INPUT: u32 = 0xFFFF_FFFF;

/// `ev_keymap.h` key type for Play/Pause (`NX_KEYTYPE_PLAY`).
pub const NX_KEYTYPE_PLAY: i32 = 16;
/// `ev_keymap.h` key type for Next Track (`NX_KEYTYPE_NEXT`).
pub const NX_KEYTYPE_NEXT: i32 = 17;
/// `ev_keymap.h` key type for Previous Track (`NX_KEYTYPE_PREVIOUS`).
pub const NX_KEYTYPE_PREVIOUS: i32 = 18;
/// `ev_keymap.h` key type for Fast-Forward (`NX_KEYTYPE_FAST`).
pub const NX_KEYTYPE_FAST: i32 = 19;
/// `ev_keymap.h` key type for Rewind (`NX_KEYTYPE_REWIND`).
pub const NX_KEYTYPE_REWIND: i32 = 20;

/// Known bundle identifiers of applications that listen for macOS hardware media keys,
/// matching `+ [SPMediaKeyTap mediaKeyUserBundleIdentifiers]` (excluding the caller's own
/// dynamically prepended main bundle identifier).
pub const KNOWN_MEDIA_KEY_USER_BUNDLE_IDENTIFIERS: &[&str] = &[
    "com.spotify.client",
    "com.apple.iTunes",
    "com.apple.Music",
    "com.apple.QuickTimePlayerX",
    "com.apple.quicktimeplayer",
    "com.apple.iWork.Keynote",
    "com.apple.iPhoto",
    "org.videolan.vlc",
    "com.apple.Aperture",
    "com.plexsquared.Plex",
    "com.soundcloud.desktop",
    "org.niltsh.MPlayerX",
    "com.ilabs.PandorasHelper",
    "com.mahasoftware.pandabar",
    "com.bitcartel.pandorajam",
    "org.clementine-player.clementine",
    "fm.last.Last.fm",
    "fm.last.Scrobbler",
    "com.beatport.BeatportPro",
    "com.Timenut.SongKey",
    "com.macromedia.fireworks", // the tap messes up their mouse input
    "at.justp.Theremin",
    "ru.ya.themblsha.YandexMusic",
    "com.jriver.MediaCenter18",
    "com.jriver.MediaCenter19",
    "com.jriver.MediaCenter20",
    "co.rackit.mate",
    "com.ttitt.b-music",
    "com.beardedspice.BeardedSpice",
    "com.plug.Plug",
    "com.netease.163music",
];

/// Media key codes intercepted by `SPMediaKeyTap`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum MediaKeyCode {
    Play = NX_KEYTYPE_PLAY,
    Next = NX_KEYTYPE_NEXT,
    Previous = NX_KEYTYPE_PREVIOUS,
    Fast = NX_KEYTYPE_FAST,
    Rewind = NX_KEYTYPE_REWIND,
}

impl MediaKeyCode {
    /// Converts a raw `ev_keymap.h` key code into [`MediaKeyCode`] if it is one of the
    /// five media keys intercepted by `SPMediaKeyTap`.
    pub const fn from_raw(key_code: i32) -> Option<Self> {
        match key_code {
            NX_KEYTYPE_PLAY => Some(Self::Play),
            NX_KEYTYPE_NEXT => Some(Self::Next),
            NX_KEYTYPE_PREVIOUS => Some(Self::Previous),
            NX_KEYTYPE_FAST => Some(Self::Fast),
            NX_KEYTYPE_REWIND => Some(Self::Rewind),
            _ => None,
        }
    }

    /// Returns `true` if `key_code` corresponds to a media key intercepted by `SPMediaKeyTap`.
    pub const fn is_intercepted(key_code: i32) -> bool {
        Self::from_raw(key_code).is_some()
    }
}

/// Representation of an `NSRunningApplication` tracked by `SPMediaKeyTap`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct RunningApplication {
    pub pid: u32,
    pub bundle_identifier: Option<String>,
}

impl RunningApplication {
    pub fn new(pid: u32, bundle_identifier: Option<impl Into<String>>) -> Self {
        Self {
            pid,
            bundle_identifier: bundle_identifier.map(Into::into),
        }
    }
}

/// Representation of a CoreGraphics / AppKit system event (`CGEventRef` / `NSEvent`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaKeySystemEvent {
    pub event_type: u32,
    pub subtype: i16,
    pub data1: i64,
    pub data2: i64,
    pub timestamp: VlcTick,
}

impl MediaKeySystemEvent {
    /// Creates a new `NX_SYSDEFINED` media key event from raw `data1` / `data2` payloads.
    pub fn new_media_key(data1: i64, data2: i64) -> Self {
        Self {
            event_type: NX_SYSDEFINED,
            subtype: SP_SYSTEM_DEFINED_EVENT_MEDIA_KEYS,
            data1,
            data2,
            timestamp: VLC_TICK_INVALID,
        }
    }

    /// Extracts the upper 16-bit key code from `[nsEvent data1]`:
    /// `(([nsEvent data1] & 0xFFFF0000) >> 16)`.
    pub const fn key_code(&self) -> i32 {
        extract_key_code(self.data1)
    }

    /// Returns the parsed [`MediaKeyCode`] if this is a media-key `NX_SYSDEFINED` event
    /// with subtype [`SP_SYSTEM_DEFINED_EVENT_MEDIA_KEYS`].
    pub const fn media_key_code(&self) -> Option<MediaKeyCode> {
        if self.event_type == NX_SYSDEFINED
            && self.subtype == SP_SYSTEM_DEFINED_EVENT_MEDIA_KEYS
        {
            MediaKeyCode::from_raw(self.key_code())
        } else {
            None
        }
    }
}

/// Extracts `(([data1] & 0xFFFF0000) >> 16)` matching `tapEventCallback2`.
pub const fn extract_key_code(data1: i64) -> i32 {
    (((data1 as u64) & 0xFFFF_0000) >> 16) as i32
}

/// Outcome of `tapEventCallback` / `tapEventCallback2`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum TapCallbackOutcome {
    /// Event was passed through unchanged (`return event;`).
    PassThrough(MediaKeySystemEvent),
    /// Tap was disabled by timeout, re-enabled, and the event was passed through.
    ReenabledAfterTimeout(MediaKeySystemEvent),
    /// Tap was manually disabled via `pauseTapOnTapThread:` and passed through.
    DisabledByUserInput(MediaKeySystemEvent),
    /// Event was intercepted (`return NULL;`) and queued for main-thread delegate delivery.
    Intercepted(MediaKeySystemEvent),
}

/// Delegate trait mirroring `NSObject (SPMediaKeyTapDelegate)`.
pub trait SpMediaKeyTapDelegate {
    /// Called on the main thread when a media key event is intercepted (`-mediaKeyTap:receivedMediaKeyEvent:`).
    fn media_key_tap_received_media_key_event(
        &mut self,
        tap_info: &MediaKeyTapSnapshot,
        event: &MediaKeySystemEvent,
    );
}

/// Read-only snapshot passed to delegates when delivering a media key event.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaKeyTapSnapshot {
    pub should_intercept: bool,
    pub event_port_active: bool,
    pub event_port_enabled: bool,
    pub app_list_len: usize,
}

/// Pure-Rust port of the `SPMediaKeyTap` Objective-C class.
pub struct SpMediaKeyTap<D> {
    delegate: D,
    current_application: RunningApplication,
    our_bundle_identifier: Option<String>,
    bundle_identifiers: Vec<String>,
    should_intercept_media_key_events: Mutex<bool>,
    media_key_app_list: Vec<RunningApplication>,
    watching_app_switching: bool,
    event_port_active: bool,
    event_port_enabled: bool,
    event_port_source_active: bool,
    tap_thread_running: bool,
    main_thread_queue: VecDeque<MediaKeySystemEvent>,
}

impl<D> SpMediaKeyTap<D> {
    /// Creates a new `SpMediaKeyTap` with the given delegate (`-initWithDelegate:`),
    /// starts watching app switching notifications, and initializes the app MRU list.
    pub fn new(
        delegate: D,
        current_application: RunningApplication,
        our_bundle_identifier: Option<String>,
    ) -> Self {
        let bundle_identifiers =
            Self::media_key_user_bundle_identifiers(our_bundle_identifier.as_deref());
        let mut tap = Self {
            delegate,
            current_application,
            our_bundle_identifier,
            bundle_identifiers,
            should_intercept_media_key_events: Mutex::new(false),
            media_key_app_list: Vec::new(),
            watching_app_switching: false,
            event_port_active: false,
            event_port_enabled: false,
            event_port_source_active: false,
            tap_thread_running: false,
            main_thread_queue: VecDeque::new(),
        };
        tap.start_watching_app_switching();
        tap
    }

    /// Returns a read-only snapshot of the tap state.
    pub fn snapshot(&self) -> MediaKeyTapSnapshot {
        MediaKeyTapSnapshot {
            should_intercept: self.should_intercept_media_key_events(),
            event_port_active: self.event_port_active,
            event_port_enabled: self.event_port_enabled,
            app_list_len: self.media_key_app_list.len(),
        }
    }

    /// Accesses the owned delegate.
    pub fn delegate(&self) -> &D {
        &self.delegate
    }

    /// Mutably accesses the owned delegate.
    pub fn delegate_mut(&mut self) -> &mut D {
        &mut self.delegate
    }

    /// Mirrors `+ (BOOL)usesGlobalMediaKeyTap`.
    ///
    /// Returns `false` in debug builds (matching `#ifdef _DEBUG` guard against debugger
    /// event-tap deadlocks) or when `SPIgnoreMediaKeys` is set or AppKit is older than 10.5 (`949`).
    pub fn uses_global_media_key_tap(
        ignore_media_keys_default: bool,
        app_kit_version_number: f64,
        is_debug: bool,
    ) -> bool {
        if is_debug {
            false
        } else {
            !ignore_media_keys_default
                && app_kit_version_number.floor() >= NS_APP_KIT_VERSION_NUMBER_10_5
        }
    }

    /// Mirrors `+ (NSArray *)mediaKeyUserBundleIdentifiers`.
    ///
    /// Prepends `our_identifier` (falling back to `"org.videolan.vlc"` if `None`)
    /// ahead of [`KNOWN_MEDIA_KEY_USER_BUNDLE_IDENTIFIERS`].
    pub fn media_key_user_bundle_identifiers(our_identifier: Option<&str>) -> Vec<String> {
        let first = our_identifier.unwrap_or(DEFAULT_BUNDLE_IDENTIFIER);
        let mut out = Vec::with_capacity(1 + KNOWN_MEDIA_KEY_USER_BUNDLE_IDENTIFIERS.len());
        out.push(first.to_string());
        for &id in KNOWN_MEDIA_KEY_USER_BUNDLE_IDENTIFIERS {
            out.push(id.to_string());
        }
        out
    }

    /// Registers observers for app activation and termination (`-startWatchingAppSwitching`).
    pub fn start_watching_app_switching(&mut self) {
        self.watching_app_switching = true;
    }

    /// Unregisters workspace notification observers (`-stopWatchingAppSwitching`).
    pub fn stop_watching_app_switching(&mut self) {
        self.watching_app_switching = false;
    }

    /// Starts intercepting hardware media keys (`-startWatchingMediaKeys`).
    ///
    /// Stops any existing tap first, sets `should_intercept = true`, creates the event port
    /// (returning `false` if `has_accessibility_permission` is `false`), attaches the run loop
    /// source, and enters the tap thread loop.
    pub fn start_watching_media_keys(&mut self, has_accessibility_permission: bool) -> bool {
        self.try_start_watching_media_keys(has_accessibility_permission)
            .is_ok()
    }

    /// Fallible variant of [`Self::start_watching_media_keys`] returning [`VlcResult`].
    pub fn try_start_watching_media_keys(
        &mut self,
        has_accessibility_permission: bool,
    ) -> VlcResult<()> {
        self.stop_watching_media_keys();
        self.set_should_intercept_media_key_events(true);

        if !has_accessibility_permission {
            return Err(VlcError::Unsupported(
                "accessibility permission required for CGEventTap".to_string(),
            ));
        }

        self.event_port_active = true;
        self.event_port_enabled = true;
        self.event_port_source_active = true;
        self.event_tap_thread();
        Ok(())
    }

    /// Stops watching media keys and tears down the run loop, port, and source (`-stopWatchingMediaKeys`).
    pub fn stop_watching_media_keys(&mut self) {
        if self.tap_thread_running {
            self.tap_thread_running = false;
        }
        if self.event_port_active {
            self.event_port_enabled = false;
            self.event_port_active = false;
        }
        if self.event_port_source_active {
            self.event_port_source_active = false;
        }
    }

    /// Mirrors `- (void)eventTapThread`.
    fn event_tap_thread(&mut self) {
        if self.event_port_source_active {
            self.tap_thread_running = true;
        }
    }

    /// Thread-safe getter mirroring `- (BOOL)shouldInterceptMediaKeyEvents`.
    pub fn should_intercept_media_key_events(&self) -> bool {
        match self.should_intercept_media_key_events.lock() {
            Ok(guard) => *guard,
            Err(poisoned) => *poisoned.into_inner(),
        }
    }

    /// Mirrors `- (void)pauseTapOnTapThread:(NSNumber *)yeahno`.
    pub fn pause_tap_on_tap_thread(&mut self, enable: bool) {
        if self.event_port_active {
            self.event_port_enabled = enable;
        }
    }

    /// Thread-safe setter mirroring `- (void)setShouldInterceptMediaKeyEvents:(BOOL)newSetting`.
    pub fn set_should_intercept_media_key_events(&mut self, new_setting: bool) {
        let old_setting = match self.should_intercept_media_key_events.lock() {
            Ok(mut guard) => {
                let prev = *guard;
                *guard = new_setting;
                prev
            }
            Err(poisoned) => {
                let mut guard = poisoned.into_inner();
                let prev = *guard;
                *guard = new_setting;
                prev
            }
        };

        if self.tap_thread_running && old_setting != new_setting {
            self.pause_tap_on_tap_thread(new_setting);
        }
    }

    /// Mirrors `tapEventCallback` / `tapEventCallback2`.
    ///
    /// Intercepted events are enqueued on `main_thread_queue` (mirroring
    /// `performSelectorOnMainThread:@selector(handleAndReleaseMediaKeyEvent:)`);
    /// call [`Self::flush_main_thread_events`] to dispatch them to the delegate.
    pub fn tap_event_callback(&mut self, event: MediaKeySystemEvent) -> TapCallbackOutcome {
        if event.event_type == CG_EVENT_TAP_DISABLED_BY_TIMEOUT {
            if self.event_port_active {
                self.event_port_enabled = true;
            }
            return TapCallbackOutcome::ReenabledAfterTimeout(event);
        }
        if event.event_type == CG_EVENT_TAP_DISABLED_BY_USER_INPUT {
            return TapCallbackOutcome::DisabledByUserInput(event);
        }

        if event.event_type != NX_SYSDEFINED
            || event.subtype != SP_SYSTEM_DEFINED_EVENT_MEDIA_KEYS
        {
            return TapCallbackOutcome::PassThrough(event);
        }

        let key_code = event.key_code();
        if !MediaKeyCode::is_intercepted(key_code) {
            return TapCallbackOutcome::PassThrough(event);
        }

        if !self.should_intercept_media_key_events() {
            return TapCallbackOutcome::PassThrough(event);
        }

        self.main_thread_queue.push_back(event.clone());
        TapCallbackOutcome::Intercepted(event)
    }

    /// Mirrors `- (void)mediaKeyAppListChanged`.
    pub fn media_key_app_list_changed(&mut self) {
        let Some(frontmost) = self.media_key_app_list.first() else {
            return;
        };
        let is_current = &self.current_application == frontmost;
        self.set_should_intercept_media_key_events(is_current);
    }

    /// Mirrors `- (void)frontmostAppChanged:(NSNotification *)notification`.
    pub fn frontmost_app_changed(&mut self, app: RunningApplication) {
        let Some(ref bundle_id) = app.bundle_identifier else {
            return;
        };
        if !self.bundle_identifiers.iter().any(|id| id == bundle_id) {
            return;
        }

        self.media_key_app_list.retain(|existing| existing != &app);
        self.media_key_app_list.insert(0, app);
        self.media_key_app_list_changed();
    }

    /// Mirrors `- (void)appTerminated:(NSNotification *)notification`.
    pub fn app_terminated(&mut self, app: &RunningApplication) {
        self.media_key_app_list.retain(|existing| existing != app);
        self.media_key_app_list_changed();
    }

    /// Formats the current media key app MRU list (`-debugPrintAppList`).
    pub fn debug_print_app_list(&self) -> String {
        let mut list = String::with_capacity(255);
        for app in &self.media_key_app_list {
            let id = app.bundle_identifier.as_deref().unwrap_or("(null)");
            let _ = writeln!(list, "     - {id}");
        }
        list
    }

    /// Returns the frontmost-ordered media-key application list.
    pub fn media_key_app_list(&self) -> &[RunningApplication] {
        &self.media_key_app_list
    }

    /// Returns the configured bundle identifier if set.
    pub fn our_bundle_identifier(&self) -> Option<&str> {
        self.our_bundle_identifier.as_deref()
    }

    /// Returns whether workspace app-switching notifications are currently observed.
    pub fn is_watching_app_switching(&self) -> bool {
        self.watching_app_switching
    }

    /// Returns whether the event tap port and tap thread are active.
    pub fn is_watching_media_keys(&self) -> bool {
        self.event_port_active && self.tap_thread_running
    }

    /// Returns whether the event tap port is currently enabled.
    pub fn is_event_port_enabled(&self) -> bool {
        self.event_port_enabled
    }

    /// Returns the number of intercepted events queued for main-thread delivery.
    pub fn pending_event_count(&self) -> usize {
        self.main_thread_queue.len()
    }
}

impl<D: SpMediaKeyTapDelegate> SpMediaKeyTap<D> {
    /// Mirrors `- (void)handleAndReleaseMediaKeyEvent:(NSEvent *)event`.
    pub fn handle_and_release_media_key_event(&mut self, event: &MediaKeySystemEvent) {
        let snap = self.snapshot();
        self.delegate
            .media_key_tap_received_media_key_event(&snap, event);
    }

    /// Drains all intercepted events queued for the main thread and forwards them to the delegate.
    pub fn flush_main_thread_events(&mut self) -> usize {
        let mut delivered = 0;
        while let Some(event) = self.main_thread_queue.pop_front() {
            self.handle_and_release_media_key_event(&event);
            delivered += 1;
        }
        delivered
    }
}

impl<D> Drop for SpMediaKeyTap<D> {
    fn drop(&mut self) {
        self.stop_watching_media_keys();
        self.stop_watching_app_switching();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct RecordingDelegate {
        events: Vec<MediaKeySystemEvent>,
    }

    impl SpMediaKeyTapDelegate for RecordingDelegate {
        fn media_key_tap_received_media_key_event(
            &mut self,
            _tap_info: &MediaKeyTapSnapshot,
            event: &MediaKeySystemEvent,
        ) {
            self.events.push(event.clone());
        }
    }

    #[test]
    fn uses_global_media_key_tap_and_bundle_identifiers() {
        assert!(!SpMediaKeyTap::<RecordingDelegate>::uses_global_media_key_tap(
            false, 1400.0, true
        ));
        assert!(!SpMediaKeyTap::<RecordingDelegate>::uses_global_media_key_tap(
            true, 1400.0, false
        ));
        assert!(!SpMediaKeyTap::<RecordingDelegate>::uses_global_media_key_tap(
            false, 948.9, false
        ));
        assert!(SpMediaKeyTap::<RecordingDelegate>::uses_global_media_key_tap(
            false, 949.0, false
        ));

        let fallback = SpMediaKeyTap::<RecordingDelegate>::media_key_user_bundle_identifiers(None);
        assert_eq!(fallback[0], DEFAULT_BUNDLE_IDENTIFIER);
        assert_eq!(fallback.len(), 1 + KNOWN_MEDIA_KEY_USER_BUNDLE_IDENTIFIERS.len());

        let custom = SpMediaKeyTap::<RecordingDelegate>::media_key_user_bundle_identifiers(Some(
            "org.example.player",
        ));
        assert_eq!(custom[0], "org.example.player");
        assert!(custom.iter().any(|id| id == "com.spotify.client"));
    }

    #[test]
    fn tap_event_callback_filters_and_handles_timeouts() {
        let vlc = RunningApplication::new(100, Some("org.videolan.vlc"));
        let mut tap = SpMediaKeyTap::new(
            RecordingDelegate::default(),
            vlc,
            Some("org.videolan.vlc".to_string()),
        );

        assert!(!tap.start_watching_media_keys(false));
        assert!(tap.start_watching_media_keys(true));
        assert!(tap.is_watching_media_keys());
        assert!(tap.is_event_port_enabled());

        // Intercepted Play key event
        let play_event = MediaKeySystemEvent::new_media_key((NX_KEYTYPE_PLAY as i64) << 16, 0);
        assert_eq!(play_event.media_key_code(), Some(MediaKeyCode::Play));
        assert!(matches!(
            tap.tap_event_callback(play_event.clone()),
            TapCallbackOutcome::Intercepted(_)
        ));
        assert_eq!(tap.pending_event_count(), 1);
        assert_eq!(tap.flush_main_thread_events(), 1);
        assert_eq!(tap.delegate().events, vec![play_event]);

        // Unrecognized key code passes through
        let unknown_key = MediaKeySystemEvent::new_media_key(99 << 16, 0);
        assert!(matches!(
            tap.tap_event_callback(unknown_key),
            TapCallbackOutcome::PassThrough(_)
        ));

        // Disabled by user input pauses and passes through, timeout re-enables
        tap.set_should_intercept_media_key_events(false);
        assert!(!tap.is_event_port_enabled());
        let user_disabled = MediaKeySystemEvent {
            event_type: CG_EVENT_TAP_DISABLED_BY_USER_INPUT,
            subtype: 0,
            data1: 0,
            data2: 0,
            timestamp: VLC_TICK_0,
        };
        assert!(matches!(
            tap.tap_event_callback(user_disabled),
            TapCallbackOutcome::DisabledByUserInput(_)
        ));
        assert!(!tap.is_event_port_enabled());

        let timeout = MediaKeySystemEvent {
            event_type: CG_EVENT_TAP_DISABLED_BY_TIMEOUT,
            subtype: 0,
            data1: 0,
            data2: 0,
            timestamp: VLC_TICK_0,
        };
        assert!(matches!(
            tap.tap_event_callback(timeout),
            TapCallbackOutcome::ReenabledAfterTimeout(_)
        ));
        assert!(tap.is_event_port_enabled());
    }

    #[test]
    fn frontmost_app_switching_updates_mru_and_interception() {
        let vlc = RunningApplication::new(100, Some("org.videolan.vlc"));
        let spotify = RunningApplication::new(200, Some("com.spotify.client"));
        let textedit = RunningApplication::new(300, Some("com.apple.TextEdit"));

        let mut tap = SpMediaKeyTap::new(
            RecordingDelegate::default(),
            vlc.clone(),
            Some("org.videolan.vlc".to_string()),
        );
        assert!(tap.is_watching_app_switching());
        assert!(tap.start_watching_media_keys(true));

        // Non-media-key app is ignored
        tap.frontmost_app_changed(textedit);
        assert!(tap.media_key_app_list().is_empty());
        assert!(tap.should_intercept_media_key_events());

        // VLC becomes frontmost -> intercepts
        tap.frontmost_app_changed(vlc.clone());
        assert_eq!(tap.media_key_app_list(), &[vlc.clone()]);
        assert!(tap.should_intercept_media_key_events());

        // Spotify becomes frontmost -> yields interception
        tap.frontmost_app_changed(spotify.clone());
        assert_eq!(tap.media_key_app_list(), &[spotify.clone(), vlc.clone()]);
        assert!(!tap.should_intercept_media_key_events());
        assert!(!tap.is_event_port_enabled());

        // Spotify terminates -> VLC becomes top of MRU and resumes interception
        tap.app_terminated(&spotify);
        assert_eq!(tap.media_key_app_list(), &[vlc]);
        assert!(tap.should_intercept_media_key_events());
        assert!(tap.is_event_port_enabled());
        assert!(tap.debug_print_app_list().contains("org.videolan.vlc"));
    }
}
