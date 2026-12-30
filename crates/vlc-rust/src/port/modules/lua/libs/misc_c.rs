//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/misc.c`
//! (`vlc.misc` — Generic Lua <-> VLC miscellaneous utilities, lifecycle, timing, and actions).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` — `modules/lua/libs/misc.c` (and `modules/lua/libs/misc.h`)
//! - Copyright (C) 2007-2008 the VideoLAN team
//! - Authors: Antoine Cellerier <dionoea at videolan tod org>,
//!            Pierre d'Herbemont <pdherbemont # videolan.org>,
//!            Rémi Duraffort <ivoire # videolan tod org>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing)

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Upstream VLC version banner (`VERSION_MESSAGE` from `configure.ac` / `meson.build`).
pub const VERSION_MESSAGE: &str = "4.0.0-dev Otto Chriek";

/// Upstream VLC copyright years (`COPYRIGHT_YEARS`).
pub const COPYRIGHT_YEARS: &str = "1996-2026";

/// Upstream VLC copyright notice (`COPYRIGHT_MESSAGE` from `configure.ac` / `meson.build`).
pub const COPYRIGHT_MESSAGE: &str = "Copyright © 1996-2026 the VideoLAN team";

/// Upstream VLC license disclaimer (`LICENSE_MSG` from `include/vlc_common.h`).
pub const LICENSE_MSG: &str = "This program comes with NO WARRANTY, to the extent permitted by \
law.\nYou may redistribute it under the terms of the GNU General \
Public License;\nsee the file named COPYING for details.\n\
Written by the VideoLAN team; see the AUTHORS file.\n";

/// Standard VLC return codes (`include/vlc_common.h`).
pub const VLC_SUCCESS: i32 = 0;
pub const VLC_EGENERIC: i32 = i32::MIN;
pub const VLC_ENOENT: i32 = -2;
pub const VLC_ENOMEM: i32 = -12;
pub const VLC_EACCES: i32 = -13;
pub const VLC_EINVAL: i32 = -22;
pub const VLC_ENOTSUP: i32 = -95;
pub const VLC_ETIMEOUT: i32 = -110;

/// Registry sentinel ID used by `vlclua_set_this` / `vlclua_get_this`
/// (mirrors passing function pointer `(void *)vlclua_set_this` in C).
pub const VLCLUA_THIS_OBJECT_ID: u64 = 0x766c_635f_7468_6973; // "vlc_this"

/// Registry sentinel ID used for the internal playlist/player association
/// (`vlclua_get_playlist_internal` / `vlclua_get_player_internal`).
pub const VLCLUA_PLAYLIST_OBJECT_ID: u64 = 0x766c_635f_706c_6179; // "vlc_play"

/// Action identifiers (`vlc_action_id_t` from `include/vlc_actions.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(u32)]
pub enum VlcActionId {
    None = 0,
    Quit,
    IntfToggleFsc,
    IntfHide,
    IntfBoss,
    IntfPopupMenu,
    PlayClear,
    Prev,
    Next,
    Loop,
    Random,
    SetBookmark1,
    SetBookmark2,
    SetBookmark3,
    SetBookmark4,
    SetBookmark5,
    SetBookmark6,
    SetBookmark7,
    SetBookmark8,
    SetBookmark9,
    SetBookmark10,
    PlayBookmark1,
    PlayBookmark2,
    PlayBookmark3,
    PlayBookmark4,
    PlayBookmark5,
    PlayBookmark6,
    PlayBookmark7,
    PlayBookmark8,
    PlayBookmark9,
    PlayBookmark10,
    PlayPause,
    Play,
    Pause,
    Stop,
    FrameNext,
    FramePrevious,
    JumpBackwardExtrashort,
    JumpForwardExtrashort,
    JumpBackwardShort,
    JumpForwardShort,
    JumpBackwardMedium,
    JumpForwardMedium,
    JumpBackwardLong,
    JumpForwardLong,
    Position,
    ProgramSidPrev,
    ProgramSidNext,
    TitlePrev,
    TitleNext,
    ChapterPrev,
    ChapterNext,
    DiscMenu,
    AudioTrack,
    SubtitleReverseTrack,
    SubtitleTrack,
    AudiodelayDown,
    AudiodelayUp,
    SubdelayDown,
    SubdelayUp,
    SubtitleToggle,
    SubtitleControlSecondary,
    SubsyncMarkaudio,
    SubsyncMarksub,
    SubsyncApply,
    SubsyncReset,
    SubposDown,
    SubposUp,
    SubtitleTextScaleNormal,
    SubtitleTextScaleDown,
    SubtitleTextScaleUp,
    RateNormal,
    RateSlower,
    RateFaster,
    RateSlowerFine,
    RateFasterFine,
    NavActivate,
    NavUp,
    NavDown,
    NavLeft,
    NavRight,
    Record,
    ViewpointFovIn,
    ViewpointFovOut,
    ViewpointRollClock,
    ViewpointRollAnticlock,
    VolDown,
    VolUp,
    VolMute,
    AudiodeviceCycle,
    ToggleFullscreen,
    LeaveFullscreen,
    Snapshot,
    Wallpaper,
    AspectRatio,
    Crop,
    CropTop,
    UncropTop,
    CropLeft,
    UncropLeft,
    CropBottom,
    UncropBottom,
    CropRight,
    UncropRight,
    Deinterlace,
    DeinterlaceMode,
    ToggleAutoscale,
    ScaleUp,
    ScaleDown,
    Zoom,
    Unzoom,
    ZoomQuarter,
    ZoomHalf,
    ZoomOriginal,
    ZoomDouble,
    ComboVolFovDown,
    ComboVolFovUp,
    ProjectionToggle,
}

