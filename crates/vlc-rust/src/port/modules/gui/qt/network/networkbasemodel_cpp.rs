//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/network/networkbasemodel.cpp`
//! (with associated declarations from `modules/gui/qt/network/networkbasemodel.hpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2019 VLC authors and VideoLAN.
//! Licensed under the GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option)
//! any later version (GPL-2.0-or-later).

use std::collections::HashMap;

#[allow(unused_imports)]
use crate::prelude::*;

/// Base Qt item data role offset (`Qt::UserRole == 0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Data roles exposed by `NetworkBaseModel` (`NetworkBaseModel::Role`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum Role {
    /// Trimmed display name (`NETWORK_BASE_NAME`).
    Name = QT_USER_ROLE + 1,
    /// Primary MRL (`NETWORK_BASE_MRL`).
    Mrl = QT_USER_ROLE + 2,
    /// Item classification (`NETWORK_BASE_TYPE`).
    Type = QT_USER_ROLE + 3,
    /// Transport/discovery protocol (`NETWORK_BASE_PROTOCOL`).
    Protocol = QT_USER_ROLE + 4,
    /// Explicit artwork URI/path (`NETWORK_BASE_ARTWORK`).
    Artwork = QT_USER_ROLE + 5,
    /// Fallback SVG resource for `Type` (`NETWORK_BASE_ARTWORK_FALLBACK`).
    ArtworkFallback = QT_USER_ROLE + 6,
    /// Sentinel upper bound (`NETWORK_BASE_MAX`).
    Max = QT_USER_ROLE + 7,
}

impl Role {
    /// Converts a raw integer role identifier into a typed `Role`.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            x if x == Self::Name as i32 => Some(Self::Name),
            x if x == Self::Mrl as i32 => Some(Self::Mrl),
            x if x == Self::Type as i32 => Some(Self::Type),
            x if x == Self::Protocol as i32 => Some(Self::Protocol),
            x if x == Self::Artwork as i32 => Some(Self::Artwork),
            x if x == Self::ArtworkFallback as i32 => Some(Self::ArtworkFallback),
            x if x == Self::Max as i32 => Some(Self::Max),
            _ => None,
        }
    }

    /// Returns the QML role name string for data roles, or `None` for `Role::Max`.
    pub const fn qml_name(self) -> Option<&'static str> {
        match self {
            Self::Name => Some("name"),
            Self::Mrl => Some("mrl"),
            Self::Type => Some("type"),
            Self::Protocol => Some("protocol"),
            Self::Artwork => Some("artwork"),
            Self::ArtworkFallback => Some("artworkFallback"),
            Self::Max => None,
        }
    }
}

impl TryFrom<i32> for Role {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        Self::from_i32(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown NetworkBaseModel role: {value}")))
    }
}

/// Qt-exposed mirror of `input_item_type_e` (`NetworkBaseModel::ItemType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(i32)]
pub enum ItemType {
    /// `ITEM_TYPE_UNKNOWN` (0).
    #[default]
    Unknown = 0,
    /// `ITEM_TYPE_FILE`.
    File = 1,
    /// `ITEM_TYPE_DIRECTORY`.
    Directory = 2,
    /// `ITEM_TYPE_DISC`.
    Disc = 3,
    /// `ITEM_TYPE_CARD`.
    Card = 4,
    /// `ITEM_TYPE_STREAM`.
    Stream = 5,
    /// `ITEM_TYPE_PLAYLIST`.
    Playlist = 6,
    /// `ITEM_TYPE_NODE`.
    Node = 7,
}

impl ItemType {
    /// Converts a raw `i32` enum discriminant into `ItemType`.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Unknown),
            1 => Some(Self::File),
            2 => Some(Self::Directory),
            3 => Some(Self::Disc),
            4 => Some(Self::Card),
            5 => Some(Self::Stream),
            6 => Some(Self::Playlist),
            7 => Some(Self::Node),
            _ => None,
        }
    }
}

impl TryFrom<i32> for ItemType {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        Self::from_i32(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown ItemType: {value}")))
    }
}

