//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/vlcproc.cpp`
//! (with companion interface declarations from `modules/gui/skins2/src/vlcproc.hpp`).
//!
//! # Upstream Provenance
//! - Upstream path: `modules/gui/skins2/src/vlcproc.cpp`
//! - Copyright (C) 2003-2019 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière, Erwan Tulou
//! - License: GPL-2.0-or-later (compatible with MediaStrike's LGPL-2.1-or-later /
//!   GPL-2.0-or-later upstream VLC provenance).

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Number of equalizer frequency bands (`EqualizerBands::kNbBands`).
pub const EQUALIZER_NB_BANDS: usize = 10;

/// Player seek capability bitflag (`VLC_PLAYER_CAP_SEEK`).
pub const VLC_PLAYER_CAP_SEEK: i64 = 1 << 0;

/// Playlist repeat mode (`enum vlc_playlist_playback_repeat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum VlcPlaylistPlaybackRepeat {
    #[default]
    None = 0,
    Current = 1,
    All = 2,
}

impl VlcPlaylistPlaybackRepeat {
    pub fn from_i64(v: i64) -> Option<Self> {
        match v {
            0 => Some(Self::None),
            1 => Some(Self::Current),
            2 => Some(Self::All),
            _ => None,
        }
    }
}

/// Playlist playback order (`enum vlc_playlist_playback_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum VlcPlaylistPlaybackOrder {
    #[default]
    Normal = 0,
    Random = 1,
}

impl VlcPlaylistPlaybackOrder {
    pub fn from_i64(v: i64) -> Option<Self> {
        match v {
            0 => Some(Self::Normal),
            1 => Some(Self::Random),
            _ => None,
        }
    }
}

/// Player playback state (`enum vlc_player_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum VlcPlayerState {
    #[default]
    Stopped = 0,
    Started = 1,
    Playing = 2,
    Paused = 3,
    Stopping = 4,
}

impl VlcPlayerState {
    pub fn from_i64(v: i64) -> Option<Self> {
        match v {
            0 => Some(Self::Stopped),
            1 => Some(Self::Started),
            2 => Some(Self::Playing),
            3 => Some(Self::Paused),
            4 => Some(Self::Stopping),
            _ => None,
        }
    }
}

/// Video output lifecycle action (`enum vlc_player_vout_action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerVoutAction {
    Started,
    Stopped,
}

/// Opaque identifier for a bound video output thread (`vout_thread_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VoutHandle(pub u64);

/// Opaque identifier for a bound audio output (`audio_output_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct AoutHandle(pub u64);

/// Elementary stream track snapshot (`struct vlc_player_track`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlayerTrack {
    pub id: u64,
    pub category: EsCategory,
    pub bitrate: i64,
    pub sample_rate: i64,
}

/// Input media item snapshot (`input_item_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMediaItem {
    pub uri: String,
    pub formatted_name: String,
    pub art_url: String,
    pub meta: VlcMeta,
}

/// Callback payload delivered through `on_generic_callback` and `AsyncQueue`.
#[derive(Debug, Clone, PartialEq)]
pub enum SkinCallbackValue {
    Vlc(VlcValue),
    Media(Option<VlcMediaItem>),
    Vout(Option<VoutHandle>),
}

impl From<VlcValue> for SkinCallbackValue {
    fn from(value: VlcValue) -> Self {
        Self::Vlc(value)
    }
}

impl SkinCallbackValue {
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Vlc(VlcValue::Bool(b)) => Some(*b),
            Self::Vlc(VlcValue::Int(i)) => Some(*i != 0),
            _ => None,
        }
    }

    pub fn as_int(&self) -> Option<i64> {
        match self {
            Self::Vlc(VlcValue::Int(i)) => Some(*i),
            Self::Vlc(VlcValue::Bool(b)) => Some(i64::from(*b)),
            _ => None,
        }
    }

    pub fn as_float(&self) -> Option<f32> {
        match self {
            Self::Vlc(VlcValue::Float(f)) => Some(*f),
            Self::Vlc(VlcValue::Int(i)) => Some(*i as f32),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Vlc(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }
}

/// Helper wrapper for shared thread-safe skins2 variable state.
#[derive(Debug)]
pub struct SharedState<T>(Arc<Mutex<T>>);

impl<T> Clone for SharedState<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T: Default> Default for SharedState<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}

impl<T> SharedState<T> {
    pub fn new(value: T) -> Self {
        Self(Arc::new(Mutex::new(value)))
    }

    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        let guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        f(&guard)
    }

    pub fn with_mut<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        let mut guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut guard)
    }

    pub fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// Boolean skin variable (`VarBoolImpl`).
#[derive(Debug, Clone)]
pub struct VarBool(SharedState<bool>);

impl Default for VarBool {
    fn default() -> Self {
        Self::new(false)
    }
}

impl VarBool {
    pub fn new(initial: bool) -> Self {
        Self(SharedState::new(initial))
    }

    pub fn get(&self) -> bool {
        self.0.with(|v| *v)
    }

    pub fn set(&self, value: bool) {
        self.0.with_mut(|v| *v = value);
    }

    pub fn shares_storage_with(&self, other: &Self) -> bool {
        self.0.ptr_eq(&other.0)
    }
}

/// Localizable/formatted text variable (`VarText`).
#[derive(Debug, Clone)]
pub struct VarText(SharedState<String>);

impl Default for VarText {
    fn default() -> Self {
        Self::new("")
    }
}

impl VarText {
    pub fn new(initial: impl Into<String>) -> Self {
        Self(SharedState::new(initial.into()))
    }

    pub fn get(&self) -> String {
        self.0.with(|v| v.clone())
    }

    pub fn set(&self, value: impl Into<String>) {
        self.0.with_mut(|v| *v = value.into());
    }

    pub fn set_from_int(&self, value: i64) {
        self.set(value.to_string());
    }
}

/// Plain string variable (`VarString`).
#[derive(Debug, Clone)]
pub struct VarString(SharedState<String>);

impl Default for VarString {
    fn default() -> Self {
        Self::new("")
    }
}

impl VarString {
    pub fn new(initial: impl Into<String>) -> Self {
        Self(SharedState::new(initial.into()))
    }

    pub fn get(&self) -> String {
        self.0.with(|v| v.clone())
    }

    pub fn set(&self, value: impl Into<String>) {
        self.0.with_mut(|v| *v = value.into());
    }
}

/// Stream time / position variable (`StreamTime`).
#[derive(Debug, Clone)]
pub struct StreamTime(SharedState<StreamTimeState>);

#[derive(Debug, Copy, Clone, PartialEq, Default)]
struct StreamTimeState {
    position: f32,
    notify_player: bool,
}

impl Default for StreamTime {
    fn default() -> Self {
        Self::new()
    }
}

impl StreamTime {
    pub fn new() -> Self {
        Self(SharedState::new(StreamTimeState::default()))
    }

    pub fn get(&self) -> f32 {
        self.0.with(|s| s.position)
    }

    pub fn set(&self, position: f32, update_vlc: bool) {
        self.0.with_mut(|s| {
            s.position = position.clamp(0.0, 1.0);
            s.notify_player = update_vlc;
        });
    }

