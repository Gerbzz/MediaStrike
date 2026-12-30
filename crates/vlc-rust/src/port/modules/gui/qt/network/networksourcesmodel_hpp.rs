//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/network/networksourcesmodel.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/network/networksourcesmodel.hpp`
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later

#[allow(unused_imports)]
use crate::prelude::*;
use std::collections::HashMap;

/// Base value for Qt custom item data roles (`Qt::UserRole == 0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Data roles exposed by `NetworkSourcesModel` (`NetworkSourcesModel::Role`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum Role {
    /// Short service discovery source identifier (`SOURCE_NAME = Qt::UserRole + 1`).
    SourceName = QT_USER_ROLE + 1,
    /// Human-readable service discovery source name (`SOURCE_LONGNAME`).
    SourceLongName = QT_USER_ROLE + 2,
    /// Item classification (`SOURCE_TYPE`).
    SourceType = QT_USER_ROLE + 3,
    /// Artwork URL or icon resource path (`SOURCE_ARTWORK`).
    SourceArtwork = QT_USER_ROLE + 4,
}

impl Role {
    /// All defined roles in declaration order.
    pub const ALL: [Self; 4] = [
        Self::SourceName,
        Self::SourceLongName,
        Self::SourceType,
        Self::SourceArtwork,
    ];

    /// Converts a raw integer role identifier to a `Role`.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            x if x == Self::SourceName as i32 => Some(Self::SourceName),
            x if x == Self::SourceLongName as i32 => Some(Self::SourceLongName),
            x if x == Self::SourceType as i32 => Some(Self::SourceType),
            x if x == Self::SourceArtwork as i32 => Some(Self::SourceArtwork),
            _ => None,
        }
    }

    /// Returns the QML role name associated with this role.
    pub const fn role_name(self) -> &'static str {
        match self {
            Self::SourceName => "name",
            Self::SourceLongName => "long_name",
            Self::SourceType => "type",
            Self::SourceArtwork => "artwork",
        }
    }
}

/// Entry classification for items in `NetworkSourcesModel` (`NetworkSourcesModel::ItemType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum ItemType {
    /// Synthetic entry provided for the UI ("Add a service").
    TypeDummy = -1,
    /// Concrete network service discovery source.
    #[default]
    TypeSource = 0,
}

impl ItemType {
    /// Converts a raw integer item type value to an `ItemType`.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            -1 => Some(Self::TypeDummy),
            0 => Some(Self::TypeSource),
            _ => None,
        }
    }
}

/// Minimal representation of Qt's `MainCtx` referenced by `NetworkSourcesModel`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MainCtx {
    pub id: u64,
    pub intf_name: String,
    pub has_media_library: bool,
}

impl MainCtx {
    /// Creates a new `MainCtx` descriptor.
    pub fn new(id: u64, intf_name: impl Into<String>) -> Self {
        Self {
            id,
            intf_name: intf_name.into(),
            has_media_library: false,
        }
    }
}

/// Minimal representation of Qt's `QModelIndex` for `NetworkSourcesModel::data`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ModelIndex {
    pub row: usize,
    pub column: usize,
    pub valid: bool,
}

impl ModelIndex {
    /// Creates a valid model index at `(row, column)`.
    pub const fn new(row: usize, column: usize) -> Self {
        Self {
            row,
            column,
            valid: true,
        }
    }

    /// Creates an invalid model index.
    pub const fn invalid() -> Self {
        Self {
            row: 0,
            column: 0,
            valid: false,
        }
    }

    /// Returns `true` if the index is valid.
    pub const fn is_valid(&self) -> bool {
        self.valid
    }
}

/// A single network source entry stored by `NetworkSourcesModel`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct NetworkSourceItem {
    pub name: String,
    pub long_name: String,
    pub item_type: ItemType,
    pub artwork: Option<String>,
}

impl NetworkSourceItem {
    /// Creates a concrete network source item (`ItemType::TypeSource`).
    pub fn source(
        name: impl Into<String>,
        long_name: impl Into<String>,
        artwork: Option<String>,
    ) -> Self {
        Self {
            name: name.into(),
            long_name: long_name.into(),
            item_type: ItemType::TypeSource,
            artwork,
        }
    }

