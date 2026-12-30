//! Pure-Rust port of `modules/gui/macosx/playqueue/VLCPlaybackContinuityController.m`
//! (and `VLCPlaybackContinuityController.h`) from `videolan/vlc`.
//!
//! Copyright (C) 2015-2020 VLC authors and VideoLAN
//! Authors: Felix Paul Kühne, David Fuhrmann
//!
//! Licensed under the GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option)
//! any later version (GPL-2.0-or-later).

use std::collections::HashMap;

use crate::prelude::*;

/// Number of milliseconds in one second (`SecInMillisecs`).
pub const SEC_IN_MILLISECS: i64 = 1_000;

/// Number of milliseconds in one minute (`MinInMillisecs`).
pub const MIN_IN_MILLISECS: i64 = SEC_IN_MILLISECS * 60;

/// Minimum media duration (in milliseconds) required to store or resume playback (`MinimumDuration`, 3 minutes).
pub const MINIMUM_DURATION: i64 = 3 * MIN_IN_MILLISECS;

/// Minimum relative playback fraction to consider storing/resuming (`MinimumStorePercent`).
pub const MINIMUM_STORE_PERCENT: f32 = 0.05;

/// Maximum relative playback fraction above which remaining time is checked (`MaximumStorePercent`).
pub const MAXIMUM_STORE_PERCENT: f32 = 0.95;

/// Minimum elapsed playback time in milliseconds when below `MINIMUM_STORE_PERCENT` (`MinimumStoreTime`).
pub const MINIMUM_STORE_TIME: i64 = MIN_IN_MILLISECS;

/// Minimum remaining playback time in milliseconds when above `MAXIMUM_STORE_PERCENT` (`MinimumStoreRemainingTime`).
pub const MINIMUM_STORE_REMAINING_TIME: i64 = MIN_IN_MILLISECS;

/// Defaults key storing a map from MRL to last playback position in seconds (`VLCRecentlyPlayedMediaKey`).
pub const VLC_RECENTLY_PLAYED_MEDIA_KEY: &str = "recentlyPlayedMedia";

/// Defaults key storing the ordered list of recently played MRLs (`VLCRecentlyPlayedMediaListKey`).
pub const VLC_RECENTLY_PLAYED_MEDIA_LIST_KEY: &str = "recentlyPlayedMediaList";

/// Maximum number of entries retained in the legacy recently-played media list.
pub const MAX_RECENTLY_PLAYED_ITEMS: usize = 30;

/// Configuration key controlling resume behavior (`macosx-continue-playback`).
pub const CONFIG_CONTINUE_PLAYBACK: &str = "macosx-continue-playback";

/// Configuration key controlling recent items storage (`macosx-recentitems`).
pub const CONFIG_RECENT_ITEMS: &str = "macosx-recentitems";

/// Resume policy configured by `macosx-continue-playback`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ContinuePlaybackSetting {
    /// Ask the user via the resume dialog (`0`).
    #[default]
    Ask = 0,
    /// Always resume automatically without prompting (`1`).
    Always = 1,
    /// Never resume (`2`).
    Never = 2,
}

impl From<i64> for ContinuePlaybackSetting {
    fn from(value: i64) -> Self {
        match value {
            1 => Self::Always,
            2 => Self::Never,
            _ => Self::Ask,
        }
    }
}

/// User choice returned by `VLCResumeDialogController` (`enum ResumeResult`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ResumeResult {
    /// Restart playback from the beginning (`RESUME_RESTART`).
    Restart,
    /// Resume playback from the saved position (`RESUME_NOW`).
    Now,
    /// Resume prompt failed or was cancelled (`RESUME_FAIL`).
    Fail,
}

/// Player lifecycle state (`enum vlc_player_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

/// Media library subtype (`vlc_ml_media_subtype_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaSubType {
    #[default]
    Unknown,
    ShowEpisode,
    Movie,
    AlbumTrack,
}

