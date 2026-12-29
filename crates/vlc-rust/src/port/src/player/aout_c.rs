//! Pure-Rust port of `videolan/vlc` `src/player/aout.c` (Player audio output control).
//!
//! Upstream provenance: `videolan/vlc` `src/player/aout.c` (originally `player_aout.c`),
//! Copyright © 2018-2019 VLC authors and VideoLAN.
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later.
//!
//! Manages the player's main [`AudioOutput`] handle via [`InputResource`], listener
//! registration/notification (`on_volume_changed`, `on_mute_changed`, `on_device_changed`),
//! variable callback wiring (`"volume"`, `"mute"`, `"device"`), OSD volume notifications,
//! and volume/mute/filter control operations.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};

use crate::prelude::*;

/// Nominal default integer scale (`AOUT_VOLUME_DEFAULT` in `vlc_aout.h`).
pub const AOUT_VOLUME_DEFAULT: f32 = 256.0;

/// Maximum integer scale (`AOUT_VOLUME_MAX` in `vlc_aout.h`, corresponding to 2.0x gain).
pub const AOUT_VOLUME_MAX: f32 = 512.0;

/// Default normalized step size matching VLC's `volume-step` (12.8 / 256.0 = 0.05).
pub const AOUT_VOLUME_DEFAULT_STEP: f32 = 0.05;

/// Variable name for audio output volume (`"volume"`).
pub const VLC_PLAYER_AOUT_VAR_VOLUME: &str = "volume";

/// Variable name for audio output mute state (`"mute"`).
pub const VLC_PLAYER_AOUT_VAR_MUTE: &str = "mute";

/// Variable name for audio output device identifier (`"device"`).
pub const VLC_PLAYER_AOUT_VAR_DEVICE: &str = "device";

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn next_unique_id() -> u64 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

fn lock_unpoisoned<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Opaque identifier returned by [`vlc_player_aout_add_listener`] and passed to
/// [`vlc_player_aout_remove_listener`].
///
/// Mirrors `vlc_player_aout_listener_id`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcPlayerAoutListenerId(pub u64);

/// Player audio output event callbacks (`struct vlc_player_aout_cbs`).
///
/// Implementors should avoid re-entering `AudioOutput` or `VlcPlayer` mutating operations
/// from within these callbacks.
pub trait VlcPlayerAoutCbs: Send + Sync {
    /// Called when the audio output volume changes (`new_volume` typically in `[0.0, 2.0]`).
    fn on_volume_changed(&self, _aout: &Arc<AudioOutput>, _new_volume: f32) {}

    /// Called when the audio output mute state changes.
    fn on_mute_changed(&self, _aout: &Arc<AudioOutput>, _new_muted: bool) {}

    /// Called when the audio output device changes (`None` represents NULL / default).
    fn on_device_changed(&self, _aout: &Arc<AudioOutput>, _device: Option<&str>) {}
}

type VolumeChangedFn = Box<dyn Fn(&Arc<AudioOutput>, f32) + Send + Sync>;
type MuteChangedFn = Box<dyn Fn(&Arc<AudioOutput>, bool) + Send + Sync>;
type DeviceChangedFn = Box<dyn Fn(&Arc<AudioOutput>, Option<&str>) + Send + Sync>;

/// Closure-based implementation of [`VlcPlayerAoutCbs`].
#[derive(Default)]
pub struct VlcPlayerAoutCallbacks {
    pub on_volume_changed: Option<VolumeChangedFn>,
    pub on_mute_changed: Option<MuteChangedFn>,
    pub on_device_changed: Option<DeviceChangedFn>,
}

impl VlcPlayerAoutCbs for VlcPlayerAoutCallbacks {
    fn on_volume_changed(&self, aout: &Arc<AudioOutput>, new_volume: f32) {
        if let Some(cb) = &self.on_volume_changed {
            cb(aout, new_volume);
        }
    }

    fn on_mute_changed(&self, aout: &Arc<AudioOutput>, new_muted: bool) {
        if let Some(cb) = &self.on_mute_changed {
            cb(aout, new_muted);
        }
    }

    fn on_device_changed(&self, aout: &Arc<AudioOutput>, device: Option<&str>) {
        if let Some(cb) = &self.on_device_changed {
            cb(aout, device);
        }
    }
}

