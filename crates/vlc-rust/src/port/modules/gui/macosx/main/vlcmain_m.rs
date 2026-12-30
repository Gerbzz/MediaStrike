//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/main/VLCMain.m`
//! (and its paired interface declarations in `modules/gui/macosx/main/VLCMain.h`).
//!
//! Upstream copyright and license provenance:
//! Copyright (C) 2002-2020 VLC authors and VideoLAN.
//! Licensed under GPL-2.0-or-later (compatible with VLC's LGPL-2.1-or-later /
//! GPL-2.0-or-later dual module distribution).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

use crate::prelude::*;

/// Notification name posted when VLC configuration changes.
pub const VLC_CONFIGURATION_CHANGED_NOTIFICATION: &str = "VLCConfigurationChangedNotification";

/// Preference key storing the macOS interface preferences schema version.
pub const K_VLC_PREFERENCES_VERSION: &str = "VLCPreferencesVersion";

/// Current macOS interface preferences schema version checked at launch.
pub const VLC_PREFERENCES_CURRENT_VERSION: i64 = 4;

/// Preference keys initialized when migrating from older preference versions.
pub const VLC_PLAYBACK_END_VIEW_ENABLED_KEY: &str = "VLCPlaybackEndViewEnabled";
pub const VLC_DISPLAY_TRACK_NUMBER_PLAY_QUEUE_KEY: &str = "VLCDisplayTrackNumberPlayQueue";
pub const VLC_USE_CLASSIC_VIDEO_PLAYER_LAYOUT_KEY: &str = "VLCUseClassicVideoPlayerLayout";

/// Notification posted when the application is about to terminate.
pub const NS_APPLICATION_WILL_TERMINATE_NOTIFICATION: &str =
    "NSApplicationWillTerminateNotification";

/// Default timeout used for the macOS thumbnailer preparser (`VLC_TICK_FROM_SEC(3)`).
pub const VLC_THUMBNAILER_TIMEOUT: VlcTick = vlc_tick_from_sec(3);

/// System presentation option flag representing fullscreen presentation.
pub const NS_APPLICATION_PRESENTATION_FULL_SCREEN: u64 = 1 << 10;

/// POSIX `ENOENT` error code used when probing `sysctl.proc_translated`.
pub const SYSCTL_ENOENT: i32 = 2;

/// Preparser role (`vlc_preparser_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PreparserType {
    Parse,
    ThumbnailToFiles,
}

/// Configuration for `vlc_preparser_New` (`struct vlc_preparser_cfg`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPreparserConfig {
    pub types: PreparserType,
    pub max_parser_threads: u32,
    pub max_thumbnailer_threads: u32,
    pub timeout: VlcTick,
    pub external_process: bool,
}

impl VlcPreparserConfig {
    pub fn network_default() -> Self {
        Self {
            types: PreparserType::Parse,
            max_parser_threads: 1,
            max_thumbnailer_threads: 0,
            timeout: 0,
            external_process: false,
        }
    }

    pub fn thumbnailer_default() -> Self {
        Self {
            types: PreparserType::ThumbnailToFiles,
            max_parser_threads: 0,
            max_thumbnailer_threads: 1,
            timeout: VLC_THUMBNAILER_TIMEOUT,
            external_process: false,
        }
    }
}

/// Pure-Rust representation of `vlc_preparser_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPreparser {
    pub id: u64,
    pub config: VlcPreparserConfig,
    pub active: bool,
    pub cancelled: bool,
}

impl VlcPreparser {
    pub fn new(id: u64, config: VlcPreparserConfig) -> Self {
        Self {
            id,
            config,
            active: true,
            cancelled: false,
        }
    }

    pub fn cancel(&mut self) {
        self.cancelled = true;
    }

    pub fn delete(&mut self) {
        self.active = false;
    }
}

/// Log severity corresponding to `msg_Dbg`, `msg_Warn`, and `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum IntfLogLevel {
    Debug,
    Warn,
    Error,
}

/// Recorded diagnostic entry emitted during macOS interface lifecycle calls.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct IntfLogEntry {
    pub level: IntfLogLevel,
    pub message: String,
}

/// Representation of `intf_thread_t` / `vlc_object_t` passed to `OpenIntf`/`CloseIntf`.
#[derive(Debug, Clone, PartialEq)]
pub struct IntfThread {
    pub object_id: u64,
    pub main_playlist_id: u64,
    pub properties: HashMap<String, VlcValue>,
    pub logs: Vec<IntfLogEntry>,
}

