//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/tests/test_renderer_manager_model.cpp`.
//!
//! Upstream provenance:
//! - Path: `modules/gui/qt/tests/test_renderer_manager_model.cpp`
//! - License: GPL-2.0-or-later (Copyright (C) 2024 VLC authors and VideoLAN)
//!
//! This self-contained module ports the renderer manager model test suite,
//! including the deterministic VLC renderer discovery/player testing
//! environment, model-coherence observer (mirroring `QAbstractItemModelTester`),
//! `RendererManager` state machine, and all upstream test cases.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::sync::Arc;

use crate::prelude::*;

/// Renderer capability flag indicating video output support (`VLC_RENDERER_CAN_VIDEO`).
pub const VLC_RENDERER_CAN_VIDEO: u32 = 0x0001;
/// Renderer capability flag indicating audio output support (`VLC_RENDERER_CAN_AUDIO`).
pub const VLC_RENDERER_CAN_AUDIO: u32 = 0x0002;
/// Default scan countdown duration in seconds (20 seconds in upstream `RendererManager`).
pub const RENDERER_SCAN_TIMEOUT_SEC: u32 = 20;
/// Default scan countdown duration expressed as `VlcTick`.
pub const RENDERER_SCAN_TIMEOUT_TICK: VlcTick =
    vlc_tick_from_sec(RENDERER_SCAN_TIMEOUT_SEC as i64);

/// Renderer manager scan status (`RendererManager::RendererStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum RendererStatus {
    Failed = -2,
    #[default]
    Idle = -1,
    Running = 0,
}

/// Qt model item roles exposed by `RendererManager` (`RendererManager::Roles`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RendererRole {
    DisplayRole,
    DecorationRole,
    CheckStateRole,
    Name,
    Type,
    DemuxFilter,
    Sout,
    IconUri,
    Flags,
    Selected,
}

/// Typed value returned by `RendererManager::data` and passed to `RendererManager::set_data`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum RendererValue {
    None,
    Str(String),
    Int(i32),
    Bool(bool),
}

impl RendererValue {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_i32(&self) -> Option<i32> {
        match self {
            Self::Int(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }
}

/// Model coherence events emitted by `RendererManager` (checked by `ModelTester`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ModelEvent {
    RowsAboutToBeInserted { first: usize, last: usize },
    RowsInserted { first: usize, last: usize, new_count: usize },
    RowsAboutToBeRemoved { first: usize, last: usize },
    RowsRemoved { first: usize, last: usize, new_count: usize },
    DataChanged { row: usize, roles: Vec<RendererRole> },
    StatusChanged(RendererStatus),
    ScanRemainChanged(u32),
    UseRendererChanged(bool),
}

/// Validates Qt `QAbstractItemModel` structural invariants on every emitted event,
/// mirroring `QAbstractItemModelTester` in the upstream C++ test suite.
#[derive(Debug, Default)]
pub struct ModelTester {
    tracked_count: usize,
    pending_insert: Option<(usize, usize)>,
    pending_remove: Option<(usize, usize)>,
    pub events: Vec<ModelEvent>,
}

impl ModelTester {
    pub fn new(initial_count: usize) -> Self {
        Self {
            tracked_count: initial_count,
            pending_insert: None,
            pending_remove: None,
            events: Vec::new(),
        }
    }

    pub fn on_event(&mut self, event: ModelEvent) -> VlcResult<()> {
        match &event {
            ModelEvent::RowsAboutToBeInserted { first, last } => {
                if self.pending_insert.is_some() || self.pending_remove.is_some() {
                    return Err(VlcError::Generic(
                        "overlapping model structural mutation".to_string(),
                    ));
                }
                if first > last || *first > self.tracked_count {
                    return Err(VlcError::InvalidArg(format!(
                        "invalid insert range [{first}, {last}] for count {}",
                        self.tracked_count
                    )));
                }
                self.pending_insert = Some((*first, *last));
            }
            ModelEvent::RowsInserted {
                first,
                last,
                new_count,
            } => {
                let expected = self.pending_insert.take().ok_or_else(|| {
                    VlcError::Generic("RowsInserted without RowsAboutToBeInserted".to_string())
                })?;
                if expected != (*first, *last) {
                    return Err(VlcError::InvalidArg(
                        "RowsInserted range mismatch".to_string(),
                    ));
                }
                let delta = last - first + 1;
                if *new_count != self.tracked_count + delta {
                    return Err(VlcError::Generic(format!(
                        "row count mismatch after insert: expected {}, got {new_count}",
                        self.tracked_count + delta
                    )));
                }
                self.tracked_count = *new_count;
            }
            ModelEvent::RowsAboutToBeRemoved { first, last } => {
                if self.pending_insert.is_some() || self.pending_remove.is_some() {
                    return Err(VlcError::Generic(
                        "overlapping model structural mutation".to_string(),
                    ));
                }
                if first > last || *last >= self.tracked_count {
                    return Err(VlcError::InvalidArg(format!(
                        "invalid remove range [{first}, {last}] for count {}",
                        self.tracked_count
                    )));
                }
                self.pending_remove = Some((*first, *last));
            }
            ModelEvent::RowsRemoved {
                first,
                last,
                new_count,
            } => {
                let expected = self.pending_remove.take().ok_or_else(|| {
                    VlcError::Generic("RowsRemoved without RowsAboutToBeRemoved".to_string())
                })?;
                if expected != (*first, *last) {
                    return Err(VlcError::InvalidArg(
                        "RowsRemoved range mismatch".to_string(),
                    ));
                }
                let delta = last - first + 1;
                if *new_count + delta != self.tracked_count {
                    return Err(VlcError::Generic(format!(
                        "row count mismatch after remove: expected {}, got {new_count}",
                        self.tracked_count - delta
                    )));
                }
                self.tracked_count = *new_count;
            }
            ModelEvent::DataChanged { row, .. } => {
                if *row >= self.tracked_count {
                    return Err(VlcError::InvalidArg(format!(
                        "DataChanged row {row} out of bounds (count {})",
                        self.tracked_count
                    )));
                }
            }
            ModelEvent::StatusChanged(_)
            | ModelEvent::ScanRemainChanged(_)
            | ModelEvent::UseRendererChanged(_) => {}
        }
        self.events.push(event);
        Ok(())
    }

