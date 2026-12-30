//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/renderer_manager.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/util/renderer_manager.hpp`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   compatible with VideoLAN LGPL-2.1-or-later / GPL-2.0-or-later dual-licensed core.
//!
//! Provides `RendererManager`, a `QAbstractListModel`-compatible renderer discovery
//! and selection model exposing `RendererStatus`, `Roles`, scan countdown state,
//! active renderer selection, role names, and change/signal notifications in 100%
//! safe pure Rust.

use std::collections::HashMap;

use crate::prelude::*;

/// Qt `Qt::DisplayRole` numeric role identifier.
pub const QT_DISPLAY_ROLE: i32 = 0;

/// Qt `Qt::DecorationRole` numeric role identifier.
pub const QT_DECORATION_ROLE: i32 = 1;

/// Qt `Qt::EditRole` numeric role identifier.
pub const QT_EDIT_ROLE: i32 = 2;

/// Qt `Qt::CheckStateRole` numeric role identifier.
pub const QT_CHECK_STATE_ROLE: i32 = 10;

/// Qt `Qt::UserRole` numeric base role identifier (`0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Qt `Qt::Unchecked` check state value.
pub const QT_UNCHECKED: i64 = 0;

/// Qt `Qt::Checked` check state value.
pub const QT_CHECKED: i64 = 2;

/// Renderer capability flag indicating audio playback support (`VLC_RENDERER_CAN_AUDIO`).
pub const VLC_RENDERER_CAN_AUDIO: u32 = 0x0001;

/// Renderer capability flag indicating video playback support (`VLC_RENDERER_CAN_VIDEO`).
pub const VLC_RENDERER_CAN_VIDEO: u32 = 0x0002;

/// Default renderer discovery scan timeout in seconds (`20` seconds).
pub const DEFAULT_SCAN_TIMEOUT_SECS: i32 = 20;

/// Default QML icon URI for video-capable renderers when no icon URI is provided.
pub const DEFAULT_VIDEO_ICON_URI: &str = "qrc://menu/movie.svg";

/// Default QML icon URI for audio-only renderers when no icon URI is provided.
pub const DEFAULT_AUDIO_ICON_URI: &str = "qrc://menu/music.svg";

/// Scan status of `RendererManager` (`RendererManager::RendererStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum RendererStatus {
    /// Discovery initialization failed (`FAILED = -2`).
    Failed = -2,
    /// No discovery scan is currently running (`IDLE = -1`).
    #[default]
    Idle = -1,
    /// Renderer discovery scan is actively running (`RUNNING = 0`).
    Running = 0,
}

impl RendererStatus {
    /// Converts a raw integer discriminant into `RendererStatus`, if valid.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            -2 => Some(Self::Failed),
            -1 => Some(Self::Idle),
            0 => Some(Self::Running),
            _ => None,
        }
    }

    /// Returns the upstream `RendererStatus` integer discriminant.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Model item roles exposed by `RendererManager` (`RendererManager::Roles`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum Roles {
    /// Human-readable renderer name (`NAME = Qt::UserRole`).
    Name = QT_USER_ROLE,
    /// Renderer type string (`TYPE`).
    Type = QT_USER_ROLE + 1,
    /// Required demux filter chain (`DEMUX_FILTER`).
    DemuxFilter = QT_USER_ROLE + 2,
    /// Stream output (`sout`) chain (`SOUT`).
    Sout = QT_USER_ROLE + 3,
    /// Optional icon URI (`ICON_URI`).
    IconUri = QT_USER_ROLE + 4,
    /// Capability bitmask (`FLAGS`).
    Flags = QT_USER_ROLE + 5,
    /// Whether this renderer is currently selected by the player (`SELECTED`).
    Selected = QT_USER_ROLE + 6,
}

