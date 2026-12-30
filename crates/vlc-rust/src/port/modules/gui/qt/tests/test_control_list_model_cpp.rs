//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/tests/test_control_list_model.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/tests/test_control_list_model.cpp` (VLC 4.0 Qt interface tests)
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing)
//!
//! Mirrors `TestQtControlListModel` along with the `ControlListModel` item-model contract,
//! `QSignalSpy` signal tracking, and `QAbstractItemModelTester` consistency assertions that
//! validate empty state, bulk replacement, insertion, movement, removal/clearing, `ID_ROLE`
//! queries, and `setData` change-reporting.

use std::collections::HashMap;

use crate::prelude::*;

/// Qt `Qt::DisplayRole` equivalent.
pub const DISPLAY_ROLE: i32 = 0;
/// Qt `Qt::EditRole` equivalent.
pub const EDIT_ROLE: i32 = 2;
/// Qt `Qt::UserRole` equivalent.
pub const USER_ROLE: i32 = 0x0100;
/// `ControlListModel::ID_ROLE` (`Qt::UserRole`).
pub const ID_ROLE: i32 = USER_ROLE;

/// Control identifiers matching `ControlListModel::ControlType` in
/// `modules/gui/qt/player/control_list_model.hpp`.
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
    AtobButton = 12,
    FrameNextButton = 13,
    SkipBackButton = 14,
    SkipFwButton = 15,
    QuitButton = 16,
    RandomButton = 17,
    LoopButton = 18,
    InfoButton = 19,
    LangButton = 20,
    MenuButton = 21,
    BackButton = 22,
    ChapterPreviousButton = 23,
    ChapterNextButton = 24,
    ButtonMax = 25,
    PlayerSwitchButton = 26,
    ArtworkInfo = 27,
    PlaybackSpeedButton = 28,
    HighResolutionTimeWidget = 29,
    FramePrevButton = 30,
    Reserved0x1F = 0x1F,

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
    Reserved0x2C = 0x2C,
    Reserved0x2D = 0x2D,
    Reserved0x2E = 0x2E,
    Reserved0x2F = 0x2F,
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
    Reserved0x3A = 0x3A,
    Reserved0x3B = 0x3B,
    Reserved0x3C = 0x3C,
    Reserved0x3D = 0x3D,
    Reserved0x3E = 0x3E,
    Reserved0x3F = 0x3F,

    WidgetSpacer = 0x40,
    WidgetSpacerExtend = 0x41,
    WidgetMax = 0x42,
}

impl ControlType {
    /// Returns the integer discriminant of this control type.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Converts a raw integer discriminant into a `ControlType` if defined.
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
            12 => Some(Self::AtobButton),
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
}

/// Model index mirroring `QModelIndex` for flat list models.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ModelIndex {
    row: usize,
    column: usize,
    valid: bool,
}

impl ModelIndex {
    /// Returns an invalid `ModelIndex` (`QModelIndex()`).
    pub const fn invalid() -> Self {
        Self {
            row: 0,
            column: 0,
            valid: false,
        }
    }

    /// Creates a valid `ModelIndex` at `(row, column)`.
    pub const fn new(row: usize, column: usize) -> Self {
        Self {
            row,
            column,
            valid: true,
        }
    }

    /// Returns whether this index is valid.
    pub const fn is_valid(self) -> bool {
        self.valid
    }

    /// Returns the row of this index.
    pub const fn row(self) -> usize {
        self.row
    }

    /// Returns the column of this index.
    pub const fn column(self) -> usize {
        self.column
    }
}

/// Signals emitted by `ControlListModel` / `QAbstractItemModel`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ModelSignal {
    CountChanged(usize),
    RowsInserted {
        first: usize,
        last: usize,
    },
    RowsRemoved {
        first: usize,
        last: usize,
    },
    RowsMoved {
        src_first: usize,
        src_last: usize,
        dest_row: usize,
    },
    DataChanged {
        row: usize,
        role: i32,
    },
    ModelReset,
}

/// Signal kind filter used by [`SignalSpy`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SignalKind {
    CountChanged,
    RowsInserted,
    RowsRemoved,
    RowsMoved,
    DataChanged,
    ModelReset,
}