    pub fn is_clean(&self) -> bool {
        self.pending_insert.is_none() && self.pending_remove.is_none()
    }
}

/// Pure-Rust representation of `vlc_renderer_item_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcRendererItem {
    pub item_type: String,
    pub name: String,
    pub sout: String,
    pub extra_sout: String,
    pub demux_filter: Option<String>,
    pub icon_uri: Option<String>,
    pub flags: i32,
}

impl VlcRendererItem {
    /// Mirrors `vlc_renderer_item_new(type, name, uri, extra_sout, demux_filter, icon_uri, flags)`.
    ///
    /// Upstream `vlc_renderer_item_new` parses `scheme://host[:port]` into a VLC sout
    /// module chain `scheme{ip=host,port=port,device-name=name[,extra_sout]}` when `uri`
    /// contains `"://"`.
    pub fn new(
        item_type: &str,
        name: &str,
        uri: &str,
        extra_sout: Option<&str>,
        demux_filter: Option<&str>,
        icon_uri: Option<&str>,
        flags: i32,
    ) -> VlcResult<Arc<Self>> {
        if item_type.is_empty() || name.is_empty() || uri.is_empty() {
            return Err(VlcError::InvalidArg(
                "renderer item requires non-empty type, name, and uri".to_string(),
            ));
        }

        let sout = format_renderer_sout(name, uri, extra_sout);
        Ok(Arc::new(Self {
            item_type: item_type.to_string(),
            name: name.to_string(),
            sout,
            extra_sout: extra_sout.unwrap_or_default().to_string(),
            demux_filter: demux_filter.map(str::to_string),
            icon_uri: icon_uri.map(str::to_string),
            flags,
        }))
    }

    pub fn key(&self) -> String {
        format!("{}-{}", self.item_type, self.sout)
    }
}

/// Formats a renderer URI into the VLC sout chain string expected by `test_renderer_manager_model.cpp`.
pub fn format_renderer_sout(name: &str, uri: &str, extra_sout: Option<&str>) -> String {
    if let Some((scheme, rest)) = uri.split_once("://") {
        let authority = rest.split('/').next().unwrap_or(rest);
        let (host, port) = match authority.rsplit_once(':') {
            Some((h, p)) if !h.is_empty() && !p.is_empty() => (h, Some(p)),
            _ => (authority, None),
        };
        let mut parts = vec![format!("ip={host}")];
        if let Some(p) = port {
            parts.push(format!("port={p}"));
        }
        parts.push(format!("device-name={name}"));
        if let Some(extra) = extra_sout
            && !extra.is_empty()
        {
            parts.push(extra.to_string());
        }
        return format!("{scheme}{{{}}}", parts.join(","));
    }
    uri.to_string()
}

type PlayerRendererCb = Rc<dyn Fn(Option<Arc<VlcRendererItem>>)>;

struct PlayerInner {
    renderer: Option<Arc<VlcRendererItem>>,
    listeners: HashMap<usize, PlayerRendererCb>,
    next_listener_id: usize,
}

/// Pure-Rust stub/model of `vlc_player_t` for renderer selection tests.
#[derive(Clone)]
pub struct VlcPlayer {
    inner: Rc<RefCell<PlayerInner>>,
}

impl VlcPlayer {
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(PlayerInner {
                renderer: None,
                listeners: HashMap::new(),
                next_listener_id: 1,
            })),
        }
    }

    pub fn get_renderer(&self) -> Option<Arc<VlcRendererItem>> {
        self.inner.borrow().renderer.clone()
    }

    /// Mirrors `vlc_player_SetRenderer` synchronously notifying registered listeners.
    pub fn set_renderer(&self, item: Option<Arc<VlcRendererItem>>) {
        {
            let mut inner = self.inner.borrow_mut();
            inner.renderer = item.clone();
        }
        let callbacks: Vec<PlayerRendererCb> = self
            .inner
            .borrow()
            .listeners
            .values()
            .cloned()
            .collect();
        for cb in callbacks {
            cb(item.clone());
        }
    }

    pub fn add_renderer_listener(&self, cb: PlayerRendererCb) -> usize {
        let mut inner = self.inner.borrow_mut();
        let id = inner.next_listener_id;
        inner.next_listener_id += 1;
        inner.listeners.insert(id, cb);
        id
    }

    pub fn remove_listener(&self, id: usize) {
        self.inner.borrow_mut().listeners.remove(&id);
    }
}

