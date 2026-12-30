//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/navigationmodel.hpp`.
//!
//! Copyright (C) 2020 VLC authors and VideoLAN.
//! Upstream license: GNU General Public License as published by the Free Software Foundation;
//! either version 2 of the License, or (at your option) any later version (GPL-2.0-or-later).
//!
//! Defines [`NavigationModelItem`], [`NavigationModel`], [`NavigationModelPrivate`], and the
//! [`Roles`] role enumeration corresponding to the QML/Qt list model interface declared in
//! `navigationmodel.hpp`.

use std::collections::HashMap;

use crate::prelude::*;

/// Qt `Qt::DisplayRole` constant (`0`).
pub const QT_DISPLAY_ROLE: i32 = 0;

/// Qt `Qt::EditRole` constant (`2`).
pub const QT_EDIT_ROLE: i32 = 2;

/// Qt `Qt::UserRole` base offset (`0x0100` / `256`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Model data roles declared by `NavigationModel::Roles`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum Roles {
    /// Entry display title (`TITLE = Qt::UserRole`).
    Title = QT_USER_ROLE,
    /// Target navigation URI path segments (`URI`).
    Uri = QT_USER_ROLE + 1,
    /// Nesting depth in the navigation tree (`DEPTH`).
    Depth = QT_USER_ROLE + 2,
    /// Bitmap/theme icon identifier (`ICON`).
    Icon = QT_USER_ROLE + 3,
    /// Vector SVG icon resource path (`ICON_SVG`).
    IconSvg = QT_USER_ROLE + 4,
    /// Whether the entry can be expanded (`EXPANDABLE`).
    Expandable = QT_USER_ROLE + 5,
    /// Whether the entry is currently expanded (`EXPANDED`).
    Expanded = QT_USER_ROLE + 6,
    /// Child navigation items (`CHILDREN`).
    Children = QT_USER_ROLE + 7,
}

/// Alias for [`Roles`] for callers expecting a prefixed enum name.
pub type NavigationRoles = Roles;

impl Roles {
    /// All roles exposed by [`NavigationModel`] in declaration order.
    pub const ALL: [Self; 8] = [
        Self::Title,
        Self::Uri,
        Self::Depth,
        Self::Icon,
        Self::IconSvg,
        Self::Expandable,
        Self::Expanded,
        Self::Children,
    ];

    /// Returns the underlying Qt integer role value.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }

    /// Converts a raw Qt integer role value into a [`Roles`] variant.
    pub fn from_raw(role: i32) -> VlcResult<Self> {
        match role {
            x if x == Self::Title as i32 => Ok(Self::Title),
            x if x == Self::Uri as i32 => Ok(Self::Uri),
            x if x == Self::Depth as i32 => Ok(Self::Depth),
            x if x == Self::Icon as i32 => Ok(Self::Icon),
            x if x == Self::IconSvg as i32 => Ok(Self::IconSvg),
            x if x == Self::Expandable as i32 => Ok(Self::Expandable),
            x if x == Self::Expanded as i32 => Ok(Self::Expanded),
            x if x == Self::Children as i32 => Ok(Self::Children),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown NavigationModel role: {role}"
            ))),
        }
    }

    /// Returns the canonical QML role name associated with this role.
    pub const fn role_name(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Uri => "uri",
            Self::Depth => "depth",
            Self::Icon => "icon",
            Self::IconSvg => "icon_svg",
            Self::Expandable => "expandable",
            Self::Expanded => "expanded",
            Self::Children => "children",
        }
    }
}

/// Value-type navigation entry (`NavigationModelItem`, `QML_VALUE_TYPE(navigationModelItem)`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NavigationModelItem {
    name: String,
    icon: String,
    icon_svg: String,
    uri: Vec<String>,
}

impl NavigationModelItem {
    /// Constructs a new immutable [`NavigationModelItem`].
    pub fn new(
        name: impl Into<String>,
        icon: impl Into<String>,
        icon_svg: impl Into<String>,
        uri: Vec<String>,
    ) -> Self {
        Self {
            name: name.into(),
            icon: icon.into(),
            icon_svg: icon_svg.into(),
            uri,
        }
    }

    /// Returns the display name (`Q_PROPERTY(QString name READ name CONSTANT FINAL)`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the icon identifier (`Q_PROPERTY(QString icon READ icon CONSTANT FINAL)`).
    pub fn icon(&self) -> &str {
        &self.icon
    }

    /// Returns the SVG icon path (`Q_PROPERTY(QString icon_svg READ icon_svg CONSTANT FINAL)`).
    pub fn icon_svg(&self) -> &str {
        &self.icon_svg
    }

    /// Returns the URI path segments (`Q_PROPERTY(QStringList uri READ uri CONSTANT FINAL)`).
    pub fn uri(&self) -> &[String] {
        &self.uri
    }
}

