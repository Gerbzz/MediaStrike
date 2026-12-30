//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/preferences/preferences.cpp`.
//!
//! Upstream source: `modules/gui/qt/dialogs/preferences/preferences.cpp`
//! (with declarations from `modules/gui/qt/dialogs/preferences/preferences.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2006-2007 the VideoLAN team
//! - Authors: Clément Stenac, Jean-Baptiste Kempf
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later tree).
//!
//! Implements the Qt Preferences dialog controller state machine: view switching
//! (`Simple`, `Advanced`, `Expert`) with lazy initialization of trees/tables/panels,
//! panel selection, filtering, saving configuration (with error propagation, widget
//! geometry persistence, and restart-after-reset prompt), cancelling, and resetting
//! all preferences.

use std::fmt;

use crate::prelude::*;

/// Window role assigned to the preferences dialog (`setWindowRole("vlc-preferences")`).
pub const PREFS_WINDOW_ROLE: &str = "vlc-preferences";
/// Configuration variable controlling the initial preferences view (`qt-initial-prefs-view`).
pub const PREFS_INITIAL_VIEW_VAR: &str = "qt-initial-prefs-view";
/// Widget geometry persistence key (`"Preferences"`).
pub const PREFS_WIDGET_KEY: &str = "Preferences";
/// Default dialog width (`QSize(850, 700)`).
pub const PREFS_DEFAULT_WIDTH: i32 = 850;
/// Default dialog height (`QSize(850, 700)`).
pub const PREFS_DEFAULT_HEIGHT: i32 = 700;
/// Initial splitter pane widths for the advanced preferences view (`300 << 550`).
pub const ADVANCED_SPLITTER_SIZES: [i32; 2] = [300, 550];
/// Minimum height in pixels for the filter search inputs (`setMinimumHeight(26)`).
pub const FILTER_INPUT_MIN_HEIGHT: i32 = 26;
/// Number of simple preference categories (`SPrefsMax`).
pub const SPREFS_MAX: usize = 7;

/// Simple preferences categories matching `enum` in `simple_preferences.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(usize)]
pub enum SPrefsCategory {
    Interface = 0,
    Audio = 1,
    Video = 2,
    Subtitles = 3,
    InputAndCodecs = 4,
    Hotkeys = 5,
    MediaLibrary = 6,
}

impl SPrefsCategory {
    /// Default simple preferences category (`SPrefsDefaultCat = SPrefsInterface`).
    pub const DEFAULT: Self = Self::Interface;

    /// All categories in stack index order `0..SPREFS_MAX`.
    pub const ALL: [Self; SPREFS_MAX] = [
        Self::Interface,
        Self::Audio,
        Self::Video,
        Self::Subtitles,
        Self::InputAndCodecs,
        Self::Hotkeys,
        Self::MediaLibrary,
    ];

    /// Converts a zero-based stack index into a [`SPrefsCategory`].
    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::Interface),
            1 => Some(Self::Audio),
            2 => Some(Self::Video),
            3 => Some(Self::Subtitles),
            4 => Some(Self::InputAndCodecs),
            5 => Some(Self::Hotkeys),
            6 => Some(Self::MediaLibrary),
            _ => None,
        }
    }

    /// Returns the zero-based stack index.
    pub const fn as_index(self) -> usize {
        self as usize
    }
}

/// Active view page inside `PrefsDialog::stack` (`enum { SIMPLE, ADVANCED, EXPERT }`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(usize)]
pub enum PrefsViewMode {
    Simple = 0,
    Advanced = 1,
    Expert = 2,
}

impl PrefsViewMode {
    /// Maps `var_InheritInteger(p_intf, "qt-initial-prefs-view")` to a view mode.
    pub const fn from_initial_pref(value: i64) -> Self {
        match value {
            2 => Self::Expert,
            1 => Self::Advanced,
            _ => Self::Simple,
        }
    }

    /// Localized window title used when switching to this view.
    pub const fn window_title(self) -> &'static str {
        match self {
            Self::Simple => "Simple Preferences",
            Self::Advanced => "Advanced Preferences",
            Self::Expert => "Expert Preferences",
        }
    }
}