/// Variable change callback signature matching `vlc_callback_t`.
pub type AoutVarCallback = Arc<
    dyn Fn(&Arc<AudioOutput>, &str, &VlcValue, &VlcValue) -> VlcResult<()> + Send + Sync,
>;

#[derive(Clone)]
struct VarCallbackEntry {
    owner_tag: u64,
    cb: AoutVarCallback,
}

struct AudioOutputState {
    volume: f32,
    volume_step: f32,
    muted: Option<bool>,
    device: Option<String>,
    filters: Vec<String>,
    callbacks: HashMap<String, Vec<VarCallbackEntry>>,
}

/// Audio output instance (`audio_output_t`) managed by [`InputResource`].
pub struct AudioOutput {
    id: u64,
    state: Mutex<AudioOutputState>,
}

impl AudioOutput {
    /// Creates a new `AudioOutput` with undefined initial volume (`-1.0`) and unmuted state,
    /// matching a newly created VLC audio output before stream playback starts.
    pub fn new() -> Self {
        Self {
            id: next_unique_id(),
            state: Mutex::new(AudioOutputState {
                volume: -1.0,
                volume_step: AOUT_VOLUME_DEFAULT_STEP,
                muted: Some(false),
                device: None,
                filters: Vec::new(),
                callbacks: HashMap::new(),
            }),
        }
    }

    /// Creates a new `AudioOutput` with explicit initial volume and mute state.
    pub fn with_initial_state(volume: f32, muted: Option<bool>) -> Self {
        Self {
            id: next_unique_id(),
            state: Mutex::new(AudioOutputState {
                volume,
                volume_step: AOUT_VOLUME_DEFAULT_STEP,
                muted,
                device: None,
                filters: Vec::new(),
                callbacks: HashMap::new(),
            }),
        }
    }

    /// Returns the unique identifier for this audio output instance.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Sets the step increment used by [`AudioOutput::volume_update`].
    pub fn set_volume_step(&self, step: f32) -> VlcResult<()> {
        if !step.is_finite() || step <= 0.0 {
            return Err(VlcError::InvalidArg("volume step must be positive and finite".into()));
        }
        lock_unpoisoned(&self.state).volume_step = step;
        Ok(())
    }

    /// Registers a variable callback (`var_AddCallback`).
    pub fn var_add_callback(&self, var: &str, owner_tag: u64, cb: AoutVarCallback) {
        let mut state = lock_unpoisoned(&self.state);
        state
            .callbacks
            .entry(var.to_owned())
            .or_default()
            .push(VarCallbackEntry { owner_tag, cb });
    }

    /// Removes variable callbacks belonging to `owner_tag` (`var_DelCallback`).
    pub fn var_del_callback(&self, var: &str, owner_tag: u64) {
        let mut state = lock_unpoisoned(&self.state);
        if let Some(entries) = state.callbacks.get_mut(var) {
            entries.retain(|entry| entry.owner_tag != owner_tag);
            if entries.is_empty() {
                state.callbacks.remove(var);
            }
        }
    }

    fn dispatch_var_callbacks(
        self: &Arc<Self>,
        var: &str,
        oldval: &VlcValue,
        newval: &VlcValue,
    ) -> VlcResult<()> {
        let cbs: Vec<AoutVarCallback> = {
            let state = lock_unpoisoned(&self.state);
            state
                .callbacks
                .get(var)
                .map(|entries| entries.iter().map(|e| Arc::clone(&e.cb)).collect())
                .unwrap_or_default()
        };
        for cb in cbs {
            cb(self, var, oldval, newval)?;
        }
        Ok(())
    }

    /// Mirrors `aout_VolumeGet`. Returns `-1.0` when undefined.
    pub fn volume_get(&self) -> f32 {
        lock_unpoisoned(&self.state).volume
    }

    /// Mirrors `aout_VolumeSet`. Updates volume and fires `"volume"` variable callbacks.
    pub fn volume_set(self: &Arc<Self>, volume: f32) -> VlcResult<()> {
        if volume.is_nan() || volume < 0.0 {
            return Err(VlcError::InvalidArg("volume must be non-negative".into()));
        }
        let old_vol = {
            let mut state = lock_unpoisoned(&self.state);
            let old = state.volume;
            state.volume = volume;
            old
        };
        self.dispatch_var_callbacks(
            VLC_PLAYER_AOUT_VAR_VOLUME,
            &VlcValue::Float(old_vol),
            &VlcValue::Float(volume),
        )
    }

