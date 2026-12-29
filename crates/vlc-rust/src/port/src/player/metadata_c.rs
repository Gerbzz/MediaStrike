//! Pure-Rust port of `videolan/vlc` `src/player/metadata.c`.
//!
//! Upstream provenance:
//! - Source: `src/player/metadata.c` ("Player metadata listener implementation")
//! - Copyright © 2020 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1-or-later (`LGPL-2.1-or-later`)
//!   or GNU General Public License v2.0-or-later (`GPL-2.0-or-later`).
//!
//! Implements player metadata loudness listener registration, reference-counted
//! `ebur128` audio-meter plugin lifecycle management (including upgrade from
//! momentary-only mode `0` to full loudness mode `4` and ownership handoff on
//! listener removal), and thread-safe loudness event fan-out.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// `ebur128` audio-meter plugin mode for momentary loudness only (`VLC_PLAYER_METADATA_LOUDNESS_MOMENTARY`).
pub const EBUR128_MODE_MOMENTARY: u32 = 0;

/// `ebur128` audio-meter plugin mode for full EBU R128 loudness metrics (`VLC_PLAYER_METADATA_LOUDNESS_FULL`).
pub const EBUR128_MODE_FULL: u32 = 4;

/// Audio loudness measurement (`struct vlc_audio_loudness` from `include/vlc_aout.h`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VlcAudioLoudness {
    /// Momentary loudness (last 400 ms), in LUFS.
    pub loudness_momentary: f64,
    /// Short-term loudness (last 3 seconds), in LUFS.
    pub loudness_shortterm: f64,
    /// Integrated loudness (global), in LUFS.
    pub loudness_integrated: f64,
    /// Loudness range, in LU.
    pub loudness_range: f64,
    /// True Peak, in dBTP.
    pub truepeak: f64,
}

/// Player metadata option (`enum vlc_player_metadata_option` from `include/vlc_player.h`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VlcPlayerMetadataOption {
    /// Ask for momentary loudness measurement (`VLC_PLAYER_METADATA_LOUDNESS_MOMENTARY`).
    LoudnessMomentary,
    /// Ask for all loudness measurements (`VLC_PLAYER_METADATA_LOUDNESS_FULL`).
    LoudnessFull,
}

impl VlcPlayerMetadataOption {
    /// Returns the `ebur128` filter mode corresponding to this option (`0` or `4`).
    pub const fn ebur128_mode(self) -> u32 {
        match self {
            Self::LoudnessMomentary => EBUR128_MODE_MOMENTARY,
            Self::LoudnessFull => EBUR128_MODE_FULL,
        }
    }

    /// Formats the VLC audio meter filter chain string (`"ebur128{mode=0}"` or `"ebur128{mode=4}"`).
    pub fn ebur128_chain(self) -> String {
        format!("ebur128{{mode={}}}", self.ebur128_mode())
    }
}

/// Callback signature invoked by an audio-meter plugin (`vlc_audio_meter_cbs.on_loudness`).
pub type OnLoudnessFn = Arc<dyn Fn(VlcTick, &VlcAudioLoudness) + Send + Sync>;

/// Player metadata callbacks (`union vlc_player_metadata_cbs` from `include/vlc_player.h`).
#[derive(Clone)]
pub enum VlcPlayerMetadataCbs {
    /// Called when the momentary loudness measurement has changed (`on_momentary_loudness_changed`).
    MomentaryLoudnessChanged(Arc<dyn Fn(VlcTick, f64) + Send + Sync>),
    /// Called when full loudness measurements have changed (`on_loudness_changed`).
    LoudnessChanged(Arc<dyn Fn(VlcTick, &VlcAudioLoudness) + Send + Sync>),
}

impl VlcPlayerMetadataCbs {
    /// Builds a momentary-loudness callback variant.
    pub fn momentary<F>(cb: F) -> Self
    where
        F: Fn(VlcTick, f64) + Send + Sync + 'static,
    {
        Self::MomentaryLoudnessChanged(Arc::new(cb))
    }

