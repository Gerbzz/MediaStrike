//! Pure-Rust port of `videolan/vlc` `include/vlc/libvlc_media_list_player.h`
//! (with playlist traversal and playback state semantics matching `lib/media_list_player.c`).
//!
//! Upstream copyright and license provenance:
//! - Copyright (C) 1998-2008 VLC authors and VideoLAN (Authors: Pierre d'Herbemont)
//! - Licensed under the GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`),
//!   or GPL-2.0-or-later where applicable in MediaStrike.
//!
//! # Overview
//! The LibVLC media list player plays a hierarchical [`LibvlcMediaList`] of [`LibvlcMedia`]
//! items in deterministic order, supporting single-pass (`Default`), playlist-wrap (`Loop`),
//! and single-item (`Repeat`) playback modes as well as seamless list replacement.

#[allow(unused_imports)]
use crate::prelude::*;

use std::fmt;
use std::sync::{Arc, Mutex, Weak};

/// Default playback mode constant (`libvlc_playback_mode_default`).
pub const LIBVLC_PLAYBACK_MODE_DEFAULT: i32 = 0;
/// Loop playlist mode constant (`libvlc_playback_mode_loop`).
pub const LIBVLC_PLAYBACK_MODE_LOOP: i32 = 1;
/// Repeat current item mode constant (`libvlc_playback_mode_repeat`).
pub const LIBVLC_PLAYBACK_MODE_REPEAT: i32 = 2;

/// Defines playback modes for a playlist (`libvlc_playback_mode_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcPlaybackMode {
    /// Play items sequentially and stop at the end of the list.
    #[default]
    Default = LIBVLC_PLAYBACK_MODE_DEFAULT,
    /// Loop back to the first item after the last item finishes.
    Loop = LIBVLC_PLAYBACK_MODE_LOOP,
    /// Repeat the currently playing item indefinitely.
    Repeat = LIBVLC_PLAYBACK_MODE_REPEAT,
}

impl LibvlcPlaybackMode {
    /// Returns the C-ABI integer discriminant for this playback mode.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }
}

impl TryFrom<i32> for LibvlcPlaybackMode {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            LIBVLC_PLAYBACK_MODE_DEFAULT => Ok(Self::Default),
            LIBVLC_PLAYBACK_MODE_LOOP => Ok(Self::Loop),
            LIBVLC_PLAYBACK_MODE_REPEAT => Ok(Self::Repeat),
            other => Err(VlcError::InvalidArg(format!(
                "invalid libvlc_playback_mode_t value: {other}"
            ))),
        }
    }
}

impl fmt::Display for LibvlcPlaybackMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Default => f.write_str("default"),
            Self::Loop => f.write_str("loop"),
            Self::Repeat => f.write_str("repeat"),
        }
    }
}

/// Media or media player state (`libvlc_state_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcState {
    #[default]
    NothingSpecial = 0,
    Opening = 1,
    Playing = 2,
    Paused = 3,
    Stopped = 4,
    Stopping = 5,
    Error = 6,
}

impl LibvlcState {
    /// Returns `true` when the player is actively opening or playing media.
    pub const fn is_playing(self) -> bool {
        matches!(self, Self::Opening | Self::Playing)
    }
}

/// Reason a media item is stopping (`libvlc_stopping_reason_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibvlcStoppingReason {
    Error = 0,
    Eos = 1,
    User = 2,
}

/// Opaque LibVLC library instance handle (`libvlc_instance_t`).
#[derive(Debug, Clone, Default)]
pub struct LibvlcInstance {
    args: Vec<String>,
}

impl LibvlcInstance {
    /// Creates a new LibVLC instance with optional initialization arguments.
    pub fn new(args: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            args: args.into_iter().map(Into::into).collect(),
        }
    }

    /// Returns the arguments configured on this instance.
    pub fn args(&self) -> &[String] {
        &self.args
    }
}

/// Tree index path locating an item within a potentially nested [`LibvlcMediaList`].
pub type LibvlcMediaListPath = Vec<usize>;

/// Abstract playable media descriptor (`libvlc_media_t`).
#[derive(Debug)]
pub struct LibvlcMedia {
    mrl: String,
    duration: VlcTick,
    meta: Mutex<VlcMeta>,
    subitems: Mutex<Option<Arc<LibvlcMediaList>>>,
}

impl LibvlcMedia {
    /// Creates a new media descriptor for the given MRL / URI.
    pub fn new(mrl: impl Into<String>) -> Arc<Self> {
        Arc::new(Self {
            mrl: mrl.into(),
            duration: VLC_TICK_INVALID,
            meta: Mutex::new(VlcMeta::new()),
            subitems: Mutex::new(None),
        })
    }

    /// Creates a new media descriptor with an explicit duration in VLC ticks.
    pub fn with_duration(mrl: impl Into<String>, duration: VlcTick) -> Arc<Self> {
        Arc::new(Self {
            mrl: mrl.into(),
            duration,
            meta: Mutex::new(VlcMeta::new()),
            subitems: Mutex::new(None),
        })
    }

    /// Returns the media resource locator (MRL).
    pub fn mrl(&self) -> &str {
        &self.mrl
    }

    /// Returns the media duration in VLC ticks (`VLC_TICK_INVALID` if unknown).
    pub const fn duration(&self) -> VlcTick {
        self.duration
    }

    /// Sets a metadata key/value entry on this media item.
    pub fn set_meta(&self, key: impl Into<String>, val: impl Into<String>) {
        if let Ok(mut meta) = self.meta.lock() {
            meta.set(key, val);
        }
    }

    /// Reads a metadata value by key if present.
    pub fn get_meta(&self, key: &str) -> Option<String> {
        self.meta
            .lock()
            .ok()
            .and_then(|meta| meta.get(key).map(str::to_owned))
    }

    /// Attaches a child media list (subitems) to this media item.
    pub fn set_subitems(&self, list: Option<Arc<LibvlcMediaList>>) {
        if let Ok(mut guard) = self.subitems.lock() {
            *guard = list;
        }
    }

