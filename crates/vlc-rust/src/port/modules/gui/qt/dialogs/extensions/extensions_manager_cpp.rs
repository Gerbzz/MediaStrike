//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/extensions/extensions_manager.cpp`
//! (with declarations from `modules/gui/qt/dialogs/extensions/extensions_manager.hpp` and
//! `include/vlc_extensions.h`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/qt/dialogs/extensions/extensions_manager.cpp`
//! - Copyright (C) 2009-2010 VideoLAN and authors (Jean-Philippe André)
//! - Upstream license: GPL-2.0-or-later (`extensions_manager.cpp`) / LGPL-2.1-or-later (`vlc_extensions.h`)

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use crate::prelude::*;

/// VLC module capability queried when loading the extensions manager backend.
pub const EXTENSION_CAPABILITY: &str = "extension";

/// Extension display name targeted by [`ExtensionsManager::open_vlsub`].
pub const VLSUB_EXTENSION_NAME: &str = "VLsub";

/// Icon resource path for the submenu "Deactivate" action.
pub const DEACTIVATE_ICON_URI: &str = ":/menu/clear.svg";

/// Label shown when an active extension's submenu is empty or unavailable.
pub const EMPTY_MENU_LABEL: &str = "Empty";

/// Label shown on the submenu action that deactivates an active extension.
pub const DEACTIVATE_LABEL: &str = "Deactivate";

/// Pack a 16-bit menu action ID and a 16-bit extension index into a 32-bit
/// signal-mapper identifier (`MENU_MAP(a, e)`).
pub const fn menu_map(action_id: u16, ext_index: u16) -> u32 {
    ((action_id as u32) << 16) | (ext_index as u32)
}

/// Extract the 16-bit menu action ID from a packed identifier (`MENU_GET_ACTION(a)`).
pub const fn menu_get_action(mapped: u32) -> u16 {
    (mapped >> 16) as u16
}

/// Extract the 16-bit extension index from a packed identifier (`MENU_GET_EXTENSION(a)`).
pub const fn menu_get_extension(mapped: u32) -> u16 {
    (mapped & 0xFFFF) as u16
}

/// Player playback state mirrored from `PlayerController::PlayingState`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum PlayingState {
    #[default]
    Stopped = 0,
    Started = 1,
    Playing = 2,
    Paused = 3,
    Stopping = 4,
}

/// Minimal input item representation forwarded to player/extension hooks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub meta: VlcMeta,
}

/// Extension descriptor (`extension_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtensionDescriptor {
    pub name: String,
    pub title: Option<String>,
    pub author: Option<String>,
    pub version: Option<String>,
    pub url: Option<String>,
    pub description: Option<String>,
    pub short_description: Option<String>,
    pub icon_data: Vec<u8>,
}

impl ExtensionDescriptor {
    /// Display name matching `p_ext->psz_shortdescription ? p_ext->psz_shortdescription : p_ext->psz_title`.
    pub fn display_title(&self) -> Option<&str> {
        self.short_description
            .as_deref()
            .or(self.title.as_deref())
    }

    /// Title string suitable for diagnostic log messages.
    pub fn log_title(&self) -> &str {
        self.title.as_deref().unwrap_or(self.name.as_str())
    }
}

/// Single entry returned by `extension_GetMenu`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionMenuEntry {
    pub id: u16,
    pub title: String,
}

/// Log severity levels mirroring `msg_Dbg`, `msg_Warn`, and `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LogLevel {
    Debug,
    Warn,
    Error,
}

/// Captured diagnostic message on [`QtIntf`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    pub level: LogLevel,
    pub message: String,
}

/// Qt interface context (`qt_intf_t`).
#[derive(Debug, Clone, Default)]
pub struct QtIntf {
    pub player_id: Option<String>,
    pub logs: Vec<LogEntry>,
}

impl QtIntf {
    pub fn new(player_id: Option<String>) -> Self {
        Self {
            player_id,
            logs: Vec::new(),
        }
    }

    pub fn log_dbg(&mut self, msg: impl Into<String>) {
        self.logs.push(LogEntry {
            level: LogLevel::Debug,
            message: msg.into(),
        });
    }

    pub fn log_warn(&mut self, msg: impl Into<String>) {
        self.logs.push(LogEntry {
            level: LogLevel::Warn,
            message: msg.into(),
        });
    }

