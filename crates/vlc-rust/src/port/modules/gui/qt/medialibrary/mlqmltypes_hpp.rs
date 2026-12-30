//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlqmltypes.hpp`
//! (with `vlc_ml_parent_type` from `include/vlc_media_library.h`).
//!
//! Upstream copyright & license provenance:
//! - `modules/gui/qt/medialibrary/mlqmltypes.hpp`:
//!   Copyright (C) 2019 VLC authors and VideoLAN
//!   Licensed under the GNU General Public License as published by the
//!   Free Software Foundation; either version 2 of the License, or (at your
//!   option) any later version (GPL-2.0-or-later).
//! - `include/vlc_media_library.h` (`enum vlc_ml_parent_type`):
//!   Copyright (C) 2008-2010 the VideoLAN Team and AUTHORS
//!   Licensed under the GNU Lesser General Public License as published by the
//!   Free Software Foundation; either version 2.1 of the License, or (at your
//!   option) any later version (LGPL-2.1-or-later).

use std::cmp::Ordering;
use std::collections::hash_map::DefaultHasher;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::str::FromStr;

use crate::prelude::*;

/// Sentinel identifier representing an invalid media library item ID
/// (`INVALID_MLITEMID_ID` in `mlqmltypes.hpp`).
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Parent entity category for a media library item (`enum vlc_ml_parent_type`
/// from `include/vlc_media_library.h`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum VlcMlParentType {
    #[default]
    Unknown = 0,
    Album = 1,
    Artist = 2,
    Show = 3,
    Genre = 4,
    Group = 5,
    Folder = 6,
    Playlist = 7,
}

/// C-style alias matching `vlc_ml_parent_type`.
pub type vlc_ml_parent_type = VlcMlParentType;

pub const VLC_ML_PARENT_UNKNOWN: VlcMlParentType = VlcMlParentType::Unknown;
pub const VLC_ML_PARENT_ALBUM: VlcMlParentType = VlcMlParentType::Album;
pub const VLC_ML_PARENT_ARTIST: VlcMlParentType = VlcMlParentType::Artist;
pub const VLC_ML_PARENT_SHOW: VlcMlParentType = VlcMlParentType::Show;
pub const VLC_ML_PARENT_GENRE: VlcMlParentType = VlcMlParentType::Genre;
pub const VLC_ML_PARENT_GROUP: VlcMlParentType = VlcMlParentType::Group;
pub const VLC_ML_PARENT_FOLDER: VlcMlParentType = VlcMlParentType::Folder;
pub const VLC_ML_PARENT_PLAYLIST: VlcMlParentType = VlcMlParentType::Playlist;

/// Mapping table mirroring `ml_parent_map` in `mlqmltypes.hpp`.
pub const ML_PARENT_MAP: [(&str, VlcMlParentType); 7] = [
    ("VLC_ML_PARENT_ALBUM", VlcMlParentType::Album),
    ("VLC_ML_PARENT_ARTIST", VlcMlParentType::Artist),
    ("VLC_ML_PARENT_SHOW", VlcMlParentType::Show),
    ("VLC_ML_PARENT_GENRE", VlcMlParentType::Genre),
    ("VLC_ML_PARENT_GROUP", VlcMlParentType::Group),
    ("VLC_ML_PARENT_FOLDER", VlcMlParentType::Folder),
    ("VLC_ML_PARENT_PLAYLIST", VlcMlParentType::Playlist),
];

impl VlcMlParentType {
    /// Returns the serialized string prefix used by `MLItemId::toString()`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Album => "VLC_ML_PARENT_ALBUM",
            Self::Artist => "VLC_ML_PARENT_ARTIST",
            Self::Show => "VLC_ML_PARENT_SHOW",
            Self::Genre => "VLC_ML_PARENT_GENRE",
            Self::Group => "VLC_ML_PARENT_GROUP",
            Self::Folder => "VLC_ML_PARENT_FOLDER",
            Self::Playlist => "VLC_ML_PARENT_PLAYLIST",
            Self::Unknown => "UNKNOWN",
        }
    }

    /// Looks up a `VlcMlParentType` from its serialized prefix (`ml_parent_map`),
    /// defaulting to `VlcMlParentType::Unknown` for unrecognized values.
    pub fn from_prefix(s: &str) -> Self {
        match s {
            "VLC_ML_PARENT_ALBUM" => Self::Album,
            "VLC_ML_PARENT_ARTIST" => Self::Artist,
            "VLC_ML_PARENT_SHOW" => Self::Show,
            "VLC_ML_PARENT_GENRE" => Self::Genre,
            "VLC_ML_PARENT_GROUP" => Self::Group,
            "VLC_ML_PARENT_FOLDER" => Self::Folder,
            "VLC_ML_PARENT_PLAYLIST" => Self::Playlist,
            _ => Self::Unknown,
        }
    }
}