    /// Builds a full-loudness callback variant.
    pub fn full<F>(cb: F) -> Self
    where
        F: Fn(VlcTick, &VlcAudioLoudness) + Send + Sync + 'static,
    {
        Self::LoudnessChanged(Arc::new(cb))
    }

    /// Returns the matching [`VlcPlayerMetadataOption`] for this callback variant.
    pub const fn option(&self) -> VlcPlayerMetadataOption {
        match self {
            Self::MomentaryLoudnessChanged(_) => VlcPlayerMetadataOption::LoudnessMomentary,
            Self::LoudnessChanged(_) => VlcPlayerMetadataOption::LoudnessFull,
        }
    }
}

/// Opaque handle to a registered audio-meter plugin (`vlc_audio_meter_plugin *`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AudioMeterPluginHandle(pub u64);

/// Opaque player metadata listener handle (`vlc_player_metadata_listener_id *`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VlcPlayerMetadataListenerId(pub u64);

/// Trait abstracting `aout_AddMeterPlugin` / `aout_RemoveMeterPlugin` on `audio_output_t`.
pub trait AudioOutputMeterHost: Send {
    /// Attaches an audio-meter plugin chain (e.g. `"ebur128{mode=0}"`) and callback.
    fn add_meter_plugin(
        &mut self,
        chain: &str,
        on_loudness: OnLoudnessFn,
    ) -> VlcResult<AudioMeterPluginHandle>;

    /// Detaches and destroys a previously added audio-meter plugin.
    fn remove_meter_plugin(&mut self, plugin: AudioMeterPluginHandle);
}

#[derive(Clone)]
struct RegisteredMeterPlugin {
    handle: AudioMeterPluginHandle,
    chain: String,
    on_loudness: OnLoudnessFn,
}

/// Default in-memory [`AudioOutputMeterHost`] tracking active meter plugins and emitting loudness events.
#[derive(Default)]
pub struct AudioOutputMeterRegistry {
    next_handle: u64,
    plugins: Vec<RegisteredMeterPlugin>,
    fail_next_add: bool,
}

impl AudioOutputMeterRegistry {
    /// Creates an empty audio-output meter registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Configures whether subsequent `add_meter_plugin` calls should fail with `VlcError::Generic`.
    pub fn set_fail_next_add(&mut self, fail: bool) {
        self.fail_next_add = fail;
    }

    /// Returns all currently active `(handle, chain)` pairs in registration order.
    pub fn active_plugins(&self) -> Vec<(AudioMeterPluginHandle, String)> {
        self.plugins
            .iter()
            .map(|p| (p.handle, p.chain.clone()))
            .collect()
    }

    /// Returns the number of active meter plugins.
    pub fn plugin_count(&self) -> usize {
        self.plugins.len()
    }

    /// Dispatches a loudness measurement to all registered meter plugin callbacks.
    pub fn emit_loudness(&self, date: VlcTick, loudness: &VlcAudioLoudness) {
        let callbacks: Vec<OnLoudnessFn> =
            self.plugins.iter().map(|p| Arc::clone(&p.on_loudness)).collect();
        for cb in callbacks {
            cb(date, loudness);
        }
    }
}

impl AudioOutputMeterHost for AudioOutputMeterRegistry {
    fn add_meter_plugin(
        &mut self,
        chain: &str,
        on_loudness: OnLoudnessFn,
    ) -> VlcResult<AudioMeterPluginHandle> {
        if self.fail_next_add {
            self.fail_next_add = false;
            return Err(VlcError::Generic(format!(
                "failed to add audio meter plugin '{chain}'"
            )));
        }
        self.next_handle = self.next_handle.saturating_add(1);
        let handle = AudioMeterPluginHandle(self.next_handle);
        self.plugins.push(RegisteredMeterPlugin {
            handle,
            chain: chain.to_owned(),
            on_loudness,
        });
        Ok(handle)
    }