    /// Returns the attached child media list if present.
    pub fn subitems(&self) -> Option<Arc<LibvlcMediaList>> {
        self.subitems.lock().ok().and_then(|guard| guard.clone())
    }
}

/// Ordered, thread-safe media list (`libvlc_media_list_t`) supporting nested sublists.
#[derive(Debug, Default)]
pub struct LibvlcMediaList {
    items: Mutex<Vec<Arc<LibvlcMedia>>>,
}

impl LibvlcMediaList {
    /// Creates an empty media list.
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Returns the number of direct items in this media list.
    pub fn count(&self) -> usize {
        self.items.lock().map(|items| items.len()).unwrap_or(0)
    }

    /// Returns `true` if this media list contains no items.
    pub fn is_empty(&self) -> bool {
        self.count() == 0
    }

    /// Appends a media item to the end of the list.
    pub fn add_media(&self, media: Arc<LibvlcMedia>) -> VlcResult<()> {
        let mut items = self
            .items
            .lock()
            .map_err(|_| VlcError::Generic("media list lock poisoned".to_owned()))?;
        items.push(media);
        Ok(())
    }

    /// Inserts a media item at `index`.
    pub fn insert_media(&self, media: Arc<LibvlcMedia>, index: usize) -> VlcResult<()> {
        let mut items = self
            .items
            .lock()
            .map_err(|_| VlcError::Generic("media list lock poisoned".to_owned()))?;
        if index > items.len() {
            return Err(VlcError::InvalidArg(format!(
                "insert index {index} out of bounds for length {}",
                items.len()
            )));
        }
        items.insert(index, media);
        Ok(())
    }

    /// Removes and returns the media item at `index`.
    pub fn remove_index(&self, index: usize) -> VlcResult<Arc<LibvlcMedia>> {
        let mut items = self
            .items
            .lock()
            .map_err(|_| VlcError::Generic("media list lock poisoned".to_owned()))?;
        if index >= items.len() {
            return Err(VlcError::NotFound(format!(
                "media index {index} out of bounds"
            )));
        }
        Ok(items.remove(index))
    }

    /// Returns the direct item at `index`, if within bounds.
    pub fn item_at_index(&self, index: usize) -> Option<Arc<LibvlcMedia>> {
        self.items
            .lock()
            .ok()
            .and_then(|items| items.get(index).cloned())
    }

    /// Finds the index of `target` by identity (`Arc::ptr_eq`) in this list level.
    pub fn index_of_item(&self, target: &Arc<LibvlcMedia>) -> Option<usize> {
        self.items
            .lock()
            .ok()
            .and_then(|items| items.iter().position(|item| Arc::ptr_eq(item, target)))
    }

    /// Recursively searches for `target` by identity (`Arc::ptr_eq`) and returns its path.
    pub fn path_of_item(&self, target: &Arc<LibvlcMedia>) -> Option<LibvlcMediaListPath> {
        let snapshot = self.items.lock().ok()?.clone();
        for (idx, item) in snapshot.iter().enumerate() {
            if Arc::ptr_eq(item, target) {
                return Some(vec![idx]);
            }
            if let Some(sub) = item.subitems()
                && let Some(mut sub_path) = sub.path_of_item(target)
            {
                let mut full = Vec::with_capacity(1 + sub_path.len());
                full.push(idx);
                full.append(&mut sub_path);
                return Some(full);
            }
        }
        None
    }

    /// Resolves the media item at `path`, traversing subitems if `path.len() > 1`.
    pub fn item_at_path(&self, path: &[usize]) -> Option<Arc<LibvlcMedia>> {
        let (&first, rest) = path.split_first()?;
        let item = self.item_at_index(first)?;
        if rest.is_empty() {
            Some(item)
        } else {
            item.subitems()?.item_at_path(rest)
        }
    }

    /// Returns the subitems list of the item located at `path`, if any.
    pub fn sublist_at_path(&self, path: &[usize]) -> Option<Arc<LibvlcMediaList>> {
        self.item_at_path(path).and_then(|item| item.subitems())
    }

    /// Returns the parent list containing the final index of `path`.
    pub fn parentlist_at_path(
        self: &Arc<Self>,
        path: &[usize],
    ) -> Option<Arc<LibvlcMediaList>> {
        if path.is_empty() {
            return None;
        }
        if path.len() == 1 {
            return Some(Arc::clone(self));
        }
        self.sublist_at_path(&path[..path.len() - 1])
    }
}

pub type OnMediaChangedCb = Arc<dyn Fn(Option<Arc<LibvlcMedia>>) + Send + Sync>;
pub type OnMediaStoppingCb =
    Arc<dyn Fn(Option<Arc<LibvlcMedia>>, LibvlcStoppingReason) + Send + Sync>;
pub type OnStateChangedCb = Arc<dyn Fn(LibvlcState) + Send + Sync>;

/// Callback table for [`LibvlcMediaPlayer`] events (`struct libvlc_media_player_cbs`).
#[derive(Clone, Default)]
pub struct LibvlcMediaPlayerCbs {
    pub version: u32,
    pub on_media_changed: Option<OnMediaChangedCb>,
    pub on_media_stopping: Option<OnMediaStoppingCb>,
    pub on_state_changed: Option<OnStateChangedCb>,
}

impl fmt::Debug for LibvlcMediaPlayerCbs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LibvlcMediaPlayerCbs")
            .field("version", &self.version)
            .field("on_media_changed", &self.on_media_changed.is_some())
            .field("on_media_stopping", &self.on_media_stopping.is_some())
            .field("on_state_changed", &self.on_state_changed.is_some())
            .finish()
    }
}

trait InternalPlayerListener: Send + Sync {
    fn on_current_media_changed(&self, new_media: Option<Arc<LibvlcMedia>>);
}

#[derive(Default)]
struct MediaPlayerState {
    current_media: Option<Arc<LibvlcMedia>>,
    next_media: Option<Arc<LibvlcMedia>>,
    state: LibvlcState,
    listeners: Vec<Weak<dyn InternalPlayerListener>>,
}

