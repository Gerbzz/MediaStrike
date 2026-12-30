//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/extensions/VLCExtensionsManager.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/windows/extensions/VLCExtensionsManager.h`
//! - Copyright (C) 2012 VideoLAN and authors (Brendon Justin)
//! - License: GPL-2.0-or-later (compatible with VideoLAN upstream LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Declares the macOS Cocoa extensions manager interface (`VLCExtensionsManager`)
//! for loading/unloading VLC Lua/script extensions, constructing the Cocoa
//! Extensions menu, dispatching menu triggers, and forwarding playback state
//! and input metadata notifications to active extensions.

use std::collections::BTreeMap;

use crate::prelude::*;

/// Packs a 16-bit menu action identifier and 16-bit extension index into a
/// 32-bit Cocoa menu item tag (`MENU_MAP(a, e)`).
pub const fn menu_map(action: u16, extension: u16) -> u32 {
    ((action as u32) << 16) | (extension as u32)
}

/// Extracts the 16-bit menu action identifier from a packed Cocoa menu item
/// tag (`MENU_GET_ACTION(a)`).
pub const fn menu_get_action(tag: u32) -> u16 {
    (tag >> 16) as u16
}

/// Extracts the 16-bit extension index from a packed Cocoa menu item tag
/// (`MENU_GET_EXTENSION(a)`).
pub const fn menu_get_extension(tag: u32) -> u16 {
    (tag & 0xFFFF) as u16
}

/// A single menu action exported by an active extension.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ExtensionMenuAction {
    /// Non-zero action identifier passed back to `trigger_menu`.
    pub id: u16,
    /// Localized or human-readable action title.
    pub title: String,
}

impl ExtensionMenuAction {
    /// Creates a new extension menu action entry.
    pub fn new(id: u16, title: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
        }
    }
}

/// Descriptor for a loaded VLC extension managed by `VlcExtensionsManager`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ExtensionEntry {
    /// Human-readable extension title (`extension_t::psz_title`).
    pub title: String,
    /// Whether this extension only supports one-shot triggering (`extension_TriggerOnly`).
    pub trigger_only: bool,
    /// Whether this extension is currently activated (`extension_IsActivated`).
    pub activated: bool,
    /// Whether this extension exposes a submenu when active (`extension_HasMenu`).
    pub has_menu: bool,
    /// Submenu actions returned by `extension_GetMenu`.
    pub menu_actions: Vec<ExtensionMenuAction>,
    /// Counter of one-shot trigger invocations (for trigger-only extensions).
    pub trigger_count: u64,
    /// Last action ID dispatched via `extension_TriggerMenu`.
    pub last_menu_action: Option<u16>,
    /// Last playback state reported via `playing_changed`.
    pub last_playing_state: Option<i32>,
    /// Last input metadata snapshot reported via `meta_changed`.
    pub last_meta: Option<VlcMeta>,
}

impl ExtensionEntry {
    /// Creates a new inactive extension entry with the given title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            trigger_only: false,
            activated: false,
            has_menu: false,
            menu_actions: Vec::new(),
            trigger_count: 0,
            last_menu_action: None,
            last_playing_state: None,
            last_meta: None,
        }
    }
}

/// Pure-Rust representation of a Cocoa `NSMenuItem` built by `build_menu`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ExtensionMenuItem {
    /// Display title of the menu item.
    pub title: String,
    /// Packed `(action, extension)` tag (`MENU_MAP(action, ext)`).
    pub tag: u32,
    /// Whether the item is enabled for user interaction.
    pub enabled: bool,
    /// Whether the item displays an active/checked state (`NSControlStateValueOn`).
    pub checked: bool,
    /// Whether this item represents a visual separator (`[NSMenuItem separatorItem]`).
    pub is_separator: bool,
    /// Optional nested submenu when an active extension provides menu actions.
    pub submenu: Option<ExtensionMenu>,
}

impl ExtensionMenuItem {
    /// Creates a standard clickable menu item.
    pub fn item(title: impl Into<String>, tag: u32) -> Self {
        Self {
            title: title.into(),
            tag,
            enabled: true,
            checked: false,
            is_separator: false,
            submenu: None,
        }
    }

    /// Creates a separator item.
    pub fn separator() -> Self {
        Self {
            title: String::new(),
            tag: 0,
            enabled: false,
            checked: false,
            is_separator: true,
            submenu: None,
        }
    }
}