    fn remove_meter_plugin(&mut self, plugin: AudioMeterPluginHandle) {
        self.plugins.retain(|p| p.handle != plugin);
    }
}

struct MetadataListenerEntry {
    id: VlcPlayerMetadataListenerId,
    option: VlcPlayerMetadataOption,
    cbs: VlcPlayerMetadataCbs,
    audio_meter: Option<AudioMeterPluginHandle>,
}

/// Player metadata listener coordinator mirroring the metadata subsystem of `vlc_player_t`.
pub struct VlcPlayerMetadata {
    metadata_listeners: Mutex<Vec<MetadataListenerEntry>>,
    aout: Mutex<Option<Arc<Mutex<dyn AudioOutputMeterHost>>>>,
    player_locked: AtomicBool,
    next_listener_id: AtomicU64,
}

impl VlcPlayerMetadata {
    /// Creates a new player metadata coordinator with an optional audio output host.
    pub fn new(aout: Option<Arc<Mutex<dyn AudioOutputMeterHost>>>) -> Arc<Self> {
        Arc::new(Self {
            metadata_listeners: Mutex::new(Vec::new()),
            aout: Mutex::new(aout),
            player_locked: AtomicBool::new(false),
            next_listener_id: AtomicU64::new(1),
        })
    }

    /// Updates the attached audio output host (mirroring changes returned by `vlc_player_aout_Hold`).
    pub fn set_aout(&self, aout: Option<Arc<Mutex<dyn AudioOutputMeterHost>>>) -> VlcResult<()> {
        let mut guard = self
            .aout
            .lock()
            .map_err(|_| VlcError::Generic("aout mutex poisoned".to_owned()))?;
        *guard = aout;
        Ok(())
    }

    /// Holds a reference to the current audio output host (`vlc_player_aout_Hold`).
    pub fn aout_hold(&self) -> Option<Arc<Mutex<dyn AudioOutputMeterHost>>> {
        self.aout.lock().ok().and_then(|guard| guard.clone())
    }

    /// Marks the player lock state (`vlc_player_assert_locked` helper for explicit lock tracking).
    pub fn set_locked(&self, locked: bool) {
        self.player_locked.store(locked, Ordering::SeqCst);
    }

    /// Returns whether the caller has marked the player lock as held.
    pub fn is_locked(&self) -> bool {
        self.player_locked.load(Ordering::SeqCst)
    }

    /// Returns the number of currently registered metadata listeners.
    pub fn listener_count(&self) -> usize {
        self.metadata_listeners
            .lock()
            .map(|g| g.len())
            .unwrap_or(0)
    }

    /// Handles a loudness event from the audio meter (`vlc_player_OnLoudnessEvent`).
    pub fn on_loudness_event(&self, date: VlcTick, loudness: &VlcAudioLoudness) {
        let snapshot: Vec<(VlcPlayerMetadataOption, VlcPlayerMetadataCbs)> = {
            let Ok(guard) = self.metadata_listeners.lock() else {
                return;
            };
            guard
                .iter()
                .map(|entry| (entry.option, entry.cbs.clone()))
                .collect()
        };

        for (option, cbs) in snapshot {
            match (option, &cbs) {
                (
                    VlcPlayerMetadataOption::LoudnessMomentary,
                    VlcPlayerMetadataCbs::MomentaryLoudnessChanged(cb),
                ) => {
                    cb(date, loudness.loudness_momentary);
                }
                (
                    VlcPlayerMetadataOption::LoudnessFull,
                    VlcPlayerMetadataCbs::LoudnessChanged(cb),
                ) => {
                    cb(date, loudness);
                }
                _ => {}
            }
        }
    }