/// Representation of a VLC input item (`VLCInputItem`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcInputItem {
    /// Media Resource Locator (typically a `file://...` URL for resumable items).
    pub mrl: String,
    /// Input item options (checked for `"start-time"` / `"stop-time"` overrides).
    pub options: Vec<String>,
    /// Total media duration in VLC ticks.
    pub duration: VlcTick,
}

impl VlcInputItem {
    /// Creates a new `VlcInputItem` with the given MRL and duration.
    pub fn new(mrl: impl Into<String>, duration: VlcTick) -> Self {
        Self {
            mrl: mrl.into(),
            options: Vec::new(),
            duration,
        }
    }
}

/// Representation of a media library item (`VLCMediaLibraryMediaItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryMediaItem {
    /// Associated input item.
    pub input_item: VlcInputItem,
    /// Normalized playback progress in `[0.0, 1.0]`.
    pub progress: f32,
    /// Media subtype (album tracks are excluded from resume).
    pub media_sub_type: VlcMediaSubType,
}

/// Action deferred while the resume confirmation dialog is displayed.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum ResumeAction {
    /// Resume by fractional position (`[playerController setPositionPrecise:]`).
    SetPositionPrecise(f32),
    /// Resume by absolute tick time (`[playerController setTimePrecise:]`).
    SetTimePrecise(VlcTick),
}

/// Active resume dialog request managed by `VlcResumeDialogController`.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingResumeDialog {
    pub input_item: VlcInputItem,
    /// Saved playback position in seconds, passed to `showWindowWithItem:withLastPosition:`.
    pub last_position_sec: i64,
    /// Action to execute if the user chooses to resume.
    pub action: ResumeAction,
}

/// Pure-Rust state machine for `VLCResumeDialogController`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcResumeDialogController {
    pending: Option<PendingResumeDialog>,
    cancel_count: usize,
}

impl VlcResumeDialogController {
    /// Creates a new idle resume dialog controller.
    pub fn new() -> Self {
        Self::default()
    }

    /// Presents a resume prompt for `input_item` at `last_position_sec`.
    pub fn show_window_with_item(
        &mut self,
        input_item: VlcInputItem,
        last_position_sec: i64,
        action: ResumeAction,
    ) {
        self.pending = Some(PendingResumeDialog {
            input_item,
            last_position_sec,
            action,
        });
    }

    /// Cancels any pending resume dialog (`-[VLCResumeDialogController cancel]`).
    pub fn cancel(&mut self) {
        self.pending = None;
        self.cancel_count = self.cancel_count.saturating_add(1);
    }

    /// Returns the currently pending dialog request, if any.
    pub fn pending(&self) -> Option<&PendingResumeDialog> {
        self.pending.as_ref()
    }

    /// Returns the number of times `cancel` has been invoked.
    pub fn cancel_count(&self) -> usize {
        self.cancel_count
    }

    /// Resolves a pending dialog with `result`, applying the resume action to `player` unless restarted.
    pub fn resolve<P: PlayerController + ?Sized>(
        &mut self,
        result: ResumeResult,
        player: &mut P,
    ) -> bool {
        let Some(dialog) = self.pending.take() else {
            return false;
        };
        apply_resume_action(result, dialog.action, player);
        true
    }
}

/// Legacy user-defaults store for recently played media (`NSUserDefaults`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LegacyPlaybackDefaults {
    /// Map of MRL -> last playback time in seconds (`recentlyPlayedMedia`).
    pub recently_played_media: HashMap<String, i64>,
    /// Ordered MRU list of MRLs (`recentlyPlayedMediaList`, oldest at index 0, newest at end).
    pub recently_played_media_list: Vec<String>,
}

impl LegacyPlaybackDefaults {
    /// Registers default empty collections (`+[VLCPlaybackContinuityController initialize]`).
    pub fn register_defaults() -> Self {
        Self::default()
    }
}