/// Records model signals from the point of attachment, mirroring `QSignalSpy`.
#[derive(Debug, Copy, Clone)]
pub struct SignalSpy {
    kind: SignalKind,
    start_offset: usize,
}

impl SignalSpy {
    /// Starts spying on `kind` events emitted after `model`'s current log length.
    pub fn new(model: &ControlListModel, kind: SignalKind) -> Self {
        Self {
            kind,
            start_offset: model.signals().len(),
        }
    }

    /// Returns the number of matching signals observed since creation.
    pub fn count(&self, model: &ControlListModel) -> usize {
        model.signals()[self.start_offset..]
            .iter()
            .filter(|sig| match (self.kind, sig) {
                (SignalKind::CountChanged, ModelSignal::CountChanged(_)) => true,
                (SignalKind::RowsInserted, ModelSignal::RowsInserted { .. }) => true,
                (SignalKind::RowsRemoved, ModelSignal::RowsRemoved { .. }) => true,
                (SignalKind::RowsMoved, ModelSignal::RowsMoved { .. }) => true,
                (SignalKind::DataChanged, ModelSignal::DataChanged { .. }) => true,
                (SignalKind::ModelReset, ModelSignal::ModelReset) => true,
                _ => false,
            })
            .count()
    }
}

/// Invariant checker mirroring `QAbstractItemModelTester` for `ControlListModel`.
#[derive(Debug, Clone, Default)]
pub struct AbstractItemModelTester {
    shadow_len: usize,
    checked_cursor: usize,
}

impl AbstractItemModelTester {
    /// Creates a new tester synchronized to `model`'s initial state.
    pub fn new(model: &ControlListModel) -> Self {
        Self {
            shadow_len: model.row_count(None),
            checked_cursor: model.signals().len(),
        }
    }

    /// Verifies every newly emitted signal against Qt's `QAbstractItemModel` invariants.
    pub fn verify_model(&mut self, model: &ControlListModel) -> VlcResult<()> {
        let signals = model.signals();
        for (idx, sig) in signals.iter().enumerate().skip(self.checked_cursor) {
            match *sig {
                ModelSignal::RowsInserted { first, last } => {
                    if first > last || first > self.shadow_len {
                        return Err(VlcError::InvalidArg(format!(
                            "invalid rowsInserted range {first}..={last} for len {}",
                            self.shadow_len
                        )));
                    }
                    self.shadow_len += (last - first) + 1;
                }
                ModelSignal::RowsRemoved { first, last } => {
                    if first > last || last >= self.shadow_len {
                        return Err(VlcError::InvalidArg(format!(
                            "invalid rowsRemoved range {first}..={last} for len {}",
                            self.shadow_len
                        )));
                    }
                    self.shadow_len -= (last - first) + 1;
                }
                ModelSignal::RowsMoved {
                    src_first,
                    src_last,
                    dest_row,
                } => {
                    if src_first > src_last || src_last >= self.shadow_len {
                        return Err(VlcError::InvalidArg(format!(
                            "invalid rowsMoved source {src_first}..={src_last} for len {}",
                            self.shadow_len
                        )));
                    }
                    if dest_row > self.shadow_len {
                        return Err(VlcError::InvalidArg(format!(
                            "invalid rowsMoved destination {dest_row} for len {}",
                            self.shadow_len
                        )));
                    }
                    if dest_row >= src_first && dest_row <= src_last + 1 {
                        return Err(VlcError::InvalidArg(format!(
                            "no-op/overlapping rowsMoved {src_first}..={src_last} -> {dest_row}"
                        )));
                    }
                }
                ModelSignal::DataChanged { row, .. } => {
                    if row >= self.shadow_len {
                        return Err(VlcError::InvalidArg(format!(
                            "dataChanged row {row} out of bounds for len {}",
                            self.shadow_len
                        )));
                    }
                }
                ModelSignal::ModelReset => {
                    self.shadow_len = model
                        .signal_row_counts
                        .get(idx)
                        .copied()
                        .unwrap_or_else(|| model.row_count(None));
                }
                ModelSignal::CountChanged(n) => {
                    if n != self.shadow_len {
                        return Err(VlcError::InvalidArg(format!(
                            "countChanged({n}) disagrees with model rowCount({})",
                            self.shadow_len
                        )));
                    }
                }
            }
        }
        self.checked_cursor = signals.len();
        if model.row_count(None) != self.shadow_len {
            return Err(VlcError::InvalidArg(format!(
                "model rowCount({}) disagrees with tracked shadow_len({})",
                model.row_count(None),
                self.shadow_len
            )));
        }
        Ok(())
    }
}

