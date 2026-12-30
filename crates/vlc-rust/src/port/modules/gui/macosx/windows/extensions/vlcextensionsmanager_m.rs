//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/extensions/VLCExtensionsManager.m`
//! (with interface declarations from `VLCExtensionsManager.h` and `include/vlc_extensions.h`).
//!
//! Upstream provenance:
//! - `modules/gui/macosx/windows/extensions/VLCExtensionsManager.m` (GPL-2.0-or-later)
//! - `modules/gui/macosx/windows/extensions/VLCExtensionsManager.h` (GPL-2.0-or-later)
//! - `include/vlc_extensions.h` (LGPL-2.1-or-later)
//!
//! Original Copyright (C) 2009-2012 VideoLAN and authors
//! Authors: Brendon Justin, Jean-Philippe André

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Preference variable checked at initialization to decide whether extensions
/// should be loaded automatically.
pub const AUTOLOAD_EXTENSIONS_VAR: &str = "macosx-autoload-extensions";

/// VLC module capability name requested via `module_need` for extensions.
pub const EXTENSION_MODULE_CAPABILITY: &str = "extension";

/// Packs a 16-bit menu action ID and a 16-bit extension index into a 32-bit menu tag.
///
/// Mirrors `#define MENU_MAP(a,e) ((uint32_t)((((uint16_t)a) << 16) | ((uint16_t)e)))`.
#[inline]
pub const fn menu_map(action_id: u16, extension_idx: u16) -> u32 {
    ((action_id as u32) << 16) | (extension_idx as u32)
}

/// Extracts the 16-bit menu action ID from a packed 32-bit menu tag.
///
/// Mirrors `#define MENU_GET_ACTION(a) ((uint16_t)(((uint32_t)a) >> 16))`.
#[inline]
pub const fn menu_get_action(tag: u32) -> u16 {
    (tag >> 16) as u16
}

/// Extracts the 16-bit extension index from a packed 32-bit menu tag.
///
/// Mirrors `#define MENU_GET_EXTENSION(a) ((uint16_t)(((uint32_t)a) & 0xFFFF))`.
#[inline]
pub const fn menu_get_extension(tag: u32) -> u16 {
    (tag & 0xFFFF) as u16
}

/// Log severity corresponding to VLC `msg_Dbg`, `msg_Warn`, and `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ExtensionLogLevel {
    Debug,
    Warn,
    Error,
}

/// Recorded diagnostic log message emitted by [`VlcExtensionsManager`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ExtensionLogEntry {
    pub level: ExtensionLogLevel,
    pub message: String,
}

/// Lightweight representation of `input_item_t` passed to `metaChanged:`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtensionInputItem {
    pub uri: String,
    pub name: String,
    pub meta: VlcMeta,
}

/// Extension descriptor mirroring `extension_t` in `include/vlc_extensions.h`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtensionDescriptor {
    pub name: String,
    pub title: String,
    pub author: String,
    pub version: String,
    pub url: String,
    pub description: String,
    pub short_description: String,
    pub icon_data: Vec<u8>,
}

/// Menu entry returned by `extension_GetMenu` (`ppsz_titles[i]`, `pi_ids[i]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionMenuEntry {
    pub id: u16,
    pub title: String,
}

/// Control check-state mirroring `NSControlStateValue`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MenuControlState {
    #[default]
    Off,
    On,
}

/// Menu item target/action representation mirroring `NSMenuItem` construction in `buildMenu:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtensionMenuItemKind {
    Action {
        title: String,
        enabled: bool,
        state: MenuControlState,
        tag: Option<u32>,
        targets_manager: bool,
    },
    Submenu {
        title: String,
        submenu: ExtensionMenu,
    },
    Separator,
}

/// Representation of a Cocoa `NSMenu` populated by [`VlcExtensionsManager::build_menu`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtensionMenu {
    pub title: String,
    pub items: Vec<ExtensionMenuItemKind>,
}