impl fmt::Display for VlcMlParentType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Looks up a `VlcMlParentType` by name in `ml_parent_map`, returning
/// `VlcMlParentType::Unknown` if not found.
pub fn ml_parent_from_str(s: &str) -> VlcMlParentType {
    VlcMlParentType::from_prefix(s)
}

/// Composite media library item identifier (`MLItemId` in `mlqmltypes.hpp`).
///
/// Combines a 64-bit numeric media-library ID with a `VlcMlParentType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MLItemId {
    pub id: i64,
    pub parent_type: VlcMlParentType,
}

impl Default for MLItemId {
    fn default() -> Self {
        Self {
            id: INVALID_MLITEMID_ID,
            parent_type: VlcMlParentType::Unknown,
        }
    }
}

impl Ord for MLItemId {
    /// Orders primarily by `id` (matching C++ `MLItemId::operator<`), breaking
    /// ties by `parent_type` so `Ord` stays consistent with `Eq`.
    fn cmp(&self, other: &Self) -> Ordering {
        self.id
            .cmp(&other.id)
            .then_with(|| self.parent_type.cmp(&other.parent_type))
    }
}

impl PartialOrd for MLItemId {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl MLItemId {
    /// Constructs a new `MLItemId` from a numeric ID and parent type.
    pub const fn new(id: i64, parent_type: VlcMlParentType) -> Self {
        Self { id, parent_type }
    }

    /// Returns `true` if `id != INVALID_MLITEMID_ID` (`MLItemId::isValid`).
    pub const fn is_valid(&self) -> bool {
        self.id != INVALID_MLITEMID_ID
    }

    /// Returns `true` if `parent_type != VLC_ML_PARENT_UNKNOWN` (`MLItemId::hasParent`).
    pub const fn has_parent(&self) -> bool {
        !matches!(self.parent_type, VlcMlParentType::Unknown)
    }

    /// Compares strictly by numeric `id`, matching `MLItemId::operator<` in C++.
    pub const fn lt_id(&self, other: &Self) -> bool {
        self.id < other.id
    }

    /// Parses a serialized `"<TYPE> - <ID>"` string into an `MLItemId`
    /// (`MLItemId::fromString`).
    ///
    /// Returns the default invalid `MLItemId` (`id = 0, Unknown`) if the input
    /// does not split into exactly two `-`-delimited segments or if the ID
    /// segment fails to parse as `i64`. Unrecognized type prefixes map to
    /// `VlcMlParentType::Unknown` while preserving the parsed numeric ID.
    pub fn from_string(serialized_id: &str) -> Self {
        serialized_id.parse().unwrap_or_default()
    }

    /// Computes a deterministic hash combining `(seed, self.id, self.parent_type)`,
    /// mirroring `qHash(const MLItemId&, size_t seed)`.
    pub fn q_hash(&self, seed: usize) -> usize {
        let mut hasher = DefaultHasher::new();
        seed.hash(&mut hasher);
        self.hash(&mut hasher);
        hasher.finish() as usize
    }
}

impl fmt::Display for MLItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} - {}", self.parent_type.as_str(), self.id)
    }
}

impl FromStr for MLItemId {
    type Err = VlcError;

