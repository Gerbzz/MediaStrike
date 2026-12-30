//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/qt/dialogs/preferences/preferences.hpp`
//!
//! Copyright (C) 2006-2007 the VideoLAN team
//! Authors: Clément Stenac <zorglub@videolan.org>
//!
//! Provenance: Upstream `videolan/vlc` (`modules/gui/qt/dialogs/preferences/preferences.hpp`),
//! licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//! compatible with LGPL-2.1-or-later provenance requirements for MediaStrike.

use crate::prelude::*;

/// Upstream header guard constant `QVLC_PREFS_DIALOG_H_`.
pub const QVLC_PREFS_DIALOG_H_: bool = true;

/// Number of simple-preferences categories (`SPrefsMax` from `simple_preferences.hpp`).
pub const SPREFS_MAX: usize = 7;

/// Simple-preferences category indices (`SPrefsInterface` .. `SPrefsMediaLibrary`).
#[repr(usize)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SimplePrefsCategory {
    #[default]
    Interface = 0,
    Audio = 1,
    Video = 2,
    Subtitles = 3,
    InputAndCodecs = 4,
    Hotkeys = 5,
    MediaLibrary = 6,
}

impl SimplePrefsCategory {
    /// Converts a zero-based stack index into a [`SimplePrefsCategory`].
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

    /// Returns the zero-based panel index.
    pub const fn as_index(self) -> usize {
        self as usize
    }
}

/// Active preferences dialog view mode (`enum { SIMPLE, ADVANCED, EXPERT }`).
#[repr(usize)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PrefsViewMode {
    #[default]
    Simple = 0,
    Advanced = 1,
    Expert = 2,
}

impl PrefsViewMode {
    /// Converts a stack index into a [`PrefsViewMode`].
    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::Simple),
            1 => Some(Self::Advanced),
            2 => Some(Self::Expert),
            _ => None,
        }
    }

    /// Returns the zero-based view stack index.
    pub const fn as_index(self) -> usize {
        self as usize
    }
}

/// Opaque window handle corresponding to `QWindow *`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct WindowHandle(pub u64);

/// Minimal interface context corresponding to `qt_intf_t *`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QtIntfContext {
    pub object_name: String,
    pub loaded_modules: Vec<String>,
}

impl QtIntfContext {
    /// Creates a new Qt interface context.
    pub fn new(object_name: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
            loaded_modules: Vec::new(),
        }
    }
}

/// Module entry corresponding to an item in `module_t **p_list`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleDescriptor {
    pub name: String,
    pub longname: String,
    pub loaded: bool,
}

impl ModuleDescriptor {
    /// Creates a new module descriptor.
    pub fn new(
        name: impl Into<String>,
        longname: impl Into<String>,
        loaded: bool,
    ) -> Self {
        Self {
            name: name.into(),
            longname: longname.into(),
            loaded,
        }
    }
}

/// Model index descriptor corresponding to `const QModelIndex &`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ModelIndex {
    pub row: isize,
    pub column: isize,
    pub valid: bool,
}

impl ModelIndex {
    /// Creates a valid model index at `(row, column)`.
    pub const fn new(row: usize, column: usize) -> Self {
        Self {
            row: row as isize,
            column: column as isize,
            valid: true,
        }
    }

    /// Creates an invalid model index (`QModelIndex()`).
    pub const fn invalid() -> Self {
        Self {
            row: -1,
            column: -1,
            valid: false,
        }
    }
}

/// Tree item descriptor corresponding to `QTreeWidgetItem *`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeWidgetItem {
    pub id: usize,
    pub label: String,
    pub module_name: String,
    pub panel_index: usize,
    pub loaded: bool,
}

impl TreeWidgetItem {
    /// Creates a tree widget item for the advanced preferences tree.
    pub fn new(
        id: usize,
        label: impl Into<String>,
        module_name: impl Into<String>,
        panel_index: usize,
        loaded: bool,
    ) -> Self {
        Self {
            id,
            label: label.into(),
            module_name: module_name.into(),
            panel_index,
            loaded,
        }
    }
}

/// Per-category simple preferences panel state (`SPrefsPanel *simple_panels[SPrefsMax]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimplePanelState {
    pub category: SimplePrefsCategory,
    pub initialized: bool,
    pub dirty: bool,
}

