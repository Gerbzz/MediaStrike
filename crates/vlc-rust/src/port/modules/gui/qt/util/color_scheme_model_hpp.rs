//! Pure-Rust port of `videolan/vlc` header `modules/gui/qt/util/color_scheme_model.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/util/color_scheme_model.hpp`
//! - Copyright (C) 2020 the VideoLAN team
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//!
//! Provides `ColorSchemeModel`, a list model representing selectable UI color
//! schemes (`System`, `Day`, `Night`) along with item role/flag queries,
//! current-selection state transitions, and change notifications.

use std::fmt;

#[allow(unused_imports)]
use crate::prelude::*;

/// Available UI color schemes (`ColorSchemeModel::ColorScheme`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(i32)]
pub enum ColorScheme {
    #[default]
    System = 0,
    Day = 1,
    Night = 2,
}

impl ColorScheme {
    /// Returns the canonical untranslated label for this color scheme.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Day => "Day",
            Self::Night => "Night",
        }
    }

    /// Parses a color scheme from a case-insensitive label.
    pub fn from_name(name: &str) -> VlcResult<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "system" => Ok(Self::System),
            "day" | "light" => Ok(Self::Day),
            "night" | "dark" => Ok(Self::Night),
            other => Err(VlcError::InvalidArg(format!("unknown color scheme: {other}"))),
        }
    }
}

impl fmt::Display for ColorScheme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A single entry in `ColorSchemeModel` (`ColorSchemeModel::Item`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorSchemeItem {
    pub text: String,
    pub scheme: ColorScheme,
}

impl ColorSchemeItem {
    /// Creates a new color scheme item.
    pub fn new(text: impl Into<String>, scheme: ColorScheme) -> Self {
        Self {
            text: text.into(),
            scheme,
        }
    }
}

/// Upstream alias matching `ColorSchemeModel::Item`.
pub type Item = ColorSchemeItem;

/// Model item flags corresponding to `Qt::ItemFlags`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ItemFlags(u32);

impl ItemFlags {
    pub const NONE: Self = Self(0);
    pub const ITEM_IS_SELECTABLE: Self = Self(1 << 0);
    pub const ITEM_IS_ENABLED: Self = Self(1 << 5);
    pub const ITEM_IS_USER_CHECKABLE: Self = Self(1 << 4);

    /// Default flags for a valid `QAbstractListModel` item.
    pub const DEFAULT_MODEL_ITEM: Self = Self(Self::ITEM_IS_SELECTABLE.0 | Self::ITEM_IS_ENABLED.0);

    pub const fn empty() -> Self {
        Self::NONE
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Data roles supported by `ColorSchemeModel` (`Qt::ItemDataRole`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum ItemRole {
    Display = 0,
    CheckState = 10,
}

/// Check state values corresponding to `Qt::CheckState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum CheckState {
    Unchecked = 0,
    PartiallyChecked = 1,
    Checked = 2,
}

/// Variant payload returned/accepted by `ColorSchemeModel::data` and `set_data`.
#[derive(Debug, Clone, PartialEq)]
pub enum ModelVariant {
    Empty,
    Bool(bool),
    Text(String),
    CheckState(CheckState),
    Vlc(VlcValue),
}

impl ModelVariant {
    pub fn is_empty(&self) -> bool {
        matches!(self, Self::Empty)
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            Self::Vlc(VlcValue::Bool(b)) => Some(*b),
            _ => None,
        }
    }
}

/// Model index corresponding to a single-column `QModelIndex`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ModelIndex {
    pub row: isize,
    pub column: isize,
    pub valid: bool,
}

impl ModelIndex {
    /// Creates a valid index for `(row, 0)`.
    pub const fn new(row: usize) -> Self {
        Self {
            row: row as isize,
            column: 0,
            valid: true,
        }
    }

    /// Creates an invalid root/parent `QModelIndex`.
    pub const fn invalid() -> Self {
        Self {
            row: -1,
            column: -1,
            valid: false,
        }
    }

    pub const fn is_valid(self) -> bool {
        self.valid && self.row >= 0 && self.column == 0
    }
}

/// Signal events emitted by `ColorSchemeModel` (`dataChanged`, `currentChanged`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColorSchemeSignal {
    DataChanged {
        top_left: usize,
        bottom_right: usize,
        roles: Vec<ItemRole>,
    },
    CurrentChanged,
}