/// Item record backing rows in `NetworkBaseModel` (`struct NetworkBaseItem`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct NetworkBaseItem {
    /// Display name (`name`).
    pub name: String,
    /// Primary media resource locator (`mainMrl`).
    pub main_mrl: String,
    /// Network or discovery protocol (`protocol`).
    pub protocol: String,
    /// Input item classification (`type`).
    pub item_type: ItemType,
    /// Artwork URI/path (`artwork`).
    pub artwork: String,
}

/// Typed `QVariant`-equivalent value returned by `NetworkBaseModel::basedata`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum NetworkBaseValue {
    /// Default-constructed empty `QVariant{}`.
    #[default]
    Empty,
    /// String value (`name`, `protocol`, `artwork`, `artworkFallback`).
    String(String),
    /// MRL/URL value (`mainMrl`).
    Mrl(String),
    /// Enumerated item type (`type`).
    ItemType(ItemType),
}

impl NetworkBaseValue {
    /// Returns `true` if this value represents an empty variant (`QVariant{}`).
    pub fn is_empty(&self) -> bool {
        matches!(self, Self::Empty)
    }

    /// Converts this value into a core `crate::prelude::VlcValue`.
    pub fn to_vlc_value(&self) -> VlcValue {
        match self {
            Self::Empty => VlcValue::Void,
            Self::String(s) | Self::Mrl(s) => VlcValue::String(s.clone()),
            Self::ItemType(t) => VlcValue::Int(*t as i64),
        }
    }
}

/// Base model helpers for Qt network browsing models (`class NetworkBaseModel`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct NetworkBaseModel;

impl NetworkBaseModel {
    /// Creates a new `NetworkBaseModel` instance.
    pub const fn new() -> Self {
        Self
    }

    /// Extracts role data for a [`NetworkBaseItem`] (`NetworkBaseModel::basedata`).
    ///
    /// Mirrors upstream behavior:
    /// - `Role::Name` trims leading and trailing whitespace (`QString::trimmed()`).
    /// - `Role::ArtworkFallback` delegates to [`Self::artwork_fallback_for_type`].
    /// - Unrecognized roles (including `Role::Max`) yield [`NetworkBaseValue::Empty`].
    pub fn basedata(&self, item: &NetworkBaseItem, role: i32) -> NetworkBaseValue {
        match Role::from_i32(role) {
            Some(Role::Name) => NetworkBaseValue::String(item.name.trim().to_string()),
            Some(Role::Mrl) => NetworkBaseValue::Mrl(item.main_mrl.clone()),
            Some(Role::Type) => NetworkBaseValue::ItemType(item.item_type),
            Some(Role::Protocol) => NetworkBaseValue::String(item.protocol.clone()),
            Some(Role::Artwork) => NetworkBaseValue::String(item.artwork.clone()),
            Some(Role::ArtworkFallback) => {
                NetworkBaseValue::String(self.artwork_fallback_for_type(item.item_type).to_string())
            }
            Some(Role::Max) | None => NetworkBaseValue::Empty,
        }
    }