/// Pure-Rust representation of a Cocoa `NSMenu` populated by `build_menu`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ExtensionMenu {
    /// Menu title.
    pub title: String,
    /// Ordered list of items in this menu.
    pub items: Vec<ExtensionMenuItem>,
}

impl ExtensionMenu {
    /// Creates an empty menu with the given title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            items: Vec::new(),
        }
    }

    /// Appends a menu item to the end of this menu.
    pub fn add_item(&mut self, item: ExtensionMenuItem) {
        self.items.push(item);
    }

    /// Appends a separator item to this menu.
    pub fn add_separator(&mut self) {
        self.items.push(ExtensionMenuItem::separator());
    }
}

/// Trait capturing the public interface declared in `VLCExtensionsManager.h`.
pub trait VlcExtensionsManagerInterface {
    /// Populates `ext_menu` with items and submenus for all loaded extensions
    /// (`- (void)buildMenu:(NSMenu *)extMenu`).
    fn build_menu(&mut self, ext_menu: &mut ExtensionMenu) -> VlcResult<()>;

    /// Loads the underlying extensions manager module (`- (BOOL)loadExtensions`).
    fn load_extensions(&mut self) -> bool;

    /// Unloads the extensions manager module (`- (void)unloadExtensions`).
    fn unload_extensions(&mut self);

    /// Unloads and reloads extensions (`- (void)reloadExtensions`).
    fn reload_extensions(&mut self);

    /// Dispatches a menu item trigger from its packed `(action, extension)` tag
    /// (`- (void)triggerMenu:(id)sender`).
    fn trigger_menu(&mut self, tag: u32) -> VlcResult<()>;

    /// Notifies all activated extensions of a playback state change
    /// (`- (void)playingChanged:(int)state`).
    fn playing_changed(&mut self, state: i32);

    /// Notifies all activated extensions of an input item metadata change
    /// (`- (void)metaChanged:(input_item_t *)p_input`).
    fn meta_changed(&mut self, input_meta: Option<&VlcMeta>);

    /// Returns `true` if the extensions manager module is currently loaded
    /// (`- (BOOL)isLoaded`).
    fn is_loaded(&self) -> bool;

    /// Returns `true` if loading failed or unloading is currently in progress
    /// (`- (BOOL)cannotLoad`).
    fn cannot_load(&self) -> bool;

    /// Returns `true` while `unload_extensions` is tearing down the manager
    /// (`@property (readonly) BOOL isUnloading`).
    fn is_unloading(&self) -> bool;
}

/// Pure-Rust state machine corresponding to `@interface VLCExtensionsManager : NSObject`.
#[derive(Debug, Clone)]
pub struct VlcExtensionsManager {
    loaded: bool,
    failed: bool,
    is_unloading: bool,
    simulate_load_failure: bool,
    extensions: Vec<ExtensionEntry>,
    dialog_titles: BTreeMap<u16, String>,
}

impl Default for VlcExtensionsManager {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcExtensionsManager {
    /// Creates an unloaded `VlcExtensionsManager` with default state.
    pub fn new() -> Self {
        Self {
            loaded: false,
            failed: false,
            is_unloading: false,
            simulate_load_failure: false,
            extensions: Vec::new(),
            dialog_titles: BTreeMap::new(),
        }
    }

    /// Configures whether subsequent `load_extensions` calls should fail
    /// (mirrors missing/failing `"extension"` module probe).
    pub fn set_simulate_load_failure(&mut self, should_fail: bool) {
        self.simulate_load_failure = should_fail;
    }

    /// Registers an extension descriptor in the manager's extension table.
    /// Returns its 16-bit extension index.
    pub fn register_extension(&mut self, entry: ExtensionEntry) -> VlcResult<u16> {
        let idx = u16::try_from(self.extensions.len())
            .map_err(|_| VlcError::InvalidArg("extension table capacity exceeded".into()))?;
        self.extensions.push(entry);
        Ok(idx)
    }

    /// Returns a slice of registered extensions.
    pub fn extensions(&self) -> &[ExtensionEntry] {
        &self.extensions
    }

    /// Returns a mutable reference to an extension by index.
    pub fn extension_mut(&mut self, index: u16) -> Option<&mut ExtensionEntry> {
        self.extensions.get_mut(index as usize)
    }

    /// Associates a dialog title with an extension index (mirroring the paired
    /// `VLCExtensionsDialogProvider` lifecycle).
    pub fn set_dialog_title(&mut self, extension_id: u16, title: impl Into<String>) {
        self.dialog_titles.insert(extension_id, title.into());
    }

