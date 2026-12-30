//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/vlcproc.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/src/vlcproc.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   compatible with LGPL-2.1-or-later project distribution.
//!
//! This module defines [`VlcProc`], the singleton skins2 bridge that owns and
//! synchronizes skin variables (`playtree`, `time`, `volume`, `speed`, stream
//! metadata, playback state, fullscreen/vout state, equalizer bands/preamp) with
//! VLC playlist, player, vout, and aout events and callback queues.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, OnceLock};

use crate::prelude::{VlcError, VlcResult, VlcValue};

/// Number of equalizer frequency bands (`EqualizerBands::kNbBands`).
pub const EQ_NB_BANDS: usize = 10;

/// Player capability flag for seeking (`VLC_PLAYER_CAP_SEEK`).
pub const VLC_PLAYER_CAP_SEEK: i64 = 1 << 0;

/// Opaque identifier for an interface thread (`intf_thread_t *`).
pub type IntfId = u64;
/// Opaque handle for a video output thread (`vout_thread_t *`).
pub type VoutThreadId = u64;
/// Opaque handle for an audio output instance (`audio_output_t *`).
pub type AudioOutputHandle = u64;

/// Listener registration identifiers corresponding to VLC core listener handles.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PlaylistListenerId(pub u64);

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PlayerListenerId(pub u64);

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PlayerAoutListenerId(pub u64);

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PlayerVoutListenerId(pub u64);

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
    pub fn from_i64(value: i64) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Stopped),
            1 => Ok(Self::Started),
            2 => Ok(Self::Playing),
            3 => Ok(Self::Paused),
            4 => Ok(Self::Stopping),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid vlc_player_state value: {value}"
            ))),
        }
    }
}

/// Playlist playback repeat mode (`enum vlc_playlist_playback_repeat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum PlaylistPlaybackRepeat {
    #[default]
    None = 0,
    Current = 1,
    All = 2,
}

impl PlaylistPlaybackRepeat {
    pub fn from_i64(value: i64) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::None),
            1 => Ok(Self::Current),
            2 => Ok(Self::All),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid vlc_playlist_playback_repeat value: {value}"
            ))),
        }
    }
}

/// Playlist playback order (`enum vlc_playlist_playback_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum PlaylistPlaybackOrder {
    #[default]
    Normal = 0,
    Random = 1,
}

impl PlaylistPlaybackOrder {
    pub fn from_i64(value: i64) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Normal),
            1 => Ok(Self::Random),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid vlc_playlist_playback_order value: {value}"
            ))),
        }
    }
}

/// Boolean skin variable (`VarBool` / `VarBoolImpl`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VarBool {
    value: bool,
}

impl VarBool {
    pub fn new(initial: bool) -> Self {
        Self { value: initial }
    }

    pub fn get(&self) -> bool {
        self.value
    }

    pub fn set(&mut self, value: bool) {
        self.value = value;
    }
}

/// Text skin variable (`VarText`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VarText {
    text: String,
    subst_vars: bool,
}

impl VarText {
    pub fn new(subst_vars: bool) -> Self {
        Self {
            text: String::new(),
            subst_vars,
        }
    }

    pub fn get(&self) -> &str {
        &self.text
    }

    pub fn set(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    pub fn subst_vars(&self) -> bool {
        self.subst_vars
    }
}

/// Plain string skin variable (`VarString`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VarString {
    value: String,
}

impl VarString {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self) -> &str {
        &self.value
    }

    pub fn set(&mut self, value: impl Into<String>) {
        self.value = value.into();
    }
}

/// Normalized `[0.0, 1.0]` percentage variable (`VarPercent`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VarPercent {
    value: f32,
}

impl VarPercent {
    pub fn new(initial: f32) -> Self {
        Self {
            value: clamp_unit(initial),
        }
    }

    pub fn get(&self) -> f32 {
        self.value
    }

    pub fn set(&mut self, value: f32) {
        self.value = clamp_unit(value);
    }
}

/// Stream time/position variable (`StreamTime`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StreamTime {
    position: f32,
    update_vlc: bool,
}

impl StreamTime {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self) -> f32 {
        self.position
    }

    pub fn set(&mut self, position: f32, update_vlc: bool) {
        self.position = clamp_unit(position);
        self.update_vlc = update_vlc;
    }

    pub fn last_update_vlc(&self) -> bool {
        self.update_vlc
    }
}

/// Audio volume variable (`Volume`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Volume {
    volume: f32,
    update_vlc: bool,
}

impl Volume {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self) -> f32 {
        self.volume
    }

    pub fn set_volume(&mut self, volume: f32, update_vlc: bool) {
        self.volume = if volume.is_finite() {
            volume.max(0.0)
        } else {
            0.0
        };
        self.update_vlc = update_vlc;
    }

    pub fn last_update_vlc(&self) -> bool {
        self.update_vlc
    }
}

/// Playtree variable (`Playtree`) with a linked slider position variable.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Playtree {
    position: VarPercent,
    items_count: usize,
    current_index: Option<usize>,
}

impl Playtree {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_position_var(&self) -> &VarPercent {
        &self.position
    }

    pub fn get_position_var_mut(&mut self) -> &mut VarPercent {
        &mut self.position
    }

