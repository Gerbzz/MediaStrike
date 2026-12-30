//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/renderer_manager.cpp`
//! (and its paired class contract from `modules/gui/qt/util/renderer_manager.hpp`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/util/renderer_manager.cpp`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per VideoLAN VLC dual/module licensing)
//!
//! Manages VLC renderer discovery (`vlc_renderer_discovery_t`), tracks discovered
//! `vlc_renderer_item_t` entries across 20-second scan windows with two-pass stale
//! item eviction, synchronizes active renderer selection with `vlc_player_t`, and
//! exposes a Qt `QAbstractListModel`-equivalent list model interface and event stream.

use std::collections::HashMap;
use std::sync::Arc;

use crate::prelude::*;

/// Renderer item capability flag: renderer supports audio (`VLC_RENDERER_CAN_AUDIO`).
pub const VLC_RENDERER_CAN_AUDIO: u32 = 0x0001;

/// Renderer item capability flag: renderer supports video (`VLC_RENDERER_CAN_VIDEO`).
pub const VLC_RENDERER_CAN_VIDEO: u32 = 0x0002;

/// Default renderer discovery scan duration in seconds (`d->m_scan_remain = 20`).
pub const SCAN_TIMEOUT_SECONDS: u32 = 20;

/// Countdown timer interval in milliseconds (`d->m_stop_scan_timer.setInterval(1000)`).
pub const SCAN_TIMER_INTERVAL_MS: u32 = 1_000;

/// Countdown timer interval expressed in VLC ticks.
pub const SCAN_TIMER_INTERVAL_TICK: VlcTick = vlc_tick_from_ms(SCAN_TIMER_INTERVAL_MS as i64);

/// Default fallback icon URI for video-capable renderers.
pub const DEFAULT_VIDEO_ICON_URI: &str = "qrc://menu/movie.svg";

/// Default fallback icon URI for audio-only renderers.
pub const DEFAULT_AUDIO_ICON_URI: &str = "qrc://menu/music.svg";

/// Qt `Qt::DisplayRole` constant.
pub const QT_DISPLAY_ROLE: i32 = 0;

/// Qt `Qt::DecorationRole` constant.
pub const QT_DECORATION_ROLE: i32 = 1;

/// Qt `Qt::CheckStateRole` constant.
pub const QT_CHECK_STATE_ROLE: i32 = 10;

/// Qt `Qt::UserRole` constant.
pub const QT_USER_ROLE: i32 = 0x0100;

/// Qt `Qt::CheckState` values returned for `Qt::CheckStateRole`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum CheckState {
    Unchecked = 0,
    PartiallyChecked = 1,
    Checked = 2,
}

/// Renderer discovery manager status (`RendererManager::RendererStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum RendererStatus {
    Failed = -2,
    #[default]
    Idle = -1,
    Running = 0,
}

/// Model item roles (`RendererManager::Roles`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum RendererRole {
    Name = QT_USER_ROLE,
    Type = QT_USER_ROLE + 1,
    DemuxFilter = QT_USER_ROLE + 2,
    Sout = QT_USER_ROLE + 3,
    IconUri = QT_USER_ROLE + 4,
    Flags = QT_USER_ROLE + 5,
    Selected = QT_USER_ROLE + 6,
}

impl RendererRole {
    /// Convert a raw Qt role integer into a `RendererRole`, if it matches one of
    /// `RendererManager::Roles`.
    pub const fn from_raw(role: i32) -> Option<Self> {
        match role {
            x if x == Self::Name as i32 => Some(Self::Name),
            x if x == Self::Type as i32 => Some(Self::Type),
            x if x == Self::DemuxFilter as i32 => Some(Self::DemuxFilter),
            x if x == Self::Sout as i32 => Some(Self::Sout),
            x if x == Self::IconUri as i32 => Some(Self::IconUri),
            x if x == Self::Flags as i32 => Some(Self::Flags),
            x if x == Self::Selected as i32 => Some(Self::Selected),
            _ => None,
        }
    }

