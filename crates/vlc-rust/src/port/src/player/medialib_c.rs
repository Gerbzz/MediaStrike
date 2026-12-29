//! Pure-Rust port of `videolan/vlc` `src/player/medialib.c` — Player / Media Library interactions.
//!
//! Upstream source: `src/player/medialib.c` (~299 LOC)
//! Copyright © 2018-2019 VLC authors and VideoLAN
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`) / GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`), matching upstream `videolan/vlc` provenance.

use std::collections::HashMap;

use crate::prelude::*;

/// VLC variable name controlling whether playback position is restored from the media library.
pub const VAR_RESTORE_PLAYBACK_POS: &str = "restore-playback-pos";
/// VLC variable name controlling whether playback states (rate, tracks, vout filters) are restored.
pub const VAR_RESTORE_PLAYBACK_STATES: &str = "restore-playback-states";
/// VLC variable name controlling whether recent playback progress is saved.
pub const VAR_SAVE_RECENTPLAY: &str = "save-recentplay";

/// Video output variable names persisted in medialib playback states.
pub const VAR_ZOOM: &str = "zoom";
pub const VAR_ASPECT_RATIO: &str = "aspect-ratio";
pub const VAR_CROP: &str = "crop";
pub const VAR_DEINTERLACE_MODE: &str = "deinterlace-mode";
pub const VAR_DEINTERLACE: &str = "deinterlace";
pub const VAR_VIDEO_FILTER: &str = "video-filter";

/// `enum vlc_player_restore_playback_pos` from `include/vlc_player.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcPlayerRestorePlaybackPos {
    #[default]
    Never = 0,
    Ask = 1,
    Always = 2,
}

impl VlcPlayerRestorePlaybackPos {
    /// Converts a VLC integer variable value into `VlcPlayerRestorePlaybackPos`.
    pub const fn from_int(val: i64) -> Self {
        match val {
            1 => Self::Ask,
            2 => Self::Always,
            _ => Self::Never,
        }
    }
}

/// `enum vlc_ml_media_type_t` from `include/vlc_media_library.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcMlMediaType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
}

/// Internal restore point mode in `struct vlc_player_input::ml.restore` (`src/player/player.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerRestorePoint {
    Title,
    Position,
    #[default]
    None,
}

/// `enum vlc_vout_order` from `include/vlc_player.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVoutOrder {
    #[default]
    Primary,
    Secondary,
}

/// `vlc_ml_playback_states_all` from `include/vlc_media_library.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMlPlaybackStatesAll {
    pub rate: f32,
    pub zoom: f32,
    pub current_title: i32,
    pub current_video_track: Option<String>,
    pub current_audio_track: Option<String>,
    pub current_subtitle_track: Option<String>,
    pub aspect_ratio: Option<String>,
    pub crop: Option<String>,
    pub deinterlace: Option<String>,
    pub video_filter: Option<String>,
}

impl Default for VlcMlPlaybackStatesAll {
    fn default() -> Self {
        Self {
            rate: 0.0,
            zoom: -1.0,
            current_title: -1,
            current_video_track: None,
            current_audio_track: None,
            current_subtitle_track: None,
            aspect_ratio: None,
            crop: None,
            deinterlace: None,
            video_filter: None,
        }
    }
}

impl VlcMlPlaybackStatesAll {
    /// Mirrors `vlc_ml_playback_states_all_release` / `vlc_ml_release(&input->ml.states)`.
    pub fn release(&mut self) {
        self.current_video_track = None;
        self.current_audio_track = None;
        self.current_subtitle_track = None;
        self.aspect_ratio = None;
        self.crop = None;
        self.deinterlace = None;
        self.video_filter = None;
    }
}

/// Subset of `vlc_ml_media_t` used by `src/player/medialib.c`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMlMedia {
    pub id: i64,
    pub media_type: VlcMlMediaType,
    pub progress: f64,
    pub uri: String,
}

/// `input->ml` state block from `struct vlc_player_input` (`src/player/player.h`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcPlayerInputMlState {
    pub states: VlcMlPlaybackStatesAll,
    pub restore: VlcPlayerRestorePoint,
    pub pos: f32,
    pub restore_states: bool,
    pub delay_restore: bool,
    pub has_video_tracks: bool,
    pub has_audio_tracks: bool,
}