impl ExtensionMenu {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            items: Vec::new(),
        }
    }

    pub fn add_action(
        &mut self,
        title: impl Into<String>,
        enabled: bool,
        state: MenuControlState,
        tag: Option<u32>,
        targets_manager: bool,
    ) {
        self.items.push(ExtensionMenuItemKind::Action {
            title: title.into(),
            enabled,
            state,
            tag,
            targets_manager,
        });
    }

    pub fn add_submenu(&mut self, title: impl Into<String>, submenu: ExtensionMenu) {
        self.items.push(ExtensionMenuItemKind::Submenu {
            title: title.into(),
            submenu,
        });
    }

    pub fn add_separator(&mut self) {
        self.items.push(ExtensionMenuItemKind::Separator);
    }
}

/// Placeholder for `VLCExtensionsDialogProvider` held by `VLCExtensionsManager`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcExtensionsDialogProvider {
    pub active: bool,
}

impl VlcExtensionsDialogProvider {
    pub fn new() -> Self {
        Self { active: true }
    }
}

/// Backend operations mirroring `vlc_extensions_manager_operations` / `extension_Control`.
pub trait ExtensionBackend: Send {
    /// Returns the registered extension descriptors (`p_extensions_manager->extensions`).
    fn extensions(&self) -> &[ExtensionDescriptor];

    /// Mirrors `extension_IsActivated(p_mgr, p_ext)`.
    fn is_activated(&self, ext_idx: usize) -> bool;

    /// Mirrors `extension_HasMenu(p_mgr, p_ext)`.
    fn has_menu(&self, ext_idx: usize) -> bool;

    /// Mirrors `extension_GetMenu(p_mgr, p_ext, &ppsz_titles, &pi_ids)`.
    fn get_menu(&self, ext_idx: usize) -> VlcResult<Vec<ExtensionMenuEntry>>;

    /// Mirrors `extension_TriggerOnly(p_mgr, p_ext)`.
    fn trigger_only(&self, ext_idx: usize) -> bool;

    /// Mirrors `extension_Activate(p_mgr, p_ext)`.
    fn activate(&mut self, ext_idx: usize) -> VlcResult<()>;

    /// Mirrors `extension_Deactivate(p_mgr, p_ext)`.
    fn deactivate(&mut self, ext_idx: usize) -> VlcResult<()>;

    /// Mirrors `extension_Trigger(p_mgr, p_ext)`.
    fn trigger(&mut self, ext_idx: usize) -> VlcResult<()>;

    /// Mirrors `extension_TriggerMenu(p_mgr, p_ext, i_action)`.
    fn trigger_menu(&mut self, ext_idx: usize, action_id: u16) -> VlcResult<()>;

    /// Mirrors `extension_PlayingChanged(p_mgr, p_ext, state)`.
    fn playing_changed(&mut self, ext_idx: usize, state: i32) -> VlcResult<()>;

    /// Mirrors `extension_MetaChanged(p_mgr, p_ext)`.
    fn meta_changed(&mut self, ext_idx: usize) -> VlcResult<()>;
}

/// Interface context supplying configuration, playlist/player association, and
/// extension module loading (`module_need` / `module_unneed`).
pub trait ExtensionHostContext: Send {
    /// Mirrors `var_InheritBool(getIntf(), "macosx-autoload-extensions")`.
    fn autoload_extensions(&self) -> bool;

    /// Mirrors `vlc_intf_GetMainPlaylist` + `vlc_playlist_GetPlayer`.
    fn main_player_id(&self) -> Option<u64>;

    /// Mirrors `module_need(p_extensions_manager, "extension", NULL, false)`.
    fn load_extension_module(&mut self, player_id: Option<u64>) -> VlcResult<Box<dyn ExtensionBackend>>;

    /// Mirrors `module_unneed(p_extensions_manager, p_extensions_manager->p_module)`.
    fn unload_extension_module(&mut self, _backend: Box<dyn ExtensionBackend>) {}
}

/// Internal loaded `extensions_manager_t` equivalent guarded by a mutex.
struct LoadedExtensionsManager {
    player_id: Option<u64>,
    backend: Arc<Mutex<Box<dyn ExtensionBackend>>>,
}

