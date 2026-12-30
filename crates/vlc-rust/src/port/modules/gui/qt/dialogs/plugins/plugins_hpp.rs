//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/plugins/plugins.hpp`.
//!
//! Plug-ins, extensions, and add-ons dialog declarations, item models,
//! view delegates, and info-dialog state types.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/qt/dialogs/plugins/plugins.hpp`
//! - Copyright (C) 2008 the VideoLAN team
//! - Author: Jean-Baptiste Kempf <jb (at) videolan.org>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per VLC dual/module licensing)

use std::cmp::Ordering;
use crate::prelude::*;

/// Base integer value matching `Qt::UserRole` (`0x0100 = 256`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Default `QTreeWidgetItem::Type` constant (`0`).
pub const TREE_WIDGET_ITEM_TYPE_DEFAULT: i32 = 0;

/// Pixel margins mirroring `QMargins`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Margins {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Margins {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self { left, top, right, bottom }
    }

    pub const fn horizontal(self) -> i32 {
        self.left.saturating_add(self.right)
    }

    pub const fn vertical(self) -> i32 {
        self.top.saturating_add(self.bottom)
    }
}

/// 2D size hint mirroring `QSize`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ViewSize {
    pub width: i32,
    pub height: i32,
}

impl ViewSize {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

/// 2D rectangle mirroring `QRect`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ViewRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl ViewRect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self { x, y, width, height }
    }

    pub const fn adjusted(self, dx1: i32, dy1: i32, dx2: i32, dy2: i32) -> Self {
        Self {
            x: self.x.saturating_add(dx1),
            y: self.y.saturating_add(dy1),
            width: self.width.saturating_sub(dx1).saturating_add(dx2),
            height: self.height.saturating_sub(dy1).saturating_add(dy2),
        }
    }
}

/// Key press events handled by `PluginTab`, `ExtensionTab`, and `AddonsTab`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogKey {
    Escape,
    Return,
    Enter,
    Slash,
    Other(u32),
}

/// Model index mirroring `QModelIndex`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ModelIndex {
    pub row: usize,
    pub column: usize,
    pub valid: bool,
}

impl ModelIndex {
    pub const fn new(row: usize, column: usize) -> Self {
        Self { row, column, valid: true }
    }

    pub const fn invalid() -> Self {
        Self { row: 0, column: 0, valid: false }
    }
}

/// Icon payload mirroring `QPixmap` for an extension or add-on entry.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ExtensionPixmap {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Pure-Rust representation of VLC's C `extension_t` struct.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ExtensionDescriptor {
    pub name: String,
    pub title: String,
    pub description: String,
    pub shortdesc: String,
    pub author: String,
    pub version: String,
    pub url: String,
    pub filename: String,
    pub icon: Option<ExtensionPixmap>,
}

/// Column indices for `PluginTab` (mirrors anonymous enum `{ NAME = 0, CAPABILITY, SCORE }`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(usize)]
pub enum PluginColumn {
    #[default]
    Name = 0,
    Capability = 1,
    Score = 2,
}

impl PluginColumn {
    pub const NAME: usize = Self::Name as usize;
    pub const CAPABILITY: usize = Self::Capability as usize;
    pub const SCORE: usize = Self::Score as usize;

    pub const fn from_index(idx: usize) -> Option<Self> {
        match idx {
            0 => Some(Self::Name),
            1 => Some(Self::Capability),
            2 => Some(Self::Score),
            _ => None,
        }
    }
}

/// Tree item for the plugins list (mirrors `PluginTreeItem : public QTreeWidgetItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginTreeItem {
    pub columns: [String; 3],
    pub item_type: i32,
}

impl PluginTreeItem {
    /// Creates a new `PluginTreeItem` from 3 column strings (`name`, `capability`, `score`)
    /// and an optional item type (`TREE_WIDGET_ITEM_TYPE_DEFAULT`).
    pub fn new(columns: [String; 3], item_type: i32) -> Self {
        Self { columns, item_type }
    }

    /// Creates a `PluginTreeItem` from a slice of strings (mirroring `QStringList`),
    /// filling missing columns with empty strings.
    pub fn from_string_list(items: &[String], item_type: i32) -> Self {
        let name = items.first().cloned().unwrap_or_default();
        let capability = items.get(1).cloned().unwrap_or_default();
        let score = items.get(2).cloned().unwrap_or_default();
        Self {
            columns: [name, capability, score],
            item_type,
        }
    }