/// Track descriptor corresponding to `struct vlc_player_track_priv`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayerTrackPriv {
    pub es_id: String,
    pub category: EsCategory,
    pub selected: bool,
    pub vout_id: Option<usize>,
    pub vout_order: VlcVoutOrder,
}

/// Pure-Rust VLC object variable store backing `var_Inherit*`, `var_Get*`, and `var_Set*`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcVarStore {
    vars: HashMap<String, VlcValue>,
}

impl VlcVarStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_value(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    pub fn unset(&mut self, name: &str) {
        self.vars.remove(name);
    }

    pub fn inherit_integer(&self, name: &str) -> i64 {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) => *v,
            _ => 0,
        }
    }

    pub fn inherit_bool(&self, name: &str) -> bool {
        match self.vars.get(name) {
            Some(VlcValue::Bool(v)) => *v,
            _ => false,
        }
    }

    pub fn get_bool(&self, name: &str) -> bool {
        self.inherit_bool(name)
    }

    pub fn get_float(&self, name: &str) -> f32 {
        match self.vars.get(name) {
            Some(VlcValue::Float(v)) => *v,
            _ => 0.0,
        }
    }

    /// Mirrors `var_GetNonEmptyString`: returns `None` if unset or empty.
    pub fn get_non_empty_string(&self, name: &str) -> Option<String> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) if !s.is_empty() => Some(s.clone()),
            _ => None,
        }
    }

    pub fn set_float(&mut self, name: impl Into<String>, val: f32) {
        self.vars.insert(name.into(), VlcValue::Float(val));
    }

    pub fn set_integer(&mut self, name: impl Into<String>, val: i64) {
        self.vars.insert(name.into(), VlcValue::Int(val));
    }

    pub fn set_bool(&mut self, name: impl Into<String>, val: bool) {
        self.vars.insert(name.into(), VlcValue::Bool(val));
    }

    pub fn set_string(&mut self, name: impl Into<String>, val: Option<&str>) {
        let key: String = name.into();
        match val {
            Some(s) => {
                self.vars.insert(key, VlcValue::String(s.to_string()));
            }
            None => {
                self.vars.remove(&key);
            }
        }
    }
}

/// Minimal `input_item_t` representation carrying the media MRL/URI (`psz_uri`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcInputItem {
    pub uri: String,
}

/// Minimal `input_thread_t` representation (`input->thread`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcInputThread {
    pub item: Option<VlcInputItem>,
    pub vars: VlcVarStore,
    pub position: f64,
    pub fast_seek: bool,
}

impl VlcInputThread {
    pub fn new(uri: impl Into<String>) -> Self {
        Self {
            item: Some(VlcInputItem { uri: uri.into() }),
            vars: VlcVarStore::new(),
            position: 0.0,
            fast_seek: false,
        }
    }

    /// Mirrors `input_SetPosition(input->thread, pos, b_fast)`.
    pub fn set_position(&mut self, pos: f64, fast: bool) {
        self.position = pos;
        self.fast_seek = fast;
    }
}

/// Minimal `vout_thread_t` representation holding video output variables.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcVoutThread {
    pub id: usize,
    pub vars: VlcVarStore,
}

impl VlcVoutThread {
    pub fn new(id: usize) -> Self {
        let mut vars = VlcVarStore::new();
        vars.set_float(VAR_ZOOM, 1.0);
        Self { id, vars }
    }
}

/// Rust counterpart of `struct vlc_player_input` for medialib interactions.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlayerInput {
    pub thread: VlcInputThread,
    pub rate: f32,
    pub position: f64,
    pub title_selected: usize,
    pub video_tracks: Vec<VlcPlayerTrackPriv>,
    pub audio_tracks: Vec<VlcPlayerTrackPriv>,
    pub spu_tracks: Vec<VlcPlayerTrackPriv>,
    pub selected_track_ids_applied: Vec<(EsCategory, String)>,
    pub ml: VlcPlayerInputMlState,
}