    /// Mirrors `aout_VolumeUpdate`. Adjusts volume by `steps * step_size`, rounds to nearest
    /// step, clamps to `[0.0, AOUT_VOLUME_MAX / AOUT_VOLUME_DEFAULT]`, and returns the new volume.
    pub fn volume_update(self: &Arc<Self>, steps: i32) -> VlcResult<f32> {
        let (vol, step_size) = {
            let state = lock_unpoisoned(&self.state);
            (state.volume, state.volume_step)
        };
        if vol < 0.0 {
            return Err(VlcError::Generic("audio output volume is undefined".into()));
        }
        let max_vol = AOUT_VOLUME_MAX / AOUT_VOLUME_DEFAULT;
        let updated = (((vol + (steps as f32) * step_size) / step_size).round() * step_size)
            .clamp(0.0, max_vol);
        self.volume_set(updated)?;
        Ok(updated)
    }

    /// Mirrors `aout_MuteGet`: returns `0` (not muted), `1` (muted), or `-1` (undefined).
    pub fn mute_get(&self) -> i32 {
        match lock_unpoisoned(&self.state).muted {
            Some(false) => 0,
            Some(true) => 1,
            None => -1,
        }
    }

    /// Mirrors `aout_MuteSet`. Updates mute state and fires `"mute"` variable callbacks.
    pub fn mute_set(self: &Arc<Self>, mute: bool) -> VlcResult<()> {
        let old_mute = {
            let mut state = lock_unpoisoned(&self.state);
            let old = state.muted.unwrap_or(false);
            state.muted = Some(mute);
            old
        };
        self.dispatch_var_callbacks(
            VLC_PLAYER_AOUT_VAR_MUTE,
            &VlcValue::Bool(old_mute),
            &VlcValue::Bool(mute),
        )
    }

    /// Returns the currently selected device identifier, if any (`aout_DeviceGet`).
    pub fn device_get(&self) -> Option<String> {
        lock_unpoisoned(&self.state).device.clone()
    }

    /// Mirrors `aout_DeviceSet` + `aout_DeviceNotify`. Fires `"device"` variable callbacks.
    pub fn device_set(self: &Arc<Self>, device: Option<&str>) -> VlcResult<()> {
        let old_dev = {
            let mut state = lock_unpoisoned(&self.state);
            let old = state.device.clone();
            state.device = device.map(str::to_owned);
            old
        };
        let old_val = match old_dev {
            Some(s) => VlcValue::String(s),
            None => VlcValue::Void,
        };
        let new_val = match device {
            Some(s) => VlcValue::String(s.to_owned()),
            None => VlcValue::Void,
        };
        self.dispatch_var_callbacks(VLC_PLAYER_AOUT_VAR_DEVICE, &old_val, &new_val)
    }

    /// Mirrors `aout_EnableFilter`. Adds or removes an audio filter by name.
    pub fn enable_filter(&self, name: &str, add: bool) -> VlcResult<()> {
        if name.is_empty() {
            return Err(VlcError::InvalidArg("filter name cannot be empty".into()));
        }
        let mut state = lock_unpoisoned(&self.state);
        if add {
            if !state.filters.iter().any(|f| f == name) {
                state.filters.push(name.to_owned());
            }
        } else {
            state.filters.retain(|f| f != name);
        }
        Ok(())
    }

    /// Returns a snapshot of currently enabled audio filter names.
    pub fn enabled_filters(&self) -> Vec<String> {
        lock_unpoisoned(&self.state).filters.clone()
    }
}

impl Default for AudioOutput {
    fn default() -> Self {
        Self::new()
    }
}

struct InputResourceState {
    aout: Option<Arc<AudioOutput>>,
    aout_enabled: bool,
    aout_borrowed: bool,
}

/// Resource pool (`input_resource_t`) owning and caching the main [`AudioOutput`].
pub struct InputResource {
    state: Mutex<InputResourceState>,
}

impl InputResource {
    /// Creates an [`InputResource`] that lazily instantiates an [`AudioOutput`] on demand.
    pub fn new() -> Self {
        Self {
            state: Mutex::new(InputResourceState {
                aout: None,
                aout_enabled: true,
                aout_borrowed: false,
            }),
        }
    }