    pub fn name(&self) -> &str {
        &self.columns[PluginColumn::NAME]
    }

    pub fn capability(&self) -> &str {
        &self.columns[PluginColumn::CAPABILITY]
    }

    pub fn score_str(&self) -> &str {
        &self.columns[PluginColumn::SCORE]
    }

    pub fn score(&self) -> i64 {
        self.columns[PluginColumn::SCORE].trim().parse::<i64>().unwrap_or(0)
    }

    /// Column-aware ordering matching `PluginTreeItem::operator<`.
    /// When comparing the `Score` column, numeric score comparison is used;
    /// otherwise case-insensitive lexicographical comparison is performed.
    pub fn cmp_by_column(&self, other: &Self, column: PluginColumn) -> Ordering {
        match column {
            PluginColumn::Score => self
                .score()
                .cmp(&other.score())
                .then_with(|| self.name().to_lowercase().cmp(&other.name().to_lowercase())),
            PluginColumn::Name | PluginColumn::Capability => {
                let idx = column as usize;
                self.columns[idx]
                    .to_lowercase()
                    .cmp(&other.columns[idx].to_lowercase())
            }
        }
    }
}

impl Ord for PluginTreeItem {
    fn cmp(&self, other: &Self) -> Ordering {
        self.cmp_by_column(other, PluginColumn::Name)
    }
}

impl PartialOrd for PluginTreeItem {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Plugins tab state (mirrors `PluginTab`).
#[derive(Debug, Clone, Default)]
pub struct PluginTab {
    tree_plugins: Vec<PluginTreeItem>,
    search_query: String,
    sort_column: PluginColumn,
    sort_ascending: bool,
    search_focused: bool,
}

impl PluginTab {
    pub fn new() -> Self {
        Self {
            tree_plugins: Vec::new(),
            search_query: String::new(),
            sort_column: PluginColumn::Name,
            sort_ascending: true,
            search_focused: false,
        }
    }

    /// Populates the plugin tree items (mirrors `PluginTab::FillTree`) and applies sorting.
    pub fn fill_tree(&mut self, items: Vec<PluginTreeItem>) {
        self.tree_plugins = items;
        self.sort_tree();
    }

    /// Sets the active search query (mirrors `PluginTab::search(const QString&)`).
    pub fn search(&mut self, query: &str) {
        self.search_query = query.to_owned();
    }

    pub fn search_query(&self) -> &str {
        &self.search_query
    }

    pub fn set_sort(&mut self, column: PluginColumn, ascending: bool) {
        self.sort_column = column;
        self.sort_ascending = ascending;
        self.sort_tree();
    }

    fn sort_tree(&mut self) {
        let col = self.sort_column;
        let asc = self.sort_ascending;
        self.tree_plugins.sort_by(|a, b| {
            let ord = a.cmp_by_column(b, col);
            if asc { ord } else { ord.reverse() }
        });
    }

    /// Returns items matching the current `search_query` (case-insensitive substring match
    /// across name and capability).
    pub fn filtered_items(&self) -> Vec<&PluginTreeItem> {
        if self.search_query.is_empty() {
            return self.tree_plugins.iter().collect();
        }
        let needle = self.search_query.to_lowercase();
        self.tree_plugins
            .iter()
            .filter(|item| {
                item.name().to_lowercase().contains(&needle)
                    || item.capability().to_lowercase().contains(&needle)
            })
            .collect()
    }

    /// Handles keyboard shortcuts (mirrors `PluginTab::keyPressEvent`).
    pub fn handle_key_press(&mut self, key: DialogKey) -> bool {
        match key {
            DialogKey::Slash => {
                self.search_focused = true;
                true
            }
            DialogKey::Escape if !self.search_query.is_empty() => {
                self.search_query.clear();
                true
            }
            _ => false,
        }
    }

    pub fn is_search_focused(&self) -> bool {
        self.search_focused
    }
}

/// Safe copy of `extension_t` (mirrors `ExtensionListModel::ExtensionCopy`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ExtensionCopy {
    name: String,
    title: String,
    description: String,
    shortdesc: String,
    author: String,
    version: String,
    url: String,
    filename: String,
    icon: Option<ExtensionPixmap>,
}