impl Default for VlcPlayer {
    fn default() -> Self {
        Self::new()
    }
}

type RdItemCb = Rc<dyn Fn(Arc<VlcRendererItem>)>;

struct RdInner {
    name: String,
    items: Vec<Arc<VlcRendererItem>>,
    on_added: Option<RdItemCb>,
    on_removed: Option<RdItemCb>,
}

/// Pure-Rust representation of `vlc_renderer_discovery_t`.
#[derive(Clone)]
pub struct VlcRendererDiscovery {
    inner: Rc<RefCell<RdInner>>,
}

impl VlcRendererDiscovery {
    pub fn new(
        name: impl Into<String>,
        on_added: RdItemCb,
        on_removed: RdItemCb,
    ) -> Self {
        Self {
            inner: Rc::new(RefCell::new(RdInner {
                name: name.into(),
                items: Vec::new(),
                on_added: Some(on_added),
                on_removed: Some(on_removed),
            })),
        }
    }

    pub fn name(&self) -> String {
        self.inner.borrow().name.clone()
    }

    /// Mirrors `vlc_rd_add_item(rd, item)`.
    pub fn add_item(&self, item: Arc<VlcRendererItem>) {
        let on_added = {
            let mut inner = self.inner.borrow_mut();
            inner.items.push(item.clone());
            inner.on_added.clone()
        };
        if let Some(cb) = on_added {
            cb(item);
        }
    }

    /// Mirrors `vlc_rd_remove_item(rd, item)`.
    pub fn remove_item(&self, item: &Arc<VlcRendererItem>) -> bool {
        let (removed, on_removed) = {
            let mut inner = self.inner.borrow_mut();
            if let Some(pos) = inner.items.iter().position(|x| Arc::ptr_eq(x, item)) {
                inner.items.remove(pos);
                (true, inner.on_removed.clone())
            } else {
                (false, None)
            }
        };
        if let Some(cb) = on_removed {
            cb(item.clone());
        }
        removed
    }

    pub fn item_count(&self) -> usize {
        self.inner.borrow().items.len()
    }
}

struct TestingEnvInner {
    player: VlcPlayer,
    render_discovery: Option<VlcRendererDiscovery>,
    render_discovery_probe_enabled: bool,
    initialized: bool,
}

/// Pure-Rust port of `VLCTestingEnv` from `vlc_stub_modules.hpp`.
#[derive(Clone)]
pub struct VlcTestingEnv {
    inner: Rc<RefCell<TestingEnvInner>>,
}

impl VlcTestingEnv {
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(TestingEnvInner {
                player: VlcPlayer::new(),
                render_discovery: None,
                render_discovery_probe_enabled: true,
                initialized: false,
            })),
        }
    }

    pub fn init(&self) -> VlcResult<()> {
        let mut inner = self.inner.borrow_mut();
        inner.initialized = true;
        Ok(())
    }

    pub fn is_initialized(&self) -> bool {
        self.inner.borrow().initialized
    }

    pub fn player(&self) -> VlcPlayer {
        self.inner.borrow().player.clone()
    }

    pub fn render_discovery(&self) -> Option<VlcRendererDiscovery> {
        self.inner.borrow().render_discovery.clone()
    }

    pub fn set_render_discovery_probe_enabled(&self, enabled: bool) {
        self.inner.borrow_mut().render_discovery_probe_enabled = enabled;
    }

    pub fn render_discovery_probe_enabled(&self) -> bool {
        self.inner.borrow().render_discovery_probe_enabled
    }

    fn open_discovery(
        &self,
        on_added: RdItemCb,
        on_removed: RdItemCb,
    ) -> VlcResult<VlcRendererDiscovery> {
        let mut inner = self.inner.borrow_mut();
        if !inner.initialized {
            return Err(VlcError::NoObj);
        }
        if !inner.render_discovery_probe_enabled {
            return Err(VlcError::NotFound(
                "renderer discovery probe disabled".to_string(),
            ));
        }
        let rd = VlcRendererDiscovery::new("stub_rd", on_added, on_removed);
        inner.render_discovery = Some(rd.clone());
        Ok(rd)
    }

    fn close_discovery(&self) {
        self.inner.borrow_mut().render_discovery = None;
    }
}

