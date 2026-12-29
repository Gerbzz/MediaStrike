//! Pure-Rust port of `videolan/vlc` `src/player/vout.c` (Player vout implementation).
//!
//! Upstream provenance:
//! - Original file: `src/player/vout.c`
//! - Copyright (C) 2018-2019 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

/// Variable name for fullscreen toggle on a vout object.
pub const VOUT_VAR_FULLSCREEN: &str = "fullscreen";

/// Variable name for desktop wallpaper mode on a vout object.
pub const VOUT_VAR_WALLPAPER: &str = "video-wallpaper";

/// Variable name for triggering a video snapshot on a vout object.
pub const VOUT_VAR_SNAPSHOT: &str = "video-snapshot";

/// Vout variables monitored for OSD feedback (`osd_vars` in `src/player/vout.c`).
pub const OSD_VARS: [&str; 12] = [
    "aspect-ratio",
    "autoscale",
    "crop",
    "crop-bottom",
    "crop-top",
    "crop-left",
    "crop-right",
    "deinterlace",
    "deinterlace-mode",
    "sub-margin",
    "secondary-sub-margin",
    "zoom",
];

static NEXT_OBJECT_ID: AtomicU64 = AtomicU64::new(1);

fn next_object_id() -> u64 {
    NEXT_OBJECT_ID.fetch_add(1, Ordering::Relaxed)
}

/// Variable type tag matching VLC `VLC_VAR_*` types used by `var_SetChecked`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcVarType {
    Void,
    Bool,
    Int,
    String,
    Float,
    Coords,
}

impl VlcVarType {
    /// Returns `true` when `val` matches this variable type.
    pub fn matches(self, val: &VlcValue) -> bool {
        matches!(
            (self, val),
            (Self::Void, VlcValue::Void)
                | (Self::Bool, VlcValue::Bool(_))
                | (Self::Int, VlcValue::Int(_))
                | (Self::String, VlcValue::String(_))
                | (Self::Float, VlcValue::Float(_))
                | (Self::Coords, VlcValue::Coords { .. })
        )
    }
}

/// Tag identifying a registered variable callback so it can be removed cleanly
/// without raw function-pointer/context-pointer equality.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VarCallbackKey {
    pub scope: &'static str,
    pub owner_id: u64,
}

/// Callback invoked when a vout variable changes or is triggered.
pub type VoutVarCallback =
    Arc<dyn Fn(&VoutThread, &str, &VlcValue, &VlcValue) -> VlcResult<()> + Send + Sync>;

/// OSD callback invoked when any variable in [`OSD_VARS`] changes.
pub type OsdVarCallback =
    Arc<dyn Fn(&VoutThread, &str, &VlcValue, &VlcValue) -> VlcResult<()> + Send + Sync>;

#[derive(Clone)]
struct VarCallbackEntry {
    key: VarCallbackKey,
    callback: VoutVarCallback,
}

#[derive(Clone)]
struct VoutVarSlot {
    var_type: VlcVarType,
    value: VlcValue,
    callbacks: Vec<VarCallbackEntry>,
}

impl VoutVarSlot {
    fn new(var_type: VlcVarType, value: VlcValue) -> Self {
        Self {
            var_type,
            value,
            callbacks: Vec::new(),
        }
    }
}

/// Video output thread state (`vout_thread_t` abstraction for player vout control).
#[derive(Debug)]
pub struct VoutThread {
    id: u64,
    is_dummy: bool,
    vars: Mutex<HashMap<String, VoutVarSlot>>,
    trigger_counts: Mutex<HashMap<String, u64>>,
}

impl std::fmt::Debug for VoutVarSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VoutVarSlot")
            .field("var_type", &self.var_type)
            .field("value", &self.value)
            .field("callback_count", &self.callbacks.len())
            .finish()
    }
}