    /// Creates an [`InputResource`] pre-populated with a specific [`AudioOutput`].
    pub fn with_aout(aout: Arc<AudioOutput>) -> Self {
        Self {
            state: Mutex::new(InputResourceState {
                aout: Some(aout),
                aout_enabled: true,
                aout_borrowed: false,
            }),
        }
    }

    /// Creates an [`InputResource`] with no audio output available (e.g. `--no-audio`).
    pub fn without_aout() -> Self {
        Self {
            state: Mutex::new(InputResourceState {
                aout: None,
                aout_enabled: false,
                aout_borrowed: false,
            }),
        }
    }

    /// Mirrors `input_resource_HoldAout`.
    pub fn hold_aout(&self) -> Option<Arc<AudioOutput>> {
        lock_unpoisoned(&self.state).aout.clone()
    }

    /// Mirrors `input_resource_GetAout`.
    pub fn get_aout(&self) -> Option<Arc<AudioOutput>> {
        let mut state = lock_unpoisoned(&self.state);
        if !state.aout_enabled {
            return None;
        }
        if state.aout.is_none() {
            state.aout = Some(Arc::new(AudioOutput::new()));
        }
        state.aout_borrowed = true;
        state.aout.clone()
    }

    /// Mirrors `input_resource_PutAout`.
    pub fn put_aout(&self, aout: &Arc<AudioOutput>) {
        let mut state = lock_unpoisoned(&self.state);
        if state
            .aout
            .as_ref()
            .is_some_and(|current| Arc::ptr_eq(current, aout))
        {
            state.aout_borrowed = false;
        }
    }

    /// Mirrors `input_resource_ResetAout`.
    pub fn reset_aout(&self) {
        let mut state = lock_unpoisoned(&self.state);
        state.aout = None;
        state.aout_borrowed = false;
    }

    /// Returns whether the cached `AudioOutput` is currently checked out by `get_aout`.
    pub fn is_aout_borrowed(&self) -> bool {
        lock_unpoisoned(&self.state).aout_borrowed
    }
}

impl Default for InputResource {
    fn default() -> Self {
        Self::new()
    }
}

/// Callback type invoked when `vlc_player_osd_Volume(player, mute_action)` triggers.
pub type OsdVolumeHandler = Arc<dyn Fn(bool) + Send + Sync>;

struct ListenerEntry {
    id: VlcPlayerAoutListenerId,
    cbs: Arc<dyn VlcPlayerAoutCbs>,
}

struct PlayerAoutInner {
    callback_tag: u64,
    resource: Arc<InputResource>,
    aout_listeners: Mutex<Vec<ListenerEntry>>,
    osd_handler: Mutex<Option<OsdVolumeHandler>>,
}

impl PlayerAoutInner {
    fn send_volume_changed(&self, aout: &Arc<AudioOutput>, new_volume: f32) {
        let listeners = self.snapshot_listeners();
        for cbs in listeners {
            cbs.on_volume_changed(aout, new_volume);
        }
    }

    fn send_mute_changed(&self, aout: &Arc<AudioOutput>, new_muted: bool) {
        let listeners = self.snapshot_listeners();
        for cbs in listeners {
            cbs.on_mute_changed(aout, new_muted);
        }
    }

    fn send_device_changed(&self, aout: &Arc<AudioOutput>, device: Option<&str>) {
        let listeners = self.snapshot_listeners();
        for cbs in listeners {
            cbs.on_device_changed(aout, device);
        }
    }

    fn snapshot_listeners(&self) -> Vec<Arc<dyn VlcPlayerAoutCbs>> {
        let guard = lock_unpoisoned(&self.aout_listeners);
        guard.iter().map(|entry| Arc::clone(&entry.cbs)).collect()
    }

    fn notify_osd_volume(&self, mute_action: bool) {
        let handler = lock_unpoisoned(&self.osd_handler).clone();
        if let Some(cb) = handler {
            cb(mute_action);
        }
    }