impl Default for VlcTestingEnv {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
struct ItemEntry {
    render_item: Arc<VlcRendererItem>,
    current_scan: bool,
}

struct RendererManagerInner {
    env: VlcTestingEnv,
    player: VlcPlayer,
    player_listener_id: Option<usize>,
    status: RendererStatus,
    scan_active: bool,
    scan_remain: u32,
    items_index: Vec<String>,
    items: HashMap<String, ItemEntry>,
    selected_item: Option<Arc<VlcRendererItem>>,
    tester: Option<Rc<RefCell<ModelTester>>>,
}

impl RendererManagerInner {
    fn emit(&self, event: ModelEvent) {
        if let Some(tester) = &self.tester {
            tester
                .borrow_mut()
                .on_event(event)
                .expect("QAbstractItemModelTester invariant violated");
        }
    }

    fn set_status(&mut self, status: RendererStatus) {
        if self.status == status {
            return;
        }
        self.status = status;
        self.emit(ModelEvent::StatusChanged(status));
    }

    fn item_row(&self, item: &Arc<VlcRendererItem>) -> Option<usize> {
        let key = item.key();
        self.items_index.iter().position(|k| k == &key)
    }

    fn on_renderer_added(&mut self, item: Arc<VlcRendererItem>) {
        let key = item.key();
        if let Some(entry) = self.items.get_mut(&key) {
            entry.current_scan = true;
        } else {
            let insert_idx = self.items_index.len();
            self.emit(ModelEvent::RowsAboutToBeInserted {
                first: insert_idx,
                last: insert_idx,
            });
            self.items.insert(
                key.clone(),
                ItemEntry {
                    render_item: item,
                    current_scan: true,
                },
            );
            self.items_index.push(key);
            self.emit(ModelEvent::RowsInserted {
                first: insert_idx,
                last: insert_idx,
                new_count: self.items_index.len(),
            });
        }
    }

    fn on_renderer_removed(&mut self, item: &Arc<VlcRendererItem>) {
        let key = item.key();
        if !self.items.contains_key(&key) {
            return;
        }
        let is_selected = self
            .selected_item
            .as_ref()
            .is_some_and(|sel| Arc::ptr_eq(sel, item));
        if !is_selected && self.status == RendererStatus::Running {
            if let Some(index) = self.items_index.iter().position(|k| k == &key) {
                self.emit(ModelEvent::RowsAboutToBeRemoved {
                    first: index,
                    last: index,
                });
                self.items.remove(&key);
                self.items_index.remove(index);
                self.emit(ModelEvent::RowsRemoved {
                    first: index,
                    last: index,
                    new_count: self.items_index.len(),
                });
            }
        }
    }

    fn on_player_renderer_changed(&mut self, render_item: Option<Arc<VlcRendererItem>>) {
        let same = match (&self.selected_item, &render_item) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }

        if let Some(old_item) = self.selected_item.take()
            && let Some(old_row) = self.item_row(&old_item)
        {
            self.emit(ModelEvent::DataChanged {
                row: old_row,
                roles: vec![RendererRole::CheckStateRole, RendererRole::Selected],
            });
        }

        if let Some(new_item) = render_item {
            let new_row = self.item_row(&new_item);
            self.selected_item = Some(new_item.clone());
            if let Some(row) = new_row {
                self.emit(ModelEvent::DataChanged {
                    row,
                    roles: vec![RendererRole::CheckStateRole, RendererRole::Selected],
                });
            } else {
                let insert_idx = self.items_index.len();
                let key = new_item.key();
                self.emit(ModelEvent::RowsAboutToBeInserted {
                    first: insert_idx,
                    last: insert_idx,
                });
                self.items.insert(
                    key.clone(),
                    ItemEntry {
                        render_item: new_item,
                        current_scan: false,
                    },
                );
                self.items_index.push(key);
                self.emit(ModelEvent::RowsInserted {
                    first: insert_idx,
                    last: insert_idx,
                    new_count: self.items_index.len(),
                });
            }
        }

        self.emit(ModelEvent::UseRendererChanged(
            self.selected_item.is_some(),
        ));
    }

    fn stop_scan(&mut self) {
        self.scan_active = false;
        self.env.close_discovery();

        let selected = self.selected_item.clone();
        for i in (0..self.items_index.len()).rev() {
            let key = self.items_index[i].clone();
            let should_remove = match self.items.get(&key) {
                Some(entry) => {
                    let is_selected = selected
                        .as_ref()
                        .is_some_and(|sel| Arc::ptr_eq(sel, &entry.render_item));
                    !entry.current_scan && !is_selected
                }
                None => false,
            };

            if should_remove {
                self.emit(ModelEvent::RowsAboutToBeRemoved { first: i, last: i });
                self.items.remove(&key);
                self.items_index.remove(i);
                self.emit(ModelEvent::RowsRemoved {
                    first: i,
                    last: i,
                    new_count: self.items_index.len(),
                });
            } else if let Some(entry) = self.items.get_mut(&key) {
                entry.current_scan = false;
            }
        }

        self.set_status(RendererStatus::Idle);
    }
}

/// Pure-Rust port of `RendererManager` (`modules/gui/qt/util/renderer_manager.cpp`)
/// exercising the exact API surface tested by `test_renderer_manager_model.cpp`.
pub struct RendererManager {
    inner: Rc<RefCell<RendererManagerInner>>,
}