/// Sorted mapping table `s_names2actions` from `src/misc/actions.c`.
/// Entries MUST remain sorted in strict ASCII lexicographical order for binary search.
pub const S_NAMES_TO_ACTIONS: &[(&str, VlcActionId)] = &[
    ("aspect-ratio", VlcActionId::AspectRatio),
    ("audio-track", VlcActionId::AudioTrack),
    ("audiodelay-down", VlcActionId::AudiodelayDown),
    ("audiodelay-up", VlcActionId::AudiodelayUp),
    ("audiodevice-cycle", VlcActionId::AudiodeviceCycle),
    ("chapter-next", VlcActionId::ChapterNext),
    ("chapter-prev", VlcActionId::ChapterPrev),
    ("clear-playlist", VlcActionId::PlayClear),
    ("crop", VlcActionId::Crop),
    ("crop-bottom", VlcActionId::CropBottom),
    ("crop-left", VlcActionId::CropLeft),
    ("crop-right", VlcActionId::CropRight),
    ("crop-top", VlcActionId::CropTop),
    ("decr-scalefactor", VlcActionId::ScaleDown),
    ("deinterlace", VlcActionId::Deinterlace),
    ("deinterlace-mode", VlcActionId::DeinterlaceMode),
    ("disc-menu", VlcActionId::DiscMenu),
    ("faster", VlcActionId::RateFaster),
    ("frame-next", VlcActionId::FrameNext),
    ("frame-previous", VlcActionId::FramePrevious),
    ("incr-scalefactor", VlcActionId::ScaleUp),
    ("intf-boss", VlcActionId::IntfBoss),
    ("intf-popup-menu", VlcActionId::IntfPopupMenu),
    ("intf-show", VlcActionId::IntfToggleFsc),
    ("jump+extrashort", VlcActionId::JumpForwardExtrashort),
    ("jump+long", VlcActionId::JumpForwardLong),
    ("jump+medium", VlcActionId::JumpForwardMedium),
    ("jump+short", VlcActionId::JumpForwardShort),
    ("jump-extrashort", VlcActionId::JumpBackwardExtrashort),
    ("jump-long", VlcActionId::JumpBackwardLong),
    ("jump-medium", VlcActionId::JumpBackwardMedium),
    ("jump-short", VlcActionId::JumpBackwardShort),
    ("leave-fullscreen", VlcActionId::LeaveFullscreen),
    ("loop", VlcActionId::Loop),
    ("nav-activate", VlcActionId::NavActivate),
    ("nav-down", VlcActionId::NavDown),
    ("nav-left", VlcActionId::NavLeft),
    ("nav-right", VlcActionId::NavRight),
    ("nav-up", VlcActionId::NavUp),
    ("next", VlcActionId::Next),
    ("pause", VlcActionId::Pause),
    ("play", VlcActionId::Play),
    ("play-bookmark1", VlcActionId::PlayBookmark1),
    ("play-bookmark10", VlcActionId::PlayBookmark10),
    ("play-bookmark2", VlcActionId::PlayBookmark2),
    ("play-bookmark3", VlcActionId::PlayBookmark3),
    ("play-bookmark4", VlcActionId::PlayBookmark4),
    ("play-bookmark5", VlcActionId::PlayBookmark5),
    ("play-bookmark6", VlcActionId::PlayBookmark6),
    ("play-bookmark7", VlcActionId::PlayBookmark7),
    ("play-bookmark8", VlcActionId::PlayBookmark8),
    ("play-bookmark9", VlcActionId::PlayBookmark9),
    ("play-pause", VlcActionId::PlayPause),
    ("position", VlcActionId::Position),
    ("prev", VlcActionId::Prev),
    ("program-sid-next", VlcActionId::ProgramSidNext),
    ("program-sid-prev", VlcActionId::ProgramSidPrev),
    ("projection-toggle", VlcActionId::ProjectionToggle),
    ("quit", VlcActionId::Quit),
    ("random", VlcActionId::Random),
    ("rate-faster-fine", VlcActionId::RateFasterFine),
    ("rate-normal", VlcActionId::RateNormal),
    ("rate-slower-fine", VlcActionId::RateSlowerFine),
    ("record", VlcActionId::Record),
    ("set-bookmark1", VlcActionId::SetBookmark1),
    ("set-bookmark10", VlcActionId::SetBookmark10),
    ("set-bookmark2", VlcActionId::SetBookmark2),
    ("set-bookmark3", VlcActionId::SetBookmark3),
    ("set-bookmark4", VlcActionId::SetBookmark4),
    ("set-bookmark5", VlcActionId::SetBookmark5),
    ("set-bookmark6", VlcActionId::SetBookmark6),
    ("set-bookmark7", VlcActionId::SetBookmark7),
    ("set-bookmark8", VlcActionId::SetBookmark8),
    ("set-bookmark9", VlcActionId::SetBookmark9),
    ("slower", VlcActionId::RateSlower),
    ("snapshot", VlcActionId::Snapshot),
    ("stop", VlcActionId::Stop),
    ("subdelay-down", VlcActionId::SubdelayDown),
    ("subdelay-up", VlcActionId::SubdelayUp),
    ("subpos-down", VlcActionId::SubposDown),
    ("subpos-up", VlcActionId::SubposUp),
    ("subsync-apply", VlcActionId::SubsyncApply),
    ("subsync-markaudio", VlcActionId::SubsyncMarkaudio),
    ("subsync-marksub", VlcActionId::SubsyncMarksub),
    ("subsync-reset", VlcActionId::SubsyncReset),
    ("subtitle-control-secondary", VlcActionId::SubtitleControlSecondary),
    ("subtitle-revtrack", VlcActionId::SubtitleReverseTrack),
    ("subtitle-text-scale-down", VlcActionId::SubtitleTextScaleDown),
    ("subtitle-text-scale-normal", VlcActionId::SubtitleTextScaleNormal),
    ("subtitle-text-scale-up", VlcActionId::SubtitleTextScaleUp),
    ("subtitle-toggle", VlcActionId::SubtitleToggle),
    ("subtitle-track", VlcActionId::SubtitleTrack),
    ("title-next", VlcActionId::TitleNext),
    ("title-prev", VlcActionId::TitlePrev),
    ("toggle-autoscale", VlcActionId::ToggleAutoscale),
    ("toggle-fullscreen", VlcActionId::ToggleFullscreen),
    ("uncrop-bottom", VlcActionId::UncropBottom),
    ("uncrop-left", VlcActionId::UncropLeft),
    ("uncrop-right", VlcActionId::UncropRight),
    ("uncrop-top", VlcActionId::UncropTop),
    ("unzoom", VlcActionId::Unzoom),
    ("viewpoint-fov-in", VlcActionId::ViewpointFovIn),
    ("viewpoint-fov-out", VlcActionId::ViewpointFovOut),
    ("viewpoint-roll-anticlock", VlcActionId::ViewpointRollAnticlock),
    ("viewpoint-roll-clock", VlcActionId::ViewpointRollClock),
    ("vol-down", VlcActionId::VolDown),
    ("vol-mute", VlcActionId::VolMute),
    ("vol-up", VlcActionId::VolUp),
    ("wallpaper", VlcActionId::Wallpaper),
    ("zoom", VlcActionId::Zoom),
    ("zoom-double", VlcActionId::ZoomDouble),
    ("zoom-half", VlcActionId::ZoomHalf),
    ("zoom-original", VlcActionId::ZoomOriginal),
    ("zoom-quarter", VlcActionId::ZoomQuarter),
];