/// Internal scheme list provider interface (`ColorSchemeModel::SchemeList`).
pub trait SchemeList {
    fn scheme(&self, index: usize) -> Option<ColorScheme>;
    fn text(&self, index: usize) -> Option<&str>;
    fn size(&self) -> usize;
}

/// Default built-in scheme list (`ColorSchemeModel::DefaultSchemeList`).
#[derive(Debug, Clone)]
pub struct DefaultSchemeList {
    items: Vec<ColorSchemeItem>,
}

impl DefaultSchemeList {
    pub fn new() -> Self {
        Self {
            items: vec![
                ColorSchemeItem::new("System", ColorScheme::System),
                ColorSchemeItem::new("Day", ColorScheme::Day),
                ColorSchemeItem::new("Night", ColorScheme::Night),
            ],
        }
    }

    pub fn into_items(self) -> Vec<ColorSchemeItem> {
        self.items
    }
}

impl Default for DefaultSchemeList {
    fn default() -> Self {
        Self::new()
    }
}

impl SchemeList for DefaultSchemeList {
    fn scheme(&self, index: usize) -> Option<ColorScheme> {
        self.items.get(index).map(|item| item.scheme)
    }

    fn text(&self, index: usize) -> Option<&str> {
        self.items.get(index).map(|item| item.text.as_str())
    }

    fn size(&self) -> usize {
        self.items.len()
    }
}

/// Pure-Rust representation of `ColorSchemeModel`.
#[derive(Debug, Clone)]
pub struct ColorSchemeModel {
    list: Vec<ColorSchemeItem>,
    current_index: usize,
    pending_signals: Vec<ColorSchemeSignal>,
}

impl ColorSchemeModel {
    /// Constructs a `ColorSchemeModel` populated with the default schemes
    /// (`System`, `Day`, `Night`) and `current_index = 0`.
    pub fn new() -> Self {
        let list = Self::create_list().into_items();
        Self {
            list,
            current_index: 0,
            pending_signals: Vec::new(),
        }
    }

    /// Constructs a `ColorSchemeModel` from a custom `SchemeList` provider.
    pub fn from_scheme_list(provider: &dyn SchemeList) -> VlcResult<Self> {
        let count = provider.size();
        if count == 0 {
            return Err(VlcError::InvalidArg(
                "scheme list must contain at least one item".to_string(),
            ));
        }
        let mut list = Vec::with_capacity(count);
        for i in 0..count {
            let text = provider
                .text(i)
                .ok_or_else(|| VlcError::NotFound(format!("missing text at index {i}")))?;
            let scheme = provider
                .scheme(i)
                .ok_or_else(|| VlcError::NotFound(format!("missing scheme at index {i}")))?;
            list.push(ColorSchemeItem::new(text, scheme));
        }
        Ok(Self {
            list,
            current_index: 0,
            pending_signals: Vec::new(),
        })
    }

    /// Factory corresponding to `ColorSchemeModel::createList`.
    fn create_list() -> DefaultSchemeList {
        DefaultSchemeList::new()
    }

    /// Validates that `index` refers to an existing row in this flat list model.
    fn check_index(&self, index: ModelIndex) -> Option<usize> {
        if !index.is_valid() {
            return None;
        }
        let row = index.row as usize;
        if row < self.list.len() {
            Some(row)
        } else {
            None
        }
    }

    /// Returns the number of rows under `parent` (`rowCount`).
    /// For a flat list model, valid parent indices have 0 child rows.
    pub fn row_count(&self, parent: ModelIndex) -> usize {
        if parent.is_valid() {
            0
        } else {
            self.list.len()
        }
    }