/// Pure-Rust implementation of VLC's `ControlListModel` (`player/control_list_model.cpp`)
/// supporting all operations exercised by `test_control_list_model.cpp`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ControlListModel {
    controls: Vec<ControlType>,
    signals: Vec<ModelSignal>,
    signal_row_counts: Vec<usize>,
}

impl ControlListModel {
    /// Creates an empty `ControlListModel`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of rows under `parent` (always 0 if `parent` is valid).
    pub fn row_count(&self, parent: Option<ModelIndex>) -> usize {
        if parent.is_some_and(|p| p.is_valid()) {
            return 0;
        }
        self.controls.len()
    }

    /// Returns a `ModelIndex` for `(row, column)` when within bounds.
    pub fn index(&self, row: usize, column: usize) -> ModelIndex {
        if column == 0 && row < self.controls.len() {
            ModelIndex::new(row, column)
        } else {
            ModelIndex::invalid()
        }
    }

    /// Returns data for `index` and `role` (`None` corresponds to invalid `QVariant()`).
    pub fn data(&self, index: ModelIndex, role: i32) -> Option<VlcValue> {
        if !index.is_valid() {
            return None;
        }
        let control = *self.controls.get(index.row())?;
        match role {
            ID_ROLE => Some(VlcValue::Int(control.as_i32() as i64)),
            _ => None,
        }
    }

    /// Updates the control at `index` for `ID_ROLE`, emitting `DataChanged` only on change.
    pub fn set_data(&mut self, index: ModelIndex, value: VlcValue, role: i32) -> bool {
        if !index.is_valid() || index.row() >= self.controls.len() {
            return false;
        }
        let mut control = self.controls[index.row()];
        if role == ID_ROLE {
            let VlcValue::Int(raw) = value else {
                return false;
            };
            let Some(parsed) = i32::try_from(raw).ok().and_then(ControlType::from_i32) else {
                return false;
            };
            control = parsed;
        }

        if self.set_button_at(index.row(), control) {
            self.push_signal(ModelSignal::DataChanged {
                row: index.row(),
                role,
            });
            true
        } else {
            false
        }
    }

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