impl VoutThread {
    /// Creates a new video output thread with standard VLC player/OSD variables initialized.
    pub fn new(is_dummy: bool) -> Self {
        let mut vars = HashMap::new();
        vars.insert(
            VOUT_VAR_FULLSCREEN.to_string(),
            VoutVarSlot::new(VlcVarType::Bool, VlcValue::Bool(false)),
        );
        vars.insert(
            VOUT_VAR_WALLPAPER.to_string(),
            VoutVarSlot::new(VlcVarType::Bool, VlcValue::Bool(false)),
        );
        vars.insert(
            VOUT_VAR_SNAPSHOT.to_string(),
            VoutVarSlot::new(VlcVarType::Void, VlcValue::Void),
        );
        for &name in &OSD_VARS {
            let slot = match name {
                "autoscale" => VoutVarSlot::new(VlcVarType::Bool, VlcValue::Bool(true)),
                "crop-bottom" | "crop-top" | "crop-left" | "crop-right" | "sub-margin"
                | "secondary-sub-margin" => VoutVarSlot::new(VlcVarType::Int, VlcValue::Int(0)),
                "deinterlace" => VoutVarSlot::new(VlcVarType::Int, VlcValue::Int(0)),
                "zoom" => VoutVarSlot::new(VlcVarType::Float, VlcValue::Float(1.0)),
                _ => VoutVarSlot::new(VlcVarType::String, VlcValue::String(String::new())),
            };
            vars.insert(name.to_string(), slot);
        }

        Self {
            id: next_object_id(),
            is_dummy,
            vars: Mutex::new(vars),
            trigger_counts: Mutex::new(HashMap::new()),
        }
    }

    /// Unique identifier for this vout instance.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Returns `true` if this is the fallback dummy vout.
    pub fn is_dummy(&self) -> bool {
        self.is_dummy
    }

    /// Ensures a variable exists with the given type and initial value.
    pub fn var_create(&self, name: &str, var_type: VlcVarType, initial: VlcValue) -> VlcResult<()> {
        if !var_type.matches(&initial) {
            return Err(VlcError::BadVar);
        }
        let mut guard = self
            .vars
            .lock()
            .map_err(|_| VlcError::Generic("vout vars lock poisoned".to_string()))?;
        guard
            .entry(name.to_string())
            .or_insert_with(|| VoutVarSlot::new(var_type, initial));
        Ok(())
    }

    /// Reads a boolean variable (`var_GetBool`).
    pub fn var_get_bool(&self, name: &str) -> bool {
        let Ok(guard) = self.vars.lock() else {
            return false;
        };
        match guard.get(name).map(|slot| &slot.value) {
            Some(VlcValue::Bool(b)) => *b,
            _ => false,
        }
    }

    /// Reads a variable value (`var_GetChecked`).
    pub fn var_get(&self, name: &str) -> VlcResult<VlcValue> {
        let guard = self
            .vars
            .lock()
            .map_err(|_| VlcError::Generic("vout vars lock poisoned".to_string()))?;
        guard
            .get(name)
            .map(|slot| slot.value.clone())
            .ok_or(VlcError::NoVar)
    }

    /// Sets a typed variable and invokes registered variable callbacks (`var_SetChecked`).
    pub fn var_set_checked(
        &self,
        name: &str,
        var_type: VlcVarType,
        val: VlcValue,
    ) -> VlcResult<()> {
        if !var_type.matches(&val) {
            return Err(VlcError::BadVar);
        }

        let (old_val, callbacks) = {
            let mut guard = self
                .vars
                .lock()
                .map_err(|_| VlcError::Generic("vout vars lock poisoned".to_string()))?;
            let slot = guard.get_mut(name).ok_or(VlcError::NoVar)?;
            if slot.var_type != var_type {
                return Err(VlcError::BadVar);
            }
            let old = std::mem::replace(&mut slot.value, val.clone());
            (old, slot.callbacks.clone())
        };

        for entry in callbacks {
            (entry.callback)(self, name, &old_val, &val)?;
        }
        Ok(())
    }

