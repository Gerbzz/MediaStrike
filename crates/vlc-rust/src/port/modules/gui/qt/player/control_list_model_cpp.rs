//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/player/control_list_model.cpp`
//! (with supporting declarations from `modules/gui/qt/player/control_list_model.hpp`).
//!
//! Copyright (C) 2021 VLC authors and VideoLAN.
//! Upstream license: GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::HashMap;
use std::fmt;
use std::ops::BitOr;

use crate::prelude::*;

/// Custom Qt item data role used for control identifiers (`Qt::UserRole == 0x0100`).
pub const ID_ROLE: i32 = 0x0100;

/// Model roles exposed by [`ControlListModel`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum Roles {
    IdRole = ID_ROLE,
}

/// Player control widget/button identifiers persisted in user toolbar configurations.
///
/// Changing the numeric discriminant order or inserting new IDs before the end
/// would break existing user configurations. `Reserved0x*` slots are reserved
/// for future repurposing.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum ControlType {
    PlayButton = 0,
    StopButton = 1,
    OpenButton = 2,
    PreviousButton = 3,
    NextButton = 4,
    SlowerButton = 5,
    FasterButton = 6,
    FullscreenButton = 7,
    ExtendedButton = 8,
    PlaylistButton = 9,
    SnapshotButton = 10,
    RecordButton = 11,
    AtoBButton = 12,
    FrameNextButton = 13,
    SkipBackButton = 14,
    SkipFwButton = 15,
    QuitButton = 16,
    RandomButton = 17,
    LoopButton = 18,
    InfoButton = 19,
    LangButton = 20,
    /// Deprecated in upstream VLC.
    MenuButton = 21,
    /// Deprecated in upstream VLC.
    BackButton = 22,
    ChapterPreviousButton = 23,
    ChapterNextButton = 24,
    ButtonMax = 25,
    PlayerSwitchButton = 26,
    ArtworkInfo = 27,
    PlaybackSpeedButton = 28,
    HighResolutionTimeWidget = 29,
    FramePrevButton = 30,
    Reserved0x1f = 0x1F,

    Splitter = 0x20,
    Volume = 0x21,
    TeletextButtons = 0x22,
    AspectRatioCombobox = 0x23,
    DvdMenusButton = 0x24,
    ReverseButton = 0x25,
    BookmarkButton = 0x26,
    RendererButton = 0x27,
    NavigationButtons = 0x28,
    ProgramButton = 0x29,
    NavigationBox = 0x2A,
    VolumeLegacy = 0x2B,
    Reserved0x2c = 0x2C,
    Reserved0x2d = 0x2D,
    Reserved0x2e = 0x2E,
    Reserved0x2f = 0x2F,
    Reserved0x30 = 0x30,
    Reserved0x31 = 0x31,
    Reserved0x32 = 0x32,
    Reserved0x33 = 0x33,
    Reserved0x34 = 0x34,
    Reserved0x35 = 0x35,
    Reserved0x36 = 0x36,
    Reserved0x37 = 0x37,
    Reserved0x38 = 0x38,
    Reserved0x39 = 0x39,
    Reserved0x3a = 0x3A,
    Reserved0x3b = 0x3B,
    Reserved0x3c = 0x3C,
    Reserved0x3d = 0x3D,
    Reserved0x3e = 0x3E,
    Reserved0x3f = 0x3F,

    WidgetSpacer = 0x40,
    WidgetSpacerExtend = 0x41,
    WidgetMax = 0x42,
}

const _: () = assert!(ControlType::Reserved0x1f as i32 == 0x1F);
const _: () = assert!(ControlType::Reserved0x2c as i32 == 0x2C);
const _: () = assert!(ControlType::Reserved0x3f as i32 == 0x3F);

