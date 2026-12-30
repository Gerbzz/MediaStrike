//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/player/control_list_model.hpp`
//! (and corresponding model behavior from `control_list_model.cpp`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/player/control_list_model.hpp`
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later

use std::collections::HashMap;
use std::ops::{BitOr, BitOrAssign};

use crate::prelude::*;

/// Qt `Qt::DisplayRole` numeric value.
pub const QT_DISPLAY_ROLE: i32 = 0;

/// Qt `Qt::EditRole` numeric value.
pub const QT_EDIT_ROLE: i32 = 2;

/// Qt `Qt::UserRole` numeric value (`0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Model data roles exposed by [`ControlListModel`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum Roles {
    /// Control identifier role (`ID_ROLE = Qt::UserRole`).
    IdRole = QT_USER_ROLE,
}

impl Roles {
    /// Numeric value of `ID_ROLE`.
    pub const ID_ROLE: i32 = Self::IdRole as i32;
}

/// Bitmask flags mirroring `Qt::ItemFlags` for list model items.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ItemFlags(pub u32);

impl ItemFlags {
    /// `Qt::NoItemFlags`
    pub const NO_ITEM_FLAGS: Self = Self(0);
    /// `Qt::ItemIsEditable`
    pub const ITEM_IS_EDITABLE: Self = Self(2);
    /// `Qt::ItemNeverHasChildren`
    pub const ITEM_NEVER_HAS_CHILDREN: Self = Self(128);

    /// Returns `true` if all bits of `other` are set in `self`.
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

impl BitOrAssign for ItemFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

/// Lightweight list model index mirroring `QModelIndex`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ModelIndex {
    row: Option<usize>,
}

impl ModelIndex {
    /// Creates an invalid `ModelIndex` (analogous to `QModelIndex()`).
    pub const fn invalid() -> Self {
        Self { row: None }
    }

    /// Creates a valid `ModelIndex` pointing at `row`.
    pub const fn new(row: usize) -> Self {
        Self { row: Some(row) }
    }

    /// Returns `true` if this index points to a valid row.
    pub const fn is_valid(self) -> bool {
        self.row.is_some()
    }

    /// Returns the row index if valid.
    pub const fn row(self) -> Option<usize> {
        self.row
    }
}

/// Player control widget and button identifiers (`ControlListModel::ControlType`).
///
/// Changing the enum order or inserting new IDs before the end breaks persisted
/// user configuration. `Reserved0x*` variants are reserved for future use.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum ControlType {
    PlayButton = 0,
    StopButton,
    OpenButton,
    PreviousButton,
    NextButton,
    SlowerButton,
    FasterButton,
    FullscreenButton,
    ExtendedButton,
    PlaylistButton,
    SnapshotButton,
    RecordButton,
    AtobButton,
    FrameNextButton,
    SkipBackButton,
    SkipFwButton,
    QuitButton,
    RandomButton,
    LoopButton,
    InfoButton,
    LangButton,
    /// Deprecated in upstream VLC.
    MenuButton,
    /// Deprecated in upstream VLC.
    BackButton,
    ChapterPreviousButton,
    ChapterNextButton,
    ButtonMax,
    PlayerSwitchButton,
    ArtworkInfo,
    PlaybackSpeedButton,
    HighResolutionTimeWidget,
    FramePrevButton,
    Reserved0x1F,

    Splitter = 0x20,
    Volume,
    TeletextButtons,
    AspectRatioCombobox,
    DvdMenusButton,
    ReverseButton,
    BookmarkButton,
    RendererButton,
    NavigationButtons,
    ProgramButton,
    NavigationBox,
    VolumeLegacy,
    Reserved0x2C,
    Reserved0x2D,
    Reserved0x2E,
    Reserved0x2F,
    Reserved0x30,
    Reserved0x31,
    Reserved0x32,
    Reserved0x33,
    Reserved0x34,
    Reserved0x35,
    Reserved0x36,
    Reserved0x37,
    Reserved0x38,
    Reserved0x39,
    Reserved0x3A,
    Reserved0x3B,
    Reserved0x3C,
    Reserved0x3D,
    Reserved0x3E,
    Reserved0x3F,

    WidgetSpacer = 0x40,
    WidgetSpacerExtend,
    WidgetMax,
}

const _: () = assert!(ControlType::Reserved0x1F as i32 == 0x1F, "misaligned RESERVED_0X1F");
const _: () = assert!(ControlType::Reserved0x2C as i32 == 0x2C, "misaligned RESERVED_0X2C");
const _: () = assert!(ControlType::Reserved0x3F as i32 == 0x3F, "misaligned RESERVED_0X3F");

