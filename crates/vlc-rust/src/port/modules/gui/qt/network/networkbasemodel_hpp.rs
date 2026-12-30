//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/network/networkbasemodel.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/network/networkbasemodel.hpp`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with LGPL-2.1-or-later workspace provenance)
//!
//! Provides the base Qt item-model role definitions, network item type
//! classification (mirroring `input_item_type_e`), item data struct, and
//! role/fallback lookup helpers for network media source models.

#[allow(unused_imports)]
use crate::prelude::*;
use std::collections::HashMap;
use std::fmt;

/// Base value for Qt user-defined item data roles (`Qt::UserRole == 0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Item data roles exposed by [`NetworkBaseModel`] (`NetworkBaseModel::Role`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum Role {
    /// Display name (`NETWORK_BASE_NAME = Qt::UserRole + 1`).
    NetworkBaseName = QT_USER_ROLE + 1,
    /// Primary MRL / URL (`NETWORK_BASE_MRL`).
    NetworkBaseMrl = QT_USER_ROLE + 2,
    /// Item type discriminant (`NETWORK_BASE_TYPE`).
    NetworkBaseType = QT_USER_ROLE + 3,
    /// Transport protocol string (`NETWORK_BASE_PROTOCOL`).
    NetworkBaseProtocol = QT_USER_ROLE + 4,
    /// Artwork URI (`NETWORK_BASE_ARTWORK`).
    NetworkBaseArtwork = QT_USER_ROLE + 5,
    /// Fallback artwork URI derived from [`ItemType`] (`NETWORK_BASE_ARTWORK_FALLBACK`).
    NetworkBaseArtworkFallback = QT_USER_ROLE + 6,
    /// Sentinel upper bound (`NETWORK_BASE_MAX`).
    NetworkBaseMax = QT_USER_ROLE + 7,
}

impl Role {
    /// Converts a raw integer role ID into a [`Role`], returning `None` if out of range.
    pub const fn from_i32(value: i32) -> Option<Self> {
        const NAME: i32 = Role::NetworkBaseName as i32;
        const MRL: i32 = Role::NetworkBaseMrl as i32;
        const TYPE: i32 = Role::NetworkBaseType as i32;
        const PROTOCOL: i32 = Role::NetworkBaseProtocol as i32;
        const ARTWORK: i32 = Role::NetworkBaseArtwork as i32;
        const ARTWORK_FALLBACK: i32 = Role::NetworkBaseArtworkFallback as i32;
        const MAX: i32 = Role::NetworkBaseMax as i32;

        match value {
            NAME => Some(Self::NetworkBaseName),
            MRL => Some(Self::NetworkBaseMrl),
            TYPE => Some(Self::NetworkBaseType),
            PROTOCOL => Some(Self::NetworkBaseProtocol),
            ARTWORK => Some(Self::NetworkBaseArtwork),
            ARTWORK_FALLBACK => Some(Self::NetworkBaseArtworkFallback),
            MAX => Some(Self::NetworkBaseMax),
            _ => None,
        }
    }

    /// Returns the raw integer role value.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Returns the QML role name associated with this role, or `None` for the sentinel.
    pub const fn role_name(self) -> Option<&'static str> {
        match self {
            Self::NetworkBaseName => Some("name"),
            Self::NetworkBaseMrl => Some("mrl"),
            Self::NetworkBaseType => Some("type"),
            Self::NetworkBaseProtocol => Some("protocol"),
            Self::NetworkBaseArtwork => Some("artwork"),
            Self::NetworkBaseArtworkFallback => Some("artworkFallback"),
            Self::NetworkBaseMax => None,
        }
    }
}

impl TryFrom<i32> for Role {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        Self::from_i32(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown NetworkBaseModel role: {value}")))
    }
}

impl From<Role> for i32 {
    fn from(role: Role) -> Self {
        role as i32
    }
}

/// Qt-exposed item type enumeration mirroring `input_item_type_e` (`NetworkBaseModel::ItemType`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum ItemType {
    /// Unknown item type (`ITEM_TYPE_UNKNOWN`).
    #[default]
    TypeUnknown = 0,
    /// Regular file (`ITEM_TYPE_FILE`).
    TypeFile = 1,
    /// Directory / folder (`ITEM_TYPE_DIRECTORY`).
    TypeDirectory = 2,
    /// Optical disc (`ITEM_TYPE_DISC`).
    TypeDisc = 3,
    /// Capture / tuner card (`ITEM_TYPE_CARD`).
    TypeCard = 4,
    /// Network or live stream (`ITEM_TYPE_STREAM`).
    TypeStream = 5,
    /// Playlist container (`ITEM_TYPE_PLAYLIST`).
    TypePlaylist = 6,
    /// Tree node (`ITEM_TYPE_NODE`).
    TypeNode = 7,
}