    fn add_metadata_loudness_listener(
        self: &Arc<Self>,
        listeners: &mut [MetadataListenerEntry],
        option: VlcPlayerMetadataOption,
    ) -> VlcResult<Option<AudioMeterPluginHandle>> {
        let mut has_same_meter_module = false;
        let mut audio_meter_listener_idx: Option<usize> = None;

        for (idx, other) in listeners.iter().enumerate() {
            if other.option == option {
                has_same_meter_module = true;
            }
            if other.audio_meter.is_some() {
                debug_assert!(audio_meter_listener_idx.is_none());
                audio_meter_listener_idx = Some(idx);
            }
        }

        if audio_meter_listener_idx.is_none()
            || (!has_same_meter_module && option == VlcPlayerMetadataOption::LoudnessFull)
        {
            // There are no audio meter plugins, or the audio meter plugin mode needs to be increased.
            let aout_arc = self
                .aout_hold()
                .ok_or_else(|| VlcError::Generic("no audio output available".to_owned()))?;

            let chain = option.ebur128_chain();
            let weak_player = Arc::downgrade(self);
            let on_loudness: OnLoudnessFn = Arc::new(move |date, loudness| {
                if let Some(player) = weak_player.upgrade() {
                    player.on_loudness_event(date, loudness);
                }
            });

            let mut aout = aout_arc
                .lock()
                .map_err(|_| VlcError::Generic("audio output mutex poisoned".to_owned()))?;
            let plugin = aout.add_meter_plugin(&chain, on_loudness)?;

            if let Some(prev_idx) = audio_meter_listener_idx
                && let Some(prev_plugin) = listeners[prev_idx].audio_meter.take()
            {
                aout.remove_meter_plugin(prev_plugin);
            }

            return Ok(Some(plugin));
        }

        Ok(None)
    }

    fn remove_metadata_loudness_listener(
        &self,
        listeners: &mut Vec<MetadataListenerEntry>,
        pos: usize,
    ) {
        let removed = listeners.remove(pos);
        let Some(plugin) = removed.audio_meter else {
            // This listener is not the owner of the audio meter plugin.
            return;
        };

        // Attach the audio meter plugin to another loudness listener.
        for other in listeners.iter_mut() {
            if matches!(
                other.option,
                VlcPlayerMetadataOption::LoudnessMomentary
                    | VlcPlayerMetadataOption::LoudnessFull
            ) {
                other.audio_meter = Some(plugin);
                return;
            }
        }

        // There are no other listeners; remove the audio meter from aout.
        if let Some(aout_arc) = self.aout_hold()
            && let Ok(mut aout) = aout_arc.lock()
        {
            aout.remove_meter_plugin(plugin);
        }
    }

    /// Registers a metadata listener (`vlc_player_AddMetadataListener`).
    pub fn add_metadata_listener(
        self: &Arc<Self>,
        option: VlcPlayerMetadataOption,
        cbs: VlcPlayerMetadataCbs,
    ) -> VlcResult<VlcPlayerMetadataListenerId> {
        if cbs.option() != option {
            return Err(VlcError::InvalidArg(
                "metadata callback variant does not match metadata option".to_owned(),
            ));
        }

        let mut listeners = self
            .metadata_listeners
            .lock()
            .map_err(|_| VlcError::Generic("metadata listeners mutex poisoned".to_owned()))?;

        let audio_meter = match option {
            VlcPlayerMetadataOption::LoudnessMomentary
            | VlcPlayerMetadataOption::LoudnessFull => {
                self.add_metadata_loudness_listener(&mut listeners, option)?
            }
        };

        let id = VlcPlayerMetadataListenerId(
            self.next_listener_id.fetch_add(1, Ordering::Relaxed),
        );
        listeners.push(MetadataListenerEntry {
            id,
            option,
            cbs,
            audio_meter,
        });

        Ok(id)
    }

    /// Unregisters a previously added metadata listener (`vlc_player_RemoveMetadataListener`).
    pub fn remove_metadata_listener(
        &self,
        listener_id: VlcPlayerMetadataListenerId,
    ) -> VlcResult<()> {
        let mut listeners = self
            .metadata_listeners
            .lock()
            .map_err(|_| VlcError::Generic("metadata listeners mutex poisoned".to_owned()))?;

        let pos = listeners
            .iter()
            .position(|entry| entry.id == listener_id)
            .ok_or_else(|| {
                VlcError::NotFound(format!("metadata listener id {} not found", listener_id.0))
            })?;

        match listeners[pos].option {
            VlcPlayerMetadataOption::LoudnessMomentary
            | VlcPlayerMetadataOption::LoudnessFull => {
                self.remove_metadata_loudness_listener(&mut listeners, pos);
            }
        }

        Ok(())
    }
}

