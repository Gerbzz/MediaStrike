//! Pure-Rust port of `videolan/vlc` `lib/audio.c` (LibVLC audio control API).
//!
//! Upstream provenance: `videolan/vlc` `lib/audio.c`
//! Copyright (C) 2006 VLC authors and VideoLAN
//! Authors: Filippo Carone <filippo@carone.org>
//!          Jean-Paul Saman <jpsaman _at_ m2x _dot_ nl>
//!
//! Also incorporates the corresponding public types, constants, and equalizer
//! preset tables from `include/vlc/libvlc_media_player.h`, `include/vlc_aout.h`,
//! `lib/media_player_internal.h`, and `modules/audio_filter/equalizer_presets.h`.
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`) / `GPL-2.0-or-later` as distributed with VLC.

use crate::prelude::*;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

// ============================================================================
// Core Audio Channel / Mix-Mode Constants (from include/vlc_aout.h)
// ============================================================================

/// Values used for the `"stereo-mode"` / `"audio-channels"` object variable.
pub const AOUT_VAR_CHAN_UNSET: i32 = 0;
pub const AOUT_VAR_CHAN_STEREO: i32 = 1;
pub const AOUT_VAR_CHAN_RSTEREO: i32 = 2;
pub const AOUT_VAR_CHAN_LEFT: i32 = 3;
pub const AOUT_VAR_CHAN_RIGHT: i32 = 4;
pub const AOUT_VAR_CHAN_DOLBYS: i32 = 5;
pub const AOUT_VAR_CHAN_MONO: i32 = 7;

/// Values used for the `"mix-mode"` object variable.
pub const AOUT_MIX_MODE_UNSET: i32 = 0;
pub const AOUT_MIX_MODE_STEREO: i32 = 1;
pub const AOUT_MIX_MODE_BINAURAL: i32 = 2;
pub const AOUT_MIX_MODE_4_0: i32 = 3;
pub const AOUT_MIX_MODE_5_1: i32 = 4;
pub const AOUT_MIX_MODE_7_1: i32 = 5;

/// LibVLC time type in microseconds (`libvlc_time_t`).
pub type LibvlcTime = i64;

/// Convert a `VlcTick` to microseconds (`US_FROM_VLC_TICK`).
pub const fn us_from_vlc_tick(tick: VlcTick) -> LibvlcTime {
    if CLOCK_FREQ == 1_000_000 {
        tick
    } else {
        (tick.saturating_mul(1_000_000)) / CLOCK_FREQ
    }
}

/// Convert microseconds to a `VlcTick` (`VLC_TICK_FROM_US`).
pub const fn vlc_tick_from_us(us: LibvlcTime) -> VlcTick {
    if CLOCK_FREQ == 1_000_000 {
        us
    } else {
        (us.saturating_mul(CLOCK_FREQ)) / 1_000_000
    }
}

// ============================================================================
// LibVLC Audio Enums & Descriptors (from include/vlc/libvlc_media_player.h)
// ============================================================================

/// Audio stereo modes (`libvlc_audio_output_stereomode_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcAudioOutputStereomode {
    #[default]
    Unset = 0,
    Stereo = 1,
    RStereo = 2,
    Left = 3,
    Right = 4,
    Dolbys = 5,
    Mono = 7,
}

impl LibvlcAudioOutputStereomode {
    /// Converts a raw integer value to `LibvlcAudioOutputStereomode` if valid.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Unset),
            1 => Some(Self::Stereo),
            2 => Some(Self::RStereo),
            3 => Some(Self::Left),
            4 => Some(Self::Right),
            5 => Some(Self::Dolbys),
            7 => Some(Self::Mono),
            _ => None,
        }
    }
}

// Compile-time verification matching `static_assert` in `libvlc_audio_set_stereomode`.
const _: () = {
    assert!(LibvlcAudioOutputStereomode::Unset as i32 == AOUT_VAR_CHAN_UNSET);
    assert!(LibvlcAudioOutputStereomode::Stereo as i32 == AOUT_VAR_CHAN_STEREO);
    assert!(LibvlcAudioOutputStereomode::RStereo as i32 == AOUT_VAR_CHAN_RSTEREO);
    assert!(LibvlcAudioOutputStereomode::Left as i32 == AOUT_VAR_CHAN_LEFT);
    assert!(LibvlcAudioOutputStereomode::Right as i32 == AOUT_VAR_CHAN_RIGHT);
    assert!(LibvlcAudioOutputStereomode::Dolbys as i32 == AOUT_VAR_CHAN_DOLBYS);
    assert!(LibvlcAudioOutputStereomode::Mono as i32 == AOUT_VAR_CHAN_MONO);
};

/// Audio mix modes (`libvlc_audio_output_mixmode_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcAudioOutputMixmode {
    #[default]
    Unset = 0,
    Stereo = 1,
    Binaural = 2,
    Mode4_0 = 3,
    Mode5_1 = 4,
    Mode7_1 = 5,
}

impl LibvlcAudioOutputMixmode {
    /// Converts a raw integer value to `LibvlcAudioOutputMixmode` if valid.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Unset),
            1 => Some(Self::Stereo),
            2 => Some(Self::Binaural),
            3 => Some(Self::Mode4_0),
            4 => Some(Self::Mode5_1),
            5 => Some(Self::Mode7_1),
            _ => None,
        }
    }
}

