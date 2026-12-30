//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/proxycolumnmodel.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/util/proxycolumnmodel.hpp`
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (videolan/vlc dual LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! Wraps an [`AbstractListModel`] implementation (`Model` subclass in upstream Qt)
//! to expose `1 + extra_columns` columns, override display-role header text for
//! configured sections, and return an empty/invalid [`Variant`] for non-zero columns.

use std::collections::HashMap;

use crate::prelude::*;

/// Role identifier mirroring `Qt::ItemDataRole`.
pub type QtRole = i32;

/// Primary data role to be rendered as text (`Qt::DisplayRole`).
pub const QT_DISPLAY_ROLE: QtRole = 0;

/// Starting role identifier for application-defined roles (`Qt::UserRole`).
pub const QT_USER_ROLE: QtRole = 0x0100;

/// Header/layout orientation mirroring `Qt::Orientation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QtOrientation {
    #[default]
    Horizontal = 1,
    Vertical = 2,
}

/// Lightweight model index mirroring `QModelIndex`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ModelIndex {
    row: i32,
    column: i32,
    valid: bool,
}

impl Default for ModelIndex {
    fn default() -> Self {
        Self::invalid()
    }
}

impl ModelIndex {
    /// Creates an invalid root model index (`QModelIndex()`).
    pub const fn invalid() -> Self {
        Self {
            row: -1,
            column: -1,
            valid: false,
        }
    }

    /// Creates a valid model index at `(row, column)` when both are non-negative.
    pub const fn new(row: i32, column: i32) -> Self {
        if row >= 0 && column >= 0 {
            Self {
                row,
                column,
                valid: true,
            }
        } else {
            Self::invalid()
        }
    }

    /// Returns `true` if this index refers to a valid item.
    pub const fn is_valid(&self) -> bool {
        self.valid
    }

    /// Returns the 0-based row index, or `-1` when invalid.
    pub const fn row(&self) -> i32 {
        self.row
    }

    /// Returns the 0-based column index, or `-1` when invalid.
    pub const fn column(&self) -> i32 {
        self.column
    }
}

/// Dynamically typed model value mirroring `QVariant`.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Variant {
    /// Empty / invalid variant (`QVariant{}`).
    #[default]
    Invalid,
    Bool(bool),
    Int(i64),
    Double(f64),
    String(String),
    Vlc(VlcValue),
}

impl Variant {
    /// Returns `true` when this variant holds a value (i.e. is not [`Variant::Invalid`]).
    pub const fn is_valid(&self) -> bool {
        !matches!(self, Self::Invalid)
    }

    /// Returns `true` when this variant is empty (`Variant::Invalid`).
    pub const fn is_null(&self) -> bool {
        matches!(self, Self::Invalid)
    }

    /// Returns the contained string slice if this variant holds a string.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            Self::Vlc(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }
}

impl From<bool> for Variant {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<i64> for Variant {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl From<f64> for Variant {
    fn from(value: f64) -> Self {
        Self::Double(value)
    }
}

impl From<String> for Variant {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<&str> for Variant {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}

impl From<VlcValue> for Variant {
    fn from(value: VlcValue) -> Self {
        Self::Vlc(value)
    }
}

/// Trait corresponding to `QAbstractListModel` for `ProxyColumnModel`.
///
/// Mirrors the upstream `static_assert(std::is_base_of<QAbstractListModel, Model>::value)`.
pub trait AbstractListModel {
    /// Returns the number of rows under `parent`.
    fn row_count(&self, parent: &ModelIndex) -> i32;

    /// Returns the number of columns for the children of `parent` (defaults to `1` for list models).
    fn column_count(&self, _parent: &ModelIndex) -> i32 {
        1
    }

    /// Returns the data stored under `role` for the item referred to by `index`.
    fn data(&self, index: &ModelIndex, role: QtRole) -> Variant;