    /// Returns role names matching `ControlListModel::roleNames()`.
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        let mut map = HashMap::new();
        map.insert(ID_ROLE, "id");
        map
    }

    /// Returns the list of controls as integer IDs.
    pub fn get_controls(&self) -> Vec<i32> {
        self.controls.iter().map(|c| c.as_i32()).collect()
    }

    /// Replaces the entire control list and emits `ModelReset` + `CountChanged`.
    pub fn set_controls(&mut self, list: &[i32]) -> VlcResult<()> {
        let mut parsed = Vec::with_capacity(list.len());
        for &raw in list {
            let ctrl = ControlType::from_i32(raw).ok_or_else(|| {
                VlcError::InvalidArg(format!("unknown ControlType discriminant: {raw}"))
            })?;
            parsed.push(ctrl);
        }
        self.controls = parsed;
        self.push_signal(ModelSignal::ModelReset);
        self.push_signal(ModelSignal::CountChanged(self.controls.len()));
        Ok(())
    }

    /// Inserts a control described by `bdata["id"]` at `index`.
    pub fn insert(&mut self, index: usize, bdata: &HashMap<String, VlcValue>) -> VlcResult<()> {
        if index > self.controls.len() {
            return Err(VlcError::InvalidArg(format!(
                "insert index {index} out of bounds for len {}",
                self.controls.len()
            )));
        }
        let raw_id = match bdata.get("id") {
            Some(VlcValue::Int(v)) => i32::try_from(*v)
                .map_err(|_| VlcError::InvalidArg(format!("control id out of i32 range: {v}")))?,
            _ => {
                return Err(VlcError::InvalidArg(
                    "button data missing integer 'id' entry".to_string(),
                ));
            }
        };
        let ctrl = ControlType::from_i32(raw_id).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown ControlType discriminant: {raw_id}"))
        })?;

        self.controls.insert(index, ctrl);
        self.push_signal(ModelSignal::RowsInserted {
            first: index,
            last: index,
        });
        self.push_signal(ModelSignal::CountChanged(self.controls.len()));
        Ok(())
    }

    /// Moves a control from `src` to `dest`, mirroring `QList::move` and Qt's `beginMoveRows`.
    pub fn move_item(&mut self, src: usize, dest: usize) -> VlcResult<()> {
        if src >= self.controls.len() || dest >= self.controls.len() {
            return Err(VlcError::InvalidArg(format!(
                "move indices ({src}, {dest}) out of bounds for len {}",
                self.controls.len()
            )));
        }
        if src == dest {
            return Ok(());
        }

        let qt_dest_row = dest + usize::from(src < dest);
        let item = self.controls.remove(src);
        self.controls.insert(dest, item);
        self.push_signal(ModelSignal::RowsMoved {
            src_first: src,
            src_last: src,
            dest_row: qt_dest_row,
        });
        Ok(())
    }

    /// Removes the control at `index`.
    pub fn remove(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.controls.len() {
            return Err(VlcError::InvalidArg(format!(
                "remove index {index} out of bounds for len {}",
                self.controls.len()
            )));
        }
        self.controls.remove(index);
        self.push_signal(ModelSignal::RowsRemoved {
            first: index,
            last: index,
        });
        self.push_signal(ModelSignal::CountChanged(self.controls.len()));
        Ok(())
    }

    /// Clears all controls via a model reset.
    pub fn clear(&mut self) {
        self.controls.clear();
        self.push_signal(ModelSignal::ModelReset);
        self.push_signal(ModelSignal::CountChanged(0));
    }

    fn push_signal(&mut self, sig: ModelSignal) {
        self.signals.push(sig);
        self.signal_row_counts.push(self.controls.len());
    }

    /// Returns the emitted signal log.
    pub fn signals(&self) -> &[ModelSignal] {
        &self.signals
    }
}

/// Faithful port of `TestQtControlListModel` from `modules/gui/qt/tests/test_control_list_model.cpp`.
#[derive(Debug, Default)]
pub struct TestQtControlListModel {
    model: Option<ControlListModel>,
    tester: Option<AbstractItemModelTester>,
}

impl TestQtControlListModel {
    /// Creates an uninitialized test fixture.
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `TestQtControlListModel::buttonData(ControlType)`.
    pub fn button_data(button: ControlType) -> HashMap<String, VlcValue> {
        let mut map = HashMap::new();
        map.insert("id".to_string(), VlcValue::Int(button.as_i32() as i64));
        map
    }

    /// Mirrors `TestQtControlListModel::controlList(std::initializer_list<ControlType>)`.
    pub fn control_list(buttons: &[ControlType]) -> Vec<i32> {
        buttons.iter().map(|b| b.as_i32()).collect()
    }

    /// Mirrors `TestQtControlListModel::init()`.
    pub fn init(&mut self) {
        let model = ControlListModel::new();
        let tester = AbstractItemModelTester::new(&model);
        self.model = Some(model);
        self.tester = Some(tester);
    }

    /// Mirrors `TestQtControlListModel::cleanup()`.
    pub fn cleanup(&mut self) {
        self.tester = None;
        self.model = None;
    }

    fn verify_tester(&mut self) -> VlcResult<()> {
        let model = self
            .model
            .as_ref()
            .ok_or_else(|| VlcError::Generic("model not initialized".to_string()))?;
        let tester = self
            .tester
            .as_mut()
            .ok_or_else(|| VlcError::Generic("tester not initialized".to_string()))?;
        tester.verify_model(model)
    }

    /// Mirrors `TestQtControlListModel::test_emptyModel()`.
    pub fn test_empty_model(&mut self) -> VlcResult<()> {
        let model = self
            .model
            .as_ref()
            .ok_or_else(|| VlcError::Generic("model not initialized".to_string()))?;
        assert_eq!(model.row_count(None), 0);
        assert!(model.get_controls().is_empty());
        self.verify_tester()
    }