/// Lightweight pure-Rust counterpart to `QModelIndex`.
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
    /// Returns an invalid root `QModelIndex` equivalent.
    pub const fn invalid() -> Self {
        Self {
            row: -1,
            column: -1,
            valid: false,
        }
    }

    /// Constructs a valid model index at `(row, column)`.
    pub const fn new(row: usize, column: usize) -> Self {
        if row <= i32::MAX as usize && column <= i32::MAX as usize {
            Self {
                row: row as i32,
                column: column as i32,
                valid: true,
            }
        } else {
            Self::invalid()
        }
    }

    /// Returns `true` if this index refers to a valid item position.
    pub const fn is_valid(self) -> bool {
        self.valid && self.row >= 0 && self.column >= 0
    }

    /// Returns the 0-based row, or `-1` when invalid.
    pub const fn row(self) -> i32 {
        self.row
    }

    /// Returns the 0-based column, or `-1` when invalid.
    pub const fn column(self) -> i32 {
        self.column
    }
}

/// Dynamically typed variant counterpart to `QVariant` for model queries and updates.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ModelVariant {
    #[default]
    Invalid,
    Bool(bool),
    Int(i32),
    String(String),
    StringList(Vec<String>),
    Items(Vec<NavigationModelItem>),
}

impl ModelVariant {
    /// Returns `true` when the variant holds a value other than [`ModelVariant::Invalid`].
    pub const fn is_valid(&self) -> bool {
        !matches!(self, Self::Invalid)
    }

    /// Extracts a `bool` value if this variant holds [`ModelVariant::Bool`].
    pub const fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(v) => Some(*v),
            _ => None,
        }
    }

    /// Extracts an `i32` value if this variant holds [`ModelVariant::Int`].
    pub const fn as_int(&self) -> Option<i32> {
        match self {
            Self::Int(v) => Some(*v),
            _ => None,
        }
    }

    /// Extracts a string slice if this variant holds [`ModelVariant::String`].
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Extracts a string slice list if this variant holds [`ModelVariant::StringList`].
    pub fn as_string_list(&self) -> Option<&[String]> {
        match self {
            Self::StringList(list) => Some(list.as_slice()),
            _ => None,
        }
    }

    /// Extracts child items if this variant holds [`ModelVariant::Items`].
    pub fn as_items(&self) -> Option<&[NavigationModelItem]> {
        match self {
            Self::Items(items) => Some(items.as_slice()),
            _ => None,
        }
    }
}

/// Row representation backing [`NavigationModel`] entries.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NavigationNode {
    pub title: String,
    pub uri: Vec<String>,
    pub depth: i32,
    pub icon: String,
    pub icon_svg: String,
    pub expandable: bool,
    pub expanded: bool,
    pub children: Vec<NavigationModelItem>,
}

/// Interface mirroring the `QAbstractListModel` overrides on `NavigationModel`.
pub trait AbstractListModel {
    fn data(&self, index: &ModelIndex, role: i32) -> ModelVariant;
    fn set_data(&mut self, index: &ModelIndex, value: &ModelVariant, role: i32) -> bool;
    fn row_count(&self, parent: &ModelIndex) -> usize;
    fn role_names(&self) -> HashMap<i32, &'static str>;
}

/// Interface mirroring `QQmlParserStatus` on `NavigationModel`.
pub trait QmlParserStatus {
    fn class_begin(&mut self);
    fn component_complete(&mut self);
}

/// Private state storage corresponding to `NavigationModelPrivate` (`d_ptr`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NavigationModelPrivate {
    has_medialib: bool,
    class_begun: bool,
    component_completed: bool,
    nodes: Vec<NavigationNode>,
    medialib_changed_signals: Vec<bool>,
}

/// Navigation list model declared in `navigationmodel.hpp` (`QAbstractListModel`, `QQmlParserStatus`).
#[derive(Debug, Clone, Default)]
pub struct NavigationModel {
    d_ptr: Box<NavigationModelPrivate>,
}

impl NavigationModel {
    /// Creates a new [`NavigationModel`] with default state (`NavigationModel(QObject *parent = nullptr)`).
    pub fn new() -> Self {
        Self {
            d_ptr: Box::new(NavigationModelPrivate::default()),
        }
    }

    /// Creates a [`NavigationModel`] pre-populated with navigation entries.
    pub fn with_nodes(nodes: Vec<NavigationNode>) -> Self {
        let mut model = Self::new();
        model.d_ptr.nodes = nodes;
        model
    }

    /// Returns a reference to the backing `d_ptr` state.
    pub fn private(&self) -> &NavigationModelPrivate {
        &self.d_ptr
    }

    /// Returns the `hasMedialib` property state.
    pub fn has_medialib(&self) -> bool {
        self.d_ptr.has_medialib
    }