    pub fn last_update_vlc(&self) -> bool {
        self.0.with(|s| s.notify_player)
    }
}

/// Audio volume variable (`Volume`).
#[derive(Debug, Clone)]
pub struct Volume(SharedState<VolumeState>);

#[derive(Debug, Copy, Clone, PartialEq, Default)]
struct VolumeState {
    value: f32,
    notify_aout: bool,
}

impl Default for Volume {
    fn default() -> Self {
        Self::new()
    }
}

impl Volume {
    pub fn new() -> Self {
        Self(SharedState::new(VolumeState::default()))
    }

    pub fn get(&self) -> f32 {
        self.0.with(|s| s.value)
    }

    pub fn set_volume(&self, value: f32, update_vlc: bool) {
        self.0.with_mut(|s| {
            s.value = if value.is_nan() { 0.0 } else { value.max(0.0) };
            s.notify_aout = update_vlc;
        });
    }

    pub fn last_update_vlc(&self) -> bool {
        self.0.with(|s| s.notify_aout)
    }
}

/// Equalizer preamp variable (`EqualizerPreamp`), normalized in `[0.0, 1.0]` from `[-20 dB, +20 dB]`.
#[derive(Debug, Clone)]
pub struct EqualizerPreamp(SharedState<f32>);

impl Default for EqualizerPreamp {
    fn default() -> Self {
        Self::new()
    }
}

impl EqualizerPreamp {
    pub fn new() -> Self {
        Self(SharedState::new(0.5))
    }

    pub fn get(&self) -> f32 {
        self.0.with(|v| *v)
    }

    pub fn set(&self, normalized: f32) {
        self.0.with_mut(|v| {
            *v = if normalized.is_nan() {
                0.5
            } else {
                normalized.clamp(0.0, 1.0)
            };
        });
    }

    /// Converts VLC's `equalizer-preamp` dB value (`-20..+20`) into `[0.0, 1.0]`.
    pub fn db_to_normalized(db: f32) -> f32 {
        ((db + 20.0) / 40.0).clamp(0.0, 1.0)
    }
}

/// Single equalizer band percentage variable.
#[derive(Debug, Clone)]
pub struct EqualizerBand(SharedState<f32>);

impl Default for EqualizerBand {
    fn default() -> Self {
        Self::new()
    }
}

impl EqualizerBand {
    pub fn new() -> Self {
        Self(SharedState::new(0.5))
    }

    pub fn get(&self) -> f32 {
        self.0.with(|v| *v)
    }

    pub fn set(&self, normalized: f32) {
        self.0.with_mut(|v| {
            *v = if normalized.is_nan() {
                0.5
            } else {
                normalized.clamp(0.0, 1.0)
            };
        });
    }
}

/// Ten-band equalizer variable bank (`EqualizerBands`).
#[derive(Debug, Clone)]
pub struct EqualizerBands {
    bands: [EqualizerBand; EQUALIZER_NB_BANDS],
}

impl Default for EqualizerBands {
    fn default() -> Self {
        Self::new()
    }
}

impl EqualizerBands {
    pub fn new() -> Self {
        Self {
            bands: std::array::from_fn(|_| EqualizerBand::new()),
        }
    }

    pub fn get_band(&self, index: usize) -> Option<&EqualizerBand> {
        self.bands.get(index)
    }

    /// Parses VLC's `equalizer-bands` string (whitespace-separated dB gains in `[-20, +20]`).
    pub fn set(&self, bands_str: &str) {
        for (idx, token) in bands_str.split_whitespace().take(EQUALIZER_NB_BANDS).enumerate() {
            if let Ok(db) = token.parse::<f32>() {
                self.bands[idx].set(EqualizerPreamp::db_to_normalized(db));
            }
        }
    }
}

/// Playtree slider / item-event state (`Playtree`).
#[derive(Debug, Clone)]
pub struct PlaytreeVar {
    state: SharedState<PlaytreeState>,
    position: StreamTime,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlaytreeState {
    pub reset_count: u64,
    pub appended_indices: Vec<usize>,
    pub deleted_indices: Vec<usize>,
    pub updated_indices: Vec<usize>,
    pub current_index: isize,
}

impl Default for PlaytreeVar {
    fn default() -> Self {
        Self::new()
    }
}

impl PlaytreeVar {
    pub fn new() -> Self {
        Self {
            state: SharedState::new(PlaytreeState {
                current_index: -1,
                ..PlaytreeState::default()
            }),
            position: StreamTime::new(),
        }
    }

    pub fn position_var(&self) -> &StreamTime {
        &self.position
    }

    pub fn snapshot(&self) -> PlaytreeState {
        self.state.with(|s| s.clone())
    }

    pub fn on_reset(&self) {
        self.state.with_mut(|s| {
            s.reset_count += 1;
            s.appended_indices.clear();
            s.deleted_indices.clear();
            s.updated_indices.clear();
            s.current_index = -1;
        });
    }

    pub fn on_append(&self, index: usize) {
        self.state.with_mut(|s| s.appended_indices.push(index));
    }

    pub fn on_delete(&self, index: usize) {
        self.state.with_mut(|s| s.deleted_indices.push(index));
    }

    pub fn on_update(&self, index: usize) {
        self.state.with_mut(|s| s.updated_indices.push(index));
    }

    pub fn on_playing(&self, index: isize) {
        self.state.with_mut(|s| s.current_index = index);
    }
}

/// Polymorphic skin variable handle registered in `VarManager`.
#[derive(Debug, Clone)]
pub enum SkinVar {
    Bool(VarBool),
    Text(VarText),
    String(VarString),
    StreamTime(StreamTime),
    Volume(Volume),
    EqualizerPreamp(EqualizerPreamp),
    EqualizerBand(EqualizerBand),
    Playtree(PlaytreeVar),
}

/// Skins2 variable registry (`VarManager`).
#[derive(Debug, Default)]
pub struct VarManager {
    vars: HashMap<String, SkinVar>,
}

impl VarManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_var(&mut self, name: impl Into<String>, var: SkinVar) {
        self.vars.insert(name.into(), var);
    }

    pub fn get(&self, name: &str) -> Option<&SkinVar> {
        self.vars.get(name)
    }

    pub fn len(&self) -> usize {
        self.vars.len()
    }

    pub fn is_empty(&self) -> bool {
        self.vars.is_empty()
    }
}

/// Fullscreen controller window state (`FscWindow`).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FscWindowState {
    pub enabled: bool,
    pub visible: bool,
    pub mouse_moved_count: u64,
}

impl FscWindowState {
    pub fn on_mouse_moved(&mut self) {
        self.mouse_moved_count += 1;
    }
}

/// Asynchronous skin command pushed by VLC callbacks (`CmdGeneric`).
#[derive(Debug, Clone, PartialEq)]
pub enum SkinCommand {
    PlaytreeReset,
    PlaytreeAppend(usize),
    PlaytreeDelete(usize),
    ItemUpdate(usize),
    ItemPlaying(isize),
    SetEqBands(String),
    SetEqPreamp(f32),
    RaiseAll,
    ShowFscWindow,
    HideFscWindow,
    Callback {
        label: String,
        value: SkinCallbackValue,
    },
}