    /// Creates the UI dummy entry (`ItemType::TypeDummy`) for "Add a service".
    pub fn dummy(label: impl Into<String>) -> Self {
        let label = label.into();
        Self {
            name: String::new(),
            long_name: label,
            item_type: ItemType::TypeDummy,
            artwork: None,
        }
    }
}

/// Pure-Rust model mirroring `NetworkSourcesModel` (`modules/gui/qt/network/networksourcesmodel.hpp`).
#[derive(Debug, Clone, Default)]
pub struct NetworkSourcesModel {
    ctx: Option<MainCtx>,
    items: Vec<NetworkSourceItem>,
    ctx_changed_count: u64,
}

impl NetworkSourcesModel {
    /// Constructs an empty `NetworkSourcesModel` with `m_ctx = nullptr` (`None`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Constructs a `NetworkSourcesModel` bound to the given `MainCtx`.
    pub fn with_ctx(ctx: Option<MainCtx>) -> Self {
        Self {
            ctx,
            items: Vec::new(),
            ctx_changed_count: 0,
        }
    }

    /// Sets the `MainCtx` property (`setCtx`), incrementing the `ctxChanged` notification counter
    /// if the context changed. Returns `true` when `ctxChanged` was emitted.
    pub fn set_ctx(&mut self, ctx: Option<MainCtx>) -> bool {
        if self.ctx == ctx {
            return false;
        }
        self.ctx = ctx;
        self.ctx_changed_count = self.ctx_changed_count.saturating_add(1);
        true
    }

    /// Returns the bound `MainCtx` (`getCtx`).
    pub fn get_ctx(&self) -> Option<&MainCtx> {
        self.ctx.as_ref()
    }

    /// Returns how many times `ctxChanged` has fired.
    pub const fn ctx_changed_count(&self) -> u64 {
        self.ctx_changed_count
    }

    /// Replaces the model's source entries.
    pub fn set_items(&mut self, items: Vec<NetworkSourceItem>) {
        self.items = items;
    }

    /// Appends a network source entry to the model.
    pub fn push_item(&mut self, item: NetworkSourceItem) {
        self.items.push(item);
    }

    /// Clears all entries in the model.
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Returns the number of rows currently held by the model.
    pub fn row_count(&self) -> usize {
        self.items.len()
    }

    /// Returns the entry at `row`, if within bounds.
    pub fn item_at(&self, row: usize) -> Option<&NetworkSourceItem> {
        self.items.get(row)
    }

    /// Returns the `VlcValue` (`QVariant` equivalent) for `index` and `role`,
    /// mirroring `NetworkSourcesModel::data(const QModelIndex&, int role) const`.
    pub fn data(&self, index: &ModelIndex, role: i32) -> VlcResult<VlcValue> {
        if !index.is_valid() || index.column != 0 {
            return Ok(VlcValue::Void);
        }
        let Some(item) = self.items.get(index.row) else {
            return Ok(VlcValue::Void);
        };
        let Some(parsed_role) = Role::from_i32(role) else {
            return Err(VlcError::InvalidArg(format!("unknown NetworkSourcesModel role: {role}")));
        };

        let val = match parsed_role {
            Role::SourceName => VlcValue::String(item.name.clone()),
            Role::SourceLongName => VlcValue::String(item.long_name.clone()),
            Role::SourceType => VlcValue::Int(item.item_type as i32 as i64),
            Role::SourceArtwork => match &item.artwork {
                Some(art) => VlcValue::String(art.clone()),
                None => VlcValue::Void,
            },
        };
        Ok(val)
    }