    /// Sets `hasMedialib` and emits `hasMedialibChanged(bool)` if the value changed.
    ///
    /// Returns `true` if the property changed and a notification was recorded.
    pub fn set_has_medialib(&mut self, has_medialib: bool) -> bool {
        if self.d_ptr.has_medialib == has_medialib {
            return false;
        }
        self.d_ptr.has_medialib = has_medialib;
        self.d_ptr.medialib_changed_signals.push(has_medialib);
        true
    }

    /// Drains and returns recorded `hasMedialibChanged(bool)` signal payloads.
    pub fn take_has_medialib_signals(&mut self) -> Vec<bool> {
        std::mem::take(&mut self.d_ptr.medialib_changed_signals)
    }

    /// Returns whether `class_begin()` has been called.
    pub fn is_class_begun(&self) -> bool {
        self.d_ptr.class_begun
    }

    /// Returns whether `component_complete()` has been called.
    pub fn is_component_complete(&self) -> bool {
        self.d_ptr.component_completed
    }

    /// Returns the slice of navigation nodes currently held by the model.
    pub fn nodes(&self) -> &[NavigationNode] {
        &self.d_ptr.nodes
    }

    /// Replaces the navigation nodes held by the model.
    pub fn set_nodes(&mut self, nodes: Vec<NavigationNode>) {
        self.d_ptr.nodes = nodes;
    }

    /// Queries the model value at `index` for `role` (`QAbstractListModel::data`).
    pub fn data(&self, index: &ModelIndex, role: i32) -> ModelVariant {
        if !index.is_valid() || index.column() != 0 {
            return ModelVariant::Invalid;
        }
        let Some(node) = self.d_ptr.nodes.get(index.row() as usize) else {
            return ModelVariant::Invalid;
        };

        if role == QT_DISPLAY_ROLE {
            return ModelVariant::String(node.title.clone());
        }

        match Roles::from_raw(role) {
            Ok(Roles::Title) => ModelVariant::String(node.title.clone()),
            Ok(Roles::Uri) => ModelVariant::StringList(node.uri.clone()),
            Ok(Roles::Depth) => ModelVariant::Int(node.depth),
            Ok(Roles::Icon) => ModelVariant::String(node.icon.clone()),
            Ok(Roles::IconSvg) => ModelVariant::String(node.icon_svg.clone()),
            Ok(Roles::Expandable) => ModelVariant::Bool(node.expandable),
            Ok(Roles::Expanded) => ModelVariant::Bool(node.expanded),
            Ok(Roles::Children) => ModelVariant::Items(node.children.clone()),
            Err(_) => ModelVariant::Invalid,
        }
    }