impl ControlType {
    /// Converts a raw integer ID into a [`ControlType`], if valid.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0x00 => Some(Self::PlayButton),
            0x01 => Some(Self::StopButton),
            0x02 => Some(Self::OpenButton),
            0x03 => Some(Self::PreviousButton),
            0x04 => Some(Self::NextButton),
            0x05 => Some(Self::SlowerButton),
            0x06 => Some(Self::FasterButton),
            0x07 => Some(Self::FullscreenButton),
            0x08 => Some(Self::ExtendedButton),
            0x09 => Some(Self::PlaylistButton),
            0x0A => Some(Self::SnapshotButton),
            0x0B => Some(Self::RecordButton),
            0x0C => Some(Self::AtobButton),
            0x0D => Some(Self::FrameNextButton),
            0x0E => Some(Self::SkipBackButton),
            0x0F => Some(Self::SkipFwButton),
            0x10 => Some(Self::QuitButton),
            0x11 => Some(Self::RandomButton),
            0x12 => Some(Self::LoopButton),
            0x13 => Some(Self::InfoButton),
            0x14 => Some(Self::LangButton),
            0x15 => Some(Self::MenuButton),
            0x16 => Some(Self::BackButton),
            0x17 => Some(Self::ChapterPreviousButton),
            0x18 => Some(Self::ChapterNextButton),
            0x19 => Some(Self::ButtonMax),
            0x1A => Some(Self::PlayerSwitchButton),
            0x1B => Some(Self::ArtworkInfo),
            0x1C => Some(Self::PlaybackSpeedButton),
            0x1D => Some(Self::HighResolutionTimeWidget),
            0x1E => Some(Self::FramePrevButton),
            0x1F => Some(Self::Reserved0x1F),
            0x20 => Some(Self::Splitter),
            0x21 => Some(Self::Volume),
            0x22 => Some(Self::TeletextButtons),
            0x23 => Some(Self::AspectRatioCombobox),
            0x24 => Some(Self::DvdMenusButton),
            0x25 => Some(Self::ReverseButton),
            0x26 => Some(Self::BookmarkButton),
            0x27 => Some(Self::RendererButton),
            0x28 => Some(Self::NavigationButtons),
            0x29 => Some(Self::ProgramButton),
            0x2A => Some(Self::NavigationBox),
            0x2B => Some(Self::VolumeLegacy),
            0x2C => Some(Self::Reserved0x2C),
            0x2D => Some(Self::Reserved0x2D),
            0x2E => Some(Self::Reserved0x2E),
            0x2F => Some(Self::Reserved0x2F),
            0x30 => Some(Self::Reserved0x30),
            0x31 => Some(Self::Reserved0x31),
            0x32 => Some(Self::Reserved0x32),
            0x33 => Some(Self::Reserved0x33),
            0x34 => Some(Self::Reserved0x34),
            0x35 => Some(Self::Reserved0x35),
            0x36 => Some(Self::Reserved0x36),
            0x37 => Some(Self::Reserved0x37),
            0x38 => Some(Self::Reserved0x38),
            0x39 => Some(Self::Reserved0x39),
            0x3A => Some(Self::Reserved0x3A),
            0x3B => Some(Self::Reserved0x3B),
            0x3C => Some(Self::Reserved0x3C),
            0x3D => Some(Self::Reserved0x3D),
            0x3E => Some(Self::Reserved0x3E),
            0x3F => Some(Self::Reserved0x3F),
            0x40 => Some(Self::WidgetSpacer),
            0x41 => Some(Self::WidgetSpacerExtend),
            0x42 => Some(Self::WidgetMax),
            _ => None,
        }
    }

    /// Returns the integer discriminant of this control type.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

impl TryFrom<i32> for ControlType {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        Self::from_i32(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown ControlType id: {value}")))
    }
}

impl From<ControlType> for i32 {
    fn from(value: ControlType) -> Self {
        value as i32
    }
}

/// Ordered list model of player bar controls (`ControlListModel`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ControlListModel {
    controls: Vec<ControlType>,
}

impl ControlListModel {
    /// Creates an empty `ControlListModel`.
    pub fn new() -> Self {
        Self {
            controls: Vec::new(),
        }
    }

    /// Returns the number of controls in the model (mirrors `Q_PROPERTY(int count READ rowCount)`).
    pub fn count(&self) -> usize {
        self.controls.len()
    }