    pub fn set_items_count(&mut self, count: usize) {
        self.items_count = count;
    }

    pub fn items_count(&self) -> usize {
        self.items_count
    }

    pub fn set_current_index(&mut self, index: Option<usize>) {
        self.current_index = index;
    }

    pub fn current_index(&self) -> Option<usize> {
        self.current_index
    }
}

/// Equalizer preamp variable (`EqualizerPreamp`), normalized from `[-20, +20] dB` to `[0.0, 1.0]`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EqualizerPreamp {
    percent: VarPercent,
    update_vlc: bool,
}

impl EqualizerPreamp {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self) -> f32 {
        self.percent.get()
    }

    pub fn set(&mut self, percentage: f32, update_vlc: bool) {
        self.percent.set(percentage);
        self.update_vlc = update_vlc;
    }

    pub fn set_default_update(&mut self, percentage: f32) {
        self.set(percentage, true);
    }

    pub fn last_update_vlc(&self) -> bool {
        self.update_vlc
    }
}

/// Graphical equalizer band array (`EqualizerBands`).
#[derive(Debug, Clone, PartialEq)]
pub struct EqualizerBands {
    bands: [VarPercent; EQ_NB_BANDS],
    is_updating: bool,
}

impl Default for EqualizerBands {
    fn default() -> Self {
        Self::new()
    }
}

impl EqualizerBands {
    pub const NB_BANDS: usize = EQ_NB_BANDS;

    pub fn new() -> Self {
        Self {
            bands: std::array::from_fn(|_| VarPercent::new(0.5)),
            is_updating: false,
        }
    }

    /// Parse a whitespace-separated equalizer bands string (e.g. `"1 5.2 -3.6 ..."`).
    /// Gain values in `[-20.0, +20.0]` dB are normalized into `[0.0, 1.0]`.
    pub fn set(&mut self, bands: &str) {
        self.is_updating = true;
        for (idx, token) in bands.split_whitespace().take(EQ_NB_BANDS).enumerate() {
            if let Ok(db) = token.parse::<f32>() {
                self.bands[idx].set((db + 20.0) / 40.0);
            }
        }
        self.is_updating = false;
    }

    pub fn get_band(&self, band: usize) -> Option<&VarPercent> {
        self.bands.get(band)
    }

    pub fn get_band_mut(&mut self, band: usize) -> Option<&mut VarPercent> {
        self.bands.get_mut(band)
    }

    pub fn is_updating(&self) -> bool {
        self.is_updating
    }
}

/// Metadata snapshot for `on_current_media_changed`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MediaItemInfo {
    pub name: String,
    pub uri_or_path: String,
    pub art_url: String,
}

/// Initializer values supplied to `VlcProc::init_equalizer` / `VlcProc::init_variables`.
#[derive(Debug, Clone, PartialEq)]
pub struct EqualizerInitConfig {
    pub audio_filters: String,
    pub equalizer_bands: String,
    pub equalizer_preamp_db: f32,
}

impl Default for EqualizerInitConfig {
    fn default() -> Self {
        Self {
            audio_filters: String::new(),
            equalizer_bands: String::new(),
            equalizer_preamp_db: 0.0,
        }
    }
}

/// Asynchronous UI commands queued by `VlcProc` callbacks.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SkinUiCommand {
    RaiseAll,
    ShowFscWindow,
    HideFscWindow,
    MouseMoved,
}

/// Identified callback routes registered in `VlcProc::onGenericCallback`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CallbackKind {
    CurrentMedia,
    Repeat,
    Order,
    Volume,
    Mute,
    Random,
    State,
    Rate,
    Capabilities,
    Position,
    AudioEs,
    BitRate,
    SampleRate,
    IsDvd,
    Recording,
    Vout,
    IntfShow,
    MouseMoved,
    AudioFilter,
}

impl CallbackKind {
    pub fn from_variable_name(name: &str) -> Option<(Self, bool)> {
        match name {
            "current_media" => Some((Self::CurrentMedia, false)),
            "repeat" => Some((Self::Repeat, false)),
            "order" => Some((Self::Order, false)),
            "volume" => Some((Self::Volume, true)),
            "mute" => Some((Self::Mute, false)),
            "random" => Some((Self::Random, false)),
            "state" => Some((Self::State, false)),
            "rate" => Some((Self::Rate, true)),
            "capabilities" => Some((Self::Capabilities, true)),
            "position" => Some((Self::Position, true)),
            "audio_es" => Some((Self::AudioEs, false)),
            "bit_rate" => Some((Self::BitRate, false)),
            "sample_rate" => Some((Self::SampleRate, false)),
            "isDvd" => Some((Self::IsDvd, false)),
            "recording" => Some((Self::Recording, true)),
            "vout" => Some((Self::Vout, false)),
            "intf-toggle-fscontrol" => Some((Self::IntfShow, false)),
            "mouse-moved" => Some((Self::MouseMoved, false)),
            "audio-filter" => Some((Self::AudioFilter, false)),
            _ => None,
        }
    }
}

/// Queued callback invocation mimicking `CmdCallback` in `AsyncQueue`.
#[derive(Debug, Clone, PartialEq)]
pub struct QueuedCallback {
    pub label: String,
    pub kind: CallbackKind,
    pub new_val: VlcValue,
    pub coalesce: bool,
}