/// Resolves an action ID from a VLC hotkey configuration variable name
/// (`vlc_actions_get_id` in `src/misc/actions.c`).
///
/// The key name must start with `"key-"`; otherwise [`VlcActionId::None`] is returned.
pub fn vlc_actions_get_id(name: &str) -> VlcActionId {
    let Some(action_name) = name.strip_prefix("key-") else {
        return VlcActionId::None;
    };

    match S_NAMES_TO_ACTIONS.binary_search_by_key(&action_name, |&(k, _)| k) {
        Ok(idx) => S_NAMES_TO_ACTIONS[idx].1,
        Err(_) => VlcActionId::None,
    }
}

/// Converts a positive POSIX `errno` value into an error description
/// (`vlc_strerror_c` in upstream VLC).
pub const fn vlc_strerror_c(errnum: i32) -> &'static str {
    match errnum {
        0 => "Success",
        1 => "Operation not permitted",
        2 => "No such file or directory",
        4 => "Interrupted system call",
        5 => "Input/output error",
        9 => "Bad file descriptor",
        11 => "Resource temporarily unavailable",
        12 => "Cannot allocate memory",
        13 => "Permission denied",
        14 => "Bad address",
        16 => "Device or resource busy",
        17 => "File exists",
        22 => "Invalid argument",
        24 => "Too many open files",
        32 => "Broken pipe",
        38 => "Function not implemented",
        95 => "Operation not supported",
        110 => "Connection timed out",
        _ => "Unknown error",
    }
}