    /// Return the raw Qt role integer value.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }
}

/// Typed value returned by `RendererManager::data`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum RendererData {
    Text(String),
    Flags(u32),
    Bool(bool),
    CheckState(CheckState),
}

/// Input value accepted by `RendererManager::set_data`.
#[derive(Debug, Clone, PartialEq)]
pub enum RendererInput {
    Bool(bool),
    CheckState(CheckState),
    Vlc(VlcValue),
}

impl RendererInput {
    /// Convert the input into a `bool` using `QVariant::canConvert<bool>()` semantics
    /// for boolean, integer, and check-state values.
    pub fn to_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            Self::CheckState(cs) => Some(*cs != CheckState::Unchecked),
            Self::Vlc(VlcValue::Bool(b)) => Some(*b),
            Self::Vlc(VlcValue::Int(i)) => Some(*i != 0),
            Self::Vlc(VlcValue::String(s)) => match s.trim().to_ascii_lowercase().as_str() {
                "true" | "1" => Some(true),
                "false" | "0" | "" => Some(false),
                _ => None,
            },
            _ => None,
        }
    }
}

impl From<bool> for RendererInput {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<CheckState> for RendererInput {
    fn from(value: CheckState) -> Self {
        Self::CheckState(value)
    }
}

impl From<VlcValue> for RendererInput {
    fn from(value: VlcValue) -> Self {
        Self::Vlc(value)
    }
}

/// Pure-Rust representation of `vlc_renderer_item_t`, managed via `Arc<RendererItem>`
/// (equivalent to upstream `RendererItemPtr` / `vlc_shared_data_ptr`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RendererItem {
    pub name: String,
    pub renderer_type: String,
    pub demux_filter: Option<String>,
    pub sout: String,
    pub icon_uri: Option<String>,
    pub flags: u32,
}

impl RendererItem {
    /// Construct a new renderer item.
    pub fn new(
        renderer_type: impl Into<String>,
        name: impl Into<String>,
        sout: impl Into<String>,
        demux_filter: Option<String>,
        icon_uri: Option<String>,
        flags: u32,
    ) -> Self {
        Self {
            name: name.into(),
            renderer_type: renderer_type.into(),
            demux_filter,
            sout: sout.into(),
            icon_uri,
            flags,
        }
    }

    /// Human-readable renderer name (`vlc_renderer_item_name`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Renderer type string, e.g. `"chromecast"` (`vlc_renderer_item_type`).
    pub fn renderer_type(&self) -> &str {
        &self.renderer_type
    }

    /// Demux filter associated with the renderer (`vlc_renderer_item_demux_filter`).
    pub fn demux_filter(&self) -> Option<&str> {
        self.demux_filter.as_deref()
    }

    /// Stream output (`sout`) chain string (`vlc_renderer_item_sout`).
    pub fn sout(&self) -> &str {
        &self.sout
    }

    /// Optional icon URI (`vlc_renderer_item_icon_uri`).
    pub fn icon_uri(&self) -> Option<&str> {
        self.icon_uri.as_deref()
    }

    /// Capability bitmask (`vlc_renderer_item_flags`).
    pub fn flags(&self) -> u32 {
        self.flags
    }

    /// Compute the deduplication key (`getItemKey`: `"%1-%2"` of `type` and `sout`).
    pub fn key(&self) -> String {
        format!("{}-{}", self.renderer_type, self.sout)
    }
}

/// Entry stored in `RendererManager` (`struct ItemEntry`).
#[derive(Debug, Clone)]
pub struct ItemEntry {
    pub render_item: Arc<RendererItem>,
    /// Tracks whether this item was seen during the active 20-second scan.
    /// Items kept from a previous scan have `current_scan = false` and are
    /// evicted on the next `StopScan()` if not rediscovered.
    pub current_scan: bool,
}