/// Underlying single-item media player (`libvlc_media_player_t`).
pub struct LibvlcMediaPlayer {
    instance: LibvlcInstance,
    cbs: Option<LibvlcMediaPlayerCbs>,
    inner: Mutex<MediaPlayerState>,
}

impl fmt::Debug for LibvlcMediaPlayer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LibvlcMediaPlayer")
            .field("state", &self.get_state())
            .field("has_cbs", &self.cbs.is_some())
            .finish()
    }
}

impl LibvlcMediaPlayer {
    /// Creates a new media player bound to `instance` and optional event callbacks.
    pub fn new(instance: LibvlcInstance, cbs: Option<LibvlcMediaPlayerCbs>) -> Arc<Self> {
        Arc::new(Self {
            instance,
            cbs,
            inner: Mutex::new(MediaPlayerState::default()),
        })
    }

    /// Returns the associated [`LibvlcInstance`].
    pub fn instance(&self) -> &LibvlcInstance {
        &self.instance
    }

    fn add_internal_listener(&self, listener: Weak<dyn InternalPlayerListener>) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.listeners.retain(|w| w.strong_count() > 0);
            guard.listeners.push(listener);
        }
    }

    fn snapshot_listeners(guard: &mut MediaPlayerState) -> Vec<Arc<dyn InternalPlayerListener>> {
        guard.listeners.retain(|w| w.strong_count() > 0);
        guard
            .listeners
            .iter()
            .filter_map(Weak::upgrade)
            .collect()
    }

    /// Sets the active media on the player.
    pub fn set_media(&self, media: Option<Arc<LibvlcMedia>>) {
        let listeners = {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            guard.current_media = media.clone();
            guard.next_media = None;
            Self::snapshot_listeners(&mut guard)
        };

        if let Some(cb) = self.cbs.as_ref().and_then(|c| c.on_media_changed.as_ref()) {
            cb(media.clone());
        }
        for listener in listeners {
            listener.on_current_media_changed(media.clone());
        }
    }

    /// Returns the current media associated with this player, if any.
    pub fn get_media(&self) -> Option<Arc<LibvlcMedia>> {
        self.inner
            .lock()
            .ok()
            .and_then(|guard| guard.current_media.clone())
    }

    /// Queues the next media to play seamlessly when the current media finishes.
    pub fn set_next_media(&self, media: Option<Arc<LibvlcMedia>>) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.next_media = media;
        }
    }

    /// Returns the currently queued next media, if any.
    pub fn get_next_media(&self) -> Option<Arc<LibvlcMedia>> {
        self.inner
            .lock()
            .ok()
            .and_then(|guard| guard.next_media.clone())
    }

    /// Starts or resumes playback of the current media.
    pub fn play(&self) -> VlcResult<()> {
        let new_state = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("media player lock poisoned".to_owned()))?;
            if guard.current_media.is_none() {
                return Err(VlcError::NoObj);
            }
            if guard.state == LibvlcState::Playing {
                return Ok(());
            }
            guard.state = LibvlcState::Playing;
            guard.state
        };

        if let Some(cb) = self.cbs.as_ref().and_then(|c| c.on_state_changed.as_ref()) {
            cb(new_state);
        }
        Ok(())
    }

    /// Toggles between playing and paused states.
    pub fn pause(&self) {
        let new_state = {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            match guard.state {
                LibvlcState::Playing | LibvlcState::Opening => {
                    guard.state = LibvlcState::Paused;
                    Some(LibvlcState::Paused)
                }
                LibvlcState::Paused => {
                    guard.state = LibvlcState::Playing;
                    Some(LibvlcState::Playing)
                }
                _ => None,
            }
        };

        if let Some(state) = new_state
            && let Some(cb) = self.cbs.as_ref().and_then(|c| c.on_state_changed.as_ref())
        {
            cb(state);
        }
    }

    /// Explicitly sets paused (`do_pause = true`) or playing (`do_pause = false`).
    pub fn set_pause(&self, do_pause: bool) {
        let new_state = {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            if do_pause {
                if guard.state.is_playing() {
                    guard.state = LibvlcState::Paused;
                    Some(LibvlcState::Paused)
                } else {
                    None
                }
            } else if guard.state == LibvlcState::Paused {
                guard.state = LibvlcState::Playing;
                Some(LibvlcState::Playing)
            } else {
                None
            }
        };

        if let Some(state) = new_state
            && let Some(cb) = self.cbs.as_ref().and_then(|c| c.on_state_changed.as_ref())
        {
            cb(state);
        }
    }

    /// Returns `true` if the player is currently opening or playing.
    pub fn is_playing(&self) -> bool {
        self.get_state().is_playing()
    }

    /// Returns the current [`LibvlcState`] of the player.
    pub fn get_state(&self) -> LibvlcState {
        self.inner
            .lock()
            .map(|guard| guard.state)
            .unwrap_or(LibvlcState::Error)
    }

    /// Initiates an asynchronous stop (transitions active playback to `Stopped`).
    pub fn stop_async(&self) {
        let (stopping_media, changed) = {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            if matches!(
                guard.state,
                LibvlcState::NothingSpecial | LibvlcState::Stopped
            ) {
                guard.next_media = None;
                return;
            }
            let prev = guard.current_media.clone();
            guard.next_media = None;
            guard.state = LibvlcState::Stopped;
            (prev, true)
        };

        if changed {
            if let Some(cb) = self
                .cbs
                .as_ref()
                .and_then(|c| c.on_media_stopping.as_ref())
            {
                cb(stopping_media, LibvlcStoppingReason::User);
            }
            if let Some(cb) = self.cbs.as_ref().and_then(|c| c.on_state_changed.as_ref()) {
                cb(LibvlcState::Stopped);
            }
        }
    }

    /// Simulates natural end-of-stream on the current media, advancing gaplessly to
    /// `next_media` if queued or stopping playback if no next media is set.
    pub fn advance_on_eos(&self) {
        let (stopping_media, next_media, listeners, stopped) = {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            if !guard.state.is_playing() {
                return;
            }
            let prev = guard.current_media.clone();
            if let Some(next) = guard.next_media.take() {
                guard.current_media = Some(next.clone());
                guard.state = LibvlcState::Playing;
                let listeners = Self::snapshot_listeners(&mut guard);
                (prev, Some(next), listeners, false)
            } else {
                guard.state = LibvlcState::Stopped;
                (prev, None, Vec::new(), true)
            }
        };

        if let Some(cb) = self
            .cbs
            .as_ref()
            .and_then(|c| c.on_media_stopping.as_ref())
        {
            cb(stopping_media, LibvlcStoppingReason::Eos);
        }

        if let Some(next) = next_media {
            if let Some(cb) = self.cbs.as_ref().and_then(|c| c.on_media_changed.as_ref()) {
                cb(Some(next.clone()));
            }
            for listener in listeners {
                listener.on_current_media_changed(Some(next.clone()));
            }
        } else if stopped
            && let Some(cb) = self.cbs.as_ref().and_then(|c| c.on_state_changed.as_ref())
        {
            cb(LibvlcState::Stopped);
        }
    }
}