impl SimplePanelState {
    /// Creates a panel state for a specific simple preferences category.
    pub const fn new(category: SimplePrefsCategory) -> Self {
        Self {
            category,
            initialized: true,
            dirty: false,
        }
    }
}

/// Simple preferences view state (`simple_split_widget`, `simple_tree`, `simple_panels_stack`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimpleViewState {
    pub split_visible: bool,
    pub tree_panel_visible: bool,
    pub current_category: SimplePrefsCategory,
    pub panels: [Option<SimplePanelState>; SPREFS_MAX],
}

impl Default for SimpleViewState {
    fn default() -> Self {
        Self {
            split_visible: true,
            tree_panel_visible: true,
            current_category: SimplePrefsCategory::Interface,
            panels: [None, None, None, None, None, None, None],
        }
    }
}

/// Advanced preferences view state (`advanced_split_widget`, `tree_filter`, `current_filter`, `advanced_tree`, `advanced_panels_stack`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdvancedViewState {
    pub split_sizes: (u32, u32),
    pub tree_panel_visible: bool,
    pub tree_filter: String,
    pub current_filter: bool,
    pub selected_item_id: Option<usize>,
    pub current_panel_index: usize,
    pub tree_items: Vec<TreeWidgetItem>,
}

impl Default for AdvancedViewState {
    fn default() -> Self {
        Self {
            split_sizes: (240, 560),
            tree_panel_visible: true,
            tree_filter: String::new(),
            current_filter: false,
            selected_item_id: None,
            current_panel_index: 0,
            tree_items: Vec::new(),
        }
    }
}

/// Row model for `ExpertPrefsTable`.
#[derive(Debug, Clone, PartialEq)]
pub struct ExpertTableRow {
    pub option_name: String,
    pub short_text: String,
    pub long_text: String,
    pub value: VlcValue,
    pub default_value: VlcValue,
}

impl ExpertTableRow {
    /// Creates an expert preferences table entry.
    pub fn new(
        option_name: impl Into<String>,
        short_text: impl Into<String>,
        long_text: impl Into<String>,
        value: VlcValue,
        default_value: VlcValue,
    ) -> Self {
        Self {
            option_name: option_name.into(),
            short_text: short_text.into(),
            long_text: long_text.into(),
            value,
            default_value,
        }
    }

    /// Returns `true` when the current value differs from the default value.
    pub fn is_modified(&self) -> bool {
        self.value != self.default_value
    }

    /// Restores the option value to its default value.
    pub fn reset_to_default(&mut self) {
        self.value = self.default_value.clone();
    }
}

/// Expert preferences view state (`expert_widget`, `expert_table_filter`, `expert_table_filter_modified`, `expert_table`, `expert_text`, `expert_longtext`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ExpertViewState {
    pub visible: bool,
    pub grid_columns: u16,
    pub table_filter: String,
    pub table_filter_modified: bool,
    pub selected_row: Option<usize>,
    pub expert_text: String,
    pub expert_longtext: String,
    pub rows: Vec<ExpertTableRow>,
}

/// Dialog lifecycle outcome matching `save()`, `cancel()`, `reset()`, and `close()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PrefsDialogStatus {
    #[default]
    Open,
    SavedAndClosed,
    CancelledAndClosed,
}

/// Pure-Rust representation of `class PrefsDialog : public QVLCDialog`.
#[derive(Debug, Clone, PartialEq)]
pub struct PrefsDialog {
    pub parent_window: Option<WindowHandle>,
    pub intf: QtIntfContext,
    count: usize,
    p_list: Vec<ModuleDescriptor>,

    /* View stack & view selection (`stack`, `types`, `simple`, `all`, `expert`) */
    view_mode: PrefsViewMode,
    types_group_visible: bool,

    /* Simple view components */
    pub simple_view: SimpleViewState,

    /* Advanced view components */
    pub advanced_view: AdvancedViewState,

    /* Expert view components */
    pub expert_view: ExpertViewState,

    /* Dialog lifecycle state */
    status: PrefsDialogStatus,
    save_count: u64,
    cancel_count: u64,
    reset_count: u64,
}

impl PrefsDialog {
    /// Constructs a new `PrefsDialog( QWindow *, qt_intf_t * )`.
    pub fn new(parent_window: Option<WindowHandle>, intf: QtIntfContext) -> Self {
        Self::with_modules(parent_window, intf, Vec::new())
    }