impl VlcPlayerInput {
    pub fn new(uri: impl Into<String>) -> Self {
        Self {
            thread: VlcInputThread::new(uri),
            rate: 1.0,
            position: 0.0,
            title_selected: 0,
            video_tracks: Vec::new(),
            audio_tracks: Vec::new(),
            spu_tracks: Vec::new(),
            selected_track_ids_applied: Vec::new(),
            ml: VlcPlayerInputMlState::default(),
        }
    }

    fn tracks_for_category(&self, cat: EsCategory) -> &[VlcPlayerTrackPriv] {
        match cat {
            EsCategory::Video => &self.video_tracks,
            EsCategory::Audio => &self.audio_tracks,
            EsCategory::Spu => &self.spu_tracks,
            _ => &[],
        }
    }

    fn tracks_for_category_mut(&mut self, cat: EsCategory) -> Option<&mut Vec<VlcPlayerTrackPriv>> {
        match cat {
            EsCategory::Video => Some(&mut self.video_tracks),
            EsCategory::Audio => Some(&mut self.audio_tracks),
            EsCategory::Spu => Some(&mut self.spu_tracks),
            _ => None,
        }
    }

    /// Mirrors `vlc_player_input_SelectTracksByStringIds`.
    pub fn select_tracks_by_string_ids(&mut self, cat: EsCategory, ids: &str) {
        self.selected_track_ids_applied
            .push((cat, ids.to_string()));
        let wanted: Vec<&str> = ids.split(',').filter(|s| !s.is_empty()).collect();
        if let Some(tracks) = self.tracks_for_category_mut(cat) {
            for track in tracks.iter_mut() {
                track.selected = wanted.iter().any(|id| *id == track.es_id);
            }
        }
    }

    /// Mirrors `vlc_player_input_GetSelectedTrackStringIds`.
    pub fn get_selected_track_string_ids(&self, cat: EsCategory) -> Option<String> {
        let selected: Vec<&str> = self
            .tracks_for_category(cat)
            .iter()
            .filter(|t| t.selected)
            .map(|t| t.es_id.as_str())
            .collect();
        if selected.is_empty() {
            None
        } else {
            Some(selected.join(","))
        }
    }
}

/// Rust counterpart of `vlc_player_t` for medialib interactions.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlayer {
    pub is_main_player: bool,
    pub locked: bool,
    pub rate: f32,
    pub vouts: Vec<VlcVoutThread>,
    pub primary_vout_id: Option<usize>,
    pub input: Option<VlcPlayerInput>,
}

impl Default for VlcPlayer {
    fn default() -> Self {
        Self {
            is_main_player: true,
            locked: true,
            rate: 1.0,
            vouts: Vec::new(),
            primary_vout_id: None,
            input: None,
        }
    }
}

impl VlcPlayer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `vlc_player_assert_locked(player)`.
    pub fn assert_locked(&self) {
        assert!(self.locked, "vlc_player_t must be locked");
    }

    /// Mirrors `vlc_player_ChangeRate(player, rate)`.
    pub fn change_rate(&mut self, rate: f32) {
        self.rate = rate;
        if let Some(ref mut input) = self.input {
            input.rate = rate;
        }
    }

    /// Mirrors `vlc_player_vout_Hold(player)`.
    pub fn vout_hold_mut(&mut self) -> Option<&mut VlcVoutThread> {
        if let Some(primary_id) = self.primary_vout_id {
            if let Some(pos) = self.vouts.iter().position(|v| v.id == primary_id) {
                return self.vouts.get_mut(pos);
            }
        }
        self.vouts.first_mut()
    }

    /// Mirrors `vlc_player_GetEsIdVout(player, es_id, &order)`.
    pub fn get_es_id_vout(
        &self,
        input: &VlcPlayerInput,
        es_id: &str,
    ) -> Option<(&VlcVoutThread, VlcVoutOrder)> {
        let track = input.video_tracks.iter().find(|t| t.es_id == es_id)?;
        let vout_id = track.vout_id.or(self.primary_vout_id)?;
        let vout = self.vouts.iter().find(|v| v.id == vout_id)?;
        Some((vout, track.vout_order))
    }
}