/// Pure-Rust port of `VLCExtensionsManager` (`modules/gui/macosx/windows/extensions/VLCExtensionsManager.m`).
pub struct VlcExtensionsManager {
    host: Box<dyn ExtensionHostContext>,
    manager: Option<LoadedExtensionsManager>,
    dialog_provider: Option<VlcExtensionsDialogProvider>,
    is_unloading: bool,
    failed: bool,
    logs: Vec<ExtensionLogEntry>,
}

impl VlcExtensionsManager {
    /// Creates and initializes a `VlcExtensionsManager`, loading extensions immediately if
    /// `macosx-autoload-extensions` is enabled.
    ///
    /// Mirrors `-[VLCExtensionsManager init]`.
    pub fn new(host: Box<dyn ExtensionHostContext>) -> Self {
        let autoload = host.autoload_extensions();
        let mut mgr = Self {
            host,
            manager: None,
            dialog_provider: Some(VlcExtensionsDialogProvider::new()),
            is_unloading: false,
            failed: false,
            logs: Vec::new(),
        };

        if autoload {
            let _ = mgr.load_extensions();
        }

        mgr
    }

    /// Returns whether the extension manager module is currently loaded.
    ///
    /// Mirrors `-[VLCExtensionsManager isLoaded]`.
    pub fn is_loaded(&self) -> bool {
        self.manager.is_some()
    }

    /// Returns whether extensions are currently being unloaded.
    ///
    /// Mirrors `@property (readonly) BOOL isUnloading`.
    pub fn is_unloading(&self) -> bool {
        self.is_unloading
    }

    /// Returns `true` if unloading is in progress or loading previously failed.
    ///
    /// Mirrors `-[VLCExtensionsManager cannotLoad]`.
    pub fn cannot_load(&self) -> bool {
        self.is_unloading || self.failed
    }

    /// Returns the player handle ID bound to the loaded extensions manager, if any.
    pub fn loaded_player_id(&self) -> Option<u64> {
        self.manager.as_ref().and_then(|m| m.player_id)
    }

    /// Returns recorded diagnostic messages emitted during manager operations.
    pub fn logs(&self) -> &[ExtensionLogEntry] {
        &self.logs
    }

    /// Clears recorded diagnostic messages.
    pub fn clear_logs(&mut self) {
        self.logs.clear();
    }

    fn log(&mut self, level: ExtensionLogLevel, message: impl Into<String>) {
        self.logs.push(ExtensionLogEntry {
            level,
            message: message.into(),
        });
    }

    /// Loads the VLC `"extension"` module and binds it to the main playlist's player.
    ///
    /// Mirrors `-[VLCExtensionsManager loadExtensions]`.
    pub fn load_extensions(&mut self) -> bool {
        if self.manager.is_none() {
            let player_id = self.host.main_player_id();
            match self.host.load_extension_module(player_id) {
                Ok(backend) => {
                    self.manager = Some(LoadedExtensionsManager {
                        player_id,
                        backend: Arc::new(Mutex::new(backend)),
                    });
                    self.is_unloading = false;
                }
                Err(_err) => {
                    self.log(ExtensionLogLevel::Error, "Unable to load extensions module");
                    self.manager = None;
                    self.failed = true;
                    return false;
                }
            }
        }
        self.failed = false;
        true
    }

    /// Unloads the active extension module and deletes the extensions manager instance.
    ///
    /// Mirrors `-[VLCExtensionsManager unloadExtensions]`.
    pub fn unload_extensions(&mut self) {
        let Some(loaded) = self.manager.take() else {
            return;
        };
        self.is_unloading = true;

        if let Ok(backend_mutex) = Arc::try_unwrap(loaded.backend) {
            let backend = backend_mutex.into_inner().unwrap_or_else(|e| e.into_inner());
            self.host.unload_extension_module(backend);
        }
    }

    /// Unloads and immediately reloads the extension module.
    ///
    /// Mirrors `-[VLCExtensionsManager reloadExtensions]`.
    pub fn reload_extensions(&mut self) {
        self.unload_extensions();
        let _ = self.load_extensions();
    }