    /// Triggers variable callbacks without changing the stored value (`var_TriggerCallback`).
    pub fn var_trigger_callback(&self, name: &str) -> VlcResult<()> {
        let (val, callbacks) = {
            let guard = self
                .vars
                .lock()
                .map_err(|_| VlcError::Generic("vout vars lock poisoned".to_string()))?;
            let slot = guard.get(name).ok_or(VlcError::NoVar)?;
            (slot.value.clone(), slot.callbacks.clone())
        };

        if let Ok(mut counts) = self.trigger_counts.lock() {
            *counts.entry(name.to_string()).or_insert(0) += 1;
        }

        for entry in callbacks {
            (entry.callback)(self, name, &val, &val)?;
        }
        Ok(())
    }

    /// Returns how many times `var_trigger_callback` was fired for `name`.
    pub fn trigger_count(&self, name: &str) -> u64 {
        self.trigger_counts
            .lock()
            .ok()
            .and_then(|counts| counts.get(name).copied())
            .unwrap_or(0)
    }

    /// Registers a variable callback (`var_AddCallback`).
    pub fn var_add_callback(&self, name: &str, key: VarCallbackKey, callback: VoutVarCallback) {
        if let Ok(mut guard) = self.vars.lock() {
            let slot = guard
                .entry(name.to_string())
                .or_insert_with(|| VoutVarSlot::new(VlcVarType::Void, VlcValue::Void));
            slot.callbacks.push(VarCallbackEntry { key, callback });
        }
    }

    /// Removes a previously registered variable callback matching `key` (`var_DelCallback`).
    pub fn var_del_callback(&self, name: &str, key: &VarCallbackKey) {
        if let Ok(mut guard) = self.vars.lock() {
            if let Some(slot) = guard.get_mut(name) {
                if let Some(pos) = slot.callbacks.iter().rposition(|entry| &entry.key == key) {
                    slot.callbacks.remove(pos);
                }
            }
        }
    }

    /// Returns the number of callbacks currently registered on `name`.
    pub fn callback_count(&self, name: &str) -> usize {
        self.vars
            .lock()
            .ok()
            .and_then(|guard| guard.get(name).map(|slot| slot.callbacks.len()))
            .unwrap_or(0)
    }
}

/// Manages active and dummy vout instances (`input_resource_t` vout slice).
#[derive(Debug)]
pub struct InputResource {
    dummy_vout: Arc<VoutThread>,
    vouts: Mutex<Vec<Arc<VoutThread>>>,
}

impl Default for InputResource {
    fn default() -> Self {
        Self::new()
    }
}

impl InputResource {
    /// Creates an `InputResource` with a fallback dummy vout and zero active vouts.
    pub fn new() -> Self {
        Self {
            dummy_vout: Arc::new(VoutThread::new(true)),
            vouts: Mutex::new(Vec::new()),
        }
    }

    /// Holds the primary active vout if one is available (`input_resource_HoldVout`).
    pub fn hold_vout(&self) -> Option<Arc<VoutThread>> {
        self.vouts
            .lock()
            .ok()
            .and_then(|list| list.first().cloned())
    }

    /// Holds the fallback dummy vout (`input_resource_HoldDummyVout`).
    pub fn hold_dummy_vout(&self) -> Arc<VoutThread> {
        Arc::clone(&self.dummy_vout)
    }

    /// Holds all active vouts (`input_resource_HoldVouts`).
    pub fn hold_vouts(&self) -> Vec<Arc<VoutThread>> {
        self.vouts
            .lock()
            .map(|list| list.clone())
            .unwrap_or_default()
    }

    /// Registers an active vout in the resource pool.
    pub fn add_vout(&self, vout: Arc<VoutThread>) {
        if let Ok(mut list) = self.vouts.lock() {
            if !list.iter().any(|existing| existing.id() == vout.id()) {
                list.push(vout);
            }
        }
    }