/// Item roles exposed by `ExtensionListModel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum ExtensionItemRole {
    DisplayRole = 0,
    DecorationRole = 1,
    ToolTipRole = 3,
    SummaryRole = QT_USER_ROLE,
    VersionRole = QT_USER_ROLE + 1,
    AuthorRole = QT_USER_ROLE + 2,
    LinkRole = QT_USER_ROLE + 3,
    FilenameRole = QT_USER_ROLE + 4,
}

/// Typed role value returned by `ExtensionCopy::data` and `ExtensionListModel::data`
/// (mirrors `QVariant`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtensionVariant {
    Text(String),
    Pixmap(ExtensionPixmap),
}

impl ExtensionCopy {
    pub fn from_extension(ext: &ExtensionDescriptor) -> Self {
        Self {
            name: ext.name.clone(),
            title: ext.title.clone(),
            description: ext.description.clone(),
            shortdesc: ext.shortdesc.clone(),
            author: ext.author.clone(),
            version: ext.version.clone(),
            url: ext.url.clone(),
            filename: ext.filename.clone(),
            icon: ext.icon.clone(),
        }
    }

    /// Mirrors `ExtensionCopy::data(int role) const`.
    pub fn data(&self, role: ExtensionItemRole) -> Option<ExtensionVariant> {
        match role {
            ExtensionItemRole::DisplayRole => {
                let label = if self.title.is_empty() {
                    &self.name
                } else {
                    &self.title
                };
                Some(ExtensionVariant::Text(label.clone()))
            }
            ExtensionItemRole::DecorationRole => {
                self.icon.clone().map(ExtensionVariant::Pixmap)
            }
            ExtensionItemRole::ToolTipRole => Some(ExtensionVariant::Text(
                if self.description.is_empty() {
                    self.shortdesc.clone()
                } else {
                    self.description.clone()
                },
            )),
            ExtensionItemRole::SummaryRole => Some(ExtensionVariant::Text(self.shortdesc.clone())),
            ExtensionItemRole::VersionRole => Some(ExtensionVariant::Text(self.version.clone())),
            ExtensionItemRole::AuthorRole => Some(ExtensionVariant::Text(self.author.clone())),
            ExtensionItemRole::LinkRole => Some(ExtensionVariant::Text(self.url.clone())),
            ExtensionItemRole::FilenameRole => Some(ExtensionVariant::Text(self.filename.clone())),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn description(&self) -> &str {
        &self.description
    }
}

/// List model of installed VLC Lua extensions (mirrors `ExtensionListModel`).
#[derive(Debug, Clone, Default)]
pub struct ExtensionListModel {
    extensions: Vec<ExtensionCopy>,
}

impl ExtensionListModel {
    pub const SUMMARY_ROLE: i32 = QT_USER_ROLE;
    pub const VERSION_ROLE: i32 = QT_USER_ROLE + 1;
    pub const AUTHOR_ROLE: i32 = QT_USER_ROLE + 2;
    pub const LINK_ROLE: i32 = QT_USER_ROLE + 3;
    pub const FILENAME_ROLE: i32 = QT_USER_ROLE + 4;

    pub fn new() -> Self {
        Self { extensions: Vec::new() }
    }

    pub fn with_extensions(descriptors: &[ExtensionDescriptor]) -> Self {
        let extensions = descriptors
            .iter()
            .map(ExtensionCopy::from_extension)
            .collect();
        Self { extensions }
    }

    pub fn data(&self, index: &ModelIndex, role: ExtensionItemRole) -> Option<ExtensionVariant> {
        if !index.valid || index.column != 0 {
            return None;
        }
        self.extensions.get(index.row).and_then(|ext| ext.data(role))
    }

    pub fn index(&self, row: usize, column: usize) -> ModelIndex {
        if column == 0 && row < self.extensions.len() {
            ModelIndex::new(row, column)
        } else {
            ModelIndex::invalid()
        }
    }

    pub fn row_count(&self) -> usize {
        self.extensions.len()
    }

    /// Refreshes the extension list (mirrors `ExtensionListModel::updateList`).
    pub fn update_list(&mut self, descriptors: &[ExtensionDescriptor]) {
        self.extensions = descriptors
            .iter()
            .map(ExtensionCopy::from_extension)
            .collect();
    }

    pub fn get(&self, row: usize) -> Option<&ExtensionCopy> {
        self.extensions.get(row)
    }
}

/// View option passed to item delegates (mirrors `QStyleOptionViewItem`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StyleOptionViewItem {
    pub rect: ViewRect,
    pub selected: bool,
    pub hovered: bool,
    pub enabled: bool,
    pub text: String,
    pub has_decoration: bool,
}

/// Paint command recorded by delegates in headless / pure-Rust rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DelegatePaintOp {
    Background { rect: ViewRect, selected: bool },
    Icon { rect: ViewRect },
    TitleText { rect: ViewRect, text: String },
    SummaryText { rect: ViewRect, text: String },
    ProgressBar { rect: ViewRect, value: u8 },
}