/// Singleton object handling VLC internal state and playlist (`VlcProc` in `vlcproc.hpp`).
#[derive(Debug, Clone)]
pub struct VlcProc {
    intf_id: IntfId,

    // Playtree and playback order variables
    m_c_playtree: Playtree,
    m_c_var_random: VarBool,
    m_c_var_loop: VarBool,
    m_c_var_repeat: VarBool,

    // Current position, volume, and playback speed
    m_c_var_time: StreamTime,
    m_c_var_volume: Volume,
    m_c_var_speed: VarText,

    // Current stream properties
    m_c_var_stream_name: VarText,
    m_c_var_stream_uri: VarText,
    m_c_var_stream_bit_rate: VarText,
    m_c_var_stream_sample_rate: VarText,
    m_c_var_stream_art: VarString,

    // Mute state
    m_c_var_mute: VarBool,

    // Input state variables
    m_c_var_playing: VarBool,
    m_c_var_stopped: VarBool,
    m_c_var_paused: VarBool,
    m_c_var_seekable: VarBool,
    m_c_var_recordable: VarBool,
    m_c_var_recording: VarBool,

    // Vout variables
    m_c_var_fullscreen: VarBool,
    m_c_var_has_vout: VarBool,

    // Audio variables
    m_c_var_has_audio: VarBool,

    // Equalizer variables
    m_var_eq_bands: EqualizerBands,
    m_c_var_eq_preamp: EqualizerPreamp,
    m_c_var_equalizer: VarBool,

    // DVD detection
    m_c_var_dvd_active: VarBool,

    // Active output handles
    m_p_vout: Option<VoutThreadId>,
    m_p_aout: Option<AudioOutputHandle>,

    // Listener registration handles
    m_playlist_listener_id: Option<PlaylistListenerId>,
    m_player_listener_id: Option<PlayerListenerId>,
    m_player_aout_listener_id: Option<PlayerAoutListenerId>,
    m_player_vout_listener_id: Option<PlayerVoutListenerId>,

    // Registered variable names matching VarManager registrations in VlcProc ctor
    registered_vars: Vec<String>,

    // Fullscreen controller visibility and asynchronous command queues
    fsc_window_visible: bool,
    pending_callbacks: VecDeque<QueuedCallback>,
    pending_ui_commands: VecDeque<SkinUiCommand>,
}

fn singleton_registry() -> &'static Mutex<HashMap<IntfId, Arc<Mutex<VlcProc>>>> {
    static REGISTRY: OnceLock<Mutex<HashMap<IntfId, Arc<Mutex<VlcProc>>>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

impl Default for VlcProc {
    fn default() -> Self {
        Self::new(0)
    }
}

impl VlcProc {
    /// Construct a new `VlcProc` bound to `intf_id`, registering all skins2 variables.
    pub fn new(intf_id: IntfId) -> Self {
        let mut speed = VarText::new(false);
        speed.set("1");

        let mut registered_vars = vec![
            "playlist.isRandom".to_owned(),
            "playlist.isLoop".to_owned(),
            "playlist.isRepeat".to_owned(),
            "playtree".to_owned(),
            "playtree.slider".to_owned(),
            "playtree.isRandom".to_owned(),
            "playtree.isLoop".to_owned(),
            "vlc.isPlaying".to_owned(),
            "vlc.isStopped".to_owned(),
            "vlc.isPaused".to_owned(),
            "playtree.isRepeat".to_owned(),
            "time".to_owned(),
            "vlc.isSeekable".to_owned(),
            "dvd.isActive".to_owned(),
            "vlc.canRecord".to_owned(),
            "vlc.isRecording".to_owned(),
            "vlc.isFullscreen".to_owned(),
            "vlc.hasVout".to_owned(),
            "vlc.hasAudio".to_owned(),
            "volume".to_owned(),
            "vlc.isMute".to_owned(),
            "equalizer.isEnabled".to_owned(),
            "equalizer.preamp".to_owned(),
            "speed".to_owned(),
            "streamName".to_owned(),
            "streamURI".to_owned(),
            "bitrate".to_owned(),
            "samplerate".to_owned(),
            "streamArt".to_owned(),
        ];
        for i in 0..EQ_NB_BANDS {
            registered_vars.push(format!("equalizer.band({i})"));
        }

        let mut proc = Self {
            intf_id,
            m_c_playtree: Playtree::new(),
            m_c_var_random: VarBool::new(false),
            m_c_var_loop: VarBool::new(false),
            m_c_var_repeat: VarBool::new(false),
            m_c_var_time: StreamTime::new(),
            m_c_var_volume: Volume::new(),
            m_c_var_speed: speed,
            m_c_var_stream_name: VarText::new(false),
            m_c_var_stream_uri: VarText::new(false),
            m_c_var_stream_bit_rate: VarText::new(false),
            m_c_var_stream_sample_rate: VarText::new(false),
            m_c_var_stream_art: VarString::new(),
            m_c_var_mute: VarBool::new(false),
            m_c_var_playing: VarBool::new(false),
            m_c_var_stopped: VarBool::new(true),
            m_c_var_paused: VarBool::new(false),
            m_c_var_seekable: VarBool::new(false),
            m_c_var_recordable: VarBool::new(true),
            m_c_var_recording: VarBool::new(false),
            m_c_var_fullscreen: VarBool::new(false),
            m_c_var_has_vout: VarBool::new(false),
            m_c_var_has_audio: VarBool::new(false),
            m_var_eq_bands: EqualizerBands::new(),
            m_c_var_eq_preamp: EqualizerPreamp::new(),
            m_c_var_equalizer: VarBool::new(false),
            m_c_var_dvd_active: VarBool::new(false),
            m_p_vout: None,
            m_p_aout: None,
            m_playlist_listener_id: Some(PlaylistListenerId(1)),
            m_player_listener_id: Some(PlayerListenerId(1)),
            m_player_aout_listener_id: Some(PlayerAoutListenerId(1)),
            m_player_vout_listener_id: Some(PlayerVoutListenerId(1)),
            registered_vars,
            fsc_window_visible: false,
            pending_callbacks: VecDeque::new(),
            pending_ui_commands: VecDeque::new(),
        };
        proc.init_variables(0.0, false, None, &EqualizerInitConfig::default());
        proc
    }

