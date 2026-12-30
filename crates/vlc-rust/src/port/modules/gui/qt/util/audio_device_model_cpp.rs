//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/audio_device_model.cpp`
//! (and its paired declaration `modules/gui/qt/util/audio_device_model.hpp`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Upstream license: GPL-2.0-or-later (compatible with crate-level LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! Implements the Qt list model (`AudioDeviceModel`) backing VLC's audio output
//! device selector, including player `aout` listener lifecycle management,
//! queued cross-thread device-change notifications, role metadata, and
//! `DisplayRole` / `CheckStateRole` queries and updates.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Qt `Qt::DisplayRole` numeric identifier.
pub const QT_DISPLAY_ROLE: i32 = 0;
/// Qt `Qt::EditRole` numeric identifier.
pub const QT_EDIT_ROLE: i32 = 2;
/// Qt `Qt::CheckStateRole` numeric identifier.
pub const QT_CHECK_STATE_ROLE: i32 = 10;

/// Qt `Qt::NoItemFlags` bitmask.
pub const QT_ITEM_NO_FLAGS: u32 = 0;
/// Qt `Qt::ItemIsUserCheckable` bitmask (`0x0010`).
pub const QT_ITEM_IS_USER_CHECKABLE: u32 = 16;

/// Role names returned by `AudioDeviceModel::role_names`.
pub const ROLE_NAME_DISPLAY: &[u8] = b"display";
pub const ROLE_NAME_CHECKED: &[u8] = b"checked";

/// Item data role mirroring `Qt::ItemDataRole`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ItemRole {
    Display,
    Edit,
    CheckState,
    Other(i32),
}

impl From<i32> for ItemRole {
    fn from(value: i32) -> Self {
        match value {
            QT_DISPLAY_ROLE => Self::Display,
            QT_EDIT_ROLE => Self::Edit,
            QT_CHECK_STATE_ROLE => Self::CheckState,
            other => Self::Other(other),
        }
    }
}

impl From<ItemRole> for i32 {
    fn from(role: ItemRole) -> Self {
        match role {
            ItemRole::Display => QT_DISPLAY_ROLE,
            ItemRole::Edit => QT_EDIT_ROLE,
            ItemRole::CheckState => QT_CHECK_STATE_ROLE,
            ItemRole::Other(v) => v,
        }
    }
}

/// Bitmask of item interaction flags mirroring `Qt::ItemFlags`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ItemFlags(pub u32);

impl ItemFlags {
    pub const NO_FLAGS: Self = Self(QT_ITEM_NO_FLAGS);
    pub const IS_USER_CHECKABLE: Self = Self(QT_ITEM_IS_USER_CHECKABLE);

    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }
}

/// Model index mirroring `QModelIndex` for a flat 1-D list model.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ModelIndex {
    row: Option<usize>,
}

impl ModelIndex {
    /// Returns an invalid `QModelIndex`.
    pub const fn invalid() -> Self {
        Self { row: None }
    }

    /// Returns a valid `QModelIndex` pointing at `row`.
    pub const fn from_row(row: usize) -> Self {
        Self { row: Some(row) }
    }

    /// Equivalent to `QModelIndex::isValid()`.
    pub const fn is_valid(&self) -> bool {
        self.row.is_some()
    }

    /// Equivalent to `QModelIndex::row()`, returning `None` when invalid.
    pub const fn row(&self) -> Option<usize> {
        self.row
    }
}

/// Notification emitted when an item's display or check state changes
/// (mirrors `QAbstractItemModel::dataChanged`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DataChangedEvent {
    pub top_left: ModelIndex,
    pub bottom_right: ModelIndex,
    pub roles: Vec<ItemRole>,
}

/// Single audio output device entry (`m_ids[i]` and `m_names[i]`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioDeviceEntry {
    pub id: String,
    pub name: String,
}

impl AudioDeviceEntry {
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
        }
    }
}