/// Delegate for rendering extension rows (mirrors `ExtensionItemDelegate`).
#[derive(Debug, Clone, Default)]
pub struct ExtensionItemDelegate {
    margins: Margins,
}

impl ExtensionItemDelegate {
    pub const DEFAULT_ROW_HEIGHT: i32 = 52;
    pub const DEFAULT_ROW_WIDTH: i32 = 320;

    pub fn new(margins: Margins) -> Self {
        Self { margins }
    }

    pub fn margins(&self) -> Margins {
        self.margins
    }

    pub fn size_hint(&self, option: &StyleOptionViewItem, _index: &ModelIndex) -> ViewSize {
        let width = option
            .rect
            .width
            .max(Self::DEFAULT_ROW_WIDTH)
            .saturating_add(self.margins.horizontal());
        let height = Self::DEFAULT_ROW_HEIGHT.saturating_add(self.margins.vertical());
        ViewSize::new(width, height)
    }

    pub fn init_style_option(
        &self,
        option: &mut StyleOptionViewItem,
        model: &ExtensionListModel,
        index: &ModelIndex,
    ) {
        if let Some(ExtensionVariant::Text(title)) =
            model.data(index, ExtensionItemRole::DisplayRole)
        {
            option.text = title;
        }
        option.has_decoration = model
            .data(index, ExtensionItemRole::DecorationRole)
            .is_some();
    }

    pub fn paint(
        &self,
        option: &StyleOptionViewItem,
        model: &ExtensionListModel,
        index: &ModelIndex,
    ) -> Vec<DelegatePaintOp> {
        let mut ops = Vec::new();
        if !index.valid {
            return ops;
        }
        ops.push(DelegatePaintOp::Background {
            rect: option.rect,
            selected: option.selected,
        });
        let content = option.rect.adjusted(
            self.margins.left,
            self.margins.top,
            -self.margins.right,
            -self.margins.bottom,
        );
        if model
            .data(index, ExtensionItemRole::DecorationRole)
            .is_some()
        {
            ops.push(DelegatePaintOp::Icon {
                rect: ViewRect::new(content.x, content.y, 32, 32),
            });
        }
        if let Some(ExtensionVariant::Text(title)) =
            model.data(index, ExtensionItemRole::DisplayRole)
        {
            ops.push(DelegatePaintOp::TitleText {
                rect: content,
                text: title,
            });
        }
        if let Some(ExtensionVariant::Text(summary)) =
            model.data(index, ExtensionItemRole::SummaryRole)
        {
            ops.push(DelegatePaintOp::SummaryText {
                rect: content,
                text: summary,
            });
        }
        ops
    }
}

/// Extensions tab state (mirrors `ExtensionTab`).
#[derive(Debug, Clone, Default)]
pub struct ExtensionTab {
    model: ExtensionListModel,
    selected_row: Option<usize>,
    but_more_info_enabled: bool,
}

impl ExtensionTab {
    pub fn new(model: ExtensionListModel) -> Self {
        Self {
            model,
            selected_row: None,
            but_more_info_enabled: false,
        }
    }

    pub fn model(&self) -> &ExtensionListModel {
        &self.model
    }

    pub fn model_mut(&mut self) -> &mut ExtensionListModel {
        &mut self.model
    }

    pub fn select_row(&mut self, row: Option<usize>) {
        self.selected_row = row.filter(|&r| r < self.model.row_count());
        self.update_buttons();
    }