// Compile-time verification matching `static_assert` in `libvlc_audio_set_mixmode`.
const _: () = {
    assert!(LibvlcAudioOutputMixmode::Unset as i32 == AOUT_MIX_MODE_UNSET);
    assert!(LibvlcAudioOutputMixmode::Stereo as i32 == AOUT_MIX_MODE_STEREO);
    assert!(LibvlcAudioOutputMixmode::Binaural as i32 == AOUT_MIX_MODE_BINAURAL);
    assert!(LibvlcAudioOutputMixmode::Mode4_0 as i32 == AOUT_MIX_MODE_4_0);
    assert!(LibvlcAudioOutputMixmode::Mode5_1 as i32 == AOUT_MIX_MODE_5_1);
    assert!(LibvlcAudioOutputMixmode::Mode7_1 as i32 == AOUT_MIX_MODE_7_1);
};

/// Description for an audio output module (`libvlc_audio_output_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibvlcAudioOutput {
    pub psz_name: String,
    pub psz_description: String,
}

/// Description for an audio output device (`libvlc_audio_output_device_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibvlcAudioOutputDevice {
    pub psz_device: String,
    pub psz_description: String,
}

// ============================================================================
// Equalizer Constants & Presets (from modules/audio_filter/equalizer_presets.h)
// ============================================================================

/// Maximum number of frequency bands supported by the 10-band equalizer.
pub const EQZ_BANDS_MAX: usize = 10;

/// Number of built-in equalizer presets.
pub const NB_PRESETS: usize = 18;

/// VLC frequency table (10 bands, Hz).
pub const F_VLC_FREQUENCY_TABLE_10B: [f32; EQZ_BANDS_MAX] = [
    60.0, 170.0, 310.0, 600.0, 1000.0, 3000.0, 6000.0, 12000.0, 14000.0, 16000.0,
];

/// ISO frequency table (10 bands, Hz) used by LibVLC equalizer band queries.
pub const F_ISO_FREQUENCY_TABLE_10B: [f32; EQZ_BANDS_MAX] = [
    31.25, 62.5, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

/// Internal preset identifiers.
pub const PRESET_LIST: [&str; NB_PRESETS] = [
    "flat",
    "classical",
    "club",
    "dance",
    "fullbass",
    "fullbasstreble",
    "fulltreble",
    "headphones",
    "largehall",
    "live",
    "party",
    "pop",
    "reggae",
    "rock",
    "ska",
    "soft",
    "softrock",
    "techno",
];

/// Human-readable equalizer preset display names.
pub const PRESET_LIST_TEXT: [&str; NB_PRESETS] = [
    "Flat",
    "Classical",
    "Club",
    "Dance",
    "Full bass",
    "Full bass and treble",
    "Full treble",
    "Headphones",
    "Large Hall",
    "Live",
    "Party",
    "Pop",
    "Reggae",
    "Rock",
    "Ska",
    "Soft",
    "Soft rock",
    "Techno",
];

/// Equalizer preset entry (`eqz_preset_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct EqzPreset {
    pub psz_name: &'static str,
    pub i_band: i32,
    pub f_preamp: f32,
    pub f_amp: [f32; EQZ_BANDS_MAX],
}