    /// Populates `ext_menu` with top-level items and submenus for all loaded extensions.
    ///
    /// Mirrors `-[VLCExtensionsManager buildMenu:]`.
    pub fn build_menu(&mut self, ext_menu: &mut ExtensionMenu) {
        if !self.is_loaded() && !self.load_extensions() {
            return;
        }

        let Some(backend_arc) = self.manager.as_ref().map(|m| Arc::clone(&m.backend)) else {
            return;
        };

        let mut pending_logs: Vec<(ExtensionLogLevel, String)> = Vec::new();
        {
            let backend = backend_arc.lock().unwrap_or_else(|e| e.into_inner());
            let ext_count = backend.extensions().len();

            for i_ext in 0..ext_count {
                let b_active = backend.is_activated(i_ext);
                let title_string = backend.extensions()[i_ext].title.clone();
                let ext_tag_idx = i_ext as u16;

                if b_active && backend.has_menu(i_ext) {
                    let mut submenu = ExtensionMenu::new(title_string.clone());

                    match backend.get_menu(i_ext) {
                        Ok(entries) => {
                            let i_num = entries.len();
                            for entry in entries {
                                submenu.add_action(
                                    entry.title,
                                    true,
                                    MenuControlState::Off,
                                    Some(menu_map(entry.id, ext_tag_idx)),
                                    true,
                                );
                            }
                            if i_num == 0 {
                                submenu.add_action(
                                    "Empty",
                                    false,
                                    MenuControlState::Off,
                                    None,
                                    false,
                                );
                            }
                        }
                        Err(_) => {
                            pending_logs.push((
                                ExtensionLogLevel::Warn,
                                format!("Could not get menu for extension '{title_string}'"),
                            ));
                            submenu.add_action(
                                "Empty",
                                false,
                                MenuControlState::Off,
                                None,
                                false,
                            );
                        }
                    }

                    submenu.add_separator();
                    submenu.add_action(
                        "Deactivate",
                        true,
                        MenuControlState::Off,
                        Some(menu_map(0, ext_tag_idx)),
                        true,
                    );

                    ext_menu.add_submenu(title_string, submenu);
                } else {
                    let state = if !backend.trigger_only(i_ext) && b_active {
                        MenuControlState::On
                    } else {
                        MenuControlState::Off
                    };

                    ext_menu.add_action(
                        title_string,
                        true,
                        state,
                        Some(menu_map(0, ext_tag_idx)),
                        true,
                    );
                }
            }
        }

        for (level, msg) in pending_logs {
            self.log(level, msg);
        }
    }

    /// Dispatches a menu item trigger identified by a packed `menu_map(action, extension)` tag.
    ///
    /// Mirrors `-[VLCExtensionsManager triggerMenu:]`.
    pub fn trigger_menu(&mut self, identifier: u32) {
        let Some(backend_arc) = self.manager.as_ref().map(|m| Arc::clone(&m.backend)) else {
            return;
        };

        let i_ext = menu_get_extension(identifier);
        let i_action = menu_get_action(identifier);
        let ext_index = i_ext as usize;

        // Validate extension index under lock, then release lock before dispatching action,
        // matching the lock/unlock sequence in VLCExtensionsManager.m.
        let ext_title = {
            let backend = backend_arc.lock().unwrap_or_else(|e| e.into_inner());
            let count = backend.extensions().len();
            if ext_index >= count {
                drop(backend);
                self.log(
                    ExtensionLogLevel::Debug,
                    format!("can't trigger extension with wrong id {i_ext}"),
                );
                return;
            }
            backend.extensions()[ext_index].title.clone()
        };

        if i_action == 0 {
            self.log(
                ExtensionLogLevel::Debug,
                format!("activating or triggering extension '{ext_title}', id {i_ext}"),
            );

            let mut backend = backend_arc.lock().unwrap_or_else(|e| e.into_inner());
            if backend.trigger_only(ext_index) {
                let _ = backend.trigger(ext_index);
            } else if !backend.is_activated(ext_index) {
                let _ = backend.activate(ext_index);
            } else {
                let _ = backend.deactivate(ext_index);
            }
        } else {
            self.log(
                ExtensionLogLevel::Debug,
                format!(
                    "triggering extension '{ext_title}', on menu with id = 0x{i_action:x}"
                ),
            );

            let mut backend = backend_arc.lock().unwrap_or_else(|e| e.into_inner());
            let _ = backend.trigger_menu(ext_index, i_action);
        }
    }