/// Trait abstracting `vlc_medialibrary_t` operations used by `src/player/medialib.c`.
pub trait VlcMediaLibrary {
    fn get_media_by_mrl(&self, mrl: &str) -> Option<VlcMlMedia>;
    fn new_external_media(&mut self, mrl: &str) -> VlcResult<VlcMlMedia>;
    fn media_set_type(&mut self, media_id: i64, media_type: VlcMlMediaType) -> VlcResult<()>;
    fn media_get_all_playback_pref(&self, media_id: i64) -> VlcResult<VlcMlPlaybackStatesAll>;
    fn media_update_progress(&mut self, media_id: i64, progress: f64) -> VlcResult<()>;
    fn media_set_all_playback_states(
        &mut self,
        media_id: i64,
        states: &VlcMlPlaybackStatesAll,
    ) -> VlcResult<()>;
}

/// Self-contained in-memory `VlcMediaLibrary` implementation for standalone use and testing.
#[derive(Debug, Clone, Default)]
pub struct InMemoryMediaLibrary {
    next_id: i64,
    media_by_id: HashMap<i64, VlcMlMedia>,
    id_by_mrl: HashMap<String, i64>,
    states_by_id: HashMap<i64, VlcMlPlaybackStatesAll>,
}

impl InMemoryMediaLibrary {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            media_by_id: HashMap::new(),
            id_by_mrl: HashMap::new(),
            states_by_id: HashMap::new(),
        }
    }

    pub fn insert_media(
        &mut self,
        mrl: impl Into<String>,
        media_type: VlcMlMediaType,
        progress: f64,
        states: VlcMlPlaybackStatesAll,
    ) -> i64 {
        let uri = mrl.into();
        let id = self.next_id;
        self.next_id += 1;
        let media = VlcMlMedia {
            id,
            media_type,
            progress,
            uri: uri.clone(),
        };
        self.id_by_mrl.insert(uri, id);
        self.media_by_id.insert(id, media);
        self.states_by_id.insert(id, states);
        id
    }

    pub fn stored_states(&self, media_id: i64) -> Option<&VlcMlPlaybackStatesAll> {
        self.states_by_id.get(&media_id)
    }
}

impl VlcMediaLibrary for InMemoryMediaLibrary {
    fn get_media_by_mrl(&self, mrl: &str) -> Option<VlcMlMedia> {
        let id = self.id_by_mrl.get(mrl)?;
        self.media_by_id.get(id).cloned()
    }

    fn new_external_media(&mut self, mrl: &str) -> VlcResult<VlcMlMedia> {
        if let Some(existing) = self.get_media_by_mrl(mrl) {
            return Ok(existing);
        }
        let id = self.insert_media(
            mrl,
            VlcMlMediaType::Unknown,
            0.0,
            VlcMlPlaybackStatesAll::default(),
        );
        self.media_by_id
            .get(&id)
            .cloned()
            .ok_or_else(|| VlcError::Generic("failed to insert external media".to_string()))
    }

    fn media_set_type(&mut self, media_id: i64, media_type: VlcMlMediaType) -> VlcResult<()> {
        let media = self
            .media_by_id
            .get_mut(&media_id)
            .ok_or_else(|| VlcError::NotFound(format!("media id {media_id}")))?;
        media.media_type = media_type;
        Ok(())
    }

    fn media_get_all_playback_pref(&self, media_id: i64) -> VlcResult<VlcMlPlaybackStatesAll> {
        if !self.media_by_id.contains_key(&media_id) {
            return Err(VlcError::NotFound(format!("media id {media_id}")));
        }
        Ok(self
            .states_by_id
            .get(&media_id)
            .cloned()
            .unwrap_or_default())
    }

    fn media_update_progress(&mut self, media_id: i64, progress: f64) -> VlcResult<()> {
        let media = self
            .media_by_id
            .get_mut(&media_id)
            .ok_or_else(|| VlcError::NotFound(format!("media id {media_id}")))?;
        media.progress = progress;
        Ok(())
    }

    fn media_set_all_playback_states(
        &mut self,
        media_id: i64,
        states: &VlcMlPlaybackStatesAll,
    ) -> VlcResult<()> {
        if !self.media_by_id.contains_key(&media_id) {
            return Err(VlcError::NotFound(format!("media id {media_id}")));
        }
        self.states_by_id.insert(media_id, states.clone());
        Ok(())
    }
}