/// Trait abstracting `VLCPlayerController` interactions.
pub trait PlayerController {
    fn player_state(&self) -> VlcPlayerState;
    fn current_media(&self) -> Option<VlcInputItem>;
    /// Total duration of the current media item in milliseconds (`durationOfCurrentMediaItem`).
    fn duration_of_current_media_item(&self) -> i64;
    /// Current fractional position (`[0.0, 1.0]`).
    fn position(&self) -> f32;
    /// Current playback time as a `VlcTick`.
    fn time(&self) -> VlcTick;
    fn set_position_precise(&mut self, position: f32);
    fn set_time_precise(&mut self, time: VlcTick);
}

/// Trait abstracting VLC configuration, app lifecycle, filesystem, media library, and defaults.
pub trait ContinuityEnvironment {
    fn continue_playback_setting(&self) -> ContinuePlaybackSetting;
    fn store_recent_items_enabled(&self) -> bool;
    fn is_terminating(&self) -> bool;
    fn file_exists_and_not_dir(&self, path: &str) -> bool;
    fn media_item_for_url(&self, mrl: &str) -> Option<VlcMediaLibraryMediaItem>;
    fn legacy_defaults(&self) -> &LegacyPlaybackDefaults;
    fn legacy_defaults_mut(&mut self) -> &mut LegacyPlaybackDefaults;
}

/// Determines whether a playback position should be persisted for later resumption
/// (`ShouldStorePlaybackPosition(float position, int64_t duration)`).
///
/// `position` is the normalized playback fraction in `[0.0, 1.0]`, and `duration_ms`
/// is the media duration in milliseconds.
pub fn should_store_playback_position(position: f32, duration_ms: i64) -> bool {
    if !position.is_finite() || duration_ms < MINIMUM_DURATION {
        return false;
    }

    let position_time = (position as f64 * duration_ms as f64) as i64;
    let remaining_time = duration_ms.saturating_sub(position_time);

    if position < MINIMUM_STORE_PERCENT && position_time < MINIMUM_STORE_TIME {
        return false;
    }

    if position > MAXIMUM_STORE_PERCENT && remaining_time < MINIMUM_STORE_REMAINING_TIME {
        return false;
    }

    true
}