impl ItemType {
    /// Converts an `input_item_type_e` integer value into [`ItemType`].
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::TypeUnknown),
            1 => Some(Self::TypeFile),
            2 => Some(Self::TypeDirectory),
            3 => Some(Self::TypeDisc),
            4 => Some(Self::TypeCard),
            5 => Some(Self::TypeStream),
            6 => Some(Self::TypePlaylist),
            7 => Some(Self::TypeNode),
            _ => None,
        }
    }

    /// Returns the underlying integer value matching `input_item_type_e`.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Returns the default QRC SVG artwork resource path for this item type.
    pub const fn artwork_fallback(self) -> &'static str {
        match self {
            Self::TypeDisc => "qrc:///sd/disc.svg",
            Self::TypeCard => "qrc:///sd/capture-card.svg",
            Self::TypeStream => "qrc:///sd/stream.svg",
            Self::TypePlaylist => "qrc:///sd/playlist.svg",
            Self::TypeFile => "qrc:///sd/file.svg",
            Self::TypeUnknown | Self::TypeDirectory | Self::TypeNode => "qrc:///sd/directory.svg",
        }
    }
}

impl TryFrom<i32> for ItemType {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        Self::from_i32(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown NetworkBaseModel item type: {value}")))
    }
}

impl From<ItemType> for i32 {
    fn from(item_type: ItemType) -> Self {
        item_type as i32
    }
}

impl fmt::Display for ItemType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::TypeUnknown => "unknown",
            Self::TypeFile => "file",
            Self::TypeDirectory => "directory",
            Self::TypeDisc => "disc",
            Self::TypeCard => "card",
            Self::TypeStream => "stream",
            Self::TypePlaylist => "playlist",
            Self::TypeNode => "node",
        };
        f.write_str(label)
    }
}

/// Data record for an entry managed by [`NetworkBaseModel`] (`struct NetworkBaseItem`).
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct NetworkBaseItem {
    /// Human-readable item name (`QString name`).
    pub name: String,
    /// Primary MRL / URL (`QUrl mainMrl`).
    pub main_mrl: String,
    /// Network protocol identifier such as `"smb"`, `"ftp"`, or `"http"` (`QString protocol`).
    pub protocol: String,
    /// Item classification (`NetworkBaseModel::ItemType type`).
    pub item_type: ItemType,
    /// Explicit artwork URI if available (`QString artwork`).
    pub artwork: String,
}

impl NetworkBaseItem {
    /// Creates a new [`NetworkBaseItem`] with all fields specified.
    pub fn new(
        name: impl Into<String>,
        main_mrl: impl Into<String>,
        protocol: impl Into<String>,
        item_type: ItemType,
        artwork: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            main_mrl: main_mrl.into(),
            protocol: protocol.into(),
            item_type,
            artwork: artwork.into(),
        }
    }
}

/// Base model providing common role mappings, fallback artwork resolution, and
/// item data extraction for VLC's Qt network models (`class NetworkBaseModel`).
#[derive(Debug, Clone, Default)]
pub struct NetworkBaseModel;

impl NetworkBaseModel {
    /// Constructs a new [`NetworkBaseModel`].
    pub const fn new() -> Self {
        Self
    }