    pub fn log_err(&mut self, msg: impl Into<String>) {
        self.logs.push(LogEntry {
            level: LogLevel::Error,
            message: msg.into(),
        });
    }
}

/// Action entry within an [`ExtensionMenu`], modeling `QAction`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuAction {
    pub action_id: usize,
    pub text: String,
    pub icon: Option<String>,
    pub checkable: bool,
    pub checked: bool,
    pub enabled: bool,
    pub submenu: Option<ExtensionMenu>,
}

/// Item within an [`ExtensionMenu`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuItem {
    Action(MenuAction),
    Separator,
}

/// Global monotonic counter for [`MenuAction::action_id`] so actions across
/// parent menus and submenus never collide inside [`SignalMapper`].
static NEXT_MENU_ACTION_ID: AtomicUsize = AtomicUsize::new(1);

/// Pure-Rust representation of `QMenu` populated by [`ExtensionsManager::menu`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtensionMenu {
    pub title: String,
    pub items: Vec<MenuItem>,
}

impl ExtensionMenu {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            items: Vec::new(),
        }
    }

    fn alloc_action_id(&mut self) -> usize {
        NEXT_MENU_ACTION_ID.fetch_add(1, Ordering::Relaxed)
    }

    pub fn add_action(&mut self, text: impl Into<String>) -> &mut MenuAction {
        let id = self.alloc_action_id();
        self.items.push(MenuItem::Action(MenuAction {
            action_id: id,
            text: text.into(),
            icon: None,
            checkable: false,
            checked: false,
            enabled: true,
            submenu: None,
        }));
        match self.items.last_mut() {
            Some(MenuItem::Action(action)) => action,
            _ => unreachable!("just pushed MenuItem::Action"),
        }
    }

    pub fn add_action_with_icon(
        &mut self,
        icon: impl Into<String>,
        text: impl Into<String>,
    ) -> &mut MenuAction {
        let action = self.add_action(text);
        action.icon = Some(icon.into());
        action
    }

    pub fn add_submenu(&mut self, submenu: ExtensionMenu) -> &mut MenuAction {
        let id = self.alloc_action_id();
        let title = submenu.title.clone();
        self.items.push(MenuItem::Action(MenuAction {
            action_id: id,
            text: title,
            icon: None,
            checkable: false,
            checked: false,
            enabled: true,
            submenu: Some(submenu),
        }));
        match self.items.last_mut() {
            Some(MenuItem::Action(action)) => action,
            _ => unreachable!("just pushed MenuItem::Action"),
        }
    }

    pub fn add_separator(&mut self) {
        self.items.push(MenuItem::Separator);
    }
}

/// Pure-Rust equivalent of `QSignalMapper` mapping menu action IDs to packed
/// `(action_id, ext_index)` integers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SignalMapper {
    mappings: HashMap<usize, i32>,
}

impl SignalMapper {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_mapping(&mut self, action_id: usize, mapped: i32) {
        self.mappings.insert(action_id, mapped);
    }

    pub fn mapping(&self, action_id: usize) -> Option<i32> {
        self.mappings.get(&action_id).copied()
    }

    pub fn clear(&mut self) {
        self.mappings.clear();
    }

    pub fn len(&self) -> usize {
        self.mappings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.mappings.is_empty()
    }
}

/// Dialog provider trait mirroring `ExtensionsDialogProvider`.
pub trait ExtensionsDialogProvider {
    fn is_active(&self) -> bool {
        true
    }
}

/// Default dialog provider created when extensions load.
#[derive(Debug, Default)]
pub struct DefaultExtensionsDialogProvider {
    pub player_id: Option<String>,
}

impl ExtensionsDialogProvider for DefaultExtensionsDialogProvider {}

/// Operations implemented by an extensions manager module (`vlc_extensions_manager_operations`).
pub trait ExtensionsBackend {
    fn activate(&mut self, ext: &ExtensionDescriptor) -> VlcResult<()>;
    fn deactivate(&mut self, ext: &ExtensionDescriptor) -> VlcResult<()>;
    fn is_activated(&self, ext: &ExtensionDescriptor) -> bool;
    fn has_menu(&self, ext: &ExtensionDescriptor) -> bool;
    fn get_menu(&mut self, ext: &ExtensionDescriptor) -> VlcResult<Vec<ExtensionMenuEntry>>;
    fn trigger_only(&self, ext: &ExtensionDescriptor) -> bool;
    fn trigger(&mut self, ext: &ExtensionDescriptor) -> VlcResult<()>;
    fn trigger_menu(&mut self, ext: &ExtensionDescriptor, action_id: u16) -> VlcResult<()>;