/// Acceptance / rejection state of the dialog (`accept()`, `reject()`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DialogResult {
    #[default]
    Open,
    Accepted,
    Rejected,
}

/// User response to the restart confirmation prompt after resetting preferences.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RestartPromptChoice {
    Yes,
    No,
}

/// User response to the reset confirmation prompt.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ResetConfirmChoice {
    Ok,
    Cancel,
}

/// Lightweight descriptor for a VLC module entry returned by `module_list_get`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PrefsModuleDescriptor {
    pub name: String,
    pub object_name: String,
    pub loaded: bool,
}

/// Row item in the expert preferences table (`ExpertPrefsTableItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ExpertPrefsItem {
    pub name: String,
    pub title: String,
    pub description: String,
    pub modified: bool,
}

/// Tree node in the advanced preferences tree (`PrefsTreeItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AdvPrefsNode {
    pub id: usize,
    pub title: String,
    pub category: String,
    pub loaded: bool,
    pub panel_created: bool,
}

/// State of the Simple preferences view.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SimpleViewState {
    pub tree_created: bool,
    pub tree_visible: bool,
    pub active_category: SPrefsCategory,
    pub panels_created: [bool; SPREFS_MAX],
}

impl Default for SimpleViewState {
    fn default() -> Self {
        Self {
            tree_created: false,
            tree_visible: false,
            active_category: SPrefsCategory::DEFAULT,
            panels_created: [false; SPREFS_MAX],
        }
    }
}

/// State of the Advanced preferences view.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AdvancedViewState {
    pub tree_created: bool,
    pub tree_visible: bool,
    pub filter_text: String,
    pub only_loaded: bool,
    pub splitter_sizes: [i32; 2],
    pub nodes: Vec<AdvPrefsNode>,
    pub active_node_id: Option<usize>,
}

/// State of the Expert preferences view.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ExpertViewState {
    pub table_created: bool,
    pub table_visible: bool,
    pub filter_text: String,
    pub modified_only: bool,
    pub items: Vec<ExpertPrefsItem>,
    pub selected_index: Option<usize>,
    pub expert_text: String,
    pub expert_longtext: String,
}

/// Host/Qt/VLC environment callbacks required by [`PrefsDialog`].
pub trait PrefsBackend {
    /// Reads `var_InheritInteger(p_intf, "qt-initial-prefs-view")`.
    fn inherit_initial_prefs_view(&self) -> i64;

    /// Loads module descriptors (`module_list_get`).
    fn load_module_list(&mut self) -> Vec<PrefsModuleDescriptor>;

    /// Builds initial advanced tree nodes from the loaded module list.
    fn build_advanced_nodes(&self, modules: &[PrefsModuleDescriptor]) -> Vec<AdvPrefsNode>;

    /// Builds initial expert table items from the loaded module list.
    fn build_expert_items(&self, modules: &[PrefsModuleDescriptor]) -> Vec<ExpertPrefsItem>;

    /// Applies changes in a created simple preferences panel (`SPrefsPanel::apply`).
    fn apply_simple_panel(&mut self, category: SPrefsCategory) -> VlcResult<()>;

    /// Applies changes in the advanced preferences tree (`PrefsTree::applyAll`).
    fn apply_advanced_tree(&mut self) -> VlcResult<()>;

    /// Applies changes in the expert preferences table (`ExpertPrefsTable::applyAll`).
    fn apply_expert_table(&mut self) -> VlcResult<()>;

    /// Persists VLC configuration (`config_SaveConfigFile`).
    fn save_config_file(&mut self) -> VlcResult<()>;

    /// Resets all VLC configuration items (`config_ResetAll`).
    fn reset_all_config(&mut self) -> VlcResult<()>;

    /// Clears persisted Qt settings (`getSettings()->clear()`).
    fn clear_qt_settings(&mut self);

    /// Notifies main interface to reload preferences (`p_mi->reloadPrefs()`).
    fn reload_prefs(&mut self);

    /// Notifies main interface to reload settings (`p_mi->reloadFromSettings()`).
    fn reload_from_settings(&mut self);