    /// Returns the data for `role` and `section` in the header with the specified `orientation`.
    fn header_data(&self, _section: i32, _orientation: QtOrientation, _role: QtRole) -> Variant {
        Variant::Invalid
    }
}

/// Column-extending proxy wrapper over an [`AbstractListModel`].
///
/// Port of `template <typename Model> class ProxyColumnModel : public Model`.
#[derive(Debug, Clone)]
pub struct ProxyColumnModel<M: AbstractListModel> {
    inner: M,
    extra_columns: i32,
    section_display_data: HashMap<i32, String>,
}

impl<M: AbstractListModel> ProxyColumnModel<M> {
    /// Constructs a [`ProxyColumnModel`] wrapping `inner` with `extra_columns` additional
    /// columns and per-section header display text overrides.
    pub fn new(
        inner: M,
        extra_columns: i32,
        section_display_data: HashMap<i32, String>,
    ) -> Self {
        Self {
            inner,
            extra_columns,
            section_display_data,
        }
    }

    /// Returns a shared reference to the underlying list model.
    pub fn inner(&self) -> &M {
        &self.inner
    }

    /// Returns a mutable reference to the underlying list model.
    pub fn inner_mut(&mut self) -> &mut M {
        &mut self.inner
    }

    /// Consumes the proxy and returns the underlying list model.
    pub fn into_inner(self) -> M {
        self.inner
    }

    /// Returns the configured number of extra columns beyond column `0`.
    pub const fn extra_columns(&self) -> i32 {
        self.extra_columns
    }

    /// Returns the configured section header display overrides.
    pub fn section_display_data(&self) -> &HashMap<i32, String> {
        &self.section_display_data
    }

    /// Returns the total column count (`1 + extra_columns`).
    pub fn column_count(&self, _parent: &ModelIndex) -> i32 {
        1_i32.saturating_add(self.extra_columns)
    }

    /// Returns header data for `section`, `orientation`, and `role`.
    ///
    /// When `role == QT_DISPLAY_ROLE` and `section` exists in `section_display_data`,
    /// returns the configured display string; otherwise delegates to the wrapped model.
    pub fn header_data(
        &self,
        section: i32,
        orientation: QtOrientation,
        role: QtRole,
    ) -> Variant {
        if role == QT_DISPLAY_ROLE {
            if let Some(text) = self.section_display_data.get(&section) {
                return Variant::String(text.clone());
            }
        }

        self.inner.header_data(section, orientation, role)
    }

    /// Convenience wrapper for [`Self::header_data`] using `QT_DISPLAY_ROLE`,
    /// matching the C++ default parameter `int role = Qt::DisplayRole`.
    pub fn header_data_default(&self, section: i32, orientation: QtOrientation) -> Variant {
        self.header_data(section, orientation, QT_DISPLAY_ROLE)
    }

    /// Returns model data for `index` and `role`.
    ///
    /// Extra columns (`index.column() != 0`) always yield [`Variant::Invalid`];
    /// column `0` delegates to the wrapped model.
    pub fn data(&self, index: &ModelIndex, role: QtRole) -> Variant {
        if index.column() != 0 {
            return Variant::Invalid;
        }

        self.inner.data(index, role)
    }

    /// Delegates row count to the wrapped list model.
    pub fn row_count(&self, parent: &ModelIndex) -> i32 {
        self.inner.row_count(parent)
    }
}

impl<M: AbstractListModel> AbstractListModel for ProxyColumnModel<M> {
    fn row_count(&self, parent: &ModelIndex) -> i32 {
        ProxyColumnModel::row_count(self, parent)
    }

    fn column_count(&self, parent: &ModelIndex) -> i32 {
        ProxyColumnModel::column_count(self, parent)
    }

    fn data(&self, index: &ModelIndex, role: QtRole) -> Variant {
        ProxyColumnModel::data(self, index, role)
    }