impl ItemEntry {
    /// Create a new `ItemEntry`.
    pub fn new(render_item: Arc<RendererItem>, current_scan: bool) -> Self {
        Self {
            render_item,
            current_scan,
        }
    }
}

/// Descriptor for an available renderer discovery module (`vlc_rd_get_names`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RendererDiscoveryDescriptor {
    pub name: String,
    pub longname: String,
}

/// Active renderer discovery instance handle (`vlc_renderer_discovery_t`).
pub trait RendererDiscoveryHandle: Send + Sync {
    /// Module name of this discovery service.
    fn name(&self) -> &str;
}

/// Backend abstraction for enumerating and starting VLC renderer discovery services
/// (`vlc_rd_get_names`, `vlc_rd_new`, `vlc_rd_release`).
pub trait RendererDiscoveryBackend: Send + Sync {
    /// List available renderer discovery services. Returning `Err` triggers
    /// `RendererStatus::Failed` in `start_scan()`.
    fn get_names(&mut self) -> VlcResult<Vec<RendererDiscoveryDescriptor>>;

    /// Start a specific renderer discovery service by module name.
    fn start_discovery(&mut self, name: &str) -> Option<Box<dyn RendererDiscoveryHandle>>;
}

/// Default no-op discovery backend returning an empty list of services.
#[derive(Debug, Default)]
pub struct NullDiscoveryBackend;

impl RendererDiscoveryBackend for NullDiscoveryBackend {
    fn get_names(&mut self) -> VlcResult<Vec<RendererDiscoveryDescriptor>> {
        Ok(Vec::new())
    }

    fn start_discovery(&mut self, _name: &str) -> Option<Box<dyn RendererDiscoveryHandle>> {
        None
    }
}

/// Backend abstraction for `vlc_player_SetRenderer` synchronization.
pub trait PlayerRendererBackend: Send + Sync {
    /// Set or clear (`None`) the active renderer on the underlying player.
    fn set_renderer(&mut self, item: Option<&Arc<RendererItem>>) -> VlcResult<()>;
}

/// Default in-memory `PlayerRendererBackend` tracking the active renderer item.
#[derive(Debug, Default)]
pub struct InMemoryPlayerBackend {
    pub current: Option<Arc<RendererItem>>,
}

impl PlayerRendererBackend for InMemoryPlayerBackend {
    fn set_renderer(&mut self, item: Option<&Arc<RendererItem>>) -> VlcResult<()> {
        self.current = item.cloned();
        Ok(())
    }
}

/// Qt model and property change notifications emitted by `RendererManager`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum RendererModelEvent {
    BeginInsertRows { first: usize, last: usize },
    EndInsertRows,
    BeginRemoveRows { first: usize, last: usize },
    EndRemoveRows,
    DataChanged { row: usize, roles: Vec<i32> },
    StatusChanged(RendererStatus),
    ScanRemainChanged(u32),
    UseRendererChanged(bool),
}

/// Timer state mirroring `QTimer m_stop_scan_timer`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
struct ScanTimerState {
    active: bool,
    interval_ms: u32,
}

/// Pure-Rust port of `RendererManager` (`modules/gui/qt/util/renderer_manager.cpp`).
pub struct RendererManager {
    status: RendererStatus,
    rds: Vec<Box<dyn RendererDiscoveryHandle>>,
    items_index: Vec<String>,
    items: HashMap<String, ItemEntry>,
    selected_item: Option<Arc<RendererItem>>,
    stop_scan_timer: ScanTimerState,
    scan_remain: u32,
    discovery_backend: Box<dyn RendererDiscoveryBackend>,
    player_backend: Box<dyn PlayerRendererBackend>,
    events: Vec<RendererModelEvent>,
}

impl Default for RendererManager {
    fn default() -> Self {
        Self::new()
    }
}

impl RendererManager {
    /// Construct a `RendererManager` with default in-memory discovery and player backends.
    pub fn new() -> Self {
        Self::with_backends(
            Box::new(NullDiscoveryBackend),
            Box::new(InMemoryPlayerBackend::default()),
        )
    }