impl RendererManager {
    pub fn new(env: VlcTestingEnv, player: VlcPlayer, tester: Option<Rc<RefCell<ModelTester>>>) -> Self {
        let inner = Rc::new(RefCell::new(RendererManagerInner {
            env,
            player: player.clone(),
            player_listener_id: None,
            status: RendererStatus::Idle,
            scan_active: false,
            scan_remain: 0,
            items_index: Vec::new(),
            items: HashMap::new(),
            selected_item: None,
            tester,
        }));

        let weak: Weak<RefCell<RendererManagerInner>> = Rc::downgrade(&inner);
        let listener_id = player.add_renderer_listener(Rc::new(move |new_item| {
            if let Some(rc) = weak.upgrade() {
                rc.borrow_mut().on_player_renderer_changed(new_item);
            }
        }));
        inner.borrow_mut().player_listener_id = Some(listener_id);

        Self { inner }
    }

    pub fn start_scan(&self) {
        let (already_active, env) = {
            let inner = self.inner.borrow();
            (inner.scan_active, inner.env.clone())
        };
        if already_active {
            return;
        }

        let weak_add = Rc::downgrade(&self.inner);
        let weak_rem = Rc::downgrade(&self.inner);
        let open_res = env.open_discovery(
            Rc::new(move |item| {
                if let Some(rc) = weak_add.upgrade() {
                    rc.borrow_mut().on_renderer_added(item);
                }
            }),
            Rc::new(move |item| {
                if let Some(rc) = weak_rem.upgrade() {
                    rc.borrow_mut().on_renderer_removed(&item);
                }
            }),
        );

        let mut inner = self.inner.borrow_mut();
        if open_res.is_err() {
            inner.set_status(RendererStatus::Failed);
            return;
        }

        inner.scan_remain = RENDERER_SCAN_TIMEOUT_SEC;
        inner.scan_active = true;
        inner.set_status(RendererStatus::Running);
        inner.emit(ModelEvent::ScanRemainChanged(RENDERER_SCAN_TIMEOUT_SEC));
    }

    pub fn stop_scan(&self) {
        self.inner.borrow_mut().stop_scan();
    }

    /// Advances the scan timer by one second, stopping when `scan_remain` reaches zero.
    pub fn tick_scan_timer(&self) {
        let mut inner = self.inner.borrow_mut();
        if inner.scan_active && inner.scan_remain > 0 {
            inner.scan_remain -= 1;
            let remain = inner.scan_remain;
            inner.emit(ModelEvent::ScanRemainChanged(remain));
        } else {
            inner.stop_scan();
        }
    }

    pub fn disable_renderer(&self) {
        let (has_selected, player) = {
            let inner = self.inner.borrow();
            (inner.selected_item.is_some(), inner.player.clone())
        };
        if !has_selected {
            return;
        }
        player.set_renderer(None);
    }

    pub fn row_count(&self) -> usize {
        self.inner.borrow().items_index.len()
    }

    pub fn get_status(&self) -> RendererStatus {
        self.inner.borrow().status
    }

    pub fn get_scan_remain(&self) -> u32 {
        self.inner.borrow().scan_remain
    }

    pub fn use_renderer(&self) -> bool {
        self.inner.borrow().selected_item.is_some()
    }

    pub fn data(&self, row: usize, role: RendererRole) -> RendererValue {
        let inner = self.inner.borrow();
        let Some(key) = inner.items_index.get(row) else {
            return RendererValue::None;
        };
        let Some(entry) = inner.items.get(key) else {
            return RendererValue::None;
        };
        let item = &entry.render_item;
        let is_selected = inner
            .selected_item
            .as_ref()
            .is_some_and(|sel| Arc::ptr_eq(sel, item));

        match role {
            RendererRole::DisplayRole | RendererRole::Name => RendererValue::Str(item.name.clone()),
            RendererRole::Type => RendererValue::Str(item.item_type.clone()),
            RendererRole::DemuxFilter => {
                RendererValue::Str(item.demux_filter.clone().unwrap_or_default())
            }
            RendererRole::Sout => RendererValue::Str(item.sout.clone()),
            RendererRole::IconUri | RendererRole::DecorationRole => {
                if let Some(uri) = &item.icon_uri {
                    RendererValue::Str(uri.clone())
                } else if (item.flags as u32 & VLC_RENDERER_CAN_VIDEO) != 0 {
                    RendererValue::Str("qrc://menu/movie.svg".to_string())
                } else {
                    RendererValue::Str("qrc://menu/music.svg".to_string())
                }
            }
            RendererRole::Flags => RendererValue::Int(item.flags),
            RendererRole::Selected | RendererRole::CheckStateRole => {
                RendererValue::Bool(is_selected)
            }
        }
    }

    pub fn set_data(&self, row: usize, value: RendererValue, role: RendererRole) -> bool {
        let (target_item, player) = {
            let inner = self.inner.borrow();
            let Some(key) = inner.items_index.get(row) else {
                return false;
            };
            let Some(entry) = inner.items.get(key) else {
                return false;
            };
            (entry.render_item.clone(), inner.player.clone())
        };

        match role {
            RendererRole::CheckStateRole | RendererRole::Selected => {
                let Some(enable_renderer) = value.as_bool() else {
                    return false;
                };
                player.set_renderer(if enable_renderer {
                    Some(target_item)
                } else {
                    None
                });
                true
            }
            _ => false,
        }
    }