    fn from_str(s: &str) -> VlcResult<Self> {
        let mut parts = s.split('-');
        let type_part = parts
            .next()
            .ok_or_else(|| VlcError::InvalidArg("missing parent type".into()))?;
        let id_part = parts
            .next()
            .ok_or_else(|| VlcError::InvalidArg("missing item id".into()))?;
        if parts.next().is_some() {
            return Err(VlcError::InvalidArg(
                "serialized MLItemId contains extra '-' delimiter".into(),
            ));
        }

        let item_id = id_part
            .trim()
            .parse::<i64>()
            .map_err(|_| VlcError::InvalidArg(format!("invalid MLItemId integer: {id_part:?}")))?;

        Ok(Self::new(
            item_id,
            VlcMlParentType::from_prefix(type_part.trim()),
        ))
    }
}

/// Trait equivalent to the polymorphic `MLItem` base interface in `mlqmltypes.hpp`.
pub trait MLItemBase {
    fn get_id(&self) -> MLItemId;
}

/// Base media library item holding an `MLItemId` (`MLItem` in `mlqmltypes.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MLItem {
    id: MLItemId,
}

impl MLItem {
    /// Creates a new `MLItem` wrapping the given `MLItemId`.
    pub const fn new(id: MLItemId) -> Self {
        Self { id }
    }

    /// Returns the item's `MLItemId` (`MLItem::getId`).
    pub const fn get_id(&self) -> MLItemId {
        self.id
    }
}

impl MLItemBase for MLItem {
    fn get_id(&self) -> MLItemId {
        self.id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_validity_and_parent_flags() {
        let default_id = MLItemId::default();
        assert_eq!(default_id.id, INVALID_MLITEMID_ID);
        assert_eq!(default_id.parent_type, VLC_ML_PARENT_UNKNOWN);
        assert!(!default_id.is_valid());
        assert!(!default_id.has_parent());

        let orphan = MLItemId::new(42, VLC_ML_PARENT_UNKNOWN);
        assert!(orphan.is_valid());
        assert!(!orphan.has_parent());

        let album = MLItemId::new(42, VLC_ML_PARENT_ALBUM);
        assert!(album.is_valid());
        assert!(album.has_parent());
    }

    #[test]
    fn string_round_trip_all_parent_types() {
        for &(name, parent_type) in &ML_PARENT_MAP {
            let item = MLItemId::new(12345, parent_type);
            let formatted = item.to_string();
            assert_eq!(formatted, format!("{name} - 12345"));
            assert_eq!(MLItemId::from_string(&formatted), item);
            assert_eq!(formatted.parse::<MLItemId>().unwrap(), item);
        }

        let unknown = MLItemId::new(99, VlcMlParentType::Unknown);
        assert_eq!(unknown.to_string(), "UNKNOWN - 99");
        assert_eq!(MLItemId::from_string("UNKNOWN - 99"), unknown);
    }

    #[test]
    fn from_string_edge_cases() {
        let invalid = MLItemId::default();
        assert_eq!(MLItemId::from_string(""), invalid);
        assert_eq!(MLItemId::from_string("VLC_ML_PARENT_ALBUM"), invalid);
        assert_eq!(MLItemId::from_string("VLC_ML_PARENT_ALBUM - notanint"), invalid);
        assert_eq!(MLItemId::from_string("VLC_ML_PARENT_ALBUM - -5"), invalid);
        assert_eq!(MLItemId::from_string("VLC_ML_PARENT_ALBUM - 1 - 2"), invalid);

        // Unrecognized parent type with valid ID yields Unknown parent + parsed ID.
        assert_eq!(
            MLItemId::from_string("  CUSTOM_TYPE  -  77 "),
            MLItemId::new(77, VlcMlParentType::Unknown)
        );
        assert!("invalid".parse::<MLItemId>().is_err());
    }

    #[test]
    fn ordering_hashing_and_ml_item() {
        let a = MLItemId::new(10, VlcMlParentType::Album);
        let b = MLItemId::new(20, VlcMlParentType::Artist);
        let c = MLItemId::new(10, VlcMlParentType::Artist);

        assert!(a < b);
        assert!(a.lt_id(&b));
        assert!(!a.lt_id(&c));
        assert_ne!(a, c);
        assert_eq!(a.q_hash(0), MLItemId::new(10, VlcMlParentType::Album).q_hash(0));

        let item = MLItem::new(a);
        assert_eq!(item.get_id(), a);
        assert_eq!(MLItemBase::get_id(&item), a);
    }
}