impl SkinCommand {
    /// Logical coalescing key used when `AsyncQueue::push(..., remove_existing = true)`.
    pub fn coalesce_key(&self) -> &str {
        match self {
            Self::PlaytreeReset => "playtree.reset",
            Self::PlaytreeAppend(_) => "playtree.append",
            Self::PlaytreeDelete(_) => "playtree.delete",
            Self::ItemUpdate(_) => "playtree.update",
            Self::ItemPlaying(_) => "playtree.playing",
            Self::SetEqBands(_) => "eq.bands",
            Self::SetEqPreamp(_) => "eq.preamp",
            Self::RaiseAll => "window.raise_all",
            Self::ShowFscWindow => "window.fsc_show",
            Self::HideFscWindow => "window.fsc_hide",
            Self::Callback { label, .. } => label.as_str(),
        }
    }
}

/// Thread-safe asynchronous command queue (`AsyncQueue`).
#[derive(Debug, Default, Clone)]
pub struct AsyncQueue {
    inner: SharedState<VecDeque<SkinCommand>>,
}

impl AsyncQueue {
    pub fn new() -> Self {
        Self::default()
    }

    /// Pushes a command; when `remove_duplicates` is true, removes queued commands
    /// sharing the same label/coalescing key before appending (matching `AsyncQueue::push`).
    pub fn push(&self, cmd: SkinCommand, remove_duplicates: bool) {
        self.inner.with_mut(|q| {
            if remove_duplicates {
                let key = cmd.coalesce_key().to_owned();
                q.retain(|existing| existing.coalesce_key() != key);
            }
            q.push_back(cmd);
        });
    }

    pub fn pop(&self) -> Option<SkinCommand> {
        self.inner.with_mut(|q| q.pop_front())
    }

    pub fn drain(&self) -> Vec<SkinCommand> {
        self.inner.with_mut(|q| q.drain(..).collect())
    }

    pub fn len(&self) -> usize {
        self.inner.with(|q| q.len())
    }

    pub fn is_empty(&self) -> bool {
        self.inner.with(|q| q.is_empty())
    }
}

/// Initial state snapshot used by `VlcProc::init_variables` / `init_equalizer`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcInitState {
    pub volume: f32,
    pub muted: bool,
    pub aout: Option<AoutHandle>,
    pub audio_filter: String,
    pub equalizer_bands: String,
    pub equalizer_preamp_db: f32,
}

impl Default for VlcInitState {
    fn default() -> Self {
        Self {
            volume: 1.0,
            muted: false,
            aout: None,
            audio_filter: String::new(),
            equalizer_bands: String::new(),
            equalizer_preamp_db: 0.0,
        }
    }
}

/// Registered VLC object callback record for verification and teardown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisteredCallback {
    pub target: &'static str,
    pub variable: &'static str,
}

/// Singleton processor bridging VLC core playlist/player/vout/aout events to skins2 variables.
#[derive(Debug)]
pub struct VlcProc {
    var_manager: VarManager,
    async_queue: AsyncQueue,

    var_playtree: PlaytreeVar,
    var_random: VarBool,
    var_loop: VarBool,
    var_repeat: VarBool,

    var_time: StreamTime,
    var_volume: Volume,
    var_speed: VarText,
    var_stream_name: VarText,
    var_stream_uri: VarText,
    var_stream_bit_rate: VarText,
    var_stream_sample_rate: VarText,
    var_stream_art: VarString,

    var_mute: VarBool,
    var_playing: VarBool,
    var_stopped: VarBool,
    var_paused: VarBool,
    var_seekable: VarBool,
    var_recordable: VarBool,
    var_recording: VarBool,

    var_fullscreen: VarBool,
    var_has_vout: VarBool,
    var_has_audio: VarBool,

    var_eq_bands: EqualizerBands,
    var_eq_preamp: EqualizerPreamp,
    var_equalizer: VarBool,
    var_dvd_active: VarBool,

    vout: Option<VoutHandle>,
    aout: Option<AoutHandle>,
    fsc_window: FscWindowState,
    raise_all_count: u64,
    fsc_show_count: u64,
    fsc_hide_count: u64,

    playlist_listener_active: bool,
    player_listener_active: bool,
    player_aout_listener_active: bool,
    player_vout_listener_active: bool,
    callbacks: Vec<RegisteredCallback>,
}

impl Default for VlcProc {
    fn default() -> Self {
        Self::new(VlcInitState::default())
    }
}