impl ControlType {
    /// Converts a raw integer control ID into a [`ControlType`].
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::PlayButton),
            1 => Some(Self::StopButton),
            2 => Some(Self::OpenButton),
            3 => Some(Self::PreviousButton),
            4 => Some(Self::NextButton),
            5 => Some(Self::SlowerButton),
            6 => Some(Self::FasterButton),
            7 => Some(Self::FullscreenButton),
            8 => Some(Self::ExtendedButton),
            9 => Some(Self::PlaylistButton),
            10 => Some(Self::SnapshotButton),
            11 => Some(Self::RecordButton),
            12 => Some(Self::AtoBButton),
            13 => Some(Self::FrameNextButton),
            14 => Some(Self::SkipBackButton),
            15 => Some(Self::SkipFwButton),
            16 => Some(Self::QuitButton),
            17 => Some(Self::RandomButton),
            18 => Some(Self::LoopButton),
            19 => Some(Self::InfoButton),
            20 => Some(Self::LangButton),
            21 => Some(Self::MenuButton),
            22 => Some(Self::BackButton),
            23 => Some(Self::ChapterPreviousButton),
            24 => Some(Self::ChapterNextButton),
            25 => Some(Self::ButtonMax),
            26 => Some(Self::PlayerSwitchButton),
            27 => Some(Self::ArtworkInfo),
            28 => Some(Self::PlaybackSpeedButton),
            29 => Some(Self::HighResolutionTimeWidget),
            30 => Some(Self::FramePrevButton),
            0x1F => Some(Self::Reserved0x1f),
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
            0x2C => Some(Self::Reserved0x2c),
            0x2D => Some(Self::Reserved0x2d),
            0x2E => Some(Self::Reserved0x2e),
            0x2F => Some(Self::Reserved0x2f),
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
            0x3A => Some(Self::Reserved0x3a),
            0x3B => Some(Self::Reserved0x3b),
            0x3C => Some(Self::Reserved0x3c),
            0x3D => Some(Self::Reserved0x3d),
            0x3E => Some(Self::Reserved0x3e),
            0x3F => Some(Self::Reserved0x3f),
            0x40 => Some(Self::WidgetSpacer),
            0x41 => Some(Self::WidgetSpacerExtend),
            0x42 => Some(Self::WidgetMax),
            _ => None,
        }
    }

    /// Returns the numeric discriminant for this control type.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

impl From<ControlType> for i32 {
    fn from(value: ControlType) -> Self {
        value as i32
    }
}

impl TryFrom<i32> for ControlType {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        Self::from_i32(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid ControlType id: {value}")))
    }
}

impl fmt::Display for ControlType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}({})", self.as_i32())
    }
}

/// Model index mirroring Qt's `QModelIndex`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ModelIndex {
    pub row: i32,
    pub column: i32,
    valid: bool,
}

impl Default for ModelIndex {
    fn default() -> Self {
        Self::invalid()
    }
}

impl ModelIndex {
    /// Creates an invalid model index (`QModelIndex()`).
    pub const fn invalid() -> Self {
        Self {
            row: -1,
            column: -1,
            valid: false,
        }
    }

    /// Creates a model index for `(row, column)`. Negative coordinates produce an invalid index.
    pub const fn new(row: i32, column: i32) -> Self {
        let valid = row >= 0 && column >= 0;
        Self { row, column, valid }
    }

    /// Returns `true` if this index refers to a valid `(row, column)` coordinate.
    pub const fn is_valid(self) -> bool {
        self.valid && self.row >= 0 && self.column >= 0
    }
}

/// Bitmask of item capabilities mirroring `Qt::ItemFlags`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ItemFlags(pub u32);

impl ItemFlags {
    pub const NO_ITEM_FLAGS: Self = Self(0);
    pub const ITEM_IS_EDITABLE: Self = Self(1 << 1);
    pub const ITEM_NEVER_HAS_CHILDREN: Self = Self(1 << 7);

    /// Returns `true` when all bits in `other` are set.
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

/// Signals emitted by [`ControlListModel`] on mutations.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ModelSignal {
    DataChanged {
        top_left: ModelIndex,
        bottom_right: ModelIndex,
        roles: Vec<i32>,
    },
    RowsInserted {
        first: usize,
        last: usize,
    },
    RowsRemoved {
        first: usize,
        last: usize,
    },
    RowsMoved {
        source_first: usize,
        source_last: usize,
        destination_row: usize,
    },
    ModelReset,
    CountChanged(usize),
}

/// List model managing the ordered sequence of player toolbar controls.
///
/// Mirrors `ControlListModel` (`QAbstractListModel` subclass) from
/// `modules/gui/qt/player/control_list_model.cpp`.
#[derive(Debug, Clone, Default)]
pub struct ControlListModel {
    controls: Vec<ControlType>,
    signals: Vec<ModelSignal>,
}