    fn set_input(
        &mut self,
        _ext: &ExtensionDescriptor,
        _input: Option<&InputItem>,
    ) -> VlcResult<()> {
        Ok(())
    }

    fn playing_changed(
        &mut self,
        ext: &ExtensionDescriptor,
        state: PlayingState,
    ) -> VlcResult<()>;

    fn meta_changed(&mut self, ext: &ExtensionDescriptor) -> VlcResult<()>;
}

/// Loaded module payload returned by [`ExtensionsModuleLoader::load_module`].
pub struct LoadedExtensionsModule {
    pub module_name: String,
    pub extensions: Vec<ExtensionDescriptor>,
    pub backend: Box<dyn ExtensionsBackend>,
}

/// Module loader abstraction mirroring `vlc_object_create`, `module_need`, and
/// `ExtensionsDialogProvider` construction.
pub trait ExtensionsModuleLoader {
    fn create_manager_object(&mut self, _intf: &QtIntf) -> VlcResult<()> {
        Ok(())
    }

    fn load_module(
        &mut self,
        capability: &str,
        player: Option<&str>,
    ) -> VlcResult<LoadedExtensionsModule>;

    fn create_dialog_provider(&mut self, intf: &QtIntf) -> Box<dyn ExtensionsDialogProvider> {
        Box::new(DefaultExtensionsDialogProvider {
            player_id: intf.player_id.clone(),
        })
    }
}

/// Active `extensions_manager_t` object guarded by `lock`.
pub struct ExtensionsManagerInstance {
    pub player: Option<String>,
    pub module_name: String,
    pub extensions: Mutex<Vec<ExtensionDescriptor>>,
    pub backend: Box<dyn ExtensionsBackend>,
}

/// Events emitted by [`ExtensionsManager`] (mirroring Qt signals).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ExtensionsEvent {
    ExtensionsUpdated,
}

/// Qt extensions manager (`ExtensionsManager`).
pub struct ExtensionsManager {
    intf: QtIntf,
    loader: Box<dyn ExtensionsModuleLoader>,
    p_extensions_manager: Option<ExtensionsManagerInstance>,
    p_edp: Option<Box<dyn ExtensionsDialogProvider>>,
    menu_mapper: SignalMapper,
    b_unloading: bool,
    b_failed: bool,
    events: Vec<ExtensionsEvent>,
}

impl ExtensionsManager {
    /// Construct a new [`ExtensionsManager`] (`ExtensionsManager::ExtensionsManager`).
    pub fn new(intf: QtIntf, loader: Box<dyn ExtensionsModuleLoader>) -> Self {
        Self {
            intf,
            loader,
            p_extensions_manager: None,
            p_edp: None,
            menu_mapper: SignalMapper::new(),
            b_unloading: false,
            b_failed: false,
            events: Vec::new(),
        }
    }

    /// Return whether an extensions module is currently loaded (`isLoaded`).
    pub fn is_loaded(&self) -> bool {
        self.p_extensions_manager.is_some()
    }

    /// Return whether loading is currently blocked or previously failed (`cannotLoad`).
    pub fn cannot_load(&self) -> bool {
        self.b_unloading || self.b_failed
    }

    /// Return whether extensions are currently unloading (`isUnloading`).
    pub fn is_unloading(&self) -> bool {
        self.b_unloading
    }

    /// Access the underlying `extensions_manager_t` if loaded (`getManager`).
    pub fn get_manager(&self) -> Option<&ExtensionsManagerInstance> {
        self.p_extensions_manager.as_ref()
    }

    /// Mutably access the underlying `extensions_manager_t` if loaded.
    pub fn get_manager_mut(&mut self) -> Option<&mut ExtensionsManagerInstance> {
        self.p_extensions_manager.as_mut()
    }

    /// Return whether a dialog provider instance is currently attached.
    pub fn has_dialog_provider(&self) -> bool {
        self.p_edp.is_some()
    }

    pub fn intf(&self) -> &QtIntf {
        &self.intf
    }

    pub fn menu_mapper(&self) -> &SignalMapper {
        &self.menu_mapper
    }

    pub fn events(&self) -> &[ExtensionsEvent] {
        &self.events
    }