/// Restores media library playback position and states onto `input`.
///
/// Direct port of `vlc_player_input_RestoreMlStates` (`src/player/medialib.c`).
pub fn vlc_player_input_RestoreMlStates(
    player: &mut VlcPlayer,
    input: &mut VlcPlayerInput,
    ml: Option<&dyn VlcMediaLibrary>,
    force_pos: bool,
) {
    player.assert_locked();

    let restore_pos = if force_pos {
        VlcPlayerRestorePlaybackPos::Always
    } else {
        VlcPlayerRestorePlaybackPos::from_int(
            input.thread.vars.inherit_integer(VAR_RESTORE_PLAYBACK_POS),
        )
    };

    let restore_states = input.thread.vars.inherit_bool(VAR_RESTORE_PLAYBACK_STATES);

    let Some(ml) = ml else {
        return;
    };
    let Some(item) = input.thread.item.as_ref() else {
        return;
    };
    let Some(media) = ml.get_media_by_mrl(&item.uri) else {
        return;
    };
    if media.media_type != VlcMlMediaType::Video {
        return;
    }
    let Ok(states) = ml.media_get_all_playback_pref(media.id) else {
        return;
    };
    input.ml.states = states;

    input.ml.restore = if restore_pos == VlcPlayerRestorePlaybackPos::Always {
        VlcPlayerRestorePoint::Title
    } else {
        VlcPlayerRestorePoint::None
    };
    input.ml.restore_states = restore_states;

    // If we are aiming at a specific title, wait for it to be added, and
    // only then select it & set the position.
    // If we're not aiming at a specific title, just set the position now.
    if restore_pos == VlcPlayerRestorePlaybackPos::Always
        && input.ml.states.current_title == -1
        && media.progress > 0.0
    {
        input.thread.set_position(media.progress, false);
    } else if restore_pos == VlcPlayerRestorePlaybackPos::Ask && media.progress > 0.0 {
        input.ml.delay_restore = true;
        input.ml.pos = media.progress as f32;
    }

    let media_progress_done = media;
    drop(media_progress_done);

    if !restore_states {
        return;
    }
    if input.ml.states.rate != 0.0_f32 {
        let rate = input.ml.states.rate;
        player.change_rate(rate);
        input.rate = rate;
    }

    if let Some(video_track_ids) = input.ml.states.current_video_track.clone() {
        input.select_tracks_by_string_ids(EsCategory::Video, &video_track_ids);
    }
    if let Some(audio_track_ids) = input.ml.states.current_audio_track.clone() {
        input.select_tracks_by_string_ids(EsCategory::Audio, &audio_track_ids);
    }
    if let Some(subtitle_track_ids) = input.ml.states.current_subtitle_track.clone() {
        input.select_tracks_by_string_ids(EsCategory::Spu, &subtitle_track_ids);
    }

    if let Some(vout) = player.vout_hold_mut() {
        if input.ml.states.zoom >= 0.0_f32 {
            vout.vars.set_float(VAR_ZOOM, input.ml.states.zoom);
        } else {
            vout.vars.set_float(VAR_ZOOM, 1.0_f32);
        }

        vout.vars
            .set_string(VAR_ASPECT_RATIO, input.ml.states.aspect_ratio.as_deref());

        if let Some(ref deinterlace) = input.ml.states.deinterlace {
            vout.vars
                .set_string(VAR_DEINTERLACE_MODE, Some(deinterlace.as_str()));
            vout.vars.set_integer(VAR_DEINTERLACE, 1);
        } else {
            vout.vars.set_string(VAR_DEINTERLACE_MODE, None);
            vout.vars.set_integer(VAR_DEINTERLACE, 0);
        }

        vout.vars
            .set_string(VAR_VIDEO_FILTER, input.ml.states.video_filter.as_deref());
    }
}