    /// Mirrors `TestQtControlListModel::test_setControlsGetControls()`.
    pub fn test_set_controls_get_controls(&mut self) -> VlcResult<()> {
        let list = Self::control_list(&[
            ControlType::PlayButton,
            ControlType::Volume,
            ControlType::QuitButton,
            ControlType::WidgetSpacer,
        ]);

        let count_spy = {
            let model = self.model.as_mut().unwrap();
            let spy = SignalSpy::new(model, SignalKind::CountChanged);
            model.set_controls(&list)?;
            assert_eq!(model.get_controls(), list);
            assert_eq!(model.row_count(None), list.len());
            spy
        };
        self.verify_tester()?;
        let model = self.model.as_ref().unwrap();
        assert_eq!(count_spy.count(model), 1); // one model reset
        Ok(())
    }

    /// Mirrors `TestQtControlListModel::test_insert()`.
    pub fn test_insert(&mut self) -> VlcResult<()> {
        let count_spy = {
            let model = self.model.as_mut().unwrap();
            let spy = SignalSpy::new(model, SignalKind::CountChanged);

            model.insert(0, &Self::button_data(ControlType::PlayButton))?; // front
            assert_eq!(
                model.get_controls(),
                Self::control_list(&[ControlType::PlayButton])
            );

            model.insert(1, &Self::button_data(ControlType::StopButton))?; // end
            assert_eq!(
                model.get_controls(),
                Self::control_list(&[ControlType::PlayButton, ControlType::StopButton])
            );

            model.insert(1, &Self::button_data(ControlType::OpenButton))?; // middle
            assert_eq!(
                model.get_controls(),
                Self::control_list(&[
                    ControlType::PlayButton,
                    ControlType::OpenButton,
                    ControlType::StopButton,
                ])
            );

            assert_eq!(model.row_count(None), 3);
            spy
        };
        self.verify_tester()?;
        let model = self.model.as_ref().unwrap();
        assert_eq!(count_spy.count(model), 3);
        Ok(())
    }

    /// Mirrors `TestQtControlListModel::test_move()`.
    pub fn test_move(&mut self) -> VlcResult<()> {
        let a = ControlType::PlayButton;
        let b = ControlType::StopButton;
        let c = ControlType::OpenButton;

        {
            let model = self.model.as_mut().unwrap();
            model.set_controls(&Self::control_list(&[a, b, c]))?;
            let move_spy = SignalSpy::new(model, SignalKind::RowsMoved);

            model.move_item(0, 2)?; // down
            assert_eq!(model.get_controls(), Self::control_list(&[b, c, a]));
            assert_eq!(move_spy.count(model), 1);

            model.move_item(2, 0)?; // up
            assert_eq!(model.get_controls(), Self::control_list(&[a, b, c]));
            assert_eq!(move_spy.count(model), 2);

            let noop_spy = SignalSpy::new(model, SignalKind::RowsMoved);
            model.move_item(1, 1)?; // same spot: nothing to do
            assert_eq!(model.get_controls(), Self::control_list(&[a, b, c]));
            assert_eq!(noop_spy.count(model), 0);
        }
        self.verify_tester()
    }

    /// Mirrors `TestQtControlListModel::test_removeAndClear()`.
    pub fn test_remove_and_clear(&mut self) -> VlcResult<()> {
        let a = ControlType::PlayButton;
        let b = ControlType::StopButton;
        let c = ControlType::OpenButton;

        let count_spy = {
            let model = self.model.as_mut().unwrap();
            model.set_controls(&Self::control_list(&[a, b, c]))?;
            let spy = SignalSpy::new(model, SignalKind::CountChanged);

            model.remove(1)?;
            assert_eq!(model.get_controls(), Self::control_list(&[a, c]));
            assert_eq!(model.row_count(None), 2);
            assert_eq!(spy.count(model), 1);

            model.remove(1)?; // last element
            assert_eq!(model.get_controls(), Self::control_list(&[a]));
            assert_eq!(model.row_count(None), 1);
            assert_eq!(spy.count(model), 2);

            model.clear();
            assert!(model.get_controls().is_empty());
            assert_eq!(model.row_count(None), 0);
            spy
        };
        self.verify_tester()?;
        let model = self.model.as_ref().unwrap();
        assert_eq!(count_spy.count(model), 3);
        Ok(())
    }