    /// Returns the active dialog title for `extension_id`, if any.
    pub fn dialog_title(&self, extension_id: u16) -> Option<&str> {
        self.dialog_titles.get(&extension_id).map(|s| s.as_str())
    }
}

impl VlcExtensionsManagerInterface for VlcExtensionsManager {
    fn build_menu(&mut self, ext_menu: &mut ExtensionMenu) -> VlcResult<()> {
        if !self.is_loaded() && !self.load_extensions() {
            return Err(VlcError::Generic("unable to load extensions module".into()));
        }

        for (idx, ext) in self.extensions.iter().enumerate() {
            let ext_id = u16::try_from(idx)
                .map_err(|_| VlcError::InvalidArg("extension index exceeds u16".into()))?;

            if ext.activated && ext.has_menu {
                let mut submenu = ExtensionMenu::new(ext.title.clone());
                if ext.menu_actions.is_empty() {
                    let mut empty_item = ExtensionMenuItem::item("Empty", 0);
                    empty_item.enabled = false;
                    submenu.add_item(empty_item);
                } else {
                    for action in &ext.menu_actions {
                        submenu.add_item(ExtensionMenuItem::item(
                            action.title.clone(),
                            menu_map(action.id, ext_id),
                        ));
                    }
                }
                submenu.add_separator();
                submenu.add_item(ExtensionMenuItem::item(
                    "Deactivate",
                    menu_map(0, ext_id),
                ));

                let mut root_item = ExtensionMenuItem::item(ext.title.clone(), 0);
                root_item.submenu = Some(submenu);
                ext_menu.add_item(root_item);
            } else {
                let mut item = ExtensionMenuItem::item(ext.title.clone(), menu_map(0, ext_id));
                if !ext.trigger_only && ext.activated {
                    item.checked = true;
                }
                ext_menu.add_item(item);
            }
        }

        Ok(())
    }

    fn load_extensions(&mut self) -> bool {
        if !self.loaded {
            if self.simulate_load_failure {
                self.failed = true;
                return false;
            }
            self.loaded = true;
            self.is_unloading = false;
        }
        self.failed = false;
        true
    }

    fn unload_extensions(&mut self) {
        if !self.loaded {
            return;
        }
        self.is_unloading = true;
        for ext in &mut self.extensions {
            ext.activated = false;
        }
        self.dialog_titles.clear();
        self.loaded = false;
    }

    fn reload_extensions(&mut self) {
        self.unload_extensions();
        let _ = self.load_extensions();
    }

    fn trigger_menu(&mut self, tag: u32) -> VlcResult<()> {
        if !self.is_loaded() {
            return Err(VlcError::NoObj);
        }

        let ext_idx = menu_get_extension(tag) as usize;
        let action_id = menu_get_action(tag);

        let ext = self.extensions.get_mut(ext_idx).ok_or_else(|| {
            VlcError::NotFound(format!("extension id {ext_idx} out of range"))
        })?;

        if action_id == 0 {
            if ext.trigger_only {
                ext.trigger_count = ext.trigger_count.saturating_add(1);
            } else {
                ext.activated = !ext.activated;
            }
        } else {
            ext.last_menu_action = Some(action_id);
        }

        Ok(())
    }

    fn playing_changed(&mut self, state: i32) {
        if !self.loaded {
            return;
        }
        for ext in &mut self.extensions {
            if ext.activated {
                ext.last_playing_state = Some(state);
            }
        }
    }

    fn meta_changed(&mut self, input_meta: Option<&VlcMeta>) {
        if !self.loaded {
            return;
        }
        for ext in &mut self.extensions {
            if ext.activated {
                ext.last_meta = input_meta.cloned();
            }
        }
    }

    fn is_loaded(&self) -> bool {
        self.loaded
    }

    fn cannot_load(&self) -> bool {
        self.is_unloading || self.failed
    }