/// Opaque handle representing a held `audio_output_t *`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct AudioOutputHandle(pub u64);

/// Opaque handle representing `vlc_player_aout_listener_id *`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PlayerAoutListenerId(pub u64);

/// Thread-safe queued notifier mirroring `QMetaObject::invokeMethod(..., Qt::QueuedConnection)`.
#[derive(Debug, Clone, Default)]
pub struct QueuedDeviceNotifier {
    pending: Arc<Mutex<VecDeque<String>>>,
}

impl QueuedDeviceNotifier {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `on_player_aout_device_changed(audio_output_t *, const char *device, void *data)`.
    ///
    /// Enqueues the UTF-8 device name (treating `None` / null as `""`) to be
    /// applied on the model thread via `AudioDeviceModel::process_queued_updates`.
    pub fn on_player_aout_device_changed(&self, device: Option<&str>) {
        let device_str = device.unwrap_or("").to_owned();
        if let Ok(mut guard) = self.pending.lock() {
            guard.push_back(device_str);
        }
    }

    /// Drains all queued device-change strings in FIFO order.
    pub fn drain(&self) -> Vec<String> {
        match self.pending.lock() {
            Ok(mut guard) => guard.drain(..).collect(),
            Err(poisoned) => poisoned.into_inner().drain(..).collect(),
        }
    }

    /// Returns the number of queued updates waiting to be flushed.
    pub fn pending_len(&self) -> usize {
        match self.pending.lock() {
            Ok(guard) => guard.len(),
            Err(poisoned) => poisoned.into_inner().len(),
        }
    }
}

/// Standalone callback function matching the upstream `vlc_player_aout_cbs::on_device_changed`
/// signature adaptation.
pub fn on_player_aout_device_changed(
    _aout: Option<AudioOutputHandle>,
    device: Option<&str>,
    notifier: &QueuedDeviceNotifier,
) {
    notifier.on_player_aout_device_changed(device);
}

/// Abstraction over the `vlc_player` + `audio_output` C APIs consumed by `AudioDeviceModel`.
pub trait PlayerAoutBackend {
    /// Mirrors `vlc_player_Lock(m_player)` / `vlc_player_locker` entry.
    fn lock_player(&mut self);

    /// Mirrors `vlc_player_Unlock(m_player)` / `vlc_player_locker` exit.
    fn unlock_player(&mut self);

    /// Mirrors `vlc_player_aout_AddListener(m_player, &player_aout_cbs, this)`.
    fn add_aout_listener(
        &mut self,
        notifier: QueuedDeviceNotifier,
    ) -> Option<PlayerAoutListenerId>;

    /// Mirrors `vlc_player_aout_RemoveListener(m_player, m_player_aout_listener)`.
    fn remove_aout_listener(&mut self, listener_id: PlayerAoutListenerId);

    /// Mirrors `vlc_player_aout_Hold(m_player)`.
    fn hold_aout(&mut self) -> Option<AudioOutputHandle>;

    /// Mirrors `aout_Release(m_aout)`.
    fn release_aout(&mut self, aout: AudioOutputHandle);

    /// Mirrors `aout_DevicesList(m_aout, &m_ids, &m_names)`.
    fn list_devices(&self, aout: AudioOutputHandle) -> Vec<AudioDeviceEntry>;

    /// Mirrors `aout_DeviceSet(m_aout, m_ids[row])`.
    fn set_device(&mut self, aout: AudioOutputHandle, device_id: &str) -> VlcResult<()>;
}

/// Simple in-memory backend for standalone model construction and deterministic tests.
#[derive(Debug, Default)]
pub struct StaticAoutBackend {
    pub devices: Vec<AudioDeviceEntry>,
    pub has_aout: bool,
    pub locked: bool,
    pub listener_registered: bool,
    pub listener_removed: bool,
    pub aout_held: bool,
    pub aout_released: bool,
    pub last_set_device: Option<String>,
    pub notifier: Option<QueuedDeviceNotifier>,
}