    /// Mirrors `TestQtControlListModel::test_dataIdRole()`.
    pub fn test_data_id_role(&mut self) -> VlcResult<()> {
        {
            let model = self.model.as_mut().unwrap();
            model.set_controls(&Self::control_list(&[
                ControlType::PlayButton,
                ControlType::Volume,
                ControlType::QuitButton,
            ]))?;

            let index = model.index(1, 0);
            assert!(index.is_valid());

            assert_eq!(
                model.data(index, ID_ROLE),
                Some(VlcValue::Int(ControlType::Volume.as_i32() as i64))
            );
            assert_eq!(model.data(index, DISPLAY_ROLE), None);
            assert_eq!(model.data(index, USER_ROLE + 1), None);
            assert_eq!(model.data(ModelIndex::invalid(), ID_ROLE), None);
        }
        self.verify_tester()
    }

    /// Mirrors `TestQtControlListModel::test_setData()`.
    pub fn test_set_data(&mut self) -> VlcResult<()> {
        let initial = ControlType::Volume;
        let updated = ControlType::QuitButton;

        {
            let model = self.model.as_mut().unwrap();
            model.set_controls(&Self::control_list(&[
                ControlType::PlayButton,
                initial,
                ControlType::OpenButton,
            ]))?;

            let index = model.index(1, 0);
            let change_spy = SignalSpy::new(model, SignalKind::DataChanged);

            assert!(model.set_data(index, VlcValue::Int(updated.as_i32() as i64), ID_ROLE));
            assert_eq!(
                model.data(index, ID_ROLE),
                Some(VlcValue::Int(updated.as_i32() as i64))
            );
            assert_eq!(change_spy.count(model), 1);

            // writing the same value again reports no change
            assert!(!model.set_data(index, VlcValue::Int(updated.as_i32() as i64), ID_ROLE));
            assert_eq!(change_spy.count(model), 1);
        }
        self.verify_tester()
    }

    /// Runs the full `TestQtControlListModel` slot suite with `init`/`cleanup` bracketing.
    pub fn run_all(&mut self) -> VlcResult<()> {
        self.init();
        self.test_empty_model()?;
        self.cleanup();

        self.init();
        self.test_set_controls_get_controls()?;
        self.cleanup();

        self.init();
        self.test_insert()?;
        self.cleanup();

        self.init();
        self.test_move()?;
        self.cleanup();

        self.init();
        self.test_remove_and_clear()?;
        self.cleanup();

        self.init();
        self.test_data_id_role()?;
        self.cleanup();

        self.init();
        self.test_set_data()?;
        self.cleanup();

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_test_suite_empty_set_and_insert() {
        let mut suite = TestQtControlListModel::new();
        suite.init();
        suite.test_empty_model().unwrap();
        suite.cleanup();

        suite.init();
        suite.test_set_controls_get_controls().unwrap();
        suite.cleanup();

        suite.init();
        suite.test_insert().unwrap();
        suite.cleanup();
    }

    #[test]
    fn upstream_test_suite_move_and_remove_clear() {
        let mut suite = TestQtControlListModel::new();
        suite.init();
        suite.test_move().unwrap();
        suite.cleanup();

        suite.init();
        suite.test_remove_and_clear().unwrap();
        suite.cleanup();
    }

    #[test]
    fn upstream_test_suite_roles_and_set_data() {
        let mut suite = TestQtControlListModel::new();
        suite.init();
        suite.test_data_id_role().unwrap();
        suite.cleanup();

        suite.init();
        suite.test_set_data().unwrap();
        suite.cleanup();
    }

    #[test]
    fn control_type_alignment_and_bounds_validation() {
        assert_eq!(ControlType::Reserved0x1F.as_i32(), 0x1F);
        assert_eq!(ControlType::Splitter.as_i32(), 0x20);
        assert_eq!(ControlType::Reserved0x2C.as_i32(), 0x2C);
        assert_eq!(ControlType::Reserved0x3F.as_i32(), 0x3F);
        assert_eq!(ControlType::WidgetSpacer.as_i32(), 0x40);
        assert_eq!(ControlType::from_i32(0x21), Some(ControlType::Volume));
        assert_eq!(ControlType::from_i32(0x99), None);

        let mut model = ControlListModel::new();
        assert!(model.set_controls(&[0x99]).is_err());
        assert!(model.remove(0).is_err());
        assert!(model.move_item(0, 0).is_err());
        assert_eq!(model.role_names().get(&ID_ROLE), Some(&"id"));
    }
}