    /// Windows-specific language cleanup on `simple_panels[0]->cleanLang()`.
    fn clean_win32_lang(&mut self);

    /// Restores saved dialog geometry (`QVLCTools::restoreWidgetPosition`).
    fn restore_widget_position(&self, key: &str, default_size: (i32, i32)) -> (i32, i32);

    /// Saves dialog geometry (`QVLCTools::saveWidgetPosition`).
    fn save_widget_position(&mut self, key: &str, size: (i32, i32));

    /// Records a configuration save error (`DialogErrorModel::pushError`).
    fn push_save_error(&mut self, title: &str, message: &str);

    /// Queues opening the messages dialog when running as dialog provider.
    fn queue_messages_dialog(&mut self, verbosity: i32);

    /// Prompts the user to restart VLC after a preferences reset.
    fn ask_restart_required(&mut self, title: &str, message: &str) -> RestartPromptChoice;

    /// Prompts the user to confirm resetting all preferences.
    fn ask_reset_confirmation(&mut self, title: &str, message: &str) -> ResetConfirmChoice;

    /// Requests application exit (`emit p_intf->p_mi->askToQuit()`).
    fn ask_to_quit(&mut self);

    /// Emits a debug log line (`msg_Dbg`).
    fn msg_dbg(&mut self, message: &str);
}

/// Pure-Rust representation of `PrefsDialog` from `preferences.cpp` / `preferences.hpp`.
#[derive(Debug, Clone)]
pub struct PrefsDialog {
    pub window_title: String,
    pub window_role: String,
    pub modal: bool,
    pub delete_on_close: bool,
    pub active_view: PrefsViewMode,
    pub module_list: Option<Vec<PrefsModuleDescriptor>>,
    pub simple_view: SimpleViewState,
    pub advanced_view: AdvancedViewState,
    pub expert_view: ExpertViewState,
    pub widget_size: (i32, i32),
    pub preferences_reset_pending: bool,
    pub is_dialog_provider: bool,
    pub has_main_interface: bool,
    pub dialog_result: DialogResult,
}

impl PrefsDialog {
    /// Constructs and initializes the preferences dialog, mirroring `PrefsDialog::PrefsDialog`.
    pub fn new<B: PrefsBackend>(
        backend: &mut B,
        is_dialog_provider: bool,
        has_main_interface: bool,
    ) -> Self {
        let mut dialog = Self {
            window_title: "Preferences".to_string(),
            window_role: PREFS_WINDOW_ROLE.to_string(),
            modal: true,
            delete_on_close: true,
            active_view: PrefsViewMode::Simple,
            module_list: None,
            simple_view: SimpleViewState::default(),
            advanced_view: AdvancedViewState {
                splitter_sizes: ADVANCED_SPLITTER_SIZES,
                ..AdvancedViewState::default()
            },
            expert_view: ExpertViewState::default(),
            widget_size: (PREFS_DEFAULT_WIDTH, PREFS_DEFAULT_HEIGHT),
            preferences_reset_pending: false,
            is_dialog_provider,
            has_main_interface,
            dialog_result: DialogResult::Open,
        };

        let initial_view = PrefsViewMode::from_initial_pref(backend.inherit_initial_prefs_view());
        match initial_view {
            PrefsViewMode::Expert => dialog.set_expert(backend),
            PrefsViewMode::Advanced => dialog.set_advanced(backend),
            PrefsViewMode::Simple => dialog.set_simple(),
        }

        dialog.widget_size = backend.restore_widget_position(
            PREFS_WIDGET_KEY,
            (PREFS_DEFAULT_WIDTH, PREFS_DEFAULT_HEIGHT),
        );

        dialog
    }

    /// Switches to the Expert preferences view, lazily building the table model (`setExpert`).
    pub fn set_expert<B: PrefsBackend>(&mut self, backend: &mut B) {
        if !self.expert_view.table_created {
            let modules = self.ensure_module_list(backend).to_vec();
            let items = backend.build_expert_items(&modules);
            self.expert_view.items = items;
            self.expert_view.table_created = true;

            if !self.expert_view.items.is_empty() {
                self.change_expert_desc(Some(0));
            }
        }

        self.set_visible_view(PrefsViewMode::Expert);
        self.window_title = PrefsViewMode::Expert.window_title().to_string();
    }