    /// Get or create the singleton `VlcProc` instance for `intf_id` (`VlcProc::instance`).
    pub fn instance(intf_id: IntfId) -> VlcResult<Arc<Mutex<VlcProc>>> {
        let mut map = singleton_registry()
            .lock()
            .map_err(|_| VlcError::Generic("VlcProc singleton registry lock poisoned".to_owned()))?;
        let entry = map
            .entry(intf_id)
            .or_insert_with(|| Arc::new(Mutex::new(VlcProc::new(intf_id))));
        Ok(Arc::clone(entry))
    }

    /// Destroy the singleton `VlcProc` instance for `intf_id` (`VlcProc::destroy`).
    pub fn destroy(intf_id: IntfId) -> VlcResult<bool> {
        let mut map = singleton_registry()
            .lock()
            .map_err(|_| VlcError::Generic("VlcProc singleton registry lock poisoned".to_owned()))?;
        if let Some(arc) = map.remove(&intf_id) {
            if let Ok(mut guard) = arc.lock() {
                guard.teardown();
            }
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Release active vout/aout/listener handles (matches `~VlcProc`).
    pub fn teardown(&mut self) {
        self.m_p_vout = None;
        self.m_p_aout = None;
        self.m_playlist_listener_id = None;
        self.m_player_listener_id = None;
        self.m_player_aout_listener_id = None;
        self.m_player_vout_listener_id = None;
    }

    pub fn intf_id(&self) -> IntfId {
        self.intf_id
    }

    pub fn registered_variables(&self) -> &[String] {
        &self.registered_vars
    }

    /// Getter for the playtree variable (`getPlaytreeVar`).
    pub fn get_playtree_var(&self) -> &Playtree {
        &self.m_c_playtree
    }

    pub fn get_playtree_var_mut(&mut self) -> &mut Playtree {
        &mut self.m_c_playtree
    }

    /// Getter for the time variable (`getTimeVar`).
    pub fn get_time_var(&self) -> &StreamTime {
        &self.m_c_var_time
    }

    /// Getter for the volume variable (`getVolumeVar`).
    pub fn get_volume_var(&self) -> &Volume {
        &self.m_c_var_volume
    }

    /// Getter for the current playback speed (`getSpeedVar`).
    pub fn get_speed_var(&self) -> &VarText {
        &self.m_c_var_speed
    }

    /// Getter for the stream name variable (`getStreamNameVar`).
    pub fn get_stream_name_var(&self) -> &VarText {
        &self.m_c_var_stream_name
    }

    /// Getter for the stream URI variable (`getStreamURIVar`).
    pub fn get_stream_uri_var(&self) -> &VarText {
        &self.m_c_var_stream_uri
    }

    /// Getter for the stream bitrate variable (`getStreamBitRateVar`).
    pub fn get_stream_bit_rate_var(&self) -> &VarText {
        &self.m_c_var_stream_bit_rate
    }

    /// Getter for the stream sample rate variable (`getStreamSampleRateVar`).
    pub fn get_stream_sample_rate_var(&self) -> &VarText {
        &self.m_c_var_stream_sample_rate
    }

    /// Getter for the stream art URL variable (`getStreamArtVar`).
    pub fn get_stream_art_var(&self) -> &VarString {
        &self.m_c_var_stream_art
    }

    /// Getter for the fullscreen variable (`getFullscreenVar`).
    pub fn get_fullscreen_var(&self) -> &VarBool {
        &self.m_c_var_fullscreen
    }

    /// Setter for the fullscreen variable (`setFullscreenVar`).
    pub fn set_fullscreen_var(&mut self, fullscreen: bool) {
        self.m_c_var_fullscreen.set(fullscreen);
    }

    pub fn get_random_var(&self) -> &VarBool {
        &self.m_c_var_random
    }

    pub fn get_loop_var(&self) -> &VarBool {
        &self.m_c_var_loop
    }

    pub fn get_repeat_var(&self) -> &VarBool {
        &self.m_c_var_repeat
    }

    pub fn get_mute_var(&self) -> &VarBool {
        &self.m_c_var_mute
    }

    pub fn get_playing_var(&self) -> &VarBool {
        &self.m_c_var_playing
    }

    pub fn get_stopped_var(&self) -> &VarBool {
        &self.m_c_var_stopped
    }

    pub fn get_paused_var(&self) -> &VarBool {
        &self.m_c_var_paused
    }

    pub fn get_seekable_var(&self) -> &VarBool {
        &self.m_c_var_seekable
    }

    pub fn get_recordable_var(&self) -> &VarBool {
        &self.m_c_var_recordable
    }

    pub fn get_recording_var(&self) -> &VarBool {
        &self.m_c_var_recording
    }

    pub fn get_has_vout_var(&self) -> &VarBool {
        &self.m_c_var_has_vout
    }

    pub fn get_has_audio_var(&self) -> &VarBool {
        &self.m_c_var_has_audio
    }

    pub fn get_eq_bands(&self) -> &EqualizerBands {
        &self.m_var_eq_bands
    }

    pub fn get_eq_preamp_var(&self) -> &EqualizerPreamp {
        &self.m_c_var_eq_preamp
    }

    pub fn get_equalizer_var(&self) -> &VarBool {
        &self.m_c_var_equalizer
    }

    pub fn get_dvd_active_var(&self) -> &VarBool {
        &self.m_c_var_dvd_active
    }

    /// Indicate whether the embedded video output is currently used (`isVoutUsed`).
    pub fn is_vout_used(&self) -> bool {
        self.m_p_vout.is_some()
    }

    pub fn active_aout(&self) -> Option<AudioOutputHandle> {
        self.m_p_aout
    }

    pub fn set_fsc_window_visible(&mut self, visible: bool) {
        self.fsc_window_visible = visible;
    }

    pub fn is_fsc_window_visible(&self) -> bool {
        self.fsc_window_visible
    }

    pub fn drain_ui_commands(&mut self) -> Vec<SkinUiCommand> {
        self.pending_ui_commands.drain(..).collect()
    }

    pub fn pending_callback_count(&self) -> usize {
        self.pending_callbacks.len()
    }

    /// Initialize equalizer state from an audio output handle and equalizer configuration.
    pub fn init_equalizer(
        &mut self,
        aout: Option<AudioOutputHandle>,
        config: &EqualizerInitConfig,
    ) {
        if let Some(handle) = aout {
            self.m_p_aout = Some(handle);
        }

        let has_equalizer = config.audio_filters.contains("equalizer");
        self.m_c_var_equalizer.set(has_equalizer);

        if !config.equalizer_bands.is_empty() {
            self.m_var_eq_bands.set(&config.equalizer_bands);
        }

        self.m_c_var_eq_preamp
            .set_default_update((config.equalizer_preamp_db + 20.0) / 40.0);
    }

    /// Initialize variables referring to libvlc and playlist objects (`init_variables`).
    pub fn init_variables(
        &mut self,
        volume: f32,
        mute: bool,
        aout: Option<AudioOutputHandle>,
        eq_config: &EqualizerInitConfig,
    ) {
        self.m_c_var_volume.set_volume(volume, false);
        self.m_c_var_mute.set(mute);
        self.m_c_var_stopped.set(true);
        self.init_equalizer(aout, eq_config);
    }

    /// Reset input-scoped variables when playback stops (`reset_input`).
    pub fn reset_input(&mut self) {
        self.m_c_var_seekable.set(false);
        self.m_c_var_recordable.set(true);
        self.m_c_var_recording.set(false);
        self.m_c_var_dvd_active.set(false);
        self.m_c_var_has_audio.set(false);
        self.m_c_var_has_vout.set(false);

        self.m_c_var_time.set(0.0, false);
        self.m_c_var_stream_name.set("");
        self.m_c_var_stream_uri.set("");
        self.m_c_var_stream_art.set("");
        self.m_c_var_stream_bit_rate.set("");
        self.m_c_var_stream_sample_rate.set("");
    }

    pub fn on_intf_event_changed(&mut self, new_val: &VlcValue) {
        if let VlcValue::Bool(show) = new_val {
            self.on_intf_show_changed(&VlcValue::Bool(*show));
        }
    }

    pub fn on_bit_rate_changed(&mut self, new_val: &VlcValue) {
        if let VlcValue::Int(bits_per_sec) = new_val {
            let bitrate_kbps = *bits_per_sec / 1000;
            if bitrate_kbps != 0 {
                self.m_c_var_stream_bit_rate.set(bitrate_kbps.to_string());
            } else {
                self.m_c_var_stream_bit_rate.set("");
            }
        }
    }

    pub fn on_sample_rate_changed(&mut self, new_val: &VlcValue) {
        if let VlcValue::Int(hz) = new_val {
            let sample_rate_khz = *hz / 1000;
            if sample_rate_khz != 0 {
                self.m_c_var_stream_sample_rate
                    .set(sample_rate_khz.to_string());
            } else {
                self.m_c_var_stream_sample_rate.set("");
            }
        }
    }

    pub fn on_current_media_changed(&mut self, new_val: &VlcValue) {
        if let VlcValue::String(uri) = new_val {
            self.m_c_var_stream_uri.set(uri.as_str());
        }
    }

    /// Update current media name, URI/path, and artwork URL from resolved `MediaItemInfo`.
    pub fn on_current_media_item_changed(&mut self, item: Option<&MediaItemInfo>) {
        if let Some(info) = item {
            self.m_c_var_stream_name.set(info.name.as_str());
            self.m_c_var_stream_uri.set(info.uri_or_path.as_str());
            self.m_c_var_stream_art.set(info.art_url.as_str());
        }
    }

    pub fn on_random_changed(&mut self, new_val: &VlcValue) {
        if let VlcValue::Bool(random) = new_val {
            self.m_c_var_random.set(*random);
        }
    }

    pub fn on_loop_changed(&mut self, new_val: &VlcValue) {
        if let VlcValue::Bool(loop_mode) = new_val {
            self.m_c_var_loop.set(*loop_mode);
        }
    }

    pub fn on_repeat_changed(&mut self, new_val: &VlcValue) {
        if let VlcValue::Int(raw) = new_val {
            if let Ok(repeat) = PlaylistPlaybackRepeat::from_i64(*raw) {
                match repeat {
                    PlaylistPlaybackRepeat::All => {
                        self.m_c_var_repeat.set(false);
                        self.m_c_var_loop.set(true);
                    }
                    PlaylistPlaybackRepeat::Current => {
                        self.m_c_var_loop.set(false);
                        self.m_c_var_repeat.set(true);
                    }
                    PlaylistPlaybackRepeat::None => {
                        self.m_c_var_repeat.set(false);
                        self.m_c_var_loop.set(false);
                    }
                }
            }
        }
    }

    pub fn on_order_changed(&mut self, new_val: &VlcValue) {
        if let VlcValue::Int(raw) = new_val {
            if let Ok(order) = PlaylistPlaybackOrder::from_i64(*raw) {
                self.m_c_var_random
                    .set(order == PlaylistPlaybackOrder::Random);
            }
        }
    }

    pub fn on_volume_changed(&mut self, new_val: &VlcValue) {
        if let VlcValue::Float(vol) = new_val {
            self.m_c_var_volume.set_volume(*vol, false);
        }
    }

    pub fn on_mute_changed(&mut self, new_val: &VlcValue) {
        if let VlcValue::Bool(mute) = new_val {
            self.m_c_var_mute.set(*mute);
        }
    }

    pub fn on_state_changed(&mut self, new_val: &VlcValue) {
        if let VlcValue::Int(raw) = new_val {
            if let Ok(state) = VlcPlayerState::from_i64(*raw) {
                let stopped = state == VlcPlayerState::Stopped;
                let playing = matches!(
                    state,
                    VlcPlayerState::Started | VlcPlayerState::Playing | VlcPlayerState::Stopping
                );
                let paused = state == VlcPlayerState::Paused;

                self.m_c_var_stopped.set(stopped);
                self.m_c_var_playing.set(playing);
                self.m_c_var_paused.set(paused);

                if stopped {
                    self.reset_input();
                }
            }
        }
    }

    pub fn on_rate_changed(&mut self, new_val: &VlcValue) {
        if let VlcValue::Float(rate) = new_val {
            if let Some(formatted) = format_g3(*rate) {
                self.m_c_var_speed.set(formatted);
            }
        }
    }

    pub fn on_capabilities_changed(&mut self, new_val: &VlcValue) {
        if let VlcValue::Int(caps) = new_val {
            self.m_c_var_seekable
                .set((*caps & VLC_PLAYER_CAP_SEEK) != 0);
        }
    }

    pub fn on_position_changed(&mut self, new_val: &VlcValue) {
        if let VlcValue::Float(pos) = new_val {
            self.m_c_var_time.set(*pos, false);
        }
    }

    pub fn on_audio_es_changed(&mut self, new_val: &VlcValue) {
        if let VlcValue::Bool(has_audio) = new_val {
            self.m_c_var_has_audio.set(*has_audio);
        }
    }

    pub fn on_is_dvd_changed(&mut self, new_val: &VlcValue) {
        if let VlcValue::Bool(is_dvd) = new_val {
            self.m_c_var_dvd_active.set(*is_dvd);
        }
    }

    pub fn on_recording_changed(&mut self, new_val: &VlcValue) {
        if let VlcValue::Bool(recording) = new_val {
            self.m_c_var_recording.set(*recording);
        }
    }

    pub fn on_vout_changed(&mut self, new_val: &VlcValue) {
        let vout = match new_val {
            VlcValue::Int(id) if *id > 0 => Some(*id as VoutThreadId),
            VlcValue::Void | VlcValue::Int(_) | VlcValue::Bool(false) => None,
            VlcValue::Bool(true) => self.m_p_vout.or(Some(1)),
            _ => None,
        };
        self.on_vout_handle_changed(vout);
    }

    /// Typed vout change handler tracking active `vout_thread_t` handle.
    pub fn on_vout_handle_changed(&mut self, vout: Option<VoutThreadId>) {
        self.m_c_var_has_vout.set(vout.is_some());
        if vout.is_none() || vout == self.m_p_vout {
            if vout.is_none() {
                self.m_p_vout = None;
            }
            return;
        }
        self.m_p_vout = vout;
    }

    pub fn on_audio_filter_changed(&mut self, new_val: &VlcValue) {
        let has_eq = match new_val {
            VlcValue::String(filters) => filters.contains("equalizer"),
            _ => false,
        };
        self.m_c_var_equalizer.set(has_eq);
    }

    pub fn on_intf_show_changed(&mut self, new_val: &VlcValue) {
        let b_fullscreen = self.m_c_var_fullscreen.get();
        if !b_fullscreen {
            if matches!(new_val, VlcValue::Bool(true)) {
                self.pending_ui_commands.push_back(SkinUiCommand::RaiseAll);
            }
        } else if self.fsc_window_visible {
            self.fsc_window_visible = false;
            self.pending_ui_commands
                .push_back(SkinUiCommand::HideFscWindow);
        } else {
            self.fsc_window_visible = true;
            self.pending_ui_commands
                .push_back(SkinUiCommand::ShowFscWindow);
        }
    }

    pub fn on_mouse_moved_changed(&mut self, _new_val: &VlcValue) {
        self.pending_ui_commands
            .push_back(SkinUiCommand::MouseMoved);
    }

    /// Variable callback adapter (`VlcProc::genericCallback`).
    pub fn generic_callback(
        &mut self,
        variable: &str,
        _old_val: &VlcValue,
        new_val: VlcValue,
    ) -> VlcResult<()> {
        self.on_generic_callback(variable, new_val)
    }

    /// Equalizer bands callback (`VlcProc::EqBandsCallback`).
    pub fn eq_bands_callback(
        &mut self,
        _variable: &str,
        _old_val: &VlcValue,
        new_val: &VlcValue,
    ) -> VlcResult<()> {
        match new_val {
            VlcValue::String(bands) => {
                self.m_var_eq_bands.set(bands);
                Ok(())
            }
            _ => Err(VlcError::BadVar),
        }
    }

    /// Equalizer preamp callback (`VlcProc::EqPreampCallback`).
    pub fn eq_preamp_callback(
        &mut self,
        _variable: &str,
        _old_val: &VlcValue,
        new_val: &VlcValue,
    ) -> VlcResult<()> {
        match new_val {
            VlcValue::Float(db) => {
                self.m_c_var_eq_preamp.set((*db + 20.0) / 40.0, true);
                Ok(())
            }
            _ => Err(VlcError::BadVar),
        }
    }

    /// Queue a VLC callback command (`VlcProc::onGenericCallback`), coalescing when `remove` is set.
    pub fn on_generic_callback(&mut self, variable: &str, new_val: VlcValue) -> VlcResult<()> {
        let (kind, coalesce) = CallbackKind::from_variable_name(variable)
            .ok_or_else(|| VlcError::NoVar)?;

        if coalesce {
            self.pending_callbacks.retain(|entry| entry.label != variable);
        }
        self.pending_callbacks.push_back(QueuedCallback {
            label: variable.to_owned(),
            kind,
            new_val,
            coalesce,
        });
        Ok(())
    }

    /// Execute all queued callbacks in FIFO order.
    pub fn flush_pending_callbacks(&mut self) -> usize {
        let mut count = 0;
        while let Some(item) = self.pending_callbacks.pop_front() {
            match item.kind {
                CallbackKind::CurrentMedia => self.on_current_media_changed(&item.new_val),
                CallbackKind::Repeat => self.on_repeat_changed(&item.new_val),
                CallbackKind::Order => self.on_order_changed(&item.new_val),
                CallbackKind::Volume => self.on_volume_changed(&item.new_val),
                CallbackKind::Mute => self.on_mute_changed(&item.new_val),
                CallbackKind::Random => self.on_random_changed(&item.new_val),
                CallbackKind::State => self.on_state_changed(&item.new_val),
                CallbackKind::Rate => self.on_rate_changed(&item.new_val),
                CallbackKind::Capabilities => self.on_capabilities_changed(&item.new_val),
                CallbackKind::Position => self.on_position_changed(&item.new_val),
                CallbackKind::AudioEs => self.on_audio_es_changed(&item.new_val),
                CallbackKind::BitRate => self.on_bit_rate_changed(&item.new_val),
                CallbackKind::SampleRate => self.on_sample_rate_changed(&item.new_val),
                CallbackKind::IsDvd => self.on_is_dvd_changed(&item.new_val),
                CallbackKind::Recording => self.on_recording_changed(&item.new_val),
                CallbackKind::Vout => self.on_vout_changed(&item.new_val),
                CallbackKind::IntfShow => self.on_intf_show_changed(&item.new_val),
                CallbackKind::MouseMoved => self.on_mouse_moved_changed(&item.new_val),
                CallbackKind::AudioFilter => self.on_audio_filter_changed(&item.new_val),
            }
            count += 1;
        }
        count
    }
}

fn clamp_unit(v: f32) -> f32 {
    if !v.is_finite() {
        0.0
    } else {
        v.clamp(0.0, 1.0)
    }
}

/// Format a floating-point rate roughly matching C `%.3g`.
fn format_g3(value: f32) -> Option<String> {
    if !value.is_finite() {
        return None;
    }
    if value == 0.0 {
        return Some("0".to_owned());
    }
    let abs = value.abs();
    let s = if !(1e-4..1e3).contains(&abs) {
        format!("{value:.2e}")
    } else {
        let log10 = abs.log10().floor() as i32;
        let decimals = (2 - log10).max(0) as usize;
        let raw = format!("{value:.decimals$}");
        if raw.contains('.') {
            raw.trim_end_matches('0').trim_end_matches('.').to_owned()
        } else {
            raw
        }
    };
    Some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initializes_registered_variables_and_defaults() {
        let proc = VlcProc::new(101);
        assert_eq!(proc.get_speed_var().get(), "1");
        assert!(proc.get_stopped_var().get());
        assert!(!proc.get_playing_var().get());
        assert!(!proc.get_paused_var().get());
        assert!(proc.get_recordable_var().get());
        assert!(!proc.is_vout_used());
        assert!(proc.registered_variables().contains(&"playtree.slider".to_owned()));
        assert!(proc.registered_variables().contains(&"equalizer.band(9)".to_owned()));
        assert_eq!(EQ_NB_BANDS, 10);
    }

    #[test]
    fn playback_state_repeat_order_and_reset_input() {
        let mut proc = VlcProc::new(102);

        proc.on_state_changed(&VlcValue::Int(VlcPlayerState::Playing as i64));
        assert!(proc.get_playing_var().get());
        assert!(!proc.get_stopped_var().get());
        assert!(!proc.get_paused_var().get());

        proc.on_bit_rate_changed(&VlcValue::Int(192_000));
        proc.on_sample_rate_changed(&VlcValue::Int(48_000));
        proc.on_rate_changed(&VlcValue::Float(1.5));
        proc.on_capabilities_changed(&VlcValue::Int(VLC_PLAYER_CAP_SEEK));
        proc.on_vout_changed(&VlcValue::Int(42));
        assert_eq!(proc.get_stream_bit_rate_var().get(), "192");
        assert_eq!(proc.get_stream_sample_rate_var().get(), "48");
        assert_eq!(proc.get_speed_var().get(), "1.5");
        assert!(proc.get_seekable_var().get());
        assert!(proc.is_vout_used());
        assert!(proc.get_has_vout_var().get());

        proc.on_repeat_changed(&VlcValue::Int(PlaylistPlaybackRepeat::All as i64));
        assert!(!proc.get_repeat_var().get());
        assert!(proc.get_loop_var().get());

        proc.on_order_changed(&VlcValue::Int(PlaylistPlaybackOrder::Random as i64));
        assert!(proc.get_random_var().get());

        proc.on_state_changed(&VlcValue::Int(VlcPlayerState::Stopped as i64));
        assert!(proc.get_stopped_var().get());
        assert!(!proc.get_playing_var().get());
        assert!(!proc.get_seekable_var().get());
        assert_eq!(proc.get_stream_bit_rate_var().get(), "");
        assert_eq!(proc.get_stream_sample_rate_var().get(), "");
    }

    #[test]
    fn generic_callback_coalesces_and_flushes_and_handles_equalizer() {
        let mut proc = VlcProc::new(103);

        proc.on_generic_callback("position", VlcValue::Float(0.25))
            .expect("position callback");
        proc.on_generic_callback("position", VlcValue::Float(0.75))
            .expect("coalesced position callback");
        proc.on_generic_callback("mute", VlcValue::Bool(true))
            .expect("mute callback");

        assert_eq!(proc.pending_callback_count(), 2);
        let flushed = proc.flush_pending_callbacks();
        assert_eq!(flushed, 2);
        assert!((proc.get_time_var().get() - 0.75).abs() < 1e-6);
        assert!(proc.get_mute_var().get());

        proc.eq_bands_callback(
            "equalizer-bands",
            &VlcValue::Void,
            &VlcValue::String("0 20 -20".to_owned()),
        )
        .expect("eq bands");
        assert!((proc.get_eq_bands().get_band(0).unwrap().get() - 0.5).abs() < 1e-6);
        assert!((proc.get_eq_bands().get_band(1).unwrap().get() - 1.0).abs() < 1e-6);
        assert!((proc.get_eq_bands().get_band(2).unwrap().get() - 0.0).abs() < 1e-6);

        proc.eq_preamp_callback("equalizer-preamp", &VlcValue::Void, &VlcValue::Float(10.0))
            .expect("eq preamp");
        assert!((proc.get_eq_preamp_var().get() - 0.75).abs() < 1e-6);

        assert_eq!(
            proc.on_generic_callback("unknown-var", VlcValue::Void),
            Err(VlcError::NoVar)
        );
    }

    #[test]
    fn singleton_lifecycle_and_fullscreen_fsc_commands() {
        let id = 999_001;
        let inst = VlcProc::instance(id).expect("create singleton");
        {
            let mut guard = inst.lock().expect("lock singleton");
            guard.on_intf_show_changed(&VlcValue::Bool(true));
            assert_eq!(guard.drain_ui_commands(), vec![SkinUiCommand::RaiseAll]);

            guard.set_fullscreen_var(true);
            guard.on_intf_show_changed(&VlcValue::Bool(true));
            guard.on_intf_show_changed(&VlcValue::Bool(true));
            assert_eq!(
                guard.drain_ui_commands(),
                vec![SkinUiCommand::ShowFscWindow, SkinUiCommand::HideFscWindow]
            );
        }
        assert!(VlcProc::destroy(id).expect("destroy singleton"));
        assert!(!VlcProc::destroy(id).expect("second destroy returns false"));
    }
}
