//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/main/VLCMain.h`.
//!
//! Original upstream file: `modules/gui/macosx/main/VLCMain.h` ("MacOS X interface module").
//! Copyright (C) 2002-2019 VLC authors and VideoLAN.
//! Upstream license: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//! GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) provenance.
//!
//! This module provides pure-Rust interface types, constants, lifecycle state,
//! global service handles (`get_intf`, `get_network_preparser`, `get_thumbnailer`),
//! forward-declared macOS controller descriptors, and the [`VlcMain`] interface
//! state container corresponding to the Objective-C `@interface VLCMain`.

use std::sync::{Arc, Mutex, OnceLock};

use crate::prelude::*;

/// Notification name posted when VLC macOS configuration changes
/// (`extern NSString *VLCConfigurationChangedNotification`).
pub const VLC_CONFIGURATION_CHANGED_NOTIFICATION: &str = "VLCConfigurationChangedNotification";

/// UserDefaults preference schema version key
/// (`extern NSString * const kVLCPreferencesVersion`).
pub const K_VLC_PREFERENCES_VERSION: &str = "kVLCPreferencesVersion";

/// Default preferences version identifier used by the macOS interface.
pub const VLC_PREFERENCES_VERSION_DEFAULT: u32 = 4;

/// Kind of VLC background preparser (`vlc_preparser_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PreparserKind {
    /// Network/media metadata preparser returned by `getNetworkPreparser()`.
    Network,
    /// Video thumbnail generator returned by `getThumbnailer()`.
    Thumbnailer,
}

/// Pure-Rust representation of `struct vlc_preparser_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPreparser {
    pub kind: PreparserKind,
    pub max_threads: u32,
    pub timeout: VlcTick,
    pub active: bool,
}

impl VlcPreparser {
    /// Creates a new preparser descriptor with sensible VLC defaults.
    pub fn new(kind: PreparserKind) -> Self {
        Self {
            kind,
            max_threads: match kind {
                PreparserKind::Network => 2,
                PreparserKind::Thumbnailer => 1,
            },
            timeout: vlc_tick_from_sec(5),
            active: true,
        }
    }

    /// Marks the preparser inactive during interface teardown.
    pub fn deactivate(&mut self) {
        self.active = false;
    }
}

/// Pure-Rust representation of `intf_thread_t` used by `getIntf(void)`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct IntfThread {
    pub id: u64,
    pub module_name: String,
    pub started_at: VlcTick,
    pub active: bool,
}

impl IntfThread {
    /// Creates an active interface thread descriptor for the macOS GUI module.
    pub fn new(id: u64, module_name: impl Into<String>) -> Self {
        Self {
            id,
            module_name: module_name.into(),
            started_at: VLC_TICK_0,
            active: true,
        }
    }
}

/// Translation status returned by `VLCMain::process_is_translated`
/// (`- (int)processIsTranslated`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum ProcessTranslationStatus {
    /// Process is running natively on the host CPU architecture (`0`).
    #[default]
    Native = 0,
    /// Process is running under binary translation such as Rosetta (`1`).
    Translated = 1,
    /// Translation status could not be determined (`-1`).
    Unknown = -1,
}

impl ProcessTranslationStatus {
    /// Converts the status into the C/Objective-C `int` return code (`0`, `1`, or `-1`).
    pub const fn as_raw(self) -> i32 {
        self as i32
    }

    /// Constructs a status from a raw `int` return code.
    pub const fn from_raw(value: i32) -> Self {
        match value {
            0 => Self::Native,
            1 => Self::Translated,
            _ => Self::Unknown,
        }
    }
}

/// Descriptor for a forward-declared Objective-C controller or window class
/// referenced by `VLCMain.h`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ControllerHandle {
    pub class_name: &'static str,
    pub initialized: bool,
    pub visible: bool,
}

impl ControllerHandle {
    /// Creates an initialized descriptor for a named macOS controller class.
    pub const fn new(class_name: &'static str) -> Self {
        Self {
            class_name,
            initialized: true,
            visible: false,
        }
    }
}