impl VlcProc {
    /// Creates and initializes a `VlcProc`, registering all skins2 variables and listeners.
    pub fn new(init: VlcInitState) -> Self {
        let mut var_manager = VarManager::new();
        let async_queue = AsyncQueue::new();

        let var_random = VarBool::new(false);
        let var_loop = VarBool::new(false);
        let var_repeat = VarBool::new(false);
        let var_playtree = PlaytreeVar::new();

        var_manager.register_var("playlist.isRandom", SkinVar::Bool(var_random.clone()));
        var_manager.register_var("playlist.isLoop", SkinVar::Bool(var_loop.clone()));
        var_manager.register_var("playlist.isRepeat", SkinVar::Bool(var_repeat.clone()));
        var_manager.register_var("playtree", SkinVar::Playtree(var_playtree.clone()));
        var_manager.register_var(
            "playtree.slider",
            SkinVar::StreamTime(var_playtree.position_var().clone()),
        );
        var_manager.register_var("playtree.isRandom", SkinVar::Bool(var_random.clone()));
        var_manager.register_var("playtree.isLoop", SkinVar::Bool(var_loop.clone()));

        let var_playing = VarBool::new(false);
        let var_stopped = VarBool::new(false);
        let var_paused = VarBool::new(false);
        var_manager.register_var("vlc.isPlaying", SkinVar::Bool(var_playing.clone()));
        var_manager.register_var("vlc.isStopped", SkinVar::Bool(var_stopped.clone()));
        var_manager.register_var("vlc.isPaused", SkinVar::Bool(var_paused.clone()));

        // Input variables
        var_manager.register_var("playtree.isRepeat", SkinVar::Bool(var_repeat.clone()));
        let var_time = StreamTime::new();
        let var_seekable = VarBool::new(false);
        let var_dvd_active = VarBool::new(false);
        var_manager.register_var("time", SkinVar::StreamTime(var_time.clone()));
        var_manager.register_var("vlc.isSeekable", SkinVar::Bool(var_seekable.clone()));
        var_manager.register_var("dvd.isActive", SkinVar::Bool(var_dvd_active.clone()));

        let var_recordable = VarBool::new(false);
        let var_recording = VarBool::new(false);
        var_manager.register_var("vlc.canRecord", SkinVar::Bool(var_recordable.clone()));
        var_manager.register_var("vlc.isRecording", SkinVar::Bool(var_recording.clone()));

        // Vout variables
        let var_fullscreen = VarBool::new(false);
        let var_has_vout = VarBool::new(false);
        var_manager.register_var("vlc.isFullscreen", SkinVar::Bool(var_fullscreen.clone()));
        var_manager.register_var("vlc.hasVout", SkinVar::Bool(var_has_vout.clone()));

        // Aout variables
        let var_has_audio = VarBool::new(false);
        let var_volume = Volume::new();
        let var_mute = VarBool::new(false);
        let var_equalizer = VarBool::new(false);
        let var_eq_preamp = EqualizerPreamp::new();
        var_manager.register_var("vlc.hasAudio", SkinVar::Bool(var_has_audio.clone()));
        var_manager.register_var("volume", SkinVar::Volume(var_volume.clone()));
        var_manager.register_var("vlc.isMute", SkinVar::Bool(var_mute.clone()));
        var_manager.register_var("equalizer.isEnabled", SkinVar::Bool(var_equalizer.clone()));
        var_manager.register_var(
            "equalizer.preamp",
            SkinVar::EqualizerPreamp(var_eq_preamp.clone()),
        );

        let var_speed = VarText::new("1");
        var_manager.register_var("speed", SkinVar::Text(var_speed.clone()));
        let var_stream_name = VarText::new("");
        var_manager.register_var("streamName", SkinVar::Text(var_stream_name.clone()));
        let var_stream_uri = VarText::new("");
        var_manager.register_var("streamURI", SkinVar::Text(var_stream_uri.clone()));
        let var_stream_bit_rate = VarText::new("");
        var_manager.register_var("bitrate", SkinVar::Text(var_stream_bit_rate.clone()));
        let var_stream_sample_rate = VarText::new("");
        var_manager.register_var("samplerate", SkinVar::Text(var_stream_sample_rate.clone()));
        let var_stream_art = VarString::new("");
        var_manager.register_var("streamArt", SkinVar::String(var_stream_art.clone()));

        let var_eq_bands = EqualizerBands::new();
        for i in 0..EQUALIZER_NB_BANDS {
            if let Some(band) = var_eq_bands.get_band(i) {
                var_manager.register_var(
                    format!("equalizer.band({i})"),
                    SkinVar::EqualizerBand(band.clone()),
                );
            }
        }

        let mut proc = Self {
            var_manager,
            async_queue,
            var_playtree,
            var_random,
            var_loop,
            var_repeat,
            var_time,
            var_volume,
            var_speed,
            var_stream_name,
            var_stream_uri,
            var_stream_bit_rate,
            var_stream_sample_rate,
            var_stream_art,
            var_mute,
            var_playing,
            var_stopped,
            var_paused,
            var_seekable,
            var_recordable,
            var_recording,
            var_fullscreen,
            var_has_vout,
            var_has_audio,
            var_eq_bands,
            var_eq_preamp,
            var_equalizer,
            var_dvd_active,
            vout: None,
            aout: None,
            fsc_window: FscWindowState::default(),
            raise_all_count: 0,
            fsc_show_count: 0,
            fsc_hide_count: 0,
            playlist_listener_active: true,
            player_listener_active: true,
            player_aout_listener_active: true,
            player_vout_listener_active: true,
            callbacks: vec![RegisteredCallback {
                target: "intf",
                variable: "intf-toggle-fscontrol",
            }],
        };

        proc.init_variables(&init);
        proc
    }

    pub fn var_manager(&self) -> &VarManager {
        &self.var_manager
    }

    pub fn async_queue(&self) -> &AsyncQueue {
        &self.async_queue
    }

    pub fn playtree_var(&self) -> &PlaytreeVar {
        &self.var_playtree
    }

    pub fn random_var(&self) -> &VarBool {
        &self.var_random
    }

    pub fn loop_var(&self) -> &VarBool {
        &self.var_loop
    }

    pub fn repeat_var(&self) -> &VarBool {
        &self.var_repeat
    }

    pub fn playing_var(&self) -> &VarBool {
        &self.var_playing
    }

    pub fn stopped_var(&self) -> &VarBool {
        &self.var_stopped
    }

    pub fn paused_var(&self) -> &VarBool {
        &self.var_paused
    }

    pub fn seekable_var(&self) -> &VarBool {
        &self.var_seekable
    }

    pub fn recordable_var(&self) -> &VarBool {
        &self.var_recordable
    }

    pub fn recording_var(&self) -> &VarBool {
        &self.var_recording
    }

    pub fn time_var(&self) -> &StreamTime {
        &self.var_time
    }

    pub fn volume_var(&self) -> &Volume {
        &self.var_volume
    }

    pub fn mute_var(&self) -> &VarBool {
        &self.var_mute
    }

    pub fn speed_var(&self) -> &VarText {
        &self.var_speed
    }

    pub fn stream_name_var(&self) -> &VarText {
        &self.var_stream_name
    }

    pub fn stream_uri_var(&self) -> &VarText {
        &self.var_stream_uri
    }

    pub fn stream_bit_rate_var(&self) -> &VarText {
        &self.var_stream_bit_rate
    }

    pub fn stream_sample_rate_var(&self) -> &VarText {
        &self.var_stream_sample_rate
    }

    pub fn stream_art_var(&self) -> &VarString {
        &self.var_stream_art
    }

    pub fn fullscreen_var(&self) -> &VarBool {
        &self.var_fullscreen
    }

    pub fn has_vout_var(&self) -> &VarBool {
        &self.var_has_vout
    }

    pub fn has_audio_var(&self) -> &VarBool {
        &self.var_has_audio
    }

    pub fn dvd_active_var(&self) -> &VarBool {
        &self.var_dvd_active
    }

    pub fn equalizer_var(&self) -> &VarBool {
        &self.var_equalizer
    }

    pub fn equalizer_preamp_var(&self) -> &EqualizerPreamp {
        &self.var_eq_preamp
    }

    pub fn equalizer_bands(&self) -> &EqualizerBands {
        &self.var_eq_bands
    }

    pub fn fsc_window(&self) -> &FscWindowState {
        &self.fsc_window
    }

    pub fn fsc_window_mut(&mut self) -> &mut FscWindowState {
        &mut self.fsc_window
    }

    pub fn set_fullscreen_var(&self, fullscreen: bool) {
        self.var_fullscreen.set(fullscreen);
    }

    pub fn is_vout_used(&self) -> bool {
        self.vout.is_some()
    }

    pub fn raise_all_count(&self) -> u64 {
        self.raise_all_count
    }

    pub fn fsc_show_count(&self) -> u64 {
        self.fsc_show_count
    }

    pub fn fsc_hide_count(&self) -> u64 {
        self.fsc_hide_count
    }

    pub fn registered_callbacks(&self) -> &[RegisteredCallback] {
        &self.callbacks
    }

    /// Returns `(playlist, player, aout, vout)` listener attachment flags.
    pub fn listeners_active(&self) -> (bool, bool, bool, bool) {
        (
            self.playlist_listener_active,
            self.player_listener_active,
            self.player_aout_listener_active,
            self.player_vout_listener_active,
        )
    }

    /// Initializes variables from player & equalizer defaults (`VlcProc::init_variables`).
    pub fn init_variables(&mut self, init: &VlcInitState) {
        self.var_volume.set_volume(init.volume, false);
        self.var_mute.set(init.muted);
        self.var_stopped.set(true);
        self.init_equalizer(init);
    }