    /// Construct a `RendererManager` with custom discovery and player backends.
    pub fn with_backends(
        discovery_backend: Box<dyn RendererDiscoveryBackend>,
        player_backend: Box<dyn PlayerRendererBackend>,
    ) -> Self {
        Self {
            status: RendererStatus::Idle,
            rds: Vec::new(),
            items_index: Vec::new(),
            items: HashMap::new(),
            selected_item: None,
            stop_scan_timer: ScanTimerState::default(),
            scan_remain: 0,
            discovery_backend,
            player_backend,
            events: Vec::new(),
        }
    }

    /// Drain and return all emitted model/property events since the last drain.
    pub fn drain_events(&mut self) -> Vec<RendererModelEvent> {
        std::mem::take(&mut self.events)
    }

    /// Peek at the currently buffered model/property events.
    pub fn events(&self) -> &[RendererModelEvent] {
        &self.events
    }

    /// Remaining scan countdown in seconds (`getScanRemain`).
    pub fn scan_remain(&self) -> u32 {
        self.scan_remain
    }

    /// Current manager status (`getStatus`).
    pub fn status(&self) -> RendererStatus {
        self.status
    }

    /// Whether a renderer is currently active on the player (`useRenderer`).
    pub fn use_renderer(&self) -> bool {
        self.selected_item.is_some()
    }

    /// Whether the scan countdown timer is currently active.
    pub fn is_timer_active(&self) -> bool {
        self.stop_scan_timer.active
    }

    /// Configured timer interval in milliseconds.
    pub fn timer_interval_ms(&self) -> u32 {
        self.stop_scan_timer.interval_ms
    }

    /// Number of currently active discovery service handles.
    pub fn active_discovery_count(&self) -> usize {
        self.rds.len()
    }

    /// Currently selected renderer item, if any.
    pub fn selected_item(&self) -> Option<&Arc<RendererItem>> {
        self.selected_item.as_ref()
    }

    /// Number of renderer items in the model (`rowCount`).
    pub fn row_count(&self) -> usize {
        self.items_index.len()
    }