    /// Returns item flags for `index` (`flags`).
    pub fn flags(&self, index: ModelIndex) -> ItemFlags {
        if self.check_index(index).is_some() {
            ItemFlags::DEFAULT_MODEL_ITEM.union(ItemFlags::ITEM_IS_USER_CHECKABLE)
        } else {
            ItemFlags::NONE
        }
    }

    /// Returns the item payload for `index` and `role` (`data`).
    pub fn data(&self, index: ModelIndex, role: ItemRole) -> ModelVariant {
        let Some(row) = self.check_index(index) else {
            return ModelVariant::Empty;
        };

        match role {
            ItemRole::CheckState => {
                if self.current_index == row {
                    ModelVariant::CheckState(CheckState::Checked)
                } else {
                    ModelVariant::CheckState(CheckState::Unchecked)
                }
            }
            ItemRole::Display => ModelVariant::Text(self.list[row].text.clone()),
        }
    }

    /// Updates the active color scheme when `role == ItemRole::CheckState`
    /// and `value` represents boolean `true` (`setData`).
    pub fn set_data(
        &mut self,
        index: ModelIndex,
        value: &ModelVariant,
        role: ItemRole,
    ) -> bool {
        if role != ItemRole::CheckState {
            return false;
        }
        let Some(row) = self.check_index(index) else {
            return false;
        };
        if row == self.current_index {
            return false;
        }
        if value.as_bool() == Some(true) {
            self.set_current_index(row as isize);
            return true;
        }
        false
    }

    /// Returns the currently selected scheme index (`currentIndex`).
    pub fn current_index(&self) -> usize {
        self.current_index
    }

    /// Sets the active scheme index (`setCurrentIndex`).
    /// Out-of-range indices (`< 0` or `>= len`) clamp back to `0`, matching
    /// upstream `ColorSchemeModel::setCurrentIndex`.
    pub fn set_current_index(&mut self, new_index: isize) {
        if self.current_index as isize == new_index {
            return;
        }

        let old_index = self.current_index;
        self.current_index = if new_index < 0 || (new_index as usize) >= self.list.len() {
            0
        } else {
            new_index as usize
        };

        self.pending_signals.push(ColorSchemeSignal::DataChanged {
            top_left: self.current_index,
            bottom_right: self.current_index,
            roles: vec![ItemRole::CheckState],
        });
        self.pending_signals.push(ColorSchemeSignal::DataChanged {
            top_left: old_index,
            bottom_right: old_index,
            roles: vec![ItemRole::CheckState],
        });
        self.pending_signals.push(ColorSchemeSignal::CurrentChanged);
    }

    /// Returns the display text of the active color scheme (`currentText`).
    pub fn current_text(&self) -> &str {
        &self.list[self.current_index].text
    }

    /// Returns all available color scheme items (`getSchemes`).
    pub fn get_schemes(&self) -> &[ColorSchemeItem] {
        &self.list
    }

    /// Returns the currently active `ColorScheme` (`currentScheme`).
    pub fn current_scheme(&self) -> ColorScheme {
        self.list[self.current_index].scheme
    }

    /// Internal notification helper (`indexChanged`) invoked when an item's
    /// properties change externally.
    pub fn index_changed(&mut self, i: usize) {
        if i >= self.list.len() {
            return;
        }
        self.pending_signals.push(ColorSchemeSignal::DataChanged {
            top_left: i,
            bottom_right: i,
            roles: Vec::new(),
        });
        if i == self.current_index {
            self.pending_signals.push(ColorSchemeSignal::CurrentChanged);
        }
    }

    /// Drains and returns queued model change signals.
    pub fn drain_signals(&mut self) -> Vec<ColorSchemeSignal> {
        std::mem::take(&mut self.pending_signals)
    }
}