    /// Initializes audio equalizer variables and callbacks (`VlcProc::init_equalizer`).
    pub fn init_equalizer(&mut self, init: &VlcInitState) {
        if let Some(aout) = init.aout {
            debug_assert!(self.aout.is_none());
            self.aout = Some(aout);
            self.add_callback("aout", "audio-filter");
            self.add_callback("aout", "equalizer-bands");
            self.add_callback("aout", "equalizer-preamp");
        }

        let has_equalizer = init.audio_filter.contains("equalizer");
        self.var_equalizer.set(has_equalizer);

        if !init.equalizer_bands.is_empty() {
            self.var_eq_bands.set(&init.equalizer_bands);
        }

        self.var_eq_preamp
            .set(EqualizerPreamp::db_to_normalized(init.equalizer_preamp_db));
    }

    /// Releases bound vout/aout callbacks and detaches listeners (mirrors `VlcProc::~VlcProc`).
    pub fn shutdown(&mut self) {
        if self.vout.take().is_some() {
            self.del_callback("vout", "mouse-moved");
        }
        if self.aout.take().is_some() {
            self.del_callback("aout", "audio-filter");
            self.del_callback("aout", "equalizer-bands");
            self.del_callback("aout", "equalizer-preamp");
        }
        self.del_callback("intf", "intf-toggle-fscontrol");
        self.playlist_listener_active = false;
        self.player_listener_active = false;
        self.player_aout_listener_active = false;
        self.player_vout_listener_active = false;
    }

    // --- Playlist callbacks (lines 62-151) ---

    pub fn on_playlist_items_reset(&self) {
        self.async_queue.push(SkinCommand::PlaytreeReset, true);
    }

    pub fn on_playlist_items_added(&self, index: usize, count: usize) {
        for i in 0..count {
            self.async_queue
                .push(SkinCommand::PlaytreeAppend(index + i), false);
        }
    }

    pub fn on_playlist_items_removed(&self, index: usize, count: usize) {
        for i in 0..count {
            self.async_queue
                .push(SkinCommand::PlaytreeDelete(index + i), false);
        }
    }

    pub fn on_playlist_items_updated(&self, index: usize, count: usize) {
        for i in 0..count {
            self.async_queue
                .push(SkinCommand::ItemUpdate(index + i), false);
        }
    }

    pub fn on_playlist_playback_repeat_changed(
        &self,
        repeat: VlcPlaylistPlaybackRepeat,
    ) -> VlcResult<()> {
        self.on_generic_callback("repeat", SkinCallbackValue::Vlc(VlcValue::Int(repeat as i64)))
    }

    pub fn on_playlist_playback_order_changed(
        &self,
        order: VlcPlaylistPlaybackOrder,
    ) -> VlcResult<()> {
        self.on_generic_callback("order", SkinCallbackValue::Vlc(VlcValue::Int(order as i64)))
    }

    pub fn on_playlist_current_index_changed(&self, index: isize) {
        self.async_queue.push(SkinCommand::ItemPlaying(index), false);
    }

    // --- Player callbacks (lines 153-278) ---

    pub fn on_player_current_media_changed(&self, media: Option<VlcMediaItem>) -> VlcResult<()> {
        self.on_generic_callback("current_media", SkinCallbackValue::Media(media))
    }

    pub fn on_player_state_changed(&self, new_state: VlcPlayerState) -> VlcResult<()> {
        self.on_generic_callback(
            "state",
            SkinCallbackValue::Vlc(VlcValue::Int(new_state as i64)),
        )
    }

    pub fn on_player_rate_changed(&self, new_rate: f32) -> VlcResult<()> {
        self.on_generic_callback("rate", SkinCallbackValue::Vlc(VlcValue::Float(new_rate)))
    }

    pub fn on_player_capabilities_changed(&self, _old_caps: i64, new_caps: i64) -> VlcResult<()> {
        self.on_generic_callback("capabilities", SkinCallbackValue::Vlc(VlcValue::Int(new_caps)))
    }

    pub fn on_player_position_changed(&self, time: VlcTick, pos: f64) -> VlcResult<()> {
        let _ = time;
        self.on_generic_callback(
            "position",
            SkinCallbackValue::Vlc(VlcValue::Float(pos as f32)),
        )
    }

    pub fn on_player_track_selection_changed(
        &self,
        unselected_id: Option<u64>,
        selected_track: Option<&VlcPlayerTrack>,
        has_selected_audio_track: bool,
    ) -> VlcResult<()> {
        if let Some(track) = selected_track {
            if track.category == EsCategory::Audio {
                self.on_generic_callback(
                    "audio_es",
                    SkinCallbackValue::Vlc(VlcValue::Bool(true)),
                )?;
                self.on_generic_callback(
                    "bit_rate",
                    SkinCallbackValue::Vlc(VlcValue::Int(track.bitrate)),
                )?;
                self.on_generic_callback(
                    "sample_rate",
                    SkinCallbackValue::Vlc(VlcValue::Int(track.sample_rate)),
                )?;
            }
        } else if unselected_id.is_some() && !has_selected_audio_track {
            self.on_generic_callback(
                "audio_es",
                SkinCallbackValue::Vlc(VlcValue::Bool(false)),
            )?;
            self.on_generic_callback("bit_rate", SkinCallbackValue::Vlc(VlcValue::Int(0)))?;
            self.on_generic_callback("sample_rate", SkinCallbackValue::Vlc(VlcValue::Int(0)))?;
        }
        Ok(())
    }

    pub fn on_player_titles_changed(&self, title_count: Option<usize>) -> VlcResult<()> {
        let Some(count) = title_count else {
            return Ok(());
        };
        let is_dvd = count > 0;
        self.on_generic_callback("isDvd", SkinCallbackValue::Vlc(VlcValue::Bool(is_dvd)))
    }

    pub fn on_player_recording_changed(&self, recording: bool) -> VlcResult<()> {
        self.on_generic_callback(
            "recording",
            SkinCallbackValue::Vlc(VlcValue::Bool(recording)),
        )
    }

    pub fn on_player_vout_changed(
        &self,
        action: VlcPlayerVoutAction,
        vout: Option<VoutHandle>,
    ) -> VlcResult<()> {
        let active = match (vout, action) {
            (Some(handle), VlcPlayerVoutAction::Started) => Some(handle),
            _ => None,
        };
        self.on_generic_callback("vout", SkinCallbackValue::Vout(active))
    }

    pub fn on_player_aout_volume_changed(&self, volume: f32) -> VlcResult<()> {
        self.on_generic_callback("volume", SkinCallbackValue::Vlc(VlcValue::Float(volume)))
    }

    pub fn on_player_aout_mute_changed(&self, mute: bool) -> VlcResult<()> {
        self.on_generic_callback("mute", SkinCallbackValue::Vlc(VlcValue::Bool(mute)))
    }

    // --- VLC object variable callbacks (lines 473-560) ---

    pub fn generic_callback(&self, variable: &str, new_val: SkinCallbackValue) -> VlcResult<()> {
        self.on_generic_callback(variable, new_val)
    }