    /// Mirrors `RendererManager::roleNames()`.
    /// Note: upstream `renderer_manager.cpp` literally maps `SOUT -> "sour"`.
    pub fn role_names(&self) -> Vec<(RendererRole, &'static str)> {
        vec![
            (RendererRole::Name, "name"),
            (RendererRole::Type, "type"),
            (RendererRole::DemuxFilter, "demuxFilter"),
            (RendererRole::Sout, "sour"),
            (RendererRole::IconUri, "iconUri"),
            (RendererRole::Flags, "flags"),
        ]
    }
}

impl Drop for RendererManager {
    fn drop(&mut self) {
        let listener_id = {
            let mut inner = self.inner.borrow_mut();
            inner.stop_scan();
            inner.player_listener_id.take()
        };
        if let Some(id) = listener_id {
            self.inner.borrow().player.remove_listener(id);
        }
    }
}

/// Port of `TestClass` from `modules/gui/qt/tests/test_renderer_manager_model.cpp`.
pub struct TestRendererManagerModel {
    env: Option<VlcTestingEnv>,
    player: Option<VlcPlayer>,
    tester: Option<Rc<RefCell<ModelTester>>>,
    model: Option<RendererManager>,
}

impl TestRendererManagerModel {
    pub fn new() -> Self {
        Self {
            env: None,
            player: None,
            tester: None,
            model: None,
        }
    }

    fn rd(&self) -> Option<VlcRendererDiscovery> {
        self.env.as_ref().and_then(|e| e.render_discovery())
    }

    fn push_dummy_rd_item(&self, i: i32) -> Arc<VlcRendererItem> {
        let name = format!("name{i}");
        let sout = format!("dummy://{i}.{i}.{i}.{i}:{i}");
        let item = VlcRendererItem::new(
            "type",
            &name,
            &sout,
            Some("extra sout"),
            None,
            Some("icon://"),
            i,
        )
        .expect("dummy renderer item creation should succeed");
        let rd = self.rd().expect("renderDiscovery must be active");
        rd.add_item(item.clone());
        item
    }

    fn check_dummy_rd_item(&self, row: usize, id: Option<i32>) {
        let id = id.unwrap_or(row as i32);
        let model = self.model.as_ref().expect("model initialized");
        assert_eq!(
            model.data(row, RendererRole::Type),
            RendererValue::Str("type".to_string())
        );
        assert_eq!(
            model.data(row, RendererRole::Name),
            RendererValue::Str(format!("name{id}"))
        );
        assert_eq!(
            model.data(row, RendererRole::Sout),
            RendererValue::Str(format!(
                "dummy{{ip={id}.{id}.{id}.{id},port={id},device-name=name{id},extra sout}}"
            ))
        );
        assert_eq!(
            model.data(row, RendererRole::IconUri),
            RendererValue::Str("icon://".to_string())
        );
        assert_eq!(
            model.data(row, RendererRole::Flags),
            RendererValue::Int(id)
        );
    }

    pub fn init_test_case(&mut self) {
        let env = VlcTestingEnv::new();
        assert!(env.init().is_ok());
        self.player = Some(env.player());
        self.env = Some(env);
    }

    pub fn cleanup_test_case(&mut self) {
        self.player = None;
        self.env = None;
    }

    pub fn init(&mut self) {
        let env = self.env.as_ref().expect("env initialized").clone();
        let player = self.player.as_ref().expect("player initialized").clone();
        env.set_render_discovery_probe_enabled(true);
        let tester = Rc::new(RefCell::new(ModelTester::new(0)));
        let model = RendererManager::new(env, player, Some(tester.clone()));
        assert!(self.rd().is_none());
        self.tester = Some(tester);
        self.model = Some(model);
    }

    pub fn cleanup(&mut self) {
        if let Some(tester) = &self.tester {
            assert!(tester.borrow().is_clean());
        }
        self.model = None;
        self.tester = None;
        assert!(self.rd().is_none());
    }

    pub fn test_empty(&self) {
        let model = self.model.as_ref().unwrap();
        assert!(self.rd().is_none());
        assert_eq!(model.row_count(), 0);
        model.start_scan();
        assert!(self.rd().is_some());
        assert_eq!(model.row_count(), 0);
        assert_eq!(model.get_status(), RendererStatus::Running);
        model.stop_scan();
        assert!(self.rd().is_none());
        assert_eq!(model.row_count(), 0);
        assert_eq!(model.get_status(), RendererStatus::Idle);
    }