/// Translates a VLC integer error code (`VLC_SUCCESS`, `VLC_EGENERIC`, `-errno`)
/// into the `(code, message)` pair pushed onto the Lua stack by `vlclua_push_ret`.
pub fn vlclua_push_ret(i_error: i32) -> (i32, &'static str) {
    let msg = if i_error == VLC_EGENERIC {
        "Generic error"
    } else {
        vlc_strerror_c(i_error.saturating_neg())
    };
    (i_error, msg)
}

/// Converts a [`VlcError`] into an integer VLC status code for [`vlclua_push_ret`].
pub fn vlc_error_to_code(err: &VlcError) -> i32 {
    match err {
        VlcError::NoMem => VLC_ENOMEM,
        VlcError::Timeout => VLC_ETIMEOUT,
        VlcError::NotFound(_) | VlcError::NoObj | VlcError::NoVar => VLC_ENOENT,
        VlcError::InvalidArg(_) | VlcError::BadVar => VLC_EINVAL,
        VlcError::Unsupported(_) => VLC_ENOTSUP,
        VlcError::Generic(_) | VlcError::Io(_) | VlcError::Eof => VLC_EGENERIC,
    }
}

/// Minimal representation of a LibVLC root instance (`libvlc_int_t`).
#[derive(Debug)]
pub struct LibVlcInstance {
    quit_requested: Arc<AtomicBool>,
}

impl Default for LibVlcInstance {
    fn default() -> Self {
        Self::new()
    }
}

impl LibVlcInstance {
    /// Creates a new [`LibVlcInstance`] with `quit_requested = false`.
    pub fn new() -> Self {
        Self {
            quit_requested: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Signals VLC to terminate (`libvlc_Quit`).
    pub fn quit(&self) {
        self.quit_requested.store(true, Ordering::SeqCst);
    }

    /// Returns whether `libvlc_Quit` has been triggered on this instance.
    pub fn is_quit_requested(&self) -> bool {
        self.quit_requested.load(Ordering::SeqCst)
    }
}

/// Signals termination on the given LibVLC instance (`libvlc_Quit` in `vlc_interface.h`).
pub fn libvlc_quit(instance: &LibVlcInstance) {
    instance.quit();
}

/// Representation of a VLC object (`vlc_object_t`) bound to a Lua state via `vlclua_set_this`.
#[derive(Debug, Clone)]
pub struct VlcObject {
    pub object_type: String,
    pub instance: Arc<LibVlcInstance>,
}

impl VlcObject {
    /// Creates a new [`VlcObject`] attached to `instance`.
    pub fn new(object_type: impl Into<String>, instance: Arc<LibVlcInstance>) -> Self {
        Self {
            object_type: object_type.into(),
            instance,
        }
    }

    /// Returns the owning [`LibVlcInstance`] (`vlc_object_instance(p_this)`).
    pub fn vlc_object_instance(&self) -> &LibVlcInstance {
        &self.instance
    }
}

/// Opaque handle to a player (`vlc_player_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlayer {
    pub id: u64,
    pub name: String,
}

/// Opaque handle to a playlist (`vlc_playlist_t`) owning a [`VlcPlayer`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlaylist {
    pub player: VlcPlayer,
}

impl VlcPlaylist {
    /// Returns the player associated with this playlist (`vlc_playlist_GetPlayer`).
    pub fn get_player(&self) -> &VlcPlayer {
        &self.player
    }
}

/// Value stored in the Lua registry by `vlclua_set_object`.
#[derive(Debug, Clone)]
pub enum LuaRegistryObject {
    VlcObject(Arc<VlcObject>),
    Playlist(Arc<VlcPlaylist>),
    Player(Arc<VlcPlayer>),
    Opaque(u64),
}

/// Monotonic clock and interrupt abstraction supporting `vlclua_mdate` and `vlclua_mwait`.
pub trait VlcTickClock {
    /// Returns the current monotonic timestamp (`vlc_tick_now()`), guaranteed `>= VLC_TICK_0`.
    fn tick_now(&self) -> VlcTick;

    /// Interruptible sleep until `deadline` (`vlc_mwait_i11e(deadline)`).
    /// Returns `Ok(())` on completion or `Err(())` if interrupted.
    fn mwait_interruptible(&self, deadline: VlcTick, interrupted: &AtomicBool) -> Result<(), ()>;
}

/// Real monotonic clock backed by [`std::time::Instant`].
#[derive(Debug)]
pub struct MonotonicVlcClock {
    epoch: Instant,
}

impl Default for MonotonicVlcClock {
    fn default() -> Self {
        Self::new()
    }
}

impl MonotonicVlcClock {
    /// Captures the monotonic epoch corresponding to `VLC_TICK_0`.
    pub fn new() -> Self {
        Self {
            epoch: Instant::now(),
        }
    }
}