    /// Returns the number of rows under `parent`.
    ///
    /// Mirrors `QAbstractListModel::rowCount`: returns `0` when `parent` is valid,
    /// or the list length for an invalid root index.
    pub fn row_count(&self, parent: ModelIndex) -> usize {
        if parent.is_valid() {
            0
        } else {
            self.controls.len()
        }
    }

    /// Reads the value at `index` for `role`.
    pub fn data(&self, index: ModelIndex, role: i32) -> Option<VlcValue> {
        let row = index.row()?;
        let control = *self.controls.get(row)?;
        match role {
            Roles::ID_ROLE => Some(VlcValue::Int(control.as_i32() as i64)),
            _ => None,
        }
    }

    /// Updates the control at `index` for `role`.
    ///
    /// Returns `true` if the item changed, or `false` if the index/value/role
    /// is invalid or the value is identical to the existing entry.
    pub fn set_data(&mut self, index: ModelIndex, value: &VlcValue, role: i32) -> bool {
        let Some(row) = index.row() else {
            return false;
        };
        if row >= self.controls.len() {
            return false;
        }

        let control = match role {
            Roles::ID_ROLE => {
                let VlcValue::Int(raw) = value else {
                    return false;
                };
                let Ok(raw_i32) = i32::try_from(*raw) else {
                    return false;
                };
                let Some(parsed) = ControlType::from_i32(raw_i32) else {
                    return false;
                };
                parsed
            }
            _ => return false,
        };

        self.set_button_at(row, control)
    }

    /// Returns the item flags for `index`.
    pub fn flags(&self, index: ModelIndex) -> ItemFlags {
        match index.row() {
            Some(row) if row < self.controls.len() => {
                ItemFlags::ITEM_IS_EDITABLE | ItemFlags::ITEM_NEVER_HAS_CHILDREN
            }
            _ => ItemFlags::NO_ITEM_FLAGS,
        }
    }