    /// Returns the mapping from role IDs to QML role names (`roleNames()`).
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        let mut roles = HashMap::with_capacity(6);
        roles.insert(Role::NetworkBaseName.as_i32(), "name");
        roles.insert(Role::NetworkBaseMrl.as_i32(), "mrl");
        roles.insert(Role::NetworkBaseType.as_i32(), "type");
        roles.insert(Role::NetworkBaseProtocol.as_i32(), "protocol");
        roles.insert(Role::NetworkBaseArtwork.as_i32(), "artwork");
        roles.insert(Role::NetworkBaseArtworkFallback.as_i32(), "artworkFallback");
        roles
    }

    /// Returns the fallback artwork QRC URI for `item_type` (`artworkFallbackForType()`).
    pub const fn artwork_fallback_for_type(&self, item_type: ItemType) -> &'static str {
        item_type.artwork_fallback()
    }

    /// Extracts the role value for `item` as a [`VlcValue`] (`basedata()`).
    ///
    /// Returns `None` for unrecognized roles (matching a default-constructed `QVariant{}`).
    pub fn basedata(&self, item: &NetworkBaseItem, role: i32) -> Option<VlcValue> {
        match Role::from_i32(role)? {
            Role::NetworkBaseName => Some(VlcValue::String(item.name.trim().to_owned())),
            Role::NetworkBaseMrl => Some(VlcValue::String(item.main_mrl.clone())),
            Role::NetworkBaseType => Some(VlcValue::Int(i64::from(item.item_type.as_i32()))),
            Role::NetworkBaseProtocol => Some(VlcValue::String(item.protocol.clone())),
            Role::NetworkBaseArtwork => Some(VlcValue::String(item.artwork.clone())),
            Role::NetworkBaseArtworkFallback => Some(VlcValue::String(
                self.artwork_fallback_for_type(item.item_type).to_owned(),
            )),
            Role::NetworkBaseMax => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_values_and_names_match_upstream() {
        let model = NetworkBaseModel::new();
        let names = model.role_names();

        assert_eq!(Role::NetworkBaseName.as_i32(), QT_USER_ROLE + 1);
        assert_eq!(Role::NetworkBaseMax.as_i32(), QT_USER_ROLE + 7);
        assert_eq!(names.len(), 6);
        assert_eq!(names.get(&Role::NetworkBaseName.as_i32()), Some(&"name"));
        assert_eq!(names.get(&Role::NetworkBaseMrl.as_i32()), Some(&"mrl"));
        assert_eq!(names.get(&Role::NetworkBaseType.as_i32()), Some(&"type"));
        assert_eq!(
            names.get(&Role::NetworkBaseProtocol.as_i32()),
            Some(&"protocol")
        );
        assert_eq!(
            names.get(&Role::NetworkBaseArtwork.as_i32()),
            Some(&"artwork")
        );
        assert_eq!(
            names.get(&Role::NetworkBaseArtworkFallback.as_i32()),
            Some(&"artworkFallback")
        );
        assert_eq!(Role::NetworkBaseMax.role_name(), None);
        assert!(Role::try_from(-1).is_err());
    }

    #[test]
    fn item_type_roundtrip_and_fallback_artwork() {
        let model = NetworkBaseModel::new();

        for raw in 0..=7 {
            let parsed = ItemType::try_from(raw).expect("valid input_item_type_e value");
            assert_eq!(parsed.as_i32(), raw);
        }
        assert!(ItemType::try_from(8).is_err());

        assert_eq!(
            model.artwork_fallback_for_type(ItemType::TypeDisc),
            "qrc:///sd/disc.svg"
        );
        assert_eq!(
            model.artwork_fallback_for_type(ItemType::TypeCard),
            "qrc:///sd/capture-card.svg"
        );
        assert_eq!(
            model.artwork_fallback_for_type(ItemType::TypeStream),
            "qrc:///sd/stream.svg"
        );
        assert_eq!(
            model.artwork_fallback_for_type(ItemType::TypePlaylist),
            "qrc:///sd/playlist.svg"
        );
        assert_eq!(
            model.artwork_fallback_for_type(ItemType::TypeFile),
            "qrc:///sd/file.svg"
        );
        assert_eq!(
            model.artwork_fallback_for_type(ItemType::TypeDirectory),
            "qrc:///sd/directory.svg"
        );
        assert_eq!(
            model.artwork_fallback_for_type(ItemType::TypeNode),
            "qrc:///sd/directory.svg"
        );
        assert_eq!(
            model.artwork_fallback_for_type(ItemType::TypeUnknown),
            "qrc:///sd/directory.svg"
        );
    }

    #[test]
    fn basedata_extracts_trimmed_name_and_all_roles() {
        let model = NetworkBaseModel::new();
        let item = NetworkBaseItem::new(
            "  Media Server  ",
            "smb://nas.local/media",
            "smb",
            ItemType::TypeDirectory,
            "https://nas.local/icon.png",
        );

        assert_eq!(
            model.basedata(&item, Role::NetworkBaseName.as_i32()),
            Some(VlcValue::String("Media Server".to_owned()))
        );
        assert_eq!(
            model.basedata(&item, Role::NetworkBaseMrl.as_i32()),
            Some(VlcValue::String("smb://nas.local/media".to_owned()))
        );
        assert_eq!(
            model.basedata(&item, Role::NetworkBaseType.as_i32()),
            Some(VlcValue::Int(ItemType::TypeDirectory.as_i32() as i64))
        );
        assert_eq!(
            model.basedata(&item, Role::NetworkBaseProtocol.as_i32()),
            Some(VlcValue::String("smb".to_owned()))
        );
        assert_eq!(
            model.basedata(&item, Role::NetworkBaseArtwork.as_i32()),
            Some(VlcValue::String("https://nas.local/icon.png".to_owned()))
        );
        assert_eq!(
            model.basedata(&item, Role::NetworkBaseArtworkFallback.as_i32()),
            Some(VlcValue::String("qrc:///sd/directory.svg".to_owned()))
        );
        assert_eq!(model.basedata(&item, Role::NetworkBaseMax.as_i32()), None);
        assert_eq!(model.basedata(&item, 0), None);
    }
}