    pub fn test_static(&self) {
        let model = self.model.as_ref().unwrap();
        assert_eq!(model.row_count(), 0);
        model.start_scan();
        assert_eq!(model.row_count(), 0);
        assert_eq!(model.get_status(), RendererStatus::Running);
        assert!(self.rd().is_some());

        for i in 0..5 {
            self.push_dummy_rd_item(i);
            assert_eq!(model.row_count(), (i + 1) as usize);
            self.check_dummy_rd_item(i as usize, None);
        }
        model.stop_scan();

        assert_eq!(model.row_count(), 5);
        assert_eq!(model.get_status(), RendererStatus::Idle);
        for i in 0..5 {
            self.check_dummy_rd_item(i, None);
        }
        assert!(self.rd().is_none());
    }

    pub fn test_two_passes_identical(&self) {
        let model = self.model.as_ref().unwrap();
        model.start_scan();
        assert!(self.rd().is_some());
        assert_eq!(model.row_count(), 0);
        for i in 0..5 {
            self.push_dummy_rd_item(i);
        }
        assert_eq!(model.row_count(), 5);
        model.stop_scan();
        assert_eq!(model.row_count(), 5);

        model.start_scan();
        assert_eq!(model.row_count(), 5);
        for i in 0..5 {
            self.push_dummy_rd_item(i);
        }
        assert_eq!(model.row_count(), 5);
        model.stop_scan();
        assert_eq!(model.row_count(), 5);
        assert_eq!(model.get_status(), RendererStatus::Idle);
        for i in 0..5 {
            self.check_dummy_rd_item(i, None);
        }
    }

    pub fn test_two_passes_different(&self) {
        let model = self.model.as_ref().unwrap();
        model.start_scan();
        for i in 0..5 {
            self.push_dummy_rd_item(i);
        }
        model.stop_scan();

        model.start_scan();
        assert_eq!(model.row_count(), 5);
        for i in 0..3 {
            self.push_dummy_rd_item(i);
        }
        assert_eq!(model.row_count(), 5);
        model.stop_scan();
        assert_eq!(model.row_count(), 3);
        assert_eq!(model.get_status(), RendererStatus::Idle);
        for i in 0..3 {
            self.check_dummy_rd_item(i, None);
        }
    }

    pub fn test_removed_item(&self) {
        let model = self.model.as_ref().unwrap();
        model.start_scan();
        for i in 0..3 {
            self.push_dummy_rd_item(i);
        }
        let item = self.push_dummy_rd_item(3);
        for i in 4..=6 {
            self.push_dummy_rd_item(i);
        }
        assert_eq!(model.row_count(), 7);
        self.rd().unwrap().remove_item(&item);
        assert_eq!(model.row_count(), 6);
        model.stop_scan();
        assert_eq!(model.row_count(), 6);

        for i in 0..3 {
            self.check_dummy_rd_item(i, Some(i as i32));
        }
        for i in 3..6 {
            self.check_dummy_rd_item(i, Some((i + 1) as i32));
        }
    }

    pub fn test_renderer_selection(&self) {
        let model = self.model.as_ref().unwrap();
        let player = self.player.as_ref().unwrap();
        model.start_scan();

        let _r0 = self.push_dummy_rd_item(0);
        let _r1 = self.push_dummy_rd_item(1);
        let r2 = self.push_dummy_rd_item(2);
        let r3 = self.push_dummy_rd_item(3);
        let r4 = self.push_dummy_rd_item(4);

        assert!(!model.use_renderer());
        for i in 0..5 {
            assert_eq!(
                model.data(i, RendererRole::Selected),
                RendererValue::Bool(false)
            );
        }

        // Select a first renderer (row 3).
        assert!(model.set_data(3, RendererValue::Bool(true), RendererRole::Selected));
        assert!(model.use_renderer());
        for i in 0..5 {
            assert_eq!(
                model.data(i, RendererRole::Selected),
                RendererValue::Bool(i == 3)
            );
        }
        assert!(Arc::ptr_eq(&player.get_renderer().unwrap(), &r3));

        // Select another renderer (row 2).
        assert!(model.set_data(2, RendererValue::Bool(true), RendererRole::Selected));
        assert!(model.use_renderer());
        for i in 0..5 {
            assert_eq!(
                model.data(i, RendererRole::Selected),
                RendererValue::Bool(i == 2)
            );
        }
        assert!(Arc::ptr_eq(&player.get_renderer().unwrap(), &r2));

        // Deselect renderer from index.
        assert!(model.set_data(2, RendererValue::Bool(false), RendererRole::Selected));
        assert!(!model.use_renderer());
        for i in 0..5 {
            assert_eq!(
                model.data(i, RendererRole::Selected),
                RendererValue::Bool(false)
            );
        }
        assert!(player.get_renderer().is_none());

        // Re-select renderer then deselect it using disable_renderer.
        assert!(model.set_data(2, RendererValue::Bool(true), RendererRole::Selected));
        model.disable_renderer();
        assert!(!model.use_renderer());
        for i in 0..5 {
            assert_eq!(
                model.data(i, RendererRole::Selected),
                RendererValue::Bool(false)
            );
        }

        // Make the player select the renderer itself.
        player.set_renderer(Some(r4));
        assert!(model.use_renderer());
        for i in 0..5 {
            assert_eq!(
                model.data(i, RendererRole::Selected),
                RendererValue::Bool(i == 4)
            );
        }

        // Then make the player unselect the renderer.
        player.set_renderer(None);
        assert!(!model.use_renderer());
        for i in 0..5 {
            assert_eq!(
                model.data(i, RendererRole::Selected),
                RendererValue::Bool(false)
            );
        }
    }