impl VlcTickClock for MonotonicVlcClock {
    fn tick_now(&self) -> VlcTick {
        let us = self.epoch.elapsed().as_micros();
        let clamped = i64::try_from(us).unwrap_or(i64::MAX - VLC_TICK_0);
        VLC_TICK_0.saturating_add(clamped)
    }

    fn mwait_interruptible(&self, deadline: VlcTick, interrupted: &AtomicBool) -> Result<(), ()> {
        loop {
            if interrupted.load(Ordering::SeqCst) {
                return Err(());
            }
            let now = self.tick_now();
            if now >= deadline {
                return Ok(());
            }
            let remaining_us = (deadline - now) as u64;
            let slice_us = remaining_us.min(10_000);
            std::thread::sleep(Duration::from_micros(slice_us));
        }
    }
}

/// Deterministic virtual clock for unit tests and simulated playback timelines.
#[derive(Debug)]
pub struct VirtualVlcClock {
    now: AtomicI64,
}

impl VirtualVlcClock {
    /// Creates a virtual clock initialized to `initial_tick` (clamped to `>= VLC_TICK_0`).
    pub fn new(initial_tick: VlcTick) -> Self {
        Self {
            now: AtomicI64::new(initial_tick.max(VLC_TICK_0)),
        }
    }

    /// Advances the virtual clock by `delta_ticks`.
    pub fn advance(&self, delta_ticks: VlcTick) {
        let cur = self.now.load(Ordering::SeqCst);
        self.now
            .store(cur.saturating_add(delta_ticks).max(VLC_TICK_0), Ordering::SeqCst);
    }
}

impl VlcTickClock for VirtualVlcClock {
    fn tick_now(&self) -> VlcTick {
        self.now.load(Ordering::SeqCst)
    }

    fn mwait_interruptible(&self, deadline: VlcTick, interrupted: &AtomicBool) -> Result<(), ()> {
        if interrupted.load(Ordering::SeqCst) {
            return Err(());
        }
        let cur = self.now.load(Ordering::SeqCst);
        if deadline > cur {
            self.now.store(deadline, Ordering::SeqCst);
        }
        if interrupted.load(Ordering::SeqCst) {
            return Err(());
        }
        Ok(())
    }
}

/// Pure-Rust Lua execution context holding the object registry, clock, and interrupt flag
/// for `modules/lua/libs/misc.c`.
pub struct LuaMiscState {
    registry: BTreeMap<u64, LuaRegistryObject>,
    interrupted: Arc<AtomicBool>,
    clock: Box<dyn VlcTickClock + Send + Sync>,
}

impl Default for LuaMiscState {
    fn default() -> Self {
        Self::new()
    }
}

impl LuaMiscState {
    /// Creates a new [`LuaMiscState`] using the real monotonic clock.
    pub fn new() -> Self {
        Self::with_clock(Box::new(MonotonicVlcClock::new()))
    }

    /// Creates a new [`LuaMiscState`] with a custom [`VlcTickClock`].
    pub fn with_clock(clock: Box<dyn VlcTickClock + Send + Sync>) -> Self {
        Self {
            registry: BTreeMap::new(),
            interrupted: Arc::new(AtomicBool::new(false)),
            clock,
        }
    }

    /// Marks or clears the interrupt flag checked by [`vlclua_mwait`].
    pub fn set_interrupted(&self, interrupted: bool) {
        self.interrupted.store(interrupted, Ordering::SeqCst);
    }

    /// Returns whether the Lua interrupt flag is currently set.
    pub fn is_interrupted(&self) -> bool {
        self.interrupted.load(Ordering::SeqCst)
    }
}

/// Stores an object in the Lua registry (`vlclua_set_object` in `misc.c`).
pub fn vlclua_set_object(state: &mut LuaMiscState, id: u64, value: LuaRegistryObject) {
    state.registry.insert(id, value);
}

/// Retrieves an object from the Lua registry (`vlclua_get_object` in `misc.c`).
pub fn vlclua_get_object(state: &LuaMiscState, id: u64) -> Option<&LuaRegistryObject> {
    state.registry.get(&id)
}

/// Associates the active `vlc_object_t` with the Lua state (`vlclua_set_this` in `misc.c`).
pub fn vlclua_set_this(state: &mut LuaMiscState, p_this: Arc<VlcObject>) {
    vlclua_set_object(state, VLCLUA_THIS_OBJECT_ID, LuaRegistryObject::VlcObject(p_this));
}

/// Retrieves the active `vlc_object_t` from the Lua state (`vlclua_get_this` in `misc.c`).
pub fn vlclua_get_this(state: &LuaMiscState) -> Option<Arc<VlcObject>> {
    match vlclua_get_object(state, VLCLUA_THIS_OBJECT_ID) {
        Some(LuaRegistryObject::VlcObject(obj)) => Some(Arc::clone(obj)),
        _ => None,
    }
}