    fn is_unloading(&self) -> bool {
        self.is_unloading
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_tag_pack_and_unpack_roundtrip() {
        let tag = menu_map(0x1234, 0xABCD);
        assert_eq!(menu_get_action(tag), 0x1234);
        assert_eq!(menu_get_extension(tag), 0xABCD);

        let zero_action = menu_map(0, 42);
        assert_eq!(menu_get_action(zero_action), 0);
        assert_eq!(menu_get_extension(zero_action), 42);
    }

    #[test]
    fn load_unload_reload_and_cannot_load_states() {
        let mut mgr = VlcExtensionsManager::new();
        assert!(!mgr.is_loaded());
        assert!(!mgr.cannot_load());
        assert!(!mgr.is_unloading());

        mgr.set_simulate_load_failure(true);
        assert!(!mgr.load_extensions());
        assert!(!mgr.is_loaded());
        assert!(mgr.cannot_load());

        mgr.set_simulate_load_failure(false);
        assert!(mgr.load_extensions());
        assert!(mgr.is_loaded());
        assert!(!mgr.cannot_load());

        mgr.unload_extensions();
        assert!(!mgr.is_loaded());
        assert!(mgr.is_unloading());
        assert!(mgr.cannot_load());

        mgr.reload_extensions();
        assert!(mgr.is_loaded());
        assert!(!mgr.is_unloading());
        assert!(!mgr.cannot_load());
    }

    #[test]
    fn build_menu_and_trigger_menu_lifecycle() {
        let mut mgr = VlcExtensionsManager::new();

        let mut ext0 = ExtensionEntry::new("VLSub");
        ext0.has_menu = true;
        ext0.menu_actions = vec![
            ExtensionMenuAction::new(1, "Search by Hash"),
            ExtensionMenuAction::new(2, "Search by Name"),
        ];
        let id0 = mgr.register_extension(ext0).unwrap();

        let mut ext1 = ExtensionEntry::new("Quick Trigger");
        ext1.trigger_only = true;
        let id1 = mgr.register_extension(ext1).unwrap();

        let mut menu = ExtensionMenu::new("Extensions");
        mgr.build_menu(&mut menu).unwrap();
        assert!(mgr.is_loaded());
        assert_eq!(menu.items.len(), 2);
        assert!(!menu.items[0].checked);
        assert!(menu.items[0].submenu.is_none());

        // Activate ext0 (action = 0)
        mgr.trigger_menu(menu_map(0, id0)).unwrap();
        assert!(mgr.extensions()[id0 as usize].activated);

        // Trigger submenu action 2 on ext0
        mgr.trigger_menu(menu_map(2, id0)).unwrap();
        assert_eq!(mgr.extensions()[id0 as usize].last_menu_action, Some(2));

        // Trigger-only ext1 increments count without activating
        mgr.trigger_menu(menu_map(0, id1)).unwrap();
        assert!(!mgr.extensions()[id1 as usize].activated);
        assert_eq!(mgr.extensions()[id1 as usize].trigger_count, 1);

        // Rebuild menu now that ext0 is active with a submenu
        let mut active_menu = ExtensionMenu::new("Extensions");
        mgr.build_menu(&mut active_menu).unwrap();
        let sub = active_menu.items[0].submenu.as_ref().expect("expected submenu");
        // 2 actions + separator + Deactivate
        assert_eq!(sub.items.len(), 4);
        assert_eq!(sub.items[0].tag, menu_map(1, id0));
        assert!(sub.items[2].is_separator);
        assert_eq!(sub.items[3].title, "Deactivate");
        assert_eq!(sub.items[3].tag, menu_map(0, id0));
    }

    #[test]
    fn playing_changed_and_meta_changed_notify_only_activated_extensions() {
        let mut mgr = VlcExtensionsManager::new();
        let mut active_ext = ExtensionEntry::new("Active");
        active_ext.activated = true;
        let inactive_ext = ExtensionEntry::new("Inactive");

        let idx_active = mgr.register_extension(active_ext).unwrap();
        let idx_inactive = mgr.register_extension(inactive_ext).unwrap();

        assert!(mgr.load_extensions());
        mgr.playing_changed(3);

        let mut meta = VlcMeta::new();
        meta.set("title", "Sample Clip");
        mgr.meta_changed(Some(&meta));

        assert_eq!(mgr.extensions()[idx_active as usize].last_playing_state, Some(3));
        assert_eq!(
            mgr.extensions()[idx_active as usize]
                .last_meta
                .as_ref()
                .and_then(|m| m.get("title")),
            Some("Sample Clip")
        );
        assert_eq!(mgr.extensions()[idx_inactive as usize].last_playing_state, None);
        assert_eq!(mgr.extensions()[idx_inactive as usize].last_meta, None);

        // Out-of-range extension id returns NotFound
        let err = mgr.trigger_menu(menu_map(0, 99)).unwrap_err();
        assert!(matches!(err, VlcError::NotFound(_)));
    }
}