impl IntfThread {
    pub fn new(object_id: u64, main_playlist_id: u64) -> Self {
        Self {
            object_id,
            main_playlist_id,
            properties: HashMap::new(),
            logs: Vec::new(),
        }
    }

    pub fn log(&mut self, level: IntfLogLevel, message: impl Into<String>) {
        self.logs.push(IntfLogEntry {
            level,
            message: message.into(),
        });
    }
}

/// Pure-Rust model of `NSUserDefaults` for macOS interface preferences.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UserDefaultsStore {
    values: HashMap<String, VlcValue>,
    pub sync_count: u64,
}

impl UserDefaultsStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn integer_for_key(&self, key: &str) -> i64 {
        match self.values.get(key) {
            Some(VlcValue::Int(v)) => *v,
            Some(VlcValue::Bool(b)) => i64::from(*b),
            _ => 0,
        }
    }

    pub fn bool_for_key(&self, key: &str) -> Option<bool> {
        match self.values.get(key) {
            Some(VlcValue::Bool(b)) => Some(*b),
            Some(VlcValue::Int(v)) => Some(*v != 0),
            _ => None,
        }
    }

    pub fn set_bool(&mut self, value: bool, key: impl Into<String>) {
        self.values.insert(key.into(), VlcValue::Bool(value));
    }

    pub fn set_integer(&mut self, value: i64, key: impl Into<String>) {
        self.values.insert(key.into(), VlcValue::Int(value));
    }

    pub fn synchronize(&mut self) {
        self.sync_count += 1;
    }
}

/// Input item metadata produced by `[VLCOpenInputMetadata inputMetaWithPath:]`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcOpenInputMetadata {
    pub path: String,
    pub mrl: String,
}

impl VlcOpenInputMetadata {
    /// Mirrors `+[VLCOpenInputMetadata inputMetaWithPath:]`, returning `None`
    /// for empty paths.
    pub fn from_path(path: impl Into<String>) -> Option<Self> {
        let path = path.into();
        if path.is_empty() {
            return None;
        }
        let mrl = if path.contains("://") {
            path.clone()
        } else {
            format!("file://{path}")
        };
        Some(Self { path, mrl })
    }
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcPlayerController {
    pub fullscreen: bool,
}

impl VlcPlayerController {
    pub fn set_fullscreen(&mut self, fullscreen: bool) {
        self.fullscreen = fullscreen;
    }
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcPlayQueueController {
    pub playlist_id: u64,
    pub player_controller: VlcPlayerController,
    pub items: Vec<VlcOpenInputMetadata>,
}

impl VlcPlayQueueController {
    pub fn init_with_playlist(playlist_id: u64) -> Self {
        Self {
            playlist_id,
            player_controller: VlcPlayerController::default(),
            items: Vec::new(),
        }
    }