    pub fn take_events(&mut self) -> Vec<ExtensionsEvent> {
        std::mem::take(&mut self.events)
    }

    fn emit_extensions_updated(&mut self) {
        self.events.push(ExtensionsEvent::ExtensionsUpdated);
    }

    /// Load the extensions module and dialog provider (`ExtensionsManager::loadExtensions`).
    pub fn load_extensions(&mut self) -> bool {
        if self.p_extensions_manager.is_none() {
            if self.loader.create_manager_object(&self.intf).is_err() {
                self.b_failed = true;
                self.emit_extensions_updated();
                return false;
            }

            let player = self.intf.player_id.clone();
            let loaded = match self
                .loader
                .load_module(EXTENSION_CAPABILITY, player.as_deref())
            {
                Ok(module) => module,
                Err(_) => {
                    self.intf.log_err("Unable to load extensions module");
                    self.p_extensions_manager = None;
                    self.b_failed = true;
                    self.emit_extensions_updated();
                    return false;
                }
            };

            debug_assert!(self.p_edp.is_none());
            self.p_edp = Some(self.loader.create_dialog_provider(&self.intf));
            self.p_extensions_manager = Some(ExtensionsManagerInstance {
                player,
                module_name: loaded.module_name,
                extensions: Mutex::new(loaded.extensions),
                backend: loaded.backend,
            });
            self.b_unloading = false;
        }

        self.b_failed = false;
        self.emit_extensions_updated();
        true
    }

    /// Deactivate all extensions and unload the module (`ExtensionsManager::unloadExtensions`).
    pub fn unload_extensions(&mut self) {
        let Some(mut mgr) = self.p_extensions_manager.take() else {
            return;
        };

        self.b_unloading = true;
        if let Ok(exts) = mgr.extensions.lock() {
            for ext in exts.iter() {
                let _ = mgr.backend.deactivate(ext);
            }
        }
        self.p_edp = None;
    }

    /// Unload and immediately reload extensions (`ExtensionsManager::reloadExtensions`).
    pub fn reload_extensions(&mut self) {
        self.unload_extensions();
        self.load_extensions();
        self.emit_extensions_updated();
    }

    /// Populate `current` with menu actions for every loaded extension (`ExtensionsManager::menu`).
    pub fn menu(&mut self, current: &mut ExtensionMenu) {
        if !self.is_loaded() {
            return;
        }

        let Some(mgr) = self.p_extensions_manager.as_mut() else {
            return;
        };

        let Ok(exts) = mgr.extensions.lock() else {
            return;
        };

        for (i_ext, ext) in exts.iter().enumerate() {
            let Ok(ext_idx) = u16::try_from(i_ext) else {
                break;
            };
            let b_active = mgr.backend.is_activated(ext);
            let label = ext
                .display_title()
                .unwrap_or(ext.name.as_str())
                .to_owned();

            if b_active && mgr.backend.has_menu(ext) {
                let mut submenu = ExtensionMenu::new(label);

                match mgr.backend.get_menu(ext) {
                    Ok(entries) => {
                        let i_num = entries.len();
                        for entry in entries {
                            let action = submenu.add_action(entry.title);
                            let action_id = action.action_id;
                            self.menu_mapper
                                .set_mapping(action_id, menu_map(entry.id, ext_idx) as i32);
                        }
                        if i_num == 0 {
                            let action = submenu.add_action(EMPTY_MENU_LABEL);
                            action.enabled = false;
                        }
                    }
                    Err(_) => {
                        self.intf.log_warn(format!(
                            "Could not get menu for extension '{}'",
                            ext.log_title()
                        ));
                        let action = submenu.add_action(EMPTY_MENU_LABEL);
                        action.enabled = false;
                    }
                }

                submenu.add_separator();
                let deactivate_action =
                    submenu.add_action_with_icon(DEACTIVATE_ICON_URI, DEACTIVATE_LABEL);
                let deactivate_id = deactivate_action.action_id;
                self.menu_mapper
                    .set_mapping(deactivate_id, menu_map(0, ext_idx) as i32);

                let parent_action = current.add_submenu(submenu);
                parent_action.checkable = true;
                parent_action.checked = true;
            } else {
                let action = current.add_action(label);
                let action_id = action.action_id;
                self.menu_mapper
                    .set_mapping(action_id, menu_map(0, ext_idx) as i32);

                if !mgr.backend.trigger_only(ext) {
                    action.checkable = true;
                    action.checked = b_active;
                }
            }
        }
    }