    /// Returns the role ID-to-name mapping exposed to views/QML.
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        let mut map = HashMap::with_capacity(1);
        map.insert(Roles::ID_ROLE, "id");
        map
    }

    /// Returns the configured controls as raw integer IDs.
    pub fn get_controls(&self) -> Vec<i32> {
        self.controls.iter().map(|c| c.as_i32()).collect()
    }

    /// Replaces all controls in the model from a slice of raw integer IDs.
    ///
    /// Validates every ID before replacing the model contents so an invalid
    /// element leaves the existing controls untouched.
    pub fn set_controls(&mut self, list: &[i32]) -> VlcResult<()> {
        let parsed: Vec<ControlType> = list
            .iter()
            .copied()
            .map(ControlType::try_from)
            .collect::<VlcResult<Vec<_>>>()?;
        self.controls = parsed;
        Ok(())
    }

    /// Replaces the control at `index` if it differs from the existing value.
    fn set_button_at(&mut self, index: usize, button: ControlType) -> bool {
        let Some(slot) = self.controls.get_mut(index) else {
            return false;
        };
        if *slot == button {
            return false;
        }
        *slot = button;
        true
    }

    /// Inserts a control described by `bdata` (expecting key `"id"` as `VlcValue::Int`) at `index`.
    pub fn insert(&mut self, index: usize, bdata: &HashMap<String, VlcValue>) -> VlcResult<()> {
        let raw_id = match bdata.get("id") {
            Some(VlcValue::Int(v)) => i32::try_from(*v)
                .map_err(|_| VlcError::InvalidArg(format!("ControlType id out of i32 range: {v}")))?,
            Some(_) => {
                return Err(VlcError::BadVar);
            }
            None => {
                return Err(VlcError::InvalidArg("missing 'id' key in control data".to_owned()));
            }
        };
        let control = ControlType::try_from(raw_id)?;
        self.insert_control(index, control)
    }

    /// Inserts `control` at `index`.
    pub fn insert_control(&mut self, index: usize, control: ControlType) -> VlcResult<()> {
        if index > self.controls.len() {
            return Err(VlcError::InvalidArg(format!(
                "insert index {index} out of bounds (len={})",
                self.controls.len()
            )));
        }
        self.controls.insert(index, control);
        Ok(())
    }

    /// Moves the control at `src` so that it ends up at index `dest`.
    pub fn move_control(&mut self, src: usize, dest: usize) -> VlcResult<()> {
        let len = self.controls.len();
        if src >= len || dest >= len {
            return Err(VlcError::InvalidArg(format!(
                "move indices ({src} -> {dest}) out of bounds (len={len})"
            )));
        }
        if src == dest {
            return Ok(());
        }
        let item = self.controls.remove(src);
        self.controls.insert(dest, item);
        Ok(())
    }

    /// Removes and returns the control at `index`.
    pub fn remove(&mut self, index: usize) -> VlcResult<ControlType> {
        if index >= self.controls.len() {
            return Err(VlcError::InvalidArg(format!(
                "remove index {index} out of bounds (len={})",
                self.controls.len()
            )));
        }
        Ok(self.controls.remove(index))
    }

    /// Removes all controls from the model.
    pub fn clear(&mut self) {
        self.controls.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_type_alignment_and_roundtrip() {
        assert_eq!(ControlType::PlayButton.as_i32(), 0);
        assert_eq!(ControlType::Reserved0x1F.as_i32(), 0x1F);
        assert_eq!(ControlType::Splitter.as_i32(), 0x20);
        assert_eq!(ControlType::Reserved0x2C.as_i32(), 0x2C);
        assert_eq!(ControlType::Reserved0x3F.as_i32(), 0x3F);
        assert_eq!(ControlType::WidgetSpacer.as_i32(), 0x40);
        assert_eq!(ControlType::WidgetMax.as_i32(), 0x42);

        for raw in 0..=ControlType::WidgetMax.as_i32() {
            let parsed = ControlType::try_from(raw).expect("valid ControlType id");
            assert_eq!(parsed.as_i32(), raw);
        }
        assert!(ControlType::try_from(-1).is_err());
        assert!(ControlType::try_from(ControlType::WidgetMax.as_i32() + 1).is_err());
    }

    #[test]
    fn model_data_flags_and_roles() {
        let mut model = ControlListModel::new();
        model
            .set_controls(&[
                ControlType::PlayButton.as_i32(),
                ControlType::Volume.as_i32(),
            ])
            .unwrap();

        assert_eq!(model.row_count(ModelIndex::invalid()), 2);
        assert_eq!(model.row_count(ModelIndex::new(0)), 0);
        assert_eq!(model.count(), 2);

        let roles = model.role_names();
        assert_eq!(roles.get(&Roles::ID_ROLE).copied(), Some("id"));

        assert_eq!(
            model.data(ModelIndex::new(1), Roles::ID_ROLE),
            Some(VlcValue::Int(ControlType::Volume.as_i32() as i64))
        );
        assert_eq!(model.data(ModelIndex::invalid(), Roles::ID_ROLE), None);
        assert_eq!(model.data(ModelIndex::new(0), QT_DISPLAY_ROLE), None);

        let expected_flags = ItemFlags::ITEM_IS_EDITABLE | ItemFlags::ITEM_NEVER_HAS_CHILDREN;
        assert_eq!(model.flags(ModelIndex::new(0)), expected_flags);
        assert_eq!(model.flags(ModelIndex::invalid()), ItemFlags::NO_ITEM_FLAGS);

        // Setting the same value returns false; changing it returns true.
        assert!(!model.set_data(
            ModelIndex::new(0),
            &VlcValue::Int(ControlType::PlayButton.as_i32() as i64),
            Roles::ID_ROLE
        ));
        assert!(model.set_data(
            ModelIndex::new(0),
            &VlcValue::Int(ControlType::StopButton.as_i32() as i64),
            Roles::ID_ROLE
        ));
        assert_eq!(
            model.get_controls(),
            vec![ControlType::StopButton.as_i32(), ControlType::Volume.as_i32()]
        );
    }

    #[test]
    fn insert_move_remove_clear_and_equality() {
        let mut model = ControlListModel::new();
        let mut bdata = HashMap::new();
        bdata.insert("id".to_owned(), VlcValue::Int(ControlType::PlayButton.as_i32() as i64));
        model.insert(0, &bdata).unwrap();
        model.insert_control(1, ControlType::Volume).unwrap();
        model.insert_control(2, ControlType::WidgetSpacer).unwrap();
        model.insert_control(3, ControlType::FullscreenButton).unwrap();

        model.move_control(1, 3).unwrap();
        assert_eq!(
            model.get_controls(),
            vec![
                ControlType::PlayButton.as_i32(),
                ControlType::WidgetSpacer.as_i32(),
                ControlType::FullscreenButton.as_i32(),
                ControlType::Volume.as_i32(),
            ]
        );

        let mut other = ControlListModel::new();
        other.set_controls(&model.get_controls()).unwrap();
        assert_eq!(model, other);

        let removed = model.remove(1).unwrap();
        assert_eq!(removed, ControlType::WidgetSpacer);
        assert_ne!(model, other);

        model.clear();
        assert_eq!(model.count(), 0);
        assert!(model.move_control(0, 0).is_err());
    }
}