    /// Removes an active vout by its `id`, returning `true` if it was present.
    pub fn remove_vout(&self, vout_id: u64) -> bool {
        if let Ok(mut list) = self.vouts.lock() {
            if let Some(pos) = list.iter().position(|v| v.id() == vout_id) {
                list.remove(pos);
                return true;
            }
        }
        false
    }
}

/// Opaque listener handle returned by [`vlc_player_vout_add_listener`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcPlayerVoutListenerId(pub u64);

/// Player vout event callbacks (`struct vlc_player_vout_cbs`).
#[derive(Clone, Default)]
pub struct VlcPlayerVoutCbs {
    /// Called when the player and/or vout fullscreen state has changed.
    /// `vout` is `None` when applied player-wide, or `Some(vout)` for a specific vout.
    pub on_fullscreen_changed: Option<Arc<dyn Fn(Option<&VoutThread>, bool) + Send + Sync>>,
    /// Called when the player and/or vout wallpaper mode has changed.
    /// `vout` is `None` when applied player-wide, or `Some(vout)` for a specific vout.
    pub on_wallpaper_mode_changed: Option<Arc<dyn Fn(Option<&VoutThread>, bool) + Send + Sync>>,
}

#[derive(Clone)]
struct VoutListenerEntry {
    id: VlcPlayerVoutListenerId,
    cbs: VlcPlayerVoutCbs,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum VoutEvent {
    FullscreenChanged,
    WallpaperModeChanged,
}

/// Shared inner player state for vout listeners and resources (`vlc_player_t` vout fields).
struct VlcPlayerInner {
    id: u64,
    resource: Arc<InputResource>,
    vout_listeners_lock: Mutex<Vec<VoutListenerEntry>>,
    next_listener_id: AtomicU64,
    osd_callback: Mutex<Option<OsdVarCallback>>,
}

impl VlcPlayerInner {
    fn send_event(&self, event: VoutEvent, vout: Option<&VoutThread>, enabled: bool) {
        let snapshot = self
            .vout_listeners_lock
            .lock()
            .map(|listeners| listeners.clone())
            .unwrap_or_default();

        for listener in snapshot {
            match event {
                VoutEvent::FullscreenChanged => {
                    if let Some(cb) = &listener.cbs.on_fullscreen_changed {
                        cb(vout, enabled);
                    }
                }
                VoutEvent::WallpaperModeChanged => {
                    if let Some(cb) = &listener.cbs.on_wallpaper_mode_changed {
                        cb(vout, enabled);
                    }
                }
            }
        }
    }

    fn handle_vout_callback(
        &self,
        vout: &VoutThread,
        var: &str,
        oldval: &VlcValue,
        newval: &VlcValue,
    ) -> VlcResult<()> {
        match var {
            VOUT_VAR_FULLSCREEN => {
                if let (VlcValue::Bool(old_b), VlcValue::Bool(new_b)) = (oldval, newval) {
                    if old_b != new_b {
                        self.send_event(VoutEvent::FullscreenChanged, Some(vout), *new_b);
                    }
                    Ok(())
                } else {
                    Err(VlcError::BadVar)
                }
            }
            VOUT_VAR_WALLPAPER => {
                if let (VlcValue::Bool(old_b), VlcValue::Bool(new_b)) = (oldval, newval) {
                    if old_b != new_b {
                        self.send_event(VoutEvent::WallpaperModeChanged, Some(vout), *new_b);
                    }
                    Ok(())
                } else {
                    Err(VlcError::BadVar)
                }
            }
            _ => Err(VlcError::InvalidArg(format!(
                "unexpected vout callback variable: {var}"
            ))),
        }
    }

