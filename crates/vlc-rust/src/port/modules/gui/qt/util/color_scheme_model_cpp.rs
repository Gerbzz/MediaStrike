//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/color_scheme_model.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/util/color_scheme_model.cpp` (and `color_scheme_model.hpp`)
//! - Copyright (C) 2021 the VideoLAN team
//! - License: GPL-2.0-or-later (preserving upstream GPL-2.0-or-later / LGPL-2.1-or-later provenance)

#![allow(dead_code)]

use std::fmt;
use std::ops::{BitAnd, BitOr};

#[allow(unused_imports)]
use crate::prelude::*;

/// Qt `Qt::DisplayRole` constant.
pub const DISPLAY_ROLE: i32 = 0;

/// Qt `Qt::CheckStateRole` constant.
pub const CHECK_STATE_ROLE: i32 = 10;

/// Available UI color schemes (`ColorSchemeModel::ColorScheme`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum ColorScheme {
    #[default]
    System = 0,
    Day = 1,
    Night = 2,
}

impl fmt::Display for ColorScheme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::System => f.write_str("System"),
            Self::Day => f.write_str("Day"),
            Self::Night => f.write_str("Night"),
        }
    }
}

/// Entry in `ColorSchemeModel` (`ColorSchemeModel::Item`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ColorSchemeItem {
    pub text: String,
    pub scheme: ColorScheme,
}

impl ColorSchemeItem {
    pub fn new(text: impl Into<String>, scheme: ColorScheme) -> Self {
        Self {
            text: text.into(),
            scheme,
        }
    }
}

/// Check state returned for `CHECK_STATE_ROLE` (`Qt::CheckState`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum CheckState {
    Unchecked = 0,
    Checked = 2,
}

/// Item capability flags (`Qt::ItemFlags`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ItemFlags(u32);

impl ItemFlags {
    pub const NONE: Self = Self(0);
    pub const IS_SELECTABLE: Self = Self(1 << 0);
    pub const IS_USER_CHECKABLE: Self = Self(1 << 4);
    pub const IS_ENABLED: Self = Self(1 << 5);
    pub const DEFAULT: Self = Self(Self::IS_SELECTABLE.0 | Self::IS_ENABLED.0);

    pub const fn empty() -> Self {
        Self::NONE
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

impl BitOr for ItemFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitAnd for ItemFlags {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

/// List model row index (`QModelIndex`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ModelIndex {
    pub row: i32,
}

impl ModelIndex {
    pub const fn new(row: i32) -> Self {
        Self { row }
    }

    pub const fn invalid() -> Self {
        Self { row: -1 }
    }

    pub const fn is_valid(self) -> bool {
        self.row >= 0
    }

    pub const fn row(self) -> i32 {
        self.row
    }
}

impl Default for ModelIndex {
    fn default() -> Self {
        Self::invalid()
    }
}

/// Dynamically typed model value (`QVariant`).
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ModelValue {
    #[default]
    Empty,
    Bool(bool),
    String(String),
    CheckState(CheckState),
}

impl ModelValue {
    pub const fn is_empty(&self) -> bool {
        matches!(self, Self::Empty)
    }

    pub const fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub const fn as_check_state(&self) -> Option<CheckState> {
        match self {
            Self::CheckState(c) => Some(*c),
            _ => None,
        }
    }
}

/// Emitted Qt model notifications (`dataChanged`, `currentChanged`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ModelSignal {
    DataChanged {
        top_left: ModelIndex,
        bottom_right: ModelIndex,
        roles: Vec<i32>,
    },
    CurrentChanged,
}

/// List model exposing the selectable color schemes (`ColorSchemeModel`).
#[derive(Debug, Clone)]
pub struct ColorSchemeModel {
    list: Vec<ColorSchemeItem>,
    current_index: usize,
    signals: Vec<ModelSignal>,
}

impl Default for ColorSchemeModel {
    fn default() -> Self {
        Self::new()
    }
}

impl ColorSchemeModel {
    /// Constructs a `ColorSchemeModel` with `System`, `Day`, and `Night` entries,
    /// defaulting to index `0` (`ColorScheme::System`).
    pub fn new() -> Self {
        Self {
            list: vec![
                ColorSchemeItem::new("System", ColorScheme::System),
                ColorSchemeItem::new("Day", ColorScheme::Day),
                ColorSchemeItem::new("Night", ColorScheme::Night),
            ],
            current_index: 0,
            signals: Vec::new(),
        }
    }

    /// Returns a `ModelIndex` for `row`, or an invalid index if out of bounds.
    pub fn index(&self, row: i32) -> ModelIndex {
        if row >= 0 && (row as usize) < self.list.len() {
            ModelIndex::new(row)
        } else {
            ModelIndex::invalid()
        }
    }