    /// Role name mapping (`RendererManager::roleNames`).
    ///
    /// Note: `"sour"` for `RendererRole::Sout` preserves the exact upstream literal
    /// in `modules/gui/qt/util/renderer_manager.cpp`.
    pub fn role_names() -> HashMap<i32, &'static str> {
        HashMap::from([
            (RendererRole::Name as i32, "name"),
            (RendererRole::Type as i32, "type"),
            (RendererRole::DemuxFilter as i32, "demuxFilter"),
            (RendererRole::Sout as i32, "sour"),
            (RendererRole::IconUri as i32, "iconUri"),
            (RendererRole::Flags as i32, "flags"),
        ])
    }

    /// Disable the currently active renderer (`RendererManager::disableRenderer`).
    pub fn disable_renderer(&mut self) -> VlcResult<()> {
        if self.selected_item.is_none() {
            return Ok(());
        }
        self.player_backend.set_renderer(None)?;
        self.on_player_renderer_changed(None);
        Ok(())
    }

    /// Read model data for `row` and `role` (`RendererManager::data`).
    pub fn data(&self, row: usize, role: i32) -> Option<RendererData> {
        let key = self.items_index.get(row)?;
        let entry = self.items.get(key)?;
        let item = &entry.render_item;
        let is_selected = self
            .selected_item
            .as_ref()
            .is_some_and(|sel| Arc::ptr_eq(sel, item));

        const ROLE_NAME: i32 = RendererRole::Name as i32;
        const ROLE_TYPE: i32 = RendererRole::Type as i32;
        const ROLE_DEMUX_FILTER: i32 = RendererRole::DemuxFilter as i32;
        const ROLE_SOUT: i32 = RendererRole::Sout as i32;
        const ROLE_ICON_URI: i32 = RendererRole::IconUri as i32;
        const ROLE_FLAGS: i32 = RendererRole::Flags as i32;
        const ROLE_SELECTED: i32 = RendererRole::Selected as i32;

        match role {
            QT_DISPLAY_ROLE | ROLE_NAME => Some(RendererData::Text(item.name.clone())),
            ROLE_TYPE => Some(RendererData::Text(item.renderer_type.clone())),
            ROLE_DEMUX_FILTER => Some(RendererData::Text(
                item.demux_filter.clone().unwrap_or_default(),
            )),
            ROLE_SOUT => Some(RendererData::Text(item.sout.clone())),
            ROLE_ICON_URI | QT_DECORATION_ROLE => {
                let uri = match &item.icon_uri {
                    Some(icon) => icon.clone(),
                    None => {
                        if (item.flags & VLC_RENDERER_CAN_VIDEO) != 0 {
                            DEFAULT_VIDEO_ICON_URI.to_string()
                        } else {
                            DEFAULT_AUDIO_ICON_URI.to_string()
                        }
                    }
                };
                Some(RendererData::Text(uri))
            }
            ROLE_FLAGS => Some(RendererData::Flags(item.flags)),
            ROLE_SELECTED => Some(RendererData::Bool(is_selected)),
            QT_CHECK_STATE_ROLE => Some(RendererData::CheckState(if is_selected {
                CheckState::Checked
            } else {
                CheckState::Unchecked
            })),
            _ => None,
        }
    }

    /// Update model data for `row` and `role` (`RendererManager::setData`).
    pub fn set_data(&mut self, row: usize, value: impl Into<RendererInput>, role: i32) -> bool {
        let Some(key) = self.items_index.get(row).cloned() else {
            return false;
        };
        let Some(entry_item) = self.items.get(&key).map(|e| Arc::clone(&e.render_item)) else {
            return false;
        };

        if role != QT_CHECK_STATE_ROLE && role != RendererRole::Selected as i32 {
            return false;
        }

        let input = value.into();
        let Some(enable_renderer) = input.to_bool() else {
            return false;
        };

        let target = if enable_renderer {
            Some(entry_item)
        } else {
            None
        };

        if self.player_backend.set_renderer(target.as_ref()).is_err() {
            return false;
        }
        self.on_player_renderer_changed(target);
        true
    }

    /// Start renderer discovery scan (`RendererManager::StartScan`).
    pub fn start_scan(&mut self) {
        if self.stop_scan_timer.active {
            return;
        }

        let descriptors = match self.discovery_backend.get_names() {
            Ok(list) => list,
            Err(_) => {
                self.set_status(RendererStatus::Failed);
                return;
            }
        };

        for desc in descriptors {
            if let Some(rd) = self.discovery_backend.start_discovery(&desc.name) {
                self.rds.push(rd);
            }
        }

        self.scan_remain = SCAN_TIMEOUT_SECONDS;
        self.stop_scan_timer.interval_ms = SCAN_TIMER_INTERVAL_MS;
        self.stop_scan_timer.active = true;
        self.set_status(RendererStatus::Running);
        self.events
            .push(RendererModelEvent::ScanRemainChanged(self.scan_remain));
    }

    /// Stop active renderer discovery scan and evict stale items (`RendererManager::StopScan`).
    pub fn stop_scan(&mut self) {
        self.stop_scan_timer.active = false;
        self.rds.clear();

        // Cleanup of outdated items in reverse row order, preserving items seen in
        // the current scan or currently selected by the player.
        for i in (0..self.items_index.len()).rev() {
            let key = self.items_index[i].clone();
            let remove_item = if let Some(entry) = self.items.get(&key) {
                !entry.current_scan && !self.is_selected_item(&entry.render_item)
            } else {
                false
            };

            if remove_item {
                self.events
                    .push(RendererModelEvent::BeginRemoveRows { first: i, last: i });
                self.items.remove(&key);
                self.items_index.remove(i);
                self.events.push(RendererModelEvent::EndRemoveRows);
            } else if let Some(entry) = self.items.get_mut(&key) {
                // Don't keep if not updated by the next detection pass.
                entry.current_scan = false;
            }
        }

        self.set_status(RendererStatus::Idle);
    }

    /// Advance the 1-second scan countdown timer (`RendererManagerPrivate::timerCountdown`).
    pub fn timer_countdown(&mut self) {
        if self.stop_scan_timer.active && self.scan_remain > 0 {
            self.scan_remain -= 1;
            self.events
                .push(RendererModelEvent::ScanRemainChanged(self.scan_remain));
        } else {
            self.stop_scan();
        }
    }

    /// Handle a newly discovered renderer item (`RendererManagerPrivate::onRendererAdded`).
    pub fn on_renderer_added(&mut self, render_item: Arc<RendererItem>) {
        let key = Self::get_item_key(&render_item);
        if let Some(entry) = self.items.get_mut(&key) {
            entry.current_scan = true;
        } else {
            let row = self.items_index.len();
            self.events.push(RendererModelEvent::BeginInsertRows {
                first: row,
                last: row,
            });
            self.items
                .insert(key.clone(), ItemEntry::new(render_item, true));
            self.items_index.push(key);
            self.events.push(RendererModelEvent::EndInsertRows);
        }
    }

    /// Handle removal of a renderer item (`RendererManagerPrivate::onRendererRemoved`).
    pub fn on_renderer_removed(&mut self, render_item: &Arc<RendererItem>) {
        let key = Self::get_item_key(render_item);
        if !self.items.contains_key(&key) {
            return;
        }

        // Only remove if it is not the active selected item and scanning is running.
        if !self.is_selected_item(render_item) && self.status == RendererStatus::Running {
            if let Some(index) = self.items_index.iter().position(|k| k == &key) {
                self.events.push(RendererModelEvent::BeginRemoveRows {
                    first: index,
                    last: index,
                });
                self.items.remove(&key);
                self.items_index.remove(index);
                self.events.push(RendererModelEvent::EndRemoveRows);
            }
        }
    }

    /// Handle player renderer selection changes (`RendererManagerPrivate::onPlayerRendererChanged`).
    pub fn on_player_renderer_changed(&mut self, render_item: Option<Arc<RendererItem>>) {
        let same_item = match (&self.selected_item, &render_item) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        if same_item {
            return;
        }

        if let Some(old_item) = self.selected_item.take() {
            if let Some(old_row) = self.get_item_row(&old_item) {
                self.events.push(RendererModelEvent::DataChanged {
                    row: old_row,
                    roles: vec![QT_CHECK_STATE_ROLE, RendererRole::Selected as i32],
                });
            }
        }

        if let Some(new_item) = render_item {
            self.selected_item = Some(Arc::clone(&new_item));
            if let Some(new_row) = self.get_item_row(&new_item) {
                self.events.push(RendererModelEvent::DataChanged {
                    row: new_row,
                    roles: vec![QT_CHECK_STATE_ROLE, RendererRole::Selected as i32],
                });
            } else {
                let key = Self::get_item_key(&new_item);
                let row = self.items_index.len();
                self.events.push(RendererModelEvent::BeginInsertRows {
                    first: row,
                    last: row,
                });
                // Renderer is not part of the current scan, mark it accordingly.
                self.items
                    .insert(key.clone(), ItemEntry::new(new_item, false));
                self.items_index.push(key);
                self.events.push(RendererModelEvent::EndInsertRows);
            }
        }

        self.events.push(RendererModelEvent::UseRendererChanged(
            self.selected_item.is_some(),
        ));
    }

    /// Compute the key for a renderer item (`RendererManagerPrivate::getItemKey`).
    pub fn get_item_key(item: &RendererItem) -> String {
        item.key()
    }

    /// Find the model row index of `item` (`RendererManagerPrivate::getItemRow`).
    pub fn get_item_row(&self, item: &RendererItem) -> Option<usize> {
        let key = Self::get_item_key(item);
        self.items_index.iter().position(|k| k == &key)
    }

    fn is_selected_item(&self, item: &Arc<RendererItem>) -> bool {
        self.selected_item
            .as_ref()
            .is_some_and(|selected| Arc::ptr_eq(selected, item))
    }

    fn set_status(&mut self, status: RendererStatus) {
        if status == self.status {
            return;
        }
        self.status = status;
        self.events.push(RendererModelEvent::StatusChanged(status));
    }

    /// Replace the player backend (useful for dependency injection).
    pub fn set_player_backend(&mut self, backend: Box<dyn PlayerRendererBackend>) -> VlcResult<()> {
        self.player_backend = backend;
        if let Some(sel) = self.selected_item.as_ref() {
            let _ = self.player_backend.set_renderer(Some(sel));
        }
        Ok(())
    }

    /// Validate that an external error can be mapped via `VlcError` when needed.
    pub fn check_ready(&self) -> VlcResult<()> {
        if self.status == RendererStatus::Failed {
            return Err(VlcError::Generic(
                "renderer discovery failed".to_string(),
            ));
        }
        Ok(())
    }
}

