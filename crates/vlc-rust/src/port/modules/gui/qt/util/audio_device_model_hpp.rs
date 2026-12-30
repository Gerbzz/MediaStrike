//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/audio_device_model.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/util/audio_device_model.hpp`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   compatible with VideoLAN LGPL-2.1-or-later / GPL-2.0-or-later dual-licensed core.
//!
//! Provides `AudioDeviceModel`, a Qt `QAbstractListModel`-style list model exposing
//! available audio output devices (`id`, `name`), current selection state, item flags,
//! role names (`"display"`, `"checked"`), and change-notification tracking in 100%
//! safe pure Rust.

use std::collections::HashMap;

use crate::prelude::*;

/// Qt `Qt::DisplayRole` numeric role identifier.
pub const QT_DISPLAY_ROLE: i32 = 0;

/// Qt `Qt::EditRole` numeric role identifier.
pub const QT_EDIT_ROLE: i32 = 2;

/// Qt `Qt::CheckStateRole` numeric role identifier.
pub const QT_CHECK_STATE_ROLE: i32 = 10;

/// Qt item flags (`Qt::ItemFlags`) relevant to `AudioDeviceModel`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ItemFlags(pub u32);

impl ItemFlags {
    /// Empty item flags (`Qt::NoItemFlags`).
    pub const NO_ITEM_FLAGS: Self = Self(0);

    /// User-checkable item flag (`Qt::ItemIsUserCheckable`).
    pub const ITEM_IS_USER_CHECKABLE: Self = Self(16);

    /// Returns `true` if `flag` bits are all set.
    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }
}

/// Pure-Rust representation of `QModelIndex`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ModelIndex {
    row: isize,
    column: isize,
    valid: bool,
}

impl Default for ModelIndex {
    fn default() -> Self {
        Self::invalid()
    }
}

impl ModelIndex {
    /// Creates an invalid root/empty `ModelIndex` (`QModelIndex()`).
    pub const fn invalid() -> Self {
        Self {
            row: -1,
            column: -1,
            valid: false,
        }
    }

    /// Creates a valid 0-column `ModelIndex` for `row`.
    pub const fn from_row(row: usize) -> Self {
        Self {
            row: row as isize,
            column: 0,
            valid: true,
        }
    }

    /// Creates a valid `ModelIndex` at `(row, column)`.
    pub const fn new(row: usize, column: usize) -> Self {
        Self {
            row: row as isize,
            column: column as isize,
            valid: true,
        }
    }

    /// Returns `true` when this index refers to a valid model item.
    pub const fn is_valid(&self) -> bool {
        self.valid && self.row >= 0 && self.column >= 0
    }

    /// Returns the row index (`-1` when invalid).
    pub const fn row(&self) -> isize {
        self.row
    }

    /// Returns the column index (`-1` when invalid).
    pub const fn column(&self) -> isize {
        self.column
    }
}

/// Change notification emitted when `AudioDeviceModel::update_current` updates
/// the active device (`dataChanged(topLeft, bottomRight, roles)`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DataChangedEvent {
    pub top_left: ModelIndex,
    pub bottom_right: ModelIndex,
    pub roles: Vec<i32>,
}

/// Audio output device descriptor corresponding to paired `m_ids[i]` / `m_names[i]` entries.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AudioDeviceEntry {
    pub id: String,
    pub name: String,
}

impl AudioDeviceEntry {
    /// Creates a new audio device entry with an identifier and human-readable name.
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
        }
    }
}

/// Opaque listener registration handle mirroring `vlc_player_aout_listener_id`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PlayerAoutListenerId(pub u64);

/// Pure-Rust handle mirroring `vlc_player_t *`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlayerHandle {
    pub id: u64,
    pub name: String,
}

impl Default for PlayerHandle {
    fn default() -> Self {
        Self {
            id: 1,
            name: String::from("vlc_player"),
        }
    }
}

/// Pure-Rust handle mirroring `audio_output_t *`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AudioOutputHandle {
    pub id: u64,
    pub selected_device: Option<String>,
}