/// Associates the internal `vlc_playlist_t` with the Lua state (`vlclua_set_playlist_internal`).
pub fn vlclua_set_playlist_internal(state: &mut LuaMiscState, playlist: Arc<VlcPlaylist>) {
    vlclua_set_object(
        state,
        VLCLUA_PLAYLIST_OBJECT_ID,
        LuaRegistryObject::Playlist(playlist),
    );
}

/// Retrieves the internal `vlc_playlist_t` from the Lua state (`vlclua_get_playlist_internal`).
pub fn vlclua_get_playlist_internal(state: &LuaMiscState) -> Option<Arc<VlcPlaylist>> {
    match vlclua_get_object(state, VLCLUA_PLAYLIST_OBJECT_ID) {
        Some(LuaRegistryObject::Playlist(pl)) => Some(Arc::clone(pl)),
        _ => None,
    }
}

/// Retrieves the `vlc_player_t` owned by the state's internal playlist
/// (`vlclua_get_player_internal` in `misc.c`).
pub fn vlclua_get_player_internal(state: &LuaMiscState) -> Option<VlcPlayer> {
    vlclua_get_playlist_internal(state).map(|pl| pl.get_player().clone())
}

/// Returns the VLC version string (`vlclua_version` in `misc.c`).
pub const fn vlclua_version() -> &'static str {
    VERSION_MESSAGE
}

/// Returns the VLC copyright string (`vlclua_copyright` in `misc.c`).
pub const fn vlclua_copyright() -> &'static str {
    COPYRIGHT_MESSAGE
}

/// Returns the VLC license message/disclaimer (`vlclua_license` in `misc.c`).
pub const fn vlclua_license() -> &'static str {
    LICENSE_MSG
}

/// Requests VLC termination via `libvlc_Quit(vlc_object_instance(p_this))`
/// (`vlclua_quit` in `misc.c`).
pub fn vlclua_quit(state: &LuaMiscState) -> VlcResult<()> {
    let p_this = vlclua_get_this(state).ok_or(VlcError::NoObj)?;
    libvlc_quit(p_this.vlc_object_instance());
    Ok(())
}

/// Returns the current monotonic VLC timestamp in microseconds (`vlclua_mdate` in `misc.c`).
pub fn vlclua_mdate(state: &LuaMiscState) -> VlcTick {
    state.clock.tick_now()
}

/// Converts a Lua floating-point tick deadline via C `llround(f)` semantics
/// (round half away from zero, rejecting non-finite or out-of-range values).
fn llround_tick(f: f64) -> VlcResult<VlcTick> {
    if !f.is_finite() {
        return Err(VlcError::InvalidArg(
            "mwait deadline must be a finite number".to_owned(),
        ));
    }
    let rounded = f.round();
    if rounded < (i64::MIN as f64) || rounded >= 9_223_372_036_854_775_808.0_f64 {
        return Err(VlcError::InvalidArg(
            "mwait deadline overflows 64-bit tick range".to_owned(),
        ));
    }
    Ok(rounded as i64)
}

/// Waits interruptibly until tick deadline `f` (`vlclua_mwait` in `misc.c`).
///
/// Mirrors `vlc_mwait_i11e(llround(f))`, returning `Err(VlcError::Generic("Interrupted."))`
/// if interrupted.
pub fn vlclua_mwait(state: &LuaMiscState, f: f64) -> VlcResult<()> {
    let deadline = llround_tick(f)?;
    state
        .clock
        .mwait_interruptible(deadline, &state.interrupted)
        .map_err(|()| VlcError::Generic("Interrupted.".to_owned()))
}

/// Looks up the numeric VLC action ID for `key_name` (`vlclua_action_id` in `misc.c`).
///
/// Returns `None` if `vlc_actions_get_id` returns `ACTIONID_NONE` (0),
/// matching `if (i_key == 0) return 0;` in C.
pub fn vlclua_action_id(key_name: &str) -> Option<VlcActionId> {
    let id = vlc_actions_get_id(key_name);
    if id == VlcActionId::None {
        None
    } else {
        Some(id)
    }
}

/// Identifiers for every function exported in `vlclua_misc_reg`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LuaMiscFn {
    Version,
    Copyright,
    License,
    ActionId,
    Mdate,
    Mwait,
    Quit,
}

/// Entry in the `vlclua_misc_reg` Lua registration table.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LuaMiscRegEntry {
    pub name: &'static str,
    pub func: LuaMiscFn,
}

/// Static function table matching `vlclua_misc_reg` in `modules/lua/libs/misc.c`.
pub const VLCLUA_MISC_REG: &[LuaMiscRegEntry] = &[
    LuaMiscRegEntry {
        name: "version",
        func: LuaMiscFn::Version,
    },
    LuaMiscRegEntry {
        name: "copyright",
        func: LuaMiscFn::Copyright,
    },
    LuaMiscRegEntry {
        name: "license",
        func: LuaMiscFn::License,
    },
    LuaMiscRegEntry {
        name: "action_id",
        func: LuaMiscFn::ActionId,
    },
    LuaMiscRegEntry {
        name: "mdate",
        func: LuaMiscFn::Mdate,
    },
    LuaMiscRegEntry {
        name: "mwait",
        func: LuaMiscFn::Mwait,
    },
    LuaMiscRegEntry {
        name: "quit",
        func: LuaMiscFn::Quit,
    },
];