    /// Switches to the Advanced preferences view, lazily building the tree (`setAdvanced`).
    pub fn set_advanced<B: PrefsBackend>(&mut self, backend: &mut B) {
        if !self.advanced_view.tree_created {
            let modules = self.ensure_module_list(backend).to_vec();
            let nodes = backend.build_advanced_nodes(&modules);
            let first_id = nodes.first().map(|n| n.id);
            self.advanced_view.nodes = nodes;
            self.advanced_view.tree_created = true;

            if let Some(id) = first_id {
                self.change_adv_panel(Some(id));
            }
        }

        self.set_visible_view(PrefsViewMode::Advanced);
        self.window_title = PrefsViewMode::Advanced.window_title().to_string();
    }

    /// Switches to the Simple preferences view, lazily building the category list (`setSimple`).
    pub fn set_simple(&mut self) {
        if !self.simple_view.tree_created {
            self.simple_view.tree_created = true;
        }

        if !self.simple_view.panels_created[SPrefsCategory::DEFAULT.as_index()] {
            self.change_simple_panel(SPrefsCategory::DEFAULT);
        }

        self.set_visible_view(PrefsViewMode::Simple);
        self.window_title = PrefsViewMode::Simple.window_title().to_string();
    }

    /// Switches the active simple panel, creating it on first visit (`changeSimplePanel`).
    pub fn change_simple_panel(&mut self, category: SPrefsCategory) {
        let idx = category.as_index();
        self.simple_view.panels_created[idx] = true;
        self.simple_view.active_category = category;
    }

    /// Switches the active advanced panel for `node_id`, creating it on first visit (`changeAdvPanel`).
    pub fn change_adv_panel(&mut self, node_id: Option<usize>) {
        let Some(id) = node_id else {
            return;
        };
        if let Some(node) = self.advanced_view.nodes.iter_mut().find(|n| n.id == id) {
            node.panel_created = true;
            self.advanced_view.active_node_id = Some(id);
        }
    }

    /// Updates the expert title and long description labels for `current_index` (`changeExpertDesc`).
    pub fn change_expert_desc(&mut self, current_index: Option<usize>) {
        let Some(idx) = current_index else {
            return;
        };
        if let Some(item) = self.expert_view.items.get(idx) {
            self.expert_view.selected_index = Some(idx);
            self.expert_view.expert_text = item.title.clone();
            self.expert_view.expert_longtext = item.description.clone();
        }
    }

    /// Toggles the "Modified only" filter on the expert table (`expertTableFilterModifiedToggled`).
    pub fn expert_table_filter_modified_toggled(&mut self, checked: bool) {
        self.expert_view.modified_only = checked;
    }

    /// Updates the search text filter on the expert table (`expertTableFilterChanged`).
    pub fn expert_table_filter_changed(&mut self, text: &str) {
        self.expert_view.filter_text = text.to_string();
    }

    /// Updates the search text filter on the advanced tree (`advancedTreeFilterChanged`).
    pub fn advanced_tree_filter_changed(&mut self, text: &str) {
        self.advanced_view.filter_text = text.to_string();
    }

    /// Toggles filtering the advanced tree to loaded modules only (`onlyLoadedToggled`).
    pub fn only_loaded_toggled(&mut self, checked: bool) {
        self.advanced_view.only_loaded = checked;
    }