impl AudioOutputHandle {
    /// Creates a new audio output handle.
    pub fn new(id: u64) -> Self {
        Self {
            id,
            selected_device: None,
        }
    }

    /// Applies an audio device selection (`aout_DeviceSet`).
    pub fn set_device(&mut self, device_id: &str) -> VlcResult<()> {
        self.selected_device = Some(device_id.to_owned());
        Ok(())
    }
}

/// Pure-Rust port of `AudioDeviceModel` (`QAbstractListModel`).
///
/// Mirrors the C++ class declared in `modules/gui/qt/util/audio_device_model.hpp`:
/// - Holds enumerated device entries (`m_inputs`, `m_names`, `m_ids`)
/// - Tracks the current device identifier (`m_current`)
/// - Maintains player/aout/listener associations (`m_player`, `m_aout`, `m_player_aout_listener`)
/// - Implements `flags`, `row_count`, `data`, `set_data`, `update_current`, and `role_names`
#[derive(Debug, Clone, PartialEq)]
pub struct AudioDeviceModel {
    devices: Vec<AudioDeviceEntry>,
    current: String,
    player_aout_listener: Option<PlayerAoutListenerId>,
    aout: Option<AudioOutputHandle>,
    player: PlayerHandle,
    pending_notifications: Vec<DataChangedEvent>,
}

impl AudioDeviceModel {
    /// Constructs a new `AudioDeviceModel` bound to `player` (`AudioDeviceModel(vlc_player_t *, QObject *)`).
    pub fn new(player: PlayerHandle) -> Self {
        Self {
            devices: Vec::new(),
            current: String::new(),
            player_aout_listener: Some(PlayerAoutListenerId(player.id)),
            aout: None,
            player,
            pending_notifications: Vec::new(),
        }
    }

    /// Constructs an `AudioDeviceModel` pre-populated with an audio output handle and device list.
    pub fn with_devices(
        player: PlayerHandle,
        aout: Option<AudioOutputHandle>,
        devices: Vec<AudioDeviceEntry>,
    ) -> Self {
        let listener_id = PlayerAoutListenerId(player.id);
        Self {
            devices,
            current: String::new(),
            player_aout_listener: Some(listener_id),
            aout,
            player,
            pending_notifications: Vec::new(),
        }
    }

    /// Replaces the enumerated device list (`m_inputs`, `m_names`, `m_ids`).
    pub fn set_devices(&mut self, devices: Vec<AudioDeviceEntry>) {
        self.devices = devices;
    }

    /// Returns the enumerated audio output devices.
    pub fn devices(&self) -> &[AudioDeviceEntry] {
        &self.devices
    }

    /// Returns the current device identifier (`m_current`).
    pub fn current_device(&self) -> &str {
        &self.current
    }

    /// Returns the associated player handle (`m_player`).
    pub fn player(&self) -> &PlayerHandle {
        &self.player
    }

    /// Returns the associated audio output handle (`m_aout`), if held.
    pub fn aout(&self) -> Option<&AudioOutputHandle> {
        self.aout.as_ref()
    }

    /// Returns the registered player aout listener identifier (`m_player_aout_listener`).
    pub fn listener_id(&self) -> Option<PlayerAoutListenerId> {
        self.player_aout_listener
    }

    /// Drains pending `dataChanged` events emitted by `update_current`.
    pub fn take_notifications(&mut self) -> Vec<DataChangedEvent> {
        std::mem::take(&mut self.pending_notifications)
    }

    /// Returns `Qt::ItemIsUserCheckable` (`AudioDeviceModel::flags`).
    pub fn flags(&self, _index: &ModelIndex) -> ItemFlags {
        ItemFlags::ITEM_IS_USER_CHECKABLE
    }

    /// Returns the number of rows under `parent` (`AudioDeviceModel::rowCount`).
    ///
    /// A valid `parent` has no children in a flat list model and returns `0`.
    pub fn row_count(&self, parent: &ModelIndex) -> usize {
        if parent.is_valid() {
            return 0;
        }
        self.devices.len()
    }