#[derive(Default)]
struct MediaListPlayerInner {
    current_playing_item_path: Option<LibvlcMediaListPath>,
    media_list: Option<Arc<LibvlcMediaList>>,
    playback_mode: LibvlcPlaybackMode,
}

/// LibVLC media list player (`libvlc_media_list_player_t`).
///
/// Plays a [`LibvlcMediaList`] of media in a defined order, supporting nested
/// sublists and `Default`, `Loop`, and `Repeat` playback modes.
pub struct LibvlcMediaListPlayer {
    media_player: Arc<LibvlcMediaPlayer>,
    inner: Mutex<MediaListPlayerInner>,
}

impl fmt::Debug for LibvlcMediaListPlayer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mode = self.playback_mode();
        let path = self.current_path();
        f.debug_struct("LibvlcMediaListPlayer")
            .field("state", &self.get_state())
            .field("playback_mode", &mode)
            .field("current_path", &path)
            .finish()
    }
}

impl LibvlcMediaListPlayer {
    /// Creates a new media list player (`libvlc_media_list_player_new`).
    pub fn new(
        instance: LibvlcInstance,
        cbs: Option<LibvlcMediaPlayerCbs>,
    ) -> VlcResult<Arc<Self>> {
        let media_player = LibvlcMediaPlayer::new(instance, cbs);
        let mlp = Arc::new(Self {
            media_player,
            inner: Mutex::new(MediaListPlayerInner::default()),
        });
        let weak: Weak<dyn InternalPlayerListener> = Arc::downgrade(&mlp) as _;
        mlp.media_player.add_internal_listener(weak);
        Ok(mlp)
    }

    /// Returns a reference-counted handle to the underlying [`LibvlcMediaPlayer`]
    /// (`libvlc_media_list_player_get_media_player`).
    pub fn get_media_player(&self) -> Arc<LibvlcMediaPlayer> {
        Arc::clone(&self.media_player)
    }

    /// Returns the currently configured [`LibvlcPlaybackMode`].
    pub fn playback_mode(&self) -> LibvlcPlaybackMode {
        self.inner
            .lock()
            .map(|guard| guard.playback_mode)
            .unwrap_or_default()
    }

    /// Returns the current playing item path, if any.
    pub fn current_path(&self) -> Option<LibvlcMediaListPath> {
        self.inner
            .lock()
            .ok()
            .and_then(|guard| guard.current_playing_item_path.clone())
    }

    /// Returns the currently active media item, if any.
    pub fn current_media(&self) -> Option<Arc<LibvlcMedia>> {
        let guard = self.inner.lock().ok()?;
        let path = guard.current_playing_item_path.as_deref()?;
        let mlist = guard.media_list.as_ref()?;
        mlist.item_at_path(path)
    }

    /// Sets the media list associated with this player (`libvlc_media_list_player_set_media_list`).
    ///
    /// If the currently playing media exists in `new_list`, playback continues seamlessly from its
    /// new position. Otherwise playback switches to the first item that followed it in the previous
    /// list and is present in `new_list`, or stops if none remains.
    pub fn set_media_list(&self, new_list: Arc<LibvlcMediaList>) -> VlcResult<()> {
        let current_media = {
            let guard = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("media list player lock poisoned".to_owned()))?;
            if guard.current_playing_item_path.is_some() {
                self.media_player.get_media()
            } else {
                None
            }
        };

        enum TransitionAction {
            None,
            Stop,
            KeepPlaying { next: Option<Arc<LibvlcMedia>> },
            SwitchToFollower {
                follower: Arc<LibvlcMedia>,
                next: Option<Arc<LibvlcMedia>>,
            },
        }