/// Built-in 10-band equalizer presets (`eqz_preset_10b`).
pub const EQZ_PRESET_10B: [EqzPreset; NB_PRESETS] = [
    EqzPreset {
        psz_name: "flat",
        i_band: 10,
        f_preamp: 12.0,
        f_amp: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    },
    EqzPreset {
        psz_name: "classical",
        i_band: 10,
        f_preamp: 12.0,
        f_amp: [
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
            -7.2,
            -7.2,
            -7.2,
            -9.6,
        ],
    },
    EqzPreset {
        psz_name: "club",
        i_band: 10,
        f_preamp: 6.0,
        f_amp: [
            -1.11022e-15,
            -1.11022e-15,
            8.0,
            5.6,
            5.6,
            5.6,
            3.2,
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
        ],
    },
    EqzPreset {
        psz_name: "dance",
        i_band: 10,
        f_preamp: 5.0,
        f_amp: [
            9.6,
            7.2,
            2.4,
            -1.11022e-15,
            -1.11022e-15,
            -5.6,
            -7.2,
            -7.2,
            -1.11022e-15,
            -1.11022e-15,
        ],
    },
    EqzPreset {
        psz_name: "fullbass",
        i_band: 10,
        f_preamp: 5.0,
        f_amp: [-8.0, 9.6, 9.6, 5.6, 1.6, -4.0, -8.0, -10.4, -11.2, -11.2],
    },
    EqzPreset {
        psz_name: "fullbasstreble",
        i_band: 10,
        f_preamp: 4.0,
        f_amp: [
            7.2,
            5.6,
            -1.11022e-15,
            -7.2,
            -4.8,
            1.6,
            8.0,
            11.2,
            12.0,
            12.0,
        ],
    },
    EqzPreset {
        psz_name: "fulltreble",
        i_band: 10,
        f_preamp: 3.0,
        f_amp: [-9.6, -9.6, -9.6, -4.0, 2.4, 11.2, 16.0, 16.0, 16.0, 16.8],
    },
    EqzPreset {
        psz_name: "headphones",
        i_band: 10,
        f_preamp: 4.0,
        f_amp: [4.8, 11.2, 5.6, -3.2, -2.4, 1.6, 4.8, 9.6, 12.8, 14.4],
    },
    EqzPreset {
        psz_name: "largehall",
        i_band: 10,
        f_preamp: 5.0,
        f_amp: [
            10.4,
            10.4,
            5.6,
            5.6,
            -1.11022e-15,
            -4.8,
            -4.8,
            -4.8,
            -1.11022e-15,
            -1.11022e-15,
        ],
    },
    EqzPreset {
        psz_name: "live",
        i_band: 10,
        f_preamp: 7.0,
        f_amp: [-4.8, -1.11022e-15, 4.0, 5.6, 5.6, 5.6, 4.0, 2.4, 2.4, 2.4],
    },
    EqzPreset {
        psz_name: "party",
        i_band: 10,
        f_preamp: 6.0,
        f_amp: [
            7.2,
            7.2,
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
            7.2,
            7.2,
        ],
    },
    EqzPreset {
        psz_name: "pop",
        i_band: 10,
        f_preamp: 6.0,
        f_amp: [
            -1.6,
            4.8,
            7.2,
            8.0,
            5.6,
            -1.11022e-15,
            -2.4,
            -2.4,
            -1.6,
            -1.6,
        ],
    },
    EqzPreset {
        psz_name: "reggae",
        i_band: 10,
        f_preamp: 8.0,
        f_amp: [
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
            -5.6,
            -1.11022e-15,
            6.4,
            6.4,
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
        ],
    },
    EqzPreset {
        psz_name: "rock",
        i_band: 10,
        f_preamp: 5.0,
        f_amp: [8.0, 4.8, -5.6, -8.0, -3.2, 4.0, 8.8, 11.2, 11.2, 11.2],
    },
    EqzPreset {
        psz_name: "ska",
        i_band: 10,
        f_preamp: 6.0,
        f_amp: [
            -2.4,
            -4.8,
            -4.0,
            -1.11022e-15,
            4.0,
            5.6,
            8.8,
            9.6,
            11.2,
            9.6,
        ],
    },
    EqzPreset {
        psz_name: "soft",
        i_band: 10,
        f_preamp: 5.0,
        f_amp: [
            4.8,
            1.6,
            -1.11022e-15,
            -2.4,
            -1.11022e-15,
            4.0,
            8.0,
            9.6,
            11.2,
            12.0,
        ],
    },
    EqzPreset {
        psz_name: "softrock",
        i_band: 10,
        f_preamp: 7.0,
        f_amp: [
            4.0,
            4.0,
            2.4,
            -1.11022e-15,
            -4.0,
            -5.6,
            -3.2,
            -1.11022e-15,
            2.4,
            8.8,
        ],
    },
    EqzPreset {
        psz_name: "techno",
        i_band: 10,
        f_preamp: 5.0,
        f_amp: [
            8.0,
            5.6,
            -1.11022e-15,
            -5.6,
            -4.8,
            -1.11022e-15,
            8.0,
            9.6,
            9.6,
            8.8,
        ],
    },
];

/// Equalizer handle (`libvlc_equalizer_t` from `lib/media_player_internal.h`).
#[derive(Debug, Clone, PartialEq)]
pub struct LibvlcEqualizer {
    pub f_preamp: f32,
    pub f_amp: [f32; EQZ_BANDS_MAX],
}

impl Default for LibvlcEqualizer {
    fn default() -> Self {
        Self {
            f_preamp: 0.0,
            f_amp: [0.0; EQZ_BANDS_MAX],
        }
    }
}

// ============================================================================
// Self-Contained LibVLC / Player / Audio Output Runtime State
// ============================================================================

/// Seek/delay origin (`enum vlc_player_whence`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerWhence {
    Absolute,
    Relative,
}

/// Module descriptor returned by module discovery (`module_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcModule {
    pub object_name: String,
    pub long_name: String,
    pub capability: String,
}

impl VlcModule {
    pub fn new(
        object_name: impl Into<String>,
        long_name: impl Into<String>,
        capability: impl Into<String>,
    ) -> Self {
        Self {
            object_name: object_name.into(),
            long_name: long_name.into(),
            capability: capability.into(),
        }
    }

    pub fn provides(&self, cap: &str) -> bool {
        self.capability == cap
    }
}

/// Top-level LibVLC instance (`libvlc_instance_t`) holding module registry.
#[derive(Debug, Clone, Default)]
pub struct LibvlcInstance {
    pub modules: Vec<VlcModule>,
}

impl LibvlcInstance {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_module(&mut self, module: VlcModule) {
        self.modules.push(module);
    }

    pub fn module_exists(&self, name: &str) -> bool {
        self.modules.iter().any(|m| m.object_name == name)
    }
}

/// Active audio output state (`audio_output_t`).
#[derive(Debug, Clone)]
pub struct AudioOutput {
    pub devices: Vec<LibvlcAudioOutputDevice>,
    pub current_device: Option<String>,
    pub mute_supported: bool,
    pub muted: bool,
    pub volume: f32,
    pub vars: HashMap<String, VlcValue>,
}