    /// Mirrors `ExtensionTab::updateButtons()`.
    pub fn update_buttons(&mut self) {
        self.but_more_info_enabled = self
            .selected_row
            .map(|r| r < self.model.row_count())
            .unwrap_or(false);
    }

    pub fn is_more_info_enabled(&self) -> bool {
        self.but_more_info_enabled
    }

    /// Mirrors `ExtensionTab::moreInformation()`.
    pub fn more_information(&self) -> Option<ExtensionInfoDialog> {
        let row = self.selected_row?;
        let index = self.model.index(row, 0);
        if !index.valid {
            return None;
        }
        ExtensionInfoDialog::from_model(&self.model, &index, "Extensions")
    }

    pub fn handle_key_press(&mut self, key: DialogKey) -> bool {
        match key {
            DialogKey::Return | DialogKey::Enter => self.more_information().is_some(),
            DialogKey::Escape => {
                self.select_row(None);
                true
            }
            _ => false,
        }
    }
}

/// Add-ons listing mode (mirrors `AddonsTab` anonymous enum `{ ONLYLOCALADDONS = 0, WITHONLINEADDONS }`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(usize)]
pub enum AddonsListScope {
    #[default]
    OnlyLocalAddons = 0,
    WithOnlineAddons = 1,
}

/// Status of an add-on in the `AddonsModel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AddonState {
    #[default]
    Available,
    Installing,
    Installed,
    Failed,
}

/// Minimal add-on entry backing `AddonsTab` and `AddonItemDelegate`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AddonEntry {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub description: String,
    pub author: String,
    pub version: String,
    pub url: String,
    pub downloads: u64,
    pub score: u8,
    pub state: AddonState,
    pub local_only: bool,
    pub progress_pct: u8,
}

/// Backing model for `AddonsTab` (mirrors `std::unique_ptr<AddonsModel>`).
#[derive(Debug, Clone, Default)]
pub struct AddonsModel {
    entries: Vec<AddonEntry>,
    scope: AddonsListScope,
}

impl AddonsModel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_entries(&mut self, entries: Vec<AddonEntry>) {
        self.entries = entries;
    }

    pub fn set_scope(&mut self, scope: AddonsListScope) {
        self.scope = scope;
    }

    pub fn scope(&self) -> AddonsListScope {
        self.scope
    }

    pub fn row_count(&self) -> usize {
        self.entries.len()
    }

    pub fn get(&self, row: usize) -> Option<&AddonEntry> {
        self.entries.get(row)
    }

    pub fn get_mut(&mut self, row: usize) -> Option<&mut AddonEntry> {
        self.entries.get_mut(row)
    }
}

/// Delegate for rendering and editing add-on items (mirrors `AddonItemDelegate`).
#[derive(Debug, Clone, Default)]
pub struct AddonItemDelegate {
    margins: Margins,
    animator_attached: bool,
    progressbar_visible: bool,
    progressbar_value: u8,
    show_info_emitted: u64,
}

impl AddonItemDelegate {
    pub const DEFAULT_ROW_HEIGHT: i32 = 64;
    pub const DEFAULT_ROW_WIDTH: i32 = 340;

    pub fn new(margins: Margins) -> Self {
        Self {
            margins,
            animator_attached: false,
            progressbar_visible: false,
            progressbar_value: 0,
            show_info_emitted: 0,
        }
    }

    pub fn size_hint(&self, option: &StyleOptionViewItem, _index: &ModelIndex) -> ViewSize {
        let width = option
            .rect
            .width
            .max(Self::DEFAULT_ROW_WIDTH)
            .saturating_add(self.margins.horizontal());
        let height = Self::DEFAULT_ROW_HEIGHT.saturating_add(self.margins.vertical());
        ViewSize::new(width, height)
    }

    pub fn init_style_option(
        &self,
        option: &mut StyleOptionViewItem,
        model: &AddonsModel,
        index: &ModelIndex,
    ) {
        if index.valid {
            if let Some(entry) = model.get(index.row) {
                option.text = entry.name.clone();
                option.enabled = entry.state != AddonState::Installing;
            }
        }
    }