/// Forward-declared `@class VLCExtensionsManager`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcExtensionsManager(pub ControllerHandle);
/// Forward-declared `@class VLCMainMenu`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMainMenu(pub ControllerHandle);
/// Forward-declared `@class VLCSimplePrefsController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcSimplePrefsController(pub ControllerHandle);
/// Forward-declared `@class VLCPrefs`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPrefs(pub ControllerHandle);
/// Forward-declared `@class VLCCoreDialogProvider`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcCoreDialogProvider(pub ControllerHandle);
/// Forward-declared `@class VLCBookmarksWindowController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcBookmarksWindowController(pub ControllerHandle);
/// Forward-declared `@class VLCOpenWindowController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcOpenWindowController(pub ControllerHandle);
/// Forward-declared `@class VLCLogWindowController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLogWindowController(pub ControllerHandle);
/// Forward-declared `@class VLCLibraryWindow`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryWindow(pub ControllerHandle);
/// Forward-declared `@class VLCLibraryWindowController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryWindowController(pub ControllerHandle);
/// Forward-declared `@class VLCTrackSynchronizationWindowController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcTrackSynchronizationWindowController(pub ControllerHandle);
/// Forward-declared `@class VLCAudioEffectsWindowController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcAudioEffectsWindowController(pub ControllerHandle);
/// Forward-declared `@class VLCVideoEffectsWindowController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcVideoEffectsWindowController(pub ControllerHandle);
/// Forward-declared `@class VLCConvertAndSaveWindowController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcConvertAndSaveWindowController(pub ControllerHandle);
/// Forward-declared `@class VLCLibraryController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryController(pub ControllerHandle);
/// Forward-declared `@class VLCPlayQueueController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayQueueController(pub ControllerHandle);
/// Forward-declared `@class VLCVideoOutputProvider`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcVideoOutputProvider(pub ControllerHandle);
/// Forward-declared `@class VLCDetachedAudioWindow`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcDetachedAudioWindow(pub ControllerHandle);
/// Forward-declared `@class VLCHotkeysController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcHotkeysController(pub ControllerHandle);
/// Forward-declared `@class SPUStandardUpdaterController` (`HAVE_SPARKLE`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SpuStandardUpdaterController(pub ControllerHandle);

/// Pure-Rust stand-in for `id<MTLDevice>`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MetalDeviceHandle {
    pub device_name: String,
    pub is_low_power: bool,
}

impl MetalDeviceHandle {
    pub fn new(device_name: impl Into<String>, is_low_power: bool) -> Self {
        Self {
            device_name: device_name.into(),
            is_low_power,
        }
    }
}

/// Pure-Rust stand-in for `id<MTLLibrary>`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MetalLibraryHandle {
    pub label: String,
}

impl MetalLibraryHandle {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
        }
    }
}

/// Recorded configuration-change notification event.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NotificationEvent {
    pub name: &'static str,
    pub timestamp: VlcTick,
}