impl Default for AudioOutput {
    fn default() -> Self {
        let mut vars = HashMap::new();
        vars.insert(
            "stereo-mode".to_owned(),
            VlcValue::Int(AOUT_VAR_CHAN_UNSET as i64),
        );
        vars.insert(
            "mix-mode".to_owned(),
            VlcValue::Int(AOUT_MIX_MODE_UNSET as i64),
        );
        Self {
            devices: Vec::new(),
            current_device: None,
            mute_supported: true,
            muted: false,
            volume: 1.0,
            vars,
        }
    }
}

impl AudioOutput {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `aout_DevicesList`.
    pub fn devices_list(&self) -> Vec<LibvlcAudioOutputDevice> {
        self.devices.clone()
    }

    /// Mirrors `aout_DeviceSet`.
    pub fn device_set(&mut self, devid: &str) -> i32 {
        if !self.devices.is_empty() && !self.devices.iter().any(|d| d.psz_device == devid) {
            return -1;
        }
        self.current_device = Some(devid.to_owned());
        0
    }

    /// Mirrors `aout_DeviceGet`.
    pub fn device_get(&self) -> Option<String> {
        self.current_device.clone()
    }

    /// Mirrors `aout_MuteGet`. Returns `0`, `1`, or `-1` if undefined.
    pub fn mute_get(&self) -> i32 {
        if !self.mute_supported {
            -1
        } else if self.muted {
            1
        } else {
            0
        }
    }

    /// Mirrors `aout_MuteSet`.
    pub fn mute_set(&mut self, mute: bool) -> i32 {
        if !self.mute_supported {
            return -1;
        }
        self.muted = mute;
        0
    }

    /// Mirrors `aout_VolumeGet`.
    pub fn volume_get(&self) -> f32 {
        self.volume
    }

    /// Mirrors `aout_VolumeSet`.
    pub fn volume_set(&mut self, volume: f32) -> i32 {
        if !(volume >= 0.0_f32) {
            return -1;
        }
        self.volume = volume;
        0
    }

    /// Mirrors `var_GetInteger` on `audio_output_t`.
    pub fn var_get_integer(&self, name: &str) -> i32 {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) => *v as i32,
            _ => 0,
        }
    }

    /// Mirrors `var_SetInteger` on `audio_output_t`, validating known audio vars.
    pub fn var_set_integer(&mut self, name: &str, value: i32) -> i32 {
        let valid = match name {
            "stereo-mode" => LibvlcAudioOutputStereomode::from_i32(value).is_some(),
            "mix-mode" => LibvlcAudioOutputMixmode::from_i32(value).is_some(),
            _ => true,
        };
        if !valid {
            return -1;
        }
        self.vars.insert(name.to_owned(), VlcValue::Int(value as i64));
        0
    }
}

/// Core player state (`vlc_player_t`) associated with a media player.
#[derive(Debug, Default)]
pub struct VlcPlayer {
    pub aout: Option<Arc<Mutex<AudioOutput>>>,
    pub audio_delay: VlcTick,
    pub aout_reset_count: u64,
}

impl VlcPlayer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `vlc_player_aout_Hold`.
    pub fn aout_hold(&self) -> Option<Arc<Mutex<AudioOutput>>> {
        self.aout.as_ref().map(Arc::clone)
    }

    /// Mirrors `vlc_player_aout_Reset`.
    pub fn aout_reset(&mut self) {
        self.aout_reset_count = self.aout_reset_count.saturating_add(1);
    }

    /// Mirrors `vlc_player_GetAudioDelay`.
    pub fn get_audio_delay(&self) -> VlcTick {
        self.audio_delay
    }

    /// Mirrors `vlc_player_SetAudioDelay`.
    pub fn set_audio_delay(&mut self, delay: VlcTick, whence: VlcPlayerWhence) {
        match whence {
            VlcPlayerWhence::Absolute => self.audio_delay = delay,
            VlcPlayerWhence::Relative => {
                self.audio_delay = self.audio_delay.saturating_add(delay);
            }
        }
    }
}

/// Media player instance (`libvlc_media_player_t`).
#[derive(Debug)]
pub struct LibvlcMediaPlayer {
    pub player: Mutex<VlcPlayer>,
    pub modules: Mutex<Vec<VlcModule>>,
    pub vars: Mutex<HashMap<String, VlcValue>>,
    pub last_error: Mutex<Option<String>>,
}

impl Default for LibvlcMediaPlayer {
    fn default() -> Self {
        Self::new()
    }
}

impl LibvlcMediaPlayer {
    /// Creates a media player without an active audio output.
    pub fn new() -> Self {
        Self {
            player: Mutex::new(VlcPlayer::new()),
            modules: Mutex::new(Vec::new()),
            vars: Mutex::new(HashMap::new()),
            last_error: Mutex::new(None),
        }
    }

    /// Creates a media player seeded with modules from `LibvlcInstance`.
    pub fn with_instance(instance: &LibvlcInstance) -> Self {
        Self {
            player: Mutex::new(VlcPlayer::new()),
            modules: Mutex::new(instance.modules.clone()),
            vars: Mutex::new(HashMap::new()),
            last_error: Mutex::new(None),
        }
    }

    /// Attaches or detaches an active `AudioOutput`.
    pub fn set_aout(&self, aout: Option<Arc<Mutex<AudioOutput>>>) {
        if let Ok(mut player) = self.player.lock() {
            player.aout = aout;
        }
    }

    /// Registers an audio module descriptor on this player's module list.
    pub fn register_module(&self, module: VlcModule) {
        if let Ok(mut mods) = self.modules.lock() {
            mods.push(module);
        }
    }