    pub fn test_selection_lost(&self) {
        let model = self.model.as_ref().unwrap();
        model.start_scan();

        let r0 = self.push_dummy_rd_item(0);
        let r1 = self.push_dummy_rd_item(1);
        let r2 = self.push_dummy_rd_item(2);
        let r3 = self.push_dummy_rd_item(3);
        let r4 = self.push_dummy_rd_item(4);

        assert!(model.set_data(3, RendererValue::Bool(true), RendererRole::Selected));

        // Selected item is removed from discovery; model keeps holding it.
        assert_eq!(model.row_count(), 5);
        self.rd().unwrap().remove_item(&r3);
        assert!(model.use_renderer());
        assert_eq!(model.row_count(), 5);

        // Disable the renderer; item stays until next scan completes.
        assert!(model.set_data(3, RendererValue::Bool(false), RendererRole::Selected));
        assert!(!model.use_renderer());
        assert_eq!(model.row_count(), 5);
        model.stop_scan();
        assert_eq!(model.row_count(), 5);

        // Item is gone after next scan without r3.
        model.start_scan();
        let rd = self.rd().unwrap();
        rd.add_item(r0.clone());
        rd.add_item(r1.clone());
        rd.add_item(r2);
        rd.add_item(r4);
        model.stop_scan();
        assert_eq!(model.row_count(), 4);

        // Not finding the selected item again should keep it in the model.
        assert!(model.set_data(2, RendererValue::Bool(true), RendererRole::Selected));
        model.start_scan();
        let rd = self.rd().unwrap();
        rd.add_item(r0);
        rd.add_item(r1);
        model.stop_scan();
        assert_eq!(model.row_count(), 3);
        assert_eq!(
            model.data(2, RendererRole::Selected),
            RendererValue::Bool(true)
        );
        assert!(model.use_renderer());

        model.start_scan();
        model.stop_scan();
        assert_eq!(model.row_count(), 1);
        assert_eq!(
            model.data(0, RendererRole::Selected),
            RendererValue::Bool(true)
        );
        assert!(model.use_renderer());
    }

    pub fn test_no_stop_scan_deletion(&self) {
        let model = self.model.as_ref().unwrap();
        model.start_scan();
    }

    pub fn test_no_probes(&self) {
        let env = self.env.as_ref().unwrap();
        let model = self.model.as_ref().unwrap();
        env.set_render_discovery_probe_enabled(false);
        assert_eq!(model.get_status(), RendererStatus::Idle);
        model.start_scan();
        assert_eq!(model.get_status(), RendererStatus::Failed);
        assert_eq!(model.row_count(), 0);
        assert!(self.rd().is_none());
        env.set_render_discovery_probe_enabled(true);
    }
}

impl Default for TestRendererManagerModel {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_no_probes_and_no_stop_scan_deletion() {
        let mut suite = TestRendererManagerModel::new();
        suite.init_test_case();

        suite.init();
        suite.test_empty();
        suite.cleanup();

        suite.init();
        suite.test_no_probes();
        suite.cleanup();

        suite.init();
        suite.test_no_stop_scan_deletion();
        suite.cleanup();

        suite.cleanup_test_case();
    }

    #[test]
    fn static_and_two_pass_scans() {
        let mut suite = TestRendererManagerModel::new();
        suite.init_test_case();

        suite.init();
        suite.test_static();
        suite.cleanup();

        suite.init();
        suite.test_two_passes_identical();
        suite.cleanup();

        suite.init();
        suite.test_two_passes_different();
        suite.cleanup();

        suite.cleanup_test_case();
    }

    #[test]
    fn removed_item_and_renderer_selection() {
        let mut suite = TestRendererManagerModel::new();
        suite.init_test_case();

        suite.init();
        suite.test_removed_item();
        suite.cleanup();

        suite.init();
        suite.test_renderer_selection();
        suite.cleanup();

        suite.cleanup_test_case();
    }

    #[test]
    fn selection_lost_and_scan_countdown_constants() {
        let mut suite = TestRendererManagerModel::new();
        suite.init_test_case();

        suite.init();
        suite.test_selection_lost();
        suite.cleanup();

        suite.init();
        let model = suite.model.as_ref().unwrap();
        assert_eq!(RENDERER_SCAN_TIMEOUT_TICK, 20 * CLOCK_FREQ);
        model.start_scan();
        assert_eq!(model.get_scan_remain(), RENDERER_SCAN_TIMEOUT_SEC);
        for _ in 0..RENDERER_SCAN_TIMEOUT_SEC {
            model.tick_scan_timer();
        }
        assert_eq!(model.get_scan_remain(), 0);
        assert_eq!(model.get_status(), RendererStatus::Running);
        model.tick_scan_timer();
        assert_eq!(model.get_status(), RendererStatus::Idle);
        suite.cleanup();

        suite.cleanup_test_case();
    }
}