/// Pure-Rust model of `@interface VLCMain : NSObject` from `VLCMain.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMain {
    intf: Option<IntfThread>,
    network_preparser: Option<VlcPreparser>,
    thumbnailer: Option<VlcPreparser>,

    is_terminating: bool,
    relaunch_requested: bool,
    translation_status: ProcessTranslationStatus,
    config_revision: u64,
    notifications: Vec<NotificationEvent>,
    metadata: VlcMeta,

    audio_effects_panel: Option<VlcAudioEffectsWindowController>,
    bookmarks: Option<VlcBookmarksWindowController>,
    convert_and_save_window: Option<VlcConvertAndSaveWindowController>,
    core_dialog_provider: Option<VlcCoreDialogProvider>,
    extensions_manager: Option<VlcExtensionsManager>,
    hotkeys_controller: Option<VlcHotkeysController>,
    debug_msg_panel: Option<VlcLogWindowController>,
    library_controller: Option<VlcLibraryController>,
    library_window: Option<VlcLibraryWindow>,
    library_window_controller: Option<VlcLibraryWindowController>,
    main_menu: Option<VlcMainMenu>,
    open: Option<VlcOpenWindowController>,
    play_queue_controller: Option<VlcPlayQueueController>,
    preferences: Option<VlcPrefs>,
    simple_preferences: Option<VlcSimplePrefsController>,
    track_sync_panel: Option<VlcTrackSynchronizationWindowController>,
    video_effects_panel: Option<VlcVideoEffectsWindowController>,
    vout_provider: Option<VlcVideoOutputProvider>,
    detached_audio_window: Option<VlcDetachedAudioWindow>,
    metal_device: Option<MetalDeviceHandle>,
    metal_library: Option<MetalLibraryHandle>,
    sparkle_updater_controller: Option<SpuStandardUpdaterController>,
}

impl Default for VlcMain {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcMain {
    /// Creates an unstarted `VlcMain` instance.
    pub fn new() -> Self {
        Self {
            intf: None,
            network_preparser: None,
            thumbnailer: None,
            is_terminating: false,
            relaunch_requested: false,
            translation_status: ProcessTranslationStatus::Native,
            config_revision: 0,
            notifications: Vec::new(),
            metadata: VlcMeta::new(),
            audio_effects_panel: None,
            bookmarks: None,
            convert_and_save_window: None,
            core_dialog_provider: None,
            extensions_manager: None,
            hotkeys_controller: None,
            debug_msg_panel: None,
            library_controller: None,
            library_window: None,
            library_window_controller: None,
            main_menu: None,
            open: None,
            play_queue_controller: None,
            preferences: None,
            simple_preferences: None,
            track_sync_panel: None,
            video_effects_panel: None,
            vout_provider: None,
            detached_audio_window: None,
            metal_device: None,
            metal_library: None,
            sparkle_updater_controller: None,
        }
    }

    /// Returns the process-wide shared `VlcMain` singleton (`+ (VLCMain *)sharedInstance`).
    pub fn shared_instance() -> &'static Arc<Mutex<VlcMain>> {
        static SHARED: OnceLock<Arc<Mutex<VlcMain>>> = OnceLock::new();
        SHARED.get_or_init(|| Arc::new(Mutex::new(Self::new())))
    }

    /// Requests an application relaunch on the shared instance (`+ (void)relaunchApplication`).
    pub fn relaunch_application() -> VlcResult<()> {
        let mut guard = Self::shared_instance()
            .lock()
            .map_err(|_| VlcError::Generic("VlcMain singleton lock poisoned".into()))?;
        guard.request_relaunch()
    }

    /// Marks this instance as requesting application relaunch, failing if already terminating.
    pub fn request_relaunch(&mut self) -> VlcResult<()> {
        if self.is_terminating {
            return Err(VlcError::InvalidArg(
                "cannot relaunch while VLCMain is terminating".into(),
            ));
        }
        self.relaunch_requested = true;
        Ok(())
    }

    /// Returns whether a relaunch has been requested.
    pub fn is_relaunch_requested(&self) -> bool {
        self.relaunch_requested
    }