/// Extracts a local filesystem path from a `file://` URL, returning `None` for non-file URLs.
pub fn extract_file_url_path(mrl: &str) -> Option<String> {
    if mrl.is_empty() {
        return None;
    }

    let rest = mrl.strip_prefix("file://")?;
    let path_part = if let Some(after_host) = rest.strip_prefix("localhost/") {
        format!("/{after_host}")
    } else if rest.starts_with('/') {
        rest.to_string()
    } else {
        return None;
    };

    // Strip any query or fragment component if present.
    let raw_path = path_part
        .split(['?', '#'])
        .next()
        .unwrap_or(&path_part);

    let decoded = percent_decode(raw_path)?;
    if decoded.is_empty() {
        None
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

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn apply_resume_action<P: PlayerController + ?Sized>(
    result: ResumeResult,
    action: ResumeAction,
    player: &mut P,
) {
    if result == ResumeResult::Restart {
        return;
    }

    match action {
        ResumeAction::SetPositionPrecise(pos) => player.set_position_precise(pos),
        ResumeAction::SetTimePrecise(tick) => player.set_time_precise(tick),
    }
}

/// Controller coordinating macOS playback continuity and recently-played position persistence
/// (`VLCPlaybackContinuityController`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcPlaybackContinuityController {
    current_input: Option<VlcInputItem>,
    resume_dialog_controller: Option<VlcResumeDialogController>,
}

impl VlcPlaybackContinuityController {
    /// Creates a new continuity controller (`-[VLCPlaybackContinuityController init]`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the currently tracked input item, if any.
    pub fn current_input(&self) -> Option<&VlcInputItem> {
        self.current_input.as_ref()
    }

    /// Returns a reference to the lazy-initialized resume dialog controller.
    pub fn resume_dialog_controller(&self) -> Option<&VlcResumeDialogController> {
        self.resume_dialog_controller.as_ref()
    }

    /// Returns a mutable reference to the lazy-initialized resume dialog controller.
    pub fn resume_dialog_controller_mut(&mut self) -> Option<&mut VlcResumeDialogController> {
        self.resume_dialog_controller.as_mut()
    }

    /// Handles deinitialization (`-[VLCPlaybackContinuityController dealloc]`), storing the
    /// current playback position if an input item is active.
    pub fn shutdown<P: PlayerController + ?Sized, E: ContinuityEnvironment + ?Sized>(
        &mut self,
        player: &P,
        env: &mut E,
    ) {
        if let Some(current_input) = self.current_input.take() {
            self.store_playback_position_for_item(&current_input, player, env);
        }
    }

    /// Handles `VLCPlayerCurrentMediaItemChanged` notifications (`inputItemChanged:`).
    pub fn input_item_changed<P: PlayerController + ?Sized, E: ContinuityEnvironment + ?Sized>(
        &mut self,
        player: &mut P,
        env: &E,
    ) {
        if let Some(dialog) = self.resume_dialog_controller.as_mut() {
            dialog.cancel();
        }

        self.current_input = player.current_media();
        if let Some(input_item) = self.current_input.clone() {
            self.continue_playback_where_you_left_off(&input_item, player, env);
        }
    }

    /// Handles `VLCPlayerStateChanged` notifications (`playbackStatusUpdated:`).
    pub fn playback_status_updated<P: PlayerController + ?Sized, E: ContinuityEnvironment + ?Sized>(
        &self,
        player: &P,
        env: &mut E,
    ) {
        if env.is_terminating() {
            return;
        }

        let player_state = player.player_state();
        if matches!(
            player_state,
            VlcPlayerState::Stopped | VlcPlayerState::Stopping
        ) {
            if let Some(ref current_input) = self.current_input {
                self.store_playback_position_for_item(current_input, player, env);
            }
        }
    }

    /// Checks whether `input_item` is an existing non-directory `file://` item eligible for resume
    /// (`isValidResumeItem:`).
    pub fn is_valid_resume_item<E: ContinuityEnvironment + ?Sized>(
        &self,
        input_item: &VlcInputItem,
        env: &E,
    ) -> bool {
        let Some(path) = extract_file_url_path(&input_item.mrl) else {
            return false;
        };
        env.file_exists_and_not_dir(&path)
    }

    /// Attempts to resume playback for `input_item` (`continuePlaybackWhereYouLeftOff:player:`).
    pub fn continue_playback_where_you_left_off<
        P: PlayerController + ?Sized,
        E: ContinuityEnvironment + ?Sized,
    >(
        &mut self,
        input_item: &VlcInputItem,
        player: &mut P,
        env: &E,
    ) {
        let setting = env.continue_playback_setting();
        if setting == ContinuePlaybackSetting::Never {
            return;
        }

        // Allow the user to overwrite start/stop/run-time via item options.
        let has_runtime_option = input_item
            .options
            .iter()
            .any(|opt| opt.starts_with("start-time") || opt.starts_with("stop-time"));
        if has_runtime_option {
            return;
        }

        if !self.is_valid_resume_item(input_item, env) {
            return;
        }

        let ask = setting == ContinuePlaybackSetting::Ask;
        if let Some(library_item) = env.media_item_for_url(&input_item.mrl) {
            self.resume_playback_position_for_library_media_item(&library_item, ask, player);
        } else {
            self.resume_legacy_playback_position_for_input_item(input_item, ask, player, env);
        }
    }

    /// Resumes playback using a media library item's stored progress
    /// (`resumePlaybackPositionForLibraryMediaItem:ask:player:`).
    pub fn resume_playback_position_for_library_media_item<P: PlayerController + ?Sized>(
        &mut self,
        library_media_item: &VlcMediaLibraryMediaItem,
        ask: bool,
        player: &mut P,
    ) {
        let last_playback_position = library_media_item.progress;
        let duration = player.duration_of_current_media_item();
        let is_album_track = library_media_item.media_sub_type == VlcMediaSubType::AlbumTrack;

        if !last_playback_position.is_finite()
            || last_playback_position < MINIMUM_STORE_PERCENT
            || duration < MINIMUM_DURATION
            || is_album_track
        {
            return;
        }

        let action = ResumeAction::SetPositionPrecise(last_playback_position);
        if !ask {
            apply_resume_action(ResumeResult::Now, action, player);
            return;
        }

        let last_position_sec =
            ((last_playback_position as f64 * duration as f64) / 1000.0) as i64;
        let dialog = self
            .resume_dialog_controller
            .get_or_insert_with(VlcResumeDialogController::new);
        dialog.show_window_with_item(
            library_media_item.input_item.clone(),
            last_position_sec,
            action,
        );
    }

    /// Resumes playback using legacy `NSUserDefaults` entries
    /// (`resumeLegacyPlaybackPositionForInputItem:ask:player:`).
    pub fn resume_legacy_playback_position_for_input_item<
        P: PlayerController + ?Sized,
        E: ContinuityEnvironment + ?Sized,
    >(
        &mut self,
        input_item: &VlcInputItem,
        ask: bool,
        player: &mut P,
        env: &E,
    ) {
        let Some(&last_position_sec) = env
            .legacy_defaults()
            .recently_played_media
            .get(&input_item.mrl)
        else {
            return;
        };

        if last_position_sec <= 0 {
            return;
        }

        let last_pos_tick = vlc_tick_from_sec(last_position_sec);
        let action = ResumeAction::SetTimePrecise(last_pos_tick);
        if !ask {
            apply_resume_action(ResumeResult::Now, action, player);
            return;
        }

        let dialog = self
            .resume_dialog_controller
            .get_or_insert_with(VlcResumeDialogController::new);
        dialog.show_window_with_item(input_item.clone(), last_position_sec, action);
    }

    /// Stores the current playback position for `input_item` if recent-items tracking is enabled
    /// and the item is not managed by the media library (`storePlaybackPositionForItem:player:`).
    pub fn store_playback_position_for_item<
        P: PlayerController + ?Sized,
        E: ContinuityEnvironment + ?Sized,
    >(
        &self,
        input_item: &VlcInputItem,
        player: &P,
        env: &mut E,
    ) {
        if !env.store_recent_items_enabled() {
            return;
        }

        if !self.is_valid_resume_item(input_item, env) {
            return;
        }

        if env.media_item_for_url(&input_item.mrl).is_none() {
            self.store_legacy_playback_position_for_input_item(input_item, player, env);
        }
    }

    /// Stores or clears the legacy `NSUserDefaults` entry for `input_item`
    /// (`storeLegacyPlaybackPositionForInputItem:withPlayer:`).
    pub fn store_legacy_playback_position_for_input_item<
        P: PlayerController + ?Sized,
        E: ContinuityEnvironment + ?Sized,
    >(
        &self,
        input_item: &VlcInputItem,
        player: &P,
        env: &mut E,
    ) {
        let relative_pos = player.position();
        let pos = sec_from_vlc_tick(player.time());
        let dur = sec_from_vlc_tick(input_item.duration);
        let mrl = &input_item.mrl;

        let defaults = env.legacy_defaults_mut();
        if should_store_playback_position(relative_pos, dur.saturating_mul(1_000)) {
            defaults.recently_played_media.insert(mrl.clone(), pos);
            defaults.recently_played_media_list.retain(|item| item != mrl);
            defaults.recently_played_media_list.push(mrl.clone());

            let media_list_count = defaults.recently_played_media_list.len();
            if media_list_count > MAX_RECENTLY_PLAYED_ITEMS {
                let overflow = media_list_count - MAX_RECENTLY_PLAYED_ITEMS;
                let evicted: Vec<String> = defaults
                    .recently_played_media_list
                    .drain(..overflow)
                    .collect();
                for old_mrl in evicted {
                    defaults.recently_played_media.remove(&old_mrl);
                }
            }
        } else {
            defaults.recently_played_media.remove(mrl);
            defaults.recently_played_media_list.retain(|item| item != mrl);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    struct MockPlayer {
        state: VlcPlayerState,
        current: Option<VlcInputItem>,
        duration_ms: i64,
        pos: f32,
        time_tick: VlcTick,
        set_pos_calls: Vec<f32>,
        set_time_calls: Vec<VlcTick>,
    }

    impl Default for MockPlayer {
        fn default() -> Self {
            Self {
                state: VlcPlayerState::Stopped,
                current: None,
                duration_ms: 0,
                pos: 0.0,
                time_tick: VLC_TICK_INVALID,
                set_pos_calls: Vec::new(),
                set_time_calls: Vec::new(),
            }
        }
    }

    impl PlayerController for MockPlayer {
        fn player_state(&self) -> VlcPlayerState {
            self.state
        }

        fn current_media(&self) -> Option<VlcInputItem> {
            self.current.clone()
        }

        fn duration_of_current_media_item(&self) -> i64 {
            self.duration_ms
        }

        fn position(&self) -> f32 {
            self.pos
        }

        fn time(&self) -> VlcTick {
            self.time_tick
        }

        fn set_position_precise(&mut self, position: f32) {
            self.pos = position;
            self.set_pos_calls.push(position);
        }

        fn set_time_precise(&mut self, time: VlcTick) {
            self.time_tick = time;
            self.set_time_calls.push(time);
        }
    }

    struct MockEnv {
        setting: ContinuePlaybackSetting,
        recent_enabled: bool,
        terminating: bool,
        existing_files: HashSet<String>,
        library_items: HashMap<String, VlcMediaLibraryMediaItem>,
        defaults: LegacyPlaybackDefaults,
    }

    impl Default for MockEnv {
        fn default() -> Self {
            Self {
                setting: ContinuePlaybackSetting::Ask,
                recent_enabled: true,
                terminating: false,
                existing_files: HashSet::new(),
                library_items: HashMap::new(),
                defaults: LegacyPlaybackDefaults::register_defaults(),
            }
        }
    }

    impl ContinuityEnvironment for MockEnv {
        fn continue_playback_setting(&self) -> ContinuePlaybackSetting {
            self.setting
        }

        fn store_recent_items_enabled(&self) -> bool {
            self.recent_enabled
        }

        fn is_terminating(&self) -> bool {
            self.terminating
        }

        fn file_exists_and_not_dir(&self, path: &str) -> bool {
            self.existing_files.contains(path)
        }

        fn media_item_for_url(&self, mrl: &str) -> Option<VlcMediaLibraryMediaItem> {
            self.library_items.get(mrl).cloned()
        }

        fn legacy_defaults(&self) -> &LegacyPlaybackDefaults {
            &self.defaults
        }

        fn legacy_defaults_mut(&mut self) -> &mut LegacyPlaybackDefaults {
            &mut self.defaults
        }
    }

    #[test]
    fn test_should_store_playback_position_boundaries() {
        assert_eq!(MINIMUM_DURATION, 180_000);
        assert_eq!(MINIMUM_STORE_TIME, 60_000);
        assert_eq!(MINIMUM_STORE_REMAINING_TIME, 60_000);

        // Shorter than 3 minutes is never stored.
        assert!(!should_store_playback_position(0.50, 179_999));
        // Below 5% and below 60s elapsed is rejected.
        assert!(!should_store_playback_position(0.04, 1_000_000));
        // Below 5% but at least 60s elapsed (long movie) is accepted.
        assert!(should_store_playback_position(0.04, 2_000_000));
        // Above 95% and below 60s remaining is rejected.
        assert!(!should_store_playback_position(0.96, 1_000_000));
        // Above 95% but at least 60s remaining (long movie) is accepted.
        assert!(should_store_playback_position(0.96, 2_000_000));
        // Middle of a 10-minute video is accepted.
        assert!(should_store_playback_position(0.50, 600_000));
        // Non-finite positions are rejected safely.
        assert!(!should_store_playback_position(f32::NAN, 600_000));
    }

    #[test]
    fn test_file_url_parsing_and_valid_resume_item() {
        assert_eq!(extract_file_url_path(""), None);
        assert_eq!(extract_file_url_path("https://example.com/movie.mp4"), None);
        assert_eq!(
            extract_file_url_path("file:///Users/alice/My%20Video.mkv"),
            Some("/Users/alice/My Video.mkv".to_string())
        );
        assert_eq!(
            extract_file_url_path("file://localhost/tmp/clip.mp4"),
            Some("/tmp/clip.mp4".to_string())
        );

        let controller = VlcPlaybackContinuityController::new();
        let mut env = MockEnv::default();
        env.existing_files.insert("/Users/alice/My Video.mkv".to_string());

        let valid = VlcInputItem::new("file:///Users/alice/My%20Video.mkv", vlc_tick_from_sec(600));
        let dir_or_missing = VlcInputItem::new("file:///Users/alice/folder", vlc_tick_from_sec(600));
        let http = VlcInputItem::new("https://example.com/stream", vlc_tick_from_sec(600));

        assert!(controller.is_valid_resume_item(&valid, &env));
        assert!(!controller.is_valid_resume_item(&dir_or_missing, &env));
        assert!(!controller.is_valid_resume_item(&http, &env));
    }

    #[test]
    fn test_continue_playback_library_and_legacy_flows() {
        let mrl = "file:///movies/feature.mkv";
        let item = VlcInputItem::new(mrl, vlc_tick_from_sec(600));
        let mut env = MockEnv::default();
        env.existing_files.insert("/movies/feature.mkv".to_string());
        env.library_items.insert(
            mrl.to_string(),
            VlcMediaLibraryMediaItem {
                input_item: item.clone(),
                progress: 0.40,
                media_sub_type: VlcMediaSubType::Movie,
            },
        );

        let mut player = MockPlayer {
            duration_ms: 600_000,
            ..Default::default()
        };
        let mut controller = VlcPlaybackContinuityController::new();

        // Setting = Never does nothing.
        env.setting = ContinuePlaybackSetting::Never;
        controller.continue_playback_where_you_left_off(&item, &mut player, &env);
        assert!(player.set_pos_calls.is_empty());

        // start-time option suppresses resume.
        env.setting = ContinuePlaybackSetting::Always;
        let mut item_with_opt = item.clone();
        item_with_opt.options.push("start-time=30".to_string());
        controller.continue_playback_where_you_left_off(&item_with_opt, &mut player, &env);
        assert!(player.set_pos_calls.is_empty());

        // Album tracks are excluded.
        env.library_items.get_mut(mrl).unwrap().media_sub_type = VlcMediaSubType::AlbumTrack;
        controller.continue_playback_where_you_left_off(&item, &mut player, &env);
        assert!(player.set_pos_calls.is_empty());

        // Movie + Always resumes immediately.
        env.library_items.get_mut(mrl).unwrap().media_sub_type = VlcMediaSubType::Movie;
        controller.continue_playback_where_you_left_off(&item, &mut player, &env);
        assert_eq!(player.set_pos_calls, vec![0.40]);

        // Legacy fallback with Ask opens dialog and respects Restart vs Now.
        env.library_items.clear();
        env.setting = ContinuePlaybackSetting::Ask;
        env.defaults.recently_played_media.insert(mrl.to_string(), 125);

        controller.continue_playback_where_you_left_off(&item, &mut player, &env);
        let dialog = controller.resume_dialog_controller_mut().unwrap();
        assert_eq!(dialog.pending().unwrap().last_position_sec, 125);
        assert!(dialog.resolve(ResumeResult::Restart, &mut player));
        assert!(player.set_time_calls.is_empty());

        controller.continue_playback_where_you_left_off(&item, &mut player, &env);
        let dialog = controller.resume_dialog_controller_mut().unwrap();
        assert!(dialog.resolve(ResumeResult::Now, &mut player));
        assert_eq!(player.set_time_calls, vec![vlc_tick_from_sec(125)]);
    }

    #[test]
    fn test_input_item_changed_cancels_pending_dialog() {
        let mrl1 = "file:///movies/one.mkv";
        let mrl2 = "file:///movies/two.mkv";
        let item1 = VlcInputItem::new(mrl1, vlc_tick_from_sec(600));
        let item2 = VlcInputItem::new(mrl2, vlc_tick_from_sec(600));

        let mut env = MockEnv::default();
        env.existing_files.insert("/movies/one.mkv".to_string());
        env.existing_files.insert("/movies/two.mkv".to_string());
        env.defaults.recently_played_media.insert(mrl1.to_string(), 90);

        let mut player = MockPlayer {
            current: Some(item1),
            duration_ms: 600_000,
            ..Default::default()
        };
        let mut controller = VlcPlaybackContinuityController::new();

        controller.input_item_changed(&mut player, &env);
        assert!(controller.resume_dialog_controller().unwrap().pending().is_some());

        player.current = Some(item2.clone());
        controller.input_item_changed(&mut player, &env);
        let dialog = controller.resume_dialog_controller().unwrap();
        assert_eq!(dialog.cancel_count(), 1);
        assert!(dialog.pending().is_none());
        assert_eq!(controller.current_input(), Some(&item2));
    }

    #[test]
    fn test_store_legacy_position_lru_eviction_and_lifecycle() {
        let mut env = MockEnv::default();
        let mut controller = VlcPlaybackContinuityController::new();

        // Pre-populate 30 items in MRU order: item_0 (oldest) .. item_29 (newest).
        for idx in 0..30 {
            let mrl = format!("file:///videos/v{idx}.mp4");
            env.existing_files.insert(format!("/videos/v{idx}.mp4"));
            env.defaults.recently_played_media.insert(mrl.clone(), 100 + idx as i64);
            env.defaults.recently_played_media_list.push(mrl);
        }

        // Playing a new item (v30) and stopping should evict v0 and keep 30 items.
        let v30 = VlcInputItem::new("file:///videos/v30.mp4", vlc_tick_from_sec(600));
        env.existing_files.insert("/videos/v30.mp4".to_string());
        let mut player = MockPlayer {
            state: VlcPlayerState::Playing,
            current: Some(v30.clone()),
            duration_ms: 600_000,
            pos: 0.50,
            time_tick: vlc_tick_from_sec(300),
            ..Default::default()
        };

        controller.input_item_changed(&mut player, &env);

        // Terminating suppresses playback_status_updated storage.
        env.terminating = true;
        player.state = VlcPlayerState::Stopped;
        controller.playback_status_updated(&player, &mut env);
        assert!(!env.defaults.recently_played_media.contains_key("file:///videos/v30.mp4"));

        // Non-terminating Stopped stores v30 and evicts v0.
        env.terminating = false;
        controller.playback_status_updated(&player, &mut env);
        assert_eq!(env.defaults.recently_played_media_list.len(), 30);
        assert!(!env.defaults.recently_played_media.contains_key("file:///videos/v0.mp4"));
        assert_eq!(
            env.defaults.recently_played_media.get("file:///videos/v30.mp4"),
            Some(&300)
        );
        assert_eq!(
            env.defaults.recently_played_media_list.last().map(String::as_str),
            Some("file:///videos/v30.mp4")
        );

        // Near-end playback removes the stored entry on shutdown.
        player.pos = 0.99;
        player.time_tick = vlc_tick_from_sec(594);
        controller.shutdown(&player, &mut env);
        assert!(!env.defaults.recently_played_media.contains_key("file:///videos/v30.mp4"));
        assert!(!env
            .defaults
            .recently_played_media_list
            .contains(&"file:///videos/v30.mp4".to_string()));
    }
}