/// Infers and persists the media type when an entry starts as `VlcMlMediaType::Unknown`.
///
/// Direct port of `vlc_player_UpdateMediaType` (`src/player/medialib.c`).
pub fn vlc_player_UpdateMediaType(
    input: &VlcPlayerInput,
    ml: &mut dyn VlcMediaLibrary,
    media: &mut VlcMlMedia,
) -> bool {
    assert_eq!(media.media_type, VlcMlMediaType::Unknown);
    let media_type = if input.ml.has_video_tracks {
        VlcMlMediaType::Video
    } else if input.ml.has_audio_tracks {
        VlcMlMediaType::Audio
    } else {
        return false;
    };
    if ml.media_set_type(media.id, media_type).is_err() {
        return false;
    }
    media.media_type = media_type;
    true
}

/// Compares a stored state string against the current input state string.
///
/// We only want to save these states if they are different, and not the
/// default values (`None`), so either one is `None` and the other isn't, or
/// they are both `Some` and differ lexicographically. Otherwise `target` is
/// cleared to `None` so it is not persisted as a change.
///
/// Direct port of `vlc_player_CompareAssignState` (`src/player/medialib.c`).
pub fn vlc_player_CompareAssignState(target: &mut Option<String>, input: Option<String>) {
    if *target != input {
        *target = input;
    } else {
        *target = None;
    }
}

/// Saves changed playback progress and states for `input` back to the media library.
///
/// Direct port of `vlc_player_UpdateMLStates` (`src/player/medialib.c`).
pub fn vlc_player_UpdateMLStates(
    player: &VlcPlayer,
    input: &mut VlcPlayerInput,
    ml: Option<&mut dyn VlcMediaLibrary>,
) {
    // Do not save states for any secondary player. If this player's parent is
    // the main vlc object, then it's the main player.
    if !player.is_main_player {
        return;
    }

    let Some(ml) = ml else {
        return;
    };
    let Some(uri) = input.thread.item.as_ref().map(|item| item.uri.clone()) else {
        return;
    };
    let mut media = match ml.get_media_by_mrl(&uri) {
        Some(m) => m,
        None => {
            // We don't know this media yet, let's add it as an external media so
            // we can still store its playback preferences.
            match ml.new_external_media(&uri) {
                Ok(m) => m,
                Err(_) => return,
            }
        }
    };

    if media.media_type == VlcMlMediaType::Unknown && !vlc_player_UpdateMediaType(input, ml, &mut media) {
        return;
    }
    debug_assert_ne!(media.media_type, VlcMlMediaType::Unknown);

    if input.thread.vars.get_bool(VAR_SAVE_RECENTPLAY) {
        let _ = ml.media_update_progress(media.id, input.position);
    }

    // If the value changed during the playback, update it in the medialibrary.
    // If not, set each state to their "unset" values, so that they aren't saved
    // in database.
    if (input.ml.states.current_title == -1 && input.title_selected != 0)
        || (input.ml.states.current_title != -1
            && input.ml.states.current_title != input.title_selected as i32)
    {
        input.ml.states.current_title = input.title_selected as i32;
    } else {
        input.ml.states.current_title = -1;
    }

    // We use 0.0 to signal an unsaved rate. We want to save it to the ml if it
    // changed, and if it's not the player's default value when the value was
    // never saved in the ML.
    if input.rate != input.ml.states.rate
        && (input.rate != 1.0_f32 || input.ml.states.rate != 0.0_f32)
    {
        input.ml.states.rate = input.rate;
    } else {
        input.ml.states.rate = -1.0_f32;
    }

    let mut primary_vout: Option<&VlcVoutThread> = None;
    for t in &input.video_tracks {
        if !t.selected {
            continue;
        }
        if let Some((vout, order)) = player.get_es_id_vout(input, &t.es_id) {
            if order == VlcVoutOrder::Primary {
                primary_vout = Some(vout);
                break;
            }
        }
    }

    if let Some(vout) = primary_vout {
        let aspect_ratio = vout.vars.get_non_empty_string(VAR_ASPECT_RATIO);
        let crop = vout.vars.get_non_empty_string(VAR_CROP);
        let deinterlace = vout.vars.get_non_empty_string(VAR_DEINTERLACE_MODE);
        let video_filter = vout.vars.get_non_empty_string(VAR_VIDEO_FILTER);

        vlc_player_CompareAssignState(&mut input.ml.states.aspect_ratio, aspect_ratio);
        vlc_player_CompareAssignState(&mut input.ml.states.crop, crop);
        vlc_player_CompareAssignState(&mut input.ml.states.deinterlace, deinterlace);
        vlc_player_CompareAssignState(&mut input.ml.states.video_filter, video_filter);

        if input.ml.states.deinterlace.as_deref() == Some("auto") {
            input.ml.states.deinterlace = None;
        }

        let zoom = vout.vars.get_float(VAR_ZOOM);
        if zoom != input.ml.states.zoom && (zoom != 1.0_f32 && input.ml.states.zoom >= 0.0_f32) {
            input.ml.states.zoom = zoom;
        } else {
            input.ml.states.zoom = -1.0_f32;
        }
    }

    let video_track_ids = input.get_selected_track_string_ids(EsCategory::Video);
    let audio_track_ids = input.get_selected_track_string_ids(EsCategory::Audio);
    let subtitle_track_ids = input.get_selected_track_string_ids(EsCategory::Spu);

    vlc_player_CompareAssignState(&mut input.ml.states.current_video_track, video_track_ids);
    vlc_player_CompareAssignState(&mut input.ml.states.current_audio_track, audio_track_ids);
    vlc_player_CompareAssignState(
        &mut input.ml.states.current_subtitle_track,
        subtitle_track_ids,
    );

    let _ = ml.media_set_all_playback_states(media.id, &input.ml.states);

    input.ml.states.release();
}