    /// Returns indices of expert table items matching the current filter text and modified flag.
    pub fn filtered_expert_indices(&self) -> Vec<usize> {
        let needle = self.expert_view.filter_text.to_lowercase();
        self.expert_view
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                if self.expert_view.modified_only && !item.modified {
                    return false;
                }
                if needle.is_empty() {
                    return true;
                }
                item.name.to_lowercase().contains(&needle)
                    || item.title.to_lowercase().contains(&needle)
                    || item.description.to_lowercase().contains(&needle)
            })
            .map(|(idx, _)| idx)
            .collect()
    }

    /// Returns IDs of advanced tree nodes matching the current filter text and `only_loaded` toggle.
    pub fn filtered_advanced_node_ids(&self) -> Vec<usize> {
        let needle = self.advanced_view.filter_text.to_lowercase();
        self.advanced_view
            .nodes
            .iter()
            .filter(|node| {
                if self.advanced_view.only_loaded && !node.loaded {
                    return false;
                }
                if needle.is_empty() {
                    return true;
                }
                node.title.to_lowercase().contains(&needle)
                    || node.category.to_lowercase().contains(&needle)
            })
            .map(|node| node.id)
            .collect()
    }

    /// Applies the active view's preferences, saves the VLC configuration file,
    /// refreshes the main interface, accepts the dialog, and handles restart prompts (`save`).
    pub fn save<B: PrefsBackend>(&mut self, backend: &mut B) -> VlcResult<()> {
        if self.active_view == PrefsViewMode::Simple && self.simple_view.tree_visible {
            backend.msg_dbg("Saving the simple preferences");
            for category in SPrefsCategory::ALL {
                if self.simple_view.panels_created[category.as_index()] {
                    backend.apply_simple_panel(category)?;
                }
            }
        } else if self.active_view == PrefsViewMode::Advanced && self.advanced_view.tree_visible {
            backend.msg_dbg("Saving the advanced preferences");
            backend.apply_advanced_tree()?;
        } else if self.active_view == PrefsViewMode::Expert && self.expert_view.table_visible {
            backend.msg_dbg("Saving the expert preferences");
            backend.apply_expert_table()?;
        }

        if backend.save_config_file().is_err() {
            backend.push_save_error(
                "Cannot save Configuration",
                "Preferences file could not be saved",
            );
            if self.is_dialog_provider {
                backend.queue_messages_dialog(1);
            }
        }

        if self.has_main_interface {
            backend.reload_prefs();
        }
        self.dialog_result = DialogResult::Accepted;

        if !self.preferences_reset_pending {
            backend.save_widget_position(PREFS_WIDGET_KEY, self.widget_size);
        }

        if self.preferences_reset_pending {
            let restart = backend.ask_restart_required(
                "Restart Required",
                "VLC needs to be restarted for the reset to take full effect.\n\nRestart now?",
            );
            match restart {
                RestartPromptChoice::Yes => {
                    backend.ask_to_quit();
                }
                RestartPromptChoice::No => {
                    self.preferences_reset_pending = false;
                }
            }
        }

        Ok(())
    }

    /// Cancels the preferences dialog, clearing any pending reset flag (`cancel`).
    pub fn cancel<B: PrefsBackend>(&mut self, backend: &mut B) {
        let was_resetting = self.preferences_reset_pending;
        self.preferences_reset_pending = false;

        if !was_resetting {
            backend.save_widget_position(PREFS_WIDGET_KEY, self.widget_size);
        }
        self.dialog_result = DialogResult::Rejected;
    }

    /// Confirms and resets all VLC preferences and Qt settings (`reset`).
    pub fn reset<B: PrefsBackend>(&mut self, backend: &mut B) -> VlcResult<()> {
        let choice = backend.ask_reset_confirmation(
            "Reset Preferences",
            "Are you sure you want to reset your VLC media player preferences?",
        );

        if choice == ResetConfirmChoice::Ok {
            backend.reset_all_config()?;
            backend.save_config_file()?;
            backend.clear_qt_settings();
            self.preferences_reset_pending = true;
            if self.has_main_interface {
                backend.reload_prefs();
                backend.reload_from_settings();
            }
            if cfg!(target_os = "windows") && self.simple_view.panels_created[0] {
                backend.clean_win32_lang();
            }
        }

        Ok(())
    }

    /// Handles window close by delegating to `save()` (`void close() { save(); }`).
    pub fn close<B: PrefsBackend>(&mut self, backend: &mut B) -> VlcResult<()> {
        self.save(backend)
    }

    fn ensure_module_list<B: PrefsBackend>(&mut self, backend: &mut B) -> &[PrefsModuleDescriptor] {
        if self.module_list.is_none() {
            self.module_list = Some(backend.load_module_list());
        }
        self.module_list.as_deref().unwrap_or(&[])
    }

    fn set_visible_view(&mut self, view: PrefsViewMode) {
        self.active_view = view;
        self.simple_view.tree_visible = view == PrefsViewMode::Simple;
        self.advanced_view.tree_visible = view == PrefsViewMode::Advanced;
        self.expert_view.table_visible = view == PrefsViewMode::Expert;
    }
}