    fn handle_aout_callback(
        &self,
        aout: &Arc<AudioOutput>,
        var: &str,
        oldval: &VlcValue,
        newval: &VlcValue,
    ) -> VlcResult<()> {
        match var {
            VLC_PLAYER_AOUT_VAR_VOLUME => {
                let (VlcValue::Float(old_vol), VlcValue::Float(new_vol)) = (oldval, newval) else {
                    return Err(VlcError::BadVar);
                };
                if *old_vol != *new_vol {
                    self.send_volume_changed(aout, *new_vol);
                    // Do not show the OSD when the volume becomes known, e.g. when
                    // an audio track starts.
                    if *old_vol >= 0.0 {
                        self.notify_osd_volume(false);
                    }
                }
                Ok(())
            }
            VLC_PLAYER_AOUT_VAR_MUTE => {
                let (VlcValue::Bool(old_mute), VlcValue::Bool(new_mute)) = (oldval, newval) else {
                    return Err(VlcError::BadVar);
                };
                if *old_mute != *new_mute {
                    self.send_mute_changed(aout, *new_mute);
                    self.notify_osd_volume(true);
                }
                Ok(())
            }
            VLC_PLAYER_AOUT_VAR_DEVICE => {
                let old_dev = value_as_optional_str(oldval)?;
                let new_dev = value_as_optional_str(newval)?;
                if old_dev != new_dev {
                    self.send_device_changed(aout, new_dev);
                }
                Ok(())
            }
            _ => Err(VlcError::NoVar),
        }
    }
}

fn value_as_optional_str(val: &VlcValue) -> VlcResult<Option<&str>> {
    match val {
        VlcValue::String(s) => Ok(Some(s.as_str())),
        VlcValue::Void => Ok(None),
        _ => Err(VlcError::BadVar),
    }
}

/// Player handle (`vlc_player_t`) focused on the audio output subsystem.
pub struct VlcPlayer {
    inner: Arc<PlayerAoutInner>,
}

impl VlcPlayer {
    /// Creates a new player backed by the given [`InputResource`].
    pub fn new(resource: Arc<InputResource>) -> Self {
        Self {
            inner: Arc::new(PlayerAoutInner {
                callback_tag: next_unique_id(),
                resource,
                aout_listeners: Mutex::new(Vec::new()),
                osd_handler: Mutex::new(None),
            }),
        }
    }

    /// Creates a new player with a default [`InputResource`].
    pub fn with_default_resource() -> Self {
        Self::new(Arc::new(InputResource::new()))
    }

    /// Installs or clears the handler invoked for `vlc_player_osd_Volume(player, mute_action)`.
    pub fn set_osd_volume_handler(&self, handler: Option<OsdVolumeHandler>) {
        *lock_unpoisoned(&self.inner.osd_handler) = handler;
    }

    /// Returns a reference to the underlying [`InputResource`].
    pub fn resource(&self) -> &Arc<InputResource> {
        &self.inner.resource
    }

    /// Directly invokes `vlc_player_AoutCallback` logic for a variable transition.
    pub fn dispatch_aout_var_callback(
        &self,
        aout: &Arc<AudioOutput>,
        var: &str,
        oldval: &VlcValue,
        newval: &VlcValue,
    ) -> VlcResult<()> {
        self.inner.handle_aout_callback(aout, var, oldval, newval)
    }

    fn make_aout_callback(&self) -> AoutVarCallback {
        let weak: Weak<PlayerAoutInner> = Arc::downgrade(&self.inner);
        Arc::new(move |aout, var, oldval, newval| {
            if let Some(inner) = weak.upgrade() {
                inner.handle_aout_callback(aout, var, oldval, newval)
            } else {
                Ok(())
            }
        })
    }

    fn add_callbacks(&self) {
        let Some(aout) = vlc_player_aout_hold(self) else {
            return;
        };
        let tag = self.inner.callback_tag;
        let cb = self.make_aout_callback();
        aout.var_add_callback(VLC_PLAYER_AOUT_VAR_VOLUME, tag, Arc::clone(&cb));
        aout.var_add_callback(VLC_PLAYER_AOUT_VAR_MUTE, tag, Arc::clone(&cb));
        aout.var_add_callback(VLC_PLAYER_AOUT_VAR_DEVICE, tag, cb);
    }

    fn del_callbacks(&self) {
        let Some(aout) = vlc_player_aout_hold(self) else {
            return;
        };
        let tag = self.inner.callback_tag;
        aout.var_del_callback(VLC_PLAYER_AOUT_VAR_VOLUME, tag);
        aout.var_del_callback(VLC_PLAYER_AOUT_VAR_MUTE, tag);
        aout.var_del_callback(VLC_PLAYER_AOUT_VAR_DEVICE, tag);
    }
}

/// Holds and returns the player's main audio output (`vlc_player_aout_Hold`).
pub fn vlc_player_aout_hold(player: &VlcPlayer) -> Option<Arc<AudioOutput>> {
    player.inner.resource.hold_aout()
}