impl Roles {
    /// Converts a raw Qt role integer into a `Roles` variant, if it matches one.
    pub const fn from_i32(role: i32) -> Option<Self> {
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

    /// Returns the numeric Qt role identifier.
    pub const fn as_i32(self) -> i32 {
        self as i32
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

/// Pure-Rust descriptor mirroring `vlc_renderer_item_t`.
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct RendererItem {
    pub name: String,
    pub renderer_type: String,
    pub demux_filter: String,
    pub sout: String,
    pub icon_uri: Option<String>,
    pub flags: u32,
}

impl RendererItem {
    /// Creates a new `RendererItem` with required metadata fields.
    pub fn new(
        name: impl Into<String>,
        renderer_type: impl Into<String>,
        sout: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            renderer_type: renderer_type.into(),
            demux_filter: String::new(),
            sout: sout.into(),
            icon_uri: None,
            flags: 0,
        }
    }

    /// Sets the optional demux filter string.
    pub fn with_demux_filter(mut self, demux_filter: impl Into<String>) -> Self {
        self.demux_filter = demux_filter.into();
        self
    }

    /// Sets the optional icon URI.
    pub fn with_icon_uri(mut self, icon_uri: impl Into<String>) -> Self {
        self.icon_uri = Some(icon_uri.into());
        self
    }

    /// Sets capability flags (`VLC_RENDERER_CAN_AUDIO`, `VLC_RENDERER_CAN_VIDEO`).
    pub fn with_flags(mut self, flags: u32) -> Self {
        self.flags = flags;
        self
    }

    /// Computes the canonical deduplication key (`"{type}-{sout}"`).
    pub fn item_key(&self) -> String {
        format!("{}-{}", self.renderer_type, self.sout)
    }

    /// Resolves the effective icon URI, falling back to default video/audio icons.
    pub fn resolved_icon_uri(&self) -> &str {
        match self.icon_uri.as_deref() {
            Some(uri) if !uri.is_empty() => uri,
            Some(_) | None => {
                if (self.flags & VLC_RENDERER_CAN_VIDEO) != 0 {
                    DEFAULT_VIDEO_ICON_URI
                } else {
                    DEFAULT_AUDIO_ICON_URI
                }
            }
        }
    }
}

/// Pure-Rust descriptor for an active renderer discovery service (`vlc_renderer_discovery_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct RendererDiscoveryService {
    pub name: String,
    pub long_name: String,
}

impl RendererDiscoveryService {
    /// Creates a new discovery service descriptor.
    pub fn new(name: impl Into<String>, long_name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            long_name: long_name.into(),
        }
    }
}

/// Pure-Rust handle mirroring `qt_intf_t *`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QtIntfHandle {
    pub discovery_services: Vec<RendererDiscoveryService>,
    pub discovery_available: bool,
}

impl QtIntfHandle {
    /// Creates a default `qt_intf_t` handle with discovery enabled.
    pub fn new() -> Self {
        Self {
            discovery_services: Vec::new(),
            discovery_available: true,
        }
    }

    /// Attaches discovery services reported by `vlc_rd_get_names`.
    pub fn with_discovery_services(
        mut self,
        services: Vec<RendererDiscoveryService>,
    ) -> Self {
        self.discovery_services = services;
        self
    }

    /// Simulates `vlc_rd_get_names` failing when `available` is `false`.
    pub fn with_discovery_available(mut self, available: bool) -> Self {
        self.discovery_available = available;
        self
    }
}

/// Opaque listener registration handle mirroring `vlc_player_listener_id *`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PlayerListenerId(pub u64);

/// Pure-Rust handle mirroring `vlc_player_t *`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlayerHandle {
    pub id: u64,
    pub name: String,
    pub renderer: Option<RendererItem>,
}

impl Default for PlayerHandle {
    fn default() -> Self {
        Self {
            id: 1,
            name: String::from("vlc_player"),
            renderer: None,
        }
    }
}

impl PlayerHandle {
    /// Creates a new player handle with an identifier and name.
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            renderer: None,
        }
    }

    /// Sets or clears the active renderer (`vlc_player_SetRenderer`).
    pub fn set_renderer(&mut self, renderer: Option<RendererItem>) {
        self.renderer = renderer;
    }

    /// Returns the currently attached renderer item, if any.
    pub fn renderer(&self) -> Option<&RendererItem> {
        self.renderer.as_ref()
    }
}

/// Signals and `QAbstractListModel` notifications emitted by `RendererManager`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum RendererSignal {
    /// `statusChanged()`
    StatusChanged(RendererStatus),
    /// `scanRemainChanged()`
    ScanRemainChanged(i32),
    /// `useRendererChanged()`
    UseRendererChanged(bool),
    /// `beginInsertRows({}, first, last)` / `endInsertRows()`
    RowsInserted { first: usize, last: usize },
    /// `beginRemoveRows({}, first, last)` / `endRemoveRows()`
    RowsRemoved { first: usize, last: usize },
    /// `dataChanged(topLeft, bottomRight, roles)`
    DataChanged {
        top_left: ModelIndex,
        bottom_right: ModelIndex,
        roles: Vec<i32>,
    },
}