    pub fn eq_bands_callback(&self, bands_str: &str) {
        self.async_queue
            .push(SkinCommand::SetEqBands(bands_str.to_owned()), false);
    }

    pub fn eq_preamp_callback(&self, preamp_db: f32) {
        self.async_queue.push(
            SkinCommand::SetEqPreamp(EqualizerPreamp::db_to_normalized(preamp_db)),
            false,
        );
    }

    /// Enqueues a variable-change callback command with upstream coalescing flags.
    pub fn on_generic_callback(&self, variable: &str, new_val: SkinCallbackValue) -> VlcResult<()> {
        let remove = match variable {
            "current_media" => false,
            "repeat" => false,
            "order" => false,
            "volume" => true,
            "mute" => false,
            "random" => false,
            "state" => false,
            "rate" => true,
            "capabilities" => true,
            "position" => true,
            "audio_es" => false,
            "bit_rate" => false,
            "sample_rate" => false,
            "isDvd" => false,
            "recording" => true,
            "vout" => false,
            "intf-toggle-fscontrol" => false,
            "mouse-moved" => false,
            "audio-filter" => false,
            _ => return Err(VlcError::NoVar),
        };

        self.async_queue.push(
            SkinCommand::Callback {
                label: variable.to_owned(),
                value: new_val,
            },
            remove,
        );
        Ok(())
    }

    /// Drains and executes all pending commands in `AsyncQueue` on the UI loop thread.
    pub fn flush_queue(&mut self) -> VlcResult<usize> {
        let commands = self.async_queue.drain();
        let count = commands.len();
        for cmd in commands {
            self.process_command(cmd)?;
        }
        Ok(count)
    }

    /// Executes a single queued `SkinCommand`.
    pub fn process_command(&mut self, cmd: SkinCommand) -> VlcResult<()> {
        match cmd {
            SkinCommand::PlaytreeReset => self.var_playtree.on_reset(),
            SkinCommand::PlaytreeAppend(idx) => self.var_playtree.on_append(idx),
            SkinCommand::PlaytreeDelete(idx) => self.var_playtree.on_delete(idx),
            SkinCommand::ItemUpdate(idx) => self.var_playtree.on_update(idx),
            SkinCommand::ItemPlaying(idx) => self.var_playtree.on_playing(idx),
            SkinCommand::SetEqBands(bands) => self.var_eq_bands.set(&bands),
            SkinCommand::SetEqPreamp(norm) => self.var_eq_preamp.set(norm),
            SkinCommand::RaiseAll => self.raise_all_count += 1,
            SkinCommand::ShowFscWindow => {
                self.fsc_window.visible = true;
                self.fsc_show_count += 1;
            }
            SkinCommand::HideFscWindow => {
                self.fsc_window.visible = false;
                self.fsc_hide_count += 1;
            }
            SkinCommand::Callback { label, value } => match label.as_str() {
                "current_media" => self.on_current_media_changed(value),
                "repeat" => self.on_repeat_changed(value),
                "order" => self.on_order_changed(value),
                "volume" => self.on_volume_changed(value),
                "mute" => self.on_mute_changed(value),
                "random" => self.on_random_changed(value),
                "state" => self.on_state_changed(value),
                "rate" => self.on_rate_changed(value),
                "capabilities" => self.on_capabilities_changed(value),
                "position" => self.on_position_changed(value),
                "audio_es" => self.on_audio_es_changed(value),
                "bit_rate" => self.on_bit_rate_changed(value),
                "sample_rate" => self.on_sample_rate_changed(value),
                "isDvd" => self.on_is_dvd_changed(value),
                "recording" => self.on_recording_changed(value),
                "vout" => self.on_vout_changed(value),
                "intf-toggle-fscontrol" => self.on_intf_show_changed(value),
                "mouse-moved" => self.on_mouse_moved_changed(),
                "audio-filter" => self.on_audio_filter_changed(value),
                _ => return Err(VlcError::NoVar),
            },
        }
        Ok(())
    }

    // --- UI-thread callback handlers (lines 564-828) ---

    pub fn on_bit_rate_changed(&self, new_val: SkinCallbackValue) {
        let bitrate = new_val.as_int().unwrap_or(0) / 1000;
        if bitrate != 0 {
            self.var_stream_bit_rate.set_from_int(bitrate);
        } else {
            self.var_stream_bit_rate.set("");
        }
    }

    pub fn on_sample_rate_changed(&self, new_val: SkinCallbackValue) {
        let sample_rate = new_val.as_int().unwrap_or(0) / 1000;
        if sample_rate != 0 {
            self.var_stream_sample_rate.set_from_int(sample_rate);
        } else {
            self.var_stream_sample_rate.set("");
        }
    }

    pub fn on_random_changed(&self, new_val: SkinCallbackValue) {
        if let Some(b) = new_val.as_bool() {
            self.var_random.set(b);
        }
    }

    pub fn on_loop_changed(&self, new_val: SkinCallbackValue) {
        if let Some(b) = new_val.as_bool() {
            self.var_loop.set(b);
        }
    }

    pub fn on_current_media_changed(&self, new_val: SkinCallbackValue) {
        let SkinCallbackValue::Media(Some(item)) = new_val else {
            return;
        };

        self.var_stream_name.set(item.formatted_name.as_str());

        let saved_uri = vlc_uri2path(&item.uri).unwrap_or_else(|| item.uri.clone());
        self.var_stream_uri.set(saved_uri);

        self.var_stream_art.set(item.art_url.as_str());
    }

    pub fn on_repeat_changed(&self, new_val: SkinCallbackValue) {
        let repeat = new_val
            .as_int()
            .and_then(VlcPlaylistPlaybackRepeat::from_i64)
            .unwrap_or(VlcPlaylistPlaybackRepeat::None);

        match repeat {
            VlcPlaylistPlaybackRepeat::All => {
                self.var_repeat.set(false);
                self.var_loop.set(true);
            }
            VlcPlaylistPlaybackRepeat::Current => {
                self.var_loop.set(false);
                self.var_repeat.set(true);
            }
            VlcPlaylistPlaybackRepeat::None => {
                self.var_repeat.set(false);
                self.var_loop.set(false);
            }
        }
    }

    pub fn on_order_changed(&self, new_val: SkinCallbackValue) {
        let order = new_val
            .as_int()
            .and_then(VlcPlaylistPlaybackOrder::from_i64)
            .unwrap_or(VlcPlaylistPlaybackOrder::Normal);
        self.var_random
            .set(order == VlcPlaylistPlaybackOrder::Random);
    }

    pub fn on_volume_changed(&self, new_val: SkinCallbackValue) {
        if let Some(vol) = new_val.as_float() {
            self.var_volume.set_volume(vol, false);
        }
    }

    pub fn on_mute_changed(&self, new_val: SkinCallbackValue) {
        if let Some(mute) = new_val.as_bool() {
            self.var_mute.set(mute);
        }
    }

    pub fn on_recording_changed(&self, new_val: SkinCallbackValue) {
        if let Some(recording) = new_val.as_bool() {
            self.var_recording.set(recording);
        }
    }