/// Registers an audio output event listener (`vlc_player_aout_AddListener`).
pub fn vlc_player_aout_add_listener(
    player: &VlcPlayer,
    cbs: Arc<dyn VlcPlayerAoutCbs>,
) -> VlcPlayerAoutListenerId {
    let id = VlcPlayerAoutListenerId(next_unique_id());
    let mut listeners = lock_unpoisoned(&player.inner.aout_listeners);
    listeners.push(ListenerEntry { id, cbs });
    id
}

/// Removes a previously registered audio output listener (`vlc_player_aout_RemoveListener`).
///
/// Returns `true` if a listener with `id` was found and removed.
pub fn vlc_player_aout_remove_listener(
    player: &VlcPlayer,
    id: VlcPlayerAoutListenerId,
) -> bool {
    let mut listeners = lock_unpoisoned(&player.inner.aout_listeners);
    let before = listeners.len();
    listeners.retain(|entry| entry.id != id);
    listeners.len() != before
}

/// Gets the audio volume (`vlc_player_aout_GetVolume`).
///
/// Returns a value in `[0.0, 2.0]`, or `-1.0` if there is no audio output (or volume is undefined).
pub fn vlc_player_aout_get_volume(player: &VlcPlayer) -> f32 {
    let Some(aout) = vlc_player_aout_hold(player) else {
        return -1.0;
    };
    aout.volume_get()
}

/// Sets the audio volume (`vlc_player_aout_SetVolume`).
///
/// Returns `Err(VlcError::NoObj)` if there is no audio output.
pub fn vlc_player_aout_set_volume(player: &VlcPlayer, volume: f32) -> VlcResult<()> {
    let Some(aout) = vlc_player_aout_hold(player) else {
        return Err(VlcError::NoObj);
    };
    aout.volume_set(volume)
}

/// Increments the audio volume by `steps` (`vlc_player_aout_IncrementVolume`).
///
/// Returns the resulting volume on success, or `Err(VlcError::NoObj)` if there is no audio output.
pub fn vlc_player_aout_increment_volume(player: &VlcPlayer, steps: i32) -> VlcResult<f32> {
    let Some(aout) = vlc_player_aout_hold(player) else {
        return Err(VlcError::NoObj);
    };
    aout.volume_update(steps)
}

/// Decrements the audio volume by `steps` (`vlc_player_aout_DecrementVolume`).
pub fn vlc_player_aout_decrement_volume(player: &VlcPlayer, steps: i32) -> VlcResult<f32> {
    vlc_player_aout_increment_volume(player, steps.saturating_neg())
}

/// Checks if the audio output is muted (`vlc_player_aout_IsMuted`).
///
/// Returns `0` if not muted, `1` if muted, or `-1` if there is no audio output (or undefined).
pub fn vlc_player_aout_is_muted(player: &VlcPlayer) -> i32 {
    let Some(aout) = vlc_player_aout_hold(player) else {
        return -1;
    };
    aout.mute_get()
}

/// Mutes or unmutes the audio output (`vlc_player_aout_Mute`).
///
/// Returns `Err(VlcError::NoObj)` if there is no audio output.
pub fn vlc_player_aout_mute(player: &VlcPlayer, mute: bool) -> VlcResult<()> {
    let Some(aout) = vlc_player_aout_hold(player) else {
        return Err(VlcError::NoObj);
    };
    aout.mute_set(mute)
}

/// Toggles the mute state (`vlc_player_aout_ToggleMute`).
pub fn vlc_player_aout_toggle_mute(player: &VlcPlayer) -> VlcResult<()> {
    let currently_muted = vlc_player_aout_is_muted(player);
    // Matches C `vlc_player_aout_Mute(player, !vlc_player_aout_IsMuted(player))`:
    // 0 -> true, 1 -> false, -1 -> false (which returns NoObj when no aout exists).
    vlc_player_aout_mute(player, currently_muted == 0)
}

/// Enables or disables an audio filter (`vlc_player_aout_EnableFilter`).
///
/// Returns `Err(VlcError::NoObj)` if there is no audio output.
pub fn vlc_player_aout_enable_filter(
    player: &VlcPlayer,
    name: &str,
    add: bool,
) -> VlcResult<()> {
    let Some(aout) = vlc_player_aout_hold(player) else {
        return Err(VlcError::NoObj);
    };
    aout.enable_filter(name, add)
}