    pub fn add_play_queue_items(&mut self, items: &[VlcOpenInputMetadata]) {
        self.items.extend_from_slice(items);
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryController {
    pub has_library_model: bool,
}

impl Default for VlcLibraryController {
    fn default() -> Self {
        Self {
            has_library_model: true,
        }
    }
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcLibraryWindow {
    pub key_and_front_count: u64,
    pub visible: bool,
}

impl VlcLibraryWindow {
    pub fn make_key_and_order_front(&mut self) {
        self.key_and_front_count += 1;
        self.visible = true;
    }
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcLibraryWindowController {
    pub window: VlcLibraryWindow,
}

impl VlcLibraryWindowController {
    pub fn init_with_library_window() -> Self {
        Self {
            window: VlcLibraryWindow::default(),
        }
    }
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcMainMenu {
    pub nib_loaded: bool,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcPlaybackContinuityController {
    pub active: bool,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcExtensionsManager {
    pub registered: bool,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcCoreDialogProvider {
    pub registered: bool,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcVideoOutputProvider {
    pub active: bool,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcVideoEffectsWindowController {
    pub profiles_applied: bool,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcAudioEffectsWindowController {
    pub profiles_applied: bool,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcHotkeysController {
    pub active: bool,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcClickerManager {
    pub active: bool,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcStatusBarIcon {
    pub intf_object_id: u64,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcLogWindowController {
    pub initialized: bool,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcTrackSynchronizationWindowController {
    pub initialized: bool,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcBookmarksWindowController {
    pub initialized: bool,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcOpenWindowController {
    pub initialized: bool,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcConvertAndSaveWindowController {
    pub initialized: bool,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcSimplePrefsController {
    pub initialized: bool,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcPrefs {
    pub initialized: bool,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcDetachedAudioWindow {
    pub nib_name: String,
    pub loaded: bool,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MetalShaderState {
    pub device_created: bool,
    pub library_path: Option<String>,
    pub library_loaded: bool,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SparkleUpdaterController {
    pub initialized: bool,
}

/// Captures the application-level side effects performed by `VLCMain` against `NSApp`
/// and `NSNotificationCenter` so they can be verified deterministically.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MacosApplicationHost {
    pub intf_object_id: Option<u64>,
    pub delegate_attached: bool,
    pub presentation_options: u64,
    pub winter_holidays_theming: bool,
    pub app_icon_name: Option<String>,
    pub run_loop_running: bool,
    pub posted_notifications: Vec<String>,
    pub observers_removed: bool,
    pub application_defined_events_posted: u64,
    pub quit_signaled: bool,
}

/// Descriptor returned when preparing a process relaunch (`+[VLCMain relaunchApplication]`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RelaunchPlan {
    pub executable_path: String,
    pub fork_required: bool,
}

/// Pure-Rust port of `VLCMain` from `modules/gui/macosx/main/VLCMain.m`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMain {
    p_intf: Option<IntfThread>,
    launched: bool,
    interface_is_terminating: bool,

    pub main_menu: VlcMainMenu,
    prefs: Option<VlcPrefs>,
    sprefs: Option<VlcSimplePrefsController>,
    open: Option<VlcOpenWindowController>,
    core_dialogs: VlcCoreDialogProvider,
    bookmarks: Option<VlcBookmarksWindowController>,
    continuity_controller: Option<VlcPlaybackContinuityController>,
    message_panel_controller: Option<VlcLogWindowController>,
    status_bar_icon: Option<VlcStatusBarIcon>,
    track_sync_panel: Option<VlcTrackSynchronizationWindowController>,
    audio_effects_panel: VlcAudioEffectsWindowController,
    video_effects_panel: VlcVideoEffectsWindowController,
    convert_and_save_window: Option<VlcConvertAndSaveWindowController>,
    clicker_manager: Option<VlcClickerManager>,
    detached_audio_window: Option<VlcDetachedAudioWindow>,
    hotkeys_controller: VlcHotkeysController,
    pub extensions_manager: VlcExtensionsManager,
    pub library_controller: VlcLibraryController,
    library_window_controller: Option<VlcLibraryWindowController>,
    pub play_queue_controller: VlcPlayQueueController,
    vout_provider: Option<VlcVideoOutputProvider>,
    pub metal_state: MetalShaderState,
    pub sparkle_updater_controller: Option<SparkleUpdaterController>,
    pub defaults: UserDefaultsStore,
    pub old_prefs_migrated: bool,
}

impl VlcMain {
    /// Initializes `VLCMain` mirroring `-[VLCMain init]`.
    pub fn init(p_intf: Option<IntfThread>, host: &mut MacosApplicationHost) -> Self {
        host.delegate_attached = true;
        let playlist_id = p_intf.as_ref().map_or(0, |intf| intf.main_playlist_id);
        let mut play_queue_controller = VlcPlayQueueController::init_with_playlist(playlist_id);

        if (host.presentation_options & NS_APPLICATION_PRESENTATION_FULL_SCREEN) != 0 {
            play_queue_controller
                .player_controller
                .set_fullscreen(true);
        }

        // First initialize extensions dialog provider, then core dialog provider
        // which registers both with the core.
        let extensions_manager = VlcExtensionsManager { registered: true };
        let core_dialogs = VlcCoreDialogProvider { registered: true };

        Self {
            p_intf,
            launched: false,
            interface_is_terminating: false,
            main_menu: VlcMainMenu::default(),
            prefs: None,
            sprefs: None,
            open: None,
            core_dialogs,
            bookmarks: None,
            continuity_controller: Some(VlcPlaybackContinuityController { active: true }),
            message_panel_controller: None,
            status_bar_icon: None,
            track_sync_panel: None,
            audio_effects_panel: VlcAudioEffectsWindowController {
                profiles_applied: true,
            },
            video_effects_panel: VlcVideoEffectsWindowController {
                profiles_applied: true,
            },
            convert_and_save_window: None,
            clicker_manager: None,
            detached_audio_window: None,
            hotkeys_controller: VlcHotkeysController { active: true },
            extensions_manager,
            library_controller: VlcLibraryController::default(),
            library_window_controller: None,
            play_queue_controller,
            vout_provider: Some(VlcVideoOutputProvider { active: true }),
            metal_state: MetalShaderState::default(),
            sparkle_updater_controller: None,
            defaults: UserDefaultsStore::new(),
            old_prefs_migrated: false,
        }
    }

    /// Computes the relaunch plan mirroring `+[VLCMain relaunchApplication]`
    /// (fork before exec so `ENOTSUP` is avoided on macOS).
    pub fn plan_relaunch(executable_path: &str) -> VlcResult<RelaunchPlan> {
        if executable_path.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "executable path must not be empty".to_string(),
            ));
        }
        Ok(RelaunchPlan {
            executable_path: executable_path.to_string(),
            fork_required: true,
        })
    }

    /// Mirrors `-[VLCMain applicationWillFinishLaunching:]`.
    pub fn application_will_finish_launching(
        &mut self,
        host: &mut MacosApplicationHost,
        shaders_metallib_path: Option<&str>,
        enable_sparkle: bool,
    ) {
        if host.winter_holidays_theming {
            self.metal_state.device_created = true;
            if let Some(path) = shaders_metallib_path.filter(|p| !p.is_empty()) {
                self.metal_state.library_path = Some(path.to_string());
                self.metal_state.library_loaded = true;
            } else if let Some(intf) = self.p_intf.as_mut() {
                intf.log(
                    IntfLogLevel::Warn,
                    "Error: Could not find Shaders.metallib in the bundle.",
                );
            }
        }

        self.clicker_manager = Some(VlcClickerManager { active: true });
        if enable_sparkle {
            self.sparkle_updater_controller = Some(SparkleUpdaterController { initialized: true });
        }

        self.main_menu.nib_loaded = true;
        host.app_icon_name = Some("vlcAppIconImage".to_string());
    }

    /// Mirrors `-[VLCMain applicationDidFinishLaunching:]`.
    pub fn application_did_finish_launching(
        &mut self,
        osx_bigsur_and_higher: bool,
        sysctl_translated_probe: Option<Result<i32, i32>>,
    ) {
        self.launched = true;
        self.library_window().make_key_and_order_front();

        let intf_id = match self.p_intf.as_ref() {
            Some(intf) => intf.object_id,
            None => return,
        };

        if self.defaults.integer_for_key(K_VLC_PREFERENCES_VERSION) != VLC_PREFERENCES_CURRENT_VERSION
        {
            self.defaults
                .set_bool(true, VLC_PLAYBACK_END_VIEW_ENABLED_KEY);
            self.defaults
                .set_bool(false, VLC_DISPLAY_TRACK_NUMBER_PLAY_QUEUE_KEY);
            self.defaults
                .set_bool(true, VLC_USE_CLASSIC_VIDEO_PLAYER_LAYOUT_KEY);
            self.migrate_old_preferences();
        }

        self.status_bar_icon = Some(VlcStatusBarIcon {
            intf_object_id: intf_id,
        });

        if osx_bigsur_and_higher && Self::process_is_translated(sysctl_translated_probe) > 0 {
            if let Some(intf) = self.p_intf.as_mut() {
                intf.log(IntfLogLevel::Warn, "Process is translated!");
            }
        }
    }

    /// Hook representing `[self migrateOldPreferences]`.
    pub fn migrate_old_preferences(&mut self) {
        self.defaults
            .set_integer(VLC_PREFERENCES_CURRENT_VERSION, K_VLC_PREFERENCES_VERSION);
        self.old_prefs_migrated = true;
    }

    /// Mirrors `-[VLCMain processIsTranslated]` semantics:
    /// returns `1` if Rosetta-translated, `0` on native / `ENOENT`, `-1` on other error.
    pub fn process_is_translated(sysctl_probe: Option<Result<i32, i32>>) -> i32 {
        match sysctl_probe {
            Some(Ok(val)) => val,
            Some(Err(err)) if err == SYSCTL_ENOENT => 0,
            Some(Err(_)) => -1,
            None => 0,
        }
    }

    pub fn is_launched(&self) -> bool {
        self.launched
    }

    pub fn is_terminating(&self) -> bool {
        self.interface_is_terminating
    }

    /// Mirrors `-[VLCMain applicationWillTerminate:]`.
    pub fn application_will_terminate(
        &mut self,
        host: &mut MacosApplicationHost,
        from_notification: bool,
    ) {
        if self.interface_is_terminating {
            return;
        }
        self.interface_is_terminating = true;

        if !from_notification {
            host.posted_notifications
                .push(NS_APPLICATION_WILL_TERMINATE_NOTIFICATION.to_string());
        }
        host.observers_removed = true;

        // Closes all open vouts and continuity tracking.
        self.vout_provider = None;
        self.continuity_controller = None;

        // Write cached user defaults to disk.
        self.defaults.synchronize();
    }

    /// Mirrors `-[VLCMain application:openFiles:]`:
    /// - If not launched yet, subtracts command-line `launch_args` from `names`
    ///   (deduplicating via set subtraction) so libvlccore does not double-add items.
    /// - Sorts case-insensitively and maps valid paths to `VlcOpenInputMetadata`.
    /// - Enqueues into `play_queue_controller` and returns the added items.
    pub fn application_open_files(
        &mut self,
        names: &[String],
        launch_args: Option<&[String]>,
    ) -> Vec<VlcOpenInputMetadata> {
        let mut result_items: Vec<String> = if !self.launched {
            if let Some(args) = launch_args {
                let launch_set: HashSet<&str> = args.iter().map(String::as_str).collect();
                let mut item_set: BTreeSet<String> = names.iter().cloned().collect();
                item_set.retain(|item| !launch_set.contains(item.as_str()));
                item_set.into_iter().collect()
            } else {
                names.to_vec()
            }
        } else {
            names.to_vec()
        };

        result_items.sort_by(|a, b| {
            a.to_lowercase()
                .cmp(&b.to_lowercase())
                .then_with(|| a.cmp(b))
        });

        let mut result = Vec::with_capacity(result_items.len());
        for filepath in result_items {
            if let Some(meta) = VlcOpenInputMetadata::from_path(filepath) {
                result.push(meta);
            }
        }

        self.play_queue_controller.add_play_queue_items(&result);
        result
    }

    /// Mirrors `-[VLCMain applicationShouldHandleReopen:hasVisibleWindows:]`.
    pub fn application_should_handle_reopen(&mut self, has_visible_windows: bool) -> bool {
        if !has_visible_windows {
            self.library_window().make_key_and_order_front();
        }
        true
    }

    /// Mirrors `-[VLCMain applicationSupportsSecureRestorableState:]`.
    pub fn application_supports_secure_restorable_state(&self) -> bool {
        true
    }

    pub fn intf(&self) -> Option<&IntfThread> {
        self.p_intf.as_ref()
    }

    pub fn main_menu(&self) -> &VlcMainMenu {
        &self.main_menu
    }

    pub fn library_window(&mut self) -> &mut VlcLibraryWindow {
        let controller = self
            .library_window_controller
            .get_or_insert_with(VlcLibraryWindowController::init_with_library_window);
        &mut controller.window
    }

    pub fn debug_msg_panel(&mut self) -> &mut VlcLogWindowController {
        self.message_panel_controller
            .get_or_insert_with(|| VlcLogWindowController { initialized: true })
    }

    pub fn track_sync_panel(&mut self) -> &mut VlcTrackSynchronizationWindowController {
        self.track_sync_panel
            .get_or_insert_with(|| VlcTrackSynchronizationWindowController { initialized: true })
    }

    pub fn audio_effects_panel(&self) -> &VlcAudioEffectsWindowController {
        &self.audio_effects_panel
    }

    pub fn video_effects_panel(&self) -> &VlcVideoEffectsWindowController {
        &self.video_effects_panel
    }

    pub fn bookmarks(&mut self) -> Option<&mut VlcBookmarksWindowController> {
        if !self.library_controller.has_library_model {
            return None;
        }
        Some(
            self.bookmarks
                .get_or_insert_with(|| VlcBookmarksWindowController { initialized: true }),
        )
    }

    pub fn open(&mut self) -> &mut VlcOpenWindowController {
        self.open
            .get_or_insert_with(|| VlcOpenWindowController { initialized: true })
    }

    pub fn convert_and_save_window(&mut self) -> &mut VlcConvertAndSaveWindowController {
        self.convert_and_save_window
            .get_or_insert_with(|| VlcConvertAndSaveWindowController { initialized: true })
    }

    pub fn simple_preferences(&mut self) -> &mut VlcSimplePrefsController {
        self.sprefs
            .get_or_insert_with(|| VlcSimplePrefsController { initialized: true })
    }

    pub fn preferences(&mut self) -> &mut VlcPrefs {
        self.prefs.get_or_insert_with(|| VlcPrefs { initialized: true })
    }

    pub fn core_dialog_provider(&self) -> &VlcCoreDialogProvider {
        &self.core_dialogs
    }

    pub fn vout_provider(&self) -> Option<&VlcVideoOutputProvider> {
        self.vout_provider.as_ref()
    }

    pub fn continuity_controller(&self) -> Option<&VlcPlaybackContinuityController> {
        self.continuity_controller.as_ref()
    }

    pub fn status_bar_icon(&self) -> Option<&VlcStatusBarIcon> {
        self.status_bar_icon.as_ref()
    }

    pub fn clicker_manager(&self) -> Option<&VlcClickerManager> {
        self.clicker_manager.as_ref()
    }

    pub fn detached_audio_window(&mut self) -> &mut VlcDetachedAudioWindow {
        self.detached_audio_window
            .get_or_insert_with(|| VlcDetachedAudioWindow {
                nib_name: "VLCDetachedAudioWindow".to_string(),
                loaded: true,
            })
    }
}

/// Complete macOS interface module runtime state mirroring the static globals
/// (`p_interface_thread`, `p_network_preparser`, `p_thumbnailer`, `sharedInstance`,
/// and `g_wait_quit`) in `modules/gui/macosx/main/VLCMain.m`.
#[derive(Debug, Default)]
pub struct MacosxIntfRuntime {
    pub interface_thread: Option<IntfThread>,
    pub network_preparser: Option<VlcPreparser>,
    pub thumbnailer: Option<VlcPreparser>,
    pub shared_instance: Option<VlcMain>,
    pub host: MacosApplicationHost,
    next_preparser_id: u64,
}

impl MacosxIntfRuntime {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `OpenIntf(vlc_object_t *p_this)`.
    ///
    /// Pass `fail_network_preparser` or `fail_thumbnailer` or `invalid_window_server`
    /// as `false` for normal startup; exposed on `open_intf_with_options` so every
    /// error branch from `VLCMain.m` is deterministically testable without globals.
    pub fn open_intf(&mut self, intf: IntfThread) -> VlcResult<()> {
        self.open_intf_with_options(intf, false, false, true)
    }

    pub fn open_intf_with_options(
        &mut self,
        mut intf: IntfThread,
        fail_network_preparser: bool,
        fail_thumbnailer: bool,
        has_valid_window_server: bool,
    ) -> VlcResult<()> {
        if fail_network_preparser {
            self.interface_thread = Some(intf);
            self.network_preparser = None;
            return Err(VlcError::NoMem);
        }

        self.next_preparser_id += 1;
        self.network_preparser = Some(VlcPreparser::new(
            self.next_preparser_id,
            VlcPreparserConfig::network_default(),
        ));

        if fail_thumbnailer {
            self.thumbnailer = None;
            intf.log(IntfLogLevel::Warn, "Could not initialize the thumbnailer");
        } else {
            self.next_preparser_id += 1;
            self.thumbnailer = Some(VlcPreparser::new(
                self.next_preparser_id,
                VlcPreparserConfig::thumbnailer_default(),
            ));
        }

        intf.log(IntfLogLevel::Debug, "Starting macosx interface");

        if !has_valid_window_server {
            intf.log(
                IntfLogLevel::Error,
                "Loading the macosx interface failed. Do you have a valid window server?",
            );
            self.interface_thread = Some(intf);
            return Err(VlcError::Generic(
                "Loading the macosx interface failed. Do you have a valid window server?"
                    .to_string(),
            ));
        }

        self.host.intf_object_id = Some(intf.object_id);
        intf.log(IntfLogLevel::Debug, "Finished loading macosx interface");
        self.interface_thread = Some(intf.clone());
        self.shared_instance = Some(VlcMain::init(Some(intf), &mut self.host));
        self.host.run_loop_running = true;

        Ok(())
    }

    /// Mirrors `CloseIntf(vlc_object_t *p_this)`.
    pub fn close_intf(&mut self) {
        if let Some(intf) = self.interface_thread.as_mut() {
            intf.log(IntfLogLevel::Debug, "Closing macosx interface");
        }

        if let Some(main) = self.shared_instance.as_mut() {
            main.application_will_terminate(&mut self.host, false);
        }

        if let Some(thumbnailer) = self.thumbnailer.as_mut() {
            thumbnailer.cancel();
            thumbnailer.delete();
        }
        self.thumbnailer = None;

        // `+[VLCMain killInstance]`
        self.shared_instance = None;

        if let Some(network_preparser) = self.network_preparser.as_mut() {
            network_preparser.delete();
        }
        self.network_preparser = None;

        self.host.run_loop_running = false;
        self.host.application_defined_events_posted += 1;
        self.host.quit_signaled = true;
    }

    pub fn get_intf(&self) -> Option<&IntfThread> {
        self.interface_thread.as_ref()
    }

    pub fn get_network_preparser(&self) -> Option<&VlcPreparser> {
        self.network_preparser.as_ref()
    }

    pub fn get_thumbnailer(&self) -> Option<&VlcPreparser> {
        self.thumbnailer.as_ref()
    }
}

static GLOBAL_RUNTIME: OnceLock<Mutex<MacosxIntfRuntime>> = OnceLock::new();

fn global_runtime() -> &'static Mutex<MacosxIntfRuntime> {
    GLOBAL_RUNTIME.get_or_init(|| Mutex::new(MacosxIntfRuntime::new()))
}

/// Global entrypoint mirroring `int OpenIntf(vlc_object_t *p_this)`.
pub fn open_intf(intf: IntfThread) -> VlcResult<()> {
    let mut guard = global_runtime()
        .lock()
        .map_err(|_| VlcError::Generic("runtime mutex poisoned".to_string()))?;
    guard.open_intf(intf)
}

/// Global entrypoint mirroring `void CloseIntf(vlc_object_t *p_this)`.
pub fn close_intf() -> VlcResult<()> {
    let mut guard = global_runtime()
        .lock()
        .map_err(|_| VlcError::Generic("runtime mutex poisoned".to_string()))?;
    guard.close_intf();
    Ok(())
}

/// Executes a closure against the global `MacosxIntfRuntime` (`getIntf`,
/// `getNetworkPreparser`, `getThumbnailer`, `VLCMain.sharedInstance`).
pub fn with_global_runtime<R>(f: impl FnOnce(&mut MacosxIntfRuntime) -> R) -> VlcResult<R> {
    let mut guard = global_runtime()
        .lock()
        .map_err(|_| VlcError::Generic("runtime mutex poisoned".to_string()))?;
    Ok(f(&mut guard))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_and_close_intf_lifecycle_and_error_paths() {
        let mut rt = MacosxIntfRuntime::new();
        assert_eq!(
            rt.open_intf_with_options(IntfThread::new(1, 10), true, false, true),
            Err(VlcError::NoMem)
        );
        assert!(rt.get_network_preparser().is_none());

        let mut rt_thumb_warn = MacosxIntfRuntime::new();
        rt_thumb_warn
            .open_intf_with_options(IntfThread::new(2, 20), false, true, true)
            .expect("thumbnailer failure is non-fatal");
        assert!(rt_thumb_warn.get_network_preparser().is_some());
        assert!(rt_thumb_warn.get_thumbnailer().is_none());
        assert!(rt_thumb_warn
            .get_intf()
            .unwrap()
            .logs
            .iter()
            .any(|l| l.level == IntfLogLevel::Warn
                && l.message.contains("Could not initialize the thumbnailer")));

        rt_thumb_warn.close_intf();
        assert!(rt_thumb_warn.shared_instance.is_none());
        assert!(rt_thumb_warn.get_network_preparser().is_none());
        assert!(rt_thumb_warn.host.quit_signaled);
        assert_eq!(rt_thumb_warn.host.application_defined_events_posted, 1);
        assert!(!rt_thumb_warn.host.run_loop_running);
    }

    #[test]
    fn application_launch_migrates_preferences_and_checks_translation() {
        let mut host = MacosApplicationHost {
            presentation_options: NS_APPLICATION_PRESENTATION_FULL_SCREEN,
            winter_holidays_theming: true,
            ..Default::default()
        };
        let intf = IntfThread::new(7, 77);
        let mut main = VlcMain::init(Some(intf), &mut host);

        assert!(host.delegate_attached);
        assert!(main.play_queue_controller.player_controller.fullscreen);
        assert!(main.extensions_manager.registered);
        assert!(main.core_dialog_provider().registered);

        main.application_will_finish_launching(&mut host, Some("Shaders.metallib"), true);
        assert!(main.metal_state.library_loaded);
        assert!(main.main_menu().nib_loaded);
        assert!(main.clicker_manager().is_some());
        assert!(main.sparkle_updater_controller.is_some());

        main.application_did_finish_launching(true, Some(Ok(1)));
        assert!(main.is_launched());
        assert!(main.old_prefs_migrated);
        assert_eq!(
            main.defaults.integer_for_key(K_VLC_PREFERENCES_VERSION),
            VLC_PREFERENCES_CURRENT_VERSION
        );
        assert_eq!(
            main.defaults.bool_for_key(VLC_PLAYBACK_END_VIEW_ENABLED_KEY),
            Some(true)
        );
        assert_eq!(
            main.defaults
                .bool_for_key(VLC_DISPLAY_TRACK_NUMBER_PLAY_QUEUE_KEY),
            Some(false)
        );
        assert_eq!(
            main.defaults
                .bool_for_key(VLC_USE_CLASSIC_VIDEO_PLAYER_LAYOUT_KEY),
            Some(true)
        );
        assert!(main.status_bar_icon().is_some());
        assert!(main
            .intf()
            .unwrap()
            .logs
            .iter()
            .any(|l| l.message == "Process is translated!"));

        assert_eq!(VlcMain::process_is_translated(Some(Err(SYSCTL_ENOENT))), 0);
        assert_eq!(VlcMain::process_is_translated(Some(Err(1))), -1);
    }

    #[test]
    fn open_files_filters_launch_args_before_launch_and_sorts_case_insensitively() {
        let mut host = MacosApplicationHost::default();
        let mut main = VlcMain::init(Some(IntfThread::new(3, 30)), &mut host);

        let dropped = vec![
            "/tmp/Zebra.mp4".to_string(),
            "/tmp/alpha.mkv".to_string(),
            "/tmp/cli_arg.mp3".to_string(),
            "".to_string(),
        ];
        let launch_args = vec!["vlc".to_string(), "/tmp/cli_arg.mp3".to_string()];

        let added = main.application_open_files(&dropped, Some(&launch_args));
        let paths: Vec<&str> = added.iter().map(|m| m.path.as_str()).collect();
        assert_eq!(paths, vec!["/tmp/alpha.mkv", "/tmp/Zebra.mp4"]);
        assert_eq!(main.play_queue_controller.items.len(), 2);

        main.application_did_finish_launching(false, None);
        let added_after = main.application_open_files(&["/tmp/cli_arg.mp3".to_string()], Some(&launch_args));
        assert_eq!(added_after.len(), 1);
        assert_eq!(main.play_queue_controller.items.len(), 3);
    }

    #[test]
    fn termination_is_idempotent_and_lazy_panels_respect_guards() {
        let mut host = MacosApplicationHost::default();
        let mut main = VlcMain::init(Some(IntfThread::new(4, 40)), &mut host);

        assert!(main.application_supports_secure_restorable_state());
        assert!(main.application_should_handle_reopen(false));
        assert_eq!(main.library_window().key_and_front_count, 1);
        assert!(main.application_should_handle_reopen(true));
        assert_eq!(main.library_window().key_and_front_count, 1);

        assert!(main.bookmarks().is_some());
        main.library_controller.has_library_model = false;
        assert!(main.bookmarks().is_none());
        assert_eq!(
            main.detached_audio_window().nib_name,
            "VLCDetachedAudioWindow"
        );

        main.application_will_terminate(&mut host, false);
        assert!(main.is_terminating());
        assert!(main.vout_provider().is_none());
        assert!(main.continuity_controller().is_none());
        assert_eq!(host.posted_notifications.len(), 1);
        assert_eq!(main.defaults.sync_count, 1);

        // Second call must be a no-op.
        main.application_will_terminate(&mut host, false);
        assert_eq!(host.posted_notifications.len(), 1);
        assert_eq!(main.defaults.sync_count, 1);
    }
}