/// C-API named wrapper for [`VlcPlayerMetadata::add_metadata_listener`].
pub fn vlc_player_AddMetadataListener(
    player: &Arc<VlcPlayerMetadata>,
    option: VlcPlayerMetadataOption,
    cbs: VlcPlayerMetadataCbs,
) -> VlcResult<VlcPlayerMetadataListenerId> {
    player.add_metadata_listener(option, cbs)
}

/// C-API named wrapper for [`VlcPlayerMetadata::remove_metadata_listener`].
pub fn vlc_player_RemoveMetadataListener(
    player: &VlcPlayerMetadata,
    listener_id: VlcPlayerMetadataListenerId,
) -> VlcResult<()> {
    player.remove_metadata_listener(listener_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ebur128_modes_and_chains() {
        assert_eq!(VlcPlayerMetadataOption::LoudnessMomentary.ebur128_mode(), 0);
        assert_eq!(
            VlcPlayerMetadataOption::LoudnessMomentary.ebur128_chain(),
            "ebur128{mode=0}"
        );
        assert_eq!(VlcPlayerMetadataOption::LoudnessFull.ebur128_mode(), 4);
        assert_eq!(
            VlcPlayerMetadataOption::LoudnessFull.ebur128_chain(),
            "ebur128{mode=4}"
        );
    }

    #[test]
    fn listener_upgrade_from_momentary_to_full_and_no_downgrade() {
        let aout = Arc::new(Mutex::new(AudioOutputMeterRegistry::new()));
        let player = VlcPlayerMetadata::new(Some(aout.clone()));

        let l1 = vlc_player_AddMetadataListener(
            &player,
            VlcPlayerMetadataOption::LoudnessMomentary,
            VlcPlayerMetadataCbs::momentary(|_, _| {}),
        )
        .expect("first momentary listener should succeed");
        assert_eq!(aout.lock().unwrap().active_plugins().len(), 1);
        assert_eq!(aout.lock().unwrap().active_plugins()[0].1, "ebur128{mode=0}");

        // Second momentary listener reuses the existing ebur128{mode=0} plugin.
        let l2 = vlc_player_AddMetadataListener(
            &player,
            VlcPlayerMetadataOption::LoudnessMomentary,
            VlcPlayerMetadataCbs::momentary(|_, _| {}),
        )
        .expect("second momentary listener should succeed");
        assert_eq!(aout.lock().unwrap().plugin_count(), 1);

        // Adding a full listener upgrades the meter plugin to mode=4 and removes mode=0.
        let l3 = vlc_player_AddMetadataListener(
            &player,
            VlcPlayerMetadataOption::LoudnessFull,
            VlcPlayerMetadataCbs::full(|_, _| {}),
        )
        .expect("full listener upgrade should succeed");
        let plugins = aout.lock().unwrap().active_plugins();
        assert_eq!(plugins.len(), 1);
        assert_eq!(plugins[0].1, "ebur128{mode=4}");

        // Adding another momentary listener must not downgrade mode=4 back to mode=0.
        let l4 = vlc_player_AddMetadataListener(
            &player,
            VlcPlayerMetadataOption::LoudnessMomentary,
            VlcPlayerMetadataCbs::momentary(|_, _| {}),
        )
        .expect("momentary listener while full active should succeed");
        let plugins = aout.lock().unwrap().active_plugins();
        assert_eq!(plugins.len(), 1);
        assert_eq!(plugins[0].1, "ebur128{mode=4}");

        // Removing the full owner hands off the plugin until the very last listener is removed.
        vlc_player_RemoveMetadataListener(&player, l3).unwrap();
        assert_eq!(aout.lock().unwrap().plugin_count(), 1);
        vlc_player_RemoveMetadataListener(&player, l1).unwrap();
        assert_eq!(aout.lock().unwrap().plugin_count(), 1);
        vlc_player_RemoveMetadataListener(&player, l2).unwrap();
        assert_eq!(aout.lock().unwrap().plugin_count(), 1);
        vlc_player_RemoveMetadataListener(&player, l4).unwrap();
        assert_eq!(aout.lock().unwrap().plugin_count(), 0);
        assert_eq!(player.listener_count(), 0);
    }

    #[test]
    fn loudness_events_dispatch_to_all_matching_listeners() {
        let aout = Arc::new(Mutex::new(AudioOutputMeterRegistry::new()));
        let player = VlcPlayerMetadata::new(Some(aout.clone()));

        let momentary_events = Arc::new(Mutex::new(Vec::<(VlcTick, f64)>::new()));
        let full_events = Arc::new(Mutex::new(Vec::<(VlcTick, VlcAudioLoudness)>::new()));

        let m_sink = Arc::clone(&momentary_events);
        let l_m = vlc_player_AddMetadataListener(
            &player,
            VlcPlayerMetadataOption::LoudnessMomentary,
            VlcPlayerMetadataCbs::momentary(move |date, val| {
                m_sink.lock().unwrap().push((date, val));
            }),
        )
        .unwrap();

        let f_sink = Arc::clone(&full_events);
        let l_f = vlc_player_AddMetadataListener(
            &player,
            VlcPlayerMetadataOption::LoudnessFull,
            VlcPlayerMetadataCbs::full(move |date, val| {
                f_sink.lock().unwrap().push((date, *val));
            }),
        )
        .unwrap();

        let sample = VlcAudioLoudness {
            loudness_momentary: -14.2,
            loudness_shortterm: -15.0,
            loudness_integrated: -16.1,
            loudness_range: 4.5,
            truepeak: -1.1,
        };
        let ts = VLC_TICK_0 + vlc_tick_from_ms(400);
        aout.lock().unwrap().emit_loudness(ts, &sample);

        assert_eq!(*momentary_events.lock().unwrap(), vec![(ts, -14.2)]);
        assert_eq!(*full_events.lock().unwrap(), vec![(ts, sample)]);

        vlc_player_RemoveMetadataListener(&player, l_m).unwrap();
        vlc_player_RemoveMetadataListener(&player, l_f).unwrap();
    }

    #[test]
    fn error_handling_on_missing_aout_plugin_failure_and_mismatch() {
        let player_no_aout = VlcPlayerMetadata::new(None);
        let err = vlc_player_AddMetadataListener(
            &player_no_aout,
            VlcPlayerMetadataOption::LoudnessMomentary,
            VlcPlayerMetadataCbs::momentary(|_, _| {}),
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert_eq!(player_no_aout.listener_count(), 0);

        let aout = Arc::new(Mutex::new(AudioOutputMeterRegistry::new()));
        aout.lock().unwrap().set_fail_next_add(true);
        let player = VlcPlayerMetadata::new(Some(aout));

        let err = vlc_player_AddMetadataListener(
            &player,
            VlcPlayerMetadataOption::LoudnessFull,
            VlcPlayerMetadataCbs::full(|_, _| {}),
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert_eq!(player.listener_count(), 0);

        let mismatch = vlc_player_AddMetadataListener(
            &player,
            VlcPlayerMetadataOption::LoudnessFull,
            VlcPlayerMetadataCbs::momentary(|_, _| {}),
        )
        .unwrap_err();
        assert!(matches!(mismatch, VlcError::InvalidArg(_)));

        let missing = vlc_player_RemoveMetadataListener(&player, VlcPlayerMetadataListenerId(999))
            .unwrap_err();
        assert!(matches!(missing, VlcError::NotFound(_)));
    }
}