    /// Records a LibVLC diagnostic message (`libvlc_printerr`).
    pub fn printerr(&self, msg: &str) {
        if let Ok(mut err) = self.last_error.lock() {
            *err = Some(msg.to_owned());
        }
    }

    /// Returns the most recent `libvlc_printerr` message, if any.
    pub fn last_error_message(&self) -> Option<String> {
        self.last_error.lock().ok().and_then(|g| g.clone())
    }

    fn module_exists(&self, name: &str) -> bool {
        self.modules
            .lock()
            .map(|mods| mods.iter().any(|m| m.object_name == name))
            .unwrap_or(false)
    }

    fn var_set_string(&self, name: &str, value: String) {
        if let Ok(mut vars) = self.vars.lock() {
            vars.insert(name.to_owned(), VlcValue::String(value));
        }
    }

    /// Reads a string variable from the media player (e.g. `"aout"`).
    pub fn var_get_string(&self, name: &str) -> Option<String> {
        self.vars.lock().ok().and_then(|vars| match vars.get(name) {
            Some(VlcValue::String(s)) => Some(s.clone()),
            _ => None,
        })
    }
}

/// Internal helper equivalent to `GetAOut(libvlc_media_player_t *mp)`.
fn get_aout(mp: &LibvlcMediaPlayer) -> Option<Arc<Mutex<AudioOutput>>> {
    let aout = mp.player.lock().ok().and_then(|p| p.aout_hold());
    if aout.is_none() {
        mp.printerr("No active audio output");
    }
    aout
}

// ============================================================================
// Ported `lib/audio.c` Functions
// ============================================================================

/// Get the list of available audio outputs (`libvlc_audio_output_list_get`).
pub fn libvlc_audio_output_list_get(instance: &LibvlcInstance) -> Vec<LibvlcAudioOutput> {
    let mut list = Vec::new();
    for module in &instance.modules {
        if !module.provides("audio output") {
            continue;
        }
        list.push(LibvlcAudioOutput {
            psz_name: module.object_name.clone(),
            psz_description: module.long_name.clone(),
        });
    }
    // Preserve C prepend order (`item->p_next = list; list = item;`).
    list.reverse();
    list
}

/// Free the list of available audio outputs (`libvlc_audio_output_list_release`).
pub fn libvlc_audio_output_list_release(list: &mut Vec<LibvlcAudioOutput>) {
    list.clear();
}

/// Set the audio output (`libvlc_audio_output_set`).
///
/// Returns `0` on success, `-1` if `psz_name` does not correspond to a known module.
pub fn libvlc_audio_output_set(mp: &LibvlcMediaPlayer, psz_name: &str) -> i32 {
    if !mp.module_exists(psz_name) {
        return -1;
    }

    let value = format!("{psz_name},none");
    mp.var_set_string("aout", value);

    if let Ok(mut player) = mp.player.lock() {
        player.aout_reset();
        0
    } else {
        -1
    }
}

/// Enumerate potential audio output devices (`libvlc_audio_output_device_enum`).
pub fn libvlc_audio_output_device_enum(
    mp: &LibvlcMediaPlayer,
) -> Option<Vec<LibvlcAudioOutputDevice>> {
    let aout = get_aout(mp)?;
    let devices = aout.lock().ok().map(|guard| guard.devices_list());
    devices
}

/// Free a list of available audio output devices (`libvlc_audio_output_device_list_release`).
pub fn libvlc_audio_output_device_list_release(list: &mut Vec<LibvlcAudioOutputDevice>) {
    list.clear();
}

/// Set the active audio output device (`libvlc_audio_output_device_set`).
pub fn libvlc_audio_output_device_set(mp: &LibvlcMediaPlayer, devid: Option<&str>) -> i32 {
    let Some(devid) = devid else {
        return -1;
    };
    let Some(aout) = get_aout(mp) else {
        return -1;
    };
    aout.lock().map(|mut guard| guard.device_set(devid)).unwrap_or(-1)
}

/// Get the current audio output device identifier (`libvlc_audio_output_device_get`).
pub fn libvlc_audio_output_device_get(mp: &LibvlcMediaPlayer) -> Option<String> {
    let aout = get_aout(mp)?;
    aout.lock().ok().and_then(|guard| guard.device_get())
}

/// Toggle mute status (`libvlc_audio_toggle_mute`).
pub fn libvlc_audio_toggle_mute(mp: &LibvlcMediaPlayer) {
    let mute = libvlc_audio_get_mute(mp);
    if mute != -1 {
        libvlc_audio_set_mute(mp, i32::from(mute == 0));
    }
}

/// Get current mute status (`libvlc_audio_get_mute`).
///
/// Returns `1` if muted, `0` if unmuted, or `-1` if undefined/no active output.
pub fn libvlc_audio_get_mute(mp: &LibvlcMediaPlayer) -> i32 {
    let Some(aout) = get_aout(mp) else {
        return -1;
    };
    aout.lock().map(|guard| guard.mute_get()).unwrap_or(-1)
}

/// Set mute status (`libvlc_audio_set_mute`).
pub fn libvlc_audio_set_mute(mp: &LibvlcMediaPlayer, mute: i32) {
    if let Some(aout) = get_aout(mp)
        && let Ok(mut guard) = aout.lock()
    {
        let _ = guard.mute_set(mute != 0);
    }
}