    /// Notifies all currently activated extensions that the player state changed.
    ///
    /// Mirrors `-[VLCExtensionsManager playingChanged:]`.
    pub fn playing_changed(&self, state: i32) {
        let Some(loaded) = self.manager.as_ref() else {
            return;
        };

        let mut backend = loaded.backend.lock().unwrap_or_else(|e| e.into_inner());
        let count = backend.extensions().len();
        for i_ext in 0..count {
            if backend.is_activated(i_ext) {
                let _ = backend.playing_changed(i_ext, state);
            }
        }
    }

    /// Notifies all currently activated extensions that the current input item metadata changed.
    ///
    /// Mirrors `-[VLCExtensionsManager metaChanged:]`.
    pub fn meta_changed(&self, _input: Option<&ExtensionInputItem>) {
        let Some(loaded) = self.manager.as_ref() else {
            return;
        };

        let mut backend = loaded.backend.lock().unwrap_or_else(|e| e.into_inner());
        let count = backend.extensions().len();
        for i_ext in 0..count {
            if backend.is_activated(i_ext) {
                let _ = backend.meta_changed(i_ext);
            }
        }
    }
}

impl Drop for VlcExtensionsManager {
    /// Mirrors `-[VLCExtensionsManager dealloc]`.
    fn drop(&mut self) {
        self.log(ExtensionLogLevel::Debug, "Deinitializing extensions manager");
        self.unload_extensions();
        self.dialog_provider = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone)]
    struct MockExt {
        desc: ExtensionDescriptor,
        activated: bool,
        has_menu: bool,
        trigger_only: bool,
        menu_items: Result<Vec<ExtensionMenuEntry>, VlcError>,
        triggered_count: usize,
        menu_triggers: Vec<u16>,
        playing_states: Vec<i32>,
        meta_change_count: usize,
    }

    impl MockExt {
        fn new(title: &str) -> Self {
            Self {
                desc: ExtensionDescriptor {
                    name: title.to_lowercase(),
                    title: title.to_string(),
                    ..ExtensionDescriptor::default()
                },
                activated: false,
                has_menu: false,
                trigger_only: false,
                menu_items: Ok(Vec::new()),
                triggered_count: 0,
                menu_triggers: Vec::new(),
                playing_states: Vec::new(),
                meta_change_count: 0,
            }
        }
    }

    #[derive(Debug, Clone)]
    struct MockBackend {
        descs: Vec<ExtensionDescriptor>,
        exts: Arc<Mutex<Vec<MockExt>>>,
    }

    impl MockBackend {
        fn new(exts: Arc<Mutex<Vec<MockExt>>>) -> Self {
            let descs = exts
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .iter()
                .map(|e| e.desc.clone())
                .collect();
            Self { descs, exts }
        }
    }

    impl ExtensionBackend for MockBackend {
        fn extensions(&self) -> &[ExtensionDescriptor] {
            &self.descs
        }

        fn is_activated(&self, ext_idx: usize) -> bool {
            self.exts.lock().unwrap_or_else(|e| e.into_inner())[ext_idx].activated
        }

        fn has_menu(&self, ext_idx: usize) -> bool {
            self.exts.lock().unwrap_or_else(|e| e.into_inner())[ext_idx].has_menu
        }

        fn get_menu(&self, ext_idx: usize) -> VlcResult<Vec<ExtensionMenuEntry>> {
            self.exts.lock().unwrap_or_else(|e| e.into_inner())[ext_idx]
                .menu_items
                .clone()
        }

        fn trigger_only(&self, ext_idx: usize) -> bool {
            self.exts.lock().unwrap_or_else(|e| e.into_inner())[ext_idx].trigger_only
        }

        fn activate(&mut self, ext_idx: usize) -> VlcResult<()> {
            self.exts.lock().unwrap_or_else(|e| e.into_inner())[ext_idx].activated = true;
            Ok(())
        }

        fn deactivate(&mut self, ext_idx: usize) -> VlcResult<()> {
            self.exts.lock().unwrap_or_else(|e| e.into_inner())[ext_idx].activated = false;
            Ok(())
        }

        fn trigger(&mut self, ext_idx: usize) -> VlcResult<()> {
            self.exts.lock().unwrap_or_else(|e| e.into_inner())[ext_idx].triggered_count += 1;
            Ok(())
        }

        fn trigger_menu(&mut self, ext_idx: usize, action_id: u16) -> VlcResult<()> {
            self.exts.lock().unwrap_or_else(|e| e.into_inner())[ext_idx]
                .menu_triggers
                .push(action_id);
            Ok(())
        }

        fn playing_changed(&mut self, ext_idx: usize, state: i32) -> VlcResult<()> {
            self.exts.lock().unwrap_or_else(|e| e.into_inner())[ext_idx]
                .playing_states
                .push(state);
            Ok(())
        }

        fn meta_changed(&mut self, ext_idx: usize) -> VlcResult<()> {
            self.exts.lock().unwrap_or_else(|e| e.into_inner())[ext_idx].meta_change_count += 1;
            Ok(())
        }
    }

    struct MockHost {
        autoload: bool,
        should_fail: bool,
        player_id: Option<u64>,
        exts: Arc<Mutex<Vec<MockExt>>>,
        unloaded_count: Arc<Mutex<usize>>,
    }

    impl ExtensionHostContext for MockHost {
        fn autoload_extensions(&self) -> bool {
            self.autoload
        }

        fn main_player_id(&self) -> Option<u64> {
            self.player_id
        }

        fn load_extension_module(
            &mut self,
            _player_id: Option<u64>,
        ) -> VlcResult<Box<dyn ExtensionBackend>> {
            if self.should_fail {
                Err(VlcError::NotFound("no extension module".into()))
            } else {
                Ok(Box::new(MockBackend::new(Arc::clone(&self.exts))))
            }
        }

        fn unload_extension_module(&mut self, _backend: Box<dyn ExtensionBackend>) {
            let mut count = self.unloaded_count.lock().unwrap_or_else(|e| e.into_inner());
            *count += 1;
        }
    }

    #[test]
    fn menu_tag_bitpacking_roundtrip() {
        let cases = [(0u16, 0u16), (1, 0), (0, 42), (0x1234, 0xABCD), (u16::MAX, u16::MAX)];
        for (action, ext) in cases {
            let tag = menu_map(action, ext);
            assert_eq!(menu_get_action(tag), action);
            assert_eq!(menu_get_extension(tag), ext);
        }
    }

    #[test]
    fn lifecycle_load_fail_unload_and_reload() {
        let unloaded = Arc::new(Mutex::new(0usize));
        let host = MockHost {
            autoload: false,
            should_fail: true,
            player_id: Some(77),
            exts: Arc::new(Mutex::new(vec![MockExt::new("VLSub")])),
            unloaded_count: Arc::clone(&unloaded),
        };

        let mut mgr = VlcExtensionsManager::new(Box::new(host));
        assert!(!mgr.is_loaded());
        assert!(!mgr.cannot_load());
        assert!(!mgr.is_unloading());

        // Attempting to build menu triggers lazy load, which fails.
        let mut menu = ExtensionMenu::new("Extensions");
        mgr.build_menu(&mut menu);
        assert!(!mgr.is_loaded());
        assert!(mgr.cannot_load());
        assert!(menu.items.is_empty());
        assert!(mgr
            .logs()
            .iter()
            .any(|l| l.level == ExtensionLogLevel::Error && l.message.contains("Unable to load")));

        // Now test autoload = true, unload, reload.
        let unloaded2 = Arc::new(Mutex::new(0usize));
        let host2 = MockHost {
            autoload: true,
            should_fail: false,
            player_id: Some(99),
            exts: Arc::new(Mutex::new(vec![MockExt::new("VLSub")])),
            unloaded_count: Arc::clone(&unloaded2),
        };
        let mut mgr2 = VlcExtensionsManager::new(Box::new(host2));
        assert!(mgr2.is_loaded());
        assert!(!mgr2.cannot_load());
        assert_eq!(mgr2.loaded_player_id(), Some(99));

        mgr2.unload_extensions();
        assert!(!mgr2.is_loaded());
        assert!(mgr2.is_unloading());
        assert!(mgr2.cannot_load());
        assert_eq!(*unloaded2.lock().unwrap_or_else(|e| e.into_inner()), 1);

        mgr2.reload_extensions();
        assert!(mgr2.is_loaded());
        assert!(!mgr2.is_unloading());
        assert!(!mgr2.cannot_load());
    }

    #[test]
    fn build_menu_handles_active_submenus_empty_errors_and_check_states() {
        let mut ext_with_menu = MockExt::new("WithMenu");
        ext_with_menu.activated = true;
        ext_with_menu.has_menu = true;
        ext_with_menu.menu_items = Ok(vec![
            ExtensionMenuEntry { id: 5, title: "Search".into() },
            ExtensionMenuEntry { id: 9, title: "Settings".into() },
        ]);

        let mut ext_empty_menu = MockExt::new("EmptyMenu");
        ext_empty_menu.activated = true;
        ext_empty_menu.has_menu = true;
        ext_empty_menu.menu_items = Ok(Vec::new());

        let mut ext_err_menu = MockExt::new("BrokenMenu");
        ext_err_menu.activated = true;
        ext_err_menu.has_menu = true;
        ext_err_menu.menu_items = Err(VlcError::Generic("lua error".into()));

        let mut ext_active_flat = MockExt::new("ActiveFlat");
        ext_active_flat.activated = true;
        ext_active_flat.trigger_only = false;

        let mut ext_trigger_only = MockExt::new("TriggerOnly");
        ext_trigger_only.activated = true;
        ext_trigger_only.trigger_only = true;

        let host = MockHost {
            autoload: true,
            should_fail: false,
            player_id: Some(1),
            exts: Arc::new(Mutex::new(vec![
                ext_with_menu,
                ext_empty_menu,
                ext_err_menu,
                ext_active_flat,
                ext_trigger_only,
            ])),
            unloaded_count: Arc::new(Mutex::new(0)),
        };

        let mut mgr = VlcExtensionsManager::new(Box::new(host));
        let mut menu = ExtensionMenu::new("Extensions");
        mgr.build_menu(&mut menu);

        assert_eq!(menu.items.len(), 5);

        // 0: Submenu with 2 items + separator + Deactivate
        match &menu.items[0] {
            ExtensionMenuItemKind::Submenu { title, submenu } => {
                assert_eq!(title, "WithMenu");
                assert_eq!(submenu.items.len(), 4);
                assert_eq!(
                    submenu.items[0],
                    ExtensionMenuItemKind::Action {
                        title: "Search".into(),
                        enabled: true,
                        state: MenuControlState::Off,
                        tag: Some(menu_map(5, 0)),
                        targets_manager: true,
                    }
                );
                assert_eq!(submenu.items[2], ExtensionMenuItemKind::Separator);
                assert_eq!(
                    submenu.items[3],
                    ExtensionMenuItemKind::Action {
                        title: "Deactivate".into(),
                        enabled: true,
                        state: MenuControlState::Off,
                        tag: Some(menu_map(0, 0)),
                        targets_manager: true,
                    }
                );
            }
            other => panic!("expected submenu at 0, got {other:?}"),
        }

        // 1: Submenu with disabled "Empty" + separator + Deactivate
        match &menu.items[1] {
            ExtensionMenuItemKind::Submenu { submenu, .. } => {
                assert_eq!(submenu.items.len(), 3);
                assert_eq!(
                    submenu.items[0],
                    ExtensionMenuItemKind::Action {
                        title: "Empty".into(),
                        enabled: false,
                        state: MenuControlState::Off,
                        tag: None,
                        targets_manager: false,
                    }
                );
            }
            other => panic!("expected submenu at 1, got {other:?}"),
        }

        // 2: Broken menu logs warning and inserts disabled "Empty"
        assert!(mgr.logs().iter().any(|l| {
            l.level == ExtensionLogLevel::Warn
                && l.message.contains("Could not get menu for extension 'BrokenMenu'")
        }));

        // 3: Active non-trigger-only flat item has ControlState::On
        assert_eq!(
            menu.items[3],
            ExtensionMenuItemKind::Action {
                title: "ActiveFlat".into(),
                enabled: true,
                state: MenuControlState::On,
                tag: Some(menu_map(0, 3)),
                targets_manager: true,
            }
        );

        // 4: Trigger-only item never shows ControlState::On
        assert_eq!(
            menu.items[4],
            ExtensionMenuItemKind::Action {
                title: "TriggerOnly".into(),
                enabled: true,
                state: MenuControlState::Off,
                tag: Some(menu_map(0, 4)),
                targets_manager: true,
            }
        );
    }

    #[test]
    fn trigger_menu_and_player_notifications_dispatch_correctly() {
        let mut ext_toggle = MockExt::new("Toggle");
        ext_toggle.has_menu = true;
        ext_toggle.menu_items = Ok(vec![ExtensionMenuEntry {
            id: 0x002A,
            title: "Run".into(),
        }]);

        let mut ext_trig = MockExt::new("Oneshot");
        ext_trig.trigger_only = true;

        let shared_exts = Arc::new(Mutex::new(vec![ext_toggle, ext_trig]));
        let host = MockHost {
            autoload: true,
            should_fail: false,
            player_id: Some(2),
            exts: Arc::clone(&shared_exts),
            unloaded_count: Arc::new(Mutex::new(0)),
        };

        let mut mgr = VlcExtensionsManager::new(Box::new(host));

        // Out-of-bounds index logs debug message and safely returns.
        mgr.trigger_menu(menu_map(0, 99));
        assert!(mgr
            .logs()
            .iter()
            .any(|l| l.level == ExtensionLogLevel::Debug && l.message.contains("wrong id 99")));

        // Before activation, playing_changed/meta_changed should not notify ext 0.
        mgr.playing_changed(3);
        let item = ExtensionInputItem::default();
        mgr.meta_changed(Some(&item));

        // Activate ext 0 via action 0, trigger menu action 0x2A, and trigger ext 1.
        mgr.trigger_menu(menu_map(0, 0));
        mgr.trigger_menu(menu_map(0x002A, 0));
        mgr.trigger_menu(menu_map(0, 1));

        // Now ext 0 is active, so playing_changed and meta_changed reach it.
        mgr.playing_changed(4);
        mgr.meta_changed(Some(&item));

        {
            let exts = shared_exts.lock().unwrap_or_else(|e| e.into_inner());
            assert!(exts[0].activated);
            assert_eq!(exts[0].menu_triggers, vec![0x002A]);
            assert_eq!(exts[0].playing_states, vec![4]);
            assert_eq!(exts[0].meta_change_count, 1);
            assert_eq!(exts[1].triggered_count, 1);
            assert!(!exts[1].activated);
        }

        // Check menu reflects ext 0 activated with submenu and ext 1 trigger-only off.
        let mut menu = ExtensionMenu::new("Extensions");
        mgr.build_menu(&mut menu);
        assert!(matches!(
            &menu.items[0],
            ExtensionMenuItemKind::Submenu { title, .. } if title == "Toggle"
        ));
        assert!(matches!(
            &menu.items[1],
            ExtensionMenuItemKind::Action {
                title,
                state: MenuControlState::Off,
                ..
            } if title == "Oneshot"
        ));

        // Deactivate ext 0 via action 0.
        mgr.trigger_menu(menu_map(0, 0));
        assert!(!shared_exts.lock().unwrap_or_else(|e| e.into_inner())[0].activated);
    }
}