    /// Initializes the macOS interface thread, preparsers, and standard controller graph.
    pub fn initialize_interface(&mut self, intf_id: u64) -> VlcResult<()> {
        if self.is_terminating {
            return Err(VlcError::InvalidArg(
                "cannot initialize VLCMain while terminating".into(),
            ));
        }
        self.intf = Some(IntfThread::new(intf_id, "macosx"));
        self.network_preparser = Some(VlcPreparser::new(PreparserKind::Network));
        self.thumbnailer = Some(VlcPreparser::new(PreparserKind::Thumbnailer));

        self.audio_effects_panel = Some(VlcAudioEffectsWindowController(ControllerHandle::new(
            "VLCAudioEffectsWindowController",
        )));
        self.bookmarks = Some(VlcBookmarksWindowController(ControllerHandle::new(
            "VLCBookmarksWindowController",
        )));
        self.convert_and_save_window = Some(VlcConvertAndSaveWindowController(
            ControllerHandle::new("VLCConvertAndSaveWindowController"),
        ));
        self.core_dialog_provider = Some(VlcCoreDialogProvider(ControllerHandle::new(
            "VLCCoreDialogProvider",
        )));
        self.extensions_manager = Some(VlcExtensionsManager(ControllerHandle::new(
            "VLCExtensionsManager",
        )));
        self.hotkeys_controller = Some(VlcHotkeysController(ControllerHandle::new(
            "VLCHotkeysController",
        )));
        self.debug_msg_panel = Some(VlcLogWindowController(ControllerHandle::new(
            "VLCLogWindowController",
        )));
        self.library_controller = Some(VlcLibraryController(ControllerHandle::new(
            "VLCLibraryController",
        )));
        self.library_window = Some(VlcLibraryWindow(ControllerHandle::new(
            "VLCLibraryWindow",
        )));
        self.library_window_controller = Some(VlcLibraryWindowController(ControllerHandle::new(
            "VLCLibraryWindowController",
        )));
        self.main_menu = Some(VlcMainMenu(ControllerHandle::new("VLCMainMenu")));
        self.open = Some(VlcOpenWindowController(ControllerHandle::new(
            "VLCOpenWindowController",
        )));
        self.play_queue_controller = Some(VlcPlayQueueController(ControllerHandle::new(
            "VLCPlayQueueController",
        )));
        self.preferences = Some(VlcPrefs(ControllerHandle::new("VLCPrefs")));
        self.simple_preferences = Some(VlcSimplePrefsController(ControllerHandle::new(
            "VLCSimplePrefsController",
        )));
        self.track_sync_panel = Some(VlcTrackSynchronizationWindowController(
            ControllerHandle::new("VLCTrackSynchronizationWindowController"),
        ));
        self.video_effects_panel = Some(VlcVideoEffectsWindowController(ControllerHandle::new(
            "VLCVideoEffectsWindowController",
        )));
        self.vout_provider = Some(VlcVideoOutputProvider(ControllerHandle::new(
            "VLCVideoOutputProvider",
        )));
        self.detached_audio_window = Some(VlcDetachedAudioWindow(ControllerHandle::new(
            "VLCDetachedAudioWindow",
        )));
        self.sparkle_updater_controller = Some(SpuStandardUpdaterController(
            ControllerHandle::new("SPUStandardUpdaterController"),
        ));
        self.metadata
            .set(K_VLC_PREFERENCES_VERSION, VLC_PREFERENCES_VERSION_DEFAULT.to_string());
        Ok(())
    }

    /// Transitions the interface into the terminating state and tears down preparsers/intf.
    pub fn begin_termination(&mut self) {
        self.is_terminating = true;
        if let Some(intf) = self.intf.as_mut() {
            intf.active = false;
        }
        if let Some(preparser) = self.network_preparser.as_mut() {
            preparser.deactivate();
        }
        if let Some(thumbnailer) = self.thumbnailer.as_mut() {
            thumbnailer.deactivate();
        }
    }

    /// Posts `VLCConfigurationChangedNotification` and increments the config revision.
    pub fn notify_configuration_changed(&mut self, timestamp: VlcTick) -> VlcResult<u64> {
        if self.is_terminating {
            return Err(VlcError::InvalidArg(
                "cannot post configuration notification during termination".into(),
            ));
        }
        if timestamp == VLC_TICK_INVALID {
            return Err(VlcError::InvalidArg(
                "notification timestamp must be a valid VlcTick".into(),
            ));
        }
        self.config_revision = self.config_revision.saturating_add(1);
        self.notifications.push(NotificationEvent {
            name: VLC_CONFIGURATION_CHANGED_NOTIFICATION,
            timestamp,
        });
        Ok(self.config_revision)
    }