impl Default for ColorSchemeModel {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_model_items_and_counts() {
        let model = ColorSchemeModel::new();
        assert_eq!(model.row_count(ModelIndex::invalid()), 3);
        assert_eq!(model.row_count(ModelIndex::new(0)), 0);
        assert_eq!(model.current_index(), 0);
        assert_eq!(model.current_scheme(), ColorScheme::System);
        assert_eq!(model.current_text(), "System");

        let schemes = model.get_schemes();
        assert_eq!(schemes.len(), 3);
        assert_eq!(schemes[1].scheme, ColorScheme::Day);
        assert_eq!(schemes[2].scheme, ColorScheme::Night);
    }

    #[test]
    fn flags_and_data_roles() {
        let model = ColorSchemeModel::new();
        let valid_idx = ModelIndex::new(1);
        let flags = model.flags(valid_idx);
        assert!(flags.contains(ItemFlags::ITEM_IS_USER_CHECKABLE));
        assert!(flags.contains(ItemFlags::ITEM_IS_ENABLED));
        assert_eq!(model.flags(ModelIndex::invalid()), ItemFlags::NONE);
        assert_eq!(model.flags(ModelIndex::new(99)), ItemFlags::NONE);

        assert_eq!(
            model.data(ModelIndex::new(0), ItemRole::CheckState),
            ModelVariant::CheckState(CheckState::Checked)
        );
        assert_eq!(
            model.data(valid_idx, ItemRole::CheckState),
            ModelVariant::CheckState(CheckState::Unchecked)
        );
        assert_eq!(
            model.data(ModelIndex::new(2), ItemRole::Display),
            ModelVariant::Text("Night".to_string())
        );
        assert_eq!(
            model.data(ModelIndex::new(99), ItemRole::Display),
            ModelVariant::Empty
        );
    }

    #[test]
    fn set_data_and_signal_transitions() {
        let mut model = ColorSchemeModel::new();
        assert!(!model.set_data(
            ModelIndex::new(0),
            &ModelVariant::Bool(true),
            ItemRole::CheckState
        ));
        assert!(!model.set_data(
            ModelIndex::new(1),
            &ModelVariant::Bool(false),
            ItemRole::CheckState
        ));
        assert!(!model.set_data(
            ModelIndex::new(1),
            &ModelVariant::Bool(true),
            ItemRole::Display
        ));

        assert!(model.set_data(
            ModelIndex::new(2),
            &ModelVariant::Bool(true),
            ItemRole::CheckState
        ));
        assert_eq!(model.current_index(), 2);
        assert_eq!(model.current_scheme(), ColorScheme::Night);
        assert_eq!(model.current_text(), "Night");

        let signals = model.drain_signals();
        assert_eq!(
            signals,
            vec![
                ColorSchemeSignal::DataChanged {
                    top_left: 2,
                    bottom_right: 2,
                    roles: vec![ItemRole::CheckState],
                },
                ColorSchemeSignal::DataChanged {
                    top_left: 0,
                    bottom_right: 0,
                    roles: vec![ItemRole::CheckState],
                },
                ColorSchemeSignal::CurrentChanged,
            ]
        );
    }

    #[test]
    fn out_of_range_index_clamps_to_zero_and_index_changed_notifies() {
        let mut model = ColorSchemeModel::new();
        model.set_current_index(1);
        model.drain_signals();

        // Out-of-bounds resets to 0.
        model.set_current_index(-5);
        assert_eq!(model.current_index(), 0);
        model.drain_signals();

        // index_changed for current index emits DataChanged + CurrentChanged.
        model.index_changed(0);
        assert_eq!(
            model.drain_signals(),
            vec![
                ColorSchemeSignal::DataChanged {
                    top_left: 0,
                    bottom_right: 0,
                    roles: Vec::new(),
                },
                ColorSchemeSignal::CurrentChanged,
            ]
        );

        // index_changed for non-current index emits only DataChanged.
        model.index_changed(2);
        assert_eq!(
            model.drain_signals(),
            vec![ColorSchemeSignal::DataChanged {
                top_left: 2,
                bottom_right: 2,
                roles: Vec::new(),
            }]
        );
    }
}