/// Restores the previous playback position of the player's current media.
///
/// Direct port of `vlc_player_RestorePlaybackPos` (`src/player/medialib.c`).
pub fn vlc_player_RestorePlaybackPos(player: &mut VlcPlayer, ml: Option<&dyn VlcMediaLibrary>) {
    if let Some(mut input) = player.input.take() {
        vlc_player_input_RestoreMlStates(player, &mut input, ml, true);
        player.input = Some(input);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restore_ml_states_always_vs_ask_and_vout_vars() {
        let mut ml = InMemoryMediaLibrary::new();
        ml.insert_media(
            "file:///movie.mkv",
            VlcMlMediaType::Video,
            0.42,
            VlcMlPlaybackStatesAll {
                rate: 1.5,
                zoom: 1.25,
                current_title: -1,
                current_video_track: Some("v/1".to_string()),
                current_audio_track: Some("a/2".to_string()),
                current_subtitle_track: None,
                aspect_ratio: Some("16:9".to_string()),
                crop: None,
                deinterlace: Some("yadif".to_string()),
                video_filter: Some("adjust".to_string()),
            },
        );

        let mut player = VlcPlayer::new();
        player.vouts.push(VlcVoutThread::new(1));
        player.primary_vout_id = Some(1);

        let mut input = VlcPlayerInput::new("file:///movie.mkv");
        input
            .thread
            .vars
            .set_integer(VAR_RESTORE_PLAYBACK_POS, VlcPlayerRestorePlaybackPos::Ask as i64);
        input
            .thread
            .vars
            .set_bool(VAR_RESTORE_PLAYBACK_STATES, true);
        input.video_tracks.push(VlcPlayerTrackPriv {
            es_id: "v/1".to_string(),
            category: EsCategory::Video,
            selected: false,
            vout_id: Some(1),
            vout_order: VlcVoutOrder::Primary,
        });
        input.audio_tracks.push(VlcPlayerTrackPriv {
            es_id: "a/2".to_string(),
            category: EsCategory::Audio,
            selected: false,
            vout_id: None,
            vout_order: VlcVoutOrder::Primary,
        });

        vlc_player_input_RestoreMlStates(&mut player, &mut input, Some(&ml), false);
        assert!(input.ml.delay_restore);
        assert!((input.ml.pos - 0.42).abs() < 1e-6);
        assert_eq!(input.ml.restore, VlcPlayerRestorePoint::None);
        assert_eq!(input.thread.position, 0.0);
        assert_eq!(player.rate, 1.5);
        assert!(input.video_tracks[0].selected);
        assert!(input.audio_tracks[0].selected);

        let vout = player.vout_hold_mut().unwrap();
        assert_eq!(vout.vars.get_float(VAR_ZOOM), 1.25);
        assert_eq!(
            vout.vars.get_non_empty_string(VAR_ASPECT_RATIO).as_deref(),
            Some("16:9")
        );
        assert_eq!(
            vout.vars.get_non_empty_string(VAR_DEINTERLACE_MODE).as_deref(),
            Some("yadif")
        );
        assert_eq!(vout.vars.inherit_integer(VAR_DEINTERLACE), 1);
        assert_eq!(
            vout.vars.get_non_empty_string(VAR_VIDEO_FILTER).as_deref(),
            Some("adjust")
        );

        // Now test force_pos via vlc_player_RestorePlaybackPos
        player.input = Some(input);
        vlc_player_RestorePlaybackPos(&mut player, Some(&ml));
        let restored = player.input.as_ref().unwrap();
        assert_eq!(restored.ml.restore, VlcPlayerRestorePoint::Title);
        assert!((restored.thread.position - 0.42).abs() < 1e-6);
        assert!(!restored.thread.fast_seek);
    }

    #[test]
    fn compare_assign_state_only_persists_deltas() {
        let mut target = Some("16:9".to_string());
        vlc_player_CompareAssignState(&mut target, Some("16:9".to_string()));
        assert_eq!(target, None);

        let mut target = Some("16:9".to_string());
        vlc_player_CompareAssignState(&mut target, Some("4:3".to_string()));
        assert_eq!(target.as_deref(), Some("4:3"));

        let mut target = Some("16:9".to_string());
        vlc_player_CompareAssignState(&mut target, None);
        assert_eq!(target, None);

        let mut target = None;
        vlc_player_CompareAssignState(&mut target, Some("21:9".to_string()));
        assert_eq!(target.as_deref(), Some("21:9"));

        let mut target = None;
        vlc_player_CompareAssignState(&mut target, None);
        assert_eq!(target, None);
    }

    #[test]
    fn update_ml_states_creates_external_media_and_ignores_auto_deinterlace() {
        let mut ml = InMemoryMediaLibrary::new();
        let mut player = VlcPlayer::new();
        let mut vout = VlcVoutThread::new(7);
        vout.vars.set_string(VAR_ASPECT_RATIO, Some("4:3"));
        vout.vars.set_string(VAR_DEINTERLACE_MODE, Some("auto"));
        vout.vars.set_float(VAR_ZOOM, 1.5);
        player.vouts.push(vout);
        player.primary_vout_id = Some(7);

        let mut input = VlcPlayerInput::new("https://example.org/stream.mp4");
        input.thread.vars.set_bool(VAR_SAVE_RECENTPLAY, true);
        input.position = 0.75;
        input.rate = 1.25;
        input.title_selected = 2;
        input.ml.has_video_tracks = true;
        input.ml.states.zoom = 0.0;
        input.video_tracks.push(VlcPlayerTrackPriv {
            es_id: "video/0".to_string(),
            category: EsCategory::Video,
            selected: true,
            vout_id: Some(7),
            vout_order: VlcVoutOrder::Primary,
        });

        vlc_player_UpdateMLStates(&player, &mut input, Some(&mut ml));

        let media = ml
            .get_media_by_mrl("https://example.org/stream.mp4")
            .expect("external media should be created");
        assert_eq!(media.media_type, VlcMlMediaType::Video);
        assert!((media.progress - 0.75).abs() < 1e-6);

        let saved = ml.stored_states(media.id).unwrap();
        assert_eq!(saved.current_title, 2);
        assert_eq!(saved.rate, 1.25);
        assert_eq!(saved.zoom, 1.5);
        assert_eq!(saved.aspect_ratio.as_deref(), Some("4:3"));
        assert_eq!(saved.deinterlace, None);
        assert_eq!(saved.current_video_track.as_deref(), Some("video/0"));
    }

    #[test]
    fn secondary_player_does_not_update_ml_states() {
        let mut ml = InMemoryMediaLibrary::new();
        let mut player = VlcPlayer::new();
        player.is_main_player = false;

        let mut input = VlcPlayerInput::new("file:///secondary.mp4");
        input.ml.has_audio_tracks = true;

        vlc_player_UpdateMLStates(&player, &mut input, Some(&mut ml));
        assert!(ml.get_media_by_mrl("file:///secondary.mp4").is_none());
    }
}