    /// Returns the fallback `qrc:///sd/*.svg` icon path for `item_type`
    /// (`NetworkBaseModel::artworkFallbackForType`).
    pub const fn artwork_fallback_for_type(&self, item_type: ItemType) -> &'static str {
        match item_type {
            ItemType::Disc => "qrc:///sd/disc.svg",
            ItemType::Card => "qrc:///sd/capture-card.svg",
            ItemType::Stream => "qrc:///sd/stream.svg",
            ItemType::Playlist => "qrc:///sd/playlist.svg",
            ItemType::File => "qrc:///sd/file.svg",
            ItemType::Unknown | ItemType::Directory | ItemType::Node => "qrc:///sd/directory.svg",
        }
    }

    /// Returns the Qt role-ID-to-name mapping (`NetworkBaseModel::roleNames`).
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        let mut roles = HashMap::with_capacity(6);
        roles.insert(Role::Name as i32, "name");
        roles.insert(Role::Mrl as i32, "mrl");
        roles.insert(Role::Type as i32, "type");
        roles.insert(Role::Protocol as i32, "protocol");
        roles.insert(Role::Artwork as i32, "artwork");
        roles.insert(Role::ArtworkFallback as i32, "artworkFallback");
        roles
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_names_match_upstream_mappings() {
        let model = NetworkBaseModel::new();
        let roles = model.role_names();
        assert_eq!(roles.len(), 6);
        assert_eq!(roles.get(&(Role::Name as i32)), Some(&"name"));
        assert_eq!(roles.get(&(Role::Mrl as i32)), Some(&"mrl"));
        assert_eq!(roles.get(&(Role::Type as i32)), Some(&"type"));
        assert_eq!(roles.get(&(Role::Protocol as i32)), Some(&"protocol"));
        assert_eq!(roles.get(&(Role::Artwork as i32)), Some(&"artwork"));
        assert_eq!(
            roles.get(&(Role::ArtworkFallback as i32)),
            Some(&"artworkFallback")
        );
        assert_eq!(Role::Name as i32, QT_USER_ROLE + 1);
        assert_eq!(Role::Max as i32, QT_USER_ROLE + 7);
    }

    #[test]
    fn artwork_fallback_for_every_item_type() {
        let model = NetworkBaseModel::new();
        assert_eq!(
            model.artwork_fallback_for_type(ItemType::Disc),
            "qrc:///sd/disc.svg"
        );
        assert_eq!(
            model.artwork_fallback_for_type(ItemType::Card),
            "qrc:///sd/capture-card.svg"
        );
        assert_eq!(
            model.artwork_fallback_for_type(ItemType::Stream),
            "qrc:///sd/stream.svg"
        );
        assert_eq!(
            model.artwork_fallback_for_type(ItemType::Playlist),
            "qrc:///sd/playlist.svg"
        );
        assert_eq!(
            model.artwork_fallback_for_type(ItemType::File),
            "qrc:///sd/file.svg"
        );
        assert_eq!(
            model.artwork_fallback_for_type(ItemType::Unknown),
            "qrc:///sd/directory.svg"
        );
        assert_eq!(
            model.artwork_fallback_for_type(ItemType::Directory),
            "qrc:///sd/directory.svg"
        );
        assert_eq!(
            model.artwork_fallback_for_type(ItemType::Node),
            "qrc:///sd/directory.svg"
        );
    }

    #[test]
    fn basedata_returns_trimmed_name_and_all_roles() {
        let model = NetworkBaseModel::new();
        let item = NetworkBaseItem {
            name: "  NAS Media Share \t\n".to_string(),
            main_mrl: "smb://nas.local/media".to_string(),
            protocol: "smb".to_string(),
            item_type: ItemType::Stream,
            artwork: "https://nas.local/thumb.png".to_string(),
        };

        assert_eq!(
            model.basedata(&item, Role::Name as i32),
            NetworkBaseValue::String("NAS Media Share".to_string())
        );
        assert_eq!(
            model.basedata(&item, Role::Mrl as i32),
            NetworkBaseValue::Mrl("smb://nas.local/media".to_string())
        );
        assert_eq!(
            model.basedata(&item, Role::Type as i32),
            NetworkBaseValue::ItemType(ItemType::Stream)
        );
        assert_eq!(
            model.basedata(&item, Role::Protocol as i32),
            NetworkBaseValue::String("smb".to_string())
        );
        assert_eq!(
            model.basedata(&item, Role::Artwork as i32),
            NetworkBaseValue::String("https://nas.local/thumb.png".to_string())
        );
        assert_eq!(
            model.basedata(&item, Role::ArtworkFallback as i32),
            NetworkBaseValue::String("qrc:///sd/stream.svg".to_string())
        );
        assert_eq!(model.basedata(&item, Role::Max as i32), NetworkBaseValue::Empty);
        assert_eq!(model.basedata(&item, -1), NetworkBaseValue::Empty);
    }

    #[test]
    fn try_from_and_vlc_value_conversions() {
        assert_eq!(Role::try_from(QT_USER_ROLE + 1), Ok(Role::Name));
        assert!(Role::try_from(0).is_err());
        assert_eq!(ItemType::try_from(5), Ok(ItemType::Stream));
        assert!(ItemType::try_from(99).is_err());

        assert_eq!(NetworkBaseValue::Empty.to_vlc_value(), VlcValue::Void);
        assert_eq!(
            NetworkBaseValue::ItemType(ItemType::Playlist).to_vlc_value(),
            VlcValue::Int(6)
        );
    }
}