    /// Locate and trigger the `"VLsub"` extension if loaded (`ExtensionsManager::openVLsub`).
    pub fn open_vlsub(&mut self) {
        if !self.is_loaded() {
            return;
        }

        let found_idx = {
            let Some(mgr) = self.p_extensions_manager.as_ref() else {
                return;
            };
            let Ok(exts) = mgr.extensions.lock() else {
                return;
            };
            exts.iter()
                .position(|ext| ext.display_title() == Some(VLSUB_EXTENSION_NAME))
        };

        if let Some(idx) = found_idx {
            if let Ok(ext_idx) = u16::try_from(idx) {
                self.trigger_menu(menu_map(0, ext_idx) as i32);
            }
        }
    }

    /// Dispatch a packed menu action (`ExtensionsManager::triggerMenu`).
    pub fn trigger_menu(&mut self, id: i32) {
        let raw_id = id as u32;
        let i_ext = menu_get_extension(raw_id);
        let i_action = menu_get_action(raw_id);

        let ext = {
            let Some(mgr) = self.p_extensions_manager.as_ref() else {
                return;
            };
            let Ok(exts) = mgr.extensions.lock() else {
                return;
            };
            if usize::from(i_ext) >= exts.len() {
                self.intf
                    .log_dbg(format!("can't trigger extension with wrong id {i_ext}"));
                return;
            }
            exts[usize::from(i_ext)].clone()
        };

        let Some(mgr) = self.p_extensions_manager.as_mut() else {
            return;
        };

        if i_action == 0 {
            self.intf.log_dbg(format!(
                "activating or triggering extension '{}'",
                ext.log_title()
            ));

            if mgr.backend.trigger_only(&ext) {
                let _ = mgr.backend.trigger(&ext);
            } else if !mgr.backend.is_activated(&ext) {
                let _ = mgr.backend.activate(&ext);
            } else {
                let _ = mgr.backend.deactivate(&ext);
            }
        } else {
            self.intf.log_dbg(format!(
                "triggering extension '{}', on menu with id = 0x{i_action:x}",
                ext.log_title()
            ));
            let _ = mgr.backend.trigger_menu(&ext, i_action);
        }
    }

    /// Slot connected to `PlayerController::inputChanged` (`ExtensionsManager::inputChanged`).
    ///
    /// Upstream `extensions_manager.cpp` leaves this unimplemented (`//FIXME unimplemented`).
    pub fn input_changed(&mut self) {}

    /// Notify active extensions of a player state change (`ExtensionsManager::playingChanged`).
    pub fn playing_changed(&mut self, state: PlayingState) {
        let Some(mgr) = self.p_extensions_manager.as_mut() else {
            return;
        };
        let Ok(exts) = mgr.extensions.lock() else {
            return;
        };

        for ext in exts.iter() {
            if mgr.backend.is_activated(ext) {
                let _ = mgr.backend.playing_changed(ext, state);
            }
        }
    }

    /// Notify active extensions of an input metadata change (`ExtensionsManager::metaChanged`).
    pub fn meta_changed(&mut self, _input: Option<&InputItem>) {
        let Some(mgr) = self.p_extensions_manager.as_mut() else {
            return;
        };
        let Ok(exts) = mgr.extensions.lock() else {
            return;
        };

        for ext in exts.iter() {
            if mgr.backend.is_activated(ext) {
                let _ = mgr.backend.meta_changed(ext);
            }
        }
    }
}