impl fmt::Display for PrefsViewMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.window_title())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockPrefsBackend {
        initial_view: i64,
        fail_save_config: bool,
        restart_choice: Option<RestartPromptChoice>,
        reset_choice: Option<ResetConfirmChoice>,
        applied_simple: Vec<SPrefsCategory>,
        applied_advanced_count: usize,
        applied_expert_count: usize,
        save_config_calls: usize,
        reset_config_calls: usize,
        qt_settings_cleared: bool,
        reload_prefs_calls: usize,
        reload_from_settings_calls: usize,
        saved_positions: Vec<(String, (i32, i32))>,
        errors: Vec<(String, String)>,
        queued_messages_verbosity: Vec<i32>,
        quit_requested: bool,
        cleaned_win32_lang: bool,
    }

    impl PrefsBackend for MockPrefsBackend {
        fn inherit_initial_prefs_view(&self) -> i64 {
            self.initial_view
        }

        fn load_module_list(&mut self) -> Vec<PrefsModuleDescriptor> {
            vec![
                PrefsModuleDescriptor {
                    name: "core".to_string(),
                    object_name: "Core".to_string(),
                    loaded: true,
                },
                PrefsModuleDescriptor {
                    name: "avcodec".to_string(),
                    object_name: "FFmpeg".to_string(),
                    loaded: false,
                },
            ]
        }

        fn build_advanced_nodes(&self, modules: &[PrefsModuleDescriptor]) -> Vec<AdvPrefsNode> {
            modules
                .iter()
                .enumerate()
                .map(|(idx, m)| AdvPrefsNode {
                    id: idx + 1,
                    title: m.object_name.clone(),
                    category: m.name.clone(),
                    loaded: m.loaded,
                    panel_created: false,
                })
                .collect()
        }

        fn build_expert_items(&self, modules: &[PrefsModuleDescriptor]) -> Vec<ExpertPrefsItem> {
            modules
                .iter()
                .map(|m| ExpertPrefsItem {
                    name: format!("{}-opt", m.name),
                    title: format!("{} Title", m.object_name),
                    description: format!("Description for {}", m.name),
                    modified: m.loaded,
                })
                .collect()
        }

        fn apply_simple_panel(&mut self, category: SPrefsCategory) -> VlcResult<()> {
            self.applied_simple.push(category);
            Ok(())
        }

        fn apply_advanced_tree(&mut self) -> VlcResult<()> {
            self.applied_advanced_count += 1;
            Ok(())
        }

        fn apply_expert_table(&mut self) -> VlcResult<()> {
            self.applied_expert_count += 1;
            Ok(())
        }

        fn save_config_file(&mut self) -> VlcResult<()> {
            self.save_config_calls += 1;
            if self.fail_save_config {
                Err(VlcError::Io("disk full".to_string()))
            } else {
                Ok(())
            }
        }

        fn reset_all_config(&mut self) -> VlcResult<()> {
            self.reset_config_calls += 1;
            Ok(())
        }

        fn clear_qt_settings(&mut self) {
            self.qt_settings_cleared = true;
        }

        fn reload_prefs(&mut self) {
            self.reload_prefs_calls += 1;
        }

        fn reload_from_settings(&mut self) {
            self.reload_from_settings_calls += 1;
        }

        fn clean_win32_lang(&mut self) {
            self.cleaned_win32_lang = true;
        }

        fn restore_widget_position(&self, _key: &str, default_size: (i32, i32)) -> (i32, i32) {
            default_size
        }

        fn save_widget_position(&mut self, key: &str, size: (i32, i32)) {
            self.saved_positions.push((key.to_string(), size));
        }

        fn push_save_error(&mut self, title: &str, message: &str) {
            self.errors.push((title.to_string(), message.to_string()));
        }

        fn queue_messages_dialog(&mut self, verbosity: i32) {
            self.queued_messages_verbosity.push(verbosity);
        }

        fn ask_restart_required(&mut self, _title: &str, _message: &str) -> RestartPromptChoice {
            self.restart_choice.unwrap_or(RestartPromptChoice::No)
        }

        fn ask_reset_confirmation(&mut self, _title: &str, _message: &str) -> ResetConfirmChoice {
            self.reset_choice.unwrap_or(ResetConfirmChoice::Cancel)
        }

        fn ask_to_quit(&mut self) {
            self.quit_requested = true;
        }

        fn msg_dbg(&mut self, _message: &str) {}
    }

    #[test]
    fn initial_view_and_lazy_switching() {
        let mut backend = MockPrefsBackend {
            initial_view: 0,
            ..Default::default()
        };
        let mut dlg = PrefsDialog::new(&mut backend, false, true);

        assert_eq!(dlg.active_view, PrefsViewMode::Simple);
        assert_eq!(dlg.window_title, "Simple Preferences");
        assert!(dlg.simple_view.panels_created[SPrefsCategory::Interface.as_index()]);
        assert!(dlg.module_list.is_none());

        dlg.change_simple_panel(SPrefsCategory::Audio);
        assert!(dlg.simple_view.panels_created[SPrefsCategory::Audio.as_index()]);

        dlg.set_advanced(&mut backend);
        assert_eq!(dlg.active_view, PrefsViewMode::Advanced);
        assert_eq!(dlg.window_title, "Advanced Preferences");
        assert!(dlg.advanced_view.tree_created);
        assert_eq!(dlg.advanced_view.active_node_id, Some(1));
        assert!(dlg.advanced_view.nodes[0].panel_created);

        dlg.set_expert(&mut backend);
        assert_eq!(dlg.active_view, PrefsViewMode::Expert);
        assert_eq!(dlg.window_title, "Expert Preferences");
        assert_eq!(dlg.expert_view.expert_text, "Core Title");
        assert_eq!(dlg.expert_view.expert_longtext, "Description for core");
    }

    #[test]
    fn save_error_and_filtering() {
        let mut backend = MockPrefsBackend {
            initial_view: 2,
            fail_save_config: true,
            ..Default::default()
        };
        let mut dlg = PrefsDialog::new(&mut backend, true, true);

        dlg.expert_table_filter_changed("ffmpeg");
        assert_eq!(dlg.filtered_expert_indices(), vec![1]);
        dlg.expert_table_filter_modified_toggled(true);
        assert!(dlg.filtered_expert_indices().is_empty());

        dlg.save(&mut backend).unwrap();
        assert_eq!(backend.applied_expert_count, 1);
        assert_eq!(backend.errors.len(), 1);
        assert_eq!(backend.queued_messages_verbosity, vec![1]);
        assert_eq!(dlg.dialog_result, DialogResult::Accepted);
        assert_eq!(backend.saved_positions.len(), 1);
    }

    #[test]
    fn reset_and_restart_or_cancel_behavior() {
        let mut backend = MockPrefsBackend {
            initial_view: 0,
            reset_choice: Some(ResetConfirmChoice::Ok),
            restart_choice: Some(RestartPromptChoice::Yes),
            ..Default::default()
        };
        let mut dlg = PrefsDialog::new(&mut backend, false, true);

        dlg.reset(&mut backend).unwrap();
        assert_eq!(backend.reset_config_calls, 1);
        assert!(backend.qt_settings_cleared);
        assert!(dlg.preferences_reset_pending);
        assert_eq!(backend.reload_from_settings_calls, 1);

        // Cancel clears pending reset flag and does not save widget position when resetting.
        dlg.cancel(&mut backend);
        assert!(!dlg.preferences_reset_pending);
        assert_eq!(dlg.dialog_result, DialogResult::Rejected);
        assert!(backend.saved_positions.is_empty());

        // Reset again then save: triggers restart prompt and skips saving widget position.
        dlg.reset(&mut backend).unwrap();
        dlg.save(&mut backend).unwrap();
        assert!(backend.quit_requested);
        assert!(backend.saved_positions.is_empty());
    }
}