    pub fn on_state_changed(&self, new_val: SkinCallbackValue) {
        let state = new_val
            .as_int()
            .and_then(VlcPlayerState::from_i64)
            .unwrap_or(VlcPlayerState::Stopped);

        let stopped = state == VlcPlayerState::Stopped;
        let playing = matches!(
            state,
            VlcPlayerState::Started | VlcPlayerState::Playing | VlcPlayerState::Stopping
        );
        let paused = state == VlcPlayerState::Paused;

        self.var_stopped.set(stopped);
        self.var_playing.set(playing);
        self.var_paused.set(paused);

        if stopped {
            self.reset_input();
        }
    }

    pub fn on_rate_changed(&self, new_val: SkinCallbackValue) {
        if let Some(rate) = new_val.as_float() {
            self.var_speed.set(format_g3(rate));
        }
    }

    pub fn on_capabilities_changed(&self, new_val: SkinCallbackValue) {
        let caps = new_val.as_int().unwrap_or(0);
        self.var_seekable.set((caps & VLC_PLAYER_CAP_SEEK) != 0);
    }

    pub fn on_position_changed(&self, new_val: SkinCallbackValue) {
        if let Some(pos) = new_val.as_float() {
            self.var_time.set(pos, false);
        }
    }

    pub fn on_audio_es_changed(&self, new_val: SkinCallbackValue) {
        if let Some(has_audio) = new_val.as_bool() {
            self.var_has_audio.set(has_audio);
        }
    }

    pub fn on_is_dvd_changed(&self, new_val: SkinCallbackValue) {
        if let Some(is_dvd) = new_val.as_bool() {
            self.var_dvd_active.set(is_dvd);
        }
    }

    pub fn on_vout_changed(&mut self, new_val: SkinCallbackValue) {
        let next_vout = match new_val {
            SkinCallbackValue::Vout(v) => v,
            _ => None,
        };

        self.var_has_vout.set(next_vout.is_some());
        if next_vout.is_none() || next_vout == self.vout {
            return;
        }

        if self.vout.take().is_some() {
            self.del_callback("vout", "mouse-moved");
        }

        self.vout = next_vout;
        self.add_callback("vout", "mouse-moved");
    }

    pub fn on_audio_filter_changed(&self, new_val: SkinCallbackValue) {
        let enabled = new_val
            .as_str()
            .is_some_and(|filters| filters.contains("equalizer"));
        self.var_equalizer.set(enabled);
    }

    pub fn on_intf_show_changed(&self, new_val: SkinCallbackValue) {
        let fullscreen = self.var_fullscreen.get();
        if !fullscreen {
            if new_val.as_bool() == Some(true) {
                self.async_queue.push(SkinCommand::RaiseAll, false);
            }
        } else if self.fsc_window.enabled {
            if !self.fsc_window.visible {
                self.async_queue.push(SkinCommand::ShowFscWindow, false);
            } else {
                self.async_queue.push(SkinCommand::HideFscWindow, false);
            }
        }
    }

    pub fn on_mouse_moved_changed(&mut self) {
        if self.fsc_window.enabled {
            self.fsc_window.on_mouse_moved();
        }
    }

    /// Resets per-input stream variables when playback stops (`VlcProc::reset_input`).
    pub fn reset_input(&self) {
        self.var_seekable.set(false);
        self.var_recordable.set(true);
        self.var_recording.set(false);
        self.var_dvd_active.set(false);
        self.var_has_audio.set(false);
        self.var_has_vout.set(false);

        self.var_time.set(0.0, false);
        self.var_stream_name.set("");
        self.var_stream_uri.set("");
        self.var_stream_art.set("");
        self.var_stream_bit_rate.set("");
        self.var_stream_sample_rate.set("");
    }

    fn add_callback(&mut self, target: &'static str, variable: &'static str) {
        self.callbacks.push(RegisteredCallback { target, variable });
    }

    fn del_callback(&mut self, target: &'static str, variable: &'static str) {
        if let Some(pos) = self
            .callbacks
            .iter()
            .rposition(|cb| cb.target == target && cb.variable == variable)
        {
            self.callbacks.remove(pos);
        }
    }
}

/// Formats a float with 3 significant digits matching C `snprintf(..., "%.3g", val)`.
pub fn format_g3(value: f32) -> String {
    if value.is_nan() {
        return "nan".to_owned();
    }
    if value.is_infinite() {
        return if value.is_sign_negative() {
            "-inf".to_owned()
        } else {
            "inf".to_owned()
        };
    }
    if value == 0.0 {
        return "0".to_owned();
    }

    let neg = value < 0.0;
    let abs = (value as f64).abs();
    let exp = abs.log10().floor() as i32;

    // Round to 3 significant digits.
    let scale = 10f64.powi(2 - exp);
    let mut rounded = (abs * scale).round();
    let mut adj_exp = exp;
    if rounded >= 1000.0 {
        rounded = (rounded / 10.0).round();
        adj_exp += 1;
    }

    let digits_int = rounded as u64;
    let d0 = ((digits_int / 100) % 10) as u8;
    let d1 = ((digits_int / 10) % 10) as u8;
    let d2 = (digits_int % 10) as u8;

    let mut out = String::new();
    if neg {
        out.push('-');
    }

    if !(-4..3).contains(&adj_exp) {
        out.push((b'0' + d0) as char);
        if d1 != 0 || d2 != 0 {
            out.push('.');
            out.push((b'0' + d1) as char);
            if d2 != 0 {
                out.push((b'0' + d2) as char);
            }
        }
        if adj_exp >= 0 {
            out.push_str(&format!("e+{adj_exp:02}"));
        } else {
            out.push_str(&format!("e-{:02}", -adj_exp));
        }
        return out;
    }

    if adj_exp < 0 {
        out.push_str("0.");
        for _ in 0..(-adj_exp - 1) {
            out.push('0');
        }
        out.push((b'0' + d0) as char);
        if d1 != 0 || d2 != 0 {
            out.push((b'0' + d1) as char);
            if d2 != 0 {
                out.push((b'0' + d2) as char);
            }
        }
    } else if adj_exp == 0 {
        out.push((b'0' + d0) as char);
        if d1 != 0 || d2 != 0 {
            out.push('.');
            out.push((b'0' + d1) as char);
            if d2 != 0 {
                out.push((b'0' + d2) as char);
            }
        }
    } else if adj_exp == 1 {
        out.push((b'0' + d0) as char);
        out.push((b'0' + d1) as char);
        if d2 != 0 {
            out.push('.');
            out.push((b'0' + d2) as char);
        }
    } else {
        out.push((b'0' + d0) as char);
        out.push((b'0' + d1) as char);
        out.push((b'0' + d2) as char);
    }

    out
}