    /// Returns all posted notifications.
    pub fn notifications(&self) -> &[NotificationEvent] {
        &self.notifications
    }

    /// Returns the current configuration revision counter.
    pub fn config_revision(&self) -> u64 {
        self.config_revision
    }

    /// Returns `isTerminating`.
    pub fn is_terminating(&self) -> bool {
        self.is_terminating
    }

    /// Returns the active interface thread (`getIntf`) if initialized and not terminating.
    pub fn intf(&self) -> Option<&IntfThread> {
        if self.is_terminating {
            None
        } else {
            self.intf.as_ref().filter(|i| i.active)
        }
    }

    /// Returns the network preparser (`getNetworkPreparser`) if active.
    pub fn network_preparser(&self) -> Option<&VlcPreparser> {
        if self.is_terminating {
            None
        } else {
            self.network_preparser.as_ref().filter(|p| p.active)
        }
    }

    /// Returns the thumbnailer preparser (`getThumbnailer`) if active.
    pub fn thumbnailer(&self) -> Option<&VlcPreparser> {
        if self.is_terminating {
            None
        } else {
            self.thumbnailer.as_ref().filter(|p| p.active)
        }
    }

    /// `@property (readonly) VLCAudioEffectsWindowController *audioEffectsPanel;`
    pub fn audio_effects_panel(&self) -> Option<&VlcAudioEffectsWindowController> {
        self.audio_effects_panel.as_ref()
    }

    /// `@property (readonly) VLCBookmarksWindowController *bookmarks;`
    pub fn bookmarks(&self) -> Option<&VlcBookmarksWindowController> {
        self.bookmarks.as_ref()
    }

    /// `@property (readonly) VLCConvertAndSaveWindowController *convertAndSaveWindow;`
    pub fn convert_and_save_window(&self) -> Option<&VlcConvertAndSaveWindowController> {
        self.convert_and_save_window.as_ref()
    }

    /// `@property (readonly) VLCCoreDialogProvider *coreDialogProvider;`
    pub fn core_dialog_provider(&self) -> Option<&VlcCoreDialogProvider> {
        self.core_dialog_provider.as_ref()
    }

    /// `@property (readonly) VLCExtensionsManager *extensionsManager;`
    pub fn extensions_manager(&self) -> Option<&VlcExtensionsManager> {
        self.extensions_manager.as_ref()
    }

    /// `@property (readonly) VLCHotkeysController *hotkeysController;`
    pub fn hotkeys_controller(&self) -> Option<&VlcHotkeysController> {
        self.hotkeys_controller.as_ref()
    }

    /// `@property (readonly) VLCLogWindowController *debugMsgPanel;`
    pub fn debug_msg_panel(&self) -> Option<&VlcLogWindowController> {
        self.debug_msg_panel.as_ref()
    }

    /// `@property (readonly) VLCLibraryController *libraryController;`
    pub fn library_controller(&self) -> Option<&VlcLibraryController> {
        self.library_controller.as_ref()
    }

    /// `@property (readonly) VLCLibraryWindow *libraryWindow;`
    pub fn library_window(&self) -> Option<&VlcLibraryWindow> {
        self.library_window.as_ref()
    }

    /// `@property (readwrite) VLCLibraryWindowController *libraryWindowController;`
    pub fn library_window_controller(&self) -> Option<&VlcLibraryWindowController> {
        self.library_window_controller.as_ref()
    }

    /// Setter for `@property (readwrite) VLCLibraryWindowController *libraryWindowController;`.
    pub fn set_library_window_controller(
        &mut self,
        controller: Option<VlcLibraryWindowController>,
    ) {
        self.library_window_controller = controller;
    }

    /// `@property (readonly) VLCMainMenu *mainMenu;`
    pub fn main_menu(&self) -> Option<&VlcMainMenu> {
        self.main_menu.as_ref()
    }