/// Descriptor for the `vlc.misc` Lua submodule created by [`luaopen_misc`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LuaMiscModule {
    pub namespace: &'static str,
    pub entries: &'static [LuaMiscRegEntry],
}

impl LuaMiscModule {
    /// Looks up a registered `vlc.misc` function by Lua name.
    pub fn lookup(&self, name: &str) -> Option<LuaMiscFn> {
        self.entries.iter().find(|e| e.name == name).map(|e| e.func)
    }
}

/// Registers the `misc` submodule (`luaopen_misc` in `misc.c`).
pub const fn luaopen_misc() -> LuaMiscModule {
    LuaMiscModule {
        namespace: "misc",
        entries: VLCLUA_MISC_REG,
    }
}

/// Result produced when dispatching a `vlc.misc.*` call.
#[derive(Debug, Clone, PartialEq)]
pub enum LuaMiscReturn {
    /// Zero return values (e.g., `mwait`, `quit`, or `action_id` when `ACTIONID_NONE`).
    Void,
    /// Single string return value (`version`, `copyright`, `license`).
    String(String),
    /// Single numeric integer return value (`mdate`, `action_id`).
    Integer(i64),
}

fn check_string_arg(args: &[VlcValue], idx: usize) -> VlcResult<String> {
    match args.get(idx) {
        Some(VlcValue::String(s)) => Ok(s.clone()),
        Some(VlcValue::Int(i)) => Ok(i.to_string()),
        Some(VlcValue::Float(f)) => Ok(f.to_string()),
        _ => Err(VlcError::InvalidArg(format!(
            "expected string argument at position {}",
            idx + 1
        ))),
    }
}

fn check_number_arg(args: &[VlcValue], idx: usize) -> VlcResult<f64> {
    match args.get(idx) {
        Some(VlcValue::Float(f)) => Ok(f64::from(*f)),
        Some(VlcValue::Int(i)) => Ok(*i as f64),
        Some(VlcValue::String(s)) => s.trim().parse::<f64>().map_err(|_| {
            VlcError::InvalidArg(format!("invalid numeric argument at position {}", idx + 1))
        }),
        _ => Err(VlcError::InvalidArg(format!(
            "expected numeric argument at position {}",
            idx + 1
        ))),
    }
}