    pub fn paint(
        &self,
        option: &StyleOptionViewItem,
        model: &AddonsModel,
        index: &ModelIndex,
    ) -> Vec<DelegatePaintOp> {
        let mut ops = Vec::new();
        if !index.valid {
            return ops;
        }
        let Some(entry) = model.get(index.row) else {
            return ops;
        };
        ops.push(DelegatePaintOp::Background {
            rect: option.rect,
            selected: option.selected,
        });
        let content = option.rect.adjusted(
            self.margins.left,
            self.margins.top,
            -self.margins.right,
            -self.margins.bottom,
        );
        ops.push(DelegatePaintOp::TitleText {
            rect: content,
            text: entry.name.clone(),
        });
        ops.push(DelegatePaintOp::SummaryText {
            rect: content,
            text: entry.summary.clone(),
        });
        if entry.state == AddonState::Installing || self.progressbar_visible {
            ops.push(DelegatePaintOp::ProgressBar {
                rect: content,
                value: entry.progress_pct.max(self.progressbar_value),
            });
        }
        ops
    }

    pub fn create_editor(&mut self, _option: &StyleOptionViewItem, index: &ModelIndex) -> bool {
        if !index.valid {
            return false;
        }
        self.progressbar_visible = true;
        true
    }

    pub fn update_editor_geometry(
        &self,
        option: &StyleOptionViewItem,
        _index: &ModelIndex,
    ) -> ViewRect {
        option.rect.adjusted(
            self.margins.left,
            self.margins.top,
            -self.margins.right,
            -self.margins.bottom,
        )
    }

    pub fn set_editor_data(&mut self, model: &AddonsModel, index: &ModelIndex) {
        if index.valid {
            if let Some(entry) = model.get(index.row) {
                self.progressbar_value = entry.progress_pct;
            }
        }
    }

    pub fn set_model_data(&self, model: &mut AddonsModel, index: &ModelIndex) {
        if index.valid {
            if let Some(entry) = model.get_mut(index.row) {
                entry.progress_pct = self.progressbar_value;
            }
        }
    }

    pub fn set_animator(&mut self, attached: bool) {
        self.animator_attached = attached;
    }

    pub fn is_animator_attached(&self) -> bool {
        self.animator_attached
    }

    /// Mirrors `AddonItemDelegate::editButtonClicked()` which emits `showInfo()`.
    pub fn edit_button_clicked(&mut self) {
        self.show_info_emitted = self.show_info_emitted.saturating_add(1);
    }

    pub fn show_info_count(&self) -> u64 {
        self.show_info_emitted
    }
}

/// Add-ons tab state (mirrors `AddonsTab`).
#[derive(Debug, Clone, Default)]
pub struct AddonsTab {
    model: AddonsModel,
    selected_row: Option<usize>,
    spinner_active: bool,
    b_localdone: bool,
    delegate: AddonItemDelegate,
}

impl AddonsTab {
    pub fn new() -> Self {
        Self {
            model: AddonsModel::new(),
            selected_row: None,
            spinner_active: false,
            b_localdone: false,
            delegate: AddonItemDelegate::default(),
        }
    }

    pub fn model(&self) -> &AddonsModel {
        &self.model
    }

    pub fn model_mut(&mut self) -> &mut AddonsModel {
        &mut self.model
    }

    pub fn delegate(&self) -> &AddonItemDelegate {
        &self.delegate
    }

    pub fn delegate_mut(&mut self) -> &mut AddonItemDelegate {
        &mut self.delegate
    }

    pub fn select_row(&mut self, row: Option<usize>) {
        self.selected_row = row.filter(|&r| r < self.model.row_count());
    }

    pub fn is_spinner_active(&self) -> bool {
        self.spinner_active
    }

    pub fn is_local_done(&self) -> bool {
        self.b_localdone
    }

    pub fn set_local_done(&mut self, done: bool) {
        self.b_localdone = done;
        if done {
            self.spinner_active = false;
        }
    }

    /// Mirrors `AddonsTab::installChecked(int)`.
    pub fn install_checked(&mut self, row: usize) -> VlcResult<AddonState> {
        let entry = self
            .model
            .get_mut(row)
            .ok_or_else(|| VlcError::NotFound(format!("addon row {row} out of range")))?;
        entry.state = match entry.state {
            AddonState::Installed => AddonState::Available,
            AddonState::Available | AddonState::Failed => AddonState::Installed,
            AddonState::Installing => AddonState::Installing,
        };
        Ok(entry.state)
    }