impl StaticAoutBackend {
    pub fn with_devices(devices: Vec<AudioDeviceEntry>) -> Self {
        Self {
            devices,
            has_aout: true,
            ..Self::default()
        }
    }
}

impl PlayerAoutBackend for StaticAoutBackend {
    fn lock_player(&mut self) {
        self.locked = true;
    }

    fn unlock_player(&mut self) {
        self.locked = false;
    }

    fn add_aout_listener(
        &mut self,
        notifier: QueuedDeviceNotifier,
    ) -> Option<PlayerAoutListenerId> {
        self.listener_registered = true;
        self.notifier = Some(notifier);
        Some(PlayerAoutListenerId(1))
    }

    fn remove_aout_listener(&mut self, _listener_id: PlayerAoutListenerId) {
        self.listener_removed = true;
    }

    fn hold_aout(&mut self) -> Option<AudioOutputHandle> {
        if self.has_aout {
            self.aout_held = true;
            Some(AudioOutputHandle(1))
        } else {
            None
        }
    }

    fn release_aout(&mut self, _aout: AudioOutputHandle) {
        self.aout_released = true;
    }

    fn list_devices(&self, _aout: AudioOutputHandle) -> Vec<AudioDeviceEntry> {
        self.devices.clone()
    }

    fn set_device(&mut self, _aout: AudioOutputHandle, device_id: &str) -> VlcResult<()> {
        self.last_set_device = Some(device_id.to_owned());
        Ok(())
    }
}

/// Pure-Rust port of `AudioDeviceModel` (`QAbstractListModel` subclass in Qt).
pub struct AudioDeviceModel {
    devices: Vec<AudioDeviceEntry>,
    current: String,
    player_aout_listener: Option<PlayerAoutListenerId>,
    aout: Option<AudioOutputHandle>,
    notifier: QueuedDeviceNotifier,
    backend: Box<dyn PlayerAoutBackend>,
}

impl AudioDeviceModel {
    /// Constructs a new `AudioDeviceModel` bound to `backend`, mirroring
    /// `AudioDeviceModel::AudioDeviceModel(vlc_player_t *player, QObject *parent)`.
    pub fn new(mut backend: Box<dyn PlayerAoutBackend>) -> Self {
        let notifier = QueuedDeviceNotifier::new();

        backend.lock_player();
        let player_aout_listener = backend.add_aout_listener(notifier.clone());
        backend.unlock_player();

        let aout = backend.hold_aout();
        let devices = match aout {
            Some(handle) => backend.list_devices(handle),
            None => Vec::new(),
        };

        Self {
            devices,
            current: String::new(),
            player_aout_listener,
            aout,
            notifier,
            backend,
        }
    }

    /// Convenience constructor over a static list of audio devices.
    pub fn from_devices(devices: Vec<AudioDeviceEntry>) -> Self {
        Self::new(Box::new(StaticAoutBackend::with_devices(devices)))
    }

    /// Returns a handle to the queued device-change notifier for callbacks.
    pub fn notifier(&self) -> QueuedDeviceNotifier {
        self.notifier.clone()
    }

    /// Returns the currently selected device ID (`m_current`).
    pub fn current_device(&self) -> &str {
        &self.current
    }

    /// Returns the immutable list of discovered audio devices.
    pub fn devices(&self) -> &[AudioDeviceEntry] {
        &self.devices
    }

    /// Returns read-only access to the underlying backend.
    pub fn backend(&self) -> &dyn PlayerAoutBackend {
        &*self.backend
    }

    /// Drains any queued `on_player_aout_device_changed` events and applies
    /// `update_current` for each, returning all emitted `DataChangedEvent`s.
    pub fn process_queued_updates(&mut self) -> Vec<DataChangedEvent> {
        let pending = self.notifier.drain();
        let mut events = Vec::new();
        for device in pending {
            events.extend(self.update_current(&device));
        }
        events
    }