/// Internal tracked renderer entry (`ItemEntry` in `renderer_manager.cpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
struct ItemEntry {
    render_item: RendererItem,
    current_scan: bool,
}

/// Private state mirroring `RendererManagerPrivate` (`Q_DECLARE_PRIVATE`).
#[derive(Debug, Clone, PartialEq)]
struct RendererManagerPrivate {
    intf: QtIntfHandle,
    player: PlayerHandle,
    player_listener: Option<PlayerListenerId>,
    status: RendererStatus,
    active_discoveries: Vec<RendererDiscoveryService>,
    items_index: Vec<String>,
    items: HashMap<String, ItemEntry>,
    selected_item: Option<RendererItem>,
    scan_timer_active: bool,
    scan_remain: i32,
}

/// Pure-Rust port of `RendererManager` (`QAbstractListModel`).
///
/// Mirrors the C++ class declared in `modules/gui/qt/util/renderer_manager.hpp`:
/// - Exposes `RendererStatus` (`Failed`, `Idle`, `Running`) and `Roles`
/// - Manages renderer discovery lifecycle (`start_scan`, `stop_scan`, `tick_scan_timer`)
/// - Tracks discovered items, stale-item pruning across scans, and active player renderer
/// - Implements `QAbstractListModel` methods (`data`, `set_data`, `role_names`, `row_count`)
/// - Emits typed `RendererSignal` notifications for property and model changes
#[derive(Debug, Clone, PartialEq)]
pub struct RendererManager {
    d: RendererManagerPrivate,
    pending_signals: Vec<RendererSignal>,
}

impl RendererManager {
    /// Constructs a new `RendererManager` (`RendererManager(qt_intf_t *, vlc_player_t *)`).
    pub fn new(intf: QtIntfHandle, player: PlayerHandle) -> Self {
        let listener_id = PlayerListenerId(player.id);
        let selected_item = player.renderer.clone();
        let mut manager = Self {
            d: RendererManagerPrivate {
                intf,
                player,
                player_listener: Some(listener_id),
                status: RendererStatus::Idle,
                active_discoveries: Vec::new(),
                items_index: Vec::new(),
                items: HashMap::new(),
                selected_item: None,
                scan_timer_active: false,
                scan_remain: 0,
            },
            pending_signals: Vec::new(),
        };
        if let Some(item) = selected_item {
            manager.on_player_renderer_changed(Some(item));
            manager.pending_signals.clear();
        }
        manager
    }

    /// Disables the active renderer on the player (`RendererManager::disableRenderer`).
    pub fn disable_renderer(&mut self) {
        if self.d.selected_item.is_none() {
            return;
        }
        self.d.player.set_renderer(None);
        self.on_player_renderer_changed(None);
    }

    /// Starts a renderer discovery scan (`RendererManager::StartScan` slot).
    ///
    /// If a scan timer is already active, this is a no-op. If the interface
    /// reports discovery unavailable, transitions status to `RendererStatus::Failed`.
    /// Otherwise starts configured discovery services, resets `scan_remain` to
    /// `DEFAULT_SCAN_TIMEOUT_SECS` (`20`), and sets status to `RendererStatus::Running`.
    pub fn start_scan(&mut self) {
        if self.d.scan_timer_active {
            return;
        }

        if !self.d.intf.discovery_available {
            self.set_status(RendererStatus::Failed);
            return;
        }

        self.d.active_discoveries = self.d.intf.discovery_services.clone();
        self.d.scan_remain = DEFAULT_SCAN_TIMEOUT_SECS;
        self.d.scan_timer_active = true;
        self.set_status(RendererStatus::Running);
        self.pending_signals
            .push(RendererSignal::ScanRemainChanged(self.d.scan_remain));
    }