    /// Validates that `index` points to an existing row (`IndexIsValid`).
    pub fn check_index(&self, index: ModelIndex) -> bool {
        index.is_valid() && (index.row as usize) < self.list.len()
    }

    /// Returns the number of rows in the model.
    pub fn row_count(&self) -> i32 {
        self.list.len() as i32
    }

    /// Returns item flags for `index`, adding `IS_USER_CHECKABLE` for valid items.
    pub fn flags(&self, index: ModelIndex) -> ItemFlags {
        if self.check_index(index) {
            ItemFlags::DEFAULT | ItemFlags::IS_USER_CHECKABLE
        } else {
            ItemFlags::NONE
        }
    }

    /// Reads model data for `index` and `role`.
    pub fn data(&self, index: ModelIndex, role: i32) -> ModelValue {
        if !self.check_index(index) {
            return ModelValue::Empty;
        }

        let row = index.row as usize;
        if role == CHECK_STATE_ROLE {
            let state = if self.current_index == row {
                CheckState::Checked
            } else {
                CheckState::Unchecked
            };
            return ModelValue::CheckState(state);
        }

        if role == DISPLAY_ROLE {
            return ModelValue::String(self.list[row].text.clone());
        }

        ModelValue::Empty
    }

    /// Updates the active scheme when `role == CHECK_STATE_ROLE` and `value` is `Bool(true)`
    /// for a valid non-current row.
    pub fn set_data(&mut self, index: ModelIndex, value: &ModelValue, role: i32) -> bool {
        if role == CHECK_STATE_ROLE
            && self.check_index(index)
            && index.row != self.current_index as i32
            && matches!(value, ModelValue::Bool(true))
        {
            self.set_current_index(index.row);
            return true;
        }

        false
    }

    /// Returns the index of the currently active color scheme.
    pub fn current_index(&self) -> i32 {
        self.current_index as i32
    }

    /// Sets the active color scheme index, clamping out-of-range indices to `0`
    /// and emitting `DataChanged` and `CurrentChanged` signals when changed.
    pub fn set_current_index(&mut self, new_index: i32) {
        if self.current_index as i32 == new_index {
            return;
        }

        let old_index = self.index(self.current_index as i32);
        let next = if new_index < 0 || (new_index as usize) >= self.list.len() {
            0
        } else {
            new_index as usize
        };
        self.current_index = next;

        let cur_index = self.index(self.current_index as i32);
        self.signals.push(ModelSignal::DataChanged {
            top_left: cur_index,
            bottom_right: cur_index,
            roles: vec![CHECK_STATE_ROLE],
        });
        self.signals.push(ModelSignal::DataChanged {
            top_left: old_index,
            bottom_right: old_index,
            roles: vec![CHECK_STATE_ROLE],
        });
        self.signals.push(ModelSignal::CurrentChanged);
    }

    /// Returns the display text of the currently active color scheme.
    pub fn current_text(&self) -> &str {
        &self.list[self.current_index].text
    }

    /// Returns all available color scheme items.
    pub fn get_schemes(&self) -> &[ColorSchemeItem] {
        &self.list
    }

    /// Returns the currently active `ColorScheme`.
    pub fn current_scheme(&self) -> ColorScheme {
        self.list[self.current_index].scheme
    }

    /// Notifies observers that row `i` changed (and `CurrentChanged` if it is active).
    pub fn index_changed(&mut self, i: i32) {
        let idx = self.index(i);
        self.signals.push(ModelSignal::DataChanged {
            top_left: idx,
            bottom_right: idx,
            roles: Vec::new(),
        });
        if i == self.current_index as i32 {
            self.signals.push(ModelSignal::CurrentChanged);
        }
    }

    /// Inspects recorded signals without clearing them.
    pub fn signals(&self) -> &[ModelSignal] {
        &self.signals
    }