    /// Mirrors `Qt::ItemFlags AudioDeviceModel::flags(const QModelIndex &) const`.
    pub fn flags(&self, _index: &ModelIndex) -> ItemFlags {
        ItemFlags::IS_USER_CHECKABLE
    }

    /// Mirrors `int AudioDeviceModel::rowCount(const QModelIndex &parent) const`.
    pub fn row_count(&self, parent: &ModelIndex) -> usize {
        if parent.is_valid() {
            return 0;
        }
        self.devices.len()
    }

    /// Mirrors `QVariant AudioDeviceModel::data(const QModelIndex &index, int role) const`.
    pub fn data(&self, index: &ModelIndex, role: impl Into<ItemRole>) -> VlcValue {
        if !index.is_valid() {
            return VlcValue::Void;
        }
        let Some(row) = index.row() else {
            return VlcValue::Void;
        };
        let Some(entry) = self.devices.get(row) else {
            return VlcValue::Void;
        };

        match role.into() {
            ItemRole::Display => VlcValue::String(entry.name.clone()),
            ItemRole::CheckState => {
                let checked = (!self.current.is_empty() && entry.id == self.current)
                    || (self.current.is_empty() && entry.id.is_empty());
                VlcValue::Bool(checked)
            }
            _ => VlcValue::Void,
        }
    }

    /// Mirrors `bool AudioDeviceModel::setData(const QModelIndex &index, const QVariant &value, int role)`.
    pub fn set_data(
        &mut self,
        index: &ModelIndex,
        value: &VlcValue,
        role: impl Into<ItemRole>,
    ) -> bool {
        if !index.is_valid() {
            return false;
        }
        let Some(row) = index.row() else {
            return false;
        };
        if row >= self.devices.len() {
            return false;
        }
        if role.into() != ItemRole::CheckState {
            return false;
        }
        let Some(select) = value_to_bool(value) else {
            return false;
        };

        if select {
            if let Some(aout) = self.aout {
                let _ = self.backend.set_device(aout, &self.devices[row].id);
            }
        }
        true
    }

    /// Mirrors `void AudioDeviceModel::updateCurrent(QString current)`.
    ///
    /// Updates `m_current` if changed and returns the `DataChangedEvent`s that
    /// Qt's `emit dataChanged(...)` would broadcast for the previous and new rows.
    pub fn update_current(&mut self, current: impl Into<String>) -> Vec<DataChangedEvent> {
        let next = current.into();
        if next == self.current {
            return Vec::new();
        }
        let old = std::mem::replace(&mut self.current, next);

        let mut old_index: Option<usize> = None;
        let mut current_index: Option<usize> = None;

        for (i, entry) in self.devices.iter().enumerate() {
            if entry.id == self.current {
                current_index = Some(i);
            }
            if entry.id == old {
                old_index = Some(i);
            }
        }

        let roles = vec![ItemRole::Display, ItemRole::CheckState];
        let mut events = Vec::with_capacity(2);
        if let Some(idx) = old_index {
            let model_idx = ModelIndex::from_row(idx);
            events.push(DataChangedEvent {
                top_left: model_idx,
                bottom_right: model_idx,
                roles: roles.clone(),
            });
        }
        if let Some(idx) = current_index {
            let model_idx = ModelIndex::from_row(idx);
            events.push(DataChangedEvent {
                top_left: model_idx,
                bottom_right: model_idx,
                roles,
            });
        }
        events
    }

    /// Mirrors `QHash<int, QByteArray> AudioDeviceModel::roleNames() const`.
    pub fn role_names(&self) -> HashMap<i32, &'static [u8]> {
        let mut map = HashMap::with_capacity(2);
        map.insert(QT_DISPLAY_ROLE, ROLE_NAME_DISPLAY);
        map.insert(QT_CHECK_STATE_ROLE, ROLE_NAME_CHECKED);
        map
    }
}