impl PartialEq for ControlListModel {
    fn eq(&self, other: &Self) -> bool {
        self.controls == other.controls
    }
}

impl Eq for ControlListModel {}

impl ControlListModel {
    /// Creates an empty [`ControlListModel`].
    pub fn new() -> Self {
        Self {
            controls: Vec::new(),
            signals: Vec::new(),
        }
    }

    /// Returns the number of controls in the model (`rowCount`).
    ///
    /// Matches Qt list model semantics: returns `0` when `parent` is valid.
    pub fn row_count(&self, parent: &ModelIndex) -> i32 {
        if parent.is_valid() {
            return 0;
        }
        self.controls.len() as i32
    }

    /// Returns the number of controls currently stored.
    pub fn count(&self) -> usize {
        self.controls.len()
    }

    /// Returns the data for `index` and `role`, or `VlcValue::Void` if invalid or unsupported.
    pub fn data(&self, index: &ModelIndex, role: i32) -> VlcValue {
        if !index.is_valid() {
            return VlcValue::Void;
        }

        let Ok(row) = usize::try_from(index.row) else {
            return VlcValue::Void;
        };
        let Some(&control) = self.controls.get(row) else {
            return VlcValue::Void;
        };

        match role {
            ID_ROLE => VlcValue::Int(i64::from(control.as_i32())),
            _ => VlcValue::Void,
        }
    }

    /// Updates the control at `index` for `role` with `value`.
    ///
    /// Emits `ModelSignal::DataChanged` and returns `true` if the value changed.
    pub fn set_data(&mut self, index: &ModelIndex, value: &VlcValue, role: i32) -> bool {
        if !index.is_valid() {
            return false;
        }
        let Ok(row) = usize::try_from(index.row) else {
            return false;
        };
        let Some(&current) = self.controls.get(row) else {
            return false;
        };

        let control = match role {
            ID_ROLE => match value {
                VlcValue::Int(v) => {
                    let Ok(id) = i32::try_from(*v) else {
                        return false;
                    };
                    let Some(parsed) = ControlType::from_i32(id) else {
                        return false;
                    };
                    parsed
                }
                _ => return false,
            },
            _ => current,
        };

        if self.set_button_at(row, control) {
            self.signals.push(ModelSignal::DataChanged {
                top_left: *index,
                bottom_right: *index,
                roles: vec![role],
            });
            return true;
        }
        false
    }

    /// Returns item flags for `index`.
    pub fn flags(&self, index: &ModelIndex) -> ItemFlags {
        if !index.is_valid() {
            return ItemFlags::NO_ITEM_FLAGS;
        }
        ItemFlags::ITEM_IS_EDITABLE | ItemFlags::ITEM_NEVER_HAS_CHILDREN
    }

    /// Returns the QML role name mapping (`{ ID_ROLE => "id" }`).
    pub fn role_names(&self) -> HashMap<i32, String> {
        let mut roles = HashMap::with_capacity(1);
        roles.insert(ID_ROLE, String::from("id"));
        roles
    }

    /// Returns all control IDs as `Vec<i32>`.
    pub fn get_controls(&self) -> Vec<i32> {
        self.controls.iter().map(|c| c.as_i32()).collect()
    }

    /// Replaces the model's controls from a slice of integer control IDs.
    ///
    /// Validates every ID before mutating so the model stays consistent on error.
    /// Emits `ModelSignal::ModelReset` and `ModelSignal::CountChanged`.
    pub fn set_controls(&mut self, list: &[i32]) -> VlcResult<()> {
        let mut parsed = Vec::with_capacity(list.len());
        for &raw in list {
            parsed.push(ControlType::try_from(raw)?);
        }

        self.controls = parsed;
        self.signals.push(ModelSignal::ModelReset);
        self.signals.push(ModelSignal::CountChanged(self.controls.len()));
        Ok(())
    }

    /// Sets the button at `index` if in bounds and different from the current value.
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