    /// Drains and returns all recorded signals.
    pub fn take_signals(&mut self) -> Vec<ModelSignal> {
        std::mem::take(&mut self.signals)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_items_and_flags() {
        let model = ColorSchemeModel::new();
        assert_eq!(model.row_count(), 3);
        assert_eq!(model.current_index(), 0);
        assert_eq!(model.current_text(), "System");
        assert_eq!(model.current_scheme(), ColorScheme::System);

        let schemes = model.get_schemes();
        assert_eq!(schemes[0], ColorSchemeItem::new("System", ColorScheme::System));
        assert_eq!(schemes[1], ColorSchemeItem::new("Day", ColorScheme::Day));
        assert_eq!(schemes[2], ColorSchemeItem::new("Night", ColorScheme::Night));

        assert!(model.flags(model.index(0)).contains(ItemFlags::IS_USER_CHECKABLE));
        assert!(model.flags(model.index(2)).contains(ItemFlags::IS_ENABLED));
        assert_eq!(model.flags(ModelIndex::invalid()), ItemFlags::NONE);
    }

    #[test]
    fn data_roles_and_bounds() {
        let model = ColorSchemeModel::new();

        assert_eq!(
            model.data(model.index(0), DISPLAY_ROLE),
            ModelValue::String("System".to_string())
        );
        assert_eq!(
            model.data(model.index(1), DISPLAY_ROLE),
            ModelValue::String("Day".to_string())
        );
        assert_eq!(
            model.data(model.index(0), CHECK_STATE_ROLE),
            ModelValue::CheckState(CheckState::Checked)
        );
        assert_eq!(
            model.data(model.index(1), CHECK_STATE_ROLE),
            ModelValue::CheckState(CheckState::Unchecked)
        );
        assert_eq!(model.data(model.index(0), 999), ModelValue::Empty);
        assert_eq!(model.data(ModelIndex::new(-1), DISPLAY_ROLE), ModelValue::Empty);
        assert_eq!(model.data(ModelIndex::new(3), DISPLAY_ROLE), ModelValue::Empty);
    }

    #[test]
    fn set_data_updates_current_and_emits_signals() {
        let mut model = ColorSchemeModel::new();

        // Reject non-bool, false, wrong role, current row, or invalid index.
        assert!(!model.set_data(model.index(1), &ModelValue::Bool(false), CHECK_STATE_ROLE));
        assert!(!model.set_data(
            model.index(1),
            &ModelValue::String("true".to_string()),
            CHECK_STATE_ROLE
        ));
        assert!(!model.set_data(model.index(1), &ModelValue::Bool(true), DISPLAY_ROLE));
        assert!(!model.set_data(model.index(0), &ModelValue::Bool(true), CHECK_STATE_ROLE));
        assert!(!model.set_data(ModelIndex::new(5), &ModelValue::Bool(true), CHECK_STATE_ROLE));
        assert!(model.signals().is_empty());

        // Valid selection transitions current index and emits signals.
        assert!(model.set_data(model.index(2), &ModelValue::Bool(true), CHECK_STATE_ROLE));
        assert_eq!(model.current_index(), 2);
        assert_eq!(model.current_scheme(), ColorScheme::Night);
        assert_eq!(model.current_text(), "Night");
        assert_eq!(
            model.data(model.index(0), CHECK_STATE_ROLE),
            ModelValue::CheckState(CheckState::Unchecked)
        );
        assert_eq!(
            model.data(model.index(2), CHECK_STATE_ROLE),
            ModelValue::CheckState(CheckState::Checked)
        );

        let emitted = model.take_signals();
        assert_eq!(
            emitted,
            vec![
                ModelSignal::DataChanged {
                    top_left: ModelIndex::new(2),
                    bottom_right: ModelIndex::new(2),
                    roles: vec![CHECK_STATE_ROLE],
                },
                ModelSignal::DataChanged {
                    top_left: ModelIndex::new(0),
                    bottom_right: ModelIndex::new(0),
                    roles: vec![CHECK_STATE_ROLE],
                },
                ModelSignal::CurrentChanged,
            ]
        );
    }

    #[test]
    fn set_current_index_noop_clamping_and_index_changed() {
        let mut model = ColorSchemeModel::new();

        // Setting same index is a no-op.
        model.set_current_index(0);
        assert!(model.signals().is_empty());

        // Move to 1, then out-of-range resets to 0.
        model.set_current_index(1);
        assert_eq!(model.current_scheme(), ColorScheme::Day);
        let _ = model.take_signals();

        model.set_current_index(-5);
        assert_eq!(model.current_index(), 0);
        assert_eq!(model.current_scheme(), ColorScheme::System);
        assert_eq!(model.take_signals().len(), 3);

        // index_changed emits CurrentChanged only when i == current_index.
        model.index_changed(2);
        assert_eq!(
            model.take_signals(),
            vec![ModelSignal::DataChanged {
                top_left: ModelIndex::new(2),
                bottom_right: ModelIndex::new(2),
                roles: Vec::new(),
            }]
        );

        model.index_changed(0);
        assert_eq!(
            model.take_signals(),
            vec![
                ModelSignal::DataChanged {
                    top_left: ModelIndex::new(0),
                    bottom_right: ModelIndex::new(0),
                    roles: Vec::new(),
                },
                ModelSignal::CurrentChanged,
            ]
        );
    }
}