    fn header_data(&self, section: i32, orientation: QtOrientation, role: QtRole) -> Variant {
        ProxyColumnModel::header_data(self, section, orientation, role)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct StubListModel {
        items: Vec<String>,
    }

    impl AbstractListModel for StubListModel {
        fn row_count(&self, parent: &ModelIndex) -> i32 {
            if parent.is_valid() {
                0
            } else {
                self.items.len() as i32
            }
        }

        fn data(&self, index: &ModelIndex, role: QtRole) -> Variant {
            if !index.is_valid() || index.column() != 0 {
                return Variant::Invalid;
            }
            let row = index.row() as usize;
            match (self.items.get(row), role) {
                (Some(text), QT_DISPLAY_ROLE) => Variant::String(text.clone()),
                (Some(_), QT_USER_ROLE) => Variant::Int(row as i64),
                _ => Variant::Invalid,
            }
        }

        fn header_data(
            &self,
            section: i32,
            orientation: QtOrientation,
            role: QtRole,
        ) -> Variant {
            if orientation == QtOrientation::Horizontal && role == QT_DISPLAY_ROLE && section == 0 {
                Variant::from("Default Title")
            } else if role == QT_USER_ROLE {
                Variant::Int(section as i64)
            } else {
                Variant::Invalid
            }
        }
    }

    fn make_proxy(extra_columns: i32) -> ProxyColumnModel<StubListModel> {
        let model = StubListModel {
            items: vec!["Track A".to_owned(), "Track B".to_owned()],
        };
        let mut headers = HashMap::new();
        headers.insert(1, "Duration".to_owned());
        headers.insert(2, "Codec".to_owned());
        ProxyColumnModel::new(model, extra_columns, headers)
    }

    #[test]
    fn column_count_includes_extra_columns() {
        let proxy_zero = make_proxy(0);
        assert_eq!(proxy_zero.column_count(&ModelIndex::invalid()), 1);

        let proxy_two = make_proxy(2);
        assert_eq!(proxy_two.column_count(&ModelIndex::invalid()), 3);
        assert_eq!(proxy_two.column_count(&ModelIndex::new(0, 0)), 3);
    }

    #[test]
    fn header_data_overrides_display_role_and_falls_back() {
        let proxy = make_proxy(2);

        // Overridden sections return configured text for QT_DISPLAY_ROLE.
        assert_eq!(
            proxy.header_data_default(1, QtOrientation::Horizontal),
            Variant::from("Duration")
        );
        assert_eq!(
            proxy.header_data(2, QtOrientation::Vertical, QT_DISPLAY_ROLE),
            Variant::from("Codec")
        );

        // Unconfigured section 0 delegates to inner model.
        assert_eq!(
            proxy.header_data_default(0, QtOrientation::Horizontal),
            Variant::from("Default Title")
        );

        // Non-display role delegates even when section exists in overrides.
        assert_eq!(
            proxy.header_data(1, QtOrientation::Horizontal, QT_USER_ROLE),
            Variant::Int(1)
        );
    }

    #[test]
    fn data_forwards_column_zero_and_returns_invalid_for_extra_columns() {
        let proxy = make_proxy(2);

        assert_eq!(
            proxy.data(&ModelIndex::new(0, 0), QT_DISPLAY_ROLE),
            Variant::from("Track A")
        );
        assert_eq!(
            proxy.data(&ModelIndex::new(1, 0), QT_USER_ROLE),
            Variant::Int(1)
        );

        // Columns != 0 yield Variant::Invalid without calling inner model.
        assert_eq!(
            proxy.data(&ModelIndex::new(0, 1), QT_DISPLAY_ROLE),
            Variant::Invalid
        );
        assert!(!proxy.data(&ModelIndex::new(1, 2), QT_USER_ROLE).is_valid());
        assert_eq!(
            proxy.data(&ModelIndex::invalid(), QT_DISPLAY_ROLE),
            Variant::Invalid
        );
    }

    #[test]
    fn proxy_implements_abstract_list_model_trait() {
        let proxy = make_proxy(2);
        let as_trait: &dyn AbstractListModel = &proxy;

        assert_eq!(as_trait.row_count(&ModelIndex::invalid()), 2);
        assert_eq!(as_trait.column_count(&ModelIndex::invalid()), 3);
        assert_eq!(
            as_trait.header_data(1, QtOrientation::Horizontal, QT_DISPLAY_ROLE),
            Variant::from("Duration")
        );
        assert_eq!(
            as_trait.data(&ModelIndex::new(1, 0), QT_DISPLAY_ROLE),
            Variant::from("Track B")
        );
        assert_eq!(
            as_trait.data(&ModelIndex::new(1, 1), QT_DISPLAY_ROLE),
            Variant::Invalid
        );
    }
}