    /// Mirrors `AddonsTab::reposync()`.
    pub fn reposync(&mut self) {
        self.model.set_scope(AddonsListScope::WithOnlineAddons);
        self.spinner_active = true;
    }

    /// Mirrors `AddonsTab::moreInformation()`.
    pub fn more_information(&self) -> Option<AddonInfoDialog> {
        let row = self.selected_row?;
        let index = ModelIndex::new(row, 0);
        AddonInfoDialog::from_model(&self.model, &index, "Addons")
    }

    /// Mirrors `AddonsTab::eventFilter`.
    pub fn event_filter(&mut self, key: DialogKey) -> bool {
        self.handle_key_press(key)
    }

    pub fn handle_key_press(&mut self, key: DialogKey) -> bool {
        match key {
            DialogKey::Return | DialogKey::Enter => self.more_information().is_some(),
            DialogKey::Escape => {
                self.selected_row = None;
                true
            }
            _ => false,
        }
    }
}

/// Extension details dialog state (mirrors `ExtensionInfoDialog : public QVLCDialog`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionInfoDialog {
    pub parent_title: String,
    pub title: String,
    pub summary: String,
    pub description: String,
    pub author: String,
    pub version: String,
    pub link: String,
    pub filename: String,
}

impl ExtensionInfoDialog {
    pub fn from_model(
        model: &ExtensionListModel,
        index: &ModelIndex,
        parent_title: &str,
    ) -> Option<Self> {
        if !index.valid {
            return None;
        }
        let ext = model.get(index.row)?;
        let title = match model.data(index, ExtensionItemRole::DisplayRole) {
            Some(ExtensionVariant::Text(t)) => t,
            _ => String::new(),
        };
        let summary = match model.data(index, ExtensionItemRole::SummaryRole) {
            Some(ExtensionVariant::Text(s)) => s,
            _ => String::new(),
        };
        let author = match model.data(index, ExtensionItemRole::AuthorRole) {
            Some(ExtensionVariant::Text(a)) => a,
            _ => String::new(),
        };
        let version = match model.data(index, ExtensionItemRole::VersionRole) {
            Some(ExtensionVariant::Text(v)) => v,
            _ => String::new(),
        };
        let link = match model.data(index, ExtensionItemRole::LinkRole) {
            Some(ExtensionVariant::Text(l)) => l,
            _ => String::new(),
        };
        let filename = match model.data(index, ExtensionItemRole::FilenameRole) {
            Some(ExtensionVariant::Text(f)) => f,
            _ => String::new(),
        };
        Some(Self {
            parent_title: parent_title.to_owned(),
            title,
            summary,
            description: ext.description().to_owned(),
            author,
            version,
            link,
            filename,
        })
    }
}

/// Add-on details dialog state (mirrors `AddonInfoDialog : public QVLCDialog`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddonInfoDialog {
    pub parent_title: String,
    pub id: String,
    pub name: String,
    pub summary: String,
    pub description: String,
    pub author: String,
    pub version: String,
    pub url: String,
    pub downloads: u64,
    pub score: u8,
    pub state: AddonState,
}

impl AddonInfoDialog {
    pub fn from_model(
        model: &AddonsModel,
        index: &ModelIndex,
        parent_title: &str,
    ) -> Option<Self> {
        if !index.valid {
            return None;
        }
        let entry = model.get(index.row)?;
        Some(Self {
            parent_title: parent_title.to_owned(),
            id: entry.id.clone(),
            name: entry.name.clone(),
            summary: entry.summary.clone(),
            description: entry.description.clone(),
            author: entry.author.clone(),
            version: entry.version.clone(),
            url: entry.url.clone(),
            downloads: entry.downloads,
            score: entry.score,
            state: entry.state,
        })
    }
}

/// Active tab identifier inside `PluginDialog`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PluginDialogTab {
    #[default]
    Plugins,
    Extensions,
    Addons,
}

/// Top-level plug-ins and extensions dialog (mirrors `PluginDialog : public QVLCFrame`).
#[derive(Debug, Clone, Default)]
pub struct PluginDialog {
    active_tab: PluginDialogTab,
    pub plugin_tab: PluginTab,
    pub extension_tab: ExtensionTab,
    pub addons_tab: AddonsTab,
}