/// Get current software audio volume in percent (`libvlc_audio_get_volume`).
///
/// Returns `-1` if there is no active audio output.
pub fn libvlc_audio_get_volume(mp: &LibvlcMediaPlayer) -> i32 {
    let Some(aout) = get_aout(mp) else {
        return -1;
    };
    let Ok(guard) = aout.lock() else {
        return -1;
    };
    let vol = guard.volume_get();
    if vol.is_nan() {
        return -1;
    }
    (vol * 100.0_f32).round() as i32
}

/// Set current software audio volume in percent (`libvlc_audio_set_volume`).
///
/// Returns `0` on success, `-1` if out of range or no active audio output.
pub fn libvlc_audio_set_volume(mp: &LibvlcMediaPlayer, volume: i32) -> i32 {
    let vol = volume as f32 / 100.0_f32;
    if !(vol >= 0.0_f32) {
        mp.printerr("Volume out of range");
        return -1;
    }
    let Some(aout) = get_aout(mp) else {
        return -1;
    };
    aout.lock().map(|mut guard| guard.volume_set(vol)).unwrap_or(-1)
}

/// Get the current audio stereo-mode (`libvlc_audio_get_stereomode`).
pub fn libvlc_audio_get_stereomode(mp: &LibvlcMediaPlayer) -> LibvlcAudioOutputStereomode {
    let Some(aout) = get_aout(mp) else {
        return LibvlcAudioOutputStereomode::Unset;
    };
    let val = aout
        .lock()
        .map(|guard| guard.var_get_integer("stereo-mode"))
        .unwrap_or(AOUT_VAR_CHAN_UNSET);
    LibvlcAudioOutputStereomode::from_i32(val).unwrap_or(LibvlcAudioOutputStereomode::Unset)
}

/// Set the current audio stereo-mode (`libvlc_audio_set_stereomode`).
pub fn libvlc_audio_set_stereomode(
    mp: &LibvlcMediaPlayer,
    mode: LibvlcAudioOutputStereomode,
) -> i32 {
    let Some(aout) = get_aout(mp) else {
        return -1;
    };
    let ret = aout
        .lock()
        .map(|mut guard| guard.var_set_integer("stereo-mode", mode as i32))
        .unwrap_or(-1);
    if ret < 0 {
        mp.printerr("Audio stereo-mode out of range");
        -1
    } else {
        0
    }
}

/// Get the current audio mix-mode (`libvlc_audio_get_mixmode`).
pub fn libvlc_audio_get_mixmode(mp: &LibvlcMediaPlayer) -> LibvlcAudioOutputMixmode {
    let Some(aout) = get_aout(mp) else {
        return LibvlcAudioOutputMixmode::Unset;
    };
    let val = aout
        .lock()
        .map(|guard| guard.var_get_integer("mix-mode"))
        .unwrap_or(AOUT_MIX_MODE_UNSET);
    LibvlcAudioOutputMixmode::from_i32(val).unwrap_or(LibvlcAudioOutputMixmode::Unset)
}

/// Set the current audio mix-mode (`libvlc_audio_set_mixmode`).
pub fn libvlc_audio_set_mixmode(mp: &LibvlcMediaPlayer, mode: LibvlcAudioOutputMixmode) -> i32 {
    let Some(aout) = get_aout(mp) else {
        return -1;
    };
    let ret = aout
        .lock()
        .map(|mut guard| guard.var_set_integer("mix-mode", mode as i32))
        .unwrap_or(-1);
    if ret < 0 {
        mp.printerr("Audio mix-mode out of range");
        -1
    } else {
        0
    }
}

/// Get the current audio delay in microseconds (`libvlc_audio_get_delay`).
pub fn libvlc_audio_get_delay(mp: &LibvlcMediaPlayer) -> LibvlcTime {
    let delay = mp
        .player
        .lock()
        .map(|p| p.get_audio_delay())
        .unwrap_or(0);
    us_from_vlc_tick(delay)
}

/// Set the current audio delay in microseconds (`libvlc_audio_set_delay`).
pub fn libvlc_audio_set_delay(mp: &LibvlcMediaPlayer, i_delay: LibvlcTime) -> i32 {
    if let Ok(mut player) = mp.player.lock() {
        player.set_audio_delay(vlc_tick_from_us(i_delay), VlcPlayerWhence::Absolute);
    }
    0
}

/// Get the number of equalizer presets (`libvlc_audio_equalizer_get_preset_count`).
pub const fn libvlc_audio_equalizer_get_preset_count() -> u32 {
    NB_PRESETS as u32
}

/// Get the name for an equalizer preset (`libvlc_audio_equalizer_get_preset_name`).
pub const fn libvlc_audio_equalizer_get_preset_name(u_index: u32) -> Option<&'static str> {
    let idx = u_index as usize;
    if idx >= NB_PRESETS {
        None
    } else {
        Some(PRESET_LIST_TEXT[idx])
    }
}

/// Get the number of equalizer frequency bands (`libvlc_audio_equalizer_get_band_count`).
pub const fn libvlc_audio_equalizer_get_band_count() -> u32 {
    EQZ_BANDS_MAX as u32
}