    /// Returns model data for `index` and `role` (`AudioDeviceModel::data`).
    ///
    /// - `QT_DISPLAY_ROLE`: returns `Some(VlcValue::String(name))`
    /// - `QT_CHECK_STATE_ROLE`: returns `Some(VlcValue::Bool(checked))`, matching
    ///   `(!m_current.isEmpty() && id == m_current) || (m_current.isEmpty() && id.isEmpty())`
    /// - Otherwise returns `None`.
    pub fn data(&self, index: &ModelIndex, role: i32) -> Option<VlcValue> {
        if !index.is_valid() {
            return None;
        }
        let row = usize::try_from(index.row()).ok()?;
        let entry = self.devices.get(row)?;

        match role {
            QT_DISPLAY_ROLE => Some(VlcValue::String(entry.name.clone())),
            QT_CHECK_STATE_ROLE => {
                let is_checked = (!self.current.is_empty() && entry.id == self.current)
                    || (self.current.is_empty() && entry.id.is_empty());
                Some(VlcValue::Bool(is_checked))
            }
            _ => None,
        }
    }

    /// Updates model data for `index` and `role` (`AudioDeviceModel::setData`).
    ///
    /// Accepts `QT_CHECK_STATE_ROLE` with a `VlcValue::Bool` payload (or `QT_EDIT_ROLE`
    /// only if explicitly rejected to match upstream `role != Qt::CheckStateRole`).
    /// When `true`, selects the corresponding device on `m_aout`.
    pub fn set_data(&mut self, index: &ModelIndex, value: &VlcValue, role: i32) -> bool {
        if !index.is_valid() {
            return false;
        }
        let Ok(row) = usize::try_from(index.row()) else {
            return false;
        };
        let Some(entry) = self.devices.get(row) else {
            return false;
        };
        if role != QT_CHECK_STATE_ROLE {
            return false;
        }
        let VlcValue::Bool(select) = value else {
            return false;
        };

        if *select {
            if let Some(aout) = self.aout.as_mut() {
                if aout.set_device(&entry.id).is_err() {
                    return false;
                }
            }
        }
        true
    }

    /// Updates the current active device ID (`AudioDeviceModel::updateCurrent`) and
    /// emits `DataChangedEvent` entries for the previously active and newly active rows.
    pub fn update_current(&mut self, current: impl Into<String>) -> Vec<DataChangedEvent> {
        let next = current.into();
        if next == self.current {
            return Vec::new();
        }

        let previous = std::mem::replace(&mut self.current, next);
        let mut old_index: Option<usize> = None;
        let mut current_index: Option<usize> = None;

        for (i, entry) in self.devices.iter().enumerate() {
            if entry.id == self.current {
                current_index = Some(i);
            }
            if entry.id == previous {
                old_index = Some(i);
            }
        }

        let roles = vec![QT_DISPLAY_ROLE, QT_CHECK_STATE_ROLE];
        let mut events = Vec::new();

        if let Some(old_row) = old_index {
            let idx = ModelIndex::from_row(old_row);
            events.push(DataChangedEvent {
                top_left: idx,
                bottom_right: idx,
                roles: roles.clone(),
            });
        }
        if let Some(curr_row) = current_index {
            let idx = ModelIndex::from_row(curr_row);
            events.push(DataChangedEvent {
                top_left: idx,
                bottom_right: idx,
                roles,
            });
        }

        self.pending_notifications.extend(events.iter().cloned());
        events
    }

    /// Returns the QML role name mapping (`AudioDeviceModel::roleNames`).
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        let mut map = HashMap::with_capacity(2);
        map.insert(QT_DISPLAY_ROLE, "display");
        map.insert(QT_CHECK_STATE_ROLE, "checked");
        map
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_model() -> AudioDeviceModel {
        let devices = vec![
            AudioDeviceEntry::new("", "Default"),
            AudioDeviceEntry::new("alsa_output.pci-0", "Built-in Audio"),
            AudioDeviceEntry::new("alsa_output.usb-1", "USB DAC"),
        ];
        AudioDeviceModel::with_devices(
            PlayerHandle::default(),
            Some(AudioOutputHandle::new(42)),
            devices,
        )
    }