        let action = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("media list player lock poisoned".to_owned()))?;

            let mut following: Vec<Arc<LibvlcMedia>> = Vec::new();
            if let Some(ref cur_media) = current_media
                && new_list.path_of_item(cur_media).is_none()
                && let Some(ref old_list) = guard.media_list
            {
                following = Self::get_following_media_locked(
                    old_list,
                    guard.current_playing_item_path.as_deref(),
                    guard.playback_mode,
                );
            }

            guard.media_list = Some(Arc::clone(&new_list));

            if let Some(ref cur_media) = current_media {
                let mut found_follower: Option<Arc<LibvlcMedia>> = None;
                let mut path = new_list.path_of_item(cur_media);
                if path.is_none() {
                    for candidate in &following {
                        if let Some(candidate_path) = new_list.path_of_item(candidate) {
                            found_follower = Some(Arc::clone(candidate));
                            path = Some(candidate_path);
                            break;
                        }
                    }
                }

                guard.current_playing_item_path = path.clone();

                match (path, found_follower) {
                    (None, _) => TransitionAction::Stop,
                    (Some(_), None) => {
                        let next = Self::find_next_media_locked(
                            &new_list,
                            guard.current_playing_item_path.as_deref(),
                            guard.playback_mode,
                        );
                        TransitionAction::KeepPlaying { next }
                    }
                    (Some(_), Some(follower)) => {
                        let next = Self::find_next_media_locked(
                            &new_list,
                            guard.current_playing_item_path.as_deref(),
                            guard.playback_mode,
                        );
                        TransitionAction::SwitchToFollower { follower, next }
                    }
                }
            } else {
                guard.current_playing_item_path = None;
                TransitionAction::None
            }
        };

        match action {
            TransitionAction::None => {}
            TransitionAction::Stop => {
                self.media_player.stop_async();
            }
            TransitionAction::KeepPlaying { next } => {
                self.media_player.set_next_media(next);
            }
            TransitionAction::SwitchToFollower { follower, next } => {
                let was_playing = self.media_player.is_playing();
                self.media_player.set_media(Some(follower));
                self.media_player.set_next_media(next);
                if was_playing {
                    let _ = self.media_player.play();
                }
            }
        }

        Ok(())
    }

    /// Plays the media list (`libvlc_media_list_player_play`).
    ///
    /// If no item is currently selected, starts from the first item in the list.
    pub fn play(&self) -> VlcResult<()> {
        let has_current = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("media list player lock poisoned".to_owned()))?
            .current_playing_item_path
            .is_some();

        if !has_current {
            return self.set_relative_playlist_position_and_play(true);
        }
        self.media_player.play()
    }

    /// Toggles pause / resume on the media list player (`libvlc_media_list_player_pause`).
    pub fn pause(&self) {
        self.media_player.pause();
    }

    /// Pauses (`do_pause = true`) or resumes (`do_pause = false`) playback
    /// (`libvlc_media_list_player_set_pause`).
    pub fn set_pause(&self, do_pause: bool) {
        self.media_player.set_pause(do_pause);
    }

    /// Returns `true` if the media list player is currently opening or playing
    /// (`libvlc_media_list_player_is_playing`).
    pub fn is_playing(&self) -> bool {
        self.media_player.is_playing()
    }

    /// Returns the current [`LibvlcState`] (`libvlc_media_list_player_get_state`).
    pub fn get_state(&self) -> LibvlcState {
        self.media_player.get_state()
    }

    /// Plays the root-level item at `index` (`libvlc_media_list_player_play_item_at_index`).
    pub fn play_item_at_index(&self, index: usize) -> VlcResult<()> {
        let (new_media, next_media) = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("media list player lock poisoned".to_owned()))?;
            let mlist = guard
                .media_list
                .clone()
                .ok_or_else(|| VlcError::NotFound("no media list attached".to_owned()))?;
            let path = vec![index];
            let new_media = mlist.item_at_path(&path).ok_or_else(|| {
                VlcError::NotFound(format!("media list index {index} not found"))
            })?;
            guard.current_playing_item_path = Some(path);
            let next_media = Self::find_next_media_locked(
                &mlist,
                guard.current_playing_item_path.as_deref(),
                guard.playback_mode,
            );
            (new_media, next_media)
        };

        self.media_player.set_media(Some(new_media));
        self.media_player.set_next_media(next_media);
        self.media_player.play()
    }

    /// Plays the specified `media` item if it belongs to the attached list
    /// (`libvlc_media_list_player_play_item`).
    pub fn play_item(&self, media: &Arc<LibvlcMedia>) -> VlcResult<()> {
        let (new_media, next_media) = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("media list player lock poisoned".to_owned()))?;
            let mlist = guard
                .media_list
                .clone()
                .ok_or_else(|| VlcError::NotFound("no media list attached".to_owned()))?;
            let path = mlist.path_of_item(media).ok_or_else(|| {
                VlcError::NotFound("item not found in media list".to_owned())
            })?;
            let new_media = mlist.item_at_path(&path).ok_or_else(|| {
                VlcError::NotFound("item not found in media list".to_owned())
            })?;
            guard.current_playing_item_path = Some(path);
            let next_media = Self::find_next_media_locked(
                &mlist,
                guard.current_playing_item_path.as_deref(),
                guard.playback_mode,
            );
            (new_media, next_media)
        };

        self.media_player.set_media(Some(new_media));
        self.media_player.set_next_media(next_media);
        self.media_player.play()
    }

    /// Stops playback asynchronously and clears the active playlist cursor
    /// (`libvlc_media_list_player_stop_async`).
    pub fn stop_async(&self) {
        self.media_player.stop_async();
        if let Ok(mut guard) = self.inner.lock() {
            guard.current_playing_item_path = None;
        }
    }

    /// Advances to and plays the next item in the media list (`libvlc_media_list_player_next`).
    pub fn next(&self) -> VlcResult<()> {
        self.set_relative_playlist_position_and_play(true)
    }

    /// Moves back to and plays the previous item in the media list
    /// (`libvlc_media_list_player_previous`).
    pub fn previous(&self) -> VlcResult<()> {
        self.set_relative_playlist_position_and_play(false)
    }

    /// Sets the playlist playback mode (`libvlc_media_list_player_set_playback_mode`).
    pub fn set_playback_mode(&self, mode: LibvlcPlaybackMode) {
        let next_media = {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            guard.playback_mode = mode;
            if let (Some(mlist), Some(path)) = (
                guard.media_list.as_ref(),
                guard.current_playing_item_path.as_deref(),
            ) {
                Some(Self::find_next_media_locked(mlist, Some(path), mode))
            } else {
                None
            }
        };

        if let Some(next) = next_media {
            self.media_player.set_next_media(next);
        }
    }

    fn set_relative_playlist_position_and_play(&self, forward: bool) -> VlcResult<()> {
        let (new_media, next_media) = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("media list player lock poisoned".to_owned()))?;
            let mlist = guard
                .media_list
                .clone()
                .ok_or_else(|| VlcError::NotFound("no media list attached".to_owned()))?;

            let new_path = if guard.playback_mode != LibvlcPlaybackMode::Repeat {
                let b_loop = guard.playback_mode == LibvlcPlaybackMode::Loop;
                if forward {
                    Self::get_next_path(&mlist, guard.current_playing_item_path.as_deref(), b_loop)
                } else {
                    Self::get_previous_path(
                        &mlist,
                        guard.current_playing_item_path.as_deref(),
                        b_loop,
                    )
                }
            } else {
                guard.current_playing_item_path.clone()
            };

            let Some(path) = new_path else {
                guard.current_playing_item_path = None;
                return Err(VlcError::NotFound(if forward {
                    "no next item in media list".to_owned()
                } else {
                    "no previous item in media list".to_owned()
                }));
            };

            let Some(media) = mlist.item_at_path(&path) else {
                guard.current_playing_item_path = None;
                return Err(VlcError::NotFound(
                    "resolved media list path has no media".to_owned(),
                ));
            };

            guard.current_playing_item_path = Some(path);
            let next_media = Self::find_next_media_locked(
                &mlist,
                guard.current_playing_item_path.as_deref(),
                guard.playback_mode,
            );
            (media, next_media)
        };

        self.media_player.set_media(Some(new_media));
        self.media_player.set_next_media(next_media);
        self.media_player.play()
    }

    fn find_last_item(
        mlist: &Arc<LibvlcMediaList>,
        mut current: LibvlcMediaListPath,
    ) -> LibvlcMediaListPath {
        while let Some(sub) = mlist.sublist_at_path(&current) {
            let count = sub.count();
            if count == 0 {
                break;
            }
            current.push(count - 1);
        }
        current
    }

    fn get_next_path(
        mlist: &Arc<LibvlcMediaList>,
        current_path: Option<&[usize]>,
        b_loop: bool,
    ) -> Option<LibvlcMediaListPath> {
        let Some(cur) = current_path else {
            return if mlist.count() > 0 {
                Some(vec![0])
            } else {
                None
            };
        };

        if let Some(sub) = mlist.sublist_at_path(cur)
            && sub.count() > 0
        {
            let mut next = cur.to_vec();
            next.push(0);
            return Some(next);
        }

        let mut ret = cur.to_vec();
        while let Some(last_idx) = ret.len().checked_sub(1) {
            ret[last_idx] += 1;
            let parent = mlist.parentlist_at_path(&ret)?;
            if ret[last_idx] < parent.count() {
                return Some(ret);
            }
            ret.pop();
        }

        if b_loop && mlist.count() > 0 {
            Some(vec![0])
        } else {
            None
        }
    }

    fn get_previous_path(
        mlist: &Arc<LibvlcMediaList>,
        current_path: Option<&[usize]>,
        b_loop: bool,
    ) -> Option<LibvlcMediaListPath> {
        let Some(cur) = current_path else {
            return if mlist.count() > 0 {
                Some(vec![0])
            } else {
                None
            };
        };

        if cur.is_empty() {
            return None;
        }

        let mut ret = cur.to_vec();
        let last_idx = ret.len() - 1;
        if ret[last_idx] == 0 {
            if ret.len() == 1 {
                if b_loop {
                    let count = mlist.count();
                    if count == 0 {
                        return None;
                    }
                    ret[0] = count - 1;
                    return Some(Self::find_last_item(mlist, ret));
                }
                return None;
            }
            ret.pop();
            return Some(ret);
        }

        ret[last_idx] -= 1;
        Some(Self::find_last_item(mlist, ret))
    }

    fn find_next_media_locked(
        mlist: &Arc<LibvlcMediaList>,
        current_path: Option<&[usize]>,
        mode: LibvlcPlaybackMode,
    ) -> Option<Arc<LibvlcMedia>> {
        let next_path = match mode {
            LibvlcPlaybackMode::Repeat => current_path.map(ToOwned::to_owned),
            LibvlcPlaybackMode::Loop => Self::get_next_path(mlist, current_path, true),
            LibvlcPlaybackMode::Default => Self::get_next_path(mlist, current_path, false),
        }?;
        mlist.item_at_path(&next_path)
    }

    fn append_next_media_locked(
        mlist: &Arc<LibvlcMediaList>,
        cursor: &mut Option<LibvlcMediaListPath>,
        following: &mut Vec<Arc<LibvlcMedia>>,
        stop_path: Option<&[usize]>,
    ) {
        loop {
            let next = Self::get_next_path(mlist, cursor.as_deref(), false);
            *cursor = next;
            let Some(ref path) = *cursor else {
                return;
            };
            if let Some(stop) = stop_path
                && path.as_slice() == stop
            {
                return;
            }
            if let Some(md) = mlist.item_at_path(path) {
                following.push(md);
            }
        }
    }

    fn get_following_media_locked(
        mlist: &Arc<LibvlcMediaList>,
        current_path: Option<&[usize]>,
        mode: LibvlcPlaybackMode,
    ) -> Vec<Arc<LibvlcMedia>> {
        let mut following = Vec::new();
        let mut cursor = current_path.map(ToOwned::to_owned);
        Self::append_next_media_locked(mlist, &mut cursor, &mut following, None);

        if mode == LibvlcPlaybackMode::Loop {
            cursor = None;
            Self::append_next_media_locked(mlist, &mut cursor, &mut following, current_path);
        }

        following
    }
}