    /// Stops any active renderer discovery scan (`RendererManager::StopScan` slot).
    ///
    /// Stops the scan timer, releases discovery handles, prunes items not seen in
    /// the latest scan (unless currently selected), marks surviving items as stale
    /// for the next scan, and transitions status to `RendererStatus::Idle`.
    pub fn stop_scan(&mut self) {
        self.d.scan_timer_active = false;
        self.d.active_discoveries.clear();

        let mut idx = self.d.items_index.len();
        while idx > 0 {
            idx -= 1;
            let key = self.d.items_index[idx].clone();
            let remove_item = match self.d.items.get_mut(&key) {
                Some(entry) => {
                    let is_selected = self.d.selected_item.as_ref() == Some(&entry.render_item);
                    if !entry.current_scan && !is_selected {
                        true
                    } else {
                        entry.current_scan = false;
                        false
                    }
                }
                None => false,
            };

            if remove_item {
                self.d.items.remove(&key);
                self.d.items_index.remove(idx);
                self.pending_signals
                    .push(RendererSignal::RowsRemoved { first: idx, last: idx });
            }
        }

        self.set_status(RendererStatus::Idle);
    }

    /// Advances the 1-second scan countdown timer by one tick.
    ///
    /// Decrements `scan_remain` while active and `> 0`; once exhausted, invokes
    /// `stop_scan()` matching `RendererManagerPrivate::timerCountdown`.
    pub fn tick_scan_timer(&mut self) {
        if self.d.scan_timer_active && self.d.scan_remain > 0 {
            self.d.scan_remain -= 1;
            self.pending_signals
                .push(RendererSignal::ScanRemainChanged(self.d.scan_remain));
        } else if self.d.scan_timer_active || self.d.status == RendererStatus::Running {
            self.stop_scan();
        }
    }

    /// Handles a discovered renderer item (`RendererManagerPrivate::onRendererAdded`).
    pub fn on_renderer_added(&mut self, render_item: RendererItem) {
        let key = render_item.item_key();
        if let Some(entry) = self.d.items.get_mut(&key) {
            entry.render_item = render_item;
            entry.current_scan = true;
        } else {
            let insert_row = self.d.items_index.len();
            self.d.items.insert(
                key.clone(),
                ItemEntry {
                    render_item,
                    current_scan: true,
                },
            );
            self.d.items_index.push(key);
            self.pending_signals.push(RendererSignal::RowsInserted {
                first: insert_row,
                last: insert_row,
            });
        }
    }

    /// Handles removal of a renderer item (`RendererManagerPrivate::onRendererRemoved`).
    ///
    /// Only removes items when the renderer is not currently selected and status is `Running`.
    pub fn on_renderer_removed(&mut self, render_item: &RendererItem) {
        let key = render_item.item_key();
        if !self.d.items.contains_key(&key) {
            return;
        }
        if self.d.selected_item.as_ref() != Some(render_item)
            && self.d.status == RendererStatus::Running
        {
            if let Some(index) = self.d.items_index.iter().position(|k| k == &key) {
                self.d.items.remove(&key);
                self.d.items_index.remove(index);
                self.pending_signals.push(RendererSignal::RowsRemoved {
                    first: index,
                    last: index,
                });
            }
        }
    }

    /// Handles asynchronous player renderer changes (`RendererManagerPrivate::onPlayerRendererChanged`).
    pub fn on_player_renderer_changed(&mut self, render_item: Option<RendererItem>) {
        if self.d.selected_item == render_item {
            return;
        }

        if let Some(previous) = self.d.selected_item.take() {
            if let Some(old_row) = self.item_row(&previous) {
                let idx = ModelIndex::from_row(old_row);
                self.pending_signals.push(RendererSignal::DataChanged {
                    top_left: idx,
                    bottom_right: idx,
                    roles: vec![QT_CHECK_STATE_ROLE, Roles::Selected.as_i32()],
                });
            }
        }

        if let Some(new_item) = render_item {
            self.d.selected_item = Some(new_item.clone());
            if let Some(new_row) = self.item_row(&new_item) {
                let idx = ModelIndex::from_row(new_row);
                self.pending_signals.push(RendererSignal::DataChanged {
                    top_left: idx,
                    bottom_right: idx,
                    roles: vec![QT_CHECK_STATE_ROLE, Roles::Selected.as_i32()],
                });
            } else {
                let key = new_item.item_key();
                let insert_row = self.d.items_index.len();
                self.d.items.insert(
                    key.clone(),
                    ItemEntry {
                        render_item: new_item,
                        current_scan: false,
                    },
                );
                self.d.items_index.push(key);
                self.pending_signals.push(RendererSignal::RowsInserted {
                    first: insert_row,
                    last: insert_row,
                });
            }
        }

        self.pending_signals
            .push(RendererSignal::UseRendererChanged(self.use_renderer()));
    }