    fn handle_osd_callback(
        &self,
        vout: &VoutThread,
        var: &str,
        oldval: &VlcValue,
        newval: &VlcValue,
    ) -> VlcResult<()> {
        let cb = self
            .osd_callback
            .lock()
            .ok()
            .and_then(|guard| guard.clone());
        if let Some(cb) = cb {
            cb(vout, var, oldval, newval)?;
        }
        Ok(())
    }
}

/// Safe handle to a player's video output controller (`vlc_player_t`).
#[derive(Clone)]
pub struct VlcPlayer {
    inner: Arc<VlcPlayerInner>,
}

impl Default for VlcPlayer {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcPlayer {
    /// Creates a new player instance with a fresh [`InputResource`].
    pub fn new() -> Self {
        Self::with_resource(Arc::new(InputResource::new()))
    }

    /// Creates a player instance backed by the provided [`InputResource`].
    pub fn with_resource(resource: Arc<InputResource>) -> Self {
        Self {
            inner: Arc::new(VlcPlayerInner {
                id: next_object_id(),
                resource,
                vout_listeners_lock: Mutex::new(Vec::new()),
                next_listener_id: AtomicU64::new(1),
                osd_callback: Mutex::new(None),
            }),
        }
    }

    /// Unique identifier for this player instance.
    pub fn id(&self) -> u64 {
        self.inner.id
    }

    /// Returns a reference to the underlying [`InputResource`].
    pub fn resource(&self) -> &Arc<InputResource> {
        &self.inner.resource
    }