impl Drop for ExtensionsManager {
    fn drop(&mut self) {
        self.intf.log_dbg("Killing extension dialog provider");
        self.unload_extensions();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Debug, Default)]
    struct MockState {
        active: HashMap<String, bool>,
        has_menu: HashMap<String, bool>,
        trigger_only: HashMap<String, bool>,
        menus: HashMap<String, VlcResult<Vec<ExtensionMenuEntry>>>,
        triggers: Vec<String>,
        menu_triggers: Vec<(String, u16)>,
        deactivations: Vec<String>,
        playing_events: Vec<(String, PlayingState)>,
        meta_events: Vec<String>,
    }

    struct MockBackend {
        state: Rc<RefCell<MockState>>,
    }

    impl ExtensionsBackend for MockBackend {
        fn activate(&mut self, ext: &ExtensionDescriptor) -> VlcResult<()> {
            self.state
                .borrow_mut()
                .active
                .insert(ext.name.clone(), true);
            Ok(())
        }

        fn deactivate(&mut self, ext: &ExtensionDescriptor) -> VlcResult<()> {
            let mut st = self.state.borrow_mut();
            st.active.insert(ext.name.clone(), false);
            st.deactivations.push(ext.name.clone());
            Ok(())
        }

        fn is_activated(&self, ext: &ExtensionDescriptor) -> bool {
            *self
                .state
                .borrow()
                .active
                .get(&ext.name)
                .unwrap_or(&false)
        }

        fn has_menu(&self, ext: &ExtensionDescriptor) -> bool {
            *self
                .state
                .borrow()
                .has_menu
                .get(&ext.name)
                .unwrap_or(&false)
        }

        fn get_menu(&mut self, ext: &ExtensionDescriptor) -> VlcResult<Vec<ExtensionMenuEntry>> {
            self.state
                .borrow()
                .menus
                .get(&ext.name)
                .cloned()
                .unwrap_or_else(|| Ok(Vec::new()))
        }

        fn trigger_only(&self, ext: &ExtensionDescriptor) -> bool {
            *self
                .state
                .borrow()
                .trigger_only
                .get(&ext.name)
                .unwrap_or(&false)
        }

        fn trigger(&mut self, ext: &ExtensionDescriptor) -> VlcResult<()> {
            self.state.borrow_mut().triggers.push(ext.name.clone());
            Ok(())
        }

        fn trigger_menu(&mut self, ext: &ExtensionDescriptor, action_id: u16) -> VlcResult<()> {
            self.state
                .borrow_mut()
                .menu_triggers
                .push((ext.name.clone(), action_id));
            Ok(())
        }

        fn playing_changed(
            &mut self,
            ext: &ExtensionDescriptor,
            state: PlayingState,
        ) -> VlcResult<()> {
            self.state
                .borrow_mut()
                .playing_events
                .push((ext.name.clone(), state));
            Ok(())
        }

        fn meta_changed(&mut self, ext: &ExtensionDescriptor) -> VlcResult<()> {
            self.state.borrow_mut().meta_events.push(ext.name.clone());
            Ok(())
        }
    }

    struct MockLoader {
        fail_create: bool,
        fail_module: bool,
        extensions: Vec<ExtensionDescriptor>,
        state: Rc<RefCell<MockState>>,
    }

    impl ExtensionsModuleLoader for MockLoader {
        fn create_manager_object(&mut self, _intf: &QtIntf) -> VlcResult<()> {
            if self.fail_create {
                Err(VlcError::NoMem)
            } else {
                Ok(())
            }
        }

        fn load_module(
            &mut self,
            capability: &str,
            _player: Option<&str>,
        ) -> VlcResult<LoadedExtensionsModule> {
            assert_eq!(capability, EXTENSION_CAPABILITY);
            if self.fail_module {
                return Err(VlcError::NotFound("no extension module".into()));
            }
            Ok(LoadedExtensionsModule {
                module_name: "lua".into(),
                extensions: self.extensions.clone(),
                backend: Box::new(MockBackend {
                    state: Rc::clone(&self.state),
                }),
            })
        }
    }

    fn make_ext(name: &str, title: &str, short_desc: Option<&str>) -> ExtensionDescriptor {
        ExtensionDescriptor {
            name: name.into(),
            title: Some(title.into()),
            short_description: short_desc.map(str::to_owned),
            ..Default::default()
        }
    }

    #[test]
    fn menu_map_roundtrip_and_extremes() {
        for (action, ext) in [(0, 0), (1, 0), (0x1234, 0xABCD), (u16::MAX, u16::MAX)] {
            let packed = menu_map(action, ext);
            let signed = packed as i32;
            let unpacked = signed as u32;
            assert_eq!(menu_get_action(unpacked), action);
            assert_eq!(menu_get_extension(unpacked), ext);
        }
    }

    #[test]
    fn load_unload_reload_state_machine_and_failures() {
        let state = Rc::new(RefCell::new(MockState::default()));
        state.borrow_mut().active.insert("ext_a".into(), true);

        let mut mgr_fail_create = ExtensionsManager::new(
            QtIntf::new(Some("main-player".into())),
            Box::new(MockLoader {
                fail_create: true,
                fail_module: false,
                extensions: vec![],
                state: Rc::clone(&state),
            }),
        );
        assert!(!mgr_fail_create.is_loaded());
        assert!(!mgr_fail_create.cannot_load());
        assert!(!mgr_fail_create.load_extensions());
        assert!(mgr_fail_create.cannot_load());
        assert_eq!(
            mgr_fail_create.take_events(),
            vec![ExtensionsEvent::ExtensionsUpdated]
        );

        let mut mgr_fail_module = ExtensionsManager::new(
            QtIntf::new(Some("main-player".into())),
            Box::new(MockLoader {
                fail_create: false,
                fail_module: true,
                extensions: vec![],
                state: Rc::clone(&state),
            }),
        );
        assert!(!mgr_fail_module.load_extensions());
        assert!(mgr_fail_module.cannot_load());
        assert!(
            mgr_fail_module
                .intf()
                .logs
                .iter()
                .any(|l| l.level == LogLevel::Error
                    && l.message == "Unable to load extensions module")
        );

        let mut mgr = ExtensionsManager::new(
            QtIntf::new(Some("main-player".into())),
            Box::new(MockLoader {
                fail_create: false,
                fail_module: false,
                extensions: vec![make_ext("ext_a", "Ext A", None)],
                state: Rc::clone(&state),
            }),
        );
        assert!(mgr.load_extensions());
        assert!(mgr.is_loaded());
        assert!(!mgr.cannot_load());
        assert!(!mgr.is_unloading());

        mgr.unload_extensions();
        assert!(!mgr.is_loaded());
        assert!(mgr.is_unloading());
        assert!(mgr.cannot_load());
        assert_eq!(state.borrow().deactivations, vec!["ext_a".to_string()]);

        mgr.reload_extensions();
        assert!(mgr.is_loaded());
        assert!(!mgr.is_unloading());
        assert!(!mgr.cannot_load());
        // 1 from initial load_extensions + 1 from load_extensions inside reload + 1 from reload_extensions
        assert_eq!(mgr.take_events().len(), 3);
    }

    #[test]
    fn menu_builds_active_submenu_empty_fallback_and_trigger_only() {
        let state = Rc::new(RefCell::new(MockState::default()));
        {
            let mut st = state.borrow_mut();
            st.active.insert("inactive".into(), false);
            st.active.insert("menu_ext".into(), true);
            st.has_menu.insert("menu_ext".into(), true);
            st.menus.insert(
                "menu_ext".into(),
                Ok(vec![
                    ExtensionMenuEntry {
                        id: 10,
                        title: "First".into(),
                    },
                    ExtensionMenuEntry {
                        id: 20,
                        title: "Second".into(),
                    },
                ]),
            );
            st.active.insert("err_menu".into(), true);
            st.has_menu.insert("err_menu".into(), true);
            st.menus
                .insert("err_menu".into(), Err(VlcError::Generic("boom".into())));
            st.trigger_only.insert("trig".into(), true);
        }

        let mut mgr = ExtensionsManager::new(
            QtIntf::default(),
            Box::new(MockLoader {
                fail_create: false,
                fail_module: false,
                extensions: vec![
                    make_ext("inactive", "Inactive", None),
                    make_ext("menu_ext", "Menu Ext", Some("Menu Short")),
                    make_ext("err_menu", "Broken Menu", None),
                    make_ext("trig", "Trigger Only", None),
                ],
                state,
            }),
        );
        assert!(mgr.load_extensions());

        let mut root = ExtensionMenu::new("Extensions");
        mgr.menu(&mut root);
        assert_eq!(root.items.len(), 4);

        match &root.items[0] {
            MenuItem::Action(a) => {
                assert_eq!(a.text, "Inactive");
                assert!(a.checkable);
                assert!(!a.checked);
                assert_eq!(mgr.menu_mapper().mapping(a.action_id), Some(menu_map(0, 0) as i32));
            }
            _ => panic!("expected Action"),
        }

        match &root.items[1] {
            MenuItem::Action(a) => {
                assert_eq!(a.text, "Menu Short");
                assert!(a.checkable);
                assert!(a.checked);
                let sub = a.submenu.as_ref().expect("expected submenu");
                assert_eq!(sub.items.len(), 4);
                match &sub.items[0] {
                    MenuItem::Action(entry) => {
                        assert_eq!(entry.text, "First");
                        assert_eq!(
                            mgr.menu_mapper().mapping(entry.action_id),
                            Some(menu_map(10, 1) as i32)
                        );
                    }
                    _ => panic!("expected submenu action"),
                }
                assert_eq!(sub.items[2], MenuItem::Separator);
                match &sub.items[3] {
                    MenuItem::Action(deact) => {
                        assert_eq!(deact.text, DEACTIVATE_LABEL);
                        assert_eq!(deact.icon.as_deref(), Some(DEACTIVATE_ICON_URI));
                        assert_eq!(
                            mgr.menu_mapper().mapping(deact.action_id),
                            Some(menu_map(0, 1) as i32)
                        );
                    }
                    _ => panic!("expected deactivate action"),
                }
            }
            _ => panic!("expected submenu parent action"),
        }

        match &root.items[2] {
            MenuItem::Action(a) => {
                let sub = a.submenu.as_ref().expect("expected error fallback submenu");
                match &sub.items[0] {
                    MenuItem::Action(empty) => {
                        assert_eq!(empty.text, EMPTY_MENU_LABEL);
                        assert!(!empty.enabled);
                    }
                    _ => panic!("expected Empty action"),
                }
            }
            _ => panic!("expected Action"),
        }

        match &root.items[3] {
            MenuItem::Action(a) => {
                assert_eq!(a.text, "Trigger Only");
                assert!(!a.checkable);
                assert_eq!(mgr.menu_mapper().mapping(a.action_id), Some(menu_map(0, 3) as i32));
            }
            _ => panic!("expected Action"),
        }
    }

    #[test]
    fn trigger_menu_activation_deactivation_and_bounds() {
        let state = Rc::new(RefCell::new(MockState::default()));
        state.borrow_mut().trigger_only.insert("trig".into(), true);

        let mut mgr = ExtensionsManager::new(
            QtIntf::default(),
            Box::new(MockLoader {
                fail_create: false,
                fail_module: false,
                extensions: vec![
                    make_ext("toggle", "Toggle Ext", None),
                    make_ext("trig", "Trig Ext", None),
                ],
                state: Rc::clone(&state),
            }),
        );
        assert!(mgr.load_extensions());

        // Toggle activate then deactivate
        mgr.trigger_menu(menu_map(0, 0) as i32);
        assert_eq!(state.borrow().active.get("toggle"), Some(&true));
        mgr.trigger_menu(menu_map(0, 0) as i32);
        assert_eq!(state.borrow().active.get("toggle"), Some(&false));

        // Trigger-only extension
        mgr.trigger_menu(menu_map(0, 1) as i32);
        assert_eq!(state.borrow().triggers, vec!["trig".to_string()]);

        // Submenu action id != 0
        mgr.trigger_menu(menu_map(0x42, 0) as i32);
        assert_eq!(state.borrow().menu_triggers, vec![("toggle".into(), 0x42)]);

        // Out-of-bounds extension index must log and return safely
        mgr.trigger_menu(menu_map(0, 2) as i32);
        assert!(
            mgr.intf()
                .logs
                .iter()
                .any(|l| l.message == "can't trigger extension with wrong id 2")
        );
    }

    #[test]
    fn open_vlsub_and_player_notifications() {
        let state = Rc::new(RefCell::new(MockState::default()));
        {
            let mut st = state.borrow_mut();
            st.active.insert("other".into(), false);
            st.active.insert("vlsub".into(), false);
            st.trigger_only.insert("vlsub".into(), true);
        }

        let mut mgr = ExtensionsManager::new(
            QtIntf::default(),
            Box::new(MockLoader {
                fail_create: false,
                fail_module: false,
                extensions: vec![
                    make_ext("other", "Other", None),
                    make_ext("vlsub", "vlsub.lua", Some("VLsub")),
                ],
                state: Rc::clone(&state),
            }),
        );
        assert!(mgr.load_extensions());

        mgr.open_vlsub();
        assert_eq!(state.borrow().triggers, vec!["vlsub".to_string()]);

        // Activate "other" and verify playingChanged/metaChanged only target active extensions
        mgr.trigger_menu(menu_map(0, 0) as i32);
        mgr.input_changed();
        mgr.playing_changed(PlayingState::Playing);
        let item = InputItem {
            uri: "file:///video.mkv".into(),
            name: "video.mkv".into(),
            meta: VlcMeta::new(),
        };
        mgr.meta_changed(Some(&item));

        let st = state.borrow();
        assert_eq!(st.playing_events, vec![("other".into(), PlayingState::Playing)]);
        assert_eq!(st.meta_events, vec!["other".to_string()]);
    }
}