    /// Returns the mapping from role integer IDs to QML role names,
    /// mirroring `NetworkSourcesModel::roleNames() const`.
    pub fn role_names(&self) -> HashMap<i32, String> {
        Role::ALL
            .iter()
            .map(|&role| (role as i32, role.role_name().to_string()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_and_item_type_discriminants_match_qt_header() {
        assert_eq!(Role::SourceName as i32, QT_USER_ROLE + 1);
        assert_eq!(Role::SourceLongName as i32, QT_USER_ROLE + 2);
        assert_eq!(Role::SourceType as i32, QT_USER_ROLE + 3);
        assert_eq!(Role::SourceArtwork as i32, QT_USER_ROLE + 4);
        assert_eq!(Role::from_i32(257), Some(Role::SourceName));
        assert_eq!(Role::from_i32(999), None);

        assert_eq!(ItemType::TypeDummy as i32, -1);
        assert_eq!(ItemType::TypeSource as i32, 0);
        assert_eq!(ItemType::from_i32(-1), Some(ItemType::TypeDummy));
        assert_eq!(ItemType::from_i32(0), Some(ItemType::TypeSource));
        assert_eq!(ItemType::from_i32(1), None);
    }

    #[test]
    fn role_names_contains_all_declared_roles() {
        let model = NetworkSourcesModel::new();
        let names = model.role_names();
        assert_eq!(names.len(), 4);
        assert_eq!(names.get(&(Role::SourceName as i32)).map(String::as_str), Some("name"));
        assert_eq!(
            names.get(&(Role::SourceLongName as i32)).map(String::as_str),
            Some("long_name")
        );
        assert_eq!(names.get(&(Role::SourceType as i32)).map(String::as_str), Some("type"));
        assert_eq!(
            names.get(&(Role::SourceArtwork as i32)).map(String::as_str),
            Some("artwork")
        );
    }

    #[test]
    fn ctx_property_tracks_changes_without_redundant_signals() {
        let mut model = NetworkSourcesModel::new();
        assert!(model.get_ctx().is_none());
        assert_eq!(model.ctx_changed_count(), 0);

        let ctx = MainCtx::new(1, "qt");
        assert!(model.set_ctx(Some(ctx.clone())));
        assert_eq!(model.ctx_changed_count(), 1);
        assert_eq!(model.get_ctx(), Some(&ctx));

        // Setting the exact same context must not emit ctxChanged again.
        assert!(!model.set_ctx(Some(ctx)));
        assert_eq!(model.ctx_changed_count(), 1);

        assert!(model.set_ctx(None));
        assert_eq!(model.ctx_changed_count(), 2);
        assert!(model.get_ctx().is_none());
    }

    #[test]
    fn data_lookup_handles_sources_dummy_and_invalid_inputs() {
        let mut model = NetworkSourcesModel::new();
        model.push_item(NetworkSourceItem::dummy("Add a service"));
        model.push_item(NetworkSourceItem::source(
            "smb",
            "Windows network",
            Some("qrc:/smb.svg".to_string()),
        ));

        assert_eq!(model.row_count(), 2);

        let idx0 = ModelIndex::new(0, 0);
        assert_eq!(
            model.data(&idx0, Role::SourceType as i32),
            Ok(VlcValue::Int(-1))
        );
        assert_eq!(
            model.data(&idx0, Role::SourceLongName as i32),
            Ok(VlcValue::String("Add a service".to_string()))
        );
        assert_eq!(
            model.data(&idx0, Role::SourceArtwork as i32),
            Ok(VlcValue::Void)
        );

        let idx1 = ModelIndex::new(1, 0);
        assert_eq!(
            model.data(&idx1, Role::SourceName as i32),
            Ok(VlcValue::String("smb".to_string()))
        );
        assert_eq!(
            model.data(&idx1, Role::SourceType as i32),
            Ok(VlcValue::Int(0))
        );
        assert_eq!(
            model.data(&idx1, Role::SourceArtwork as i32),
            Ok(VlcValue::String("qrc:/smb.svg".to_string()))
        );

        assert_eq!(
            model.data(&ModelIndex::invalid(), Role::SourceName as i32),
            Ok(VlcValue::Void)
        );
        assert_eq!(
            model.data(&ModelIndex::new(99, 0), Role::SourceName as i32),
            Ok(VlcValue::Void)
        );
        assert!(matches!(
            model.data(&idx1, 12345),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