    /// Installs an optional OSD callback invoked when any [`OSD_VARS`] variable changes.
    pub fn set_osd_callback(&self, cb: Option<OsdVarCallback>) {
        if let Ok(mut guard) = self.inner.osd_callback.lock() {
            *guard = cb;
        }
    }
}

/// Port of `vlc_player_vout_Hold`: returns the active main vout, or the dummy vout if none.
pub fn vlc_player_vout_hold(player: &VlcPlayer) -> Arc<VoutThread> {
    player
        .inner
        .resource
        .hold_vout()
        .unwrap_or_else(|| player.inner.resource.hold_dummy_vout())
}

/// Port of `vlc_player_vout_HoldAll`: returns all active vouts, or `[dummy_vout]` when empty.
pub fn vlc_player_vout_hold_all(player: &VlcPlayer) -> Vec<Arc<VoutThread>> {
    let mut vouts = player.inner.resource.hold_vouts();
    if vouts.is_empty() {
        vouts.push(player.inner.resource.hold_dummy_vout());
    }
    vouts
}

/// Port of `vlc_player_vout_AddListener`: registers vout event callbacks and returns a listener id.
pub fn vlc_player_vout_add_listener(
    player: &VlcPlayer,
    cbs: VlcPlayerVoutCbs,
) -> VlcPlayerVoutListenerId {
    let id = VlcPlayerVoutListenerId(
        player
            .inner
            .next_listener_id
            .fetch_add(1, Ordering::Relaxed),
    );
    if let Ok(mut listeners) = player.inner.vout_listeners_lock.lock() {
        listeners.push(VoutListenerEntry { id, cbs });
    }
    id
}

/// Port of `vlc_player_vout_RemoveListener`: removes a previously registered vout listener.
pub fn vlc_player_vout_remove_listener(
    player: &VlcPlayer,
    id: VlcPlayerVoutListenerId,
) -> VlcResult<()> {
    let mut listeners = player
        .inner
        .vout_listeners_lock
        .lock()
        .map_err(|_| VlcError::Generic("vout listeners lock poisoned".to_string()))?;
    let pos = listeners
        .iter()
        .position(|entry| entry.id == id)
        .ok_or_else(|| VlcError::NotFound(format!("vout listener {:?}", id.0)))?;
    listeners.remove(pos);
    Ok(())
}

/// Port of `vlc_player_vout_IsFullscreen`.
pub fn vlc_player_vout_is_fullscreen(player: &VlcPlayer) -> bool {
    let vout = vlc_player_vout_hold(player);
    vout.var_get_bool(VOUT_VAR_FULLSCREEN)
}

/// Port of `vlc_player_VoutCallback`.
pub fn vlc_player_vout_callback(
    player: &VlcPlayer,
    vout: &VoutThread,
    var: &str,
    oldval: &VlcValue,
    newval: &VlcValue,
) -> VlcResult<()> {
    player
        .inner
        .handle_vout_callback(vout, var, oldval, newval)
}

fn vout_callback_key(player: &VlcPlayer) -> VarCallbackKey {
    VarCallbackKey {
        scope: "vlc_player_vout",
        owner_id: player.id(),
    }
}

fn osd_callback_key(player: &VlcPlayer) -> VarCallbackKey {
    VarCallbackKey {
        scope: "vlc_player_vout_osd",
        owner_id: player.id(),
    }
}

/// Port of `vlc_player_vout_AddCallbacks`: attaches fullscreen, wallpaper, and OSD callbacks
/// to `vout`.
pub fn vlc_player_vout_add_callbacks(player: &VlcPlayer, vout: &VoutThread) {
    let weak_player: Weak<VlcPlayerInner> = Arc::downgrade(&player.inner);
    let vout_key = vout_callback_key(player);
    let vout_cb: VoutVarCallback = {
        let weak = Weak::clone(&weak_player);
        Arc::new(move |vout_ref, var, oldval, newval| {
            if let Some(inner) = weak.upgrade() {
                inner.handle_vout_callback(vout_ref, var, oldval, newval)
            } else {
                Ok(())
            }
        })
    };

    vout.var_add_callback(VOUT_VAR_FULLSCREEN, vout_key.clone(), Arc::clone(&vout_cb));
    vout.var_add_callback(VOUT_VAR_WALLPAPER, vout_key, vout_cb);

    let osd_key = osd_callback_key(player);
    let osd_cb: VoutVarCallback = Arc::new(move |vout_ref, var, oldval, newval| {
        if let Some(inner) = weak_player.upgrade() {
            inner.handle_osd_callback(vout_ref, var, oldval, newval)
        } else {
            Ok(())
        }
    });

    for &var_name in &OSD_VARS {
        vout.var_add_callback(var_name, osd_key.clone(), Arc::clone(&osd_cb));
    }
}

/// Port of `vlc_player_vout_DelCallbacks`: detaches fullscreen, wallpaper, and OSD callbacks
/// from `vout`.
pub fn vlc_player_vout_del_callbacks(player: &VlcPlayer, vout: &VoutThread) {
    let vout_key = vout_callback_key(player);
    vout.var_del_callback(VOUT_VAR_FULLSCREEN, &vout_key);
    vout.var_del_callback(VOUT_VAR_WALLPAPER, &vout_key);

    let osd_key = osd_callback_key(player);
    for &var_name in &OSD_VARS {
        vout.var_del_callback(var_name, &osd_key);
    }
}

/// Port of `vlc_player_vout_SetVar`.
pub fn vlc_player_vout_set_var(
    player: &VlcPlayer,
    name: &str,
    var_type: VlcVarType,
    val: VlcValue,
) -> VlcResult<()> {
    let vout = vlc_player_vout_hold(player);
    vout.var_set_checked(name, var_type, val)
}

/// Port of `vlc_player_vout_TriggerOption`.
/// Does not use `vlc_player_vout_hold` since there is nothing to trigger on a dummy vout.
pub fn vlc_player_vout_trigger_option(player: &VlcPlayer, option: &str) -> VlcResult<()> {
    let Some(vout) = player.inner.resource.hold_vout() else {
        return Ok(());
    };
    vout.var_trigger_callback(option)
}

/// Port of `vlc_player_vout_SetFullscreen`.
pub fn vlc_player_vout_set_fullscreen(player: &VlcPlayer, enabled: bool) {
    let _ = vlc_player_vout_set_var(
        player,
        VOUT_VAR_FULLSCREEN,
        VlcVarType::Bool,
        VlcValue::Bool(enabled),
    );
    player
        .inner
        .send_event(VoutEvent::FullscreenChanged, None, enabled);
}

/// Port of `vlc_player_vout_IsWallpaperModeEnabled`.
pub fn vlc_player_vout_is_wallpaper_mode_enabled(player: &VlcPlayer) -> bool {
    let vout = vlc_player_vout_hold(player);
    vout.var_get_bool(VOUT_VAR_WALLPAPER)
}

/// Port of `vlc_player_vout_SetWallpaperModeEnabled`.
pub fn vlc_player_vout_set_wallpaper_mode_enabled(player: &VlcPlayer, enabled: bool) {
    let _ = vlc_player_vout_set_var(
        player,
        VOUT_VAR_WALLPAPER,
        VlcVarType::Bool,
        VlcValue::Bool(enabled),
    );
    player
        .inner
        .send_event(VoutEvent::WallpaperModeChanged, None, enabled);
}

/// Port of `vlc_player_vout_Snapshot`.
pub fn vlc_player_vout_snapshot(player: &VlcPlayer) {
    let _ = vlc_player_vout_trigger_option(player, VOUT_VAR_SNAPSHOT);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hold_and_hold_all_fallback_to_dummy_vout() {
        let player = VlcPlayer::new();

        let held = vlc_player_vout_hold(&player);
        assert!(held.is_dummy());

        let all = vlc_player_vout_hold_all(&player);
        assert_eq!(all.len(), 1);
        assert!(all[0].is_dummy());
        assert_eq!(all[0].id(), held.id());

        let active_vout = Arc::new(VoutThread::new(false));
        player.resource().add_vout(Arc::clone(&active_vout));

        let held_active = vlc_player_vout_hold(&player);
        assert!(!held_active.is_dummy());
        assert_eq!(held_active.id(), active_vout.id());

        let all_active = vlc_player_vout_hold_all(&player);
        assert_eq!(all_active.len(), 1);
        assert_eq!(all_active[0].id(), active_vout.id());
    }

    #[test]
    fn fullscreen_and_wallpaper_state_and_listener_events() {
        let player = VlcPlayer::new();
        let events: Arc<Mutex<Vec<(&'static str, Option<u64>, bool)>>> =
            Arc::new(Mutex::new(Vec::new()));

        let cbs = VlcPlayerVoutCbs {
            on_fullscreen_changed: Some({
                let events = Arc::clone(&events);
                Arc::new(move |vout, enabled| {
                    events
                        .lock()
                        .unwrap()
                        .push(("fullscreen", vout.map(|v| v.id()), enabled));
                })
            }),
            on_wallpaper_mode_changed: Some({
                let events = Arc::clone(&events);
                Arc::new(move |vout, enabled| {
                    events
                        .lock()
                        .unwrap()
                        .push(("wallpaper", vout.map(|v| v.id()), enabled));
                })
            }),
        };

        let listener_id = vlc_player_vout_add_listener(&player, cbs);
        assert!(!vlc_player_vout_is_fullscreen(&player));
        assert!(!vlc_player_vout_is_wallpaper_mode_enabled(&player));

        vlc_player_vout_set_fullscreen(&player, true);
        assert!(vlc_player_vout_is_fullscreen(&player));

        vlc_player_vout_set_wallpaper_mode_enabled(&player, true);
        assert!(vlc_player_vout_is_wallpaper_mode_enabled(&player));

        {
            let recorded = events.lock().unwrap();
            assert_eq!(
                *recorded,
                vec![("fullscreen", None, true), ("wallpaper", None, true)]
            );
        }

        vlc_player_vout_remove_listener(&player, listener_id).unwrap();
        assert!(vlc_player_vout_remove_listener(&player, listener_id).is_err());

        vlc_player_vout_set_fullscreen(&player, false);
        assert!(!vlc_player_vout_is_fullscreen(&player));
        assert_eq!(events.lock().unwrap().len(), 2);
    }

    #[test]
    fn add_and_del_callbacks_wire_vout_and_osd_vars() {
        let player = VlcPlayer::new();
        let vout = Arc::new(VoutThread::new(false));
        player.resource().add_vout(Arc::clone(&vout));

        let fs_events: Arc<Mutex<Vec<(u64, bool)>>> = Arc::new(Mutex::new(Vec::new()));
        let osd_events: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

        let _lid = vlc_player_vout_add_listener(
            &player,
            VlcPlayerVoutCbs {
                on_fullscreen_changed: Some({
                    let fs_events = Arc::clone(&fs_events);
                    Arc::new(move |v, enabled| {
                        if let Some(v) = v {
                            fs_events.lock().unwrap().push((v.id(), enabled));
                        }
                    })
                }),
                on_wallpaper_mode_changed: None,
            },
        );
        player.set_osd_callback(Some({
            let osd_events = Arc::clone(&osd_events);
            Arc::new(move |_v, var, _old, _new| {
                osd_events.lock().unwrap().push(var.to_string());
                Ok(())
            })
        }));

        vlc_player_vout_add_callbacks(&player, &vout);
        assert_eq!(vout.callback_count(VOUT_VAR_FULLSCREEN), 1);
        assert_eq!(vout.callback_count(VOUT_VAR_WALLPAPER), 1);
        for &var in &OSD_VARS {
            assert_eq!(vout.callback_count(var), 1);
        }

        // Setting the same value does not emit an event; changing it emits with Some(vout).
        vout.var_set_checked(VOUT_VAR_FULLSCREEN, VlcVarType::Bool, VlcValue::Bool(false))
            .unwrap();
        assert!(fs_events.lock().unwrap().is_empty());

        vout.var_set_checked(VOUT_VAR_FULLSCREEN, VlcVarType::Bool, VlcValue::Bool(true))
            .unwrap();
        assert_eq!(*fs_events.lock().unwrap(), vec![(vout.id(), true)]);

        vout.var_set_checked("zoom", VlcVarType::Float, VlcValue::Float(1.5))
            .unwrap();
        assert_eq!(*osd_events.lock().unwrap(), vec!["zoom".to_string()]);

        // Unexpected variable name triggers InvalidArg in vlc_player_vout_callback.
        let bad = vlc_player_vout_callback(
            &player,
            &vout,
            "unknown-var",
            &VlcValue::Bool(false),
            &VlcValue::Bool(true),
        );
        assert!(matches!(bad, Err(VlcError::InvalidArg(_))));

        vlc_player_vout_del_callbacks(&player, &vout);
        assert_eq!(vout.callback_count(VOUT_VAR_FULLSCREEN), 0);
        assert_eq!(vout.callback_count(VOUT_VAR_WALLPAPER), 0);
        for &var in &OSD_VARS {
            assert_eq!(vout.callback_count(var), 0);
        }
    }

    #[test]
    fn snapshot_skips_dummy_vout_and_triggers_active_vout() {
        let player = VlcPlayer::new();
        let dummy = player.resource().hold_dummy_vout();

        // With no active vout, snapshot must NOT trigger the dummy vout.
        vlc_player_vout_snapshot(&player);
        assert_eq!(dummy.trigger_count(VOUT_VAR_SNAPSHOT), 0);

        let active = Arc::new(VoutThread::new(false));
        player.resource().add_vout(Arc::clone(&active));

        vlc_player_vout_snapshot(&player);
        assert_eq!(dummy.trigger_count(VOUT_VAR_SNAPSHOT), 0);
        assert_eq!(active.trigger_count(VOUT_VAR_SNAPSHOT), 1);
    }
}