impl InternalPlayerListener for LibvlcMediaListPlayer {
    fn on_current_media_changed(&self, new_media: Option<Arc<LibvlcMedia>>) {
        let next_media = {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            let Some(mlist) = guard.media_list.clone() else {
                return;
            };
            let path = new_media.as_ref().and_then(|md| mlist.path_of_item(md));
            guard.current_playing_item_path = path;
            Self::find_next_media_locked(
                &mlist,
                guard.current_playing_item_path.as_deref(),
                guard.playback_mode,
            )
        };
        self.media_player.set_next_media(next_media);
    }
}

/// Creates a new `LibvlcMediaListPlayer` (`libvlc_media_list_player_new`).
pub fn libvlc_media_list_player_new(
    p_instance: LibvlcInstance,
    cbs: Option<LibvlcMediaPlayerCbs>,
) -> VlcResult<Arc<LibvlcMediaListPlayer>> {
    LibvlcMediaListPlayer::new(p_instance, cbs)
}

/// Releases a reference to a `LibvlcMediaListPlayer` (`libvlc_media_list_player_release`).
pub fn libvlc_media_list_player_release(p_mlp: Arc<LibvlcMediaListPlayer>) {
    drop(p_mlp);
}

/// Retains a reference to a `LibvlcMediaListPlayer` (`libvlc_media_list_player_retain`).
pub fn libvlc_media_list_player_retain(
    p_mlp: &Arc<LibvlcMediaListPlayer>,
) -> Arc<LibvlcMediaListPlayer> {
    Arc::clone(p_mlp)
}