    /// `@property (readonly) VLCOpenWindowController *open;`
    pub fn open(&self) -> Option<&VlcOpenWindowController> {
        self.open.as_ref()
    }

    /// `@property (readonly) VLCPlayQueueController *playQueueController;`
    pub fn play_queue_controller(&self) -> Option<&VlcPlayQueueController> {
        self.play_queue_controller.as_ref()
    }

    /// `@property (readonly) VLCPrefs *preferences;`
    pub fn preferences(&self) -> Option<&VlcPrefs> {
        self.preferences.as_ref()
    }

    /// `@property (readonly) VLCSimplePrefsController *simplePreferences;`
    pub fn simple_preferences(&self) -> Option<&VlcSimplePrefsController> {
        self.simple_preferences.as_ref()
    }

    /// `@property (readonly) VLCTrackSynchronizationWindowController *trackSyncPanel;`
    pub fn track_sync_panel(&self) -> Option<&VlcTrackSynchronizationWindowController> {
        self.track_sync_panel.as_ref()
    }

    /// `@property (readonly) VLCVideoEffectsWindowController *videoEffectsPanel;`
    pub fn video_effects_panel(&self) -> Option<&VlcVideoEffectsWindowController> {
        self.video_effects_panel.as_ref()
    }

    /// `@property (readonly) VLCVideoOutputProvider *voutProvider;`
    pub fn vout_provider(&self) -> Option<&VlcVideoOutputProvider> {
        self.vout_provider.as_ref()
    }

    /// `@property (readonly) VLCDetachedAudioWindow *detachedAudioWindow;`
    pub fn detached_audio_window(&self) -> Option<&VlcDetachedAudioWindow> {
        self.detached_audio_window.as_ref()
    }

    /// `@property (readonly) id<MTLDevice> metalDevice;`
    pub fn metal_device(&self) -> Option<&MetalDeviceHandle> {
        self.metal_device.as_ref()
    }

    /// Configures the Metal device handle for the macOS video/UI renderer.
    pub fn set_metal_device(&mut self, device: Option<MetalDeviceHandle>) {
        self.metal_device = device;
    }

    /// `@property (readonly) id<MTLLibrary> metalLibrary;`
    pub fn metal_library(&self) -> Option<&MetalLibraryHandle> {
        self.metal_library.as_ref()
    }

    /// Configures the Metal shader library handle.
    pub fn set_metal_library(&mut self, library: Option<MetalLibraryHandle>) {
        self.metal_library = library;
    }

    /// `@property (readonly) SPUStandardUpdaterController *sparkleUpdaterController;`
    pub fn sparkle_updater_controller(&self) -> Option<&SpuStandardUpdaterController> {
        self.sparkle_updater_controller.as_ref()
    }

    /// Sets the process translation status reported by [`Self::process_is_translated`].
    pub fn set_translation_status(&mut self, status: ProcessTranslationStatus) {
        self.translation_status = status;
    }

    /// Typed Rust accessor for the process translation state.
    pub fn translation_status(&self) -> ProcessTranslationStatus {
        self.translation_status
    }

    /// `- (int)processIsTranslated;` (`0` native, `1` Rosetta-translated, `-1` unknown).
    pub fn process_is_translated(&self) -> i32 {
        self.translation_status.as_raw()
    }

    /// Returns the stored interface metadata (such as preferences version).
    pub fn metadata(&self) -> &VlcMeta {
        &self.metadata
    }
}

/// Global C prototype equivalent: `intf_thread_t *getIntf(void);`.
pub fn get_intf() -> VlcResult<Option<IntfThread>> {
    let guard = VlcMain::shared_instance()
        .lock()
        .map_err(|_| VlcError::Generic("VlcMain singleton lock poisoned".into()))?;
    Ok(guard.intf().cloned())
}

/// Global C prototype equivalent: `vlc_preparser_t *getNetworkPreparser();`.
pub fn get_network_preparser() -> VlcResult<Option<VlcPreparser>> {
    let guard = VlcMain::shared_instance()
        .lock()
        .map_err(|_| VlcError::Generic("VlcMain singleton lock poisoned".into()))?;
    Ok(guard.network_preparser().cloned())
}