impl Drop for AudioDeviceModel {
    /// Mirrors `AudioDeviceModel::~AudioDeviceModel()`.
    fn drop(&mut self) {
        self.devices.clear();

        self.backend.lock_player();
        if let Some(listener_id) = self.player_aout_listener.take() {
            self.backend.remove_aout_listener(listener_id);
        }
        self.backend.unlock_player();

        if let Some(aout) = self.aout.take() {
            self.backend.release_aout(aout);
        }
    }
}

/// Converts a `VlcValue` to `bool` using `QVariant::canConvert<bool>()` / `toBool()` semantics.
fn value_to_bool(value: &VlcValue) -> Option<bool> {
    match value {
        VlcValue::Bool(b) => Some(*b),
        VlcValue::Int(i) => Some(*i != 0),
        VlcValue::Float(f) => Some(*f != 0.0),
        VlcValue::String(s) => Some(
            !s.is_empty() && !s.eq_ignore_ascii_case("false") && s != "0",
        ),
        VlcValue::Coords { .. } | VlcValue::Void => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct TrackingBackend {
        inner: StaticAoutBackend,
        set_calls: Arc<Mutex<Vec<String>>>,
        released: Arc<AtomicBool>,
        removed: Arc<AtomicBool>,
    }

    impl PlayerAoutBackend for TrackingBackend {
        fn lock_player(&mut self) {
            self.inner.lock_player();
        }

        fn unlock_player(&mut self) {
            self.inner.unlock_player();
        }

        fn add_aout_listener(
            &mut self,
            notifier: QueuedDeviceNotifier,
        ) -> Option<PlayerAoutListenerId> {
            self.inner.add_aout_listener(notifier)
        }

        fn remove_aout_listener(&mut self, listener_id: PlayerAoutListenerId) {
            self.inner.remove_aout_listener(listener_id);
            self.removed.store(true, Ordering::SeqCst);
        }

        fn hold_aout(&mut self) -> Option<AudioOutputHandle> {
            self.inner.hold_aout()
        }

        fn release_aout(&mut self, aout: AudioOutputHandle) {
            self.inner.release_aout(aout);
            self.released.store(true, Ordering::SeqCst);
        }

        fn list_devices(&self, aout: AudioOutputHandle) -> Vec<AudioDeviceEntry> {
            self.inner.list_devices(aout)
        }

        fn set_device(&mut self, aout: AudioOutputHandle, device_id: &str) -> VlcResult<()> {
            self.set_calls
                .lock()
                .expect("set_calls mutex")
                .push(device_id.to_owned());
            self.inner.set_device(aout, device_id)
        }
    }

    fn sample_devices() -> Vec<AudioDeviceEntry> {
        vec![
            AudioDeviceEntry::new("", "Default"),
            AudioDeviceEntry::new("alsa_hdmi", "HDMI Stereo"),
            AudioDeviceEntry::new("usb_dac", "USB DAC"),
        ]
    }

    #[test]
    fn flags_row_count_and_role_names_match_upstream() {
        let model = AudioDeviceModel::from_devices(sample_devices());
        assert_eq!(model.flags(&ModelIndex::invalid()), ItemFlags::IS_USER_CHECKABLE);
        assert_eq!(model.row_count(&ModelIndex::invalid()), 3);
        assert_eq!(model.row_count(&ModelIndex::from_row(0)), 0);

        let roles = model.role_names();
        assert_eq!(roles.get(&QT_DISPLAY_ROLE), Some(&ROLE_NAME_DISPLAY));
        assert_eq!(roles.get(&QT_CHECK_STATE_ROLE), Some(&ROLE_NAME_CHECKED));
        assert_eq!(roles.len(), 2);
    }

    #[test]
    fn data_queries_display_and_default_empty_check_state() {
        let model = AudioDeviceModel::from_devices(sample_devices());

        assert_eq!(model.data(&ModelIndex::invalid(), ItemRole::Display), VlcValue::Void);
        assert_eq!(model.data(&ModelIndex::from_row(99), ItemRole::Display), VlcValue::Void);
        assert_eq!(
            model.data(&ModelIndex::from_row(1), ItemRole::Display),
            VlcValue::String("HDMI Stereo".to_owned())
        );
        assert_eq!(
            model.data(&ModelIndex::from_row(0), ItemRole::CheckState),
            VlcValue::Bool(true)
        );
        assert_eq!(
            model.data(&ModelIndex::from_row(1), ItemRole::CheckState),
            VlcValue::Bool(false)
        );
        assert_eq!(model.data(&ModelIndex::from_row(1), ItemRole::Edit), VlcValue::Void);
    }

    #[test]
    fn update_current_and_queued_callback_emit_expected_events() {
        let mut model = AudioDeviceModel::from_devices(sample_devices());
        let notifier = model.notifier();

        on_player_aout_device_changed(Some(AudioOutputHandle(1)), Some("usb_dac"), &notifier);
        assert_eq!(notifier.pending_len(), 1);

        let events = model.process_queued_updates();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].top_left, ModelIndex::from_row(0));
        assert_eq!(events[1].top_left, ModelIndex::from_row(2));
        assert_eq!(events[0].roles, vec![ItemRole::Display, ItemRole::CheckState]);
        assert_eq!(
            model.data(&ModelIndex::from_row(0), ItemRole::CheckState),
            VlcValue::Bool(false)
        );
        assert_eq!(
            model.data(&ModelIndex::from_row(2), ItemRole::CheckState),
            VlcValue::Bool(true)
        );

        // Duplicate update with same device produces no events.
        assert!(model.update_current("usb_dac").is_empty());
    }

    #[test]
    fn set_data_validates_inputs_and_dispatches_aout_device_set() {
        let set_calls = Arc::new(Mutex::new(Vec::new()));
        let released = Arc::new(AtomicBool::new(false));
        let removed = Arc::new(AtomicBool::new(false));

        let backend = TrackingBackend {
            inner: StaticAoutBackend::with_devices(sample_devices()),
            set_calls: Arc::clone(&set_calls),
            released: Arc::clone(&released),
            removed: Arc::clone(&removed),
        };

        {
            let mut model = AudioDeviceModel::new(Box::new(backend));
            assert!(!model.set_data(&ModelIndex::invalid(), &VlcValue::Bool(true), ItemRole::CheckState));
            assert!(!model.set_data(&ModelIndex::from_row(5), &VlcValue::Bool(true), ItemRole::CheckState));
            assert!(!model.set_data(&ModelIndex::from_row(1), &VlcValue::Bool(true), ItemRole::Display));
            assert!(!model.set_data(&ModelIndex::from_row(1), &VlcValue::Void, ItemRole::CheckState));

            assert!(model.set_data(&ModelIndex::from_row(1), &VlcValue::Bool(false), ItemRole::CheckState));
            assert!(set_calls.lock().expect("set_calls").is_empty());

            assert!(model.set_data(&ModelIndex::from_row(1), &VlcValue::Bool(true), ItemRole::CheckState));
            assert_eq!(
                *set_calls.lock().expect("set_calls"),
                vec!["alsa_hdmi".to_owned()]
            );
        }

        assert!(removed.load(Ordering::SeqCst));
        assert!(released.load(Ordering::SeqCst));
    }

    #[test]
    fn model_without_aout_has_zero_rows() {
        let backend = StaticAoutBackend {
            devices: sample_devices(),
            has_aout: false,
            ..StaticAoutBackend::default()
        };
        let model = AudioDeviceModel::new(Box::new(backend));
        assert_eq!(model.row_count(&ModelIndex::invalid()), 0);
        assert!(model.devices().is_empty());
    }
}