    /// Inserts a control described by `bdata["id"]` at `index`.
    ///
    /// Matches Qt's `QVariantMap::value("id").toInt()` behavior: if `"id"` is absent,
    /// defaults to `0` (`ControlType::PlayButton`). Emits `RowsInserted` and `CountChanged`.
    pub fn insert(&mut self, index: usize, bdata: &HashMap<String, VlcValue>) -> VlcResult<()> {
        if index > self.controls.len() {
            return Err(VlcError::InvalidArg(format!(
                "insert index {index} out of bounds (len {})",
                self.controls.len()
            )));
        }

        let control = match bdata.get("id") {
            None => ControlType::PlayButton,
            Some(VlcValue::Int(v)) => {
                let id = i32::try_from(*v)
                    .map_err(|_| VlcError::InvalidArg(format!("control id out of i32 range: {v}")))?;
                ControlType::try_from(id)?
            }
            Some(other) => {
                return Err(VlcError::InvalidArg(format!(
                    "expected integer 'id' in bdata, got {other:?}"
                )));
            }
        };

        self.controls.insert(index, control);
        self.signals.push(ModelSignal::RowsInserted {
            first: index,
            last: index,
        });
        self.signals.push(ModelSignal::CountChanged(self.controls.len()));
        Ok(())
    }

    /// Moves a control from index `src` to index `dest`.
    ///
    /// No-op when `src == dest`. Emits `RowsMoved` with Qt's `dest + (src < dest ? 1 : 0)`
    /// destination row convention.
    pub fn move_control(&mut self, src: usize, dest: usize) -> VlcResult<()> {
        if src >= self.controls.len() || dest >= self.controls.len() {
            return Err(VlcError::InvalidArg(format!(
                "move indices ({src} -> {dest}) out of bounds (len {})",
                self.controls.len()
            )));
        }
        if src == dest {
            return Ok(());
        }

        let destination_row = dest + usize::from(src < dest);
        let control = self.controls.remove(src);
        self.controls.insert(dest, control);
        self.signals.push(ModelSignal::RowsMoved {
            source_first: src,
            source_last: src,
            destination_row,
        });
        Ok(())
    }

    /// Removes the control at `index`. Emits `RowsRemoved` and `CountChanged`.
    pub fn remove(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.controls.len() {
            return Err(VlcError::InvalidArg(format!(
                "remove index {index} out of bounds (len {})",
                self.controls.len()
            )));
        }

        self.controls.remove(index);
        self.signals.push(ModelSignal::RowsRemoved {
            first: index,
            last: index,
        });
        self.signals.push(ModelSignal::CountChanged(self.controls.len()));
        Ok(())
    }

    /// Clears all controls from the model. Emits `ModelReset` and `CountChanged(0)`.
    pub fn clear(&mut self) {
        self.controls.clear();
        self.signals.push(ModelSignal::ModelReset);
        self.signals.push(ModelSignal::CountChanged(0));
    }

    /// Drains and returns all pending [`ModelSignal`]s emitted since the last call.
    pub fn take_signals(&mut self) -> Vec<ModelSignal> {
        std::mem::take(&mut self.signals)
    }