/// Initializes the player's audio output callbacks (`vlc_player_aout_Init`).
pub fn vlc_player_aout_init(player: &VlcPlayer) -> Option<Arc<AudioOutput>> {
    let aout = player.inner.resource.get_aout();
    if let Some(ref aout_ref) = aout {
        player.add_callbacks();
        player.inner.resource.put_aout(aout_ref);
    }
    aout
}

/// Deinitializes the player's audio output callbacks (`vlc_player_aout_Deinit`).
pub fn vlc_player_aout_deinit(player: &VlcPlayer) {
    player.del_callbacks();
}

/// Resets the player's main audio output and re-initializes callbacks (`vlc_player_aout_Reset`).
pub fn vlc_player_aout_reset(player: &VlcPlayer) {
    vlc_player_aout_deinit(player);
    player.inner.resource.reset_aout();
    let _ = vlc_player_aout_init(player);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct RecordedEvents {
        volumes: Vec<f32>,
        mutes: Vec<bool>,
        devices: Vec<Option<String>>,
        osd_mute_actions: Vec<bool>,
    }

    fn attach_recorder(player: &VlcPlayer) -> (VlcPlayerAoutListenerId, Arc<Mutex<RecordedEvents>>) {
        let recorded = Arc::new(Mutex::new(RecordedEvents::default()));

        let r_vol = Arc::clone(&recorded);
        let r_mute = Arc::clone(&recorded);
        let r_dev = Arc::clone(&recorded);
        let cbs = Arc::new(VlcPlayerAoutCallbacks {
            on_volume_changed: Some(Box::new(move |_, v| {
                lock_unpoisoned(&r_vol).volumes.push(v);
            })),
            on_mute_changed: Some(Box::new(move |_, m| {
                lock_unpoisoned(&r_mute).mutes.push(m);
            })),
            on_device_changed: Some(Box::new(move |_, d| {
                lock_unpoisoned(&r_dev).devices.push(d.map(str::to_owned));
            })),
        });
        let id = vlc_player_aout_add_listener(player, cbs);

        let r_osd = Arc::clone(&recorded);
        player.set_osd_volume_handler(Some(Arc::new(move |mute_action| {
            lock_unpoisoned(&r_osd).osd_mute_actions.push(mute_action);
        })));

        (id, recorded)
    }

    #[test]
    fn no_aout_returns_sentinel_and_errors() {
        let player = VlcPlayer::new(Arc::new(InputResource::without_aout()));
        assert!(vlc_player_aout_init(&player).is_none());
        assert!(vlc_player_aout_hold(&player).is_none());
        assert_eq!(vlc_player_aout_get_volume(&player), -1.0);
        assert_eq!(vlc_player_aout_is_muted(&player), -1);
        assert_eq!(vlc_player_aout_set_volume(&player, 1.0), Err(VlcError::NoObj));
        assert_eq!(
            vlc_player_aout_increment_volume(&player, 1),
            Err(VlcError::NoObj)
        );
        assert_eq!(
            vlc_player_aout_decrement_volume(&player, 1),
            Err(VlcError::NoObj)
        );
        assert_eq!(vlc_player_aout_mute(&player, true), Err(VlcError::NoObj));
        assert_eq!(vlc_player_aout_toggle_mute(&player), Err(VlcError::NoObj));
        assert_eq!(
            vlc_player_aout_enable_filter(&player, "equalizer", true),
            Err(VlcError::NoObj)
        );
    }

    #[test]
    fn volume_mute_device_callbacks_and_osd_suppression() {
        let player = VlcPlayer::with_default_resource();
        let aout = vlc_player_aout_init(&player).expect("aout should initialize");
        assert!(!player.resource().is_aout_borrowed());
        let (listener_id, recorded) = attach_recorder(&player);

        // First volume transition from -1.0 -> 0.8: emits event, suppresses OSD.
        vlc_player_aout_set_volume(&player, 0.8).unwrap();
        assert_eq!(vlc_player_aout_get_volume(&player), 0.8);

        // Second volume transition from 0.8 -> 1.25: emits event AND OSD (false).
        vlc_player_aout_set_volume(&player, 1.25).unwrap();
        // Setting identical value does not re-emit event or OSD.
        vlc_player_aout_set_volume(&player, 1.25).unwrap();

        // Mute toggle: false -> true -> false.
        assert_eq!(vlc_player_aout_is_muted(&player), 0);
        vlc_player_aout_toggle_mute(&player).unwrap();
        assert_eq!(vlc_player_aout_is_muted(&player), 1);
        vlc_player_aout_toggle_mute(&player).unwrap();
        assert_eq!(vlc_player_aout_is_muted(&player), 0);

        // Device changes, including None/Some transitions and duplicate suppression.
        aout.device_set(Some("hw:0,0")).unwrap();
        aout.device_set(Some("hw:0,0")).unwrap();
        aout.device_set(None).unwrap();
        aout.device_set(None).unwrap();

        {
            let guard = lock_unpoisoned(&recorded);
            assert_eq!(guard.volumes, vec![0.8, 1.25]);
            assert_eq!(guard.mutes, vec![true, false]);
            assert_eq!(
                guard.devices,
                vec![Some("hw:0,0".to_string()), None]
            );
            assert_eq!(guard.osd_mute_actions, vec![false, true, true]);
        }

        // Removing listener stops further notifications.
        assert!(vlc_player_aout_remove_listener(&player, listener_id));
        assert!(!vlc_player_aout_remove_listener(&player, listener_id));
        vlc_player_aout_set_volume(&player, 0.5).unwrap();
        assert_eq!(lock_unpoisoned(&recorded).volumes, vec![0.8, 1.25]);

        // Unknown variable name returns NoVar rather than panicking.
        let err = player.dispatch_aout_var_callback(
            &aout,
            "unknown-var",
            &VlcValue::Void,
            &VlcValue::Void,
        );
        assert_eq!(err, Err(VlcError::NoVar));
    }

    #[test]
    fn increment_and_decrement_volume_clamping() {
        let aout = Arc::new(AudioOutput::new());
        let player = VlcPlayer::new(Arc::new(InputResource::with_aout(aout)));
        vlc_player_aout_init(&player).unwrap();

        // Volume starts at -1.0 (undefined), so relative update fails.
        assert!(vlc_player_aout_increment_volume(&player, 1).is_err());

        vlc_player_aout_set_volume(&player, 1.9).unwrap();
        let v1 = vlc_player_aout_increment_volume(&player, 5).unwrap();
        assert!((v1 - 2.0).abs() < 1e-5);

        let v2 = vlc_player_aout_decrement_volume(&player, 50).unwrap();
        assert!((v2 - 0.0).abs() < 1e-5);

        let v3 = vlc_player_aout_increment_volume(&player, 3).unwrap();
        assert!((v3 - 0.15).abs() < 1e-5);
    }

    #[test]
    fn enable_filter_add_dedup_and_remove() {
        let player = VlcPlayer::with_default_resource();
        let aout = vlc_player_aout_init(&player).unwrap();

        vlc_player_aout_enable_filter(&player, "compressor", true).unwrap();
        vlc_player_aout_enable_filter(&player, "compressor", true).unwrap();
        vlc_player_aout_enable_filter(&player, "equalizer", true).unwrap();
        assert_eq!(aout.enabled_filters(), vec!["compressor", "equalizer"]);

        vlc_player_aout_enable_filter(&player, "compressor", false).unwrap();
        assert_eq!(aout.enabled_filters(), vec!["equalizer"]);
    }

    #[test]
    fn deinit_and_reset_rebinds_callbacks_preserving_listeners() {
        let player = VlcPlayer::with_default_resource();
        let old_aout = vlc_player_aout_init(&player).unwrap();
        let (_id, recorded) = attach_recorder(&player);

        vlc_player_aout_set_volume(&player, 1.0).unwrap();
        assert_eq!(lock_unpoisoned(&recorded).volumes, vec![1.0]);

        // Deinit detaches callbacks from old_aout.
        vlc_player_aout_deinit(&player);
        old_aout.volume_set(0.4).unwrap();
        assert_eq!(lock_unpoisoned(&recorded).volumes, vec![1.0]);

        // Reset creates a fresh aout and re-attaches callbacks while keeping listeners.
        vlc_player_aout_reset(&player);
        let new_aout = vlc_player_aout_hold(&player).expect("reset should initialize new aout");
        assert_ne!(old_aout.id(), new_aout.id());

        vlc_player_aout_set_volume(&player, 0.75).unwrap();
        assert_eq!(lock_unpoisoned(&recorded).volumes, vec![1.0, 0.75]);
    }
}