/// Get the ISO frequency (Hz) for an equalizer band (`libvlc_audio_equalizer_get_band_frequency`).
pub const fn libvlc_audio_equalizer_get_band_frequency(u_index: u32) -> f32 {
    let idx = u_index as usize;
    if idx >= EQZ_BANDS_MAX {
        -1.0_f32
    } else {
        F_ISO_FREQUENCY_TABLE_10B[idx]
    }
}

/// Create a new audio equalizer with zeroed values (`libvlc_audio_equalizer_new`).
pub fn libvlc_audio_equalizer_new() -> Option<Box<LibvlcEqualizer>> {
    Some(Box::new(LibvlcEqualizer::default()))
}

/// Create a new audio equalizer initialized from a preset (`libvlc_audio_equalizer_new_from_preset`).
pub fn libvlc_audio_equalizer_new_from_preset(u_index: u32) -> Option<Box<LibvlcEqualizer>> {
    let idx = u_index as usize;
    if idx >= NB_PRESETS {
        return None;
    }
    let preset = &EQZ_PRESET_10B[idx];
    Some(Box::new(LibvlcEqualizer {
        f_preamp: preset.f_preamp,
        f_amp: preset.f_amp,
    }))
}

/// Release a previously created equalizer (`libvlc_audio_equalizer_release`).
pub fn libvlc_audio_equalizer_release(_equalizer: Option<Box<LibvlcEqualizer>>) {}

/// Set the preamp value for an equalizer, clamped to `[-20.0, 20.0]` (`libvlc_audio_equalizer_set_preamp`).
pub fn libvlc_audio_equalizer_set_preamp(equalizer: &mut LibvlcEqualizer, mut f_preamp: f32) -> i32 {
    if f_preamp.is_nan() {
        return -1;
    }
    if f_preamp < -20.0_f32 {
        f_preamp = -20.0_f32;
    } else if f_preamp > 20.0_f32 {
        f_preamp = 20.0_f32;
    }
    equalizer.f_preamp = f_preamp;
    0
}

/// Get the preamp value for an equalizer (`libvlc_audio_equalizer_get_preamp`).
pub const fn libvlc_audio_equalizer_get_preamp(equalizer: &LibvlcEqualizer) -> f32 {
    equalizer.f_preamp
}

/// Set the amplification value for an equalizer band, clamped to `[-20.0, 20.0]`
/// (`libvlc_audio_equalizer_set_amp_at_index`).
pub fn libvlc_audio_equalizer_set_amp_at_index(
    equalizer: &mut LibvlcEqualizer,
    mut f_amp: f32,
    u_band: u32,
) -> i32 {
    let band = u_band as usize;
    if band >= EQZ_BANDS_MAX || f_amp.is_nan() {
        return -1;
    }
    if f_amp < -20.0_f32 {
        f_amp = -20.0_f32;
    } else if f_amp > 20.0_f32 {
        f_amp = 20.0_f32;
    }
    equalizer.f_amp[band] = f_amp;
    0
}