/// Global C prototype equivalent: `vlc_preparser_t *getThumbnailer();`.
pub fn get_thumbnailer() -> VlcResult<Option<VlcPreparser>> {
    let guard = VlcMain::shared_instance()
        .lock()
        .map_err(|_| VlcError::Generic("VlcMain singleton lock poisoned".into()))?;
    Ok(guard.thumbnailer().cloned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_translation_codes_match_upstream() {
        assert_eq!(
            VLC_CONFIGURATION_CHANGED_NOTIFICATION,
            "VLCConfigurationChangedNotification"
        );
        assert_eq!(K_VLC_PREFERENCES_VERSION, "kVLCPreferencesVersion");
        assert_eq!(ProcessTranslationStatus::Native.as_raw(), 0);
        assert_eq!(ProcessTranslationStatus::Translated.as_raw(), 1);
        assert_eq!(ProcessTranslationStatus::Unknown.as_raw(), -1);
        assert_eq!(
            ProcessTranslationStatus::from_raw(1),
            ProcessTranslationStatus::Translated
        );
        assert_eq!(
            ProcessTranslationStatus::from_raw(42),
            ProcessTranslationStatus::Unknown
        );
    }

    #[test]
    fn lifecycle_initializes_controllers_and_blocks_post_termination() {
        let mut main = VlcMain::new();
        assert!(!main.is_terminating());
        assert!(main.intf().is_none());

        main.initialize_interface(7).expect("init should succeed");
        assert_eq!(main.intf().map(|i| i.id), Some(7));
        assert_eq!(
            main.network_preparser().map(|p| p.kind),
            Some(PreparserKind::Network)
        );
        assert_eq!(
            main.thumbnailer().map(|p| p.kind),
            Some(PreparserKind::Thumbnailer)
        );
        assert_eq!(
            main.main_menu().map(|m| m.0.class_name),
            Some("VLCMainMenu")
        );
        assert_eq!(
            main.library_window_controller().map(|c| c.0.class_name),
            Some("VLCLibraryWindowController")
        );

        let rev = main
            .notify_configuration_changed(vlc_tick_from_ms(250))
            .expect("notification should succeed");
        assert_eq!(rev, 1);
        assert_eq!(main.notifications().len(), 1);

        main.begin_termination();
        assert!(main.is_terminating());
        assert!(main.intf().is_none());
        assert!(main.network_preparser().is_none());
        assert!(main.thumbnailer().is_none());
        assert!(main.request_relaunch().is_err());
        assert!(main.notify_configuration_changed(VLC_TICK_0).is_err());
    }

    #[test]
    fn readwrite_library_controller_metal_and_translation_properties() {
        let mut main = VlcMain::new();
        main.initialize_interface(1).expect("init should succeed");

        let custom = VlcLibraryWindowController(ControllerHandle::new("CustomLibController"));
        main.set_library_window_controller(Some(custom.clone()));
        assert_eq!(main.library_window_controller(), Some(&custom));

        main.set_metal_device(Some(MetalDeviceHandle::new("Apple M3 Max", false)));
        main.set_metal_library(Some(MetalLibraryHandle::new("default.metallib")));
        assert_eq!(
            main.metal_device().map(|d| d.device_name.as_str()),
            Some("Apple M3 Max")
        );
        assert_eq!(
            main.metal_library().map(|l| l.label.as_str()),
            Some("default.metallib")
        );

        main.set_translation_status(ProcessTranslationStatus::Translated);
        assert_eq!(main.process_is_translated(), 1);
    }

    #[test]
    fn notification_rejects_invalid_tick() {
        let mut main = VlcMain::new();
        let err = main
            .notify_configuration_changed(VLC_TICK_INVALID)
            .expect_err("invalid tick should fail");
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