/// Returns the underlying `LibvlcMediaPlayer` (`libvlc_media_list_player_get_media_player`).
pub fn libvlc_media_list_player_get_media_player(
    p_mlp: &LibvlcMediaListPlayer,
) -> Arc<LibvlcMediaPlayer> {
    p_mlp.get_media_player()
}

/// Sets the media list associated with the player (`libvlc_media_list_player_set_media_list`).
pub fn libvlc_media_list_player_set_media_list(
    p_mlp: &LibvlcMediaListPlayer,
    p_mlist: Arc<LibvlcMediaList>,
) -> VlcResult<()> {
    p_mlp.set_media_list(p_mlist)
}

/// Starts or resumes playback of the media list (`libvlc_media_list_player_play`).
pub fn libvlc_media_list_player_play(p_mlp: &LibvlcMediaListPlayer) -> VlcResult<()> {
    p_mlp.play()
}

/// Toggles pause/resume on the media list (`libvlc_media_list_player_pause`).
pub fn libvlc_media_list_player_pause(p_mlp: &LibvlcMediaListPlayer) {
    p_mlp.pause();
}

/// Pauses (`do_pause != 0`) or resumes (`do_pause == 0`) the media list
/// (`libvlc_media_list_player_set_pause`).
pub fn libvlc_media_list_player_set_pause(p_mlp: &LibvlcMediaListPlayer, do_pause: i32) {
    p_mlp.set_pause(do_pause != 0);
}

/// Returns `true` if the media list player is currently playing
/// (`libvlc_media_list_player_is_playing`).
pub fn libvlc_media_list_player_is_playing(p_mlp: &LibvlcMediaListPlayer) -> bool {
    p_mlp.is_playing()
}

/// Returns the current [`LibvlcState`] (`libvlc_media_list_player_get_state`).
pub fn libvlc_media_list_player_get_state(p_mlp: &LibvlcMediaListPlayer) -> LibvlcState {
    p_mlp.get_state()
}

/// Plays the media list item at `i_index`; returns `0` on success or `-1` if not found
/// (`libvlc_media_list_player_play_item_at_index`).
pub fn libvlc_media_list_player_play_item_at_index(
    p_mlp: &LibvlcMediaListPlayer,
    i_index: i32,
) -> i32 {
    let Ok(idx) = usize::try_from(i_index) else {
        return -1;
    };
    if p_mlp.play_item_at_index(idx).is_ok() {
        0
    } else {
        -1
    }
}

/// Plays `p_md` if it is part of the media list; returns `0` on success or `-1` if not found
/// (`libvlc_media_list_player_play_item`).
pub fn libvlc_media_list_player_play_item(
    p_mlp: &LibvlcMediaListPlayer,
    p_md: &Arc<LibvlcMedia>,
) -> i32 {
    if p_mlp.play_item(p_md).is_ok() {
        0
    } else {
        -1
    }
}

/// Stops playing the media list asynchronously (`libvlc_media_list_player_stop_async`).
pub fn libvlc_media_list_player_stop_async(p_mlp: &LibvlcMediaListPlayer) {
    p_mlp.stop_async();
}

/// Plays the next item from the media list; returns `0` on success or `-1` if none
/// (`libvlc_media_list_player_next`).
pub fn libvlc_media_list_player_next(p_mlp: &LibvlcMediaListPlayer) -> i32 {
    if p_mlp.next().is_ok() { 0 } else { -1 }
}

/// Plays the previous item from the media list; returns `0` on success or `-1` if none
/// (`libvlc_media_list_player_previous`).
pub fn libvlc_media_list_player_previous(p_mlp: &LibvlcMediaListPlayer) -> i32 {
    if p_mlp.previous().is_ok() { 0 } else { -1 }
}