    /// Updates the model value at `index` for `role` (`QAbstractListModel::setData`).
    pub fn set_data(&mut self, index: &ModelIndex, value: &ModelVariant, role: i32) -> bool {
        if !index.is_valid() || index.column() != 0 {
            return false;
        }
        let Some(node) = self.d_ptr.nodes.get_mut(index.row() as usize) else {
            return false;
        };

        if role == QT_EDIT_ROLE {
            if let Some(title) = value.as_str() {
                node.title = title.to_owned();
                return true;
            }
            return false;
        }

        match Roles::from_raw(role) {
            Ok(Roles::Title) => {
                if let Some(title) = value.as_str() {
                    node.title = title.to_owned();
                    true
                } else {
                    false
                }
            }
            Ok(Roles::Expanded) => {
                if let Some(expanded) = value.as_bool() {
                    node.expanded = expanded;
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    /// Returns the number of rows under `parent` (`QAbstractListModel::rowCount`).
    pub fn row_count(&self, parent: &ModelIndex) -> usize {
        if parent.is_valid() {
            0
        } else {
            self.d_ptr.nodes.len()
        }
    }

    /// Returns the Qt role-ID-to-name mapping (`QAbstractListModel::roleNames`).
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        Roles::ALL
            .iter()
            .map(|&role| (role.as_raw(), role.role_name()))
            .collect()
    }

    /// Invoked when QML parsing begins (`QQmlParserStatus::classBegin`).
    pub fn class_begin(&mut self) {
        self.d_ptr.class_begun = true;
    }

    /// Invoked when QML parsing completes (`QQmlParserStatus::componentComplete`).
    pub fn component_complete(&mut self) {
        self.d_ptr.component_completed = true;
    }
}

impl AbstractListModel for NavigationModel {
    fn data(&self, index: &ModelIndex, role: i32) -> ModelVariant {
        Self::data(self, index, role)
    }

    fn set_data(&mut self, index: &ModelIndex, value: &ModelVariant, role: i32) -> bool {
        Self::set_data(self, index, value, role)
    }

    fn row_count(&self, parent: &ModelIndex) -> usize {
        Self::row_count(self, parent)
    }

    fn role_names(&self) -> HashMap<i32, &'static str> {
        Self::role_names(self)
    }
}

impl QmlParserStatus for NavigationModel {
    fn class_begin(&mut self) {
        Self::class_begin(self);
    }

    fn component_complete(&mut self) {
        Self::component_complete(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_values_and_names_match_qt_user_role_layout() {
        assert_eq!(Roles::Title.as_raw(), QT_USER_ROLE);
        assert_eq!(Roles::Uri.as_raw(), QT_USER_ROLE + 1);
        assert_eq!(Roles::Depth.as_raw(), QT_USER_ROLE + 2);
        assert_eq!(Roles::Icon.as_raw(), QT_USER_ROLE + 3);
        assert_eq!(Roles::IconSvg.as_raw(), QT_USER_ROLE + 4);
        assert_eq!(Roles::Expandable.as_raw(), QT_USER_ROLE + 5);
        assert_eq!(Roles::Expanded.as_raw(), QT_USER_ROLE + 6);
        assert_eq!(Roles::Children.as_raw(), QT_USER_ROLE + 7);

        for role in Roles::ALL {
            assert_eq!(Roles::from_raw(role.as_raw()), Ok(role));
        }
        assert!(Roles::from_raw(QT_USER_ROLE + 99).is_err());

        let model = NavigationModel::new();
        let names = model.role_names();
        assert_eq!(names.len(), 8);
        assert_eq!(names.get(&Roles::Title.as_raw()), Some(&"title"));
        assert_eq!(names.get(&Roles::Children.as_raw()), Some(&"children"));
    }

    #[test]
    fn navigation_model_item_preserves_constant_properties() {
        let item = NavigationModelItem::new(
            "Music",
            "qrc:/music.png",
            "qrc:/music.svg",
            vec!["mc".to_owned(), "music".to_owned()],
        );
        assert_eq!(item.name(), "Music");
        assert_eq!(item.icon(), "qrc:/music.png");
        assert_eq!(item.icon_svg(), "qrc:/music.svg");
        assert_eq!(item.uri(), &["mc".to_owned(), "music".to_owned()]);

        let default_item = NavigationModelItem::default();
        assert_eq!(default_item.name(), "");
        assert!(default_item.uri().is_empty());
    }

    #[test]
    fn navigation_model_data_set_data_and_row_count() {
        let child = NavigationModelItem::new(
            "Albums",
            "icon_albums",
            "albums.svg",
            vec!["mc".to_owned(), "music".to_owned(), "albums".to_owned()],
        );
        let mut model = NavigationModel::with_nodes(vec![NavigationNode {
            title: "Music".to_owned(),
            uri: vec!["mc".to_owned(), "music".to_owned()],
            depth: 0,
            icon: "icon_music".to_owned(),
            icon_svg: "music.svg".to_owned(),
            expandable: true,
            expanded: false,
            children: vec![child.clone()],
        }]);

        assert_eq!(model.row_count(&ModelIndex::invalid()), 1);
        assert_eq!(model.row_count(&ModelIndex::new(0, 0)), 0);

        let idx = ModelIndex::new(0, 0);
        assert_eq!(
            model.data(&idx, QT_DISPLAY_ROLE),
            ModelVariant::String("Music".to_owned())
        );
        assert_eq!(
            model.data(&idx, Roles::Depth.as_raw()),
            ModelVariant::Int(0)
        );
        assert_eq!(
            model.data(&idx, Roles::Expanded.as_raw()),
            ModelVariant::Bool(false)
        );
        assert_eq!(
            model.data(&idx, Roles::Children.as_raw()),
            ModelVariant::Items(vec![child])
        );
        assert_eq!(
            model.data(&ModelIndex::new(1, 0), Roles::Title.as_raw()),
            ModelVariant::Invalid
        );

        assert!(model.set_data(&idx, &ModelVariant::Bool(true), Roles::Expanded.as_raw()));
        assert_eq!(
            model.data(&idx, Roles::Expanded.as_raw()),
            ModelVariant::Bool(true)
        );
        assert!(!model.set_data(&idx, &ModelVariant::Int(42), Roles::Expanded.as_raw()));
    }

    #[test]
    fn has_medialib_and_qml_parser_lifecycle() {
        let mut model = NavigationModel::new();
        assert!(!model.has_medialib());
        assert!(!model.is_class_begun());
        assert!(!model.is_component_complete());

        model.class_begin();
        model.component_complete();
        assert!(model.is_class_begun());
        assert!(model.is_component_complete());

        assert!(model.set_has_medialib(true));
        assert!(!model.set_has_medialib(true));
        assert!(model.set_has_medialib(false));
        assert_eq!(model.take_has_medialib_signals(), vec![true, false]);
        assert!(model.take_has_medialib_signals().is_empty());
    }
}