    /// Returns a slice of pending [`ModelSignal`]s without draining them.
    pub fn pending_signals(&self) -> &[ModelSignal] {
        &self.signals
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_type_discriminants_and_roundtrip() {
        assert_eq!(ControlType::PlayButton.as_i32(), 0);
        assert_eq!(ControlType::Reserved0x1f.as_i32(), 0x1F);
        assert_eq!(ControlType::Splitter.as_i32(), 0x20);
        assert_eq!(ControlType::Reserved0x2c.as_i32(), 0x2C);
        assert_eq!(ControlType::Reserved0x3f.as_i32(), 0x3F);
        assert_eq!(ControlType::WidgetSpacer.as_i32(), 0x40);
        assert_eq!(ControlType::WidgetMax.as_i32(), 0x42);

        for raw in 0..=ControlType::WidgetMax.as_i32() {
            let ct = ControlType::from_i32(raw).expect("all contiguous IDs 0..=0x42 are valid");
            assert_eq!(ct.as_i32(), raw);
        }
        assert!(ControlType::from_i32(-1).is_none());
        assert!(ControlType::from_i32(0x43).is_none());
    }

    #[test]
    fn set_controls_data_and_set_data_semantics() {
        let mut model = ControlListModel::new();
        model
            .set_controls(&[
                ControlType::PlayButton.as_i32(),
                ControlType::Splitter.as_i32(),
                ControlType::Volume.as_i32(),
            ])
            .unwrap();

        assert_eq!(model.row_count(&ModelIndex::invalid()), 3);
        assert_eq!(model.row_count(&ModelIndex::new(0, 0)), 0);
        assert_eq!(
            model.take_signals(),
            vec![ModelSignal::ModelReset, ModelSignal::CountChanged(3)]
        );

        let idx1 = ModelIndex::new(1, 0);
        assert_eq!(
            model.data(&idx1, ID_ROLE),
            VlcValue::Int(i64::from(ControlType::Splitter.as_i32()))
        );
        assert_eq!(model.data(&idx1, ID_ROLE + 1), VlcValue::Void);
        assert_eq!(model.data(&ModelIndex::invalid(), ID_ROLE), VlcValue::Void);

        // Setting identical value does not emit DataChanged.
        assert!(!model.set_data(
            &idx1,
            &VlcValue::Int(i64::from(ControlType::Splitter.as_i32())),
            ID_ROLE
        ));
        // Wrong type or unknown role returns false.
        assert!(!model.set_data(&idx1, &VlcValue::String(String::from("bad")), ID_ROLE));
        assert!(!model.set_data(
            &idx1,
            &VlcValue::Int(i64::from(ControlType::StopButton.as_i32())),
            ID_ROLE + 1
        ));

        assert!(model.set_data(
            &idx1,
            &VlcValue::Int(i64::from(ControlType::StopButton.as_i32())),
            ID_ROLE
        ));
        assert_eq!(
            model.take_signals(),
            vec![ModelSignal::DataChanged {
                top_left: idx1,
                bottom_right: idx1,
                roles: vec![ID_ROLE],
            }]
        );
        assert_eq!(model.get_controls(), vec![0, 1, 0x21]);
    }

    #[test]
    fn insert_move_remove_clear_and_flags() {
        let mut model = ControlListModel::new();
        assert_eq!(model.flags(&ModelIndex::invalid()), ItemFlags::NO_ITEM_FLAGS);
        assert_eq!(
            model.flags(&ModelIndex::new(0, 0)),
            ItemFlags::ITEM_IS_EDITABLE | ItemFlags::ITEM_NEVER_HAS_CHILDREN
        );
        assert_eq!(model.role_names().get(&ID_ROLE).map(String::as_str), Some("id"));

        // Default missing "id" inserts PlayButton (0).
        model.insert(0, &HashMap::new()).unwrap();
        let mut map = HashMap::new();
        map.insert(
            String::from("id"),
            VlcValue::Int(i64::from(ControlType::NextButton.as_i32())),
        );
        model.insert(1, &map).unwrap();
        map.insert(
            String::from("id"),
            VlcValue::Int(i64::from(ControlType::WidgetSpacer.as_i32())),
        );
        model.insert(2, &map).unwrap();
        let _ = model.take_signals();

        // Forward move (0 -> 2) emits destination_row = 3.
        model.move_control(0, 2).unwrap();
        assert_eq!(model.get_controls(), vec![4, 0x40, 0]);
        assert_eq!(
            model.take_signals(),
            vec![ModelSignal::RowsMoved {
                source_first: 0,
                source_last: 0,
                destination_row: 3,
            }]
        );

        // Self-move is a no-op.
        model.move_control(1, 1).unwrap();
        assert!(model.pending_signals().is_empty());

        // Remove and clear emit expected signals.
        model.remove(1).unwrap();
        assert_eq!(model.get_controls(), vec![4, 0]);
        assert_eq!(
            model.take_signals(),
            vec![
                ModelSignal::RowsRemoved { first: 1, last: 1 },
                ModelSignal::CountChanged(2),
            ]
        );

        let mut copy = model.clone();
        assert_eq!(model, copy);
        copy.clear();
        assert_ne!(model, copy);
        assert_eq!(copy.count(), 0);
        assert_eq!(
            copy.take_signals(),
            vec![ModelSignal::ModelReset, ModelSignal::CountChanged(0)]
        );
    }
}