impl Drop for RendererManager {
    fn drop(&mut self) {
        self.stop_scan();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestDiscoveryHandle {
        name: String,
    }

    impl RendererDiscoveryHandle for TestDiscoveryHandle {
        fn name(&self) -> &str {
            &self.name
        }
    }

    struct MockDiscoveryBackend {
        fail_get_names: bool,
        services: Vec<RendererDiscoveryDescriptor>,
    }

    impl RendererDiscoveryBackend for MockDiscoveryBackend {
        fn get_names(&mut self) -> VlcResult<Vec<RendererDiscoveryDescriptor>> {
            if self.fail_get_names {
                return Err(VlcError::Generic("discovery unavailable".to_string()));
            }
            Ok(self.services.clone())
        }

        fn start_discovery(&mut self, name: &str) -> Option<Box<dyn RendererDiscoveryHandle>> {
            Some(Box::new(TestDiscoveryHandle {
                name: name.to_string(),
            }))
        }
    }

    fn make_item(kind: &str, name: &str, sout: &str, flags: u32) -> Arc<RendererItem> {
        Arc::new(RendererItem::new(
            kind,
            name,
            sout,
            Some("cc_demux".to_string()),
            None,
            flags,
        ))
    }

    #[test]
    fn scan_lifecycle_and_stale_item_eviction() {
        let backend = MockDiscoveryBackend {
            fail_get_names: false,
            services: vec![RendererDiscoveryDescriptor {
                name: "microdns".to_string(),
                longname: "mDNS Network Discovery".to_string(),
            }],
        };
        let mut mgr = RendererManager::with_backends(
            Box::new(backend),
            Box::new(InMemoryPlayerBackend::default()),
        );

        assert_eq!(mgr.status(), RendererStatus::Idle);
        mgr.start_scan();
        assert_eq!(mgr.status(), RendererStatus::Running);
        assert_eq!(mgr.scan_remain(), SCAN_TIMEOUT_SECONDS);
        assert!(mgr.is_timer_active());
        assert_eq!(mgr.timer_interval_ms(), SCAN_TIMER_INTERVAL_MS);
        assert_eq!(mgr.active_discovery_count(), 1);

        let tv = make_item("chromecast", "Living Room TV", "chromecast{ip=10.0.0.2}", VLC_RENDERER_CAN_VIDEO);
        let speaker = make_item("chromecast", "Kitchen Speaker", "chromecast{ip=10.0.0.3}", VLC_RENDERER_CAN_AUDIO);
        mgr.on_renderer_added(Arc::clone(&tv));
        mgr.on_renderer_added(Arc::clone(&speaker));
        assert_eq!(mgr.row_count(), 2);

        // Select the speaker so it is protected across subsequent scans even if not rediscovered.
        assert!(mgr.set_data(1, true, RendererRole::Selected as i32));
        assert!(mgr.use_renderer());

        // Count down all 20 seconds, plus one tick to stop the scan.
        for _ in 0..SCAN_TIMEOUT_SECONDS {
            mgr.timer_countdown();
        }
        assert_eq!(mgr.scan_remain(), 0);
        assert_eq!(mgr.status(), RendererStatus::Running);
        mgr.timer_countdown();
        assert_eq!(mgr.status(), RendererStatus::Idle);
        assert!(!mgr.is_timer_active());
        assert_eq!(mgr.active_discovery_count(), 0);
        assert_eq!(mgr.row_count(), 2);

        // Second scan: neither item is seen again; only unselected `tv` is evicted on StopScan.
        mgr.start_scan();
        mgr.stop_scan();
        assert_eq!(mgr.row_count(), 1);
        assert_eq!(
            mgr.data(0, RendererRole::Name as i32),
            Some(RendererData::Text("Kitchen Speaker".to_string()))
        );
    }

    #[test]
    fn data_roles_icon_fallbacks_and_role_names() {
        let mut mgr = RendererManager::new();
        let video_item = make_item("chromecast", "Studio Display", "sout_v", VLC_RENDERER_CAN_VIDEO);
        let audio_item = make_item("airplay", "Desk DAC", "sout_a", VLC_RENDERER_CAN_AUDIO);

        mgr.on_renderer_added(video_item);
        mgr.on_renderer_added(audio_item);

        assert_eq!(
            mgr.data(0, QT_DECORATION_ROLE),
            Some(RendererData::Text(DEFAULT_VIDEO_ICON_URI.to_string()))
        );
        assert_eq!(
            mgr.data(1, RendererRole::IconUri as i32),
            Some(RendererData::Text(DEFAULT_AUDIO_ICON_URI.to_string()))
        );
        assert_eq!(
            mgr.data(0, RendererRole::Flags as i32),
            Some(RendererData::Flags(VLC_RENDERER_CAN_VIDEO))
        );
        assert_eq!(
            mgr.data(1, QT_CHECK_STATE_ROLE),
            Some(RendererData::CheckState(CheckState::Unchecked))
        );

        let names = RendererManager::role_names();
        assert_eq!(names.get(&(RendererRole::Sout as i32)), Some(&"sour"));
        assert_eq!(names.get(&(RendererRole::Name as i32)), Some(&"name"));
        assert_eq!(names.len(), 6);
    }

    #[test]
    fn failed_discovery_and_player_external_renderer_insertion() {
        let backend = MockDiscoveryBackend {
            fail_get_names: true,
            services: Vec::new(),
        };
        let mut mgr = RendererManager::with_backends(
            Box::new(backend),
            Box::new(InMemoryPlayerBackend::default()),
        );
        mgr.start_scan();
        assert_eq!(mgr.status(), RendererStatus::Failed);
        assert!(mgr.check_ready().is_err());

        // Player notifies a renderer not yet in the model: inserted with current_scan = false.
        let external = make_item("chromecast", "External Cast", "sout_ext", VLC_RENDERER_CAN_AUDIO);
        mgr.on_player_renderer_changed(Some(Arc::clone(&external)));
        assert_eq!(mgr.row_count(), 1);
        assert!(mgr.use_renderer());
        assert_eq!(
            mgr.data(0, QT_CHECK_STATE_ROLE),
            Some(RendererData::CheckState(CheckState::Checked))
        );

        // Removing while selected or while IDLE must not delete the row.
        mgr.on_renderer_removed(&external);
        assert_eq!(mgr.row_count(), 1);

        // Disabling clears selection and keeps item in model until a scan evicts it.
        assert!(mgr.disable_renderer().is_ok());
        assert!(!mgr.use_renderer());
        assert_eq!(
            mgr.data(0, RendererRole::Selected as i32),
            Some(RendererData::Bool(false))
        );
    }
}