impl PluginDialog {
    pub fn new() -> Self {
        Self {
            active_tab: PluginDialogTab::Plugins,
            plugin_tab: PluginTab::new(),
            extension_tab: ExtensionTab::new(ExtensionListModel::new()),
            addons_tab: AddonsTab::new(),
        }
    }

    pub fn active_tab(&self) -> PluginDialogTab {
        self.active_tab
    }

    pub fn set_active_tab(&mut self, tab: PluginDialogTab) {
        self.active_tab = tab;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugin_tree_item_sorting_by_name_and_score() {
        let a = PluginTreeItem::new(
            ["x264".into(), "video encoder".into(), "200".into()],
            TREE_WIDGET_ITEM_TYPE_DEFAULT,
        );
        let b = PluginTreeItem::new(
            ["avcodec".into(), "audio decoder".into(), "70".into()],
            TREE_WIDGET_ITEM_TYPE_DEFAULT,
        );
        assert_eq!(a.cmp_by_column(&b, PluginColumn::Name), Ordering::Greater);
        assert_eq!(a.cmp_by_column(&b, PluginColumn::Score), Ordering::Greater);

        let mut tab = PluginTab::new();
        tab.fill_tree(vec![a, b]);
        assert_eq!(tab.filtered_items()[0].name(), "avcodec");

        tab.search("encoder");
        let filtered = tab.filtered_items();
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].name(), "x264");
    }

    #[test]
    fn extension_list_model_roles_and_info_dialog() {
        let descriptors = vec![ExtensionDescriptor {
            name: "subdl".into(),
            title: "VLSub".into(),
            description: "Download subtitles automatically".into(),
            shortdesc: "Subtitle downloader".into(),
            author: "VideoLAN".into(),
            version: "0.11.1".into(),
            url: "https://www.videolan.org".into(),
            filename: "vlsub.lua".into(),
            icon: None,
        }];

        let mut tab = ExtensionTab::new(ExtensionListModel::with_extensions(&descriptors));
        assert_eq!(tab.model().row_count(), 1);
        assert!(!tab.is_more_info_enabled());

        tab.select_row(Some(0));
        assert!(tab.is_more_info_enabled());

        let idx = tab.model().index(0, 0);
        assert_eq!(
            tab.model().data(&idx, ExtensionItemRole::VersionRole),
            Some(ExtensionVariant::Text("0.11.1".into()))
        );
        assert_eq!(
            tab.model().data(&idx, ExtensionItemRole::FilenameRole),
            Some(ExtensionVariant::Text("vlsub.lua".into()))
        );

        let info = tab.more_information().expect("info dialog should open");
        assert_eq!(info.title, "VLSub");
        assert_eq!(info.author, "VideoLAN");
        assert_eq!(info.filename, "vlsub.lua");
    }

    #[test]
    fn addons_tab_sync_install_and_delegate() {
        let mut dialog = PluginDialog::new();
        dialog.addons_tab.model_mut().set_entries(vec![AddonEntry {
            id: "addon-1".into(),
            name: "Podcast Parser".into(),
            summary: "Reads RSS podcasts".into(),
            description: "Full description".into(),
            author: "VLC".into(),
            version: "1.0.0".into(),
            url: "https://addons.videolan.org".into(),
            downloads: 42,
            score: 5,
            state: AddonState::Available,
            local_only: false,
            progress_pct: 0,
        }]);

        dialog.addons_tab.reposync();
        assert!(dialog.addons_tab.is_spinner_active());
        assert_eq!(
            dialog.addons_tab.model().scope(),
            AddonsListScope::WithOnlineAddons
        );

        let new_state = dialog.addons_tab.install_checked(0).expect("install should succeed");
        assert_eq!(new_state, AddonState::Installed);
        assert!(dialog.addons_tab.install_checked(99).is_err());

        dialog.addons_tab.set_local_done(true);
        assert!(dialog.addons_tab.is_local_done());
        assert!(!dialog.addons_tab.is_spinner_active());

        dialog.addons_tab.delegate_mut().edit_button_clicked();
        assert_eq!(dialog.addons_tab.delegate().show_info_count(), 1);
    }
}