/// Get the amplification value for an equalizer band (`libvlc_audio_equalizer_get_amp_at_index`).
pub const fn libvlc_audio_equalizer_get_amp_at_index(
    equalizer: &LibvlcEqualizer,
    u_band: u32,
) -> f32 {
    let band = u_band as usize;
    if band >= EQZ_BANDS_MAX {
        f32::NAN
    } else {
        equalizer.f_amp[band]
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_audio_output_list_and_selection() {
        let mut instance = LibvlcInstance::new();
        instance.register_module(VlcModule::new("wasapi", "Windows Audio Session API", "audio output"));
        instance.register_module(VlcModule::new("dummy_vout", "Dummy video", "vout display"));
        instance.register_module(VlcModule::new("pulse", "PulseAudio", "audio output"));

        let mut list = libvlc_audio_output_list_get(&instance);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].psz_name, "pulse");
        assert_eq!(list[1].psz_name, "wasapi");

        let mp = LibvlcMediaPlayer::with_instance(&instance);
        assert_eq!(libvlc_audio_output_set(&mp, "missing"), -1);
        assert_eq!(libvlc_audio_output_set(&mp, "wasapi"), 0);
        assert_eq!(mp.var_get_string("aout").as_deref(), Some("wasapi,none"));
        assert_eq!(mp.player.lock().unwrap().aout_reset_count, 1);

        libvlc_audio_output_list_release(&mut list);
        assert!(list.is_empty());
    }

    #[test]
    fn test_device_volume_mute_modes_and_delay() {
        let mp = LibvlcMediaPlayer::new();
        let mut aout = AudioOutput::new();
        aout.devices.push(LibvlcAudioOutputDevice {
            psz_device: "hw:0".to_owned(),
            psz_description: "Built-in Audio".to_owned(),
        });
        aout.devices.push(LibvlcAudioOutputDevice {
            psz_device: "hdmi:1".to_owned(),
            psz_description: "HDMI Out".to_owned(),
        });
        mp.set_aout(Some(Arc::new(Mutex::new(aout))));

        let mut devs = libvlc_audio_output_device_enum(&mp).unwrap();
        assert_eq!(devs.len(), 2);
        assert_eq!(libvlc_audio_output_device_set(&mp, None), -1);
        assert_eq!(libvlc_audio_output_device_set(&mp, Some("hdmi:1")), 0);
        assert_eq!(libvlc_audio_output_device_get(&mp).as_deref(), Some("hdmi:1"));
        libvlc_audio_output_device_list_release(&mut devs);
        assert!(devs.is_empty());

        assert_eq!(libvlc_audio_get_volume(&mp), 100);
        assert_eq!(libvlc_audio_set_volume(&mp, -5), -1);
        assert_eq!(mp.last_error_message().as_deref(), Some("Volume out of range"));
        assert_eq!(libvlc_audio_set_volume(&mp, 75), 0);
        assert_eq!(libvlc_audio_get_volume(&mp), 75);

        assert_eq!(libvlc_audio_get_mute(&mp), 0);
        libvlc_audio_toggle_mute(&mp);
        assert_eq!(libvlc_audio_get_mute(&mp), 1);
        libvlc_audio_toggle_mute(&mp);
        assert_eq!(libvlc_audio_get_mute(&mp), 0);

        assert_eq!(
            libvlc_audio_set_stereomode(&mp, LibvlcAudioOutputStereomode::Dolbys),
            0
        );
        assert_eq!(
            libvlc_audio_get_stereomode(&mp),
            LibvlcAudioOutputStereomode::Dolbys
        );

        assert_eq!(
            libvlc_audio_set_mixmode(&mp, LibvlcAudioOutputMixmode::Mode5_1),
            0
        );
        assert_eq!(
            libvlc_audio_get_mixmode(&mp),
            LibvlcAudioOutputMixmode::Mode5_1
        );

        assert_eq!(libvlc_audio_set_delay(&mp, 250_000), 0);
        assert_eq!(libvlc_audio_get_delay(&mp), 250_000);
    }

    #[test]
    fn test_missing_aout_fallbacks() {
        let mp = LibvlcMediaPlayer::new();
        assert!(libvlc_audio_output_device_enum(&mp).is_none());
        assert_eq!(mp.last_error_message().as_deref(), Some("No active audio output"));
        assert_eq!(libvlc_audio_output_device_set(&mp, Some("hw:0")), -1);
        assert!(libvlc_audio_output_device_get(&mp).is_none());
        assert_eq!(libvlc_audio_get_mute(&mp), -1);
        libvlc_audio_toggle_mute(&mp);
        assert_eq!(libvlc_audio_get_volume(&mp), -1);
        assert_eq!(
            libvlc_audio_get_stereomode(&mp),
            LibvlcAudioOutputStereomode::Unset
        );
        assert_eq!(
            libvlc_audio_get_mixmode(&mp),
            LibvlcAudioOutputMixmode::Unset
        );
    }

    #[test]
    fn test_equalizer_presets_and_clamping() {
        assert_eq!(libvlc_audio_equalizer_get_preset_count(), 18);
        assert_eq!(libvlc_audio_equalizer_get_preset_name(0), Some("Flat"));
        assert_eq!(libvlc_audio_equalizer_get_preset_name(13), Some("Rock"));
        assert_eq!(libvlc_audio_equalizer_get_preset_name(18), None);

        assert_eq!(libvlc_audio_equalizer_get_band_count(), 10);
        assert_eq!(libvlc_audio_equalizer_get_band_frequency(0), 31.25);
        assert_eq!(libvlc_audio_equalizer_get_band_frequency(9), 16000.0);
        assert_eq!(libvlc_audio_equalizer_get_band_frequency(10), -1.0);

        assert!(libvlc_audio_equalizer_new_from_preset(99).is_none());
        let mut eq = libvlc_audio_equalizer_new_from_preset(13).unwrap();
        assert_eq!(libvlc_audio_equalizer_get_preamp(&eq), 5.0);
        assert_eq!(libvlc_audio_equalizer_get_amp_at_index(&eq, 0), 8.0);
        assert!(libvlc_audio_equalizer_get_amp_at_index(&eq, 10).is_nan());

        assert_eq!(libvlc_audio_equalizer_set_preamp(&mut eq, f32::NAN), -1);
        assert_eq!(libvlc_audio_equalizer_set_preamp(&mut eq, 35.0), 0);
        assert_eq!(libvlc_audio_equalizer_get_preamp(&eq), 20.0);
        assert_eq!(libvlc_audio_equalizer_set_preamp(&mut eq, -42.0), 0);
        assert_eq!(libvlc_audio_equalizer_get_preamp(&eq), -20.0);

        assert_eq!(
            libvlc_audio_equalizer_set_amp_at_index(&mut eq, f32::NAN, 0),
            -1
        );
        assert_eq!(
            libvlc_audio_equalizer_set_amp_at_index(&mut eq, 10.0, 10),
            -1
        );
        assert_eq!(
            libvlc_audio_equalizer_set_amp_at_index(&mut eq, 25.0, 2),
            0
        );
        assert_eq!(libvlc_audio_equalizer_get_amp_at_index(&eq, 2), 20.0);
        assert_eq!(
            libvlc_audio_equalizer_set_amp_at_index(&mut eq, -25.0, 2),
            0
        );
        assert_eq!(libvlc_audio_equalizer_get_amp_at_index(&eq, 2), -20.0);

        libvlc_audio_equalizer_release(Some(eq));
        let default_eq = libvlc_audio_equalizer_new().unwrap();
        assert_eq!(libvlc_audio_equalizer_get_preamp(&default_eq), 0.0);
        libvlc_audio_equalizer_release(Some(default_eq));
        libvlc_audio_equalizer_release(None);
    }
}