    /// Constructs a `PrefsDialog` pre-populated with discovered VLC modules (`p_list`, `count`).
    pub fn with_modules(
        parent_window: Option<WindowHandle>,
        intf: QtIntfContext,
        modules: Vec<ModuleDescriptor>,
    ) -> Self {
        let count = modules.len();
        let mut simple_view = SimpleViewState::default();
        simple_view.panels[SimplePrefsCategory::Interface.as_index()] =
            Some(SimplePanelState::new(SimplePrefsCategory::Interface));

        Self {
            parent_window,
            intf,
            count,
            p_list: modules,
            view_mode: PrefsViewMode::Simple,
            types_group_visible: true,
            simple_view,
            advanced_view: AdvancedViewState::default(),
            expert_view: ExpertViewState {
                visible: false,
                grid_columns: 2,
                ..ExpertViewState::default()
            },
            status: PrefsDialogStatus::Open,
            save_count: 0,
            cancel_count: 0,
            reset_count: 0,
        }
    }

    /// Returns `count`, the number of modules in `p_list`.
    pub const fn module_count(&self) -> usize {
        self.count
    }

    /// Returns the slice corresponding to `p_list`.
    pub fn modules(&self) -> &[ModuleDescriptor] {
        &self.p_list
    }

    /// Replaces the module list (`p_list` and `count`).
    pub fn set_modules(&mut self, modules: Vec<ModuleDescriptor>) {
        self.count = modules.len();
        self.p_list = modules;
    }

    /// Returns the active stack view mode (`SIMPLE`, `ADVANCED`, or `EXPERT`).
    pub const fn view_mode(&self) -> PrefsViewMode {
        self.view_mode
    }

    /// Returns whether the `simple` radio button is selected.
    pub const fn is_simple_selected(&self) -> bool {
        matches!(self.view_mode, PrefsViewMode::Simple)
    }

    /// Returns whether the `all` (advanced) radio button is selected.
    pub const fn is_advanced_selected(&self) -> bool {
        matches!(self.view_mode, PrefsViewMode::Advanced)
    }

    /// Returns whether the `expert` radio button is selected.
    pub const fn is_expert_selected(&self) -> bool {
        matches!(self.view_mode, PrefsViewMode::Expert)
    }

    /// Returns whether the view-selection group box (`types`) is visible.
    pub const fn is_types_group_visible(&self) -> bool {
        self.types_group_visible
    }

    /// Sets visibility of the view-selection group box (`types`).
    pub fn set_types_group_visible(&mut self, visible: bool) {
        self.types_group_visible = visible;
    }

    /// Returns the current dialog lifecycle status.
    pub const fn status(&self) -> PrefsDialogStatus {
        self.status
    }

    /// Returns how many times `save()` has been invoked.
    pub const fn save_count(&self) -> u64 {
        self.save_count
    }

    /// Returns how many times `cancel()` has been invoked.
    pub const fn cancel_count(&self) -> u64 {
        self.cancel_count
    }

    /// Returns how many times `reset()` has been invoked.
    pub const fn reset_count(&self) -> u64 {
        self.reset_count
    }

    /// Slot `void setExpert()`.
    pub fn set_expert(&mut self) {
        self.view_mode = PrefsViewMode::Expert;
        self.expert_view.visible = true;
    }

    /// Slot `void setAdvanced()`.
    pub fn set_advanced(&mut self) {
        self.view_mode = PrefsViewMode::Advanced;
        self.expert_view.visible = false;
    }

    /// Slot `void setSimple()`.
    pub fn set_simple(&mut self) {
        self.view_mode = PrefsViewMode::Simple;
        self.expert_view.visible = false;
    }

    /// Slot `void changeExpertDesc( const QModelIndex &, const QModelIndex & )`.
    pub fn change_expert_desc(&mut self, current: &ModelIndex, _previous: &ModelIndex) {
        if !current.valid || current.row < 0 {
            self.expert_view.selected_row = None;
            self.expert_view.expert_text.clear();
            self.expert_view.expert_longtext.clear();
            return;
        }

        let row_idx = current.row as usize;
        if let Some(row) = self.expert_view.rows.get(row_idx) {
            self.expert_view.selected_row = Some(row_idx);
            self.expert_view.expert_text = row.short_text.clone();
            self.expert_view.expert_longtext = row.long_text.clone();
        } else {
            self.expert_view.selected_row = None;
            self.expert_view.expert_text.clear();
            self.expert_view.expert_longtext.clear();
        }
    }