/// Converts a `file://` URI into a decoded local path (matching `vlc_uri2path` behavior).
pub fn vlc_uri2path(uri: &str) -> Option<String> {
    let rest = if let Some(prefix) = uri.get(..7) {
        if prefix.eq_ignore_ascii_case("file://") {
            &uri[7..]
        } else {
            return None;
        }
    } else {
        return None;
    };

    let path_part = if rest.starts_with("localhost/") {
        &rest["localhost".len()..]
    } else if rest.starts_with('/') {
        rest
    } else {
        return None;
    };

    let without_query_or_frag = path_part
        .split(['?', '#'])
        .next()
        .unwrap_or(path_part);

    let decoded = percent_decode(without_query_or_frag)?;
    // On Windows-style `file:///C:/...` URIs, strip the leading slash before `<drive>:`.
    let bytes = decoded.as_bytes();
    if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
        Some(decoded[1..].to_owned())
    } else {
        Some(decoded)
    }
}

fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_val(bytes[i + 1])?;
            let lo = hex_val(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variable_registration_aliases_and_initial_state() {
        let init = VlcInitState {
            volume: 0.75,
            muted: true,
            aout: Some(AoutHandle(7)),
            audio_filter: "scaletempo:equalizer".to_owned(),
            equalizer_bands: "0 -10 20 0 0 0 0 0 0 0".to_owned(),
            equalizer_preamp_db: 10.0,
        };
        let proc = VlcProc::new(init);

        assert_eq!(proc.speed_var().get(), "1");
        assert!(proc.stopped_var().get());
        assert!((proc.volume_var().get() - 0.75).abs() < 1e-6);
        assert!(proc.mute_var().get());
        assert!(proc.equalizer_var().get());
        assert!((proc.equalizer_preamp_var().get() - 0.75).abs() < 1e-6);
        assert!(
            (proc.equalizer_bands().get_band(1).unwrap().get() - 0.25).abs() < 1e-6
        );
        assert!(
            (proc.equalizer_bands().get_band(2).unwrap().get() - 1.0).abs() < 1e-6
        );

        // Aliased playlist / playtree variables share underlying storage.
        let Some(SkinVar::Bool(pt_random)) = proc.var_manager().get("playtree.isRandom") else {
            panic!("missing playtree.isRandom");
        };
        assert!(pt_random.shares_storage_with(proc.random_var()));
        assert!(proc.var_manager().get("equalizer.band(9)").is_some());
    }

    #[test]
    fn async_queue_coalesces_high_frequency_callbacks_and_updates_state() {
        let mut proc = VlcProc::default();

        proc.on_player_position_changed(VLC_TICK_0, 0.1).unwrap();
        proc.on_player_position_changed(VLC_TICK_0 + 1000, 0.65)
            .unwrap();
        proc.on_player_rate_changed(1.5).unwrap();
        proc.on_player_capabilities_changed(0, VLC_PLAYER_CAP_SEEK)
            .unwrap();
        proc.on_player_state_changed(VlcPlayerState::Playing)
            .unwrap();
        proc.on_playlist_playback_repeat_changed(VlcPlaylistPlaybackRepeat::All)
            .unwrap();
        proc.on_playlist_playback_order_changed(VlcPlaylistPlaybackOrder::Random)
            .unwrap();

        // Two position updates coalesced into one.
        assert_eq!(proc.async_queue().len(), 6);
        let drained = proc.flush_queue().unwrap();
        assert_eq!(drained, 6);

        assert!((proc.time_var().get() - 0.65).abs() < 1e-6);
        assert_eq!(proc.speed_var().get(), "1.5");
        assert!(proc.seekable_var().get());
        assert!(proc.playing_var().get());
        assert!(!proc.stopped_var().get());
        assert!(!proc.repeat_var().get());
        assert!(proc.loop_var().get());
        assert!(proc.random_var().get());

        // Stopping resets input variables.
        proc.on_player_state_changed(VlcPlayerState::Stopped)
            .unwrap();
        proc.flush_queue().unwrap();
        assert!(proc.stopped_var().get());
        assert!(!proc.playing_var().get());
        assert!(!proc.seekable_var().get());
        assert!(proc.recordable_var().get());
        assert_eq!(proc.time_var().get(), 0.0);
    }

    #[test]
    fn media_uri_track_selection_and_vout_lifecycle() {
        let mut proc = VlcProc::default();

        let item = VlcMediaItem {
            uri: "file:///C:/Media/My%20Track.flac".to_owned(),
            formatted_name: "My Track".to_owned(),
            art_url: "file:///tmp/cover.png".to_owned(),
            meta: VlcMeta::new(),
        };
        proc.on_player_current_media_changed(Some(item)).unwrap();

        let track = VlcPlayerTrack {
            id: 1,
            category: EsCategory::Audio,
            bitrate: 320_000,
            sample_rate: 48_000,
        };
        proc.on_player_track_selection_changed(None, Some(&track), true)
            .unwrap();
        proc.on_player_vout_changed(VlcPlayerVoutAction::Started, Some(VoutHandle(42)))
            .unwrap();
        proc.flush_queue().unwrap();

        assert_eq!(proc.stream_name_var().get(), "My Track");
        assert_eq!(proc.stream_uri_var().get(), "C:/Media/My Track.flac");
        assert_eq!(proc.stream_art_var().get(), "file:///tmp/cover.png");
        assert!(proc.has_audio_var().get());
        assert_eq!(proc.stream_bit_rate_var().get(), "320");
        assert_eq!(proc.stream_sample_rate_var().get(), "48");
        assert!(proc.has_vout_var().get());
        assert!(proc.is_vout_used());

        // Deselecting audio track clears audio metadata.
        proc.on_player_track_selection_changed(Some(1), None, false)
            .unwrap();
        proc.flush_queue().unwrap();
        assert!(!proc.has_audio_var().get());
        assert_eq!(proc.stream_bit_rate_var().get(), "");
        assert_eq!(proc.stream_sample_rate_var().get(), "");

        proc.shutdown();
        assert!(!proc.is_vout_used());
        assert!(proc.registered_callbacks().is_empty());
    }

    #[test]
    fn rate_formatting_and_fullscreen_fsc_commands() {
        assert_eq!(format_g3(1.0), "1");
        assert_eq!(format_g3(1.5), "1.5");
        assert_eq!(format_g3(1.25), "1.25");
        assert_eq!(format_g3(0.3333), "0.333");
        assert_eq!(format_g3(1000.0), "1e+03");
        assert_eq!(format_g3(0.00001), "1e-05");

        let mut proc = VlcProc::default();
        proc.fsc_window_mut().enabled = true;
        proc.set_fullscreen_var(true);

        proc.generic_callback(
            "intf-toggle-fscontrol",
            SkinCallbackValue::Vlc(VlcValue::Bool(true)),
        )
        .unwrap();
        proc.flush_queue().unwrap();
        // Second flush processes ShowFscWindow queued by on_intf_show_changed.
        proc.flush_queue().unwrap();
        assert!(proc.fsc_window().visible);
        assert_eq!(proc.fsc_show_count(), 1);

        proc.generic_callback(
            "intf-toggle-fscontrol",
            SkinCallbackValue::Vlc(VlcValue::Bool(true)),
        )
        .unwrap();
        proc.flush_queue().unwrap();
        proc.flush_queue().unwrap();
        assert!(!proc.fsc_window().visible);
        assert_eq!(proc.fsc_hide_count(), 1);
    }
}