    #[test]
    fn row_count_flags_and_role_names_match_qt_contract() {
        let model = sample_model();

        assert_eq!(model.row_count(&ModelIndex::invalid()), 3);
        assert_eq!(model.row_count(&ModelIndex::from_row(0)), 0);
        assert_eq!(
            model.flags(&ModelIndex::from_row(0)),
            ItemFlags::ITEM_IS_USER_CHECKABLE
        );

        let roles = model.role_names();
        assert_eq!(roles.get(&QT_DISPLAY_ROLE).copied(), Some("display"));
        assert_eq!(roles.get(&QT_CHECK_STATE_ROLE).copied(), Some("checked"));
        assert_eq!(roles.len(), 2);
    }

    #[test]
    fn data_reflects_display_and_empty_default_check_state() {
        let model = sample_model();

        assert_eq!(
            model.data(&ModelIndex::from_row(1), QT_DISPLAY_ROLE),
            Some(VlcValue::String("Built-in Audio".to_owned()))
        );
        assert_eq!(
            model.data(&ModelIndex::from_row(0), QT_CHECK_STATE_ROLE),
            Some(VlcValue::Bool(true))
        );
        assert_eq!(
            model.data(&ModelIndex::from_row(1), QT_CHECK_STATE_ROLE),
            Some(VlcValue::Bool(false))
        );
        assert_eq!(model.data(&ModelIndex::invalid(), QT_DISPLAY_ROLE), None);
        assert_eq!(model.data(&ModelIndex::from_row(99), QT_DISPLAY_ROLE), None);
        assert_eq!(model.data(&ModelIndex::from_row(0), QT_EDIT_ROLE), None);
    }

    #[test]
    fn update_current_tracks_transitions_and_emits_changed_indices() {
        let mut model = sample_model();

        let no_op = model.update_current("");
        assert!(no_op.is_empty());

        let events = model.update_current("alsa_output.usb-1");
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].top_left, ModelIndex::from_row(0));
        assert_eq!(events[1].top_left, ModelIndex::from_row(2));
        assert_eq!(
            events[1].roles,
            vec![QT_DISPLAY_ROLE, QT_CHECK_STATE_ROLE]
        );
        assert_eq!(
            model.data(&ModelIndex::from_row(0), QT_CHECK_STATE_ROLE),
            Some(VlcValue::Bool(false))
        );
        assert_eq!(
            model.data(&ModelIndex::from_row(2), QT_CHECK_STATE_ROLE),
            Some(VlcValue::Bool(true))
        );
        assert_eq!(model.take_notifications().len(), 2);
        assert!(model.take_notifications().is_empty());
    }

    #[test]
    fn set_data_validates_inputs_and_selects_device_on_aout() {
        let mut model = sample_model();

        assert!(!model.set_data(
            &ModelIndex::invalid(),
            &VlcValue::Bool(true),
            QT_CHECK_STATE_ROLE
        ));
        assert!(!model.set_data(
            &ModelIndex::from_row(1),
            &VlcValue::Bool(true),
            QT_EDIT_ROLE
        ));
        assert!(!model.set_data(
            &ModelIndex::from_row(1),
            &VlcValue::Int(1),
            QT_CHECK_STATE_ROLE
        ));

        assert!(model.set_data(
            &ModelIndex::from_row(1),
            &VlcValue::Bool(false),
            QT_CHECK_STATE_ROLE
        ));
        assert_eq!(
            model.aout().and_then(|a| a.selected_device.as_deref()),
            None
        );

        assert!(model.set_data(
            &ModelIndex::from_row(1),
            &VlcValue::Bool(true),
            QT_CHECK_STATE_ROLE
        ));
        assert_eq!(
            model.aout().and_then(|a| a.selected_device.as_deref()),
            Some("alsa_output.pci-0")
        );
    }
}