    /// Slot `void changeAdvPanel( QTreeWidgetItem * )`.
    pub fn change_adv_panel(&mut self, item: Option<&TreeWidgetItem>) {
        match item {
            Some(tree_item) => {
                self.advanced_view.selected_item_id = Some(tree_item.id);
                self.advanced_view.current_panel_index = tree_item.panel_index;
            }
            None => {
                self.advanced_view.selected_item_id = None;
            }
        }
    }

    /// Slot `void changeSimplePanel( int )`.
    pub fn change_simple_panel(&mut self, panel: usize) -> VlcResult<()> {
        let category = SimplePrefsCategory::from_index(panel).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "simple preferences panel index {panel} out of range (max {})",
                SPREFS_MAX - 1
            ))
        })?;

        self.simple_view.current_category = category;
        if self.simple_view.panels[panel].is_none() {
            self.simple_view.panels[panel] = Some(SimplePanelState::new(category));
        }
        Ok(())
    }

    /// Slot `void advancedTreeFilterChanged( const QString & )`.
    pub fn advanced_tree_filter_changed(&mut self, filter: &str) {
        self.advanced_view.tree_filter = filter.to_owned();
    }

    /// Slot `void expertTableFilterChanged( const QString & )`.
    pub fn expert_table_filter_changed(&mut self, filter: &str) {
        self.expert_view.table_filter = filter.to_owned();
    }

    /// Slot `void expertTableFilterModifiedToggled( bool )`.
    pub fn expert_table_filter_modified_toggled(&mut self, only_modified: bool) {
        self.expert_view.table_filter_modified = only_modified;
    }

    /// Slot `void onlyLoadedToggled()`.
    pub fn only_loaded_toggled(&mut self) {
        self.advanced_view.current_filter = !self.advanced_view.current_filter;
    }

    /// Returns advanced tree items matching `tree_filter` and `current_filter` (only-loaded).
    pub fn filtered_advanced_items(&self) -> Vec<&TreeWidgetItem> {
        let needle = self.advanced_view.tree_filter.to_ascii_lowercase();
        let only_loaded = self.advanced_view.current_filter;

        self.advanced_view
            .tree_items
            .iter()
            .filter(|item| {
                let loaded_ok = !only_loaded
                    || item.loaded
                    || self.intf.loaded_modules.iter().any(|m| m == &item.module_name);
                let text_ok = needle.is_empty()
                    || item.label.to_ascii_lowercase().contains(&needle)
                    || item.module_name.to_ascii_lowercase().contains(&needle);
                loaded_ok && text_ok
            })
            .collect()
    }

    /// Returns expert table rows matching `expert_table_filter` and `expert_table_filter_modified`.
    pub fn filtered_expert_rows(&self) -> Vec<&ExpertTableRow> {
        let needle = self.expert_view.table_filter.to_ascii_lowercase();
        let only_modified = self.expert_view.table_filter_modified;

        self.expert_view
            .rows
            .iter()
            .filter(|row| {
                let mod_ok = !only_modified || row.is_modified();
                let text_ok = needle.is_empty()
                    || row.option_name.to_ascii_lowercase().contains(&needle)
                    || row.short_text.to_ascii_lowercase().contains(&needle)
                    || row.long_text.to_ascii_lowercase().contains(&needle);
                mod_ok && text_ok
            })
            .collect()
    }

    /// Slot `void save()`.
    pub fn save(&mut self) {
        for panel in self.simple_view.panels.iter_mut().flatten() {
            panel.dirty = false;
        }
        self.save_count += 1;
        self.status = PrefsDialogStatus::SavedAndClosed;
    }

    /// Slot `void cancel()`.
    pub fn cancel(&mut self) {
        self.cancel_count += 1;
        self.status = PrefsDialogStatus::CancelledAndClosed;
    }

    /// Slot `void reset()`.
    pub fn reset(&mut self) {
        for panel in self.simple_view.panels.iter_mut().flatten() {
            panel.dirty = false;
        }
        for row in &mut self.expert_view.rows {
            row.reset_to_default();
        }
        if let Some(row_idx) = self.expert_view.selected_row {
            let current = ModelIndex::new(row_idx, 0);
            let prev = ModelIndex::invalid();
            self.change_expert_desc(&current, &prev);
        }
        self.reset_count += 1;
    }

    /// Slot `void close() { save(); }`.
    pub fn close(&mut self) {
        self.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_mode_and_simple_panel_transitions() {
        let mut dlg = PrefsDialog::new(Some(WindowHandle(42)), QtIntfContext::new("qt"));
        assert!(QVLC_PREFS_DIALOG_H_);
        assert_eq!(SPREFS_MAX, 7);
        assert_eq!(dlg.view_mode(), PrefsViewMode::Simple);
        assert!(dlg.is_simple_selected());

        dlg.set_advanced();
        assert_eq!(dlg.view_mode(), PrefsViewMode::Advanced);
        assert!(dlg.is_advanced_selected());

        dlg.set_expert();
        assert_eq!(dlg.view_mode(), PrefsViewMode::Expert);
        assert!(dlg.is_expert_selected());
        assert!(dlg.expert_view.visible);

        dlg.set_simple();
        assert_eq!(dlg.view_mode(), PrefsViewMode::Simple);
        assert!(!dlg.expert_view.visible);

        assert!(dlg.change_simple_panel(SimplePrefsCategory::Hotkeys.as_index()).is_ok());
        assert_eq!(dlg.simple_view.current_category, SimplePrefsCategory::Hotkeys);
        assert!(dlg.simple_view.panels[5].is_some());
        assert!(dlg.change_simple_panel(SPREFS_MAX).is_err());
    }

    #[test]
    fn advanced_and_expert_filtering_and_selection() {
        let mut intf = QtIntfContext::new("qt");
        intf.loaded_modules.push("alsa".to_owned());

        let mut dlg = PrefsDialog::with_modules(
            None,
            intf,
            vec![
                ModuleDescriptor::new("alsa", "ALSA audio output", true),
                ModuleDescriptor::new("jack", "JACK audio output", false),
            ],
        );
        assert_eq!(dlg.module_count(), 2);

        let item_alsa = TreeWidgetItem::new(1, "ALSA", "alsa", 10, false);
        let item_jack = TreeWidgetItem::new(2, "JACK", "jack", 11, false);
        dlg.advanced_view.tree_items = vec![item_alsa.clone(), item_jack];

        dlg.only_loaded_toggled();
        assert!(dlg.advanced_view.current_filter);
        assert_eq!(dlg.filtered_advanced_items().len(), 1);
        assert_eq!(dlg.filtered_advanced_items()[0].id, 1);

        dlg.advanced_tree_filter_changed("jack");
        assert!(dlg.filtered_advanced_items().is_empty());

        dlg.only_loaded_toggled();
        assert_eq!(dlg.filtered_advanced_items().len(), 1);
        dlg.change_adv_panel(Some(&item_alsa));
        assert_eq!(dlg.advanced_view.selected_item_id, Some(1));
        assert_eq!(dlg.advanced_view.current_panel_index, 10);
    }

    #[test]
    fn expert_description_reset_save_cancel_and_close() {
        let mut dlg = PrefsDialog::new(None, QtIntfContext::new("qt"));
        dlg.expert_view.rows = vec![
            ExpertTableRow::new(
                "audio-gain",
                "Audio gain",
                "Software audio gain multiplier",
                VlcValue::Float(1.5),
                VlcValue::Float(1.0),
            ),
            ExpertTableRow::new(
                "fullscreen",
                "Fullscreen",
                "Start video in fullscreen mode",
                VlcValue::Bool(false),
                VlcValue::Bool(false),
            ),
        ];

        dlg.expert_table_filter_modified_toggled(true);
        assert_eq!(dlg.filtered_expert_rows().len(), 1);
        assert_eq!(dlg.filtered_expert_rows()[0].option_name, "audio-gain");

        dlg.change_expert_desc(&ModelIndex::new(0, 0), &ModelIndex::invalid());
        assert_eq!(dlg.expert_view.expert_text, "Audio gain");
        assert_eq!(dlg.expert_view.expert_longtext, "Software audio gain multiplier");

        dlg.reset();
        assert_eq!(dlg.reset_count(), 1);
        assert!(!dlg.expert_view.rows[0].is_modified());
        assert!(dlg.filtered_expert_rows().is_empty());

        dlg.cancel();
        assert_eq!(dlg.cancel_count(), 1);
        assert_eq!(dlg.status(), PrefsDialogStatus::CancelledAndClosed);

        dlg.close();
        assert_eq!(dlg.save_count(), 1);
        assert_eq!(dlg.status(), PrefsDialogStatus::SavedAndClosed);
    }
}