/// Sets the playback mode for the playlist (`libvlc_media_list_player_set_playback_mode`).
pub fn libvlc_media_list_player_set_playback_mode(
    p_mlp: &LibvlcMediaListPlayer,
    e_mode: LibvlcPlaybackMode,
) {
    p_mlp.set_playback_mode(e_mode);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_list(mrls: &[&str]) -> (Arc<LibvlcMediaList>, Vec<Arc<LibvlcMedia>>) {
        let list = LibvlcMediaList::new();
        let mut items = Vec::with_capacity(mrls.len());
        for mrl in mrls {
            let media = LibvlcMedia::with_duration(*mrl, vlc_tick_from_sec(10));
            list.add_media(Arc::clone(&media)).expect("add_media");
            items.push(media);
        }
        (list, items)
    }

    #[test]
    fn playback_mode_constants_and_conversions() {
        assert_eq!(LibvlcPlaybackMode::Default.as_raw(), LIBVLC_PLAYBACK_MODE_DEFAULT);
        assert_eq!(LibvlcPlaybackMode::Loop.as_raw(), LIBVLC_PLAYBACK_MODE_LOOP);
        assert_eq!(LibvlcPlaybackMode::Repeat.as_raw(), LIBVLC_PLAYBACK_MODE_REPEAT);

        assert_eq!(LibvlcPlaybackMode::try_from(0), Ok(LibvlcPlaybackMode::Default));
        assert_eq!(LibvlcPlaybackMode::try_from(1), Ok(LibvlcPlaybackMode::Loop));
        assert_eq!(LibvlcPlaybackMode::try_from(2), Ok(LibvlcPlaybackMode::Repeat));
        assert!(matches!(
            LibvlcPlaybackMode::try_from(99),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn sequential_navigation_pause_and_stop_transitions() {
        let mlp = libvlc_media_list_player_new(LibvlcInstance::default(), None).expect("new");
        let (list, items) = make_list(&["file:///a.mkv", "file:///b.mkv", "file:///c.mkv"]);
        libvlc_media_list_player_set_media_list(&mlp, list).expect("set_media_list");

        assert!(!libvlc_media_list_player_is_playing(&mlp));
        assert_eq!(libvlc_media_list_player_get_state(&mlp), LibvlcState::NothingSpecial);

        libvlc_media_list_player_play(&mlp).expect("play first");
        assert!(libvlc_media_list_player_is_playing(&mlp));
        assert!(Arc::ptr_eq(&mlp.current_media().unwrap(), &items[0]));

        libvlc_media_list_player_set_pause(&mlp, 1);
        assert_eq!(libvlc_media_list_player_get_state(&mlp), LibvlcState::Paused);
        assert!(!libvlc_media_list_player_is_playing(&mlp));

        libvlc_media_list_player_pause(&mlp);
        assert_eq!(libvlc_media_list_player_get_state(&mlp), LibvlcState::Playing);

        assert_eq!(libvlc_media_list_player_next(&mlp), 0);
        assert!(Arc::ptr_eq(&mlp.current_media().unwrap(), &items[1]));
        assert_eq!(libvlc_media_list_player_previous(&mlp), 0);
        assert!(Arc::ptr_eq(&mlp.current_media().unwrap(), &items[0]));
        // Default mode stops at start boundary on previous().
        assert_eq!(libvlc_media_list_player_previous(&mlp), -1);

        libvlc_media_list_player_stop_async(&mlp);
        assert_eq!(libvlc_media_list_player_get_state(&mlp), LibvlcState::Stopped);
        assert!(mlp.current_path().is_none());
    }

    #[test]
    fn loop_repeat_and_eos_advancement() {
        let mlp = libvlc_media_list_player_new(LibvlcInstance::default(), None).expect("new");
        let (list, items) = make_list(&["file:///1.mp4", "file:///2.mp4"]);
        libvlc_media_list_player_set_media_list(&mlp, list).expect("set_media_list");
        libvlc_media_list_player_set_playback_mode(&mlp, LibvlcPlaybackMode::Loop);

        assert_eq!(libvlc_media_list_player_play_item_at_index(&mlp, 1), 0);
        assert!(Arc::ptr_eq(&mlp.current_media().unwrap(), &items[1]));

        // EOS in Loop mode wraps around to item 0.
        let mp = libvlc_media_list_player_get_media_player(&mlp);
        mp.advance_on_eos();
        assert!(Arc::ptr_eq(&mlp.current_media().unwrap(), &items[0]));
        assert!(libvlc_media_list_player_is_playing(&mlp));

        // Previous from index 0 in Loop mode wraps to last item.
        assert_eq!(libvlc_media_list_player_previous(&mlp), 0);
        assert!(Arc::ptr_eq(&mlp.current_media().unwrap(), &items[1]));

        // Repeat mode keeps playing the same item on EOS and next().
        libvlc_media_list_player_set_playback_mode(&mlp, LibvlcPlaybackMode::Repeat);
        mp.advance_on_eos();
        assert!(Arc::ptr_eq(&mlp.current_media().unwrap(), &items[1]));
        assert_eq!(libvlc_media_list_player_next(&mlp), 0);
        assert!(Arc::ptr_eq(&mlp.current_media().unwrap(), &items[1]));
    }

    #[test]
    fn nested_subitems_and_seamless_list_replacement() {
        let mlp = libvlc_media_list_player_new(LibvlcInstance::default(), None).expect("new");
        let (list1, items1) = make_list(&["file:///root0.mkv", "file:///root1.mkv", "file:///root2.mkv"]);
        let (sub, sub_items) = make_list(&["file:///sub0.mkv"]);
        items1[0].set_subitems(Some(sub));

        libvlc_media_list_player_set_media_list(&mlp, list1).expect("set_media_list");
        assert_eq!(libvlc_media_list_player_play_item(&mlp, &items1[0]), 0);
        assert_eq!(mlp.current_path(), Some(vec![0]));

        // Next descends into subitems, then advances to root1.
        assert_eq!(libvlc_media_list_player_next(&mlp), 0);
        assert_eq!(mlp.current_path(), Some(vec![0, 0]));
        assert!(Arc::ptr_eq(&mlp.current_media().unwrap(), &sub_items[0]));
        assert_eq!(libvlc_media_list_player_next(&mlp), 0);
        assert_eq!(mlp.current_path(), Some(vec![1]));

        // Replace list without root1, keeping root2: playback switches seamlessly to root2.
        let list2 = LibvlcMediaList::new();
        list2.add_media(Arc::clone(&items1[2])).expect("add root2");
        libvlc_media_list_player_set_media_list(&mlp, list2).expect("replace list");
        assert!(libvlc_media_list_player_is_playing(&mlp));
        assert!(Arc::ptr_eq(&mlp.current_media().unwrap(), &items1[2]));
        assert_eq!(mlp.current_path(), Some(vec![0]));

        // Replace with empty list stops playback.
        let empty = LibvlcMediaList::new();
        libvlc_media_list_player_set_media_list(&mlp, empty).expect("empty list");
        assert_eq!(libvlc_media_list_player_get_state(&mlp), LibvlcState::Stopped);
        assert_eq!(libvlc_media_list_player_play_item_at_index(&mlp, 0), -1);
    }
}