    /// Returns model data for `index` and `role` (`RendererManager::data`).
    pub fn data(&self, index: &ModelIndex, role: i32) -> Option<VlcValue> {
        if !index.is_valid() {
            return None;
        }
        let row = usize::try_from(index.row()).ok()?;
        let key = self.d.items_index.get(row)?;
        let entry = self.d.items.get(key)?;
        let item = &entry.render_item;
        let is_selected = self.d.selected_item.as_ref() == Some(item);

        if role == QT_DISPLAY_ROLE || role == Roles::Name.as_i32() {
            return Some(VlcValue::String(item.name.clone()));
        }
        if role == Roles::Type.as_i32() {
            return Some(VlcValue::String(item.renderer_type.clone()));
        }
        if role == Roles::DemuxFilter.as_i32() {
            return Some(VlcValue::String(item.demux_filter.clone()));
        }
        if role == Roles::Sout.as_i32() {
            return Some(VlcValue::String(item.sout.clone()));
        }
        if role == Roles::IconUri.as_i32() || role == QT_DECORATION_ROLE {
            return Some(VlcValue::String(item.resolved_icon_uri().to_owned()));
        }
        if role == Roles::Flags.as_i32() {
            return Some(VlcValue::Int(i64::from(item.flags)));
        }
        if role == Roles::Selected.as_i32() {
            return Some(VlcValue::Bool(is_selected));
        }
        if role == QT_CHECK_STATE_ROLE {
            return Some(VlcValue::Int(if is_selected {
                QT_CHECKED
            } else {
                QT_UNCHECKED
            }));
        }

        None
    }

    /// Updates model data for `index` and `role` (`RendererManager::setData`).
    ///
    /// Accepts `QT_CHECK_STATE_ROLE` or `Roles::Selected` with a boolean (or
    /// integer check state) payload and updates the player's active renderer.
    pub fn set_data(&mut self, index: &ModelIndex, value: &VlcValue, role: i32) -> bool {
        if !index.is_valid() {
            return false;
        }
        let Ok(row) = usize::try_from(index.row()) else {
            return false;
        };
        let Some(key) = self.d.items_index.get(row) else {
            return false;
        };
        let Some(entry) = self.d.items.get(key) else {
            return false;
        };

        if role != QT_CHECK_STATE_ROLE && role != Roles::Selected.as_i32() {
            return false;
        }

        let enable_renderer = match value {
            VlcValue::Bool(b) => *b,
            VlcValue::Int(i) => *i != 0,
            _ => return false,
        };

        let target = if enable_renderer {
            Some(entry.render_item.clone())
        } else {
            None
        };
        self.d.player.set_renderer(target.clone());
        self.on_player_renderer_changed(target);
        true
    }