/// Dispatches a `vlc.misc.<func_name>(args...)` invocation against `state`.
pub fn vlclua_misc_dispatch(
    state: &LuaMiscState,
    func_name: &str,
    args: &[VlcValue],
) -> VlcResult<LuaMiscReturn> {
    let func = luaopen_misc()
        .lookup(func_name)
        .ok_or_else(|| VlcError::NotFound(format!("vlc.misc.{func_name}")))?;

    match func {
        LuaMiscFn::Version => Ok(LuaMiscReturn::String(vlclua_version().to_owned())),
        LuaMiscFn::Copyright => Ok(LuaMiscReturn::String(vlclua_copyright().to_owned())),
        LuaMiscFn::License => Ok(LuaMiscReturn::String(vlclua_license().to_owned())),
        LuaMiscFn::ActionId => {
            let key_name = check_string_arg(args, 0)?;
            match vlclua_action_id(&key_name) {
                Some(id) => Ok(LuaMiscReturn::Integer(i64::from(id as u32))),
                None => Ok(LuaMiscReturn::Void),
            }
        }
        LuaMiscFn::Mdate => Ok(LuaMiscReturn::Integer(vlclua_mdate(state))),
        LuaMiscFn::Mwait => {
            let deadline = check_number_arg(args, 0)?;
            vlclua_mwait(state, deadline)?;
            Ok(LuaMiscReturn::Void)
        }
        LuaMiscFn::Quit => {
            vlclua_quit(state)?;
            Ok(LuaMiscReturn::Void)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_object_this_player_and_quit() {
        let instance = Arc::new(LibVlcInstance::new());
        let obj = Arc::new(VlcObject::new("lua-intf", Arc::clone(&instance)));
        let playlist = Arc::new(VlcPlaylist {
            player: VlcPlayer {
                id: 42,
                name: "main-player".to_owned(),
            },
        });

        let mut state = LuaMiscState::with_clock(Box::new(VirtualVlcClock::new(1_000)));
        assert!(vlclua_get_this(&state).is_none());
        assert!(vlclua_get_player_internal(&state).is_none());
        assert_eq!(vlclua_quit(&state), Err(VlcError::NoObj));

        vlclua_set_object(&mut state, 0x1234, LuaRegistryObject::Opaque(99));
        assert!(matches!(
            vlclua_get_object(&state, 0x1234),
            Some(LuaRegistryObject::Opaque(99))
        ));

        vlclua_set_this(&mut state, obj);
        vlclua_set_playlist_internal(&mut state, playlist);

        assert_eq!(
            vlclua_get_this(&state).unwrap().object_type,
            "lua-intf"
        );
        assert_eq!(vlclua_get_player_internal(&state).unwrap().id, 42);
        assert!(!instance.is_quit_requested());

        assert_eq!(
            vlclua_misc_dispatch(&state, "quit", &[]).unwrap(),
            LuaMiscReturn::Void
        );
        assert!(instance.is_quit_requested());
    }

    #[test]
    fn push_ret_error_translation() {
        assert_eq!(vlclua_push_ret(VLC_SUCCESS), (0, "Success"));
        assert_eq!(
            vlclua_push_ret(VLC_EGENERIC),
            (VLC_EGENERIC, "Generic error")
        );
        assert_eq!(
            vlclua_push_ret(VLC_ENOMEM),
            (VLC_ENOMEM, "Cannot allocate memory")
        );
        assert_eq!(
            vlclua_push_ret(VLC_EINVAL),
            (VLC_EINVAL, "Invalid argument")
        );
        assert_eq!(
            vlclua_push_ret(vlc_error_to_code(&VlcError::Timeout)),
            (VLC_ETIMEOUT, "Connection timed out")
        );
    }

    #[test]
    fn action_id_table_sorted_and_lookup() {
        for pair in S_NAMES_TO_ACTIONS.windows(2) {
            assert!(
                pair[0].0 < pair[1].0,
                "S_NAMES_TO_ACTIONS out of order: {:?} >= {:?}",
                pair[0].0,
                pair[1].0
            );
        }

        assert_eq!(vlc_actions_get_id("key-play-pause"), VlcActionId::PlayPause);
        assert_eq!(vlc_actions_get_id("key-quit"), VlcActionId::Quit);
        assert_eq!(vlc_actions_get_id("play-pause"), VlcActionId::None);
        assert_eq!(vlc_actions_get_id("key-unknown-action"), VlcActionId::None);

        assert_eq!(
            vlclua_action_id("key-vol-up"),
            Some(VlcActionId::VolUp)
        );
        assert_eq!(vlclua_action_id("key-nonexistent"), None);
    }

    #[test]
    fn mdate_mwait_and_interrupt_handling() {
        let state = LuaMiscState::with_clock(Box::new(VirtualVlcClock::new(50_000)));
        assert_eq!(vlclua_mdate(&state), 50_000);

        // llround(75_000.6) -> 75_001
        vlclua_mwait(&state, 75_000.6).unwrap();
        assert_eq!(vlclua_mdate(&state), 75_001);

        // Non-finite deadline rejected cleanly.
        assert!(matches!(
            vlclua_mwait(&state, f64::NAN),
            Err(VlcError::InvalidArg(_))
        ));

        // Interrupt causes "Interrupted." error.
        state.set_interrupted(true);
        assert_eq!(
            vlclua_mwait(&state, 100_000.0),
            Err(VlcError::Generic("Interrupted.".to_owned()))
        );
    }

    #[test]
    fn luaopen_misc_metadata_and_dispatch() {
        let module = luaopen_misc();
        assert_eq!(module.namespace, "misc");
        let names: Vec<&str> = module.entries.iter().map(|e| e.name).collect();
        assert_eq!(
            names,
            vec![
                "version",
                "copyright",
                "license",
                "action_id",
                "mdate",
                "mwait",
                "quit",
            ]
        );

        let state = LuaMiscState::with_clock(Box::new(VirtualVlcClock::new(12_345)));
        assert_eq!(
            vlclua_misc_dispatch(&state, "version", &[]).unwrap(),
            LuaMiscReturn::String(VERSION_MESSAGE.to_owned())
        );
        assert_eq!(
            vlclua_misc_dispatch(&state, "copyright", &[]).unwrap(),
            LuaMiscReturn::String(COPYRIGHT_MESSAGE.to_owned())
        );
        assert_eq!(
            vlclua_misc_dispatch(&state, "license", &[]).unwrap(),
            LuaMiscReturn::String(LICENSE_MSG.to_owned())
        );
        assert_eq!(
            vlclua_misc_dispatch(&state, "mdate", &[]).unwrap(),
            LuaMiscReturn::Integer(12_345)
        );
        assert_eq!(
            vlclua_misc_dispatch(&state, "action_id", &[VlcValue::String("key-play".to_owned())])
                .unwrap(),
            LuaMiscReturn::Integer(i64::from(VlcActionId::Play as u32))
        );
        assert_eq!(
            vlclua_misc_dispatch(&state, "action_id", &[VlcValue::String("invalid".to_owned())])
                .unwrap(),
            LuaMiscReturn::Void
        );
    }
}