    /// Returns the QML role name mapping (`RendererManager::roleNames`).
    ///
    /// Note: upstream `renderer_manager.cpp` maps `SOUT` to `"sour"`.
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        let mut map = HashMap::with_capacity(6);
        map.insert(Roles::Name.as_i32(), "name");
        map.insert(Roles::Type.as_i32(), "type");
        map.insert(Roles::DemuxFilter.as_i32(), "demuxFilter");
        map.insert(Roles::Sout.as_i32(), "sour");
        map.insert(Roles::IconUri.as_i32(), "iconUri");
        map.insert(Roles::Flags.as_i32(), "flags");
        map
    }

    /// Returns the number of rows under `parent` (`RendererManager::rowCount`).
    ///
    /// A valid `parent` has no children in a flat list model and returns `0`.
    pub fn row_count(&self, parent: &ModelIndex) -> usize {
        if parent.is_valid() {
            return 0;
        }
        self.d.items_index.len()
    }

    /// Returns the remaining scan time in seconds (`RendererManager::getScanRemain`).
    pub fn get_scan_remain(&self) -> i32 {
        self.d.scan_remain
    }

    /// Returns the current scan status (`RendererManager::getStatus`).
    pub fn get_status(&self) -> RendererStatus {
        self.d.status
    }

    /// Returns `true` when a renderer is currently active (`RendererManager::useRenderer`).
    pub fn use_renderer(&self) -> bool {
        self.d.selected_item.is_some()
    }

    /// Returns the currently selected renderer item, if any.
    pub fn selected_renderer(&self) -> Option<&RendererItem> {
        self.d.selected_item.as_ref()
    }

    /// Returns the associated player handle.
    pub fn player(&self) -> &PlayerHandle {
        &self.d.player
    }

    /// Returns the registered player listener identifier.
    pub fn listener_id(&self) -> Option<PlayerListenerId> {
        self.d.player_listener
    }

    /// Returns the currently active discovery services.
    pub fn active_discoveries(&self) -> &[RendererDiscoveryService] {
        &self.d.active_discoveries
    }

    /// Drains all pending `RendererSignal` notifications.
    pub fn take_signals(&mut self) -> Vec<RendererSignal> {
        std::mem::take(&mut self.pending_signals)
    }

    fn set_status(&mut self, status: RendererStatus) {
        if status == self.d.status {
            return;
        }
        self.d.status = status;
        self.pending_signals
            .push(RendererSignal::StatusChanged(status));
    }

    fn item_row(&self, item: &RendererItem) -> Option<usize> {
        let key = item.item_key();
        self.d.items_index.iter().position(|k| k == &key)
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

    fn sample_manager() -> RendererManager {
        let intf = QtIntfHandle::new().with_discovery_services(vec![
            RendererDiscoveryService::new("mdns_renderer", "mDNS Network Renderers"),
        ]);
        RendererManager::new(intf, PlayerHandle::default())
    }

    #[test]
    fn status_and_role_constants_match_upstream_header() {
        assert_eq!(RendererStatus::Failed.as_i32(), -2);
        assert_eq!(RendererStatus::Idle.as_i32(), -1);
        assert_eq!(RendererStatus::Running.as_i32(), 0);
        assert_eq!(RendererStatus::from_i32(-2), Some(RendererStatus::Failed));
        assert_eq!(RendererStatus::from_i32(1), None);

        assert_eq!(Roles::Name.as_i32(), QT_USER_ROLE);
        assert_eq!(Roles::Type.as_i32(), QT_USER_ROLE + 1);
        assert_eq!(Roles::DemuxFilter.as_i32(), QT_USER_ROLE + 2);
        assert_eq!(Roles::Sout.as_i32(), QT_USER_ROLE + 3);
        assert_eq!(Roles::IconUri.as_i32(), QT_USER_ROLE + 4);
        assert_eq!(Roles::Flags.as_i32(), QT_USER_ROLE + 5);
        assert_eq!(Roles::Selected.as_i32(), QT_USER_ROLE + 6);

        let mgr = sample_manager();
        let names = mgr.role_names();
        assert_eq!(names.len(), 6);
        assert_eq!(names.get(&Roles::Name.as_i32()).copied(), Some("name"));
        assert_eq!(names.get(&Roles::Sout.as_i32()).copied(), Some("sour"));
        assert_eq!(
            names.get(&Roles::DemuxFilter.as_i32()).copied(),
            Some("demuxFilter")
        );
    }

    #[test]
    fn scan_lifecycle_countdown_and_stale_item_pruning() {
        let mut mgr = sample_manager();
        assert_eq!(mgr.get_status(), RendererStatus::Idle);
        assert_eq!(mgr.get_scan_remain(), 0);

        mgr.start_scan();
        assert_eq!(mgr.get_status(), RendererStatus::Running);
        assert_eq!(mgr.get_scan_remain(), DEFAULT_SCAN_TIMEOUT_SECS);
        assert_eq!(mgr.active_discoveries().len(), 1);

        let chromecast = RendererItem::new("Living Room TV", "chromecast", "#chromecast{ip=10.0.0.5}")
            .with_flags(VLC_RENDERER_CAN_VIDEO | VLC_RENDERER_CAN_AUDIO);
        let speaker = RendererItem::new("Kitchen Speaker", "airplay", "#raop{ip=10.0.0.6}")
            .with_flags(VLC_RENDERER_CAN_AUDIO);

        mgr.on_renderer_added(chromecast.clone());
        mgr.on_renderer_added(speaker.clone());
        assert_eq!(mgr.row_count(&ModelIndex::invalid()), 2);
        assert_eq!(mgr.row_count(&ModelIndex::from_row(0)), 0);

        // Select kitchen speaker before stopping scan so it survives stale pruning.
        assert!(mgr.set_data(
            &ModelIndex::from_row(1),
            &VlcValue::Bool(true),
            Roles::Selected.as_i32(),
        ));
        assert!(mgr.use_renderer());

        // Countdown to zero triggers automatic stop_scan().
        for _ in 0..=DEFAULT_SCAN_TIMEOUT_SECS {
            mgr.tick_scan_timer();
        }
        assert_eq!(mgr.get_status(), RendererStatus::Idle);
        assert_eq!(mgr.get_scan_remain(), 0);
        assert!(mgr.active_discoveries().is_empty());

        // Second scan sees only the chromecast again; speaker remains because it is selected.
        mgr.start_scan();
        let _ = mgr.take_signals();
        mgr.on_renderer_added(chromecast);
        mgr.stop_scan();
        assert_eq!(mgr.row_count(&ModelIndex::invalid()), 2);

        // Deselect speaker and run a third scan finding nothing -> both stale items pruned.
        mgr.disable_renderer();
        assert!(!mgr.use_renderer());
        mgr.start_scan();
        mgr.stop_scan();
        assert_eq!(mgr.row_count(&ModelIndex::invalid()), 0);
    }

    #[test]
    fn data_and_set_data_enforce_roles_icons_and_selection() {
        let mut mgr = sample_manager();
        mgr.start_scan();

        let video_dev = RendererItem::new("Projector", "chromecast", "#cc{ip=1.2.3.4}")
            .with_demux_filter("demux_chromecast")
            .with_flags(VLC_RENDERER_CAN_VIDEO);
        let audio_dev = RendererItem::new("DAC", "upnp", "#dlna{ip=1.2.3.5}")
            .with_icon_uri("https://example.local/dac.png")
            .with_flags(VLC_RENDERER_CAN_AUDIO);

        mgr.on_renderer_added(video_dev);
        mgr.on_renderer_added(audio_dev);

        assert_eq!(
            mgr.data(&ModelIndex::from_row(0), QT_DISPLAY_ROLE),
            Some(VlcValue::String("Projector".to_owned()))
        );
        assert_eq!(
            mgr.data(&ModelIndex::from_row(0), Roles::IconUri.as_i32()),
            Some(VlcValue::String(DEFAULT_VIDEO_ICON_URI.to_owned()))
        );
        assert_eq!(
            mgr.data(&ModelIndex::from_row(1), QT_DECORATION_ROLE),
            Some(VlcValue::String("https://example.local/dac.png".to_owned()))
        );
        assert_eq!(
            mgr.data(&ModelIndex::from_row(0), Roles::DemuxFilter.as_i32()),
            Some(VlcValue::String("demux_chromecast".to_owned()))
        );
        assert_eq!(
            mgr.data(&ModelIndex::from_row(0), QT_CHECK_STATE_ROLE),
            Some(VlcValue::Int(QT_UNCHECKED))
        );

        assert!(mgr.set_data(
            &ModelIndex::from_row(0),
            &VlcValue::Int(QT_CHECKED),
            QT_CHECK_STATE_ROLE,
        ));
        assert_eq!(
            mgr.data(&ModelIndex::from_row(0), Roles::Selected.as_i32()),
            Some(VlcValue::Bool(true))
        );
        assert_eq!(
            mgr.data(&ModelIndex::from_row(0), QT_CHECK_STATE_ROLE),
            Some(VlcValue::Int(QT_CHECKED))
        );
        assert!(!mgr.set_data(
            &ModelIndex::from_row(0),
            &VlcValue::Bool(true),
            QT_EDIT_ROLE,
        ));
        assert_eq!(mgr.data(&ModelIndex::invalid(), QT_DISPLAY_ROLE), None);
    }

    #[test]
    fn failed_discovery_transitions_status_to_failed() {
        let intf = QtIntfHandle::new().with_discovery_available(false);
        let mut mgr = RendererManager::new(intf, PlayerHandle::default());
        mgr.start_scan();
        assert_eq!(mgr.get_status(), RendererStatus::Failed);
        assert_eq!(mgr.get_scan_remain(), 0);
        assert_eq!(
            mgr.take_signals(),
            vec![RendererSignal::StatusChanged(RendererStatus::Failed)]
        );
    }
}
